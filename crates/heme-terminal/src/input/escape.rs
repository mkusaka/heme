//! Escape sequences: keys, mouse reports and the short replies.
use super::*;

/// Function key `n`.
fn function(n: u32) -> Option<char> {
    char::from_u32(F1 as u32 + n - 1)
}

/// Keys that end in `~`, by number.
fn tilde_key(n: u64) -> Option<char> {
    let n = n as u32;
    match n {
        1 | 7 => Some(HOME),
        2 => Some(INSERT),
        3 => Some(DELETE),
        4 | 8 => Some(END),
        5 => Some(PAGE_UP),
        6 => Some(PAGE_DOWN),
        11..=15 => function(n - 10),
        17..=21 => function(n - 11),
        23..=26 => function(n - 12),
        28 | 29 => function(n - 13),
        31..=34 => function(n - 14),
        _ => None,
    }
}

fn letter_key(b: u8) -> Option<char> {
    match b {
        b'A' => Some(UP),
        b'B' => Some(DOWN),
        b'C' => Some(RIGHT),
        b'D' => Some(LEFT),
        b'H' => Some(HOME),
        b'F' => Some(END),
        b'P'..=b'S' => function((b - b'P') as u32 + 1),
        b'M' => Some(ENTER),
        _ => None,
    }
}

/// Modifier bits of an xterm parameter.
fn modifiers(p: u64) -> u8 {
    (p.saturating_sub(1) & 63) as u8
}

fn kind(sub: u64) -> KeyKind {
    match sub {
        2 => KeyKind::Repeat,
        3 => KeyKind::Release,
        _ => KeyKind::Press,
    }
}

/// Characters for the keypad keys that type one.
fn keypad(k: u32) -> u32 {
    match k {
        57414 => ENTER as u32,
        57417..=57424 => k - 67,
        57425 | 57426 => k - 77,
        _ => k,
    }
}

/// How parsing a sequence ended.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// More bytes must come.
    Open,
    /// A byte that no sequence contains.
    Broken,
    TooLong,
    Final(u8),
}

/// A parsed control sequence.
pub struct Csi {
    marker: u8,
    inter: u8,
    /// Something in the parameters that no known sequence has.
    odd: bool,
    pub end: End,
    /// First sub-parameter of the first five parameters.
    pub p: [u64; 5],
    /// The kind of key event.
    sub1: u64,
    shifted: u64,
    base: u64,
    pub len: usize,
}

impl Csi {
    /// Parses what follows the introducer at `from`.
    pub fn parse(b: &[u8], from: usize) -> Csi {
        let marker = b.get(from).copied().filter(|b| (0x3C..=0x3F).contains(b));
        let mut c = Csi {
            marker: marker.unwrap_or(0),
            inter: 0,
            odd: false,
            end: End::Open,
            p: [0; 5],
            sub1: 0,
            shifted: 0,
            base: 0,
            len: b.len(),
        };
        let limit = from - 2 + MAX_CSI;
        let (mut field, mut sub, mut value) = (0, 0, 0u64);
        let (mut negative, mut digits) = (false, false);
        for i in from + marker.is_some() as usize..b.len() {
            if i >= limit {
                (c.end, c.len) = (End::TooLong, i);
                break;
            }
            match b[i] {
                d @ b'0'..=b'9' => {
                    if c.inter != 0 {
                        c.inter = 0xFF;
                    } else {
                        value = (value * 10 + (d - b'0') as u64).min(MAX_PARAM);
                    }
                    digits = true;
                }
                // Positions outside the window are negative in some terminals.
                b'-' if c.marker == b'<'
                    && c.inter == 0
                    && matches!(field, 1 | 2)
                    && sub == 0
                    && !negative
                    && !digits =>
                {
                    (value, negative) = (0, true);
                }
                b @ (b';' | b':' | 0x40..=0x7E) => {
                    if negative && (!digits || b == b':') {
                        c.inter = 0xFF;
                    }
                    let v = if negative { 0 } else { value };
                    let separator = matches!(b, b';' | b':');
                    if separator && c.inter != 0 {
                        c.inter = 0xFF;
                    } else {
                        match (field, sub) {
                            (0..=4, 0) => c.p[field] = v,
                            (1, 1) => c.sub1 = v,
                            (0, 1) => c.shifted = v,
                            (0, 2) => c.base = v,
                            _ => c.odd |= v != 0,
                        }
                    }
                    if !separator {
                        (c.end, c.len) = (End::Final(b), i + 1);
                        break;
                    }
                    (field, sub) = if b == b';' {
                        (field + 1, 0)
                    } else {
                        (field, sub + 1)
                    };
                    (value, negative, digits) = (0, false, false);
                }
                // rxvt ends some keys with a dollar sign.
                b'$' if c.marker == 0
                    && c.inter == 0
                    && (field, sub) == (0, 0)
                    && digits
                    && tilde_key(value).is_some() =>
                {
                    c.p[0] = value;
                    (c.end, c.len) = (End::Final(b'$'), i + 1);
                    break;
                }
                b @ 0x20..=0x2F => c.inter = if c.inter == 0 { b } else { 0xFF },
                0x3C..=0x3F => c.inter = 0xFF,
                _ => {
                    (c.end, c.len) = (End::Broken, i);
                    break;
                }
            }
        }
        c
    }

