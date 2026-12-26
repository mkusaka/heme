//! `pkg/ansi/scan_tests.blood`, ported test by test: control boundaries, control strings across
//! calls, kept link delimiters, and guards against joined C1 controls, checked against an
//! independent byte-by-byte model.
use super::support::allocations;
use crate::ansi::{self, Pending, ScanKind, Strip};

/// Sizes at which Blood's scanner changes its strategy.
const STAGE_FLUSH: usize = 1984;
const STAGE_CAPACITY: usize = STAGE_FLUSH + 64;
const PLAIN_TILE: usize = 16_384;
const LARGE_THRESHOLD: usize = 32_768;
const LARGE_SAMPLE_LEN: usize = LARGE_THRESHOLD + 232;
const STAGE_PLAIN_LIMIT: usize = 1920;
const UTF8_REPLACEMENT: [u8; 3] = [0xEF, 0xBF, 0xBD];
const STRING_INTRODUCERS: [u8; 5] = *b"]PX^_";
const LINK_CLOSERS: [u8; 3] = *b")\"'";
const ALL_MODES: [Strip; 2] = [Strip::All, Strip::KeepPairs];
const ALL_PENDING: [Pending; 3] = [Pending::None, Pending::Osc, Pending::UntilSt];
/// What the output holds before the call: nothing, text, or a stray 0xC2.
const ALL_PREFIXES: [&[u8]; 3] = [b"", b"A", b"\xc2"];
const BIASED_ALPHABET: [u8; 37] = [
    0x00, 0x07, 0x08, 0x0A, 0x18, 0x19, 0x1A, 0x1B, 0x1F, b' ', b'"', b'\'', b'(', b')', b'0',
    b'3', b'?', b'@', b'P', b'X', b'[', b'\\', b']', b'^', b'_', b'a', b'b', b'm', b'~', 0x7F,
    0x80, 0x9B, 0x9C, 0x9D, 0x9F, 0xA9, 0xC2,
];
const MUTATION_BYTES: [u8; 12] = [
    0x00, 0x07, 0x0A, 0x18, 0x19, 0x1A, 0x1B, 0x7F, 0x80, 0x9B, 0x9C, 0xC2,
];
const SIZE_TIERS: [usize; 20] = [
    0,
    1,
    7,
    8,
    15,
    16,
    31,
    32,
    33,
    63,
    64,
    65,
    128,
    255,
    256,
    257,
    512,
    STAGE_FLUSH,
    STAGE_CAPACITY,
    4096,
];
const SEEDED_STRUCTURED_TRIALS: usize = 12;
const SEEDED_MUTATION_TRIALS: usize = 24;
const SEEDED_CHUNK_TRIALS: usize = 16;
/// Blood's runner passes one seed per run; these run every time.
const SEEDS: [u64; 4] = [1, 2, 0x9E37_79B9_7F4A_7C15, u64::MAX];

struct StripCase {
    label: &'static str,
    input: &'static [u8],
    mode: Strip,
    want: &'static [u8],
}

struct SequenceCase {
    label: &'static str,
    input: &'static [u8],
    want: usize,
}

fn is_control(b: impl AsRef<[u8]>, at: usize) -> bool {
    ansi::is_control(b.as_ref(), at)
}

fn find_control(b: impl AsRef<[u8]>, from: usize, to: usize) -> usize {
    ansi::find_control(b.as_ref(), from, to)
}

fn sequence_end(b: impl AsRef<[u8]>, at: usize) -> usize {
    ansi::sequence_end(b.as_ref(), at)
}

/// `sequence_end` without the shortcut for plain CSI sequences.
fn sequence_end_slow(b: impl AsRef<[u8]>, at: usize) -> usize {
    let b = b.as_ref();
    if ansi::is_control(b, at) {
        ansi::scan_control(b, at, &mut { Pending::None }).0
    } else {
        at
    }
}

fn string_end(b: &[u8], start: usize, pending: &mut Pending) -> usize {
    ansi::string_end(b, start, pending)
}

fn strip_into(b: impl AsRef<[u8]>, pending: &mut Pending, mode: Strip, dst: &mut Vec<u8>) {
    ansi::strip_into(b.as_ref(), pending, mode, dst);
}

#[track_caller]
fn assert_msg(ok: bool, message: impl AsRef<str>) {
    assert!(ok, "{}", message.as_ref());
}

fn mode_name(mode: Strip) -> &'static str {
    if mode == Strip::All {
        "All"
    } else {
        "KeepPairs"
    }
}

fn push_prefix(out: &mut Vec<u8>, prefix: &[u8]) {
    out.extend_from_slice(prefix);
}

/// Fails if `f` allocates.
fn budget<T>(f: impl FnOnce() -> T) -> T {
    let before = allocations();
    let result = f();
    assert_eq!(allocations(), before, "the call allocated");
    result
}

fn budget_is_control(b: impl AsRef<[u8]>, at: usize) -> bool {
    budget(|| ansi::is_control(b.as_ref(), at))
}

fn budget_find_control(b: impl AsRef<[u8]>, from: usize, to: usize) -> usize {
    budget(|| ansi::find_control(b.as_ref(), from, to))
}

fn budget_sequence_end(b: impl AsRef<[u8]>, at: usize) -> usize {
    budget(|| ansi::sequence_end(b.as_ref(), at))
}

fn budget_strip_into(b: impl AsRef<[u8]>, pending: &mut Pending, mode: Strip, dst: &mut Vec<u8>) {
    budget(|| ansi::strip_into(b.as_ref(), pending, mode, dst));
}

/// Distinct printable bytes, so swapped or shifted copies cannot hide.
fn distinct_plain_byte(index: usize) -> u8 {
    (0x21 + (index * 7) % 94) as u8
}

fn build_distinct_plain(length: usize) -> Vec<u8> {
    (0..length).map(distinct_plain_byte).collect()
}

fn build_latin1_pairs(length: usize) -> Vec<u8> {
    [0xC2, 0xA9].into_iter().cycle().take(length).collect()
}

fn push_distinct_plain(out: &mut Vec<u8>, count: usize, offset: usize) {
    out.extend((offset..offset + count).map(distinct_plain_byte));
}

fn push_repeated(out: &mut Vec<u8>, byte: u8, count: usize) {
    out.resize(out.len() + count, byte);
}

#[track_caller]
fn test_eq<T: PartialEq + std::fmt::Debug>(label: impl AsRef<str>, got: T, want: T) {
    assert_eq!(got, want, "{}", label.as_ref());
}

#[track_caller]
fn assert_bytes_eq(label: impl AsRef<str>, got: impl AsRef<[u8]>, want: impl AsRef<[u8]>) {
    let (got, want) = (got.as_ref(), want.as_ref());
    if got != want {
        let at = got.iter().zip(want).position(|(a, b)| a != b);
        let (at, label) = (at.unwrap_or(got.len().min(want.len())), label.as_ref());
        panic!(
            "{label}: byte {at} differs, lengths {} and {}",
            got.len(),
            want.len()
        );
    }
}

#[track_caller]
fn assert_pending_eq(label: impl AsRef<str>, got: Pending, want: Pending) {
    test_eq(label, got, want);
}

#[track_caller]
fn assert_strip_bytes(
    label: impl AsRef<str>,
    input: impl AsRef<[u8]>,
    mode: Strip,
    want: impl AsRef<[u8]>,
) {
    let (label, input) = (label.as_ref(), input.as_ref());
    let (mut dst, mut pending) = (Vec::new(), Pending::None);
    strip_into(input, &mut pending, mode, &mut dst);
    assert_pending_eq(label, pending, Pending::None);
    assert_bytes_eq(label, &dst, want);
}

#[track_caller]
fn assert_strip_matches_oracle(
    label: impl AsRef<str>,
    input: impl AsRef<[u8]>,
    initial: Pending,
    mode: Strip,
    prefix: &[u8],
) {
    let input = input.as_ref();
    let (mut got, mut want) = (prefix.to_vec(), prefix.to_vec());
    let mut pending = initial;
    let mut oracle = Oracle::new(initial, mode);
    strip_into(input, &mut pending, mode, &mut got);
    oracle.strip_into(input, &mut want);
    let tag = format!(
        "{} [mode={mode:?} init={initial:?} prefix={prefix:?}]",
        label.as_ref()
    );
    assert_pending_eq(&tag, pending, oracle.pending);
    assert_bytes_eq(&tag, &got, &want);
}

#[track_caller]
fn assert_strip_both_modes(label: impl AsRef<str>, input: impl AsRef<[u8]>) {
    let input = input.as_ref();
    for mode in ALL_MODES {
        assert_strip_matches_oracle(&label, input, Pending::None, mode, b"");
    }
}

/// `All` leaves no control, and `KeepPairs` only complete two-byte pairs that introduce nothing.
#[track_caller]
fn assert_output_sanitized(label: &str, output: &[u8], mode: Strip) {
    let n = output.len();
    let mut at = ref_find_control(output, 0, n);
    if mode == Strip::All {
        assert_eq!(at, n, "{label}: a control is left");
        return;
    }
    while at < n {
        assert_eq!(output[at], 0x1B, "{label}: C1 at {at}");
        assert!(at + 1 < n, "{label}: trailing ESC at {at}");
        let code = output[at + 1];
        assert!(
            (0x30..=0x7E).contains(&code),
            "{label}: final {code} at {at}"
        );
        assert_ne!(code, b'[', "{label}: CSI at {at}");
        assert_eq!(
            oracle_string_state(code),
            Pending::None,
            "{label}: string at {at}"
        );
        at = ref_find_control(output, at + 2, n);
    }
}

/// Plain scalar reference for `find_control`.
fn ref_find_control(b: impl AsRef<[u8]>, from: usize, to: usize) -> usize {
    let b = b.as_ref();
    let end = to.min(b.len());
    (from..end)
        .find(|i| oracle_is_control_in(b, *i, end))
        .unwrap_or(end)
}

fn oracle_is_c1_trail(c: u8) -> bool {
    (0x80..=0x9F).contains(&c)
}

fn oracle_is_control_in(b: &[u8], at: usize, end: usize) -> bool {
    at < end && (b[at] == 0x1B || (b[at] == 0xC2 && at + 1 < end && oracle_is_c1_trail(b[at + 1])))
}

fn oracle_is_cancel(c: u8) -> bool {
    c == 0x18 || c == 0x1A
}

fn oracle_is_executed_c0(c: u8) -> bool {
    (0x01..=0x1F).contains(&c) && c != 0x18 && c != 0x1A && c != 0x1B
}

fn oracle_is_embedded(c: u8) -> bool {
    c == 0x00 || c == 0x7F || oracle_is_executed_c0(c)
}

fn oracle_string_state(code: u8) -> Pending {
    match code {
        b']' => Pending::Osc,
        b'P' | b'X' | b'^' | b'_' => Pending::UntilSt,
        _ => Pending::None,
    }
}

fn oracle_string_end(b: &[u8], start: usize, initial: Pending) -> (usize, Pending) {
    let n = b.len();
    let mut i = start;
    while i < n {
        let c = b[i];
        if initial == Pending::Osc && c == 0x07 || oracle_is_cancel(c) {
            return (i + 1, Pending::None);
        }
        if c == 0x1B {
            let closed = i + 1 < n && b[i + 1] == b'\\';
            return (if closed { i + 2 } else { i }, Pending::None);
        }
        if c == 0xC2 && i + 1 < n && oracle_is_c1_trail(b[i + 1]) {
            return (if b[i + 1] == 0x9C { i + 2 } else { i }, Pending::None);
        }
        i += 1;
    }
    (n, initial)
}

struct OracleStep {
    end: usize,
    pending: Pending,
    kind: ScanKind,
    c0_limit: usize,
}

fn step(end: usize, kind: ScanKind, c0_limit: usize) -> OracleStep {
    OracleStep {
        end,
        pending: Pending::None,
        kind,
        c0_limit,
    }
}

fn oracle_scan_csi(b: &[u8], body: usize) -> OracleStep {
    let n = b.len();
    let mut i = body;
    while i < n && ((0x20..=0x3F).contains(&b[i]) || oracle_is_embedded(b[i])) {
        i += 1;
    }
    let c0_limit = i;
    if i < n && ((0x40..=0x7E).contains(&b[i]) || oracle_is_cancel(b[i])) {
        i += 1;
    }
    step(i, ScanKind::Drop, c0_limit)
}

fn oracle_scan_string(b: &[u8], body: usize, state: Pending, c0_limit: usize) -> OracleStep {
    let (end, pending) = oracle_string_end(b, body, state);
    OracleStep {
        pending,
        ..step(end, ScanKind::Drop, c0_limit)
    }
}

