//! `std/cli/parse.blood`.
use crate::*;

/// The spec for `T` with `name` and `version`: an empty `name` keeps the header's name and an
/// empty `version` keeps the header's version; a non-empty value overrides it.
pub(crate) fn versioned_spec<T: Command>(name: &str, version: &str) -> Spec {
    let s: Spec = describe::<T>(name);
    if !version.is_empty() {
        with_version(s, version)
    } else {
        s
    }
}

/// Parses `args` (without the program's name) as a `T`, using `cli.Command.header<T>()` for
/// the root name and version. Fails with `code` 0 for `-h` / `--help` and, when the header's
/// `version` is non-empty, `-V` / `--version` ([[cli.UsageKind.Version]]), or with the message
/// and usage on error.
pub fn parse<T: Command>(args: &Vec<Str>) -> Result<T, Usage> {
    parse_versioned::<T>("", "", args)
}

/// Parses `args` as a `T` whose root command is named `name` (`cli.Command.header<T>().name` when
/// `name` is empty), short-circuiting `-V` / `--version` to `Usage` (`code` 0) before
/// required-argument checks. A non-empty `version` overrides the header's version; an empty
/// `version` keeps it.
pub fn parse_versioned<T: Command>(name: &str, version: &str, args: &Vec<Str>) -> Result<T, Usage> {
    let s: Spec = versioned_spec::<T>(name, version);
    let m: Matches = matches(s, args)?;
    <T as Command>::decode(&m, ROOT_CMD)
}

/// Parses `args` against `s` and decodes `T` at the root command.
pub fn parse_spec<T: Command>(s: Spec, args: &[Str]) -> Result<T, Usage> {
    let m: Matches = matches_ref(s, args)?;
    <T as Command>::decode(&m, ROOT_CMD)
}

/// Parses raw OS-byte `args` (`argv[1..]`) as a `T`, using `cli.Command.header<T>()` for the
/// root name and version, short-circuiting `-h` / `--help` and header-driven `-V` / `--version`
/// (`code` 0, [[cli.UsageKind.Version]]) before required-argument checks. Preserves non-UTF-8
/// bytes in [[std.path.OsPath]] / [[cli.RawOperand]] fields on POSIX and rejects ill-formed UTF-8
/// everywhere else (`code` 2).
pub fn parse_bytes<T: Command>(args: &[Bytes]) -> Result<T, Usage> {
    parse_versioned_bytes::<T>("", "", args)
}

/// Parses raw OS-byte `args` as a `T` with `name` and `-V` / `--version`: a non-empty `version`
/// overrides the header's version, and an empty one keeps it.
pub fn parse_versioned_bytes<T: Command>(
    name: &str,
    version: &str,
    args: &[Bytes],
) -> Result<T, Usage> {
    let s: Spec = versioned_spec::<T>(name, version);
    let m: Matches = matches_bytes(s, args)?;
    <T as Command>::decode(&m, ROOT_CMD)
}

/// The name the OS reports for the running executable: the basename of
/// `std.sys.Process.self_path()`, or `None` when the platform cannot say.
pub(crate) fn env_program() -> Option<Str> {
    match 'try_1: {
        let path: Str = match rt::sys::process::self_path() {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let name: Str = match rt::path::file_name_view(&path) {
            Some(n) => rt::owned(&n),
            None => Str::new(),
        };
        Ok(Some(name))
    } {
        Ok(v) => v,
        Err(IoError { .. }) => None,
    }
}

/// Matches the process's own raw OS-byte command line (`std.os.args_bytes()`) and environment
/// fallbacks against `spec`, sampling `env` before checking relations and required arguments.
/// Needs only `std.sys.Env` (zero `.Ffi`).
pub fn match_env_bytes(spec: Spec) -> Result<Matches, Usage> {
    let raw: Vec<Bytes> = rt::os::args_bytes();
    let vals: Vec<EnvVal> = env_snapshot(&spec);
    matches_core(spec, &[], &raw, false, target_os() as u8, vals)
}

/// Parses the process's own raw command line and environment variables as a `T`, naming the root
/// command `name` (`cli.Command.header<T>().name` when `name` is empty) and advertising the
/// header's `version` for `-V` / `--version` unless a non-empty `version` overrides it. Needs only
/// `std.sys.Env` (no `std.sys.Process`, zero `.Ffi`), preserves raw non-UTF-8 bytes in
/// [[std.path.OsPath]] / [[cli.RawOperand]] fields on POSIX, and fails closed on ill-formed UTF-8
/// in text/scalar arguments without lossy `U+FFFD` decoding.
pub fn try_parse_env_as<T: Command>(name: &str, version: &str) -> Result<T, Usage> {
    let spec: Spec = versioned_spec::<T>(name, version);
    let m: Matches = match_env_bytes(spec)?;
    <T as Command>::decode(&m, ROOT_CMD)
}

