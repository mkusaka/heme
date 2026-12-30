//! `std/cli/spec.blood`.
use crate::*;

/// One command: its name, its line in its parent's help, its parent (itself for the root), and
/// whether it is `parent`'s unnamed default action (`root: true` on an enum variant).
#[derive(Clone, Debug)]
pub struct Cmd {
    pub name: Str,
    pub(crate) help: Str,
    pub(crate) parent: u64,
    pub(crate) is_default: bool,
    pub(crate) aliases: Vec<Str>,
    /// Omitted from `-h`, `--help`, offered shell completions, and typo suggestions (still
    /// recognized when typed); shown by `--help-all` and `man` (`@cli.Command(hidden: true)`).
    pub hidden: bool,
}

/// Normalized runtime form of an argument on a command: positional, value-taking named option,
/// or named flag/count. Illegal combinations from the attribute layer cannot reach parsing.
#[derive(Clone, Debug)]
pub(crate) enum ArgForm {
    Positional,
    Option {
        short: Option<Str>,
        long: Str,
        last_wins: bool,
        arity: u8,
        aliases: Vec<Str>,
    },
    Flag {
        short: Option<Str>,
        long: Str,
        negatable: bool,
        aliases: Vec<Str>,
        count: bool,
    },
}

/// One argument of command `cmd`, read into the field `field`; `default` is the text read
/// when none was given, `form` says how argv names and consumes it, and `opts` carries the v2
/// keys that do not change how it is spelled.
#[derive(Clone, Debug)]
pub struct Arg {
    pub(crate) cmd: u64,
    pub field: Str,
    pub(crate) kind: Kind,
    pub(crate) help: Str,
    pub(crate) default: Option<Str>,
    pub(crate) form: ArgForm,
    pub(crate) value_name: Str,
    pub(crate) opts: ArgOptions,
    /// Section heading this argument is listed under (`""` = `Arguments` / `Options`).
    pub(crate) section: Str,
    /// Omitted from `-h`, `--help`, offered shell completions, and typo suggestions (still
    /// recognized when typed); shown by `--help-all` and `man`.
    pub(crate) hidden: bool,
    /// Whether `-h` lists this argument at all (`false` defers its row to `--help`).
    pub(crate) short_help: bool,
    /// What a shell should offer as this argument's value: `""` (the `Value` type's
    /// `choices()`), `"files"`, `"dirs"`, `"none"`, or space-separated words.
    pub(crate) complete: Str,
    /// The spellings the value type accepts (`Value.choices()`), listed by help and completions.
    pub(crate) choices: Vec<Str>,
}

/// Every command and argument of a program, the root first. Help, usage, errors and parsing
/// all read this one value.
#[derive(Clone, Debug)]
pub struct Spec {
    pub cmds: Vec<Cmd>,
    pub args: Vec<Arg>,
    pub version: Str,
    pub(crate) after_help: Str,
    /// Usage lines printed verbatim under `Usage:`; empty renders the computed line.
    pub usage_lines: Vec<Str>,
    /// The column help wraps at, in terminal cells (`0` leaves every line unwrapped).
    pub wrap: u64,
    /// How [[cli.render_error]] words a refused command line.
    pub error_style: ErrorStyle,
}

/// One occurrence given on the command line: the argument's id ([[cli.Spec.field]] names its
/// field), its first value text (`None` for a bare flag), the exact spelling the user typed,
/// whether a positional appeared after `--`, any additional tokens consumed by a multi-arity
/// option (`arity > 1`), and whether it resets the field to its declared initializer (`--no-<option>`).
#[derive(Clone, Debug)]
pub struct Hit {
    pub arg: ArgId,
    pub text: Option<Str>,
    pub(crate) shown: Str,
    pub after_double_dash: bool,
    pub(crate) extra: Vec<Str>,
    pub(crate) reset: bool,
    pub arg_no: u64,
    pub(crate) raw: Option<Bytes>,
    pub(crate) raw_extra: Vec<Bytes>,
}

impl Hit {
    /// The first value as a lossless [[std.path.OsPath]]: raw OS bytes from [[cli.matches_bytes]]
    /// when present, else the UTF-8 text, or an empty path for a bare flag.
    pub fn os_path(&self) -> OsPath {
        match &self.raw {
            Some(b) => rt::OsPath::from_bytes(b),
            None => match &self.text {
                Some(t) => rt::OsPath::from_str(t),
                None => rt::OsPath::new(),
            },
        }
    }
}

