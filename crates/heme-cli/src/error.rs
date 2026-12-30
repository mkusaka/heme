//! `std/cli/error.blood`.
use crate::*;

/// Why a command line was refused, as data.
///
/// Every variant names the command it happened in ([[cli.CmdId]]) and keeps `flag` as the user
/// spelled it, so `-d` and `--depth` stay apart and a renderer needs no argv. `arg` is the
/// field the error is about when there is one ([[cli.ArgId]]); `.None` covers `--help=true`
/// and `--version=false`, which name no field. `suggestion` is the closest option or
/// subcommand name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// A token that starts with `-` and names no option of the command.
    UnknownFlag {
        cmd: CmdId,
        flag: Str,
        suggestion: Option<Str>,
        pass_through_tip: bool,
    },
    /// A word in a subcommand's place that names no subcommand.
    UnknownSubcommand {
        cmd: CmdId,
        name: Str,
        suggestion: Option<Str>,
    },
    /// A positional operand the command has no room for.
    UnexpectedArgument { cmd: CmdId, token: Str },
    /// `--flag=value` on a flag that takes no value.
    UnexpectedValue {
        cmd: CmdId,
        arg: Option<ArgId>,
        flag: Str,
        value: Str,
    },
    /// An option left at the end of the line with too few values. `arg` is `.None` for a
    /// built-in spelling the arena does not declare (`--completions`), where `flag` is the name.
    MissingValue {
        cmd: CmdId,
        arg: Option<ArgId>,
        flag: Str,
        need: u8,
        got: u8,
    },
    /// A value the argument's type refused; `detail` is the domain diagnostic when it has one
    /// (`"unknown encoding 'x'"`), and `expected` is what the type wanted otherwise.
    InvalidValue {
        cmd: CmdId,
        arg: ArgId,
        flag: Str,
        raw: Str,
        expected: Str,
        detail: Str,
    },
    /// A single-value option given twice without `last_wins`.
    Duplicate { cmd: CmdId, arg: ArgId, flag: Str },
    /// Required arguments that were never given.
    MissingRequired { cmd: CmdId, args: Vec<ArgId> },
    /// A command with subcommands that was given none.
    MissingSubcommand(CmdId),
    /// Two arguments a `conflicts:` relation keeps apart, both as the user spelled them.
    Conflict {
        cmd: CmdId,
        first: ArgId,
        first_flag: Str,
        second: ArgId,
        second_flag: Str,
    },
    /// An argument hit without a sibling its `require:` relation demands.
    MissingDependency {
        cmd: CmdId,
        arg: ArgId,
        flag: Str,
        required: ArgId,
    },
    /// A refusal a `decode` (or the program) worded itself.
    Custom { cmd: CmdId, message: Str },
}
rt::shown_piece!(ParseError);
impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::UnknownFlag {
                cmd: v0,
                flag: v1,
                suggestion: v2,
                pass_through_tip: v3,
            } => write!(
                f,
                "ParseError.UnknownFlag {{ cmd: {}, flag: {}, suggestion: {}, pass_through_tip: {} }}",
                v0,
                v1,
                rt::Shown(v2),
                v3
            ),
            ParseError::UnknownSubcommand {
                cmd: v0,
                name: v1,
                suggestion: v2,
            } => write!(
                f,
                "ParseError.UnknownSubcommand {{ cmd: {}, name: {}, suggestion: {} }}",
                v0,
                v1,
                rt::Shown(v2)
            ),
            ParseError::UnexpectedArgument { cmd: v0, token: v1 } => write!(
                f,
                "ParseError.UnexpectedArgument {{ cmd: {}, token: {} }}",
                v0, v1
            ),
            ParseError::UnexpectedValue {
                cmd: v0,
                arg: v1,
                flag: v2,
                value: v3,
            } => write!(
                f,
                "ParseError.UnexpectedValue {{ cmd: {}, arg: {}, flag: {}, value: {} }}",
                v0,
                rt::Shown(v1),
                v2,
                v3
            ),
            ParseError::MissingValue {
                cmd: v0,
                arg: v1,
                flag: v2,
                need: v3,
                got: v4,
            } => write!(
                f,
                "ParseError.MissingValue {{ cmd: {}, arg: {}, flag: {}, need: {}, got: {} }}",
                v0,
                rt::Shown(v1),
                v2,
                v3,
                v4
            ),
            ParseError::InvalidValue {
                cmd: v0,
                arg: v1,
                flag: v2,
                raw: v3,
                expected: v4,
                detail: v5,
            } => write!(
                f,
                "ParseError.InvalidValue {{ cmd: {}, arg: {}, flag: {}, raw: {}, expected: {}, detail: {} }}",
                v0, v1, v2, v3, v4, v5
            ),
            ParseError::Duplicate {
                cmd: v0,
                arg: v1,
                flag: v2,
            } => write!(
                f,
                "ParseError.Duplicate {{ cmd: {}, arg: {}, flag: {} }}",
                v0, v1, v2
            ),
            ParseError::MissingRequired { cmd: v0, args: v1 } => write!(
                f,
                "ParseError.MissingRequired {{ cmd: {}, args: {} }}",
                v0,
                rt::Shown(v1)
            ),
            ParseError::MissingSubcommand(v0) => {
                write!(f, "ParseError.MissingSubcommand {{ cmd: {} }}", v0)
            }
            ParseError::Conflict {
                cmd: v0,
                first: v1,
                first_flag: v2,
                second: v3,
                second_flag: v4,
            } => write!(
                f,
                "ParseError.Conflict {{ cmd: {}, first: {}, first_flag: {}, second: {}, second_flag: {} }}",
                v0, v1, v2, v3, v4
            ),
            ParseError::MissingDependency {
                cmd: v0,
                arg: v1,
                flag: v2,
                required: v3,
            } => write!(
                f,
                "ParseError.MissingDependency {{ cmd: {}, arg: {}, flag: {}, required: {} }}",
                v0, v1, v2, v3
            ),
            ParseError::Custom {
                cmd: v0,
                message: v1,
            } => write!(f, "ParseError.Custom {{ cmd: {}, message: {} }}", v0, v1),
        }
    }
}

