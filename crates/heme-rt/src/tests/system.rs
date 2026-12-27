//! `std/sys/fs_tests.blood` and `stdio_tests.blood`: the tests of the machine's own layers.
use crate::os::*;
use crate::sys::MAX_FILE_LEN;
use crate::sys::*;
use crate::*;
use libc::{EBADF, EINVAL, ELOOP, EPIPE};
use std::os::unix::fs::PermissionsExt;

struct Dir(tempfile::TempDir);
impl Dir {
    fn new() -> Self {
        Dir(tempfile::tempdir().unwrap())
    }
    fn at(&self, name: &str) -> String {
        format!("{}/{name}", self.0.path().to_str().unwrap())
    }
}
fn kind<T: std::fmt::Debug>(got: Result<T, IoError>) -> IoKind {
    got.unwrap_err().kind
}
fn os_path(s: &str) -> OsPath {
    OsPath {
        raw: s.as_bytes().to_vec(),
    }
}
fn pipe() -> (Fd, Fd) {
    let mut fds = [0; 2];
    // SAFETY: `fds` has room for the two descriptors.
    let got = unsafe { libc::pipe(fds.as_mut_ptr()) };
    assert_eq!(got, 0);
    (Fd { raw: fds[0] }, Fd { raw: fds[1] })
}

#[test]
fn read_into_and_read_file_size_block_backed_files_over_16_mib_tightly_without_power_of_two_doubling()
 {
    let d = Dir::new();
    let path = d.at("big.bin");
    let total = 19 << 20;
    let fd = open(&path, libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC, 0o600).unwrap();
    write_all(fd, &vec![0x5a; total]).unwrap();
    close(fd).unwrap();
    for (mut buf, prefix) in [
        (Vec::new(), 0),
        (Vec::with_capacity(4096), 0),
        (b"hdr:".to_vec(), 4),
    ] {
        fs::read_into(&path, &mut buf).unwrap();
        assert_eq!(
            (buf.len(), buf.capacity()),
            (total + prefix, total + prefix + 1)
        );
        assert!(buf[prefix..].iter().all(|b| *b == 0x5a));
    }
    assert_eq!(fs::read(&path).unwrap().len(), total);
}

#[test]
fn read_to_end_stays_bounded_on_sparse_files_and_handles_empty_files_pipes_and_proc_safely() {
    let d = Dir::new();
    let mut buf = Vec::new();
    fs::write(&d.at("empty"), &vec![]).unwrap();
    fs::read_into(&d.at("empty"), &mut buf).unwrap();
    assert!(buf.is_empty());

    // Three bytes at the end of 256 MiB of nothing, read from where they are.
    let fd = open(&d.at("sparse"), libc::O_RDWR | libc::O_CREAT, 0o600).unwrap();
    fs::truncate(fd, 256 << 20).unwrap();
    fs::write_at(fd, (256 << 20) - 3, b"end").unwrap();
    // SAFETY: `lseek` takes integers.
    unsafe { libc::lseek(fd.raw, (256 << 20) - 3, libc::SEEK_SET) };
    read_to_end(fd, &mut buf).unwrap();
    assert_eq!(buf, b"end");
    assert!(buf.capacity() <= (16 << 20) + 16);
    close(fd).unwrap();

    let (r, w) = pipe();
    write_all(w, &[0x33; 8192]).unwrap();
    close(w).unwrap();
    let mut buf = Vec::new();
    read_to_end(r, &mut buf).unwrap();
    assert_eq!(buf, [0x33; 8192]);
    close(r).unwrap();
    if cfg!(target_os = "linux") {
        assert!(!fs::read("/proc/self/stat").unwrap().is_empty());
    }
}

