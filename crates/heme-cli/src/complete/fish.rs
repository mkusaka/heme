//! `std/cli/complete/fish.blood`.
use crate::*;

/// The fish `complete` condition for `cmd`: before any subcommand at the root, and after `cmd`'s
/// own name or any of its aliases deeper in the tree ([[cli.cmpl_fish_eval]] escapes each name for
/// the TAB-time evaluation fish gives the condition).
pub(crate) fn fish_condition(s: &Spec, cmd: u64) -> Str {
    if cmd == 0 {
        return Str::lit("__fish_use_subcommand");
    }
    let mut out: Str = cmpl_fish_cond(&s.cmds[cmd as usize].name);
    for alias in s.cmds[cmd as usize].aliases.iter() {
        out.push_str(" ");
        out.push_str(&cmpl_fish_eval(alias));
    }
    out
}

/// The fish arguments that complete an option's (or positional's) value: one ` -a '<words>'`
/// holding every accepted word space-separated (each escaped by [[cli.cmpl_fish_eval]], so a
/// quote, a backslash or a `(` cannot leave its single quotes and start a subshell, and a space
/// inside a word stays that word's), ` -F` for files, a directory helper, or nothing. Fish keeps
/// only the last `-a` of one `complete`, so the words must share one.
pub(crate) fn fish_action(hint: &ArgHint) -> Str {
    if matches!(hint.kind, CompleteKind::Words) {
        let mut out: Str = Str::lit(" -a '");
        for i in 0..hint.words.len() as u64 {
            if i > 0 {
                out.push_str(" ");
            }
            out.push_str(&cmpl_fish_eval(&hint.words[i as usize]));
        }
        out.push_str("'");
        out
    } else if matches!(hint.kind, CompleteKind::Dirs) {
        Str::lit(" -a '(__fish_complete_directories)'")
    } else if matches!(hint.kind, CompleteKind::None) {
        Str::new()
    } else {
        Str::lit(" -F")
    }
}

/// One fish `complete` line for a flag or option alias (`--alias`, `-x`, `-old`, `+x`, or bare
/// `alias`), keeping the primary flag line untouched.
pub(crate) fn fish_alias_entry(
    cp: &str,
    cond: &str,
    alias: &str,
    desc: &str,
    is_opt: bool,
    hint: &ArgHint,
) -> Str {
    let mut line: Str = rt::text(&[&cp, &" -n '", &cond, &"'"]);
    if alias.starts_with("--") {
        let body: Str = Str::from(&alias[2..alias.len()]);
        line.push_str(&rt::text(&[&" -l '", &cmpl_fish(&body), &"'"]));
    } else if alias.starts_with("-") {
        let body: Str = Str::from(&alias[1..alias.len()]);
        if body.len() == 1 {
            line.push_str(&rt::text(&[&" -s '", &cmpl_fish(&body), &"'"]));
        } else {
            line.push_str(&rt::text(&[&" -o '", &cmpl_fish(&body), &"'"]));
        }
    } else if alias.starts_with("+") {
        line.push_str(&rt::text(&[
            &" -a '",
            &cmpl_fish_eval(alias),
            &"' -f -d '",
            &desc,
            &"'\n",
        ]));
        return line;
    } else {
        line.push_str(&rt::text(&[&" -l '", &cmpl_fish(alias), &"'"]));
    }
    if is_opt {
        line.push_str(&rt::text(&[&" -r -d '", &desc, &"'"]));
        if !(matches!(hint.kind, CompleteKind::Auto) || matches!(hint.kind, CompleteKind::Files)) {
            line.push_str(" -f");
        }
        line.push_str(&fish_action(hint));
        line.push_str("\n");
    } else {
        line.push_str(&rt::text(&[&" -f -d '", &desc, &"'\n"]));
    }
    line
}

/// Builds the leading `complete -c ... -n ...` prefix with whichever of `short`/`long` `ai` owns
/// positively on `path`, returning `.None` when both are shadowed.
pub(crate) fn fish_primary_head(
    s: &Spec,
    path: &Vec<u64>,
    ai: u64,
    cp: &str,
    cond: &str,
    short: &Option<Str>,
    long: &str,
) -> Option<Str> {
    let has_short = matches!(short, Some(v) if !v.is_empty() && arg_owns_positive(s, path, ai, &rt::text(&[&"-", &v])));
    let has_long = !long.is_empty() && arg_owns_positive(s, path, ai, &rt::text(&[&"--", &long]));
    if !has_short && !has_long {
        return None;
    }
    let mut line = rt::text(&[&cp, &" -n '", &cond, &"'"]);
    if has_short && let Some(v) = short {
        line.push_str(&rt::text(&[&" -s '", &cmpl_fish(v), &"'"]));
    }
    if has_long {
        line.push_str(&rt::text(&[&" -l '", &cmpl_fish(long), &"'"]));
    }
    Some(line)
}

