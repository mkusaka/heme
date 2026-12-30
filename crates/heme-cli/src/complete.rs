//! `std/cli/complete.blood`.
use crate::*;

/// A shell whose completion script [[cli.complete]] can emit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    /// A bash function registered with `complete -F`.
    Bash,
    /// A zsh `_arguments` file with `#compdef`.
    Zsh,
    /// A fish list of `complete` entries.
    Fish,
}
rt::shown_piece!(Shell);
impl std::fmt::Display for Shell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Shell::Bash => f.write_str("Shell.Bash"),
            Shell::Zsh => f.write_str("Shell.Zsh"),
            Shell::Fish => f.write_str("Shell.Fish"),
        }
    }
}

/// The shell `--completions` names: `bash`, `zsh` or `fish`, or `.None` for anything else.
pub(crate) fn parse_shell(text: &str) -> Option<Shell> {
    if text == "bash" {
        Some(Shell::Bash)
    } else if text == "zsh" {
        Some(Shell::Zsh)
    } else if text == "fish" {
        Some(Shell::Fish)
    } else {
        None
    }
}

/// What a shell should offer as an option's value besides its own file completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CompleteKind {
    /// No hint: the shell completes files (bash's `-o default`, zsh's `_files`, fish's `-F`).
    Auto,
    /// Accepted values, listed in [[cli.ArgHint.words]].
    Words,
    /// Existing files.
    Files,
    /// Existing directories.
    Dirs,
    /// Nothing (a value the shell cannot guess, such as a free-form name).
    None,
}
rt::shown_piece!(CompleteKind);
impl std::fmt::Display for CompleteKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompleteKind::Auto => f.write_str("CompleteKind.Auto"),
            CompleteKind::Words => f.write_str("CompleteKind.Words"),
            CompleteKind::Files => f.write_str("CompleteKind.Files"),
            CompleteKind::Dirs => f.write_str("CompleteKind.Dirs"),
            CompleteKind::None => f.write_str("CompleteKind.None"),
        }
    }
}

/// One argument's value completion, resolved from the argument itself: its `complete:` text when
/// it has one, else the `choices()` its value type declares, else the shell's own file completion.
#[derive(Clone, Debug)]
pub(crate) struct ArgHint {
    /// Which completion to offer.
    pub(crate) kind: CompleteKind,
    /// The accepted values when `kind` is `Words`.
    pub(crate) words: Vec<Str>,
}

pub(crate) const CMPL_CTRL: ByteSet = rt::ByteSet::ascii_ctrl_or(&[127]);

pub(crate) const CMPL_ZDESC: ByteSet = rt::ByteSet::of(b"\\:[]");

pub(crate) const CMPL_ZWORD: ByteSet =
    rt::ByteSet::of(b"\\ \t'\"`()[]:;&|<>*?#!~{}=").union(rt::ByteSet::of(&[36]));

pub(crate) const CMPL_FISH: ByteSet = rt::ByteSet::of(b"\\'\n");

pub(crate) const CMPL_FISH_EVAL: ByteSet =
    rt::ByteSet::of(b"\\'\"(); &|\n\r\t<>`*?[]{}~#").union(rt::ByteSet::of(&[36]));

#[derive(Clone, Copy, Debug)]
pub(crate) enum CmplEsc {
    Drop,
    Backslash,
    Fish,
    FishEval,
}

pub(crate) fn cmpl_escape(text: &str, set: ByteSet, slack: u64, mode: CmplEsc) -> Str {
    let Some(first) = set.find_first(text.as_bytes(), 0) else {
        return rt::owned(&text);
    };
    let mut out: Str = Str::with_capacity((text.len() as u64 + slack) as usize);
    let mut run: u64 = 0;
    let mut hit: u64 = first;
    loop {
        if hit > run {
            out.push_str(&text[run as usize..hit as usize]);
        }
        let c: u8 = text.as_bytes()[hit as usize];
        if c < 128 {
            match mode {
                CmplEsc::Drop => {}
                CmplEsc::Backslash => {
                    rt::text::push_byte(&mut out, b'\\');
                    rt::text::push_byte(&mut out, c);
                }
                CmplEsc::Fish => {
                    if c == b'\\' {
                        out.push_str("\\\\");
                    } else if c == b'\'' {
                        out.push_str("\\'");
                    } else {
                        out.push_str("\\n");
                    }
                }
                CmplEsc::FishEval => {
                    if c == b'\\' {
                        out.push_str("\\\\\\\\");
                    } else if c == b'\'' {
                        out.push_str("\\\\\\'");
                    } else if c == b'\n' {
                        out.push_str("\\\\\\n");
                    } else {
                        out.push_str("\\\\");
                        rt::text::push_byte(&mut out, c);
                    }
                }
            }
        }
        run = hit + 1;
        match set.find_first(text.as_bytes(), run) {
            Some(next) => {
                hit = next;
            }
            None => break,
        }
    }
    if run < text.len() as u64 {
        out.push_str(&text[run as usize..text.len()]);
    }
    out
}

