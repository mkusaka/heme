//! The command line: `hfzf [OPTIONS] [QUERY] [FILE]`.
use crate::cli::{self, Error, Matches, Operands, Opt, Stop, Take, first_bad};
use crate::query::Case;

const OPTS: &[Opt] = &[
    Opt::value(b'f', "query", "Q"),
    Opt::value(0, "filter", "Q"),
    Opt::value(0, "limit", "N"),
    Opt::value(b'j', "threads", "N"),
    Opt::flag(b'i', "ignore-case"),
    Opt::flag(0, "case-sensitive"),
    Opt::flag(0, "exact"),
    Opt::flag(0, "no-sort"),
    Opt::flag(0, "score"),
    Opt::flag(0, "highlight"),
    Opt::value(0, "color", "WHEN"),
    Opt::flag(0, "read0"),
    Opt::flag(0, "print0"),
];
const MAX_THREADS: usize = 8;

pub struct Options {
    pub query: String,
    /// `None` for standard input.
    pub file: Option<Vec<u8>>,
    pub limit: Option<u64>,
    pub threads: usize,
    pub case: Case,
    pub exact: bool,
    pub sort: bool,
    pub score: bool,
    pub color: bool,
    pub read0: bool,
    pub print0: bool,
}

pub enum Exit {
    Info(Stop),
    Usage,
    /// An argument that is not UTF-8.
    Bytes(String),
}

impl From<Error> for Exit {
    fn from(e: Error) -> Exit {
        match e {
            Error::BadUtf8 { .. } => Exit::Bytes(cli::describe(&e, OPTS, true)),
            _ => Exit::Usage,
        }
    }
}

/// The first short option of `arg` besides `-i`, `-h` and `-V`, and whether it is the last.
fn cluster(arg: &[u8]) -> Option<(u8, bool)> {
    let name = arg.strip_prefix(b"-")?;
    let end = name.iter().position(|b| !matches!(b, b'i' | b'h' | b'V'))?;
    Some((name[end], end + 1 == name.len()))
}

/// Whether `arg` is an option whose value is the next argument.
fn takes_next(arg: &[u8]) -> bool {
    if let Some(name) = arg.strip_prefix(b"--") {
        let takes = |o: &Opt| o.take != Take::Flag && o.long.as_bytes() == name;
        return name == b"completions" || OPTS.iter().any(takes);
    }
    matches!(cluster(arg), Some((b'f' | b'j', true)))
}

/// `-0` and `-n` were options once. They are refused even next to `--help`.
fn has_removed_flag(args: &[Vec<u8>]) -> bool {
    let mut args = args.iter().take_while(|a| *a != b"--");
    while let Some(arg) = args.next() {
        if !arg.starts_with(b"--") && matches!(cluster(arg), Some((b'0' | b'n', _))) {
            return true;
        }
        if takes_next(arg) {
            args.next();
        }
    }
    false
}

/// All operands but the file have to be UTF-8.
fn check_operands(m: &Matches, has_query: bool) -> Result<(), Exit> {
    let file = usize::from(!has_query);
    for (_, o) in m.operands.iter().enumerate().filter(|o| o.0 != file) {
        if let Err(e) = std::str::from_utf8(&o.text) {
            let at = first_bad(&o.text, e);
            let byte = o.text.get(at).copied().unwrap_or(0);
            let index = o.index;
            return Err(Error::BadUtf8 { index, at, byte }.into());
        }
    }
    Ok(())
}

/// Every value of a numeric option, which all have to be plain numbers.
fn number(m: &Matches, name: &str) -> Result<Option<u64>, Exit> {
    let mut last = None;
    for v in m.all(name) {
        let digits = !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit());
        last = v.parse().ok().filter(|_| digits);
        if last.is_none() {
            return Err(Exit::Usage);
        }
    }
    Ok(last)
}

pub fn parse(args: &[Vec<u8>]) -> Result<Options, Exit> {
    // `+i` is short for `--case-sensitive`, except as the value of an option.
    let mut words = args.to_vec();
    let mut i = 0;
    while i < words.len() && words[i] != b"--" {
        if words[i] == b"+i" {
            words[i] = b"--case-sensitive".to_vec();
        } else if takes_next(&words[i]) {
            i += 1;
        }
        i += 1;
    }
    let mut m = cli::parse(OPTS, &words, &Matches::default(), &Operands::ANY)?;
    let has_query = m.has("query") || m.has("filter");
    if let Some(info) = m.info {
        check_operands(&m, has_query)?;
        if has_removed_flag(args) {
            return Err(Exit::Usage);
        }
        return Err(Exit::Info(info));
    }
    let limit = number(&m, "limit")?;
    let threads = number(&m, "threads")?;
    let color = match m.last("color") {
        None | Some("never") => false,
        Some("always") => true,
        Some(_) => return Err(Exit::Usage),
    };
    let threads = match threads.map(usize::try_from) {
        None => MAX_THREADS,
        Some(Ok(n @ 1..=MAX_THREADS)) => n,
        Some(_) => return Err(Exit::Usage),
    };
    // Of options that contradict each other the last one counts.
    let last = |a: &str, b: &str| m.hits.iter().rfind(|h| h.name == a || h.name == b);
    let case = match last("ignore-case", "case-sensitive") {
        None => Case::Smart,
        Some(h) if h.name == "ignore-case" => Case::Insensitive,
        Some(_) => Case::Sensitive,
    };
    let color = last("highlight", "color").is_some_and(|h| h.name == "highlight" || color);
    let query = last("query", "filter").map(|h| h.value.clone());
    check_operands(&m, has_query)?;
    let mut operands = std::mem::take(&mut m.operands).into_iter();
    let query = match query {
        Some(q) => q,
        None => {
            let first = operands.next().map(|o| o.text).unwrap_or_default();
            String::from_utf8(first).expect("checked above")
        }
    };
    let file = operands.next().filter(|o| o.literal || o.text != b"-");
    if operands.next().is_some() {
        return Err(Exit::Usage);
    }
    Ok(Options {
        query,
        file: file.map(|o| o.text),
        limit,
        threads,
        case,
        exact: m.has("exact"),
        sort: !m.has("no-sort"),
        score: m.has("score"),
        color,
        read0: m.has("read0"),
        print0: m.has("print0"),
    })
}
