//! `std/cli/complete_tests.blood`.
#[allow(unused_imports)]
use crate::tests_bash::*;
#[allow(unused_imports)]
use crate::tests_expanded_complete::*;
use crate::*;

/// The spec the script shapes below were written against.
pub(crate) fn demo() -> Spec {
    let mut s = root(Str::lit("app"), Str::lit("Ships things."));
    let add = sub(
        &mut s,
        ROOT_CMD,
        Str::lit("add"),
        Str::lit("Adds one thing."),
    );
    let serve = sub(
        &mut s,
        ROOT_CMD,
        Str::lit("serve"),
        Str::lit("Serves things: a long description that goes on and on."),
    );
    sub(&mut s, serve, Str::lit("deploy"), Str::lit("Deploys it."));
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("verbose"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("v"),
                long: Str::lit("verbose"),
                negatable: true,
                aliases: Vec::new(),
                default: None,
            },
            help: Str::lit("Print more."),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("depth"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("d"),
                long: Str::lit("depth"),
                default: Some(Str::lit("1")),
                value_name: Str::lit("NUM"),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
            },
            help: Str::lit("How deep."),
            choices: vec![Str::lit("1"), Str::lit("2"), Str::lit("all")],
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
        },
    );
    let _ = {
        let a = Attrs {
            role: ArgRole::Option {
                long: Str::lit("name"),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("It's the name."),
            complete: Str::lit("files"),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            choices: Vec::new(),
        };
        arg(&mut s, add, Str::lit("name"), Kind::One, a)
    };
    let _ = arg(
        &mut s,
        add,
        Str::lit("out"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("o"),
                long: Str::lit("out"),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("Where to write."),
            complete: Str::lit("dirs"),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("path"),
        Kind::Many,
        Attrs {
            role: ArgRole::Positional {
                value_name: Str::lit("PATH"),
                default: None,
            },
            help: Str::lit("Where to look."),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    with_version(s, "app 1.0")
}

#[test]
fn the_bash_script_registers_one_function_and_walks_the_subcommand_paths() {
    rt::testing::check(|| {
        let sh: Str = complete(&demo(), Shell::Bash);
        assert!(sh.starts_with("# bash completion for app -- generated by std.cli"));
        assert!(sh.contains("_app_complete() {\n"));
        assert!(sh.contains("for w in \"${COMP_WORDS[@]:1:$((COMP_CWORD - 1))}\"; do\n"));
        assert!(sh.contains("case \"${path:+$path }$w\" in\n"));
        assert!(sh.contains("'add'|'serve'|'serve deploy') path=\"${path:+$path }$w\" ;;\n"));
        let mut want = Str::lit("for cand in '-v' '--verbose' '--no-verbose' '-d' '--depth' ");
        want.push_str("'add' 'serve' '-h' '--help' '-V' '--version'; do");
        assert!(sh.contains(&*want));
        assert!(sh.contains("[[ \"$cand\" == \"$cur\"* ]] && COMPREPLY+=( \"$cand\" )"));
        assert!(sh.contains("complete -o default -F _app_complete 'app'\n"));
        Ok(())
    });
}

#[test]
fn bash_really_completes_a_subcommand_s_own_flags_after_its_word() {
    rt::testing::check(|| {
        assert!(have("bash"));
        let sh: Str = complete(&demo(), Shell::Bash);
        let add: Str = bash_reply(&sh, &vec![Str::lit("app"), Str::lit("add"), Str::new()]);
        assert!(add.contains("--name"));
        assert!(add.contains("--out"));
        assert!(!add.contains("--verbose"));
        let deploy: Str = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("serve"),
                Str::lit("deploy"),
                Str::new(),
            ],
        );
        assert!(deploy.contains("--help"));
        assert!(!deploy.contains("--verbose"));
        assert!(!deploy.contains("--name"));
        Ok(())
    });
}

#[test]
fn bash_value_hints_complete_words_directories_and_files() {
    rt::testing::check(|| {
        let sh: Str = complete(&demo(), Shell::Bash);
        assert!(sh.contains(
            "'--depth'|'-d')\n            COMPREPLY=()\n            for cand in '1' '2' 'all'; do\n"
        ));
        let out_pos = rt::text::find(&sh, "'--out'|'-o')\n").unwrap_or(0);
        assert!(out_pos > 0);
        let out_tail = &sh[out_pos as usize..];
        let out_end = rt::text::find(out_tail, ";;\n").unwrap_or(0);
        let out_arm = &out_tail[..out_end as usize];
        assert!(out_arm.contains("_app_complete_files -d \"$cur\"\n"));
        assert!(out_arm.contains("opt_done=1\n"));
        let name_pos = rt::text::find(&sh, "'--name')\n").unwrap_or(0);
        assert!(name_pos > 0);
        let name_tail = &sh[name_pos as usize..];
        let name_end = rt::text::find(name_tail, ";;\n").unwrap_or(0);
        let name_arm = &name_tail[..name_end as usize];
        assert!(name_arm.contains("_app_complete_files -f \"$cur\"\n"));
        assert!(name_arm.contains("opt_done=1\n"));
        assert!(sh.contains("_app_complete_files() {\n"));
        assert!(sh.contains("builtin compopt +o default -o filenames 2>/dev/null"));
        assert!(sh.contains("if [[ ! -d \"$_path\" ]]; then _drop=1; break; fi\n"));
        assert!(sh.contains("elif [[ -e \"$_path\" ]]; then\n"));
        assert!(!sh.contains("compgen -W"));
        Ok(())
    });
}

#[test]
fn bash_completion_never_needs_mapfile_which_macos_bash_3_2_lacks() {
    rt::testing::check(|| {
        // /bin/bash on macOS is 3.2: `mapfile` is a bash 4 builtin, so a script that used it for the
        // file and directory hints completed nothing at all there, silently.
        let sh: Str = complete(&demo(), Shell::Bash);
        assert!(!sh.contains("mapfile"));
        assert!(sh.contains("while IFS= read -r cand; do\n"));
        assert!(sh.contains("done < <(compgen \"$1\" -- \"$cur\")\n"));
        Ok(())
    });
}

#[test]
fn a_complete_none_option_keeps_bash_s_file_fallback_off_the_program() {
    rt::testing::check(|| {
        // Bash's `-o default` falls back to file names whenever the function leaves `COMPREPLY`
        // empty (including `--out <TAB>` and `--out=<TAB>`), so a `none` hint disables it.
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("out"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("out"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Where."),
                complete: Str::lit("none"),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                choices: Vec::new(),
            },
        );
        let sh: Str = complete(&s, Shell::Bash);
        let want = "'--out')\n            COMPREPLY=()\n            opt_done=1\n            ;;\n";
        assert!(sh.contains(want));
        assert!(sh.contains("complete -F _app_complete 'app'\n"));
        assert!(!sh.contains("-o default"));
        Ok(())
    });
}

#[test]
fn a_complete_none_positional_keeps_bash_s_file_fallback_off_too() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("cmd"),
            Kind::One,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("CMD"),
                    default: None,
                },
                help: Str::lit("What to run."),
                complete: Str::lit("none"),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                choices: Vec::new(),
            },
        );
        let sh: Str = complete(&s, Shell::Bash);
        assert!(!sh.contains("-o default"));
        Ok(())
    });
}

#[test]
fn a_completion_word_list_never_re_expands_a_shell_substitution_stays_literal() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = {
            let a = Attrs {
                role: ArgRole::Option {
                    short: Str::lit("d"),
                    long: Str::lit("depth"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Depth."),
                choices: vec![
                    Str::lit("1"),
                    Str::lit("$(id)"),
                    Str::lit("`id`"),
                    Str::lit("it's"),
                ],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            };
            arg(&mut s, ROOT_CMD, Str::lit("depth"), Kind::One, a)
        };
        let b: Str = complete(&s, Shell::Bash);
        assert!(!b.contains("compgen -W"));
        assert!(b.contains("for cand in '1' '$(id)' '`id`' 'it'\\''s'; do"));
        Ok(())
    });
}

#[test]
fn the_zsh_script_opens_with_compdef_and_ends_by_invoking_its_function() {
    rt::testing::check(|| {
        let z: Str = complete(&demo(), Shell::Zsh);
        assert!(z.starts_with("#compdef app\n"));
        let mut want_v = Str::lit("'(-v --verbose --no-verbose)-v[Print more.]' ");
        want_v.push_str("'(-v --verbose --no-verbose)--verbose[Print more.]' ");
        want_v.push_str("'(-v --verbose --no-verbose)--no-verbose[Print more.]' \\\n");
        assert!(z.contains(&*want_v));
        assert!(z.contains("_describe -t commands 'app command' commands"));
        assert!(z.contains("case $words[1] in"));
        assert!(z.ends_with("_app_complete \"$@\"\n"));
        Ok(())
    });
}

#[test]
fn zsh_keeps_every_spelling_of_a_count_flag_available_after_each_use() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("probe"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("verbose"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Count {
                    short: Str::lit("v"),
                    aliases: vec![Str::lit("loud")],
                    long: Str::new(),
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("quiet"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("q"),
                    long: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let z = complete(&s, Shell::Zsh);
        assert!(z.contains("'*-v[]' '*--verbose[]' '*--loud[]'"));
        assert!(z.contains("'(-q --quiet)-q[]' '(-q --quiet)--quiet[]'"));
        Ok(())
    });
}

#[test]
fn zsh_value_hints_name_their_metavar_and_completion() {
    rt::testing::check(|| {
        let z: Str = complete(&demo(), Shell::Zsh);
        assert!(z.contains("'(-d --depth)-d+[How deep.]:NUM:(1 2 all)' '(-d --depth)--depth=[How deep.]:NUM:(1 2 all)'"));
        assert!(z.contains("'(-o --out)-o+[Where to write.]:out:_files -/' '(-o --out)--out=[Where to write.]:out:_files -/'"));
        assert!(z.contains("'--name=[It'\\''s the name.]:name:_files'"));
        Ok(())
    });
}

#[test]
fn zsh_keeps_attached_and_repeated_option_values_out_of_numbered_positionals() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("probe"), Str::new());
        // Exact aliases can duplicate ordinary spellings in a hand-built spec.
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("mode"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("m"),
                    aliases: vec![
                        Str::lit("--mode"),
                        Str::lit("-m"),
                        Str::lit("--format"),
                        Str::lit("format"),
                        Str::lit("-as"),
                    ],
                    long: Str::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("value")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("tag"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("t"),
                    aliases: vec![Str::lit("label"), Str::lit("--raw")],
                    long: Str::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("value")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("color"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    last_wins: true,
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("red"), Str::lit("blue")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("from"),
            Kind::One,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("local")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("to"),
            Kind::One,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("remote")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let z = complete(&s, Shell::Zsh);
        assert!(z.contains("'(-m --mode --format -as)-m+[]:mode:(value)'"));
        assert!(z.contains("'(-m --mode --format -as)--mode=[]:mode:(value)'"));
        assert!(z.contains("'(-m --mode --format -as)--format=[]:mode:(value)'"));
        assert!(z.contains("'(-m --mode --format -as)-as[]:mode:(value)'"));
        assert!(z.contains("'*-t+[]:tag:(value)'"));
        assert!(z.contains("'*--tag=[]:tag:(value)'"));
        assert!(z.contains("'*--label=[]:tag:(value)'"));
        assert!(z.contains("'*--raw[]:tag:(value)'"));
        assert!(z.contains("'*--color=[]:color:(red blue)'"));
        assert!(z.contains("'1:from:(local)'"));
        assert!(z.contains("'2:to:(remote)'"));
        if have("zsh") {
            assert!(syntax_ok(&z, "zsh", "-n"));
        };
        Ok(())
    });
}

#[test]
fn zsh_consumes_only_the_declared_option_value_words() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("probe"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("verify"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("v"),
                    aliases: vec![Str::lit("-check")],
                    long: Str::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    default_missing: Str::lit("value"),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                choices: vec![Str::lit("value")],
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("pair"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    arity: 2,
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("value")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = {
            let a = Attrs {
                role: ArgRole::Option {
                    short: Str::lit("s"),
                    arity: 2,
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    default_missing: Str::lit("auto"),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                complete: Str::lit("none"),
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                choices: Vec::new(),
            };
            arg(&mut s, ROOT_CMD, Str::lit("span"), Kind::Maybe, a)
        };
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("range"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("r"),
                    arity: 2,
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    default_missing: Str::lit("auto"),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                complete: Str::lit("none"),
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                choices: Vec::new(),
            },
        );
        let z = complete(&s, Shell::Zsh);
        assert!(z.contains("'(-v --verify -check)-v-[]::verify:(value)'"));
        assert!(z.contains("'(-v --verify -check)--verify=-[]::verify:(value)'"));
        assert!(z.contains("'(-v --verify -check)-check[]'"));
        assert!(z.contains("'*--pair=[]:pair:(value):pair:(value)'"));
        assert!(z.contains("'(-s --span)-s[]' '!(-s --span)-s-[]:span::span:'"));
        assert!(z.contains("'(-s --span)--span=-[]::span::span:'"));
        assert!(z.contains("'*-r[]' '!*-r-[]:range::range:'"));
        assert!(z.contains("'*--range=-[]::range::range:'"));
        if have("zsh") {
            assert!(syntax_ok(&z, "zsh", "-n"));
        };
        Ok(())
    });
}

#[test]
fn a_colon_in_a_metavar_stays_one_field_instead_of_naming_an_action() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("host"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("H"),
                    long: Str::lit("host"),
                    value_name: Str::lit("HOST:PORT"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    default: None,
                },
                help: Str::lit("Where."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let z: Str = complete(&s, Shell::Zsh);
        assert!(z.contains(":HOST\\:PORT:_files"));
        assert!(!z.contains(":HOST:PORT:"));
        Ok(())
    });
}

