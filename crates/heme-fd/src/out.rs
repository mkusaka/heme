//! Finished records. They collect in one block of 64 KiB, which is written with one call.

use crate::exec::{self, Token};
use crate::pattern::Span;

/// The size of the block that is written at once.
pub(crate) const BUFFER_BYTES: usize = 64 * 1024;

const COLOR_ON: &[u8] = b"\x1b[1;32m";
const COLOR_OFF: &[u8] = b"\x1b[0m";

/// How every record is written.
#[derive(Default)]
pub(crate) struct Style {
    pub(crate) terminator: u8,
    pub(crate) color: bool,
    /// `--path-separator`; an empty replacement removes separators.
    pub(crate) separator: Option<Vec<u8>>,
    pub(crate) template: Option<Vec<Token>>,
    /// The directory that OSC 8 links resolve relative records against.
    pub(crate) link_base: Option<Vec<u8>>,
    /// Directories end in a separator, except in templates and in what a command receives.
    pub(crate) dir_slash: bool,
}

impl Style {
    /// Whether a record is only its path, perhaps with a highlight.
    fn is_simple(&self) -> bool {
        self.separator.is_none() && self.template.is_none() && self.link_base.is_none()
    }
}

/// Sends full blocks on, and knows when the search is over.
pub(crate) trait Output {
    /// Writes what `sink` holds and empties it. `false` ends the search.
    fn flush(&mut self, sink: &mut Sink<'_>) -> bool;

    fn stopped(&self, sink: &Sink<'_>) -> bool;

    /// Prints one record, unless `-q` or `--max-results` says otherwise.
    fn emit(&mut self, sink: &mut Sink<'_>, prefix: &[u8], body: &[u8], span: Span, dir: bool);
}

/// The records of one thread.
pub(crate) struct Sink<'s> {
    pub(crate) style: &'s Style,
    /// The block. Only the first `len` bytes are records.
    block: Vec<u8>,
    len: usize,
    /// Built only for a template, a link or a replaced separator.
    scratch: Vec<u8>,
    pub(crate) quiet: bool,
    /// `--max-results`, 0 for none.
    limit: u64,
    /// The threads of a search count its results together, for `-q` and `--max-results`.
    pub(crate) shared: bool,
    pub(crate) found: bool,
    /// Records since the last flush.
    pub(crate) count: u64,
    /// All records.
    pub(crate) total: u64,
    pub(crate) stop: bool,
}

/// Copies `src` to the start of `dst`. Names are short, and two overlapping copies of a fixed size
/// need no call.
#[inline(always)]
fn copy_short(dst: &mut [u8], src: &[u8]) {
    let len = src.len();
    let dst = &mut dst[..len];
    macro_rules! ends {
        ($size:literal) => {
            if let (Some(head), Some(tail)) =
                (src.first_chunk::<$size>(), src.last_chunk::<$size>())
            {
                dst[..$size].copy_from_slice(head);
                dst[len - $size..].copy_from_slice(tail);
                return;
            }
        };
    }
    if len > 64 {
        dst.copy_from_slice(src);
        return;
    }
    ends!(32);
    ends!(16);
    ends!(8);
    ends!(4);
    for (to, from) in dst.iter_mut().zip(src) {
        *to = *from;
    }
}

impl<'s> Sink<'s> {
    pub(crate) fn new(style: &'s Style, quiet: bool, limit: u64) -> Sink<'s> {
        Sink {
            style,
            block: Vec::new(),
            len: 0,
            scratch: Vec::new(),
            quiet,
            limit,
            shared: false,
            found: false,
            count: 0,
            total: 0,
            stop: false,
        }
    }

    /// The sink of one thread of several. The search as a whole counts the results, so that the
    /// limit is not one per thread.
    pub(crate) fn new_parallel(style: &'s Style, quiet: bool, limit: u64) -> Sink<'s> {
        Sink {
            shared: quiet || limit > 0,
            ..Sink::new(style, quiet, 0)
        }
    }

    /// Whether the batch loops can format the records: nothing counts them, and they are plain,
    /// highlighted, or have another separator of one byte.
    pub(crate) fn is_batchable(&self) -> bool {
        let style = self.style;
        !self.quiet
            && self.limit == 0
            && !self.shared
            && (style.is_simple()
                || (style.template.is_none()
                    && style.link_base.is_none()
                    && !style.color
                    && style.separator.as_ref().is_some_and(|sep| sep.len() == 1)))
    }

    pub(crate) fn pending(&self) -> &[u8] {
        &self.block[..self.len]
    }

    pub(crate) fn clear(&mut self) {
        self.len = 0;
    }

    #[inline]
    pub(crate) fn is_due(&self) -> bool {
        self.len >= BUFFER_BYTES
    }

    /// Makes room for `need` more bytes.
    #[inline]
    fn reserve(&mut self, need: usize) {
        if self.block.len() - self.len < need {
            self.grow(need);
        }
    }

    #[cold]
    fn grow(&mut self, need: usize) {
        let want = (self.len + need).max(BUFFER_BYTES);
        if self.block.is_empty() {
            // Zeroed pages that no record reaches cost no memory.
            self.block = vec![0; want];
        } else {
            self.block.resize(want.max(self.block.len() * 2), 0);
        }
    }

    #[inline(always)]
    fn put(&mut self, bytes: &[u8]) {
        copy_short(&mut self.block[self.len..], bytes);
        self.len += bytes.len();
    }

    #[inline(always)]
    fn put_byte(&mut self, byte: u8) {
        self.block[self.len] = byte;
        self.len += 1;
    }

    /// Appends one record whose separators are already right. The caller counts it.
    #[inline(always)]
    fn put_record(&mut self, prefix: &[u8], body: &[u8], span: Span, slash: Option<u8>) {
        self.put(prefix);
        if span.1 > span.0 {
            self.put(&body[..span.0]);
            self.put(COLOR_ON);
            self.put(&body[span.0..span.1]);
            self.put(COLOR_OFF);
            self.put(&body[span.1..]);
        } else {
            self.put(body);
        }
        if let Some(slash) = slash {
            self.put_byte(slash);
        }
        self.put_byte(self.style.terminator);
    }

    fn note(&mut self, records: u64) {
        self.found |= records > 0;
        self.count += records;
        self.total += records;
    }

    /// Appends one record: `prefix` and `body`, with `span` of the body highlighted.
    pub(crate) fn record(&mut self, prefix: &[u8], body: &[u8], span: Span, dir: bool) {
        if self.stop {
            return;
        }
        self.note(1);
        if self.quiet {
            self.stop = true;
            return;
        }
        let style = self.style;
        let slash = dir && style.dir_slash;
        if style.is_simple() {
            self.reserve(prefix.len() + body.len() + COLOR_ON.len() + COLOR_OFF.len() + 2);
            let span = if style.color { span } else { (0, 0) };
            self.put_record(prefix, body, span, slash.then_some(b'/'));
        } else {
            let mut out = std::mem::take(&mut self.scratch);
            out.clear();
            style.format(&mut out, prefix, body, span, slash);
            self.reserve(out.len());
            self.put(&out);
            self.scratch = out;
        }
        if self.limit > 0 && self.total >= self.limit {
            self.stop = true;
        }
    }

    /// Starts a batch of records for one directory, printed as `disp`.
    pub(crate) fn batch<'b>(&'b mut self, disp: &'b [u8]) -> Batch<'b, 's> {
        let sep = match self.style.separator.as_deref() {
            Some(&[sep]) => sep,
            _ => b'/',
        };
        let mapped = if sep == b'/' {
            None
        } else {
            let map = |&b: &u8| if b == b'/' { sep } else { b };
            Some(disp.iter().map(map).collect::<Vec<u8>>())
        };
        Batch {
            slash: self.style.dir_slash.then_some(sep),
            dash: [b'.', sep],
            mapped,
            disp,
            records: 0,
            sink: self,
        }
    }
}

/// The records of one directory. The names in it hold no separator, so everything but the name is
/// the same for all of them.
pub(crate) struct Batch<'b, 's> {
    sink: &'b mut Sink<'s>,
    disp: &'b [u8],
    /// `disp` with its separators replaced.
    mapped: Option<Vec<u8>>,
    slash: Option<u8>,
    dash: [u8; 2],
    records: u64,
}

impl Batch<'_, '_> {
    /// Appends the entry `leaf`, and flushes first when the block is full. `false` ends the search.
    #[inline(always)]
    pub(crate) fn push(
        &mut self,
        out: &mut impl Output,
        leaf: &[u8],
        span: Span,
        dir: bool,
    ) -> bool {
        let disp = self.mapped.as_deref().unwrap_or(self.disp);
        // A name that starts with a dash keeps a `./`, so that it never reads as a flag.
        let prefix = if disp.is_empty() && leaf[0] == b'-' {
            &self.dash
        } else {
            disp
        };
        let need = prefix.len() + leaf.len() + COLOR_ON.len() + COLOR_OFF.len() + 2;
        let sink = &mut *self.sink;
        if sink.block.len() - sink.len < need {
            sink.note(std::mem::take(&mut self.records));
            if sink.len > 0 && !out.flush(sink) {
                return false;
            }
            sink.reserve(need);
        }
        sink.put_record(prefix, leaf, span, if dir { self.slash } else { None });
        self.records += 1;
        true
    }
}

impl Drop for Batch<'_, '_> {
    fn drop(&mut self) {
        self.sink.note(self.records);
    }
}

/// Appends `src` with its separators rewritten.
pub(crate) fn mapped(out: &mut Vec<u8>, src: &[u8], sep: Option<&[u8]>) {
    let Some(sep) = sep else {
        out.extend_from_slice(src);
        return;
    };
    for (i, part) in src.split(|b| *b == b'/').enumerate() {
        if i > 0 {
            out.extend_from_slice(sep);
        }
        out.extend_from_slice(part);
    }
}

/// Appends `body` with its separators rewritten, and `span` of it highlighted when `color` is set.
pub(crate) fn push_colored(
    out: &mut Vec<u8>,
    body: &[u8],
    span: Span,
    sep: Option<&[u8]>,
    color: bool,
) {
    if !color || span.1 <= span.0 {
        return mapped(out, body, sep);
    }
    let (lo, hi) = (span.0, span.1.min(body.len()));
    mapped(out, &body[..lo], sep);
    out.extend_from_slice(COLOR_ON);
    mapped(out, &body[lo..hi], sep);
    out.extend_from_slice(COLOR_OFF);
    mapped(out, &body[hi..], sep);
}

/// Opens an OSC 8 link to the record, whose path is made absolute with `base`.
pub(crate) fn link(out: &mut Vec<u8>, base: &[u8], prefix: &[u8], body: &[u8]) {
    let trim = |p| <[u8]>::strip_prefix(p, b"./").unwrap_or(p);
    let (prefix, body) = (trim(prefix), trim(body));
    let lead = if prefix.is_empty() { body } else { prefix };
    out.extend_from_slice(b"\x1b]8;;file://");
    let mut url = |bytes: &[u8]| {
        for &b in bytes {
            if b.is_ascii_alphanumeric() || b"/:-._~".contains(&b) {
                out.push(b);
            } else {
                const HEX: &[u8] = b"0123456789ABCDEF";
                out.extend([b'%', HEX[usize::from(b >> 4)], HEX[usize::from(b & 15)]]);
            }
        }
    };
    if lead.first() != Some(&b'/') && !base.is_empty() {
        url(base);
        if !base.ends_with(b"/") {
            url(b"/");
        }
    }
    url(prefix);
    url(body);
    out.extend_from_slice(b"\x1b\\");
}

impl Style {
    /// Appends a record in any style.
    fn format(&self, out: &mut Vec<u8>, prefix: &[u8], body: &[u8], span: Span, slash: bool) {
        let sep = self.separator.as_deref();
        if let Some(base) = &self.link_base {
            link(out, base, prefix, body);
        }
        if let Some(t) = &self.template {
            exec::expand(t, &[prefix, body].concat(), true, sep, out);
        } else {
            mapped(out, prefix, sep);
            push_colored(out, body, span, sep, self.color);
        }
        if slash {
            mapped(out, b"/", sep);
        }
        if self.link_base.is_some() {
            out.extend_from_slice(b"\x1b]8;;\x1b\\");
        }
        out.push(self.terminator);
    }
}
