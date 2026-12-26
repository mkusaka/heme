//! The document loop, headers and assignments (`parse/core/document.blood`).
use super::fast::{kept_scalar, scan, scan_exact};
use super::flat::{Keys, Leaf, MAX_KEYS, Pause, Repeat, bare_assignment, line_end, skip_blank};
use super::flat::{run_json, run_keep, run_seek, run_skip};
use super::tree::{Doc, Focus, Key, Prefix, ROOT, Seek, Selected, write_key};
use super::value::{comment, select_closed, value};
use super::{MAX_DEPTH, Mode, Outcome, Source};
use crate::json;
use crate::lex;
use crate::text::{bare_end, fault, is_bare, skip_ws};

/// What the flat loops do with the statements of the current table.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Flat {
    Off,
    Skip,
    /// Writes to the body of the table.
    Body,
    /// Writes the elements of the only array of tables straight to the output.
    Stream,
    /// Looks for one key in the last element of an array of tables.
    Leaf,
    Keep,
}

/// The current table while the flat loops run. Its keys and text go to `Doc` afterwards.
struct Active {
    flat: Flat,
    keys: Keys,
    count: usize,
    repeat: Repeat,
    /// The text of the table, and where it starts when it is in the shared pool.
    body: Vec<u8>,
    body_start: Option<usize>,
    /// Whether to try whole runs of statements before single ones.
    runs: bool,
    found: Option<(usize, usize)>,
}

impl Active {
    fn begin(&mut self, doc: &mut Doc, flat: Flat) {
        self.flat = flat;
        self.count = 0;
        self.runs = true;
        self.found = None;
        if flat == Flat::Body {
            (self.body, self.body_start) = doc.take_body(doc.section);
            if doc.section != ROOT {
                self.grow(doc);
            }
        }
    }

    /// Makes room for the whole document once it is clear that the pool will hold much of it.
    fn grow(&mut self, doc: &mut Doc) {
        if self.body_start.is_some() {
            std::mem::swap(&mut self.body, &mut doc.body_pool);
            doc.reserve_bodies();
            std::mem::swap(&mut self.body, &mut doc.body_pool);
        }
    }

    fn mode(&self, tagged: bool) -> Mode {
        match self.flat {
            Flat::Skip | Flat::Leaf => Mode::Check,
            _ => Mode::json(tagged),
        }
    }
}

/// The output while it is written directly.
struct Stream {
    /// The length of the output before the document.
    before: usize,
    /// Where the text of the elements starts.
    body: usize,
    table: usize,
}