/// How a usage error is written: clap's block, ripgrep's one line, or one JSON object for a
/// `--json` CLI. All three read the same [[cli.ParseError]], so a program that answers both
/// people and machines cannot word the same miss two ways.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorStyle {
    /// clap 4's block: `error: ..`, an indented `  tip: ..`, `Usage: ..`, then the `--help`
    /// hint, ending with one newline.
    Clap,
    /// One line for a POSIX filter: `<prefix>: unrecognized flag '--foo'`. An empty `prefix`
    /// writes the message alone, for a caller already inside its own prefix.
    Compact(Str),
    /// One JSON object on one line, every string escaped by `std.json`.
    Json,
}
rt::shown_piece!(ErrorStyle);
impl std::fmt::Display for ErrorStyle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErrorStyle::Clap => f.write_str("ErrorStyle.Clap"),
            ErrorStyle::Compact(v0) => write!(f, "ErrorStyle.Compact {{ prefix: {} }}", v0),
            ErrorStyle::Json => f.write_str("ErrorStyle.Json"),
        }
    }
}

impl ParseError {
    /// The command `err` happened in.
    pub fn cmd(&self) -> CmdId {
        match self {
            ParseError::UnknownFlag { cmd, .. } => *cmd,
            ParseError::UnknownSubcommand { cmd, .. } => *cmd,
            ParseError::UnexpectedArgument { cmd, .. } => *cmd,
            ParseError::UnexpectedValue { cmd, .. } => *cmd,
            ParseError::MissingValue { cmd, .. } => *cmd,
            ParseError::InvalidValue { cmd, .. } => *cmd,
            ParseError::Duplicate { cmd, .. } => *cmd,
            ParseError::MissingRequired { cmd, .. } => *cmd,
            ParseError::MissingSubcommand(cmd) => *cmd,
            ParseError::Conflict { cmd, .. } => *cmd,
            ParseError::MissingDependency { cmd, .. } => *cmd,
            ParseError::Custom { cmd, .. } => *cmd,
        }
    }
}

