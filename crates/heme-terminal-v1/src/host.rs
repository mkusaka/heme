//! The terminal on standard input and output, in raw mode on its alternate screen.
use crate::exit;
pub use crate::exit::now;
use crate::input::{Event, Form, InputStream, resize_report};
use std::io::Write as _;

const PASTE_SLACK: u64 = 5_000_000;
const CHUNK: usize = 512;
/// Shortest buffer that `read` accepts, enough for a size report.
pub const MIN_READ: usize = 32;

/// What `read` returned.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input {
    /// This many bytes from the terminal.
    Bytes(usize),
    /// This many bytes that report a new size. They are written here instead of coming from the
    /// terminal, but only where they do not cut through anything that does.
    Report(usize),
    Timeout,
    /// The terminal is gone.
    Closed,
}

/// An open terminal. Dropping it restores everything.
pub struct Host {
    pub(crate) active: bool,
    pub(crate) resized: bool,
    pub(crate) resumed: bool,
    /// Follows the input to know where a report may go.
    pub(crate) frames: InputStream,
    pub(crate) pending: Vec<u8>,
    /// Set by `over`, which does not start a session that has to end.
    #[cfg(test)]
    turn: Option<crate::tests::support::Turn>,
}

/// What `Host::open` turns on, each with what turns it off again: the alternate screen, a hidden
/// cursor, focus reports, bracketed paste, the mouse in SGR coordinates, and size reports.
pub const ENTER: [(&[u8], &[u8]); 7] = [
    (b"\x1b[?1049h", b"\x1b[r\x1b[?1049l"),
    (b"\x1b[?25l", b"\x1b[?2026l\x1b]8;;\x1b\\\x1b[0m\x1b[?25h"),
    (b"\x1b[?1004h", b"\x1b[?1004l"),
    (b"\x1b[?2004h", b"\x1b[?2004l"),
    (b"\x1b[?1003h", b"\x1b[?1003l"),
    (b"\x1b[?1006h", b"\x1b[?1006l"),
    (b"\x1b[?2048h", b"\x1b[?2048l"),
];

/// What `Host::open` asks: 24-bit colour, version, background, and then the modes and the Kitty
/// keyboard.
pub const PROBES: &[u8] = b"\x1bP+q524742\x1b\\\x1b[>q\x1b]11;?\x1b\\\x1b[?2031$p\x1b[?2027$p\
    \x1b[?1016$p\x1b[?2026$p\x1b[?u\x1b[c";

impl Host {
    /// Takes over the terminal and asks it what it can do. Fails with an errno.
    pub fn open() -> Result<Host, i32> {
        exit::enter()?;
        let host = Host {
            active: true,
            resized: false,
            resumed: false,
            frames: InputStream::new(),
            pending: vec![],
            #[cfg(test)]
            turn: None,
        };
        if ENTER.iter().all(|(on, off)| exit::step(on, off)) && exit::write_bounded(PROBES) {
            Ok(host)
        } else {
            Err(exit::errno())
        }
    }

    /// A host over descriptors that need not be a terminal.
    #[cfg(test)]
    pub(crate) fn over(input: i32, output: i32) -> Host {
        exit::FDS.set((input, output));
        Host {
            active: true,
            resized: false,
            resumed: false,
            frames: InputStream::new(),
            pending: vec![],
            turn: Some(crate::tests::support::Turn::take()),
        }
    }

    pub fn now(&self) -> u64 {
        now()
    }

    /// Columns and rows, and then the same in pixels.
    pub fn size(&self) -> (u16, u16, u16, u16) {
        exit::size()
    }

    /// Restores the terminal.
    pub fn close(&mut self) {
        if std::mem::take(&mut self.active) {
            #[cfg(test)]
            if self.turn.is_some() {
                return;
            }
            exit::leave();
        }
    }

    /// Shows `frame`. Returns false when the terminal is gone.
    pub fn write(&mut self, frame: &[u8]) -> bool {
        if self.active && !exit::write_all(frame) {
            self.close();
        }
        self.active
    }

    /// Something in the input is unfinished, so a report would cut through it.
    pub(crate) fn is_inside(&self) -> bool {
        let d = &self.frames.decoder;
        !d.is_idle() || d.at < self.pending.len()
    }

    /// Whether the input so far is part of a string or paste whatever follows.
    pub(crate) fn is_committed(&self) -> bool {
        let seen = self.frames.observed.min(self.pending.len());
        self.frames.decoder.mode.deadline() != 0
            || seen > 0 && self.frames.has_promotable(&self.pending[..seen])
    }

