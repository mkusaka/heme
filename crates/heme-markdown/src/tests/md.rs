//! `pkg/md/md_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_block::*;
#[allow(unused_imports)]
use crate::tests_gfm::*;
#[allow(unused_imports)]
use crate::tests_inline::*;
#[allow(unused_imports)]
use crate::tests_raw::*;
#[allow(unused_imports)]
use crate::tests_reference::*;
#[allow(unused_imports)]
use crate::tests_render_ansi::*;

// Shared helpers and step-budget wrappers for sibling tests in namespace md
pub(crate) fn has(s: &str, needle: &str) -> bool {
s.contains(needle)
}

pub(crate) fn count(s: &str, needle: &str) -> u64 {
rt::text::count(s, needle)
}

// Each tier sits well below quadratic step counts while leaving at least 2x linear headroom.
pub(crate) fn html_within_25m(s: &str) -> Str {
let _steps = rt::steps::StepBudget::new(25_000_000);
to_html(s)
}

pub(crate) fn html_within_60m(s: &str) -> Str {
let _steps = rt::steps::StepBudget::new(60_000_000);
to_html(s)
}

pub(crate) fn html_within_100m(s: &str) -> Str {
let _steps = rt::steps::StepBudget::new(100_000_000);
to_html(s)
}

pub(crate) fn html_within_300m(s: &str) -> Str {
let _steps = rt::steps::StepBudget::new(300_000_000);
to_html(s)
}

pub(crate) fn ansi_within_25m(s: &str, width: u64) -> Str {
let _steps = rt::steps::StepBudget::new(25_000_000);
to_ansi(s, width)
}

pub(crate) fn tag_name(tag: Tag) -> Str {
match tag {
Tag::Em => Str::lit("em"),
Tag::Strong => Str::lit("strong"),
Tag::Del => Str::lit("del"),
}
}

// push_quoted escapes every '\n' to "\\n", so a literal "\n!FAULT:" cannot be forged by user text.
pub(crate) const TRACE_FAULT_PREFIX: &str = "\n!FAULT:";

pub(crate) fn push_quoted(out: &mut Bytes, bytes: &[u8]) {
let text = match bytes_to_str(bytes) { Ok(v) => v, Err(Malformed { .. }) => {
rt::push_bytes(out, rt::text(&[&TRACE_FAULT_PREFIX, &"utf8\n"]).as_bytes());
return;
}, };
rt::push_byte(out, b'"');
for i in 0..text.len() as u64 {
let byte = text.as_bytes()[i as usize];
if byte == b'\n' {
rt::push_bytes(out, "\\n".as_bytes());
} else if byte == b'\r' {
rt::push_bytes(out, "\\r".as_bytes());
} else if byte == b'"' {
rt::push_bytes(out, "\\\"".as_bytes());
} else if byte == b'\\' {
rt::push_bytes(out, "\\\\".as_bytes());
} else {
rt::push_byte(out, byte);
}
}
rt::push_byte(out, b'"');
}

pub(crate) fn is_valid_span(span: Span, buf: &[u8]) -> bool {
span.start <= span.end && span.end <= buf.len() as u64 && span.len() == span.end - span.start && span.is_empty() == (span.len() == 0) && span.slice(buf) == &buf[span.start as usize..span.end as usize]
}

pub(crate) fn push_span_quoted(out: &mut Bytes, span: Span, buf: &[u8]) {
if !is_valid_span(span, buf) {
rt::push_bytes(out, rt::text(&[&TRACE_FAULT_PREFIX, &"span\n"]).as_bytes());
return;
}
push_quoted(out, span.slice(buf));
}

pub(crate) fn record_inlines(text: &[u8], inlines: &mut Inlines, out: &mut Bytes) {
rt::push_bytes(out, "[".as_bytes());
let mut first = true;
inlines.parse(text, |event| {
if !first {
rt::push_bytes(out, ",".as_bytes());
}
first = false;
match event {
Inline::Text(body) => {
rt::push_bytes(out, "T:".as_bytes());
push_quoted(out, body);
},
Inline::Code(body) => {
rt::push_bytes(out, "C:".as_bytes());
push_quoted(out, body);
},
Inline::Html(body) => {
rt::push_bytes(out, "H:".as_bytes());
push_quoted(out, body);
},
Inline::Autolink { kind, text: body, safe } => {
let code = match kind {
AutoKind::Uri => Str::lit("u"),
AutoKind::Email => Str::lit("e"),
AutoKind::Address => Str::lit("a"),
AutoKind::Www => Str::lit("w"),
};
let flag = if safe {
"1"
} else {
"0"
};
rt::push_bytes(out, rt::text(&[&"A(", &code, &",", &flag, &"):"]).as_bytes());
push_quoted(out, body);
},
Inline::Open(tag) => {
let name = tag_name(tag);
rt::push_bytes(out, rt::text(&[&"<", &name, &">"]).as_bytes());
},
Inline::Close(tag) => {
let name = tag_name(tag);
rt::push_bytes(out, rt::text(&[&"</", &name, &">"]).as_bytes());
},
Inline::Link { dest, title, safe } => {
let flag = if safe {
"1"
} else {
"0"
};
rt::push_bytes(out, rt::text(&[&"L(", &flag, &"):"]).as_bytes());
push_quoted(out, dest);
if let Some(label) = title {
rt::push_bytes(out, "=".as_bytes());
push_quoted(out, label);
}
},
Inline::EndLink => rt::push_bytes(out, "/L".as_bytes()),
Inline::Image { dest, title, safe } => {
let flag = if safe {
"1"
} else {
"0"
};
rt::push_bytes(out, rt::text(&[&"I(", &flag, &"):"]).as_bytes());
push_quoted(out, dest);
if let Some(label) = title {
rt::push_bytes(out, "=".as_bytes());
push_quoted(out, label);
}
},
Inline::EndImage => rt::push_bytes(out, "/I".as_bytes()),
Inline::Break(kind) => rt::push_bytes(out, (if matches!(kind, BreakKind::Hard) {
"BR!"
} else {
"BR"
}).as_bytes()),
}
});
rt::push_bytes(out, "]".as_bytes());
}

pub(crate) fn push_batch_trace(out: &mut Bytes, inlines: &mut Inlines, batch: &Batch<'_>) {
if batch.events.is_empty() {
rt::push_bytes(out, rt::text(&[&TRACE_FAULT_PREFIX, &"empty-batch\n"]).as_bytes());
return;
}
rt::push_bytes(out, "BATCH{\n".as_bytes());
for i in 0..batch.events.len() as u64 {
match batch.events[i as usize] {
Block::Quote(depth) => rt::push_bytes(out, rt::text(&[&"  Q(", &depth, &")\n"]).as_bytes()),
Block::EndQuote(depth) => rt::push_bytes(out, rt::text(&[&"  /Q(", &depth, &")\n"]).as_bytes()),
Block::Item { kind, position, task } => {
let kind_text = match kind {
ListKind::Bullet => Str::lit("B"),
ListKind::Ordered(start) => rt::text(&[&"O(", &start, &")"]),
};
let pos_text = match position {
ItemPosition::First(fit) => if matches!(fit, Fit::Tight) {
"first:tight"
} else {
"first:loose"
},
ItemPosition::Next => "next",
};
let task_text = match task {
TaskState::None => Str::lit("none"),
TaskState::Unchecked => Str::lit("todo"),
TaskState::Checked => Str::lit("done"),
};
rt::push_bytes(out, rt::text(&[&"  LI(", &kind_text, &",", &pos_text, &",", &task_text, &")\n"]).as_bytes());
},
Block::EndItem => rt::push_bytes(out, "  /LI\n".as_bytes()),
Block::EndList { kind, count: depth } => {
let kind_text = if matches!(kind, ListKind::Bullet) {
"B"
} else {
"O"
};
rt::push_bytes(out, rt::text(&[&"  /L(", &kind_text, &",", &depth, &")\n"]).as_bytes());
},
Block::Heading { level, text } => {
rt::push_bytes(out, rt::text(&[&"  H", &level, &"[", &text.start, &"..", &text.end, &"]="]).as_bytes());
push_span_quoted(out, text, batch.text);
rt::push_bytes(out, " ".as_bytes());
record_inlines(text.slice(batch.text), inlines, out);
rt::push_bytes(out, "\n".as_bytes());
},
Block::Para { text, .. } => {
let fit_text = if is_tight_para(batch.events, i) {
"tight"
} else {
"loose"
};
rt::push_bytes(out, rt::text(&[&"  P(", &fit_text, &")[", &text.start, &"..", &text.end, &"]="]).as_bytes());
push_span_quoted(out, text, batch.text);
rt::push_bytes(out, " ".as_bytes());
record_inlines(text.slice(batch.text), inlines, out);
rt::push_bytes(out, "\n".as_bytes());
},
Block::Rule => rt::push_bytes(out, "  HR\n".as_bytes()),
Block::Code { info, text } => {
rt::push_bytes(out, rt::text(&[&"  CODE[", &info.start, &"..", &info.end, &"|", &text.start, &"..", &text.end, &"]="]).as_bytes());
push_span_quoted(out, info, batch.text);
rt::push_bytes(out, ":".as_bytes());
push_span_quoted(out, text, batch.text);
rt::push_bytes(out, "\n".as_bytes());
},
Block::Raw(text) => {
rt::push_bytes(out, rt::text(&[&"  RAW[", &text.start, &"..", &text.end, &"]="]).as_bytes());
push_span_quoted(out, text, batch.text);
rt::push_bytes(out, "\n".as_bytes());
},
Block::Table { text, layout } => {
if !is_valid_span(text, batch.text) {
rt::push_bytes(out, rt::text(&[&TRACE_FAULT_PREFIX, &"table-span\n"]).as_bytes());
continue;
}
let table = text.slice(batch.text);
if bytes_to_str(table).is_err() {
rt::push_bytes(out, rt::text(&[&TRACE_FAULT_PREFIX, &"table-utf8\n"]).as_bytes());
}
if layout.start > layout.end || layout.end > batch.columns.len() as u64 || layout.body > table.len() as u64 {
rt::push_bytes(out, rt::text(&[&TRACE_FAULT_PREFIX, &"table-layout\n"]).as_bytes());
continue;
}
rt::push_bytes(out, "  TBL[".as_bytes());
for col_index in layout.start..layout.end {
if col_index > layout.start {
rt::push_bytes(out, ",".as_bytes());
}
let col = batch.columns[col_index as usize];
let align = match col.align {
Align::None => Str::lit("n"),
Align::Left => Str::lit("l"),
Align::Right => Str::lit("r"),
Align::Center => Str::lit("c"),
};
rt::push_bytes(out, rt::text(&[&align, &":"]).as_bytes());
push_span_quoted(out, col.cell, table);
}
rt::push_bytes(out, "]".as_bytes());
let mut at = layout.body;
let mut cells: Vec<Span> = Vec::new();
while at < table.len() as u64 {
let newline = rt::bytes::find_byte(table, at, table.len() as u64, b'\n');
let row = &table[at as usize..newline as usize];
split_table_row(row, &mut cells);
rt::push_bytes(out, " ROW(".as_bytes());
for cell_index in 0..cells.len() as u64 {
if cell_index > 0 {
rt::push_bytes(out, ",".as_bytes());
}
push_span_quoted(out, cells[cell_index as usize], row);
}
rt::push_bytes(out, ")".as_bytes());
at = if newline < table.len() as u64 {
newline + 1
} else {
table.len() as u64
};
}
rt::push_bytes(out, "\n".as_bytes());
},
}
}
rt::push_bytes(out, "}\n".as_bytes());
}

pub(crate) fn trace_reused_stream(stream: &mut EventStream, src: &str, chunk: u64) -> Str {
let bytes = src.as_bytes();
let mut out = Bytes::with_capacity((src.len() as u64 * 4 + 128) as usize);
let mut at: u64 = 0;
while at < bytes.len() as u64 {
let end = at + (bytes.len() as u64 - at).min(chunk);
stream.feed(&bytes[at as usize..end as usize], |batch, inlines| push_batch_trace(&mut out, inlines, batch));
at = end;
}
stream.finish(|batch, inlines| push_batch_trace(&mut out, inlines, batch));
stream.finish(|_, _inlines| rt::push_bytes(&mut out, rt::text(&[&TRACE_FAULT_PREFIX, &"extra-finish\n"]).as_bytes()));
rt::bytes::bytes_::into_str_lossy(out)
}

pub(crate) fn stream_events_trace(src: &str, flavor: Flavor, chunk: u64) -> Str {
let mut stream = EventStream::new(flavor);
let trace = trace_reused_stream(&mut stream, src, chunk);
// Preserved sibling-called signature omits Asserts; trap on trace faults so sibling equality checks cannot match two invalid traces.
assert!(!trace.contains(TRACE_FAULT_PREFIX));
trace
}

pub(crate) fn push_checked_range(out: &mut Bytes, span: Span, limit: u64) {
if span.start > span.end || span.end > limit {
rt::push_bytes(out, rt::text(&[&TRACE_FAULT_PREFIX, &"src-span\n"]).as_bytes());
} else {
rt::push_bytes(out, rt::text(&[&span.start, &"..", &span.end]).as_bytes());
}
}

pub(crate) fn push_source_batch_trace(out: &mut Bytes, batch: &Batch<'_>, raw: &[u8]) {
if batch.sources.len() != batch.events.len() {
rt::push_bytes(out, rt::text(&[&TRACE_FAULT_PREFIX, &"sources-len\n"]).as_bytes());
return;
}
let limit = raw.len() as u64;
rt::push_bytes(out, "B{".as_bytes());
for i in 0..batch.events.len() as u64 {
rt::push_bytes(out, rt::text(&[&i, &"@"]).as_bytes());
push_checked_range(out, batch.sources[i as usize], limit);
rt::push_bytes(out, ":".as_bytes());
match batch.events[i as usize] {
Block::Quote(depth) => rt::push_bytes(out, rt::text(&[&"Q(", &depth, &")"]).as_bytes()),
Block::EndQuote(depth) => rt::push_bytes(out, rt::text(&[&"/Q(", &depth, &")"]).as_bytes()),
Block::Item { .. } => rt::push_bytes(out, "LI".as_bytes()),
Block::EndItem => rt::push_bytes(out, "/LI".as_bytes()),
Block::EndList { count: depth, .. } => rt::push_bytes(out, rt::text(&[&"/L(", &depth, &")"]).as_bytes()),
Block::Rule => rt::push_bytes(out, "HR".as_bytes()),
Block::Heading { level, text } => {
rt::push_bytes(out, rt::text(&[&"H", &level, &"["]).as_bytes());
push_checked_range(out, batch.source_span(text), limit);
rt::push_bytes(out, "]".as_bytes());
},
Block::Para { text, .. } => {
rt::push_bytes(out, "P[".as_bytes());
push_checked_range(out, batch.source_span(text), limit);
rt::push_bytes(out, "]".as_bytes());
},
Block::Code { info, text } => {
rt::push_bytes(out, "C[".as_bytes());
push_checked_range(out, batch.source_span(info), limit);
rt::push_bytes(out, "|".as_bytes());
push_checked_range(out, batch.source_span(text), limit);
rt::push_bytes(out, "]".as_bytes());
},
Block::Raw(text) => {
rt::push_bytes(out, "R[".as_bytes());
push_checked_range(out, batch.source_span(text), limit);
rt::push_bytes(out, "]".as_bytes());
},
Block::Table { text, layout } => {
rt::push_bytes(out, "T[".as_bytes());
push_checked_range(out, batch.source_span(text), limit);
for col_index in layout.start..layout.end {
let cell = batch.columns[col_index as usize].cell;
let mapped = batch.source_span(Span { start: text.start + cell.start, end: text.start + cell.end });
rt::push_bytes(out, ",".as_bytes());
push_checked_range(out, mapped, limit);
}
rt::push_bytes(out, "]".as_bytes());
},
}
rt::push_bytes(out, ";".as_bytes());
}
rt::push_bytes(out, "}".as_bytes());
}

pub(crate) fn source_trace(src: &str, flavor: Flavor, chunk: u64) -> Str {
let raw = src.as_bytes();
let mut out = Bytes::with_capacity((src.len() as u64 * 4 + 128) as usize);
let mut stream = EventStream::new(flavor);
let mut at: u64 = 0;
while at < raw.len() as u64 {
let end = at + (raw.len() as u64 - at).min(chunk);
stream.feed(&raw[at as usize..end as usize], |batch, _inlines| push_source_batch_trace(&mut out, batch, raw));
at = end;
}
stream.finish(|batch, _inlines| push_source_batch_trace(&mut out, batch, raw));
let trace = rt::bytes::bytes_::into_str_lossy(out);
// Preserved sibling-called signature omits Asserts; trap on trace faults so sibling equality checks cannot match two invalid traces.
assert!(!trace.contains(TRACE_FAULT_PREFIX));
trace
}