/// The longest name the distance ranks in full; a longer flag name or subcommand
/// gets no suggestion, because a slip in it is not a typo worth guessing at. Every distance
/// row is `MAX_SUGGEST_LEN + 1` entries wide.
pub(crate) const MAX_SUGGEST_LEN: u64 = 64;

/// The edit budget for a query of `name`'s length (the bare name, without its dashes): none at
/// all up to two bytes, two edits up to six, and three beyond, so `--x` never suggests a
/// neighbour it merely shares a letter with.
pub(crate) fn suggest_cap(name: &str) -> u64 {
    let n: u64 = name.len() as u64;
    if n <= 2 {
        0
    } else if n <= 6 {
        2
    } else {
        3
    }
}

/// Insert, delete, substitute and adjacent-transposition distance between `a` and `b`, or
/// `.None` when it is above `cap` (or either name is longer than `MAX_SUGGEST_LEN`).
///
/// [[std.text.damerau_levenshtein]] is the one distance in the tree; the compiler's own
/// did-you-mean line reads it too, so a suggestion ranks the same wherever it is printed.
pub(crate) fn suggest_distance(a: &str, b: &str, cap: u64) -> Option<u64> {
    if a.len() as u64 > MAX_SUGGEST_LEN || b.len() as u64 > MAX_SUGGEST_LEN {
        return None;
    }
    rt::text::damerau_levenshtein(a, b, cap)
}

/// The best typo candidate seen so far: the closest name within the budget for `query`'s
/// length, a strictly smaller distance replacing an earlier one, so ties (and equal names seen
/// twice) keep declaration order.
#[derive(Clone, Debug)]
pub(crate) struct Suggest {
    pub(crate) query: Str,
    pub(crate) cap: u64,
    pub(crate) best: u64,
    pub(crate) name: Option<Str>,
    pub(crate) allow_exact: bool,
}

impl Suggest {
    /// A search for a name like `query`.
    pub(crate) fn new(query: &str, allow_exact: bool) -> Suggest {
        let cap: u64 = suggest_cap(query);
        Suggest {
            query: rt::owned(&query),
            cap,
            best: cap + 1,
            name: None,
            allow_exact,
        }
    }
}

impl Suggest {
    /// Offers `cand` as the answer when it is spelled like the query. An empty name and an
    /// exact-token alias (`+i`, `-safe`) are never suggested; the query itself is offered only when
    /// `allow_exact` is set (e.g. wrong dash count on an unknown flag). Calls `accepted` only when
    /// the candidate would strictly improve the best match.
    pub(crate) fn offer(&mut self, cand: &str, accepted: impl FnOnce() -> bool) {
        if cand.is_empty() || is_exact_alias(cand) {
            return;
        }
        if !self.allow_exact && *cand == self.query {
            return;
        }
        if let Some(d) = suggest_distance(cand, &self.query, self.cap)
            && d < self.best
            && accepted()
        {
            self.best = d;
            self.name = Some(rt::owned(&cand));
        }
    }
}

impl Suggest {
    pub(crate) fn offer_negation(&mut self, s: &Spec, path: &Vec<u64>, ai: u64, name: &str) {
        if name.is_empty() || is_exact_alias(name) || name.starts_with("no-") {
            return;
        }
        self.offer(&rt::text(&[&"no-", &name]), || {
            arg_owns_negate(s, path, ai, &rt::text(&[&"--no-", &name]))
        });
    }
}

impl Suggest {
    /// The suggestion the search settled on, if any.
    pub(crate) fn answer(&self) -> Option<Str> {
        self.name.clone()
    }
}

