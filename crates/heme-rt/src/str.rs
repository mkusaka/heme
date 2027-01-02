//! Owned text, as `std/rt/str.blood` keeps it. `Str` is the one name for its type, so that it can change
//! in one place.
//!
//! A `Str` has three words. Text of up to 23 bytes is inside of them, and the last byte then holds the
//! length with its highest bit set. Otherwise they are the address, the length, and the capacity. A
//! capacity of 0 stands for text that lives as long as the program, which needs no block either.
//!
//! This is written by hand. The source works on raw addresses and on the words of the value itself, which
//! the converter has no safe form for. What does not touch them is translated as everything else is.
//! `compact_str` has the same layout, but took 2.72 times the instructions of Blood to make short texts,
//! where this takes 0.83 times.
//!
//! | `std/rt/str.blood` | here |
//! |---|---|
//! | `rt_str_parts`, `str_place_parts` | [`Str::parts`], `as_str` |
//! | `str_small_cap`, `buf_bytes_cap` | `room` |
//! | `str_alloc`, `str_with_capacity` | `block`, `with_block`, [`Str::with_capacity`] |
//! | `str_copy_to`, `str_join_word` | `copy_few` |
//! | `str_small_word`, `str_small_words` | `small_word`, `small_words` |
//! | `str_clone_val`, `str_clone_val_slow` | `Clone` |
//! | `str_free_val`, `str_free_link`, `str_free_slow` | `Drop`; free lists are the allocator's |
//! | `str_push_bytes`, `str_push_bytes_long`, `str_push_slow_place`, `str_push_grow` | [`Str::push_str`], `push_grow` |
//! | `str_copy_bytes`, `str_copy_bytes_heap`, `str_small` | `From<&str>` |
//! | `str_cap` | [`Str::capacity`] |
//! | `str_clear`, `str_reserve` | [`Str::clear`], [`Str::reserve`] |
//! | `str_spare_begin`, `str_spare_slot`, `str_spare_commit` | [`Str::push_with`] |
//! | `str_zeroize` | [`Str::zeroize`] |
//! | `str_equal` | [`str_equal`], `==` |
//! | `str_slice_v2`, `str_utf8_valid`, `str_join` | those of `str`, and `str_concat` |
//!
//! Differences: a borrowed text is a `&str`, so no capacity stands for one. `push_with` clears the bytes
//! that it lends and checks what was written.
use std::alloc::{Layout, alloc, dealloc, handle_alloc_error};
use std::borrow::{Borrow, Cow};
use std::ops::{Deref, DerefMut};

#[cfg(not(all(target_endian = "little", target_pointer_width = "64")))]
compile_error!("the last byte of the capacity has to be its highest");

/// How long a text without a block may be.
pub const INLINE: usize = 23;

/// The last byte: `Heap` where it belongs to a capacity, and a length otherwise. Its other values are
/// free, so an `Option<Str>` is not larger.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
#[rustfmt::skip]
#[allow(dead_code)]
enum Tag {
    Heap = 0,
    L0 = 0x80, L1, L2, L3, L4, L5, L6, L7, L8, L9, L10, L11, L12, L13, L14, L15, L16, L17, L18, L19,
    L20, L21, L22, L23,
}

/// Blood's `str` as a value.
#[repr(C, align(8))]
pub struct Str {
    data: *const u8,
    len: usize,
    cap: [u8; 7],
    tag: Tag,
}
const _: () = assert!(size_of::<Str>() == 24 && size_of::<Option<Str>>() == 24);

// SAFETY: a `Str` owns its block alone, or points to text that nobody changes.
unsafe impl Send for Str {}
// SAFETY: as above, and nothing changes through a shared borrow.
unsafe impl Sync for Str {}

/// `buf_bytes_cap`: the room of the block that Blood takes for `n` bytes.
#[inline]
fn room(n: usize) -> usize {
    match n {
        0..=24 => 24,
        25..=56 => 56,
        57..=64 => 64,
        _ => {
            // Without overflow checks it would come out as 0, and `alloc` must not be asked for nothing.
            let whole = n.checked_next_power_of_two().expect("too much text");
            let between = whole / 4 * 3;
            if n <= between && n <= 4096 {
                between
            } else {
                whole
            }
        }
    }
}
fn block(cap: usize) -> *mut u8 {
    let layout = Layout::array::<u8>(cap).expect("too much text");
    // SAFETY: `room` gives at least 24 bytes.
    let p = unsafe { alloc(layout) };
    if p.is_null() {
        handle_alloc_error(layout);
    }
    p
}
/// Copies up to 23 bytes without a call.
///
/// # Safety
///
/// `from` has `n` readable bytes and `to` has as many writable ones, which do not overlap.
#[inline(always)]
unsafe fn copy_few(from: *const u8, to: *mut u8, n: usize) {
    // SAFETY: both ends of each case are inside of the `n` bytes.
    unsafe {
        if n >= 8 {
            let last = from.add(n - 8).cast::<u64>().read_unaligned();
            if n > 16 {
                let middle = from.add(8).cast::<u64>().read_unaligned();
                to.add(8).cast::<u64>().write_unaligned(middle);
            }
            let first = from.cast::<u64>().read_unaligned();
            to.cast::<u64>().write_unaligned(first);
            to.add(n - 8).cast::<u64>().write_unaligned(last);
        } else if n >= 4 {
            let last = from.add(n - 4).cast::<u32>().read_unaligned();
            to.cast::<u32>()
                .write_unaligned(from.cast::<u32>().read_unaligned());
            to.add(n - 4).cast::<u32>().write_unaligned(last);
        } else if n > 0 {
            let (middle, last) = (*from.add(n / 2), *from.add(n - 1));
            *to = *from;
            *to.add(n / 2) = middle;
            *to.add(n - 1) = last;
        }
    }
}

