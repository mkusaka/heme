//! 64-bit native Blood handle storage. These values do not manage ownership in Rust.

use crate::{P, Slice};

#[repr(C)]
pub struct Buf<T> {
    pub data: P<T>,
    pub len: u64,
    pub cap: u64,
}

impl<T> Copy for Buf<T> {}
impl<T> Clone for Buf<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Buf<T> {
    #[inline(always)]
    pub fn elem_size(self) -> u64 {
        std::mem::size_of::<T>() as u64
    }

    #[inline(always)]
    pub fn empty() -> Self {
        Self {
            data: P::from_raw(std::ptr::null_mut()),
            len: 0,
            cap: 0,
        }
    }
}

impl<T> P<Buf<T>> {
    #[inline(always)]
    pub fn set_len(self, len: u64) {
        self.project::<u64>(std::mem::offset_of!(Buf<T>, len))
            .write(len);
    }
}

/// The compiler's native string handle. For SSO the first 23 bytes are inline payload,
/// not a pointer and a length. Only a place can produce a view into those bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Str {
    pub data: P<u8>,
    pub len_word: u64,
    pub cap: u64,
}

impl Str {
    #[inline(always)]
    pub fn empty() -> Self {
        Self {
            data: P::from_raw(std::ptr::null_mut()),
            len_word: 0,
            cap: 0,
        }
    }

    /// `bytes` is the generated literal's underlying storage including its zero terminator.
    #[inline(always)]
    pub fn literal(bytes: &'static [u8]) -> Self {
        Self {
            data: P::from_raw(bytes.as_ptr().cast_mut()),
            len_word: (bytes.len() - 1) as u64,
            cap: 0,
        }
    }

    /// Constructs the three words published by the closed standard runtime.
    /// The first word of an SSO value is inline bytes, not an exposed address.
    pub fn from_words(data: u64, len_word: u64, cap: u64, sso_ceil: u64) -> Self {
        let data = if (cap as i64) < (sso_ceil as i64) {
            P::from_raw(std::ptr::without_provenance_mut(data as usize))
        } else {
            P::from_address(data)
        };
        Self {
            data,
            len_word,
            cap,
        }
    }

    /// A scheduler can transport these words through integer atomics. Only an
    /// external data pointer is exposed; inline bytes are kept as raw bits.
    pub fn task_words(self, sso_ceil: u64) -> [u64; 3] {
        let data = if (self.cap as i64) < (sso_ceil as i64) {
            self.data.as_raw().addr() as u64
        } else {
            self.data.expose_address()
        };
        [data, self.len_word, self.cap]
    }

    #[inline(always)]
    pub fn from_view(view: Slice<u8>, borrowed_cap: u64) -> Self {
        Self {
            data: view.data,
            len_word: view.len,
            cap: borrowed_cap,
        }
    }
}

impl P<Str> {
    /// Updates only the length word of a checked non-inline string header.
    pub fn set_len(self, len: u64) {
        self.project::<u64>(std::mem::offset_of!(Str, len_word))
            .write(len);
    }

    #[inline(always)]
    pub fn borrow_text(
        self,
        sso_ceil: u64,
        tag_shift: u32,
        len_mask: u64,
        borrowed_cap: u64,
    ) -> Str {
        let (view, cap) = self.text_parts_with_cap(sso_ceil, tag_shift, len_mask);
        Str::from_view(view, if cap == 0 { 0 } else { borrowed_cap })
    }

    #[inline(always)]
    pub fn text_parts(self, sso_ceil: u64, tag_shift: u32, len_mask: u64) -> Slice<u8> {
        self.text_parts_with_cap(sso_ceil, tag_shift, len_mask).0
    }

    #[inline(always)]
    pub fn text_parts_with_cap(
        self,
        sso_ceil: u64,
        tag_shift: u32,
        len_mask: u64,
    ) -> (Slice<u8>, u64) {
        let cap = self.project::<u64>(16).read();
        let view = if (cap as i64) < (sso_ceil as i64) {
            Slice {
                data: self.project(0),
                len: (cap >> tag_shift) & len_mask,
            }
        } else {
            let s = self.read();
            Slice {
                // A job slot may have transported this pointer word as an
                // integer. Its packet producer exposed the pointer before copying.
                data: P::from_address(s.data.expose_address()),
                len: s.len_word,
            }
        };
        (view, cap)
    }
}

