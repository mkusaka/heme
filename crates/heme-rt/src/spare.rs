//! `std.bytes.SpareWriter`. By hand: Blood's cursor owns a buffer whose spare bytes are not
//! initialized and counts the written ones. Here the list's own length counts them.
use crate::*;

/// A sequential cursor that only writes to the spare room of a buffer.
///
/// `data.len() <= cap <= data.capacity()` always holds: `write_spare` makes the room, and nothing here makes the list grow.
pub struct SpareWriter {
    data: Vec<u8>,
    start: usize,
    cap: usize,
}

impl SpareWriter {
    /// Number of bytes written since the cursor was made.
    #[inline]
    pub fn written_len(&self) -> u64 {
        (self.data.len() - self.start) as u64
    }
    /// Bytes written before and through the cursor.
    #[inline]
    pub fn total_len(&self) -> u64 {
        self.data.len() as u64
    }
    /// Bytes that still fit.
    #[inline]
    pub fn remaining(&self) -> u64 {
        (self.cap - self.data.len()) as u64
    }
    /// All bytes the cursor was given.
    #[inline]
    pub fn capacity(&self) -> u64 {
        (self.cap - self.start) as u64
    }
    #[inline]
    fn check(&self, n: usize) {
        assert!(n <= self.cap.wrapping_sub(self.data.len()), "bounds_check");
    }
    /// Appends `src` after [`Self::check`]. Up to 32 bytes are `spare_copy_short`: two loads and stores that overlap.
    #[inline(always)]
    fn put(&mut self, src: &[u8]) {
        let (at, n) = (self.data.len(), src.len());
        self.check(n);
        let from = src.as_ptr();
        // SAFETY: `n` bytes are free behind `at`, and `src` cannot lie in them, since `self` is borrowed for writing.
        // Each pair of copies covers `0..n` and stays inside of it, for the lengths it is chosen for.
        unsafe {
            let to = self.data.as_mut_ptr().add(at);
            match n {
                0 => {}
                1..=3 => {
                    let (first, mid, last) = (*from, *from.add(n / 2), *from.add(n - 1));
                    to.write(first);
                    to.add(n / 2).write(mid);
                    to.add(n - 1).write(last);
                }
                4..=7 => ends::<[u8; 4]>(from, to, n),
                8..=16 => ends::<[u8; 8]>(from, to, n),
                17..=32 => ends::<[u8; 16]>(from, to, n),
                _ => std::ptr::copy_nonoverlapping(from, to, n),
            }
            self.data.set_len(at + n);
        }
    }
    #[inline]
    pub fn push(&mut self, byte: u8) {
        let at = self.data.len();
        self.check(1);
        // SAFETY: a byte is free behind `at`.
        unsafe {
            self.data.as_mut_ptr().add(at).write(byte);
            self.data.set_len(at + 1);
        }
    }
    /// Appends `count` bytes from `f`, or none if it fails.
    #[inline]
    pub fn push_with<E>(
        &mut self,
        count: u64,
        mut f: impl FnMut() -> Result<u8, E>,
    ) -> Result<(), E> {
        self.check(count as usize);
        let pos = self.data.len();
        for _ in 0..count {
            match f() {
                Ok(b) => self.data.push(b),
                Err(e) => {
                    self.data.truncate(pos);
                    return Err(e);
                }
            }
        }
        Ok(())
    }
    #[inline]
    pub fn push_bytes(&mut self, src: &[u8]) {
        self.put(src);
    }
    #[inline]
    pub fn fill(&mut self, byte: u8, count: u64) {
        self.check(count as usize);
        self.data.resize(self.data.len() + count as usize, byte);
    }
    /// Appends the bytes of `a` and `b`, which have the same length, combined by exclusive or.
    #[inline]
    pub fn push_xor(&mut self, a: &[u8], b: &[u8]) {
        assert_eq!(a.len(), b.len(), "bounds_check");
        self.check(a.len());
        self.data.extend(a.iter().zip(b).map(|(a, b)| a ^ b));
    }
    /// Appends `count` bytes that were written `dist` bytes ago. They may overlap the new ones.
    #[inline]
    pub fn copy_within(&mut self, dist: u64, count: u64) {
        let (dist, mut left) = (dist as usize, count as usize);
        assert!(dist > 0 && dist <= self.data.len(), "bounds_check");
        self.check(left);
        while left > 0 {
            let from = self.data.len() - dist;
            let n = left.min(dist);
            self.data.extend_from_within(from..from + n);
            left -= n;
        }
    }
    #[inline]
    pub fn byte_at(&self, index: u64) -> u8 {
        self.data[index as usize]
    }
    #[inline]
    pub fn last_byte(&self) -> u8 {
        *self.data.last().expect("bounds_check")
    }
    #[inline]
    pub fn written(&self) -> &[u8] {
        &self.data[self.start..]
    }
    #[inline]
    pub fn history(&self) -> &[u8] {
        &self.data
    }
}

