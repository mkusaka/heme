//! Terminal edge of the interactive view: raw mode with cleanup on every exit, a cell grid that
//! writes only what changed, and an input decoder.
use std::io::Write;
use std::os::fd::RawFd;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::SeqCst};
use std::time::{Duration, Instant};
use unicode_width::UnicodeWidthChar;

/// 24-bit colour, or `None` for the terminal's own.
pub type Color = Option<u32>;

pub const BOLD: u8 = 1;
pub const DIM: u8 = 2;
pub const REVERSE: u8 = 4;

/// How many colours the terminal shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Depth {
    Mono,
    C16,
    C256,
    True,
}

/// Colour depth from the environment.
pub fn depth_from_env(var: impl Fn(&str) -> Option<String>) -> Depth {
    let get = |k: &str| var(k).unwrap_or_default();
    let term = get("TERM");
    let set = |k: &str| var(k).is_some();
    let screen =
        set("STY") || (get("TMUX").is_empty() && !set("ZELLIJ") && term.starts_with("screen"));
    let color = get("COLORTERM").to_ascii_lowercase();
    if !get("NO_COLOR").is_empty() || term == "dumb" {
        Depth::Mono
    } else if screen {
        Depth::C256
    } else if color == "truecolor" || color == "24bit" || term.ends_with("-direct") {
        Depth::True
    } else if term.contains("256color") {
        Depth::C256
    } else {
        Depth::C16
    }
}

fn rgb_of(index: u8) -> u32 {
    const ANSI: [u32; 16] = [
        0, 0x800000, 0x008000, 0x808000, 0x000080, 0x800080, 0x008080, 0xC0C0C0, 0x808080,
        0xFF0000, 0x00FF00, 0xFFFF00, 0x0000FF, 0xFF00FF, 0x00FFFF, 0xFFFFFF,
    ];
    let cube = |i: u32| if i == 0 { 0 } else { 55 + 40 * i };
    match index as u32 {
        i @ 0..16 => ANSI[i as usize],
        i @ 16..232 => {
            let n = i - 16;
            cube(n / 36) << 16 | cube(n / 6 % 6) << 8 | cube(n % 6)
        }
        i => (8 + 10 * (i - 232)) * 0x010101,
    }
}

/// OKLab coordinates, in which distance follows how different two colours look.
fn oklab(rgb: u32) -> [f64; 3] {
    let lin = |shift: u32| {
        let x = (rgb >> shift & 255) as f64 / 255.0;
        x * (x * (x * 0.305306011 + 0.682171111) + 0.012522878)
    };
    let (r, g, b) = (lin(16), lin(8), lin(0));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}

/// The palette entry that looks closest to `rgb`.
fn nearest(rgb: u32, from: u8, to: u8) -> u8 {
    let want = oklab(rgb);
    let far = |i: &u8| -> f64 {
        let c = oklab(rgb_of(*i));
        (0..3).map(|k| (c[k] - want[k]).powi(2)).sum()
    };
    (from..=to)
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .unwrap_or(from)
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Style {
    pub fg: Color,
    pub bg: Color,
    pub attr: u8,
}

#[derive(Clone, PartialEq, Eq)]
struct Cell {
    /// Empty for the right half of a wide character.
    text: String,
    style: Style,
}

pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    cells: Vec<Cell>,
}

impl Grid {
    pub fn new(cols: usize, rows: usize) -> Grid {
        let blank = Cell {
            text: " ".into(),
            style: Style::default(),
        };
        Grid {
            cols,
            rows,
            cells: vec![blank; cols * rows],
        }
    }

    pub fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, style: Style) {
        for row in y..(y + h).min(self.rows) {
            for col in x..(x + w).min(self.cols) {
                self.set(col, row, " ", style);
            }
        }
    }

    fn set(&mut self, x: usize, y: usize, text: &str, style: Style) {
        let c = &mut self.cells[y * self.cols + x];
        c.text.clear();
        c.text.push_str(text);
        c.style = style;
    }

    /// Draws `s` in at most `max` cells and returns the column after it.
    pub fn put(&mut self, x: usize, y: usize, max: usize, s: &str, style: Style) -> usize {
        let end = (x + max).min(self.cols);
        let (mut at, mut last) = (x, None);
        if y >= self.rows {
            return x;
        }
        for c in s.chars() {
            let w = c.width().unwrap_or(0);
            if w == 0 {
                // Combining marks join the character before them.
                if let Some(i) = last {
                    let cell: &mut Cell = &mut self.cells[i];
                    cell.text.push(c);
                }
                continue;
            }
            if at + w > end {
                break;
            }
            last = Some(y * self.cols + at);
            self.set(at, y, c.encode_utf8(&mut [0; 4]), style);
            if w == 2 {
                self.set(at + 1, y, "", style);
            }
            at += w;
        }
        at
    }
}

