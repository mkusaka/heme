//! `apps/bwc/bwc_tests.blood`, ported test by test: everything about files and stripes.
use super::*;
use crate::count::bwc_tests::{self as shared, all_wants, bytes_only, counts_bytes, ref_counts};
use std::fs::File;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};

const LINES: Wants = Wants {
    lines: true,
    words: false,
    chars: false,
    bytes: true,
    max_line: false,
};
const CHARS: Wants = Wants {
    lines: false,
    words: false,
    chars: true,
    bytes: false,
    max_line: false,
};
const LONGEST: Wants = Wants {
    lines: false,
    words: false,
    chars: false,
    bytes: false,
    max_line: true,
};
/// Past the largest file offset.
const TOO_LONG: u64 = 1 << 63;

fn job(wants: Wants, enc: Encoding) -> Job {
    Job { wants, enc }
}

/// Lines, words, bytes, characters and the longest line.
fn five(c: impl Into<shared::Counts>) -> [usize; 5] {
    let c = c.into();
    [c.lines, c.words, c.bytes, c.chars, c.max_line]
}

fn wanted(d: &[u8], w: Wants, enc: Encoding) -> Option<[usize; 5]> {
    Some(five(ref_counts(d, w, enc)))
}

/// A stripe counts all bytes it reads, whether or not they are wanted.
fn got(c: Option<Counts>) -> Option<[usize; 5]> {
    c.map(five)
}

fn write(dir: &tempfile::TempDir, name: &str, d: impl AsRef<[u8]>) -> PathBuf {
    let p = dir.path().join(name);
    std::fs::write(&p, d).unwrap();
    p
}

fn count_file(p: &Path, w: Wants, enc: Encoding) -> Counts {
    use std::os::unix::ffi::OsStrExt;
    count_path(p.as_os_str().as_bytes(), &job(w, enc), &mut Vec::new()).unwrap()
}

/// `count_opened_fd` with a pool of `width` threads.
fn count_open(f: &File, w: Wants, width: u64) -> Counts {
    count_fd(
        f.as_raw_fd(),
        &job(w, Encoding::Utf8),
        || width,
        &mut Vec::new(),
    )
    .unwrap()
}

fn threads() -> [u64; 2] {
    [1, MAX_STRIPES]
}

#[test]
fn a_byte_only_count_is_stat_sized_only_when_no_walk_is_needed() {
    let both = Wants {
        bytes: true,
        ..CHARS
    };
    assert!(bytes_only().is_size(Encoding::Utf8) && bytes_only().is_size(Encoding::Single));
    assert!(CHARS.is_size(Encoding::Single) && !CHARS.is_size(Encoding::Utf8));
    assert!(both.is_size(Encoding::Single) && !both.is_size(Encoding::Utf8));
    assert!(!LINES.is_size(Encoding::Single));
    assert!(!all_wants().is_size(Encoding::Utf8));
}

#[test]
fn seeking_a_regular_file_to_its_end_answers_its_remaining_bytes_and_consumes_them() {
    let td = tempfile::tempdir().unwrap();
    let mut f = File::open(write(&td, "ten", "0123456789")).unwrap();
    let raw = f.as_raw_fd();
    assert_eq!(trusted_len(raw), Some(10));
    assert_eq!(rest_to_end(raw), Some(10));
    // The same descriptor is at end of file now: a second operand answers zero, not ten.
    assert_eq!(rest_to_end(raw), Some(0));
    assert_eq!(f.read(&mut [0; 64]).unwrap(), 0);
}

/// A Linux kernfs attribute reports a size of 4096 with no block behind it while reading two
/// bytes: the byte-only shortcut must not take it at its word.
#[test]
fn a_size_with_no_block_behind_it_is_read_not_trusted() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let p = Path::new("/sys/kernel/fscaps");
    let known = stat_path(b"/sys/kernel/fscaps");
    if !known.known || !known.regular || known.len == 0 {
        return;
    }
    // Reading is the ground truth.
    let read = std::fs::read(p).unwrap().len() as u64;
    assert_ne!(known.len, read);
    assert!(known.len == 4096 && read > 0);
    assert_eq!(count_file(p, bytes_only(), Encoding::Utf8).bytes, read);
}

