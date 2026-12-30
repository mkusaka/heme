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

/// Whether `arg`'s parent directory is a kernel pseudo-filesystem that cannot hold sibling
/// `AtomicFile` staging files (Linux kernfs such as `procfs`, or macOS `devfs`). Uses kernel
/// filesystem identity rather than path-string matching, so non-canonical spellings,
/// `/proc/<pid>/fd/N`, and relative paths inside `/dev/fd` return `true`, while subpaths through a
/// directory descriptor (`/dev/fd/3/out.txt`) and `..` escapes into normal mounts return `false`.
pub(crate) fn parent_is_unstageable(arg: &OsPath, devfs: Option<u64>) -> bool {
    if !cfg!(target_os = "linux") && matches!(devfs, None) {
        return false;
    }
    let Some(raw_dir) = arg.parent_in(PathFlavor::Posix) else {
        return false;
    };
    let dir_path: &[u8] = if raw_dir.is_empty() {
        &b"."[..]
    } else {
        raw_dir
    };
    if cfg!(target_os = "linux") {
        let dir = match rt::DirFd::open_path_bytes(dir_path, true) {
            Ok(v) => v,
            Err(Errno { .. }) => return false,
        };
        let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
        let dir = &mut *dir_scope;
        return dir.is_linux_kernfs();
    }
    if let Some(d) = devfs {
        return match 'try_2: {
            Ok(rt::sys::stat_dev(match rt::os::stat_bytes(dir_path) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            }) == d)
        } {
            Ok(v) => v,
            Err(Errno { .. }) => false,
        };
    }
    false
}

/// Whether symlink `st` (from `stat_os`) is one of Linux's `/dev/std{in,out,err}` symlinks, which
/// live on `/dev` rather than `procfs` and must not be replaced by `AtomicFile` even on a writable
/// `/dev`.
pub(crate) fn is_linux_stdio_link(st: Stat) -> bool {
    if !cfg!(target_os = "linux") || st.dev == 0 {
        return false;
    }
    for &name in ["/dev/stdin", "/dev/stdout", "/dev/stderr"].iter() {
        let res = rt::sys::fs::stat_os(&rt::OsPath::from_str(name));
        if let Ok(s) = &res
            && matches!(s.kind, FileKind::Symlink)
            && s.dev == st.dev
            && s.inode == st.inode
        {
            return true;
        }
    }
    false
}

