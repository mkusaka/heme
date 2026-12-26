use super::tables::*;
use super::*;
use crate::cli::VERSION;

use crate::external::{Limits, Reader, beats, merge_files, sort_stream};
use crate::io::{Sink, Temps, output_is_input};
use crate::radix::{PAR_MIN, find_parallel, split};
use crate::{MAP_MIN, copy_in_place, sort_mapped, sys};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use tempfile::TempDir;

fn dir() -> TempDir {
    tempfile::tempdir().unwrap()
}

fn join(dir: &TempDir, name: &str) -> String {
    dir.path().join(name).to_str().unwrap().to_string()
}

fn subdirectory(dir: &TempDir, name: &str) -> String {
    let path = join(dir, name);
    std::fs::create_dir(&path).unwrap();
    path
}

fn read(path: impl AsRef<Path>) -> Vec<u8> {
    std::fs::read(path).unwrap()
}

fn write(path: impl AsRef<Path>, data: impl AsRef<[u8]>) {
    std::fs::write(path, data).unwrap();
}

fn inode(path: impl AsRef<Path>) -> u64 {
    std::fs::metadata(path).unwrap().ino()
}

#[test]
fn exec_sorts_stdin_prints_help_and_version_checks_order_and_handles_u_s_z_n_v_and_r() {
    assert_runs(&[], b"b\na\nc\n", b"a\nb\nc\n");
    for (flag, input, want) in EXEC_1FLAG_CASES {
        // The one expectation that names a release.
        let want = if flag == "--version" { VERSION } else { want };
        assert_runs(&[flag], input.as_bytes(), want.as_bytes());
    }
    let (code, help, err) = run(&["--help"], b"");
    let help = String::from_utf8(help).unwrap();
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(help.starts_with("hsort - sort lines of text files\n\nUsage: hsort"));
    assert!(help.contains("-k, --key=KEYDEF"));
    assert_runs(&["-c", "-n"], b"9\n10\n100\n", b"");
    for (flag, input, err) in [
        ("-c", "b\na\nc\n", "hsort: -:2: disorder: a\n"),
        ("-C", "b\na\nc\n", ""),
        ("--check=q", "z\na", ""),
    ] {
        assert_fails(&[flag], input.as_bytes(), 1, err);
    }
    assert_runs(&["-k1,1", "-u"], b"a 2\na 1\n", b"a 2\n");
    assert_runs(&["-k1,1", "-s"], b"b 1\na 1\nb 0\n", b"a 1\nb 1\nb 0\n");
    let [a, b, c] = [
        "9999999999999999999999999999999999999999999999999\n",
        "12345678901234567890123456789012345678901234567890\n",
        "12345678901234567890123456789012345678901234567891\n",
    ];
    assert_runs(
        &["-n"],
        [c, b, a].concat().as_bytes(),
        [a, b, c].concat().as_bytes(),
    );
    let (code, out, err) = run(&["-b", "-R", "-u"], b"  a\na\n\ta\nb\n");
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out == b"  a\nb\n" || out == b"b\n  a\n");
    let (code, _, err) = run(&["--sort=unknown"], b"");
    assert!(code == 1 && err.contains("Valid arguments are:"));
    assert_eq!(run(&["--c"], b"").0, 2);
    let numbered = b"10:X\n02:a\n2:b\n1:z\n";
    assert_runs(
        &["-r", "-t:", "-k1,1n"],
        numbered,
        b"1:z\n2:b\n02:a\n10:X\n",
    );
    assert_runs(&["-ru", "-t:", "-k1,1n"], numbered, b"1:z\n02:a\n10:X\n");
    let args = ["-r", "-t:", "-k1,1n", "-k2.1f,2.1"];
    assert_runs(&args, b"2:Z\n10:A\n2:a\n2:B\n", b"2:a\n2:B\n2:Z\n10:A\n");
}

