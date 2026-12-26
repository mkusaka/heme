//! Finds the file a command executes and inspects it while guarding against replacement.
use crate::inspect::{header_only, inspect};
use crate::shell::{is_dispatcher, is_shell_call, program_of};
use crate::suite::Command;
use crate::types::BinaryMeta;
use std::ffi::CString;
use std::fs::{File, Metadata, OpenOptions};
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

pub const MAX_INSPECT: u64 = 256 * 1024 * 1024;

pub fn basename(p: &str) -> &str {
    let t = p.trim_end_matches('/');
    if t.is_empty() {
        return p;
    }
    t.rsplit('/').next().unwrap()
}

/// The OS text of an I/O error without Rust's `(os error N)` suffix.
pub fn os_text(e: &std::io::Error) -> String {
    let s = e.to_string();
    match s.rfind(" (os error ") {
        Some(i) => s[..i].to_string(),
        None => s,
    }
}

pub fn is_file(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file())
}

/// A regular file the effective user may execute.
pub fn is_executable(path: &str) -> bool {
    let Ok(c) = CString::new(path) else {
        return false;
    };
    // SAFETY: `c` is a valid NUL-terminated string for the duration of the call.
    let ok = unsafe { libc::faccessat(libc::AT_FDCWD, c.as_ptr(), libc::X_OK, libc::AT_EACCESS) };
    is_file(path) && ok == 0
}

pub fn canonical(path: &str) -> Option<String> {
    std::fs::canonicalize(path)
        .ok()?
        .into_os_string()
        .into_string()
        .ok()
}

pub fn join_cwd(cwd: Option<&str>, p: &str) -> String {
    match cwd {
        Some(d) if !p.starts_with('/') => format!("{}/{p}", d.strip_suffix('/').unwrap_or(d)),
        _ => p.into(),
    }
}

fn in_dir(dir: &str, prog: &str) -> String {
    format!("{}/{prog}", dir.strip_suffix('/').unwrap_or(dir))
}

/// Searches the parent's `PATH`, skipping empty segments and non-executable files.
pub fn on_path(prog: &str, path_env: &str) -> Option<String> {
    path_env
        .split(':')
        .filter(|d| !d.is_empty())
        .map(|d| in_dir(d, prog))
        .find(|p| is_executable(p))
}

/// Resolves a bare name once, before timing, so launches never walk `PATH` inside the measurement.
/// Relative `PATH` entries become absolute because the child may run in another directory.
pub fn resolve_exec(prog: &str, path_env: &str) -> Result<String, String> {
    let real = |p: &str| {
        let text = std::fs::canonicalize(p)?.into_os_string().into_string();
        text.map_err(|_| std::io::ErrorKind::InvalidData.into())
    };
    resolve_exec_with(prog, path_env, &real)
}

/// `real` answers the canonical path of a file.
pub fn resolve_exec_with(
    prog: &str,
    path_env: &str,
    real: &dyn Fn(&str) -> std::io::Result<String>,
) -> Result<String, String> {
    if prog.is_empty() || prog.contains('/') {
        return Ok(prog.into());
    }
    let Some(full) = on_path(prog, path_env) else {
        return Ok(prog.into());
    };
    if full.starts_with('/') {
        return Ok(full);
    }
    // A match that has no canonical spelling still gets an absolute one from our directory.
    real(&full).or_else(|e| match real(".") {
        Ok(d) => Ok(in_dir(&d, &full)),
        Err(_) => Err(os_text(&e)),
    })
}

/// Stat identity of an inspected file, used to notice that it was replaced later.
#[derive(Clone, PartialEq, Debug)]
pub struct Target {
    pub path: String,
    pub dev: u64,
    pub ino: u64,
    pub len: u64,
    pub mtime: (i64, i64),
    pub ctime: (i64, i64),
}

impl Target {
    pub fn new(path: &str, m: &Metadata) -> Target {
        Target {
            path: path.into(),
            dev: m.dev(),
            ino: m.ino(),
            len: m.len(),
            mtime: (m.mtime(), m.mtime_nsec()),
            ctime: (m.ctime(), m.ctime_nsec()),
        }
    }
    /// `None` when the file cannot be examined any more.
    pub fn unchanged(&self) -> Option<bool> {
        let m = std::fs::metadata(&self.path).ok()?;
        Some(m.is_file() && Target::new(&self.path, &m) == *self)
    }
}

