//! `apps/bgrep/output.blood`.
use crate::*;

/// What one output line is: the pattern matched it, or it sits beside a match as context.
#[derive(Clone, Copy, Debug)]
pub enum LineKind {
Match,
Context,
}

/// Which binary-file notice ripgrep prints.
#[derive(Clone, Copy, Debug)]
pub enum BinaryNotice {
Matches,
StoppedAfterMatch,
}

/// Whether a file heading is the first printed output or needs a separating blank line.
#[derive(Clone, Copy, Debug)]
pub enum HeadingGap {
First,
AfterFile,
}

/// Converts a `printed_any` flag to a typed [[HeadingGap]].
pub fn heading_gap(printed_any: bool) -> HeadingGap {
if printed_any {
HeadingGap::AfterFile
} else {
HeadingGap::First
}
}

/// Prefix, colour, and truncation toggles for human line rendering.
#[derive(Clone, Copy, Debug)]
pub struct Format {
pub color: bool,
pub show_path: bool,
pub show_line: bool,
pub null_sep: bool,
pub show_col: bool,
pub show_offset: bool,
pub crlf: bool,
/// The byte that ends one printed record: NUL under `--null-data`, else `\n`.
pub term: u8,
pub trim: bool,
pub max_columns: Option<u64>,
pub max_columns_preview: bool,
pub colors: ColorSpecs,
/// `--hyperlink-format default`: wraps printed paths in an OSC-8 `file://` link.
pub hyperlink: HyperlinkFormat,
}

impl Format {
#[inline]
pub fn has_match_color(self) -> bool {
self.color && !self.colors.matched.is_empty()
}
}

impl Format {
#[inline]
pub fn has_highlight_color(self) -> bool {
self.color && !self.colors.highlight.is_empty()
}
}

/// Whether output emits a file-path heading line above each file's matches instead of repeating
/// the path on every line.
#[inline]
pub fn use_heading(opts: &Options) -> bool {
opts.heading && !opts.json && !opts.vimgrep && matches!(opts.mode, Mode::Lines)
}

/// The byte that ends one printed record: NUL under `--null-data`, else `\n`. Inter-file gaps are
/// records too, so they use it as well rather than a stray newline.
pub fn record_term(opts: &Options) -> u8 {
if opts.null_data {
0
} else {
NL
}
}

/// Builds a line [[Format]] from `opts` and resolved `color` (suppressing per-line path when
/// heading mode prints the path once per file).
#[inline]
pub fn fmt_for(opts: &Options, color: bool) -> Format {
Format { color, show_path: opts.with_filename && !use_heading(opts), show_line: opts.line_number, null_sep: opts.null_sep, show_col: opts.column, show_offset: opts.byte_offset, crlf: opts.crlf, term: record_term(opts), trim: opts.trim, max_columns: opts.max_columns, max_columns_preview: opts.max_columns_preview, colors: opts.colors, hyperlink: opts.hyperlink }
}

/// The default colours ripgrep writes: path magenta, line number green, match bold red, then a reset.
pub const ANSI_RESET: &str = "\x1b[0m";

pub const ANSI_PATH: &str = "\x1b[0m\x1b[35m";

pub const ANSI_NUMBER: &str = "\x1b[0m\x1b[32m";

pub const ANSI_MATCH: &str = "\x1b[0m\x1b[1m\x1b[31m";

/// Appends one context-group separator line: `sep` (default `--`) unless `--no-context-separator`.
pub fn push_context_sep(out: &mut Bytes, sep: &Option<Str>, fmt: Format) {
if let Some(s) = sep {
rt::push_bytes(out, s.as_bytes());
push_line_term(out, fmt);
}
}

