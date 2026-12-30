//! `std/cli/expanded/derive_tests.blood`.
#[allow(unused_imports)]
use crate::tests_derive::*;
use crate::*;

// Defined in std/cli/derive_tests.blood:27 as
//     @derive(std.Eq, std.Show, Value, Copy)
//     pub enum Encoding {
//         @Value(case_insensitive: true)
//         Auto,
//         @Value(case_insensitive: true)
//         Never,
//         @Value(name: "utf-8", alias: "utf8", case_insensitive: true)
//         Utf8,
//         @Value(name: "utf-16le", alias: "utf16le")
//         Utf16Le,
//         @Value(alias: "latin-1 iso-8859-1 l1")
//         Latin1,
//         @Value(hidden: true)
//         Internal,
//     }
impl ValueOfDeriveTests for Encoding {
    fn choices() -> Vec<Str> {
        vec![
            Str::lit("auto"),
            Str::lit("never"),
            Str::lit("utf-8"),
            Str::lit("utf-16le"),
            Str::lit("latin1"),
        ]
    }
    fn kind() -> Kind {
        Kind::One
    }
    fn parse(v0: &str) -> Result<Encoding, ValueError> {
        if v0.eq_ignore_ascii_case("auto") {
            Ok(Encoding::Auto)
        } else if v0.eq_ignore_ascii_case("never") {
            Ok(Encoding::Never)
        } else if v0.eq_ignore_ascii_case("utf-8") || v0.eq_ignore_ascii_case("utf8") {
            Ok(Encoding::Utf8)
        } else if v0 == "utf-16le" || v0 == "utf16le" {
            Ok(Encoding::Utf16Le)
        } else if v0 == "latin1" || v0 == "latin-1" || v0 == "iso-8859-1" || v0 == "l1" {
            Ok(Encoding::Latin1)
        } else if v0 == "internal" {
            Ok(Encoding::Internal)
        } else {
            Err(ValueError {
                text: rt::owned(&v0),
                expected: Str::lit("one of: auto, never, utf-8, utf-16le, latin1"),
                detail: Str::new(),
            })
        }
    }
    fn read(v0: Vec<Str>) -> Result<Encoding, ValueError> {
        let v1: Str = last(&v0);
        if v1.eq_ignore_ascii_case("auto") {
            Ok(Encoding::Auto)
        } else if v1.eq_ignore_ascii_case("never") {
            Ok(Encoding::Never)
        } else if v1.eq_ignore_ascii_case("utf-8") || v1.eq_ignore_ascii_case("utf8") {
            Ok(Encoding::Utf8)
        } else if v1 == "utf-16le" || v1 == "utf16le" {
            Ok(Encoding::Utf16Le)
        } else if v1 == "latin1" || v1 == "latin-1" || v1 == "iso-8859-1" || v1 == "l1" {
            Ok(Encoding::Latin1)
        } else if v1 == "internal" {
            Ok(Encoding::Internal)
        } else {
            Err(ValueError {
                text: v1.clone(),
                expected: Str::lit("one of: auto, never, utf-8, utf-16le, latin1"),
                detail: Str::new(),
            })
        }
    }
}

