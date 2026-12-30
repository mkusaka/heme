//! `apps/bdiff/directory.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Parents {
    pub(crate) left: Identity,
    pub(crate) right: Identity,
}

/// DirCursor exposes the original name bytes, including names Fs.list
/// cannot represent. Close the descriptor before descending into children.
pub(crate) fn names(f: &File) -> Option<Vec<OsPath>> {
    if f.source == Source::Missing {
        return Some(Vec::new());
    }
    let mut result: Vec<OsPath> = Vec::new();
    match 'try_1: {
        let dir = match rt::DirFd::open_path_bytes(f.path.view_of(), true) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
        let dir = &mut *dir_scope;
        let mut cur = rt::DirCursor::new();
        let mut block = Bytes::new();
        while let Some(e) = match cur.next(dir, &mut block, 32768) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        } {
            result.push(rt::OsPath::from_bytes(
                &block[e.name_off as usize..(e.name_off + e.name_len) as usize],
            ));
        }
        Ok(())
    } {
        Ok(()) => {}
        Err(Errno { code }) => {
            diagnostic(
                "",
                f.path.view_of(),
                &rt::text(&[&": ", &(Errno { code }).message()]),
            );
            return None;
        }
    };
    rt::vec_::sort(&mut result);
    Some(result)
}

pub(crate) fn only_in(parent: &File, name: &OsPath) -> Result<u8, IoError> {
    emit_pair_line(
        "Only in ",
        parent.path.view_of(),
        ": ",
        name.view_of(),
        "\n",
    )?;
    Ok(1)
}

pub(crate) fn input_error(f: &File) -> u8 {
    let reason_own__;
    let reason: &str = match f.source {
        Source::Failed(code) => {
            reason_own__ = (Errno { code }).message();
            &*reason_own__
        }
        _ => "No such file or directory",
    };
    diagnostic("", f.path.view_of(), &rt::text(&[&": ", &reason]));
    2
}

/// Preserve the supplied directory for "Only in", but use exactly one
/// separator before an entry in a file header.
pub(crate) fn entry(dir_path: &OsPath, leaf: &[u8], flavor: PathFlavor) -> OsPath {
    let bytes = dir_path.view_of();
    let mut n = bytes.len() as u64;
    while n >= 2
        && rt::path::is_sep_in(flavor, bytes[(n - 1) as usize])
        && rt::path::is_sep_in(flavor, bytes[(n - 2) as usize])
    {
        n -= 1;
    }
    if n == bytes.len() as u64 {
        return dir_path.join_in(flavor, leaf);
    }
    rt::OsPath::from_bytes(&bytes[..n as usize]).join_in(flavor, leaf)
}

pub(crate) fn kind_name(f: &File) -> Str {
    match f.kind {
        FileKind::Dir => Str::lit("directory"),
        FileKind::Symlink => Str::lit("symbolic link"),
        FileKind::File => {
            if f.len == 0 {
                Str::lit("regular empty file")
            } else {
                Str::lit("regular file")
            }
        }
        FileKind::Other => match f.mode & 61440 {
            4096 => Str::lit("fifo"),
            8192 => Str::lit("character special file"),
            24576 => Str::lit("block special file"),
            49152 => Str::lit("socket"),
            _ => Str::lit("unknown file type"),
        },
    }
}

pub(crate) const MAX_LINK_BYTES: u64 = 1048576;

/// Read a symbolic link's raw target bytes without UTF-8 lossy decoding so non-UTF-8
/// symlink targets (e.g. `target_\xff` vs `target_\xfe`) never alias, and non-UTF-8
/// link paths fail closed rather than aliasing via `U+FFFD`.
pub(crate) fn read_link_bytes(path: &OsPath) -> Result<Bytes, IoError> {
    let link_str: Str = match bytes_to_str(path.view_of()) {
        Ok(v) => v,
        Err(Malformed { .. }) => return Err(rt::sys::io(IoKind::Invalid, &path.display_safe())),
    };
    Ok({
        let mut cap: u64 = 256;
        loop {
            let res: Option<Bytes> = {
                let buf = &mut rt::filled::<u8>(0, cap)[..];
                let rc: i64 = match rt::host::sys::fs_sys::readlink(&link_str, buf) {
                    Ok(v) => v,
                    Err(Errno { code }) => return Err(rt::sys::io_of(code, &path.display_safe())),
                };
                let n: u64 = rc as u64;
                if n >= cap {
                    None
                } else {
                    let mut out = Bytes::with_capacity(n as usize);
                    rt::push_bytes(&mut out, &buf[..n as usize]);
                    Some(out)
                }
            };
            match &res {
                Some(out) => break rt::clone_vec(out),
                None => {
                    if cap >= MAX_LINK_BYTES {
                        return Err(rt::sys::io(IoKind::Invalid, &path.display_safe()));
                    }
                    {
                        cap = cap * 2;
                        continue;
                    };
                }
            }
        }
    })
}

