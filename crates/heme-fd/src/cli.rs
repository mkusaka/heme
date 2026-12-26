//! The command line. A first pass over the raw bytes separates operands, commands and the values
//! that are not plain options; a second reads the remaining flags and words their errors.
use crate::exec::Exec;
use crate::filter::{MetaFilter, SizeRange};
use crate::glob;
use crate::pattern::Kind;
use heme_walk::Glob;

#[derive(Debug)]
pub enum Fault {
    Usage,
    Help,
    Version,
    Message(String),
    NotText,
}

type Res<T> = Result<T, Fault>;

fn fail<T>(m: impl Into<String>) -> Res<T> {
    Err(Fault::Message(m.into()))
}

/// The values `-t` takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Want {
    File,
    Dir,
    Link,
    Exec,
    Empty,
    Socket,
    Pipe,
    Block,
    Char,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When {
    Auto,
    Always,
    Never,
}

pub struct Options {
    pub pattern: Vec<u8>,
    pub kind: Kind,
    pub fold: bool,
    pub full_path: bool,
    pub ands: Vec<String>,
    pub and_kind: Kind,
    pub roots: Vec<Vec<u8>>,
    /// A root was written on the command line, so results keep their `./`.
    pub roots_given: bool,
    pub exts: Vec<Vec<u8>>,
    pub wants: Vec<Want>,
    pub excludes: Vec<Glob>,
    pub hidden: bool,
    pub no_ignore: bool,
    pub ignore_vcs: bool,
    pub ignore_parent: bool,
    pub require_git: bool,
    pub ignore_files: Vec<String>,
    pub ignore_contain: Vec<String>,
    pub follow: bool,
    pub threads: u64,
    pub min_depth: u64,
    /// `--min-depth` or `--exact-depth` was given.
    pub min_depth_given: bool,
    pub max_depth: Option<u64>,
    pub max_results: u64,
    pub print0: bool,
    pub absolute: bool,
    pub strip: When,
    pub quiet: bool,
    pub color: When,
    pub hyperlink: When,
    pub tracked: bool,
    pub prune: bool,
    pub one_file_system: bool,
    pub show_errors: bool,
    pub meta: MetaFilter,
    pub newer: Option<String>,
    pub older: Option<String>,
    pub owner: Option<String>,
    pub exec: Vec<Exec>,
    pub batch_size: u64,
    pub base_dir: Option<String>,
    /// `base_dir` once resolved.
    pub base: Option<Vec<u8>>,
    pub path_separator: Option<String>,
    pub format: Option<String>,
}

/// One flag the second pass knows: its name, short letter, and value placeholder.
pub(crate) struct Flag {
    pub(crate) long: &'static str,
    short: Option<char>,
    /// `None` for a switch, which also accepts `=true` and `=false`.
    pub(crate) value: Option<&'static str>,
    pub(crate) aliases: &'static [&'static str],
}

const fn switch(long: &'static str, short: Option<char>) -> Flag {
    Flag {
        long,
        short,
        value: None,
        aliases: &[],
    }
}

const fn value(long: &'static str, short: Option<char>, name: &'static str) -> Flag {
    Flag {
        long,
        short,
        value: Some(name),
        aliases: &[],
    }
}

