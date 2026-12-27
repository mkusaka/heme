//! `apps/bcsv/ops/ops.blood`.
use crate::*;

/// Exact powers of 10 in IEEE 754 `f64` (`10^0 .. 10^15`, all representable with 0 ULP error).
pub(crate) const POW10_F64: [f64; 16] = [1.0, 10.0, 100.0, 1000.0, 10000.0, 100000.0, 1000000.0, 10000000.0, 100000000.0, 1000000000.0, 10000000000.0, 100000000000.0, 1000000000000.0, 10000000000000.0, 100000000000000.0, 1000000000000000.0];

#[derive(Clone, Copy, Debug)]
pub enum FilterOp {
Eq,
Ne,
Contains,
Gt,
Lt,
Ge,
Le,
}

pub fn parse_filter_op(op: &str) -> Result<FilterOp, Fault> {
if op == "==" {
Ok(FilterOp::Eq)
} else if op == "!=" {
Ok(FilterOp::Ne)
} else if op == "contains" {
Ok(FilterOp::Contains)
} else if op == ">" {
Ok(FilterOp::Gt)
} else if op == "<" {
Ok(FilterOp::Lt)
} else if op == ">=" {
Ok(FilterOp::Ge)
} else if op == "<=" {
Ok(FilterOp::Le)
} else {
Err(Fault::Usage(rt::text(&[&"unknown operator '", &op, &"' (expected ==, !=, contains, >, <, >=, or <=)"])))
}
}

#[derive(Clone, Copy, Debug)]
pub enum QuoteHint {
NoQuote,
HasQuote,
}

pub fn quote_hint_of(s: &str, qch: u8) -> QuoteHint {
for i in 0..s.len() as u64 {
if s.as_bytes()[i as usize] == qch {
return QuoteHint::HasQuote;
}
}
QuoteHint::NoQuote
}

pub(crate) fn find_header_col(name: &str, data: &[u8], hdr: &Vec<heme_csv_lib::FieldSpan>, in_opts: heme_csv_lib::Options, scratch: &mut Bytes) -> Option<u64> {
let hint: QuoteHint = quote_hint_of(name, in_opts.quote);
for j in 0..hdr.len() as u64 {
let s = hdr[j as usize];
if span_eq_hint(data, s.start, s.end, matches!(s.quoting, heme_csv_lib::Quoting::Escaped), in_opts, scratch, name, hint) {
return Some(j);
}
}
None
}

/// Append decoded header or diagnostic bytes on a single line without raw tabs or line breaks,
/// escaping `\`, `\t`, `\n`, and `\r` as `\\`, `\t`, `\n`, and `\r`.
pub fn write_header_escaped(out: &mut Out, raw: &[u8]) {
let mut at: u64 = 0;
while at < raw.len() as u64 {
let b = raw[at as usize];
if b == b'\\' || b == b'\t' || b == b'\n' || b == b'\r' {
out.push_byte(b'\\');
let tag: u8 = if b == b'\t' {
b't'
} else if b == b'\n' {
b'n'
} else if b == b'\r' {
b'r'
} else {
b'\\'
};
out.push_byte(tag);
at += 1;
} else {
let mut stop = at + 1;
while stop < raw.len() as u64 {
let c = raw[stop as usize];
if c == b'\\' || c == b'\t' || c == b'\n' || c == b'\r' {
break;
}
stop += 1;
}
out.append(raw, at, stop - at);
at = stop;
}
}
}

/// Decode one CSV header span (`""` or custom `-q` collapsed) and write it without raw control breaks.
pub fn write_header_span(out: &mut Out, data: &[u8], sp: heme_csv_lib::FieldSpan, in_opts: heme_csv_lib::Options, scratch: &mut Bytes) {
if matches!(sp.quoting, heme_csv_lib::Quoting::Escaped) {
heme_csv_lib::unescape_into(data, in_opts, sp.start, sp.end, scratch);
write_header_escaped(out, scratch);
} else {
write_header_escaped(out, sp.slice(data));
}
}

pub(crate) fn diag_selector(s: &str) -> Str {
let mut out = Out::empty();
write_header_escaped(&mut out, s.as_bytes());
bytes_to_str(out.view()).unwrap_or_default()
}

pub(crate) fn trim_space_bounds(s: &str) -> (u64, u64) {
let mut lo: u64 = 0;
let mut hi = s.len() as u64;
while lo < hi && s.as_bytes()[lo as usize] == b' ' {
lo += 1;
}
while hi > lo && s.as_bytes()[(hi - 1) as usize] == b' ' {
hi -= 1;
}
(lo, hi)
}

