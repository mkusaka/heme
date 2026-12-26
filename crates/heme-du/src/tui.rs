//! The interactive browser: its state, its painting, and the loop that runs scans behind it.
use crate::fmt::*;
use crate::scan::{self, Opts, Progress, RootError};
use crate::sys::{self, Kind};
use crate::tree::*;
use heme_terminal::cell::{BOLD, Color, Style};
use heme_terminal::encode::Encoder;
use heme_terminal::grid::Grid;
use heme_terminal::host::{Host, Input};
use heme_terminal::input::{self, CTRL, Event, InputStream, MouseKind, SHIFT};
use heme_terminal::text;
use std::os::fd::AsRawFd;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

const CHROME: u32 = 0x161922;
const SELECTED: u32 = 0x1F2937;
const MAIN: u32 = 0xE5E7EB;
const MUTED: u32 = 0x9CA3AF;
const BLUE: u32 = 0x60A5FA;
const PILL: u32 = 0x93C5FD;
const TEAL: u32 = 0x2DD4BF;
const AMBER: u32 = 0xFBBF24;
const RED: u32 = 0xF87171;
const GREEN: u32 = 0x34D399;

/// Smallest terminal the delete confirmation fits in.
const CONFIRM: (usize, usize) = (46, 9);
/// How long a quit waits for the scan before leaving it behind.
const QUIT_GRACE: Duration = Duration::from_millis(12);
/// A directory being read for this long is named in the status bar.
const SLOW: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq)]
enum Bars {
    Both,
    Bar,
    Percent,
    Off,
}

#[derive(Clone, Copy, PartialEq)]
enum Modal {
    None,
    Filter,
    Confirm(Id),
    Help,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    None,
    Quit,
    Delete(Id),
    Rescan,
    Climb,
}

pub struct Config {
    pub apparent: bool,
    pub si: bool,
    pub read_only: bool,
    pub imported: bool,
}

struct Browser {
    cfg: Config,
    dir: Id,
    cursor: usize,
    scroll: usize,
    /// The selected entry, kept across re-sorts.
    anchor: Option<Id>,
    /// Name to select once the parent directory has been scanned.
    want: Option<Vec<u8>>,
    rows: Vec<Id>,
    has_parent: bool,
    /// The scanned root is `/`.
    at_top: bool,
    sort: Sort,
    desc: bool,
    dirs_first: bool,
    bars: Bars,
    filter: String,
    modal: Modal,
    status: String,
    cols: usize,
    lines: usize,
}

impl Browser {
    fn new(cfg: Config) -> Browser {
        Browser {
            sort: if cfg.apparent {
                Sort::Apparent
            } else {
                Sort::Size
            },
            cfg,
            dir: ROOT,
            cursor: 0,
            scroll: 0,
            anchor: None,
            want: None,
            rows: vec![],
            has_parent: false,
            at_top: false,
            desc: true,
            dirs_first: true,
            bars: Bars::Both,
            filter: String::new(),
            modal: Modal::None,
            status: String::new(),
            cols: 80,
            lines: 24,
        }
    }

    fn page(&self) -> usize {
        self.lines.saturating_sub(3).max(1)
    }

    fn can_confirm(&self) -> bool {
        self.cols >= CONFIRM.0 && self.lines >= CONFIRM.1
    }

    fn can_climb(&self) -> bool {
        !self.cfg.imported && !self.at_top
    }

    fn total(&self) -> usize {
        self.rows.len() + self.has_parent as usize
    }

    fn selected(&self) -> Option<Id> {
        let i = self.cursor.checked_sub(self.has_parent as usize)?;
        self.rows.get(i).copied()
    }

    fn clamp(&mut self) {
        self.cursor = self.cursor.min(self.total().saturating_sub(1));
        if self.cursor < self.scroll || self.total() == 0 {
            self.scroll = self.cursor;
        } else if self.cursor >= self.scroll + self.page() {
            self.scroll = self.cursor + 1 - self.page();
        }
        if self.total() > 0 {
            self.anchor = self.selected();
        }
    }

