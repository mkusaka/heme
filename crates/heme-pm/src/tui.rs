//! The interactive list: a header line, the rows, an optional detail pane, and a footer.
use crate::procs::*;
use crate::sys;
use crate::term::{self, *};
use crate::text::*;
use crate::view::*;
use std::time::{Duration, Instant};

const LIST_TOP: usize = 1;
const DETAIL_ROWS: usize = 9;
const DETAIL_MIN: usize = 20;
const MIN_SIZE: (usize, usize) = (40, 8);
const HINTS: [(&str, &str); 9] = [
    ("↑↓", "move"),
    ("/", "filter"),
    ("s", "sort"),
    ("x", "signal"),
    ("↵", "detail"),
    ("t", "tree"),
    ("K", "kernel"),
    ("q", "quit"),
    ("r", "reverse"),
];

#[derive(Clone, Copy, PartialEq)]
enum Modal {
    None,
    Filter,
    /// Picking a signal for one process. A pid with another start time is another process.
    Signal {
        pid: u32,
        start: Start,
        choice: usize,
    },
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    None,
    Quit,
    Send(u32, Start, usize),
}

#[derive(Clone, Copy)]
struct Palette {
    strong: Color,
    text: Color,
    muted: Color,
    faint: Color,
    accent: Color,
    sel: Color,
    /// Calm, warm, and hot.
    heat: [u32; 3],
    mono: bool,
}

const DARK: Palette = Palette {
    strong: Some(0xF3F4F6),
    text: Some(0xD1D5DB),
    muted: Some(0x9CA3AF),
    faint: Some(0x6B7280),
    accent: Some(0x60A5FA),
    sel: Some(0x1F2937),
    heat: [0x34D399, 0xFBBF24, 0xF87171],
    mono: false,
};
const LIGHT: Palette = Palette {
    strong: Some(0x111827),
    text: Some(0x1F2937),
    muted: Some(0x4B5563),
    faint: Some(0x9CA3AF),
    accent: Some(0x2563EB),
    sel: Some(0xE5E7EB),
    heat: [0x059669, 0xB45309, 0xDC2626],
    mono: false,
};
const MONO: Palette = Palette {
    strong: None,
    text: None,
    muted: None,
    faint: None,
    accent: None,
    sel: None,
    heat: [0; 3],
    mono: true,
};

impl Palette {
    /// The colour of an intensity from 0 to 1000.
    fn heat(&self, t: u64) -> Color {
        if self.mono {
            return None;
        }
        let t = t.min(1000);
        let (a, b, t) = if t <= 500 {
            (self.heat[0], self.heat[1], t * 2)
        } else {
            (self.heat[1], self.heat[2], (t - 500) * 2)
        };
        let mix = |shift: u32| {
            let part = |c: u32| (c >> shift & 255) as u64;
            (((part(a) * (1000 - t) + part(b) * t) / 1000) as u32) << shift
        };
        Some(mix(16) | mix(8) | mix(0))
    }

    /// Secondary text, which is dim when there are no colours to tell it apart.
    fn faded(&self, sel: bool) -> Style {
        let mut s = self.ink(self.faint, sel);
        s.attr |= if self.mono { DIM } else { 0 };
        s
    }

    fn ink(&self, fg: Color, sel: bool) -> Style {
        Style {
            fg,
            bg: if sel { self.sel } else { None },
            attr: if sel && self.mono { REVERSE } else { 0 },
        }
    }

    fn bold(&self, fg: Color, sel: bool) -> Style {
        let mut s = self.ink(fg, sel);
        s.attr |= BOLD;
        s
    }
}

/// Position and width of one column. Width 0 hides it.
#[derive(Clone, Copy)]
struct Col(usize, usize);

struct Columns {
    pid: Col,
    user: Col,
    cpu: Col,
    mem: Col,
    rss: Col,
    threads: Col,
    state: Col,
    age: Col,
    cmd: Col,
}

impl Columns {
    /// Less important columns go first as the window narrows.
    fn new(w: usize) -> Columns {
        let mut x = 1;
        let mut place = |w: usize| {
            let c = Col(x, w);
            x += if w > 0 { w + 2 } else { 0 };
            c
        };
        let when = |min: usize, width: usize| if w >= min { width } else { 0 };
        Columns {
            pid: place(7),
            user: place(if w >= 100 { 10 } else { when(54, 8) }),
            cpu: place(5),
            mem: place(when(65, 5)),
            rss: place(5),
            threads: place(when(100, 4)),
            state: place(when(74, 1)),
            age: place(when(90, 6)),
            cmd: Col(x, w.saturating_sub(x)),
        }
    }
}

