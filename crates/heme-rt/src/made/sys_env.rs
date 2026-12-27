//! Translated from `std.sys.env`.
pub use crate::made::sys_env_test_control as test_control;
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/layers.blood
/// A `std.sys.Env` answered from memory: a test seeds variables, arguments and a host name via
/// `std.sys.Env.Test.*`, and every read is a pure table lookup. Provide `std.sys.Env.Test` alone —
/// each `provide` creates fresh empty state with host name `"test-host"` shared by `std.sys.Env`
/// and `std.sys.Env.TestControl`.
pub struct Test {
    state: std::sync::Arc<rt::sync::Mutex<EnvTestState>>,
}
impl Test {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(rt::test::env_test_empty()));
        let layer = std::sync::Arc::new(Self { state });
        let guard_0 = ENV.provide(layer.clone());
        let guard_1 = TEST_CONTROL.provide(layer);
        (guard_1, guard_0)
    }
}
impl Env for Test {
    fn var(&self, name: &str) -> Option<Str> {
        rt::test::env_test_var(&self.state, name)
    }
    fn var_bytes(&self, name: &str) -> Option<Bytes> {
        rt::test::env_test_var_bytes(&self.state, name)
    }
    fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
        rt::test::env_test_vars_bytes(&self.state)
    }
    fn arg(&self, i: u64) -> Option<Str> {
        rt::test::env_test_arg(&self.state, i)
    }
    fn arg_bytes(&self, i: u64) -> Option<Bytes> {
        rt::test::env_test_arg_bytes(&self.state, i)
    }
    fn hostname(&self) -> Result<Str, IoError> {
        Ok(rt::test::env_test_hostname(&self.state))
    }
}
impl TestControl for Test {
    fn set(&self, name: &str, value: &str) {
        rt::test::env_test_set(&self.state, name, value);
    }
    fn set_bytes(&self, name: &str, value: &[u8]) -> Result<(), Malformed> {
        rt::test::env_test_set_bytes(&self.state, name, value)
    }
    fn unset(&self, name: &str) {
        rt::test::env_test_unset(&self.state, name);
    }
    fn push_arg(&self, a: &str) {
        rt::test::env_test_push_arg(&self.state, a);
    }
    fn push_arg_bytes(&self, a: &[u8]) {
        rt::test::env_test_push_arg_bytes(&self.state, a);
    }
    fn clear_args(&self) {
        rt::test::env_test_clear_args(&self.state);
    }
    fn set_hostname(&self, h: &str) {
        rt::test::env_test_set_hostname(&self.state, h);
    }
    fn var_count(&self) -> u64 {
        rt::test::env_test_var_count(&self.state)
    }
}

// std/sys/host.blood
/// The strict UTF-8 value of environment variable `name`, or `None` when it is unset, `name`
/// is invalid (empty, `=`, or NUL), or the value is not valid UTF-8. Never produces `U+FFFD`.
pub fn var(name: &str) -> Option<Str> {
    match ENV.active() {
        Some(layer) => layer.var(name),
        None => SystemEnv.var(name),
    }
}
/// Lossless raw OS bytes of environment variable `name`, or `None` only when it is unset or
/// `name` is invalid. On Windows unpaired UTF-16 surrogates use WTF-8 (matching `arg_bytes`).
pub fn var_bytes(name: &str) -> Option<Bytes> {
    match ENV.active() {
        Some(layer) => layer.var_bytes(name),
        None => SystemEnv.var_bytes(name),
    }
}
/// All environment entries as raw `(key, value)` byte pairs split once at the first `=`, in
/// layer order. Entries without `=` or with an empty key (such as Windows hidden per-drive
/// entries `=C:=...`) are omitted.
pub fn vars_bytes() -> Vec<EnvEntryBytes> {
    match ENV.active() {
        Some(layer) => layer.vars_bytes(),
        None => SystemEnv.vars_bytes(),
    }
}
/// The `i`th argument after the program's name (`argv[i + 1]`; under `blood run`, the
/// `i`th after the entry), or `None` past the last. The program's own path is
/// `std.sys.Process.self_path`. Bytes that aren't UTF-8 become `U+FFFD`; `arg_bytes` returns
/// them unchanged.
pub fn arg(i: u64) -> Option<Str> {
    match ENV.active() {
        Some(layer) => layer.arg(i),
        None => SystemEnv.arg(i),
    }
}
/// Raw OS bytes of the program's own name (`argv[0]`), or `None` when the active layer
/// provides no argument table. Layers that omit this method default to `None`.
pub fn arg0_bytes() -> Option<Bytes> {
    match ENV.active() {
        Some(layer) => layer.arg0_bytes(),
        None => SystemEnv.arg0_bytes(),
    }
}
/// Raw OS bytes of the `i`th argument after the program's name (`argv[i + 1]`), or `None`
/// past the last, without lossy `U+FFFD` decoding.
pub fn arg_bytes(i: u64) -> Option<Bytes> {
    match ENV.active() {
        Some(layer) => layer.arg_bytes(i),
        None => SystemEnv.arg_bytes(i),
    }
}
/// The machine's network name, `uname`'s `nodename`.
pub fn hostname() -> Result<Str, IoError> {
    match ENV.active() {
        Some(layer) => layer.hostname(),
        None => SystemEnv.hostname(),
    }
}

