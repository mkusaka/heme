//! HTML output: the document flavor writes compact HTML5 with heading ids, the CommonMark and
//! GFM flavors follow the reference serializers.
use crate::autolink::{Auto, AutoKind, bare_next, bare_next_from, min_start};
use crate::blocks::*;
use crate::bytes::*;
use crate::inline::*;
use crate::raw;
use crate::reference::{KEEP_CAPACITY, unescape_into};
use crate::simd::{V16, load32, tz};
use crate::stage::{Stage, copy32, escape};
use crate::{Flavor, url};
use std::collections::HashMap;

/// Settings of one document.
#[derive(Clone, Copy)]
pub struct Options {
    pub flavor: Flavor,
    pub unsafe_html: bool,
    pub heading_ids: bool,
}

impl Options {
    /// The document flavor: compact HTML5 with heading ids.
    pub fn plain() -> Options {
        Options {
            flavor: Flavor::Document,
            unsafe_html: false,
            heading_ids: true,
        }
    }

    pub fn commonmark() -> Options {
        Options {
            flavor: Flavor::CommonMark,
            unsafe_html: false,
            heading_ids: false,
        }
    }

    pub fn gfm() -> Options {
        Options {
            flavor: Flavor::Gfm,
            unsafe_html: false,
            heading_ids: false,
        }
    }

    /// CommonMark and GFM share the XHTML-style serialization.
    fn xhtml(self) -> bool {
        self.flavor != Flavor::Document
    }

    fn trust_urls(self) -> bool {
        self.unsafe_html && self.xhtml()
    }
}

fn repeat(out: &mut Vec<u8>, tag: &[u8], n: usize) {
    for _ in 0..n {
        out.extend_from_slice(tag);
    }
}

fn code_text(out: &mut Vec<u8>, raw: &[u8], xhtml: bool) {
    let mut s = code_span(raw);
    while let Some(k) = memchr::memchr(b'\n', s) {
        escape(out, &s[..k], xhtml);
        out.push(b' ');
        s = &s[k + 1..];
    }
    escape(out, s, xhtml);
}

/// How far the source is known to need no escape and to have no line feed. Text runs and code
/// spans visit a paragraph in order, so one scan serves many of them.
struct Frontier {
    end: usize,
    xhtml: bool,
}

impl Frontier {
    #[inline(always)]
    fn clean(&mut self, s: &[u8], st: usize, en: usize) -> bool {
        if st >= self.end {
            self.end = find_escape_or_lf(s, st, self.xhtml);
        }
        en <= self.end
    }

    /// `clean` for a code span, where a short one is looked at on its own.
    #[inline(always)]
    fn clean_code(&mut self, s: &[u8], st: usize, en: usize) -> bool {
        if en <= self.end {
            return true;
        }
        if st < self.end {
            return false;
        }
        (en - st < 16 && is_plain_code(&s[st..en], self.xhtml)) || self.clean(s, st, en)
    }

    fn write(&mut self, out: &mut Vec<u8>, s: &[u8], st: usize, en: usize) {
        if self.clean(s, st, en) {
            out.extend_from_slice(&s[st..en]);
        } else {
            escape(out, &s[st..en], self.xhtml);
        }
    }

    fn write_code(&mut self, out: &mut Vec<u8>, s: &[u8], st: usize, en: usize) {
        if self.clean_code(s, st, en) {
            let text = code_span(&s[st..en]);
            out.reserve(13 + text.len());
            out.extend_from_slice(b"<code>");
            out.extend_from_slice(text);
        } else {
            out.extend_from_slice(b"<code>");
            code_text(out, &s[st..en], self.xhtml);
        }
        out.extend_from_slice(b"</code>");
    }
}

fn write_url(out: &mut Vec<u8>, s: &[u8], xhtml: bool) {
    if xhtml {
        url::encode_into(out, s);
    } else {
        escape(out, s, false);
    }
}

fn without_nul(out: &mut Vec<u8>, s: &[u8]) {
    for (i, part) in s.split(|b| *b == 0).enumerate() {
        if i > 0 {
            out.extend_from_slice("\u{fffd}".as_bytes());
        }
        out.extend_from_slice(part);
    }
}

/// Raw HTML: escaped unless trusted. GFM still disarms its filtered tags in trusted HTML.
fn write_raw(out: &mut Vec<u8>, s: &[u8], opts: Options) {
    if !opts.unsafe_html {
        return escape(out, s, opts.xhtml());
    }
    let mut st = 0;
    if opts.flavor == Flavor::Gfm {
        for hit in memchr::memchr_iter(b'<', s) {
            if raw::gfm_disallowed(&s[hit..]) {
                without_nul(out, &s[st..hit]);
                out.extend_from_slice(b"&lt;");
                st = hit + 1;
            }
        }
    }
    without_nul(out, &s[st..]);
}

