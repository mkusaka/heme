//! The command line. A first pass finds every option, so an unknown flag wins over a bad value;
//! a second pass applies them in order.
use crate::input::{Source, shown};
use crate::json::{self, Keys, Mode};
use crate::os;
use crate::value::{Obj, Value};
use crate::write::{Format, Style};
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

pub const VERSION: &str = concat!("hjq ", env!("CARGO_PKG_VERSION"), "\n");
pub const BUILD: &str = "hjq: Rust native\n";
pub const HELP: &str = "\
hjq - a streaming JSON query tool

Usage: hjq [options] [--] FILTER [FILE...]

Options:
  -c, --compact-output     one line per value
  -b, --binary             no-op (hjq always writes raw bytes without CRLF translation)
  -r, --raw-output         write strings without their quotes
      --raw-output0        write strings without their quotes, NUL after each value
  -j, --join-output        raw strings, no newline after each value
  -a, --ascii-output       escape non-ASCII characters in output strings
  -S, --sort-keys          write objects' keys in sorted order
  -s, --slurp              read the whole input as one array
  -R, --raw-input          read each line of input as a string
  -n, --null-input         run the filter once with null as its input
  -e, --exit-status        the exit code says whether the last value was truthy
  -C, --color-output       colorize JSON output (even when stdout is not a TTY)
  -M, --monochrome-output  disable colored output
      --seq                parse input and emit output as RFC 7464 JSON text sequences
      --stream             parse input as streaming [path, value] / [path] events
      --stream-errors      like --stream, reporting parse errors as [message, path]
      --unbuffered         flush after every value
      --tab                indent with one tab per level
      --indent N           indent with N spaces per level (-1 for tabs, 0..7, default 2)
  -f, --from-file F        read the filter from a file
  -L, --library-path DIR   search modules in DIR
      --arg N V            bind the string VALUE to NAME
      --argjson N V        bind the JSON value VALUE to NAME
      --slurpfile N F      bind the JSON values of file F as an array to NAME
      --rawfile N F        bind the whole text of file F to NAME
      --args               read the remaining arguments as strings (ARGS.positional)
      --jsonargs           read the remaining arguments as JSON texts (ARGS.positional)
      --build-configuration  show the build configuration
  -h, --help               this text
  -V, --version            the version

With no FILE, or when FILE is -, read standard input (use -- - for a literal -).
";

#[derive(Clone, Copy, PartialEq)]
enum Opt {
    Compact,
    Binary,
    Raw,
    Join,
    Sort,
    Slurp,
    Null,
    Exit,
    RawInput,
    Raw0,
    Seq,
    Stream,
    StreamErrors,
    Ascii,
    Color,
    Mono,
    Unbuffered,
    Indent,
    Tab,
    From,
    Arg,
    ArgJson,
    SlurpFile,
    RawFile,
    Args,
    JsonArgs,
    Library,
    Build,
    Help,
    Version,
}

const OPTS: &[(Opt, u8, &str)] = &[
    (Opt::Compact, b'c', "compact-output"),
    (Opt::Binary, b'b', "binary"),
    (Opt::Raw, b'r', "raw-output"),
    (Opt::Join, b'j', "join-output"),
    (Opt::Sort, b'S', "sort-keys"),
    (Opt::Slurp, b's', "slurp"),
    (Opt::Null, b'n', "null-input"),
    (Opt::Exit, b'e', "exit-status"),
    (Opt::RawInput, b'R', "raw-input"),
    (Opt::Raw0, 0, "raw-output0"),
    (Opt::Seq, 0, "seq"),
    (Opt::Stream, 0, "stream"),
    (Opt::StreamErrors, 0, "stream-errors"),
    (Opt::Ascii, b'a', "ascii-output"),
    (Opt::Color, b'C', "color-output"),
    (Opt::Mono, b'M', "monochrome-output"),
    (Opt::Unbuffered, 0, "unbuffered"),
    (Opt::Indent, 0, "indent"),
    (Opt::Tab, 0, "tab"),
    (Opt::From, b'f', "from-file"),
    (Opt::Arg, 0, "arg"),
    (Opt::ArgJson, 0, "argjson"),
    (Opt::SlurpFile, 0, "slurpfile"),
    (Opt::RawFile, 0, "rawfile"),
    (Opt::Args, 0, "args"),
    (Opt::JsonArgs, 0, "jsonargs"),
    (Opt::Library, b'L', "library-path"),
    (Opt::Build, 0, "build-configuration"),
    (Opt::Help, b'h', "help"),
    (Opt::Version, b'V', "version"),
];