// Defined in std/cli/derive_tests.blood:222 as
//     @derive(cli.Command)
//     pub struct Defaults {
//         @cli.Command(short: "n", help: "How many to print.")
//         count: u64 = 3,
//         limit: u64 = 9,
//         @cli.Command(short: "v")
//         verbose: bool = false,
//         @cli.Command(help: "Tag to add")
//         tag: Option<str> = .None,
//     }
impl Command for Defaults {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Defaults, Usage> {
        let v2: u64 = <u64 as Value>::read(texts(v0, v1, "count"))
            .map_err(|v2| invalid(v0, v1, "count", &v2.text, &v2.expected, &v2.detail))?;
        let v3: u64 = <u64 as Value>::read(texts(v0, v1, "limit"))
            .map_err(|v3| invalid(v0, v1, "limit", &v3.text, &v3.expected, &v3.detail))?;
        let v4: bool = <bool as Value>::read(texts(v0, v1, "verbose"))
            .map_err(|v4| invalid(v0, v1, "verbose", &v4.text, &v4.expected, &v4.detail))?;
        let mut v5: Defaults = Defaults {
            count: v2,
            limit: v3,
            verbose: v4,
            tag: None,
        };
        if !texts(v0, v1, "tag").is_empty() {
            v5.tag = <Option<Str> as Value>::read(texts(v0, v1, "tag"))
                .map_err(|v6| invalid(v0, v1, "tag", &v6.text, &v6.expected, &v6.detail))?;
        }
        Ok(v5)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("defaults"),
            about: Str::lit(
                "A field's own initializer is its default, and its doc comment (or `help:`) is its help.",
            ),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 4);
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
                    default: Some(Str::lit("3")),
                },
                help: Str::lit("How many to print."),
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
        arg(
            v0,
            v1,
            Str::lit("limit"),
            <u64 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("limit"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("9")),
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
                choices: <u64 as Value>::choices(),
            },
        );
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
        arg(
            v0,
            v1,
            Str::lit("tag"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("tag"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Tag to add"),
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
                choices: <Option<Str> as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:246 as
//     @derive(cli.Command)
//     @cli.Command(name: "custom-tool", about: "Overridden about", version: "1.2.3", after_help: "Extra footer")
//     pub struct HeaderOverrideStruct {
//         @cli.Command(short: "v")
//         verbose: bool,
//     }
impl Command for HeaderOverrideStruct {
    fn decode(v0: &Matches, v1: CmdId) -> Result<HeaderOverrideStruct, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "verbose"))
            .map_err(|v2| invalid(v0, v1, "verbose", &v2.text, &v2.expected, &v2.detail))?;
        let v3: HeaderOverrideStruct = HeaderOverrideStruct { verbose: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("custom-tool"),
            about: Str::lit("Overridden about"),
            version: Str::lit("1.2.3"),
            after_help: Str::lit("Extra footer"),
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

// Defined in std/cli/derive_tests.blood:254 as
//     @derive(cli.Command)
//     @cli.Command(name: "custom-enum", about: "Enum about override", version: "4.5.6", after_help: "Enum footer")
//     pub enum HeaderOverrideEnum {
//         @cli.Command(help: "Run the subcommand")
//         Run,
//     }
impl Command for HeaderOverrideEnum {
    fn decode(v0: &Matches, v1: CmdId) -> Result<HeaderOverrideEnum, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        Ok(HeaderOverrideEnum::Run)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("custom-enum"),
            about: Str::lit("Enum about override"),
            version: Str::lit("4.5.6"),
            after_help: Str::lit("Enum footer"),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        {
            let v2: CmdId = sub(v0, v1, Str::lit("run"), Str::lit("Run the subcommand"));
        }
    }
}

// Defined in std/cli/derive_tests.blood:263 as
//     @derive(cli.Command)
//     pub struct HeaderFallbackStruct {
//         @cli.Command(short: "v")
//         verbose: bool,
//     }
impl Command for HeaderFallbackStruct {
    fn decode(v0: &Matches, v1: CmdId) -> Result<HeaderFallbackStruct, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "verbose"))
            .map_err(|v2| invalid(v0, v1, "verbose", &v2.text, &v2.expected, &v2.detail))?;
        let v3: HeaderFallbackStruct = HeaderFallbackStruct { verbose: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("header-fallback-struct"),
            about: Str::lit("Fallback struct documentation line."),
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

// Defined in std/cli/derive_tests.blood:271 as
//     @derive(cli.Command)
//     pub enum HeaderFallbackEnum {
//         @cli.Command(help: "Run the subcommand")
//         Run,
//     }
impl Command for HeaderFallbackEnum {
    fn decode(v0: &Matches, v1: CmdId) -> Result<HeaderFallbackEnum, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        Ok(HeaderFallbackEnum::Run)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("header-fallback-enum"),
            about: Str::lit("Fallback enum documentation line."),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        {
            let v2: CmdId = sub(v0, v1, Str::lit("run"), Str::lit("Run the subcommand"));
        }
    }
}

// Defined in std/cli/derive_tests.blood:278 as
//     @derive(cli.Command)
//     pub enum HeaderFallbackGroup {
//         @cli.Command(flag: true)
//         On,
//         @cli.Command(flag: true)
//         Off,
//     }
impl Command for HeaderFallbackGroup {
    fn decode(v0: &Matches, v1: CmdId) -> Result<HeaderFallbackGroup, Usage> {
        Err(refuse(Str::lit(
            "`HeaderFallbackGroup` is an option group: write a field of that type on the command it belongs to",
        )))
    }
    fn header() -> Header {
        Header {
            name: Str::lit("header-fallback-group"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {}
}

// Defined in std/cli/derive_tests.blood:287 as
//     @derive(cli.Command)
//     @cli.Command(version: "9.9.9")
//     pub struct HeaderVersionCli {
//         @cli.Command(short: "v")
//         verbose: bool,
//     }
impl Command for HeaderVersionCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<HeaderVersionCli, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "verbose"))
            .map_err(|v2| invalid(v0, v1, "verbose", &v2.text, &v2.expected, &v2.detail))?;
        let v3: HeaderVersionCli = HeaderVersionCli { verbose: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("header-version-cli"),
            about: Str::lit("Version header test."),
            version: Str::lit("9.9.9"),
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

// Defined in std/cli/derive_tests.blood:384 as
//     @derive(std.Eq, std.Show, cli.Command, Copy)
//     pub enum CaseMode {
//         @cli.Command(flag: true, short: "i", help: "Ignore case")
//         Insensitive,
//         @cli.Command(flag: true, short: "s", help: "Match case")
//         Sensitive,
//         @cli.Command(flag: true, short: "S", long: "smart", help: "Smart case")
//         Smart,
//     }
impl Command for CaseMode {
    fn decode(v0: &Matches, v1: CmdId) -> Result<CaseMode, Usage> {
        Err(refuse(Str::lit(
            "`CaseMode` is an option group: write a field of that type on the command it belongs to",
        )))
    }
    fn header() -> Header {
        Header {
            name: Str::lit("case-mode"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {}
}

// Defined in std/cli/derive_tests.blood:395 as
//     @derive(std.Eq, std.Show, cli.Command)
//     pub enum Engine {
//         @cli.Command(flag: true, short: "e", long: "engine", value_name: "RE", help: "Regex engine")
//         Regex { kind: str },
//         @cli.Command(flag: true, short: "f", help: "Literal")
//         Literal,
//     }
impl Command for Engine {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Engine, Usage> {
        Err(refuse(Str::lit(
            "`Engine` is an option group: write a field of that type on the command it belongs to",
        )))
    }
    fn header() -> Header {
        Header {
            name: Str::lit("engine"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {}
}

// Defined in std/cli/derive_tests.blood:404 as
//     @derive(cli.Command, Copy)
//     pub struct CaseCli {
//         mode: CaseMode = .Sensitive,
//     }
impl Command for CaseCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<CaseCli, Usage> {
        let mut v2: CaseCli = CaseCli {
            mode: CaseMode::Sensitive,
        };
        if last_of(
            v0,
            v1,
            &vec![
                Str::lit("mode.insensitive"),
                Str::lit("mode.sensitive"),
                Str::lit("mode.smart"),
            ],
        ) != None
        {
            v2.mode = {
                let v3: Str = match last_of(
                    v0,
                    v1,
                    &vec![
                        Str::lit("mode.insensitive"),
                        Str::lit("mode.sensitive"),
                        Str::lit("mode.smart"),
                    ],
                ) {
                    Some(v3) => v3,
                    None => Str::new(),
                };
                if v3 == "mode.insensitive" {
                    CaseMode::Insensitive
                } else if v3 == "mode.sensitive" {
                    CaseMode::Sensitive
                } else if v3 == "mode.smart" {
                    CaseMode::Smart
                } else {
                    CaseMode::Insensitive
                }
            };
        }
        Ok(v2)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("case-cli"),
            about: Str::lit(
                "The last arm hit wins, and an untouched group keeps its declared initializer.",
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
            Str::lit("mode.insensitive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("i"),
                    long: Str::lit("insensitive"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Ignore case"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("mode.sensitive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("s"),
                    long: Str::lit("sensitive"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Match case"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("mode.smart"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("S"),
                    long: Str::lit("smart"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Smart case"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:410 as
//     @derive(cli.Command, Copy)
//     pub struct OnlyCli {
//         mode: Option<CaseMode> = .None,
//     }
impl Command for OnlyCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<OnlyCli, Usage> {
        let mut v2: OnlyCli = OnlyCli { mode: None };
        if last_of(
            v0,
            v1,
            &vec![
                Str::lit("mode.insensitive"),
                Str::lit("mode.sensitive"),
                Str::lit("mode.smart"),
            ],
        ) != None
        {
            v2.mode = {
                let v3: Str = match last_of(
                    v0,
                    v1,
                    &vec![
                        Str::lit("mode.insensitive"),
                        Str::lit("mode.sensitive"),
                        Str::lit("mode.smart"),
                    ],
                ) {
                    Some(v3) => v3,
                    None => Str::new(),
                };
                if v3 == "mode.insensitive" {
                    Some(CaseMode::Insensitive)
                } else if v3 == "mode.sensitive" {
                    Some(CaseMode::Sensitive)
                } else if v3 == "mode.smart" {
                    Some(CaseMode::Smart)
                } else {
                    None
                }
            };
        }
        Ok(v2)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("only-cli"),
            about: Str::lit("An untouched `Option<T>` group is `.None`; a hit fills it."),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 3);
        arg(
            v0,
            v1,
            Str::lit("mode.insensitive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("i"),
                    long: Str::lit("insensitive"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Ignore case"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("mode.sensitive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("s"),
                    long: Str::lit("sensitive"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Match case"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("mode.smart"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("S"),
                    long: Str::lit("smart"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Smart case"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:416 as
//     @derive(cli.Command, Copy)
//     pub struct LinkCli {
//         @cli.Command(exclusive: true)
//         link: Option<CaseMode> = .None,
//     }
impl Command for LinkCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<LinkCli, Usage> {
        if 0 + count_hits(v0, v1, "link.insensitive")
            + count_hits(v0, v1, "link.sensitive")
            + count_hits(v0, v1, "link.smart")
            > 1
        {
            return Err(conflicts_of(
                v0,
                v1,
                vec![
                    Str::lit("link.insensitive"),
                    Str::lit("link.sensitive"),
                    Str::lit("link.smart"),
                ],
            ));
        }
        let mut v2: LinkCli = LinkCli { link: None };
        if last_of(
            v0,
            v1,
            &vec![
                Str::lit("link.insensitive"),
                Str::lit("link.sensitive"),
                Str::lit("link.smart"),
            ],
        ) != None
        {
            v2.link = {
                let v3: Str = match last_of(
                    v0,
                    v1,
                    &vec![
                        Str::lit("link.insensitive"),
                        Str::lit("link.sensitive"),
                        Str::lit("link.smart"),
                    ],
                ) {
                    Some(v3) => v3,
                    None => Str::new(),
                };
                if v3 == "link.insensitive" {
                    Some(CaseMode::Insensitive)
                } else if v3 == "link.sensitive" {
                    Some(CaseMode::Sensitive)
                } else if v3 == "link.smart" {
                    Some(CaseMode::Smart)
                } else {
                    None
                }
            };
        }
        Ok(v2)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("link-cli"),
            about: Str::lit("A second hit on an exclusive group is a conflict."),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 3);
        arg(
            v0,
            v1,
            Str::lit("link.insensitive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("i"),
                    long: Str::lit("insensitive"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Ignore case"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("link.sensitive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("s"),
                    long: Str::lit("sensitive"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Match case"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("link.smart"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("S"),
                    long: Str::lit("smart"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Smart case"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:422 as
//     @derive(cli.Command)
//     pub struct EngineCli {
//         @cli.Command(short: "q")
//         quiet: bool,
//         engine: Engine = .Literal,
//     }
impl Command for EngineCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<EngineCli, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "quiet"))
            .map_err(|v2| invalid(v0, v1, "quiet", &v2.text, &v2.expected, &v2.detail))?;
        let mut v3: EngineCli = EngineCli {
            quiet: v2,
            engine: Engine::Literal,
        };
        if last_of(
            v0,
            v1,
            &vec![Str::lit("engine.regex"), Str::lit("engine.literal")],
        ) != None
        {
            v3.engine = {
                let v4: Str = match last_of(
                    v0,
                    v1,
                    &vec![Str::lit("engine.regex"), Str::lit("engine.literal")],
                ) {
                    Some(v4) => v4,
                    None => Str::new(),
                };
                if v4 == "engine.regex" {
                    Engine::Regex(<Str as Value>::read(texts(v0, v1, "engine.regex")).map_err(
                        |v5| invalid(v0, v1, "engine.regex", &v5.text, &v5.expected, &v5.detail),
                    )?)
                } else if v4 == "engine.literal" {
                    Engine::Literal
                } else {
                    Engine::Regex(<Str as Value>::read(texts(v0, v1, "engine.regex")).map_err(
                        |v5| invalid(v0, v1, "engine.regex", &v5.text, &v5.expected, &v5.detail),
                    )?)
                }
            };
        }
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("engine-cli"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 3);
        arg(
            v0,
            v1,
            Str::lit("quiet"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("q"),
                    long: Str::lit("quiet"),
                    aliases: Vec::new(),
                    negatable: false,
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
            Str::lit("engine.regex"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("e"),
                    long: Str::lit("engine"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("RE"),
                    default: None,
                },
                help: Str::lit("Regex engine"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("engine.literal"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("f"),
                    long: Str::lit("literal"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Literal"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:478 as
//     @derive(cli.Command, Copy)
//     pub struct RelCli {
//         @cli.Command(short: "a", help: "Alpha", require: "beta")
//         alpha: bool,
//         @cli.Command(short: "b", help: "Beta")
//         beta: bool,
//         @cli.Command(short: "c", help: "Gamma", conflicts: "beta")
//         gamma: bool,
//         @cli.Command(short: "p", help: "Pretty", expand: "--beta")
//         pretty: bool,
//     }
impl Command for RelCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<RelCli, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "alpha"))
            .map_err(|v2| invalid(v0, v1, "alpha", &v2.text, &v2.expected, &v2.detail))?;
        let v3: bool = <bool as Value>::read(texts(v0, v1, "beta"))
            .map_err(|v3| invalid(v0, v1, "beta", &v3.text, &v3.expected, &v3.detail))?;
        let v4: bool = <bool as Value>::read(texts(v0, v1, "gamma"))
            .map_err(|v4| invalid(v0, v1, "gamma", &v4.text, &v4.expected, &v4.detail))?;
        let v5: bool = <bool as Value>::read(texts(v0, v1, "pretty"))
            .map_err(|v5| invalid(v0, v1, "pretty", &v5.text, &v5.expected, &v5.detail))?;
        let v6: RelCli = RelCli {
            alpha: v2,
            beta: v3,
            gamma: v4,
            pretty: v5,
        };
        Ok(v6)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("rel-cli"),
            about: Str::lit(
                "`require`, `conflicts` and `expand` all name siblings the matcher already knows.",
            ),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 4);
        arg(
            v0,
            v1,
            Str::lit("alpha"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("a"),
                    long: Str::lit("alpha"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Alpha"),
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
                    require: vec![Str::lit("beta")],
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
            Str::lit("beta"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("b"),
                    long: Str::lit("beta"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Beta"),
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
        arg(
            v0,
            v1,
            Str::lit("gamma"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("c"),
                    long: Str::lit("gamma"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Gamma"),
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
                    conflicts: vec![Str::lit("beta")],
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
            Str::lit("pretty"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("p"),
                    long: Str::lit("pretty"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Pretty"),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: vec![Str::lit("--beta")],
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

// Defined in std/cli/derive_tests.blood:792 as
//     @derive(cli.Command, Copy)
//     pub struct ColorCli {
//         @cli.Command(help: "Colorize output")
//         color: bool = true,
//         @cli.Command(help: "When to color")
//         paint: std.sys.ColorMode = .Auto,
//     }
impl Command for ColorCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ColorCli, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "color"))
            .map_err(|v2| invalid(v0, v1, "color", &v2.text, &v2.expected, &v2.detail))?;
        let mut v3: ColorCli = ColorCli {
            color: v2,
            paint: ColorMode::Auto,
        };
        if !texts(v0, v1, "paint").is_empty() {
            v3.paint = <ColorMode as Value>::read(texts(v0, v1, "paint"))
                .map_err(|v4| invalid(v0, v1, "paint", &v4.text, &v4.expected, &v4.detail))?;
        }
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("color-cli"),
            about: Str::lit(
                "A flag's `= true` and a value type's computed `= .Auto` are both defaults: an empty argv keeps",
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
            Str::lit("color"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("color"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: Some(Str::lit("true")),
                },
                help: Str::lit("Colorize output"),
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
        arg(
            v0,
            v1,
            Str::lit("paint"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("paint"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("When to color"),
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
                choices: <ColorMode as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:1042 as
//     @derive(cli.Command)
//     priv struct EmptyDefaultAttr {
//         @cli.Command(short: "o", default: "", help: "Output file")
//         out: str,
//     }
impl Command for EmptyDefaultAttr {
    fn decode(v0: &Matches, v1: CmdId) -> Result<EmptyDefaultAttr, Usage> {
        let v2: Str = last(&texts(v0, v1, "out"));
        let v3: EmptyDefaultAttr = EmptyDefaultAttr { out: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("empty-default-attr"),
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
            Str::lit("out"),
            <Str as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("o"),
                    long: Str::lit("out"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::new()),
                },
                help: Str::lit("Output file"),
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
                choices: <Str as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:1048 as
//     @derive(cli.Command)
//     priv struct EmptyDefaultInit {
//         @cli.Command(short: "o", help: "Output file")
//         out: str = "",
//     }
impl Command for EmptyDefaultInit {
    fn decode(v0: &Matches, v1: CmdId) -> Result<EmptyDefaultInit, Usage> {
        let v2: Str = last(&texts(v0, v1, "out"));
        let v3: EmptyDefaultInit = EmptyDefaultInit { out: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("empty-default-init"),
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
            Str::lit("out"),
            <Str as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("o"),
                    long: Str::lit("out"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::new()),
                },
                help: Str::lit("Output file"),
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
                choices: <Str as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:1054 as
//     @derive(cli.Command)
//     priv struct RequiredOut {
//         @cli.Command(short: "o", help: "Output file")
//         out: str,
//     }
impl Command for RequiredOut {
    fn decode(v0: &Matches, v1: CmdId) -> Result<RequiredOut, Usage> {
        let v2: Str = last(&texts(v0, v1, "out"));
        let v3: RequiredOut = RequiredOut { out: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("required-out"),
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
            Str::lit("out"),
            <Str as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("o"),
                    long: Str::lit("out"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Output file"),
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
                choices: <Str as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:1322 as
//     @derive(cli.Command)
//     pub struct GroupRelCli {
//         @cli.Command(short: "t", help: "Auth token")
//         token: Option<str> = .None,
//         @cli.Command(short: "q", help: "Quiet")
//         quiet: bool,
//         @cli.Command(require: "token", conflicts: "quiet", exclusive: true)
//         mode: Option<CaseMode> = .None,
//         @cli.Command(require: "token")
//         engine: Engine = .Literal,
//     }
impl Command for GroupRelCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<GroupRelCli, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "quiet"))
            .map_err(|v2| invalid(v0, v1, "quiet", &v2.text, &v2.expected, &v2.detail))?;
        if 0 + count_hits(v0, v1, "mode.insensitive")
            + count_hits(v0, v1, "mode.sensitive")
            + count_hits(v0, v1, "mode.smart")
            > 1
        {
            return Err(conflicts_of(
                v0,
                v1,
                vec![
                    Str::lit("mode.insensitive"),
                    Str::lit("mode.sensitive"),
                    Str::lit("mode.smart"),
                ],
            ));
        }
        let mut v3: GroupRelCli = GroupRelCli {
            quiet: v2,
            token: None,
            mode: None,
            engine: Engine::Literal,
        };
        if !texts(v0, v1, "token").is_empty() {
            v3.token = <Option<Str> as Value>::read(texts(v0, v1, "token"))
                .map_err(|v4| invalid(v0, v1, "token", &v4.text, &v4.expected, &v4.detail))?;
        }
        if last_of(
            v0,
            v1,
            &vec![
                Str::lit("mode.insensitive"),
                Str::lit("mode.sensitive"),
                Str::lit("mode.smart"),
            ],
        ) != None
        {
            v3.mode = {
                let v4: Str = match last_of(
                    v0,
                    v1,
                    &vec![
                        Str::lit("mode.insensitive"),
                        Str::lit("mode.sensitive"),
                        Str::lit("mode.smart"),
                    ],
                ) {
                    Some(v4) => v4,
                    None => Str::new(),
                };
                if v4 == "mode.insensitive" {
                    Some(CaseMode::Insensitive)
                } else if v4 == "mode.sensitive" {
                    Some(CaseMode::Sensitive)
                } else if v4 == "mode.smart" {
                    Some(CaseMode::Smart)
                } else {
                    None
                }
            };
        }
        if last_of(
            v0,
            v1,
            &vec![Str::lit("engine.regex"), Str::lit("engine.literal")],
        ) != None
        {
            v3.engine = {
                let v4: Str = match last_of(
                    v0,
                    v1,
                    &vec![Str::lit("engine.regex"), Str::lit("engine.literal")],
                ) {
                    Some(v4) => v4,
                    None => Str::new(),
                };
                if v4 == "engine.regex" {
                    Engine::Regex(<Str as Value>::read(texts(v0, v1, "engine.regex")).map_err(
                        |v5| invalid(v0, v1, "engine.regex", &v5.text, &v5.expected, &v5.detail),
                    )?)
                } else if v4 == "engine.literal" {
                    Engine::Literal
                } else {
                    Engine::Regex(<Str as Value>::read(texts(v0, v1, "engine.regex")).map_err(
                        |v5| invalid(v0, v1, "engine.regex", &v5.text, &v5.expected, &v5.detail),
                    )?)
                }
            };
        }
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("group-rel-cli"),
            about: Str::lit(
                "Option-group fields forward `require` and `conflicts` onto every emitted arm.",
            ),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 7);
        arg(
            v0,
            v1,
            Str::lit("token"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("t"),
                    long: Str::lit("token"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Auth token"),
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
                choices: <Option<Str> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("quiet"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("q"),
                    long: Str::lit("quiet"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Quiet"),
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
        arg(
            v0,
            v1,
            Str::lit("mode.insensitive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("i"),
                    long: Str::lit("insensitive"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Ignore case"),
                hidden: false,
                opts: ArgOptions {
                    require: vec![Str::lit("token")],
                    conflicts: vec![Str::lit("quiet")],
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("mode.sensitive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("s"),
                    long: Str::lit("sensitive"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Match case"),
                hidden: false,
                opts: ArgOptions {
                    require: vec![Str::lit("token")],
                    conflicts: vec![Str::lit("quiet")],
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("mode.smart"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("S"),
                    long: Str::lit("smart"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Smart case"),
                hidden: false,
                opts: ArgOptions {
                    require: vec![Str::lit("token")],
                    conflicts: vec![Str::lit("quiet")],
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("engine.regex"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("e"),
                    long: Str::lit("engine"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("RE"),
                    default: None,
                },
                help: Str::lit("Regex engine"),
                hidden: false,
                opts: ArgOptions {
                    require: vec![Str::lit("token")],
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("engine.literal"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("f"),
                    long: Str::lit("literal"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Literal"),
                hidden: false,
                opts: ArgOptions {
                    require: vec![Str::lit("token")],
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:1466 as
//     @derive(cli.Command)
//     pub fn exclusive_group_fn_cmd(@cli.Command(exclusive: true) mode: Option<CaseMode>) -> u8 {
//         match mode {
//             .Some(CaseMode.Insensitive) => 1u8,
//             .Some(CaseMode.Sensitive) => 2u8,
//             .Some(CaseMode.Smart) => 3u8,
//             .None => 0u8,
//         }
//     }
pub fn Command_for_exclusive_group_fn_cmd() -> u8 {
    {
        let _layer_2 = rt::sys::SystemEnv::provide();
        let _layer_3 = rt::sys::SystemStdio::provide();

        match 'try_1: {
            let mut v0: Spec = root(
                Str::lit("exclusive-group-fn-cmd"),
                Str::lit(
                    "Real fn-target derive carrying an exclusive `Option<CaseMode>` option group (load-checked).",
                ),
            );
            let v1: CmdId = ROOT_CMD;
            buf_reserve(&mut v0.args, 3);
            arg(
                &mut v0,
                v1,
                Str::lit("mode.insensitive"),
                Kind::Flag,
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::lit("i"),
                        long: Str::lit("insensitive"),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Ignore case"),
                    hidden: false,
                    opts: ArgOptions {
                        require: Vec::new(),
                        conflicts: Vec::new(),
                        raw_bytes: false,
                        default_missing: Str::new(),
                        delimiter: Str::new(),
                        negate: Vec::new(),
                        expand: Vec::new(),
                        allow_hyphen_values: false,
                        allow_non_letter_hyphens: false,
                        trailing_var_arg: false,
                        prescan: false,
                        early_exit: false,
                        env: Str::new(),
                        raw_pair_value: false,
                    },
                    section: Str::new(),
                    short_help: true,
                    complete: Str::new(),
                    choices: Vec::new(),
                },
            );
            arg(
                &mut v0,
                v1,
                Str::lit("mode.sensitive"),
                Kind::Flag,
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::lit("s"),
                        long: Str::lit("sensitive"),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Match case"),
                    hidden: false,
                    opts: ArgOptions {
                        require: Vec::new(),
                        conflicts: Vec::new(),
                        raw_bytes: false,
                        default_missing: Str::new(),
                        delimiter: Str::new(),
                        negate: Vec::new(),
                        expand: Vec::new(),
                        allow_hyphen_values: false,
                        allow_non_letter_hyphens: false,
                        trailing_var_arg: false,
                        prescan: false,
                        early_exit: false,
                        env: Str::new(),
                        raw_pair_value: false,
                    },
                    section: Str::new(),
                    short_help: true,
                    complete: Str::new(),
                    choices: Vec::new(),
                },
            );
            arg(
                &mut v0,
                v1,
                Str::lit("mode.smart"),
                Kind::Flag,
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::lit("S"),
                        long: Str::lit("smart"),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Smart case"),
                    hidden: false,
                    opts: ArgOptions {
                        require: Vec::new(),
                        conflicts: Vec::new(),
                        raw_bytes: false,
                        default_missing: Str::new(),
                        delimiter: Str::new(),
                        negate: Vec::new(),
                        expand: Vec::new(),
                        allow_hyphen_values: false,
                        allow_non_letter_hyphens: false,
                        trailing_var_arg: false,
                        prescan: false,
                        early_exit: false,
                        env: Str::new(),
                        raw_pair_value: false,
                    },
                    section: Str::new(),
                    short_help: true,
                    complete: Str::new(),
                    choices: Vec::new(),
                },
            );
            let v2: Matches = match match_env_bytes(v0) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            if 0 + count_hits(&v2, v1, "mode.insensitive")
                + count_hits(&v2, v1, "mode.sensitive")
                + count_hits(&v2, v1, "mode.smart")
                > 1
            {
                break 'try_1 Err(conflicts_of(
                    &v2,
                    v1,
                    vec![
                        Str::lit("mode.insensitive"),
                        Str::lit("mode.sensitive"),
                        Str::lit("mode.smart"),
                    ],
                ));
            }
            let v3: Option<CaseMode> = {
                let v3: Str = match last_of(
                    &v2,
                    v1,
                    &vec![
                        Str::lit("mode.insensitive"),
                        Str::lit("mode.sensitive"),
                        Str::lit("mode.smart"),
                    ],
                ) {
                    Some(v3) => v3,
                    None => Str::new(),
                };
                if v3 == "mode.insensitive" {
                    Some(CaseMode::Insensitive)
                } else if v3 == "mode.sensitive" {
                    Some(CaseMode::Sensitive)
                } else if v3 == "mode.smart" {
                    Some(CaseMode::Smart)
                } else {
                    None
                }
            };
            Ok(exclusive_group_fn_cmd(v3))
        } {
            Ok(v) => v,
            Err(v0) => report(v0),
        }
    }
}

// Defined in std/cli/derive_tests.blood:1573 as
//     @derive(cli.Command)
//     pub fn failing_entry_cmd(flag: bool) -> u8 fails { EntryFault } {
//         if flag { fail EntryFault { code: 7u8 } }
//         0u8
//     }
pub fn Command_for_failing_entry_cmd() -> Result<u8, EntryFault> {
    {
        let _layer_5 = rt::sys::SystemEnv::provide();
        let _layer_6 = rt::sys::SystemStdio::provide();

        Ok(
            match 'try_4: {
                let mut v0: Spec = root(
                    Str::lit("failing-entry-cmd"),
                    Str::lit(
                        "Real command function failing a non-Usage error: entry must catch `cli.Usage` structurally",
                    ),
                );
                let v1: CmdId = ROOT_CMD;
                buf_reserve(&mut v0.args, 1);
                arg(
                    &mut v0,
                    v1,
                    Str::lit("flag"),
                    <bool as Value>::kind(),
                    Attrs {
                        role: ArgRole::Flag {
                            short: Str::new(),
                            long: Str::lit("flag"),
                            aliases: Vec::new(),
                            negatable: false,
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
                let v2: Matches = match match_env_bytes(v0) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(rt::OneOf2::B(e)),
                };
                let v3: bool = match <bool as Value>::read(texts(&v2, v1, "flag")) {
                    Ok(v) => v,
                    Err(v3) => {
                        break 'try_4 Err(rt::OneOf2::B(invalid(
                            &v2,
                            v1,
                            "flag",
                            &v3.text,
                            &v3.expected,
                            &v3.detail,
                        )));
                    }
                };
                Ok(match failing_entry_cmd(v3) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(rt::OneOf2::A(e)),
                })
            } {
                Ok(v) => v,
                Err(rt::OneOf2::B(Usage {
                    message: v0,
                    usage: v1,
                    code: v2,
                    kind: v3,
                })) => report(Usage {
                    message: v0,
                    usage: v1,
                    code: v2,
                    kind: v3,
                }),
                Err(e) => {
                    return Err(match e {
                        rt::OneOf2::A(e) => e,
                        rt::OneOf2::B(_) => unreachable!(),
                    });
                }
            },
        )
    }
}

// Defined in std/cli/derive_tests.blood:1580 as
//     @derive(cli.Command)
//     pub fn failing_both_cmd(flag: bool) -> u8 fails { cli.Usage, EntryFault } {
//         if flag { fail cli.refuse("bad") }
//         fail EntryFault { code: 9u8 }
//     }
pub fn Command_for_failing_both_cmd() -> Result<u8, EntryFault> {
    {
        let _layer_8 = rt::sys::SystemEnv::provide();
        let _layer_9 = rt::sys::SystemStdio::provide();

        Ok(
            match 'try_7: {
                let mut v0: Spec = root(
                    Str::lit("failing-both-cmd"),
                    Str::lit("Real command function failing both `cli.Usage` and `EntryFault`."),
                );
                let v1: CmdId = ROOT_CMD;
                buf_reserve(&mut v0.args, 1);
                arg(
                    &mut v0,
                    v1,
                    Str::lit("flag"),
                    <bool as Value>::kind(),
                    Attrs {
                        role: ArgRole::Flag {
                            short: Str::new(),
                            long: Str::lit("flag"),
                            aliases: Vec::new(),
                            negatable: false,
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
                let v2: Matches = match match_env_bytes(v0) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(rt::OneOf2::B(e)),
                };
                let v3: bool = match <bool as Value>::read(texts(&v2, v1, "flag")) {
                    Ok(v) => v,
                    Err(v3) => {
                        break 'try_7 Err(rt::OneOf2::B(invalid(
                            &v2,
                            v1,
                            "flag",
                            &v3.text,
                            &v3.expected,
                            &v3.detail,
                        )));
                    }
                };
                Ok(match failing_both_cmd(v3) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                })
            } {
                Ok(v) => v,
                Err(rt::OneOf2::B(Usage {
                    message: v0,
                    usage: v1,
                    code: v2,
                    kind: v3,
                })) => report(Usage {
                    message: v0,
                    usage: v1,
                    code: v2,
                    kind: v3,
                }),
                Err(e) => {
                    return Err(match e {
                        rt::OneOf2::A(e) => e,
                        rt::OneOf2::B(_) => unreachable!(),
                    });
                }
            },
        )
    }
}

// Defined in std/cli/derive_tests.blood:1642 as
//     @derive(std.Eq, std.Show, cli.Command)
//     pub enum VisMode {
//         @cli.Command(flag: true, help: "Public arm")
//         Public,
//         @cli.Command(flag: true, hidden: true, help: "Secret arm")
//         Secret,
//         @cli.Command(flag: true, hidden: true, help: "Secret payload")
//         SecretVal { value: str },
//     }
impl Command for VisMode {
    fn decode(v0: &Matches, v1: CmdId) -> Result<VisMode, Usage> {
        Err(refuse(Str::lit(
            "`VisMode` is an option group: write a field of that type on the command it belongs to",
        )))
    }
    fn header() -> Header {
        Header {
            name: Str::lit("vis-mode"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {}
}

// Defined in std/cli/derive_tests.blood:1652 as
//     @derive(cli.Command)
//     pub struct VisCli {
//         mode: VisMode = .Public,
//     }
impl Command for VisCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<VisCli, Usage> {
        let mut v2: VisCli = VisCli {
            mode: VisMode::Public,
        };
        if last_of(
            v0,
            v1,
            &vec![
                Str::lit("mode.public"),
                Str::lit("mode.secret"),
                Str::lit("mode.secret-val"),
            ],
        ) != None
        {
            v2.mode = {
                let v3: Str = match last_of(
                    v0,
                    v1,
                    &vec![
                        Str::lit("mode.public"),
                        Str::lit("mode.secret"),
                        Str::lit("mode.secret-val"),
                    ],
                ) {
                    Some(v3) => v3,
                    None => Str::new(),
                };
                if v3 == "mode.public" {
                    VisMode::Public
                } else if v3 == "mode.secret" {
                    VisMode::Secret
                } else if v3 == "mode.secret-val" {
                    VisMode::SecretVal(
                        <Str as Value>::read(texts(v0, v1, "mode.secret-val")).map_err(|v4| {
                            invalid(
                                v0,
                                v1,
                                "mode.secret-val",
                                &v4.text,
                                &v4.expected,
                                &v4.detail,
                            )
                        })?,
                    )
                } else {
                    VisMode::Public
                }
            };
        }
        Ok(v2)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("vis-cli"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 3);
        arg(
            v0,
            v1,
            Str::lit("mode.public"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("public"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Public arm"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("mode.secret"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("secret"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Secret arm"),
                hidden: true,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("mode.secret-val"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("secret-val"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("SECRET-VAL"),
                    default: None,
                },
                help: Str::lit("Secret payload"),
                hidden: true,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:1849 as
//     @derive(cli.Command, Copy)
//     pub struct NegExpandCli {
//         @cli.Command(short: "c", negate: "-N, --plain", help: "Color output")
//         color: bool = true,
//         @cli.Command(expand: "--plain", help: "Plain output")
//         quiet: bool,
//         @cli.Command(expand: "-N", help: "No color")
//         raw: bool,
//     }
impl Command for NegExpandCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<NegExpandCli, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "color"))
            .map_err(|v2| invalid(v0, v1, "color", &v2.text, &v2.expected, &v2.detail))?;
        let v3: bool = <bool as Value>::read(texts(v0, v1, "quiet"))
            .map_err(|v3| invalid(v0, v1, "quiet", &v3.text, &v3.expected, &v3.detail))?;
        let v4: bool = <bool as Value>::read(texts(v0, v1, "raw"))
            .map_err(|v4| invalid(v0, v1, "raw", &v4.text, &v4.expected, &v4.detail))?;
        let v5: NegExpandCli = NegExpandCli {
            color: v2,
            quiet: v3,
            raw: v4,
        };
        Ok(v5)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("neg-expand-cli"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 3);
        arg(
            v0,
            v1,
            Str::lit("color"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("c"),
                    long: Str::lit("color"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: Some(Str::lit("true")),
                },
                help: Str::lit("Color output"),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: vec![Str::lit("-N"), Str::lit("--plain")],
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
            Str::lit("quiet"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("quiet"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Plain output"),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: vec![Str::lit("--plain")],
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
            Str::lit("raw"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("raw"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("No color"),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: vec![Str::lit("-N")],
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

// Defined in std/cli/derive_tests.blood:1910 as
//     @derive(std.Eq, std.Show, cli.Value, Copy)
//     pub enum RealFormat {
//         Text,
//         @cli.Value(name: "yaml", alias: "yml", case_insensitive: true)
//         Yaml,
//         @cli.Value(hidden: true)
//         Wire,
//     }
impl Value for RealFormat {
    fn choices() -> Vec<Str> {
        vec![Str::lit("text"), Str::lit("yaml")]
    }
    fn kind() -> Kind {
        Kind::One
    }
    fn read(v0: Vec<Str>) -> Result<RealFormat, ValueError> {
        let v1: Str = last(&v0);
        if v1 == "text" {
            Ok(RealFormat::Text)
        } else if v1.eq_ignore_ascii_case("yaml") || v1.eq_ignore_ascii_case("yml") {
            Ok(RealFormat::Yaml)
        } else if v1 == "wire" {
            Ok(RealFormat::Wire)
        } else {
            Err(ValueError {
                text: v1.clone(),
                expected: Str::lit("one of: text, yaml"),
                detail: Str::new(),
            })
        }
    }
}

impl RealFormat {
    pub fn parse(v1: &str) -> Result<RealFormat, ValueError> {
        if v1 == "text" {
            Ok(RealFormat::Text)
        } else if v1.eq_ignore_ascii_case("yaml") || v1.eq_ignore_ascii_case("yml") {
            Ok(RealFormat::Yaml)
        } else if v1 == "wire" {
            Ok(RealFormat::Wire)
        } else {
            Err(ValueError {
                text: rt::owned(&v1),
                expected: Str::lit("one of: text, yaml"),
                detail: Str::new(),
            })
        }
    }
}

// Defined in std/cli/derive_tests.blood:1919 as
//     @derive(std.Eq, cli.Value, Copy)
//     priv enum PrivMode {
//         Fast,
//         @cli.Value(case_insensitive: true)
//         Safe,
//     }
impl Value for PrivMode {
    fn choices() -> Vec<Str> {
        vec![Str::lit("fast"), Str::lit("safe")]
    }
    fn kind() -> Kind {
        Kind::One
    }
    fn read(v0: Vec<Str>) -> Result<PrivMode, ValueError> {
        let v1: Str = last(&v0);
        if v1 == "fast" {
            Ok(PrivMode::Fast)
        } else if v1.eq_ignore_ascii_case("safe") {
            Ok(PrivMode::Safe)
        } else {
            Err(ValueError {
                text: v1.clone(),
                expected: Str::lit("one of: fast, safe"),
                detail: Str::new(),
            })
        }
    }
}

impl PrivMode {
    pub fn parse(v1: &str) -> Result<PrivMode, ValueError> {
        if v1 == "fast" {
            Ok(PrivMode::Fast)
        } else if v1.eq_ignore_ascii_case("safe") {
            Ok(PrivMode::Safe)
        } else {
            Err(ValueError {
                text: rt::owned(&v1),
                expected: Str::lit("one of: fast, safe"),
                detail: Str::new(),
            })
        }
    }
}

// Defined in std/cli/derive_tests.blood:2135 as
//     @derive(cli.Command)
//     priv struct DeferredTestVal {
//         x: u64 = 1u64,
//     }
impl Command for DeferredTestVal {
    fn decode(v0: &Matches, v1: CmdId) -> Result<DeferredTestVal, Usage> {
        let v2: u64 = <u64 as Value>::read(texts(v0, v1, "x"))
            .map_err(|v2| invalid(v0, v1, "x", &v2.text, &v2.expected, &v2.detail))?;
        let v3: DeferredTestVal = DeferredTestVal { x: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("deferred-test-val"),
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
            Str::lit("x"),
            <u64 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("x"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("1")),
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
                choices: <u64 as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:2140 as
//     @derive(cli.Command)
//     priv enum GenericDeferredCmd<T> {
//         Run {
//             label: str = default_variant_label(),
//             flag: bool = false,
//         },
//         Show {
//             item: T,
//         },
//     }
impl<T0: Command> Command for GenericDeferredCmd<T0> {
    fn decode(v0: &Matches, v1: CmdId) -> Result<GenericDeferredCmd<T0>, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        if v3 == "run" {
            let v4: bool = <bool as Value>::read(texts(v0, v2, "flag"))
                .map_err(|v4| invalid(v0, v2, "flag", &v4.text, &v4.expected, &v4.detail))?;
            let v5: GenericDeferredCmd<T0> = GenericDeferredCmd::Run {
                flag: v4,
                label: default_variant_label(),
            };
            match v5 {
                GenericDeferredCmd::Run {
                    label: v6,
                    flag: v7,
                } => Ok(GenericDeferredCmd::Run {
                    label: if !texts(v0, v2, "label").is_empty() {
                        last(&texts(v0, v2, "label"))
                    } else {
                        v6
                    },
                    flag: v7,
                }),
                v6 => Ok(v6),
            }
        } else {
            let v4: T0 = <T0 as Command>::decode(v0, v2)?;
            Ok(GenericDeferredCmd::Show(v4))
        }
    }
    fn header() -> Header {
        Header {
            name: Str::lit("generic-deferred-cmd"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        {
            let v2: CmdId = sub(v0, v1, Str::lit("run"), Str::new());
            arg(
                v0,
                v2,
                Str::lit("label"),
                Kind::Maybe,
                Attrs {
                    role: ArgRole::Option {
                        short: Str::new(),
                        long: Str::lit("label"),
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
                        env: Str::new(),
                        raw_bytes: false,
                        raw_pair_value: false,
                    },
                    section: Str::new(),
                    hidden: false,
                    short_help: true,
                    complete: Str::new(),
                    choices: <Str as Value>::choices(),
                },
            );
            arg(
                v0,
                v2,
                Str::lit("flag"),
                <bool as Value>::kind(),
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("flag"),
                        aliases: Vec::new(),
                        negatable: false,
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
        {
            let v2: CmdId = sub(v0, v1, Str::lit("show"), Str::new());
            <T0 as Command>::spec(v0, v2);
        }
    }
}

// Defined in std/cli/derive_tests.blood:2162 as
//     @derive(cli.Command)
//     priv struct TupleAdd {
//         @cli.Command(positional: true, help: "File to add")
//         priv file: str,
//         @cli.Command(short: "n", help: "How many")
//         priv count: u64 = 3,
//         priv label: str = default_variant_label(),
//         priv mode: CaseMode = .Sensitive,
//         priv tag: Vec<str>,
//     }
impl Command for TupleAdd {
    fn decode(v0: &Matches, v1: CmdId) -> Result<TupleAdd, Usage> {
        let v2: Str = last(&texts(v0, v1, "file"));
        let v3: u64 = <u64 as Value>::read(texts(v0, v1, "count"))
            .map_err(|v3| invalid(v0, v1, "count", &v3.text, &v3.expected, &v3.detail))?;
        let v4: Vec<Str> = <Vec<Str> as Value>::read(texts(v0, v1, "tag"))
            .map_err(|v4| invalid(v0, v1, "tag", &v4.text, &v4.expected, &v4.detail))?;
        let mut v5: TupleAdd = TupleAdd {
            file: v2,
            count: v3,
            tag: v4,
            label: default_variant_label(),
            mode: CaseMode::Sensitive,
        };
        if !texts(v0, v1, "label").is_empty() {
            v5.label = last(&texts(v0, v1, "label"));
        }
        if last_of(
            v0,
            v1,
            &vec![
                Str::lit("mode.insensitive"),
                Str::lit("mode.sensitive"),
                Str::lit("mode.smart"),
            ],
        ) != None
        {
            v5.mode = {
                let v6: Str = match last_of(
                    v0,
                    v1,
                    &vec![
                        Str::lit("mode.insensitive"),
                        Str::lit("mode.sensitive"),
                        Str::lit("mode.smart"),
                    ],
                ) {
                    Some(v6) => v6,
                    None => Str::new(),
                };
                if v6 == "mode.insensitive" {
                    CaseMode::Insensitive
                } else if v6 == "mode.sensitive" {
                    CaseMode::Sensitive
                } else if v6 == "mode.smart" {
                    CaseMode::Smart
                } else {
                    CaseMode::Insensitive
                }
            };
        }
        Ok(v5)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("tuple-add"),
            about: Str::lit(
                "A tuple variant's command: one operand, one defaulted option, one computed default, one option",
            ),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 7);
        arg(
            v0,
            v1,
            Str::lit("file"),
            <Str as Value>::kind(),
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("File to add"),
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
                choices: <Str as Value>::choices(),
            },
        );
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
                    default: Some(Str::lit("3")),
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
        arg(
            v0,
            v1,
            Str::lit("label"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("label"),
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
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <Str as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("mode.insensitive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("i"),
                    long: Str::lit("insensitive"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Ignore case"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("mode.sensitive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("s"),
                    long: Str::lit("sensitive"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Match case"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("mode.smart"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("S"),
                    long: Str::lit("smart"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Smart case"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("tag"),
            <Vec<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("tag"),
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
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: <Vec<Str> as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:2173 as
//     @derive(cli.Command)
//     priv struct TupleOwner {
//         @cli.Command(help: "Who adds it")
//         priv owner: str,
//     }
impl Command for TupleOwner {
    fn decode(v0: &Matches, v1: CmdId) -> Result<TupleOwner, Usage> {
        let v2: Str = last(&texts(v0, v1, "owner"));
        let v3: TupleOwner = TupleOwner { owner: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("tuple-owner"),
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
            Str::lit("owner"),
            <Str as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("owner"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Who adds it"),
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
                choices: <Str as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:2179 as
//     @derive(cli.Command)
//     priv enum TupleRemote {
//         Prune(TupleOwner),
//         List,
//     }
impl Command for TupleRemote {
    fn decode(v0: &Matches, v1: CmdId) -> Result<TupleRemote, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        if v3 == "prune" {
            let v4: TupleOwner = <TupleOwner as Command>::decode(v0, v2)?;
            Ok(TupleRemote::Prune(v4))
        } else {
            Ok(TupleRemote::List)
        }
    }
    fn header() -> Header {
        Header {
            name: Str::lit("tuple-remote"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 1);
        {
            let v2: CmdId = sub(v0, v1, Str::lit("prune"), Str::new());
            <TupleOwner as Command>::spec(v0, v2);
        }
        {
            let v2: CmdId = sub(v0, v1, Str::lit("list"), Str::new());
        }
    }
}

// Defined in std/cli/derive_tests.blood:2185 as
//     @derive(cli.Command)
//     priv enum TupleVerb {
//         /// Add one file.
//         Add(TupleAdd),
//         Both(TupleAdd, TupleOwner),
//         Remote(TupleRemote),
//         Named { args: TupleOwner },
//         @cli.Command(root: true)
//         Status(DeferredTestVal),
//         Clean,
//     }
impl Command for TupleVerb {
    fn decode(v0: &Matches, v1: CmdId) -> Result<TupleVerb, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        if v3 == "add" {
            let v4: TupleAdd = <TupleAdd as Command>::decode(v0, v2)?;
            Ok(TupleVerb::Add(v4))
        } else if v3 == "both" {
            let v4: TupleAdd = <TupleAdd as Command>::decode(v0, v2)?;
            let v5: TupleOwner = <TupleOwner as Command>::decode(v0, v2)?;
            Ok(TupleVerb::Both(v4, v5))
        } else if v3 == "remote" {
            let v4: TupleRemote = <TupleRemote as Command>::decode(v0, v2)?;
            Ok(TupleVerb::Remote(v4))
        } else if v3 == "named" {
            let v4: TupleOwner = <TupleOwner as Command>::decode(v0, v2)?;
            Ok(TupleVerb::Named(v4))
        } else if is_default_cmd(v0, v2) {
            let v4: DeferredTestVal = <DeferredTestVal as Command>::decode(v0, v2)?;
            Ok(TupleVerb::Status(v4))
        } else {
            Ok(TupleVerb::Clean)
        }
    }
    fn header() -> Header {
        Header {
            name: Str::lit("tuple-verb"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 17);
        {
            let v2: CmdId = sub(v0, v1, Str::lit("add"), Str::lit("Add one file."));
            <TupleAdd as Command>::spec(v0, v2);
        }
        {
            let v2: CmdId = sub(v0, v1, Str::lit("both"), Str::new());
            <TupleAdd as Command>::spec(v0, v2);
            <TupleOwner as Command>::spec(v0, v2);
        }
        {
            let v2: CmdId = sub(v0, v1, Str::lit("remote"), Str::new());
            <TupleRemote as Command>::spec(v0, v2);
        }
        {
            let v2: CmdId = sub(v0, v1, Str::lit("named"), Str::new());
            <TupleOwner as Command>::spec(v0, v2);
        }
        {
            let v2: CmdId = default_sub(v0, v1, Str::new());
            <DeferredTestVal as Command>::spec(v0, v2);
        }
        {
            let v2: CmdId = sub(v0, v1, Str::lit("clean"), Str::new());
        }
    }
}

// Defined in std/cli/derive_tests.blood:2197 as
//     @derive(cli.Command, Copy)
//     priv enum TupleGeneric<T> { Show(T) }
impl<T0: Command> Command for TupleGeneric<T0> {
    fn decode(v0: &Matches, v1: CmdId) -> Result<TupleGeneric<T0>, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        let v4: T0 = <T0 as Command>::decode(v0, v2)?;
        Ok(TupleGeneric::<T0>::Show(v4))
    }
    fn header() -> Header {
        Header {
            name: Str::lit("tuple-generic"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        {
            let v2: CmdId = sub(v0, v1, Str::lit("show"), Str::new());
            <T0 as Command>::spec(v0, v2);
        }
    }
}

// Defined in std/cli/derive_tests.blood:2200 as
//     @derive(cli.Command)
//     priv enum TupleLevel {
//         @cli.Command(flag: true, help: "Skip the slow checks")
//         Fast,
//         @cli.Command(flag: true, short: "l", help: "How deep to check")
//         Level(u64),
//         @cli.Command(flag: true)
//         Config(std.path.OsPath),
//     }
impl Command for TupleLevel {
    fn decode(v0: &Matches, v1: CmdId) -> Result<TupleLevel, Usage> {
        Err(refuse(Str::lit(
            "`TupleLevel` is an option group: write a field of that type on the command it belongs to",
        )))
    }
    fn header() -> Header {
        Header {
            name: Str::lit("tuple-level"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {}
}

// Defined in std/cli/derive_tests.blood:2210 as
//     @derive(cli.Command)
//     priv struct TupleRun { priv level: Option<TupleLevel> }
impl Command for TupleRun {
    fn decode(v0: &Matches, v1: CmdId) -> Result<TupleRun, Usage> {
        let v2: Option<TupleLevel> = {
            let v2: Str = match last_of(
                v0,
                v1,
                &vec![
                    Str::lit("level.fast"),
                    Str::lit("level.level"),
                    Str::lit("level.config"),
                ],
            ) {
                Some(v2) => v2,
                None => Str::new(),
            };
            if v2 == "level.fast" {
                Some(TupleLevel::Fast)
            } else if v2 == "level.level" {
                Some(TupleLevel::Level(
                    <u64 as Value>::read(texts(v0, v1, "level.level")).map_err(|v3| {
                        invalid(v0, v1, "level.level", &v3.text, &v3.expected, &v3.detail)
                    })?,
                ))
            } else if v2 == "level.config" {
                Some(TupleLevel::Config(os_path_one(v0, v1, "level.config")))
            } else {
                None
            }
        };
        let v3: TupleRun = TupleRun { level: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("tuple-run"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 3);
        arg(
            v0,
            v1,
            Str::lit("level.fast"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("fast"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Skip the slow checks"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("level.level"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("l"),
                    long: Str::lit("level"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("LEVEL"),
                    default: None,
                },
                help: Str::lit("How deep to check"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("level.config"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("config"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("CONFIG"),
                    default: None,
                },
                help: Str::new(),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:2213 as
//     @derive(cli.Command)
//     priv struct TupleRunDefault { priv level: TupleLevel = .Level(1) }
impl Command for TupleRunDefault {
    fn decode(v0: &Matches, v1: CmdId) -> Result<TupleRunDefault, Usage> {
        let mut v2: TupleRunDefault = TupleRunDefault {
            level: TupleLevel::Level(1),
        };
        if last_of(
            v0,
            v1,
            &vec![
                Str::lit("level.fast"),
                Str::lit("level.level"),
                Str::lit("level.config"),
            ],
        ) != None
        {
            v2.level = {
                let v3: Str = match last_of(
                    v0,
                    v1,
                    &vec![
                        Str::lit("level.fast"),
                        Str::lit("level.level"),
                        Str::lit("level.config"),
                    ],
                ) {
                    Some(v3) => v3,
                    None => Str::new(),
                };
                if v3 == "level.fast" {
                    TupleLevel::Fast
                } else if v3 == "level.level" {
                    TupleLevel::Level(<u64 as Value>::read(texts(v0, v1, "level.level")).map_err(
                        |v4| invalid(v0, v1, "level.level", &v4.text, &v4.expected, &v4.detail),
                    )?)
                } else if v3 == "level.config" {
                    TupleLevel::Config(os_path_one(v0, v1, "level.config"))
                } else {
                    TupleLevel::Fast
                }
            };
        }
        Ok(v2)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("tuple-run-default"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 3);
        arg(
            v0,
            v1,
            Str::lit("level.fast"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("fast"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Skip the slow checks"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("level.level"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("l"),
                    long: Str::lit("level"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("LEVEL"),
                    default: None,
                },
                help: Str::lit("How deep to check"),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("level.config"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("config"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("CONFIG"),
                    default: None,
                },
                help: Str::new(),
                hidden: false,
                opts: ArgOptions {
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    env: Str::new(),
                    raw_pair_value: false,
                },
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
    }
}

// Defined in std/cli/derive_tests.blood:2407 as
//     @derive(cli.Command, Copy)
//     priv enum HiddenChild {
//         /// List entries.
//         List,
//         /// Purge entries.
//         @cli.Command(hidden: true)
//         Purge,
//     }
impl Command for HiddenChild {
    fn decode(v0: &Matches, v1: CmdId) -> Result<HiddenChild, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        if v3 == "list" {
            Ok(HiddenChild::List)
        } else {
            Ok(HiddenChild::Purge)
        }
    }
    fn header() -> Header {
        Header {
            name: Str::lit("hidden-child"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        {
            let v2: CmdId = sub(v0, v1, Str::lit("list"), Str::lit("List entries."));
        }
        {
            let v2: CmdId = sub(v0, v1, Str::lit("purge"), Str::lit("Purge entries."));
            hide(v0, v2);
        }
    }
}

// Defined in std/cli/derive_tests.blood:2416 as
//     @derive(cli.Command)
//     priv enum HiddenVerb {
//         /// Run normally.
//         Run,
//         /// Explicitly visible.
//         @cli.Command(hidden: false)
//         Shown,
//         /// Hidden unit.
//         @cli.Command(hidden: true)
//         Secret,
//         /// Hidden struct.
//         @cli.Command(hidden: true)
//         Inspect { verbose: bool },
//         /// Hidden tuple.
//         @cli.Command(hidden: true)
//         Wrap(TupleOwner),
//         /// Hidden aliased.
//         @cli.Command(hidden: true, alias: "dbg")
//         Debug,
//         /// Nested group.
//         Group(HiddenChild),
//     }
impl Command for HiddenVerb {
    fn decode(v0: &Matches, v1: CmdId) -> Result<HiddenVerb, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        if v3 == "run" {
            Ok(HiddenVerb::Run)
        } else if v3 == "shown" {
            Ok(HiddenVerb::Shown)
        } else if v3 == "secret" {
            Ok(HiddenVerb::Secret)
        } else if v3 == "inspect" {
            let v4: bool = <bool as Value>::read(texts(v0, v2, "verbose"))
                .map_err(|v4| invalid(v0, v2, "verbose", &v4.text, &v4.expected, &v4.detail))?;
            Ok(HiddenVerb::Inspect(v4))
        } else if v3 == "wrap" {
            let v4: TupleOwner = <TupleOwner as Command>::decode(v0, v2)?;
            Ok(HiddenVerb::Wrap(v4))
        } else if v3 == "debug" {
            Ok(HiddenVerb::Debug)
        } else {
            let v4: HiddenChild = <HiddenChild as Command>::decode(v0, v2)?;
            Ok(HiddenVerb::Group(v4))
        }
    }
    fn header() -> Header {
        Header {
            name: Str::lit("hidden-verb"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        {
            let v2: CmdId = sub(v0, v1, Str::lit("run"), Str::lit("Run normally."));
        }
        {
            let v2: CmdId = sub(v0, v1, Str::lit("shown"), Str::lit("Explicitly visible."));
        }
        {
            let v2: CmdId = sub(v0, v1, Str::lit("secret"), Str::lit("Hidden unit."));
            hide(v0, v2);
        }
        {
            let v2: CmdId = sub(v0, v1, Str::lit("inspect"), Str::lit("Hidden struct."));
            hide(v0, v2);
            arg(
                v0,
                v2,
                Str::lit("verbose"),
                <bool as Value>::kind(),
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("verbose"),
                        aliases: Vec::new(),
                        negatable: false,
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
        {
            let v2: CmdId = sub(v0, v1, Str::lit("wrap"), Str::lit("Hidden tuple."));
            hide(v0, v2);
            <TupleOwner as Command>::spec(v0, v2);
        }
        {
            let v2: CmdId = sub_aliased(
                v0,
                v1,
                Str::lit("debug"),
                vec![Str::lit("dbg")],
                Str::lit("Hidden aliased."),
            );
            hide(v0, v2);
        }
        {
            let v2: CmdId = sub(v0, v1, Str::lit("group"), Str::lit("Nested group."));
            <HiddenChild as Command>::spec(v0, v2);
        }
    }
}
