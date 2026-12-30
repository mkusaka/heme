//! `std/cli/scan.blood`.
use crate::*;

/// How argv tokens are currently scanned:
/// - `Options`: scan for options, flags, subcommands, and `--`.
/// - `Trailing`: a `trailing_var_arg` positional accepted its first operand; later tokens
///   (including flags and `--`) stay verbatim positional operands with `after_double_dash: false`.
/// - `AfterDoubleDash`: a literal `--` was consumed; later tokens are positional operands with
///   `after_double_dash: true`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ArgMode {
    Options,
    Trailing,
    AfterDoubleDash,
}

/// How a `--name` token resolved: directly to an option, via `--no-<long>` on a `negatable`
/// flag, or not at all.
#[derive(Clone, Copy, Debug)]
pub(crate) enum LongMatch {
    Direct(u64),
    Negated(u64),
    None,
}

pub(crate) fn on_path(path: &Vec<u64>, cmd: u64) -> bool {
    'find_1: {
        for &ancestor in path.iter() {
            if ancestor == cmd {
                break 'find_1 true;
            }
        }
        false
    }
}

pub(crate) fn short_is(a: &Arg, name: &str) -> bool {
    match &a.form {
        ArgForm::Positional => false,
        ArgForm::Option { short, .. } | ArgForm::Flag { short, .. } => {
            matches!(short, Some(value) if value == name)
        }
    }
}

/// The first argument of command `cmd` answering to `name`, or `None` when the command declares
/// no such option. The matcher asks once per command on the entered path and once per default
/// action, innermost first.
pub(crate) fn option_named(s: &Spec, cmd: u64, name: &str, kind: OptKind) -> Option<u64> {
    if name.is_empty() {
        return None;
    }
    'find_3: {
        for i in 0..s.args.len() as u64 {
            if s.args[i as usize].cmd == cmd {
                let hit: bool = match kind {
                    OptKind::Long => long_is(&s.args[i as usize], name),
                    OptKind::Short => short_is(&s.args[i as usize], name),
                };
                if hit {
                    break 'find_3 Some(i);
                }
            }
        }
        None
    }
}

impl Spec {
    /// The id of the argument of `cmd` whose complete token spelling is `spelling`: `--<long>`,
    /// `-<short>`, or an exact-token alias such as `+i` or `-safe`; `.None` for anything else
    /// (empty, bare names, sentinels `-`, `+`, `--`). Only `cmd`'s own declarations count:
    /// inherited or default-action options are not searched, and undeclared built-ins (`--help`,
    /// `-h`, `--help-all`, `--version`, `-V`, `--completions`) have no id. It matches the spelling
    /// as written, without synthesizing `--no-<flag>`/`negate:` spellings or splitting `--name=value`
    /// or a short cluster `-abc`; a declared long `no-config` or exact-token alias `-abc` matches
    /// normally.
    pub fn find_option(&self, cmd: CmdId, spelling: &str) -> Option<ArgId> {
        let c: u64 = cmd.id as u64;
        let raw = spelling.as_bytes();
        if exact_alias_token(raw) {
            if let Some(alias) = exact_alias_at(self, c, raw) {
                return Some(at_arg(alias));
            }
        }
        if spelling.starts_with("--") {
            let name = &spelling[2..spelling.len()];
            if let Some(arg) = option_named(self, c, name, OptKind::Long) {
                return Some(at_arg(arg));
            }
            return None;
        }
        if spelling.starts_with("-") {
            let name = &spelling[1..spelling.len()];
            if let Some(arg) = option_named(self, c, name, OptKind::Short) {
                return Some(at_arg(arg));
            }
        }
        None
    }
}

pub(crate) fn lookup_in_scopes<T>(
    s: &Spec,
    path: &Vec<u64>,
    mut f: impl FnMut(u64) -> Option<T>,
) -> Option<T> {
    let depth: u64 = path.len() as u64;
    if depth == 0 {
        return None;
    }
    for k in 0..depth {
        if let Some(value) = f(path[(depth - 1 - k) as usize]) {
            return Some(value);
        }
    }
    let mut cur: u64 = path[(depth - 1) as usize];
    loop {
        let def: u64 = default_child(s, cur);
        if def == cur {
            return None;
        }
        if let Some(value) = f(def) {
            return Some(value);
        }
        cur = def;
    }
}

pub(crate) fn lookup_option(s: &Spec, path: &Vec<u64>, name: &str, kind: OptKind) -> Option<u64> {
    if name.is_empty() {
        return None;
    }
    lookup_in_scopes::<u64>(s, path, |cmd| option_named(s, cmd, name, kind))
}

pub(crate) fn lookup_long_at(s: &Spec, cmd: u64, name: &str) -> LongMatch {
    if let Some(arg) = option_named(s, cmd, name, OptKind::Long) {
        return LongMatch::Direct(arg);
    }
    if name.len() > 3 && name.starts_with("no-") {
        let base = &name[3..name.len()];
        if !base.starts_with("no-")
            && let Some(arg) = option_named(s, cmd, base, OptKind::Long)
            && arg_negatable(&s.args[arg as usize])
        {
            return LongMatch::Negated(arg);
        }
    }
    LongMatch::None
}

pub(crate) fn lookup_long_direct_or_gen(
    s: &Spec,
    path: &Vec<u64>,
    name: &str,
) -> Option<LongMatch> {
    if path.is_empty() || name.is_empty() {
        return None;
    }
    lookup_in_scopes::<LongMatch>(s, path, |cmd| {
        let found: LongMatch = lookup_long_at(s, cmd, name);
        if matches!(found, LongMatch::None) {
            None
        } else {
            Some(found)
        }
    })
}

pub(crate) fn lookup_long(s: &Spec, path: &Vec<u64>, name: &str) -> LongMatch {
    if path.is_empty() || name.is_empty() {
        return LongMatch::None;
    }
    if let Some(found) = lookup_long_direct_or_gen(s, path, name) {
        return found;
    }
    // an explicit `negate:` spelling on the entered path or its default action
    match lookup_negate(s, path, &rt::text(&[&"--", &name])) {
        Some(arg) => LongMatch::Negated(arg),
        None => LongMatch::None,
    }
}

pub(crate) fn option_declared(s: &Spec, path: &Vec<u64>, name: &str, kind: OptKind) -> bool {
    lookup_option(s, path, name, kind).is_some()
}

pub(crate) fn positionals(s: &Spec, cmd: u64) -> Vec<u64> {
    let mut out: Vec<u64> = Vec::new();
    for i in 0..s.args.len() as u64 {
        if s.args[i as usize].cmd == cmd && matches!(s.args[i as usize].form, ArgForm::Positional) {
            out.push(i);
        }
    }
    out
}

/// How many tokens one `matches_bytes` or `prescan` may spend on `expand` in total. A self- or
/// mutually expanding argument spends this instead of looping forever (or growing without
/// bound): the matcher refuses the line with a clean usage error, and the pre-scan stops.
pub(crate) const EXPAND_BUDGET: u64 = 4096;