/// `name` as a shell function identifier: `_<name>_complete`, every other byte folded to `_`.
pub(crate) fn cmpl_ident(name: &str) -> Str {
    let bs = name.as_bytes();
    let n: u64 = bs.len() as u64;
    let clean: bool = 'find_2: {
        for i in 0..n {
            let c: u8 = bs[i as usize];
            if !((c >= b'a' && c <= b'z')
                || (c >= b'A' && c <= b'Z')
                || (c >= b'0' && c <= b'9')
                || c == b'_')
            {
                break 'find_2 false;
            }
        }
        true
    };
    let mut out: Str = Str::with_capacity((n + 10) as usize);
    out.push_str("_");
    if clean {
        out.push_str(name);
    } else {
        for i in 0..n {
            let c: u8 = bs[i as usize];
            if c < 128
                && ((c >= b'a' && c <= b'z')
                    || (c >= b'A' && c <= b'Z')
                    || (c >= b'0' && c <= b'9')
                    || c == b'_')
            {
                rt::text::push_byte(&mut out, c);
            } else {
                out.push_str("_");
            }
        }
    }
    out.push_str("_complete");
    out
}

/// `text` inside single quotes for bash or zsh: `'` closes, escapes and reopens the quote.
pub(crate) fn cmpl_squote(text: &str) -> Str {
    let bs = text.as_bytes();
    if rt::bytes::find_byte(bs, 0, bs.len() as u64, 39) == bs.len() as u64 {
        return rt::text(&[&"'", &text, &"'"]);
    }
    rt::text(&[&"'", &rt::text::replace(text, "'", "'\\''"), &"'"])
}

/// `text` for a `#` comment header: control bytes (a newline above all) are dropped, so a
/// program name that carries one can never end the comment and let the rest of it run as a shell
/// command. Only ASCII bytes are dropped, so slicing at those indices keeps UTF-8 scalars intact.
pub(crate) fn cmpl_comment(text: &str) -> Str {
    cmpl_escape(text, CMPL_CTRL, 0, CmplEsc::Drop)
}

/// A zsh `_arguments` description body or name, or a `_describe` entry's name: `]` ends a
/// description, `:` separates an entry's name from its description, and `\` escapes, so each is
/// backslash-escaped (a quote is the shell's problem, and [[cli.cmpl_squote]] handles it). Only
/// ASCII bytes are escaped, so UTF-8 runs are copied whole.
pub(crate) fn cmpl_zdesc(text: &str) -> Str {
    cmpl_escape(text, CMPL_ZDESC, 4, CmplEsc::Backslash)
}

/// One word of a zsh `:(a b c)` action list, backslash-escaped: `_arguments` splits the list on
/// whitespace and reads `:`, `]` and `(` as its own syntax, so a space, a quote, a `$`, a
/// backtick or a shell metacharacter must never reach it unquoted. Only ASCII bytes are escaped,
/// so UTF-8 runs are copied whole.
pub(crate) fn cmpl_zword(text: &str) -> Str {
    cmpl_escape(text, CMPL_ZWORD, 4, CmplEsc::Backslash)
}

/// `text` inside fish single quotes: `\` and `'` are escaped and a newline becomes `\n`; only
/// ASCII bytes are escaped, so UTF-8 runs are copied whole.
pub(crate) fn cmpl_fish(text: &str) -> Str {
    cmpl_escape(text, CMPL_FISH, 4, CmplEsc::Fish)
}

