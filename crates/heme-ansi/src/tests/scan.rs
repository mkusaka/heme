//! `pkg/ansi/scan_tests.blood`.
use crate::*;

// Test types
#[derive(Clone, Copy, Debug)]
pub(crate) struct Oracle {
pub(crate) pending: Pending,
pub(crate) mode: Strip,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RunEnd {
BeforeControl,
AtEnd,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Step {
pub(crate) end: u64,
pub(crate) pending: Pending,
pub(crate) kind: ScanKind,
pub(crate) c0_limit: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PrefixKind {
Empty,
Ascii,
TrailingC2,
}
rt::shown_piece!(PrefixKind);
impl std::fmt::Display for PrefixKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
PrefixKind::Empty => f.write_str("PrefixKind.Empty"),
PrefixKind::Ascii => f.write_str("PrefixKind.Ascii"),
PrefixKind::TrailingC2 => f.write_str("PrefixKind.TrailingC2"),
}
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TokenKind {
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

#[derive(Clone, Copy, Debug)]
pub(crate) enum MutationKind {
ReplaceControl,
FlipBits,
OverwriteC2,
}

#[derive(Clone, Debug)]
pub(crate) struct StripCase {
pub(crate) label: Str,
pub(crate) input: Str,
pub(crate) mode: Strip,
pub(crate) want: Str,
}

#[derive(Clone, Debug)]
pub(crate) struct SequenceCase {
pub(crate) label: Str,
pub(crate) input: Str,
pub(crate) want: u64,
}

// Constants and fixture tables
pub(crate) const STAGE_CAPACITY: u64 = STAGE_FLUSH + 64;

/// Mirrors the hardcoded `n > 32768u64` cutoff in `strip_into_multi` (`scan.blood:1101`).
pub(crate) const LARGE_THRESHOLD: u64 = 32768;

pub(crate) const LARGE_SAMPLE_LEN: u64 = LARGE_THRESHOLD + 232;

/// Mirrors the hardcoded `wpos <= 1920u64` guard in `strip_into_staged` (`scan.blood:912`).
pub(crate) const STAGE_PLAIN_LIMIT: u64 = 1920;

pub(crate) const UTF8_REPLACEMENT: [u8; 3] = [0xEF, 0xBF, 0xBD];

pub(crate) const STRING_INTRODUCERS: [u8; 5] = [b']', b'P', b'X', b'^', b'_'];

pub(crate) const LINK_CLOSERS: [u8; 3] = [b')', b'"', b'\''];

pub(crate) const ALL_MODES: [Strip; 2] = [Strip::All, Strip::KeepPairs];

pub(crate) const ALL_PENDING: [Pending; 3] = [Pending::None, Pending::Osc, Pending::UntilSt];

pub(crate) const ALL_PREFIXES: [PrefixKind; 3] = [PrefixKind::Empty, PrefixKind::Ascii, PrefixKind::TrailingC2];

pub(crate) const ALL_TOKENS: [TokenKind; 11] = [TokenKind::Plain, TokenKind::Utf8, TokenKind::Latin1, TokenKind::StrayC2, TokenKind::Csi, TokenKind::C1Csi, TokenKind::EscPair, TokenKind::EscIntermediate, TokenKind::ControlString, TokenKind::C1Control, TokenKind::RawByte];

pub(crate) const ALL_MUTATIONS: [MutationKind; 3] = [MutationKind::ReplaceControl, MutationKind::FlipBits, MutationKind::OverwriteC2];

pub(crate) const BIASED_ALPHABET: [u8; 37] = [0x00, 0x07, 0x08, 0x0A, 0x18, 0x19, 0x1A, 0x1B, 0x1F, b' ', b'"', b'\'', b'(', b')', b'0', b'3', b'?', b'@', b'P', b'X', b'[', b'\\', b']', b'^', b'_', b'a', b'b', b'm', b'~', 0x7F, 0x80, 0x9B, 0x9C, 0x9D, 0x9F, 0xA9, 0xC2];

pub(crate) const MUTATION_BYTES: [u8; 12] = [0x00, 0x07, 0x0A, 0x18, 0x19, 0x1A, 0x1B, 0x7F, 0x80, 0x9B, 0x9C, 0xC2];

pub(crate) const SIZE_TIERS: [u64; 20] = [0, 1, 7, 8, 15, 16, 31, 32, 33, 63, 64, 65, 128, 255, 256, 257, 512, STAGE_FLUSH, STAGE_CAPACITY, 4096];

pub(crate) const SEEDED_STRUCTURED_TRIALS: u64 = 12;

pub(crate) const SEEDED_MUTATION_TRIALS: u64 = 24;

pub(crate) const SEEDED_CHUNK_TRIALS: u64 = 16;

// Zero-allocation budget wrappers
pub(crate) fn budget_is_control(b: &[u8], at: u64) -> bool {
let _budget = AllocBudget::new(0);
is_control(b, at)
}

pub(crate) fn budget_find_control(b: &[u8], from: u64, to: u64) -> u64 {
let _budget = AllocBudget::new(0);
find_control(b, from, to)
}

pub(crate) fn budget_sequence_end(b: &[u8], at: u64) -> u64 {
let _budget = AllocBudget::new(0);
sequence_end(b, at)
}

/// Zero-allocation precondition: `dst` must already hold spare capacity (`dst.cap() - dst.len()`)
/// for the emitted bytes (each guarded `0xC2` expands from 1 to 3 bytes), and at least `b.len()`
/// when `strip_into` enters the staged (`n > 256` with a control) or large (`n > 32768`) path,
/// both of which call `dst.reserve(b.len())`.
pub(crate) fn budget_strip_into(b: &[u8], pending: &mut Pending, mode: Strip, dst: &mut Bytes) {
let _budget = AllocBudget::new(0);
strip_into(b, pending, mode, dst);
}

// Fixture helpers
/// Maps `index` to a deterministic printable ASCII byte in `0x21..=0x7E` so lane swaps and
/// shifted copies cannot hide behind uniform fill bytes.
pub(crate) fn distinct_plain_byte(index: u64) -> u8 {
(0x21 + (index * 7) % 94) as u8
}

pub(crate) fn build_distinct_plain(length: u64) -> Bytes {
let mut out = Bytes::with_capacity(length as usize);
push_distinct_plain(&mut out, length, 0);
out
}

pub(crate) fn build_latin1_pairs(length: u64) -> Bytes {
let mut out = Bytes::with_capacity(length as usize);
for i in 0..length {
rt::push_byte(&mut out, if (i & 1) == 0 {
0xC2
} else {
0xA9
});
}
out
}

pub(crate) fn push_distinct_plain(out: &mut Bytes, count: u64, offset: u64) {
for i in 0..count {
rt::push_byte(out, distinct_plain_byte(offset + i));
}
}

pub(crate) fn push_repeated(out: &mut Bytes, byte: u8, count: u64) {
out.resize((out.len() as u64 + count) as usize, byte);
}

pub(crate) fn push_prefix(out: &mut Bytes, prefix: PrefixKind) {
match prefix {
PrefixKind::Empty => {},
PrefixKind::Ascii => rt::push_byte(out, b'A'),
PrefixKind::TrailingC2 => rt::push_byte(out, 0xC2),
}
}

pub(crate) fn pending_name(pending: Pending) -> Str {
match pending {
Pending::None => Str::lit("None"),
Pending::Osc => Str::lit("Osc"),
Pending::UntilSt => Str::lit("UntilSt"),
}
}

pub(crate) fn pending_eq(left: Pending, right: Pending) -> bool {
match left {
Pending::None => matches!(right, Pending::None),
Pending::Osc => matches!(right, Pending::Osc),
Pending::UntilSt => matches!(right, Pending::UntilSt),
}
}

pub(crate) fn mode_name(mode: Strip) -> Str {
match mode {
Strip::All => Str::lit("All"),
Strip::KeepPairs => Str::lit("KeepPairs"),
}
}

// Assertion helpers
/// Compares raw byte slices without lossy UTF-8 folding so invalid bytes and `U+FFFD` stay distinct.
pub(crate) fn assert_bytes_eq(label: &str, got: &[u8], want: &[u8]) {
if got == want {
return;
}
let limit = (got.len() as u64).min(want.len() as u64);
for i in 0..limit {
if got[i as usize] != want[i as usize] {
assert!(false, "{}", rt::text(&[&label, &": byte ", &i, &" got=", &got[i as usize], &" want=", &want[i as usize], &" (len got=", &(got.len() as u64), &" want=", &(want.len() as u64), &")"]));
}
}
assert!(false, "{}", rt::text(&[&label, &": len got=", &(got.len() as u64), &" want=", &(want.len() as u64)]));
}

pub(crate) fn assert_pending_eq(label: &str, got: Pending, want: Pending) {
if !pending_eq(got, want) {
assert!(false, "{}", rt::text(&[&label, &": pending got=", &pending_name(got), &" want=", &pending_name(want)]));
}
}

pub(crate) fn assert_strip_bytes(label: &str, input: &[u8], mode: Strip, want: &[u8]) {
let mut dst = Bytes::new();
let mut pending: Pending = Pending::None;
strip_into(input, &mut pending, mode, &mut dst);
assert_pending_eq(label, pending, Pending::None);
assert_bytes_eq(label, &dst, want);
}

pub(crate) fn assert_strip_matches_oracle(label: &str, input: &[u8], initial: Pending, mode: Strip, prefix: PrefixKind) {
let mut got = Bytes::new();
let mut want = Bytes::new();
push_prefix(&mut got, prefix);
push_prefix(&mut want, prefix);
let mut pending = initial;
let mut oracle = Oracle::new(initial, mode);
strip_into(input, &mut pending, mode, &mut got);
oracle.strip_into(input, &mut want);
let tag = rt::text(&[&label, &" [mode=", &mode_name(mode), &" init=", &pending_name(initial), &" prefix=", &prefix, &"]"]);
assert_pending_eq(&tag, pending, oracle.pending);
assert_bytes_eq(&tag, &got, &want);
}

pub(crate) fn assert_strip_both_modes(label: &str, input: &[u8]) {
for &mode in ALL_MODES.iter() {
assert_strip_matches_oracle(label, input, Pending::None, mode, PrefixKind::Empty);
}
}

/// Checks that `Strip.All` leaves no ESC or UTF-8 C1 control, and `Strip.KeepPairs` leaves only
/// complete two-byte `ESC` + non-introducer final (`0x30..=0x7E`) pairs.
pub(crate) fn assert_output_sanitized(label: &str, output: &[u8], mode: Strip) {
let n = output.len() as u64;
let mut at = ref_find_control(output, 0, n);
if matches!(mode, Strip::All) {
assert!(at == n, "{}", rt::text(&[&label, &": Strip.All left control at ", &at, &" of ", &n]));
return;
}
while at < n {
assert!(output[at as usize] == 0x1B, "{}", rt::text(&[&label, &": KeepPairs left C1 at ", &at]));
assert!(at + 1 < n, "{}", rt::text(&[&label, &": KeepPairs left trailing ESC at ", &at]));
let code = output[(at + 1) as usize];
assert!(code >= 0x30 && code <= 0x7E, "{}", rt::text(&[&label, &": KeepPairs bad final ", &code, &" at ", &at]));
assert!(code != b'[', "{}", rt::text(&[&label, &": KeepPairs left CSI at ", &at]));
assert!(matches!(oracle_string_state(code), Pending::None), "{}", rt::text(&[&label, &": KeepPairs left string introducer ", &code, &" at ", &at]));
at = ref_find_control(output, at + 2, n);
}
}

// Reference oracles and helpers
/// Plain scalar reference for `find_control`, matching its clamping and UTF-8 C1 boundary rules.
/// Referenced by the `// Reference:` marker in `pkg/ansi/scan.blood`.
pub(crate) fn ref_find_control(b: &[u8], from: u64, to: u64) -> u64 {
let end = to.min(b.len() as u64);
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

pub(crate) fn oracle_is_c1_trail(c: u8) -> bool {
c >= 0x80 && c <= 0x9F
}

pub(crate) fn oracle_is_control_in(b: &[u8], at: u64, end: u64) -> bool {
at < end && (b[at as usize] == 0x1B || (b[at as usize] == 0xC2 && at + 1 < end && oracle_is_c1_trail(b[(at + 1) as usize])))
}

pub(crate) fn oracle_is_cancel(c: u8) -> bool {
c == 0x18 || c == 0x1A
}

pub(crate) fn oracle_is_executed_c0(c: u8) -> bool {
c >= 0x01 && c <= 0x1F && c != 0x18 && c != 0x1A && c != 0x1B
}

pub(crate) fn oracle_is_embedded(c: u8) -> bool {
c == 0x00 || c == 0x7F || oracle_is_executed_c0(c)
}

pub(crate) fn oracle_is_link_closer(c: u8) -> bool {
for &closer in LINK_CLOSERS.iter() {
if c == closer {
return true;
}
}
false
}

pub(crate) fn oracle_string_state(code: u8) -> Pending {
match code {
b']' => Pending::Osc,
b'P' | b'X' | b'^' | b'_' => Pending::UntilSt,
_ => Pending::None,
}
}

pub(crate) fn oracle_string_end(b: &[u8], start: u64, initial: Pending) -> (u64, Pending) {
let n = b.len() as u64;
let mut i = start;
while i < n {
let c = b[i as usize];
if matches!(initial, Pending::Osc) && c == 0x07 {
return (i + 1, Pending::None);
}
if oracle_is_cancel(c) {
return (i + 1, Pending::None);
}
if c == 0x1B {
if i + 1 < n && b[(i + 1) as usize] == b'\\' {
return (i + 2, Pending::None);
}
return (i, Pending::None);
}
if c == 0xC2 && i + 1 < n && oracle_is_c1_trail(b[(i + 1) as usize]) {
if b[(i + 1) as usize] == 0x9C {
return (i + 2, Pending::None);
}
return (i, Pending::None);
}
i += 1;
}
(n, initial)
}

pub(crate) fn oracle_scan_csi(b: &[u8], body: u64) -> Step {
let n = b.len() as u64;
let mut i = body;
while i < n && ((b[i as usize] >= 0x20 && b[i as usize] <= 0x3F) || oracle_is_embedded(b[i as usize])) {
i += 1;
}
let c0_limit = i;
if i < n && ((b[i as usize] >= 0x40 && b[i as usize] <= 0x7E) || oracle_is_cancel(b[i as usize])) {
i += 1;
}
Step { end: i, pending: Pending::None, kind: ScanKind::Drop, c0_limit }
}

pub(crate) fn oracle_scan_control(b: &[u8], at: u64) -> Step {
let n = b.len() as u64;
if at + 1 >= n {
return Step { end: n, pending: Pending::None, kind: ScanKind::Drop, c0_limit: 0 };
}
if b[at as usize] == 0xC2 {
let code = b[(at + 1) as usize] - 0x40;
let body = at + 2;
if code == b'[' {
return oracle_scan_csi(b, body);
}
let state = oracle_string_state(code);
if !matches!(state, Pending::None) {
let (end, pending) = oracle_string_end(b, body, state);
return Step { end, pending, kind: ScanKind::Drop, c0_limit: 0 };
}
return Step { end: body, pending: Pending::None, kind: ScanKind::Drop, c0_limit: 0 };
}
let mut first = at + 1;
while first < n && oracle_is_embedded(b[first as usize]) {
first += 1;
}
if first >= n {
return Step { end: n, pending: Pending::None, kind: ScanKind::Drop, c0_limit: n };
}
if oracle_is_cancel(b[first as usize]) {
return Step { end: first + 1, pending: Pending::None, kind: ScanKind::Drop, c0_limit: first };
}
let code = b[first as usize];
let body = first + 1;
if code == b'[' {
return oracle_scan_csi(b, body);
}
let state = oracle_string_state(code);
if !matches!(state, Pending::None) {
let (end, pending) = oracle_string_end(b, body, state);
return Step { end, pending, kind: ScanKind::Drop, c0_limit: first };
}
let mut i = first;
let mut intermediates: u64 = 0;
while i < n {
let c = b[i as usize];
if c >= 0x20 && c <= 0x2F {
intermediates += 1;
i += 1;
} else if oracle_is_embedded(c) {
i += 1;
} else {
break;
}
}
if i < n && b[i as usize] >= 0x30 && b[i as usize] <= 0x7E {
if i == at + 1 && intermediates == 0 {
return Step { end: i + 1, pending: Pending::None, kind: ScanKind::Pair, c0_limit: 0 };
}
return Step { end: i + 1, pending: Pending::None, kind: ScanKind::Drop, c0_limit: i };
}
if i < n && oracle_is_cancel(b[i as usize]) {
let kind: ScanKind = if intermediates > 0 {
ScanKind::CancelledIntermediate
} else {
ScanKind::Drop
};
return Step { end: i + 1, pending: Pending::None, kind, c0_limit: i };
}
let kind: ScanKind = if intermediates > 0 {
ScanKind::OpenIntermediate
} else {
ScanKind::Drop
};
Step { end: i, pending: Pending::None, kind, c0_limit: i }
}

pub(crate) fn oracle_sequence_end(b: &[u8], at: u64) -> u64 {
if !oracle_is_control_in(b, at, b.len() as u64) {
return at;
}
oracle_scan_control(b, at).end
}

pub(crate) fn push_oracle_run(out: &mut Bytes, run: &[u8], run_end: RunEnd) {
let n = run.len() as u64;
if matches!(run_end, RunEnd::BeforeControl) && n > 0 && run[(n - 1) as usize] == 0xC2 {
if n > 1 {
rt::push_bytes(out, &run[..(n - 1) as usize]);
}
rt::push_bytes(out, &UTF8_REPLACEMENT);
} else {
rt::push_bytes(out, run);
}
}

pub(crate) fn push_oracle_executed_c0(out: &mut Bytes, b: &[u8], from: u64, to: u64) {
if from >= to {
return;
}
for i in from..to {
if oracle_is_executed_c0(b[i as usize]) {
rt::push_byte(out, b[i as usize]);
}
}
}

impl Oracle {
pub(crate) fn new(pending: Pending, mode: Strip) -> Oracle {
Oracle { pending, mode }
}
}

impl Oracle {
/// Independent byte-by-byte VT500/ECMA-48 model for `strip_into`, including the same-call stray
/// `0xC2` replacement before any control and the cross-call guard when `out` ends with `0xC2`.
pub(crate) fn strip_into(&mut self, b: &[u8], out: &mut Bytes) {
let n = b.len() as u64;
if n == 0 {
return;
}
let mut i: u64 = 0;
if !matches!(self.pending, Pending::None) {
let (next_i, next_pending) = oracle_string_end(b, 0, self.pending);
self.pending = next_pending;
i = next_i;
}
while i < n {
let at = ref_find_control(b, i, n);
if i < at {
if oracle_is_c1_trail(b[i as usize]) && !out.is_empty() && out[out.len() - 1] == 0xC2 {
out.truncate(out.len() - 1);
rt::push_bytes(out, &UTF8_REPLACEMENT);
}
let run_end: RunEnd = if at < n {
RunEnd::BeforeControl
} else {
RunEnd::AtEnd
};
push_oracle_run(out, &b[i as usize..at as usize], run_end);
}
if at == n {
return;
}
let step = oracle_scan_control(b, at);
self.pending = step.pending;
if matches!(self.mode, Strip::KeepPairs) {
match step.kind {
ScanKind::Pair => rt::push_bytes(out, &b[at as usize..step.end as usize]),
ScanKind::OpenIntermediate | ScanKind::CancelledIntermediate => {
let body_end = if matches!(step.kind, ScanKind::CancelledIntermediate) {
step.end - 1
} else {
step.end
};
let mut keep = body_end;
for k in (at + 1)..body_end {
if oracle_is_link_closer(b[k as usize]) {
keep = k;
break;
}
}
push_oracle_executed_c0(out, b, at + 1, step.c0_limit.min(keep));
for k in keep..body_end {
let c = b[k as usize];
if c != 0x00 && c != 0x7F {
rt::push_byte(out, c);
}
}
},
ScanKind::Drop => push_oracle_executed_c0(out, b, at + 1, step.c0_limit),
}
} else {
push_oracle_executed_c0(out, b, at + 1, step.c0_limit);
}
i = step.end;
}
}
}

// Seeded generators
/// Draws a byte stream of `length` bytes from `BIASED_ALPHABET` using one `std.Tape` draw per byte.
pub(crate) fn draw_biased_bytes(t: &mut Tape, length: u64) -> Bytes {
let mut out = Bytes::with_capacity(length as usize);
for _ in 0..length {
rt::push_byte(&mut out, BIASED_ALPHABET[t.pick(BIASED_ALPHABET.len() as u64) as usize]);
}
out
}

pub(crate) fn push_drawn_csi_body(out: &mut Bytes, t: &mut Tape) {
let param_len = if t.bool() {
t.uint_span(0, 8)
} else {
t.uint_span(34, 44)
};
for _ in 0..param_len {
let choice = t.pick(8);
match choice {
0 => rt::push_byte(out, 0x00),
1 => rt::push_byte(out, 0x7F),
2 => rt::push_byte(out, 0x08),
3 => rt::push_byte(out, 0x0A),
_ => rt::push_byte(out, t.uint_span(0x20, 0x3F) as u8),
}
}
match t.pick(6) {
0 => rt::push_byte(out, 0x18),
1 => rt::push_byte(out, 0x1A),
2 => rt::push_byte(out, 0x80),
3 => {},
_ => rt::push_byte(out, t.uint_span(0x40, 0x7E) as u8),
}
}

pub(crate) fn push_drawn_string_body(out: &mut Bytes, t: &mut Tape) {
let body_len = t.uint_span(0, 40);
for _ in 0..body_len {
match t.pick(8) {
0 => rt::push_byte(out, 0x19),
1 => {
rt::push_byte(out, 0xC2);
rt::push_byte(out, 0xA9);
},
2 => rt::push_byte(out, 0x07),
_ => rt::push_byte(out, t.uint_span(b'a' as u64, b'z' as u64) as u8),
}
}
match t.pick(6) {
0 => rt::push_byte(out, 0x07),
1 => rt::push_bytes(out, b"\x1b\\"),
2 => rt::push_bytes(out, b"\xc2\x9c"),
3 => rt::push_byte(out, 0x18),
4 => rt::push_byte(out, 0x1A),
_ => {},
}
}

pub(crate) fn push_drawn_token(out: &mut Bytes, t: &mut Tape) {
let kind = ALL_TOKENS[t.pick(ALL_TOKENS.len() as u64) as usize];
match kind {
TokenKind::Plain => {
let count = t.uint_span(1, 12);
for _ in 0..count {
rt::push_byte(out, t.uint_span(b'a' as u64, b'z' as u64) as u8);
}
},
TokenKind::Utf8 => {
if t.bool() {
rt::push_bytes(out, "☃".as_bytes());
} else {
rt::push_bytes(out, "é".as_bytes());
}
},
TokenKind::Latin1 => {
rt::push_byte(out, 0xC2);
rt::push_byte(out, t.uint_span(0xA0, 0xBF) as u8);
},
TokenKind::StrayC2 => rt::push_byte(out, 0xC2),
TokenKind::Csi => {
rt::push_byte(out, 0x1B);
if t.bool() {
rt::push_byte(out, if t.bool() {
0x0A
} else {
0x7F
});
}
rt::push_byte(out, b'[');
push_drawn_csi_body(out, t);
},
TokenKind::C1Csi => {
rt::push_bytes(out, b"\xc2\x9b");
push_drawn_csi_body(out, t);
},
TokenKind::EscPair => {
rt::push_byte(out, 0x1B);
rt::push_byte(out, t.uint_span(0x30, 0x7E) as u8);
},
TokenKind::EscIntermediate => {
rt::push_byte(out, 0x1B);
let count = t.uint_span(1, 5);
for _ in 0..count {
if t.bool() {
rt::push_byte(out, LINK_CLOSERS[t.pick(LINK_CLOSERS.len() as u64) as usize]);
} else {
rt::push_byte(out, t.uint_span(0x20, 0x2F) as u8);
}
}
match t.pick(5) {
0 => rt::push_byte(out, t.uint_span(0x30, 0x7E) as u8),
1 => rt::push_byte(out, 0x18),
2 => rt::push_byte(out, 0x1A),
3 => rt::push_byte(out, 0x00),
_ => {},
}
},
TokenKind::ControlString => {
let intro = STRING_INTRODUCERS[t.pick(STRING_INTRODUCERS.len() as u64) as usize];
if t.bool() {
rt::push_byte(out, 0x1B);
rt::push_byte(out, intro);
} else {
rt::push_byte(out, 0xC2);
rt::push_byte(out, intro + 0x40);
}
push_drawn_string_body(out, t);
},
TokenKind::C1Control => {
rt::push_byte(out, 0xC2);
rt::push_byte(out, t.uint_span(0x80, 0x9F) as u8);
},
TokenKind::RawByte => rt::push_byte(out, t.uint_span(0, 255) as u8),
}
}

pub(crate) fn draw_structured_stream(t: &mut Tape, min_tokens: u64, max_tokens: u64) -> Bytes {
let mut out = Bytes::new();
let count = t.uint_span(min_tokens, max_tokens);
for _ in 0..count {
push_drawn_token(&mut out, t);
}
out
}

/// Draws a multi-line document whose `'\n'` boundaries never split an ESC/CSI sequence, a two-byte
/// ST, or a stray `0xC2`, so line-by-line `strip_into` must match a single-call `strip_into`.
pub(crate) fn draw_line_safe_document(t: &mut Tape) -> Vec<Bytes> {
let line_count = t.uint_span(2, 10);
let mut lines: Vec<Bytes> = Vec::with_capacity(line_count as usize);
let mut open: Pending = Pending::None;
for _ in 0..line_count {
let mut line = Bytes::new();
let parts = t.uint_span(1, 5);
for _ in 0..parts {
if !matches!(open, Pending::None) {
if t.bool() {
let count = t.uint_span(1, 20);
for _ in 0..count {
rt::push_byte(&mut line, t.uint_span(b'a' as u64, b'z' as u64) as u8);
}
if matches!(open, Pending::UntilSt) && t.bool() {
rt::push_byte(&mut line, 0x07);
}
} else {
if matches!(open, Pending::Osc) && t.bool() {
rt::push_byte(&mut line, 0x07);
} else if t.bool() {
rt::push_bytes(&mut line, b"\x1b\\");
} else {
rt::push_bytes(&mut line, b"\xc2\x9c");
}
open = Pending::None;
}
} else {
match t.pick(5) {
0 => {
let count = t.uint_span(1, 16);
for _ in 0..count {
rt::push_byte(&mut line, t.uint_span(b'a' as u64, b'z' as u64) as u8);
}
},
1 => rt::push_bytes(&mut line, b"\x1b[1;32m"),
2 => rt::push_bytes(&mut line, b"\x1b7"),
3 => rt::push_bytes(&mut line, b"\xc2\xa9"),
_ => {
let idx = t.pick(STRING_INTRODUCERS.len() as u64);
let intro = STRING_INTRODUCERS[idx as usize];
rt::push_byte(&mut line, 0x1B);
rt::push_byte(&mut line, intro);
rt::push_bytes(&mut line, b"payload");
open = oracle_string_state(intro);
},
}
}
}
rt::push_byte(&mut line, b'\n');
lines.push(line);
}
lines
}

// Deterministic tests
#[test]
fn is_control_and_sequence_end_handle_empty_past_end_c1_boundaries_and_lone_esc() {
rt::testing::check(|| {
let empty: &[u8] = &[];
assert!(!is_control(empty, 0));
assert!(!is_control(empty, u64::MAX));
assert!(sequence_end(empty, 0) == 0, "{}", "empty sequence_end 0");
assert!(sequence_end(empty, u64::MAX) == u64::MAX, "{}", "empty sequence_end MAX");
assert!(sequence_end(&[0x1B], u64::MAX) == u64::MAX, "{}", "esc sequence_end MAX");
assert!(!is_control(&[0x1B], u64::MAX));
// Truncated C2, malformed UTF-8 (C2 7F, C1 9B), and valid non-C1 UTF-8 (C2 A0, C3 9B, E2 98 83)
// are not controls; C2 80..=9F are.
let lone_c2: &[u8] = &[0xC2];
assert!(!is_control(lone_c2, 0));
assert!(sequence_end(lone_c2, 0) == 0, "{}", "lone c2");
let out_of_range: &[u8] = &[0xC2, 0x7F, 0xC2, 0xA0, 0xC1, 0x9B, 0xC3, 0x9B, 0xE2, 0x98, 0x83];
let offsets: [u64; 5] = [0, 2, 4, 6, 8];
for &offset in offsets.iter() {
assert!(!is_control(out_of_range, offset), "{}", rt::text(&[&"non-C1 at ", &offset]));
assert!(sequence_end(out_of_range, offset) == offset, "{}", rt::text(&[&"non-C1 sequence_end at ", &offset]));
}
let c1_edges: &[u8] = &[0xC2, 0x80, 0xC2, 0x9F];
assert!(is_control(c1_edges, 0));
assert!(sequence_end(c1_edges, 0) == 2, "{}", "c1 0x80");
assert!(is_control(c1_edges, 2));
assert!(sequence_end(c1_edges, 2) == 4, "{}", "c1 0x9F");
assert!(!is_control(c1_edges, 4));
assert!(sequence_end(c1_edges, 4) == 4, "{}", "c1 past end");
assert!(sequence_end(&[0xC2, 0x00], 0) == 0, "{}", "c2 nul");
// Lone trailing ESC consumes itself without overrunning; interrupted intermediate stops at ESC.
let lone_esc: &[u8] = &[b'A', 0x1B];
assert!(!is_control(lone_esc, 0));
assert!(sequence_end(lone_esc, 0) == 0, "{}", "lone_esc at 0");
assert!(is_control(lone_esc, 1));
assert!(sequence_end(lone_esc, 1) == 2, "{}", "lone_esc at 1");
let double_esc: &[u8] = &[0x1B, b'(', 0x1B, b'7'];
assert!(sequence_end(double_esc, 0) == 2, "{}", "double_esc at 0");
assert!(sequence_end(double_esc, 2) == 4, "{}", "double_esc at 2");
// Two-byte ESC final boundaries (0x30..=0x7E) and DEL (0x7F, ignored before final).
assert!(sequence_end(b"\x1b0x", 0) == 2, "{}", "esc 0");
assert!(sequence_end(b"\x1b~x", 0) == 2, "{}", "esc ~");
assert!(sequence_end(b"\x1b\x7fx", 0) == 3, "{}", "esc del x");
assert!(sequence_end_slow(b"\x1b\x7fx", 0) == 3, "{}", "esc del x slow");
// C1 CSI (C2 9B), C1 OSC (C2 9D) with BEL and C1 ST (C2 9C), and C1 DCS/SOS/PM/APC.
assert!(sequence_end(b"\xc2\x9b31mZ", 0) == 5, "{}", "c1 csi");
assert!(sequence_end(b"\xc2\x9dhi\xc2\x9cZ", 0) == 6, "{}", "c1 osc st");
assert!(sequence_end(b"\xc2\x90x\xc2\x9cZ", 0) == 5, "{}", "c1 dcs st");
assert!(sequence_end(b"\xc2\x9dh\x07Z", 0) == 4, "{}", "c1 osc bel");
assert!(sequence_end(b"\xc2\x9f\x07x\xc2\x9cZ", 0) == 6, "{}", "c1 apc st");
assert!(sequence_end(b"\xc2\x9e\x07\x1b\\Z", 0) == 5, "{}", "c1 pm esc st");
assert!(sequence_end(b"\xc2\x98\x07\xc2\x9cZ", 0) == 5, "{}", "c1 sos st");
// Exhaustive single-byte and 0xC2-trail checks.
for raw in 0u64..256 {
let byte = raw as u8;
let one: [u8; 1] = [byte];
let want_one = byte == 0x1B;
assert!(is_control(&one, 0) == want_one, "{}", rt::text(&[&"is_control single ", &raw]));
assert!(sequence_end(&one, 0) == (if want_one {
1
} else {
0
}), "{}", rt::text(&[&"sequence_end single ", &raw]));
let pair: [u8; 5] = [0xC2, byte, b'3', b'm', b'Z'];
let want_c1 = oracle_is_c1_trail(byte);
assert!(is_control(&pair, 0) == want_c1, "{}", rt::text(&[&"is_control c2+", &raw]));
assert!(find_control(&pair, 0, pair.len() as u64) == (if want_c1 {
0
} else if byte == 0x1B {
1
} else {
5
}), "{}", rt::text(&[&"find_control c2+", &raw]));
assert!(sequence_end(&pair, 0) == oracle_sequence_end(&pair, 0), "{}", rt::text(&[&"sequence_end c2+", &raw]));
assert_strip_both_modes(&rt::text(&[&"c2+", &raw]), &pair);
}
Ok(())
});
}

#[test]
fn find_control_clamps_past_end_bounds_handles_empty_and_reversed_ranges_and_respects_c1_cutoffs() {
rt::testing::check(|| {
let empty: &[u8] = &[];
assert!(find_control(empty, 0, 0) == 0, "{}", "empty 0..0");
assert!(find_control(empty, 0, 9) == 0, "{}", "empty 0..9");
assert!(find_control(empty, u64::MAX, u64::MAX) == 0, "{}", "empty MAX..MAX");
let c1: &[u8] = &[b'A', 0xC2, 0x9B, b'B'];
// Ending right after the 0xC2 lead excludes the 0x9B trail, so it is not a C1 control in range.
assert!(find_control(c1, 0, 2) == 2, "{}", "cutoff after c2");
assert!(find_control(c1, 0, 3) == 1, "{}", "includes trail");
assert!(find_control(c1, 0, 99) == 1, "{}", "clamped to 99");
assert!(find_control(c1, 0, u64::MAX) == 1, "{}", "clamped to MAX");
assert!(find_control(c1, 2, 99) == 4, "{}", "from trail");
// Empty and reversed ranges return the clamped endpoint.
assert!(find_control(c1, 2, 2) == 2, "{}", "empty 2..2");
assert!(find_control(c1, 3, 1) == 1, "{}", "reversed 3..1");
assert!(find_control(c1, 10, 20) == 4, "{}", "past end 10..20");
assert!(find_control(c1, u64::MAX, 2) == 2, "{}", "reversed MAX..2");
Ok(())
});
}

#[test]
fn find_control_matches_ref_find_control_across_simd_swar_and_c1_boundaries() {
rt::testing::check(|| {
let mut buf = build_distinct_plain(600);
let empty: &[u8] = b"";
assert!(find_control(empty, 0, 0) == ref_find_control(empty, 0, 0), "{}", "empty 0..0");
assert!(find_control(empty, 0, 10) == ref_find_control(empty, 0, 10), "{}", "empty 0..10");
assert!(find_control(&buf, 50, 10) == ref_find_control(&buf, 50, 10), "{}", "reversed 50..10");
assert!(find_control(&buf, 0, 999) == ref_find_control(&buf, 0, 999), "{}", "past end 0..999");
// Sweep lengths across scalar (1..=7), SWAR (8..=15), u8x16 (16..=31), u8x32 (32),
// 33..=64 overlap, find_control_far 32-byte loop and tail, and 256-byte 8x32 loop (>= 288).
let lengths: [u64; 20] = [1, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 95, 127, 128, 260, 288, 289, 576];
let starts: [u64; 5] = [0, 1, 7, 15, 31];
let trails: [u8; 5] = [0x7F, 0x80, 0x9F, 0xA0, 0xA9];
for &length in lengths.iter() {
for &from in starts.iter() {
let slice = &(&buf)[..length as usize];
assert!(find_control(slice, from, length) == ref_find_control(slice, from, length), "{}", rt::text(&[&"plain len=", &length, &" from=", &from]));
}
let step: u64 = if length <= 260 {
1
} else {
15
};
let mut pos: u64 = 0;
while pos < length {
let orig = (&buf)[pos as usize];
buf[pos as usize] = 0x1B;
assert!(find_control(&buf, 0, length) == ref_find_control(&buf, 0, length), "{}", rt::text(&[&"esc len=", &length, &" pos=", &pos]));
assert!(find_control(&buf, pos, length) == ref_find_control(&buf, pos, length), "{}", rt::text(&[&"esc from=pos len=", &length, &" pos=", &pos]));
buf[pos as usize] = 0xC2;
assert!(find_control(&buf, 0, length) == ref_find_control(&buf, 0, length), "{}", rt::text(&[&"lone c2 len=", &length, &" pos=", &pos]));
if pos + 1 < length {
let orig_next = (&buf)[(pos + 1) as usize];
for &trail in trails.iter() {
buf[(pos + 1) as usize] = trail;
assert!(find_control(&buf, 0, length) == ref_find_control(&buf, 0, length), "{}", rt::text(&[&"c2+", &trail, &" len=", &length, &" pos=", &pos]));
// Cutoff right between 0xC2 and its trail byte must not report a C1 control.
assert!(find_control(&buf, 0, pos + 1) == ref_find_control(&buf, 0, pos + 1), "{}", rt::text(&[&"c2 cutoff len=", &length, &" pos=", &pos, &" trail=", &trail]));
}
buf[(pos + 1) as usize] = orig_next;
}
buf[pos as usize] = orig;
pos += step;
}
}
// Exercise every 32-byte vector (v0..=v7) of the 256-byte fast-skip loop for both ESC and C1,
// including the 256-byte boundary and the exact trailing byte of a 576-byte buffer.
for lane in 0u64..8 {
let base = 32 + lane * 32;
let probes: [u64; 3] = [base, base + 17, base + 31];
for &pos in probes.iter() {
let orig = (&buf)[pos as usize];
let orig_next = (&buf)[(pos + 1) as usize];
buf[pos as usize] = 0x1B;
assert!(find_control(&buf, 0, 576) == pos, "{}", rt::text(&[&"256b esc lane=", &lane, &" pos=", &pos]));
buf[pos as usize] = 0xC2;
buf[(pos + 1) as usize] = 0x9B;
assert!(find_control(&buf, 0, 576) == pos, "{}", rt::text(&[&"256b c1 lane=", &lane, &" pos=", &pos]));
buf[(pos + 1) as usize] = 0xA9;
assert!(find_control(&buf, 0, 576) == 576, "{}", rt::text(&[&"256b latin1 lane=", &lane, &" pos=", &pos]));
buf[pos as usize] = orig;
buf[(pos + 1) as usize] = orig_next;
}
}
// Exact 256-byte second-iteration exit (32 + 256 + 256 = 544) with hit at 543 and 544.
buf[543] = 0x1B;
assert!(find_control(&buf, 0, 544) == 543, "{}", "256b end-1");
buf[543] = b'a';
buf[544] = 0x1B;
assert!(find_control(&buf, 0, 544) == 544, "{}", "256b exact clean");
assert!(find_control(&buf, 0, 545) == 544, "{}", "256b at 544");
buf[544] = b'a';
buf[575] = 0x1B;
assert!(find_control(&buf, 0, 576) == 575, "{}", "256b at 575");
buf[575] = b'a';
// SWAR near-miss bytes catch borrow and mask-bit mistakes across 8..=15-byte windows.
let near_misses: [u8; 9] = [0x00, 0x1A, 0x1C, 0x7F, 0x80, 0x9B, 0xC1, 0xC3, 0xFF];
for &fill in near_misses.iter() {
let mut swar: [u8; 16] = [fill; 16];
for length in 8u64..=15 {
assert!(find_control(&swar, 0, length) == length, "{}", rt::text(&[&"swar clean fill=", &fill, &" len=", &length]));
for pos in 0..length {
swar[pos as usize] = 0x1B;
assert!(find_control(&swar, 0, length) == pos, "{}", rt::text(&[&"swar esc fill=", &fill, &" len=", &length, &" pos=", &pos]));
swar[pos as usize] = fill;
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
assert!(find_control(&mid, 0, 80) == 63, "{}", "far mid edge c1");
mid[64] = 0xA9;
mid[78] = 0x1B;
assert!(find_control(&mid, 0, 80) == 78, "{}", "far mid tail esc");
mid[78] = 0xC2;
mid[79] = 0x80;
assert!(find_control(&mid, 0, 80) == 78, "{}", "far mid tail c1");
assert!(find_control(&mid, 0, 79) == 79, "{}", "far mid tail cutoff");
// Dense 0..=260 position sweep for C2 A9, C2 9B cutoff, C2 9B hit, and ESC.
let mut raw: [u8; 280] = [b'a'; 280];
for pos in 0u64..=260 {
raw[pos as usize] = 0xC2;
raw[(pos + 1) as usize] = 0xA9;
assert!(find_control(&raw, 0, pos + 10) == pos + 10, "{}", rt::text(&[&"sweep latin1 pos=", &pos]));
raw[(pos + 1) as usize] = 0x9B;
assert!(find_control(&raw, 0, pos + 1) == pos + 1, "{}", rt::text(&[&"sweep cutoff pos=", &pos]));
assert!(find_control(&raw, 0, pos + 2) == pos, "{}", rt::text(&[&"sweep c1 pos=", &pos]));
raw[pos as usize] = 0x1B;
assert!(find_control(&raw, 0, pos + 1) == pos, "{}", rt::text(&[&"sweep esc pos=", &pos]));
raw[pos as usize] = b'a';
raw[(pos + 1) as usize] = b'a';
}
// Latin-1 0xC2 0xA9 stream triggering find_control_c2 with a late C1 or ESC.
let mut latin = build_latin1_pairs(300);
assert!(find_control(&latin, 0, 300) == 300, "{}", "latin clean");
latin[257] = 0x9B;
assert!(find_control(&latin, 0, 300) == 256, "{}", "latin late c1");
assert!(find_control(&latin, 1, 257) == 257, "{}", "latin late cutoff");
latin[257] = 0xA9;
latin[259] = 0x1B;
assert!(find_control(&latin, 0, 300) == 259, "{}", "latin late esc");
Ok(())
});
}

#[test]
fn find_control_c2_and_32_64_overlap_handle_carry_and_c1_edges() {
rt::testing::check(|| {
for length in 32u64..=65 {
let mut buf = build_distinct_plain(length);
assert!(find_control(&buf, 0, length) == length, "{}", rt::text(&[&"overlap clean len=", &length]));
buf[(length - 2) as usize] = 0xC2;
buf[(length - 1) as usize] = 0xA9;
assert!(find_control(&buf, 0, length) == length, "{}", rt::text(&[&"overlap latin1 len=", &length]));
buf[(length - 1) as usize] = 0x9B;
assert!(find_control(&buf, 0, length) == length - 2, "{}", rt::text(&[&"overlap c1 len=", &length]));
buf[(length - 2) as usize] = b'a';
buf[(length - 1) as usize] = 0x1B;
assert!(find_control(&buf, 0, length) == length - 1, "{}", rt::text(&[&"overlap esc len=", &length]));
}
let mut blen: u64 = 64;
while blen <= 320 {
let mut buf = build_latin1_pairs(blen);
assert!(find_control(&buf, 0, blen) == blen, "{}", rt::text(&[&"c2 clean blen=", &blen]));
// Trailing 0xC2 at exact end must not trigger carry past `end`.
let last_orig = (&buf)[(blen - 1) as usize];
buf[(blen - 1) as usize] = 0xC2;
assert!(find_control(&buf, 0, blen) == blen, "{}", rt::text(&[&"c2 trailing blen=", &blen]));
buf[(blen - 1) as usize] = last_orig;
let edges: [u64; 9] = [31, 63, 95, 127, 159, 191, 223, 255, blen - 2];
for &p in edges.iter() {
if p + 1 < blen {
let mut c = Bytes::with_capacity(blen as usize);
rt::push_bytes(&mut c, &buf);
c[p as usize] = 0xC2;
c[(p + 1) as usize] = 0x7F;
assert!(find_control(&c, 0, blen) == blen, "{}", rt::text(&[&"c2 7f blen=", &blen, &" p=", &p]));
c[(p + 1) as usize] = 0x80;
assert!(find_control(&c, 0, blen) == p, "{}", rt::text(&[&"c2 80 blen=", &blen, &" p=", &p]));
c[(p + 1) as usize] = 0x9F;
assert!(find_control(&c, 0, blen) == p, "{}", rt::text(&[&"c2 9f blen=", &blen, &" p=", &p]));
c[(p + 1) as usize] = 0xA0;
assert!(find_control(&c, 0, blen) == blen, "{}", rt::text(&[&"c2 a0 blen=", &blen, &" p=", &p]));
c[(p + 1) as usize] = 0x1B;
assert!(find_control(&c, 0, blen) == p + 1, "{}", rt::text(&[&"c2 esc blen=", &blen, &" p=", &p]));
// Carry-in C1 at `p` must beat an ESC immediately after at `p + 2`.
if p + 2 < blen {
c[(p + 1) as usize] = 0x9B;
c[(p + 2) as usize] = 0x1B;
assert!(find_control(&c, 0, blen) == p, "{}", rt::text(&[&"c2 carry beats esc blen=", &blen, &" p=", &p]));
}
}
}
blen += if blen < 132 {
1
} else {
31
};
}
// Both orderings of ESC and C1 inside the same 64-byte block of find_control_c2, plus ESC in
// each of the four 32-byte lanes of the 128-byte loop.
let mut order = build_latin1_pairs(260);
for lane in 0u64..4 {
let pos = 128 + lane * 32 + 9;
let orig = (&order)[pos as usize];
order[pos as usize] = 0x1B;
assert!(find_control(&order, 0, 260) == pos, "{}", rt::text(&[&"c2 128b esc lane=", &lane]));
order[pos as usize] = orig;
}
order[10] = 0xC2;
order[11] = 0x9B;
order[40] = 0x1B;
assert!(find_control(&order, 0, 260) == 10, "{}", "c1 before esc");
order[11] = 0xA9;
order[50] = 0xC2;
order[51] = 0x9B;
assert!(find_control(&order, 0, 260) == 40, "{}", "esc before c1");
Ok(())
});
}

#[test]
fn strip_into_guards_c1_synthesis_across_same_call_and_cross_call_appends() {
rt::testing::check(|| {
// Cross-call: 'A', 0xC2 followed by stripped CSI then 0x9B, 'B' yields 'A', U+FFFD, 0x9B, 'B'.
let mut dst = Bytes::new();
let mut pending: Pending = Pending::None;
strip_into(b"A\xc2", &mut pending, Strip::All, &mut dst);
strip_into(b"\x1b[31m\x9bB", &mut pending, Strip::All, &mut dst);
assert_pending_eq("cross-call c1", pending, Pending::None);
assert_bytes_eq("cross-call c1", &dst, b"A\xef\xbf\xbd\x9bB");
// Valid UTF-8 split across calls (C2 A9 = U+00A9) is preserved untouched.
let mut ok = Bytes::new();
let mut p2: Pending = Pending::None;
strip_into(&[0xC2], &mut p2, Strip::All, &mut ok);
strip_into(&[0xA9], &mut p2, Strip::All, &mut ok);
assert_pending_eq("split utf8", p2, Pending::None);
assert_bytes_eq("split utf8", &ok, b"\xc2\xa9");
// Same-call stray C2 immediately before a removed sequence becomes U+FFFD so it cannot fuse with 0x9B.
assert_strip_bytes("same-call stray c2", b"A\xc2\x1b[1m\x9bB", Strip::All, b"A\xef\xbf\xbd\x9bB");
// Pending string closing when `dst` already ends with 0xC2 routes through strip_into_general.
assert_strip_matches_oracle("pending osc c2+9b", b"title\x07\x9bZ", Pending::Osc, Strip::All, PrefixKind::TrailingC2);
assert_strip_matches_oracle("pending osc c2+a9", b"title\x07\xa9Z", Pending::Osc, Strip::All, PrefixKind::TrailingC2);
assert_strip_matches_oracle("pending dcs c2+csi+9b", b"body\x1b\\\x1b[0m\x9bZ", Pending::UntilSt, Strip::All, PrefixKind::TrailingC2);
assert_strip_matches_oracle("pending dcs stays open", b"body", Pending::UntilSt, Strip::All, PrefixKind::TrailingC2);
// Direct strip_into_general check with empty, ASCII, and trailing-0xC2 destinations.
for &prefix in ALL_PREFIXES.iter() {
let mut gen_out = Bytes::new();
let mut ref_out = Bytes::new();
push_prefix(&mut gen_out, prefix);
push_prefix(&mut ref_out, prefix);
let mut gp: Pending = Pending::None;
let mut oracle = Oracle::new(Pending::None, Strip::KeepPairs);
let sample: &[u8] = b"\x9b\x1b7\xc2\x1b[0m\x80Z";
strip_into_general(sample, 0, &mut gp, true, &mut gen_out);
oracle.strip_into(sample, &mut ref_out);
assert_pending_eq(&rt::text(&[&"general ", &prefix]), gp, oracle.pending);
assert_bytes_eq(&rt::text(&[&"general ", &prefix]), &gen_out, &ref_out);
}
// Exhaustive single-byte fast path across all prefixes and Pending states.
for raw in 0u64..256 {
let one: [u8; 1] = [raw as u8];
for &prefix in ALL_PREFIXES.iter() {
for &initial in ALL_PENDING.iter() {
assert_strip_matches_oracle(&rt::text(&[&"one byte ", &raw]), &one, initial, Strip::All, prefix);
}
}
}
Ok(())
});
}

#[test]
fn strip_into_pending_carries_osc_and_dcs_sos_pm_apc_strings_across_calls() {
rt::testing::check(|| {
let mut dst = Bytes::new();
let mut p: Pending = Pending::None;
strip_into(b"a\x1b]0;title", &mut p, Strip::All, &mut dst);
assert_pending_eq("osc open", p, Pending::Osc);
strip_into(b"", &mut p, Strip::All, &mut dst);
assert_pending_eq("osc empty chunk", p, Pending::Osc);
strip_into(b" still\x07b", &mut p, Strip::All, &mut dst);
assert_pending_eq("osc closed", p, Pending::None);
assert_bytes_eq("osc text", &dst, b"ab");
dst.clear();
strip_into(b"x\x1bPdcs", &mut p, Strip::All, &mut dst);
assert_pending_eq("dcs open", p, Pending::UntilSt);
strip_into(b"body\x07more\x1b\\y", &mut p, Strip::All, &mut dst);
assert_pending_eq("dcs closed", p, Pending::None);
assert_bytes_eq("dcs text", &dst, b"xy");
// C1 ST closes a pending OSC or UntilSt string on the next call.
dst.clear();
strip_into(b"a\x1bPpay", &mut p, Strip::All, &mut dst);
assert_pending_eq("dcs c1 open", p, Pending::UntilSt);
strip_into(b"l\xc2\x9cb", &mut p, Strip::All, &mut dst);
assert_pending_eq("dcs c1 closed", p, Pending::None);
assert_bytes_eq("dcs c1 text", &dst, b"ab");
dst.clear();
strip_into(b"a\x1b]0;pay", &mut p, Strip::All, &mut dst);
assert_pending_eq("osc c1 open", p, Pending::Osc);
strip_into(b"l\xc2\x9cb", &mut p, Strip::All, &mut dst);
assert_pending_eq("osc c1 closed", p, Pending::None);
assert_bytes_eq("osc c1 text", &dst, b"ab");
// All 7-bit and C1 string introducers carry the right Pending state and ignore BEL when UntilSt.
for &intro in STRING_INTRODUCERS.iter() {
let want_state = oracle_string_state(intro);
let seven: [u8; 3] = [0x1B, intro, b'q'];
let c1: [u8; 3] = [0xC2, intro + 0x40, b'q'];
for form in 0u64..2 {
dst.clear();
p = Pending::None;
strip_into(if form == 0 {
&seven[..]
} else {
&c1[..]
}, &mut p, Strip::All, &mut dst);
assert_pending_eq(&rt::text(&[&"intro=", &intro, &" form=", &form, &" open"]), p, want_state);
strip_into(b"mid\x07after\x1b\\Z", &mut p, Strip::All, &mut dst);
assert_pending_eq(&rt::text(&[&"intro=", &intro, &" form=", &form, &" close"]), p, Pending::None);
let want: &[u8] = if intro == b']' {
&b"afterZ"[..]
} else {
&b"Z"[..]
};
assert_bytes_eq(&rt::text(&[&"intro=", &intro, &" form=", &form, &" out"]), &dst, want);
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
let tail_lens: [u64; 5] = [0, 1, 20, 100, 300];
for &tail_len in tail_lens.iter() {
let mut chunk = Bytes::with_capacity((tail_len + 10) as usize);
rt::push_bytes(&mut chunk, b"end\x1b\\");
if tail_len >= 4 {
rt::push_bytes(&mut chunk, b"\x1b[0m");
push_distinct_plain(&mut chunk, tail_len - 4, 5);
} else {
push_distinct_plain(&mut chunk, tail_len, 5);
}
assert_strip_matches_oracle(&rt::text(&[&"pending tail=", &tail_len]), &chunk, Pending::UntilSt, Strip::All, PrefixKind::Empty);
}
Ok(())
});
}

#[test]
fn strip_into_keeppairs_preserves_incomplete_intermediate_link_closers_without_retaining_esc() {
rt::testing::check(|| {
assert!(sequence_end(b"[x](u\x1b)", 5) == 7, "{}", "incomplete esc paren end");
// Incomplete ESC + ')' at EOF and before non-final bytes (ESC, UTF-8 lead, C0, DEL, LF).
// Multi-byte incomplete intermediate runs preserve from the first closing link delimiter.
// Interrupted non-closer intermediates remain dropped (matching Markdown second-pass safety).
// Complete ESC + intermediate + final sequences remain stripped; two-byte pairs stay intact.
let cases: [StripCase; 26] = [StripCase { label: Str::lit("pair vs csi/inter"), input: Str::lit("\x1b7\x1b[31m\x1b(Bhi\x1b["), mode: Strip::KeepPairs, want: Str::lit("\x1b7hi") }, StripCase { label: Str::lit("lone esc eof"), input: Str::lit("ok\x1b"), mode: Strip::KeepPairs, want: Str::lit("ok") }, StripCase { label: Str::lit("paren eof"), input: Str::lit("[x](u\x1b)"), mode: Strip::KeepPairs, want: Str::lit("[x](u)") }, StripCase { label: Str::lit("paren before csi"), input: Str::lit("[x](u\x1b)\x1b[0mXYZ"), mode: Strip::KeepPairs, want: Str::lit("[x](u)XYZ") }, StripCase { label: Str::lit("paren before utf8"), input: Str::lit("[x](u\x1b)☃"), mode: Strip::KeepPairs, want: Str::lit("[x](u)☃") }, StripCase { label: Str::lit("paren before nul"), input: Str::lit("[x](u\x1b)\x00"), mode: Strip::KeepPairs, want: Str::lit("[x](u)") }, StripCase { label: Str::lit("paren before del"), input: Str::lit("[x](u\x1b)\x7f"), mode: Strip::KeepPairs, want: Str::lit("[x](u)") }, StripCase { label: Str::lit("paren nul can"), input: Str::lit("[x](u\x1b)\x00\x18"), mode: Strip::KeepPairs, want: Str::lit("[x](u)") }, StripCase { label: Str::lit("paren del can"), input: Str::lit("[x](u\x1b)\x7f\x18"), mode: Strip::KeepPairs, want: Str::lit("[x](u)") }, StripCase { label: Str::lit("paren lf"), input: Str::lit("[x](u\x1b)\n"), mode: Strip::KeepPairs, want: Str::lit("[x](u)\n") }, StripCase { label: Str::lit("paren space"), input: Str::lit("[x](u\x1b) "), mode: Strip::KeepPairs, want: Str::lit("[x](u) ") }, StripCase { label: Str::lit("double paren"), input: Str::lit("[x](u\x1b))"), mode: Strip::KeepPairs, want: Str::lit("[x](u))") }, StripCase { label: Str::lit("space paren"), input: Str::lit("[x](u\x1b )"), mode: Strip::KeepPairs, want: Str::lit("[x](u)") }, StripCase { label: Str::lit("open close paren"), input: Str::lit("[x](u\x1b()"), mode: Strip::KeepPairs, want: Str::lit("[x](u)") }, StripCase { label: Str::lit("dquote paren"), input: Str::lit("[x](u \"t\x1b\")"), mode: Strip::KeepPairs, want: Str::lit("[x](u \"t\")") }, StripCase { label: Str::lit("squote paren"), input: Str::lit("[x](u 't\x1b')"), mode: Strip::KeepPairs, want: Str::lit("[x](u 't')") }, StripCase { label: Str::lit("nested paren"), input: Str::lit("[x](u (t\x1b))"), mode: Strip::KeepPairs, want: Str::lit("[x](u (t))") }, StripCase { label: Str::lit("double esc paren"), input: Str::lit("[x](u\x1b\x1b)"), mode: Strip::KeepPairs, want: Str::lit("[x](u)") }, StripCase { label: Str::lit("paren then pair"), input: Str::lit("a\x1b)\x1b7"), mode: Strip::KeepPairs, want: Str::lit("a)\x1b7") }, StripCase { label: Str::lit("open paren before csi"), input: Str::lit("b\x1b(\x1b[0mXYZ"), mode: Strip::KeepPairs, want: Str::lit("bXYZ") }, StripCase { label: Str::lit("open paren eof"), input: Str::lit("b\x1b("), mode: Strip::KeepPairs, want: Str::lit("b") }, StripCase { label: Str::lit("complete (B"), input: Str::lit("a\x1b(Bb"), mode: Strip::KeepPairs, want: Str::lit("ab") }, StripCase { label: Str::lit("complete )0"), input: Str::lit("a\x1b)0b"), mode: Strip::KeepPairs, want: Str::lit("ab") }, StripCase { label: Str::lit("complete )~"), input: Str::lit("a\x1b)~b"), mode: Strip::KeepPairs, want: Str::lit("ab") }, StripCase { label: Str::lit("complete dquote p"), input: Str::lit("a\x1b\"pb"), mode: Strip::KeepPairs, want: Str::lit("ab") }, StripCase { label: Str::lit("complete ) SP m"), input: Str::lit("[x](u\x1b) more"), mode: Strip::KeepPairs, want: Str::lit("[x](uore") }];
for case in cases.iter() {
assert_strip_bytes(&case.label, case.input.as_bytes(), case.mode, case.want.as_bytes());
}
assert_strip_bytes("angle pair", b"[x](<\x07\x1b>)", Strip::KeepPairs, b"[x](<\x07\x1b>)");
// Strip.All still drops incomplete intermediates completely.
assert_strip_bytes("all drops paren", b"[x](u\x1b)", Strip::All, b"[x](u");
assert_strip_bytes("all drops dquote", b"[x](u \"t\x1b\")", Strip::All, b"[x](u \"t");
// Retaining ')' never lets a stray 0xC2 pair with a trailing 0x9B into a C1 control.
assert_strip_bytes("same-call c2 esc paren 9b", b"\xc2\x1b)\x9b", Strip::KeepPairs, b"\xef\xbf\xbd)\x9b");
let mut cross = Bytes::new();
let mut p: Pending = Pending::None;
strip_into(&[0xC2], &mut p, Strip::KeepPairs, &mut cross);
strip_into(b"\x1b)\x9b", &mut p, Strip::KeepPairs, &mut cross);
assert_pending_eq("cross-call c2 esc paren 9b", p, Pending::None);
assert_bytes_eq("cross-call c2 esc paren 9b", &cross, b"\xc2)\x9b");
// Cross the 24-byte find_link_closer threshold (scalar vs std.bytes.find_byte3) for all three
// closers (span is run_len + 6, so 17 and 18 give 23 and 24) and absent runs (span is run_len),
// with embedded C0 before and NUL/DEL after the closer.
let run_lens: [u64; 7] = [17, 18, 22, 23, 24, 25, 40];
for &run_len in run_lens.iter() {
for &closer in LINK_CLOSERS.iter() {
let mut input = Bytes::with_capacity((run_len + 12) as usize);
rt::push_bytes(&mut input, b"A\x1b\t");
push_repeated(&mut input, b' ', run_len);
rt::push_byte(&mut input, closer);
rt::push_bytes(&mut input, b"\x00!\x7f\n\x18Z");
assert_strip_both_modes(&rt::text(&[&"long inter len=", &run_len, &" closer=", &closer]), &input);
}
let mut absent = Bytes::with_capacity((run_len + 4) as usize);
rt::push_bytes(&mut absent, b"A\x1b");
push_repeated(&mut absent, b' ', run_len);
assert_strip_both_modes(&rt::text(&[&"long inter absent len=", &run_len]), &absent);
}
// Private helper clamps out-of-range upper bounds and reversed ranges.
assert!(find_link_closer(b"a", 0, 99) == 1, "{}", "find_link_closer clamp");
assert!(find_link_closer(b"a)b", 2, 1) == 1, "{}", "find_link_closer reversed");
Ok(())
});
}

#[test]
fn control_strings_abort_on_can_sub_stray_esc_and_non_st_c1_controls() {
rt::testing::check(|| {
// OSC aborted by CSI keeps visible text after the CSI instead of swallowing it.
assert!(sequence_end(b"\x1b]0;t\x1b[1mVIS\x07", 0) == 5, "{}", "osc aborted by csi");
assert_strip_bytes("osc abort vis", b"\x1b]0;t\x1b[1mVIS\x07", Strip::All, b"VIS\x07");
assert_strip_bytes("osc abort red", b"\x1b]0;t\x1b[31mred\x1b[0m", Strip::All, b"red");
// Multi-line carried Pending.Osc aborts on the next line's CSI rather than hiding the file.
let mut dst = Bytes::new();
let mut p: Pending = Pending::None;
strip_into(b"\x1b]0;t", &mut p, Strip::All, &mut dst);
assert_pending_eq("carried osc open", p, Pending::Osc);
strip_into(b"\x1b[31mred\x1b[0m", &mut p, Strip::All, &mut dst);
assert_pending_eq("carried osc aborted", p, Pending::None);
assert_bytes_eq("carried osc text", &dst, b"red");
// Trailing stray ESC at line end clears Pending and is stripped without swallowing next line.
dst.clear();
strip_into(b"\x1b]0;t\x1b", &mut p, Strip::All, &mut dst);
assert_pending_eq("trailing esc clears", p, Pending::None);
strip_into(b"ok", &mut p, Strip::All, &mut dst);
assert_pending_eq("after trailing esc", p, Pending::None);
assert_bytes_eq("after trailing esc text", &dst, b"ok");
// CAN (0x18) and SUB (0x1A) abort both OSC and DCS/APC (UntilSt) strings; 0x19 (EM) does not.
assert_strip_bytes("osc can", b"a\x1b]0;t\x18b", Strip::All, b"ab");
assert_strip_bytes("dcs sub", b"a\x1bPdcs\x1Ab", Strip::All, b"ab");
assert_strip_bytes("apc can", b"a\x1b_apc\x18b", Strip::All, b"ab");
assert_strip_bytes("osc em payload", b"a\x1b]0;hi\x19there\x07b", Strip::All, b"ab");
assert_strip_bytes("dcs em payload", b"a\x1bPdcs\x19payload\x1b\\b", Strip::All, b"ab");
// Non-ST C1 (0xC2 0x9B = CSI) inside OSC aborts the OSC and is stripped as CSI.
assert_strip_bytes("osc aborted by c1 csi", b"a\x1b]0\xc2\x9b31mb", Strip::All, b"ab");
// Multiple false-positive candidates (0x19, C2 7F, C2 A0, C2 A9) in the same 16-byte and
// 32-byte SIMD chunk must all be skipped before a real terminator in that same chunk.
let pads: [u64; 3] = [0, 12, 28];
for &pad in pads.iter() {
let mut s = Bytes::new();
rt::push_bytes(&mut s, b"\x1b]");
rt::push_bytes(&mut s, b"\x19\xc2\x7f\x19\xc2\xa0\xc2\xa9\x19\x07END");
push_repeated(&mut s, b'q', pad);
assert_strip_both_modes(&rt::text(&[&"multi fp osc pad=", &pad]), &s);
assert!(sequence_end(&s, 0) == 12, "{}", rt::text(&[&"multi fp seq_end pad=", &pad]));
}
// Direct string_end check at EOF and on a C1 ST terminator.
let mut sp: Pending = Pending::Osc;
assert!(string_end(b"abc", 3, &mut sp) == 3, "{}", "string_end at eof");
assert_pending_eq("string_end stays osc", sp, Pending::Osc);
assert!(string_end(b"x\x19\xc2\xa9\xc2\x9cY", 0, &mut sp) == 6, "{}", "string_end c1 st");
assert_pending_eq("string_end cleared", sp, Pending::None);
Ok(())
});
}

#[test]
fn csi_and_esc_sequences_ignore_nul_and_del_keep_executed_c0_and_abort_on_can_or_sub() {
rt::testing::check(|| {
let csi_nul: &[u8] = b"A\x1b[3\x001mB";
assert_strip_bytes("csi nul all", csi_nul, Strip::All, b"AB");
assert_strip_bytes("csi nul keep", csi_nul, Strip::KeepPairs, b"AB");
let csi_del: &[u8] = b"A\x1b[3\x7f1mX";
assert!(sequence_end(csi_del, 1) == 7, "{}", "csi del end");
assert_strip_bytes("csi del all", csi_del, Strip::All, b"AX");
assert_strip_bytes("csi del keep", csi_del, Strip::KeepPairs, b"AX");
let csi_bs: &[u8] = b"A\x1b[31\x08mB";
assert!(sequence_end(csi_bs, 1) == 7, "{}", "csi bs end");
assert_strip_bytes("csi bs all", csi_bs, Strip::All, b"A\x08B");
let esc_cr: &[u8] = b"A\x1b(\rBX";
assert!(sequence_end(esc_cr, 1) == 5, "{}", "esc cr end");
assert_strip_bytes("esc cr all", esc_cr, Strip::All, b"A\rX");
assert_strip_bytes("esc cr keep", esc_cr, Strip::KeepPairs, b"A\rX");
// CAN (0x18) and SUB (0x1A) abort CSI and ESC-intermediate cleanly.
// KeepPairs retains link-closing delimiters on CAN/SUB-cancelled intermediate runs.
// A second ESC ends the interrupted CSI before that ESC so the next CSI still strips.
// C0/DEL immediately after ESC precedes introducer dispatch (CSI/OSC/DCS) per VT500;
// executed C0 in ESC state is preserved, while control-string bodies stay stripped.
let cases: [StripCase; 24] = [StripCase { label: Str::lit("csi tab"), input: Str::lit("a\x1b[1\tmb"), mode: Strip::All, want: Str::lit("a\tb") }, StripCase { label: Str::lit("csi lf"), input: Str::lit("a\x1b[31\nmX"), mode: Strip::All, want: Str::lit("a\nX") }, StripCase { label: Str::lit("csi can"), input: Str::lit("a\x1b[31\x18mb"), mode: Strip::All, want: Str::lit("amb") }, StripCase { label: Str::lit("csi sub"), input: Str::lit("a\x1b[31\x1Amb"), mode: Strip::All, want: Str::lit("amb") }, StripCase { label: Str::lit("inter can"), input: Str::lit("a\x1b(\x18Bb"), mode: Strip::All, want: Str::lit("aBb") }, StripCase { label: Str::lit("inter sub"), input: Str::lit("a\x1b(\x1ABb"), mode: Strip::All, want: Str::lit("aBb") }, StripCase { label: Str::lit("keep paren can"), input: Str::lit("[x](u\x1b)\x18"), mode: Strip::KeepPairs, want: Str::lit("[x](u)") }, StripCase { label: Str::lit("keep paren sub"), input: Str::lit("[x](u\x1b)\x1a"), mode: Strip::KeepPairs, want: Str::lit("[x](u)") }, StripCase { label: Str::lit("keep dquote can"), input: Str::lit("[x](u\x1b\"\x18"), mode: Strip::KeepPairs, want: Str::lit("[x](u\"") }, StripCase { label: Str::lit("keep squote sub"), input: Str::lit("[x](u\x1b'\x1a"), mode: Strip::KeepPairs, want: Str::lit("[x](u'") }, StripCase { label: Str::lit("all paren can"), input: Str::lit("[x](u\x1b)\x18"), mode: Strip::All, want: Str::lit("[x](u") }, StripCase { label: Str::lit("keep tab paren can"), input: Str::lit("[x](u\x1b \t)\x18"), mode: Strip::KeepPairs, want: Str::lit("[x](u\t)") }, StripCase { label: Str::lit("csi interrupted by esc"), input: Str::lit("a\x1b[31\x1b[0mb"), mode: Strip::All, want: Str::lit("ab") }, StripCase { label: Str::lit("esc lf csi all"), input: Str::lit("a\x1b\n[31mX"), mode: Strip::All, want: Str::lit("a\nX") }, StripCase { label: Str::lit("esc lf csi keep"), input: Str::lit("a\x1b\n[31mX"), mode: Strip::KeepPairs, want: Str::lit("a\nX") }, StripCase { label: Str::lit("esc del osc"), input: Str::lit("a\x1b\x7f]0;t\x07X"), mode: Strip::All, want: Str::lit("aX") }, StripCase { label: Str::lit("osc body cr"), input: Str::lit("a\x1b]0;t\rb\x07X"), mode: Strip::All, want: Str::lit("aX") }, StripCase { label: Str::lit("esc cr dcs"), input: Str::lit("a\x1b\rPbody\x1b\\X"), mode: Strip::All, want: Str::lit("a\rX") }, StripCase { label: Str::lit("esc lf 7 keep"), input: Str::lit("a\x1b\n7X"), mode: Strip::KeepPairs, want: Str::lit("a\nX") }, StripCase { label: Str::lit("esc nul 7 keep"), input: Str::lit("a\x1b\x007X"), mode: Strip::KeepPairs, want: Str::lit("aX") }, StripCase { label: Str::lit("esc del 7 keep"), input: Str::lit("a\x1b\x7f7X"), mode: Strip::KeepPairs, want: Str::lit("aX") }, StripCase { label: Str::lit("esc lf can"), input: Str::lit("a\x1b\n\x18X"), mode: Strip::All, want: Str::lit("a\nX") }, StripCase { label: Str::lit("esc lf eof"), input: Str::lit("a\x1b\n"), mode: Strip::All, want: Str::lit("a\n") }, StripCase { label: Str::lit("esc nul eof"), input: Str::lit("a\x1b\x00"), mode: Strip::All, want: Str::lit("a") }];
for case in cases.iter() {
assert_strip_bytes(&case.label, case.input.as_bytes(), case.mode, case.want.as_bytes());
}
Ok(())
});
}

#[test]
fn exhaustive_256_byte_sweeps_match_independent_oracle_across_esc_csi_intermediate_and_string_states() {
rt::testing::check(|| {
let mut staged = Bytes::with_capacity(300);
rt::push_bytes(&mut staged, b"\x1b[0m\x1bXmZ");
push_distinct_plain(&mut staged, 280, 0);
for raw in 0u64..256 {
let byte = raw as u8;
let esc_seq: [u8; 4] = [0x1B, byte, b'm', b'Z'];
assert!(sequence_end(&esc_seq, 0) == oracle_sequence_end(&esc_seq, 0), "{}", rt::text(&[&"esc seq_end ", &raw]));
assert_strip_both_modes(&rt::text(&[&"esc ", &raw]), &esc_seq);
let csi_seq: [u8; 6] = [0x1B, b'[', b'3', byte, b'm', b'Z'];
assert!(sequence_end(&csi_seq, 0) == oracle_sequence_end(&csi_seq, 0), "{}", rt::text(&[&"csi seq_end ", &raw]));
assert_strip_both_modes(&rt::text(&[&"csi ", &raw]), &csi_seq);
let inter_open: [u8; 5] = [0x1B, b'(', byte, b'B', b'Z'];
assert!(sequence_end(&inter_open, 0) == oracle_sequence_end(&inter_open, 0), "{}", rt::text(&[&"inter( seq_end ", &raw]));
assert_strip_both_modes(&rt::text(&[&"inter( ", &raw]), &inter_open);
let inter_close: [u8; 5] = [0x1B, b')', byte, b'B', b'Z'];
assert!(sequence_end(&inter_close, 0) == oracle_sequence_end(&inter_close, 0), "{}", rt::text(&[&"inter) seq_end ", &raw]));
assert_strip_both_modes(&rt::text(&[&"inter) ", &raw]), &inter_close);
let osc_seq: [u8; 7] = [0x1B, b']', b'a', byte, b'b', 0x07, b'Z'];
assert!(sequence_end(&osc_seq, 0) == oracle_sequence_end(&osc_seq, 0), "{}", rt::text(&[&"osc seq_end ", &raw]));
assert_strip_both_modes(&rt::text(&[&"osc ", &raw]), &osc_seq);
let dcs_seq: [u8; 8] = [0x1B, b'P', b'a', byte, b'b', 0x1B, b'\\', b'Z'];
assert!(sequence_end(&dcs_seq, 0) == oracle_sequence_end(&dcs_seq, 0), "{}", rt::text(&[&"dcs seq_end ", &raw]));
assert_strip_both_modes(&rt::text(&[&"dcs ", &raw]), &dcs_seq);
// Same ESC + byte inside strip_into_staged's inline ESC loop (index 5 is right after ESC).
staged[5] = byte;
assert_strip_both_modes(&rt::text(&[&"staged esc ", &raw]), &staged);
}
// Staged inline ESC + intermediate (0x20..=0x2F) + representative third byte.
let thirds: [u8; 16] = [0x00, 0x08, 0x18, 0x19, 0x1A, 0x1B, 0x1F, 0x20, b')', b'"', b'\'', 0x2F, 0x30, 0x7E, 0x7F, 0x80];
for inter in 0x20u64..=0x2F {
staged[5] = inter as u8;
for &third in thirds.iter() {
staged[6] = third;
assert_strip_both_modes(&rt::text(&[&"staged inter=", &inter, &" third=", &third]), &staged);
}
}
Ok(())
});
}

#[test]
fn sequence_end_matches_independent_oracle_and_sequence_end_slow_across_simd_control_string_lanes() {
rt::testing::check(|| {
// Long OSC and DCS/SOS/PM/APC bodies with 0x19, 0xC2 0xA9, BEL, SUB, ESC \, and C1 ST placed
// across every offset 0..=80 (covering 16- and 32-byte SIMD boundaries).
for &intro in STRING_INTRODUCERS.iter() {
for length in 0u64..=80 {
let mut s = Bytes::with_capacity((length + 10) as usize);
rt::push_byte(&mut s, 0x1B);
rt::push_byte(&mut s, intro);
let body_n = if length >= 2 {
length - 2
} else {
length
};
for j in 0..body_n {
rt::push_byte(&mut s, if j % 17 == 0 {
0x19
} else {
b'z'
});
}
if length >= 2 {
rt::push_bytes(&mut s, b"\xc2\xa9");
}
rt::push_bytes(&mut s, b"\x1b\\END");
let sv = &s[..];
let e_st = sequence_end(sv, 0);
assert!(e_st == length + 4, "{}", rt::text(&[&"st end intro=", &intro, &" len=", &length]));
assert!(sequence_end_slow(sv, 0) == length + 4, "{}", rt::text(&[&"st slow intro=", &intro, &" len=", &length]));
assert_bytes_eq(&rt::text(&[&"st tail intro=", &intro, &" len=", &length]), &sv[e_st as usize..sv.len()], b"END");
assert_strip_both_modes(&rt::text(&[&"st strip intro=", &intro, &" len=", &length]), sv);
let mut c1 = Bytes::with_capacity((length + 10) as usize);
rt::push_bytes(&mut c1, &sv[..(length + 2) as usize]);
rt::push_bytes(&mut c1, b"\xc2\x9cEND");
let c1v = &c1[..];
let e_c1 = sequence_end(c1v, 0);
assert!(e_c1 == length + 4, "{}", rt::text(&[&"c1 end intro=", &intro, &" len=", &length]));
assert!(sequence_end_slow(c1v, 0) == length + 4, "{}", rt::text(&[&"c1 slow intro=", &intro, &" len=", &length]));
assert_bytes_eq(&rt::text(&[&"c1 tail intro=", &intro, &" len=", &length]), &c1v[e_c1 as usize..c1v.len()], b"END");
assert_strip_both_modes(&rt::text(&[&"c1 strip intro=", &intro, &" len=", &length]), c1v);
// BEL terminates only OSC (']'), not DCS/SOS/PM/APC.
let mut bel = Bytes::with_capacity((length + 12) as usize);
rt::push_bytes(&mut bel, &sv[..(length + 2) as usize]);
rt::push_bytes(&mut bel, b"\x07MID\x1aEND");
let bv = &bel[..];
let want_bel = if intro == b']' {
length + 3
} else {
length + 7
};
let e_bel = sequence_end(bv, 0);
assert!(e_bel == want_bel, "{}", rt::text(&[&"bel end intro=", &intro, &" len=", &length]));
assert!(sequence_end_slow(bv, 0) == want_bel, "{}", rt::text(&[&"bel slow intro=", &intro, &" len=", &length]));
let want_tail: &[u8] = if intro == b']' {
&b"MID\x1aEND"[..]
} else {
&b"END"[..]
};
assert_bytes_eq(&rt::text(&[&"bel tail intro=", &intro, &" len=", &length]), &bv[e_bel as usize..bv.len()], want_tail);
assert_strip_both_modes(&rt::text(&[&"bel strip intro=", &intro, &" len=", &length]), bv);
}
}
let samples: [SequenceCase; 8] = [SequenceCase { label: Str::lit("csi sgr"), input: Str::lit("\x1b[31;1mhi"), want: 7 }, SequenceCase { label: Str::lit("csi bs"), input: Str::lit("\x1b[31\x08mhi"), want: 6 }, SequenceCase { label: Str::lit("csi can"), input: Str::lit("\x1b[31\x18hi"), want: 5 }, SequenceCase { label: Str::lit("csi trunc"), input: Str::lit("\x1b[31"), want: 4 }, SequenceCase { label: Str::lit("esc pair"), input: Str::lit("\x1b7x"), want: 2 }, SequenceCase { label: Str::lit("esc inter"), input: Str::lit("\x1b)0x"), want: 3 }, SequenceCase { label: Str::lit("lone esc"), input: Str::lit("\x1b"), want: 1 }, SequenceCase { label: Str::lit("plain"), input: Str::lit("plain"), want: 0 }];
for sample in samples.iter() {
let bv = sample.input.as_bytes();
assert!(sequence_end(bv, 0) == sample.want, "{}", rt::text(&[&"sample ", &sample.label]));
assert!(oracle_sequence_end(bv, 0) == sample.want, "{}", rt::text(&[&"sample oracle ", &sample.label]));
if is_control(bv, 0) {
assert!(sequence_end_slow(bv, 0) == sample.want, "{}", rt::text(&[&"sample slow ", &sample.label]));
}
}
let c1_csi: &[u8] = b"\xc2\x9b31mx";
assert!(is_control(c1_csi, 0));
assert!(sequence_end(c1_csi, 0) == 5, "{}", "c1 csi fast");
assert!(sequence_end_slow(c1_csi, 0) == 5, "{}", "c1 csi slow");
let c1_plain: &[u8] = b"\xc2\xa9x";
assert!(!is_control(c1_plain, 0));
assert!(sequence_end(c1_plain, 0) == 0, "{}", "c1 plain");
Ok(())
});
}

#[test]
fn strip_into_matches_independent_oracle_across_distinct_byte_tiny_line_and_staged_lengths() {
rt::testing::check(|| {
// Distinct bytes across 0..=33 exercise every branch of push_tiny (16+16, 16, 8, 4, 2, 1) both
// for plain inputs and for strip_into_tiny's committed scratch tail.
for length in 0u64..=33 {
let plain = build_distinct_plain(length);
assert_strip_bytes(&rt::text(&[&"plain tiny len=", &length]), &plain, Strip::All, &plain);
let mut with_ctrl = Bytes::with_capacity((length + 4) as usize);
rt::push_bytes(&mut with_ctrl, b"\x1b[0m");
rt::push_bytes(&mut with_ctrl, &plain);
assert_strip_bytes(&rt::text(&[&"ctrl tiny len=", &length]), &with_ctrl, Strip::All, &plain);
}
// Length sweep 0..=300 placing controls, stray 0xC2, C1 CSI, and non-C1 0xC2 0xA9 across
// tiny (<= 64), line (65..=256), and staged (> 256) cuts with distinct background bytes.
let mut raw = build_distinct_plain(304);
for n in 0u64..=300 {
assert_strip_both_modes(&rt::text(&[&"plain n=", &n]), &(&raw)[..n as usize]);
let step: u64 = if n <= 72 || (n >= 248 && n <= 264) {
1
} else {
7
};
let mut at: u64 = 0;
while at < n {
raw[at as usize] = 0x1B;
if at + 3 < n {
raw[(at + 1) as usize] = b'[';
raw[(at + 2) as usize] = b'3';
raw[(at + 3) as usize] = b'm';
}
if at > 0 && (at & 1) == 1 {
raw[(at - 1) as usize] = 0xC2;
}
assert_strip_both_modes(&rt::text(&[&"esc n=", &n, &" at=", &at]), &(&raw)[..n as usize]);
raw[at as usize] = 0xC2;
if at + 1 < n {
raw[(at + 1) as usize] = if (at & 2) == 0 {
0x9B
} else {
0xA9
};
}
assert_strip_both_modes(&rt::text(&[&"c2 n=", &n, &" at=", &at]), &(&raw)[..n as usize]);
if at > 0 {
raw[(at - 1) as usize] = distinct_plain_byte(at - 1);
}
raw[at as usize] = distinct_plain_byte(at);
if at + 1 < n {
raw[(at + 1) as usize] = distinct_plain_byte(at + 1);
}
if at + 2 < n {
raw[(at + 2) as usize] = distinct_plain_byte(at + 2);
}
if at + 3 < n {
raw[(at + 3) as usize] = distinct_plain_byte(at + 3);
}
at += step;
}
}
Ok(())
});
}

#[test]
fn staged_path_handles_csi_simd_peel_long_csi_inline_strings_lane_31_c2_and_flush_boundaries() {
rt::testing::check(|| {
// 0xC2 0xC2 0x9B and 0xC2 0xC2 0x1B straddling a 32-byte boundary in line and staged buffers.
let mut s32 = Bytes::new();
s32.resize(30, b'x');
rt::push_bytes(&mut s32, b"\xc2\xc2\x9b31mZ");
s32.resize(120, b'y');
assert_strip_both_modes("line c2 c2 9b", &s32);
s32.resize(320, b'z');
assert_strip_both_modes("staged c2 c2 9b", &s32);
let mut s32_esc = Bytes::new();
s32_esc.resize(30, b'x');
rt::push_bytes(&mut s32_esc, b"\xc2\xc2\x1b[31mZ");
s32_esc.resize(320, b'z');
assert_strip_both_modes("staged c2 c2 esc", &s32_esc);
// Expanding stray-0xC2 runs (300 bytes in -> 500 bytes out in KeepPairs).
let mut expanding = Bytes::with_capacity(300);
for _ in 0u64..100 {
rt::push_bytes(&mut expanding, b"\xc2\x1b7");
}
let mut exp_out = Bytes::new();
let mut p: Pending = Pending::None;
strip_into(&expanding, &mut p, Strip::KeepPairs, &mut exp_out);
assert_pending_eq("expanding", p, Pending::None);
assert!(exp_out.len() == 500, "{}", "expanding len");
assert_strip_both_modes("expanding oracle", &expanding);
// ctrl == 0 lane-31 stray 0xC2 followed by ESC CSI, C1 CSI, and ESC 7 (slow path in KeepPairs).
let mut c2_edge = Bytes::new();
rt::push_bytes(&mut c2_edge, b"\x1b[m\xc2\xa9");
push_distinct_plain(&mut c2_edge, 29, 0);
rt::push_bytes(&mut c2_edge, b"\xc2\x1b[0m\xc2\xa9");
push_distinct_plain(&mut c2_edge, 29, 30);
rt::push_bytes(&mut c2_edge, b"\xc2\xc2\x9b31m\xc2\xa9");
push_distinct_plain(&mut c2_edge, 29, 60);
rt::push_bytes(&mut c2_edge, b"\xc2\x1b7Z");
push_distinct_plain(&mut c2_edge, 260, 90);
assert_strip_both_modes("lane-31 c2 edge", &c2_edge);
// Lane-0 C1 control (tz == 0) in strip_into_staged's 0xC2-resolved branch, with both non-empty
// (lead == 32) and empty (lead == 0) staging buffers and both plain and 0xC2 at lane 31.
// Guards against wrapping `tz - 1` into bit 31 of the 0xC2 mask and emitting a spurious U+FFFD.
let tz0_leads: [u64; 2] = [32, 0];
let tz0_lane31: [u8; 2] = [b'K', 0xC2];
for &lead in tz0_leads.iter() {
for &lane31 in tz0_lane31.iter() {
let mut tz0 = Bytes::with_capacity((lead + 310) as usize);
rt::push_bytes(&mut tz0, b"\x1b[0m");
push_distinct_plain(&mut tz0, lead, 0);
rt::push_bytes(&mut tz0, b"\xc2\x9b31m");
push_distinct_plain(&mut tz0, 26, 40);
rt::push_byte(&mut tz0, lane31);
rt::push_byte(&mut tz0, if lane31 == 0xC2 {
0xA9
} else {
b'L'
});
push_distinct_plain(&mut tz0, 260, 80);
let view = &tz0[..];
assert_strip_both_modes(&rt::text(&[&"staged tz0 c1 lead=", &lead, &" lane31=", &lane31]), view);
for &mode in ALL_MODES.iter() {
let mut got = Bytes::new();
let mut gen_ = Bytes::new();
let mut gp: Pending = Pending::None;
let mut sp: Pending = Pending::None;
strip_into(view, &mut gp, mode, &mut got);
strip_into_general(view, 0, &mut sp, matches!(mode, Strip::KeepPairs), &mut gen_);
let tag = rt::text(&[&"staged tz0 c1 vs general lead=", &lead, &" lane31=", &lane31, &" mode=", &mode_name(mode)]);
assert_pending_eq(&tag, gp, sp);
assert_bytes_eq(&tag, &got, &gen_);
}
}
}
// Dense SGR inner loop breaking at a non-ESC 0xC2 candidate (both 0xC2 0xA9 and 0xC2 0x9B).
let mut dense = Bytes::new();
rt::push_bytes(&mut dense, b"\x1b[1m");
for _ in 0u64..30 {
rt::push_bytes(&mut dense, b"\x1b[31mA\xc2\xa9B\x1b[0mC\xc2\x9b32mD\xc2\x1b)x\x1b7E");
}
assert!(dense.len() > 256);
assert_strip_both_modes("dense sgr", &dense);
// CSI SIMD peel (0..=4 scalar, 5..=36 u8x32) and try_csi_end_long (>= 37, multi-chunk + tail).
let param_lens: [u64; 29] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 16, 17, 25, 33, 34, 35, 36, 37, 38, 39, 40, 41, 49, 57, 68, 69, 70, 100, 105];
let ends: [u8; 10] = [b'@', b'm', b'~', 0x00, 0x08, 0x1F, 0x7F, 0x18, 0x1A, 0x80];
for &plen in param_lens.iter() {
for &term in ends.iter() {
let mut b = Bytes::with_capacity((plen + 300) as usize);
rt::push_bytes(&mut b, b"head\x1b[0m\x1b[");
for k in 0..plen {
rt::push_byte(&mut b, if k % 2 == 0 {
0x20
} else {
0x3F
});
}
rt::push_byte(&mut b, term);
rt::push_byte(&mut b, b'm');
push_distinct_plain(&mut b, 280, plen);
assert_strip_both_modes(&rt::text(&[&"csi peel plen=", &plen, &" term=", &term]), &b);
}
// Also via the C2-resolved branch in strip_into_staged with a preceding stray 0xC2.
let mut b2 = Bytes::with_capacity((plen + 300) as usize);
rt::push_bytes(&mut b2, b"\x1b[0m\xc2\xa9\xc2\x1b[");
push_repeated(&mut b2, b'2', plen);
rt::push_byte(&mut b2, if (plen & 1) == 0 {
b'm'
} else {
0x18
});
rt::push_byte(&mut b2, 0x9B);
push_distinct_plain(&mut b2, 280, 3);
assert_strip_both_modes(&rt::text(&[&"csi c2-branch plen=", &plen]), &b2);
}
// Truncated long CSI reaching EOF inside try_csi_end_long.
let mut trunc_csi = Bytes::with_capacity(320);
push_distinct_plain(&mut trunc_csi, 200, 0);
rt::push_bytes(&mut trunc_csi, b"\x1b[0m\x1b[");
push_repeated(&mut trunc_csi, b'1', 100);
assert_strip_both_modes("staged trunc long csi", &trunc_csi);
// scan_str_inline for all 5 introducers across 32-byte SIMD boundaries and terminators.
let str_lens: [u64; 8] = [0, 1, 30, 31, 32, 33, 64, 70];
for &intro in STRING_INTRODUCERS.iter() {
for &slen in str_lens.iter() {
for kind in 0u64..5 {
let mut b = Bytes::with_capacity((slen + 320) as usize);
rt::push_bytes(&mut b, b"\x1b[0m\x1b");
rt::push_byte(&mut b, intro);
{ let byte = b's'; push_repeated(&mut b, byte, slen) };
match kind {
0 => rt::push_bytes(&mut b, b"\x07MID\x1b\\"),
1 => rt::push_bytes(&mut b, b"\x1b\\"),
2 => rt::push_bytes(&mut b, b"\xc2\x9c"),
3 => rt::push_bytes(&mut b, b"\x19\xc2\xa9\x18"),
_ => {},
}
push_distinct_plain(&mut b, 280, slen);
assert_strip_both_modes(&rt::text(&[&"inline str intro=", &intro, &" len=", &slen, &" kind=", &kind]), &b);
}
}
}
// 128-byte plain copy loop with distinct bytes and ESC/C1 hits in each of the 4 32-byte lanes.
for lane in 0u64..4 {
let mut b = Bytes::with_capacity(500);
rt::push_bytes(&mut b, b"\x1b[0m");
push_distinct_plain(&mut b, 420, 0);
let pos = 4 + 32 + lane * 32 + 11;
b[pos as usize] = 0x1B;
b[(pos + 1) as usize] = b'7';
assert_strip_both_modes(&rt::text(&[&"staged 128b esc lane=", &lane]), &b);
b[pos as usize] = 0xC2;
b[(pos + 1) as usize] = 0x9B;
b[(pos + 2) as usize] = b'm';
assert_strip_both_modes(&rt::text(&[&"staged 128b c1 lane=", &lane]), &b);
}
// STAGE_PLAIN_LIMIT and STAGE_FLUSH boundary leads followed by ESC 7 pairs exercising the
// 64-byte wild-store slack in KeepPairs.
for &lead in [STAGE_PLAIN_LIMIT, STAGE_FLUSH - 1, STAGE_FLUSH, STAGE_FLUSH + 1].iter() {
let mut fb = Bytes::with_capacity((lead + 300) as usize);
rt::push_bytes(&mut fb, b"\x1b[0m");
push_distinct_plain(&mut fb, lead, 0);
for _ in 0u64..16 {
rt::push_bytes(&mut fb, b"\x1b7");
}
rt::push_bytes(&mut fb, b"\xc2\x1b[33m");
push_distinct_plain(&mut fb, 220, lead);
assert_strip_both_modes(&rt::text(&[&"flush lead=", &lead]), &fb);
}
// Align wpos to 96 via three 32-byte plain chunks and a full 32-byte chunk of empty-output
// CSI sequences so the next 32-byte copy plus 128-byte loop hits wpos == STAGE_PLAIN_LIMIT
// with 128 clean bytes ahead and fills the staging buffer to STAGE_CAPACITY before flushing.
let mut full_stage = Bytes::with_capacity((STAGE_CAPACITY + 256) as usize);
rt::push_bytes(&mut full_stage, b"\x1b[0m");
push_distinct_plain(&mut full_stage, 96, 0);
for _ in 0u64..8 {
rt::push_bytes(&mut full_stage, b"\x1b[0m");
}
push_distinct_plain(&mut full_stage, STAGE_PLAIN_LIMIT + 160, 96);
assert_strip_both_modes("stage plain limit full 128b copy", &full_stage);
// Multi-flush buffer and mixed inline ESC/intermediate/OSC/DCS/APC near STAGE_FLUSH.
let mut flush_b = Bytes::new();
rt::push_bytes(&mut flush_b, b"\x1b[0m");
push_distinct_plain(&mut flush_b, STAGE_FLUSH - 2, 0);
rt::push_bytes(&mut flush_b, b"\xc2\x1b[33m");
push_distinct_plain(&mut flush_b, 2210, 100);
assert_strip_both_modes("multi flush", &flush_b);
let near_flush = STAGE_FLUSH - 6;
let mut mixed = Bytes::with_capacity(2300);
rt::push_bytes(&mut mixed, b"\x1b[0m");
push_distinct_plain(&mut mixed, near_flush, 0);
rt::push_bytes(&mut mixed, b"\x1b7\x1b8\x1b(B\x1b)\x1b[0m\x1b)\x18\x1b\x22\x1a\x1b'\x80\x1b(\x1b\x1b");
rt::push_bytes(&mut mixed, b"\x1b]8;;https://ex.io/abc\x07L\x1b]8;;\x1b\\\x1bP\x19\xc2\xa9\x07dcs\x1b\\\x1b_apc\xc2\x9c");
push_distinct_plain(&mut mixed, 96, near_flush);
assert_strip_both_modes("mixed near flush", &mixed);
// Unterminated OSC carried out of the staged path.
let mut stg_osc = Bytes::new();
rt::push_bytes(&mut stg_osc, b"\x1b[0mhello\x1b)keep)z\x1b]0;unterminated");
stg_osc.resize(400, b'o');
assert_strip_both_modes("staged open osc", &stg_osc);
let mut p_check: Pending = Pending::None;
let mut tmp_out = Bytes::new();
strip_into(&stg_osc, &mut p_check, Strip::KeepPairs, &mut tmp_out);
assert_pending_eq("staged open osc state", p_check, Pending::Osc);
Ok(())
});
}

#[test]
fn strip_into_large_path_handles_16_kib_plain_tile_boundaries_and_all_c2_tiles() {
rt::testing::check(|| {
// Exact LARGE_THRESHOLD vs LARGE_THRESHOLD + 1 with distinct plain bytes.
for &length in [LARGE_THRESHOLD, LARGE_THRESHOLD + 1, LARGE_SAMPLE_LEN].iter() {
let plain = build_distinct_plain(length);
assert_strip_bytes(&rt::text(&[&"large plain len=", &length]), &plain, Strip::All, &plain);
}
// 0xC2 0xC2 0x9B straddling PLAIN_TILE inside a buffer above LARGE_THRESHOLD.
let tile_buf_len = if PLAIN_TILE + 64 > LARGE_SAMPLE_LEN {
PLAIN_TILE + 64
} else {
LARGE_SAMPLE_LEN
};
let mut big = Bytes::with_capacity(tile_buf_len as usize);
push_distinct_plain(&mut big, PLAIN_TILE - 2, 0);
rt::push_bytes(&mut big, b"\xc2\xc2\x9b0m!");
{ let count = tile_buf_len - big.len() as u64; push_distinct_plain(&mut big, count, PLAIN_TILE) };
assert_strip_both_modes("tile straddle c2 c2 9b", &big);
// Valid 0xC2 0xA9 and stray 0xC2 + ESC straddling PLAIN_TILE.
let mut utf8_tile = Bytes::with_capacity(tile_buf_len as usize);
push_distinct_plain(&mut utf8_tile, PLAIN_TILE - 1, 0);
rt::push_bytes(&mut utf8_tile, b"\xc2\xa9");
{ let count = tile_buf_len - utf8_tile.len() as u64; push_distinct_plain(&mut utf8_tile, count, PLAIN_TILE) };
assert_strip_bytes("tile straddle c2 a9", &utf8_tile, Strip::All, &utf8_tile);
let mut esc_tile = Bytes::with_capacity(tile_buf_len as usize);
push_distinct_plain(&mut esc_tile, PLAIN_TILE - 1, 0);
rt::push_bytes(&mut esc_tile, b"\xc2\x1b[0m!");
{ let count = tile_buf_len - esc_tile.len() as u64; push_distinct_plain(&mut esc_tile, count, PLAIN_TILE) };
assert_strip_both_modes("tile straddle c2 esc", &esc_tile);
// Entire first tile is 0xC2 bytes (triggers the hold-back-2 branch in strip_into_large).
for kind in 0u64..3 {
let mut tile_c2 = Bytes::with_capacity(tile_buf_len as usize);
push_repeated(&mut tile_c2, 0xC2, PLAIN_TILE);
match kind {
0 => rt::push_bytes(&mut tile_c2, b"\x9bm!"),
1 => rt::push_bytes(&mut tile_c2, b"\x1b[m!"),
_ => rt::push_bytes(&mut tile_c2, b"\xa9!"),
}
{ let count = tile_buf_len - tile_c2.len() as u64; push_distinct_plain(&mut tile_c2, count, 0) };
assert_strip_both_modes(&rt::text(&[&"all-c2 first tile kind=", &kind]), &tile_c2);
}
// All-0xC2 >32 KiB buffer ending with 0x9B m: last 0xC2 before C1 becomes U+FFFD.
let mut all_c2 = Bytes::with_capacity((LARGE_THRESHOLD + 2) as usize);
all_c2.resize(LARGE_THRESHOLD as usize, 0xC2);
rt::push_bytes(&mut all_c2, b"\x9bm");
let mut c2_out = Bytes::new();
let mut p: Pending = Pending::None;
strip_into(&all_c2, &mut p, Strip::All, &mut c2_out);
let cv = &c2_out[..];
assert_pending_eq("all-c2 32k", p, Pending::None);
assert!(cv.len() as u64 == LARGE_THRESHOLD + 1, "{}", "all-c2 32k len");
assert_bytes_eq("all-c2 32k tail", &cv[(LARGE_THRESHOLD - 3) as usize..cv.len()], b"\xc2\xef\xbf\xbd");
// Unterminated DCS at the tail of a >32 KiB buffer, resumed by a continuation chunk.
let mut lrg_dcs = Bytes::with_capacity((LARGE_SAMPLE_LEN + 40) as usize);
rt::push_bytes(&mut lrg_dcs, b"\x1b[0m");
lrg_dcs.resize(LARGE_SAMPLE_LEN as usize, b'p');
rt::push_bytes(&mut lrg_dcs, b"\x1bPunterminated_dcs_tail");
assert_strip_both_modes("large open dcs", &lrg_dcs);
let mut cont = Bytes::new();
cont.resize(40, b'd');
rt::push_bytes(&mut cont, b"\x19\xc2\xa9\x07still_in_dcs\x1b\\AFTER");
assert_strip_matches_oracle("cont dcs", &cont, Pending::UntilSt, Strip::All, PrefixKind::Empty);
assert_strip_matches_oracle("cont osc", &cont, Pending::Osc, Strip::All, PrefixKind::Empty);
Ok(())
});
}

#[test]
fn zero_allocation_budget_holds_for_scanning_and_pre_sized_strip_into_paths() {
rt::testing::check(|| {
assert!(budget_is_control(b"\x1b[0m", 0));
assert!(budget_is_control(b"a\xc2\x9b", 1));
assert!(!budget_is_control(b"a\xc2\xa9", 1));
assert!(!budget_is_control(b"", 0));
// find_control across scalar, SWAR, u8x16, u8x32, 256-byte far, and find_control_c2 paths.
assert!(budget_find_control(b"ab\x1bc", 0, 4) == 2, "{}", "budget find scalar");
assert!(budget_find_control(b"0123456789\x1b", 0, 11) == 10, "{}", "budget find swar");
assert!(budget_find_control(b"0123456789abcdef\xc2\x9b", 0, 18) == 16, "{}", "budget find u8x16");
let mut far = build_distinct_plain(400);
assert!(budget_find_control(&far, 0, 32) == 32, "{}", "budget find u8x32");
far[350] = 0x1B;
assert!(budget_find_control(&far, 0, 400) == 350, "{}", "budget find far");
let mut latin = build_latin1_pairs(200);
latin[191] = 0x9B;
assert!(budget_find_control(&latin, 0, 200) == 190, "{}", "budget find c2");
// sequence_end across plain, CSI, OSC, C1 DCS, and ESC-with-embedded-C0 slow path.
assert!(budget_sequence_end(b"hello", 0) == 0, "{}", "budget seq plain");
assert!(budget_sequence_end(b"\x1b[38;5;196mX", 0) == 11, "{}", "budget seq csi");
assert!(budget_sequence_end(b"\x1b]0;title\x07X", 0) == 10, "{}", "budget seq osc");
assert!(budget_sequence_end(b"\xc2\x90abc\xc2\x9cX", 0) == 7, "{}", "budget seq c1 dcs");
assert!(budget_sequence_end(b"\x1b\n[31mX", 0) == 6, "{}", "budget seq slow");
// strip_into with pre-sized dst across empty, 1-byte, tiny, line, staged, large, pending,
// trailing-0xC2 general, and expanding KeepPairs paths.
let mut dst = Bytes::with_capacity((LARGE_THRESHOLD + 64) as usize);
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
rt::push_byte(&mut dst, 0xC2);
budget_strip_into(b"\x1b[0m\x9bZ", &mut p, Strip::All, &mut dst);
assert_pending_eq("budget general p", p, Pending::None);
assert_bytes_eq("budget general", &dst, b"\xef\xbf\xbd\x9bZ");
let mut line = Bytes::with_capacity(120);
rt::push_bytes(&mut line, b"\x1b[1m");
push_repeated(&mut line, b'L', 100);
rt::push_bytes(&mut line, b"\x1b[0m");
dst.clear();
budget_strip_into(&line, &mut p, Strip::All, &mut dst);
assert_pending_eq("budget line p", p, Pending::None);
assert_bytes_eq("budget line", &dst, &(&line)[4..104]);
let mut staged = Bytes::with_capacity(320);
rt::push_bytes(&mut staged, b"\x1b[1m");
push_repeated(&mut staged, b'S', 300);
rt::push_bytes(&mut staged, b"\x1b]0;open");
dst.clear();
budget_strip_into(&staged, &mut p, Strip::All, &mut dst);
assert_pending_eq("budget staged p", p, Pending::Osc);
assert_bytes_eq("budget staged", &dst, &(&staged)[4..304]);
budget_strip_into(b"done\x07!", &mut p, Strip::All, &mut dst);
assert_pending_eq("budget pending p", p, Pending::None);
assert!(dst.len() == 301, "{}", "budget pending len");
assert_bytes_eq("budget pending prefix", &(&dst)[..300], &(&staged)[4..304]);
assert!((&dst)[300] == b'!', "{}", "budget pending tail");
let mut large = Bytes::with_capacity((LARGE_THRESHOLD + 16) as usize);
push_repeated(&mut large, b'G', LARGE_THRESHOLD);
rt::push_bytes(&mut large, b"\x1b[0m!");
dst.clear();
budget_strip_into(&large, &mut p, Strip::All, &mut dst);
assert_pending_eq("budget large p", p, Pending::None);
assert!(dst.len() as u64 == LARGE_THRESHOLD + 1, "{}", "budget large len");
assert_bytes_eq("budget large body", &(&dst)[..LARGE_THRESHOLD as usize], &(&large)[..LARGE_THRESHOLD as usize]);
assert!((&dst)[LARGE_THRESHOLD as usize] == b'!', "{}", "budget large tail");
Ok(())
});
}

// Seeded property tests
#[test]
fn seeded_biased_alphabet_streams_match_independent_oracle_across_all_size_tiers() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
for &size in SIZE_TIERS.iter() {
let input = draw_biased_bytes(&mut t, size);
let view = &input[..];
for &mode in ALL_MODES.iter() {
let mut out = Bytes::new();
let mut want = Bytes::new();
let mut p: Pending = Pending::None;
let mut oracle = Oracle::new(Pending::None, mode);
strip_into(view, &mut p, mode, &mut out);
oracle.strip_into(view, &mut want);
let tag = rt::text(&[&"tier=", &size, &" mode=", &mode_name(mode)]);
assert_pending_eq(&tag, p, oracle.pending);
assert_bytes_eq(&tag, &out, &want);
assert_output_sanitized(&tag, &out, mode);
}
if size <= 257 {
let initial = ALL_PENDING[t.pick(ALL_PENDING.len() as u64) as usize];
let prefix = ALL_PREFIXES[t.pick(ALL_PREFIXES.len() as u64) as usize];
let mode = ALL_MODES[t.pick(ALL_MODES.len() as u64) as usize];
assert_strip_matches_oracle(&rt::text(&[&"tier-state=", &size]), view, initial, mode, prefix);
}
}
// One buffer per seed crossing PLAIN_TILE and LARGE_THRESHOLD.
let mut large = Bytes::with_capacity(LARGE_SAMPLE_LEN as usize);
let tile_pattern = draw_biased_bytes(&mut t, 512);
while (large.len() as u64 + tile_pattern.len() as u64) <= LARGE_SAMPLE_LEN {
rt::push_bytes(&mut large, &tile_pattern);
}
let tail = draw_biased_bytes(&mut t, LARGE_SAMPLE_LEN - large.len() as u64);
rt::push_bytes(&mut large, &tail);
assert_strip_both_modes(&rt::text(&[&"tier=", &LARGE_SAMPLE_LEN]), &large);
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_structured_sequences_match_oracle_for_scanning_partition_and_every_truncation_cut() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
for trial in 0..SEEDED_STRUCTURED_TRIALS {
let stream = draw_structured_stream(&mut t, 1, 14);
let b = &stream[..];
let n = b.len() as u64;
// Offset-by-offset agreement and strict progress on controls.
for at in 0..=n {
let want_ctrl = oracle_is_control_in(b, at, n);
let got_ctrl = is_control(b, at);
assert!(got_ctrl == want_ctrl, "{}", rt::text(&[&"trial=", &trial, &" at=", &at, &" is_control"]));
let got_end = sequence_end(b, at);
let want_end = oracle_sequence_end(b, at);
assert!(got_end == want_end, "{}", rt::text(&[&"trial=", &trial, &" at=", &at, &" seq_end"]));
if want_ctrl {
assert!(got_end > at && got_end <= n, "{}", rt::text(&[&"trial=", &trial, &" at=", &at, &" progress end=", &got_end, &" n=", &n]));
} else {
assert!(got_end == at, "{}", rt::text(&[&"trial=", &trial, &" at=", &at, &" non-ctrl end"]));
}
}
// Partition walk with find_control + sequence_end matches oracle and terminates monotonically.
let mut cursor: u64 = 0;
while cursor < n {
let hit = find_control(b, cursor, n);
assert!(hit == ref_find_control(b, cursor, n), "{}", rt::text(&[&"trial=", &trial, &" cursor=", &cursor, &" find"]));
if hit == n {
break;
}
let next = sequence_end(b, hit);
assert!(next > hit, "{}", rt::text(&[&"trial=", &trial, &" hit=", &hit, &" non-advancing"]));
cursor = next;
}
// Every truncation cut matches the oracle and keeps single-call stripping idempotent.
for cut in 0..=n {
let prefix = &b[..cut as usize];
assert!(find_control(b, 0, cut) == ref_find_control(b, 0, cut), "{}", rt::text(&[&"trial=", &trial, &" cut=", &cut, &" find"]));
for &mode in ALL_MODES.iter() {
let mut out = Bytes::new();
let mut want = Bytes::new();
let mut p: Pending = Pending::None;
let mut oracle = Oracle::new(Pending::None, mode);
strip_into(prefix, &mut p, mode, &mut out);
oracle.strip_into(prefix, &mut want);
let tag = rt::text(&[&"trial=", &trial, &" cut=", &cut, &" mode=", &mode_name(mode)]);
assert_pending_eq(&tag, p, oracle.pending);
assert_bytes_eq(&tag, &out, &want);
assert_output_sanitized(&tag, &out, mode);
let mut again = Bytes::new();
let mut p2: Pending = Pending::None;
strip_into(&out, &mut p2, mode, &mut again);
assert_pending_eq(&rt::text(&[&tag, &" idempotent"]), p2, Pending::None);
assert_bytes_eq(&rt::text(&[&tag, &" idempotent"]), &again, &out);
}
}
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_arbitrary_and_mutated_byte_streams_preserve_find_control_and_strip_into_invariants() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
for trial in 0..SEEDED_MUTATION_TRIALS {
let buf = if t.bool() {
let length = t.uint_span(0, 600);
let mut raw = Bytes::with_capacity(length as usize);
for _ in 0..length {
rt::push_byte(&mut raw, t.uint_span(0, 255) as u8);
}
raw
} else {
let mut s = draw_structured_stream(&mut t, 2, 24);
if !s.is_empty() {
let edits = t.uint_span(1, 8);
for _ in 0..edits {
let idx = t.pick(s.len() as u64);
let kind = ALL_MUTATIONS[t.pick(ALL_MUTATIONS.len() as u64) as usize];
match kind {
MutationKind::ReplaceControl => s[idx as usize] = MUTATION_BYTES[t.pick(MUTATION_BYTES.len() as u64) as usize],
MutationKind::FlipBits => {
let mask = t.uint_span(1, 255) as u8;
s[idx as usize] = (&s)[idx as usize] ^ mask;
},
MutationKind::OverwriteC2 => s[idx as usize] = 0xC2,
}
}
}
s
};
let b = &buf[..];
let n = b.len() as u64;
for q in 0u64..8 {
let from = t.uint_span(0, n + 4);
let to = t.uint_span(0, n + 4);
assert!(find_control(b, from, to) == ref_find_control(b, from, to), "{}", rt::text(&[&"trial=", &trial, &" q=", &q, &" find(", &from, &",", &to, &")"]));
assert!(sequence_end(b, from) == oracle_sequence_end(b, from), "{}", rt::text(&[&"trial=", &trial, &" q=", &q, &" seq(", &from, &")"]));
}
assert_strip_both_modes(&rt::text(&[&"mut trial=", &trial, &" len=", &n]), b);
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_multi_chunk_splits_match_incremental_oracle_and_preserve_line_split_invariance() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
for trial in 0..SEEDED_CHUNK_TRIALS {
// Arbitrary chunk cuts (including empty chunks and split ST/C1) match the incremental oracle.
let stream = draw_structured_stream(&mut t, 4, 24);
let b = &stream[..];
for &mode in ALL_MODES.iter() {
let mut got = Bytes::new();
let mut want = Bytes::new();
let mut p: Pending = Pending::None;
let mut oracle = Oracle::new(Pending::None, mode);
let mut pos: u64 = 0;
let mut chunk_idx: u64 = 0;
while pos < b.len() as u64 {
let step = t.uint_span(0, 40);
let end = (pos + step).min(b.len() as u64);
strip_into(&b[pos as usize..end as usize], &mut p, mode, &mut got);
oracle.strip_into(&b[pos as usize..end as usize], &mut want);
let tag = rt::text(&[&"trial=", &trial, &" mode=", &mode_name(mode), &" chunk=", &chunk_idx, &" [", &pos, &",", &end, &")"]);
assert_pending_eq(&tag, p, oracle.pending);
assert_bytes_eq(&tag, &got, &want);
assert_output_sanitized(&tag, &got, mode);
pos = end;
chunk_idx += 1;
if step == 0 && chunk_idx > b.len() as u64 + 8 {
break;
}
}
}
// Line-boundary splits that obey the line-oriented contract equal single-call strip_into.
let lines = draw_line_safe_document(&mut t);
let mut joined = Bytes::new();
for line in lines.iter() {
rt::push_bytes(&mut joined, line);
}
for &mode in ALL_MODES.iter() {
let mut inc = Bytes::new();
let mut whole = Bytes::new();
let mut p_inc: Pending = Pending::None;
let mut p_whole: Pending = Pending::None;
for line in lines.iter() {
strip_into(line, &mut p_inc, mode, &mut inc);
}
strip_into(&joined, &mut p_whole, mode, &mut whole);
let tag = rt::text(&[&"line-split trial=", &trial, &" mode=", &mode_name(mode)]);
assert_pending_eq(&tag, p_inc, p_whole);
assert_bytes_eq(&tag, &inc, &whole);
}
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}
