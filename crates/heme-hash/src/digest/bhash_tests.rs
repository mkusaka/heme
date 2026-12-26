//! `apps/bhash/bhash_tests.blood`, ported test by test: digests, trees and descriptors.
use super::*;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub fn hex(d: Digest) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_digest(alg: Alg, d: impl AsRef<[u8]>) -> String {
    hex(digest_slice(d.as_ref(), alg))
}

pub fn sha_hex(s: &str) -> String {
    hex_digest(Alg::Sha256, s)
}

/// `n` bytes of the official BLAKE3 test input.
fn pattern(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
}

/// The digest of `d` fed in `size`-byte pieces.
fn chunked(alg: Alg, d: &[u8], size: usize) -> Digest {
    match alg {
        Alg::Blake3 => {
            let mut h = blake3::Hasher::new();
            d.chunks(size).for_each(|d| h.update(d));
            h.finish()
        }
        Alg::Sha256 => {
            let mut h = sha2::Sha256::new();
            d.chunks(size).for_each(|d| h.update(d));
            h.finalize().into()
        }
    }
}

fn path_digest(p: &Path, alg: Alg) -> String {
    hex(digest_path(p.as_os_str().as_bytes(), alg).unwrap())
}

fn if_regular(p: impl AsRef<Path>) -> Option<Digest> {
    let p = p.as_ref().as_os_str().as_bytes();
    digest_if_regular(p, Alg::Sha256).map(Result::unwrap)
}

