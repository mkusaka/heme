use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, DirBuilder, File};
use std::io::{BufReader, Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, ExitStatus, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(test)]
mod tests;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const DEADLINE: Duration = Duration::from_secs(120);
const MAX_REPLY: usize = 8 * 1024 * 1024;
const REPLY_DEADLINE: Duration = Duration::from_secs(5);
const TIMINGS: &[&str] = &[
    "summon_p50_us",
    "root_14q_sum_us",
    "root_empty_us",
    "root_run_us",
    "root_safr_us",
    "root_smac_us",
    "calc_ns",
    "convert_ns",
    "emoji_ns",
    "root_encode_ns",
    "arrow_step_ns",
    "hl_encode_ns",
    "present_100x_us",
];

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Result<Self> {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let path = PathBuf::from(format!("/tmp/b2rc-{}-{stamp:x}", std::process::id()));
        DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("cleanup {}: {error}", self.0.display());
        }
    }
}

// Kill/reap only the child we started, including on a socket or decode error.
struct Running(Child);
impl Running {
    fn wait(&mut self) -> Result<ExitStatus> {
        let until = Instant::now() + DEADLINE;
        loop {
            if let Some(status) = self.0.try_wait()? {
                return Ok(status);
            }
            require(Instant::now() < until, "process timed out")?;
            sleep(Duration::from_millis(15));
        }
    }
}
impl Drop for Running {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn require(predicate: bool, message: impl Into<String>) -> Result<()> {
    if predicate {
        Ok(())
    } else {
        Err(message.into().into())
    }
}

#[derive(Debug, PartialEq)]
enum Stream {
    Bytes(Vec<u8>),
    Json(Value),
    Daemon { ready: Value, rest: Vec<u8> },
}
#[derive(PartialEq)]
enum Artifact {
    Directory,
    Bytes(Vec<u8>),
    Pixels {
        width: u32,
        height: u32,
        rgba16: Vec<u8>,
    },
}
struct Observation {
    status: ExitStatus,
    stdout: Stream,
    stderr: Vec<u8>,
    replies: Vec<(&'static str, Vec<u8>)>,
    files: BTreeMap<PathBuf, Artifact>,
}

#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    args: &'static [&'static str],
    code: u8,
    output: Option<&'static str>,
}
const CASES: &[Case] = &[
    Case {
        name: "help",
        args: &["--help"],
        code: 0,
        output: None,
    },
    Case {
        name: "version",
        args: &["--version"],
        code: 0,
        output: None,
    },
    Case {
        name: "ctl-help",
        args: &["ctl", "--help"],
        code: 0,
        output: None,
    },
    Case {
        name: "unknown-flag",
        args: &["--not-an-option"],
        code: 2,
        output: None,
    },
    Case {
        name: "missing-render-path",
        args: &["--headless-render"],
        code: 2,
        output: None,
    },
    Case {
        name: "motion-all",
        args: &["--motion-trace", "all"],
        code: 0,
        output: None,
    },
    Case {
        name: "motion-invalid",
        args: &["--motion-trace", "not-a-scenario"],
        code: 1,
        output: None,
    },
    Case {
        name: "bench-json",
        args: &["--bench-json"],
        code: 0,
        output: None,
    },
    Case {
        name: "render-calculator",
        args: &[
            "--headless-render",
            "render.png",
            "--headless-query",
            "17 * 3",
            "--headless-ticks",
            "36",
            "--dark",
            "--reduced-motion",
            "--fallbacks",
            "none",
        ],
        code: 0,
        output: Some("render.png"),
    },
    Case {
        name: "daemon",
        args: &["--headless-daemon", "--dark", "--reduced-motion"],
        code: 0,
        output: Some("daemon.png"),
    },
];

fn request(sock: &Path, text: &[u8]) -> Result<Vec<u8>> {
    let mut stream = UnixStream::connect(sock)?;
    stream.set_write_timeout(Some(REPLY_DEADLINE))?;
    stream.write_all(text)?;
    stream.write_all(b"\n")?;
    read_reply(&mut stream, Instant::now() + REPLY_DEADLINE, MAX_REPLY)
}

fn read_reply(stream: &mut UnixStream, until: Instant, limit: usize) -> Result<Vec<u8>> {
    stream.set_nonblocking(true)?;
    let mut out = Vec::new();
    let mut chunk = [0; 8192];
    loop {
        let left = until
            .checked_duration_since(Instant::now())
            .filter(|left| !left.is_zero())
            .ok_or("control response exceeded its total deadline")?;
        let count = match stream.read(&mut chunk) {
            Ok(count) => count,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                sleep(left.min(Duration::from_millis(2)));
                continue;
            }
            Err(error) => return Err(error.into()),
        };
        if count == 0 {
            break;
        }
        require(count <= limit - out.len(), "oversized control response")?;
        out.extend_from_slice(&chunk[..count]);
    }
    let (last, payload) = out.split_last().ok_or("missing control response")?;
    require(
        *last == b'\n' && !payload.contains(&b'\n'),
        "expected exactly one newline-framed control response",
    )?;
    Ok(out)
}