#[test]
fn exec_handles_broken_pipes_usage_faults_missing_inputs_late_open_errors_and_host_ram_probes() {
    let dir = dir();
    let input = join(&dir, "in.txt");
    write(&input, "b\na\n");
    for (args, signal) in [(&input[..], true), ("--version", false), ("--help", false)] {
        stdio::replace(Capture {
            broken: true,
            ..Capture::default()
        });
        let (code, caught) = execute(&words(&[args]));
        assert_eq!(code, 0);
        if signal {
            assert_eq!(caught, Some(libc::SIGPIPE));
        }
    }
    let hint = "Try 'hsort --help' for more information.\n";
    assert_fails(
        &["-k0"],
        b"",
        2,
        "hsort: field number is zero: invalid field specification '0'\n",
    );
    assert_fails(
        &["-n", "-g"],
        b"",
        2,
        "hsort: options '-gn' are incompatible\n",
    );
    assert_fails(
        &["--nope"],
        b"",
        2,
        &format!("hsort: unrecognized option '--nope'\n{hint}"),
    );
    let extra = "hsort: extra operand 'two' not allowed with -c\n";
    assert_fails(&["-c", "one", "two"], b"", 2, extra);
    let missing = join(&dir, "nope.txt");
    let msg = format!("hsort: cannot read: {missing}: No such file or directory\n");
    assert_fails(&[&missing], b"", 2, &msg);
    let out = join(&dir, "out");
    write(&out, "original\n");
    assert_eq!(run(&["-S1K", "-o", &out, "-", &missing], b"a\nb\n").0, 2);
    assert_eq!(read(&out), b"original\n");

    // The memory size is only asked for when a percentage needs it.
    let never = || panic!("asked");
    assert!(parse(&words(&["-S", "64M"]), NOFILE, never).is_ok());
    let Ok(Action::Run(o)) = parse(&words(&["-S", "50%"]), NOFILE, sys::physical_memory) else {
        panic!("a percentage is a size");
    };
    assert!(o.buffer * 2 >= 1_048_576);
}

#[test]
fn file_sinks_lazy_empty_input_o_overlap_detection_and_output_paths_handle_in_place_writes_safely()
{
    let dir = dir();
    let empty = join(&dir, "empty.out");
    assert_runs(&["-o", &empty], b"", b"");
    assert!(read(&empty).is_empty());
    let file = join(&dir, "out.txt");
    write(&file, "b\na\n");
    assert_runs(&["-o", &file, &file], b"", b"");
    assert_eq!(read(&file), b"a\nb\n");
    let (src, dst) = (join(&dir, "src.txt"), join(&dir, "dst.txt"));
    write(&src, "c\na\nb\n");
    assert_runs(&["-o", &dst, &src], b"", b"");
    assert_eq!(read(&dst), b"a\nb\nc\n");
    assert_eq!(read(&src), b"c\na\nb\n");
    let early = dir.path().join("early.txt");
    let mut sink = Sink::file(&early);
    sink.write(b"kept\n").unwrap();
    sink.finish().unwrap();
    assert_eq!(read(&early), b"kept\n");
    Sink::stdout().finish().unwrap();
    assert!(stdio::replace(Capture::default()).out.is_empty());

    let (same, other) = (join(&dir, "same.txt"), join(&dir, "other.txt"));
    write(&same, "b\na\n");
    write(&other, "c\nd\n");
    assert!(output_is_input(&options(&["-o", &same, &same])));
    assert!(!output_is_input(&options(&["-o", &same, &other])));
    assert!(!output_is_input(&options(&["-o", &same])));
}

/// Unsorted lines and the sorted ones, large enough to spill with `-S 64K`.
fn spill_text(n: usize) -> (Vec<u8>, Vec<u8>) {
    let line = |i: usize| format!("{} payload-line-data\n", 100_000 + i);
    let up: String = (0..n).map(line).collect();
    let down: String = (0..n).rev().map(line).collect();
    (down.into(), up.into())
}

