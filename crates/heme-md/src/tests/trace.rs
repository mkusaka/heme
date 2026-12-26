//! Textual traces of event streams, in the notation of pkg/md/md_tests.blood.
use super::kit::*;
use crate::blocks::is_tight_para;

/// Marks a broken invariant. Quoted text escapes line feeds, so it cannot forge the mark.
pub const FAULT: &str = "\n!FAULT:";

pub fn push_quoted(out: &mut Vec<u8>, bytes: &[u8]) {
    if std::str::from_utf8(bytes).is_err() {
        return out.push_str(format!("{FAULT}utf8\n"));
    }
    out.push(b'"');
    for b in bytes {
        match b {
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b => out.push(*b),
        }
    }
    out.push(b'"');
}

pub fn is_valid_span(span: &Span, buf: &[u8]) -> bool {
    span.start <= span.end && span.end <= buf.len()
}

fn push_span_quoted(out: &mut Vec<u8>, span: &Span, buf: &[u8]) {
    if !is_valid_span(span, buf) {
        return out.push_str(format!("{FAULT}span\n"));
    }
    push_quoted(out, span.slice(buf));
}

pub fn record_inlines(text: impl AsRef<[u8]>, inlines: &mut Inlines, out: &mut Vec<u8>) {
    out.push_str("[");
    let mut first = true;
    inlines.parse(text.as_ref(), |event| {
        if !std::mem::take(&mut first) {
            out.push_str(",");
        }
        push_inline(out, event);
    });
    out.push_str("]");
}

fn push_inline(out: &mut Vec<u8>, event: Inline) {
    let tag_name = |tag| match tag {
        Tag::Em => "em",
        Tag::Strong => "strong",
        Tag::Del => "del",
    };
    let target = |out: &mut Vec<u8>, code, dest, title: Option<&[u8]>, safe| {
        out.push_str(format!("{code}({}):", u8::from(safe)));
        push_quoted(out, dest);
        if let Some(title) = title {
            out.push_str("=");
            push_quoted(out, title);
        }
    };
    match event {
        Inline::Text(body) => {
            out.push_str("T:");
            push_quoted(out, body);
        }
        Inline::Code(body) => {
            out.push_str("C:");
            push_quoted(out, body);
        }
        Inline::Html(body) => {
            out.push_str("H:");
            push_quoted(out, body);
        }
        Inline::Autolink { kind, text, safe } => {
            let code = match kind {
                AutoKind::Uri => "u",
                AutoKind::Email => "e",
                AutoKind::Address => "a",
                AutoKind::Www => "w",
            };
            out.push_str(format!("A({code},{}):", u8::from(safe)));
            push_quoted(out, text);
        }
        Inline::Open(tag) => out.push_str(format!("<{}>", tag_name(tag))),
        Inline::Close(tag) => out.push_str(format!("</{}>", tag_name(tag))),
        Inline::Link { dest, title, safe } => target(out, "L", dest, title, safe),
        Inline::EndLink => out.push_str("/L"),
        Inline::Image { dest, title, safe } => target(out, "I", dest, title, safe),
        Inline::EndImage => out.push_str("/I"),
        Inline::Break { hard } => out.push_str(if hard { "BR!" } else { "BR" }),
    }
}