/// One unit of argv order per argument: `start[a]..start[a + 1]` indexes `order`, whose values
/// are hit positions. Built once in `O(|hits| + |args|)` so every `cli.texts`/`cli.internal.groups`/`cli.internal.pairs`
/// read is `O(|hits for that argument|)` instead of scanning every hit.
#[derive(Clone, Debug)]
pub(crate) struct HitIndex {
    pub(crate) start: Vec<u64>,
    pub(crate) order: Vec<u64>,
}

/// One environment fallback sampled at a process entry point: the variable it came from and
/// its value. `decode` reads these instead of the environment, so it stays pure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvVal {
    pub name: Str,
    pub value: Str,
}
rt::shown_piece!(EnvVal);
impl std::fmt::Display for EnvVal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "EnvVal {{ name: {}, value: {} }}", self.name, self.value)
    }
}

/// What `matches` found: every occurrence given, the commands entered (the root first), the
/// per-argument hit index, and the environment fallbacks the entry point sampled. Matching
/// transfers the spec here; pass `spec.clone()` to reuse it or to match against a `const`.
#[derive(Clone, Debug)]
pub struct Matches {
    pub spec: Spec,
    pub hits: Vec<Hit>,
    pub(crate) path: Vec<u64>,
    pub(crate) index: HitIndex,
    pub env_vals: Vec<EnvVal>,
}

/// Whether an option lookup matches `--long` names or `-s` short names.
#[derive(Clone, Copy, Debug)]
pub(crate) enum OptKind {
    Long,
    Short,
}

/// One help row: the left column, and the text after it.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub(crate) left: Str,
    pub(crate) text: Str,
}

pub(crate) fn takes_value(k: Kind) -> bool {
    !(matches!(k, Kind::Flag) || matches!(k, Kind::Toggle))
}

pub(crate) fn at_most_once(k: Kind) -> bool {
    matches!(k, Kind::One) || matches!(k, Kind::Maybe)
}

pub(crate) fn repeats(k: Kind) -> bool {
    matches!(k, Kind::Many)
}

pub(crate) fn required(a: &Arg) -> bool {
    a.kind == Kind::One && (arg_arity(a) > 1 || !a.default.is_some())
}

pub(crate) fn arg_last_wins(a: &Arg) -> bool {
    matches!(
        a.form,
        ArgForm::Option {
            last_wins: true,
            ..
        }
    )
}

pub(crate) fn arg_negatable(a: &Arg) -> bool {
    matches!(
        a.form,
        ArgForm::Flag {
            negatable: true,
            ..
        }
    )
}

pub(crate) fn arg_is_count(a: &Arg) -> bool {
    matches!(a.form, ArgForm::Flag { count: true, .. })
}

pub(crate) fn arg_negates_as_reset(a: &Arg) -> bool {
    takes_value(a.kind) || arg_is_count(a)
}

/// Text recorded on a negation hit: `.None` for value-taking options (which reset without a flag
/// value) and `.Some("false")` for flags, including count flags so callers outside `std` reading
/// only public `Hit` fields can tell a negated count hit apart from a positive `.None` hit.
pub(crate) fn negation_text(a: &Arg) -> Option<Str> {
    if takes_value(a.kind) {
        None
    } else {
        Some(Str::lit("false"))
    }
}

/// A spec with only the root command, `name`, whose help starts with `help` (empty for none).
pub fn root(name: Str, help: Str) -> Spec {
    Spec {
        cmds: vec![Cmd {
            name,
            help,
            parent: 0,
            is_default: false,
            aliases: Vec::new(),
            hidden: false,
        }],
        args: Vec::new(),
        version: Str::new(),
        after_help: Str::new(),
        usage_lines: Vec::new(),
        wrap: 100,
        error_style: ErrorStyle::Clap,
    }
}

/// Attaches `version` to `s`, enabling `-V` / `--version` short-circuit (`code` 0) before
/// required-argument checks (matching `-h` / `--help`). An empty `version` leaves it disabled.
pub fn with_version(mut s: Spec, version: &str) -> Spec {
    s.version = rt::owned(&version);
    s
}

/// Appends `text` after the sections of the root command's `--help` output (separated by a blank
/// line, ending with a newline). An empty `text` leaves `--help` unchanged.
pub fn with_after_help(mut s: Spec, text: &str) -> Spec {
    s.after_help = rt::owned(&text);
    s
}

/// Prints `lines` verbatim under the root command's `Usage:`, one per line (empty restores the
/// computed line), so a program with several real spellings (`app add <NAME>`) says them itself.
pub fn with_usage_lines(mut s: Spec, lines: Vec<Str>) -> Spec {
    s.usage_lines = lines;
    s
}

/// Wraps help at `width` terminal cells (`0` leaves every line unwrapped).
pub fn with_wrap(mut s: Spec, width: u64) -> Spec {
    s.wrap = width;
    s
}

