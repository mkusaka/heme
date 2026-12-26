//! The canonical layout (`fmt.blood`). Comments, key spellings and scalars stay as they are.
mod stream;

use crate::cst::{
    self, Container, Entry, Item, Key, Line, Part, Section, Shape, Span, Trivia, Value,
};
use crate::parse;
use crate::text::{Error, Spec};
use std::cmp::Ordering;
pub use stream::bare_header;

#[derive(Clone, Copy)]
pub struct Style {
    /// Spaces per level.
    pub indent: usize,
    pub sort: bool,
}

struct Printer<'a> {
    src: &'a str,
    style: Style,
    out: String,
}

/// Formats `bytes`.
pub fn format(bytes: &[u8], style: Style, spec: Spec) -> Result<String, Error> {
    let (src, cr) = parse::check(bytes, spec)?;
    if !style.sort
        && !cr
        && let Some(out) = stream::format(bytes, style.indent)
    {
        // SAFETY: the parts are slices of `src` that start and end at ASCII characters.
        let out = unsafe { String::from_utf8_unchecked(out) };
        if out != src {
            parse::check_text(&out, false, spec)?;
        }
        return Ok(out);
    }
    let doc = cst::parse(src, spec);
    let mut p = Printer {
        src,
        style,
        out: String::with_capacity(src.len() + src.len() / 8),
    };
    let mut sections: Vec<&Section> = doc.sections.iter().collect();
    if style.sort {
        sections[1..].sort_by(|a, b| by_address(&a.addr, &b.addr));
    }
    let has_content = |s: &&&Section| {
        // Only the part before the first header can be empty.
        !s.addr.is_empty() || s.lines.iter().any(|l| !matches!(l, Line::Blank))
    };
    for (i, section) in sections.iter().filter(has_content).enumerate() {
        if i > 0 {
            p.out.push('\n');
        }
        p.section(section);
    }
    if p.out != src {
        parse::check(p.out.as_bytes(), spec)?;
    }
    Ok(p.out)
}

fn by_keys(a: &[Key], b: &[Key]) -> Ordering {
    a.iter().map(|k| &k.name).cmp(b.iter().map(|k| &k.name))
}

fn by_address(a: &[Part], b: &[Part]) -> Ordering {
    let order = |p: &Part| p.index.unwrap_or(0);
    let parts = a.iter().zip(b);
    let mut orders = parts.map(|(a, b)| a.key.cmp(&b.key).then(order(a).cmp(&order(b))));
    let first = orders.find(|o| o.is_ne());
    first.unwrap_or(a.len().cmp(&b.len()))
}

/// Whether there is a comment where a single line cannot hold one.
fn has_comment(trivia: &[Trivia]) -> bool {
    trivia.iter().any(|t| matches!(t, Trivia::Comment(_)))
}