/// Parses the process's own command line as a `T`, naming the program after the basename of the
/// executable running it, or after `cli.Command.header<T>().name` when the platform cannot report its path.
pub fn parse_self<T: Command>() -> Result<T, Usage> {
    let program: Str = env_program().unwrap_or_default();
    try_parse_env_as::<T>(&program, "")
}

/// Runs a `T` as the whole program: parses the process's own command line, names usage after the
/// executable, and reports `--help`, `--version` or a usage error through `cli.report`. Otherwise
/// hands the parsed `T` to `body` and answers its exit code, so a successful parse is never
/// silently dropped on the floor. Marked `@inline` so `body` can use ambient services from the
/// caller's scope and propagate failures (`fails E`).
#[inline]
pub fn run<E, T: Command>(body: impl FnOnce(&T) -> Result<u8, E>) -> Result<u8, E> {
    let parsed: T = match parse_self::<T>() {
        Ok(v) => v,
        Err(u) => return Ok(report(u)),
    };
    body(&parsed)
}

/// Runs a `T` as the whole program without `std.sys.Process`: parses the process's own command
/// line and environment under `name` (`cli.Command.header<T>().name` when empty) and `version` (an
/// empty `version` keeps the header's version and a non-empty one overrides it, for `-V` /
/// `--version`), and reports `--help`, `--version` or a usage error through `cli.report`.
/// Otherwise hands the parsed `T` to `body` and answers its exit code.
#[inline]
pub fn run_as<E, T: Command>(
    name: &str,
    version: &str,
    body: impl FnOnce(&T) -> Result<u8, E>,
) -> Result<u8, E> {
    let parsed: T = match try_parse_env_as::<T>(name, version) {
        Ok(v) => v,
        Err(u) => return Ok(report(u)),
    };
    body(&parsed)
}

pub(crate) fn version_text(v: &str) -> Str {
    if v.ends_with("\n") {
        rt::owned(&v)
    } else {
        rt::text(&[&v, &"\n"])
    }
}

/// The help page for `cmd` at `level` (`code` 0), read from the spec's own usage lines and
/// wrap width.
pub(crate) fn help_usage(s: &Spec, cmd: u64, level: HelpLevel) -> Usage {
    let c: CmdId = at_cmd(cmd);
    Usage {
        message: help(s, c, level),
        usage: usage(s, c),
        code: 0,
        kind: UsageKind::Help(level),
    }
}

pub(crate) fn version_usage(s: &Spec, cmd: u64) -> Usage {
    Usage {
        message: version_text(&s.version),
        usage: usage(s, at_cmd(cmd)),
        code: 0,
        kind: UsageKind::Version,
    }
}

/// The completion script for `shell` (`code` 0), or the refusal of a shell name no generator
/// answers to.
pub(crate) fn completion_usage(s: &Spec, cmd: u64, shell: &str) -> Usage {
    match parse_shell(shell) {
        Some(sh) => Usage {
            message: complete(s, sh),
            usage: usage(s, at_cmd(cmd)),
            code: 0,
            kind: UsageKind::Completion(sh),
        },
        None => usage_error(
            s,
            ParseError::Custom {
                cmd: at_cmd(cmd),
                message: rt::text(&[
                    &"invalid value '",
                    &shell,
                    &"' for '--completions': expected bash, zsh or fish",
                ]),
            },
        ),
    }
}

/// Prints `u` (help, version, or completions when `code == 0` to standard output; non-zero errors
/// to standard error) and returns the exit code to end with: `catch { u => cli.report(u) }` in
/// `main`. Needs only `std.sys.Stdio`, so a CLI reports usage without `std.os.Libc` and the FFI
/// capability cliff.
///
/// When `code == 0`, writes via [[std.sys.Stdio.write_out_or_broken_pipe]]: returns `0` on
/// success or `std.sys.IoKind.BrokenPipe`, and returns `1` without writing to standard error on
/// any other `std.sys.IoError`. Callers that want a program-prefixed diagnostic or another exit
/// code can handle `u.code == 0` with `write_out_or_broken_pipe` directly. Inherited `SIGPIPE`
/// disposition is unchanged; see [[std.sys.Stdio.write_out_or_broken_pipe]] for ignoring
/// `SIGPIPE` on POSIX so a closed reader yields `BrokenPipe` instead of ending the process.
pub fn report(u: Usage) -> u8 {
    let code: u8 = u.code;
    let text: Str = show(u);
    if code == 0 {
        // Both `true` (written) and `false` (`BrokenPipe`) keep exit code `0`.
        let _ = match rt::sys::stdio::write_out_or_broken_pipe(text.as_bytes()) {
            Ok(v) => v,
            Err(IoError { .. }) => return 1,
        };
    } else {
        // `show` ends an error with one newline; `eprintln` writes that newline itself.
        rt::sys::stdio::eprintln(&rt::text::trim_end(&text));
    }
    code
}

