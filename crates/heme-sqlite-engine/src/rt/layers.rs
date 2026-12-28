//! Swappable file calls and test services, Blood's `provide` for the upstream tests.
//!
//! A provider sees the services that were in scope where it was provided, so
//! one that forwards a call reaches what it wraps.
//!
//! Files, standard output and the clock are services of `heme-rt`. A layer of a test stands in front of
//! them as [`Front`], which hands on every call that the layer does not define.

use super::Bytes;
use super::fs::{self, DirEntry, Fd, FlockMode, IoError, OpenHow, Stat, SyncMode};
use super::shm::SharedReadMap;
use heme_rt::OsPath;
use heme_rt::Str;
use heme_rt::service::Inherited;
use std::any::Any;
use std::cell::RefCell;
use std::marker::PhantomData;
use std::ops::Deref;
use std::rc::Rc;
use std::sync::Arc;

/// Names a service, whose providers implement the trait `T`.
pub struct Service<T: ?Sized>(PhantomData<fn(&T)>);

impl<T: ?Sized> Service<T> {
    #[allow(clippy::new_without_default, reason = "only used in statics")]
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

type Scope = Option<Rc<Node>>;

/// One provider, and the scope around it.
struct Node {
    /// An `Rc<T>` for the service trait `T`.
    item: Box<dyn Any>,
    outer: Scope,
    /// The services of `heme-rt` that were in scope around it.
    around: Inherited,
}

thread_local! {
    static SCOPE: RefCell<Scope> = const { RefCell::new(None) };
}

/// Puts the previous scope back when dropped.
#[must_use]
pub struct Provided(Scope);

impl Drop for Provided {
    fn drop(&mut self) {
        SCOPE.replace(self.0.take());
    }
}

/// Install `item` until the answer is dropped.
pub fn provide<T: ?Sized + 'static>(_service: &Service<T>, item: Rc<T>) -> Provided {
    let outer = SCOPE.with_borrow(Clone::clone);
    let node = Node {
        item: Box::new(item),
        outer: outer.clone(),
        around: heme_rt::service::inherit(),
    };
    Provided(SCOPE.replace(Some(Rc::new(node))).or(outer))
}

/// Install a file layer of a test in front of the files in scope.
pub fn provide_fs(item: Rc<dyn FsLayer>) -> (heme_rt::service::Provided, Provided) {
    let ours = provide(&FS, item);
    (heme_rt::sys::FS.provide(Arc::new(Front)), ours)
}

/// The provider a call runs. Dropping it ends the call.
pub struct Active<T: ?Sized> {
    item: Rc<T>,
    _scope: Provided,
    _around: heme_rt::service::Provided,
}

impl<T: ?Sized> Deref for Active<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.item
    }
}

/// The innermost provider in scope, if any.
pub fn active<T: ?Sized + 'static>(_service: &Service<T>) -> Option<Active<T>> {
    let mut at = SCOPE.with_borrow(Clone::clone);
    while let Some(node) = at {
        if let Some(item) = node.item.downcast_ref::<Rc<T>>() {
            let item = Rc::clone(item);
            return Some(Active {
                item,
                _around: node.around.enter(),
                _scope: Provided(SCOPE.replace(node.outer.clone())),
            });
        }
        at = node.outer.clone();
    }
    None
}

/// The innermost provider of a service the test must have provided.
pub fn service<T: ?Sized + 'static>(key: &Service<T>) -> Active<T> {
    active(key).expect("the test provides this service")
}

/// `std.sys.Fs` as the tests replace it. A call it does not define goes on
/// to the file system below.
pub trait FsLayer {
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        fs::open(path, how)
    }
    fn open_mode_os(&self, path: &str, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        fs::open_mode_os(path, how, mode)
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        fs::close(fd)
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        fs::stat(path)
    }
    fn stat_follow_os(&self, path: &str) -> Result<Stat, IoError> {
        fs::stat_follow(path)
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        fs::stat_fd(fd)
    }
    fn read_at(&self, fd: Fd, at: u64, n: u64, dst: &mut Bytes) -> Result<u64, IoError> {
        fs::read_at(fd, at, n, dst)
    }
    fn write_at(&self, fd: Fd, at: u64, src: &[u8]) -> Result<u64, IoError> {
        fs::write_at(fd, at, src)
    }
    fn write_all(&self, fd: Fd, src: &[u8]) -> Result<(), IoError> {
        fs::write_all(fd, src)
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        fs::truncate(fd, len)
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        fs::sync(fd, how)
    }
    fn sync_dir_os(&self, dir: &str) -> Result<(), IoError> {
        fs::sync_dir_os(dir)
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        fs::lock(fd, how)
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        fs::remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        fs::rename(from, to)
    }
    fn link_os(&self, from: &str, to: &str) -> Result<(), IoError> {
        fs::link_os(from, to)
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        fs::exists(path)
    }
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        fs::read(path)
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        fs::write(path, bytes)
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        fs::make_dir_all(path)
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        fs::list(dir)
    }
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        fs::temp_seed(leaf)
    }
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        super::shm::map_shm_ro(fd)
    }
}

pub static FS: Service<dyn FsLayer> = Service::new();

/// The innermost layer of a test, as a file system of `heme-rt`.
struct Front;

fn layer() -> Active<dyn FsLayer> {
    service(&FS)
}
fn text(path: &OsPath) -> Str {
    Str::from_utf8(path.raw.clone()).expect("the paths of the engine are text")
}

impl heme_rt::sys::Fs for Front {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        layer().read(path)
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        layer().write(path, bytes)
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        layer().list(dir)
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        layer().stat(path)
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        layer().stat_fd(fd)
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        layer().remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        layer().rename(from, to)
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        layer().exists(path)
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        layer().make_dir_all(path)
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        layer().open(path, how)
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        layer().write_all(fd, bytes)
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        layer().sync(fd, how)
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        layer().lock(fd, how)
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        layer().read_at(fd, at, len, into)
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        layer().write_at(fd, at, bytes)
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        layer().truncate(fd, len)
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        layer().close(fd)
    }
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        layer().mmap_shm_ro_fd(fd)
    }
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        layer().temp_seed(leaf)
    }
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        layer().open_mode_os(&text(path), how, mode)
    }
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        layer().stat(&text(path))
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        layer().stat_follow_os(&text(path))
    }
    fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        layer().link_os(&text(from), &text(to))
    }
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        layer().sync_dir_os(&text(dir))
    }
    // What the engine never calls while a layer of a test is in scope.
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        layer().stat_fd(fd).map(|st| st.len)
    }
}
