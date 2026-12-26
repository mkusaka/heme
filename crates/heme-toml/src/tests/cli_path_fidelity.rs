//! `apps/btoml/cli_path_fidelity_tests.blood`: names that are not UTF-8 are used as they are.
//! Only Linux has file systems that take them.
use super::world::{Stdout, enter};
use super::*;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

/// `name` with the byte 0xff, and its sibling with U+FFFD in that place.
fn seed_sibling(dir: &tempfile::TempDir, name: &str, raw: &str, shown: &str) -> [PathBuf; 2] {
    let with = |odd: &[u8]| {
        let name = [name.as_bytes(), odd, b".toml"].concat();
        dir.path().join(std::ffi::OsStr::from_bytes(&name))
    };
    let paths = [with(b"\xff"), with("\u{fffd}".as_bytes())];
    fs::write(&paths[0], raw).unwrap();
    fs::write(&paths[1], shown).unwrap();
    paths
}

#[test]
fn btoml_raw_argv_preserves_non_utf_8_operand_refuses_bad_utf_8_get_and_isolates_u_fffd_sibling() {
    let _world = enter(Stdout::Capture);
    // The name is in the message as it was given.
    assert_eq!(exec(&[&b"--"[..], b"-cfg-\xff.toml"]), 2);
    assert!(stderr().contains("htoml: -cfg-\\xff.toml: "));
    assert_eq!(
        exec(&[&b"--check"[..], b"--", b"-cfg-\xff.toml", b"no.toml"]),
        2
    );
    let err = stderr();
    assert!(err.contains("htoml: -cfg-\\xff.toml: ") && err.contains("htoml: no.toml: "));

    assert_eq!(exec(&[b"--get=\xff"]), 2);
    let err = stderr();
    assert!(err.contains("argument 1 is not valid UTF-8"));
    assert!(!err.contains(char::REPLACEMENT_CHARACTER));

    if !cfg!(target_os = "linux") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let [raw, shown] = seed_sibling(&dir, "doc-", "answer = 42\n", "answer = 999\n");
    let [raw, shown] = [&raw, &shown].map(|p| p.as_os_str().as_bytes());
    assert_eq!(exec(&[b"--", raw]), 0);
    assert_eq!(stdout(), "{\"answer\":42}\n");
    stderr();
    seed_sibling(&dir, "doc-", "answer = [\n", "answer = 999\n");
    assert_eq!(exec(&[b"--check", &b"--"[..], raw, shown]), 2);
    assert_eq!(stdout(), "");
    let err = stderr();
    assert!(err.contains("doc-\\xff.toml") && !err.contains('\u{fffd}'));
    assert!(err.contains("unterminated"));
    assert_eq!(err.lines().count(), 1);
}

#[test]
fn btoml_fmt_i_and_set_i_preserve_non_utf_8_paths_and_isolate_u_fffd_sibling() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let _world = enter(Stdout::Capture);
    let dir = tempfile::tempdir().unwrap();
    let [raw, shown] = seed_sibling(&dir, "cfg-", "# keep\na=1 # c\n", "a=999\n");
    let arg = raw.as_os_str().as_bytes();
    let check = |want: &str| {
        assert_eq!(fs::read_to_string(&raw).unwrap(), want);
        assert_eq!(fs::read_to_string(&shown).unwrap(), "a=999\n");
    };
    assert_eq!(exec(&[b"--set", &b"a=2"[..], b"-i", b"--", arg]), 0);
    check("# keep\na=2 # c\n");
    assert_eq!(exec(&[b"fmt", &b"-i"[..], b"--", arg]), 0);
    check("# keep\na = 2 # c\n");
    assert_eq!(exec(&[b"set", &b"-i"[..], b"a=5", b"--", arg]), 0);
    check("# keep\na = 5 # c\n");
}