    fn refresh(&mut self, t: &Tree) {
        let first =
            self.dir == ROOT && self.rows.is_empty() && self.anchor.is_none() && self.cursor == 0;
        self.has_parent = self.dir != ROOT || self.can_climb();
        let needle = self.filter.to_ascii_lowercase();
        let hit = |id: &Id| {
            let name = t.name(*id).to_ascii_lowercase();
            let n = needle.as_bytes();
            !t.node(*id).flags.has(DELETED)
                && (n.is_empty() || name.windows(n.len()).any(|w| w == n))
        };
        self.rows = t.kids(self.dir).iter().copied().filter(hit).collect();
        t.sort_kids(&mut self.rows, self.sort, self.desc, self.dirs_first);
        let off = self.has_parent as usize;
        let wanted = self.want.as_ref();
        let named = wanted.and_then(|w| self.rows.iter().position(|i| t.name(*i) == &w[..]));
        if let Some(i) = named {
            self.cursor = i + off;
            self.want = None;
        } else if let Some(a) = self.anchor {
            if let Some(i) = self.rows.iter().position(|i| *i == a) {
                self.cursor = i + off;
            }
        } else if first && self.has_parent && !self.rows.is_empty() {
            self.cursor = 1;
        }
        self.clamp();
    }

    fn enter(&mut self, t: &Tree, dir: Id, anchor: Option<Id>) {
        self.dir = dir;
        self.filter.clear();
        self.cursor = anchor.is_none() as usize;
        self.anchor = anchor;
        self.scroll = 0;
        self.refresh(t);
    }

    fn up(&mut self, t: &Tree) -> Action {
        if self.dir == ROOT {
            return if self.can_climb() {
                Action::Climb
            } else {
                Action::None
            };
        }
        self.enter(t, t.node(self.dir).parent, Some(self.dir));
        Action::None
    }

    fn open(&mut self, t: &Tree) -> Action {
        if self.has_parent && self.cursor == 0 {
            return self.up(t);
        }
        if let Some(id) = self.selected().filter(|i| t.is_dir(*i)) {
            self.enter(t, id, None);
        }
        Action::None
    }

    fn step(&mut self, by: isize) {
        if self.total() > 0 {
            self.cursor = self.cursor.saturating_add_signed(by).min(self.total() - 1);
            self.clamp();
        }
    }

    fn sort_by(&mut self, t: &Tree, key: Sort, desc: bool) {
        self.desc = if self.sort == key { !self.desc } else { desc };
        self.sort = key;
        self.refresh(t);
    }

    fn filter_key(&mut self, t: &Tree, key: char, mods: u8) {
        match key {
            input::ESCAPE => {
                self.filter.clear();
                self.modal = Modal::None;
            }
            input::ENTER => {
                self.modal = Modal::None;
                return;
            }
            input::BACKSPACE => {
                self.filter.pop();
                self.cursor = 0;
            }
            ' '.. if mods & !SHIFT == 0 => {
                self.filter.push(key);
                self.cursor = 0;
            }
            _ => return,
        }
        self.refresh(t);
    }

    fn click(&mut self, t: &Tree, row: usize) -> Action {
        let Some(at) = row.checked_sub(2).map(|r| r + self.scroll) else {
            return Action::None;
        };
        if at >= self.total() {
            return Action::None;
        }
        if self.cursor == at {
            return self.open(t);
        }
        self.cursor = at;
        self.clamp();
        Action::None
    }

