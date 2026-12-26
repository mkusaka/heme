//! The table and the JSON document.
use crate::lang::LANGS;
use crate::scan::Counts;
use crate::walk::FileRow;
use std::cmp::Reverse;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Code,
    Files,
    Lines,
    Comments,
    Blanks,
    Bytes,
    Name,
}

impl Sort {
    pub fn parse(s: &str) -> Option<Sort> {
        Some(match s {
            "code" => Sort::Code,
            "files" => Sort::Files,
            "lines" => Sort::Lines,
            "comments" => Sort::Comments,
            "blanks" => Sort::Blanks,
            "bytes" => Sort::Bytes,
            "name" => Sort::Name,
            _ => return None,
        })
    }
    fn key(self, c: &Counts) -> u64 {
        match self {
            Sort::Code => c.code,
            Sort::Files => c.files,
            Sort::Lines => c.lines,
            Sort::Comments => c.comments,
            Sort::Blanks => c.blanks,
            Sort::Bytes => c.bytes,
            Sort::Name => 0,
        }
    }
}

/// A language with its counts, in output order.
pub type LangRow = (usize, Counts);

/// Where the files of each language are in the sorted list, so that no list has to be searched or
/// copied.
struct Buckets {
    /// The files of language `l` are at `starts[l]..starts[l + 1]` in `order`.
    starts: [usize; LANGS.len() + 1],
    order: Vec<usize>,
}

impl Buckets {
    fn new(files: &[FileRow]) -> Buckets {
        let mut starts = [0; LANGS.len() + 1];
        for f in files {
            starts[f.lang + 1] += 1;
        }
        for l in 0..LANGS.len() {
            starts[l + 1] += starts[l];
        }
        let mut next = starts;
        let mut order = vec![0; files.len()];
        for (i, f) in files.iter().enumerate() {
            order[next[f.lang]] = i;
            next[f.lang] += 1;
        }
        Buckets { starts, order }
    }
    fn of<'f>(&self, files: &'f [FileRow], lang: usize) -> impl Iterator<Item = &'f FileRow> {
        let part = &self.order[self.starts[lang]..self.starts[lang + 1]];
        part.iter().map(|i| &files[*i])
    }
}

pub struct Report {
    pub langs: Vec<LangRow>,
    pub total: Counts,
    /// Every file, if they are shown.
    pub files: Vec<FileRow>,
}

pub fn sort_files(files: &mut [FileRow], sort: Sort) {
    files.sort_unstable_by(|a, b| {
        let key = |r: &FileRow| Reverse(sort.key(&r.counts));
        key(a).cmp(&key(b)).then_with(|| a.path.cmp(&b.path))
    });
}

impl Report {
    pub fn new(totals: &[Counts], mut files: Vec<FileRow>, sort: Sort) -> Report {
        let mut total = Counts::default();
        let mut langs = Vec::new();
        for (l, c) in totals.iter().enumerate().filter(|t| t.1.files > 0) {
            total.add(c);
            langs.push((l, *c));
        }
        langs.sort_by_key(|(l, c)| (Reverse(sort.key(c)), LANGS[*l].name));
        sort_files(&mut files, sort);
        Report {
            langs,
            total,
            files,
        }
    }

