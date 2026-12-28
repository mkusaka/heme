//! Translated from `std.test.TempDir`.
pub use crate::made::types::*;
use crate::test::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/temp_dir.blood
impl TempDir {
    /// Removes the directory and everything under it. Before `remove_tree`, the path must be absolute,
    /// not a root, inside `root`, free of NUL, named like a temporary directory (`.` and
    /// `.heme-tmp-`), still a directory under `lstat`, and its own canonical path, so a path or
    /// ancestor swapped for a link fails `Denied` instead of deleting whatever it now reaches. A
    /// directory a test already removed is done, not a failure.
    pub fn close(self) -> Result<(), IoError> {
        let TempDir { path, root } = self;
        let flavor: PathFlavor = rt::path::host_flavor();
        if !rt::path::is_abs_in(flavor, &path)
            || rt::path::is_root_in(flavor, &path)
            || !rt::test::tempdir_under(&path, &root)
        {
            return Err(rt::sys::io(IoKind::Denied, &path));
        }
        if rt::test::tempdir_has_nul(&path) {
            return Err(rt::sys::io(IoKind::Invalid, &path));
        }
        if !rt::test::tempdir_own_leaf(&path) {
            return Err(rt::sys::io(IoKind::Denied, &path));
        }
        let st: Stat = match rt::sys::fs::stat(&path) {
            Ok(v) => v,
            Err(IoError {
                kind: IoKind::NotFound,
                ..
            }) => return Ok(()),
            Err(e) => return Err(e),
        };
        if !matches!(st.kind, FileKind::Dir) {
            return Err(rt::sys::io(IoKind::Denied, &path));
        }
        let canon: Str = rt::sys::fs::resolve(&path)?;
        if canon != path {
            return Err(rt::sys::io(IoKind::Denied, &path));
        }
        rt::sys::fs::remove_tree(&path)
    }
}

// std/test/temp_dir.blood
impl TempDir {
    /// Removes the directory and drops any failure, the cleanup a scope runs on its way out.
    pub fn close_quiet(self) {
        let _ = rt::TempDir::close(self);
    }
}

// std/test/temp_dir.blood
impl TempDir {
    /// The path of `rel` inside the directory: `join("a/b")` is `<path>/a/b` (or `<path>\a/b` on
    /// Windows). An empty `rel`, one holding a NUL, an absolute or drive-prefixed one, and one with a
    /// `..` component (separated by `/` or `\`) all fail `Invalid` naming `rel`, so no caller can step
    /// outside the directory it was handed.
    pub fn join(&self, rel: &str) -> Result<Str, IoError> {
        let flavor: PathFlavor = rt::path::host_flavor();
        if rel.is_empty()
            || rt::test::tempdir_has_nul(rel)
            || rt::path::is_abs_in(flavor, rel)
            || (matches!(flavor, PathFlavor::Windows) && rt::path::has_win_prefix(rel))
            || rt::test::tempdir_escapes(rel)
        {
            return Err(rt::sys::io(IoKind::Invalid, rel));
        }
        Ok(rt::path::join_in(flavor, &self.path, rel))
    }
}

// std/test/temp_dir.blood
impl TempDir {
    /// Consumes the handle without removing anything and answers the directory's canonical path, for
    /// a caller that keeps the tree and removes it itself later.
    pub fn keep(self) -> Str {
        let TempDir { path, root } = self;
        let _ = root;
        path
    }
}

// std/test/temp_dir.blood
impl TempDir {
    /// A fresh temporary directory named `.<prefix>.heme-tmp-<pid>-<n>` (lowercase base36 `<pid>` and `<n>`) under `base`, which is
    /// resolved first and must be an existing absolute directory. A taken name steps to the next of
    /// 64, then fails `Exists`; `close` removes the tree.
    pub fn new_in(base: &str, prefix: &str) -> Result<TempDir, IoError> {
        if !rt::test::tempdir_prefix_ok(prefix) {
            return Err(rt::sys::io(IoKind::Invalid, prefix));
        }
        let root: Str = rt::test::tempdir_root_of(base)?;
        let candidate: Str = rt::test::tempdir_make(&root, prefix)?;
        rt::test::tempdir_adopt(&candidate, root)
    }
}

// std/test/temp_dir.blood
impl TempDir {
    /// The directory's canonical path, as an owned copy the caller keeps.
    pub fn path(&self) -> Str {
        self.path.clone()
    }
}

// std/test/temp_dir.blood
impl TempDir {
    /// A fresh temporary directory named `.<prefix>.heme-tmp-<pid>-<n>` (lowercase base36 `<pid>` and `<n>`) under the resolved temp root.
    /// `prefix` must be a single leaf name (no `/`, `\`, NUL, `.` or `..`), else fails `Invalid`;
    /// `close` removes the tree.
    pub fn with_prefix(prefix: &str) -> Result<TempDir, IoError> {
        rt::TempDir::new_in(&rt::test::tmp_root()?, prefix)
    }
}

// std/test/temp_dir.blood
#[cfg(test)]
impl TempDir {
    /// A fresh temporary directory named `.tmp.heme-tmp-<pid>-<n>` (lowercase base36 `<pid>` and `<n>`) under the resolved temp root,
    /// canonicalized and checked to be an existing directory. `close` removes it.
    pub fn new() -> Result<TempDir, IoError> {
        rt::TempDir::with_prefix("tmp")
    }
}