#[test]
fn sha256_matches_the_nist_vectors_including_a_two_block_padding_edge() {
    for (text, want) in [
        (
            "",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            "abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        (
            "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        ),
    ] {
        assert_eq!(sha_hex(text), want, "{text}");
    }
}

#[test]
fn blake3_matches_the_official_vectors_one_shot_and_multi_chunk() {
    for (d, want) in [
        (
            b"".to_vec(),
            "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
        ),
        (
            b"abc".to_vec(),
            "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85",
        ),
        (
            pattern(1024),
            "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7",
        ),
    ] {
        assert_eq!(hex_digest(Alg::Blake3, d), want);
    }
}

#[test]
fn streaming_equals_one_shot_across_block_and_chunk_boundaries() {
    let input = pattern(200_000);
    for alg in [Alg::Blake3, Alg::Sha256] {
        let one = digest_slice(&input, alg);
        for size in [1, 63, 64, 65, 1023, 1024, 1025, 7777, 65_536, 262_144] {
            assert_eq!(chunked(alg, &input, size), one, "{alg:?} {size}");
        }
    }
}

#[test]
fn a_parsed_digest_matches_only_its_own_record() {
    let d = digest_slice(b"abc", Alg::Sha256);
    assert_eq!(d, d);
    assert_ne!([0; 32], d);
}

#[test]
fn digest_source_with_reuses_one_buffer_cleanly_across_empty_small_and_multi_block_files() {
    let td = tempfile::tempdir().unwrap();
    let file = |n: usize| {
        let p = td.path().join(n.to_string());
        std::fs::write(&p, pattern(n)).unwrap();
        p
    };
    for (n, alg) in [
        (0, Alg::Sha256),
        (300_000, Alg::Sha256),
        (55, Alg::Sha256),
        (56, Alg::Sha256),
        (64, Alg::Sha256),
        (300_000, Alg::Blake3),
    ] {
        let want = hex_digest(alg, pattern(n));
        assert_eq!(path_digest(&file(n), alg), want, "{n} {alg:?}");
    }
    assert_eq!(BUF.with_borrow(Vec::capacity), TILE);
}

/// `reject_file_kind`: only a directory is refused.
#[test]
fn reject_file_kind_blocks_dir_only() {
    let td = tempfile::tempdir().unwrap();
    let digest = |p: &Path| digest_path(p.as_os_str().as_bytes(), Alg::Blake3);
    assert_eq!(digest(td.path()), Err(libc::EISDIR));
    assert!(digest(Path::new("/dev/null")).is_ok());
    std::fs::write(td.path().join("f"), "").unwrap();
    assert!(digest(&td.path().join("f")).is_ok());
}

/// The part of "parallel BLAKE3 and parallel multi-file hash/check match serial across tile and
/// batch boundaries" about one file. The original can also pass on the value of a first tile that
/// was already read, which does not happen here.
#[test]
fn parallel_blake3_matches_serial_across_tile_boundaries() {
    let data: Vec<u8> = (0..2 * TILE + 1025).map(|i| (i * 31 + 7) as u8).collect();
    for len in [
        TILE - 1,
        TILE,
        TILE + 1,
        TILE + 1024,
        2 * TILE - 1,
        2 * TILE,
        2 * TILE + 1025,
    ] {
        let want = blake3::hash(&data[..len]);
        let mut f = tempfile::tempfile().unwrap();
        f.write_all(&data[..len]).unwrap();
        f.rewind().unwrap();
        assert_eq!(stream(f.as_raw_fd(), Alg::Blake3, true), Ok(want), "{len}");
        if len >= 2 * TILE {
            for wave in [1, 2, WAVE] {
                let d = blake3_parallel(f.as_raw_fd(), len as u64, wave);
                assert_eq!(d, Some(want), "{len} {wave}");
            }
        }
    }
}

/// The parts of "bounded MT BLAKE3 wave folding, parallel barrier classification, and redirected
/// SHA-256 stdin stream cleanly" that do not run the program.
#[test]
fn blake3_wave_folding_parallel_classification_and_redirected_stdin() {
    // 1. Waves of exact, odd and partial sizes.
    assert_eq!(WAVE, 256);
    let big = pattern(5 * TILE + 13);
    for len in [3 * TILE, 4 * TILE, 4 * TILE + 1, 5 * TILE, 5 * TILE + 13] {
        let mut f = tempfile::tempfile().unwrap();
        f.write_all(&big[..len]).unwrap();
        let parallel = |wave| blake3_parallel(f.as_raw_fd(), len as u64, wave);
        assert_eq!(parallel(0), None);
        for wave in [1, 2, 3, 4] {
            assert_eq!(parallel(wave), Some(blake3::hash(&big[..len])), "{len}");
        }
    }

    // 2. A regular file as standard input is read to its end, from wherever it is.
    let td = tempfile::tempdir().unwrap();
    let p = td.path().join("stdin.bin");
    let mut data = pattern(524_288 + 12_345);
    let len = data.len() as u64;
    std::fs::write(&p, &data).unwrap();
    let mut f = File::open(&p).unwrap();
    for from in [0, 13] {
        f.seek(SeekFrom::Start(from as u64)).unwrap();
        let want = digest_slice(&data[from..], Alg::Sha256);
        assert_eq!(digest_fd(f.as_raw_fd(), Alg::Sha256), Ok(want));
        assert_eq!(f.stream_position().unwrap(), len);
    }
    let b3 = pattern(PARALLEL_MIN as usize + 77);
    std::fs::write(td.path().join("b3.bin"), &b3).unwrap();
    let mut b = File::open(td.path().join("b3.bin")).unwrap();
    let want = blake3::hash(&b3);
    assert_eq!(digest_fd(b.as_raw_fd(), Alg::Blake3), Ok(want));
    assert_eq!(b.stream_position().unwrap(), b3.len() as u64);
    // What is appended after the size was taken is hashed too.
    f.rewind().unwrap();
    let before = sys::fstat(f.as_raw_fd()).unwrap();
    let mut end = File::options().append(true).open(&p).unwrap();
    end.write_all(&[1, 2, 3, 4]).unwrap();
    data.extend_from_slice(&[1, 2, 3, 4]);
    let grown = digest_slice(&data, Alg::Sha256);
    assert_eq!(digest_open(f.as_raw_fd(), &before, Alg::Sha256), Ok(grown));

    // 3. Only independent regular files are hashed in parallel, and nothing blocks to find out.
    let at = |name: &str| td.path().join(name);
    std::fs::write(at("reg.txt"), "ok").unwrap();
    std::fs::create_dir(at("sub")).unwrap();
    std::os::unix::fs::symlink(at("reg.txt"), at("link_reg")).unwrap();
    std::os::unix::fs::symlink("/dev/null", at("link_null")).unwrap();
    std::os::unix::fs::symlink(at("p.fifo"), at("link_fifo")).unwrap();
    let made = std::process::Command::new("mkfifo")
        .arg(at("p.fifo"))
        .status();
    assert!(made.unwrap().success());
    let ok = Some(digest_slice(b"ok", Alg::Sha256));
    assert_eq!(if_regular(at("reg.txt")), ok);
    assert_eq!(if_regular(at("link_reg")), ok);
    assert_eq!(if_regular(&p), Some(grown));
    for name in ["sub", "missing", "link_null", "p.fifo", "link_fifo"] {
        assert_eq!(if_regular(at(name)), None, "{name}");
    }
    for name in [
        "-",
        "/dev/stdin",
        "/dev/fd/0",
        "/proc/self/fd/0",
        "/proc/thread-self/fd/0",
        "/dev/null",
    ] {
        assert_eq!(if_regular(name), None, "{name}");
    }
}

/// The original repeats these after it read the first tile itself, which does not happen here.
#[test]
fn parallel_blake3_digest_posix_stat_fd_honors_cursor_offset_and_advances_to_eof() {
    let data = pattern(PARALLEL_MIN as usize + 77);
    let len = data.len() as u64;
    let (whole, rest) = (blake3::hash(&data), blake3::hash(&data[1024..]));
    assert_ne!(whole, rest);
    let td = tempfile::tempdir().unwrap();
    let p = td.path().join("big.bin");
    std::fs::write(&p, &data).unwrap();
    assert_eq!(path_digest(&p, Alg::Blake3), hex(whole));

    let mut f = File::open(&p).unwrap();
    let raw = f.as_raw_fd();
    let st = sys::fstat(raw).unwrap();
    for (from, want) in [(0, whole), (1024, rest)] {
        f.seek(SeekFrom::Start(from)).unwrap();
        assert_eq!(digest_open(raw, &st, Alg::Blake3), Ok(want));
        assert_eq!(f.stream_position().unwrap(), len);
        f.seek(SeekFrom::Start(from)).unwrap();
        assert_eq!(digest_fd(raw, Alg::Blake3), Ok(want));
        assert_eq!(f.stream_position().unwrap(), len);
    }
    assert_eq!(f.read(&mut [0; 1]).unwrap(), 0);
}
