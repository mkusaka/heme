//! `Str`: a single-allocation, reference-counted byte string.
//!
//! AWK programs copy strings between variables, arrays and fields all the time and
//! also build them with `s = s x`. A thin pointer to a counted buffer keeps `Value`
//! at 16 bytes, makes copies free, and lets a uniquely owned string grow in place.
//! The type is deliberately not `Send`: the interpreter is single threaded.

use std::alloc::{Layout, alloc, dealloc, handle_alloc_error, realloc};
use std::ptr::NonNull;

#[repr(C)]
struct Header {
    refs: u32,
    len: u32,
    cap: u32,
}

const HEADER: usize = size_of::<Header>();
/// Smallest data capacity; with the header this fills a 32-byte allocation.
const MIN_CAP: usize = 32 - HEADER;
/// Uniquely owned buffers above this capacity are not reused for much shorter strings.
pub const REUSE_CAP: usize = 65_536;

/// `None` is the empty string, so empty values never allocate.
pub struct Str(Option<NonNull<Header>>);

#[cfg(test)]
thread_local! {
    static LIVE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Number of strings on the heap of this thread.
#[cfg(test)]
pub fn live() -> usize {
    LIVE.get()
}

fn layout(cap: usize) -> Layout {
    Layout::from_size_align(HEADER + cap, align_of::<Header>()).expect("string layout")
}

/// The capacity after `cap` for a string of `need` bytes: twice as much until it fits
/// (`next_grow_cap`).
fn grown(mut cap: usize, need: usize) -> usize {
    assert!(need <= u32::MAX as usize, "string capacity");
    while cap < need {
        cap *= 2;
    }
    cap.min(u32::MAX as usize)
}

impl Str {
    pub const EMPTY: Str = Str(None);

    fn with_cap(cap: usize) -> NonNull<Header> {
        let cap = cap.max(MIN_CAP);
        assert!(cap <= u32::MAX as usize, "string capacity");
        let l = layout(cap);
        // SAFETY: the layout always has a non-zero size.
        let p = unsafe { alloc(l) }.cast::<Header>();
        let Some(p) = NonNull::new(p) else {
            handle_alloc_error(l)
        };
        #[cfg(test)]
        LIVE.set(LIVE.get() + 1);
        // SAFETY: `p` is a fresh allocation, aligned for and at least as big as `Header`.
        unsafe {
            p.write(Header {
                refs: 1,
                len: 0,
                cap: cap as u32,
            })
        };
        p
    }

    pub fn new(s: &[u8]) -> Str {
        Str::concat(&[s])
    }

    /// Concatenates `parts` into one fresh allocation.
    pub fn concat(parts: &[&[u8]]) -> Str {
        let n: usize = parts.iter().map(|p| p.len()).sum();
        if n == 0 {
            return Str(None);
        }
        let mut s = Str(Some(Str::with_cap(n)));
        for p in parts {
            s.push(p);
        }
        s
    }

    fn header(&self) -> Option<&Header> {
        // SAFETY: a live `Str` holds one reference, so the header stays allocated.
        self.0.map(|p| unsafe { &*p.as_ptr() })
    }

    pub fn len(&self) -> usize {
        self.header().map_or(0, |h| h.len as usize)
    }

    #[cfg(test)]
    pub fn refs(&self) -> u32 {
        self.header().map_or(0, |h| h.refs)
    }

    #[cfg(test)]
    pub fn cap(&self) -> usize {
        self.header().map_or(0, |h| h.cap as usize)
    }

    pub fn as_bytes(&self) -> &[u8] {
        match self.0 {
            None => &[],
            // SAFETY: the first `len` data bytes are initialized and follow the header
            // in the same allocation. Writers need `&mut self` and a count of one, so
            // nobody mutates them while this borrow lives.
            Some(p) => unsafe {
                let data = p.as_ptr().cast::<u8>().add(HEADER);
                std::slice::from_raw_parts(data, (*p.as_ptr()).len as usize)
            },
        }
    }

    /// Appends `s`, growing in place when this is the only owner.
    pub fn push(&mut self, s: &[u8]) {
        if s.is_empty() {
            return;
        }
        let len = self.len();
        let need = len + s.len();
        let p = match (self.0, self.header()) {
            (Some(p), Some(h)) if h.refs == 1 => {
                if need <= h.cap as usize {
                    p
                } else {
                    let cap = grown(h.cap as usize, need);
                    // SAFETY: `p` was allocated with `layout(h.cap)` and is uniquely owned;
                    // the new size is non-zero and does not overflow.
                    let q =
                        unsafe { realloc(p.as_ptr().cast(), layout(h.cap as usize), HEADER + cap) }
                            .cast::<Header>();
                    let Some(q) = NonNull::new(q) else {
                        handle_alloc_error(layout(cap))
                    };
                    // SAFETY: `realloc` kept the header contents.
                    unsafe { (*q.as_ptr()).cap = cap as u32 };
                    self.0 = Some(q);
                    q
                }
            }
            _ => {
                let q = Str::with_cap(if len == 0 { need } else { need * 2 });
                // SAFETY: `q` has room for `len` bytes and is a distinct allocation.
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        self.as_bytes().as_ptr(),
                        q.as_ptr().cast::<u8>().add(HEADER),
                        len,
                    );
                    (*q.as_ptr()).len = len as u32;
                }
                *self = Str(Some(q));
                q
            }
        };
        // SAFETY: `p` is uniquely owned with capacity `need`; `s` cannot point into it
        // because that would require a shared borrow of `self`.
        unsafe {
            std::ptr::copy_nonoverlapping(
                s.as_ptr(),
                p.as_ptr().cast::<u8>().add(HEADER + len),
                s.len(),
            );
            (*p.as_ptr()).len = need as u32;
        }
    }

    /// Empties the string and makes room for `n` bytes, with the same rules as `assign`.
    pub fn restart(&mut self, n: usize) {
        if let (Some(p), Some(h)) = (self.0, self.header())
            && h.refs == 1
            && h.cap as usize >= n
            && (h.cap as usize <= REUSE_CAP || n > REUSE_CAP)
        {
            // SAFETY: uniquely owned, and no byte has to be initialized for length 0.
            unsafe { (*p.as_ptr()).len = 0 };
            return;
        }
        // The old buffer goes first, so that there are never two large ones.
        *self = Str::EMPTY;
        if n > 0 {
            *self = Str(Some(Str::with_cap(n)));
        }
    }

    /// Replaces the contents, reusing a uniquely owned buffer unless it is large and `s` is not.
    pub fn assign(&mut self, s: &[u8]) {
        if s.is_empty() {
            *self = Str::EMPTY;
            return;
        }
        self.restart(s.len());
        self.push(s);
    }
}