pub(crate) fn push_term_color_sgr(out: &mut Bytes, col: TermColor, fg: bool, intense: bool) {
match col {
TermColor::None => {},
TermColor::Ansi(code) => {
if intense {
rt::push_bytes(out, (if fg {
"\x1b[38;5;"
} else {
"\x1b[48;5;"
}).as_bytes());
rt::bytes::bytes_::push_u64(out, (code + 8) as u64);
rt::push_byte(out, 109);
} else {
rt::push_bytes(out, (if fg {
"\x1b[3"
} else {
"\x1b[4"
}).as_bytes());
rt::push_byte(out, 48 + code);
rt::push_byte(out, 109);
}
},
TermColor::Ansi256(code) => {
rt::push_bytes(out, (if fg {
"\x1b[38;5;"
} else {
"\x1b[48;5;"
}).as_bytes());
rt::bytes::bytes_::push_u64(out, code as u64);
rt::push_byte(out, 109);
},
TermColor::Rgb { r, g, b } => {
rt::push_bytes(out, (if fg {
"\x1b[38;2;"
} else {
"\x1b[48;2;"
}).as_bytes());
rt::bytes::bytes_::push_u64(out, r as u64);
rt::push_byte(out, 59);
rt::bytes::bytes_::push_u64(out, g as u64);
rt::push_byte(out, 59);
rt::bytes::bytes_::push_u64(out, b as u64);
rt::push_byte(out, 109);
},
}
}

/// Appends `termcolor::Ansi::set_color` SGR escape sequence for `spec`.
pub fn push_color_open(out: &mut Bytes, spec: ColorSpec) {
rt::push_bytes(out, ANSI_RESET.as_bytes());
if spec.bold {
rt::push_bytes(out, "\x1b[1m".as_bytes());
}
if spec.italic {
rt::push_bytes(out, "\x1b[3m".as_bytes());
}
if spec.underline {
rt::push_bytes(out, "\x1b[4m".as_bytes());
}
push_term_color_sgr(out, spec.fg, true, spec.intense);
push_term_color_sgr(out, spec.bg, false, spec.intense);
}

/// Counts visible (uncolored) output bytes in `data` for `--stats` accounting.
/// Returns `data.len` in O(1) when `!strip_ansi`; otherwise strips CSI SGR sequences (`\x1b[[0-9;]*m`).
pub fn stats_visible_len(data: &[u8], strip_ansi: bool) -> u64 {
if !strip_ansi || data.is_empty() {
return data.len() as u64;
}
let mut visible: u64 = 0;
let mut i: u64 = 0;
while i < data.len() as u64 {
let esc: u64 = rt::bytes::find_byte(data, i, data.len() as u64, 27);
visible += esc - i;
if esc >= data.len() as u64 {
break;
}
if esc + 2 < data.len() as u64 && data[(esc + 1) as usize] == 91 {
let mut k: u64 = esc + 2;
while k < data.len() as u64 && ((data[k as usize] >= 48 && data[k as usize] <= 57) || data[k as usize] == 59) {
k += 1;
}
if k < data.len() as u64 && data[k as usize] == 109 {
i = k + 1;
continue;
}
}
visible += 1;
i = esc + 1;
}
visible
}

/// Appends `x` in decimal.
pub fn push_num(out: &mut Bytes, x: u64) {
rt::bytes::bytes_::push_u64(out, x);
}

/// Appends the record terminator path and count lists share: `\r\n` under `--crlf`, else `\n`.
/// `--files` keeps its plain `\n` (its list predates line search), matching `ripgrep`.
pub fn push_list_term(out: &mut Bytes, opts: &Options) {
// `--null-data` ends every printed record with NUL (`--files` is a plain list and keeps `\n`).
if opts.null_data && !matches!(opts.mode, Mode::Files) {
rt::push_byte(out, 0);
return;
}
if opts.crlf && !matches!(opts.mode, Mode::Files) {
rt::push_byte(out, 13);
}
rt::push_byte(out, NL);
}