fn width(s: &str) -> usize {
    s.chars().map(|c| c.width().unwrap_or(0)).sum()
}

/// Writes the cells of `next` that differ from `prev` as one synchronized update.
fn encode(prev: Option<&Grid>, next: &Grid, depth: Depth) -> Vec<u8> {
    let mut out = vec![];
    let mut style = None;
    let mut cursor = None;
    let same_size = prev.filter(|p| (p.cols, p.rows) == (next.cols, next.rows));
    for (i, cell) in next.cells.iter().enumerate() {
        if same_size.is_some_and(|p| p.cells[i] == *cell) || cell.text.is_empty() {
            continue;
        }
        if out.is_empty() {
            out.extend_from_slice(b"\x1b[?2026h\x1b[0m");
            style = Some(Style::default());
            if same_size.is_none() {
                out.extend_from_slice(b"\x1b[2J");
            }
        }
        if cursor != Some(i) {
            let _ = write!(out, "\x1b[{};{}H", i / next.cols + 1, i % next.cols + 1);
        }
        if style != Some(cell.style) {
            put_style(&mut out, cell.style, depth);
            style = Some(cell.style);
        }
        out.extend_from_slice(cell.text.as_bytes());
        let after = i + width(&cell.text).max(1);
        // At the right edge the cursor position is undefined until the next move.
        cursor = (!after.is_multiple_of(next.cols)).then_some(after);
    }
    if !out.is_empty() {
        out.extend_from_slice(b"\x1b[0m\x1b[?2026l");
    }
    out
}