/// The next token pulled from [[ArgvFeed]]: an `expand`-injected string, an index into the
/// caller's argv slice (avoiding copying `str` or `Bytes` tokens), or end of input.
#[derive(Clone, Debug)]
pub(crate) enum Pulled {
    Done,
    Injected(Str),
    Arg(u64),
}

/// The token stream both readers pull from, so the matcher and [[cli.prescan]] see `expand`
/// tokens exactly alike: a flag's expansion is read, in order, before the next argv word; a short
/// cluster's expansions wait in `deferred` until no value is owed (`-pa val` gives `-a` its
/// `val` first); and every injected token is charged to `left`, the expansion budget.
#[derive(Clone, Debug)]
pub(crate) struct ArgvFeed {
    pub(crate) injected: Vec<Str>,
    pub(crate) deferred: Vec<Str>,
    pub(crate) left: u64,
    pub(crate) next: u64,
}

/// The next token: the most recently injected expansion token, else the next argv index.
pub(crate) fn feed_pull_slot(f: &mut ArgvFeed, total_args: u64) -> Pulled {
    if !f.injected.is_empty() {
        if let Some(text) = f.injected.pop() {
            return Pulled::Injected(text);
        }
    }
    if f.next >= total_args {
        return Pulled::Done;
    }
    let idx: u64 = f.next;
    f.next += 1;
    Pulled::Arg(idx)
}

/// Queues `tokens` to be read, in order, before the next argv word, charging them to the budget;
/// `false`, queueing nothing, once an `expand` cycle has spent it.
pub(crate) fn feed_inject(f: &mut ArgvFeed, tokens: &Vec<Str>) -> bool {
    let n: u64 = tokens.len() as u64;
    if n > f.left {
        return false;
    }
    let mut k: u64 = 0;
    while k < n {
        f.injected.push(tokens[(n - 1 - k) as usize].clone());
        k += 1;
    }
    f.left -= n;
    true
}

/// Holds a short cluster flag's `tokens` until [[feed_release]]: a later unit of the cluster may
/// take a value, and that value is read first. Held tokens count against the budget before any
/// is staged, so a long cluster of expanding flags is refused at once instead of piling up;
/// `false`, holding nothing, once they would overrun it.
pub(crate) fn feed_defer(f: &mut ArgvFeed, tokens: &Vec<Str>) -> bool {
    if tokens.len() as u64 > f.left || f.deferred.len() as u64 > f.left - tokens.len() as u64 {
        return false;
    }
    for t in tokens.iter() {
        f.deferred.push(rt::owned(&t));
    }
    true
}

/// Injects the held cluster expansions; called only when no value is owed. `false` once the
/// budget is spent.
pub(crate) fn feed_release(f: &mut ArgvFeed) -> bool {
    if f.deferred.is_empty() {
        return true;
    }
    let tokens: Vec<Str> = std::mem::take(&mut f.deferred);
    feed_inject(f, &tokens)
}

/// Whether `a` answers to the exact negation token `token` (`-N`, `--no-line-number`).
pub(crate) fn arg_negates(a: &Arg, token: &str) -> bool {
    'find_10: {
        for spelling in a.opts.negate.iter() {
            if spelling == token {
                break 'find_10 true;
            }
        }
        false
    }
}

pub(crate) fn negate_at(s: &Spec, cmd: u64, token: &str) -> Option<u64> {
    'find_12: {
        for i in 0..s.args.len() as u64 {
            if s.args[i as usize].cmd == cmd && arg_negates(&s.args[i as usize], token) {
                break 'find_12 Some(i);
            }
        }
        None
    }
}

/// The argument of the entered path (or its innermost default action) that `token` negates.
pub(crate) fn lookup_negate(s: &Spec, path: &Vec<u64>, token: &str) -> Option<u64> {
    if token.is_empty() {
        return None;
    }
    lookup_in_scopes::<u64>(s, path, |cmd| negate_at(s, cmd, token))
}

pub(crate) fn exact_alias_is(a: &Arg, tok: &[u8]) -> bool {
    match &a.form {
        ArgForm::Positional => false,
        ArgForm::Option { aliases, .. } | ArgForm::Flag { aliases, .. } => 'find_14: {
            for alias in aliases.iter() {
                if is_exact_alias(alias) {
                    let raw = alias.as_bytes();
                    if rt::bytes::eq(tok, raw) {
                        break 'find_14 true;
                    }
                }
            }
            false
        }
    }
}

pub(crate) fn exact_alias_at(s: &Spec, cmd: u64, tok: &[u8]) -> Option<u64> {
    'find_16: {
        for i in 0..s.args.len() as u64 {
            if s.args[i as usize].cmd == cmd && exact_alias_is(&s.args[i as usize], tok) {
                break 'find_16 Some(i);
            }
        }
        None
    }
}

/// Whether command `cmd` claims `name` (`kind`) as an ordinary spelling through [[option_named]]
/// or as the exact-token alias `--<name>` for `Long` / `-<name>` for `Short`.
pub(crate) fn option_claimed_at(s: &Spec, cmd: u64, name: &str, kind: OptKind) -> bool {
    if option_named(s, cmd, name, kind).is_some() {
        return true;
    }
    if name.is_empty() {
        return false;
    }
    let tok: Str = match kind {
        OptKind::Long => rt::text(&[&"--", &name]),
        OptKind::Short => rt::text(&[&"-", &name]),
    };
    let raw = tok.as_bytes();
    exact_alias_at(s, cmd, raw).is_some()
}

/// Whether `tok` is shaped like an exact-token alias: a `+` or `-` followed by at least one
/// byte, excluding the `--` separator. Bare `-`, `+` and `--` never name an option.
pub(crate) fn exact_alias_token(tok: &[u8]) -> bool {
    tok.len() >= 2 && (tok[0] == b'+' || tok[0] == b'-') && !rt::bytes::eq(tok, b"--")
}

/// The argument on `path` (or its innermost default action) whose exact-token alias (`+i`,
/// `-safe`) equals `tok`, innermost command first. Skips words and bare `-`/`+`/`--` without
/// allocating.
pub(crate) fn lookup_exact_alias(s: &Spec, path: &Vec<u64>, tok: &[u8]) -> Option<u64> {
    if !exact_alias_token(tok) {
        return None;
    }
    lookup_in_scopes::<u64>(s, path, |cmd| exact_alias_at(s, cmd, tok))
}

pub(crate) fn is_builtin_long_name(s: &Spec, name: &str) -> bool {
    name == "help-all"
        || name == "completions"
        || name == "help"
        || (!s.version.is_empty() && name == "version")
}

pub(crate) fn is_builtin_short_name(s: &Spec, name: &str) -> bool {
    name == "h" || (!s.version.is_empty() && name == "V")
}

