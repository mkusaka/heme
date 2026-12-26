//! HTML output: the document flavor writes compact HTML5 with heading ids, the CommonMark and
//! GFM flavors follow the reference serializers.
use crate::autolink::{Auto, AutoKind};
use crate::blocks::*;
use crate::bytes::*;
use crate::inline::*;
use crate::raw;
use crate::reference::unescape_into;
use crate::{Flavor, url};
use std::collections::HashMap;

/// Settings of one document.
#[derive(Clone, Copy)]
pub struct Options {
    pub flavor: Flavor,
    pub unsafe_html: bool,
}

impl Options {
    /// CommonMark and GFM share the XHTML-style serialization.
    fn xhtml(self) -> bool {
        self.flavor != Flavor::Document
    }

    fn trust_urls(self) -> bool {
        self.unsafe_html && self.xhtml()
    }
}

fn escape(out: &mut Vec<u8>, s: &[u8], xhtml: bool) {
    let mut st = 0;
    loop {
        let i = find_escape(s, st, xhtml);
        out.extend_from_slice(&s[st..i]);
        let Some(b) = s.get(i) else { return };
        out.extend_from_slice(match b {
            b'<' => b"&lt;",
            b'>' => b"&gt;",
            b'&' => b"&amp;",
            b'"' => b"&quot;",
            0 => "\u{fffd}".as_bytes(),
            _ => b"&#39;",
        });
        st = i + 1;
    }
}

fn repeat(out: &mut Vec<u8>, tag: &[u8], n: usize) {
    for _ in 0..n {
        out.extend_from_slice(tag);
    }
}

fn code_text(out: &mut Vec<u8>, raw: &[u8], xhtml: bool) {
    for (i, line) in code_span(raw).split(|b| *b == b'\n').enumerate() {
        if i > 0 {
            out.push(b' ');
        }
        escape(out, line, xhtml);
    }
}

