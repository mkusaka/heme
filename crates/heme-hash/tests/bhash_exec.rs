//! `apps/bhash/bhash_tests.blood`, ported test by test: whole runs. Blood runs them in its process
//! with replaced streams; here each one is a process with real ones.
use std::ffi::OsStr;
use std::fs::File;
use std::io::{Seek, Write};
use std::os::unix::ffi::OsStrExt;
use std::process::{Command, Output, Stdio};

/// SHA-256 of `abc` and of nothing.
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const EMPTY_SHA: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const ZERO: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const MAX_CHECK_LINE: usize = 1 << 20;

/// A directory that the program runs in.
struct Dir(tempfile::TempDir);

impl Dir {
    fn new() -> Dir {
        Dir(tempfile::tempdir().unwrap())
    }

    fn path(&self, name: &str) -> String {
        self.0.path().join(name).to_str().unwrap().into()
    }

    /// Writes a file and returns its path.
    fn write(&self, name: &str, d: impl AsRef<[u8]>) -> String {
        std::fs::write(self.path(name), d).unwrap();
        self.path(name)
    }

    fn command<S: AsRef<OsStr>>(&self, args: &[S]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_hhash"));
        c.args(args).current_dir(self.0.path()).stdin(Stdio::null());
        c
    }

    fn exec<S: AsRef<OsStr>>(&self, args: &[S]) -> i32 {
        code(&self.command(args).output().unwrap())
    }

    /// The code with a standard output that nobody reads.
    fn unread<S: AsRef<OsStr>>(&self, args: &[S]) -> i32 {
        let (r, w) = std::io::pipe().unwrap();
        drop(r);
        code(&self.command(args).stdout(w).output().unwrap())
    }

    /// Code, output, errors and how much of the input is left. The input is a file, so that the
    /// offset it shares with this process shows what was read.
    fn feed<S: AsRef<OsStr>>(&self, input: &str, args: &[S]) -> (i32, String, String, u64) {
        let mut f = tempfile::tempfile().unwrap();
        f.write_all(input.as_bytes()).unwrap();
        f.rewind().unwrap();
        let mut c = self.command(args);
        let o = c.stdin(f.try_clone().unwrap()).output().unwrap();
        let left = input.len() as u64 - f.stream_position().unwrap();
        (code(&o), text(&o.stdout), text(&o.stderr), left)
    }
}