    fn event(&mut self, t: &Tree, e: Event) -> Action {
        if let Event::Mouse {
            kind, button, row, ..
        } = e
        {
            match kind {
                _ if self.modal != Modal::None => {}
                MouseKind::ScrollUp => self.step(-3),
                MouseKind::ScrollDown => self.step(3),
                MouseKind::Press if button == 0 => return self.click(t, row as usize),
                _ => {}
            }
            return Action::None;
        }
        let Some((key, mods)) = e.typed() else {
            return Action::None;
        };
        let ctrl = mods & CTRL != 0;
        if ctrl && matches!(key, 'c' | 'C' | 'd' | 'D' | ' ') {
            return Action::Quit;
        }
        match self.modal {
            Modal::Help => {
                self.modal = Modal::None;
                return Action::None;
            }
            Modal::Confirm(id) => {
                self.modal = Modal::None;
                if !matches!(key, 'y' | 'Y') {
                    self.status = "delete cancelled".into();
                } else if !self.can_confirm() {
                    // A resize may have hidden the question between the two keys.
                    self.status =
                        "delete refused: the terminal is too small to show the confirmation".into();
                } else {
                    return Action::Delete(id);
                }
                return Action::None;
            }
            Modal::Filter => {
                self.filter_key(t, key, mods);
                return Action::None;
            }
            Modal::None => {}
        }
        self.status.clear();
        let page = (self.page() as isize - 1).max(1);
        match key {
            'q' => return Action::Quit,
            input::PAGE_UP => self.step(-page),
            'u' if ctrl => self.step(-page),
            'j' | input::DOWN => self.step(1),
            'k' | input::UP => self.step(-1),
            input::PAGE_DOWN => self.step(page),
            input::HOME => self.step(isize::MIN),
            input::END | 'G' => self.step(isize::MAX),
            input::ENTER | 'l' | input::RIGHT => return self.open(t),
            input::BACKSPACE | 'h' | input::LEFT => return self.up(t),
            's' => self.sort_by(t, Sort::Size, true),
            'A' => self.sort_by(t, Sort::Apparent, true),
            'n' => self.sort_by(t, Sort::Name, false),
            'C' => self.sort_by(t, Sort::Count, true),
            'a' => {
                self.cfg.apparent = !self.cfg.apparent;
                self.sort = if self.cfg.apparent {
                    Sort::Apparent
                } else {
                    Sort::Size
                };
                self.refresh(t);
            }
            'g' => {
                self.bars = match self.bars {
                    Bars::Both => Bars::Bar,
                    Bars::Bar => Bars::Percent,
                    Bars::Percent => Bars::Off,
                    Bars::Off => Bars::Both,
                }
            }
            't' => {
                self.dirs_first = !self.dirs_first;
                self.refresh(t);
            }
            '/' => self.modal = Modal::Filter,
            '?' => self.modal = Modal::Help,
            'r' if self.cfg.imported => {
                self.status = "imported snapshot: rescan disabled".into();
            }
            'r' => return Action::Rescan,
            'd' if self.cfg.read_only => {
                self.status = "read-only mode: delete disabled".into();
            }
            'd' if !self.can_confirm() => {
                self.status = format!(
                    "delete refused: the terminal is too small to show the confirmation \
                     (need {}x{})",
                    CONFIRM.0, CONFIRM.1
                );
            }
            'd' => {
                if let Some(id) = self.selected() {
                    self.modal = Modal::Confirm(id);
                }
            }
            input::ESCAPE if self.filter.is_empty() => return Action::Quit,
            input::ESCAPE => {
                self.filter.clear();
                self.refresh(t);
            }
            _ => {}
        }
        Action::None
    }

    fn paint(&self, g: &mut Grid, t: &Tree, scan: Option<&Running>, ms: u64) {
        g.clear();
        if self.lines < 4 || self.cols < 20 {
            return;
        }
        self.paint_header(g, t, scan.is_some());
        match scan {
            Some(s) => self.paint_scan(g, s),
            None => self.paint_totals(g, t, ms),
        }
        for line in 0..self.lines - 3 {
            if self.scroll + line < self.total() {
                self.paint_row(g, t, self.scroll + line, line + 2);
            }
        }
        self.paint_footer(g, t);
        if let Some(s) = scan.filter(|_| self.modal != Modal::Filter) {
            self.paint_slow(g, s);
        }
        match self.modal {
            Modal::Help if self.lines >= 14 && self.cols >= 50 => paint_help(g),
            Modal::Confirm(id) if self.can_confirm() => self.paint_confirm(g, t, id),
            _ => {}
        }
    }