fn put_style(out: &mut Vec<u8>, s: Style, depth: Depth) {
    out.extend_from_slice(b"\x1b[0");
    for (bit, code) in [(BOLD, b";1"), (DIM, b";2"), (REVERSE, b";7")] {
        if s.attr & bit != 0 {
            out.extend_from_slice(code);
        }
    }
    for (base, color) in [(30, s.fg), (40, s.bg)] {
        let Some(c) = color else { continue };
        let _ = match depth {
            Depth::Mono => Ok(()),
            Depth::True => {
                let (r, g, b) = (c >> 16 & 255, c >> 8 & 255, c & 255);
                write!(out, ";{};2;{r};{g};{b}", base + 8)
            }
            Depth::C256 => write!(out, ";{};5;{}", base + 8, nearest(c, 16, 255)),
            Depth::C16 => match nearest(c, 0, 15) {
                i @ 0..8 => write!(out, ";{}", base + i),
                i => write!(out, ";{}", base + 52 + i),
            },
        };
    }
    out.push(b'm');
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Char(char),
    Enter,
    Esc,
    Tab,
    Backspace,
    Delete,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    F(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Key {
        key: Key,
        ctrl: bool,
        alt: bool,
    },
    Click {
        row: usize,
    },
    ScrollUp,
    ScrollDown,
    Resize,
    /// The terminal said whether its background is light.
    Background {
        light: bool,
    },
    /// The terminal confirmed 24-bit colour.
    TrueColor,
    /// Something decoded but of no interest, such as a mouse move or a paste.
    Other,
}

/// How long a lone escape byte may still become a longer sequence.
const ESC_WAIT: Duration = Duration::from_millis(25);

/// Decodes the first event in `b`. `Ok((event, length))`, or `Err(true)` when more bytes could
/// change the result, or `Err(false)` when `b` is empty.
fn decode(b: &[u8], last: bool) -> Result<(Event, usize), bool> {
    let key = |key, ctrl, alt, n| Ok((Event::Key { key, ctrl, alt }, n));
    let Some(&first) = b.first() else {
        return Err(false);
    };
    match first {
        0x1B => {}
        b'\r' => return key(Key::Enter, false, false, 1),
        b'\t' => return key(Key::Tab, false, false, 1),
        8 | 0x7F => return key(Key::Backspace, false, false, 1),
        0 => return key(Key::Char(' '), true, false, 1),
        1..=26 => return key(Key::Char((first + 96) as char), true, false, 1),
        28..=31 => return key(Key::Char((first + 64) as char), true, false, 1),
        _ => {
            let n = match first {
                0..=0x7F => 1,
                0xC2..=0xDF => 2,
                0xE0..=0xEF => 3,
                0xF0..=0xF4 => 4,
                _ => return Ok((Event::Other, 1)),
            };
            if b.len() < n && !last {
                return Err(true);
            }
            let c = b.get(..n).and_then(|s| std::str::from_utf8(s).ok());
            return match c.and_then(|s| s.chars().next()) {
                Some(c) => key(Key::Char(c), false, false, n),
                None => Ok((Event::Other, 1)),
            };
        }
    }
    match b.get(1) {
        None if last => key(Key::Esc, false, false, 1),
        None => Err(true),
        Some(b'[') => csi(b, last),
        Some(b'O') => match b.get(2) {
            None if last => key(Key::Char('O'), false, true, 2),
            None => Err(true),
            Some(c) => Ok((letter_key(*c, 0), 3)),
        },
        // Control strings run to BEL or ESC \.
        Some(b']' | b'P' | b'_' | b'^') => {
            let end = b.windows(2).position(|w| w == b"\x1b\\").filter(|p| *p > 0);
            let bel = b.iter().position(|c| *c == 7);
            match (end.map(|p| p + 2), bel.map(|p| p + 1)) {
                (None, None) if last => Ok((Event::Other, b.len())),
                (None, None) => Err(true),
                (a, z) => {
                    let n = a.unwrap_or(usize::MAX).min(z.unwrap_or(usize::MAX));
                    Ok((reply(&b[2..n]), n))
                }
            }
        }
        Some(0x1B) => key(Key::Esc, false, false, 1),
        Some(_) => match decode(&b[1..], last)? {
            (Event::Key { key, ctrl, .. }, n) => Ok((
                Event::Key {
                    key,
                    ctrl,
                    alt: true,
                },
                n + 1,
            )),
            (e, n) => Ok((e, n + 1)),
        },
    }
}

/// Reads a reply to one of the questions in `ENTER`.
fn reply(b: &[u8]) -> Event {
    if b.starts_with(b"1+r524742") {
        return Event::TrueColor;
    }
    let text = std::str::from_utf8(b).unwrap_or("");
    let Some(rgb) = text.strip_prefix("11;rgb:") else {
        return Event::Other;
    };
    // Each component has one to four hex digits.
    let part = |s: &str| {
        let hex: String = s.chars().take_while(char::is_ascii_hexdigit).collect();
        let max = 16u32.checked_pow(hex.len() as u32)?.checked_sub(1)?;
        Some(u32::from_str_radix(&hex, 16).ok()? as f64 / max.max(1) as f64)
    };
    let mut c = rgb.split('/').map(part);
    match (c.next().flatten(), c.next().flatten(), c.next().flatten()) {
        (Some(r), Some(g), Some(b)) => Event::Background {
            light: 0.299 * r + 0.587 * g + 0.114 * b >= 128.0 / 255.0,
        },
        _ => Event::Other,
    }
}

/// A key named by the final letter of its sequence, with an xterm modifier parameter.
fn letter_key(c: u8, modifier: u32) -> Event {
    let key = match c {
        b'A' => Key::Up,
        b'B' => Key::Down,
        b'C' => Key::Right,
        b'D' => Key::Left,
        b'H' => Key::Home,
        b'F' => Key::End,
        b'M' => Key::Enter,
        b'P'..=b'S' => Key::F(c - b'P' + 1),
        _ => return Event::Other,
    };
    with_modifier(key, modifier)
}

fn with_modifier(key: Key, modifier: u32) -> Event {
    let bits = modifier.saturating_sub(1);
    Event::Key {
        key,
        ctrl: bits & 4 != 0,
        alt: bits & 2 != 0,
    }
}

fn csi(b: &[u8], last: bool) -> Result<(Event, usize), bool> {
    let Some(end) = b[2..].iter().position(|c| (0x40..0x7F).contains(c)) else {
        return if last || b.len() > 256 {
            Ok((Event::Other, b.len()))
        } else {
            Err(true)
        };
    };
    let (n, fin, body) = (end + 3, b[end + 2], &b[2..end + 2]);
    if fin == b'~' && body == b"200" {
        // A paste is not typed keys, so its text is dropped.
        return match b.windows(6).position(|w| w == b"\x1b[201~") {
            Some(p) => Ok((Event::Other, p + 6)),
            None if last => Ok((Event::Other, b.len())),
            None => Err(true),
        };
    }
    let mouse = body.first() == Some(&b'<');
    let text = std::str::from_utf8(&body[mouse as usize..]).unwrap_or("");
    let p: Vec<u32> = text
        .split(';')
        .map(|s| s.split(':').next().unwrap_or("").parse().unwrap_or(0))
        .collect();
    let at = |i: usize| p.get(i).copied().unwrap_or(0);
    let event = match fin {
        b'M' | b'm' if mouse => match (at(0) & !0x1C, fin) {
            (0, b'M') => Event::Click {
                row: (at(2) as usize).saturating_sub(1),
            },
            (64, _) => Event::ScrollUp,
            (65, _) => Event::ScrollDown,
            _ => Event::Other,
        },
        b'~' => match at(0) {
            1 | 7 => with_modifier(Key::Home, at(1)),
            3 => with_modifier(Key::Delete, at(1)),
            4 | 8 => with_modifier(Key::End, at(1)),
            5 => with_modifier(Key::PageUp, at(1)),
            6 => with_modifier(Key::PageDown, at(1)),
            k @ 11..=15 => with_modifier(Key::F(k as u8 - 10), at(1)),
            k @ 17..=21 => with_modifier(Key::F(k as u8 - 11), at(1)),
            k @ 23..=24 => with_modifier(Key::F(k as u8 - 12), at(1)),
            _ => Event::Other,
        },
        b'u' => match at(0) {
            13 => with_modifier(Key::Enter, at(1)),
            27 => with_modifier(Key::Esc, at(1)),
            9 => with_modifier(Key::Tab, at(1)),
            8 | 127 => with_modifier(Key::Backspace, at(1)),
            c => char::from_u32(c)
                .filter(|c| !c.is_control())
                .map_or(Event::Other, |c| with_modifier(Key::Char(c), at(1))),
        },
        _ if body.iter().all(|c| c.is_ascii_digit() || *c == b';') => letter_key(fin, at(1)),
        _ => Event::Other,
    };
    Ok((event, n))
}

/// Also asks for the background colour and for 24-bit colour support.
const ENTER: &[u8] =
    b"\x1b]11;?\x1b\\\x1bP+q524742\x1b\\\x1b[?1049h\x1b[?25l\x1b[?2004h\x1b[?1000h\x1b[?1006h";
const LEAVE: &[u8] =
    b"\x1b[?1006l\x1b[?1000l\x1b[?2004l\x1b[?2026l\x1b[0m\x1b[?25h\x1b[r\x1b[?1049l";

// State the signal handlers need. SAVED is written once before ACTIVE is set.
static ACTIVE: AtomicBool = AtomicBool::new(false);
static WAKE: AtomicI32 = AtomicI32::new(-1);
static mut SAVED: Option<libc::termios> = None;

fn raw_write(fd: RawFd, mut b: &[u8]) -> bool {
    while !b.is_empty() {
        // SAFETY: `b` is a live buffer of `b.len()` bytes.
        let n = unsafe { libc::write(fd, b.as_ptr().cast(), b.len()) };
        if n < 0 && crate::sys::errno() == libc::EINTR {
            continue;
        }
        if n <= 0 {
            return false;
        }
        b = &b[n as usize..];
    }
    true
}

fn enter_raw() {
    // SAFETY: SAVED was set before any caller can run and is never written again.
    let saved = unsafe { SAVED };
    if let Some(mut t) = saved {
        // SAFETY: `t` is a valid termios copied from tcgetattr.
        unsafe {
            libc::cfmakeraw(&mut t);
            libc::tcsetattr(0, libc::TCSADRAIN, &t);
        }
    }
    raw_write(1, ENTER);
}

/// Restores the terminal. Uses only async-signal-safe calls.
fn leave_raw() {
    raw_write(1, LEAVE);
    // SAFETY: as in `enter_raw`.
    if let Some(t) = unsafe { SAVED } {
        // SAFETY: `t` is the termios the terminal had at startup.
        unsafe { libc::tcsetattr(0, libc::TCSANOW, &t) };
    }
}

extern "C" fn on_signal(sig: libc::c_int) {
    let code = crate::sys::errno();
    match sig {
        libc::SIGWINCH => {}
        libc::SIGTSTP => {
            leave_raw();
            // SAFETY: raise is async-signal-safe; SIGSTOP suspends here until SIGCONT.
            unsafe { libc::raise(libc::SIGSTOP) };
            enter_raw();
        }
        _ => {
            if ACTIVE.swap(false, SeqCst) {
                leave_raw();
            }
            // SAFETY: both calls are async-signal-safe. The signal is delivered with its
            // default action once this handler returns.
            unsafe {
                libc::signal(sig, libc::SIG_DFL);
                libc::raise(sig);
            }
            return;
        }
    }
    let fd = WAKE.load(SeqCst);
    let byte = if sig == libc::SIGTSTP { b"c" } else { b"w" };
    // SAFETY: writing one byte to our own non-blocking pipe; a full pipe already wakes the reader.
    unsafe {
        libc::write(fd, byte.as_ptr().cast(), 1);
        set_errno(code);
    }
}

unsafe fn set_errno(code: i32) {
    #[cfg(target_os = "macos")]
    // SAFETY: __error returns the calling thread's errno location.
    unsafe {
        *libc::__error() = code
    };
    #[cfg(target_os = "linux")]
    // SAFETY: __errno_location returns the calling thread's errno location.
    unsafe {
        *libc::__errno_location() = code
    };
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let _ = code;
}

/// The terminal in raw mode on its alternate screen. Dropping it restores everything.
pub struct Term {
    wake: RawFd,
    input: Vec<u8>,
    /// When the pending input stops waiting for the rest of a sequence.
    due: Option<Instant>,
    shown: Option<Grid>,
    pub depth: Depth,
}

impl Term {
    /// Takes over the terminal on stdin and stdout.
    pub fn open(depth: Depth) -> Option<Term> {
        let mut pipe = [0; 2];
        // SAFETY: the calls below only fill the local buffers passed to them, SAVED is written
        // before any handler that reads it is installed, and no other thread uses it.
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(0, &mut t) != 0 || libc::pipe(pipe.as_mut_ptr()) != 0 {
                return None;
            }
            SAVED = Some(t);
            for fd in pipe {
                libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK);
                libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
            }
            WAKE.store(pipe[1], SeqCst);
            ACTIVE.store(true, SeqCst);
            let mut act: libc::sigaction = std::mem::zeroed();
            act.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
            libc::sigfillset(&mut act.sa_mask);
            for sig in [
                libc::SIGWINCH,
                libc::SIGTSTP,
                libc::SIGTERM,
                libc::SIGHUP,
                libc::SIGINT,
                libc::SIGQUIT,
            ] {
                libc::sigaction(sig, &act, std::ptr::null_mut());
            }
        }
        enter_raw();
        Some(Term {
            wake: pipe[0],
            input: vec![],
            due: None,
            shown: None,
            depth,
        })
    }

    /// (columns, rows)
    pub fn size(&self) -> (usize, usize) {
        // SAFETY: `w` is a valid winsize that the ioctl only fills.
        let w = unsafe {
            let mut w: libc::winsize = std::mem::zeroed();
            libc::ioctl(1, libc::TIOCGWINSZ, &mut w);
            w
        };
        match (w.ws_col, w.ws_row) {
            (0, _) | (_, 0) => (80, 24),
            (c, r) => (c.min(1024) as usize, r.min(512) as usize),
        }
    }

    pub fn set_depth(&mut self, depth: Depth) {
        self.depth = depth;
        self.shown = None;
    }

    /// Shows `grid`. Returns false when the terminal is gone.
    pub fn draw(&mut self, grid: Grid) -> bool {
        let bytes = encode(self.shown.as_ref(), &grid, self.depth);
        self.shown = Some(grid);
        raw_write(1, &bytes)
    }

    /// The next event, `Ok(None)` at the deadline, or `Err` when the terminal is gone.
    pub fn next(&mut self, deadline: Option<Instant>) -> Result<Option<Event>, ()> {
        loop {
            let now = Instant::now();
            let late = self.due.is_some_and(|d| now >= d);
            match decode(&self.input, late) {
                Ok((e, n)) => {
                    self.input.drain(..n);
                    self.due = None;
                    return Ok(Some(e));
                }
                Err(true) if self.due.is_none() => self.due = Some(now + ESC_WAIT),
                Err(_) => {}
            }
            let until = [self.due, deadline].into_iter().flatten().min();
            if deadline.is_some_and(|d| now >= d) {
                return Ok(None);
            }
            let ms = until.map_or(-1, |u| {
                let left = u.saturating_duration_since(now);
                left.as_micros().div_ceil(1000).min(60_000) as i32
            });
            let mut fds = [0, self.wake].map(|fd| libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            });
            // SAFETY: `fds` is an array of two valid pollfd values.
            if unsafe { libc::poll(fds.as_mut_ptr(), 2, ms) } < 0 {
                if crate::sys::errno() == libc::EINTR {
                    continue;
                }
                return Err(());
            }
            let mut buf = [0u8; 1024];
            if fds[1].revents != 0 {
                // SAFETY: the read is bounded by the buffer's length.
                let n = unsafe { libc::read(self.wake, buf.as_mut_ptr().cast(), buf.len()) };
                if buf[..n.max(0) as usize].contains(&b'c') {
                    self.shown = None;
                }
                return Ok(Some(Event::Resize));
            }
            if fds[0].revents != 0 {
                // SAFETY: the read is bounded by the buffer's length.
                let n = unsafe { libc::read(0, buf.as_mut_ptr().cast(), buf.len()) };
                if n < 0 && matches!(crate::sys::errno(), libc::EINTR | libc::EAGAIN) {
                    continue;
                }
                if n <= 0 {
                    return Err(());
                }
                self.input.extend_from_slice(&buf[..n as usize]);
                self.due = None;
            }
        }
    }
}

