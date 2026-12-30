//! `std/cli/expanded/hits_tests.blood`.
#[allow(unused_imports)]
use crate::tests_hits::*;
use crate::*;

// Defined in std/cli/hits_tests.blood:141 as
//     @derive(cli.Command)
//     priv struct EnvFlagCli {
//         @cli.Command(env: "APP_TOKEN")
//         priv token: Option<str>,
//         @cli.Command(negatable: true, require: "token", env: "APP_PUSH")
//         priv push: bool,
//         @cli.Command(negatable: true, require: "token", env: "APP_SIGN")
//         priv sign: cli.Toggle,
//     }
impl Command for EnvFlagCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<EnvFlagCli, Usage> {
        let v2: Option<Str> = <Option<Str> as Value>::read(texts(v0, v1, "token"))
            .map_err(|v2| invalid(v0, v1, "token", &v2.text, &v2.expected, &v2.detail))?;
        let v3: bool = <bool as Value>::read(texts(v0, v1, "push"))
            .map_err(|v3| invalid(v0, v1, "push", &v3.text, &v3.expected, &v3.detail))?;
        let v4: Toggle = <Toggle as Value>::read(texts(v0, v1, "sign"))
            .map_err(|v4| invalid(v0, v1, "sign", &v4.text, &v4.expected, &v4.detail))?;
        let v5: EnvFlagCli = EnvFlagCli {
            token: v2,
            push: v3,
            sign: v4,
        };
        Ok(v5)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("env-flag-cli"),
            about: Str::lit(
                "Derived command for checking malformed boolean `env:` values reach typed decoding.",
            ),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 3);
        arg(
            v0,
            v1,
            Str::lit("token"),
            <Option<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("token"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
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
                    env: Str::lit("APP_TOKEN"),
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
        arg(
            v0,
            v1,
            Str::lit("push"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("push"),
                    aliases: Vec::new(),
                    negatable: true,
                    default: None,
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
                    require: vec![Str::lit("token")],
                    conflicts: Vec::new(),
                    env: Str::lit("APP_PUSH"),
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
            Str::lit("sign"),
            <Toggle as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("sign"),
                    aliases: Vec::new(),
                    negatable: true,
                    default: None,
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
                    require: vec![Str::lit("token")],
                    conflicts: Vec::new(),
                    env: Str::lit("APP_SIGN"),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <Toggle as Value>::choices(),
            },
        );
    }
}
