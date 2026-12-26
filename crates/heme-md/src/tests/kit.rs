//! Blood's names for what the translated tests call, on top of this crate. Arguments keep
//! Blood's order.
pub use crate::Flavor;
pub use crate::autolink::{AutoKind, is_angle_autolink as is_angle_autolink_raw};
pub use crate::blocks::{Align, Block, Column as TableColumn, List, Position, Span, Task};
pub use crate::ctl::{Pending, Strip};
pub use crate::events::{Batch, Inline, Inlines};
pub use crate::html::Options;
pub use crate::inline::Tag;
pub use crate::raw::{RawBlock, RawScan};
pub use crate::reference::RefBook;
use crate::{ansi, bytes, stage};
use std::cell::Cell;

pub fn is_angle_autolink(s: impl AsRef<[u8]>) -> bool {
    is_angle_autolink_raw(s.as_ref())
}

/// Output buffer with Blood's method names.
#[derive(Default, Clone)]
pub struct Out(pub Vec<u8>);

impl Out {
    pub fn new(cap: usize) -> Out {
        Out(Vec::with_capacity(cap))
    }
    pub fn raw(&mut self, s: impl AsRef<[u8]>) {
        self.0.extend_from_slice(s.as_ref());
    }
    pub fn num(&mut self, n: usize) {
        crate::html::push_number(&mut self.0, n as u64);
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn view_of(&self) -> &[u8] {
        &self.0
    }
    pub fn finish(&self) -> String {
        String::from_utf8_lossy(&self.0).into_owned()
    }
}

pub trait View {
    fn view_of(&self) -> &[u8];
}
impl View for Vec<u8> {
    fn view_of(&self) -> &[u8] {
        self
    }
}

/// Blood's `Bytes` methods on `Vec<u8>`.
pub trait Bytes {
    fn push_str(&mut self, s: impl AsRef<[u8]>);
    fn push_bytes(&mut self, s: impl AsRef<[u8]>);
    fn push_byte(&mut self, b: u8);
    fn set(&mut self, i: usize, b: u8);
    fn to_str_lossy(&self) -> String;
}
impl Bytes for Vec<u8> {
    fn push_str(&mut self, s: impl AsRef<[u8]>) {
        self.extend_from_slice(s.as_ref());
    }
    fn push_bytes(&mut self, s: impl AsRef<[u8]>) {
        self.extend_from_slice(s.as_ref());
    }
    fn push_byte(&mut self, b: u8) {
        self.push(b);
    }
    fn set(&mut self, i: usize, b: u8) {
        self[i] = b;
    }
    fn to_str_lossy(&self) -> String {
        String::from_utf8_lossy(self).into_owned()
    }
}

/// `s.byte(i)`.
pub trait ByteAt {
    fn byte(&self, i: usize) -> u8;
}
impl<T: AsRef<[u8]> + ?Sized> ByteAt for T {
    fn byte(&self, i: usize) -> u8 {
        self.as_ref()[i]
    }
}

pub fn bytes_of(s: &(impl AsRef<[u8]> + ?Sized)) -> &[u8] {
    s.as_ref()
}

/// `a.concat(b)` on strings.
pub trait Concat {
    fn concat(&self, tail: impl AsRef<str>) -> String;
}
impl Concat for str {
    fn concat(&self, tail: impl AsRef<str>) -> String {
        self.to_owned() + tail.as_ref()
    }
}

pub trait Num {
    fn to_u8(self) -> u8;
}
impl Num for usize {
    fn to_u8(self) -> u8 {
        self as u8
    }
}

pub fn repeat(s: impl AsRef<str>, n: usize) -> String {
    s.as_ref().repeat(n)
}
pub fn concat(a: impl AsRef<str>, b: impl AsRef<str>) -> String {
    a.as_ref().to_owned() + b.as_ref()
}
pub fn min(a: usize, b: usize) -> usize {
    a.min(b)
}
pub fn max(a: usize, b: usize) -> usize {
    a.max(b)
}
pub fn eq(a: impl AsRef<[u8]>, b: impl AsRef<[u8]>) -> bool {
    a.as_ref() == b.as_ref()
}
pub fn has(s: impl AsRef<str>, needle: impl AsRef<str>) -> bool {
    s.as_ref().contains(needle.as_ref())
}
pub fn count(s: impl AsRef<str>, needle: impl AsRef<str>) -> usize {
    s.as_ref().matches(needle.as_ref()).count()
}
/// Lines without their line feeds; a final line feed does not start another line.
pub fn lines_views(s: &str) -> Vec<&str> {
    s.strip_suffix('\n').unwrap_or(s).split('\n').collect()
}
pub fn from_utf8_lossy(s: impl AsRef<[u8]>) -> String {
    String::from_utf8_lossy(s.as_ref()).into_owned()
}
pub fn is_ascii_alnum(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}
pub fn is_ascii_lower(b: u8) -> bool {
    b.is_ascii_lowercase()
}
pub fn ascii_lower(b: u8) -> u8 {
    b.to_ascii_lowercase()
}
pub fn ascii_upper(b: u8) -> u8 {
    b.to_ascii_uppercase()
}
pub fn find_byte(s: impl AsRef<[u8]>, from: usize, to: usize, b: u8) -> usize {
    bytes::find(s.as_ref(), from, to, b)
}
pub fn is_ascii_alpha(b: u8) -> bool {
    b.is_ascii_alphabetic()
}
#[track_caller]
pub fn assert_eq_str(label: impl AsRef<str>, got: impl AsRef<[u8]>, want: impl AsRef<[u8]>) {
    let show = |s: &[u8]| String::from_utf8_lossy(s).into_owned();
    let (got, want) = (got.as_ref(), want.as_ref());
    assert!(
        got == want,
        "{}:\n got {:?}\nwant {:?}",
        label.as_ref(),
        show(got),
        show(want)
    );
}
#[track_caller]
pub fn fail_msg(message: impl AsRef<str>) {
    panic!("{}", message.as_ref());
}
#[track_caller]
pub fn assert_msg(ok: bool, message: impl AsRef<str>) {
    assert!(ok, "{}", message.as_ref());
}

#[track_caller]
pub fn assert_eq_v<T: PartialEq + std::fmt::Debug>(label: impl AsRef<str>, got: T, want: T) {
    assert!(got == want, "{}: {got:?} != {want:?}", label.as_ref());
}
pub fn is_valid_utf8(s: impl AsRef<[u8]>) -> bool {
    std::str::from_utf8(s.as_ref()).is_ok()
}

/// Random draws for the seeded tests. Blood runs them with fresh seeds; here the seeds are fixed.
pub struct Tape(u64);

pub fn seeds() -> std::ops::Range<usize> {
    1..65
}

impl Tape {
    pub fn fresh(seed: usize) -> Tape {
        Tape((seed as u64 ^ 0x5851_f42d_4c95_7f2d).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    fn next(&mut self) -> u64 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ self.0 >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ z >> 31
    }
    /// Below `n`.
    pub fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    /// Both ends are included.
    pub fn uint_span(&mut self, lo: usize, hi: usize) -> usize {
        lo + self.pick(hi - lo + 1)
    }
    pub fn bool(&mut self) -> bool {
        self.pick(2) == 1
    }
}

// ---- pkg/md

/// `span.slice(bytes)`, empty if the span is out of bounds.
pub trait Slice {
    fn slice<'a>(&self, s: &'a (impl AsRef<[u8]> + ?Sized)) -> &'a [u8];
}
impl Slice for Span {
    fn slice<'a>(&self, s: &'a (impl AsRef<[u8]> + ?Sized)) -> &'a [u8] {
        s.as_ref().get(self.clone()).unwrap_or(&[])
    }
}

