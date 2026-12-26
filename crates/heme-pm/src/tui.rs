//! The interactive list: a header line, the rows, an optional detail pane, and a footer.
use crate::procs::*;
use crate::sys;
use crate::text::*;
use crate::view::*;
use heme_terminal::caps::{Caps, Depth};
use heme_terminal::cell::{BOLD, Color, DIM, REVERSE, Style};
use heme_terminal::grid::Grid;
use heme_terminal::host::{Host, Input};
use heme_terminal::input::{self, CTRL, Event, MouseKind};
use heme_terminal::runtime::Runtime;

const LIST_TOP: usize = 1;
const F9: char = '\u{E01C}';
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
            pid: place(7.min(w.saturating_sub(1))),
            user: place(if w >= 100 { 10 } else { when(54, 8) }),
            cpu: place(when(20, 5)),
            mem: place(when(65, 5)),
            rss: place(when(30, 5)),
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

    fn click(&mut self, row: usize) {
        let shown = LIST_TOP..LIST_TOP + self.page();
        if shown.contains(&row) && self.scroll + row - LIST_TOP < self.lines.len() {
            self.pin(self.scroll + row - LIST_TOP);
        }
    }

    fn event(&mut self, e: Event) -> Action {
        match e {
            Event::Mouse {
                kind, button, row, ..
            } => {
                match kind {
                    MouseKind::ScrollUp => self.step(-3),
                    MouseKind::ScrollDown => self.step(3),
                    MouseKind::Press if button == 0 && self.modal == Modal::None => {
                        self.click(row as usize);
                    }
                    _ => {}
                }
                return Action::None;
            }
            Event::Background { light, .. } => {
                if !self.pal.mono {
                    self.pal = if light { LIGHT } else { DARK };
                }
                return Action::None;
            }
            _ => {}
        }
        let Some((key, mods)) = e.typed() else {
            return Action::None;
        };
        if mods & CTRL != 0 && matches!(key, 'c' | '\u{3}') {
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

    fn filter_key(&mut self, key: char) {
        match key {
            input::ESCAPE => {
                self.view.filter.clear();
                self.modal = Modal::None;
            }
            input::ENTER => self.modal = Modal::None,
            input::BACKSPACE => drop(self.view.filter.pop()),
            c @ ' '.. if !is_hazard(c) && !('\u{e000}'..='\u{f8ff}').contains(&c) => {
                self.view.filter.push(c);
            }
            _ => {}
        }
        self.rearrange();
    }

    fn signal_key(&mut self, key: char, pid: u32, start: Start, choice: usize) -> Action {
        let n = SIGNALS.len();
        let pick = |choice| Modal::Signal { pid, start, choice };
        match key {
            input::ESCAPE | 'q' | 'n' => self.modal = Modal::None,
            input::LEFT | input::UP | 'h' | 'k' => self.modal = pick((choice + n - 1) % n),
            input::RIGHT | input::DOWN | input::TAB | 'l' | 'j' => {
                self.modal = pick((choice + 1) % n);
            }
            c @ '1'..='6' => self.modal = pick(c as usize - '1' as usize),
            input::ENTER | 'y' => {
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

    fn list_key(&mut self, key: char) -> Action {
        let page = self.page() as isize;
        match key {
            'q' => return Action::Quit,
            input::ESCAPE => {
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
            input::UP | 'k' => self.step(-1),
            input::DOWN | 'j' => self.step(1),
            input::PAGE_UP => self.step(-page),
            input::PAGE_DOWN | ' ' => self.step(page),
            input::HOME | 'g' => {
                self.cursor = 0;
                self.pinned = None;
                self.follow();
            }
            input::END | 'G' => self.step(isize::MAX),
            's' => {
                self.view.sort = self.view.sort.next();
                self.view.reverse = false;
                self.rearrange();
            }
            'r' => {
                self.view.reverse = !self.view.reverse;
                self.rearrange();
            }
            't' => {
                self.view.tree = !self.view.tree;
                self.rearrange();
            }
            'K' => {
                self.view.kernel = !self.view.kernel;
                self.rearrange();
            }
            '/' | 'f' => self.modal = Modal::Filter,
            input::ENTER | 'd' => {
                self.show_detail = !self.show_detail;
                self.pin(self.cursor);
            }
            'x' | input::DELETE | F9 => {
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

    fn paint(&self, g: &mut Grid) {
        if g.cols < MIN_SIZE.0 || g.rows < MIN_SIZE.1 {
            let style = self.pal.ink(self.pal.muted, false);
            g.put_str(1, 0, g.cols, "hpm needs a bigger window", style);
            return;
        }
        self.paint_list(g);
        if self.detail_visible() && g.rows >= DETAIL_MIN {
            self.paint_detail(g);
        }
        self.paint_footer(g);
    }

    fn paint_list(&self, g: &mut Grid) {
        let (p, c) = (&self.pal, Columns::new(g.cols));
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
            g.put_str(1, LIST_TOP + 1, g.cols, &msg, p.ink(p.muted, false));
        }
    }

    fn paint_row(&self, g: &mut Grid, c: &Columns, index: usize, y: usize) {
        let p = &self.pal;
        let line = &self.lines[index];
        let r = &self.rows[line.row];
        let sel = index == self.cursor;
        if sel {
            g.fill(0, y, g.cols, 1, p.ink(p.text, true));
            if !p.mono {
                g.put_str(0, y, 1, "▍", p.bold(p.accent, true));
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
        let mut x = g.put_str(c.cmd.0, y, c.cmd.1, &line.guide, faint);
        if r.p.args.is_empty() || r.p.kernel {
            g.put_str(x, y, end - x, &visible(&r.command()), faint);
            return;
        }
        let (program, rest) = split_command(&r.p.args);
        let (dir, base) = split_program(&program);
        let room = if g.cols >= 74 {
            24
        } else {
            (end - x).saturating_sub(width(&base)).min(24)
        };
        if room >= 4 {
            x = g.put_str(
                x,
                y,
                end - x,
                &short_dir(&tilde(&dir, &self.home), room),
                faint,
            );
        }
        let mut strong = p.ink(p.strong, sel);
        strong.attr |= if sel { BOLD } else { 0 };
        x = g.put_str(x, y, end - x, &base, strong);
        if x + 1 < end {
            g.put_str(x + 1, y, end - x - 1, &rest, muted);
        }
    }

    fn paint_detail(&self, g: &mut Grid) {
        let p = &self.pal;
        let top = g.rows - DETAIL_ROWS;
        let room = g.cols - 13;
        for x in 1..g.cols - 1 {
            g.put_str(x, top, 1, "─", p.faded(false));
        }
        let Some(r) = self.cursor_row() else { return };
        let title = format!(" {} ", visible(&r.p.name));
        let x = g.put_str(3, top, g.cols, &title, p.bold(p.strong, false));
        let muted = p.ink(p.muted, false);
        g.put_str(x, top, g.cols, &format!("{} ", r.p.pid), muted);
        let text = p.ink(p.text, false);
        let mut line = |row: usize, label: &str, s: &str, style: Style| {
            g.put_str(1, top + row, g.cols, label, p.faded(false));
            g.put_str(12, top + row, room, s, style);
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
        let (p, w, y) = (&self.pal, g.cols, g.rows - 1);
        let muted = p.ink(p.muted, false);
        let (key, word) = (p.bold(p.text, false), p.faded(false));
        let pos = match self.lines.len() {
            0 => "0".into(),
            n => format!("{}/{n}", self.cursor + 1),
        };
        let pos_x = (w - 1).saturating_sub(pos.len());
        let limit = pos_x.saturating_sub(2);
        let hint = |g: &mut Grid, x: usize, k: &str, s: &str| {
            let x = g.put_str(x, y, w, k, key) + 1;
            g.put_str(x, y, w, s, word) + 2
        };
        if let Modal::Signal { pid, start, choice } = self.modal {
            let Some(lay) = signal_layout(w, limit, pid, choice) else {
                return;
            };
            if lay.position {
                g.put_str(pos_x, y, w, &pos, muted);
            }
            let name = self.find(pid, start).map(|r| visible(&r.p.name));
            let name = fit(name.as_deref().unwrap_or("gone"), lay.name);
            self.paint_picker(g, &lay, &name, pid, choice, limit);
            return;
        }
        g.put_str(pos_x, y, w, &pos, muted);
        if self.modal == Modal::Filter {
            let mut x = g.put_str(0, y, w, "/", p.bold(p.accent, false)) + 1;
            let strong = p.bold(p.strong, false);
            x = g.put_str(
                x,
                y,
                limit.saturating_sub(x),
                &visible(&self.view.filter),
                strong,
            );
            if x < limit {
                x = g.put_str(x, y, 1, "▏", p.ink(p.accent, false)) + 2;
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
            let x = g.put_str(0, y, w, mark, p.bold(color, false)) + 1;
            g.put_str(x, y, limit.saturating_sub(x), text, p.ink(p.text, false));
            return;
        }
        let mut x = 0;
        if !self.view.filter.is_empty() {
            x = g.put_str(x, y, w, "/", p.bold(p.accent, false)) + 1;
            let kept = fit(&visible(&self.view.filter), 24);
            x = g.put_str(x, y, 24, &kept, p.bold(p.heat(600), false)) + 3;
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
            x = g.put_str(x, g.rows - 1, g.cols, k, self.pal.faded(false)) + 1;
            let muted = self.pal.ink(self.pal.muted, false);
            x = g.put_str(x, g.rows - 1, g.cols, &v, muted) + 3;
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
        let (p, w, y) = (&self.pal, g.cols, g.rows - 1);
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
            let mut x = g.put_str(0, y, w, &chip(choice), chosen) + 1;
            x = g.put_str(x, y, w, &pid.to_string(), muted) + 1;
            if lay.name > 0 {
                x = g.put_str(x, y, w, name, strong) + 1;
            }
            g.put_str(x, y, w, "y/n", key);
            return;
        }
        let mut x = g.put_str(0, y, w, "signal", word) + 1;
        x = g.put_str(x, y, w, name, strong) + 1;
        x = g.put_str(x, y, w, &pid.to_string(), muted) + 3;
        for i in 0..SIGNALS.len() {
            let style = if i == choice { chosen } else { muted };
            x = g.put_str(x, y, w, &chip(i), style) + 1;
        }
        x += 2;
        if x + 30 < limit {
            for (k, s) in [("←→", "pick"), ("↵", "send"), ("esc", "cancel")] {
                x = g.put_str(x, y, w, k, key) + 1;
                x = g.put_str(x, y, w, s, word) + 2;
            }
        }
    }
}

const GONE: &str = "process exited, nothing sent";

fn put_cell(g: &mut Grid, Col(x, w): Col, y: usize, s: &str, style: Style, right: bool) {
    let pad = if right { w.saturating_sub(width(s)) } else { 0 };
    g.put_str(x + pad, y, w - pad, s, style);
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

/// The C name of the errors that `kill` has.
fn errno_name(code: i32) -> &'static str {
    match code {
        libc::EPERM => "EPERM",
        libc::ESRCH => "ESRCH",
        libc::EINVAL => "EINVAL",
        _ => "unknown errno",
    }
}

/// What to say about a signal, and whether it is an error.
fn report_signal(pid: u32, name: &str, choice: usize, sent: Result<(), i32>) -> (String, bool) {
    let sig = SIGNALS[choice].0;
    let why = match sent {
        Ok(()) => return (format!("sent {sig} to {pid} {}", visible(name)), false),
        Err(libc::EPERM) => "not permitted".into(),
        Err(libc::ESRCH) => "no such process".into(),
        Err(e) => format!("errno {e}"),
    };
    let code = sent.err().unwrap_or(0);
    (format!("{sig} {pid}: {why} ({})", errno_name(code)), true)
}

/// The parts of the system that a session changes or asks about one process.
pub struct Ops {
    read: fn(bool) -> Result<Reading, ReadError>,
    start_time: fn(u32) -> Option<Start>,
    signal: fn(u32, libc::c_int) -> Result<(), i32>,
}

pub const LIVE: Ops = Ops {
    read: sys::read,
    start_time: sys::start_time,
    signal: sys::signal,
};

/// Sends a signal, but only while the process that started at `start` still has that pid.
fn send_checked(ops: &Ops, pid: u32, start: Start, choice: usize, name: &str) -> (String, bool) {
    if (ops.start_time)(pid) != Some(start) {
        return (GONE.into(), true);
    }
    report_signal(pid, name, choice, (ops.signal)(pid, SIGNALS[choice].1))
}

/// Time between the two readings of the first rates, and after a signal.
const GAP: u64 = 200_000_000;

fn next_read(now: u64, interval: u64) -> u64 {
    now.saturating_add(interval.saturating_mul(1_000_000))
}

/// The list and what it knows about the terminal, without the terminal itself.
struct Session {
    rt: Runtime,
    ui: Ui,
    dirty: bool,
}

impl Session {
    /// `size` holds columns, rows, and both in pixels. `var` reads the environment.
    fn new(
        view: View,
        size: (u16, u16, u16, u16),
        var: impl Fn(&str) -> Option<String>,
    ) -> Session {
        let home = var("HOME").unwrap_or_default();
        let caps = Caps::from_env(var);
        let rt = Runtime::new(size, caps);
        let ui = Ui {
            view,
            rows: vec![],
            lines: vec![],
            totals: Totals::default(),
            load: None,
            cursor: 0,
            scroll: 0,
            pinned: None,
            modal: Modal::None,
            status: None,
            cols: rt.grid.cols,
            height: rt.grid.rows,
            show_detail: false,
            detail: None,
            pal: if caps.depth == Depth::Mono {
                MONO
            } else {
                DARK
            },
            home,
        };
        Session {
            rt,
            ui,
            dirty: true,
        }
    }

    fn paint(&mut self) {
        self.rt.grid.clear();
        self.ui.paint(&mut self.rt.grid);
        self.dirty = false;
    }

    /// Handles one event at `now`. A signal moves the next reading to `due`. Returns true to quit.
    fn step(&mut self, event: Event, now: u64, due: &mut u64, ops: &Ops) -> bool {
        self.rt.route(event);
        self.dirty |= self.rt.dirty;
        if let Event::Resize { .. } = event {
            (self.ui.cols, self.ui.height) = (self.rt.grid.cols, self.rt.grid.rows);
            self.ui.follow();
            self.dirty = true;
            return false;
        }
        self.dirty |= matches!(
            event,
            Event::Key { .. } | Event::Mouse { .. } | Event::Background { .. }
        );
        match self.ui.event(event) {
            Action::None => false,
            Action::Quit => true,
            Action::Send(pid, start, choice) => {
                let row = self.ui.find(pid, start);
                let name = row.map_or(String::new(), |r| r.p.name.clone());
                self.ui.status = Some(send_checked(ops, pid, start, choice, &name));
                // Show the effect soon.
                *due = now.saturating_add(GAP);
                false
            }
        }
    }
}

impl Ui {
    fn set_rows(&mut self, rows: Vec<Row>, totals: Totals, load: Option<[u64; 3]>) {
        (self.rows, self.totals, self.load) = (rows, totals, load);
        self.rearrange();
    }

    /// The process whose details are shown but not read yet.
    fn detail_wanted(&self) -> Option<u32> {
        let pid = self.cursor_row()?.p.pid;
        let have = self.detail.as_ref().is_some_and(|d| d.0 == pid);
        (self.detail_visible() && !have).then_some(pid)
    }

    fn fill_detail(&mut self, read: fn(u32) -> Detail) {
        if let Some(pid) = self.detail_wanted() {
            self.detail = Some((pid, read(pid)));
        }
    }

    /// Replaces the rows with a new reading. The details are read again, since sockets come and
    /// go.
    fn refresh(&mut self, prev: &mut Reading, cur: Result<Reading, ReadError>, users: &mut Users) {
        match cur {
            Ok(cur) => {
                let rows = rows(prev, &cur, users);
                let totals = totals(&cur, &rows);
                self.set_rows(rows, totals, cur.load);
                self.detail = None;
                *prev = cur;
            }
            Err(e) => self.status = Some((format!("read failed: {}", e.1), true)),
        }
    }
}

/// Runs the list until the user quits, with a new reading every `interval` milliseconds.
pub fn run(view: View, interval: u64, ops: &Ops) -> Result<(), Fail> {
    let mut users = Users::load();
    let mut prev = (ops.read)(true).map_err(Fail::Read)?;
    let mut host = Host::open().map_err(|_| Fail::NoTerminal)?;
    let var = |k: &str| std::env::var_os(k).map(|v| v.to_string_lossy().into_owned());
    let mut s = Session::new(view, host.size(), var);
    let first = rows(&prev, &prev, &mut users);
    let sums = totals(&prev, &first);
    s.ui.set_rows(first, sums, prev.load);
    // Rates need two readings, so the second one comes early.
    let mut due = host.now().saturating_add(GAP);
    loop {
        s.ui.fill_detail(sys::detail);
        if !s.rt.modes.apply(&mut host) {
            return Ok(());
        }
        if s.dirty {
            s.paint();
            if !s.rt.flush(&mut host) {
                return Ok(());
            }
        }
        if host.now() >= due {
            s.ui.refresh(&mut prev, (ops.read)(true), &mut users);
            due = next_read(host.now(), interval);
            s.dirty = true;
            continue;
        }
        let keys = s.rt.deadline();
        host.sync_deadline(keys);
        let mut buf = [0; 256];
        let (n, report) = match host.read(s.rt.wait_deadline(due), &mut buf) {
            Input::Bytes(n) => (n, false),
            Input::Report(n) => (n, true),
            Input::Timeout => (0, false),
            Input::Closed => return Ok(()),
        };
        let now = host.now();
        for event in s.rt.decode(&buf[..n], report, now) {
            if s.step(event, now, &mut due, ops) {
                return Ok(());
            }
        }
    }
}

pub enum Fail {
    Read(ReadError),
    NoTerminal,
}

#[cfg(test)]
#[path = "tui_tests.rs"]
mod blood;

#[cfg(test)]
mod tests {
    use super::*;
    use heme_terminal::input::KeyKind;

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
            last = u.event(Event::Key {
                code: c as u32,
                mods: 0,
                kind: KeyKind::Press,
                key: c as u32,
                us_key: None,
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
                u.paint(&mut Grid::new(cols, height));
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