/// Whether `cmd` itself claims the whole short token `tok` via ordinary spellings: a single
/// declared short or non-builtin `negate:` unit, or a cluster whose units are all declared on
/// `cmd` up to the first unit that takes a value.
pub(crate) fn short_claims_at(
    s: &Spec,
    path: &Vec<u64>,
    cmd: u64,
    tok: &[u8],
    tok_str: &str,
) -> bool {
    let first_end: u64 = short_end(tok, 1);
    if first_end <= 1 {
        return false;
    }
    if first_end == tok.len() as u64 {
        let unit = &tok_str[1..first_end as usize];
        if option_named(s, cmd, unit, OptKind::Short).is_some() {
            return true;
        }
        return !is_builtin_short_name(s, unit)
            && negate_at(s, cmd, tok_str).is_some()
            && !option_declared(s, path, unit, OptKind::Short);
    }
    if !tok_str.contains("=") && negate_at(s, cmd, tok_str).is_some() {
        return true;
    }
    let mut j: u64 = 1;
    while j < tok.len() as u64 {
        let next: u64 = short_end(tok, j);
        if next == j {
            return false;
        }
        let unit = &tok_str[j as usize..next as usize];
        if let Some(a) = option_named(s, cmd, unit, OptKind::Short) {
            if takes_value(s.args[a as usize].kind) {
                return true;
            }
        } else if is_builtin_short_name(s, unit)
            || !negate_at(s, cmd, &rt::text(&[&"-", &unit])).is_some()
            || option_declared(s, path, unit, OptKind::Short)
        {
            return false;
        }
        j = next;
    }
    true
}

/// Whether `cmd` itself claims the UTF-8 token `tok` (`shape`) via an ordinary spelling (long
/// option, generated `--no-<flag>`, non-builtin explicit `negate:`, or short option/cluster).
/// Single-unit `negate:` entries only claim when no scope on `path` (or its default-child chain)
/// declares a direct/generated option for the same spelling, matching [[lookup_long]] and
/// [[resolve_short_unit]].
pub(crate) fn ordinary_claims_at(
    s: &Spec,
    path: &Vec<u64>,
    cmd: u64,
    tok: &[u8],
    tok_str: &str,
    shape: CliShape,
) -> bool {
    match shape {
        CliShape::Long => {
            let parts: LongParts = cli_long_parts(tok);
            if parts.name_end == parts.name_at {
                return false;
            }
            let name = &tok_str[parts.name_at as usize..parts.name_end as usize];
            if !matches!(lookup_long_at(s, cmd, name), LongMatch::None) {
                return true;
            }
            !parts.has_inline
                && !is_builtin_long_name(s, name)
                && negate_at(s, cmd, tok_str).is_some()
                && lookup_long_direct_or_gen(s, path, name).is_none()
        }
        CliShape::Short => short_claims_at(s, path, cmd, tok, tok_str),
        CliShape::Separator | CliShape::Word => false,
    }
}

/// Whether any command strictly ahead of `stop_cmd` in precedence order (`path` innermost to
/// root, then `default_child` chain from `path`'s innermost command) claims `tok` via an
/// ordinary spelling, or (for `CliShape.Word`) whether the innermost entered command dispatches
/// `tok` to a named child subcommand (matching [[cli_word]]).
pub(crate) fn ordinary_claims_before(
    s: &Spec,
    path: &Vec<u64>,
    stop_cmd: u64,
    tok: &[u8],
    tok_str: &str,
    shape: CliShape,
) -> bool {
    let depth: u64 = path.len() as u64;
    if matches!(shape, CliShape::Word) {
        let cur: u64 = path[(depth - 1) as usize];
        return cur != stop_cmd && child_index(s, cur, tok_str).is_some();
    }
    for k in 0..depth {
        let cmd: u64 = path[(depth - 1 - k) as usize];
        if cmd == stop_cmd {
            return false;
        }
        if ordinary_claims_at(s, path, cmd, tok, tok_str, shape) {
            return true;
        }
    }
    let mut cur: u64 = path[(depth - 1) as usize];
    loop {
        let def: u64 = default_child(s, cur);
        if def == cur || def == stop_cmd {
            return false;
        }
        if ordinary_claims_at(s, path, def, tok, tok_str, shape) {
            return true;
        }
        cur = def;
    }
}

/// The matcher already classified a short cluster. Only its first byte after the dash
/// matters for a positional that accepts non-letter hyphens (for example, `-7`).
pub(crate) fn arg_allows_hyphen_tok(a: &Arg, first: u8) -> bool {
    a.opts.allow_hyphen_values
        || (a.opts.allow_non_letter_hyphens
            && first < 128
            && !((first >= b'a' && first <= b'z') || (first >= b'A' && first <= b'Z')))
}

/// Whether the current positional or the first positional along the default-action chain accepts
/// an unclaimed short cluster (matching [[cli_word]]'s descent).
pub(crate) fn hyphens_here(s: &Spec, cmd: u64, pos: &Vec<u64>, next_pos: u64, first: u8) -> bool {
    if next_pos < pos.len() as u64 {
        return arg_allows_hyphen_tok(&s.args[pos[next_pos as usize] as usize], first);
    }
    let mut cur: u64 = cmd;
    loop {
        let def: u64 = default_child(s, cur);
        if def == cur {
            return false;
        }
        let dp: Vec<u64> = positionals(s, def);
        if !dp.is_empty() {
            return arg_allows_hyphen_tok(&s.args[dp[0] as usize], first);
        }
        cur = def;
    }
}

/// The spelling class of one argv token's bytes: `--` separates values, `--name[=value]` is a
/// long split at its first `=`, `-abc` is a cluster of short units, and anything else is a word.
/// Only [[argv_token]] (and [[unexpected]], naming a refused token) reads it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum CliShape {
    /// `--`: every later token is a value.
    Separator,
    /// `--name` or `--name=value`: [[cli_long_parts]] says where its name and inline value sit.
    Long,
    /// `-abc`: a cluster of short units, read one [[short_read]] at a time.
    Short,
    /// A word: a subcommand's name, or an operand.
    Word,
}

/// The class of `tok` from its bytes alone: no decoding and no allocation, so argv words and raw
/// OS argv bytes are read by the same rules.
pub(crate) fn cli_shape(tok: &[u8]) -> CliShape {
    if rt::bytes::eq(tok, b"--") {
        return CliShape::Separator;
    }
    if tok.len() > 2 && tok[0] == b'-' && tok[1] == b'-' {
        return CliShape::Long;
    }
    if tok.len() > 1 && tok[0] == b'-' {
        return CliShape::Short;
    }
    CliShape::Word
}

/// Where a long token's parts sit in its own bytes: the name is `tok[name_at..name_end]`, and
/// `tok[inline_at..]` is the value it carried inline when `has_inline`. The split is at the
/// first `=`, so every byte after it belongs to the value.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LongParts {
    pub(crate) name_at: u64,
    pub(crate) name_end: u64,
    pub(crate) inline_at: u64,
    pub(crate) has_inline: bool,
}

/// The parts of the long token `tok` (`--name` or `--name=value`, as [[cli_shape]] reads one).
pub(crate) fn cli_long_parts(tok: &[u8]) -> LongParts {
    let body = &tok[2..tok.len()];
    let eq: u64 = find_byte_eq(body, b'=').unwrap_or(body.len() as u64);
    let name_end: u64 = 2 + eq;
    LongParts {
        name_at: 2,
        name_end,
        inline_at: name_end + 1,
        has_inline: eq < body.len() as u64,
    }
}

