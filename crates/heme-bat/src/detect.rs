//! Language detection, binary probing, and `git diff -U0` hunks as per-line change marks.
use crate::lut::*;
use crate::types::*;
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A larger `git diff` is dropped whole, so the gutter never shows part of a diff.
const GIT_DIFF_LIMIT: u64 = 4_194_304;
/// Bounds the dense gutter: even a tiny hunk can name a distant line.
pub const GIT_LINE_LIMIT: usize = 4_194_304;

/// Extensions are also language names. `extra_exts` are recognized but not listed by `-L`;
/// `aliases` are names only. `interpreters` are whole executable names.
pub struct LangSpec {
    pub lang: Lang,
    pub name: &'static str,
    pub extensions: &'static str,
    pub extra_exts: &'static str,
    pub aliases: &'static str,
    pub fence_alias: &'static str,
    pub files: &'static str,
    pub variants: bool,
    pub interpreters: &'static str,
}

const NO_SPEC: LangSpec = LangSpec {
    lang: Lang::Plaintext,
    name: "",
    extensions: "",
    extra_exts: "",
    aliases: "",
    fence_alias: "",
    files: "",
    variants: false,
    interpreters: "",
};

/// Declaration order is the `--list-languages` order.
pub static LANGS: [LangSpec; 24] = [
    LangSpec {
        lang: Lang::Plaintext,
        name: "Plain Text",
        extensions: "txt,text,log",
        extra_exts: "plain,plaintext",
        files: "go.sum,cmakelists.txt",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Rust,
        name: "Rust",
        extensions: "rs",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Blood,
        name: "Blood",
        extensions: "blood,b2",
        files: "package.blood,workspace.blood",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::TypeScript,
        name: "TypeScript",
        extensions: "ts,tsx,mts,cts",
        interpreters: "ts-node,tsx",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::JavaScript,
        name: "JavaScript",
        extensions: "js,jsx,mjs,cjs",
        interpreters: "node,nodejs,deno,bun",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Python,
        name: "Python",
        extensions: "py,pyi,pyw",
        aliases: "python3",
        interpreters: "python",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Go,
        name: "Go",
        extensions: "go",
        aliases: "golang",
        files: "go.mod",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::C,
        name: "C",
        extensions: "c,h",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Cpp,
        name: "C++",
        extensions: "cpp,c++,cxx,cc,hpp,hxx,hh",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Json,
        name: "JSON",
        extensions: "json,jsonc,jsonl,ndjson",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Yaml,
        name: "YAML",
        extensions: "yaml,yml",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Toml,
        name: "TOML",
        extensions: "toml",
        files: "cargo.lock",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Markdown,
        name: "Markdown",
        extensions: "md,markdown,mkd,mdx",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Shell,
        name: "Shell Script",
        extensions: "sh,bash,zsh,ksh,dash,fish",
        aliases: "shell,bourne again shell (bash)",
        fence_alias: "console",
        files: ".bashrc,.zshrc,.profile,.bash_profile,.zprofile",
        interpreters: "sh,bash,zsh,ksh,dash,fish",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Sql,
        name: "SQL",
        extensions: "sql,sqlite,postgres,psql,mysql",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Html,
        name: "HTML",
        extensions: "html,htm,xhtml,svelte,vue",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Xml,
        name: "XML",
        extensions: "xml,svg,plist,xsl,xsd,csproj",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Css,
        name: "CSS",
        extensions: "css,scss,sass,less",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Dockerfile,
        name: "Dockerfile",
        extensions: "dockerfile,docker,containerfile",
        files: "dockerfile,containerfile",
        variants: true,
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Diff,
        name: "Diff",
        extensions: "diff,patch,udiff",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Makefile,
        name: "Makefile",
        extensions: "makefile,make,mk,gnumakefile",
        files: "makefile,gnumakefile",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Zig,
        name: "Zig",
        extensions: "zig,zon",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Java,
        name: "Java",
        extensions: "java",
        ..NO_SPEC
    },
    LangSpec {
        lang: Lang::Ini,
        name: "INI",
        extensions: "ini,conf,cfg,config,properties,dotenv,env",
        files: ".gitignore,.gitattributes,.gitconfig,.editorconfig,.env",
        ..NO_SPEC
    },
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LangLookup {
    Extension,
    Name,
    Fence,
}

pub fn lookup_lang(key: &[u8], lookup: LangLookup) -> Option<Lang> {
    if key.is_empty() {
        return None;
    }
    LANGS
        .iter()
        .find(|s| {
            list_has_ci(s.extensions, key)
                || list_has_ci(s.extra_exts, key)
                || lookup != LangLookup::Extension
                    && (key.eq_ignore_ascii_case(s.name.as_bytes()) || list_has_ci(s.aliases, key))
                || lookup == LangLookup::Fence && key.eq_ignore_ascii_case(s.fence_alias.as_bytes())
        })
        .map(|s| s.lang)
}

pub fn parse_lang_name(name: &str) -> Option<Lang> {
    lookup_lang(
        name.trim_matches(is_ascii_space).as_bytes(),
        LangLookup::Name,
    )
}

pub fn format_language_list() -> String {
    LANGS
        .iter()
        .map(|s| format!("{}:{}\n", s.name, s.extensions))
        .collect()
}

/// Offset just past the last `/` or `\`.
fn basename_start(path: &str) -> usize {
    path.rfind(['/', '\\']).map_or(0, |i| i + 1)
}

pub fn detect_lang_by_name(path: &str) -> Option<Lang> {
    let base = &path[basename_start(path)..];
    // Whole filenames win over extensions, including `Dockerfile.<variant>`.
    let special = LANGS.iter().find(|s| {
        let end = if s.variants { base.find('.') } else { None };
        list_has_ci(s.files, &base.as_bytes()[..end.unwrap_or(base.len())])
    });
    if let Some(s) = special {
        return Some(s.lang);
    }
    let dot = base.rfind('.')?;
    lookup_lang(&base.as_bytes()[dot + 1..], LangLookup::Extension)
}

/// Detect the language from the name, then from a shebang or the shape of the first line.
pub fn detect_lang(path: &str, data: &[u8]) -> Lang {
    if let Some(l) = detect_lang_by_name(path) {
        return l;
    }
    let line = &data[..find_byte(data, 0, data.len(), b'\n')];
    if line.starts_with(b"#!") {
        lang_from_shebang(line)
    } else {
        detect_first_line(line)
    }
}

/// Strip only a complete suffix of decimal components, as in `python3.12`.
fn interpreter_stem(name: &[u8]) -> &[u8] {
    let mut i = name.len();
    while i > 0 {
        if !is_digit(name[i - 1]) {
            return name;
        }
        while i > 0 && is_digit(name[i - 1]) {
            i -= 1;
        }
        if i == 0 || name[i - 1] != b'.' {
            return &name[..i];
        }
        i -= 1;
    }
    name
}

fn space_end(line: &[u8], at: usize) -> usize {
    let rest = line.get(at..).unwrap_or(b"");
    at + rest
        .iter()
        .take_while(|b| matches!(b, b' ' | b'\t' | b'\r'))
        .count()
}

/// Only the executable determines the language. For `env`, skip its options and assignments;
/// arguments of the command itself are never inspected.
fn lang_from_shebang(line: &[u8]) -> Lang {
    let base = |w: &'_ [u8]| w.iter().rposition(|b| *b == b'/').map_or(0, |i| i + 1);
    let mut words = line[space_end(line, 2)..]
        .split(|b| is_space(*b))
        .filter(|w| !w.is_empty());
    let Some(mut word) = words.next() else {
        return Lang::Plaintext;
    };
    if &word[base(word)..] == b"env" {
        loop {
            let Some(w) = words.next() else {
                return Lang::Plaintext;
            };
            word = w;
            if w[0] == b'-' {
                let takes_value: [&[u8]; 6] =
                    [b"-u", b"-C", b"-a", b"--unset", b"--chdir", b"--argv0"];
                if takes_value.contains(&w) {
                    words.next();
                }
            } else if !w.contains(&b'=') {
                break;
            }
        }
    }
    let name = &word[base(word)..];
    let stem = interpreter_stem(name);
    LANGS
        .iter()
        .find(|s| list_has_ci(s.interpreters, name) || list_has_ci(s.interpreters, stem))
        .map_or(Lang::Plaintext, |s| s.lang)
}

fn detect_first_line(line: &[u8]) -> Lang {
    let rest = &line[space_end(line, 0).min(line.len())..];
    let starts_ci = |p: &[u8]| rest.len() >= p.len() && rest[..p.len()].eq_ignore_ascii_case(p);
    if rest.starts_with(b"<?xml") {
        return Lang::Xml;
    }
    if starts_ci(b"<!doctype html") || starts_ci(b"<html") {
        return Lang::Html;
    }
    // A bare `--- ` is also YAML's document marker, so only an unmistakable prefix counts.
    let diff: [&[u8]; 6] = [
        b"diff --git ",
        b"Index: ",
        b"--- a/",
        b"--- b/",
        b"--- /dev/null",
        b"--- @",
    ];
    if diff.iter().any(|p| rest.starts_with(p)) {
        return Lang::Diff;
    }
    let after = rest.get(1..).unwrap_or(b"");
    let after = &after[space_end(after, 0)..];
    let json = match rest.first() {
        Some(b'{') => matches!(after.first(), None | Some(b'"' | b'}')),
        // The first element must be a JSON value, so a TOML header like `[deps]` stays plain.
        Some(b'[') => {
            matches!(
                after.first(),
                None | Some(b'{' | b'[' | b'"' | b']' | b'-' | b'0'..=b'9')
            ) || [&b"true"[..], b"false", b"null"]
                .iter()
                .any(|p| after.starts_with(p))
        }
        _ => false,
    };
    if json { Lang::Json } else { Lang::Plaintext }
}

pub fn is_utf16_bom(data: &[u8]) -> bool {
    data.starts_with(&[0xFF, 0xFE]) || data.starts_with(&[0xFE, 0xFF])
}

/// A UTF-16 BOM, or a NUL in the first 8 KiB.
pub fn is_binary_chunk(data: &[u8]) -> bool {
    is_utf16_bom(data) || memchr::memchr(0, &data[..data.len().min(BINARY_PROBE_LEN)]).is_some()
}

/// Avoid spawning `git` for files outside any repository.
fn dir_in_git_repo(dir: &Path) -> bool {
    std::fs::canonicalize(dir)
        .is_ok_and(|d| d.ancestors().take(64).any(|p| p.join(".git").exists()))
}

/// Unstaged changes of `path`, 1-based (index 0 is a filler). Empty without `git`, outside a
/// repository, or on any failure.
pub fn compute_git_changes(path: &str) -> Vec<ChangeKind> {
    let leaf = basename_start(path);
    let dir = PathBuf::from(if leaf > 0 { &path[..leaf] } else { "." });
    if !dir_in_git_repo(&dir) {
        return Vec::new();
    }
    run_git_diff(&dir, &path[leaf..])
        .map(|out| parse_git_changes(&out))
        .unwrap_or_default()
}

/// git aborts when these are combined with `--literal-pathspecs`.
const CONFLICTING_VARS: [&str; 3] = [
    "GIT_GLOB_PATHSPECS",
    "GIT_NOGLOB_PATHSPECS",
    "GIT_ICASE_PATHSPECS",
];

/// The environment without the conflicting variables, or `None` when none is set, so the child
/// inherits it as is. Entries that are not `KEY=VALUE` are dropped.
pub fn git_diff_child_env(entries: Vec<OsString>) -> Option<Vec<(OsString, OsString)>> {
    let mut stripped = false;
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        let b = entry.as_bytes();
        let Some(eq) = b.iter().position(|c| *c == b'=').filter(|i| *i > 0) else {
            continue;
        };
        if CONFLICTING_VARS.iter().any(|v| v.as_bytes() == &b[..eq]) {
            stripped = true;
            continue;
        }
        let part = |b: &[u8]| OsStr::from_bytes(b).to_owned();
        out.push((part(&b[..eq]), part(&b[eq + 1..])));
    }
    stripped.then_some(out)
}