#[test]
fn system_fs_read_at_rejects_overflowing_lengths_and_reads_huge_bounded_requests_without_oom() {
    let d = Dir::new();
    let path = d.at("tiny");
    fs::write(&path, &b"0123456789".to_vec()).unwrap();
    let fd = fs::open(&path, OpenHow::Read).unwrap();
    let mut into = b"pre:".to_vec();
    let invalid = Err(io(IoKind::Invalid, ""));
    assert_eq!(fs::read_at(fd, 0, u64::MAX, &mut into), invalid);
    assert_eq!(fs::read_at(fd, MAX_FILE_LEN - 4, 16, &mut into), invalid);
    assert_eq!(into, b"pre:");
    assert_eq!(fs::read_at(fd, 2, 1 << 40, &mut into), Ok(8));
    assert_eq!(into, b"pre:23456789");
    assert!(into.capacity() < 1 << 20);
    fs::close(fd).unwrap();
}

#[test]
fn system_fs_write_at_fills_gaps_and_rejects_append_read_only_and_out_of_range() {
    let d = Dir::new();
    let path = d.at("w");
    let fd = fs::open(&path, OpenHow::ReadWriteCreate).unwrap();
    assert_eq!(fs::write_at(fd, 4, b"tail"), Ok(4));
    assert_eq!(fs::write_at(fd, 0, b"hd"), Ok(2));
    assert_eq!(fs::write_at(fd, 0, b""), Ok(0));
    assert_eq!(fs::read(&path).unwrap(), b"hd\0\0tail");
    assert_eq!(kind(fs::write_at(fd, MAX_FILE_LEN, b"x")), IoKind::Invalid);
    assert_eq!(kind(fs::write_at(fd, u64::MAX, b"")), IoKind::Invalid);
    fs::truncate(fd, 3).unwrap();
    assert_eq!(fs::size(fd), Ok(3));
    assert_eq!(kind(fs::truncate(fd, u64::MAX)), IoKind::Invalid);
    fs::close(fd).unwrap();
    let r = fs::open(&path, OpenHow::Read).unwrap();
    assert_eq!(kind(fs::write_at(r, 0, b"x")), IoKind::Other(EBADF));
    fs::close(r).unwrap();
    let a = fs::open(&path, OpenHow::Append).unwrap();
    assert_eq!(kind(fs::write_at(a, 0, b"x")), IoKind::Invalid);
    fs::close(a).unwrap();
}

#[test]
fn remove_tree_removes_whole_trees_and_never_follows_a_link() {
    let d = Dir::new();
    fs::make_dir_all(&d.at("real/a//b/")).unwrap();
    fs::write(&d.at("real/keep"), &b"keep".to_vec()).unwrap();
    fs::symlink(&d.at("real"), &d.at("link")).unwrap();
    // `link/` is the link too, not what it points to.
    fs::remove_tree(&d.at("link/")).unwrap();
    assert_eq!(kind(fs::stat(&d.at("link"))), IoKind::NotFound);
    assert_eq!(fs::read(&d.at("real/keep")).unwrap(), b"keep");
    assert_eq!(kind(fs::remove_tree(&d.at("real/keep/"))), IoKind::NotDir);
    fs::symlink(&d.at("real"), &d.at("real/a/up")).unwrap();
    fs::remove_tree(&d.at("real/a")).unwrap();
    assert!(!fs::exists(&d.at("real/a")).unwrap());
    fs::remove_tree(&d.at("real/")).unwrap();
    fs::remove_tree(&d.at("real")).unwrap();
    for bad in ["", "/", ".", "..", "a/..", "a\0b"] {
        assert_eq!(kind(fs::remove_tree(bad)), IoKind::Invalid, "{bad:?}");
    }
}

#[test]
fn make_dir_all_takes_what_is_there_and_refuses_a_file_in_the_way() {
    let d = Dir::new();
    fs::make_dir_all(&d.at("x/y/z")).unwrap();
    fs::make_dir_all(&d.at("x/y/z/")).unwrap();
    fs::write(&d.at("file"), &vec![]).unwrap();
    assert_eq!(kind(fs::make_dir_all(&d.at("file"))), IoKind::Exists);
    assert!(fs::make_dir_all(&d.at("file/below")).is_err());
    assert_eq!(kind(fs::make_dir_all("")), IoKind::Invalid);
    assert!(!fs::exists(&d.at("file/below")).unwrap());
}

