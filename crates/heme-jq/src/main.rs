//! `apps/bjq/main.blood`.
use crate::*;

/// A file operand `-` names stdin; after `--`, `-` is a literal file named `-`.
#[derive(Clone, Debug)]
pub(crate) enum Input {
    Stdin,
    File(OsPath),
}

/// The kind of positional arguments at the point they appeared in argv.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PosKind {
    File,
    Arg,
    JsonArg,
}

/// The one output layout `--tab` and `--indent N` both name: a tab per level, or `width`
/// spaces per level with zero (jq's `--indent 0`) still writing one value per line.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Layout {
    Tabs,
    Spaces(u64),
}

/// What the command line asked for before any input is read.
#[derive(Debug)]
pub(crate) struct Cli {
    pub(crate) compact: bool,
    pub(crate) raw: bool,
    pub(crate) join: bool,
    pub(crate) sorted: bool,
    pub(crate) slurp: bool,
    pub(crate) null_input: bool,
    pub(crate) exit_status: bool,
    pub(crate) raw_input: bool,
    pub(crate) raw_zero: bool,
    pub(crate) input_mode: JsonMode,
    pub(crate) seq: bool,
    pub(crate) ascii: bool,
    pub(crate) color: bool,
    pub(crate) monochrome: bool,
    pub(crate) unbuffered: bool,
    pub(crate) layout: Layout,
    pub(crate) show: Show,
    pub(crate) have_filter: bool,
    pub(crate) have_filter_file: bool,
    pub(crate) filter: Str,
    pub(crate) filter_path: OsPath,
    pub(crate) vars: Vec<Var>,
    pub(crate) files: Vec<Input>,
    pub(crate) args: Vec<Value>,
    pub(crate) libraries: Vec<LibraryEntry>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Show {
    Run,
    Help,
    Version,
    Build,
}

#[derive(Debug)]
pub(crate) struct RawCli {
    pub(crate) compact_output: bool,
    /// Accepted for jq CLI parity; no-op because bjq always writes raw bytes without CRLF translation.
    pub(crate) binary: bool,
    pub(crate) raw_output: bool,
    pub(crate) join_output: bool,
    pub(crate) sort_keys: bool,
    pub(crate) slurp: bool,
    pub(crate) null_input: bool,
    pub(crate) exit_status: bool,
    pub(crate) raw_input: bool,
    pub(crate) raw_output0: bool,
    pub(crate) seq: bool,
    pub(crate) stream: bool,
    pub(crate) stream_errors: bool,
    pub(crate) ascii_output: bool,
    pub(crate) color_output: bool,
    pub(crate) monochrome_output: bool,
    pub(crate) unbuffered: bool,
    pub(crate) indent: Vec<Str>,
    pub(crate) tab: bool,
    pub(crate) from_file: Vec<OsPath>,
    pub(crate) arg_bind: Vec<(Str, Str)>,
    pub(crate) argjson_bind: Vec<(Str, Str)>,
    pub(crate) slurpfile_bind: Vec<(Str, OsPath)>,
    pub(crate) rawfile_bind: Vec<(Str, OsPath)>,
    pub(crate) args_flag: bool,
    pub(crate) jsonargs_flag: bool,
    pub(crate) library_path: Vec<OsPath>,
    pub(crate) build_configuration: bool,
    pub(crate) help: bool,
    pub(crate) version: bool,
    pub(crate) pos: Vec<heme_cli::RawOperand>,
}

pub(crate) const HELP: &str = "hjq - a streaming JSON query tool\n\nUsage: hjq [options] [--] FILTER [FILE...]\n\nOptions:\n  -c, --compact-output     one line per value\n  -b, --binary             no-op (hjq always writes raw bytes without CRLF translation)\n  -r, --raw-output         write strings without their quotes\n      --raw-output0        write strings without their quotes, NUL after each value\n  -j, --join-output        raw strings, no newline after each value\n  -a, --ascii-output       escape non-ASCII characters in output strings\n  -S, --sort-keys          write objects' keys in sorted order\n  -s, --slurp              read the whole input as one array\n  -R, --raw-input          read each line of input as a string\n  -n, --null-input         run the filter once with null as its input\n  -e, --exit-status        the exit code says whether the last value was truthy\n  -C, --color-output       colorize JSON output (even when stdout is not a TTY)\n  -M, --monochrome-output  disable colored output\n      --seq                parse input and emit output as RFC 7464 JSON text sequences\n      --stream             parse input as streaming [path, value] / [path] events\n      --stream-errors      like --stream, reporting parse errors as [message, path]\n      --unbuffered         flush after every value\n      --tab                indent with one tab per level\n      --indent N           indent with N spaces per level (-1 for tabs, 0..7, default 2)\n  -f, --from-file F        read the filter from a file\n  -L, --library-path DIR   search modules in DIR\n      --arg N V            bind the string VALUE to NAME\n      --argjson N V        bind the JSON value VALUE to NAME\n      --slurpfile N F      bind the JSON values of file F as an array to NAME\n      --rawfile N F        bind the whole text of file F to NAME\n      --args               read the remaining arguments as strings (ARGS.positional)\n      --jsonargs           read the remaining arguments as JSON texts (ARGS.positional)\n      --build-configuration  show the build configuration\n  -h, --help               this text\n  -V, --version            the version\n\nWith no FILE, or when FILE is -, read standard input (use -- - for a literal -).\n";

/// The release triple on its own: `--version` prints it after `bjq `.
pub(crate) const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

pub(crate) const VERSION: &str = concat!("hjq ", env!("CARGO_PKG_VERSION"), "\n");

/// A refused write ends evaluation, even in the middle of a multi-file
/// stream. A failed input can advance to the next file instead.
pub(crate) fn write_stdout(bytes: &[u8]) -> Result<(), Fault> {
    match rt::sys::stdio::write_out(bytes) {
        Ok(()) => {}
        Err(IoError { kind, .. }) => {
            return Err(Fault {
                kind: FaultKind::Output,
                msg: kind.message(),
                path: Str::new(),
            });
        }
    };
    Ok(())
}

pub(crate) fn strip_utf8_bom(data: &[u8]) -> &[u8] {
    if data.len() >= 3 && data[0] == 239 && data[1] == 187 && data[2] == 191 {
        &data[3..data.len()]
    } else {
        data
    }
}

/// Names what a refused command line got wrong (`unknown flag '--foo'`), so the line says what
/// to fix instead of only pointing at `--help`.
pub(crate) fn usage_reason(kind: &heme_cli::UsageKind) -> Str {
    match kind {
        heme_cli::UsageKind::Error(err) => match err {
            heme_cli::ParseError::UnknownFlag { flag, .. } => {
                rt::text(&[&"unknown flag '", &flag, &"'"])
            }
            heme_cli::ParseError::UnknownSubcommand { name, .. } => {
                rt::text(&[&"unknown command '", &name, &"'"])
            }
            heme_cli::ParseError::UnexpectedArgument { token, .. } => {
                rt::text(&[&"unexpected argument '", &token, &"'"])
            }
            heme_cli::ParseError::UnexpectedValue { flag, value, .. } => {
                rt::text(&[&"flag '", &flag, &"' takes no value (got '", &value, &"')"])
            }
            heme_cli::ParseError::MissingValue { flag, need, .. } => {
                if *need == 2 {
                    rt::text(&[&"flag '", &flag, &"' needs two values"])
                } else {
                    rt::text(&[&"flag '", &flag, &"' needs a value"])
                }
            }
            heme_cli::ParseError::InvalidValue {
                flag, raw, detail, ..
            } => {
                if !detail.is_empty() {
                    rt::owned(&detail)
                } else {
                    rt::text(&[&"invalid value '", &raw, &"' for '", &flag, &"'"])
                }
            }
            heme_cli::ParseError::Duplicate { flag, .. } => {
                rt::text(&[&"flag '", &flag, &"' given twice"])
            }
            heme_cli::ParseError::Custom { message, .. } => rt::owned(&message),
            _ => Str::lit("invalid command line"),
        },
        _ => Str::new(),
    }
}

/// The layout `--indent`'s value names, read the way jq reads it: an optional `+` or `-`, then
/// one or more digits, giving `-1` (a tab) or `0`..`7` spaces. A value that is not such a number is
/// jq's own refusal (exit 2), and the digits are bounded as they are read, so no width -- however
/// many digits it spells -- can overflow the accumulator.
pub(crate) fn parse_indent(text: &str) -> Result<Layout, Fault> {
    let mut at: u64 = 0;
    let mut neg: bool = false;
    if !text.is_empty() && (text.as_bytes()[0] == b'+' || text.as_bytes()[0] == b'-') {
        neg = text.as_bytes()[0] == b'-';
        at = 1;
    }
    let mut n: u64 = 0;
    let mut digits: u64 = 0;
    while at < text.len() as u64 {
        let c: u8 = text.as_bytes()[at as usize];
        if c < b'0' || c > b'9' {
            return Err(usage_detail("--indent takes a number between -1 and 7"));
        }
        // Past 7 the value is already out of range, so the accumulator stops growing here:
        // `n * 10` can never wrap however long the digit run is.
        if n <= 7 {
            n = n * 10 + (c - 48) as u64;
        }
        digits = digits + 1;
        at = at + 1;
    }
    if digits == 0 {
        return Err(usage_detail("--indent takes a number between -1 and 7"));
    }
    if neg {
        // jq reads `-0` as zero spaces, `-1` as a tab, and refuses anything below that.
        if n > 1 {
            return Err(usage_detail("--indent takes a number between -1 and 7"));
        }
        if n == 1 {
            return Ok(Layout::Tabs);
        }
        return Ok(Layout::Spaces(0));
    }
    if n > 7 {
        return Err(usage_detail("--indent takes a number between -1 and 7"));
    }
    Ok(Layout::Spaces(n))
}

/// Read every JSON value in a data import or --slurpfile, retaining the
/// parser's location on failure. --rawfile keeps even embedded NUL bytes.
pub(crate) fn json_file_values(data: &[u8], depth_cap: u64) -> Result<Value, Fault> {
    let mut r = json_reader(JsonMode::Values, false, depth_cap);
    let mut at = 0u64;
    let mut items = Vec::new();
    while let Some(v) = read_json(&mut r, data, &mut at, true)? {
        items.push_grown(v);
    }
    Ok(list_of(items))
}

pub(crate) fn argument_file(
    opt: &str,
    name: &str,
    path: &OsPath,
    cap: u64,
) -> Result<Value, Fault> {
    let shown = path.display_safe();
    let raw = match rt::sys::fs::read_os(path) {
        Ok(v) => v,
        Err(IoError { kind, .. }) => {
            return Err(io(
                "",
                &rt::text(&[
                    &"Bad JSON in ",
                    &opt,
                    &" ",
                    &name,
                    &" ",
                    &shown,
                    &": Could not open ",
                    &shown,
                    &": ",
                    &kind.message(),
                ]),
            ));
        }
    };
    if opt == "--rawfile" {
        return Ok(Value::Str(jq_text(&raw)));
    }
    Ok(match json_file_values(strip_utf8_bom(&raw), cap) {
        Ok(v) => v,
        Err(Fault { msg, .. }) => {
            return Err(io(
                "",
                &rt::text(&[
                    &"Bad JSON in ",
                    &opt,
                    &" ",
                    &name,
                    &" ",
                    &shown,
                    &": ",
                    &msg,
                ]),
            ));
        }
    })
}

/// `$ARGS`: the `--args`/`--jsonargs` values under `positional` and every named binding
/// (`--arg`, `--argjson`, `--slurpfile`, `--rawfile`) under `named`, in command-line order.
pub(crate) fn args_object(args: &Vec<Value>, vars: &Vec<Var>) -> Value {
    let mut positional: Vec<Value> = Vec::new();
    buf_reserve(&mut positional, args.len() as u64);
    for i in 0..args.len() as u64 {
        positional.push_grown(args[i as usize].clone());
    }
    let mut named: ObjAccum = ObjAccum::new();
    for i in 0..vars.len() as u64 {
        named.set_first(&vars[i as usize].name, vars[i as usize].value.clone());
    }
    let mut acc: ObjAccum = ObjAccum::new();
    acc.set("positional", Value::List(positional));
    acc.set("named", named.into_value());
    acc.into_value()
}

/// The first binding wins. Do not open a discarded file or parse a
/// discarded JSON value.
pub(crate) fn bound_arg(vars: &Vec<Var>, name: &str) -> bool {
    for v in vars.iter() {
        if v.name == *name {
            return true;
        }
    }
    false
}

pub(crate) fn decode_raw_utf8_arg(arg_no: u64, raw: &[u8]) -> Result<Str, Fault> {
    Ok(match bytes_to_str(raw) {
        Ok(v) => v,
        Err(Malformed { at }) => {
            let bad: u8 = if at < raw.len() as u64 {
                raw[at as usize]
            } else {
                0
            };
            let err: heme_cli::Utf8Error = heme_cli::Utf8Error {
                index: arg_no,
                at,
                byte: bad,
            };
            return Err(usage_detail(&err.message()));
        }
    })
}

/// Parses raw OS-byte arguments (`argv[1..]`) in a single `std.cli` pass, preserving raw `OsPath`
/// bytes on `-f`/`--from-file`, `--slurpfile`, `--rawfile`, and positional `FILE` operands on
/// POSIX while failing closed on non-UTF-8 options, variable names/values, filters, and Windows.
pub(crate) fn parse_raw_args_from_depth_target(
    raw: &[Bytes],
    depth_cap: u64,
    os: u8,
) -> Result<Cli, Fault> {
    let spec: heme_cli::Spec = heme_cli::describe::<RawCli>("hjq");
    let m: heme_cli::Matches = match heme_cli::matches_bytes_target(spec, raw, os) {
        Ok(v) => v,
        Err(heme_cli::Usage { code, kind, .. }) => {
            if code == 0 {
                'try_6: {
                    let _ = match heme_cli::decode_words(raw) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(())
                }
                .map_err(|err| usage_detail(&err.message()))?;
                return Ok(Cli {
                    show: Show::Help,
                    vars: Vec::new(),
                    files: Vec::new(),
                    args: Vec::new(),
                    compact: false,
                    raw: false,
                    join: false,
                    sorted: false,
                    slurp: false,
                    null_input: false,
                    exit_status: false,
                    raw_input: false,
                    raw_zero: false,
                    input_mode: JsonMode::Values,
                    seq: false,
                    ascii: false,
                    color: false,
                    monochrome: false,
                    unbuffered: false,
                    layout: Layout::Spaces(INDENT),
                    have_filter: false,
                    have_filter_file: false,
                    filter: Str::new(),
                    filter_path: rt::OsPath::new(),
                    libraries: Vec::new(),
                });
            } else {
                return Err(usage_detail(&usage_reason(&kind)));
            }
        }
    };
    let r: RawCli = match <RawCli as heme_cli::Command>::decode(&m, heme_cli::ROOT_CMD) {
        Ok(v) => v,
        Err(heme_cli::Usage { kind, .. }) => return Err(usage_detail(&usage_reason(&kind))),
    };
    let have_filter_file: bool = !r.from_file.is_empty();
    let filter_path: OsPath = if have_filter_file {
        r.from_file[r.from_file.len() - 1].clone()
    } else {
        rt::OsPath::new()
    };
    let mut show: Show = Show::Run;
    let mut layout: Layout = Layout::Spaces(INDENT);
    let mut vars: Vec<Var> = Vec::new();
    let mut files: Vec<Input> = Vec::new();
    let mut arg_values: Vec<Value> = Vec::new();
    let mut kind = PosKind::File;
    let mut have_filter: bool = false;
    let mut filter: Str = Str::new();
    let mut seen_pos: u64 = 0;
    let mut arg_idx: u64 = 0;
    let mut argjson_idx: u64 = 0;
    let mut slurp_idx: u64 = 0;
    let mut rawfile_idx: u64 = 0;
    for h in m.hits.iter() {
        let f = m.spec.field(h.arg);
        if f == "help" {
            if matches!(show, Show::Run) {
                show = Show::Help;
            }
        } else if f == "version" {
            if matches!(show, Show::Run) {
                show = Show::Version;
            }
        } else if f == "build_configuration" {
            if matches!(show, Show::Run) {
                show = Show::Build;
            }
        } else if f == "tab" {
            layout = Layout::Tabs;
        } else if f == "indent" {
            if matches!(show, Show::Run) {
                layout = parse_indent(h.text.as_deref().unwrap_or(""))?;
            }
        } else if f == "args_flag" {
            kind = PosKind::Arg;
        } else if f == "jsonargs_flag" {
            kind = PosKind::JsonArg;
        } else if f == "arg_bind" {
            let (name, val) = &r.arg_bind[arg_idx as usize];
            arg_idx += 1;
            if !bound_arg(&vars, name) {
                vars.push_grown(Var {
                    name: rt::owned(&name),
                    value: Value::Str(rt::owned(&val)),
                });
            }
        } else if f == "argjson_bind" {
            let (name, text) = &r.argjson_bind[argjson_idx as usize];
            argjson_idx += 1;
            if matches!(show, Show::Run) && !bound_arg(&vars, name) {
                let value = match decode_document(strip_utf8_bom(text.as_bytes()), depth_cap) {
                    Ok(v) => v,
                    Err(_) => return Err(usage_detail("invalid JSON text passed to --argjson")),
                };
                vars.push_grown(Var {
                    name: rt::owned(&name),
                    value,
                });
            }
        } else if f == "slurpfile_bind" {
            let (name, path) = &r.slurpfile_bind[slurp_idx as usize];
            slurp_idx += 1;
            if matches!(show, Show::Run) && !bound_arg(&vars, name) {
                let value = argument_file("--slurpfile", name, path, depth_cap)?;
                vars.push_grown(Var {
                    name: rt::owned(&name),
                    value,
                });
            }
        } else if f == "rawfile_bind" {
            let (name, path) = &r.rawfile_bind[rawfile_idx as usize];
            rawfile_idx += 1;
            if matches!(show, Show::Run) && !bound_arg(&vars, name) {
                let value = argument_file("--rawfile", name, path, depth_cap)?;
                vars.push_grown(Var {
                    name: rt::owned(&name),
                    value,
                });
            }
        } else if f == "pos" {
            let op: heme_cli::RawOperand = r.pos[seen_pos as usize].clone();
            seen_pos += 1;
            if !have_filter_file && seen_pos == 1 {
                filter = decode_raw_utf8_arg(h.arg_no, op.path.view_of())?;
                have_filter = true;
            } else if matches!(kind, PosKind::File) {
                if op.is_stdin() {
                    files.push_grown(Input::Stdin);
                } else {
                    files.push_grown(Input::File(op.path));
                }
            } else {
                let text = decode_raw_utf8_arg(h.arg_no, op.path.view_of())?;
                if matches!(kind, PosKind::Arg) {
                    arg_values.push_grown(Value::Str(text));
                } else if matches!(show, Show::Run) {
                    let value = match decode_document(strip_utf8_bom(text.as_bytes()), depth_cap) {
                        Ok(v) => v,
                        Err(_) => {
                            return Err(usage_detail("invalid JSON text passed to --jsonargs"));
                        }
                    };
                    arg_values.push_grown(value);
                }
            }
        }
    }
    // -b/--binary is a no-op: bjq always writes raw bytes without CRLF translation.
    let _ = r.binary;
    let mut libraries: Vec<LibraryEntry> = Vec::new();
    for dir in r.library_path.iter() {
        libraries.push_grown(library_arg_path(dir));
    }
    Ok(Cli {
        compact: r.compact_output,
        // jq's -j is -r without the newline: strings leave their quotes behind too.
        raw: r.raw_output || r.join_output || r.raw_output0,
        join: r.join_output,
        sorted: r.sort_keys,
        slurp: r.slurp,
        null_input: r.null_input,
        exit_status: r.exit_status,
        raw_input: r.raw_input,
        raw_zero: r.raw_output0,
        unbuffered: r.unbuffered,
        input_mode: if r.stream_errors {
            JsonMode::Errors
        } else if r.stream {
            JsonMode::Events
        } else {
            JsonMode::Values
        },
        seq: r.seq,
        ascii: r.ascii_output,
        color: r.color_output,
        monochrome: r.monochrome_output,
        layout,
        show,
        have_filter,
        have_filter_file,
        filter,
        filter_path,
        vars,
        files,
        libraries,
        args: arg_values,
    })
}