/// The fish `complete` entries for command `cmd`: its flags, flag aliases, value hints, children,
/// command aliases, and, for a positional, an entry that hands the word back to fish's file
/// completion. The program, every flag name and every description go inside single quotes through
/// [[cli.cmpl_fish]].
pub(crate) fn fish_entries(s: &Spec, cmd: u64) -> Str {
    let mut out: Str = Str::new();
    let prog = &s.cmds[0].name;
    let cp: Str = rt::text(&[&"complete -c '", &cmpl_fish(prog), &"'"]);
    let cond: Str = fish_condition(s, cmd);
    let path = cmd_path_ids(s, cmd);
    let chain: Vec<u64> = cmd_default_chain(s, cmd);
    for &scope in chain.iter() {
        for idx in 0..s.args.len() as u64 {
            let a = &s.args[idx as usize];
            if a.cmd == scope {
                match &a.form {
                    ArgForm::Positional => {
                        let hint: ArgHint = cmpl_hint(a);
                        if !(matches!(hint.kind, CompleteKind::Auto)
                            || matches!(hint.kind, CompleteKind::Files))
                        {
                            out.push_str(&rt::text(&[
                                &cp,
                                &" -n '",
                                &cond,
                                &"' -f",
                                &fish_action(&hint),
                                &"\n",
                            ]));
                        }
                    }
                    ArgForm::Flag {
                        short,
                        long,
                        aliases,
                        ..
                    } => {
                        let desc = cmpl_fish(&first_line(&a.help));
                        if let Some(line) =
                            fish_primary_head(s, &path, idx, &cp, &cond, short, long)
                        {
                            out.push_str(&line);
                            out.push_str(&rt::text(&[&" -f -d '", &desc, &"'\n"]));
                        }
                        for alias in aliases.iter() {
                            if arg_owns_positive(s, &path, idx, &cmpl_alias_token(alias)) {
                                out.push_str(&fish_alias_entry(
                                    &cp,
                                    &cond,
                                    alias,
                                    &desc,
                                    false,
                                    &ArgHint {
                                        kind: CompleteKind::Auto,
                                        words: Vec::new(),
                                    },
                                ));
                            }
                        }
                        for neg in cmpl_negated_names(s, &path, idx).iter() {
                            out.push_str(&fish_alias_entry(
                                &cp,
                                &cond,
                                neg,
                                &desc,
                                false,
                                &ArgHint {
                                    kind: CompleteKind::Auto,
                                    words: Vec::new(),
                                },
                            ));
                        }
                    }
                    ArgForm::Option {
                        short,
                        long,
                        aliases,
                        ..
                    } => {
                        let desc = cmpl_fish(&first_line(&a.help));
                        let hint = cmpl_hint(a);
                        if let Some(line) =
                            fish_primary_head(s, &path, idx, &cp, &cond, short, long)
                        {
                            out.push_str(&line);
                            out.push_str(&rt::text(&[&" -r -d '", &desc, &"'"]));
                            if !(matches!(hint.kind, CompleteKind::Auto)
                                || matches!(hint.kind, CompleteKind::Files))
                            {
                                out.push_str(" -f");
                            }
                            out.push_str(&fish_action(&hint));
                            out.push_str("\n");
                        }
                        for alias in aliases.iter() {
                            if arg_owns_positive(s, &path, idx, &cmpl_alias_token(alias)) {
                                out.push_str(&fish_alias_entry(
                                    &cp, &cond, alias, &desc, true, &hint,
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    let has_h: bool = declared_above(s, cmd, "h", OptKind::Short);
    let has_help: bool = declared_above(s, cmd, "help", OptKind::Long);
    if !has_h || !has_help {
        let mut line: Str = rt::text(&[&cp, &" -n '", &cond, &"'"]);
        if !has_h {
            line.push_str(" -s h");
        }
        if !has_help {
            line.push_str(" -l help");
        }
        line.push_str(" -f -d 'Print help'\n");
        out.push_str(&line);
    }
    if cmd == 0 && !s.version.is_empty() {
        let has_v: bool = declared_above(s, cmd, "V", OptKind::Short);
        let has_version: bool = declared_above(s, cmd, "version", OptKind::Long);
        if !has_v || !has_version {
            let mut line: Str = rt::text(&[&cp, &" -n '", &cond, &"'"]);
            if !has_v {
                line.push_str(" -s V");
            }
            if !has_version {
                line.push_str(" -l version");
            }
            line.push_str(" -f -d 'Print version'\n");
            out.push_str(&line);
        }
    }
    for i in 1..s.cmds.len() as u64 {
        if s.cmds[i as usize].parent == cmd && !s.cmds[i as usize].is_default {
            let desc: Str = cmpl_fish(&first_line(&s.cmds[i as usize].help));
            out.push_str(&rt::text(&[
                &cp,
                &" -n '",
                &cond,
                &"' -a '",
                &cmpl_fish_eval(&s.cmds[i as usize].name),
                &"' -f -d '",
                &desc,
                &"'\n",
            ]));
            for alias in s.cmds[i as usize].aliases.iter() {
                out.push_str(&rt::text(&[
                    &cp,
                    &" -n '",
                    &cond,
                    &"' -a '",
                    &cmpl_fish_eval(alias),
                    &"' -f -d '",
                    &desc,
                    &"'\n",
                ]));
            }
        }
    }
    out
}

/// The fish script for `s`.
pub(crate) fn fish_script(s: &Spec) -> Str {
    let prog = &s.cmds[0].name;
    let mut out: Str = rt::text(&[
        &"# fish completion for ",
        &cmpl_comment(prog),
        &" -- generated by std.cli; edit the spec, not this file.\n",
    ]);
    for i in 0..s.cmds.len() as u64 {
        if !s.cmds[i as usize].is_default {
            out.push_str(&fish_entries(s, i));
        }
    }
    out
}