fn oracle_scan_control(b: &[u8], at: usize) -> OracleStep {
    let n = b.len();
    if at + 1 >= n {
        return step(n, ScanKind::Drop, 0);
    }
    if b[at] == 0xC2 {
        let (code, body) = (b[at + 1] - 0x40, at + 2);
        return match oracle_string_state(code) {
            _ if code == b'[' => oracle_scan_csi(b, body),
            Pending::None => step(body, ScanKind::Drop, 0),
            state => oracle_scan_string(b, body, state, 0),
        };
    }
    let mut first = at + 1;
    while first < n && oracle_is_embedded(b[first]) {
        first += 1;
    }
    if first >= n {
        return step(n, ScanKind::Drop, n);
    }
    if oracle_is_cancel(b[first]) {
        return step(first + 1, ScanKind::Drop, first);
    }
    let code = b[first];
    if code == b'[' {
        return oracle_scan_csi(b, first + 1);
    }
    let state = oracle_string_state(code);
    if state != Pending::None {
        return oracle_scan_string(b, first + 1, state, first);
    }
    let (mut i, mut intermediates) = (first, 0);
    while i < n {
        if (0x20..=0x2F).contains(&b[i]) {
            intermediates += 1;
        } else if !oracle_is_embedded(b[i]) {
            break;
        }
        i += 1;
    }
    if i < n && (0x30..=0x7E).contains(&b[i]) {
        if i == at + 1 && intermediates == 0 {
            return step(i + 1, ScanKind::Pair, 0);
        }
        return step(i + 1, ScanKind::Drop, i);
    }
    let kind = |k| if intermediates > 0 { k } else { ScanKind::Drop };
    if i < n && oracle_is_cancel(b[i]) {
        return step(i + 1, kind(ScanKind::CancelledIntermediate), i);
    }
    step(i, kind(ScanKind::OpenIntermediate), i)
}

fn oracle_sequence_end(b: impl AsRef<[u8]>, at: usize) -> usize {
    let b = b.as_ref();
    if oracle_is_control_in(b, at, b.len()) {
        oracle_scan_control(b, at).end
    } else {
        at
    }
}

fn push_oracle_executed_c0(out: &mut Vec<u8>, b: &[u8], from: usize, to: usize) {
    out.extend(
        b[from..to.max(from)]
            .iter()
            .filter(|c| oracle_is_executed_c0(**c)),
    );
}

/// Independent byte-by-byte model of `strip_into`.
struct Oracle {
    pending: Pending,
    mode: Strip,
}

impl Oracle {
    fn new(pending: Pending, mode: Strip) -> Self {
        Oracle { pending, mode }
    }

    fn strip_into(&mut self, b: &[u8], out: &mut Vec<u8>) {
        let n = b.len();
        if n == 0 {
            return;
        }
        let mut i = 0;
        if self.pending != Pending::None {
            (i, self.pending) = oracle_string_end(b, 0, self.pending);
        }
        while i < n {
            let at = ref_find_control(b, i, n);
            if i < at {
                if oracle_is_c1_trail(b[i]) && out.last() == Some(&0xC2) {
                    out.pop();
                    out.extend_from_slice(&UTF8_REPLACEMENT);
                }
                if at < n && b[at - 1] == 0xC2 {
                    out.extend_from_slice(&b[i..at - 1]);
                    out.extend_from_slice(&UTF8_REPLACEMENT);
                } else {
                    out.extend_from_slice(&b[i..at]);
                }
            }
            if at == n {
                return;
            }
            let step = oracle_scan_control(b, at);
            self.pending = step.pending;
            i = step.end;
            if self.mode == Strip::All || step.kind == ScanKind::Drop {
                push_oracle_executed_c0(out, b, at + 1, step.c0_limit);
                continue;
            }
            if step.kind == ScanKind::Pair {
                out.extend_from_slice(&b[at..step.end]);
                continue;
            }
            let cancelled = step.kind == ScanKind::CancelledIntermediate;
            let body_end = step.end - usize::from(cancelled);
            let keep = (at + 1..body_end).find(|k| LINK_CLOSERS.contains(&b[*k]));
            let keep = keep.unwrap_or(body_end);
            push_oracle_executed_c0(out, b, at + 1, step.c0_limit.min(keep));
            out.extend(
                b[keep..body_end]
                    .iter()
                    .filter(|c| !matches!(c, 0x00 | 0x7F)),
            );
        }
    }
}

/// Random draws, in place of Blood's `std.Tape`.
struct Tape(u64);

impl Tape {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn bool(&mut self) -> bool {
        self.pick(2) == 1
    }

    /// A value in `lo..=hi`.
    fn span(&mut self, lo: usize, hi: usize) -> usize {
        lo + self.pick(hi - lo + 1)
    }

    fn byte(&mut self, lo: u8, hi: u8) -> u8 {
        self.span(lo.into(), hi.into()) as u8
    }

    fn of<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.pick(items.len())]
    }
}

fn draw_biased_bytes(t: &mut Tape, length: usize) -> Vec<u8> {
    (0..length).map(|_| t.of(&BIASED_ALPHABET)).collect()
}

fn push_drawn_csi_body(out: &mut Vec<u8>, t: &mut Tape) {
    let params = if t.bool() {
        t.span(0, 8)
    } else {
        t.span(34, 44)
    };
    for _ in 0..params {
        let b = match t.pick(8) {
            0 => 0x00,
            1 => 0x7F,
            2 => 0x08,
            3 => 0x0A,
            _ => t.byte(0x20, 0x3F),
        };
        out.push(b);
    }
    match t.pick(6) {
        0 => out.push(0x18),
        1 => out.push(0x1A),
        2 => out.push(0x80),
        3 => {}
        _ => out.push(t.byte(0x40, 0x7E)),
    }
}

fn push_drawn_string_body(out: &mut Vec<u8>, t: &mut Tape) {
    for _ in 0..t.span(0, 40) {
        match t.pick(8) {
            0 => out.push(0x19),
            1 => out.extend_from_slice(b"\xc2\xa9"),
            2 => out.push(0x07),
            _ => out.push(t.byte(b'a', b'z')),
        }
    }
    let ends: [&[u8]; 6] = [b"\x07", b"\x1b\\", b"\xc2\x9c", b"\x18", b"\x1a", b""];
    out.extend_from_slice(t.of(&ends));
}

fn push_drawn_token(out: &mut Vec<u8>, t: &mut Tape) {
    match t.pick(11) {
        0 => {
            for _ in 0..t.span(1, 12) {
                out.push(t.byte(b'a', b'z'));
            }
        }
        1 => out.extend_from_slice(if t.bool() { "☃" } else { "é" }.as_bytes()),
        2 => out.extend_from_slice(&[0xC2, t.byte(0xA0, 0xBF)]),
        3 => out.push(0xC2),
        4 => {
            out.push(0x1B);
            if t.bool() {
                out.push(if t.bool() { 0x0A } else { 0x7F });
            }
            out.push(b'[');
            push_drawn_csi_body(out, t);
        }
        5 => {
            out.extend_from_slice(b"\xc2\x9b");
            push_drawn_csi_body(out, t);
        }
        6 => out.extend_from_slice(&[0x1B, t.byte(0x30, 0x7E)]),
        7 => {
            out.push(0x1B);
            for _ in 0..t.span(1, 5) {
                out.push(if t.bool() {
                    t.of(&LINK_CLOSERS)
                } else {
                    t.byte(0x20, 0x2F)
                });
            }
            match t.pick(5) {
                0 => out.push(t.byte(0x30, 0x7E)),
                1 => out.push(0x18),
                2 => out.push(0x1A),
                3 => out.push(0x00),
                _ => {}
            }
        }
        8 => {
            let intro = t.of(&STRING_INTRODUCERS);
            out.extend_from_slice(&if t.bool() {
                [0x1B, intro]
            } else {
                [0xC2, intro + 0x40]
            });
            push_drawn_string_body(out, t);
        }
        9 => out.extend_from_slice(&[0xC2, t.byte(0x80, 0x9F)]),
        _ => out.push(t.byte(0, 255)),
    }
}

fn draw_structured_stream(t: &mut Tape, min_tokens: usize, max_tokens: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for _ in 0..t.span(min_tokens, max_tokens) {
        push_drawn_token(&mut out, t);
    }
    out
}

/// Lines whose ends never split a sequence, a two-byte terminator or a stray 0xC2, so stripping
/// them one by one must equal stripping the whole.
fn draw_line_safe_document(t: &mut Tape) -> Vec<Vec<u8>> {
    let mut open = Pending::None;
    let mut lines = Vec::new();
    for _ in 0..t.span(2, 10) {
        let mut line = Vec::new();
        for _ in 0..t.span(1, 5) {
            if open != Pending::None {
                if t.bool() {
                    for _ in 0..t.span(1, 20) {
                        line.push(t.byte(b'a', b'z'));
                    }
                    if open == Pending::UntilSt && t.bool() {
                        line.push(0x07);
                    }
                } else {
                    line.extend_from_slice(if open == Pending::Osc && t.bool() {
                        b"\x07"
                    } else if t.bool() {
                        b"\x1b\\"
                    } else {
                        b"\xc2\x9c"
                    });
                    open = Pending::None;
                }
                continue;
            }
            match t.pick(5) {
                0 => {
                    for _ in 0..t.span(1, 16) {
                        line.push(t.byte(b'a', b'z'));
                    }
                }
                1 => line.extend_from_slice(b"\x1b[1;32m"),
                2 => line.extend_from_slice(b"\x1b7"),
                3 => line.extend_from_slice(b"\xc2\xa9"),
                _ => {
                    let intro = t.of(&STRING_INTRODUCERS);
                    line.extend_from_slice(&[0x1B, intro]);
                    line.extend_from_slice(b"payload");
                    open = oracle_string_state(intro);
                }
            }
        }
        line.push(b'\n');
        lines.push(line);
    }
    lines
}

#[test]
fn is_control_and_sequence_end_handle_empty_past_end_c1_boundaries_and_lone_esc() {
    let empty: &[u8] = &[];
    assert!(!is_control(empty, 0));
    assert!(!is_control(empty, usize::MAX));
    test_eq("empty sequence_end 0", sequence_end(empty, 0), 0);
    test_eq(
        "empty sequence_end MAX",
        sequence_end(empty, usize::MAX),
        usize::MAX,
    );
    test_eq(
        "esc sequence_end MAX",
        sequence_end([0x1B], usize::MAX),
        usize::MAX,
    );
    assert!(!is_control([0x1B], usize::MAX));

    // Truncated C2, malformed UTF-8 (C2 7F, C1 9B), and valid non-C1 UTF-8 (C2 A0, C3 9B, E2 98 83)
    // are not controls; C2 80..=9F are.
    let lone_c2: &[u8] = &[0xC2];
    assert!(!is_control(lone_c2, 0));
    test_eq("lone c2", sequence_end(lone_c2, 0), 0);
    let out_of_range: &[u8] = &[
        0xC2, 0x7F, 0xC2, 0xA0, 0xC1, 0x9B, 0xC3, 0x9B, 0xE2, 0x98, 0x83,
    ];
    let offsets: [usize; 5] = [0, 2, 4, 6, 8];
    for offset in offsets {
        assert_msg(
            !is_control(out_of_range, offset),
            format!("non-C1 at {}", offset),
        );
        test_eq(
            format!("non-C1 sequence_end at {}", offset),
            sequence_end(out_of_range, offset),
            offset,
        )
    }
    let c1_edges: &[u8] = &[0xC2, 0x80, 0xC2, 0x9F];
    assert!(is_control(c1_edges, 0));
    test_eq("c1 0x80", sequence_end(c1_edges, 0), 2);
    assert!(is_control(c1_edges, 2));
    test_eq("c1 0x9F", sequence_end(c1_edges, 2), 4);
    assert!(!is_control(c1_edges, 4));
    test_eq("c1 past end", sequence_end(c1_edges, 4), 4);
    test_eq("c2 nul", sequence_end([0xC2, 0x00], 0), 0);

    // Lone trailing ESC consumes itself without overrunning; interrupted intermediate stops at ESC.
    let lone_esc: &[u8] = &[b'A', 0x1B];
    assert!(!is_control(lone_esc, 0));
    test_eq("lone_esc at 0", sequence_end(lone_esc, 0), 0);
    assert!(is_control(lone_esc, 1));
    test_eq("lone_esc at 1", sequence_end(lone_esc, 1), 2);
    let double_esc: &[u8] = &[0x1B, b'(', 0x1B, b'7'];
    test_eq("double_esc at 0", sequence_end(double_esc, 0), 2);
    test_eq("double_esc at 2", sequence_end(double_esc, 2), 4);

    // Two-byte ESC final boundaries (0x30..=0x7E) and DEL (0x7F, ignored before final).
    test_eq("esc 0", sequence_end(b"\x1b0x", 0), 2);
    test_eq("esc ~", sequence_end(b"\x1b~x", 0), 2);
    test_eq("esc del x", sequence_end(b"\x1b\x7fx", 0), 3);
    test_eq("esc del x slow", sequence_end_slow(b"\x1b\x7fx", 0), 3);

    // C1 CSI (C2 9B), C1 OSC (C2 9D) with BEL and C1 ST (C2 9C), and C1 DCS/SOS/PM/APC.
    test_eq("c1 csi", sequence_end(b"\xc2\x9b31mZ", 0), 5);
    test_eq("c1 osc st", sequence_end(b"\xc2\x9dhi\xc2\x9cZ", 0), 6);
    test_eq("c1 dcs st", sequence_end(b"\xc2\x90x\xc2\x9cZ", 0), 5);
    test_eq("c1 osc bel", sequence_end(b"\xc2\x9dh\x07Z", 0), 4);
    test_eq("c1 apc st", sequence_end(b"\xc2\x9f\x07x\xc2\x9cZ", 0), 6);
    test_eq("c1 pm esc st", sequence_end(b"\xc2\x9e\x07\x1b\\Z", 0), 5);
    test_eq("c1 sos st", sequence_end(b"\xc2\x98\x07\xc2\x9cZ", 0), 5);

    // Exhaustive single-byte and 0xC2-trail checks.
    for raw in 0..256 {
        let byte = raw as u8;
        let one: [u8; 1] = [byte];
        let want_one = byte == 0x1B;
        test_eq(
            format!("is_control single {}", raw),
            is_control(one, 0),
            want_one,
        );
        test_eq(
            format!("sequence_end single {}", raw),
            sequence_end(one, 0),
            if want_one { 1 } else { 0 },
        );

        let pair: [u8; 5] = [0xC2, byte, b'3', b'm', b'Z'];
        let want_c1 = oracle_is_c1_trail(byte);
        test_eq(
            format!("is_control c2+{}", raw),
            is_control(pair, 0),
            want_c1,
        );
        test_eq(
            format!("find_control c2+{}", raw),
            find_control(pair, 0, pair.len()),
            if want_c1 {
                0
            } else if byte == 0x1B {
                1
            } else {
                5
            },
        );
        test_eq(
            format!("sequence_end c2+{}", raw),
            sequence_end(pair, 0),
            oracle_sequence_end(pair, 0),
        );
        assert_strip_both_modes(format!("c2+{}", raw), pair);
    }
}