    /// Whether this is the report of a resize that the host puts into the input.
    pub fn is_host_report(&self) -> bool {
        self.marker == b'='
            && self.inter == 0
            && self.end == End::Final(b't')
            && matches!(self.p[0], 48 | 49)
    }

    /// Whether the host report also says that the process was suspended.
    pub fn is_resume(&self) -> bool {
        self.is_host_report() && self.p[0] == 49
    }

    fn is_paste_start(&self) -> bool {
        (self.marker, self.inter, self.end) == (0, 0, End::Final(b'~'))
            && self.p == [200, 0, 0, 0, 0]
            && !self.odd
            && (self.sub1, self.shifted, self.base) == (0, 0, 0)
    }

    fn resize(&self, inband: bool) -> Event {
        resize(self.p[2], self.p[1], self.p[4], self.p[3], inband)
    }

    fn pressed(&self, key: char, mods: u8, kind: KeyKind, form: &Form) -> Event {
        let code = key as u32;
        Event::Key {
            code,
            mods,
            kind,
            key: code,
            us_key: form.us_keys.then_some(code),
        }
    }

    /// The Kitty encoding: key, alternatives, modifiers, kind and text.
    fn kitty(&self, form: &Form) -> Event {
        let key = self.p[0] as u32;
        let mods = modifiers(self.p[1]);
        let code = if is_text(self.p[2]) {
            self.p[2] as u32
        } else if mods & SHIFT != 0 && is_text(self.shifted) {
            self.shifted as u32
        } else {
            keypad(key)
        };
        let us_key = if self.base > 0 && is_scalar(self.base) {
            Some(self.base as u32)
        } else {
            (form.us_keys && key != 0).then_some(key)
        };
        Event::Key {
            code,
            mods,
            kind: kind(self.sub1),
            key,
            us_key,
        }
    }

