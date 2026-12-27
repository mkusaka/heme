//! Translated from `std.sys.EnvPatch`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/env.blood
impl EnvPatch {
    /// An empty patch.
    pub fn new() -> EnvPatch {
        EnvPatch { ops: Vec::new() }
    }
}

// std/sys/env.blood
impl EnvPatch {
    /// Appends a validated `Set(key, value)` operation.
    pub fn set(self, key: &str, value: &str) -> Result<EnvPatch, Malformed> {
        rt::env_validate_key_str(key)?;
        rt::env_validate_value_str(value)?;
        let mut out: EnvPatch = self;
        out.ops.push(EnvPatchOp::Set {
            key: rt::env_bytes_from_str(key),
            value: rt::env_bytes_from_str(value),
        });
        Ok(out)
    }
}

// std/sys/env.blood
impl EnvPatch {
    /// Raw-byte counterpart to [[std.sys.EnvPatch.set]].
    pub fn set_bytes(self, key: &[u8], value: &[u8]) -> Result<EnvPatch, Malformed> {
        rt::env_validate_key_bytes(key)?;
        rt::env_validate_value_bytes(value)?;
        let mut out: EnvPatch = self;
        out.ops.push(EnvPatchOp::Set {
            key: rt::env_bytes_from_slice(key),
            value: rt::env_bytes_from_slice(value),
        });
        Ok(out)
    }
}

// std/sys/env.blood
impl EnvPatch {
    /// Appends an `Unset(key)` operation. Invalid keys cannot match any valid `EnvMap` entry and are
    /// skipped so the patch never stores an illegal name.
    pub fn unset(self, key: &str) -> EnvPatch {
        if !rt::env_key_str_ok(key) {
            return self;
        }
        let mut out: EnvPatch = self;
        out.ops.push(EnvPatchOp::Unset(rt::env_bytes_from_str(key)));
        out
    }
}