/// Resolves an existing `-L` entry like jq's `realpath`, marking it `Anchored` so it stays rooted
/// at cwd even when `Fs.resolve` cannot produce an absolute path (such as `MemFs` or a non-UTF-8
/// cwd). Missing entries and dangling symlinks stay `Deferred` and verbatim until lookup.
pub(crate) fn library_arg_path(path: &OsPath) -> LibraryEntry {
    let _ = match rt::sys::fs::stat_follow_os(path) {
        Ok(v) => v,
        Err(_) => return LibraryEntry::Deferred(path.clone()),
    };
    let resolved = module_path(path);
    if resolved.is_absolute() {
        return LibraryEntry::Anchored(resolved);
    }
    let cwd = match rt::sys::fs::resolve(".") {
        Ok(v) => v,
        Err(_) => return LibraryEntry::Anchored(resolved),
    };
    if cwd == "." {
        return LibraryEntry::Anchored(resolved);
    }
    LibraryEntry::Anchored(rt::OsPath::from_str(&cwd).join_path(&resolved))
}

pub(crate) fn parse_raw_args_from_depth(raw: &[Bytes], depth_cap: u64) -> Result<Cli, Fault> {
    parse_raw_args_from_depth_target(raw, depth_cap, target_os() as u8)
}

/// The filter's text: `-f`'s file, the argument, or `.` when neither was given.
pub(crate) fn filter_text(cfg: &Cli) -> Result<Str, Fault> {
    if cfg.have_filter_file {
        Ok(match rt::sys::fs::read_text_os(&cfg.filter_path) {
            Ok(v) => v,
            Err(rt::OneOf2::A(IoError { kind, .. })) => {
                return Err(io(&cfg.filter_path.display_safe(), &kind.message()));
            }
            Err(rt::OneOf2::B(Malformed { .. })) => {
                return Err(compile("the filter file is not UTF-8"));
            }
        })
    } else if !cfg.have_filter {
        Ok(Str::lit("."))
    } else {
        Ok(cfg.filter.clone())
    }
}