/// The closest visible reachable long spelling, including bare aliases, their negations, and
/// active built-in `--help`, `--help-all`, and `--version` flags.
/// `allow_exact` offers the query itself when only its dashes were wrong.
pub(crate) fn suggest_long_in(s: &Spec, cmd: CmdId, name: &str, allow_exact: bool) -> Option<Str> {
    if name.is_empty() || name.len() as u64 > MAX_SUGGEST_LEN {
        return None;
    }
    let mut near = Suggest::new(name, allow_exact);
    if !allow_exact && near.cap == 0 {
        return None;
    }
    let target = cmd.id as u64;
    let path = cmd_path_ids(s, target);
    let mut scoped: Set<u64> = rt::Set::new();
    for &scope in cmd_option_scopes(s, target).iter() {
        if !default_hidden(s, scope) {
            let _ = scoped.insert(scope);
        }
    }
    for i in 0..s.args.len() as u64 {
        if s.args[i as usize].hidden || !scoped.contains(&s.args[i as usize].cmd) {
            continue;
        }
        for neg in s.args[i as usize].opts.negate.iter() {
            if neg.starts_with("--") {
                near.offer(&Str::from(&neg[2..]), || arg_owns_negate(s, &path, i, neg));
            }
        }
        match &s.args[i as usize].form {
            ArgForm::Positional => {}
            ArgForm::Option { long, aliases, .. } | ArgForm::Flag { long, aliases, .. } => {
                near.offer(long, || {
                    arg_owns_positive(s, &path, i, &rt::text(&[&"--", &long]))
                });
                for alias in aliases.iter() {
                    near.offer(alias, || {
                        arg_owns_positive(s, &path, i, &rt::text(&[&"--", &alias]))
                    });
                }
                if arg_negatable(&s.args[i as usize]) {
                    near.offer_negation(s, &path, i, long);
                    for alias in aliases.iter() {
                        near.offer_negation(s, &path, i, alias);
                    }
                }
            }
        }
    }
    // Offer built-ins after declared args so user spellings win distance ties; argv_token mirrors
    // the scanner's exact version, shadowing, and exact-alias rules.
    for &builtin in ["help", "help-all", "version"].iter() {
        near.offer(builtin, || {
            let tok = rt::text(&[&"--", &builtin]);
            matches!(
                argv_token(s, &path, tok.as_bytes(), true, true, &tok),
                ArgvToken::Builtin(_)
            )
        });
    }
    match near.answer() {
        Some(hit) => Some(rt::text(&[&"--", &hit])),
        None => None,
    }
}

/// The closest visible subcommand name of `cmd` (or one of its aliases) to `name`; default
/// actions, hidden subcommands, and children of a hidden default action are never suggested.
pub(crate) fn suggest_subcommand(s: &Spec, cmd: CmdId, name: &str) -> Option<Str> {
    if name.is_empty() || name.len() as u64 > MAX_SUGGEST_LEN {
        return None;
    }
    let mut near: Suggest = Suggest::new(name, false);
    if near.cap == 0 {
        return None;
    }
    let target: u64 = cmd.id as u64;
    if default_hidden(s, target) {
        return None;
    }
    for i in 1..s.cmds.len() as u64 {
        if s.cmds[i as usize].parent != target
            || s.cmds[i as usize].is_default
            || s.cmds[i as usize].hidden
        {
            continue;
        }
        near.offer(&s.cmds[i as usize].name, || true);
        for alias in s.cmds[i as usize].aliases.iter() {
            near.offer(alias, || true);
        }
    }
    Suggest::answer(&near)
}

/// `flag` without its leading dashes: `"--max-count"` is `"max-count"` and `"-v"` is `"v"`.
pub(crate) fn bare_name(flag: &str) -> Str {
    let n: u64 = flag.len() as u64;
    let mut i: u64 = 0;
    while i < n && flag.as_bytes()[i as usize] == b'-' {
        i += 1;
    }
    Str::from(&flag[i as usize..n as usize])
}

/// Whether `--` would turn a hyphen-leading token into an operand here: the command, or any
/// default action in its `default_child` chain, has a positional to take it.
pub(crate) fn has_operands(s: &Spec, cmd: CmdId) -> bool {
    for &scope in cmd_default_chain(s, cmd.id as u64).iter() {
        if !positionals(s, scope).is_empty() {
            return true;
        }
    }
    false
}