/// Writes `bytes` to `-o arg` without truncating an existing regular file before write and close
/// succeed. Special files (FIFOs, `/dev/null`, `/dev/full`, including symlinks to them), entries
/// in unstageable kernel directories (Linux kernfs/`/dev/fd`, macOS `devfs`), and Linux
/// `/dev/std{in,out,err}` symlinks are opened with `OpenHow.WriteOnly` and propagate `Fs.close`
/// errors; on Linux, where reopening `/dev/fd/N` creates a fresh offset-0 descriptor, longer
/// non-kernfs regular targets are truncated to `bytes.len()` after `write_all` (macOS duplicates
/// the caller's descriptor and preserves its cursor). Other paths stage through
/// `std.sys.AtomicFile`: new files and replaced symlinks use mode `0666` (masked by umask), while
/// existing regular files stage at `0600` and preserve their `0777` mode bits on POSIX.
pub(crate) fn write_arg_file(arg: &OsPath, bytes: Bytes) -> Result<(), IoError> {
    if arg.is_empty() {
        return Err(rt::sys::io_of(libc::ENOENT, "''"));
    }
    let shown = arg.to_str_lossy();
    'try_4: {
let devfs = macos_devfs_dev();
let mut direct = false;
let mut keep_mode: Option<u32> = None;
let lstat: Option<Stat> = match 'try_5: {
Ok(Some(match rt::sys::fs::stat_os(arg) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }))
} { Ok(v) => v, Err(err) => if matches!(err.kind, IoKind::NotFound) {
None
} else {
break 'try_4 Err(err.clone());
}, };
match lstat {
Some(st) => match st.kind {
FileKind::Dir => break 'try_4 Err(rt::sys::io(IoKind::IsDir, &shown)),
FileKind::Other => {
direct = true;
},
FileKind::File => {
if matches!(devfs, Some(d) if st.dev == d) || (st.dev != 0 && parent_is_unstageable(arg, devfs)) {
direct = true;
} else if st.mode != 0 {
keep_mode = Some((st.mode & 511) as u32);
}
},
FileKind::Symlink => {
let target: Option<Stat> = match 'try_6: {
Ok(Some(match rt::sys::fs::stat_follow_os(arg) { Ok(v) => v, Err(e) => break 'try_6 Err(e) }))
} { Ok(v) => v, Err(err) => if matches!(err.kind, IoKind::NotFound) {
None
} else {
break 'try_4 Err(err);
}, };
if let Some(ts) = target {
if matches!(ts.kind, FileKind::Dir) {
break 'try_4 Err(rt::sys::io(IoKind::IsDir, &shown));
}
if matches!(ts.kind, FileKind::Other) || matches!(devfs, Some(d) if ts.dev == d) {
direct = true;
}
}
if !direct && (matches!(devfs, Some(d) if st.dev == d) || (st.dev != 0 && parent_is_unstageable(arg, devfs)) || is_linux_stdio_link(st)) {
direct = true;
}
},
},
None => {
direct = parent_is_unstageable(arg, devfs);
},
}
if direct {
let fd = match rt::sys::fs::open_mode_os(arg, OpenHow::WriteOnly, 438) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
{
let end_7__: rt::Flow<_, std::convert::Infallible, _, std::convert::Infallible> = 'defer_7: {
rt::Flow::Value({
match rt::sys::fs::write_all(fd, &bytes) { Ok(v) => v, Err(e) => break 'defer_7 rt::Flow::Fail(e) };
if cfg!(target_os = "linux") {
let fst = match rt::sys::fs::stat_fd(fd) { Ok(v) => v, Err(e) => break 'defer_7 rt::Flow::Fail(e) };
if matches!(fst.kind, FileKind::File) && fst.len > bytes.len() as u64 {
let is_kern = matches!(rt::sys::fs::native_fd(fd), Some(_)) && fd_is_linux_kernfs(fd.raw);
if !is_kern {
match rt::sys::fs::truncate(fd, bytes.len() as u64) { Ok(v) => v, Err(e) => break 'defer_7 rt::Flow::Fail(e) };
}
}
}
})
};

match end_7__ {
rt::Flow::Value(()) => {},
rt::Flow::Fail(left_7__) => {
rt::sys::fs::close_quiet(fd);
break 'try_4 Err(left_7__)
},
}
}
match rt::sys::fs::close(fd) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
return Ok(());
}
let open_mode: u32 = if matches!(keep_mode, Some(_)) {
384
} else {
438
};
let mut staged = match rt::AtomicFile::create_os(arg, open_mode) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
{
let mut staged_scope__ = Scoped::new(staged, rt::AtomicFile::abort);
{
let staged = &mut *staged_scope__;
match rt::AtomicFile::write_all(staged, &bytes) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
if let Some(mode) = keep_mode {
// Route through set_file_mode so Fs.native_fd guards against synthetic layer fds.
let view_fd = rt::os::from_raw(staged.borrow_fd().raw_fd());
match rt::sys::set_file_mode(view_fd, mode) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
}
}
staged = staged_scope__.release();
}
match rt::AtomicFile::commit(staged) { Ok(v) => v, Err(e) => break 'try_4 Err(e) }
Ok(())
}.map_err(|err| rt::IoError::with_path(&err, &shown))?;
    Ok(())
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
    let end_9__ = 'defer_9: {
        let shown: Str = arg.to_str_lossy();
        let st = match stat_fd_path(fd, &shown) {
            Ok(v) => v,
            Err(e) => break 'defer_9 Err(e),
        };
        let hint: u64 = if matches!(st.kind, FileKind::File) {
            st.len
        } else {
            0
        };
        read_full_fd(fd, &shown, hint)
    };
    let _ = rt::sys::fs::close(fd);
    end_9__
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
    if matches!(o.style, Style::Context) {
        o.time_layout = context_time_layout();
    }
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
