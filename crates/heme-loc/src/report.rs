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

pub struct Report {
    /// The languages found, in output order, each with its files.
    langs: Vec<(usize, Counts, Vec<FileRow>)>,
    total: Counts,
    show_files: bool,
}

impl Report {
    pub fn new(totals: &[Counts], mut rows: Vec<FileRow>, sort: Sort, show_files: bool) -> Report {
        let mut total = Counts::default();
        let mut langs: Vec<_> = Vec::new();
        for (l, c) in totals.iter().enumerate().filter(|t| t.1.files > 0) {
            total.add(c);
            langs.push((l, *c, Vec::new()));
        }
        langs.sort_by_key(|(l, c, _)| (Reverse(sort.key(c)), LANGS[*l].name));
        rows.sort_by(|a, b| {
            let key = |r: &FileRow| Reverse(sort.key(&r.counts));
            key(a).cmp(&key(b)).then_with(|| a.path.cmp(&b.path))
        });
        for r in rows {
            if let Some(l) = langs.iter_mut().find(|l| l.0 == r.lang) {
                l.2.push(r);
            }
        }
        Report {
            langs,
            total,
            show_files,
        }
    }

    pub fn table(&self, compact: bool) -> String {
        const HEAD: [&str; 6] = ["Files", "Lines", "Code", "Comments", "Blanks", "Bytes"];
        let gap = if compact { 1 } else { 2 };
        let t = &self.total;
        let mut label = "Language".len();
        for (l, _, files) in &self.langs {
            label = label.max(LANGS[*l].name.len());
            for f in files {
                label = label.max(2 + escaped(&f.path).len());
            }
        }
        let totals = [t.files, t.lines, t.code, t.comments, t.blanks, t.bytes];
        let widths: [usize; 6] =
            std::array::from_fn(|i| totals[i].to_string().len().max(HEAD[i].len()) + gap);
        let rule = |out: &mut String, c: &str| {
            if !compact {
                *out += &c.repeat(label + widths.iter().sum::<usize>());
                out.push('\n');
            }
        };
        let row = |out: &mut String, name: &str, cells: [String; 6]| {
            // Widths count bytes, as in the pinned version.
            *out += name;
            *out += &" ".repeat(label.saturating_sub(name.len()));
            for (c, w) in cells.iter().zip(widths) {
                let _ = write!(out, "{c:>w$}");
            }
            out.push('\n');
        };
        let cells = |c: &Counts, files: String| {
            let n = [c.lines, c.code, c.comments, c.blanks, c.bytes].map(|n| n.to_string());
            let [a, b, c, d, e] = n;
            [files, a, b, c, d, e]
        };
        let mut out = String::new();
        rule(&mut out, "=");
        row(&mut out, "Language", HEAD.map(String::from));
        rule(&mut out, "-");
        for (l, c, files) in &self.langs {
            row(&mut out, LANGS[*l].name, cells(c, c.files.to_string()));
            for f in files {
                let name = format!("  {}", escaped(&f.path));
                row(&mut out, &name, cells(&f.counts, String::new()));
            }
        }
        rule(&mut out, "=");
        row(&mut out, "Total", cells(t, t.files.to_string()));
        rule(&mut out, "=");
        out
    }

    pub fn json(&self) -> String {
        let metrics = |c: &Counts| {
            format!(
                "\"lines\":{},\"code\":{},\"comments\":{},\"blanks\":{},\"bytes\":{}",
                c.lines, c.code, c.comments, c.blanks, c.bytes
            )
        };
        let langs: Vec<String> = self
            .langs
            .iter()
            .map(|(l, c, files)| {
                let name = LANGS[*l].name;
                let mut s = format!("{{\"name\":\"{name}\",\"files\":{},{}", c.files, metrics(c));
                if self.show_files && !files.is_empty() {
                    let rows: Vec<String> = files
                        .iter()
                        .map(|f| format!("{{\"path\":{},{}}}", quoted(&f.path), metrics(&f.counts)))
                        .collect();
                    let _ = write!(s, ",\"reports\":[{}]", rows.join(","));
                }
                s + "}"
            })
            .collect();
        format!(
            "{{\"total\":{{\"files\":{},{}}},\"languages\":[{}]}}\n",
            self.total.files,
            metrics(&self.total),
            langs.join(",")
        )
    }
}

/// Control bytes as `\xHH`, so that a file name cannot break the table.
fn escaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_control() {
            let _ = write!(out, "\\x{:02x}", c as u32);
        } else {
            out.push(c);
        }
    }
    out
}

fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            '\n' => out += "\\n",
            '\r' => out += "\\r",
            '\t' => out += "\\t",
            '\u{8}' => out += "\\b",
            '\u{c}' => out += "\\f",
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out + "\""
}