/// An option every command answers to without declaring it, unless an argument on the entered
/// path claims the spelling: `-h`, `--help`, `--help-all`, `-V`/`--version` on a versioned spec,
/// and `--completions <shell>`, which spends the next word.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BuiltinOpt {
    Help(HelpLevel),
    Version,
    Completions,
}

/// The argv words a built-in spends after its own token: the shell `--completions` names.
pub(crate) fn builtin_words(which: BuiltinOpt) -> u64 {
    if matches!(which, BuiltinOpt::Completions) {
        1
    } else {
        0
    }
}

/// The built-in the whole long token `tok` names on `path`, if no argument there claims it.
pub(crate) fn builtin_long(s: &Spec, path: &Vec<u64>, tok: &[u8]) -> Option<BuiltinOpt> {
    if rt::bytes::eq(tok, b"--help-all") && !option_declared(s, path, "help-all", OptKind::Long) {
        return Some(BuiltinOpt::Help(HelpLevel::All));
    }
    if rt::bytes::eq(tok, b"--completions")
        && !option_declared(s, path, "completions", OptKind::Long)
    {
        return Some(BuiltinOpt::Completions);
    }
    if rt::bytes::eq(tok, b"--help") && !option_declared(s, path, "help", OptKind::Long) {
        return Some(BuiltinOpt::Help(HelpLevel::Long));
    }
    if !s.version.is_empty()
        && rt::bytes::eq(tok, b"--version")
        && !option_declared(s, path, "version", OptKind::Long)
    {
        return Some(BuiltinOpt::Version);
    }
    None
}

/// The built-in the whole short token `tok` names on `path` (`-h`, or `-V` on a versioned spec).
pub(crate) fn builtin_short(s: &Spec, path: &Vec<u64>, tok: &[u8]) -> Option<BuiltinOpt> {
    if rt::bytes::eq(tok, b"-h") && !option_declared(s, path, "h", OptKind::Short) {
        return Some(BuiltinOpt::Help(HelpLevel::Short));
    }
    if !s.version.is_empty()
        && rt::bytes::eq(tok, b"-V")
        && !option_declared(s, path, "V", OptKind::Short)
    {
        return Some(BuiltinOpt::Version);
    }
    None
}

/// One argv token classified on the entered `path`, in exactly one place, so the matcher,
/// [[cli.prescan]] and [[cli.next_value_words_bytes]] read `--`, the built-ins, long tokens and
/// short clusters by the same rules and cannot drift. Past `--` every token is a `Word`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ArgvToken {
    /// `--`: every later token is a value.
    EndOfOpts,
    /// A built-in no argument on the path claims.
    Builtin(BuiltinOpt),
    /// An exact-token alias (`+i`, `-safe`) resolved before words and short clusters.
    Exact(u64),
    /// `--name` or `--name=value`, split in the token's own bytes; [[lookup_long]] resolves its
    /// name and [[take_of]] what it takes.
    Long(LongParts),
    /// `-abc`: a cluster of short units, each read by [[short_read]].
    Short,
    /// A subcommand's name, or an operand: [[cli_word]] places it.
    Word,
}

/// Classifies `tok` on `path`; `options` is `false` past `--`, where every token is a word.
/// Exact-token aliases beat words, short clusters, and built-ins on their own command, while a
/// strictly higher-precedence command's ordinary spelling still wins (`path` innermost to root,
/// then the innermost command's default-action chain), including an explicit named child
/// subcommand of the innermost entered command for `+`-prefixed aliases.
pub(crate) fn argv_token(
    s: &Spec,
    path: &Vec<u64>,
    tok: &[u8],
    options: bool,
    tok_is_utf8: bool,
    tok_str: &str,
) -> ArgvToken {
    if !options {
        return ArgvToken::Word;
    }
    let shape: CliShape = cli_shape(tok);
    if matches!(shape, CliShape::Separator) {
        return ArgvToken::EndOfOpts;
    }
    if let Some(arg) = lookup_exact_alias(s, path, tok) {
        let cur: u64 = path[path.len() - 1];
        let exact_cmd: u64 = s.args[arg as usize].cmd;
        let shadowed: bool = if exact_cmd == cur {
            false
        } else if matches!(shape, CliShape::Word) && !has_children(s, cur) {
            false
        } else if tok_is_utf8 {
            ordinary_claims_before(s, path, exact_cmd, tok, tok_str, shape)
        } else {
            match try_utf8_opt(tok) {
                Some(text) => ordinary_claims_before(s, path, exact_cmd, tok, &text, shape),
                None => false,
            }
        };
        if !shadowed {
            return ArgvToken::Exact(arg);
        }
    }
    match shape {
        CliShape::Separator => ArgvToken::EndOfOpts,
        CliShape::Long => match builtin_long(s, path, tok) {
            Some(which) => ArgvToken::Builtin(which),
            None => ArgvToken::Long(cli_long_parts(tok)),
        },
        CliShape::Short => match builtin_short(s, path, tok) {
            Some(which) => ArgvToken::Builtin(which),
            None => ArgvToken::Short,
        },
        CliShape::Word => ArgvToken::Word,
    }
}

/// What an option token asks of the words after it, decided once by [[take_of]] for the matcher,
/// [[cli.prescan]] and [[cli.next_value_words_bytes]].
#[derive(Clone, Copy, Debug)]
pub(crate) enum OptTake {
    /// A flag: no value. A long flag's inline `=value` is the matcher's to accept (`Toggle`) or
    /// refuse, and the pre-scan records it as given.
    Flag,
    /// A value carried in the token itself (`--name=v`, `-nv`); `more` later words complete it.
    Inline(u64),
    /// A `default_missing` option given bare: its fallback, and no word.
    Fallback,
    /// A value option given bare: the next `need` words.
    Words(u64),
}

/// What `a` takes when its token `carried` a value inline or not.
pub(crate) fn take_of(a: &Arg, carried: bool) -> OptTake {
    if !takes_value(a.kind) {
        return OptTake::Flag;
    }
    let arity: u64 = arg_arity(a);
    if carried {
        return OptTake::Inline(arity - 1);
    }
    if !a.opts.default_missing.is_empty() {
        return OptTake::Fallback;
    }
    OptTake::Words(arity)
}

/// The argv words after its token that `t` spends.
pub(crate) fn take_words(t: OptTake) -> u64 {
    match t {
        OptTake::Flag | OptTake::Fallback => 0,
        OptTake::Inline(more) => more,
        OptTake::Words(need) => need,
    }
}

/// One unit of a short cluster resolved on `path`, tried in one order: a declared short, the
/// built-in `-h` and `-V`, a `negate:` spelling, else nothing.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ShortRead {
    /// No whole UTF-8 character starts at the unit: the cluster ends here.
    Broken,
    /// A declared short option and what it takes; the rest of the cluster is its inline value.
    Opt { arg: u64, take: OptTake },
    /// An undeclared `-h`: the short help.
    Help,
    /// An undeclared `-V` on a versioned spec.
    Version,
    /// A `negate:` spelling (`-N`): that argument's off state.
    Negate(u64),
    /// A unit nothing on the path answers to.
    Unknown,
}