/// CommonMark with trusted HTML and URLs.
pub fn common(s: impl AsRef<[u8]>) -> String {
    let mut opts = Options::commonmark();
    opts.unsafe_html = true;
    to_html_with(s, opts)
}
/// GFM with trusted HTML and URLs.
pub fn github(s: impl AsRef<[u8]>) -> String {
    let mut opts = Options::gfm();
    opts.unsafe_html = true;
    to_html_with(s, opts)
}
pub fn slug(s: impl AsRef<[u8]>) -> String {
    let mut out = vec![];
    crate::html::write_slug(&mut out, s.as_ref());
    match &out[..] {
        [b' ', b'i', b'd', b'=', b'"', slug @ .., b'"'] => from_utf8_lossy(slug),
        _ => String::new(),
    }
}

/// Blood bounds interpreter steps (`@budget(max_steps: ..)`). Rust has no step counter, so the
/// same budget becomes CPU time at 40 ns a step, which unoptimized linear code stays far below
/// and quadratic code exceeds.
#[track_caller]
pub fn within_steps<T>(millions: u64, f: impl FnOnce() -> T) -> T {
    let start = cpu_ms();
    let r = f();
    let spent = cpu_ms() - start;
    assert!(spent <= millions * 40, "{spent} ms for {millions}M steps");
    r
}