struct Ui {
    view: View,
    rows: Vec<Row>,
    lines: Vec<Line>,
    totals: Totals,
    load: Option<[u64; 3]>,
    cursor: usize,
    scroll: usize,
    /// The process the cursor follows. `None` keeps the cursor on the first line.
    pinned: Option<u32>,
    modal: Modal,
    /// The last result and whether it was an error.
    status: Option<(String, bool)>,
    cols: usize,
    height: usize,
    show_detail: bool,
    detail: Option<(u32, Detail)>,
    pal: Palette,
    home: String,
}

impl Ui {
    fn detail_visible(&self) -> bool {
        self.show_detail && self.height >= DETAIL_MIN
    }

    fn page(&self) -> usize {
        let used = LIST_TOP
            + 1
            + if self.detail_visible() {
                DETAIL_ROWS
            } else {
                0
            };
        self.height.saturating_sub(used).max(1)
    }

    fn follow(&mut self) {
        let page = self.page();
        self.scroll = self
            .scroll
            .min(self.cursor)
            .max((self.cursor + 1).saturating_sub(page))
            .min(self.lines.len().saturating_sub(page));
    }

    fn cursor_row(&self) -> Option<&Row> {
        self.lines.get(self.cursor).map(|l| &self.rows[l.row])
    }

    fn pin(&mut self, at: usize) {
        self.cursor = at;
        self.pinned = self.cursor_row().map(|r| r.p.pid);
        self.follow();
    }

    fn rearrange(&mut self) {
        self.lines = arrange(&self.rows, &self.view);
        let Some(pid) = self.pinned else {
            self.cursor = 0;
            return self.follow();
        };
        let found = self
            .lines
            .iter()
            .position(|l| self.rows[l.row].p.pid == pid);
        self.cursor = found.unwrap_or(self.cursor.min(self.lines.len().saturating_sub(1)));
        if found.is_none() {
            // The process left, so the cursor stays with whatever took its place.
            self.pinned = self.cursor_row().map(|r| r.p.pid);
        }
        self.follow();
    }

    fn step(&mut self, by: isize) {
        if !self.lines.is_empty() {
            let at = self.cursor.saturating_add_signed(by);
            self.pin(at.min(self.lines.len() - 1));
        }
    }

    fn find(&self, pid: u32, start: Start) -> Option<&Row> {
        self.rows
            .iter()
            .find(|r| r.p.pid == pid && r.p.start == start)
    }

    fn event(&mut self, e: Event) -> Action {
        let (key, ctrl) = match e {
            Event::Key { key, ctrl, .. } => (key, ctrl),
            Event::ScrollUp => {
                self.step(-3);
                return Action::None;
            }
            Event::ScrollDown => {
                self.step(3);
                return Action::None;
            }
            Event::Click { row } if self.modal == Modal::None => {
                if row >= LIST_TOP && row < LIST_TOP + self.page() {
                    let at = self.scroll + row - LIST_TOP;
                    if at < self.lines.len() {
                        self.pin(at);
                    }
                }
                return Action::None;
            }
            Event::Background { light } if !self.pal.mono => {
                self.pal = if light { LIGHT } else { DARK };
                return Action::None;
            }
            _ => return Action::None,
        };
        if ctrl && key == Key::Char('c') {
            return Action::Quit;
        }
        match self.modal {
            Modal::Filter => {
                self.filter_key(key);
                Action::None
            }
            Modal::Signal { pid, start, choice } => self.signal_key(key, pid, start, choice),
            Modal::None => self.list_key(key),
        }
    }

    fn filter_key(&mut self, key: Key) {
        match key {
            Key::Esc => {
                self.view.filter.clear();
                self.modal = Modal::None;
            }
            Key::Enter => self.modal = Modal::None,
            Key::Backspace => drop(self.view.filter.pop()),
            Key::Char(c) if !is_hazard(c) && !('\u{e000}'..='\u{f8ff}').contains(&c) => {
                self.view.filter.push(c);
            }
            _ => {}
        }
        self.rearrange();
    }

