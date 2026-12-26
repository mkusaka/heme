//! Random comparison with the Blood binary. Runs only when `HEME_BLOOD_BIN` is set;
//! `HDU_FUZZ_CASES` changes the number of commands per test.
#![cfg(unix)]
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

fn blood() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("HEME_BLOOD_BIN")?).join("bdu");
    p.exists().then_some(p)
}

fn cases(default: usize) -> usize {
    let n = std::env::var("HDU_FUZZ_CASES").ok();
    n.and_then(|n| n.parse().ok()).unwrap_or(default)
}

/// Replaces the parts of the output that legitimately differ between runs or tools.
fn normalize(out: &[u8], tool: &str) -> String {
    let mut s = String::from_utf8_lossy(out)
        .replace(tool, "TOOL")
        .replace("fast pure-Blood", "fast");
    // Each program reports its own version, in the help title and in exports.
    let version = if tool == "hdu" {
        env!("CARGO_PKG_VERSION")
    } else {
        "0.1.3"
    };
    s = s
        .replace(&format!("TOOL {version}"), "TOOL VERSION")
        .replace(
            &format!("\"progver\":\"{version}\""),
            "\"progver\":\"VERSION\"",
        );
    for (from, end) in [
        ("scan=", "ms"),
        ("\"scan_ms\":", ","),
        ("\"timestamp\":", "}"),
    ] {
        let mut at = 0;
        while let Some(i) = s[at..].find(from) {
            let start = at + i + from.len();
            let len = s[start..].find(end).unwrap_or(0);
            s.replace_range(start..start + len, "N");
            at = start;
        }
    }
    s
}

struct Ran {
    code: Option<i32>,
    out: String,
    err: String,
}

fn run(bin: &Path, tool: &str, dir: &Path, args: &[OsString], input: &[u8]) -> Ran {
    let stdin = dir.parent().unwrap().join("stdin");
    std::fs::write(&stdin, input).unwrap();
    let out = Command::new(bin)
        .args(args)
        .current_dir(dir)
        .env("TZ", "UTC")
        .stdin(Stdio::from(std::fs::File::open(stdin).unwrap()))
        .output()
        .unwrap();
    // The order of per-directory errors depends on thread timing.
    let mut err: Vec<_> = normalize(&out.stderr, tool)
        .lines()
        .map(str::to_owned)
        .collect();
    err.sort();
    Ran {
        code: out.status.code(),
        out: normalize(&out.stdout, tool),
        err: err.join("\n"),
    }
}

fn compare(blood: &Path, dir: &Path, args: &[OsString], input: &[u8]) {
    let want = run(blood, "bdu", dir, args, input);
    let got = run(
        Path::new(env!("CARGO_BIN_EXE_hdu")),
        "hdu",
        dir,
        args,
        input,
    );
    let show = |r: &Ran| format!("exit {:?}\n{}\n--\n{}", r.code, r.out, r.err);
    let (w, g) = (show(&want), show(&got));
    if w != g {
        let at = w.lines().zip(g.lines()).position(|(a, b)| a != b);
        panic!(
            "{args:?}\ninput: {}\nfirst difference at line {at:?}\n== blood\n{w}\n== heme\n{g}",
            String::from_utf8_lossy(input)
        );
    }
}

const NAMES: &[&str] = &[
    "a",
    "b",
    "c.txt",
    "d.RS",
    "e.log.1",
    "mod.rs",
    "x y",
    "日本",
    "né",
    ".hid",
    "f.tar.gz",
    "Z",
    "n\nl",
    "t\tab",
    "q\"uote",
    "back\\slash",
    "esc\u{1b}[31m",
    "c1\u{85}",
    "UPPER.TXT",
    "7.7",
];

/// Builds a random tree and returns its directories and files, relative to `root`.
fn build(r: &mut Rng, root: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut dirs, mut files) = (vec![PathBuf::new()], vec![]);
    for _ in 0..5 + r.below(40) {
        let parent = r.pick(&dirs).clone();
        let rel = parent.join(r.pick(NAMES));
        let path = root.join(&rel);
        if path.symlink_metadata().is_ok() {
            continue;
        }
        match r.below(10) {
            0..=3 => {
                std::fs::create_dir(&path).unwrap();
                dirs.push(rel);
            }
            4 if !files.is_empty() => {
                let from: &PathBuf = r.pick(&files);
                std::fs::hard_link(root.join(from), &path).unwrap();
                files.push(rel);
            }
            5 => {
                let up = "../".repeat(parent.components().count());
                let to = if r.chance(20) || files.is_empty() {
                    PathBuf::from("dangling")
                } else if r.chance(50) {
                    Path::new(&up).join(r.pick(&files))
                } else {
                    // An empty relative path means the root, which makes a cycle.
                    Path::new(&up).join(r.pick(&dirs)).join(".")
                };
                symlink(to, &path).unwrap();
            }
            _ => {
                let size = *r.pick(&[0, 1, 5, 5, 100, 4096, 4097, 9000, 70_000]);
                std::fs::write(&path, vec![b'x'; size]).unwrap();
                files.push(rel);
            }
        }
    }
    if r.chance(15) {
        let tag = root.join(r.pick(&dirs)).join("CACHEDIR.TAG");
        let _ = std::fs::write(tag, "Signature: 8a477f597d28d172789f06886806bc55\n");
    }
    (dirs, files)
}

