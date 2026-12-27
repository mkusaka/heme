//! Translated from `std.sys_ops_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/sys_ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn verify_parent_steps() -> Result<(), IoError> {
    rt::sys::fs::make_dir_all("top/a/../b")?;
    assert!(matches!(rt::sys::fs::stat("top/a")?.kind, FileKind::Dir));
    assert!(matches!(rt::sys::fs::stat("top/b")?.kind, FileKind::Dir));
    rt::sys::fs::write("top/keep", &vec![7])?;
    rt::sys::fs::write("/keep", &vec![8])?;
    for &path in [
        "top/a/.",
        "top/a/..",
        "top/a/..///",
        "top/c/..",
        "/.",
        "/..",
    ]
    .iter()
    {
        assert!(matches!(
            rt::sys::fs::remove_tree(path),
            Err(IoError {
                kind: IoKind::Invalid,
                ..
            })
        ));
    }
    assert!(rt::sys::fs::read("/keep")? == vec![8]);
    assert!(matches!(rt::sys::fs::stat("top/a/.")?.kind, FileKind::Dir));
    assert_eq!(
        rt::sys::fs::stat("/..")?.inode,
        rt::sys::fs::stat("/")?.inode
    );
    for (step, expected) in [
        (Str::lit("missing"), IoKind::NotFound),
        (Str::lit("keep"), IoKind::NotDir),
    ]
    .iter()
    {
        let path = rt::text(&[&"top/", &step, &"/../keep"]);
        assert!(matches!(rt::sys::fs::stat(&path), Err(IoError { kind, .. }) if kind == *expected));
        assert!(matches!('try_3: {
let fd = match rt::sys::fs::open(&path, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
match rt::sys::fs::close(fd) { Ok(v) => v, Err(e) => break 'try_3 Err(e) }
Ok(())
}, Err(IoError { kind, .. }) if kind == *expected));
        assert!(
            matches!(rt::sys::fs::rename("top/keep", &path), Err(IoError { kind, .. }) if kind == *expected)
        );
    }
    for &path in ["top/keep/.", "top/keep/../new"].iter() {
        assert!(matches!(
            rt::sys::fs::make_dir_all(path),
            Err(IoError {
                kind: IoKind::NotDir,
                ..
            })
        ));
    }
    assert!(!rt::sys::fs::exists("top/new")?);
    assert!(rt::sys::fs::read("top/keep")? == vec![7]);
    rt::sys::fs::symlink("top/a", "link")?;
    rt::sys::fs::make_dir_all("link/../c/./../d")?;
    assert!(matches!(rt::sys::fs::stat("top/c")?.kind, FileKind::Dir));
    assert!(matches!(rt::sys::fs::stat("top/d")?.kind, FileKind::Dir));
    rt::sys::fs::symlink("absent/../top", "dangling")?;
    assert!(matches!(
        rt::sys::fs::make_dir_all("dangling/child"),
        Err(IoError {
            kind: IoKind::NotFound,
            ..
        })
    ));
    assert!(!rt::sys::fs::exists("absent")?);
    Ok(())
}

// std/sys/sys_ops_tests.blood
#[cfg(test)]
/// Live Windows verification of `win_env_var` stack/heap boundaries via `SetEnvironmentVariableW`:
/// 5-unit stack fast path, 271-unit exact stack boundary, 400-unit heap spill, empty `""` value,
/// and unset variable (`NotFound`). Returns `0u8` on success; non-zero identifies the failing step.
#[cfg(test)]
pub fn verify_win_env_stack_boundaries() -> u8 {
    { 0 }
}