fn write_auto(out: &mut Vec<u8>, text: &[u8], kind: AutoKind, opts: Options, inside: bool) {
    let prefix: &[u8] = match kind {
        AutoKind::Email => b"mailto:",
        AutoKind::Www => b"http://",
        AutoKind::Uri | AutoKind::Address => b"",
    };
    let link = !inside && (!prefix.is_empty() || opts.trust_urls() || url::is_safe(text));
    if link {
        out.extend_from_slice(b"<a href=\"");
        out.extend_from_slice(prefix);
        write_url(out, text, opts.xhtml());
        out.extend_from_slice(b"\">");
    }
    escape(out, text, opts.xhtml());
    if link {
        out.extend_from_slice(b"</a>");
    }
}

fn open_tag(tag: Tag) -> &'static [u8] {
    match tag {
        Tag::Em => b"<em>",
        Tag::Strong => b"<strong>",
        Tag::Del => b"<del>",
    }
}

fn close_tag(tag: Tag) -> &'static [u8] {
    match tag {
        Tag::Em => b"</em>",
        Tag::Strong => b"</strong>",
        Tag::Del => b"</del>",
    }
}

/// Tracks open emphasis tags. GitHub drops a `<strong>` directly inside another one; a link
/// starts a new scope at `floor`. The 64 outermost levels are bits, so common paragraphs never
/// allocate.
#[derive(Default)]
struct TagWriter {
    /// Bit `k` is set if level `k` is `<strong>`.
    bits: u64,
    depth: usize,
    /// Levels from 64 up, as "is `<strong>`".
    deep: Vec<bool>,
    floor: usize,
    /// Whether redundant `<strong>` tags are dropped.
    compact: bool,
}

impl TagWriter {
    #[inline(always)]
    fn top_is_strong(&self) -> bool {
        match self.depth {
            0 => false,
            d @ 1..=64 => self.bits >> (d - 1) & 1 != 0,
            d => self.deep[d - 65],
        }
    }

    #[inline(always)]
    fn redundant(&self, tag: Tag) -> bool {
        self.compact && tag == Tag::Strong && self.depth > self.floor && self.top_is_strong()
    }

    #[inline(always)]
    fn push(&mut self, tag: Tag) {
        let strong = tag == Tag::Strong;
        if self.depth < 64 {
            let bit = 1 << self.depth;
            self.bits = if strong {
                self.bits | bit
            } else {
                self.bits & !bit
            };
        } else {
            self.deep.push(strong);
        }
        self.depth += 1;
    }

    #[inline(always)]
    fn pop(&mut self) {
        self.depth -= 1;
        if self.depth >= 64 {
            self.deep.pop();
        }
    }

    /// Text that opens `tag`.
    #[inline(always)]
    fn open(&mut self, tag: Tag) -> &'static [u8] {
        let text = if self.redundant(tag) {
            b""
        } else {
            open_tag(tag)
        };
        self.push(tag);
        text
    }

    /// Text that closes `tag`.
    #[inline(always)]
    fn close(&mut self, tag: Tag) -> &'static [u8] {
        self.pop();
        if self.redundant(tag) {
            b""
        } else {
            close_tag(tag)
        }
    }
}

/// Fast path for text whose only markup is properly nested one- and two-character runs of a
/// single marker. Returns false when anything else shows up; the caller then rolls back.
fn simple_emphasis(
    out: &mut Vec<u8>,
    s: &[u8],
    from: usize,
    first: usize,
    xhtml: bool,
    tags: &mut TagWriter,
) -> bool {
    if find_escape_or_lf(s, from, xhtml) < s.len() {
        return false;
    }
    let marker = s[first];
    let start = out.len();
    let mut cursor = SpecialCursor::default();
    let mut st = from;
    let mut i = first;
    let mut paired = false;
    while i < s.len() {
        let ch = s[i];
        if ch != b'*' && ch != b'_' {
            return false;
        }
        let n = run_len(s, i, ch);
        if n > 2 {
            return false;
        }
        let tag = if n == 2 { Tag::Strong } else { Tag::Em };
        match run_flanks(s, i, n) {
            (true, true) => return false,
            (true, false) => {
                if ch != marker {
                    return false;
                }
                out.extend_from_slice(&s[st..i]);
                out.extend_from_slice(tags.open(tag));
                st = i + n;
            }
            (false, true) if ch == marker && tags.depth > 0 => {
                if tags.top_is_strong() != (tag == Tag::Strong) {
                    return false;
                }
                out.extend_from_slice(&s[st..i]);
                out.extend_from_slice(tags.close(tag));
                paired = true;
                st = i + n;
            }
            _ => {}
        }
        i = cursor.next(s, i + n, s.len());
    }
    if tags.depth > 0 {
        if paired {
            return false;
        }
        // Openers that never close are literal text.
        out.truncate(start);
        st = from;
    }
    out.extend_from_slice(&s[st..]);
    true
}

