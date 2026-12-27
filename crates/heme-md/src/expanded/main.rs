//! `apps/bmd/expanded/main.blood`.
use crate::*;

// Defined in apps/bmd/main.blood:24 as
//     @derive(cli.Command)
//     priv struct Cli {
//         priv dialect: Option<Dialect>
//         priv output: Option<Output>
//         @cli.Command(help: "Trust raw HTML, and all URL schemes with --commonmark or --gfm")
//         priv unsafe_html: bool
//         // Preserve every spelling, including non-UTF-8, until width validation.
//         @cli.Command(value_name: "N", complete: "none", help: "Wrap ANSI at N columns (default 80)")
//         priv width: Vec<std.path.OsPath>
//         // Check option arity even with -V, but skip value validation and file access.
//         @cli.Command(short: "V", help: "Print the version")
//         priv version: bool
//         @cli.Command(positional: true, complete: "files", help: "Read FILE or stdin (omitted or -); -- - reads a file named -")
//         priv file: Option<cli.RawOperand>
//     }
impl heme_cli::Command for Cli {
fn decode(v0: &heme_cli::Matches, v1: heme_cli::CmdId) -> Result<Cli, heme_cli::Usage> {
let v2: Option<Dialect> = {
let v2_own__;
let v2: &str = match heme_cli::last_of(v0, v1, &vec![Str::lit("dialect.common-mark"), Str::lit("dialect.gfm")]) {
Some(v2) => {
v2_own__ = v2;
&*v2_own__
},
None => "",
};
if v2 == "dialect.common-mark" {
Some(Dialect::CommonMark)
} else if v2 == "dialect.gfm" {
Some(Dialect::Gfm)
} else {
None
}
};
let v3: Option<Output> = {
let v3_own__;
let v3: &str = match heme_cli::last_of(v0, v1, &vec![Str::lit("output.html"), Str::lit("output.ansi")]) {
Some(v3) => {
v3_own__ = v3;
&*v3_own__
},
None => "",
};
if v3 == "output.html" {
Some(Output::Html)
} else if v3 == "output.ansi" {
Some(Output::Ansi)
} else {
None
}
};
let v4: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "unsafe_html")).map_err(|v4| heme_cli::invalid(v0, v1, "unsafe_html", &v4.text, &v4.expected, &v4.detail))?;
let v5: Vec<OsPath> = heme_cli::os_paths(v0, v1, "width");
let v6: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "version")).map_err(|v6| heme_cli::invalid(v0, v1, "version", &v6.text, &v6.expected, &v6.detail))?;
let v7: Option<heme_cli::RawOperand> = heme_cli::raw_operand(v0, v1, "file");
let v8: Cli = Cli { dialect: v2, output: v3, unsafe_html: v4, width: v5, version: v6, file: v7 };
Ok(v8)
}
fn header() -> heme_cli::Header {
heme_cli::Header { name: Str::lit("cli"), about: Str::lit("Render Markdown and GFM for a terminal or a page."), version: Str::new(), after_help: Str::new() }
}
fn spec(v0: &mut heme_cli::Spec, v1: heme_cli::CmdId) {
buf_reserve(&mut v0.args, 8);
heme_cli::arg(v0, v1, Str::lit("dialect.common-mark"), heme_cli::Kind::Flag, heme_cli::Attrs { role: heme_cli::ArgRole::Flag { short: Str::new(), long: Str::lit("commonmark"), aliases: Vec::new(), negatable: false, default: None }, help: Str::lit("CommonMark 0.31.2 (HTML unless --ansi)"), hidden: false, opts: heme_cli::ArgOptions { require: Vec::new(), conflicts: Vec::new(), raw_bytes: false, default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, env: Str::new(), raw_pair_value: false }, section: Str::new(), short_help: true, complete: Str::new(), choices: Vec::new() });
heme_cli::arg(v0, v1, Str::lit("dialect.gfm"), heme_cli::Kind::Flag, heme_cli::Attrs { role: heme_cli::ArgRole::Flag { short: Str::new(), long: Str::lit("gfm"), aliases: Vec::new(), negatable: false, default: None }, help: Str::lit("GitHub Flavored Markdown (HTML unless --ansi)"), hidden: false, opts: heme_cli::ArgOptions { require: Vec::new(), conflicts: Vec::new(), raw_bytes: false, default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, env: Str::new(), raw_pair_value: false }, section: Str::new(), short_help: true, complete: Str::new(), choices: Vec::new() });
heme_cli::arg(v0, v1, Str::lit("output.html"), heme_cli::Kind::Flag, heme_cli::Attrs { role: heme_cli::ArgRole::Flag { short: Str::new(), long: Str::lit("html"), aliases: Vec::new(), negatable: false, default: None }, help: Str::lit("Write semantic HTML5"), hidden: false, opts: heme_cli::ArgOptions { require: Vec::new(), conflicts: Vec::new(), raw_bytes: false, default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, env: Str::new(), raw_pair_value: false }, section: Str::new(), short_help: true, complete: Str::new(), choices: Vec::new() });
heme_cli::arg(v0, v1, Str::lit("output.ansi"), heme_cli::Kind::Flag, heme_cli::Attrs { role: heme_cli::ArgRole::Flag { short: Str::new(), long: Str::lit("ansi"), aliases: Vec::new(), negatable: false, default: None }, help: Str::lit("Write ANSI for a terminal (the default)"), hidden: false, opts: heme_cli::ArgOptions { require: Vec::new(), conflicts: Vec::new(), raw_bytes: false, default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, env: Str::new(), raw_pair_value: false }, section: Str::new(), short_help: true, complete: Str::new(), choices: Vec::new() });
heme_cli::arg(v0, v1, Str::lit("unsafe_html"), <bool as heme_cli::Value>::kind(), heme_cli::Attrs { role: heme_cli::ArgRole::Flag { short: Str::new(), long: Str::lit("unsafe-html"), aliases: Vec::new(), negatable: false, default: None }, help: Str::lit("Trust raw HTML, and all URL schemes with --commonmark or --gfm"), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: false, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: <bool as heme_cli::Value>::choices() });
heme_cli::arg(v0, v1, Str::lit("width"), heme_cli::Kind::Many, heme_cli::Attrs { role: heme_cli::ArgRole::Option { short: Str::new(), long: Str::lit("width"), aliases: Vec::new(), last_wins: false, arity: 1, value_name: Str::lit("N"), default: None }, help: Str::lit("Wrap ANSI at N columns (default 80)"), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: true, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::lit("none"), choices: Vec::new() });
heme_cli::arg(v0, v1, Str::lit("version"), <bool as heme_cli::Value>::kind(), heme_cli::Attrs { role: heme_cli::ArgRole::Flag { short: Str::lit("V"), long: Str::lit("version"), aliases: Vec::new(), negatable: false, default: None }, help: Str::lit("Print the version"), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: false, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: <bool as heme_cli::Value>::choices() });
heme_cli::arg(v0, v1, Str::lit("file"), heme_cli::Kind::Maybe, heme_cli::Attrs { role: heme_cli::ArgRole::Positional { value_name: Str::new(), default: None }, help: Str::lit("Read FILE or stdin (omitted or -); -- - reads a file named -"), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: true, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::lit("files"), choices: Vec::new() });

}
}
