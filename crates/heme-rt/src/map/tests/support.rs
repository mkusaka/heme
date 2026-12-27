//! What the tests use from other parts of `std`.
use crate::NotFound;

pub type Bytes = Vec<u8>;

pub mod text {
    pub fn push_byte(s: &mut crate::Str, b: u8) {
        assert!(b < 128);
        s.push(char::from(b));
    }
    pub fn push(s: &mut crate::Str, t: &str) {
        s.push_str(t);
    }
    pub fn from_scalar(c: u32) -> crate::Str {
        char::from_u32(c).unwrap_or('\u{fffd}').into()
    }
    pub fn show(v: &impl std::fmt::Display) -> crate::Str {
        crate::Str::from(v.to_string())
    }
    pub fn with_capacity(n: u64) -> crate::Str {
        crate::Str::with_capacity(n as usize)
    }
}

pub fn set_at(b: &mut [u8], at: u64, v: u8) -> Result<(), NotFound> {
    *b.get_mut(at as usize).ok_or(NotFound {})? = v;
    Ok(())
}

pub fn now_ns() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap().as_nanos() as u64
}

/// Runs `f`, which has to panic with a message that holds `want`.
pub fn expect_trap_msg(want: &str, f: impl FnOnce()) {
    let e = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).expect_err("no panic");
    let m = e.downcast_ref::<crate::Str>().cloned();
    let m = m.or_else(|| {
        e.downcast_ref::<&str>()
            .map(|s| crate::Str::from(s.to_string()))
    });
    assert!(m.as_deref().unwrap_or("").contains(want), "{m:?}");
}

/// Keeps the trait `Piece` out of scope.
#[allow(dead_code)]
pub struct NoPiece;
