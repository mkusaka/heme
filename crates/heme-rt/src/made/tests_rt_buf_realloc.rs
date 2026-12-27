//! Translated from `std.tests.rt_buf_realloc`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/rt/buf_realloc_tests.blood
#[test]
#[cfg(test)]
fn slice_copy_from_copies_all_lengths_and_element_widths_with_no_allocation_and_keeps_destination_tails()
 {
    rt::testing::check(|| {
        for &n in [
            0u64, 1u64, 2u64, 3u64, 4u64, 5u64, 6u64, 7u64, 8u64, 9u64, 15u64, 16u64, 17u64, 31u64,
            32u64, 33u64, 37u64,
        ]
        .iter()
        {
            let src_u8 = &mut rt::filled::<u8>(0, n)[..];
            for i in 0..n {
                src_u8[i as usize] = (i * 13 + 5) as u8;
            }
            let dst_u8 = &mut rt::filled::<u8>(0xEE, n + 3)[..];
            for i in 0..n + 3 {
                dst_u8[i as usize] = 0xEE;
            }
            let before = heap_allocs();
            assert_eq!(rt::slice::copy_from::<u8>(dst_u8, src_u8), n);
            assert_eq!(heap_allocs(), before);
            for i in 0..n {
                assert_eq!(dst_u8[i as usize], src_u8[i as usize]);
            }
            for i in n..n + 3 {
                assert_eq!(dst_u8[i as usize], 0xEE);
            }
            let src_u32 = &mut rt::filled::<u32>(0, n)[..];
            for i in 0..n {
                src_u32[i as usize] = (i * 37 + 11) as u32;
            }
            let dst_u32 = &mut rt::filled::<u32>(0, n + 2)[..];
            for i in 0..n + 2 {
                dst_u32[i as usize] = 0xDEADBEEF;
            }
            assert_eq!(rt::slice::copy_from::<u32>(dst_u32, src_u32), n);
            for i in 0..n {
                assert_eq!(dst_u32[i as usize], src_u32[i as usize]);
            }
            for i in n..n + 2 {
                assert_eq!(dst_u32[i as usize], 0xDEADBEEF);
            }
            let src_u64 = &mut rt::filled::<u64>(0, n)[..];
            for i in 0..n {
                src_u64[i as usize] = i * 0x0101_0101 + 7;
            }
            let dst_u64 = &mut rt::filled::<u64>(0, n)[..];
            for i in 0..n {
                dst_u64[i as usize] = 0xFFFF_FFFF_FFFF_FFFF;
            }
            assert_eq!(rt::slice::copy_from::<u64>(dst_u64, src_u64), n);
            for i in 0..n {
                assert_eq!(dst_u64[i as usize], src_u64[i as usize]);
            }
        }
        // Longer source truncates to the destination and never touches the source tail.
        // Longer source truncates to the destination and never touches the source tail.
        let long_src = &mut rt::filled::<u32>(0, 20)[..];
        for i in 0..20u64 {
            long_src[i as usize] = (i + 1) as u32;
        }
        let short_dst = &mut rt::filled::<u32>(0, 7)[..];
        assert_eq!(rt::slice::copy_from::<u32>(short_dst, long_src), 7);
        for i in 0..7u64 {
            assert_eq!(short_dst[i as usize], (i + 1) as u32);
        }
        for i in 7u64..20 {
            assert_eq!(long_src[i as usize], (i + 1) as u32);
        }
        Ok(())
    });
}

// std/rt/buf_realloc_tests.blood
#[test]
#[cfg(test)]
fn vec_bytes_and_32_byte_aligned_items_grow_and_shrink_across_16_8192_boundaries_with_non_zero_fills_under_the_active_sanit()
 {
    rt::testing::check(|| {
        assert!(
            std::mem::align_of::<RRAligned32>() as u64 == 32
                && std::mem::size_of::<RRAligned32>() as u64 == 32
        );
        let mut v: Vec<u64> = Vec::new();
        for i in 0..1100u64 {
            v.push(i * 7 + 3);
        }
        assert_eq!(v.len() as u64, 1100);
        for i in 0..1100u64 {
            assert_eq!(v[i as usize], i * 7 + 3);
        }
        v.truncate(17);
        assert_eq!(v.len() as u64, 17);
        for i in 0..17u64 {
            assert_eq!(v[i as usize], i * 7 + 3);
        }
        for i in 17u64..300 {
            v.push(i * 7 + 3);
        }
        for i in 0..300u64 {
            assert_eq!(v[i as usize], i * 7 + 3);
        }
        let words: Vec<u32> = vec![0xA5A5_5A5A; 257];
        assert_eq!(words.len() as u64, 257);
        for i in 0..257u64 {
            assert_eq!(words[i as usize], 0xA5A5_5A5A);
        }
        let bytes: Vec<u8> = vec![0x7E; 4099];
        assert_eq!(bytes.len() as u64, 4099);
        for i in 0..4099u64 {
            assert_eq!(bytes[i as usize], 0x7E);
        }
        let mut b: Bytes = Bytes::new();
        let mut prev: u64 = 0;
        for &n in [
            16u64, 17u64, 33u64, 57u64, 65u64, 121u64, 129u64, 249u64, 257u64, 505u64, 513u64,
            1017u64, 1025u64, 2041u64, 2049u64, 4089u64, 4097u64, 8192u64, 8193u64,
        ]
        .iter()
        {
            b.resize(n as usize, 0x5A);
            for i in prev..n {
                assert_eq!(b[i as usize], 0x5A);
            }
            prev = n;
        }
        b.resize(37, 0);
        assert_eq!(b.len() as u64, 37);
        for i in 0..37u64 {
            assert_eq!(b[i as usize], 0x5A);
        }
        b.resize(5000, 0xC3);
        for i in 0..37u64 {
            assert_eq!(b[i as usize], 0x5A);
        }
        for i in 37u64..5000 {
            assert_eq!(b[i as usize], 0xC3);
        }
        let mut al = Vec::new();
        for i in 0..300u64 {
            al.push(RRAligned32 {
                a: i,
                b: i * 3 + 1,
                c: i * 5 + 2,
                d: i * 7 + 3,
            });
        }
        assert_eq!(al.len() as u64, 300);
        for i in 0..300u64 {
            let x: RRAligned32 = al[i as usize];
            assert!(x.a == i && x.b == i * 3 + 1 && x.c == i * 5 + 2 && x.d == i * 7 + 3);
        }
        al.truncate(5);
        assert_eq!(al.len() as u64, 5);
        for i in 0..5u64 {
            assert!(
                al[i as usize].a == i
                    && al[i as usize].b == i * 3 + 1
                    && al[i as usize].c == i * 5 + 2
                    && al[i as usize].d == i * 7 + 3
            );
        }
        Ok(())
    });
}