    pub(crate) fn follow(&mut self, now: u64) {
        while self.frames.decode(&self.pending, now, false).is_some() {}
        self.frames.decoder.drop_paste(&self.pending);
        self.frames.compact(&mut self.pending);
    }

    pub(crate) fn expire(&mut self, now: u64) {
        if self.is_inside() || self.frames.deadline != 0 {
            self.follow(now);
        }
    }

    pub(crate) fn note_input(&mut self, b: &[u8], now: u64) {
        let idle = |h: &Host| h.pending.is_empty() && h.frames.decoder.saved.is_empty();
        let plain = !b.contains(&0x1B) && b.last().is_some_and(u8::is_ascii);
        if plain
            && idle(self)
            && self.frames.decoder.is_idle()
            && !self.frames.decoder.has_text()
            && self.frames.deadline == 0
        {
            return;
        }
        let mut rest = b;
        while !rest.is_empty() {
            if idle(self) && self.frames.decoder.in_paste(now) {
                // Nothing but these bytes can end a paste.
                match rest.iter().position(|c| matches!(c, 3 | 0x1B)) {
                    None => return,
                    Some(at) => rest = &rest[at..],
                }
            }
            let (part, tail) = rest.split_at(rest.len().min(CHUNK));
            self.pending.extend_from_slice(part);
            self.follow(now);
            rest = tail;
        }
    }

    /// Postpones the end of an unfinished sequence to `due`, when the reader of the input gives
    /// up on it.
    pub fn sync_deadline(&mut self, due: u64) {
        if due == 0 || !self.is_inside() {
            return;
        }
        if self.frames.deadline != 0 {
            self.frames.deadline = self.frames.deadline.max(due);
        }
        if let Some(d) = self.frames.decoder.mode.deadline_mut() {
            *d = (*d).max(due);
        }
    }

    /// When a report that waits for the end of a sequence stops waiting, or zero.
    pub(crate) fn report_deadline(&self) -> u64 {
        match self.frames.decoder.paste_deadline() {
            Some(d) => d.saturating_add(PASTE_SLACK),
            None if self.is_inside() => self.frames.deadline,
            None => 0,
        }
    }

    /// When to look at the time again in a wait until `deadline`, which is zero when it has no
    /// limit.
    pub(crate) fn effective_deadline(&self, deadline: u64) -> u64 {
        let due = self.report_deadline();
        if (self.resized || self.resumed) && due != 0 && (deadline == 0 || due < deadline) {
            due
        } else {
            deadline
        }
    }

    /// Whether to go on waiting although the time is over.
    pub(crate) fn goes_on(&mut self, deadline: u64, waiting: bool, now: u64) -> bool {
        let was_key = self.frames.decoder.mode.deadline() == 0;
        let due = |h: &Host| if h.is_inside() { h.frames.deadline } else { 0 };
        let before = due(self);
        self.expire(now);
        if waiting && !self.is_inside() {
            return true;
        }
        let promoted = was_key && self.frames.decoder.in_string();
        let rearmed = waiting && before != 0 && now >= before && due(self) > now;
        (promoted || rearmed) && (deadline == 0 || now < deadline)
    }

    fn report(&mut self, out: &mut [u8]) -> Input {
        let (cols, rows, width, height) = self.size();
        self.resized = false;
        let resumed = std::mem::take(&mut self.resumed);
        let text = resize_report(resumed, cols, rows, width, height);
        out[..text.len()].copy_from_slice(text.as_bytes());
        Input::Report(text.len())
    }

