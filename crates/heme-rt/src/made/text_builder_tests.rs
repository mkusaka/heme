//! Translated from `std.text.builder_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::text::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/builder_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static CONST_SAMPLE: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::text::builder_tests::build_const_sample());

// std/text/builder_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_from_bytes_malformed(bad: &[u8], want_at: u64) {
    let mut raw: Bytes = Bytes::new();
    rt::push_bytes(&mut raw, bad);
    let got: Option<u64> = match 'try_1: {
        let _ = match rt::Builder::from_bytes(raw) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    };
    assert!(matches!(got, Some(at) if at == want_at));
}

// std/text/builder_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_push_utf8_malformed(
    b: &mut Builder,
    bad: &[u8],
    want_at: u64,
    want_text: &str,
) {
    let got: Option<u64> = match 'try_1: {
        match b.push_utf8(bad) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    };
    assert!(matches!(got, Some(at) if at == want_at));
    assert_eq!(&*b.to_str(), AsRef::<str>::as_ref(&want_text));
}

// std/text/builder_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_finish_non_empty(b: Builder) -> Str {
    let _budget = AllocBudget::new(0);
    b.finish()
}

// std/text/builder_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_reuse_cycle(b: &mut Builder, label: &str, n: i64, u: u64) -> Str {
    let _budget = AllocBudget::new(0);
    b.clear();
    b.push_str(label);
    {
        let byte = b':';
        b.push_byte(byte)
    };
    b.push_i64(n);
    {
        let byte = b'/';
        b.push_byte(byte)
    };
    b.push_u64(u);
    b.push_hex(u, 4, Case::Lower);
    b.push_char(rt::text::Char(0x20AC));
    b.push_utf8_lossy(b"ok");
    b.push_line("");
    // <= 23 bytes stays inline SSO when snapshotting a short prefix.
    // <= 23 bytes stays inline SSO when snapshotting a short prefix.
    b.truncate(4);
    b.to_str()
}

// std/text/builder_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn build_const_sample() -> Str {
    let mut b: Builder = rt::Builder::with_capacity(64);
    b.push_str("v=");
    b.push_u64(42);
    {
        let byte = b',';
        b.push_byte(byte)
    };
    b.push_i64(-7);
    b.push_char(rt::text::Char(0x00E9));
    b.push_char(rt::text::Char(0x1F600));
    b.finish()
}