impl Slice<u8> {
    /// Matches the native unchecked little-endian inline packer. Loads stay
    /// within the checked byte extent, even for null empty slices and tails.
    #[inline(always)]
    pub fn try_pack_sso_le(self, tag_base: u64, sso_ceil: u64) -> Option<Str> {
        let len = usize::try_from(self.len).ok()?;
        let p = self.data;
        let load32 = |at| u64::from(u32::from_le(p.project::<u32>(at).read()));
        let load64 = |at| u64::from_le(p.project::<u64>(at).read());
        let (first, second, tail) = match len {
            0 => (0, 0, 0),
            1 => (u64::from(p.read()), 0, 0),
            2..=3 => {
                let low = u64::from(u16::from_le(p.project::<u16>(0).read()));
                let high = if len == 3 {
                    u64::from(p.element(2).read()) << 16
                } else {
                    0
                };
                (low | high, 0, 0)
            }
            4..=7 => (load32(0) | (load32(len - 4) << (8 * (len - 4))), 0, 0),
            8 => (load64(0), 0, 0),
            9..=15 => (load64(0), load64(len - 8) >> (8 * (16 - len)), 0),
            16 => (load64(0), load64(8), 0),
            17..=23 => (load64(0), load64(8), load64(len - 8) >> (8 * (24 - len))),
            _ => return None,
        };
        Some(Str::from_words(
            first,
            second,
            tail | ((tag_base | self.len) << 56),
            sso_ceil,
        ))
    }

    #[inline(always)]
    pub fn byte_eq(self, other: Self) -> bool {
        if self.len != other.len {
            return false;
        }
        if self.len == 0 {
            return true;
        }
        // SAFETY: The checked text operation lends both byte spans for this comparison.
        // Each nonempty header has a live, immutable, initialized extent of exactly its length.
        unsafe {
            let a = std::slice::from_raw_parts(self.data.as_raw(), self.len as usize);
            let b = std::slice::from_raw_parts(other.data.as_raw(), other.len as usize);
            a == b
        }
    }

    /// Compare against a checked literal without decoding a second header.
    #[inline(always)]
    pub fn byte_eq_literal<const N: usize>(self, literal: &[u8; N]) -> bool {
        if self.len != N as u64 {
            return false;
        }
        if N == 0 {
            return true;
        }
        // SAFETY: Blood's live byte view contains exactly the checked nonzero
        // extent, and both inputs are read-only through this comparison.
        let bytes = unsafe { &*self.data.as_raw().cast::<[u8; N]>() };
        bytes == literal
    }

    #[inline(always)]
    pub fn utf8_boundary(self, index: u64) -> bool {
        index == self.len
            || (index < self.len && self.data.element(index as usize).read() & 0xc0 != 0x80)
    }
}

#[cfg(test)]
mod tests {
    use super::{Buf, Str};
    use crate::{P, Slice, Slot};

    const CEIL: u64 = 0xa000_0000_0000_0000;
    const SHIFT: u32 = 56;
    const MASK: u64 = 31;

    #[test]
    fn unchecked_inline_pack_preserves_all_bytes_tags_and_zero_padding() {
        let input = std::array::from_fn::<_, 24, _>(|i| 0x80 + i as u8);
        for len in 0..=23 {
            let data = if len == 0 {
                P::from_raw(std::ptr::null_mut())
            } else {
                // An unaligned suffix that ends exactly at the array boundary.
                P::from_raw(input.as_ptr().wrapping_add(24 - len).cast_mut())
            };
            let bytes = Slice { data, len: len as u64 };
            let packed = bytes.try_pack_sso_le(0x80, CEIL).unwrap();
            let mut expected = [0u8; 24];
            expected[..len].copy_from_slice(&input[24 - len..]);
            expected[23] = 0x80 | len as u8;
            assert_eq!(
                (packed.data.as_raw().addr() as u64).to_le_bytes(),
                expected[0..8]
            );
            assert_eq!(packed.len_word.to_le_bytes(), expected[8..16]);
            assert_eq!(packed.cap.to_le_bytes(), expected[16..24]);
        }
        let beyond_inline = Slice {
            data: P::from_raw(std::ptr::null_mut()),
            len: 24,
        };
        assert!(beyond_inline.try_pack_sso_le(0x80, CEIL).is_none());
    }

    #[test]
    fn literal_equality_checks_extent_before_reading_bytes() {
        let null = P::from_raw(std::ptr::null_mut());
        assert!(Slice { data: null, len: 0 }.byte_eq_literal(b""));
        assert!(!Slice { data: null, len: 0 }.byte_eq_literal(b"x"));
        let input = *b"!a\0bc";
        let view = Slice {
            data: P::from_raw(input.as_ptr().wrapping_add(1).cast_mut()),
            len: 4,
        };
        assert!(view.byte_eq_literal(b"a\0bc"));
        assert!(!view.byte_eq_literal(b"a\0bd"));
        assert!(!view.byte_eq_literal(b"a\0b"));
    }

    #[test]
    fn buffer_length_write_preserves_address_and_capacity() {
        let storage = Slot::<[u16; 3]>::uninit();
        let data = storage.ptr().project::<u16>(0);
        let handle = Slot::<Buf<u16>>::uninit();
        let p = handle.ptr();
        p.write(Buf {
            data,
            len: 3,
            cap: 4,
        });
        p.set_len(1);
        let b = p.read();
        assert_eq!(b.data.as_raw(), data.as_raw());
        assert_eq!(b.len, 1);
        assert_eq!(b.cap, 4);
    }

