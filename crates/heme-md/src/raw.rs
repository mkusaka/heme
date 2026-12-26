//! Raw HTML: block start and end conditions (CommonMark 4.6), inline tags (6.6) and the GFM tag
//! filter.
use crate::bytes::*;
use memchr::memmem;

/// What a raw HTML block runs up to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RawBlock {
    /// Type 1: any `</pre>`, `</script>`, `</style>` or `</textarea>`.
    EndTag,
    Comment,
    ProcessingInstruction,
    Declaration,
    Cdata,
    /// Types 6 and 7; the block reader ends these at the next blank line.
    Blank,
}

const TYPE1: [&[u8]; 4] = [b"pre", b"script", b"style", b"textarea"];

#[rustfmt::skip]
const TYPE6: [&[u8]; 62] = [
    b"address", b"article", b"aside", b"base", b"basefont", b"blockquote", b"body", b"caption",
    b"center", b"col", b"colgroup", b"dd", b"details", b"dialog", b"dir", b"div", b"dl", b"dt",
    b"fieldset", b"figcaption", b"figure", b"footer", b"form", b"frame", b"frameset", b"h1", b"h2",
    b"h3", b"h4", b"h5", b"h6", b"head", b"header", b"hr", b"html", b"iframe", b"legend", b"li",
    b"link", b"main", b"menu", b"menuitem", b"nav", b"noframes", b"ol", b"optgroup", b"option",
    b"p", b"param", b"search", b"section", b"summary", b"table", b"tbody", b"td", b"tfoot", b"th",
    b"thead", b"title", b"tr", b"track", b"ul",
];

const GFM_FILTERED: [&[u8]; 9] = [
    b"iframe",
    b"noembed",
    b"noframes",
    b"plaintext",
    b"script",
    b"style",
    b"textarea",
    b"title",
    b"xmp",
];

fn named(name: &[u8], set: &[&[u8]]) -> bool {
    name.len() <= 10 && set.iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// Remembers where a search already failed, so that unterminated openers stay linear.
pub struct RawScan {
    comment: usize,
    pi: usize,
    cdata: usize,
    gt: usize,
    dq: usize,
    sq: usize,
}

impl RawScan {
    pub fn new() -> Self {
        let n = usize::MAX;
        RawScan {
            comment: n,
            pi: n,
            cdata: n,
            gt: n,
            dq: n,
            sq: n,
        }
    }
}

fn until(s: &[u8], from: usize, needle: &[u8], miss: &mut usize) -> Option<usize> {
    if from >= *miss || from > s.len() {
        return None;
    }
    let hit = memmem::find(&s[from..], needle);
    if hit.is_none() {
        *miss = from;
    }
    hit.map(|k| from + k + needle.len())
}

fn at(s: &[u8], i: usize, lit: &[u8]) -> bool {
    s.get(i..).is_some_and(|r| r.starts_with(lit))
}

fn name_end(s: &[u8], from: usize) -> usize {
    let n = s[from..]
        .iter()
        .take_while(|b| b.is_ascii_alphanumeric() || **b == b'-')
        .count();
    from + n
}

fn delimiter(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'>' | b'\r' | b'\n')
}

/// Blanks with at most one line ending among them.
pub fn skip_ws(s: &[u8], from: usize) -> usize {
    let mut i = after_blanks(s, from);
    if i == s.len() || (s[i] != b'\r' && s[i] != b'\n') {
        return i;
    }
    if s[i] == b'\r' && s.get(i + 1) == Some(&b'\n') {
        i += 1;
    }
    after_blanks(s, i + 1)
}

fn attr_end(s: &[u8], from: usize, sc: &mut RawScan) -> Option<usize> {
    let first = s[from];
    if !first.is_ascii_alphabetic() && first != b'_' && first != b':' {
        return None;
    }
    let name = from
        + 1
        + s[from + 1..]
            .iter()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'))
            .count();
    let eq = skip_ws(s, name);
    if s.get(eq) != Some(&b'=') {
        return Some(name);
    }
    let value = skip_ws(s, eq + 1);
    match s.get(value)? {
        b'"' => return until(s, value + 1, b"\"", &mut sc.dq),
        b'\'' => return until(s, value + 1, b"'", &mut sc.sq),
        _ => {}
    }
    let n = s[value..]
        .iter()
        .take_while(|b| !delimiter(**b) && !matches!(b, b'"' | b'\'' | b'=' | b'<' | b'`'))
        .count();
    (n > 0).then_some(value + n)
}