/// Runs one input source, continuing past a missing file (exit 2) the way jq does.
pub(crate) fn run_source(
    source: &Input,
    raw_input: bool,
    ctx: &mut Ctx,
    rest: &mut Bytes,
    whole: &mut Bytes,
) -> Result<(), Fault> {
    ctx.ast.site.name = source_name(source);
    ctx.ast.site.line = 0;
    match 'try_9: {
        if raw_input {
            match source {
                Input::Stdin => match raw_stream_stdin(ctx, rest, whole) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                },
                Input::File(path) => match raw_stream_file(path, ctx, rest, whole) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                },
            }
        } else {
            let mut c = Cursor::with_depth(ctx.depth_cap);
            match source {
                Input::Stdin => match read_stdin(&mut c, ctx) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                },
                Input::File(path) => match read_file(path, &mut c, ctx) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                },
            }
        }
        Ok(())
    } {
        Ok(()) => {}
        Err(Fault { kind, msg, path }) => {
            if matches!(kind, FaultKind::Io) {
                if !ctx.slurp {
                    flush(ctx)?;
                }
                rt::sys::stdio::eprintln(&Fault::text(&Fault {
                    kind,
                    msg: msg.clone(),
                    path: path.clone(),
                }));
                ctx.ast.site.had_io = true;
            } else {
                return Err(Fault {
                    kind,
                    msg: msg.clone(),
                    path: path.clone(),
                });
            }
        }
    };
    Ok(())
}

