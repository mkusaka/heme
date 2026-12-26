//! The calls to the operating system that Blood's tests replace by fakes: the standard streams,
//! file names, and the steps of an in-place edit. Test builds send them to `tests::world`.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, IntoRawFd};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

#[cfg(test)]
use crate::tests::world;

pub enum Source {
    File(File),
    #[cfg(test)]
    Tape,
}

impl Read for Source {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::File(f) => f.read(buf),
            #[cfg(test)]
            Self::Tape => world::read_stdin(buf),
        }
    }
}

/// A standard stream as a plain file. The types in `std::io` add buffering and take `EBADF` for
/// the end of input or a successful write.
fn plain(stream: impl AsFd) -> io::Result<File> {
    Ok(File::from(stream.as_fd().try_clone_to_owned()?))
}

pub fn stdin() -> io::Result<Source> {
    #[cfg(test)]
    if world::is_active() {
        return Ok(Source::Tape);
    }
    plain(io::stdin()).map(Source::File)
}

pub fn write_stdout(data: &[u8]) -> io::Result<()> {
    #[cfg(test)]
    if world::is_active() {
        return world::write_stdout(data);
    }
    plain(io::stdout())?.write_all(data)
}

pub fn write_stderr(data: &[u8]) -> io::Result<()> {
    #[cfg(test)]
    if world::is_active() {
        return world::write_stderr(data);
    }
    plain(io::stderr())?.write_all(data)
}

/// Prints a message. There is nowhere to report a failure.
pub fn warn(message: &str) {
    #[cfg(test)]
    if world::is_active() {
        return world::warn(message);
    }
    eprintln!("hsed: {message}");
}

pub fn posixly_correct() -> bool {
    #[cfg(test)]
    if world::is_active() {
        return world::posixly_correct();
    }
    std::env::var_os("POSIXLY_CORRECT").is_some()
}

/// Where a file named by the user is.
pub fn path(name: impl AsRef<Path>) -> PathBuf {
    #[cfg(test)]
    if world::is_active() {
        return world::path(name.as_ref());
    }
    name.as_ref().to_path_buf()
}

// ---- Steps of an in-place edit ----

#[cfg(test)]
fn step(s: world::Step) -> io::Result<()> {
    world::step(s)
}

pub fn permissions(name: &Path) -> io::Result<(fs::Metadata, u32)> {
    let meta = fs::metadata(path(name))?;
    let mode = meta.permissions().mode();
    #[cfg(test)]
    let mode = world::stat_mode().unwrap_or(mode);
    Ok((meta, mode))
}

pub fn create_temp(name: &Path) -> io::Result<File> {
    let f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path(name))?;
    #[cfg(test)]
    step(world::Step::Create(name))?;
    Ok(f)
}

/// A refused chmod is not an error.
pub fn chmod_temp(f: &File, mode: u32) {
    #[cfg(test)]
    world::note_chmod(mode);
    let _ = f.set_permissions(PermissionsExt::from_mode(mode));
}

pub fn write_temp(f: &mut File, data: &[u8]) -> io::Result<()> {
    #[cfg(test)]
    step(world::Step::Write(data))?;
    f.write_all(data)
}

pub fn sync_temp(f: &File) -> io::Result<()> {
    #[cfg(test)]
    step(world::Step::Sync)?;
    f.sync_all()
}

/// Closes a file and reports what `File`'s destructor would swallow.
pub fn close_temp(f: File) -> io::Result<()> {
    // SAFETY: the descriptor was just taken out of `f`, so nothing else closes it.
    if unsafe { libc::close(f.into_raw_fd()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    #[cfg(test)]
    step(world::Step::Close)?;
    Ok(())
}

pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(test)]
    step(world::Step::Rename(from, to))?;
    fs::rename(path(from), path(to))
}

pub fn sync_dir(dir: &Path) -> io::Result<()> {
    #[cfg(test)]
    step(world::Step::SyncDir(dir))?;
    match File::open(path(dir))?.sync_all() {
        // Some file systems cannot sync a directory at all.
        Err(e) if matches!(e.raw_os_error(), Some(libc::EINVAL | libc::ENOTSUP)) => Ok(()),
        r => r,
    }
}

pub fn remove(name: &Path) {
    let _ = fs::remove_file(path(name));
    #[cfg(test)]
    let _ = step(world::Step::Remove(name));
}