    pub fn table(&self, compact: bool) -> String {
        const HEAD: [&str; 6] = ["Files", "Lines", "Code", "Comments", "Blanks", "Bytes"];
        let gap = if compact { 1 } else { 2 };
        let t = &self.total;
        // Widths count bytes, as in the pinned version.
        let names = self.langs.iter().map(|(l, _)| LANGS[*l].name.len());
        let paths = self.files.iter().map(|f| 2 + escaped_len(&f.path));
        let label = names.chain(paths).fold("Language".len(), usize::max);
        let totals = [t.files, t.lines, t.code, t.comments, t.blanks, t.bytes];
        let widths: [usize; 6] =
            std::array::from_fn(|i| digits(totals[i]).max(HEAD[i].len()) + gap);
        let width = label + widths.iter().sum::<usize>();
        let mut out = String::new();
        out.reserve((self.langs.len() + self.files.len() + 6) * (width + 1));
        let rule = |out: &mut String, c: char| {
            if !compact {
                out.extend(std::iter::repeat_n(c, width));
                out.push('\n');
            }
        };
        let row = |out: &mut String, from: usize, c: &Counts, file: bool| {
            pad(out, label.saturating_sub(out.len() - from));
            let cells = [c.files, c.lines, c.code, c.comments, c.blanks, c.bytes];
            for (i, (n, width)) in cells.into_iter().zip(widths).enumerate() {
                if i == 0 && file {
                    pad(out, width);
                } else {
                    let _ = write!(out, "{n:>width$}");
                }
            }
            out.push('\n');
        };
        rule(&mut out, '=');
        let _ = write!(out, "{:<label$}", "Language");
        for (head, width) in HEAD.into_iter().zip(widths) {
            let _ = write!(out, "{head:>width$}");
        }
        out.push('\n');
        rule(&mut out, '-');
        let buckets = Buckets::new(&self.files);
        for (l, c) in &self.langs {
            let from = out.len();
            out += LANGS[*l].name;
            row(&mut out, from, c, false);
            for f in buckets.of(&self.files, *l) {
                let from = out.len();
                out += "  ";
                push_escaped(&mut out, &f.path);
                row(&mut out, from, &f.counts, true);
            }
        }
        rule(&mut out, '=');
        let from = out.len();
        out += "Total";
        row(&mut out, from, t, false);
        rule(&mut out, '=');
        out
    }

    pub fn json(&self) -> String {
        let metrics = |out: &mut String, c: &Counts| {
            let _ = write!(
                out,
                ",\"lines\":{},\"code\":{},\"comments\":{},\"blanks\":{},\"bytes\":{}",
                c.lines, c.code, c.comments, c.blanks, c.bytes
            );
        };
        let mut out = String::with_capacity(128 + self.langs.len() * 112 + self.files.len() * 128);
        let _ = write!(out, "{{\"total\":{{\"files\":{}", self.total.files);
        metrics(&mut out, &self.total);
        out += "},\"languages\":[";
        let buckets = Buckets::new(&self.files);
        for (i, (l, c)) in self.langs.iter().enumerate() {
            let comma = if i > 0 { "," } else { "" };
            let name = LANGS[*l].name;
            let _ = write!(out, "{comma}{{\"name\":\"{name}\",\"files\":{}", c.files);
            metrics(&mut out, c);
            for (i, f) in buckets.of(&self.files, *l).enumerate() {
                out += if i > 0 { "," } else { ",\"reports\":[" };
                out += "{\"path\":";
                push_quoted(&mut out, &f.path);
                metrics(&mut out, &f.counts);
                out.push('}');
            }
            if buckets.starts[*l] < buckets.starts[*l + 1] {
                out.push(']');
            }
            out.push('}');
        }
        out + "]}\n"
    }
}

fn digits(n: u64) -> usize {
    n.checked_ilog10().unwrap_or(0) as usize + 1
}

fn pad(out: &mut String, n: usize) {
    out.extend(std::iter::repeat_n(' ', n));
}

/// The length of a path as [`push_escaped`] writes it.
fn escaped_len(s: &str) -> usize {
    s.len() + 3 * s.bytes().filter(u8::is_ascii_control).count()
}

/// Control bytes as `\xHH`, so that a file name cannot break the table.
fn push_escaped(out: &mut String, s: &str) {
    if !s.bytes().any(|b| b.is_ascii_control()) {
        *out += s;
        return;
    }
    for c in s.chars() {
        if c.is_ascii_control() {
            let _ = write!(out, "\\x{:02x}", c as u32);
        } else {
            out.push(c);
        }
    }
}

fn push_quoted(out: &mut String, s: &str) {
    out.push('"');
    if !s.bytes().any(|b| b < b' ' || matches!(b, b'"' | b'\\')) {
        *out += s;
        out.push('"');
        return;
    }
    for c in s.chars() {
        match c {
            '"' => *out += "\\\"",
            '\\' => *out += "\\\\",
            '\n' => *out += "\\n",
            '\r' => *out += "\\r",
            '\t' => *out += "\\t",
            '\u{8}' => *out += "\\b",
            '\u{c}' => *out += "\\f",
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