/// Words a refused command line in `style` (clap's block, ripgrep's one line, or one JSON object).
pub fn with_error_style(mut s: Spec, style: ErrorStyle) -> Spec {
    s.error_style = style;
    s
}

/// Every command and argument of `T` under a root named `name` (`cli.Command.header<T>().name` when
/// `name` is empty), carrying `cli.Command.header<T>().about` as the root command's about text and
/// applying non-empty `version` and `after_help`.
pub fn describe<T: Command>(name: &str) -> Spec {
    let h: Header = <T as Command>::header();
    let root_name: Str = if !name.is_empty() {
        rt::owned(&name)
    } else {
        h.name.clone()
    };
    let mut s: Spec = root(root_name, h.about.clone());
    if !h.version.is_empty() {
        s = with_version(s, &h.version);
    }
    if !h.after_help.is_empty() {
        s = with_after_help(s, &h.after_help);
    }
    <T as Command>::spec(&mut s, ROOT_CMD);
    s
}

/// Adds the argument for `field` to command `cmd`, normalizing `a.role` (`Positional`, `Option`,
/// `Flag`, or `Count`) into `s.args`, and returns its id. Traps `requires_violation` when the
/// spec already holds `std.u32.MAX` arguments.
pub fn arg(s: &mut Spec, cmd: CmdId, field: Str, kind: Kind, a: Attrs) -> ArgId {
    let Attrs {
        role,
        help,
        mut opts,
        section,
        hidden,
        short_help,
        complete,
        choices,
    } = a;
    let (eff_kind, default, value_name, form) = match &role {
        ArgRole::Positional {
            value_name,
            default,
        } => (
            kind,
            default.clone(),
            rt::owned(&value_name),
            ArgForm::Positional,
        ),
        ArgRole::Option {
            short,
            long,
            aliases,
            last_wins,
            arity,
            value_name,
            default,
        } => {
            let short_o: Option<Str> = if !short.is_empty() {
                Some(rt::owned(&short))
            } else {
                None
            };
            let long_s: Str = if !long.is_empty() {
                rt::owned(&long)
            } else {
                kebab_name(&field)
            };
            if !takes_value(kind) {
                (
                    kind,
                    default.clone(),
                    Str::new(),
                    ArgForm::Flag {
                        short: short_o,
                        long: long_s,
                        aliases: rt::clone_vec(aliases),
                        negatable: false,
                        count: false,
                    },
                )
            } else {
                let eff_arity: u8 = if *arity == 0 { 1 } else { *arity };
                let opt_def: Option<Str> = if eff_arity > 1 { None } else { default.clone() };
                if eff_arity > 1 {
                    opts.env = Str::new();
                }
                (
                    kind,
                    opt_def,
                    rt::owned(&value_name),
                    ArgForm::Option {
                        short: short_o,
                        long: long_s,
                        aliases: rt::clone_vec(aliases),
                        last_wins: *last_wins,
                        arity: eff_arity,
                    },
                )
            }
        }
        ArgRole::Flag {
            short,
            long,
            aliases,
            negatable,
            default,
        } => {
            let short_o: Option<Str> = if !short.is_empty() {
                Some(rt::owned(&short))
            } else {
                None
            };
            let long_s: Str = if !long.is_empty() {
                rt::owned(&long)
            } else {
                kebab_name(&field)
            };
            let eff_kind: Kind = if matches!(kind, Kind::Toggle) {
                Kind::Toggle
            } else {
                Kind::Flag
            };
            let can_neg: bool = *negatable && !long_s.starts_with("no-");
            (
                eff_kind,
                default.clone(),
                Str::new(),
                ArgForm::Flag {
                    short: short_o,
                    long: long_s,
                    aliases: rt::clone_vec(aliases),
                    negatable: can_neg,
                    count: false,
                },
            )
        }
        ArgRole::Count {
            short,
            long,
            aliases,
        } => {
            let short_o: Option<Str> = if !short.is_empty() {
                Some(rt::owned(&short))
            } else {
                None
            };
            let long_s: Str = if !long.is_empty() {
                rt::owned(&long)
            } else {
                kebab_name(&field)
            };
            (
                Kind::Flag,
                None,
                Str::new(),
                ArgForm::Flag {
                    short: short_o,
                    long: long_s,
                    aliases: rt::clone_vec(aliases),
                    negatable: false,
                    count: true,
                },
            )
        }
    };
    let id: ArgId = at_arg(s.args.len() as u64);
    s.args.push(Arg {
        cmd: cmd.id as u64,
        field,
        kind: eff_kind,
        help,
        default,
        form,
        value_name,
        opts,
        section,
        hidden,
        short_help,
        complete,
        choices,
    });
    id
}