impl Clone for Str {
    fn clone(&self) -> Str {
        if let Some(p) = self.0 {
            // SAFETY: the header is live and only this thread touches the count.
            unsafe {
                let r = &mut (*p.as_ptr()).refs;
                *r = r.checked_add(1).expect("string reference count");
            }
        }
        Str(self.0)
    }
}

impl Drop for Str {
    fn drop(&mut self) {
        if let Some(p) = self.0 {
            // SAFETY: this `Str` owns one reference; the last owner frees the
            // allocation with the layout it was created with.
            unsafe {
                let h = p.as_ptr();
                (*h).refs -= 1;
                if (*h).refs == 0 {
                    dealloc(h.cast(), layout((*h).cap as usize));
                    #[cfg(test)]
                    LIVE.set(LIVE.get() - 1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_strings_copy_on_append() {
        let mut a = Str::new(b"abc");
        let b = a.clone();
        a.push(b"def");
        assert_eq!((a.as_bytes(), b.as_bytes()), (&b"abcdef"[..], &b"abc"[..]));
    }

    #[test]
    fn grows_and_reassigns() {
        let mut a = Str::EMPTY;
        let mut want = Vec::new();
        for i in 0..5000u32 {
            let piece = i.to_string();
            a.push(piece.as_bytes());
            want.extend_from_slice(piece.as_bytes());
        }
        assert_eq!(a.as_bytes(), want);
        a.assign(b"short");
        assert_eq!(a.as_bytes(), b"short");
        a.assign(b"");
        assert!(a.as_bytes().is_empty());
        assert_eq!(Str::concat(&[b"x", b"", b"yz"]).as_bytes(), b"xyz");
    }
}
