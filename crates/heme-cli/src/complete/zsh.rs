//! `std/cli/complete/zsh.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum ZshRepeat {
    Once,
    Many,
}

/// `_arguments` excludes the other spellings of a single-use option by their bare names.
/// Repeatable options need `*` on each spelling and no mutual exclusion.
pub(crate) fn zsh_group(
    names: &Vec<Str>,
    repeat: ZshRepeat,
    mut render: impl FnMut(&str, &str) -> Str,
) -> Str {
    let safe = names
        .iter()
        .map(|name| cmpl_zdesc(name))
        .collect::<Vec<_>>();
    let prefix_own__;
    let prefix: &str = if matches!(repeat, ZshRepeat::Many) {
        "*"
    } else if safe.len() > 1 {
        prefix_own__ = rt::text(&[&"(", &rt::text::join(&safe, " "), &")"]);
        &*prefix_own__
    } else {
        ""
    };
    let mut out: Str = Str::new();
    for i in 0..safe.len() as u64 {
        if i > 0 {
            out.push_str(" ");
        }
        out.push_str(&render(
            &names[i as usize],
            &rt::text(&[&prefix, &safe[i as usize]]),
        ));
    }
    out
}

pub(crate) fn zsh_flags(names: &Vec<Str>, repeat: ZshRepeat, desc: &str) -> Str {
    zsh_group(names, repeat, |_, spec| {
        cmpl_squote(&rt::text(&[&spec, &"[", &desc, &"]"]))
    })
}

/// The zsh `:(a b c)` action list for `words`, each word escaped by [[cli.cmpl_zword]].
pub(crate) fn zsh_words(words: &Vec<Str>) -> Str {
    let mut out: Str = Str::new();
    for i in 0..words.len() as u64 {
        if i > 0 {
            out.push_str(" ");
        }
        out.push_str(&cmpl_zword(&words[i as usize]));
    }
    out
}

/// Every owned zsh spelling for `ai` in order (`-s`, `--long`, then aliases), de-duplicated.
pub(crate) fn zsh_spellings(
    s: &Spec,
    path: &Vec<u64>,
    ai: u64,
    short: &Option<Str>,
    long: &str,
    aliases: &Vec<Str>,
) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::with_capacity(aliases.len() + 2);
    if let Some(value) = short
        && !value.is_empty()
        && arg_owns_positive(s, path, ai, &rt::text(&[&"-", &value]))
    {
        cmpl_push(&mut out, &rt::text(&[&"-", &value]));
    }
    if !long.is_empty() && arg_owns_positive(s, path, ai, &rt::text(&[&"--", &long])) {
        cmpl_push(&mut out, &rt::text(&[&"--", &long]));
    }
    for alias in aliases.iter() {
        let tok = cmpl_alias_token(alias);
        if arg_owns_positive(s, path, ai, &tok) {
            cmpl_push(&mut out, &tok);
        }
    }
    out
}

/// The escaped `:metavar:action` suffix for an option or positional hint in zsh `_arguments`.
pub(crate) fn zsh_action(a: &Arg) -> Str {
    let mv = if !a.value_name.is_empty() {
        cmpl_zdesc(&a.value_name)
    } else {
        cmpl_zdesc(&a.field)
    };
    let hint = cmpl_hint(a);
    if matches!(hint.kind, CompleteKind::Words) {
        rt::text(&[&":", &mv, &":(", &zsh_words(&hint.words), &")"])
    } else if matches!(hint.kind, CompleteKind::Dirs) {
        rt::text(&[&":", &mv, &":_files -/"])
    } else if matches!(hint.kind, CompleteKind::None) {
        rt::text(&[&":", &mv, &":"])
    } else {
        rt::text(&[&":", &mv, &":_files"])
    }
}

/// One single-quoted zsh `_arguments` positional spec at 1-based `index` (`0` or `Kind.Many` uses
/// `*`).
pub(crate) fn zsh_pos_spec(a: &Arg, index: u64) -> Str {
    let prefix_own__;
    let prefix: &str = if index == 0 || repeats(a.kind) {
        "*"
    } else {
        prefix_own__ = rt::text(&[&index]);
        &*prefix_own__
    };
    cmpl_squote(&rt::text(&[&prefix, &zsh_action(a)]))
}