    fn paint_header(&self, g: &mut Grid, t: &Tree, scanning: bool) {
        let bar = ink(MAIN, Some(CHROME), BOLD);
        let pill = ink(PILL, Some(CHROME), 0);
        g.fill(0, 0, self.cols, 1, bar);
        let mut badge = String::new();
        if scanning {
            badge.push_str("  ● scanning");
        }
        if self.cfg.imported {
            badge.push_str("  [snapshot]");
        } else if self.cfg.read_only {
            badge.push_str("  [read-only]");
        }
        let key = match self.sort {
            Sort::Size => "size",
            Sort::Apparent => "apparent",
            Sort::Name => "name",
            Sort::Count => "count",
        };
        let unit = if self.cfg.apparent {
            "apparent"
        } else {
            "disk"
        };
        let tag = format!(" {unit} · {key}{} ", if self.desc { "↓" } else { "↑" });
        // The sort tag and the badge keep their places and the path is cut to what is left.
        let (tw, bw) = (text::width(&tag), text::width(&badge));
        let tag_x = if self.cols > tw + 2 {
            self.cols - tw - 1
        } else {
            self.cols
        };
        let badge_x = if bw > 0 && tag_x > bw + 2 {
            tag_x - bw
        } else {
            self.cols
        };
        let path = human(&t.path(self.dir));
        g.put_str(0, 0, badge_x.min(tag_x), &format!(" hdu  {path}"), bar);
        g.put_str(badge_x, 0, bw, &badge, pill);
        g.put_str(tag_x, 0, tw, &tag, pill);
    }

    fn paint_totals(&self, g: &mut Grid, t: &Tree, ms: u64) {
        let c = &t.count;
        let size = size_string(t.size(self.dir, self.cfg.apparent), self.cfg.si);
        let mut s = format!(
            " Total {size}  ·  Items {}  ·  Files {}",
            t.items(self.dir),
            c.files
        );
        if c.symlinks > 0 {
            s += &format!("  ·  Symlinks {}", c.symlinks);
        }
        s += &format!("  ·  Dirs {}", c.dirs);
        if c.errors > 0 {
            s += &format!("  ·  Err {}", c.errors);
        }
        s += &format!("  ({ms}ms)");
        if !self.filter.is_empty() {
            s += &format!("  ·  /{}/", self.filter);
        }
        let style = ink(MUTED, None, 0);
        g.fill(0, 1, self.cols, 1, style);
        g.put_str(0, 1, self.cols, &s, style);
    }

    fn paint_scan(&self, g: &mut Grid, s: &Running) {
        let p = &s.progress;
        let text = format!(
            " ● scanning {}  ·  {}  ·  Files {}  ·  Dirs {}  ({}s)",
            human(&s.root),
            size_string(p.bytes.load(Relaxed), self.cfg.si),
            p.files.load(Relaxed),
            p.dirs.load(Relaxed),
            s.start.elapsed().as_secs()
        );
        let style = ink(PILL, None, 0);
        g.fill(0, 1, self.cols, 1, style);
        g.put_str(0, 1, self.cols, &text, style);
    }

    fn paint_slow(&self, g: &mut Grid, s: &Running) {
        let Some((since, path)) = s.progress.oldest() else {
            return;
        };
        let held = since.elapsed();
        if held < SLOW {
            return;
        }
        let mut text = format!(
            " slow: {} ({}s in the kernel) · q quits now",
            human(&path),
            held.as_secs()
        );
        if cfg!(target_os = "macos") && path.windows(9).any(|w| w == b"/Library/") {
            text += " · Full Disk Access may be missing";
        }
        let style = ink(AMBER, Some(CHROME), BOLD);
        g.fill(0, self.lines - 1, self.cols, 1, style);
        g.put_str(0, self.lines - 1, self.cols, &text, style);
    }