/// `str_small_word`: `n` bytes, at most 8, as a number whose other bytes are 0. It reads no byte behind them.
///
/// # Safety
///
/// `from` has `n` readable bytes.
#[inline(always)]
unsafe fn small_word(from: *const u8, n: usize) -> u64 {
    // SAFETY: every read is inside of the `n` bytes.
    unsafe {
        let four = |at: usize| u64::from(from.add(at).cast::<u32>().read_unaligned());
        let one = |at: usize| u64::from(*from.add(at));
        match n {
            0 => 0,
            1 => one(0),
            2 => one(0) | one(1) << 8,
            3 => one(0) | one(1) << 8 | one(2) << 16,
            4..=7 => four(0) | four(n - 4) << ((n - 4) * 8),
            _ => from.cast::<u64>().read_unaligned(),
        }
    }
}

/// `str_small_words`: the three words of a `Str` with these `n` bytes inside, at most 23.
///
/// They are put together in registers. Writing the text into a new `Str` piece by piece and then moving that takes as many
/// instructions, but the move reads bytes that were written in other pieces a moment ago, and the processor has to wait for them.
///
/// # Safety
///
/// `from` has `n` readable bytes.
#[inline(always)]
unsafe fn small_words(from: *const u8, n: usize) -> [u64; 3] {
    debug_assert!(n <= INLINE);
    // SAFETY: each part is inside of the `n` bytes.
    unsafe {
        [
            small_word(from, n.min(8)),
            if n <= 8 {
                0
            } else {
                small_word(from.add(8), (n - 8).min(8))
            },
            (if n <= 16 {
                0
            } else {
                small_word(from.add(16), n - 16)
            }) | (0x80 | n as u64) << 56,
        ]
    }
}

/// `str_equal`: whether two texts are the same. Up to 24 bytes are compared in words that overlap, without a call. `memcmp` reads
/// 32 bytes at once, and has to wait when the text was written in words a moment ago.
#[inline]
pub fn str_equal(a: &str, b: &str) -> bool {
    let (p, q, n) = (a.as_ptr(), b.as_ptr(), a.len());
    if n != b.len() {
        return false;
    }
    if n == 0 || p == q {
        return true;
    }
    if n > 24 {
        return a == b;
    }
    // SAFETY: every read is inside of the `n` bytes that both have.
    unsafe {
        let eight = |at: usize| {
            p.add(at).cast::<u64>().read_unaligned() ^ q.add(at).cast::<u64>().read_unaligned()
        };
        let four = |at: usize| {
            p.add(at).cast::<u32>().read_unaligned() ^ q.add(at).cast::<u32>().read_unaligned()
        };
        let one = |at: usize| *p.add(at) ^ *q.add(at);
        match n {
            8..=16 => eight(0) | eight(n - 8) == 0,
            4..=7 => four(0) | four(n - 4) == 0,
            1..=3 => one(0) | one(n / 2) | one(n - 1) == 0,
            _ => eight(0) | eight(8) | eight(n - 16) | eight(n - 8) == 0,
        }
    }
}