/// Reads the document into `doc`. True when all of it was already written to `out`.
pub fn read<'a, 'p>(
    src: Source<'a>,
    mut doc: Doc<'a, 'p>,
    out: &mut Vec<u8>,
) -> Outcome<(Doc<'a, 'p>, bool)> {
    let s = src.s;
    let tagged = doc.tagged;
    let root = doc.nodes[ROOT].focus;
    let mut stream: Option<Stream> = None;
    let mut may_stream = root == Focus::Json;
    // `[-1].key` of an array at the top is looked up in one loop.
    let leaf_key = match doc.path {
        [_, _, Seek::Key { name, .. }] => name.as_bytes(),
        _ => b"",
    };
    let mut a = Active {
        flat: Flat::Off,
        keys: Keys::new(),
        count: 0,
        repeat: Repeat::default(),
        body: Vec::new(),
        body_start: None,
        runs: true,
        found: None,
    };
    let first = match root {
        Focus::Skip => Flat::Skip,
        Focus::Json => Flat::Body,
        Focus::Keep => Flat::Keep,
        Focus::Seek(_) => Flat::Off,
    };
    a.begin(&mut doc, first);
    let mut at = 0;
    loop {
        let before = at;
        let keys = (&mut a.keys, &mut a.count);
        let depth = doc.header_depth;
        let pause = match a.flat {
            Flat::Skip => run_skip(src, &mut at, depth, keys, &mut a.repeat),
            Flat::Stream if a.runs => {
                run_json(src, &mut at, depth, keys, &mut a.repeat, tagged, out)
            }
            Flat::Body if a.runs => {
                if a.body.len() - a.body_start.unwrap_or(0) >= 4096 {
                    a.grow(&mut doc);
                }
                let keys = (&mut a.keys, &mut a.count);
                run_json(
                    src,
                    &mut at,
                    depth,
                    keys,
                    &mut a.repeat,
                    tagged,
                    &mut a.body,
                )
            }
            Flat::Leaf => {
                let mut leaf = Leaf {
                    key: leaf_key,
                    found: a.found,
                    cleared: false,
                };
                let pause = run_seek(src, &mut at, depth, keys, &mut a.repeat, &mut leaf);
                a.found = leaf.found;
                if leaf.cleared {
                    doc.selected = None;
                }
                pause
            }
            Flat::Keep => {
                let pause = run_keep(src, &mut at, &mut doc, &a.repeat);
                // The loop only starts on an empty table.
                if !matches!(pause, Pause::LineEnd) || doc.len(doc.section) > 0 {
                    a.flat = Flat::Off;
                }
                pause
            }
            _ => Pause::Other,
        };
        match pause {
            Pause::Duplicate => return fault(at, "duplicate key"),
            Pause::LineEnd => {
                at = end_line(s, at)?;
                continue;
            }
            Pause::Other => {}
        }
        at = skip_blank(s, at);
        let Some(&c) = s.get(at) else { break };
        if at == before && c != b'[' {
            a.runs = false;
        }

        // One statement with any value.
        if is_bare(c)
            && !matches!(a.flat, Flat::Off | Flat::Keep)
            && a.count < MAX_KEYS
            && let Some((to, mut i)) = bare_assignment(s, at).or_else(|| missing_value(s, at))
        {
            let mode = a.mode(tagged);
            let wanted = a.flat == Flat::Leaf && s[at..to] == *leaf_key;
            let composite = if wanted {
                let (kind, found) = leaf_value(src, &mut i, &mut doc)?;
                a.found = found;
                kind
            } else {
                let out = match a.flat {
                    Flat::Stream => &mut *out,
                    _ => &mut a.body,
                };
                if mode != Mode::Check {
                    super::tree::write_safe_key(out, a.count > 0, &s[at..to]);
                }
                scan(src, &mut i, depth, mode, out)?
            };
            if a.keys.has(s, a.count, at, to) {
                return fault(at, "duplicate key");
            }
            a.keys.set(a.count, at, to, composite);
            a.count += 1;
            at = end_line(s, i)?;
            continue;
        }

        // The same header once more starts the next object.
        if c == b'['
            && matches!(a.flat, Flat::Body | Flat::Stream)
            && let Some(end) = a.repeat.again(s, at)
        {
            let out = if a.flat == Flat::Stream {
                &mut *out
            } else {
                &mut a.body
            };
            out.extend_from_slice(b"},{");
            a.count = 0;
            a.repeat.count += 1;
            a.runs = true;
            at = end_line(s, end)?;
            continue;
        }

        if c == b'#' {
            at = comment(s, at)?;
            continue;
        }

        // Anything else needs the table in `doc`.
        if a.flat == Flat::Keep {
            a.flat = Flat::Off;
        }
        if a.flat != Flat::Off {
            if let Some(st) = stream.take() {
                doc.reserve_bodies();
                let text = &out[st.body..];
                doc.write_body(st.table, |_, body| body.extend_from_slice(text));
                out.truncate(st.before);
                may_stream = false;
            }
            settle(src, &mut doc, &mut a);
            a.flat = Flat::Off;
        }

        if c != b'[' {
            pair(src, &mut at, &mut doc, false)?;
            at = end_line(s, at)?;
            continue;
        }
        let header = header(src, &mut at, &mut doc)?;
        at = end_line(s, at)?;
        let table = doc.section;
        if !doc.nodes[table].is_fresh() {
            continue;
        }
        let focus = doc.nodes[table].focus;
        a.repeat = Repeat::default();
        // The header of an array element is worth recognizing when it is spelled without quotes
        // and spaces.
        let Some((array, (from, Some(to)))) = header else {
            let flat = match focus {
                Focus::Skip => Flat::Skip,
                Focus::Json => Flat::Body,
                Focus::Keep => Flat::Keep,
                Focus::Seek(_) => Flat::Off,
            };
            a.begin(&mut doc, flat);
            continue;
        };
        let of = doc.arrays[array].focus;
        let single = !s[from..to].contains(&b'.');
        let flat = match focus {
            Focus::Skip => Flat::Skip,
            Focus::Json if of == Focus::Json => Flat::Body,
            Focus::Keep if of == Focus::Keep && root == Focus::Keep => Flat::Keep,
            Focus::Seek(2) if doc.path.len() == 3 && doc.wants_last(of) && single => {
                match doc.path[2] {
                    Seek::Key { .. } => Flat::Leaf,
                    _ => Flat::Off,
                }
            }
            _ => Flat::Off,
        };
        let count = doc.arrays[array].count;
        a.repeat = Repeat {
            from,
            len: to - from,
            array,
            count,
            // The next element may be the last one, so none can be skipped.
            stop: if doc.wants_last(of) {
                Some(count)
            } else {
                doc.wanted_item(of)
            },
        };
        let only = may_stream
            && flat == Flat::Body
            && single
            && doc.arrays.len() == 1
            && doc.arrays[0].items.len() == 1
            && doc.open_count(ROOT) == 1
            && doc.body_of(table).is_empty();
        if only {
            // Nothing before this array is left open, so the rest can be written as it comes.
            let before = out.len();
            let members = doc.body_of(ROOT);
            out.reserve((s.len() - at) * if tagged { 3 } else { 1 } + members.len() + 64);
            out.push(b'{');
            out.extend_from_slice(members);
            out.extend_from_slice(b"[{");
            let body = out.len();
            stream = Some(Stream {
                before,
                body,
                table,
            });
            a.begin(&mut doc, Flat::Stream);
        } else {
            a.begin(&mut doc, flat);
        }
    }
    let streamed = stream.is_some();
    if streamed {
        out.extend_from_slice(b"}]}");
    } else if !matches!(a.flat, Flat::Off | Flat::Keep) {
        // Nothing can repeat these keys any more.
        a.count = 0;
        settle(src, &mut doc, &mut a);
    }
    Ok((doc, streamed))
}

