//! Swappable file calls and test services, Blood's `provide` for the upstream tests.
//!
//! A provider sees the services that were in scope where it was provided, so
//! one that forwards a call reaches what it wraps.

use super::Bytes;
use super::fs::{self, DirEntry, Fd, FlockMode, IoError, OpenHow, Stat, SyncMode};
use super::shm::SharedReadMap;
use std::any::Any;
use std::cell::RefCell;
use std::marker::PhantomData;
use std::ops::Deref;
use std::rc::Rc;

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
    };
    Provided(SCOPE.replace(Some(Rc::new(node))).or(outer))
}

/// The provider a call runs. Dropping it ends the call.
pub struct Active<T: ?Sized> {
    item: Rc<T>,
    _scope: Provided,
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
    /// Whether descriptors are real, so the kernel can map them.
    fn native(&self) -> bool {
        fs::native()
    }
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
    fn write(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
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
        SharedReadMap::map(fd)
    }
}

pub static FS: Service<dyn FsLayer> = Service::new();

pub(super) fn fs_layer() -> Option<Active<dyn FsLayer>> {
    active(&FS)
}
