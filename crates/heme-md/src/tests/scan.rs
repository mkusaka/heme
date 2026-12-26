use super::kit::*;
use crate::ctl::testing::{find_link_closer, string_end};

/// Blood keeps a second, slower path for each of these; this crate has a single one.
fn sequence_end_slow(b: impl AsRef<[u8]>, at: usize) -> usize {
    sequence_end(b, at)
}
fn strip_into_general(
    b: impl AsRef<[u8]>,
    start: usize,
    pending: &mut Pending,
    keep_pairs: bool,
    out: &mut Vec<u8>,
) {
    let mode = if keep_pairs {
        Strip::KeepPairs
    } else {
        Strip::All
    };
    strip_into(&b.as_ref()[start..], pending, mode, out);
}

/// Sizes at which Blood's scanner changes its method. The inputs still straddle them here.
const STAGE_FLUSH: usize = 1984;
const PLAIN_TILE: usize = 16_384;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ScanKind {
    Drop,
    Pair,
    OpenIntermediate,
    CancelledIntermediate,
}

/// Pure unit and property tests for `ansi` control scanning, `Pending` string transitions,
/// `Strip.KeepPairs` delimiter retention, and C1-synthesis guards across buffer sizes.

// Test types
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Oracle {
    pending: Pending,
    mode: Strip,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum OracleRunEnd {
    BeforeControl,
    AtEnd,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct OracleStep {
    end: usize,
    pending: Pending,
    kind: ScanKind,
    c0_limit: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PrefixKind {
    Empty,
    Ascii,
    TrailingC2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TokenKind {
    Plain,
    Utf8,
    Latin1,
    StrayC2,
    Csi,
    C1Csi,
    EscPair,
    EscIntermediate,
    ControlString,
    C1Control,
    RawByte,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MutationKind {
    ReplaceControl,
    FlipBits,
    OverwriteC2,
}

struct StripCase {
    label: &'static str,
    input: &'static str,
    mode: Strip,
    want: &'static str,
}

struct SequenceCase {
    label: &'static str,
    input: &'static str,
    want: usize,
}

// Constants and fixture tables
const STAGE_CAPACITY: usize = STAGE_FLUSH + 64;
/// Mirrors the hardcoded `n > 32768u64` cutoff in `strip_into_multi` (`scan.blood:1101`).
const LARGE_THRESHOLD: usize = 32768;
const LARGE_SAMPLE_LEN: usize = LARGE_THRESHOLD + 232;
/// Mirrors the hardcoded `wpos <= 1920u64` guard in `strip_into_staged` (`scan.blood:912`).
const STAGE_PLAIN_LIMIT: usize = 1920;
const UTF8_REPLACEMENT: [u8; 3] = [0xEF, 0xBF, 0xBD];
const STRING_INTRODUCERS: [u8; 5] = *b"]PX^_";
const LINK_CLOSERS: [u8; 3] = *b")\"'";
const ALL_MODES: [Strip; 2] = [Strip::All, Strip::KeepPairs];
const ALL_PENDING: [Pending; 3] = [Pending::None, Pending::Osc, Pending::UntilSt];
const ALL_PREFIXES: [PrefixKind; 3] =
    [PrefixKind::Empty, PrefixKind::Ascii, PrefixKind::TrailingC2];
const ALL_TOKENS: [TokenKind; 11] = [
    TokenKind::Plain,
    TokenKind::Utf8,
    TokenKind::Latin1,
    TokenKind::StrayC2,
    TokenKind::Csi,
    TokenKind::C1Csi,
    TokenKind::EscPair,
    TokenKind::EscIntermediate,
    TokenKind::ControlString,
    TokenKind::C1Control,
    TokenKind::RawByte,
];
const ALL_MUTATIONS: [MutationKind; 3] = [
    MutationKind::ReplaceControl,
    MutationKind::FlipBits,
    MutationKind::OverwriteC2,
];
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

// Zero-allocation budget wrappers
// @budget(max_heap_allocs:0);
fn budget_is_control(b: impl AsRef<[u8]>, at: usize) -> bool {
    let b: &[u8] = b.as_ref();
    is_control(b, at)
}

// @budget(max_heap_allocs:0);
fn budget_find_control(b: impl AsRef<[u8]>, from: usize, to: usize) -> usize {
    let b: &[u8] = b.as_ref();
    find_control(b, from, to)
}

// @budget(max_heap_allocs:0);
fn budget_sequence_end(b: impl AsRef<[u8]>, at: usize) -> usize {
    let b: &[u8] = b.as_ref();
    sequence_end(b, at)
}

/// Zero-allocation precondition: `dst` must already hold spare capacity (`dst.cap() - dst.len()`)
/// for the emitted bytes (each guarded `0xC2` expands from 1 to 3 bytes), and at least `b.len()`
/// when `strip_into` enters the staged (`n > 256` with a control) or large (`n > 32768`) path,
/// both of which call `dst.reserve(b.len())`.
// @budget(max_heap_allocs:0);
fn budget_strip_into(b: impl AsRef<[u8]>, pending: &mut Pending, mode: Strip, dst: &mut Vec<u8>) {
    let b: &[u8] = b.as_ref();
    strip_into(b, pending, mode, dst)
}

// Fixture helpers
/// Maps `index` to a deterministic printable ASCII byte in `0x21..=0x7E` so lane swaps and
/// shifted copies cannot hide behind uniform fill bytes.
fn distinct_plain_byte(index: usize) -> u8 {
    (0x21 + (index * 7) % 94).to_u8()
}

fn build_distinct_plain(length: usize) -> Vec<u8> {
    let mut out = Vec::<u8>::with_capacity(length);
    push_distinct_plain(&mut out, length, 0);
    out
}

fn build_latin1_pairs(length: usize) -> Vec<u8> {
    let mut out = Vec::<u8>::with_capacity(length);
    for i in 0..length {
        out.push_byte(if (i & 1) == 0 { 0xC2 } else { 0xA9 })
    }
    out
}

fn push_distinct_plain(out: &mut Vec<u8>, count: usize, offset: usize) {
    for i in 0..count {
        out.push_byte(distinct_plain_byte(offset + i))
    }
}

fn push_repeated(out: &mut Vec<u8>, byte: u8, count: usize) {
    out.resize(out.len() + count, byte)
}

fn push_prefix(out: &mut Vec<u8>, prefix: PrefixKind) {
    match prefix {
        PrefixKind::Empty => {}
        PrefixKind::Ascii => out.push_byte(b'A'),
        PrefixKind::TrailingC2 => out.push_byte(0xC2),
    }
}

fn pending_name(pending: Pending) -> &'static str {
    match pending {
        Pending::None => "None",
        Pending::Osc => "Osc",
        Pending::UntilSt => "UntilSt",
    }
}

fn pending_eq(left: Pending, right: Pending) -> bool {
    match left {
        Pending::None => matches!(right, Pending::None),
        Pending::Osc => matches!(right, Pending::Osc),
        Pending::UntilSt => matches!(right, Pending::UntilSt),
    }
}

fn mode_name(mode: Strip) -> &'static str {
    match mode {
        Strip::All => "All",
        Strip::KeepPairs => "KeepPairs",
    }
}

// Assertion helpers
/// Compares raw byte slices without lossy UTF-8 folding so invalid bytes and `U+FFFD` stay distinct.
fn assert_bytes_eq(label: &str, got: impl AsRef<[u8]>, want: impl AsRef<[u8]>) {
    let got: &[u8] = got.as_ref();
    let want: &[u8] = want.as_ref();
    if eq(got, want) {
        return;
    }
    let limit = min(got.len(), want.len());
    for i in 0..limit {
        if got[i] != want[i] {
            fail_msg(format!(
                "{}: byte {} got={} want={} (len got={} want={})",
                label,
                i,
                got[i],
                want[i],
                got.len(),
                want.len()
            ))
        }
    }
    fail_msg(format!(
        "{}: len got={} want={}",
        label,
        got.len(),
        want.len()
    ))
}

fn assert_pending_eq(label: &str, got: Pending, want: Pending) {
    if !pending_eq(got, want) {
        fail_msg(format!(
            "{}: pending got={} want={}",
            label,
            pending_name(got),
            pending_name(want)
        ))
    }
}

fn assert_strip_bytes(label: &str, input: impl AsRef<[u8]>, mode: Strip, want: impl AsRef<[u8]>) {
    let input: &[u8] = input.as_ref();
    let want: &[u8] = want.as_ref();
    let mut dst = Vec::<u8>::new();
    let mut pending: Pending = Pending::None;
    strip_into(input, &mut pending, mode, &mut dst);
    assert_pending_eq(label, pending, Pending::None);
    assert_bytes_eq(label, dst.view_of(), want)
}

fn assert_strip_matches_oracle(
    label: &str,
    input: impl AsRef<[u8]>,
    initial: Pending,
    mode: Strip,
    prefix: PrefixKind,
) {
    let input: &[u8] = input.as_ref();
    let mut got = Vec::<u8>::new();
    let mut want = Vec::<u8>::new();
    push_prefix(&mut got, prefix);
    push_prefix(&mut want, prefix);
    let mut pending = initial;
    let mut oracle = oracle_new(initial, mode);
    strip_into(input, &mut pending, mode, &mut got);
    oracle_strip_into(&mut oracle, input, &mut want);
    let tag = format!(
        "{} [mode={} init={} prefix={}]",
        label,
        mode_name(mode),
        pending_name(initial),
        prefix
    );
    assert_pending_eq(&tag, pending, oracle.pending);
    assert_bytes_eq(&tag, got.view_of(), want.view_of())
}

fn assert_strip_both_modes(label: &str, input: impl AsRef<[u8]>) {
    let input: &[u8] = input.as_ref();
    for mode in ALL_MODES {
        assert_strip_matches_oracle(label, input, Pending::None, mode, PrefixKind::Empty)
    }
}

/// Checks that `Strip.All` leaves no ESC or UTF-8 C1 control, and `Strip.KeepPairs` leaves only
/// complete two-byte `ESC` + non-introducer final (`0x30..=0x7E`) pairs.
fn assert_output_sanitized(label: &str, output: impl AsRef<[u8]>, mode: Strip) {
    let output: &[u8] = output.as_ref();
    let n = output.len();
    let mut at = ref_find_control(output, 0, n);
    if matches!(mode, Strip::All) {
        assert_eq_v(
            format!("{}: Strip.All left control at {} of {}", label, at, n),
            at,
            n,
        );
        return;
    }
    while at < n {
        assert_msg(
            output[at] == 0x1B,
            format!("{}: KeepPairs left C1 at {}", label, at),
        );
        assert_msg(
            at + 1 < n,
            format!("{}: KeepPairs left trailing ESC at {}", label, at),
        );
        let code = output[at + 1];
        assert_msg(
            (0x30..=0x7E).contains(&code),
            format!("{}: KeepPairs bad final {} at {}", label, code, at),
        );
        assert_msg(
            code != b'[',
            format!("{}: KeepPairs left CSI at {}", label, at),
        );
        assert_msg(
            matches!(oracle_string_state(code), Pending::None),
            format!(
                "{}: KeepPairs left string introducer {} at {}",
                label, code, at
            ),
        );
        at = ref_find_control(output, at + 2, n)
    }
}

// Reference oracles and helpers
/// Plain scalar reference for `find_control`, matching its clamping and UTF-8 C1 boundary rules.
/// Referenced by the `// Reference:` marker in `pkg/ansi/scan.blood`.
fn ref_find_control(b: impl AsRef<[u8]>, from: usize, to: usize) -> usize {
    let b: &[u8] = b.as_ref();
    let end = min(to, b.len());
    if from >= end {
        return end;
    }
    for i in from..end {
        if oracle_is_control_in(b, i, end) {
            return i;
        }
    }
    end
}

fn oracle_is_c1_trail(c: u8) -> bool {
    (0x80..=0x9F).contains(&c)
}

fn oracle_is_control_in(b: impl AsRef<[u8]>, at: usize, end: usize) -> bool {
    let b: &[u8] = b.as_ref();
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

fn oracle_is_link_closer(c: u8) -> bool {
    for closer in LINK_CLOSERS {
        if c == closer {
            return true;
        }
    }
    false
}

fn oracle_string_state(code: u8) -> Pending {
    match code {
        b']' => Pending::Osc,
        b'P' | b'X' | b'^' | b'_' => Pending::UntilSt,
        _ => Pending::None,
    }
}

fn oracle_string_end(b: impl AsRef<[u8]>, start: usize, initial: Pending) -> (usize, Pending) {
    let b: &[u8] = b.as_ref();
    let n = b.len();
    let mut i = start;
    while i < n {
        let c = b[i];
        if matches!(initial, Pending::Osc) && c == 0x07 {
            return (i + 1, Pending::None);
        }
        if oracle_is_cancel(c) {
            return (i + 1, Pending::None);
        }
        if c == 0x1B {
            if i + 1 < n && b[i + 1] == b'\\' {
                return (i + 2, Pending::None);
            }
            return (i, Pending::None);
        }
        if c == 0xC2 && i + 1 < n && oracle_is_c1_trail(b[i + 1]) {
            if b[i + 1] == 0x9C {
                return (i + 2, Pending::None);
            }
            return (i, Pending::None);
        }
        i += 1
    }
    (n, initial)
}

fn oracle_scan_csi(b: impl AsRef<[u8]>, body: usize) -> OracleStep {
    let b: &[u8] = b.as_ref();
    let n = b.len();
    let mut i = body;
    while i < n && ((b[i] >= 0x20 && b[i] <= 0x3F) || oracle_is_embedded(b[i])) {
        i += 1
    }
    let c0_limit = i;
    if i < n && ((b[i] >= 0x40 && b[i] <= 0x7E) || oracle_is_cancel(b[i])) {
        i += 1
    }
    OracleStep {
        end: i,
        pending: Pending::None,
        kind: ScanKind::Drop,
        c0_limit,
    }
}

fn oracle_scan_control(b: impl AsRef<[u8]>, at: usize) -> OracleStep {
    let b: &[u8] = b.as_ref();
    let n = b.len();
    if at + 1 >= n {
        return OracleStep {
            end: n,
            pending: Pending::None,
            kind: ScanKind::Drop,
            c0_limit: 0,
        };
    }
    if b[at] == 0xC2 {
        let code = b[at + 1] - 0x40;
        let body = at + 2;
        if code == b'[' {
            return oracle_scan_csi(b, body);
        }
        let state = oracle_string_state(code);
        if !(matches!(state, Pending::None)) {
            let (end, pending) = oracle_string_end(b, body, state);
            return OracleStep {
                end,
                pending,
                kind: ScanKind::Drop,
                c0_limit: 0,
            };
        }
        return OracleStep {
            end: body,
            pending: Pending::None,
            kind: ScanKind::Drop,
            c0_limit: 0,
        };
    }
    let mut first = at + 1;
    while first < n && oracle_is_embedded(b[first]) {
        first += 1
    }
    if first >= n {
        return OracleStep {
            end: n,
            pending: Pending::None,
            kind: ScanKind::Drop,
            c0_limit: n,
        };
    }
    if oracle_is_cancel(b[first]) {
        return OracleStep {
            end: first + 1,
            pending: Pending::None,
            kind: ScanKind::Drop,
            c0_limit: first,
        };
    }
    let code = b[first];
    let body = first + 1;
    if code == b'[' {
        return oracle_scan_csi(b, body);
    }
    let state = oracle_string_state(code);
    if !(matches!(state, Pending::None)) {
        let (end, pending) = oracle_string_end(b, body, state);
        return OracleStep {
            end,
            pending,
            kind: ScanKind::Drop,
            c0_limit: first,
        };
    }
    let mut i = first;
    let mut intermediates: usize = 0;
    while i < n {
        let c = b[i];
        if (0x20..=0x2F).contains(&c) {
            intermediates += 1;
            i += 1
        } else if oracle_is_embedded(c) {
            i += 1
        } else {
            break;
        }
    }
    if i < n && b[i] >= 0x30 && b[i] <= 0x7E {
        if i == at + 1 && intermediates == 0 {
            return OracleStep {
                end: i + 1,
                pending: Pending::None,
                kind: ScanKind::Pair,
                c0_limit: 0,
            };
        }
        return OracleStep {
            end: i + 1,
            pending: Pending::None,
            kind: ScanKind::Drop,
            c0_limit: i,
        };
    }
    if i < n && oracle_is_cancel(b[i]) {
        let kind: ScanKind = if intermediates > 0 {
            ScanKind::CancelledIntermediate
        } else {
            ScanKind::Drop
        };
        return OracleStep {
            end: i + 1,
            pending: Pending::None,
            kind,
            c0_limit: i,
        };
    }
    let kind: ScanKind = if intermediates > 0 {
        ScanKind::OpenIntermediate
    } else {
        ScanKind::Drop
    };
    OracleStep {
        end: i,
        pending: Pending::None,
        kind,
        c0_limit: i,
    }
}

fn oracle_sequence_end(b: impl AsRef<[u8]>, at: usize) -> usize {
    let b: &[u8] = b.as_ref();
    if !oracle_is_control_in(b, at, b.len()) {
        return at;
    }
    oracle_scan_control(b, at).end
}

fn push_oracle_run(out: &mut Vec<u8>, run: impl AsRef<[u8]>, run_end: OracleRunEnd) {
    let run: &[u8] = run.as_ref();
    let n = run.len();
    if matches!(run_end, OracleRunEnd::BeforeControl) && n > 0 && run[n - 1] == 0xC2 {
        if n > 1 {
            out.push_bytes(&run[0..n - 1])
        }
        out.push_bytes(UTF8_REPLACEMENT)
    } else {
        out.push_bytes(run)
    }
}

fn push_oracle_executed_c0(out: &mut Vec<u8>, b: impl AsRef<[u8]>, from: usize, to: usize) {
    let b: &[u8] = b.as_ref();
    if from >= to {
        return;
    }
    for i in from..to {
        if oracle_is_executed_c0(b[i]) {
            out.push_byte(b[i])
        }
    }
}

fn oracle_new(pending: Pending, mode: Strip) -> Oracle {
    Oracle { pending, mode }
}

/// Independent byte-by-byte VT500/ECMA-48 model for `strip_into`, including the same-call stray
/// `0xC2` replacement before any control and the cross-call guard when `out` ends with `0xC2`.
fn oracle_strip_into(oracle: &mut Oracle, b: impl AsRef<[u8]>, out: &mut Vec<u8>) {
    let b: &[u8] = b.as_ref();
    let n = b.len();
    if n == 0 {
        return;
    }
    let mut i: usize = 0;
    if !(matches!(oracle.pending, Pending::None)) {
        let (next_i, next_pending) = oracle_string_end(b, 0, oracle.pending);
        oracle.pending = next_pending;
        i = next_i
    }
    while i < n {
        let at = ref_find_control(b, i, n);
        if i < at {
            if oracle_is_c1_trail(b[i]) && !out.is_empty() && out.view_of()[out.len() - 1] == 0xC2 {
                out.truncate(out.len() - 1);
                out.push_bytes(UTF8_REPLACEMENT)
            }
            let run_end: OracleRunEnd = if at < n {
                OracleRunEnd::BeforeControl
            } else {
                OracleRunEnd::AtEnd
            };
            push_oracle_run(out, &b[i..at], run_end)
        }
        if at == n {
            return;
        }
        let step = oracle_scan_control(b, at);
        oracle.pending = step.pending;
        if matches!(oracle.mode, Strip::KeepPairs) {
            match step.kind {
                ScanKind::Pair => out.push_bytes(&b[at..step.end]),
                ScanKind::OpenIntermediate | ScanKind::CancelledIntermediate => {
                    let body_end = if matches!(step.kind, ScanKind::CancelledIntermediate) {
                        step.end - 1
                    } else {
                        step.end
                    };
                    let mut keep = body_end;
                    for k in (at + 1)..body_end {
                        if oracle_is_link_closer(b[k]) {
                            keep = k;
                            break;
                        }
                    }
                    push_oracle_executed_c0(out, b, at + 1, min(step.c0_limit, keep));
                    for k in keep..body_end {
                        let c = b[k];
                        if c != 0x00 && c != 0x7F {
                            out.push_byte(c)
                        }
                    }
                }
                ScanKind::Drop => push_oracle_executed_c0(out, b, at + 1, step.c0_limit),
            }
        } else {
            push_oracle_executed_c0(out, b, at + 1, step.c0_limit)
        }
        i = step.end
    }
}

// Seeded generators
/// Draws a byte stream of `length` bytes from `BIASED_ALPHABET` using one `std.Tape` draw per byte.
fn draw_biased_bytes(t: &mut Tape, length: usize) -> Vec<u8> {
    let mut out = Vec::<u8>::with_capacity(length);
    for _ in 0..length {
        out.push_byte(BIASED_ALPHABET[t.pick(BIASED_ALPHABET.len())])
    }
    out
}

fn push_drawn_csi_body(out: &mut Vec<u8>, t: &mut Tape) {
    let param_len = if t.bool() {
        t.uint_span(0, 8)
    } else {
        t.uint_span(34, 44)
    };
    for _ in 0..param_len {
        let choice = t.pick(8);
        match choice {
            0 => out.push_byte(0x00),
            1 => out.push_byte(0x7F),
            2 => out.push_byte(0x08),
            3 => out.push_byte(0x0A),
            _ => out.push_byte(t.uint_span(0x20, 0x3F).to_u8()),
        }
    }
    match t.pick(6) {
        0 => out.push_byte(0x18),
        1 => out.push_byte(0x1A),
        2 => out.push_byte(0x80),
        3 => {}
        _ => out.push_byte(t.uint_span(0x40, 0x7E).to_u8()),
    }
}

fn push_drawn_string_body(out: &mut Vec<u8>, t: &mut Tape) {
    let body_len = t.uint_span(0, 40);
    for _ in 0..body_len {
        match t.pick(8) {
            0 => out.push_byte(0x19),
            1 => {
                out.push_byte(0xC2);
                out.push_byte(0xA9)
            }
            2 => out.push_byte(0x07),
            _ => out.push_byte(t.uint_span(usize::from(b'a'), usize::from(b'z')).to_u8()),
        }
    }
    match t.pick(6) {
        0 => out.push_byte(0x07),
        1 => out.push_bytes(b"\x1b\\"),
        2 => out.push_bytes(b"\xc2\x9c"),
        3 => out.push_byte(0x18),
        4 => out.push_byte(0x1A),
        _ => {}
    }
}

fn push_drawn_token(out: &mut Vec<u8>, t: &mut Tape) {
    let kind = ALL_TOKENS[t.pick(ALL_TOKENS.len())];
    match kind {
        TokenKind::Plain => {
            let count = t.uint_span(1, 12);
            for _ in 0..count {
                out.push_byte(t.uint_span(usize::from(b'a'), usize::from(b'z')).to_u8())
            }
        }
        TokenKind::Utf8 => {
            if t.bool() {
                out.push_bytes("☃")
            } else {
                out.push_bytes("é")
            }
        }
        TokenKind::Latin1 => {
            out.push_byte(0xC2);
            out.push_byte(t.uint_span(0xA0, 0xBF).to_u8())
        }
        TokenKind::StrayC2 => out.push_byte(0xC2),
        TokenKind::Csi => {
            out.push_byte(0x1B);
            if t.bool() {
                out.push_byte(if t.bool() { 0x0A } else { 0x7F })
            }
            out.push_byte(b'[');
            push_drawn_csi_body(out, t)
        }
        TokenKind::C1Csi => {
            out.push_bytes(b"\xc2\x9b");
            push_drawn_csi_body(out, t)
        }
        TokenKind::EscPair => {
            out.push_byte(0x1B);
            out.push_byte(t.uint_span(0x30, 0x7E).to_u8())
        }
        TokenKind::EscIntermediate => {
            out.push_byte(0x1B);
            let count = t.uint_span(1, 5);
            for _ in 0..count {
                if t.bool() {
                    out.push_byte(LINK_CLOSERS[t.pick(LINK_CLOSERS.len())])
                } else {
                    out.push_byte(t.uint_span(0x20, 0x2F).to_u8())
                }
            }
            match t.pick(5) {
                0 => out.push_byte(t.uint_span(0x30, 0x7E).to_u8()),
                1 => out.push_byte(0x18),
                2 => out.push_byte(0x1A),
                3 => out.push_byte(0x00),
                _ => {}
            }
        }
        TokenKind::ControlString => {
            let intro = STRING_INTRODUCERS[t.pick(STRING_INTRODUCERS.len())];
            if t.bool() {
                out.push_byte(0x1B);
                out.push_byte(intro)
            } else {
                out.push_byte(0xC2);
                out.push_byte(intro + 0x40)
            }
            push_drawn_string_body(out, t)
        }
        TokenKind::C1Control => {
            out.push_byte(0xC2);
            out.push_byte(t.uint_span(0x80, 0x9F).to_u8())
        }
        TokenKind::RawByte => out.push_byte(t.uint_span(0, 255).to_u8()),
    }
}

fn draw_structured_stream(t: &mut Tape, min_tokens: usize, max_tokens: usize) -> Vec<u8> {
    let mut out = Vec::<u8>::new();
    let count = t.uint_span(min_tokens, max_tokens);
    for _ in 0..count {
        push_drawn_token(&mut out, t)
    }
    out
}

/// Draws a multi-line document whose `'\n'` boundaries never split an ESC/CSI sequence, a two-byte
/// ST, or a stray `0xC2`, so line-by-line `strip_into` must match a single-call `strip_into`.
fn draw_line_safe_document(t: &mut Tape) -> Vec<Vec<u8>> {
    let line_count = t.uint_span(2, 10);
    let mut lines: Vec<Vec<u8>> = Vec::with_capacity(line_count);
    let mut open: Pending = Pending::None;
    for _ in 0..line_count {
        let mut line = Vec::<u8>::new();
        let parts = t.uint_span(1, 5);
        for _ in 0..parts {
            if !(matches!(open, Pending::None)) {
                if t.bool() {
                    let count = t.uint_span(1, 20);
                    for _ in 0..count {
                        line.push_byte(t.uint_span(usize::from(b'a'), usize::from(b'z')).to_u8())
                    }
                    if matches!(open, Pending::UntilSt) && t.bool() {
                        line.push_byte(0x07)
                    }
                } else {
                    if matches!(open, Pending::Osc) && t.bool() {
                        line.push_byte(0x07)
                    } else if t.bool() {
                        line.push_bytes(b"\x1b\\")
                    } else {
                        line.push_bytes(b"\xc2\x9c")
                    }
                    open = Pending::None
                }
            } else {
                match t.pick(5) {
                    0 => {
                        let count = t.uint_span(1, 16);
                        for _ in 0..count {
                            line.push_byte(
                                t.uint_span(usize::from(b'a'), usize::from(b'z')).to_u8(),
                            )
                        }
                    }
                    1 => line.push_bytes(b"\x1b[1;32m"),
                    2 => line.push_bytes(b"\x1b7"),
                    3 => line.push_bytes(b"\xc2\xa9"),
                    _ => {
                        let idx = t.pick(STRING_INTRODUCERS.len());
                        let intro = STRING_INTRODUCERS[idx];
                        line.push_byte(0x1B);
                        line.push_byte(intro);
                        line.push_bytes(b"payload");
                        open = oracle_string_state(intro)
                    }
                }
            }
        }
        line.push_byte(b'\n');
        lines.push(line)
    }
    lines
}

// Deterministic tests
/// is_control and sequence_end handle empty, past-end, C1 boundaries, and lone ESC
#[test]
fn is_control_and_sequence_end_handle_empty_past_end_c1_boundaries_and_lone_esc() {
    let empty: &[u8] = &[];
    assert!(!is_control(empty, 0));
    assert!(!is_control(empty, usize::MAX));
    assert_eq_v("empty sequence_end 0", sequence_end(empty, 0), 0);
    assert_eq_v(
        "empty sequence_end MAX",
        sequence_end(empty, usize::MAX),
        usize::MAX,
    );
    assert_eq_v(
        "esc sequence_end MAX",
        sequence_end([0x1B], usize::MAX),
        usize::MAX,
    );
    assert!(!is_control([0x1B], usize::MAX));

    // Truncated C2, malformed UTF-8 (C2 7F, C1 9B), and valid non-C1 UTF-8 (C2 A0, C3 9B, E2 98 83)
    // are not controls; C2 80..=9F are.
    let lone_c2: &[u8] = &[0xC2];
    assert!(!is_control(lone_c2, 0));
    assert_eq_v("lone c2", sequence_end(lone_c2, 0), 0);
    let out_of_range: &[u8] = &[
        0xC2, 0x7F, 0xC2, 0xA0, 0xC1, 0x9B, 0xC3, 0x9B, 0xE2, 0x98, 0x83,
    ];
    let offsets: [usize; 5] = [0, 2, 4, 6, 8];
    for offset in offsets {
        assert_msg(
            !is_control(out_of_range, offset),
            format!("non-C1 at {}", offset),
        );
        assert_eq_v(
            format!("non-C1 sequence_end at {}", offset),
            sequence_end(out_of_range, offset),
            offset,
        )
    }
    let c1_edges: &[u8] = &[0xC2, 0x80, 0xC2, 0x9F];
    assert!(is_control(c1_edges, 0));
    assert_eq_v("c1 0x80", sequence_end(c1_edges, 0), 2);
    assert!(is_control(c1_edges, 2));
    assert_eq_v("c1 0x9F", sequence_end(c1_edges, 2), 4);
    assert!(!is_control(c1_edges, 4));
    assert_eq_v("c1 past end", sequence_end(c1_edges, 4), 4);
    assert_eq_v("c2 nul", sequence_end([0xC2, 0x00], 0), 0);

    // Lone trailing ESC consumes itself without overrunning; interrupted intermediate stops at ESC.
    let lone_esc: &[u8] = &[b'A', 0x1B];
    assert!(!is_control(lone_esc, 0));
    assert_eq_v("lone_esc at 0", sequence_end(lone_esc, 0), 0);
    assert!(is_control(lone_esc, 1));
    assert_eq_v("lone_esc at 1", sequence_end(lone_esc, 1), 2);
    let double_esc: &[u8] = &[0x1B, b'(', 0x1B, b'7'];
    assert_eq_v("double_esc at 0", sequence_end(double_esc, 0), 2);
    assert_eq_v("double_esc at 2", sequence_end(double_esc, 2), 4);

    // Two-byte ESC final boundaries (0x30..=0x7E) and DEL (0x7F, ignored before final).
    assert_eq_v("esc 0", sequence_end(b"\x1b0x", 0), 2);
    assert_eq_v("esc ~", sequence_end(b"\x1b~x", 0), 2);
    assert_eq_v("esc del x", sequence_end(b"\x1b\x7fx", 0), 3);
    assert_eq_v("esc del x slow", sequence_end_slow(b"\x1b\x7fx", 0), 3);

    // C1 CSI (C2 9B), C1 OSC (C2 9D) with BEL and C1 ST (C2 9C), and C1 DCS/SOS/PM/APC.
    assert_eq_v("c1 csi", sequence_end(b"\xc2\x9b31mZ", 0), 5);
    assert_eq_v("c1 osc st", sequence_end(b"\xc2\x9dhi\xc2\x9cZ", 0), 6);
    assert_eq_v("c1 dcs st", sequence_end(b"\xc2\x90x\xc2\x9cZ", 0), 5);
    assert_eq_v("c1 osc bel", sequence_end(b"\xc2\x9dh\x07Z", 0), 4);
    assert_eq_v("c1 apc st", sequence_end(b"\xc2\x9f\x07x\xc2\x9cZ", 0), 6);
    assert_eq_v("c1 pm esc st", sequence_end(b"\xc2\x9e\x07\x1b\\Z", 0), 5);
    assert_eq_v("c1 sos st", sequence_end(b"\xc2\x98\x07\xc2\x9cZ", 0), 5);

    // Exhaustive single-byte and 0xC2-trail checks.
    for raw in 0..256 {
        let byte = raw.to_u8();
        let one: [u8; 1] = [byte];
        let want_one = byte == 0x1B;
        assert_eq_v(
            format!("is_control single {}", raw),
            is_control(one, 0),
            want_one,
        );
        assert_eq_v(
            format!("sequence_end single {}", raw),
            sequence_end(one, 0),
            if want_one { 1 } else { 0 },
        );

        let pair: [u8; 5] = [0xC2, byte, b'3', b'm', b'Z'];
        let want_c1 = oracle_is_c1_trail(byte);
        assert_eq_v(
            format!("is_control c2+{}", raw),
            is_control(pair, 0),
            want_c1,
        );
        assert_eq_v(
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
        assert_eq_v(
            format!("sequence_end c2+{}", raw),
            sequence_end(pair, 0),
            oracle_sequence_end(pair, 0),
        );
        assert_strip_both_modes(&format!("c2+{}", raw), pair)
    }
}

/// find_control clamps past-end bounds, handles empty and reversed ranges, and respects C1 cutoffs
#[test]
fn find_control_clamps_past_end_bounds_handles_empty_and_reversed_ranges_and_respects_c1_cutoffs() {
    let empty: &[u8] = &[];
    assert_eq_v("empty 0..0", find_control(empty, 0, 0), 0);
    assert_eq_v("empty 0..9", find_control(empty, 0, 9), 0);
    assert_eq_v(
        "empty MAX..MAX",
        find_control(empty, usize::MAX, usize::MAX),
        0,
    );

    let c1: &[u8] = &[b'A', 0xC2, 0x9B, b'B'];
    // Ending right after the 0xC2 lead excludes the 0x9B trail, so it is not a C1 control in range.
    assert_eq_v("cutoff after c2", find_control(c1, 0, 2), 2);
    assert_eq_v("includes trail", find_control(c1, 0, 3), 1);
    assert_eq_v("clamped to 99", find_control(c1, 0, 99), 1);
    assert_eq_v("clamped to MAX", find_control(c1, 0, usize::MAX), 1);
    assert_eq_v("from trail", find_control(c1, 2, 99), 4);
    // Empty and reversed ranges return the clamped endpoint.
    assert_eq_v("empty 2..2", find_control(c1, 2, 2), 2);
    assert_eq_v("reversed 3..1", find_control(c1, 3, 1), 1);
    assert_eq_v("past end 10..20", find_control(c1, 10, 20), 4);
    assert_eq_v("reversed MAX..2", find_control(c1, usize::MAX, 2), 2)
}

/// find_control matches ref_find_control across SIMD, SWAR, and C1 boundaries
#[test]
fn find_control_matches_ref_find_control_across_simd_swar_and_c1_boundaries() {
    let mut buf = build_distinct_plain(600);
    let empty: &[u8] = b"";
    assert_eq_v(
        "empty 0..0",
        find_control(empty, 0, 0),
        ref_find_control(empty, 0, 0),
    );
    assert_eq_v(
        "empty 0..10",
        find_control(empty, 0, 10),
        ref_find_control(empty, 0, 10),
    );
    assert_eq_v(
        "reversed 50..10",
        find_control(buf.view_of(), 50, 10),
        ref_find_control(buf.view_of(), 50, 10),
    );
    assert_eq_v(
        "past end 0..999",
        find_control(buf.view_of(), 0, 999),
        ref_find_control(buf.view_of(), 0, 999),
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
            let slice = &buf.view_of()[0..length];
            assert_eq_v(
                format!("plain len={} from={}", length, from),
                find_control(slice, from, length),
                ref_find_control(slice, from, length),
            )
        }
        let step: usize = if length <= 260 { 1 } else { 15 };
        let mut pos: usize = 0;
        while pos < length {
            let orig = buf.view_of()[pos];
            buf.set(pos, 0x1B);
            assert_eq_v(
                format!("esc len={} pos={}", length, pos),
                find_control(buf.view_of(), 0, length),
                ref_find_control(buf.view_of(), 0, length),
            );
            assert_eq_v(
                format!("esc from=pos len={} pos={}", length, pos),
                find_control(buf.view_of(), pos, length),
                ref_find_control(buf.view_of(), pos, length),
            );
            buf.set(pos, 0xC2);
            assert_eq_v(
                format!("lone c2 len={} pos={}", length, pos),
                find_control(buf.view_of(), 0, length),
                ref_find_control(buf.view_of(), 0, length),
            );
            if pos + 1 < length {
                let orig_next = buf.view_of()[pos + 1];
                for trail in trails {
                    buf.set(pos + 1, trail);
                    assert_eq_v(
                        format!("c2+{} len={} pos={}", trail, length, pos),
                        find_control(buf.view_of(), 0, length),
                        ref_find_control(buf.view_of(), 0, length),
                    );
                    // Cutoff right between 0xC2 and its trail byte must not report a C1 control.
                    assert_eq_v(
                        format!("c2 cutoff len={} pos={} trail={}", length, pos, trail),
                        find_control(buf.view_of(), 0, pos + 1),
                        ref_find_control(buf.view_of(), 0, pos + 1),
                    )
                }
                buf.set(pos + 1, orig_next)
            }
            buf.set(pos, orig);
            pos += step
        }
    }

    // Exercise every 32-byte vector (v0..=v7) of the 256-byte fast-skip loop for both ESC and C1,
    // including the 256-byte boundary and the exact trailing byte of a 576-byte buffer.
    for lane in 0..8 {
        let base = 32 + lane * 32;
        let probes: [usize; 3] = [base, base + 17, base + 31];
        for pos in probes {
            let orig = buf.view_of()[pos];
            let orig_next = buf.view_of()[pos + 1];
            buf.set(pos, 0x1B);
            assert_eq_v(
                format!("256b esc lane={} pos={}", lane, pos),
                find_control(buf.view_of(), 0, 576),
                pos,
            );
            buf.set(pos, 0xC2);
            buf.set(pos + 1, 0x9B);
            assert_eq_v(
                format!("256b c1 lane={} pos={}", lane, pos),
                find_control(buf.view_of(), 0, 576),
                pos,
            );
            buf.set(pos + 1, 0xA9);
            assert_eq_v(
                format!("256b latin1 lane={} pos={}", lane, pos),
                find_control(buf.view_of(), 0, 576),
                576,
            );
            buf.set(pos, orig);
            buf.set(pos + 1, orig_next)
        }
    }
    // Exact 256-byte second-iteration exit (32 + 256 + 256 = 544) with hit at 543 and 544.
    buf.set(543, 0x1B);
    assert_eq_v("256b end-1", find_control(buf.view_of(), 0, 544), 543);
    buf.set(543, b'a');
    buf.set(544, 0x1B);
    assert_eq_v("256b exact clean", find_control(buf.view_of(), 0, 544), 544);
    assert_eq_v("256b at 544", find_control(buf.view_of(), 0, 545), 544);
    buf.set(544, b'a');
    buf.set(575, 0x1B);
    assert_eq_v("256b at 575", find_control(buf.view_of(), 0, 576), 575);
    buf.set(575, b'a');

    // SWAR near-miss bytes catch borrow and mask-bit mistakes across 8..=15-byte windows.
    let near_misses: [u8; 9] = [0x00, 0x1A, 0x1C, 0x7F, 0x80, 0x9B, 0xC1, 0xC3, 0xFF];
    for fill in near_misses {
        let mut swar: [u8; 16] = [fill; 16];
        for length in 8..=15 {
            assert_eq_v(
                format!("swar clean fill={} len={}", fill, length),
                find_control(swar, 0, length),
                length,
            );
            for pos in 0..length {
                swar[pos] = 0x1B;
                assert_eq_v(
                    format!("swar esc fill={} len={} pos={}", fill, length, pos),
                    find_control(swar, 0, length),
                    pos,
                );
                swar[pos] = fill
            }
        }
    }

    // find_control_far 32..=63 remaining-byte C2 branch (not routed to find_control_c2) plus
    // overlapping 32-byte tail with a non-C1 0xC2 before a later ESC or C1.
    let mut mid = build_distinct_plain(90);
    mid.set(32, 0xC2);
    mid.set(33, 0xA9);
    mid.set(63, 0xC2);
    mid.set(64, 0x9B);
    assert_eq_v("far mid edge c1", find_control(mid.view_of(), 0, 80), 63);
    mid.set(64, 0xA9);
    mid.set(78, 0x1B);
    assert_eq_v("far mid tail esc", find_control(mid.view_of(), 0, 80), 78);
    mid.set(78, 0xC2);
    mid.set(79, 0x80);
    assert_eq_v("far mid tail c1", find_control(mid.view_of(), 0, 80), 78);
    assert_eq_v(
        "far mid tail cutoff",
        find_control(mid.view_of(), 0, 79),
        79,
    );

    // Dense 0..=260 position sweep for C2 A9, C2 9B cutoff, C2 9B hit, and ESC.
    let mut raw: [u8; 280] = [b'a'; 280];
    for pos in 0..=260 {
        raw[pos] = 0xC2;
        raw[pos + 1] = 0xA9;
        assert_eq_v(
            format!("sweep latin1 pos={}", pos),
            find_control(raw, 0, pos + 10),
            pos + 10,
        );
        raw[pos + 1] = 0x9B;
        assert_eq_v(
            format!("sweep cutoff pos={}", pos),
            find_control(raw, 0, pos + 1),
            pos + 1,
        );
        assert_eq_v(
            format!("sweep c1 pos={}", pos),
            find_control(raw, 0, pos + 2),
            pos,
        );
        raw[pos] = 0x1B;
        assert_eq_v(
            format!("sweep esc pos={}", pos),
            find_control(raw, 0, pos + 1),
            pos,
        );
        raw[pos] = b'a';
        raw[pos + 1] = b'a'
    }

    // Latin-1 0xC2 0xA9 stream triggering find_control_c2 with a late C1 or ESC.
    let mut latin = build_latin1_pairs(300);
    assert_eq_v("latin clean", find_control(latin.view_of(), 0, 300), 300);
    latin.set(257, 0x9B);
    assert_eq_v("latin late c1", find_control(latin.view_of(), 0, 300), 256);
    assert_eq_v(
        "latin late cutoff",
        find_control(latin.view_of(), 1, 257),
        257,
    );
    latin.set(257, 0xA9);
    latin.set(259, 0x1B);
    assert_eq_v("latin late esc", find_control(latin.view_of(), 0, 300), 259)
}

/// find_control_c2 and 32..=64 overlap handle carry and C1 edges
#[test]
fn find_control_c2_and_32_64_overlap_handle_carry_and_c1_edges() {
    for length in 32..=65 {
        let mut buf = build_distinct_plain(length);
        assert_eq_v(
            format!("overlap clean len={}", length),
            find_control(buf.view_of(), 0, length),
            length,
        );
        buf.set(length - 2, 0xC2);
        buf.set(length - 1, 0xA9);
        assert_eq_v(
            format!("overlap latin1 len={}", length),
            find_control(buf.view_of(), 0, length),
            length,
        );
        buf.set(length - 1, 0x9B);
        assert_eq_v(
            format!("overlap c1 len={}", length),
            find_control(buf.view_of(), 0, length),
            length - 2,
        );
        buf.set(length - 2, b'a');
        buf.set(length - 1, 0x1B);
        assert_eq_v(
            format!("overlap esc len={}", length),
            find_control(buf.view_of(), 0, length),
            length - 1,
        )
    }

    let mut blen: usize = 64;
    while blen <= 320 {
        let mut buf = build_latin1_pairs(blen);
        assert_eq_v(
            format!("c2 clean blen={}", blen),
            find_control(buf.view_of(), 0, blen),
            blen,
        );
        // Trailing 0xC2 at exact end must not trigger carry past `end`.
        let last_orig = buf.view_of()[blen - 1];
        buf.set(blen - 1, 0xC2);
        assert_eq_v(
            format!("c2 trailing blen={}", blen),
            find_control(buf.view_of(), 0, blen),
            blen,
        );
        buf.set(blen - 1, last_orig);

        let edges: [usize; 9] = [31, 63, 95, 127, 159, 191, 223, 255, blen - 2];
        for p in edges {
            if p + 1 < blen {
                let mut c = Vec::<u8>::with_capacity(blen);
                c.push_bytes(buf.view_of());
                c.set(p, 0xC2);
                c.set(p + 1, 0x7F);
                assert_eq_v(
                    format!("c2 7f blen={} p={}", blen, p),
                    find_control(c.view_of(), 0, blen),
                    blen,
                );
                c.set(p + 1, 0x80);
                assert_eq_v(
                    format!("c2 80 blen={} p={}", blen, p),
                    find_control(c.view_of(), 0, blen),
                    p,
                );
                c.set(p + 1, 0x9F);
                assert_eq_v(
                    format!("c2 9f blen={} p={}", blen, p),
                    find_control(c.view_of(), 0, blen),
                    p,
                );
                c.set(p + 1, 0xA0);
                assert_eq_v(
                    format!("c2 a0 blen={} p={}", blen, p),
                    find_control(c.view_of(), 0, blen),
                    blen,
                );
                c.set(p + 1, 0x1B);
                assert_eq_v(
                    format!("c2 esc blen={} p={}", blen, p),
                    find_control(c.view_of(), 0, blen),
                    p + 1,
                );
                // Carry-in C1 at `p` must beat an ESC immediately after at `p + 2`.
                if p + 2 < blen {
                    c.set(p + 1, 0x9B);
                    c.set(p + 2, 0x1B);
                    assert_eq_v(
                        format!("c2 carry beats esc blen={} p={}", blen, p),
                        find_control(c.view_of(), 0, blen),
                        p,
                    )
                }
            }
        }
        blen += if blen < 132 { 1 } else { 31 }
    }

    // Both orderings of ESC and C1 inside the same 64-byte block of find_control_c2, plus ESC in
    // each of the four 32-byte lanes of the 128-byte loop.
    let mut order = build_latin1_pairs(260);
    for lane in 0..4 {
        let pos = 128 + lane * 32 + 9;
        let orig = order.view_of()[pos];
        order.set(pos, 0x1B);
        assert_eq_v(
            format!("c2 128b esc lane={}", lane),
            find_control(order.view_of(), 0, 260),
            pos,
        );
        order.set(pos, orig)
    }
    order.set(10, 0xC2);
    order.set(11, 0x9B);
    order.set(40, 0x1B);
    assert_eq_v("c1 before esc", find_control(order.view_of(), 0, 260), 10);
    order.set(11, 0xA9);
    order.set(50, 0xC2);
    order.set(51, 0x9B);
    assert_eq_v("esc before c1", find_control(order.view_of(), 0, 260), 40)
}

/// strip_into guards C1 synthesis across same-call and cross-call appends
#[test]
fn strip_into_guards_c1_synthesis_across_same_call_and_cross_call_appends() {
    // Cross-call: 'A', 0xC2 followed by stripped CSI then 0x9B, 'B' yields 'A', U+FFFD, 0x9B, 'B'.
    let mut dst = Vec::<u8>::new();
    let mut pending: Pending = Pending::None;
    strip_into(b"A\xc2", &mut pending, Strip::All, &mut dst);
    strip_into(b"\x1b[31m\x9bB", &mut pending, Strip::All, &mut dst);
    assert_pending_eq("cross-call c1", pending, Pending::None);
    assert_bytes_eq("cross-call c1", dst.view_of(), b"A\xef\xbf\xbd\x9bB");

    // Valid UTF-8 split across calls (C2 A9 = U+00A9) is preserved untouched.
    let mut ok = Vec::<u8>::new();
    let mut p2: Pending = Pending::None;
    strip_into([0xC2], &mut p2, Strip::All, &mut ok);
    strip_into([0xA9], &mut p2, Strip::All, &mut ok);
    assert_pending_eq("split utf8", p2, Pending::None);
    assert_bytes_eq("split utf8", ok.view_of(), b"\xc2\xa9");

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
        PrefixKind::TrailingC2,
    );
    assert_strip_matches_oracle(
        "pending osc c2+a9",
        b"title\x07\xa9Z",
        Pending::Osc,
        Strip::All,
        PrefixKind::TrailingC2,
    );
    assert_strip_matches_oracle(
        "pending dcs c2+csi+9b",
        b"body\x1b\\\x1b[0m\x9bZ",
        Pending::UntilSt,
        Strip::All,
        PrefixKind::TrailingC2,
    );
    assert_strip_matches_oracle(
        "pending dcs stays open",
        b"body",
        Pending::UntilSt,
        Strip::All,
        PrefixKind::TrailingC2,
    );

    // Direct strip_into_general check with empty, ASCII, and trailing-0xC2 destinations.
    for prefix in ALL_PREFIXES {
        let mut gen_out = Vec::<u8>::new();
        let mut ref_out = Vec::<u8>::new();
        push_prefix(&mut gen_out, prefix);
        push_prefix(&mut ref_out, prefix);
        let mut gp: Pending = Pending::None;
        let mut oracle = oracle_new(Pending::None, Strip::KeepPairs);
        let sample: &[u8] = b"\x9b\x1b7\xc2\x1b[0m\x80Z";
        strip_into_general(sample, 0, &mut gp, true, &mut gen_out);
        oracle_strip_into(&mut oracle, sample, &mut ref_out);
        assert_pending_eq(&format!("general {}", prefix), gp, oracle.pending);
        assert_bytes_eq(
            &format!("general {}", prefix),
            gen_out.view_of(),
            ref_out.view_of(),
        )
    }

    // Exhaustive single-byte fast path across all prefixes and Pending states.
    for raw in 0..256 {
        let one: [u8; 1] = [raw.to_u8()];
        for prefix in ALL_PREFIXES {
            for initial in ALL_PENDING {
                assert_strip_matches_oracle(
                    &format!("one byte {}", raw),
                    one,
                    initial,
                    Strip::All,
                    prefix,
                )
            }
        }
    }
}

/// strip_into Pending carries OSC and DCS/SOS/PM/APC strings across calls
#[test]
fn strip_into_pending_carries_osc_and_dcs_sos_pm_apc_strings_across_calls() {
    let mut dst = Vec::<u8>::new();
    let mut p: Pending = Pending::None;
    strip_into("a\x1b]0;title", &mut p, Strip::All, &mut dst);
    assert_pending_eq("osc open", p, Pending::Osc);
    strip_into(b"", &mut p, Strip::All, &mut dst);
    assert_pending_eq("osc empty chunk", p, Pending::Osc);
    strip_into(" still\x07b", &mut p, Strip::All, &mut dst);
    assert_pending_eq("osc closed", p, Pending::None);
    assert_bytes_eq("osc text", dst.view_of(), b"ab");

    dst.clear();
    strip_into("x\x1bPdcs", &mut p, Strip::All, &mut dst);
    assert_pending_eq("dcs open", p, Pending::UntilSt);
    strip_into("body\x07more\x1b\\y", &mut p, Strip::All, &mut dst);
    assert_pending_eq("dcs closed", p, Pending::None);
    assert_bytes_eq("dcs text", dst.view_of(), b"xy");

    // C1 ST closes a pending OSC or UntilSt string on the next call.
    dst.clear();
    strip_into("a\x1bPpay", &mut p, Strip::All, &mut dst);
    assert_pending_eq("dcs c1 open", p, Pending::UntilSt);
    strip_into(b"l\xc2\x9cb", &mut p, Strip::All, &mut dst);
    assert_pending_eq("dcs c1 closed", p, Pending::None);
    assert_bytes_eq("dcs c1 text", dst.view_of(), b"ab");

    dst.clear();
    strip_into("a\x1b]0;pay", &mut p, Strip::All, &mut dst);
    assert_pending_eq("osc c1 open", p, Pending::Osc);
    strip_into(b"l\xc2\x9cb", &mut p, Strip::All, &mut dst);
    assert_pending_eq("osc c1 closed", p, Pending::None);
    assert_bytes_eq("osc c1 text", dst.view_of(), b"ab");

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
            assert_pending_eq(
                &format!("intro={} form={} open", intro, form),
                p,
                want_state,
            );
            strip_into(b"mid\x07after\x1b\\Z", &mut p, Strip::All, &mut dst);
            assert_pending_eq(
                &format!("intro={} form={} close", intro, form),
                p,
                Pending::None,
            );
            let want: &[u8] = if intro == b']' {
                &b"afterZ"[..]
            } else {
                &b"Z"[..]
            };
            assert_bytes_eq(
                &format!("intro={} form={} out", intro, form),
                dst.view_of(),
                want,
            )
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
    assert_bytes_eq("split esc st out", dst.view_of(), b"\\ok");

    dst.clear();
    strip_into(b"\x1bPbody\xc2", &mut p, Strip::All, &mut dst);
    assert_pending_eq("split c1 st part 1", p, Pending::UntilSt);
    strip_into(b"\x9cstill\x1b\\ok", &mut p, Strip::All, &mut dst);
    assert_pending_eq("split c1 st part 2", p, Pending::None);
    assert_bytes_eq("split c1 st out", dst.view_of(), b"ok");

    // strip_into_pending remainder dispatch across 0, 1, tiny, line, and staged tail sizes.
    let tail_lens: [usize; 5] = [0, 1, 20, 100, 300];
    for tail_len in tail_lens {
        let mut chunk = Vec::<u8>::with_capacity(tail_len + 10);
        chunk.push_bytes(b"end\x1b\\");
        if tail_len >= 4 {
            chunk.push_bytes(b"\x1b[0m");
            push_distinct_plain(&mut chunk, tail_len - 4, 5)
        } else {
            push_distinct_plain(&mut chunk, tail_len, 5)
        }
        assert_strip_matches_oracle(
            &format!("pending tail={}", tail_len),
            chunk.view_of(),
            Pending::UntilSt,
            Strip::All,
            PrefixKind::Empty,
        )
    }
}

/// strip_into KeepPairs preserves incomplete intermediate link closers without retaining ESC
#[test]
fn strip_into_keeppairs_preserves_incomplete_intermediate_link_closers_without_retaining_esc() {
    assert_eq_v("incomplete esc paren end", sequence_end("[x](u\x1b)", 5), 7);

    let cases: [StripCase; 26] = [
        StripCase {
            label: "pair vs csi/inter",
            input: "\x1b7\x1b[31m\x1b(Bhi\x1b[",
            mode: Strip::KeepPairs,
            want: "\x1b7hi",
        },
        StripCase {
            label: "lone esc eof",
            input: "ok\x1b",
            mode: Strip::KeepPairs,
            want: "ok",
        },
        // Incomplete ESC + ')' at EOF and before non-final bytes (ESC, UTF-8 lead, C0, DEL, LF).
        StripCase {
            label: "paren eof",
            input: "[x](u\x1b)",
            mode: Strip::KeepPairs,
            want: "[x](u)",
        },
        StripCase {
            label: "paren before csi",
            input: "[x](u\x1b)\x1b[0mXYZ",
            mode: Strip::KeepPairs,
            want: "[x](u)XYZ",
        },
        StripCase {
            label: "paren before utf8",
            input: "[x](u\x1b)☃",
            mode: Strip::KeepPairs,
            want: "[x](u)☃",
        },
        StripCase {
            label: "paren before nul",
            input: "[x](u\x1b)\x00",
            mode: Strip::KeepPairs,
            want: "[x](u)",
        },
        StripCase {
            label: "paren before del",
            input: "[x](u\x1b)\x7f",
            mode: Strip::KeepPairs,
            want: "[x](u)",
        },
        StripCase {
            label: "paren nul can",
            input: "[x](u\x1b)\x00\x18",
            mode: Strip::KeepPairs,
            want: "[x](u)",
        },
        StripCase {
            label: "paren del can",
            input: "[x](u\x1b)\x7f\x18",
            mode: Strip::KeepPairs,
            want: "[x](u)",
        },
        StripCase {
            label: "paren lf",
            input: "[x](u\x1b)\n",
            mode: Strip::KeepPairs,
            want: "[x](u)\n",
        },
        // Multi-byte incomplete intermediate runs preserve from the first closing link delimiter.
        StripCase {
            label: "paren space",
            input: "[x](u\x1b) ",
            mode: Strip::KeepPairs,
            want: "[x](u) ",
        },
        StripCase {
            label: "double paren",
            input: "[x](u\x1b))",
            mode: Strip::KeepPairs,
            want: "[x](u))",
        },
        StripCase {
            label: "space paren",
            input: "[x](u\x1b )",
            mode: Strip::KeepPairs,
            want: "[x](u)",
        },
        StripCase {
            label: "open close paren",
            input: "[x](u\x1b()",
            mode: Strip::KeepPairs,
            want: "[x](u)",
        },
        StripCase {
            label: "dquote paren",
            input: "[x](u \"t\x1b\")",
            mode: Strip::KeepPairs,
            want: "[x](u \"t\")",
        },
        StripCase {
            label: "squote paren",
            input: "[x](u 't\x1b')",
            mode: Strip::KeepPairs,
            want: "[x](u 't')",
        },
        StripCase {
            label: "nested paren",
            input: "[x](u (t\x1b))",
            mode: Strip::KeepPairs,
            want: "[x](u (t))",
        },
        StripCase {
            label: "double esc paren",
            input: "[x](u\x1b\x1b)",
            mode: Strip::KeepPairs,
            want: "[x](u)",
        },
        StripCase {
            label: "paren then pair",
            input: "a\x1b)\x1b7",
            mode: Strip::KeepPairs,
            want: "a)\x1b7",
        },
        // Interrupted non-closer intermediates remain dropped (matching Markdown second-pass safety).
        StripCase {
            label: "open paren before csi",
            input: "b\x1b(\x1b[0mXYZ",
            mode: Strip::KeepPairs,
            want: "bXYZ",
        },
        StripCase {
            label: "open paren eof",
            input: "b\x1b(",
            mode: Strip::KeepPairs,
            want: "b",
        },
        // Complete ESC + intermediate + final sequences remain stripped; two-byte pairs stay intact.
        StripCase {
            label: "complete (B",
            input: "a\x1b(Bb",
            mode: Strip::KeepPairs,
            want: "ab",
        },
        StripCase {
            label: "complete )0",
            input: "a\x1b)0b",
            mode: Strip::KeepPairs,
            want: "ab",
        },
        StripCase {
            label: "complete )~",
            input: "a\x1b)~b",
            mode: Strip::KeepPairs,
            want: "ab",
        },
        StripCase {
            label: "complete dquote p",
            input: "a\x1b\"pb",
            mode: Strip::KeepPairs,
            want: "ab",
        },
        StripCase {
            label: "complete ) SP m",
            input: "[x](u\x1b) more",
            mode: Strip::KeepPairs,
            want: "[x](uore",
        },
    ];
    for case in cases {
        assert_strip_bytes(case.label, case.input, case.mode, case.want)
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
    let mut cross = Vec::<u8>::new();
    let mut p: Pending = Pending::None;
    strip_into([0xC2], &mut p, Strip::KeepPairs, &mut cross);
    strip_into(b"\x1b)\x9b", &mut p, Strip::KeepPairs, &mut cross);
    assert_pending_eq("cross-call c2 esc paren 9b", p, Pending::None);
    assert_bytes_eq("cross-call c2 esc paren 9b", cross.view_of(), b"\xc2)\x9b");

    // Cross the 24-byte find_link_closer threshold (scalar vs std.bytes.find_byte3) for all three
    // closers (span is run_len + 6, so 17 and 18 give 23 and 24) and absent runs (span is run_len),
    // with embedded C0 before and NUL/DEL after the closer.
    let run_lens: [usize; 7] = [17, 18, 22, 23, 24, 25, 40];
    for run_len in run_lens {
        for closer in LINK_CLOSERS {
            let mut input = Vec::<u8>::with_capacity(run_len + 12);
            input.push_bytes(b"A\x1b\t");
            push_repeated(&mut input, b' ', run_len);
            input.push_byte(closer);
            input.push_bytes(b"\x00!\x7f\n\x18Z");
            assert_strip_both_modes(
                &format!("long inter len={} closer={}", run_len, closer),
                input.view_of(),
            )
        }
        let mut absent = Vec::<u8>::with_capacity(run_len + 4);
        absent.push_bytes(b"A\x1b");
        push_repeated(&mut absent, b' ', run_len);
        assert_strip_both_modes(
            &format!("long inter absent len={}", run_len),
            absent.view_of(),
        )
    }

    // Private helper clamps out-of-range upper bounds and reversed ranges.
    assert_eq_v(
        "find_link_closer clamp",
        find_link_closer(bytes_of("a"), 0, 99),
        1,
    );
    assert_eq_v(
        "find_link_closer reversed",
        find_link_closer(bytes_of("a)b"), 2, 1),
        1,
    )
}

/// control strings abort on CAN, SUB, stray ESC, and non-ST C1 controls
#[test]
fn control_strings_abort_on_can_sub_stray_esc_and_non_st_c1_controls() {
    // OSC aborted by CSI keeps visible text after the CSI instead of swallowing it.
    assert_eq_v(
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
    let mut dst = Vec::<u8>::new();
    let mut p: Pending = Pending::None;
    strip_into("\x1b]0;t", &mut p, Strip::All, &mut dst);
    assert_pending_eq("carried osc open", p, Pending::Osc);
    strip_into("\x1b[31mred\x1b[0m", &mut p, Strip::All, &mut dst);
    assert_pending_eq("carried osc aborted", p, Pending::None);
    assert_bytes_eq("carried osc text", dst.view_of(), b"red");

    // Trailing stray ESC at line end clears Pending and is stripped without swallowing next line.
    dst.clear();
    strip_into("\x1b]0;t\x1b", &mut p, Strip::All, &mut dst);
    assert_pending_eq("trailing esc clears", p, Pending::None);
    strip_into("ok", &mut p, Strip::All, &mut dst);
    assert_pending_eq("after trailing esc", p, Pending::None);
    assert_bytes_eq("after trailing esc text", dst.view_of(), b"ok");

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
        let mut s = Vec::<u8>::new();
        s.push_bytes(b"\x1b]");
        s.push_bytes(b"\x19\xc2\x7f\x19\xc2\xa0\xc2\xa9\x19\x07END");
        push_repeated(&mut s, b'q', pad);
        assert_strip_both_modes(&format!("multi fp osc pad={}", pad), s.view_of());
        assert_eq_v(
            format!("multi fp seq_end pad={}", pad),
            sequence_end(s.view_of(), 0),
            12,
        )
    }

    // Direct string_end check at EOF and on a C1 ST terminator.
    let mut sp: Pending = Pending::Osc;
    assert_eq_v("string_end at eof", string_end(b"abc", 3, &mut sp), 3);
    assert_pending_eq("string_end stays osc", sp, Pending::Osc);
    assert_eq_v(
        "string_end c1 st",
        string_end(b"x\x19\xc2\xa9\xc2\x9cY", 0, &mut sp),
        6,
    );
    assert_pending_eq("string_end cleared", sp, Pending::None)
}

/// CSI and ESC sequences ignore NUL and DEL, keep executed C0, and abort on CAN or SUB
#[test]
fn csi_and_esc_sequences_ignore_nul_and_del_keep_executed_c0_and_abort_on_can_or_sub() {
    let csi_nul: &[u8] = b"A\x1b[3\x001mB";
    assert_strip_bytes("csi nul all", csi_nul, Strip::All, "AB");
    assert_strip_bytes("csi nul keep", csi_nul, Strip::KeepPairs, "AB");

    let csi_del: &[u8] = b"A\x1b[3\x7f1mX";
    assert_eq_v("csi del end", sequence_end(csi_del, 1), 7);
    assert_strip_bytes("csi del all", csi_del, Strip::All, "AX");
    assert_strip_bytes("csi del keep", csi_del, Strip::KeepPairs, "AX");

    let csi_bs: &[u8] = b"A\x1b[31\x08mB";
    assert_eq_v("csi bs end", sequence_end(csi_bs, 1), 7);
    assert_strip_bytes("csi bs all", csi_bs, Strip::All, "A\x08B");

    let esc_cr: &[u8] = b"A\x1b(\rBX";
    assert_eq_v("esc cr end", sequence_end(esc_cr, 1), 5);
    assert_strip_bytes("esc cr all", esc_cr, Strip::All, "A\rX");
    assert_strip_bytes("esc cr keep", esc_cr, Strip::KeepPairs, "A\rX");

    let cases: [StripCase; 24] = [
        StripCase {
            label: "csi tab",
            input: "a\x1b[1\tmb",
            mode: Strip::All,
            want: "a\tb",
        },
        StripCase {
            label: "csi lf",
            input: "a\x1b[31\nmX",
            mode: Strip::All,
            want: "a\nX",
        },
        // CAN (0x18) and SUB (0x1A) abort CSI and ESC-intermediate cleanly.
        StripCase {
            label: "csi can",
            input: "a\x1b[31\x18mb",
            mode: Strip::All,
            want: "amb",
        },
        StripCase {
            label: "csi sub",
            input: "a\x1b[31\x1Amb",
            mode: Strip::All,
            want: "amb",
        },
        StripCase {
            label: "inter can",
            input: "a\x1b(\x18Bb",
            mode: Strip::All,
            want: "aBb",
        },
        StripCase {
            label: "inter sub",
            input: "a\x1b(\x1ABb",
            mode: Strip::All,
            want: "aBb",
        },
        // KeepPairs retains link-closing delimiters on CAN/SUB-cancelled intermediate runs.
        StripCase {
            label: "keep paren can",
            input: "[x](u\x1b)\x18",
            mode: Strip::KeepPairs,
            want: "[x](u)",
        },
        StripCase {
            label: "keep paren sub",
            input: "[x](u\x1b)\x1a",
            mode: Strip::KeepPairs,
            want: "[x](u)",
        },
        StripCase {
            label: "keep dquote can",
            input: "[x](u\x1b\"\x18",
            mode: Strip::KeepPairs,
            want: "[x](u\"",
        },
        StripCase {
            label: "keep squote sub",
            input: "[x](u\x1b'\x1a",
            mode: Strip::KeepPairs,
            want: "[x](u'",
        },
        StripCase {
            label: "all paren can",
            input: "[x](u\x1b)\x18",
            mode: Strip::All,
            want: "[x](u",
        },
        StripCase {
            label: "keep tab paren can",
            input: "[x](u\x1b \t)\x18",
            mode: Strip::KeepPairs,
            want: "[x](u\t)",
        },
        // A second ESC ends the interrupted CSI before that ESC so the next CSI still strips.
        StripCase {
            label: "csi interrupted by esc",
            input: "a\x1b[31\x1b[0mb",
            mode: Strip::All,
            want: "ab",
        },
        // C0/DEL immediately after ESC precedes introducer dispatch (CSI/OSC/DCS) per VT500;
        // executed C0 in ESC state is preserved, while control-string bodies stay stripped.
        StripCase {
            label: "esc lf csi all",
            input: "a\x1b\n[31mX",
            mode: Strip::All,
            want: "a\nX",
        },
        StripCase {
            label: "esc lf csi keep",
            input: "a\x1b\n[31mX",
            mode: Strip::KeepPairs,
            want: "a\nX",
        },
        StripCase {
            label: "esc del osc",
            input: "a\x1b\x7f]0;t\x07X",
            mode: Strip::All,
            want: "aX",
        },
        StripCase {
            label: "osc body cr",
            input: "a\x1b]0;t\rb\x07X",
            mode: Strip::All,
            want: "aX",
        },
        StripCase {
            label: "esc cr dcs",
            input: "a\x1b\rPbody\x1b\\X",
            mode: Strip::All,
            want: "a\rX",
        },
        StripCase {
            label: "esc lf 7 keep",
            input: "a\x1b\n7X",
            mode: Strip::KeepPairs,
            want: "a\nX",
        },
        StripCase {
            label: "esc nul 7 keep",
            input: "a\x1b\x007X",
            mode: Strip::KeepPairs,
            want: "aX",
        },
        StripCase {
            label: "esc del 7 keep",
            input: "a\x1b\x7f7X",
            mode: Strip::KeepPairs,
            want: "aX",
        },
        StripCase {
            label: "esc lf can",
            input: "a\x1b\n\x18X",
            mode: Strip::All,
            want: "a\nX",
        },
        StripCase {
            label: "esc lf eof",
            input: "a\x1b\n",
            mode: Strip::All,
            want: "a\n",
        },
        StripCase {
            label: "esc nul eof",
            input: "a\x1b\x00",
            mode: Strip::All,
            want: "a",
        },
    ];
    for case in cases {
        assert_strip_bytes(case.label, case.input, case.mode, case.want)
    }
}

/// exhaustive 256-byte sweeps match independent oracle across ESC, CSI, intermediate, and string states
#[test]
fn exhaustive_256_byte_sweeps_match_independent_oracle_across_esc_csi_intermediate_and_string_states()
 {
    let mut staged = Vec::<u8>::with_capacity(300);
    staged.push_bytes(b"\x1b[0m\x1bXmZ");
    push_distinct_plain(&mut staged, 280, 0);

    for raw in 0..256 {
        let byte = raw.to_u8();
        let esc_seq: [u8; 4] = [0x1B, byte, b'm', b'Z'];
        assert_eq_v(
            format!("esc seq_end {}", raw),
            sequence_end(esc_seq, 0),
            oracle_sequence_end(esc_seq, 0),
        );
        assert_strip_both_modes(&format!("esc {}", raw), esc_seq);

        let csi_seq: [u8; 6] = [0x1B, b'[', b'3', byte, b'm', b'Z'];
        assert_eq_v(
            format!("csi seq_end {}", raw),
            sequence_end(csi_seq, 0),
            oracle_sequence_end(csi_seq, 0),
        );
        assert_strip_both_modes(&format!("csi {}", raw), csi_seq);

        let inter_open: [u8; 5] = [0x1B, b'(', byte, b'B', b'Z'];
        assert_eq_v(
            format!("inter( seq_end {}", raw),
            sequence_end(inter_open, 0),
            oracle_sequence_end(inter_open, 0),
        );
        assert_strip_both_modes(&format!("inter( {}", raw), inter_open);

        let inter_close: [u8; 5] = [0x1B, b')', byte, b'B', b'Z'];
        assert_eq_v(
            format!("inter) seq_end {}", raw),
            sequence_end(inter_close, 0),
            oracle_sequence_end(inter_close, 0),
        );
        assert_strip_both_modes(&format!("inter) {}", raw), inter_close);

        let osc_seq: [u8; 7] = [0x1B, b']', b'a', byte, b'b', 0x07, b'Z'];
        assert_eq_v(
            format!("osc seq_end {}", raw),
            sequence_end(osc_seq, 0),
            oracle_sequence_end(osc_seq, 0),
        );
        assert_strip_both_modes(&format!("osc {}", raw), osc_seq);

        let dcs_seq: [u8; 8] = [0x1B, b'P', b'a', byte, b'b', 0x1B, b'\\', b'Z'];
        assert_eq_v(
            format!("dcs seq_end {}", raw),
            sequence_end(dcs_seq, 0),
            oracle_sequence_end(dcs_seq, 0),
        );
        assert_strip_both_modes(&format!("dcs {}", raw), dcs_seq);

        // Same ESC + byte inside strip_into_staged's inline ESC loop (index 5 is right after ESC).
        staged.set(5, byte);
        assert_strip_both_modes(&format!("staged esc {}", raw), staged.view_of())
    }

    // Staged inline ESC + intermediate (0x20..=0x2F) + representative third byte.
    let thirds: [u8; 16] = [
        0x00, 0x08, 0x18, 0x19, 0x1A, 0x1B, 0x1F, 0x20, b')', b'"', b'\'', 0x2F, 0x30, 0x7E, 0x7F,
        0x80,
    ];
    for inter in 0x20..=0x2F {
        staged.set(5, inter.to_u8());
        for third in thirds {
            staged.set(6, third);
            assert_strip_both_modes(
                &format!("staged inter={} third={}", inter, third),
                staged.view_of(),
            )
        }
    }
}

/// sequence_end matches independent oracle and sequence_end_slow across SIMD control-string lanes
#[test]
fn sequence_end_matches_independent_oracle_and_sequence_end_slow_across_simd_control_string_lanes()
{
    // Long OSC and DCS/SOS/PM/APC bodies with 0x19, 0xC2 0xA9, BEL, SUB, ESC \, and C1 ST placed
    // across every offset 0..=80 (covering 16- and 32-byte SIMD boundaries).
    for intro in STRING_INTRODUCERS {
        for length in 0..=80 {
            let mut s = Vec::<u8>::with_capacity(length + 10);
            s.push_byte(0x1B);
            s.push_byte(intro);
            let body_n = if length >= 2 { length - 2 } else { length };
            for j in 0..body_n {
                s.push_byte(if j % 17 == 0 { 0x19 } else { b'z' })
            }
            if length >= 2 {
                s.push_bytes(b"\xc2\xa9")
            }
            s.push_bytes(b"\x1b\\END");
            let sv = s.view_of();
            let e_st = sequence_end(sv, 0);
            assert_eq_v(
                format!("st end intro={} len={}", intro, length),
                e_st,
                length + 4,
            );
            assert_eq_v(
                format!("st slow intro={} len={}", intro, length),
                sequence_end_slow(sv, 0),
                length + 4,
            );
            assert_bytes_eq(
                &format!("st tail intro={} len={}", intro, length),
                &sv[e_st..sv.len()],
                b"END",
            );
            assert_strip_both_modes(&format!("st strip intro={} len={}", intro, length), sv);

            let mut c1 = Vec::<u8>::with_capacity(length + 10);
            c1.push_bytes(&sv[0..length + 2]);
            c1.push_bytes(b"\xc2\x9cEND");
            let c1v = c1.view_of();
            let e_c1 = sequence_end(c1v, 0);
            assert_eq_v(
                format!("c1 end intro={} len={}", intro, length),
                e_c1,
                length + 4,
            );
            assert_eq_v(
                format!("c1 slow intro={} len={}", intro, length),
                sequence_end_slow(c1v, 0),
                length + 4,
            );
            assert_bytes_eq(
                &format!("c1 tail intro={} len={}", intro, length),
                &c1v[e_c1..c1v.len()],
                b"END",
            );
            assert_strip_both_modes(&format!("c1 strip intro={} len={}", intro, length), c1v);

            // BEL terminates only OSC (']'), not DCS/SOS/PM/APC.
            let mut bel = Vec::<u8>::with_capacity(length + 12);
            bel.push_bytes(&sv[0..length + 2]);
            bel.push_bytes(b"\x07MID\x1aEND");
            let bv = bel.view_of();
            let want_bel = if intro == b']' {
                length + 3
            } else {
                length + 7
            };
            let e_bel = sequence_end(bv, 0);
            assert_eq_v(
                format!("bel end intro={} len={}", intro, length),
                e_bel,
                want_bel,
            );
            assert_eq_v(
                format!("bel slow intro={} len={}", intro, length),
                sequence_end_slow(bv, 0),
                want_bel,
            );
            let want_tail: &[u8] = if intro == b']' {
                &b"MID\x1aEND"[..]
            } else {
                &b"END"[..]
            };
            assert_bytes_eq(
                &format!("bel tail intro={} len={}", intro, length),
                &bv[e_bel..bv.len()],
                want_tail,
            );
            assert_strip_both_modes(&format!("bel strip intro={} len={}", intro, length), bv)
        }
    }

    let samples: [SequenceCase; 8] = [
        SequenceCase {
            label: "csi sgr",
            input: "\x1b[31;1mhi",
            want: 7,
        },
        SequenceCase {
            label: "csi bs",
            input: "\x1b[31\x08mhi",
            want: 6,
        },
        SequenceCase {
            label: "csi can",
            input: "\x1b[31\x18hi",
            want: 5,
        },
        SequenceCase {
            label: "csi trunc",
            input: "\x1b[31",
            want: 4,
        },
        SequenceCase {
            label: "esc pair",
            input: "\x1b7x",
            want: 2,
        },
        SequenceCase {
            label: "esc inter",
            input: "\x1b)0x",
            want: 3,
        },
        SequenceCase {
            label: "lone esc",
            input: "\x1b",
            want: 1,
        },
        SequenceCase {
            label: "plain",
            input: "plain",
            want: 0,
        },
    ];
    for sample in samples {
        let bv: &[u8] = bytes_of(&sample.input);
        assert_eq_v(
            format!("sample {}", sample.label),
            sequence_end(bv, 0),
            sample.want,
        );
        assert_eq_v(
            format!("sample oracle {}", sample.label),
            oracle_sequence_end(bv, 0),
            sample.want,
        );
        if is_control(bv, 0) {
            assert_eq_v(
                format!("sample slow {}", sample.label),
                sequence_end_slow(bv, 0),
                sample.want,
            )
        }
    }
    let c1_csi: &[u8] = b"\xc2\x9b31mx";
    assert!(is_control(c1_csi, 0));
    assert_eq_v("c1 csi fast", sequence_end(c1_csi, 0), 5);
    assert_eq_v("c1 csi slow", sequence_end_slow(c1_csi, 0), 5);
    let c1_plain: &[u8] = b"\xc2\xa9x";
    assert!(!is_control(c1_plain, 0));
    assert_eq_v("c1 plain", sequence_end(c1_plain, 0), 0)
}

/// strip_into matches independent oracle across distinct-byte tiny, line, and staged lengths
#[test]
fn strip_into_matches_independent_oracle_across_distinct_byte_tiny_line_and_staged_lengths() {
    // Distinct bytes across 0..=33 exercise every branch of push_tiny (16+16, 16, 8, 4, 2, 1) both
    // for plain inputs and for strip_into_tiny's committed scratch tail.
    for length in 0..=33 {
        let plain = build_distinct_plain(length);
        assert_strip_bytes(
            &format!("plain tiny len={}", length),
            plain.view_of(),
            Strip::All,
            plain.view_of(),
        );
        let mut with_ctrl = Vec::<u8>::with_capacity(length + 4);
        with_ctrl.push_bytes(b"\x1b[0m");
        with_ctrl.push_bytes(plain.view_of());
        assert_strip_bytes(
            &format!("ctrl tiny len={}", length),
            with_ctrl.view_of(),
            Strip::All,
            plain.view_of(),
        )
    }

    // Length sweep 0..=300 placing controls, stray 0xC2, C1 CSI, and non-C1 0xC2 0xA9 across
    // tiny (<= 64), line (65..=256), and staged (> 256) cuts with distinct background bytes.
    let mut raw = build_distinct_plain(304);
    for n in 0..=300 {
        assert_strip_both_modes(&format!("plain n={}", n), &raw.view_of()[0..n]);
        let step: usize = if n <= 72 || (248..=264).contains(&n) {
            1
        } else {
            7
        };
        let mut at: usize = 0;
        while at < n {
            raw.set(at, 0x1B);
            if at + 3 < n {
                raw.set(at + 1, b'[');
                raw.set(at + 2, b'3');
                raw.set(at + 3, b'm')
            }
            if at > 0 && (at & 1) == 1 {
                raw.set(at - 1, 0xC2)
            }
            assert_strip_both_modes(&format!("esc n={} at={}", n, at), &raw.view_of()[0..n]);
            raw.set(at, 0xC2);
            if at + 1 < n {
                raw.set(at + 1, if (at & 2) == 0 { 0x9B } else { 0xA9 })
            }
            assert_strip_both_modes(&format!("c2 n={} at={}", n, at), &raw.view_of()[0..n]);
            if at > 0 {
                raw.set(at - 1, distinct_plain_byte(at - 1))
            }
            raw.set(at, distinct_plain_byte(at));
            if at + 1 < n {
                raw.set(at + 1, distinct_plain_byte(at + 1))
            }
            if at + 2 < n {
                raw.set(at + 2, distinct_plain_byte(at + 2))
            }
            if at + 3 < n {
                raw.set(at + 3, distinct_plain_byte(at + 3))
            }
            at += step
        }
    }
}

/// staged path handles CSI SIMD peel, long CSI, inline strings, lane-31 C2, and flush boundaries
#[test]
fn staged_path_handles_csi_simd_peel_long_csi_inline_strings_lane_31_c2_and_flush_boundaries() {
    // 0xC2 0xC2 0x9B and 0xC2 0xC2 0x1B straddling a 32-byte boundary in line and staged buffers.
    let mut s32 = Vec::<u8>::new();
    s32.resize(30, b'x');
    s32.push_bytes(b"\xc2\xc2\x9b31mZ");
    s32.resize(120, b'y');
    assert_strip_both_modes("line c2 c2 9b", s32.view_of());
    s32.resize(320, b'z');
    assert_strip_both_modes("staged c2 c2 9b", s32.view_of());
    let mut s32_esc = Vec::<u8>::new();
    s32_esc.resize(30, b'x');
    s32_esc.push_bytes(b"\xc2\xc2\x1b[31mZ");
    s32_esc.resize(320, b'z');
    assert_strip_both_modes("staged c2 c2 esc", s32_esc.view_of());

    // Expanding stray-0xC2 runs (300 bytes in -> 500 bytes out in KeepPairs).
    let mut expanding = Vec::<u8>::with_capacity(300);
    for _ in 0..100 {
        expanding.push_bytes(b"\xc2\x1b7")
    }
    let mut exp_out = Vec::<u8>::new();
    let mut p: Pending = Pending::None;
    strip_into(expanding.view_of(), &mut p, Strip::KeepPairs, &mut exp_out);
    assert_pending_eq("expanding", p, Pending::None);
    assert_eq_v("expanding len", exp_out.len(), 500);
    assert_strip_both_modes("expanding oracle", expanding.view_of());

    // ctrl == 0 lane-31 stray 0xC2 followed by ESC CSI, C1 CSI, and ESC 7 (slow path in KeepPairs).
    let mut c2_edge = Vec::<u8>::new();
    c2_edge.push_bytes(b"\x1b[m\xc2\xa9");
    push_distinct_plain(&mut c2_edge, 29, 0);
    c2_edge.push_bytes(b"\xc2\x1b[0m\xc2\xa9");
    push_distinct_plain(&mut c2_edge, 29, 30);
    c2_edge.push_bytes(b"\xc2\xc2\x9b31m\xc2\xa9");
    push_distinct_plain(&mut c2_edge, 29, 60);
    c2_edge.push_bytes(b"\xc2\x1b7Z");
    push_distinct_plain(&mut c2_edge, 260, 90);
    assert_strip_both_modes("lane-31 c2 edge", c2_edge.view_of());

    // Lane-0 C1 control (tz == 0) in strip_into_staged's 0xC2-resolved branch, with both non-empty
    // (lead == 32) and empty (lead == 0) staging buffers and both plain and 0xC2 at lane 31.
    // Guards against wrapping `tz - 1` into bit 31 of the 0xC2 mask and emitting a spurious U+FFFD.
    let tz0_leads: [usize; 2] = [32, 0];
    let tz0_lane31: [u8; 2] = [b'K', 0xC2];
    for lead in tz0_leads {
        for lane31 in tz0_lane31 {
            let mut tz0 = Vec::<u8>::with_capacity(lead + 310);
            tz0.push_bytes(b"\x1b[0m");
            push_distinct_plain(&mut tz0, lead, 0);
            tz0.push_bytes(b"\xc2\x9b31m");
            push_distinct_plain(&mut tz0, 26, 40);
            tz0.push_byte(lane31);
            tz0.push_byte(if lane31 == 0xC2 { 0xA9 } else { b'L' });
            push_distinct_plain(&mut tz0, 260, 80);
            let view = tz0.view_of();
            assert_strip_both_modes(
                &format!("staged tz0 c1 lead={} lane31={}", lead, lane31),
                view,
            );
            for mode in ALL_MODES {
                let mut got = Vec::<u8>::new();
                let mut from_general = Vec::<u8>::new();
                let mut gp: Pending = Pending::None;
                let mut sp: Pending = Pending::None;
                strip_into(view, &mut gp, mode, &mut got);
                strip_into_general(
                    view,
                    0,
                    &mut sp,
                    matches!(mode, Strip::KeepPairs),
                    &mut from_general,
                );
                let tag = format!(
                    "staged tz0 c1 vs general lead={} lane31={} mode={}",
                    lead,
                    lane31,
                    mode_name(mode)
                );
                assert_pending_eq(&tag, gp, sp);
                assert_bytes_eq(&tag, got.view_of(), from_general.view_of())
            }
        }
    }

    // Dense SGR inner loop breaking at a non-ESC 0xC2 candidate (both 0xC2 0xA9 and 0xC2 0x9B).
    let mut dense = Vec::<u8>::new();
    dense.push_bytes(b"\x1b[1m");
    for _ in 0..30 {
        dense.push_bytes(b"\x1b[31mA\xc2\xa9B\x1b[0mC\xc2\x9b32mD\xc2\x1b)x\x1b7E")
    }
    assert!(dense.len() > 256);
    assert_strip_both_modes("dense sgr", dense.view_of());

    // CSI SIMD peel (0..=4 scalar, 5..=36 u8x32) and try_csi_end_long (>= 37, multi-chunk + tail).
    let param_lens: [usize; 29] = [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 16, 17, 25, 33, 34, 35, 36, 37, 38, 39, 40, 41, 49, 57, 68,
        69, 70, 100, 105,
    ];
    let ends: [u8; 10] = [b'@', b'm', b'~', 0x00, 0x08, 0x1F, 0x7F, 0x18, 0x1A, 0x80];
    for plen in param_lens {
        for term in ends {
            let mut b = Vec::<u8>::with_capacity(plen + 300);
            b.push_bytes(b"head\x1b[0m\x1b[");
            for k in 0..plen {
                b.push_byte(if k % 2 == 0 { 0x20 } else { 0x3F })
            }
            b.push_byte(term);
            b.push_byte(b'm');
            push_distinct_plain(&mut b, 280, plen);
            assert_strip_both_modes(
                &format!("csi peel plen={} term={}", plen, term),
                b.view_of(),
            )
        }
        // Also via the C2-resolved branch in strip_into_staged with a preceding stray 0xC2.
        let mut b2 = Vec::<u8>::with_capacity(plen + 300);
        b2.push_bytes(b"\x1b[0m\xc2\xa9\xc2\x1b[");
        push_repeated(&mut b2, b'2', plen);
        b2.push_byte(if (plen & 1) == 0 { b'm' } else { 0x18 });
        b2.push_byte(0x9B);
        push_distinct_plain(&mut b2, 280, 3);
        assert_strip_both_modes(&format!("csi c2-branch plen={}", plen), b2.view_of())
    }
    // Truncated long CSI reaching EOF inside try_csi_end_long.
    let mut trunc_csi = Vec::<u8>::with_capacity(320);
    push_distinct_plain(&mut trunc_csi, 200, 0);
    trunc_csi.push_bytes(b"\x1b[0m\x1b[");
    push_repeated(&mut trunc_csi, b'1', 100);
    assert_strip_both_modes("staged trunc long csi", trunc_csi.view_of());

    // scan_str_inline for all 5 introducers across 32-byte SIMD boundaries and terminators.
    let str_lens: [usize; 8] = [0, 1, 30, 31, 32, 33, 64, 70];
    for intro in STRING_INTRODUCERS {
        for slen in str_lens {
            for kind in 0..5 {
                let mut b = Vec::<u8>::with_capacity(slen + 320);
                b.push_bytes(b"\x1b[0m\x1b");
                b.push_byte(intro);
                push_repeated(&mut b, b's', slen);
                match kind {
                    0 => b.push_bytes(b"\x07MID\x1b\\"),
                    1 => b.push_bytes(b"\x1b\\"),
                    2 => b.push_bytes(b"\xc2\x9c"),
                    3 => b.push_bytes(b"\x19\xc2\xa9\x18"),
                    _ => {}
                }
                push_distinct_plain(&mut b, 280, slen);
                assert_strip_both_modes(
                    &format!("inline str intro={} len={} kind={}", intro, slen, kind),
                    b.view_of(),
                )
            }
        }
    }

    // 128-byte plain copy loop with distinct bytes and ESC/C1 hits in each of the 4 32-byte lanes.
    for lane in 0..4 {
        let mut b = Vec::<u8>::with_capacity(500);
        b.push_bytes(b"\x1b[0m");
        push_distinct_plain(&mut b, 420, 0);
        let pos = 4 + 32 + lane * 32 + 11;
        b.set(pos, 0x1B);
        b.set(pos + 1, b'7');
        assert_strip_both_modes(&format!("staged 128b esc lane={}", lane), b.view_of());
        b.set(pos, 0xC2);
        b.set(pos + 1, 0x9B);
        b.set(pos + 2, b'm');
        assert_strip_both_modes(&format!("staged 128b c1 lane={}", lane), b.view_of())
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
        fb.push_bytes(b"\x1b[0m");
        push_distinct_plain(&mut fb, lead, 0);
        for _ in 0..16 {
            fb.push_bytes(b"\x1b7")
        }
        fb.push_bytes(b"\xc2\x1b[33m");
        push_distinct_plain(&mut fb, 220, lead);
        assert_strip_both_modes(&format!("flush lead={}", lead), fb.view_of())
    }

    // Align wpos to 96 via three 32-byte plain chunks and a full 32-byte chunk of empty-output
    // CSI sequences so the next 32-byte copy plus 128-byte loop hits wpos == STAGE_PLAIN_LIMIT
    // with 128 clean bytes ahead and fills the staging buffer to STAGE_CAPACITY before flushing.
    let mut full_stage = Vec::<u8>::with_capacity(STAGE_CAPACITY + 256);
    full_stage.push_bytes(b"\x1b[0m");
    push_distinct_plain(&mut full_stage, 96, 0);
    for _ in 0..8 {
        full_stage.push_bytes(b"\x1b[0m")
    }
    push_distinct_plain(&mut full_stage, STAGE_PLAIN_LIMIT + 160, 96);
    assert_strip_both_modes("stage plain limit full 128b copy", full_stage.view_of());

    // Multi-flush buffer and mixed inline ESC/intermediate/OSC/DCS/APC near STAGE_FLUSH.
    let mut flush_b = Vec::<u8>::new();
    flush_b.push_bytes(b"\x1b[0m");
    push_distinct_plain(&mut flush_b, STAGE_FLUSH - 2, 0);
    flush_b.push_bytes(b"\xc2\x1b[33m");
    push_distinct_plain(&mut flush_b, 2210, 100);
    assert_strip_both_modes("multi flush", flush_b.view_of());

    let near_flush = STAGE_FLUSH - 6;
    let mut mixed = Vec::<u8>::with_capacity(2300);
    mixed.push_bytes(b"\x1b[0m");
    push_distinct_plain(&mut mixed, near_flush, 0);
    mixed.push_bytes(b"\x1b7\x1b8\x1b(B\x1b)\x1b[0m\x1b)\x18\x1b\x22\x1a\x1b'\x80\x1b(\x1b\x1b");
    mixed . push_bytes ( b"\x1b]8;;https://ex.io/abc\x07L\x1b]8;;\x1b\\\x1bP\x19\xc2\xa9\x07dcs\x1b\\\x1b_apc\xc2\x9c" ) ;
    push_distinct_plain(&mut mixed, 96, near_flush);
    assert_strip_both_modes("mixed near flush", mixed.view_of());

    // Unterminated OSC carried out of the staged path.
    let mut stg_osc = Vec::<u8>::new();
    stg_osc.push_bytes(b"\x1b[0mhello\x1b)keep)z\x1b]0;unterminated");
    stg_osc.resize(400, b'o');
    assert_strip_both_modes("staged open osc", stg_osc.view_of());
    let mut p_check: Pending = Pending::None;
    let mut tmp_out = Vec::<u8>::new();
    strip_into(
        stg_osc.view_of(),
        &mut p_check,
        Strip::KeepPairs,
        &mut tmp_out,
    );
    assert_pending_eq("staged open osc state", p_check, Pending::Osc)
}

/// strip_into large path handles 16 KiB plain-tile boundaries and all-C2 tiles
#[test]
fn strip_into_large_path_handles_16_kib_plain_tile_boundaries_and_all_c2_tiles() {
    // Exact LARGE_THRESHOLD vs LARGE_THRESHOLD + 1 with distinct plain bytes.
    for length in [LARGE_THRESHOLD, LARGE_THRESHOLD + 1, LARGE_SAMPLE_LEN] {
        let plain = build_distinct_plain(length);
        assert_strip_bytes(
            &format!("large plain len={}", length),
            plain.view_of(),
            Strip::All,
            plain.view_of(),
        )
    }

    // 0xC2 0xC2 0x9B straddling PLAIN_TILE inside a buffer above LARGE_THRESHOLD.
    let tile_buf_len = if PLAIN_TILE + 64 > LARGE_SAMPLE_LEN {
        PLAIN_TILE + 64
    } else {
        LARGE_SAMPLE_LEN
    };
    let mut big = Vec::<u8>::with_capacity(tile_buf_len);
    push_distinct_plain(&mut big, PLAIN_TILE - 2, 0);
    big.push_bytes(b"\xc2\xc2\x9b0m!");
    let rest = tile_buf_len - big.len();
    push_distinct_plain(&mut big, rest, PLAIN_TILE);
    assert_strip_both_modes("tile straddle c2 c2 9b", big.view_of());

    // Valid 0xC2 0xA9 and stray 0xC2 + ESC straddling PLAIN_TILE.
    let mut utf8_tile = Vec::<u8>::with_capacity(tile_buf_len);
    push_distinct_plain(&mut utf8_tile, PLAIN_TILE - 1, 0);
    utf8_tile.push_bytes(b"\xc2\xa9");
    let rest = tile_buf_len - utf8_tile.len();
    push_distinct_plain(&mut utf8_tile, rest, PLAIN_TILE);
    assert_strip_bytes(
        "tile straddle c2 a9",
        utf8_tile.view_of(),
        Strip::All,
        utf8_tile.view_of(),
    );

    let mut esc_tile = Vec::<u8>::with_capacity(tile_buf_len);
    push_distinct_plain(&mut esc_tile, PLAIN_TILE - 1, 0);
    esc_tile.push_bytes(b"\xc2\x1b[0m!");
    let rest = tile_buf_len - esc_tile.len();
    push_distinct_plain(&mut esc_tile, rest, PLAIN_TILE);
    assert_strip_both_modes("tile straddle c2 esc", esc_tile.view_of());

    // Entire first tile is 0xC2 bytes (triggers the hold-back-2 branch in strip_into_large).
    for kind in 0..3 {
        let mut tile_c2 = Vec::<u8>::with_capacity(tile_buf_len);
        push_repeated(&mut tile_c2, 0xC2, PLAIN_TILE);
        match kind {
            0 => tile_c2.push_bytes(b"\x9bm!"),
            1 => tile_c2.push_bytes(b"\x1b[m!"),
            _ => tile_c2.push_bytes(b"\xa9!"),
        }
        let rest = tile_buf_len - tile_c2.len();
        push_distinct_plain(&mut tile_c2, rest, 0);
        assert_strip_both_modes(
            &format!("all-c2 first tile kind={}", kind),
            tile_c2.view_of(),
        )
    }

    // All-0xC2 >32 KiB buffer ending with 0x9B m: last 0xC2 before C1 becomes U+FFFD.
    let mut all_c2 = Vec::<u8>::with_capacity(LARGE_THRESHOLD + 2);
    all_c2.resize(LARGE_THRESHOLD, 0xC2);
    all_c2.push_bytes(b"\x9bm");
    let mut c2_out = Vec::<u8>::new();
    let mut p: Pending = Pending::None;
    strip_into(all_c2.view_of(), &mut p, Strip::All, &mut c2_out);
    let cv = c2_out.view_of();
    assert_pending_eq("all-c2 32k", p, Pending::None);
    assert_eq_v("all-c2 32k len", cv.len(), LARGE_THRESHOLD + 1);
    assert_bytes_eq(
        "all-c2 32k tail",
        &cv[LARGE_THRESHOLD - 3..cv.len()],
        b"\xc2\xef\xbf\xbd",
    );

    // Unterminated DCS at the tail of a >32 KiB buffer, resumed by a continuation chunk.
    let mut lrg_dcs = Vec::<u8>::with_capacity(LARGE_SAMPLE_LEN + 40);
    lrg_dcs.push_bytes(b"\x1b[0m");
    lrg_dcs.resize(LARGE_SAMPLE_LEN, b'p');
    lrg_dcs.push_bytes(b"\x1bPunterminated_dcs_tail");
    assert_strip_both_modes("large open dcs", lrg_dcs.view_of());

    let mut cont = Vec::<u8>::new();
    cont.resize(40, b'd');
    cont.push_bytes(b"\x19\xc2\xa9\x07still_in_dcs\x1b\\AFTER");
    assert_strip_matches_oracle(
        "cont dcs",
        cont.view_of(),
        Pending::UntilSt,
        Strip::All,
        PrefixKind::Empty,
    );
    assert_strip_matches_oracle(
        "cont osc",
        cont.view_of(),
        Pending::Osc,
        Strip::All,
        PrefixKind::Empty,
    )
}

/// zero-allocation budget holds for scanning and pre-sized strip_into paths
#[test]
fn zero_allocation_budget_holds_for_scanning_and_pre_sized_strip_into_paths() {
    assert!(budget_is_control(b"\x1b[0m", 0));
    assert!(budget_is_control(b"a\xc2\x9b", 1));
    assert!(!budget_is_control(b"a\xc2\xa9", 1));
    assert!(!budget_is_control(b"", 0));

    // find_control across scalar, SWAR, u8x16, u8x32, 256-byte far, and find_control_c2 paths.
    assert_eq_v(
        "budget find scalar",
        budget_find_control(b"ab\x1bc", 0, 4),
        2,
    );
    assert_eq_v(
        "budget find swar",
        budget_find_control(b"0123456789\x1b", 0, 11),
        10,
    );
    assert_eq_v(
        "budget find u8x16",
        budget_find_control(b"0123456789abcdef\xc2\x9b", 0, 18),
        16,
    );
    let mut far = build_distinct_plain(400);
    assert_eq_v(
        "budget find u8x32",
        budget_find_control(far.view_of(), 0, 32),
        32,
    );
    far.set(350, 0x1B);
    assert_eq_v(
        "budget find far",
        budget_find_control(far.view_of(), 0, 400),
        350,
    );
    let mut latin = build_latin1_pairs(200);
    latin.set(191, 0x9B);
    assert_eq_v(
        "budget find c2",
        budget_find_control(latin.view_of(), 0, 200),
        190,
    );

    // sequence_end across plain, CSI, OSC, C1 DCS, and ESC-with-embedded-C0 slow path.
    assert_eq_v("budget seq plain", budget_sequence_end(b"hello", 0), 0);
    assert_eq_v(
        "budget seq csi",
        budget_sequence_end(b"\x1b[38;5;196mX", 0),
        11,
    );
    assert_eq_v(
        "budget seq osc",
        budget_sequence_end(b"\x1b]0;title\x07X", 0),
        10,
    );
    assert_eq_v(
        "budget seq c1 dcs",
        budget_sequence_end(b"\xc2\x90abc\xc2\x9cX", 0),
        7,
    );
    assert_eq_v("budget seq slow", budget_sequence_end(b"\x1b\n[31mX", 0), 6);

    // strip_into with pre-sized dst across empty, 1-byte, tiny, line, staged, large, pending,
    // trailing-0xC2 general, and expanding KeepPairs paths.
    let mut dst = Vec::<u8>::with_capacity(LARGE_THRESHOLD + 64);
    let mut p: Pending = Pending::None;
    budget_strip_into(b"", &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget empty p", p, Pending::None);
    assert_bytes_eq("budget empty", dst.view_of(), b"");

    budget_strip_into(b"Q", &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget one p", p, Pending::None);
    assert_bytes_eq("budget one", dst.view_of(), b"Q");

    dst.clear();
    budget_strip_into(b"hi\x1b[31m!\x1b[0m", &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget tiny p", p, Pending::None);
    assert_bytes_eq("budget tiny", dst.view_of(), b"hi!");

    dst.clear();
    budget_strip_into(b"\xc2\x1b7", &mut p, Strip::KeepPairs, &mut dst);
    assert_pending_eq("budget expand p", p, Pending::None);
    assert_bytes_eq("budget expand", dst.view_of(), b"\xef\xbf\xbd\x1b7");

    dst.clear();
    dst.push_byte(0xC2);
    budget_strip_into(b"\x1b[0m\x9bZ", &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget general p", p, Pending::None);
    assert_bytes_eq("budget general", dst.view_of(), b"\xef\xbf\xbd\x9bZ");

    let mut line = Vec::<u8>::with_capacity(120);
    line.push_bytes(b"\x1b[1m");
    push_repeated(&mut line, b'L', 100);
    line.push_bytes(b"\x1b[0m");
    dst.clear();
    budget_strip_into(line.view_of(), &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget line p", p, Pending::None);
    assert_bytes_eq("budget line", dst.view_of(), &line.view_of()[4..104]);

    let mut staged = Vec::<u8>::with_capacity(320);
    staged.push_bytes(b"\x1b[1m");
    push_repeated(&mut staged, b'S', 300);
    staged.push_bytes(b"\x1b]0;open");
    dst.clear();
    budget_strip_into(staged.view_of(), &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget staged p", p, Pending::Osc);
    assert_bytes_eq("budget staged", dst.view_of(), &staged.view_of()[4..304]);

    budget_strip_into(b"done\x07!", &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget pending p", p, Pending::None);
    assert_eq_v("budget pending len", dst.len(), 301);
    assert_bytes_eq(
        "budget pending prefix",
        &dst.view_of()[0..300],
        &staged.view_of()[4..304],
    );
    assert_eq_v("budget pending tail", dst.view_of()[300], b'!');

    let mut large = Vec::<u8>::with_capacity(LARGE_THRESHOLD + 16);
    push_repeated(&mut large, b'G', LARGE_THRESHOLD);
    large.push_bytes(b"\x1b[0m!");
    dst.clear();
    budget_strip_into(large.view_of(), &mut p, Strip::All, &mut dst);
    assert_pending_eq("budget large p", p, Pending::None);
    assert_eq_v("budget large len", dst.len(), LARGE_THRESHOLD + 1);
    assert_bytes_eq(
        "budget large body",
        &dst.view_of()[0..LARGE_THRESHOLD],
        &large.view_of()[0..LARGE_THRESHOLD],
    );
    assert_eq_v("budget large tail", dst.view_of()[LARGE_THRESHOLD], b'!')
}

// Seeded property tests
/// seeded biased-alphabet streams match independent oracle across all size tiers
#[test]
fn seeded_biased_alphabet_streams_match_independent_oracle_across_all_size_tiers() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        for size in SIZE_TIERS {
            let input = draw_biased_bytes(&mut t, size);
            let view = input.view_of();
            for mode in ALL_MODES {
                let mut out = Vec::<u8>::new();
                let mut want = Vec::<u8>::new();
                let mut p: Pending = Pending::None;
                let mut oracle = oracle_new(Pending::None, mode);
                strip_into(view, &mut p, mode, &mut out);
                oracle_strip_into(&mut oracle, view, &mut want);
                let tag = format!("tier={} mode={}", size, mode_name(mode));
                assert_pending_eq(&tag, p, oracle.pending);
                assert_bytes_eq(&tag, out.view_of(), want.view_of());
                assert_output_sanitized(&tag, out.view_of(), mode)
            }
            if size <= 257 {
                let initial = ALL_PENDING[t.pick(ALL_PENDING.len())];
                let prefix = ALL_PREFIXES[t.pick(ALL_PREFIXES.len())];
                let mode = ALL_MODES[t.pick(ALL_MODES.len())];
                assert_strip_matches_oracle(
                    &format!("tier-state={}", size),
                    view,
                    initial,
                    mode,
                    prefix,
                )
            }
        }

        // One buffer per seed crossing PLAIN_TILE and LARGE_THRESHOLD.
        let mut large = Vec::<u8>::with_capacity(LARGE_SAMPLE_LEN);
        let tile_pattern = draw_biased_bytes(&mut t, 512);
        while large.len() + tile_pattern.len() <= LARGE_SAMPLE_LEN {
            large.push_bytes(tile_pattern.view_of())
        }
        let tail = draw_biased_bytes(&mut t, LARGE_SAMPLE_LEN - large.len());
        large.push_bytes(tail.view_of());
        assert_strip_both_modes(&format!("tier={}", LARGE_SAMPLE_LEN), large.view_of())
    }
}

/// seeded structured sequences match oracle for scanning, partition, and every truncation cut
#[test]
fn seeded_structured_sequences_match_oracle_for_scanning_partition_and_every_truncation_cut() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        for trial in 0..SEEDED_STRUCTURED_TRIALS {
            let stream = draw_structured_stream(&mut t, 1, 14);
            let b = stream.view_of();
            let n = b.len();

            // Offset-by-offset agreement and strict progress on controls.
            for at in 0..=n {
                let want_ctrl = oracle_is_control_in(b, at, n);
                let got_ctrl = is_control(b, at);
                assert_eq_v(
                    format!("trial={} at={} is_control", trial, at),
                    got_ctrl,
                    want_ctrl,
                );
                let got_end = sequence_end(b, at);
                let want_end = oracle_sequence_end(b, at);
                assert_eq_v(
                    format!("trial={} at={} seq_end", trial, at),
                    got_end,
                    want_end,
                );
                if want_ctrl {
                    assert_msg(
                        got_end > at && got_end <= n,
                        format!("trial={} at={} progress end={} n={}", trial, at, got_end, n),
                    )
                } else {
                    assert_eq_v(
                        format!("trial={} at={} non-ctrl end", trial, at),
                        got_end,
                        at,
                    )
                }
            }

            // Partition walk with find_control + sequence_end matches oracle and terminates monotonically.
            let mut cursor: usize = 0;
            while cursor < n {
                let hit = find_control(b, cursor, n);
                assert_eq_v(
                    format!("trial={} cursor={} find", trial, cursor),
                    hit,
                    ref_find_control(b, cursor, n),
                );
                if hit == n {
                    break;
                }
                let next = sequence_end(b, hit);
                assert_msg(
                    next > hit,
                    format!("trial={} hit={} non-advancing", trial, hit),
                );
                cursor = next
            }

            // Every truncation cut matches the oracle and keeps single-call stripping idempotent.
            for cut in 0..=n {
                let prefix = &b[0..cut];
                assert_eq_v(
                    format!("trial={} cut={} find", trial, cut),
                    find_control(b, 0, cut),
                    ref_find_control(b, 0, cut),
                );
                for mode in ALL_MODES {
                    let mut out = Vec::<u8>::new();
                    let mut want = Vec::<u8>::new();
                    let mut p: Pending = Pending::None;
                    let mut oracle = oracle_new(Pending::None, mode);
                    strip_into(prefix, &mut p, mode, &mut out);
                    oracle_strip_into(&mut oracle, prefix, &mut want);
                    let tag = format!("trial={} cut={} mode={}", trial, cut, mode_name(mode));
                    assert_pending_eq(&tag, p, oracle.pending);
                    assert_bytes_eq(&tag, out.view_of(), want.view_of());
                    assert_output_sanitized(&tag, out.view_of(), mode);

                    let mut again = Vec::<u8>::new();
                    let mut p2: Pending = Pending::None;
                    strip_into(out.view_of(), &mut p2, mode, &mut again);
                    assert_pending_eq(&format!("{} idempotent", tag), p2, Pending::None);
                    assert_bytes_eq(
                        &format!("{} idempotent", tag),
                        again.view_of(),
                        out.view_of(),
                    )
                }
            }
        }
    }
}

/// seeded arbitrary and mutated byte streams preserve find_control and strip_into invariants
#[test]
fn seeded_arbitrary_and_mutated_byte_streams_preserve_find_control_and_strip_into_invariants() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        for trial in 0..SEEDED_MUTATION_TRIALS {
            let buf = if t.bool() {
                let length = t.uint_span(0, 600);
                let mut raw = Vec::<u8>::with_capacity(length);
                for _ in 0..length {
                    raw.push_byte(t.uint_span(0, 255).to_u8())
                }
                raw
            } else {
                let mut s = draw_structured_stream(&mut t, 2, 24);
                if !s.is_empty() {
                    let edits = t.uint_span(1, 8);
                    for _ in 0..edits {
                        let idx = t.pick(s.len());
                        let kind = ALL_MUTATIONS[t.pick(ALL_MUTATIONS.len())];
                        match kind {
                            MutationKind::ReplaceControl => {
                                s.set(idx, MUTATION_BYTES[t.pick(MUTATION_BYTES.len())])
                            }
                            MutationKind::FlipBits => {
                                let mask = t.uint_span(1, 255).to_u8();
                                s.set(idx, s.view_of()[idx] ^ mask)
                            }
                            MutationKind::OverwriteC2 => s.set(idx, 0xC2),
                        }
                    }
                }
                s
            };
            let b = buf.view_of();
            let n = b.len();
            for q in 0..8 {
                let from = t.uint_span(0, n + 4);
                let to = t.uint_span(0, n + 4);
                assert_eq_v(
                    format!("trial={} q={} find({},{})", trial, q, from, to),
                    find_control(b, from, to),
                    ref_find_control(b, from, to),
                );
                assert_eq_v(
                    format!("trial={} q={} seq({})", trial, q, from),
                    sequence_end(b, from),
                    oracle_sequence_end(b, from),
                )
            }
            assert_strip_both_modes(&format!("mut trial={} len={}", trial, n), b)
        }
    }
}

/// seeded multi-chunk splits match incremental oracle and preserve line-split invariance
#[test]
fn seeded_multi_chunk_splits_match_incremental_oracle_and_preserve_line_split_invariance() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        for trial in 0..SEEDED_CHUNK_TRIALS {
            // Arbitrary chunk cuts (including empty chunks and split ST/C1) match the incremental oracle.
            let stream = draw_structured_stream(&mut t, 4, 24);
            let b = stream.view_of();
            for mode in ALL_MODES {
                let mut got = Vec::<u8>::new();
                let mut want = Vec::<u8>::new();
                let mut p: Pending = Pending::None;
                let mut oracle = oracle_new(Pending::None, mode);
                let mut pos: usize = 0;
                let mut chunk_idx: usize = 0;
                while pos < b.len() {
                    let step = t.uint_span(0, 40);
                    let end = min(pos + step, b.len());
                    strip_into(&b[pos..end], &mut p, mode, &mut got);
                    oracle_strip_into(&mut oracle, &b[pos..end], &mut want);
                    let tag = format!(
                        "trial={} mode={} chunk={} [{},{})",
                        trial,
                        mode_name(mode),
                        chunk_idx,
                        pos,
                        end
                    );
                    assert_pending_eq(&tag, p, oracle.pending);
                    assert_bytes_eq(&tag, got.view_of(), want.view_of());
                    assert_output_sanitized(&tag, got.view_of(), mode);
                    pos = end;
                    chunk_idx += 1;
                    if step == 0 && chunk_idx > b.len() + 8 {
                        break;
                    }
                }
            }

            // Line-boundary splits that obey the line-oriented contract equal single-call strip_into.
            let lines = draw_line_safe_document(&mut t);
            let mut joined = Vec::<u8>::new();
            for line in &lines {
                joined.push_bytes(line.view_of())
            }
            for mode in ALL_MODES {
                let mut inc = Vec::<u8>::new();
                let mut whole = Vec::<u8>::new();
                let mut p_inc: Pending = Pending::None;
                let mut p_whole: Pending = Pending::None;
                for line in &lines {
                    strip_into(line.view_of(), &mut p_inc, mode, &mut inc)
                }
                strip_into(joined.view_of(), &mut p_whole, mode, &mut whole);
                let tag = format!("line-split trial={} mode={}", trial, mode_name(mode));
                assert_pending_eq(&tag, p_inc, p_whole);
                assert_bytes_eq(&tag, inc.view_of(), whole.view_of())
            }
        }
    }
}

impl std::fmt::Display for PrefixKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
