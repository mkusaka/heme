//! The command line: `hfzf [OPTIONS] [QUERY] [FILE]`.
use crate::query::Case;
use heme_cli::{
    Attrs, ColorMode, Kind, Matches, ParseError, ROOT, Spec, Usage, UsageKind, Utf8Error,
};

pub const MAX_THREADS: u64 = 8;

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
    /// Text for standard output.
    Info(String),
    Usage,
    /// An argument that is not UTF-8.
    Bytes(String),
}

impl From<Box<Usage>> for Exit {
    fn from(u: Box<Usage>) -> Exit {
        match u.kind {
            UsageKind::Error(e) => utf8_error(e).map_or(Exit::Usage, Exit::Bytes),
            _ => Exit::Usage,
        }
    }
}

/// The text of an error about an argument that is not UTF-8. A word of the user can look like one,
/// so the whole text has to be right.
pub fn utf8_error(e: ParseError) -> Option<String> {
    let ParseError::Custom { message, .. } = e else {
        return None;
    };
    let text = message.strip_prefix("argument ")?.strip_suffix(')')?;
    let (index, rest) = text.split_once(" is not valid UTF-8 (byte ")?;
    let (at, byte) = rest.split_once(": 0x")?;
    let e = Utf8Error {
        index: index.parse().ok()?,
        at: at.parse().ok()?,
        byte: u8::from_str_radix(byte, 16).ok()?,
    };
    (e.to_string() == message).then_some(message)
}

pub fn spec() -> Spec {
    let mut s = Spec::new(
        "hfzf",
        "hfzf - a non-interactive fuzzy filter for candidate lines",
    )
    .version(concat!("hfzf ", env!("CARGO_PKG_VERSION")))
    .usage_lines(&["hfzf [OPTIONS] [QUERY] [FILE]"])
    .after_help(include_str!("after_help.txt"));
    let value =
        |name: &str, help: &str| Attrs::option().last_wins(true).value_name(name).help(help);
    let query = value("Q", "the query (default: the first free argument)");
    s.arg(ROOT, "query", Kind::Maybe, query.short("f").prescan(true));
    let filter = value("Q", "alias for --query").prescan(true);
    s.arg(ROOT, "filter", Kind::Maybe, filter);
    let limit = value("N", "print at most N matches (default: every match)");
    s.arg(ROOT, "limit", Kind::Maybe, limit);
    let threads = value("N", "maximum scoring workers for large inputs");
    s.arg(ROOT, "threads", Kind::Maybe, threads.short("j"));
    for (field, short, help) in [
        ("ignore_case", "i", "compare without case"),
        ("case_sensitive", "", "compare with case (also +i)"),
        (
            "exact",
            "",
            "every plain term is a substring, not fuzzy (' flips one back)",
        ),
        ("no_sort", "", "keep input order instead of best first"),
        ("score", "", "prefix each line with its score and a tab"),
        ("highlight", "", "paint the matched bytes"),
    ] {
        s.flag(ROOT, field, short, help);
    }
    let color = value("WHEN", "paint the matched bytes (always or never)");
    s.arg(ROOT, "color", Kind::One, color.default("never"));
    s.flag(ROOT, "read0", "", "candidates are NUL separated");
    s.flag(ROOT, "print0", "", "terminate each match with NUL");
    let operands = Attrs::positional()
        .value_name("ARG")
        .help("optional QUERY followed by optional FILE")
        .raw_bytes(true);
    s.arg(ROOT, "pos", Kind::Many, operands);
    s
}

/// `-0` and `-n` were options once. They are refused even next to `--help`.
fn has_removed_flag(s: &Spec, args: &[Vec<u8>]) -> bool {
    let mut args = args.iter();
    while let Some(arg) = args.next().filter(|a| *a != b"--") {
        if arg.len() < 2 || arg[0] != b'-' {
            continue;
        }
        if arg[1] != b'-' {
            let first = arg[1..].iter().find(|b| !matches!(b, b'i' | b'h' | b'V'));
            if matches!(first, Some(b'0' | b'n')) {
                return true;
            }
        }
        for _ in 0..s.next_value_words(arg) {
            args.next();
        }
    }
    false
}

