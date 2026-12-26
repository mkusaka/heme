//! The part of Blood's `std.cli` that bgrep uses: the option table and the split of raw arguments
//! into options, values and operands.
use crate::path::OsPath;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arg {
    /// The name bgrep's parser knows the option by.
    pub field: &'static str,
    long: &'static str,
    short: u8,
    value: Value,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Value {
    None,
    Text,
    Path,
    /// Not an option: the operands.
    Operand,
}
use Value::{None as F, Path as P, Text as T};

const fn a(field: &'static str, long: &'static str, short: u8, value: Value) -> Arg {
    Arg {
        field,
        long,
        short,
        value,
    }
}

const ARGS: &[Arg] = &[
    a("type_list", "type-list", 0, F),
    a("no_encoding", "no-encoding", 0, F),
    a("json", "json", 0, F),
    a("files", "files", 0, F),
    a("count", "count", b'c', F),
    a("count_matches", "count-matches", 0, F),
    a("include_zero", "include-zero", 0, F),
    a("no_include_zero", "no-include-zero", 0, F),
    a("files_with_matches", "files-with-matches", b'l', F),
    a("files_without_match", "files-without-match", 0, F),
    a("hidden", "hidden", b'.', F),
    a("no_hidden", "no-hidden", 0, F),
    a("no_ignore", "no-ignore", 0, F),
    a("no_ignore_vcs", "no-ignore-vcs", 0, F),
    a("no_ignore_parent", "no-ignore-parent", 0, F),
    a("no_require_git", "no-require-git", 0, F),
    a("follow", "follow", b'L', F),
    a("no_follow", "no-follow", 0, F),
    a("mmap", "mmap", 0, F),
    a("no_mmap", "no-mmap", 0, F),
    a("cache", "cache", 0, F),
    a("no_cache", "no-cache", 0, F),
    a("vimgrep", "vimgrep", 0, F),
    a("stats", "stats", 0, F),
    a("passthru", "passthru", 0, F),
    a("trim", "trim", 0, F),
    a("crlf", "crlf", 0, F),
    a("no_crlf", "no-crlf", 0, F),
    a("unrestricted", "unrestricted", b'u', F),
    a("ignore_case", "ignore-case", b'i', F),
    a("case_sensitive", "case-sensitive", b's', F),
    a("smart_case", "smart-case", b'S', F),
    a("fixed_strings", "fixed-strings", b'F', F),
    a("multiline", "multiline", b'U', F),
    a("no_multiline", "no-multiline", 0, F),
    a("multiline_dotall", "multiline-dotall", 0, F),
    a("no_multiline_dotall", "no-multiline-dotall", 0, F),
    a("pcre2", "pcre2", b'P', F),
    a("no_pcre2", "no-pcre2", 0, F),
    a("auto_hybrid_regex", "auto-hybrid-regex", 0, F),
    a("text", "text", b'a', F),
    a("binary", "binary", 0, F),
    a("search_zip", "search-zip", b'z', F),
    a("no_search_zip", "no-search-zip", 0, F),
    a("no_messages", "no-messages", 0, F),
    a("invert_match", "invert-match", b'v', F),
    a("word_regexp", "word-regexp", b'w', F),
    a("line_regexp", "line-regexp", b'x', F),
    a("only_matching", "only-matching", b'o', F),
    a("quiet", "quiet", b'q', F),
    a("pretty", "pretty", b'p', F),
    a("null_sep", "null", b'0', F),
    a("null_data", "null-data", 0, F),
    a("path_separator", "path-separator", 0, T),
    a("hyperlink_format", "hyperlink-format", 0, T),
    a("no_unicode", "no-unicode", 0, F),
    a("no_pcre2_unicode", "no-pcre2-unicode", 0, F),
    a("unicode", "unicode", 0, F),
    a("pcre2_unicode", "pcre2-unicode", 0, F),
    a("no_glob_case_insensitive", "no-glob-case-insensitive", 0, F),
    a("no_ignore_dot", "no-ignore-dot", 0, F),
    a("no_ignore_global", "no-ignore-global", 0, F),
    a("no_ignore_exclude", "no-ignore-exclude", 0, F),
    a("no_ignore_files", "no-ignore-files", 0, F),
    a(
        "ignore_file_case_insensitive",
        "ignore-file-case-insensitive",
        0,
        F,
    ),
    a("one_file_system", "one-file-system", 0, F),
    a("require_git", "require-git", 0, F),
    a("column", "column", 0, F),
    a("no_column", "no-column", 0, F),
    a("byte_offset", "byte-offset", b'b', F),
    a("no_byte_offset", "no-byte-offset", 0, F),
    a("no_config", "no-config", 0, F),
    a("heading", "heading", 0, F),
    a("no_heading", "no-heading", 0, F),
    a("with_filename", "with-filename", b'H', F),
    a("no_filename", "no-filename", b'I', F),
    a("line_number", "line-number", b'n', F),
    a("no_line_number", "no-line-number", b'N', F),
    a("max_columns_preview", "max-columns-preview", 0, F),
    a("no_max_columns_preview", "no-max-columns-preview", 0, F),
    a("line_buffered", "line-buffered", 0, F),
    a("block_buffered", "block-buffered", 0, F),
    a("threads", "threads", b'j', T),
    a("sort", "sort", 0, T),
    a("sortr", "sortr", 0, T),
    a("sort_files", "sort-files", 0, F),
    a("no_sort_files", "no-sort-files", 0, F),
    a("after_context", "after-context", b'A', T),
    a("before_context", "before-context", b'B', T),
    a("context", "context", b'C', T),
    a("max_count", "max-count", b'm', T),
    a("max_depth", "max-depth", b'd', T),
    a("maxdepth", "maxdepth", 0, T),
    a("max_filesize", "max-filesize", 0, T),
    a("max_columns", "max-columns", b'M', T),
    a("replace", "replace", b'r', T),
    a("color", "color", 0, T),
    a("colors", "colors", 0, T),
    a("field_match_separator", "field-match-separator", 0, T),
    a("field_context_separator", "field-context-separator", 0, T),
    a("context_separator", "context-separator", 0, T),
    a("no_context_separator", "no-context-separator", 0, F),
    a("glob", "glob", b'g', T),
    a("glob_not", "glob-not", b'G', T),
    a("iglob", "iglob", 0, T),
    a("glob_case_insensitive", "glob-case-insensitive", 0, F),
    a("ignore_file", "ignore-file", 0, P),
    a("type_add", "type-add", 0, T),
    a("type_clear", "type-clear", 0, T),
    a("want_type", "type", b't', T),
    a("type_not", "type-not", b'T', T),
    a("encoding", "encoding", b'E', T),
    a("engine", "engine", 0, T),
    a("regexp", "regexp", b'e', T),
    a("file", "file", b'f', P),
    a("positionals", "", 0, Value::Operand),
];

pub type Id = usize;

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub args: &'static [Arg],
}
pub const SPEC: Spec = Spec { args: ARGS };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageKind {
    Error,
    Help,
    Version,
    Completion,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Usage {
    pub kind: UsageKind,
    pub message: String,
}
fn error<R>(message: String) -> Result<R, Usage> {
    Err(Usage {
        kind: UsageKind::Error,
        message,
    })
}

/// One option or operand of a command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub arg: Id,
    pub text: Option<String>,
    raw: Vec<u8>,
}
impl Hit {
    pub fn os_path(&self) -> OsPath {
        OsPath::from_bytes(&self.raw)
    }
}
#[derive(Clone, Debug)]
pub struct Matches {
    pub spec: Spec,
    pub hits: Vec<Hit>,
}

