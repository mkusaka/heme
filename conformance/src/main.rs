//! Differential conformance runner: compares Heme binaries with Blood's output.
//! See conformance/README.md for usage.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

type Res<T> = Result<T, String>;

#[derive(Deserialize)]
struct Upstream {
    tool: Vec<Tool>,
}
#[derive(Deserialize)]
struct Tool {
    blood: String,
    /// What `<blood> --version` reports.
    version: String,
    binary: String,
    /// Intended wording changes, applied to the output of the Blood binary.
    #[serde(default)]
    rewrites: Vec<(String, String)>,
    #[serde(rename = "crate")]
    krate: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseFile {
    #[serde(default)]
    case: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    stdin: String,
    /// Relative path -> content. A trailing `/` creates an empty directory.
    #[serde(default)]
    files: BTreeMap<String, String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
    /// Interpret `\xNN` and `\\` in args, stdin, and file contents.
    #[serde(default)]
    escape: bool,
    /// Only for output whose order is unspecified.
    #[serde(default)]
    sort_lines: bool,
    /// Also rewrite the tool name and version in stdout. stderr is always rewritten.
    #[serde(default)]
    rename_stdout: bool,
    /// Relative paths whose contents are compared after the run.
    #[serde(default)]
    check_files: Vec<String>,
    /// Why stderr is not compared.
    ignore_stderr: Option<String>,
    /// Why the output is known to differ. Reported as a failure once it matches.
    divergence: Option<String>,
    /// The only system (as in `std::env::consts::OS`) where Blood itself behaves differently.
    divergence_os: Option<String>,
    timeout_ms: Option<u64>,
}

#[derive(Serialize, Deserialize, PartialEq, Clone, Debug)]
#[serde(rename_all = "snake_case")]
enum Data {
    Text(String),
    Hex(String),
    Missing,
}

#[derive(Serialize, Deserialize, PartialEq, Clone, Debug)]
struct Outcome {
    exit: Option<i32>,
    signal: Option<i32>,
    stdout: Data,
    stderr: Data,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    files: BTreeMap<String, Data>,
}

fn data(bytes: Vec<u8>) -> Data {
    match String::from_utf8(bytes) {
        Ok(s) => Data::Text(s),
        Err(e) => Data::Hex(e.as_bytes().iter().map(|b| format!("{b:02x}")).collect()),
    }
}

fn unescape(s: &str, on: bool) -> Res<Vec<u8>> {
    let b = s.as_bytes();
    if !on {
        return Ok(b.to_vec());
    }
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i] != b'\\' {
            out.push(b[i]);
            i += 1;
        } else if b.get(i + 1) == Some(&b'\\') {
            out.push(b'\\');
            i += 2;
        } else if b.get(i + 1) == Some(&b'x') {
            let v = s
                .get(i + 2..i + 4)
                .and_then(|h| u8::from_str_radix(h, 16).ok());
            out.push(v.ok_or_else(|| format!("bad \\x escape in {s:?}"))?);
            i += 4;
        } else {
            return Err(format!("unknown escape in {s:?}"));
        }
    }
    Ok(out)
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-'
}

/// Replaces `from` with `to` at word boundaries. `_` is a boundary, so that shell functions such
/// as `_bfd_complete` are covered.
fn rename(s: Vec<u8>, from: &[u8], to: &[u8]) -> Vec<u8> {
    let (mut out, mut i) = (Vec::with_capacity(s.len()), 0);
    while i < s.len() {
        let end = i + from.len();
        if s[i..].starts_with(from)
            && (i == 0 || !is_word(s[i - 1]))
            && s.get(end).is_none_or(|b| !is_word(*b))
        {
            out.extend_from_slice(to);
            i = end;
        } else {
            out.push(s[i]);
            i += 1;
        }
    }
    out
}

fn replace(s: Vec<u8>, from: &[u8], to: &[u8]) -> Vec<u8> {
    let (mut out, mut i) = (Vec::with_capacity(s.len()), 0);
    while i < s.len() {
        if s[i..].starts_with(from) {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(s[i]);
            i += 1;
        }
    }
    out
}

