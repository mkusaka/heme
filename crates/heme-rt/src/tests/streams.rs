//! What the tests of `std` do not see about the streams of a child process.
use crate::{PipeEnd, PipeEnds, pipe_drain_ready_stream};

/// The end of a stream closes the end to read from, so that nobody waits for it again.
#[test]
fn a_drained_pipe_closes_its_read_end_at_the_end_of_the_stream() {
    let mut fds = [0; 2];
    // SAFETY: `fds` has room for the two descriptors.
    let made = unsafe { libc::pipe(fds.as_mut_ptr()) };
    assert_eq!(made, 0);
    crate::os::fcntl_nonblocking(fds[0], true).unwrap();
    let mut ends = PipeEnds {
        read: PipeEnd::Open(fds[0]),
        write: PipeEnd::Closed,
    };
    let write_end = crate::os::from_raw(fds[1]);
    crate::os::write_all(write_end, b"last words").unwrap();
    let (mut scratch, mut out) = (vec![0; crate::sys::READ_CHUNK as usize], Vec::new());
    let mut drain =
        |ends: &mut PipeEnds| pipe_drain_ready_stream(ends, &mut scratch, &mut out, "p");
    assert_eq!(drain(&mut ends).unwrap(), 10);
    assert!(matches!(ends.read, PipeEnd::Open(_)));
    crate::os::close(write_end).unwrap();
    assert_eq!(drain(&mut ends).unwrap(), 0);
    assert!(matches!(ends.read, PipeEnd::Closed));
    // SAFETY: the call takes integers.
    let still_open = unsafe { libc::fcntl(fds[0], libc::F_GETFD) };
    assert_eq!(still_open, -1);
    assert_eq!(out, b"last words");
}

/// `std/sys/fs_tests.blood`, by hand: there the second holder is a thread below the runtime, which
/// shares raw cells with the test.
#[test]
fn std_os_lock_file_blocking_rejects_non_regular_targets_and_waits_for_a_held_lock_to_close() {
    use crate::os::{close_quiet, lock_file, lock_file_blocking};
    use std::time::{Duration, Instant};
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name).to_str().unwrap().to_string();
    let refused = |path: &str| match lock_file_blocking(path) {
        Ok(fd) => {
            close_quiet(fd);
            0
        }
        Err(e) => e.code,
    };
    let guard = at("guard.lock");
    let busy = || lock_file(&guard).map(close_quiet).map_err(|e| e.code);

    let first = lock_file_blocking(&guard).unwrap();
    assert_eq!(busy(), Err(libc::EAGAIN));
    close_quiet(first);
    close_quiet(lock_file_blocking(&guard).unwrap());

    std::fs::create_dir(at("subdir")).unwrap();
    assert_eq!(refused(&at("subdir")), libc::EISDIR);
    std::fs::write(at("target.txt"), "keep").unwrap();
    std::os::unix::fs::symlink(at("target.txt"), at("sym_file.lock")).unwrap();
    std::os::unix::fs::symlink(at("absent.txt"), at("sym_dangle.lock")).unwrap();
    let fifo = std::ffi::CString::new(at("named.fifo")).unwrap();
    // SAFETY: the path is a C string.
    let made = unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) };
    assert_eq!(made, 0);
    assert_eq!(refused(&at("sym_file.lock")), libc::ELOOP);
    assert_eq!(refused(&at("sym_dangle.lock")), libc::ELOOP);
    assert_eq!(refused(&at("named.fifo")), libc::EINVAL);
    assert_eq!(refused("/dev/null"), libc::EINVAL);
    assert_eq!(std::fs::read_to_string(at("target.txt")).unwrap(), "keep");
    assert!(!std::fs::exists(at("absent.txt")).unwrap());

    let held = lock_file_blocking(&guard).unwrap();
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::scope(|threads| {
        let (path, told) = (&guard, told);
        threads.spawn(move || {
            tell.send(None).unwrap();
            let got = lock_file_blocking(path).map(close_quiet);
            tell.send(Some((got.map_err(|e| e.code), Instant::now())))
                .unwrap();
        });
        assert_eq!(told.recv_timeout(Duration::from_secs(5)), Ok(None));
        let early = told.recv_timeout(Duration::from_millis(25));
        let still_locked = busy();
        let closed = Instant::now();
        close_quiet(held);
        let (got, acquired) = told.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        assert!(early.is_err());
        assert_eq!(still_locked, Err(libc::EAGAIN));
        assert_eq!(got, Ok(()));
        assert!(acquired >= closed);
    });
    close_quiet(lock_file_blocking(&guard).unwrap());
}

/// Words that are not UTF-8 are valid texts on the way, and the same bytes at the system call.
#[test]
fn os_words_keep_their_bytes_and_errors_never_show_the_mark() {
    use crate::{fork_push_cstr, linux_append_path_candidates, os_bytes, os_shown, os_word};
    let every: Vec<u8> = (1..=255).collect();
    for raw in [
        b"".as_slice(),
        b"a=b",
        "\u{e9}".as_bytes(),
        b"\xffbin/nope",
        &every,
    ] {
        let word = os_word(raw);
        assert!(std::str::from_utf8(word.as_bytes()).is_ok());
        assert_eq!(&*os_bytes(&word), raw);
        assert_eq!(&*os_shown(&word), &*String::from_utf8_lossy(raw));
        assert_eq!(crate::has_nul(&word), raw.contains(&0));
        let mut list = b"before\0".to_vec();
        assert_eq!(fork_push_cstr(&mut list, &word), 7);
        assert_eq!(list, [b"before\0", raw, b"\0"].concat());
    }
    assert!(crate::has_nul(&os_word(b"a\0\xff")));
    let error = crate::sys::io_of(libc::ENOENT, &os_word(b"\xffbin/nope"));
    assert_eq!(&*error.path, "\u{fffd}bin/nope");

    let (mut list, mut at) = (Vec::new(), Vec::new());
    let mut search = |word: &[u8]| {
        linux_append_path_candidates(&mut list, &mut at, &os_word(word), Some(b"/a:/\xfe/"))
    };
    assert!(search(b"x\xff"));
    assert!(!search(b"./x\xff"));
    assert_eq!(list, b"/a/x\xff\0/\xfe/x\xff\0./x\xff\0");
    assert_eq!(at, [0, 6, 12]);
}

/// The name of the program and its words arrive as they are.
#[cfg(target_os = "linux")]
#[test]
fn a_program_whose_name_is_not_utf_8_runs() {
    use std::os::unix::ffi::OsStrExt;
    let _process = crate::sys::SystemProcess::provide();
    let dir = tempfile::tempdir().unwrap();
    let name = dir.path().join(std::ffi::OsStr::from_bytes(b"sh\xff"));
    std::os::unix::fs::symlink("/bin/sh", &name).unwrap();
    let words = [
        name.as_os_str().as_bytes(),
        b"-c",
        b"printf %s \"$0$1\"",
        b"\xfe",
        b"\xfd",
    ];
    let command = crate::RawCommand::new(words.map(<[u8]>::to_vec).to_vec());
    let ran = crate::sys::run_bytes_batch(&vec![command], 1).unwrap();
    assert!(ran[0].spawn.is_none());
    assert_eq!(ran[0].stdout, b"\xfe\xfd");
}
