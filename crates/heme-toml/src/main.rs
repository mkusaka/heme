//! `apps/btoml/main.blood`.
use crate::*;

pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

pub const VERSION: &str = concat!("htoml ", env!("CARGO_PKG_VERSION"));

#[derive(Debug)]
pub(crate) enum Fault {
    Usage(Str),
    BrokenPipe,
    Io {
        path: Str,
        kind: IoKind,
    },
    Parse {
        path: Str,
        error: heme_toml_lib::Error,
    },
    Conflict {
        path: Str,
        target: Str,
        msg: Str,
    },
    NoKey(Str),
}

#[derive(Debug)]
pub(crate) enum OutputDest {
    Stdout,
    InPlace,
    File(OsPath),
}

#[derive(Debug)]
pub(crate) enum Action {
    Show(Str),
    Check(Vec<Option<OsPath>>),
    Print,
    Get {
        path: Str,
        segments: Vec<heme_toml_lib::PathSeg>,
    },
    Edit {
        ops: Vec<heme_toml_lib::EditOp>,
        dest: OutputDest,
    },
    Fmt {
        files: Vec<Option<OsPath>>,
        check: bool,
        dest: OutputDest,
        opts: heme_toml_lib::FmtOptions,
    },
}

#[derive(Debug)]
pub(crate) struct Options {
    pub(crate) file: Option<Str>,
    pub(crate) raw_file: Option<OsPath>,
    pub(crate) action: Action,
    pub(crate) tagged: bool,
    pub(crate) spec: heme_toml_lib::Spec,
}

#[derive(Debug)]
pub(crate) struct GlobalOpts {
    pub(crate) toml: Option<Str>,
}

#[derive(Debug)]
pub(crate) enum SubCmd {
    Run {
        check: bool,
        tagged: bool,
        get: Option<Str>,
        set: Vec<Str>,
        set_str: Vec<Str>,
        del: Vec<Str>,
        string: bool,
        if_exists: bool,
        in_place: bool,
        output: Option<OsPath>,
        files: Vec<heme_cli::RawOperand>,
    },
    Fmt {
        check: bool,
        in_place: bool,
        output: Option<OsPath>,
        indent: u64,
        sort_keys: bool,
        files: Vec<heme_cli::RawOperand>,
    },
    Set {
        string: bool,
        in_place: bool,
        output: Option<OsPath>,
        args: Vec<heme_cli::RawOperand>,
    },
    Del {
        if_exists: bool,
        in_place: bool,
        output: Option<OsPath>,
        path: Str,
        file: Option<heme_cli::RawOperand>,
    },
}

#[derive(Debug)]
pub(crate) struct Cli {
    pub(crate) global: GlobalOpts,
    pub(crate) cmd: SubCmd,
}

#[derive(Debug)]
pub(crate) struct OrderedEdit {
    pub(crate) arg_no: u64,
    pub(crate) op: heme_toml_lib::EditOp,
}

pub(crate) fn parse_toml_spec(raw: &Option<Str>) -> Result<heme_toml_lib::Spec, Fault> {
    match raw {
        None => Ok(heme_toml_lib::Spec::V1_1),
        Some(v) => {
            if v == "1.1" || v == "1.1.0" {
                Ok(heme_toml_lib::Spec::V1_1)
            } else if v == "1.0" || v == "1.0.0" {
                Ok(heme_toml_lib::Spec::V1_0)
            } else {
                Err(Fault::Usage(rt::text(&[
                    &"htoml: unsupported TOML version '",
                    &v,
                    &"' (expected 1.0 or 1.1)",
                ])))
            }
        }
    }
}

pub(crate) fn raw_of_words(words: &[Str]) -> Vec<Bytes> {
    let mut out: Vec<Bytes> = Vec::with_capacity(words.len());
    for w in words.iter() {
        let mut b: Bytes = Bytes::with_capacity(w.len());
        rt::push_bytes(&mut b, w.as_bytes());
        out.push_grown(b);
    }
    out
}

pub(crate) fn resolve_dest(
    in_place: bool,
    output: Option<OsPath>,
    has_file: bool,
    cmd_name: &str,
) -> Result<OutputDest, Fault> {
    if in_place && matches!(output, Some(..)) {
        return Err(Fault::Usage(rt::text(&[
            &cmd_name,
            &": --in-place and --output cannot be used together",
        ])));
    }
    if in_place {
        if !has_file {
            return Err(Fault::Usage(rt::text(&[
                &cmd_name,
                &": --in-place requires a FILE operand (cannot edit stdin in place)",
            ])));
        }
        return Ok(OutputDest::InPlace);
    }
    match output {
        Some(p) => Ok(OutputDest::File(p)),
        None => Ok(OutputDest::Stdout),
    }
}

/// Query and edit paths use the same TOML escape rules. Reject them before
/// reading input, while the CLI can still name the offending argument.
pub(crate) fn parse_cli_path(
    path: &str,
    label: &str,
    spec: heme_toml_lib::Spec,
) -> Result<Vec<heme_toml_lib::PathSeg>, Fault> {
    Ok(match heme_toml_lib::parse_segments_with(path, spec) {
        Ok(v) => v,
        Err(heme_toml_lib::Error { col, msg, .. }) => {
            return Err(Fault::Usage(rt::text(&[
                &label,
                &": column ",
                &col,
                &": ",
                &msg,
            ])));
        }
    })
}

pub(crate) fn parse_set_expr(
    expr: &str,
    as_string: bool,
    flag_label: &str,
    spec: heme_toml_lib::Spec,
) -> Result<heme_toml_lib::EditOp, Fault> {
    let (path, raw_value) = match heme_toml_lib::split_assignment_with(expr, spec) {
        Ok(v) => v,
        Err(heme_toml_lib::Error { col, msg, .. }) => {
            return Err(Fault::Usage(rt::text(&[
                &"htoml: ",
                &flag_label,
                &": column ",
                &col,
                &": ",
                &msg,
            ])));
        }
    };
    let _ = parse_cli_path(&path, &rt::text(&[&"htoml: ", &flag_label]), spec)?;
    Ok(heme_toml_lib::EditOp::Set {
        path,
        raw_value,
        as_string,
    })
}