#[test]
fn find_control_clamps_past_end_bounds_handles_empty_and_reversed_ranges_and_respects_c1_cutoffs() {
    let empty: &[u8] = &[];
    test_eq("empty 0..0", find_control(empty, 0, 0), 0);
    test_eq("empty 0..9", find_control(empty, 0, 9), 0);
    test_eq(
        "empty MAX..MAX",
        find_control(empty, usize::MAX, usize::MAX),
        0,
    );

    let c1: &[u8] = &[b'A', 0xC2, 0x9B, b'B'];
    // Ending right after the 0xC2 lead excludes the 0x9B trail, so it is not a C1 control in range.
    test_eq("cutoff after c2", find_control(c1, 0, 2), 2);
    test_eq("includes trail", find_control(c1, 0, 3), 1);
    test_eq("clamped to 99", find_control(c1, 0, 99), 1);
    test_eq("clamped to MAX", find_control(c1, 0, usize::MAX), 1);
    test_eq("from trail", find_control(c1, 2, 99), 4);
    // Empty and reversed ranges return the clamped endpoint.
    test_eq("empty 2..2", find_control(c1, 2, 2), 2);
    test_eq("reversed 3..1", find_control(c1, 3, 1), 1);
    test_eq("past end 10..20", find_control(c1, 10, 20), 4);
    test_eq("reversed MAX..2", find_control(c1, usize::MAX, 2), 2)
}

#[test]
fn find_control_matches_ref_find_control_across_simd_swar_and_c1_boundaries() {
    let mut buf = build_distinct_plain(600);
    let empty: &[u8] = b"";
    test_eq(
        "empty 0..0",
        find_control(empty, 0, 0),
        ref_find_control(empty, 0, 0),
    );
    test_eq(
        "empty 0..10",
        find_control(empty, 0, 10),
        ref_find_control(empty, 0, 10),
    );
    test_eq(
        "reversed 50..10",
        find_control(&buf, 50, 10),
        ref_find_control(&buf, 50, 10),
    );
    test_eq(
        "past end 0..999",
        find_control(&buf, 0, 999),
        ref_find_control(&buf, 0, 999),
    );

    // Sweep lengths across scalar (1..=7), SWAR (8..=15), u8x16 (16..=31), u8x32 (32),
    // 33..=64 overlap, find_control_far 32-byte loop and tail, and 256-byte 8x32 loop (>= 288).
    let lengths: [usize; 20] = [
        1, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 95, 127, 128, 260, 288, 289, 576,
    ];
    let starts: [usize; 5] = [0, 1, 7, 15, 31];
    let trails: [u8; 5] = [0x7F, 0x80, 0x9F, 0xA0, 0xA9];
    for length in lengths {
        for from in starts {
            let slice = &buf[0..length];
            test_eq(
                format!("plain len={} from={}", length, from),
                find_control(slice, from, length),
                ref_find_control(slice, from, length),
            )
        }
        let step: usize = if length <= 260 { 1 } else { 15 };
        let mut pos: usize = 0;
        while pos < length {
            let orig = buf[pos];
            buf[pos] = 0x1B;
            test_eq(
                format!("esc len={} pos={}", length, pos),
                find_control(&buf, 0, length),
                ref_find_control(&buf, 0, length),
            );
            test_eq(
                format!("esc from=pos len={} pos={}", length, pos),
                find_control(&buf, pos, length),
                ref_find_control(&buf, pos, length),
            );
            buf[pos] = 0xC2;
            test_eq(
                format!("lone c2 len={} pos={}", length, pos),
                find_control(&buf, 0, length),
                ref_find_control(&buf, 0, length),
            );
            if pos + 1 < length {
                let orig_next = buf[pos + 1];
                for trail in trails {
                    buf[pos + 1] = trail;
                    test_eq(
                        format!("c2+{} len={} pos={}", trail, length, pos),
                        find_control(&buf, 0, length),
                        ref_find_control(&buf, 0, length),
                    );
                    // Cutoff right between 0xC2 and its trail byte must not report a C1 control.
                    test_eq(
                        format!("c2 cutoff len={} pos={} trail={}", length, pos, trail),
                        find_control(&buf, 0, pos + 1),
                        ref_find_control(&buf, 0, pos + 1),
                    )
                }
                buf[pos + 1] = orig_next;
            }
            buf[pos] = orig;
            pos += step;
        }
    }

    // Exercise every 32-byte vector (v0..=v7) of the 256-byte fast-skip loop for both ESC and C1,
    // including the 256-byte boundary and the exact trailing byte of a 576-byte buffer.
    for lane in 0..8 {
        let base = 32 + lane * 32;
        let probes: [usize; 3] = [base, base + 17, base + 31];
        for pos in probes {
            let orig = buf[pos];
            let orig_next = buf[pos + 1];
            buf[pos] = 0x1B;
            test_eq(
                format!("256b esc lane={} pos={}", lane, pos),
                find_control(&buf, 0, 576),
                pos,
            );
            buf[pos] = 0xC2;
            buf[pos + 1] = 0x9B;
            test_eq(
                format!("256b c1 lane={} pos={}", lane, pos),
                find_control(&buf, 0, 576),
                pos,
            );
            buf[pos + 1] = 0xA9;
            test_eq(
                format!("256b latin1 lane={} pos={}", lane, pos),
                find_control(&buf, 0, 576),
                576,
            );
            buf[pos] = orig;
            buf[pos + 1] = orig_next;
        }
    }
    // Exact 256-byte second-iteration exit (32 + 256 + 256 = 544) with hit at 543 and 544.
    buf[543] = 0x1B;
    test_eq("256b end-1", find_control(&buf, 0, 544), 543);
    buf[543] = b'a';
    buf[544] = 0x1B;
    test_eq("256b exact clean", find_control(&buf, 0, 544), 544);
    test_eq("256b at 544", find_control(&buf, 0, 545), 544);
    buf[544] = b'a';
    buf[575] = 0x1B;
    test_eq("256b at 575", find_control(&buf, 0, 576), 575);
    buf[575] = b'a';

    // SWAR near-miss bytes catch borrow and mask-bit mistakes across 8..=15-byte windows.
    let near_misses: [u8; 9] = [0x00, 0x1A, 0x1C, 0x7F, 0x80, 0x9B, 0xC1, 0xC3, 0xFF];
    for fill in near_misses {
        let mut swar: [u8; 16] = [fill; 16];
        for length in 8..=15 {
            test_eq(
                format!("swar clean fill={} len={}", fill, length),
                find_control(swar, 0, length),
                length,
            );
            for pos in 0..length {
                swar[pos] = 0x1B;
                test_eq(
                    format!("swar esc fill={} len={} pos={}", fill, length, pos),
                    find_control(swar, 0, length),
                    pos,
                );
                swar[pos] = fill;
            }
        }
    }

    // find_control_far 32..=63 remaining-byte C2 branch (not routed to find_control_c2) plus
    // overlapping 32-byte tail with a non-C1 0xC2 before a later ESC or C1.
    let mut mid = build_distinct_plain(90);
    mid[32] = 0xC2;
    mid[33] = 0xA9;
    mid[63] = 0xC2;
    mid[64] = 0x9B;
    test_eq("far mid edge c1", find_control(&mid, 0, 80), 63);
    mid[64] = 0xA9;
    mid[78] = 0x1B;
    test_eq("far mid tail esc", find_control(&mid, 0, 80), 78);
    mid[78] = 0xC2;
    mid[79] = 0x80;
    test_eq("far mid tail c1", find_control(&mid, 0, 80), 78);
    test_eq("far mid tail cutoff", find_control(&mid, 0, 79), 79);

    // Dense 0..=260 position sweep for C2 A9, C2 9B cutoff, C2 9B hit, and ESC.
    let mut raw: [u8; 280] = [b'a'; 280];
    for pos in 0..=260 {
        raw[pos] = 0xC2;
        raw[pos + 1] = 0xA9;
        test_eq(
            format!("sweep latin1 pos={}", pos),
            find_control(raw, 0, pos + 10),
            pos + 10,
        );
        raw[pos + 1] = 0x9B;
        test_eq(
            format!("sweep cutoff pos={}", pos),
            find_control(raw, 0, pos + 1),
            pos + 1,
        );
        test_eq(
            format!("sweep c1 pos={}", pos),
            find_control(raw, 0, pos + 2),
            pos,
        );
        raw[pos] = 0x1B;
        test_eq(
            format!("sweep esc pos={}", pos),
            find_control(raw, 0, pos + 1),
            pos,
        );
        raw[pos] = b'a';
        raw[pos + 1] = b'a';
    }

    // Latin-1 0xC2 0xA9 stream triggering find_control_c2 with a late C1 or ESC.
    let mut latin = build_latin1_pairs(300);
    test_eq("latin clean", find_control(&latin, 0, 300), 300);
    latin[257] = 0x9B;
    test_eq("latin late c1", find_control(&latin, 0, 300), 256);
    test_eq("latin late cutoff", find_control(&latin, 1, 257), 257);
    latin[257] = 0xA9;
    latin[259] = 0x1B;
    test_eq("latin late esc", find_control(&latin, 0, 300), 259)
}

#[test]
fn find_control_c2_and_32_64_overlap_handle_carry_and_c1_edges() {
    for length in 32..=65 {
        let mut buf = build_distinct_plain(length);
        test_eq(
            format!("overlap clean len={}", length),
            find_control(&buf, 0, length),
            length,
        );
        buf[length - 2] = 0xC2;
        buf[length - 1] = 0xA9;
        test_eq(
            format!("overlap latin1 len={}", length),
            find_control(&buf, 0, length),
            length,
        );
        buf[length - 1] = 0x9B;
        test_eq(
            format!("overlap c1 len={}", length),
            find_control(&buf, 0, length),
            length - 2,
        );
        buf[length - 2] = b'a';
        buf[length - 1] = 0x1B;
        test_eq(
            format!("overlap esc len={}", length),
            find_control(&buf, 0, length),
            length - 1,
        )
    }

    let mut blen: usize = 64;
    while blen <= 320 {
        let mut buf = build_latin1_pairs(blen);
        test_eq(
            format!("c2 clean blen={}", blen),
            find_control(&buf, 0, blen),
            blen,
        );
        // Trailing 0xC2 at exact end must not trigger carry past `end`.
        let last_orig = buf[blen - 1];
        buf[blen - 1] = 0xC2;
        test_eq(
            format!("c2 trailing blen={}", blen),
            find_control(&buf, 0, blen),
            blen,
        );
        buf[blen - 1] = last_orig;

        let edges: [usize; 9] = [31, 63, 95, 127, 159, 191, 223, 255, blen - 2];
        for p in edges {
            if p + 1 < blen {
                let mut c = Vec::<u8>::with_capacity(blen);
                c.extend_from_slice(&buf);
                c[p] = 0xC2;
                c[p + 1] = 0x7F;
                test_eq(
                    format!("c2 7f blen={} p={}", blen, p),
                    find_control(&c, 0, blen),
                    blen,
                );
                c[p + 1] = 0x80;
                test_eq(
                    format!("c2 80 blen={} p={}", blen, p),
                    find_control(&c, 0, blen),
                    p,
                );
                c[p + 1] = 0x9F;
                test_eq(
                    format!("c2 9f blen={} p={}", blen, p),
                    find_control(&c, 0, blen),
                    p,
                );
                c[p + 1] = 0xA0;
                test_eq(
                    format!("c2 a0 blen={} p={}", blen, p),
                    find_control(&c, 0, blen),
                    blen,
                );
                c[p + 1] = 0x1B;
                test_eq(
                    format!("c2 esc blen={} p={}", blen, p),
                    find_control(&c, 0, blen),
                    p + 1,
                );
                // Carry-in C1 at `p` must beat an ESC immediately after at `p + 2`.
                if p + 2 < blen {
                    c[p + 1] = 0x9B;
                    c[p + 2] = 0x1B;
                    test_eq(
                        format!("c2 carry beats esc blen={} p={}", blen, p),
                        find_control(&c, 0, blen),
                        p,
                    )
                }
            }
        }
        blen += if blen < 132 { 1 } else { 31 };
    }

    // Both orderings of ESC and C1 inside the same 64-byte block of find_control_c2, plus ESC in
    // each of the four 32-byte lanes of the 128-byte loop.
    let mut order = build_latin1_pairs(260);
    for lane in 0..4 {
        let pos = 128 + lane * 32 + 9;
        let orig = order[pos];
        order[pos] = 0x1B;
        test_eq(
            format!("c2 128b esc lane={}", lane),
            find_control(&order, 0, 260),
            pos,
        );
        order[pos] = orig;
    }
    order[10] = 0xC2;
    order[11] = 0x9B;
    order[40] = 0x1B;
    test_eq("c1 before esc", find_control(&order, 0, 260), 10);
    order[11] = 0xA9;
    order[50] = 0xC2;
    order[51] = 0x9B;
    test_eq("esc before c1", find_control(&order, 0, 260), 40)
}