/// Adds `parent`'s subcommand `name` with its about line `help` and returns its id. Traps
/// `requires_violation` when the spec already holds `std.u32.MAX` commands.
pub fn sub(s: &mut Spec, parent: CmdId, name: Str, help: Str) -> CmdId {
    let id: CmdId = at_cmd(s.cmds.len() as u64);
    s.cmds.push(Cmd {
        name,
        help,
        parent: parent.id as u64,
        is_default: false,
        aliases: Vec::new(),
        hidden: false,
    });
    id
}

/// Marks `cmd` hidden: `-h`, `--help`, offered completions, and typo suggestions omit it (still
/// recognized when typed); `--help-all` and `man` list it
/// (a `@cli.Command(hidden: true)` variant, or a hand-built spec's own).
pub fn hide(s: &mut Spec, cmd: CmdId) {
    s.cmds[cmd.id as u64 as usize].hidden = true;
}

/// Adds `parent`'s subcommand `name`, also entered by every name in `aliases`
/// (`get, info, show` for `name: "get"` and `aliases: ["info", "show"]`). Traps
/// `requires_violation` when the spec already holds `std.u32.MAX` commands.
pub fn sub_aliased(s: &mut Spec, parent: CmdId, name: Str, aliases: Vec<Str>, help: Str) -> CmdId {
    let id: CmdId = at_cmd(s.cmds.len() as u64);
    s.cmds.push(Cmd {
        name,
        help,
        parent: parent.id as u64,
        is_default: false,
        aliases,
        hidden: false,
    });
    id
}

/// Whether `names` holds `name` (a command's aliases, or a set of seen names).
pub(crate) fn str_in(names: &Vec<Str>, name: &str) -> bool {
    'find_1: {
        for held in names.iter() {
            if held == name {
                break 'find_1 true;
            }
        }
        false
    }
}

/// Whether `a` answers to `--name`: its `long`, or one of its bare `aliases` (exact-token aliases
/// starting with `+` or `-` match only verbatim, never under `--` or `--no-`).
pub(crate) fn long_is(a: &Arg, name: &str) -> bool {
    match &a.form {
        ArgForm::Positional => false,
        ArgForm::Option { long, aliases, .. } | ArgForm::Flag { long, aliases, .. } => {
            if long == name {
                true
            } else {
                'find_3: {
                    for held in aliases.iter() {
                        if !is_exact_alias(held) && held == name {
                            break 'find_3 true;
                        }
                    }
                    false
                }
            }
        }
    }
}

/// The index of `cmd`'s default action, or `cmd` when it has none.
pub(crate) fn default_child(s: &Spec, cmd: u64) -> u64 {
    'find_5: {
        for i in 1..s.cmds.len() as u64 {
            if s.cmds[i as usize].parent == cmd && s.cmds[i as usize].is_default {
                break 'find_5 i;
            }
        }
        cmd
    }
}

/// `cmd` followed by every command in its `default_child` chain (outermost first).
pub(crate) fn cmd_default_chain(s: &Spec, cmd: u64) -> Vec<u64> {
    let mut out: Vec<u64> = vec![cmd];
    let mut cur: u64 = cmd;
    loop {
        let def: u64 = default_child(s, cur);
        if def == cur || rt::vec_::contains(&out, &def) {
            break;
        }
        out.push(def);
        cur = def;
    }
    out
}

/// Strict parent-chain ancestors of `cmd`, closest-first (`cmd.parent` up to root `0`).
/// An ancestor's default action is a sibling of `cmd`, not an ancestor, so it is included only
/// when `cmd` actually sits under it in the parent tree.
pub(crate) fn cmd_ancestors(s: &Spec, cmd: u64) -> Vec<u64> {
    let mut out: Vec<u64> = Vec::new();
    let mut cur: u64 = cmd;
    loop {
        if cur == 0 || s.cmds[cur as usize].parent == cur {
            break;
        }
        cur = s.cmds[cur as usize].parent;
        if cur == cmd || rt::vec_::contains(&out, &cur) {
            break;
        }
        out.push(cur);
    }
    out
}

/// Root-to-`cmd` command path (`[0, ..., cmd]`), matching the `path` maintained by `scan.blood`.
pub(crate) fn cmd_path_ids(s: &Spec, cmd: u64) -> Vec<u64> {
    let ancestors: Vec<u64> = cmd_ancestors(s, cmd);
    let n: u64 = ancestors.len() as u64;
    let mut out: Vec<u64> = Vec::with_capacity((n + 1) as usize);
    for k in 0..n {
        out.push(ancestors[(n - 1 - k) as usize]);
    }
    out.push(cmd);
    out
}

