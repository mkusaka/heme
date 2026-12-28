use crate::threads::translated::*;

pub(crate) const SHARED_MAX_COUNT: u64 = 4611686018427387904;

pub(crate) fn shared_check_live(ok: bool) {
    assert!(ok, "std.sync.shared_check_live");
}

/// Where `T` starts in its aligned box: past the count word, rounded up to its alignment.
/// This is the one definition of `Shared<T>`'s payload offset: the box allocators here and in
/// `std.rt` use it at run time, and `compiler/llvm/llvm_type_glue.blood` calls it at compile time
/// for the drop glue's payload `getelementptr`, so a box's payload can never move in one place only.
#[inline]
pub fn shared_off_for(align: u64) -> u64 {
    if align > SHARED_BOX_COUNT {
        align
    } else {
        SHARED_BOX_COUNT
    }
}

pub(crate) fn shared_alloc_box(off: u64, size: u64) -> Boxed {
    let bytes = off + size;
    let n = if bytes < 8 { 8u64 } else { bytes };
    // SAFETY: `shared_alloc_box` gave this many bytes with room for the count, or 0.
    let ptr: Boxed = unsafe { Boxed::at(os::alloc(n, off)) };
    shared_check_live(!ptr.is_none());
    ptr.count().store(1, rt::sync::Ordering::Relaxed);
    ptr
}

#[inline]
pub(crate) fn shared_inc(ptr: Boxed) -> Boxed {
    let prev = ptr.count().fetch_add(1, rt::sync::Ordering::Relaxed);
    shared_check_live(prev > 0 && prev < SHARED_MAX_COUNT);
    ptr
}

#[inline]
pub(crate) fn shared_dec(ptr: Boxed) -> bool {
    let prev = ptr.count().fetch_sub(1, rt::sync::Ordering::Release);
    shared_check_live(prev > 0);
    if prev != 1 {
        return false;
    }
    // Zero is in every prior holder's release sequence. Acquire it before teardown
    // with a load, since ThreadSanitizer doesn't model standalone fences.
    let _ = ptr.count().load(rt::sync::Ordering::Acquire);
    true
}

pub(crate) fn shared_try_claim(ptr: Boxed) -> bool {
    let (_, won) = ptr.count().compare_exchange(
        1,
        0,
        rt::sync::Ordering::Acquire,
        rt::sync::Ordering::Relaxed,
    );
    won
}

impl<T> Shared<T> {
    pub fn new(value: T) -> Shared<T>
    where
        T: Portable + Shareable,
    {
        let off = shared_off_for(std::mem::align_of::<T>() as u64);
        let size = std::mem::size_of::<T>() as u64;
        let ptr: Boxed = shared_alloc_box(off, size);
        // SAFETY: the box was just made with room for the value at this place, and nobody else knows it.
        unsafe { ptr.put(off, value) };
        shared_retire_range_at(ptr.addr() + off, size);
        Shared::of(ptr)
    }
}

impl<T> Shared<T> {
    pub fn share(&self) -> Shared<T>
    where
        T: Portable + Shareable,
    {
        Shared::of(shared_inc(self.ptr))
    }
}

impl<T> Shared<T> {
    pub fn strong_count(&self) -> u64
    where
        T: Portable + Shareable,
    {
        self.ptr.count().load(rt::sync::Ordering::Acquire)
    }
}

impl<T> Shared<T> {
    /// Borrows `T` in place for `f` (zero copies, zero COW, `T` stays at its heap address).
    /// `from { f }` rejects views borrowed from `T` escaping the closure at check time.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R
    where
        T: Portable + Shareable,
    {
        // SAFETY: the handle in hand keeps the count above 0, or was the last one and the box is not freed yet.
        let v = unsafe {
            self.ptr
                .view::<T>(shared_off_for(std::mem::align_of::<T>() as u64))
        };
        f(v)
    }
}

impl<T> Shared<T> {
    pub fn try_unwrap(self) -> Result<T, Shared<T>>
    where
        T: Portable + Shareable,
    {
        let ptr: Boxed = self.ptr;
        if !shared_try_claim(ptr) {
            return Err(Shared::of(ptr));
        }
        let off = shared_off_for(std::mem::align_of::<T>() as u64);
        shared_retire_range_at(ptr.addr() + off, std::mem::size_of::<T>() as u64);
        // SAFETY: the count went from 1 to 0 here, so this handle was the last one, and nobody looks at the value again.
        let val: T = unsafe { ptr.take::<T>(off) };
        // SAFETY: the count is 0 and the value is out: this was the last use of the box.
        unsafe { os::free(ptr.addr(), off) };
        Ok(val)
    }
}

