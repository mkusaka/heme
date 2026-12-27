//! Translated from `std.ffi.CStr`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/ffi/cstr.blood
impl CStr {
    /// Raw `const char *` address; traps `use_after_free` if `c` is null or its `Arena` frame rewound.
    pub fn as_ptr(self) -> u64 {
        match self {
            CStr::Raw(addr) => rt::rt::ffi_arena_cstr_ptr(addr),
        }
    }
}

// std/ffi/cstr.blood
impl CStr {
    /// Copies `bytes` and a trailing NUL into the current arena. Rejects any interior NUL.
    pub fn from_bytes(bytes: &[u8]) -> Result<CStr, Malformed> {
        let nul: u64 = rt::bytes::find_byte(bytes, 0, bytes.len() as u64, 0);
        if nul < bytes.len() as u64 {
            return Err(Malformed { at: nul });
        }
        Ok(CStr::Raw(rt::rt::ffi_cstr_arena_bytes(bytes)))
    }
}

// std/ffi/cstr.blood
impl CStr {
    /// Copies `s` and a trailing NUL into the current arena. Rejects any interior NUL.
    pub fn from_str(s: &str) -> Result<CStr, Malformed> {
        let b = s.as_bytes();
        let nul: u64 = rt::bytes::find_byte(b, 0, b.len() as u64, 0);
        if nul < b.len() as u64 {
            return Err(Malformed { at: nul });
        }
        Ok(CStr::Raw(rt::rt::ffi_cstr_arena(s)))
    }
}

// std/ffi/cstr.blood
impl CStr {
    /// Copies `c` into an owned UTF-8 `str`; traps `use_after_free` if `c` is null or its `Arena` frame rewound.
    pub fn to_str(self) -> Result<Str, Malformed> {
        match self {
            CStr::Raw(addr) => rt::rt::ffi_arena_cstr_to_str(addr),
        }
    }
}