/// The error for `flag` (`--name` or `-s`), a token that names no option of `cmd`: the exact
/// spelling, the closest option name, and whether `--` would have made it an operand.
pub(crate) fn unknown_flag_error(s: &Spec, cmd: CmdId, flag: &str) -> ParseError {
    let bare: Str = bare_name(flag);
    ParseError::UnknownFlag {
        cmd,
        flag: rt::owned(&flag),
        suggestion: suggest_long_in(s, cmd, &bare, *flag != rt::text(&[&"--", &bare])),
        pass_through_tip: has_operands(s, cmd),
    }
}

/// The error for `name`, a word in a subcommand's place that names no subcommand of `cmd`.
pub(crate) fn unknown_subcommand_error(s: &Spec, cmd: CmdId, name: &str) -> ParseError {
    ParseError::UnknownSubcommand {
        cmd,
        name: rt::owned(&name),
        suggestion: suggest_subcommand(s, cmd, name),
    }
}

/// `err` as clap 4 words it: the sentence, then an indented `tip:` when a name was close or a
/// `--` would have helped.
pub(crate) fn head_clap(err: &ParseError, s: &Spec) -> Str {
    match err {
        ParseError::UnknownFlag {
            flag,
            suggestion,
            pass_through_tip,
            ..
        } => {
            let mut out: Str = rt::text(&[&"unexpected argument '", &flag, &"' found"]);
            if let Some(value) = suggestion {
                out.push_str(&rt::text(&[
                    &"\n\n  tip: a similar argument exists: '",
                    &value,
                    &"'",
                ]));
            } else if *pass_through_tip {
                out.push_str(&rt::text(&[
                    &"\n\n  tip: to pass '",
                    &flag,
                    &"' as a value, use '-- ",
                    &flag,
                    &"'",
                ]));
            }
            out
        }
        ParseError::UnknownSubcommand {
            name, suggestion, ..
        } => {
            let mut out: Str = rt::text(&[&"unrecognized subcommand '", &name, &"'"]);
            if let Some(value) = suggestion {
                out.push_str(&rt::text(&[
                    &"\n\n  tip: a similar subcommand exists: '",
                    &value,
                    &"'",
                ]));
            }
            out
        }
        ParseError::UnexpectedArgument { token, .. } => {
            rt::text(&[&"unexpected argument '", &token, &"' found"])
        }
        ParseError::UnexpectedValue { flag, value, .. } => rt::text(&[
            &"unexpected value '",
            &value,
            &"' for '",
            &flag,
            &"' found; no more were expected",
        ]),
        ParseError::MissingValue {
            arg,
            flag,
            need,
            got,
            ..
        } => {
            let shown: Str = match *arg {
                Some(a) => display(&s.args[a.id as u64 as usize]),
                None => rt::owned(&flag),
            };
            if *need <= 1 {
                rt::text(&[
                    &"a value is required for '",
                    &shown,
                    &"' but none was supplied",
                ])
            } else {
                let mut out: Str =
                    rt::text(&[&need, &" values are required for '", &shown, &"' but "]);
                if *got == 0 {
                    out.push_str("none were supplied");
                } else if *got == 1 {
                    out.push_str("only 1 was supplied");
                } else {
                    out.push_str(&rt::text(&[&"only ", &got, &" were supplied"]));
                }
                out
            }
        }
        ParseError::InvalidValue {
            arg,
            raw,
            expected,
            detail,
            ..
        } => {
            let shown: Str = display(&s.args[arg.id as u64 as usize]);
            let why: Str = if !detail.is_empty() {
                rt::owned(&detail)
            } else {
                rt::text(&[&"expected ", &expected])
            };
            rt::text(&[&"invalid value '", &raw, &"' for '", &shown, &"': ", &why])
        }
        ParseError::Duplicate { arg, .. } => rt::text(&[
            &"the argument '",
            &display(&s.args[arg.id as u64 as usize]),
            &"' cannot be used multiple times",
        ]),
        ParseError::MissingRequired { cmd, args } => {
            let path: Vec<u64> = cmd_path_ids(s, visible_cmd(s, cmd.id as u64));
            let mut out: Str = Str::lit("the following required arguments were not provided:");
            for &a in args.iter() {
                out.push_str(&rt::text(&[&"\n  ", &required_arg_display(s, &path, a)]));
            }
            out
        }
        ParseError::MissingSubcommand(cmd) => rt::text(&[
            &"'",
            &cmd_path(s, cmd.id as u64),
            &"' requires a subcommand but one was not provided",
        ]),
        ParseError::Conflict { first, second, .. } => rt::text(&[
            &"the argument '",
            &display(&s.args[first.id as u64 as usize]),
            &"' cannot be used with '",
            &display(&s.args[second.id as u64 as usize]),
            &"'",
        ]),
        ParseError::MissingDependency { arg, required, .. } => rt::text(&[
            &"the argument '",
            &display(&s.args[arg.id as u64 as usize]),
            &"' requires '",
            &display(&s.args[required.id as u64 as usize]),
            &"'",
        ]),
        ParseError::Custom { message, .. } => rt::owned(&message),
    }
}