#[test]
fn probe_path_follows_symlinks_and_all_hole_sparse_files_take_the_o1_size_path() {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{MetadataExt, symlink};
    let td = tempfile::tempdir().unwrap();
    let dir = td.path();
    let target = write(&td, "small", "hi there\n");
    std::fs::create_dir(dir.join("sub")).unwrap();
    symlink(&target, dir.join("sym_small")).unwrap();
    symlink(dir.join("sub"), dir.join("sym_dir")).unwrap();
    symlink(dir.join("missing"), dir.join("sym_broken")).unwrap();
    let probe = |name: &str| stat_path(dir.join(name).as_os_str().as_bytes());

    let file = probe("sym_small");
    assert!(file.known && file.regular && file.len == 9);
    assert_eq!(crate::number_width(&[file]), 1);
    let sub = probe("sym_dir");
    assert!(sub.known && !sub.regular);
    assert_eq!(crate::number_width(&[sub]), 7);
    assert!(!probe("sym_broken").known);
    let path = |name: &str| dir.join(name).as_os_str().as_bytes().to_vec();
    let count = |name| count_path(&path(name), &job(all_wants(), Encoding::Utf8), &mut vec![]);
    assert_eq!(count("sym_dir").err(), Some(libc::EISDIR));
    assert_eq!(count("sym_broken").err(), Some(libc::ENOENT));

    // 1 GiB without a block: the size is believed on a real file system.
    let sparse = dir.join("sparse");
    File::create(&sparse).unwrap().set_len(1 << 30).unwrap();
    let f = File::open(&sparse).unwrap();
    assert_eq!(f.metadata().unwrap().blocks(), 0);
    assert_eq!(trusted_len(f.as_raw_fd()), Some(1 << 30));
    assert_eq!(rest_to_end(f.as_raw_fd()), Some(1 << 30));
    let known = probe("sparse");
    assert!(known.known && known.regular && known.len == 1 << 30);
    let c = count_file(&sparse, bytes_only(), Encoding::Single);
    assert_eq!(c.bytes, 1 << 30);
}

/// Here nothing measured before the open is passed on, so only the open file can answer.
#[test]
fn count_source_uses_fstat_size_on_open_fd_rather_than_stale_pre_open_stat() {
    let td = tempfile::tempdir().unwrap();
    let p = write(&td, "data", "0123456789");
    assert_eq!(count_file(&p, bytes_only(), Encoding::Utf8).bytes, 10);
    write(&td, "data", "0123456789abcdefghijklmno");
    assert_eq!(count_file(&p, bytes_only(), Encoding::Utf8).bytes, 25);
    assert_eq!(count_file(&p, CHARS, Encoding::Single).chars, 25);
    write(&td, "data", "xyz");
    assert_eq!(count_file(&p, bytes_only(), Encoding::Utf8).bytes, 3);
    write(&td, "data", "");
    assert_eq!(count_file(&p, bytes_only(), Encoding::Utf8).bytes, 0);
}

#[test]
fn character_stripes_own_split_leads_not_following_bytes_or_newlines() {
    let td = tempfile::tempdir().unwrap();
    let f = File::open(write(
        &td,
        "bytes",
        b"abc\xf0\x9f\x98\x80\xe2\x82\n\xe2\x82\xac\x80Z\xc2",
    ))
    .unwrap();
    let w = Wants {
        chars: true,
        ..LINES
    };
    let c = count_stripes(f.as_raw_fd(), 16, &job(w, Encoding::Utf8), 4).unwrap();
    assert_eq!((c.chars, c.lines, c.bytes), (7, 1, 16));
}

#[test]
fn lines_only_matches_only_l_and_lc_and_stripes_accurately() {
    let lines = Wants {
        bytes: false,
        ..LINES
    };
    assert!(lines.only_lines());
    assert!(LINES.only_lines());
    let more = [
        Wants {
            words: true,
            ..lines
        },
        Wants {
            chars: true,
            ..lines
        },
        Wants {
            max_line: true,
            ..lines
        },
        bytes_only(),
    ];
    assert!(more.iter().all(|w| !w.only_lines()));
    let td = tempfile::tempdir().unwrap();
    let f = File::open(write(&td, "lines", "a\nb\nc\nd\ne")).unwrap();
    for enc in [Encoding::Single, Encoding::Utf8] {
        let c = count_stripes(f.as_raw_fd(), 9, &job(LINES, enc), 4).unwrap();
        assert_eq!((c.lines, c.bytes, c.need()), (4, 9, 0));
    }
}

