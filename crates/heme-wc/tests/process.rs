//! Behavior that depends on descriptors and file sizes, which the conformance cases cannot express.
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Output, Stdio};

fn hwc(args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_hwc"));
    c.args(args).env("LC_ALL", "C.UTF-8").stdin(Stdio::null());
    c
}

fn text(o: &Output) -> (Option<i32>, String, String) {
    let s = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (o.status.code(), s(&o.stdout), s(&o.stderr))
}

/// Runs `c` with descriptor `fd` open in the wrong direction only.
fn without(mut c: Command, fd: i32) -> Output {
    // SAFETY: the calls are async-signal-safe and touches only the child.
    unsafe {
        c.pre_exec(move || {
            let how = if fd == 0 {
                libc::O_WRONLY
            } else {
                libc::O_RDONLY
            };
            libc::dup2(libc::open(c"/dev/null".as_ptr(), how), fd);
            Ok(())
        });
    }
    c.output().unwrap()
}

#[test]
fn an_unwritable_stdout_is_an_error() {
    let o = without(hwc(&["-c", "Cargo.toml"]), 1);
    assert_eq!(
        text(&o),
        (
            Some(1),
            String::new(),
            "hwc: <stdout>: Bad file descriptor\n".into()
        )
    );
}

#[test]
fn an_unreadable_stdin_prints_a_zero_row() {
    let o = without(hwc(&[]), 0);
    assert_eq!(
        text(&o),
        (
            Some(1),
            "      0       0       0\n".into(),
            "hwc: <stdin>: Bad file descriptor\n".into()
        )
    );
}

#[test]
fn a_reader_that_leaves_is_not_an_error() {
    let mut c = hwc(&["-"; 3])
        .stdout(Stdio::piped())
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(c.stdout.take());
    drop(c.stdin.take());
    assert_eq!(
        text(&c.wait_with_output().unwrap()),
        (Some(0), String::new(), String::new())
    );
}

#[test]
fn the_first_row_is_written_before_later_inputs_are_read() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("f");
    std::fs::write(&f, "a\n").unwrap();
    let mut c = hwc(&["-l", f.to_str().unwrap(), "-"])
        .stdout(Stdio::piped())
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut row = vec![0; 8];
    c.stdout.as_mut().unwrap().read_exact(&mut row).unwrap();
    assert_eq!(row, b"      1 ");
    drop(c.stdin.take());
    assert!(c.wait().unwrap().success());
}

#[test]
fn a_size_only_count_consumes_standard_input() {
    let mut f = tempfile::tempfile().unwrap();
    f.write_all(b"0123456789").unwrap();
    f.seek(SeekFrom::Start(4)).unwrap();
    let o = hwc(&["-c"]).stdin(f.try_clone().unwrap()).output().unwrap();
    assert_eq!(text(&o).1, "6\n");
    assert_eq!(f.stream_position().unwrap(), 10);
}

#[test]
fn a_directory_on_stdin_is_reported() {
    let o = hwc(&["-l"])
        .stdin(File::open(".").unwrap())
        .output()
        .unwrap();
    assert_eq!(
        text(&o),
        (
            Some(1),
            "0\n".into(),
            "hwc: <stdin>: Is a directory\n".into()
        )
    );
}

#[test]
fn seekable_stdin_counts_from_the_current_offset_through_a_long_line() {
    let mut file = tempfile::tempfile().unwrap();
    let len = 9 * 1024 * 1024;
    file.write_all(b"skip me\n").unwrap();
    file.write_all(&vec![b'x'; len]).unwrap();
    file.write_all(b"\ty\n").unwrap();
    file.seek(SeekFrom::Start(8)).unwrap();
    let out = hwc(&["-lwmcL"])
        .stdin(file.try_clone().unwrap())
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let counts: Vec<usize> = text(&out)
        .1
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect();
    assert_eq!(counts, [1, 2, len + 3, len + 3, len + 9]);
    assert_eq!(
        file.stream_position().unwrap(),
        file.metadata().unwrap().len()
    );
}

/// Files above 8 MiB are cut between threads; the same bytes through a pipe are not.
#[test]
fn parallel_and_streamed_counts_agree() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("big");
    let line = "plain words\tand 漢字 é 🙂\u{3000}x \u{a0}\r\n".repeat(7) + "\n";
    let lines = line.repeat(9 * 1024 * 1024 / line.len() + 1).into_bytes();
    let one_line = vec![b'x'; 9 * 1024 * 1024];
    let broken: Vec<u8> = lines
        .iter()
        .enumerate()
        .map(|(i, b)| if i % 4099 == 0 { 0xE3 } else { *b })
        .collect();
    let every = [("C", "-l"), ("C.UTF-8", "-m"), ("C.UTF-8", "-lwmcL")];
    for (data, runs) in [
        (lines, &every[..]),
        (one_line, &every[..1]),
        (broken, &every[1..]),
    ] {
        std::fs::write(&f, &data).unwrap();
        for (locale, flags) in runs {
            let file = hwc(&[flags])
                .arg(&f)
                .env("LC_ALL", locale)
                .output()
                .unwrap();
            let mut c = hwc(&[flags])
                .env("LC_ALL", locale)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            c.stdin.take().unwrap().write_all(&data).unwrap();
            let pipe = c.wait_with_output().unwrap();
            let nums = |o: &Output| -> Vec<u64> {
                let row = text(o).1;
                row.split_whitespace()
                    .filter_map(|w| w.parse().ok())
                    .collect()
            };
            assert_eq!(nums(&file), nums(&pipe), "{locale} {flags}");
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn pseudo_files_and_full_devices() {
    let o = hwc(&["-c", "/proc/self/stat"]).output().unwrap();
    assert!(!text(&o).1.starts_with("0 "), "{o:?}");
    let full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let o = hwc(&["-c", "Cargo.toml"]).stdout(full).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
}