fn tag_end(s: &[u8], after_name: usize, closing: bool, sc: &mut RawScan) -> Option<usize> {
    let mut i = after_name;
    loop {
        let k = skip_ws(s, i);
        if *s.get(k)? == b'>' {
            return Some(k + 1);
        }
        if closing {
            return None;
        }
        if at(s, k, b"/>") {
            return Some(k + 2);
        }
        if k == i {
            return None;
        }
        i = attr_end(s, k, sc)?;
    }
}

/// Classifies one deindented line. Type 7 cannot interrupt a paragraph.
pub fn block_start(line: &[u8], interrupt: bool) -> Option<RawBlock> {
    let n = line.len();
    if n < 2 || line[0] != b'<' {
        return None;
    }
    if line[1] == b'!' {
        return if at(line, 2, b"--") {
            Some(RawBlock::Comment)
        } else if at(line, 2, b"[CDATA[") {
            Some(RawBlock::Cdata)
        } else if line.get(2).is_some_and(u8::is_ascii_alphabetic) {
            Some(RawBlock::Declaration)
        } else {
            None
        };
    }
    if line[1] == b'?' {
        return Some(RawBlock::ProcessingInstruction);
    }
    let closing = line[1] == b'/';
    let st = if closing { 2 } else { 1 };
    if !line.get(st)?.is_ascii_alphabetic() {
        return None;
    }
    let end = name_end(line, st);
    let name = &line[st..end];
    let delim = end == n || delimiter(line[end]);
    if !closing && named(name, &TYPE1) {
        return delim.then_some(RawBlock::EndTag);
    }
    if (delim || at(line, end, b"/>")) && named(name, &TYPE6) {
        return Some(RawBlock::Blank);
    }
    if interrupt {
        return None;
    }
    // The complete tag has to stand on the first line.
    let eol = memchr::memchr2(b'\n', b'\r', &line[end..]).map_or(n, |k| end + k);
    let line = &line[..eol];
    let after = tag_end(line, end, closing, &mut RawScan::new())?;
    all_blank(&line[after..]).then_some(RawBlock::Blank)
}

pub fn block_closes(kind: RawBlock, line: &[u8]) -> bool {
    let has = |needle: &[u8]| memmem::find(line, needle).is_some();
    match kind {
        RawBlock::EndTag => has_end_tag(line),
        RawBlock::Comment => has(b"-->"),
        RawBlock::ProcessingInstruction => has(b"?>"),
        RawBlock::Declaration => has(b">"),
        RawBlock::Cdata => has(b"]]>"),
        RawBlock::Blank => false,
    }
}

fn has_end_tag(line: &[u8]) -> bool {
    memmem::find_iter(line, b"</").any(|k| {
        let end = name_end(line, k + 2);
        line.get(end) == Some(&b'>') && named(&line[k + 2..end], &TYPE1)
    })
}

/// End of the inline HTML starting with `<` at `i`.
pub fn inline_end(s: &[u8], i: usize, sc: &mut RawScan) -> Option<usize> {
    let b = *s.get(i + 1)?;
    if b == b'!' {
        if at(s, i + 2, b"--") {
            if at(s, i + 4, b">") {
                return Some(i + 5);
            }
            if at(s, i + 4, b"->") {
                return Some(i + 6);
            }
            return until(s, i + 4, b"-->", &mut sc.comment);
        }
        if at(s, i + 2, b"[CDATA[") {
            return until(s, i + 9, b"]]>", &mut sc.cdata);
        }
        if s.get(i + 2)?.is_ascii_alphabetic() {
            return until(s, i + 3, b">", &mut sc.gt);
        }
        return None;
    }
    if b == b'?' {
        return until(s, i + 2, b"?>", &mut sc.pi);
    }
    let closing = b == b'/';
    let st = if closing { i + 2 } else { i + 1 };
    if !s.get(st)?.is_ascii_alphabetic() {
        return None;
    }
    tag_end(s, name_end(s, st), closing, sc)
}

/// Whether `s` starts with a tag that GFM filters even in trusted HTML.
pub fn gfm_disallowed(s: &[u8]) -> bool {
    if s.len() < 2 || s[0] != b'<' {
        return false;
    }
    let st = if s[1] == b'/' { 2 } else { 1 };
    let end = name_end(s, st);
    s.get(end)
        .is_none_or(|b| delimiter(*b) || matches!(b, 12 | b'/'))
        && named(&s[st..end], &GFM_FILTERED)
}