pub(crate) fn links(o: &Options, pair: &Pair) -> Result<u8, IoError> {
    let left = read_link_bytes(&pair.a.path)?;
    let right = read_link_bytes(&pair.b.path)?;
    if rt::bytes::eq(&left, &right) {
        return identical(o, pair);
    }
    let mut out = Str::lit("Symbolic links ");
    push_c_quoted(
        &mut out,
        pair.a.path.view_of(),
        Quote::Single,
        PathFlavor::Posix,
    );
    out.push_str(" -> ");
    push_c_quoted(&mut out, &left, Quote::Single, PathFlavor::Posix);
    out.push_str(" and ");
    push_c_quoted(
        &mut out,
        pair.b.path.view_of(),
        Quote::Single,
        PathFlavor::Posix,
    );
    out.push_str(" -> ");
    push_c_quoted(&mut out, &right, Quote::Single, PathFlavor::Posix);
    out.push_str(" differ\n");
    emit(&out)?;
    Ok(1)
}

/// A name returned by the directory iterator exists. If following that
/// entry fails (e.g. a dangling symlink), -N must not invent an empty file.
pub(crate) fn lookup(dir: &File, name: &OsPath, absent: bool, o: &Options) -> File {
    let path = entry(&dir.path, name.view_of(), rt::path::host_flavor());
    if absent {
        return File {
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
    let mut f = inspect(path, o.no_dereference);
    if f.source == Source::Missing {
        f.source = Source::Failed(libc::ENOENT);
    }
    f
}

/// Two-way merge in byte order. Absences are known before stat, so a
/// dangling link on just one side can still be reported as "Only in".
pub(crate) fn child(
    o: &Options,
    pair: &Pair,
    name: &OsPath,
    side: Ordering,
    ancestors: &mut Vec<Parents>,
) -> Result<u8, IoError> {
    if !o.new_file {
        if matches!(side, Ordering::Less) {
            return only_in(&pair.a, name);
        }
        if matches!(side, Ordering::Greater) {
            return only_in(&pair.b, name);
        }
    }
    let a = lookup(&pair.a, name, matches!(side, Ordering::Greater), o);
    let b = lookup(&pair.b, name, matches!(side, Ordering::Less), o);
    if matches!(side, Ordering::Less) && a.kind == FileKind::Other {
        return only_in(&pair.a, name);
    }
    if matches!(side, Ordering::Greater) && b.kind == FileKind::Other {
        return only_in(&pair.b, name);
    }
    dispatch(o, &Pair { a, b, child: true }, ancestors)
}

pub(crate) fn directory(
    o: &Options,
    pair: &Pair,
    ancestors: &mut Vec<Parents>,
) -> Result<u8, IoError> {
    if pair.child && !o.recursive {
        emit_pair_line(
            "Common subdirectories: ",
            pair.a.path.view_of(),
            " and ",
            pair.b.path.view_of(),
            "\n",
        )?;
        return Ok(0);
    }
    if pair.a.id == pair.b.id && pair.a.source == Source::Disk && pair.b.source == Source::Disk {
        return Ok(0);
    }
    let mut loop_a = pair.a.source == Source::Missing;
    let mut loop_b = pair.b.source == Source::Missing;
    for &parent in ancestors.iter() {
        if parent.left == pair.a.id {
            loop_a = true;
        }
        if parent.right == pair.b.id {
            loop_b = true;
        }
    }
    if loop_a && loop_b {
        if pair.a.source == Source::Missing {
            diagnostic("", pair.b.path.view_of(), ": recursive directory loop");
        } else {
            diagnostic("", pair.a.path.view_of(), ": recursive directory loop");
        }
        return Ok(2);
    }
    let a = names(&pair.a);
    let b = names(&pair.b);
    let Some(left) = &a else {
        return Ok(2);
    };
    let Some(right) = &b else {
        return Ok(2);
    };
    ancestors.push(Parents {
        left: pair.a.id,
        right: pair.b.id,
    });
    let end_6__ = 'defer_6: {
        let mut status: u8 = 0;
        let mut i: u64 = 0;
        let mut j: u64 = 0;
        while i < left.len() as u64 || j < right.len() as u64 {
            let side = if i == left.len() as u64 {
                Ordering::Greater
            } else if j == right.len() as u64 {
                Ordering::Less
            } else {
                left[i as usize].cmp(&right[j as usize])
            };
            let code = match 'try_8: {
                Ok(if matches!(side, Ordering::Greater) {
                    match child(o, pair, &right[j as usize], side, ancestors) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }
                } else {
                    match child(o, pair, &left[i as usize], side, ancestors) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }
                })
            } {
                Ok(v) => v,
                Err(err) => {
                    // Keep walking on an input error, but stop writing to a failed pipe.
                    if err.path == "<stdout>" || err.path.is_empty() {
                        break 'defer_6 Err(err.clone());
                    }
                    rt::sys::stdio::eprintln(&rt::text(&[&"hdiff: ", &err]));
                    2
                }
            };
            status = status.max(code);
            if !matches!(side, Ordering::Greater) {
                i += 1;
            }
            if !matches!(side, Ordering::Less) {
                j += 1;
            }
        }
        Ok(status)
    };
    ancestors.truncate(ancestors.len() - 1);
    end_6__
}