/// The complete text `u` prints: the page, version line, completion script, or the
/// [[cli.render_error]] block `usage_error` rendered when the line was refused.
pub fn show(u: Usage) -> Str {
    u.message
}

/// A pre-scanned negation of `arg`: a reset with `.None` text for a value option, a reset with
/// `"false"` text for a count flag, or `"false"` for a boolean flag, matching [[push_negation]].
pub(crate) fn prescan_negation(s: &Spec, arg: u64, shown: &str, arg_no: u64) -> Hit {
    let a = &s.args[arg as usize];
    let reset = arg_negates_as_reset(a);
    Hit {
        arg: at_arg(arg),
        text: negation_text(a),
        shown: rt::owned(&shown),
        reset,
        arg_no,
        after_double_dash: false,
        extra: Vec::new(),
        raw: None,
        raw_extra: Vec::new(),
    }
}

/// A `prescan` argument whose value words are still owed: the hit waits until all `need`
/// remaining tokens are pulled from the feed (or argv ends).
#[derive(Clone, Debug)]
pub(crate) struct HeldHit {
    pub(crate) arg: u64,
    pub(crate) shown: Str,
    pub(crate) need: u64,
    pub(crate) text: Option<Str>,
    pub(crate) extra: Vec<Str>,
    pub(crate) arg_no: u64,
}

/// The hit a held argument records, keeping every value word collected so far.
pub(crate) fn held_hit(h: HeldHit) -> Hit {
    Hit {
        arg: at_arg(h.arg),
        text: h.text,
        shown: h.shown,
        extra: h.extra,
        arg_no: h.arg_no,
        after_double_dash: false,
        reset: false,
        raw: None,
        raw_extra: Vec::new(),
    }
}

/// Accumulator carried across [[step_argv]] steps during [[cli.prescan]].
#[derive(Clone, Debug)]
pub(crate) struct PrescanState {
    pub(crate) out: Vec<Hit>,
    pub(crate) held: Option<HeldHit>,
    pub(crate) arg_no: u64,
}

pub(crate) fn record_prescan_take(
    s: &Spec,
    ps: &mut PrescanState,
    arg: u64,
    shown: &str,
    take: OptTake,
    tok_str: &str,
    inline_at: u64,
) {
    let arg_no = ps.arg_no;
    match take {
        OptTake::Inline(more) => {
            let first: Str = Str::from(&tok_str[inline_at as usize..tok_str.len()]);
            if more == 0 {
                let text: Option<Str> = Some(first);
                ps.out.push(Hit {
                    arg: at_arg(arg),
                    text,
                    shown: rt::owned(&shown),
                    arg_no,
                    after_double_dash: false,
                    extra: Vec::new(),
                    reset: false,
                    raw: None,
                    raw_extra: Vec::new(),
                });
            } else {
                ps.held = Some(HeldHit {
                    arg,
                    shown: rt::owned(&shown),
                    need: more,
                    text: Some(first),
                    extra: Vec::with_capacity(more as usize),
                    arg_no,
                });
            }
        }
        OptTake::Fallback => {
            let text: Option<Str> = Some(s.args[arg as usize].opts.default_missing.clone());
            ps.out.push(Hit {
                arg: at_arg(arg),
                text,
                shown: rt::owned(&shown),
                arg_no,
                after_double_dash: false,
                extra: Vec::new(),
                reset: false,
                raw: None,
                raw_extra: Vec::new(),
            });
        }
        OptTake::Words(need) => {
            if need == 0 {
                ps.out.push(Hit {
                    arg: at_arg(arg),
                    text: None,
                    shown: rt::owned(&shown),
                    arg_no,
                    after_double_dash: false,
                    extra: Vec::new(),
                    reset: false,
                    raw: None,
                    raw_extra: Vec::new(),
                });
            } else {
                let extra_buf: Vec<Str> = if need > 1 {
                    Vec::with_capacity((need - 1) as usize)
                } else {
                    Vec::new()
                };
                ps.held = Some(HeldHit {
                    arg,
                    shown: rt::owned(&shown),
                    need,
                    text: None,
                    extra: extra_buf,
                    arg_no,
                });
            }
        }
        OptTake::Flag => {}
    }
}