fn daemon_requests(
    child: &mut Running,
    sock: &Path,
    stdout: &Path,
    root: &Path,
) -> Result<Vec<(&'static str, Vec<u8>)>> {
    let until = Instant::now() + DEADLINE;
    while !fs::read(stdout)?.contains(&b'\n') || !sock.exists() {
        if let Some(status) = child.0.try_wait()? {
            return Err(format!("daemon exited before readiness: {status}").into());
        }
        require(Instant::now() < until, "daemon readiness timed out")?;
        sleep(Duration::from_millis(20));
    }
    let specs = [
        ("status", json!({"op":"status"}), true),
        (
            "search",
            json!({"op":"search","query":"calculator","limit":4}),
            true,
        ),
        ("mode", json!({"op":"mode","mode":"emoji"}), true),
        ("inspect", json!({"op":"inspect"}), true),
        (
            "screenshot",
            json!({"op":"screenshot","path":root.join("daemon.png")}),
            true,
        ),
        ("bad-op", json!({"op":"not_an_operation"}), false),
        ("quit", json!({"op":"quit"}), true),
    ];
    let mut replies = Vec::new();
    for (label, req, ok) in specs {
        let bytes =
            request(sock, &serde_json::to_vec(&req)?).map_err(|e| format!("{label}: {e}"))?;
        let envelope: Value = serde_json::from_slice(&bytes)?;
        require(
            envelope["ok"].as_bool() == Some(ok),
            format!("{label}: unexpected reply: {envelope}"),
        )?;
        replies.push((label, bytes));
    }
    Ok(replies)
}

fn read_pixels(path: &Path) -> Result<Artifact> {
    let mut decoder = png::Decoder::new(BufReader::new(File::open(path)?));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info()?;
    require(
        reader.info().animation_control.is_none(),
        "animated PNG is unsupported",
    )?;
    let mut bytes = vec![
        0;
        reader
            .output_buffer_size()
            .ok_or("PNG buffer size overflow")?
    ];
    let info = reader.next_frame(&mut bytes)?;
    bytes.truncate(info.buffer_size());
    reader.finish()?;
    // Canonicalize channel layout and depth without losing low bits from 16-bit samples.
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return Err("PNG palette was not expanded".into()),
    };
    let depth = match info.bit_depth {
        png::BitDepth::Eight => 1,
        png::BitDepth::Sixteen => 2,
        _ => return Err("PNG bit depth was not expanded".into()),
    };
    let mut rgba16 = Vec::new();
    for pixel in bytes.chunks_exact(channels * depth) {
        let mut samples = [u16::MAX; 4];
        for (i, sample) in pixel.chunks_exact(depth).enumerate() {
            samples[i] = if depth == 1 {
                u16::from(sample[0]) * 257
            } else {
                u16::from_be_bytes([sample[0], sample[1]])
            };
        }
        if channels < 3 {
            samples[3] = samples[1];
            samples[1] = samples[0];
            samples[2] = samples[0];
        }
        for sample in samples {
            rgba16.extend_from_slice(&sample.to_be_bytes());
        }
    }
    Ok(Artifact::Pixels {
        width: info.width,
        height: info.height,
        rgba16,
    })
}

