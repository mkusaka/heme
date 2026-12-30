//! `std/cli/expanded/parse_tests.blood`.
#[allow(unused_imports)]
use crate::tests_parse::*;
use crate::*;

// Defined in std/cli/parse_tests.blood:1221 as
//     @derive(cli.Command)
//     priv struct AboutLineProbe {
//         @cli.Command(short: "n", default: "1", help: "How many")
//         count: u64,
//     }
impl Command for AboutLineProbe {
    fn decode(v0: &Matches, v1: CmdId) -> Result<AboutLineProbe, Usage> {
        let v2: u64 = <u64 as Value>::read(texts(v0, v1, "count"))
            .map_err(|v2| invalid(v0, v1, "count", &v2.text, &v2.expected, &v2.detail))?;
        let v3: AboutLineProbe = AboutLineProbe { count: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("about-line-probe"),
            about: Str::lit("About first line"),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 1);
        arg(
            v0,
            v1,
            Str::lit("count"),
            <u64 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("n"),
                    long: Str::lit("count"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("1")),
                },
                help: Str::lit("How many"),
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
                choices: <u64 as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/parse_tests.blood:1227 as
//     @derive(cli.Command)
//     priv struct Fallback {
//         @cli.Command(short: "v", help: "Verbose")
//         verbose: bool,
//     }
impl Command for Fallback {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Fallback, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "verbose"))
            .map_err(|v2| invalid(v0, v1, "verbose", &v2.text, &v2.expected, &v2.detail))?;
        let v3: Fallback = Fallback { verbose: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("fallback"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 1);
        arg(
            v0,
            v1,
            Str::lit("verbose"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("v"),
                    long: Str::lit("verbose"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Verbose"),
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