/// Copies the first and the last bytes of `from[..n]`, as many as a `T` has.
///
/// # Safety
/// `n` is at least the size of `T`, and both places have `n` bytes.
#[inline(always)]
unsafe fn ends<T: Copy>(from: *const u8, to: *mut u8, n: usize) {
    let back = n - size_of::<T>();
    // SAFETY: both ends lie in the `n` bytes that the caller promises.
    unsafe {
        let (a, b): (T, T) = (
            from.cast::<T>().read_unaligned(),
            from.add(back).cast::<T>().read_unaligned(),
        );
        to.cast::<T>().write_unaligned(a);
        to.add(back).cast::<T>().write_unaligned(b);
    }
}

/// `Bytes.write_spare`: grants `f` a cursor over `max_add` spare bytes and keeps what it wrote.
/// The buffer grows by the rule of `Bytes.reserve`.
#[inline]
pub fn write_spare(b: &mut Bytes, max_add: u64, f: impl FnOnce(&mut SpareWriter)) -> u64 {
    let start = b.len();
    let cap = start + max_add as usize;
    bytes_reserve(b, max_add);
    assert!(cap <= b.capacity());
    let mut w = SpareWriter {
        data: std::mem::take(b),
        start,
        cap,
    };
    f(&mut w);
    // `f` may have exchanged the writer for that of another buffer.
    let added = w.written_len();
    *b = w.data;
    added
}

/// `Bytes.write_spare` with a function that can fail. Then nothing it wrote stays.
#[inline]
pub fn write_spare_or<E>(
    b: &mut Bytes,
    max_add: u64,
    f: impl FnOnce(&mut SpareWriter) -> Result<(), E>,
) -> Result<u64, E> {
    let start = b.len();
    let cap = start + max_add as usize;
    bytes_reserve(b, max_add);
    assert!(cap <= b.capacity());
    let mut w = SpareWriter {
        data: std::mem::take(b),
        start,
        cap,
    };
    let end = f(&mut w);
    let added = w.written_len();
    if end.is_err() {
        w.data.truncate(w.start);
    }
    *b = w.data;
    end.map(|()| added)
}

pub fn str_clear(s: &mut Str) {
    s.clear();
}
pub fn str_reserve(s: &mut Str, spare: u64, _: u64) {
    s.reserve(spare as usize);
}

/// Lends the next `count` bytes to `f`, which has to write all of them. Here they are zeroes before.
pub fn spare_write_exact_uninit(w: &mut SpareWriter, count: u64, f: impl FnOnce(&mut [u8])) {
    let at = w.data.len();
    w.fill(0, count);
    f(&mut w.data[at..]);
}
/// STAND-IN, not for the repository. `std.rt.StrSpare`: always empty, so callers build the text and append it.
#[derive(Clone, Copy, Debug)]
pub struct StrSpare;
#[derive(Clone, Copy, Debug)]
pub struct StrSpareSlot;
pub fn str_spare_begin(_: &mut Str, _: u64, _: u64) -> StrSpare {
    StrSpare
}
pub fn str_spare_len(_: StrSpare) -> u64 {
    0
}
pub fn str_spare_slot(_: StrSpare) -> StrSpareSlot {
    unreachable!("the token is empty")
}
pub fn str_spare_slot_addr(_: &StrSpareSlot) -> u64 {
    0
}
pub fn str_spare_slot_len(_: &StrSpareSlot) -> u64 {
    0
}
pub fn str_spare_commit(_: &mut Str, _: StrSpare, _: u64, _: u64) {}