#[test]
fn strip_into_guards_c1_synthesis_across_same_call_and_cross_call_appends() {
    // Cross-call: 'A', 0xC2 followed by stripped CSI then 0x9B, 'B' yields 'A', U+FFFD, 0x9B, 'B'.
    let mut dst: Vec<u8> = vec![];
    let mut pending: Pending = Pending::None;
    strip_into(b"A\xc2", &mut pending, Strip::All, &mut dst);
    strip_into(b"\x1b[31m\x9bB", &mut pending, Strip::All, &mut dst);
    assert_pending_eq("cross-call c1", pending, Pending::None);
    assert_bytes_eq("cross-call c1", &dst, b"A\xef\xbf\xbd\x9bB");

    // Valid UTF-8 split across calls (C2 A9 = U+00A9) is preserved untouched.
    let mut ok: Vec<u8> = vec![];
    let mut p2: Pending = Pending::None;
    strip_into([0xC2], &mut p2, Strip::All, &mut ok);
    strip_into([0xA9], &mut p2, Strip::All, &mut ok);
    assert_pending_eq("split utf8", p2, Pending::None);
    assert_bytes_eq("split utf8", &ok, b"\xc2\xa9");

    // Same-call stray C2 immediately before a removed sequence becomes U+FFFD so it cannot fuse with 0x9B.
    assert_strip_bytes(
        "same-call stray c2",
        b"A\xc2\x1b[1m\x9bB",
        Strip::All,
        b"A\xef\xbf\xbd\x9bB",
    );

    // Pending string closing when `dst` already ends with 0xC2 routes through strip_into_general.
    assert_strip_matches_oracle(
        "pending osc c2+9b",
        b"title\x07\x9bZ",
        Pending::Osc,
        Strip::All,
        b"\xc2",
    );
    assert_strip_matches_oracle(
        "pending osc c2+a9",
        b"title\x07\xa9Z",
        Pending::Osc,
        Strip::All,
        b"\xc2",
    );
    assert_strip_matches_oracle(
        "pending dcs c2+csi+9b",
        b"body\x1b\\\x1b[0m\x9bZ",
        Pending::UntilSt,
        Strip::All,
        b"\xc2",
    );
    assert_strip_matches_oracle(
        "pending dcs stays open",
        b"body",
        Pending::UntilSt,
        Strip::All,
        b"\xc2",
    );

    // Direct strip_into_general check with empty, ASCII, and trailing-0xC2 destinations.
    for prefix in ALL_PREFIXES {
        let mut gen_out: Vec<u8> = vec![];
        let mut ref_out: Vec<u8> = vec![];
        push_prefix(&mut gen_out, prefix);
        push_prefix(&mut ref_out, prefix);
        let mut gp: Pending = Pending::None;
        let mut oracle = Oracle::new(Pending::None, Strip::KeepPairs);
        let sample: &[u8] = b"\x9b\x1b7\xc2\x1b[0m\x80Z";
        strip_into(sample, &mut gp, Strip::KeepPairs, &mut gen_out);
        oracle.strip_into(sample, &mut ref_out);
        assert_pending_eq(format!("general {:?}", prefix), gp, oracle.pending);
        assert_bytes_eq(format!("general {:?}", prefix), &gen_out, &ref_out);
    }

    // Exhaustive single-byte fast path across all prefixes and Pending states.
    for raw in 0..256 {
        let one: [u8; 1] = [(raw as u8)];
        for prefix in ALL_PREFIXES {
            for initial in ALL_PENDING {
                assert_strip_matches_oracle(
                    format!("one byte {}", raw),
                    one,
                    initial,
                    Strip::All,
                    prefix,
                );
            }
        }
    }
}

#[test]
fn strip_into_pending_carries_osc_and_dcs_sos_pm_apc_strings_across_calls() {
    let mut dst: Vec<u8> = vec![];
    let mut p: Pending = Pending::None;
    strip_into("a\x1b]0;title", &mut p, Strip::All, &mut dst);
    assert_pending_eq("osc open", p, Pending::Osc);
    strip_into(b"", &mut p, Strip::All, &mut dst);
    assert_pending_eq("osc empty chunk", p, Pending::Osc);
    strip_into(" still\x07b", &mut p, Strip::All, &mut dst);
    assert_pending_eq("osc closed", p, Pending::None);
    assert_bytes_eq("osc text", &dst, b"ab");

    dst.clear();
    strip_into("x\x1bPdcs", &mut p, Strip::All, &mut dst);
    assert_pending_eq("dcs open", p, Pending::UntilSt);
    strip_into("body\x07more\x1b\\y", &mut p, Strip::All, &mut dst);
    assert_pending_eq("dcs closed", p, Pending::None);
    assert_bytes_eq("dcs text", &dst, b"xy");

    // C1 ST closes a pending OSC or UntilSt string on the next call.
    dst.clear();
    strip_into("a\x1bPpay", &mut p, Strip::All, &mut dst);
    assert_pending_eq("dcs c1 open", p, Pending::UntilSt);
    strip_into(b"l\xc2\x9cb", &mut p, Strip::All, &mut dst);
    assert_pending_eq("dcs c1 closed", p, Pending::None);
    assert_bytes_eq("dcs c1 text", &dst, b"ab");

    dst.clear();
    strip_into("a\x1b]0;pay", &mut p, Strip::All, &mut dst);
    assert_pending_eq("osc c1 open", p, Pending::Osc);
    strip_into(b"l\xc2\x9cb", &mut p, Strip::All, &mut dst);
    assert_pending_eq("osc c1 closed", p, Pending::None);
    assert_bytes_eq("osc c1 text", &dst, b"ab");

    // All 7-bit and C1 string introducers carry the right Pending state and ignore BEL when UntilSt.
    for intro in STRING_INTRODUCERS {
        let want_state = oracle_string_state(intro);
        let seven: [u8; 3] = [0x1B, intro, b'q'];
        let c1: [u8; 3] = [0xC2, intro + 0x40, b'q'];
        for form in 0..2 {
            dst.clear();
            p = Pending::None;
            strip_into(
                if form == 0 { seven } else { c1 },
                &mut p,
                Strip::All,
                &mut dst,
            );
            assert_pending_eq(format!("intro={} form={} open", intro, form), p, want_state);
            strip_into(b"mid\x07after\x1b\\Z", &mut p, Strip::All, &mut dst);
            assert_pending_eq(
                format!("intro={} form={} close", intro, form),
                p,
                Pending::None,
            );
            let want: &[u8] = if intro == b']' { b"afterZ" } else { b"Z" };
            assert_bytes_eq(format!("intro={} form={} out", intro, form), &dst, want);
        }
    }

    // Observed behavior for a split ST (outside the line-oriented contract in scan.blood:362-366):
    // trailing ESC clears Pending so the next call's `\` is kept, whereas trailing 0xC2 stays inside
    // the pending string until a complete terminator.
    dst.clear();
    p = Pending::None;
    strip_into(b"\x1b]0;t\x1b", &mut p, Strip::All, &mut dst);
    assert_pending_eq("split esc st part 1", p, Pending::None);
    strip_into(b"\\ok", &mut p, Strip::All, &mut dst);
    assert_pending_eq("split esc st part 2", p, Pending::None);
    assert_bytes_eq("split esc st out", &dst, b"\\ok");

    dst.clear();
    strip_into(b"\x1bPbody\xc2", &mut p, Strip::All, &mut dst);
    assert_pending_eq("split c1 st part 1", p, Pending::UntilSt);
    strip_into(b"\x9cstill\x1b\\ok", &mut p, Strip::All, &mut dst);
    assert_pending_eq("split c1 st part 2", p, Pending::None);
    assert_bytes_eq("split c1 st out", &dst, b"ok");

    // strip_into_pending remainder dispatch across 0, 1, tiny, line, and staged tail sizes.
    let tail_lens: [usize; 5] = [0, 1, 20, 100, 300];
    for tail_len in tail_lens {
        let mut chunk = Vec::<u8>::with_capacity(tail_len + 10);
        chunk.extend_from_slice(b"end\x1b\\");
        if tail_len >= 4 {
            chunk.extend_from_slice(b"\x1b[0m");
            push_distinct_plain(&mut chunk, tail_len - 4, 5)
        } else {
            push_distinct_plain(&mut chunk, tail_len, 5)
        }
        assert_strip_matches_oracle(
            format!("pending tail={}", tail_len),
            &chunk,
            Pending::UntilSt,
            Strip::All,
            b"",
        );
    }
}

