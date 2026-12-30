//! `std/cli/expanded/complete_tests.blood`.
#[allow(unused_imports)]
use crate::tests_bash::*;
#[allow(unused_imports)]
use crate::tests_complete::*;
#[allow(unused_imports)]
use crate::tests_fish::*;
use crate::*;

// Defined in std/cli/complete_tests.blood:1267 as
//     @derive(cli.Command, Copy)
//     @cli.Command(name: "app")
//     priv struct NegAliasCmd {
//         @cli.Command(alias: "details", negatable: true, default: "true")
//         priv breakdown: bool,
//     }
impl Command for NegAliasCmd {
    fn decode(v0: &Matches, v1: CmdId) -> Result<NegAliasCmd, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "breakdown"))
            .map_err(|v2| invalid(v0, v1, "breakdown", &v2.text, &v2.expected, &v2.detail))?;
        let v3: NegAliasCmd = NegAliasCmd { breakdown: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("app"),
            about: Str::lit(
                "Derived command for checking aligned negation completions, typo suggestions, and parsing.",
            ),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 1);
        arg(
            v0,
            v1,
            Str::lit("breakdown"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("breakdown"),
                    aliases: vec![Str::lit("details")],
                    negatable: true,
                    default: Some(Str::lit("true")),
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
                choices: <bool as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/complete_tests.blood:1526 as
//     @derive(cli.Command, std.Eq, std.Show)
//     @cli.Command(name: "app")
//     priv struct ExplicitNegCmd {
//         @cli.Command(short: "n", negate: "-N, --no-line-number", help: "Show line numbers.")
//         priv line_number: bool = false,
//         @cli.Command(negate: "--no-config", help: "Config path.")
//         priv config: Option<str> = .None,
//     }
impl Command for ExplicitNegCmd {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ExplicitNegCmd, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "line_number"))
            .map_err(|v2| invalid(v0, v1, "line_number", &v2.text, &v2.expected, &v2.detail))?;
        let mut v3: ExplicitNegCmd = ExplicitNegCmd {
            line_number: v2,
            config: None,
        };
        if !texts(v0, v1, "config").is_empty() {
            v3.config = <Option<Str> as Value>::read(texts(v0, v1, "config"))
                .map_err(|v4| invalid(v0, v1, "config", &v4.text, &v4.expected, &v4.detail))?;
        }
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("app"),
            about: Str::lit(
                "Derived command for checking explicit `negate:` completions on flags and options.",
            ),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        arg(
            v0,
            v1,
            Str::lit("line_number"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("n"),
                    long: Str::lit("line-number"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Show line numbers."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: vec![Str::lit("-N"), Str::lit("--no-line-number")],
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
                choices: <bool as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("config"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("config"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Config path."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: vec![Str::lit("--no-config")],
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
                choices: <Option<Str> as Value>::choices(),
            },
        );
    }
}
