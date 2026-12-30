//! `std/cli/complete/fish.blood`.
use crate::*;

/// The fish `complete` condition for `cmd`: `__fish_use_subcommand` on a root with direct named
/// children; `.None` on a flat root with no named children (even under its `default_sub` chain);
/// and otherwise every non-root, non-default path segment (with aliases) and none of `cmd`'s
/// non-default children (including children attached to its `default_sub` chain, skipping
/// spellings already on the path to avoid self-contradiction). Excluding nested child names on a
/// root without direct children keeps root and default flags offered after the operand that enters
/// the default action. [[cli.cmpl_fish_eval]] escapes each name for the TAB-time evaluation fish
/// gives the condition.
pub(crate) fn fish_condition(s: &Spec, cmd: u64) -> Option<Str> {
    if cmd == 0 && has_children(s, 0) {
        return Some(Str::lit("__fish_use_subcommand"));
    }
    let mut out = Str::new();
    let mut path_names: Vec<Str> = Vec::new();
    for &seg in cmd_path_ids(s, cmd).iter() {
        if seg == 0 || s.cmds[seg as usize].is_default {
            continue;
        }
        if !out.is_empty() {
            out.push_str("; and ");
        }
        out.push_str(&cmpl_fish_cond(&s.cmds[seg as usize].name));
        cmpl_push(&mut path_names, &s.cmds[seg as usize].name);
        for alias in s.cmds[seg as usize].aliases.iter() {
            out.push_str(" ");
            out.push_str(&cmpl_fish_eval(alias));
            cmpl_push(&mut path_names, alias);
        }
    }
    let mut kids: Vec<Str> = Vec::new();
    for i in 1..s.cmds.len() as u64 {
        if !s.cmds[i as usize].is_default && visible_cmd(s, s.cmds[i as usize].parent) == cmd {
            if !path_names
                .iter()
                .any(|item__| item__ == &s.cmds[i as usize].name)
            {
                cmpl_push(&mut kids, &cmpl_fish_eval(&s.cmds[i as usize].name));
            }
            for alias in s.cmds[i as usize].aliases.iter() {
                if !path_names.iter().any(|item__| item__ == alias) {
                    cmpl_push(&mut kids, &cmpl_fish_eval(alias));
                }
            }
        }
    }
    if !kids.is_empty() {
        if !out.is_empty() {
            out.push_str("; and ");
        }
        out.push_str("not __fish_seen_subcommand_from");
        for k in kids.iter() {
            out.push_str(" ");
            out.push_str(k);
        }
    }
    if out.is_empty() { None } else { Some(out) }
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
    head: &str,
    alias: &str,
    desc: &str,
    is_opt: bool,
    hint: &ArgHint,
) -> Str {
    let mut line: Str = rt::owned(&head);
    if alias.starts_with("--") {
        let body: Str = Str::from(&alias[2..alias.len()]);
        line.push_str(&rt::text(&[&" -l '", &cmpl_fish(&body), &"'"]));
    } else if alias.starts_with("-") {
        let body: Str = Str::from(&alias[1..alias.len()]);
        if is_short_unit_token(alias) {
            line.push_str(&rt::text(&[&" -s '", &cmpl_fish(&body), &"'"]));
        } else {
            line.push_str(&rt::text(&[&" -o '", &cmpl_fish(&body), &"'"]));
        }
    } else if alias.starts_with("+") {
        line.push_str(&rt::text(&[
            &" -a '",
            &cmpl_fish_eval(alias),
            &"' -d '",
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

/// Builds the leading `complete -c ...` prefix (with `-n ...` when scoped) and whichever of
/// `short`/`long` `ai` owns positively on `path`, returning `.None` when both are shadowed.
pub(crate) fn fish_primary_head(
    s: &Spec,
    path: &Vec<u64>,
    ai: u64,
    head: &str,
    short: &Option<Str>,
    long: &str,
) -> Option<Str> {
    let has_short = matches!(short, Some(v) if !v.is_empty() && arg_owns_positive(s, path, ai, &rt::text(&[&"-", &v])));
    let has_long = !long.is_empty() && arg_owns_positive(s, path, ai, &rt::text(&[&"--", &long]));
    if !has_short && !has_long {
        return None;
    }
    let mut line = rt::owned(&head);
    if has_short && let Some(v) = short {
        line.push_str(&rt::text(&[&" -s '", &cmpl_fish(v), &"'"]));
    }
    if has_long {
        line.push_str(&rt::text(&[&" -l '", &cmpl_fish(long), &"'"]));
    }
    Some(line)
}

/// The fish `complete` entries for command `cmd`: its own and unshadowed inherited ancestor flags,
/// flag aliases, value hints, children, command aliases, and, for a positional, an entry that hands
/// the word back to fish's file completion. The program, every flag name and every description go
/// inside single quotes through [[cli.cmpl_fish]].
pub(crate) fn fish_entries(s: &Spec, cmd: u64) -> Str {
    let mut out: Str = Str::new();
    let prog = &s.cmds[0].name;
    let mut head: Str = rt::text(&[&"complete -c '", &cmpl_fish(prog), &"'"]);
    // Keep `-f` on hinted positionals from hiding files on later slots of root.
    let mut pos_head: Str = if cmd == 0 {
        rt::text(&[&head, &" -n '__fish_use_subcommand'"])
    } else {
        Str::new()
    };
    if let Some(cond) = fish_condition(s, cmd) {
        head.push_str(&rt::text(&[&" -n '", &cond, &"'"]));
    }
    if cmd != 0 {
        pos_head = head.clone();
    }
    let path = cmd_path_ids(s, cmd);
    for &idx in cmpl_cmd_positionals(s, cmd).iter() {
        let a = &s.args[idx as usize];
        if arg_hidden(s, a) {
            continue;
        }
        let hint = cmpl_hint(a);
        if !(matches!(hint.kind, CompleteKind::Auto) || matches!(hint.kind, CompleteKind::Files)) {
            out.push_str(&rt::text(&[&pos_head, &" -f", &fish_action(&hint), &"\n"]));
        }
    }
    for &idx in cmpl_cmd_named(s, cmd).iter() {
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
            } => {
                let desc = cmpl_fish(&first_line(&a.help));
                if let Some(line) = fish_primary_head(s, &path, idx, &head, short, long) {
                    out.push_str(&line);
                    out.push_str(&rt::text(&[&" -f -d '", &desc, &"'\n"]));
                }
                for alias in aliases.iter() {
                    if arg_owns_positive(s, &path, idx, &cmpl_alias_token(alias)) {
                        out.push_str(&fish_alias_entry(
                            &head,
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
                for neg in cmpl_negated_tokens(s, &path, idx).iter() {
                    out.push_str(&fish_alias_entry(
                        &head,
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
                if let Some(line) = fish_primary_head(s, &path, idx, &head, short, long) {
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
                        out.push_str(&fish_alias_entry(&head, alias, &desc, true, &hint));
                    }
                }
                for neg in cmpl_negated_tokens(s, &path, idx).iter() {
                    out.push_str(&fish_alias_entry(
                        &head,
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
        }
    }
    let has_h: bool = declared_above(s, cmd, "h", OptKind::Short);
    let has_help: bool = declared_above(s, cmd, "help", OptKind::Long);
    if !has_h || !has_help {
        let mut line: Str = head.clone();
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
            let mut line: Str = head.clone();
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
        if s.cmds[i as usize].parent == cmd
            && !s.cmds[i as usize].is_default
            && !s.cmds[i as usize].hidden
        {
            let desc: Str = cmpl_fish(&first_line(&s.cmds[i as usize].help));
            out.push_str(&rt::text(&[
                &head,
                &" -a '",
                &cmpl_fish_eval(&s.cmds[i as usize].name),
                &"' -f -d '",
                &desc,
                &"'\n",
            ]));
            for alias in s.cmds[i as usize].aliases.iter() {
                out.push_str(&rt::text(&[
                    &head,
                    &" -a '",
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