pub(crate) fn handle_prescan_step(
    s: &Spec,
    ps: &mut PrescanState,
    st: &mut StepState,
    tok_str: &str,
) -> bool {
    let raw = tok_str.as_bytes();
    let arg_no = ps.arg_no;
    match step_argv(s, st, raw, true, tok_str) {
        StepEvent::ValueWord => {
            if let Some(mut h) = std::mem::replace(&mut ps.held, None) {
                h.arg_no = arg_no;
                if matches!(h.text, None) {
                    h.text = Some(rt::owned(&tok_str));
                } else {
                    h.extra.push(rt::owned(&tok_str));
                }
                if h.need <= 1 {
                    ps.out.push(held_hit(h));
                } else {
                    h.need -= 1;
                    ps.held = Some(h);
                }
            }
            true
        }
        StepEvent::EndOfOpts => false,
        StepEvent::ExactFlag { arg, budget_ok } => {
            if s.args[arg as usize].opts.prescan {
                let shown = rt::owned(&tok_str);
                ps.out.push(Hit {
                    arg: at_arg(arg),
                    text: None,
                    shown,
                    arg_no,
                    after_double_dash: false,
                    extra: Vec::new(),
                    reset: false,
                    raw: None,
                    raw_extra: Vec::new(),
                });
            }
            budget_ok
        }
        StepEvent::ExactOpt { arg, take } => {
            if s.args[arg as usize].opts.prescan {
                record_prescan_take(s, ps, arg, tok_str, take, tok_str, tok_str.len() as u64);
            }
            true
        }
        StepEvent::LongFlag {
            arg,
            parts,
            budget_ok,
        } => {
            if s.args[arg as usize].opts.prescan {
                let shown: Str = rt::text(&[
                    &"--",
                    &&tok_str[parts.name_at as usize..parts.name_end as usize],
                ]);
                let text: Option<Str> = if parts.has_inline {
                    Some(Str::from(&tok_str[parts.inline_at as usize..tok_str.len()]))
                } else {
                    None
                };
                ps.out.push(Hit {
                    arg: at_arg(arg),
                    text,
                    shown,
                    arg_no,
                    after_double_dash: false,
                    extra: Vec::new(),
                    reset: false,
                    raw: None,
                    raw_extra: Vec::new(),
                });
            }
            budget_ok
        }
        StepEvent::LongOpt { arg, parts, take } => {
            if s.args[arg as usize].opts.prescan {
                record_prescan_take(
                    s,
                    ps,
                    arg,
                    &rt::text(&[
                        &"--",
                        &&tok_str[parts.name_at as usize..parts.name_end as usize],
                    ]),
                    take,
                    tok_str,
                    parts.inline_at,
                );
            }
            true
        }
        StepEvent::LongNegated { arg, parts } => {
            if s.args[arg as usize].opts.prescan {
                let shown = rt::text(&[
                    &"--",
                    &&tok_str[parts.name_at as usize..parts.name_end as usize],
                ]);
                ps.out.push(prescan_negation(s, arg, &shown, arg_no));
            }
            true
        }
        StepEvent::ShortFlag {
            arg,
            at,
            next,
            budget_ok,
        } => {
            if s.args[arg as usize].opts.prescan {
                let shown = rt::text(&[&"-", &&tok_str[at as usize..next as usize]]);
                ps.out.push(Hit {
                    arg: at_arg(arg),
                    text: None,
                    shown,
                    arg_no,
                    after_double_dash: false,
                    extra: Vec::new(),
                    reset: false,
                    raw: None,
                    raw_extra: Vec::new(),
                });
            }
            budget_ok
        }
        StepEvent::ShortOpt {
            arg,
            at,
            next,
            take,
        } => {
            if s.args[arg as usize].opts.prescan {
                record_prescan_take(
                    s,
                    ps,
                    arg,
                    &rt::text(&[&"-", &&tok_str[at as usize..next as usize]]),
                    take,
                    tok_str,
                    next,
                );
            }
            true
        }
        StepEvent::ShortNegate { arg, at, next } => {
            if s.args[arg as usize].opts.prescan {
                ps.out.push(prescan_negation(
                    s,
                    arg,
                    &rt::text(&[&"-", &&tok_str[at as usize..next as usize]]),
                    arg_no,
                ));
            }
            true
        }
        StepEvent::Word { outcome, .. } => !outcome.absorb,
        StepEvent::Builtin(..)
        | StepEvent::LongEmpty
        | StepEvent::LongBadUtf8(..)
        | StepEvent::LongUnknown(..)
        | StepEvent::ShortHelp
        | StepEvent::ShortVersion
        | StepEvent::ShortBroken { .. }
        | StepEvent::ShortUnknown { .. } => true,
    }
}

