//! Checked C argv staging: one allocation for the pointer table and all terminated strings.
use crate::{P, Slice, Str, memory};
use core::ffi::c_char;

fn parts(items: Slice<Str>, index: u64, sso: (u64, u32, u64)) -> Slice<u8> {
    items
        .data
        .element(index as usize)
        .text_parts(sso.0, sso.1, sso.2)
}

/// Scan the original loan before staging any C string argument at this call site.
pub fn argv_valid(items: Slice<Str>, sso: (u64, u32, u64)) -> bool {
    (0..items.len).all(|index| !super::contains_nul(parts(items, index, sso)))
}

pub struct CArgvTemp {
    heap: u64,
}

impl CArgvTemp {
    pub fn as_ptr(&self) -> *const *mut c_char {
        P::<*mut c_char>::from_address(self.heap)
            .as_raw()
            .cast_const()
    }

    pub fn release(self) {
        memory::dealloc(self.heap);
    }
}

/// Stage the validated strings with a null pointer terminator. Blood's native argv helper makes
/// a sizing pass, then writes a pointer table followed by all payloads in a single libc block.
pub fn stage_c_argv(items: Slice<Str>, sso: (u64, u32, u64)) -> Option<CArgvTemp> {
    let pointer_size = size_of::<*mut c_char>() as u64;
    let limit = i64::MAX as u64;
    let table = items.len.checked_add(1)?.checked_mul(pointer_size)?;
    if table > limit {
        return None;
    }
    let mut total = table;
    for index in 0..items.len {
        let n = parts(items, index, sso).len;
        if n >= limit - total {
            return None;
        }
        total += n + 1;
    }
    let heap = memory::alloc(total);
    if heap == 0 {
        return None;
    }
    let pointers = P::<*mut c_char>::from_address(heap);
    let mut offset = table;
    for index in 0..items.len {
        let bytes = parts(items, index, sso);
        pointers
            .element(index as usize)
            .write(P::<c_char>::from_address(heap + offset).as_raw());
        if bytes.len != 0 {
            memory::copy(heap, offset, bytes.data.expose_address(), 0, bytes.len);
        }
        memory::store_u8(heap, offset + bytes.len, 0);
        offset += bytes.len + 1;
    }
    pointers
        .element(items.len as usize)
        .write(core::ptr::null_mut());
    Some(CArgvTemp { heap })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argv_keeps_empty_arguments_and_ends_with_a_null_pointer() {
        let values = [Str::literal(b"abc\0"), Str::literal(b"\0")];
        let slice = Slice {
            data: P::from_raw(values.as_ptr().cast_mut()),
            len: 2,
        };
        let argv = stage_c_argv(slice, (0, 0, 0)).unwrap();
        let p = P::from_raw(argv.as_ptr().cast_mut());
        let first = p.read();
        let second = p.element(1).read();
        assert_eq!(second.addr(), first.addr() + 4);
        assert!(p.element(2).read().is_null());
        assert_eq!(P::from_raw(first.cast::<u8>()).read(), b'a');
        assert_eq!(P::from_raw(second.cast::<u8>()).read(), 0);
        argv.release();
    }
}