/// The version in the crate's manifest, or the workspace version it inherits.
fn heme_version(root: &Path, tool: &Tool) -> Res<String> {
    let read = |p: PathBuf| -> Res<toml::Table> {
        let t = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        t.parse().map_err(|e| format!("{}: {e}", p.display()))
    };
    let krate = read(root.join("crates").join(&tool.krate).join("Cargo.toml"))?;
    if let Some(v) = krate["package"]["version"].as_str() {
        return Ok(v.into());
    }
    let top = read(root.join("Cargo.toml"))?;
    top["workspace"]["package"]["version"]
        .as_str()
        .map(Into::into)
        .ok_or("no version".into())
}

fn sort_lines(v: Vec<u8>) -> Vec<u8> {
    let mut lines: Vec<&[u8]> = v.split_inclusive(|b| *b == b'\n').collect();
    lines.sort_unstable();
    lines.concat()
}

fn safe_rel(p: &str) -> Res<&Path> {
    let path = Path::new(p);
    if path
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
    {
        Ok(path)
    } else {
        Err(format!("path must stay inside the case directory: {p}"))
    }
}

/// A binary under test. `oracle` marks the Blood one.
struct Target {
    bin: PathBuf,
    version: String,
    oracle: bool,
}

fn run(target: &Target, tool: &Tool, c: &Case) -> Res<Outcome> {
    let Target {
        bin,
        version,
        oracle,
    } = target;
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let cwd = tmp.path().join("work");
    let home = tmp.path().join("home");
    for d in [&cwd, &home] {
        std::fs::create_dir(d).map_err(|e| e.to_string())?;
    }
    for (name, body) in &c.files {
        let p = cwd.join(safe_rel(name)?);
        let dir = if name.ends_with('/') {
            p.as_path()
        } else {
            p.parent().unwrap()
        };
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        if !name.ends_with('/') {
            std::fs::write(&p, unescape(body, c.escape)?).map_err(|e| e.to_string())?;
        }
    }
    let mut cmd = Command::new(bin);
    for a in &c.args {
        cmd.arg(OsString::from_vec(unescape(a, c.escape)?));
    }
    cmd.current_dir(&cwd)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", &home)
        .env("LC_ALL", "C.UTF-8")
        .env("TZ", "UTC")
        .envs(&c.env)
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("{}: {e}", bin.display()))?;
    let input = unescape(&c.stdin, c.escape)?;
    let mut si = child.stdin.take().unwrap();
    // EPIPE is expected when the child exits without reading stdin.
    let feeder = std::thread::spawn(move || drop(si.write_all(&input)));
    let (mut so, mut se) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let to = std::thread::spawn(move || {
        let mut v = Vec::new();
        so.read_to_end(&mut v).map(|_| v)
    });
    let te = std::thread::spawn(move || {
        let mut v = Vec::new();
        se.read_to_end(&mut v).map(|_| v)
    });
    let limit = Duration::from_millis(c.timeout_ms.unwrap_or(10_000));
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        if start.elapsed() > limit {
            let _ = Command::new("/bin/kill")
                .args(["-9", "--", &format!("-{}", child.id())])
                .status();
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{}: timed out after {limit:?}", bin.display()));
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    let _ = feeder.join();
    let mut stdout = to.join().unwrap().map_err(|e| e.to_string())?;
    let mut stderr = te.join().unwrap().map_err(|e| e.to_string())?;
    let normalize = |s: Vec<u8>| {
        // Some messages start with argv[0], which is the full path here.
        let mut s = replace(
            s,
            bin.as_os_str().as_encoded_bytes(),
            tool.binary.as_bytes(),
        );
        for (from, to) in tool.rewrites.iter().filter(|_| *oracle) {
            s = replace(s, from.as_bytes(), to.as_bytes());
        }
        let s = rename(s, tool.blood.as_bytes(), tool.binary.as_bytes());
        let own = format!("{} {version}", tool.binary);
        rename(
            s,
            own.as_bytes(),
            format!("{} <version>", tool.binary).as_bytes(),
        )
    };
    stderr = normalize(stderr);
    if c.rename_stdout {
        stdout = normalize(stdout);
    }
    if c.sort_lines {
        stdout = sort_lines(stdout);
        stderr = sort_lines(stderr);
    }
    let mut files = BTreeMap::new();
    for f in &c.check_files {
        let d = std::fs::read(cwd.join(safe_rel(f)?)).map_or(Data::Missing, data);
        files.insert(f.clone(), d);
    }
    Ok(Outcome {
        exit: status.code(),
        signal: status.signal(),
        stdout: data(stdout),
        stderr: if c.ignore_stderr.is_some() {
            Data::Missing
        } else {
            data(stderr)
        },
        files,
    })
}

