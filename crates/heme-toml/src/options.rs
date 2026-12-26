//! The command line: `htoml [OPTIONS] [FILE]...` and the commands `fmt`, `set` and `del`.
use crate::cli::{self, Matches, Operand, Operands, Opt, Shell, Stop};
use crate::edit::Op;
use crate::fmt::Style;
use crate::path::{self, Seg};
use crate::text::{Error, Spec};

const TOML: Opt = Opt::value(0, "toml", "VER");
const STRING: Opt = Opt::flag(0, "string").aliased("raw");
const IN_PLACE: Opt = Opt::flag(b'i', "in-place");
const OUTPUT: Opt = Opt::path(b'o', "output", "PATH");

const ROOT_OPTS: &[Opt] = &[
    TOML,
    Opt::flag(0, "check"),
    Opt::flag(0, "tagged"),
    Opt::value(0, "get", "PATH"),
    Opt::value(0, "set", "PATH=VALUE"),
    Opt::value(0, "set-str", "PATH=TEXT"),
    Opt::value(0, "del", "PATH"),
    STRING,
    Opt::flag(0, "if-exists"),
    IN_PLACE,
    OUTPUT,
];
const FMT_OPTS: &[Opt] = &[
    Opt::flag(0, "check"),
    IN_PLACE,
    OUTPUT,
    Opt::value(0, "indent", "N"),
    Opt::flag(0, "sort-keys"),
    TOML,
];
const SET_OPTS: &[Opt] = &[STRING, IN_PLACE, OUTPUT, TOML];
const DEL_OPTS: &[Opt] = &[Opt::flag(0, "if-exists"), IN_PLACE, OUTPUT, TOML];

struct Command {
    opts: &'static [Opt],
    operands: Operands,
    usage: &'static str,
    help: &'static str,
}

const ROOT: Command = Command {
    opts: ROOT_OPTS,
    operands: Operands {
        commands: &["fmt", "set", "del"],
        ..Operands::ANY
    },
    usage: "Usage: htoml [OPTIONS] [FILE]...\n       htoml [OPTIONS] <COMMAND>",
    help: include_str!("help/root.txt"),
};
const FMT: Command = Command {
    opts: FMT_OPTS,
    operands: Operands::ANY,
    usage: "Usage: htoml fmt [OPTIONS] [FILE]...",
    help: include_str!("help/fmt.txt"),
};
const SET: Command = Command {
    opts: SET_OPTS,
    operands: Operands::ANY,
    usage: "Usage: htoml set [OPTIONS] [ARG]...",
    help: include_str!("help/set.txt"),
};
const DEL: Command = Command {
    opts: DEL_OPTS,
    operands: Operands {
        commands: &[],
        max: 2,
        text: 1,
    },
    usage: "Usage: htoml del [OPTIONS] <PATH> [FILE]",
    help: include_str!("help/del.txt"),
};