    fn paint_row(&self, g: &mut Grid, t: &Tree, index: usize, y: usize) {
        let cols = self.cols;
        let sel = index == self.cursor;
        let bg = sel.then_some(SELECTED);
        if sel {
            g.fill(0, y, cols, 1, ink(MAIN, bg, 0));
            g.put_str(0, y, 1, "▍", ink(BLUE, bg, BOLD));
        }
        if self.has_parent && index == 0 {
            g.put_str(2, y, cols - 2, "           /..", ink(BLUE, bg, BOLD));
            return;
        }
        let id = self.rows[index - self.has_parent as usize];
        let n = t.node(id);
        let (f, kind) = (n.flags, n.flags.kind());
        let excluded = f.excl() != Excl::None;
        let badge = if f.has(READ_ERR) {
            "!"
        } else if excluded {
            "e"
        } else if f.has(HARDLINK) {
            "H"
        } else if kind == Kind::Symlink {
            "@"
        } else if f.has(DATALESS) {
            "o"
        } else if f.has(COMPRESSED) {
            "z"
        } else {
            " "
        };
        let hue = if f.has(READ_ERR) { RED } else { AMBER };
        g.put_str(1, y, 1, badge, ink(hue, bg, 0));
        let size = t.size(id, self.cfg.apparent);
        let all = t.size(self.dir, self.cfg.apparent);
        let figures = ink(if sel { MAIN } else { MUTED }, bg, 0);
        let text = format!("{:>10}", size_string(size, self.cfg.si));
        let mut x = g.put_str(2, y, 10, &text, figures) + 2;
        let milli = scale_ratio(size, all, 1000, false).min(1000);
        let bar = |g: &mut Grid, x| {
            let color = match milli {
                500.. => RED,
                200.. => AMBER,
                50.. => GREEN,
                _ => BLUE,
            };
            let track = if sel { 0x2A3648 } else { 0x1B202C };
            let mut b = vec![];
            put_bar(&mut b, milli, 10);
            g.put_str(
                x,
                y,
                10,
                &String::from_utf8_lossy(&b),
                ink(color, Some(track), 0),
            );
        };
        let percent = |g: &mut Grid, x| {
            let mut b = vec![];
            put_pct(&mut b, size, all);
            g.put_str(x, y, 6, &String::from_utf8_lossy(&b), figures) + 2
        };
        match self.bars {
            Bars::Both if x + 19 < cols => {
                bar(g, x);
                x = percent(g, x + 11);
            }
            Bars::Bar if x + 12 < cols => {
                bar(g, x);
                x += 12;
            }
            Bars::Percent => x = percent(g, x),
            _ => {}
        }
        let is_dir = kind == Kind::Dir;
        let color = if f.has(READ_ERR) {
            RED
        } else if excluded {
            MUTED
        } else if is_dir {
            BLUE
        } else if kind == Kind::Symlink {
            TEAL
        } else {
            MAIN
        };
        let attr = if is_dir || f.has(READ_ERR) { BOLD } else { 0 };
        let name = format!("{}{}", if is_dir { "/" } else { "" }, human(t.name(id)));
        g.put_str(x, y, cols.saturating_sub(x), &name, ink(color, bg, attr));
    }

    fn paint_footer(&self, g: &mut Grid, t: &Tree) {
        let (text, color) = match self.modal {
            Modal::Filter => (
                format!(" /{}▏  (Enter keep · Esc clear)", self.filter),
                MAIN,
            ),
            Modal::Confirm(id) => (
                format!(
                    " Delete '{}'?  [y] confirm  [n/Esc] cancel",
                    human(t.name(id))
                ),
                RED,
            ),
            Modal::Help => (" Help — press any key to close".into(), PILL),
            Modal::None if !self.status.is_empty() => (format!(" {}", self.status), AMBER),
            Modal::None => (
                " j/k move · Enter open · h/Bksp up · s/n/C/a sort · g bar · / filter · d del · \
                 r rescan · ? help · q/Esc quit"
                    .into(),
                MUTED,
            ),
        };
        let style = ink(color, Some(CHROME), 0);
        g.fill(0, self.lines - 1, self.cols, 1, style);
        g.put_str(0, self.lines - 1, self.cols, &text, style);
    }