impl Str {
    #[inline]
    pub const fn new() -> Str {
        Str {
            data: std::ptr::null(),
            len: 0,
            cap: [0; 7],
            tag: Tag::L0,
        }
    }
    /// Text that is part of the program.
    #[inline]
    pub const fn lit(s: &'static str) -> Str {
        Str {
            data: s.as_ptr(),
            len: s.len(),
            cap: [0; 7],
            tag: Tag::Heap,
        }
    }
    /// A block with the bytes of `s` and room for `n`.
    fn with_block(s: &str, n: usize) -> Str {
        let cap = room(n.max(s.len()));
        let p = block(cap);
        // SAFETY: the new block has room for `s`.
        unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), p, s.len()) };
        // SAFETY: `p` is a block of `cap` bytes, which nobody else has, and starts with `s`.
        unsafe { Str::from_block(p, s.len(), cap) }
    }
    /// # Safety
    ///
    /// `p` is a block of the global allocator for `cap` bytes with the alignment 1, and `cap` is not 0.
    /// The first `len` of them are UTF-8.
    #[inline]
    unsafe fn from_block(p: *mut u8, len: usize, cap: usize) -> Str {
        debug_assert!(cap > 0 && len <= cap && cap >> 56 == 0);
        let b = cap.to_le_bytes();
        Str {
            data: p,
            len,
            cap: [b[0], b[1], b[2], b[3], b[4], b[5], b[6]],
            tag: Tag::Heap,
        }
    }
    #[inline]
    pub fn with_capacity(n: usize) -> Str {
        if n <= INLINE {
            Str::new()
        } else {
            Str::with_block("", n)
        }
    }
    /// The text of a list, whose memory is kept if it is longer than 23 bytes.
    pub fn from_utf8(b: Vec<u8>) -> Result<Str, std::string::FromUtf8Error> {
        String::from_utf8(b).map(Str::from)
    }
    /// The third word: negative for text inside, 0 for text of the program, or a capacity.
    #[inline(always)]
    fn word(&self) -> i64 {
        // SAFETY: all 24 bytes of a `Str` are initialized, and the third word is aligned.
        unsafe { std::ptr::from_ref(self).cast::<i64>().add(2).read() }
    }
    #[inline(always)]
    fn inside(&self) -> *const u8 {
        std::ptr::from_ref(self).cast()
    }
    #[inline(always)]
    pub fn as_str(&self) -> &str {
        let word = self.word();
        let (p, len) = if word < 0 {
            (self.inside(), (word >> 56) as usize & 0x7f)
        } else {
            (self.data, self.len)
        };
        // SAFETY: `p` has `len` bytes of UTF-8 in each of the three cases.
        unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(p, len)) }
    }
    /// How long the text may get before it needs another block. Text of the program needs one for any change.
    #[inline]
    pub fn capacity(&self) -> usize {
        match self.word() {
            0 => self.len,
            word if word > 0 => word as usize,
            _ => INLINE,
        }
    }
    /// Sets the length of text that is inside.
    ///
    /// # Safety
    ///
    /// The text is inside, `len` is at most 23, and that many bytes are UTF-8.
    #[inline(always)]
    unsafe fn set_inside(&mut self, len: usize) {
        debug_assert!(len <= INLINE);
        // SAFETY: `Tag` has the values 0x80 to 0x97.
        self.tag = unsafe { std::mem::transmute::<u8, Tag>(0x80 | len as u8) };
    }
    #[inline]
    pub fn push_str(&mut self, s: &str) {
        let (n, word) = (s.len(), self.word());
        if word > 0 && n <= word as usize - self.len {
            // SAFETY: the block has room for `n` more bytes, and `s` cannot be in it: `self` is lent to change.
            unsafe {
                let to = self.data.cast_mut().add(self.len);
                if n <= INLINE {
                    copy_few(s.as_ptr(), to, n)
                } else {
                    std::ptr::copy_nonoverlapping(s.as_ptr(), to, n)
                }
            }
            self.len += n;
            return;
        }
        let len = (word >> 56) as usize & 0x7f;
        if word < 0 && n <= INLINE - len {
            // SAFETY: the bytes behind the text up to the last one are free, and all stay initialized.
            unsafe {
                copy_few(
                    s.as_ptr(),
                    std::ptr::from_mut(self).cast::<u8>().add(len),
                    n,
                );
                self.set_inside(len + n);
            }
            return;
        }
        self.push_grow(s);
    }
    #[cold]
    #[inline(never)]
    fn push_grow(&mut self, s: &str) {
        self.reserve(s.len());
        self.push_str(s);
    }
    /// Lends `n` bytes behind the text to `write`, which answers how many of them it has filled with text.
    /// Answers `false` where all would fit inside, and leaves that to the caller, as Blood does.
    pub fn push_with(&mut self, n: u64, write: impl FnOnce(&mut [u8]) -> u64) -> bool {
        let (n, len) = (n as usize, self.as_str().len());
        if n == 0 || self.word() <= 0 && len <= INLINE && n <= INLINE - len {
            return false;
        }
        self.reserve(n);
        if self.word() < 0 {
            return false;
        }
        // SAFETY: the block has room for `n` bytes behind the text, and `self` is lent to change. They are
        // set before a slice of them exists.
        let free = unsafe {
            let p = self.data.cast_mut().add(self.len);
            p.write_bytes(0, n);
            std::slice::from_raw_parts_mut(p, n)
        };
        let done = write(free) as usize;
        std::str::from_utf8(&free[..done]).expect("text was written");
        self.len += done;
        true
    }
    /// The address, the length, and the capacity: 0 for text of the program, and negative for text inside.
    pub fn parts(&self) -> (u64, u64, i64) {
        (
            self.as_str().as_ptr() as u64,
            self.as_str().len() as u64,
            self.word(),
        )
    }
    #[inline]
    pub fn push(&mut self, c: char) {
        self.push_str(c.encode_utf8(&mut [0; 4]));
    }
    /// Makes room for `more` bytes. Text of the program is copied, so that it can change.
    pub fn reserve(&mut self, more: usize) {
        let word = self.word();
        if word != 0 && more <= self.capacity() - self.as_str().len() {
            return;
        }
        let total = self
            .as_str()
            .len()
            .checked_add(more)
            .expect("too much text");
        *self = if total <= INLINE {
            Str::from(self.as_str())
        } else {
            Str::with_block(self, total)
        };
    }
    pub fn reserve_exact(&mut self, more: usize) {
        self.reserve(more);
    }
    /// Empties the text and keeps its block.
    #[inline]
    pub fn clear(&mut self) {
        if self.word() > 0 {
            self.len = 0;
        } else {
            *self = Str::new();
        }
    }
    /// `str_zeroize`: empties the text and overwrites its bytes, also those behind the end, in a way that is not
    /// optimized out. Text of the program stays as it is.
    pub fn zeroize(&mut self) {
        let word = self.word();
        // SAFETY: the block has `word` bytes, and `self` is lent to change. All values that are written here are
        // valid ones of the fields.
        unsafe {
            if word > 0 {
                (0..word as usize).for_each(|i| self.data.cast_mut().add(i).write_volatile(0));
                (&raw mut self.len).write_volatile(0);
            } else {
                (&raw mut self.data).write_volatile(std::ptr::null());
                (&raw mut self.len).write_volatile(0);
                (&raw mut self.cap).write_volatile([0; 7]);
                (&raw mut self.tag).write_volatile(Tag::L0);
            }
        }
    }
    /// Changes the text as a `String`, which may not get longer.
    fn edit<T>(&mut self, f: impl FnOnce(&mut String) -> T) -> T {
        let mut s = String::from(std::mem::take(self));
        let got = f(&mut s);
        *self = Str::from(s);
        got
    }
    pub fn truncate(&mut self, n: usize) {
        if n >= self.as_str().len() {
            return;
        }
        assert!(self.is_char_boundary(n));
        if self.word() < 0 {
            // SAFETY: the first `n` bytes are UTF-8, and there are fewer than 23.
            unsafe { self.set_inside(n) };
        } else {
            self.len = n;
        }
    }
    pub fn pop(&mut self) -> Option<char> {
        let c = self.chars().next_back()?;
        self.truncate(self.as_str().len() - c.len_utf8());
        Some(c)
    }
    pub fn remove(&mut self, at: usize) -> char {
        self.edit(|s| s.remove(at))
    }
    pub fn insert(&mut self, at: usize, c: char) {
        self.edit(|s| s.insert(at, c));
    }
    pub fn insert_str(&mut self, at: usize, t: &str) {
        self.edit(|s| s.insert_str(at, t));
    }
    pub fn into_bytes(self) -> Vec<u8> {
        String::from(self).into_bytes()
    }
}
impl Drop for Str {
    #[inline]
    fn drop(&mut self) {
        let word = self.word();
        if word > 0 {
            // SAFETY: a positive capacity comes with a block of that size, which is not used again.
            unsafe {
                dealloc(
                    self.data.cast_mut(),
                    Layout::from_size_align_unchecked(word as usize, 1),
                )
            };
        }
    }
}
impl Clone for Str {
    #[inline]
    fn clone(&self) -> Str {
        if self.word() <= 0 {
            // SAFETY: neither of the two has a block, so both may own the same words. As a whole, because the fields would be copied in
            // other pieces than they were written.
            return unsafe { std::ptr::read(self) };
        }
        Str::from(self.as_str())
    }
}
impl Default for Str {
    #[inline]
    fn default() -> Str {
        Str::new()
    }
}
impl PartialEq for Str {
    #[inline]
    fn eq(&self, o: &Str) -> bool {
        str_equal(self, o)
    }
}
impl Eq for Str {}
impl PartialOrd for Str {
    fn partial_cmp(&self, o: &Str) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Str {
    fn cmp(&self, o: &Str) -> std::cmp::Ordering {
        self.as_str().cmp(o)
    }
}
impl std::hash::Hash for Str {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.as_str().hash(h);
    }
}
impl Deref for Str {
    type Target = str;
    #[inline(always)]
    fn deref(&self) -> &str {
        self.as_str()
    }
}
impl DerefMut for Str {
    fn deref_mut(&mut self) -> &mut str {
        if self.word() == 0 {
            *self = Str::with_block(self, 0);
        }
        let len = self.as_str().len();
        let p = if self.word() < 0 {
            std::ptr::from_mut(self).cast()
        } else {
            self.data.cast_mut()
        };
        // SAFETY: the text is inside or in a block of its own, and `self` is lent to change.
        unsafe { std::str::from_utf8_unchecked_mut(std::slice::from_raw_parts_mut(p, len)) }
    }
}
impl From<&str> for Str {
    #[inline]
    fn from(s: &str) -> Str {
        if s.len() > INLINE {
            return Str::with_block(s, 0);
        }
        // SAFETY: `s` has as many bytes as it says. The words are 24 initialized bytes, any address and any numbers will do for the
        // fields, and the last byte is one of the values of `Tag` from 0x80 to 0x97.
        unsafe { std::mem::transmute::<[u64; 3], Str>(small_words(s.as_ptr(), s.len())) }
    }
}
impl From<String> for Str {
    fn from(s: String) -> Str {
        if s.len() <= INLINE {
            return Str::from(s.as_str());
        }
        let mut b = std::mem::ManuallyDrop::new(s.into_bytes());
        // SAFETY: a list of bytes has a block with the alignment 1 for its capacity, and gives it away here.
        unsafe { Str::from_block(b.as_mut_ptr(), b.len(), b.capacity()) }
    }
}
impl From<Str> for String {
    fn from(s: Str) -> String {
        let word = s.word();
        if word <= 0 {
            return s.as_str().to_string();
        }
        let s = std::mem::ManuallyDrop::new(s);
        // SAFETY: the block has the alignment 1 and `word` bytes, and `s` gives it away here. It holds UTF-8.
        unsafe { String::from_raw_parts(s.data.cast_mut(), s.len, word as usize) }
    }
}
impl From<&String> for Str {
    fn from(s: &String) -> Str {
        Str::from(s.as_str())
    }
}
impl From<&Str> for Str {
    fn from(s: &Str) -> Str {
        s.clone()
    }
}
impl From<&mut str> for Str {
    fn from(s: &mut str) -> Str {
        Str::from(&*s)
    }
}
impl From<Cow<'_, str>> for Str {
    fn from(s: Cow<'_, str>) -> Str {
        match s {
            Cow::Borrowed(s) => Str::from(s),
            Cow::Owned(s) => Str::from(s),
        }
    }
}
impl From<char> for Str {
    fn from(c: char) -> Str {
        Str::from(&*c.encode_utf8(&mut [0; 4]))
    }
}
impl From<Str> for Vec<u8> {
    fn from(s: Str) -> Vec<u8> {
        s.into_bytes()
    }
}
impl From<Str> for std::ffi::OsString {
    fn from(s: Str) -> std::ffi::OsString {
        String::from(s).into()
    }
}
impl From<Str> for std::path::PathBuf {
    fn from(s: Str) -> std::path::PathBuf {
        String::from(s).into()
    }
}
impl From<Str> for Box<dyn std::error::Error> {
    fn from(s: Str) -> Box<dyn std::error::Error> {
        String::from(s).into()
    }
}
impl std::str::FromStr for Str {
    type Err = std::convert::Infallible;
    fn from_str(s: &str) -> Result<Str, Self::Err> {
        Ok(Str::from(s))
    }
}
impl Borrow<str> for Str {
    #[inline]
    fn borrow(&self) -> &str {
        self
    }
}
macro_rules! seen_as {
    ($($t:ty),*) => {$(
        impl AsRef<$t> for Str {
            #[inline]
            fn as_ref(&self) -> &$t {
                self.as_str().as_ref()
            }
        }
    )*};
}
seen_as!(str, [u8], std::ffi::OsStr, std::path::Path);
macro_rules! equal {
    ($($a:ty, $b:ty;)*) => {$(
        impl PartialEq<$b> for $a {
            #[inline]
            fn eq(&self, o: &$b) -> bool {
                str_equal(self, o)
            }
        }
    )*};
}
equal! {
    Str, str; str, Str; Str, &str; &str, Str; Str, String; String, Str; Str, &Str; &Str, Str;
}
impl std::fmt::Debug for Str {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.as_str(), f)
    }
}
impl std::fmt::Display for Str {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.pad(self)
    }
}
impl std::fmt::Write for Str {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.push_str(s);
        Ok(())
    }
}
impl<T> FromIterator<T> for Str
where
    Str: Extend<T>,
{
    fn from_iter<I: IntoIterator<Item = T>>(all: I) -> Str {
        let mut s = Str::new();
        s.extend(all);
        s
    }
}
impl Extend<char> for Str {
    fn extend<I: IntoIterator<Item = char>>(&mut self, all: I) {
        all.into_iter().for_each(|c| self.push(c));
    }
}
impl<'a> Extend<&'a str> for Str {
    fn extend<I: IntoIterator<Item = &'a str>>(&mut self, all: I) {
        all.into_iter().for_each(|s| self.push_str(s));
    }
}
impl Extend<Str> for Str {
    fn extend<I: IntoIterator<Item = Str>>(&mut self, all: I) {
        all.into_iter().for_each(|s| self.push_str(&s));
    }
}