pub(crate) fn parse_del_expr(
    path: Str,
    if_exists: bool,
    flag_label: &str,
    spec: heme_toml_lib::Spec,
) -> Result<heme_toml_lib::EditOp, Fault> {
    let _ = parse_cli_path(&path, &rt::text(&[&"htoml: ", &flag_label]), spec)?;
    Ok(heme_toml_lib::EditOp::Del { path, if_exists })
}

pub(crate) fn collect_targets(files: Vec<heme_cli::RawOperand>) -> Vec<Option<OsPath>> {
    let mut targets: Vec<Option<OsPath>> = Vec::with_capacity(
        (if files.is_empty() {
            1
        } else {
            files.len() as u64
        }) as usize,
    );
    if files.is_empty() {
        targets.push_grown(None);
    } else {
        for op in files {
            if op.is_stdin() {
                targets.push_grown(None);
            } else {
                targets.push_grown(Some(op.path));
            }
        }
    }
    targets
}

pub(crate) fn operand_to_utf8(op: &heme_cli::RawOperand, label: &str) -> Result<Str, Fault> {
    Ok(match bytes_to_str(op.path.view_of()) {
        Ok(v) => v,
        Err(Malformed { .. }) => {
            return Err(Fault::Usage(rt::text(&[
                &"htoml: ",
                &label,
                &": argument is not valid UTF-8",
            ])));
        }
    })
}

