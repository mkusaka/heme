//! Command-line parsing: a Rust port of Blood's `std/cli`.
//!
//! A [`Spec`] holds every command and argument of a program. The matcher, the help page, the error
//! messages and the completion scripts all read it, so they cannot disagree.
//!
//! ```
//! use heme_cli::{Attrs, Kind, ROOT, Spec};
//!
//! let mut spec = Spec::new("app", "Does things").version("app 1.0");
//! spec.arg(ROOT, "depth", Kind::One, Attrs::option().short("d").default("3"));
//! spec.arg(ROOT, "path", Kind::Many, Attrs::positional());
//! let m = spec.matches(&["-d", "5", "src"]).unwrap();
//! assert_eq!(m.texts(ROOT, "depth"), ["5"]);
//! assert_eq!(m.texts(ROOT, "path"), ["src"]);
//! ```
mod complete;
mod error;
mod help;
mod hits;
mod matches;
mod parse;
mod scan;
mod spec;
mod text;
mod value;

pub use complete::Shell;
pub use error::{ErrorStyle, ParseError};
pub use help::HelpLevel;
pub use matches::{Matches, RawOperand};
pub use parse::{Usage, UsageKind};
pub use spec::{Arg, ArgId, Attrs, Cmd, CmdId, EnvVal, Hit, Kind, Options, ROOT, Role, Spec};
pub use text::kebab_name;
pub use value::{ColorMode, Toggle, Value, ValueError, read_u64};

/// An argument that is not UTF-8.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Utf8Error {
    /// The position on the command line, from 1.
    pub index: usize,
    /// The first byte that is wrong, or the length when the text ends inside a character.
    pub at: usize,
    /// The byte at `at`, or 0 at the end.
    pub byte: u8,
}

impl std::fmt::Display for Utf8Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let Utf8Error { index, at, byte } = self;
        write!(
            f,
            "argument {index} is not valid UTF-8 (byte {at}: 0x{byte:02x})"
        )
    }
}

impl std::error::Error for Utf8Error {}

impl Utf8Error {
    /// The error in `bytes`, which are a part of argument `index` that starts at `base`.
    fn of(index: usize, base: usize, bytes: &[u8], e: std::str::Utf8Error) -> Utf8Error {
        let at = first_bad(bytes, e);
        Utf8Error {
            index,
            at: base + at,
            byte: bytes.get(at).copied().unwrap_or(0),
        }
    }
}

/// Where text goes wrong. A sequence that breaks off is reported at the byte that should have
/// continued it, or at the end of the text.
pub fn first_bad(bytes: &[u8], e: std::str::Utf8Error) -> usize {
    let from = e.valid_up_to();
    match e.error_len() {
        None => bytes.len(),
        Some(_) if !(0xc2..=0xf4).contains(&bytes[from]) => from,
        Some(n) => from + n,
    }
}

/// All arguments as text, or the first one that is not.
pub fn decode_words(raw: &[Vec<u8>]) -> Result<Vec<String>, Utf8Error> {
    let word = |(i, w): (usize, &Vec<u8>)| match std::str::from_utf8(w) {
        Ok(s) => Ok(s.to_string()),
        Err(e) => Err(Utf8Error::of(i + 1, 0, w, e)),
    };
    raw.iter().enumerate().map(word).collect()
}

#[cfg(test)]
mod tests;