    fn paint_confirm(&self, g: &mut Grid, t: &Tree, id: Id) {
        let w = if self.cols > 58 { 54 } else { self.cols - 4 };
        let edge = ink(RED, Some(CHROME), BOLD);
        let (x, y) = paint_box(g, w, 7, " Confirm Delete ", edge);
        let what = if t.is_dir(id) { "directory" } else { "entry" };
        let size = size_string(t.size(id, self.cfg.apparent), self.cfg.si);
        let ask = format!("Delete {what} '{}' ({size})?", human(t.name(id)));
        g.put_str(x, y + 2, w - 4, &ask, ink(MAIN, Some(CHROME), 0));
        let keys = "[y] Permanently delete    [n / Esc] Cancel";
        g.put_str(x, y + 4, w - 4, keys, edge);
    }
}

fn ink(fg: u32, bg: Color, attr: u16) -> Style {
    Style {
        fg: Some(fg),
        bg,
        attr,
    }
}

/// Draws a centred box and returns where its text starts and its top row.
fn paint_box(g: &mut Grid, w: usize, h: usize, title: &str, edge: Style) -> (usize, usize) {
    let (x, y) = ((g.cols - w) / 2, (g.rows - h) / 2);
    g.fill(x, y, w, h, ink(MAIN, Some(CHROME), 0));
    g.frame(x, y, w, h, edge);
    g.put_str(x + 2, y, w - 4, title, edge);
    (x + 2, y)
}

fn paint_help(g: &mut Grid) {
    const LINES: [&str; 9] = [
        "j/k, Up/Down    move selection",
        "Enter/l/Right   open directory",
        "h/Bksp/Left     parent dir (climbs to /)",
        "s / A / n / C   sort size/app/name/count",
        "a / t           toggle apparent / dirs-1st",
        "g               cycle heat bar / percent",
        "/               live substring filter",
        "d / r           delete (y/N) / rescan",
        "? / q           toggle help / quit",
    ];
    let edge = ink(BLUE, Some(CHROME), BOLD);
    let (x, y) = paint_box(g, 48, 12, " hdu keys ", edge);
    for (i, l) in LINES.iter().enumerate() {
        g.put_str(x, y + 1 + i, 44, l, ink(MAIN, Some(CHROME), 0));
    }
}

/// Deletes one entry, reaching it from the root without following any symlink on the way.
fn delete(t: &Tree, id: Id) -> Result<(), String> {
    let name = t.name(id);
    if id == ROOT || matches!(name, b"" | b"." | b"..") {
        return Err("the root cannot be deleted".into());
    }
    let mut dirs = vec![];
    let mut p = t.node(id).parent;
    while p != ROOT {
        dirs.push(p);
        p = t.node(p).parent;
    }
    let run = || -> Result<bool, i32> {
        let mut fd = sys::open_dir(&t.root, t.follow_root)?;
        for d in dirs.iter().rev() {
            fd = sys::open_dir_at(fd.as_raw_fd(), &sys::cstr(t.name(*d))?, false)?;
        }
        let name = sys::cstr(name)?;
        if sys::stat_at(fd.as_raw_fd(), &name, false)?.kind != t.node(id).flags.kind() {
            return Ok(false);
        }
        sys::remove_tree(fd.as_raw_fd(), &name).map(|()| true)
    };
    match run() {
        Ok(true) => Ok(()),
        Ok(false) => Err("the entry changed on disk".into()),
        Err(e) => Err(format!("errno {e} ({})", errno_name(e))),
    }
}

/// The C name of the errors a deletion can meet, or the system's text for any other.
fn errno_name(e: i32) -> String {
    let name = match e {
        libc::EACCES => "EACCES",
        libc::EPERM => "EPERM",
        libc::ENOENT => "ENOENT",
        libc::ENOTDIR => "ENOTDIR",
        libc::ELOOP => "ELOOP",
        libc::ENOTEMPTY => "ENOTEMPTY",
        libc::EBUSY => "EBUSY",
        libc::EROFS => "EROFS",
        libc::EIO => "EIO",
        _ => return sys::strerror(e),
    };
    name.into()
}

