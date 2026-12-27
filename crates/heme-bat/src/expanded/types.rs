//! `apps/bbat/expanded/types.blood`.
use crate::*;

// Defined in apps/bbat/types.blood:8 as
//     @derive(Copy, std.Eq, cli.Value)
//     pub enum DecoWhen { Auto, Always, Never }
impl heme_cli::Value for DecoWhen {
fn choices() -> Vec<Str> {
vec![Str::lit("auto"), Str::lit("always"), Str::lit("never")]
}
fn kind() -> heme_cli::Kind {
heme_cli::Kind::One
}
fn read(v0: Vec<Str>) -> Result<DecoWhen, heme_cli::ValueError> {
let v1: Str = heme_cli::last(&v0);
if v1 == "auto" {
Ok(DecoWhen::Auto)
} else if v1 == "always" {
Ok(DecoWhen::Always)
} else if v1 == "never" {
Ok(DecoWhen::Never)
} else {
Err(heme_cli::ValueError { text: v1.clone(), expected: Str::lit("one of: auto, always, never"), detail: Str::new() })
}
}
}

// Defined in apps/bbat/types.blood:11 as
//     @derive(Copy, std.Eq, cli.Value)
//     pub enum PagingWhen { Auto, Always, Never }
impl heme_cli::Value for PagingWhen {
fn choices() -> Vec<Str> {
vec![Str::lit("auto"), Str::lit("always"), Str::lit("never")]
}
fn kind() -> heme_cli::Kind {
heme_cli::Kind::One
}
fn read(v0: Vec<Str>) -> Result<PagingWhen, heme_cli::ValueError> {
let v1: Str = heme_cli::last(&v0);
if v1 == "auto" {
Ok(PagingWhen::Auto)
} else if v1 == "always" {
Ok(PagingWhen::Always)
} else if v1 == "never" {
Ok(PagingWhen::Never)
} else {
Err(heme_cli::ValueError { text: v1.clone(), expected: Str::lit("one of: auto, always, never"), detail: Str::new() })
}
}
}

// Defined in apps/bbat/types.blood:14 as
//     @derive(Copy, std.Eq, cli.Value)
//     pub enum WrapMode { Auto, Character, Never }
impl heme_cli::Value for WrapMode {
fn choices() -> Vec<Str> {
vec![Str::lit("auto"), Str::lit("character"), Str::lit("never")]
}
fn kind() -> heme_cli::Kind {
heme_cli::Kind::One
}
fn read(v0: Vec<Str>) -> Result<WrapMode, heme_cli::ValueError> {
let v1: Str = heme_cli::last(&v0);
if v1 == "auto" {
Ok(WrapMode::Auto)
} else if v1 == "character" {
Ok(WrapMode::Character)
} else if v1 == "never" {
Ok(WrapMode::Never)
} else {
Err(heme_cli::ValueError { text: v1.clone(), expected: Str::lit("one of: auto, character, never"), detail: Str::new() })
}
}
}

// Defined in apps/bbat/types.blood:17 as
//     @derive(Copy, std.Eq, cli.Value)
//     pub enum StripAnsiMode { Auto, Always, Never }
impl heme_cli::Value for StripAnsiMode {
fn choices() -> Vec<Str> {
vec![Str::lit("auto"), Str::lit("always"), Str::lit("never")]
}
fn kind() -> heme_cli::Kind {
heme_cli::Kind::One
}
fn read(v0: Vec<Str>) -> Result<StripAnsiMode, heme_cli::ValueError> {
let v1: Str = heme_cli::last(&v0);
if v1 == "auto" {
Ok(StripAnsiMode::Auto)
} else if v1 == "always" {
Ok(StripAnsiMode::Always)
} else if v1 == "never" {
Ok(StripAnsiMode::Never)
} else {
Err(heme_cli::ValueError { text: v1.clone(), expected: Str::lit("one of: auto, always, never"), detail: Str::new() })
}
}
}

// Defined in apps/bbat/types.blood:20 as
//     @derive(Copy, std.Eq, cli.Value)
//     pub enum ShowAllNotation { Unicode, Caret }
impl heme_cli::Value for ShowAllNotation {
fn choices() -> Vec<Str> {
vec![Str::lit("unicode"), Str::lit("caret")]
}
fn kind() -> heme_cli::Kind {
heme_cli::Kind::One
}
fn read(v0: Vec<Str>) -> Result<ShowAllNotation, heme_cli::ValueError> {
let v1: Str = heme_cli::last(&v0);
if v1 == "unicode" {
Ok(ShowAllNotation::Unicode)
} else if v1 == "caret" {
Ok(ShowAllNotation::Caret)
} else {
Err(heme_cli::ValueError { text: v1.clone(), expected: Str::lit("one of: unicode, caret"), detail: Str::new() })
}
}
}
