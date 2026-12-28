//! `apps/bdiff/main.blood`.
use crate::*;

pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

pub const VERSION: &str = concat!("hdiff ", env!("CARGO_PKG_VERSION"));

pub const COMPARE_CHUNK: u64 = 131072;

pub fn emit(s: &str) -> Result<(), IoError> {
    rt::sys::stdio::write_out(s.as_bytes())
}

pub(crate) fn emit_bytes(b: &Bytes) -> Result<(), IoError> {
    rt::sys::stdio::write_out(b)
}

pub(crate) fn open_arg_read(arg: &OsPath) -> Result<Fd, IoError> {
    if arg.is_empty() {
        return Err(rt::sys::io_of(libc::ENOENT, "''"));
    }
    let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
    let res: Result<Fd, i32> = match 'try_1: {
        Ok(Ok(
            match cwd.open_at_bytes(arg.view_of(), rt::os::O_RDONLY, 0) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            },
        ))
    } {
        Ok(v) => v,
        Err(Errno { code }) => Err(code),
    };
    let _handed_back: i32 = rt::DirFd::into_raw(cwd);
    match res {
        Ok(fd) => Ok(fd),
        Err(code) => Err(rt::sys::io_of(code, &arg.to_str_lossy())),
    }
}

pub(crate) fn write_arg_file(arg: &OsPath, bytes: Bytes) -> Result<(), IoError> {
    if arg.is_empty() {
        return Err(rt::sys::io_of(libc::ENOENT, "''"));
    }
    let flags: i32 = rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC;
    let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
    let res: Result<Fd, i32> = match 'try_2: {
        Ok(Ok(match cwd.open_at_bytes(arg.view_of(), flags, 438) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(Errno { code }) => Err(code),
    };
    let _handed_back: i32 = rt::DirFd::into_raw(cwd);
    let fd: Fd = match res {
        Ok(f) => f,
        Err(code) => return Err(rt::sys::io_of(code, &arg.to_str_lossy())),
    };
    let end_3__ = 'defer_3: {
        if let Err(err) = rt::sys::fs::write_all(fd, &bytes) {
            break 'defer_3 Err(rt::IoError::with_path(&err, &arg.to_str_lossy()));
        };
        Ok(())
    };
    let _ = rt::sys::fs::close(fd);
    end_3__
}

pub fn write_out(o: &Options, bytes: Bytes) -> Result<(), IoError> {
    match &o.out {
        Some(value) => write_arg_file(value, bytes),
        None => emit_bytes(&bytes),
    }
}

pub(crate) fn stat_fd_path(fd: Fd, path: &str) -> Result<Stat, IoError> {
    Ok(rt::sys::fs::stat_fd(fd).map_err(|err| rt::IoError::with_path(&err, path))?)
}

pub(crate) fn read_some_path(fd: Fd, path: &str, into: &mut Bytes) -> Result<u64, IoError> {
    Ok(rt::sys::fs::read_some(fd, into).map_err(|err| rt::IoError::with_path(&err, path))?)
}

pub(crate) fn read_rest(fd: Fd, path: &str, into: &mut Bytes) -> Result<(), IoError> {
    loop {
        let got: u64 = read_some_path(fd, path, into)?;
        if got == 0 {
            break;
        }
    }
    Ok(())
}

pub(crate) fn read_full_fd(fd: Fd, path: &str, size_hint: u64) -> Result<Bytes, IoError> {
    let cap: u64 = if size_hint > 0 && size_hint <= u64::MAX - 4096 {
        size_hint + 4096
    } else {
        4096
    };
    let mut b: Bytes = Bytes::with_capacity(cap as usize);
    read_rest(fd, path, &mut b)?;
    Ok(b)
}

pub(crate) fn read_stdin_bytes() -> Result<Bytes, IoError> {
    Ok(rt::sys::stdio::read_all_bytes(u64::MAX).map_err(|e| e.with_path("<stdin>"))?)
}

pub(crate) fn read_operand(arg: &OsPath) -> Result<Bytes, IoError> {
    if arg.eq_bytes(b"-") {
        return read_stdin_bytes();
    }
    let fd = open_arg_read(arg)?;
    let end_5__ = 'defer_5: {
        let shown: Str = arg.to_str_lossy();
        let st = match stat_fd_path(fd, &shown) {
            Ok(v) => v,
            Err(e) => break 'defer_5 Err(e),
        };
        let hint: u64 = if matches!(st.kind, FileKind::File) {
            st.len
        } else {
            0
        };
        read_full_fd(fd, &shown, hint)
    };
    let _ = rt::sys::fs::close(fd);
    end_5__
}