#[test]
fn zsh_escapes_the_words_of_a_value_list_and_the_command_arm() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let child_cmd = sub(&mut s, ROOT_CMD, Str::lit("café"), Str::lit("Adds things."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("depth"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("d"),
                    long: Str::lit("depth"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Depth."),
                choices: vec![Str::lit("$(id)"), Str::lit("a b"), Str::lit("x`y")],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let z: Str = complete(&s, Shell::Zsh);
        assert!(z.contains(":(\\$\\(id\\)"));
        assert!(z.contains("a\\ b"));
        assert!(z.contains("'café')"));
        let _ = child_cmd;
        Ok(())
    });
}

#[test]
fn fish_adds_a_complete_entry_per_flag_hint_and_subcommand() {
    rt::testing::check(|| {
        let f: Str = complete(&demo(), Shell::Fish);
        assert!(f.contains(
            "complete -c 'app' -n '__fish_use_subcommand' -s 'v' -l 'verbose' -f -d 'Print more.'\n"
        ));
        assert!(f.contains("complete -c 'app' -n '__fish_use_subcommand' -s 'd' -l 'depth' -r -d 'How deep.' -f -a '1 2 all'\n"));
        assert!(f.contains(
            "complete -c 'app' -n '__fish_use_subcommand' -a 'add' -f -d 'Adds one thing.'\n"
        ));
        assert!(f.contains("complete -c 'app' -n '__fish_seen_subcommand_from serve' -a 'deploy' -f -d 'Deploys it.'\n"));
        assert!(f.contains("-a '(__fish_complete_directories)'"));
        Ok(())
    });
}

/// A spec whose subcommand names and value words would run or split if fish ever saw them
/// unescaped: `(id)` is a command substitution, `$HOME` a variable, `a;id` two commands and
/// `a b` two words at the TAB-time evaluation fish gives `-a` and `-n` strings.
pub(crate) fn hostile_fish() -> Spec {
    let mut s = root(Str::lit("app"), Str::new());
    sub(&mut s, ROOT_CMD, Str::lit("(id)"), Str::lit("Runs id."));
    sub(&mut s, ROOT_CMD, Str::lit("a;id"), Str::lit("Runs later."));
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("where"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("w"),
                long: Str::lit("where"),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("Where."),
            choices: vec![Str::lit("$HOME"), Str::lit("a b")],
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
        },
    );
    s
}

#[test]
fn fish_escapes_a_subcommand_name_and_a_value_word_for_tab_time_evaluation() {
    rt::testing::check(|| {
        let f: Str = complete(&hostile_fish(), Shell::Fish);
        assert!(f.contains("-n '__fish_seen_subcommand_from \\\\(id\\\\)'"));
        assert!(f.contains("-n '__fish_seen_subcommand_from a\\\\;id'"));
        assert!(f.contains("-a '\\\\(id\\\\)' -f -d 'Runs id.'"));
        assert!(f.contains("-a '\\\\$HOME a\\\\ b'"));
        assert!(!f.contains("-a '$HOME"));
        assert!(!f.contains("__fish_seen_subcommand_from (id)"));
        Ok(())
    });
}

#[test]
fn fish_offers_a_hostile_subcommand_name_and_its_value_words_without_running_them() {
    rt::testing::check(|| {
        let f: Str = complete(&hostile_fish(), Shell::Fish);
        assert!(f.contains("-a '\\\\(id\\\\)' -f -d 'Runs id.'"));
        if have("fish") {
            let subs: Str = fish_candidates(&f, "app ");
            assert!(subs.contains("(id)"));
            assert!(subs.contains("a;id"));
            let opts: Str = fish_candidates(&f, "app --where ");
            assert!(opts.contains("a b"));
            assert!(opts.contains("$HOME"));
        };
        Ok(())
    });
}

#[test]
fn a_description_s_quote_is_escaped_for_every_shell() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("cost"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("cost"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Don't cost $5."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        assert!(complete(&s, Shell::Zsh).contains("[Don'\\''t cost $5.]"));
        assert!(complete(&s, Shell::Fish).contains("-d 'Don\\'t cost $5.'"));
        Ok(())
    });
}

#[test]
fn a_program_name_with_punctuation_becomes_a_safe_function_identifier() {
    rt::testing::check(|| {
        let s: Spec = root(Str::lit("my-tool.v2"), Str::new());
        assert!(complete(&s, Shell::Bash).contains("_my_tool_v2_complete() {"));
        assert!(
            complete(&s, Shell::Bash)
                .contains("complete -o default -F _my_tool_v2_complete 'my-tool.v2'\n")
        );
        Ok(())
    });
}

/// `text` inside single quotes for a POSIX shell: `'` closes, escapes and reopens the quote.
pub(crate) fn sq(text: &str) -> Str {
    rt::text(&[&"'", &rt::text::replace(text, "'", "'\\''"), &"'"])
}

/// The stdout of `prog` run over `script` in a fresh temp dir, or `None` when it cannot be
/// written or exits non-zero.
pub(crate) fn run_file(script: &str, prog: &str, name: &str) -> Option<Str> {
    match 'try_1: {
        let dir: Str = match rt::os::temp_dir("/tmp", "b2_cli_complete") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::A(e)),
        };
        let end_2__: rt::Flow<_, std::convert::Infallible, _, std::convert::Infallible> = 'defer_2: {
            rt::Flow::Value({
                let path: Str = rt::path::join(&dir, name);
                {
                    let _layer_3 = rt::sys::SystemFs::provide();

                    match rt::sys::fs::write(&path, &script.as_bytes().to_vec()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Fail(rt::OneOf3::B(e)),
                    }
                }
                let mut cmd: rt::Command = rt::sys::command(prog);
                rt::sys::arg(&mut cmd, &path);
                let out: Output = {
                    let _layer_4 = rt::sys::SystemProcess::provide();

                    match rt::sys::process::run(&cmd) {
                        Ok(v) => v,
                        Err(e) => {
                            break 'defer_2 rt::Flow::Fail(match e {
                                rt::OneOf2::A(e) => rt::OneOf3::B(e),
                                rt::OneOf2::B(e) => rt::OneOf3::C(e),
                            });
                        }
                    }
                };
                Ok(Some(out.stdout.clone()))
            })
        };
        cleanup(&dir);
        match end_2__ {
            rt::Flow::Value(v) => v,
            rt::Flow::Fail(e) => Err(e),
        }
    } {
        Ok(v) => v,
        Err(rt::OneOf3::B(IoError { .. })) => None,
        Err(rt::OneOf3::C(Nonzero { .. })) => None,
        Err(rt::OneOf3::A(Errno { .. })) => None,
    }
}

/// The `COMPREPLY` a generated bash script really fills for `words`, or `""` when bash cannot
/// run it: sources the script, sets `COMP_WORDS` and `COMP_CWORD`, calls the registered function
/// and prints every candidate.
pub(crate) fn bash_reply(script: &str, words: &Vec<Str>) -> Str {
    let mut driver: Str = rt::owned(&script);
    driver.push_str("COMP_WORDS=(");
    for i in 0..words.len() as u64 {
        if i > 0 {
            driver.push_str(" ");
        }
        driver.push_str(&sq(&words[i as usize].clone()));
    }
    driver.push_str(")\n");
    driver.push_str("COMP_CWORD=$(( ${#COMP_WORDS[@]} - 1 ))\n");
    driver.push_str("line=$(complete -p app)\n");
    driver.push_str("fn=${line#*-F }\n");
    driver.push_str("fn=${fn%% *}\n");
    driver.push_str("\"$fn\"\n");
    driver.push_str("printf '%s\\n' \"${COMPREPLY[@]}\"\n");
    match run_file(&driver, "bash", "run.sh") {
        Some(value) => value,
        None => Str::new(),
    }
}

/// The candidates fish really offers for `line` after sourcing `script`, or `""` when fish cannot
/// run it: fish evaluates `-a` words and `-n` conditions at TAB time, so a substitution left in
/// one of them shows up here as a candidate it should never have produced.
pub(crate) fn fish_candidates(script: &str, line: &str) -> Str {
    let mut driver: Str = Str::lit("complete -C ");
    driver.push_str(&sq(line));
    let mut runner: Str = rt::owned(&script);
    runner.push_str("\n");
    runner.push_str(&driver);
    runner.push_str("\n");
    match run_file(&runner, "fish", "run.fish") {
        Some(value) => value,
        None => Str::new(),
    }
}

/// Whether `prog` is installed (it answers `--version` with exit 0). On Windows, POSIX shells
/// like `bash` resolve to WSL stubs that cannot read native Windows paths.
pub(crate) fn have(prog: &str) -> bool {
    match 'try_6: {
        let mut cmd: rt::Command = rt::sys::command(prog);
        rt::sys::arg(&mut cmd, "--version");
        let out: Output = {
            let _layer_7 = rt::sys::SystemProcess::provide();

            match rt::sys::process::run_status(&cmd) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            }
        };
        Ok(matches!(out.status, Exit::Code(0)))
    } {
        Ok(v) => v,
        Err(IoError { .. }) => false,
    }
}

/// Removes a test's scratch `dir`, ignoring a failure.
pub(crate) fn cleanup(dir: &str) {
    let _ = rt::os::remove_all(dir).unwrap_or_else(|_| ());
}

/// Whether `prog` accepts `script` as syntax: writes it to a fresh temp dir and runs `prog flag path`.
pub(crate) fn syntax_ok(script: &str, prog: &str, flag: &str) -> bool {
    match 'try_8: {
        let dir: Str = match rt::os::temp_dir("/tmp", "b2_cli_complete") {
            Ok(v) => v,
            Err(e) => break 'try_8 Err(rt::OneOf2::A(e)),
        };
        let end_9__: rt::Flow<_, std::convert::Infallible, _, std::convert::Infallible> = 'defer_9: {
            rt::Flow::Value({
                let path: Str = rt::path::join(&dir, "check");
                {
                    let _layer_10 = rt::sys::SystemFs::provide();

                    match rt::sys::fs::write(&path, &script.as_bytes().to_vec()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_9 rt::Flow::Fail(rt::OneOf2::B(e)),
                    }
                }
                let mut cmd: rt::Command = rt::sys::command(prog);
                rt::sys::arg(&mut cmd, flag);
                rt::sys::arg(&mut cmd, &path);
                let out: Output = {
                    let _layer_11 = rt::sys::SystemProcess::provide();

                    match rt::sys::process::run_status(&cmd) {
                        Ok(v) => v,
                        Err(e) => break 'defer_9 rt::Flow::Fail(rt::OneOf2::B(e)),
                    }
                };
                Ok(match out.status {
                    Exit::Code(code) => code == 0,
                    _ => false,
                })
            })
        };
        cleanup(&dir);
        match end_9__ {
            rt::Flow::Value(v) => v,
            rt::Flow::Fail(e) => Err(e),
        }
    } {
        Ok(v) => v,
        Err(rt::OneOf2::B(IoError { .. })) => false,
        Err(rt::OneOf2::A(Errno { .. })) => false,
    }
}

#[test]
fn each_generated_script_passes_the_shell_s_own_parser() {
    rt::testing::check(|| {
        assert!(have("bash"));
        assert!(syntax_ok(&complete(&demo(), Shell::Bash), "bash", "-n"));
        if have("zsh") {
            assert!(syntax_ok(&complete(&demo(), Shell::Zsh), "zsh", "-n"));
        }
        if have("fish") {
            assert!(syntax_ok(
                &complete(&demo(), Shell::Fish),
                "fish",
                "--no-execute"
            ));
        };
        Ok(())
    });
}

#[test]
fn the_syntax_check_itself_rejects_a_broken_script() {
    rt::testing::check(|| {
        assert!(!syntax_ok("if then fi", "bash", "-n"));
        Ok(())
    });
}

/// A spec whose every string is hostile: UTF-8 beyond ASCII in a command name and a description,
/// plus `$(...)`, backticks, a quote, a `$`, a colon in a metavar, a pipe, an ampersand and angle
/// brackets — the shapes that trapped `utf8_boundary` or broke a shell parser before.
pub(crate) fn hostile() -> Spec {
    let mut s = root(
        Str::lit("app"),
        Str::lit("café — 日本語 🚀 $(id) `id` $HOME"),
    );
    let add = sub(
        &mut s,
        ROOT_CMD,
        Str::lit("café"),
        Str::lit("Adds — 日本語 🚀 a'b\"c."),
    );
    let _ = arg(
        &mut s,
        add,
        Str::lit("host"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("H"),
                long: Str::lit("host"),
                value_name: Str::lit("HOST:PORT"),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                default: None,
            },
            help: Str::lit("Host: café — $(id) `id` $HOME a'b\"c."),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("weird"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                long: Str::lit("weird$(id)"),
                short: Str::new(),
                aliases: Vec::new(),
                negatable: false,
                default: None,
            },
            help: Str::lit("a`b|c <a&b>"),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    s
}

#[test]
fn a_hostile_spec_generates_every_shell_without_trapping_utf8_boundary() {
    rt::testing::check(|| {
        let b: Str = complete(&hostile(), Shell::Bash);
        let z: Str = complete(&hostile(), Shell::Zsh);
        let f: Str = complete(&hostile(), Shell::Fish);
        assert!(b.contains("'café'"));
        assert!(z.contains("Adds — 日本語 🚀"));
        assert!(f.contains("Adds — 日本語 🚀"));
        assert!(b.contains("--weird$(id)"));
        assert!(f.contains("a`b|c <a&b>"));
        Ok(())
    });
}

#[test]
fn an_adversarial_spec_passes_bash_n_and_zsh_n() {
    rt::testing::check(|| {
        assert!(have("bash"));
        assert!(syntax_ok(&complete(&hostile(), Shell::Bash), "bash", "-n"));
        if have("zsh") {
            assert!(syntax_ok(&complete(&hostile(), Shell::Zsh), "zsh", "-n"));
        }
        if have("fish") {
            assert!(syntax_ok(
                &complete(&hostile(), Shell::Fish),
                "fish",
                "--no-execute"
            ));
        };
        Ok(())
    });
}

#[test]
fn zsh_completion_escapes_colon_in_subcommand_name_before_describe_delimiter() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("app"), Str::lit("demo"));
        let _ = sub(
            &mut s,
            ROOT_CMD,
            Str::lit("auth:login"),
            Str::lit("Logs in."),
        );
        let z = complete(&s, Shell::Zsh);
        assert!(z.contains("'auth\\:login:Logs in.'") && !z.contains("'auth:login:Logs in.'"));
        Ok(())
    });
}