/// Every `prescan: true` argument `args` names, in order, without failing. Tokens come from the
/// matcher's own [[ArgvFeed]] and are read by its own classifier ([[argv_token]],
/// [[lookup_long]], [[short_read]], [[take_of]], [[cli_word]]), so `expand` tokens are read
/// where the matcher reads them (a short cluster's after any value its later units owe), and a
/// token this cannot place is skipped where the matcher would refuse it. A value token of a
/// known option is stepped over, inline or not (`--config x`, `--pair=a b` and `-pa b` never
/// read a value as a flag, and a `default_missing` flag takes no word at all); a negate spelling
/// counts as that argument's off state; a flag in a short cluster records no value;
/// `--completions` spends its shell word; a hyphen operand (`-7`) fills its positional; a
/// `trailing_var_arg` positional stops the scan at its first operand; and scanning stops at
/// `--`, or where an `expand` cycle spends the expansion budget. Each hit sets `arg_no` to the
/// 1-based index in `args` of its last consumed token (`0` when `expand`-injected), matching
/// [[cli.matches]].
pub fn prescan(s: &Spec, args: &[Str]) -> Vec<Hit> {
    let mut st: StepState = step_state_new(s);
    let mut ps: PrescanState = PrescanState {
        out: Vec::new(),
        held: None,
        arg_no: 0,
    };
    let mut cur_injected: Str = Str::new();
    let mut cur_arg_idx: u64 = 0;
    let mut cur_is_injected: bool = false;
    loop {
        match advance_feed(&mut st, args.len() as u64) {
            FeedStep::Ready => {}
            FeedStep::Done | FeedStep::Budget => break,
            FeedStep::Injected(text) => {
                cur_injected = text;
                cur_is_injected = true;
            }
            FeedStep::Arg(idx) => {
                cur_arg_idx = idx;
                cur_is_injected = false;
            }
        }
        ps.arg_no = if cur_is_injected { 0 } else { cur_arg_idx + 1 };
        let keep: bool = if cur_is_injected {
            handle_prescan_step(s, &mut ps, &mut st, &cur_injected)
        } else {
            handle_prescan_step(s, &mut ps, &mut st, &args[cur_arg_idx as usize])
        };
        if !keep {
            break;
        }
    }
    // A value argv never supplied: the hit keeps whatever words arrived before argv ended.
    if let Some(h) = std::mem::replace(&mut ps.held, None) {
        ps.out.push(held_hit(h));
    }
    ps.out
}

/// Reads the UTF-8 words in `args`, transferring `s` into the resulting [[cli.Matches]].
pub fn matches(s: Spec, args: &Vec<Str>) -> Result<Matches, Usage> {
    matches_ref(s, args)
}

/// Samples every argument's `env:` fallback once, so [[cli.Matches.env_vals]] carries the values
/// and `decode` never touches the environment.
pub(crate) fn env_snapshot(s: &Spec) -> Vec<EnvVal> {
    let mut out: Vec<EnvVal> = Vec::new();
    for a in s.args.iter() {
        if arg_arity(a) == 1 && !a.opts.env.is_empty() {
            if let Some(v) = rt::sys::env::var(&a.opts.env) {
                out.push(EnvVal {
                    name: a.opts.env.clone(),
                    value: v.clone(),
                });
            }
        }
    }
    out
}

