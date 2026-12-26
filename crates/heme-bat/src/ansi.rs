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

/// Whether an ESC or a UTF-8 C1 control starts at `at`.
pub fn is_control(b: &[u8], at: usize) -> bool {
    match b.get(at) {
        Some(0x1B) => true,
        Some(0xC2) => b.get(at + 1).is_some_and(|c| is_c1_trail(*c)),
        _ => false,
    }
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
    let to = to.min(b.len());
    let mut at = from.min(to);
    loop {
        at = find_byte2(b, at, to, 0x1B, 0xC2);
        if at >= to || is_control(&b[..to], at) {
            return at;
        }
        at += 1;
    }
}

/// End of a control-string body from `start`; `pending` becomes `None` when it closes here.
pub fn string_end(b: &[u8], start: usize, pending: &mut Pending) -> usize {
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

/// End of a CSI body at `body` made of parameters and a final byte only, the common case.
#[inline(always)]
fn csi_end_fast(b: &[u8], body: usize) -> Option<usize> {
    let mut j = body;
    while j < b.len() && matches!(b[j], 0x20..=0x3F) {
        j += 1;
    }
    (j < b.len() && matches!(b[j], 0x40..=0x7E)).then_some(j + 1)
}

/// How `strip_into` treats two-byte `ESC` + final pairs. `KeepPairs` leaves them to a downstream
/// markup parser, and keeps a closing link delimiter of an unfinished intermediate run, so that
/// a stripped sequence cannot swallow it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Strip {
    All,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only Markdown rendering keeps pairs")
    )]
    KeepPairs,
}

/// What `KeepPairs` has to look at again after a scan.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScanKind {
    Drop,
    Pair,
    OpenIntermediate,
    CancelledIntermediate,
}

/// Scan the control at `at`. Returns its end, its kind, and the end of the part whose executed
/// C0 bytes survive stripping (0 when there are none).
pub fn scan_control(b: &[u8], at: usize, pending: &mut Pending) -> (usize, ScanKind, usize) {
    use ScanKind::*;
    let n = b.len();
    if n - at < 2 {
        return (n, Drop, 0);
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
            return (n, Drop, keep(n));
        }
        if is_cancel(b[first]) {
            return (first + 1, Drop, keep(first));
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
        return (i, Drop, keep);
    }
    let string = string_pending_for(code);
    if string != Pending::None {
        *pending = string;
        let end = string_end(b, body, pending);
        return (end, Drop, if saw_c0 { first } else { 0 });
    }
    if c1 {
        return (at + 2, Drop, 0);
    }
    // ESC, any intermediates, then a final byte. Another ESC or a UTF-8 lead stays for the caller.
    let mut i = first;
    let mut saw_inter = false;
    while i < n && (matches!(b[i], 0x20..=0x2F) || is_seq_embedded(b[i])) {
        saw_inter |= matches!(b[i], 0x20..=0x2F);
        saw_c0 |= is_c0_executed(b[i]);
        i += 1;
    }
    let keep = if saw_c0 { i } else { 0 };
    match b.get(i) {
        Some(0x30..=0x7E) if i == at + 1 => (i + 1, Pair, 0),
        Some(0x30..=0x7E) => (i + 1, Drop, keep),
        Some(c) if is_cancel(*c) && saw_inter => (i + 1, CancelledIntermediate, keep),
        Some(c) if is_cancel(*c) => (i + 1, Drop, keep),
        _ if saw_inter => (i, OpenIntermediate, keep),
        _ => (i, Drop, keep),
    }
}

/// End of the escape sequence at `at`, or `at` for ordinary text.
#[inline]
pub fn sequence_end(b: &[u8], at: usize) -> usize {
    if at >= b.len() {
        return at;
    }
    if b[at] == 0x1B
        && b.get(at + 1) == Some(&b'[')
        && let Some(end) = csi_end_fast(b, at + 2)
    {
        return end;
    }
    if is_control(b, at) {
        scan_control(b, at, &mut { Pending::None }).0
    } else {
        at
    }
}

/// The first closing link delimiter in `b[from..to]`, or the clamped end.
pub fn find_link_closer(b: &[u8], from: usize, to: usize) -> usize {
    let end = to.min(b.len());
    let closer = |c: &u8| matches!(c, b')' | b'"' | b'\'');
    let found = b.get(from..end).and_then(|s| s.iter().position(closer));
    found.map_or(end, |k| from + k)
}

fn push_executed_c0(b: &[u8], out: &mut Vec<u8>) {
    out.extend(b.iter().filter(|c| is_c0_executed(**c)));
}

/// Append `b` without its control sequences. C0 bytes that a terminal executes inside a sequence
/// survive. `pending` carries across lines, never files.
///
/// Neither removing a control nor appending to `out` may join a stray 0xC2 with a later byte
/// into a C1 control, so such a 0xC2 becomes U+FFFD.
pub fn strip_into(b: &[u8], pending: &mut Pending, mode: Strip, out: &mut Vec<u8>) {
    const REPLACEMENT: &[u8] = "\u{fffd}".as_bytes();
    let n = b.len();
    let mut i = if *pending == Pending::None {
        0
    } else {
        string_end(b, 0, pending)
    };
    while i < n {
        let at = find_control(b, i, n);
        if at > i {
            if is_c1_trail(b[i]) && out.last() == Some(&0xC2) {
                out.pop();
                out.extend_from_slice(REPLACEMENT);
            }
            if at < n && b[at - 1] == 0xC2 {
                out.extend_from_slice(&b[i..at - 1]);
                out.extend_from_slice(REPLACEMENT);
            } else {
                out.extend_from_slice(&b[i..at]);
            }
        }
        if at >= n {
            return;
        }
        if b[at] == 0x1B
            && b.get(at + 1) == Some(&b'[')
            && let Some(end) = csi_end_fast(b, at + 2)
        {
            i = end;
            continue;
        }
        let (end, kind, c0_end) = scan_control(b, at, pending);
        let from = at + 1;
        i = end;
        let body_end = match (mode, kind) {
            (Strip::KeepPairs, ScanKind::Pair) => {
                out.extend_from_slice(&b[at..end]);
                continue;
            }
            (Strip::KeepPairs, ScanKind::OpenIntermediate) => end,
            (Strip::KeepPairs, ScanKind::CancelledIntermediate) => end - 1,
            _ => {
                if c0_end > from {
                    push_executed_c0(&b[from..c0_end], out);
                }
                continue;
            }
        };
        // Everything from the first closing link delimiter on is kept.
        let keep = find_link_closer(b, from, body_end);
        if c0_end > from {
            push_executed_c0(&b[from..c0_end.min(keep)], out);
        }
        let kept = b[keep..body_end].iter();
        out.extend(kept.filter(|c| !matches!(c, 0 | 0x7F)));
    }
}
