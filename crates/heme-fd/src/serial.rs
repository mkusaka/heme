//! The engine of `-j 1`: one depth-first pass over open directories. Each child is opened from its
//! parent, the ignore rules grow and shrink in place, and the records go to one buffer. There is no
//! thread, lock or atomic, and no path is built per entry.

use crate::out::{Output, Sink};
use crate::paths;
use crate::pattern::Span;
use crate::scan::{DirView, Loaded, Printer, Rules, Scratch};
use crate::sys;
use crate::walk::{Diag, Outcome, Search, SearchRoot, consider_file_root, ignore_policy, text};
use heme_walk::os::cstr_in;
use heme_walk::{
    DirFd, DirIgnore, DirIgnoreMark, DirMeta, Errno, FileKind, RootIgnore, ToolIgnore,
    extend_dir_ignore_with_tool, raw_root_stat,
};
use std::io;

/// A subdirectory still to visit: where its name is in `kid_names`.
#[derive(Clone, Copy)]
struct Kid {
    off: usize,
    len: usize,
}

/// A directory on the stack.
pub(crate) struct Frame {
    /// `None` when the descriptor was given up, because the process ran out of them.
    pub(crate) dir: Option<DirFd>,
    /// The lengths of the printed and the full path here.
    pub(crate) disp_len: usize,
    pub(crate) full_len: usize,
    /// The children in `kids`, and the next one.
    pub(crate) kid_start: usize,
    pub(crate) kid_end: usize,
    pub(crate) kid_at: usize,
    pub(crate) names_start: usize,
    pub(crate) mark: DirIgnoreMark,
}

/// Where the records go.
struct Writer {
    capture: bool,
    captured: Vec<u8>,
    closed: bool,
    error: Option<io::Error>,
}

impl Output for Writer {
    fn flush(&mut self, sink: &mut Sink<'_>) -> bool {
        let bytes = sink.pending();
        if self.capture {
            self.captured.extend_from_slice(bytes);
        } else if !bytes.is_empty() && !self.closed && self.error.is_none() {
            match sys::write_stdout(bytes) {
                Ok(open) => self.closed = !open,
                Err(error) => self.error = Some(error),
            }
        }
        sink.clear();
        !self.closed && self.error.is_none()
    }

    fn stopped(&self, sink: &Sink<'_>) -> bool {
        sink.stop || self.closed || self.error.is_some()
    }

    fn emit(&mut self, sink: &mut Sink<'_>, prefix: &[u8], body: &[u8], span: Span, dir: bool) {
        sink.record(prefix, body, span, dir);
    }
}

pub(crate) struct SerialWalk<'s> {
    search: &'s Search<'s>,
    sink: Sink<'s>,
    writer: Writer,
    diags: Vec<Diag>,
    scratch: Scratch,
    root_ig: RootIgnore,
    pub(crate) dig: DirIgnore,
    /// What entries are printed behind, ending with a separator, and the length of the root's.
    disp: Vec<u8>,
    root_len: usize,
    /// The path of the open directory as the command line named it.
    pub(crate) full: Vec<u8>,
    /// The absolute path that `-p` matches.
    abs_dir: Vec<u8>,
    pub(crate) frames: Vec<Frame>,
    kids: Vec<Kid>,
    /// The names of `kids`, each with a NUL.
    kid_names: Vec<u8>,
}

fn is_out_of_descriptors(errno: Errno) -> bool {
    matches!(errno.0, libc::EMFILE | libc::ENFILE)
}