pub(crate) fn parse_raw(raw: &[Bytes]) -> Result<Options, Fault> {
    let cli_spec = heme_cli::with_after_help(
        heme_cli::with_version(heme_cli::describe::<Cli>("htoml"), VERSION),
        "Read, query, edit (--set/--del), or format (fmt) TOML 1.1 (or 1.0 with --toml 1.0). Exit 0 on success, 1 for missing key, fmt --check mismatch, or invalid TOML in --tagged decoder mode, 2 for other errors.",
    );
    let m: heme_cli::Matches = match heme_cli::matches_bytes(cli_spec, raw) {
        Ok(v) => v,
        Err(heme_cli::Usage { kind, message, .. }) => {
            return Ok(match kind {
                heme_cli::UsageKind::Help(..)
                | heme_cli::UsageKind::Completion(..)
                | heme_cli::UsageKind::Version => Options {
                    action: Action::Show(message),
                    file: None,
                    raw_file: None,
                    tagged: false,
                    spec: heme_toml_lib::Spec::V1_1,
                },
                heme_cli::UsageKind::Error(..) => return Err(Fault::Usage(message)),
            });
        }
    };
    let c: Cli = match <Cli as heme_cli::Command>::decode(&m, heme_cli::ROOT_CMD) {
        Ok(v) => v,
        Err(heme_cli::Usage { kind, message, .. }) => {
            return Ok(match kind {
                heme_cli::UsageKind::Help(..)
                | heme_cli::UsageKind::Completion(..)
                | heme_cli::UsageKind::Version => Options {
                    action: Action::Show(message),
                    file: None,
                    raw_file: None,
                    tagged: false,
                    spec: heme_toml_lib::Spec::V1_1,
                },
                heme_cli::UsageKind::Error(..) => return Err(Fault::Usage(message)),
            });
        }
    };
    let spec: heme_toml_lib::Spec = parse_toml_spec(&c.global.toml)?;
    match c.cmd {
        SubCmd::Run {
            check,
            tagged,
            get,
            set,
            set_str,
            del,
            string,
            if_exists,
            in_place,
            output,
            files,
        } => {
            let targets: Vec<Option<OsPath>> = collect_targets(files);
            let raw_file: Option<OsPath> = targets[0].clone();
            let file_name: Option<Str> = match &raw_file {
                Some(p) => Some(p.display_safe()),
                None => None,
            };
            let has_edits: bool = !set.is_empty() || !set_str.is_empty() || !del.is_empty();
            if has_edits {
                if check || tagged || matches!(get, Some(..)) {
                    return Err(Fault::Usage(Str::lit(
                        "htoml: --set/--del cannot be combined with --check, --get, or --tagged",
                    )));
                }
                if string && set.is_empty() {
                    return Err(Fault::Usage(Str::lit("htoml: --string requires --set")));
                }
                if if_exists && del.is_empty() {
                    return Err(Fault::Usage(Str::lit("htoml: --if-exists requires --del")));
                }
                if targets.len() > 1 {
                    return Err(Fault::Usage(Str::lit(
                        "htoml: multiple files require --check",
                    )));
                }
                let run_cmd: heme_cli::CmdId = heme_cli::chosen(&m, heme_cli::ROOT_CMD);
                let set_nos: Vec<u64> = heme_cli::hit_arg_nos(&m, run_cmd, "set");
                let set_str_nos: Vec<u64> = heme_cli::hit_arg_nos(&m, run_cmd, "set_str");
                let del_nos: Vec<u64> = heme_cli::hit_arg_nos(&m, run_cmd, "del");
                let mut ordered: Vec<OrderedEdit> =
                    Vec::with_capacity(set.len() + set_str.len() + del.len());
                for i in 0..set.len() as u64 {
                    let arg_no: u64 = if i < set_nos.len() as u64 {
                        set_nos[i as usize]
                    } else {
                        i
                    };
                    let op: heme_toml_lib::EditOp =
                        parse_set_expr(&set[i as usize], string, "--set", spec)?;
                    ordered.push_grown(OrderedEdit { arg_no, op });
                }
                for i in 0..set_str.len() as u64 {
                    let arg_no: u64 = if i < set_str_nos.len() as u64 {
                        set_str_nos[i as usize]
                    } else {
                        set.len() as u64 + i
                    };
                    let op: heme_toml_lib::EditOp =
                        parse_set_expr(&set_str[i as usize], true, "--set-str", spec)?;
                    ordered.push_grown(OrderedEdit { arg_no, op });
                }
                let mut i: u64 = 0;
                for path in del {
                    let arg_no: u64 = if i < del_nos.len() as u64 {
                        del_nos[i as usize]
                    } else {
                        set.len() as u64 + set_str.len() as u64 + i
                    };
                    let op: heme_toml_lib::EditOp = parse_del_expr(path, if_exists, "--del", spec)?;
                    ordered.push_grown(OrderedEdit { arg_no, op });
                    i += 1;
                }
                rt::sure(rt::vec_::sort_by(
                    &mut ordered,
                    |a: &OrderedEdit, b: &OrderedEdit| -> Result<_, std::convert::Infallible> {
                        Ok(a.arg_no.cmp(&b.arg_no))
                    },
                ));
                let mut ops: Vec<heme_toml_lib::EditOp> = Vec::with_capacity(ordered.len());
                for item in ordered {
                    ops.push_grown(item.op);
                }
                let dest: OutputDest =
                    resolve_dest(in_place, output, matches!(raw_file, Some(..)), "htoml")?;
                return Ok(Options {
                    file: file_name,
                    raw_file,
                    tagged: false,
                    action: Action::Edit { ops, dest },
                    spec,
                });
            }
            if in_place || string || if_exists {
                return Err(Fault::Usage(Str::lit(
                    "htoml: --in-place, --string, and --if-exists require --set or --del",
                )));
            }
            if matches!(output, Some(..)) {
                return Err(Fault::Usage(Str::lit(
                    "htoml: --output requires --set, --del, or fmt",
                )));
            }
            let action: Action = if let Some(g) = &get {
                if check {
                    return Err(Fault::Usage(Str::lit(
                        "htoml: --check and --get cannot be used together",
                    )));
                }
                if targets.len() > 1 {
                    return Err(Fault::Usage(Str::lit(
                        "htoml: multiple files require --check",
                    )));
                }
                let segments = parse_cli_path(g, "htoml: --get", spec)?;
                Action::Get {
                    path: rt::owned(&g),
                    segments,
                }
            } else if check {
                Action::Check(targets)
            } else {
                if targets.len() > 1 {
                    return Err(Fault::Usage(Str::lit(
                        "htoml: multiple files require --check",
                    )));
                }
                Action::Print
            };
            Ok(Options {
                file: file_name,
                raw_file,
                tagged,
                action,
                spec,
            })
        }
        SubCmd::Fmt {
            check,
            in_place,
            output,
            indent,
            sort_keys,
            files,
        } => {
            if indent > 64 {
                return Err(Fault::Usage(Str::lit(
                    "htoml fmt: --indent must be between 0 and 64",
                )));
            }
            if check && in_place {
                return Err(Fault::Usage(Str::lit(
                    "htoml fmt: --check and --in-place cannot be used together",
                )));
            }
            if check && matches!(output, Some(..)) {
                return Err(Fault::Usage(Str::lit(
                    "htoml fmt: --check and --output cannot be used together",
                )));
            }
            if in_place && matches!(output, Some(..)) {
                return Err(Fault::Usage(Str::lit(
                    "htoml fmt: --in-place and --output cannot be used together",
                )));
            }
            let targets: Vec<Option<OsPath>> = collect_targets(files);
            if in_place {
                for t in targets.iter() {
                    if matches!(t, None) {
                        return Err(Fault::Usage(Str::lit(
                            "htoml fmt: --in-place requires FILE operands (cannot format stdin in place)",
                        )));
                    }
                }
            }
            if matches!(output, Some(..)) && targets.len() > 1 {
                return Err(Fault::Usage(Str::lit(
                    "htoml fmt: --output accepts at most one input FILE",
                )));
            }
            if !in_place && !check && matches!(output, None) && targets.len() > 1 {
                return Err(Fault::Usage(Str::lit(
                    "htoml fmt: multiple files require --in-place or --check",
                )));
            }
            let dest: OutputDest = if in_place {
                OutputDest::InPlace
            } else if let Some(p) = &output {
                OutputDest::File(p.clone())
            } else {
                OutputDest::Stdout
            };
            let opts = heme_toml_lib::FmtOptions {
                indent,
                sort_keys,
                spec,
            };
            Ok(Options {
                action: Action::Fmt {
                    files: targets,
                    check,
                    dest,
                    opts,
                },
                spec,
                file: None,
                raw_file: None,
                tagged: false,
            })
        }
        SubCmd::Set {
            string,
            in_place,
            output,
            mut args,
        } => {
            if args.is_empty() {
                return Err(Fault::Usage(Str::lit(
                    "htoml set: expected PATH=VALUE [FILE] or PATH VALUE [FILE]",
                )));
            }
            let first: Str = operand_to_utf8(&args[0], "set")?;
            let split_ok: Option<(Str, Str)> =
                heme_toml_lib::split_assignment_with(&first, spec).ok();
            let (op, file_op) = match &split_ok {
                Some((p, v)) => {
                    if args.len() > 2 {
                        return Err(Fault::Usage(Str::lit(
                            "htoml set: unexpected extra argument",
                        )));
                    }
                    let _ = parse_cli_path(p, "htoml set", spec)?;
                    let f: Option<heme_cli::RawOperand> = if args.len() == 2 {
                        args.pop().ok_or(NotFound {}).ok()
                    } else {
                        None
                    };
                    (
                        heme_toml_lib::EditOp::Set {
                            path: rt::owned(&p),
                            raw_value: rt::owned(&v),
                            as_string: string,
                        },
                        f,
                    )
                }
                None => {
                    if args.len() < 2 {
                        return Err(Fault::Usage(Str::lit(
                            "htoml set: expected PATH=VALUE [FILE] or PATH VALUE [FILE]",
                        )));
                    }
                    if args.len() > 3 {
                        return Err(Fault::Usage(Str::lit(
                            "htoml set: unexpected extra argument",
                        )));
                    }
                    let _ = parse_cli_path(&first, "htoml set", spec)?;
                    let v: Str = operand_to_utf8(&args[1], "set")?;
                    let f: Option<heme_cli::RawOperand> = if args.len() == 3 {
                        args.pop().ok_or(NotFound {}).ok()
                    } else {
                        None
                    };
                    (
                        heme_toml_lib::EditOp::Set {
                            path: first,
                            raw_value: v,
                            as_string: string,
                        },
                        f,
                    )
                }
            };
            let raw_file: Option<OsPath> = match &file_op {
                Some(fop) => {
                    if fop.is_stdin() {
                        None
                    } else {
                        Some(fop.path.clone())
                    }
                }
                None => None,
            };
            let file_name: Option<Str> = match &raw_file {
                Some(p) => Some(p.display_safe()),
                None => None,
            };
            let dest: OutputDest =
                resolve_dest(in_place, output, matches!(raw_file, Some(..)), "htoml set")?;
            Ok(Options {
                file: file_name,
                raw_file,
                action: Action::Edit {
                    ops: vec![op],
                    dest,
                },
                spec,
                tagged: false,
            })
        }
        SubCmd::Del {
            if_exists,
            in_place,
            output,
            path,
            file,
        } => {
            let op: heme_toml_lib::EditOp = parse_del_expr(path, if_exists, "del", spec)?;
            let raw_file: Option<OsPath> = match &file {
                Some(op_f) => {
                    if op_f.is_stdin() {
                        None
                    } else {
                        Some(op_f.path.clone())
                    }
                }
                None => None,
            };
            let file_name: Option<Str> = match &raw_file {
                Some(p) => Some(p.display_safe()),
                None => None,
            };
            let dest: OutputDest =
                resolve_dest(in_place, output, matches!(raw_file, Some(..)), "htoml del")?;
            Ok(Options {
                file: file_name,
                raw_file,
                action: Action::Edit {
                    ops: vec![op],
                    dest,
                },
                spec,
                tagged: false,
            })
        }
    }
}