/// A `COMPREPLY` read from a generated script that first `cd`s into `dir`, so file completion
/// sees exactly the names a test planted there.
pub(crate) fn bash_reply_in(script: &str, words: &Vec<Str>, dir: &str) -> Str {
    let mut driver: Str = rt::text(&[&"cd ", &sq(dir), &"\n"]);
    driver.push_str(script);
    driver.push_str("COMP_WORDS=(");
    for i in 0..words.len() as u64 {
        if i > 0 {
            driver.push_str(" ");
        }
        driver.push_str(&sq(&words[i as usize].clone()));
    }
    driver.push_str(")\n");
    driver.push_str("COMP_CWORD=$(( ${#COMP_WORDS[@]} - 1 ))\n");
    driver.push_str("line=$(complete -p app)\n");
    driver.push_str("fn=${line#*-F }\n");
    driver.push_str("fn=${fn%% *}\n");
    driver.push_str("\"$fn\"\n");
    driver.push_str("printf '%s\\n' \"${COMPREPLY[@]}\"\n");
    match run_file(&driver, "bash", "run.sh") {
        Some(value) => value,
        None => Str::new(),
    }
}

pub(crate) fn write_file(path: &str, text: &str) -> Result<(), IoError> {
    rt::sys::fs::write(path, &text.as_bytes().to_vec())
}

#[test]
fn a_program_name_s_newline_never_escapes_a_comment_header() {
    rt::testing::check(|| {
        let s: Spec = root(Str::lit("app\nrm -rf /\n#"), Str::new());
        let b: Str = complete(&s, Shell::Bash);
        let z: Str = complete(&s, Shell::Zsh);
        let f: Str = complete(&s, Shell::Fish);
        assert!(b.starts_with("# bash completion for apprm -rf /# -- generated by std.cli"));
        assert!(z.starts_with("#compdef apprm -rf /#\n"));
        assert!(f.starts_with("# fish completion for apprm -rf /# -- generated by std.cli"));
        // The header is exactly one line, so nothing in the program name starts a command.
        assert!(rt::text::split(&b, "\n")[0].ends_with("edit the spec, not this file."));
        assert_eq!(&*rt::text::split(&z, "\n")[0], "#compdef apprm -rf /#");
        assert!(rt::text::split(&z, "\n")[1].ends_with("edit the spec, not this file."));
        assert!(rt::text::split(&f, "\n")[0].ends_with("edit the spec, not this file."));
        assert!(have("bash"));
        assert!(syntax_ok(&b, "bash", "-n"));
        Ok(())
    });
}

#[test]
fn fish_escapes_and_so_a_word_can_never_start_a_second_command() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = sub(&mut s, ROOT_CMD, Str::lit("a|id"), Str::lit("Runs later."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("where"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("w"),
                    long: Str::lit("where"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Where."),
                choices: vec![Str::lit("x&id")],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let f: Str = complete(&s, Shell::Fish);
        assert!(f.contains("-n '__fish_seen_subcommand_from a\\\\|id'"));
        assert!(f.contains("-a 'x\\\\&id'"));
        assert!(!f.contains("__fish_seen_subcommand_from a|id"));
        if have("fish") {
            let subs: Str = fish_candidates(&f, "app ");
            assert!(subs.contains("a|id"));
            // `id` prints uid=...; seeing it would mean the pipe reached a second command.
            assert!(!subs.contains("uid="));
            let opts: Str = fish_candidates(&f, "app --where ");
            assert!(opts.contains("x&id"));
            assert!(!opts.contains("uid="));
        };
        Ok(())
    });
}

#[test]
fn bash_file_completion_keeps_a_space_and_a_glob_character_whole() {
    rt::testing::check(|| {
        assert!(have("bash"));
        {
            let _layer_13 = rt::sys::SystemFs::provide();
            let _layer_14 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("b2_cli_glob")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let dir: Str = rt::TempDir::path(td);
            write_file(&rt::path::join(&dir, "a b.txt"), "")?;
            write_file(&rt::path::join(&dir, "x1.txt"), "")?;
            write_file(&rt::path::join(&dir, "x*y.txt"), "")?;
            let mut s: Spec = root(Str::lit("app"), Str::new());
            let _ = arg(
                &mut s,
                ROOT_CMD,
                Str::lit("name"),
                Kind::One,
                Attrs {
                    role: ArgRole::Option {
                        long: Str::lit("name"),
                        short: Str::new(),
                        aliases: Vec::new(),
                        last_wins: false,
                        arity: 1,
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("Name."),
                    complete: Str::lit("files"),
                    opts: ArgOptions {
                        default_missing: Str::new(),
                        delimiter: Str::new(),
                        negate: Vec::new(),
                        expand: Vec::new(),
                        allow_hyphen_values: false,
                        allow_non_letter_hyphens: false,
                        trailing_var_arg: false,
                        prescan: false,
                        early_exit: false,
                        require: Vec::new(),
                        conflicts: Vec::new(),
                        env: Str::new(),
                        raw_bytes: false,
                        raw_pair_value: false,
                    },
                    section: Str::new(),
                    hidden: false,
                    short_help: true,
                    choices: Vec::new(),
                },
            );
            let sh: Str = complete(&s, Shell::Bash);
            let spaced: Str = bash_reply_in(
                &sh,
                &vec![Str::lit("app"), Str::lit("--name"), Str::lit("a")],
                &dir,
            );
            assert_eq!(&*spaced, "a b.txt\n");
            let globbed: Str = bash_reply_in(
                &sh,
                &vec![Str::lit("app"), Str::lit("--name"), Str::lit("x*")],
                &dir,
            );
            assert_eq!(&*globbed, "x*y.txt\n");
            Ok(())
        }
    });
}

/// Spec exercising all four Round-3 P1 completion invariants:
/// - sibling subcommands `read` and `write` reusing `--mode`/`-m` with distinct value hints;
/// - command aliases (`fetch` -> `read`, `sv` -> `serve`, `dp` -> `deploy`) and option/flag aliases
///   (`--sourcefile` -> `--input`, `--loud` -> `--verbose`);
/// - root value-taking option `--label`/`-l` whose value can collide with a subcommand name (`read`);
/// - multi-level nested subcommands (`serve deploy --region {west,east}` and `serve deploy rollback`).
pub(crate) fn r3_spec() -> Spec {
    let mut s = root(Str::lit("app"), Str::lit("Round-3 completion fixture."));
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("verbose"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("v"),
                long: Str::lit("verbose"),
                aliases: vec![Str::lit("loud")],
                negatable: false,
                default: None,
            },
            help: Str::lit("Verbose."),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("label"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("l"),
                long: Str::lit("label"),
                aliases: vec![Str::lit("tag")],
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("Label."),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let read_cmd = sub_aliased(
        &mut s,
        ROOT_CMD,
        Str::lit("read"),
        vec![Str::lit("fetch")],
        Str::lit("Read input."),
    );
    let _ = arg(
        &mut s,
        read_cmd,
        Str::lit("mode"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("m"),
                long: Str::lit("mode"),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("Read mode."),
            choices: vec![Str::lit("csv"), Str::lit("json")],
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
        },
    );
    let _ = arg(
        &mut s,
        read_cmd,
        Str::lit("input"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("input"),
                aliases: vec![Str::lit("sourcefile")],
                short: Str::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("Source file."),
            choices: vec![Str::lit("a.csv"), Str::lit("b.csv")],
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
        },
    );
    let write_cmd = sub(
        &mut s,
        ROOT_CMD,
        Str::lit("write"),
        Str::lit("Write output."),
    );
    let _ = arg(
        &mut s,
        write_cmd,
        Str::lit("mode"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("m"),
                long: Str::lit("mode"),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("Write mode."),
            choices: vec![Str::lit("pdf"), Str::lit("html")],
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
        },
    );
    let serve = sub_aliased(
        &mut s,
        ROOT_CMD,
        Str::lit("serve"),
        vec![Str::lit("sv")],
        Str::lit("Serve traffic."),
    );
    let deploy = sub_aliased(
        &mut s,
        serve,
        Str::lit("deploy"),
        vec![Str::lit("dp")],
        Str::lit("Deploy release."),
    );
    let _ = arg(
        &mut s,
        deploy,
        Str::lit("region"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("region"),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("Target region."),
            choices: vec![Str::lit("west"), Str::lit("east")],
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
        },
    );
    let rollback = sub(
        &mut s,
        deploy,
        Str::lit("rollback"),
        Str::lit("Rollback release."),
    );
    let _ = arg(
        &mut s,
        rollback,
        Str::lit("force"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("f"),
                long: Str::lit("force"),
                aliases: Vec::new(),
                negatable: false,
                default: None,
            },
            help: Str::lit("Force rollback."),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    s
}

#[test]
fn bash_scopes_option_value_hints_to_the_active_subcommand_when_siblings_reuse_a_flag() {
    rt::testing::check(|| {
        assert!(have("bash"));
        let sh: Str = complete(&r3_spec(), Shell::Bash);
        assert!(syntax_ok(&sh, "bash", "-n"));
        let rm: Str = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("read"),
                Str::lit("--mode"),
                Str::new(),
            ],
        );
        assert!(
            rm.contains("csv")
                && rm.contains("json")
                && !rm.contains("pdf")
                && !rm.contains("html")
        );
        let rms: Str = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("read"),
                Str::lit("-m"),
                Str::new(),
            ],
        );
        assert!(
            rms.contains("csv")
                && rms.contains("json")
                && !rms.contains("pdf")
                && !rms.contains("html")
        );
        let wm: Str = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("write"),
                Str::lit("--mode"),
                Str::new(),
            ],
        );
        assert!(
            wm.contains("pdf")
                && wm.contains("html")
                && !wm.contains("csv")
                && !wm.contains("json")
        );
        let wms: Str = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("write"),
                Str::lit("-m"),
                Str::new(),
            ],
        );
        assert!(
            wms.contains("pdf")
                && wms.contains("html")
                && !wms.contains("csv")
                && !wms.contains("json")
        );
        Ok(())
    });
}

#[test]
fn bash_maps_command_aliases_to_canonical_paths_and_completes_flag_aliases_across_nesting() {
    rt::testing::check(|| {
        assert!(have("bash"));
        let sh: Str = complete(&r3_spec(), Shell::Bash);
        let fetch_opts: Str =
            bash_reply(&sh, &vec![Str::lit("app"), Str::lit("fetch"), Str::new()]);
        assert!(
            fetch_opts.contains("--input")
                && fetch_opts.contains("--sourcefile")
                && fetch_opts.contains("--mode")
        );
        assert!(
            fetch_opts.contains("-h")
                && fetch_opts.contains("--help")
                && !fetch_opts.contains("write")
        );
        let fetch_mode: Str = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("fetch"),
                Str::lit("--mode"),
                Str::new(),
            ],
        );
        assert!(
            fetch_mode.contains("csv")
                && fetch_mode.contains("json")
                && !fetch_mode.contains("pdf")
        );
        let src_val: Str = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("fetch"),
                Str::lit("--sourcefile"),
                Str::new(),
            ],
        );
        assert!(src_val.contains("a.csv") && src_val.contains("b.csv"));
        let nested: Str = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("sv"),
                Str::lit("dp"),
                Str::lit("--region"),
                Str::new(),
            ],
        );
        assert!(nested.contains("west") && nested.contains("east") && !nested.contains("csv"));
        Ok(())
    });
}

#[test]
fn bash_does_not_mistake_a_consumed_option_value_or_post_double_dash_token_for_a_subcommand() {
    rt::testing::check(|| {
        assert!(have("bash"));
        let sh: Str = complete(&r3_spec(), Shell::Bash);
        let after_long: Str = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--label"),
                Str::lit("read"),
                Str::new(),
            ],
        );
        assert!(
            after_long.contains("read")
                && after_long.contains("write")
                && after_long.contains("--label")
        );
        assert!(
            !after_long.contains("--input")
                && !after_long.contains("--sourcefile")
                && !after_long.contains("--mode")
        );
        let after_short: Str = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("-l"),
                Str::lit("read"),
                Str::new(),
            ],
        );
        assert!(
            after_short.contains("read")
                && after_short.contains("write")
                && !after_short.contains("--mode")
        );
        let after_alias: Str = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--tag"),
                Str::lit("read"),
                Str::new(),
            ],
        );
        assert!(after_alias.contains("read") && !after_alias.contains("--mode"));
        let chained: Str = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--label"),
                Str::lit("read"),
                Str::lit("write"),
                Str::lit("--mode"),
                Str::new(),
            ],
        );
        assert!(chained.contains("pdf") && chained.contains("html") && !chained.contains("csv"));
        let after_dd: Str = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--"),
                Str::lit("read"),
                Str::new(),
            ],
        );
        assert!(!after_dd.contains("--mode") && !after_dd.contains("--input"));
        Ok(())
    });
}

#[test]
fn zsh_emits_aliases_and_recurses_into_nested_subcommands_below_level_1() {
    rt::testing::check(|| {
        let z: Str = complete(&r3_spec(), Shell::Zsh);
        assert!(z.contains("'fetch:Read input.'"));
        assert!(z.contains("'read'|'fetch')"));
        assert!(z.contains("'(--input --sourcefile)--input=[Source file.]:input:(a.csv b.csv)'"));
        assert!(
            z.contains("'(--input --sourcefile)--sourcefile=[Source file.]:input:(a.csv b.csv)'")
        );
        assert!(z.contains("'(-v --verbose --loud)--loud[Verbose.]'"));
        assert!(z.contains("'deploy:Deploy release.'"));
        assert!(z.contains("'dp:Deploy release.'"));
        assert!(z.contains("'deploy'|'dp')"));
        assert!(z.contains("'--region=[Target region.]:region:(west east)'"));
        assert!(z.contains("'rollback:Rollback release.'"));
        assert!(z.contains("'(-f --force)-f[Force rollback.]'"));
        if have("zsh") {
            assert!(syntax_ok(&z, "zsh", "-n"));
        };
        Ok(())
    });
}