/// In declaration order, which breaks ties between equally close suggestions.
pub(crate) const FLAGS: &[Flag] = &[
    value("extension", Some('e'), "EXTENSION"),
    value("type", Some('t'), "TYPE"),
    value("max-depth", Some('d'), "depth"),
    value("min-depth", None, "depth"),
    switch("hidden", Some('H')),
    switch("no-ignore", Some('I')),
    switch("unrestricted", Some('u')),
    switch("follow", Some('L')),
    switch("no-follow", None),
    value("exclude", Some('E'), "EXCLUDE"),
    switch("tracked", None),
    value("threads", Some('j'), "num"),
    switch("one-result", Some('1')),
    value("max-results", None, "count"),
    value("exact-depth", None, "depth"),
    switch("prune", None),
    switch("one-file-system", None),
    Flag {
        aliases: &["change-newer-than", "newer", "changed-after"],
        ..value("changed-within", None, "CHANGED_WITHIN")
    },
    Flag {
        aliases: &["change-older-than", "older"],
        ..value("changed-before", None, "CHANGED_BEFORE")
    },
    Flag {
        aliases: &["literal"],
        ..switch("fixed-strings", Some('F'))
    },
    switch("glob", Some('g')),
    switch("exact", None),
    switch("regex", None),
    switch("full-path", Some('p')),
    switch("ignore-case", Some('i')),
    switch("case-sensitive", Some('s')),
    switch("print0", Some('0')),
    switch("absolute-path", Some('a')),
    value("color", Some('c'), "COLOR"),
    switch("quiet", Some('q')),
    switch("has-results", None),
    value("base-directory", Some('C'), "BASE_DIRECTORY"),
    value("and", None, "AND"),
    switch("no-ignore-vcs", None),
    switch("ignore-vcs", None),
    switch("no-ignore-parent", None),
    switch("ignore-parent", None),
    switch("no-require-git", None),
    switch("require-git", None),
    switch("no-hidden", None),
    switch("relative-path", None),
    switch("show-errors", None),
    switch("list-details", Some('l')),
    value("search-path", None, "SEARCH_PATH"),
    value("path-separator", None, "PATH_SEPARATOR"),
    value("format", None, "FORMAT"),
    value("ignore-file", None, "IGNORE_FILE"),
    value("ignore-contain", None, "IGNORE_CONTAIN"),
    value("batch-size", None, "size"),
    Flag {
        aliases: &["hyper"],
        ..value("hyperlink", None, "HYPERLINK")
    },
    value("owner", Some('o'), "OWNER"),
];

fn by_long(name: &str) -> Option<&'static Flag> {
    FLAGS
        .iter()
        .find(|f| f.long == name || f.aliases.contains(&name))
}

pub(crate) fn by_short(c: char) -> Option<&'static Flag> {
    FLAGS.iter().find(|f| f.short == Some(c))
}

/// Optimal string alignment distance.
fn distance(a: &[u8], b: &[u8]) -> usize {
    let mut rows = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            rows[i][j] = if i == 0 || j == 0 {
                i + j
            } else {
                let same = a[i - 1] == b[j - 1];
                let mut d = rows[i - 1][j - 1] + usize::from(!same);
                d = d.min(rows[i - 1][j] + 1).min(rows[i][j - 1] + 1);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    d = d.min(rows[i - 2][j - 2] + 1);
                }
                d
            };
        }
    }
    rows[a.len()][b.len()]
}

fn suggest(flag: &str) -> Option<&'static str> {
    let name = flag.trim_start_matches('-');
    // Only the dashes were wrong when the name itself is spelled right.
    let allow_exact = flag != format!("--{name}");
    let cap = match name.len() {
        0 | 65.. => return None,
        1..=2 => 0,
        3..=6 => 2,
        _ => 3,
    };
    let mut best = (cap + 1, None);
    for f in FLAGS {
        for n in std::iter::once(&f.long).chain(f.aliases) {
            if *n == name && !allow_exact {
                continue;
            }
            let d = distance(n.as_bytes(), name.as_bytes());
            if d < best.0 {
                best = (d, Some(*n));
            }
        }
    }
    best.1
}

fn usage_error<T>(head: impl std::fmt::Display) -> Res<T> {
    fail(format!(
        "error: {head}\n\nUsage: hfd [OPTIONS] [PATTERN] [ROOTS]...\n\nFor more information, try '--help'.\n"
    ))
}

fn unknown<T>(flag: &str) -> Res<T> {
    let tip = match suggest(flag) {
        Some(s) => format!("a similar argument exists: '--{s}'"),
        None => format!("to pass '{flag}' as a value, use '-- {flag}'"),
    };
    usage_error(format!(
        "unexpected argument '{flag}' found\n\n  tip: {tip}"
    ))
}