    #[test]
    fn heap_text_tail_move_keeps_the_address_and_capacity() {
        let bytes = Slot::with(*b"abcdef__");
        let data = bytes.ptr().project::<u8>(0);
        let home = Slot::with(Str {
            data,
            len_word: 3,
            cap: 8,
        });
        crate::memory::move_bytes(data.expose_address(), 3, data.expose_address(), 1, 4);
        home.ptr().set_len(7);
        let header = home.ptr().read();
        assert_eq!(bytes.ptr().read(), *b"abcbcde_");
        assert_eq!(header.data.as_raw(), data.as_raw());
        assert_eq!((header.len_word, header.cap), (7, 8));
    }

    #[test]
    fn runtime_words_preserve_inline_text_and_the_capacity_tag() {
        let bytes = u64::from_ne_bytes([b'x', b'y', 0, 0, 0, 0, 0, 0]);
        let cap = 0x8200_0000_0000_0000;
        let slot = Slot::with(Str::from_words(bytes, 0, cap, CEIL));
        let (view, tag) = slot.ptr().text_parts_with_cap(CEIL, SHIFT, MASK);
        assert_eq!(tag, cap);
        assert_eq!(view.len, 2);
        assert_eq!(view.data.read(), b'x');
        assert_eq!(view.data.element(1).read(), b'y');
    }

    #[test]
    fn scheduler_string_words_preserve_external_provenance_and_inline_storage() {
        let external = Str::literal(b"remote\0");
        let transported = Slot::with(external.task_words(CEIL));
        let view = transported.ptr().project::<Str>(0).text_parts(CEIL, SHIFT, MASK);
        assert_eq!(view.len, 6);
        assert_eq!(view.data.read(), b'r');

        let bytes = u64::from_ne_bytes([b'x', b'y', 0, 0, 0, 0, 0, 0]);
        let inline = Str::from_words(bytes, 0, 0x8200_0000_0000_0000, CEIL);
        let transported = Slot::with(inline.task_words(CEIL));
        let view = transported.ptr().project::<Str>(0).text_parts(CEIL, SHIFT, MASK);
        assert_eq!(view.len, 2);
        assert_eq!(view.data.as_raw(), transported.ptr().project::<u8>(0).as_raw());
        assert_eq!(view.data.element(1).read(), b'y');
    }

    #[test]
    fn copied_aggregate_can_rehome_an_inline_field_to_its_lender() {
        use std::mem::offset_of;

        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Record {
            code: u8,
            text: [Str; 2],
        }

        let inline = |byte| {
            Str::from_words(
                u64::from_ne_bytes([byte, 0, 0, 0, 0, 0, 0, 0]),
                0,
                0x8100_0000_0000_0000,
                CEIL,
            )
        };
        let source = Slot::with(Record {
            code: 7,
            text: [inline(b'a'), inline(b'b')],
        });
        let result = {
            let copy = Slot::with(source.ptr().read());
            let src = source.ptr().project::<Str>(offset_of!(Record, text));
            let dst = copy.ptr().project::<Str>(offset_of!(Record, text));
            for i in 0..2 {
                dst.element(i).write(src.element(i).borrow_text(
                    CEIL,
                    SHIFT,
                    MASK,
                    0xb000_0000_0000_0000,
                ));
            }
            copy.ptr().read()
        };
        assert_eq!(result.code, 7);
        let src = source.ptr().project::<Str>(offset_of!(Record, text));
        for i in 0..2 {
            assert_eq!(
                result.text[i].data.as_raw(),
                src.element(i).project::<u8>(0).as_raw()
            );
            assert_eq!(result.text[i].len_word, 1);
            assert_eq!(result.text[i].data.read(), b'a' + i as u8);
        }
    }

    #[test]
    fn text_parts_use_the_native_inline_storage_and_byte_offsets() {
        use std::mem::{offset_of, size_of};
        assert_eq!(size_of::<Str>(), 24);
        assert_eq!(size_of::<Buf<u8>>(), 24);
        assert_eq!(offset_of!(Str, cap), 16);
        let inline = Slot::<Str>::uninit();
        let external = Slot::<Str>::uninit();
        let p = inline.ptr();
        p.project::<[u8; 16]>(0)
            .write([0xc3, 0xa9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        p.project::<u64>(16).write(0x8200_0000_0000_0000);
        external.ptr().write(Str::literal("é\0".as_bytes()));
        let view = p.text_parts(CEIL, SHIFT, MASK);
        assert_eq!(view.data.as_raw(), p.project::<u8>(0).as_raw());
        assert_eq!(view.len, 2);
        assert!(view.byte_eq(external.ptr().text_parts(CEIL, SHIFT, MASK)));
        assert!(view.utf8_boundary(0));
        assert!(!view.utf8_boundary(1));
        assert!(view.utf8_boundary(2));
        assert!(!view.utf8_boundary(3));
        let marker = 0xb000_0000_0000_0000;
        let loan = p.borrow_text(CEIL, SHIFT, MASK, marker);
        assert_eq!(loan.data.as_raw(), view.data.as_raw());
        assert_eq!(loan.len_word, 2);
        assert_eq!(loan.cap, marker);
        assert_eq!(external.ptr().borrow_text(CEIL, SHIFT, MASK, marker).cap, 0);
    }
}