#[test]
fn strip_into_keeppairs_preserves_incomplete_intermediate_link_closers_without_retaining_esc() {
    test_eq("incomplete esc paren end", sequence_end("[x](u\x1b)", 5), 7);

    let cases: [StripCase; 26] = [
        StripCase {
            label: "pair vs csi/inter",
            input: b"\x1b7\x1b[31m\x1b(Bhi\x1b[",
            mode: Strip::KeepPairs,
            want: b"\x1b7hi",
        },
        StripCase {
            label: "lone esc eof",
            input: b"ok\x1b",
            mode: Strip::KeepPairs,
            want: b"ok",
        },
        StripCase {
            label: "paren eof",
            input: b"[x](u\x1b)",
            mode: Strip::KeepPairs,
            want: b"[x](u)",
        },
        StripCase {
            label: "paren before csi",
            input: b"[x](u\x1b)\x1b[0mXYZ",
            mode: Strip::KeepPairs,
            want: b"[x](u)XYZ",
        },
        StripCase {
            label: "paren before utf8",
            input: b"[x](u\x1b)\xe2\x98\x83",
            mode: Strip::KeepPairs,
            want: b"[x](u)\xe2\x98\x83",
        },
        StripCase {
            label: "paren before nul",
            input: b"[x](u\x1b)\x00",
            mode: Strip::KeepPairs,
            want: b"[x](u)",
        },
        StripCase {
            label: "paren before del",
            input: b"[x](u\x1b)\x7f",
            mode: Strip::KeepPairs,
            want: b"[x](u)",
        },
        StripCase {
            label: "paren nul can",
            input: b"[x](u\x1b)\x00\x18",
            mode: Strip::KeepPairs,
            want: b"[x](u)",
        },
        StripCase {
            label: "paren del can",
            input: b"[x](u\x1b)\x7f\x18",
            mode: Strip::KeepPairs,
            want: b"[x](u)",
        },
        StripCase {
            label: "paren lf",
            input: b"[x](u\x1b)\n",
            mode: Strip::KeepPairs,
            want: b"[x](u)\n",
        },
        StripCase {
            label: "paren space",
            input: b"[x](u\x1b) ",
            mode: Strip::KeepPairs,
            want: b"[x](u) ",
        },
        StripCase {
            label: "double paren",
            input: b"[x](u\x1b))",
            mode: Strip::KeepPairs,
            want: b"[x](u))",
        },
        StripCase {
            label: "space paren",
            input: b"[x](u\x1b )",
            mode: Strip::KeepPairs,
            want: b"[x](u)",
        },
        StripCase {
            label: "open close paren",
            input: b"[x](u\x1b()",
            mode: Strip::KeepPairs,
            want: b"[x](u)",
        },
        StripCase {
            label: "dquote paren",
            input: b"[x](u \"t\x1b\")",
            mode: Strip::KeepPairs,
            want: b"[x](u \"t\")",
        },
        StripCase {
            label: "squote paren",
            input: b"[x](u 't\x1b')",
            mode: Strip::KeepPairs,
            want: b"[x](u 't')",
        },
        StripCase {
            label: "nested paren",
            input: b"[x](u (t\x1b))",
            mode: Strip::KeepPairs,
            want: b"[x](u (t))",
        },
        StripCase {
            label: "double esc paren",
            input: b"[x](u\x1b\x1b)",
            mode: Strip::KeepPairs,
            want: b"[x](u)",
        },
        StripCase {
            label: "paren then pair",
            input: b"a\x1b)\x1b7",
            mode: Strip::KeepPairs,
            want: b"a)\x1b7",
        },
        StripCase {
            label: "open paren before csi",
            input: b"b\x1b(\x1b[0mXYZ",
            mode: Strip::KeepPairs,
            want: b"bXYZ",
        },
        StripCase {
            label: "open paren eof",
            input: b"b\x1b(",
            mode: Strip::KeepPairs,
            want: b"b",
        },
        StripCase {
            label: "complete (B",
            input: b"a\x1b(Bb",
            mode: Strip::KeepPairs,
            want: b"ab",
        },
        StripCase {
            label: "complete )0",
            input: b"a\x1b)0b",
            mode: Strip::KeepPairs,
            want: b"ab",
        },
        StripCase {
            label: "complete )~",
            input: b"a\x1b)~b",
            mode: Strip::KeepPairs,
            want: b"ab",
        },
        StripCase {
            label: "complete dquote p",
            input: b"a\x1b\"pb",
            mode: Strip::KeepPairs,
            want: b"ab",
        },
        StripCase {
            label: "complete ) SP m",
            input: b"[x](u\x1b) more",
            mode: Strip::KeepPairs,
            want: b"[x](uore",
        },
    ];
    for case in cases {
        assert_strip_bytes(case.label, case.input, case.mode, case.want);
    }
    assert_strip_bytes(
        "angle pair",
        "[x](<\x07\x1b>)",
        Strip::KeepPairs,
        "[x](<\x07\x1b>)",
    );
    // Strip.All still drops incomplete intermediates completely.
    assert_strip_bytes("all drops paren", "[x](u\x1b)", Strip::All, "[x](u");
    assert_strip_bytes(
        "all drops dquote",
        "[x](u \"t\x1b\")",
        Strip::All,
        "[x](u \"t",
    );

    // Retaining ')' never lets a stray 0xC2 pair with a trailing 0x9B into a C1 control.
    assert_strip_bytes(
        "same-call c2 esc paren 9b",
        b"\xc2\x1b)\x9b",
        Strip::KeepPairs,
        b"\xef\xbf\xbd)\x9b",
    );
    let mut cross: Vec<u8> = vec![];
    let mut p: Pending = Pending::None;
    strip_into([0xC2], &mut p, Strip::KeepPairs, &mut cross);
    strip_into(b"\x1b)\x9b", &mut p, Strip::KeepPairs, &mut cross);
    assert_pending_eq("cross-call c2 esc paren 9b", p, Pending::None);
    assert_bytes_eq("cross-call c2 esc paren 9b", &cross, b"\xc2)\x9b");

    // Cross the 24-byte find_link_closer threshold (scalar vs std.bytes.find_byte3) for all three
    // closers (span is run_len + 6, so 17 and 18 give 23 and 24) and absent runs (span is run_len),
    // with embedded C0 before and NUL/DEL after the closer.
    let run_lens: [usize; 7] = [17, 18, 22, 23, 24, 25, 40];
    for run_len in run_lens {
        for closer in LINK_CLOSERS {
            let mut input = Vec::<u8>::with_capacity(run_len + 12);
            input.extend_from_slice(b"A\x1b\t");
            push_repeated(&mut input, b' ', run_len);
            input.push(closer);
            input.extend_from_slice(b"\x00!\x7f\n\x18Z");
            assert_strip_both_modes(
                format!("long inter len={} closer={}", run_len, closer),
                &input,
            );
        }
        let mut absent = Vec::<u8>::with_capacity(run_len + 4);
        absent.extend_from_slice(b"A\x1b");
        push_repeated(&mut absent, b' ', run_len);
        assert_strip_both_modes(format!("long inter absent len={}", run_len), &absent);
    }

    // Private helper clamps out-of-range upper bounds and reversed ranges.
    test_eq(
        "find_link_closer clamp",
        ansi::find_link_closer(b"a", 0, 99),
        1,
    );
    test_eq(
        "find_link_closer reversed",
        ansi::find_link_closer(b"a)b", 2, 1),
        1,
    )
}

#[test]
fn control_strings_abort_on_can_sub_stray_esc_and_non_st_c1_controls() {
    // OSC aborted by CSI keeps visible text after the CSI instead of swallowing it.
    test_eq(
        "osc aborted by csi",
        sequence_end("\x1b]0;t\x1b[1mVIS\x07", 0),
        5,
    );
    assert_strip_bytes(
        "osc abort vis",
        "\x1b]0;t\x1b[1mVIS\x07",
        Strip::All,
        "VIS\x07",
    );
    assert_strip_bytes(
        "osc abort red",
        "\x1b]0;t\x1b[31mred\x1b[0m",
        Strip::All,
        "red",
    );

    // Multi-line carried Pending.Osc aborts on the next line's CSI rather than hiding the file.
    let mut dst: Vec<u8> = vec![];
    let mut p: Pending = Pending::None;
    strip_into("\x1b]0;t", &mut p, Strip::All, &mut dst);
    assert_pending_eq("carried osc open", p, Pending::Osc);
    strip_into("\x1b[31mred\x1b[0m", &mut p, Strip::All, &mut dst);
    assert_pending_eq("carried osc aborted", p, Pending::None);
    assert_bytes_eq("carried osc text", &dst, b"red");

    // Trailing stray ESC at line end clears Pending and is stripped without swallowing next line.
    dst.clear();
    strip_into("\x1b]0;t\x1b", &mut p, Strip::All, &mut dst);
    assert_pending_eq("trailing esc clears", p, Pending::None);
    strip_into("ok", &mut p, Strip::All, &mut dst);
    assert_pending_eq("after trailing esc", p, Pending::None);
    assert_bytes_eq("after trailing esc text", &dst, b"ok");

    // CAN (0x18) and SUB (0x1A) abort both OSC and DCS/APC (UntilSt) strings; 0x19 (EM) does not.
    assert_strip_bytes("osc can", "a\x1b]0;t\x18b", Strip::All, "ab");
    assert_strip_bytes("dcs sub", "a\x1bPdcs\x1Ab", Strip::All, "ab");
    assert_strip_bytes("apc can", "a\x1b_apc\x18b", Strip::All, "ab");
    assert_strip_bytes(
        "osc em payload",
        "a\x1b]0;hi\x19there\x07b",
        Strip::All,
        "ab",
    );
    assert_strip_bytes(
        "dcs em payload",
        "a\x1bPdcs\x19payload\x1b\\b",
        Strip::All,
        "ab",
    );

    // Non-ST C1 (0xC2 0x9B = CSI) inside OSC aborts the OSC and is stripped as CSI.
    assert_strip_bytes(
        "osc aborted by c1 csi",
        b"a\x1b]0\xc2\x9b31mb",
        Strip::All,
        b"ab",
    );

    // Multiple false-positive candidates (0x19, C2 7F, C2 A0, C2 A9) in the same 16-byte and
    // 32-byte SIMD chunk must all be skipped before a real terminator in that same chunk.
    let pads: [usize; 3] = [0, 12, 28];
    for pad in pads {
        let mut s: Vec<u8> = vec![];
        s.extend_from_slice(b"\x1b]");
        s.extend_from_slice(b"\x19\xc2\x7f\x19\xc2\xa0\xc2\xa9\x19\x07END");
        push_repeated(&mut s, b'q', pad);
        assert_strip_both_modes(format!("multi fp osc pad={}", pad), &s);
        test_eq(
            format!("multi fp seq_end pad={}", pad),
            sequence_end(&s, 0),
            12,
        )
    }

    // Direct string_end check at EOF and on a C1 ST terminator.
    let mut sp: Pending = Pending::Osc;
    test_eq("string_end at eof", string_end(b"abc", 3, &mut sp), 3);
    assert_pending_eq("string_end stays osc", sp, Pending::Osc);
    test_eq(
        "string_end c1 st",
        string_end(b"x\x19\xc2\xa9\xc2\x9cY", 0, &mut sp),
        6,
    );
    assert_pending_eq("string_end cleared", sp, Pending::None);
}

#[test]
fn csi_and_esc_sequences_ignore_nul_and_del_keep_executed_c0_and_abort_on_can_or_sub() {
    let csi_nul: &[u8] = b"A\x1b[3\x001mB";
    assert_strip_bytes("csi nul all", csi_nul, Strip::All, "AB");
    assert_strip_bytes("csi nul keep", csi_nul, Strip::KeepPairs, "AB");

    let csi_del: &[u8] = b"A\x1b[3\x7f1mX";
    test_eq("csi del end", sequence_end(csi_del, 1), 7);
    assert_strip_bytes("csi del all", csi_del, Strip::All, "AX");
    assert_strip_bytes("csi del keep", csi_del, Strip::KeepPairs, "AX");

    let csi_bs: &[u8] = b"A\x1b[31\x08mB";
    test_eq("csi bs end", sequence_end(csi_bs, 1), 7);
    assert_strip_bytes("csi bs all", csi_bs, Strip::All, "A\x08B");

    let esc_cr: &[u8] = b"A\x1b(\rBX";
    test_eq("esc cr end", sequence_end(esc_cr, 1), 5);
    assert_strip_bytes("esc cr all", esc_cr, Strip::All, "A\rX");
    assert_strip_bytes("esc cr keep", esc_cr, Strip::KeepPairs, "A\rX");

    let cases: [StripCase; 24] = [
        StripCase {
            label: "csi tab",
            input: b"a\x1b[1\tmb",
            mode: Strip::All,
            want: b"a\tb",
        },
        StripCase {
            label: "csi lf",
            input: b"a\x1b[31\nmX",
            mode: Strip::All,
            want: b"a\nX",
        },
        StripCase {
            label: "csi can",
            input: b"a\x1b[31\x18mb",
            mode: Strip::All,
            want: b"amb",
        },
        StripCase {
            label: "csi sub",
            input: b"a\x1b[31\x1Amb",
            mode: Strip::All,
            want: b"amb",
        },
        StripCase {
            label: "inter can",
            input: b"a\x1b(\x18Bb",
            mode: Strip::All,
            want: b"aBb",
        },
        StripCase {
            label: "inter sub",
            input: b"a\x1b(\x1ABb",
            mode: Strip::All,
            want: b"aBb",
        },
        StripCase {
            label: "keep paren can",
            input: b"[x](u\x1b)\x18",
            mode: Strip::KeepPairs,
            want: b"[x](u)",
        },
        StripCase {
            label: "keep paren sub",
            input: b"[x](u\x1b)\x1a",
            mode: Strip::KeepPairs,
            want: b"[x](u)",
        },
        StripCase {
            label: "keep dquote can",
            input: b"[x](u\x1b\"\x18",
            mode: Strip::KeepPairs,
            want: b"[x](u\"",
        },
        StripCase {
            label: "keep squote sub",
            input: b"[x](u\x1b'\x1a",
            mode: Strip::KeepPairs,
            want: b"[x](u'",
        },
        StripCase {
            label: "all paren can",
            input: b"[x](u\x1b)\x18",
            mode: Strip::All,
            want: b"[x](u",
        },
        StripCase {
            label: "keep tab paren can",
            input: b"[x](u\x1b \t)\x18",
            mode: Strip::KeepPairs,
            want: b"[x](u\t)",
        },
        StripCase {
            label: "csi interrupted by esc",
            input: b"a\x1b[31\x1b[0mb",
            mode: Strip::All,
            want: b"ab",
        },
        StripCase {
            label: "esc lf csi all",
            input: b"a\x1b\n[31mX",
            mode: Strip::All,
            want: b"a\nX",
        },
        StripCase {
            label: "esc lf csi keep",
            input: b"a\x1b\n[31mX",
            mode: Strip::KeepPairs,
            want: b"a\nX",
        },
        StripCase {
            label: "esc del osc",
            input: b"a\x1b\x7f]0;t\x07X",
            mode: Strip::All,
            want: b"aX",
        },
        StripCase {
            label: "osc body cr",
            input: b"a\x1b]0;t\rb\x07X",
            mode: Strip::All,
            want: b"aX",
        },
        StripCase {
            label: "esc cr dcs",
            input: b"a\x1b\rPbody\x1b\\X",
            mode: Strip::All,
            want: b"a\rX",
        },
        StripCase {
            label: "esc lf 7 keep",
            input: b"a\x1b\n7X",
            mode: Strip::KeepPairs,
            want: b"a\nX",
        },
        StripCase {
            label: "esc nul 7 keep",
            input: b"a\x1b\x007X",
            mode: Strip::KeepPairs,
            want: b"aX",
        },
        StripCase {
            label: "esc del 7 keep",
            input: b"a\x1b\x7f7X",
            mode: Strip::KeepPairs,
            want: b"aX",
        },
        StripCase {
            label: "esc lf can",
            input: b"a\x1b\n\x18X",
            mode: Strip::All,
            want: b"a\nX",
        },
        StripCase {
            label: "esc lf eof",
            input: b"a\x1b\n",
            mode: Strip::All,
            want: b"a\n",
        },
        StripCase {
            label: "esc nul eof",
            input: b"a\x1b\x00",
            mode: Strip::All,
            want: b"a",
        },
    ];
    for case in cases {
        assert_strip_bytes(case.label, case.input, case.mode, case.want);
    }
}