/// `"<prefix>: "`, or nothing when the caller keeps an empty prefix.
pub(crate) fn compact_open(prefix: &str) -> Str {
    if prefix.is_empty() {
        Str::new()
    } else {
        rt::text(&[&prefix, &": "])
    }
}

/// `err` as one POSIX filter line: `<prefix>: unrecognized flag '--foo'`, with a suggestion
/// in parentheses when one is close.
pub(crate) fn head_compact(err: &ParseError, s: &Spec, prefix: &str) -> Str {
    let open: Str = compact_open(prefix);
    match err {
        ParseError::UnknownFlag {
            flag, suggestion, ..
        } => {
            let mut out: Str = rt::text(&[&open, &"unrecognized flag '", &flag, &"'"]);
            if let Some(value) = suggestion {
                out.push_str(&rt::text(&[&" (did you mean '", &value, &"'?)"]));
            }
            out
        }
        ParseError::UnknownSubcommand {
            name, suggestion, ..
        } => {
            let mut out: Str = rt::text(&[&open, &"unrecognized subcommand '", &name, &"'"]);
            if let Some(value) = suggestion {
                out.push_str(&rt::text(&[&" (did you mean '", &value, &"'?)"]));
            }
            out
        }
        ParseError::UnexpectedArgument { token, .. } => {
            rt::text(&[&open, &"unexpected argument '", &token, &"'"])
        }
        ParseError::UnexpectedValue { flag, .. } => {
            rt::text(&[&open, &"flag '", &flag, &"' takes no value"])
        }
        ParseError::MissingValue {
            flag, need, got, ..
        } => {
            if *need <= 1 {
                rt::text(&[&open, &"flag '", &flag, &"' requires a value"])
            } else {
                rt::text(&[
                    &open,
                    &"flag '",
                    &flag,
                    &"' requires ",
                    &need,
                    &" values, got ",
                    &got,
                ])
            }
        }
        ParseError::InvalidValue {
            flag,
            expected,
            detail,
            ..
        } => {
            let why: Str = if !detail.is_empty() {
                rt::owned(&detail)
            } else {
                rt::owned(&expected)
            };
            rt::text(&[&open, &"error parsing flag ", &flag, &": ", &why])
        }
        ParseError::Duplicate { flag, .. } => {
            rt::text(&[&open, &"flag '", &flag, &"' given more than once"])
        }
        ParseError::MissingRequired { cmd, args } => {
            let path: Vec<u64> = cmd_path_ids(s, visible_cmd(s, cmd.id as u64));
            let mut out: Str = rt::text(&[&open, &"missing required arguments"]);
            if !args.is_empty() {
                out.push_str(": ");
                let mut k: u64 = 0;
                for &a in args.iter() {
                    if k > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(&required_arg_display(s, &path, a));
                    k += 1;
                }
            }
            out
        }
        ParseError::MissingSubcommand(..) => rt::text(&[&open, &"a subcommand is required"]),
        ParseError::Conflict {
            first_flag,
            second_flag,
            ..
        } => rt::text(&[
            &open,
            &"flag '",
            &first_flag,
            &"' cannot be used with '",
            &second_flag,
            &"'",
        ]),
        ParseError::MissingDependency { flag, required, .. } => rt::text(&[
            &open,
            &"flag '",
            &flag,
            &"' requires '",
            &display(&s.args[required.id as u64 as usize]),
            &"'",
        ]),
        ParseError::Custom { message, .. } => rt::text(&[&open, &message]),
    }
}