/// An argument that must be text and is not.
#[derive(Clone, Copy, Debug)]
pub struct Utf8Error {
    pub index: usize,
    pub at: usize,
    pub byte: u8,
}
impl Utf8Error {
    pub fn message(&self) -> String {
        format!(
            "argument {} is not valid UTF-8 (byte {}: 0x{:02x})",
            self.index, self.at, self.byte
        )
    }
}

impl Spec {
    pub fn field(&self, arg: Id) -> &'static str {
        self.args[arg].field
    }
    fn by_long(&self, name: &[u8]) -> Option<Id> {
        let of = |a: &Arg| !a.long.is_empty() && a.long.as_bytes() == name;
        self.args.iter().position(of)
    }
    fn by_short(&self, c: u8) -> Option<Id> {
        self.args.iter().position(|a| c != 0 && a.short == c)
    }
    /// The option that `flag` (`--long` or `-s`) names.
    #[cfg(test)]
    pub fn find_option(&self, flag: &str) -> Option<Id> {
        match flag.as_bytes() {
            [b'-', b'-', name @ ..] => self.by_long(name),
            [b'-', c] => self.by_short(*c),
            _ => None,
        }
    }
    fn takes_value(&self, arg: Id) -> bool {
        matches!(self.args[arg].value, Value::Text | Value::Path)
    }
}