/// The unit at `at` in a short cluster: how it reads and the offset where the next unit starts.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShortStep {
    pub(crate) read: ShortRead,
    pub(crate) next: u64,
}

/// Resolves one already-sliced short unit `name` (ending at `next` inside a token of `tok_len`
/// bytes) against `path`.
pub(crate) fn resolve_short_unit(
    s: &Spec,
    path: &Vec<u64>,
    tok_len: u64,
    name: &str,
    next: u64,
) -> ShortStep {
    let read: ShortRead = if let Some(a) = lookup_option(s, path, name, OptKind::Short) {
        ShortRead::Opt {
            arg: a,
            take: take_of(&s.args[a as usize], next < tok_len),
        }
    } else if name == "h" {
        ShortRead::Help
    } else if name == "V" && !s.version.is_empty() {
        ShortRead::Version
    } else if let Some(neg) = lookup_negate(s, path, &rt::text(&[&"-", &name])) {
        ShortRead::Negate(neg)
    } else {
        ShortRead::Unknown
    };
    ShortStep { read, next }
}

/// Matches a multi-scalar single-dash `negate:` spelling (`-off`) at the start of a token,
/// respecting inner-scope ordinary shadowing (matching [[argv_token]] for exact aliases) and
/// ignoring `=`-bearing spellings.
pub(crate) fn lookup_exact_negate(
    s: &Spec,
    path: &Vec<u64>,
    tok: &[u8],
    tok_str: &str,
) -> Option<u64> {
    if tok_str.contains("=") {
        return None;
    }
    let Some(neg) = lookup_negate(s, path, tok_str) else {
        return None;
    };
    let neg_cmd: u64 = s.args[neg as usize].cmd;
    if neg_cmd == path[path.len() - 1]
        || !ordinary_claims_before(s, path, neg_cmd, tok, tok_str, CliShape::Short)
    {
        Some(neg)
    } else {
        None
    }
}

/// How a standalone option token resolves on a command path: as a positive option spelling or as
/// a negation (generated `--no-<name>` or explicit `opts.negate`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum OptionToken {
    None,
    Positive(u64),
    Negated(u64),
}

/// How this scanner resolves standalone option token `tok` on `path` (root to active command), or
/// `OptionToken.None` when a built-in, subcommand, or nothing claims it. Shared by help, usage,
/// and suggestions so rendered spellings cannot drift from parser precedence or polarity
/// (including exact-token aliases, short clusters, built-ins, and `opts.negate`).
pub(crate) fn resolve_option_token(s: &Spec, path: &Vec<u64>, tok: &str) -> OptionToken {
    if tok.is_empty() || path.is_empty() {
        return OptionToken::None;
    }
    let raw = tok.as_bytes();
    match argv_token(s, path, raw, true, true, tok) {
        ArgvToken::EndOfOpts | ArgvToken::Builtin(..) | ArgvToken::Word => OptionToken::None,
        ArgvToken::Exact(arg) => OptionToken::Positive(arg),
        ArgvToken::Long(parts) => {
            if parts.has_inline || parts.name_end <= parts.name_at {
                return OptionToken::None;
            }
            match lookup_long(
                s,
                path,
                &tok[parts.name_at as usize..parts.name_end as usize],
            ) {
                LongMatch::Direct(arg) => OptionToken::Positive(arg),
                LongMatch::Negated(arg) => OptionToken::Negated(arg),
                LongMatch::None => OptionToken::None,
            }
        }
        ArgvToken::Short => {
            let first_end: u64 = short_end(raw, 1);
            if first_end <= 1 {
                return OptionToken::None;
            }
            if first_end < raw.len() as u64 {
                return match lookup_exact_negate(s, path, raw, tok) {
                    Some(arg) => OptionToken::Negated(arg),
                    None => OptionToken::None,
                };
            }
            match resolve_short_unit(
                s,
                path,
                raw.len() as u64,
                &tok[1..first_end as usize],
                first_end,
            )
            .read
            {
                ShortRead::Opt { arg, .. } => OptionToken::Positive(arg),
                ShortRead::Negate(arg) => OptionToken::Negated(arg),
                ShortRead::Broken | ShortRead::Help | ShortRead::Version | ShortRead::Unknown => {
                    OptionToken::None
                }
            }
        }
    }
}

/// Whether standalone token `tok` resolves positively to `ai`'s command scope on `path`
/// (preserving same-command duplicate declarations such as `spec_tests`'s `kebab case names`,
/// while dropping spellings won by another scope, a negation, a built-in, or a subcommand).
pub(crate) fn arg_owns_token(s: &Spec, path: &Vec<u64>, ai: u64, tok: &str) -> bool {
    match resolve_option_token(s, path, tok) {
        OptionToken::Positive(owner) => {
            owner == ai || s.args[owner as usize].cmd == s.args[ai as usize].cmd
        }
        OptionToken::Negated(..) | OptionToken::None => false,
    }
}

/// Whether standalone token `tok` resolves positively specifically to argument `ai` on `path`.
pub(crate) fn arg_owns_positive(s: &Spec, path: &Vec<u64>, ai: u64, tok: &str) -> bool {
    match resolve_option_token(s, path, tok) {
        OptionToken::Positive(owner) => owner == ai,
        OptionToken::Negated(..) | OptionToken::None => false,
    }
}

/// Whether standalone token `tok` resolves as a negation specifically to argument `ai` on `path`
/// (used for explicit `opts.negate` and generated `--no-<name>` negations).
pub(crate) fn arg_owns_negate(s: &Spec, path: &Vec<u64>, ai: u64, tok: &str) -> bool {
    match resolve_option_token(s, path, tok) {
        OptionToken::Negated(owner) => owner == ai,
        OptionToken::Positive(_) | OptionToken::None => false,
    }
}

/// Whether inline `--<name>=value` resolves directly to argument `ai` on `path` via
/// [[lookup_long]], so whole-token exact aliases do not mask an unshadowed inline long option.
pub(crate) fn arg_owns_inline(s: &Spec, path: &Vec<u64>, ai: u64, name: &str) -> bool {
    if name.is_empty() || name.contains("=") {
        return false;
    }
    match lookup_long(s, path, name) {
        LongMatch::Direct(owner) => owner == ai,
        LongMatch::Negated(_) | LongMatch::None => false,
    }
}

/// Reads the unit at `at` in the cluster `tok`, cut by [[short_end]] so a `str` cluster and a
/// raw-byte one read a multi-byte unit the same way.
pub(crate) fn short_read(s: &Spec, path: &Vec<u64>, tok: &[u8], at: u64) -> ShortStep {
    let next: u64 = short_end(tok, at);
    if at == 1 && next > at && next < tok.len() as u64 {
        if let Some(full) = try_utf8_opt(tok) {
            if let Some(neg) = lookup_exact_negate(s, path, tok, &full) {
                return ShortStep {
                    read: ShortRead::Negate(neg),
                    next: tok.len() as u64,
                };
            }
        }
    }
    let unit: Option<Str> = if next > at {
        try_utf8_opt(&tok[at as usize..next as usize])
    } else {
        None
    };
    let Some(name) = &unit else {
        return ShortStep {
            read: ShortRead::Broken,
            next,
        };
    };
    resolve_short_unit(s, path, tok.len() as u64, name, next)
}