pub fn push_batch_trace(out: &mut Vec<u8>, inlines: &mut Inlines, batch: &Batch) {
    if batch.events.is_empty() {
        return out.push_str(format!("{FAULT}empty-batch\n"));
    }
    out.push_str("BATCH{\n");
    for (i, event) in batch.events.iter().enumerate() {
        match event {
            Block::Quote(depth) => out.push_str(format!("  Q({depth})\n")),
            Block::EndQuote(depth) => out.push_str(format!("  /Q({depth})\n")),
            Block::Item {
                kind,
                position,
                task,
            } => {
                let kind = match kind {
                    List::Bullet => "B".to_owned(),
                    List::Ordered(start) => format!("O({start})"),
                };
                let position = match position {
                    Position::First { tight: true } => "first:tight",
                    Position::First { tight: false } => "first:loose",
                    Position::Next => "next",
                };
                let task = match task {
                    Task::None => "none",
                    Task::Unchecked => "todo",
                    Task::Checked => "done",
                };
                out.push_str(format!("  LI({kind},{position},{task})\n"));
            }
            Block::EndItem => out.push_str("  /LI\n"),
            Block::EndList { kind, count } => {
                let kind = if *kind == List::Bullet { "B" } else { "O" };
                out.push_str(format!("  /L({kind},{count})\n"));
            }
            Block::Heading { level, text } => {
                out.push_str(format!("  H{level}[{}..{}]=", text.start, text.end));
                push_span_quoted(out, text, batch.text);
                out.push_str(" ");
                record_inlines(text.slice(batch.text), inlines, out);
                out.push_str("\n");
            }
            Block::Para { text, .. } => {
                let fit = if is_tight_para(batch.events, i) {
                    "tight"
                } else {
                    "loose"
                };
                out.push_str(format!("  P({fit})[{}..{}]=", text.start, text.end));
                push_span_quoted(out, text, batch.text);
                out.push_str(" ");
                record_inlines(text.slice(batch.text), inlines, out);
                out.push_str("\n");
            }
            Block::Rule => out.push_str("  HR\n"),
            Block::Code { info, text } => {
                let at = format!("{}..{}|{}..{}", info.start, info.end, text.start, text.end);
                out.push_str(format!("  CODE[{at}]="));
                push_span_quoted(out, info, batch.text);
                out.push_str(":");
                push_span_quoted(out, text, batch.text);
                out.push_str("\n");
            }
            Block::Raw(text) => {
                out.push_str(format!("  RAW[{}..{}]=", text.start, text.end));
                push_span_quoted(out, text, batch.text);
                out.push_str("\n");
            }
            Block::Table {
                text,
                columns,
                body,
            } => {
                if !is_valid_span(text, batch.text) {
                    out.push_str(format!("{FAULT}table-span\n"));
                    continue;
                }
                let table = text.slice(batch.text);
                if std::str::from_utf8(table).is_err() {
                    out.push_str(format!("{FAULT}table-utf8\n"));
                }
                let Some(heads) = batch.columns.get(columns.clone()) else {
                    out.push_str(format!("{FAULT}table-layout\n"));
                    continue;
                };
                if *body > table.len() {
                    out.push_str(format!("{FAULT}table-layout\n"));
                    continue;
                }
                out.push_str("  TBL[");
                for (k, col) in heads.iter().enumerate() {
                    if k > 0 {
                        out.push_str(",");
                    }
                    out.push_str(match col.align {
                        Align::None => "n:",
                        Align::Left => "l:",
                        Align::Right => "r:",
                        Align::Center => "c:",
                    });
                    push_span_quoted(out, &col.cell, table);
                }
                out.push_str("]");
                let mut cells = vec![];
                for row in table[*body..].split_inclusive(|b| *b == b'\n') {
                    let row = row.strip_suffix(b"\n").unwrap_or(row);
                    crate::blocks::split_row(row, &mut cells);
                    out.push_str(" ROW(");
                    for (k, cell) in cells.iter().enumerate() {
                        if k > 0 {
                            out.push_str(",");
                        }
                        push_span_quoted(out, cell, row);
                    }
                    out.push_str(")");
                }
                out.push_str("\n");
            }
        }
    }
    out.push_str("}\n");
}

pub fn trace_reused_stream(
    stream: &mut EventStream,
    src: impl AsRef<[u8]>,
    chunk: usize,
) -> String {
    let mut out = vec![];
    for part in src.as_ref().chunks(chunk) {
        stream.feed(part, |batch, inlines| {
            push_batch_trace(&mut out, inlines, &batch);
        });
    }
    stream.finish(|batch, inlines| {
        push_batch_trace(&mut out, inlines, &batch);
    });
    stream.finish(|_, _| {
        out.push_str(format!("{FAULT}extra-finish\n"));
    });
    out.to_str_lossy()
}