fn cpu_ms() -> u64 {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `t` is a valid place for the result.
    let r = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    assert_eq!(r, 0);
    t.tv_sec as u64 * 1000 + t.tv_nsec as u64 / 1_000_000
}

pub fn html_within_25m(s: impl AsRef<[u8]>) -> String {
    within_steps(25, || to_html(s))
}
pub fn html_within_60m(s: impl AsRef<[u8]>) -> String {
    within_steps(60, || to_html(s))
}
pub fn html_within_100m(s: impl AsRef<[u8]>) -> String {
    within_steps(100, || to_html(s))
}
pub fn html_within_300m(s: impl AsRef<[u8]>) -> String {
    within_steps(300, || to_html(s))
}
pub fn ansi_within_25m(s: impl AsRef<[u8]>, width: usize) -> String {
    within_steps(25, || to_ansi(s, width))
}

/// Bytes in, text out, like Blood's `str` arguments that accept any bytes.
fn render(s: &[u8], mut r: Renderer) -> String {
    let mut out = Out::new(s.len() + 64);
    r.feed(s, &mut out);
    r.finish_into(&mut out);
    out.finish()
}
pub fn to_html(s: impl AsRef<[u8]>) -> String {
    render(s.as_ref(), Renderer::html(Options::plain()))
}
pub fn to_html_with(s: impl AsRef<[u8]>, opts: Options) -> String {
    render(s.as_ref(), Renderer::html(opts))
}
/// 0 columns mean 80.
pub fn to_ansi(s: impl AsRef<[u8]>, width: usize) -> String {
    render(s.as_ref(), Renderer::ansi(width, Flavor::Document))
}

pub struct Renderer(pub crate::stream::Renderer);

impl Renderer {
    pub fn html(opts: Options) -> Renderer {
        Renderer(crate::stream::Renderer::html(opts))
    }
    pub fn ansi(width: usize, flavor: Flavor) -> Renderer {
        let width = if width == 0 { 80 } else { width };
        Renderer(crate::stream::Renderer::ansi(width, flavor))
    }
    pub fn feed(&mut self, s: impl AsRef<[u8]>, out: &mut Out) {
        self.0.feed(s.as_ref(), &mut out.0);
    }
    pub fn finish_into(&mut self, out: &mut Out) {
        self.0.finish(&mut out.0);
    }
    pub fn deferred_bytes(&self) -> usize {
        self.0.deferred_bytes()
    }
    pub fn reset(&mut self) {
        self.0.reset();
    }
}

pub fn begin_index(r: &mut Renderer) -> crate::stream::Bookmark {
    r.0.begin_index()
}
pub fn rewind(r: &mut Renderer, point: crate::stream::Bookmark) {
    r.0.rewind(point);
}

/// Copies fence lines in bulk: (offset after them, line feed the cursor finds next).
pub fn feed_fence_bulk(
    r: &mut Renderer,
    chunk: &[u8],
    start: usize,
    first_hit: usize,
    ch: u8,
    limit: usize,
) -> (usize, Option<usize>) {
    crate::stream::testing::fence_lines(&mut r.0, chunk, start, first_hit, ch, limit)
}

pub struct HtmlStream(Renderer);

impl HtmlStream {
    pub fn new(opts: Options) -> HtmlStream {
        HtmlStream(Renderer::html(opts))
    }
    pub fn render(&mut self, s: impl AsRef<[u8]>) -> String {
        let mut out = Out::new(64);
        self.0.feed(s, &mut out);
        out.finish()
    }
    pub fn finish(&mut self) -> String {
        let mut out = Out::new(64);
        self.0.finish_into(&mut out);
        out.finish()
    }
}

