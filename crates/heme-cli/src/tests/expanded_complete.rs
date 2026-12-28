//! `std/cli/expanded/complete_tests.blood`.
#[allow(unused_imports)]
use crate::tests_bash::*;
#[allow(unused_imports)]
use crate::tests_complete::*;
use crate::*;

// Defined in std/cli/complete_tests.blood:1167 as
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