pub(crate) fn parse_words(words: &Vec<Str>) -> Result<Options, Fault> {
    let raw: Vec<Bytes> = raw_of_words(words);
    parse_raw(&raw)
}

pub(crate) fn source(o: &Options) -> Str {
    o.file.clone().unwrap_or_else(|| Str::lit("<stdin>"))
}

pub(crate) fn input_label(raw_file: &Option<OsPath>) -> Str {
    match raw_file {
        Some(path) => path.display_safe(),
        None => Str::lit("<stdin>"),
    }
}

pub(crate) fn close_map_quiet(m: ReadMap) {
    let _ = match 'try_8: {
        match rt::ReadMap::close(m) {
            Ok(v) => v,
            Err(e) => break 'try_8 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(Errno { .. }) => false,
    };
}

pub(crate) fn read_os_or_stdin(raw_file: &Option<OsPath>) -> Result<Bytes, Fault> {
    let mut buf = Bytes::new();
    match 'try_9: {
        if let Some(path) = raw_file {
            match rt::sys::fs::read_into_os(path, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
        } else {
            loop {
                if (match rt::sys::stdio::read_in(&mut buf) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == 0
                {
                    break;
                }
            }
        }
        Ok(())
    } {
        Ok(()) => {}
        Err(IoError { kind, .. }) => {
            return Err(Fault::Io {
                path: input_label(raw_file),
                kind,
            });
        }
    };
    Ok(buf)
}

pub(crate) fn read_input(o: &Options) -> Result<Bytes, Fault> {
    read_os_or_stdin(&o.raw_file)
}

pub(crate) fn write_stdout_bytes(bytes: &[u8]) -> Result<(), Fault> {
    let ok: bool = match rt::sys::stdio::write_out_or_broken_pipe(bytes) {
        Ok(v) => v,
        Err(IoError { kind, .. }) => {
            return Err(Fault::Io {
                path: Str::lit("<stdout>"),
                kind,
            });
        }
    };
    if !ok {
        return Err(Fault::BrokenPipe);
    };
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InPlaceKind {
    Direct,
    Symlink,
}

#[derive(Debug)]
pub(crate) struct InPlaceAnchor {
    pub(crate) anchor_fd: Fd,
    pub(crate) orig_path: OsPath,
    pub(crate) resolved_path: OsPath,
    pub(crate) file_id: FileId,
    pub(crate) parent_id: FileId,
    pub(crate) kind: InPlaceKind,
}

pub(crate) fn close_in_place_anchor_quiet(anchor: InPlaceAnchor) {
    rt::sys::fs::close_quiet(anchor.anchor_fd);
}

pub(crate) fn close_in_place_anchor(anchor: InPlaceAnchor, shown: &str) -> Result<(), Fault> {
    match rt::sys::fs::close(anchor.anchor_fd) {
        Ok(()) => {}
        Err(IoError { kind, .. }) => {
            return Err(Fault::Io {
                path: rt::owned(&shown),
                kind,
            });
        }
    };
    Ok(())
}

pub(crate) const IN_PLACE_PREALLOC_CAP: u64 = 16_777_216;

pub(crate) fn ensure_in_place_regular(kind: FileKind, shown: &str) -> Result<(), Fault> {
    match kind {
        FileKind::File => Ok(()),
        FileKind::Dir => Err(Fault::Io {
            path: rt::owned(&shown),
            kind: IoKind::IsDir,
        }),
        FileKind::Symlink | FileKind::Other => Err(Fault::Io {
            path: rt::owned(&shown),
            kind: IoKind::Invalid,
        }),
    }
}

/// Validates an `--in-place` (`-i`) operand before opening: rejects empty paths (`NotFound`),
/// embedded NUL bytes (`Invalid`), and trailing path separators (propagating `stat_follow_os`
/// failures such as `NotFound` first, then `IsDir` for directories and `NotDir` for non-directories,
/// aligning POSIX behavior with `std/sys/fs.blood`).
pub(crate) fn validate_in_place_path(path: &OsPath, shown: &str) -> Result<(), Fault> {
    if path.is_empty() {
        return Err(Fault::Io {
            path: rt::owned(&shown),
            kind: IoKind::NotFound,
        });
    }
    if path.has_nul() {
        return Err(Fault::Io {
            path: rt::owned(&shown),
            kind: IoKind::Invalid,
        });
    }
    let raw = path.view_of();
    let flavor: PathFlavor = rt::path::host_flavor();
    if rt::path::is_sep_in(flavor, raw[raw.len() - 1]) {
        let st: Stat = match rt::sys::fs::stat_follow_os(path) {
            Ok(v) => v,
            Err(IoError { kind, .. }) => {
                return Err(Fault::Io {
                    path: rt::owned(&shown),
                    kind,
                });
            }
        };
        if matches!(st.kind, FileKind::Dir) {
            return Err(Fault::Io {
                path: rt::owned(&shown),
                kind: IoKind::IsDir,
            });
        } else {
            return Err(Fault::Io {
                path: rt::owned(&shown),
                kind: IoKind::NotDir,
            });
        }
    };
    Ok(())
}

/// Resolves the target parent directory's `FileId` losslessly via `OsPath` (defaulting bare
/// filenames to `.` and Windows drive-relative prefixes `X:` to `X:.`). Follows parent directory
/// symlinks so retargeting a symlinked parent between hardlinked leaves changes the parent `FileId`
/// even if the OS recycles the symlink entry's own inode.
pub(crate) fn in_place_parent_id(path: &OsPath, shown: &str) -> Result<FileId, Fault> {
    let Some(raw_parent) = path.parent() else {
        return Err(Fault::Io {
            path: rt::owned(&shown),
            kind: IoKind::Invalid,
        });
    };
    let parent_path: OsPath = if raw_parent.is_empty() {
        rt::OsPath::from_str(".")
    } else {
        let p: OsPath = rt::OsPath::from_bytes(raw_parent);
        p
    };
    let pst: Stat = match rt::sys::fs::stat_follow_os(&parent_path) {
        Ok(v) => v,
        Err(IoError { kind, .. }) => {
            return Err(Fault::Io {
                path: rt::owned(&shown),
                kind,
            });
        }
    };
    if !matches!(pst.kind, FileKind::Dir) {
        return Err(Fault::Io {
            path: rt::owned(&shown),
            kind: IoKind::NotDir,
        });
    }
    let Some(pid) = pst.file_id() else {
        return Err(Fault::Io {
            path: rt::owned(&shown),
            kind: IoKind::Invalid,
        });
    };
    Ok(pid)
}

/// Resolves the publication path and parent directory `FileId` for an already-anchored `-i` regular
/// file descriptor:
/// - Regular files (including raw non-UTF-8 `OsPath` operands) return `orig_path` unchanged
///   without UTF-8 round-tripping once `lstat` confirms matching `FileId`.
/// - UTF-8 symbolic links (direct, relative, cross-directory, or chained) resolve via `Fs.resolve`
///   to their final regular-file target so `Fs.write_os` stages its sibling temp file beside the
///   target, preserves the target's ordinary `0777` permission bits on POSIX, and leaves every
///   symlink intact. Non-UTF-8 symlink paths/targets and `FileId` mismatches fail closed.
pub(crate) fn resolve_in_place_destination(
    orig_path: &OsPath,
    anchor_id: FileId,
    shown: &str,
) -> Result<(OsPath, InPlaceKind, FileId), Fault> {
    let lst: Stat = match rt::sys::fs::stat_os(orig_path) {
        Ok(v) => v,
        Err(IoError { kind, .. }) => {
            return Err(Fault::Io {
                path: rt::owned(&shown),
                kind,
            });
        }
    };
    if !matches!(lst.kind, FileKind::Symlink) {
        ensure_in_place_regular(lst.kind, shown)?;
        if lst.file_id() != Some(anchor_id) {
            return Err(Fault::Io {
                path: rt::owned(&shown),
                kind: IoKind::Invalid,
            });
        }
        let parent_id: FileId = in_place_parent_id(orig_path, shown)?;
        return Ok((orig_path.clone(), InPlaceKind::Direct, parent_id));
    }
    let utf8_path: Str = match orig_path.to_str() {
        Ok(v) => v,
        Err(Malformed { .. }) => {
            return Err(Fault::Io {
                path: rt::owned(&shown),
                kind: IoKind::Invalid,
            });
        }
    };
    let resolved_str: Str = match rt::sys::fs::resolve(&utf8_path) {
        Ok(v) => v,
        Err(IoError { kind, .. }) => {
            return Err(Fault::Io {
                path: rt::owned(&shown),
                kind,
            });
        }
    };
    let resolved: OsPath = rt::OsPath::from_str(&resolved_str);
    let rst: Stat = match rt::sys::fs::stat_os(&resolved) {
        Ok(v) => v,
        Err(IoError { kind, .. }) => {
            return Err(Fault::Io {
                path: rt::owned(&shown),
                kind,
            });
        }
    };
    ensure_in_place_regular(rst.kind, shown)?;
    if rst.file_id() != Some(anchor_id) {
        return Err(Fault::Io {
            path: rt::owned(&shown),
            kind: IoKind::Invalid,
        });
    }
    let parent_id: FileId = in_place_parent_id(&resolved, shown)?;
    Ok((resolved, InPlaceKind::Symlink, parent_id))
}

/// Drains an already-validated regular file descriptor into `Bytes`, capping only initial
/// preallocation at `IN_PLACE_PREALLOC_CAP`. Intentionally matches `read_os_or_stdin`'s full-file
/// read semantics while keeping this fix scoped inside `apps/btoml/` (any shared `std.sys.Fs`
/// open-fd helper is deferred post-`v0.0.20`).
pub(crate) fn read_regular_fd(fd: Fd, size_hint: u64, shown: &str) -> Result<Bytes, Fault> {
    let init_cap: u64 = if size_hint > IN_PLACE_PREALLOC_CAP {
        IN_PLACE_PREALLOC_CAP
    } else {
        size_hint
    };
    let mut buf: Bytes = if init_cap == 0 {
        Bytes::new()
    } else {
        Bytes::with_capacity(init_cap as usize)
    };
    match 'try_11: {
        loop {
            if (match rt::sys::fs::read_some(fd, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            }) == 0
            {
                break;
            }
        }
        Ok(())
    } {
        Ok(()) => {}
        Err(IoError { kind, .. }) => {
            return Err(Fault::Io {
                path: rt::owned(&shown),
                kind,
            });
        }
    };
    Ok(buf)
}

/// Opens an `--in-place` (`-i`) target with `OpenHow.ReadNonBlock`, validates `stat_fd` as a
/// regular file with a verifiable `FileId` before reading (preventing writerless-FIFO hangs and
/// unbounded reads from character devices), resolves and checks the destination and parent
/// directory while keeping the descriptor open to block inode reuse (ABA), and consumes that exact
/// descriptor.
pub(crate) fn open_in_place_input(orig_path: &OsPath) -> Result<(InPlaceAnchor, Bytes), Fault> {
    let shown: Str = orig_path.display_safe();
    validate_in_place_path(orig_path, &shown)?;
    let anchor_fd: Fd = match rt::sys::fs::open_mode_os(orig_path, OpenHow::ReadNonBlock, 0) {
        Ok(v) => v,
        Err(IoError { kind, .. }) => {
            return Err(Fault::Io {
                path: shown.clone(),
                kind,
            });
        }
    };
    let (resolved_path, kind, file_id, parent_id, buf) = {
        let end_13__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_13: {
            rt::Flow::Value({
                let anchor_stat: Stat = match rt::sys::fs::stat_fd(anchor_fd) {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => {
                        break 'defer_13 rt::Flow::Return(Err(Fault::Io {
                            path: shown.clone(),
                            kind,
                        }));
                    }
                };
                match ensure_in_place_regular(anchor_stat.kind, &shown) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 rt::Flow::Return(Err(e)),
                };
                let Some(anchor_id) = anchor_stat.file_id() else {
                    break 'defer_13 rt::Flow::Return(Err(Fault::Io {
                        path: shown.clone(),
                        kind: IoKind::Invalid,
                    }));
                };
                let (resolved, link_kind, dir_id) =
                    match resolve_in_place_destination(orig_path, anchor_id, &shown) {
                        Ok(v) => v,
                        Err(e) => break 'defer_13 rt::Flow::Return(Err(e)),
                    };
                let input: Bytes = match read_regular_fd(anchor_fd, anchor_stat.len, &shown) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 rt::Flow::Return(Err(e)),
                };
                (resolved, link_kind, anchor_id, dir_id, input)
            })
        };

        match end_13__ {
            rt::Flow::Value(v) => v,
            rt::Flow::Return(left_13__) => {
                if left_13__.is_err() {
                    rt::sys::fs::close_quiet(anchor_fd);
                }
                return left_13__;
            }
        }
    };
    let anchor = InPlaceAnchor {
        anchor_fd,
        orig_path: orig_path.clone(),
        resolved_path,
        file_id,
        parent_id,
        kind,
    };
    Ok((anchor, buf))
}

