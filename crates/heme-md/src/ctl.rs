//! Scanning and stripping of ESC / C1 control sequences (semantics of pkg/ansi/scan.blood).
use memchr::memchr2;

/// A control string (OSC, DCS, ...) that stays open across lines.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pending {
    None,
    Osc,
    UntilSt,
}

enum Kind {
    Drop,
    /// ESC plus one byte: kept, because Markdown may give the second byte a meaning.
    Pair,
    /// Ended inside its intermediate bytes, or cancelled there by CAN / SUB.
    Unfinished {
        cancelled: bool,
    },
}

fn is_c1_trail(c: u8) -> bool {
    c & 0xe0 == 0x80
}
fn is_cancel(c: u8) -> bool {
    c & 0xfd == 0x18
}
/// C0 bytes a terminal executes even inside ESC / CSI (all but NUL, CAN, SUB and ESC).
fn is_executed(c: u8) -> bool {
    (1..=0x1f).contains(&c) && !is_cancel(c) && c != 0x1b
}
fn is_embedded(c: u8) -> bool {
    c == 0 || c == 0x7f || is_executed(c)
}

fn string_kind(code: u8) -> Pending {
    match code {
        b']' => Pending::Osc,
        b'P' | b'X' | b'^' | b'_' => Pending::UntilSt,
        _ => Pending::None,
    }
}

/// First ESC or UTF-8 encoded C1 at or after `from`, or `b.len()`.
pub fn find_control(b: &[u8], from: usize) -> usize {
    let mut at = from;
    while let Some(k) = memchr2(0x1b, 0xc2, &b[at..]) {
        at += k;
        if b[at] == 0x1b || b.get(at + 1).is_some_and(|c| is_c1_trail(*c)) {
            return at;
        }
        at += 1;
    }
    b.len()
}

/// Skips a control string body. If it never closes, `pending` stays set and the end is returned.
fn string_end(b: &[u8], start: usize, pending: &mut Pending) -> usize {
    let osc = *pending == Pending::Osc;
    let mut i = start;
    while i < b.len() {
        match b[i] {
            0x1b => {
                *pending = Pending::None;
                return if b.get(i + 1) == Some(&b'\\') {
                    i + 2
                } else {
                    i
                };
            }
            0x18 | 0x1a => {
                *pending = Pending::None;
                return i + 1;
            }
            0x07 if osc => {
                *pending = Pending::None;
                return i + 1;
            }
            0xc2 if b.get(i + 1).is_some_and(|c| is_c1_trail(*c)) => {
                *pending = Pending::None;
                return if b[i + 1] == 0x9c { i + 2 } else { i };
            }
            _ => i += 1,
        }
    }
    i
}

/// Reads the sequence at `at`: (end, kind, end of the range whose executed C0 bytes are kept).
fn scan(b: &[u8], at: usize, pending: &mut Pending) -> (usize, Kind, usize) {
    let n = b.len();
    if n - at < 2 {
        return (n, Kind::Drop, 0);
    }
    let c1 = b[at] == 0xc2;
    let mut first = at + 1;
    let mut saw = false;
    if !c1 {
        while first < n && is_embedded(b[first]) {
            saw |= is_executed(b[first]);
            first += 1;
        }
        if first >= n {
            return (n, Kind::Drop, if saw { n } else { 0 });
        }
        if is_cancel(b[first]) {
            return (first + 1, Kind::Drop, if saw { first } else { 0 });
        }
    }
    let code = if c1 { b[at + 1] - 0x40 } else { b[first] };
    let body = if c1 { at + 2 } else { first + 1 };
    if code == b'[' {
        let mut i = body;
        while i < n && ((0x20..=0x3f).contains(&b[i]) || is_embedded(b[i])) {
            saw |= is_executed(b[i]);
            i += 1;
        }
        let lim = if saw { i } else { 0 };
        if i < n && ((0x40..=0x7e).contains(&b[i]) || is_cancel(b[i])) {
            i += 1;
        }
        return (i, Kind::Drop, lim);
    }
    let sp = string_kind(code);
    if sp != Pending::None {
        *pending = sp;
        return (
            string_end(b, body, pending),
            Kind::Drop,
            if saw { first } else { 0 },
        );
    }
    if c1 {
        return (at + 2, Kind::Drop, 0);
    }
    let mut i = first;
    let mut inter = false;
    while i < n {
        if (0x20..=0x2f).contains(&b[i]) {
            inter = true;
        } else if is_embedded(b[i]) {
            saw |= is_executed(b[i]);
        } else {
            break;
        }
        i += 1;
    }
    let lim = if saw { i } else { 0 };
    if i < n && (0x30..=0x7e).contains(&b[i]) {
        if i == at + 1 {
            return (i + 1, Kind::Pair, 0);
        }
        return (i + 1, Kind::Drop, lim);
    }
    if i < n && is_cancel(b[i]) {
        let k = if inter {
            Kind::Unfinished { cancelled: true }
        } else {
            Kind::Drop
        };
        return (i + 1, k, lim);
    }
    let k = if inter {
        Kind::Unfinished { cancelled: false }
    } else {
        Kind::Drop
    };
    (i, k, lim)
}