#[test]
fn system_fs_ofd_byte_range_locks_survive_the_close_of_another_descriptor() {
    let d = Dir::new();
    let path = d.at("db");
    fs::write(&path, &vec![0; 4]).unwrap();
    let r1 = fs::open(&path, OpenHow::Read).unwrap();
    let (start, len) = (0x4000_0000, 512);
    let refused = fs::lock(r1, FlockMode::RangeExclusive { start: 120, len: 8 });
    assert_eq!(kind(refused), IoKind::Other(EBADF));
    let empty = fs::lock(r1, FlockMode::RangeShared { start: 0, len: 0 });
    assert_eq!(kind(empty), IoKind::Invalid);
    fs::lock(r1, FlockMode::RangeShared { start, len }).unwrap();
    let r2 = fs::open(&path, OpenHow::Read).unwrap();
    fs::lock(r2, FlockMode::RangeShared { start, len }).unwrap();
    fs::close(r2).unwrap();
    let rw = fs::open(&path, OpenHow::ReadWrite).unwrap();
    for how in [
        FlockMode::RangeExclusive { start, len },
        FlockMode::RangeTestExclusive { start, len },
    ] {
        assert_eq!(kind(fs::lock(rw, how)), IoKind::WouldBlock);
    }
    fs::lock(rw, FlockMode::RangeTestExclusive { start: 128, len: 1 }).unwrap();
    fs::lock(r1, FlockMode::RangeUnlock { start, len }).unwrap();
    fs::lock(rw, FlockMode::RangeExclusive { start, len }).unwrap();
    fs::lock(rw, FlockMode::RangeUnlock { start, len }).unwrap();
    // Whole files.
    fs::lock(r1, FlockMode::ExclusiveNonBlocking).unwrap();
    assert_eq!(
        kind(fs::lock(rw, FlockMode::SharedNonBlocking)),
        IoKind::WouldBlock
    );
    fs::lock(r1, FlockMode::Unlock).unwrap();
    fs::lock(rw, FlockMode::SharedNonBlocking).unwrap();
    fs::close(r1).unwrap();
    fs::close(rw).unwrap();
}

fn temp_leaf(leaf: &[u8], pid: i32, n: u64) -> Vec<u8> {
    temp_name_bytes_in(PathFlavor::Posix, b"", leaf, pid, n).raw
}

#[test]
fn temp_nonce_produces_distinct_values_and_temp_names_stay_legal() {
    let seen: std::collections::HashSet<u64> = (0..64).map(|_| temp_nonce_bytes(1, b"")).collect();
    assert_eq!(seen.len(), 64);
    assert_eq!(temp_leaf(b"a.txt", 7, 9), b".a.txt.heme-tmp-7-9");
    let long = temp_leaf("é".repeat(200).as_bytes(), i32::MAX, u64::MAX);
    assert!(long.len() <= 255 && std::str::from_utf8(&long).is_ok());
    assert_eq!(temp_leaf(&[0xff; 300], 1, 1).len(), 255);
}

#[test]
fn fs_symlink_matches_posix() {
    let d = Dir::new();
    fs::create_dir_mode(&d.at("sub"), 0o755).unwrap();
    let link = d.at("lnk");
    fs::symlink("target", &link).unwrap();
    assert_eq!(fs::read_link(&link).unwrap(), "target");
    assert_eq!(kind(fs::symlink("other", &link)), IoKind::Exists);
    assert_eq!(kind(fs::symlink("other", &d.at("sub/"))), IoKind::Exists);
    assert_eq!(kind(fs::symlink("", &d.at("e1"))), IoKind::NotFound);
    assert_eq!(kind(fs::symlink("t", "")), IoKind::NotFound);
    assert_eq!(kind(fs::symlink("a\0b", &d.at("e2"))), IoKind::Invalid);
    assert_eq!(kind(fs::symlink("t", &d.at("e\x003"))), IoKind::Invalid);
    assert_eq!(kind(fs::read_link(&d.at("sub"))), IoKind::Invalid);
    let long = "x".repeat(700);
    fs::symlink(&long, &d.at("long")).unwrap();
    assert_eq!(fs::read_link(&d.at("long")).unwrap(), long);
}