/// Revalidates an anchored `-i` target immediately before publication while `anchor_fd` is still
/// open by re-running destination resolution and requiring the same link kind, exact resolved
/// `OsPath` (catching same-inode hardlink retargets), matching parent directory `FileId` (catching
/// symlinked-parent swaps between hardlinked leaves), and matching target `FileId`.
pub(crate) fn revalidate_in_place_anchor(anchor: &InPlaceAnchor, shown: &str) -> Result<(), Fault> {
    let (resolved, kind, parent_id) =
        resolve_in_place_destination(&anchor.orig_path, anchor.file_id, shown)?;
    if kind != anchor.kind || resolved != anchor.resolved_path || parent_id != anchor.parent_id {
        return Err(Fault::Io {
            path: rt::owned(&shown),
            kind: IoKind::Invalid,
        });
    };
    Ok(())
}

/// Publishes edited/formatted bytes for an anchored `-i` operand. Unchanged bytes propagate anchor
/// close errors and return without writing; changed bytes revalidate destination kind, resolved
/// path, parent directory, and file identity while `anchor_fd` is still open, close the anchor
/// descriptor (propagating close errors and avoiding Windows sharing conflicts on rename), and
/// commit via durable mode-preserving atomic `Fs.write_os`. Because atomic replacement is
/// path-based (`rename`), an entry swap between revalidation and `rename` remains an inherent
/// residual window, though `Fs.write_os` never follows a final symlink and never writes through a
/// swapped-in link.
pub(crate) fn publish_in_place(
    mut anchor: InPlaceAnchor,
    orig: &[u8],
    out: Bytes,
) -> Result<(), Fault> {
    let shown: Str = anchor.orig_path.display_safe();
    if rt::bytes::eq(orig, &out) {
        close_in_place_anchor(anchor, &shown)?;
        return Ok(());
    }
    let resolved_path: OsPath = anchor.resolved_path.clone();
    {
        let mut anchor_scope__ = Scoped::new(anchor, close_in_place_anchor_quiet);
        {
            let anchor = &mut *anchor_scope__;
            revalidate_in_place_anchor(anchor, &shown)?;
        }
        anchor = anchor_scope__.release();
    }
    close_in_place_anchor(anchor, &shown)?;
    match rt::sys::fs::write_os(&resolved_path, &out) {
        Ok(()) => {}
        Err(IoError { kind, .. }) => return Err(Fault::Io { path: shown, kind }),
    };
    Ok(())
}