/// Next backslash and next autolink candidate of a table. Only a cell with a backslash can need a
/// copy to drop a pipe's escape, and only one with a candidate can hold a bare autolink.
struct Lookahead {
    escape: usize,
    auto: usize,
}

impl Lookahead {
    #[inline(always)]
    fn escape_before(&mut self, s: &[u8], from: usize, to: usize) -> bool {
        if self.escape < from {
            self.escape = find(s, from, s.len(), b'\\');
        }
        self.escape < to
    }

    /// A candidate whose second or third byte lies past `to` does not count.
    #[inline(always)]
    fn auto_before(&mut self, s: &[u8], from: usize, to: usize) -> bool {
        if self.auto < from {
            self.auto = find_auto(s, from);
        }
        while self.auto < to {
            let need = match s[self.auto] {
                b'w' => 1,
                b':' => 2,
                _ => 0,
            };
            if self.auto + need < to {
                return true;
            }
            self.auto = find_auto(s, self.auto + 1);
        }
        false
    }
}

/// Stages one plain body cell, `row[from..to]` without its outer blanks.
#[inline(always)]
fn push_cell(
    out: &mut Vec<u8>,
    stage: &mut Stage<512>,
    open: &[u8],
    row: &[u8],
    from: usize,
    to: usize,
) {
    let (st, en) = trim_spaces(row, from, to);
    stage.put(out, open);
    stage.put(out, &row[st..en]);
    stage.put(out, b"</td>\n");
}