impl<'s> SerialWalk<'s> {
    pub(crate) fn new(search: &'s Search<'s>) -> SerialWalk<'s> {
        let opts = search.opts;
        SerialWalk {
            search,
            sink: Sink::new(search.style, opts.quiet, opts.max_results),
            writer: Writer {
                capture: search.capture,
                captured: Vec::new(),
                closed: false,
                error: None,
            },
            diags: Vec::new(),
            scratch: Scratch::default(),
            root_ig: RootIgnore::empty(),
            dig: DirIgnore::root(false),
            disp: Vec::with_capacity(256),
            root_len: 0,
            full: Vec::with_capacity(256),
            abs_dir: Vec::new(),
            frames: Vec::new(),
            kids: Vec::new(),
            kid_names: Vec::new(),
        }
    }

    fn stopped(&self) -> bool {
        self.writer.stopped(&self.sink)
    }

    /// Puts an opened directory on the stack. `disp` and `full` already name it.
    fn push_frame(&mut self, dir: DirFd) {
        let kid = self.kids.len();
        self.frames.push(Frame {
            dir: Some(dir),
            disp_len: self.disp.len(),
            full_len: self.full.len(),
            kid_start: kid,
            kid_end: kid,
            kid_at: kid,
            names_start: self.kid_names.len(),
            mark: self.dig.checkpoint(),
        });
        self.scan_top();
    }

    /// Scans the directory on top of the stack and queues its children.
    fn scan_top(&mut self) {
        let depth = self.frames.len() - 1;
        let SerialWalk {
            search,
            sink,
            writer,
            diags,
            scratch,
            root_ig,
            dig,
            disp,
            root_len,
            full,
            abs_dir,
            frames,
            kids,
            kid_names,
        } = self;
        let frame = &mut frames[depth];
        let Some(dir) = &frame.dir else {
            return;
        };
        if search.pat.on_path {
            *abs_dir = paths::with_slash(&paths::absolute(&search.cwd, disp));
        }
        let rel = match disp.len().checked_sub(*root_len + 1) {
            Some(len) => &disp[*root_len..*root_len + len],
            None => &[],
        };
        let mut view = DirView {
            dir,
            depth,
            disp,
            rel,
            full,
            abs_dir,
            guard: None,
        };
        let child = |leaf: &[u8], _| {
            kids.push(Kid {
                off: kid_names.len(),
                len: leaf.len(),
            });
            kid_names.extend_from_slice(leaf);
            kid_names.push(0);
        };
        let mut printer = Printer {
            search,
            scratch,
            sink,
            out: writer,
            diags,
        };
        let result = if search.no_rules() {
            printer.stream(&mut view, child)
        } else {
            (|| {
                let (loaded, dots) = printer.load(&view, false)?;
                if matches!(loaded, Loaded::Empty) && !(depth == 0 && search.opts.show_errors) {
                    return Ok(());
                }
                extend_rules(search, root_ig, dig, &view, &dots, printer.diags);
                let rules = Rules { root: root_ig, dig };
                printer.print(&mut view, loaded, rules, child)
            })()
        };
        if result.is_err() {
            kids.truncate(frame.kid_start);
            kid_names.truncate(frame.names_start);
            diags.push(Diag::ReadErr(text(full)));
        }
        frame.kid_end = kids.len();
    }

    /// Closes the open directory nearest the root, so that one more can be opened. `false` when
    /// there is none left.
    pub(crate) fn evict(&mut self) -> bool {
        self.frames
            .iter_mut()
            .find_map(|frame| frame.dir.take())
            .is_some()
    }

    /// Opens a child of the directory on top of the stack: from its descriptor, or by its path when
    /// that was given up.
    fn open_kid(&mut self, kid: Kid) -> Result<DirFd, Errno> {
        loop {
            let top = self.frames.last().and_then(|frame| frame.dir.as_ref());
            let name = cstr_in(&self.kid_names, kid.off, kid.len)?;
            let opened = match top {
                Some(parent) => parent.open_dir_at(name, false),
                None => {
                    let path = heme_walk::join_path_bytes(&self.full, name.to_bytes());
                    DirFd::open_path_bytes(&path, false)
                }
            };
            match opened {
                Err(errno) if is_out_of_descriptors(errno) && self.evict() => {}
                opened => return opened,
            }
        }
    }

    /// Walks one opened root.
    fn walk_root(&mut self, dir: DirFd, raw_root: &[u8]) {
        self.disp.clear();
        self.disp
            .extend_from_slice(&self.search.shown_prefix(raw_root));
        self.root_len = self.disp.len();
        self.full.clear();
        self.full.extend_from_slice(raw_root);
        self.push_frame(dir);
        while let Some(frame) = self.frames.last_mut() {
            if frame.kid_at < frame.kid_end && !self.writer.stopped(&self.sink) {
                let kid = self.kids[frame.kid_at];
                frame.kid_at += 1;
                let opened = self.open_kid(kid);
                let leaf = &self.kid_names[kid.off..][..kid.len];
                let dir = match opened {
                    Ok(dir) => dir,
                    Err(_) => {
                        let path = heme_walk::join_path_bytes(&self.full, leaf);
                        self.diags.push(Diag::ReadErr(text(&path)));
                        continue;
                    }
                };
                self.disp.extend_from_slice(leaf);
                self.disp.push(b'/');
                if !self.full.is_empty() && !self.full.ends_with(b"/") {
                    self.full.push(b'/');
                }
                self.full.extend_from_slice(leaf);
                self.push_frame(dir);
                continue;
            }
            self.kids.truncate(frame.kid_start);
            self.kid_names.truncate(frame.names_start);
            self.dig.rollback(&frame.mark);
            self.frames.pop();
            if let Some(parent) = self.frames.last() {
                self.disp.truncate(parent.disp_len);
                self.full.truncate(parent.full_len);
            }
        }
        self.writer.flush(&mut self.sink);
    }

    fn walk_open_root(&mut self, dir: DirFd, raw_root: &[u8]) {
        let search = self.search;
        // `--ignore-contain` also leaves a root out.
        if search.opts.max_depth != Some(0) && !search.contains_marker(&dir, b"") {
            self.walk_root(dir, raw_root);
        }
    }

    /// Searches one root of the command line.
    fn walk_root_path(&mut self, root: SearchRoot) {
        let raw_root = &root.path[..];
        if let Some(dir) = root.dir {
            self.walk_open_root(dir, raw_root);
            return;
        }
        let failed = || Diag::ReadErr(text(raw_root));
        let Ok(st) = raw_root_stat(raw_root) else {
            self.diags.push(failed());
            return;
        };
        match st.kind() {
            FileKind::Dir => match DirFd::open_path_bytes(raw_root, true) {
                Ok(dir) => self.walk_open_root(dir, raw_root),
                Err(_) => self.diags.push(failed()),
            },
            FileKind::Other => {}
            kind => {
                let SerialWalk {
                    search,
                    sink,
                    writer,
                    diags,
                    ..
                } = self;
                consider_file_root(search, raw_root, kind, diags, |body, span, dir| {
                    writer.emit(sink, b"", body, span, dir);
                });
            }
        }
    }
}