    /// The meaning of a complete sequence that began at `at`. `host` allows host reports.
    pub fn event(&self, at: usize, form: &Form, host: bool) -> Event {
        let unknown = unknown(at, self.len);
        let End::Final(end) = self.end else {
            return unknown;
        };
        let p = &self.p;
        let mods = modifiers(p[1]);
        let named =
            |k: Option<char>| k.map_or(unknown, |k| self.pressed(k, mods, kind(self.sub1), form));
        match (self.marker, self.inter, end) {
            (0, 0, b'u') => {
                let bad =
                    !is_scalar(p[0]) || (0x80..0xA0).contains(&p[0]) || p[0] == 0 && !is_text(p[2]);
                if bad { unknown } else { self.kitty(form) }
            }
            (0, 0, b'~') if p[0] == 27 && p[2] != 0 => match p[2] {
                27 => key(ESCAPE, mods),
                13 => key(ENTER, mods),
                9 => key(TAB, mods),
                8 | 127 => key(BACKSPACE, mods),
                c if is_text(c) => typed(c as u32, mods),
                _ => unknown,
            },
            (0, 0, b'~') => named(tilde_key(p[0])),
            (0, 0, b'$' | b'^' | b'@') if p[1] == 0 && p[2] == 0 => {
                let mods = match end {
                    b'$' => SHIFT,
                    b'^' => CTRL,
                    _ => SHIFT | CTRL,
                };
                tilde_key(p[0]).map_or(unknown, |k| self.pressed(k, mods, KeyKind::Press, form))
            }
            (0, 0, b'Z') => key(TAB, SHIFT | mods),
            (0, 0, b'I' | b'O') => Event::Focus(end == b'I'),
            (0, 0, b't') if p[0] == 48 => self.resize(true),
            (0, 0, b't') => unknown,
            // F3, unless it can only be a cursor position.
            (0, 0, b'R') => {
                let plain = (p[0], p[1]) == (0, 0) || p[0] == 1 && p[1] >= 2;
                named(function(3).filter(|_| plain && !form.kitty))
            }
            (0, 0, b'a'..=b'd') if p[0] == 0 && p[1] == 0 => letter_key(end - 32)
                .map_or(unknown, |k| self.pressed(k, SHIFT, KeyKind::Press, form)),
            (0, 0, b'M') => unknown,
            (0, 0, _) => named(letter_key(end)),
            (b'<', 0, b'M' | b'm') => {
                mouse(p[0], (p[1], p[2]), end == b'm', form).unwrap_or(unknown)
            }
            (b'?', 0, b'u') => Event::KittyFlags(p[0] as u32),
            (b'?', 0, b'c') => Event::DeviceAttrs,
            (b'?', 0, b'n') if p[0] == 997 && matches!(p[1], 1 | 2) => Event::Background {
                light: p[1] == 2,
                rgb: None,
            },
            (b'?', b'$', b'y') if p[1] <= 4 => Event::Mode {
                mode: p[0] as u32,
                value: p[1] as u8,
            },
            (b'=', 0, b'w') => Event::Frames {
                n: p[0] as u32,
                mark: p[1] as u32,
            },
            _ if host && self.is_host_report() => self.resize(false),
            _ => unknown,
        }
    }
}

/// A resize to at most the size that is supported, with the pixels scaled to match.
pub fn resize(cols: u64, rows: u64, width: u64, height: u64, inband: bool) -> Event {
    let scale = |pixels: u64, raw: u64, cells: usize| {
        let cells = cells as u64;
        let n = if raw <= cells || raw == 0 {
            pixels
        } else {
            pixels / raw * cells
        };
        n.min(u32::MAX as u64) as u32
    };
    let (c, r) = (
        cols.min(MAX_COLS as u64) as usize,
        rows.min(MAX_ROWS as u64) as usize,
    );
    Event::Resize {
        cols: c,
        rows: r,
        width: scale(width, cols, c),
        height: scale(height, rows, r),
        inband,
    }
}

/// A mouse report with button code `cb` at a position that counts from 1.
fn mouse(cb: u64, at: (u64, u64), release: bool, form: &Form) -> Option<Event> {
    let low = (cb & 3) as u8;
    let extra = cb & 128 != 0;
    let wheel = !extra && cb & 64 != 0;
    let held = (0..3).find(|b| form.held_buttons >> b & 1 != 0);
    let mut button = if extra { low + 4 } else { low };
    let kind = if cb & 256 != 0 {
        MouseKind::Leave
    } else if cb & 32 != 0 {
        if wheel {
            button = held.unwrap_or(3);
        }
        if !extra && button == 3 {
            MouseKind::Move
        } else {
            MouseKind::Drag
        }
    } else if wheel {
        if release {
            return None;
        }
        match low {
            0 => MouseKind::ScrollUp,
            1 => MouseKind::ScrollDown,
            2 => MouseKind::ScrollLeft,
            _ => MouseKind::ScrollRight,
        }
    } else if !extra && low == 3 {
        // The classic encoding does not say which button was released.
        button = held.filter(|_| release)?;
        MouseKind::Release
    } else if release {
        MouseKind::Release
    } else {
        MouseKind::Press
    };
    let place = |n: u64, cell: u32| {
        let n = n.saturating_sub(1);
        if !form.pixels {
            return (n as u32, 128);
        }
        let within = |cell: u64| (n % cell * 256).checked_div(cell);
        match n.checked_div(cell as u64) {
            Some(at) => (at as u32, within(cell as u64).unwrap_or(0) as u8),
            None => (0, 128),
        }
    };
    let (col, sub_x) = place(at.0, form.cell.0);
    let (row, sub_y) = place(at.1, form.cell.1);
    let bit = |mask: u64, m: u8| if cb & mask != 0 { m } else { 0 };
    Some(Event::Mouse {
        kind,
        button,
        col,
        row,
        mods: bit(4, SHIFT) | bit(8, ALT) | bit(16, CTRL),
        sub: (sub_x, sub_y),
    })
}

