//! Unified diff preview and the JSON summary.
use crate::replace::{Engine, Found};
use heme_regex::Span;
use memchr::{memchr, memchr_iter, memrchr};
use std::io::Write;

const CONTEXT: usize = 2;

/// Start of the line holding `pos`, but never before `min`.
fn line_start(d: &[u8], pos: usize, min: usize) -> usize {
    memrchr(b'\n', &d[min..pos]).map_or(min, |p| min + p + 1)
}

/// End of the line holding `pos`, including its newline.
fn line_end(d: &[u8], pos: usize) -> usize {
    memchr(b'\n', &d[pos..]).map_or(d.len(), |p| pos + p + 1)
}

fn hit_end(d: &[u8], s: Span) -> usize {
    if s.hi > s.lo && d[s.hi - 1] == b'\n' {
        s.hi
    } else {
        line_end(d, s.hi)
    }
}

fn back(d: &[u8], mut pos: usize, min: usize) -> usize {
    for _ in 0..CONTEXT {
        if pos <= min {
            break;
        }
        pos = line_start(d, pos - 1, min);
    }
    pos
}

fn forward(d: &[u8], mut pos: usize) -> usize {
    for _ in 0..CONTEXT {
        if pos >= d.len() {
            break;
        }
        pos = line_end(d, pos);
    }
    pos
}

fn emit(out: &mut Vec<u8>, text: &[u8], prefix: u8) -> u64 {
    let mut n = 0;
    let mut at = 0;
    while at < text.len() {
        let end = line_end(text, at);
        let l = &text[at..end];
        at = end;
        out.push(prefix);
        out.extend_from_slice(l);
        if !l.ends_with(b"\n") {
            out.extend_from_slice(b"\n\\ No newline at end of file\n");
        }
        n += 1;
    }
    n
}

/// The line number in a hunk header; an empty side names the line before it.
fn header_line(base: i64, count: u64) -> i64 {
    if count == 0 {
        (base - 1).max(0)
    } else {
        base.max(1)
    }
}

/// The parts of a diff that are put together before they are written, reused from one input to
/// the next.
#[derive(Default)]
pub struct Parts {
    body: Vec<u8>,
    new: Vec<u8>,
}

/// Appends a unified diff of `d` with two lines of context.
pub fn append_preview(
    out: &mut Vec<u8>,
    label: &[u8],
    d: &[u8],
    found: &Found,
    engine: &Engine,
    parts: &mut Parts,
) {
    let hits = &found.spans;
    if hits.is_empty() {
        return;
    }
    out.extend_from_slice(b"--- ");
    out.extend_from_slice(label);
    out.extend_from_slice(b"\n+++ ");
    out.extend_from_slice(label);
    out.push(b'\n');
    let Parts { body, new } = parts;
    let (mut counted, mut line, mut delta) = (0, 1i64, 0i64);
    let (mut i, mut previous_end) = (0, 0);
    while i < hits.len() {
        let first = line_start(d, hits[i].lo, previous_end);
        let start = back(d, first, previous_end);
        line += memchr_iter(b'\n', &d[counted..start]).count() as i64;
        counted = start;
        body.clear();
        let (mut old_count, mut new_count) = (0, 0);
        let (mut cursor, mut end) = (start, start);
        let mut j = i;
        while j < hits.len() {
            let lo = hits[j].lo;
            let from = if j == i {
                first
            } else if lo > end {
                let l = line_start(d, lo, end);
                if back(d, l, end) > end {
                    break;
                }
                l
            } else {
                line_start(d, lo, cursor)
            };
            if from > cursor {
                let n = emit(body, &d[cursor..from], b' ');
                old_count += n;
                new_count += n;
            }
            let mut to = hit_end(d, hits[j]);
            new.clear();
            let mut pos = from;
            loop {
                while let Some(&s) = hits.get(j) {
                    if s.lo > to && line_start(d, s.lo, to) > to {
                        break;
                    }
                    let after_newline =
                        s.lo == to && s.hi == to && to < d.len() && to > 0 && d[to - 1] == b'\n';
                    if s.hi > to || after_newline {
                        to = to.max(hit_end(d, s));
                    }
                    new.extend_from_slice(&d[pos..s.lo]);
                    engine.push_repl(d, found, j, new);
                    pos = s.hi;
                    j += 1;
                }
                new.extend_from_slice(&d[pos..to]);
                pos = to;
                // A replacement that drops the newline joins the next line into this block.
                if to < d.len() && new.last().is_some_and(|b| *b != b'\n') {
                    to = line_end(d, to);
                } else {
                    break;
                }
            }
            old_count += emit(body, &d[from..to], b'-');
            new_count += emit(body, new, b'+');
            cursor = to;
            end = forward(d, cursor);
        }
        if end > cursor {
            let n = emit(body, &d[cursor..end], b' ');
            old_count += n;
            new_count += n;
        }
        let old_line = header_line(line, old_count);
        let new_line = header_line(line + delta, new_count);
        let _ = writeln!(out, "@@ -{old_line},{old_count} +{new_line},{new_count} @@");
        out.extend_from_slice(body);
        delta += new_count as i64 - old_count as i64;
        previous_end = end;
        i = j;
    }
}

fn json_string(out: &mut Vec<u8>, s: &[u8]) {
    out.push(b'"');
    let mut i = 0;
    while let Some(&b) = s.get(i) {
        // Most bytes are pushed one at a time. A copy of a single byte would be a call of `memcpy`.
        match b {
            b'"' | b'\\' => out.extend_from_slice(&[b'\\', b]),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            8 => out.extend_from_slice(b"\\b"),
            12 => out.extend_from_slice(b"\\f"),
            0..b' ' => {
                let _ = write!(out, "\\u{b:04x}");
            }
            b' '..128 => out.push(b),
            128.. => {
                if let Ok(width) = heme_regex::utf8_step(s, i) {
                    out.extend_from_slice(&s[i..i + width]);
                    i += width;
                    continue;
                }
                out.extend_from_slice(b"\\ufffd");
            }
        }
        i += 1;
    }
    out.push(b'"');
}

pub fn format_json(
    scanned: u64,
    changed: u64,
    replacements: u64,
    preview: Option<&[u8]>,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(preview.map_or(80, |p| p.len() + 96));
    let _ = write!(
        out,
        "{{\"files_scanned\":{scanned},\"files_changed\":{changed},\"replacements\":{replacements}"
    );
    if let Some(p) = preview {
        out.extend_from_slice(b",\"preview\":");
        json_string(&mut out, p);
    }
    out.extend_from_slice(b"}\n");
    out
}