/// Write `buf` to `-o path`. Special device targets (e.g. `-o /dev/null`, `-o /dev/full`, including
/// symlinks to them) write directly to the device; other paths use durable atomic `Fs.write_os`,
/// which preserves an existing regular file's ordinary `0777` POSIX permission bits and requests
/// POSIX mode `0600` (subject to umask; Windows has no POSIX mode bits) when creating a new file
/// or replacing a symlink entry directly rather than following it.
pub(crate) fn write_output_file(path: &OsPath, buf: Bytes) -> Result<(), Fault> {
    match 'try_14: {
        let existing: Option<Stat> = rt::sys::fs::stat_follow_os(path).ok();
        if let Some(st) = existing
            && matches!(st.kind, FileKind::Other)
        {
            let fd: Fd = match rt::sys::fs::open_mode_os(path, OpenHow::WriteOnly, 420) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            {
                let end_15__: rt::Flow<_, std::convert::Infallible, _, std::convert::Infallible> = 'defer_15: {
                    rt::Flow::Value({
                        match rt::sys::fs::write_all(fd, &buf) {
                            Ok(v) => v,
                            Err(e) => break 'defer_15 rt::Flow::Fail(e),
                        };
                    })
                };

                match end_15__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Fail(left_15__) => {
                        rt::sys::fs::close_quiet(fd);
                        break 'try_14 Err(left_15__);
                    }
                }
            }
            match rt::sys::fs::close(fd) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            return Ok(());
        }
        match rt::sys::fs::write_os(path, &buf) {
            Ok(v) => v,
            Err(e) => break 'try_14 Err(e),
        }
        Ok(())
    } {
        Ok(()) => {}
        Err(IoError { kind, .. }) => {
            return Err(Fault::Io {
                path: path.display_safe(),
                kind,
            });
        }
    };
    Ok(())
}

pub(crate) fn print_json(v: &heme_toml_lib::Value, tagged: bool) -> Result<(), Fault> {
    let mut out = Bytes::with_capacity((rt::io::STDOUT_BUFFER_BYTES + 1) as usize);
    let mut cursor = heme_toml_lib::JsonCursor::new(tagged);
    while !cursor.fill(v, rt::io::STDOUT_BUFFER_BYTES, &mut out) {
        write_stdout_bytes(&out)?;
        out.clear();
    }
    rt::push_byte(&mut out, b'\n');
    write_stdout_bytes(&out)
}