/// Reads the unit at `at` in `tok`, skipping UTF-8 re-validation when `tok_is_utf8` holds.
pub(crate) fn short_read_tok(
    s: &Spec,
    path: &Vec<u64>,
    tok: &[u8],
    tok_is_utf8: bool,
    tok_str: &str,
    at: u64,
) -> ShortStep {
    if !tok_is_utf8 {
        return short_read(s, path, tok, at);
    }
    let w: u64 = if at < tok.len() as u64 {
        utf8_char_width(tok[at as usize])
    } else {
        0
    };
    let next: u64 = if w > 0 && at + w <= tok.len() as u64 {
        at + w
    } else {
        at
    };
    if next == at {
        return ShortStep {
            read: ShortRead::Broken,
            next,
        };
    }
    if at == 1 && next < tok.len() as u64 {
        if let Some(neg) = lookup_exact_negate(s, path, tok, tok_str) {
            return ShortStep {
                read: ShortRead::Negate(neg),
                next: tok.len() as u64,
            };
        }
    }
    resolve_short_unit(
        s,
        path,
        tok.len() as u64,
        &tok_str[at as usize..next as usize],
        next,
    )
}

/// Whether an unclaimed first unit makes its whole short-looking token an operand: the
/// positional it would fill, or the default action's first, accepts hyphen values (`-7`).
/// [[cli_word]] then places it, as it places any word.
pub(crate) fn hyphen_operand(
    s: &Spec,
    cmd: u64,
    pos: &Vec<u64>,
    next_pos: u64,
    tok: &[u8],
    at: u64,
) -> bool {
    at == 1 && hyphens_here(s, cmd, pos, next_pos, tok[1])
}

/// How a word moves the reader: the command it enters (a child it names, or the default action
/// the command routes into), the commands that path gained, the positionals where it landed, the
/// positional it fills, and whether that positional absorbs every later word.
#[derive(Clone, Debug)]
pub(crate) struct WordStep {
    pub(crate) cmd: u64,
    pub(crate) gained: Vec<u64>,
    pub(crate) named: bool,
    pub(crate) pos: Vec<u64>,
    pub(crate) next_pos: u64,
    pub(crate) operand: Option<u64>,
    pub(crate) absorb: bool,
}

/// Reads `tok` as a word at `cmd`: the child it names, else the default action the command
/// routes into (`lens --serve` is `lens open --serve`), else where it stands. `allow_child` is
/// `false` past `--`, where a word is always an operand. `pos` and `next_pos` come back where the
/// word leaves the reader, so a named child never spends a positional.
pub(crate) fn cli_word(
    s: &Spec,
    cmd: u64,
    pos: Vec<u64>,
    next_pos: u64,
    tok: &str,
    allow_child: bool,
) -> WordStep {
    let mut cur: u64 = cmd;
    let mut ps: Vec<u64> = pos;
    let mut at: u64 = next_pos;
    let mut gained: Vec<u64> = Vec::new();
    let mut named: bool = false;
    let into: u64 = if allow_child {
        child_index(s, cur, tok).unwrap_or(cur)
    } else {
        cur
    };
    if into != cur {
        named = true;
        cur = into;
        gained.push(cur);
        ps = positionals(s, cur);
        at = 0;
    } else {
        while at >= ps.len() as u64 {
            let def: u64 = default_child(s, cur);
            if def == cur {
                break;
            }
            cur = def;
            gained.push(cur);
            ps = positionals(s, cur);
            at = 0;
        }
    }
    let operand: Option<u64> = if !named && at < ps.len() as u64 {
        Some(ps[at as usize])
    } else {
        None
    };
    let absorb: bool = if !named && at < ps.len() as u64 {
        s.args[ps[at as usize] as usize].opts.trailing_var_arg
    } else {
        false
    };
    let mut following: u64 = at;
    if !named && at < ps.len() as u64 && !repeats(s.args[ps[at as usize] as usize].kind) {
        following = at + 1;
    }
    WordStep {
        cmd: cur,
        gained,
        named,
        pos: ps,
        next_pos: following,
        operand,
        absorb,
    }
}

/// One UTF-8 character's byte length from its leading byte, or `0` for a byte no sequence starts.
pub(crate) fn utf8_char_width(b0: u8) -> u64 {
    if b0 < 0x80 {
        1
    } else if (b0 & 0xE0) == 0xC0 {
        2
    } else if (b0 & 0xF0) == 0xE0 {
        3
    } else if (b0 & 0xF8) == 0xF0 {
        4
    } else {
        0
    }
}

/// The offset just after the short unit at `at` in the cluster `tok`: one whole character, so `-é`
/// is one unit and [[short_read]] cuts every cluster, `str` or raw bytes, at character
/// boundaries. A broken or truncated sequence ends the cluster, and `at` comes back unchanged.
pub(crate) fn short_end(tok: &[u8], at: u64) -> u64 {
    if at >= tok.len() as u64 {
        return at;
    }
    let w: u64 = utf8_char_width(tok[at as usize]);
    if w == 0 || at + w > tok.len() as u64 {
        return at;
    }
    if rt::bytes::is_valid_utf8(&tok[at as usize..(at + w) as usize]) {
        at + w
    } else {
        at
    }
}

/// The first index of `needle` in `slice`.
pub(crate) fn find_byte_eq(slice: &[u8], needle: u8) -> Option<u64> {
    for i in 0..slice.len() as u64 {
        if slice[i as usize] == needle {
            return Some(i);
        }
    }
    None
}

/// Steps over value tokens in raw OS argv bytes without decoding inline non-UTF-8 values
/// (`--file=<RAW>` or `-f<RAW>`), for pre-scans and callers of [[cli.prescan]]. Reads `token`
/// through [[argv_token]], the classifier the matcher uses.
pub fn next_value_words_bytes(s: &Spec, token: &[u8]) -> u64 {
    let path: Vec<u64> = vec![ROOT_CMD.id as u64];
    match argv_token(s, &path, token, true, false, "") {
        ArgvToken::Builtin(which) => builtin_words(which),
        ArgvToken::Exact(arg) => take_words(take_of(&s.args[arg as usize], false)),
        ArgvToken::Long(parts) => {
            let Some(name) = try_utf8_opt(&token[parts.name_at as usize..parts.name_end as usize])
            else {
                return 0;
            };
            match lookup_long(s, &path, &name) {
                LongMatch::Direct(a) => take_words(take_of(&s.args[a as usize], parts.has_inline)),
                LongMatch::Negated(..) | LongMatch::None => 0,
            }
        }
        // The first unit that takes a value decides, reading the rest of the cluster as its
        // value when any remains; a unit naming nothing ends the cluster.
        ArgvToken::Short => {
            let mut j: u64 = 1;
            loop {
                if j >= token.len() as u64 {
                    break 0;
                }
                let unit: ShortStep = short_read(s, &path, token, j);
                match unit.read {
                    ShortRead::Opt { take, .. } => {
                        if matches!(take, OptTake::Flag) {
                            {
                                j = unit.next;
                                continue;
                            };
                        } else {
                            break take_words(take);
                        }
                    }
                    ShortRead::Help | ShortRead::Version | ShortRead::Negate(..) => {
                        j = unit.next;
                        continue;
                    }
                    ShortRead::Broken | ShortRead::Unknown => break 0,
                }
            }
        }
        ArgvToken::EndOfOpts | ArgvToken::Word => 0,
    }
}