impl Drop for Term {
    fn drop(&mut self) {
        if ACTIVE.swap(false, SeqCst) {
            leave_raw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(mut b: &[u8]) -> Vec<Event> {
        let mut v = vec![];
        while let Ok((e, n)) = decode(b, true) {
            v.push(e);
            b = &b[n..];
        }
        v
    }

    fn key(key: Key) -> Event {
        Event::Key {
            key,
            ctrl: false,
            alt: false,
        }
    }

    #[test]
    fn input_sequences_decode() {
        assert_eq!(
            all("a\u{e9}\r\x7f\x1b[A\x1bOB\x1b[5~\x1b[20~".as_bytes()),
            [
                key(Key::Char('a')),
                key(Key::Char('\u{e9}')),
                key(Key::Enter),
                key(Key::Backspace),
                key(Key::Up),
                key(Key::Down),
                key(Key::PageUp),
                key(Key::F(9)),
            ]
        );
        assert_eq!(all(b"\x1b"), [key(Key::Esc)]);
        assert_eq!(
            all(b"\x1b[<0;5;9M\x1b[<64;1;1M"),
            [Event::Click { row: 8 }, Event::ScrollUp]
        );
        assert_eq!(
            all(b"\x1b[200~qd\x1b[201~j"),
            [Event::Other, key(Key::Char('j'))]
        );
        assert_eq!(
            all(b"\x1b]11;rgb:0000/0/00\x07j\x1b]11;rgb:ffff/fff/f\x1b\\"),
            [
                Event::Background { light: false },
                key(Key::Char('j')),
                Event::Background { light: true },
            ]
        );
        assert_eq!(all(b"\x1bP1+r524742=8\x1b\\"), [Event::TrueColor]);
    }

    #[test]
    fn incomplete_sequences_wait() {
        for b in [
            &b"\x1b"[..],
            b"\x1b[",
            b"\x1b[1;",
            b"\xe3\x81",
            b"\x1b[200~x",
        ] {
            assert_eq!(decode(b, false), Err(true), "{b:?}");
        }
        assert_eq!(decode(b"", true), Err(false));
    }

    #[test]
    fn colour_depth_follows_the_environment() {
        let depth = |vars: &[(&str, &str)]| {
            depth_from_env(|k| vars.iter().find(|v| v.0 == k).map(|v| v.1.into()))
        };
        assert_eq!(depth(&[("TERM", "xterm-256color")]), Depth::C256);
        assert_eq!(
            depth(&[("TERM", "xterm"), ("COLORTERM", "TrueColor")]),
            Depth::True
        );
        assert_eq!(depth(&[("TERM", "xterm"), ("NO_COLOR", "1")]), Depth::Mono);
        assert_eq!(
            depth(&[("TERM", "screen"), ("COLORTERM", "truecolor")]),
            Depth::C256
        );
        assert_eq!(depth(&[("TERM", "xterm")]), Depth::C16);
        assert_eq!(
            (nearest(0xFF0000, 16, 255), nearest(0x111111, 0, 15)),
            (196, 0)
        );
    }

    #[test]
    fn wide_characters_are_clipped_whole() {
        let mut g = Grid::new(4, 1);
        assert_eq!(g.put(0, 0, 4, "a\u{65e5}\u{672c}", Style::default()), 3);
        assert_eq!(width("\u{65e5}e\u{301}"), 3);
    }
}