#[test]
fn stat_tells_a_link_from_its_target_and_changed_follows_metadata() {
    let d = Dir::new();
    let (path, link) = (d.at("probe"), d.at("link"));
    let fd = fs::open(&path, OpenHow::ReadWriteCreate).unwrap();
    fs::write_all(fd, b"abc").unwrap();
    let st = fs::stat_fd(fd).unwrap();
    assert_eq!((st.len, st.kind, st.nlink), (3, FileKind::File, 1));
    assert!(st.changed.ns > 0 && st.changed >= st.modified);
    for other in [
        fs::stat(&path),
        fs::stat_os(&os_path(&path)),
        fs::stat_follow_os(&os_path(&path)),
    ] {
        assert_eq!(other.unwrap(), st);
    }
    let at = Timestamp {
        ns: 1_500_000_000_000_000_000,
    };
    fs::set_times_fd(fd, FileTime::Omit, FileTime::At(at)).unwrap();
    fchmod(fd.raw, 0o755).unwrap();
    let after = fs::stat_fd(fd).unwrap();
    assert_eq!((after.modified, after.mode), (at, 0o100_755));
    assert!(after.changed >= st.changed);
    fs::symlink(&path, &link).unwrap();
    assert_eq!(fs::stat(&link).unwrap().kind, FileKind::Symlink);
    assert_eq!(fs::stat_follow_os(&os_path(&link)).unwrap(), after);
    fs::close(fd).unwrap();
}

#[test]
fn fs_read_some_max_reads_exact_bounded_chunks_from_a_pipe_without_overreading() {
    let (r, w) = pipe();
    let mut buf = Vec::new();
    assert_eq!(fs::read_some_max(r, &mut buf, 0), Ok(0));
    write_all(w, b"abcdefghij").unwrap();
    assert_eq!(fs::read_some_max(r, &mut buf, 0), Ok(0));
    assert_eq!(buf.capacity(), 0);
    assert_eq!(fs::read_some_max(r, &mut buf, 4), Ok(4));
    assert_eq!(buf, b"abcd");
    assert!((buf.capacity() as u64) < READ_SPARE);
    assert_eq!(fs::read_some_max(r, &mut buf, 3), Ok(3));
    assert_eq!(fs::read_some_max(r, &mut buf, 100), Ok(3));
    assert_eq!(buf, b"abcdefghij");
    write_all(w, b"xyz").unwrap();
    let mut small = Vec::new();
    assert_eq!(fs::read_some_max(r, &mut small, u64::MAX), Ok(3));
    assert!(small.capacity() as u64 <= READ_SPARE);
    let mut roomy = Vec::with_capacity(8192);
    roomy.extend_from_slice(b"pre:");
    write_all(w, &[0x41; 6008]).unwrap();
    close(w).unwrap();
    assert_eq!(fs::read_some_max(r, &mut roomy, 4), Ok(4));
    assert_eq!(roomy, b"pre:AAAA");
    assert_eq!(fs::read_some_max(r, &mut roomy, 6000), Ok(6000));
    assert_eq!((roomy.len(), roomy.capacity()), (6008, 8192));
    assert_eq!(fs::read_some_max(r, &mut roomy, 16), Ok(4));
    assert_eq!(fs::read_some_max(r, &mut roomy, 16), Ok(0));
    close(r).unwrap();
}

#[test]
fn a_bad_descriptor_leaves_the_buffer_alone() {
    let mut keep = b"keep".to_vec();
    assert_eq!(fs::read_some_max(Fd { raw: -1 }, &mut keep, 0), Ok(0));
    assert_eq!(
        kind(fs::read_some_max(Fd { raw: -1 }, &mut keep, 10)),
        IoKind::Other(EBADF)
    );
    assert_eq!(
        kind(fs::read_some(Fd { raw: -1 }, &mut keep)),
        IoKind::Other(EBADF)
    );
    assert_eq!(
        kind(fs::read_at(Fd { raw: -1 }, 0, 10, &mut keep)),
        IoKind::Other(EBADF)
    );
    assert_eq!(
        kind(fs::write_all(Fd { raw: -1 }, b"x")),
        IoKind::Other(EBADF)
    );
    assert_eq!(fs::write_all(Fd { raw: -1 }, b""), Ok(()));
    assert_eq!(kind(fs::close(Fd { raw: -1 })), IoKind::Other(EBADF));
    assert_eq!(kind(fs::stat_fd(Fd { raw: -1 })), IoKind::Other(EBADF));
    assert_eq!(keep, b"keep");
}