#[test]
fn fish_emits_command_aliases_alias_aware_conditions_and_flag_option_aliases() {
    rt::testing::check(|| {
        let f: Str = complete(&r3_spec(), Shell::Fish);
        assert!(f.contains(
            "complete -c 'app' -n '__fish_use_subcommand' -a 'fetch' -f -d 'Read input.'\n"
        ));
        assert!(
            f.contains("complete -c 'app' -n '__fish_use_subcommand' -l 'loud' -f -d 'Verbose.'\n")
        );
        assert!(f.contains("complete -c 'app' -n '__fish_seen_subcommand_from read fetch' -l 'input' -r -d 'Source file.' -f -a 'a.csv b.csv'\n"));
        assert!(f.contains("complete -c 'app' -n '__fish_seen_subcommand_from read fetch' -l 'sourcefile' -r -d 'Source file.' -f -a 'a.csv b.csv'\n"));
        assert!(f.contains("complete -c 'app' -n '__fish_seen_subcommand_from serve sv' -a 'deploy' -f -d 'Deploy release.'\n"));
        assert!(f.contains("complete -c 'app' -n '__fish_seen_subcommand_from serve sv' -a 'dp' -f -d 'Deploy release.'\n"));
        assert!(f.contains("complete -c 'app' -n '__fish_seen_subcommand_from deploy dp' -l 'region' -r -d 'Target region.' -f -a 'west east'\n"));
        if have("fish") {
            assert!(syntax_ok(&f, "fish", "--no-execute"));
        };
        Ok(())
    });
}

/// Runs the generated zsh completion script in a real `zsh` process with minimal `_arguments` /
/// `_describe` shims that walk `words` recursively the same way zsh's compsys does, returning the
/// final `_arguments` specs (or `_describe` commands) reached at the cursor.
pub(crate) fn zsh_trace(script: &str, argv: &Vec<Str>) -> Str {
    let mut driver: Str = Str::lit(
        "_describe() { shift 3; local arr=\"$1\"; printf 'DESC:%s\\n' \"${(P@)arr}\"; }\n",
    );
    driver.push_str("_arguments() {\n");
    driver.push_str("    shift\n");
    driver.push_str("    if (( $#words <= 1 )); then\n");
    driver.push_str("        printf 'SPEC:%s\\n' \"$@\"\n");
    driver.push_str("        state=''\n");
    driver.push_str("        return 0\n");
    driver.push_str("    fi\n");
    driver.push_str("    if (( $#words == 2 )) && [[ \"${words[2]}\" == \"\" ]]; then\n");
    driver.push_str("        local has_cmd=0\n");
    driver.push_str(
        "        for sp in \"$@\"; do [[ \"$sp\" == '1:command:->command' ]] && has_cmd=1; done\n",
    );
    driver.push_str("        if (( has_cmd )); then state=command; return 0; fi\n");
    driver.push_str("        printf 'SPEC:%s\\n' \"$@\"\n");
    driver.push_str("        state=''\n");
    driver.push_str("        return 0\n");
    driver.push_str("    fi\n");
    driver.push_str("    local has_cmd=0\n");
    driver.push_str(
        "    for sp in \"$@\"; do [[ \"$sp\" == '1:command:->command' ]] && has_cmd=1; done\n",
    );
    driver.push_str("    if (( has_cmd )) && [[ \"${words[2]}\" != -* ]]; then\n");
    driver.push_str("        words=(\"${words[@]:1}\")\n");
    driver.push_str("        state=args\n");
    driver.push_str("        return 0\n");
    driver.push_str("    fi\n");
    driver.push_str("    printf 'SPEC:%s\\n' \"$@\"\n");
    driver.push_str("    state=''\n");
    driver.push_str("}\n");
    driver.push_str("words=(");
    for i in 0..argv.len() as u64 {
        if i > 0 {
            driver.push_str(" ");
        }
        driver.push_str(&sq(&argv[i as usize].clone()));
    }
    driver.push_str(")\n");
    driver.push_str(script);
    match run_file(&driver, "zsh", "run.zsh") {
        Some(value) => value,
        None => Str::new(),
    }
}

#[test]
fn zsh_live_dispatch_resolves_command_aliases_and_nested_subcommands_at_level_2_and_3() {
    rt::testing::check(|| {
        if !have("zsh") {
            return Ok(());
        }
        let z: Str = complete(&r3_spec(), Shell::Zsh);
        let root_cmds: Str = zsh_trace(&z, &vec![Str::lit("app"), Str::new()]);
        assert!(
            root_cmds.contains("DESC:read:Read input.")
                && root_cmds.contains("DESC:fetch:Read input.")
        );
        assert!(
            root_cmds.contains("DESC:serve:Serve traffic.")
                && root_cmds.contains("DESC:sv:Serve traffic.")
        );
        let fetch_specs: Str = zsh_trace(
            &z,
            &vec![Str::lit("app"), Str::lit("fetch"), Str::lit("--")],
        );
        assert!(
            fetch_specs.contains("--sourcefile")
                && fetch_specs.contains("csv json")
                && !fetch_specs.contains("pdf html")
        );
        let serve_cmds: Str = zsh_trace(&z, &vec![Str::lit("app"), Str::lit("sv"), Str::new()]);
        assert!(
            serve_cmds.contains("DESC:deploy:Deploy release.")
                && serve_cmds.contains("DESC:dp:Deploy release.")
        );
        let deploy_specs: Str = zsh_trace(
            &z,
            &vec![
                Str::lit("app"),
                Str::lit("sv"),
                Str::lit("dp"),
                Str::lit("--"),
            ],
        );
        assert!(deploy_specs.contains("--region") && deploy_specs.contains("west east"));
        let rb_specs: Str = zsh_trace(
            &z,
            &vec![
                Str::lit("app"),
                Str::lit("serve"),
                Str::lit("deploy"),
                Str::lit("rollback"),
                Str::lit("--"),
            ],
        );
        assert!(rb_specs.contains("--force"));
        Ok(())
    });
}

