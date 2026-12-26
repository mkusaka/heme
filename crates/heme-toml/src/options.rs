//! The command line: `htoml [OPTIONS] [FILE]...` and the commands `fmt`, `set` and `del`.
use crate::edit::Op;
use crate::fmt::Style;
use crate::path::{self, Seg};
use crate::text::{Error, Spec};
use heme_cli::{Attrs, CmdId, Kind, Matches, ROOT, RawOperand};

fn output(help: &str) -> Attrs {
    let output = Attrs::option().short("o").last_wins(true);
    output.value_name("PATH").raw_bytes(true).help(help)
}
fn operands(name: &str, help: &str) -> Attrs {
    let operands = Attrs::positional().value_name(name);
    operands.raw_bytes(true).help(help)
}

fn command_line() -> heme_cli::Spec {
    const IN_PLACE: &str = "Edit FILE in place atomically (preserves permissions)";
    const OUTPUT: &str = "Write output to PATH instead of stdout";
    let mut s = heme_cli::Spec::new("htoml", "")
        .version(concat!("htoml ", env!("CARGO_PKG_VERSION")))
        .after_help("Read, query, edit (--set/--del), or format (fmt) TOML 1.1 (or 1.0 with --toml 1.0). Exit 0 on success, 1 for missing key, fmt --check mismatch, or invalid TOML in --tagged decoder mode, 2 for other errors.");
    let value = |name: &str, help: &str| Attrs::option().value_name(name).help(help);
    let toml = value(
        "VER",
        "TOML specification version: 1.0 or 1.1 (default: 1.1)",
    );
    s.arg(ROOT, "toml", Kind::Maybe, toml.last_wins(true));

    let run = s.default_sub(
        ROOT,
        "Read, query, or edit TOML (default: write compact JSON)",
    );
    s.flag(
        run,
        "check",
        "",
        "Validate one or more files (or stdin); print nothing on success",
    );
    s.flag(run, "tagged", "", "Tag scalars with their TOML types (toml-test JSON; exits 1 on invalid TOML without --get/--check)");
    let get = value(
        "PATH",
        r#"Select a path: pkg."a.b".0, arr[0].name, items[-1]"#,
    );
    s.arg(run, "get", Kind::Maybe, get.last_wins(true));
    let set = value(
        "PATH=VALUE",
        "Set a TOML value at PATH, preserving comments (repeatable)",
    );
    s.arg(run, "set", Kind::Many, set);
    let set_str = value(
        "PATH=TEXT",
        "Set a raw string value at PATH without TOML quotes (repeatable)",
    );
    s.arg(run, "set_str", Kind::Many, set_str);
    let del = value(
        "PATH",
        "Delete a key, table, or array element at PATH, preserving comments (repeatable)",
    );
    s.arg(run, "del", Kind::Many, del);
    let string = Attrs::flag().aliases(&["raw"]);
    let string = string.help("Treat --set values as raw strings instead of TOML literals");
    s.arg(run, "string", Kind::Flag, string);
    s.flag(
        run,
        "if_exists",
        "",
        "Ignore missing paths when using --del",
    );
    s.flag(run, "in_place", "i", IN_PLACE);
    s.arg(run, "output", Kind::Maybe, output(OUTPUT));
    let files = "Read FILE (multiple require --check), or stdin when omitted or -; use -- - for a file named -";
    s.arg(run, "files", Kind::Many, operands("FILE", files));

    let fmt = s.sub(
        ROOT,
        "fmt",
        "Format TOML canonically while preserving all comments",
    );
    s.flag(
        fmt,
        "check",
        "",
        "Check whether input is already formatted (exit 0 if formatted, 1 if changes needed)",
    );
    s.flag(
        fmt,
        "in_place",
        "i",
        "Format FILE(s) in place atomically (preserves permissions)",
    );
    let to = "Write formatted output to PATH instead of stdout";
    s.arg(fmt, "output", Kind::Maybe, output(to));
    let indent = value(
        "N",
        "Spaces per indent level in multiline arrays and inline tables (default: 2)",
    );
    s.arg(
        fmt,
        "indent",
        Kind::One,
        indent.last_wins(true).default("2"),
    );
    s.flag(fmt, "sort_keys", "", "Sort keys and tables alphabetically");
    let files = "Files to format (stdin when omitted or -)";
    s.arg(fmt, "files", Kind::Many, operands("FILE", files));

    let set = s.sub(
        ROOT,
        "set",
        "Set a TOML value at PATH while preserving comments",
    );
    let string = Attrs::flag().aliases(&["raw"]);
    let string = string.help("Treat VALUE as a raw string instead of a TOML literal");
    s.arg(set, "string", Kind::Flag, string);
    s.flag(set, "in_place", "i", IN_PLACE);
    s.arg(set, "output", Kind::Maybe, output(OUTPUT));
    let args = "PATH=VALUE [FILE], or PATH VALUE [FILE]";
    s.arg(set, "args", Kind::Many, operands("ARG", args));

    let del = s.sub(
        ROOT,
        "del",
        "Delete a key, table, or array element at PATH while preserving comments",
    );
    s.flag(
        del,
        "if_exists",
        "",
        "Ignore missing path instead of exiting 1",
    );
    s.flag(del, "in_place", "i", IN_PLACE);
    s.arg(del, "output", Kind::Maybe, output(OUTPUT));
    let path = Attrs::positional().value_name("PATH");
    s.arg(del, "path", Kind::One, path.help("Path to delete"));
    let file = "Read FILE, or stdin when omitted or -";
    s.arg(del, "file", Kind::Maybe, operands("FILE", file));
    s
}