#[test]
fn fs_exchange_swaps_names_and_rejects_bad_inputs() {
    let d = Dir::new();
    fs::write(&d.at("a"), &b"a".to_vec()).unwrap();
    fs::create_dir_mode(&d.at("b"), 0o755).unwrap();
    fs::exchange(&d.at("a"), &d.at("b")).unwrap();
    assert_eq!(fs::stat(&d.at("a")).unwrap().kind, FileKind::Dir);
    assert_eq!(fs::read(&d.at("b")).unwrap(), b"a");
    assert_eq!(
        kind(fs::exchange(&d.at("a"), &d.at("none"))),
        IoKind::NotFound
    );
    assert_eq!(kind(fs::exchange("", &d.at("b"))), IoKind::NotFound);
    assert_eq!(kind(fs::exchange("a\0", "b")), IoKind::Invalid);
}

#[test]
fn open_how_creates_truncates_and_refuses_as_it_says() {
    let d = Dir::new();
    let path = d.at("f");
    let shut = |fd: Result<Fd, IoError>| fs::close(fd.unwrap()).unwrap();
    assert_eq!(
        kind(fs::open(&path, OpenHow::WriteOnlyNoFollow)),
        IoKind::NotFound
    );
    assert_eq!(
        kind(fs::open(&path, OpenHow::ReadWriteNoFollow)),
        IoKind::NotFound
    );
    shut(fs::open(&path, OpenHow::ReadWriteCreateNew));
    assert_eq!(
        kind(fs::open(&path, OpenHow::ReadWriteCreateNew)),
        IoKind::Exists
    );
    assert_eq!(kind(fs::open(&path, OpenHow::CreateNew)), IoKind::Exists);
    fs::write(&path, &b"text".to_vec()).unwrap();
    shut(fs::open(&path, OpenHow::ReadWriteCreate));
    shut(fs::open(&path, OpenHow::ReadCreate));
    assert_eq!(fs::read(&path).unwrap(), b"text");
    shut(fs::open(&path, OpenHow::ReadWriteCreateTrunc));
    assert!(fs::read(&path).unwrap().is_empty());
    fs::symlink(&path, &d.at("l")).unwrap();
    for how in [
        OpenHow::WriteOnlyNoFollow,
        OpenHow::ReadNonBlockNoFollow,
        OpenHow::ReadWriteCreateNoFollow,
    ] {
        assert_eq!(
            kind(fs::open(&d.at("l"), how)),
            IoKind::Other(ELOOP),
            "{how:?}"
        );
    }
    assert_eq!(kind(fs::open(&d.at(""), OpenHow::WriteOnly)), IoKind::IsDir);
    assert_eq!(kind(fs::open("", OpenHow::Read)), IoKind::NotFound);
    assert_eq!(kind(fs::open("a\0b", OpenHow::Read)), IoKind::Invalid);
    let fd = fs::open_mode_os(&os_path(&d.at("m")), OpenHow::CreateNew, 0o600).unwrap();
    // SAFETY: the command takes no pointer.
    let got = unsafe { libc::fcntl(fd.raw, libc::F_GETFD) };
    assert_eq!(got, libc::FD_CLOEXEC);
    assert_eq!(fs::stat_fd(fd).unwrap().mode & 0o777, 0o600);
    fs::close(fd).unwrap();
    assert_eq!(open_flags(OpenHow::Read), 0);
}