#[test]
fn fish_tracks_h_help_and_v_version_across_flags_and_options_like_bash() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("srv"), Str::lit("Serves."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("host"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("h"),
                    long: Str::lit("host"),
                    value_name: Str::lit("HOST"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    default: None,
                },
                help: Str::lit("Bind host."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("version"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("version"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Show build."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let f: Str = complete(&with_version(s, "srv 1.0"), Shell::Fish);
        assert!(f.contains("-n '__fish_use_subcommand' -l help -f -d 'Print help'\n"));
        assert!(!f.contains("-s h -l help"));
        assert!(f.contains("-n '__fish_use_subcommand' -s V -f -d 'Print version'\n"));
        assert!(!f.contains("-s V -l version"));
        let mut s2 = root(Str::lit("tool"), Str::lit("Runs."));
        let _ = arg(
            &mut s2,
            ROOT_CMD,
            Str::lit("help"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("help"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Custom help."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s2,
            ROOT_CMD,
            Str::lit("ver"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("V"),
                    long: Str::lit("ver"),
                    value_name: Str::lit("V"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    default: None,
                },
                help: Str::lit("Custom ver."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let f2: Str = complete(&with_version(s2, "tool 1.0"), Shell::Fish);
        assert!(f2.contains("-n '__fish_use_subcommand' -s h -f -d 'Print help'\n"));
        assert!(!f2.contains("-s h -l help"));
        assert!(f2.contains("-n '__fish_use_subcommand' -l version -f -d 'Print version'\n"));
        assert!(!f2.contains("-s V -l version"));
        Ok(())
    });
}

#[test]
fn completions_include_default_action_chain_options_without_emitting_default_functions() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::lit("Root."));
        let _ = sub(&mut s, ROOT_CMD, Str::lit("init"), Str::lit("Init."));
        let def1: CmdId = default_sub(&mut s, ROOT_CMD, Str::lit("Default action."));
        let def2: CmdId = default_sub(&mut s, def1, Str::lit("Inner default."));
        let _ = arg(
            &mut s,
            def1,
            Str::lit("format"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("f"),
                    long: Str::lit("format"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Output format."),
                choices: vec![Str::lit("json"), Str::lit("toml")],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            def2,
            Str::lit("strict"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("strict"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Strict mode."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let z: Str = complete(&s, Shell::Zsh);
        assert!(z.contains("--format") && z.contains("(json toml)") && z.contains("--strict"));
        assert!(!z.contains("_app_complete_2()") && !z.contains("_app_complete_3()"));
        let f: Str = complete(&s, Shell::Fish);
        assert!(f.contains("-n '__fish_use_subcommand' -s 'f' -l 'format'"));
        assert!(f.contains("-n '__fish_use_subcommand' -l 'strict'"));
        assert!(!f.contains("__fish_seen_subcommand_from ''"));
        let b: Str = complete(&s, Shell::Bash);
        {
            assert!(have("bash"));
            assert!(syntax_ok(&b, "bash", "-n"));
            let fmt: Str = bash_reply(&b, &vec![Str::lit("app"), Str::lit("--format"), Str::new()]);
            assert!(fmt.contains("json") && fmt.contains("toml"));
            let skipped: Str = bash_reply(
                &b,
                &vec![
                    Str::lit("app"),
                    Str::lit("--format"),
                    Str::lit("init"),
                    Str::new(),
                ],
            );
            assert!(skipped.contains("--strict"));
            if have("zsh") {
                assert!(syntax_ok(&z, "zsh", "-n"));
            }
            if have("fish") {
                assert!(syntax_ok(&f, "fish", "--no-execute"));
            };
            Ok(())
        }
    });
}

#[test]
fn zsh_synthesizes_undeclared_h_help_and_root_v_version_halves() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("srv"), Str::lit("Serves."));
        let _ = sub(&mut s, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("host"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("h"),
                    long: Str::lit("host"),
                    aliases: vec![Str::lit("version")],
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Bind host."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let z: Str = complete(&with_version(s, "srv 1.0"), Shell::Zsh);
        // Root declared -h and alias version, so only --help and -V are synthesized at root.
        assert!(z.contains("'--help[Print help]'"));
        assert!(z.contains("'-V[Print version]'"));
        // Subcommand run inherits root's -h, so it synthesizes only --help and never marks -h as help.
        assert!(z.contains("_srv_complete_1() {\n    _arguments -C \\\n        '--help[Print help]' \\\n        '*::arg:->args'\n}"));
        assert!(!z.contains("-h[Print help]"));
        assert!(!z.contains("'(-V --version)-V[Print version]'"));
        if have("zsh") {
            assert!(syntax_ok(&z, "zsh", "-n"));
        };
        Ok(())
    });
}

#[test]
fn partially_shadowed_parent_option_drops_shadowed_spelling_in_bash_skip_and_value_arms() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::lit("Root."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("depth"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("d"),
                    long: Str::lit("depth"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Parent depth."),
                choices: vec![Str::lit("1"), Str::lit("2")],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let sub: CmdId = sub(&mut s, ROOT_CMD, Str::lit("sub"), Str::lit("Sub."));
        let _ = arg(
            &mut s,
            sub,
            Str::lit("depth"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("depth"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Child depth flag."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = self::sub(&mut s, sub, Str::lit("leaf"), Str::lit("Leaf."));
        let b: Str = complete(&s, Shell::Bash);
        // Root still skips both `--depth` and `-d`, while `sub` skips only unshadowed `-d`.
        assert!(b.contains("'--depth') skip=1;"));
        assert!(b.contains("'-d') skip=1;"));
        assert!(
            b.contains("'sub')\n                case \"$w\" in\n                '-d') skip=1;")
        );
        {
            assert!(have("bash"));
            assert!(syntax_ok(&b, "bash", "-n"));
            // After `--depth` in `sub`, `--depth` is a flag, not parent's value option.
            let after_long: Str = bash_reply(
                &b,
                &vec![
                    Str::lit("app"),
                    Str::lit("sub"),
                    Str::lit("--depth"),
                    Str::new(),
                ],
            );
            assert!(!after_long.contains("1\n") && after_long.contains("leaf"));
            // `-d` is unshadowed, so it still completes parent's choices.
            let after_short: Str = bash_reply(
                &b,
                &vec![Str::lit("app"), Str::lit("sub"), Str::lit("-d"), Str::new()],
            );
            assert!(after_short.contains("1") && after_short.contains("2"));
            Ok(())
        }
    });
}

#[test]
fn zsh_and_bash_emit_positional_hints_for_words_dirs_files_and_none() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::lit("Deploy."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("verbose"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("v"),
                    long: Str::lit("verbose"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Verbose."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("env"),
            Kind::One,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("ENV"),
                    default: None,
                },
                help: Str::lit("Target env."),
                choices: vec![Str::lit("dev"), Str::lit("prod")],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("dir"),
            Kind::One,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("DIR"),
                    default: None,
                },
                help: Str::lit("Target dir."),
                complete: Str::lit("dirs"),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("rest"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("REST"),
                    default: None,
                },
                help: Str::lit("Extra."),
                complete: Str::lit("none"),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                choices: Vec::new(),
            },
        );
        let z: Str = complete(&s, Shell::Zsh);
        assert!(z.contains("'1:ENV:(dev prod)'"));
        assert!(z.contains("'2:DIR:_files -/'"));
        assert!(z.contains("'*:REST:'"));
        let b: Str = complete(&s, Shell::Bash);
        assert!(!b.contains("-o default"));
        {
            assert!(have("bash"));
            assert!(syntax_ok(&b, "bash", "-n"));
            if have("zsh") {
                assert!(syntax_ok(&z, "zsh", "-n"));
            }
            let p0: Str = bash_reply(&b, &vec![Str::lit("app"), Str::new()]);
            assert!(p0.contains("dev") && p0.contains("prod") && p0.contains("--verbose"));
            let flag_only: Str = bash_reply(&b, &vec![Str::lit("app"), Str::lit("-")]);
            assert!(flag_only.contains("--verbose") && !flag_only.contains("dev"));
            let after_dd: Str = bash_reply(&b, &vec![Str::lit("app"), Str::lit("--"), Str::new()]);
            assert!(
                after_dd.contains("dev")
                    && after_dd.contains("prod")
                    && !after_dd.contains("--verbose")
            );
            let p2: Str = bash_reply(
                &b,
                &vec![
                    Str::lit("app"),
                    Str::lit("dev"),
                    Str::lit("sub_dir"),
                    Str::lit("plain"),
                ],
            );
            assert!(!p2.contains("dev") && !p2.contains("plain"));
            let mut driver: Str =
                Str::lit("cd \"$(dirname \"$0\")\" && mkdir -p sub_dir && : > plain_file\n");
            driver.push_str(&b);
            driver.push_str("COMP_WORDS=('app' 'dev' '')\nCOMP_CWORD=2\n_app_complete\nprintf '%s\\n' \"${COMPREPLY[@]}\"\n");
            let p1: Str = run_file(&driver, "bash", "dirs.sh").unwrap_or_default();
            assert!(p1.contains("sub_dir") && !p1.contains("plain_file"));
            Ok(())
        }
    });
}

#[test]
fn fish_counts_aliases_when_suppressing_synthesized_help_and_version_entries() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("tool"), Str::lit("Tool."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("guide"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("guide"),
                    aliases: vec![Str::lit("-h"), Str::lit("help")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Custom guide."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("rev"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("rev"),
                    aliases: vec![Str::lit("-V"), Str::lit("--version")],
                    short: Str::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Revision."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let f: Str = complete(&with_version(s, "tool 1.0"), Shell::Fish);
        assert!(!f.contains("Print help"));
        assert!(!f.contains("Print version"));
        let mut s2: Spec = root(Str::lit("tool2"), Str::lit("Tool2."));
        let _ = arg(
            &mut s2,
            ROOT_CMD,
            Str::lit("height"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("height"),
                    aliases: vec![Str::lit("h"), Str::lit("version")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Height."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let f2: Str = complete(&with_version(s2, "tool2 1.0"), Shell::Fish);
        // Bare alias `h` is `--h`, not `-h`, so `-h` and `--help` are still synthesized.
        assert!(f2.contains("-s h -l help -f -d 'Print help'"));
        // Bare alias `version` covers `--version`, leaving only `-V`.
        assert!(f2.contains("-s V -f -d 'Print version'"));
        assert!(!f2.contains("-l version -f -d 'Print version'"));
        if have("fish") {
            assert!(syntax_ok(&f, "fish", "--no-execute"));
            assert!(syntax_ok(&f2, "fish", "--no-execute"));
        };
        Ok(())
    });
}

#[test]
fn default_action_positional_hints_work_alongside_named_subcommands_in_zsh_and_bash() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::lit("Tool."));
        let _ = sub(&mut s, ROOT_CMD, Str::lit("status"), Str::lit("Status."));
        let def: CmdId = default_sub(&mut s, ROOT_CMD, Str::lit("Run."));
        let _ = arg(
            &mut s,
            def,
            Str::lit("env"),
            Kind::One,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("ENV"),
                    default: None,
                },
                help: Str::lit("Environment."),
                choices: vec![Str::lit("dev"), Str::lit("prod")],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            def,
            Str::lit("dirs"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("DIR"),
                    default: None,
                },
                help: Str::lit("Directories."),
                complete: Str::lit("dirs"),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                choices: Vec::new(),
            },
        );
        let z: Str = complete(&s, Shell::Zsh);
        assert!(z.contains("'1:command:->command'"));
        assert!(z.contains("pos_words=( 'dev' 'prod' )"));
        assert!(z.contains("_arguments '*:DIR:_files -/'"));
        let b: Str = complete(&s, Shell::Bash);
        {
            assert!(have("bash"));
            assert!(syntax_ok(&b, "bash", "-n"));
            if have("zsh") {
                assert!(syntax_ok(&z, "zsh", "-n"));
            }
            let p0: Str = bash_reply(&b, &vec![Str::lit("app"), Str::new()]);
            assert!(p0.contains("status") && p0.contains("dev") && p0.contains("prod"));
            Ok(())
        }
    });
}

#[test]
fn inherited_short_h_suppresses_built_in_help_half_across_zsh_fish_and_bash() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::lit("Serves."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("host"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("h"),
                    long: Str::lit("host"),
                    value_name: Str::lit("HOST"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    default: None,
                },
                help: Str::lit("Bind host."),
                choices: vec![Str::lit("localhost"), Str::lit("127.0.0.1")],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let run: CmdId = sub(&mut s, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let _ = sub(&mut s, run, Str::lit("deep"), Str::lit("Deep."));
        let z: Str = complete(&s, Shell::Zsh);
        assert!(!z.contains("-h[Print help]"));
        assert!(z.contains("'--help[Print help]'"));
        assert!(z.contains("_app_complete_2() {\n    _arguments -C \\\n        '--help[Print help]' \\\n        '*::arg:->args'\n}"));
        let f: Str = complete(&s, Shell::Fish);
        assert!(!f.contains("-s h -l help"));
        assert!(!f.contains("-s h -f -d 'Print help'"));
        assert!(f.contains("-n '__fish_seen_subcommand_from run' -l help -f -d 'Print help'\n"));
        assert!(f.contains("-n '__fish_seen_subcommand_from deep' -l help -f -d 'Print help'\n"));
        let b: Str = complete(&s, Shell::Bash);
        assert!(b.contains("for cand in 'deep' '--help'; do"));
        assert!(b.contains("for cand in '--help'; do"));
        {
            assert!(have("bash"));
            assert!(syntax_ok(&b, "bash", "-n"));
            let run_out: Str = bash_reply(&b, &vec![Str::lit("app"), Str::lit("run"), Str::new()]);
            let run_reply: Str = rt::text(&[&"\n", &run_out]);
            assert!(run_reply.contains("\n--help\n") && !run_reply.contains("\n-h\n"));
            let host_reply: Str = bash_reply(
                &b,
                &vec![Str::lit("app"), Str::lit("run"), Str::lit("-h"), Str::new()],
            );
            assert!(host_reply.contains("localhost") && host_reply.contains("127.0.0.1"));
            if have("zsh") {
                assert!(syntax_ok(&z, "zsh", "-n"));
            }
            if have("fish") {
                assert!(syntax_ok(&f, "fish", "--no-execute"));
            };
            Ok(())
        }
    });
}

#[test]
fn inherited_long_help_and_aliases_suppress_matching_built_in_help_spellings() {
    rt::testing::check(|| {
        // Inherited primary --help suppresses --help on subcommands, leaving only -h.
        let mut s1: Spec = root(Str::lit("app"), Str::lit("Tool."));
        let _ = arg(
            &mut s1,
            ROOT_CMD,
            Str::lit("help"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("help"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Custom help."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = sub(&mut s1, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let z1: Str = complete(&s1, Shell::Zsh);
        assert!(z1.contains("_app_complete_1() {\n    _arguments -C \\\n        '-h[Print help]' \\\n        '*::arg:->args'\n}"));
        assert!(!z1.contains("--help[Print help]"));
        let f1: Str = complete(&s1, Shell::Fish);
        assert!(f1.contains("-n '__fish_seen_subcommand_from run' -s h -f -d 'Print help'\n"));
        assert!(!f1.contains("-l help -f -d 'Print help'"));
        // Inherited bare alias `help` suppresses --help, leaving only -h.
        let mut s2: Spec = root(Str::lit("app"), Str::lit("Tool."));
        let _ = arg(
            &mut s2,
            ROOT_CMD,
            Str::lit("guide"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("guide"),
                    aliases: vec![Str::lit("help")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Guide."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = sub(&mut s2, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let z2: Str = complete(&s2, Shell::Zsh);
        assert!(z2.contains("_app_complete_1() {\n    _arguments -C \\\n        '-h[Print help]' \\\n        '*::arg:->args'\n}"));
        let f2: Str = complete(&s2, Shell::Fish);
        assert!(f2.contains("-n '__fish_seen_subcommand_from run' -s h -f -d 'Print help'\n"));
        // Exact aliases `-h` on root and `--help` on parent omit built-in help completely on leaf.
        let mut s3: Spec = root(Str::lit("app"), Str::lit("Tool."));
        let _ = arg(
            &mut s3,
            ROOT_CMD,
            Str::lit("guide"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("guide"),
                    aliases: vec![Str::lit("-h")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Guide."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let grp: CmdId = sub(&mut s3, ROOT_CMD, Str::lit("grp"), Str::lit("Group."));
        let _ = arg(
            &mut s3,
            grp,
            Str::lit("manual"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("manual"),
                    aliases: vec![Str::lit("--help")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Manual."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = sub(&mut s3, grp, Str::lit("leaf"), Str::lit("Leaf."));
        let z3: Str = complete(&s3, Shell::Zsh);
        assert!(!z3.contains("-h[Print help]"));
        assert_eq!(rt::text::split(&z3, "Print help").len() as u64, 2);
        assert!(
            z3.contains("_app_complete_2() {\n    _arguments -C \\\n        '*::arg:->args'\n}")
        );
        let f3: Str = complete(&s3, Shell::Fish);
        assert_eq!(rt::text::split(&f3, "Print help").len() as u64, 2);
        assert!(f3.contains("-n '__fish_use_subcommand' -l help -f -d 'Print help'\n"));
        let b3: Str = complete(&s3, Shell::Bash);
        assert!(b3.contains("for cand in; do"));
        // Inherited bare alias `h` spells `--h`, not `-h`, so both `-h` and `--help` remain.
        let mut s4: Spec = root(Str::lit("app"), Str::lit("Tool."));
        let _ = arg(
            &mut s4,
            ROOT_CMD,
            Str::lit("height"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("height"),
                    aliases: vec![Str::lit("h")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Height."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = sub(&mut s4, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let z4: Str = complete(&s4, Shell::Zsh);
        assert!(z4.contains("_app_complete_1() {\n    _arguments -C \\\n        '(-h --help)-h[Print help]' '(-h --help)--help[Print help]' \\\n        '*::arg:->args'\n}"));
        let f4: Str = complete(&s4, Shell::Fish);
        assert!(
            f4.contains("-n '__fish_seen_subcommand_from run' -s h -l help -f -d 'Print help'\n")
        );
        {
            assert!(have("bash"));
            assert!(syntax_ok(&b3, "bash", "-n"));
            if have("zsh") {
                assert!(syntax_ok(&z3, "zsh", "-n"));
            }
            if have("fish") {
                assert!(syntax_ok(&f3, "fish", "--no-execute"));
            };
            Ok(())
        }
    });
}

#[test]
fn sibling_and_ancestor_default_help_spellings_do_not_suppress_unrelated_subcommands() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::lit("Tool."));
        let alpha: CmdId = sub(&mut s, ROOT_CMD, Str::lit("alpha"), Str::lit("Alpha."));
        let _ = arg(
            &mut s,
            alpha,
            Str::lit("human"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("h"),
                    long: Str::lit("human"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Human sizes."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let beta: CmdId = sub(&mut s, ROOT_CMD, Str::lit("beta"), Str::lit("Beta."));
        let _ = sub(&mut s, beta, Str::lit("gamma"), Str::lit("Gamma."));
        let def: CmdId = default_sub(&mut s, ROOT_CMD, Str::lit("Default."));
        let _ = arg(
            &mut s,
            def,
            Str::lit("help"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("help"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Default help."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let z: Str = complete(&s, Shell::Zsh);
        assert!(z.contains("_app_complete_3() {\n    _arguments -C \\\n        '(-h --help)-h[Print help]' '(-h --help)--help[Print help]' \\\n        '*::arg:->args'\n}"));
        assert_eq!(
            rt::text::split(
                &z,
                "'(-h --help)-h[Print help]' '(-h --help)--help[Print help]'"
            )
            .len() as u64,
            3
        );
        assert!(z.contains("'--help[Print help]'"));
        let f: Str = complete(&s, Shell::Fish);
        assert!(f.contains("-n '__fish_seen_subcommand_from alpha' -l help -f -d 'Print help'\n"));
        assert!(
            f.contains("-n '__fish_seen_subcommand_from beta' -s h -l help -f -d 'Print help'\n")
        );
        assert!(
            f.contains("-n '__fish_seen_subcommand_from gamma' -s h -l help -f -d 'Print help'\n")
        );
        Ok(())
    });
}

/// Derived command for checking aligned negation completions, typo suggestions, and parsing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NegAliasCmd {
    pub(crate) breakdown: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum DeclOrder {
    FlagFirst,
    OptionFirst,
}

pub(crate) fn neg_collision_spec(order: DeclOrder) -> Spec {
    let mut s = root(Str::lit("app"), Str::new());
    if matches!(order, DeclOrder::OptionFirst) {
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("no_details"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("no-details"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Custom."),
                choices: vec![Str::lit("alpha"), Str::lit("beta")],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
    }
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("breakdown"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                long: Str::lit("breakdown"),
                negatable: true,
                aliases: vec![Str::lit("details")],
                short: Str::new(),
                default: None,
            },
            help: Str::lit("Show breakdown."),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    if matches!(order, DeclOrder::FlagFirst) {
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("no_details"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("no-details"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Custom."),
                choices: vec![Str::lit("alpha"), Str::lit("beta")],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
    }
    s
}

#[test]
fn completions_include_owned_no_forms_of_negatable_flags_and_bare_aliases() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("app"), Str::lit("Inspect."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("breakdown"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("breakdown"),
                    negatable: true,
                    aliases: vec![
                        Str::lit("details"),
                        Str::lit("--raw"),
                        Str::lit("-r"),
                        Str::lit("no-extra"),
                    ],
                    short: Str::new(),
                    default: None,
                },
                help: Str::lit("Show breakdown."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("no_color"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("no-color"),
                    negatable: true,
                    short: Str::new(),
                    aliases: Vec::new(),
                    default: None,
                },
                help: Str::lit("Plain output."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let b = complete(&s, Shell::Bash);
        assert!(b.contains("'--no-breakdown'"));
        assert!(b.contains("'--no-details'"));
        assert!(!b.contains("--no-raw"));
        assert!(!b.contains("--no---raw"));
        assert!(!b.contains("--no--r"));
        assert!(!b.contains("--no-no-extra"));
        assert!(!b.contains("--no-no-color"));
        let z = complete(&s, Shell::Zsh);
        assert!(z.contains("--no-breakdown[Show breakdown.]"));
        assert!(z.contains("--no-details[Show breakdown.]"));
        assert!(!z.contains("--no-raw"));
        assert!(!z.contains("--no-no-extra"));
        assert!(!z.contains("--no-no-color"));
        let f = complete(&s, Shell::Fish);
        assert!(f.contains("-l 'no-breakdown' -f -d 'Show breakdown.'\n"));
        assert!(f.contains("-l 'no-details' -f -d 'Show breakdown.'\n"));
        assert!(!f.contains("no-raw"));
        assert!(!f.contains("no-no-extra"));
        assert!(!f.contains("no-no-color"));
        {
            assert!(have("bash"));
            assert!(syntax_ok(&b, "bash", "-n"));
            let reply = bash_reply(&b, &vec![Str::lit("app"), Str::lit("--no-")]);
            assert!(reply.contains("--no-breakdown"));
            assert!(reply.contains("--no-details"));
            assert!(!reply.contains("--no-no-color"));
            Ok(())
        }
    });
}

#[test]
fn negatable_flag_completions_skip_spellings_owned_by_an_option_and_shadow_parent_options() {
    rt::testing::check(|| {
        for &order in [DeclOrder::FlagFirst, DeclOrder::OptionFirst].iter() {
            let s = neg_collision_spec(order);
            let z = complete(&s, Shell::Zsh);
            assert!(z.contains("--no-breakdown[Show breakdown.]"));
            assert!(!z.contains("--no-details[Show breakdown.]"));
            assert!(z.contains("'--no-details=[Custom.]:no_details:(alpha beta)'"));
            let f = complete(&s, Shell::Fish);
            assert!(f.contains("-l 'no-breakdown' -f -d 'Show breakdown.'\n"));
            assert!(!f.contains("-l 'no-details' -f -d 'Show breakdown.'"));
            assert!(f.contains("-l 'no-details' -r -d 'Custom.' -f -a 'alpha beta'\n"));
            {
                let b = complete(&s, Shell::Bash);
                let vals = bash_reply(
                    &b,
                    &vec![Str::lit("app"), Str::lit("--no-details"), Str::new()],
                );
                assert!(vals.contains("alpha"));
                assert!(vals.contains("beta"));
            }
        }
        let mut scoped = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut scoped,
            ROOT_CMD,
            Str::lit("no_details"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("no-details"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("alpha"), Str::lit("beta")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let sub = sub(&mut scoped, ROOT_CMD, Str::lit("sub"), Str::lit("Sub."));
        let _ = arg(
            &mut scoped,
            sub,
            Str::lit("details"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("details"),
                    negatable: true,
                    short: Str::new(),
                    aliases: Vec::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = self::sub(&mut scoped, sub, Str::lit("leaf"), Str::lit("Leaf."));
        {
            let b = complete(&scoped, Shell::Bash);
            assert!(syntax_ok(&b, "bash", "-n"));
            let after = bash_reply(
                &b,
                &vec![
                    Str::lit("app"),
                    Str::lit("sub"),
                    Str::lit("--no-details"),
                    Str::new(),
                ],
            );
            assert!(!after.contains("alpha"));
            assert!(after.contains("leaf"));
            Ok(())
        }
    });
}

#[test]
fn negatable_alias_completion_matches_typo_suggestion_and_parses_to_false() {
    rt::testing::check(|| {
        let spec = describe::<NegAliasCmd>("app");
        let msg = match 'try_18: {
            let _ = match matches(spec.clone(), &vec![Str::lit("--nodetails")]) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => message,
        };
        assert!(msg.contains("--no-details"));
        {
            let b = complete(&spec, Shell::Bash);
            assert!(
                bash_reply(&b, &vec![Str::lit("app"), Str::lit("--no-d")]).contains("--no-details")
            );
        }
        assert!(parse::<NegAliasCmd>(&Vec::new())?.breakdown);
        assert!(!parse::<NegAliasCmd>(&vec![Str::lit("--no-details")])?.breakdown);
        Ok(())
    });
}

#[test]
fn default_child_negatable_flags_emit_owned_no_forms_and_respect_parent_options() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("app"), Str::lit("Root."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("no_details"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("no-details"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("keep"), Str::lit("drop")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let def = default_sub(&mut s, ROOT_CMD, Str::lit("Default."));
        let _ = arg(
            &mut s,
            def,
            Str::lit("breakdown"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("breakdown"),
                    negatable: true,
                    aliases: vec![Str::lit("details")],
                    short: Str::new(),
                    default: None,
                },
                help: Str::lit("Show breakdown."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let b = complete(&s, Shell::Bash);
        assert!(b.contains("'--no-breakdown'"));
        let z = complete(&s, Shell::Zsh);
        assert!(z.contains("--no-breakdown[Show breakdown.]"));
        assert!(!z.contains("--no-details[Show breakdown.]"));
        let f = complete(&s, Shell::Fish);
        assert!(f.contains("-l 'no-breakdown' -f -d 'Show breakdown.'\n"));
        assert!(!f.contains("-l 'no-details' -f -d 'Show breakdown.'"));
        {
            assert!(syntax_ok(&b, "bash", "-n"));
            assert!(
                bash_reply(&b, &vec![Str::lit("app"), Str::lit("--no-")])
                    .contains("--no-breakdown")
            );
            assert!(
                bash_reply(
                    &b,
                    &vec![Str::lit("app"), Str::lit("--no-details"), Str::new()]
                )
                .contains("keep")
            );
            Ok(())
        }
    });
}

#[test]
fn root_negatable_flag_shadows_default_child_option_across_zsh_fish_and_bash() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("app"), Str::lit("Root."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("breakdown"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("breakdown"),
                    negatable: true,
                    aliases: vec![Str::lit("details")],
                    short: Str::new(),
                    default: None,
                },
                help: Str::lit("Show breakdown."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("format"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("f"),
                    long: Str::lit("format"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("json")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let def = default_sub(&mut s, ROOT_CMD, Str::lit("Default."));
        let _ = arg(
            &mut s,
            def,
            Str::lit("no_details"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("N"),
                    long: Str::lit("no-details"),
                    aliases: vec![Str::lit("--no-details"), Str::lit("hide")],
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Child details."),
                choices: vec![Str::lit("keep"), Str::lit("drop")],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            def,
            Str::lit("no_breakdown"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("no-breakdown"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Fully shadowed."),
                choices: vec![Str::lit("only")],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            def,
            Str::lit("alt"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("f"),
                    long: Str::lit("alt"),
                    aliases: vec![Str::lit("extra")],
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Alt flag."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            def,
            Str::lit("shadow_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("details"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Shadowed flag."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let sub = sub(&mut s, ROOT_CMD, Str::lit("sub"), Str::lit("Sub."));
        let sub_def = default_sub(&mut s, sub, Str::lit("Sub default."));
        let _ = arg(
            &mut s,
            sub_def,
            Str::lit("sub_no_details"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("no-details"),
                    aliases: vec![Str::lit("sub-hide")],
                    short: Str::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Nested shadowed."),
                choices: vec![Str::lit("nested")],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let only = self::sub(&mut s, ROOT_CMD, Str::lit("only"), Str::lit("Only."));
        let only_def = default_sub(&mut s, only, Str::lit("Only default."));
        let _ = arg(
            &mut s,
            only_def,
            Str::lit("only_shadow"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("no-breakdown"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Only shadowed."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let parsed = matches(s.clone(), &vec![Str::lit("--no-details")])?;
        assert!(texts(&parsed, ROOT_CMD, "breakdown") == vec![Str::lit("false")]);
        assert!(texts(&parsed, def, "no_details").is_empty());
        let z = complete(&s, Shell::Zsh);
        assert!(z.contains("--no-details[Show breakdown.]"));
        assert!(z.contains("--no-breakdown[Show breakdown.]"));
        assert!(!z.contains("--no-details=["));
        assert!(!z.contains("--no-breakdown=["));
        assert!(!z.contains("Fully shadowed."));
        assert!(!z.contains("Shadowed flag."));
        assert!(!z.contains("Only shadowed."));
        for line in rt::text::split(&z, "\n").iter() {
            assert!(line.trim_ascii() != "\\");
        }
        assert!(z.contains("'(-N --hide)-N+[Child details.]:no_details:(keep drop)'"));
        assert!(z.contains("'(-N --hide)--hide=[Child details.]:no_details:(keep drop)'"));
        assert!(!z.contains("-f[Alt flag.]"));
        assert!(z.contains("'(--alt --extra)--alt[Alt flag.]'"));
        assert!(z.contains("'(--alt --extra)--extra[Alt flag.]'"));
        assert!(z.contains("'--sub-hide=[Nested shadowed.]:sub_no_details:(nested)'"));
        let f = complete(&s, Shell::Fish);
        assert!(f.contains("-l 'no-details' -f -d 'Show breakdown.'\n"));
        assert!(f.contains("-l 'no-breakdown' -f -d 'Show breakdown.'\n"));
        assert!(!f.contains("-l 'no-details' -r"));
        assert!(!f.contains("Fully shadowed."));
        assert!(!f.contains("Shadowed flag."));
        assert!(!f.contains("Only shadowed."));
        assert!(f.contains("-s 'N' -r -d 'Child details.' -f -a 'keep drop'\n"));
        assert!(f.contains("-l 'hide' -r -d 'Child details.' -f -a 'keep drop'\n"));
        assert!(!f.contains("-s 'f' -l 'alt'"));
        assert!(f.contains("-n '__fish_use_subcommand' -l 'alt' -f -d 'Alt flag.'\n"));
        assert!(f.contains("-n '__fish_seen_subcommand_from sub' -l 'sub-hide' -r"));
        {
            assert!(have("bash"));
            let b = complete(&s, Shell::Bash);
            assert!(syntax_ok(&b, "bash", "-n"));
            if have("zsh") {
                assert!(syntax_ok(&z, "zsh", "-n"));
            }
            if have("fish") {
                assert!(syntax_ok(&f, "fish", "--no-execute"));
            }
            assert!(
                !bash_reply(
                    &b,
                    &vec![Str::lit("app"), Str::lit("--no-details"), Str::new()]
                )
                .contains("keep")
            );
            assert_eq!(
                &*bash_reply(&b, &vec![Str::lit("app"), Str::lit("--no-details=k")]),
                "\n"
            );
            assert!(
                bash_reply(&b, &vec![Str::lit("app"), Str::lit("-N"), Str::new()]).contains("keep")
            );
            assert!(
                bash_reply(&b, &vec![Str::lit("app"), Str::lit("--hide"), Str::new()])
                    .contains("keep")
            );
            assert_eq!(
                &*bash_reply(&b, &vec![Str::lit("app"), Str::lit("--hide=k")]),
                "keep\n"
            );
            assert!(
                !bash_reply(
                    &b,
                    &vec![
                        Str::lit("app"),
                        Str::lit("sub"),
                        Str::lit("--no-details"),
                        Str::new()
                    ]
                )
                .contains("nested")
            );
            assert_eq!(
                &*bash_reply(
                    &b,
                    &vec![Str::lit("app"), Str::lit("sub"), Str::lit("--no-details=n")]
                ),
                "\n"
            );
            assert_eq!(
                &*bash_reply(
                    &b,
                    &vec![Str::lit("app"), Str::lit("sub"), Str::lit("--sub-hide=n")]
                ),
                "nested\n"
            );
            Ok(())
        }
    });
}

/// Like `bash_reply`, also setting `COMP_LINE` and `COMP_POINT` (as interactive bash does).
pub(crate) fn bash_reply_line(script: &str, words: &Vec<Str>, comp_line: &str) -> Str {
    let mut driver = rt::owned(&script);
    driver.push_str("COMP_WORDS=(");
    for i in 0..words.len() as u64 {
        if i > 0 {
            driver.push_str(" ");
        }
        driver.push_str(&sq(&words[i as usize].clone()));
    }
    driver.push_str(")\n");
    driver.push_str("COMP_CWORD=$(( ${#COMP_WORDS[@]} - 1 ))\n");
    driver.push_str(&rt::text(&[&"COMP_LINE=", &sq(comp_line), &"\n"]));
    driver.push_str("COMP_POINT=${#COMP_LINE}\n");
    driver.push_str("line=$(complete -p app)\n");
    driver.push_str("fn=${line#*-F }\n");
    driver.push_str("fn=${fn%% *}\n");
    driver.push_str("\"$fn\"\n");
    driver.push_str("printf '%s\\n' \"${COMPREPLY[@]}\"\n");
    match run_file(&driver, "bash", "run.sh") {
        Some(value) => value,
        None => Str::new(),
    }
}

pub(crate) fn inline_eq_spec() -> Spec {
    let mut s = root(Str::lit("app"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("mode"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("m"),
                long: Str::lit("mode"),
                aliases: vec![Str::lit("format"), Str::lit("--exact")],
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            choices: vec![Str::lit("fast"), Str::lit("serve"), Str::lit("slow")],
            help: Str::new(),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("verify"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("verify"),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            opts: ArgOptions {
                default_missing: Str::lit("all"),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            choices: vec![Str::lit("all"), Str::lit("fast"), Str::lit("none")],
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("pair"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("pair"),
                arity: 2,
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                value_name: Str::new(),
                default: None,
            },
            choices: vec![Str::lit("one"), Str::lit("two")],
            help: Str::new(),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("target"),
        Kind::One,
        Attrs {
            role: ArgRole::Positional {
                value_name: Str::lit("TARGET"),
                default: None,
            },
            choices: vec![Str::lit("alpha"), Str::lit("beta")],
            help: Str::new(),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("zone"),
        Kind::One,
        Attrs {
            role: ArgRole::Positional {
                value_name: Str::lit("ZONE"),
                default: None,
            },
            choices: vec![Str::lit("east"), Str::lit("west")],
            help: Str::new(),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
        },
    );
    let _ = sub(&mut s, ROOT_CMD, Str::lit("serve"), Str::lit("Serve."));
    s
}

#[test]
fn bash_completes_inline_opt_value_for_bash_3_2_and_bash_4_word_splitting() {
    rt::testing::check(|| {
        assert!(have("bash"));
        let sh = complete(&inline_eq_spec(), Shell::Bash);
        assert!(syntax_ok(&sh, "bash", "-n"));
        // Bash 3.2 keeps --mode=value as a single word.
        let b3_all = bash_reply(&sh, &vec![Str::lit("app"), Str::lit("--mode=")]);
        assert!(b3_all.contains("fast"));
        assert!(b3_all.contains("serve"));
        assert!(b3_all.contains("slow"));
        assert_eq!(
            &*bash_reply(&sh, &vec![Str::lit("app"), Str::lit("--mode=f")]),
            "fast\n"
        );
        assert!(bash_reply(&sh, &vec![Str::lit("app"), Str::lit("--format=s")]).contains("slow"));
        let b3_after = bash_reply(
            &sh,
            &vec![Str::lit("app"), Str::lit("--mode=fast"), Str::new()],
        );
        assert!(b3_after.contains("alpha"));
        assert!(b3_after.contains("--mode"));
        assert!(!b3_after.contains("east"));
        let b3_sub = bash_reply(
            &sh,
            &vec![Str::lit("app"), Str::lit("--mode=serve"), Str::new()],
        );
        assert!(b3_sub.contains("alpha"));
        assert!(b3_sub.contains("serve"));
        assert!(
            bash_reply(
                &sh,
                &vec![Str::lit("app"), Str::lit("--pair=one"), Str::new()]
            )
            .contains("two")
        );
        assert_eq!(
            &*bash_reply(&sh, &vec![Str::lit("app"), Str::lit("--verify=f")]),
            "fast\n"
        );
        assert_eq!(
            &*bash_reply(&sh, &vec![Str::lit("app"), Str::lit("--unknown=f")]),
            "\n"
        );
        assert_eq!(
            &*bash_reply(&sh, &vec![Str::lit("app"), Str::lit("--exact=f")]),
            "\n"
        );
        assert_eq!(
            &*bash_reply(
                &sh,
                &vec![Str::lit("app"), Str::lit("--"), Str::lit("--mode=f")]
            ),
            "\n"
        );
        // Bash 4+ splits COMP_WORDS on '=' with COMP_LINE set.
        let b4_eq = bash_reply_line(
            &sh,
            &vec![Str::lit("app"), Str::lit("--mode"), Str::lit("=")],
            "app --mode=",
        );
        assert!(b4_eq.contains("fast"));
        assert!(b4_eq.contains("slow"));
        let b4_pre = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::lit("f"),
            ],
            "app --mode=f",
        );
        assert_eq!(&*b4_pre, "fast\n");
        let b4_after = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::lit("fast"),
                Str::new(),
            ],
            "app --mode=fast ",
        );
        assert!(b4_after.contains("alpha"));
        assert!(b4_after.contains("--mode"));
        assert!(!b4_after.contains("east"));
        let b4_pos2 = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::lit("fast"),
                Str::lit("alpha"),
                Str::new(),
            ],
            "app --mode=fast alpha ",
        );
        assert!(b4_pos2.contains("east"));
        assert!(!b4_pos2.contains("alpha"));
        let b4_sub = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::lit("serve"),
                Str::new(),
            ],
            "app --mode=serve ",
        );
        assert!(b4_sub.contains("alpha"));
        assert!(!b4_sub.contains("east"));
        let b4_empty = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::new(),
            ],
            "app --mode= ",
        );
        assert!(b4_empty.contains("alpha"));
        let b4_lit_eq = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::new(),
            ],
            "app --mode = ",
        );
        assert!(b4_lit_eq.contains("alpha"));
        let b4_multi = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::lit("a"),
                Str::lit("="),
                Str::lit("b"),
                Str::new(),
            ],
            "app --mode=a=b ",
        );
        assert!(b4_multi.contains("alpha"));
        assert!(!b4_multi.contains("east"));
        let b4_pair = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--pair"),
                Str::lit("="),
                Str::lit("one"),
                Str::new(),
            ],
            "app --pair=one ",
        );
        assert!(b4_pair.contains("two"));
        let b4_vbare = bash_reply_line(
            &sh,
            &vec![Str::lit("app"), Str::lit("--verify"), Str::new()],
            "app --verify ",
        );
        assert!(b4_vbare.contains("alpha"));
        let b4_veq = bash_reply_line(
            &sh,
            &vec![Str::lit("app"), Str::lit("--verify"), Str::lit("=")],
            "app --verify=",
        );
        assert!(b4_veq.contains("fast"));
        let b4_vpre = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--verify"),
                Str::lit("="),
                Str::lit("f"),
            ],
            "app --verify=f",
        );
        assert_eq!(&*b4_vpre, "fast\n");
        let b4_vaft = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--verify"),
                Str::lit("="),
                Str::lit("fast"),
                Str::new(),
            ],
            "app --verify=fast ",
        );
        assert!(b4_vaft.contains("alpha"));
        assert!(!b4_vaft.contains("east"));
        let b4_unk = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--unknown"),
                Str::lit("="),
                Str::lit("f"),
            ],
            "app --unknown=f",
        );
        assert_eq!(&*b4_unk, "\n");
        // Synthetic split COMP_WORDS without COMP_LINE.
        assert!(
            bash_reply(
                &sh,
                &vec![Str::lit("app"), Str::lit("--mode"), Str::lit("=")]
            )
            .contains("fast")
        );
        assert!(
            bash_reply(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--mode"),
                    Str::lit("="),
                    Str::new()
                ]
            )
            .contains("fast")
        );
        assert_eq!(
            &*bash_reply(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--mode"),
                    Str::lit("="),
                    Str::lit("f")
                ]
            ),
            "fast\n"
        );
        let syn = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::lit("fast"),
                Str::new(),
            ],
        );
        assert!(syn.contains("alpha"));
        assert!(!syn.contains("east"));
        // Joined non-'=' / non-inline-capable tokens, empty-rem, post-'--', and COMP_WORDBREAKS.
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--exact"),
                    Str::lit("="),
                    Str::lit("f")
                ],
                "app --exact=f"
            ),
            "\n"
        );
        let b4_ex = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--exact"),
                Str::lit("="),
                Str::lit("fast"),
                Str::new(),
            ],
            "app --exact=fast ",
        );
        assert!(b4_ex.contains("alpha"));
        assert!(!b4_ex.contains("fast"));
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![Str::lit("app"), Str::lit("--exact"), Str::lit("=")],
                "app --exact="
            ),
            "\n"
        );
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("-m"),
                    Str::lit("="),
                    Str::lit("f")
                ],
                "app -m=f"
            ),
            "\n"
        );
        let b4_sh = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("-m"),
                Str::lit("="),
                Str::lit("fast"),
                Str::new(),
            ],
            "app -m=fast ",
        );
        assert!(b4_sh.contains("alpha"));
        assert!(!b4_sh.contains("fast"));
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--mode"),
                    Str::lit(":"),
                    Str::lit("f")
                ],
                "app --mode:f"
            ),
            "\n"
        );
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![Str::lit("app"), Str::lit("--mode"), Str::lit(":")],
                "app --mode:"
            ),
            "\n"
        );
        let b4_col = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--mode"),
                Str::lit(":"),
                Str::lit("foo"),
                Str::new(),
            ],
            "app --mode:foo ",
        );
        assert!(b4_col.contains("alpha"));
        assert!(!b4_col.contains("fast"));
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--verify"),
                    Str::lit(":"),
                    Str::lit("foo"),
                    Str::lit("=")
                ],
                "app --verify:foo="
            ),
            "\n"
        );
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![Str::lit("app"), Str::lit("--unknown"), Str::lit("=")],
                "app --unknown="
            ),
            "\n"
        );
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--"),
                    Str::lit("--mode"),
                    Str::lit("="),
                    Str::lit("e")
                ],
                "app -- --mode=e"
            ),
            "\n"
        );
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--"),
                    Str::lit("a"),
                    Str::lit("="),
                    Str::lit("e")
                ],
                "app -- a=e"
            ),
            "\n"
        );
        let b4_emp_pos = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::lit("alpha"),
                Str::new(),
            ],
            "app --mode= alpha ",
        );
        assert!(b4_emp_pos.contains("east"));
        assert!(!b4_emp_pos.contains("alpha"));
        let b4_vlit = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--verify"),
                Str::lit("="),
                Str::new(),
            ],
            "app --verify = ",
        );
        assert!(b4_vlit.contains("east"));
        let b4_erem = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::new(),
            ],
            "app --mode=",
        );
        assert!(b4_erem.contains("fast"));
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--mode"),
                    Str::lit("="),
                    Str::lit("x"),
                    Str::lit("="),
                    Str::lit("f")
                ],
                "app --mode=x=f"
            ),
            "\n"
        );
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--mode"),
                    Str::lit("="),
                    Str::lit("x"),
                    Str::lit(":"),
                    Str::lit("f")
                ],
                "app --mode=x:f"
            ),
            "\n"
        );
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--mode"),
                    Str::lit("="),
                    Str::lit("x"),
                    Str::lit("=")
                ],
                "app --mode=x="
            ),
            "\n"
        );
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--pair"),
                    Str::lit("a"),
                    Str::lit("="),
                    Str::lit("b")
                ],
                "app --pair a=b"
            ),
            "\n"
        );
        let b4_peq = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--pair"),
                Str::lit("a"),
                Str::lit("="),
                Str::lit("b"),
                Str::new(),
            ],
            "app --pair a=b ",
        );
        assert!(b4_peq.contains("two"));
        let mut wb_drv = sh.clone();
        wb_drv.push_str("COMP_WORDBREAKS=' '\n");
        wb_drv.push_str("COMP_WORDS=('app' '--mode=f')\nCOMP_CWORD=1\n_app_complete\n");
        wb_drv.push_str("printf '%s\\n' \"${COMPREPLY[@]}\"\n");
        assert_eq!(
            &*run_file(&wb_drv, "bash", "wb.sh").unwrap_or_default(),
            "--mode=fast\n"
        );
        Ok(())
    });
}

