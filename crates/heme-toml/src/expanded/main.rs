//! `apps/btoml/expanded/main.blood`.
use crate::*;

// Defined in apps/btoml/main.blood:53 as
//     @derive(cli.Command)
//     priv struct GlobalOpts {
//         @cli.Command(last_wins: true, value_name: "VER", help: "TOML specification version: 1.0 or 1.1 (default: 1.1)")
//         priv toml: Option<str>,
//     }
impl heme_cli::Command for GlobalOpts {
    fn decode(v0: &heme_cli::Matches, v1: heme_cli::CmdId) -> Result<GlobalOpts, heme_cli::Usage> {
        let v2: Option<Str> = <Option<Str> as heme_cli::Value>::read(heme_cli::texts(
            v0, v1, "toml",
        ))
        .map_err(|v2| heme_cli::invalid(v0, v1, "toml", &v2.text, &v2.expected, &v2.detail))?;
        let v3: GlobalOpts = GlobalOpts { toml: v2 };
        Ok(v3)
    }
    fn header() -> heme_cli::Header {
        heme_cli::Header {
            name: Str::lit("global-opts"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut heme_cli::Spec, v1: heme_cli::CmdId) {
        buf_reserve(&mut v0.args, 1);
        heme_cli::arg(
            v0,
            v1,
            Str::lit("toml"),
            <Option<Str> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("toml"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::lit("VER"),
                    default: None,
                },
                help: Str::lit("TOML specification version: 1.0 or 1.1 (default: 1.1)"),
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
                choices: <Option<Str> as heme_cli::Value>::choices(),
            },
        );
    }
}

// Defined in apps/btoml/main.blood:59 as
//     @derive(cli.Command)
//     priv enum SubCmd {
//         @cli.Command(root: true, help: "Read, query, or edit TOML (default: write compact JSON)")
//         Run {
//             @cli.Command(help: "Validate one or more files (or stdin); print nothing on success")
//             check: bool,
//             @cli.Command(help: "Tag scalars with their TOML types (toml-test JSON; exits 1 on invalid TOML without --get/--check)")
//             tagged: bool,
//             @cli.Command(last_wins: true, value_name: "PATH", help: "Select a path: pkg.\"a.b\".0, arr[0].name, items[-1]")
//             get: Option<str>,
//             @cli.Command(value_name: "PATH=VALUE", help: "Set a TOML value at PATH, preserving comments (repeatable)")
//             set: Vec<str>,
//             @cli.Command(long: "set-str", value_name: "PATH=TEXT", help: "Set a raw string value at PATH without TOML quotes (repeatable)")
//             set_str: Vec<str>,
//             @cli.Command(value_name: "PATH", help: "Delete a key, table, or array element at PATH, preserving comments (repeatable)")
//             del: Vec<str>,
//             @cli.Command(alias: "raw", help: "Treat --set values as raw strings instead of TOML literals")
//             string: bool,
//             @cli.Command(long: "if-exists", help: "Ignore missing paths when using --del")
//             if_exists: bool,
//             @cli.Command(short: "i", long: "in-place", help: "Edit FILE in place atomically (preserves permissions)")
//             in_place: bool,
//             @cli.Command(short: "o", last_wins: true, value_name: "PATH", help: "Write output to PATH instead of stdout")
//             output: Option<std.path.OsPath>,
//             @cli.Command(positional: true, value_name: "FILE", help: "Read FILE (multiple require --check), or stdin when omitted or -; use -- - for a file named -")
//             files: Vec<cli.RawOperand>,
//         },
//         @cli.Command(help: "Format TOML canonically while preserving all comments")
//         Fmt {
//             @cli.Command(help: "Check whether input is already formatted (exit 0 if formatted, 1 if changes needed)")
//             check: bool,
//             @cli.Command(short: "i", long: "in-place", help: "Format FILE(s) in place atomically (preserves permissions)")
//             in_place: bool,
//             @cli.Command(short: "o", last_wins: true, value_name: "PATH", help: "Write formatted output to PATH instead of stdout")
//             output: Option<std.path.OsPath>,
//             @cli.Command(last_wins: true, default: "2", value_name: "N", help: "Spaces per indent level in multiline arrays and inline tables (default: 2)")
//             indent: u64,
//             @cli.Command(long: "sort-keys", help: "Sort keys and tables alphabetically")
//             sort_keys: bool,
//             @cli.Command(positional: true, value_name: "FILE", help: "Files to format (stdin when omitted or -)")
//             files: Vec<cli.RawOperand>,
//         },
//         @cli.Command(help: "Set a TOML value at PATH while preserving comments")
//         Set {
//             @cli.Command(alias: "raw", help: "Treat VALUE as a raw string instead of a TOML literal")
//             string: bool,
//             @cli.Command(short: "i", long: "in-place", help: "Edit FILE in place atomically (preserves permissions)")
//             in_place: bool,
//             @cli.Command(short: "o", last_wins: true, value_name: "PATH", help: "Write output to PATH instead of stdout")
//             output: Option<std.path.OsPath>,
//             @cli.Command(positional: true, value_name: "ARG", help: "PATH=VALUE [FILE], or PATH VALUE [FILE]")
//             args: Vec<cli.RawOperand>,
//         },
//         @cli.Command(help: "Delete a key, table, or array element at PATH while preserving comments")
//         Del {
//             @cli.Command(long: "if-exists", help: "Ignore missing path instead of exiting 1")
//             if_exists: bool,
//             @cli.Command(short: "i", long: "in-place", help: "Edit FILE in place atomically (preserves permissions)")
//             in_place: bool,
//             @cli.Command(short: "o", last_wins: true, value_name: "PATH", help: "Write output to PATH instead of stdout")
//             output: Option<std.path.OsPath>,
//             @cli.Command(positional: true, value_name: "PATH", help: "Path to delete")
//             path: str,
//             @cli.Command(positional: true, value_name: "FILE", help: "Read FILE, or stdin when omitted or -")
//             file: Option<cli.RawOperand>,
//         },
//     }
impl heme_cli::Command for SubCmd {
    fn decode(v0: &heme_cli::Matches, v1: heme_cli::CmdId) -> Result<SubCmd, heme_cli::Usage> {
        let v2: heme_cli::CmdId = heme_cli::chosen(v0, v1);
        let v3: Str = heme_cli::cmd_name(v0, v2);
        if heme_cli::is_default_cmd(v0, v2) {
            let v4: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v2, "check"))
                .map_err(|v4| {
                    heme_cli::invalid(v0, v2, "check", &v4.text, &v4.expected, &v4.detail)
                })?;
            let v5: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v2, "tagged"))
                .map_err(|v5| {
                    heme_cli::invalid(v0, v2, "tagged", &v5.text, &v5.expected, &v5.detail)
                })?;
            let v6: Option<Str> = <Option<Str> as heme_cli::Value>::read(heme_cli::texts(
                v0, v2, "get",
            ))
            .map_err(|v6| heme_cli::invalid(v0, v2, "get", &v6.text, &v6.expected, &v6.detail))?;
            let v7: Vec<Str> = <Vec<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v2, "set"))
                .map_err(|v7| {
                    heme_cli::invalid(v0, v2, "set", &v7.text, &v7.expected, &v7.detail)
                })?;
            let v8: Vec<Str> =
                <Vec<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v2, "set_str")).map_err(
                    |v8| heme_cli::invalid(v0, v2, "set_str", &v8.text, &v8.expected, &v8.detail),
                )?;
            let v9: Vec<Str> = <Vec<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v2, "del"))
                .map_err(|v9| {
                    heme_cli::invalid(v0, v2, "del", &v9.text, &v9.expected, &v9.detail)
                })?;
            let v10: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v2, "string"))
                .map_err(|v10| {
                    heme_cli::invalid(v0, v2, "string", &v10.text, &v10.expected, &v10.detail)
                })?;
            let v11: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v2, "if_exists"))
                .map_err(|v11| {
                heme_cli::invalid(v0, v2, "if_exists", &v11.text, &v11.expected, &v11.detail)
            })?;
            let v12: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v2, "in_place"))
                .map_err(|v12| {
                    heme_cli::invalid(v0, v2, "in_place", &v12.text, &v12.expected, &v12.detail)
                })?;
            let v13: Option<OsPath> = heme_cli::os_path(v0, v2, "output");
            let v14: Vec<heme_cli::RawOperand> = heme_cli::raw_operands(v0, v2, "files");
            Ok(SubCmd::Run {
                check: v4,
                tagged: v5,
                get: v6,
                set: v7,
                set_str: v8,
                del: v9,
                string: v10,
                if_exists: v11,
                in_place: v12,
                output: v13,
                files: v14,
            })
        } else if v3 == "fmt" {
            let v4: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v2, "check"))
                .map_err(|v4| {
                    heme_cli::invalid(v0, v2, "check", &v4.text, &v4.expected, &v4.detail)
                })?;
            let v5: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v2, "in_place"))
                .map_err(|v5| {
                    heme_cli::invalid(v0, v2, "in_place", &v5.text, &v5.expected, &v5.detail)
                })?;
            let v6: Option<OsPath> = heme_cli::os_path(v0, v2, "output");
            let v7: u64 = <u64 as heme_cli::Value>::read(heme_cli::texts(v0, v2, "indent"))
                .map_err(|v7| {
                    heme_cli::invalid(v0, v2, "indent", &v7.text, &v7.expected, &v7.detail)
                })?;
            let v8: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v2, "sort_keys"))
                .map_err(|v8| {
                    heme_cli::invalid(v0, v2, "sort_keys", &v8.text, &v8.expected, &v8.detail)
                })?;
            let v9: Vec<heme_cli::RawOperand> = heme_cli::raw_operands(v0, v2, "files");
            Ok(SubCmd::Fmt {
                check: v4,
                in_place: v5,
                output: v6,
                indent: v7,
                sort_keys: v8,
                files: v9,
            })
        } else if v3 == "set" {
            let v4: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v2, "string"))
                .map_err(|v4| {
                    heme_cli::invalid(v0, v2, "string", &v4.text, &v4.expected, &v4.detail)
                })?;
            let v5: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v2, "in_place"))
                .map_err(|v5| {
                    heme_cli::invalid(v0, v2, "in_place", &v5.text, &v5.expected, &v5.detail)
                })?;
            let v6: Option<OsPath> = heme_cli::os_path(v0, v2, "output");
            let v7: Vec<heme_cli::RawOperand> = heme_cli::raw_operands(v0, v2, "args");
            Ok(SubCmd::Set {
                string: v4,
                in_place: v5,
                output: v6,
                args: v7,
            })
        } else {
            let v4: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v2, "if_exists"))
                .map_err(|v4| {
                    heme_cli::invalid(v0, v2, "if_exists", &v4.text, &v4.expected, &v4.detail)
                })?;
            let v5: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v2, "in_place"))
                .map_err(|v5| {
                    heme_cli::invalid(v0, v2, "in_place", &v5.text, &v5.expected, &v5.detail)
                })?;
            let v6: Option<OsPath> = heme_cli::os_path(v0, v2, "output");
            let v7: Str = heme_cli::last(&heme_cli::texts(v0, v2, "path"));
            let v8: Option<heme_cli::RawOperand> = heme_cli::raw_operand(v0, v2, "file");
            Ok(SubCmd::Del {
                if_exists: v4,
                in_place: v5,
                output: v6,
                path: v7,
                file: v8,
            })
        }
    }
    fn header() -> heme_cli::Header {
        heme_cli::Header {
            name: Str::lit("sub-cmd"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut heme_cli::Spec, v1: heme_cli::CmdId) {
        buf_reserve(&mut v0.args, 26);
        {
            let v2: heme_cli::CmdId = heme_cli::default_sub(
                v0,
                v1,
                Str::lit("Read, query, or edit TOML (default: write compact JSON)"),
            );
            heme_cli::arg(
                v0,
                v2,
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
                    help: Str::lit(
                        "Validate one or more files (or stdin); print nothing on success",
                    ),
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
                v2,
                Str::lit("tagged"),
                <bool as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("tagged"),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit(
                        "Tag scalars with their TOML types (toml-test JSON; exits 1 on invalid TOML without --get/--check)",
                    ),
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
                v2,
                Str::lit("get"),
                <Option<Str> as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Option {
                        short: Str::new(),
                        long: Str::lit("get"),
                        aliases: Vec::new(),
                        last_wins: true,
                        arity: 1,
                        value_name: Str::lit("PATH"),
                        default: None,
                    },
                    help: Str::lit("Select a path: pkg.\"a.b\".0, arr[0].name, items[-1]"),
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
                    choices: <Option<Str> as heme_cli::Value>::choices(),
                },
            );
            heme_cli::arg(
                v0,
                v2,
                Str::lit("set"),
                <Vec<Str> as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Option {
                        short: Str::new(),
                        long: Str::lit("set"),
                        aliases: Vec::new(),
                        last_wins: false,
                        arity: 1,
                        value_name: Str::lit("PATH=VALUE"),
                        default: None,
                    },
                    help: Str::lit("Set a TOML value at PATH, preserving comments (repeatable)"),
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
                v2,
                Str::lit("set_str"),
                <Vec<Str> as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Option {
                        short: Str::new(),
                        long: Str::lit("set-str"),
                        aliases: Vec::new(),
                        last_wins: false,
                        arity: 1,
                        value_name: Str::lit("PATH=TEXT"),
                        default: None,
                    },
                    help: Str::lit(
                        "Set a raw string value at PATH without TOML quotes (repeatable)",
                    ),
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
                v2,
                Str::lit("del"),
                <Vec<Str> as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Option {
                        short: Str::new(),
                        long: Str::lit("del"),
                        aliases: Vec::new(),
                        last_wins: false,
                        arity: 1,
                        value_name: Str::lit("PATH"),
                        default: None,
                    },
                    help: Str::lit(
                        "Delete a key, table, or array element at PATH, preserving comments (repeatable)",
                    ),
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
                v2,
                Str::lit("string"),
                <bool as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("string"),
                        aliases: vec![Str::lit("raw")],
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Treat --set values as raw strings instead of TOML literals"),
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
                v2,
                Str::lit("if_exists"),
                <bool as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("if-exists"),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Ignore missing paths when using --del"),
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
                v2,
                Str::lit("in_place"),
                <bool as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Flag {
                        short: Str::lit("i"),
                        long: Str::lit("in-place"),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Edit FILE in place atomically (preserves permissions)"),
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
                v2,
                Str::lit("output"),
                heme_cli::Kind::Maybe,
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Option {
                        short: Str::lit("o"),
                        long: Str::lit("output"),
                        aliases: Vec::new(),
                        last_wins: true,
                        arity: 1,
                        value_name: Str::lit("PATH"),
                        default: None,
                    },
                    help: Str::lit("Write output to PATH instead of stdout"),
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
                        raw_bytes: true,
                        raw_pair_value: false,
                    },
                    section: Str::new(),
                    hidden: false,
                    short_help: true,
                    complete: Str::new(),
                    choices: Vec::new(),
                },
            );
            heme_cli::arg(
                v0,
                v2,
                Str::lit("files"),
                heme_cli::Kind::Many,
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Positional {
                        value_name: Str::lit("FILE"),
                        default: None,
                    },
                    help: Str::lit(
                        "Read FILE (multiple require --check), or stdin when omitted or -; use -- - for a file named -",
                    ),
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
                        raw_bytes: true,
                        raw_pair_value: false,
                    },
                    section: Str::new(),
                    hidden: false,
                    short_help: true,
                    complete: Str::new(),
                    choices: Vec::new(),
                },
            );
        }
        {
            let v2: heme_cli::CmdId = heme_cli::sub(
                v0,
                v1,
                Str::lit("fmt"),
                Str::lit("Format TOML canonically while preserving all comments"),
            );
            heme_cli::arg(
                v0,
                v2,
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
                    help: Str::lit(
                        "Check whether input is already formatted (exit 0 if formatted, 1 if changes needed)",
                    ),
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
                v2,
                Str::lit("in_place"),
                <bool as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Flag {
                        short: Str::lit("i"),
                        long: Str::lit("in-place"),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Format FILE(s) in place atomically (preserves permissions)"),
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
                v2,
                Str::lit("output"),
                heme_cli::Kind::Maybe,
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Option {
                        short: Str::lit("o"),
                        long: Str::lit("output"),
                        aliases: Vec::new(),
                        last_wins: true,
                        arity: 1,
                        value_name: Str::lit("PATH"),
                        default: None,
                    },
                    help: Str::lit("Write formatted output to PATH instead of stdout"),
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
                        raw_bytes: true,
                        raw_pair_value: false,
                    },
                    section: Str::new(),
                    hidden: false,
                    short_help: true,
                    complete: Str::new(),
                    choices: Vec::new(),
                },
            );
            heme_cli::arg(
                v0,
                v2,
                Str::lit("indent"),
                <u64 as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Option {
                        short: Str::new(),
                        long: Str::lit("indent"),
                        aliases: Vec::new(),
                        last_wins: true,
                        arity: 1,
                        value_name: Str::lit("N"),
                        default: Some(Str::lit("2")),
                    },
                    help: Str::lit(
                        "Spaces per indent level in multiline arrays and inline tables (default: 2)",
                    ),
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
                    choices: <u64 as heme_cli::Value>::choices(),
                },
            );
            heme_cli::arg(
                v0,
                v2,
                Str::lit("sort_keys"),
                <bool as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("sort-keys"),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Sort keys and tables alphabetically"),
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
                v2,
                Str::lit("files"),
                heme_cli::Kind::Many,
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Positional {
                        value_name: Str::lit("FILE"),
                        default: None,
                    },
                    help: Str::lit("Files to format (stdin when omitted or -)"),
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
                        raw_bytes: true,
                        raw_pair_value: false,
                    },
                    section: Str::new(),
                    hidden: false,
                    short_help: true,
                    complete: Str::new(),
                    choices: Vec::new(),
                },
            );
        }
        {
            let v2: heme_cli::CmdId = heme_cli::sub(
                v0,
                v1,
                Str::lit("set"),
                Str::lit("Set a TOML value at PATH while preserving comments"),
            );
            heme_cli::arg(
                v0,
                v2,
                Str::lit("string"),
                <bool as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("string"),
                        aliases: vec![Str::lit("raw")],
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Treat VALUE as a raw string instead of a TOML literal"),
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
                v2,
                Str::lit("in_place"),
                <bool as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Flag {
                        short: Str::lit("i"),
                        long: Str::lit("in-place"),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Edit FILE in place atomically (preserves permissions)"),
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
                v2,
                Str::lit("output"),
                heme_cli::Kind::Maybe,
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Option {
                        short: Str::lit("o"),
                        long: Str::lit("output"),
                        aliases: Vec::new(),
                        last_wins: true,
                        arity: 1,
                        value_name: Str::lit("PATH"),
                        default: None,
                    },
                    help: Str::lit("Write output to PATH instead of stdout"),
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
                        raw_bytes: true,
                        raw_pair_value: false,
                    },
                    section: Str::new(),
                    hidden: false,
                    short_help: true,
                    complete: Str::new(),
                    choices: Vec::new(),
                },
            );
            heme_cli::arg(
                v0,
                v2,
                Str::lit("args"),
                heme_cli::Kind::Many,
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Positional {
                        value_name: Str::lit("ARG"),
                        default: None,
                    },
                    help: Str::lit("PATH=VALUE [FILE], or PATH VALUE [FILE]"),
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
                        raw_bytes: true,
                        raw_pair_value: false,
                    },
                    section: Str::new(),
                    hidden: false,
                    short_help: true,
                    complete: Str::new(),
                    choices: Vec::new(),
                },
            );
        }
        {
            let v2: heme_cli::CmdId = heme_cli::sub(
                v0,
                v1,
                Str::lit("del"),
                Str::lit("Delete a key, table, or array element at PATH while preserving comments"),
            );
            heme_cli::arg(
                v0,
                v2,
                Str::lit("if_exists"),
                <bool as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("if-exists"),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Ignore missing path instead of exiting 1"),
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
                v2,
                Str::lit("in_place"),
                <bool as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Flag {
                        short: Str::lit("i"),
                        long: Str::lit("in-place"),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Edit FILE in place atomically (preserves permissions)"),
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
                v2,
                Str::lit("output"),
                heme_cli::Kind::Maybe,
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Option {
                        short: Str::lit("o"),
                        long: Str::lit("output"),
                        aliases: Vec::new(),
                        last_wins: true,
                        arity: 1,
                        value_name: Str::lit("PATH"),
                        default: None,
                    },
                    help: Str::lit("Write output to PATH instead of stdout"),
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
                        raw_bytes: true,
                        raw_pair_value: false,
                    },
                    section: Str::new(),
                    hidden: false,
                    short_help: true,
                    complete: Str::new(),
                    choices: Vec::new(),
                },
            );
            heme_cli::arg(
                v0,
                v2,
                Str::lit("path"),
                <Str as heme_cli::Value>::kind(),
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Positional {
                        value_name: Str::lit("PATH"),
                        default: None,
                    },
                    help: Str::lit("Path to delete"),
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
                    choices: <Str as heme_cli::Value>::choices(),
                },
            );
            heme_cli::arg(
                v0,
                v2,
                Str::lit("file"),
                heme_cli::Kind::Maybe,
                heme_cli::Attrs {
                    role: heme_cli::ArgRole::Positional {
                        value_name: Str::lit("FILE"),
                        default: None,
                    },
                    help: Str::lit("Read FILE, or stdin when omitted or -"),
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
                        raw_bytes: true,
                        raw_pair_value: false,
                    },
                    section: Str::new(),
                    hidden: false,
                    short_help: true,
                    complete: Str::new(),
                    choices: Vec::new(),
                },
            );
        }
    }
}

// Defined in apps/btoml/main.blood:127 as
//     @derive(cli.Command)
//     priv struct Cli {
//         priv global: GlobalOpts,
//         priv cmd: SubCmd,
//     }
impl heme_cli::Command for Cli {
    fn decode(v0: &heme_cli::Matches, v1: heme_cli::CmdId) -> Result<Cli, heme_cli::Usage> {
        let v2: GlobalOpts = <GlobalOpts as heme_cli::Command>::decode(v0, v1)?;
        let v3: SubCmd = <SubCmd as heme_cli::Command>::decode(v0, v1)?;
        let v4: Cli = Cli {
            global: v2,
            cmd: v3,
        };
        Ok(v4)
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
        buf_reserve(&mut v0.args, 1);
        <GlobalOpts as heme_cli::Command>::spec(v0, v1);
        <SubCmd as heme_cli::Command>::spec(v0, v1);
    }
}
