use crate::support::*;
use heme_jq::input::Source;
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::Path;

/// One word of argv: text and then raw bytes.
fn raw_arg(text: &str, tail: &[u8]) -> OsString {
    OsString::from_vec([text.as_bytes(), tail].concat())
}

fn exec_raw_words(words: &[OsString]) -> (i32, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_hjq"))
        .args(words)
        .current_dir(dir.path())
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let text = |b| String::from_utf8(b).unwrap();
    (
        out.status.code().unwrap(),
        text(out.stdout),
        text(out.stderr),
    )
}

/// The original also parses for Windows, which Heme does not support.
#[test]
fn bjq_single_pass_std_cli_decoding_preserves_raw_ospath_operands_reports_unknown_flags_before_attached_f_raw_and_refuses_non_utf_8_filters_options_windows()
 {
    big(|| {
        // Parse-level raw OsPath checks across -cf<raw>, --, and literal U+FFFD.
        let f_att = raw_arg("-cfq-", b"\xff.jq");
        let fffd_op = raw_arg("in-\u{fffd}.json", b"");
        let dd = raw_arg("--", b"");
        let raw_op = raw_arg("-in-", b"\xfe.json");
        let cfg = parse_raw_args(&[f_att, fffd_op, dd.clone(), raw_op])?;
        assert!(cfg.fmt.compact);
        assert!(cfg.filter_file.unwrap().as_os_str().as_bytes() == b"q-\xff.jq");
        assert!(cfg.files.len() == 2);
        assert!(matches!(&cfg.files[0], Source::File(p) if p == Path::new("in-\u{fffd}.json")));
        assert!(
            matches!(&cfg.files[1], Source::File(p) if p.as_os_str().as_bytes() == b"-in-\xfe.json")
        );

        // Unknown non-ASCII UTF-8 short flag in `-éf<raw_0xff>` reports the unknown flag (`-é`),
        // never falsely reporting an encoding error inside the attached `-f<raw>` path.
        let (code, _, err) = exec_raw_words(&[raw_arg("-éfq-", b"\xff.jq")]);
        assert!(code == 2);
        assert!(err.contains("unknown flag '-é'") && !err.contains("not valid UTF-8"));

        // Non-UTF-8 filter (including behind `--help` and `-V`) and non-UTF-8 flags/bindings fail closed.
        let word = |t| raw_arg(t, b"");
        let bad_filter = raw_arg(".", b"\xff");
        let refused = |words: &[OsString], at: usize| {
            let (code, _, err) = exec_raw_words(words);
            code == 2 && err.contains(&format!("argument {at} is not valid UTF-8"))
        };
        assert!(refused(std::slice::from_ref(&bad_filter), 1));
        assert!(refused(&[word("--help"), bad_filter.clone()], 2));
        assert!(refused(&[word("-V"), bad_filter], 2));
        assert!(refused(
            &[word("--arg"), word("k"), raw_arg("v", b"\x80")],
            3
        ));
        assert!(refused(
            &[
                word("--slurpfile"),
                raw_arg("bad_", b"\xff"),
                word("x.json")
            ],
            2
        ));
        assert!(refused(
            &[
                word("-n"),
                word("."),
                word("--args"),
                raw_arg("bad_", b"\xfe")
            ],
            4
        ));

        // APFS refuses file names that are not UTF-8.
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        let td = tempfile::Builder::new().prefix("bjq-raw-pf").tempdir()?;
        let dir = td.path().display();
        let raw_jq = raw_arg(&format!("{dir}/f-"), b"\xff.jq");
        let raw_sf = raw_arg(&format!("{dir}/s-"), b"\xfe.json");
        let raw_rf = raw_arg(&format!("{dir}/r-"), b"\x80.txt");
        let raw_in = raw_arg(&format!("{dir}/i-"), b"\xfd.json");
        std::fs::write(&raw_jq, "[.v, $s[0], $r]")?;
        std::fs::write(format!("{dir}/f-\u{fffd}.jq"), r#""WRONG_FILTER""#)?;
        std::fs::write(&raw_sf, "77\n")?;
        std::fs::write(format!("{dir}/s-\u{fffd}.json"), "999\n")?;
        std::fs::write(&raw_rf, "RAW_TXT")?;
        std::fs::write(format!("{dir}/r-\u{fffd}.txt"), "FFFD_TXT")?;
        std::fs::write(&raw_in, "{\"v\":11}\n")?;
        std::fs::write(format!("{dir}/i-\u{fffd}.json"), "{\"v\":888}\n")?;

        let cf_arg = raw_arg(&format!("-cf{dir}/f-"), b"\xff.jq");
        let (code, out, _) = exec_raw_words(&[
            cf_arg,
            word("--slurpfile"),
            word("s"),
            raw_sf,
            word("--rawfile"),
            word("r"),
            raw_rf,
            dd,
            raw_in,
        ]);
        assert!(code == 0);
        assert!(out == "[11,77,\"RAW_TXT\"]\n");
        Ok(())
    })
}