/// `std.SlSliceSlot`: the place of a slice, so that `std.sort` reads a slice of `T` as one of the number type that `T` is.
pub struct SlSliceSlot<'a, T> {
    pub slice: &'a mut [T],
}
/// `atomic_addr`
#[inline(always)]
pub(crate) fn sl_slot_addr<T>(slot: &SlSliceSlot<T>) -> u64 {
    std::ptr::from_ref(slot).expose_provenance() as u64
}
/// `std.rt.rt_slice_mut_at` as `std.sort` uses it: `at` is `sl_slot_addr` of a slot whose elements are `T` by another name.
#[inline(always)]
pub(crate) fn rt_slice_mut_at<'a, T>(at: u64) -> &'a mut [T] {
    // SAFETY: the caller has compared the types, its slot outlives the result, and it leaves `slot.slice` alone meanwhile.
    unsafe {
        std::ptr::read(std::ptr::with_exposed_provenance::<&'a mut [T]>(
            at as usize,
        ))
    }
}

/// A float in the order of `std.Ord`: `-0.0` and `0.0` are the same, and every NaN is the same and comes last. Rust's `Ord` is
/// not for floats, so the sorts see them as this.
macro_rules! float_keys {
    ($name:ident, $t:ty, $by:ident, $keys:ident) => {
        #[derive(Clone, Copy, Debug)]
        #[repr(transparent)]
        pub struct $name(pub $t);
        impl PartialEq for $name {
            fn eq(&self, o: &Self) -> bool {
                self.cmp(o).is_eq()
            }
        }
        impl Eq for $name {}
        impl PartialOrd for $name {
            fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
                Some(self.cmp(o))
            }
        }
        impl Ord for $name {
            fn cmp(&self, o: &Self) -> std::cmp::Ordering {
                self.0
                    .partial_cmp(&o.0)
                    .unwrap_or_else(|| self.0.is_nan().cmp(&o.0.is_nan()))
            }
        }
        /// The key function of a sort by floats.
        pub fn $by<T, E>(
            mut key: impl FnMut(&T) -> Result<$t, E>,
        ) -> impl FnMut(&T) -> Result<$name, E> {
            move |x| key(x).map($name)
        }
        pub fn $keys(xs: &mut [$t]) -> &mut [$name] {
            let (p, n) = (xs.as_mut_ptr().cast(), xs.len());
            // SAFETY: the wrapper has the layout of the number, and the list stays borrowed.
            unsafe { std::slice::from_raw_parts_mut(p, n) }
        }
    };
}
float_keys!(F64Ord, f64, by_f64, f64_keys);
float_keys!(F32Ord, f32, by_f32, f32_keys);

/// The wrappers that give floats their order, for the radix sorts: as the number itself.
macro_rules! float_words {
    ($name:ident, $t:ty) => {
        impl crate::made::root::RadixWord for $name {
            fn zero_word() -> Self {
                $name(<$t>::zero_word())
            }
            fn to_raw(&self) -> u64 {
                self.0.to_raw()
            }
            fn from_raw(w: u64) -> Self {
                $name(<$t>::from_raw(w))
            }
            fn to_radix(&self) -> u64 {
                self.0.to_radix()
            }
            fn to_stable_radix(&self) -> u64 {
                self.0.to_stable_radix()
            }
            fn from_radix(k: u64) -> Self {
                $name(<$t>::from_radix(k))
            }
            fn ordered_from_radix(k: u64) -> Self {
                $name(<$t>::ordered_from_radix(k))
            }
            fn ordered_to_radix(&self) -> u64 {
                self.0.ordered_to_radix()
            }
        }
    };
}
float_words!(F64Ord, f64);
float_words!(F32Ord, f32);