/// Writes `path` followed by NUL (`-0`) or the list terminator (`--files`, `-l`,
/// `--files-without-match`). `path` is the file's raw OS bytes, written exactly.
pub fn push_path(out: &mut Bytes, path: &[u8], opts: &Options, color: bool) {
if !color && matches!(opts.path_separator, None) {
rt::push_bytes(out, path);
} else {
push_path_display(out, path, opts.path_separator, fmt_for(opts, color));
}
if opts.null_sep {
rt::push_byte(out, 0);
} else {
push_list_term(out, opts);
}
}

/// Writes `path:count` (with NUL separator under `-0`), or `count` when `!opts.with_filename`,
/// through the list terminator.
pub fn push_count(out: &mut Bytes, path: &[u8], n: u64, opts: &Options, color: bool) {
if opts.with_filename {
push_path_display(out, path, opts.path_separator, fmt_for(opts, color));
rt::push_byte(out, if opts.null_sep {
0
} else {
58
});
}
rt::bytes::bytes_::push_u64(out, n);
push_list_term(out, opts);
}

/// Appends `path` as a coloured/plain heading terminated by `\n` (or `\0` under `-0`),
/// preceded by a blank line when `gap` is [[HeadingGap.AfterFile]]; when `!show_name` (`-I --heading`),
/// only the inter-file blank line is written.
pub fn push_heading(out: &mut Bytes, path: &[u8], fmt: Format, show_name: bool, gap: HeadingGap) {
if matches!(gap, HeadingGap::AfterFile) {
rt::push_byte(out, fmt.term);
}
if show_name {
push_path_styled(out, path, fmt);
if fmt.null_sep {
rt::push_byte(out, 0);
} else {
if fmt.crlf {
rt::push_byte(out, 13);
}
rt::push_byte(out, fmt.term);
}
}
}

/// Writes ripgrep's JSON `ArbitraryData` object: `{"text":"..."}` when `data` is valid UTF-8,
/// or `{"bytes":"<base64>"}` for invalid UTF-8 so byte offsets in `submatches` stay in bounds.
pub fn json_data(out: &mut Bytes, data: &[u8]) {
if rt::bytes::is_valid_utf8(data) {
bytes_reserve(out, data.len() as u64 + 12);
rt::push_bytes(out, "{\"text\":".as_bytes());
rt::json::push_str_bytes(out, data);
rt::push_byte(out, 125);
} else {
rt::push_bytes(out, "{\"bytes\":\"".as_bytes());
let mut b64: Str = Str::new();
rt::enc::push_base64(&mut b64, data, data.len() as u64, Base64::Standard);
rt::push_bytes(out, b64.as_bytes());
rt::push_bytes(out, "\"}".as_bytes());
}
}