fn collect(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Artifact>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = path.strip_prefix(root)?.to_owned();
        let kind = entry.file_type()?;
        let artifact = if kind.is_file() {
            if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
            {
                read_pixels(&path).map_err(|e| format!("{}: {e}", name.display()))?
            } else {
                Artifact::Bytes(fs::read(&path)?)
            }
        } else if kind.is_dir() {
            collect(root, &path, out)?;
            Artifact::Directory
        } else {
            return Err(format!("unexpected non-file artifact {}", name.display()).into());
        };
        out.insert(name, artifact);
    }
    Ok(())
}

fn normalize_bench(bytes: &[u8]) -> Result<Stream> {
    let mut v: Value = serde_json::from_slice(bytes)?;
    require(
        v["schema"] == "switchblade.bench.v1",
        "unexpected benchmark schema",
    )?;
    let metrics = v["metrics"]
        .as_object_mut()
        .ok_or("missing metrics object")?;
    for &key in TIMINGS {
        let duration = metrics
            .get_mut(key)
            .and_then(|value| value.as_u64())
            .ok_or_else(|| format!("invalid or missing timing metric {key}"))?;
        // A zero from the rendering benchmark can denote an unavailable path;
        // preserve that distinction. The other timers can round down to zero.
        let render = matches!(
            key,
            "root_encode_ns" | "arrow_step_ns" | "hl_encode_ns" | "present_100x_us"
        );
        metrics.insert(
            key.into(),
            if render {
                json!(duration > 0)
            } else {
                Value::Null
            },
        );
    }
    Ok(Stream::Json(v))
}

fn normalize_render(bytes: &[u8]) -> Result<Stream> {
    const PREFIX: &[u8] = b"  Metal submit: ";
    let mut out = Vec::new();
    let mut seen = false;
    for line in bytes.split_inclusive(|&c| c == b'\n') {
        if let Some(body) = line.strip_prefix(PREFIX) {
            require(!seen, "duplicate Metal submit timing line")?;
            seen = true;
            let text = std::str::from_utf8(body)?
                .strip_suffix('\n')
                .ok_or("unterminated Metal timing line")?;
            let mut fields = text.split(' ');
            let count = fields.next().ok_or("missing Metal sample count")?;
            count
                .strip_prefix("n=")
                .ok_or("missing Metal sample count")?
                .parse::<u64>()?;
            for prefix in ["min=", "p50=", "p99=", "max="] {
                fields
                    .next()
                    .and_then(|x| x.strip_prefix(prefix))
                    .ok_or("missing Metal timing")?
                    .parse::<u64>()?;
                require(fields.next() == Some("us"), "invalid Metal timing units")?;
            }
            require(
                fields.next().is_none(),
                "unexpected additional Metal timing fields",
            )?;
            out.extend_from_slice(PREFIX);
            out.extend_from_slice(count.as_bytes());
            out.extend_from_slice(b" min=<time> us p50=<time> us p99=<time> us max=<time> us\n");
        } else {
            out.extend_from_slice(line);
        }
    }
    require(seen, "missing Metal timing line")?;
    Ok(Stream::Bytes(out))
}

fn catalog_timing_line(line: &[u8]) -> Option<String> {
    const PREFIX: &str = "switchblade: catalog ";
    let body = std::str::from_utf8(line).ok()?.strip_prefix(PREFIX)?;
    let (apps, body) = body.split_once(" apps, indexed ")?;
    let (files, body) = body.split_once(" files in ")?;
    let (elapsed, body) = body.split_once("ms (apps ")?;
    let (apps_time, body) = body.split_once("ms, files ")?;
    let files_time = body.strip_suffix("ms)\n")?;
    if ![apps, files, elapsed, apps_time, files_time]
        .iter()
        .all(|field| field.bytes().all(|b| b.is_ascii_digit()) && field.parse::<u64>().is_ok())
    {
        return None;
    }
    Some(format!(
        "{PREFIX}{apps} apps, indexed {files} files in <time>ms (apps <time>ms, files <time>ms)\n"
    ))
}

fn normalize_catalog_stderr(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for line in bytes.split_inclusive(|&c| c == b'\n') {
        if let Some(normalized) = catalog_timing_line(line) {
            out.extend_from_slice(normalized.as_bytes());
        } else {
            out.extend_from_slice(line);
        }
    }
    out
}