/// Shared stepping state driving both [[cli.prescan]] and the full matcher through [[step_argv]].
#[derive(Clone, Debug)]
pub(crate) struct StepState {
    pub(crate) feed: ArgvFeed,
    pub(crate) path: Vec<u64>,
    pub(crate) cmd: u64,
    pub(crate) pos: Vec<u64>,
    pub(crate) next_pos: u64,
    pub(crate) mode: ArgMode,
    pub(crate) owed: u64,
    /// Byte offset of the next unread unit inside the current short cluster, or `0` when a fresh
    /// token must be pulled from `feed`.
    pub(crate) short_at: u64,
    /// Whether the remaining units of the current short cluster were already validated after a
    /// built-in `-h` or `-V`, avoiding repeated tail scans in `-hhh...` clusters.
    pub(crate) short_tail_checked: bool,
}

/// Builds the initial [[StepState]] positioned at the root command of `s`.
pub(crate) fn step_state_new(s: &Spec) -> StepState {
    StepState {
        feed: ArgvFeed {
            injected: Vec::new(),
            deferred: Vec::new(),
            left: EXPAND_BUDGET,
            next: 0,
        },
        path: vec![0],
        cmd: 0,
        pos: positionals(s, 0),
        next_pos: 0,
        mode: ArgMode::Options,
        owed: 0,
        short_at: 0,
        short_tail_checked: false,
    }
}

/// Compact summary of how [[advance_word]] moved `StepState`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WordOutcome {
    pub(crate) named: bool,
    pub(crate) operand: Option<u64>,
    pub(crate) absorb: bool,
}

/// Result of advancing `StepState`'s token feed before calling [[step_argv]].
#[derive(Clone, Debug)]
pub(crate) enum FeedStep {
    /// A short cluster is already mid-token at `st.short_at`; keep stepping the current token.
    Ready,
    Done,
    Budget,
    Injected(Str),
    Arg(u64),
}

/// One resolved unit emitted by [[step_argv]] for both [[cli.prescan]] and the full matcher.
/// Carries only offsets into the caller's current token so stepping never copies `str` or `Bytes`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum StepEvent {
    ValueWord,
    EndOfOpts,
    Builtin(BuiltinOpt),
    ExactFlag {
        arg: u64,
        budget_ok: bool,
    },
    ExactOpt {
        arg: u64,
        take: OptTake,
    },
    LongEmpty,
    LongBadUtf8(LongParts),
    LongFlag {
        arg: u64,
        parts: LongParts,
        budget_ok: bool,
    },
    LongOpt {
        arg: u64,
        parts: LongParts,
        take: OptTake,
    },
    LongNegated {
        arg: u64,
        parts: LongParts,
    },
    LongUnknown(LongParts),
    ShortFlag {
        arg: u64,
        at: u64,
        next: u64,
        budget_ok: bool,
    },
    ShortOpt {
        arg: u64,
        at: u64,
        next: u64,
        take: OptTake,
    },
    ShortNegate {
        arg: u64,
        at: u64,
        next: u64,
    },
    ShortHelp,
    ShortVersion,
    ShortBroken {
        at: u64,
        next: u64,
    },
    ShortUnknown {
        at: u64,
        next: u64,
    },
    Word {
        outcome: WordOutcome,
        mode: ArgMode,
    },
}

/// Releases deferred short-cluster expansions when idle and pulls the next token when no short
/// cluster is in progress.
pub(crate) fn advance_feed(st: &mut StepState, total_args: u64) -> FeedStep {
    if st.short_at > 0 {
        return FeedStep::Ready;
    }
    if st.owed == 0 && !feed_release(&mut st.feed) {
        return FeedStep::Budget;
    }
    match feed_pull_slot(&mut st.feed, total_args) {
        Pulled::Done => FeedStep::Done,
        Pulled::Injected(text) => FeedStep::Injected(text),
        Pulled::Arg(idx) => FeedStep::Arg(idx),
    }
}

/// Applies [[cli_word]] to `st`, moving `st.pos` in and updating `cmd`, `path`, `pos`, `next_pos`.
pub(crate) fn advance_word(
    s: &Spec,
    st: &mut StepState,
    tok: &str,
    allow_child: bool,
) -> WordOutcome {
    let prev_pos: Vec<u64> = std::mem::take(&mut st.pos);
    let step: WordStep = cli_word(s, st.cmd, prev_pos, st.next_pos, tok, allow_child);
    st.cmd = step.cmd;
    for &c in step.gained.iter() {
        st.path.push(c);
    }
    st.pos = step.pos;
    st.next_pos = step.next_pos;
    WordOutcome {
        named: step.named,
        operand: step.operand,
        absorb: step.absorb,
    }
}

/// Whether a directly matched long flag triggers `opts.expand`: bare flags always expand, while an
/// inline `=value` expands only for [[cli.Kind.Toggle]] with exact `true`.
pub(crate) fn long_flag_expands(a: &Arg, tok: &[u8], parts: LongParts) -> bool {
    if !parts.has_inline {
        return true;
    }
    matches!(a.kind, Kind::Toggle)
        && rt::bytes::eq(&tok[parts.inline_at as usize..tok.len()], b"true")
}

pub(crate) fn resolve_long(
    s: &Spec,
    st: &mut StepState,
    tok: &[u8],
    parts: LongParts,
    name: &str,
) -> StepEvent {
    match lookup_long(s, &st.path, name) {
        LongMatch::Direct(arg) => {
            let take: OptTake = take_of(&s.args[arg as usize], parts.has_inline);
            if matches!(take, OptTake::Flag) {
                let budget_ok = if long_flag_expands(&s.args[arg as usize], tok, parts) {
                    feed_inject(&mut st.feed, &s.args[arg as usize].opts.expand)
                } else {
                    true
                };
                StepEvent::LongFlag {
                    arg,
                    parts,
                    budget_ok,
                }
            } else {
                st.owed = take_words(take);
                StepEvent::LongOpt { arg, parts, take }
            }
        }
        LongMatch::Negated(arg) => StepEvent::LongNegated { arg, parts },
        LongMatch::None => StepEvent::LongUnknown(parts),
    }
}