/// A piece of an interpolated string.
pub trait Piece {
    /// How many bytes it takes, or fewer when that is not known.
    fn size(&self) -> usize;
    fn put(&self, s: &mut Str);
    /// Whether it always fits into a text without a block, so that nothing has to be asked for first.
    fn is_short(&self) -> bool {
        false
    }
}

/// `"..${x}.."`: the pieces in one text, for which memory is asked for once.
pub fn text(pieces: &[&dyn Piece]) -> Str {
    if let [one] = pieces
        && one.is_short()
    {
        let mut s = Str::new();
        one.put(&mut s);
        return s;
    }
    let mut s = Str::with_capacity(pieces.iter().map(|p| p.size()).sum());
    for p in pieces {
        p.put(&mut s);
    }
    s
}

impl Piece for str {
    fn size(&self) -> usize {
        self.len()
    }
    fn put(&self, s: &mut Str) {
        s.push_str(self);
    }
}
impl Piece for String {
    fn size(&self) -> usize {
        self.as_str().size()
    }
    fn put(&self, s: &mut Str) {
        self.as_str().put(s);
    }
    fn is_short(&self) -> bool {
        self.as_str().is_short()
    }
}

impl Piece for Str {
    fn size(&self) -> usize {
        self.len()
    }
    fn put(&self, s: &mut Str) {
        s.push_str(self);
    }
}
impl<T: Piece + ?Sized> Piece for &T {
    fn is_short(&self) -> bool {
        (**self).is_short()
    }
    fn size(&self) -> usize {
        (**self).size()
    }
    fn put(&self, s: &mut Str) {
        (**self).put(s);
    }
}
impl<T: Piece + ?Sized> Piece for &mut T {
    fn is_short(&self) -> bool {
        (**self).is_short()
    }
    fn size(&self) -> usize {
        (**self).size()
    }
    fn put(&self, s: &mut Str) {
        (**self).put(s);
    }
}
impl Piece for () {
    fn size(&self) -> usize {
        2
    }
    fn put(&self, s: &mut Str) {
        s.push_str("()");
    }
}
impl Piece for bool {
    fn size(&self) -> usize {
        5
    }
    fn put(&self, s: &mut Str) {
        s.push_str(if *self { "true" } else { "false" });
    }
}
macro_rules! integers {
    ($($t:ty)*) => {$(
        impl Piece for $t {
            fn is_short(&self) -> bool {
                true
            }
            fn size(&self) -> usize {
                let sign = usize::from(i128::from(*self) < 0);
                sign + crate::text::decimal_len(self.unsigned()) as usize
            }
            fn put(&self, s: &mut Str) {
                if i128::from(*self) < 0 {
                    crate::text::push_i64(s, *self as i64);
                } else {
                    crate::text::push_u64(s, self.unsigned());
                }
            }
        }
    )*};
}
/// The distance from zero.
trait Unsigned {
    fn unsigned(&self) -> u64;
}
macro_rules! unsigned {
    ($($u:ty)*; $($i:ty)*) => {
        $(impl Unsigned for $u {
            fn unsigned(&self) -> u64 {
                u64::from(*self)
            }
        })*
        $(impl Unsigned for $i {
            fn unsigned(&self) -> u64 {
                i64::from(*self).unsigned_abs()
            }
        })*
        integers! { $($u)* $($i)* }
    };
}
unsigned! { u8 u16 u32 u64; i8 i16 i32 i64 }