/// `key =` at the end of the document, which the value scanners report.
fn missing_value(s: &[u8], at: usize) -> Option<(usize, usize)> {
    let end = bare_end(s, at);
    let equals = skip_ws(s, end);
    (s.get(equals) == Some(&b'=')).then(|| (end, skip_ws(s, equals + 1)))
}

fn end_line(s: &[u8], at: usize) -> Outcome<usize> {
    if s.get(at) == Some(&b'\n') {
        return Ok(at + 1);
    }
    if let Some(next) = line_end(s, at) {
        return Ok(next);
    }
    let mut at = skip_ws(s, at);
    if s.get(at) == Some(&b'#') {
        at = comment(s, at)?;
    }
    fault(at, "expected a newline after the statement")
}

/// Moves what the flat loops collected to the current table.
fn settle<'a>(src: Source<'a>, doc: &mut Doc<'a, '_>, a: &mut Active) {
    let table = doc.section;
    if a.repeat.len > 0 {
        doc.arrays[a.repeat.array].count = a.repeat.count;
    }
    if a.flat == Flat::Body {
        doc.put_body(table, std::mem::take(&mut a.body), a.body_start.take());
    }
    if let Some((from, to)) = a.found.take() {
        if doc.hit == Focus::Json {
            doc.selected_json.clear();
            json::quoted(&mut doc.selected_json, &src.s[from..to], doc.tagged);
            doc.selected = Some(Selected::Json);
        } else {
            // The leaf is noted as a place; as a value it is parsed now.
            let mut at = from;
            if let Ok(v) = value(src, &mut at, true, 0) {
                doc.selected = Some(Selected::Closed(v));
            }
        }
    }
    doc.add_flat(src.s, table, &a.keys, a.count);
    a.count = 0;
}