/// Canonical command scopes whose options are valid at `cmd`, in exact parser precedence order
/// (`cmd`, its strict ancestors up to root, then `cmd`'s `default_child` chain). Shared by help,
/// builtin suppression, error suggestions, and completions; [[lookup_in_scopes]] in `scan.blood`
/// keeps its own zero-allocation walk in the exact same order.
pub(crate) fn cmd_option_scopes(s: &Spec, cmd: u64) -> Vec<u64> {
    let mut out: Vec<u64> = vec![cmd];
    for &anc in cmd_ancestors(s, cmd).iter() {
        out.push(anc);
    }
    let chain: Vec<u64> = cmd_default_chain(s, cmd);
    for i in 1..chain.len() as u64 {
        if !rt::vec_::contains(&out, &chain[i as usize]) {
            out.push(chain[i as usize]);
        }
    }
    out
}

/// Whether `cmd` is a hidden default action or sits beneath one in a `default_child` chain.
pub(crate) fn default_hidden(s: &Spec, cmd: u64) -> bool {
    let mut cur = cmd;
    while cur > 0 && s.cmds[cur as usize].is_default {
        if s.cmds[cur as usize].hidden {
            return true;
        }
        let parent = s.cmds[cur as usize].parent;
        if parent == cur {
            break;
        }
        cur = parent;
    }
    false
}

/// Whether `a` is hidden itself or lives on a hidden default action. Visible arguments on a
/// hidden subcommand stay usable once the user types that subcommand explicitly.
pub(crate) fn arg_hidden(s: &Spec, a: &Arg) -> bool {
    a.hidden || default_hidden(s, a.cmd)
}

/// Adds `parent`'s default action (`help` becomes `parent`'s about text when `parent` has none),
/// or returns the one `parent` already has. Traps `requires_violation` when it must add one and
/// the spec already holds `std.u32.MAX` commands.
pub fn default_sub(s: &mut Spec, parent: CmdId, help: Str) -> CmdId {
    let existing: u64 = default_child(s, parent.id as u64);
    if existing != parent.id as u64 {
        at_cmd(existing)
    } else {
        let id: CmdId = at_cmd(s.cmds.len() as u64);
        s.cmds.push(Cmd {
            name: Str::new(),
            help,
            parent: parent.id as u64,
            is_default: true,
            aliases: Vec::new(),
            hidden: false,
        });
        id
    }
}

/// The index of `cmd`'s child named `name` (or answering to it as an alias), or `.None` when it
/// has none.
pub(crate) fn child_index(s: &Spec, cmd: u64, name: &str) -> Option<u64> {
    'find_13: {
        for i in 1..s.cmds.len() as u64 {
            if s.cmds[i as usize].parent == cmd
                && !s.cmds[i as usize].is_default
                && (s.cmds[i as usize].name == *name || str_in(&s.cmds[i as usize].aliases, name))
            {
                break 'find_13 Some(i);
            }
        }
        None
    }
}

impl Spec {
    /// The child of `cmd` named `name` (or answering to it as an alias), or `.None` when it has none.
    pub fn find_child(&self, cmd: CmdId, name: &str) -> Option<CmdId> {
        match child_index(self, cmd.id as u64, name) {
            Some(i) => Some(at_cmd(i)),
            None => None,
        }
    }
}

impl Spec {
    /// The id of `field` on `cmd`, or `.None` when `cmd` declares no such argument.
    pub fn find_arg(&self, cmd: CmdId, field: &str) -> Option<ArgId> {
        'find_15: {
            for i in 0..self.args.len() as u64 {
                if self.args[i as usize].cmd == cmd.id as u64
                    && self.args[i as usize].field == *field
                {
                    break 'find_15 Some(at_arg(i));
                }
            }
            None
        }
    }
}

impl Spec {
    /// The field name `arg` refers to. `arg` must come from this spec; an id this spec did not
    /// make is a caller bug and may trap indexing `s.args`.
    pub fn field(&self, arg: ArgId) -> &str {
        &self.args[arg.id as u64 as usize].field
    }
}

impl Spec {
    /// The name of command `cmd`, or `""` for a default subcommand (made by [[cli.default_sub]]).
    /// `cmd` must come from this spec; an id this spec did not make is a caller bug and may trap
    /// indexing `s.cmds`.
    pub fn command_name(&self, cmd: CmdId) -> &str {
        &self.cmds[cmd.id as u64 as usize].name
    }
}

pub(crate) fn declares_on_cmd(s: &Spec, cmd: u64, name: &str, kind: OptKind) -> bool {
    declared_above(s, visible_cmd(s, cmd), name, kind)
}