// std/sys/env.blood
/// The value of `name`, mapping both unset and empty (`""`) values to `None`.
pub fn var_non_empty(name: &str) -> Option<Str> {
    match rt::sys::env::var(name) {
        Some(value) => {
            if !value.is_empty() {
                Some(value)
            } else {
                None
            }
        }
        None => None,
    }
}

// std/test/layers.blood
/// Internal control service for `std.sys.Env.Test` (no duplicate `std.sys.Env` ops).
/// Call `std.sys.Env.Test.{set, set_bytes, unset, push_arg, push_arg_bytes, clear_args,
/// set_hostname, var_count}` rather than its ops directly; list `std.sys.Env.TestControl` in `needs { ... }` on
/// helpers that drive the test environment.
pub trait TestControl: Send + Sync {
    /// Sets `name` to `value`, replacing any earlier value (invalid names or NUL values are ignored).
    fn set(&self, name: &str, value: &str) {
        rt::service::undefined("std.sys.Env.TestControl.set")
    }
    /// Sets `name` to raw OS bytes `value`, failing `std.Malformed` on an invalid name or NUL byte.
    fn set_bytes(&self, name: &str, value: &[u8]) -> Result<(), Malformed> {
        rt::service::undefined("std.sys.Env.TestControl.set_bytes")
    }
    /// Removes `name`, as if it were never set.
    fn unset(&self, name: &str) {
        rt::service::undefined("std.sys.Env.TestControl.unset")
    }
    /// Appends `a` as the next command-line argument.
    fn push_arg(&self, a: &str) {
        rt::service::undefined("std.sys.Env.TestControl.push_arg")
    }
    /// Appends raw OS bytes `a` as the next command-line argument (lossless in `arg_bytes`,
    /// lossy `U+FFFD` in `arg`, matching `SystemEnv`).
    fn push_arg_bytes(&self, a: &[u8]) {
        rt::service::undefined("std.sys.Env.TestControl.push_arg_bytes")
    }
    /// Removes every command-line argument.
    fn clear_args(&self) {
        rt::service::undefined("std.sys.Env.TestControl.clear_args")
    }
    /// Sets the name `hostname` answers.
    fn set_hostname(&self, h: &str) {
        rt::service::undefined("std.sys.Env.TestControl.set_hostname")
    }
    /// How many variables are set.
    fn var_count(&self) -> u64 {
        rt::service::undefined("std.sys.Env.TestControl.var_count")
    }
}
pub static TEST_CONTROL: rt::service::Service<dyn TestControl> = rt::service::Service::new();