#[test]
fn exhaustive_256_byte_sweeps_match_independent_oracle_across_esc_csi_intermediate_and_string_states()
 {
    let mut staged = Vec::<u8>::with_capacity(300);
    staged.extend_from_slice(b"\x1b[0m\x1bXmZ");
    push_distinct_plain(&mut staged, 280, 0);

    for raw in 0..256 {
        let byte = raw as u8;
        let esc_seq: [u8; 4] = [0x1B, byte, b'm', b'Z'];
        test_eq(
            format!("esc seq_end {}", raw),
            sequence_end(esc_seq, 0),
            oracle_sequence_end(esc_seq, 0),
        );
        assert_strip_both_modes(format!("esc {}", raw), esc_seq);

        let csi_seq: [u8; 6] = [0x1B, b'[', b'3', byte, b'm', b'Z'];
        test_eq(
            format!("csi seq_end {}", raw),
            sequence_end(csi_seq, 0),
            oracle_sequence_end(csi_seq, 0),
        );
        assert_strip_both_modes(format!("csi {}", raw), csi_seq);

        let inter_open: [u8; 5] = [0x1B, b'(', byte, b'B', b'Z'];
        test_eq(
            format!("inter( seq_end {}", raw),
            sequence_end(inter_open, 0),
            oracle_sequence_end(inter_open, 0),
        );
        assert_strip_both_modes(format!("inter( {}", raw), inter_open);

        let inter_close: [u8; 5] = [0x1B, b')', byte, b'B', b'Z'];
        test_eq(
            format!("inter) seq_end {}", raw),
            sequence_end(inter_close, 0),
            oracle_sequence_end(inter_close, 0),
        );
        assert_strip_both_modes(format!("inter) {}", raw), inter_close);

        let osc_seq: [u8; 7] = [0x1B, b']', b'a', byte, b'b', 0x07, b'Z'];
        test_eq(
            format!("osc seq_end {}", raw),
            sequence_end(osc_seq, 0),
            oracle_sequence_end(osc_seq, 0),
        );
        assert_strip_both_modes(format!("osc {}", raw), osc_seq);

        let dcs_seq: [u8; 8] = [0x1B, b'P', b'a', byte, b'b', 0x1B, b'\\', b'Z'];
        test_eq(
            format!("dcs seq_end {}", raw),
            sequence_end(dcs_seq, 0),
            oracle_sequence_end(dcs_seq, 0),
        );
        assert_strip_both_modes(format!("dcs {}", raw), dcs_seq);

        // Same ESC + byte inside strip_into_staged's inline ESC loop (index 5 is right after ESC).
        staged[5] = byte;
        assert_strip_both_modes(format!("staged esc {}", raw), &staged);
    }

    // Staged inline ESC + intermediate (0x20..=0x2F) + representative third byte.
    let thirds: [u8; 16] = [
        0x00, 0x08, 0x18, 0x19, 0x1A, 0x1B, 0x1F, 0x20, b')', b'"', b'\'', 0x2F, 0x30, 0x7E, 0x7F,
        0x80,
    ];
    for inter in 0x20..=0x2F {
        staged[5] = inter as u8;
        for third in thirds {
            staged[6] = third;
            assert_strip_both_modes(format!("staged inter={} third={}", inter, third), &staged);
        }
    }
}

#[test]
fn sequence_end_matches_independent_oracle_and_sequence_end_slow_across_simd_control_string_lanes()
{
    // Long OSC and DCS/SOS/PM/APC bodies with 0x19, 0xC2 0xA9, BEL, SUB, ESC \, and C1 ST placed
    // across every offset 0..=80 (covering 16- and 32-byte SIMD boundaries).
    for intro in STRING_INTRODUCERS {
        for length in 0..=80 {
            let mut s = Vec::<u8>::with_capacity(length + 10);
            s.push(0x1B);
            s.push(intro);
            let body_n = if length >= 2 { length - 2 } else { length };
            for j in 0..body_n {
                s.push(if j % 17 == 0 { 0x19 } else { b'z' });
            }
            if length >= 2 {
                s.extend_from_slice(b"\xc2\xa9")
            }
            s.extend_from_slice(b"\x1b\\END");
            let sv = &s;
            let e_st = sequence_end(sv, 0);
            test_eq(
                format!("st end intro={} len={}", intro, length),
                e_st,
                length + 4,
            );
            test_eq(
                format!("st slow intro={} len={}", intro, length),
                sequence_end_slow(sv, 0),
                length + 4,
            );
            assert_bytes_eq(
                format!("st tail intro={} len={}", intro, length),
                &sv[e_st..sv.len()],
                b"END",
            );
            assert_strip_both_modes(format!("st strip intro={} len={}", intro, length), sv);

            let mut c1 = Vec::<u8>::with_capacity(length + 10);
            c1.extend_from_slice(&sv[0..length + 2]);
            c1.extend_from_slice(b"\xc2\x9cEND");
            let c1v = &c1;
            let e_c1 = sequence_end(c1v, 0);
            test_eq(
                format!("c1 end intro={} len={}", intro, length),
                e_c1,
                length + 4,
            );
            test_eq(
                format!("c1 slow intro={} len={}", intro, length),
                sequence_end_slow(c1v, 0),
                length + 4,
            );
            assert_bytes_eq(
                format!("c1 tail intro={} len={}", intro, length),
                &c1v[e_c1..c1v.len()],
                b"END",
            );
            assert_strip_both_modes(format!("c1 strip intro={} len={}", intro, length), c1v);

            // BEL terminates only OSC (']'), not DCS/SOS/PM/APC.
            let mut bel = Vec::<u8>::with_capacity(length + 12);
            bel.extend_from_slice(&sv[0..length + 2]);
            bel.extend_from_slice(b"\x07MID\x1aEND");
            let bv = &bel;
            let want_bel = if intro == b']' {
                length + 3
            } else {
                length + 7
            };
            let e_bel = sequence_end(bv, 0);
            test_eq(
                format!("bel end intro={} len={}", intro, length),
                e_bel,
                want_bel,
            );
            test_eq(
                format!("bel slow intro={} len={}", intro, length),
                sequence_end_slow(bv, 0),
                want_bel,
            );
            let want_tail: &[u8] = if intro == b']' { b"MID\x1aEND" } else { b"END" };
            assert_bytes_eq(
                format!("bel tail intro={} len={}", intro, length),
                &bv[e_bel..bv.len()],
                want_tail,
            );
            assert_strip_both_modes(format!("bel strip intro={} len={}", intro, length), bv);
        }
    }

    let samples: [SequenceCase; 8] = [
        SequenceCase {
            label: "csi sgr",
            input: b"\x1b[31;1mhi",
            want: 7,
        },
        SequenceCase {
            label: "csi bs",
            input: b"\x1b[31\x08mhi",
            want: 6,
        },
        SequenceCase {
            label: "csi can",
            input: b"\x1b[31\x18hi",
            want: 5,
        },
        SequenceCase {
            label: "csi trunc",
            input: b"\x1b[31",
            want: 4,
        },
        SequenceCase {
            label: "esc pair",
            input: b"\x1b7x",
            want: 2,
        },
        SequenceCase {
            label: "esc inter",
            input: b"\x1b)0x",
            want: 3,
        },
        SequenceCase {
            label: "lone esc",
            input: b"\x1b",
            want: 1,
        },
        SequenceCase {
            label: "plain",
            input: b"plain",
            want: 0,
        },
    ];
    for sample in samples {
        let bv: &[u8] = sample.input;
        test_eq(
            format!("sample {}", sample.label),
            sequence_end(bv, 0),
            sample.want,
        );
        test_eq(
            format!("sample oracle {}", sample.label),
            oracle_sequence_end(bv, 0),
            sample.want,
        );
        if is_control(bv, 0) {
            test_eq(
                format!("sample slow {}", sample.label),
                sequence_end_slow(bv, 0),
                sample.want,
            )
        }
    }
    let c1_csi: &[u8] = b"\xc2\x9b31mx";
    assert!(is_control(c1_csi, 0));
    test_eq("c1 csi fast", sequence_end(c1_csi, 0), 5);
    test_eq("c1 csi slow", sequence_end_slow(c1_csi, 0), 5);
    let c1_plain: &[u8] = b"\xc2\xa9x";
    assert!(!is_control(c1_plain, 0));
    test_eq("c1 plain", sequence_end(c1_plain, 0), 0)
}

#[test]
fn strip_into_matches_independent_oracle_across_distinct_byte_tiny_line_and_staged_lengths() {
    // Distinct bytes across 0..=33 exercise every branch of push_tiny (16+16, 16, 8, 4, 2, 1) both
    // for plain inputs and for strip_into_tiny's committed scratch tail.
    for length in 0..=33 {
        let plain = build_distinct_plain(length);
        assert_strip_bytes(
            format!("plain tiny len={}", length),
            &plain,
            Strip::All,
            &plain,
        );
        let mut with_ctrl = Vec::<u8>::with_capacity(length + 4);
        with_ctrl.extend_from_slice(b"\x1b[0m");
        with_ctrl.extend_from_slice(&plain);
        assert_strip_bytes(
            format!("ctrl tiny len={}", length),
            &with_ctrl,
            Strip::All,
            &plain,
        );
    }

    // Length sweep 0..=300 placing controls, stray 0xC2, C1 CSI, and non-C1 0xC2 0xA9 across
    // tiny (<= 64), line (65..=256), and staged (> 256) cuts with distinct background bytes.
    let mut raw = build_distinct_plain(304);
    for n in 0..=300 {
        assert_strip_both_modes(format!("plain n={}", n), &raw[0..n]);
        let step: usize = if n <= 72 || (248..=264).contains(&n) {
            1
        } else {
            7
        };
        let mut at: usize = 0;
        while at < n {
            raw[at] = 0x1B;
            if at + 3 < n {
                raw[at + 1] = b'[';
                raw[at + 2] = b'3';
                raw[at + 3] = b'm';
            }
            if at > 0 && (at & 1) == 1 {
                raw[at - 1] = 0xC2;
            }
            assert_strip_both_modes(format!("esc n={} at={}", n, at), &raw[0..n]);
            raw[at] = 0xC2;
            if at + 1 < n {
                raw[at + 1] = if (at & 2) == 0 { 0x9B } else { 0xA9 };
            }
            assert_strip_both_modes(format!("c2 n={} at={}", n, at), &raw[0..n]);
            if at > 0 {
                raw[at - 1] = distinct_plain_byte(at - 1)
            }
            raw[at] = distinct_plain_byte(at);
            if at + 1 < n {
                raw[at + 1] = distinct_plain_byte(at + 1)
            }
            if at + 2 < n {
                raw[at + 2] = distinct_plain_byte(at + 2)
            }
            if at + 3 < n {
                raw[at + 3] = distinct_plain_byte(at + 3)
            }
            at += step;
        }
    }
}

