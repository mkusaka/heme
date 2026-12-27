//! Tests of the paths that only exist on Linux. Nothing here runs elsewhere, so CI on Linux is the
//! only place that covers them.
#![cfg(target_os = "linux")]
use crate::os;
use crate::sys::*;
use crate::*;

struct Dir(tempfile::TempDir);
impl Dir {
    fn new() -> Self {
        Dir(tempfile::tempdir().unwrap())
    }
    fn at(&self, name: &str) -> String {
        format!("{}/{name}", self.0.path().to_str().unwrap())
    }
}

#[test]
fn linux_copy_file_range_copies_everything_and_keeps_both_positions() {
    let d = Dir::new();
    let bytes = vec![7u8; 200_000];
    fs::write(&d.at("a"), &bytes).unwrap();
    let src = fs::open(&d.at("a"), OpenHow::Read).unwrap();
    let dst = fs::open(&d.at("b"), OpenHow::ReadWriteCreateNew).unwrap();
    // A file system without the call says so before it copies anything.
    if let Some(n) = os::copy_file_range_all(src, dst).unwrap() {
        assert_eq!(n, 200_000);
        assert_eq!(fs::read(&d.at("b")).unwrap(), bytes);
        assert_eq!(
            (src.lseek(0, libc::SEEK_CUR), dst.lseek(0, libc::SEEK_CUR)),
            (Ok(0), Ok(0))
        );
    }
    fs::close(src).unwrap();
    fs::close(dst).unwrap();
}

#[test]
fn linux_set_times_checks_the_target_when_neither_time_is_set() {
    let d = Dir::new();
    let none = d.at("none");
    let omit = || FileTime::Omit;
    assert_eq!(
        fs::set_times(&none, omit(), omit()).unwrap_err().kind,
        IoKind::NotFound
    );
    fs::symlink("none", &d.at("l")).unwrap();
    assert_eq!(
        fs::set_times(&d.at("l"), omit(), omit()).unwrap_err().kind,
        IoKind::NotFound
    );
    fs::set_times_nofollow(&d.at("l"), omit(), omit()).unwrap();
    let closed = fs::open(&d.at("f"), OpenHow::CreateNew).unwrap();
    fs::close(closed).unwrap();
    let got = fs::set_times_fd(Fd { raw: 1_000_000 }, omit(), omit()).unwrap_err();
    assert_eq!(got.kind, IoKind::Other(libc::EBADF));
}

#[test]
fn linux_write_without_sigpipe_leaves_no_signal_and_no_mask_behind() {
    let mut fds = [0; 2];
    // SAFETY: `fds` has room for the two descriptors.
    assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
    os::close(Fd { raw: fds[0] }).unwrap();
    // SAFETY: the sets are on the stack, and the calls fill them in before they are read. The
    // signal is set to end the process, as it is when a program of ours starts.
    let (blocked, pending) = unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
        let got = linux_write_fd_no_sigpipe(fds[1], "<pipe>", b"x");
        assert_eq!(got.unwrap_err().kind, IoKind::BrokenPipe);
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::pthread_sigmask(libc::SIG_BLOCK, std::ptr::null(), &raw mut set);
        let blocked = libc::sigismember(&raw const set, libc::SIGPIPE);
        libc::sigpending(&raw mut set);
        (blocked, libc::sigismember(&raw const set, libc::SIGPIPE))
    };
    assert_eq!((blocked, pending), (0, 0));
}

#[test]
fn linux_reads_proc_files_that_say_they_are_empty() {
    let mut got = Vec::new();
    fs::read_into("/proc/self/status", &mut got).unwrap();
    assert!(got.starts_with(b"Name:"));
}

#[test]
fn linux_self_path_is_what_proc_says() {
    let want = std::fs::read_link("/proc/self/exe").unwrap();
    assert_eq!(&*process::self_path().unwrap(), want.to_str().unwrap());
}

#[test]
fn linux_child_starts_in_the_directory_it_was_given() {
    let d = Dir::new();
    let dir = fs::resolve(&d.at("")).unwrap();
    let got = process::run_status(&Command {
        cwd: dir.clone(),
        ..command("pwd")
    })
    .unwrap();
    assert_eq!(got.stdout.trim_end(), &*dir);
}

#[test]
fn linux_range_locks_belong_to_the_open_file() {
    let d = Dir::new();
    let one = fs::open(&d.at("f"), OpenHow::ReadWriteCreate).unwrap();
    let two = fs::open(&d.at("f"), OpenHow::ReadWrite).unwrap();
    let range = |start| FlockMode::RangeExclusive { start, len: 10 };
    fs::lock(one, range(0)).unwrap();
    assert_eq!(
        fs::lock(two, range(5)).unwrap_err().kind,
        IoKind::WouldBlock
    );
    fs::lock(two, range(10)).unwrap();
    // Closing another descriptor of the file keeps the lock, unlike with classic locks.
    let three = fs::open(&d.at("f"), OpenHow::ReadWrite).unwrap();
    fs::close(three).unwrap();
    assert_eq!(
        fs::lock(two, range(0)).unwrap_err().kind,
        IoKind::WouldBlock
    );
    fs::close(one).unwrap();
    fs::lock(two, range(0)).unwrap();
    fs::close(two).unwrap();
}