/// Reads the value that the path leads to in an element of an array of tables. Returns whether it
/// is composite, and its place when it is a plain string.
fn leaf_value<'a>(
    src: Source<'a>,
    at: &mut usize,
    doc: &mut Doc<'a, '_>,
) -> Outcome<(bool, Option<(usize, usize)>)> {
    let from = *at;
    if src.s.get(from) == Some(&b'"') {
        let end = lex::plain_basic_end(src.s, from);
        if end > 0 {
            *at = end;
            return Ok((false, Some((from, end))));
        }
    }
    let depth = doc.header_depth;
    if doc.hit == Focus::Json {
        doc.selected_json.clear();
        let mode = Mode::json(doc.tagged);
        let composite = scan(src, at, depth, mode, &mut doc.selected_json)?;
        doc.selected = Some(Selected::Json);
        return Ok((composite, None));
    }
    let v = value(src, at, true, depth)?;
    let composite = v.is_composite();
    doc.selected = Some(Selected::Closed(v));
    Ok((composite, None))
}

/// One segment of a key, and where it ends.
#[inline]
fn key_at<'a>(src: Source<'a>, at: usize, doc: &mut Doc<'a, '_>) -> Outcome<(Key, usize)> {
    let s = src.s;
    match s.get(at) {
        Some(c) if is_bare(*c) => {
            let end = bare_end(s, at);
            Ok((Key::safe(at, end), end))
        }
        _ => {
            let (text, end) = lex::key(src.text, at, src.spec)?;
            let key = match text {
                std::borrow::Cow::Borrowed(_) if s[at] == b'"' => Key::safe(at + 1, end - 1),
                std::borrow::Cow::Borrowed(_) => Key::slice(at + 1, end - 1),
                text => doc.keep_decoded(text),
            };
            Ok((key, end))
        }
    }
}

/// An element of an array: the number of the array, where the name in the header starts, and
/// where it ends if it is written without quotes and spaces.
type Element = (usize, (usize, Option<usize>));

/// `[a.b]` or `[[a.b]]`: makes its table the current section.
fn header<'a>(src: Source<'a>, at: &mut usize, doc: &mut Doc<'a, '_>) -> Outcome<Option<Element>> {
    let s = src.s;
    let array = s.get(*at + 1) == Some(&b'[');
    let start = *at + 1 + usize::from(array);
    let mut i = start;
    let (mut owner, mut depth) = (ROOT, 0);
    // Neighboring headers often share all but the last segment.
    for prefix in [doc.header, doc.header_parent] {
        if prefix.is_at(s, start) {
            (owner, depth) = (prefix.node, prefix.depth);
            i = start + prefix.len + 1;
            break;
        }
    }
    let mut tight = true;
    // A step into an array leads to another table each time.
    let mut lasting = true;
    loop {
        let from = skip_ws(s, i);
        tight &= from == i && s.get(from).is_some_and(|b| is_bare(*b));
        let (key, end) = key_at(src, from, doc)?;
        i = skip_ws(s, end);
        tight &= i == end;
        if s.get(i) == Some(&b'.') {
            let before = depth;
            owner = doc.step_parent(s, from, owner, key, &mut depth)?;
            lasting &= depth == before + 1;
            i += 1;
            continue;
        }
        if s.get(i) != Some(&b']') {
            return fault(i, "expected ']' to close the table header");
        }
        i += 1;
        if array {
            if s.get(i) != Some(&b']') {
                return fault(i, "expected ']]' to close the array-of-tables header");
            }
            i += 1;
        }
        *at = i;
        let of = doc.finish_header(s, from, owner, depth, key, array)?;
        if !array && lasting && tight {
            let prefix = |len, node, depth| Prefix {
                section: 0,
                from: start,
                len,
                node,
                depth,
            };
            doc.header = prefix(end - start, doc.section, doc.header_depth);
            if from > start {
                doc.header_parent = prefix(from - 1 - start, owner, depth);
            }
        }
        return Ok(of.map(|a| (a, (start, tight.then_some(end)))));
    }
}

