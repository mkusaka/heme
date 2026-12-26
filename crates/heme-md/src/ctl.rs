//! Scanning and stripping of ESC / C1 control sequences (semantics of pkg/ansi/scan.blood).
use memchr::{memchr2, memchr3};

/// A control string (OSC, DCS, ...) that stays open across lines.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

/// Whether an ESC or a UTF-8 encoded C1 starts at `at`.
pub fn is_control(b: &[u8], at: usize) -> bool {
    match b.get(at) {
        Some(0x1b) => true,
        Some(0xc2) => b.get(at + 1).is_some_and(|c| is_c1_trail(*c)),
        _ => false,
    }
}

/// First ESC or UTF-8 encoded C1 at or after `from`, or `b.len()`.
pub fn find_control(b: &[u8], from: usize) -> usize {
    let mut at = from.min(b.len());
    while let Some(k) = memchr2(0x1b, 0xc2, &b[at..]) {
        at += k;
        if is_control(b, at) {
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
    if is_control(b, at) {
        scan(b, at, &mut Pending::None).0
    } else {
        at
    }
}

/// `sequence_end` with a short cut for the SGR sequences this program writes itself.
#[inline(always)]
pub fn escape_end(b: &[u8], at: usize) -> usize {
    if let [0x1b, b'[', rest @ ..] = &b[at..] {
        for (k, c) in rest.iter().take(5).enumerate() {
            match c {
                b'm' => return at + k + 3,
                b'0'..=b';' => {}
                _ => break,
            }
        }
    }
    sequence_end(b, at)
}

fn push_executed(b: &[u8], out: &mut Vec<u8>) {
    out.extend(b.iter().filter(|c| is_executed(**c)));
}

/// What `strip_into` does with ESC sequences that Markdown could still read as text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Strip {
    /// Removes them like all others.
    #[cfg_attr(not(test), expect(dead_code, reason = "for callers without markup"))]
    All,
    /// Keeps ESC pairs. An unfinished run of intermediates keeps what follows its first
    /// link-closing delimiter.
    KeepPairs,
}

/// First link-closing delimiter of `b[from..to]`, or the end of that range.
fn link_closer(b: &[u8], from: usize, to: usize) -> usize {
    let to = to.min(b.len());
    if from >= to {
        return to;
    }
    memchr3(b')', b'"', b'\'', &b[from..to]).map_or(to, |k| from + k)
}

const REPLACEMENT: &[u8] = "\u{fffd}".as_bytes();

/// Appends `b` to `out` without control sequences. A stray 0xC2 is replaced where removing a
/// sequence, or appending to `out`, would make it a C1 together with the next byte.
pub fn strip_into(b: &[u8], pending: &mut Pending, mode: Strip, out: &mut Vec<u8>) {
    let mut i = 0;
    if *pending != Pending::None {
        i = string_end(b, 0, pending);
    }
    while i < b.len() {
        let at = find_control(b, i);
        let run = &b[i..at];
        if run.first().is_some_and(|c| is_c1_trail(*c)) && out.last() == Some(&0xc2) {
            out.pop();
            out.extend_from_slice(REPLACEMENT);
        }
        match run {
            [head @ .., 0xc2] if at < b.len() => {
                out.extend_from_slice(head);
                out.extend_from_slice(REPLACEMENT);
            }
            _ => out.extend_from_slice(run),
        }
        if at == b.len() {
            return;
        }
        let (end, kind, c0) = scan(b, at, pending);
        match kind {
            Kind::Pair if mode == Strip::KeepPairs => out.extend_from_slice(&b[at..end]),
            Kind::Unfinished { cancelled } if mode == Strip::KeepPairs => {
                let stop = if cancelled { end - 1 } else { end };
                let keep = link_closer(b, at + 1, stop);
                if c0 > at + 1 {
                    push_executed(&b[at + 1..c0.min(keep)], out);
                }
                out.extend(b[keep..stop].iter().filter(|c| **c != 0 && **c != 0x7f));
            }
            _ => {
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
        strip_into(s, &mut Pending::None, Strip::KeepPairs, &mut out);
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
        strip_into(b"a\x1bPxx", &mut p, Strip::KeepPairs, &mut out);
        strip_into(b"yy", &mut p, Strip::KeepPairs, &mut out);
        strip_into(b"z\x1b\\b", &mut p, Strip::KeepPairs, &mut out);
        assert_eq!(out, b"ab");
        assert!(p == Pending::None);
    }
}

#[cfg(test)]
pub mod testing {
    //! Private helpers for the translated tests.
    pub fn string_end(b: &[u8], start: usize, pending: &mut super::Pending) -> usize {
        super::string_end(b, start, pending)
    }
    pub fn find_link_closer(b: &[u8], from: usize, to: usize) -> usize {
        super::link_closer(b, from, to)
    }
}