pub(crate) fn bash_reply_nobreak(script: &str, words: &Vec<Str>) -> Str {
    let mut drv = rt::owned(&script);
    drv.push_str("COMP_WORDBREAKS=' '\nCOMP_WORDS=(");
    for i in 0..words.len() as u64 {
        if i > 0 {
            drv.push_str(" ");
        }
        drv.push_str(&sq(&words[i as usize].clone()));
    }
    drv.push_str(")\nCOMP_CWORD=$(( ${#COMP_WORDS[@]} - 1 ))\n_app_complete\n");
    drv.push_str("printf '%s\\n' \"${COMPREPLY[@]}\"\n");
    run_file(&drv, "bash", "wb.sh").unwrap_or_default()
}

#[test]
fn bash_resolves_inline_opt_via_lookup_long_when_exact_aliases_shadow_standalone_tokens() {
    rt::testing::check(|| {
        assert!(have("bash"));
        let mut s = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("mode"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("mode"),
                    aliases: vec![Str::lit("format")],
                    short: Str::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("fast"), Str::lit("slow")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("pair"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("pair"),
                    arity: 2,
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("one"), Str::lit("two")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("verify"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("verify"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    default_missing: Str::lit("all"),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                choices: vec![Str::lit("all"), Str::lit("fast")],
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("no_details"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("no-details"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("keep"), Str::lit("drop")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("tint"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("tint"),
                    aliases: vec![Str::lit("--color")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let def = default_sub(&mut s, ROOT_CMD, Str::lit("Default."));
        let _ = arg(
            &mut s,
            def,
            Str::lit("color"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("color"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("red"), Str::lit("blue")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let run = sub(&mut s, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let _ = arg(
            &mut s,
            run,
            Str::lit("quick_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--mode")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            run,
            Str::lit("pair_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--pair")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            run,
            Str::lit("verify_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--verify")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            run,
            Str::lit("first"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("alpha"), Str::lit("beta")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            run,
            Str::lit("second"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("east"), Str::lit("west")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let plain = sub(&mut s, ROOT_CMD, Str::lit("plain"), Str::lit("Plain."));
        let _ = arg(
            &mut s,
            plain,
            Str::lit("mode"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("mode"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let neg = sub(&mut s, ROOT_CMD, Str::lit("neg"), Str::lit("Neg."));
        let _ = arg(
            &mut s,
            neg,
            Str::lit("details"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("details"),
                    negatable: true,
                    short: Str::new(),
                    aliases: Vec::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let outer = sub(&mut s, ROOT_CMD, Str::lit("outer"), Str::lit("Outer."));
        let inner = sub(&mut s, outer, Str::lit("inner"), Str::lit("Inner."));
        let _ = arg(
            &mut s,
            inner,
            Str::lit("mode_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--mode")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        // Confirm parser parity: standalone `--mode` hits the child flag, `--mode=fast` hits root.
        let m_bare = matches(
            s.clone(),
            &vec![Str::lit("run"), Str::lit("--mode"), Str::lit("alpha")],
        )?;
        assert_eq!(count_hits(&m_bare, run, "quick_flag"), 1);
        assert!(texts(&m_bare, ROOT_CMD, "mode").is_empty());
        let m_eq = matches(s.clone(), &vec![Str::lit("run"), Str::lit("--mode=fast")])?;
        assert_eq!(count_hits(&m_eq, run, "quick_flag"), 0);
        assert!(texts(&m_eq, ROOT_CMD, "mode") == vec![Str::lit("fast")]);
        let sh = complete(&s, Shell::Bash);
        assert!(syntax_ok(&sh, "bash", "-n"));
        // Exact-alias flag wins standalone; inline `--mode=` still resolves to root's option.
        let bare = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::new(),
            ],
        );
        assert!(!bare.contains("fast"));
        assert!(bare.contains("alpha"));
        assert_eq!(
            &*bash_reply(
                &sh,
                &vec![Str::lit("app"), Str::lit("run"), Str::lit("--mode=f")]
            ),
            "fast\n"
        );
        let unsplit_all = bash_reply(
            &sh,
            &vec![Str::lit("app"), Str::lit("run"), Str::lit("--mode=")],
        );
        assert!(unsplit_all.contains("fast"));
        assert!(unsplit_all.contains("slow"));
        let unsplit_after = bash_reply(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode=fast"),
                Str::new(),
            ],
        );
        assert!(unsplit_after.contains("alpha"));
        assert!(!unsplit_after.contains("east"));
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("run"),
                    Str::lit("--mode"),
                    Str::lit("="),
                    Str::lit("f")
                ],
                "app run --mode=f"
            ),
            "fast\n"
        );
        let split_all = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("="),
            ],
            "app run --mode=",
        );
        assert!(split_all.contains("fast"));
        assert!(split_all.contains("slow"));
        let split_after = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::lit("fast"),
                Str::new(),
            ],
            "app run --mode=fast ",
        );
        assert!(split_after.contains("alpha"));
        assert!(!split_after.contains("east"));
        let lit_eq = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::new(),
            ],
            "app run --mode = ",
        );
        assert!(lit_eq.contains("east"));
        assert!(!lit_eq.contains("alpha"));
        assert_eq!(
            &*bash_reply(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("run"),
                    Str::lit("--mode"),
                    Str::lit("="),
                    Str::lit("f")
                ]
            ),
            "fast\n"
        );
        assert!(
            bash_reply(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("run"),
                    Str::lit("--mode"),
                    Str::lit("=")
                ]
            )
            .contains("fast")
        );
        assert_eq!(
            &*bash_reply_nobreak(
                &sh,
                &vec![Str::lit("app"), Str::lit("run"), Str::lit("--mode=f")]
            ),
            "--mode=fast\n"
        );
        // Multi-arity, default_missing, unshadowed bare alias, nested subcommand, and default_child.
        assert!(
            bash_reply(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("run"),
                    Str::lit("--pair=one"),
                    Str::new()
                ]
            )
            .contains("two")
        );
        let pair_split = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--pair"),
                Str::lit("="),
                Str::lit("one"),
                Str::new(),
            ],
            "app run --pair=one ",
        );
        assert!(pair_split.contains("two"));
        let pair_col = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--pair"),
                Str::lit("=:"),
                Str::lit("8080"),
                Str::new(),
            ],
            "app run --pair=:8080 ",
        );
        assert!(pair_col.contains("two"));
        assert!(
            !bash_reply(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("run"),
                    Str::lit("--verify"),
                    Str::new()
                ]
            )
            .contains("fast")
        );
        assert_eq!(
            &*bash_reply(
                &sh,
                &vec![Str::lit("app"), Str::lit("run"), Str::lit("--verify=f")]
            ),
            "fast\n"
        );
        let v_split = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--verify"),
                Str::lit("="),
                Str::lit("f"),
            ],
            "app run --verify=f",
        );
        assert_eq!(&*v_split, "fast\n");
        assert!(
            bash_reply(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("run"),
                    Str::lit("--format"),
                    Str::new()
                ]
            )
            .contains("fast")
        );
        assert_eq!(
            &*bash_reply(
                &sh,
                &vec![Str::lit("app"), Str::lit("run"), Str::lit("--format=f")]
            ),
            "fast\n"
        );
        assert_eq!(
            &*bash_reply(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("outer"),
                    Str::lit("inner"),
                    Str::lit("--mode=f")
                ]
            ),
            "fast\n"
        );
        let nested_split = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("outer"),
                Str::lit("inner"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::lit("f"),
            ],
            "app outer inner --mode=f",
        );
        assert_eq!(&*nested_split, "fast\n");
        assert!(
            !bash_reply(&sh, &vec![Str::lit("app"), Str::lit("--color"), Str::new()])
                .contains("red")
        );
        assert_eq!(
            &*bash_reply(&sh, &vec![Str::lit("app"), Str::lit("--color=r")]),
            "red\n"
        );
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--color"),
                    Str::lit("="),
                    Str::lit("r")
                ],
                "app --color=r"
            ),
            "red\n"
        );
        // Ordinary child long flag and generated negation still block root's inline option.
        assert_eq!(
            &*bash_reply(
                &sh,
                &vec![Str::lit("app"), Str::lit("plain"), Str::lit("--mode=f")]
            ),
            "\n"
        );
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("plain"),
                    Str::lit("--mode"),
                    Str::lit("="),
                    Str::lit("f")
                ],
                "app plain --mode=f"
            ),
            "\n"
        );
        assert_eq!(
            &*bash_reply(
                &sh,
                &vec![Str::lit("app"), Str::lit("neg"), Str::lit("--no-details=k")]
            ),
            "\n"
        );
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("neg"),
                    Str::lit("--no-details"),
                    Str::lit("="),
                    Str::lit("k")
                ],
                "app neg --no-details=k"
            ),
            "\n"
        );
        // Distinct standalone and inline option owners on the same `--mode` spelling.
        let mut c = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut c,
            ROOT_CMD,
            Str::lit("mode"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("mode"),
                    arity: 2,
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("fast"), Str::lit("slow")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let crun = sub(&mut c, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let _ = arg(
            &mut c,
            crun,
            Str::lit("other"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("other"),
                    aliases: vec![Str::lit("--mode")],
                    short: Str::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("red"), Str::lit("blue")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut c,
            crun,
            Str::lit("first"),
            Kind::One,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("alpha")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut c,
            crun,
            Str::lit("second"),
            Kind::One,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                choices: vec![Str::lit("east")],
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = sub(&mut c, crun, Str::lit("serve"), Str::lit("Serve."));
        let csh = complete(&c, Shell::Bash);
        assert!(syntax_ok(&csh, "bash", "-n"));
        let cbare = bash_reply(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::new(),
            ],
        );
        assert!(cbare.contains("red"));
        assert!(!cbare.contains("fast"));
        let clit = bash_reply_line(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::new(),
            ],
            "app run --mode = ",
        );
        assert!(clit.contains("alpha"));
        assert!(!clit.contains("east"));
        assert_eq!(
            &*bash_reply(
                &csh,
                &vec![Str::lit("app"), Str::lit("run"), Str::lit("--mode=f")]
            ),
            "fast\n"
        );
        assert_eq!(
            &*bash_reply_line(
                &csh,
                &vec![
                    Str::lit("app"),
                    Str::lit("run"),
                    Str::lit("--mode"),
                    Str::lit("="),
                    Str::lit("f")
                ],
                "app run --mode=f"
            ),
            "fast\n"
        );
        let ceq = bash_reply_line(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("="),
            ],
            "app run --mode=",
        );
        assert!(ceq.contains("fast"));
        assert!(!ceq.contains("red"));
        let c2 = bash_reply(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode=fast"),
                Str::new(),
            ],
        );
        assert!(c2.contains("slow"));
        assert!(!c2.contains("red"));
        let c2s = bash_reply_line(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("="),
                Str::lit("fast"),
                Str::new(),
            ],
            "app run --mode=fast ",
        );
        assert!(c2s.contains("slow"));
        assert!(!c2s.contains("red"));
        assert_eq!(
            &*bash_reply(
                &csh,
                &vec![
                    Str::lit("app"),
                    Str::lit("run"),
                    Str::lit("--mode"),
                    Str::lit("="),
                    Str::lit("f")
                ]
            ),
            "fast\n"
        );
        assert_eq!(
            &*bash_reply_nobreak(
                &csh,
                &vec![Str::lit("app"), Str::lit("run"), Str::lit("--mode=f")]
            ),
            "--mode=fast\n"
        );
        assert_eq!(
            &*bash_reply_line(
                &csh,
                &vec![
                    Str::lit("app"),
                    Str::lit("run"),
                    Str::lit("--mode"),
                    Str::lit(":"),
                    Str::lit("f")
                ],
                "app run --mode:f"
            ),
            "\n"
        );
        let c_val_eq = bash_reply_line(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("red"),
                Str::lit("="),
                Str::lit("f"),
            ],
            "app run --mode red=f",
        );
        assert_eq!(&*c_val_eq, "\n");
        let c_val_eq_end = bash_reply_line(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("red"),
                Str::lit("="),
            ],
            "app run --mode red=",
        );
        assert_eq!(&*c_val_eq_end, "\n");
        let c_col_eq = bash_reply_line(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit(":"),
                Str::lit("="),
                Str::lit("f"),
            ],
            "app run --mode:=f",
        );
        assert_eq!(&*c_col_eq, "\n");
        let c_unjoined = bash_reply_line(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("="),
            ],
            "app run --mode =",
        );
        assert_eq!(&*c_unjoined, "\n");
        let c_syn_eq = bash_reply(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("="),
            ],
        );
        assert!(c_syn_eq.contains("fast"));
        assert!(!c_syn_eq.contains("red"));
        // Coalesced '=' word-break tokens on split-owner arity 2 (routed through opt_eq / opt_eq_n).
        let c_col = bash_reply_line(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("=:"),
                Str::lit("8080"),
                Str::new(),
            ],
            "app run --mode=:8080 ",
        );
        assert!(c_col.contains("slow"));
        assert!(!c_col.contains("red"));
        let c_at = bash_reply_line(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("=@"),
                Str::lit("file"),
                Str::new(),
            ],
            "app run --mode=@file ",
        );
        assert!(c_at.contains("slow"));
        assert!(
            bash_reply_line(
                &csh,
                &vec![
                    Str::lit("app"),
                    Str::lit("run"),
                    Str::lit("--mode"),
                    Str::lit("=="),
                    Str::new()
                ],
                "app run --mode== "
            )
            .contains("slow")
        );
        let c_multi = bash_reply_line(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("=:"),
                Str::lit("8080"),
                Str::lit(":"),
                Str::lit("9090"),
                Str::new(),
            ],
            "app run --mode=:8080:9090 ",
        );
        assert!(c_multi.contains("slow"));
        let c_sub = bash_reply_line(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("=:"),
                Str::lit("8080"),
                Str::lit("serve"),
                Str::new(),
            ],
            "app run --mode=:8080 serve ",
        );
        assert!(c_sub.contains("alpha"));
        assert!(c_sub.contains("serve"));
        assert_eq!(
            &*bash_reply_line(
                &csh,
                &vec![
                    Str::lit("app"),
                    Str::lit("run"),
                    Str::lit("--mode"),
                    Str::lit("=:"),
                    Str::lit("f")
                ],
                "app run --mode=:f"
            ),
            "\n"
        );
        let c_sp = bash_reply_line(
            &csh,
            &vec![
                Str::lit("app"),
                Str::lit("run"),
                Str::lit("--mode"),
                Str::lit("=:"),
                Str::lit("8080"),
                Str::new(),
            ],
            "app run --mode =:8080 ",
        );
        assert!(c_sp.contains("alpha"));
        assert!(!c_sp.contains("slow"));
        Ok(())
    });
}

