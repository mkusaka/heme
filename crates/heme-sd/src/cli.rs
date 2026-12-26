//! Command line. Errors are worded like clap's, as in Blood.
use crate::replace::Flags;

pub const VERSION: &str = concat!("hsd ", env!("CARGO_PKG_VERSION"), "\n");
pub const HELP: &str = r#"usage: hsd [OPTIONS] FIND REPLACE [FILES...]

Find and replace text across stdin or files (atomic in-place rename).
With no FILE, or when FILE is - before --, read stdin (use -- - for a literal -).

Options:
  -F, --fixed-strings         Treat FIND and REPLACE as literal strings (no escape or $ expansion)
  -p, --preview               Print unified diff preview to stdout without modifying files
  -n, --max-replacements N    Cap replacements per file (0 = unlimited)
  -f, --flags FLAGS           Match flags: c (case-sensitive), e (disable multi-line), i (ignore-case), m (multi-line, default), s (dot matches newline), w (whole-word)
  -s, --stdin                 Read from standard input and write to standard output
      --json                  Print JSON summary {files_scanned, files_changed, replacements, preview?}
      --completions SHELL     Print shell completion script (bash, zsh, or fish) and exit 0
  -h, --help                  Show this help and exit 0
  -V, --version               Show version and exit 0

Replacement syntax (regex mode):
  \n, \r, \t, \\              Newline, carriage return, tab, backslash
  \b, \f, \', \"              Backspace, form feed, single quote, double quote
  \xHH, \uHHHH, \NN, \NNN     Hex, Unicode, or octal (UTF-8 output)
  Invalid escapes keep all backslashes literal.
  $$                          Literal $
  $0, ${0}                    Entire matched text
  $1, ${1}                    Numbered capture group (1-based)
  $name, ${name}              Named capture group ((?P<name>...) or (?<name>...))

Exit codes: 0 success (including EPIPE), 2 usage / regex / capture / I/O error.
"#;

pub enum Target {
    Stdin,
    File(Vec<u8>),
}

pub struct Options {
    pub fixed: bool,
    pub preview: bool,
    pub json: bool,
    pub max: u64,
    pub flags: Flags,
    pub find: String,
    pub replace: String,
    pub targets: Vec<Target>,
}

pub enum Command {
    Run(Options),
    Print(&'static str),
}

const LONG_NAMES: [&str; 6] = [
    "fixed-strings",
    "preview",
    "max-replacements",
    "flags",
    "stdin",
    "json",
];
const MAX_NAME: &str = "--max-replacements <MAX_REPLACEMENTS>";
const FLAGS_NAME: &str = "--flags <FLAGS>";

fn usage(message: &str) -> String {
    format!(
        "error: {message}\n\nUsage: hsd [OPTIONS] <FIND> <REPL> [FILES]...\n\n\
         For more information, try '--help'.\n (try `hsd --help`)"
    )
}

/// Edits (including swaps of neighbours) between two names, or `None` above `cap`.
fn distance(a: &str, b: &str, cap: usize) -> Option<usize> {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    d[0] = (0..=b.len()).collect();
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let change = d[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = change.min(d[i - 1][j] + 1).min(d[i][j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    Some(d[a.len()][b.len()]).filter(|n| *n <= cap)
}

fn unexpected(flag: &str) -> String {
    let name = flag.trim_start_matches('-');
    let cap = match name.len() {
        0..=2 => 0,
        3..=6 => 2,
        7..=64 => 3,
        _ => 0,
    };
    let close = LONG_NAMES
        .iter()
        .filter(|_| cap > 0)
        .filter_map(|n| Some((distance(n, name, cap)?, n)))
        .min_by_key(|(d, _)| *d);
    let tip = match close {
        Some((_, n)) => format!("a similar argument exists: '--{n}'"),
        None => format!("to pass '{flag}' as a value, use '-- {flag}'"),
    };
    usage(&format!(
        "unexpected argument '{flag}' found\n\n  tip: {tip}"
    ))
}

fn invalid(value: &str, name: &str, why: &str) -> String {
    usage(&format!("invalid value '{value}' for '{name}': {why}"))
}

fn completion(shell: &str) -> Result<&'static str, String> {
    match shell {
        "bash" => Ok(include_str!("completions/hsd.bash")),
        "zsh" => Ok(include_str!("completions/hsd.zsh")),
        "fish" => Ok(include_str!("completions/hsd.fish")),
        _ => Err(invalid(
            shell,
            "--completions",
            "expected bash, zsh or fish",
        )),
    }
}

fn number(v: &str) -> Result<u64, String> {
    let digits = v.strip_prefix('+').unwrap_or(v);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid(v, MAX_NAME, "expected a number"));
    }
    digits.parse().map_err(|_| {
        let why = format!("expected a number at most {}", u64::MAX);
        invalid(v, MAX_NAME, &why)
    })
}

pub fn parse_flags(groups: &[String]) -> Result<Flags, String> {
    let mut f = Flags::default();
    for c in groups.iter().flat_map(|g| g.chars()) {
        match c {
            'i' => f.ignore_case = true,
            'c' => f.ignore_case = false,
            'm' => f.multiline = true,
            'e' => f.multiline = false,
            's' => f.dot_all = true,
            'w' => f.whole_word = true,
            _ => {
                return Err(format!("unknown flag '{c}' (supported: c, e, i, m, s, w)"));
            }
        }
    }
    Ok(f)
}

#[derive(Default)]
struct Parser {
    fixed: bool,
    preview: bool,
    json: bool,
    stdin: bool,
    max: Vec<String>,
    flags: Vec<String>,
    words: Vec<String>,
    targets: Vec<Target>,
    /// `--help` or `--version` was seen. Later mistakes no longer matter.
    early: Option<&'static str>,
}

/// An option that takes a value.
#[derive(Clone, Copy)]
enum Valued {
    Max,
    Flags,
    Completions,
}

pub fn parse(args: Vec<Vec<u8>>) -> Result<Command, String> {
    let mut p = Parser::default();
    let mut only_operands = false;
    let mut it = args.into_iter().enumerate();
    let text = |i: usize, v: Vec<u8>| {
        String::from_utf8(v).map_err(|e| {
            let at = e.utf8_error().valid_up_to();
            let b = e.as_bytes()[at];
            let n = i + 1;
            usage(&format!(
                "argument {n} is not valid UTF-8 (byte {at}: 0x{b:02x})"
            ))
        })
    };
    while let Some((i, a)) = it.next() {
        if only_operands || a == b"-" || !a.starts_with(b"-") {
            if p.words.len() < 2 {
                p.words.push(text(i, a)?);
            } else if a == b"-" && !only_operands {
                p.targets.push(Target::Stdin);
            } else {
                p.targets.push(Target::File(a));
            }
            continue;
        }
        if a == b"--" {
            only_operands = true;
            continue;
        }
        let a = text(i, a)?;
        let pending = if a.starts_with("--") {
            p.long(&a)?
        } else {
            p.short(&a)?
        };
        let Some((option, inline)) = pending else {
            continue;
        };
        let value = match inline
            .map(Ok)
            .or_else(|| it.next().map(|(j, v)| text(j, v)))
        {
            Some(v) => v?,
            None if p.early.is_some() => break,
            None => {
                let name = match option {
                    Valued::Max => MAX_NAME,
                    Valued::Flags => FLAGS_NAME,
                    Valued::Completions => "--completions",
                };
                return Err(usage(&format!(
                    "a value is required for '{name}' but none was supplied"
                )));
            }
        };
        match option {
            Valued::Max => p.max.push(value),
            Valued::Flags => p.flags.push(value),
            Valued::Completions if p.early.is_some() => {}
            Valued::Completions => return completion(&value).map(Command::Print),
        }
    }
    p.finish()
}

type Pending = Option<(Valued, Option<String>)>;

impl Parser {
    /// Sets an option without a value; `false` when there is none by that letter.
    fn flag(&mut self, letter: char) -> bool {
        match letter {
            'F' => self.fixed = true,
            'p' => self.preview = true,
            's' => self.stdin = true,
            'h' => self.early = self.early.or(Some(HELP)),
            'V' => self.early = self.early.or(Some(VERSION)),
            _ => return false,
        }
        true
    }