    fn signal_key(&mut self, key: Key, pid: u32, start: Start, choice: usize) -> Action {
        let n = SIGNALS.len();
        let pick = |choice| Modal::Signal { pid, start, choice };
        match key {
            Key::Esc | Key::Char('q' | 'n') => self.modal = Modal::None,
            Key::Left | Key::Up | Key::Char('h' | 'k') => self.modal = pick((choice + n - 1) % n),
            Key::Right | Key::Down | Key::Tab | Key::Char('l' | 'j') => {
                self.modal = pick((choice + 1) % n);
            }
            Key::Char(c @ '1'..='6') => self.modal = pick(c as usize - '1' as usize),
            Key::Enter | Key::Char('y') => {
                self.modal = Modal::None;
                // Nothing is sent that the footer could not show.
                let fits = self.cols >= MIN_SIZE.0
                    && self.height >= MIN_SIZE.1
                    && signal_layout(self.cols, 0, pid, choice).is_some();
                if !fits {
                    self.status = Some(("window too small, nothing sent".into(), true));
                } else if self.find(pid, start).is_none() {
                    self.status = Some((GONE.into(), true));
                } else {
                    return Action::Send(pid, start, choice);
                }
            }
            _ => {}
        }
        Action::None
    }

    fn list_key(&mut self, key: Key) -> Action {
        let page = self.page() as isize;
        match key {
            Key::Char('q') => return Action::Quit,
            Key::Esc => {
                if !self.view.filter.is_empty() {
                    self.view.filter.clear();
                    self.rearrange();
                } else if self.status.take().is_none() {
                    return Action::Quit;
                }
                return Action::None;
            }
            _ => self.status = None,
        }
        match key {
            Key::Up | Key::Char('k') => self.step(-1),
            Key::Down | Key::Char('j') => self.step(1),
            Key::PageUp => self.step(-page),
            Key::PageDown | Key::Char(' ') => self.step(page),
            Key::Home | Key::Char('g') => {
                self.cursor = 0;
                self.pinned = None;
                self.follow();
            }
            Key::End | Key::Char('G') => self.step(isize::MAX),
            Key::Char('s') => {
                self.view.sort = self.view.sort.next();
                self.view.reverse = false;
                self.rearrange();
            }
            Key::Char('r') => {
                self.view.reverse = !self.view.reverse;
                self.rearrange();
            }
            Key::Char('t') => {
                self.view.tree = !self.view.tree;
                self.rearrange();
            }
            Key::Char('K') => {
                self.view.kernel = !self.view.kernel;
                self.rearrange();
            }
            Key::Char('/' | 'f') => self.modal = Modal::Filter,
            Key::Enter | Key::Char('d') => {
                self.show_detail = !self.show_detail;
                self.pin(self.cursor);
            }
            Key::Char('x') | Key::Delete | Key::F(9) => {
                // Pinned first, so that a re-sort cannot move another process under the picker.
                self.pin(self.cursor);
                if let Some(p) = self.cursor_row().map(|r| &r.p) {
                    self.modal = Modal::Signal {
                        pid: p.pid,
                        start: p.start,
                        choice: 0,
                    };
                }
            }
            _ => {}
        }
        Action::None
    }

    fn paint(&self) -> Grid {
        let mut g = Grid::new(self.cols, self.height);
        if self.cols < MIN_SIZE.0 || self.height < MIN_SIZE.1 {
            let style = self.pal.ink(self.pal.muted, false);
            g.put(1, 0, self.cols, "hpm needs a bigger window", style);
            return g;
        }
        self.paint_list(&mut g);
        if self.detail_visible() {
            self.paint_detail(&mut g);
        }
        self.paint_footer(&mut g);
        g
    }

    fn paint_list(&self, g: &mut Grid) {
        let (p, c) = (&self.pal, Columns::new(self.cols));
        let v = &self.view;
        let arrow = if v.sort.descending() != v.reverse {
            "↓"
        } else {
            "↑"
        };
        // The memory column can be hidden while it is sorted by; its figures are then in rss.
        let rss_sort = if c.mem.1 == 0 { Some(Sort::Mem) } else { None };
        let mut head = |col: Col, name: &str, idle: &str, sort: Option<Sort>, right: bool| {
            let lit = sort == Some(v.sort);
            let (text, style) = if lit {
                (format!("{name} {arrow}"), p.bold(p.accent, false))
            } else {
                (idle.to_owned(), p.faded(false))
            };
            // Narrow titles may use the gap on their left.
            let Col(x, w) = col;
            let (x, w) = if right {
                (x - 2.min(x), w + 2.min(x))
            } else {
                (x, w)
            };
            if col.1 > 0 {
                put_cell(g, Col(x, w), 0, &text, style, right);
            }
        };
        head(c.pid, "pid", "pid", Some(Sort::Pid), true);
        head(c.user, "user", "user", None, false);
        head(c.cpu, "cpu", "cpu%", Some(Sort::Cpu), true);
        head(c.mem, "mem", "mem%", Some(Sort::Mem), true);
        head(c.rss, "rss", "rss", rss_sort, true);
        head(c.threads, "thr", "thr", None, true);
        head(c.state, "s", "s", None, false);
        head(c.age, "age", "age", Some(Sort::Start), true);
        head(c.cmd, "command", "command", Some(Sort::Name), false);
        for y in 0..self.page().min(self.lines.len() - self.scroll) {
            self.paint_row(g, &c, self.scroll + y, LIST_TOP + y);
        }
        if self.lines.is_empty() {
            let msg = if v.filter.is_empty() {
                "no processes".into()
            } else {
                format!("nothing matches \"{}\"", fit(&visible(&v.filter), 40))
            };
            g.put(1, LIST_TOP + 1, self.cols, &msg, p.ink(p.muted, false));
        }
    }

