use super::*;
use std::net::Shutdown;
use std::os::unix::process::ExitStatusExt;

#[test]
fn control_reply_requires_one_complete_frame() -> Result<()> {
    let read = |bytes: &[u8], limit: usize| -> Result<Vec<u8>> {
        let (mut sender, mut receiver) = UnixStream::pair()?;
        sender.write_all(bytes)?;
        sender.shutdown(Shutdown::Write)?;
        read_reply(&mut receiver, Instant::now() + REPLY_DEADLINE, limit)
    };
    assert_eq!(read(b"{}\n", 3)?, b"{}\n");
    assert!(
        read(b"{}\n", 2)
            .unwrap_err()
            .to_string()
            .contains("oversized")
    );
    for bytes in [b"{}\n{}\n".as_slice(), b"{}\nx", b"{}"] {
        assert!(
            read(bytes, 32)
                .unwrap_err()
                .to_string()
                .contains("one newline-framed")
        );
    }
    assert!(read(b"", 32).unwrap_err().to_string().contains("missing"));
    Ok(())
}

#[test]
fn control_reply_does_not_extend_an_expired_deadline() -> Result<()> {
    let (mut sender, mut receiver) = UnixStream::pair()?;
    sender.write_all(b"{}\n")?;
    let error = read_reply(&mut receiver, Instant::now(), MAX_REPLY).unwrap_err();
    assert!(error.to_string().contains("total deadline"));
    Ok(())
}

fn png(path: &Path, rgba: bool, value: u8) -> Result<()> {
    let mut encoder = png::Encoder::new(File::create(path)?, 1, 1);
    encoder.set_color(if rgba {
        png::ColorType::Rgba
    } else {
        png::ColorType::Grayscale
    });
    let mut writer = encoder.write_header()?;
    if rgba {
        writer.write_image_data(&[value, value, value, 255])?;
    } else {
        writer.write_image_data(&[value])?;
    }
    writer.finish()?;
    Ok(())
}

#[test]
fn pixels_compare_across_encodings() -> Result<()> {
    let scratch = Scratch::new()?;
    let a = scratch.0.join("a.png");
    let b = scratch.0.join("b.png");
    png(&a, true, 37)?;
    png(&b, false, 37)?;
    assert_ne!(fs::read(&a)?, fs::read(&b)?);
    assert!(read_pixels(&a)? == read_pixels(&b)?);
    png(&b, false, 38)?;
    assert!(read_pixels(&a)? != read_pixels(&b)?);
    fs::write(&b, b"not a png")?;
    assert!(read_pixels(&b).is_err());
    Ok(())
}

#[test]
fn bench_only_normalizes_known_timing_fields() -> Result<()> {
    let mut a = json!({"schema":"switchblade.bench.v1", "metrics": {}, "channel":"local"});
    for &key in TIMINGS {
        a["metrics"][key] = json!(100);
    }
    let mut b = a.clone();
    b["metrics"]["calc_ns"] = json!(20);
    let parse = |v: &Value| normalize_bench(&serde_json::to_vec(v)?);
    assert_eq!(parse(&a)?, parse(&b)?);
    b["metrics"]["root_encode_ns"] = json!(0);
    assert_ne!(parse(&a)?, parse(&b)?);
    b["metrics"]["root_encode_ns"] = json!(100);
    b["channel"] = json!("release");
    assert_ne!(parse(&a)?, parse(&b)?);
    b["metrics"].as_object_mut().unwrap().remove("calc_ns");
    assert!(parse(&b).is_err());
    Ok(())
}

#[test]
fn render_only_normalizes_metal_durations() -> Result<()> {
    let a = b"wrote frame\n  Metal submit: n=9 min=17 us p50=18 us p99=19 us max=20 us\n";
    let b = b"wrote frame\n  Metal submit: n=9 min=1 us p50=2 us p99=3 us max=4 us\n";
    let wrong_count = b"wrote frame\n  Metal submit: n=8 min=1 us p50=2 us p99=3 us max=4 us\n";
    assert_eq!(normalize_render(a)?, normalize_render(b)?);
    assert_ne!(normalize_render(a)?, normalize_render(wrong_count)?);
    assert!(normalize_render(b"wrote frame\n  Metal submit: invalid\n").is_err());
    Ok(())
}