fn random_args(r: &mut Rng, dirs: &[PathBuf], files: &[PathBuf]) -> Vec<OsString> {
    const FLAGS: &[&str] = &[
        "--json",
        "--by-ext",
        "--flat",
        "--tree",
        "-a",
        "-0",
        "--paths-only",
        "--si",
        "-s",
        "-c",
        "-H",
        "-L",
        "-P",
        "-S",
        "--inodes",
        "--time",
        "-l",
        "-b",
        "-k",
        "-m",
        "-h",
        "-x",
        "--exclude-caches",
        "--exclude-kernfs",
        "--sort=name",
        "--sort=count",
        "--sort=size",
        "--top=1",
        "--top=2",
        "--top=3",
        "--top=5",
        "--top=0",
        "--top=1000",
        "-d0",
        "-d1",
        "-d2",
        "--min-bytes=5",
        "--min-bytes=4.1K",
        "-t-1",
        "-t-9K",
        "-t1",
        "-B1",
        "-B1000",
        "-BK",
        "-E*.rs",
        "-E*.{txt,log*}",
        "-Ea/b",
        "-E/a",
        "-Ea/",
        "-E**/b/**",
        "-E!a",
        "-E[a-c]*",
        "-E?",
        "-o-",
        "-j1",
        "-j3",
        "-r",
    ];
    let mut args: Vec<OsString> = vec![];
    for _ in 0..r.below(5) {
        args.push(r.pick(FLAGS).into());
    }
    args.push("--no-tui".into());
    for _ in 0..*r.pick(&[0, 1, 1, 1, 2, 2, 3]) {
        let mut p = OsString::from("./");
        p.push(match r.below(10) {
            0 => Path::new("missing"),
            1..=2 if !files.is_empty() => r.pick(files),
            _ => r.pick(dirs),
        });
        if r.chance(20) {
            p.push("/");
        }
        args.push(p);
    }
    args
}

#[test]
fn random_trees_and_options_match_blood() {
    let Some(blood) = blood() else { return };
    for seed in 1..=cases(400).div_ceil(10) as u64 {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir(&root).unwrap();
        let (dirs, files) = build(&mut r, &root);
        // One directory that cannot be entered, one that can only be listed.
        let locked = (r.chance(30) && dirs.len() > 2).then(|| root.join(&dirs[dirs.len() - 1]));
        if let Some(d) = &locked {
            let mode = *r.pick(&[0o000, 0o400, 0o100]);
            std::fs::set_permissions(d, PermissionsExt::from_mode(mode)).unwrap();
        }
        for _ in 0..10 {
            let args = random_args(&mut r, &dirs, &files);
            compare(&blood, &root, &args, b"");
        }
        if let Some(d) = &locked {
            std::fs::set_permissions(d, PermissionsExt::from_mode(0o755)).unwrap();
        }
    }
}

/// Appends a random ncdu directory array.
fn json_dir(r: &mut Rng, depth: usize, out: &mut Vec<u8>) {
    out.push(b'[');
    json_entry(r, true, out);
    for _ in 0..r.below(6) {
        out.push(b',');
        if depth < 4 && r.chance(35) {
            json_dir(r, depth + 1, out);
        } else {
            json_entry(r, false, out);
        }
    }
    out.push(b']');
}

fn json_entry(r: &mut Rng, dir: bool, out: &mut Vec<u8>) {
    const RAW: &[&[u8]] = &[
        b"a",
        b"b.txt",
        b"\xff\xfe",
        b"c\\n",
        b"\\u00e9",
        b"\\ud83d\\ude00",
        b"\\ud800",
        b"q\\\"",
        b"mod.rs",
        b"\xe6\x97\xa5.LOG",
        b"z.1",
        b"\\u001b[1m",
        b"\\\\",
        b"caf\xc3",
    ];
    out.extend_from_slice(b"{\"name\":\"");
    out.extend_from_slice(r.pick(RAW));
    out.push(b'"');
    let mut add = |s: String| out.extend_from_slice(s.as_bytes());
    if !dir || r.chance(30) {
        add(format!(
            ",\"dsize\":{}",
            r.pick(&[0u64, 4096, 4096, 8192, 1 << 40, 1 << 50])
        ));
        add(format!(
            ",\"asize\":{}",
            r.pick(&[0u64, 1, 5, 4097, 1 << 41])
        ));
    }
    if r.chance(20) {
        add(format!(
            ",\"mtime\":{}",
            r.pick(&["0", "1700000000", "-5", "99999999999"])
        ));
    }
    if !dir && r.chance(20) {
        add(format!(
            ",\"ino\":{},\"hlnkc\":true,\"nlink\":{}",
            1 + r.below(3),
            r.below(4)
        ));
    }
    if r.chance(5) {
        add(format!(
            ",\"{}\":true",
            r.pick(&["notreg", "symlink", "read_error", "unknown"])
        ));
    }
    if r.chance(8) {
        add(format!(
            ",\"excluded\":\"{}\"",
            r.pick(&[
                "pattern", "otherfs", "kernfs", "frmlink", "cache", "cycle", "zzz"
            ])
        ));
    }
    out.push(b'}');
}