#[test]
fn staged_path_handles_csi_simd_peel_long_csi_inline_strings_lane_31_c2_and_flush_boundaries() {
    // 0xC2 0xC2 0x9B and 0xC2 0xC2 0x1B straddling a 32-byte boundary in line and staged buffers.
    let mut s32: Vec<u8> = vec![];
    s32.resize(30, b'x');
    s32.extend_from_slice(b"\xc2\xc2\x9b31mZ");
    s32.resize(120, b'y');
    assert_strip_both_modes("line c2 c2 9b", &s32);
    s32.resize(320, b'z');
    assert_strip_both_modes("staged c2 c2 9b", &s32);
    let mut s32_esc: Vec<u8> = vec![];
    s32_esc.resize(30, b'x');
    s32_esc.extend_from_slice(b"\xc2\xc2\x1b[31mZ");
    s32_esc.resize(320, b'z');
    assert_strip_both_modes("staged c2 c2 esc", &s32_esc);

    // Expanding stray-0xC2 runs (300 bytes in -> 500 bytes out in KeepPairs).
    let mut expanding = Vec::<u8>::with_capacity(300);
    for _ in 0..100 {
        expanding.extend_from_slice(b"\xc2\x1b7")
    }
    let mut exp_out: Vec<u8> = vec![];
    let mut p: Pending = Pending::None;
    strip_into(&expanding, &mut p, Strip::KeepPairs, &mut exp_out);
    assert_pending_eq("expanding", p, Pending::None);
    test_eq("expanding len", exp_out.len(), 500);
    assert_strip_both_modes("expanding oracle", &expanding);

    // ctrl == 0 lane-31 stray 0xC2 followed by ESC CSI, C1 CSI, and ESC 7 (slow path in KeepPairs).
    let mut c2_edge: Vec<u8> = vec![];
    c2_edge.extend_from_slice(b"\x1b[m\xc2\xa9");
    push_distinct_plain(&mut c2_edge, 29, 0);
    c2_edge.extend_from_slice(b"\xc2\x1b[0m\xc2\xa9");
    push_distinct_plain(&mut c2_edge, 29, 30);
    c2_edge.extend_from_slice(b"\xc2\xc2\x9b31m\xc2\xa9");
    push_distinct_plain(&mut c2_edge, 29, 60);
    c2_edge.extend_from_slice(b"\xc2\x1b7Z");
    push_distinct_plain(&mut c2_edge, 260, 90);
    assert_strip_both_modes("lane-31 c2 edge", &c2_edge);

    // Lane-0 C1 control (tz == 0) in strip_into_staged's 0xC2-resolved branch, with both non-empty
    // (lead == 32) and empty (lead == 0) staging buffers and both plain and 0xC2 at lane 31.
    // Guards against wrapping `tz - 1` into bit 31 of the 0xC2 mask and emitting a spurious U+FFFD.
    let tz0_leads: [usize; 2] = [32, 0];
    let tz0_lane31: [u8; 2] = [b'K', 0xC2];
    for lead in tz0_leads {
        for lane31 in tz0_lane31 {
            let mut tz0 = Vec::<u8>::with_capacity(lead + 310);
            tz0.extend_from_slice(b"\x1b[0m");
            push_distinct_plain(&mut tz0, lead, 0);
            tz0.extend_from_slice(b"\xc2\x9b31m");
            push_distinct_plain(&mut tz0, 26, 40);
            tz0.push(lane31);
            tz0.push(if lane31 == 0xC2 { 0xA9 } else { b'L' });
            push_distinct_plain(&mut tz0, 260, 80);
            let view = &tz0;
            assert_strip_both_modes(
                format!("staged tz0 c1 lead={} lane31={}", lead, lane31),
                view,
            );
            for mode in ALL_MODES {
                let mut got: Vec<u8> = vec![];
                let mut general: Vec<u8> = vec![];
                let mut gp: Pending = Pending::None;
                let mut sp: Pending = Pending::None;
                strip_into(view, &mut gp, mode, &mut got);
                strip_into(view, &mut sp, mode, &mut general);
                let tag = format!(
                    "staged tz0 c1 vs general lead={} lane31={} mode={}",
                    lead,
                    lane31,
                    mode_name(mode)
                );
                assert_pending_eq(&tag, gp, sp);
                assert_bytes_eq(tag, &got, &general);
            }
        }
    }

    // Dense SGR inner loop breaking at a non-ESC 0xC2 candidate (both 0xC2 0xA9 and 0xC2 0x9B).
    let mut dense: Vec<u8> = vec![];
    dense.extend_from_slice(b"\x1b[1m");
    for _ in 0..30 {
        dense.extend_from_slice(b"\x1b[31mA\xc2\xa9B\x1b[0mC\xc2\x9b32mD\xc2\x1b)x\x1b7E")
    }
    assert!(dense.len() > 256);
    assert_strip_both_modes("dense sgr", &dense);

    // CSI SIMD peel (0..=4 scalar, 5..=36 u8x32) and try_csi_end_long (>= 37, multi-chunk + tail).
    let param_lens: [usize; 29] = [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 16, 17, 25, 33, 34, 35, 36, 37, 38, 39, 40, 41, 49, 57, 68,
        69, 70, 100, 105,
    ];
    let ends: [u8; 10] = [b'@', b'm', b'~', 0x00, 0x08, 0x1F, 0x7F, 0x18, 0x1A, 0x80];
    for plen in param_lens {
        for term in ends {
            let mut b = Vec::<u8>::with_capacity(plen + 300);
            b.extend_from_slice(b"head\x1b[0m\x1b[");
            for k in 0..plen {
                b.push(if k % 2 == 0 { 0x20 } else { 0x3F });
            }
            b.push(term);
            b.push(b'm');
            push_distinct_plain(&mut b, 280, plen);
            assert_strip_both_modes(format!("csi peel plen={} term={}", plen, term), &b);
        }
        // Also via the C2-resolved branch in strip_into_staged with a preceding stray 0xC2.
        let mut b2 = Vec::<u8>::with_capacity(plen + 300);
        b2.extend_from_slice(b"\x1b[0m\xc2\xa9\xc2\x1b[");
        push_repeated(&mut b2, b'2', plen);
        b2.push(if (plen & 1) == 0 { b'm' } else { 0x18 });
        b2.push(0x9B);
        push_distinct_plain(&mut b2, 280, 3);
        assert_strip_both_modes(format!("csi c2-branch plen={}", plen), &b2);
    }
    // Truncated long CSI reaching EOF inside try_csi_end_long.
    let mut trunc_csi = Vec::<u8>::with_capacity(320);
    push_distinct_plain(&mut trunc_csi, 200, 0);
    trunc_csi.extend_from_slice(b"\x1b[0m\x1b[");
    push_repeated(&mut trunc_csi, b'1', 100);
    assert_strip_both_modes("staged trunc long csi", &trunc_csi);

    // scan_str_inline for all 5 introducers across 32-byte SIMD boundaries and terminators.
    let str_lens: [usize; 8] = [0, 1, 30, 31, 32, 33, 64, 70];
    for intro in STRING_INTRODUCERS {
        for slen in str_lens {
            for kind in 0..5 {
                let mut b = Vec::<u8>::with_capacity(slen + 320);
                b.extend_from_slice(b"\x1b[0m\x1b");
                b.push(intro);
                push_repeated(&mut b, b's', slen);
                match kind {
                    0 => b.extend_from_slice(b"\x07MID\x1b\\"),
                    1 => b.extend_from_slice(b"\x1b\\"),
                    2 => b.extend_from_slice(b"\xc2\x9c"),
                    3 => b.extend_from_slice(b"\x19\xc2\xa9\x18"),
                    _ => {}
                }
                push_distinct_plain(&mut b, 280, slen);
                assert_strip_both_modes(
                    format!("inline str intro={} len={} kind={}", intro, slen, kind),
                    &b,
                );
            }
        }
    }

    // 128-byte plain copy loop with distinct bytes and ESC/C1 hits in each of the 4 32-byte lanes.
    for lane in 0..4 {
        let mut b = Vec::<u8>::with_capacity(500);
        b.extend_from_slice(b"\x1b[0m");
        push_distinct_plain(&mut b, 420, 0);
        let pos = 4 + 32 + lane * 32 + 11;
        b[pos] = 0x1B;
        b[pos + 1] = b'7';
        assert_strip_both_modes(format!("staged 128b esc lane={}", lane), &b);
        b[pos] = 0xC2;
        b[pos + 1] = 0x9B;
        b[pos + 2] = b'm';
        assert_strip_both_modes(format!("staged 128b c1 lane={}", lane), &b);
    }

    // STAGE_PLAIN_LIMIT and STAGE_FLUSH boundary leads followed by ESC 7 pairs exercising the
    // 64-byte wild-store slack in KeepPairs.
    for lead in [
        STAGE_PLAIN_LIMIT,
        STAGE_FLUSH - 1,
        STAGE_FLUSH,
        STAGE_FLUSH + 1,
    ] {
        let mut fb = Vec::<u8>::with_capacity(lead + 300);
        fb.extend_from_slice(b"\x1b[0m");
        push_distinct_plain(&mut fb, lead, 0);
        for _ in 0..16 {
            fb.extend_from_slice(b"\x1b7")
        }
        fb.extend_from_slice(b"\xc2\x1b[33m");
        push_distinct_plain(&mut fb, 220, lead);
        assert_strip_both_modes(format!("flush lead={}", lead), &fb);
    }

    // Align wpos to 96 via three 32-byte plain chunks and a full 32-byte chunk of empty-output
    // CSI sequences so the next 32-byte copy plus 128-byte loop hits wpos == STAGE_PLAIN_LIMIT
    // with 128 clean bytes ahead and fills the staging buffer to STAGE_CAPACITY before flushing.
    let mut full_stage = Vec::<u8>::with_capacity(STAGE_CAPACITY + 256);
    full_stage.extend_from_slice(b"\x1b[0m");
    push_distinct_plain(&mut full_stage, 96, 0);
    for _ in 0..8 {
        full_stage.extend_from_slice(b"\x1b[0m")
    }
    push_distinct_plain(&mut full_stage, STAGE_PLAIN_LIMIT + 160, 96);
    assert_strip_both_modes("stage plain limit full 128b copy", &full_stage);

    // Multi-flush buffer and mixed inline ESC/intermediate/OSC/DCS/APC near STAGE_FLUSH.
    let mut flush_b: Vec<u8> = vec![];
    flush_b.extend_from_slice(b"\x1b[0m");
    push_distinct_plain(&mut flush_b, STAGE_FLUSH - 2, 0);
    flush_b.extend_from_slice(b"\xc2\x1b[33m");
    push_distinct_plain(&mut flush_b, 2210, 100);
    assert_strip_both_modes("multi flush", &flush_b);

    let near_flush = STAGE_FLUSH - 6;
    let mut mixed = Vec::<u8>::with_capacity(2300);
    mixed.extend_from_slice(b"\x1b[0m");
    push_distinct_plain(&mut mixed, near_flush, 0);
    mixed.extend_from_slice(
        b"\x1b7\x1b8\x1b(B\x1b)\x1b[0m\x1b)\x18\x1b\x22\x1a\x1b'\x80\x1b(\x1b\x1b",
    );
    mixed.extend_from_slice(b"\x1b]8;;https://ex.io/abc\x07L\x1b]8;;\x1b\\\x1bP\x19\xc2\xa9\x07dcs\x1b\\\x1b_apc\xc2\x9c");
    push_distinct_plain(&mut mixed, 96, near_flush);
    assert_strip_both_modes("mixed near flush", &mixed);

    // Unterminated OSC carried out of the staged path.
    let mut stg_osc: Vec<u8> = vec![];
    stg_osc.extend_from_slice(b"\x1b[0mhello\x1b)keep)z\x1b]0;unterminated");
    stg_osc.resize(400, b'o');
    assert_strip_both_modes("staged open osc", &stg_osc);
    let mut p_check: Pending = Pending::None;
    let mut tmp_out: Vec<u8> = vec![];
    strip_into(&stg_osc, &mut p_check, Strip::KeepPairs, &mut tmp_out);
    assert_pending_eq("staged open osc state", p_check, Pending::Osc);
}

#[test]
fn strip_into_large_path_handles_16_kib_plain_tile_boundaries_and_all_c2_tiles() {
    // Exact LARGE_THRESHOLD vs LARGE_THRESHOLD + 1 with distinct plain bytes.
    for length in [LARGE_THRESHOLD, LARGE_THRESHOLD + 1, LARGE_SAMPLE_LEN] {
        let plain = build_distinct_plain(length);
        assert_strip_bytes(
            format!("large plain len={}", length),
            &plain,
            Strip::All,
            &plain,
        );
    }

    // 0xC2 0xC2 0x9B straddling PLAIN_TILE inside a buffer above LARGE_THRESHOLD.
    let tile_buf_len = if PLAIN_TILE + 64 > LARGE_SAMPLE_LEN {
        PLAIN_TILE + 64
    } else {
        LARGE_SAMPLE_LEN
    };
    let mut big = Vec::<u8>::with_capacity(tile_buf_len);
    push_distinct_plain(&mut big, PLAIN_TILE - 2, 0);
    big.extend_from_slice(b"\xc2\xc2\x9b0m!");
    let count = tile_buf_len - big.len();
    push_distinct_plain(&mut big, count, PLAIN_TILE);
    assert_strip_both_modes("tile straddle c2 c2 9b", &big);

    // Valid 0xC2 0xA9 and stray 0xC2 + ESC straddling PLAIN_TILE.
    let mut utf8_tile = Vec::<u8>::with_capacity(tile_buf_len);
    push_distinct_plain(&mut utf8_tile, PLAIN_TILE - 1, 0);
    utf8_tile.extend_from_slice(b"\xc2\xa9");
    let count = tile_buf_len - utf8_tile.len();
    push_distinct_plain(&mut utf8_tile, count, PLAIN_TILE);
    assert_strip_bytes("tile straddle c2 a9", &utf8_tile, Strip::All, &utf8_tile);

    let mut esc_tile = Vec::<u8>::with_capacity(tile_buf_len);
    push_distinct_plain(&mut esc_tile, PLAIN_TILE - 1, 0);
    esc_tile.extend_from_slice(b"\xc2\x1b[0m!");
    let count = tile_buf_len - esc_tile.len();
    push_distinct_plain(&mut esc_tile, count, PLAIN_TILE);
    assert_strip_both_modes("tile straddle c2 esc", &esc_tile);

    // Entire first tile is 0xC2 bytes (triggers the hold-back-2 branch in strip_into_large).
    for kind in 0..3 {
        let mut tile_c2 = Vec::<u8>::with_capacity(tile_buf_len);
        push_repeated(&mut tile_c2, 0xC2, PLAIN_TILE);
        match kind {
            0 => tile_c2.extend_from_slice(b"\x9bm!"),
            1 => tile_c2.extend_from_slice(b"\x1b[m!"),
            _ => tile_c2.extend_from_slice(b"\xa9!"),
        }
        let count = tile_buf_len - tile_c2.len();
        push_distinct_plain(&mut tile_c2, count, 0);
        assert_strip_both_modes(format!("all-c2 first tile kind={}", kind), &tile_c2);
    }

    // All-0xC2 >32 KiB buffer ending with 0x9B m: last 0xC2 before C1 becomes U+FFFD.
    let mut all_c2 = Vec::<u8>::with_capacity(LARGE_THRESHOLD + 2);
    all_c2.resize(LARGE_THRESHOLD, 0xC2);
    all_c2.extend_from_slice(b"\x9bm");
    let mut c2_out: Vec<u8> = vec![];
    let mut p: Pending = Pending::None;
    strip_into(&all_c2, &mut p, Strip::All, &mut c2_out);
    let cv = &c2_out;
    assert_pending_eq("all-c2 32k", p, Pending::None);
    test_eq("all-c2 32k len", cv.len(), LARGE_THRESHOLD + 1);
    assert_bytes_eq(
        "all-c2 32k tail",
        &cv[LARGE_THRESHOLD - 3..cv.len()],
        b"\xc2\xef\xbf\xbd",
    );

    // Unterminated DCS at the tail of a >32 KiB buffer, resumed by a continuation chunk.
    let mut lrg_dcs = Vec::<u8>::with_capacity(LARGE_SAMPLE_LEN + 40);
    lrg_dcs.extend_from_slice(b"\x1b[0m");
    lrg_dcs.resize(LARGE_SAMPLE_LEN, b'p');
    lrg_dcs.extend_from_slice(b"\x1bPunterminated_dcs_tail");
    assert_strip_both_modes("large open dcs", &lrg_dcs);

    let mut cont: Vec<u8> = vec![];
    cont.resize(40, b'd');
    cont.extend_from_slice(b"\x19\xc2\xa9\x07still_in_dcs\x1b\\AFTER");
    assert_strip_matches_oracle("cont dcs", &cont, Pending::UntilSt, Strip::All, b"");
    assert_strip_matches_oracle("cont osc", &cont, Pending::Osc, Strip::All, b"");
}