    fn paint_row(&self, g: &mut Grid, c: &Columns, index: usize, y: usize) {
        let p = &self.pal;
        let line = &self.lines[index];
        let r = &self.rows[line.row];
        let sel = index == self.cursor;
        if sel {
            g.fill(0, y, self.cols, 1, p.ink(p.text, true));
            if !p.mono {
                g.put(0, y, 1, "▍", p.bold(p.accent, true));
            }
        }
        let muted = p.ink(p.muted, sel);
        let faint = p.faded(sel);
        let main = p.ink(if sel { p.strong } else { p.text }, sel);
        let or_faint = |zero: bool, style| if zero { faint } else { style };
        let mut cell = |col: Col, s: &str, style: Style, right: bool| {
            if col.1 > 0 {
                put_cell(g, col, y, s, style, right);
            }
        };
        cell(c.pid, &r.p.pid.to_string(), muted, true);
        let user = fit(&visible(&r.user), c.user.1);
        cell(c.user, &user, or_faint(r.p.uid == 0, muted), false);
        let cpu = if r.cpu >= 10_000 {
            (r.cpu / 10).to_string()
        } else {
            tenths(r.cpu)
        };
        cell(
            c.cpu,
            &cpu,
            or_faint(r.cpu == 0, p.ink(p.heat(r.cpu), sel)),
            true,
        );
        let heat = p.ink(p.heat(r.mem.saturating_mul(4)), sel);
        cell(c.mem, &tenths(r.mem), or_faint(r.mem == 0, heat), true);
        let rss = if r.p.rss == 0 {
            "-".into()
        } else {
            bytes(r.p.rss)
        };
        cell(c.rss, &rss, or_faint(r.p.rss == 0, main), true);
        cell(c.threads, &r.p.threads.to_string(), faint, true);
        let state = match r.p.state {
            State::Running => p.bold(p.heat(0), sel),
            State::DiskSleep => p.ink(p.heat(500), sel),
            State::Zombie | State::Dead => p.ink(p.heat(1000), sel),
            State::Stopped | State::Traced => p.ink(p.accent, sel),
            _ => faint,
        };
        cell(c.state, &r.p.state.letter().to_string(), state, false);
        cell(c.age, &age(r.elapsed), faint, true);

        let end = c.cmd.0 + c.cmd.1;
        let mut x = g.put(c.cmd.0, y, c.cmd.1, &line.guide, faint);
        if r.p.args.is_empty() || r.p.kernel {
            g.put(x, y, end - x, &visible(&r.command()), faint);
            return;
        }
        let (program, rest) = split_command(&r.p.args);
        let (dir, base) = split_program(&program);
        let room = if self.cols >= 74 {
            24
        } else {
            (end - x).saturating_sub(width(&base)).min(24)
        };
        if room >= 4 {
            x = g.put(
                x,
                y,
                end - x,
                &short_dir(&tilde(&dir, &self.home), room),
                faint,
            );
        }
        let mut strong = p.ink(p.strong, sel);
        strong.attr |= if sel { BOLD } else { 0 };
        x = g.put(x, y, end - x, &base, strong);
        if x + 1 < end {
            g.put(x + 1, y, end - x - 1, &rest, muted);
        }
    }