/// The arguments of the command that was chosen.
struct Args<'m> {
    m: &'m Matches<'m>,
    cmd: CmdId,
}

impl Args<'_> {
    fn has(&self, field: &str) -> bool {
        self.m.has(self.cmd, field)
    }
    fn all(&self, field: &str) -> Vec<String> {
        self.m.texts(self.cmd, field)
    }
    fn operands(&self, field: &str) -> Vec<RawOperand> {
        self.m.raw_operands(self.cmd, field)
    }
    fn output(&self) -> Option<Vec<u8>> {
        self.m.os_paths(self.cmd, "output").pop()
    }
}

pub enum Exit {
    /// Text for standard output.
    Info(String),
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

fn input(operand: RawOperand) -> Input {
    (operand.path != b"-" || operand.after_double_dash).then_some(operand.path)
}

fn inputs(operands: Vec<RawOperand>) -> Vec<Input> {
    if operands.is_empty() {
        return vec![None];
    }
    operands.into_iter().map(input).collect()
}

fn dest(m: &Args, has_file: bool, name: &str) -> Result<Dest, Exit> {
    match (m.has("in_place"), m.output()) {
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
    let line = command_line();
    let refuse = |u: Box<heme_cli::Usage>| match u.code {
        0 => Exit::Info(u.message),
        _ => Exit::Usage(u.message),
    };
    let m = line.matches_bytes(args).map_err(refuse)?;
    let cmd = m.chosen(ROOT);
    let name = line.command_name(cmd);
    let indent: u64 = match name {
        "fmt" => m.read(cmd, "indent").map_err(refuse)?,
        _ => 0,
    };
    let spec = match m.text(ROOT, "toml").as_deref() {
        None | Some("1.1" | "1.1.0") => Spec::V1_1,
        Some("1.0" | "1.0.0") => Spec::V1_0,
        Some(v) => {
            return usage(format!(
                "htoml: unsupported TOML version '{v}' (expected 1.0 or 1.1)"
            ));
        }
    };
    let args = Args { m: &m, cmd };
    let action = match name {
        "fmt" => fmt(&args, indent)?,
        "set" => set(&args, spec)?,
        "del" => del(&args, spec)?,
        _ => read(&args, spec)?,
    };
    Ok((action, spec))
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

fn read(m: &Args, spec: Spec) -> Result<Action, Exit> {
    let mut files = inputs(m.operands("files"));
    let several = files.len() > 1;
    let [check, tagged, string, if_exists] =
        ["check", "tagged", "string", "if_exists"].map(|n| m.has(n));
    let get = m.all("get").pop();
    let [set, set_str, del] = ["set", "set_str", "del"].map(|n| !m.all(n).is_empty());
    if set || set_str || del {
        if check || tagged || get.is_some() {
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
        for (field, name) in [("set", "set"), ("set_str", "set-str"), ("del", "del")] {
            let label = format!("htoml: --{name}");
            let at = m.m.hit_arg_nos(m.cmd, field);
            for (at, text) in at.into_iter().zip(m.all(field)) {
                let op = match name {
                    "del" => deletion(&text, if_exists, &label, spec)?,
                    _ => assignment(&text, string || name == "set-str", &label, spec)?,
                };
                ops.push((at, op));
            }
        }
        ops.sort_by_key(|o| o.0);
        let file = files.remove(0);
        let dest = dest(m, file.is_some(), "htoml")?;
        let ops = ops.into_iter().map(|o| o.1).collect();
        return Ok(Action::Edit { file, ops, dest });
    }
    if m.has("in_place") || string || if_exists {
        let text = "--in-place, --string, and --if-exists require --set or --del";
        return usage(format!("htoml: {text}"));
    }
    if m.output().is_some() {
        return usage("htoml: --output requires --set, --del, or fmt");
    }
    if let Some(path) = get {
        if check {
            return usage("htoml: --check and --get cannot be used together");
        }
        if several {
            return usage("htoml: multiple files require --check");
        }
        return Ok(Action::Get {
            file: files.remove(0),
            tagged,
            segs: located(path::parse(&path, spec), "htoml: --get")?,
            path,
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

fn fmt(m: &Args, indent: u64) -> Result<Action, Exit> {
    let [check, in_place] = ["check", "in_place"].map(|n| m.has(n));
    let output = m.output();
    let style = Style {
        indent: usize::try_from(indent).unwrap_or(usize::MAX),
        sort: m.has("sort_keys"),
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
    let files = inputs(m.operands("files"));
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
fn set(m: &Args, spec: Spec) -> Result<Action, Exit> {
    const EXPECTED: &str = "htoml set: expected PATH=VALUE [FILE] or PATH VALUE [FILE]";
    let mut args = m.operands("args").into_iter();
    let text = |o: RawOperand| {
        String::from_utf8(o.path).or_else(|_| usage("htoml: set: argument is not valid UTF-8"))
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
    let dest = dest(m, file.is_some(), "htoml set")?;
    let ops = vec![op];
    Ok(Action::Edit { file, ops, dest })
}

fn del(m: &Args, spec: Spec) -> Result<Action, Exit> {
    let path = m.all("path").pop().unwrap_or_default();
    let op = deletion(&path, m.has("if_exists"), "htoml: del", spec)?;
    let file = m.operands("file").pop().and_then(input);
    let dest = dest(m, file.is_some(), "htoml del")?;
    let ops = vec![op];
    Ok(Action::Edit { file, ops, dest })
}