// std/sys/env.blood
/// An immutable [[std.sys.Env]] served from `map`, with no arguments and an empty host name.
#[cfg(test)]
pub struct Fixed {
    map: EnvMap,
}
#[cfg(test)]
impl Fixed {
    pub fn provide(map: EnvMap) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self { map });
        ENV.provide(layer)
    }
}
#[cfg(test)]
impl Env for Fixed {
    fn var(&self, name: &str) -> Option<Str> {
        self.map.get(name)
    }
    fn var_bytes(&self, name: &str) -> Option<Bytes> {
        self.map.get_bytes(name)
    }
    fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
        self.map.entries_bytes()
    }
    fn arg(&self, _i: u64) -> Option<Str> {
        None
    }
    fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
        None
    }
    fn hostname(&self) -> Result<Str, IoError> {
        Ok(Str::new())
    }
}

// std/sys/host.blood
/// The machine's environment read from one immutable snapshot, the way Go's `syscall.Getenv`
/// reads the copy the runtime took at startup: on every host `var`, `var_bytes`, and `vars_bytes`
/// read the snapshot the first lookup published ([[std.rt.env_snapshot_var]],
/// [[std.rt.env_snapshot_var_bytes]], [[std.rt.env_snapshot_entries_bytes]]) — `environ` on
/// POSIX, `GetEnvironmentStringsW` decoded as WTF-8 with ASCII case-folding on Windows — so it
/// never calls libc `getenv` or `GetEnvironmentVariableW` after capture, a later `setenv` neither
/// races nor shows in a lookup, and a forked child sees its parent's copy. Arguments and
/// `hostname` are `SystemEnv`'s. `SystemEnv` stays live until in-process `host_setenv` callers are
/// removed.
#[cfg(test)]
pub struct Snapshot;
#[cfg(test)]
impl Snapshot {
    pub fn provide() -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self);
        ENV.provide(layer)
    }
}
#[cfg(test)]
impl Env for Snapshot {
    fn var(&self, name: &str) -> Option<Str> {
        rt::rt::env_snapshot_var(name)
    }
    fn var_bytes(&self, name: &str) -> Option<Bytes> {
        rt::rt::env_snapshot_var_bytes(name)
    }
    fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
        rt::rt::env_snapshot_entries_bytes()
    }
    fn arg(&self, i: u64) -> Option<Str> {
        rt::raw::os::argv::get(i)
    }
    fn arg_bytes(&self, i: u64) -> Option<Bytes> {
        rt::rt::arg_bytes_at(i)
    }
    fn hostname(&self) -> Result<Str, IoError> {
        rt::sys_hostname()
    }
    fn arg0_bytes(&self) -> Option<Bytes> {
        rt::rt::arg0_bytes()
    }
}

// std/sys/env.blood
/// An empty, zero-allocation immutable [[std.sys.Env]] with no variables, no arguments, and an
/// empty host name.
#[cfg(test)]
pub struct Empty;
#[cfg(test)]
impl Empty {
    pub fn provide() -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self);
        ENV.provide(layer)
    }
}
#[cfg(test)]
impl Env for Empty {
    fn var(&self, _name: &str) -> Option<Str> {
        None
    }
    fn var_bytes(&self, _name: &str) -> Option<Bytes> {
        None
    }
    fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
        Vec::new()
    }
    fn arg(&self, _i: u64) -> Option<Str> {
        None
    }
    fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
        None
    }
    fn hostname(&self) -> Result<Str, IoError> {
        Ok(Str::new())
    }
}