/// One flag as given; switches carry `true` or `false`.
struct Hit {
    long: &'static str,
    value: String,
}

/// Reads flag words. Informational flags win over everything after them.
fn read_flags(words: &[String]) -> Res<Vec<Hit>> {
    let mut hits = vec![];
    let mut early: Option<Fault> = None;
    let mut push = |f: &Flag, v: &str| {
        hits.push(Hit {
            long: f.long,
            value: v.into(),
        });
    };
    let completions = |shell: &str| match shell {
        "bash" | "zsh" | "fish" => Ok(Fault::Help),
        _ => usage_error(format!(
            "invalid value '{shell}' for '--completions': expected bash, zsh or fish"
        )),
    };
    let mut it = words.iter();
    while let Some(w) = it.next() {
        let next = |it: &mut std::slice::Iter<String>| it.next().cloned().unwrap_or_default();
        if let Some(body) = w.strip_prefix("--") {
            let (name, inline) = match body.split_once('=') {
                Some((n, v)) => (n, Some(v)),
                None => (body, None),
            };
            let builtin = match (name, inline) {
                ("help" | "help-all", None) => Some(Fault::Help),
                ("version", None) => Some(Fault::Version),
                ("completions", v) if early.is_none() => {
                    let shell = v.map_or_else(|| next(&mut it), str::to_string);
                    Some(completions(&shell)?)
                }
                ("completions", None) => {
                    next(&mut it);
                    continue;
                }
                _ => None,
            };
            if let Some(b) = builtin {
                early.get_or_insert(b);
                continue;
            }
            match (by_long(name).filter(|_| !name.is_empty()), inline) {
                (Some(f), None) if f.value.is_some() => push(f, &next(&mut it)),
                (Some(f), Some(v)) if f.value.is_some() => push(f, v),
                (Some(f), None) => push(f, "true"),
                (Some(f), Some(v @ ("true" | "false"))) => push(f, v),
                _ if early.is_some() => {}
                (Some(f), Some(v)) => {
                    let long = f.long;
                    return usage_error(format!(
                        "invalid value '{v}' for '--{long}': expected true or false"
                    ));
                }
                (None, Some(v)) if matches!(name, "help" | "help-all" | "version") => {
                    return usage_error(format!(
                        "unexpected value '{v}' for '--{name}' found; no more were expected"
                    ));
                }
                (None, _) if name.is_empty() => return unknown(w),
                (None, _) => return unknown(&format!("--{name}")),
            }
            continue;
        }
        let units: Vec<(usize, char)> = w.char_indices().skip(1).collect();
        for (n, &(at, c)) in units.iter().enumerate() {
            let rest = &w[at + c.len_utf8()..];
            match by_short(c) {
                Some(f) if f.value.is_some() => {
                    let v = if rest.is_empty() {
                        next(&mut it)
                    } else {
                        rest.into()
                    };
                    push(f, &v);
                    break;
                }
                Some(f) => push(f, "true"),
                None if matches!(c, 'h' | 'V') => {
                    // The rest of the cluster still has to make sense.
                    for &(_, t) in &units[n + 1..] {
                        match by_short(t) {
                            Some(f) if f.value.is_some() => break,
                            None if !matches!(t, 'h' | 'V') && early.is_none() => {
                                return unknown(&format!("-{t}"));
                            }
                            _ => {}
                        }
                    }
                    let b = if c == 'h' {
                        Fault::Help
                    } else {
                        Fault::Version
                    };
                    early.get_or_insert(b);
                }
                None if early.is_some() => break,
                None => return unknown(&format!("-{c}")),
            }
        }
    }
    match early {
        Some(f) => Err(f),
        None => Ok(hits),
    }
}

/// What the first pass is waiting for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Expect {
    Nothing,
    Ext,
    Exclude,
    Size,
    Format,
    Other,
}