/// Values with `Display` whose length is not known before.
#[macro_export]
macro_rules! shown_piece {
    ($($t:ty),*) => {$(
        impl $crate::Piece for $t {
            fn size(&self) -> usize {
                0
            }
            fn put(&self, s: &mut $crate::Str) {
                use std::fmt::Write;
                write!(s, "{self}").expect("writing to text cannot fail");
            }
        }
    )*};
}
/// `Option.None` and `Option.Some { value: .. }`.
impl<T: Piece> Piece for Option<T> {
    fn size(&self) -> usize {
        self.as_ref().map_or(11, |v| 24 + v.size())
    }
    fn put(&self, s: &mut Str) {
        match self {
            None => s.push_str("Option.None"),
            Some(v) => {
                s.push_str("Option.Some { value: ");
                v.put(s);
                s.push_str(" }");
            }
        }
    }
}
/// `[1, 2, 3]`.
impl<T: Piece> Piece for Vec<T> {
    fn size(&self) -> usize {
        2 + self.iter().map(|v| 2 + v.size()).sum::<usize>()
    }
    fn put(&self, s: &mut Str) {
        s.push('[');
        for (i, v) in self.iter().enumerate() {
            if i > 0 {
                s.push_str(", ");
            }
            v.put(s);
        }
        s.push(']');
    }
}
/// `Ordering.Less`.
impl Piece for std::cmp::Ordering {
    fn size(&self) -> usize {
        16
    }
    fn put(&self, s: &mut Str) {
        s.push_str(match self {
            std::cmp::Ordering::Less => "Ordering.Less",
            std::cmp::Ordering::Equal => "Ordering.Equal",
            std::cmp::Ordering::Greater => "Ordering.Greater",
        });
    }
}
/// `(1, z)`.
macro_rules! tuples {
    ($(($first:ident $($v:ident)*))*) => {$(
        #[allow(non_snake_case)]
        impl<$first: Piece, $($v: Piece),*> Piece for ($first, $($v),*) {
            fn size(&self) -> usize {
                let ($first, $($v),*) = self;
                2 + $first.size() $(+ 2 + $v.size())*
            }
            fn put(&self, s: &mut Str) {
                let ($first, $($v),*) = self;
                s.push('(');
                $first.put(s);
                $(s.push_str(", "); $v.put(s);)*
                s.push(')');
            }
        }
    )*};
}
tuples! { (A B) (A B C) (A B C D) }
/// A piece inside of `format_args!`: what has no `Display` of its own.
pub struct Shown<'a, T: ?Sized>(pub &'a T);
impl<T: Piece + ?Sized> std::fmt::Display for Shown<'_, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        self.0.put(&mut s);
        f.write_str(&s)
    }
}
/// An owned copy of a text that is held in any way: the argument is dereferenced as far as needed.
#[inline]
pub fn owned(s: &str) -> crate::Str {
    crate::Str::from(s)
}
/// The shortest text that reads back as the number. Of two that are equally near, as `40.2` and `40.3` for 40.25 where the numbers are
/// that far apart, Blood takes the even one and `{:?}` of Rust the other.
impl Piece for f64 {
    fn size(&self) -> usize {
        0
    }
    fn put(&self, s: &mut Str) {
        crate::made::text::push_f64_shortest(s, *self);
    }
}
impl Piece for f32 {
    fn size(&self) -> usize {
        0
    }
    fn put(&self, s: &mut Str) {
        crate::made::text::push_f32_shortest(s, *self);
    }
}
/// `std.text.show`.
pub fn shown_text(x: &(impl Piece + ?Sized)) -> Str {
    let mut s = Str::new();
    x.put(&mut s);
    s
}

