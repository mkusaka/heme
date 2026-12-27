//! Types that a program reads its arguments as.
use crate::matches::RawOperand;
use crate::spec::Kind;
use std::num::IntErrorKind;
use std::str::FromStr;

/// A value that a type does not accept.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct ValueError {
    pub text: String,
    pub expected: String,
    /// Says what is wrong, instead of what is expected.
    pub detail: String,
}

impl ValueError {
    pub fn new(text: &str, expected: &str) -> ValueError {
        ValueError {
            text: text.into(),
            expected: expected.into(),
            detail: String::new(),
        }
    }
}

/// A type that can be read from the values of an argument.
pub trait Value: Sized {
    fn kind() -> Kind {
        Kind::One
    }
    /// Reads all values that were given. The last one counts, but every one has to be right.
    fn read(texts: &[String]) -> Result<Self, ValueError>;
    /// The accepted words, for help and completions.
    fn choices() -> Vec<String> {
        Vec::new()
    }
}

fn last(texts: &[String]) -> &str {
    texts.last().map_or("", |t| t)
}

/// Reads each value and returns the last one. None at all reads as an empty value.
fn each<T>(
    texts: &[String],
    read: impl Fn(&str) -> Result<T, ValueError>,
) -> Result<T, ValueError> {
    let Some((last, before)) = texts.split_last() else {
        return read("");
    };
    for t in before {
        read(t)?;
    }
    read(last)
}

fn integer<T: FromStr<Err = std::num::ParseIntError>>(
    text: &str,
    number: &str,
    range: &str,
) -> Result<T, ValueError> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    text.parse().map_err(|e: std::num::ParseIntError| {
        // A long number that is broken at the end overflows before that shows.
        let overflows = matches!(
            e.kind(),
            IntErrorKind::PosOverflow | IntErrorKind::NegOverflow
        ) && digits.bytes().all(|b| b.is_ascii_digit());
        ValueError::new(text, if overflows { range } else { number })
    })
}

macro_rules! unsigned {
    ($($t:ty)*) => {$(
        impl Value for $t {
            fn read(texts: &[String]) -> Result<$t, ValueError> {
                let range = format!("a number at most {}", <$t>::MAX);
                each(texts, |t| integer(t, "a number", &range))
            }
        }
    )*};
}
macro_rules! signed {
    ($($t:ty)*) => {$(
        impl Value for $t {
            fn read(texts: &[String]) -> Result<$t, ValueError> {
                let range = format!("a number from {} to {}", <$t>::MIN, <$t>::MAX);
                each(texts, |t| integer(t, "a whole number", &range))
            }
        }
    )*};
}
macro_rules! float {
    ($($t:ty)*) => {$(
        impl Value for $t {
            fn read(texts: &[String]) -> Result<$t, ValueError> {
                each(texts, |t| t.parse().map_err(|_| ValueError::new(t, "a number")))
            }
        }
    )*};
}
unsigned!(u8 u16 u32 u64);
signed!(i8 i16 i32 i64);
float!(f32 f64);

/// A decimal number.
pub fn read_u64(text: &str) -> Result<u64, ValueError> {
    u64::read(&[text.to_string()])
}

impl Value for bool {
    fn kind() -> Kind {
        Kind::Flag
    }
    fn read(texts: &[String]) -> Result<bool, ValueError> {
        match last(texts) {
            "true" => Ok(true),
            "false" | "" => Ok(false),
            t => Err(ValueError::new(t, "true or false")),
        }
    }
}

/// A flag that can also be written `--flag=true` and `--flag=false`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Toggle {
    pub on: bool,
}

impl Value for Toggle {
    fn kind() -> Kind {
        Kind::Toggle
    }
    fn read(texts: &[String]) -> Result<Toggle, ValueError> {
        bool::read(texts).map(|on| Toggle { on })
    }
}

impl Value for String {
    fn read(texts: &[String]) -> Result<String, ValueError> {
        Ok(last(texts).into())
    }
}

impl Value for RawOperand {
    fn read(texts: &[String]) -> Result<RawOperand, ValueError> {
        Ok(RawOperand {
            path: last(texts).into(),
            after_double_dash: false,
        })
    }
}

/// When to write colors.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorMode {
    Never,
    Always,
    Auto,
}

impl Value for ColorMode {
    fn read(texts: &[String]) -> Result<ColorMode, ValueError> {
        match last(texts) {
            "never" => Ok(ColorMode::Never),
            "always" => Ok(ColorMode::Always),
            "auto" => Ok(ColorMode::Auto),
            t => Err(ValueError::new(t, "one of: never, always, auto")),
        }
    }
    fn choices() -> Vec<String> {
        ["never", "always", "auto"].map(String::from).into()
    }
}

impl<T: Value> Value for Option<T> {
    fn kind() -> Kind {
        match T::kind() {
            Kind::Flag => Kind::Flag,
            Kind::Toggle => Kind::Toggle,
            _ => Kind::Maybe,
        }
    }
    fn read(texts: &[String]) -> Result<Option<T>, ValueError> {
        if texts.is_empty() {
            return Ok(None);
        }
        T::read(texts).map(Some)
    }
    fn choices() -> Vec<String> {
        T::choices()
    }
}

impl<T: Value> Value for Vec<T> {
    fn kind() -> Kind {
        Kind::Many
    }
    fn read(texts: &[String]) -> Result<Vec<T>, ValueError> {
        texts.chunks(1).map(T::read).collect()
    }
    fn choices() -> Vec<String> {
        T::choices()
    }
}

/// The last two values.
impl<A: Value, B: Value> Value for (A, B) {
    fn read(texts: &[String]) -> Result<(A, B), ValueError> {
        match texts.rchunks_exact(2).next() {
            Some([a, b]) if texts.len().is_multiple_of(2) => Ok((
                A::read(std::slice::from_ref(a))?,
                B::read(std::slice::from_ref(b))?,
            )),
            _ => Err(ValueError::new(last(texts), "two values")),
        }
    }
}