/// Whether an option gives the query, as far as that can be told next to `--help`.
fn has_query_flag(s: &Spec, words: &[Vec<u8>]) -> bool {
    let text = |w: &Vec<u8>| String::from_utf8(w.clone()).unwrap_or("x".into());
    let words: Vec<String> = words.iter().map(text).collect();
    let hits = s.prescan(&words);
    hits.iter()
        .any(|h| matches!(s.field(h.arg), "query" | "filter") && h.text.is_some())
}

fn text(words: &[Vec<u8>], index: usize) -> Result<String, Exit> {
    let word = &words[index - 1..index];
    heme_cli::decode_words(word)
        .map(|mut w| w.remove(0))
        .map_err(|e| Exit::Bytes(Utf8Error { index, ..e }.to_string()))
}

/// All operands but the file have to be UTF-8. `operands` are positions from 1.
fn check_operands(words: &[Vec<u8>], operands: &[usize], has_query: bool) -> Result<(), Exit> {
    let file = usize::from(!has_query);
    for (_, index) in operands.iter().enumerate().filter(|o| o.0 != file) {
        text(words, *index)?;
    }
    Ok(())
}

pub fn parse(args: &[Vec<u8>]) -> Result<Options, Exit> {
    let s = spec();
    // `+i` is short for `--case-sensitive`, except as the value of an option.
    let mut words = args.to_vec();
    let mut operands = Vec::new();
    let (mut skip, mut literal) = (0, false);
    for (i, w) in words.iter_mut().enumerate() {
        if literal {
            operands.push(i + 1);
        } else if skip > 0 {
            skip -= 1;
        } else if w == b"--" {
            literal = true;
        } else if w == b"+i" {
            *w = b"--case-sensitive".to_vec();
        } else if w.len() > 1 && w[0] == b'-' {
            skip = s.next_value_words(w);
        } else {
            operands.push(i + 1);
        }
    }
    let m = match s.matches_bytes(&words) {
        Ok(m) => m,
        Err(u) if u.code == 0 => {
            check_operands(&words, &operands, has_query_flag(&s, &words))?;
            if has_removed_flag(&s, args) {
                return Err(Exit::Usage);
            }
            return Err(Exit::Info(u.message));
        }
        Err(u) => return Err(u.into()),
    };
    options(&m, &words, &operands)
}

fn options(m: &Matches, words: &[Vec<u8>], operands: &[usize]) -> Result<Options, Exit> {
    let flag = |field: &str| m.has(ROOT, field);
    let limit: Option<u64> = m.read(ROOT, "limit")?;
    let threads: Option<u64> = m.read(ROOT, "threads")?;
    let color = match m.read(ROOT, "color")? {
        ColorMode::Auto => return Err(Exit::Usage),
        color => color == ColorMode::Always,
    };
    let threads = threads.unwrap_or(MAX_THREADS);
    if !(1..=MAX_THREADS).contains(&threads) {
        return Err(Exit::Usage);
    }
    // Of options that contradict each other the last one counts.
    let case = match m.last_of(ROOT, &["ignore_case", "case_sensitive"]) {
        None => Case::Smart,
        Some("ignore_case") => Case::Insensitive,
        Some(_) => Case::Sensitive,
    };
    let color = match m.last_of(ROOT, &["highlight", "color"]) {
        None => false,
        Some("highlight") => true,
        Some(_) => color,
    };
    let signed = |field: &str| m.texts(ROOT, field).iter().any(|t| t.starts_with('+'));
    if signed("limit") || signed("threads") {
        return Err(Exit::Usage);
    }
    let query = m.last_of(ROOT, &["query", "filter"]);
    let query = query.and_then(|field| m.text(ROOT, field));
    check_operands(words, operands, query.is_some())?;
    let mut rest = m.raw_operands(ROOT, "pos").into_iter();
    let query = match (query, rest.len()) {
        (Some(q), _) => q,
        (None, 0) => String::new(),
        (None, _) => {
            rest.next();
            text(words, operands[0])?
        }
    };
    let file = rest.next();
    if rest.next().is_some() {
        return Err(Exit::Usage);
    }
    let file = file.filter(|o| o.after_double_dash || o.path != b"-");
    Ok(Options {
        query,
        file: file.map(|o| o.path),
        limit,
        threads: threads as usize,
        case,
        exact: flag("exact"),
        sort: !flag("no_sort"),
        score: flag("score"),
        color,
        read0: flag("read0"),
        print0: flag("print0"),
    })
}