/// `crate::stream::EventStream` with callbacks by value.
pub struct EventStream(crate::stream::EventStream);

impl EventStream {
    pub fn new(flavor: Flavor) -> EventStream {
        EventStream(crate::stream::EventStream::new(flavor))
    }
    pub fn feed(&mut self, s: impl AsRef<[u8]>, mut sink: impl FnMut(Batch<'_>, &mut Inlines<'_>)) {
        self.0.feed(s.as_ref(), &mut sink);
    }
    pub fn finish(&mut self, mut sink: impl FnMut(Batch<'_>, &mut Inlines<'_>)) {
        self.0.finish(&mut sink);
    }
    pub fn reset(&mut self) {
        self.0.reset();
    }
    pub fn deferred_bytes(&self) -> usize {
        self.0.deferred_bytes()
    }
    pub fn begin_index(&mut self) -> crate::stream::EventBookmark {
        self.0.begin_index()
    }
    pub fn rewind(&mut self, point: crate::stream::EventBookmark) {
        self.0.rewind(point);
    }
}

pub fn parse_events(
    s: impl AsRef<[u8]>,
    flavor: Flavor,
    mut sink: impl FnMut(Batch<'_>, &mut Inlines<'_>),
) {
    let mut stream = EventStream::new(flavor);
    stream.feed(s, &mut sink);
    stream.finish(&mut sink);
}

pub fn raw_block_start(line: impl AsRef<[u8]>, interrupt: bool) -> Option<RawBlock> {
    crate::raw::block_start(line.as_ref(), interrupt)
}
/// The block reader passes one line; Blood's function cuts a longer slice at its line feed.
pub fn raw_block_closes(kind: RawBlock, line: impl AsRef<[u8]>) -> bool {
    let line = line.as_ref();
    let end = bytes::find(line, 0, line.len(), b'\n');
    crate::raw::block_closes(kind, &line[..end])
}
pub fn raw_inline_end(s: impl AsRef<[u8]>, at: usize, cache: &mut RawScan) -> Option<usize> {
    let s = s.as_ref();
    (s.get(at) == Some(&b'<')).then(|| crate::raw::inline_end(s, at, cache))?
}
pub fn gfm_disallowed_tag(s: impl AsRef<[u8]>) -> bool {
    crate::raw::gfm_disallowed(s.as_ref())
}
pub fn ref_book_new() -> RefBook {
    RefBook::default()
}
pub fn ref_prefix(s: impl AsRef<[u8]>, refs: &mut RefBook) -> usize {
    refs.take_definitions(s.as_ref())
}
pub fn safe_url_bytes(s: impl AsRef<[u8]>) -> bool {
    crate::url::is_safe(s.as_ref())
}
pub fn safe_url(s: impl AsRef<[u8]>) -> bool {
    safe_url_bytes(s)
}
pub fn auto_probe_min_start(s: impl AsRef<[u8]>, from: usize, probe: usize) -> usize {
    crate::autolink::min_start(s.as_ref(), from, probe)
}
pub fn ref_is_folded_ascii(s: impl AsRef<[u8]>, from: usize, to: usize) -> bool {
    crate::reference::is_folded(&s.as_ref()[from..to])
}
pub fn render_text(s: impl AsRef<[u8]>, r: Renderer) -> String {
    render(s.as_ref(), r)
}
pub fn flank_byte(s: impl AsRef<[u8]>, at: usize) -> u8 {
    crate::unicode::flank_byte(s.as_ref(), at)
}
/// Whether `b` is one of the eleven bytes that end a run of plain Markdown text.
pub fn is_special(b: u8) -> bool {
    b"\\`*_~[]!<&\n".contains(&b)
}
pub fn inl_special_at_b(s: impl AsRef<[u8]>, from: usize, to: usize) -> usize {
    bytes::find_special(s.as_ref(), from, to)
}
fn escape_at(s: &[u8], from: usize, to: usize, xhtml: bool) -> usize {
    bytes::find_escape(&s[..to.min(s.len())], from, xhtml)
}
pub fn html_special_at(s: impl AsRef<[u8]>, from: usize, to: usize) -> usize {
    escape_at(s.as_ref(), from, to, false)
}
pub fn xhtml_special_at(s: impl AsRef<[u8]>, from: usize, to: usize) -> usize {
    escape_at(s.as_ref(), from, to, true)
}
pub fn rh_escape_html(out: &mut Out, s: impl AsRef<[u8]>) {
    stage::escape(&mut out.0, s.as_ref(), false);
}
pub fn rh_escape_xhtml(out: &mut Out, s: impl AsRef<[u8]>) {
    stage::escape(&mut out.0, s.as_ref(), true);
}
pub fn is_plain_para_gfm(s: impl AsRef<[u8]>) -> bool {
    bytes::is_plain_para_gfm(s.as_ref())
}
pub fn split_row_spans_ex(
    s: impl AsRef<[u8]>,
    from: usize,
    to: usize,
    may_escape: bool,
    out: &mut Vec<Span>,
) {
    crate::blocks::split_row_at(s.as_ref(), from, to, may_escape, out);
}
/// Offset after the reference or 0. Its text is appended to `out`.
pub fn entity_lookup_into(s: &[u8], amp: usize, out: &mut Vec<u8>) -> usize {
    match crate::entity::lookup(s, amp) {
        Some((next, text)) => {
            text.push_to(out);
            next
        }
        None => 0,
    }
}
/// (offset after the reference or 0, its text).
pub fn entity_lookup(s: impl AsRef<[u8]>, amp: usize) -> (usize, Vec<u8>) {
    let mut out = Vec::with_capacity(6);
    match crate::entity::lookup(s.as_ref(), amp) {
        Some((next, text)) => {
            text.push_to(&mut out);
            (next, out)
        }
        None => (0, out),
    }
}
pub use crate::blocks::testing::{Column, indent, skip_indent, thematic};