#[derive(Default, Debug)]
pub(crate) struct Line {
    flags: Vec<String>,
    pub(crate) pattern: Option<Vec<u8>>,
    roots: Vec<Vec<u8>>,
    raw_exts: Vec<Vec<u8>>,
    sizes: Vec<SizeRange>,
    exec: Vec<Exec>,
    strip: Option<When>,
}

fn text(v: &[u8]) -> Res<String> {
    String::from_utf8(v.to_vec()).map_err(|_| Fault::Usage)
}

fn missing(e: Expect, flags: &[String]) -> String {
    let what = match e {
        Expect::Ext => "--extension <ext>",
        Expect::Exclude => "--exclude <glob>",
        Expect::Size => "--size <size>",
        Expect::Format => "--format <fmt>",
        Expect::Nothing | Expect::Other => flags.last().map_or("", String::as_str),
    };
    format!("a value is required for '{what}' but none was supplied")
}

fn named_size(v: &[u8]) -> Res<SizeRange> {
    let s = text(v)?;
    match SizeRange::parse(&s) {
        Some(r) => Ok(r),
        None => fail(format!("invalid value '{s}' for '--size'")),
    }
}

/// Whether the long option `v` takes the next word.
pub(crate) fn long_takes_word(v: &[u8]) -> bool {
    v == b"--completions"
        || std::str::from_utf8(&v[2..])
            .ok()
            .and_then(by_long)
            .is_some_and(|f| f.value.is_some())
}

/// What a short cluster waits for, and where an inline `-e` value starts.
pub(crate) fn cluster(v: &[u8]) -> (Expect, Option<usize>) {
    for (j, &c) in v.iter().enumerate().skip(1) {
        let last = j + 1 == v.len();
        let takes = by_short(c as char).is_some_and(|f| f.value.is_some());
        return match c {
            b'e' if last => (Expect::Ext, None),
            b'e' => (Expect::Nothing, Some(j + 1)),
            b'E' if last => (Expect::Exclude, None),
            _ if !c.is_ascii() || takes && !last => (Expect::Nothing, None),
            _ if takes => (Expect::Other, None),
            // An unknown letter ends the cluster; the second pass reports it.
            _ => continue,
        };
    }
    (Expect::Nothing, None)
}

