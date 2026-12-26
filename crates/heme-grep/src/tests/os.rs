//! Tests of the handwritten `os` functions, from those of Blood's `std.os`.
use super::*;

fn mmap_fd_errno(fd: BorrowedFd, len: usize) -> i32 {
    mmap_ro_fd(fd, len).map_or_else(|e| e.code, |_| 0)
}

/// `std/os/fd_tests.blood`, without the parts about the path-based `mmap_ro`.
#[test]
fn mmap_ro_fd_maps_open_regular_files_and_validates_empty_prefix_oob_and_bad_descriptors() {
    let dir_path = temp_dir("/tmp", "b2_mmap_fd").unwrap();
    let _later = crate::Defer(|| {
        let _ = remove_all(&dir_path);
    });
    let orig_path = format!("{dir_path}/orig.bin");
    let evil_path = format!("{dir_path}/evil.bin");
    let empty_path = format!("{dir_path}/empty.bin");
    std::fs::write(&orig_path, "ORIGINAL_INODE_PAYLOAD_42").unwrap();
    std::fs::write(&evil_path, "SWAPPED_SYMLINK_PAYLOAD!!").unwrap();
    std::fs::write(&empty_path, "").unwrap();

    // Empty regular file: len 0 -> empty view, len 1 -> EINVAL.
    let efd = open(&empty_path, O_RDONLY, 0).unwrap();
    assert_eq!(mmap_ro_fd(efd.borrow(), 0).unwrap().len(), 0);
    assert_eq!(mmap_fd_errno(efd.borrow(), 1), EINVAL);

    // Non-regular descriptors: EINVAL even for len 0.
    let dir = DirFd::open_dir(&dir_path).unwrap();
    assert_eq!(mmap_fd_errno(dir.borrow(), 0), EINVAL);
    assert_eq!(mmap_fd_errno(dir.borrow(), 1), EINVAL);
    let (pr, _pw) = std::io::pipe().unwrap();
    assert_eq!(mmap_fd_errno(BorrowedFd(pr.as_raw_fd()), 0), EINVAL);
    assert_eq!(mmap_fd_errno(BorrowedFd(pr.as_raw_fd()), 1), EINVAL);

    // Negative descriptor: EBADF even for len 0.
    assert_eq!(mmap_fd_errno(BorrowedFd(-1), 0), libc::EBADF);
    assert_eq!(mmap_fd_errno(BorrowedFd(-1), 1), libc::EBADF);

    // Write-only descriptor: PROT_READ mmap refused with EACCES.
    let wfd = open(&evil_path, O_WRONLY, 0).unwrap();
    assert_eq!(mmap_fd_errno(wfd.borrow(), 1), EACCES);

    // The mapping binds the original inode and outlives the descriptor.
    let survivor = {
        let fd = open(&orig_path, O_RDONLY | o_nofollow(), 0).unwrap();
        assert_eq!(mmap_ro_fd(fd.borrow(), 0).unwrap().len(), 0);
        assert_eq!(mmap_ro_fd(fd.borrow(), 8).unwrap().view_of(), b"ORIGINAL");
        assert_eq!(mmap_fd_errno(fd.borrow(), 26), EINVAL);
        assert_eq!(mmap_fd_errno(fd.borrow(), usize::MAX), EINVAL);
        std::fs::remove_file(&orig_path).unwrap();
        std::os::unix::fs::symlink(&evil_path, &orig_path).unwrap();
        let full = mmap_ro_fd(fd.borrow(), 25).unwrap();
        let mut probe = [0; 4];
        assert_eq!(fd.read(&mut probe).unwrap(), 4);
        assert_eq!(&probe, b"ORIG");
        full
    };
    assert_eq!(survivor.view_of(), b"ORIGINAL_INODE_PAYLOAD_42");
}
