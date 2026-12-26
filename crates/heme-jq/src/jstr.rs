//! A growable, reference-counted UTF-8 string behind one thin pointer. It keeps `Value` at 16
//! bytes, stores header and bytes in one allocation, and lets a sole owner append in place.
use std::alloc::{Layout, alloc, dealloc, handle_alloc_error, realloc};
use std::cell::Cell;
use std::fmt;
use std::marker::PhantomData;
use std::ops::Deref;
use std::ptr::NonNull;

#[repr(C)]
struct Header {
    refs: Cell<usize>,
    len: usize,
    cap: usize,
}

const HEAD: usize = size_of::<Header>();

pub struct JStr {
    ptr: NonNull<Header>,
    _owns: PhantomData<Header>,
}

fn layout(cap: usize) -> Layout {
    let size = HEAD.checked_add(cap).expect("string too long");
    Layout::from_size_align(size, align_of::<Header>()).expect("string too long")
}

impl JStr {
    pub fn with_capacity(cap: usize) -> JStr {
        let l = layout(cap);
        // SAFETY: the layout is never zero-sized because it includes the header.
        let raw = unsafe { alloc(l) }.cast::<Header>();
        let Some(ptr) = NonNull::new(raw) else {
            handle_alloc_error(l)
        };
        // SAFETY: `ptr` is a fresh allocation, aligned and large enough for the header.
        unsafe {
            ptr.as_ptr().write(Header {
                refs: Cell::new(1),
                len: 0,
                cap,
            });
        }
        JStr {
            ptr,
            _owns: PhantomData,
        }
    }

    pub fn new(s: &str) -> JStr {
        let mut out = JStr::with_capacity(s.len());
        out.push_str(s);
        out
    }

    fn head(&self) -> &Header {
        // SAFETY: the header stays initialized while any owner lives.
        unsafe { self.ptr.as_ref() }
    }

    fn data(&self) -> *mut u8 {
        // SAFETY: the bytes start right after the header in the same allocation.
        unsafe { self.ptr.as_ptr().cast::<u8>().add(HEAD) }
    }

    pub fn as_str(&self) -> &str {
        // SAFETY: only `push_str` writes the bytes, so the first `len` are initialized UTF-8.
        unsafe {
            std::str::from_utf8_unchecked(std::slice::from_raw_parts(self.data(), self.head().len))
        }
    }

    /// Appends in place when this is the only owner, otherwise copies first.
    pub fn push_str(&mut self, s: &str) {
        let (len, cap, shared) = {
            let h = self.head();
            (h.len, h.cap, h.refs.get() != 1)
        };
        let need = len.checked_add(s.len()).expect("string too long");
        if shared {
            let mut own = JStr::with_capacity(need);
            own.push_str(self.as_str());
            *self = own;
        } else if need > cap {
            let grown = need.max(cap * 2).max(16);
            let new = layout(grown);
            // SAFETY: sole owner; the pointer came from this allocator with `layout(cap)`.
            let raw = unsafe { realloc(self.ptr.as_ptr().cast(), layout(cap), new.size()) };
            let Some(ptr) = NonNull::new(raw.cast::<Header>()) else {
                handle_alloc_error(new)
            };
            self.ptr = ptr;
            // SAFETY: sole owner of a live header.
            unsafe { (*self.ptr.as_ptr()).cap = grown };
        }
        // SAFETY: sole owner, the capacity covers `need`, and `s` cannot overlap a buffer that
        // is borrowed mutably here.
        unsafe {
            std::ptr::copy_nonoverlapping(s.as_ptr(), self.data().add(len), s.len());
            (*self.ptr.as_ptr()).len = need;
        }
    }
}

impl Clone for JStr {
    fn clone(&self) -> JStr {
        let r = &self.head().refs;
        r.set(r.get() + 1);
        JStr {
            ptr: self.ptr,
            _owns: PhantomData,
        }
    }
}

impl Drop for JStr {
    fn drop(&mut self) {
        let (n, cap) = (self.head().refs.get(), self.head().cap);
        if n == 1 {
            // SAFETY: the last owner frees the allocation with the layout it was made with.
            unsafe { dealloc(self.ptr.as_ptr().cast(), layout(cap)) };
        } else {
            self.head().refs.set(n - 1);
        }
    }
}

impl Deref for JStr {
    type Target = str;
    fn deref(&self) -> &str {
        self.as_str()
    }
}
impl PartialEq for JStr {
    fn eq(&self, o: &JStr) -> bool {
        self.ptr == o.ptr || self.as_str() == o.as_str()
    }
}
impl Eq for JStr {}
impl std::hash::Hash for JStr {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.as_str().hash(h);
    }
}
impl std::borrow::Borrow<str> for JStr {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}
impl From<&str> for JStr {
    fn from(s: &str) -> JStr {
        JStr::new(s)
    }
}
impl From<String> for JStr {
    fn from(s: String) -> JStr {
        JStr::new(&s)
    }
}
impl fmt::Debug for JStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_str().fmt(f)
    }
}
impl fmt::Display for JStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self)
    }
}

#[cfg(test)]
mod tests {
    use super::JStr;

    #[test]
    fn append_does_not_change_other_owners() {
        let mut a = JStr::new("ab");
        let b = a.clone();
        a.push_str("cd");
        for _ in 0..100 {
            a.push_str("é");
        }
        assert_eq!(b.as_str(), "ab");
        assert_eq!(a.len(), 204);
        assert!(a.starts_with("abcdé"));
        drop(b);
        assert_eq!(JStr::new("").as_str(), "");
    }
}