#[test]
fn streaming_o_over_input_preserves_inode_mode_hardlinks_symlinks_and_works_in_read_only_parent() {
    let dir = dir();
    let tmp = subdirectory(&dir, "tmp");
    let (unsorted, sorted) = spill_text(6_000);
    #[track_caller]
    fn check(spill: bool, out: &str, input: &str, tmp: &str, ino: u64, sorted: &[u8]) {
        let how: &[&str] = if spill { &["-S", "64K"] } else { &["-m"] };
        assert_runs(&[how, &["-T", tmp, "-o", out, input]].concat(), b"", b"");
        assert_eq!(inode(input), ino);
        assert!(read(input) == sorted);
        assert_eq!(entries(Path::new(tmp)), 0);
    }
    let mode = |path: &str| std::fs::metadata(path).unwrap().mode() & 0o777;
    let set_mode = |path: &str, mode| {
        std::fs::set_permissions(path, PermissionsExt::from_mode(mode)).unwrap();
    };
    let (file, link) = (join(&dir, "data.txt"), join(&dir, "data.hl"));
    write(&file, &unsorted);
    set_mode(&file, 0o600);
    std::fs::hard_link(&file, &link).unwrap();
    let ino = inode(&file);
    for (spill, out) in [(true, &file), (false, &link)] {
        check(spill, out, &file, &tmp, ino, &sorted);
        assert_eq!(mode(&file), 0o600);
        assert_eq!(inode(&link), ino);
        assert!(read(&link) == sorted);
    }
    let (target, sym) = (join(&dir, "sym_tgt.txt"), join(&dir, "sym_link"));
    write(&target, &unsorted);
    symlink(&target, &sym).unwrap();
    let hard = join(&dir, "sym_tgt.hl");
    std::fs::hard_link(&target, &hard).unwrap();
    assert!(output_is_input(&options(&["-o", &sym, &hard])));
    let ino = inode(&target);
    for spill in [true, false] {
        check(spill, &sym, &sym, &tmp, ino, &sorted);
        assert!(std::fs::symlink_metadata(&sym).unwrap().is_symlink());
        assert_eq!(inode(&target), ino);
    }
    let locked = subdirectory(&dir, "rodir");
    let item = format!("{locked}/item.txt");
    write(&item, &unsorted);
    let ino = inode(&item);
    set_mode(&locked, 0o555);
    check(true, &item, &item, &tmp, ino, &sorted);
    check(false, &item, &item, &tmp, ino, &sorted);
    set_mode(&locked, 0o755);
}

#[test]
fn merge_and_external_sort_spill_match_sorted_output_and_leave_temp_directories_clean() {
    let dir = dir();
    let (a, b) = (join(&dir, "ma.txt"), join(&dir, "mb.txt"));
    write(&a, "a\nc\n");
    write(&b, "b\nd\n");
    assert_runs(&["-m", &a, &b], b"", b"a\nb\nc\nd\n");
    let tmp = subdirectory(&dir, "tmp1");
    let numbers = |lo, hi, order| number_lines(lo, hi, order, 0, End::Final);
    for (hi, order) in [(201, Order::Asc), (101, Order::Desc)] {
        let args = ["-n", "-S", "1K", "-T", &tmp];
        assert_runs(&args, &numbers(1, hi, order), &numbers(1, hi, Order::Asc));
        assert_eq!(entries(Path::new(&tmp)), 0);
    }
    let files = subdirectory(&dir, "mfiles");
    let (a, b) = (format!("{files}/a.txt"), format!("{files}/b.txt"));
    write(&a, numbers(1, 151, Order::Asc));
    write(&b, number_lines(151, 301, Order::Asc, 0, End::Bare));
    let args = ["-n", "-S", "1K", "-T", &files, &a, &b];
    assert_runs(&args, b"", &numbers(1, 301, Order::Asc));
    assert_eq!(entries(Path::new(&files)), 2);
}

#[test]
fn tournament_deduplication_keeps_first_occurrence_and_repeated_stdin_reads_once() {
    let dir = dir();
    let line = |key: usize, i: usize| format!("common-prefix-{key}:{i}\n");
    let input: String = (0..40_000).map(|i| line(9 - i % 10, i)).collect();
    let want: String = (0..10).map(|i| line(i, 9 - i)).collect();
    for how in [&["--parallel=4"][..], &["-S8K", "--batch-size=3"]] {
        let args = [how, &["-u", "-t:", "-k1,1"]].concat();
        assert_runs(&args, input.as_bytes(), want.as_bytes());
    }
    let stdin = number_lines(1, 10_001, Order::Asc, 6, End::Final);
    assert_runs(&["-m", "-", "-"], &stdin, &stdin);
    let extra = join(&dir, "extra.txt");
    write(&extra, "000000\n999999\n");
    let want = [b"000000\n", &stdin[..], b"999999\n"].concat();
    assert_runs(&["-m", "-", &extra, "-"], &stdin, &want);
    assert_runs(&["-m", "--batch-size=2", "-", &extra, "-"], &stdin, &want);
}