#[test]
fn bash_keeps_remaining_slots_after_coalesced_word_break_tokens() {
    rt::testing::check(|| {
        assert!(have("bash"));
        let sh = complete(&inline_eq_spec(), Shell::Bash);
        let p_col = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--pair"),
                Str::lit("=:"),
                Str::lit("8080"),
                Str::new(),
            ],
            "app --pair=:8080 ",
        );
        assert!(p_col.contains("two"));
        assert!(!p_col.contains("--mode"));
        let p_sub = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--pair"),
                Str::lit("=:"),
                Str::lit("8080"),
                Str::lit("serve"),
                Str::new(),
            ],
            "app --pair=:8080 serve ",
        );
        assert!(p_sub.contains("alpha"));
        assert!(p_sub.contains("serve"));
        assert!(
            bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--pair"),
                    Str::lit("=:"),
                    Str::new()
                ],
                "app --pair=: "
            )
            .contains("two")
        );
        let p_at = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--pair"),
                Str::lit("=@"),
                Str::lit("file"),
                Str::new(),
            ],
            "app --pair=@file ",
        );
        assert!(p_at.contains("two"));
        assert!(
            bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--pair"),
                    Str::lit("=="),
                    Str::new()
                ],
                "app --pair== "
            )
            .contains("two")
        );
        assert!(
            bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--pair"),
                    Str::lit("=="),
                    Str::lit("foo"),
                    Str::new()
                ],
                "app --pair==foo "
            )
            .contains("two")
        );
        let p_multi = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--pair"),
                Str::lit("=:"),
                Str::lit("8080"),
                Str::lit(":"),
                Str::lit("9090"),
                Str::new(),
            ],
            "app --pair=:8080:9090 ",
        );
        assert!(p_multi.contains("two"));
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--pair"),
                    Str::lit("=:"),
                    Str::lit("o")
                ],
                "app --pair=:o"
            ),
            "\n"
        );
        assert_eq!(
            &*bash_reply_line(
                &sh,
                &vec![Str::lit("app"), Str::lit("--pair"), Str::lit("=:")],
                "app --pair=:"
            ),
            "\n"
        );
        let p_sp = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--pair"),
                Str::lit("=:"),
                Str::lit("8080"),
                Str::new(),
            ],
            "app --pair =:8080 ",
        );
        assert!(p_sp.contains("two"));
        let p_rev = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--pair"),
                Str::lit(":="),
                Str::lit("8080"),
                Str::new(),
            ],
            "app --pair:=8080 ",
        );
        assert!(!p_rev.contains("two"));
        assert!(p_rev.contains("alpha"));
        let m_after = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--mode"),
                Str::lit("=:"),
                Str::lit("8080"),
                Str::new(),
            ],
            "app --mode=:8080 ",
        );
        assert!(m_after.contains("alpha"));
        assert!(!m_after.contains("fast"));
        let m_sub = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--mode"),
                Str::lit("=:"),
                Str::lit("8080"),
                Str::lit("serve"),
                Str::new(),
            ],
            "app --mode=:8080 serve ",
        );
        assert!(!m_sub.contains("alpha"));
        let v_col = bash_reply_line(
            &sh,
            &vec![
                Str::lit("app"),
                Str::lit("--verify"),
                Str::lit("=:"),
                Str::lit("8080"),
                Str::new(),
            ],
            "app --verify=:8080 ",
        );
        assert!(v_col.contains("alpha"));
        assert!(!v_col.contains("east"));
        assert!(
            bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--verify"),
                    Str::lit("=="),
                    Str::new()
                ],
                "app --verify== "
            )
            .contains("alpha")
        );
        assert!(
            bash_reply_line(
                &sh,
                &vec![
                    Str::lit("app"),
                    Str::lit("--exact"),
                    Str::lit("=:"),
                    Str::lit("8080"),
                    Str::new()
                ],
                "app --exact=:8080 "
            )
            .contains("alpha")
        );
        Ok(())
    });
}