#[test]
fn streaming_stripe_path_dispatches_at_stripe_min_and_returns_none_on_truncation_or_bad_fd() {
    const BLOCK: usize = 65_536;
    let blocks = PARALLEL_MIN as usize / BLOCK;
    let len = PARALLEL_MIN + 193;
    // Three newlines in each block of 64 KiB, and two in the tail.
    let mut block = vec![b'a'; BLOCK];
    for at in [0, 32_767, BLOCK - 1] {
        block[at] = b'\n';
    }
    let mut data = block.repeat(blocks);
    let mut tail = [b'b'; 193];
    (tail[0], tail[128]) = (b'\n', b'\n');
    data.extend_from_slice(&tail);
    let lines = blocks as u64 * 3 + 2;
    let td = tempfile::tempdir().unwrap();
    let p = write(&td, "big.txt", &data);
    let lj = job(LINES, Encoding::Utf8);
    let of = |c: Counts| (c.lines, c.bytes);

    assert_eq!(
        of(count_file(&p, LINES, Encoding::Utf8)),
        (lines, len),
        "pool"
    );
    let f = File::open(&p).unwrap();
    for width in threads() {
        assert_eq!(of(count_open(&f, LINES, width)), (lines, len));
        let raw = f.as_raw_fd();
        assert_eq!(
            count_stripes(raw, len, &lj, width).map(of),
            Some((lines, len))
        );
        // A length past the end, as after a truncation, and no file at all.
        assert_eq!(count_stripes(raw, len + 4096, &lj, width), None);
    }
    assert_eq!(count_stripes(-1, 4096, &lj, 1), None);

    // Around the smallest size that is cut. `block` ends with a newline just before it, and the
    // tail begins with one.
    for (size, lines) in [
        (PARALLEL_MIN + 1, blocks as u64 * 3 + 1),
        (PARALLEL_MIN, blocks as u64 * 3),
        (PARALLEL_MIN - 1, blocks as u64 * 3 - 1),
    ] {
        File::options()
            .write(true)
            .open(&p)
            .unwrap()
            .set_len(size)
            .unwrap();
        let mut f = File::open(&p).unwrap();
        assert_eq!(stat_fd(f.as_raw_fd()).len, size);
        assert_eq!(
            of(count_file(&p, LINES, Encoding::Utf8)),
            (lines, size),
            "pool"
        );
        for width in threads() {
            let c = count_stripes(f.as_raw_fd(), size, &lj, width);
            assert_eq!(c.map(of), Some((lines, size)));
            f.rewind().unwrap();
            assert_eq!(of(count_open(&f, LINES, width)), (lines, size));
            // Stripes leave the offset alone; streaming consumes the file.
            let offset = if size >= PARALLEL_MIN { 0 } else { size };
            assert_eq!(f.stream_position().unwrap(), offset);
        }
    }

    // The file ends where a scalar should go on.
    let mut lead = [b'z'; 16];
    lead[15] = 0xe2;
    let f = File::open(write(&td, "lead.txt", lead)).unwrap();
    let w = Wants {
        bytes: true,
        ..CHARS
    };
    let cj = job(w, Encoding::Utf8);
    assert_eq!(count_stripe(f.as_raw_fd(), (0, 16), 32, &cj, false), None);

    // A file that shrank after it was opened is streamed.
    let mut f = File::open(&p).unwrap();
    std::fs::write(&p, "one\ntwo\n").unwrap();
    assert_eq!(f.metadata().unwrap().len(), 8);
    for width in threads() {
        assert_eq!(
            count_parallel(f.as_raw_fd(), PARALLEL_MIN, &lj, width),
            None
        );
        f.rewind().unwrap();
        assert_eq!(of(count_open(&f, LINES, width)), (2, 8));
        assert_eq!(f.stream_position().unwrap(), 8);
    }
}