#[test]
fn set_times_takes_times_before_1970_and_checks_the_path_even_if_nothing_changes() {
    let d = Dir::new();
    let (path, link) = (d.at("f"), d.at("dangling"));
    fs::write(&path, &vec![]).unwrap();
    for ns in [-1, -1_500_000_001, 0, 1_600_000_000_000_000_001] {
        let t = FileTime::At(Timestamp { ns });
        fs::set_times(&path, t, t).unwrap();
        let got = fs::stat(&path).unwrap().modified.ns;
        assert!((got - ns).abs() < 1_000, "{ns} became {got}");
    }
    fs::symlink("nowhere", &link).unwrap();
    let omit = FileTime::Omit;
    assert_eq!(kind(fs::set_times(&link, omit, omit)), IoKind::NotFound);
    fs::set_times_nofollow(&link, FileTime::Now, FileTime::Now).unwrap();
    assert_eq!(
        kind(fs::set_times_nofollow(&d.at("none"), omit, omit)),
        IoKind::NotFound
    );
    assert_eq!(
        kind(fs::set_times_fd(Fd { raw: -1 }, omit, omit)),
        IoKind::Other(EBADF)
    );
}

#[test]
fn write_replaces_in_one_step_keeps_permissions_and_leaves_no_temporary() {
    let d = Dir::new();
    let path = d.at("t.txt");
    fs::write(&path, &b"one".to_vec()).unwrap();
    assert_eq!(fs::stat(&path).unwrap().mode & 0o777, 0o600);
    std::fs::set_permissions(&path, PermissionsExt::from_mode(0o751)).unwrap();
    let before = fs::stat(&path).unwrap().inode;
    fs::write_os(&os_path(&path), &b"two".to_vec()).unwrap();
    let after = fs::stat(&path).unwrap();
    assert_eq!((after.mode & 0o777, after.inode == before), (0o751, false));
    assert_eq!(kind(fs::write("", &vec![])), IoKind::NotFound);
    assert_eq!(kind(fs::write("a\0", &vec![])), IoKind::Invalid);
    assert_eq!(kind(fs::write(&d.at(""), &vec![])), IoKind::IsDir);
    assert_eq!(kind(fs::write(&d.at("none/"), &vec![])), IoKind::NotFound);
    assert_eq!(kind(fs::write(&d.at(".."), &vec![])), IoKind::Invalid);
    fs::create_dir_mode(&d.at("dir"), 0o755).unwrap();
    assert!(fs::write(&d.at("dir"), &b"x".to_vec()).is_err());
    let long = d.at(&"é".repeat(120));
    fs::write(&long, &b"long".to_vec()).unwrap();
    let names: Vec<_> = fs::list(&d.at(""))
        .unwrap()
        .into_iter()
        .map(|e| e.name)
        .collect();
    assert_eq!(
        names,
        ["dir".to_string(), "t.txt".to_string(), "é".repeat(120)]
    );
}

#[test]
fn remove_and_rename_name_the_path_that_failed() {
    let d = Dir::new();
    let (a, b) = (d.at("a"), d.at("b"));
    assert_eq!(fs::remove(&a), Err(io(IoKind::NotFound, &a)));
    assert_eq!(fs::rename(&a, &b), Err(io(IoKind::NotFound, &a)));
    fs::create_dir_mode(&a, 0o755).unwrap();
    fs::write(&d.at("a/x"), &vec![]).unwrap();
    assert_eq!(kind(fs::remove(&a)), IoKind::NotEmpty);
    fs::remove(&d.at("a/x")).unwrap();
    fs::remove(&a).unwrap();
    fs::sync_dir_os(&os_path(&d.at(""))).unwrap();
    assert_eq!(kind(fs::sync_dir_os(&os_path(&b))), IoKind::NotFound);
}

#[test]
fn a_write_to_a_closed_pipe_is_an_error_and_not_a_signal() {
    let (r, w) = pipe();
    close(r).unwrap();
    // SAFETY: the default action of the signal is put back at the end. Tests of this program that
    // run at the same time write to no closed pipe.
    let old = unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
    assert_eq!(write_all(w, b"x"), Err(Errno { code: EPIPE }));
    // SAFETY: `old` is what `signal` answered.
    unsafe { libc::signal(libc::SIGPIPE, old) };
    close(w).unwrap();
}