    fn long(&mut self, a: &str) -> Result<Pending, String> {
        let (name, value) = match a[2..].split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (&a[2..], None),
        };
        let valued = match name {
            "max-replacements" => Some(Valued::Max),
            "flags" => Some(Valued::Flags),
            "completions" => Some(Valued::Completions),
            _ => None,
        };
        if let Some(v) = valued {
            return Ok(Some((v, value)));
        }
        let letter = match name {
            "fixed-strings" => 'F',
            "preview" => 'p',
            "stdin" => 's',
            "help" => 'h',
            "version" => 'V',
            "json" => 'j',
            _ if self.early.is_some() => return Ok(None),
            "" => return Err(unexpected(a)),
            _ => return Err(unexpected(&format!("--{name}"))),
        };
        if let Some(v) = value {
            if self.early.is_some() {
                return Ok(None);
            }
            return Err(usage(&format!(
                "unexpected value '{v}' for '--{name}' found; no more were expected"
            )));
        }
        if letter == 'j' {
            self.json = true;
        } else {
            self.flag(letter);
        }
        Ok(None)
    }

    fn short(&mut self, a: &str) -> Result<Pending, String> {
        // `-h` excuses mistakes in later arguments, but not in its own.
        let forgiving = self.early.is_some();
        for (i, c) in a.char_indices().skip(1) {
            let option = match c {
                'n' => Valued::Max,
                'f' => Valued::Flags,
                _ if self.flag(c) => continue,
                _ if forgiving => return Ok(None),
                _ => return Err(unexpected(&format!("-{c}"))),
            };
            let rest = &a[i + 1..];
            return Ok(Some((option, (!rest.is_empty()).then(|| rest.into()))));
        }
        Ok(None)
    }

    fn finish(self) -> Result<Command, String> {
        if let Some(text) = self.early {
            return Ok(Command::Print(text));
        }
        let Ok([find, replace]) = <[String; 2]>::try_from(self.words.clone()) else {
            let missing = ["\n  <FIND>", "\n  <REPL>"][self.words.len()..].concat();
            return Err(usage(&format!(
                "the following required arguments were not provided:{missing}"
            )));
        };
        let mut max = 0;
        for v in &self.max {
            max = number(v)?;
        }
        let flags = parse_flags(&self.flags)?;
        let mut targets = self.targets;
        if self.stdin && !matches!(targets[..], [] | [Target::Stdin]) {
            return Err("--stdin cannot be combined with file paths (try `hsd --help`)".into());
        }
        if targets.is_empty() {
            targets.push(Target::Stdin);
        }
        Ok(Command::Run(Options {
            fixed: self.fixed,
            preview: self.preview,
            json: self.json,
            max,
            flags,
            find,
            replace,
            targets,
        }))
    }
}