pub fn push_number(out: &mut Vec<u8>, mut n: u64) {
    let mut buf = [0; 20];
    let mut at = buf.len();
    loop {
        at -= 1;
        buf[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    out.extend_from_slice(&buf[at..]);
}

/// Writes ` id="<slug>"`, or nothing if the text has no slug. Short headings are built on the
/// stack.
pub fn write_slug(out: &mut Vec<u8>, text: &[u8]) {
    const OPEN: &[u8; 5] = b" id=\"";
    let mut short = [0u8; 128];
    let mut long;
    let buf = if text.len() <= 122 {
        &mut short[..]
    } else {
        long = vec![0; text.len() + 6];
        &mut long[..]
    };
    buf[..5].copy_from_slice(OPEN);
    let mut n = 5;
    let mut dash = true;
    for b in text {
        match b {
            b'a'..=b'z' | b'0'..=b'9' | b'_' | b'A'..=b'Z' => {
                buf[n] = b.to_ascii_lowercase();
                n += 1;
                dash = false;
            }
            b' ' | b'-' | b'\t' | b'\n' if !dash => {
                buf[n] = b'-';
                n += 1;
                dash = true;
            }
            _ => {}
        }
    }
    if n > 5 && buf[n - 1] == b'-' {
        n -= 1;
    }
    if n > 5 {
        buf[n] = b'"';
        out.extend_from_slice(&buf[..=n]);
    }
}

pub struct Html {
    opts: Options,
    /// Next suffix for each distinct heading slug.
    slugs: HashMap<Vec<u8>, u64>,
    first_slug: Vec<u8>,
    cell: Vec<u8>,
    row: Vec<Span>,
}

impl Html {
    pub fn new(opts: Options) -> Self {
        Html {
            opts,
            slugs: HashMap::new(),
            first_slug: vec![],
            cell: vec![],
            row: vec![],
        }
    }

    /// Forgets the document's heading ids.
    pub fn reset(&mut self) {
        self.first_slug.clear();
        if self.slugs.capacity() > KEEP_CAPACITY {
            self.slugs = HashMap::new();
        } else {
            self.slugs.clear();
        }
    }

    #[cfg(test)]
    pub fn slug_capacity(&self) -> usize {
        self.slugs.capacity()
    }

    /// Writes inline text.
    #[inline]
    pub fn inline(&self, out: &mut Vec<u8>, s: &[u8], inl: &mut Inline) {
        if s.is_empty() {
            return;
        }
        if self.opts.flavor == Flavor::Gfm {
            let probe = find_auto(s, 0);
            if probe < s.len() {
                return self.inline_with_probe(out, s, probe, inl);
            }
        }
        self.inline_with_bare(out, s, Auto::NONE, inl);
    }

    /// Text that starts with a label or code span often holds its autolink candidate inside
    /// that, so the candidate is not resolved before the parser gets there.
    fn inline_with_probe(&self, out: &mut Vec<u8>, s: &[u8], probe: usize, inl: &mut Inline) {
        let min = min_start(s, 0, probe);
        let hit = find_special(s, 0, min);
        if hit < min
            && (matches!(s[hit], b'[' | b'`') || (s[hit] == b'!' && s.get(hit + 1) == Some(&b'[')))
        {
            inl.parse_rest(s, 0, hit, Auto::NONE, Some(probe));
            return self.tokens(out, s, inl);
        }
        self.inline_with_bare(out, s, bare_next_from(s, 0, probe), inl);
    }

    /// Plain text and code spans are written directly; the first structural byte hands the rest
    /// to the full parser.
    fn inline_with_bare(&self, out: &mut Vec<u8>, s: &[u8], bare: Auto, inl: &mut Inline) {
        let xhtml = self.opts.xhtml();
        let n = s.len();
        let mut bare = bare;
        let mut stop = bare.st.min(n);
        let mut frontier = Frontier { end: 0, xhtml };
        let mut cursor = SpecialCursor::default();
        let (mut st, mut i) = (0, 0);
        while i < n {
            let hit = cursor.next(s, i, stop);
            if hit == n {
                if st == 0 {
                    escape(out, s, xhtml);
                } else {
                    frontier.write(out, s, st, n);
                }
                return;
            }
            if hit < stop {
                if s[hit] == b'\n' && (hit == st || !is_wide_space(s[hit - 1])) {
                    i = hit + 1;
                    continue;
                }
                if s[hit] == b'`' {
                    let len = run_len(s, hit, b'`');
                    if let Some(end) = find_tick_run(s, hit + len, len) {
                        if st < hit {
                            frontier.write(out, s, st, hit);
                        }
                        frontier.write_code(out, s, hit + len, end);
                        st = end + len;
                        i = st;
                        if stop < i {
                            bare = bare_next(s, i);
                            stop = bare.st.min(n);
                        }
                        continue;
                    }
                }
            }
            if stop == n && matches!(s[hit], b'*' | b'_') {
                let mark = out.len();
                let mut tags = TagWriter {
                    compact: self.opts.flavor == Flavor::Gfm,
                    ..TagWriter::default()
                };
                if simple_emphasis(out, s, st, hit, xhtml, &mut tags) {
                    return;
                }
                out.truncate(mark);
            }
            inl.parse_rest(s, st, hit, bare, None);
            return self.tokens(out, s, inl);
        }
        escape(out, &s[st..], xhtml);
    }

    /// Writes an image and moves past its closing token. Its description keeps the text only.
    #[cold]
    fn image(
        &self,
        out: &mut Vec<u8>,
        s: &[u8],
        inl: &Inline,
        slot: usize,
        toks: &mut impl Iterator<Item = Tok>,
    ) {
        let xhtml = self.opts.xhtml();
        let link = &inl.links[slot];
        let allowed = self.opts.trust_urls() || link.target.safe;
        if allowed {
            out.extend_from_slice(b"<img src=\"");
            write_url(out, inl.dest(s, &link.target), xhtml);
            out.extend_from_slice(b"\" alt=\"");
        }
        for t in toks {
            if matches!(t, Tok::Close(id) if id == slot) {
                break;
            }
            self.alt_token(out, s, inl, t);
        }
        if allowed {
            out.push(b'"');
            self.title(out, s, inl, link);
            out.extend_from_slice(if xhtml { b" />" } else { b">" });
        }
    }

    fn tokens(&self, out: &mut Vec<u8>, s: &[u8], inl: &Inline) {
        let opts = self.opts;
        let xhtml = opts.xhtml();
        let mut tags = TagWriter {
            compact: opts.flavor == Flavor::Gfm,
            ..TagWriter::default()
        };
        let mut frontier = Frontier { end: 0, xhtml };
        let mut stage = Stage::<256>::new();
        let mut anchor = false;
        let mut toks = inl.toks.iter().copied();
        while let Some(tok) = toks.next() {
            match tok {
                Tok::Text(a, b) => {
                    if frontier.clean(s, a, b) {
                        stage.put(out, &s[a..b]);
                    } else {
                        stage.flush(out);
                        escape(out, &s[a..b], xhtml);
                    }
                }
                Tok::TextPool(a, b) => {
                    let text = &inl.pool[a..b];
                    if text.len() <= 16 && is_plain_code(text, xhtml) {
                        stage.put(out, text);
                    } else {
                        stage.flush(out);
                        escape(out, text, xhtml);
                    }
                }
                Tok::Code(a, b) => {
                    let text = code_span(&s[a..b]);
                    if text.len() <= 128 && frontier.clean_code(s, a, b) {
                        stage.reserve(out, text.len() + 13);
                        stage.push(b"<code>");
                        stage.push(text);
                        stage.push(b"</code>");
                    } else {
                        stage.flush(out);
                        frontier.write_code(out, s, a, b);
                    }
                }
                Tok::Html(a, b) => {
                    stage.flush(out);
                    write_raw(out, &s[a..b], opts);
                }
                Tok::AutoUri(a, b) => {
                    stage.flush(out);
                    write_auto(out, &s[a..b], AutoKind::Uri, opts, anchor);
                }
                Tok::AutoUriPool(a, b) => {
                    stage.flush(out);
                    write_auto(out, &inl.pool[a..b], AutoKind::Uri, opts, anchor);
                }
                Tok::AutoEmail(a, b) => {
                    stage.flush(out);
                    write_auto(out, &s[a..b], AutoKind::Email, opts, anchor);
                }
                Tok::AutoAddress(a, b) => {
                    stage.flush(out);
                    write_auto(out, &s[a..b], AutoKind::Address, opts, anchor);
                }
                Tok::AutoWww(a, b) => {
                    stage.flush(out);
                    write_auto(out, &s[a..b], AutoKind::Www, opts, anchor);
                }
                Tok::Open(slot) => {
                    let link = &inl.links[slot];
                    if link.image {
                        stage.flush(out);
                        self.image(out, s, inl, slot, &mut toks);
                        continue;
                    }
                    tags.floor = tags.depth;
                    anchor = opts.trust_urls() || link.target.safe;
                    if !anchor {
                        continue;
                    }
                    let dest = inl.dest(s, &link.target);
                    let verbatim = || {
                        link.target.verbatim
                            || if xhtml {
                                url::find_unsafe(dest, 0) == dest.len()
                            } else {
                                find_escape(dest, 0, false) == dest.len()
                            }
                    };
                    if link.target.title.is_none() && dest.len() <= 192 && verbatim() {
                        stage.reserve(out, dest.len() + 11);
                        stage.push(b"<a href=\"");
                        stage.push(dest);
                        stage.push(b"\">");
                    } else {
                        stage.flush(out);
                        out.extend_from_slice(b"<a href=\"");
                        write_url(out, dest, xhtml);
                        out.push(b'"');
                        self.title(out, s, inl, link);
                        out.push(b'>');
                    }
                }
                Tok::Close(_) => {
                    tags.floor = 0;
                    if std::mem::take(&mut anchor) {
                        stage.put(out, b"</a>");
                    }
                }
                Tok::Break { hard: false } => stage.byte(out, b'\n'),
                Tok::Break { hard: true } if xhtml => stage.put(out, b"<br />\n"),
                Tok::Break { hard: true } => stage.put(out, b"<br>\n"),
                Tok::Delim(slot) => {
                    let d = &inl.delims[slot];
                    for tag in inl.closes(d) {
                        stage.put(out, tags.close(tag));
                    }
                    if d.literal > 0 {
                        stage.flush(out);
                        out.resize(out.len() + d.literal, d.ch);
                    }
                    for tag in inl.opens(d) {
                        stage.put(out, tags.open(tag));
                    }
                }
            }
        }
        stage.flush(out);
    }

    fn title(&self, out: &mut Vec<u8>, s: &[u8], inl: &Inline, link: &Link) {
        if let Some(t) = &link.target.title {
            out.extend_from_slice(b" title=\"");
            let bytes = inl.target_bytes(s, link.target.origin);
            escape(out, &bytes[t.clone()], self.opts.xhtml());
            out.push(b'"');
        }
    }

    /// Image descriptions keep their text only.
    fn alt_token(&self, out: &mut Vec<u8>, s: &[u8], inl: &Inline, tok: Tok) {
        let xhtml = self.opts.xhtml();
        match tok {
            Tok::Text(a, b)
            | Tok::AutoUri(a, b)
            | Tok::AutoEmail(a, b)
            | Tok::AutoAddress(a, b)
            | Tok::AutoWww(a, b) => escape(out, &s[a..b], xhtml),
            Tok::TextPool(a, b) | Tok::AutoUriPool(a, b) => escape(out, &inl.pool[a..b], xhtml),
            Tok::Code(a, b) => code_text(out, &s[a..b], xhtml),
            Tok::Html(a, b) if xhtml => escape(out, &s[a..b], xhtml),
            Tok::Html(..) | Tok::Open(_) | Tok::Close(_) => {}
            Tok::Break { .. } => out.push(if xhtml { b' ' } else { b'\n' }),
            Tok::Delim(slot) => {
                let d = &inl.delims[slot];
                out.resize(out.len() + d.literal, d.ch);
            }
        }
    }

    /// Writes ` id="..."` with a slug unique in the document.
    fn heading_id(&mut self, out: &mut Vec<u8>, text: &[u8]) {
        let mark = out.len();
        write_slug(out, text);
        if out.len() == mark {
            return;
        }
        let start = mark + 5;
        let end = out.len() - 1;
        let slug = &out[start..end];
        if self.slugs.is_empty() {
            // The first slug waits outside the map, which most documents then never need.
            if self.first_slug.is_empty() {
                self.first_slug.extend_from_slice(slug);
                return;
            }
            self.slugs.insert(self.first_slug.clone(), 1);
        }
        let mut n = match self.slugs.get(slug) {
            Some(next) => *next,
            None if self.is_generated(slug) => 1,
            None => {
                self.slugs.insert(slug.to_vec(), 1);
                return;
            }
        };
        loop {
            out.truncate(end);
            out.push(b'-');
            push_number(out, n);
            if !self.slugs.contains_key(&out[start..]) {
                break;
            }
            n += 1;
        }
        // Known slugs are counted in place; only a generated one is new to the map.
        match self.slugs.get_mut(&out[start..end]) {
            Some(next) => *next = n + 1,
            None => {
                self.slugs.insert(out[start..end].to_vec(), n + 1);
            }
        }
        out.push(b'"');
    }

    /// Whether `slug` was already handed out as another slug plus a suffix.
    fn is_generated(&self, slug: &[u8]) -> bool {
        let Some(k) = memchr::memrchr(b'-', slug) else {
            return false;
        };
        let digits = &slug[k + 1..];
        if !matches!(digits.first(), Some(b'1'..=b'9')) {
            return false;
        }
        let n: Option<u64> = std::str::from_utf8(digits)
            .ok()
            .and_then(|d| d.parse().ok());
        match (n, self.slugs.get(&slug[..k])) {
            (Some(n), Some(next)) => n < *next,
            (_, _) => false,
        }
    }

    pub fn heading(&mut self, out: &mut Vec<u8>, level: u8, text: &[u8], inl: &mut Inline) {
        let digit = b'0' + level;
        out.extend_from_slice(&[b'<', b'h', digit]);
        if self.opts.heading_ids {
            self.heading_id(out, text);
        }
        out.push(b'>');
        self.inline(out, text, inl);
        out.extend_from_slice(&[b'<', b'/', b'h', digit, b'>', b'\n']);
    }

    pub fn paragraph(&self, out: &mut Vec<u8>, text: &[u8], inl: &mut Inline) {
        out.extend_from_slice(b"<p>");
        self.inline(out, text, inl);
        out.extend_from_slice(b"</p>\n");
    }

    fn code(&mut self, out: &mut Vec<u8>, info: &[u8], text: &[u8]) {
        let xhtml = self.opts.xhtml();
        let word = |s: &[u8]| {
            let st = s.iter().take_while(|b| is_space(**b)).count();
            let len = s[st..].iter().take_while(|b| !is_space(**b)).count();
            st..st + len
        };
        if info.is_empty() {
            out.extend_from_slice(b"<pre><code>");
        } else if info.len() <= 32 && is_plain_cell(info, xhtml) {
            let lang = &info[word(info)];
            if lang.is_empty() {
                out.extend_from_slice(b"<pre><code>");
            } else {
                const OPEN: &[u8; 27] = b"<pre><code class=\"language-";
                let mut head = [0; 64];
                copy32(&mut head, 0, OPEN);
                copy32(&mut head, 27, lang);
                copy32(&mut head, 27 + lang.len(), b"\">");
                out.extend_from_slice(&head[..29 + lang.len()]);
            }
        } else {
            out.extend_from_slice(b"<pre><code");
            self.cell.clear();
            unescape_into(&mut self.cell, info);
            let lang = &self.cell[word(&self.cell)];
            if !lang.is_empty() {
                out.extend_from_slice(b" class=\"language-");
                escape(out, lang, xhtml);
                out.push(b'"');
            }
            out.push(b'>');
        }
        let end = if xhtml {
            text.len()
        } else {
            text.len().saturating_sub(1)
        };
        escape(out, &text[..end], xhtml);
        out.extend_from_slice(b"</code></pre>\n");
    }

    fn cell_open(&self, head: bool, align: Align) -> &'static [u8] {
        let gfm = self.opts.flavor == Flavor::Gfm;
        match (head, align, gfm) {
            (true, Align::None, _) => b"<th>",
            (true, Align::Left, true) => b"<th align=\"left\">",
            (true, Align::Right, true) => b"<th align=\"right\">",
            (true, Align::Center, true) => b"<th align=\"center\">",
            (true, Align::Left, false) => b"<th style=\"text-align: left\">",
            (true, Align::Right, false) => b"<th style=\"text-align: right\">",
            (true, Align::Center, false) => b"<th style=\"text-align: center\">",
            (false, Align::None, _) => b"<td>",
            (false, Align::Left, true) => b"<td align=\"left\">",
            (false, Align::Right, true) => b"<td align=\"right\">",
            (false, Align::Center, true) => b"<td align=\"center\">",
            (false, Align::Left, false) => b"<td style=\"text-align: left\">",
            (false, Align::Right, false) => b"<td style=\"text-align: right\">",
            (false, Align::Center, false) => b"<td style=\"text-align: center\">",
        }
    }

    /// Writes the cell `s[span]`. `next` carries the search results from cell to cell.
    fn cell(
        &mut self,
        out: &mut Vec<u8>,
        s: &[u8],
        span: Span,
        next: &mut Lookahead,
        inl: &mut Inline,
    ) {
        let Span { start, end } = span;
        if next.escape_before(s, start, end) {
            let mut cell = std::mem::take(&mut self.cell);
            cell.clear();
            unescape_pipes(&s[start..end], &mut cell);
            self.inline(out, &cell, inl);
            self.cell = cell;
            return;
        }
        if start == end {
            return;
        }
        let cell = &s[start..end];
        if next.auto_before(s, start, end) {
            return self.inline_with_probe(out, cell, next.auto - start, inl);
        }
        let xhtml = self.opts.xhtml();
        let n = cell.len();
        if n < 32 {
            if is_plain_cell(cell, xhtml) {
                return out.extend_from_slice(cell);
            }
            // One code span or one strong span fills many cells.
            let mut buf = [0; 48];
            if let [b'`', inner @ .., b'`'] = cell
                && !inner.is_empty()
                && is_plain_code(inner, xhtml)
            {
                let text = code_span(inner);
                copy32(&mut buf, 0, b"<code>");
                copy32(&mut buf, 6, text);
                copy32(&mut buf, 6 + text.len(), b"</code>");
                return out.extend_from_slice(&buf[..13 + text.len()]);
            }
            if let [b'*', b'*', inner @ .., b'*', b'*'] = cell
                && let (Some(33..127), Some(33..127)) = (inner.first(), inner.last())
                && is_plain_cell(inner, xhtml)
            {
                copy32(&mut buf, 0, b"<strong>");
                copy32(&mut buf, 8, inner);
                copy32(&mut buf, 8 + inner.len(), b"</strong>");
                return out.extend_from_slice(&buf[..17 + inner.len()]);
            }
        }
        self.inline_with_bare(out, cell, Auto::NONE, inl);
    }

    /// Writes body rows from `start` on while they are plain text, splitting and checking each
    /// in one pass. Returns the offset of the first row that needs the general path.
    fn plain_rows(
        &self,
        out: &mut Vec<u8>,
        s: &[u8],
        start: usize,
        heads: &[Column],
        next: &mut Lookahead,
        padded: &mut usize,
    ) -> usize {
        let xhtml = self.opts.xhtml();
        let opens = |k: usize| self.cell_open(false, heads[k].align);
        let mut stage = Stage::<512>::new();
        let mut at = start;
        while at < s.len() {
            let end = find(s, at, s.len(), b'\n');
            if next.escape_before(s, at, end) || next.auto_before(s, at, end) {
                break;
            }
            let row = &s[at..end];
            let (out_mark, stage_mark) = (out.len(), stage.len());
            let (mut st, mut en) = trim_blanks(row, 0, row.len());
            if st < en && row[st] == b'|' {
                st += 1;
            }
            if en > st && row[en - 1] == b'|' {
                en -= 1;
            }
            stage.put(out, b"<tr>\n");
            let (mut col, mut seg, mut p, mut plain) = (0, st, st, true);
            while en - p >= 32 && col < heads.len() {
                let v = load32(row, p);
                if not_plain_lanes(v, xhtml).any() {
                    plain = false;
                    break;
                }
                let mut m = v.map(|v| v.eq(V16::splat(b'|'))).mask();
                while m != 0 && col < heads.len() {
                    let hit = p + tz(m);
                    m &= m - 1;
                    push_cell(out, &mut stage, opens(col), row, seg, hit);
                    col += 1;
                    seg = hit + 1;
                }
                p += 32;
            }
            while plain && p < en && col < heads.len() {
                if !is_plain_cell_byte(row[p], xhtml) {
                    plain = false;
                    break;
                }
                if row[p] == b'|' {
                    push_cell(out, &mut stage, opens(col), row, seg, p);
                    col += 1;
                    seg = p + 1;
                }
                p += 1;
            }
            if !plain {
                // Take the row back, whether or not the stage was written out meanwhile.
                if out.len() == out_mark {
                    stage.truncate(stage_mark);
                } else {
                    out.truncate(out_mark + stage_mark);
                    stage.truncate(0);
                }
                break;
            }
            if col < heads.len() {
                push_cell(out, &mut stage, opens(col), row, seg, en);
                col += 1;
                for k in col..row_width(heads.len(), col, end + 1, padded) {
                    stage.put(out, opens(k));
                    stage.put(out, b"</td>\n");
                }
            }
            stage.put(out, b"</tr>\n");
            at = end + 1;
        }
        stage.flush(out);
        at
    }

    fn table(
        &mut self,
        out: &mut Vec<u8>,
        s: &[u8],
        body: usize,
        heads: &[Column],
        inl: &mut Inline,
    ) {
        let xhtml = self.opts.xhtml();
        let mut next = Lookahead {
            escape: find(s, 0, s.len(), b'\\'),
            auto: if self.opts.flavor == Flavor::Gfm {
                find_auto(s, 0)
            } else {
                s.len()
            },
        };
        out.extend_from_slice(b"<table>\n<thead>\n<tr>\n");
        for h in heads {
            out.extend_from_slice(self.cell_open(true, h.align));
            self.cell(out, s, h.cell.clone(), &mut next, inl);
            out.extend_from_slice(b"</th>\n");
        }
        out.extend_from_slice(b"</tr>\n</thead>\n");
        if body < s.len() {
            out.extend_from_slice(b"<tbody>\n");
        }
        let mut row = std::mem::take(&mut self.row);
        let mut padded = 0;
        // Rows to go before plain ones are tried again.
        let mut skip = 0;
        let mut at = body;
        while at < s.len() {
            if skip > 0 {
                skip -= 1;
            } else if heads.len() <= 64 {
                let mut p = at;
                p += usize::from(s[p] == b'|');
                p += usize::from(s[p] == b' ');
                if is_plain_cell_byte(s[p], xhtml) {
                    let after = self.plain_rows(out, s, at, heads, &mut next, &mut padded);
                    if after > at {
                        at = after;
                        continue;
                    }
                }
                skip = 256;
            }
            let end = find(s, at, s.len(), b'\n');
            split_row_at(s, at, end, next.escape < end, &mut row);
            let cols = row_width(heads.len(), row.len(), end + 1, &mut padded);
            out.extend_from_slice(b"<tr>\n");
            for (k, h) in heads[..cols].iter().enumerate() {
                out.extend_from_slice(self.cell_open(false, h.align));
                if let Some(span) = row.get(k) {
                    self.cell(out, s, span.clone(), &mut next, inl);
                }
                out.extend_from_slice(b"</td>\n");
            }
            out.extend_from_slice(b"</tr>\n");
            at = end + 1;
        }
        self.row = row;
        if body < s.len() {
            out.extend_from_slice(b"</tbody>\n");
        }
        out.extend_from_slice(b"</table>\n");
    }

    pub fn blocks(&mut self, out: &mut Vec<u8>, b: &Blocks, inl: &mut Inline) {
        let (s, events) = (&b.text[..], &b.events[..]);
        let opts = self.opts;
        let ends_item =
            |i: usize| matches!(events.get(i), Some(Block::EndItem | Block::EndList { .. }));
        for (i, event) in events.iter().enumerate() {
            match event {
                Block::Quote(n) => repeat(out, b"<blockquote>\n", *n),
                Block::EndQuote(n) => repeat(out, b"</blockquote>\n", *n),
                Block::Item {
                    kind,
                    position,
                    task,
                } => {
                    if let Position::First { .. } = position {
                        match kind {
                            List::Bullet => out.extend_from_slice(b"<ul>\n"),
                            List::Ordered(1) => out.extend_from_slice(b"<ol>\n"),
                            List::Ordered(n) => {
                                out.extend_from_slice(format!("<ol start=\"{n}\">\n").as_bytes())
                            }
                        }
                    }
                    out.extend_from_slice(b"<li>");
                    if opts.xhtml()
                        && i + 1 < events.len()
                        && !ends_item(i + 1)
                        && !is_tight_para(events, i + 1)
                    {
                        out.push(b'\n');
                    }
                    out.extend_from_slice(match (task, opts.flavor) {
                        (Task::None, _) => b"",
                        (Task::Checked, Flavor::Gfm) => {
                            b"<input checked=\"\" disabled=\"\" type=\"checkbox\"> "
                        }
                        (Task::Unchecked, Flavor::Gfm) => {
                            b"<input disabled=\"\" type=\"checkbox\"> "
                        }
                        (Task::Checked, _) => b"<input type=\"checkbox\" disabled checked> ",
                        (Task::Unchecked, _) => b"<input type=\"checkbox\" disabled> ",
                    });
                }
                Block::EndItem => out.extend_from_slice(b"</li>\n"),
                Block::EndList { kind, count } => {
                    let tag: &[u8] = match kind {
                        List::Bullet => b"</li>\n</ul>\n",
                        List::Ordered(_) => b"</li>\n</ol>\n",
                    };
                    repeat(out, tag, *count);
                }
                Block::Heading { level, text } => {
                    self.heading(out, *level, &s[text.clone()], inl);
                }
                Block::Rule => {
                    out.extend_from_slice(if opts.xhtml() { b"<hr />\n" } else { b"<hr>\n" })
                }
                Block::Code { info, text } => self.code(out, &s[info.clone()], &s[text.clone()]),
                Block::Raw(text) if opts.unsafe_html => write_raw(out, &s[text.clone()], opts),
                Block::Raw(text) => {
                    out.extend_from_slice(b"<p>");
                    write_raw(out, &s[text.start..text.end - 1], opts);
                    out.extend_from_slice(b"</p>\n");
                }
                Block::Table {
                    text,
                    columns,
                    body,
                } => {
                    let heads = &b.columns[columns.clone()];
                    self.table(out, &s[text.clone()], *body, heads, inl);
                }
                Block::Para { text, .. } if is_tight_para(events, i) => {
                    self.inline(out, &s[text.clone()], inl);
                    if i + 1 < events.len() && !ends_item(i + 1) {
                        out.push(b'\n');
                    }
                }
                Block::Para { text, .. } => self.paragraph(out, &s[text.clone()], inl),
            }
        }
    }
}