fn comparable_stderr(case_name: &str, stderr: Vec<u8>) -> Vec<u8> {
    if matches!(case_name, "render-calculator" | "daemon") {
        normalize_catalog_stderr(&stderr)
    } else {
        stderr
    }
}

fn observe(binary: &Path, case: Case, scratch: &Path) -> Result<Observation> {
    let root = scratch.join("run");
    for dir in ["home", "tmp", "data", "cache", "config", "state"] {
        fs::create_dir_all(root.join(dir))?;
    }
    let sock = root.join("cli.sock");
    let stdout_path = scratch.join("stdout");
    let stderr_path = scratch.join("stderr");
    let mut cmd = Command::new(binary);
    cmd.env_clear()
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .env("TZ", "UTC")
        .env("LC_ALL", "C")
        .env("HOME", root.join("home"))
        .env("CFFIXED_USER_HOME", root.join("home"))
        .env("TMPDIR", root.join("tmp"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("XDG_RUNTIME_DIR", root.join("tmp"))
        .env("SWITCHBLADE_HOME", root.join("state"))
        .env("SWITCHBLADE_CONTROL_SOCK", &sock)
        .current_dir(&root)
        .stdin(Stdio::null())
        .stdout(File::create(&stdout_path)?)
        .stderr(File::create(&stderr_path)?);
    if case.name == "ctl-help" {
        // ctl dispatch precedes CLI option parsing; help ignores trailing flags.
        cmd.args(case.args).arg("--demo");
    } else {
        cmd.args(["--demo", "--synthetic-catalog", "--socket"])
            .arg(&sock)
            .args(case.args);
    }
    let mut child = Running(cmd.spawn()?);
    let daemon = case.name == "daemon";
    let pid = child.0.id();
    let replies = if daemon {
        daemon_requests(&mut child, &sock, &stdout_path, &root)?
    } else {
        Vec::new()
    };
    let status = child.wait()?;
    let stdout = fs::read(stdout_path)?;
    let stderr = fs::read(stderr_path)?;
    require(
        status.code() == Some(i32::from(case.code)),
        format!(
            "expected exit {}, got {status}; stdout={}; stderr={}",
            case.code,
            preview(&stdout),
            preview(&stderr)
        ),
    )?;
    let stdout = if daemon {
        let end = stdout
            .iter()
            .position(|c| *c == b'\n')
            .ok_or("missing readiness line")?;
        let mut ready: Value = serde_json::from_slice(&stdout[..end])?;
        require(
            ready["ready"] == true
                && ready["demo"] == true
                && ready["headless"] == true
                && ready["socket"].as_str() == sock.to_str()
                && ready["pid"] == pid,
            "invalid daemon readiness banner",
        )?;
        ready["pid"] = Value::Null;
        Stream::Daemon {
            ready,
            rest: stdout[end + 1..].to_vec(),
        }
    } else if case.name == "bench-json" {
        normalize_bench(&stdout)?
    } else if case.name == "render-calculator" {
        normalize_render(&stdout)?
    } else {
        Stream::Bytes(stdout)
    };
    let stderr = comparable_stderr(case.name, stderr);
    require(!sock.exists(), "left a control socket behind")?;
    let mut files = BTreeMap::new();
    collect(&root, &root, &mut files)?;
    if let Some(name) = case.output {
        require(
            matches!(files.get(Path::new(name)), Some(Artifact::Pixels { .. })),
            format!("missing expected PNG {name}"),
        )?;
    }
    fs::remove_dir_all(root)?;
    Ok(Observation {
        status,
        stdout,
        stderr,
        replies,
        files,
    })
}

fn preview(bytes: &[u8]) -> String {
    let n = bytes.len().min(400);
    format!(
        "{:?} ({} bytes)",
        String::from_utf8_lossy(&bytes[..n]),
        bytes.len()
    )
}
fn compare_bytes(label: &str, a: &[u8], b: &[u8], issues: &mut Vec<String>) {
    if a != b {
        let offset = a
            .iter()
            .zip(b)
            .position(|(x, y)| x != y)
            .unwrap_or(a.len().min(b.len()));
        let start = offset.saturating_sub(24);
        issues.push(format!(
            "{label}: first difference at byte {offset}: {} vs {}",
            preview(&a[start..]),
            preview(&b[start..])
        ));
    }
}
fn differences(a: &Observation, b: &Observation) -> Vec<String> {
    let mut issues = Vec::new();
    if a.status != b.status {
        issues.push(format!("exit: {} vs {}", a.status, b.status));
    }
    match (&a.stdout, &b.stdout) {
        (Stream::Bytes(x), Stream::Bytes(y)) => compare_bytes("stdout", x, y, &mut issues),
        (x, y) if x != y => issues.push(format!("stdout: {x:?} vs {y:?}")),
        _ => {}
    }
    compare_bytes("stderr", &a.stderr, &b.stderr, &mut issues);
    if a.replies.len() != b.replies.len() {
        issues.push(format!(
            "socket: {} replies on left, {} on right",
            a.replies.len(),
            b.replies.len()
        ));
    }
    for (index, ((left, x), (right, y))) in a.replies.iter().zip(&b.replies).enumerate() {
        if left != right {
            issues.push(format!("socket: reply {} is {left} vs {right}", index + 1));
        } else {
            compare_bytes(&format!("socket/{left}"), x, y, &mut issues);
        }
    }
    for (name, x) in &a.files {
        let label = name.display().to_string();
        match (x, b.files.get(name)) {
            (_, None) => issues.push(format!("{label}: missing on right")),
            (Artifact::Bytes(x), Some(Artifact::Bytes(y))) => {
                compare_bytes(&label, x, y, &mut issues)
            }
            (
                Artifact::Pixels {
                    width: aw,
                    height: ah,
                    rgba16: ap,
                },
                Some(Artifact::Pixels {
                    width: bw,
                    height: bh,
                    rgba16: bp,
                }),
            ) => {
                if aw != bw || ah != bh {
                    issues.push(format!("{label}: dimensions {aw}x{ah} vs {bw}x{bh}"));
                } else if ap != bp {
                    let n = ap
                        .as_chunks::<8>()
                        .0
                        .iter()
                        .zip(bp.as_chunks::<8>().0)
                        .filter(|(x, y)| x != y)
                        .count();
                    issues.push(format!(
                        "{label}: {n}/{} pixels differ",
                        u64::from(*aw) * u64::from(*ah)
                    ));
                }
            }
            (x, Some(y)) if x != y => issues.push(format!("{label}: different artifact types")),
            _ => {}
        }
    }
    for name in b.files.keys() {
        if !a.files.contains_key(name) {
            issues.push(format!("{}: missing on left", name.display()));
        }
    }
    issues
}

fn run() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let lhs = fs::canonicalize(
        args.next()
            .ok_or("usage: blood2rs-compare ORIGINAL CANDIDATE [CASE ...]")?,
    )?;
    let rhs = fs::canonicalize(args.next().ok_or("missing candidate executable")?)?;
    let filter: Vec<_> = args.collect();
    for name in &filter {
        require(
            CASES.iter().any(|case| *name == case.name),
            format!("unknown case {name:?}"),
        )?;
    }
    let mut matched = 0;
    let mut total = 0;
    for &case in CASES {
        if !filter.is_empty() && !filter.iter().any(|name| name == case.name) {
            continue;
        }
        total += 1;
        let scratch = Scratch::new()?;
        match observe(&lhs, case, &scratch.0)
            .and_then(|a| observe(&rhs, case, &scratch.0).map(|b| (a, b)))
        {
            Ok((a, b)) => {
                let issues = differences(&a, &b);
                if issues.is_empty() {
                    matched += 1;
                    println!(
                        "PASS {} ({} filesystem entries, {} socket replies)",
                        case.name,
                        a.files.len(),
                        a.replies.len()
                    );
                } else {
                    for issue in issues {
                        eprintln!("FAIL {}: {issue}", case.name);
                    }
                }
            }
            Err(error) => eprintln!("FAIL {}: {error}", case.name),
        }
    }
    println!("{matched}/{total} cases matched");
    require(matched == total, "comparison failed")
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}