/// `text` as the body of a fish `-a` word or `-n` condition: fish parses those strings again
/// when the user asks for completions, so a `(` would start a subshell, a `$` would expand a
/// variable, a `;`, `&`, `|` or a newline would end the word and start a new command, and a
/// space or tab would split it in two. Emits the inner backslash-escape combined with
/// [[cli.cmpl_fish]] single-quote escaping in one pass; UTF-8 runs are copied whole.
pub(crate) fn cmpl_fish_eval(text: &str) -> Str {
    cmpl_escape(text, CMPL_FISH_EVAL, 8, CmplEsc::FishEval)
}

/// The fish `-n` condition that requires subcommand `name`: the name is escaped by
/// [[cli.cmpl_fish_eval]] so a TAB-time evaluation cannot run `(id)`, expand `$HOME` or split
/// `a;id` into a second command.
pub(crate) fn cmpl_fish_cond(name: &str) -> Str {
    rt::text(&[&"__fish_seen_subcommand_from ", &cmpl_fish_eval(name)])
}

/// `v` with `x` appended unless already present, preserving insertion order. Spills membership
/// checks into `seen` once `v` exceeds 16 entries.
pub(crate) fn cmpl_push_seen(v: &mut Vec<Str>, seen: &mut Set<Str>, x: &str) {
    if !seen.is_empty() {
        if !seen.contains(x) {
            let _ = seen.insert(rt::owned(&x));
            v.push(rt::owned(&x));
        }
        return;
    }
    if v.iter().any(|item__| item__ == x) {
        return;
    }
    if v.len() >= 16 {
        seen.reserve(v.len() as u64 + 1);
        for held in v.iter() {
            let _ = seen.insert(rt::owned(&held));
        }
        let _ = seen.insert(rt::owned(&x));
    }
    v.push(rt::owned(&x));
}

/// `v` with `x` appended unless it already holds one (small per-option alias lists).
pub(crate) fn cmpl_push(v: &mut Vec<Str>, x: &str) {
    if !v.iter().any(|item__| item__ == x) {
        v.push(rt::owned(&x));
    }
}

/// One value-taking option active at a command, carrying its unshadowed standalone spellings and
/// its inline `--name` spellings (resolved separately via [[lookup_long]]).
#[derive(Clone, Debug)]
pub(crate) struct ActiveOption {
    pub(crate) arg: u64,
    pub(crate) spellings: Vec<Str>,
    pub(crate) inline: Vec<Str>,
}

/// Command-line token spelled by `alias` (verbatim for exact-token aliases, else `--<alias>`).
pub(crate) fn cmpl_alias_token(alias: &str) -> Str {
    if is_exact_alias(alias) {
        rt::owned(&alias)
    } else {
        rt::text(&[&"--", &alias])
    }
}

/// Generated `no-<name>` names (without leading `--`) that `scan.blood` resolves as negations
/// of `s.args[ai]` on `path`: its long name and each bare alias, skipping empty names, `no-`
/// names, exact-token aliases, and spellings owned by another argument on `path`.
pub(crate) fn cmpl_negated_names(s: &Spec, path: &Vec<u64>, ai: u64) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::new();
    let ArgForm::Flag {
        long,
        negatable: true,
        aliases,
        ..
    } = &s.args[ai as usize].form
    else {
        return out;
    };
    if !long.is_empty()
        && !long.starts_with("no-")
        && arg_owns_negate(s, path, ai, &rt::text(&[&"--no-", &long]))
    {
        cmpl_push(&mut out, &rt::text(&[&"no-", &long]));
    }
    for alias in aliases.iter() {
        if !alias.is_empty()
            && !is_exact_alias(alias)
            && !alias.starts_with("no-")
            && arg_owns_negate(s, path, ai, &rt::text(&[&"--no-", &alias]))
        {
            cmpl_push(&mut out, &rt::text(&[&"no-", &alias]));
        }
    }
    out
}