/// How many of the arguments after `token` are values of the options in it.
pub fn next_value_words_bytes(spec: &Spec, token: &[u8]) -> usize {
    if token == b"--completions" {
        return 1;
    }
    let takes = match token {
        [b'-', b'-', name @ ..] => spec.by_long(name).is_some_and(|i| spec.takes_value(i)),
        [b'-', c, ..] => {
            let of = |c: &u8| spec.by_short(*c).is_some_and(|i| spec.takes_value(i));
            match token[1..].iter().position(of) {
                Some(k) => k + 2 == token.len(),
                None => of(c),
            }
        }
        _ => false,
    };
    usize::from(takes)
}

/// Splits `args` by `spec`. Information options win over a later mistake, not over an earlier one.
pub fn matches_bytes(spec: Spec, args: &[Vec<u8>]) -> Result<Matches, Usage> {
    let mut hits: Vec<Hit> = vec![];
    let mut info: Option<Usage> = None;
    let inform = |info: &mut Option<Usage>, kind| {
        info.get_or_insert(Usage {
            kind,
            message: String::new(),
        });
    };
    let utf8 = |no: usize, at: usize, b: &[u8]| match std::str::from_utf8(b) {
        Ok(s) => Ok(s.to_string()),
        Err(e) => {
            let bad = Utf8Error {
                index: no,
                at: at + e.valid_up_to(),
                byte: b[e.valid_up_to()],
            };
            error(bad.message())
        }
    };
    let value_hit = |arg: Id, no: usize, at: usize, raw: &[u8]| {
        let text = match spec.args[arg].value {
            Value::Text => Some(utf8(no, at, raw)?),
            _ => std::str::from_utf8(raw).ok().map(str::to_string),
        };
        Ok(Hit {
            arg,
            text,
            raw: raw.to_vec(),
        })
    };
    let missing = |shown: &str| error(format!("a value is required for '{shown}'"));
    let positional = spec.args.len() - 1;
    let mut at = 0;
    while at < args.len() {
        let tok = &args[at][..];
        at += 1;
        let no = at;
        if tok == b"--" {
            for (i, raw) in args[at..].iter().enumerate() {
                hits.push(value_hit(positional, at + i + 1, 0, raw)?);
            }
            break;
        }
        if let Some(body) = tok.strip_prefix(b"--") {
            let eq = body.iter().position(|b| *b == b'=');
            let name = &body[..eq.unwrap_or(body.len())];
            let inline = eq.map(|e| &body[e + 1..]);
            let shown = format!("--{}", utf8(no, 2, name)?);
            let found = spec.by_long(name);
            match (found, inline) {
                (Some(arg), Some(raw)) if spec.takes_value(arg) => {
                    hits.push(value_hit(arg, no, 3 + name.len(), raw)?);
                }
                (Some(arg), None) if spec.takes_value(arg) => {
                    let Some(raw) = args.get(at) else {
                        if info.is_none() {
                            return missing(&shown);
                        }
                        break;
                    };
                    at += 1;
                    hits.push(value_hit(arg, at, 0, raw)?);
                }
                (Some(arg), None) => hits.push(Hit {
                    arg,
                    text: None,
                    raw: vec![],
                }),
                (None, None) if name == b"help" => inform(&mut info, UsageKind::Help),
                (None, None) if name == b"version" => inform(&mut info, UsageKind::Version),
                (None, _) if name == b"completions" => {
                    let Some(raw) = inline.or_else(|| args.get(at).map(|a| &a[..])) else {
                        if info.is_none() {
                            return missing(&shown);
                        }
                        break;
                    };
                    at += usize::from(inline.is_none());
                    if info.is_none() && ![&b"bash"[..], b"zsh", b"fish"].contains(&raw) {
                        return error(format!(
                            "invalid value '{}' for '--completions': expected bash, zsh or fish",
                            String::from_utf8_lossy(raw)
                        ));
                    }
                    inform(&mut info, UsageKind::Completion);
                }
                (_, Some(v)) if found.is_some() || name == b"help" || name == b"version" => {
                    if info.is_none() {
                        return error(format!(
                            "unexpected value '{}' for '{shown}' found; no more were expected",
                            String::from_utf8_lossy(v)
                        ));
                    }
                }
                _ if info.is_none() => {
                    return error(format!("unexpected argument '{shown}' found"));
                }
                _ => {}
            }
            continue;
        }
        if tok.len() < 2 || tok[0] != b'-' {
            hits.push(value_hit(positional, no, 0, tok)?);
            continue;
        }
        let mut k = 1;
        while k < tok.len() {
            let c = tok[k];
            let Some(arg) = spec.by_short(c) else {
                match c {
                    b'h' => inform(&mut info, UsageKind::Help),
                    b'V' => inform(&mut info, UsageKind::Version),
                    _ if info.is_none() => {
                        let unit = String::from_utf8_lossy(&tok[k..]);
                        let unit = unit.chars().next().unwrap_or('\0');
                        return error(format!("unexpected argument '-{unit}' found"));
                    }
                    _ => {}
                }
                k += 1;
                continue;
            };
            k += 1;
            if !spec.takes_value(arg) {
                hits.push(Hit {
                    arg,
                    text: None,
                    raw: vec![],
                });
                continue;
            }
            if k < tok.len() {
                let from = k + usize::from(tok[k] == b'=');
                hits.push(value_hit(arg, no, from, &tok[from..])?);
            } else if let Some(raw) = args.get(at) {
                at += 1;
                hits.push(value_hit(arg, at, 0, raw)?);
            } else if info.is_none() {
                return missing(&format!("-{}", c as char));
            }
            break;
        }
    }
    match info {
        Some(u) => Err(u),
        None => Ok(Matches { spec, hits }),
    }
}