impl<T> Shared<T> {
    pub fn release(self)
    where
        T: Portable + Shareable,
    {
        let ptr: Boxed = self.ptr;
        if shared_dec(ptr) {
            let off = shared_off_for(std::mem::align_of::<T>() as u64);
            shared_retire_range_at(ptr.addr() + off, std::mem::size_of::<T>() as u64);
            // SAFETY: the count went from 1 to 0 here, so this handle was the last one, and nobody looks at the value again.
            let _val: T = unsafe { ptr.take::<T>(off) };
            // SAFETY: the count is 0 and the value is out: this was the last use of the box.
            unsafe { os::free(ptr.addr(), off) };
        }
    }
}

impl<T> Shared<T> {
    /// Releases one reference to `s`; on the last reference (`1 -> 0`), loads the owned `T`, frees
    /// the `Shared` box, and passes `move val` to `drop_value` so linear payloads (`?Discard`) are
    /// explicitly disposed.
    pub fn release_with(self, drop_value: impl FnOnce(T))
    where
        T: Portable + Shareable,
    {
        let ptr: Boxed = self.ptr;
        if shared_dec(ptr) {
            let off = shared_off_for(std::mem::align_of::<T>() as u64);
            shared_retire_range_at(ptr.addr() + off, std::mem::size_of::<T>() as u64);
            // SAFETY: the count went from 1 to 0 here, so this handle was the last one, and nobody looks at the value again.
            let val: T = unsafe { ptr.take::<T>(off) };
            // SAFETY: the count is 0 and the value is out: this was the last use of the box.
            unsafe { os::free(ptr.addr(), off) };
            drop_value(val);
        }
    }
}

/// Retires raw-address lockdep nodes inside `[base, base + size)` when lockdep is active so
/// `Shared<T>` payloads holding raw `std.rt.mutex_lock_at` locks do not leave stale address
/// ordering on slab reuse. Does not match `LOCKDEP_ID_TAG | id` keys used by movable `Mutex<T>`
/// fields (which lack type metadata here, never alias on slab reuse, and are retired by
/// `Mutex.into_inner` or [[shared_retire_mutex_at]]; abandoning one on an `@export` trap unwind
/// without calling `Mutex.into_inner` leaves its tagged node unretired).
#[inline]
pub(crate) fn shared_retire_range_at(base: u64, size: u64) {
    if os::lockdep_maybe_retire() {
        os::lockdep_retire_range_if_ready(base, size);
    }
}

/// Retires the in-place heap `Mutex<T>.state` address of a `Shared<Mutex<T>>` box when lockdep
/// is active so slab reuse of the box never inherits stale lock ordering from a prior instance.
#[inline]
pub(crate) fn shared_retire_mutex_at<T: Portable>(ptr: Boxed, off: u64) {
    if os::lockdep_maybe_retire() {
        // SAFETY: the handle in hand keeps the count above 0, or was the last one and the box is not freed yet.
        let v = unsafe { ptr.view::<Mutex<T>>(off) };
        let id_a = mutex_id_addr::<T>(v);
        let id = id_a.swap(0, rt::sync::Ordering::AcqRel);
        if id != 0 {
            os::lockdep_retire_if_ready(LOCKDEP_ID_TAG | id as u64);
        }
    }
}

impl<T> Shared<Mutex<T>> {
    /// Specialized `Shared<Mutex<T>>` surface (`T: ?Discard + std.Portable`).
    pub fn new_mutex(value: T) -> Shared<Mutex<T>>
    where
        T: Portable,
    {
        let off = shared_off_for(std::mem::align_of::<Mutex<T>>() as u64);
        let ptr: Boxed = shared_alloc_box(off, std::mem::size_of::<Mutex<T>>() as u64);
        // SAFETY: the box was just made with room for the value at this place, and nobody else knows it.
        unsafe { ptr.put(off, Mutex::<T>::new(value)) };
        shared_retire_mutex_at::<T>(ptr, off);
        Shared::of(ptr)
    }
}

