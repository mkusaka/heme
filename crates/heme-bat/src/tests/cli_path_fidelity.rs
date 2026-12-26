//! `apps/bbat/cli_path_fidelity_tests.blood`.
use super::support::*;
use crate::app::{self, Host};
use crate::cli::{self, Action, Config};
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};

fn raw_arg(prefix: &str, tail: &[u8]) -> OsString {
    OsString::from_vec([prefix.as_bytes(), tail].concat())
}

/// The sentence for a rejected argument.
fn bad_utf8(arg: usize, at: usize, byte: u8) -> String {
    format!("argument {arg} is not valid UTF-8 (byte {at}: 0x{byte:02x})")
}

fn parse(words: &[OsString]) -> Result<Config, String> {
    match cli::parse(words, &*TestEnv::default().lookup())? {
        Action::Run(cfg) => Ok(*cfg),
        _ => panic!("not a run"),
    }
}

fn exec_raw_words(words: &[OsString]) -> (u8, String, String) {
    let (out, err) = (Capture::default(), Capture::default());
    let mut host = Host {
        env: TestEnv::default().lookup(),
        out: Box::new(out.clone()),
        err: Box::new(err.clone()),
        stdout_tty: false,
    };
    let code = app::exec(words, &mut host);
    (code, out.text(), err.text())
}

#[test]
fn raw_argv_preserves_non_utf8_file_operands_refuses_bad_utf8_options_and_isolates_u_fffd_sibling()
{
    let dd = raw_arg("--", b"");
    let cfg = parse(&[dd.clone(), raw_arg("-file-", b"\xff")]).unwrap();
    assert_eq!(cfg.inputs.len(), 1);
    assert!(!cfg.inputs[0].is_stdin && cfg.inputs[0].os_path.as_bytes() == b"-file-\xff");

    let (code, _, err) = exec_raw_words(&[raw_arg("--theme=", b"\xff")]);
    assert_ne!(code, 0);
    assert!(err.contains("argument 1 is not valid UTF-8"), "{err}");
    assert!(!err.contains('\u{fffd}'), "{err}");

    if !cfg!(target_os = "linux") {
        return;
    }
    let td = tempdir();
    let dir = path_of(td.path());
    let raw_in = raw_arg(&format!("{dir}/p-"), b"\xff");
    write_file(raw_in.as_ref(), "RAW_OK\n");
    write_file(&path_in(&td, "p-\u{fffd}"), "FFFD_WRONG\n");
    let (code, out, _) = exec_raw_words(&[raw_arg("-pp", b""), dd, raw_in]);
    assert_eq!(code, 0);
    assert_eq!(out, "RAW_OK\n");
}

#[test]
fn raw_operands_survive_interleaved_flags_a_separate_option_value_still_needs_utf8() {
    let file = raw_arg("src-", b"\xfe");
    let lang = raw_arg("-l", b"");
    let dash = raw_arg("-", b"");
    let words = [
        file.clone(),
        lang.clone(),
        raw_arg("rust", b""),
        dash.clone(),
        raw_arg("--", b""),
        dash,
    ];
    let cfg = parse(&words).unwrap();
    assert_eq!(cfg.language.as_deref(), Some("rust"));
    assert_eq!(cfg.inputs.len(), 3);
    assert_eq!(cfg.inputs[0].os_path.as_bytes(), b"src-\xfe");
    assert!(cfg.inputs[1].is_stdin && !cfg.inputs[2].is_stdin);

    let msg = parse(&[lang, file]).err().unwrap();
    assert!(msg.contains(&bad_utf8(2, 4, 0xfe)), "{msg}");
}
