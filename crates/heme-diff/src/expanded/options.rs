//! `apps/bdiff/expanded/options.blood`.
use crate::*;

// Defined in apps/bdiff/options.blood:49 as
//     @derive(cli.Command)
//     priv struct Cli {
//         @cli.Command(help: "Normal output (default).") priv normal: bool
//         @cli.Command(short: "u", long: "unified-flag", hidden: true) priv unified_flag: bool
//         @cli.Command(short: "U", value_name: "N", help: "-u or --unified[=N]: unified patch (default 3 lines of context).") priv unified: Vec<str>
//         @cli.Command(short: "c", long: "context-flag", hidden: true) priv context_flag: bool
//         @cli.Command(short: "C", value_name: "N", help: "-c or --context[=N]: context diff (default 3 lines).") priv context: Vec<str>
//         @cli.Command(short: "e", help: "Write an ed script.") priv ed: bool
//         @cli.Command(short: "f", help: "Write a forward ed script.") priv forward_ed: bool
//         @cli.Command(short: "n", help: "Write an RCS diff.") priv rcs: bool
//         @cli.Command(short: "y", help: "Show both files in columns.") priv side_by_side: bool
//         @cli.Command(short: "W", value_name: "N", help: "Use N columns (default 130).") priv width: Vec<str>
//         @cli.Command(help: "Show only the left side for common lines.") priv left_column: bool
//         @cli.Command(help: "Hide common lines in side-by-side output.") priv suppress_common_lines: bool
//         @cli.Command(short: "L", value_name: "TEXT", help: "Replace one filename and timestamp. Repeat for both sides.") priv label: Vec<str>
//         @cli.Command(short: "q", help: "Report only whether files differ.") priv brief: bool
//         @cli.Command(short: "s", help: "Report identical files.") priv report_identical_files: bool
//         @cli.Command(short: "r", help: "Recurse into subdirectories.") priv recursive: bool
//         @cli.Command(short: "N", help: "Compare missing files as empty.") priv new_file: bool
//         @cli.Command(help: "Compare symbolic links themselves.") priv no_dereference: bool
//         @cli.Command(short: "a", help: "Treat binary files as text.") priv text: bool
//         @cli.Command(short: "d", help: "Find a smallest set of changes, even on difficult inputs.") priv minimal: bool
//         @cli.Command(short: "i", help: "Ignore ASCII case.") priv ignore_case: bool
//         @cli.Command(short: "w", help: "Ignore all white space.") priv ignore_all_space: bool
//         @cli.Command(short: "b", help: "Ignore changes in the amount of white space.") priv ignore_space_change: bool
//         @cli.Command(short: "Z", help: "Ignore trailing white space.") priv ignore_trailing_space: bool
//         @cli.Command(short: "B", help: "Ignore changes containing only blank lines.") priv ignore_blank_lines: bool
//         @cli.Command(help: "Remove a carriage return immediately before a newline.") priv strip_trailing_cr: bool
//         @cli.Command(short: "t", help: "Expand tabs in output.") priv expand_tabs: bool
//         @cli.Command(short: "T", help: "Make tabs line up by prepending a tab.") priv initial_tab: bool
//         @cli.Command(help: "Omit the prefix space on blank context lines.") priv suppress_blank_empty: bool
//         @cli.Command(default_missing: "auto", help: "Use --color[=WHEN]; bare --color detects a terminal.") priv color: Vec<std.sys.ColorMode>
//         @cli.Command(help: "Count visible additions, deletions and unchanged lines.") priv stat: bool
//         @cli.Command(help: "Apply a unified PATCH to BASE.") priv apply: bool
//         @cli.Command(help: "With --apply, only check whether the patch fits; exit 0, 1, or 2.") priv check: bool
//         @cli.Command(short: "o", value_name: "FILE", help: "Write the patched file here instead of stdout.") priv output: Vec<str>
//         @cli.Command(positional: true, value_name: "FILE", help: "Two files or directories. Use - for stdin.") priv files: Vec<str>
//     }
impl heme_cli::Command for Cli {
    fn decode(v0: &heme_cli::Matches, v1: heme_cli::CmdId) -> Result<Cli, heme_cli::Usage> {
        let v2: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "normal")).map_err(|v2| {
                heme_cli::invalid(v0, v1, "normal", &v2.text, &v2.expected, &v2.detail)
            })?;
        let v3: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "unified_flag"))
            .map_err(|v3| {
                heme_cli::invalid(v0, v1, "unified_flag", &v3.text, &v3.expected, &v3.detail)
            })?;
        let v4: Vec<Str> = <Vec<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v1, "unified"))
            .map_err(|v4| {
                heme_cli::invalid(v0, v1, "unified", &v4.text, &v4.expected, &v4.detail)
            })?;
        let v5: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "context_flag"))
            .map_err(|v5| {
                heme_cli::invalid(v0, v1, "context_flag", &v5.text, &v5.expected, &v5.detail)
            })?;
        let v6: Vec<Str> = <Vec<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v1, "context"))
            .map_err(|v6| {
                heme_cli::invalid(v0, v1, "context", &v6.text, &v6.expected, &v6.detail)
            })?;
        let v7: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "ed"))
            .map_err(|v7| heme_cli::invalid(v0, v1, "ed", &v7.text, &v7.expected, &v7.detail))?;
        let v8: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "forward_ed"))
            .map_err(|v8| {
                heme_cli::invalid(v0, v1, "forward_ed", &v8.text, &v8.expected, &v8.detail)
            })?;
        let v9: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "rcs"))
            .map_err(|v9| heme_cli::invalid(v0, v1, "rcs", &v9.text, &v9.expected, &v9.detail))?;
        let v10: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "side_by_side"))
            .map_err(|v10| {
                heme_cli::invalid(
                    v0,
                    v1,
                    "side_by_side",
                    &v10.text,
                    &v10.expected,
                    &v10.detail,
                )
            })?;
        let v11: Vec<Str> = <Vec<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v1, "width"))
            .map_err(|v11| {
            heme_cli::invalid(v0, v1, "width", &v11.text, &v11.expected, &v11.detail)
        })?;
        let v12: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "left_column"))
            .map_err(|v12| {
                heme_cli::invalid(v0, v1, "left_column", &v12.text, &v12.expected, &v12.detail)
            })?;
        let v13: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "suppress_common_lines"))
                .map_err(|v13| {
                    heme_cli::invalid(
                        v0,
                        v1,
                        "suppress_common_lines",
                        &v13.text,
                        &v13.expected,
                        &v13.detail,
                    )
                })?;
        let v14: Vec<Str> = <Vec<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v1, "label"))
            .map_err(|v14| {
            heme_cli::invalid(v0, v1, "label", &v14.text, &v14.expected, &v14.detail)
        })?;
        let v15: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "brief")).map_err(|v15| {
                heme_cli::invalid(v0, v1, "brief", &v15.text, &v15.expected, &v15.detail)
            })?;
        let v16: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "report_identical_files"))
                .map_err(|v16| {
                    heme_cli::invalid(
                        v0,
                        v1,
                        "report_identical_files",
                        &v16.text,
                        &v16.expected,
                        &v16.detail,
                    )
                })?;
        let v17: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "recursive"))
            .map_err(|v17| {
                heme_cli::invalid(v0, v1, "recursive", &v17.text, &v17.expected, &v17.detail)
            })?;
        let v18: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "new_file"))
            .map_err(|v18| {
                heme_cli::invalid(v0, v1, "new_file", &v18.text, &v18.expected, &v18.detail)
            })?;
        let v19: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "no_dereference"))
            .map_err(|v19| {
                heme_cli::invalid(
                    v0,
                    v1,
                    "no_dereference",
                    &v19.text,
                    &v19.expected,
                    &v19.detail,
                )
            })?;
        let v20: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "text")).map_err(|v20| {
                heme_cli::invalid(v0, v1, "text", &v20.text, &v20.expected, &v20.detail)
            })?;
        let v21: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "minimal"))
            .map_err(|v21| {
                heme_cli::invalid(v0, v1, "minimal", &v21.text, &v21.expected, &v21.detail)
            })?;
        let v22: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "ignore_case"))
            .map_err(|v22| {
                heme_cli::invalid(v0, v1, "ignore_case", &v22.text, &v22.expected, &v22.detail)
            })?;
        let v23: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "ignore_all_space")).map_err(
                |v23| {
                    heme_cli::invalid(
                        v0,
                        v1,
                        "ignore_all_space",
                        &v23.text,
                        &v23.expected,
                        &v23.detail,
                    )
                },
            )?;
        let v24: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "ignore_space_change"))
                .map_err(|v24| {
                    heme_cli::invalid(
                        v0,
                        v1,
                        "ignore_space_change",
                        &v24.text,
                        &v24.expected,
                        &v24.detail,
                    )
                })?;
        let v25: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "ignore_trailing_space"))
                .map_err(|v25| {
                    heme_cli::invalid(
                        v0,
                        v1,
                        "ignore_trailing_space",
                        &v25.text,
                        &v25.expected,
                        &v25.detail,
                    )
                })?;
        let v26: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "ignore_blank_lines"))
                .map_err(|v26| {
                    heme_cli::invalid(
                        v0,
                        v1,
                        "ignore_blank_lines",
                        &v26.text,
                        &v26.expected,
                        &v26.detail,
                    )
                })?;
        let v27: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "strip_trailing_cr")).map_err(
                |v27| {
                    heme_cli::invalid(
                        v0,
                        v1,
                        "strip_trailing_cr",
                        &v27.text,
                        &v27.expected,
                        &v27.detail,
                    )
                },
            )?;
        let v28: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "expand_tabs"))
            .map_err(|v28| {
                heme_cli::invalid(v0, v1, "expand_tabs", &v28.text, &v28.expected, &v28.detail)
            })?;
        let v29: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "initial_tab"))
            .map_err(|v29| {
                heme_cli::invalid(v0, v1, "initial_tab", &v29.text, &v29.expected, &v29.detail)
            })?;
        let v30: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "suppress_blank_empty"))
                .map_err(|v30| {
                    heme_cli::invalid(
                        v0,
                        v1,
                        "suppress_blank_empty",
                        &v30.text,
                        &v30.expected,
                        &v30.detail,
                    )
                })?;
        let v31: Vec<ColorMode> = <Vec<ColorMode> as heme_cli::Value>::read(heme_cli::texts(
            v0, v1, "color",
        ))
        .map_err(|v31| heme_cli::invalid(v0, v1, "color", &v31.text, &v31.expected, &v31.detail))?;
        let v32: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "stat")).map_err(|v32| {
                heme_cli::invalid(v0, v1, "stat", &v32.text, &v32.expected, &v32.detail)
            })?;
        let v33: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "apply")).map_err(|v33| {
                heme_cli::invalid(v0, v1, "apply", &v33.text, &v33.expected, &v33.detail)
            })?;
        let v34: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "check")).map_err(|v34| {
                heme_cli::invalid(v0, v1, "check", &v34.text, &v34.expected, &v34.detail)
            })?;
        let v35: Vec<Str> = <Vec<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v1, "output"))
            .map_err(|v35| {
                heme_cli::invalid(v0, v1, "output", &v35.text, &v35.expected, &v35.detail)
            })?;
        let v36: Vec<Str> = <Vec<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v1, "files"))
            .map_err(|v36| {
            heme_cli::invalid(v0, v1, "files", &v36.text, &v36.expected, &v36.detail)
        })?;
        let v37: Cli = Cli {
            normal: v2,
            unified_flag: v3,
            unified: v4,
            context_flag: v5,
            context: v6,
            ed: v7,
            forward_ed: v8,
            rcs: v9,
            side_by_side: v10,
            width: v11,
            left_column: v12,
            suppress_common_lines: v13,
            label: v14,
            brief: v15,
            report_identical_files: v16,
            recursive: v17,
            new_file: v18,
            no_dereference: v19,
            text: v20,
            minimal: v21,
            ignore_case: v22,
            ignore_all_space: v23,
            ignore_space_change: v24,
            ignore_trailing_space: v25,
            ignore_blank_lines: v26,
            strip_trailing_cr: v27,
            expand_tabs: v28,
            initial_tab: v29,
            suppress_blank_empty: v30,
            color: v31,
            stat: v32,
            apply: v33,
            check: v34,
            output: v35,
            files: v36,
        };
        Ok(v37)
    }
    fn header() -> heme_cli::Header {
        heme_cli::Header {
            name: Str::lit("cli"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut heme_cli::Spec, v1: heme_cli::CmdId) {
        buf_reserve(&mut v0.args, 35);
        heme_cli::arg(
            v0,
            v1,
            Str::lit("normal"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("normal"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Normal output (default)."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("unified_flag"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("u"),
                    long: Str::lit("unified-flag"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: heme_cli::ArgOptions {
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
                hidden: true,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("unified"),
            <Vec<Str> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::lit("U"),
                    long: Str::lit("unified"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("N"),
                    default: None,
                },
                help: Str::lit("-u or --unified[=N]: unified patch (default 3 lines of context)."),
                opts: heme_cli::ArgOptions {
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
                choices: <Vec<Str> as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("context_flag"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("c"),
                    long: Str::lit("context-flag"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: heme_cli::ArgOptions {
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
                hidden: true,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("context"),
            <Vec<Str> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::lit("C"),
                    long: Str::lit("context"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("N"),
                    default: None,
                },
                help: Str::lit("-c or --context[=N]: context diff (default 3 lines)."),
                opts: heme_cli::ArgOptions {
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
                choices: <Vec<Str> as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("ed"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("e"),
                    long: Str::lit("ed"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Write an ed script."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("forward_ed"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("f"),
                    long: Str::lit("forward-ed"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Write a forward ed script."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("rcs"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("n"),
                    long: Str::lit("rcs"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Write an RCS diff."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("side_by_side"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("y"),
                    long: Str::lit("side-by-side"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Show both files in columns."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("width"),
            <Vec<Str> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::lit("W"),
                    long: Str::lit("width"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("N"),
                    default: None,
                },
                help: Str::lit("Use N columns (default 130)."),
                opts: heme_cli::ArgOptions {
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
                choices: <Vec<Str> as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("left_column"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("left-column"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Show only the left side for common lines."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("suppress_common_lines"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("suppress-common-lines"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Hide common lines in side-by-side output."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("label"),
            <Vec<Str> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::lit("L"),
                    long: Str::lit("label"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("TEXT"),
                    default: None,
                },
                help: Str::lit("Replace one filename and timestamp. Repeat for both sides."),
                opts: heme_cli::ArgOptions {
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
                choices: <Vec<Str> as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("brief"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("q"),
                    long: Str::lit("brief"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Report only whether files differ."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("report_identical_files"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("s"),
                    long: Str::lit("report-identical-files"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Report identical files."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("recursive"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("r"),
                    long: Str::lit("recursive"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Recurse into subdirectories."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("new_file"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("N"),
                    long: Str::lit("new-file"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Compare missing files as empty."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("no_dereference"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("no-dereference"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Compare symbolic links themselves."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("text"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("a"),
                    long: Str::lit("text"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Treat binary files as text."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("minimal"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("d"),
                    long: Str::lit("minimal"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Find a smallest set of changes, even on difficult inputs."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("ignore_case"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("i"),
                    long: Str::lit("ignore-case"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Ignore ASCII case."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("ignore_all_space"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("w"),
                    long: Str::lit("ignore-all-space"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Ignore all white space."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("ignore_space_change"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("b"),
                    long: Str::lit("ignore-space-change"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Ignore changes in the amount of white space."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("ignore_trailing_space"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("Z"),
                    long: Str::lit("ignore-trailing-space"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Ignore trailing white space."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("ignore_blank_lines"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("B"),
                    long: Str::lit("ignore-blank-lines"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Ignore changes containing only blank lines."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("strip_trailing_cr"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("strip-trailing-cr"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Remove a carriage return immediately before a newline."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("expand_tabs"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("t"),
                    long: Str::lit("expand-tabs"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Expand tabs in output."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("initial_tab"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("T"),
                    long: Str::lit("initial-tab"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Make tabs line up by prepending a tab."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("suppress_blank_empty"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("suppress-blank-empty"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Omit the prefix space on blank context lines."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("color"),
            <Vec<ColorMode> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("color"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Use --color[=WHEN]; bare --color detects a terminal."),
                opts: heme_cli::ArgOptions {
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
                choices: <Vec<ColorMode> as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("stat"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("stat"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Count visible additions, deletions and unchanged lines."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("apply"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("apply"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Apply a unified PATCH to BASE."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("check"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("check"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("With --apply, only check whether the patch fits; exit 0, 1, or 2."),
                opts: heme_cli::ArgOptions {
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
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("output"),
            <Vec<Str> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::lit("o"),
                    long: Str::lit("output"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("FILE"),
                    default: None,
                },
                help: Str::lit("Write the patched file here instead of stdout."),
                opts: heme_cli::ArgOptions {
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
                choices: <Vec<Str> as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("files"),
            <Vec<Str> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Positional {
                    value_name: Str::lit("FILE"),
                    default: None,
                },
                help: Str::lit("Two files or directories. Use - for stdin."),
                opts: heme_cli::ArgOptions {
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
                choices: <Vec<Str> as heme_cli::Value>::choices(),
            },
        );
    }
}