pub(crate) fn handle_match_step(
    spec: &Spec,
    ms: &mut MatchState,
    st: &mut StepState,
    tok_bytes: &[u8],
    tok_is_utf8: bool,
    tok_str: &str,
    arg_no: u64,
) -> Result<(), Usage> {
    match step_argv(spec, st, tok_bytes, tok_is_utf8, tok_str) {
        StepEvent::ValueWord => {
            handle_pending_value(spec, ms, st.cmd, tok_bytes, tok_is_utf8, tok_str, arg_no)
        }
        StepEvent::EndOfOpts => Ok(()),
        StepEvent::Builtin(which) => match which {
            BuiltinOpt::Help(level) => {
                if matches!(ms.early_info, None) {
                    ms.early_info = Some(help_usage(spec, st.cmd, level));
                };
                Ok(())
            }
            BuiltinOpt::Version => {
                if matches!(ms.early_info, None) {
                    ms.early_info = Some(version_usage(spec, st.cmd));
                };
                Ok(())
            }
            BuiltinOpt::Completions => {
                ms.pending = Pending::Completions;
                Ok(())
            }
        },
        StepEvent::ExactFlag { arg, budget_ok } => {
            let shown: Str = if tok_is_utf8 {
                rt::owned(&tok_str)
            } else {
                require_utf8_slice(spec, st.cmd, arg_no, 0, tok_bytes)?
            };
            {
                let early_ok = ms.early_info.is_some();
                hit(
                    spec,
                    &mut ms.hits,
                    st.cmd,
                    arg,
                    &None,
                    &shown,
                    arg_no,
                    early_ok,
                )
            }?;
            if !budget_ok {
                return Err(expand_budget_error(spec, st.cmd));
            };
            Ok(())
        }
        StepEvent::ExactOpt { arg, take } => {
            let shown: Str = if tok_is_utf8 {
                rt::owned(&tok_str)
            } else {
                require_utf8_slice(spec, st.cmd, arg_no, 0, tok_bytes)?
            };
            apply_opt_take(
                spec,
                ms,
                st.cmd,
                arg,
                &shown,
                take,
                tok_bytes,
                tok_is_utf8,
                tok_str,
                tok_bytes.len() as u64,
                arg_no,
            )
        }
        StepEvent::LongEmpty => {
            let full_tok: Str = if tok_is_utf8 {
                rt::owned(&tok_str)
            } else {
                require_utf8_slice(spec, st.cmd, arg_no, 0, tok_bytes)?
            };
            if ms.early_info.is_some() {
                ms.saw_unknown_opt = true;
                Ok(())
            } else {
                Err(unexpected(spec, st.cmd, &full_tok))
            }
        }
        StepEvent::LongBadUtf8(parts) => validate_utf8_slice(
            spec,
            st.cmd,
            arg_no,
            parts.name_at,
            &tok_bytes[parts.name_at as usize..parts.name_end as usize],
        ),
        StepEvent::LongFlag {
            arg,
            parts,
            budget_ok,
        } => {
            let name: Str =
                long_name_str(spec, st.cmd, arg_no, tok_bytes, tok_is_utf8, tok_str, parts)?;
            handle_long_flag(
                spec,
                ms,
                st.cmd,
                arg,
                &rt::text(&[&"--", &name]),
                parts,
                tok_bytes,
                tok_is_utf8,
                tok_str,
                arg_no,
            )?;
            if !budget_ok {
                return Err(expand_budget_error(spec, st.cmd));
            };
            Ok(())
        }
        StepEvent::LongOpt { arg, parts, take } => {
            let name: Str =
                long_name_str(spec, st.cmd, arg_no, tok_bytes, tok_is_utf8, tok_str, parts)?;
            apply_opt_take(
                spec,
                ms,
                st.cmd,
                arg,
                &rt::text(&[&"--", &name]),
                take,
                tok_bytes,
                tok_is_utf8,
                tok_str,
                parts.inline_at,
                arg_no,
            )
        }
        StepEvent::LongNegated { arg, parts } => {
            let name: Str =
                long_name_str(spec, st.cmd, arg_no, tok_bytes, tok_is_utf8, tok_str, parts)?;
            let shown: Str = rt::text(&[&"--", &name]);
            if parts.has_inline {
                let extra: Str = if tok_is_utf8 {
                    Str::from(&tok_str[parts.inline_at as usize..tok_str.len()])
                } else {
                    require_utf8_slice(
                        spec,
                        st.cmd,
                        arg_no,
                        parts.inline_at,
                        &tok_bytes[parts.inline_at as usize..tok_bytes.len()],
                    )?
                };
                if !ms.early_info.is_some() {
                    return Err(usage_error(
                        spec,
                        ParseError::UnexpectedValue {
                            cmd: at_cmd(st.cmd),
                            arg: Some(at_arg(arg)),
                            flag: shown,
                            value: extra,
                        },
                    ));
                };
                Ok(())
            } else {
                {
                    let early_ok = ms.early_info.is_some();
                    push_negation(spec, &mut ms.hits, st.cmd, arg, &shown, arg_no, early_ok)
                }
            }
        }
        StepEvent::LongUnknown(parts) => {
            let name: Str =
                long_name_str(spec, st.cmd, arg_no, tok_bytes, tok_is_utf8, tok_str, parts)?;
            handle_long_unknown(
                spec,
                ms,
                st.cmd,
                &name,
                &rt::text(&[&"--", &name]),
                parts,
                tok_bytes,
                tok_is_utf8,
                tok_str,
                arg_no,
            )
        }
        StepEvent::ShortFlag {
            arg,
            at,
            next,
            budget_ok,
        } => {
            let unit: Str = short_unit_str(
                spec,
                st.cmd,
                arg_no,
                tok_bytes,
                tok_is_utf8,
                tok_str,
                at,
                next,
            )?;
            {
                let shown = &rt::text(&[&"-", &unit]);
                let early_ok = ms.early_info.is_some();
                hit(
                    spec,
                    &mut ms.hits,
                    st.cmd,
                    arg,
                    &None,
                    shown,
                    arg_no,
                    early_ok,
                )
            }?;
            if !budget_ok {
                return Err(expand_budget_error(spec, st.cmd));
            };
            Ok(())
        }
        StepEvent::ShortOpt {
            arg,
            at,
            next,
            take,
        } => {
            let unit: Str = short_unit_str(
                spec,
                st.cmd,
                arg_no,
                tok_bytes,
                tok_is_utf8,
                tok_str,
                at,
                next,
            )?;
            apply_opt_take(
                spec,
                ms,
                st.cmd,
                arg,
                &rt::text(&[&"-", &unit]),
                take,
                tok_bytes,
                tok_is_utf8,
                tok_str,
                next,
                arg_no,
            )
        }
        StepEvent::ShortNegate { arg, at, next } => {
            let unit: Str = short_unit_str(
                spec,
                st.cmd,
                arg_no,
                tok_bytes,
                tok_is_utf8,
                tok_str,
                at,
                next,
            )?;
            {
                let shown = &rt::text(&[&"-", &unit]);
                let early_ok = ms.early_info.is_some();
                push_negation(spec, &mut ms.hits, st.cmd, arg, shown, arg_no, early_ok)
            }
        }
        StepEvent::ShortHelp => {
            if matches!(ms.early_info, None) {
                ms.early_info = Some(help_usage(spec, st.cmd, HelpLevel::Short));
            };
            Ok(())
        }
        StepEvent::ShortVersion => {
            if matches!(ms.early_info, None) {
                ms.early_info = Some(version_usage(spec, st.cmd));
            };
            Ok(())
        }
        StepEvent::ShortBroken { at, .. } => validate_utf8_slice(
            spec,
            st.cmd,
            arg_no,
            at,
            &tok_bytes[at as usize..tok_bytes.len()],
        ),
        StepEvent::ShortUnknown { at, next } => {
            if ms.early_info.is_some() {
                ms.saw_unknown_opt = true;
                if !tok_is_utf8 {
                    validate_utf8_slice(
                        spec,
                        st.cmd,
                        arg_no,
                        next,
                        &tok_bytes[next as usize..tok_bytes.len()],
                    )?;
                };
                Ok(())
            } else {
                let unit: Str = short_unit_str(
                    spec,
                    st.cmd,
                    arg_no,
                    tok_bytes,
                    tok_is_utf8,
                    tok_str,
                    at,
                    next,
                )?;
                Err(unexpected(spec, st.cmd, &rt::text(&[&"-", &unit])))
            }
        }
        StepEvent::Word { outcome, mode } => handle_word(
            spec,
            ms,
            &st.path,
            st.cmd,
            outcome,
            mode,
            tok_bytes,
            tok_is_utf8,
            tok_str,
            arg_no,
        ),
    }
}

