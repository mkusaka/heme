//! `--tracked`: the file set comes from Git's index, so no directory is listed.
use crate::git::index::{EntryType, Listed, Options};
use crate::git::{Refusal, open_with};
use crate::out::Sink;
use crate::paths;
use crate::sys::{self, complain};
use crate::walk::{
    EntryGate, Outcome, ProbeOutcome, Search, Target, depth_le, probe_entry, span_in_printed, text,
};
use heme_walk::{BulkMeta, EntryScratch, FileKind};
use std::io;

/// Whether `-E` shuts out `rel` or one of the directories above it.
fn excluded(
    s: &Search<'_>,
    rel: &[u8],
    leaf: &[u8],
    dir: bool,
    scratch: &mut EntryScratch,
) -> bool {
    if !s.excl.is_active() {
        return false;
    }
    // A walk meets the directories first and never reaches what is in an excluded one.
    let mut start = 0;
    for slash in memchr::memchr_iter(b'/', rel) {
        let parent = &rel[..start.max(1) - 1];
        if s.excluded(parent, &rel[start..slash], true, scratch) {
            return true;
        }
        start = slash + 1;
    }
    s.excluded(&rel[..start.max(1) - 1], leaf, dir, scratch)
}

/// Prints the tracked files instead of walking.
struct Lister<'s> {
    search: &'s Search<'s>,
    sink: Sink<'s>,
    captured: Vec<u8>,
    closed: bool,
    scratch: EntryScratch,
    /// Buffers for the path in the worktree, the printed path, and what a probe reads.
    joined: Vec<u8>,
    body: Vec<u8>,
    probe: Vec<u8>,
}

/// `None` when no root could be searched.
pub(crate) fn run(search: &Search<'_>, roots: &[Vec<u8>]) -> io::Result<Option<Outcome>> {
    let opts = search.opts;
    let mut lister = Lister {
        search,
        sink: Sink::new(search.style, opts.quiet, opts.max_results),
        captured: Vec::new(),
        closed: false,
        scratch: EntryScratch::new(),
        joined: Vec::new(),
        body: Vec::new(),
        probe: Vec::new(),
    };
    let mut searched = false;
    for root in roots {
        let shown = text(root);
        if std::str::from_utf8(root).is_err() {
            complain!("{shown}: not valid UTF-8 (--tracked reads a directory path as text)");
            continue;
        }
        match sys::stat_path(root, true) {
            Err(e) => {
                complain!("{shown}: {}", sys::message(&e));
                continue;
            }
            Ok(st) if st.kind() != FileKind::Dir => {
                complain!("{shown}: not a directory (--tracked lists the files under a directory)");
                continue;
            }
            Ok(_) => {}
        }
        match open_with(root, Options::all()) {
            Ok((repo, index)) => {
                searched = true;
                lister.list_root(root, index.list(&repo.prefix, Options::all()))?;
                if lister.closed || lister.sink.stop {
                    break;
                }
            }
            Err(Refusal::Io(e)) => complain!("{shown}: {}", sys::message(&e)),
            Err(Refusal::Git(e)) => complain!("{shown}: {e}"),
        }
    }
    lister.flush()?;
    Ok(searched.then_some(Outcome {
        found: lister.sink.found,
        count: lister.sink.total,
        closed: lister.closed,
        captured: lister.captured,
        ..Outcome::default()
    }))
}

fn refill(buf: &mut Vec<u8>, parts: [&[u8]; 2]) {
    buf.clear();
    parts.iter().for_each(|part| buf.extend_from_slice(part));
}

impl Lister<'_> {
    fn flush(&mut self) -> io::Result<()> {
        if self.search.capture {
            self.captured.extend_from_slice(self.sink.pending());
        } else if !self.closed {
            self.closed = !sys::write_stdout(self.sink.pending())?;
        }
        self.sink.clear();
        Ok(())
    }

    /// Prints the entries of one root in the order of the index.
    fn list_root<'i>(
        &mut self,
        root: &[u8],
        listed: impl Iterator<Item = Listed<'i>>,
    ) -> io::Result<()> {
        let s = self.search;
        let opts = s.opts;
        let base = paths::with_slash(root);
        let shown = s.shown_prefix(root);
        let on_path = s.pat.on_path && !s.pat.is_empty();
        for item in listed {
            let rel = item.path;
            let mut hidden = rel[0] == b'.';
            let (mut depth, mut leaf_at) = (1, 0);
            for slash in memchr::memchr_iter(b'/', rel) {
                depth += 1;
                leaf_at = slash + 1;
                hidden |= rel[leaf_at] == b'.';
            }
            if depth < opts.min_depth || !depth_le(depth, opts.max_depth) || hidden && !opts.hidden
            {
                continue;
            }
            let leaf = &rel[leaf_at..];
            let kind = match item.kind() {
                EntryType::Submodule => FileKind::Dir,
                EntryType::Link => FileKind::Symlink,
                EntryType::File => FileKind::File,
            };
            let is_dir = kind == FileKind::Dir;
            if excluded(s, rel, leaf, is_dir, &mut self.scratch) {
                continue;
            }
            let gate = s.gate(kind, leaf);
            if gate == EntryGate::Drop {
                continue;
            }
            // A path that starts with a dash keeps a `./`, so that it never reads as a flag.
            let prefix = if shown.is_empty() && rel[0] == b'-' {
                b"./"
            } else {
                &shown[..]
            };
            if on_path || gate != EntryGate::Emit {
                refill(&mut self.joined, [&base, rel]);
            }
            let span = if on_path {
                refill(&mut self.body, [prefix, rel]);
                let subject = paths::absolute(&s.cwd, &self.joined);
                let span = s.pat.span(&subject);
                span.map(|span| span_in_printed(span, subject.len(), &self.body))
            } else {
                s.pat.span_in(rel, leaf)
            };
            let Some(span) = span else { continue };
            if let EntryGate::Probe(needs) = gate {
                let (target, none) = (Target::Path(&self.joined), BulkMeta::none());
                let outcome = probe_entry(
                    target,
                    needs,
                    kind,
                    opts.follow,
                    none,
                    opts,
                    &mut self.probe,
                );
                if outcome != ProbeOutcome::Pass {
                    continue;
                }
            }
            if on_path {
                self.sink.record(b"", &self.body, span, is_dir);
            } else {
                self.sink.record(prefix, rel, span, is_dir);
            }
            if self.sink.stop {
                break;
            }
            if self.sink.is_due() {
                self.flush()?;
                if self.closed {
                    break;
                }
            }
        }
        Ok(())
    }
}