/// `a.b = value` in the current section. `exact` leaves out the fast scanners.
pub fn pair<'a>(
    src: Source<'a>,
    at: &mut usize,
    doc: &mut Doc<'a, '_>,
    exact: bool,
) -> Outcome<()> {
    let s = src.s;
    let start = *at;
    let mut i = start;
    let (mut owner, mut depth) = (doc.section, doc.header_depth);
    // The end of the dotted prefix, for the next statement.
    let mut dot = 0;
    let mut tight = true;
    let mut stepped = false;
    if doc.dotted.section == owner && doc.dotted.is_at(s, i) {
        dot = i + doc.dotted.len;
        (owner, depth) = (doc.dotted.node, doc.dotted.depth);
        i = skip_ws(s, dot + 1);
        tight = i == dot + 1;
    }
    loop {
        let from = i;
        tight &= s.get(from).is_some_and(|b| is_bare(*b));
        let (key, end) = key_at(src, from, doc)?;
        i = skip_ws(s, end);
        match s.get(i) {
            Some(b'=') => {
                if stepped && tight && dot > start {
                    doc.dotted = Prefix {
                        section: doc.section,
                        from: start,
                        len: dot - start,
                        node: owner,
                        depth,
                    };
                }
                *at = skip_ws(s, i + 1);
                return assign(src, at, doc, (owner, depth), (from, key), exact);
            }
            Some(b'.') => {}
            _ => return fault(i, "expected '=' after a key"),
        }
        tight &= i == end;
        dot = i;
        depth += 1;
        if depth > MAX_DEPTH || depth - doc.header_depth >= MAX_DEPTH {
            return fault(i, "a key nests deeper than 64 levels");
        }
        owner = doc.step_dotted(s, from, owner, key)?;
        stepped = true;
        i = skip_ws(s, dot + 1);
        tight &= i == dot + 1;
    }
}

/// Reads the value at `at` into the field `key` of `owner`.
fn assign<'a>(
    src: Source<'a>,
    at: &mut usize,
    doc: &mut Doc<'a, '_>,
    (owner, depth): (usize, usize),
    (from, key): (usize, Key),
    exact: bool,
) -> Outcome<()> {
    let s = src.s;
    let scan = if exact { scan_exact } else { scan };
    let parent = doc.nodes[owner].focus;
    let focus = doc.key_focus(parent, s, key);
    let mode = Mode::json(doc.tagged);
    let composite = match (parent, focus) {
        (_, Focus::Skip) => scan(src, at, depth, Mode::Check, &mut Vec::new())?,
        (Focus::Seek(_), Focus::Json) => {
            doc.selected_json.clear();
            let composite = scan(src, at, depth, mode, &mut doc.selected_json)?;
            doc.selected = Some(Selected::Json);
            composite
        }
        (Focus::Seek(_), _) => {
            let step = match focus {
                Focus::Seek(i) => i,
                _ => doc.path.len(),
            };
            let (composite, hit) = select_closed(src, at, depth, &doc.path[step..])?;
            if let Some(v) = hit {
                doc.selected = Some(Selected::Closed(v));
            }
            composite
        }
        (_, Focus::Json) => {
            let first = doc.len(owner) == 0;
            doc.write_body(owner, |doc, body| {
                write_key(body, !first, s, &doc.decoded, key);
                scan(src, at, depth, mode, body)
            })?
        }
        _ => {
            let mut end = *at;
            let simple = if exact {
                None
            } else {
                kept_scalar(s, &mut end, key)
            };
            let field = match simple {
                Some(field) => {
                    *at = end;
                    field
                }
                None => {
                    let v = value(src, at, true, depth)?;
                    doc.field_for(key, v)
                }
            };
            return match doc.find(s, owner, key) {
                Ok(_) => fault(from, "duplicate key"),
                Err(probe) => {
                    doc.push(s, owner, field, probe);
                    Ok(())
                }
            };
        }
    };
    match doc.find(s, owner, key) {
        Ok(_) => fault(from, "duplicate key"),
        Err(probe) => {
            doc.push_sealed(s, owner, key, composite, probe);
            Ok(())
        }
    }
}
