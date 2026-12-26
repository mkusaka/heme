use super::*;
use crate::cli::{Command, Target, parse};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

#[test]
fn raw_argv_preserves_non_utf8_file_operands_refuses_bad_utf8_patterns_and_isolates_siblings() {
    let raw = |parts: &[&[u8]]| parts.iter().map(|p| p.to_vec()).collect::<Vec<_>>();
    let Ok(Command::Run(o)) = parse(raw(&[b"--", b"before", b"after", b"-target-\xff"])) else {
        panic!("refused");
    };
    assert!(matches!(&o.targets[..], [Target::File(p)] if p == b"-target-\xff"));

    let mut t = Tape::new("", 4096);
    assert_eq!(crate::run_raw(raw(&[b"pat\xff", b"after"]), &mut t), 2);
    assert!(
        t.stderr.contains("argument 1 is not valid UTF-8"),
        "{}",
        t.stderr
    );
    assert!(t.stderr.contains("0xff"), "{}", t.stderr);

    // Other file systems may refuse such a name.
    if !cfg!(target_os = "linux") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let raw_in = dir.path().join(OsStr::from_bytes(b"item-\xff"));
    let sibling = dir.path().join("item-\u{fffd}");
    std::fs::write(&raw_in, "before\n").unwrap();
    std::fs::write(&sibling, "before\n").unwrap();
    let words = raw(&[b"before", b"after", b"--", raw_in.as_os_str().as_bytes()]);
    assert_eq!(crate::run_raw(words, &mut Tape::new("", 4096)), 0);
    assert_eq!(read(&raw_in), "after\n");
    assert_eq!(read(&sibling), "before\n");
}