impl Opt {
    fn values(self) -> usize {
        match self {
            Opt::Indent | Opt::From | Opt::Library => 1,
            Opt::Arg | Opt::ArgJson | Opt::SlurpFile | Opt::RawFile => 2,
            _ => 0,
        }
    }
    /// Whether the `i`-th value is a path, which may be any bytes.
    fn is_path(self, i: usize) -> bool {
        match self {
            Opt::From | Opt::Library => true,
            Opt::SlurpFile | Opt::RawFile => i == 1,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Show {
    Run,
    Help,
    Version,
    Build,
}

pub struct Cli {
    pub fmt: Format,
    pub mono: bool,
    pub color: bool,
    pub slurp: bool,
    pub null_input: bool,
    pub exit_status: bool,
    pub raw_input: bool,
    pub mode: Mode,
    pub unbuffered: bool,
    pub show: Show,
    pub filter: Option<String>,
    pub filter_file: Option<PathBuf>,
    pub vars: Vec<(String, Value)>,
    pub args: Vec<Value>,
    pub files: Vec<Source>,
    pub libraries: Vec<PathBuf>,
}

pub enum Bad {
    Usage(String),
    /// A file named by an option cannot be used.
    File(String),
}

type P<T> = Result<T, Bad>;

fn usage<T>(s: impl Into<String>) -> P<T> {
    Err(Bad::Usage(s.into()))
}

fn utf8(b: &[u8], arg: usize) -> P<&str> {
    std::str::from_utf8(b).or_else(|e| {
        let (at, c) = (e.valid_up_to(), b[e.valid_up_to()]);
        usage(format!(
            "argument {arg} is not valid UTF-8 (byte {at}: 0x{c:02x})"
        ))
    })
}

enum Hit {
    Opt(Opt, Vec<OsString>),
    /// An operand, its argument number, and whether it followed `--`.
    Pos(OsString, usize, bool),
}

struct Scan<'a> {
    argv: &'a [OsString],
    i: usize,
    hits: Vec<Hit>,
}

impl Scan<'_> {
    /// Records an option, whose first value may be attached at byte `from` of its argument.
    fn option(&mut self, o: Opt, flag: &str, attached: Option<usize>) -> P<()> {
        let need = o.values();
        let mut vals = vec![];
        for i in 0..need {
            let (arg, raw, from) = match attached.filter(|_| i == 0) {
                Some(from) => (self.i, &self.argv[self.i - 1], from),
                None => {
                    let Some(v) = self.argv.get(self.i) else {
                        let n = if need == 2 { "two values" } else { "a value" };
                        return usage(format!("flag '{flag}' needs {n}"));
                    };
                    self.i += 1;
                    (self.i, v, 0)
                }
            };
            if !o.is_path(i) {
                utf8(raw.as_bytes(), arg)?;
            }
            vals.push(OsString::from_vec(raw.as_bytes()[from..].to_vec()));
        }
        self.hits.push(Hit::Opt(o, vals));
        Ok(())
    }

    fn long(&mut self, b: &[u8]) -> P<()> {
        let eq = b.iter().position(|c| *c == b'=').filter(|n| *n > 2);
        let name = &b[..eq.unwrap_or(b.len())];
        let Some((o, _, _)) = OPTS.iter().find(|(_, _, n)| n.as_bytes() == &name[2..]) else {
            let all = utf8(b, self.i)?;
            return usage(format!("unknown flag '{}'", &all[..name.len()]));
        };
        let flag = String::from_utf8_lossy(name);
        if let Some(n) = eq.filter(|_| o.values() == 0) {
            let v = &utf8(b, self.i)?[n + 1..];
            return usage(format!("flag '{flag}' takes no value (got '{v}')"));
        }
        self.option(*o, &flag, eq.map(|n| n + 1))
    }

    fn short(&mut self, b: &[u8]) -> P<()> {
        for (i, c) in b.iter().enumerate().skip(1) {
            let Some((o, _, _)) = OPTS.iter().find(|(_, s, _)| s == c && *c != 0) else {
                let c = match b[i..].utf8_chunks().next().map(|u| u.valid()) {
                    Some(s) if !s.is_empty() => s.chars().next().unwrap_or(' '),
                    _ => {
                        utf8(b, self.i)?;
                        ' '
                    }
                };
                return usage(format!("unknown flag '-{c}'"));
            };
            let more = i + 1 < b.len() && o.values() > 0;
            self.option(*o, &format!("-{}", char::from(*c)), more.then_some(i + 1))?;
            if more {
                return Ok(());
            }
        }
        Ok(())
    }

    fn run(&mut self) -> P<()> {
        let mut only = false;
        while let Some(a) = self.argv.get(self.i) {
            self.i += 1;
            let b = a.as_bytes().to_vec();
            if only || b.first() != Some(&b'-') || b.len() == 1 {
                self.hits.push(Hit::Pos(a.clone(), self.i, only));
            } else if b == b"--" {
                only = true;
            } else if b[1] == b'-' {
                self.long(&b)?;
            } else if b[1].is_ascii_alphabetic() || b[1] >= 128 {
                let c = b[1..]
                    .utf8_chunks()
                    .next()
                    .and_then(|u| u.valid().chars().next());
                if c.is_none_or(char::is_alphabetic) {
                    self.short(&b)?;
                } else {
                    self.hits.push(Hit::Pos(a.clone(), self.i, only));
                }
            } else {
                // `-1` and `-.a` are filters, not options.
                self.hits.push(Hit::Pos(a.clone(), self.i, only));
            }
        }
        Ok(())
    }
}

fn indent(s: &str) -> P<Option<usize>> {
    let bad = || usage("--indent takes a number between -1 and 7");
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return bad();
    }
    let n = digits
        .bytes()
        .fold(0, |n: usize, c| (n * 10 + usize::from(c - b'0')).min(8));
    match (s.starts_with('-'), n) {
        (true, 1) => Ok(None),
        (true, 0) => Ok(Some(0)),
        (false, 0..=7) => Ok(Some(n)),
        _ => bad(),
    }
}

