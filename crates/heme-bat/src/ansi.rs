//! Boundaries of terminal control sequences, following the VT500 state machine: ESC and UTF-8
//! encoded C1 introducers, with C0 controls embedded inside a sequence.
use crate::lut::find_byte2;

/// A control string left open at the end of a line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pending {
    None,
    /// OSC, which BEL also ends.
    Osc,
    /// DCS, SOS, PM and APC.
    UntilSt,
}

fn is_c1_trail(c: u8) -> bool {
    c & 0xE0 == 0x80
}

fn is_cancel(c: u8) -> bool {
    matches!(c, 0x18 | 0x1A)
}

fn is_control(b: &[u8], at: usize) -> bool {
    b[at] == 0x1B || (b[at] == 0xC2 && b.get(at + 1).is_some_and(|c| is_c1_trail(*c)))
}

/// Controls a terminal executes in the middle of a sequence without ending it.
fn is_c0_executed(c: u8) -> bool {
    matches!(c, 1..=0x1F) && !is_cancel(c) && c != 0x1B
}

fn is_seq_embedded(c: u8) -> bool {
    c == 0 || c == 0x7F || is_c0_executed(c)
}

fn string_pending_for(code: u8) -> Pending {
    match code {
        b']' => Pending::Osc,
        b'P' | b'X' | b'^' | b'_' => Pending::UntilSt,
        _ => Pending::None,
    }
}

/// The first ESC or C1 control in `b[from..to]`, or `to`. A C1 lead at `to - 1` is not one.
pub fn find_control(b: &[u8], from: usize, to: usize) -> usize {
    let mut at = from;
    loop {
        at = find_byte2(b, at, to, 0x1B, 0xC2);
        if at >= to || is_control(&b[..to], at) {
            return at;
        }
        at += 1;
    }
}

/// End of a control-string body from `start`; `pending` becomes `None` when it closes here.
fn string_end(b: &[u8], start: usize, pending: &mut Pending) -> usize {
    let osc = *pending == Pending::Osc;
    let mut i = start;
    while i < b.len() {
        let after = match b[i] {
            0x1B if b.get(i + 1) == Some(&b'\\') => i + 2,
            0x1B => i,
            0x07 if osc => i + 1,
            c if is_cancel(c) => i + 1,
            0xC2 if is_control(b, i) => {
                if b[i + 1] == 0x9C {
                    i + 2
                } else {
                    i
                }
            }
            _ => {
                i += 1;
                continue;
            }
        };
        *pending = Pending::None;
        return after;
    }
    i
}

/// Scan the control at `at`. Returns its end, and the end of the part whose executed C0 bytes
/// survive stripping (0 when there are none).
fn scan_control(b: &[u8], at: usize, pending: &mut Pending) -> (usize, usize) {
    let n = b.len();
    if n - at < 2 {
        return (n, 0);
    }
    let c1 = b[at] == 0xC2;
    let mut first = at + 1;
    let mut saw_c0 = false;
    if !c1 {
        while first < n && is_seq_embedded(b[first]) {
            saw_c0 |= is_c0_executed(b[first]);
            first += 1;
        }
        let keep = |end| if saw_c0 { end } else { 0 };
        if first >= n {
            return (n, keep(n));
        }
        if is_cancel(b[first]) {
            return (first + 1, keep(first));
        }
    }
    // C1 U+0080..U+009F is ESC followed by 0x40..0x5F.
    let (code, body) = if c1 {
        (b[at + 1] - 0x40, at + 2)
    } else {
        (b[first], first + 1)
    };
    if code == b'[' {
        let mut i = body;
        while i < n && (matches!(b[i], 0x20..=0x3F) || is_seq_embedded(b[i])) {
            saw_c0 |= is_c0_executed(b[i]);
            i += 1;
        }
        let keep = if saw_c0 { i } else { 0 };
        if i < n && (matches!(b[i], 0x40..=0x7E) || is_cancel(b[i])) {
            i += 1;
        }
        return (i, keep);
    }
    let string = string_pending_for(code);
    if string != Pending::None {
        *pending = string;
        let end = string_end(b, body, pending);
        return (end, if saw_c0 { first } else { 0 });
    }
    if c1 {
        return (at + 2, 0);
    }
    // ESC, any intermediates, then a final byte. Another ESC or a UTF-8 lead stays for the caller.
    let mut i = first;
    while i < n && (matches!(b[i], 0x20..=0x2F) || is_seq_embedded(b[i])) {
        saw_c0 |= is_c0_executed(b[i]);
        i += 1;
    }
    let keep = if saw_c0 { i } else { 0 };
    if i < n && (matches!(b[i], 0x30..=0x7E) || is_cancel(b[i])) {
        i += 1;
    }
    (i, keep)
}

/// End of the escape sequence at `at`, or `at` for ordinary text.
#[inline]
pub fn sequence_end(b: &[u8], at: usize) -> usize {
    if at < b.len() && is_control(b, at) {
        scan_control(b, at, &mut { Pending::None }).0
    } else {
        at
    }
}

/// Append `b` to the empty line buffer `out` without its control sequences. C0 bytes that a
/// terminal executes inside a sequence survive. `pending` carries across lines, never files.
pub fn strip_into(b: &[u8], pending: &mut Pending, out: &mut Vec<u8>) {
    let n = b.len();
    let mut i = if *pending == Pending::None {
        0
    } else {
        string_end(b, 0, pending)
    };
    while i < n {
        let at = find_control(b, i, n);
        // Removing a control must not fuse a stray 0xC2 with a later byte into a C1 control.
        if at < n && at > i && b[at - 1] == 0xC2 {
            out.extend_from_slice(&b[i..at - 1]);
            out.extend_from_slice("\u{fffd}".as_bytes());
        } else {
            out.extend_from_slice(&b[i..at]);
        }
        if at >= n {
            return;
        }
        let (end, keep) = scan_control(b, at, pending);
        if keep > at + 1 {
            out.extend(b[at + 1..keep].iter().filter(|c| is_c0_executed(**c)));
        }
        i = end;
    }
}