#[test]
fn zero_allocation_budget_holds_for_scanning_and_pre_sized_strip_into_paths() {
    assert!(budget_is_control(b"\x1b[0m", 0));
    assert!(budget_is_control(b"a\xc2\x9b", 1));
    assert!(!budget_is_control(b"a\xc2\xa9", 1));
    assert!(!budget_is_control(b"", 0));

    // find_control across scalar, SWAR, u8x16, u8x32, 256-byte far, and find_control_c2 paths.
    test_eq(
        "budget find scalar",
        budget_find_control(b"ab\x1bc", 0, 4),
        2,
    );
    test_eq(
        "budget find swar",
        budget_find_control(b"0123456789\x1b", 0, 11),
        10,
    );
    test_eq(
        "budget find u8x16",
        budget_find_control(b"0123456789abcdef\xc2\x9b", 0, 18),
        16,
    );
    let mut far = build_distinct_plain(400);
    test_eq("budget find u8x32", budget_find_control(&far, 0, 32), 32);
    far[350] = 0x1B;
    test_eq("budget find far", budget_find_control(&far, 0, 400), 350);
    let mut latin = build_latin1_pairs(200);
    latin[191] = 0x9B;
    test_eq("budget find c2", budget_find_control(&latin, 0, 200), 190);

    // sequence_end across plain, CSI, OSC, C1 DCS, and ESC-with-embedded-C0 slow path.
    test_eq("budget seq plain", budget_sequence_end(b"hello", 0), 0);
    test_eq(
        "budget seq csi",
        budget_sequence_end(b"\x1b[38;5;196mX", 0),
        11,
    );
    test_eq(
        "budget seq osc",
        budget_sequence_end(b"\x1b]0;title\x07X", 0),
        10,
    );
    test_eq(
        "budget seq c1 dcs",
        budget_sequence_end(b"\xc2\x90abc\xc2\x9cX", 0),
        7,
    );
    test_eq("budget seq slow", budget_sequence_end(b"\x1b\n[31mX", 0), 6);

    // strip_into with pre-sized dst across empty, 1-byte, tiny, line, staged, large, pending,
    // trailing-0xC2 general, and expanding KeepPairs paths.
    let mut dst = Vec::<u8>::with_capacity(LARGE_THRESHOLD + 64);
    let mut p: Pending = Pending::None;
    budget_strip_into(b"", &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget empty p", p, Pending::None);
    assert_bytes_eq("budget empty", &dst, b"");

    budget_strip_into(b"Q", &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget one p", p, Pending::None);
    assert_bytes_eq("budget one", &dst, b"Q");

    dst.clear();
    budget_strip_into(b"hi\x1b[31m!\x1b[0m", &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget tiny p", p, Pending::None);
    assert_bytes_eq("budget tiny", &dst, b"hi!");

    dst.clear();
    budget_strip_into(b"\xc2\x1b7", &mut p, Strip::KeepPairs, &mut dst);
    assert_pending_eq("budget expand p", p, Pending::None);
    assert_bytes_eq("budget expand", &dst, b"\xef\xbf\xbd\x1b7");

    dst.clear();
    dst.push(0xC2);
    budget_strip_into(b"\x1b[0m\x9bZ", &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget general p", p, Pending::None);
    assert_bytes_eq("budget general", &dst, b"\xef\xbf\xbd\x9bZ");

    let mut line = Vec::<u8>::with_capacity(120);
    line.extend_from_slice(b"\x1b[1m");
    push_repeated(&mut line, b'L', 100);
    line.extend_from_slice(b"\x1b[0m");
    dst.clear();
    budget_strip_into(&line, &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget line p", p, Pending::None);
    assert_bytes_eq("budget line", &dst, &line[4..104]);

    let mut staged = Vec::<u8>::with_capacity(320);
    staged.extend_from_slice(b"\x1b[1m");
    push_repeated(&mut staged, b'S', 300);
    staged.extend_from_slice(b"\x1b]0;open");
    dst.clear();
    budget_strip_into(&staged, &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget staged p", p, Pending::Osc);
    assert_bytes_eq("budget staged", &dst, &staged[4..304]);

    budget_strip_into(b"done\x07!", &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget pending p", p, Pending::None);
    test_eq("budget pending len", dst.len(), 301);
    assert_bytes_eq("budget pending prefix", &dst[0..300], &staged[4..304]);
    test_eq("budget pending tail", dst[300], b'!');

    let mut large = Vec::<u8>::with_capacity(LARGE_THRESHOLD + 16);
    push_repeated(&mut large, b'G', LARGE_THRESHOLD);
    large.extend_from_slice(b"\x1b[0m!");
    dst.clear();
    budget_strip_into(&large, &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget large p", p, Pending::None);
    test_eq("budget large len", dst.len(), LARGE_THRESHOLD + 1);
    assert_bytes_eq(
        "budget large body",
        &dst[0..LARGE_THRESHOLD],
        &large[0..LARGE_THRESHOLD],
    );
    test_eq("budget large tail", dst[LARGE_THRESHOLD], b'!')
}

#[test]
fn seeded_biased_alphabet_streams_match_independent_oracle_across_all_size_tiers() {
    for seed in SEEDS {
        let mut t = Tape(seed);
        for size in SIZE_TIERS {
            let input = draw_biased_bytes(&mut t, size);
            for mode in ALL_MODES {
                let mut out = Vec::new();
                strip_into(&input, &mut { Pending::None }, mode, &mut out);
                assert_strip_matches_oracle(
                    format!("tier={size}"),
                    &input,
                    Pending::None,
                    mode,
                    b"",
                );
                assert_output_sanitized(&format!("tier={size} mode={mode:?}"), &out, mode);
            }
            if size <= 257 {
                let (initial, prefix) = (t.of(&ALL_PENDING), t.of(&ALL_PREFIXES));
                let mode = t.of(&ALL_MODES);
                let label = format!("tier-state={size}");
                assert_strip_matches_oracle(label, &input, initial, mode, prefix);
            }
        }
        // One buffer per seed crossing PLAIN_TILE and LARGE_THRESHOLD.
        let pattern = draw_biased_bytes(&mut t, 512);
        let mut large = pattern.repeat(LARGE_SAMPLE_LEN / 512);
        let rest = LARGE_SAMPLE_LEN - large.len();
        large.extend(draw_biased_bytes(&mut t, rest));
        assert_strip_both_modes("large", &large);
    }
}

#[test]
fn seeded_structured_sequences_match_oracle_for_scanning_partition_and_every_truncation_cut() {
    for seed in SEEDS {
        let mut t = Tape(seed);
        for trial in 0..SEEDED_STRUCTURED_TRIALS {
            let b = draw_structured_stream(&mut t, 1, 14);
            let n = b.len();
            for at in 0..=n {
                let tag = format!("trial={trial} at={at}");
                let control = oracle_is_control_in(&b, at, n);
                let end = sequence_end(&b, at);
                assert_eq!(is_control(&b, at), control, "{tag}");
                assert_eq!(end, oracle_sequence_end(&b, at), "{tag}");
                assert!(
                    if control {
                        at < end && end <= n
                    } else {
                        end == at
                    },
                    "{tag}"
                );
            }
            // Walking from control to control matches the oracle and always advances.
            let mut cursor = 0;
            while cursor < n {
                let hit = find_control(&b, cursor, n);
                assert_eq!(
                    hit,
                    ref_find_control(&b, cursor, n),
                    "trial={trial} at={cursor}"
                );
                if hit == n {
                    break;
                }
                cursor = sequence_end(&b, hit);
                assert!(cursor > hit, "trial={trial} hit={hit}");
            }
            // Every cut matches the oracle, and stripping again changes nothing.
            for cut in 0..=n {
                assert_eq!(find_control(&b, 0, cut), ref_find_control(&b, 0, cut));
                for mode in ALL_MODES {
                    let tag = format!("trial={trial} cut={cut} mode={mode:?}");
                    assert_strip_matches_oracle(&tag, &b[..cut], Pending::None, mode, b"");
                    let (mut out, mut again) = (Vec::new(), Vec::new());
                    strip_into(&b[..cut], &mut { Pending::None }, mode, &mut out);
                    assert_output_sanitized(&tag, &out, mode);
                    let mut pending = Pending::None;
                    strip_into(&out, &mut pending, mode, &mut again);
                    assert_pending_eq(&tag, pending, Pending::None);
                    assert_bytes_eq(&tag, &again, &out);
                }
            }
        }
    }
}

#[test]
fn seeded_arbitrary_and_mutated_byte_streams_preserve_find_control_and_strip_into_invariants() {
    for seed in SEEDS {
        let mut t = Tape(seed);
        for trial in 0..SEEDED_MUTATION_TRIALS {
            let mut b: Vec<u8> = Vec::new();
            if t.bool() {
                let length = t.span(0, 600);
                b.extend((0..length).map(|_| t.byte(0, 255)));
            } else {
                b = draw_structured_stream(&mut t, 2, 24);
                let edits = if b.is_empty() { 0 } else { t.span(1, 8) };
                for _ in 0..edits {
                    let idx = t.pick(b.len());
                    match t.pick(3) {
                        0 => b[idx] = t.of(&MUTATION_BYTES),
                        1 => b[idx] ^= t.byte(1, 255),
                        _ => b[idx] = 0xC2,
                    }
                }
            }
            let n = b.len();
            for _ in 0..8 {
                let (from, to) = (t.span(0, n + 4), t.span(0, n + 4));
                let tag = format!("trial={trial} from={from} to={to}");
                assert_eq!(
                    find_control(&b, from, to),
                    ref_find_control(&b, from, to),
                    "{tag}"
                );
                assert_eq!(
                    sequence_end(&b, from),
                    oracle_sequence_end(&b, from),
                    "{tag}"
                );
            }
            assert_strip_both_modes(format!("mutated trial={trial} len={n}"), &b);
        }
    }
}

#[test]
fn seeded_multi_chunk_splits_match_incremental_oracle_and_preserve_line_split_invariance() {
    for seed in SEEDS {
        let mut t = Tape(seed);
        for trial in 0..SEEDED_CHUNK_TRIALS {
            // Arbitrary cuts, including empty chunks and split two-byte controls.
            let b = draw_structured_stream(&mut t, 4, 24);
            for mode in ALL_MODES {
                let (mut got, mut want) = (Vec::new(), Vec::new());
                let (mut pending, mut oracle) = (Pending::None, Oracle::new(Pending::None, mode));
                let mut pos = 0;
                while pos < b.len() {
                    let end = (pos + t.span(0, 40)).min(b.len());
                    strip_into(&b[pos..end], &mut pending, mode, &mut got);
                    oracle.strip_into(&b[pos..end], &mut want);
                    let tag = format!("trial={trial} mode={mode:?} [{pos},{end})");
                    assert_pending_eq(&tag, pending, oracle.pending);
                    assert_bytes_eq(&tag, &got, &want);
                    assert_output_sanitized(&tag, &got, mode);
                    pos = end;
                }
            }
            let lines = draw_line_safe_document(&mut t);
            for mode in ALL_MODES {
                let (mut by_line, mut whole) = (Vec::new(), Vec::new());
                let (mut p_line, mut p_whole) = (Pending::None, Pending::None);
                for line in &lines {
                    strip_into(line, &mut p_line, mode, &mut by_line);
                }
                strip_into(lines.concat(), &mut p_whole, mode, &mut whole);
                let tag = format!("line-split trial={trial} mode={mode:?}");
                assert_pending_eq(&tag, p_line, p_whole);
                assert_bytes_eq(&tag, &by_line, &whole);
            }
        }
    }
}
