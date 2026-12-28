//! `apps/blood-sd/expanded/main.blood`.
use crate::*;

// Defined in apps/blood-sd/main.blood:14 as
//     @derive(cli.Command)
//     priv struct RawCli {
//         @cli.Command(short: "F") fixed_strings: bool,
//         @cli.Command(short: "p") preview: bool,
//         @cli.Command(short: "n", last_wins: true, default: "0") max_replacements: u64,
//         @cli.Command(short: "f") flags: Vec<str>,
//         @cli.Command(short: "s") stdin: bool,
//         json: bool,
//         @cli.Command(positional: true) find: str,
//         @cli.Command(positional: true) repl: str,
//         @cli.Command(positional: true) files: Vec<cli.RawOperand>,
//     }
impl heme_cli::Command for RawCli {
fn decode(v0: &heme_cli::Matches, v1: heme_cli::CmdId) -> Result<RawCli, heme_cli::Usage> {
let v2: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "fixed_strings")).map_err(|v2| heme_cli::invalid(v0, v1, "fixed_strings", &v2.text, &v2.expected, &v2.detail))?;
let v3: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "preview")).map_err(|v3| heme_cli::invalid(v0, v1, "preview", &v3.text, &v3.expected, &v3.detail))?;
let v4: u64 = <u64 as heme_cli::Value>::read(heme_cli::texts(v0, v1, "max_replacements")).map_err(|v4| heme_cli::invalid(v0, v1, "max_replacements", &v4.text, &v4.expected, &v4.detail))?;
let v5: Vec<Str> = <Vec<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v1, "flags")).map_err(|v5| heme_cli::invalid(v0, v1, "flags", &v5.text, &v5.expected, &v5.detail))?;
let v6: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "stdin")).map_err(|v6| heme_cli::invalid(v0, v1, "stdin", &v6.text, &v6.expected, &v6.detail))?;
let v7: bool = <bool as heme_cli::Value>::read(heme_cli::texts(v0, v1, "json")).map_err(|v7| heme_cli::invalid(v0, v1, "json", &v7.text, &v7.expected, &v7.detail))?;
let v8: Str = heme_cli::last(&heme_cli::texts(v0, v1, "find"));
let v9: Str = heme_cli::last(&heme_cli::texts(v0, v1, "repl"));
let v10: Vec<heme_cli::RawOperand> = heme_cli::raw_operands(v0, v1, "files");
let v11: RawCli = RawCli { fixed_strings: v2, preview: v3, max_replacements: v4, flags: v5, stdin: v6, json: v7, find: v8, repl: v9, files: v10 };
Ok(v11)
}
fn header() -> heme_cli::Header {
heme_cli::Header { name: Str::lit("raw-cli"), about: Str::new(), version: Str::new(), after_help: Str::new() }
}
fn spec(v0: &mut heme_cli::Spec, v1: heme_cli::CmdId) {
buf_reserve(&mut v0.args, 9);
heme_cli::arg(v0, v1, Str::lit("fixed_strings"), <bool as heme_cli::Value>::kind(), heme_cli::Attrs { role: heme_cli::ArgRole::Flag { short: Str::lit("F"), long: Str::lit("fixed-strings"), aliases: Vec::new(), negatable: false, default: None }, help: Str::new(), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: false, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: <bool as heme_cli::Value>::choices() });
heme_cli::arg(v0, v1, Str::lit("preview"), <bool as heme_cli::Value>::kind(), heme_cli::Attrs { role: heme_cli::ArgRole::Flag { short: Str::lit("p"), long: Str::lit("preview"), aliases: Vec::new(), negatable: false, default: None }, help: Str::new(), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: false, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: <bool as heme_cli::Value>::choices() });
heme_cli::arg(v0, v1, Str::lit("max_replacements"), <u64 as heme_cli::Value>::kind(), heme_cli::Attrs { role: heme_cli::ArgRole::Option { short: Str::lit("n"), long: Str::lit("max-replacements"), aliases: Vec::new(), last_wins: true, arity: 1, value_name: Str::new(), default: Some(Str::lit("0")) }, help: Str::new(), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: false, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: <u64 as heme_cli::Value>::choices() });
heme_cli::arg(v0, v1, Str::lit("flags"), <Vec<Str> as heme_cli::Value>::kind(), heme_cli::Attrs { role: heme_cli::ArgRole::Option { short: Str::lit("f"), long: Str::lit("flags"), aliases: Vec::new(), last_wins: false, arity: 1, value_name: Str::new(), default: None }, help: Str::new(), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: false, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: <Vec<Str> as heme_cli::Value>::choices() });
heme_cli::arg(v0, v1, Str::lit("stdin"), <bool as heme_cli::Value>::kind(), heme_cli::Attrs { role: heme_cli::ArgRole::Flag { short: Str::lit("s"), long: Str::lit("stdin"), aliases: Vec::new(), negatable: false, default: None }, help: Str::new(), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: false, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: <bool as heme_cli::Value>::choices() });
heme_cli::arg(v0, v1, Str::lit("json"), <bool as heme_cli::Value>::kind(), heme_cli::Attrs { role: heme_cli::ArgRole::Flag { short: Str::new(), long: Str::lit("json"), aliases: Vec::new(), negatable: false, default: None }, help: Str::new(), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: false, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: <bool as heme_cli::Value>::choices() });
heme_cli::arg(v0, v1, Str::lit("find"), <Str as heme_cli::Value>::kind(), heme_cli::Attrs { role: heme_cli::ArgRole::Positional { value_name: Str::new(), default: None }, help: Str::new(), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: false, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: <Str as heme_cli::Value>::choices() });
heme_cli::arg(v0, v1, Str::lit("repl"), <Str as heme_cli::Value>::kind(), heme_cli::Attrs { role: heme_cli::ArgRole::Positional { value_name: Str::new(), default: None }, help: Str::new(), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: false, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: <Str as heme_cli::Value>::choices() });
heme_cli::arg(v0, v1, Str::lit("files"), heme_cli::Kind::Many, heme_cli::Attrs { role: heme_cli::ArgRole::Positional { value_name: Str::new(), default: None }, help: Str::new(), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: true, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: Vec::new() });

}
}
