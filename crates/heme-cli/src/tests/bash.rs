//! `std/cli/complete/bash_tests.blood`.
#[allow(unused_imports)]
use crate::tests_complete::*;
#[allow(unused_imports)]
use crate::tests_expanded_complete::*;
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

/// Single-quoted Python string literal for a filesystem path.
pub(crate) fn py_quote(text: &str) -> Str {
    let esc = rt::text::replace(text, "\\", "\\\\");
    rt::text(&[&"'", &rt::text::replace(&esc, "'", "\\'"), &"'"])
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

/// Python PTY helper functions and reusable shell session for
/// [[cli.complete_tests.bash_pty_driver]].
pub(crate) fn bash_pty_helpers() -> Str {
    let mut py = Str::lit("def read_avail(fd, timeout):\n");
    py.push_str("    if not select.select([fd], [], [], timeout)[0]: return b''\n");
    py.push_str("    try: return os.read(fd, 4096)\n");
    py.push_str("    except OSError: return b''\n");
    py.push_str("def drain_idle(fd, idle):\n");
    py.push_str("    buf = b''\n");
    py.push_str("    while True:\n");
    py.push_str("        chunk = read_avail(fd, idle)\n");
    py.push_str("        if not chunk: return buf\n");
    py.push_str("        buf += chunk\n");
    py.push_str("def drain_close(fd):\n");
    py.push_str("    if fd is None: return\n");
    py.push_str("    end = time.monotonic() + 0.5\n");
    py.push_str("    while time.monotonic() < end:\n");
    py.push_str("        if not read_avail(fd, 0.02): break\n");
    py.push_str("    try: os.close(fd)\n");
    py.push_str("    except OSError: pass\n");
    py.push_str("def reap(pid):\n");
    py.push_str(
        "    for sig, wait in ((None, 1.0), (signal.SIGTERM, 0.5), (signal.SIGKILL, 1.0)):\n",
    );
    py.push_str("        if sig is not None:\n");
    py.push_str("            try: os.kill(pid, sig)\n");
    py.push_str("            except ProcessLookupError: pass\n");
    py.push_str("        end = time.monotonic() + wait\n");
    py.push_str("        while time.monotonic() < end:\n");
    py.push_str("            try:\n");
    py.push_str("                if os.waitpid(pid, os.WNOHANG)[0] != 0: return\n");
    py.push_str("            except ChildProcessError: return\n");
    py.push_str("            time.sleep(0.01)\n");
    py.push_str("    raise RuntimeError('failed to reap %d' % pid)\n");
    py.push_str("class Session:\n");
    py.push_str("    def __init__(self, bash_bin, script, extra_rc, bd, root, sid):\n");
    py.push_str("        self.fd = None; self.pid = 0; self.n = 0; self.buf = b''\n");
    py.push_str("        self.home = os.path.join(root, 'home_%d' % sid); os.mkdir(self.home)\n");
    py.push_str("        rc = os.path.join(root, 'rc_%d' % sid)\n");
    py.push_str("        with open(rc, 'w') as f:\n");
    py.push_str("            f.write(\"__n=0\\nPROMPT_COMMAND='__n=$((__n+1))'\\n\"\n");
    py.push_str("                + \"PS1='__P${__n}__ '\\nPS2='__CONT__ '\\n\"\n");
    py.push_str(
        "                + 'bind \"set enable-bracketed-paste off\" 2>/dev/null || true\\n'\n",
    );
    py.push_str("                + 'bind \"set bell-style none\" 2>/dev/null || true\\n'\n");
    py.push_str(
        "                + 'bind \"set show-all-if-ambiguous off\" 2>/dev/null || true\\n'\n",
    );
    py.push_str("                + 'export VAR=EXPANDED\\n' + extra_rc + '\\n'\n");
    py.push_str("                + '. ' + shlex.quote(script) + '\\n')\n");
    py.push_str("        base_path = os.environ.get('PATH', '/usr/bin:/bin')\n");
    py.push_str("        env = {'HOME': self.home, 'PATH': bd + ':' + base_path,\n");
    py.push_str("               'TERM': 'dumb', 'INPUTRC': '/dev/null', 'LC_ALL': 'C'}\n");
    py.push_str("        pid, fd = pty.fork()\n");
    py.push_str("        if pid == 0:\n");
    py.push_str("            args = [bash_bin, '--noprofile', '--rcfile', rc, '-i']\n");
    py.push_str("            os.execve(bash_bin, args, env)\n");
    py.push_str("        self.pid, self.fd = pid, fd\n");
    py.push_str("        self.ok = self.wait_prompt() == 'OK'\n");
    py.push_str("    def wait_prompt(self, allow_ps2=False):\n");
    py.push_str("        self.n += 1\n");
    py.push_str("        tok = ('__P%d__ ' % self.n).encode()\n");
    py.push_str("        end = time.monotonic() + 5.0\n");
    py.push_str("        while time.monotonic() < end:\n");
    py.push_str("            i = self.buf.find(tok)\n");
    py.push_str("            if i >= 0: self.buf = self.buf[i + len(tok):]; return 'OK'\n");
    py.push_str("            if allow_ps2 and b'__CONT__ ' in self.buf: return 'PS2'\n");
    py.push_str("            self.buf += read_avail(self.fd, 0.05)\n");
    py.push_str("        return 'TIMEOUT'\n");
    py.push_str("    def close(self):\n");
    py.push_str("        if self.fd is not None:\n");
    py.push_str("            try: os.write(self.fd, b'exit\\r')\n");
    py.push_str("            except OSError: pass\n");
    py.push_str("        drain_close(self.fd); self.fd = None\n");
    py.push_str("        if self.pid > 0: reap(self.pid); self.pid = 0\n");
    py
}

/// Python PTY driver that completes and runs hostile file and directory names in interactive bash,
/// reusing one shell session per `(bash, script, extra_rc)` so dual-bash runs stay well under 30s.
pub(crate) fn bash_pty_driver(comp_path: &str, auto_path: &str, opt_path: &str) -> Str {
    let mut py = Str::lit("import os, pty, select, shlex, shutil\n");
    py.push_str("import signal, subprocess, sys, tempfile, time\n");
    py.push_str(&rt::text(&[&"COMP = ", &py_quote(comp_path), &"\n"]));
    py.push_str(&rt::text(&[&"AUTO = ", &py_quote(auto_path), &"\n"]));
    py.push_str(&rt::text(&[&"OPT = ", &py_quote(opt_path), &"\n"]));
    py.push_str("bashes = []\n");
    py.push_str("for cand in (shutil.which('bash'), '/bin/bash'):\n");
    py.push_str("    if cand and os.path.exists(cand):\n");
    py.push_str("        rp = os.path.realpath(cand)\n");
    py.push_str("        if rp not in bashes: bashes.append(rp)\n");
    py.push_str(&bash_pty_helpers());
    py.push_str("def make_bin(root):\n");
    py.push_str("    bd = os.path.join(root, 'bin'); os.makedirs(bd, exist_ok=True)\n");
    py.push_str("    tp = os.path.join(bd, 'tool')\n");
    py.push_str("    with open(tp, 'w') as f:\n");
    py.push_str("        f.write('#!/bin/sh\\nif [ \"$#\" -gt 0 ]; then '\n");
    py.push_str("            + \"printf '%s\\\\000' \\\"$@\\\"; fi > \\\"$OUT\\\"\\n\")\n");
    py.push_str("    os.chmod(tp, 0o755)\n");
    py.push_str("    pp = os.path.join(bd, 'pwn')\n");
    py.push_str("    with open(pp, 'w') as f:\n");
    py.push_str("        f.write('#!/bin/sh\\n: > \"$PWN_MARK\"\\n')\n");
    py.push_str("    os.chmod(pp, 0o755)\n");
    py.push_str("    return bd\n");
    py.push_str("def run_case(sess, root, cid, entries, keys, setup=''):\n");
    py.push_str("    wd = os.path.join(root, 'w%d' % cid); os.mkdir(wd)\n");
    py.push_str("    hd = sess.home\n");
    py.push_str("    out_p = os.path.join(root, 'a%d' % cid)\n");
    py.push_str("    if not sess.ok: return ['NO_PROMPT'], None, wd, hd\n");
    py.push_str("    for name in os.listdir(hd):\n");
    py.push_str("        p = os.path.join(hd, name)\n");
    py.push_str("        if not os.path.islink(p) and os.path.isdir(p): shutil.rmtree(p)\n");
    py.push_str("        else: os.unlink(p)\n");
    py.push_str("    for kind, name in entries:\n");
    py.push_str("        base = hd if kind == 'hf' else wd\n");
    py.push_str("        p = os.path.join(base, name)\n");
    py.push_str("        os.makedirs(os.path.dirname(p), exist_ok=True)\n");
    py.push_str("        if kind == 'd': os.mkdir(p)\n");
    py.push_str("        elif kind == 's': os.symlink('/nonexistent_blood_5182', p)\n");
    py.push_str("        else:\n");
    py.push_str("            with open(p, 'w') as f: f.write('x')\n");
    py.push_str("    prep = ('cd %s && export TESTDIR=%s OUT=%s PWN_MARK=%s'\n");
    py.push_str("        ' && unset FIGNORE A B path _drop _mode _keep_def _cdir') % (\n");
    py.push_str("        shlex.quote(wd), shlex.quote(wd),\n");
    py.push_str("        shlex.quote(out_p), shlex.quote(wd + '/MARK_PWN'))\n");
    py.push_str("    if setup: prep += ' && ' + setup.replace('{WD}', shlex.quote(wd))\n");
    py.push_str("    os.write(sess.fd, (prep + '\\r').encode('utf-8'))\n");
    py.push_str("    st = sess.wait_prompt()\n");
    py.push_str("    if st != 'OK': return ['PREP_' + st], None, wd, hd\n");
    py.push_str("    for k in keys:\n");
    py.push_str("        os.write(sess.fd, k.encode('utf-8'))\n");
    py.push_str("        if k == '\\t': sess.buf += drain_idle(sess.fd, 0.02)\n");
    py.push_str("    st = sess.wait_prompt(allow_ps2=True)\n");
    py.push_str("    if st != 'OK': return [st], None, wd, hd\n");
    py.push_str("    marks = sorted(x for x in os.listdir(wd) if x.startswith('MARK'))\n");
    py.push_str("    argv = None\n");
    py.push_str("    if os.path.exists(out_p):\n");
    py.push_str("        raw = open(out_p, 'rb').read()\n");
    py.push_str("        argv = [x.decode('utf-8') for x in raw.split(b'\\0')[:-1]]\n");
    py.push_str("    return marks, argv, wd, hd\n");
    py.push_str("def tab(line, tail=''):\n");
    py.push_str("    ks = [line, '\\t']\n");
    py.push_str("    if tail: ks.append(tail)\n");
    py.push_str("    ks.append('\\r')\n");
    py.push_str("    return ks\n");
    py.push_str("cases = [\n");
    py.push_str("    (COMP, [('f', 'a$(touch MARK1).txt')], tab('tool --config a'),\n");
    py.push_str("        ['--config', 'a$(touch MARK1).txt'], ''),\n");
    py.push_str("    (COMP, [('f', 'b`pwn`.txt')], tab('tool --config b'),\n");
    py.push_str("        ['--config', 'b`pwn`.txt'], ''),\n");
    py.push_str("    (COMP, [('f', 'd space.txt')], tab('tool --config d'),\n");
    py.push_str("        ['--config', 'd space.txt'], ''),\n");
    py.push_str("    (COMP, [('f', 'a space.txt')], tab('tool --config \"a'),\n");
    py.push_str("        ['--config', 'a space.txt'], ''),\n");
    py.push_str("    (COMP, [('f', \"e'q.txt\")], tab('tool --config e'),\n");
    py.push_str("        ['--config', \"e'q.txt\"], ''),\n");
    py.push_str("    (COMP, [('f', '~k$(pwn)')], tab('tool --config ~k'),\n");
    py.push_str("        ['--config', '~k$(pwn)'], ''),\n");
    py.push_str("    (COMP, [('d', 'dir$(pwn)'), ('f', 'dir_file')], tab('tool --dir dir'),\n");
    py.push_str("        ['--dir', 'dir$(pwn)/'], ''),\n");
    py.push_str("    (COMP, [('f', 'p$(pwn).txt')], tab('tool p'), ['p$(pwn).txt'], ''),\n");
    py.push_str("    (COMP, [('f', \"e'$(pwn)\")], tab(\"tool --config 'e\"),\n");
    py.push_str("        ['--config', \"e'$(pwn)\"], ''),\n");
    py.push_str("    (COMP, [('f', 'i`pwn`\\ni`pwn`')], tab('tool --config i'),\n");
    py.push_str("        ['--config', 'i'], ''),\n");
    py.push_str("    (COMP, [('f', 'report\\n.env'), ('f', '.env')], tab('tool --config rep'),\n");
    py.push_str("        ['--config', 'rep'], ''),\n");
    py.push_str("    (COMP, [('f', 'a`pwn`1'), ('f', 'a`pwn`2'), ('s', 'ab')],\n");
    py.push_str("        tab('tool --config a'), ['--config', 'a'], ''),\n");
    py.push_str("    (COMP, [('f', 'a`pwn`'), ('f', 'a`pwn`1')],\n");
    py.push_str("        tab('tool --config a'), ['--config', 'a`pwn`'], ''),\n");
    py.push_str("    (COMP, [('f', 'a b 1'), ('f', 'a b 2')],\n");
    py.push_str("        tab('tool --config a'), ['--config', 'a b '], ''),\n");
    py.push_str("    (COMP, [('hf', 'sub/a$(pwn).txt')], tab('tool --config ~/sub/a'),\n");
    py.push_str("        ['--config', '{HOME}/sub/a$(pwn).txt'], ''),\n");
    py.push_str("    (COMP, [('hf', 'sub/a$VAR.txt')], tab('tool --config ~/sub/a'),\n");
    py.push_str("        ['--config', '{HOME}/sub/a$VAR.txt'], ''),\n");
    py.push_str("    (COMP, [('hf', 'sub/aplain.txt')], tab('tool --config ~/sub/a'),\n");
    py.push_str("        ['--config', '{HOME}/sub/aplain.txt'], ''),\n");
    py.push_str("    (AUTO, [('f', 'plain.txt')], tab('tool --input $TESTDIR/p'),\n");
    py.push_str("        ['--input', '{WD}/plain.txt'], ''),\n");
    py.push_str("    (AUTO, [('f', 'x$(pwn).txt')], tab('tool --input $TESTDIR/x'),\n");
    py.push_str("        ['--input', '{WD}/x$(pwn).txt'], ''),\n");
    py.push_str("    (AUTO, [('f', 'a b.txt')], tab('tool --input a\\\\ b'),\n");
    py.push_str("        ['--input', 'a b.txt'], ''),\n");
    py.push_str("    (OPT, [('f', 'a$(pwn).txt')], tab('tool --verify=a'),\n");
    py.push_str("        ['--verify=a$(pwn).txt'], ''),\n");
    py.push_str("    (COMP, [('f', 'a$(pwn).txt')], tab('tool --config=a'),\n");
    py.push_str("        ['--config=a$(pwn).txt'], ''),\n");
    py.push_str("    (COMP, [('f', 'plain.txt')], tab('tool --config=p'),\n");
    py.push_str("        ['--config=plain.txt'], ''),\n");
    py.push_str(
        "    (COMP, [('f', 'other.txt')], ['tool --mode f', '\\t', 'ser', '\\t', '\\r'],\n",
    );
    py.push_str("        ['--mode', 'fast', 'serve'], ''),\n");
    py.push_str("]\n");
    py.push_str("for b in bashes:\n");
    py.push_str("    vc = 'echo ${BASH_VERSINFO[0]} ${BASH_VERSINFO[1]}'\n");
    py.push_str("    maj, mn = (int(x) for x in subprocess.check_output([b, '-c', vc]).split())\n");
    py.push_str("    b4 = maj >= 4\n");
    py.push_str("    dq_drop = (maj, mn) >= (5, 3)\n");
    py.push_str("    dq_tail = '\"' if dq_drop else ''\n");
    py.push_str("    ic = 'bind \"set completion-ignore-case on\"'\n");
    py.push_str("    mc = 'bind \\'\"\\\\t\": menu-complete\\''\n");
    py.push_str("    noeq = 'COMP_WORDBREAKS=\"${COMP_WORDBREAKS//=}\"'\n");
    py.push_str("    extra = [\n");
    py.push_str("        (OPT, [('d', 'serve')], tab('tool ser'),\n");
    py.push_str("            ['serve' if b4 else 'serve/'], ''),\n");
    py.push_str("        (OPT, [('f', 'a$(pwn).txt')], tab('tool --verify=a'),\n");
    py.push_str("            ['--verify=a' if b4 else '--verify=a$(pwn).txt'], noeq),\n");
    py.push_str("        (COMP, [('f', 'a`pwn`1'), ('f', 'a`pwn`2')], tab('tool --config=a'),\n");
    py.push_str("            ['--config=a' if b4 else '--config=a`pwn`'], ''),\n");
    py.push_str("        (COMP, [('f', 'a$(pwn).txt')], tab('tool --config=a'),\n");
    py.push_str("            ['--config=a' if b4 else '--config=a$(pwn).txt'], noeq),\n");
    py.push_str("        (COMP, [('f', 'a`pwn`1'), ('f', 'a`pwn`2')], tab('tool --config=a'),\n");
    py.push_str("            ['--config=a' if b4 else '--config=a`pwn`'], noeq),\n");
    py.push_str("        (COMP, [('f', 'plain.txt')], tab('tool --config=p'),\n");
    py.push_str("            ['--config=plain.txt'], noeq),\n");
    py.push_str("        (COMP, [('f', 'a space.txt')], tab('tool --config=a'),\n");
    py.push_str("            ['--config=a space.txt'], noeq),\n");
    py.push_str("        (COMP, [('f', 'plain.txt'), ('d', '--config=plain.txt')],\n");
    py.push_str("            tab('tool --config=p'), ['--config=p'], noeq),\n");
    py.push_str("        (COMP, [('d', 'sub')], tab('tool --dir=s'), ['--dir=sub'], noeq),\n");
    py.push_str("        (AUTO, [('f', 'plain.txt')], tab('tool --input=$TESTDIR/p'),\n");
    py.push_str("            ['--input={WD}/plain.txt'], noeq),\n");
    py.push_str("        (AUTO, [('f', 'a$(pwn).txt')], tab('tool --input=a'),\n");
    py.push_str("            ['--input=a' if b4 else '--input=a$(pwn).txt'], noeq),\n");
    py.push_str("        (AUTO, [('f', '--input=z$(pwn)1'), ('f', '--input=z$(pwn)2')],\n");
    py.push_str("            tab('tool --input=z'),\n");
    py.push_str("            ['--input=z' if b4 else '--input=z$(pwn)'], noeq),\n");
    py.push_str("        (COMP, [('f', 'a`pwn`1'), ('f', 'a`pwn`2')], tab('tool --config a'),\n");
    py.push_str("            ['--config', 'a' if b4 else 'a`pwn`1'], mc),\n");
    py.push_str("        (AUTO, [('f', 'fallback.txt')], tab('tool --input fall'),\n");
    py.push_str("            ['--input', 'fallback.txt'], 'compgen() { return 1; }'),\n");
    py.push_str("        (COMP, [('f', 'a`pwn`1'), ('f', 'a`pwn`2')], tab('tool --config a'),\n");
    py.push_str("            ['--config', 'a' if b4 else 'a`pwn`'], ''),\n");
    py.push_str("        (COMP, [('f', 'a$(pwn)1'), ('f', 'a$(pwn)2')], tab('tool --config a'),\n");
    py.push_str("            ['--config', 'a' if b4 else 'a$(pwn)'], ''),\n");
    py.push_str("        (COMP, [('f', 'a$VAR.1'), ('f', 'a$VAR.2')], tab('tool --config a'),\n");
    py.push_str("            ['--config', 'a' if b4 else 'a$VAR.'], ''),\n");
    py.push_str("        (COMP, [('d', 'd`pwn`1'), ('d', 'd`pwn`2')], tab('tool --dir d'),\n");
    py.push_str("            ['--dir', 'd' if b4 else 'd`pwn`'], ''),\n");
    py.push_str("        (COMP, [('f', 'p`pwn`1'), ('f', 'p`pwn`2')], tab('tool p'),\n");
    py.push_str("            ['p' if b4 else 'p`pwn`'], ''),\n");
    py.push_str("        (COMP, [('f', 'a`pwn`1'), ('f', 'A`pwn`2')], tab('tool --config a'),\n");
    py.push_str("            ['--config', 'a' if b4 else 'a`pwn`'], ic),\n");
    py.push_str("        (AUTO, [('f', 'a`pwn`1'), ('f', 'a`pwn`2')], tab('tool --input a'),\n");
    py.push_str("            ['--input', 'a' if b4 else 'a`pwn`'], ''),\n");
    py.push_str("        (COMP, [('f', 'a$(pwn).txt')], tab('tool --config \"a', dq_tail),\n");
    py.push_str("            ['--config', 'a' if dq_drop else 'a$(pwn).txt'], ''),\n");
    py.push_str("        (COMP, [('f', 'b`pwn`.txt')], tab('tool --config \"b', dq_tail),\n");
    py.push_str("            ['--config', 'b' if dq_drop else 'b`pwn`.txt'], ''),\n");
    py.push_str("        (AUTO, [('f', 'a$(pwn).txt')], tab('tool --input \"a', dq_tail),\n");
    py.push_str("            ['--input', 'a' if dq_drop else 'a$(pwn).txt'], ''),\n");
    py.push_str("        (AUTO, [('s', 's`pwn`')], tab('tool --input s'),\n");
    py.push_str("            ['--input', 's' if b4 else 's`pwn`'], ''),\n");
    py.push_str("        (AUTO, [('f', 'onlyfile.txt')], tab('tool --dir only'),\n");
    py.push_str("            ['--dir', 'only' if b4 else 'onlyfile.txt'], ''),\n");
    py.push_str("        (COMP, [('d', 'serve')], tab('tool ser'),\n");
    py.push_str("            ['serve' if b4 else 'serve/'], ''),\n");
    py.push_str("        (COMP, [('f', 'a`pwn`1'), ('f', 'a`pwn`2'), ('f', 'ab.o')],\n");
    py.push_str("            tab('tool --config a'), ['--config', 'a' if b4 else 'a`pwn`'],\n");
    py.push_str("            '', 'FIGNORE=.o'),\n");
    py.push_str("        (COMP, [('f', 'a$VAR.1b'), ('f', 'a$VAR.2')],\n");
    py.push_str("            tab('tool --config a'), ['--config', 'a' if b4 else 'a$VAR.2'],\n");
    py.push_str("            '', \"FIGNORE='x\\\\:b'\"),\n");
    py.push_str("        (COMP, [('f', 's`pwn`1'), ('f', 's`pwn`2')], tab('tool s'),\n");
    py.push_str("            ['serve' if b4 else 's`pwn`'], '', 'FIGNORE=ve'),\n");
    py.push_str("        (AUTO, [('f', 'zzzz$(pwn).txt')], tab('tool --input $_drop/zzzz'),\n");
    py.push_str("            ['--input', '{WD}/zzzz' if b4 else '{WD}/zzzz$(pwn).txt'],\n");
    py.push_str("            '', '_drop={WD}'),\n");
    py.push_str("        (AUTO, [('f', 'real/plain.txt'), ('f', '-f/plain.txt')],\n");
    py.push_str("            tab('tool --input $_mode/p'), ['--input', '{WD}/real/plain.txt'],\n");
    py.push_str("            '', '_mode={WD}/real'),\n");
    py.push_str("        (AUTO, [('f', 'real/plain.txt'), ('f', '0/plain.txt')],\n");
    py.push_str(
        "            tab('tool --input $_keep_def/p'), ['--input', '{WD}/real/plain.txt'],\n",
    );
    py.push_str("            '', '_keep_def={WD}/real'),\n");
    py.push_str("        (AUTO, [('f', 'real/plain.txt')],\n");
    py.push_str("            tab('tool --input $_cdir/p'), ['--input', '{WD}/real/plain.txt'],\n");
    py.push_str("            '', '_cdir={WD}/real'),\n");
    py.push_str("        (COMP, [('d', 'build$/projects')], tab('tool --dir build$/p'),\n");
    py.push_str("            ['--dir', 'build$/projects/'], ''),\n");
    py.push_str("        (AUTO, [('f', 'plain.txt')], tab('tool --input ~+/p'),\n");
    py.push_str("            ['--input', '{WD}/plain.txt'], ''),\n");
    py.push_str("        (AUTO, [('f', 'plain.txt'), ('d', 'sub')], tab('tool --input ~-/p'),\n");
    py.push_str("            ['--input', '{WD}/plain.txt'], '', 'cd sub'),\n");
    py.push_str("        (AUTO, [('f', 'a$(pwn).txt')], tab('tool --input \"$TESTDIR\"/a'),\n");
    py.push_str("            ['--input', '{WD}/a' if b4 else '{WD}/a$(pwn).txt'], ''),\n");
    py.push_str("        (AUTO, [('f', 'sub/a$(pwn).txt')], tab('tool --input $A/$B/a'),\n");
    py.push_str("            ['--input', '{WD}/sub/a' if b4 else '{WD}/sub/a$(pwn).txt'],\n");
    py.push_str("            '', 'A={WD} B=sub'),\n");
    py.push_str("        (AUTO, [('f', 'a$(pwn).txt')], tab('tool --input ~+/a'),\n");
    py.push_str("            ['--input', '{WD}/a' if b4 else '{WD}/a$(pwn).txt'], ''),\n");
    py.push_str("        (AUTO, [('f', 'n\\n$(pwn)')], tab('tool --input ~+/n'),\n");
    py.push_str("            ['--input', '{WD}/n' if b4 else '{WD}/n\\n$(pwn)'], ''),\n");
    py.push_str("    ]\n");
    py.push_str("    if b4:\n");
    py.push_str("        extra += [\n");
    py.push_str("            (AUTO, [('f', 'p$(pwn).txt')], tab('tool --input $path/p'),\n");
    py.push_str("                ['--input', '{WD}/p'], '', 'path={WD}'),\n");
    py.push_str("            (AUTO, [('f', 'pplain.txt'), ('f', 'sub/p$(pwn).txt')],\n");
    py.push_str("                tab('tool --input ~+/$path/p'),\n");
    py.push_str("                ['--input', '{WD}/sub/p'], '', 'path=sub'),\n");
    py.push_str("        ]\n");
    py.push_str("    root = tempfile.mkdtemp(prefix='b_cmpl_')\n");
    py.push_str("    sessions = {}\n");
    py.push_str("    try:\n");
    py.push_str("        bd = make_bin(root)\n");
    py.push_str("        for cid, item in enumerate(cases + extra):\n");
    py.push_str("            sc, entries, keys, want_t, erc = item[:5]\n");
    py.push_str("            setup = item[5] if len(item) > 5 else ''\n");
    py.push_str("            key = (sc, erc)\n");
    py.push_str("            if key not in sessions:\n");
    py.push_str("                sessions[key] = Session(b, sc, erc, bd, root, len(sessions))\n");
    py.push_str("            marks, argv, wd, hd = run_case(\n");
    py.push_str("                sessions[key], root, cid, entries, keys, setup)\n");
    py.push_str(
        "            want = [w.replace('{WD}', wd).replace('{HOME}', hd) for w in want_t]\n",
    );
    py.push_str("            if marks or argv != want:\n");
    py.push_str("                print('FAIL', b, cid, repr(entries), marks, argv, want)\n");
    py.push_str("                sys.exit(0)\n");
    py.push_str("    finally:\n");
    py.push_str("        for s in sessions.values(): s.close()\n");
    py.push_str("        shutil.rmtree(root, ignore_errors=True)\n");
    py.push_str("print('OK')\n");
    py
}

#[test]
fn interactive_bash_quotes_completed_file_and_directory_names_instead_of_executing_them() {
    rt::testing::check(|| {
        assert!(have("bash"));
        if !have("python3") {
            return Ok(());
        }
        {
            let _layer_2 = rt::sys::SystemFs::provide();
            let _layer_3 = rt::sys::SystemEnv::provide();

            let td = rt::TempDir::with_prefix("b2_cli_pty")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let dir = rt::TempDir::path(td);
            let comp_path = rt::path::join(&dir, "tool.bash");
            let auto_path = rt::path::join(&dir, "auto.bash");
            let opt_path = rt::path::join(&dir, "opt.bash");
            write_file(&comp_path, &complete(&bash_quote_spec(), Shell::Bash))?;
            write_file(&auto_path, &complete(&bash_auto_spec(), Shell::Bash))?;
            write_file(
                &opt_path,
                &complete(&bash_default_missing_spec(), Shell::Bash),
            )?;
            let script = bash_pty_driver(&comp_path, &auto_path, &opt_path);
            let out = run_file(&script, "python3", "pty_check.py").unwrap_or_default();
            assert_eq!(&*out, "OK\n");
            Ok(())
        }
    });
}