pub(crate) fn help_hint_for(s: &Spec, cmd: u64) -> Str {
    if !declares_on_cmd(s, cmd, "help", OptKind::Long) {
        Str::lit("--help")
    } else if !declares_on_cmd(s, cmd, "h", OptKind::Short) {
        Str::lit("-h")
    } else {
        Str::new()
    }
}

/// A `Usage` reporting `err` at `code` 2: the spec travels with it, because a [[cli.ParseError]]
/// names arguments by id and [[cli.render_error]] needs the spec to spell them and to pick its
/// [[cli.ErrorStyle]].
pub(crate) fn usage_error(s: &Spec, err: ParseError) -> Usage {
    let rendered: Str = render_error(s, &err, &s.error_style);
    Usage {
        message: rendered,
        usage: usage(s, err.cmd()),
        code: 2,
        kind: UsageKind::Error(err),
    }
}

/// The [[cli.ArgId]] for argument index `shown`. A spec holds at most `std.u32.MAX` arguments,
/// so a lookup or append index fits `u32`; an index at or above `std.u32.MAX` traps
/// `requires_violation` rather than wrapping.
pub(crate) fn at_arg(shown: u64) -> ArgId {
    assert!(shown < u32::MAX as u64);
    ArgId { id: shown as u32 }
}

/// The [[cli.CmdId]] for command index `cmd`; the same `std.u32.MAX` bound as [[cli.at_arg]].
pub(crate) fn at_cmd(cmd: u64) -> CmdId {
    assert!(cmd < u32::MAX as u64);
    CmdId { id: cmd as u32 }
}

pub(crate) fn undeclared(s: &Spec, cmd: u64, field: &str) -> Usage {
    let path: Str = cmd_path(s, visible_cmd(s, cmd));
    usage_error(
        s,
        ParseError::Custom {
            cmd: at_cmd(cmd),
            message: rt::text(&[&"'", &field, &"' is not an argument of '", &path, &"'"]),
        },
    )
}

pub(crate) fn metavar(a: &Arg) -> Str {
    if !a.value_name.is_empty() {
        a.value_name.clone()
    } else {
        rt::text::upper(&a.field)
    }
}

pub(crate) fn split_metavars(text: &str) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::new();
    let n: u64 = text.len() as u64;
    let mut i: u64 = 0;
    while i < n {
        while i < n && (text.as_bytes()[i as usize] == b' ' || text.as_bytes()[i as usize] == b'\t')
        {
            i += 1;
        }
        let start: u64 = i;
        while i < n && text.as_bytes()[i as usize] != b' ' && text.as_bytes()[i as usize] != b'\t' {
            i += 1;
        }
        if i > start {
            out.push(Str::from(&text[start as usize..i as usize]));
        }
    }
    out
}

pub(crate) fn option_metavars(a: &Arg, arity: u8) -> Str {
    let n: u64 = if arity == 0 { 1 } else { arity as u64 };
    if n == 1 {
        return rt::text(&[&"<", &metavar(a), &">"]);
    }
    let parts: Vec<Str> = split_metavars(&a.value_name);
    if parts.len() as u64 == n {
        let mut out: Str = Str::new();
        for i in 0..n {
            if i > 0 {
                out.push_str(" ");
            }
            out.push_str(&rt::text(&[&"<", &parts[i as usize], &">"]));
        }
        return out;
    }
    let mv: Str = metavar(a);
    let mut out: Str = Str::new();
    for i in 0..n {
        if i > 0 {
            out.push_str(" ");
        }
        out.push_str(&rt::text(&[&"<", &mv, &">"]));
    }
    out
}

/// How an option's inline value attaches to a rendered spelling, matching [[take_of]].
#[derive(Clone, Copy, Debug)]
pub(crate) enum OptionSyntax {
    Long,
    Short,
    Exact,
}

/// The value suffix rendered after an option spelling of `syntax`. A `default_missing` option
/// never consumes a separate word, so it renders inline-only (`[=<VAL>]`, `[<VAL>]`, or empty
/// for verbatim exact-token aliases).
pub(crate) fn option_value_suffix(a: &Arg, arity: u8, syntax: OptionSyntax) -> Str {
    let mv = option_metavars(a, arity);
    if !matches!(take_of(a, false), OptTake::Fallback) {
        return rt::text(&[&" ", &mv]);
    }
    match syntax {
        OptionSyntax::Long => rt::text(&[&"[=", &mv, &"]"]),
        OptionSyntax::Short => rt::text(&[&"[", &mv, &"]"]),
        OptionSyntax::Exact => Str::new(),
    }
}

