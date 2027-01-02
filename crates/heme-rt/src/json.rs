//! `std.json`: the entry points. The writers are translated.
use crate::Str;
pub use crate::made::json::*;

/// What [`encode`] writes: anything with `std.Json`, and text that is only borrowed.
pub trait Encode {
    fn write(&self, out: &mut [u8], at: &mut u64);
}
impl<T: crate::Json> Encode for T {
    fn write(&self, out: &mut [u8], at: &mut u64) {
        self.to_json(out, at);
    }
}
impl Encode for str {
    fn write(&self, out: &mut [u8], at: &mut u64) {
        put_str(out, at, self);
    }
}

// Native blood2rs uses String for owned Blood text. Keep the same reader,
// cursor advances, and failure payload as the original Str implementation.
impl crate::Json for String {
    fn to_json(&self, out: &mut [u8], at: &mut u64) {
        put_str(out, at, self);
    }

    fn from_json(bytes: &[u8], at: &mut u64) -> Result<Self, Bad> {
        <Str as crate::Json>::from_json(bytes, at).map(String::from)
    }

    fn from_json_at(bytes: &[u8], at: &mut u64, depth: u64) -> Result<Self, Bad> {
        <Str as crate::Json>::from_json_at(bytes, at, depth).map(String::from)
    }

    fn absent() -> Result<Self, Bad> {
        <Str as crate::Json>::absent().map(String::from)
    }
}

/// `std.json.encode`. What `to_json` leaves in the buffer is not trusted, so it is checked for UTF-8.
pub fn encode<T: Encode + ?Sized>(x: &T) -> Str {
    let mut need: u64 = 0;
    {
        let mut scratch = [0u8; 256];
        x.write(&mut scratch, &mut need);
        if need == 0 {
            return Str::new();
        }
        if need <= 256 {
            return utf8(scratch[..need as usize].to_vec());
        }
    }
    let mut out = vec![0u8; need as usize];
    let mut at: u64 = 0;
    x.write(&mut out, &mut at);
    out.truncate(at.min(need) as usize);
    utf8(out)
}

fn utf8(b: Vec<u8>) -> Str {
    match crate::Str::from_utf8(b) {
        Ok(s) => s.into(),
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned().into(),
    }
}

#[cfg(test)]
mod native_text_tests {
    use super::{Bad, Str, decode, encode};

    fn observe_bad(x: Result<String, Bad>) -> (u64, Option<String>, String, super::Token) {
        let bad = x.unwrap_err();
        (
            bad.at,
            bad.field.map(String::from),
            String::from(bad.expected),
            bad.found,
        )
    }

    #[test]
    fn native_owned_text_uses_the_blood_json_contract() {
        for text in [r#""é""#, r#""\uD83D\uDE00""#, r#""a\u0000b""#] {
            let blood = decode::<Str>(text).unwrap();
            let native = decode::<String>(text).unwrap();
            assert_eq!(native.as_str(), &*blood);
            assert_eq!(encode(&native), encode(&blood));
        }
        assert_eq!(decode::<String>(r#""\uD800""#).unwrap(), "\u{fffd}");
        for text in [r#""\uqqqq""#, r#""text" junk"#, "7"] {
            assert_eq!(
                observe_bad(decode::<String>(text)),
                observe_bad(decode::<Str>(text).map(String::from)),
            );
        }
        let list = decode::<Vec<String>>(r#"["é","a\u0000b"]"#).unwrap();
        assert_eq!(list, ["é", "a\0b"]);
        assert_eq!(decode::<Vec<String>>(&encode(&list)).unwrap(), list);
    }
}