impl<T> Shared<Mutex<T>> {
    /// Lends `T` under the box's mutex inline, forwarding callback `fails` to the enclosing scope: the value is written back and the mutex
    /// unlocked on every exit, so a failing closure cannot leave a stale value or a held lock.
    #[inline]
    pub fn with_mutex<E, R>(&self, f: impl FnOnce(&mut T) -> Result<R, E>) -> Result<R, E>
    where
        T: Portable,
    {
        // SAFETY: the handle in hand keeps the count above 0, or was the last one and the box is not freed yet.
        let v = unsafe {
            self.ptr
                .view::<Mutex<T>>(shared_off_for(std::mem::align_of::<Mutex<T>>() as u64))
        };
        let (sa, oa, va, ia) = mutex_addrs_id::<T>(v);
        mutex_lock_impl(&sa, &oa, os::address(ia), true);
        let end_1__ = {
            let node = mutex_unwind_blank();
            let tok = mutex_unwind_link(&node, &sa, &oa);
            let end_2__ = {
                // SAFETY: this thread holds the lock, so nobody else is at the value until it is let go.
                let val = unsafe { va.lent() };
                f(val)
            };
            mutex_unwind_leave(tok);
            end_2__
        };
        mutex_unlock_impl(&sa, &oa, os::address(ia));
        end_1__
    }
}

impl<T> Shared<Mutex<T>> {
    /// Non-blocking inline variant of [[Shared.with_mutex]]: returns `None` immediately when held, or
    /// runs `f` inline (forwarding `fails`) with guaranteed
    /// write-back and unlock on every exit.
    #[inline]
    pub fn try_with_mutex<E, R>(
        &self,
        f: impl FnOnce(&mut T) -> Result<R, E>,
    ) -> Result<Option<R>, E>
    where
        T: Portable,
    {
        // SAFETY: the handle in hand keeps the count above 0, or was the last one and the box is not freed yet.
        let v = unsafe {
            self.ptr
                .view::<Mutex<T>>(shared_off_for(std::mem::align_of::<Mutex<T>>() as u64))
        };
        let (sa, oa, va, ia) = mutex_addrs_id::<T>(v);
        if !mutex_try_lock_impl(&sa, &oa, os::address(ia), true) {
            // Busy under a live holder is `None`; a poisoned cell is unrecoverable, so trap here rather
            // than report `None` forever over a value that may be moved out.
            mutex_trap_unrecoverable(mutex_is_poisoned_state(
                sa.load(rt::sync::Ordering::Acquire),
            ));
            return Ok(None);
        }
        let end_3__ = {
            let node = mutex_unwind_blank();
            let tok = mutex_unwind_link(&node, &sa, &oa);
            let end_4__ = 'defer_4: {
                // SAFETY: this thread holds the lock, so nobody else is at the value until it is let go.
                let val = unsafe { va.lent() };
                Ok(Some(match f(val) {
                    Ok(v) => v,
                    Err(e) => break 'defer_4 Err(e),
                }))
            };
            mutex_unwind_leave(tok);
            end_4__
        };
        mutex_unlock_impl(&sa, &oa, os::address(ia));
        end_3__
    }
}

/// Frees the aligned `Shared<Mutex<T>>` box when `st` is poisoned (`MUTEX_POISONED`)
/// without reading the possibly moved-out `T` bytes.
pub(crate) fn shared_reclaim_poisoned_mutex_box(ptr: Boxed, off: u64, st: u32) -> bool {
    if mutex_is_poisoned_state(st) {
        // SAFETY: the count is 0 and the value is out: this was the last use of the box.
        unsafe { os::free(ptr.addr(), off) };
        true
    } else {
        false
    }
}

/// Retires the in-place lockdep node and delegates to [[shared_reclaim_poisoned_mutex_box]] when
/// `st` is poisoned.
#[inline]
pub(crate) fn shared_reclaim_poisoned_mutex_at<T: Portable>(ptr: Boxed, off: u64, st: u32) -> bool {
    if mutex_is_poisoned_state(st) {
        shared_retire_mutex_at::<T>(ptr, off);
    }
    shared_reclaim_poisoned_mutex_box(ptr, off, st)
}

impl<T> Shared<Mutex<T>> {
    pub fn try_unwrap_mutex(self) -> Result<T, Shared<Mutex<T>>>
    where
        T: Portable,
    {
        let ptr: Boxed = self.ptr;
        if !shared_try_claim(ptr) {
            return Err(Shared::of(ptr));
        }
        let off = shared_off_for(std::mem::align_of::<Mutex<T>>() as u64);
        // SAFETY: the handle in hand keeps the count above 0, or was the last one and the box is not freed yet.
        let v = unsafe { ptr.view::<Mutex<T>>(off) };
        let st = mutex_state_load::<T>(v);
        let _ = shared_reclaim_poisoned_mutex_at::<T>(ptr, off, st);
        mutex_trap_unrecoverable(st != MUTEX_UNLOCKED);
        shared_retire_mutex_at::<T>(ptr, off);
        // SAFETY: the count went from 1 to 0 here, so this handle was the last one, and nobody looks at the value again.
        let m: Mutex<T> = unsafe { ptr.take::<Mutex<T>>(off) };
        // SAFETY: the count is 0 and the value is out: this was the last use of the box.
        unsafe { os::free(ptr.addr(), off) };
        Ok(Mutex::<T>::into_inner(m))
    }
}

