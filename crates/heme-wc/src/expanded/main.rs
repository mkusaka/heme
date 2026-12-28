//! `apps/bwc/expanded/main.blood`.
use crate::*;

// Defined in apps/bwc/main.blood:45 as
//     @derive(cli.Command, Copy)
//     priv struct Cli {
//         @cli.Command(short: "l") priv lines: bool,
//         @cli.Command(short: "w") priv words: bool,
//         @cli.Command(short: "c") priv bytes: bool,
//         @cli.Command(short: "m") priv chars: bool,
//         @cli.Command(short: "L") priv max_line_length: bool,
//     }
impl heme_cli::Command for Cli {
    fn decode(v0: &heme_cli::Matches, v1: heme_cli::CmdId) -> Result<Cli, heme_cli::Usage> {
        let v2: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "lines"))
            .map_err(|v2| heme_cli::invalid(v0, v1, "lines", &v2.text, &v2.expected, &v2.detail))?;
        let v3: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "words"))
            .map_err(|v3| heme_cli::invalid(v0, v1, "words", &v3.text, &v3.expected, &v3.detail))?;
        let v4: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "bytes"))
            .map_err(|v4| heme_cli::invalid(v0, v1, "bytes", &v4.text, &v4.expected, &v4.detail))?;
        let v5: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "chars"))
            .map_err(|v5| heme_cli::invalid(v0, v1, "chars", &v5.text, &v5.expected, &v5.detail))?;
        let v6: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "max_line_length"))
            .map_err(|v6| {
                heme_cli::invalid(
                    v0,
                    v1,
                    "max_line_length",
                    &v6.text,
                    &v6.expected,
                    &v6.detail,
                )
            })?;
        let v7: Cli = Cli {
            lines: v2,
            words: v3,
            bytes: v4,
            chars: v5,
            max_line_length: v6,
        };
        Ok(v7)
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
        buf_reserve(&mut v0.args, 5);
        heme_cli::arg(
            v0,
            v1,
            Str::lit("lines"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("l"),
                    long: Str::lit("lines"),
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
            Str::lit("words"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("w"),
                    long: Str::lit("words"),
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
            Str::lit("bytes"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("c"),
                    long: Str::lit("bytes"),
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
            Str::lit("chars"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("m"),
                    long: Str::lit("chars"),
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
            Str::lit("max_line_length"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("L"),
                    long: Str::lit("max-line-length"),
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
    }
}