#[test]
fn signal_exit_codes_interruption_deferred_temp_removal_and_target_preservation() {
    let dir = dir();
    let tmp = subdirectory(&dir, "tmp");
    let input = join(&dir, "in.txt");
    write(&input, "c\nb\na\n");
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        sys::inject(signal);
        let exit = execute(&words(&["-T", &tmp, &input]));
        assert_eq!(exit, (128 + signal as u8, Some(signal)));
    }
    sys::inject(0);
    let interrupted = |result: Res<()>| match result {
        Err(Fault::Interrupted(signal)) => signal,
        other => panic!("{other:?}"),
    };
    let mut o = options(&["-S", "64K", "-T", &tmp, "--batch-size", "2"]);
    let mut temps = Temps::new(&o);
    for run in [b"a\nb\n", b"c\nd\n", b"e\nf\n"] {
        let (path, mut sink) = temps.create().unwrap();
        sink.write(run).unwrap();
        sink.finish().unwrap();
        o.files.push(path);
    }
    assert_eq!(entries(Path::new(&tmp)), 3);
    sys::inject(libc::SIGTERM);
    let merged = merge_files(&o, &mut temps, &mut Sink::stdout());
    assert_eq!(interrupted(merged), libc::SIGTERM);
    drop(temps);
    assert_eq!(entries(Path::new(&tmp)), 0);

    sys::inject(libc::SIGHUP);
    let o = options(&["-S", "64K", "-T", &tmp, &input]);
    let sorted = sort_stream(&o, Limits::new(&o, 1), &mut Sink::stdout());
    assert_eq!(interrupted(sorted), libc::SIGHUP);
    assert_eq!(entries(Path::new(&tmp)), 0);

    let (staged, target) = (join(&dir, "staged.tmp"), join(&dir, "target.txt"));
    write(&staged, "a\nb\n");
    write(&target, "orig\n");
    let ino = inode(&target);
    sys::inject(libc::SIGINT);
    let copied = copy_in_place(Path::new(&staged), Path::new(&target));
    assert_eq!(interrupted(copied), libc::SIGINT);
    assert_eq!((inode(&target), read(&target)), (ino, b"orig\n".to_vec()));
}

#[test]
fn external_merge_loser_tree_and_readers_handle_dead_heads_and_0xff() {
    let reader = |line: &[u8]| Reader {
        buf: line.to_vec(),
        hi: line.len(),
        ..Reader::default()
    };
    let o = options(&[]);
    let r = options(&["-r"]);
    let two = [reader(b""), reader(b"\0")];
    for o in [&o, &r] {
        // An exhausted input loses even against the largest word.
        let heads = [None, Some(u64::MAX)];
        assert!(!beats(0, 1, &heads, &two, o));
        assert!(beats(1, 0, &heads, &two, o));
    }
    let same = [reader(b"x"), reader(b"x")];
    assert!(beats(0, 1, &[Some(7); 2], &same, &o));
    assert!(!beats(1, 0, &[Some(7); 2], &same, &o));
    // Equal words of an empty record and a NUL: the records decide.
    for (a, b, o, want) in [(0, 1, &o, true), (1, 0, &o, false), (0, 1, &r, false)] {
        assert_eq!(beats(a, b, &[Some(0); 2], &two, o), want);
    }

    let dir = dir();
    let ff = [0xff; 8];
    let inputs = [
        [b"\n", &ff[..], b"\n"].concat(),
        [b"mid\n", &ff[..], b"\n"].concat(),
    ];
    let paths = ["a", "b"].map(|name| join(&dir, name));
    paths
        .iter()
        .zip(&inputs)
        .for_each(|(path, data)| write(path, data));
    let want = [b"\nmid\n", &ff[..], b"\n"].concat();
    assert_eq!(want.len(), 14);
    assert_runs(&["-m", "-u", &paths[0], &paths[1]], b"", &want);
}

