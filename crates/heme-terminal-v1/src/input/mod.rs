//! Decodes what a terminal sends: keys in the classic and the Kitty encodings, mouse reports,
//! pastes, and replies to questions, which may arrive in pieces and inside each other.
pub(crate) mod escape;
mod replies;
pub(crate) mod stream;

use crate::caps::Kind;
pub(crate) use escape::Csi;
pub(crate) use replies::Reply;
pub use stream::InputStream;

/// The event for a size from the system: columns, rows, and then both in pixels.
pub(crate) fn size_event(size: (u16, u16, u16, u16)) -> Event {
    let [c, r, w, h] = [size.0, size.1, size.2, size.3].map(u64::from);
    escape::resize(c, r, w, h, false)
}

/// The sequence that puts a size from the system into the input.
pub(crate) fn resize_report(resumed: bool, cols: u16, rows: u16, w: u16, h: u16) -> String {
    let code = if resumed { 49 } else { 48 };
    format!("\x1b[={code};{rows};{cols};{h};{w}t")
}

/// Keys that are not characters. The Kitty protocol gives them codes for private use.
pub const TAB: char = '\t';
pub const ENTER: char = '\r';
pub const ESCAPE: char = '\u{1b}';
pub const BACKSPACE: char = '\u{7f}';
pub const INSERT: char = '\u{e004}';
pub const DELETE: char = '\u{e005}';
pub const LEFT: char = '\u{e006}';
pub const RIGHT: char = '\u{e007}';
pub const UP: char = '\u{e008}';
pub const DOWN: char = '\u{e009}';
pub const PAGE_UP: char = '\u{e00a}';
pub const PAGE_DOWN: char = '\u{e00b}';
pub const HOME: char = '\u{e00c}';
pub const END: char = '\u{e00d}';
pub const F1: char = '\u{e014}';

pub const SHIFT: u8 = 1;
pub const ALT: u8 = 2;
pub const CTRL: u8 = 4;

pub(crate) const MAX_COLS: usize = 1024;
pub(crate) const MAX_ROWS: usize = 512;

const MILLISECOND: u64 = 1_000_000;
/// How long a lone escape byte may still become a longer sequence.
pub(crate) const ESC_TIMEOUT: u64 = 25 * MILLISECOND;
pub(crate) const REPLY_TIMEOUT: u64 = 250 * MILLISECOND;
pub(crate) const PASTE_TIMEOUT: u64 = 5000 * MILLISECOND;
pub(crate) const MAX_CSI: usize = 256;
pub(crate) const MAX_PASTE: usize = 1 << 20;
const MAX_PARAM: u64 = 1_000_000_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyKind {
    Press,
    Repeat,
    Release,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MouseKind {
    Press,
    Release,
    Drag,
    Move,
    ScrollUp,
    ScrollDown,
    ScrollLeft,
    ScrollRight,
    Leave,
}

/// Something in the input. `Paste` and `Unknown` hold the range of their bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Key {
        /// The character typed, or one of the codes above.
        code: u32,
        mods: u8,
        kind: KeyKind,
        /// The key without modifiers.
        key: u32,
        /// The key at the same place on a US keyboard, when the terminal reports it.
        us_key: Option<u32>,
    },
    Mouse {
        kind: MouseKind,
        button: u8,
        col: u32,
        row: u32,
        mods: u8,
        /// Position within the cell, in 256ths.
        sub: (u8, u8),
    },
    Paste {
        at: usize,
        len: usize,
    },
    Focus(bool),
    /// Whether the terminal supports or uses a private mode.
    Mode {
        mode: u32,
        value: u8,
    },
    KittyFlags(u32),
    Background {
        light: bool,
        rgb: Option<u32>,
    },
    Foreground(u32),
    Palette {
        slot: u8,
        rgb: u32,
    },
    TrueColor,
    Version {
        kind: Kind,
        version: (u16, u16, u16),
    },
    DeviceAttrs,
    Unknown {
        at: usize,
        len: usize,
    },
    Resize {
        cols: usize,
        rows: usize,
        /// Size in pixels.
        width: u32,
        height: u32,
        /// Reported by the terminal in the input instead of by the system.
        inband: bool,
    },
    Frames {
        n: u32,
        mark: u32,
    },
}

impl Event {
    /// The key and modifiers when the event types something, which a release does not.
    pub fn typed(&self) -> Option<(char, u8)> {
        match *self {
            Event::Key {
                kind: KeyKind::Release,
                ..
            } => None,
            Event::Key { code, mods, .. } => Some((char::from_u32(code)?, mods)),
            _ => None,
        }
    }
}

/// Facts from earlier input that change how later input reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Form {
    /// Mouse positions are in pixels.
    pub pixels: bool,
    /// Cell size in pixels.
    pub cell: (u32, u32),
    /// The terminal reports US keys.
    pub us_keys: bool,
    pub kitty: bool,
    pub held_buttons: u8,
}

fn unknown(at: usize, end: usize) -> Event {
    Event::Unknown { at, len: end - at }
}

/// A press of a key that is not a character.
fn key(key: char, mods: u8) -> Event {
    let code = key as u32;
    Event::Key {
        code,
        mods,
        kind: KeyKind::Press,
        key: code,
        us_key: None,
    }
}

/// A press that typed `c`.
fn typed(c: u32, mods: u8) -> Event {
    Event::Key {
        code: c,
        mods,
        kind: KeyKind::Press,
        key: if (0x41..=0x5A).contains(&c) {
            c + 32
        } else {
            c
        },
        us_key: None,
    }
}

fn is_text(c: u64) -> bool {
    c >= 32 && c != 127 && !(0x80..0xA0).contains(&c) && is_scalar(c)
}

fn is_scalar(c: u64) -> bool {
    u32::try_from(c).is_ok_and(|c| char::from_u32(c).is_some())
}

/// The key for a control byte.
fn control(b: u8) -> Event {
    match b {
        b'\t' => key(TAB, 0),
        b'\r' | b'\n' => key(ENTER, 0),
        8 | 127 => key(BACKSPACE, 0),
        27 => key(ESCAPE, 0),
        0 => key(' ', CTRL),
        1..=26 => key((b + 96) as char, CTRL),
        _ => key((b + 64) as char, CTRL),
    }
}

/// Decodes one byte or character that starts at `at`. `None` when more bytes must come first.
pub(crate) fn plain(b: &[u8], at: usize, mods: u8, last: bool) -> Option<(Event, usize)> {
    let first = b[at];
    if first < 0x20 || first == 0x7F {
        let mut event = control(first);
        if let Event::Key { mods: m, .. } = &mut event {
            *m |= mods;
        }
        return Some((event, at + 1));
    }
    let n = match first {
        0..0x80 => return Some((typed(first as u32, mods), at + 1)),
        0xC2..0xE0 => 2,
        0xE0..0xF0 => 3,
        0xF0..0xF5 => 4,
        _ => return Some((unknown(at, at + 1), at + 1)),
    };
    let have = &b[at..(at + n).min(b.len())];
    match std::str::from_utf8(have) {
        Ok(s) => {
            let c = s.chars().next().map_or(0, |c| c as u32);
            let event = if c < 0xA0 {
                unknown(at, at + n)
            } else {
                typed(c, mods)
            };
            Some((event, at + n))
        }
        // The bytes so far are the start of a character.
        Err(e) if e.error_len().is_none() => last.then(|| (unknown(at, b.len()), b.len())),
        Err(_) => Some((unknown(at, at + 1), at + 1)),
    }
}