fn run_git_diff(dir: &Path, name: &str) -> Option<Vec<u8>> {
    let mut git = Command::new("git");
    if CONFLICTING_VARS
        .iter()
        .any(|v| std::env::var_os(v).is_some())
    {
        let join = |(mut k, v): (OsString, OsString)| {
            k.push("=");
            k.push(v);
            k
        };
        if let Some(env) = git_diff_child_env(std::env::vars_os().map(join).collect()) {
            git.env_clear().envs(env);
        }
    }
    let mut child = git
        .current_dir(dir)
        .args(["--literal-pathspecs", "diff", "--no-color"])
        .args(["--no-ext-diff", "-U0", "--", name])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = Vec::new();
    let read = child
        .stdout
        .take()?
        .take(GIT_DIFF_LIMIT + 1)
        .read_to_end(&mut out);
    // The pipe is closed here, so an oversized diff ends with SIGPIPE instead of blocking.
    let status = child.wait().ok()?;
    (read.is_ok() && status.success() && out.len() as u64 <= GIT_DIFF_LIMIT).then_some(out)
}

/// Drop the whole diff when a hunk does not fit; ignore malformed headers.
pub fn parse_git_changes(diff: &[u8]) -> Vec<ChangeKind> {
    let mut changes = Vec::new();
    for line in diff.split(|b| *b == b'\n') {
        let Some(header) = line.strip_prefix(b"@@ ") else {
            continue;
        };
        let header = header.strip_suffix(b"\r").unwrap_or(header);
        let fits = match parse_hunk(header) {
            Hunk::Malformed => true,
            Hunk::Overflow => false,
            Hunk::Span { old, start, new } => apply_hunk(&mut changes, old, start, new),
        };
        if !fits {
            return Vec::new();
        }
    }
    changes
}