/// Appends the `{"kind":<name>` first member of an error object whose `{` is already written.
pub(crate) fn json_kind(out: &mut Str, name: &str) {
    out.push_str(&rt::json::encode(&Str::lit("kind")));
    out.push_str(":");
    out.push_str(&rt::json::encode(name));
}

/// Appends `,"key":<json string>` to `out`.
pub(crate) fn json_s(out: &mut Str, key: &str, value: &str) {
    out.push_str(",");
    out.push_str(&rt::json::encode(key));
    out.push_str(":");
    out.push_str(&rt::json::encode(value));
}

/// Appends `,"key":<json string>` only when `value` is set, so an absent suggestion is an
/// absent key rather than `null`.
pub(crate) fn json_opt(out: &mut Str, key: &str, value: &Option<Str>) {
    if let Some(text) = value {
        json_s(out, key, text);
    }
}

/// Appends `,"key":<decimal>` to `out`.
pub(crate) fn json_n(out: &mut Str, key: &str, value: u64) {
    out.push_str(",");
    out.push_str(&rt::json::encode(key));
    out.push_str(":");
    rt::text::push_u64(out, value);
}

/// Effective positive spelling of required `arg` on `path`, falling back to its declared
/// `display` when every positive spelling is shadowed.
pub(crate) fn required_arg_display(s: &Spec, path: &Vec<u64>, arg: ArgId) -> Str {
    let ai: u64 = arg.id as u64;
    effective_positive_display(s, path, ai).unwrap_or_else(|| display(&s.args[ai as usize]))
}

/// Appends `,"args":[<json strings>]` for each display form in `args`.
pub(crate) fn json_args(out: &mut Str, s: &Spec, cmd: CmdId, args: &Vec<ArgId>) {
    let path: Vec<u64> = cmd_path_ids(s, visible_cmd(s, cmd.id as u64));
    out.push_str(",");
    out.push_str(&rt::json::encode(&Str::lit("args")));
    out.push_str(":[");
    let mut k: u64 = 0;
    for &a in args.iter() {
        if k > 0 {
            out.push_str(",");
        }
        out.push_str(&rt::json::encode(&required_arg_display(s, &path, a)));
        k += 1;
    }
    out.push_str("]");
}

