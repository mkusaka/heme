//! `apps/bgrep/output/body.blood`.
use crate::*;

pub(crate) fn line_body_len(text: &[u8]) -> u64 {
if !text.is_empty() && text[text.len() - 1] == NL {
text.len() as u64 - 1
} else {
text.len() as u64
}
}

/// Length of `text` without its record terminator (`fmt.term`, else `\n`; and `\r` under `--crlf`).
pub(crate) fn line_body_len_opt(text: &[u8], fmt: Format) -> u64 {
let mut n: u64 = text.len() as u64;
if n > 0 && text[(n - 1) as usize] == fmt.term {
n -= 1;
}
if fmt.crlf && n > 0 && text[(n - 1) as usize] == 13 {
n -= 1;
}
n
}

pub(crate) fn exceeds_max_cols(text: &[u8], max_columns: Option<u64>) -> bool {
match max_columns {
Some(cap) => text.len() as u64 > cap,
None => false,
}
}

/// Collects leftmost-first byte `Captures` across `body` once per line when `tpl` names group > 0.
pub(crate) fn line_captures_for(body: &[u8], tpl: &str, e: &Engine) -> Vec<heme_regex::Captures> {
if heme_regex::template_needs_captures(tpl) {
if let Engine::Regex { matcher, .. } = e {
return heme_regex::pike_captures_all_bytes_raw(matcher, body);
}
}
Vec::new()
}