struct Opts {
    record: bool,
    live: bool,
    filter: Option<String>,
    blood_dir: Option<PathBuf>,
    heme_dir: PathBuf,
    tools: Vec<String>,
}

fn parse(root: &Path) -> Res<Opts> {
    let mut o = Opts {
        record: false,
        live: false,
        filter: None,
        blood_dir: std::env::var_os("HEME_BLOOD_BIN").map(PathBuf::from),
        heme_dir: root.join("target/release"),
        tools: vec![],
    };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--record" => o.record = true,
            "--live" => o.live = true,
            "--filter" => o.filter = Some(val()?),
            "--blood-dir" => o.blood_dir = Some(val()?.into()),
            "--heme-dir" => o.heme_dir = val()?.into(),
            s if s.starts_with('-') => return Err(format!("unknown option {s}")),
            s => o.tools.push(s.into()),
        }
    }
    if o.record && o.filter.is_some() {
        return Err("--record rewrites the whole golden file; drop --filter".into());
    }
    if (o.record || o.live) && o.blood_dir.is_none() {
        return Err("--record/--live need --blood-dir or HEME_BLOOD_BIN".into());
    }
    let abs = |p: PathBuf| std::path::absolute(&p).map_err(|e| e.to_string());
    o.heme_dir = abs(o.heme_dir)?;
    o.blood_dir = o.blood_dir.map(abs).transpose()?;
    Ok(o)
}