/// `err` as one JSON object: `kind` names the variant, `cmd` is the command path, and the rest
/// are the variant's facts. Every string is escaped by `std.json`, so a value or message holding
/// a quote, a backslash or a control byte cannot break the line.
pub(crate) fn head_json(err: &ParseError, s: &Spec) -> Str {
    let mut out: Str = Str::lit("{");
    match err {
        ParseError::UnknownFlag {
            cmd,
            flag,
            suggestion,
            ..
        } => {
            json_kind(&mut out, "unknown_flag");
            json_s(&mut out, "cmd", &cmd_path(s, cmd.id as u64));
            json_s(&mut out, "flag", flag);
            json_opt(&mut out, "suggestion", suggestion);
        }
        ParseError::UnknownSubcommand {
            cmd,
            name,
            suggestion,
        } => {
            json_kind(&mut out, "unknown_subcommand");
            json_s(&mut out, "cmd", &cmd_path(s, cmd.id as u64));
            json_s(&mut out, "name", name);
            json_opt(&mut out, "suggestion", suggestion);
        }
        ParseError::UnexpectedArgument { cmd, token } => {
            json_kind(&mut out, "unexpected_argument");
            json_s(&mut out, "cmd", &cmd_path(s, cmd.id as u64));
            json_s(&mut out, "token", token);
        }
        ParseError::UnexpectedValue {
            cmd, flag, value, ..
        } => {
            json_kind(&mut out, "unexpected_value");
            json_s(&mut out, "cmd", &cmd_path(s, cmd.id as u64));
            json_s(&mut out, "flag", flag);
            json_s(&mut out, "value", value);
        }
        ParseError::MissingValue {
            cmd,
            arg,
            flag,
            need,
            got,
        } => {
            json_kind(&mut out, "missing_value");
            json_s(&mut out, "cmd", &cmd_path(s, cmd.id as u64));
            json_s(&mut out, "flag", flag);
            match *arg {
                Some(a) => json_s(&mut out, "display", &display(&s.args[a.id as u64 as usize])),
                None => json_s(&mut out, "display", flag),
            }
            json_n(&mut out, "need", *need as u64);
            json_n(&mut out, "got", *got as u64);
        }
        ParseError::InvalidValue {
            cmd,
            arg,
            flag,
            raw,
            expected,
            detail,
        } => {
            json_kind(&mut out, "invalid_value");
            json_s(&mut out, "cmd", &cmd_path(s, cmd.id as u64));
            json_s(&mut out, "flag", flag);
            json_s(
                &mut out,
                "display",
                &display(&s.args[arg.id as u64 as usize]),
            );
            json_s(&mut out, "value", raw);
            json_s(&mut out, "expected", expected);
            json_s(&mut out, "detail", detail);
        }
        ParseError::Duplicate { cmd, arg, flag } => {
            json_kind(&mut out, "duplicate");
            json_s(&mut out, "cmd", &cmd_path(s, cmd.id as u64));
            json_s(&mut out, "flag", flag);
            json_s(
                &mut out,
                "display",
                &display(&s.args[arg.id as u64 as usize]),
            );
        }
        ParseError::MissingRequired { cmd, args } => {
            json_kind(&mut out, "missing_required");
            json_s(&mut out, "cmd", &cmd_path(s, cmd.id as u64));
            json_args(&mut out, s, *cmd, args);
        }
        ParseError::MissingSubcommand(cmd) => {
            json_kind(&mut out, "missing_subcommand");
            json_s(&mut out, "cmd", &cmd_path(s, cmd.id as u64));
        }
        ParseError::Conflict {
            cmd,
            first_flag,
            second_flag,
            ..
        } => {
            json_kind(&mut out, "conflict");
            json_s(&mut out, "cmd", &cmd_path(s, cmd.id as u64));
            json_s(&mut out, "first", first_flag);
            json_s(&mut out, "second", second_flag);
        }
        ParseError::MissingDependency {
            cmd,
            flag,
            required,
            ..
        } => {
            json_kind(&mut out, "missing_dependency");
            json_s(&mut out, "cmd", &cmd_path(s, cmd.id as u64));
            json_s(&mut out, "flag", flag);
            json_s(
                &mut out,
                "required",
                &display(&s.args[required.id as u64 as usize]),
            );
        }
        ParseError::Custom { cmd, message } => {
            json_kind(&mut out, "custom");
            json_s(&mut out, "cmd", &cmd_path(s, cmd.id as u64));
            json_s(&mut out, "message", message);
        }
    }
    out.push_str("}");
    out
}

/// The complete diagnostic `err` prints to standard error, ending in one newline: clap's block
/// with the `Usage:` line and `--help` hint, or the single compact line, or the single JSON
/// line.
pub fn render_error(s: &Spec, err: &ParseError, style: &ErrorStyle) -> Str {
    let cmd: CmdId = err.cmd();
    match style {
        ErrorStyle::Clap => {
            let mut out: Str = Str::lit("error: ");
            out.push_str(&head_clap(err, s));
            out.push_str("\n\n");
            out.push_str(&usage(s, cmd));
            let hint: Str = help_hint_for(s, cmd.id as u64);
            if !hint.is_empty() {
                out.push_str(&rt::text(&[
                    &"\n\nFor more information, try '",
                    &hint,
                    &"'.\n",
                ]));
            } else {
                out.push_str("\n");
            }
            out
        }
        ErrorStyle::Compact(prefix) => {
            let mut out: Str = head_compact(err, s, prefix);
            out.push_str("\n");
            out
        }
        ErrorStyle::Json => {
            let mut out: Str = head_json(err, s);
            out.push_str("\n");
            out
        }
    }
}