/// The option rows of the help text that `std.cli` derives from the table.
#[cfg(test)]
pub fn help(spec: &Spec) -> String {
    use std::fmt::Write;
    let mut s = String::from("Options:\n");
    let mut row = |a: &Arg| {
        let short = if a.short == 0 {
            "    ".to_string()
        } else {
            format!("-{}, ", a.short as char)
        };
        let value = if matches!(a.value, Value::Text | Value::Path) {
            format!(" <{}>", a.field.to_uppercase())
        } else {
            String::new()
        };
        writeln!(s, "  {short}--{}{value}", a.long).unwrap();
    };
    spec.args
        .iter()
        .filter(|a| !a.long.is_empty())
        .for_each(&mut row);
    row(&a("help", "help", b'h', Value::None));
    row(&a("version", "version", b'V', Value::None));
    s
}

/// The checks that Blood's tools share for arguments that are not UTF-8.
#[cfg(test)]
pub mod testing {
    use super::Utf8Error;
    pub fn raw_arg(prefix: &str, tail: &[u8]) -> Vec<u8> {
        [prefix.as_bytes(), tail].concat()
    }
    /// The long option of a field without a name of its own.
    pub fn kebab_name(field: &str) -> String {
        field.replace('_', "-")
    }
    pub fn bad_utf8_prefixed(name: &str, arg: usize, at: usize, byte: u8) -> String {
        let e = Utf8Error {
            index: arg,
            at,
            byte,
        };
        format!("{name}: {}", e.message())
    }
    pub fn assert_bad_utf8_named(msg: &str, arg: usize) {
        assert!(msg.contains(&format!("argument {arg} is not valid UTF-8")));
        assert!(!msg.contains('\u{FFFD}'));
    }
}