#[test]
fn mapped_passthrough_handles_sparse_and_oversized_z_records_and_declines_before_touching_output() {
    let dir = dir();
    let (input, output) = (join(&dir, "input"), join(&dir, "output"));
    let o = options(&["-z", "-o", &output, &input]);
    let limits = Limits {
        work: 1024,
        per_line: 32,
        workers: 1,
    };
    // Smaller files are never mapped, so the records are long.
    let payload = "middle\n".repeat(MAP_MIN as usize / 7 + 1);
    write(&input, format!("z\0{payload}\0a"));
    assert!(sort_mapped(&o, limits).unwrap());
    let want = format!("a\0{payload}\0z\0").into_bytes();
    assert!(read(&output) == want);
    write(&input, "x\0".repeat((PAR_MIN + 1).max(MAP_MIN as usize)));
    assert!(!sort_mapped(&o, limits).unwrap());
    assert!(read(&output) == want);

    let mut body = vec![];
    while body.len() < MAP_MIN as usize + 16 {
        body.extend(b"line-inside-nul-record\n0123456789abcdef\n");
    }
    let (input, out) = (join(&dir, "rec.bin"), join(&dir, "out.bin"));
    write(&input, &body);
    assert_runs(&["-z", "-S1K", "-o", &out, &input], b"", b"");
    body.push(0);
    assert!(read(&out) == body);
    write(&input, &body);
    let out2 = join(&dir, "out2.bin");
    assert_runs(&["-z", "-S1K", "-o", &out2, &input], b"", b"");
    assert!(read(&out2) == body);
    body.push(b'a');
    write(&input, &body);
    write(&out, "untouched\n");
    let o = options(&["-z", "-S1K", "-o", &out, &input]);
    assert!(!sort_mapped(&o, Limits::new(&o, 8)).unwrap());
    assert_eq!(read(&out), b"untouched\n");
    let tmp = dir.path().to_str().unwrap();
    assert_runs(&["-z", "-S1K", "-T", tmp, "-o", &out, &input], b"", b"");
    let want = [b"a\0", &body[..body.len() - 1]].concat();
    assert!(read(&out) == want);
}

fn is_input(sorted: Sorted) -> bool {
    matches!(sorted, Sorted::Input)
}

/// The number of workers of a reversed result.
fn reversed_by(sorted: Sorted) -> Option<usize> {
    match sorted {
        Sorted::Reversed { workers } => Some(workers),
        _ => None,
    }
}

fn is_indexed(sorted: Sorted) -> bool {
    matches!(sorted, Sorted::Indexed(_))
}

/// Cuts of four workers through rows of 40 bytes; returns the first cut's row.
#[track_caller]
fn first_cut(cuts: &[usize]) -> usize {
    assert!(cuts[1].is_multiple_of(40) && 0 < cuts[1] && cuts[1] < cuts[2] && cuts[2] < cuts[3]);
    cuts[1] / 40
}