impl<T> Shared<Mutex<T>> {
    /// Releases one reference to `s`; on the last reference (`1 -> 0`), reclaims a poisoned box
    /// without reading or dropping `T`, traps if a live lock is still held, and otherwise unwraps `T`,
    /// drops it, and frees the box. For linear `T` (`?Discard`), use [[Shared.release_mutex_with]].
    pub fn release_mutex(self)
    where
        T: Portable,
    {
        let ptr: Boxed = self.ptr;
        if shared_dec(ptr) {
            let off = shared_off_for(std::mem::align_of::<Mutex<T>>() as u64);
            // SAFETY: the handle in hand keeps the count above 0, or was the last one and the box is not freed yet.
            let v = unsafe { ptr.view::<Mutex<T>>(off) };
            let st = mutex_state_load::<T>(v);
            // `T` may be moved out: retire lockdep and drop the box, never its stale bytes.
            if shared_reclaim_poisoned_mutex_at::<T>(ptr, off, st) {
                return;
            }
            // The last reference cannot legally be released while another holder is inside
            // `with_mutex` (that holder owns a reference of its own), so a live lock here means a
            // leaked handle: trap instead of reading or freeing a cell that section still owns.
            mutex_trap_unrecoverable(st != MUTEX_UNLOCKED);
            shared_retire_mutex_at::<T>(ptr, off);
            // SAFETY: the count went from 1 to 0 here, so this handle was the last one, and nobody looks at the value again.
            let m: Mutex<T> = unsafe { ptr.take::<Mutex<T>>(off) };
            let _val: T = Mutex::<T>::into_inner(m);
            // SAFETY: the count is 0 and the value is out: this was the last use of the box.
            unsafe { os::free(ptr.addr(), off) };
        }
    }
}

impl<T> Shared<Mutex<T>> {
    /// Releases one reference to `s`; on the last reference (`1 -> 0`), frees the `Shared` box without
    /// reading `T` or calling `drop_value` when the mutex is poisoned, traps if a live lock is still
    /// held, and otherwise unwraps `T`, frees the box, and passes `move val` to `drop_value` so linear
    /// payloads (`?Discard`) are explicitly disposed.
    pub fn release_mutex_with(self, drop_value: impl FnOnce(T))
    where
        T: Portable,
    {
        let ptr: Boxed = self.ptr;
        if shared_dec(ptr) {
            let off = shared_off_for(std::mem::align_of::<Mutex<T>>() as u64);
            // SAFETY: the handle in hand keeps the count above 0, or was the last one and the box is not freed yet.
            let v = unsafe { ptr.view::<Mutex<T>>(off) };
            let st = mutex_state_load::<T>(v);
            // `T` may be moved out: retire lockdep and drop the box, never its stale bytes, and skip `drop_value`.
            if shared_reclaim_poisoned_mutex_at::<T>(ptr, off, st) {
                return;
            }
            // The last reference cannot legally be released while another holder is inside
            // `with_mutex` (that holder owns a reference of its own), so a live lock here means a
            // leaked handle: trap instead of reading or freeing a cell that section still owns.
            mutex_trap_unrecoverable(st != MUTEX_UNLOCKED);
            shared_retire_mutex_at::<T>(ptr, off);
            // SAFETY: the count went from 1 to 0 here, so this handle was the last one, and nobody looks at the value again.
            let m: Mutex<T> = unsafe { ptr.take::<Mutex<T>>(off) };
            let val: T = Mutex::<T>::into_inner(m);
            // SAFETY: the count is 0 and the value is out: this was the last use of the box.
            unsafe { os::free(ptr.addr(), off) };
            drop_value(val);
        }
    }
}

pub(crate) fn shared_atomic_box<T: Prim + Portable + Shareable>(init: &T) -> Boxed {
    let off = shared_off_for(std::mem::align_of::<Atomic<T>>() as u64);
    let ptr: Boxed = shared_alloc_box(off, std::mem::size_of::<Atomic<T>>() as u64);
    // SAFETY: the box was just made with room for the value at this place, and nobody else knows it.
    unsafe { ptr.put(off, Atomic::<T>::new(init.clone())) };
    ptr
}