/// Resolves `cmd` to `(display path, canonical path)`. `exec` is the already resolved program of a
/// direct launch.
pub fn resolve(
    cmd: &Command,
    exec: Option<&str>,
    cwd: Option<&str>,
    path_env: &str,
) -> Result<Option<(String, String)>, String> {
    let pair = |p: String| {
        let c = canonical(&p).unwrap_or_else(|| p.clone());
        (p, c)
    };
    if let Some(bin) = &cmd.bin {
        return [bin.clone(), join_cwd(cwd, bin)]
            .into_iter()
            .find(|p| is_file(p))
            .map(|p| Some(pair(p)))
            .ok_or_else(|| format!("--bin '{bin}': file not found or is a directory"));
    }
    if let Some(e) = exec {
        let p = join_cwd(cwd, e);
        return Ok((e.contains('/') && is_executable(&p)).then(|| pair(p)));
    }
    let Some(prog) = program_of(&cmd.argv).filter(|p| !p.is_empty()) else {
        return Ok(None);
    };
    let found = if prog.contains('/') {
        Some(join_cwd(cwd, prog)).filter(|p| is_executable(p))
    } else if path_env.is_empty() {
        None
    } else {
        // A shell treats an empty PATH segment as the current directory.
        path_env
            .split(':')
            .map(|d| in_dir(&join_cwd(cwd, if d.is_empty() { "." } else { d }), prog))
            .find(|p| is_executable(p))
    };
    let Some(found) = found else { return Ok(None) };
    let shell = is_shell_call(&cmd.argv);
    Ok(match canonical(&found) {
        Some(c) if shell && is_dispatcher(&c) => None,
        Some(c) => Some((c.clone(), c)),
        None if shell => None,
        None => Some((found.clone(), found)),
    })
}

/// Reads and parses the command's binary. Files over 256 MiB are only identified.
pub fn inspect_command(
    cmd: &Command,
    exec: Option<&str>,
    cwd: Option<&str>,
    path_env: &str,
) -> Result<Option<(BinaryMeta, Target)>, String> {
    let Some((path, real)) = resolve(cmd, exec, cwd, path_env)? else {
        return Ok(None);
    };
    // Only an explicit --bin turns an unreadable file into an error.
    let fail = |why: &str| match cmd.bin {
        Some(_) => Err(format!("--bin '{path}': {why}")),
        None => Ok(None),
    };
    // Non-blocking, so a FIFO swapped in after the check cannot hang us.
    let open = || -> std::io::Result<(File, Metadata)> {
        let f = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&real)?;
        let m = f.metadata()?;
        Ok((f, m))
    };
    let Ok((f, meta)) = open() else {
        return fail("unable to open binary");
    };
    if !meta.is_file() {
        return fail("not a regular file");
    }
    let target = Target::new(&real, &meta);
    if meta.len() > MAX_INSPECT {
        let m = header_only(&path, "large-file", "unknown", meta.len(), "unknown");
        return Ok(Some((m, target)));
    }
    let mut data = Vec::with_capacity(meta.len() as usize);
    if (&f).take(MAX_INSPECT + 1).read_to_end(&mut data).is_err() {
        return fail("unable to read binary");
    }
    match target.unchanged() {
        None => {
            return Err(format!(
                "'{path}': binary changed or vanished during inspection"
            ));
        }
        Some(true) if data.len() as u64 == meta.len() => {}
        Some(_) => return Err(format!("'{path}': binary changed during inspection")),
    }
    Ok(Some((inspect(&path, &data), target)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basenames() {
        for (p, w) in [
            ("/a/b", "b"),
            ("b", "b"),
            ("/a/b//", "b"),
            ("/", "/"),
            ("", ""),
        ] {
            assert_eq!(basename(p), w);
        }
    }

    #[test]
    fn a_replaced_file_is_noticed() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("f");
        std::fs::write(&p, "one").unwrap();
        let s = p.to_str().unwrap();
        let t = Target::new(s, &std::fs::metadata(s).unwrap());
        assert_eq!(t.unchanged(), Some(true));
        std::fs::write(d.path().join("g"), "two").unwrap();
        std::fs::rename(d.path().join("g"), &p).unwrap();
        assert_eq!(t.unchanged(), Some(false));
        std::fs::remove_file(&p).unwrap();
        assert_eq!(t.unchanged(), None);
    }
}