    fn paint_detail(&self, g: &mut Grid) {
        let p = &self.pal;
        let top = self.height - DETAIL_ROWS;
        let room = self.cols - 13;
        for x in 1..self.cols - 1 {
            g.put(x, top, 1, "─", p.faded(false));
        }
        let Some(r) = self.cursor_row() else { return };
        let title = format!(" {} ", visible(&r.p.name));
        let x = g.put(3, top, self.cols, &title, p.bold(p.strong, false));
        let muted = p.ink(p.muted, false);
        g.put(x, top, self.cols, &format!("{} ", r.p.pid), muted);
        let text = p.ink(p.text, false);
        let mut line = |row: usize, label: &str, s: &str, style: Style| {
            g.put(1, top + row, self.cols, label, p.faded(false));
            g.put(12, top + row, room, s, style);
        };
        let mut who = visible(&r.user);
        if r.p.uid != r.p.ruid {
            who += &format!(" (started by uid {})", r.p.ruid);
        }
        let facts = format!(
            "parent {}  ·  {who}  ·  {}  ·  {} threads  ·  up {}",
            r.p.ppid,
            r.p.state.name(),
            r.p.threads,
            elapsed(r.elapsed)
        );
        line(1, "process", &facts, text);
        let cmd = visible(&r.command());
        let cut = prefix(&cmd, room);
        let strong = p.ink(p.strong, false);
        line(2, "command", &cmd[..cut], strong);
        line(3, "", &cmd[cut..], strong);
        let Some((_, d)) = self.detail.as_ref().filter(|d| d.0 == r.p.pid) else {
            return;
        };
        let path = |s: &Option<String>| s.as_deref().map_or("–".into(), visible);
        line(4, "cwd", &path(&d.cwd), text);
        line(5, "exe", &path(&d.exe), text);
        let hidden = "not visible to this user";
        let sockets: Vec<String> = d
            .listening
            .iter()
            .map(|s| format!("{} {}", s.proto, s.addr))
            .collect();
        let listening = match d.fds {
            None => hidden.into(),
            Some(_) if sockets.is_empty() => "nothing".into(),
            Some(_) => sockets.join("   "),
        };
        let lit = p.ink(p.heat(0), false);
        line(
            6,
            "listening",
            &listening,
            if sockets.is_empty() { muted } else { lit },
        );
        let files = d.fds.map_or(hidden.into(), |n| {
            let names: Vec<String> = d.files.iter().map(|f| visible(f)).collect();
            let gap = if names.is_empty() { "" } else { "   " };
            format!("{n} open{gap}{}", names.join("  "))
        });
        line(7, "files", &files, muted);
    }

    fn paint_footer(&self, g: &mut Grid) {
        let (p, w, y) = (&self.pal, self.cols, self.height - 1);
        let muted = p.ink(p.muted, false);
        let (key, word) = (p.bold(p.text, false), p.faded(false));
        let pos = match self.lines.len() {
            0 => "0".into(),
            n => format!("{}/{n}", self.cursor + 1),
        };
        let pos_x = (w - 1).saturating_sub(pos.len());
        let limit = pos_x.saturating_sub(2);
        let hint = |g: &mut Grid, x: usize, k: &str, s: &str| {
            let x = g.put(x, y, w, k, key) + 1;
            g.put(x, y, w, s, word) + 2
        };
        if let Modal::Signal { pid, start, choice } = self.modal {
            let Some(lay) = signal_layout(w, limit, pid, choice) else {
                return;
            };
            if lay.position {
                g.put(pos_x, y, w, &pos, muted);
            }
            let name = self.find(pid, start).map(|r| visible(&r.p.name));
            let name = fit(name.as_deref().unwrap_or("gone"), lay.name);
            self.paint_picker(g, &lay, &name, pid, choice, limit);
            return;
        }
        g.put(pos_x, y, w, &pos, muted);
        if self.modal == Modal::Filter {
            let mut x = g.put(0, y, w, "/", p.bold(p.accent, false)) + 1;
            let strong = p.bold(p.strong, false);
            x = g.put(
                x,
                y,
                limit.saturating_sub(x),
                &visible(&self.view.filter),
                strong,
            );
            if x < limit {
                x = g.put(x, y, 1, "▏", p.ink(p.accent, false)) + 2;
            }
            if x + 26 < limit {
                x = hint(g, x, "↵", "keep");
                hint(g, x, "esc", "clear");
            }
            return;
        }
        if let Some((text, bad)) = &self.status {
            let (mark, color) = if *bad {
                ("✗", p.heat(1000))
            } else {
                ("✓", p.heat(0))
            };
            let x = g.put(0, y, w, mark, p.bold(color, false)) + 1;
            g.put(x, y, limit.saturating_sub(x), text, p.ink(p.text, false));
            return;
        }
        let mut x = 0;
        if !self.view.filter.is_empty() {
            x = g.put(x, y, w, "/", p.bold(p.accent, false)) + 1;
            let kept = fit(&visible(&self.view.filter), 24);
            x = g.put(x, y, 24, &kept, p.bold(p.heat(600), false)) + 3;
        }
        let hidden = self.rows.iter().filter(|r| r.p.kernel).count();
        for (k, s) in HINTS {
            let s = match k {
                "K" if !self.view.kernel && hidden > 0 => format!("kernel ({hidden} hidden)"),
                _ => s.into(),
            };
            if x + width(k) + 1 + width(&s) > limit {
                break;
            }
            x = hint(g, x, k, &s);
        }
        self.paint_totals(g, x, limit);
    }

