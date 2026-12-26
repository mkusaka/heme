//! Views that print the scan time, compared with recorded Blood output in `views.golden`.
//! `HEME_BLOOD_BIN=... HDU_RECORD=1` rewrites that file from the Blood binary.
#![cfg(unix)]
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const HEAD: &str = "[1,2,{\"progname\":\"ncdu\"},";
const SNAPSHOT: &str = include_str!("snapshot.json");

fn cases() -> Vec<(Vec<&'static str>, Vec<u8>)> {
    let mut v: Vec<(Vec<&str>, Vec<u8>)> = [
        "",
        "-a",
        "--si",
        "--flat",
        "--flat --sort=name",
        "--flat --sort=count",
        "--flat --top=2",
        "--top=0",
        "--top=1",
        "--tree",
        "--tree --top=4",
        "--tree -d1",
        "--tree --min-bytes=5K",
        "--tree --by-ext -a",
        "--by-ext",
        "--by-ext --flat",
        "--by-ext --min-bytes=1M",
        "-d2",
        "--min-bytes=8K",
        "-t-4K",
        "--json",
        "--json --top=2",
        "--json --tree",
        "--json --by-ext -a",
        "--json -d0",
        "--json --top=0",
        "operands are ignored",
    ]
    .iter()
    .map(|a| (a.split_whitespace().collect(), SNAPSHOT.into()))
    .collect();
    let mut add = |args: &[&'static str], body: &[u8]| {
        v.push((args.to_vec(), [HEAD.as_bytes(), body, b"]\n"].concat()));
    };
    let raw = br#"[{"name":"r@"},{"name":"@@","dsize":4096},{"name":"@","dsize":1},
        {"name":"\ud800\u0041\ud83d\ude00\/\u001b[31m\u009b\u007f\t"}]"#;
    let raw = raw.map(|b| if b == b'@' { 0xff } else { b });
    add(&["--json"], &raw);
    add(&["--flat"], &raw);
    add(&["--tree"], &raw);
    let solo = br#"{"name":"/x.d/solo","asize":5,"dsize":4096}"#;
    add(&[], solo);
    add(&["--by-ext"], solo);
    add(&["--json"], solo);
    add(&["--flat"], br#"[{"name":"/"},{"name":"f","dsize":1}]"#);
    let rounding = br#"[{"name":"r"},{"name":"a","dsize":1048575},{"name":"b","dsize":1023},
        {"name":"c","dsize":10239},{"name":"d","dsize":1125899906842624}]"#;
    add(&["--flat"], rounding);
    add(&["--flat", "--si"], rounding);
    let many: String = (0..60)
        .map(|i| {
            format!(
                ",{{\"name\":\"f{i:02}.x\",\"dsize\":{}}}",
                i * 37 % 50 * 512
            )
        })
        .collect();
    let many = format!("[{{\"name\":\"r\"}}{many}]");
    add(&[], many.as_bytes());
    add(&["--sort=name"], many.as_bytes());
    add(&["--json", "--top=3"], many.as_bytes());
    v
}

/// Replaces the scan time.
fn mask(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = ["scan=", "\"scan_ms\":"]
        .iter()
        .filter_map(|k| rest.find(k).map(|i| i + k.len()))
        .min()
    {
        out += &rest[..i];
        out.push('N');
        rest = rest[i..].trim_start_matches(|c: char| c.is_ascii_digit());
    }
    out + rest
}

fn run(bin: &PathBuf, args: &[&str], input: &[u8]) -> String {
    let mut c = Command::new(bin)
        .args(["-f-", "--no-tui"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(input).unwrap();
    let o = c.wait_with_output().unwrap();
    assert!(
        o.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    format!(
        "#### {args:?} exit {:?}\n{}",
        o.status.code(),
        mask(std::str::from_utf8(&o.stdout).unwrap())
    )
}

#[test]
fn views_match_the_recording() {
    let cases = cases();
    let all =
        |bin: PathBuf| -> Vec<String> { cases.iter().map(|(a, i)| run(&bin, a, i)).collect() };
    if std::env::var_os("HDU_RECORD").is_some() {
        let dir = std::env::var_os("HEME_BLOOD_BIN").expect("HEME_BLOOD_BIN");
        let text = all(PathBuf::from(dir).join("bdu"))
            .concat()
            .replace("bdu: ", "hdu: ");
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/views.golden");
        std::fs::write(path, text).unwrap();
        return;
    }
    let golden = include_str!("views.golden");
    let want: Vec<&str> = golden.split_inclusive('\n').collect();
    let got = all(env!("CARGO_BIN_EXE_hdu").into()).concat();
    let got: Vec<&str> = got.split_inclusive('\n').collect();
    for (i, (w, g)) in want.iter().zip(&got).enumerate() {
        assert_eq!(w, g, "line {} of views.golden", i + 1);
    }
    assert_eq!(want.len(), got.len());
}