pub(crate) fn run_cfg(cfg: Cli, stack_bytes: u64) -> Result<u8, Fault> {
    let depth_cap = MAX_DOCUMENT_DEPTH;
    if matches!(cfg.show, Show::Help) {
        // Help is printed best-effort: jq still exits 0 when the help write itself is refused
        // (`jq -h >/dev/full`), while `--version` and every value take the write error seriously.
        let _written: bool = match 'try_10: {
            match write_stdout(HELP.as_bytes()) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(Fault { .. }) => false,
        };
        return Ok(0);
    }
    if matches!(cfg.show, Show::Version) {
        write_stdout(VERSION.as_bytes())?;
        return Ok(0);
    }
    if matches!(cfg.show, Show::Build) {
        write_stdout(b"hjq: Rust native\n")?;
        return Ok(0);
    }
    let text: Str = filter_text(&cfg)?;
    let compact: bool = cfg.compact;
    let sorted: bool = cfg.sorted;
    let zero: bool = cfg.raw_zero;
    let join: bool = cfg.join;
    let raw: bool = cfg.raw;
    let slurp: bool = cfg.slurp;
    let null_input_flag: bool = cfg.null_input;
    let exit_status: bool = cfg.exit_status;
    let raw_input: bool = cfg.raw_input;
    let unbuffered: bool = cfg.unbuffered;
    let files = &cfg.files;
    let args_value: Value = args_object(&cfg.args, &cfg.vars);
    let vars = &cfg.vars;
    // `$ARGS` always names the built-in object, even when the command line binds
    // `--arg ARGS`; the first match wins, so the built-in goes in front of the user's bindings.
    let mut bound: Vec<Var> = Vec::with_capacity(vars.len() + 1);
    bound.push_grown(Var {
        name: Str::lit("ARGS"),
        value: args_value,
    });
    for i in 0..vars.len() as u64 {
        bound.push_grown(Var {
            name: vars[i as usize].name.clone(),
            value: vars[i as usize].value.clone(),
        });
    }
    let origin: Option<OsPath> = if cfg.have_filter_file {
        Some(module_path(
            &file_parent(&cfg.filter_path).unwrap_or_else(|| rt::OsPath::from_str(".")),
        ))
    } else {
        None
    };
    let mut ast: Ast = command_program(text, bound, cfg.libraries, &origin, stack_bytes)?;
    if let Some(dir) = &origin {
        ast.program_origin = dir.display_safe();
    }
    let (indent, tab): (u64, bool) = match cfg.layout {
        Layout::Tabs => (INDENT, true),
        Layout::Spaces(width) => (width, false),
    };
    let color =
        !cfg.monochrome && (cfg.color || (rt::sys::stdio::is_tty(1) && !query_host::no_color()));
    let fmt: Format = Format {
        compact,
        sorted,
        zero,
        indent,
        tab,
        color,
        ascii: cfg.ascii,
        seq: cfg.seq,
    };
    let style: EmitStyle = if join {
        EmitStyle::Join
    } else if raw {
        EmitStyle::Raw
    } else {
        EmitStyle::Json
    };
    let opts: RunOptions = RunOptions {
        fmt,
        style,
        slurp,
        unbuffered,
        depth_cap,
    };
    let mut ctx = make_ctx(ast, opts);
    match 'try_12: {
        if reads_source(&ctx.ast)
            || (!raw_input && (cfg.seq || !matches!(cfg.input_mode, JsonMode::Values)))
        {
            match run_pulling(&mut ctx, files, raw_input, null_input_flag, cfg.input_mode) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
        } else if null_input_flag {
            match null_input(&mut ctx) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
        } else {
            let sources_own__;
            let sources: &Vec<Input> = if files.is_empty() {
                sources_own__ = vec![Input::Stdin];
                &sources_own__
            } else {
                files
            };
            // A raw line may straddle files. Slurp sees their concatenation.
            let mut rest = Bytes::new();
            let mut whole = Bytes::new();
            for i in 0..sources.len() as u64 {
                if ctx.ast.site.had_io && !slurp {
                    // jq finishes the next command iteration after an open
                    // failure. A filter's explicit `inputs` can still drain it.
                    let mut tail: Vec<Input> = Vec::new();
                    for j in i..sources.len() as u64 {
                        tail.push_grown(sources[j as usize].clone());
                    }
                    match run_pulling(&mut ctx, &tail, raw_input, false, cfg.input_mode) {
                        Ok(v) => v,
                        Err(e) => break 'try_12 Err(e),
                    };
                    break;
                }
                match run_source(
                    &sources[i as usize],
                    raw_input,
                    &mut ctx,
                    &mut rest,
                    &mut whole,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
            }
            if raw_input {
                match raw_end(&mut ctx, &mut rest, &whole) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
            } else if slurp {
                match slurped(&mut ctx) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
            }
        }
        Ok(())
    } {
        Ok(()) => {}
        Err(Fault {
            kind: FaultKind::Runtime,
            msg,
            path,
        }) => {
            // No further input follows this outer catch, so `last_failed` exits 5 below.
            report_runtime(
                &mut ctx,
                &Fault {
                    kind: FaultKind::Runtime,
                    msg,
                    path,
                },
                OutputStatus::Empty,
            )?;
        }
        Err(err) => {
            if !matches!(err.kind, FaultKind::Output) {
                flush(&mut ctx)?;
            }
            // Only -e uses the absolute value of a negative halt code.
            if matches!(err.kind, FaultKind::Halt) && exit_status && err.msg.starts_with("-") {
                return Ok(halt_code_of(&err.msg[1..err.msg.len()]));
            }
            if matches!(err.kind, FaultKind::Parse) && ctx.ast.site.had_io {
                rt::sys::stdio::eprintln(&err.text());
                return Ok(2);
            }
            return Err(err);
        }
    };
    flush(&mut ctx)?;
    if ctx.ast.site.had_io {
        return Ok(2);
    }
    // A runtime error in the *last* input document decides the status, with or without `-e`;
    // earlier ones were reported as they happened and the run continued (jq 1.7.1).
    if ctx.last_failed {
        return Ok(5);
    }
    if !exit_status {
        return Ok(0);
    }
    if !ctx.produced {
        return Ok(4);
    }
    if !ctx.last_truthy {
        return Ok(1);
    }
    Ok(0)
}