fn code(o: &Output) -> i32 {
    o.status.code().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

fn hash_of(alg: &str, body: &str) -> String {
    let (code, out, _, _) = Dir::new().feed(body, &[alg]);
    assert_eq!(code, 0);
    out[..64].into()
}

fn sha_hex(body: &str) -> String {
    hash_of("--sha256", body)
}

fn b3_hex(body: &str) -> String {
    hash_of("--blake3", body)
}

#[test]
fn exec_words_handles_missing_directory_exit_2_c_exit_codes_quiet_epipe_and_enospc() {
    let d = Dir::new();
    let ok = d.write("ok.txt", "abc");
    let (sub, missing) = (d.path("sub"), d.path("nope.txt"));
    std::fs::create_dir(&sub).unwrap();

    assert_eq!(d.exec(&["-h"]), 0);
    assert_eq!(d.exec(&["-V"]), 0);
    assert_eq!(d.exec(&["--bogus"]), 2);
    assert_eq!(d.exec(&["--sha256", &ok]), 0);
    assert_eq!(d.exec(&["-"]), 0);
    assert_eq!(d.exec(&[&missing]), 2);
    assert_eq!(d.exec(&[&sub]), 2);
    assert_eq!(d.exec(&[&ok, &missing]), 2);

    // 0 when all match, 1 for a mismatch, a missing file or a list without a good line, 2 for a
    // list that cannot be read.
    let good = d.write("good.sha", format!("{ABC}  {ok}\n"));
    let bad = d.write("bad.sha", format!("{ZERO}  {ok}\n"));
    let miss_target = d.write("miss.sha", format!("{ABC}  {missing}\n"));
    let dir_target = d.write("dirtarget.sha", format!("{ABC}  {sub}\n"));
    let malformed = d.write("malformed.sha", "not a checksum line\n");
    let empty = d.write("empty.sha", "\n");
    let garbage = d.write("badutf8.sha", b"\xff\xfe\n");
    let sha = |list: &str| d.exec(&["-c", "--sha256", list]);
    assert_eq!(sha(&good), 0);
    assert_eq!(d.exec(&["-cq", "--sha256", &good]), 0);
    for list in [&bad, &miss_target, &dir_target, &malformed, &empty] {
        assert_eq!(sha(list), 1, "{list}");
    }
    assert_eq!(d.exec(&["-c", &missing]), 2);
    assert_eq!(d.exec(&["-c", &sub]), 2);
    assert_eq!(d.exec(&["-c", &garbage]), 1);
    assert_eq!(d.exec(&["-c", "--sha256", &bad, &missing]), 2);

    // A reader that left is no error, but a check keeps its result.
    assert_eq!(d.unread(&["-h"]), 0);
    assert_eq!(d.unread(&["-V"]), 0);
    assert_eq!(d.unread(&["-"]), 0);
    assert_eq!(d.unread(&["-c", "--sha256", &good]), 0);
    assert_eq!(d.unread(&["-c", "--sha256", &bad]), 1);
    // Only Linux has a device that is always full.
    if cfg!(target_os = "linux") {
        for args in [&["-h"][..], &["-V"], &["-"], &["-c", "--sha256", &good]] {
            let full = File::options().write(true).open("/dev/full").unwrap();
            assert_eq!(code(&d.command(args).stdout(full).output().unwrap()), 2);
        }
    }
}

/// The original also looks at the parsed options, which belongs to the tests of the parser.
#[test]
fn c_ignores_comments_verifies_dash_via_stdin_enforces_explicit_alg_on_bsd_tags_and_allows_dev_null()
 {
    let d = Dir::new();
    let f = d.write("abc.txt", "abc");
    let (b3, alpha) = (b3_hex("abc"), sha_hex("alpha"));
    let sha = |list: &str| d.exec(&["-c", "--sha256", list]);

    let row = format!("{ABC}  {f}\n");
    assert_eq!(sha(&d.write("a", format!("# header\n{row}# trailer\n"))), 0);
    assert_eq!(sha(&d.write("b", "# only comment\n")), 1);
    assert_eq!(sha(&d.write("c", format!("  # indented\n{row}"))), 1);
    assert_eq!(sha(&d.write("d", format!("  {row}"))), 0);

    let (sha_row, b3_row) = (
        format!("SHA256 ({f}) = {ABC}\n"),
        format!("BLAKE3 ({f}) = {b3}\n"),
    );
    let mixed = d.write("mixed.tag", format!("{sha_row}{b3_row}"));
    let sha_tag = d.write("sha.tag", sha_row);
    let b3_tag = d.write("b3.tag", b3_row);
    assert_eq!(d.exec(&["-c", &mixed]), 0);
    assert_eq!(sha(&sha_tag), 0);
    assert_eq!(d.exec(&["-c", "-a", "blake3", &b3_tag]), 0);
    assert_eq!(sha(&b3_tag), 1);
    assert_eq!(d.exec(&["-c", "-a", "sha256", &mixed]), 1);
    assert_eq!(d.exec(&["-c", "--blake3", &sha_tag]), 1);
    assert_eq!(d.exec(&["-c", "-a", "blake3", &mixed]), 1);

    assert_eq!(d.exec(&["--sha256", "/dev/null"]), 0);
    assert_eq!(d.exec(&["--sha256", "-c", "/dev/null"]), 1);

    // `-` in a list that is a file reads standard input.
    let good = d.write("stdin.sha", format!("{alpha}  -\n"));
    let bad = d.write("stdin_bad.sha", format!("{ABC}  -\n"));
    assert_eq!(d.feed("alpha", &["--sha256", "-c", &good]).0, 0);
    assert_eq!(d.feed("alpha", &["--sha256", "-c", &bad]).0, 1);
    // In a list from standard input it must not match what is left of it.
    let own = format!("{EMPTY_SHA}  -\n");
    assert_eq!(d.feed(&own, &["--sha256", "-c"]).0, 1);
}

#[test]
fn raw_non_utf8_files_hash_and_verify_without_aliasing_and_streaming_c_handles_chunk_split_crlf_and_long_lines()
 {
    let d = Dir::new();
    if cfg!(target_os = "linux") {
        // Two names that a lossy conversion would make equal.
        let name = |leaf: &[u8]| [d.path("").as_bytes(), leaf].concat();
        let raw = name(b"bad_\xff.bin");
        std::fs::write(OsStr::from_bytes(&raw), "REAL_FF").unwrap();
        let other = name("bad_\u{fffd}.bin".as_bytes());
        std::fs::write(OsStr::from_bytes(&other), "WRONG_FFFD").unwrap();
        let args = [OsStr::new("--sha256"), OsStr::from_bytes(&raw)];
        let o = d.command(&args).output().unwrap();
        let want = sha_hex("REAL_FF");
        assert_eq!(&o.stdout[..64], want.as_bytes());
        assert_ne!(want, sha_hex("WRONG_FFFD"));
        let list = [want.as_bytes(), b"  ", &raw, b"\n"].concat();
        let list = d.write("raw.sha", list);
        assert_eq!(d.exec(&["--sha256", "-c", &list]), 0);
    }

    let sha = |list: &str| d.exec(&["--sha256", "-c", list]);
    let target = d.write("t.txt", "abc");
    let row = format!("{ABC}  {target}\r\n");
    // CR and LF on both sides of a read, with the block size of the original and of this program.
    for chunk in [65_536, 262_144] {
        let comment = "x".repeat(chunk - (row.len() - 1) - 2);
        let list = d.write("split.sha", format!("#{comment}\n{row}"));
        assert_eq!(sha(&list), 0, "{chunk}");
    }
    // A comment may be longer than the limit, a record may not.
    let long = "a".repeat(MAX_CHECK_LINE + 64);
    let rest = format!("{ABC}  {target}\n");
    let list = d.write("big_cmt.sha", format!("#{long}\n{rest}"));
    assert_eq!(sha(&list), 0);
    let list = d.write("big_bad.sha", format!("{long}\n{rest}"));
    assert_eq!(sha(&list), 1);
}

#[test]
fn c_strips_trailing_cr_on_an_unterminated_final_line_and_trailing_cr_only_line() {
    let d = Dir::new();
    let row = format!("{ABC}  {}\r", d.write("abc.txt", "abc"));
    let sha = |body: String| d.exec(&["-c", "--sha256", &d.write("list", body)]);
    assert_eq!(sha(row.clone()), 0);
    assert_eq!(sha(format!("{row}\n\r")), 0);
    assert_eq!(sha("\r".into()), 1);
}

/// The original also looks at the parsed operands. Their labels are in the output here.
#[test]
fn literal_dash_emits_dot_slash_dash_and_round_trips_through_gnu_and_bsd_c_separately_from_stdin() {
    let d = Dir::new();
    d.write("-", "file-body");
    let (body, input) = ("file-body", "stdin-body");
    let (file_sha, stdin_sha) = (sha_hex(body), sha_hex(input));
    let (file_b3, stdin_b3) = (b3_hex(body), b3_hex(input));
    assert_ne!(file_sha, stdin_sha);
    assert_ne!(file_b3, stdin_b3);
    let done = |out: &str, left| (0, out.to_string(), String::new(), left);
    let failed = |out: &str| (1, out.to_string(), String::new(), 10);

    // `-` is standard input; `-- -` and `./-` are the file.
    let got = d.feed(input, &["--sha256", "-", "./-", "--", "-", "./-"]);
    let row = format!("{file_sha}  ./-\n");
    let want = format!("{stdin_sha}  -\n{}", row.repeat(3));
    assert_eq!(got, done(&want, 0));
    std::fs::create_dir(d.path("dir")).unwrap();
    d.write("dir/-", body);
    let got = d.feed(input, &["--sha256", "dir/-"]);
    assert_eq!(got, done(&format!("{file_sha}  dir/-\n"), 10));

    assert_eq!(d.feed(input, &["--sha256", "--", "-"]), done(&row, 10));
    d.write("gnu.sha", &row);
    d.write("gnu_both.sha", format!("{stdin_sha}  -\n{row}"));
    d.write("gnu_wrong.sha", format!("{stdin_sha}  ./-\n"));
    let sha = |input: &str, list: &[&str]| {
        let args = [&["--sha256", "-c"], list].concat();
        d.feed(input, &args)
    };
    assert_eq!(sha(input, &["gnu.sha"]), done("./-: OK\n", 10));
    assert_eq!(sha(input, &["gnu_both.sha"]), done("-: OK\n./-: OK\n", 0));
    assert_eq!(sha(input, &["gnu_wrong.sha"]), failed("./-: FAILED\n"));
    assert_eq!(sha(&row, &[]), done("./-: OK\n", 0));
    let (code, out, err, _) = sha(&format!("{EMPTY_SHA}  -\n"), &[]);
    assert_eq!((code, &*out), (1, ""));
    assert!(err.contains("improperly formatted"), "{err}");

    // The same with `--tag`.
    let tagged = format!("BLAKE3 (./-) = {file_b3}\n");
    assert_eq!(d.feed(input, &["--tag", "--", "-"]), done(&tagged, 10));
    let both = format!("SHA256 (-) = {stdin_sha}\nSHA256 (./-) = {file_sha}\n");
    let got = d.feed(input, &["--tag", "--sha256", "-", "--", "-"]);
    assert_eq!(got, done(&both, 0));
    d.write("bsd.tag", &tagged);
    d.write("bsd_both.tag", &both);
    d.write("bsd_wrong.tag", format!("BLAKE3 (./-) = {stdin_b3}\n"));
    let check = |input: &str, list| d.feed(input, &["-c", list]);
    assert_eq!(check(input, "bsd.tag"), done("./-: OK\n", 10));
    assert_eq!(check(&tagged, "-"), done("./-: OK\n", 0));
    assert_eq!(check(input, "bsd_both.tag"), done("-: OK\n./-: OK\n", 0));
    assert_eq!(check(input, "bsd_wrong.tag"), failed("./-: FAILED\n"));

    // A missing `-` is reported as `./-` too.
    let (code, out, err, _) = Dir::new().feed("", &["--", "-"]);
    assert_eq!((code, &*out), (2, ""));
    assert!(err.starts_with("hhash: ./-: "), "{err}");
}

#[test]
fn c_preserves_exit_1_for_mismatch_and_exit_2_for_unreadable_later_list_under_broken_pipe() {
    let d = Dir::new();
    let file = d.write("ok.txt", "abc");
    let missing = d.path("missing.sha");
    let (ok, bad) = (format!("{ABC}  {file}\n"), format!("{ZERO}  {file}\n"));
    let good_list = d.write("good.sha", &ok);
    let bad_list = d.write("bad.sha", &bad);
    // More than 8192 bytes of verdicts, so that the pipe breaks before the last checks.
    let many = ok.repeat(8192 / (file.len() + 5) + 2);
    let big_good = d.write("big_good.sha", &many);
    let big_tail_bad = d.write("big_tail_bad.sha", many + &bad);
    let sha = |lists: &[&str]| d.unread(&[&["-c", "--sha256"], lists].concat());
    assert_eq!(sha(&[&good_list]), 0);
    assert_eq!(sha(&[&bad_list]), 1);
    assert_eq!(d.unread(&["-cq", "--sha256", &bad_list]), 1);
    assert_eq!(sha(&[&good_list, &missing]), 2);
    assert_eq!(sha(&[&bad_list, &missing]), 2);
    assert_eq!(sha(&[&big_good]), 0);
    assert_eq!(sha(&[&big_tail_bad]), 1);
    assert_eq!(sha(&[&big_good, &bad_list]), 1);
    assert_eq!(sha(&[&big_good, &missing]), 2);
    assert_eq!(sha(&[&big_good, &bad_list, &missing]), 2);
}

#[test]
fn parallel_multi_file_hash_and_check_match_serial_across_batch_boundaries() {
    let d = Dir::new();
    let mut names = vec!["--sha256".to_string()];
    let (mut list, mut rows, mut verdicts) = (
        "# header comment\n\n".to_string(),
        String::new(),
        String::new(),
    );
    for i in 0..48 {
        let (name, body) = (format!("f{i}.txt"), format!("body-{i}"));
        let hash = sha_hex(&body);
        if i != 17 {
            d.write(&name, &body);
            rows += &format!("{hash}  {name}\n");
        }
        let listed = if i == 23 { ZERO } else { &hash };
        list += &format!("{listed}  {name}\n");
        verdicts += &format!(
            "{name}: {}\n",
            match i {
                17 => "FAILED open or read",
                23 => "FAILED",
                _ => "OK",
            }
        );
        names.push(name);
    }
    d.write("list.sha", list);
    let run = |args: &[&str], threads: &str| {
        let mut c = d.command(args);
        let o = c.env("RAYON_NUM_THREADS", threads).output().unwrap();
        (code(&o), text(&o.stdout))
    };
    let names: Vec<&str> = names.iter().map(|s| &**s).collect();
    for threads in ["1", "4"] {
        assert_eq!(run(&names, threads), (2, rows.clone()), "{threads}");
        let check = run(&["--sha256", "-c", "list.sha"], threads);
        assert_eq!(check, (1, verdicts.clone()), "{threads}");
    }
}

/// Writes each of `bodies` to the FIFO, one reader after the other.
fn write_fifo(path: &str, bodies: &[&str]) -> std::process::Child {
    let body = |b: &&str| format!("printf '{b}' > \"$0\"");
    let script = bodies.iter().map(body).collect::<Vec<_>>();
    Command::new("/bin/sh")
        .args(["-c", &script.join("; sleep 0.1; "), path])
        .spawn()
        .unwrap()
}

#[test]
fn bounded_parallel_barrier_reads_a_fifo_in_its_place_between_parallel_files() {
    let d = Dir::new();
    let fifo = d.path("p.fifo");
    let made = Command::new("mkfifo").arg(&fifo).status().unwrap();
    assert!(made.success());
    let (first, second) = ("first-payload", "second-payload");
    let (h1, h2) = (sha_hex(first), sha_hex(second));
    let row = |name: &str, hash: &str| format!("{hash}  {name}\n");
    let regular = |range: std::ops::Range<usize>| -> Vec<(String, String)> {
        let file = |i| {
            let (name, body) = (format!("r{i}.txt"), format!("v{i}"));
            d.write(&name, &body);
            (name, sha_hex(&body))
        };
        range.map(file).collect()
    };
    let pipe = |hash: &str| ("p.fifo".to_string(), hash.to_string());
    let run = |args: &[&str]| {
        let args = [&["--sha256"], args].concat();
        let o = d.command(&args).output().unwrap();
        assert_eq!(code(&o), 0, "{}", text(&o.stderr));
        text(&o.stdout)
    };
    let hash_all = |files: &[(String, String)], bodies: &[&str]| {
        let mut writer = write_fifo(&fifo, bodies);
        let names: Vec<&str> = files.iter().map(|f| &*f.0).collect();
        let rows: String = files.iter().map(|(n, h)| row(n, h)).collect();
        assert_eq!(run(&names), rows);
        writer.wait().unwrap();
        rows
    };

    // The FIFO is read twice, with 32 regular files between.
    let files = [
        regular(0..1),
        vec![pipe(&h1)],
        regular(2..34),
        vec![pipe(&h2)],
        regular(35..36),
    ]
    .concat();
    let rows = hash_all(&files, &[first, second]);
    d.write("fifo.sha", rows);
    let mut writer = write_fifo(&fifo, &[first, second]);
    assert!(run(&["-c", "fifo.sha"]).contains("p.fifo: OK\n"));
    writer.wait().unwrap();

    // Once, between two groups of 32.
    d.write("reg.txt", "ok");
    std::os::unix::fs::symlink(d.path("reg.txt"), d.path("link_reg")).unwrap();
    let ok = sha_hex("ok");
    let files = [
        regular(2..34),
        vec![pipe(&h1)],
        regular(36..66),
        vec![
            ("reg.txt".into(), ok.clone()),
            ("link_reg".into(), ok.clone()),
        ],
    ]
    .concat();
    hash_all(&files, &[first]);

    // Verdicts keep the order of the list around standard input and an escaped FIFO.
    let mut list: String = regular(2..34).iter().map(|(n, h)| row(n, h)).collect();
    list += &format!("{}  -\n\\{h2}  p.fifo\n", sha_hex("stdin-ok"));
    d.write("mix.sha", list);
    let mut writer = write_fifo(&fifo, &[second]);
    let (code, out, ..) = d.feed("stdin-ok", &["--sha256", "-c", "mix.sha"]);
    writer.wait().unwrap();
    assert_eq!(code, 0);
    assert!(out.contains("r33.txt: OK\n-: OK\np.fifo: OK\n"), "{out}");
}
