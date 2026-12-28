//! `apps/blood-loc/expanded/main.blood`.
use crate::*;

// Defined in apps/blood-loc/main.blood:21 as
//     @derive(cli.Command)
//     priv struct Cli {
//         @cli.Command(short: "j", last_wins: true, default: "0", value_name: "N", help: "workers (0 = auto, 1 = serial, max 32)") threads: u64,
//         @cli.Command(short: "H", help: "include hidden files and directories") hidden: bool,
//         @cli.Command(help: "do not read .gitignore, .ignore, .rgignore or global ignore") no_ignore: bool,
//         @cli.Command(short: "e", value_name: "GLOB", help: "skip entries matching GLOB (repeatable)") exclude: Vec<str>,
//         @cli.Command(short: "t", long: "type", value_name: "LANG", help: "count only matching languages or extensions (repeatable, comma-separated)") types: Vec<str>,
//         @cli.Command(last_wins: true, value_name: "KEY", help: "files|lines|code|comments|blanks|bytes|name (default: code)") sort: Option<str>,
//         @cli.Command(help: "show per-file breakdown under each language") files: bool,
//         @cli.Command(help: "emit compact deterministic JSON") json: bool,
//         @cli.Command(help: "tight table without divider rules") compact: bool,
//         @cli.Command(positional: true, value_name: "PATH", help: "paths to count (default: .)") paths: Vec<cli.RawOperand>,
//     }
impl heme_cli::Command for Cli {
    fn decode(v0: &heme_cli::Matches, v1: heme_cli::CmdId) -> Result<Cli, heme_cli::Usage> {
        let v2: u64 =
            <u64 as heme_cli::Value>::read(heme_cli::texts(v0, v1, "threads")).map_err(|v2| {
                heme_cli::invalid(v0, v1, "threads", &v2.text, &v2.expected, &v2.detail)
            })?;
        let v3: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "hidden")).map_err(|v3| {
                heme_cli::invalid(v0, v1, "hidden", &v3.text, &v3.expected, &v3.detail)
            })?;
        let v4: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "no_ignore"))
            .map_err(|v4| {
                heme_cli::invalid(v0, v1, "no_ignore", &v4.text, &v4.expected, &v4.detail)
            })?;
        let v5: Vec<Str> = <Vec<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v1, "exclude"))
            .map_err(|v5| {
                heme_cli::invalid(v0, v1, "exclude", &v5.text, &v5.expected, &v5.detail)
            })?;
        let v6: Vec<Str> = <Vec<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v1, "types"))
            .map_err(|v6| heme_cli::invalid(v0, v1, "types", &v6.text, &v6.expected, &v6.detail))?;
        let v7: Option<Str> = <Option<Str> as heme_cli::Value>::read(heme_cli::texts(
            v0, v1, "sort",
        ))
        .map_err(|v7| heme_cli::invalid(v0, v1, "sort", &v7.text, &v7.expected, &v7.detail))?;
        let v8: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "files"))
            .map_err(|v8| heme_cli::invalid(v0, v1, "files", &v8.text, &v8.expected, &v8.detail))?;
        let v9: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "json"))
            .map_err(|v9| heme_cli::invalid(v0, v1, "json", &v9.text, &v9.expected, &v9.detail))?;
        let v10: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "compact"))
            .map_err(|v10| {
                heme_cli::invalid(v0, v1, "compact", &v10.text, &v10.expected, &v10.detail)
            })?;
        let v11: Vec<heme_cli::RawOperand> = heme_cli::raw_operands(v0, v1, "paths");
        let v12: Cli = Cli {
            threads: v2,
            hidden: v3,
            no_ignore: v4,
            exclude: v5,
            types: v6,
            sort: v7,
            files: v8,
            json: v9,
            compact: v10,
            paths: v11,
        };
        Ok(v12)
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
        buf_reserve(&mut v0.args, 10);
        heme_cli::arg(
            v0,
            v1,
            Str::lit("threads"),
            <u64 as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::lit("j"),
                    long: Str::lit("threads"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::lit("N"),
                    default: Some(Str::lit("0")),
                },
                help: Str::lit("workers (0 = auto, 1 = serial, max 32)"),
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
            v1,
            Str::lit("hidden"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("H"),
                    long: Str::lit("hidden"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("include hidden files and directories"),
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
            Str::lit("no_ignore"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("no-ignore"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("do not read .gitignore, .ignore, .rgignore or global ignore"),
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
            Str::lit("exclude"),
            <Vec<Str> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::lit("e"),
                    long: Str::lit("exclude"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("GLOB"),
                    default: None,
                },
                help: Str::lit("skip entries matching GLOB (repeatable)"),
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
            Str::lit("types"),
            <Vec<Str> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::lit("t"),
                    long: Str::lit("type"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("LANG"),
                    default: None,
                },
                help: Str::lit(
                    "count only matching languages or extensions (repeatable, comma-separated)",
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
            v1,
            Str::lit("sort"),
            <Option<Str> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("sort"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::lit("KEY"),
                    default: None,
                },
                help: Str::lit("files|lines|code|comments|blanks|bytes|name (default: code)"),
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
            v1,
            Str::lit("files"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("files"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("show per-file breakdown under each language"),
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
            Str::lit("json"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("json"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("emit compact deterministic JSON"),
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
            Str::lit("compact"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("compact"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("tight table without divider rules"),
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
            Str::lit("paths"),
            heme_cli::Kind::Many,
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Positional {
                    value_name: Str::lit("PATH"),
                    default: None,
                },
                help: Str::lit("paths to count (default: .)"),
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