pub(crate) fn scan(args: &[Vec<u8>]) -> Res<Line> {
    let mut l = Line::default();
    let mut expect = Expect::Nothing;
    let mut operands_only = false;
    // Which of `-x` and `-X` was used, and the words of the command being read.
    let mut batch: Option<bool> = None;
    let mut command: Option<Vec<Vec<u8>>> = None;
    let finish = |words: Vec<Vec<u8>>, batch: Option<bool>| {
        Exec::parse(&words, batch == Some(true)).ok_or(Fault::Usage)
    };
    for v in args {
        let v = &v[..];
        let flag_like = v.len() > 1 && v[0] == b'-';
        if matches!(expect, Expect::Ext | Expect::Exclude | Expect::Other) && flag_like {
            return fail(missing(expect, &l.flags));
        }
        match std::mem::replace(&mut expect, Expect::Nothing) {
            Expect::Nothing => {}
            Expect::Size => {
                l.sizes.push(named_size(v)?);
                continue;
            }
            Expect::Ext if std::str::from_utf8(v).is_err() => {
                l.raw_exts.push(v.to_vec());
                // The flag that asked goes too, but not the switches bundled with it.
                let last = l.flags.pop().unwrap_or_default();
                if last.len() > 2 && !last.starts_with("--") {
                    l.flags.push(last[..last.len() - 1].into());
                }
                continue;
            }
            Expect::Exclude => {
                l.flags.push(text(v).map_err(|_| Fault::NotText)?);
                continue;
            }
            Expect::Ext | Expect::Other | Expect::Format => {
                l.flags.push(text(v)?);
                continue;
            }
        }
        if let Some(words) = &mut command {
            if v == b";" {
                l.exec.push(finish(command.take().unwrap(), batch)?);
            } else {
                words.push(v.to_vec());
            }
            continue;
        }
        if operands_only || !flag_like {
            match l.pattern {
                None => l.pattern = Some(v.to_vec()),
                Some(_) => l.roots.push(v.to_vec()),
            }
            continue;
        }
        let mut start_command = |is_batch: bool, first: Option<&[u8]>| {
            if batch.is_some_and(|b| b != is_batch) {
                return Err(Fault::Usage);
            }
            batch = Some(is_batch);
            command = Some(first.map(<[u8]>::to_vec).into_iter().collect());
            Ok(())
        };
        let inline = |name: &[u8]| v.strip_prefix(name).and_then(|r| r.strip_prefix(b"="));
        match v {
            b"--" => operands_only = true,
            b"-x" | b"--exec" => start_command(false, None)?,
            b"-X" | b"--exec-batch" => start_command(true, None)?,
            b"-S" | b"--size" => expect = Expect::Size,
            b"--strip-cwd-prefix" => l.strip = Some(When::Always),
            b"--hyperlink" | b"--hyper" => l.flags.push("--hyperlink=auto".into()),
            b"--extension" | b"--exclude" | b"--format" => {
                expect = match v {
                    b"--extension" => Expect::Ext,
                    b"--exclude" => Expect::Exclude,
                    _ => Expect::Format,
                };
                l.flags.push(text(v)?);
            }
            [b'-', b'S', size @ ..] => {
                let s = text(size)?;
                l.sizes.push(SizeRange::parse(&s).ok_or(Fault::Usage)?);
            }
            [b'-', b'-', ..] => {
                if let Some(first) = inline(b"--exec") {
                    start_command(false, Some(first))?;
                } else if let Some(first) = inline(b"--exec-batch") {
                    start_command(true, Some(first))?;
                } else if let Some(size) = inline(b"--size") {
                    l.sizes.push(named_size(size)?);
                } else if let Some(when) = inline(b"--strip-cwd-prefix") {
                    l.strip = Some(match when {
                        b"auto" => When::Auto,
                        b"always" => When::Always,
                        b"never" => When::Never,
                        _ => return Err(Fault::Usage),
                    });
                } else if long_takes_word(v) {
                    expect = Expect::Other;
                    l.flags.push(text(v)?);
                } else if let Some(ext) = inline(b"--extension")
                    && text(v).is_err()
                {
                    l.raw_exts.push(ext.to_vec());
                } else if inline(b"--exclude").is_some() {
                    l.flags.push(text(v).map_err(|_| Fault::NotText)?);
                } else {
                    l.flags.push(text(v)?);
                }
            }
            _ => {
                let (next, ext) = cluster(v);
                match (text(v), ext) {
                    (Ok(s), _) => {
                        expect = next;
                        l.flags.push(s);
                    }
                    (Err(_), Some(at)) => {
                        if at > 2 {
                            l.flags.push(text(&v[..at - 1])?);
                        }
                        l.raw_exts.push(v[at..].to_vec());
                    }
                    (Err(f), None) => {
                        // Only an exclusion insists on text; any other raw byte is a bad flag.
                        let known = |c: &u8| {
                            c.is_ascii() && by_short(*c as char).is_none_or(|f| f.value.is_none())
                        };
                        let stop = v[1..].iter().find(|c| !known(c));
                        return Err(if stop == Some(&b'E') {
                            Fault::NotText
                        } else {
                            f
                        });
                    }
                }
            }
        }
    }
    if expect != Expect::Nothing {
        return fail(missing(expect, &l.flags));
    }
    if let Some(words) = command {
        l.exec.push(finish(words, batch)?);
    }
    Ok(l)
}