/// A scan on its own thread.
struct Running {
    progress: Arc<Progress>,
    done: mpsc::Receiver<scan::Scan>,
    start: Instant,
    /// Path shown while the scan runs, and the bytes that were passed to it.
    root: Vec<u8>,
    raw: Vec<u8>,
    /// Name to select afterwards when the scan climbs to a parent directory.
    leaf: Option<Vec<u8>>,
}

impl Running {
    fn start(root: Vec<u8>, raw: Vec<u8>, leaf: Option<Vec<u8>>, opts: &Arc<Opts>) -> Running {
        let progress = Arc::new(Progress::default());
        let (tx, done) = mpsc::channel();
        let (p, o, r) = (progress.clone(), opts.clone(), raw.clone());
        std::thread::spawn(move || {
            let _ = tx.send(scan::scan(&r, &o, Some(&p)));
        });
        Running {
            progress,
            done,
            start: Instant::now(),
            root,
            raw,
            leaf,
        }
    }

    /// Nanoseconds until the next frame.
    fn paint_gap(&self) -> u64 {
        // Frequent at first, so that a fast scan appears to finish at once.
        let early = self.start.elapsed() < Duration::from_millis(200);
        if early { 8_000_000 } else { 40_000_000 }
    }
}

/// Resolves `.` and `..` by name only, as the path shown in the header.
fn absolute(path: &[u8]) -> Vec<u8> {
    use std::os::unix::ffi::OsStringExt;
    let mut full = vec![];
    if path.first() != Some(&b'/') {
        full = std::env::current_dir().map_or(vec![], |p| p.into_os_string().into_vec());
        full.push(b'/');
    }
    full.extend_from_slice(path);
    let mut parts: Vec<&[u8]> = vec![];
    for p in full.split(|b| *b == b'/') {
        match p {
            b"" | b"." => {}
            b".." => drop(parts.pop()),
            p => parts.push(p),
        }
    }
    [&b"/"[..], &parts.join(&b'/')].concat()
}