fn write_code(out: &mut Vec<u8>, raw: &[u8], xhtml: bool) {
    out.extend_from_slice(b"<code>");
    code_text(out, raw, xhtml);
    out.extend_from_slice(b"</code>");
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

/// Tracks open emphasis tags. GitHub drops a `<strong>` directly inside another one; a link
/// starts a new scope at `floor`.
#[derive(Default)]
struct TagWriter {
    open: Vec<Tag>,
    floor: usize,
    /// Whether redundant `<strong>` tags are dropped.
    compact: bool,
}

impl TagWriter {
    fn redundant(&self, tag: Tag) -> bool {
        self.compact
            && tag == Tag::Strong
            && self.open.len() > self.floor
            && self.open.last() == Some(&Tag::Strong)
    }

    fn open(&mut self, out: &mut Vec<u8>, tag: Tag) {
        if !self.redundant(tag) {
            out.extend_from_slice(match tag {
                Tag::Em => b"<em>",
                Tag::Strong => b"<strong>",
                Tag::Del => b"<del>",
            });
        }
        self.open.push(tag);
    }

    fn close(&mut self, out: &mut Vec<u8>, tag: Tag) {
        self.open.pop();
        if !self.redundant(tag) {
            out.extend_from_slice(match tag {
                Tag::Em => b"</em>",
                Tag::Strong => b"</strong>",
                Tag::Del => b"</del>",
            });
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
    let mut st = from;
    let mut i = first;
    while i < s.len() {
        let n = run_len(s, i, marker);
        if n == 0 || n > 2 {
            return false;
        }
        let tag = if n == 2 { Tag::Strong } else { Tag::Em };
        match run_flanks(s, i, n) {
            (true, false) => {
                out.extend_from_slice(&s[st..i]);
                tags.open(out, tag);
                st = i + n;
            }
            (false, true) if tags.open.last() == Some(&tag) => {
                out.extend_from_slice(&s[st..i]);
                tags.close(out, tag);
                st = i + n;
            }
            (false, false) => {}
            _ => return false,
        }
        i = find_special(s, i + n, s.len());
    }
    out.extend_from_slice(&s[st..]);
    tags.open.is_empty()
}

pub struct Html {
    opts: Options,
    /// Next suffix for each distinct heading slug.
    slugs: HashMap<Vec<u8>, u64>,
    cell: Vec<u8>,
    row: Vec<Span>,
}

impl Html {
    pub fn new(opts: Options) -> Self {
        Html {
            opts,
            slugs: HashMap::new(),
            cell: vec![],
            row: vec![],
        }
    }

    /// Plain text and code spans are written directly; the first structural byte hands the rest
    /// to the full parser.
    pub fn inline(&self, out: &mut Vec<u8>, s: &[u8], inl: &mut Inline) {
        let xhtml = self.opts.xhtml();
        if is_plain_html(s, xhtml, self.opts.flavor == Flavor::Gfm) {
            return out.extend_from_slice(s);
        }
        let bare = inl.first_bare(s);
        let stop = bare.map_or(s.len(), |a| a.st);
        let (mut st, mut i) = (0, 0);
        loop {
            let hit = find_special(s, i, stop);
            if hit == s.len() {
                return escape(out, &s[st..], xhtml);
            }
            if hit < stop {
                if s[hit] == b'\n' && (hit == st || !is_wide_space(s[hit - 1])) {
                    i = hit + 1;
                    continue;
                }
                if s[hit] == b'`' {
                    let n = run_len(s, hit, b'`');
                    if let Some(end) = find_tick_run(s, hit + n, n)
                        && end + n <= stop
                    {
                        escape(out, &s[st..hit], xhtml);
                        write_code(out, &s[hit + n..end], xhtml);
                        st = end + n;
                        i = st;
                        continue;
                    }
                }
            }
            let mut tags = TagWriter {
                compact: self.opts.flavor == Flavor::Gfm,
                ..TagWriter::default()
            };
            if stop == s.len() && matches!(s[hit], b'*' | b'_') {
                let mark = out.len();
                if simple_emphasis(out, s, st, hit, xhtml, &mut tags) {
                    return;
                }
                out.truncate(mark);
                tags.open.clear();
            }
            inl.parse_rest(s, st, hit, bare);
            return self.tokens(out, s, inl, tags);
        }
    }

    fn tokens(&self, out: &mut Vec<u8>, s: &[u8], inl: &Inline, mut tags: TagWriter) {
        let opts = self.opts;
        let xhtml = opts.xhtml();
        let mut anchor = false;
        let mut toks = inl.toks.iter().copied();
        while let Some(tok) = toks.next() {
            match tok {
                Tok::Text(a, b) => escape(out, &s[a..b], xhtml),
                Tok::TextPool(a, b) => escape(out, &inl.pool[a..b], xhtml),
                Tok::Code(a, b) => write_code(out, &s[a..b], xhtml),
                Tok::Html(a, b) => write_raw(out, &s[a..b], opts),
                Tok::Auto(Auto { kind, st, en }) => write_auto(out, &s[st..en], kind, opts, anchor),
                Tok::AutoPool(a, b) => {
                    write_auto(out, &inl.pool[a..b], AutoKind::Uri, opts, anchor)
                }
                Tok::Open(slot) => {
                    let link = &inl.links[slot];
                    let allowed = opts.trust_urls() || link.target.safe;
                    if link.image {
                        if allowed {
                            out.extend_from_slice(b"<img src=\"");
                            write_url(out, inl.dest(s, &link.target), xhtml);
                            out.extend_from_slice(b"\" alt=\"");
                        }
                        for t in toks.by_ref() {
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
                    } else {
                        tags.floor = tags.open.len();
                        anchor = allowed;
                        if anchor {
                            out.extend_from_slice(b"<a href=\"");
                            write_url(out, inl.dest(s, &link.target), xhtml);
                            out.push(b'"');
                            self.title(out, s, inl, link);
                            out.push(b'>');
                        }
                    }
                }
                Tok::Close(_) => {
                    tags.floor = 0;
                    if std::mem::take(&mut anchor) {
                        out.extend_from_slice(b"</a>");
                    }
                }
                Tok::Break { hard } => out.extend_from_slice(match (hard, xhtml) {
                    (false, _) => b"\n",
                    (true, true) => b"<br />\n",
                    (true, false) => b"<br>\n",
                }),
                Tok::Delim(slot) => {
                    let d = &inl.delims[slot];
                    for tag in inl.closes(d) {
                        tags.close(out, tag);
                    }
                    out.resize(out.len() + d.literal, d.ch);
                    for tag in inl.opens(d) {
                        tags.open(out, tag);
                    }
                }
            }
        }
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
            Tok::Text(a, b) | Tok::Auto(Auto { st: a, en: b, .. }) => escape(out, &s[a..b], xhtml),
            Tok::TextPool(a, b) | Tok::AutoPool(a, b) => escape(out, &inl.pool[a..b], xhtml),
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
        let mut slug = Vec::with_capacity(text.len());
        let mut dash = true;
        for b in text {
            match b {
                b'a'..=b'z' | b'0'..=b'9' | b'_' | b'A'..=b'Z' => {
                    slug.push(b.to_ascii_lowercase());
                    dash = false;
                }
                b' ' | b'-' | b'\t' | b'\n' if !dash => {
                    slug.push(b'-');
                    dash = true;
                }
                _ => {}
            }
        }
        if slug.last() == Some(&b'-') {
            slug.pop();
        }
        if slug.is_empty() {
            return;
        }
        let mut id = slug.clone();
        let mut n = match self.slugs.get(&slug) {
            Some(next) => *next,
            None if self.is_generated(&slug) => 1,
            None => 0,
        };
        if n > 0 {
            loop {
                id.truncate(slug.len());
                id.extend_from_slice(format!("-{n}").as_bytes());
                if !self.slugs.contains_key(&id) {
                    break;
                }
                n += 1;
            }
        }
        self.slugs.insert(slug, n + 1);
        out.extend_from_slice(b" id=\"");
        out.extend_from_slice(&id);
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
        if self.opts.flavor == Flavor::Document {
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
        out.extend_from_slice(b"<pre><code");
        if !info.is_empty() {
            self.cell.clear();
            unescape_into(&mut self.cell, info);
            if let Some(lang) = self
                .cell
                .split(|b| is_space(*b))
                .find(|word| !word.is_empty())
            {
                out.extend_from_slice(b" class=\"language-");
                escape(out, lang, xhtml);
                out.push(b'"');
            }
        }
        out.push(b'>');
        let end = if xhtml {
            text.len()
        } else {
            text.len().saturating_sub(1)
        };
        escape(out, &text[..end], xhtml);
        out.extend_from_slice(b"</code></pre>\n");
    }

    fn cell(&mut self, out: &mut Vec<u8>, tag: u8, align: Align, text: &[u8], inl: &mut Inline) {
        if align == Align::None {
            out.extend_from_slice(&[b'<', b't', tag, b'>']);
        } else {
            self.open_aligned_cell(out, tag, align);
        }
        if memchr::memchr(b'\\', text).is_some() {
            let mut cell = std::mem::take(&mut self.cell);
            cell.clear();
            unescape_pipes(text, &mut cell);
            self.inline(out, &cell, inl);
            self.cell = cell;
        } else {
            self.inline(out, text, inl);
        }
        out.extend_from_slice(&[b'<', b'/', b't', tag, b'>', b'\n']);
    }

    fn open_aligned_cell(&self, out: &mut Vec<u8>, tag: u8, align: Align) {
        let side = match align {
            Align::None => "",
            Align::Left => "left",
            Align::Right => "right",
            Align::Center => "center",
        };
        out.extend_from_slice(&[b'<', b't', tag]);
        out.extend_from_slice(if self.opts.flavor == Flavor::Gfm {
            b" align=\""
        } else {
            b" style=\"text-align: "
        });
        out.extend_from_slice(side.as_bytes());
        out.extend_from_slice(b"\">");
    }

    fn table(
        &mut self,
        out: &mut Vec<u8>,
        s: &[u8],
        body: usize,
        heads: &[Column],
        inl: &mut Inline,
    ) {
        out.extend_from_slice(b"<table>\n<thead>\n<tr>\n");
        for h in heads {
            self.cell(out, b'h', h.align, &s[h.cell.clone()], inl);
        }
        out.extend_from_slice(b"</tr>\n</thead>\n");
        if body < s.len() {
            out.extend_from_slice(b"<tbody>\n");
        }
        let mut row = std::mem::take(&mut self.row);
        let mut padded = 0;
        let mut at = body;
        while at < s.len() {
            let end = find(s, at, s.len(), b'\n');
            let line = &s[at..end];
            at = end + 1;
            split_row(line, &mut row);
            let cols = row_width(heads.len(), row.len(), at, &mut padded);
            out.extend_from_slice(b"<tr>\n");
            for (k, h) in heads[..cols].iter().enumerate() {
                let text = row.get(k).map_or(&b""[..], |c| &line[c.clone()]);
                self.cell(out, b'd', h.align, text, inl);
            }
            out.extend_from_slice(b"</tr>\n");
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
