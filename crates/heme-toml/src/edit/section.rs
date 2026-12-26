//! Edits of entries and whole sections.
use super::batch::Insert;
use super::*;
use crate::cst::{Entry, Line, Section};

fn entries<'d, 'a>(section: &'d Section<'a>) -> impl DoubleEndedIterator<Item = &'d Entry<'a>> {
    section.lines.iter().filter_map(|l| match l {
        Line::Entry(e) => Some(e),
        _ => None,
    })
}

/// Whether the section is, or is inside, the table or array that the path names.
fn is_under(doc: &Doc, section: &Section, segs: &[Seg]) -> bool {
    !section.addr.is_empty() && address(doc, &section.addr, segs, true) == Some(segs.len())
}

pub fn set(src: &str, doc: &Doc, path: &str, segs: &[Seg], new: &str) -> Result<Change, Refusal> {
    // The section that spells the most of the path; the last one of equals.
    let (mut best, mut used) = (0, 0);
    let mut exact = false;
    for (i, section) in doc.sections.iter().enumerate() {
        let Some(n) = address(doc, &section.addr, segs, false) else {
            continue;
        };
        if n == segs.len() {
            exact = true;
            continue;
        }
        if n >= used {
            (best, used) = (i, n);
        }
        let rest = &segs[n..];
        for entry in entries(section) {
            match fit(&entry.keys, rest) {
                Fit::None => {}
                Fit::Same | Fit::Above => {
                    let rest = &rest[entry.keys.len()..];
                    return container::into(src, doc, &entry.value, path, rest, new);
                }
                Fit::Below => {
                    let msg = "is an existing table; set a key inside it or delete it first";
                    return conflict(path, format!("path '{path}' {msg}"));
                }
            }
        }
    }
    if exact {
        let msg = "is an existing table section; set a key inside it or delete it first";
        return conflict(path, format!("path '{path}' {msg}"));
    }
    if doc.sections.iter().any(|s| is_under(doc, s, segs)) {
        let msg = "is an existing table or array of tables; set a key inside it or delete it first";
        return conflict(path, format!("path '{path}' {msg}"));
    }
    for (addr, len) in &doc.arrays {
        if let Some(seg) = address(doc, addr, segs, false).and_then(|n| segs.get(n)) {
            element(seg, *len, path)?;
        }
    }
    let names = names(&segs[used..], path)?;
    let section = &doc.sections[best];
    let (last, parents) = names.split_last().expect("part of the path is left");
    let shares_prefix = |e: &Entry| e.keys.len() > 1 && e.keys[0].name == names[0];
    if parents.is_empty() || entries(section).any(shares_prefix) {
        let insert = add_entry(src, doc, best, dotted(names.iter().copied()), new);
        return Ok(if parents.is_empty() {
            Change::Insert(insert)
        } else {
            Change::Other(vec![insert.splice()])
        });
    }
    let header = section.keys.iter().map(|k| &*k.name);
    let header = dotted(header.chain(parents.iter().copied()));
    let entry = format!("{} = {new}", dotted([*last]));
    let edits = add_section(src, doc, best, &header, &entry);
    Ok(Change::Other(edits))
}

/// Adds a line at the end of section `i`, indented like its last entry.
fn add_entry(src: &str, doc: &Doc, i: usize, keys: String, new: &str) -> Insert {
    let eol = doc.eol;
    let section = &doc.sections[i];
    let unended = |at: usize| at > 0 && src.as_bytes()[at - 1] != b'\n';
    let mut indent = "";
    let mut after = "";
    let (at, open) = if let Some(e) = entries(section).next_back() {
        indent = &src[e.indent.clone()];
        (e.line.end, !e.ended)
    } else if i > 0 {
        (section.header_end, !section.ended)
    } else if let Some(next) = doc.sections.get(1) {
        after = eol;
        (next.span.start, unended(next.span.start))
    } else {
        (src.len(), unended(src.len()))
    };
    let before = if open { eol } else { "" };
    Insert {
        section: i,
        at,
        line: format!("{indent}{keys} = {new}{eol}"),
        key: keys,
        before,
        after,
    }
}

/// Adds a table at the end, or after the array element that it belongs to.
fn add_section(src: &str, doc: &Doc, owner: usize, header: &str, entry: &str) -> Vec<Splice> {
    let eol = doc.eol;
    let addr = &doc.sections[owner].addr;
    let at = if addr.iter().any(|p| p.index.is_some()) {
        let mut inside = doc.sections.iter().rev();
        let last = inside.find(|s| s.addr.starts_with(addr));
        last.map_or(src.len(), |s| s.span.end)
    } else {
        src.len()
    };
    let (before, after) = src.split_at(at);
    let mut text = String::new();
    if at > 0 {
        if !before.ends_with('\n') {
            text.push_str(eol);
        }
        if !before.ends_with("\n\n") && !before.ends_with("\r\n\r\n") {
            text.push_str(eol);
        }
    }
    text.push_str(&format!("[{header}]{eol}{entry}{eol}"));
    if at < src.len() && !after.starts_with('\n') && !after.starts_with("\r\n") {
        text.push_str(eol);
    }
    splice(at..at, text)
}

/// The edits that delete what `segs` names, or `None` when there is nothing.
pub fn del(src: &str, doc: &Doc, segs: &[Seg]) -> Option<Change> {
    let s = src.as_bytes();
    let mut edits = Vec::new();
    for (i, section) in doc.sections.iter().enumerate() {
        let rest = match address(doc, &section.addr, segs, false) {
            Some(n) if n < segs.len() => &segs[n..],
            _ => continue,
        };
        for entry in entries(section) {
            match fit(&entry.keys, rest) {
                Fit::None => {}
                Fit::Same => {
                    return Some(Change::Delete {
                        section: i,
                        range: with_blank(s, entry.line.clone()),
                    });
                }
                Fit::Above => {
                    let rest = &rest[entry.keys.len()..];
                    return container::del(src, &entry.value, rest).map(Change::Other);
                }
                Fit::Below => edits.push(cut(with_blank(s, entry.line.clone()))),
            }
        }
    }
    // Sections at the end of the file also take the blank line above them.
    let mut last = true;
    for section in doc.sections[1..].iter().rev() {
        if !is_under(doc, section, segs) {
            last = false;
            continue;
        }
        let mut range = section.span.clone();
        if last && let Some(start) = blank_line_before(s, range.start) {
            range.start = start;
        }
        edits.push(cut(range));
    }
    (!edits.is_empty()).then_some(Change::Other(edits))
}