impl Printer<'_> {
    fn section(&mut self, section: &Section) {
        for comment in &section.leading {
            self.comment(comment);
            self.out.push('\n');
        }
        if !section.addr.is_empty() {
            let (open, close) = if section.array {
                ("[[", "]]")
            } else {
                ("[", "]")
            };
            self.out.push_str(open);
            self.keys(&section.keys);
            self.out.push_str(close);
            self.end_line(&section.comment);
        }
        if self.style.sort {
            self.sorted(&section.lines);
        } else {
            self.unsorted(&section.lines);
        }
    }

    /// The text of a comment without trailing spaces.
    fn comment(&mut self, span: &Span) {
        let text = &self.src[span.clone()];
        self.out.push_str(text.trim_end_matches([' ', '\t']));
    }

    fn end_line(&mut self, comment: &Option<Span>) {
        if let Some(c) = comment {
            self.out.push(' ');
            self.comment(c);
        }
        self.out.push('\n');
    }

    fn keys(&mut self, keys: &[Key]) {
        for (i, key) in keys.iter().enumerate() {
            if i > 0 {
                self.out.push('.');
            }
            self.out.push_str(&self.src[key.span.clone()]);
        }
    }

    fn entry(&mut self, entry: &Entry) {
        self.keys(&entry.keys);
        self.out.push_str(" = ");
        self.value(&entry.value, 0);
        self.end_line(&entry.comment);
    }

    fn unsorted(&mut self, lines: &[Line]) {
        let text = |l: &Line| !matches!(l, Line::Blank);
        let start = lines.iter().position(text).unwrap_or(lines.len());
        let end = lines.iter().rposition(text).map_or(start, |n| n + 1);
        let mut after_blank = false;
        for line in &lines[start..end] {
            match line {
                Line::Blank => {
                    if !after_blank {
                        self.out.push('\n');
                    }
                }
                Line::Comment { text, .. } => {
                    self.comment(text);
                    self.out.push('\n');
                }
                Line::Entry(e) => self.entry(e),
            }
            after_blank = matches!(line, Line::Blank);
        }
    }

    /// Entries by key, each with the comments right above it. Other comments go to the top when
    /// they stand before the first entry, else to the end.
    fn sorted(&mut self, lines: &[Line]) {
        let mut head: Vec<Vec<&Span>> = Vec::new();
        let mut tail = Vec::new();
        let mut groups: Vec<(Vec<&Span>, &Entry)> = Vec::new();
        let mut pending = Vec::new();
        for line in lines {
            match line {
                Line::Comment { text, .. } => pending.push(text),
                Line::Entry(e) => groups.push((std::mem::take(&mut pending), e)),
                Line::Blank if pending.is_empty() => {}
                Line::Blank if groups.is_empty() => head.push(std::mem::take(&mut pending)),
                Line::Blank => tail.append(&mut pending),
            }
        }
        tail.append(&mut pending);
        groups.sort_by(|a, b| by_keys(&a.1.keys, &b.1.keys));
        let mut blank = "";
        for comments in head {
            self.out.push_str(std::mem::replace(&mut blank, "\n"));
            self.comments(&comments);
        }
        if !groups.is_empty() {
            self.out.push_str(std::mem::replace(&mut blank, "\n"));
        }
        for (comments, entry) in groups {
            self.comments(&comments);
            self.entry(entry);
        }
        if !tail.is_empty() {
            self.out.push_str(blank);
            self.comments(&tail);
        }
    }

    fn comments(&mut self, comments: &[&Span]) {
        for comment in comments {
            self.comment(comment);
            self.out.push('\n');
        }
    }

    fn margin(&mut self, level: usize) {
        let n = level * self.style.indent;
        self.out.extend(std::iter::repeat_n(' ', n));
    }

    fn value(&mut self, value: &Value, level: usize) {
        match &value.shape {
            Shape::Scalar => {
                let text = &self.src[value.span.clone()];
                if text.contains('\r') {
                    self.out.push_str(&text.replace("\r\n", "\n"));
                } else {
                    self.out.push_str(text);
                }
            }
            Shape::Array(c) => {
                if self.array_is_tall(value, c) {
                    self.tall(c, level, "[\n", "]");
                } else {
                    self.flat(c, level, "[", "]");
                }
            }
            Shape::Inline(c) => {
                if table_is_tall(c) {
                    self.tall(c, level, "{\n", "}");
                } else if c.items.is_empty() {
                    self.out.push_str("{}");
                } else {
                    self.flat(c, level, "{ ", " }");
                }
            }
        }
    }

    /// Whether the value takes more than one line once formatted.
    fn is_tall(&self, value: &Value) -> bool {
        let has_newline = || self.src[value.span.clone()].contains('\n');
        match &value.shape {
            Shape::Scalar => has_newline(),
            Shape::Array(c) => self.array_is_tall(value, c),
            Shape::Inline(c) => {
                table_is_tall(c)
                    || (has_newline() && c.items.iter().any(|i| self.is_tall(&i.value)))
            }
        }
    }

    fn array_is_tall(&self, value: &Value, c: &Container) -> bool {
        if c.items.is_empty() {
            return has_comment(&c.trailing);
        }
        // A multiline string can be the only newline.
        c.multiline
            || (self.src[value.span.clone()].contains('\n')
                && c.items.iter().any(|i| self.is_tall(&i.value)))
    }

    fn sorted_items<'i, 'a>(&self, c: &'i Container<'a>) -> Vec<&'i Item<'a>> {
        let mut items: Vec<_> = c.items.iter().collect();
        if self.style.sort {
            // Array elements have no keys, so they keep their order.
            items.sort_by(|a, b| by_keys(&a.keys, &b.keys));
        }
        items
    }

    fn item(&mut self, item: &Item, level: usize) {
        if !item.keys.is_empty() {
            self.keys(&item.keys);
            self.out.push_str(" = ");
        }
        self.value(&item.value, level);
    }

    fn flat(&mut self, c: &Container, level: usize, open: &str, close: &str) {
        self.out.push_str(open);
        for (i, item) in self.sorted_items(c).into_iter().enumerate() {
            if i > 0 {
                self.out.push_str(", ");
            }
            self.item(item, level);
        }
        self.out.push_str(close);
    }

    fn tall(&mut self, c: &Container, level: usize, open: &str, close: &str) {
        self.out.push_str(open);
        for (i, item) in self.sorted_items(c).into_iter().enumerate() {
            // Entries that may move do not keep the blank lines above them.
            let moved = self.style.sort && !item.keys.is_empty();
            self.trivia(&item.leading, level + 1, i > 0 && !moved, false);
            self.margin(level + 1);
            self.item(item, level + 1);
            self.out.push(',');
            // The comment before the comma moves behind it; a second one gets its own line.
            let (first, second) = match &item.comment_before_comma {
                Some(_) => (&item.comment_before_comma, &item.comment),
                None => (&item.comment, &None),
            };
            self.end_line(first);
            self.trivia(&item.before_comma, level + 1, false, true);
            if let Some(c) = second {
                self.margin(level + 1);
                self.comment(c);
                self.out.push('\n');
            }
        }
        self.trivia(&c.trailing, level + 1, !c.items.is_empty(), true);
        self.margin(level);
        self.out.push_str(close);
    }

    /// Comment lines, with runs of blank lines reduced to one.
    fn trivia(&mut self, trivia: &[Trivia], level: usize, blank_first: bool, strip_end: bool) {
        let comment = |t: &Trivia| matches!(t, Trivia::Comment(_));
        let end = match trivia.iter().rposition(comment) {
            _ if !strip_end => trivia.len(),
            Some(n) => n + 1,
            None => 0,
        };
        let mut after_blank = !blank_first;
        for t in &trivia[..end] {
            match t {
                Trivia::Blank => {
                    if !after_blank {
                        self.out.push('\n');
                    }
                }
                Trivia::Comment(c) => {
                    self.margin(level);
                    self.comment(c);
                    self.out.push('\n');
                }
            }
            after_blank = !comment(t);
        }
    }
}

fn table_is_tall(c: &Container) -> bool {
    if c.items.is_empty() {
        has_comment(&c.trailing)
    } else {
        c.multiline
    }
}