fn apply_hunk(changes: &mut Vec<ChangeKind>, old: usize, start: usize, new: usize) -> bool {
    match (old, start, new) {
        (0, _, 0) => start <= GIT_LINE_LIMIT,
        (_, 0, 0) => mark_lines(changes, 1, 1, ChangeKind::RemovedAbove),
        (_, _, 0) => mark_lines(changes, start, 1, ChangeKind::RemovedBelow),
        (0, _, _) => mark_lines(changes, start, new, ChangeKind::Added),
        _ => mark_lines(changes, start, new, ChangeKind::Modified),
    }
}

fn mark_lines(changes: &mut Vec<ChangeKind>, start: usize, count: usize, kind: ChangeKind) -> bool {
    if start == 0 || start > GIT_LINE_LIMIT || count > GIT_LINE_LIMIT - start + 1 {
        return false;
    }
    let end = start + count;
    if changes.len() < end {
        changes.resize(end, ChangeKind::None);
    }
    changes[start..end].fill(kind);
    true
}

enum Hunk {
    Malformed,
    Overflow,
    Span {
        old: usize,
        start: usize,
        new: usize,
    },
}

/// `-old[,count] +new[,count] @@`, then the end of the line or a space.
fn parse_hunk(d: &[u8]) -> Hunk {
    fn number(d: &mut &[u8]) -> Result<usize, Hunk> {
        let len = d.iter().take_while(|b| b.is_ascii_digit()).count();
        if len == 0 {
            return Err(Hunk::Malformed);
        }
        let mut v = 0usize;
        for b in &d[..len] {
            v = v
                .checked_mul(10)
                .and_then(|v| v.checked_add((b - b'0').into()))
                .ok_or(Hunk::Overflow)?;
        }
        *d = &d[len..];
        Ok(v)
    }
    fn expect(d: &mut &[u8], p: &[u8]) -> Result<(), Hunk> {
        *d = d.strip_prefix(p).ok_or(Hunk::Malformed)?;
        Ok(())
    }
    fn count(d: &mut &[u8]) -> Result<usize, Hunk> {
        if d.first() != Some(&b',') {
            return Ok(1);
        }
        *d = &d[1..];
        number(d)
    }
    fn parse(mut d: &[u8]) -> Result<Hunk, Hunk> {
        expect(&mut d, b"-")?;
        number(&mut d)?;
        let old = count(&mut d)?;
        expect(&mut d, b" +")?;
        let start = number(&mut d)?;
        let new = count(&mut d)?;
        expect(&mut d, b" @@")?;
        if d.first().is_some_and(|b| *b != b' ') {
            return Err(Hunk::Malformed);
        }
        Ok(Hunk::Span { old, start, new })
    }
    parse(d).unwrap_or_else(|e| e)
}
