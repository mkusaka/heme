//! `std/cli/complete/bash_tests.blood`.
#[allow(unused_imports)]
use crate::tests_complete::*;
#[allow(unused_imports)]
use crate::tests_expanded_complete::*;
#[allow(unused_imports)]
use crate::tests_fish::*;
use crate::*;

/// Spec with file, directory, choice, `none`, and positional file hints (plus a subcommand).
pub(crate) fn bash_quote_spec() -> Spec {
    let mut s = root(Str::lit("tool"), Str::lit("Quote fixture."));
    let _ = sub(&mut s, ROOT_CMD, Str::lit("serve"), Str::lit("Serve."));
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("config"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("config"),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("Config file."),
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
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("dir"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("dir"),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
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
        Str::lit("mode"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("mode"),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("Mode."),
            choices: vec![Str::lit("fast"), Str::lit("slow")],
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
        Str::lit("width"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("width"),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("Width."),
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
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("file"),
        Kind::Many,
        Attrs {
            role: ArgRole::Positional {
                value_name: Str::lit("FILE"),
                default: None,
            },
            help: Str::lit("Input file."),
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
    s
}

/// Spec with an unhinted value-taking option and a directory option, so bash keeps `-o default`.
pub(crate) fn bash_auto_spec() -> Spec {
    let mut s = root(Str::lit("tool"), Str::lit("Auto fixture."));
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("input"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("input"),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("Unhinted option."),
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
        Str::lit("dir"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("dir"),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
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
    s
}

/// Spec with a `serve` subcommand and a file-hinted optional-value switch (`default_missing`).
pub(crate) fn bash_default_missing_spec() -> Spec {
    let mut s = root(Str::lit("tool"), Str::lit("Optional-value fixture."));
    let _ = sub(&mut s, ROOT_CMD, Str::lit("serve"), Str::lit("Serve."));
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
            help: Str::lit("Optional verify file."),
            complete: Str::lit("files"),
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
            section: Str::new(),
            hidden: false,
            short_help: true,
            choices: Vec::new(),
        },
    );
    s
}

#[test]
fn bash_registers_o_filenames_for_bash_3_2_only_when_a_spec_emits_file_or_dir_arms() {
    rt::testing::check(|| {
        let hinted = complete(&bash_quote_spec(), Shell::Bash);
        assert!(hinted.contains("if (( BASH_VERSINFO[0] >= 4 )); then\n"));
        assert!(hinted.contains("    complete -F _tool_complete 'tool'\n"));
        assert!(hinted.contains("    complete -o filenames -F _tool_complete 'tool'\n"));
        assert!(!hinted.contains("-o default"));
        assert!(hinted.contains("                    _tool_complete_files -f \"$cur\"\n"));
        assert_eq!(
            rt::text::split(&hinted, "_tool_complete_files() {").len() as u64,
            2
        );
        assert_eq!(
            rt::text::split(&hinted, "done < <(compgen \"$1\" -- \"$cur\")").len() as u64,
            2
        );
        let auto_sh = complete(&bash_auto_spec(), Shell::Bash);
        assert!(auto_sh.contains("    complete -o default -F _tool_complete 'tool'\n"));
        assert!(
            auto_sh.contains("    complete -o default -o filenames -F _tool_complete 'tool'\n")
        );
        assert!(auto_sh.contains("            _tool_complete_files -f \"$cur\"\n"));
        assert!(auto_sh.contains("            _tool_complete_files -d \"$cur\"\n"));
        assert_eq!(
            rt::text::split(&auto_sh, "_tool_complete_files() {").len() as u64,
            2
        );
        assert!(auto_sh.contains("builtin compopt +o default -o filenames 2>/dev/null"));
        assert!(auto_sh.contains("[ \"$1\" = \"-d\" ] || (( _drop && !_keep_def ))"));
        let opt_sh = complete(&bash_default_missing_spec(), Shell::Bash);
        assert!(opt_sh.contains("    complete -o default -F _tool_complete 'tool'\n"));
        assert!(opt_sh.contains("    complete -o default -o filenames -F _tool_complete 'tool'\n"));
        assert!(opt_sh.contains("            _tool_complete_files -f \"$cur\"\n"));
        assert_eq!(
            rt::text::split(&opt_sh, "_tool_complete_files() {").len() as u64,
            2
        );
        let mut opt_auto = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut opt_auto,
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
                help: Str::lit("Unhinted optional value."),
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
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let opt_auto_sh = complete(&opt_auto, Shell::Bash);
        assert!(opt_auto_sh.contains("            _tool_complete_files -f \"$cur\"\n"));
        assert!(
            opt_auto_sh.contains("    complete -o default -o filenames -F _tool_complete 'tool'\n")
        );
        let mut words_only = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut words_only,
            ROOT_CMD,
            Str::lit("mode"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("mode"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Mode."),
                choices: vec![Str::lit("fast"), Str::lit("slow")],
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
            &mut words_only,
            ROOT_CMD,
            Str::lit("color"),
            Kind::One,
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
                help: Str::lit("Color."),
                choices: vec![Str::lit("auto"), Str::lit("always")],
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
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let words_sh = complete(&words_only, Shell::Bash);
        assert!(words_sh.contains("'--color')\n            COMPREPLY=()\n"));
        assert!(words_sh.contains("for cand in 'auto' 'always'; do\n"));
        assert!(!words_sh.contains("-o filenames"));
        assert!(!words_sh.contains("compopt"));
        assert!(!words_sh.contains("_app_complete_files"));
        assert!(words_sh.contains("complete -o default -F _app_complete 'app'\n"));
        {
            assert!(have("bash"));
            assert!(syntax_ok(&hinted, "bash", "-n"));
            assert!(syntax_ok(&auto_sh, "bash", "-n"));
            assert!(syntax_ok(&opt_sh, "bash", "-n"));
            assert!(syntax_ok(&words_sh, "bash", "-n"));
            Ok(())
        }
    });
}

#[test]
fn bash_emits_the_file_helper_once_and_skips_unreachable_file_hints() {
    rt::testing::check(|| {
        let mut many = root(Str::lit("tool"), Str::lit("Many options."));
        for i in 0u64..32 {
            let hint = if i % 3 == 0 {
                ""
            } else if i % 3 == 1 {
                "files"
            } else {
                "dirs"
            };
            let _ = arg(
                &mut many,
                ROOT_CMD,
                rt::text(&[&"opt", &i]),
                Kind::One,
                Attrs {
                    role: ArgRole::Option {
                        long: rt::text(&[&"opt-", &i]),
                        short: Str::new(),
                        aliases: Vec::new(),
                        last_wins: false,
                        arity: 1,
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("Option."),
                    complete: rt::owned(&hint),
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
        }
        let many_sh = complete(&many, Shell::Bash);
        assert_eq!(
            rt::text::split(&many_sh, "_tool_complete_files() {").len() as u64,
            2
        );
        assert_eq!(
            rt::text::split(&many_sh, "done < <(compgen \"$1\" -- \"$cur\")").len() as u64,
            2
        );
        assert!(many_sh.len() < 25000);
        let mut shadowed = root(Str::lit("app"), Str::lit("Unreachable file hints."));
        let _ = arg(
            &mut shadowed,
            ROOT_CMD,
            Str::lit("config"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("config"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Root choice shadows default child."),
                choices: vec![Str::lit("a"), Str::lit("b")],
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
        let def = default_sub(&mut shadowed, ROOT_CMD, Str::lit("Default."));
        let _ = arg(
            &mut shadowed,
            def,
            Str::lit("config"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("config"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Shadowed file option."),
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
        let _ = arg(
            &mut shadowed,
            ROOT_CMD,
            Str::lit("items"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("ITEM"),
                    default: None,
                },
                help: Str::lit("Variadic words."),
                choices: vec![Str::lit("x"), Str::lit("y")],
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
            &mut shadowed,
            ROOT_CMD,
            Str::lit("after"),
            Kind::One,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("FILE"),
                    default: None,
                },
                help: Str::lit("Unreachable after Many."),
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
        let shadowed_sh = complete(&shadowed, Shell::Bash);
        assert!(!shadowed_sh.contains("-o filenames"));
        assert!(!shadowed_sh.contains("compopt"));
        assert!(!shadowed_sh.contains("_app_complete_files"));
        assert!(shadowed_sh.contains("complete -o default -F _app_complete 'app'\n"));
        {
            assert!(have("bash"));
            assert!(syntax_ok(&many_sh, "bash", "-n"));
            assert!(syntax_ok(&shadowed_sh, "bash", "-n"));
            Ok(())
        }
    });
}

#[test]
fn bash_file_completion_runs_under_set_eu_bypasses_shadowing_and_drops_split_fragments() {
    rt::testing::check(|| {
        assert!(have("bash"));
        let sh = complete(&bash_quote_spec(), Shell::Bash);
        let mut driver = Str::lit("set -eu\n");
        driver.push_str("root=$(cd \"$(dirname \"$0\")\" && pwd)\n");
        driver.push_str("mkdir -p \"$root/bin\" \"$root/home/sub\" \"$root/work\"\n");
        driver.push_str("printf '#!/bin/sh\\n: > \"%s/MARK_PATH\"\\n' \"$root\"");
        driver.push_str(" > \"$root/bin/compopt\"\n");
        driver.push_str("chmod +x \"$root/bin/compopt\"\n");
        driver.push_str("compopt() { : > \"$root/MARK_FN\"; }\n");
        driver.push_str("export PATH=\"$root/bin:$PATH\" HOME=\"$root/home\"\n");
        driver.push_str(": > \"$root/home/sub/note.txt\"\n");
        driver.push_str(": > \"$root/home/sub/\"'t$(touch MARK_CMD).txt'\n");
        driver.push_str("cd \"$root/work\"\n");
        driver.push_str(": > 'a$(touch MARK_CMD).txt'\n");
        driver.push_str(": > $'i`touch MARK_NL`\\ni`touch MARK_NL`'\n");
        driver.push_str("mkdir $'d\\nother' $'directory\\notherdir' otherdir\n");
        driver.push_str(": > other\n");
        driver.push_str(": > $'report\\n.env'\n");
        driver.push_str(": > .env\n");
        driver.push_str(": > 'm`touch MARK_LCP`1'\n");
        driver.push_str(": > 'm`touch MARK_LCP`2'\n");
        driver.push_str(": > alpha1\n");
        driver.push_str(": > alpha2\n");
        driver.push_str("ln -s /nonexistent_blood_5182 'bad`touch MARK_SYM`'\n");
        driver.push_str("ln -s /nonexistent_blood_5182 plain_link\n");
        driver.push_str(&sh);
        driver.push_str("run_case() {\n");
        driver.push_str("    COMPREPLY=()\n");
        driver.push_str("    COMP_WORDS=(\"$@\")\n");
        driver.push_str("    COMP_CWORD=$((${#COMP_WORDS[@]} - 1))\n");
        driver.push_str("    _tool_complete\n");
        driver.push_str("    printf 'COUNT=%d\\n' \"${#COMPREPLY[@]}\"\n");
        driver.push_str("    if (( ${#COMPREPLY[@]} > 0 )); then\n");
        driver.push_str("        printf 'ITEM=%s\\n' \"${COMPREPLY[@]}\" | LC_ALL=C sort\n");
        driver.push_str("    fi\n");
        driver.push_str("}\n");
        driver.push_str("run_case tool --config a\n");
        driver.push_str("run_case tool --config i\n");
        driver.push_str("run_case tool --dir d\n");
        driver.push_str("run_case tool --dir dir\n");
        driver.push_str("run_case tool --config rep\n");
        driver.push_str("run_case tool --config bad\n");
        driver.push_str("run_case tool --config plain_\n");
        driver.push_str("run_case tool --config alpha\n");
        driver.push_str("run_case tool --config '~/sub/n'\n");
        driver.push_str("COMPREPLY=(); COMP_WORDS=(tool --config '~/sub/t'); COMP_CWORD=2\n");
        driver.push_str("_tool_complete\n");
        driver.push_str("if [ \"${COMPREPLY[0]-}\" = ");
        driver.push_str("\"$root/home/sub/\"'t$(touch MARK_CMD).txt' ]; then\n");
        driver.push_str("    echo 'TILDE_OK'\n");
        driver.push_str("fi\n");
        driver.push_str("if (( BASH_VERSINFO[0] >= 4 )); then\n");
        driver.push_str("    (shopt -s nocasematch extglob; run_case tool --config m)\n");
        driver.push_str("    (enable -n compopt; COMP_TYPE=9; run_case tool --config a)\n");
        driver.push_str("    (mkdir -p \"$root/fig\" && cd \"$root/fig\"\n");
        driver.push_str("     : > 'f`touch MARK_FIG`1'; : > 'f`touch MARK_FIG`2'; : > fb.o\n");
        driver.push_str("     : > 'g`touch MARK_FIG`1.o'; : > 'g`touch MARK_FIG`2.o'; : > gb.o\n");
        driver.push_str("     : > 'u$VAR.1'; : > 'u$VAR.2'; : > $'ub\\xc3\\xa9'\n");
        driver.push_str("     : > 'q$VAR.txt'\n");
        driver.push_str("     fig_n() {\n");
        driver.push_str("         COMPREPLY=(); COMP_WORDS=(tool --config \"$1\"); COMP_CWORD=2\n");
        driver.push_str("         _tool_complete; printf '%d' \"${#COMPREPLY[@]}\"\n");
        driver.push_str("     }\n");
        driver.push_str("     shopt -s nocasematch extglob\n");
        driver.push_str("     r=\"$(FIGNORE=.o fig_n f)$(FIGNORE=::: fig_n f)\"\n");
        driver.push_str("     r=\"$r$(FIGNORE='x\\:b' fig_n f)$(FIGNORE='x\\:' fig_n f)\"\n");
        driver.push_str("     r=\"$r$(LC_ALL=C.UTF-8 FIGNORE=$'\\xa9' fig_n u)\"\n");
        driver.push_str("     r=\"$r$(FIGNORE=.o fig_n g)\"\n");
        driver.push_str("     r=\"$r$(FIGNORE=.o fig_n q)$(FIGNORE=.txt fig_n q)\"\n");
        driver.push_str("     unset FIGNORE; r=\"$r$(fig_n f)\"\n");
        driver.push_str("     echo \"FIG=$r\"\n");
        driver.push_str("     if [[ -e MARK_FIG ]]; then echo 'MARKED:MARK_FIG'; fi)\n");
        driver.push_str("else\n");
        driver.push_str("    echo 'COUNT=0'\n");
        driver.push_str("    echo 'COUNT=0'\n");
        driver.push_str("    echo 'FIG=030000113'\n");
        driver.push_str("fi\n");
        driver.push_str("if (( BASH_VERSINFO[0] >= 5 )); then\n");
        driver.push_str("    (shopt -s localvar_inherit; declare -i _cand_lo=0 _lcp=0 cand=0\n");
        driver.push_str("     declare -a hits=(0)\n");
        driver.push_str("     : > 'hits[$(touch MARK_LVI)0]+1'\n");
        driver.push_str("     : > 'hits[$(touch MARK_LVI)0]+2'\n");
        driver.push_str("     run_case tool --config hits)\n");
        driver.push_str("    (shopt -s localvar_inherit; declare -l _lcp_path=''\n");
        driver.push_str("     : > 'U`touch MARK_LVI`1'; : > 'U`touch MARK_LVI`2'\n");
        driver.push_str("     : > 'u`touch MARK_LVI`'\n");
        driver.push_str("     if [[ ! -e 'U`touch MARK_LVI`' ]]; then\n");
        driver.push_str("         run_case tool --config U\n");
        driver.push_str("     else echo 'COUNT=0'; fi)\n");
        driver.push_str("else\n");
        driver.push_str("    echo 'COUNT=0'\n");
        driver.push_str("    echo 'COUNT=0'\n");
        driver.push_str("fi\n");
        driver.push_str("tfd=''\n");
        driver.push_str("if [[ -d /proc/self/fd ]]; then\n");
        driver.push_str("    while IFS= read -r _; do\n");
        driver.push_str("        for (( n = 10; n < 64; n++ )); do\n");
        driver
            .push_str("            if [[ -e \"/proc/self/fd/$n\" ]]; then tfd=\"$n\"; break; fi\n");
        driver.push_str("        done\n");
        driver.push_str("    done < <(printf 'x\\n')\n");
        driver.push_str("fi\n");
        driver.push_str("if [[ -n \"$tfd\" && ! -e \"/proc/self/fd/$tfd\" ]]; then\n");
        driver.push_str("    ln -s \"/proc/self/fd/$tfd\" 'fd`touch MARK_FD`'\n");
        driver.push_str("    run_case tool --config fd\n");
        driver.push_str("else\n");
        driver.push_str("    echo 'COUNT=0'\n");
        driver.push_str("fi\n");
        driver.push_str("(mkdir -p \"$root/real\" '$COLDIR'\n");
        driver.push_str(" : > \"$root/real/x1\"; : > \"$root/real/x2\"\n");
        driver.push_str(" ln -s /nonexistent_blood_5182 '$COLDIR/x1'\n");
        driver.push_str(" export COLDIR=\"$root/real\"\n");
        driver.push_str(" compgen() { printf '%s\\n' '$COLDIR/x1' '$COLDIR/x2'; }\n");
        driver.push_str(" COMPREPLY=(); COMP_WORDS=(tool --config '$COLDIR/x'); COMP_CWORD=2\n");
        driver.push_str(" _tool_complete\n");
        driver.push_str(" if [ \"${#COMPREPLY[@]}\" = 2 ] ");
        driver.push_str("&& [ \"${COMPREPLY[0]}\" = \"$root/real/x1\" ]");
        driver
            .push_str(" && [ \"${COMPREPLY[1]}\" = \"$root/real/x2\" ]; then echo 'COL_OK'; fi)\n");
        driver.push_str("(unset eq_pfx; COMPREPLY=(); _tool_complete_files -f alpha\n");
        driver.push_str(" echo \"DIRECT=${#COMPREPLY[@]}\")\n");
        driver
            .push_str("(unset COMPREPLY; COMP_WORDBREAKS=' '; COMP_WORDS=(tool '--config=zzz')\n");
        driver.push_str(" COMP_CWORD=1; _tool_complete\n");
        driver.push_str(" if [[ -z \"${COMPREPLY[@]+x}\" ]]; then echo 'EQ_EMPTY'; fi)\n");
        driver.push_str("(unset COMPREPLY; COMP_WORDBREAKS=' '; COMP_WORDS=(tool '--config=a')\n");
        driver.push_str(" COMP_CWORD=1; _tool_complete\n");
        driver.push_str(
            " if [[ -n \"${COMPREPLY[@]+x}\" ]]; then n=${#COMPREPLY[@]}; else n=0; fi\n",
        );
        driver.push_str(" if (( BASH_VERSINFO[0] >= 4 )); then want=0; else want=3; fi\n");
        driver.push_str(
            " if [ \"$n\" -eq \"$want\" ]; then echo 'EQ_OK'; else echo \"EQ=$n\"; fi)\n",
        );
        driver.push_str("unset HOME\n");
        driver.push_str("run_case tool --config '~/sub/n'\n");
        driver.push_str("for m in \"$root/MARK_PATH\" \"$root/MARK_FN\" ");
        driver.push_str("MARK_CMD MARK_NL MARK_SYM MARK_LCP MARK_LVI MARK_FD; do\n");
        driver.push_str("    if [[ -e \"$m\" ]]; then echo \"MARKED:$m\"; fi\n");
        driver.push_str("done\n");
        let out = run_file(&driver, "bash", "quote.sh").unwrap_or_default();
        let mut want = Str::lit("COUNT=3\nITEM=a$(touch MARK_CMD).txt\nITEM=alpha1\nITEM=alpha2\n");
        want.push_str("COUNT=0\nCOUNT=0\nCOUNT=0\nCOUNT=0\nCOUNT=0\n");
        want.push_str("COUNT=1\nITEM=plain_link\n");
        want.push_str("COUNT=2\nITEM=alpha1\nITEM=alpha2\n");
        want.push_str("COUNT=1\nITEM=~/sub/note.txt\nTILDE_OK\n");
        want.push_str("COUNT=0\nCOUNT=0\nFIG=030000113\nCOUNT=0\nCOUNT=0\nCOUNT=0\n");
        want.push_str("COL_OK\nDIRECT=2\nEQ_EMPTY\nEQ_OK\nCOUNT=0\n");
        assert_eq!(&*out, &*want);
        Ok(())
    });
}