    /// Machine totals before the position, when there is room after the hints.
    fn paint_totals(&self, g: &mut Grid, from: usize, limit: usize) {
        let t = &self.totals;
        let mut parts = vec![
            ("cpu", format!("{}%", tenths(t.cpu))),
            ("mem", format!("{}/{}", bytes(t.used), bytes(t.total))),
        ];
        if let Some(l) = self.load {
            let l = l.map(|v| format!("{}.{:02}", v / 100, v % 100));
            parts.push(("load", l.join(" ")));
        }
        let w: usize = parts.iter().map(|(k, v)| k.len() + v.len() + 4).sum();
        if from + w > limit {
            return;
        }
        let mut x = limit + 2 - w;
        for (k, v) in parts {
            x = g.put(x, self.height - 1, self.cols, k, self.pal.faded(false)) + 1;
            let muted = self.pal.ink(self.pal.muted, false);
            x = g.put(x, self.height - 1, self.cols, &v, muted) + 3;
        }
    }

    fn paint_picker(
        &self,
        g: &mut Grid,
        lay: &SignalLayout,
        name: &str,
        pid: u32,
        choice: usize,
        limit: usize,
    ) {
        let (p, w, y) = (&self.pal, self.cols, self.height - 1);
        let muted = p.ink(p.muted, false);
        let strong = p.bold(p.strong, false);
        let (key, word) = (p.bold(p.text, false), p.faded(false));
        let chosen = Style {
            fg: if p.mono { None } else { Some(p.heat[2]) },
            bg: p.sel,
            attr: BOLD | if p.mono { REVERSE } else { 0 },
        };
        let chip = |i: usize| format!(" {} ", SIGNALS[i].0);
        if !lay.all {
            let mut x = g.put(0, y, w, &chip(choice), chosen) + 1;
            x = g.put(x, y, w, &pid.to_string(), muted) + 1;
            if lay.name > 0 {
                x = g.put(x, y, w, name, strong) + 1;
            }
            g.put(x, y, w, "y/n", key);
            return;
        }
        let mut x = g.put(0, y, w, "signal", word) + 1;
        x = g.put(x, y, w, name, strong) + 1;
        x = g.put(x, y, w, &pid.to_string(), muted) + 3;
        for i in 0..SIGNALS.len() {
            let style = if i == choice { chosen } else { muted };
            x = g.put(x, y, w, &chip(i), style) + 1;
        }
        x += 2;
        if x + 30 < limit {
            for (k, s) in [("←→", "pick"), ("↵", "send"), ("esc", "cancel")] {
                x = g.put(x, y, w, k, key) + 1;
                x = g.put(x, y, w, s, word) + 2;
            }
        }
    }
}

const GONE: &str = "process exited, nothing sent";

fn put_cell(g: &mut Grid, Col(x, w): Col, y: usize, s: &str, style: Style, right: bool) {
    let pad = if right { w.saturating_sub(width(s)) } else { 0 };
    g.put(x + pad, y, w - pad, s, style);
}

struct SignalLayout {
    all: bool,
    position: bool,
    /// Columns for the process name.
    name: usize,
}

/// Fits the picker into the footer. The name shrinks before the signal or the pid is hidden;
/// `None` means that even those do not fit.
fn signal_layout(w: usize, limit: usize, pid: u32, choice: usize) -> Option<SignalLayout> {
    let pid_w = pid.to_string().len();
    let chips: usize = SIGNALS.iter().map(|s| s.0.len() + 3).sum::<usize>() - 1;
    let lay = |all, position, name: usize| SignalLayout {
        all,
        position,
        name: name.min(20),
    };
    let full = 11 + pid_w + chips;
    if full + 4 <= limit {
        return Some(lay(true, true, limit - full));
    }
    let bare = SIGNALS[choice].0.len() + 2 + 1 + pid_w + 1 + 3;
    if bare + 9 <= limit {
        Some(lay(false, true, limit - bare - 1))
    } else if bare + 2 <= w {
        Some(lay(false, false, w - bare - 1))
    } else {
        (bare <= w).then(|| lay(false, false, 0))
    }
}

