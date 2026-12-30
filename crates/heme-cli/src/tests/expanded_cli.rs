//! `std/cli/expanded/cli_tests.blood`.
#[allow(unused_imports)]
use crate::tests_cli::*;
use crate::*;

// Defined in std/cli/cli_tests.blood:30 as
//     @derive(cli.Command)
//     pub struct Lens {
//         @cli.Command(positional: true, help: "The file to open")
//         path: str,
//         @cli.Command(short: "d", help: "How deep to expand", default: "1")
//         depth: u64,
//         @cli.Command(help: "Print without color")
//         no_color: bool,
//     }
impl Command for Lens {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Lens, Usage> {
        let v2: Str = last(&texts(v0, v1, "path"));
        let v3: u64 = <u64 as Value>::read(texts(v0, v1, "depth"))
            .map_err(|v3| invalid(v0, v1, "depth", &v3.text, &v3.expected, &v3.detail))?;
        let v4: bool = <bool as Value>::read(texts(v0, v1, "no_color"))
            .map_err(|v4| invalid(v0, v1, "no_color", &v4.text, &v4.expected, &v4.detail))?;
        let v5: Lens = Lens {
            path: v2,
            depth: v3,
            no_color: v4,
        };
        Ok(v5)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("lens"),
            about: Str::lit(
                "A file viewer: a positional path, a short option with a default, and a flag.",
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
            Str::lit("path"),
            <Str as Value>::kind(),
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("The file to open"),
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
            Str::lit("depth"),
            <u64 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("d"),
                    long: Str::lit("depth"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("1")),
                },
                help: Str::lit("How deep to expand"),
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
            Str::lit("no_color"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("no-color"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Print without color"),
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

// Defined in std/cli/cli_tests.blood:41 as
//     @derive(cli.Command)
//     pub struct Grep {
//         @cli.Command(positional: true, help: "What to look for")
//         pattern: str,
//         @cli.Command(positional: true, help: "Files to search")
//         files: Vec<str>,
//         @cli.Command(short: "e", long: "regexp", help: "Another pattern")
//         extra: Vec<str>,
//         @cli.Command(short: "m", help: "Stop after this many")
//         max_count: Option<u64>,
//         @cli.Command(short: "i")
//         ignore_case: bool,
//         @cli.Command(short: "v")
//         invert: bool,
//     }
impl Command for Grep {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Grep, Usage> {
        let v2: Str = last(&texts(v0, v1, "pattern"));
        let v3: Vec<Str> = <Vec<Str> as Value>::read(texts(v0, v1, "files"))
            .map_err(|v3| invalid(v0, v1, "files", &v3.text, &v3.expected, &v3.detail))?;
        let v4: Vec<Str> = <Vec<Str> as Value>::read(texts(v0, v1, "extra"))
            .map_err(|v4| invalid(v0, v1, "extra", &v4.text, &v4.expected, &v4.detail))?;
        let v5: Option<u64> = <Option<u64> as Value>::read(texts(v0, v1, "max_count"))
            .map_err(|v5| invalid(v0, v1, "max_count", &v5.text, &v5.expected, &v5.detail))?;
        let v6: bool = <bool as Value>::read(texts(v0, v1, "ignore_case"))
            .map_err(|v6| invalid(v0, v1, "ignore_case", &v6.text, &v6.expected, &v6.detail))?;
        let v7: bool = <bool as Value>::read(texts(v0, v1, "invert"))
            .map_err(|v7| invalid(v0, v1, "invert", &v7.text, &v7.expected, &v7.detail))?;
        let v8: Grep = Grep {
            pattern: v2,
            files: v3,
            extra: v4,
            max_count: v5,
            ignore_case: v6,
            invert: v7,
        };
        Ok(v8)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("grep"),
            about: Str::lit(
                "Repeated and optional values: a list of positionals, a repeated option, a maybe.",
            ),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 6);
        arg(
            v0,
            v1,
            Str::lit("pattern"),
            <Str as Value>::kind(),
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("What to look for"),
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
            Str::lit("files"),
            <Vec<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Files to search"),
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
        arg(
            v0,
            v1,
            Str::lit("extra"),
            <Vec<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("e"),
                    long: Str::lit("regexp"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Another pattern"),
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
        arg(
            v0,
            v1,
            Str::lit("max_count"),
            <Option<u64> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("m"),
                    long: Str::lit("max-count"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Stop after this many"),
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
                choices: <Option<u64> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("ignore_case"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("i"),
                    long: Str::lit("ignore-case"),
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
            Str::lit("invert"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("v"),
                    long: Str::lit("invert"),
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

// Defined in std/cli/cli_tests.blood:58 as
//     @derive(cli.Command, Copy)
//     pub struct Signed {
//         @cli.Command(long: "stale", help: "Minutes a stream may age")
//         stale: Option<i64>,
//     }
impl Command for Signed {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Signed, Usage> {
        let v2: Option<i64> = <Option<i64> as Value>::read(texts(v0, v1, "stale"))
            .map_err(|v2| invalid(v0, v1, "stale", &v2.text, &v2.expected, &v2.detail))?;
        let v3: Signed = Signed { stale: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("signed"),
            about: Str::lit(
                "An optional signed value: the shape a `--stale MIN` flag takes at one declaration.",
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
            Str::lit("stale"),
            <Option<i64> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("stale"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Minutes a stream may age"),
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
                choices: <Option<i64> as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/cli_tests.blood:65 as
//     @derive(cli.Command)
//     pub struct Titled {
//         @cli.Command(long: "title", help: "A title")
//         title: Option<str>,
//     }
impl Command for Titled {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Titled, Usage> {
        let v2: Option<Str> = <Option<Str> as Value>::read(texts(v0, v1, "title"))
            .map_err(|v2| invalid(v0, v1, "title", &v2.text, &v2.expected, &v2.detail))?;
        let v3: Titled = Titled { title: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("titled"),
            about: Str::lit(
                "An option whose value may be empty: `--title \"\"` is a value given, not a flag.",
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
            Str::lit("title"),
            <Option<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("title"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("A title"),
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

// Defined in std/cli/cli_tests.blood:99 as
//     @derive(cli.Command, Copy)
//     pub struct Common {
//         @cli.Command(short: "v", help: "Say more")
//         verbose: bool,
//         @cli.Command(help: "When to color output", default: "auto")
//         color: cli.tests.Color,
//     }
impl Command for Common {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Common, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "verbose"))
            .map_err(|v2| invalid(v0, v1, "verbose", &v2.text, &v2.expected, &v2.detail))?;
        let v3: Color = <Color as Value>::read(texts(v0, v1, "color"))
            .map_err(|v3| invalid(v0, v1, "color", &v3.text, &v3.expected, &v3.detail))?;
        let v4: Common = Common {
            verbose: v2,
            color: v3,
        };
        Ok(v4)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("common"),
            about: Str::lit(
                "Options shared by commands, flattened into whichever command holds them.",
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
                help: Str::lit("Say more"),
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
            Str::lit("color"),
            <Color as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("color"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("auto")),
                },
                help: Str::lit("When to color output"),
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
                choices: <Color as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/cli_tests.blood:108 as
//     @derive(cli.Command)
//     pub enum Tool {
//         @cli.Command(help: "Serve the site")
//         Serve {
//             @cli.Command(short: "p", help: "Port to listen on", default: "8080")
//             port: u32,
//         },
//         @cli.Command(help: "Build it")
//         Build {
//             @cli.Command(positional: true, help: "What to build")
//             target: str,
//             @cli.Command(help: "Optimize")
//             release: bool,
//         },
//         @cli.Command(help: "Remove build output")
//         Clean,
//     }
impl Command for Tool {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Tool, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        if v3 == "serve" {
            let v4: u32 = <u32 as Value>::read(texts(v0, v2, "port"))
                .map_err(|v4| invalid(v0, v2, "port", &v4.text, &v4.expected, &v4.detail))?;
            Ok(Tool::Serve(v4))
        } else if v3 == "build" {
            let v4: Str = last(&texts(v0, v2, "target"));
            let v5: bool = <bool as Value>::read(texts(v0, v2, "release"))
                .map_err(|v5| invalid(v0, v2, "release", &v5.text, &v5.expected, &v5.detail))?;
            Ok(Tool::Build {
                target: v4,
                release: v5,
            })
        } else {
            Ok(Tool::Clean)
        }
    }
    fn header() -> Header {
        Header {
            name: Str::lit("tool"),
            about: Str::lit("Subcommands: each variant is one, and its fields are its options."),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 3);
        {
            let v2: CmdId = sub(v0, v1, Str::lit("serve"), Str::lit("Serve the site"));
            arg(
                v0,
                v2,
                Str::lit("port"),
                <u32 as Value>::kind(),
                Attrs {
                    role: ArgRole::Option {
                        short: Str::lit("p"),
                        long: Str::lit("port"),
                        aliases: Vec::new(),
                        last_wins: false,
                        arity: 1,
                        value_name: Str::new(),
                        default: Some(Str::lit("8080")),
                    },
                    help: Str::lit("Port to listen on"),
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
                    choices: <u32 as Value>::choices(),
                },
            );
        }
        {
            let v2: CmdId = sub(v0, v1, Str::lit("build"), Str::lit("Build it"));
            arg(
                v0,
                v2,
                Str::lit("target"),
                <Str as Value>::kind(),
                Attrs {
                    role: ArgRole::Positional {
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("What to build"),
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
                Str::lit("release"),
                <bool as Value>::kind(),
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("release"),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Optimize"),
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
            let v2: CmdId = sub(v0, v1, Str::lit("clean"), Str::lit("Remove build output"));
        }
    }
}

// Defined in std/cli/cli_tests.blood:126 as
//     @derive(cli.Command)
//     pub struct App {
//         common: cli.tests.Common,
//         tool: cli.tests.Tool,
//     }
impl Command for App {
    fn decode(v0: &Matches, v1: CmdId) -> Result<App, Usage> {
        let v2: Common = <Common as Command>::decode(v0, v1)?;
        let v3: Tool = <Tool as Command>::decode(v0, v1)?;
        let v4: App = App {
            common: v2,
            tool: v3,
        };
        Ok(v4)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("app"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        <Common as Command>::spec(v0, v1);
        <Tool as Command>::spec(v0, v1);
    }
}

// Defined in std/cli/cli_tests.blood:219 as
//     @derive(cli.Command, Copy)
//     pub struct Paint {
//         noColor: bool,
//     }
impl Command for Paint {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Paint, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "noColor"))
            .map_err(|v2| invalid(v0, v1, "noColor", &v2.text, &v2.expected, &v2.detail))?;
        let v3: Paint = Paint { noColor: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("paint"),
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
            Str::lit("noColor"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("no-color"),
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

// Defined in std/cli/cli_tests.blood:456 as
//     @derive(cli.Command, Copy)
//     pub struct Serve {
//         @cli.Command(short: "p", help: "Port to listen on")
//         port: cli.tests.Port,
//         @cli.Command(long: "code", help: "Status to answer with", default: "200")
//         status: cli.tests.Status,
//     }
impl Command for Serve {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Serve, Usage> {
        let v2: u16 = {
            let v2: u16 = <u16 as Value>::read(texts(v0, v1, "port"))
                .map_err(|v2| invalid(v0, v1, "port", &v2.text, &v2.expected, &v2.detail))?;
            if !(1 <= v2) {
                return Err(invalid(
                    v0,
                    v1,
                    "port",
                    &last(&texts(v0, v1, "port")),
                    "Port (1 <= self)",
                    "",
                ));
            } else {
                Port(v2)
            }
        };
        let v3: u16 = {
            let v3: u16 = <u16 as Value>::read(texts(v0, v1, "status"))
                .map_err(|v3| invalid(v0, v1, "status", &v3.text, &v3.expected, &v3.detail))?;
            if !(100 <= v3 && v3 <= 599) {
                return Err(invalid(
                    v0,
                    v1,
                    "status",
                    &last(&texts(v0, v1, "status")),
                    "Status (100 <= self && self <= 599)",
                    "",
                ));
            } else {
                Status(v3)
            }
        };
        let v4: Serve = Serve {
            port: v2,
            status: v3,
        };
        Ok(v4)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("serve"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        arg(
            v0,
            v1,
            Str::lit("port"),
            <u16 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("p"),
                    long: Str::lit("port"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Port to listen on"),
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
                choices: <u16 as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("status"),
            <u16 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("code"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("200")),
                },
                help: Str::lit("Status to answer with"),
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
                choices: <u16 as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/cli_tests.blood:492 as
//     @derive(cli.Command, Copy)
//     pub struct Once {
//         @cli.Command(positional: true, help: "How many times to run")
//         times: cli.tests.Tally,
//     }
impl Command for Once {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Once, Usage> {
        let v2: u64 = {
            let v2: u64 = <u64 as Value>::read(texts(v0, v1, "times"))
                .map_err(|v2| invalid(v0, v1, "times", &v2.text, &v2.expected, &v2.detail))?;
            if !(v2 >= 1) {
                return Err(invalid(
                    v0,
                    v1,
                    "times",
                    &last(&texts(v0, v1, "times")),
                    "Tally (self >= 1)",
                    "",
                ));
            } else {
                Tally(v2)
            }
        };
        let v3: Once = Once { times: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("once"),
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
            Str::lit("times"),
            <u64 as Value>::kind(),
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("How many times to run"),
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

// Defined in std/cli/cli_tests.blood:525 as
//     @derive(cli.Command)
//     pub fn tally_cmd(@cli.Command(short: "t", help: "How many times") times: cli.tests.Tally) -> u8 {
//         let raw: u64 = times
//         if raw > 1 { 1 } else { 0 }
//     }
pub fn Command_for_tally_cmd() -> u8 {
    {
        let _layer_2 = rt::sys::SystemEnv::provide();
        let _layer_3 = rt::sys::SystemStdio::provide();

        match 'try_1: {
            let mut v0: Spec = root(
                Str::lit("tally-cmd"),
                Str::lit(
                    "The fn-target case (b2516): a function's parameters become its options, so a refined",
                ),
            );
            let v1: CmdId = ROOT_CMD;
            buf_reserve(&mut v0.args, 1);
            arg(
                &mut v0,
                v1,
                Str::lit("times"),
                <u64 as Value>::kind(),
                Attrs {
                    role: ArgRole::Option {
                        short: Str::lit("t"),
                        long: Str::lit("times"),
                        aliases: Vec::new(),
                        last_wins: false,
                        arity: 1,
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("How many times"),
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
            let v2: Matches = match match_env_bytes(v0) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let v3: u64 = {
                let v3: u64 = match <u64 as Value>::read(texts(&v2, v1, "times")) {
                    Ok(v) => v,
                    Err(v3) => {
                        break 'try_1 Err(invalid(
                            &v2,
                            v1,
                            "times",
                            &v3.text,
                            &v3.expected,
                            &v3.detail,
                        ));
                    }
                };
                if !(v3 >= 1) {
                    break 'try_1 Err(invalid(
                        &v2,
                        v1,
                        "times",
                        &last(&texts(&v2, v1, "times")),
                        "Tally (self >= 1)",
                        "",
                    ));
                } else {
                    Tally(v3)
                }
            };
            Ok(tally_cmd(v3))
        } {
            Ok(v) => v,
            Err(v0) => report(v0),
        }
    }
}

// Defined in std/cli/cli_tests.blood:533 as
//     @derive(cli.Command)
//     pub enum Viewer {
//         @cli.Command(root: true, help: "Browse code on a terminal, or drive the viewer used last.")
//         Browse {
//             @cli.Command(positional: true, help: "The index or folder to open")
//             index: Option<str>,
//             @cli.Command(short: "s", help: "Run every motion N times slower")
//             slow: Option<u64>,
//         },
//         @cli.Command(help: "Open DEF")
//         Open {
//             @cli.Command(positional: true, help: "The definition")
//             def: str,
//             @cli.Command(short: "l", help: "Its line N")
//             line: Option<u64>,
//         },
//         @cli.Command(help: "Pin TEXT beside DEF")
//         Note {
//             @cli.Command(positional: true, help: "The definition")
//             def: str,
//             @cli.Command(positional: true, help: "The note")
//             text: str,
//             @cli.Command(short: "l", help: "Its line N")
//             line: Option<u64>,
//         },
//         @cli.Command(help: "Remove pointers and notes")
//         Clear,
//     }
impl Command for Viewer {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Viewer, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        if is_default_cmd(v0, v2) {
            let v4: Option<Str> = <Option<Str> as Value>::read(texts(v0, v2, "index"))
                .map_err(|v4| invalid(v0, v2, "index", &v4.text, &v4.expected, &v4.detail))?;
            let v5: Option<u64> = <Option<u64> as Value>::read(texts(v0, v2, "slow"))
                .map_err(|v5| invalid(v0, v2, "slow", &v5.text, &v5.expected, &v5.detail))?;
            Ok(Viewer::Browse {
                index: v4,
                slow: v5,
            })
        } else if v3 == "open" {
            let v4: Str = last(&texts(v0, v2, "def"));
            let v5: Option<u64> = <Option<u64> as Value>::read(texts(v0, v2, "line"))
                .map_err(|v5| invalid(v0, v2, "line", &v5.text, &v5.expected, &v5.detail))?;
            Ok(Viewer::Open { def: v4, line: v5 })
        } else if v3 == "note" {
            let v4: Str = last(&texts(v0, v2, "def"));
            let v5: Str = last(&texts(v0, v2, "text"));
            let v6: Option<u64> = <Option<u64> as Value>::read(texts(v0, v2, "line"))
                .map_err(|v6| invalid(v0, v2, "line", &v6.text, &v6.expected, &v6.detail))?;
            Ok(Viewer::Note {
                def: v4,
                text: v5,
                line: v6,
            })
        } else {
            Ok(Viewer::Clear)
        }
    }
    fn header() -> Header {
        Header {
            name: Str::lit("viewer"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 7);
        {
            let v2: CmdId = default_sub(
                v0,
                v1,
                Str::lit("Browse code on a terminal, or drive the viewer used last."),
            );
            arg(
                v0,
                v2,
                Str::lit("index"),
                <Option<Str> as Value>::kind(),
                Attrs {
                    role: ArgRole::Positional {
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("The index or folder to open"),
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
                v2,
                Str::lit("slow"),
                <Option<u64> as Value>::kind(),
                Attrs {
                    role: ArgRole::Option {
                        short: Str::lit("s"),
                        long: Str::lit("slow"),
                        aliases: Vec::new(),
                        last_wins: false,
                        arity: 1,
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("Run every motion N times slower"),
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
                    choices: <Option<u64> as Value>::choices(),
                },
            );
        }
        {
            let v2: CmdId = sub(v0, v1, Str::lit("open"), Str::lit("Open DEF"));
            arg(
                v0,
                v2,
                Str::lit("def"),
                <Str as Value>::kind(),
                Attrs {
                    role: ArgRole::Positional {
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("The definition"),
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
                Str::lit("line"),
                <Option<u64> as Value>::kind(),
                Attrs {
                    role: ArgRole::Option {
                        short: Str::lit("l"),
                        long: Str::lit("line"),
                        aliases: Vec::new(),
                        last_wins: false,
                        arity: 1,
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("Its line N"),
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
                    choices: <Option<u64> as Value>::choices(),
                },
            );
        }
        {
            let v2: CmdId = sub(v0, v1, Str::lit("note"), Str::lit("Pin TEXT beside DEF"));
            arg(
                v0,
                v2,
                Str::lit("def"),
                <Str as Value>::kind(),
                Attrs {
                    role: ArgRole::Positional {
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("The definition"),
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
                Str::lit("text"),
                <Str as Value>::kind(),
                Attrs {
                    role: ArgRole::Positional {
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("The note"),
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
                Str::lit("line"),
                <Option<u64> as Value>::kind(),
                Attrs {
                    role: ArgRole::Option {
                        short: Str::lit("l"),
                        long: Str::lit("line"),
                        aliases: Vec::new(),
                        last_wins: false,
                        arity: 1,
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("Its line N"),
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
                    choices: <Option<u64> as Value>::choices(),
                },
            );
        }
        {
            let v2: CmdId = sub(
                v0,
                v1,
                Str::lit("clear"),
                Str::lit("Remove pointers and notes"),
            );
        }
    }
}

// Defined in std/cli/cli_tests.blood:562 as
//     @derive(cli.Command)
//     pub struct SharedViewer {
//         common: cli.tests.Common,
//         cmd: cli.tests.Viewer,
//     }
impl Command for SharedViewer {
    fn decode(v0: &Matches, v1: CmdId) -> Result<SharedViewer, Usage> {
        let v2: Common = <Common as Command>::decode(v0, v1)?;
        let v3: Viewer = <Viewer as Command>::decode(v0, v1)?;
        let v4: SharedViewer = SharedViewer {
            common: v2,
            cmd: v3,
        };
        Ok(v4)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("shared-viewer"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        <Common as Command>::spec(v0, v1);
        <Viewer as Command>::spec(v0, v1);
    }
}

// Defined in std/cli/cli_tests.blood:705 as
//     @derive(cli.Command)
//     pub struct Numbers {
//         @cli.Command(short: "n")
//         offset: i64,
//         @cli.Command(short: "p", default: "0")
//         port: u16,
//         @cli.Command(short: "t")
//         tags: Vec<u64>,
//         @cli.Command(short: "l")
//         label: Option<str>,
//     }
impl Command for Numbers {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Numbers, Usage> {
        let v2: i64 = <i64 as Value>::read(texts(v0, v1, "offset"))
            .map_err(|v2| invalid(v0, v1, "offset", &v2.text, &v2.expected, &v2.detail))?;
        let v3: u16 = <u16 as Value>::read(texts(v0, v1, "port"))
            .map_err(|v3| invalid(v0, v1, "port", &v3.text, &v3.expected, &v3.detail))?;
        let v4: Vec<u64> = <Vec<u64> as Value>::read(texts(v0, v1, "tags"))
            .map_err(|v4| invalid(v0, v1, "tags", &v4.text, &v4.expected, &v4.detail))?;
        let v5: Option<Str> = <Option<Str> as Value>::read(texts(v0, v1, "label"))
            .map_err(|v5| invalid(v0, v1, "label", &v5.text, &v5.expected, &v5.detail))?;
        let v6: Numbers = Numbers {
            offset: v2,
            port: v3,
            tags: v4,
            label: v5,
        };
        Ok(v6)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("numbers"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 4);
        arg(
            v0,
            v1,
            Str::lit("offset"),
            <i64 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("n"),
                    long: Str::lit("offset"),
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
                choices: <i64 as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("port"),
            <u16 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("p"),
                    long: Str::lit("port"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("0")),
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
                choices: <u16 as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("tags"),
            <Vec<u64> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("t"),
                    long: Str::lit("tags"),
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
                choices: <Vec<u64> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("label"),
            <Option<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("l"),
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
                choices: <Option<Str> as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/cli_tests.blood:758 as
//     @derive(cli.Command)
//     pub struct ToggleSpec {
//         @cli.Command(short: "H") hidden: cli.Toggle,
//         @cli.Command(default: "auto") mode: std.sys.ColorMode,
//         html: bool,
//         ansi: bool,
//         color: Vec<std.sys.ColorMode>,
//     }
impl Command for ToggleSpec {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ToggleSpec, Usage> {
        let v2: Toggle = <Toggle as Value>::read(texts(v0, v1, "hidden"))
            .map_err(|v2| invalid(v0, v1, "hidden", &v2.text, &v2.expected, &v2.detail))?;
        let v3: ColorMode = <ColorMode as Value>::read(texts(v0, v1, "mode"))
            .map_err(|v3| invalid(v0, v1, "mode", &v3.text, &v3.expected, &v3.detail))?;
        let v4: bool = <bool as Value>::read(texts(v0, v1, "html"))
            .map_err(|v4| invalid(v0, v1, "html", &v4.text, &v4.expected, &v4.detail))?;
        let v5: bool = <bool as Value>::read(texts(v0, v1, "ansi"))
            .map_err(|v5| invalid(v0, v1, "ansi", &v5.text, &v5.expected, &v5.detail))?;
        let v6: Vec<ColorMode> = <Vec<ColorMode> as Value>::read(texts(v0, v1, "color"))
            .map_err(|v6| invalid(v0, v1, "color", &v6.text, &v6.expected, &v6.detail))?;
        let v7: ToggleSpec = ToggleSpec {
            hidden: v2,
            mode: v3,
            html: v4,
            ansi: v5,
            color: v6,
        };
        Ok(v7)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("toggle-spec"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 5);
        arg(
            v0,
            v1,
            Str::lit("hidden"),
            <Toggle as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("H"),
                    long: Str::lit("hidden"),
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
                choices: <Toggle as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("mode"),
            <ColorMode as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("mode"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("auto")),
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
                choices: <ColorMode as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("html"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("html"),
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
            Str::lit("ansi"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("ansi"),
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
            Str::lit("color"),
            <Vec<ColorMode> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("color"),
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
                choices: <Vec<ColorMode> as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/cli_tests.blood:795 as
//     @derive(cli.Command)
//     pub struct ReplaceCmd {
//         @cli.Command(short: "n", last_wins: true, default: "0", help: "Cap replacements")
//         max_replacements: u64,
//         @cli.Command(short: "c", last_wins: true, default: "auto", help: "Color mode")
//         color: std.sys.ColorMode,
//         @cli.Command(short: "l", last_wins: true)
//         label: Option<str>,
//         @cli.Command(short: "s")
//         strict_once: Option<u64>,
//         @cli.Command(positional: true)
//         find: str,
//         @cli.Command(positional: true)
//         repl: str,
//     }
impl Command for ReplaceCmd {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ReplaceCmd, Usage> {
        let v2: u64 = <u64 as Value>::read(texts(v0, v1, "max_replacements")).map_err(|v2| {
            invalid(
                v0,
                v1,
                "max_replacements",
                &v2.text,
                &v2.expected,
                &v2.detail,
            )
        })?;
        let v3: ColorMode = <ColorMode as Value>::read(texts(v0, v1, "color"))
            .map_err(|v3| invalid(v0, v1, "color", &v3.text, &v3.expected, &v3.detail))?;
        let v4: Option<Str> = <Option<Str> as Value>::read(texts(v0, v1, "label"))
            .map_err(|v4| invalid(v0, v1, "label", &v4.text, &v4.expected, &v4.detail))?;
        let v5: Option<u64> = <Option<u64> as Value>::read(texts(v0, v1, "strict_once"))
            .map_err(|v5| invalid(v0, v1, "strict_once", &v5.text, &v5.expected, &v5.detail))?;
        let v6: Str = last(&texts(v0, v1, "find"));
        let v7: Str = last(&texts(v0, v1, "repl"));
        let v8: ReplaceCmd = ReplaceCmd {
            max_replacements: v2,
            color: v3,
            label: v4,
            strict_once: v5,
            find: v6,
            repl: v7,
        };
        Ok(v8)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("replace-cmd"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 6);
        arg(
            v0,
            v1,
            Str::lit("max_replacements"),
            <u64 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("n"),
                    long: Str::lit("max-replacements"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("0")),
                },
                help: Str::lit("Cap replacements"),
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
            Str::lit("color"),
            <ColorMode as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("c"),
                    long: Str::lit("color"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("auto")),
                },
                help: Str::lit("Color mode"),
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
        arg(
            v0,
            v1,
            Str::lit("label"),
            <Option<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("l"),
                    long: Str::lit("label"),
                    aliases: Vec::new(),
                    last_wins: true,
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
                choices: <Option<Str> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("strict_once"),
            <Option<u64> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("s"),
                    long: Str::lit("strict-once"),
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
                choices: <Option<u64> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("find"),
            <Str as Value>::kind(),
            Attrs {
                role: ArgRole::Positional {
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
            Str::lit("repl"),
            <Str as Value>::kind(),
            Attrs {
                role: ArgRole::Positional {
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
    }
}

// Defined in std/cli/cli_tests.blood:811 as
//     @derive(cli.Command)
//     pub struct ShadowVersionCmd {
//         @cli.Command(short: "V")
//         verbose: bool,
//         @cli.Command(positional: true)
//         target: str,
//     }
impl Command for ShadowVersionCmd {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ShadowVersionCmd, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "verbose"))
            .map_err(|v2| invalid(v0, v1, "verbose", &v2.text, &v2.expected, &v2.detail))?;
        let v3: Str = last(&texts(v0, v1, "target"));
        let v4: ShadowVersionCmd = ShadowVersionCmd {
            verbose: v2,
            target: v3,
        };
        Ok(v4)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("shadow-version-cmd"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        arg(
            v0,
            v1,
            Str::lit("verbose"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("V"),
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
            Str::lit("target"),
            <Str as Value>::kind(),
            Attrs {
                role: ArgRole::Positional {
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
    }
}

// Defined in std/cli/cli_tests.blood:1123 as
//     @derive(cli.Command)
//     pub struct SearchCli {
//         @cli.Command(short: "u", count: true, help: "Reduce filtering")
//         unrestricted: u8,
//         @cli.Command(short: "v", count: true, help: "Increase verbosity")
//         verbose: u64,
//         @cli.Command(short: "w", count: true)
//         wide16: u16,
//         @cli.Command(short: "q", count: true)
//         quiet32: u32,
//         @cli.Command(short: "i")
//         ignore_case: bool,
//         @cli.Command(short: "a")
//         all_files: bool,
//         @cli.Command(short: "b")
//         binary: bool,
//         @cli.Command(short: "c")
//         count_only: bool,
//         @cli.Command(short: ".")
//         hidden_dot: bool,
//         @cli.Command(short: "0")
//         nul_sep: bool,
//         @cli.Command(short: "é", long: "café", negatable: true, help: "Accented toggle")
//         cafe: bool,
//         @cli.Command(short: "j", last_wins: true, default: "1", value_name: "NUM", help: "Worker threads")
//         threads: u64,
//         @cli.Command(short: "d", last_wins: true, value_name: "DEPTH")
//         max_depth: Option<u64>,
//         @cli.Command(short: "n", last_wins: true, value_name: "OFF")
//         offset: Option<i64>,
//         @cli.Command(short: "k", last_wins: true, default: "0", value_name: "BYTE")
//         byte_limit: u8,
//         @cli.Command(short: "E", value_name: "GLOB", help: "Exclude glob")
//         exclude: Vec<str>,
//         @cli.Command(short: "s", last_wins: true, value_name: "TEXT")
//         sep: Option<str>,
//         @cli.Command(short: "H", negatable: true, help: "Show file heading")
//         heading: bool,
//         @cli.Command(negatable: true, default: "true", help: "Show line numbers")
//         line_number: bool,
//         @cli.Command(default: "false", help: "Explicit false default")
//         opt_in: bool,
//         @cli.Command(short: "T", negatable: true, default: "true", help: "Toggle pair")
//         color_toggle: cli.Toggle,
//         @cli.Command(positional: true, value_name: "ITEM")
//         items: Vec<str>,
//     }
impl Command for SearchCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<SearchCli, Usage> {
        let v2: u8 = count_u8(v0, v1, "unrestricted");
        let v3: u64 = count_hits(v0, v1, "verbose");
        let v4: u16 = count_u16(v0, v1, "wide16");
        let v5: u32 = count_u32(v0, v1, "quiet32");
        let v6: bool = <bool as Value>::read(texts(v0, v1, "ignore_case"))
            .map_err(|v6| invalid(v0, v1, "ignore_case", &v6.text, &v6.expected, &v6.detail))?;
        let v7: bool = <bool as Value>::read(texts(v0, v1, "all_files"))
            .map_err(|v7| invalid(v0, v1, "all_files", &v7.text, &v7.expected, &v7.detail))?;
        let v8: bool = <bool as Value>::read(texts(v0, v1, "binary"))
            .map_err(|v8| invalid(v0, v1, "binary", &v8.text, &v8.expected, &v8.detail))?;
        let v9: bool = <bool as Value>::read(texts(v0, v1, "count_only"))
            .map_err(|v9| invalid(v0, v1, "count_only", &v9.text, &v9.expected, &v9.detail))?;
        let v10: bool = <bool as Value>::read(texts(v0, v1, "hidden_dot"))
            .map_err(|v10| invalid(v0, v1, "hidden_dot", &v10.text, &v10.expected, &v10.detail))?;
        let v11: bool = <bool as Value>::read(texts(v0, v1, "nul_sep"))
            .map_err(|v11| invalid(v0, v1, "nul_sep", &v11.text, &v11.expected, &v11.detail))?;
        let v12: bool = <bool as Value>::read(texts(v0, v1, "cafe"))
            .map_err(|v12| invalid(v0, v1, "cafe", &v12.text, &v12.expected, &v12.detail))?;
        let v13: u64 = <u64 as Value>::read(texts(v0, v1, "threads"))
            .map_err(|v13| invalid(v0, v1, "threads", &v13.text, &v13.expected, &v13.detail))?;
        let v14: Option<u64> = <Option<u64> as Value>::read(texts(v0, v1, "max_depth"))
            .map_err(|v14| invalid(v0, v1, "max_depth", &v14.text, &v14.expected, &v14.detail))?;
        let v15: Option<i64> = <Option<i64> as Value>::read(texts(v0, v1, "offset"))
            .map_err(|v15| invalid(v0, v1, "offset", &v15.text, &v15.expected, &v15.detail))?;
        let v16: u8 = <u8 as Value>::read(texts(v0, v1, "byte_limit"))
            .map_err(|v16| invalid(v0, v1, "byte_limit", &v16.text, &v16.expected, &v16.detail))?;
        let v17: Vec<Str> = <Vec<Str> as Value>::read(texts(v0, v1, "exclude"))
            .map_err(|v17| invalid(v0, v1, "exclude", &v17.text, &v17.expected, &v17.detail))?;
        let v18: Option<Str> = <Option<Str> as Value>::read(texts(v0, v1, "sep"))
            .map_err(|v18| invalid(v0, v1, "sep", &v18.text, &v18.expected, &v18.detail))?;
        let v19: bool = <bool as Value>::read(texts(v0, v1, "heading"))
            .map_err(|v19| invalid(v0, v1, "heading", &v19.text, &v19.expected, &v19.detail))?;
        let v20: bool = <bool as Value>::read(texts(v0, v1, "line_number"))
            .map_err(|v20| invalid(v0, v1, "line_number", &v20.text, &v20.expected, &v20.detail))?;
        let v21: bool = <bool as Value>::read(texts(v0, v1, "opt_in"))
            .map_err(|v21| invalid(v0, v1, "opt_in", &v21.text, &v21.expected, &v21.detail))?;
        let v22: Toggle =
            <Toggle as Value>::read(texts(v0, v1, "color_toggle")).map_err(|v22| {
                invalid(
                    v0,
                    v1,
                    "color_toggle",
                    &v22.text,
                    &v22.expected,
                    &v22.detail,
                )
            })?;
        let v23: Vec<Str> = <Vec<Str> as Value>::read(texts(v0, v1, "items"))
            .map_err(|v23| invalid(v0, v1, "items", &v23.text, &v23.expected, &v23.detail))?;
        let v24: SearchCli = SearchCli {
            unrestricted: v2,
            verbose: v3,
            wide16: v4,
            quiet32: v5,
            ignore_case: v6,
            all_files: v7,
            binary: v8,
            count_only: v9,
            hidden_dot: v10,
            nul_sep: v11,
            cafe: v12,
            threads: v13,
            max_depth: v14,
            offset: v15,
            byte_limit: v16,
            exclude: v17,
            sep: v18,
            heading: v19,
            line_number: v20,
            opt_in: v21,
            color_toggle: v22,
            items: v23,
        };
        Ok(v24)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("search-cli"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 22);
        arg(
            v0,
            v1,
            Str::lit("unrestricted"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Count {
                    short: Str::lit("u"),
                    long: Str::lit("unrestricted"),
                    aliases: Vec::new(),
                },
                help: Str::lit("Reduce filtering"),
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
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("verbose"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Count {
                    short: Str::lit("v"),
                    long: Str::lit("verbose"),
                    aliases: Vec::new(),
                },
                help: Str::lit("Increase verbosity"),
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
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("wide16"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Count {
                    short: Str::lit("w"),
                    long: Str::lit("wide16"),
                    aliases: Vec::new(),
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
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("quiet32"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Count {
                    short: Str::lit("q"),
                    long: Str::lit("quiet32"),
                    aliases: Vec::new(),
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
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("ignore_case"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("i"),
                    long: Str::lit("ignore-case"),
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
            Str::lit("all_files"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("a"),
                    long: Str::lit("all-files"),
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
            Str::lit("binary"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("b"),
                    long: Str::lit("binary"),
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
            Str::lit("count_only"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("c"),
                    long: Str::lit("count-only"),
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
            Str::lit("hidden_dot"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("."),
                    long: Str::lit("hidden-dot"),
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
            Str::lit("nul_sep"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("0"),
                    long: Str::lit("nul-sep"),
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
            Str::lit("cafe"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("\u{e9}"),
                    long: Str::lit("caf\u{e9}"),
                    aliases: Vec::new(),
                    negatable: true,
                    default: None,
                },
                help: Str::lit("Accented toggle"),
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
            Str::lit("threads"),
            <u64 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("j"),
                    long: Str::lit("threads"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::lit("NUM"),
                    default: Some(Str::lit("1")),
                },
                help: Str::lit("Worker threads"),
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
            Str::lit("max_depth"),
            <Option<u64> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("d"),
                    long: Str::lit("max-depth"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::lit("DEPTH"),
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
                choices: <Option<u64> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("offset"),
            <Option<i64> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("n"),
                    long: Str::lit("offset"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::lit("OFF"),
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
                choices: <Option<i64> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("byte_limit"),
            <u8 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("k"),
                    long: Str::lit("byte-limit"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::lit("BYTE"),
                    default: Some(Str::lit("0")),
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
                choices: <u8 as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("exclude"),
            <Vec<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("E"),
                    long: Str::lit("exclude"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("GLOB"),
                    default: None,
                },
                help: Str::lit("Exclude glob"),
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
        arg(
            v0,
            v1,
            Str::lit("sep"),
            <Option<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("s"),
                    long: Str::lit("sep"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 1,
                    value_name: Str::lit("TEXT"),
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
                choices: <Option<Str> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("heading"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("H"),
                    long: Str::lit("heading"),
                    aliases: Vec::new(),
                    negatable: true,
                    default: None,
                },
                help: Str::lit("Show file heading"),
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
            Str::lit("line_number"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("line-number"),
                    aliases: Vec::new(),
                    negatable: true,
                    default: Some(Str::lit("true")),
                },
                help: Str::lit("Show line numbers"),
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
            Str::lit("opt_in"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("opt-in"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Explicit false default"),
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
            Str::lit("color_toggle"),
            <Toggle as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("T"),
                    long: Str::lit("color-toggle"),
                    aliases: Vec::new(),
                    negatable: true,
                    default: Some(Str::lit("true")),
                },
                help: Str::lit("Toggle pair"),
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
                choices: <Toggle as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("items"),
            <Vec<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("ITEM"),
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

// Defined in std/cli/cli_tests.blood:1171 as
//     @derive(cli.Command, Copy)
//     pub struct RefinedCountCli {
//         @cli.Command(short: "v", count: true)
//         level: cli.tests.Verbosity,
//     }
impl Command for RefinedCountCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<RefinedCountCli, Usage> {
        let v2: u8 = {
            let v2: u8 = count_u8(v0, v1, "level");
            if !(v2 <= 3) {
                return Err(invalid(
                    v0,
                    v1,
                    "level",
                    &rt::shown_text(&count_hits(v0, v1, "level")),
                    "Verbosity (self <= 3)",
                    "",
                ));
            } else {
                Verbosity(v2)
            }
        };
        let v3: RefinedCountCli = RefinedCountCli { level: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("refined-count-cli"),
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
            Str::lit("level"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Count {
                    short: Str::lit("v"),
                    long: Str::lit("level"),
                    aliases: Vec::new(),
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
                choices: Vec::new(),
            },
        );
    }
}

// Defined in std/cli/cli_tests.blood:1177 as
//     @derive(cli.Command)
//     pub fn count_fn_cmd(
//         @cli.Command(short: "u", count: true) unrestricted: u8,
//         @cli.Command(negatable: true, default: "true") heading: bool,
//     ) -> u8 {
//         if heading { unrestricted } else { 0u8 }
//     }
pub fn Command_for_count_fn_cmd() -> u8 {
    {
        let _layer_5 = rt::sys::SystemEnv::provide();
        let _layer_6 = rt::sys::SystemStdio::provide();

        match 'try_4: {
            let mut v0: Spec = root(Str::lit("count-fn-cmd"), Str::new());
            let v1: CmdId = ROOT_CMD;
            buf_reserve(&mut v0.args, 2);
            arg(
                &mut v0,
                v1,
                Str::lit("unrestricted"),
                Kind::Flag,
                Attrs {
                    role: ArgRole::Count {
                        short: Str::lit("u"),
                        long: Str::lit("unrestricted"),
                        aliases: Vec::new(),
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
                    choices: Vec::new(),
                },
            );
            arg(
                &mut v0,
                v1,
                Str::lit("heading"),
                <bool as Value>::kind(),
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("heading"),
                        aliases: Vec::new(),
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
            let v2: Matches = match match_env_bytes(v0) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            let v3: u8 = count_u8(&v2, v1, "unrestricted");
            let v4: bool = match <bool as Value>::read(texts(&v2, v1, "heading")) {
                Ok(v) => v,
                Err(v4) => {
                    break 'try_4 Err(invalid(
                        &v2,
                        v1,
                        "heading",
                        &v4.text,
                        &v4.expected,
                        &v4.detail,
                    ));
                }
            };
            Ok(count_fn_cmd(v3, v4))
        } {
            Ok(v) => v,
            Err(v0) => report(v0),
        }
    }
}

// Defined in std/cli/cli_tests.blood:1185 as
//     @derive(cli.Command, Copy)
//     pub struct ShadowHelpShort {
//         @cli.Command(short: "h", help: "Human readable")
//         human: bool,
//         @cli.Command(short: "a", help: "All entries")
//         all: bool,
//     }
impl Command for ShadowHelpShort {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ShadowHelpShort, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "human"))
            .map_err(|v2| invalid(v0, v1, "human", &v2.text, &v2.expected, &v2.detail))?;
        let v3: bool = <bool as Value>::read(texts(v0, v1, "all"))
            .map_err(|v3| invalid(v0, v1, "all", &v3.text, &v3.expected, &v3.detail))?;
        let v4: ShadowHelpShort = ShadowHelpShort { human: v2, all: v3 };
        Ok(v4)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("shadow-help-short"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        arg(
            v0,
            v1,
            Str::lit("human"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("h"),
                    long: Str::lit("human"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Human readable"),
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
            Str::lit("all"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("a"),
                    long: Str::lit("all"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("All entries"),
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

// Defined in std/cli/cli_tests.blood:1193 as
//     @derive(cli.Command, Copy)
//     pub struct ShadowHelpBoth {
//         @cli.Command(short: "h", help: "Custom help flag")
//         help: bool,
//     }
impl Command for ShadowHelpBoth {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ShadowHelpBoth, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "help"))
            .map_err(|v2| invalid(v0, v1, "help", &v2.text, &v2.expected, &v2.detail))?;
        let v3: ShadowHelpBoth = ShadowHelpBoth { help: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("shadow-help-both"),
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
            Str::lit("help"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("h"),
                    long: Str::lit("help"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Custom help flag"),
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

// Defined in std/cli/cli_tests.blood:1201 as
//     @derive(cli.Command)
//     pub enum ShadowRootHelp {
//         @cli.Command(root: true, help: "Run")
//         Run {
//             @cli.Command(short: "h", help: "Human sizes")
//             human: bool,
//             @cli.Command(short: "a", help: "All")
//             all: bool,
//         },
//         @cli.Command(help: "Clear")
//         Clear,
//     }
impl Command for ShadowRootHelp {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ShadowRootHelp, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        if is_default_cmd(v0, v2) {
            let v4: bool = <bool as Value>::read(texts(v0, v2, "human"))
                .map_err(|v4| invalid(v0, v2, "human", &v4.text, &v4.expected, &v4.detail))?;
            let v5: bool = <bool as Value>::read(texts(v0, v2, "all"))
                .map_err(|v5| invalid(v0, v2, "all", &v5.text, &v5.expected, &v5.detail))?;
            Ok(ShadowRootHelp::Run { human: v4, all: v5 })
        } else {
            Ok(ShadowRootHelp::Clear)
        }
    }
    fn header() -> Header {
        Header {
            name: Str::lit("shadow-root-help"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        {
            let v2: CmdId = default_sub(v0, v1, Str::lit("Run"));
            arg(
                v0,
                v2,
                Str::lit("human"),
                <bool as Value>::kind(),
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::lit("h"),
                        long: Str::lit("human"),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Human sizes"),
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
                v2,
                Str::lit("all"),
                <bool as Value>::kind(),
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::lit("a"),
                        long: Str::lit("all"),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("All"),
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
            let v2: CmdId = sub(v0, v1, Str::lit("clear"), Str::lit("Clear"));
        }
    }
}

// Defined in std/cli/cli_tests.blood:1214 as
//     @derive(cli.Command, Copy)
//     pub struct NegParent {
//         @cli.Command(negatable: true)
//         color: bool,
//         no_cache: bool,
//     }
impl Command for NegParent {
    fn decode(v0: &Matches, v1: CmdId) -> Result<NegParent, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "color"))
            .map_err(|v2| invalid(v0, v1, "color", &v2.text, &v2.expected, &v2.detail))?;
        let v3: bool = <bool as Value>::read(texts(v0, v1, "no_cache"))
            .map_err(|v3| invalid(v0, v1, "no_cache", &v3.text, &v3.expected, &v3.detail))?;
        let v4: NegParent = NegParent {
            color: v2,
            no_cache: v3,
        };
        Ok(v4)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("neg-parent"),
            about: Str::new(),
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
            Str::lit("no_cache"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("no-cache"),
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

// Defined in std/cli/cli_tests.blood:1221 as
//     @derive(cli.Command, Copy)
//     pub enum NegSub {
//         OverrideDirect { no_color: bool },
//         OverrideNeg { @cli.Command(negatable: true) cache: bool },
//     }
impl Command for NegSub {
    fn decode(v0: &Matches, v1: CmdId) -> Result<NegSub, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        if v3 == "override-direct" {
            let v4: bool = <bool as Value>::read(texts(v0, v2, "no_color"))
                .map_err(|v4| invalid(v0, v2, "no_color", &v4.text, &v4.expected, &v4.detail))?;
            Ok(NegSub::OverrideDirect(v4))
        } else {
            let v4: bool = <bool as Value>::read(texts(v0, v2, "cache"))
                .map_err(|v4| invalid(v0, v2, "cache", &v4.text, &v4.expected, &v4.detail))?;
            Ok(NegSub::OverrideNeg(v4))
        }
    }
    fn header() -> Header {
        Header {
            name: Str::lit("neg-sub"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        {
            let v2: CmdId = sub(v0, v1, Str::lit("override-direct"), Str::new());
            arg(
                v0,
                v2,
                Str::lit("no_color"),
                <bool as Value>::kind(),
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("no-color"),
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
            let v2: CmdId = sub(v0, v1, Str::lit("override-neg"), Str::new());
            arg(
                v0,
                v2,
                Str::lit("cache"),
                <bool as Value>::kind(),
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("cache"),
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
}

// Defined in std/cli/cli_tests.blood:1227 as
//     @derive(cli.Command, Copy)
//     pub struct NegApp {
//         parent: cli.tests.NegParent,
//         sub: cli.tests.NegSub,
//     }
impl Command for NegApp {
    fn decode(v0: &Matches, v1: CmdId) -> Result<NegApp, Usage> {
        let v2: NegParent = <NegParent as Command>::decode(v0, v1)?;
        let v3: NegSub = <NegSub as Command>::decode(v0, v1)?;
        let v4: NegApp = NegApp {
            parent: v2,
            sub: v3,
        };
        Ok(v4)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("neg-app"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        <NegParent as Command>::spec(v0, v1);
        <NegSub as Command>::spec(v0, v1);
    }
}

// Defined in std/cli/cli_tests.blood:1233 as
//     @derive(cli.Command, Copy)
//     pub struct NegPosI64 {
//         @cli.Command(positional: true)
//         val: i64,
//     }
impl Command for NegPosI64 {
    fn decode(v0: &Matches, v1: CmdId) -> Result<NegPosI64, Usage> {
        let v2: i64 = <i64 as Value>::read(texts(v0, v1, "val"))
            .map_err(|v2| invalid(v0, v1, "val", &v2.text, &v2.expected, &v2.detail))?;
        let v3: NegPosI64 = NegPosI64 { val: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("neg-pos-i64"),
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
            Str::lit("val"),
            <i64 as Value>::kind(),
            Attrs {
                role: ArgRole::Positional {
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
                choices: <i64 as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/cli_tests.blood:1239 as
//     @derive(cli.Command, Copy)
//     pub enum RootCountEnum {
//         @cli.Command(root: true)
//         Run {
//             @cli.Command(short: "u", count: true)
//             unrestricted: u8,
//             @cli.Command(negatable: true)
//             wrap: bool,
//         },
//         Clear,
//     }
impl Command for RootCountEnum {
    fn decode(v0: &Matches, v1: CmdId) -> Result<RootCountEnum, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        if is_default_cmd(v0, v2) {
            let v4: u8 = count_u8(v0, v2, "unrestricted");
            let v5: bool = <bool as Value>::read(texts(v0, v2, "wrap"))
                .map_err(|v5| invalid(v0, v2, "wrap", &v5.text, &v5.expected, &v5.detail))?;
            Ok(RootCountEnum::Run {
                unrestricted: v4,
                wrap: v5,
            })
        } else {
            Ok(RootCountEnum::Clear)
        }
    }
    fn header() -> Header {
        Header {
            name: Str::lit("root-count-enum"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        {
            let v2: CmdId = default_sub(v0, v1, Str::new());
            arg(
                v0,
                v2,
                Str::lit("unrestricted"),
                Kind::Flag,
                Attrs {
                    role: ArgRole::Count {
                        short: Str::lit("u"),
                        long: Str::lit("unrestricted"),
                        aliases: Vec::new(),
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
                    choices: Vec::new(),
                },
            );
            arg(
                v0,
                v2,
                Str::lit("wrap"),
                <bool as Value>::kind(),
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("wrap"),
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
            let v2: CmdId = sub(v0, v1, Str::lit("clear"), Str::new());
        }
    }
}

// Defined in std/cli/cli_tests.blood:1712 as
//     @derive(cli.Command)
//     pub struct OperandCli {
//         @cli.Command(short: "u")
//         unified: bool,
//         @cli.Command(positional: true)
//         first: cli.RawOperand,
//         @cli.Command(positional: true)
//         second: Option<cli.RawOperand>,
//         @cli.Command(positional: true)
//         rest: Vec<cli.RawOperand>,
//     }
impl Command for OperandCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<OperandCli, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "unified"))
            .map_err(|v2| invalid(v0, v1, "unified", &v2.text, &v2.expected, &v2.detail))?;
        let v3: RawOperand = raw_operand_one(v0, v1, "first");
        let v4: Option<RawOperand> = raw_operand(v0, v1, "second");
        let v5: Vec<RawOperand> = raw_operands(v0, v1, "rest");
        let v6: OperandCli = OperandCli {
            unified: v2,
            first: v3,
            second: v4,
            rest: v5,
        };
        Ok(v6)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("operand-cli"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 4);
        arg(
            v0,
            v1,
            Str::lit("unified"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("u"),
                    long: Str::lit("unified"),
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
            Str::lit("first"),
            Kind::One,
            Attrs {
                role: ArgRole::Positional {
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
        arg(
            v0,
            v1,
            Str::lit("second"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Positional {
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
        arg(
            v0,
            v1,
            Str::lit("rest"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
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

// Defined in std/cli/cli_tests.blood:1724 as
//     @derive(cli.Command)
//     pub struct BjqLikeCli {
//         @cli.Command(short: "r")
//         raw_output: bool,
//         @cli.Command(arity: 2, value_name: "NAME VALUE", help: "Set string variable")
//         arg: Vec<(str, str)>,
//         @cli.Command(value_name: "NAME JSON", help: "Set JSON variable")
//         argjson: Vec<(str, str)>,
//         @cli.Command(arity: 2, last_wins: true, value_name: "K V")
//         override_pair: Option<(str, str)>,
//         @cli.Command(arity: 3, value_name: "A B C")
//         triples: Vec<Vec<str>>,
//         @cli.Command(arity: 3)
//         one_triple: Option<Vec<str>>,
//         @cli.Command(positional: true)
//         files: Vec<cli.RawOperand>,
//     }
impl Command for BjqLikeCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<BjqLikeCli, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "raw_output"))
            .map_err(|v2| invalid(v0, v1, "raw_output", &v2.text, &v2.expected, &v2.detail))?;
        let v3: Vec<(Str, Str)> = pairs(v0, v1, "arg");
        let v4: Vec<(Str, Str)> = pairs(v0, v1, "argjson");
        let v5: Option<(Str, Str)> = pair(v0, v1, "override_pair");
        let v6: Vec<Vec<Str>> = groups(v0, v1, "triples");
        let v7: Option<Vec<Str>> = group(v0, v1, "one_triple");
        let v8: Vec<RawOperand> = raw_operands(v0, v1, "files");
        let v9: BjqLikeCli = BjqLikeCli {
            raw_output: v2,
            arg: v3,
            argjson: v4,
            override_pair: v5,
            triples: v6,
            one_triple: v7,
            files: v8,
        };
        Ok(v9)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("bjq-like-cli"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 7);
        arg(
            v0,
            v1,
            Str::lit("raw_output"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("r"),
                    long: Str::lit("raw-output"),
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
            Str::lit("arg"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("arg"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 2,
                    value_name: Str::lit("NAME VALUE"),
                    default: None,
                },
                help: Str::lit("Set string variable"),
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
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("argjson"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("argjson"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 2,
                    value_name: Str::lit("NAME JSON"),
                    default: None,
                },
                help: Str::lit("Set JSON variable"),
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
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("override_pair"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("override-pair"),
                    aliases: Vec::new(),
                    last_wins: true,
                    arity: 2,
                    value_name: Str::lit("K V"),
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
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("triples"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("triples"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 3,
                    value_name: Str::lit("A B C"),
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
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("one_triple"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("one-triple"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 3,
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
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("files"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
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

// Defined in std/cli/cli_tests.blood:1742 as
//     @derive(cli.Command)
//     pub struct ReqPairCli {
//         @cli.Command(arity: 2, value_name: "KEY VAL")
//         pair: (str, str),
//     }
impl Command for ReqPairCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ReqPairCli, Usage> {
        let v2: (Str, Str) = pair_one(v0, v1, "pair");
        let v3: ReqPairCli = ReqPairCli { pair: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("req-pair-cli"),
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
            Str::lit("pair"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("pair"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 2,
                    value_name: Str::lit("KEY VAL"),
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
                choices: Vec::new(),
            },
        );
    }
}

// Defined in std/cli/cli_tests.blood:1913 as
//     @derive(cli.Command)
//     pub struct Args {
//         @cli.Command(short: "n", default: "1", help: "How many")
//         count: u64,
//         @cli.Command(positional: true, help: "What to read")
//         path: Option<str>,
//     }
impl Command for Args {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Args, Usage> {
        let v2: u64 = <u64 as Value>::read(texts(v0, v1, "count"))
            .map_err(|v2| invalid(v0, v1, "count", &v2.text, &v2.expected, &v2.detail))?;
        let v3: Option<Str> = <Option<Str> as Value>::read(texts(v0, v1, "path"))
            .map_err(|v3| invalid(v0, v1, "path", &v3.text, &v3.expected, &v3.detail))?;
        let v4: Args = Args {
            count: v2,
            path: v3,
        };
        Ok(v4)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("args"),
            about: Str::lit(
                "Regression shape: a struct command with no explicit program name, parsed through",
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
        arg(
            v0,
            v1,
            Str::lit("path"),
            <Option<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("What to read"),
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

// Defined in std/cli/cli_tests.blood:2027 as
//     @derive(cli.Command, Copy)
//     pub struct CtEnvDemo {
//         @cli.Command(short: "p", env: "DEMO_PORT", default: "3000", help: "Port to listen on")
//         port: u64,
//     }
impl Command for CtEnvDemo {
    fn decode(v0: &Matches, v1: CmdId) -> Result<CtEnvDemo, Usage> {
        let v2: u64 = <u64 as Value>::read(texts(v0, v1, "port"))
            .map_err(|v2| invalid(v0, v1, "port", &v2.text, &v2.expected, &v2.detail))?;
        let v3: CtEnvDemo = CtEnvDemo { port: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("ct-env-demo"),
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
            Str::lit("port"),
            <u64 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("p"),
                    long: Str::lit("port"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("3000")),
                },
                help: Str::lit("Port to listen on"),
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
                    env: Str::lit("DEMO_PORT"),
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

// Defined in std/cli/cli_tests.blood:2115 as
//     @derive(cli.Command)
//     pub struct Aliased {
//         @cli.Command(alias: "file", help: "What to read")
//         path: str,
//         @cli.Command(short: "d", alias: "max-depth md", help: "How deep")
//         depth: Option<u64>,
//         @cli.Command(alias: "pager", negatable: true, help: "Page it")
//         page: bool,
//     }
impl Command for Aliased {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Aliased, Usage> {
        let v2: Str = last(&texts(v0, v1, "path"));
        let v3: Option<u64> = <Option<u64> as Value>::read(texts(v0, v1, "depth"))
            .map_err(|v3| invalid(v0, v1, "depth", &v3.text, &v3.expected, &v3.detail))?;
        let v4: bool = <bool as Value>::read(texts(v0, v1, "page"))
            .map_err(|v4| invalid(v0, v1, "page", &v4.text, &v4.expected, &v4.detail))?;
        let v5: Aliased = Aliased {
            path: v2,
            depth: v3,
            page: v4,
        };
        Ok(v5)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("aliased"),
            about: Str::lit(
                "An option, a multi-alias option and a negatable flag with aliases: help renders every long",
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
            Str::lit("path"),
            <Str as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("path"),
                    aliases: vec![Str::lit("file")],
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("What to read"),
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
            Str::lit("depth"),
            <Option<u64> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("d"),
                    long: Str::lit("depth"),
                    aliases: vec![Str::lit("max-depth"), Str::lit("md")],
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("How deep"),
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
                choices: <Option<u64> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("page"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("page"),
                    aliases: vec![Str::lit("pager")],
                    negatable: true,
                    default: None,
                },
                help: Str::lit("Page it"),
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

// Defined in std/cli/cli_tests.blood:2126 as
//     @derive(cli.Command)
//     pub struct AliasRoles {
//         @cli.Command(alias: "quiet", help: "Say nothing")
//         silent: bool,
//         @cli.Command(alias: "hidden", help: "Show hidden entries")
//         show_hidden: cli.Toggle,
//         @cli.Command(alias: "jobs", count: true, help: "Parallel jobs")
//         job: u8,
//         @cli.Command(alias: "tag", help: "Tag to add")
//         tags: Vec<str>,
//         @cli.Command(alias: "lbl", last_wins: true, help: "The label")
//         label: Option<str>,
//     }
impl Command for AliasRoles {
    fn decode(v0: &Matches, v1: CmdId) -> Result<AliasRoles, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "silent"))
            .map_err(|v2| invalid(v0, v1, "silent", &v2.text, &v2.expected, &v2.detail))?;
        let v3: Toggle = <Toggle as Value>::read(texts(v0, v1, "show_hidden"))
            .map_err(|v3| invalid(v0, v1, "show_hidden", &v3.text, &v3.expected, &v3.detail))?;
        let v4: u8 = count_u8(v0, v1, "job");
        let v5: Vec<Str> = <Vec<Str> as Value>::read(texts(v0, v1, "tags"))
            .map_err(|v5| invalid(v0, v1, "tags", &v5.text, &v5.expected, &v5.detail))?;
        let v6: Option<Str> = <Option<Str> as Value>::read(texts(v0, v1, "label"))
            .map_err(|v6| invalid(v0, v1, "label", &v6.text, &v6.expected, &v6.detail))?;
        let v7: AliasRoles = AliasRoles {
            silent: v2,
            show_hidden: v3,
            job: v4,
            tags: v5,
            label: v6,
        };
        Ok(v7)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("alias-roles"),
            about: Str::lit(
                "Aliases on a flag, a `cli.Toggle`, a count, a list and a `last_wins` option.",
            ),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 5);
        arg(
            v0,
            v1,
            Str::lit("silent"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("silent"),
                    aliases: vec![Str::lit("quiet")],
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Say nothing"),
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
            Str::lit("show_hidden"),
            <Toggle as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("show-hidden"),
                    aliases: vec![Str::lit("hidden")],
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Show hidden entries"),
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
                choices: <Toggle as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("job"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Count {
                    short: Str::new(),
                    long: Str::lit("job"),
                    aliases: vec![Str::lit("jobs")],
                },
                help: Str::lit("Parallel jobs"),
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
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("tags"),
            <Vec<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("tags"),
                    aliases: vec![Str::lit("tag")],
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
                choices: <Vec<Str> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("label"),
            <Option<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("label"),
                    aliases: vec![Str::lit("lbl")],
                    last_wins: true,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("The label"),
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

// Defined in std/cli/cli_tests.blood:2141 as
//     @derive(cli.Command)
//     pub enum Remote {
//         @cli.Command(alias: "info show", help: "Show one")
//         Get {
//             @cli.Command(positional: true, help: "The key")
//             key: str,
//             @cli.Command(short: "l", alias: "line-number", help: "Line N")
//             line: Option<u64>,
//         },
//         @cli.Command(alias: "del", help: "Remove one")
//         Delete {
//             @cli.Command(positional: true, help: "The key")
//             key: str,
//         },
//     }
impl Command for Remote {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Remote, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        if v3 == "get" {
            let v4: Str = last(&texts(v0, v2, "key"));
            let v5: Option<u64> = <Option<u64> as Value>::read(texts(v0, v2, "line"))
                .map_err(|v5| invalid(v0, v2, "line", &v5.text, &v5.expected, &v5.detail))?;
            Ok(Remote::Get { key: v4, line: v5 })
        } else {
            let v4: Str = last(&texts(v0, v2, "key"));
            Ok(Remote::Delete(v4))
        }
    }
    fn header() -> Header {
        Header {
            name: Str::lit("remote"),
            about: Str::lit(
                "Subcommands entered by alias, each with its own options and positionals.",
            ),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 3);
        {
            let v2: CmdId = sub_aliased(
                v0,
                v1,
                Str::lit("get"),
                vec![Str::lit("info"), Str::lit("show")],
                Str::lit("Show one"),
            );
            arg(
                v0,
                v2,
                Str::lit("key"),
                <Str as Value>::kind(),
                Attrs {
                    role: ArgRole::Positional {
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("The key"),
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
                Str::lit("line"),
                <Option<u64> as Value>::kind(),
                Attrs {
                    role: ArgRole::Option {
                        short: Str::lit("l"),
                        long: Str::lit("line"),
                        aliases: vec![Str::lit("line-number")],
                        last_wins: false,
                        arity: 1,
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("Line N"),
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
                    choices: <Option<u64> as Value>::choices(),
                },
            );
        }
        {
            let v2: CmdId = sub_aliased(
                v0,
                v1,
                Str::lit("delete"),
                vec![Str::lit("del")],
                Str::lit("Remove one"),
            );
            arg(
                v0,
                v2,
                Str::lit("key"),
                <Str as Value>::kind(),
                Attrs {
                    role: ArgRole::Positional {
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("The key"),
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
}

// Defined in std/cli/cli_tests.blood:2158 as
//     @derive(cli.Command)
//     pub struct RemoteCli {
//         @cli.Command(short: "v", alias: "verb", help: "Say more")
//         verbose: bool,
//         cmd: cli.tests.Remote,
//     }
impl Command for RemoteCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<RemoteCli, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "verbose"))
            .map_err(|v2| invalid(v0, v1, "verbose", &v2.text, &v2.expected, &v2.detail))?;
        let v3: Remote = <Remote as Command>::decode(v0, v1)?;
        let v4: RemoteCli = RemoteCli {
            verbose: v2,
            cmd: v3,
        };
        Ok(v4)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("remote-cli"),
            about: Str::lit(
                "A parent option beside those subcommands: its alias matches after the subcommand too.",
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
            Str::lit("verbose"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("v"),
                    long: Str::lit("verbose"),
                    aliases: vec![Str::lit("verb")],
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Say more"),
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
        <Remote as Command>::spec(v0, v1);
    }
}

// Defined in std/cli/cli_tests.blood:2371 as
//     @derive(cli.Command)
//     pub struct ExactAliasCmd {
//         @cli.Command(short: "i", alias: "+i", prescan: true, help: "Interactive")
//         interactive: bool,
//         @cli.Command(alias: "-safe", negatable: true, prescan: true, help: "Safe mode")
//         safe: bool,
//         @cli.Command(short: "s", help: "Silent")
//         silent: bool,
//         @cli.Command(alias: "-mode", help: "Run mode")
//         mode: Option<str>,
//         @cli.Command(positional: true, help: "Items")
//         items: Vec<str>,
//     }
impl Command for ExactAliasCmd {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ExactAliasCmd, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "interactive"))
            .map_err(|v2| invalid(v0, v1, "interactive", &v2.text, &v2.expected, &v2.detail))?;
        let v3: bool = <bool as Value>::read(texts(v0, v1, "safe"))
            .map_err(|v3| invalid(v0, v1, "safe", &v3.text, &v3.expected, &v3.detail))?;
        let v4: bool = <bool as Value>::read(texts(v0, v1, "silent"))
            .map_err(|v4| invalid(v0, v1, "silent", &v4.text, &v4.expected, &v4.detail))?;
        let v5: Option<Str> = <Option<Str> as Value>::read(texts(v0, v1, "mode"))
            .map_err(|v5| invalid(v0, v1, "mode", &v5.text, &v5.expected, &v5.detail))?;
        let v6: Vec<Str> = <Vec<Str> as Value>::read(texts(v0, v1, "items"))
            .map_err(|v6| invalid(v0, v1, "items", &v6.text, &v6.expected, &v6.detail))?;
        let v7: ExactAliasCmd = ExactAliasCmd {
            interactive: v2,
            safe: v3,
            silent: v4,
            mode: v5,
            items: v6,
        };
        Ok(v7)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("exact-alias-cmd"),
            about: Str::lit(
                "Exact-token aliases (`+i`, `-safe`, `-mode`) derived via `@cli.Command`.",
            ),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 5);
        arg(
            v0,
            v1,
            Str::lit("interactive"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("i"),
                    long: Str::lit("interactive"),
                    aliases: vec![Str::lit("+i")],
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Interactive"),
                opts: ArgOptions {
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
                choices: <bool as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("safe"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("safe"),
                    aliases: vec![Str::lit("-safe")],
                    negatable: true,
                    default: None,
                },
                help: Str::lit("Safe mode"),
                opts: ArgOptions {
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
                choices: <bool as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("silent"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("s"),
                    long: Str::lit("silent"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Silent"),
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
            Str::lit("mode"),
            <Option<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("mode"),
                    aliases: vec![Str::lit("-mode")],
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Run mode"),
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
            Str::lit("items"),
            <Vec<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Items"),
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

// Defined in std/cli/cli_tests.blood:2396 as
//     @derive(cli.Command)
//     pub enum DefaultPlusAliasCmd {
//         @cli.Command(root: true, help: "Run default")
//         Run {
//             @cli.Command(alias: "+i", help: "Interactive")
//             interactive: bool,
//             @cli.Command(alias: "+v", help: "Verbose")
//             verbose: bool,
//             @cli.Command(alias: "foo", help: "Foo flag")
//             foo_flag: bool,
//             @cli.Command(positional: true, help: "Item")
//             item: Option<str>,
//         },
//         @cli.Command(alias: "+i foo", help: "Insert")
//         Insert,
//     }
impl Command for DefaultPlusAliasCmd {
    fn decode(v0: &Matches, v1: CmdId) -> Result<DefaultPlusAliasCmd, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        if is_default_cmd(v0, v2) {
            let v4: bool = <bool as Value>::read(texts(v0, v2, "interactive"))
                .map_err(|v4| invalid(v0, v2, "interactive", &v4.text, &v4.expected, &v4.detail))?;
            let v5: bool = <bool as Value>::read(texts(v0, v2, "verbose"))
                .map_err(|v5| invalid(v0, v2, "verbose", &v5.text, &v5.expected, &v5.detail))?;
            let v6: bool = <bool as Value>::read(texts(v0, v2, "foo_flag"))
                .map_err(|v6| invalid(v0, v2, "foo_flag", &v6.text, &v6.expected, &v6.detail))?;
            let v7: Option<Str> = <Option<Str> as Value>::read(texts(v0, v2, "item"))
                .map_err(|v7| invalid(v0, v2, "item", &v7.text, &v7.expected, &v7.detail))?;
            Ok(DefaultPlusAliasCmd::Run {
                interactive: v4,
                verbose: v5,
                foo_flag: v6,
                item: v7,
            })
        } else {
            Ok(DefaultPlusAliasCmd::Insert)
        }
    }
    fn header() -> Header {
        Header {
            name: Str::lit("default-plus-alias-cmd"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 4);
        {
            let v2: CmdId = default_sub(v0, v1, Str::lit("Run default"));
            arg(
                v0,
                v2,
                Str::lit("interactive"),
                <bool as Value>::kind(),
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("interactive"),
                        aliases: vec![Str::lit("+i")],
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Interactive"),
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
                v2,
                Str::lit("verbose"),
                <bool as Value>::kind(),
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("verbose"),
                        aliases: vec![Str::lit("+v")],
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
            arg(
                v0,
                v2,
                Str::lit("foo_flag"),
                <bool as Value>::kind(),
                Attrs {
                    role: ArgRole::Flag {
                        short: Str::new(),
                        long: Str::lit("foo-flag"),
                        aliases: vec![Str::lit("foo")],
                        negatable: false,
                        default: None,
                    },
                    help: Str::lit("Foo flag"),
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
                v2,
                Str::lit("item"),
                <Option<Str> as Value>::kind(),
                Attrs {
                    role: ArgRole::Positional {
                        value_name: Str::new(),
                        default: None,
                    },
                    help: Str::lit("Item"),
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
        {
            let v2: CmdId = sub_aliased(
                v0,
                v1,
                Str::lit("insert"),
                vec![Str::lit("+i"), Str::lit("foo")],
                Str::lit("Insert"),
            );
        }
    }
}

// Defined in std/cli/cli_tests.blood:2445 as
//     @derive(cli.Command)
//     pub struct ShadowAliasCmd {
//         @cli.Command(alias: "help", help: "Show the guide")
//         guide: bool,
//         @cli.Command(alias: "version", help: "Show the build")
//         build: bool,
//         @cli.Command(positional: true)
//         target: str,
//     }
impl Command for ShadowAliasCmd {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ShadowAliasCmd, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "guide"))
            .map_err(|v2| invalid(v0, v1, "guide", &v2.text, &v2.expected, &v2.detail))?;
        let v3: bool = <bool as Value>::read(texts(v0, v1, "build"))
            .map_err(|v3| invalid(v0, v1, "build", &v3.text, &v3.expected, &v3.detail))?;
        let v4: Str = last(&texts(v0, v1, "target"));
        let v5: ShadowAliasCmd = ShadowAliasCmd {
            guide: v2,
            build: v3,
            target: v4,
        };
        Ok(v5)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("shadow-alias-cmd"),
            about: Str::lit(
                "Fields whose `alias` takes over the builtin long names: `--help` and `--version` set these",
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
            Str::lit("guide"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("guide"),
                    aliases: vec![Str::lit("help")],
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Show the guide"),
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
            Str::lit("build"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("build"),
                    aliases: vec![Str::lit("version")],
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Show the build"),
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
            Str::lit("target"),
            <Str as Value>::kind(),
            Attrs {
                role: ArgRole::Positional {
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
    }
}

// Defined in std/cli/cli_tests.blood:2478 as
//     @derive(cli.Command)
//     pub struct LongAliasCmd {
//         @cli.Command(long: "custom", alias: "alt", help: "A custom value")
//         value: Option<str>,
//     }
impl Command for LongAliasCmd {
    fn decode(v0: &Matches, v1: CmdId) -> Result<LongAliasCmd, Usage> {
        let v2: Option<Str> = <Option<Str> as Value>::read(texts(v0, v1, "value"))
            .map_err(|v2| invalid(v0, v1, "value", &v2.text, &v2.expected, &v2.detail))?;
        let v3: LongAliasCmd = LongAliasCmd { value: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("long-alias-cmd"),
            about: Str::lit(
                "An explicit `long` beside an `alias`: both names reach the one option, and the primary name",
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
            Str::lit("value"),
            <Option<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("custom"),
                    aliases: vec![Str::lit("alt")],
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("A custom value"),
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

// Defined in std/cli/cli_tests.blood:2536 as
//     @derive(cli.Command)
//     pub fn aliased_fn_cmd(@cli.Command(alias: "num", help: "How many") count: u8) -> u8 {
//         count
//     }
pub fn Command_for_aliased_fn_cmd() -> u8 {
    {
        let _layer_8 = rt::sys::SystemEnv::provide();
        let _layer_9 = rt::sys::SystemStdio::provide();

        match 'try_7: {
            let mut v0: Spec = root(
                Str::lit("aliased-fn-cmd"),
                Str::lit(
                    "A fn-target command with an `alias` on a parameter: `entry` runs the same `spec_fields` a",
                ),
            );
            let v1: CmdId = ROOT_CMD;
            buf_reserve(&mut v0.args, 1);
            arg(
                &mut v0,
                v1,
                Str::lit("count"),
                <u8 as Value>::kind(),
                Attrs {
                    role: ArgRole::Option {
                        short: Str::new(),
                        long: Str::lit("count"),
                        aliases: vec![Str::lit("num")],
                        last_wins: false,
                        arity: 1,
                        value_name: Str::new(),
                        default: None,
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
                    choices: <u8 as Value>::choices(),
                },
            );
            let v2: Matches = match match_env_bytes(v0) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            let v3: u8 = match <u8 as Value>::read(texts(&v2, v1, "count")) {
                Ok(v) => v,
                Err(v3) => {
                    break 'try_7 Err(invalid(
                        &v2,
                        v1,
                        "count",
                        &v3.text,
                        &v3.expected,
                        &v3.detail,
                    ));
                }
            };
            Ok(aliased_fn_cmd(v3))
        } {
            Ok(v) => v,
            Err(v0) => report(v0),
        }
    }
}

// Defined in std/cli/cli_tests.blood:2643 as
//     @derive(cli.Command)
//     pub struct ShadowExactHelpCmd {
//         @cli.Command(alias: "--help", help: "Show the guide")
//         guide: bool,
//         @cli.Command(alias: "--version", help: "Show the build")
//         build: bool,
//     }
impl Command for ShadowExactHelpCmd {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ShadowExactHelpCmd, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "guide"))
            .map_err(|v2| invalid(v0, v1, "guide", &v2.text, &v2.expected, &v2.detail))?;
        let v3: bool = <bool as Value>::read(texts(v0, v1, "build"))
            .map_err(|v3| invalid(v0, v1, "build", &v3.text, &v3.expected, &v3.detail))?;
        let v4: ShadowExactHelpCmd = ShadowExactHelpCmd {
            guide: v2,
            build: v3,
        };
        Ok(v4)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("shadow-exact-help-cmd"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        arg(
            v0,
            v1,
            Str::lit("guide"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("guide"),
                    aliases: vec![Str::lit("--help")],
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Show the guide"),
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
            Str::lit("build"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("build"),
                    aliases: vec![Str::lit("--version")],
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Show the build"),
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

// Defined in std/cli/cli_tests.blood:2651 as
//     @derive(cli.Command)
//     pub struct ShadowExactHelpBothCmd {
//         @cli.Command(alias: "--help -h", help: "Show the guide")
//         guide: bool,
//         @cli.Command(alias: "--version -V", help: "Show the build")
//         build: bool,
//     }
impl Command for ShadowExactHelpBothCmd {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ShadowExactHelpBothCmd, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "guide"))
            .map_err(|v2| invalid(v0, v1, "guide", &v2.text, &v2.expected, &v2.detail))?;
        let v3: bool = <bool as Value>::read(texts(v0, v1, "build"))
            .map_err(|v3| invalid(v0, v1, "build", &v3.text, &v3.expected, &v3.detail))?;
        let v4: ShadowExactHelpBothCmd = ShadowExactHelpBothCmd {
            guide: v2,
            build: v3,
        };
        Ok(v4)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("shadow-exact-help-both-cmd"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        arg(
            v0,
            v1,
            Str::lit("guide"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("guide"),
                    aliases: vec![Str::lit("--help"), Str::lit("-h")],
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Show the guide"),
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
            Str::lit("build"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("build"),
                    aliases: vec![Str::lit("--version"), Str::lit("-V")],
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Show the build"),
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

// Defined in std/cli/cli_tests.blood:2659 as
//     @derive(cli.Command)
//     pub struct ShadowExactHelpSplitCmd {
//         @cli.Command(alias: "--help", help: "Show the guide")
//         guide: bool,
//         @cli.Command(alias: "-h", help: "Human readable")
//         human: bool,
//     }
impl Command for ShadowExactHelpSplitCmd {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ShadowExactHelpSplitCmd, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "guide"))
            .map_err(|v2| invalid(v0, v1, "guide", &v2.text, &v2.expected, &v2.detail))?;
        let v3: bool = <bool as Value>::read(texts(v0, v1, "human"))
            .map_err(|v3| invalid(v0, v1, "human", &v3.text, &v3.expected, &v3.detail))?;
        let v4: ShadowExactHelpSplitCmd = ShadowExactHelpSplitCmd {
            guide: v2,
            human: v3,
        };
        Ok(v4)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("shadow-exact-help-split-cmd"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 2);
        arg(
            v0,
            v1,
            Str::lit("guide"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("guide"),
                    aliases: vec![Str::lit("--help")],
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Show the guide"),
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
            Str::lit("human"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("human"),
                    aliases: vec![Str::lit("-h")],
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Human readable"),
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

// Defined in std/cli/cli_tests.blood:2746 as
//     @derive(cli.Command, Copy)
//     pub struct Acronyms {
//         enableHTTP: bool,
//     }
impl Command for Acronyms {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Acronyms, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "enableHTTP"))
            .map_err(|v2| invalid(v0, v1, "enableHTTP", &v2.text, &v2.expected, &v2.detail))?;
        let v3: Acronyms = Acronyms { enableHTTP: v2 };
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("acronyms"),
            about: Str::lit(
                "Acronym-aware kebab names: `enableHTTP` is `--enable-http`, never `--enable-h-t-t-p`.",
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
            Str::lit("enableHTTP"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("enable-http"),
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

// Defined in std/cli/cli_tests.blood:2758 as
//     @derive(cli.Command, Copy)
//     pub struct Presence {
//         heading: Option<bool> = .None,
//     }
impl Command for Presence {
    fn decode(v0: &Matches, v1: CmdId) -> Result<Presence, Usage> {
        let mut v2: Presence = Presence { heading: None };
        if !texts(v0, v1, "heading").is_empty() {
            v2.heading = <Option<bool> as Value>::read(texts(v0, v1, "heading"))
                .map_err(|v3| invalid(v0, v1, "heading", &v3.text, &v3.expected, &v3.detail))?;
        }
        Ok(v2)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("presence"),
            about: Str::lit(
                "A tri-state presence flag: `.None` omitted, `.Some(true)` given (`explicit_*` booleans retired).",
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
            Str::lit("heading"),
            <Option<bool> as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("heading"),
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
                choices: <Option<bool> as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/cli_tests.blood:2769 as
//     @derive(cli.Command)
//     pub struct RawFiles {
//         @cli.Command(positional: true)
//         files: Vec<cli.RawOperand> = [],
//     }
impl Command for RawFiles {
    fn decode(v0: &Matches, v1: CmdId) -> Result<RawFiles, Usage> {
        let mut v2: RawFiles = RawFiles { files: Vec::new() };
        if !raw_operands(v0, v1, "files").is_empty() {
            v2.files = raw_operands(v0, v1, "files");
        }
        Ok(v2)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("raw-files"),
            about: Str::lit("Lossless positional operands through the generic `Value` impls."),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 1);
        arg(
            v0,
            v1,
            Str::lit("files"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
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

// Defined in std/cli/cli_tests.blood:3180 as
//     @derive(cli.Command, Copy)
//     priv struct ToggleExpandProbe {
//         @cli.Command(short: "p", alias: "fancy", negatable: true, expand: "--color")
//         priv pretty: cli.Toggle = cli.Toggle { on: false },
//         priv color: bool = false,
//     }
impl Command for ToggleExpandProbe {
    fn decode(v0: &Matches, v1: CmdId) -> Result<ToggleExpandProbe, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "color"))
            .map_err(|v2| invalid(v0, v1, "color", &v2.text, &v2.expected, &v2.detail))?;
        let mut v3: ToggleExpandProbe = ToggleExpandProbe {
            color: v2,
            pretty: Toggle { on: false },
        };
        if !texts(v0, v1, "pretty").is_empty() {
            v3.pretty = <Toggle as Value>::read(texts(v0, v1, "pretty"))
                .map_err(|v4| invalid(v0, v1, "pretty", &v4.text, &v4.expected, &v4.detail))?;
        }
        Ok(v3)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("toggle-expand-probe"),
            about: Str::lit(
                "Derived command for checking `cli.Toggle` inline `=false` suppression of `expand:`.",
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
            Str::lit("pretty"),
            <Toggle as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("p"),
                    long: Str::lit("pretty"),
                    aliases: vec![Str::lit("fancy")],
                    negatable: true,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: vec![Str::lit("--color")],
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
                choices: <Toggle as Value>::choices(),
            },
        );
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

// Defined in std/cli/cli_tests.blood:3489 as
//     @derive(cli.Command)
//     pub struct RawDerivedCli {
//         @cli.Command(short: "q")
//         quiet: bool,
//         @cli.Command(short: "f")
//         force: bool,
//         @cli.Command(short: "é")
//         accent: bool,
//         @cli.Command(short: "o", last_wins: true)
//         output: Option<std.path.OsPath>,
//         @cli.Command(long: "slurpfile")
//         slurpfile: Vec<(str, std.path.OsPath)>,
//         @cli.Command(long: "tag", last_wins: true)
//         tag: Option<str>,
//         source: Option<RawGroupChoice>,
//         @cli.Command(positional: true, allow_non_letter_hyphens: true)
//         inputs: Vec<cli.RawOperand>,
//     }
impl Command for RawDerivedCli {
    fn decode(v0: &Matches, v1: CmdId) -> Result<RawDerivedCli, Usage> {
        let v2: bool = <bool as Value>::read(texts(v0, v1, "quiet"))
            .map_err(|v2| invalid(v0, v1, "quiet", &v2.text, &v2.expected, &v2.detail))?;
        let v3: bool = <bool as Value>::read(texts(v0, v1, "force"))
            .map_err(|v3| invalid(v0, v1, "force", &v3.text, &v3.expected, &v3.detail))?;
        let v4: bool = <bool as Value>::read(texts(v0, v1, "accent"))
            .map_err(|v4| invalid(v0, v1, "accent", &v4.text, &v4.expected, &v4.detail))?;
        let v5: Option<OsPath> = os_path(v0, v1, "output");
        let v6: Vec<(Str, OsPath)> = os_path_pairs(v0, v1, "slurpfile");
        let v7: Option<Str> = <Option<Str> as Value>::read(texts(v0, v1, "tag"))
            .map_err(|v7| invalid(v0, v1, "tag", &v7.text, &v7.expected, &v7.detail))?;
        let v8: Option<RawGroupChoice> = {
            let v8: Str = match last_of(
                v0,
                v1,
                &vec![Str::lit("source.cfg"), Str::lit("source.builtin")],
            ) {
                Some(v8) => v8,
                None => Str::new(),
            };
            if v8 == "source.cfg" {
                Some(RawGroupChoice::Cfg(os_path_one(v0, v1, "source.cfg")))
            } else if v8 == "source.builtin" {
                Some(RawGroupChoice::Builtin)
            } else {
                None
            }
        };
        let v9: Vec<RawOperand> = raw_operands(v0, v1, "inputs");
        let v10: RawDerivedCli = RawDerivedCli {
            quiet: v2,
            force: v3,
            accent: v4,
            output: v5,
            slurpfile: v6,
            tag: v7,
            source: v8,
            inputs: v9,
        };
        Ok(v10)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("raw-derived-cli"),
            about: Str::new(),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 9);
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
            Str::lit("force"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("f"),
                    long: Str::lit("force"),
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
            Str::lit("accent"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("\u{e9}"),
                    long: Str::lit("accent"),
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
            Str::lit("output"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("o"),
                    long: Str::lit("output"),
                    aliases: Vec::new(),
                    last_wins: true,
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
        arg(
            v0,
            v1,
            Str::lit("slurpfile"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("slurpfile"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 2,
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
                    raw_pair_value: true,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("tag"),
            <Option<Str> as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("tag"),
                    aliases: Vec::new(),
                    last_wins: true,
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
                choices: <Option<Str> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("source.cfg"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("C"),
                    long: Str::lit("cfg"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::lit("CFG"),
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
        arg(
            v0,
            v1,
            Str::lit("source.builtin"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("builtin"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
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
            Str::lit("inputs"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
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

// Defined in std/cli/cli_tests.blood:3682 as
//     @derive(cli.Command)
//     priv struct IdealDemo {
//         @cli.Command(short: "t", env: "IDEAL_TOKEN", help: "Auth token")
//         token: str,
//         @cli.Command(help: "Ratio as f64")
//         ratio: f64 = 0.5,
//         @cli.Command(help: "Scale as f32")
//         scale: f32 = 0.25,
//         @cli.Command(help: "Suffixed f32")
//         gain: f32 = 1.5f32,
//         @cli.Command(help: "Suffixed f64")
//         bias: f64 = 2.5f64,
//         @cli.Command(default: "0.5", help: "Explicit default matches")
//         explicit: f64 = 0.5,
//         @cli.Command(require: "token", help: "Send to remote")
//         push: bool,
//     }
impl Command for IdealDemo {
    fn decode(v0: &Matches, v1: CmdId) -> Result<IdealDemo, Usage> {
        let v2: Str = last(&texts(v0, v1, "token"));
        let v3: f64 = <f64 as Value>::read(texts(v0, v1, "ratio"))
            .map_err(|v3| invalid(v0, v1, "ratio", &v3.text, &v3.expected, &v3.detail))?;
        let v4: f32 = <f32 as Value>::read(texts(v0, v1, "scale"))
            .map_err(|v4| invalid(v0, v1, "scale", &v4.text, &v4.expected, &v4.detail))?;
        let v5: f32 = <f32 as Value>::read(texts(v0, v1, "gain"))
            .map_err(|v5| invalid(v0, v1, "gain", &v5.text, &v5.expected, &v5.detail))?;
        let v6: f64 = <f64 as Value>::read(texts(v0, v1, "bias"))
            .map_err(|v6| invalid(v0, v1, "bias", &v6.text, &v6.expected, &v6.detail))?;
        let v7: f64 = <f64 as Value>::read(texts(v0, v1, "explicit"))
            .map_err(|v7| invalid(v0, v1, "explicit", &v7.text, &v7.expected, &v7.detail))?;
        let v8: bool = <bool as Value>::read(texts(v0, v1, "push"))
            .map_err(|v8| invalid(v0, v1, "push", &v8.text, &v8.expected, &v8.detail))?;
        let v9: IdealDemo = IdealDemo {
            token: v2,
            ratio: v3,
            scale: v4,
            gain: v5,
            bias: v6,
            explicit: v7,
            push: v8,
        };
        Ok(v9)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("ideal-demo"),
            about: Str::lit("First line of the ideal-API demo."),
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
            <Str as Value>::kind(),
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
                    env: Str::lit("IDEAL_TOKEN"),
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
            Str::lit("ratio"),
            <f64 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("ratio"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("0.5")),
                },
                help: Str::lit("Ratio as f64"),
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
                choices: <f64 as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("scale"),
            <f32 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("scale"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("0.25")),
                },
                help: Str::lit("Scale as f32"),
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
                choices: <f32 as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("gain"),
            <f32 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("gain"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("1.5")),
                },
                help: Str::lit("Suffixed f32"),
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
                choices: <f32 as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("bias"),
            <f64 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("bias"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("2.5")),
                },
                help: Str::lit("Suffixed f64"),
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
                choices: <f64 as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("explicit"),
            <f64 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("explicit"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("0.5")),
                },
                help: Str::lit("Explicit default matches"),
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
                choices: <f64 as Value>::choices(),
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
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Send to remote"),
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

// Defined in std/cli/cli_tests.blood:3701 as
//     @derive(cli.Command, Copy)
//     priv enum DocFallbackRoot {
//         @cli.Command(root: true)
//         Run,
//         @cli.Command(help: "Check status")
//         Status,
//     }
impl Command for DocFallbackRoot {
    fn decode(v0: &Matches, v1: CmdId) -> Result<DocFallbackRoot, Usage> {
        let v2: CmdId = chosen(v0, v1);
        let v3: Str = cmd_name(v0, v2);
        if is_default_cmd(v0, v2) {
            Ok(DocFallbackRoot::Run)
        } else {
            Ok(DocFallbackRoot::Status)
        }
    }
    fn header() -> Header {
        Header {
            name: Str::lit("doc-fallback-root"),
            about: Str::lit("Enum doc used when the root action has no help of its own."),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        {
            let v2: CmdId = default_sub(v0, v1, Str::new());
        }
        {
            let v2: CmdId = sub(v0, v1, Str::lit("status"), Str::lit("Check status"));
        }
    }
}

// Defined in std/cli/cli_tests.blood:3870 as
//     @derive(cli.Command, Copy)
//     priv struct NegDefaults {
//         priv offset: i64 = -1,
//         priv shift: i32 = -20,
//         priv small: i16 = -32768,
//         priv tiny: i8 = -128,
//         priv floor: i64 = -9223372036854775808,
//         @cli.Command(default: "-7")
//         priv matched: i64 = -7,
//     }
impl Command for NegDefaults {
    fn decode(v0: &Matches, v1: CmdId) -> Result<NegDefaults, Usage> {
        let v2: i64 = <i64 as Value>::read(texts(v0, v1, "offset"))
            .map_err(|v2| invalid(v0, v1, "offset", &v2.text, &v2.expected, &v2.detail))?;
        let v3: i32 = <i32 as Value>::read(texts(v0, v1, "shift"))
            .map_err(|v3| invalid(v0, v1, "shift", &v3.text, &v3.expected, &v3.detail))?;
        let v4: i16 = <i16 as Value>::read(texts(v0, v1, "small"))
            .map_err(|v4| invalid(v0, v1, "small", &v4.text, &v4.expected, &v4.detail))?;
        let v5: i8 = <i8 as Value>::read(texts(v0, v1, "tiny"))
            .map_err(|v5| invalid(v0, v1, "tiny", &v5.text, &v5.expected, &v5.detail))?;
        let v6: i64 = <i64 as Value>::read(texts(v0, v1, "floor"))
            .map_err(|v6| invalid(v0, v1, "floor", &v6.text, &v6.expected, &v6.detail))?;
        let v7: i64 = <i64 as Value>::read(texts(v0, v1, "matched"))
            .map_err(|v7| invalid(v0, v1, "matched", &v7.text, &v7.expected, &v7.detail))?;
        let v8: NegDefaults = NegDefaults {
            offset: v2,
            shift: v3,
            small: v4,
            tiny: v5,
            floor: v6,
            matched: v7,
        };
        Ok(v8)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("neg-defaults"),
            about: Str::lit(
                "Exercises unsuffixed negative integer field initializers as derived option defaults.",
            ),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 6);
        arg(
            v0,
            v1,
            Str::lit("offset"),
            <i64 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("offset"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("-1")),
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
                choices: <i64 as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("shift"),
            <i32 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("shift"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("-20")),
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
                choices: <i32 as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("small"),
            <i16 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("small"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("-32768")),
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
                choices: <i16 as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("tiny"),
            <i8 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("tiny"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("-128")),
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
                choices: <i8 as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("floor"),
            <i64 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("floor"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("-9223372036854775808")),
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
                choices: <i64 as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("matched"),
            <i64 as Value>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::lit("matched"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: Some(Str::lit("-7")),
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
                choices: <i64 as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/cli_tests.blood:3901 as
//     @derive(cli.Command, Copy)
//     priv struct OptBoolFlags {
//         @cli.Command(negatable: true)
//         priv heading: Option<bool> = .None,
//         @cli.Command(negatable: true)
//         priv flag: Option<bool>,
//         @cli.Command(negatable: true, default: "false")
//         priv opt_off: Option<bool>,
//         @cli.Command(negatable: true, default: "true")
//         priv opt_on: Option<bool>,
//         @cli.Command(negatable: true)
//         priv toggle: Option<cli.Toggle>,
//         @cli.Command(negatable: true, default: "false")
//         priv toggle_off: Option<cli.Toggle>,
//     }
impl Command for OptBoolFlags {
    fn decode(v0: &Matches, v1: CmdId) -> Result<OptBoolFlags, Usage> {
        let v2: Option<bool> = <Option<bool> as Value>::read(texts(v0, v1, "flag"))
            .map_err(|v2| invalid(v0, v1, "flag", &v2.text, &v2.expected, &v2.detail))?;
        let v3: Option<bool> = <Option<bool> as Value>::read(texts(v0, v1, "opt_off"))
            .map_err(|v3| invalid(v0, v1, "opt_off", &v3.text, &v3.expected, &v3.detail))?;
        let v4: Option<bool> = <Option<bool> as Value>::read(texts(v0, v1, "opt_on"))
            .map_err(|v4| invalid(v0, v1, "opt_on", &v4.text, &v4.expected, &v4.detail))?;
        let v5: Option<Toggle> = <Option<Toggle> as Value>::read(texts(v0, v1, "toggle"))
            .map_err(|v5| invalid(v0, v1, "toggle", &v5.text, &v5.expected, &v5.detail))?;
        let v6: Option<Toggle> = <Option<Toggle> as Value>::read(texts(v0, v1, "toggle_off"))
            .map_err(|v6| invalid(v0, v1, "toggle_off", &v6.text, &v6.expected, &v6.detail))?;
        let mut v7: OptBoolFlags = OptBoolFlags {
            flag: v2,
            opt_off: v3,
            opt_on: v4,
            toggle: v5,
            toggle_off: v6,
            heading: None,
        };
        if !texts(v0, v1, "heading").is_empty() {
            v7.heading = <Option<bool> as Value>::read(texts(v0, v1, "heading"))
                .map_err(|v8| invalid(v0, v1, "heading", &v8.text, &v8.expected, &v8.detail))?;
        }
        Ok(v7)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("opt-bool-flags"),
            about: Str::lit(
                "Exercises negatable and explicit defaults on optional boolean and toggle flags.",
            ),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 6);
        arg(
            v0,
            v1,
            Str::lit("heading"),
            <Option<bool> as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("heading"),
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
                choices: <Option<bool> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("flag"),
            <Option<bool> as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("flag"),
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
                choices: <Option<bool> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("opt_off"),
            <Option<bool> as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("opt-off"),
                    aliases: Vec::new(),
                    negatable: true,
                    default: Some(Str::lit("false")),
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
                choices: <Option<bool> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("opt_on"),
            <Option<bool> as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("opt-on"),
                    aliases: Vec::new(),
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
                choices: <Option<bool> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("toggle"),
            <Option<Toggle> as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("toggle"),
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
                choices: <Option<Toggle> as Value>::choices(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("toggle_off"),
            <Option<Toggle> as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("toggle-off"),
                    aliases: Vec::new(),
                    negatable: true,
                    default: Some(Str::lit("false")),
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
                choices: <Option<Toggle> as Value>::choices(),
            },
        );
    }
}

// Defined in std/cli/cli_tests.blood:3942 as
//     @derive(cli.Command, Copy)
//     priv struct CountNegArgs {
//         @cli.Command(short: "v", count: true, negate: "--quiet, -Q", conflicts: "silent")
//         priv verbose: u8,
//         @cli.Command(short: "w", count: true, negate: "-W")
//         priv wide: u16,
//         @cli.Command(short: "d", count: true, negate: "-D")
//         priv detail: u32,
//         @cli.Command(short: "l", count: true, negate: "--no-log")
//         priv level: u64,
//         priv silent: bool,
//     }
impl Command for CountNegArgs {
    fn decode(v0: &Matches, v1: CmdId) -> Result<CountNegArgs, Usage> {
        let v2: u8 = count_u8(v0, v1, "verbose");
        let v3: u16 = count_u16(v0, v1, "wide");
        let v4: u32 = count_u32(v0, v1, "detail");
        let v5: u64 = count_hits(v0, v1, "level");
        let v6: bool = <bool as Value>::read(texts(v0, v1, "silent"))
            .map_err(|v6| invalid(v0, v1, "silent", &v6.text, &v6.expected, &v6.detail))?;
        let v7: CountNegArgs = CountNegArgs {
            verbose: v2,
            wide: v3,
            detail: v4,
            level: v5,
            silent: v6,
        };
        Ok(v7)
    }
    fn header() -> Header {
        Header {
            name: Str::lit("count-neg-args"),
            about: Str::lit(
                "Exercises count flags paired with explicit negate spellings across all unsigned widths.",
            ),
            version: Str::new(),
            after_help: Str::new(),
        }
    }
    fn spec(v0: &mut Spec, v1: CmdId) {
        buf_reserve(&mut v0.args, 5);
        arg(
            v0,
            v1,
            Str::lit("verbose"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Count {
                    short: Str::lit("v"),
                    long: Str::lit("verbose"),
                    aliases: Vec::new(),
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: vec![Str::lit("--quiet"), Str::lit("-Q")],
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: vec![Str::lit("silent")],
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
        arg(
            v0,
            v1,
            Str::lit("wide"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Count {
                    short: Str::lit("w"),
                    long: Str::lit("wide"),
                    aliases: Vec::new(),
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: vec![Str::lit("-W")],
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
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("detail"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Count {
                    short: Str::lit("d"),
                    long: Str::lit("detail"),
                    aliases: Vec::new(),
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: vec![Str::lit("-D")],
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
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("level"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Count {
                    short: Str::lit("l"),
                    long: Str::lit("level"),
                    aliases: Vec::new(),
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: vec![Str::lit("--no-log")],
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
                choices: Vec::new(),
            },
        );
        arg(
            v0,
            v1,
            Str::lit("silent"),
            <bool as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::lit("silent"),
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