/// Synthesizes a single-quoted zsh `_arguments` spec for whichever halves of a built-in flag pair
/// (`-h`/`--help` or `-V`/`--version`) are not yet declared.
pub(crate) fn zsh_builtin_spec(
    short_flag: &str,
    has_short: bool,
    long_flag: &str,
    has_long: bool,
    label: &str,
) -> Str {
    let mut names: Vec<Str> = Vec::new();
    if !has_short {
        names.push(rt::owned(&short_flag));
    }
    if !has_long {
        names.push(rt::owned(&long_flag));
    }
    zsh_flags(&names, ZshRepeat::Once, &cmpl_zdesc(label))
}

pub(crate) fn zsh_spec(s: &Spec, path: &Vec<u64>, ai: u64) -> Str {
    let a = &s.args[ai as usize];
    let desc = cmpl_zdesc(&first_line(&a.help));
    match &a.form {
        ArgForm::Positional => zsh_pos_spec(a, 0),
        ArgForm::Flag {
            short,
            long,
            aliases,
            count,
            ..
        } => {
            let repeat: ZshRepeat = if *count {
                ZshRepeat::Many
            } else {
                ZshRepeat::Once
            };
            let mut names = zsh_spellings(s, path, ai, short, long, aliases);
            for neg in cmpl_negated_names(s, path, ai).iter() {
                cmpl_push(&mut names, &rt::text(&[&"--", &neg]));
            }
            if names.is_empty() {
                return Str::new();
            }
            zsh_flags(&names, repeat, &desc)
        }
        ArgForm::Option {
            short,
            long,
            aliases,
            last_wins,
            ..
        } => {
            let names = zsh_spellings(s, path, ai, short, long, aliases);
            if names.is_empty() {
                return Str::new();
            }
            let optional = cmpl_option_arity(a) == 0;
            let arity = arg_arity(a);
            let values = rt::text::repeat(&zsh_action(a), arity);
            let repeat: ZshRepeat = if repeats(a.kind) || *last_wins {
                ZshRepeat::Many
            } else {
                ZshRepeat::Once
            };
            zsh_group(&names, repeat, |name, spec| {
                let long_form = name.starts_with("--") && long_is(a, &name[2..]);
                let short_form = name.starts_with("-") && short_is(a, &name[1..]);
                if !optional {
                    let marker: &str = if long_form {
                        "="
                    } else if short_form {
                        "+"
                    } else {
                        ""
                    };
                    cmpl_squote(&rt::text(&[&spec, &marker, &"[", &desc, &"]", &values]))
                } else if long_form {
                    cmpl_squote(&rt::text(&[&spec, &"=-[", &desc, &"]:", &values]))
                } else if !short_form {
                    cmpl_squote(&rt::text(&[&spec, &"[", &desc, &"]"]))
                } else if arity == 1 {
                    cmpl_squote(&rt::text(&[&spec, &"-[", &desc, &"]:", &values]))
                } else {
                    // Zsh consumes later slots even on a bare short. Hide the attached form
                    // from listings with `!` so only an inline value opens those slots.
                    rt::text(&[
                        &cmpl_squote(&rt::text(&[&spec, &"[", &desc, &"]"])),
                        &" ",
                        &cmpl_squote(&rt::text(&[&"!", &spec, &"-[", &desc, &"]", &values])),
                    ])
                }
            })
        }
    }
}

/// The zsh helper function name for command `cmd`: the program's `_<prog>_complete` at root, and
/// `_<prog>_complete_<cmd>` for each nested command (safe for any Unicode or unusual name).
pub(crate) fn zsh_cmd_fn_name(prog: &str, cmd: u64) -> Str {
    let base: Str = cmpl_ident(prog);
    if cmd == 0 {
        base
    } else {
        rt::text(&[&base, &"_", &cmd])
    }
}