#[test]
fn environment_and_arguments() {
    assert!(env::var("PATH").is_some());
    assert_eq!(env::var(""), None);
    assert_eq!(env::var("A=B"), None);
    assert_eq!(env::var("A\0"), None);
    let all = env::vars_bytes();
    assert!(all.iter().any(|e| e.key == b"PATH"));
    assert!(all.iter().all(|e| !e.key.is_empty()));
    assert!(env::arg0_bytes().is_some());
    assert_eq!(env::arg_bytes(u64::MAX), None);
    assert!(!env::hostname().unwrap().is_empty());
    assert_eq!(process::kill(0, 0), Err(Errno { code: EINVAL }));
    process::kill(u64::from(process::pid()), 0).unwrap();
}

#[test]
fn write_atomic_os_replaces_a_file_in_one_step_and_leaves_nothing_behind() {
    let d = Dir::new();
    let raw = [d.at("n").as_bytes(), b"\xc3\xa9"].concat();
    let path = OsPath { raw };
    for text in [&b"first"[..], b"second"] {
        fs::write_atomic_os(&path, text).unwrap();
        let mut got = Vec::new();
        fs::read_into_os(&path, &mut got).unwrap();
        assert_eq!(got, text);
    }
    assert_eq!(fs::list(&d.at("")).unwrap().len(), 1);
}

#[test]
fn copies_resolves_and_maps_files() {
    let d = Dir::new();
    let (a, b, l) = (d.at("a"), d.at("b"), d.at("l"));
    let keep = CopyOptions {
        overwrite: CopyOverwrite::FailIfExists,
        mode: CopyMode::Default,
    };
    fs::write(&a, &b"abcdefghijk".to_vec()).unwrap();
    assert_eq!(fs::copy_file_with(&a, &b, keep).unwrap(), 11);
    assert_eq!(fs::read(&b).unwrap(), b"abcdefghijk");
    assert_eq!(fs::stat(&b).unwrap().mode & 0o777, 0o644);
    assert_eq!(kind(fs::copy_file_with(&a, &b, keep)), IoKind::Exists);
    assert_eq!(
        kind(fs::copy_file_with(
            &a,
            &a,
            CopyOptions {
                overwrite: CopyOverwrite::Replace,
                ..keep
            }
        )),
        IoKind::Invalid
    );
    fs::symlink("a", &l).unwrap();
    assert_eq!(kind(fs::copy_file_with(&l, &b, keep)), IoKind::Invalid);
    let real = fs::resolve(&a).unwrap();
    assert_eq!(fs::resolve(&l).unwrap(), real);
    assert_eq!(
        fs::resolve(&d.at("none/x")).unwrap(),
        format!("{}/none/x", &real[..real.len() - 2])
    );
    assert_eq!(kind(fs::resolve(&d.at("none/../a"))), IoKind::NotFound);
    assert_eq!(kind(fs::resolve(&format!("{a}/"))), IoKind::NotDir);
    let m = fs::mmap_ro_os(&os_path(&a)).unwrap();
    assert_eq!((m.view_of(), m.byte(11)), (&b"abcdefghijk"[..], None));
    m.close().unwrap();
    let fd = fs::open(&a, OpenHow::ReadWrite).unwrap();
    let m = fs::mmap_shm_ro_fd(fd).unwrap();
    assert!(m.is_live() && m.load_u32_le(0) == u32::from_le_bytes(*b"abcd"));
    assert_eq!(
        (m.load_u32_le(1), m.load_u64_le(4)),
        (u32::from_le_bytes(*b"bcde"), 0)
    );
    fs::write_at(fd, 0, b"X").unwrap();
    let mut out = [0; 10];
    assert_eq!((m.copy_out(0, &mut out), &out), (10, b"Xbcdefghij"));
    assert_eq!(m.copy_out(2, &mut out), 0);
    m.close().unwrap();
    fs::close(fd).unwrap();
    assert_eq!(kind(fs::mmap_ro_os(&os_path(&d.at("")))), IoKind::Invalid);
}