/// The numeric value of a flag's last occurrence.
fn number(hits: &[Hit], long: &str) -> Res<Option<u64>> {
    let Some(h) = hits.iter().rfind(|h| h.long == long) else {
        return Ok(None);
    };
    let digits = h.value.strip_prefix('+').unwrap_or(&h.value);
    let expected = if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        "a number".to_string()
    } else {
        match digits.parse() {
            Ok(n) => return Ok(Some(n)),
            Err(_) => format!("a number at most {}", u64::MAX),
        }
    };
    let name = by_long(long).and_then(|f| f.value).unwrap_or_default();
    usage_error(format!(
        "invalid value '{}' for '--{long} <{name}>': expected {expected}",
        h.value
    ))
}

fn when(hits: &[Hit], long: &str, expected: &str) -> Res<Option<When>> {
    let Some(h) = hits.iter().rfind(|h| h.long == long) else {
        return Ok(None);
    };
    Ok(Some(match &h.value[..] {
        "auto" => When::Auto,
        "always" => When::Always,
        "never" => When::Never,
        v => {
            let name = long.to_uppercase();
            return usage_error(format!(
                "invalid value '{v}' for '--{long} <{name}>': expected one of: {expected}"
            ));
        }
    }))
}

pub(crate) fn want(s: &str) -> Res<Want> {
    Ok(match s {
        "f" | "file" => Want::File,
        "d" | "directory" | "dir" => Want::Dir,
        "l" | "symlink" => Want::Link,
        "x" | "executable" => Want::Exec,
        "e" | "empty" => Want::Empty,
        "s" | "socket" => Want::Socket,
        "p" | "pipe" => Want::Pipe,
        "b" | "block-device" => Want::Block,
        "c" | "char-device" => Want::Char,
        _ => return fail(format!("invalid value '{s}' for '--type'")),
    })
}

/// An extension without its leading dots, folded for comparison.
pub(crate) fn extension(e: &[u8]) -> Vec<u8> {
    let dots = e.iter().take_while(|b| **b == b'.').count();
    e[dots..].to_ascii_lowercase()
}

/// A mode picked by the last of several flags, where `=false` only withdraws its own.
fn last_of<T: Copy + PartialEq>(hits: &[Hit], table: &[(&str, T)]) -> Option<T> {
    let mut out = None;
    for h in hits {
        if let Some((_, k)) = table.iter().find(|(l, _)| *l == h.long) {
            if h.value == "true" {
                out = Some(*k);
            } else if out == Some(*k) {
                out = None;
            }
        }
    }
    out
}