pub(crate) fn format_input_bytes(
    bytes: &[u8],
    opts: heme_toml_lib::FmtOptions,
    label: &str,
) -> Result<Bytes, Fault> {
    Ok(
        heme_toml_lib::format_bytes_with(bytes, opts).map_err(|e| Fault::Parse {
            path: rt::owned(&label),
            error: e,
        })?,
    )
}

pub(crate) fn format_file_in_place(
    target: &OsPath,
    opts: heme_toml_lib::FmtOptions,
) -> Result<(), Fault> {
    let shown: Str = target.display_safe();
    let (anchor, input) = open_in_place_input(target)?;
    let formatted: Bytes = {
        let end_17__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_17: {
            rt::Flow::Value({
                match format_input_bytes(&input, opts, &shown) {
                    Ok(v) => v,
                    Err(e) => break 'defer_17 rt::Flow::Return(Err(e)),
                }
            })
        };

        match end_17__ {
            rt::Flow::Value(v) => v,
            rt::Flow::Return(left_17__) => {
                if left_17__.is_err() {
                    close_in_place_anchor_quiet(anchor);
                }
                return left_17__;
            }
        }
    };
    publish_in_place(anchor, &input, formatted)
}

pub(crate) fn run_fmt(
    files: &Vec<Option<OsPath>>,
    check: bool,
    dest: &OutputDest,
    opts: heme_toml_lib::FmtOptions,
) -> Result<u8, Fault> {
    let mut needs_fmt: bool = false;
    for f in files.iter() {
        if matches!(dest, OutputDest::InPlace) {
            let Some(target) = f else {
                return Err(Fault::Usage(Str::lit(
                    "htoml: --in-place requires a FILE operand",
                )));
            };
            format_file_in_place(target, opts)?;
            continue;
        }
        let label: Str = input_label(f);
        let input: Bytes = read_os_or_stdin(f)?;
        let formatted: Bytes = format_input_bytes(&input, opts, &label)?;
        if check {
            if !rt::bytes::eq(&input, &formatted) {
                rt::sys::stdio::eprintln(&rt::text(&[&"htoml: ", &label, &": needs formatting"]));
                needs_fmt = true;
            }
        } else if let OutputDest::File(path) = dest {
            write_output_file(path, formatted)?;
        } else {
            write_stdout_bytes(&formatted)?;
        }
    }
    if needs_fmt { Ok(1) } else { Ok(0) }
}

pub(crate) fn run_read_action(o: &Options, bytes: &[u8]) -> Result<u8, Fault> {
    if matches!(o.action, Action::Check(..)) {
        heme_toml_lib::check_bytes_with(bytes, o.spec).map_err(|e| Fault::Parse {
            path: source(o),
            error: e,
        })?;
        return Ok(0);
    }
    let mut out = Bytes::new();
    let mut found_json: heme_toml_lib::SelectResult = heme_toml_lib::SelectResult::Missing;
    let value: Option<heme_toml_lib::Value> = 'try_19: {
        Ok(if let Action::Get { segments, .. } = &o.action {
            if o.tagged {
                match heme_toml_lib::select_segments_bytes_with(bytes, segments, o.spec) {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                }
            } else {
                found_json =
                    match heme_toml_lib::select_json_into_with(bytes, segments, &mut out, o.spec) {
                        Ok(v) => v,
                        Err(e) => break 'try_19 Err(e),
                    };
                None
            }
        } else if o.tagged {
            match heme_toml_lib::tagged_json_into_with(bytes, o.spec, &mut out) {
                Ok(v) => v,
                Err(e) => break 'try_19 Err(e),
            };
            None
        } else {
            match heme_toml_lib::json_into_with(bytes, &mut out, o.spec) {
                Ok(v) => v,
                Err(e) => break 'try_19 Err(e),
            };
            None
        })
    }
    .map_err(|e| Fault::Parse {
        path: source(o),
        error: e,
    })?;
    if let Some(v) = &value {
        print_json(v, o.tagged)?;
    } else if matches!(found_json, heme_toml_lib::SelectResult::Missing)
        && let Action::Get { path, .. } = &o.action
    {
        return Err(Fault::NoKey(rt::owned(&path)));
    } else {
        rt::push_byte(&mut out, b'\n');
        write_stdout_bytes(&out)?;
    }
    Ok(0)
}

/// Opens `path` once and reads through a non-empty read-only mapping when available; otherwise
/// drains the same descriptor with `Fs.read_some`. Avoids double-opening FIFOs, TOCTOU
/// re-resolution, and treating `st_size == 0` pseudo-files (e.g. procfs/sysfs) as empty input.
pub(crate) fn run_file_read_action(o: &Options, path: &OsPath) -> Result<u8, Fault> {
    let fd: Fd = match rt::sys::fs::open_mode_os(path, OpenHow::Read, 0) {
        Ok(v) => v,
        Err(IoError { kind, .. }) => {
            return Err(Fault::Io {
                path: path.display_safe(),
                kind,
            });
        }
    };
    let mapped: Option<ReadMap> = rt::sys::fs::mmap_ro_fd(fd).ok();
    match mapped {
        Some(m) => {
            if !rt::ReadMap::view_of(&m).is_empty() {
                let mut m_scope = Scoped::new(m, close_map_quiet);
                let m = &mut *m_scope;
                match rt::sys::fs::close(fd) {
                    Ok(()) => {}
                    Err(IoError { kind, .. }) => {
                        return Err(Fault::Io {
                            path: path.display_safe(),
                            kind,
                        });
                    }
                };
                return run_read_action(o, rt::ReadMap::view_of(m));
            }
            close_map_quiet(m);
        }
        None => {}
    }
    let mut buf = Bytes::new();
    match 'try_20: {
        {
            let end_21__: rt::Flow<_, std::convert::Infallible, _, std::convert::Infallible> = 'defer_21: {
                rt::Flow::Value({
                    loop {
                        if (match rt::sys::fs::read_some(fd, &mut buf) {
                            Ok(v) => v,
                            Err(e) => break 'defer_21 rt::Flow::Fail(e),
                        }) == 0
                        {
                            break;
                        }
                    }
                })
            };

            match end_21__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Fail(left_21__) => {
                    rt::sys::close_quiet(fd);
                    break 'try_20 Err(left_21__);
                }
            }
        }
        match rt::sys::fs::close(fd) {
            Ok(v) => v,
            Err(e) => break 'try_20 Err(e),
        }
        Ok(())
    } {
        Ok(()) => {}
        Err(IoError { kind, .. }) => {
            return Err(Fault::Io {
                path: path.display_safe(),
                kind,
            });
        }
    };
    run_read_action(o, &buf)
}