#[cfg(test)]
#[path = "tests/str.rs"]
mod upstream_tests;
#[cfg(test)]
mod tests {
    use super::*;

    /// The words of a text inside are those of Blood: the bytes, then zeroes, then the length with its highest bit.
    #[test]
    fn a_text_of_every_length_is_whole() {
        let all = "aé日本語xyz0123456789ABCDEFGHIJKLMNOP";
        for n in (0..=all.len()).filter(|n| all.is_char_boundary(*n)) {
            // A block of its own size, so that Miri sees a read behind it.
            let from: Box<str> = all[..n].into();
            let new = Str::from(&*from);
            assert_eq!((new.as_str(), new.clone().as_str()), (&*from, &*from));
            if n <= INLINE {
                let mut want = [0u8; 24];
                want[..n].copy_from_slice(from.as_bytes());
                want[23] = 0x80 | n as u8;
                // SAFETY: a `Str` is 24 initialized bytes, and has no block here.
                assert_eq!(unsafe { std::mem::transmute::<Str, [u8; 24]>(new) }, want);
            }
        }
    }

    #[test]
    fn a_difference_at_any_place_is_seen() {
        for n in 0..=40usize {
            let a: Box<str> = "x".repeat(n).into();
            let same: Box<str> = "x".repeat(n).into();
            assert!(str_equal(&a, &same));
            assert!(!str_equal(&a, &"x".repeat(n + 1)));
            for at in 0..n {
                let mut b = a.to_string();
                b.replace_range(at..=at, "y");
                assert!(!str_equal(&a, &b), "{n} {at}");
                let (a, b) = (Str::from(&*a), Str::from(&*b));
                assert_ne!(a, b);
            }
        }
    }
    #[test]
    fn pieces_are_joined_with_one_allocation() {
        let before = crate::heap_allocs();
        let s = text(&[
            &"n=",
            &-120i32,
            &", ",
            &u64::MAX,
            &" ",
            &i64::MIN,
            &" ",
            &0u8,
        ]);
        assert_eq!(crate::heap_allocs() - before, 1);
        assert_eq!(s, "n=-120, 18446744073709551615 -9223372036854775808 0");
        // The room of the block, as in Blood.
        assert_eq!(s.capacity(), 56);
        assert_eq!(text(&[&true, &1.5]), "true1.5");
    }
}