pub(crate) fn matches_core(
    spec: Spec,
    str_args: &[Str],
    byte_args: &[Bytes],
    from_str: bool,
    os: u8,
    env_vals: Vec<EnvVal>,
) -> Result<Matches, Usage> {
    let total_args: u64 = if from_str {
        str_args.len() as u64
    } else {
        byte_args.len() as u64
    };
    let mut st: StepState = step_state_new(&spec);
    let mut ms: MatchState = MatchState {
        allow_raw: os != 2,
        from_str,
        hits: Vec::new(),
        pending: Pending::None,
        early_info: None,
        saw_unknown_opt: false,
    };
    let mut cur_injected: Str = Str::new();
    let mut cur_arg_idx: u64 = 0;
    let mut cur_is_injected: bool = false;
    let mut cur_arg_no: u64 = 0;
    loop {
        match advance_feed(&mut st, total_args) {
            FeedStep::Ready => {}
            FeedStep::Done => break,
            FeedStep::Budget => return Err(expand_budget_error(&spec, st.cmd)),
            FeedStep::Injected(text) => {
                cur_injected = text;
                cur_is_injected = true;
                cur_arg_no = 0;
            }
            FeedStep::Arg(idx) => {
                cur_arg_idx = idx;
                cur_is_injected = false;
                cur_arg_no = idx + 1;
            }
        }
        if cur_is_injected {
            let raw = cur_injected.as_bytes();
            handle_match_step(
                &spec,
                &mut ms,
                &mut st,
                raw,
                true,
                &cur_injected,
                cur_arg_no,
            )?;
        } else if from_str {
            let raw = str_args[cur_arg_idx as usize].as_bytes();
            handle_match_step(
                &spec,
                &mut ms,
                &mut st,
                raw,
                true,
                &str_args[cur_arg_idx as usize],
                cur_arg_no,
            )?;
        } else {
            handle_match_step(
                &spec,
                &mut ms,
                &mut st,
                &byte_args[cur_arg_idx as usize],
                false,
                "",
                cur_arg_no,
            )?;
        }
    }
    if let Some(u) = &ms.early_info {
        return Err(u.clone());
    }
    match &ms.pending {
        Pending::None => {}
        Pending::Completions => {
            return Err(usage_error(
                &spec,
                ParseError::MissingValue {
                    cmd: at_cmd(st.cmd),
                    arg: None,
                    flag: Str::lit("--completions"),
                    need: 1,
                    got: 0,
                },
            ));
        }
        Pending::Values {
            arg,
            shown,
            need,
            collected,
        } => {
            return Err(usage_error(
                &spec,
                ParseError::MissingValue {
                    cmd: at_cmd(st.cmd),
                    arg: Some(at_arg(*arg)),
                    flag: rt::owned(&shown),
                    need: *need as u8,
                    got: collected.len() as u64 as u8,
                },
            ));
        }
        Pending::StrValues {
            arg,
            shown,
            need,
            collected,
        } => {
            return Err(usage_error(
                &spec,
                ParseError::MissingValue {
                    cmd: at_cmd(st.cmd),
                    arg: Some(at_arg(*arg)),
                    flag: rt::owned(&shown),
                    need: *need as u8,
                    got: collected.len() as u64 as u8,
                },
            ));
        }
    }
    loop {
        let def: u64 = default_child(&spec, st.cmd);
        if def == st.cmd {
            break;
        }
        st.cmd = def;
        st.path.push(st.cmd);
    }
    relations(&spec, &ms.hits, &env_vals, &st.path, st.cmd)?;
    if !early_exit_hit(&spec, &ms.hits) {
        let n_args: u64 = spec.args.len() as u64;
        let mut hit_counts: Vec<u64> = Vec::new();
        let mut have_counts: bool = false;
        let mut missing: Vec<ArgId> = Vec::new();
        for i in 0..n_args {
            if required(&spec.args[i as usize]) && on_path(&st.path, spec.args[i as usize].cmd) {
                if !have_counts {
                    hit_counts = vec![0; n_args as usize];
                    for h in ms.hits.iter() {
                        let ai: u64 = h.arg.id as u64;
                        if ai < n_args {
                            if h.reset {
                                hit_counts[ai as usize] = 0;
                            } else {
                                hit_counts[ai as usize] += 1;
                            }
                        }
                    }
                    have_counts = true;
                }
                if hit_counts[i as usize] == 0
                    && matches!(env_fallback_index(&spec.args[i as usize], &env_vals), None)
                {
                    missing.push(at_arg(i));
                }
            }
        }
        if !missing.is_empty() {
            return Err(usage_error(
                &spec,
                ParseError::MissingRequired {
                    cmd: at_cmd(st.cmd),
                    args: missing,
                },
            ));
        }
        if has_children(&spec, st.cmd) {
            return Err(usage_error(
                &spec,
                ParseError::MissingSubcommand(at_cmd(st.cmd)),
            ));
        }
    }
    let index: HitIndex = build_index(&spec, &ms.hits);
    Ok(Matches {
        spec,
        hits: ms.hits,
        path: st.path,
        index,
        env_vals,
    })
}

