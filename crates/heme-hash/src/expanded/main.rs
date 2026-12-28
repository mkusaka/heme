//! `apps/bhash/expanded/main.blood`.
use crate::*;

// Defined in apps/bhash/main.blood:57 as
//     @derive(cli.Command)
//     priv struct Cli {
//         @cli.Command(short: "a") algorithm: Vec<str>,
//         blake3: bool,
//         sha256: bool,
//         @cli.Command(short: "c") check: bool,
//         tag: bool,
//         @cli.Command(short: "q") quiet: bool,
//     }
impl heme_cli::Command for Cli {
    fn decode(v0: &heme_cli::Matches, v1: heme_cli::CmdId) -> Result<Cli, heme_cli::Usage> {
        let v2: Vec<Str> =
            <Vec<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v1, "algorithm")).map_err(
                |v2| heme_cli::invalid(v0, v1, "algorithm", &v2.text, &v2.expected, &v2.detail),
            )?;
        let v3: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "blake3")).map_err(|v3| {
                heme_cli::invalid(v0, v1, "blake3", &v3.text, &v3.expected, &v3.detail)
            })?;
        let v4: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "sha256")).map_err(|v4| {
                heme_cli::invalid(v0, v1, "sha256", &v4.text, &v4.expected, &v4.detail)
            })?;
        let v5: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "check"))
            .map_err(|v5| heme_cli::invalid(v0, v1, "check", &v5.text, &v5.expected, &v5.detail))?;
        let v6: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "tag"))
            .map_err(|v6| heme_cli::invalid(v0, v1, "tag", &v6.text, &v6.expected, &v6.detail))?;
        let v7: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "quiet"))
            .map_err(|v7| heme_cli::invalid(v0, v1, "quiet", &v7.text, &v7.expected, &v7.detail))?;
        let v8: Cli = Cli {
            algorithm: v2,
            blake3: v3,
            sha256: v4,
            check: v5,
            tag: v6,
            quiet: v7,
        };
        Ok(v8)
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
        buf_reserve(&mut v0.args, 6);
        heme_cli::arg(
            v0,
            v1,
            Str::lit("algorithm"),
            <Vec<Str> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::lit("a"),
                    long: Str::lit("algorithm"),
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
            Str::lit("blake3"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("blake3"),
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
            Str::lit("sha256"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("sha256"),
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
            Str::lit("check"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("c"),
                    long: Str::lit("check"),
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
            Str::lit("tag"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("tag"),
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
            Str::lit("quiet"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::lit("q"),
                    long: Str::lit("quiet"),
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