/// Writes a failure's line and answers the exit code jq uses for it.
pub(crate) fn report(f: &Fault) -> u8 {
    // `halt`/`halt_error` already wrote their payload; their status is the whole answer.
    if matches!(f.kind, FaultKind::Halt) {
        return f.code();
    }
    let code = f.code();
    if matches!(f.kind, FaultKind::Usage) {
        let name = query_host::program_name();
        let reason: &str = if f.msg.is_empty() {
            "Invalid command line"
        } else {
            &f.msg
        };
        if reason.starts_with("-L ") {
            rt::sys::stdio::eprintln(reason);
        } else {
            rt::sys::stdio::eprintln(&rt::text(&[&name, &": ", &reason]));
        }
        rt::sys::stdio::eprintln(&rt::text(&[
            &"Use ",
            &name,
            &" --help for help with command-line options,\nor see the jq manpage, or online docs  at https://jqlang.github.io/jq",
        ]));
    } else if matches!(f.kind, FaultKind::Io) && f.path != "<stdin>" {
        let msg_own__;
        let msg: &str = if f.path.is_empty() {
            &f.msg
        } else {
            msg_own__ = rt::text(&[&"Could not open ", &f.path, &": ", &f.msg]);
            &*msg_own__
        };
        rt::sys::stdio::eprintln(&rt::text(&[&query_host::program_name(), &": ", &msg]));
    } else {
        rt::sys::stdio::eprintln(&f.text());
    }
    code
}