/// Runs the browser over an imported tree, or over a scan of `raw`. Returns the errno of a
/// first scan that found no root.
pub fn run(
    imported: Option<Tree>,
    cfg: Config,
    raw: &[u8],
    opts: Opts,
    typed: Option<u8>,
) -> Result<(), i32> {
    let opts = Arc::new(Opts {
        reserve: scan::TUI_RESERVE,
        ..opts
    });
    let mut host = Host::open()?;
    let mut b = Browser::new(cfg);
    let mut root = (absolute(raw), raw.to_vec());
    let mut ms = 0;
    let mut first = imported.is_none();
    let mut scan = first.then(|| Running::start(root.0.clone(), root.1.clone(), None, &opts));
    let mut tree = imported.unwrap_or_else(|| Tree::new(&root.0, 0, 0, 0, 0, 0));
    // A rescan or climb asked for while another scan was still running.
    let mut pending = Action::None;
    let size = host.size();
    (b.cols, b.lines) = (size.0 as usize, size.1 as usize);
    let mut g = Grid::new(b.cols, b.lines);
    let mut encoder = Encoder::new(true);
    let mut frame = vec![];
    let mut keys = InputStream::new();
    let mut received = vec![];
    let mut typed = typed;
    let (mut dirty, mut next_paint) = (true, 0);
    b.at_top = root.0 == b"/";
    b.refresh(&tree);
    loop {
        if let Some(s) = &scan
            && let Ok(done) = s.done.try_recv()
        {
            dirty = true;
            let Some(s) = scan.take() else { continue };
            match done.error {
                _ if s.progress.cancel.load(Relaxed) => {}
                Some(_) if s.leaf.is_some() => {
                    b.status = format!("cannot open parent '{}'", human(&s.root));
                }
                Some(RootError::Missing(e) | RootError::Unreadable(e)) if first => return Err(e),
                _ => {
                    tree = done.tree;
                    ms = done.ms;
                    b.at_top = s.root == b"/";
                    root = (s.root, s.raw);
                    first = false;
                    b.dir = ROOT;
                    b.anchor = None;
                    (b.cursor, b.scroll) = (0, 0);
                    if matches!(b.modal, Modal::Confirm(_)) {
                        b.modal = Modal::None;
                    }
                    if s.leaf.is_some() {
                        b.filter.clear();
                        b.want = s.leaf;
                    }
                    if b.status.starts_with("restarting") || b.status.starts_with("climbing") {
                        b.status.clear();
                    }
                    b.rows.clear();
                    b.refresh(&tree);
                }
            }
        }
        if scan.is_none() && pending != Action::None {
            dirty = true;
            let (path, raw) = root.clone();
            scan = if pending == Action::Climb {
                let cut = path.iter().rposition(|c| *c == b'/').unwrap_or(0);
                let parent = path[..cut.max(1)].to_vec();
                let leaf = path[cut + 1..].to_vec();
                Some(Running::start(parent.clone(), parent, Some(leaf), &opts))
            } else {
                Some(Running::start(path, raw, None, &opts))
            };
            pending = Action::None;
        }
        let now = host.now();
        if dirty || scan.is_some() && now >= next_paint {
            b.paint(&mut g, &tree, scan.as_ref(), ms);
            frame.clear();
            encoder.diff(&mut g, &mut frame);
            if !host.write(&frame) {
                return Ok(());
            }
            dirty = false;
            next_paint = now + scan.as_ref().map_or(0, Running::paint_gap);
        }
        keys.compact(&mut received);
        let ends = [keys.deadline, if scan.is_some() { next_paint } else { 0 }];
        let deadline = ends.into_iter().filter(|d| *d != 0).min().unwrap_or(0);
        host.sync_deadline(keys.deadline);
        let mut bytes = [0; 128];
        let (n, report) = match typed.take() {
            Some(b) => {
                bytes[0] = b;
                (1, false)
            }
            None => match host.read(deadline, &mut bytes) {
                Input::Bytes(n) => (n, false),
                Input::Report(n) => (n, true),
                Input::Timeout => (0, false),
                Input::Closed => return Ok(()),
            },
        };
        received.extend_from_slice(&bytes[..n]);
        while let Some(event) = keys.decode(&received, host.now(), report) {
            dirty = true;
            if let Event::Resize { cols, rows, .. } = event {
                (b.cols, b.lines) = (
                    if cols > 0 { cols } else { 80 },
                    if rows > 0 { rows } else { 24 },
                );
                g.resize(b.cols, b.lines);
                encoder.redraw(&mut g);
                b.refresh(&tree);
                continue;
            }
            match b.event(&tree, event) {
                Action::None => {}
                Action::Quit => {
                    if let Some(s) = scan {
                        s.progress.cancel.store(true, Relaxed);
                        let _ = s.done.recv_timeout(QUIT_GRACE);
                    }
                    // The process exits next, which also ends a scan stuck in the kernel.
                    return Ok(());
                }
                Action::Delete(_) if scan.is_some() => {
                    b.status = "delete waits for the scan to finish".into();
                }
                Action::Delete(id) => {
                    let name = human(tree.name(id));
                    match delete(&tree, id) {
                        Ok(()) => {
                            tree.delete(id);
                            b.refresh(&tree);
                            b.status = format!("deleted {name}");
                        }
                        Err(e) => b.status = format!("delete failed: {e}"),
                    }
                }
                a @ (Action::Rescan | Action::Climb) => {
                    pending = a;
                    let Some(s) = &scan else { break };
                    s.progress.cancel.store(true, Relaxed);
                    b.status = if a == Action::Climb {
                        "climbing once the scan stops...".into()
                    } else {
                        "restarting the scan...".into()
                    };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_normalized_by_name() {
        assert_eq!(absolute(b"/a/./b//../c/"), b"/a/c");
        assert_eq!(absolute(b"/.."), b"/");
    }
}