// std/sys/env.blood
/// Layers `patch` over the enclosing [[std.sys.Env]] using [[std.sys.EnvCase.host]] without
/// mutating process state. Single-key lookups scan `patch` in reverse in O(ops) before querying
/// the outer layer; `arg`, `arg0_bytes`, `arg_bytes`, and `hostname` delegate directly to the
/// outer layer.
#[cfg(test)]
pub struct Overlay {
    patch: EnvPatch,
}
#[cfg(test)]
impl Overlay {
    pub fn provide(patch: EnvPatch) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self { patch });
        ENV.provide(layer)
    }
}
#[cfg(test)]
impl Env for Overlay {
    fn var(&self, name: &str) -> Option<Str> {
        match rt::env_patch_find_str(&self.patch, rt::EnvCase::host(), name) {
            EnvPatchHit::Pass => rt::sys::env::var(name),
            EnvPatchHit::Unset => None,
            EnvPatchHit::Set(index) => match &self.patch.ops[index as usize] {
                EnvPatchOp::Set { key: _, value } => match 'try_1: {
                    Ok(Some(match bytes_to_str(value) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }))
                } {
                    Ok(v) => v,
                    Err(Malformed { .. }) => None,
                },
                EnvPatchOp::Unset(..) => None,
            },
        }
    }
    fn var_bytes(&self, name: &str) -> Option<Bytes> {
        match rt::env_patch_find_str(&self.patch, rt::EnvCase::host(), name) {
            EnvPatchHit::Pass => rt::sys::env::var_bytes(name),
            EnvPatchHit::Unset => None,
            EnvPatchHit::Set(index) => match &self.patch.ops[index as usize] {
                EnvPatchOp::Set { key: _, value } => Some(rt::clone_vec(value)),
                EnvPatchOp::Unset(..) => None,
            },
        }
    }
    fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
        match rt::sys::env::snapshot().apply(&self.patch) {
            EnvMap {
                case_mode: _,
                entries,
            } => entries,
        }
    }
    /// The `i`th argument after the program's name (`argv[i + 1]`; under `blood run`, the
    /// `i`th after the entry), or `None` past the last. The program's own path is
    /// `std.sys.Process.self_path`. Bytes that aren't UTF-8 become `U+FFFD`; `arg_bytes` returns
    /// them unchanged.
    fn arg(&self, i: u64) -> Option<Str> {
        rt::sys::env::arg(i)
    }
    /// Raw OS bytes of the program's own name (`argv[0]`), or `None` when the active layer
    /// provides no argument table. Layers that omit this method default to `None`.
    fn arg0_bytes(&self) -> Option<Bytes> {
        rt::sys::env::arg0_bytes()
    }
    /// Raw OS bytes of the `i`th argument after the program's name (`argv[i + 1]`), or `None`
    /// past the last, without lossy `U+FFFD` decoding.
    fn arg_bytes(&self, i: u64) -> Option<Bytes> {
        rt::sys::env::arg_bytes(i)
    }
    /// The machine's network name, `uname`'s `nodename`.
    fn hostname(&self) -> Result<Str, IoError> {
        rt::sys::env::hostname()
    }
}

// std/sys/env.blood
/// Captures the active environment into an [[std.sys.EnvMap]] using [[std.sys.EnvCase.host]],
/// keeping every valid entry in order (first-wins on lookup) and skipping any entry that violates
/// OS key/value invariants (empty key, `=` in key, or embedded NUL).
#[cfg(test)]
pub fn snapshot() -> EnvMap {
    let mut entries: Vec<EnvEntryBytes> = rt::sys::env::vars_bytes();
    entries.retain(|e| rt::env_key_bytes_ok(&e.key) && rt::env_value_bytes_ok(&e.value));
    EnvMap {
        case_mode: rt::EnvCase::host(),
        entries,
    }
}

// std/sys/env.blood
/// Like [[std.sys.Env.var]], except a present value whose raw bytes are not valid UTF-8 fails
/// with `std.Malformed { at }` instead of collapsing to `None`.
#[cfg(test)]
pub fn var_strict(name: &str) -> Result<Option<Str>, Malformed> {
    match rt::sys::env::var_bytes(name) {
        None => Ok(None),
        Some(value) => Ok(Some(bytes_to_str(&value)?)),
    }
}

// std/sys/env.blood
/// All environment entries whose key and value are both valid UTF-8, preserving order and
/// skipping non-UTF-8 entries (never producing `U+FFFD`).
#[cfg(test)]
pub fn vars() -> Vec<(Str, Str)> {
    let raw: Vec<EnvEntryBytes> = rt::sys::env::vars_bytes();
    let mut out: Vec<(Str, Str)> = Vec::with_capacity(raw.len());
    for entry in raw.iter() {
        let key: Str = match bytes_to_str(&entry.key) {
            Ok(k) => k,
            Err(_) => continue,
        };
        let value: Str = match bytes_to_str(&entry.value) {
            Ok(v) => v,
            Err(_) => continue,
        };
        out.push((key, value));
    }
    out
}