#[test]
fn random_imports_match_blood() {
    let Some(blood) = blood() else { return };
    const VIEWS: &[&str] = &[
        "--json",
        "--flat",
        "--tree",
        "--by-ext",
        "-0",
        "--paths-only",
        "-k",
        "-h",
        "-s",
        "-c",
        "--inodes",
        "-S",
        "-a",
        "--si",
        "--sort=name",
        "--sort=count",
        "--top=3",
        "--top=1",
        "-d1",
        "--min-bytes=5K",
        "-t-5K",
        "-o-",
        "-B7",
    ];
    let mut r = Rng(0x1234_5678_9ABC_DEF1);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("root");
    std::fs::create_dir(&dir).unwrap();
    for i in 0..cases(400) {
        let mut data = b"[1,0,{\"progname\":\"x\"},".to_vec();
        json_dir(&mut r, 0, &mut data);
        data.extend_from_slice(b"]\n");
        if i % 4 == 0 {
            // Damage one place, so that errors and their offsets are compared too.
            let at = r.below(data.len());
            match r.below(4) {
                0 => data.truncate(at),
                1 => drop(data.remove(at)),
                2 => data[at] = *r.pick(b"\"{}[],:\\x0\x01 "),
                _ => data.insert(at, *r.pick(b"\"{}[],:\\x0\x01 ")),
            }
        }
        let mut args: Vec<OsString> = vec!["-f-".into(), "--no-tui".into()];
        for _ in 0..r.below(4) {
            args.push(r.pick(VIEWS).into());
        }
        compare(&blood, &dir, &args, &data);
    }
}

#[test]
fn random_arguments_match_blood() {
    let Some(blood) = blood() else { return };
    const WORDS: &[&[u8]] = &[
        b"-s",
        b"-sh",
        b"-hs",
        b"--top",
        b"--top=2",
        b"-d",
        b"-d1",
        b"-d=1",
        b"--",
        b"--help",
        b"-V",
        b"--version",
        b"--json",
        b"--jso",
        b"--summarise",
        b"-Z",
        b"-sZ",
        b"-VZ",
        b"-Vs",
        b"3",
        b"x",
        b"-1",
        b"--threads",
        b"-j2",
        b"--exclude",
        b"-E=",
        b"--by-ext=1",
        b"-",
        b"--completions",
        b"zsh",
        b"-B",
        b"-BK",
        b"--block-size=",
        b"-t",
        b"-t=5",
        b"--sort",
        b"name",
        b"--dereferenc",
        b"\xff",
        b"-\xff",
        b"--top=\xff",
        b"-o",
        b"-o\xff",
        b"---",
        b"--=",
        b"-kd",
        b"-k=",
        b"--min-bytes",
        b"1.5K",
        b".",
        b"--tree",
        b"--no-tui",
        b"-b",
        "--é".as_bytes(),
        "-é".as_bytes(),
        b"--sepa-dirs",
        b"--one-file-sys",
        b"-e",
        b"-nd",
    ];
    let mut r = Rng(0xDEAD_BEEF_CAFE_F00D);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("root");
    for _ in 0..cases(400) {
        // `-o FILE` creates files, so every command starts from the same directory.
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("f"), "12345").unwrap();
        let n = 1 + r.below(4);
        let args: Vec<OsString> = (0..n)
            .map(|_| OsString::from_vec(r.pick(WORDS).to_vec()))
            .collect();
        // An export file would appear in the second tool's listing.
        if args
            .iter()
            .any(|a| a.as_bytes().starts_with(b"-o") || a == "-")
        {
            continue;
        }
        // After help or the version, Blood rejects raw operands that follow an unknown option.
        // See docs/tools/hdu.md.
        let stops = args.iter().any(|a| {
            let a = a.as_bytes();
            a == b"--help" || a == b"--version" || a == b"zsh" || a.starts_with(b"-V")
        });
        if stops && args.iter().any(|a| a == OsStr::from_bytes(b"\xff")) {
            continue;
        }
        compare(&blood, &dir, &args, b"");
    }
}