/// Owned explicit `opts.negate` tokens (with leading dashes) that `scan.blood` resolves to
/// `s.args[ai]` on `path`, de-duplicated in declaration order.
pub(crate) fn cmpl_explicit_negates(s: &Spec, path: &Vec<u64>, ai: u64) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::new();
    for neg in s.args[ai as usize].opts.negate.iter() {
        if !neg.is_empty() && arg_owns_negate(s, path, ai, neg) {
            cmpl_push(&mut out, neg);
        }
    }
    out
}

/// All owned negation tokens (with leading dashes) for `s.args[ai]` on `path`: generated `--no-`
/// forms from [[cmpl_negated_names]] followed by [[cmpl_explicit_negates]], de-duplicated in order.
pub(crate) fn cmpl_negated_tokens(s: &Spec, path: &Vec<u64>, ai: u64) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::new();
    for neg in cmpl_negated_names(s, path, ai).iter() {
        cmpl_push(&mut out, &rt::text(&[&"--", &neg]));
    }
    for neg in cmpl_explicit_negates(s, path, ai).iter() {
        cmpl_push(&mut out, neg);
    }
    out
}

/// Every word a shell may offer at command `cmd` (including unshadowed inherited ancestor options
/// and its `default_child` chain): its visible short and long flags, aliases, owned negation
/// forms, and child command names, plus `-h`/`--help` and, at the root, `-V`/`--version` when the
/// spec has one and no spelling in `cmd`, an ancestor, or its `default_child` chain claims it.
pub(crate) fn complete_words(s: &Spec, cmd: CmdId) -> Vec<Str> {
    let c: u64 = cmd.id as u64;
    let mut out: Vec<Str> = Vec::new();
    let mut seen: Set<Str> = rt::Set::new();
    let path = cmd_path_ids(s, c);
    for &idx in cmpl_cmd_named(s, c).iter() {
        let a = &s.args[idx as usize];
        if arg_hidden(s, a) {
            continue;
        }
        match &a.form {
            ArgForm::Positional => {}
            ArgForm::Flag {
                short,
                long,
                aliases,
                ..
            }
            | ArgForm::Option {
                short,
                long,
                aliases,
                ..
            } => {
                if let Some(value) = short
                    && arg_owns_positive(s, &path, idx, &rt::text(&[&"-", &value]))
                {
                    cmpl_push_seen(&mut out, &mut seen, &rt::text(&[&"-", &value]));
                }
                if arg_owns_positive(s, &path, idx, &rt::text(&[&"--", &long])) {
                    cmpl_push_seen(&mut out, &mut seen, &rt::text(&[&"--", &long]));
                }
                for alias in aliases.iter() {
                    let tok = cmpl_alias_token(alias);
                    if arg_owns_positive(s, &path, idx, &tok) {
                        cmpl_push_seen(&mut out, &mut seen, &tok);
                    }
                }
                for neg in cmpl_negated_tokens(s, &path, idx).iter() {
                    cmpl_push_seen(&mut out, &mut seen, neg);
                }
            }
        }
    }
    for i in 1..s.cmds.len() as u64 {
        if s.cmds[i as usize].parent == c
            && !s.cmds[i as usize].is_default
            && !s.cmds[i as usize].hidden
        {
            cmpl_push_seen(&mut out, &mut seen, &s.cmds[i as usize].name);
            for alias in s.cmds[i as usize].aliases.iter() {
                cmpl_push_seen(&mut out, &mut seen, alias);
            }
        }
    }
    if !declared_above(s, c, "h", OptKind::Short) {
        cmpl_push_seen(&mut out, &mut seen, "-h");
    }
    if !declared_above(s, c, "help", OptKind::Long) {
        cmpl_push_seen(&mut out, &mut seen, "--help");
    }
    if !s.version.is_empty() && c == 0 {
        if !declared_above(s, c, "V", OptKind::Short) {
            cmpl_push_seen(&mut out, &mut seen, "-V");
        }
        if !declared_above(s, c, "version", OptKind::Long) {
            cmpl_push_seen(&mut out, &mut seen, "--version");
        }
    }
    out
}