/// `count_stripes_nl`: cuts that are not at a line end would spoil words and widths.
fn count_stripes_nl(fd: c_int, end: u64, w: Wants, enc: Encoding, width: u64) -> Option<Counts> {
    count_cuts(fd, &plan_cuts(fd, end, width)?, end, &job(w, enc), true)
}

#[test]
fn count_stripes_nl_and_helpers_guard_degenerate_bounds_missing_delimiters_and_match_ref_counts() {
    let all = all_wants();
    let utf8 = Encoding::Utf8;
    let aj = job(all, utf8);
    assert_eq!(cut_after(-1, 0, 100), None);
    assert_eq!(count_stripe(-1, (0, 10), 10, &aj, true), None);
    assert_eq!(count_stripes_nl(-1, 100, all, utf8, 2), None);

    let td = tempfile::tempdir().unwrap();
    let line =
        b"hello \xc3\xa9 \xe4\xb8\x96\xe7\x95\x8c \xf0\x9f\x9a\x80 \xe3\x80\x80\xff\xfe\tcol\n";
    let sample = [&line.repeat(600)[..], b"end"].concat();
    let len = sample.len() as u64;
    let f = File::open(write(&td, "mixed.bin", &sample)).unwrap();
    let raw = f.as_raw_fd();
    for (from, to) in [
        (len, len),
        (u64::MAX, u64::MAX),
        (TOO_LONG, u64::MAX),
        (5, 3),
    ] {
        assert_eq!(cut_after(raw, from, to), None, "{from} {to}");
    }
    let stripe = |range, end| count_stripe(raw, range, end, &aj, true);
    assert_eq!(stripe((10, 5), len), None);
    assert_eq!(stripe((0, len + 1), len), None);
    assert_eq!(stripe((0, len + 1), len + 1), None);
    // Only the last stripe may end inside of a line.
    assert_eq!(stripe((0, 1), len), None);
    assert_eq!(got(stripe((5, 5), len)), Some([0; 5]));
    for width in [0, 1, MAX_STRIPES + 1, u64::MAX] {
        assert_eq!(count_stripes_nl(raw, len, all, utf8, width), None);
    }
    assert_eq!(count_stripes_nl(raw, 2, all, utf8, 3), None);
    for width in 2..=MAX_STRIPES {
        for enc in [utf8, Encoding::Single] {
            let c = count_stripes_nl(raw, len, all, enc, width);
            assert_eq!(got(c), wanted(&sample, all, enc), "{enc:?} {width}");
        }
    }

    // No newline where one is looked for.
    let f = File::open(write(&td, "nonl.txt", vec![b'x'; 327_680])).unwrap();
    assert_eq!(cut_after(f.as_raw_fd(), 0, 327_680), None);
    let c = count_stripes_nl(f.as_raw_fd(), 327_680, all, utf8, 2);
    assert_eq!(c, None);
    // The only newline is the last byte, which leaves an empty second stripe.
    let tail = [&[b'z'; 127][..], b"\n"].concat();
    let f = File::open(write(&td, "tail_nl.txt", &tail)).unwrap();
    let c = count_stripes_nl(f.as_raw_fd(), 128, all, utf8, 2);
    assert_eq!(got(c), wanted(&tail, all, utf8));
}

