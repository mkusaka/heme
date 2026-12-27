//! Translated from `std.sys.EnvMap`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/env.blood
impl EnvMap {
    /// An empty map using an explicit `case_mode`.
    pub fn empty_in(case_mode: EnvCase) -> EnvMap {
        EnvMap {
            case_mode,
            entries: Vec::new(),
        }
    }
}

// std/sys/env.blood
impl EnvMap {
    /// Clones all stored raw `(key, value)` entries in order.
    pub fn entries_bytes(&self) -> Vec<EnvEntryBytes> {
        rt::clone_vec(&self.entries)
    }
}

// std/sys/env.blood
impl EnvMap {
    /// Builds a map using `case_mode` from `pairs`, preserving order (first-wins on lookup).
    pub fn from_in(case_mode: EnvCase, pairs: &[(Str, Str)]) -> Result<EnvMap, Malformed> {
        let mut entries: Vec<EnvEntryBytes> = Vec::with_capacity(pairs.len());
        for pair in pairs.iter() {
            rt::env_validate_key_str(&pair.0)?;
            rt::env_validate_value_str(&pair.1)?;
            entries.push(EnvEntryBytes {
                key: rt::env_bytes_from_str(&pair.0),
                value: rt::env_bytes_from_str(&pair.1),
            });
        }
        Ok(EnvMap { case_mode, entries })
    }
}

// std/sys/env.blood
impl EnvMap {
    /// Strict UTF-8 lookup (first-wins). Returns `None` when `name` is invalid, unset, or the value
    /// is not valid UTF-8.
    pub fn get(&self, name: &str) -> Option<Str> {
        match rt::env_find_str(self, name) {
            None => None,
            Some(idx) => match 'try_1: {
                Ok(Some(
                    match bytes_to_str(&self.entries[idx as usize].value) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                ))
            } {
                Ok(v) => v,
                Err(Malformed { .. }) => None,
            },
        }
    }
}

// std/sys/env.blood
impl EnvMap {
    /// Lossless raw-byte lookup (first-wins). Returns `None` only when `name` is invalid or unset.
    pub fn get_bytes(&self, name: &str) -> Option<Bytes> {
        match rt::env_find_str(self, name) {
            None => None,
            Some(idx) => Some(rt::clone_vec(&self.entries[idx as usize].value)),
        }
    }
}

// std/sys/env.blood
impl EnvMap {
    /// Applies `patch`'s validated operations in order, reusing `m`'s `case_mode`.
    pub fn apply(self, patch: &EnvPatch) -> EnvMap {
        let mut out: EnvMap = self;
        for op in patch.ops.iter() {
            match op {
                EnvPatchOp::Set { key, value } => {
                    let case_mode = out.case_mode;
                    rt::env_entries_set_owned(
                        &mut out.entries,
                        case_mode,
                        rt::env_bytes_from_slice(key),
                        rt::env_bytes_from_slice(value),
                    )
                }
                EnvPatchOp::Unset(key) => {
                    let case_mode = out.case_mode;
                    rt::env_entries_unset_bytes(&mut out.entries, case_mode, key)
                }
            }
        }
        out
    }
}

// std/sys/env.blood
impl EnvMap {
    /// An empty map using `EnvCase.host()`.
    pub fn empty() -> EnvMap {
        rt::EnvMap::empty_in(rt::EnvCase::host())
    }
}

// std/sys/env.blood
impl EnvMap {
    /// The number of stored entries.
    #[inline]
    pub fn len(&self) -> u64 {
        self.entries.len() as u64
    }
}

// std/sys/env.blood
impl EnvMap {
    /// The name-matching rule governing this map.
    #[inline]
    pub fn case_mode(&self) -> EnvCase {
        self.case_mode
    }
}

// std/sys/env.blood
#[cfg(test)]
impl EnvMap {
    /// Builds a map using `EnvCase.host()` from `pairs`, preserving order (first-wins on lookup).
    pub fn from(pairs: &[(Str, Str)]) -> Result<EnvMap, Malformed> {
        rt::EnvMap::from_in(rt::EnvCase::host(), pairs)
    }
}

// std/sys/env.blood
#[cfg(test)]
impl EnvMap {
    /// Raw-byte counterpart to [[std.sys.EnvMap.set]].
    pub fn set_bytes(self, key: &[u8], value: &[u8]) -> Result<EnvMap, Malformed> {
        rt::env_validate_key_bytes(key)?;
        rt::env_validate_value_bytes(value)?;
        let mut out: EnvMap = self;
        {
            let case_mode = out.case_mode;
            rt::env_entries_set_owned(
                &mut out.entries,
                case_mode,
                rt::env_bytes_from_slice(key),
                rt::env_bytes_from_slice(value),
            )
        };
        Ok(out)
    }
}

// std/sys/env.blood
#[cfg(test)]
impl EnvMap {
    /// Whether this map holds no entries.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

// std/sys/env.blood
#[cfg(test)]
impl EnvMap {
    /// Sets `key` to `value`, replacing the first matching entry in place and removing any later
    /// case-matching duplicates.
    pub fn set(self, key: &str, value: &str) -> Result<EnvMap, Malformed> {
        rt::env_validate_key_str(key)?;
        rt::env_validate_value_str(value)?;
        let mut out: EnvMap = self;
        {
            let case_mode = out.case_mode;
            rt::env_entries_set_owned(
                &mut out.entries,
                case_mode,
                rt::env_bytes_from_str(key),
                rt::env_bytes_from_str(value),
            )
        };
        Ok(out)
    }
}

// std/sys/env.blood
#[cfg(test)]
impl EnvMap {
    /// Removes every entry matching `key` under this map's `case_mode`. Invalid keys are no-ops.
    pub fn unset(self, key: &str) -> EnvMap {
        if !rt::env_key_str_ok(key) {
            return self;
        }
        let mut out: EnvMap = self;
        let mode: EnvCase = out.case_mode;
        out.entries
            .retain(|e| !rt::env_key_matches_str(mode, &e.key, key));
        out
    }
}

// std/sys/env.blood
#[cfg(test)]
impl EnvMap {
    /// Wraps already-split raw entries after validating every key and value, preserving order
    /// (first-wins on lookup).
    pub fn from_entries_in(
        case_mode: EnvCase,
        entries: Vec<EnvEntryBytes>,
    ) -> Result<EnvMap, Malformed> {
        for entry in entries.iter() {
            rt::env_validate_key_bytes(&entry.key)?;
            rt::env_validate_value_bytes(&entry.value)?;
        }
        Ok(EnvMap { case_mode, entries })
    }
}