/// The value completion `a` asks for: its own `complete:` text (`files`, `dirs`, `none`, or
/// space-separated words), else the spellings its value type declares, else the shell's own file
/// completion.
pub(crate) fn cmpl_hint(a: &Arg) -> ArgHint {
    let asked = &a.complete;
    if asked == "files" {
        return ArgHint {
            kind: CompleteKind::Files,
            words: Vec::new(),
        };
    }
    if asked == "dirs" {
        return ArgHint {
            kind: CompleteKind::Dirs,
            words: Vec::new(),
        };
    }
    if asked == "none" {
        return ArgHint {
            kind: CompleteKind::None,
            words: Vec::new(),
        };
    }
    if !asked.is_empty() {
        let words: Vec<Str> = rt::text::split_whitespace(asked);
        if !words.is_empty() {
            return ArgHint {
                kind: CompleteKind::Words,
                words,
            };
        }
    }
    if !a.choices.is_empty() {
        return ArgHint {
            kind: CompleteKind::Words,
            words: rt::clone_vec(&a.choices),
        };
    }
    ArgHint {
        kind: CompleteKind::Auto,
        words: Vec::new(),
    }
}

/// Every argv spelling an option answers to (`--long`, `-s`, `--alias`), for the value-hint case.
pub(crate) fn cmpl_spellings(a: &Arg) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::new();
    match &a.form {
        ArgForm::Positional => {}
        ArgForm::Flag {
            short,
            long,
            aliases,
            ..
        }
        | ArgForm::Option {
            short,
            long,
            aliases,
            ..
        } => {
            buf_reserve(&mut out, aliases.len() as u64 + 2);
            out.push(rt::text(&[&"--", &long]));
            if let Some(value) = short {
                out.push(rt::text(&[&"-", &value]));
            }
            for alias in aliases.iter() {
                out.push(cmpl_alias_token(alias));
            }
        }
    }
    out
}

/// Owned positive standalone spellings of `s.args[ai]` on `path`, in `cmpl_spellings` order and
/// de-duplicated.
pub(crate) fn cmpl_owned_spellings(s: &Spec, path: &Vec<u64>, ai: u64) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::new();
    for sp in cmpl_spellings(&s.args[ai as usize]).iter() {
        if arg_owns_positive(s, path, ai, sp) {
            cmpl_push(&mut out, sp);
        }
    }
    out
}

/// Owned inline `--<name>` spellings (long name and bare aliases, excluding exact-token aliases)
/// that [[lookup_long]] resolves directly to `s.args[ai]` on `path`, de-duplicated.
pub(crate) fn cmpl_inline_spellings(s: &Spec, path: &Vec<u64>, ai: u64) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::new();
    let ArgForm::Option { long, aliases, .. } = &s.args[ai as usize].form else {
        return out;
    };
    if arg_owns_inline(s, path, ai, long) {
        cmpl_push(&mut out, &rt::text(&[&"--", &long]));
    }
    for alias in aliases.iter() {
        if !is_exact_alias(alias) && arg_owns_inline(s, path, ai, alias) {
            cmpl_push(&mut out, &rt::text(&[&"--", &alias]));
        }
    }
    out
}

/// The non-default commands' canonical relative paths (`add`, `serve`, `serve deploy`), in
/// declaration order (including hidden commands so typing one still shifts completion scope).
pub(crate) fn cmpl_paths(s: &Spec) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::new();
    for i in 1..s.cmds.len() as u64 {
        if !s.cmds[i as usize].is_default {
            out.push(cmd_path(s, i));
        }
    }
    out
}

/// Every `(alias_path, canonical_path)` pair for non-default commands that declare aliases: typing
/// an alias at any depth maps `$path` onto the canonical relative path so all deeper subcommands
/// and per-command option hints resolve without duplicating paths.
pub(crate) fn cmpl_alias_paths(s: &Spec, prog: &str) -> Vec<(Str, Str)> {
    let mut out: Vec<(Str, Str)> = Vec::new();
    for i in 1..s.cmds.len() as u64 {
        if s.cmds[i as usize].is_default || s.cmds[i as usize].aliases.is_empty() {
            continue;
        }
        let canon: Str = cmpl_relative(prog, &cmd_path(s, i));
        let parent_rel_own__;
        let parent_rel: &str = if s.cmds[i as usize].parent == 0 {
            ""
        } else {
            parent_rel_own__ = cmpl_relative(prog, &cmd_path(s, s.cmds[i as usize].parent));
            &*parent_rel_own__
        };
        for alias in s.cmds[i as usize].aliases.iter() {
            let ap: Str = if !parent_rel.is_empty() {
                rt::text(&[&parent_rel, &" ", &alias])
            } else {
                rt::owned(&alias)
            };
            out.push((ap, canon.clone()));
        }
    }
    out
}

