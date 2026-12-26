//! Edits inside arrays and inline tables.
use super::batch::Change;
use super::*;
use crate::cst::{Container, Item, Shape, Trivia, Value};

pub fn set(
    src: &str,
    doc: &Doc,
    value: &Value,
    path: &str,
    segs: &[Seg],
    new: &str,
) -> Result<Change, Refusal> {
    let (items, table) = match &value.shape {
        Shape::Scalar => return conflict(path, "cannot traverse through scalar value"),
        Shape::Array(items) => {
            let i = element(&segs[0], items.items.len(), path)?;
            return into(src, doc, &items.items[i].value, path, &segs[1..], new);
        }
        Shape::Inline(items) => (&items.items, items),
    };
    if matches!(segs[0], Seg::Index(_)) {
        return conflict(path, "cannot index inline table as an array");
    }
    for item in items {
        match fit(&item.keys, segs) {
            Fit::Same | Fit::Above => {
                let rest = &segs[item.keys.len()..];
                return into(src, doc, &item.value, path, rest, new);
            }
            Fit::Below => {
                let msg = "cannot overwrite dotted sub-table inside an inline table directly";
                return conflict(path, msg);
            }
            Fit::None => {}
        }
    }
    let entry = format!("{} = {new}", dotted(names(segs, path)?));
    let edits = insert(src, value.span.clone(), table, entry, doc.eol);
    Ok(Change::Other(edits))
}

/// Replaces `value`, or what `segs` names inside it.
pub fn into(
    src: &str,
    doc: &Doc,
    value: &Value,
    path: &str,
    segs: &[Seg],
    new: &str,
) -> Result<Change, Refusal> {
    if segs.is_empty() {
        return Ok(Change::Replace(Splice {
            range: value.span.clone(),
            text: new.into(),
        }));
    }
    set(src, doc, value, path, segs, new)
}

/// Adds `entry` at the end of an inline table.
fn insert(
    src: &str,
    span: Range<usize>,
    table: &Container,
    entry: String,
    eol: &str,
) -> Vec<Splice> {
    let s = src.as_bytes();
    let close = span.end - 1;
    let open = indent(s, span.start);
    let Some(last) = table.items.last() else {
        if !table.multiline {
            return splice(span.start + 1..close, format!(" {entry} "));
        }
        let at = line_start(s, close);
        return splice(at..at, format!("{}  {entry},{eol}", &src[open]));
    };
    let value_end = last.value.span.end;
    if !table.multiline {
        return match &last.comma {
            Some(c) => splice(c.end..c.end, format!(" {entry},")),
            None => splice(value_end..value_end, format!(", {entry}")),
        };
    }
    let own = indent(s, last.start);
    let own = own.start..own.end.min(last.start);
    let margin = if own.start == open.start {
        // The last entry shares the line of `{`.
        format!("{}  ", &src[open.clone()])
    } else if own.is_empty() {
        "  ".into()
    } else {
        src[own].into()
    };
    let comma = if last.comma.is_none() { "," } else { "" };
    let mut edits = splice(value_end..value_end, comma);
    let end = |span: &Option<Range<usize>>| span.as_ref().map_or(0, |s| s.end);
    let tail = value_end.max(end(&last.comma)).max(end(&last.comment));
    let at = line_end(s, tail);
    if at > close {
        // `}` shares the line of the last entry: give both the new entry and `}` their own.
        let mut from = close;
        while from > value_end && matches!(s[from - 1], b' ' | b'\t') {
            from -= 1;
        }
        let text = format!("{eol}{margin}{entry},{eol}{}", &src[open]);
        let range = from..close;
        edits.push(Splice { range, text });
    } else {
        let text = format!("{margin}{entry},{eol}");
        let range = at..at;
        edits.push(Splice { range, text });
    }
    edits
}

/// The edits that delete what `segs` names inside `value`.
pub fn del(src: &str, value: &Value, segs: &[Seg]) -> Option<Vec<Splice>> {
    let (table, used, chosen) = match &value.shape {
        Shape::Scalar => return None,
        Shape::Array(c) => (c, 1, vec![try_element(&segs[0], c.items.len())?]),
        Shape::Inline(c) => {
            if matches!(segs[0], Seg::Index(_)) {
                return None;
            }
            let mut below = Vec::new();
            let mut hit = None;
            for (i, item) in c.items.iter().enumerate() {
                match fit(&item.keys, segs) {
                    Fit::None => {}
                    Fit::Below => below.push(i),
                    Fit::Same | Fit::Above => {
                        hit = Some((i, item.keys.len()));
                        break;
                    }
                }
            }
            match hit {
                Some((i, used)) => (c, used, vec![i]),
                None if below.is_empty() => return None,
                None => return Some(remove_entries(src, value.span.clone(), c, &below)),
            }
        }
    };
    let i = chosen[0];
    match &segs[used..] {
        [] => Some(remove(src, value.span.clone(), table, i)),
        rest => del(src, &table.items[i].value, rest),
    }
}

fn has_comment(trivia: &[Trivia]) -> bool {
    trivia.iter().any(|t| matches!(t, Trivia::Comment(_)))
}

fn past(at: usize, span: &Option<Range<usize>>) -> usize {
    span.as_ref().map_or(at, |s| at.max(s.end))
}

/// The end of the value and of a comment behind it on its line.
fn value_tail(item: &Item) -> usize {
    past(item.value.span.end, &item.comment_before_comma)
}