pub(crate) fn apply_edit_bytes(
    bytes: &[u8],
    ops: &[heme_toml_lib::EditOp],
    spec: heme_toml_lib::Spec,
    label: &str,
) -> Result<Bytes, Fault> {
    Ok(match heme_toml_lib::edit_bytes_with(bytes, ops, spec) {
        Ok(v) => v,
        Err(heme_toml_lib::EditError::Parse(e)) => {
            return Err(Fault::Parse {
                path: rt::owned(&label),
                error: e,
            });
        }
        Err(heme_toml_lib::EditError::NotFound(p)) => return Err(Fault::NoKey(p)),
        Err(heme_toml_lib::EditError::Conflict { path: target, msg }) => {
            return Err(Fault::Conflict {
                path: rt::owned(&label),
                target,
                msg,
            });
        }
    })
}

pub(crate) fn run_opts(o: &Options) -> Result<u8, Fault> {
    if let Action::Show(message) = &o.action {
        write_stdout_bytes(message.as_bytes())?;
        return Ok(0);
    }
    if let Action::Fmt {
        files,
        check,
        dest,
        opts,
    } = &o.action
    {
        return run_fmt(files, *check, dest, *opts);
    }
    if let Action::Check(files) = &o.action {
        return Ok(run_check(files, o.spec));
    }
    if let Action::Edit { ops, dest } = &o.action {
        if matches!(dest, OutputDest::InPlace) {
            let Some(target) = &o.raw_file else {
                return Err(Fault::Usage(Str::lit(
                    "htoml: --in-place requires a FILE operand",
                )));
            };
            let (anchor, input) = open_in_place_input(target)?;
            let edited: Bytes = {
                let end_23__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_23: {
                    rt::Flow::Value({
                        match apply_edit_bytes(&input, ops, o.spec, &source(o)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_23 rt::Flow::Return(Err(e)),
                        }
                    })
                };

                match end_23__ {
                    rt::Flow::Value(v) => v,
                    rt::Flow::Return(left_23__) => {
                        if left_23__.is_err() {
                            close_in_place_anchor_quiet(anchor);
                        }
                        return left_23__;
                    }
                }
            };
            publish_in_place(anchor, &input, edited)?;
            return Ok(0);
        }
        let input: Bytes = read_input(o)?;
        let edited: Bytes = apply_edit_bytes(&input, ops, o.spec, &source(o))?;
        if let OutputDest::File(path) = dest {
            write_output_file(path, edited)?;
        } else {
            write_stdout_bytes(&edited)?;
        }
        return Ok(0);
    }
    if let Some(path) = &o.raw_file {
        return run_file_read_action(o, path);
    }
    let input = read_input(o)?;
    run_read_action(o, &input)
}

pub(crate) fn run_check(files: &Vec<Option<OsPath>>, spec: heme_toml_lib::Spec) -> u8 {
    let mut status: u8 = 0;
    for f in files.iter() {
        let label: Option<Str> = match f {
            Some(p) => Some(p.display_safe()),
            None => None,
        };
        let one = Options {
            file: label,
            action: Action::Check(Vec::new()),
            spec,
            raw_file: None,
            tagged: false,
        };
        if let Err(err) = 'try_25: {
            match f {
                Some(path) => {
                    let _ = match run_file_read_action(&one, path) {
                        Ok(v) => v,
                        Err(e) => break 'try_25 Err(e),
                    };
                }
                None => {
                    let input = match read_os_or_stdin(&None) {
                        Ok(v) => v,
                        Err(e) => break 'try_25 Err(e),
                    };
                    let _ = match run_read_action(&one, &input) {
                        Ok(v) => v,
                        Err(e) => break 'try_25 Err(e),
                    };
                }
            }
            Ok(())
        } {
            let code: u8 = report_fault(&err, 2);
            if code > status {
                status = code;
            }
        }
    }
    status
}

pub(crate) fn report_fault(err: &Fault, parse_code: u8) -> u8 {
    match err {
        Fault::BrokenPipe => 0,
        Fault::Usage(message) => {
            rt::sys::stdio::eprintln(&rt::text::trim_end(message));
            2
        }
        Fault::Io { path, kind } => {
            rt::sys::stdio::eprintln(&rt::text(&[&"htoml: ", &path, &": ", &kind]));
            2
        }
        Fault::Parse { path, error } => {
            rt::sys::stdio::eprintln(&rt::text(&[
                &"htoml: ",
                &path,
                &":",
                &error.line,
                &":",
                &error.col,
                &": ",
                &error.msg,
                &" (byte ",
                &error.offset,
                &")",
            ]));
            parse_code
        }
        Fault::Conflict { path, target, msg } => {
            rt::sys::stdio::eprintln(&rt::text(&[
                &"htoml: ", &path, &": `", &target, &"`: ", &msg,
            ]));
            2
        }
        Fault::NoKey(path) => {
            rt::sys::stdio::eprintln(&rt::text(&[&"htoml: no value at `", &path, &"`"]));
            1
        }
    }
}

pub fn exec_raw(raw: &[Bytes]) -> u8 {
    let o: Options = match parse_raw(raw) {
        Ok(v) => v,
        Err(err) => return report_fault(&err, 2),
    };
    // `toml-test` requires exit 1 when a decoder rejects invalid TOML; in `--tagged`
    // decoder mode (without `--get` or `--check`), exit 1 has no other meaning.
    let parse_code: u8 = if o.tagged && matches!(o.action, Action::Print) {
        1
    } else {
        2
    };
    match run_opts(&o) {
        Ok(v) => v,
        Err(err) => report_fault(&err, parse_code),
    }
}

pub(crate) fn exec_words(words: &Vec<Str>) -> u8 {
    let raw: Vec<Bytes> = raw_of_words(words);
    exec_raw(&raw)
}

pub fn main() -> u8 {
    {
        rt::sys::process::ignore_sigpipe();
        let raw: Vec<Bytes> = rt::os::args_bytes();
        exec_raw(&raw)
    }
}