/// One zsh completion function for command `cmd` (including its `default_child` chain),
/// recursively delegating to its children at any nesting depth and matching both primary names
/// and command aliases.
pub(crate) fn zsh_cmd_func(s: &Spec, cmd: u64) -> Str {
    let prog = &s.cmds[0].name;
    let fn_name: Str = zsh_cmd_fn_name(prog, cmd);
    let mut out: Str = rt::text(&[&fn_name, &"() {\n"]);
    let mut kids: Vec<u64> = Vec::new();
    for i in 1..s.cmds.len() as u64 {
        if s.cmds[i as usize].parent == cmd && !s.cmds[i as usize].is_default {
            kids.push(i);
        }
    }
    if !kids.is_empty() {
        out.push_str("    local curcontext=\"$curcontext\" state line\n");
        out.push_str("    local -a commands\n");
        out.push_str("    commands=(\n");
        for &k in kids.iter() {
            let help_line: Str = first_line(&s.cmds[k as usize].help);
            let mut entry: Str = cmpl_zdesc(&s.cmds[k as usize].name);
            entry.push_str(":");
            entry.push_str(&help_line);
            out.push_str(&rt::text(&[&"        ", &cmpl_squote(&entry), &"\n"]));
            for alias in s.cmds[k as usize].aliases.iter() {
                let mut aentry: Str = cmpl_zdesc(alias);
                aentry.push_str(":");
                aentry.push_str(&help_line);
                out.push_str(&rt::text(&[&"        ", &cmpl_squote(&aentry), &"\n"]));
            }
        }
        out.push_str("    )\n");
    }
    let mut arg_specs: Vec<Str> = Vec::new();
    let mut pos_args: Vec<u64> = Vec::new();
    let path = cmd_path_ids(s, cmd);
    let chain: Vec<u64> = cmd_default_chain(s, cmd);
    for &scope in chain.iter() {
        for idx in 0..s.args.len() as u64 {
            let a = &s.args[idx as usize];
            if a.cmd == scope {
                match a.form {
                    ArgForm::Positional => pos_args.push(idx),
                    ArgForm::Flag { .. } | ArgForm::Option { .. } => {
                        let spec = zsh_spec(s, &path, idx);
                        if !spec.is_empty() {
                            arg_specs.push(spec);
                        }
                    }
                }
            }
        }
    }
    let help_spec: Str = zsh_builtin_spec(
        "-h",
        declared_above(s, cmd, "h", OptKind::Short),
        "--help",
        declared_above(s, cmd, "help", OptKind::Long),
        "Print help",
    );
    if !help_spec.is_empty() {
        arg_specs.push(help_spec);
    }
    if cmd == 0 && !s.version.is_empty() {
        let ver_spec: Str = zsh_builtin_spec(
            "-V",
            declared_above(s, cmd, "V", OptKind::Short),
            "--version",
            declared_above(s, cmd, "version", OptKind::Long),
            "Print version",
        );
        if !ver_spec.is_empty() {
            arg_specs.push(ver_spec);
        }
    }
    if !kids.is_empty() {
        arg_specs.push(Str::lit("'1:command:->command'"));
        arg_specs.push(Str::lit("'*::arg:->args'"));
    } else if !pos_args.is_empty() {
        for pi in 0..pos_args.len() as u64 {
            let a = &s.args[pos_args[pi as usize] as usize];
            arg_specs.push(zsh_pos_spec(a, pi + 1));
            if matches!(a.kind, Kind::Many) {
                break;
            }
        }
    } else {
        arg_specs.push(Str::lit("'*::arg:->args'"));
    }
    out.push_str("    _arguments -C \\\n");
    for si in 0..arg_specs.len() as u64 {
        if si + 1 < arg_specs.len() as u64 {
            out.push_str(&rt::text(&[&"        ", &arg_specs[si as usize], &" \\\n"]));
        } else {
            out.push_str(&rt::text(&[&"        ", &arg_specs[si as usize], &"\n"]));
        }
    }
    if !kids.is_empty() {
        let label: Str = if cmd == 0 {
            rt::text(&[&prog, &" command"])
        } else {
            rt::text(&[&cmd_path(s, cmd), &" command"])
        };
        out.push_str("    case $state in\n");
        out.push_str("        command)\n");
        out.push_str(&rt::text(&[
            &"            _describe -t commands ",
            &cmpl_squote(&label),
            &" commands\n",
        ]));
        if !pos_args.is_empty() {
            let first_pos = &s.args[pos_args[0] as usize];
            let first_hint: ArgHint = cmpl_hint(first_pos);
            if matches!(first_hint.kind, CompleteKind::Words) {
                let mv: &str = if !first_pos.value_name.is_empty() {
                    &first_pos.value_name
                } else {
                    &first_pos.field
                };
                out.push_str("            local -a pos_words\n");
                out.push_str("            pos_words=(");
                for w in first_hint.words.iter() {
                    out.push_str(&rt::text(&[&" ", &cmpl_squote(&cmpl_zdesc(w))]));
                }
                out.push_str(" )\n");
                out.push_str(&rt::text(&[
                    &"            _describe -t arguments ",
                    &cmpl_squote(mv),
                    &" pos_words\n",
                ]));
            } else if matches!(first_hint.kind, CompleteKind::Dirs) {
                out.push_str("            _files -/\n");
            } else if matches!(first_hint.kind, CompleteKind::Files) {
                out.push_str("            _files\n");
            }
        }
        out.push_str("            ;;\n");
        out.push_str("        args)\n");
        out.push_str("            case $words[1] in\n");
        for &k in kids.iter() {
            out.push_str("                ");
            out.push_str(&cmpl_squote(&s.cmds[k as usize].name));
            for alias in s.cmds[k as usize].aliases.iter() {
                out.push_str("|");
                out.push_str(&cmpl_squote(alias));
            }
            out.push_str(")\n");
            out.push_str(&rt::text(&[
                &"                    ",
                &zsh_cmd_fn_name(prog, k),
                &"\n",
            ]));
            out.push_str("                    ;;\n");
        }
        if !pos_args.is_empty() {
            let mut rest_specs: Vec<Str> = Vec::new();
            if matches!(s.args[pos_args[0] as usize].kind, Kind::Many) {
                rest_specs.push(zsh_pos_spec(&s.args[pos_args[0] as usize], 0));
            } else if pos_args.len() > 1 {
                for pi in 1..pos_args.len() as u64 {
                    let a = &s.args[pos_args[pi as usize] as usize];
                    rest_specs.push(zsh_pos_spec(a, pi));
                    if matches!(a.kind, Kind::Many) {
                        break;
                    }
                }
            }
            if !rest_specs.is_empty() {
                out.push_str("                *)\n");
                out.push_str("                    _arguments");
                for rs in rest_specs.iter() {
                    out.push_str(&rt::text(&[&" ", &rs]));
                }
                out.push_str("\n");
                out.push_str("                    ;;\n");
            }
        }
        out.push_str("            esac\n");
        out.push_str("            ;;\n");
        out.push_str("    esac\n");
    }
    out.push_str("}\n");
    out
}

/// The zsh script for `s`: one `_arguments` function per non-default command at every depth, with
/// command and flag aliases, ending by invoking the root function.
pub(crate) fn zsh_script(s: &Spec) -> Str {
    let prog = &s.cmds[0].name;
    let fn_name: Str = cmpl_ident(prog);
    let mut out: Str = rt::text(&[
        &"#compdef ",
        &cmpl_comment(prog),
        &"\n# zsh completion for ",
        &cmpl_comment(prog),
        &" -- generated by std.cli; edit the spec, not this file.\n",
    ]);
    for i in 0..s.cmds.len() as u64 {
        if !s.cmds[i as usize].is_default {
            out.push_str(&zsh_cmd_func(s, i));
        }
    }
    out.push_str(&rt::text(&[&fn_name, &" \"$@\"\n"]));
    out
}