pub(crate) fn is_ascii_digits(s: &str) -> bool {
if s.is_empty() {
return false;
}
for i in 0..s.len() as u64 {
let c = s.as_bytes()[i as usize];
if c < b'0' || c > b'9' {
return false;
}
}
true
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SelectorKind {
Plain,
QuotedName,
}

pub(crate) fn resolve_index(tok: &str, col_count: Option<u64>) -> Result<u64, Fault> {
let n = match rt::num::parse_u64(tok) { Ok(v) => v, Err(_) => return Err(Fault::Usage(rt::text(&[&"column index '", &tok, &"' is too large"]))) };
if n == 0 {
return Err(Fault::Usage(Str::lit("column indices are 1-based (got 0)")));
}
if let Some(max_c) = col_count && n > max_c {
if max_c == 0 {
return Err(Fault::Usage(rt::text(&[&"column index ", &n, &" out of range (0 columns)"])));
}
return Err(Fault::Usage(rt::text(&[&"column index ", &n, &" out of range (1..=", &max_c, &")"])));
}
Ok(n - 1)
}

pub(crate) fn resolve_named_col(name: &str, data: &[u8], hdr: &Vec<heme_csv_lib::FieldSpan>, allow_names: bool, in_opts: heme_csv_lib::Options, scratch: &mut Bytes) -> Result<u64, Fault> {
if !allow_names {
return Err(Fault::Usage(rt::text(&[&"cannot reference column '", &diag_selector(name), &"' by name with --no-headers"])));
}
Ok(match find_header_col(name, data, hdr, in_opts, scratch) { Some(v) => v, None => return Err(Fault::Usage(rt::text(&[&"no column named '", &diag_selector(name), &"'"]))) })
}

pub(crate) fn resolve_selector_core(spec: &str, raw: &str, kind: SelectorKind, col_count: Option<u64>, allow_names: bool, use_map: bool, hdr_map: &Map<Str, u64>, data: &[u8], hdr: &Vec<heme_csv_lib::FieldSpan>, in_opts: heme_csv_lib::Options, scratch: &mut Bytes) -> Result<u64, Fault> {
let (lo, hi): (u64, u64) = if matches!(kind, SelectorKind::QuotedName) {
(0, raw.len() as u64)
} else {
if raw.is_empty() {
return Err(Fault::Usage(rt::text(&[&"empty column name in selector '", &diag_selector(spec), &"'"])));
}
let (a, b) = trim_space_bounds(raw);
if allow_names && b - a != raw.len() as u64 {
let hit = if use_map {
hdr_map.get_cloned(raw)
} else {
find_header_col(raw, data, hdr, in_opts, scratch)
};
if let Some(idx) = hit {
return Ok(idx);
}
}
if b == a {
return Err(Fault::Usage(rt::text(&[&"empty column name in selector '", &diag_selector(spec), &"'"])));
}
if is_ascii_digits(&raw[a as usize..b as usize]) {
return resolve_index(&raw[a as usize..b as usize], col_count);
}
(a, b)
};
if use_map {
if !allow_names {
return Err(Fault::Usage(rt::text(&[&"cannot reference column '", &diag_selector(&raw[lo as usize..hi as usize]), &"' by name with --no-headers"])));
}
return Ok(match hdr_map.get_cloned(&Str::from(&raw[lo as usize..hi as usize])) { Some(v) => v, None => return Err(Fault::Usage(rt::text(&[&"no column named '", &diag_selector(&raw[lo as usize..hi as usize]), &"'"]))) });
}
resolve_named_col(&raw[lo as usize..hi as usize], data, hdr, allow_names, in_opts, scratch)
}

pub(crate) fn resolve_selector(spec: &str, raw: &str, kind: SelectorKind, data: &[u8], hdr: &Vec<heme_csv_lib::FieldSpan>, col_count: Option<u64>, allow_names: bool, in_opts: heme_csv_lib::Options, scratch: &mut Bytes) -> Result<u64, Fault> {
let empty: Map<Str, u64> = rt::Map::new();
resolve_selector_core(spec, raw, kind, col_count, allow_names, false, &empty, data, hdr, in_opts, scratch)
}

pub(crate) fn build_header_index(data: &[u8], hdr: &Vec<heme_csv_lib::FieldSpan>, in_opts: heme_csv_lib::Options, scratch: &mut Bytes) -> Map<Str, u64> {
let mut idx: Map<Str, u64> = rt::Map::new();
for j in 0..hdr.len() as u64 {
let s = hdr[j as usize];
let bytes = if matches!(s.quoting, heme_csv_lib::Quoting::Escaped) {
heme_csv_lib::unescape_into(data, in_opts, s.start, s.end, scratch);
&scratch[..]
} else {
s.slice(data)
};
// Selectors are valid UTF-8 `str`, so invalid-UTF-8 header spans can never match them.
if let Some(decoded) = bytes_to_str(bytes).ok() {
if matches!(idx.get_view(&decoded), None) {
idx.insert(decoded.clone(), j);
}
}
}
idx
}

/// Resolve one decoded column selector (`1` or a single header name, with commas/quotes/newlines literal)
/// into a 0-based column index for single-column commands (`stats`, `filter`).
pub fn resolve_col(spec: &str, data: &[u8], hdr: &Vec<heme_csv_lib::FieldSpan>, col_count: Option<u64>, allow_names: bool, in_opts: heme_csv_lib::Options) -> Result<u64, Fault> {
let mut scratch = Bytes::with_capacity(64);
resolve_selector(spec, spec, SelectorKind::Plain, data, hdr, col_count, allow_names, in_opts, &mut scratch)
}

/// Resolve `1,3`, `name,other`, or CSV-quoted `"Cost, USD",other` into 0-based column indices,
/// checking bounds against `col_count` and reusing `pkg/csv`'s RFC 4180 record parser.
pub fn resolve_cols(spec: &str, data: &[u8], hdr: &Vec<heme_csv_lib::FieldSpan>, col_count: Option<u64>, allow_names: bool, in_opts: heme_csv_lib::Options) -> Result<Vec<u64>, Fault> {
if spec.is_empty() {
return Err(Fault::Usage(Str::lit("empty column name in selector ''")));
}
let sel_opts = heme_csv_lib::Options { delimiter: b',', quote: b'"', strict_quotes: true, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true };
let mut sel_spans: Vec<heme_csv_lib::FieldSpan> = Vec::new();
let step = match heme_csv_lib::parse_row(spec.as_bytes(), 0, sel_opts, 1, &mut sel_spans) { Ok(v) => v, Err(heme_csv_lib::Error::UnclosedQuote { .. }) => {
let shown = diag_selector(spec);
return Err(Fault::Usage(rt::text(&[&"unclosed quote in column selector '", &shown, &"'"])));
}, Err(heme_csv_lib::Error::BareQuote { .. }) => {
let shown = diag_selector(spec);
return Err(Fault::Usage(rt::text(&[&"unescaped quote in column selector '", &shown, &"' (wrap in '\"' and double inner '\"')"])));
}, Err(heme_csv_lib::Error::TrailingAfterQuote { .. }) => {
let shown = diag_selector(spec);
return Err(Fault::Usage(rt::text(&[&"text after closing quote in column selector '", &shown, &"'"])));
}, Err(heme_csv_lib::Error::FieldTooLarge { .. } | heme_csv_lib::Error::TooManyFields { .. }) => {
let shown = diag_selector(spec);
return Err(Fault::Usage(rt::text(&[&"column selector '", &shown, &"' exceeds CSV limits"])));
}, };
if matches!(step, None) || sel_spans.is_empty() {
let shown = diag_selector(spec);
return Err(Fault::Usage(rt::text(&[&"unquoted line break in column selector '", &shown, &"' (wrap multiline names in '\"')"])));
}
let last = sel_spans[sel_spans.len() - 1];
let consumed = if matches!(last.quoting, heme_csv_lib::Quoting::Plain) {
last.end
} else {
last.end + 1
};
if consumed != spec.len() as u64 {
let shown = diag_selector(spec);
return Err(Fault::Usage(rt::text(&[&"unquoted line break in column selector '", &shown, &"' (wrap multiline names in '\"')"])));
}
let mut cols: Vec<u64> = Vec::with_capacity(sel_spans.len());
let mut hdr_scratch = Bytes::with_capacity(64);
let mut sel_scratch = Bytes::new();
let use_map: bool = allow_names && sel_spans.len() > 8 && hdr.len() > 8;
let hdr_map: Map<Str, u64> = if use_map {
build_header_index(data, hdr, in_opts, &mut hdr_scratch)
} else {
rt::Map::new()
};
for &sp in sel_spans.iter() {
let kind = if matches!(sp.quoting, heme_csv_lib::Quoting::Plain) {
SelectorKind::Plain
} else {
SelectorKind::QuotedName
};
let col: u64 = if matches!(sp.quoting, heme_csv_lib::Quoting::Escaped) {
heme_csv_lib::unescape_into(spec.as_bytes(), sel_opts, sp.start, sp.end, &mut sel_scratch);
let dec = bytes_to_str(&sel_scratch).unwrap_or_default();
resolve_selector_core(spec, &dec, kind, col_count, allow_names, use_map, &hdr_map, data, hdr, in_opts, &mut hdr_scratch)?
} else {
resolve_selector_core(spec, &spec[sp.start as usize..sp.end as usize], kind, col_count, allow_names, use_map, &hdr_map, data, hdr, in_opts, &mut hdr_scratch)?
};
cols.push(col);
}
Ok(cols)
}

/// Whether data row `idx` is inside `--start`/`--len`.
pub fn in_window(idx: u64, start: u64, len: Option<u64>) -> bool {
if idx < start {
return false;
}
match len {
None => true,
Some(n) => idx - start < n,
}
}

/// Disambiguate header column names deterministically in `O(k)` time so `to-json` never silently
/// drops duplicate header columns: first occurrence keeps `name`; later duplicates take `name_2`,
/// `name_3`, ..., skipping any candidate already present as an original header or prior key.
/// Returns `BadUtf8.Invalid { line, at }` on the first non-UTF-8 header column.
pub fn disambiguate_headers(data: &[u8], hdr: &Vec<heme_csv_lib::FieldSpan>, in_opts: heme_csv_lib::Options) -> Result<Vec<Str>, BadUtf8> {
let k: u64 = hdr.len() as u64;
let mut raw_names: Vec<Str> = Vec::with_capacity(k as usize);
let mut used: Map<Str, u64> = rt::Map::new();
let mut scratch: Bytes = Bytes::with_capacity(64);
let mut cur_line: u64 = 1;
let mut prev_pos: u64 = if k > 0 {
hdr[0].start
} else {
0
};
for i in 0..k {
let sp: heme_csv_lib::FieldSpan = hdr[i as usize];
if sp.start > prev_pos {
cur_line += count_line_breaks(data, prev_pos, sp.start);
}
let name: Str = if matches!(sp.quoting, heme_csv_lib::Quoting::Escaped) {
heme_csv_lib::unescape_into(data, in_opts, sp.start, sp.end, &mut scratch);
let v = &scratch[..];
match bytes_to_str(v) { Ok(v) => v, Err(Malformed { at }) => {
let stop: u64 = if at <= v.len() as u64 {
at
} else {
v.len() as u64
};
return Err(BadUtf8::Invalid { line: cur_line + count_line_breaks(v, 0, stop), at });
}, }
} else {
match bytes_to_str(&data[sp.start as usize..sp.end as usize]) { Ok(v) => v, Err(Malformed { at }) => {
let stop: u64 = if sp.start + at <= sp.end {
sp.start + at
} else {
sp.end
};
return Err(BadUtf8::Invalid { line: cur_line + count_line_breaks(data, sp.start, stop), at });
}, }
};
prev_pos = sp.start;
if matches!(used.lookup_str(&name), None) {
used.insert_str_view(&name, 1);
}
raw_names.push(name);
}
let mut seen: Map<Str, u64> = rt::Map::new();
let mut out: Vec<Str> = Vec::with_capacity(k as usize);
for i in 0..k {
let name: Str = raw_names[i as usize].clone();
match seen.lookup_str(&name) {
None => {
seen.insert_str_view(&name, 2);
out.push(name);
},
Some(start_n) => {
let mut n: u64 = start_n;
let mut cand: Str = rt::text(&[&name, &"_", &n]);
while !matches!(used.lookup_str(&cand), None) {
n += 1;
cand = rt::text(&[&name, &"_", &n]);
}
used.insert_str_view(&cand, 1);
seen.insert_str_view(&name, n + 1);
out.push(cand);
},
}
}
Ok(out)
}

/// Build sorted deduplicated target columns `uniq` and output remap `remap` so `SelectSink`
/// captures only the `uniq.len()` selected columns in a single pass.
pub(crate) fn build_select_plan(cols: &Vec<u64>) -> (Vec<u64>, Vec<u64>) {
let n: u64 = cols.len() as u64;
let mut uniq: Vec<u64> = cols.iter().map(|&c| c).collect::<Vec<_>>();
rt::vec_::sort(&mut uniq);
rt::vec_::dedup(&mut uniq);
let mut remap: Vec<u64> = Vec::with_capacity(n as usize);
for i in 0..n {
let c: u64 = cols[i as usize];
let mut lo: u64 = 0;
let mut hi: u64 = uniq.len() as u64;
while lo < hi {
let mid: u64 = (lo + hi) >> 1;
if uniq[mid as usize] < c {
lo = mid + 1;
} else {
hi = mid;
}
}
remap.push(lo);
}
(uniq, remap)
}