/// Indices into `s.args` of flags and options active at `cmd` (including hidden ones so Bash and
/// Zsh still parse typed hidden items), in [[cmd_option_scopes]] order (`cmd`, strict ancestors
/// innermost-first, then `cmd`'s `default_child` chain). Callers offering candidates skip
/// [[arg_hidden]], and all callers filter individual spellings via [[arg_owns_positive]],
/// [[arg_owns_inline]], and [[cmpl_negated_tokens]] (or [[cmpl_negated_names]] and
/// [[cmpl_explicit_negates]]) so shadowed names are omitted.
pub(crate) fn cmpl_cmd_named(s: &Spec, cmd: u64) -> Vec<u64> {
    let mut out: Vec<u64> = Vec::new();
    for &scope in cmd_option_scopes(s, cmd).iter() {
        for idx in 0..s.args.len() as u64 {
            let a = &s.args[idx as usize];
            if a.cmd == scope && is_named(a) {
                out.push(idx);
            }
        }
    }
    out
}

/// Value-taking options active at command `cmd`, in lookup order (ancestors innermost first, then
/// `cmd`'s `default_child` chain), each retaining only its owned standalone spellings (via
/// [[arg_owns_positive]]) and owned inline `--name` spellings (via [[arg_owns_inline]]).
pub(crate) fn cmpl_cmd_options(s: &Spec, cmd: u64) -> Vec<ActiveOption> {
    let mut out: Vec<ActiveOption> = Vec::new();
    let path = cmd_path_ids(s, cmd);
    for &idx in cmpl_cmd_named(s, cmd).iter() {
        if matches!(s.args[idx as usize].form, ArgForm::Option { .. }) {
            let spellings = cmpl_owned_spellings(s, &path, idx);
            let inline = cmpl_inline_spellings(s, &path, idx);
            if !spellings.is_empty() || !inline.is_empty() {
                out.push(ActiveOption {
                    arg: idx,
                    spellings,
                    inline,
                });
            }
        }
    }
    out
}

/// Indices into `s.args` of positional arguments on `cmd` and its `default_child` chain.
pub(crate) fn cmpl_cmd_positionals(s: &Spec, cmd: u64) -> Vec<u64> {
    let mut out: Vec<u64> = Vec::new();
    let chain: Vec<u64> = cmd_default_chain(s, cmd);
    for &scope in chain.iter() {
        for idx in 0..s.args.len() as u64 {
            if s.args[idx as usize].cmd == scope
                && matches!(s.args[idx as usize].form, ArgForm::Positional)
            {
                out.push(idx);
            }
        }
    }
    out
}

/// How many following argv words `a` consumes when written as a separate option token (`0` for
/// flags or optional-value switches with `default_missing`, otherwise `a`'s declared `arity`).
pub(crate) fn cmpl_option_arity(a: &Arg) -> u64 {
    match a.form {
        ArgForm::Option { .. } => {
            if !a.opts.default_missing.is_empty() {
                0
            } else {
                arg_arity(a)
            }
        }
        ArgForm::Flag { .. } | ArgForm::Positional => 0,
    }
}

/// `path` without the program name it starts with (`app serve deploy` -> `serve deploy`), the form
/// bash's `case "${path:+$path }$w"` arm matches.
pub(crate) fn cmpl_relative(prog: &str, path: &str) -> Str {
    if path.len() > prog.len() && path.starts_with(prog) && path.as_bytes()[prog.len()] == b' ' {
        Str::from(&path[prog.len() + 1..path.len()])
    } else {
        rt::owned(&path)
    }
}

/// The completion script for `s` in `shell`: every option's value completes from the argument's
/// own `complete:` text or its value type's `choices()`, and anything unhinted falls back to the
/// shell's file completion.
pub fn complete(s: &Spec, shell: Shell) -> Str {
    match shell {
        Shell::Bash => bash_script(s),
        Shell::Zsh => zsh_script(s),
        Shell::Fish => fish_script(s),
    }
}
