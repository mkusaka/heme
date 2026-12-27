//! Translated from `std.os.DirPinPool`.
pub use crate::made::types::*;
use crate::os::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/fd/pin_pool.blood
#[cfg(test)]
impl DirPinPool {
    /// Closes all remaining pinned descriptors and consumes linear `pool`.
    pub fn close(self) {
        let inner: DirPinInner = rt::os::unwrap_pin_pool(self);
        for i in 0..inner.slots.len() as u64 {
            let fd: i32 = inner.slots[i as usize].raw_fd;
            if (inner.slots[i as usize].refs > 0 || inner.slots[i as usize].inflight > 0) && fd >= 0
            {
                rt::os::close_quiet(rt::wrap_fd_raw(fd));
            }
        }
    }
}

// std/os/fd/pin_pool.blood
#[cfg(test)]
impl DirPinPool {
    /// Zero-copy `fstatat(2)` relative to `pin` directly out of NUL-terminated `buf[off..off + len]`.
    pub fn fstatat_in(
        &self,
        pin: DirPin,
        buf: &Bytes,
        off: u64,
        len: u64,
        st: &mut CStat,
        flags: i32,
    ) -> Result<(), Errno> {
        let p: RawCPath = rt::cpath_in_bytes(buf, off, len)?;
        let raw_dir: i32 = rt::acquire_pin_raw(self, pin)?;
        let end_1__ = 'defer_1: {
            match rt::fstatat_cpath_raw(raw_dir, p, st, flags) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e),
            };
            rt::check_cpath_nul(buf, off, len)
        };
        rt::release_inflight_pin(self, pin);
        end_1__
    }
}

// std/os/fd/pin_pool.blood
#[cfg(test)]
impl DirPinPool {
    /// Creates a `DirPinPool` allowing at most `budget` simultaneously open parent descriptors.
    pub fn new(budget: u32) -> DirPinPool {
        rt::os::mk_pin_pool(budget)
    }
}

// std/os/fd/pin_pool.blood
#[cfg(test)]
impl DirPinPool {
    /// Zero-copy `openat(2)` (`O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`) relative to `pin`
    /// directly out of NUL-terminated `buf[off..off + len]`.
    pub fn open_dir_at_nofollow_in(
        &self,
        pin: DirPin,
        buf: &Bytes,
        off: u64,
        len: u64,
    ) -> Result<DirFd, Errno> {
        let p: RawCPath = rt::cpath_in_bytes(buf, off, len)?;
        let raw_dir: i32 = rt::acquire_pin_raw(self, pin)?;
        let end_1__ = 'defer_1: {
            Ok(rt::wrap_dir_fd_raw(
                match rt::open_raw_at_cpath(
                    raw_dir,
                    buf,
                    off,
                    len,
                    p,
                    rt::os::O_RDONLY | rt::os::o_directory() | rt::os::o_nofollow(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                },
            ))
        };
        rt::release_inflight_pin(self, pin);
        end_1__
    }
}

// std/os/fd/pin_pool.blood
#[cfg(test)]
impl DirPinPool {
    /// Consumes `dir`: pins it with `refs` outstanding child references when `refs > 0` and
    /// `pool.pinned < pool.budget`, otherwise closes `dir` quietly and returns `None`.
    pub fn pin_or_close(&self, dir: DirFd, refs: u32) -> Option<DirPin> {
        let raw_fd: i32 = rt::unwrap_dir_fd_raw(dir);
        if refs == 0 {
            rt::os::close_quiet(rt::wrap_fd_raw(raw_fd));
            return None;
        }
        let pinned_opt: Option<DirPin> = rt::sure(rt::os::pin_pool_cell(self).with(
            |st: &mut DirPinInner| -> Result<_, std::convert::Infallible> {
                if st.pinned >= st.budget {
                    return Ok(None);
                }
                st.pinned += 1;
                if !st.free_list.is_empty() {
                    let idx: u32 = match st.free_list.pop().ok_or(NotFound {}) {
                        Ok(v) => v,
                        Err(NotFound {}) => 0,
                    };
                    let i: u64 = idx as u64;
                    let gen_: u32 = st.slots[i as usize].gen_;
                    st.slots[i as usize].raw_fd = raw_fd;
                    st.slots[i as usize].refs = refs;
                    st.slots[i as usize].inflight = 0;
                    Ok(Some(rt::os::mk_dir_pin(st.pool_id, idx, gen_)))
                } else {
                    let idx: u32 = st.slots.len() as u64 as u32;
                    st.slots.push(DirPinSlot {
                        raw_fd,
                        refs,
                        inflight: 0,
                        gen_: 1,
                    });
                    Ok(Some(rt::os::mk_dir_pin(st.pool_id, idx, 1)))
                }
            },
        ));
        if matches!(pinned_opt, None) {
            rt::os::close_quiet(rt::wrap_fd_raw(raw_fd));
        }
        pinned_opt
    }
}

// std/os/fd/pin_pool.blood
#[cfg(test)]
impl DirPinPool {
    /// Number of currently open pinned descriptors in `pool`.
    pub fn pinned_count(&self) -> u32 {
        rt::sure(
            rt::os::pin_pool_cell(self).with(
                |st: &mut DirPinInner| -> Result<_, std::convert::Infallible> { Ok(st.pinned) },
            ),
        )
    }
}

// std/os/fd/pin_pool.blood
#[cfg(test)]
impl DirPinPool {
    /// Releases one external reference to `pin`, closing the underlying `DirFd` once both external
    /// `refs` and any in-flight descriptor syscalls reach `0`.
    pub fn release(&self, pin: DirPin) {
        let to_close: i32 = rt::sure(rt::os::pin_pool_cell(self).with(
            |st: &mut DirPinInner| -> Result<_, std::convert::Infallible> {
                let pid: u64 = rt::os::dir_pin_pool_id(pin);
                if pid == 0 || pid != st.pool_id {
                    return Ok(-1);
                }
                let slot_u32: u32 = rt::os::dir_pin_slot(pin);
                let idx: u64 = slot_u32 as u64;
                if idx >= st.slots.len() as u64 {
                    return Ok(-1);
                }
                let s: DirPinSlot = st.slots[idx as usize];
                if s.refs == 0 || s.gen_ != rt::os::dir_pin_gen(pin) {
                    return Ok(-1);
                }
                let next_refs: u32 = s.refs - 1;
                st.slots[idx as usize].refs = next_refs;
                if next_refs == 0 && s.inflight == 0 {
                    Ok(rt::retire_pin_slot_inner(st, slot_u32, idx))
                } else {
                    Ok(-1)
                }
            },
        ));
        if to_close >= 0 {
            rt::os::close_quiet(rt::wrap_fd_raw(to_close));
        }
    }
}

// std/os/fd/pin_pool.blood
#[cfg(test)]
impl DirPinPool {
    /// Zero-copy Linux `statx(2)` relative to `pin` directly out of NUL-terminated `buf[off..off + len]`.
    pub fn statx_in(
        &self,
        pin: DirPin,
        buf: &Bytes,
        off: u64,
        len: u64,
        flags: i32,
        mask: u32,
        stx: &mut StatxBuf,
    ) -> Result<(), Errno> {
        let p: RawCPath = rt::cpath_in_bytes(buf, off, len)?;
        let raw_dir: i32 = rt::acquire_pin_raw(self, pin)?;
        let end_1__ = 'defer_1: {
            match rt::statx_cpath_raw(raw_dir, p, flags, mask, stx) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e),
            };
            rt::check_cpath_nul(buf, off, len)
        };
        rt::release_inflight_pin(self, pin);
        end_1__
    }
}