#[cfg(test)]
mod str_tests {
    use super::{INLINE, Str, room};

    /// The same steps on a `Str` and a `String`.
    #[test]
    fn a_str_does_what_a_string_does() {
        let mut x = 7u64;
        let mut roll = |n: usize| {
            x = x
                .wrapping_mul(0x5851_f42d_4c95_7f2d)
                .wrapping_add(0x1405_7b7e_f767_814f);
            (x >> 33) as usize % n
        };
        let bits = [
            "",
            "a",
            "bc",
            "\u{e9}",
            "\u{1f600}",
            "four",
            "seven77",
            "eight888",
            "a text of 22 bytes....",
            "a text of 23 bytes.....",
            "a text of 24 bytes......",
            "one that is longer than thirty-two bytes",
        ];
        for _ in 0..if cfg!(miri) { 100 } else { 3000 } {
            let start = bits[roll(bits.len())];
            let mut a = match roll(4) {
                0 => Str::from(start),
                1 => Str::from(start.to_string()),
                2 => Str::with_capacity(roll(80)),
                _ => Str::lit(start),
            };
            let mut b = a.to_string();
            for _ in 0..roll(12) {
                let s = bits[roll(bits.len())];
                match roll(10) {
                    0..4 => (a.push_str(s), b.push_str(s)).0,
                    4 => (a.push('\u{df}'), b.push('\u{df}')).0,
                    5 => assert_eq!(a.pop(), b.pop()),
                    6 => (a.clear(), b.clear()).0,
                    7 => a.reserve(roll(60)),
                    8 => a = std::mem::take(&mut a).into_bytes().try_into_str(),
                    _ => a.make_ascii_uppercase(),
                }
                b = if a.eq_ignore_ascii_case(&b) {
                    a.to_string()
                } else {
                    b
                };
                assert_eq!(a, b);
                assert!(a.capacity() >= a.len());
                let c = a.clone();
                assert_eq!((c.as_str(), Some(&c)), (b.as_str(), Some(&a)));
            }
            assert_eq!(String::from(a), b);
        }
    }
    #[test]
    fn bytes_are_written_behind_the_text() {
        for start in [0, 1, 22, 23, 24, 25, 60] {
            for n in [0u64, 1, 22, 23, 24, 25, 100] {
                let mut s = Str::from("x".repeat(start).as_str());
                let done = s.push_with(n, |to| {
                    assert_eq!(to.len() as u64, n);
                    to.fill(b'y');
                    n - 1
                });
                let inside = start <= INLINE && n as usize <= INLINE - start.min(INLINE);
                assert_eq!(done, n > 0 && !inside, "{start} {n}");
                assert_eq!(
                    s,
                    "x".repeat(start) + &"y".repeat(if done { n as usize - 1 } else { 0 })
                );
            }
        }
    }

