//! The help pages: `-h`, `--help` and `--help-all`.
use crate::scan::{Found, short_end};
use crate::spec::{Arg, CmdId, Name, Role, Spec};
use crate::text::{first_line, is_exact_alias, width, wrap};

/// How much a help page shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HelpLevel {
    /// `-h`: one line for each argument.
    Short,
    /// `--help`: everything but what is hidden.
    Long,
    /// `--help-all`
    All,
}

struct Row {
    left: String,
    text: String,
}

impl Row {
    fn new(left: &str, text: &str) -> Row {
        Row {
            left: left.into(),
            text: text.into(),
        }
    }
}

fn first_paragraph(text: &str) -> &str {
    let ends = ["\n\n", "\r\n\r\n"].map(|e| text.find(e).unwrap_or(text.len()));
    &text[..ends[0].min(ends[1])]
}

/// `text` with every line but the first one indented.
fn hang(text: &str, by: usize) -> String {
    text.replace('\n', &format!("\n{}", " ".repeat(by)))
}

fn row_text(a: &Arg, level: HelpLevel) -> String {
    let mut out = a.a.help.clone();
    if level == HelpLevel::Short {
        out = first_line(&out).into();
    }
    if !a.a.opts.env.is_empty() {
        out += &format!(" [env: {}]", a.a.opts.env);
    }
    if let Some(d) = &a.a.default {
        let shown = if d.is_empty() { "\"\"" } else { d };
        out += &format!(" [default: {shown}]");
    }
    if !a.a.choices.is_empty() {
        out += &format!(" [possible values: {}]", a.a.choices.join(", "));
    }
    if a.a.help.is_empty() {
        out = out.trim_start().into();
    }
    out
}

fn is_visible(a: &Arg, level: HelpLevel) -> bool {
    match level {
        HelpLevel::Short => !a.a.hidden && a.a.short_help,
        HelpLevel::Long => !a.a.hidden,
        HelpLevel::All => true,
    }
}

fn section(out: &mut String, title: &str, rows: &[Row], limit: usize) {
    if rows.is_empty() {
        return;
    }
    *out += &format!("\n{title}:\n");
    let widest = rows.iter().map(|r| width(&r.left)).max().unwrap_or(0);
    let beside = 2 + widest + 2;
    // Text that would have less than 20 columns goes below.
    let below = limit > 0 && beside + 20 > limit;
    let column = if below { 6 } else { beside };
    let room = limit.saturating_sub(column);
    for r in rows {
        *out += &format!("  {}", r.left);
        if !r.text.is_empty() {
            if below {
                *out += &format!("\n{}", " ".repeat(column));
            } else {
                *out += &" ".repeat(widest + 2 - width(&r.left));
            }
            *out += &hang(&wrap(&r.text, room), column);
        }
        out.push('\n');
    }
}

impl Spec {
    /// How an argument is written in a row, with every name that reaches it. `None` when other
    /// arguments took all of them.
    fn row_left(&self, path: &[usize], ai: usize) -> Option<String> {
        let a = &self.args[ai];
        if a.is_positional() {
            return Some(a.display());
        }
        let owns = |word: &str| self.owns(path, ai, word);
        let negates = |word: &str| self.resolve(path, word) == Found::Negated(ai);
        let mut long = Vec::new();
        let names = std::iter::once(&a.a.long).chain(&a.a.aliases);
        for (i, name) in names.enumerate().filter(|(_, n)| !n.is_empty()) {
            if i > 0 && is_exact_alias(name) {
                if owns(name) {
                    long.push(name.clone());
                }
                continue;
            }
            let yes = owns(&format!("--{name}"));
            let no = a.a.negatable && !name.starts_with("no-") && negates(&format!("--no-{name}"));
            match (yes, no) {
                (true, true) => long.push(format!("--[no-]{name}")),
                (true, false) => long.push(format!("--{name}")),
                (false, true) => long.push(format!("--no-{name}")),
                (false, false) => {}
            }
        }
        let tail = if a.a.role == Role::Option {
            format!(" {}", a.metavars())
        } else {
            String::new()
        };
        let short = a.short().map(|s| format!("-{s}")).filter(|s| owns(s));
        match (short, long.is_empty()) {
            (Some(s), true) => return Some(format!("{s}{tail}")),
            (Some(s), false) => return Some(format!("{s}, {}{tail}", long.join(", "))),
            (None, false) => return Some(format!("    {}{tail}", long.join(", "))),
            (None, true) => {}
        }
        // Only the ways to turn it off are left.
        let is_short = |w: &&&String| {
            let b = w.as_bytes();
            b.len() > 1 && b[0] == b'-' && b[1] != b'-' && short_end(b, 1) == b.len()
        };
        let words = a.a.opts.negate.iter();
        let words: Vec<&String> = words.filter(|n| negates(n)).collect();
        let (short, long): (Vec<&String>, Vec<&String>) = words.iter().partition(|w| is_short(w));
        let pad = if short.is_empty() { "    " } else { "" };
        let all: Vec<&str> = short.iter().chain(&long).map(|w| &w[..]).collect();
        (!all.is_empty()).then(|| format!("{pad}{}", all.join(", ")))
    }