#[test]
fn presorted_and_reversed_fast_paths_cover_1t_parallel_boundary_inversions_and_large_reverse_emit()
{
    let dir = dir();
    let file = join(&dir, "rows");
    let (left, right) = ("000000000\n".repeat(16_384), "zzzzzzzzz\n".repeat(16_383));
    let want = format!("{left}aaaaaaaa1\naaaaaaaa2\n{right}");
    write(&file, format!("{left}aaaaaaaa2\naaaaaaaa1\n{right}"));
    assert_runs(&["--parallel=2", &file], b"", want.as_bytes());
    write(&file, &want);
    assert_runs(&["--parallel=2", &file], b"", want.as_bytes());
    let unique = b"000000000\naaaaaaaa1\naaaaaaaa2\nzzzzzzzzz\n";
    assert_runs(&["--parallel=2", "-u", &file], b"", unique);

    let (plain, reverse, uniq) = (options(&[]), options(&["-r"]), options(&["-u"]));
    let up = "00000001\n00000002\n00000003\n00000004";
    let down = "00000004\n00000003\n00000002\n00000001";
    let small = |data: &str, o: &Options| sorted_with(data.as_bytes(), o, 1);
    for (data, o, ordered) in [
        (up, &plain, true),
        (up, &uniq, true),
        (down, &plain, false),
        (down, &uniq, false),
        (up, &reverse, false),
        (down, &reverse, true),
    ] {
        let sorted = small(data, o);
        assert!(if ordered {
            is_input(sorted)
        } else {
            reversed_by(sorted).is_some()
        });
        let want = if o.global.reverse { down } else { up };
        assert_eq!(
            sorted_bytes(data.as_bytes(), o),
            format!("{want}\n").as_bytes()
        );
    }
    assert!(!is_input(small("a\na\nb\n", &uniq)));
    assert!(reversed_by(small("b\na\na\n", &uniq)).is_none());

    let suffix = "_0123456789abcdef0123456789abcde";
    let rows = |order, end| key_rows(30_000, "k_", 5, suffix, order, end);
    let (asc, desc) = (rows(Order::Asc, End::Bare), rows(Order::Desc, End::Final));
    let want = rows(Order::Asc, End::Final);
    assert!(asc.len() as u64 >= MAP_MIN);
    assert!(is_input(sorted_with(&asc, &plain, 4)));
    assert_eq!(reversed_by(sorted_with(&desc, &plain, 1)), Some(1));
    assert_eq!(reversed_by(sorted_with(&desc, &plain, 4)), Some(4));
    let [f_asc, f_out, f_in] = ["asc", "out", "in"].map(|name| join(&dir, name));
    write(&f_asc, &asc);
    let parallel = |data: &[u8], want: &[u8]| {
        write(&f_in, data);
        write(&f_out, "sentinel\n");
        assert_runs(&["--parallel=4", "-o", &f_out, &f_in], b"", b"");
        assert!(read(&f_out) == want);
    };
    parallel(&desc, &want);
    assert_runs(&["--parallel=1", "-r", "-o", &f_out, &f_asc], b"", b"");
    assert!(read(&f_out) == desc);
    assert!(sort(&asc, &options(&["-S", "64K"]), 4, 100).is_none());
    assert!(is_input(sorted_with(
        b"only-one-line",
        &options(&["-n"]),
        4
    )));
    assert_runs(&["--parallel=1", "-z"], b"b\0a", b"a\0b\0");
    let ino = inode(&f_asc);
    let link = join(&dir, "asc.link");
    symlink(&f_asc, &link).unwrap();
    for out in [&link, &f_asc] {
        assert_runs(&["--parallel=4", "-o", out, &f_asc], b"", b"");
        assert!(read(&f_asc) == want);
        assert_eq!(inode(&f_asc), ino);
    }

    // Rows around the first cut, swapped or doubled.
    let cut = first_cut(&split(&want, b'\n', 4, 39));
    let (l, r) = ((cut - 1) * 40, cut * 40);
    let swapped = |data: &[u8]| {
        let mut data = data.to_vec();
        let (a, b) = data.split_at_mut(r);
        a[l..].swap_with_slice(&mut b[..40]);
        data
    };
    let doubled = |data: &[u8]| {
        let mut data = data.to_vec();
        data.copy_within(l..r, r);
        data
    };
    for data in [swapped(&want), swapped(&desc)] {
        assert!(is_indexed(sorted_with(&data, &plain, 4)));
    }
    let (asc_twice, desc_twice) = (doubled(&want), doubled(&desc));
    assert!(is_input(sorted_with(&asc_twice, &plain, 4)));
    assert!(reversed_by(sorted_with(&desc_twice, &plain, 4)).is_some());
    for data in [&asc_twice, &desc_twice] {
        assert!(is_indexed(sorted_with(data, &uniq, 4)));
    }
    parallel(&swapped(&want), &want);
    write(&f_in, &asc_twice);
    assert_runs(&["--parallel=4", "-u", "-o", &f_out, &f_in], b"", b"");
    assert!(read(&f_out) == [&want[..r], &want[r + 40..]].concat());

    // A first record that spans several workers' ranges.
    let span = |c: char| {
        let mut data = vec![];
        push_repeated(&mut data, b'm', 600_000);
        data.extend(
            format!("{c}_0123456789abcdef0123456789abcdef01234\n")
                .repeat(1_000)
                .bytes(),
        );
        data
    };
    let mut long = span('z');
    assert_eq!(
        split(&long, b'\n', 4, 600_000)[..4],
        [0, 600_001, 600_001, 600_001]
    );
    assert!(is_input(sorted_with(&long, &plain, 4)));
    long[600_001] = b'a';
    assert!(is_indexed(sorted_with(&long, &plain, 4)));
    let mut long = span('a');
    assert!(reversed_by(sorted_with(&long, &plain, 4)).is_some());
    long[600_001] = b'z';
    assert!(is_indexed(sorted_with(&long, &plain, 4)));

    // Reversed output of several megabytes, with and without the last newline.
    let suffix = "_0123456789abcdef0123456789abcd";
    let want = key_rows(120_000, "r_", 6, suffix, Order::Asc, End::Final);
    let mut data = key_rows(120_000, "r_", 6, suffix, Order::Desc, End::Bare);
    assert_eq!(data.len(), 4_799_999);
    assert_eq!(reversed_by(sorted_with(&data, &plain, 4)), Some(4));
    parallel(&data, &want);
    data.push(b'\n');
    parallel(&data, &want);
    let (mut data, mut want) = (vec![], vec![]);
    push_repeated(&mut data, b'd', 1_200_000);
    data.extend(
        rows(Order::Desc, End::Final)
            .iter()
            .map(|c| if *c == b'k' { b'c' } else { *c }),
    );
    push_repeated(&mut data, b'b', 1_200_000);
    data.resize(data.len() + 1_000_000, b'a');
    assert!(data.len() > 4_194_304);
    assert!(reversed_by(sorted_with(&data, &plain, 4)).is_some());
    push_repeated(&mut want, b'a', 1_000_000);
    push_repeated(&mut want, b'b', 1_200_000);
    want.extend(
        rows(Order::Asc, End::Final)
            .iter()
            .map(|c| if *c == b'k' { b'c' } else { *c }),
    );
    push_repeated(&mut want, b'd', 1_200_000);
    parallel(&data, &want);
    data.push(b'\n');
    parallel(&data, &want);
    let (mut data, mut want) = (vec![], vec![]);
    for (d, w) in b"dcba".iter().zip(b"abcd") {
        push_repeated(&mut data, *d, 1_100_000);
        push_repeated(&mut want, *w, 1_100_000);
    }
    data.pop();
    assert!(reversed_by(sorted_with(&data, &plain, 4)).is_some());
    parallel(&data, &want);
}