/// The program, unescaped, and the rest of the command line, escaped. A title rewritten as one
/// word (`chrome --type=renderer`) splits at its first ` -`.
fn split_command(args: &[String]) -> (String, String) {
    if let [only] = args {
        return match only.find(" -").filter(|i| *i > 0) {
            Some(i) => (only[..i].into(), visible(&only[i + 1..])),
            None => (only.clone(), String::new()),
        };
    }
    let rest: Vec<String> = args[1..].iter().map(|a| visible(a)).collect();
    (args[0].clone(), rest.join(" "))
}

/// Directory and file name, escaped. Only paths split, so a title stays whole.
fn split_program(argv0: &str) -> (String, String) {
    let v = visible(argv0);
    match v.rfind('/') {
        Some(i) if i + 1 < v.len() && v.starts_with(['/', '.', '~']) => {
            (v[..=i].into(), v[i + 1..].into())
        }
        _ => (String::new(), v),
    }
}

/// Writes this user's home as `~` and other homes as `~name`.
fn tilde(dir: &str, home: &str) -> String {
    if home.len() > 1
        && let Some(rest) = dir.strip_prefix(home)
        && rest.starts_with('/')
    {
        return format!("~{rest}");
    }
    let other = ["/home/", "/Users/"]
        .iter()
        .find_map(|r| dir.strip_prefix(r));
    match other.filter(|r| !r.is_empty()) {
        Some(rest) => format!("~{rest}"),
        None => dir.into(),
    }
}

/// A directory in at most `w` columns, keeping its first and last components if they fit.
fn short_dir(dir: &str, w: usize) -> String {
    if width(dir) <= w {
        return dir.into();
    }
    let first = dir.char_indices().skip(1).find(|c| c.1 == '/');
    let first = first.map_or(dir.len(), |c| c.0 + 1);
    let last = dir[..dir.len() - 1].rfind('/').map_or(0, |i| i + 1);
    if first < last && first + dir.len() - last + 2 <= w {
        return format!("{}…/{}", &dir[..first], &dir[last..]);
    }
    fit_middle(dir, w)
}

fn report(pid: u32, name: &str, choice: usize, sent: Result<bool, i32>) -> (String, bool) {
    let sig = SIGNALS[choice].0;
    let why = match sent {
        Ok(true) => return (format!("sent {sig} to {pid} {}", visible(name)), false),
        Ok(false) => return (GONE.into(), true),
        Err(libc::EPERM) => "not permitted (EPERM)".into(),
        Err(libc::ESRCH) => "no such process (ESRCH)".into(),
        Err(e) => format!("errno {e} ({})", sys::strerror(e)),
    };
    (format!("{sig} {pid}: {why}"), true)
}

/// Runs the list until the user quits.
pub fn run(view: View, interval: Duration, gap: Duration) -> Result<(), Fail> {
    let mut users = Users::default();
    let mut prev = sys::read(true).map_err(Fail::Read)?;
    let depth = depth_from_env(|k| std::env::var_os(k).map(|v| v.to_string_lossy().into_owned()));
    let mut term = Term::open(depth).ok_or(Fail::NoTerminal)?;
    let (cols, height) = term.size();
    let mut ui = Ui {
        view,
        rows: vec![],
        lines: vec![],
        totals: Totals::default(),
        load: prev.load,
        cursor: 0,
        scroll: 0,
        pinned: None,
        modal: Modal::None,
        status: None,
        cols,
        height,
        show_detail: false,
        detail: None,
        pal: if depth == Depth::Mono { MONO } else { DARK },
        home: std::env::var("HOME").unwrap_or_default(),
    };
    ui.rows = rows(&prev, &prev, &mut users);
    ui.totals = totals(&prev, &ui.rows);
    ui.rearrange();
    // Rates need two readings, so the second one comes early.
    let mut due = Instant::now() + gap;
    loop {
        if ui.detail_visible()
            && let Some(pid) = ui.cursor_row().map(|r| r.p.pid)
            && ui.detail.as_ref().is_none_or(|d| d.0 != pid)
        {
            ui.detail = Some((pid, sys::detail(pid)));
        }
        if !term.draw(ui.paint()) {
            return Ok(());
        }
        if Instant::now() >= due {
            match sys::read(true) {
                Ok(cur) => {
                    ui.rows = rows(&prev, &cur, &mut users);
                    ui.totals = totals(&cur, &ui.rows);
                    ui.load = cur.load;
                    ui.detail = None;
                    prev = cur;
                    ui.rearrange();
                }
                Err(e) => ui.status = Some((format!("read failed: {}", e.1), true)),
            }
            due = Instant::now() + interval;
            continue;
        }
        let event = match term.next(Some(due)) {
            Ok(Some(e)) => e,
            Ok(None) => continue,
            Err(()) => return Ok(()),
        };
        match event {
            term::Event::Resize => {
                (ui.cols, ui.height) = term.size();
                ui.follow();
                continue;
            }
            term::Event::TrueColor if term.depth != Depth::Mono => {
                term.set_depth(Depth::True);
                continue;
            }
            _ => {}
        }
        match ui.event(event) {
            Action::None => {}
            Action::Quit => return Ok(()),
            Action::Send(pid, start, choice) => {
                let name = ui
                    .find(pid, start)
                    .map_or(String::new(), |r| r.p.name.clone());
                let sent = sys::signal(pid, start, SIGNALS[choice].1);
                ui.status = Some(report(pid, &name, choice, sent));
                // Show the effect soon.
                due = Instant::now() + gap;
            }
        }
    }
}