/// Runs cases in parallel and returns the results in input order.
fn run_all(cases: &[&Case], target: &Target, tool: &Tool) -> Vec<Res<Outcome>> {
    let next = AtomicUsize::new(0);
    let jobs = std::thread::available_parallelism().map_or(2, |n| n.get().div_ceil(2));
    let mut all: Vec<(usize, Res<Outcome>)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..jobs)
            .map(|_| {
                s.spawn(|| {
                    let mut v = vec![];
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(c) = cases.get(i) else { return v };
                        v.push((i, run(target, tool, c)));
                    }
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    all.sort_by_key(|x| x.0);
    all.into_iter().map(|x| x.1).collect()
}

fn check(root: &Path, o: &Opts, tool: &Tool) -> Res<bool> {
    let path = root.join(format!("conformance/cases/{}.toml", tool.binary));
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let file: CaseFile = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut names = std::collections::HashSet::new();
    for c in &file.case {
        if !names.insert(&c.name) {
            return Err(format!("duplicate case {}", c.name));
        }
        if [&c.divergence, &c.ignore_stderr]
            .into_iter()
            .flatten()
            .any(|r| r.trim().is_empty())
        {
            return Err(format!("{}: a reason must not be blank", c.name));
        }
    }
    let cases: Vec<&Case> = file
        .case
        .iter()
        .filter(|c| o.filter.as_ref().is_none_or(|f| c.name.contains(f)))
        .collect();
    if cases.is_empty() {
        return Err(format!("{}: no case selected", tool.binary));
    }
    let golden_path = root.join(format!("conformance/golden/{}.json", tool.binary));
    let expected: BTreeMap<String, Outcome> = if o.record || o.live {
        let target = Target {
            bin: o.blood_dir.as_ref().unwrap().join(&tool.blood),
            version: tool.version.clone(),
            oracle: true,
        };
        let mut m = BTreeMap::new();
        for (c, r) in cases.iter().zip(run_all(&cases, &target, tool)) {
            m.insert(
                c.name.clone(),
                r.map_err(|e| format!("oracle {}: {e}", c.name))?,
            );
        }
        m
    } else {
        let t = std::fs::read_to_string(&golden_path)
            .map_err(|e| format!("{}: {e}", golden_path.display()))?;
        serde_json::from_str(&t).map_err(|e| e.to_string())?
    };
    if o.record {
        let t = serde_json::to_string_pretty(&expected).map_err(|e| e.to_string())? + "\n";
        std::fs::write(&golden_path, t).map_err(|e| e.to_string())?;
        println!("{}: recorded {} cases", tool.binary, expected.len());
        return Ok(true);
    }
    let (mut pass, mut fail, mut known) = (0, 0, 0);
    let target = Target {
        bin: o.heme_dir.join(&tool.binary),
        version: heme_version(root, tool)?,
        oracle: false,
    };
    let actual = run_all(&cases, &target, tool);
    for (c, got) in cases.iter().zip(actual) {
        let Some(want) = expected.get(&c.name) else {
            fail += 1;
            println!("FAIL {}/{}: no golden, run --record", tool.binary, c.name);
            continue;
        };
        // Goldens come from macOS, so only a live comparison elsewhere is free of such a difference.
        let elsewhere = c
            .divergence_os
            .as_deref()
            .is_some_and(|os| os != std::env::consts::OS);
        let divergence = c.divergence.as_ref().filter(|_| !(o.live && elsewhere));
        let same = got.as_ref().is_ok_and(|g| g == want);
        match (divergence, same) {
            (None, true) => pass += 1,
            (Some(why), false) => {
                known += 1;
                println!("KNOWN {}/{}: {why}", tool.binary, c.name);
            }
            (Some(_), true) => {
                fail += 1;
                println!(
                    "FAIL {}/{}: stale divergence, now matches",
                    tool.binary, c.name
                );
            }
            (None, false) => {
                fail += 1;
                println!(
                    "FAIL {}/{}\n  want {want:?}\n  got  {got:?}",
                    tool.binary, c.name
                );
            }
        }
    }
    println!(
        "{}: {pass} passed, {fail} failed, {known} known divergences",
        tool.binary
    );
    Ok(fail == 0)
}

fn real_main() -> Res<bool> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let o = parse(root)?;
    let t = std::fs::read_to_string(root.join("conformance/upstream.toml"))
        .map_err(|e| e.to_string())?;
    let up: Upstream = toml::from_str(&t).map_err(|e| e.to_string())?;
    if let Some(bad) = o
        .tools
        .iter()
        .find(|n| !up.tool.iter().any(|t| t.binary == **n))
    {
        return Err(format!("unknown tool {bad}"));
    }
    let mut ok = true;
    for tool in up
        .tool
        .iter()
        .filter(|t| o.tools.is_empty() || o.tools.contains(&t.binary))
    {
        match check(root, &o, tool) {
            Ok(r) => ok &= r,
            Err(e) => {
                ok = false;
                println!("ERROR {}: {e}", tool.binary);
            }
        }
    }
    Ok(ok)
}

fn main() -> ExitCode {
    match real_main() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("heme-conformance: {e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renames_only_whole_words() {
        let got = rename(b"bfd: bfdx a-bfd (bfd)".to_vec(), b"bfd", b"hfd");
        assert_eq!(got, b"hfd: bfdx a-bfd (hfd)");
        assert_eq!(
            rename(b"_bfd_complete".to_vec(), b"bfd", b"hfd"),
            b"_hfd_complete"
        );
    }

    #[test]
    fn unescapes_raw_bytes() {
        assert_eq!(unescape(r"a\xff\\x", true).unwrap(), b"a\xff\\x");
        assert_eq!(unescape(r"a\xff", false).unwrap(), br"a\xff");
        assert!(unescape(r"\xz", true).is_err());
    }

    #[test]
    fn rejects_escaping_paths() {
        assert!(safe_rel("../x").is_err() && safe_rel("/x").is_err() && safe_rel("a/b").is_ok());
    }
}