fn file_value(o: Opt, name: &str, path: &OsString, keys: &mut Keys) -> P<Value> {
    let path = PathBuf::from(path);
    let p = shown(&path);
    let opt = if o == Opt::RawFile {
        "--rawfile"
    } else {
        "--slurpfile"
    };
    let bad = |why: String| Bad::File(format!("Bad JSON in {opt} {name} {p}: {why}"));
    let data = std::fs::read(&path)
        .map_err(|e| bad(format!("Could not open {p}: {}", os::error_text(&e))))?;
    if o == Opt::RawFile {
        return Ok(Value::Str(json::lossy(&data)));
    }
    json::all(json::strip_bom(&data), keys).map_err(bad)
}

fn json_arg(s: &str, opt: &str, keys: &mut Keys) -> P<Value> {
    json::single(json::strip_bom(s.as_bytes()), keys)
        .or_else(|_| usage(format!("invalid JSON text passed to --{opt}")))
}

pub fn parse(argv: &[OsString]) -> P<Cli> {
    let mut scan = Scan {
        argv,
        i: 0,
        hits: vec![],
    };
    scan.run()?;
    let hits = scan.hits;
    let mut keys = Keys::new();
    let mut c = Cli {
        fmt: Format {
            compact: false,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
            style: Style::Json,
        },
        mono: false,
        color: false,
        slurp: false,
        null_input: false,
        exit_status: false,
        raw_input: false,
        mode: Mode::Values,
        unbuffered: false,
        show: Show::Run,
        filter: None,
        filter_file: None,
        vars: vec![],
        args: vec![],
        files: vec![],
        libraries: vec![],
    };
    c.filter_file = hits.iter().rev().find_map(|h| match h {
        Hit::Opt(Opt::From, v) => Some(PathBuf::from(&v[0])),
        _ => None,
    });
    let mut kind = Opt::From;
    let mut join = false;
    for h in hits {
        let run = c.show == Show::Run;
        let (o, vals) = match h {
            Hit::Opt(o, v) => (o, v),
            Hit::Pos(p, arg, _) if c.filter.is_none() && c.filter_file.is_none() => {
                c.filter = Some(utf8(p.as_bytes(), arg)?.into());
                continue;
            }
            Hit::Pos(p, arg, literal) => {
                if kind == Opt::From {
                    let stdin = !literal && p == "-";
                    c.files.push(if stdin {
                        Source::Stdin
                    } else {
                        Source::File(p.into())
                    });
                    continue;
                }
                let s = utf8(p.as_bytes(), arg)?;
                if kind == Opt::Args {
                    c.args.push(Value::from(s));
                } else if run {
                    c.args.push(json_arg(s, "jsonargs", &mut keys)?);
                }
                continue;
            }
        };
        let text = |i: usize| vals[i].to_string_lossy();
        match o {
            Opt::Compact => c.fmt.compact = true,
            Opt::Binary | Opt::From => {}
            Opt::Raw => c.fmt.style = Style::Raw,
            Opt::Join => join = true,
            Opt::Sort => c.fmt.sorted = true,
            Opt::Slurp => c.slurp = true,
            Opt::Null => c.null_input = true,
            Opt::Exit => c.exit_status = true,
            Opt::RawInput => c.raw_input = true,
            Opt::Raw0 => {
                c.fmt.zero = true;
                c.fmt.style = Style::Raw;
            }
            Opt::Seq => c.fmt.seq = true,
            Opt::Stream if c.mode == Mode::Errors => {}
            Opt::Stream => c.mode = Mode::Events,
            Opt::StreamErrors => c.mode = Mode::Errors,
            Opt::Ascii => c.fmt.ascii = true,
            Opt::Color => c.color = true,
            Opt::Mono => c.mono = true,
            Opt::Unbuffered => c.unbuffered = true,
            Opt::Tab => c.fmt.tab = true,
            Opt::Indent if run => match indent(&text(0))? {
                None => c.fmt.tab = true,
                Some(n) => {
                    c.fmt.tab = false;
                    c.fmt.indent = n;
                }
            },
            Opt::Indent => {}
            Opt::Args | Opt::JsonArgs => kind = o,
            Opt::Library => {
                let dir = PathBuf::from(&vals[0]);
                c.libraries.push(dir.canonicalize().unwrap_or(dir));
            }
            Opt::Help if run => c.show = Show::Help,
            Opt::Version if run => c.show = Show::Version,
            Opt::Build if run => c.show = Show::Build,
            Opt::Help | Opt::Version | Opt::Build => {}
            // The first binding of a name wins, and later ones are not even read.
            Opt::Arg | Opt::ArgJson | Opt::SlurpFile | Opt::RawFile => {
                let name = text(0).into_owned();
                if c.vars.iter().any(|(n, _)| *n == name) || (!run && o != Opt::Arg) {
                    continue;
                }
                let v = match o {
                    Opt::Arg => Value::from(&*text(1)),
                    Opt::ArgJson => json_arg(&text(1), "argjson", &mut keys)?,
                    _ => file_value(o, &name, &vals[1], &mut keys)?,
                };
                c.vars.push((name, v));
            }
        }
    }
    if join {
        c.fmt.style = Style::Join;
    }
    let mut named = Obj::new();
    for (n, v) in &c.vars {
        named.set(n.as_str().into(), v.clone());
    }
    let args = Obj::from_unique(vec![
        ("positional".into(), Value::arr(std::mem::take(&mut c.args))),
        ("named".into(), Value::obj(named)),
    ]);
    // `$ARGS` always names this object, even when `--arg ARGS` was given.
    c.vars.insert(0, ("ARGS".into(), Value::obj(args)));
    Ok(c)
}