pub enum Exit {
    Help(&'static str),
    Version,
    Completions(Shell),
    Usage(String),
}

pub enum Dest {
    Stdout,
    InPlace,
    File(Vec<u8>),
}

/// A file, or standard input.
pub type Input = Option<Vec<u8>>;

pub enum Action {
    Check(Vec<Input>),
    Print {
        file: Input,
        tagged: bool,
    },
    Get {
        file: Input,
        tagged: bool,
        path: String,
        segs: Vec<Seg>,
    },
    Edit {
        file: Input,
        ops: Vec<Op>,
        dest: Dest,
    },
    Fmt {
        files: Vec<Input>,
        check: bool,
        style: Style,
        dest: Dest,
    },
}

fn usage<T>(text: impl Into<String>) -> Result<T, Exit> {
    Err(Exit::Usage(text.into() + "\n"))
}

fn matches(command: &Command, args: &[Vec<u8>], before: &Matches) -> Result<Matches, Exit> {
    let result = cli::parse(command.opts, args, before, &command.operands);
    result.map_err(|e| refuse(command, &cli::describe(&e, command.opts, true)))
}

/// Stops when `--help` and the like were given to `command`.
fn inform(command: &Command, m: &Matches) -> Result<(), Exit> {
    match m.info {
        None => Ok(()),
        Some(Stop::Help) => Err(Exit::Help(command.help)),
        Some(Stop::Version) => Err(Exit::Version),
        Some(Stop::Completions(shell)) => Err(Exit::Completions(shell)),
    }
}

fn refuse(command: &Command, text: &str) -> Exit {
    Exit::Usage(cli::report(text, command.usage))
}

fn input(operand: Operand) -> Input {
    (operand.text != b"-" || operand.literal).then_some(operand.text)
}

fn inputs(operands: Vec<Operand>) -> Vec<Input> {
    if operands.is_empty() {
        return vec![None];
    }
    operands.into_iter().map(input).collect()
}

fn dest(m: &Matches, has_file: bool, name: &str) -> Result<Dest, Exit> {
    let output = m.last_bytes("output").map(<[u8]>::to_vec);
    match (m.has("in-place"), output) {
        (true, Some(_)) => usage(format!(
            "{name}: --in-place and --output cannot be used together"
        )),
        (true, None) if !has_file => usage(format!(
            "{name}: --in-place requires a FILE operand (cannot edit stdin in place)"
        )),
        (true, None) => Ok(Dest::InPlace),
        (false, Some(path)) => Ok(Dest::File(path)),
        (false, None) => Ok(Dest::Stdout),
    }
}

/// Paths are checked before any input is read, so that the message can name the argument.
fn located<T>(result: Result<T, Error>, label: &str) -> Result<T, Exit> {
    result.or_else(|e| usage(format!("{label}: column {}: {}", e.col, e.msg)))
}

pub fn parse(args: &[Vec<u8>]) -> Result<(Action, Spec), Exit> {
    let root = matches(&ROOT, args, &Matches::default())?;
    if root.command == 0 {
        inform(&ROOT, &root)?;
        let spec = spec(&root, None)?;
        return Ok((read(root, spec)?, spec));
    }
    let (command, build): (&Command, fn(Matches, Spec) -> _) = match &args[root.command - 1][..] {
        b"fmt" => (&FMT, fmt),
        b"set" => (&SET, set),
        _ => (&DEL, del),
    };
    if root.info.is_some() {
        // The rest is only checked for being UTF-8.
        matches(command, args, &root)?;
        inform(&ROOT, &root)?;
    }
    // Only `--toml` may stand before a command.
    if let Some(hit) = root.hits.iter().find(|h| h.name != "toml") {
        let flag = hit.shown.clone();
        let e = cli::Error::Unknown { flag };
        return Err(refuse(command, &cli::describe(&e, command.opts, true)));
    }
    let m = matches(command, args, &root)?;
    inform(command, &m)?;
    if command.operands.text > m.operands.len() {
        let text = "the following required arguments were not provided:\n  <PATH>";
        return Err(refuse(command, text));
    }
    // A malformed number is reported before an unknown version.
    indent(&m)?;
    let spec = spec(&m, root.last("toml"))?;
    Ok((build(m, spec)?, spec))
}

fn spec(m: &Matches, before: Option<&str>) -> Result<Spec, Exit> {
    match m.last("toml").or(before) {
        None | Some("1.1" | "1.1.0") => Ok(Spec::V1_1),
        Some("1.0" | "1.0.0") => Ok(Spec::V1_0),
        Some(v) => usage(format!(
            "htoml: unsupported TOML version '{v}' (expected 1.0 or 1.1)"
        )),
    }
}

/// The last `--indent`; every one of them has to be a number.
fn indent(m: &Matches) -> Result<usize, Exit> {
    let mut last = 2;
    for v in m.all("indent") {
        let digits = v.strip_prefix('+').unwrap_or(v);
        let number = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
        last = match digits.parse::<u64>() {
            Ok(n) if number => n,
            _ => {
                let limit = if number {
                    " at most 18446744073709551615"
                } else {
                    ""
                };
                let text =
                    format!("invalid value '{v}' for '--indent <N>': expected a number{limit}");
                return Err(refuse(&FMT, &text));
            }
        };
    }
    Ok(usize::try_from(last).unwrap_or(usize::MAX))
}

fn assignment(text: &str, string: bool, label: &str, spec: Spec) -> Result<Op, Exit> {
    let (path, value) = located(path::split_assignment(text, spec), label)?;
    located(path::parse(path, spec), label)?;
    Ok(Op::Set {
        path: path.into(),
        value: value.into(),
        string,
    })
}

fn deletion(path: &str, if_exists: bool, label: &str, spec: Spec) -> Result<Op, Exit> {
    located(path::parse(path, spec), label)?;
    let path = path.into();
    Ok(Op::Del { path, if_exists })
}

fn read(mut m: Matches, spec: Spec) -> Result<Action, Exit> {
    let mut files = inputs(std::mem::take(&mut m.operands));
    let several = files.len() > 1;
    let [check, tagged, string, if_exists] =
        ["check", "tagged", "string", "if-exists"].map(|n| m.has(n));
    let [set, set_str, del] = ["set", "set-str", "del"].map(|n| m.has(n));
    if set || set_str || del {
        if check || tagged || m.has("get") {
            let text = "--set/--del cannot be combined with --check, --get, or --tagged";
            return usage(format!("htoml: {text}"));
        }
        if string && !set {
            return usage("htoml: --string requires --set");
        }
        if if_exists && !del {
            return usage("htoml: --if-exists requires --del");
        }
        if several {
            return usage("htoml: multiple files require --check");
        }
        // Edits apply in the order given, but their mistakes are looked for by option.
        let mut ops = Vec::new();
        for name in ["set", "set-str", "del"] {
            for (i, hit) in m.hits.iter().enumerate().filter(|h| h.1.name == name) {
                let label = format!("htoml: --{name}");
                let op = match name {
                    "del" => deletion(&hit.value, if_exists, &label, spec)?,
                    _ => assignment(&hit.value, string || name == "set-str", &label, spec)?,
                };
                ops.push((i, op));
            }
        }
        ops.sort_by_key(|o| o.0);
        let file = files.remove(0);
        let dest = dest(&m, file.is_some(), "htoml")?;
        let ops = ops.into_iter().map(|o| o.1).collect();
        return Ok(Action::Edit { file, ops, dest });
    }
    if m.has("in-place") || string || if_exists {
        let text = "--in-place, --string, and --if-exists require --set or --del";
        return usage(format!("htoml: {text}"));
    }
    if m.has("output") {
        return usage("htoml: --output requires --set, --del, or fmt");
    }
    if let Some(path) = m.last("get") {
        if check {
            return usage("htoml: --check and --get cannot be used together");
        }
        if several {
            return usage("htoml: multiple files require --check");
        }
        return Ok(Action::Get {
            file: files.remove(0),
            tagged,
            segs: located(path::parse(path, spec), "htoml: --get")?,
            path: path.into(),
        });
    }
    if check {
        return Ok(Action::Check(files));
    }
    if several {
        return usage("htoml: multiple files require --check");
    }
    let file = files.remove(0);
    Ok(Action::Print { file, tagged })
}

fn fmt(mut m: Matches, _: Spec) -> Result<Action, Exit> {
    let [check, in_place] = ["check", "in-place"].map(|n| m.has(n));
    let output = m.last_bytes("output").map(<[u8]>::to_vec);
    let style = Style {
        indent: indent(&m)?,
        sort: m.has("sort-keys"),
    };
    let fail = |text: &str| usage(format!("htoml fmt: {text}"));
    if style.indent > 64 {
        return fail("--indent must be between 0 and 64");
    }
    if check && in_place {
        return fail("--check and --in-place cannot be used together");
    }
    if check && output.is_some() {
        return fail("--check and --output cannot be used together");
    }
    if in_place && output.is_some() {
        return fail("--in-place and --output cannot be used together");
    }
    let files = inputs(std::mem::take(&mut m.operands));
    if in_place && files.contains(&None) {
        return fail("--in-place requires FILE operands (cannot format stdin in place)");
    }
    if files.len() > 1 {
        if output.is_some() {
            return fail("--output accepts at most one input FILE");
        }
        if !in_place && !check {
            return fail("multiple files require --in-place or --check");
        }
    }
    let dest = match output {
        Some(path) => Dest::File(path),
        None if in_place => Dest::InPlace,
        None => Dest::Stdout,
    };
    Ok(Action::Fmt {
        files,
        check,
        style,
        dest,
    })
}

/// `PATH=VALUE [FILE]` or `PATH VALUE [FILE]`.
fn set(mut m: Matches, spec: Spec) -> Result<Action, Exit> {
    const EXPECTED: &str = "htoml set: expected PATH=VALUE [FILE] or PATH VALUE [FILE]";
    let mut args = std::mem::take(&mut m.operands).into_iter();
    let text = |o: Operand| {
        String::from_utf8(o.text).or_else(|_| usage("htoml: set: argument is not valid UTF-8"))
    };
    let Some(first) = args.next() else {
        return usage(EXPECTED);
    };
    let first = text(first)?;
    let assigned = path::split_assignment(&first, spec).is_ok();
    if !assigned && args.len() == 0 {
        return usage(EXPECTED);
    }
    if args.len() > if assigned { 1 } else { 2 } {
        return usage("htoml set: unexpected extra argument");
    }
    let string = m.has("string");
    let op = if assigned {
        assignment(&first, string, "htoml set", spec)?
    } else {
        located(path::parse(&first, spec), "htoml set")?;
        let value = args.next().map_or(Ok(String::new()), text)?;
        Op::Set {
            path: first,
            value,
            string,
        }
    };
    let file = args.next().and_then(input);
    let dest = dest(&m, file.is_some(), "htoml set")?;
    let ops = vec![op];
    Ok(Action::Edit { file, ops, dest })
}

fn del(mut m: Matches, spec: Spec) -> Result<Action, Exit> {
    let mut args = std::mem::take(&mut m.operands).into_iter();
    let path = args.next().map(|o| o.text).unwrap_or_default();
    let path = String::from_utf8(path).expect("the matcher checked it");
    let op = deletion(&path, m.has("if-exists"), "htoml: del", spec)?;
    let file = args.next().and_then(input);
    let dest = dest(&m, file.is_some(), "htoml del")?;
    let ops = vec![op];
    Ok(Action::Edit { file, ops, dest })
}