pub(crate) fn step_long(
    s: &Spec,
    st: &mut StepState,
    tok: &[u8],
    tok_is_utf8: bool,
    tok_str: &str,
    parts: LongParts,
) -> StepEvent {
    if parts.name_end == parts.name_at {
        return StepEvent::LongEmpty;
    }
    if tok_is_utf8 {
        return resolve_long(
            s,
            st,
            tok,
            parts,
            &tok_str[parts.name_at as usize..parts.name_end as usize],
        );
    }
    match try_utf8_opt(&tok[parts.name_at as usize..parts.name_end as usize]) {
        Some(name) => resolve_long(s, st, tok, parts, &name),
        None => StepEvent::LongBadUtf8(parts),
    }
}

/// Validates the unread tail of a short cluster starting at `from` after a built-in `-h` or `-V`,
/// returning the first broken or unknown unit and stopping once a declared value-taking option
/// claims the rest of the token as its inline value.
pub(crate) fn short_cluster_bad_tail(
    s: &Spec,
    path: &Vec<u64>,
    tok: &[u8],
    tok_is_utf8: bool,
    tok_str: &str,
    from: u64,
) -> Option<StepEvent> {
    {
        let mut j: u64 = from;
        loop {
            if j >= tok.len() as u64 {
                return None;
            }
            let unit: ShortStep = short_read_tok(s, path, tok, tok_is_utf8, tok_str, j);
            match unit.read {
                ShortRead::Opt { take, .. } => {
                    if matches!(take, OptTake::Flag) {
                        {
                            j = unit.next;
                            continue;
                        };
                    } else {
                        return None;
                    }
                }
                ShortRead::Help | ShortRead::Version | ShortRead::Negate(..) => {
                    j = unit.next;
                    continue;
                }
                ShortRead::Broken => {
                    return Some(StepEvent::ShortBroken {
                        at: j,
                        next: unit.next,
                    });
                }
                ShortRead::Unknown => {
                    return Some(StepEvent::ShortUnknown {
                        at: j,
                        next: unit.next,
                    });
                }
            }
        }
    }
}

pub(crate) fn step_short_unit(
    s: &Spec,
    st: &mut StepState,
    tok: &[u8],
    tok_is_utf8: bool,
    tok_str: &str,
    at: u64,
) -> StepEvent {
    if at == 1 {
        st.short_tail_checked = false;
    }
    let unit: ShortStep = short_read_tok(s, &st.path, tok, tok_is_utf8, tok_str, at);
    let next: u64 = unit.next;
    let more: u64 = if next < tok.len() as u64 { next } else { 0 };
    if (matches!(unit.read, ShortRead::Broken) || matches!(unit.read, ShortRead::Unknown))
        && hyphen_operand(s, st.cmd, &st.pos, st.next_pos, tok, at)
    {
        st.short_at = 0;
        let outcome: WordOutcome = advance_word(s, st, "", false);
        if outcome.absorb {
            st.mode = ArgMode::Trailing;
        }
        return StepEvent::Word {
            outcome,
            mode: ArgMode::Options,
        };
    }
    match unit.read {
        ShortRead::Broken => {
            st.short_at = 0;
            StepEvent::ShortBroken { at, next }
        }
        ShortRead::Unknown => {
            st.short_at = 0;
            StepEvent::ShortUnknown { at, next }
        }
        ShortRead::Help | ShortRead::Version => {
            if !st.short_tail_checked && more != 0 {
                if let Some(bad) =
                    short_cluster_bad_tail(s, &st.path, tok, tok_is_utf8, tok_str, more)
                {
                    st.short_at = 0;
                    return bad;
                }
                st.short_tail_checked = true;
            }
            st.short_at = more;
            if matches!(unit.read, ShortRead::Help) {
                StepEvent::ShortHelp
            } else {
                StepEvent::ShortVersion
            }
        }
        ShortRead::Negate(arg) => {
            st.short_at = more;
            StepEvent::ShortNegate { arg, at, next }
        }
        ShortRead::Opt { arg, take } => match take {
            OptTake::Flag => {
                let budget_ok: bool = feed_defer(&mut st.feed, &s.args[arg as usize].opts.expand);
                st.short_at = more;
                StepEvent::ShortFlag {
                    arg,
                    at,
                    next,
                    budget_ok,
                }
            }
            OptTake::Inline(..) | OptTake::Fallback | OptTake::Words(..) => {
                st.short_at = 0;
                st.owed = take_words(take);
                StepEvent::ShortOpt {
                    arg,
                    at,
                    next,
                    take,
                }
            }
        },
    }
}

pub(crate) fn step_word(
    s: &Spec,
    st: &mut StepState,
    tok: &[u8],
    tok_is_utf8: bool,
    tok_str: &str,
) -> StepEvent {
    let mode: ArgMode = st.mode;
    let outcome: WordOutcome = if !matches!(mode, ArgMode::Options) {
        advance_word(s, st, "", false)
    } else if tok_is_utf8 {
        advance_word(s, st, tok_str, true)
    } else if !has_children(s, st.cmd) {
        advance_word(s, st, "", false)
    } else {
        match try_utf8_opt(tok) {
            Some(w) => advance_word(s, st, &w, true),
            None => advance_word(s, st, "", false),
        }
    };
    if outcome.absorb && matches!(mode, ArgMode::Options) {
        st.mode = ArgMode::Trailing;
    }
    StepEvent::Word { outcome, mode }
}

/// Steps one unit (a pending value word, the next unit of an active short cluster, or a fresh
/// argv token) on `st`. Both [[cli.prescan]] and the full matcher drive this single machine.
pub(crate) fn step_argv(
    s: &Spec,
    st: &mut StepState,
    tok: &[u8],
    tok_is_utf8: bool,
    tok_str: &str,
) -> StepEvent {
    if st.short_at > 0 {
        return {
            let at = st.short_at;
            step_short_unit(s, st, tok, tok_is_utf8, tok_str, at)
        };
    }
    if st.owed > 0 {
        st.owed -= 1;
        return StepEvent::ValueWord;
    }
    match argv_token(
        s,
        &st.path,
        tok,
        matches!(st.mode, ArgMode::Options),
        tok_is_utf8,
        tok_str,
    ) {
        ArgvToken::EndOfOpts => {
            st.mode = ArgMode::AfterDoubleDash;
            StepEvent::EndOfOpts
        }
        ArgvToken::Builtin(which) => {
            st.owed = builtin_words(which);
            StepEvent::Builtin(which)
        }
        ArgvToken::Exact(arg) => {
            let take: OptTake = take_of(&s.args[arg as usize], false);
            if matches!(take, OptTake::Flag) {
                let budget_ok: bool = feed_inject(&mut st.feed, &s.args[arg as usize].opts.expand);
                StepEvent::ExactFlag { arg, budget_ok }
            } else {
                st.owed = take_words(take);
                StepEvent::ExactOpt { arg, take }
            }
        }
        ArgvToken::Long(parts) => step_long(s, st, tok, tok_is_utf8, tok_str, parts),
        ArgvToken::Short => step_short_unit(s, st, tok, tok_is_utf8, tok_str, 1),
        ArgvToken::Word => step_word(s, st, tok, tok_is_utf8, tok_str),
    }
}