#[test]
fn count_stripes_nl_returns_none_when_descriptor_size_differs_from_end() {
    let (all, utf8) = (all_wants(), Encoding::Utf8);
    // Newlines at 31, 47, 63, 95 and 127, so that 64 and 128 bytes both split cleanly.
    let part = |b: u8, n: usize| [&vec![b; n][..], b"\n"].concat();
    let data = [
        part(b'a', 31),
        part(b'b', 15),
        part(b'c', 15),
        part(b'd', 31),
        part(b'e', 31),
    ]
    .concat();
    assert_eq!(data.len(), 128);
    let want64 = wanted(&data[..64], all, utf8);
    let want128 = wanted(&data, all, utf8);
    assert_eq!(want64.unwrap()[..3], [3, 3, 64]);
    assert_eq!(want128.unwrap()[..3], [5, 5, 128]);
    let td = tempfile::tempdir().unwrap();
    let f = File::open(write(&td, "grow.txt", &data[..64])).unwrap();
    let raw = f.as_raw_fd();
    let lj = job(LINES, utf8);
    let lines = |len, width| count_stripes(raw, len, &lj, width).map(|c| (c.lines, c.bytes));
    assert_eq!(got(count_stripes_nl(raw, 64, all, utf8, 2)), want64);
    assert_eq!(lines(64, 1), Some((3, 64)));
    assert_eq!(lines(64, 2), Some((3, 64)));

    write(&td, "grow.txt", &data);
    // The cut and every stripe still succeed, so only the size check at the end can fail.
    assert_eq!(cut_after(raw, 32, 64), Some(48));
    let aj = job(all, utf8);
    assert!(count_stripe(raw, (0, 48), 64, &aj, true).is_some());
    assert!(count_stripe(raw, (48, 64), 64, &aj, true).is_some());
    for range in [(0, 64), (0, 32), (32, 64)] {
        assert!(count_stripe(raw, range, 64, &lj, false).is_some());
    }
    assert_eq!(count_stripes_nl(raw, 64, all, utf8, 2), None);
    assert_eq!(got(count_stripes_nl(raw, 128, all, utf8, 2)), want128);
    assert_eq!((lines(64, 1), lines(64, 2)), (None, None));
    assert_eq!(lines(128, 1), Some((5, 128)));
    assert_eq!(lines(128, 2), Some((5, 128)));
}

/// The original also checks that one buffer serves several calls. Here a stripe has its own.
#[test]
fn count_stripe_into_plan_newline_cuts_and_count_stripes_nl_cuts_guard_bounds() {
    let (all, utf8) = (all_wants(), Encoding::Utf8);
    let cj = job(CHARS, utf8);
    assert_eq!(CUT_WINDOW, 262_144);
    const { assert!(PARALLEL_MIN > CUT_WINDOW) };
    assert_eq!(count_stripe(-1, (0, 16), 16, &cj, false), None);
    assert_eq!(plan_cuts(-1, 64, 2), None);

    // One newline at 280,000: too far from the start, but not from 20,000 on.
    let td = tempfile::tempdir().unwrap();
    let mut long = vec![b'x'; 300_000];
    long[280_000] = b'\n';
    let f = File::open(write(&td, "long.txt", &long)).unwrap();
    let raw = f.as_raw_fd();
    assert_eq!(cut_after(raw, 0, 300_000), None);
    assert_eq!(cut_after(raw, 20_000, 300_000), Some(280_001));
    assert_eq!(cut_after(raw, TOO_LONG, u64::MAX), None);
    let stripe = |range, len| count_stripe(raw, range, len, &cj, false);
    assert_eq!(stripe((10, 5), 300_000), None);
    assert_eq!(stripe((0, 300_001), 300_000), None);
    assert_eq!(stripe((0, 1), TOO_LONG), None);
    assert!(stripe((5, 5), 300_000).is_some());
    for _ in 0..2 {
        assert_eq!(stripe((0, 300_000), 300_000).unwrap().chars, 300_000);
    }

    let mut small = [b'a'; 64];
    (small[31], small[63]) = (b'\n', b'\n');
    let f = File::open(write(&td, "small.txt", small)).unwrap();
    let raw = f.as_raw_fd();
    for (len, width) in [(64, 1), (64, MAX_STRIPES + 1), (TOO_LONG, 2)] {
        assert_eq!(plan_cuts(raw, len, width), None, "{len} {width}");
    }
    let cuts = |fd, cuts: &[u64], end| count_cuts(fd, cuts, end, &job(all, utf8), true);
    assert_eq!(cuts(-1, &[0, 32, 64], 64), None);
    for bad in [
        &[0, 64][..],
        &[1, 32, 64],
        &[0, 32, 63],
        &[0, 32, 32, 64],
        &[0, 48, 32, 64],
        &[0, 16, 64],
    ] {
        assert_eq!(cuts(raw, bad, 64), None, "{bad:?}");
    }
    assert_eq!(cuts(raw, &[0, 32, 128], 128), None);
    let want = wanted(&small, all, utf8);
    assert_eq!(got(cuts(raw, &[0, 32, 64], 64)), want);
    assert_eq!(got(cuts(raw, &[0, 64, 64], 64)), want);
}