/// How `a` is written in usage and errors: `--depth <DEPTH>`, `--compress[=<COMPRESS>]`,
/// `--arg <KEY> <VALUE>`, `--no-color`, `<PATH>`, `[ROW]`, `[FILES]...`.
pub(crate) fn display(a: &Arg) -> Str {
    match &a.form {
        ArgForm::Positional => {
            let mv: Str = metavar(a);
            let core: Str = if required(a) {
                rt::text(&[&"<", &mv, &">"])
            } else {
                rt::text(&[&"[", &mv, &"]"])
            };
            if repeats(a.kind) {
                rt::text(&[&core, &"..."])
            } else {
                core
            }
        }
        ArgForm::Flag { long, .. } => rt::text(&[&"--", &long]),
        ArgForm::Option { long, arity, .. } => rt::text(&[
            &"--",
            &long,
            &option_value_suffix(a, *arity, OptionSyntax::Long),
        ]),
    }
}

/// The spelling the user last wrote for `arg`, or [[display]] when no hit names it (a value from
/// `env` or a declared default that a `decode` refused). `ParseError.Compact`/`Json` print this,
/// so `-E` and `--encoding` stay apart, while clap words the declaration through [[display]].
pub(crate) fn shown_of(s: &Spec, hits: &Vec<Hit>, arg: u64) -> Str {
    let mut out: Str = display(&s.args[arg as usize]);
    for h in hits.iter() {
        if h.arg.id as u64 == arg {
            if h.reset || h.shown.is_empty() {
                out = display(&s.args[arg as usize]);
            } else {
                out = h.shown.clone();
            }
        }
    }
    out
}

/// How a command is written in `--help`'s Commands rows: its name, then every alias
/// (`get, info, show`); the name alone when it has none.
pub(crate) fn cmd_left(c: &Cmd) -> Str {
    let mut out: Str = c.name.clone();
    for alias in c.aliases.iter() {
        out.push_str(&rt::text(&[&", ", &alias]));
    }
    out
}

pub(crate) fn visible_cmd(s: &Spec, cmd: u64) -> u64 {
    if s.cmds[cmd as usize].is_default {
        visible_cmd(s, s.cmds[cmd as usize].parent)
    } else {
        cmd
    }
}

pub(crate) fn cmd_path(s: &Spec, cmd: u64) -> Str {
    let mut parts: Vec<u64> = Vec::new();
    let mut cur: u64 = cmd;
    let mut total_len: u64 = 0;
    loop {
        if cur == 0 || !s.cmds[cur as usize].is_default {
            parts.push(cur);
            total_len += s.cmds[cur as usize].name.len() as u64;
        }
        if cur == 0 {
            break;
        }
        cur = s.cmds[cur as usize].parent;
    }
    let n: u64 = parts.len() as u64;
    let mut out: Str =
        Str::with_capacity((if n > 1 { total_len + n - 1 } else { total_len }) as usize);
    for k in 0..n {
        if k > 0 {
            out.push_str(" ");
        }
        out.push_str(&s.cmds[parts[(n - 1 - k) as usize] as usize].name);
    }
    out
}

pub(crate) fn has_children(s: &Spec, cmd: u64) -> bool {
    'find_26: {
        for i in 1..s.cmds.len() as u64 {
            if s.cmds[i as usize].parent == cmd && !s.cmds[i as usize].is_default {
                break 'find_26 true;
            }
        }
        false
    }
}