/// Streams a JSON `ArbitraryData` object through `sink` directly to fd 1 once `data` outgrows one
/// cache-resident chunk, bypassing double-copying clean runs into `sink`, and returns exact bytes
/// written. A `\0` run escapes in one tight six-bytes-per-byte loop (a 64 MiB NUL line would
/// otherwise cost 64M `find_escape` calls), and invalid UTF-8 base64s in 48 KiB chunks (a multiple
/// of 3, so every chunk encodes without padding and RAM stays O(1) for any line length).
pub(crate) fn stream_json_data(sink: &mut Bytes, data: &[u8]) -> Result<u64, Errno> {
// A line this small costs less to escape into one `str` than to track run by run.
if data.len() < 4096 {
let before: u64 = sink.len() as u64;
json_data(sink, data);
return Ok(sink.len() as u64 - before);
}
if rt::bytes::is_valid_utf8(data) {
let mut n: u64 = 0;
rt::push_bytes(sink, "{\"text\":\"".as_bytes());
n += 9;
// One reserve for the whole loop: `push_str` never reallocates while flushing.
bytes_reserve(sink, OUT_CHUNK + 64);
let mut i: u64 = 0;
while i < data.len() as u64 {
let esc: u64 = rt::json::find_escape(data, i);
if esc > i {
let run = &data[i as usize..esc as usize];
write_bytes(sink, run)?;
n += run.len() as u64;
}
if esc >= data.len() as u64 {
break;
}
if data[esc as usize] == 0 {
// NUL (the classic binary-padding line) is the one escape worth batching.
let mut j: u64 = esc;
while j < data.len() as u64 && data[j as usize] == 0 {
rt::push_bytes(sink, "\\u0000".as_bytes());
n += 6;
j += 1;
if sink.len() as u64 >= OUT_CHUNK {
flush(sink)?;
}
}
i = j;
continue;
}
let eb: u64 = sink.len() as u64;
rt::json::push_escape_byte(sink, data[esc as usize]);
n += sink.len() as u64 - eb;
if sink.len() as u64 >= OUT_CHUNK {
flush(sink)?;
}
i = esc + 1;
}
rt::push_bytes(sink, "\"}".as_bytes());
n += 2;
if sink.len() as u64 >= OUT_CHUNK {
flush(sink)?;
}
return Ok(n);
}
// 49152 = 48 KiB is divisible by 3: each full chunk encodes to exactly 64 KiB of RFC 4648
// base64 with no padding, so only the final chunk can pad and memory stays O(1).
let mut n: u64 = 0;
rt::push_bytes(sink, "{\"bytes\":\"".as_bytes());
n += 10;
let mut at: u64 = 0;
while at < data.len() as u64 {
let take: u64 = if data.len() as u64 - at > 49152 {
49152
} else {
data.len() as u64 - at
};
let mut b64: Str = Str::new();
rt::enc::push_base64(&mut b64, &data[at as usize..(at + take) as usize], take, Base64::Standard);
rt::push_bytes(sink, b64.as_bytes());
n += b64.len() as u64;
at += take;
if sink.len() as u64 >= OUT_CHUNK {
flush(sink)?;
}
}
rt::push_bytes(sink, "\"}".as_bytes());
n += 2;
if sink.len() as u64 >= OUT_CHUNK {
flush(sink)?;
}
Ok(n)
}

/// Streams one huge JSON `match` record directly to fd 1 without growing `sink` to `text.len`,
/// returning exact bytes emitted for `bytes_printed` accounting.
pub fn stream_json_line_record(sink: &mut Bytes, path: &[u8], show_line: bool, number: u64, offset: u64, text: &[u8], subs: &[Submatch], replace: &Option<Str>, e: &Engine) -> Result<u64, Errno> {
let mut emitted: u64 = 0;
let b0: u64 = sink.len() as u64;
rt::push_bytes(sink, "{\"type\":\"match\",\"data\":{\"path\":".as_bytes());
json_data(sink, path);
rt::push_bytes(sink, ",\"lines\":".as_bytes());
emitted += sink.len() as u64 - b0;
emitted += stream_json_data(sink, text)?;
let b1: u64 = sink.len() as u64;
rt::push_bytes(sink, ",\"line_number\":".as_bytes());
if show_line {
push_num(sink, number);
} else {
rt::push_bytes(sink, "null".as_bytes());
}
rt::push_bytes(sink, ",\"absolute_offset\":".as_bytes());
push_num(sink, offset);
rt::push_bytes(sink, ",\"submatches\":[".as_bytes());
emitted += sink.len() as u64 - b1;
let body = &text[..line_body_len(text) as usize];
let caps: Vec<heme_regex::Captures> = match replace {
Some(tpl) => if !subs.is_empty() {
line_captures_for(body, tpl, e)
} else {
Vec::new()
},
None => Vec::new(),
};
let mut rep: Bytes = Bytes::new();
let mut pcre_cur: PcreReplayCursor = PcreReplayCursor { pos: 0, has_last_ne: false, last_ne_end: 0 };
for k in 0..subs.len() as u64 {
let sm: Submatch = subs[k as usize];
let bk: u64 = sink.len() as u64;
if k > 0 {
rt::push_byte(sink, b',');
}
rt::push_bytes(sink, "{\"match\":".as_bytes());
emitted += sink.len() as u64 - bk;
emitted += stream_json_data(sink, &text[sm.start as usize..sm.end as usize])?;
if let Some(tpl) = replace {
rep.clear();
push_expanded_match_cur(&mut rep, body, sm, k, &caps, tpl, e, &mut pcre_cur);
let br: u64 = sink.len() as u64;
rt::push_bytes(sink, ",\"replacement\":".as_bytes());
emitted += sink.len() as u64 - br;
emitted += stream_json_data(sink, &rep)?;
}
let be: u64 = sink.len() as u64;
rt::push_bytes(sink, ",\"start\":".as_bytes());
push_num(sink, sm.start);
rt::push_bytes(sink, ",\"end\":".as_bytes());
push_num(sink, sm.end);
rt::push_byte(sink, 125);
emitted += sink.len() as u64 - be;
if sink.len() as u64 >= OUT_CHUNK {
flush(sink)?;
}
}
let bf: u64 = sink.len() as u64;
rt::push_bytes(sink, "]}}\n".as_bytes());
emitted += sink.len() as u64 - bf;
if sink.len() as u64 >= OUT_CHUNK {
flush(sink)?;
}
Ok(emitted)
}