/// Target-OS-parameterized byte-token matcher (`os == 2u8` disables raw OS-byte relaxation on
/// Windows while POSIX preserves raw bytes on `raw_bytes` / `raw_pair_value` arguments). Every
/// non-raw token in `args` (`argv[1..]`) is validated as strict UTF-8 left-to-right — including
/// tokens following `--help`, `-h`, `--version`, `-V`, or overridden `last_wins` options — while
/// valid-UTF-8 `--help` / `--version` lines still short-circuit with `code` 0.
pub fn matches_bytes_target(spec: Spec, args: &[Bytes], os: u8) -> Result<Matches, Usage> {
    matches_core(spec, &[], args, false, os, Vec::new())
}

/// Reads raw OS-byte `args` (`argv[1..]`) against `s`: preserves raw bytes in `OsPath` and
/// `RawOperand` arguments on POSIX while failing closed (`code` 2) on ill-formed UTF-8 in every
/// other token (and on all tokens when `std.os.target_os() == 2u8`).
pub fn matches_bytes(s: Spec, args: &[Bytes]) -> Result<Matches, Usage> {
    matches_bytes_target(s, args, target_os() as u8)
}

/// Reads `args` against `s`, scanning UTF-8 argv words directly through the shared [[step_argv]]
/// state machine without copying `args` into `Bytes`.
pub(crate) fn matches_ref(s: Spec, args: &[Str]) -> Result<Matches, Usage> {
    matches_core(s, args, &[], true, 0, Vec::new())
}