/// Runs `bjq` in-process against caller-provided `Fs` and `Stdio` layers (no host env/clock/fds).
pub fn exec_words_sandboxed(args: &[Str], stack_bytes: u64) -> u8 {
    let mut raw: Vec<Bytes> = Vec::with_capacity(args.len());
    for arg in args.iter() {
        let mut b: Bytes = Bytes::with_capacity(arg.len());
        rt::push_bytes(&mut b, arg.as_bytes());
        raw.push_grown(b);
    }
    {
        let _layer_16 = SandboxHost::provide();

        exec_raw_words(&raw, stack_bytes)
    }
}

pub(crate) fn exec_raw_words(raw: &[Bytes], stack_bytes: u64) -> u8 {
    match 'try_17: {
        let cfg = match parse_raw_args_from_depth(raw, MAX_DOCUMENT_DEPTH) {
            Ok(v) => v,
            Err(e) => break 'try_17 Err(e),
        };
        Ok(match run_cfg(cfg, stack_bytes) {
            Ok(v) => v,
            Err(e) => break 'try_17 Err(e),
        })
    } {
        Ok(v) => v,
        Err(f) => report(&f),
    }
}

pub fn main() -> u8 {
    {
        // Grow the main-thread stack before any query, then cap recursion by the bytes we really
        // got: with `ulimit -Hs 8192` the kernel refuses the deep limit and the cap must follow.
        let stack_bytes: u64 = ensure_stack();
        let argv = rt::os::args_bytes();
        {
            let _layer_18 = CommandHost::provide();

            exec_raw_words(&argv, stack_bytes)
        }
    }
}