/// Appends ripgrep's binary-file notice (`binary file matches` for explicit CLI files, or
/// `WARNING: stopped searching binary file after match` when a NUL appears after output).
pub fn push_binary_notice(out: &mut Bytes, path: &[u8], fmt: Format, notice: BinaryNotice, at: u64) {
if fmt.show_path {
push_path_styled(out, path, fmt);
rt::push_bytes(out, ": ".as_bytes());
}
match notice {
BinaryNotice::StoppedAfterMatch => rt::push_bytes(out, "WARNING: stopped searching binary file after match (found \"\\0\" byte around offset ".as_bytes()),
BinaryNotice::Matches => rt::push_bytes(out, "binary file matches (found \"\\0\" byte around offset ".as_bytes()),
}
rt::bytes::bytes_::push_u64(out, at);
rt::push_bytes(out, ")\n".as_bytes());
}

#[inline]
pub fn json_path(path: &[u8], _opts: &Options) -> Bytes {
path_bytes(path)
}

/// `path` with every separator replaced by `sep` (`--path-separator`). Raw bytes in and out:
/// separators are spliced one byte at a time, so a non-UTF-8 name crosses over unchanged.
pub fn shown_path_bytes_in(flavor: PathFlavor, path: &[u8], sep: Option<u8>) -> Bytes {
let Some(s) = sep else {
return path_bytes(path);
};
let mut out: Bytes = Bytes::with_capacity(path.len() + 8);
let mut run_start: u64 = 0;
for k in 0..path.len() as u64 {
if rt::path::is_sep_in(flavor, path[k as usize]) {
if k > run_start {
rt::push_bytes(&mut out, &path[run_start as usize..k as usize]);
}
rt::push_byte(&mut out, s);
run_start = k + 1;
}
}
if run_start < path.len() as u64 {
rt::push_bytes(&mut out, &path[run_start as usize..path.len()]);
}
out
}

pub fn shown_path_bytes(path: &[u8], sep: Option<u8>) -> Bytes {
shown_path_bytes_in(rt::path::host_flavor(), path, sep)
}

/// Writes `path` after `--path-separator` rewriting: with no separator the raw bytes stream
/// straight out, and only a set separator builds a spliced copy.
pub fn push_path_display(out: &mut Bytes, path: &[u8], sep: Option<u8>, fmt: Format) {
match sep {
None => push_path_styled(out, path, fmt),
Some(..) => {
let shown: Bytes = shown_path_bytes(path, sep);
push_path_styled(out, &shown, fmt);
},
}
}