/// End of the control sequence starting at `at`, or `at` itself for ordinary text.
pub fn sequence_end(b: &[u8], at: usize) -> usize {
    match b.get(at) {
        Some(0x1b) => {}
        Some(0xc2) if b.get(at + 1).is_some_and(|c| is_c1_trail(*c)) => {}
        _ => return at,
    }
    scan(b, at, &mut Pending::None).0
}

fn push_executed(b: &[u8], out: &mut Vec<u8>) {
    out.extend(b.iter().filter(|c| is_executed(**c)));
}

/// Appends `b` to `out` without control sequences. ESC pairs are kept, and an unfinished run of
/// intermediates keeps only what follows its first link-closing delimiter.
pub fn strip_into(b: &[u8], pending: &mut Pending, out: &mut Vec<u8>) {
    let mut i = 0;
    if *pending != Pending::None {
        i = string_end(b, 0, pending);
    }
    while i < b.len() {
        let at = find_control(b, i);
        out.extend_from_slice(&b[i..at]);
        if at == b.len() {
            return;
        }
        let (end, kind, c0) = scan(b, at, pending);
        match kind {
            Kind::Pair => out.extend_from_slice(&b[at..end]),
            Kind::Unfinished { cancelled } => {
                let stop = if cancelled { end - 1 } else { end };
                let keep = b[at + 1..stop]
                    .iter()
                    .position(|c| matches!(c, b')' | b'"' | b'\''))
                    .map_or(stop, |k| at + 1 + k);
                if c0 > at + 1 {
                    push_executed(&b[at + 1..c0.min(keep)], out);
                }
                out.extend(b[keep..stop].iter().filter(|c| **c != 0 && **c != 0x7f));
            }
            Kind::Drop => {
                if c0 > at + 1 {
                    push_executed(&b[at + 1..c0], out);
                }
            }
        }
        i = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(s: &[u8]) -> Vec<u8> {
        let mut out = vec![];
        strip_into(s, &mut Pending::None, &mut out);
        out
    }

    #[test]
    fn strips_csi_osc_and_c1() {
        assert_eq!(strip(b"a\x1b[1;31mb\x1b]0;t\x07c\x1b]8;;u\x1b\\d"), b"abcd");
        assert_eq!(strip("x\u{9b}31my\u{85}z é".as_bytes()), "xyz é".as_bytes());
        assert_eq!(strip(b"a\x1b[3\t1mb"), b"a\tb");
    }

    #[test]
    fn keeps_pairs_and_link_closers() {
        assert_eq!(strip(b"[a\x1b](u)"), b"[a");
        assert_eq!(strip(b"\x1bcx"), b"\x1bcx");
        assert_eq!(strip("\x1b)é".as_bytes()), ")é".as_bytes());
        assert_eq!(strip(b"a\x1b"), b"a");
    }

    #[test]
    fn control_strings_span_calls() {
        let (mut p, mut out) = (Pending::None, vec![]);
        strip_into(b"a\x1bPxx", &mut p, &mut out);
        strip_into(b"yy", &mut p, &mut out);
        strip_into(b"z\x1b\\b", &mut p, &mut out);
        assert_eq!(out, b"ab");
        assert!(p == Pending::None);
    }
}