/// The end of everything that belongs to the element.
fn full_tail(item: &Item) -> usize {
    past(past(value_tail(item), &item.comma), &item.comment)
}

/// The value and the comma as two runs, when comments between them have to survive.
fn split_runs(item: &Item) -> Option<[Range<usize>; 2]> {
    let comma = item.comma.as_ref()?;
    let value = item.start..value_tail(item);
    has_comment(&item.before_comma).then(|| [value, comma.start..past(comma.end, &item.comment)])
}

/// Where the container is closed and how far its opening line is indented.
struct Close {
    at: usize,
    indent: usize,
}

/// Widens a deleted run: to its whole lines when it owns them, else over the spaces it would leave
/// behind. Before the closing delimiter only the indentation of the opening line is kept.
fn widen(s: &[u8], run: Range<usize>, close: &Close) -> Range<usize> {
    let start = line_start(s, run.start);
    let content = content_end(s, run.end);
    let owns = blank(s, start, run.start);
    if blank(s, run.end, content) {
        if owns {
            return start..line_end(s, run.end);
        }
        let mut from = run.start;
        while from > start && matches!(s[from - 1], b' ' | b'\t') {
            from -= 1;
        }
        return from..content;
    }
    let end = skip_ws(s, run.end);
    if owns && end == close.at {
        return start + close.indent.min(run.start - start)..end;
    }
    run.start..end
}

/// Deletes element `i`. In a multiline container every other comment stays.
fn remove(src: &str, span: Range<usize>, c: &Container, i: usize) -> Vec<Splice> {
    let s = src.as_bytes();
    let (items, item) = (&c.items, &c.items[i]);
    let alone = items.len() == 1;
    let last = i + 1 == items.len();
    let inner = span.start + 1..span.end - 1;
    let tail = full_tail(item);
    let comma_before = i.checked_sub(1).and_then(|p| items[p].comma.clone());
    if !c.multiline {
        return vec![cut(if alone {
            inner
        } else if last {
            comma_before.map_or(item.start, |c| c.start)..tail
        } else {
            item.start..items[i + 1].start
        })];
    }
    let close = Close {
        at: span.end - 1,
        indent: indent(s, span.start).len(),
    };
    if let Some(runs) = split_runs(item) {
        return runs.map(|r| cut(widen(s, r, &close))).into();
    }
    let comments = [&c.trailing, &item.leading, &item.before_comma];
    if alone && !comments.iter().any(|t| has_comment(t)) {
        return vec![cut(inner)];
    }
    if let Some(comma) = comma_before.filter(|c| last && blank(s, c.end, item.start)) {
        // `1, 2]`: the comma before goes too.
        let owns = blank(s, line_start(s, comma.start), comma.start);
        let run = comma.start..tail;
        return vec![cut(if owns { widen(s, run, &close) } else { run })];
    }
    vec![cut(widen(s, item.start..tail, &close))]
}

/// Deletes several entries of an inline table at once. `chosen` is in order.
pub fn remove_entries(
    src: &str,
    span: Range<usize>,
    c: &Container,
    chosen: &[usize],
) -> Vec<Splice> {
    let s = src.as_bytes();
    let items = &c.items;
    let n = items.len();
    if span.len() < 2 || chosen.iter().any(|i| *i >= n) {
        return Vec::new();
    }
    let inner = span.start + 1..span.end - 1;
    let kept = (0..n).rev().find(|i| chosen.binary_search(i).is_err());
    if !c.multiline {
        let Some(kept) = kept else {
            return vec![cut(inner)];
        };
        let before = chosen.iter().filter(|i| **i < kept);
        let mut edits: Vec<_> = before
            .map(|i| cut(items[*i].start..items[i + 1].start))
            .collect();
        if kept + 1 < n {
            let comma = items[kept].comma.as_ref();
            let from = comma.map_or(items[kept + 1].start, |c| c.start);
            edits.push(cut(from..full_tail(&items[n - 1])));
        }
        return edits;
    }
    let commented = |i: &Item| has_comment(&i.leading) || has_comment(&i.before_comma);
    if kept.is_none() && !has_comment(&c.trailing) && !items.iter().any(commented) {
        return vec![cut(inner)];
    }
    // Runs on one line with only spaces between them are deleted as one.
    let mut runs: Vec<(Range<usize>, bool)> = Vec::new();
    let mut add = |run: Range<usize>, comma_only: bool| {
        if let Some((last, _)) = runs.last_mut()
            && run.start >= last.end
            && blank(s, last.end, run.start)
        {
            last.end = last.end.max(run.end);
            return;
        }
        runs.push((run, comma_only));
    };
    for &i in chosen {
        let item = &items[i];
        if let Some(parts) = split_runs(item) {
            for run in parts {
                add(run, false);
            }
            continue;
        }
        if let Some(kept) = kept.filter(|k| k + 1 == i)
            && let Some(comma) = &items[kept].comma
            && blank(s, comma.end, item.start)
        {
            add(comma.clone(), true);
        }
        add(item.start..full_tail(item), false);
    }
    let close = Close {
        at: span.end - 1,
        indent: indent(s, span.start).len(),
    };
    let widened = runs.into_iter().map(|(run, comma_only)| {
        let owns = blank(s, line_start(s, run.start), run.start);
        if comma_only && !owns {
            run
        } else {
            widen(s, run, &close)
        }
    });
    widened.map(cut).collect()
}