pub(crate) fn dispatch(
    o: &Options,
    pair: &Pair,
    ancestors: &mut Vec<Parents>,
) -> Result<u8, IoError> {
    let missing_a = pair.a.source == Source::Missing;
    let missing_b = pair.b.source == Source::Missing;
    if matches!(pair.a.source, Source::Failed(_)) || matches!(pair.b.source, Source::Failed(_)) {
        if matches!(pair.a.source, Source::Failed(_)) || (!pair.child && missing_a) {
            let _ = input_error(&pair.a);
        }
        if matches!(pair.b.source, Source::Failed(_)) || (!pair.child && missing_b) {
            let _ = input_error(&pair.b);
        }
        return Ok(2);
    }
    if (missing_a || missing_b)
        && (!o.new_file
            || (missing_a && missing_b)
            || pair.a.kind == FileKind::Symlink
            || pair.b.kind == FileKind::Symlink)
    {
        if missing_a {
            let _ = input_error(&pair.a);
        }
        if missing_b {
            let _ = input_error(&pair.b);
        }
        return Ok(2);
    }
    if (pair.a.kind == FileKind::Dir || missing_a) && (pair.b.kind == FileKind::Dir || missing_b) {
        return directory(o, pair, ancestors);
    }
    if pair.a.kind == FileKind::Symlink && pair.b.kind == FileKind::Symlink {
        return links(o, pair);
    }
    if (pair.child && (pair.a.kind != FileKind::File || pair.b.kind != FileKind::File))
        || pair.a.kind == FileKind::Dir
        || pair.b.kind == FileKind::Dir
        || pair.a.kind == FileKind::Symlink
        || pair.b.kind == FileKind::Symlink
    {
        message(
            o,
            pair,
            "File ",
            &rt::text(&[&" is a ", &kind_name(&pair.a), &" while file "]),
            &rt::text(&[&" is a ", &kind_name(&pair.b), &"\n"]),
            NameStyle::Raw,
        )?;
        return Ok(1);
    }
    files_run(o, pair)
}

pub(crate) fn under(dir: &File, file: &File, no_dereference: bool) -> Result<File, IoError> {
    let Some(name) = file.path.file_name() else {
        return Err(rt::sys::io(IoKind::NotFound, &file.path.to_str_lossy()));
    };
    Ok(inspect(
        entry(&dir.path, name, rt::path::host_flavor()),
        no_dereference,
    ))
}

pub fn diff_run(o: &Options) -> Result<u8, IoError> {
    let mut a = inspect(o.operands[0].clone(), o.no_dereference);
    let mut b = inspect(o.operands[1].clone(), o.no_dereference);
    if matches!(a.source, Source::Disk | Source::Stdin)
        && matches!(b.source, Source::Disk | Source::Stdin)
        && (a.kind == FileKind::Dir) != (b.kind == FileKind::Dir)
    {
        if a.source == Source::Stdin || b.source == Source::Stdin {
            rt::sys::stdio::eprintln("hdiff: cannot compare '-' to a directory");
            return Ok(2);
        }
        if a.kind == FileKind::Dir {
            a = under(&a, &b, o.no_dereference)?;
        } else {
            b = under(&b, &a, o.no_dereference)?;
        }
    }
    let mut ancestors: Vec<Parents> = Vec::new();
    dispatch(o, &Pair { a, b, child: false }, &mut ancestors)
}