    #[test]
    fn text_goes_to_another_thread_and_is_freed_there() {
        for n in [0, 1, 22, 23, 24, 25, 4097] {
            let s = Str::from("x".repeat(n).as_str());
            let c = s.clone();
            std::thread::scope(|t| {
                t.spawn(move || assert_eq!(s.len(), n));
                assert_eq!(c, "x".repeat(n));
            });
            assert_eq!(c.parts().1, n as u64);
        }
    }

    trait IntoStr {
        fn try_into_str(self) -> Str;
    }
    impl IntoStr for Vec<u8> {
        fn try_into_str(self) -> Str {
            Str::from_utf8(self).unwrap()
        }
    }

    /// Capacities as Blood has them.
    #[test]
    fn a_block_has_the_size_of_its_class() {
        for (n, want) in [
            (24, 24),
            (25, 56),
            (57, 64),
            (65, 96),
            (97, 128),
            (3000, 3072),
            (4096, 4096),
            (4097, 8192),
            (9000, 16384),
        ] {
            assert_eq!(room(n), want);
            assert_eq!(Str::from("x".repeat(n).as_str()).capacity(), want);
        }
        assert_eq!(Str::from("x".repeat(INLINE).as_str()).capacity(), INLINE);
        let long: &'static str = "a text of the program that is longer than 23 bytes";
        assert_eq!(Str::lit(long).clone().as_ptr(), long.as_ptr());
    }
}
/// A set shows like a list of what it holds.
impl<T: Piece> Piece for crate::Set<T> {
    fn size(&self) -> usize {
        2 + self
            .items_view()
            .iter()
            .map(|v| 2 + v.size())
            .sum::<usize>()
    }
    fn put(&self, s: &mut Str) {
        s.push('[');
        for (i, v) in self.items_view().iter().enumerate() {
            if i > 0 {
                s.push_str(", ");
            }
            v.put(s);
        }
        s.push(']');
    }
}