pub enum Fail {
    Read(ReadError),
    NoTerminal,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui(rows: Vec<Row>, cols: usize, height: usize) -> Ui {
        let mut u = Ui {
            view: View {
                sort: Sort::Pid,
                reverse: false,
                filter: String::new(),
                tree: false,
                kernel: false,
                own: 0,
            },
            rows,
            lines: vec![],
            totals: Totals::default(),
            load: None,
            cursor: 0,
            scroll: 0,
            pinned: None,
            modal: Modal::None,
            status: None,
            cols,
            height,
            show_detail: false,
            detail: None,
            pal: DARK,
            home: String::new(),
        };
        u.rearrange();
        u
    }

    fn press(u: &mut Ui, keys: &str) -> Action {
        let mut last = Action::None;
        for c in keys.chars() {
            let key = if c == '\r' { Key::Enter } else { Key::Char(c) };
            last = u.event(Event::Key {
                key,
                ctrl: false,
                alt: false,
            });
        }
        last
    }

    #[test]
    fn the_cursor_follows_its_process() {
        let mut u = ui((1..9).map(|i| sample(i, 0, "p")).collect(), 80, 10);
        press(&mut u, "jj");
        assert_eq!(u.pinned, Some(3));
        press(&mut u, "r");
        assert_eq!((u.cursor, u.pinned), (5, Some(3)));
        u.rows.retain(|r| r.p.pid != 3);
        u.rearrange();
        assert_eq!(u.pinned, Some(2), "the next line takes over");
    }

    #[test]
    fn signals_need_a_live_target_and_a_visible_question() {
        let mut u = ui(vec![sample(7, 0, "victim")], 80, 24);
        assert_eq!(press(&mut u, "x2\r"), Action::Send(7, (100, 0), 1));
        press(&mut u, "x");
        // The pid now belongs to a process that started later.
        u.rows[0].p.start = (200, 0);
        assert_eq!(press(&mut u, "y"), Action::None);
        assert_eq!(u.status, Some((GONE.into(), true)));
        press(&mut u, "x");
        u.cols = 12;
        assert_eq!(press(&mut u, "y"), Action::None);
        assert!(u.status.unwrap().0.contains("too small"));
    }

    #[test]
    fn every_window_size_paints() {
        let mut row = sample(4_000_000_000, 1, "日本\u{1b}[31m");
        row.p.args = vec![
            "/Users/x/a/b/c/d/e/f/g/long-program".into(),
            "--flag".into(),
        ];
        (row.cpu, row.mem) = (123_456, 1000);
        let mut u = ui(vec![row], 80, 24);
        u.show_detail = true;
        u.load = Some([1, 200, 12_345]);
        for (cols, height) in (1..130).flat_map(|c| [(c, 7), (c, 8), (c, 24)]) {
            (u.cols, u.height) = (cols, height);
            for modal in [
                Modal::None,
                Modal::Filter,
                Modal::Signal {
                    pid: 4_000_000_000,
                    start: (100, 0),
                    choice: 1,
                },
            ] {
                u.modal = modal;
                u.paint();
            }
        }
    }

    #[test]
    fn long_directories_keep_both_ends() {
        assert_eq!(tilde("/Users/me/bin/", "/Users/me"), "~/bin/");
        assert_eq!(tilde("/home/bob/", "/home/me"), "~bob/");
        assert_eq!(short_dir("/home/a/very/long/path/bin/", 16), "/home/…/bin/");
        assert_eq!(width(&short_dir("/averyveryverylongdirectory/", 10)), 10);
        assert_eq!(
            split_program("sshd: a/b"),
            (String::new(), "sshd: a/b".into())
        );
        assert_eq!(
            split_command(&["x y -z".into()]),
            ("x y".into(), "-z".into())
        );
    }
}
