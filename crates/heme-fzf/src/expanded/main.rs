//! `apps/bfzf/expanded/main.blood`.
use crate::*;

// Defined in apps/bfzf/main.blood:59 as
//     @derive(cli.Command)
//     priv struct Cli {
//         @cli.Command(short: "f", last_wins: true, prescan: true, value_name: "Q", help: "the query (default: the first free argument)") query: Option<str>,
//         @cli.Command(last_wins: true, prescan: true, value_name: "Q", help: "alias for --query") filter: Option<str>,
//         @cli.Command(last_wins: true, value_name: "N", help: "print at most N matches (default: every match)") limit: Option<u64>,
//         @cli.Command(short: "j", last_wins: true, value_name: "N", help: "maximum scoring workers for large inputs") threads: Option<u64>,
//         @cli.Command(short: "i", help: "compare without case") ignore_case: bool,
//         @cli.Command(help: "compare with case (also +i)") case_sensitive: bool,
//         @cli.Command(help: "every plain term is a substring, not fuzzy (' flips one back)") exact: bool,
//         @cli.Command(help: "keep input order instead of best first") no_sort: bool,
//         @cli.Command(help: "prefix each line with its score and a tab") score: bool,
//         @cli.Command(help: "paint the matched bytes") highlight: bool,
//         @cli.Command(last_wins: true, default: "never", value_name: "WHEN", help: "paint the matched bytes (always or never)") color: str,
//         @cli.Command(help: "candidates are NUL separated") read0: bool,
//         @cli.Command(help: "terminate each match with NUL") print0: bool,
//         @cli.Command(positional: true, value_name: "ARG", help: "optional QUERY followed by optional FILE") pos: Vec<cli.RawOperand>,
//     }
impl heme_cli::Command for Cli {
    fn decode(v0: &heme_cli::Matches, v1: heme_cli::CmdId) -> Result<Cli, heme_cli::Usage> {
        let v2: Option<Str> = <Option<Str> as heme_cli::Value>::read(heme_cli::texts(
            v0, v1, "query",
        ))
        .map_err(|v2| heme_cli::invalid(v0, v1, "query", &v2.text, &v2.expected, &v2.detail))?;
        let v3: Option<Str> = <Option<Str> as heme_cli::Value>::read(heme_cli::texts(
            v0, v1, "filter",
        ))
        .map_err(|v3| heme_cli::invalid(v0, v1, "filter", &v3.text, &v3.expected, &v3.detail))?;
        let v4: Option<u64> = <Option<u64> as heme_cli::Value>::read(heme_cli::texts(
            v0, v1, "limit",
        ))
        .map_err(|v4| heme_cli::invalid(v0, v1, "limit", &v4.text, &v4.expected, &v4.detail))?;
        let v5: Option<u64> = <Option<u64> as heme_cli::Value>::read(heme_cli::texts(
            v0, v1, "threads",
        ))
        .map_err(|v5| heme_cli::invalid(v0, v1, "threads", &v5.text, &v5.expected, &v5.detail))?;
        let v6: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "ignore_case"))
            .map_err(|v6| {
                heme_cli::invalid(v0, v1, "ignore_case", &v6.text, &v6.expected, &v6.detail)
            })?;
        let v7: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "case_sensitive"))
            .map_err(|v7| {
            heme_cli::invalid(v0, v1, "case_sensitive", &v7.text, &v7.expected, &v7.detail)
        })?;
        let v8: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "exact"))
            .map_err(|v8| heme_cli::invalid(v0, v1, "exact", &v8.text, &v8.expected, &v8.detail))?;
        let v9: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "no_sort"))
            .map_err(|v9| {
                heme_cli::invalid(v0, v1, "no_sort", &v9.text, &v9.expected, &v9.detail)
            })?;
        let v10: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "score")).map_err(|v10| {
                heme_cli::invalid(v0, v1, "score", &v10.text, &v10.expected, &v10.detail)
            })?;
        let v11: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "highlight"))
            .map_err(|v11| {
                heme_cli::invalid(v0, v1, "highlight", &v11.text, &v11.expected, &v11.detail)
            })?;
        let v12: Str = heme_cli::last(&heme_cli::texts(v0, v1, "color"));
        let v13: bool =
            <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "read0")).map_err(|v13| {
                heme_cli::invalid(v0, v1, "read0", &v13.text, &v13.expected, &v13.detail)
            })?;
        let v14: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "print0"))
            .map_err(|v14| {
                heme_cli::invalid(v0, v1, "print0", &v14.text, &v14.expected, &v14.detail)
            })?;
        let v15: Vec<heme_cli::RawOperand> = heme_cli::raw_operands(v0, v1, "pos");
        let v16: Cli = Cli {
            query: v2,
            filter: v3,
            limit: v4,
            threads: v5,
            ignore_case: v6,
            case_sensitive: v7,
            exact: v8,
            no_sort: v9,
            score: v10,
            highlight: v11,
            color: v12,
            read0: v13,
            print0: v14,
            pos: v15,
        };
        Ok(v16)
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
        buf_reserve(&mut v0.args, 14);
        heme_cli::arg(
            v0,
            v1,
            Str::lit("query"),
            <Option<Str> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::lit("f"),
                    long: Str::lit("query"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::lit("Q"),
                    default: None,
                },
                help: Str::lit("the query (default: the first free argument)"),
                opts: heme_cli::ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: true,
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
            Str::lit("filter"),
            <Option<Str> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("filter"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::lit("Q"),
                    default: None,
                },
                help: Str::lit("alias for --query"),
                opts: heme_cli::ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: true,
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
            Str::lit("limit"),
            <Option<u64> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("limit"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::lit("N"),
                    default: None,
                },
                help: Str::lit("print at most N matches (default: every match)"),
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
                choices: <Option<u64> as heme_cli::Value>::choices(),
            },
        );
        heme_cli::arg(
            v0,
            v1,
            Str::lit("threads"),
            <Option<u64> as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::lit("j"),
                    long: Str::lit("threads"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::lit("N"),
                    default: None,
                },
                help: Str::lit("maximum scoring workers for large inputs"),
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
                choices: <Option<u64> as heme_cli::Value>::choices(),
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
                help: Str::lit("compare without case"),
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
            Str::lit("case_sensitive"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("case-sensitive"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("compare with case (also +i)"),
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
            Str::lit("exact"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("exact"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("every plain term is a substring, not fuzzy (' flips one back)"),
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
            Str::lit("no_sort"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("no-sort"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("keep input order instead of best first"),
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
            Str::lit("score"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("score"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("prefix each line with its score and a tab"),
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
            Str::lit("highlight"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("highlight"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("paint the matched bytes"),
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
            <Str as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("color"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::lit("WHEN"),
                    default: Some(Str::lit("never")),
                },
                help: Str::lit("paint the matched bytes (always or never)"),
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
            v1,
            Str::lit("read0"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("read0"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("candidates are NUL separated"),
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
            Str::lit("print0"),
            <bool as heme_cli::Value>::kind(),
            heme_cli::Attrs {
                role: heme_cli::ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("print0"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("terminate each match with NUL"),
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
                    value_name: Str::lit("ARG"),
                    default: None,
                },
                help: Str::lit("optional QUERY followed by optional FILE"),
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