#[test]
fn count_opened_fd_falls_back_sequentially_on_hugeline_file_and_stripes_lined_file() {
    let mut single = [b'x'; 140];
    for (at, b) in [(10, b'\n'), (70, b'\t'), (80, 12), (90, 0xa0), (100, b'\r')] {
        single[at] = b;
    }
    let max = |c: shared::Counts| c.max_line;
    assert_eq!(
        max(counts_bytes(single, LONGEST, Encoding::Single)),
        max(ref_counts(single, LONGEST, Encoding::Single))
    );
    assert_eq!(cut_after(-1, 0, PARALLEL_MIN), None);

    // Without a newline nothing can be cut, so the file is streamed.
    let td = tempfile::tempdir().unwrap();
    let mut data = vec![b'a'; PARALLEL_MIN as usize];
    let mut f = File::open(write(&td, "huge.txt", &data)).unwrap();
    assert_eq!(plan_cuts(f.as_raw_fd(), PARALLEL_MIN, 4), None);
    let c = count_open(&f, LONGEST, 4);
    assert_eq!((c.bytes, c.max_line), (PARALLEL_MIN, PARALLEL_MIN));
    assert_eq!(f.stream_position().unwrap(), PARALLEL_MIN);

    // With newlines the stripes leave the offset alone.
    for at in (0..data.len()).step_by(65_536) {
        data[at] = b'\n';
    }
    let mut f = File::open(write(&td, "lined.txt", &data)).unwrap();
    assert!(plan_cuts(f.as_raw_fd(), PARALLEL_MIN, 4).is_some());
    let c = count_open(&f, LONGEST, 4);
    assert_eq!((c.bytes, c.max_line), (PARALLEL_MIN, 65_535));
    assert_eq!(f.stream_position().unwrap(), 0);
}

/// One stripe, as on one processor.
#[test]
fn count_stripe_into_checked_rejects_descriptor_growth_non_regular_fd_and_preserves_offset() {
    let utf8 = Encoding::Utf8;
    // A scalar of two bytes in each half, so characters and bytes differ.
    let mut data = [b'a'; 128];
    for at in [0, 64] {
        data[at..at + 2].copy_from_slice("é".as_bytes());
    }
    for at in [31, 63, 127] {
        data[at] = b'\n';
    }
    let checked = |fd, len, w| count_stripes(fd, len, &job(w, utf8), 1);
    let lines = |fd, len| checked(fd, len, LINES).map(|c| (c.lines, c.bytes));
    let chars = |fd, len| checked(fd, len, CHARS).map(|c| c.chars);
    assert_eq!(ref_counts(&data[..64], CHARS, utf8).chars, 63);
    assert_eq!(ref_counts(data, CHARS, utf8).chars, 126);
    assert_eq!(lines(-1, 64), None);
    assert_eq!(chars(-1, 0), None);

    let td = tempfile::tempdir().unwrap();
    let mut f = File::open(write(&td, "grow.txt", &data[..64])).unwrap();
    let raw = f.as_raw_fd();
    assert_eq!(lines(raw, 64), Some((2, 64)));
    assert_eq!(chars(raw, 64), Some(63));
    assert_eq!(f.stream_position().unwrap(), 0);

    write(&td, "grow.txt", data);
    // The bytes are still there, so only the size check can fail.
    for w in [LINES, CHARS] {
        assert!(count_stripe(raw, (0, 64), 64, &job(w, utf8), false).is_some());
        assert_eq!(checked(raw, 64, w), None);
    }
    assert_eq!(lines(raw, 0), None);
    assert_eq!(lines(raw, 128), Some((3, 128)));
    assert_eq!(chars(raw, 128), Some(126));
    assert_eq!(f.stream_position().unwrap(), 0);

    let d = File::open(td.path()).unwrap();
    assert_eq!(lines(d.as_raw_fd(), 0), None);
    assert_eq!(lines(d.as_raw_fd(), 16), None);
}
