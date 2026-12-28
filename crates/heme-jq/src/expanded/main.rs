//! `apps/bjq/expanded/main.blood`.
use crate::*;

// Defined in apps/bjq/main.blood:53 as
//     @derive(cli.Command)
//     priv struct RawCli {
//         @cli.Command(short: "c") priv compact_output: bool,
//         /// Accepted for jq CLI parity; no-op because bjq always writes raw bytes without CRLF translation.
//         @cli.Command(short: "b") priv binary: bool,
//         @cli.Command(short: "r") priv raw_output: bool,
//         @cli.Command(short: "j") priv join_output: bool,
//         @cli.Command(short: "S") priv sort_keys: bool,
//         @cli.Command(short: "s") priv slurp: bool,
//         @cli.Command(short: "n") priv null_input: bool,
//         @cli.Command(short: "e") priv exit_status: bool,
//         @cli.Command(short: "R", long: "raw-input") priv raw_input: bool,
//         @cli.Command(long: "raw-output0") priv raw_output0: bool,
//         @cli.Command(long: "seq") priv seq: bool,
//         @cli.Command(long: "stream") priv stream: bool,
//         @cli.Command(long: "stream-errors") priv stream_errors: bool,
//         @cli.Command(short: "a") priv ascii_output: bool,
//         @cli.Command(short: "C") priv color_output: bool,
//         @cli.Command(short: "M", long: "monochrome-output") priv monochrome_output: bool,
//         @cli.Command(long: "unbuffered") priv unbuffered: bool,
//         @cli.Command(long: "indent", allow_hyphen_values: true) priv indent: Vec<str>,
//         @cli.Command(long: "tab") priv tab: bool,
//         @cli.Command(short: "f", allow_hyphen_values: true) priv from_file: Vec<std.path.OsPath>,
//         @cli.Command(long: "arg", allow_hyphen_values: true) priv arg_bind: Vec<(str, str)>,
//         @cli.Command(long: "argjson", allow_hyphen_values: true) priv argjson_bind: Vec<(str, str)>,
//         @cli.Command(long: "slurpfile", allow_hyphen_values: true) priv slurpfile_bind: Vec<(str, std.path.OsPath)>,
//         @cli.Command(long: "rawfile", allow_hyphen_values: true) priv rawfile_bind: Vec<(str, std.path.OsPath)>,
//         @cli.Command(long: "args") priv args_flag: bool,
//         @cli.Command(long: "jsonargs") priv jsonargs_flag: bool,
//         @cli.Command(short: "L", allow_hyphen_values: true) priv library_path: Vec<std.path.OsPath>,
//         @cli.Command(long: "build-configuration") priv build_configuration: bool,
//         @cli.Command(short: "h") priv help: bool,
//         @cli.Command(short: "V") priv version: bool,
//         @cli.Command(positional: true, allow_non_letter_hyphens: true) priv pos: Vec<cli.RawOperand>,
//     }
impl heme_cli::Command for RawCli {
    fn decode(v0: &heme_cli::Matches, v1: heme_cli::CmdId) -> Result<RawCli, heme_cli::Usage> {
        let v2: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "compact_output"))
            .map_err(|v2| {
            heme_cli::invalid(v0, v1, "compact_output", &v2.text, &v2.expected, &v2.detail)
        })?;
        let v3: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "binary")).map_err(|v3| {
                heme_cli::invalid(v0, v1, "binary", &v3.text, &v3.expected, &v3.detail)
            })?;
        let v4: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "raw_output"))
            .map_err(|v4| {
                heme_cli::invalid(v0, v1, "raw_output", &v4.text, &v4.expected, &v4.detail)
            })?;
        let v5: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "join_output"))
            .map_err(|v5| {
                heme_cli::invalid(v0, v1, "join_output", &v5.text, &v5.expected, &v5.detail)
            })?;
        let v6: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "sort_keys"))
            .map_err(|v6| {
                heme_cli::invalid(v0, v1, "sort_keys", &v6.text, &v6.expected, &v6.detail)
            })?;
        let v7: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "slurp"))
            .map_err(|v7| heme_cli::invalid(v0, v1, "slurp", &v7.text, &v7.expected, &v7.detail))?;
        let v8: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "null_input"))
            .map_err(|v8| {
                heme_cli::invalid(v0, v1, "null_input", &v8.text, &v8.expected, &v8.detail)
            })?;
        let v9: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "exit_status"))
            .map_err(|v9| {
                heme_cli::invalid(v0, v1, "exit_status", &v9.text, &v9.expected, &v9.detail)
            })?;
        let v10: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "raw_input"))
            .map_err(|v10| {
                heme_cli::invalid(v0, v1, "raw_input", &v10.text, &v10.expected, &v10.detail)
            })?;
        let v11: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "raw_output0"))
            .map_err(|v11| {
                heme_cli::invalid(v0, v1, "raw_output0", &v11.text, &v11.expected, &v11.detail)
            })?;
        let v12: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "seq")).map_err(|v12| {
                heme_cli::invalid(v0, v1, "seq", &v12.text, &v12.expected, &v12.detail)
            })?;
        let v13: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "stream"))
            .map_err(|v13| {
                heme_cli::invalid(v0, v1, "stream", &v13.text, &v13.expected, &v13.detail)
            })?;
        let v14: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "stream_errors"))
            .map_err(|v14| {
            heme_cli::invalid(
                v0,
                v1,
                "stream_errors",
                &v14.text,
                &v14.expected,
                &v14.detail,
            )
        })?;
        let v15: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "ascii_output"))
            .map_err(|v15| {
                heme_cli::invalid(
                    v0,
                    v1,
                    "ascii_output",
                    &v15.text,
                    &v15.expected,
                    &v15.detail,
                )
            })?;
        let v16: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "color_output"))
            .map_err(|v16| {
                heme_cli::invalid(
                    v0,
                    v1,
                    "color_output",
                    &v16.text,
                    &v16.expected,
                    &v16.detail,
                )
            })?;
        let v17: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "monochrome_output")).map_err(
                |v17| {
                    heme_cli::invalid(
                        v0,
                        v1,
                        "monochrome_output",
                        &v17.text,
                        &v17.expected,
                        &v17.detail,
                    )
                },
            )?;
        let v18: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "unbuffered"))
            .map_err(|v18| {
                heme_cli::invalid(v0, v1, "unbuffered", &v18.text, &v18.expected, &v18.detail)
            })?;
        let v19: Vec<Str> = <Vec<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v1, "indent"))
            .map_err(|v19| {
                heme_cli::invalid(v0, v1, "indent", &v19.text, &v19.expected, &v19.detail)
            })?;
        let v20: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "tab")).map_err(|v20| {
                heme_cli::invalid(v0, v1, "tab", &v20.text, &v20.expected, &v20.detail)
            })?;
        let v21: Vec<OsPath> = heme_cli::os_paths(v0, v1, "from_file");
        let v22: Vec<(Str, Str)> = heme_cli::pairs(v0, v1, "arg_bind");
        let v23: Vec<(Str, Str)> = heme_cli::pairs(v0, v1, "argjson_bind");
        let v24: Vec<(Str, OsPath)> = heme_cli::os_path_pairs(v0, v1, "slurpfile_bind");
        let v25: Vec<(Str, OsPath)> = heme_cli::os_path_pairs(v0, v1, "rawfile_bind");
        let v26: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "args_flag"))
            .map_err(|v26| {
                heme_cli::invalid(v0, v1, "args_flag", &v26.text, &v26.expected, &v26.detail)
            })?;
        let v27: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "jsonargs_flag"))
            .map_err(|v27| {
            heme_cli::invalid(
                v0,
                v1,
                "jsonargs_flag",
                &v27.text,
                &v27.expected,
                &v27.detail,
            )
        })?;
        let v28: Vec<OsPath> = heme_cli::os_paths(v0, v1, "library_path");
        let v29: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "build_configuration"))
                .map_err(|v29| {
                    heme_cli::invalid(
                        v0,
                        v1,
                        "build_configuration",
                        &v29.text,
                        &v29.expected,
                        &v29.detail,
                    )
                })?;
        let v30: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "help")).map_err(|v30| {
                heme_cli::invalid(v0, v1, "help", &v30.text, &v30.expected, &v30.detail)
            })?;
        let v31: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "version"))
            .map_err(|v31| {
                heme_cli::invalid(v0, v1, "version", &v31.text, &v31.expected, &v31.detail)
            })?;
        let v32: Vec<heme_cli::RawOperand> = heme_cli::raw_operands(v0, v1, "pos");
        let v33: RawCli = RawCli {
            compact_output: v2,
            binary: v3,
            raw_output: v4,
            join_output: v5,
            sort_keys: v6,
            slurp: v7,
            null_input: v8,
            exit_status: v9,
            raw_input: v10,
            raw_output0: v11,
            seq: v12,
            stream: v13,
            stream_errors: v14,
            ascii_output: v15,
            color_output: v16,
            monochrome_output: v17,
            unbuffered: v18,
            indent: v19,
            tab: v20,
            from_file: v21,
            arg_bind: v22,
            argjson_bind: v23,
            slurpfile_bind: v24,
            rawfile_bind: v25,
            args_flag: v26,
            jsonargs_flag: v27,
            library_path: v28,
            build_configuration: v29,
            help: v30,
            version: v31,
            pos: v32,
        };
        Ok(v33)
    }
    fn header() -> heme_cli::Header {
        heme_cli::Header {
            name: Str::lit("raw-cli"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut heme_cli::Spec, v1: heme_cli::CmdId) {
        buf_reserve(&mut v0.args, 31);
        heme_cli::arg(
            v0,
            v1,
            Str::lit("compact_output"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("c"),
                    long: Str::lit("compact-output"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("binary"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("b"),
                    long: Str::lit("binary"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit(
                    "Accepted for jq CLI parity; no-op because hjq always writes raw bytes without CRLF translation.",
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
            v1,
            Str::lit("raw_output"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("r"),
                    long: Str::lit("raw-output"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("join_output"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("j"),
                    long: Str::lit("join-output"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("sort_keys"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("S"),
                    long: Str::lit("sort-keys"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("slurp"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("s"),
                    long: Str::lit("slurp"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("null_input"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("n"),
                    long: Str::lit("null-input"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("exit_status"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("e"),
                    long: Str::lit("exit-status"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("raw_input"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("R"),
                    long: Str::lit("raw-input"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("raw_output0"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("raw-output0"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("seq"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("seq"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("stream"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("stream"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("stream_errors"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("stream-errors"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("ascii_output"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("a"),
                    long: Str::lit("ascii-output"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("color_output"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("C"),
                    long: Str::lit("color-output"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("monochrome_output"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("M"),
                    long: Str::lit("monochrome-output"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("unbuffered"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("unbuffered"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("indent"),
            <Vec<Str> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("indent"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: heme_cli::ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: true,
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
            Str::lit("tab"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("tab"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("from_file"),
            heme_cli::Kind::Many,
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::lit("f"),
                    long: Str::lit("from-file"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: heme_cli::ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: true,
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
            v1,
            Str::lit("arg_bind"),
            heme_cli::Kind::Many,
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("arg"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 2,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: heme_cli::ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: true,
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
        heme_cli::arg(
            v0,
            v1,
            Str::lit("argjson_bind"),
            heme_cli::Kind::Many,
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("argjson"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 2,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: heme_cli::ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: true,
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
        heme_cli::arg(
            v0,
            v1,
            Str::lit("slurpfile_bind"),
            heme_cli::Kind::Many,
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("slurpfile"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 2,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: heme_cli::ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: true,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: true,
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
            v1,
            Str::lit("rawfile_bind"),
            heme_cli::Kind::Many,
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("rawfile"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 2,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: heme_cli::ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: true,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: true,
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
            v1,
            Str::lit("args_flag"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("args"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("jsonargs_flag"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("jsonargs"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("library_path"),
            heme_cli::Kind::Many,
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::lit("L"),
                    long: Str::lit("library-path"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: heme_cli::ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: true,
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
            v1,
            Str::lit("build_configuration"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("build-configuration"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("help"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("h"),
                    long: Str::lit("help"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("version"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("V"),
                    long: Str::lit("version"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <bool as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("pos"),
            heme_cli::Kind::Many,
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: heme_cli::ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: true,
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