    /// The rows of the built-in options, without the names that `cmd` uses otherwise.
    fn builtin_rows(&self, base: usize, cmd: usize) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut add = |short: &str, long: &str, text: &str| {
            let left = match (
                self.is_claimed(cmd, short, Name::Short),
                self.is_claimed(cmd, long, Name::Long),
            ) {
                (false, false) => format!("-{short}, --{long}"),
                (true, false) => format!("    --{long}"),
                (false, true) => format!("-{short}"),
                (true, true) => return,
            };
            rows.push(Row::new(&left, text));
        };
        add("h", "help", "Print help");
        if !self.version.is_empty() && base == 0 {
            add("V", "version", "Print version");
        }
        rows
    }

    /// The help page of a command.
    pub fn help(&self, cmd: CmdId, level: HelpLevel) -> String {
        let base = self.visible(cmd.0);
        let chain = self.default_chain(base);
        let path = self.path_to(cmd.0);
        let mut out = String::new();

        let about = chain.iter().map(|c| &self.cmds[*c].help[..]);
        let about = about.into_iter().find(|h| !h.is_empty()).unwrap_or("");
        let about = if level == HelpLevel::Short {
            first_paragraph(about)
        } else {
            about
        };
        if !about.is_empty() {
            out += &format!("{}\n\n", wrap(about, self.wrap));
        }
        if self.usage_lines.is_empty() || base != 0 {
            out += &format!("{}\n", self.usage(cmd));
        } else {
            out += &format!("Usage: {}\n", self.usage_lines.join("\n       "));
        }

        let commands: Vec<Row> = self
            .children(base)
            .map(|c| &self.cmds[c])
            .filter(|c| !c.hidden || level == HelpLevel::All)
            .map(|c| {
                let help = if level == HelpLevel::Short {
                    first_line(&c.help)
                } else {
                    &c.help
                };
                let names = std::iter::once(&c.name).chain(&c.aliases);
                let names: Vec<&str> = names.map(|n| &n[..]).collect();
                Row::new(&names.join(", "), help)
            })
            .collect();
        section(&mut out, "Commands", &commands, self.wrap);

        // Rows that this page leaves out.
        let mut more = self.children(base).any(|c| self.cmds[c].hidden);
        let mut sections: Vec<(&str, Vec<Row>)> = Vec::new();
        let (mut operands, mut options) = (Vec::new(), Vec::new());
        let ancestors = self.path_to(base);
        let ancestors = &ancestors[..ancestors.len() - 1];
        let mut globals: Vec<(usize, Row)> = Vec::new();
        for (ai, a) in self.args.iter().enumerate() {
            let above = ancestors.iter().position(|c| *c == a.cmd);
            let above = above.filter(|_| !a.is_positional());
            let own = chain.contains(&a.cmd);
            if !own && above.is_none() {
                continue;
            }
            let Some(left) = self.row_left(&path, ai) else {
                continue;
            };
            let rows = if !own {
                None
            } else if a.a.section.is_empty() {
                Some(if a.is_positional() {
                    &mut operands
                } else {
                    &mut options
                })
            } else {
                // A section keeps its place even when this page shows none of its rows.
                let name = &a.a.section[..];
                let at = sections.iter().position(|s| s.0 == name);
                let at = at.unwrap_or_else(|| {
                    sections.push((name, Vec::new()));
                    sections.len() - 1
                });
                Some(&mut sections[at].1)
            };
            if !is_visible(a, level) {
                more = true;
                continue;
            }
            let row = Row {
                left,
                text: row_text(a, level),
            };
            match rows {
                Some(rows) => rows.push(row),
                None => globals.push((above.unwrap_or(0), row)),
            }
        }
        for (name, rows) in &sections {
            section(&mut out, name, rows, self.wrap);
        }
        options.extend(self.builtin_rows(base, cmd.0));
        section(&mut out, "Arguments", &operands, self.wrap);
        section(&mut out, "Options", &options, self.wrap);
        // The options of the root come first.
        globals.sort_by_key(|g| g.0);
        let globals: Vec<Row> = globals.into_iter().map(|g| g.1).collect();
        section(&mut out, "Global Options", &globals, self.wrap);

        if !self.after_help.is_empty() && base == 0 {
            let end = if self.after_help.ends_with('\n') {
                ""
            } else {
                "\n"
            };
            out += &format!("\n{}{end}", self.after_help);
        }
        if more && level != HelpLevel::All {
            let flag = if level == HelpLevel::Short && !self.is_claimed(cmd.0, "help", Name::Long) {
                "--help"
            } else if !self.is_claimed(cmd.0, "help-all", Name::Long) {
                "--help-all"
            } else {
                return out;
            };
            let reason = if level == HelpLevel::Short {
                "for the full reference"
            } else {
                "to include hidden options"
            };
            out += &format!("\nRun '{} {flag}' {reason}.\n", self.full_name(base));
        }
        out
    }
}