pub fn stream_events_trace(src: impl AsRef<[u8]>, flavor: Flavor, chunk: usize) -> String {
    let trace = trace_reused_stream(&mut EventStream::new(flavor), src, chunk);
    assert!(!trace.contains(FAULT));
    trace
}

fn push_checked_range(out: &mut Vec<u8>, span: Span, limit: usize) {
    if span.start > span.end || span.end > limit {
        out.push_str(format!("{FAULT}src-span\n"));
    } else {
        out.push_str(format!("{}..{}", span.start, span.end));
    }
}

pub fn push_source_batch_trace(out: &mut Vec<u8>, batch: &Batch, raw: &[u8]) {
    if batch.sources.len() != batch.events.len() {
        return out.push_str(format!("{FAULT}sources-len\n"));
    }
    let mapped = |out: &mut Vec<u8>, name: &str, text: &Span| {
        out.push_str(name);
        out.push_str("[");
        push_checked_range(out, batch.source_span(text.clone()), raw.len());
    };
    out.push_str("B{");
    for (i, (event, source)) in batch.events.iter().zip(batch.sources).enumerate() {
        out.push_str(format!("{i}@"));
        push_checked_range(out, source.clone(), raw.len());
        out.push_str(":");
        match event {
            Block::Quote(depth) => out.push_str(format!("Q({depth})")),
            Block::EndQuote(depth) => out.push_str(format!("/Q({depth})")),
            Block::Item { .. } => out.push_str("LI"),
            Block::EndItem => out.push_str("/LI"),
            Block::EndList { count, .. } => out.push_str(format!("/L({count})")),
            Block::Rule => out.push_str("HR"),
            Block::Heading { level, text } => {
                mapped(out, &format!("H{level}"), text);
                out.push_str("]");
            }
            Block::Para { text, .. } => {
                mapped(out, "P", text);
                out.push_str("]");
            }
            Block::Code { info, text } => {
                mapped(out, "C", info);
                out.push_str("|");
                push_checked_range(out, batch.source_span(text.clone()), raw.len());
                out.push_str("]");
            }
            Block::Raw(text) => {
                mapped(out, "R", text);
                out.push_str("]");
            }
            Block::Table { text, columns, .. } => {
                mapped(out, "T", text);
                for col in &batch.columns[columns.clone()] {
                    let cell = text.start + col.cell.start..text.start + col.cell.end;
                    out.push_str(",");
                    push_checked_range(out, batch.source_span(cell), raw.len());
                }
                out.push_str("]");
            }
        }
        out.push_str(";");
    }
    out.push_str("}");
}

pub fn source_trace(src: impl AsRef<[u8]>, flavor: Flavor, chunk: usize) -> String {
    let raw = src.as_ref();
    let mut out = vec![];
    let mut stream = EventStream::new(flavor);
    for part in raw.chunks(chunk) {
        stream.feed(part, |batch, _| {
            push_source_batch_trace(&mut out, &batch, raw);
        });
    }
    stream.finish(|batch, _| {
        push_source_batch_trace(&mut out, &batch, raw);
    });
    let trace = out.to_str_lossy();
    assert!(!trace.contains(FAULT));
    trace
}

/// Renders a document whose definitions were indexed before the first byte was written.
pub fn render_indexed(src: impl AsRef<[u8]>, mut r: Renderer) -> String {
    let src = src.as_ref();
    let mut out = Out::new(src.len() + 64);
    let point = begin_index(&mut r);
    r.feed(src, &mut out);
    assert!(out.view_of().is_empty());
    rewind(&mut r, point);
    r.feed(src, &mut out);
    r.finish_into(&mut out);
    out.finish()
}