#[test]
fn parallel_check_reports_earliest_disorder_line_across_stripes_and_search_finds_first_delimiter() {
    let dir = dir();
    let suffix = "_0123456789abcdef0123456789abcde";
    let data = key_rows(27_000, "k_", 5, suffix, Order::Asc, End::Final);
    assert_eq!(data.len(), 1_080_000);
    let cuts = split(&data, b'\n', 4, 39);
    let cut = first_cut(&cuts);
    /// `-c` with one and with four workers: in order, or a diagnostic with `tag`.
    #[track_caller]
    fn check(path: &str, keys: &[&str], tag: Option<&str>) {
        let results = ["--parallel=1", "--parallel=4"]
            .map(|parallel| run(&[&[parallel, "-c"], keys, &[path]].concat(), b""));
        let (code, _, err) = &results[0];
        assert_eq!(results[0], results[1]);
        match tag {
            Some(tag) => assert!(*code == 1 && err.contains(tag), "{err}"),
            None => assert_eq!((*code, err.as_str()), (0, "")),
        }
    }
    let numeric = ["-t_", "-k2,2n"];
    let ok = join(&dir, "ok");
    write(&ok, &data);
    check(&ok, &[], None);
    check(&ok, &numeric, None);
    let later = cut + 10;
    assert!((later + 2) * 40 <= cuts[2]);
    let at_cut = format!(":{}:", cut + 1);
    let mutated = |spots: [usize; 2], byte: u8, tag: &str, numeric_tag: Option<&str>| {
        let mut bad = data.clone();
        spots.iter().for_each(|at| bad[*at] = byte);
        let path = join(&dir, "bad");
        write(&path, bad);
        check(&path, &[], Some(tag));
        check(&path, &numeric, numeric_tag);
    };
    for at in [
        5_000 * 40 + 6,
        18_000 * 40 + 6,
        (cut - 1) * 40 + 2,
        later * 40 + 2,
    ] {
        assert_ne!(data[at], b'9');
    }
    assert!(data[cut * 40 + 2] == b'0' && data[later * 40 + 2] == b'0');
    mutated(
        [5_000 * 40 + 6, 18_000 * 40 + 6],
        b'9',
        ":5002:",
        Some(":5002:"),
    );
    mutated(
        [(cut - 1) * 40 + 2, later * 40 + 2],
        b'9',
        &at_cut,
        Some(&at_cut),
    );
    mutated([cut * 40 + 2, later * 40 + 2], b' ', &at_cut, None);

    let mut long = vec![b'x'; 5_000_000];
    assert_eq!(find_parallel(&long, 0, 4), 5_000_000);
    for zeros in [&[4_999_999][..], &[2_000_000, 4_500_000], &[123]] {
        zeros.iter().for_each(|at| long[*at] = 0);
        assert_eq!(find_parallel(&long, 0, 4), zeros[0]);
    }
}