#[test]
fn fd_methods_read_once_and_keep_the_position_when_an_offset_is_given() {
    let d = Dir::new();
    fs::write(&d.at("f"), &b"0123456789".to_vec()).unwrap();
    let fd = fs::open(&d.at("f"), OpenHow::ReadWrite).unwrap();
    let mut buf = [0; 4];
    assert_eq!((fd.read(&mut buf), &buf), (Ok(4), b"0123"));
    assert_eq!((fd.pread(&mut buf, 7), &buf[..3]), (Ok(3), &b"789"[..]));
    assert_eq!(fd.pread(&mut buf, u64::MAX), Err(Errno { code: EINVAL }));
    assert_eq!((fd.read(&mut buf), &buf), (Ok(4), b"4567"));
    assert_eq!(fd.read(&mut []), Ok(0));
    assert_eq!(fd.lseek(0, libc::SEEK_END), Ok(10));
    assert_eq!(fd.read(&mut buf), Ok(0));
    fs::close(fd).unwrap();
}

#[test]
fn remove_tree_goes_deeper_than_the_process_may_open_files() {
    let d = Dir::new();
    let mut at = d.at("deep");
    for _ in 0..200 {
        fs::create_dir(&at).unwrap();
        fs::write(&format!("{at}/f"), &b"x".to_vec()).unwrap();
        at.push_str("/d");
    }
    fs::symlink(&d.at("kept"), &at).unwrap();
    fs::create_dir(&d.at("kept")).unwrap();
    let mut old = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `old` is live and writable for the length of the call.
    let got = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &raw mut old) };
    assert_eq!(got, 0);
    let few = libc::rlimit {
        rlim_cur: 40,
        ..old
    };
    // SAFETY: the limit is read during the call. Every test runs in a process of its own.
    let got = unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &raw const few) };
    assert_eq!(got, 0);
    fs::remove_tree(&d.at("deep")).unwrap();
    assert!(!fs::exists(&d.at("deep")).unwrap() && fs::exists(&d.at("kept")).unwrap());
    fs::remove_tree(&d.at("deep")).unwrap();
}

#[test]
fn remove_tree_names_the_failures_of_blood() {
    let d = Dir::new();
    let (f, l) = (d.at("f"), d.at("l"));
    fs::write(&f, &b"x".to_vec()).unwrap();
    fs::symlink("f", &l).unwrap();
    for path in ["", ".", "..", "/", "a/.."] {
        assert_eq!(kind(fs::remove_tree(path)), IoKind::Invalid, "{path}");
    }
    assert_eq!(kind(fs::remove_tree(&format!("{f}/"))), IoKind::NotDir);
    fs::remove_tree(&format!("{l}/")).unwrap();
    assert!(fs::exists(&f).unwrap() && !fs::exists(&l).unwrap());
    fs::remove_tree(&f).unwrap();
    assert!(!fs::exists(&f).unwrap());
}

#[test]
fn read_at_takes_a_long_range_and_stops_at_the_end() {
    let d = Dir::new();
    let bytes: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    fs::write(&d.at("f"), &bytes).unwrap();
    let fd = fs::open(&d.at("f"), OpenHow::Read).unwrap();
    for (at, len) in [
        (0, 300_000),
        (0, 1 << 20),
        (70_000, 200_000),
        (299_999, 100_000),
    ] {
        let mut into = b"head".to_vec();
        let got = fs::read_at(fd, at, len, &mut into).unwrap();
        let end = (at + len).min(300_000);
        assert_eq!(got, end - at);
        assert!(into[4..] == bytes[at as usize..end as usize]);
    }
    assert_eq!(
        fs::read_at(fd, 300_000, 100_000, &mut Vec::new()).unwrap(),
        0
    );
    fs::close(fd).unwrap();
}

#[test]
fn exchange_and_rename_refuse_a_nul_before_an_empty_name() {
    assert_eq!(kind(fs::rename("", "a\0")), IoKind::Invalid);
    assert_eq!(kind(fs::rename("", "a")), IoKind::NotFound);
    assert_eq!(kind(fs::exchange("", "a\0")), IoKind::Invalid);
    assert_eq!(kind(fs::exchange("", "a")), IoKind::NotFound);
}