#[inline]
pub(crate) fn pcre_tpl_is_ident(b: u8) -> bool {
(b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z') || (b >= b'0' && b <= b'9') || b == b'_'
}

pub(crate) fn pcre_tpl_parse_index(key: &str) -> Option<u64> {
if key.is_empty() {
return None;
}
let mut val: u64 = 0;
for i in 0..key.len() as u64 {
let b: u8 = key.as_bytes()[i as usize];
if b < b'0' || b > b'9' {
return None;
}
let d: u64 = (b - b'0') as u64;
if val > (u64::MAX - d) / 10 {
return None;
}
val = val * 10 + d;
}
Some(val)
}

#[derive(Clone, Copy, Debug)]
pub struct PcreReplayCursor {
pub pos: u64,
pub has_last_ne: bool,
pub last_ne_end: u64,
}

pub(crate) fn pcre_replay_from(m: &heme_regex::PcreMatcher, body: &[u8], sm: Submatch, cur: &mut PcreReplayCursor) -> Option<Vec<Option<heme_regex::Span>>> {
while cur.pos <= sm.start {
match m.captures_at(body, cur.pos) {
None => break,
Some(cv) => {
if cv.is_empty() {
break;
}
let Some(sp0) = cv[0] else {
break;
};
let hi: u64 = if sp0.hi < sp0.lo {
sp0.lo
} else {
sp0.hi
};
if sp0.lo == hi {
if cur.has_last_ne && sp0.lo == cur.last_ne_end {
if cur.pos >= body.len() as u64 {
break;
}
cur.pos += 1;
continue;
}
let matched: bool = sp0.lo == sm.start && hi == sm.end;
let base: u64 = if hi > cur.pos {
hi
} else {
cur.pos
};
cur.pos = if base < body.len() as u64 {
base + 1
} else {
body.len() as u64 + 1
};
if matched {
return Some(cv);
}
} else {
let matched: bool = sp0.lo == sm.start && hi == sm.end;
cur.has_last_ne = true;
cur.last_ne_end = hi;
if hi > cur.pos {
cur.pos = hi;
} else if cur.pos < body.len() as u64 {
cur.pos += 1;
} else {
cur.pos = body.len() as u64 + 1;
}
if matched {
return Some(cv);
}
}
},
}
}
None
}

pub(crate) fn pcre_captures_for_span(m: &heme_regex::PcreMatcher, body: &[u8], sm: Submatch, cur: &mut PcreReplayCursor) -> Option<Vec<Option<heme_regex::Span>>> {
if !m.has_reset_start() {
let direct: Option<Vec<Option<heme_regex::Span>>> = m.captures_at(body, sm.start);
if let Some(cv) = &direct {
if !cv.is_empty() {
if let Some(sp0) = cv[0] {
if sp0.lo == sm.start && sp0.hi == sm.end {
return Some(rt::clone_vec(cv));
}
}
}
}
}
// Exact scan-order replay for `\K` matches whose pre-reset prefix starts before `sm.start`.
// Resumes from `cur` in O(L) across ascending matches; falls back to `0` on any miss/reset.
let from_zero: bool = cur.pos == 0 || cur.pos > sm.start;
if from_zero {
*cur = PcreReplayCursor { pos: 0, has_last_ne: false, last_ne_end: 0 };
}
match pcre_replay_from(m, body, sm, cur) {
Some(cv) => return Some(cv),
None => {},
}
if !from_zero {
*cur = PcreReplayCursor { pos: 0, has_last_ne: false, last_ne_end: 0 };
return pcre_replay_from(m, body, sm, cur);
}
None
}

pub(crate) fn pcre_push_cap_ref(out: &mut Bytes, body: &[u8], sm: Submatch, m: &heme_regex::PcreMatcher, caps_opt: &Option<Vec<Option<heme_regex::Span>>>, key: &str) {
let idx_opt: Option<u64> = match pcre_tpl_parse_index(key) {
Some(n) => Some(n),
None => match m.capture_index(key) {
Some(g) => Some(g as u64),
None => None,
},
};
if let Some(idx) = idx_opt {
if idx == 0 {
if sm.end <= body.len() as u64 {
rt::push_bytes(out, &body[sm.start as usize..sm.end as usize]);
}
} else if let Some(cv) = caps_opt {
if idx < cv.len() as u64 {
if let Some(sp) = cv[idx as usize] {
if sp.hi <= body.len() as u64 && sp.lo <= sp.hi {
rt::push_bytes(out, &body[sp.lo as usize..sp.hi as usize]);
}
}
}
}
}
}

/// Expands `tpl` for one PCRE match using `PcreMatcher.captures_at` + named capture map,
/// handling `$$`, `$0`, `$N`, `$name`, `${N}`, and `${name}` identically to `pkg/regex`.
pub(crate) fn push_expanded_pcre_match(out: &mut Bytes, body: &[u8], sm: Submatch, m: &heme_regex::PcreMatcher, tpl: &str, cur: &mut PcreReplayCursor) {
let caps_opt: Option<Vec<Option<heme_regex::Span>>> = pcre_captures_for_span(m, body, sm, cur);
let mut i: u64 = 0;
while i < tpl.len() as u64 {
let c: u8 = tpl.as_bytes()[i as usize];
if c != b'$' {
let start: u64 = i;
while i < tpl.len() as u64 && tpl.as_bytes()[i as usize] != b'$' {
i += 1;
}
rt::push_bytes(out, (&tpl[start as usize..i as usize]).as_bytes());
continue;
}
if i + 1 >= tpl.len() as u64 {
rt::push_byte(out, b'$');
break;
}
let nxt: u8 = tpl.as_bytes()[(i + 1) as usize];
if nxt == b'$' {
rt::push_byte(out, b'$');
i += 2;
continue;
}
if nxt == b'{' {
let mut k: u64 = i + 2;
while k < tpl.len() as u64 && pcre_tpl_is_ident(tpl.as_bytes()[k as usize]) {
k += 1;
}
if k > i + 2 && k < tpl.len() as u64 && tpl.as_bytes()[k as usize] == b'}' {
pcre_push_cap_ref(out, body, sm, m, &caps_opt, &tpl[(i + 2) as usize..k as usize]);
i = k + 1;
continue;
}
rt::push_byte(out, b'$');
i += 1;
continue;
}
if pcre_tpl_is_ident(nxt) {
let mut k: u64 = i + 2;
while k < tpl.len() as u64 && pcre_tpl_is_ident(tpl.as_bytes()[k as usize]) {
k += 1;
}
pcre_push_cap_ref(out, body, sm, m, &caps_opt, &tpl[(i + 1) as usize..k as usize]);
i = k;
continue;
}
rt::push_byte(out, b'$');
i += 1;
}
}

/// Expands `tpl` for submatch `idx` (`sm`) over raw `body` bytes via `pkg/regex` or `PcreMatcher`,
/// reusing `cur` across ascending matches so `\\K` replay stays linear.
pub fn push_expanded_match_cur(out: &mut Bytes, body: &[u8], sm: Submatch, idx: u64, caps: &Vec<heme_regex::Captures>, tpl: &str, e: &Engine, cur: &mut PcreReplayCursor) {
if idx < caps.len() as u64 {
heme_regex::expand_template_into(tpl, body, &caps[idx as usize], out);
} else if let Engine::Pcre { matcher, .. } = e {
if heme_regex::template_needs_captures(tpl) {
push_expanded_pcre_match(out, body, sm, matcher, tpl, cur);
} else {
heme_regex::expand_template_into(tpl, body, &heme_regex::Captures::span(sm.start, sm.end), out);
}
} else {
heme_regex::expand_template_into(tpl, body, &heme_regex::Captures::span(sm.start, sm.end), out);
}
}

pub(crate) fn push_line_term(out: &mut Bytes, fmt: Format) {
if fmt.crlf {
rt::push_byte(out, 13);
}
rt::push_byte(out, fmt.term);
}

pub(crate) fn finish_line_nl(out: &mut Bytes, text: &[u8], fmt: Format) {
if text.is_empty() || text[text.len() - 1] != fmt.term {
push_line_term(out, fmt);
}
}

pub(crate) fn push_omitted_line(out: &mut Bytes, kind: LineKind, match_count: u64, fmt: Format) {
if matches!(kind, LineKind::Match) {
if match_count > 0 {
rt::push_bytes(out, "[Omitted long line with ".as_bytes());
push_num(out, match_count);
rt::push_bytes(out, " matches]".as_bytes());
} else {
rt::push_bytes(out, "[Omitted long matching line]".as_bytes());
}
} else {
rt::push_bytes(out, "[Omitted long context line]".as_bytes());
}
push_line_term(out, fmt);
}

/// Byte offset of at most `max_col` UTF-8 scalars in `body`, always landing on a UTF-8 boundary
/// (matching ripgrep's `--max-columns-preview` truncation semantics).
pub(crate) fn preview_cut_pos(body: &[u8], max_col: u64) -> u64 {
let mut pos: u64 = 0;
let mut chars: u64 = 0;
while pos < body.len() as u64 && chars < max_col {
let b: u8 = body[pos as usize];
if b < 128 {
pos += 1;
} else {
let dec: DecodedScalar = decode_utf8_at(body, pos);
pos += if dec.width > 0 {
dec.width
} else {
1
};
if pos > body.len() as u64 {
pos = body.len() as u64;
}
}
chars += 1;
}
pos
}

pub(crate) fn push_preview_suffix(out: &mut Bytes, omitted_matches: Option<u64>, fmt: Format) {
match omitted_matches {
Some(rem) => {
rt::push_bytes(out, " [... ".as_bytes());
push_num(out, rem);
if rem == 1 {
rt::push_bytes(out, " more match]".as_bytes());
} else {
rt::push_bytes(out, " more matches]".as_bytes());
}
},
None => rt::push_bytes(out, " [... omitted end of long line]".as_bytes()),
}
push_line_term(out, fmt);
}

/// Renders a truncated `--max-columns-preview` line body with clipped ANSI highlights and exact
/// ripgrep suffix (`[... omitted end of long line]` or `[... N more match(es)]`).
pub(crate) fn push_preview_body(out: &mut Bytes, body: &[u8], subs: &[Submatch], kind: LineKind, fmt: Format, max_col: u64) {
let cut: u64 = preview_cut_pos(body, max_col);
let head = &body[..cut as usize];
if matches!(kind, LineKind::Context) || subs.is_empty() {
rt::push_bytes(out, head);
push_preview_suffix(out, None, fmt);
return;
}
let mut rem: u64 = 0;
for k in 0..subs.len() as u64 {
if subs[k as usize].start >= cut {
rem += 1;
}
}
if fmt.has_match_color() {
let mut at: u64 = 0;
let mut k: u64 = 0;
while k < subs.len() as u64 {
let sm: Submatch = subs[k as usize];
if sm.start >= cut {
break;
}
let hi: u64 = if sm.end > cut {
cut
} else {
sm.end
};
if hi <= sm.start {
k += 1;
continue;
}
if sm.start > at {
rt::push_bytes(out, &head[at as usize..sm.start as usize]);
}
let run_start: u64 = sm.start;
let mut run_end: u64 = hi;
k += 1;
while k < subs.len() as u64 {
let nxt: Submatch = subs[k as usize];
if nxt.start >= cut {
break;
}
let nhi: u64 = if nxt.end > cut {
cut
} else {
nxt.end
};
if nhi <= nxt.start {
k += 1;
continue;
}
if nxt.start == run_end {
run_end = nhi;
k += 1;
} else {
break;
}
}
push_color_open(out, fmt.colors.matched);
rt::push_bytes(out, &head[run_start as usize..run_end as usize]);
rt::push_bytes(out, ANSI_RESET.as_bytes());
at = run_end;
}
if at < cut {
rt::push_bytes(out, &head[at as usize..cut as usize]);
}
} else {
rt::push_bytes(out, head);
}
push_preview_suffix(out, Some(rem), fmt);
}

#[inline]
pub(crate) fn is_trim_ws(b: u8) -> bool {
b == b' ' || (b >= b'\t' && b <= b'\r')
}

/// `v` without leading ASCII whitespace (`--trim`, applied to one printed span).
pub(crate) fn ltrim_ascii_ws(v: &[u8]) -> &[u8] {
let mut i: u64 = 0;
while i < v.len() as u64 && is_trim_ws(v[i as usize]) {
i += 1;
}
&v[i as usize..v.len()]
}

/// Writes a line body, trimming leading ASCII whitespace first under `--trim` (submatch spans
/// shift with the text so highlighting stays aligned).
pub(crate) fn push_line_body(out: &mut Bytes, text: &[u8], subs: &[Submatch], kind: LineKind, fmt: Format, replace: &Option<Str>, e: &Engine) {
if !fmt.trim {
return push_line_body_trimmed(out, text, subs, kind, fmt, replace, e);
}
if let Some(tpl) = replace && !subs.is_empty() {
return push_replaced_line_trimmed(out, text, subs, kind, fmt, tpl, e);
}
let body_end: u64 = line_body_len_opt(text, fmt);
let mut cut: u64 = 0;
while cut < body_end && is_trim_ws(text[cut as usize]) {
cut += 1;
}
if cut == 0 {
return push_line_body_trimmed(out, text, subs, kind, fmt, replace, e);
}
let shifted: Vec<Submatch> = shift_submatches(subs, cut);
push_line_body_trimmed(out, &text[cut as usize..text.len()], &shifted, kind, fmt, replace, e);
}

pub(crate) fn replace_line_with_spans(body: &[u8], subs: &[Submatch], caps: &Vec<heme_regex::Captures>, tpl: &str, e: &Engine) -> (Bytes, Vec<Submatch>) {
let mut plain: Bytes = Bytes::with_capacity(body.len() + tpl.len());
let mut rep_subs: Vec<Submatch> = Vec::with_capacity(subs.len());
let mut at: u64 = 0;
let mut pcre_cur: PcreReplayCursor = PcreReplayCursor { pos: 0, has_last_ne: false, last_ne_end: 0 };
for k in 0..subs.len() as u64 {
let sm: Submatch = subs[k as usize];
if sm.start > at {
rt::push_bytes(&mut plain, &body[at as usize..sm.start as usize]);
}
let rs: u64 = plain.len() as u64;
push_expanded_match_cur(&mut plain, body, sm, k, caps, tpl, e, &mut pcre_cur);
rep_subs.push(Submatch { start: rs, end: plain.len() as u64 });
at = sm.end;
}
if at < body.len() as u64 {
rt::push_bytes(&mut plain, &body[at as usize..body.len()]);
}
(plain, rep_subs)
}

/// Appends `body` with each non-empty `subs` range highlighted when match color is enabled.
/// `subs` must be sorted, non-overlapping, and bounded by `body.len`.
pub(crate) fn push_colored_spans(out: &mut Bytes, body: &[u8], subs: &[Submatch], fmt: Format) {
if !fmt.has_match_color() {
rt::push_bytes(out, body);
return;
}
let mut at: u64 = 0;
for k in 0..subs.len() as u64 {
let sm: Submatch = subs[k as usize];
if sm.start > at {
rt::push_bytes(out, &body[at as usize..sm.start as usize]);
}
if sm.end > sm.start {
push_color_open(out, fmt.colors.matched);
rt::push_bytes(out, &body[sm.start as usize..sm.end as usize]);
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
at = sm.end;
}
if at < body.len() as u64 {
rt::push_bytes(out, &body[at as usize..body.len()]);
}
}

/// Writes a `-r` replaced line under `--trim`: replacement runs over the original untrimmed body
/// (so `^\s+(\w+)` captures still see the indentation), then leading ASCII whitespace is removed
/// from the result, matching `rg --trim -r`.
pub(crate) fn push_replaced_line_trimmed(out: &mut Bytes, text: &[u8], subs: &[Submatch], kind: LineKind, fmt: Format, tpl: &str, e: &Engine) {
let body = &text[..line_body_len_opt(text, fmt) as usize];
let suffix = &text[body.len()..text.len()];
let caps: Vec<heme_regex::Captures> = line_captures_for(body, tpl, e);
let (plain, rep_subs) = replace_line_with_spans(body, subs, &caps, tpl, e);
let pv_all = &plain[..];
let mut cut: u64 = 0;
while cut < pv_all.len() as u64 && is_trim_ws(pv_all[cut as usize]) {
cut += 1;
}
let pv = &pv_all[cut as usize..pv_all.len()];
let adj: Vec<Submatch> = shift_submatches(&rep_subs, cut);
if let Some(max_col) = fmt.max_columns {
if pv.len() as u64 + suffix.len() as u64 > max_col {
if fmt.max_columns_preview {
push_preview_body(out, pv, &adj, kind, fmt, max_col);
} else {
push_omitted_line(out, kind, subs.len() as u64, fmt);
}
return;
}
}
push_colored_spans(out, pv, &adj, fmt);
if !suffix.is_empty() {
rt::push_bytes(out, suffix);
}
finish_line_nl(out, suffix, fmt);
}

/// Writes a line's bytes with optional `-M` omission, optional `-r` replacement, and optional
/// bold-red match highlighting, ending with a newline (or `\r\n` under `--crlf`) when needed.
pub(crate) fn push_line_body_trimmed(out: &mut Bytes, text: &[u8], subs: &[Submatch], kind: LineKind, fmt: Format, replace: &Option<Str>, e: &Engine) {
match replace {
Some(tpl) => {
if subs.is_empty() {
if let Some(max_col) = fmt.max_columns {
if text.len() as u64 > max_col {
if fmt.max_columns_preview {
push_preview_body(out, &text[..line_body_len_opt(text, fmt) as usize], subs, kind, fmt, max_col);
} else {
push_omitted_line(out, kind, 0, fmt);
}
return;
}
}
rt::push_bytes(out, text);
finish_line_nl(out, text, fmt);
return;
}
let body = &text[..line_body_len_opt(text, fmt) as usize];
let suffix = &text[body.len()..text.len()];
let nl_len: u64 = suffix.len() as u64;
let caps: Vec<heme_regex::Captures> = line_captures_for(body, tpl, e);
let mut tmp: Bytes = Bytes::new();
if let Some(max_col) = fmt.max_columns {
let (plain, rep_subs) = replace_line_with_spans(body, subs, &caps, tpl, e);
if plain.len() as u64 + nl_len > max_col {
if fmt.max_columns_preview {
push_preview_body(out, &plain, &rep_subs, kind, fmt, max_col);
} else {
push_omitted_line(out, kind, subs.len() as u64, fmt);
}
} else {
push_colored_spans(out, &plain, &rep_subs, fmt);
if !suffix.is_empty() {
rt::push_bytes(out, suffix);
}
finish_line_nl(out, suffix, fmt);
}
return;
}
let mcol: bool = fmt.has_match_color();
let mut at: u64 = 0;
let mut in_color: bool = false;
let mut pcre_cur: PcreReplayCursor = PcreReplayCursor { pos: 0, has_last_ne: false, last_ne_end: 0 };
for k in 0..subs.len() as u64 {
let sm: Submatch = subs[k as usize];
if sm.start > at {
if in_color {
rt::push_bytes(out, ANSI_RESET.as_bytes());
in_color = false;
}
rt::push_bytes(out, &body[at as usize..sm.start as usize]);
}
if mcol {
tmp.clear();
push_expanded_match_cur(&mut tmp, body, sm, k, &caps, tpl, e, &mut pcre_cur);
if !tmp.is_empty() {
if !in_color {
push_color_open(out, fmt.colors.matched);
in_color = true;
}
rt::push_bytes(out, &tmp);
}
} else {
push_expanded_match_cur(out, body, sm, k, &caps, tpl, e, &mut pcre_cur);
}
at = sm.end;
}
if in_color {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
if at < body.len() as u64 {
rt::push_bytes(out, &body[at as usize..body.len()]);
}
if !suffix.is_empty() {
rt::push_bytes(out, suffix);
}
finish_line_nl(out, suffix, fmt);
},
None => {
if let Some(max_col) = fmt.max_columns {
if text.len() as u64 > max_col {
if fmt.max_columns_preview {
let body = &text[..line_body_len_opt(text, fmt) as usize];
push_preview_body(out, body, subs, kind, fmt, max_col);
} else {
push_omitted_line(out, kind, subs.len() as u64, fmt);
}
return;
}
}
let hcol: bool = matches!(kind, LineKind::Match) && fmt.has_highlight_color();
let mcol: bool = fmt.has_match_color();
if (mcol && !subs.is_empty()) || hcol {
let body_end: u64 = if hcol {
line_body_len_opt(text, fmt)
} else {
text.len() as u64
};
if hcol {
push_color_open(out, fmt.colors.highlight);
}
let mut at: u64 = 0;
let mut k: u64 = 0;
while mcol && k < subs.len() as u64 {
let sm: Submatch = subs[k as usize];
if sm.end <= sm.start || sm.end > body_end {
k += 1;
continue;
}
if sm.start > at {
rt::push_bytes(out, &text[at as usize..sm.start as usize]);
}
let run_start: u64 = sm.start;
let mut run_end: u64 = sm.end;
k += 1;
while k < subs.len() as u64 {
let nxt: Submatch = subs[k as usize];
if nxt.end <= nxt.start || nxt.end > body_end {
k += 1;
continue;
}
if nxt.start == run_end {
run_end = nxt.end;
k += 1;
} else {
break;
}
}
push_color_open(out, fmt.colors.matched);
rt::push_bytes(out, &text[run_start as usize..run_end as usize]);
if hcol {
push_color_open(out, fmt.colors.highlight);
} else {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
at = run_end;
}
if at < body_end {
rt::push_bytes(out, &text[at as usize..body_end as usize]);
}
if hcol {
rt::push_bytes(out, ANSI_RESET.as_bytes());
if body_end < text.len() as u64 {
rt::push_bytes(out, &text[body_end as usize..text.len()]);
}
}
} else {
rt::push_bytes(out, text);
}
finish_line_nl(out, text, fmt);
},
}
}