pub(crate) fn shared_atomic_take<T: Prim + Portable + Shareable>(ptr: Boxed) -> T {
    let off = shared_off_for(std::mem::align_of::<Atomic<T>>() as u64);
    // SAFETY: the count went from 1 to 0 here, so this handle was the last one, and nobody looks at the value again.
    let a: Atomic<T> = unsafe { ptr.take::<Atomic<T>>(off) };
    // SAFETY: the count is 0 and the value is out: this was the last use of the box.
    unsafe { os::free(ptr.addr(), off) };
    Atomic::into_inner(a)
}

impl<T: Prim> Shared<Atomic<T>> {
    /// Allocates a refcounted atomic box (`{ count: u64, [pad], Atomic<T> }`) for any supported
    /// atomic width (`u8`/`i8`/`u16`/`i16`/`u32`/`i32`/`u64`/`i64`/`bool`).
    pub fn new_atomic(init: &T) -> Shared<Atomic<T>>
    where
        T: Prim + Portable + Shareable,
    {
        Shared::of(shared_atomic_box::<T>(init))
    }
}

impl<T: Prim> Shared<Atomic<T>> {
    /// Claims the sole reference to a `Shared<Atomic<T>>`, unwrapping the inner `T` on success or
    /// returning the handle intact when other references still exist.
    pub fn try_unwrap_atomic(self) -> Result<T, Shared<Atomic<T>>>
    where
        T: Prim + Portable + Shareable,
    {
        let ptr: Boxed = self.ptr;
        if !shared_try_claim(ptr) {
            return Err(Shared::of(ptr));
        }
        Ok(shared_atomic_take::<T>(ptr))
    }
}

impl<T: Prim> Shared<Atomic<T>> {
    /// Releases one reference to a `Shared<Atomic<T>>`, freeing the box on the last reference (`1 -> 0`).
    pub fn release_atomic(self)
    where
        T: Prim + Portable + Shareable,
    {
        let ptr: Boxed = self.ptr;
        if shared_dec(ptr) {
            let _val: T = shared_atomic_take::<T>(ptr);
        }
    }
}

/// The boxed atomic's address (std realm): CAS/load/store without a lock.
pub fn shared_atomic_addr<T: Prim>(s: &Shared<Atomic<T>>) -> u64 {
    // SAFETY: the handle in hand keeps the count above 0, or was the last one and the box is not freed yet.
    let v = unsafe {
        s.ptr
            .view::<Atomic<T>>(shared_off_for(std::mem::align_of::<Atomic<T>>() as u64))
    };
    os::address(v)
}

pub(crate) fn shared_ptr_of<T>(s: &Shared<T>) -> Boxed {
    s.ptr
}

pub(crate) fn shared_from_raw<T>(raw: Boxed) -> Shared<T> {
    Shared::of(shared_inc(raw))
}

pub(crate) fn shared_alias_raw<T>(raw: Boxed) -> Shared<T> {
    Shared::of(raw)
}

/// Std-realm raw address bridge for `par_map` workers (Law S3/S4: sealed from `Realm.User`).
pub fn shared_raw_ptr<T: Portable + Shareable>(s: &Shared<T>) -> Boxed {
    shared_ptr_of::<T>(s)
}

pub fn shared_clone_at<T: Portable + Shareable>(raw: Boxed) -> Shared<T> {
    shared_from_raw::<T>(raw)
}

/// Borrows the payload at `raw` without touching the refcount (std realm). The caller must
/// hold a live `Shared<T>` for `raw` across the call, e.g. one pinned per worker round.
pub fn shared_with_at<T: Portable + Shareable, R>(raw: Boxed, f: impl FnOnce(&T) -> R) -> R {
    shared_check_live(!raw.is_none());
    let s = shared_alias_raw::<T>(raw);
    // SAFETY: the handle in hand keeps the count above 0, or was the last one and the box is not freed yet.
    let v = unsafe { raw.view::<T>(shared_off_for(std::mem::align_of::<T>() as u64)) };
    let out = f(v);
    let _ = s.ptr;
    out
}

pub fn shared_mutex_raw_ptr<T: Portable>(s: &Shared<Mutex<T>>) -> Boxed {
    shared_ptr_of::<Mutex<T>>(s)
}

pub fn shared_mutex_clone_at<T: Portable>(raw: Boxed) -> Shared<Mutex<T>> {
    shared_from_raw::<Mutex<T>>(raw)
}