pub fn split_table_row(row: impl AsRef<[u8]>, out: &mut Vec<Span>) {
    crate::blocks::split_row(row.as_ref(), out);
}
pub fn sequence_end(s: impl AsRef<[u8]>, at: usize) -> usize {
    crate::ctl::sequence_end(s.as_ref(), at)
}
pub fn is_control(s: impl AsRef<[u8]>, at: usize) -> bool {
    crate::ctl::is_control(s.as_ref(), at)
}
/// First control in `s[from..to]`, or the end of that range. A 0xC2 at the end is no control.
pub fn find_control(s: impl AsRef<[u8]>, from: usize, to: usize) -> usize {
    let s = s.as_ref();
    crate::ctl::find_control(&s[..to.min(s.len())], from)
}
pub fn strip_into(s: impl AsRef<[u8]>, pending: &mut Pending, mode: Strip, out: &mut Vec<u8>) {
    crate::ctl::strip_into(s.as_ref(), pending, mode, out);
}
/// `s` cut to `width` columns, with a reset if anything was cut.
pub fn ans_fit(s: impl AsRef<[u8]>, width: usize) -> String {
    let s = s.as_ref();
    if ans_width(s) <= width {
        return from_utf8_lossy(s);
    }
    from_utf8_lossy(&s[..ansi::testing::fit_prefix(s, width).0]) + "\x1b[0m"
}
pub fn ans_width(s: impl AsRef<[u8]>) -> usize {
    ansi::testing::width_of(s.as_ref())
}

pub use super::render_ansi::has_any_c0_or_c1_escape;
pub use super::trace::push_quoted;
pub use super::trace::{
    push_batch_trace, push_source_batch_trace, record_inlines, render_indexed, source_trace,
    stream_events_trace, trace_reused_stream,
};

// ---- allocation budgets

thread_local! {
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: every call is passed on to the system allocator unchanged.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        // The counter may be gone while a thread shuts down.
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
        // SAFETY: the caller's guarantees are those of `System`.
        unsafe { std::alloc::System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        // SAFETY: the caller's guarantees are those of `System`.
        unsafe { std::alloc::System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// Heap allocations of this thread so far. Growing a buffer counts as one.
pub fn heap_allocs() -> usize {
    ALLOCS.with(Cell::get)
}

/// Runs `f` and checks that it does not allocate, like Blood's `@budget(max_heap_allocs: 0)`.
#[track_caller]
pub fn no_alloc<T>(f: impl FnOnce() -> T) -> T {
    let before = heap_allocs();
    let r = f();
    assert_eq!(heap_allocs(), before, "heap allocations");
    r
}
