//! `apps/bdiff/file.blood`.
use crate::*;

/// A missing file is not stdin, a zero-length kernel pseudo-file or an
/// open failure. Only the caller implementing -N may synthesize this case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Disk,
    Stdin,
    Missing,
    Failed(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub device: u64,
    pub inode: u64,
}

#[derive(Debug)]
pub struct File {
    pub path: OsPath,
    pub source: Source,
    pub kind: FileKind,
    pub id: Identity,
    pub modified: Timestamp,
    pub len: u64,
    pub mode: u16,
    pub allocated: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum NameStyle {
    Raw,
    Command,
    Shell,
}

/// hand: consume the borrowed option payload in place; returning its
/// byte slice through the pattern binder is rejected as view_escapes.
pub(crate) fn push_file(
    out: &mut Bytes,
    f: &File,
    label: &Option<OsPath>,
    style: NameStyle,
    flavor: PathFlavor,
) {
    if let Some(value) = label {
        if matches!(style, NameStyle::Command) {
            push_name_in(out, value.view_of(), PathFlavor::Posix);
        } else {
            rt::push_bytes(out, value.view_of());
        }
    } else {
        match style {
            NameStyle::Raw => rt::push_bytes(out, f.path.view_of()),
            NameStyle::Command => push_name_in(out, f.path.view_of(), flavor),
            NameStyle::Shell => push_shell_quoted(out, f.path.view_of(), flavor),
        }
    }
}

#[derive(Debug)]
pub struct Pair {
    pub a: File,
    pub b: File,
    pub child: bool,
}

pub(crate) fn inspect(path: OsPath, no_dereference: bool) -> File {
    if path.eq_bytes(b"-") {
        return File {
            path,
            source: Source::Stdin,
            modified: rt::sys::clock::wall(),
            kind: FileKind::File,
            id: Identity {
                device: 0,
                inode: 0,
            },
            len: 0,
            mode: 0,
            allocated: false,
        };
    }
    let cwd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
    let end_1__ = 'defer_1: {
        let flags: i32 = if no_dereference {
            rt::os::AT_SYMLINK_NOFOLLOW
        } else {
            0
        };
        let st = match cwd.fstatat_bytes(path.view_of(), flags) {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::ENOENT {
                    break 'defer_1 File {
                        path,
                        source: Source::Missing,
                        kind: FileKind::File,
                        id: Identity {
                            device: 0,
                            inode: 0,
                        },
                        modified: Timestamp { ns: 0 },
                        len: 0,
                        mode: 0,
                        allocated: false,
                    };
                }
                break 'defer_1 File {
                    path,
                    source: Source::Failed(code),
                    kind: FileKind::File,
                    id: Identity {
                        device: 0,
                        inode: 0,
                    },
                    modified: Timestamp { ns: 0 },
                    len: 0,
                    mode: 0,
                    allocated: false,
                };
            }
        };
        let info = rt::sys::stat_meta(st);
        File {
            path,
            source: Source::Disk,
            kind: info.kind,
            modified: info.modified,
            len: info.len,
            mode: info.mode,
            id: Identity {
                device: rt::sys::stat_dev(st),
                inode: info.inode,
            },
            allocated: rt::sys::stat_blocks(st) > 0,
        }
    };
    let _ = rt::DirFd::into_raw(cwd);
    end_1__
}

pub(crate) fn message(
    o: &Options,
    pair: &Pair,
    prefix: &str,
    middle: &str,
    suffix: &str,
    style: NameStyle,
) -> Result<(), IoError> {
    let mut out = Bytes::with_capacity(96);
    rt::push_bytes(&mut out, prefix.as_bytes());
    push_file(
        &mut out,
        &pair.a,
        &o.label_a,
        style,
        rt::path::host_flavor(),
    );
    rt::push_bytes(&mut out, middle.as_bytes());
    push_file(
        &mut out,
        &pair.b,
        &o.label_b,
        style,
        rt::path::host_flavor(),
    );
    rt::push_bytes(&mut out, suffix.as_bytes());
    emit_bytes(&out)
}

pub(crate) fn identical(o: &Options, pair: &Pair) -> Result<u8, IoError> {
    if o.report_identical {
        message(
            o,
            pair,
            "Files ",
            " and ",
            " are identical\n",
            NameStyle::Shell,
        )?;
    }
    Ok(0)
}

pub(crate) fn differ(o: &Options, pair: &Pair) -> Result<u8, IoError> {
    let prefix: &str = if o.brief { "Files " } else { "Binary files " };
    message(o, pair, prefix, " and ", " differ\n", NameStyle::Shell)?;
    Ok(1)
}

pub(crate) fn emit_pair_line(
    prefix: &str,
    a: &[u8],
    mid: &str,
    b: &[u8],
    suffix: &str,
) -> Result<(), IoError> {
    let mut out = Bytes::with_capacity(prefix.len() + a.len() + mid.len() + b.len() + suffix.len());
    rt::push_bytes(&mut out, prefix.as_bytes());
    rt::push_bytes(&mut out, a);
    rt::push_bytes(&mut out, mid.as_bytes());
    rt::push_bytes(&mut out, b);
    rt::push_bytes(&mut out, suffix.as_bytes());
    emit_bytes(&out)
}
