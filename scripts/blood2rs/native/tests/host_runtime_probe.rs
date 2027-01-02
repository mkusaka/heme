#![cfg_attr(not(test), no_main)]

use heme_rt::OneOf2;
use heme_rt::made::sys::{Env, Fs, IoError, IoKind, Stdio, SystemEnv, SystemFs, SystemStdio};
use heme_rt::made::sys_env as env;

fn out(text: &str) {
    let _ = SystemStdio.write_out(text.as_bytes());
}

fn show(label: &str, value: Option<&str>) {
    match value {
        Some(text) => out(&format!("{label} {}:{text}\n", text.len())),
        None => out(&format!("{label} absent\n")),
    }
}

fn read_case(path: &str) {
    match SystemFs.read_text(path) {
        Ok(text) => show(path, Some(&text)),
        Err(OneOf2::B(_)) => out(&format!("{path} malformed\n")),
        Err(OneOf2::A(error)) if matches!(error.kind, IoKind::NotFound) => {
            out(&format!("{path} missing:{}\n", error.path));
        }
        Err(OneOf2::A(_)) => out(&format!("{path} unexpected I/O failure\n")),
    }
}

fn transfer() -> Result<(), IoError> {
    let mut input = Vec::new();
    let none = SystemStdio.read_in_max(&mut input, 0)?;
    let first = SystemStdio.read_in_max(&mut input, 2)?;
    let tail = SystemStdio.read_in_max(&mut input, 100)?;
    let eof = SystemStdio.read_in_max(&mut input, 2)?;
    out(&format!("read {none} {first} {tail} {eof}\n"));
    SystemStdio.write_out(&input)?;
    SystemStdio.write_err_bytes(b"stderr\x00\xff")?;
    SystemStdio.eprintln("line");
    SystemFs.write("copy.bin", &input)
}

fn run() -> u8 {
    for i in 0..4 {
        show(&format!("argument {i}"), SystemEnv.arg(i).as_deref());
    }
    show("present", SystemEnv.var("B2R_PROBE_PRESENT").as_deref());
    show("empty", SystemEnv.var("B2R_PROBE_EMPTY").as_deref());
    show("missing", SystemEnv.var("B2R_PROBE_MISSING").as_deref());
    {
        let _hidden = env::Empty::provide();
        show("hidden variable", env::var("B2R_PROBE_PRESENT").as_deref());
        show("hidden argument", env::arg(0).as_deref());
        {
            let _host = SystemEnv::provide().expect("restore host inside an override");
            show("inner host", env::var("B2R_PROBE_PRESENT").as_deref());
        }
        show("outer scope", env::var("B2R_PROBE_PRESENT").as_deref());
    }
    show("restored host", env::var("B2R_PROBE_PRESENT").as_deref());
    read_case("text.txt");
    read_case("malformed.txt");
    read_case("absent.txt");
    if transfer().is_ok() { 17 } else { 18 }
}

heme_rt::main!(run);