/// Adds the rules of the directory: all that apply to a root, or its own ignore files below one.
fn extend_rules(
    search: &Search<'_>,
    root_ig: &mut RootIgnore,
    dig: &mut DirIgnore,
    view: &DirView<'_>,
    dots: &DirMeta,
    diags: &mut Vec<Diag>,
) {
    let mut errors = Vec::new();
    if view.depth == 0 {
        *root_ig = search.root_ignore(view.full, view.dir, dots, &mut errors);
        *dig = DirIgnore::root(root_ig.in_repo);
    } else if !search.opts.no_ignore && *dots != DirMeta::default() {
        extend_dir_ignore_with_tool(
            dig,
            view.dir,
            view.full,
            view.rel,
            dots,
            ignore_policy(search.opts),
            ToolIgnore::FdIgnore,
            &mut errors,
        );
    }
    diags.extend(errors.into_iter().map(Diag::ReadErr));
}

pub(crate) fn run(search: &Search<'_>, roots: Vec<SearchRoot>) -> io::Result<Outcome> {
    let mut walk = SerialWalk::new(search);
    for root in roots {
        if walk.stopped() {
            break;
        }
        walk.walk_root_path(root);
    }
    walk.writer.flush(&mut walk.sink);
    if let Some(error) = walk.writer.error {
        return Err(error);
    }
    Ok(Outcome {
        found: walk.sink.found,
        count: walk.sink.total,
        closed: walk.writer.closed,
        captured: walk.writer.captured,
        diags: walk.diags,
        workers: 1,
        dig_live: 0,
    })
}