/// Writes a heading for `path` with `--path-separator` applied: raw bytes stream straight out
/// when no separator is set, and only a set separator builds a spliced copy.
pub fn push_heading_display(out: &mut Bytes, path: &[u8], sep: Option<u8>, fmt: Format, show_name: bool, gap: HeadingGap) {
match sep {
None => push_heading(out, path, fmt, show_name, gap),
Some(..) => {
let shown: Bytes = shown_path_bytes(path, sep);
push_heading(out, &shown, fmt, show_name, gap);
},
}
}

/// Percent-encodes one raw path byte for an OSC-8 `file://` URL: only RFC 3986 unreserved
/// bytes plus `/` and `:` pass literally (with `\` mapped to `/` on Windows). Every control byte
/// (ESC, BEL, C0/C1, DEL), whitespace, `%`, `#`, `?`, and non-ASCII byte becomes `%XX`, so a
/// crafted filename can never terminate or inject into the OSC-8 escape sequence.
pub(crate) fn push_osc8_url_byte(out: &mut Bytes, b: u8) {
if (b >= b'0' && b <= b'9') || (b >= b'A' && b <= b'Z') || (b >= b'a' && b <= b'z') || b == b'/' || b == b':' || b == b'-' || b == b'.' || b == b'_' || b == b'~' {
rt::push_byte(out, b);
} else {
rt::push_byte(out, b'%');
rt::push_byte(out, rt::enc::hex_digit_upper((b >> 4) as u64));
rt::push_byte(out, rt::enc::hex_digit_upper(b as u64));
}
}

/// Writes `path` (raw OS bytes) wrapped in an OSC-8 `file://` hyperlink under
/// `--hyperlink-format default` with colour on.
pub fn push_path_styled(out: &mut Bytes, path: &[u8], fmt: Format) {
let link: bool = fmt.color && matches!(fmt.hyperlink, HyperlinkFormat::Default);
if link {
rt::push_bytes(out, "\x1b]8;;file://".as_bytes());
for i in 0..path.len() as u64 {
push_osc8_url_byte(out, path[i as usize]);
}
rt::push_bytes(out, "\x1b\\".as_bytes());
}
if fmt.color {
push_color_open(out, fmt.colors.path);
}
rt::push_bytes(out, path);
if fmt.color {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
if link {
rt::push_bytes(out, "\x1b]8;;\x1b\\".as_bytes());
}
}

/// Writes a match line's `path`, `line`, `column`, and `byte_offset` prefixes.
#[inline]
pub fn push_match_prefix(out: &mut Bytes, path: &[u8], number: u64, col: Option<u64>, offset: u64, field_sep: &[u8], fmt: Format) {
push_prefix_at(out, path, number, col, offset, LineKind::Match, field_sep, field_sep, fmt);
}

/// Writes optional `path`, `line`, `column` (match lines only), and `byte_offset` prefixes.
pub fn push_prefix_at(out: &mut Bytes, path: &[u8], number: u64, col: Option<u64>, offset: u64, kind: LineKind, field_sep: &[u8], ctx_sep: &[u8], fmt: Format) {
let sep = if matches!(kind, LineKind::Match) {
field_sep
} else {
ctx_sep
};
if fmt.show_path {
push_path_styled(out, path, fmt);
if fmt.null_sep {
rt::push_byte(out, 0);
} else {
rt::push_bytes(out, sep);
}
}
if fmt.show_line {
if fmt.color {
push_color_open(out, fmt.colors.line);
}
rt::bytes::bytes_::push_u64(out, number);
if fmt.color {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
rt::push_bytes(out, sep);
}
if fmt.show_col {
if let Some(c) = col {
if fmt.color {
push_color_open(out, fmt.colors.column);
}
rt::bytes::bytes_::push_u64(out, c);
if fmt.color {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
rt::push_bytes(out, sep);
}
}
if fmt.show_offset {
if fmt.color {
push_color_open(out, fmt.colors.column);
}
rt::bytes::bytes_::push_u64(out, offset);
if fmt.color {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
rt::push_bytes(out, sep);
}
}