pub fn apply_run(o: &Options) -> Result<u8, rt::OneOf2<Fault, IoError>> {
    if o.operands.len() != 2 {
        return Err(rt::OneOf2::A(Fault::Usage));
    }
    if o.operands[0].eq_bytes(b"-") && o.operands[1].eq_bytes(b"-") {
        rt::sys::stdio::eprintln("hdiff: cannot read both patch and base from standard input");
        return Ok(2);
    }
    let patch = read_operand(&o.operands[0]).map_err(rt::OneOf2::B)?;
    let base = read_operand(&o.operands[1]).map_err(rt::OneOf2::B)?;
    let outcome = apply_quiet(&base, &patch);
    match outcome {
        Applied::Ok(bytes) => {
            if o.check {
                Ok(0)
            } else {
                write_out(o, bytes).map_err(rt::OneOf2::B)?;
                Ok(0)
            }
        }
        Applied::Mismatch => {
            rt::sys::stdio::eprintln(&rt::text(&[
                &"hdiff: patch does not apply to ",
                &o.operands[1].to_str_lossy(),
            ]));
            Ok(1)
        }
        Applied::Multi => {
            rt::sys::stdio::eprintln(&rt::text(&[
                &"hdiff: ",
                &o.operands[0].to_str_lossy(),
                &" names more than one file; apply one at a time",
            ]));
            Ok(2)
        }
        Applied::Bad => {
            rt::sys::stdio::eprintln(&rt::text(&[
                &"hdiff: ",
                &o.operands[0].to_str_lossy(),
                &" is not a readable unified patch",
            ]));
            Ok(2)
        }
    }
}

/// Stdio.eprintln takes text. Fall back to the byte sink only when a
/// filename or label cannot be represented by a Blood string.
pub(crate) fn diagnostic(prefix: &str, raw: &[u8], suffix: &str) {
    let name = match bytes_to_str(raw) {
        Ok(v) => v,
        Err(Malformed { .. }) => {
            let mut buf = Bytes::with_capacity(prefix.len() + raw.len() + suffix.len() + 8);
            rt::push_bytes(&mut buf, "hdiff: ".as_bytes());
            rt::push_bytes(&mut buf, prefix.as_bytes());
            rt::push_bytes(&mut buf, raw);
            rt::push_bytes(&mut buf, suffix.as_bytes());
            rt::push_byte(&mut buf, b'\n');
            rt::os::write_stderr(&buf);
            return;
        }
    };
    rt::sys::stdio::eprintln(&rt::text(&[&"hdiff: ", &prefix, &name, &suffix]));
}

pub(crate) fn operand_error(what: &str, raw: &[u8]) -> u8 {
    diagnostic(
        &rt::text(&[&what, &" '"]),
        raw,
        "'\nhdiff: Try 'hdiff --help' for more information.",
    );
    2
}

pub fn run_raw_words(words: &Vec<Bytes>) -> Result<u8, rt::OneOf2<Fault, IoError>> {
    let mut o = parse_raw_words(words).map_err(rt::OneOf2::A)?;
    if o.help {
        emit(&usage()).map_err(rt::OneOf2::B)?;
        return Ok(0);
    }
    if o.version {
        emit(&rt::text(&[&VERSION, &"\n"])).map_err(rt::OneOf2::B)?;
        return Ok(0);
    }
    if o.stat && (o.apply || matches!(o.out, Some(_))) {
        return Err(rt::OneOf2::A(Fault::Usage));
    }
    if !o.apply && (o.check || matches!(o.out, Some(_))) {
        return Err(rt::OneOf2::A(Fault::Usage));
    }
    if o.operands.is_empty() {
        if words.is_empty() {
            return Ok(operand_error("missing operand after", b"hdiff"));
        }
        return Ok(operand_error(
            "missing operand after",
            &words[words.len() - 1],
        ));
    }
    if o.operands.len() == 1 {
        return Ok(operand_error(
            "missing operand after",
            o.operands[0].view_of(),
        ));
    }
    if o.operands.len() > 2 {
        return Ok(operand_error("extra operand", o.operands[2].view_of()));
    }
    if o.apply {
        return apply_run(&o);
    }
    o.presentation.color = o.color.is_enabled(1);
    Ok(diff_run(&o).map_err(rt::OneOf2::B)?)
}

pub fn exec_raw_words(words: &Vec<Bytes>) -> u8 {
    match run_raw_words(words) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Fault::Usage)) => {
            rt::sys::stdio::eprintln(&usage());
            2
        }
        Err(rt::OneOf2::A(Fault::TooManyLabels)) => {
            rt::sys::stdio::eprintln("hdiff: too many file label options");
            2
        }
        Err(rt::OneOf2::A(Fault::Bad(message))) => {
            rt::sys::stdio::eprintln(&rt::text(&[
                &"hdiff: ",
                &message,
                &"\nhdiff: Try 'hdiff --help' for more information.",
            ]));
            2
        }
        Err(rt::OneOf2::B(IoError { kind, path })) => {
            if path == "<stdout>" || path.is_empty() {
                rt::sys::stdio::eprintln(&rt::text(&[
                    &"hdiff: standard output: ",
                    &kind.message(),
                ]));
            } else {
                rt::sys::stdio::eprintln(&rt::text(&[&"hdiff: ", &path, &": ", &kind.message()]));
            }
            2
        }
    }
}

pub fn main() -> u8 {
    {
        let raw_args = rt::os::args_bytes();
        exec_raw_words(&raw_args)
    }
}
