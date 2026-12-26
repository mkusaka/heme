//! Everything that ends a run early, and its one-line diagnostic.
use crate::parse::{ParseError, Problem};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

#[derive(Debug)]
pub enum Fault {
    Usage(String),
    Csv(ParseError),
    /// `byte` is 1-based within the decoded field.
    Utf8 {
        line: u64,
        byte: usize,
    },
    Io {
        path: String,
        error: std::io::Error,
    },
    /// Nobody reads standard output any more; not a failure.
    Closed,
}

pub type Res<T> = Result<T, Fault>;

impl From<ParseError> for Fault {
    fn from(e: ParseError) -> Self {
        Fault::Csv(e)
    }
}

pub fn usage<T>(msg: impl Into<String>) -> Res<T> {
    Err(Fault::Usage(msg.into()))
}

pub fn io(path: impl AsRef<OsStr>) -> impl Fn(std::io::Error) -> Fault {
    move |error| Fault::Io {
        path: shown(&path),
        error,
    }
}

/// A path for diagnostics: ill-formed bytes appear as `\xHH`.
pub fn shown(path: impl AsRef<OsStr>) -> String {
    let mut out = String::new();
    for chunk in path.as_ref().as_bytes().utf8_chunks() {
        out.push_str(chunk.valid());
        for b in chunk.invalid() {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    out
}

/// Offset of the byte that makes `s` ill-formed UTF-8 (its length when `s`
/// ends inside a sequence).
pub fn bad_utf8(s: &[u8]) -> Option<usize> {
    let e = std::str::from_utf8(s).err()?;
    let at = e.valid_up_to();
    Some(match e.error_len() {
        None => s.len(),
        Some(n) if (0xC2..=0xF4).contains(&s[at]) => at + n,
        Some(_) => at,
    })
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Usage(msg) => f.write_str(msg),
            Fault::Csv(e) => {
                let what = match e.problem {
                    Problem::UnclosedQuote => "unclosed quote",
                    Problem::BareQuote => "quote inside an unquoted field",
                    Problem::TrailingAfterQuote => "text after a closing quote",
                    Problem::FieldTooLarge => "field over its cap",
                    Problem::TooManyFields => "too many fields in a row",
                };
                write!(f, "{what} at line {}, byte {}", e.line, e.offset)
            }
            Fault::Utf8 { line, byte } => {
                write!(
                    f,
                    "field is not valid UTF-8 at line {line}, field byte {byte}"
                )
            }
            Fault::Io { path, error } => {
                // Upstream names the output when there is no path to show.
                let path = if path.is_empty() { "<stdout>" } else { path };
                let text = error.to_string();
                // Drop Rust's " (os error N)" suffix.
                let end = text.find(" (os error").unwrap_or(text.len());
                write!(f, "{path}: {}", &text[..end])
            }
            Fault::Closed => f.write_str("standard output is closed"),
        }
    }
}