/// Parses the arguments after the program name.
pub fn parse(args: &[Vec<u8>]) -> Res<Options> {
    let line = scan(args)?;
    let one = |w: &String| w == "--one-result" || w.starts_with("--one-result=");
    if line.flags.iter().any(one) {
        return Err(Fault::Usage);
    }
    let hits = read_flags(&line.flags)?;
    let max_depth = number(&hits, "max-depth")?;
    let min_depth = number(&hits, "min-depth")?;
    let threads = number(&hits, "threads")?;
    let max_results = number(&hits, "max-results")?;
    let exact_depth = number(&hits, "exact-depth")?;
    let color = when(&hits, "color", "never, always, auto")?;
    let batch_size = number(&hits, "batch-size")?;
    let hyperlink = when(&hits, "hyperlink", "auto, always, never")?;

    let last = |long: &str| hits.iter().rfind(|h| h.long == long);
    let on = |long: &str| last(long).is_some_and(|h| h.value == "true");
    let word = |long: &str| last(long).map(|h| h.value.clone());
    let all = |long: &str| -> Vec<String> {
        let mine = hits.iter().filter(|h| h.long == long);
        mine.map(|h| h.value.clone()).collect()
    };
    // The last of several switches that set or clear one setting decides it.
    let toggle = |start: bool, table: &[(&str, bool)]| {
        hits.iter().fold(start, |cur, h| {
            match table.iter().find(|(l, _)| *l == h.long) {
                Some((_, v)) => (h.value == "true") == *v,
                None => cur,
            }
        })
    };
    // These only act when switched on.
    let undo = |start: bool, set: &[&str], clear: &str| {
        hits.iter().fold(start, |cur, h| match h.long {
            l if set.contains(&l) => h.value == "true",
            l if l == clear && h.value == "true" => false,
            _ => cur,
        })
    };

    let mut exts: Vec<Vec<u8>> = all("extension")
        .iter()
        .map(|e| extension(e.as_bytes()))
        .collect();
    exts.extend(line.raw_exts.iter().map(|e| extension(e)));
    let wants = all("type")
        .iter()
        .map(|t| want(t))
        .collect::<Res<Vec<_>>>()?;
    let mut excludes = vec![];
    for g in all("exclude") {
        if let Err(why) = glob::check_syntax(&g) {
            return fail(format!("error parsing glob '{g}': {why}"));
        }
        excludes.push(Glob::parse(&g));
    }
    let prune = on("prune");
    if exact_depth.is_some() {
        if prune {
            return fail("the argument '--prune' cannot be used with '--exact-depth'");
        }
        if max_depth.is_some() || min_depth.is_some() {
            return Err(Fault::Usage);
        }
    }
    if on("exact") && (on("glob") || on("fixed-strings")) {
        return fail("the argument '--exact' cannot be used with '--glob' or '--fixed-strings'");
    }
    let list_details = on("list-details");
    let format = word("format");
    if format.is_some() && list_details {
        return fail("the argument '--format' cannot be used with '--list-details'");
    }
    let quiet = on("quiet") || on("has-results");
    let cap = hits
        .iter()
        .rfind(|h| h.long == "max-results" || h.long == "one-result" && h.value == "true");
    let one_result = cap.is_some_and(|h| h.long == "one-result");
    if quiet && cap.is_some() && !one_result {
        return fail("the argument '--quiet' cannot be used with '--max-results'");
    }
    let max_results = if one_result {
        1
    } else {
        max_results.unwrap_or(0)
    };
    if prune && !line.sizes.is_empty() {
        return fail("the argument '--prune' cannot be used with '--size'");
    }
    let mut exec = line.exec;
    if list_details {
        if !exec.is_empty() {
            return fail("the argument '--list-details' cannot be used with '--exec'");
        }
        // One row per entry: without `-d`, `ls` would expand every matched directory.
        let ls = ["ls", "-l", "-h", "-d"].map(|w| w.as_bytes().to_vec());
        exec.extend(Exec::parse(&ls, true));
    }
    if !exec.is_empty() && (quiet || max_results > 0) {
        return fail("the argument '--exec' cannot be used with '--quiet' or '--max-results'");
    }
    if batch_size.is_some() && !exec.iter().any(|e| e.batch) {
        return fail("the argument '--batch-size' requires '--exec-batch'");
    }
    let search_paths = all("search-path");
    let mut roots = line.roots;
    if !search_paths.is_empty() {
        if !roots.is_empty() {
            return fail("the argument '--search-path' cannot be used with '[PATH]...'");
        }
        roots = search_paths.into_iter().map(String::into_bytes).collect();
    }
    let roots_given = !roots.is_empty();
    if !roots_given {
        roots.push(b".".to_vec());
    }
    if roots_given && line.strip.is_some() {
        return fail("the argument '--strip-cwd-prefix' cannot be used with explicit paths");
    }

    let pattern = line.pattern.unwrap_or_default();
    let kind = last_of(
        &hits,
        &[
            ("fixed-strings", Kind::Literal),
            ("glob", Kind::Glob),
            ("exact", Kind::Exact),
            ("regex", Kind::Regex),
        ],
    );
    // Without the withdrawn flag, one that is still on decides.
    let kind = kind
        .or_else(|| on("glob").then_some(Kind::Glob))
        .or_else(|| on("fixed-strings").then_some(Kind::Literal));
    let meta_chars = |p: &[u8]| p.iter().any(|b| b"^$.*+?()[]{}|\\".contains(b));
    let plain = if meta_chars(&pattern) {
        Kind::Regex
    } else {
        Kind::Literal
    };
    let kind_or = kind.unwrap_or(plain);
    if std::str::from_utf8(&pattern).is_err() && matches!(kind_or, Kind::Glob | Kind::Regex) {
        return Err(Fault::NotText);
    }
    // Smart case: any uppercase ASCII letter makes the search exact.
    let smart = !pattern.iter().any(u8::is_ascii_uppercase);
    let fold = last_of(&hits, &[("ignore-case", true), ("case-sensitive", false)])
        .or_else(|| on("case-sensitive").then_some(false))
        .or_else(|| on("ignore-case").then_some(true));
    let undo_hidden = undo(false, &["hidden", "unrestricted"], "no-hidden");
    Ok(Options {
        pattern,
        kind: kind_or,
        fold: fold.unwrap_or(smart),
        full_path: on("full-path"),
        ands: all("and"),
        and_kind: kind.unwrap_or(Kind::Regex),
        roots,
        roots_given,
        exts,
        wants,
        excludes,
        hidden: undo_hidden,
        no_ignore: toggle(false, &[("no-ignore", true), ("unrestricted", true)]),
        ignore_vcs: toggle(true, &[("no-ignore-vcs", false), ("ignore-vcs", true)]),
        ignore_parent: toggle(
            true,
            &[("no-ignore-parent", false), ("ignore-parent", true)],
        ),
        require_git: toggle(true, &[("no-require-git", false), ("require-git", true)]),
        ignore_files: all("ignore-file"),
        ignore_contain: all("ignore-contain"),
        follow: toggle(false, &[("follow", true), ("no-follow", false)]),
        threads: threads.unwrap_or(0),
        min_depth: exact_depth.or(min_depth).unwrap_or(1),
        min_depth_given: exact_depth.or(min_depth).is_some(),
        max_depth: exact_depth.or(max_depth),
        max_results,
        print0: on("print0"),
        absolute: undo(false, &["absolute-path"], "relative-path"),
        strip: line.strip.unwrap_or(When::Auto),
        quiet,
        color: color.unwrap_or(When::Auto),
        hyperlink: hyperlink.unwrap_or(When::Never),
        tracked: on("tracked"),
        prune,
        one_file_system: on("one-file-system"),
        show_errors: on("show-errors"),
        meta: MetaFilter {
            sizes: line.sizes,
            ..MetaFilter::default()
        },
        newer: word("changed-within"),
        older: word("changed-before"),
        owner: word("owner"),
        exec,
        batch_size: batch_size.unwrap_or(0),
        base_dir: word("base-directory"),
        base: None,
        path_separator: word("path-separator"),
        format,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(args: &[&str]) -> String {
        let raw: Vec<_> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
        match parse(&raw) {
            Err(Fault::Message(m)) => m,
            other => panic!("{:?}", other.err()),
        }
    }

    #[test]
    fn typos_get_the_closest_flag() {
        assert!(message(&["--hiden"]).contains("'--hidden'"));
        assert!(message(&["---hidden"]).contains("'--hidden'"));
        assert!(message(&["--zz"]).contains("use '-- --zz'"));
        assert_eq!(distance(b"ca", b"ac"), 1);
    }

    #[test]
    fn later_flags_win() {
        let p = |a: &[&str]| {
            let raw: Vec<_> = a.iter().map(|a| a.as_bytes().to_vec()).collect();
            parse(&raw).ok().unwrap()
        };
        assert_eq!(p(&["-1", "--max-results", "5"]).max_results, 5);
        assert_eq!(p(&["--max-results", "5", "-1"]).max_results, 1);
        assert!(!p(&["-H", "--no-hidden"]).hidden);
        assert_eq!(p(&["-g", "--regex", "x"]).kind, Kind::Regex);
        assert!(p(&["-HI"]).no_ignore);
    }
}