#[test]
fn catalog_stderr_only_normalizes_durations_in_matching_cases() {
    let a = b"prefix\nswitchblade: catalog 3 apps, indexed 6 files in 1ms (apps 1ms, files 0ms)\nsuffix\n";
    let b = b"prefix\nswitchblade: catalog 3 apps, indexed 6 files in 9ms (apps 5ms, files 4ms)\nsuffix\n";
    let daemon = |bytes: &[u8]| comparable_stderr("daemon", bytes.to_vec());
    let render = |bytes: &[u8]| comparable_stderr("render-calculator", bytes.to_vec());
    assert_eq!(daemon(a), render(a));
    assert_eq!(daemon(a), daemon(b));
    assert_eq!(comparable_stderr("help", a.to_vec()), a);
    assert_eq!(
        daemon(a),
        b"prefix\nswitchblade: catalog 3 apps, indexed 6 files in <time>ms (apps <time>ms, files <time>ms)\nsuffix\n"
    );
    for other in [
        &b"prefix\nswitchblade: catalog 4 apps, indexed 6 files in 1ms (apps 1ms, files 0ms)\nsuffix\n"[..],
        b"prefix\nswitchblade: catalog 3 apps, indexed 7 files in 1ms (apps 1ms, files 0ms)\nsuffix\n",
        b"prefix\nswitchblade: catalog 3 apps, indexed 6 files in 1ms (apps 1ms, files 0ms)\nchanged\n",
        b"switchblade: catalog 3 apps, indexed 6 files in 1ms (apps 1ms, files 0ms)\nprefix\nsuffix\n",
    ] {
        assert_ne!(daemon(a), daemon(other));
        assert_ne!(render(a), render(other));
    }
    for unchanged in [
        &b"switchblade: catalog 3 apps, indexed 6 files in +1ms (apps 1ms, files 0ms)\n"[..],
        b"switchblade: catalog 3 apps, indexed 6 files in 1ms (apps 1ms, files 0ms) extra\n",
        b"switchblade: catalog 3 apps, indexed 6 files in 1ms (apps 1ms, files 0ms)",
        b"other bytes: \xff\n",
    ] {
        assert_eq!(daemon(unchanged), unchanged);
        assert_eq!(render(unchanged), unchanged);
    }
}

#[test]
fn reports_independent_observation_mismatches() {
    let left = Observation {
        status: ExitStatus::from_raw(0),
        stdout: Stream::Bytes(b"before\n".to_vec()),
        stderr: b"same".to_vec(),
        replies: vec![("status", b"yes\n".to_vec())],
        files: BTreeMap::from([(PathBuf::from("notes"), Artifact::Bytes(b"old".to_vec()))]),
    };
    let right = Observation {
        status: ExitStatus::from_raw(2 << 8),
        stdout: Stream::Bytes(b"after\n".to_vec()),
        stderr: b"different".to_vec(),
        replies: vec![("status", b"no\n".to_vec())],
        files: BTreeMap::from([(PathBuf::from("notes"), Artifact::Bytes(b"new".to_vec()))]),
    };
    let issues = differences(&left, &right);
    assert_eq!(issues.len(), 5);
    for (line, prefix) in issues
        .iter()
        .zip(["exit", "stdout", "stderr", "socket/status", "notes"])
    {
        assert!(line.starts_with(prefix), "{line}");
    }
}

#[test]
fn compares_socket_reply_sequence_even_when_payloads_are_equal() {
    let observation = |names: &[&'static str]| Observation {
        status: ExitStatus::from_raw(0),
        stdout: Stream::Bytes(Vec::new()),
        stderr: Vec::new(),
        replies: names.iter().map(|&name| (name, b"{}\n".to_vec())).collect(),
        files: BTreeMap::new(),
    };
    let left = observation(&["mode", "inspect"]);
    assert_eq!(
        differences(&left, &observation(&["mode"])),
        ["socket: 2 replies on left, 1 on right"]
    );
    assert_eq!(
        differences(&left, &observation(&["inspect", "mode"])),
        [
            "socket: reply 1 is mode vs inspect",
            "socket: reply 2 is inspect vs mode"
        ]
    );
}