/// The primary positive spelling of argument `ai` that `scan.blood` resolves back to `ai` on
/// `path` (excluding reset-only `opts.negate` spellings, which cannot satisfy a required option),
/// or `.None` when no positive spelling is reachable.
pub(crate) fn effective_positive_display(s: &Spec, path: &Vec<u64>, ai: u64) -> Option<Str> {
    let a = &s.args[ai as usize];
    match &a.form {
        ArgForm::Positional => Some(display(a)),
        ArgForm::Flag {
            short,
            long,
            negatable,
            aliases,
            ..
        } => {
            if !long.is_empty() && arg_owns_token(s, path, ai, &rt::text(&[&"--", &long])) {
                return Some(rt::text(&[&"--", &long]));
            }
            if *negatable
                && !long.is_empty()
                && !long.starts_with("no-")
                && arg_owns_negate(s, path, ai, &rt::text(&[&"--no-", &long]))
            {
                return Some(rt::text(&[&"--no-", &long]));
            }
            for al in aliases.iter() {
                if al.is_empty() {
                    continue;
                }
                if is_exact_alias(al) {
                    if arg_owns_token(s, path, ai, al) {
                        return Some(rt::owned(&al));
                    }
                } else {
                    if arg_owns_token(s, path, ai, &rt::text(&[&"--", &al])) {
                        return Some(rt::text(&[&"--", &al]));
                    }
                    if *negatable
                        && !al.starts_with("no-")
                        && arg_owns_negate(s, path, ai, &rt::text(&[&"--no-", &al]))
                    {
                        return Some(rt::text(&[&"--no-", &al]));
                    }
                }
            }
            if let Some(v) = short
                && !v.is_empty()
                && arg_owns_token(s, path, ai, &rt::text(&[&"-", &v]))
            {
                return Some(rt::text(&[&"-", &v]));
            }
            None
        }
        ArgForm::Option {
            short,
            long,
            aliases,
            arity,
            ..
        } => {
            if !long.is_empty() && arg_owns_token(s, path, ai, &rt::text(&[&"--", &long])) {
                return Some(rt::text(&[
                    &"--",
                    &long,
                    &option_value_suffix(a, *arity, OptionSyntax::Long),
                ]));
            }
            for al in aliases.iter() {
                if al.is_empty() {
                    continue;
                }
                let exact = is_exact_alias(al);
                let tok: Str = if exact {
                    rt::owned(&al)
                } else {
                    rt::text(&[&"--", &al])
                };
                if arg_owns_token(s, path, ai, &tok) {
                    let syntax: OptionSyntax = if exact {
                        OptionSyntax::Exact
                    } else {
                        OptionSyntax::Long
                    };
                    return Some(rt::text(&[&tok, &option_value_suffix(a, *arity, syntax)]));
                }
            }
            if let Some(v) = short
                && !v.is_empty()
                && arg_owns_token(s, path, ai, &rt::text(&[&"-", &v]))
            {
                return Some(rt::text(&[
                    &"-",
                    &v,
                    &option_value_suffix(a, *arity, OptionSyntax::Short),
                ]));
            }
            None
        }
    }
}

/// Whether argument `ai` owns at least one explicit `opts.negate` spelling on `path`.
pub(crate) fn has_owned_negate(s: &Spec, path: &Vec<u64>, ai: u64) -> bool {
    for neg in s.args[ai as usize].opts.negate.iter() {
        if !neg.is_empty() && arg_owns_negate(s, path, ai, neg) {
            return true;
        }
    }
    false
}

/// `Usage: app serve [OPTIONS] --port <PORT> <PATH> [ROW] <COMMAND>`. A default action's operand
/// commits the command line to that action, so when the default action takes operands the
/// command goes on a second line (`Usage: app [OPTIONS] [FILE]\n       app <COMMAND>`), never
/// after operands it cannot follow.
pub fn usage(s: &Spec, cmd: CmdId) -> Str {
    let base: u64 = visible_cmd(s, cmd.id as u64);
    // Options printed before operands on the usage line are parsed at `base`, before any operand
    // enters a default child, so resolve effective usage spellings on `base`'s entry path.
    let path: Vec<u64> = cmd_path_ids(s, base);
    let has_subs: bool = has_children(s, base);
    let has_def: bool = default_child(s, base) != base;
    let own_chain: Vec<u64> = if has_def {
        cmd_default_chain(s, base)
    } else {
        vec![base]
    };
    let path_str: Str = cmd_path(s, base);
    let mut out: Str = rt::text(&[&"Usage: ", &path_str]);
    let mut options: bool = false;
    let mut own_options: bool = false;
    let mut required_opts: Str = Str::new();
    let mut pos_opts: Str = Str::new();
    let mut default_operands: bool = false;
    for ai in 0..s.args.len() as u64 {
        let a = &s.args[ai as usize];
        if !rt::vec_::contains(&own_chain, &a.cmd) {
            continue;
        }
        if matches!(a.form, ArgForm::Positional) {
            pos_opts.push_str(&rt::text(&[&" ", &display(a)]));
            if a.cmd != base {
                default_operands = true;
            }
        } else if let Some(shown) = effective_positive_display(s, &path, ai) {
            options = true;
            if a.cmd == base {
                own_options = true;
            }
            if (a.cmd == base || !has_subs) && required(a) {
                required_opts.push_str(&rt::text(&[&" ", &shown]));
            }
        } else if has_owned_negate(s, &path, ai) {
            options = true;
            if a.cmd == base {
                own_options = true;
            }
        }
    }
    if options {
        out.push_str(" [OPTIONS]");
    }
    out.push_str(&required_opts);
    out.push_str(&pos_opts);
    if has_subs && default_operands {
        out.push_str(&rt::text(&[&"\n       ", &path_str]));
        if own_options {
            out.push_str(" [OPTIONS]");
        }
        out.push_str(&required_opts);
        out.push_str(" <COMMAND>");
    } else if has_subs {
        out.push_str(if !has_def { " <COMMAND>" } else { " [COMMAND]" });
    }
    out
}