// Types and fixture tables
#[derive(Clone, Copy, Debug)]
pub(crate) enum EscapeKind {
Html,
Xhtml,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum LengthTier {
Short,
Lane,
Staged,
Long,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum EntityShape {
Decimal,
HexLower,
HexUpper,
Named,
Invalid,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum UrlShape {
AllowedScheme,
BlockedScheme,
Relative,
Obfuscated,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum AutolinkShape {
Uri,
Email,
BadUri,
BadEmail,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum BlockShape {
Heading,
Paragraph,
Quote,
BulletList,
OrderedList,
Fence,
Rule,
Table,
RefPair,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum LineEnding {
Lf,
Crlf,
Cr,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FenceMarker {
Backtick,
Tilde,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum OpenFrame {
InlineTag(Tag),
Link,
Image,
}

#[derive(Clone, Debug)]
pub(crate) struct AnsiSequenceCase {
pub(crate) input: &'static str,
pub(crate) end: u64,
pub(crate) width: u64,
}

pub(crate) const LENGTH_TIERS: [LengthTier; 4] = [LengthTier::Short, LengthTier::Lane, LengthTier::Staged, LengthTier::Long];

pub(crate) const ENTITY_SHAPES: [EntityShape; 5] = [EntityShape::Decimal, EntityShape::HexLower, EntityShape::HexUpper, EntityShape::Named, EntityShape::Invalid];

pub(crate) const URL_SHAPES: [UrlShape; 4] = [UrlShape::AllowedScheme, UrlShape::BlockedScheme, UrlShape::Relative, UrlShape::Obfuscated];

pub(crate) const AUTOLINK_SHAPES: [AutolinkShape; 4] = [AutolinkShape::Uri, AutolinkShape::Email, AutolinkShape::BadUri, AutolinkShape::BadEmail];

pub(crate) const BLOCK_SHAPES: [BlockShape; 9] = [BlockShape::Heading, BlockShape::Paragraph, BlockShape::Quote, BlockShape::BulletList, BlockShape::OrderedList, BlockShape::Fence, BlockShape::Rule, BlockShape::Table, BlockShape::RefPair];

pub(crate) const LINE_ENDINGS: [LineEnding; 3] = [LineEnding::Lf, LineEnding::Crlf, LineEnding::Cr];

pub(crate) const FENCE_MARKERS: [FenceMarker; 2] = [FenceMarker::Backtick, FenceMarker::Tilde];

pub(crate) const FLAVORS: [Flavor; 3] = [Flavor::Document, Flavor::CommonMark, Flavor::Gfm];

pub(crate) const HTML_BLOCK_CASES: [(&str, &str); 15] = [("a < b & c", "<p>a &lt; b &amp; c</p>\n"), ("a \"quoted\" 'x'", "<p>a &quot;quoted&quot; &#39;x&#39;</p>\n"), ("# Hello, World ##", "<h1 id=\"hello-world\">Hello, World</h1>\n"), ("###### six", "<h6 id=\"six\">six</h6>\n"), ("Title\n=====", "<h1 id=\"title\">Title</h1>\n"), ("Sub\n---", "<h2 id=\"sub\">Sub</h2>\n"), ("---", "<hr>\n"), ("* * *", "<hr>\n"), ("_ _ _", "<hr>\n"), ("~~~rust\nfn main() { 1 < 2 }\n~~~", "<pre><code class=\"language-rust\">fn main() { 1 &lt; 2 }</code></pre>\n"), ("~~~~\n~~~\n~~~~", "<pre><code>~~~</code></pre>\n"), ("\x60\x60\x60\na\nb", "<pre><code>a\nb</code></pre>\n"), ("> a\n> b", "<blockquote>\n<p>a\nb</p>\n</blockquote>\n"), ("> > x", "<blockquote>\n<blockquote>\n<p>x</p>\n</blockquote>\n</blockquote>\n"), ("- a\n- b", "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n")];

pub(crate) const HTML_BLOCK_CONTAINS: [(&str, &str); 7] = [("\x60\x60\x60\na\n\x60\x60\x60\nb", "<p>b</p>"), ("3. a\n4. b", "<ol start=\"3\">"), ("1) a", "<li>a</li>"), ("- [x] done", "<input type=\"checkbox\" disabled checked> done"), ("- [ ] todo", "<input type=\"checkbox\" disabled> todo"), ("|a|b|\n|:-:|:-:|\n|x|y|", "text-align: center"), ("| a |\n|---|\n| x \\| y |", "<td>x | y</td>")];

pub(crate) const HTML_INLINE_CASES: [(&str, &str); 18] = [("*a* _b_ **c** __d__", "<p><em>a</em> <em>b</em> <strong>c</strong> <strong>d</strong></p>\n"), ("***a***", "<p><em><strong>a</strong></em></p>\n"), ("~~c~~ and ~one~", "<p><del>c</del> and ~one~</p>\n"), ("snake_case_name", "<p>snake_case_name</p>\n"), ("\x60a  b\x60", "<p><code>a  b</code></p>\n"), ("\x60\x60 a \x60 b \x60\x60", "<p><code>a \x60 b</code></p>\n"), ("\x60\x60 a \x60\x60", "<p><code>a</code></p>\n"), ("\x60a\nb\x60", "<p><code>a b</code></p>\n"), ("<b>hi</b>", "<p>&lt;b&gt;hi&lt;/b&gt;</p>\n"), ("a  \nb", "<p>a<br>\nb</p>\n"), ("a\\\nb", "<p>a<br>\nb</p>\n"), ("a\nb", "<p>a\nb</p>\n"), ("\\*a\\* \\_b\\_", "<p>*a* _b_</p>\n"), ("x ~~~a~~~", "<p>x ~<del>a</del>~</p>\n"), ("x ~~~a~~ b ~~", "<p>x ~<del>a</del> b ~~</p>\n"), ("x ~~a~~~b~~", "<p>x <del>a</del>~b~~</p>\n"), ("x ~~y ~~~a~~ b~~", "<p>x <del>y ~<del>a</del> b</del></p>\n"), ("x ~~~~a~~~~", "<p>x <del><del>a</del></del></p>\n")];

pub(crate) const COMMONMARK_INLINE_CASES: [(&str, &str); 10] = [("x &#32;&#32;\ny", "<p>x   \ny</p>\n"), ("a\t  \nb\t\nc", "<p>a<br />\nb\nc</p>\n"), ("x ````z \\``code`", "<p>x ````z `<code>code</code></p>\n"), ("~~~&#32;md&#32;foo\nx\n~~~", "<pre><code class=\"language-md\">x\n</code></pre>\n"), ("<http://a.b/\x00>", "<p><a href=\"http://a.b/%EF%BF%BD\">http://a.b/\u{fffd}</a></p>\n"), ("word ` <&> `\n*then* `a\nb`  \n**done**", "<p>word <code>&lt;&amp;&gt;</code>\n<em>then</em> <code>a b</code><br />\n<strong>done</strong></p>\n"), ("`a`_b_ `c` *d* `x\u{0000}y`", "<p><code>a</code><em>b</em> <code>c</code> <em>d</em> <code>x\u{fffd}y</code></p>\n"), ("*one **two** *three* end*", "<p><em>one <strong>two</strong> <em>three</em> end</em></p>\n"), ("*one **two** end", "<p>*one <strong>two</strong> end</p>\n"), ("*x y_ z_", "<p>*x y_ z_</p>\n")];

pub(crate) const HTML_LINK_CASES: [(&str, &str); 32] = [("[x](https://e.test \"t&\")", "<p><a href=\"https://e.test\" title=\"t&amp;\">x</a></p>\n"), ("![a](/i.png)", "<p><img src=\"/i.png\" alt=\"a\"></p>\n"), ("[x](<a b>)", "<p><a href=\"a b\">x</a></p>\n"), ("[x](/a(b)c)", "<p><a href=\"/a(b)c\">x</a></p>\n"), ("<https://e.test>", "<p><a href=\"https://e.test\">https://e.test</a></p>\n"), ("<mailto:a@b.c>", "<p><a href=\"mailto:a@b.c\">mailto:a@b.c</a></p>\n"), ("<script>alert(1)</script>", "<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>\n"), ("[x](javascript:alert(1))", "<p>x</p>\n"), ("[x](JaVaScRiPt:alert(1))", "<p>x</p>\n"), ("[x](<java\tscript:alert(1)>)", "<p>x</p>\n"), ("[x](<\t javascript:alert(1)>)", "<p>x</p>\n"), ("![x](data:text/html,hi)", "<p>x</p>\n"), ("[x](vbscript:msgbox)", "<p>x</p>\n"), ("[x](httpx:foo)", "<p>x</p>\n"), ("[x](ms-msdt:foo)", "<p>x</p>\n"), ("[x](view-source:https://e.test)", "<p>x</p>\n"), ("[x](web+evil:payload)", "<p>x</p>\n"), ("[x](a.b+c-d:foo)", "<p>x</p>\n"), ("[x](<\x7fjavascript:alert(1)>)", "<p>x</p>\n"), ("[x](<java\x7fscript:alert(1)>)", "<p>x</p>\n"), ("![x](<\x7fdata:text/html,1>)", "<p>x</p>\n"), ("[x](java\tscript:alert(1))", "<p>[x](java\tscript:alert(1))</p>\n"), ("[x](a b)", "<p>[x](a b)</p>\n"), ("[![alt](img.png)](https://e.test)", "<p><a href=\"https://e.test\"><img src=\"img.png\" alt=\"alt\"></a></p>\n"), ("[a [b] c](/u)", "<p><a href=\"/u\">a [b] c</a></p>\n"), ("[![a](i)](/u)", "<p><a href=\"/u\"><img src=\"i\" alt=\"a\"></a></p>\n"), ("[bad](a b) [ok](  https://e.test  \"hi\"  ) [ang](  <a b>  't'  ) [empty]()", "<p>[bad](a b) <a href=\"https://e.test\" title=\"hi\">ok</a> <a href=\"a b\" title=\"t\">ang</a> <a href=\"\">empty</a></p>\n"), ("[x](https://e.test (a\\(b\\)c))", "<p><a href=\"https://e.test\" title=\"a(b)c\">x</a></p>\n"), ("[x](https://e.test \"a\\\\\")", "<p><a href=\"https://e.test\" title=\"a\\\">x</a></p>\n"), ("[x](<a\\>b>)", "<p><a href=\"a&gt;b\">x</a></p>\n"), ("[x](<a\\<b>)", "<p><a href=\"a&lt;b\">x</a></p>\n"), ("[x](<https://e.test/a)b>)", "<p><a href=\"https://e.test/a)b\">x</a></p>\n")];

pub(crate) const HTML_LINK_CONTAINS: [(&str, &str); 6] = [("[x](https://e.test/?a=1&b=2)", "a=1&amp;b=2"), ("[x](../a/b.md#c)", "href=\"../a/b.md#c\""), ("[x](#top)", "href=\"#top\""), ("[x](//e.test/a)", "href=\"//e.test/a\""), ("[x](a.b/c)", "href=\"a.b/c\""), ("[x](a-b_c?q)", "href=\"a-b_c?q\"")];

pub(crate) const HTML_LINK_ABSENT: [(&str, &str); 8] = [("[x](<\n javascript:alert(1)>)", "<a "), ("[x](https://e.test \"abc\\\")", "<a "), ("[x](https://e.test \"a\" \"b\")", "<a "), ("[x](https://e.test 'a' 'b')", "<a "), ("[x](https://e.test (a(b)c))", "<a "), ("[x](<a<b>)", "<a "), ("[x](<a\nb>)", "<a "), ("[x](<https://e.test>\"t\")", "title=")];

pub(crate) const ANGLE_AUTOLINK_VALID: [&str; 8] = ["https://example.com/a$b$", "HTTP://EXAMPLE.COM", "mailto:a@b.c", "ab:c", "user@example.com", "user$x$@localhost", "a$x$@b", "first.last+tag$1@sub-1.example.org"];

pub(crate) const ANGLE_AUTOLINK_INVALID: [&str; 17] = ["", "a:b", "1a:b", "http://a b", "https://a>b", "https://a<b", "a>b@c.d", "a@b>c.d", "x@y.z](dest)", "a b@c.d", "a@b..c", "a@-b.c", "a@b-.c", "@localhost", "user@", "a@b@c", "\"quoted\"@example.com"];

pub(crate) const ANSI_SEQUENCE_CASES: [AnsiSequenceCase; 5] = [AnsiSequenceCase {
input: "\x1b]8;;https://example.com\x07link\x1b]8;;\x07",
end: 25,
width: 4
}, AnsiSequenceCase {
input: "\x1b]8;;https://example.com\x1b\\link\x1b]8;;\x1b\\",
end: 26,
width: 4
}, AnsiSequenceCase { input: "\x1b]0;title\u{009c}ok", end: 11, width: 2 }, AnsiSequenceCase { input: "\x1b]0;unterminated", end: 16, width: 0 }, AnsiSequenceCase { input: "\x1b[38;5;196mhi", end: 11, width: 2 }];

pub(crate) const MALFORMED_LINK_BOMBS: [(&str, &str); 6] = [("](", " a b"), ("](<", "x"), ("](<", "x> b"), ("]( ", "a b"), ("](", "x \"a\" \"b\""), ("](<", "x\\>")];

pub(crate) const STREAM_HTML_DOCS: [&str; 6] = ["# Title\n\nParagraph with **bold**, `code`, [a [b](/b)](/a) and AT&amp;T.\n\n> quote\n> more\n\n- a\n- b\n", "\x60\x60\x60rust\n# not a heading\n\nlet x = 1;\n\x60\x60\x60\n\nAfter.\n", "| A | B |\n| --- | ---: |\n| 1 | 2 |\n\nTail paragraph without newline", "Setext\n======\n\n---\n\n<b>raw</b> & caf&eacute; &copy;\n", "# CRLF\r\n\r\nBody one.\r\n\r\n\x60\x60\x60\r\n# fenced\r\n\r\nline\r\n\x60\x60\x60\r\n\r\n# Tail\r\n", "- item\n  \x60\x60\x60\n  indented\n  \x60\x60\x60\n- two\n\n1. first\n2. second"];

pub(crate) const GFM_FILTERED_TAGS: [&str; 9] = ["&lt;TITLE>", "&lt;TEXTAREA>", "&lt;STYLE>", "&lt;XMP>", "&lt;IFRAME>", "&lt;NOEMBED>", "&lt;NOFRAMES>", "&lt;SCRIPT>", "&lt;PLAINTEXT>"];

pub(crate) const EVENT_TRACE_MARKERS: [&str; 41] = ["H1[", "<em>", "</em>", "<strong>", "<del>", "H2[", "Subhead 日本語", "C:\"a b\"", "L(1):\"https://example.com\"=\"Example\"", "/L", "L(0):\"javascript:alert(1)\"", "I(1):\"/i.png\"=\"t\"", "/I", "BR!", "A(u,1):\"https://example.com\"", "A(e,1):\"user@example.com\"", "A(a,1):\"mailto:m@b.c\"", "H:\"<b>\"", "Q(2)", "/Q(1)", "LI(B,first:tight,done)", "LI(B,next,todo)", "P(tight)[", "/L(B,2)", "LI(O(3),first:tight,none)", "LI(O(4),next,none)", "/L(O,1)", "LI(B,first:loose,none)", "P(loose)[", "HR\n", "<div>raw block</div>\\n", "\"md\":\"unclosed fence\\n\"", "A(w,1):\"www.example.com\"", "A(u,0):\"javascript:alert(1)\"", ",BR,", "RAW[", "CODE[0..0|", "\"indented\\n\"", "\"rust\":\"let x = 1\\n\"", "TBL[n:\"Plain\",l:\"Left\",c:\"Center\",r:\"Right\"]", "ROW(\"a\",\"`x|y`\",\"p\\\\|q\",\"9\")"];

pub(crate) const MARKER_ONLY_QUOTE_TRACES: [(&str, &str); 9] = [("> a\n>\n", "B{0@0..5:Q(1);1@2..3:P[2..3];2@5..5:/Q(1);}"), ("> a\r\n>\r\n", "B{0@0..6:Q(1);1@2..3:P[2..3];2@6..6:/Q(1);}"), ("> a\n> \n", "B{0@0..6:Q(1);1@2..3:P[2..3];2@6..6:/Q(1);}"), ("> > a\n>\n", "B{0@0..7:Q(2);1@4..5:P[4..5];2@5..5:/Q(1);3@7..7:/Q(1);}"), (">\n", "B{0@0..1:Q(1);1@1..1:/Q(1);}"), ("> a\n\n", "B{0@0..3:Q(1);1@2..3:P[2..3];2@3..3:/Q(1);}"), ("> - a\n>\n", "B{0@0..7:Q(1);1@2..5:LI;2@4..5:P[4..5];3@5..5:/L(1);4@7..7:/Q(1);}"), ("- > a\n  >\n", "B{0@0..9:LI;1@2..9:Q(1);2@4..5:P[4..5];3@9..9:/Q(1);4@9..9:/L(1);}"), ("> - > a\n>\n", "B{0@0..9:Q(1);1@2..7:LI;2@4..7:Q(1);3@6..7:P[6..7];4@7..7:/Q(1);5@7..7:/L(1);6@9..9:/Q(1);}")];

pub(crate) const RESET_DOCS: [&str; 8] = ["\u{feff}# Intro *em*\r\n\r\nSee [r] and **bold**.\r\n\r\n[r]: https://example.com \"T\"\r\n", "Plain [r] without ref def here.\n", "> > nested\n> ```rust\n> unclosed fence", "```js\r\nconst x = 1\r\n```\r\n| A | B |\r\n| - | - |\r\n| 1 | 2 |\r\n", "bare cr\rline two\r", "", "\u{feff}BOM again\r\n---\r\n", "***a** ***b* [d][k]\n\n[k]: /ok\n"];

pub(crate) const EMPTY_LIST_LOOSE_INPUTS: [&str; 14] = ["-\n\n- a\n", "-\n\n\n- a\n", "-\n\n\n\n- a\n", "-   \n\n\n- a\n", "-\n   \n\t\n- a\n", "-\n     \n     \n- a\n", "-\r\n\r\n\r\n- a\r\n", "-\r\r\r- a\r", "-\n\n\n  - a\n", "-\n\n\n   - a\n", "  -\n\n\n  - a\n", "  -\n\n\n- a\n", "*\n\n\n* a\n", "+\n\n\n+ a\n"];

pub(crate) const EMPTY_LIST_NESTED_INNER_INPUTS: [&str; 3] = ["- a\n  + b\n  +\n\n\n  + c\n", "- a\n  + b\n  +\n\n     \n  + c\n", "- a\n  + b\n  +\n\n\n    + c\n"];

pub(crate) const EMPTY_LIST_CLOSE_FOO_INPUTS: [&str; 5] = ["-\n\n  foo\n", "-\n\n\nfoo\n", "-\n\n\n  foo\n", "-\n\n\n   foo\n", "-\n  \n  \n  foo\n"];

pub(crate) const EMPTY_LIST_CM_CASES: [(&str, &str); 38] = [("- a\n-\n\n\n- b\n", "<ul>\n<li>\n<p>a</p>\n</li>\n<li></li>\n<li>\n<p>b</p>\n</li>\n</ul>\n"), ("-\n\n\n-\n\n\n- a\n", "<ul>\n<li></li>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n"), ("-\n\n\n", "<ul>\n<li></li>\n</ul>\n"), ("> -\n>\n>\n> - a\n", "<blockquote>\n<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</blockquote>\n"), ("> -\n>   \n> \t\n> - a\n", "<blockquote>\n<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</blockquote>\n"), ("> -\n>\n\n> - a\n", "<blockquote>\n<ul>\n<li></li>\n</ul>\n</blockquote>\n<blockquote>\n<ul>\n<li>a</li>\n</ul>\n</blockquote>\n"), ("1.\n\n\n2. a\n", "<ol>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ol>\n"), ("1)\n\n\n2) a\n", "<ol>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ol>\n"), ("3.\n\n\n9. a\n", "<ol start=\"3\">\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ol>\n"), ("-\n\n\n* a\n", "<ul>\n<li></li>\n</ul>\n<ul>\n<li>a</li>\n</ul>\n"), ("+\n\n\n- a\n", "<ul>\n<li></li>\n</ul>\n<ul>\n<li>a</li>\n</ul>\n"), ("1.\n\n\n2) a\n", "<ol>\n<li></li>\n</ol>\n<ol start=\"2\">\n<li>a</li>\n</ol>\n"), ("-\n\n\n1. a\n", "<ul>\n<li></li>\n</ul>\n<ol>\n<li>a</li>\n</ol>\n"), ("1.\n\n\n- a\n", "<ol>\n<li></li>\n</ol>\n<ul>\n<li>a</li>\n</ul>\n"), ("-\n- a\n", "<ul>\n<li></li>\n<li>a</li>\n</ul>\n"), ("-\n  foo\n", "<ul>\n<li>foo</li>\n</ul>\n"), ("- a\n\n\n- b\n", "<ul>\n<li>\n<p>a</p>\n</li>\n<li>\n<p>b</p>\n</li>\n</ul>\n"), ("- a\n  + b\n  +\n\n\n  * c\n", "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n<ul>\n<li>c</li>\n</ul>\n</li>\n</ul>\n"), ("- a\n  + b\n  +\n\n\n- d\n", "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n</li>\n<li>\n<p>d</p>\n</li>\n</ul>\n"), ("- a\n\n  +\n\n\n  + b\n", "<ul>\n<li>\n<p>a</p>\n<ul>\n<li></li>\n<li>\n<p>b</p>\n</li>\n</ul>\n</li>\n</ul>\n"), ("1.\n   -\n\n\n   - a\n", "<ol>\n<li>\n<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</li>\n</ol>\n"), ("1.\n   -\n\n\n2. a\n", "<ol>\n<li>\n<ul>\n<li></li>\n</ul>\n</li>\n<li>\n<p>a</p>\n</li>\n</ol>\n"), ("+ * -\n\n\n    - a\n", "<ul>\n<li>\n<ul>\n<li>\n<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</li>\n</ul>\n</li>\n</ul>\n"), ("+ * -\n\n\n  * a\n", "<ul>\n<li>\n<ul>\n<li>\n<ul>\n<li></li>\n</ul>\n</li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</li>\n</ul>\n"), ("+ * -\n\n\n+ a\n", "<ul>\n<li>\n<ul>\n<li>\n<ul>\n<li></li>\n</ul>\n</li>\n</ul>\n</li>\n<li>\n<p>a</p>\n</li>\n</ul>\n"), ("-\n\n\n    code\n", "<ul>\n<li></li>\n</ul>\n<pre><code>code\n</code></pre>\n"), ("-\n\n\n    - a\n", "<ul>\n<li></li>\n</ul>\n<pre><code>- a\n</code></pre>\n"), ("  -\n\n\n    - a\n", "<ul>\n<li></li>\n</ul>\n<pre><code>- a\n</code></pre>\n"), ("-\n\n\n# hi\n", "<ul>\n<li></li>\n</ul>\n<h1>hi</h1>\n"), ("-\n\n\n  > q\n", "<ul>\n<li></li>\n</ul>\n<blockquote>\n<p>q</p>\n</blockquote>\n"), ("-\n\n\n  ```\n  x\n  ```\n", "<ul>\n<li></li>\n</ul>\n<pre><code>x\n</code></pre>\n"), ("-\n\n\n- - -\n", "<ul>\n<li></li>\n</ul>\n<hr />\n"), ("- a\n  + b\n  +\n\n\n  para\n", "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n<p>para</p>\n</li>\n</ul>\n"), ("- a\n  + b\n  +\n\n\n    para\n", "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n<p>para</p>\n</li>\n</ul>\n"), ("- a\n  + b\n  +\n\n\n      code\n", "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n<pre><code>code\n</code></pre>\n</li>\n</ul>\n"), ("- a\n  + b\n  +\n\n\npara\n", "<ul>\n<li>a\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n</li>\n</ul>\n<p>para</p>\n"), ("-\n  +\n\n\n\tfoo\n", "<ul>\n<li>\n<ul>\n<li></li>\n</ul>\n<p>foo</p>\n</li>\n</ul>\n"), ("-\n  +\n\n\n\t  foo\n", "<ul>\n<li>\n<ul>\n<li></li>\n</ul>\n<pre><code>foo\n</code></pre>\n</li>\n</ul>\n")];

pub(crate) const ESCAPE_ATOMS: [&str; 22] = ["a", "w", " ", "\n", "&", "<", ">", "\"", "'", "\x00", ":", "@", "*", "_", "!", "[", "\\", "]", "`", "~", "é", "日"];

pub(crate) const NAMED_ENTITY_ORACLE: [(&str, &str); 12] = [("&amp;", "&"), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&nbsp;", "\u{00a0}"), ("&copy;", "\u{00a9}"), ("&eacute;", "\u{00e9}"), ("&euro;", "\u{20ac}"), ("&mdash;", "\u{2014}"), ("&ngE;", "\u{2267}\u{0338}"), ("&AMP;", "&")];

pub(crate) const INVALID_ENTITIES: [&str; 10] = ["&", "&;", "&amp", "&notanentity;", "&#;", "&#x;", "&#X;", "&#12345678;", "&#x1234567;", "&#xZZ;"];

pub(crate) const ALLOWED_SCHEMES: [&str; 3] = ["http", "https", "mailto"];

pub(crate) const BLOCKED_SCHEMES: [&str; 7] = ["javascript", "vbscript", "data", "file", "httpx", "ms-msdt", "web+evil"];

pub(crate) const RELATIVE_URLS: [&str; 7] = ["", "/a/b", "//e.test/x", "#frag", "?a=1&b=2", "../p/q.md", "dir/file:name"];

pub(crate) const CONTROL_BYTES: [u8; 6] = [0, 9, 10, 13, 31, 127];

pub(crate) const INLINE_SOUP_TOKENS: [&str; 28] = ["a", "b", " ", "\n", "*", "**", "_", "__", "~", "~~", "`", "``", "[", "]", "(", ")", "!", "<", ">", "&", "\\", "\"", "'", "javascript:x", "<script>", "<b>", "<!--", "é"];

pub(crate) const SHORT_WORDS: [&str; 12] = ["alpha", "beta", "cat", "delta", "echo", "fox", "go", "hi", "ink", "jazz", "kite", "lamp"];

pub(crate) const ANSI_NOISE: [&str; 5] = ["\x1b[31m", "\x1b[0m", "\x1b]0;title\x07", "\u{009b}32m", "\x07"];

pub(crate) const FENCE_LANGS: [&str; 4] = ["", "rust", "txt", "blood"];

pub(crate) const FENCE_BODY_ATOMS: [&str; 8] = ["plain", "a < b & c > d", "\"q\" 's'", "``", "~~", "   ", "日本語", "x=1"];

// Zero-allocation budget wrappers
pub(crate) fn budget_safe_url_bytes(u: &[u8]) -> bool {
let _budget = AllocBudget::new(0);
safe_url_bytes(u)
}

pub(crate) fn budget_html_special_at(bs: &[u8], from: u64, to: u64) -> u64 {
let _budget = AllocBudget::new(0);
html_special_at(bs, from, to)
}

pub(crate) fn budget_is_plain_para_gfm(s: &[u8]) -> bool {
let _budget = AllocBudget::new(0);
is_plain_para_gfm(s)
}

pub(crate) fn budget_entity_lookup(bs: &[u8], amp: u64) -> (u64, u64) {
let _budget = AllocBudget::new(0);
entity_lookup(bs, amp)
}

pub(crate) fn budget_flank_byte(s: &[u8], at: u64) -> u8 {
let _budget = AllocBudget::new(0);
flank_byte(s, at)
}

pub(crate) fn budget_is_angle_autolink(inner: &[u8]) -> bool {
let _budget = AllocBudget::new(0);
is_angle_autolink(inner)
}

pub(crate) fn budget_gfm_disallowed_tag(s: &[u8]) -> bool {
let _budget = AllocBudget::new(0);
gfm_disallowed_tag(s)
}

pub(crate) fn budget_indent(s: &[u8], pos: Column, limit: u64) -> Column {
let _budget = AllocBudget::new(0);
indent(s, pos, limit)
}

pub(crate) fn budget_thematic(s: &[u8], at: u64, ruled_out: &mut u64) -> bool {
let _budget = AllocBudget::new(0);
thematic(s, at, ruled_out)
}

pub(crate) fn budget_ans_width(s: &str) -> u64 {
let _budget = AllocBudget::new(0);
ans_width(s)
}

// Test helpers and assertions
pub(crate) fn assert_html_cases(label: &str, cases: &[(Str, Str)]) {
for i in 0..cases.len() as u64 {
let (input, want) = &cases[i as usize];
rt::assert_text(&rt::text(&[&label, &"[", &i, &"]"]), &to_html(input), &want);
}
}

pub(crate) fn assert_html_contains(label: &str, cases: &[(Str, Str)]) {
for i in 0..cases.len() as u64 {
let (input, needle) = &cases[i as usize];
let got = to_html(input);
assert!(got.contains(&**needle), "{}", rt::text(&[&label, &"[", &i, &"]: missing ", &needle, &" in ", &got]));
}
}

pub(crate) fn assert_clean_trace(label: &str, trace: &str) {
assert!(!trace.contains(TRACE_FAULT_PREFIX), "{}", rt::text(&[&label, &": trace fault in ", &trace]));
}

pub(crate) fn assert_src_slice(src: &[u8], span: Span, want: &str) {
assert!(span.start <= span.end, "{}", rt::text(&[&"inverted span ", &span.start, &"..", &span.end, &" for ", &want]));
assert!(span.end <= src.len() as u64, "{}", rt::text(&[&"span end ", &span.end, &" past len ", &(src.len() as u64), &" for ", &want]));
let got = span.slice(src);
let want_bytes = want.as_bytes();
if !(got == want_bytes) {
let shown = match bytes_to_str(got) { Ok(v) => v, Err(Malformed { .. }) => Str::lit("<non-utf8>"), };
assert!(false, "{}", rt::text(&[&"span ", &span.start, &"..", &span.end, &": got ", &shown, &", want ", &want]));
}
}

pub(crate) fn assert_balanced_inlines(label: &str, doc: &str, flavor: Flavor) {
let raw = doc.as_bytes();
let mut faults: Vec<Str> = Vec::new();
parse_events(doc, flavor, |batch, inlines| if batch.sources.len() != batch.events.len() {
faults.push(Str::lit("sources.len != events.len"));
} else {
for i in 0..batch.events.len() as u64 {
let src_span = batch.sources[i as usize];
if src_span.start > src_span.end || src_span.end > raw.len() as u64 {
faults.push(Str::lit("event source span out of bounds"));
}
let text_span: Option<Span> = match batch.events[i as usize] {
Block::Heading { text, .. } | Block::Para { text, .. } => Some(text),
_ => None,
};
if let Some(span) = text_span {
let mapped = batch.source_span(span);
if mapped.start > mapped.end || mapped.end > raw.len() as u64 {
faults.push(Str::lit("text source span out of bounds"));
}
let mut stack: Vec<OpenFrame> = Vec::new();
inlines.parse(span.slice(batch.text), |event| match event {
Inline::Open(tag) => stack.push(OpenFrame::InlineTag(tag)),
Inline::Close(tag) => {
match stack.pop().ok_or(NotFound {}) {
Ok(OpenFrame::InlineTag(open_tag)) => {
if open_tag != tag {
faults.push(Str::lit("mismatched Close tag"));
}
},
Ok(_) => faults.push(Str::lit("mismatched Close frame")),
Err(_) => faults.push(Str::lit("unmatched Close")),
}
},
Inline::Link { .. } => stack.push(OpenFrame::Link),
Inline::EndLink => {
if !matches!(stack.pop().ok_or(NotFound {}), Ok(OpenFrame::Link)) {
faults.push(Str::lit("mismatched EndLink"));
}
},
Inline::Image { .. } => stack.push(OpenFrame::Image),
Inline::EndImage => {
if !matches!(stack.pop().ok_or(NotFound {}), Ok(OpenFrame::Image)) {
faults.push(Str::lit("mismatched EndImage"));
}
},
_ => {},
});
if !stack.is_empty() {
faults.push(Str::lit("unclosed inline frame"));
}
}
}
});
if !faults.is_empty() {
assert!(false, "{}", rt::text(&[&label, &": ", &faults[0], &" (count ", &(faults.len() as u64), &") on ", &doc]));
}
}

pub(crate) fn stream_html_at(doc: &str, chunk: u64) -> Bytes {
let mut stream = HtmlStream::new(Options::plain());
let mut out = Bytes::with_capacity((doc.len() as u64 * 2 + 64) as usize);
let mut at: u64 = 0;
while at < doc.len() as u64 {
let end = at + (doc.len() as u64 - at).min(chunk);
rt::push_bytes(&mut out, stream.render(&doc[at as usize..end as usize]).as_bytes());
at = end;
}
rt::push_bytes(&mut out, stream.finish().as_bytes());
out
}

pub(crate) fn push_cell_inlines(out: &mut Bytes, inlines: &mut Inlines, prefix: &str, cell: &[u8]) {
rt::push_bytes(out, prefix.as_bytes());
inlines.parse_cell(cell, |event| match event {
Inline::Code(body) => {
rt::push_bytes(out, "C:".as_bytes());
push_quoted(out, body);
rt::push_bytes(out, ";".as_bytes());
},
Inline::Text(body) => {
rt::push_bytes(out, "T:".as_bytes());
push_quoted(out, body);
rt::push_bytes(out, ";".as_bytes());
},
_ => {},
});
}

pub(crate) fn options_for_flavor(flavor: Flavor) -> Options {
match flavor {
Flavor::Document => Options::plain(),
Flavor::CommonMark => Options::commonmark(),
Flavor::Gfm => Options::gfm(),
}
}

pub(crate) fn ending_text(ending: LineEnding) -> Str {
match ending {
LineEnding::Lf => Str::lit("\n"),
LineEnding::Crlf => Str::lit("\r\n"),
LineEnding::Cr => Str::lit("\r"),
}
}

pub(crate) fn next_utf8_boundary(text: &str, start: u64) -> u64 {
let mut at = start.min(text.len() as u64);
while !rt::text::is_char_boundary(text, at) {
at += 1;
}
at
}

pub(crate) fn strip_ansi_words(rendered: &str) -> Str {
let mut out = Bytes::with_capacity(rendered.len());
let mut i: u64 = 0;
let mut pending_space = false;
while i < rendered.len() as u64 {
let byte = rendered.as_bytes()[i as usize];
if byte == 27 || byte == 0xc2 {
let end = heme_ansi::sequence_end(rendered.as_bytes(), i);
if end > i {
i = end;
continue;
}
}
if byte == b' ' || byte == b'\n' || byte == b'\t' {
if !out.is_empty() {
pending_space = true;
}
} else {
if pending_space {
rt::push_byte(&mut out, b' ');
pending_space = false;
}
rt::push_byte(&mut out, byte);
}
i += 1;
}
rt::bytes::bytes_::into_str_lossy(out)
}

// Reference oracles and helpers
pub(crate) fn ref_needs_escape(byte: u8, kind: EscapeKind) -> bool {
byte == 0 || byte == b'&' || byte == b'<' || byte == b'>' || byte == b'"' || (matches!(kind, EscapeKind::Html) && byte == b'\'')
}

pub(crate) fn ref_escape_pos(bytes: &[u8], from: u64, to: u64, kind: EscapeKind) -> u64 {
let limit = to.min(bytes.len() as u64);
let mut i = from;
while i < limit {
if ref_needs_escape(bytes[i as usize], kind) {
return i;
}
i += 1;
}
limit
}

pub(crate) fn ref_escape_html(bytes: &[u8], kind: EscapeKind) -> Str {
let mut out = Bytes::with_capacity((bytes.len() as u64 * 2) as usize);
for &byte in bytes.iter() {
if byte == 0 {
rt::push_bytes(&mut out, "\u{fffd}".as_bytes());
} else if byte == b'&' {
rt::push_bytes(&mut out, "&amp;".as_bytes());
} else if byte == b'<' {
rt::push_bytes(&mut out, "&lt;".as_bytes());
} else if byte == b'>' {
rt::push_bytes(&mut out, "&gt;".as_bytes());
} else if byte == b'"' {
rt::push_bytes(&mut out, "&quot;".as_bytes());
} else if byte == b'\'' && matches!(kind, EscapeKind::Html) {
rt::push_bytes(&mut out, "&#39;".as_bytes());
} else {
rt::push_byte(&mut out, byte);
}
}
rt::bytes::bytes_::into_str_lossy(out)
}

pub(crate) fn ref_is_plain_para_gfm(bytes: &[u8]) -> bool {
for i in 0..bytes.len() as u64 {
let byte = bytes[i as usize];
if byte != b'\n' && ref_special(byte) {
return false;
}
if ref_needs_escape(byte, EscapeKind::Xhtml) {
return false;
}
if byte == b':' || byte == b'@' {
return false;
}
if byte == b'w' && i > 0 && bytes[(i - 1) as usize] == b'w' {
return false;
}
}
true
}

pub(crate) fn ref_scalar_utf8(codepoint: u64) -> Str {
if codepoint == 0 || codepoint > u32::MAX as u64 {
Str::lit("\u{fffd}")
} else {
rt::text::from_scalar(codepoint as u32)
}
}

pub(crate) fn ref_safe_url(bytes: &[u8]) -> bool {
let mut i: u64 = 0;
while i < bytes.len() as u64 && (bytes[i as usize] <= b' ' || bytes[i as usize] == 127) {
i += 1;
}
let mut scheme = Bytes::with_capacity(16);
while i < bytes.len() as u64 {
let byte = bytes[i as usize];
if byte < b' ' || byte == 127 {
i += 1;
continue;
}
if byte == b'/' || byte == b'?' || byte == b'#' {
return true;
}
if byte == b':' {
let text = rt::bytes::bytes_::into_str_lossy(scheme);
return text == "http" || text == "https" || text == "mailto";
}
let valid = if scheme.is_empty() {
byte.is_ascii_alphabetic()
} else {
rt::text::is_ascii_alnum(byte) || byte == b'+' || byte == b'-' || byte == b'.'
};
if !valid {
return true;
}
rt::push_byte(&mut scheme, byte.to_ascii_lowercase());
i += 1;
}
true
}

pub(crate) fn ref_is_email_local(byte: u8) -> bool {
let punct: &[u8] = b".!#$%&'*+/=?^_`{|}~-";
rt::text::is_ascii_alnum(byte) || rt::bytes::find_byte(punct, 0, punct.len() as u64, byte) < punct.len() as u64
}

pub(crate) fn ref_is_angle_autolink(bytes: &[u8]) -> bool {
if bytes.is_empty() {
return false;
}
for &byte in bytes.iter() {
if byte == b'>' {
return false;
}
}
let colon = rt::bytes::find_byte(bytes, 0, bytes.len() as u64, b':');
if colon >= 2 && colon <= 32 && colon < bytes.len() as u64 && bytes[0].is_ascii_alphabetic() {
let mut scheme_ok = true;
for i in 1..colon {
let byte = bytes[i as usize];
if !(rt::text::is_ascii_alnum(byte) || byte == b'+' || byte == b'.' || byte == b'-') {
scheme_ok = false;
}
}
if scheme_ok {
let mut body_ok = true;
// CommonMark 2.3 replaces NUL with U+FFFD, so only 1..=32, DEL, and '<' are rejected.
for i in (colon + 1)..bytes.len() as u64 {
let byte = bytes[i as usize];
if (byte > 0 && byte <= 32) || byte == 127 || byte == b'<' {
body_ok = false;
}
}
if body_ok {
return true;
}
}
}
let at = rt::bytes::find_byte(bytes, 0, bytes.len() as u64, b'@');
if at == 0 || at + 1 >= bytes.len() as u64 {
return false;
}
for i in 0..at {
if !ref_is_email_local(bytes[i as usize]) {
return false;
}
}
let mut label_start = at + 1;
while label_start <= bytes.len() as u64 {
let dot = rt::bytes::find_byte(bytes, label_start, bytes.len() as u64, b'.');
let len = dot - label_start;
if len == 0 || len > 63 {
return false;
}
if !rt::text::is_ascii_alnum(bytes[label_start as usize]) {
return false;
}
if !rt::text::is_ascii_alnum(bytes[(dot - 1) as usize]) {
return false;
}
for i in label_start..dot {
let byte = bytes[i as usize];
if !rt::text::is_ascii_alnum(byte) && byte != b'-' {
return false;
}
}
if dot == bytes.len() as u64 {
break;
}
label_start = dot + 1;
}
true
}

pub(crate) fn ref_indent(bytes: &[u8], start: Column, limit: u64) -> Column {
let mut at = start.at;
let mut col = start.col;
let mut spare = start.spare;
let mut moved: u64 = 0;
while moved < limit {
if spare > 0 {
spare -= 1;
col += 1;
moved += 1;
} else if at < bytes.len() as u64 && bytes[at as usize] == b' ' {
at += 1;
col += 1;
moved += 1;
} else if at < bytes.len() as u64 && bytes[at as usize] == b'\t' {
let width = 4 - (col % 4);
at += 1;
spare = width - 1;
col += 1;
moved += 1;
} else {
break;
}
}
Column { at, col, spare }
}

pub(crate) fn ref_code_span(raw: &str) -> Str {
let mut folded = Bytes::with_capacity(raw.len());
let mut has_non_space = false;
for i in 0..raw.len() as u64 {
let byte = raw.as_bytes()[i as usize];
let out_byte = if byte == b'\n' {
b' '
} else {
byte
};
if out_byte != b' ' {
has_non_space = true;
}
rt::push_byte(&mut folded, out_byte);
}
let view = &folded[..];
let mut start: u64 = 0;
let mut end = view.len() as u64;
if end >= 2 && has_non_space && view[0] == b' ' && view[(end - 1) as usize] == b' ' {
start = 1;
end -= 1;
}
ref_escape_html(&view[start as usize..end as usize], EscapeKind::Xhtml)
}

// Seeded generators
pub(crate) fn draw_length(t: &mut Tape) -> u64 {
let tier = LENGTH_TIERS[t.pick(LENGTH_TIERS.len() as u64) as usize];
match tier {
LengthTier::Short => t.uint_span(0, 15),
LengthTier::Lane => t.uint_span(16, 65),
LengthTier::Staged => t.uint_span(66, 260),
LengthTier::Long => t.uint_span(261, 400),
}
}

pub(crate) fn draw_chunk_take(t: &mut Tape, remaining: u64, max_take: u64) -> u64 {
let cap = remaining.min(max_take);
if cap <= 1 {
cap
} else {
t.uint_span(1, cap)
}
}

pub(crate) fn draw_escape_input(t: &mut Tape, target_atoms: u64) -> Bytes {
let mut out = Bytes::with_capacity((target_atoms * 2) as usize);
if target_atoms == 0 {
return out;
}
let sparse = t.bool();
for _ in 0..target_atoms {
if sparse && t.pick(8) != 0 {
rt::push_byte(&mut out, if t.pick(6) == 0 {
b'w'
} else {
b'a'
});
} else {
rt::push_bytes(&mut out, ESCAPE_ATOMS[t.pick(ESCAPE_ATOMS.len() as u64) as usize].as_bytes());
}
}
out
}

pub(crate) fn draw_hex_digits(t: &mut Tape, count_digits: u64, shape: EntityShape) -> (Str, u64) {
let mut out = Bytes::with_capacity(count_digits as usize);
let mut value: u64 = 0;
for _ in 0..count_digits {
let digit = t.pick(16);
let ch = if matches!(shape, EntityShape::HexUpper) {
rt::enc::hex_digit_upper(digit)
} else {
rt::enc::hex_digit_lower(digit)
};
rt::push_byte(&mut out, ch);
value = value * 16 + digit;
}
(rt::bytes::bytes_::into_str_lossy(out), value)
}

pub(crate) fn draw_url_candidate(t: &mut Tape) -> Bytes {
let shape = URL_SHAPES[t.pick(URL_SHAPES.len() as u64) as usize];
let mut out = Bytes::with_capacity(32);
let scheme = match shape {
UrlShape::Relative => {
rt::push_bytes(&mut out, RELATIVE_URLS[t.pick(RELATIVE_URLS.len() as u64) as usize].as_bytes());
return out;
},
UrlShape::AllowedScheme => Str::from(ALLOWED_SCHEMES[t.pick(ALLOWED_SCHEMES.len() as u64) as usize]),
UrlShape::BlockedScheme => Str::from(BLOCKED_SCHEMES[t.pick(BLOCKED_SCHEMES.len() as u64) as usize]),
UrlShape::Obfuscated => Str::from(&*(if t.bool() {
ALLOWED_SCHEMES[t.pick(ALLOWED_SCHEMES.len() as u64) as usize]
} else {
BLOCKED_SCHEMES[t.pick(BLOCKED_SCHEMES.len() as u64) as usize]
})),
};
if matches!(shape, UrlShape::Obfuscated) {
let lead = t.uint_span(0, 3);
for _ in 0..lead {
if t.bool() {
rt::push_byte(&mut out, b' ');
} else {
rt::push_byte(&mut out, CONTROL_BYTES[t.pick(CONTROL_BYTES.len() as u64) as usize]);
}
}
}
for i in 0..scheme.len() as u64 {
let byte = scheme.as_bytes()[i as usize];
let cased = if rt::text::is_ascii_lower(byte) && t.bool() {
byte.to_ascii_uppercase()
} else {
byte
};
rt::push_byte(&mut out, cased);
if matches!(shape, UrlShape::Obfuscated) && t.pick(3) == 0 {
rt::push_byte(&mut out, CONTROL_BYTES[t.pick(CONTROL_BYTES.len() as u64) as usize]);
}
}
rt::push_bytes(&mut out, "://e.test/path".as_bytes());
out
}

pub(crate) fn draw_autolink_candidate(t: &mut Tape) -> Bytes {
let shape = AUTOLINK_SHAPES[t.pick(AUTOLINK_SHAPES.len() as u64) as usize];
let mut out = Bytes::with_capacity(80);
match shape {
AutolinkShape::Uri => {
let scheme_len = t.uint_span(2, 32);
rt::push_byte(&mut out, if t.bool() {
b'h'
} else {
b'H'
});
for _ in 1..scheme_len {
let pool = "a0+-.";
rt::push_byte(&mut out, pool.as_bytes()[t.pick(pool.len() as u64) as usize]);
}
rt::push_bytes(&mut out, "://example.test/a$b".as_bytes());
},
AutolinkShape::Email => {
let local_len = t.uint_span(1, 8);
let local_pool = "ab01.+_-!$~";
for _ in 0..local_len {
rt::push_byte(&mut out, local_pool.as_bytes()[t.pick(local_pool.len() as u64) as usize]);
}
rt::push_byte(&mut out, b'@');
let labels = t.uint_span(1, 3);
for li in 0..labels {
if li > 0 {
rt::push_byte(&mut out, b'.');
}
let len = if t.pick(4) == 0 {
63
} else {
t.uint_span(1, 10)
};
rt::push_byte(&mut out, b'a');
if len >= 2 {
for _ in 1..(len - 1) {
rt::push_byte(&mut out, if t.pick(4) == 0 {
b'-'
} else {
b'b'
});
}
rt::push_byte(&mut out, b'9');
}
}
},
AutolinkShape::BadUri => {
let pool: [Str; 5] = [Str::lit("a:x"), Str::lit("1ab:x"), Str::lit("http://a b"), Str::lit("http://a<b"), Str::lit("http://a>b")];
if t.pick(6) == 0 {
rt::push_bytes(&mut out, rt::text::repeat("a", 33).as_bytes());
rt::push_bytes(&mut out, ":x".as_bytes());
} else {
rt::push_bytes(&mut out, pool[t.pick(pool.len() as u64) as usize].as_bytes());
}
},
AutolinkShape::BadEmail => {
if t.pick(4) == 0 {
rt::push_bytes(&mut out, "a@".as_bytes());
rt::push_bytes(&mut out, rt::text::repeat("b", 64).as_bytes());
} else {
let pool: [Str; 6] = [Str::lit("@a"), Str::lit("a@"), Str::lit("a@-b.c"), Str::lit("a@b-.c"), Str::lit("a@b..c"), Str::lit("a@b@c")];
rt::push_bytes(&mut out, pool[t.pick(pool.len() as u64) as usize].as_bytes());
}
},
}
out
}

pub(crate) fn draw_markdown_doc(t: &mut Tape, block_count: u64) -> Str {
let mut out = Bytes::with_capacity((block_count * 48) as usize);
if t.pick(4) == 0 {
rt::push_bytes(&mut out, "\u{feff}".as_bytes());
}
let mut ref_id: u64 = 0;
for _ in 0..block_count {
let shape = BLOCK_SHAPES[t.pick(BLOCK_SHAPES.len() as u64) as usize];
let word = if matches!(shape, BlockShape::Rule) {
""
} else {
SHORT_WORDS[t.pick(SHORT_WORDS.len() as u64) as usize]
};
match shape {
BlockShape::Heading => {
let level = t.uint_span(1, 6);
rt::push_bytes(&mut out, rt::text::repeat("#", level).as_bytes());
rt::push_bytes(&mut out, rt::text(&[&" ", &word, &" 日本\n\n"]).as_bytes());
},
BlockShape::Paragraph => rt::push_bytes(&mut out, rt::text(&[&"See *", &word, &"* and `x < y` & **ok** 🌿.\n\n"]).as_bytes()),
BlockShape::Quote => rt::push_bytes(&mut out, rt::text(&[&"> ", &word, &"\n> second line\n\n"]).as_bytes()),
BlockShape::BulletList => rt::push_bytes(&mut out, rt::text(&[&"- [x] ", &word, &"\n- [ ] next\n\n"]).as_bytes()),
BlockShape::OrderedList => {
let start = t.uint_span(1, 5);
rt::push_bytes(&mut out, rt::text(&[&start, &". ", &word, &"\n", &(start + 1), &". more\n\n"]).as_bytes());
},
BlockShape::Fence => rt::push_bytes(&mut out, rt::text(&[&"```txt\n# ", &word, &"\na < b\n```\n\n"]).as_bytes()),
BlockShape::Rule => rt::push_bytes(&mut out, "---\n\n".as_bytes()),
BlockShape::Table => rt::push_bytes(&mut out, rt::text(&[&"| A | B |\n| :--- | ---: |\n| ", &word, &" | 1 |\n\n"]).as_bytes()),
BlockShape::RefPair => {
rt::push_bytes(&mut out, rt::text(&[&"Go [r", &ref_id, &"] now.\n\n[r", &ref_id, &"]: /p/", &word, &"\n\n"]).as_bytes());
ref_id += 1;
},
}
}
rt::bytes::bytes_::into_str_lossy(out)
}

pub(crate) fn draw_mixed_endings(t: &mut Tape, lf_doc: &str) -> Str {
let mut out = Bytes::with_capacity((lf_doc.len() as u64 * 2) as usize);
let mut prev_bare_cr = false;
for i in 0..lf_doc.len() as u64 {
let byte = lf_doc.as_bytes()[i as usize];
if byte == b'\n' {
// Avoid emitting LF right after a bare CR, which would fuse two breaks into one CRLF.
let ending: LineEnding = if prev_bare_cr {
if t.bool() {
LineEnding::Cr
} else {
LineEnding::Crlf
}
} else {
LINE_ENDINGS[t.pick(LINE_ENDINGS.len() as u64) as usize]
};
rt::push_bytes(&mut out, ending_text(ending).as_bytes());
prev_bare_cr = matches!(ending, LineEnding::Cr);
} else {
rt::push_byte(&mut out, byte);
prev_bare_cr = false;
}
}
rt::bytes::bytes_::into_str_lossy(out)
}

// Deterministic tests
#[test]
fn block_html_renders_paragraphs_headings_breaks_fences_quotes_lists_and_tables() {
rt::testing::check(|| {
assert_html_cases("block", &HTML_BLOCK_CASES.map(|(x0, x1)| (Str::from(x0), Str::from(x1))));
assert_html_contains("block-contains", &HTML_BLOCK_CONTAINS.map(|(x0, x1)| (Str::from(x0), Str::from(x1))));
assert!(!has(&to_html("#"), "id="));
assert!(!has(&to_html("--"), "<hr>"));
rt::assert_text(&"no-heading-id", &to_html_with("# Hi", Options { heading_ids: false, flavor: Flavor::Document, unsafe_html: false }), &"<h1>Hi</h1>\n");
rt::assert_text(&"nested-list", &to_html("- a\n  - b\n- c"), &"<ul>\n<li>a\n<ul>\n<li>b</li>\n</ul>\n</li>\n<li>c</li>\n</ul>\n");
let loose = to_html("- a\n\n- b");
assert!(has(&loose, "<li><p>a</p>"));
assert!(has(&loose, "<li><p>b</p>"));
let table = to_html("| a | b |\n|:--|--:|\n| 1 | 2 |");
assert!(has(&table, "<table>"));
assert!(has(&table, "<th style=\"text-align: left\">a</th>"));
assert!(has(&table, "<th style=\"text-align: right\">b</th>"));
assert!(has(&table, "<td style=\"text-align: right\">2</td>"));
let quote_prefix = "> > > x\n> >\n> > - a\n> > - b\n>\n> y";
rt::assert_text(&"quote-prefix-list", &common(quote_prefix), &"<blockquote>\n<blockquote>\n<blockquote>\n<p>x</p>\n</blockquote>\n<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n</blockquote>\n<p>y</p>\n</blockquote>\n");
Ok(())
});
}

#[test]
fn inline_html_renders_emphasis_tildes_code_spans_breaks_escapes_and_raw_html() {
rt::testing::check(|| {
assert_html_cases("inline", &HTML_INLINE_CASES.map(|(x0, x1)| (Str::from(x0), Str::from(x1))));
assert!(has(&to_html("| ~~~a~~~ |\n|---|\n| ~~~b~~ c ~~ |"), "<th>~<del>a</del>~</th>"));
rt::assert_text(&"unsafe-html", &to_html_with("<b>hi</b>", Options { unsafe_html: true, flavor: Flavor::Document, heading_ids: true }), &"<p><b>hi</b></p>\n");
for i in 0..COMMONMARK_INLINE_CASES.len() as u64 {
let (input, want) = &COMMONMARK_INLINE_CASES[i as usize];
rt::assert_text(&rt::text(&[&"cm-inline[", &i, &"]"]), &common(input), &want);
}
Ok(())
});
}

#[test]
fn links_images_autolinks_and_url_allowlist_enforce_commonmark_and_safe_schemes() {
rt::testing::check(|| {
assert_html_cases("link", &HTML_LINK_CASES.map(|(x0, x1)| (Str::from(x0), Str::from(x1))));
assert_html_contains("link-contains", &HTML_LINK_CONTAINS.map(|(x0, x1)| (Str::from(x0), Str::from(x1))));
for i in 0..HTML_LINK_ABSENT.len() as u64 {
let (input, forbidden) = &HTML_LINK_ABSENT[i as usize];
let got = to_html(input);
assert!(!got.contains(&**forbidden), "{}", rt::text(&[&"link-absent[", &i, &"]: found ", &forbidden, &" in ", &got]));
}
assert!(!safe_url("\x7fjavascript:alert(1)"));
assert!(!safe_url("java\x7fscript:alert(1)"));
assert!(safe_url("https://e.test/ok"));
assert!(safe_url("http://e.test/ok"));
assert!(safe_url("mailto:a@b.c"));
assert!(safe_url(""));
let mixed = "[bad](a b) [b2](https://e.test \"a\" \"b\") [b3](https://e.test \"abc\\\") [ok1](<a\\>b>) [ok2](<https://e.test/a)b>) [ok3](https://e.test \"a\\\\\") [b4](<a<b>) [b5](<x>\"t\")";
let rendered = to_html(mixed);
assert!(has(&rendered, "<a href=\"a&gt;b\">ok1</a>"));
assert!(has(&rendered, "<a href=\"https://e.test/a)b\">ok2</a>"));
assert!(has(&rendered, "<a href=\"https://e.test\" title=\"a\\\">ok3</a>"));
for &rejected in [">b2</a>", ">b3</a>", ">b4</a>", ">b5</a>"].iter() {
assert!(!has(&rendered, rejected));
}
Ok(())
});
}

#[test]
fn is_angle_autolink_matches_commonmark_6_5_uri_and_email_bodies() {
rt::testing::check(|| {
for valid in ANGLE_AUTOLINK_VALID.iter().copied() {
assert!(is_angle_autolink(valid.as_bytes()), "{}", rt::text(&[&"expected valid autolink: ", &valid]));
}
for invalid in ANGLE_AUTOLINK_INVALID.iter().copied() {
assert!(!is_angle_autolink(invalid.as_bytes()), "{}", rt::text(&[&"expected invalid autolink: ", &invalid]));
}
let label_63 = rt::text(&[&"a@", &rt::text::repeat("b", 63)]);
let label_64 = rt::text(&[&"a@", &rt::text::repeat("b", 64)]);
assert!(is_angle_autolink(label_63.as_bytes()));
assert!(!is_angle_autolink(label_64.as_bytes()));
let scheme_32 = rt::text(&[&rt::text::repeat("s", 32), &":x"]);
let scheme_33 = rt::text(&[&rt::text::repeat("s", 33), &":x"]);
assert!(is_angle_autolink(scheme_32.as_bytes()));
assert!(!is_angle_autolink(scheme_33.as_bytes()));
Ok(())
});
}

#[test]
fn ansi_rendering_styles_blocks_wraps_strips_controls_and_skips_osc_and_csi_sequences() {
rt::testing::check(|| {
let styled = to_ansi("# T\n\n- *a*\n\n\x60x\x60", 40);
for &token in ["\x1b[1m", "• ", "\x1b[3m", "\x1b[36m"].iter() {
assert!(has(&styled, token));
}
let evil = to_ansi("before \x1b[31mred\x1b]0;t\x07 after", 80);
assert!(!has(&evil, "\x1b[31m"));
assert!(!has(&evil, "\x1b]"));
let quoted = to_ansi("> a", 40);
assert!(has(&quoted, "│"));
assert!(has(&quoted, "a"));
assert!(has(&to_ansi("---", 40), "───"));
assert!(has(&to_ansi("\x60\x60\x60\nx\n\x60\x60\x60", 40), "\x1b[2m  x"));
let table = to_ansi("| a | b |\n|:--|--:|\n| xx | 1 |", 40);
assert!(has(&table, "│"));
assert!(has(&table, "xx │ 1"));
let wrapped = to_ansi(&rt::text::repeat("word ", 20), 20);
assert!(count(&wrapped, "\n") > 3);
let wide = to_ansi("| 日本語のとても長い見出し | b |\n|---|---|\n| 値 | 1 |", 12);
let lines = rt::text::lines_views(&wide);
assert_eq!(lines.len() as u64, 3);
assert!(has(lines[0], "日本語の\x1b[0m"));
assert!(!has(lines[0], "と"));
assert!(has(lines[0], " │ "));
assert!(has(lines[0], "b"));
assert!(has(lines[1], "─┼─"));
assert!(has(lines[2], "値"));
assert!(has(lines[2], " │ "));
assert!(has(lines[2], "1"));
for &line in lines.iter() {
assert_eq!(ans_width(line), 12);
}
let c1 = to_ansi("a \u{9b}31mred \u{9d}0;t\u{7} b", 80);
assert!(!has(&c1, "\u{9b}"));
assert!(!has(&c1, "\u{9d}"));
assert!(has(&c1, "red"));
assert!(has(&to_ansi("\x60\x60\x60\na\nb\n\x60\x60\x60", 40), "  a\n  b"));
for entry in ANSI_SEQUENCE_CASES.iter() {
assert_eq!(heme_ansi::sequence_end(entry.input.as_bytes(), 0), entry.end);
assert_eq!(ans_width(entry.input), entry.width);
}
rt::assert_text(&"ans-fit-osc", &ans_fit("\x1b]8;;https://example.com\x07link\x1b]8;;\x07", 2), &"\x1b]8;;https://example.com\x07li\x1b[0m");
Ok(())
});
}

#[test]
fn adversarial_and_deep_inputs_stay_bounded_and_linear_in_steps_and_output_size() {
rt::testing::check(|| {
let deep = to_html(&rt::str_concat(&rt::text::repeat("> ", 500), "x"));
assert!(has(&deep, "x"));
assert_eq!(count(&deep, "<blockquote>"), 500);
let quotes = rt::text::repeat("> ", 40);
let open_quotes = rt::text::repeat("<blockquote>\n", 40);
let close_quotes = rt::text::repeat("</blockquote>\n", 40);
rt::assert_text(&"nested-40", &common(&rt::text(&[&quotes, &"deep"])), &rt::text(&[&open_quotes, &"<p>deep</p>\n", &close_quotes]));
assert!(has(&to_html(&rt::text::repeat("[", 20_000)), "[["));
assert!(has(&to_html(&rt::str_concat("a", &rt::text::repeat("*", 20_000))), "***"));
assert!(to_html(&rt::str_concat("a", &rt::text::repeat("\x60", 20_000))).len() > 20_000);
assert!(to_html(&rt::text::repeat("a](", 10_000)).len() > 30_000);
assert!(to_html(&rt::text::repeat("|a", 10_000)).len() > 20_000);
let unclosed_links = rt::str_concat(&rt::text::repeat("[a](", 200_000), ")");
assert!(to_html(&unclosed_links).len() > 700_000);
let mixed_delims = rt::str_concat(&rt::text::repeat("*b ", 100_000), &rt::text::repeat("a_ ", 100_000));
assert!(to_html(&mixed_delims).len() > 500_000);
assert!(to_html(&rt::text::repeat("<", 600_000)).len() > 600_000);
let depth: u64 = 2000;
let opens = rt::text::repeat("[", depth);
let closes = rt::text::repeat(")", depth);
for (middle, tail) in MALFORMED_LINK_BOMBS.iter() {
let input = rt::str_concat(&rt::str_concat(&opens, &rt::text::repeat(middle, depth)), &rt::str_concat(tail, &closes));
assert!(html_within_25m(&input).len() > input.len());
}
let header = rt::str_concat(&rt::text::repeat("|a", 2000), "|\n");
let separator = rt::str_concat(&rt::text::repeat("|-", 2000), "|\n");
let rows = rt::text::repeat("|x|\n", 2000);
let bomb = rt::str_concat(&rt::str_concat(&header, &separator), &rows);
let bomb_html = html_within_25m(&bomb);
let bomb_ansi = ansi_within_25m(&bomb, 80);
assert!((bomb_html.len() as u64) < bomb.len() as u64 * 12);
assert!((bomb_ansi.len() as u64) < bomb.len() as u64 * 12);
assert!(has(&bomb_html, "<td>x</td>"));
assert!(has(&bomb_ansi, "x"));
assert_eq!(count(&to_html("| a | b | c |\n|---|---|---|\n| 1 |"), "<td>"), 3);
Ok(())
});
}

#[test]
fn htmlstream_matches_to_html_across_fixed_and_mixed_chunk_splits_and_flushes_closed_blocks() {
rt::testing::check(|| {
let chunk_sizes: [u64; 6] = [1, 2, 3, 5, 7, 13];
for i in 0..STREAM_HTML_DOCS.len() as u64 {
let doc = STREAM_HTML_DOCS[i as usize];
let want = to_html(doc);
for &chunk in chunk_sizes.iter() {
let got = stream_html_at(doc, chunk);
assert!(&got == want.as_bytes());
}
let mut t = Tape::fresh(0x9e37_79b9_7f4a_7c15 + i);
for _ in 0u64..24 {
let mut hs = HtmlStream::new(Options::plain());
let mut out = Bytes::with_capacity((doc.len() as u64 * 2 + 64) as usize);
let mut at: u64 = 0;
while at < doc.len() as u64 {
let end = at + draw_chunk_take(&mut t, doc.len() as u64 - at, 13);
rt::push_bytes(&mut out, hs.render(&doc[at as usize..end as usize]).as_bytes());
at = end;
}
rt::push_bytes(&mut out, hs.finish().as_bytes());
assert!(&out == want.as_bytes());
}
}
let mut stream = HtmlStream::new(Options::plain());
rt::assert_text(&"flush-fence", &stream.render("\x60\x60\x60\nx\n\x60\x60\x60\n"), &"<pre><code>x</code></pre>\n");
rt::assert_text(&"hold-hello", &stream.render("hello"), &"");
rt::assert_text(&"hold-world", &stream.render(" world"), &"");
rt::assert_text(&"finish-tail", &stream.finish(), &"<p>hello world</p>\n");
rt::assert_text(&"finish-again", &stream.finish(), &"");
let nested = "[a *[b **c**](/b)* d](/a)";
let nested_want = to_html(nested);
assert!(&stream_html_at(nested, 1) == nested_want.as_bytes());
assert!(has(&nested_want, "[a <em><a href=\"/b\">b <strong>c</strong></a></em> d](/a)"));
Ok(())
});
}

#[test]
fn out_reuse_malformed_utf_8_replacement_and_renderer_bookmark_replay_match_expected_output() {
rt::testing::check(|| {
let src = "\u{feff}# Test\r\n\r\n[🌿][ref]\r\n\r\n- list\n  - two\n\n| [ref] | c |\r\n| :--- | ---: |\r\n| www.a.b | x |\n\n[ref]: /ok";
let input = src.as_bytes();
let expected = to_html_with(src, Options::gfm());
assert!(has(&expected, "<h1>Test</h1>\n"));
assert_eq!(count(&expected, "href=\"/ok\""), 2);
for cut in 0..=input.len() as u64 {
let mut renderer = Renderer::html(Options::gfm());
let mut out = Out::new(512);
renderer.feed(&input[..cut as usize], &mut out);
let written = out.view_of().len() as u64;
let point = begin_index(&mut renderer);
renderer.feed(&input[cut as usize..input.len()], &mut out);
assert_eq!(out.view_of().len() as u64, written);
rewind(&mut renderer, point);
renderer.feed(&input[cut as usize..input.len()], &mut out);
renderer.finish_into(&mut out);
rt::assert_text(&rt::text(&[&"bookmark-", &cut]), &out.finish(), &expected);
}
let mut reused = Out::new(0);
reused.raw(&rt::text::repeat("abc", 45_000));
assert_eq!(reused.view_of().len() as u64, 135_000);
reused.clear();
assert_eq!(reused.view_of().len() as u64, 0);
reused.num(1234);
reused.raw("!");
rt::assert_text(&"out-reuse", &reused.finish(), &"1234!");
let mut bad_renderer = Renderer::html(Options::commonmark());
let mut bad_out = Out::new(16);
bad_renderer.feed(b"hi\xff!\n\n", &mut bad_out);
bad_renderer.finish_into(&mut bad_out);
rt::assert_text(&"bad-utf8", &bad_out.finish(), &"<p>hi\u{fffd}!</p>\n");
Ok(())
});
}

#[test]
fn large_render_text_with_deferred_references_matches_indexed_output_across_chunk_boundaries() {
rt::testing::check(|| {
let pad = rt::text::repeat("plain paragraph line without specials\n\n", 2000);
let pad_no_nl = rt::text::repeat("x", 70_000);
let pad_crlf = rt::text::repeat("line with crlf\r\n", 4500);
let pad_open = rt::text::repeat("paragraph continuation line\n", 2400);
let pad_a = rt::text::repeat("a", 65_520);
let pad_b = rt::text::repeat("b\n\n", 21_800);
let cases: [Str; 8] = [rt::text(&[&"[late]\n\n", &pad, &"[late]: /end \"End\"\n"]), rt::text(&[&"[none]\n\n", &pad, &"no definition marker here\n"]), rt::text(&[&"[late]\n\n", &pad, &"```\n[late]: /fenced\n```\n"]), rt::text(&[&"[late]\n\n", &pad_open, &"[late]: /not-interrupting\n"]), rt::text(&[&"[late]\r\n\r\n", &pad_crlf, &"[late]: /crlf\r\n"]), rt::text(&[&"[late]\n\n", &pad_no_nl, &"\n\n[late]: /after-long-line\n"]), rt::text(&[&"[late]\n\n", &pad_a, &"\n\n[late]: /near-64k ", &pad_no_nl, &"\n"]), rt::text(&[&"[late]\n\n", &pad_b, &"[late]: /open\n", &pad_open, &"\n"])];
for doc in cases.iter() {
assert_eq!(&*to_html_with(doc, Options::commonmark()), &*render_indexed(doc, Renderer::html(Options::commonmark())));
assert_eq!(&*to_html_with(doc, Options::gfm()), &*render_indexed(doc, Renderer::html(Options::gfm())));
}
// ANSI strips control sequences before parsing, so `]\x1b[0m:` still forms a definition.
let ansi_doc = rt::text(&[&"[late]\n\n", &pad, &"[late]\u{001b}[0m: /ansi\n"]);
assert_eq!(&*to_ansi(&ansi_doc, 80), &*render_indexed(&ansi_doc, Renderer::ansi(80, Flavor::Document)));
Ok(())
});
}

#[test]
fn staged_html_escape_plain_table_rollback_raw_tagfilter_refs_fence_bulk_and_ansi_fast_paths_match_expected_output() {
rt::testing::check(|| {
let plain_rows = rt::text::repeat("| alpha_worker_01234567890123w | beta_value_0123456789 | gamma |\n", 36);
let table = rt::text(&[&"| A | B | C |\n| :--- | :---: | ---: |\n", &plain_rows, &"| ok | *em* | end |\n| esc \\| pipe | x | y |\n| see | www.example.com | z |\n| short |\n| a | b | c | extra |\n"]);
let table_html = to_html_with(&table, Options::gfm());
assert!(has(&table_html, "<em>em</em>"));
assert!(has(&table_html, "esc | pipe"));
assert!(has(&table_html, "href=\"http://www.example.com\""));
assert!(has(&table_html, "alpha_worker_01234567890123w"));
assert!(!has(&table_html, "extra"));
assert_eq!(&*table_html, &*render_indexed(&table, Renderer::html(Options::gfm())));
let esc_body = rt::text::repeat("a<b&c>d\"e'f0123456789abcdef\n", 120);
let long_esc = rt::text(&[&"```txt\n", &esc_body, &"```\n"]);
assert!(has(&to_html_with(&long_esc, Options::gfm()), "a&lt;b&amp;c&gt;d&quot;e'f"));
assert!(has(&to_html_with(&long_esc, Options::plain()), "a&lt;b&amp;c&gt;d&quot;e&#39;f"));
let unsafe_gfm = Options { flavor: Flavor::Gfm, unsafe_html: true, heading_ids: false };
let raw_doc = "<TITLE>t</TITLE><TEXTAREA>a</TEXTAREA><STYLE>s</STYLE><XMP>x</XMP><IFRAME>i</IFRAME><NOEMBED>e</NOEMBED><NOFRAMES>f</NOFRAMES><SCRIPT>j</SCRIPT><PLAINTEXT>p\n\n<DIV>ok</DIV>\n\n<pRe>keep</PrE>\n";
let raw_out = to_html_with(raw_doc, unsafe_gfm);
for tag in GFM_FILTERED_TAGS.iter().copied() {
assert!(has(&raw_out, tag));
}
assert!(has(&raw_out, "<DIV>ok</DIV>"));
assert!(has(&raw_out, "<pRe>keep</PrE>"));
let key_128 = rt::text::repeat("a", 128);
let key_129 = rt::text::repeat("b", 129);
let ref_doc = rt::text(&[&"[", &key_128, &"] [", &key_129, &"] [Foo  \n Bar] [Caf\u{00e9}]\n\n[", &key_128, &"]: /one\n[", &key_128, &"]: /dup\n[", &key_129, &"]: /two\n[foo bar]: /three\n[caf\u{00e9}]: /four\n"]);
let ref_out = to_html_with(&ref_doc, Options::gfm());
assert!(has(&ref_out, "href=\"/one\""));
assert!(!has(&ref_out, "/dup"));
assert!(has(&ref_out, "href=\"/two\""));
assert!(has(&ref_out, "href=\"/three\""));
assert!(has(&ref_out, "href=\"/four\""));
// Fence bulk copy: 0 to 3 leading spaces, tab indent, CRLF mid-fence, and 17-byte chunk splits.
let fence_doc = "```\nplain\n one\n  two\n   three\n\ttab\n  `` not close\n   ```\n\n~~~\r\ncrlf\r\n~~~\r\n";
let fence_want = to_html_with(fence_doc, Options::gfm());
assert_eq!(&*fence_want, &*render_indexed(fence_doc, Renderer::html(Options::gfm())));
let mut fence_out = Out::new(256);
let mut fence_renderer = Renderer::html(Options::gfm());
let fence_bytes = fence_doc.as_bytes();
let mut at: u64 = 0;
while at < fence_bytes.len() as u64 {
let end = at + (fence_bytes.len() as u64 - at).min(17);
fence_renderer.feed(&fence_bytes[at as usize..end as usize], &mut fence_out);
at = end;
}
fence_renderer.finish_into(&mut fence_out);
rt::assert_text(&"fence-bulk-17", &fence_out.finish(), &fence_want);
let ww_lane = rt::text(&[&rt::text::repeat("a", 30), &" www.example.com"]);
for (sample, capacity) in [(ww_lane, 128u64), (Str::lit("hello \nworld"), 64)].iter() {
let mut out = Out::new(*capacity);
let mut renderer = Renderer::ansi(80, Flavor::Gfm);
renderer.feed(sample.as_bytes(), &mut out);
renderer.finish_into(&mut out);
assert_eq!(&*out.finish(), &*render_indexed(sample, Renderer::ansi(80, Flavor::Gfm)));
}
let narrow = to_ansi("| HeadOne | HeadTwo |\n| --- | ---: |\n| plain | **bold** |\n", 8);
let narrow_lines = rt::text::lines_views(&narrow);
assert_eq!(narrow_lines.len() as u64, 3);
assert!(has(narrow_lines[0], "Hea\x1b[0m"));
assert!(!has(narrow_lines[0], "Head"));
assert!(has(narrow_lines[0], " │ "));
assert!(narrow_lines[1] == "────┼────");
assert!(has(narrow_lines[2], "pla\x1b[0m"));
assert!(!has(narrow_lines[2], "plain"));
assert!(has(narrow_lines[2], "\x1b[1mbol\x1b[0m"));
assert!(!has(narrow_lines[2], "bold"));
// Two columns clamp to the 3-cell floor plus the 3-cell separator (width 9).
for &line in narrow_lines.iter() {
assert_eq!(ans_width(line), 9);
}
Ok(())
});
}

#[test]
fn eventstream_matches_parse_events_across_chunk_splits_for_all_block_and_inline_kinds() {
rt::testing::check(|| {
let mut doc_buf = Bytes::new();
rt::push_bytes(&mut doc_buf, "\u{feff}# Title *em* **strong** ~~del~~\r\n\r\n".as_bytes());
rt::push_bytes(&mut doc_buf, "Subhead 日本語\r\n---\r\n\r\n".as_bytes());
rt::push_bytes(&mut doc_buf, "Para with ` a\nb `, &amp;, \\*, [ref][r], [bad](javascript:alert(1)), ![alt *🌿*](/i.png \"t\")  \r\n".as_bytes());
rt::push_bytes(&mut doc_buf, "and <https://example.com> <javascript:alert(1)> <user@example.com> mailto:m@b.c www.example.com and <b>tag</b>.\r\n\r\n".as_bytes());
rt::push_bytes(&mut doc_buf, "> > nested quote\n> lazy\n>\n> outer\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "- [x] done\n- [ ] todo\n  - nested\n\n3. three\n4. four\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "- loose a\n\n- loose b\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "---\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "<div>raw block</div>\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "    indented\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "```rust\nlet x = 1\n```\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "| Plain | Left | Center | Right |\n".as_bytes());
rt::push_bytes(&mut doc_buf, "| --- | :--- | :---: | ---: |\n".as_bytes());
rt::push_bytes(&mut doc_buf, "| a | `x|y` | p\\|q | 9 |\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "[r]: https://example.com \"Example\"\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "~~~md\nunclosed fence".as_bytes());
let doc = rt::bytes::bytes_::into_str_lossy(doc_buf);
let mut one_shot = Bytes::with_capacity((doc.len() as u64 * 4 + 128) as usize);
parse_events(&doc, Flavor::Gfm, |batch, inlines| push_batch_trace(&mut one_shot, inlines, batch));
let want = rt::bytes::bytes_::into_str_lossy(one_shot);
assert_clean_trace("one-shot", &want);
for marker in EVENT_TRACE_MARKERS.iter().copied() {
assert!(has(&want, marker), "{}", rt::text(&[&"missing event marker: ", &marker]));
}
let sizes: [u64; 8] = [1, 2, 3, 5, 7, 13, 64, doc.len() as u64 + 10];
for &size in sizes.iter() {
let got = stream_events_trace(&doc, Flavor::Gfm, size);
assert_eq!(&*got, &*want);
}
assert_eq!(&*stream_events_trace("", Flavor::Gfm, 1), "");
assert_eq!(&*stream_events_trace("   \r\n\t\n\r", Flavor::Gfm, 1), "");
let sample: &[u8] = b"abcdef";
let oob = Span { start: 4, end: 99 };
let inverted = Span { start: 5, end: 2 };
assert_eq!(oob.slice(sample).len() as u64, 0);
assert_eq!(inverted.len(), 0);
assert!(inverted.is_empty());
assert_eq!(inverted.slice(sample).len() as u64, 0);
Ok(())
});
}

#[test]
fn eventstream_preserves_ansi_escapes_long_delimiters_table_cells_bookmarks_and_empty_chunks() {
rt::testing::check(|| {
let ansi_trace = stream_events_trace("hi \u{001b}[31mred\u{001b}[0m\n", Flavor::Document, 2);
assert!(has(&ansi_trace, "\u{001b}[31mred\u{001b}[0m"));
// Flanking delimiter runs longer than 64 bytes emit as a single Text event.
let stars = rt::text::repeat("*", 80);
assert!(has(&stream_events_trace(&rt::text(&[&"a ", &stars, &"b"]), Flavor::CommonMark, 7), &rt::text(&[&"[T:\"a \",T:\"", &stars, &"\",T:\"b\"]"])));
assert!(has(&stream_events_trace(&rt::text(&[&"a", &stars]), Flavor::CommonMark, 7), &rt::text(&[&"[T:\"a\",T:\"", &stars, &"\"]"])));
let table_doc = rt::text(&[&"| `a \\| b` |\n|---|\n| `x \\| y` and z \\| w |\n| x \\| ", &stars, &"b |\n"]);
let mut cell_out = Bytes::new();
parse_events(&table_doc, Flavor::Gfm, |batch, inlines| {
for &event in batch.events.iter() {
if let Block::Table { text, layout } = event {
let table = text.slice(batch.text);
for col_index in layout.start..layout.end {
push_cell_inlines(&mut cell_out, inlines, "H:", batch.columns[col_index as usize].cell.slice(table));
}
let mut at = layout.body;
let mut spans: Vec<Span> = Vec::new();
while at < table.len() as u64 {
let newline = rt::bytes::find_byte(table, at, table.len() as u64, b'\n');
let row = &table[at as usize..newline as usize];
split_table_row(row, &mut spans);
for &span in spans.iter() {
push_cell_inlines(&mut cell_out, inlines, "B:", span.slice(row));
}
at = if newline < table.len() as u64 {
newline + 1
} else {
table.len() as u64
};
}
}
}
});
let cell_trace = rt::bytes::bytes_::into_str_lossy(cell_out);
assert_clean_trace("cell-trace", &cell_trace);
assert!(has(&cell_trace, "H:C:\"a | b\";"));
assert!(has(&cell_trace, "B:C:\"x | y\";T:\" and z | w\";"));
assert!(has(&cell_trace, &rt::text(&[&"B:T:\"x | \";T:\"", &stars, &"\";T:\"b\";"])));
let info_trace = stream_events_trace("``` c\\+\\+\nbody\n```\n", Flavor::Gfm, 3);
assert!(has(&info_trace, "\" c\\\\+\\\\+\":\"body\\n\""));
let src = "# Top\n\n[go][dst]\n\n[dst]: /target\n";
let bytes = src.as_bytes();
let expected = stream_events_trace(src, Flavor::Gfm, bytes.len() as u64);
let mut probe = EventStream::new(Flavor::Gfm);
let mut early_batches: u64 = 0;
probe.feed(b"# Top\n\n", |_, _inlines| {
early_batches += 1;
});
assert_eq!(early_batches, 1);
assert_eq!(probe.deferred_bytes(), 0);
probe.feed(b"[go][dst]\n\n", |_, _inlines| {
early_batches += 1;
});
assert_eq!(early_batches, 1);
assert!(probe.deferred_bytes() > 0);
for cut in 0..=bytes.len() as u64 {
let mut stream = EventStream::new(Flavor::Gfm);
let mut out = Bytes::with_capacity(256);
stream.feed(&bytes[..cut as usize], |batch, inlines| push_batch_trace(&mut out, inlines, batch));
let before = out.len() as u64;
let point = stream.begin_index();
stream.feed(&bytes[cut as usize..bytes.len()], |batch, inlines| push_batch_trace(&mut out, inlines, batch));
assert_eq!(out.len() as u64, before);
stream.rewind(point);
stream.feed(&bytes[cut as usize..bytes.len()], |batch, inlines| push_batch_trace(&mut out, inlines, batch));
stream.finish(|batch, inlines| push_batch_trace(&mut out, inlines, batch));
let got = rt::bytes::bytes_::into_str_lossy(out);
assert_clean_trace(&rt::text(&[&"event-bm-", &cut]), &got);
assert_eq!(&*got, &*expected);
}
let mut empty_stream = EventStream::new(Flavor::Gfm);
let mut empty_out = Bytes::new();
let empty_chunks: [&[u8]; 4] = [&b""[..], &b"line1\r"[..], &b""[..], &b"\n\n#\n"[..]];
for &chunk in empty_chunks.iter() {
empty_stream.feed(chunk, |batch, inlines| push_batch_trace(&mut empty_out, inlines, batch));
}
empty_stream.finish(|batch, inlines| push_batch_trace(&mut empty_out, inlines, batch));
let empty_trace = rt::bytes::bytes_::into_str_lossy(empty_out);
assert_eq!(&*empty_trace, &*stream_events_trace("line1\r\n\n#\n", Flavor::Gfm, 1));
assert!(has(&empty_trace, "H1[0..0]=\"\""));
Ok(())
});
}

#[test]
fn deferred_bytes_counts_partial_lines_and_stored_reference_definitions() {
rt::testing::check(|| {
let long_url = rt::text::repeat("u", 2000);
let long_key = rt::text::repeat("k", 300);
let def_block = rt::text(&[&"[", &long_key, &"]: /", &long_url, &"\n\n"]);
let partial_chunk = rt::text::repeat("x", 1500);
let mut renderer = Renderer::html(Options::gfm());
let mut out = Out::new(64);
renderer.feed(def_block.as_bytes(), &mut out);
assert_eq!(renderer.deferred_bytes(), 0);
renderer.feed(b"[later]\n\n", &mut out);
let after_ref = renderer.deferred_bytes();
assert!(after_ref >= 2300);
renderer.feed(partial_chunk.as_bytes(), &mut out);
assert_eq!(renderer.deferred_bytes(), after_ref + 1500);
let mut stream = EventStream::new(Flavor::Gfm);
stream.feed(def_block.as_bytes(), |_, _inlines| {});
assert_eq!(stream.deferred_bytes(), 0);
stream.feed(b"[later]\n\n", |_, _inlines| {});
let stream_base = stream.deferred_bytes();
assert!(stream_base >= 2300);
stream.feed(partial_chunk.as_bytes(), |_, _inlines| {});
assert_eq!(stream.deferred_bytes(), stream_base + 1500);
Ok(())
});
}

#[test]
fn batch_source_offsets_match_original_bytes_across_line_endings_bom_prefixes_tabs_nul_and_eof() {
rt::testing::check(|| {
let lf = "hello\nworld\n\n# Head\n\n---\n\n<div>ok</div>\n\n#\n";
let lf_bytes = lf.as_bytes();
let mut lf_hits: Vec<Str> = Vec::new();
parse_events(lf, Flavor::Gfm, |batch, _inlines| {
assert_eq!(batch.sources.len() as u64, batch.events.len() as u64);
for i in 0..batch.events.len() as u64 {
let span = batch.sources[i as usize];
match batch.events[i as usize] {
Block::Para { text, .. } => {
assert_eq!(batch.runs.len() as u64, 1);
assert!(batch.source_span(text) == text);
assert_src_slice(lf_bytes, span, "hello\nworld");
assert_src_slice(lf_bytes, batch.source_span(Span { start: 6, end: 11 }), "world");
lf_hits.push(Str::lit("P"));
},
Block::Heading { text, .. } => {
if text.is_empty() {
assert_eq!(batch.runs.len() as u64, 0);
assert_src_slice(lf_bytes, span, "#");
assert!(batch.source_span(text) == (Span { start: span.start, end: span.start }));
lf_hits.push(Str::lit("HE"));
} else {
assert_eq!(batch.runs.len() as u64, 1);
assert_src_slice(lf_bytes, span, "# Head");
assert_src_slice(lf_bytes, batch.source_span(text), "Head");
lf_hits.push(Str::lit("H"));
}
},
Block::Rule => {
assert_eq!(batch.runs.len() as u64, 0);
assert_src_slice(lf_bytes, span, "---");
assert_eq!(batch.text.len() as u64, 0);
assert!(batch.source_span(Span { start: 0, end: 0 }) == (Span { start: span.start, end: span.start }));
lf_hits.push(Str::lit("R"));
},
Block::Raw(text) => {
assert_eq!(batch.runs.len() as u64, 1);
assert_src_slice(lf_bytes, span, "<div>ok</div>");
assert_src_slice(lf_bytes, batch.source_span(text), "<div>ok</div>\n");
lf_hits.push(Str::lit("X"));
},
_ => assert!(false, "{}", "unexpected LF block event"),
}
}
});
assert_eq!(lf_hits.len() as u64, 5);
let mut buf = Bytes::new();
rt::push_bytes(&mut buf, "\u{feff}# Title 日本\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "[ref]: /u\r\nSub\r\n---\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "> first\x00a\r\n> second 🌿  \r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "```rust\r\nlet x = 1\r\n```\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "  ```rs\r\n\tx\r\n  ```\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "    ind1\r\n\r\n    ind2\r\n    \r\n".as_bytes());
rt::push_bytes(&mut buf, "intro\r\n  | A | B |\r\n  | - | - |\r\n  | 1 | 2 |\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "- [x] done\r\n\r\n- next\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "~~~md\r\nunclosed".as_bytes());
let doc = rt::bytes::bytes_::into_str_lossy(buf);
let doc_bytes = doc.as_bytes();
let mut saw: Vec<Str> = Vec::new();
parse_events(&doc, Flavor::Gfm, |batch, _inlines| {
assert_eq!(batch.sources.len() as u64, batch.events.len() as u64);
for i in 0..batch.events.len() as u64 {
let span = batch.sources[i as usize];
match batch.events[i as usize] {
Block::Heading { level: 1, text } => {
assert_src_slice(doc_bytes, span, "# Title 日本");
assert_src_slice(doc_bytes, batch.source_span(text), "Title 日本");
saw.push(Str::lit("H1"));
},
Block::Heading { level: 2, text } => {
assert_src_slice(doc_bytes, span, "Sub\r\n---");
assert_src_slice(doc_bytes, batch.source_span(text), "Sub");
saw.push(Str::lit("H2"));
},
Block::Heading { .. } => assert!(false, "{}", "unexpected heading level"),
Block::Quote(1) => {
assert_src_slice(doc_bytes, span, "> first\x00a\r\n> second 🌿  ");
saw.push(Str::lit("Q"));
},
Block::EndQuote(1) => {
assert!(span.is_empty());
saw.push(Str::lit("/Q"));
},
Block::Para { text, parent } => {
let mapped = batch.source_span(text);
if matches!(parent, None) {
if !saw.is_empty() && saw[saw.len() - 1] == "Q" {
assert_src_slice(doc_bytes, span, "first\x00a\r\n> second 🌿");
assert_src_slice(doc_bytes, mapped, "first\x00a\r\n> second 🌿");
assert_src_slice(doc_bytes, batch.source_span(Span { start: text.start, end: text.start + 7 }), "first\x00a");
assert_src_slice(doc_bytes, batch.source_span(Span { start: text.start + 7, end: text.start + 8 }), "\r\n");
assert_src_slice(doc_bytes, batch.source_span(Span { start: text.start + 8, end: text.end }), "second 🌿");
saw.push(Str::lit("PQ"));
} else {
assert_src_slice(doc_bytes, span, "intro");
assert_src_slice(doc_bytes, mapped, "intro");
saw.push(Str::lit("PI"));
}
} else if saw[saw.len() - 1] == "LI1" {
assert_src_slice(doc_bytes, span, "done");
assert_src_slice(doc_bytes, mapped, "done");
saw.push(Str::lit("PL1"));
} else {
assert_src_slice(doc_bytes, span, "next");
assert_src_slice(doc_bytes, mapped, "next");
saw.push(Str::lit("PL2"));
}
},
Block::Code { info, text } => {
let info_span = batch.source_span(info);
let text_span = batch.source_span(text);
let info_bytes = info.slice(batch.text);
if info_bytes.len() == 4 {
assert_src_slice(doc_bytes, span, "```rust\r\nlet x = 1\r\n```");
assert_src_slice(doc_bytes, info_span, "rust");
assert_src_slice(doc_bytes, text_span, "let x = 1\r\n");
saw.push(Str::lit("C1"));
} else if info_bytes.len() == 2 && info_bytes[0] == b'r' {
// Partial tab expansion: both spare spaces map back to the single tab byte.
assert_src_slice(doc_bytes, span, "```rs\r\n\tx\r\n  ```");
assert_src_slice(doc_bytes, info_span, "rs");
assert_src_slice(doc_bytes, text_span, "\tx\r\n");
assert_src_slice(doc_bytes, batch.source_span(Span { start: text.start, end: text.start + 1 }), "\t");
assert_src_slice(doc_bytes, batch.source_span(Span { start: text.start + 1, end: text.start + 2 }), "\t");
assert_src_slice(doc_bytes, batch.source_span(Span { start: text.start + 2, end: text.start + 3 }), "x");
saw.push(Str::lit("C2"));
} else if info.is_empty() {
assert_src_slice(doc_bytes, span, "    ind1\r\n\r\n    ind2");
assert_src_slice(doc_bytes, text_span, "ind1\r\n\r\n    ind2\r\n");
saw.push(Str::lit("C3"));
} else {
// Unterminated EOF: synthetic newline maps to zero bytes at doc end.
assert_src_slice(doc_bytes, span, "~~~md\r\nunclosed");
assert_src_slice(doc_bytes, info_span, "md");
assert_src_slice(doc_bytes, text_span, "unclosed");
assert_eq!(text_span.end, doc_bytes.len() as u64);
saw.push(Str::lit("C4"));
}
},
Block::Table { text, layout } => {
assert_src_slice(doc_bytes, span, "| A | B |\r\n  | - | - |\r\n  | 1 | 2 |");
assert_src_slice(doc_bytes, batch.source_span(text), "| A | B |\r\n  | - | - |\r\n  | 1 | 2 |\r\n");
let first_col = batch.columns[layout.start as usize].cell;
let second_col = batch.columns[(layout.start + 1) as usize].cell;
assert_src_slice(doc_bytes, batch.source_span(Span { start: text.start + first_col.start, end: text.start + first_col.end }), "A");
assert_src_slice(doc_bytes, batch.source_span(Span { start: text.start + second_col.start, end: text.start + second_col.end }), "B");
saw.push(Str::lit("T"));
},
Block::Item { task: TaskState::Checked, .. } => {
assert_src_slice(doc_bytes, span, "- [x] done");
saw.push(Str::lit("LI1"));
},
Block::Item { .. } => {
assert_src_slice(doc_bytes, span, "- next");
saw.push(Str::lit("LI2"));
},
Block::EndItem => {
assert!(span.is_empty());
saw.push(Str::lit("/LI"));
},
Block::EndList { count: 1, .. } => {
assert!(span.is_empty());
saw.push(Str::lit("/L"));
},
_ => assert!(false, "{}", "unexpected CRLF block event"),
}
}
});
assert_eq!(saw.len() as u64, 17);
let mixed = "[r]: /u\r\nSub\r===\r\r```a\rhi\r```\r\n> > a\r\n> b\r\n\r\n> - x\r\n>\r\n> - y\r\n";
let mixed_bytes = mixed.as_bytes();
let mut mixed_hits: u64 = 0;
parse_events(mixed, Flavor::Gfm, |batch, _inlines| {
assert_eq!(batch.sources.len() as u64, batch.events.len() as u64);
for i in 0..batch.events.len() as u64 {
let span = batch.sources[i as usize];
match batch.events[i as usize] {
Block::Heading { text, .. } => {
assert_src_slice(mixed_bytes, span, "Sub\r===");
assert_src_slice(mixed_bytes, batch.source_span(text), "Sub");
mixed_hits += 1;
},
Block::Code { info, text } => {
assert_src_slice(mixed_bytes, span, "```a\rhi\r```");
assert_src_slice(mixed_bytes, batch.source_span(info), "a");
assert_src_slice(mixed_bytes, batch.source_span(text), "hi\r");
mixed_hits += 1;
},
Block::Quote(2) => {
assert_src_slice(mixed_bytes, span, "> > a\r\n> b");
mixed_hits += 1;
},
Block::Quote(1) => {
assert_src_slice(mixed_bytes, span, "> - x\r\n>\r\n> - y");
mixed_hits += 1;
},
Block::Item { position: ItemPosition::First(_), .. } => {
assert_src_slice(mixed_bytes, span, "- x");
mixed_hits += 1;
},
Block::Item { position: ItemPosition::Next, .. } => {
assert_src_slice(mixed_bytes, span, "- y");
mixed_hits += 1;
},
_ => {},
}
}
});
assert_eq!(mixed_hits, 6);
let tab_doc = ">\t<!--x-->\n>\n>\t  a\n";
let tab_bytes = tab_doc.as_bytes();
let mut tab_hits: u64 = 0;
parse_events(tab_doc, Flavor::Gfm, |batch, _inlines| {
for i in 0..batch.events.len() as u64 {
let span = batch.sources[i as usize];
match batch.events[i as usize] {
Block::Raw(text) => {
let text_span = batch.source_span(text);
assert!(span.start <= text_span.start);
assert_src_slice(tab_bytes, span, "\t<!--x-->");
assert_src_slice(tab_bytes, text_span, "\t<!--x-->\n");
tab_hits += 1;
},
Block::Code { text, .. } => {
let text_span = batch.source_span(text);
assert!(span.start <= text_span.start);
assert_src_slice(tab_bytes, span, "\t  a");
assert_src_slice(tab_bytes, text_span, "a\n");
tab_hits += 1;
},
_ => {},
}
}
});
assert_eq!(tab_hits, 2);
for i in 0..MARKER_ONLY_QUOTE_TRACES.len() as u64 {
let (input, want) = &MARKER_ONLY_QUOTE_TRACES[i as usize];
let got = source_trace(input, Flavor::Gfm, 1);
rt::assert_text(&rt::text(&[&"quote-marker[", &i, &"]"]), &got, &want);
}
Ok(())
});
}

#[test]
fn batch_source_offsets_are_chunk_invariant_across_crlf_splits_bookmarks_and_oob_clamping() {
rt::testing::check(|| {
let mut buf = Bytes::new();
rt::push_bytes(&mut buf, "\u{feff}# Top\r\n\r\n<!--x-->\r\n\r\n<div>x</div>\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "> > deep\r\n> shallow\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "[go][dst]\r\n\r\n```sh\r\necho 1\r\n```\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "a\r\rb\r\n\r\n[dst]: /ok\r\n".as_bytes());
rt::push_bytes(&mut buf, "tail no eol".as_bytes());
let doc = rt::bytes::bytes_::into_str_lossy(buf);
let raw = doc.as_bytes();
let full = source_trace(&doc, Flavor::Gfm, raw.len() as u64 + 1);
for &size in [1u64, 2, 3, 5, 7, 13, 32].iter() {
let got = source_trace(&doc, Flavor::Gfm, size);
assert_eq!(&*got, &*full);
}
let bm_doc = "\u{feff}<!--x-->\r\n\r\n[go][r]\r\n\r\n[r]: /t\r\n";
let bm_bytes = bm_doc.as_bytes();
let bm_want = source_trace(bm_doc, Flavor::Gfm, bm_bytes.len() as u64);
for cut in 0..=bm_bytes.len() as u64 {
let mut stream = EventStream::new(Flavor::Gfm);
let mut out = Bytes::new();
let mut leaked: u64 = 0;
stream.feed(&bm_bytes[..cut as usize], |batch, _inlines| push_source_batch_trace(&mut out, batch, bm_bytes));
let point = stream.begin_index();
stream.feed(&bm_bytes[cut as usize..bm_bytes.len()], |_, _inlines| {
leaked += 1;
});
assert_eq!(leaked, 0);
stream.rewind(point);
stream.feed(&bm_bytes[cut as usize..bm_bytes.len()], |batch, _inlines| push_source_batch_trace(&mut out, batch, bm_bytes));
stream.finish(|batch, _inlines| push_source_batch_trace(&mut out, batch, bm_bytes));
rt::assert_text(&rt::text(&[&"src-bm-", &cut]), &rt::bytes::bytes_::into_str_lossy(out), &bm_want);
}
assert_eq!(&*source_trace("", Flavor::Gfm, 1), "");
assert_eq!(&*source_trace("   \r\n\r\n", Flavor::Gfm, 1), "");
// Type 2 HTML comment closes on the same line, flushing once CR vs CRLF resolves.
let mut split_stream = EventStream::new(Flavor::Gfm);
let mut seen_raw: u64 = 0;
split_stream.feed(b"<!--x-->\r", |_, _inlines| {
seen_raw += 1;
});
assert_eq!(seen_raw, 0);
split_stream.feed(b"", |_, _inlines| {
seen_raw += 1;
});
assert_eq!(seen_raw, 0);
split_stream.feed(b"\n", |batch, _inlines| if let Block::Raw(text) = batch.events[0] {
assert!(batch.source_span(text) == (Span { start: 0, end: 10 }));
assert!(batch.sources[0] == (Span { start: 0, end: 8 }));
seen_raw += 1;
});
assert_eq!(seen_raw, 1);
split_stream.finish(|_, _inlines| {
seen_raw += 1;
});
assert_eq!(seen_raw, 1);
let mut bare_stream = EventStream::new(Flavor::Gfm);
let mut seen_bare: u64 = 0;
bare_stream.feed(b"<!--x-->\r", |_, _inlines| {
seen_bare += 1;
});
assert_eq!(seen_bare, 0);
bare_stream.finish(|batch, _inlines| if let Block::Raw(text) = batch.events[0] {
assert!(batch.source_span(text) == (Span { start: 0, end: 9 }));
assert!(batch.sources[0] == (Span { start: 0, end: 8 }));
seen_bare += 1;
});
assert_eq!(seen_bare, 1);
parse_events("ab\r\ncd", Flavor::Gfm, |batch, _inlines| {
let len = batch.text.len() as u64;
assert!(batch.source_span(Span { start: 0, end: 999 }) == (Span { start: 0, end: 6 }));
assert!(batch.source_span(Span { start: 999, end: 1200 }) == (Span { start: 6, end: 6 }));
assert!(batch.source_span(Span { start: 4, end: 1 }) == (Span { start: 5, end: 5 }));
assert!(batch.source_span(Span { start: 99, end: 2 }) == (Span { start: 6, end: 6 }));
let mut prev: u64 = 0;
for k in 0..=len {
let empty = batch.source_span(Span { start: k, end: k });
assert_eq!(empty.start, empty.end);
assert!(empty.start >= prev);
assert!(empty.end <= 6);
prev = empty.start;
}
});
Ok(())
});
}

#[test]
fn eventstream_reset_and_renderer_reset_isolate_state_restore_flavor_and_reuse_capacity() {
rt::testing::check(|| {
let mut reused = EventStream::new(Flavor::Gfm);
reused.reset();
reused.reset();
for &chunk in [1u64, 3, 4096].iter() {
for src in RESET_DOCS.iter().copied() {
let got = trace_reused_stream(&mut reused, src, chunk);
let want = stream_events_trace(src, Flavor::Gfm, chunk);
assert_clean_trace(&rt::text(&[&"reset-", &chunk]), &got);
assert_eq!(&*got, &*want);
reused.reset();
assert_eq!(reused.deferred_bytes(), 0);
}
}
reused.feed(b"```rust\nlet unfinished = 1\r", |_, _inlines| {});
reused.reset();
assert_eq!(&*trace_reused_stream(&mut reused, "\n# AfterCR\n", 1), &*stream_events_trace("\n# AfterCR\n", Flavor::Gfm, 1));
reused.reset();
reused.feed(b"[pending][later]\n\nparagraph", |_, _inlines| {});
assert!(reused.deferred_bytes() > 0);
reused.reset();
assert_eq!(reused.deferred_bytes(), 0);
let mut immediate: u64 = 0;
reused.feed(b"Hello\n\n", |_, _inlines| {
immediate += 1;
});
assert_eq!(immediate, 1);
reused.reset();
let _abandoned = reused.begin_index();
reused.feed(b"[secret]: https://leak.test\n", |_, _inlines| {});
reused.reset();
assert_eq!(&*trace_reused_stream(&mut reused, "[secret]\n", 64), &*stream_events_trace("[secret]\n", Flavor::Gfm, 64));
// Warmed EventStream parses a second identical document without touching the heap.
let sample = "# Heading\n\n- one *a* **b**\n- two `code`\n\n```rust\nlet x = 1\n```\n";
reused.reset();
reused.feed(sample.as_bytes(), |batch, inlines| {
for &event in batch.events.iter() {
match event {
Block::Para { text, .. } | Block::Heading { text, .. } => inlines.parse(text.slice(batch.text), |_| {}),
_ => {},
}
}
});
reused.finish(|_, _inlines| {});
reused.reset();
let allocs_before = heap_allocs();
let mut seen: u64 = 0;
reused.feed(sample.as_bytes(), |batch, inlines| {
for &event in batch.events.iter() {
seen += 1;
match event {
Block::Para { text, .. } | Block::Heading { text, .. } => inlines.parse(text.slice(batch.text), |_| {
seen += 1;
}),
_ => {},
}
}
});
reused.finish(|batch, _inlines| {
seen += batch.events.len() as u64;
});
let allocs_after = heap_allocs();
assert!(seen > 0);
assert_eq!(allocs_after, allocs_before);
let mut html_renderer = Renderer::html(Options::plain());
let mut first_out = Out::new(64);
html_renderer.feed(b"# Same\n\n# Same\n", &mut first_out);
html_renderer.finish_into(&mut first_out);
let first_html = first_out.finish();
html_renderer.reset();
let mut second_out = Out::new(64);
html_renderer.feed(b"# Same\n\n# Same\n", &mut second_out);
html_renderer.finish_into(&mut second_out);
rt::assert_text(&"reset-slugs", &second_out.finish(), &first_html);
let mut ansi_renderer = Renderer::ansi(40, Flavor::Gfm);
let mut ansi_first = Out::new(64);
ansi_renderer.feed(b"\x1b[31", &mut ansi_first);
ansi_renderer.reset();
let mut ansi_second = Out::new(64);
ansi_renderer.feed(b"clean **text**\n", &mut ansi_second);
ansi_renderer.finish_into(&mut ansi_second);
rt::assert_text(&"reset-ansi", &ansi_second.finish(), &to_ansi("clean **text**\n", 40));
let mut cm_renderer = Renderer::html(Options { flavor: Flavor::CommonMark, unsafe_html: false, heading_ids: true });
let cm_bookmark = begin_index(&mut cm_renderer);
let mut gfm_renderer = Renderer::html(Options { flavor: Flavor::Gfm, unsafe_html: false, heading_ids: true });
rewind(&mut gfm_renderer, cm_bookmark);
gfm_renderer.reset();
let mut table_out = Out::new(64);
gfm_renderer.feed(b"| A | B |\n| - | - |\n| 1 | 2 |\n", &mut table_out);
gfm_renderer.finish_into(&mut table_out);
assert!(table_out.finish().contains("<table>"));
let mut big = Bytes::with_capacity(8192);
for i in 0u64..400 {
rt::push_bytes(&mut big, rt::text(&[&"# Heading ", &i, &"\n[r", &i, &"]: https://e.test/", &i, &"\n"]).as_bytes());
}
rt::push_bytes(&mut big, "\n[r0] [r399]\n".as_bytes());
let mut big_out = Out::new(256);
gfm_renderer.reset();
gfm_renderer.feed(&big, &mut big_out);
gfm_renderer.finish_into(&mut big_out);
assert!(gfm_renderer.doc.scratch.blk.inl.refs.map.capacity() > 256);
assert!(gfm_renderer.doc.scratch.slugs.capacity() > 256);
gfm_renderer.reset();
assert_eq!(gfm_renderer.doc.scratch.blk.inl.refs.map.capacity(), 0);
assert_eq!(gfm_renderer.doc.scratch.slugs.capacity(), 0);
let mut after_out = Out::new(64);
gfm_renderer.feed(b"[r0] [r399]\n", &mut after_out);
gfm_renderer.finish_into(&mut after_out);
let after_html = after_out.finish();
assert!(!after_html.contains("https://e.test/"));
assert!(after_html.contains("[r0]"));
Ok(())
});
}

#[test]
fn empty_list_item_followed_by_multiple_blank_lines_keeps_one_list_and_controls() {
rt::testing::check(|| {
let cm = Options::commonmark();
let ul_loose = "<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n";
for i in 0..EMPTY_LIST_LOOSE_INPUTS.len() as u64 {
rt::assert_text(&rt::text(&[&"empty-loose[", &i, &"]"]), &to_html_with(EMPTY_LIST_LOOSE_INPUTS[i as usize], cm), &ul_loose);
}
let nested_inner_loose = "<ul>\n<li>a\n<ul>\n<li>\n<p>b</p>\n</li>\n<li></li>\n<li>\n<p>c</p>\n</li>\n</ul>\n</li>\n</ul>\n";
for i in 0..EMPTY_LIST_NESTED_INNER_INPUTS.len() as u64 {
rt::assert_text(&rt::text(&[&"empty-nested[", &i, &"]"]), &to_html_with(EMPTY_LIST_NESTED_INNER_INPUTS[i as usize], cm), &nested_inner_loose);
}
let close_foo = "<ul>\n<li></li>\n</ul>\n<p>foo</p>\n";
for i in 0..EMPTY_LIST_CLOSE_FOO_INPUTS.len() as u64 {
rt::assert_text(&rt::text(&[&"empty-close[", &i, &"]"]), &to_html_with(EMPTY_LIST_CLOSE_FOO_INPUTS[i as usize], cm), &close_foo);
}
for i in 0..EMPTY_LIST_CM_CASES.len() as u64 {
let (input, want) = &EMPTY_LIST_CM_CASES[i as usize];
rt::assert_text(&rt::text(&[&"empty-cm[", &i, &"]"]), &to_html_with(input, cm), &want);
}
rt::assert_text(&"empty-doc-flavor", &to_html("-\n\n\n- a\n"), &"<ul>\n<li></li>\n<li><p>a</p>\n</li>\n</ul>\n");
rt::assert_text(&"empty-gfm-flavor", &to_html_with("-\n\n\n- a\n", Options::gfm()), &ul_loose);
// Streaming split across the blank lines keeps the empty item's single-byte span.
let mut stream = HtmlStream::new(cm);
let mut streamed = Bytes::new();
rt::push_bytes(&mut streamed, stream.render("-\n\n").as_bytes());
rt::push_bytes(&mut streamed, stream.render("\n").as_bytes());
rt::push_bytes(&mut streamed, stream.render("- a\n").as_bytes());
rt::push_bytes(&mut streamed, stream.finish().as_bytes());
rt::assert_text(&"empty-streamed", &bytes_to_str(&streamed)?, &ul_loose);
rt::assert_text(&"empty-source", &source_trace("-\n\n\n- a\n", Flavor::CommonMark, 1), &"B{0@0..1:LI;1@1..1:/LI;2@4..7:LI;3@6..7:P[6..7];4@7..7:/L(1);}");
Ok(())
});
}

#[test]
fn hot_path_scanners_and_predicates_stay_within_zero_allocation_budget() {
rt::testing::check(|| {
assert!(budget_safe_url_bytes(b"https://example.test/a?b=1"));
assert!(budget_safe_url_bytes(b"../relative/path"));
assert!(!budget_safe_url_bytes(b" \tjava\x7fscript:alert(1)"));
let long_plain = rt::text::repeat("a", 80);
let long_escaped = rt::text(&[&long_plain, &"'tail"]);
assert_eq!(budget_html_special_at(long_plain.as_bytes(), 0, long_plain.len() as u64), 80);
assert_eq!(budget_html_special_at(long_escaped.as_bytes(), 0, long_escaped.len() as u64), 80);
assert_eq!(budget_html_special_at(b"ab&cd", 0, 5), 2);
assert!(budget_is_plain_para_gfm(long_plain.as_bytes()));
assert!(!budget_is_plain_para_gfm(b"see www.example.test"));
assert!(!budget_is_plain_para_gfm(b"a:b"));
let (amp_next, amp_packed) = budget_entity_lookup(b"x&amp;y", 1);
assert_eq!(amp_next, 6);
assert_eq!(amp_packed, (1u64 << 56) | 0x26);
let (copy_next, copy_packed) = budget_entity_lookup(b"&copy;", 0);
assert_eq!(copy_next, 6);
assert_eq!(copy_packed, (2u64 << 56) | 0xa9c2);
let (num_next, num_packed) = budget_entity_lookup(b"&#x1F33F;", 0);
assert_eq!(num_next, 9);
assert_eq!(num_packed, (4u64 << 56) | 0xbf8c_9ff0);
let (miss_next, miss_packed) = budget_entity_lookup(b"&nope;", 0);
assert_eq!(miss_next, 0);
assert_eq!(miss_packed, 0);
assert_eq!(budget_flank_byte(b"a* ", 0), b'a');
assert_eq!(budget_flank_byte(b"a* ", 1), b'*');
assert_eq!(budget_flank_byte("é".as_bytes(), 1), b'a');
assert_eq!(budget_flank_byte("\u{00a0}".as_bytes(), 0), b' ');
assert_eq!(budget_flank_byte("«".as_bytes(), 1), b'!');
assert_eq!(budget_flank_byte("日".as_bytes(), 2), b'a');
assert_eq!(budget_flank_byte("。".as_bytes(), 0), b'!');
assert_eq!(budget_flank_byte("×".as_bytes(), 0), b'!');
assert!(budget_is_angle_autolink(b"https://example.test/x"));
assert!(budget_is_angle_autolink(b"user@example.test"));
assert!(!budget_is_angle_autolink(b"a@-b.test"));
assert!(budget_gfm_disallowed_tag(b"<SCRIPT src=x>"));
assert!(budget_gfm_disallowed_tag(b"</textarea>"));
assert!(!budget_gfm_disallowed_tag(b"<scriptx>"));
assert!(!budget_gfm_disallowed_tag(b"<div>"));
let first_tab = budget_indent(b"\tx", Column { at: 0, col: 0, spare: 0 }, 2);
assert_eq!(first_tab.at, 1);
assert_eq!(first_tab.col, 2);
assert_eq!(first_tab.spare, 2);
let rest_tab = budget_indent(b"\tx", first_tab, 4);
assert_eq!(rest_tab.at, 1);
assert_eq!(rest_tab.col, 4);
assert_eq!(rest_tab.spare, 0);
let mut ruled_out: u64 = 0;
assert!(budget_thematic(b"- - -  ", 0, &mut ruled_out));
assert_eq!(ruled_out, 0);
assert!(!budget_thematic(b"- - x", 0, &mut ruled_out));
assert_eq!(ruled_out, 4);
assert!(!budget_thematic(b"- - x", 2, &mut ruled_out));
assert_eq!(ruled_out, 4);
assert_eq!(budget_ans_width("\x1b[38;5;196m日本\x1b[0m!"), 5);
assert_eq!(budget_ans_width("\x1b]8;;https://example.test\x07ok\x1b]8;;\x07"), 2);
Ok(())
});
}

// Seeded property tests
#[test]
fn seeded_html_and_xhtml_escaping_and_simd_scanners_match_scalar_oracle() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
for trial in 0u64..8 {
let len = draw_length(&mut t);
let data = draw_escape_input(&mut t, len);
let bytes = &data[..];
let from: u64 = if bytes.is_empty() {
0
} else {
t.uint_span(0, bytes.len() as u64)
};
let to = t.uint_span(from, bytes.len() as u64 + 4);
assert_eq!(html_special_at(bytes, from, to), ref_escape_pos(bytes, from, to, EscapeKind::Html));
assert_eq!(xhtml_special_at(bytes, from, to), ref_escape_pos(bytes, from, to, EscapeKind::Xhtml));
assert!(is_plain_para_gfm(bytes) == ref_is_plain_para_gfm(bytes));
let mut html_out = Out::new(bytes.len() as u64);
rh_escape_html(&mut html_out, bytes);
rt::assert_text(&rt::text(&[&"esc-html-", &trial]), &html_out.finish(), &ref_escape_html(bytes, EscapeKind::Html));
let mut xhtml_out = Out::new(bytes.len() as u64);
rh_escape_xhtml(&mut xhtml_out, bytes);
rt::assert_text(&rt::text(&[&"esc-xhtml-", &trial]), &xhtml_out.finish(), &ref_escape_html(bytes, EscapeKind::Xhtml));
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_numeric_and_named_character_references_match_commonmark_2_5_oracle() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut dst: [u8; 6] = [0u8; 6];
for trial in 0u64..8 {
for step in 0u64..6 {
let shape = ENTITY_SHAPES[t.pick(ENTITY_SHAPES.len() as u64) as usize];
let prefix_len = t.uint_span(0, 5);
let mut buf = Bytes::with_capacity(32);
rt::push_bytes(&mut buf, rt::text::repeat("p", prefix_len).as_bytes());
let want_decoded: Option<Str> = match shape {
EntityShape::Decimal => {
let digits = t.uint_span(1, 7);
let mut value: u64 = 0;
rt::push_bytes(&mut buf, "&#".as_bytes());
for _ in 0..digits {
let digit = t.pick(10);
rt::push_byte(&mut buf, b'0' + digit as u8);
value = value * 10 + digit;
}
rt::push_byte(&mut buf, b';');
Some(ref_scalar_utf8(value))
},
EntityShape::HexLower | EntityShape::HexUpper => {
let digits = t.uint_span(1, 6);
let (hex_text, value) = draw_hex_digits(&mut t, digits, shape);
rt::push_bytes(&mut buf, (if matches!(shape, EntityShape::HexUpper) {
"&#X"
} else {
"&#x"
}).as_bytes());
rt::push_bytes(&mut buf, hex_text.as_bytes());
rt::push_byte(&mut buf, b';');
Some(ref_scalar_utf8(value))
},
EntityShape::Named => {
let (entity, decoded) = &NAMED_ENTITY_ORACLE[t.pick(NAMED_ENTITY_ORACLE.len() as u64) as usize];
rt::push_bytes(&mut buf, entity.as_bytes());
Some(rt::owned(&decoded))
},
EntityShape::Invalid => {
rt::push_bytes(&mut buf, INVALID_ENTITIES[t.pick(INVALID_ENTITIES.len() as u64) as usize].as_bytes());
None
},
};
let expected_end = buf.len() as u64;
rt::push_bytes(&mut buf, "tail".as_bytes());
let (next, packed) = entity_lookup(&buf, prefix_len);
match &want_decoded {
Some(want) => {
assert!(next == expected_end, "{}", rt::text(&[&"entity ", &trial, &".", &step, &": next=", &next, &", want ", &expected_end]));
let written = entity_put(&mut dst, packed);
let got = bytes_to_str(&dst[..written as usize])?;
rt::assert_text(&rt::text(&[&"entity-", &trial, &".", &step]), &got, &want);
},
None => {
assert_eq!(next, 0);
assert_eq!(packed, 0);
},
}
}
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_url_allowlist_and_angle_autolinks_match_scheme_allowlist_and_commonmark_6_5_oracles() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
for trial in 0u64..8 {
for step in 0u64..6 {
let url = draw_url_candidate(&mut t);
let url_bytes = &url[..];
let got_safe = safe_url_bytes(url_bytes);
let want_safe = ref_safe_url(url_bytes);
assert!(got_safe == want_safe, "{}", rt::text(&[&"url ", &trial, &".", &step, &": got ", &got_safe, &", want ", &want_safe]));
let auto = draw_autolink_candidate(&mut t);
let auto_bytes = &auto[..];
let got_auto = is_angle_autolink(auto_bytes);
let want_auto = ref_is_angle_autolink(auto_bytes);
assert!(got_auto == want_auto, "{}", rt::text(&[&"autolink ", &trial, &".", &step, &": got ", &got_auto, &", want ", &want_auto]));
}
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_streaming_htmlstream_and_eventstream_match_whole_input_across_random_chunk_splits() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut reused = EventStream::new(Flavor::Gfm);
for trial in 0u64..8 {
let block_count = t.uint_span(1, 7);
let lf_doc = draw_markdown_doc(&mut t, block_count);
let doc = draw_mixed_endings(&mut t, &lf_doc);
let bytes = doc.as_bytes();
let flavor = FLAVORS[t.pick(FLAVORS.len() as u64) as usize];
let options = options_for_flavor(flavor);
let want_html = to_html_with(&doc, options);
let mut renderer = Renderer::html(options);
let mut html_out = Out::new(doc.len() as u64 * 2 + 64);
let mut at: u64 = 0;
while at < bytes.len() as u64 {
if t.pick(8) == 0 {
renderer.feed(&bytes[at as usize..at as usize], &mut html_out);
}
let end = at + draw_chunk_take(&mut t, bytes.len() as u64 - at, 19);
renderer.feed(&bytes[at as usize..end as usize], &mut html_out);
at = end;
}
renderer.finish_into(&mut html_out);
rt::assert_text(&rt::text(&[&"stream-html-", &trial]), &html_out.finish(), &want_html);
let mut hs = HtmlStream::new(options);
let mut hs_out = Bytes::with_capacity((doc.len() as u64 * 2 + 64) as usize);
let mut pos: u64 = 0;
while pos < doc.len() as u64 {
let first_end = next_utf8_boundary(&doc, pos + 1);
let end = if first_end >= doc.len() as u64 {
doc.len() as u64
} else {
next_utf8_boundary(&doc, pos + draw_chunk_take(&mut t, doc.len() as u64 - pos, 13))
};
rt::push_bytes(&mut hs_out, hs.render(&doc[pos as usize..end as usize]).as_bytes());
pos = end;
}
rt::push_bytes(&mut hs_out, hs.finish().as_bytes());
rt::assert_text(&rt::text(&[&"htmlstream-", &trial]), &rt::bytes::bytes_::into_str_lossy(hs_out), &want_html);
let mut one_shot = Bytes::with_capacity((doc.len() as u64 * 4 + 128) as usize);
parse_events(&doc, flavor, |batch, inlines| push_batch_trace(&mut one_shot, inlines, batch));
let want_events = rt::bytes::bytes_::into_str_lossy(one_shot);
assert_clean_trace(&rt::text(&[&"ev-want-", &trial]), &want_events);
let mut ev_stream = EventStream::new(flavor);
let mut ev_out = Bytes::with_capacity((doc.len() as u64 * 4 + 128) as usize);
let mut src_stream = EventStream::new(flavor);
let mut src_out = Bytes::with_capacity((doc.len() as u64 * 4 + 128) as usize);
let mut cursor: u64 = 0;
while cursor < bytes.len() as u64 {
if t.pick(8) == 0 {
ev_stream.feed(&bytes[cursor as usize..cursor as usize], |batch, inlines| push_batch_trace(&mut ev_out, inlines, batch));
src_stream.feed(&bytes[cursor as usize..cursor as usize], |batch, _inlines| push_source_batch_trace(&mut src_out, batch, bytes));
}
let end = cursor + draw_chunk_take(&mut t, bytes.len() as u64 - cursor, 17);
ev_stream.feed(&bytes[cursor as usize..end as usize], |batch, inlines| push_batch_trace(&mut ev_out, inlines, batch));
src_stream.feed(&bytes[cursor as usize..end as usize], |batch, _inlines| push_source_batch_trace(&mut src_out, batch, bytes));
cursor = end;
}
ev_stream.finish(|batch, inlines| push_batch_trace(&mut ev_out, inlines, batch));
src_stream.finish(|batch, _inlines| push_source_batch_trace(&mut src_out, batch, bytes));
let got_events = rt::bytes::bytes_::into_str_lossy(ev_out);
let got_src = rt::bytes::bytes_::into_str_lossy(src_out);
assert_clean_trace(&rt::text(&[&"ev-got-", &trial]), &got_events);
assert_clean_trace(&rt::text(&[&"src-got-", &trial]), &got_src);
assert_eq!(&*got_events, &*want_events);
assert_eq!(&*got_src, &*source_trace(&doc, flavor, bytes.len() as u64 + 1));
reused.reset();
let reuse_chunk = t.uint_span(1, 15);
assert_eq!(&*trace_reused_stream(&mut reused, &doc, reuse_chunk), &*stream_events_trace(&doc, Flavor::Gfm, reuse_chunk));
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_line_ending_normalization_and_fenced_code_blocks_preserve_verbatim_bodies() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
for trial in 0u64..8 {
let block_count = t.uint_span(1, 6);
let lf_doc = draw_markdown_doc(&mut t, block_count);
let mixed_doc = draw_mixed_endings(&mut t, &lf_doc);
let flavor = FLAVORS[t.pick(FLAVORS.len() as u64) as usize];
let options = options_for_flavor(flavor);
rt::assert_text(&rt::text(&[&"eol-html-", &trial]), &to_html_with(&mixed_doc, options), &to_html_with(&lf_doc, options));
rt::assert_text(&rt::text(&[&"eol-ansi-", &trial]), &to_ansi(&mixed_doc, 60), &to_ansi(&lf_doc, 60));
let marker = FENCE_MARKERS[t.pick(FENCE_MARKERS.len() as u64) as usize];
let ch = if matches!(marker, FenceMarker::Backtick) {
"`"
} else {
"~"
};
let other = if matches!(marker, FenceMarker::Backtick) {
"~"
} else {
"`"
};
let fence_len = t.uint_span(3, 7);
let open_indent = t.uint_span(0, 3);
let lang = FENCE_LANGS[t.pick(FENCE_LANGS.len() as u64) as usize];
let fence = rt::text::repeat(ch, fence_len);
let open_pad = rt::text::repeat(" ", open_indent);
let mut src = Bytes::with_capacity(256);
let mut want_body = Bytes::with_capacity(256);
rt::push_bytes(&mut src, rt::text(&[&open_pad, &fence, &lang, &"\n"]).as_bytes());
let line_count = t.uint_span(1, 6);
for _ in 0..line_count {
let lead = t.uint_span(0, 5);
let atom = if t.pick(4) == 0 {
rt::text::repeat(ch, fence_len - 1)
} else if t.pick(4) == 0 {
rt::text::repeat(other, fence_len + 1)
} else {
Str::from(FENCE_BODY_ATOMS[t.pick(FENCE_BODY_ATOMS.len() as u64) as usize])
};
let raw_line = rt::text(&[&rt::text::repeat(" ", lead), &atom]);
rt::push_bytes(&mut src, raw_line.as_bytes());
rt::push_byte(&mut src, b'\n');
let mut stripped: u64 = 0;
while stripped < open_indent && stripped < raw_line.len() as u64 && raw_line.as_bytes()[stripped as usize] == b' ' {
stripped += 1;
}
rt::push_bytes(&mut want_body, (&raw_line[stripped as usize..raw_line.len()]).as_bytes());
rt::push_byte(&mut want_body, b'\n');
}
let close_len = t.uint_span(fence_len, fence_len + 2);
rt::push_bytes(&mut src, rt::text::repeat(ch, close_len).as_bytes());
rt::push_byte(&mut src, b'\n');
let escaped = ref_escape_html(&want_body, EscapeKind::Xhtml);
let open_tag = if lang.is_empty() {
Str::lit("<pre><code>")
} else {
rt::text(&[&"<pre><code class=\"language-", &lang, &"\">"])
};
let want_html = rt::text(&[&open_tag, &escaped, &"</code></pre>\n"]);
rt::assert_text(&rt::text(&[&"fence-", &trial]), &to_html_with(&rt::bytes::bytes_::into_str_lossy(src), Options::commonmark()), &want_html);
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_inline_punctuation_and_utf_8_stay_balanced_without_raw_html_and_code_spans_match_commonmark_6_1() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
for trial in 0u64..8 {
let token_count = t.uint_span(4, 36);
let mut buf = Bytes::with_capacity((token_count * 4) as usize);
for _ in 0..token_count {
rt::push_bytes(&mut buf, INLINE_SOUP_TOKENS[t.pick(INLINE_SOUP_TOKENS.len() as u64) as usize].as_bytes());
}
let doc = rt::bytes::bytes_::into_str_lossy(buf);
for &flavor in FLAVORS.iter() {
let options = options_for_flavor(flavor);
let first = to_html_with(&doc, options);
let second = to_html_with(&doc, options);
assert_eq!(&*first, &*second);
assert!(!has(&first, "<script"));
assert!(!has(&first, "<b>"));
assert!(!has(&first, "<!--"));
assert!(!has(&first, "href=\"javascript:"));
assert_balanced_inlines(&rt::text(&[&"soup-", &trial]), &doc, flavor);
}
// Code-span single-space stripping and newline folding against CommonMark 6.1 oracle.
let ticks = rt::text::repeat("`", t.uint_span(1, 4));
let lead_spaces = rt::text::repeat(" ", t.uint_span(0, 2));
let trail_spaces = rt::text::repeat(" ", t.uint_span(0, 2));
let core = if t.pick(4) == 0 {
" "
} else {
"a<b\nc&d"
};
let inner = rt::text(&[&lead_spaces, &core, &trail_spaces]);
let span_doc = rt::text(&[&"x ", &ticks, &inner, &ticks, &" y"]);
let expected_code = ref_code_span(&inner);
let want_span = rt::text(&[&"<p>x <code>", &expected_code, &"</code> y</p>\n"]);
rt::assert_text(&rt::text(&[&"code-span-", &trial]), &to_html_with(&span_doc, Options::commonmark()), &want_span);
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_ansi_rendering_is_deterministic_strips_controls_and_respects_wrapping_width() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
for trial in 0u64..8 {
let word_count = t.uint_span(1, 18);
let width = t.uint_span(12, 60);
let mut plain = Bytes::with_capacity((word_count * 8) as usize);
let mut noisy = Bytes::with_capacity((word_count * 16) as usize);
for i in 0..word_count {
if i > 0 {
rt::push_byte(&mut plain, b' ');
rt::push_byte(&mut noisy, b' ');
}
let word = SHORT_WORDS[t.pick(SHORT_WORDS.len() as u64) as usize];
rt::push_bytes(&mut plain, word.as_bytes());
if t.pick(3) == 0 {
rt::push_bytes(&mut noisy, ANSI_NOISE[t.pick(ANSI_NOISE.len() as u64) as usize].as_bytes());
}
rt::push_bytes(&mut noisy, word.as_bytes());
}
let plain_text = rt::bytes::bytes_::into_str_lossy(plain);
let rendered = to_ansi(&plain_text, width);
assert_eq!(&*rendered, &*to_ansi(&plain_text, width));
assert!(!has_any_c0_or_c1_escape(&rendered));
for &line in rt::text::lines_views(&rendered).iter() {
assert!(ans_width(line) <= width, "{}", rt::text(&[&"ansi ", &trial, &": line width ", &ans_width(line), &" > ", &width]));
}
rt::assert_text(&rt::text(&[&"ansi-words-", &trial]), &strip_ansi_words(&rendered), &plain_text);
let noisy_rendered = to_ansi(&rt::bytes::bytes_::into_str_lossy(noisy), width);
rt::assert_text(&rt::text(&[&"ansi-noisy-", &trial]), &noisy_rendered, &rendered);
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_indent_and_skip_indent_match_single_column_tab_stop_oracle() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
for _ in 0u64..16 {
let ws_len = t.uint_span(0, 10);
let mut ws = Bytes::with_capacity((ws_len + 1) as usize);
for _ in 0..ws_len {
rt::push_byte(&mut ws, if t.bool() {
b' '
} else {
b'\t'
});
}
rt::push_byte(&mut ws, b'x');
let start = Column { at: 0, col: t.uint_span(0, 3), spare: t.uint_span(0, 3) };
let limit = t.uint_span(0, 12);
let got_col = indent(&ws, start, limit);
let want_col = ref_indent(&ws, start, limit);
assert_eq!(got_col.at, want_col.at);
assert_eq!(got_col.col, want_col.col);
assert_eq!(got_col.spare, want_col.spare);
let got_skip = skip_indent(&ws, start);
let want_skip = ref_indent(&ws, start, 100);
assert_eq!(got_skip.at, want_skip.at);
assert_eq!(got_skip.col, want_skip.col);
assert_eq!(got_skip.spare, want_skip.spare);
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}