/// What an escape sequence turned out to be.
pub enum Step {
    Event(Event),
    PasteStart,
    /// The rest of the sequence must be skipped.
    Drain,
}

/// Decodes the sequence that starts `b`, which begins with an escape byte. Returns how many
/// bytes it takes, or `None` when more must come first.
pub fn escape(b: &[u8], last: bool, form: &Form, host: bool) -> Option<(Step, usize)> {
    let event = |e, n| Some((Step::Event(e), n));
    let all = || last.then(|| (Step::Event(unknown(0, b.len())), b.len()));
    match b.get(1) {
        None => last.then(|| (Step::Event(key(ESCAPE, 0)), 1)),
        Some(b'[') if b.get(2) == Some(&b'[') => match b.get(3) {
            // The Linux console's function keys.
            None => all(),
            Some(f @ b'A'..=b'E') => {
                let f = function((f - b'A') as u32 + 1);
                event(f.map_or(unknown(0, 4), |f| key(f, 0)), 4)
            }
            Some(0..0x20 | 0x7F) => event(unknown(0, 3), 3),
            Some(_) => event(unknown(0, 4), 4),
        },
        Some(b'[') => {
            let c = Csi::parse(b, 2);
            match c.end {
                End::Open if b.len() == 2 && last => event(key('[', ALT), 2),
                End::Open => all(),
                End::Broken => event(unknown(0, c.len.max(2)), c.len.max(2)),
                End::TooLong => Some((Step::Drain, c.len)),
                _ if c.is_paste_start() => Some((Step::PasteStart, c.len)),
                End::Final(b'M') if c.len == 3 => {
                    // The oldest mouse encoding: three bytes with an offset of 32.
                    let Some(&[cb, col, row]) = b.get(3..6) else {
                        return all();
                    };
                    let cb = cb.wrapping_sub(32) as u64;
                    let at = |v: u8| v.wrapping_sub(33) as u64 + 1;
                    let release = cb & 3 == 3 && cb & 96 == 0;
                    let e = mouse(cb, (at(col), at(row)), release, form);
                    event(e.unwrap_or(unknown(0, 6)), 6)
                }
                _ => event(c.event(0, form, host), c.len),
            }
        }
        Some(b'O') if b.len() == 2 => last.then(|| (Step::Event(typed(b'O' as u32, ALT)), 2)),
        Some(b'O') => application(b, last),
        Some(_) => {
            let (e, n) = plain(b, 1, ALT, last)?;
            let e = if let Event::Unknown { .. } = e {
                unknown(0, n)
            } else {
                e
            };
            event(e, n)
        }
    }
}

/// `ESC O` keys, with modifiers that some terminals put in between.
fn application(b: &[u8], last: bool) -> Option<(Step, usize)> {
    const LIMIT: usize = 18;
    let mut p = [0u64; 2];
    let (mut i, mut second) = (2, 0);
    while i < b.len().min(LIMIT) {
        match b[i] {
            d @ b'0'..=b'9' if p[second] < 1000 => {
                p[second] = p[second] * 10 + (d - b'0') as u64;
            }
            b'0'..=b'9' => {}
            b';' if second == 0 => second = 1,
            _ => break,
        }
        i += 1;
    }
    let event = |e, n| Some((Step::Event(e), n));
    if i >= LIMIT {
        return Some((Step::Drain, i));
    }
    let Some(&end) = b.get(i) else {
        return last.then(|| (Step::Event(unknown(0, b.len())), b.len()));
    };
    if let 0x20..=0x3F = end {
        return Some((Step::Drain, i));
    }
    if !(0x40..=0x7E).contains(&end) {
        return event(unknown(0, i), i);
    }
    let mods = modifiers(p[second]);
    let pad = match end {
        b'X' => b'=',
        b'j'..=b'o' => end - b'j' + b'*',
        b'p'..=b'y' => end - b'p' + b'0',
        _ => 0,
    };
    let e = match end {
        _ if pad != 0 => typed(pad as u32, mods),
        b'a'..=b'd' => letter_key(end - 32).map_or(unknown(0, i + 1), |k| key(k, mods | CTRL)),
        _ => letter_key(end).map_or(unknown(0, i + 1), |k| key(k, mods)),
    };
    event(e, i + 1)
}