    /// Reads input into `out`, which holds at least `MIN_READ` bytes. Waits until `deadline`, or
    /// without limit when it is zero.
    pub fn read(&mut self, deadline: u64, out: &mut [u8]) -> Input {
        if !self.active {
            return Input::Closed;
        }
        loop {
            let waiting = self.resized || self.resumed;
            let until = self.effective_deadline(deadline);
            let mut input = false;
            if self.is_committed() {
                self.expire(now());
            } else if waiting && self.is_inside() && self.frames.deadline != 0 {
                let now = now();
                if now >= self.frames.deadline {
                    // Bytes that already arrived may still finish the sequence.
                    input = exit::has_input();
                    if !input {
                        self.expire(now);
                    }
                }
            }
            if waiting && !self.is_inside() {
                return self.report(out);
            }
            if !input {
                let Ok(ready) = exit::wait(until) else {
                    self.close();
                    return Input::Closed;
                };
                if ready.resized {
                    self.resumed |= ready.resumed;
                    if self.is_inside() && (self.is_committed() || !ready.input) {
                        self.expire(now());
                    }
                    if !self.is_inside() {
                        return self.report(out);
                    }
                    self.resized = true;
                }
                if !ready.input {
                    if ready.resized || self.goes_on(deadline, waiting, now()) {
                        continue;
                    }
                    return Input::Timeout;
                }
            }
            match exit::read(out) {
                Ok(n) if n > 0 => {
                    self.note_input(&out[..n], now());
                    return Input::Bytes(n);
                }
                Err(libc::EINTR) => {}
                Err(libc::EAGAIN) => {
                    let now = now();
                    if deadline != 0 && now >= deadline && !self.goes_on(deadline, waiting, now) {
                        return Input::Timeout;
                    }
                }
                _ => {
                    self.close();
                    return Input::Closed;
                }
            }
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.close();
    }
}

pub(crate) const KITTY: u8 = 1;
pub(crate) const PIXELS: u8 = 2;
pub(crate) const THEME: u8 = 4;
pub(crate) const UNICODE: u8 = 16;

/// Optional modes. Each is turned on once the terminal says that it knows it, unless it was on
/// before.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Modes {
    pub(crate) want: u8,
    pub(crate) on: u8,
    pub(crate) preexisting: u8,
    pub(crate) tried: u8,
    /// Flags of the Kitty keyboard protocol to ask for, or zero.
    pub kitty: u8,
    pub(crate) pixels_ok: bool,
}

impl Modes {
    pub fn new(kitty: u8) -> Modes {
        Modes {
            want: 0,
            on: 0,
            preexisting: 0,
            tried: 0,
            kitty,
            pixels_ok: false,
        }
    }

    /// Whether `apply` has something to do.
    pub fn is_pending(&self) -> bool {
        self.want != 0
    }

    /// Reads the state of a mode: 1 and 3 mean on, 2 means off, and the rest unknown.
    fn hear_state(&mut self, bit: u8, value: u8) -> bool {
        self.want &= if value == 2 { 0xFF } else { !bit };
        match value {
            1 | 3 if self.on & bit == 0 => self.preexisting |= bit,
            1 | 3 => {}
            _ => self.preexisting &= !bit,
        }
        value == 2
    }

    pub fn hear(&mut self, event: Event, form: Form) {
        let sized = form.cell.0 > 0 && form.cell.1 > 0;
        let mut ask = 0;
        match event {
            Event::KittyFlags(_) => ask = KITTY,
            Event::Mode { mode: 1016, value } => {
                self.pixels_ok = self.hear_state(PIXELS, value);
                if self.pixels_ok && sized {
                    ask = PIXELS;
                } else {
                    self.want &= !PIXELS;
                }
            }
            Event::Mode { mode: 2031, value } if self.hear_state(THEME, value) => ask = THEME,
            Event::Mode { mode: 2027, value } if self.hear_state(UNICODE, value) => ask = UNICODE,
            Event::Resize { .. } if self.pixels_ok && sized => ask = PIXELS,
            Event::Resize { .. } if !sized => self.want &= !PIXELS,
            _ => {}
        }
        if (self.on | self.preexisting | self.tried) & ask == 0 {
            self.want |= ask;
        }
    }

    /// Turns on the modes that the terminal supports. Returns false when the terminal is gone.
    pub fn apply(&mut self, host: &mut Host) -> bool {
        let kitty = if self.kitty == 0 { KITTY } else { 0 };
        let want = std::mem::take(&mut self.want) & !(kitty | self.preexisting);
        self.tried |= want;
        let mut push = vec![];
        // Writing to a vector cannot fail.
        let _ = write!(push, "\x1b[>{}u\x1b[?u", self.kitty);
        let steps: [(u8, &[u8], &[u8]); 4] = [
            (KITTY, &push, b"\x1b[<u"),
            (PIXELS, b"\x1b[?1016h\x1b[?1016$p", b"\x1b[?1016l"),
            (THEME, b"\x1b[?2031h", b"\x1b[?2031l"),
            (UNICODE, b"\x1b[?2027h", b"\x1b[?2027l"),
        ];
        for (bit, on, off) in steps {
            if want & bit == 0 {
                continue;
            }
            if !exit::step(on, off) {
                host.close();
                return false;
            }
            self.on |= bit;
        }
        true
    }
}
