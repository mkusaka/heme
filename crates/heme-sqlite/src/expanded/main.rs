//! `apps/bsqlite/expanded/main.blood`.
use crate::*;

// Defined in apps/bsqlite/main.blood:7 as
//     @derive(cli.Command)
//     priv struct Cli {
//         // The two switches are counts, not bools: a count keeps the parser total, so a second
//         // occurrence is refused here with the same `Duplicate` block a single-value option renders.
//         @cli.Command(count: true, help: "print column names as the first row") priv header: u8,
//         @cli.Command(count: true, help: "print the query plan on stderr") priv plan: u8,
//         @cli.Command(positional: true, value_name: "DB", help: "SQLite database file or :memory: for a private database") priv db: str,
//         @cli.Command(positional: true, value_name: "SQL", help: "SQL script (default: standard input)") priv sql: Option<str>,
//     }
impl heme_cli::Command for Cli {
fn decode(v0: &heme_cli::Matches, v1: heme_cli::CmdId) -> Result<Cli, heme_cli::Usage> {
let v2: u8 = heme_cli::count_u8(v0, v1, "header");
let v3: u8 = heme_cli::count_u8(v0, v1, "plan");
let v4: Str = heme_cli::last(&heme_cli::texts(v0, v1, "db"));
let v5: Option<Str> = <Option<Str> as heme_cli::Value>::read(heme_cli::texts(v0, v1, "sql")).map_err(|v5| heme_cli::invalid(v0, v1, "sql", &v5.text, &v5.expected, &v5.detail))?;
let v6: Cli = Cli { header: v2, plan: v3, db: v4, sql: v5 };
Ok(v6)
}
fn header() -> heme_cli::Header {
heme_cli::Header { name: Str::lit("cli"), about: Str::lit("Run a SQL script against a SQLite database or :memory:."), version: Str::new(), after_help: Str::new() }
}
fn spec(v0: &mut heme_cli::Spec, v1: heme_cli::CmdId) {
buf_reserve(&mut v0.args, 4);
heme_cli::arg(v0, v1, Str::lit("header"), heme_cli::Kind::Flag, heme_cli::Attrs { role: heme_cli::ArgRole::Count { short: Str::new(), long: Str::lit("header"), aliases: Vec::new() }, help: Str::lit("print column names as the first row"), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: false, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: Vec::new() });
heme_cli::arg(v0, v1, Str::lit("plan"), heme_cli::Kind::Flag, heme_cli::Attrs { role: heme_cli::ArgRole::Count { short: Str::new(), long: Str::lit("plan"), aliases: Vec::new() }, help: Str::lit("print the query plan on stderr"), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: false, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: Vec::new() });
heme_cli::arg(v0, v1, Str::lit("db"), <Str as heme_cli::Value>::kind(), heme_cli::Attrs { role: heme_cli::ArgRole::Positional { value_name: Str::lit("DB"), default: None }, help: Str::lit("SQLite database file or :memory: for a private database"), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: false, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: <Str as heme_cli::Value>::choices() });
heme_cli::arg(v0, v1, Str::lit("sql"), <Option<Str> as heme_cli::Value>::kind(), heme_cli::Attrs { role: heme_cli::ArgRole::Positional { value_name: Str::lit("SQL"), default: None }, help: Str::lit("SQL script (default: standard input)"), opts: heme_cli::ArgOptions { default_missing: Str::new(), delimiter: Str::new(), negate: Vec::new(), expand: Vec::new(), allow_hyphen_values: false, allow_non_letter_hyphens: false, trailing_var_arg: false, prescan: false, early_exit: false, require: Vec::new(), conflicts: Vec::new(), env: Str::new(), raw_bytes: false, raw_pair_value: false }, section: Str::new(), hidden: false, short_help: true, complete: Str::new(), choices: <Option<Str> as heme_cli::Value>::choices() });

}
}
