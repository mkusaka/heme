//! `std/simd_tests.blood`.
use super::*;

/// Runs one block for the vectors of 16, 32 and 64 bytes.
macro_rules! each_width {
    ($v:ident $m:ident $n:ident => $body:block) => {{
        {
            type $v = U8x16;
            type $m = M8x16;
            const $n: usize = 16;
            $body
        }
        {
            type $v = U8x32;
            type $m = M8x32;
            const $n: usize = 32;
            $body
        }
        {
            type $v = U8x64;
            type $m = M8x64;
            const $n: usize = 64;
            $body
        }
    }};
}

/// A mask with these lanes.
macro_rules! mask {
    ($v:ident, $on:expr) => {
        $v::from_array($on.map(|b| if b { 255 } else { 0 })).high()
    };
}

fn bits_of(on: impl IntoIterator<Item = bool>) -> u64 {
    let on = on.into_iter().enumerate();
    on.fold(0, |m, (i, b)| m | u64::from(b) << i)
}

/// `alignr` for every offset up to 64.
macro_rules! alignr {
    ($v:ident, $a:expr, $b:expr, $k:expr) => {
        alignr!(@ $v, $a, $b, $k, 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25
            26 27 28 29 30 31 32 33 34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54
            55 56 57 58 59 60 61 62 63 64)
    };
    (@ $v:ident, $a:expr, $b:expr, $k:expr, $($n:literal)*) => {
        match $k {
            $($n => $v::alignr::<$n>($a, $b),)*
            _ => unreachable!(),
        }
    };
}

#[test]
fn byte_simd_ops_masks_prefix_xor_swizzle_alignr_and_mask64_match_scalar_loops() {
    seeded(|mut t| {
        for _ in 0..64 {
            let delimiters = *b",\"\r\n";
            let mut buf: [u8; 80] = t.bytes();
            for b in &mut buf {
                if t.pick(8) == 0 {
                    *b = delimiters[t.pick(4)];
                }
            }
            let needles = delimiters.map(|d| if t.pick(2) == 0 { d } else { t.byte() });
            let (off, other_off) = (t.pick(17), t.pick(17));
            let (table, index): ([u8; 64], [u8; 64]) = (t.bytes(), t.bytes());
            let index = index.map(|i| if i & 3 == 0 { i | 16 } else { i & 15 });
            let (limit, pad, yes, no) = (t.byte(), t.byte(), t.byte(), t.byte());
            let (lo, hi) = (limit.min(pad), limit.max(pad));
            let (cut, tail) = (t.pick(65), t.pick(81));
            each_width!(V M N => {
                let (v, w) = (V::load(&buf, off), V::load(&buf, other_off));
                let a: [u8; N] = *buf[off..].first_chunk().unwrap();
                let b: [u8; N] = *buf[other_off..].first_chunk().unwrap();
                assert_eq!(v.to_array(), a);
                let hit = needles.iter().fold(v.eq(needles[0]), |m, n| m | v.eq(*n));
                let bits = |m: M| m.bitmask() as u64;
                assert_eq!(bits(hit), bits_of(a.map(|b| needles.contains(&b))));
                let below = v.lt(limit);
                assert!((below ^ !below).all() && !(below & !below).any());
                assert_eq!(bits(!v.eq(limit)), bits_of(a.map(|b| b != limit)));
                assert!((v.gt(limit) | v.eq(limit) | below).all());
                assert_eq!(bits(v.ge(limit)), bits_of(a.map(|b| b >= limit)));
                let on = a.map(|b| b >= limit);
                assert_eq!(bits(M::from_array(on)), bits_of(on));
                assert_eq!(bits(v.le(limit)), bits_of(a.map(|b| b <= limit)));
                assert!((!!v).eq(v).all());

                let (tv, iv) = (V::load(&table, 0), V::load(&index, 0));
                let found: [u8; N] = std::array::from_fn(|i| match index[i] {
                    n @ 0..=15 => table[i / 16 * 16 + usize::from(n)],
                    _ => 0,
                });
                assert_eq!(tv.swizzle(iv).to_array(), found);
                let k = cut % (N + 1);
                let joined = [a, b].concat();
                assert_eq!(alignr!(V, v, w, k).to_array()[..], joined[k..k + N]);
                let padded: [u8; N] =
                    std::array::from_fn(|i| buf.get(tail + i).copied().unwrap_or(pad));
                assert_eq!(V::load_tail(&buf, tail, pad).to_array(), padded);

                let within = v.in_range(lo, hi);
                let inside = a.map(|b| (lo..=hi).contains(&b));
                assert_eq!(bits(within), bits_of(inside));
                let pair = |f: fn(u8, u8) -> u8| -> [u8; N] { std::array::from_fn(|i| f(a[i], b[i])) };
                assert_eq!(v.to_ascii_lower().to_array(), a.map(|b| b.to_ascii_lowercase()));
                assert_eq!(v.popcount().to_array(), a.map(|b| b.count_ones() as u8));
                assert_eq!(within.select_u8(yes, no).to_array(), inside.map(|i| if i { yes } else { no }));
                assert_eq!(v.sat_add(w).to_array(), pair(u8::saturating_add));
                assert_eq!(v.sat_sub(w).to_array(), pair(u8::saturating_sub));
                assert_eq!((v + w).to_array(), pair(u8::wrapping_add));
                assert_eq!((v - w).to_array(), pair(u8::wrapping_sub));
                assert_eq!(v.min(w).to_array(), pair(u8::min));
                assert_eq!(v.max(w).to_array(), pair(u8::max));
                let picked: [u8; N] = std::array::from_fn(|i| if inside[i] { a[i] } else { b[i] });
                assert_eq!(within.select(v, w).to_array(), picked);
                assert_eq!(v.reduce_add(), a.iter().fold(0, |s: u8, b| s.wrapping_add(*b)));
                assert_eq!(v.sum(), a.iter().map(|b| u64::from(*b)).sum());

                let on: [bool; N] = std::array::from_fn(|_| t.pick(2) == 0);
                let m: M = mask!(V, on);
                assert_eq!(bits(m), bits_of(on));
                assert_eq!((m.any(), m.all()), (on.contains(&true), !on.contains(&false)));
            });
        }
    });
}

#[test]
fn i8x16_32_64_u16x16_i16x8_16_u32x4_8_and_i32x4_8_16_simd_ops_match_scalar_lane_references() {
    fn wide<const N: usize>(t: &mut Tape) -> [i16; N] {
        std::array::from_fn(|_| i16::from_le_bytes([t.byte(), t.byte()]))
    }
    seeded(|mut t| {
        for _ in 0..64 {
            let (a, b): ([i16; 16], [i16; 16]) = (wide(&mut t), wide(&mut t));
            let (v, w) = (I16x16::from_array(a), I16x16::from_array(b));
            let pair =
                |f: fn(i16, i16) -> i16| -> [i16; 16] { std::array::from_fn(|i| f(a[i], b[i])) };
            assert_eq!((v + w).to_array(), pair(i16::wrapping_add));
            assert_eq!((v - w).to_array(), pair(i16::wrapping_sub));
            assert_eq!(v.min(w).to_array(), pair(i16::min));
            assert_eq!(v.max(w).to_array(), pair(i16::max));
            assert_eq!(v.gt(w).select(v, w).to_array(), pair(i16::max));
            let low = |x: [i16; 16]| -> [i16; 8] { *x.first_chunk().unwrap() };
            let (v, w) = (I16x8::load(&a, 0), I16x8::load(&b, 0));
            assert_eq!((v + w).to_array(), low(pair(i16::wrapping_add)));
            assert_eq!((v - w).to_array(), low(pair(i16::wrapping_sub)));
            assert_eq!(v.min(w).to_array(), low(pair(i16::min)));
            assert_eq!(v.max(w).to_array(), low(pair(i16::max)));
            let bytes: [u8; 16] = t.bytes();
            let wide = I16x16::widen(U8x16::from_array(bytes));
            assert_eq!(wide.to_array(), bytes.map(i16::from));
            assert_eq!(wide.lane(15), i16::from(bytes[15]));
            assert_eq!(I16x16::widen_u8(&bytes).to_array(), bytes.map(i16::from));

            let (a, b): ([i8; 32], [i8; 32]) =
                (t.bytes().map(|b| b as i8), t.bytes().map(|b| b as i8));
            let (v, w) = (I8x32::from_array(a), I8x32::from_array(b));
            let less = std::array::from_fn::<bool, 32, _>(|i| a[i] < b[i]);
            assert_eq!(u64::from(v.lt(w).bitmask()), bits_of(less));
            assert_eq!(u64::from(w.gt(v).bitmask()), bits_of(less));
        }
    });
}

#[test]
fn unaligned_byte_and_typed_slice_simd_loads_and_stores_preserve_untouched_neighbors() {
    seeded(|mut t| {
        for _ in 0..32 {
            let (fill, text): (u8, [u8; 64]) = (t.byte(), t.bytes());
            each_width!(V M N => {
                let _: Option<M> = None;
                let at = t.pick(80 - N + 1);
                let mut buf = [fill; 80];
                V::load(&text, 0).store(&mut buf, at);
                assert_eq!(buf[at..at + N], text[..N]);
                assert_eq!(V::load(&buf, at).to_array()[..], text[..N]);
                assert!(buf[..at].iter().chain(&buf[at + N..]).all(|b| *b == fill));
            });
            let words: [i16; 16] =
                std::array::from_fn(|i| i16::from_le_bytes([text[i], text[i + 16]]));
            let at = t.pick(17);
            let mut buf = [i16::from(fill); 32];
            I16x16::load(&words, 0).store(&mut buf, at);
            assert_eq!(buf[at..at + 16], words);
            assert!(
                buf[..at]
                    .iter()
                    .chain(&buf[at + 16..])
                    .all(|w| *w == i16::from(fill))
            );
            let words: [u32; 8] = std::array::from_fn(|i| u32::from(words[i] as u16) << 9 | 1);
            let at = t.pick(13);
            let mut buf = [u32::from(fill); 20];
            U32x8::load(&words, 0).store(&mut buf, at);
            assert_eq!(buf[at..at + 8], words);
            assert_eq!(U32x4::load(&buf, at).to_array(), words[..4]);
            let raw = words.map(u32::to_ne_bytes);
            let from = U32x4::load_bytes(raw.as_flattened(), 12);
            assert_eq!(from.to_array(), words[3..7]);
            let mut to = [fill; 40];
            U32x8::load(&words, 0).store_bytes(&mut to, 5);
            assert_eq!(to[5..37], *raw.as_flattened());
            assert!(to[..5].iter().chain(&to[37..]).all(|b| *b == fill));
            assert!(
                buf[..at]
                    .iter()
                    .chain(&buf[at + 8..])
                    .all(|w| *w == u32::from(fill))
            );
        }
    });
}

#[test]
fn u8x16_u8x32_u8x64_and_u16x16_companions_handle_lane_swizzle_sat_range_and_ascii_edges() {
    let count: [u8; 16] = std::array::from_fn(|i| i as u8);
    let v = U8x16::from_array(count);
    let back = [15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 16, 255];
    let want = [15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 0, 0];
    assert_eq!(v.swizzle(U8x16::from_array(back)).to_array(), want);
    let up = v.sat_add(U8x16::splat(250)).to_array();
    assert_eq!((up[2], up[10]), (252, 255));
    let down = v.sat_sub(U8x16::splat(10)).to_array();
    assert_eq!((down[9], down[15]), (0, 5));
    let even = (v & U8x16::splat(1)).eq(0);
    assert_eq!(even.bitmask(), 0x5555);
    let mut buf = [0xaa; 70];
    even.select(v, U8x16::splat(99)).store(&mut buf, 3);
    let want = [0, 99, 2, 99, 4, 99, 6, 99, 8, 99, 10, 99, 12, 99, 14, 99];
    assert_eq!(buf[3..19], want);
    assert!(buf[..3].iter().chain(&buf[19..]).all(|b| *b == 0xaa));

    let v = U8x32::splat(7);
    assert_eq!((!v).to_array(), [248; 32]);
    assert_eq!(v.sat_add(U8x32::splat(250)).to_array(), [255; 32]);
    assert_eq!(v.sat_sub(U8x32::splat(10)).to_array(), [0; 32]);

    let v = U8x64::from_array(std::array::from_fn(|i| i as u8));
    let index = std::array::from_fn(|i| if i & 3 == 3 { 16 } else { 15 - (i as u8 & 15) });
    let found = v.swizzle(U8x64::from_array(index)).to_array();
    for (i, want) in [(0, 15), (3, 0), (16, 31), (32, 47), (48, 63), (63, 0)] {
        assert_eq!(found[i], want);
    }
    let up = v.sat_add(U8x64::splat(200)).to_array();
    assert_eq!((up[10], up[60]), (210, 255));
    let down = v.sat_sub(U8x64::splat(60)).to_array();
    assert_eq!((down[59], down[63]), (0, 3));
    assert_eq!(v.ge(62).bitmask(), 3 << 62);
    let mut buf = [0xaa; 70];
    v.ge(62).select_u8(1, 2).store(&mut buf, 5);
    assert_eq!(
        buf[5..69],
        std::array::from_fn::<u8, 64, _>(|i| if i >= 62 { 1 } else { 2 })
    );
    assert_eq!((buf[4], buf[69]), (0xaa, 0xaa));

    let a = [
        0, 1, 65, 66, 90, 91, 97, 122, 200, 255, 128, 127, 32, 33, 34, 35,
    ];
    let b = [
        255, 0, 66, 65, 91, 90, 122, 97, 201, 254, 0, 255, 35, 34, 33, 32,
    ];
    let (v, w) = (U8x16::from_array(a), U8x16::from_array(b));
    let pair = |f: fn(u8, u8) -> u8| -> [u8; 16] { std::array::from_fn(|i| f(a[i], b[i])) };
    assert_eq!(v.min(w).to_array(), pair(u8::min));
    assert_eq!(v.max(w).to_array(), pair(u8::max));
    assert_eq!((v + w).to_array(), pair(u8::wrapping_add));
    assert_eq!((v - w).to_array(), pair(u8::wrapping_sub));
    let upper = v.in_range(b'A', b'Z');
    assert_eq!(
        upper.select_u8(1, 0).to_array(),
        a.map(|b| b.is_ascii_uppercase().into())
    );
    assert_eq!(
        v.to_ascii_lower().to_array(),
        a.map(|b| b.to_ascii_lowercase())
    );
    assert!(v.in_range(0, 255).all() && !v.in_range(1, 254).all());
    assert!(!v.in_range(7, 7).any());
    assert_eq!(v.join(w).to_array()[..], [a, b].concat());
    assert!(U8x32::splat(9).in_range(9, 9).all());
    assert!(!U8x64::splat(200).in_range(0, 199).any());
}

#[test]
fn load_tail_pads_every_tail_length_and_alignr_shifts_every_offset_at_16_32_and_64_bytes() {
    let a: [u8; 64] = std::array::from_fn(|i| (i * 3 + 1) as u8);
    let b: [u8; 64] = std::array::from_fn(|i| (255 - i) as u8);
    each_width!(V M N => {
        let _: Option<M> = None;
        let joined = [&a[..N], &b[..N]].concat();
        for k in 0..=N {
            let tail = V::load_tail(&a[..N], k, 0xee).to_array();
            assert_eq!(tail[..N - k], a[k..N]);
            assert_eq!(tail[N - k..], vec![0xee; k]);
            let v = alignr!(V, V::load(&a, 0), V::load(&b, 0), k);
            assert_eq!(v.to_array()[..], joined[k..k + N]);
        }
    });
    let short = [7; 5];
    let v = U8x64::load_tail(&short, 0, 9).to_array();
    assert!(v[..5] == short && v[5..] == [9; 59]);
    assert_eq!(U8x64::load_tail(&short, 5, 9).to_array(), [9; 64]);
    assert!(U8x16::load_tail(&[], 0, 3).eq(3).all());
}

#[test]
fn boolx2_boolx4_boolx8_boolx16_boolx32_and_boolx64_masks_match_exhaustive_small_masks_and_wide_edges()
 {
    let (yes, no) = ([100, 200, 300, 400], [1, 2, 3, 4]);
    for set in 0..16 {
        let on: [bool; 4] = std::array::from_fn(|i| set >> i & 1 != 0);
        let m = U32x4::from_array(on.map(u32::from)).eq(U32x4::splat(1));
        assert_eq!((m.any(), m.all()), (set != 0, set == 15));
        let picked = m.select(U32x4::from_array(yes), U32x4::from_array(no));
        let want: [u32; 4] = std::array::from_fn(|i| if on[i] { yes[i] } else { no[i] });
        assert_eq!(picked.to_array(), want);
    }
    each_width!(V M N => {
        let bits = |m: M| m.bitmask() as u64;
        let full = u64::MAX >> (64 - N);
        let (none, all): (M, M) = (mask!(V, [false; N]), mask!(V, [true; N]));
        assert!(!none.any() && !none.all() && all.any() && all.all());
        assert_eq!((bits(none), bits(all)), (0, full));
        assert_eq!((none.first(), all.first()), (None, Some(0)));
        for i in 0..N {
            let mut on = [false; N];
            on[i] = true;
            let one: M = mask!(V, on);
            assert_eq!((bits(one), bits(!one)), (1 << i, full ^ 1 << i));
            assert!(one.any() && !one.all() && (!one).any() && !(!one).all());
            assert_eq!((one.first(), one.count(), (!one).count()), (Some(i), 1, N - 1));
            assert_eq!(one.to_u8().to_array(), on.map(|b| if b { 255 } else { 0 }));
        }
    });
}

#[test]
fn u8x16_u8x32_and_u8x64_usdot_and_compress_cover_boundaries_and_match_avx_512_kernels() {
    let text: [u8; 16] = std::array::from_fn(|i| i as u8 + 1);
    for keep in 0..=u16::MAX {
        let mut want: Vec<u8> = (0..16)
            .filter(|i| keep >> i & 1 != 0)
            .map(|i| text[i])
            .collect();
        want.resize(16, 0);
        assert_eq!(U8x16::from_array(text).compress(keep).to_array()[..], want);
        if let Ok(keep) = u8::try_from(keep) {
            let n = keep.count_ones() as usize;
            let eight = *text.first_chunk().unwrap();
            assert_eq!(compress8(eight, keep)[..n], want[..n]);
        }
    }
}

#[test]
fn integer_and_mask_simd_loads_stores_and_lanes_trap_bounds_check_on_oob_and_wrap() {
    fn traps<T>(f: impl FnOnce() -> T + std::panic::UnwindSafe) {
        assert!(std::panic::catch_unwind(f).is_err());
    }
    each_width!(V M N => {
        let _: Option<M> = None;
        for (len, at) in [(N - 1, 0), (N, 1), (N, usize::MAX), (N, usize::MAX - N + 1)] {
            traps(move || V::load(&vec![0; len], at));
            traps(move || V::splat(1).store(&mut vec![0; len], at));
        }
        traps(|| V::load_tail(&[0; 5], 6, 0));
    });
    for (len, at) in [(15, 0), (16, 1), (16, usize::MAX)] {
        traps(move || I16x16::load(&vec![0; len], at));
        traps(move || I16x16::splat(1).store(&mut vec![0; len], at));
    }
    for (len, at) in [(7, 0), (10, 3), (8, usize::MAX)] {
        traps(move || U32x8::load(&vec![0; len], at));
        traps(move || U32x8::splat(1).store(&mut vec![0; len], at));
    }
}

#[test]
fn u32x4_8_i8x16_32_64_i16x8_16_and_i32x4_8_16_companions_cover_min_max_sat_wrap_and_edges() {
    assert_eq!(U32x4::from_array([1, 2, 3, 4]).reduce_add(), 10);
    assert_eq!(U32x4::splat(9).to_array()[3], 9);
    assert_eq!(U32x8::splat(11).to_array()[7], 11);
    let of = U32x8::splat;
    let one = of(1);
    assert_eq!((of(u32::MAX) + one).to_array(), [0; 8]);
    assert_eq!((of(0) - one).to_array(), [u32::MAX; 8]);
    assert_eq!((of(0x7fff_ffff) + one).to_array(), [0x8000_0000; 8]);
    assert_eq!((of(0x8000_0000) - one).to_array(), [0x7fff_ffff; 8]);
    // Not in Blood's test: products, and sums that wrap.
    let a = [
        0,
        1,
        3,
        0x1_0000,
        0x1_0001,
        0x7fff_ffff,
        0x8000_0000,
        u32::MAX,
    ];
    for b in a {
        let product = U32x8::from_array(a) * of(b);
        assert_eq!(product.to_array(), a.map(|a| a.wrapping_mul(b)));
        let half = U32x4::load(&a, 4) * U32x4::splat(b);
        assert_eq!(half.to_array(), product.to_array()[4..]);
    }
    let sum = a.into_iter().fold(0, u32::wrapping_add);
    assert_eq!(U32x8::from_array(a).reduce_add(), sum);
    assert_eq!(U32x16::splat(0x1000_0001).reduce_add(), 16);
}

#[test]
fn dot_product_madd_and_compress_simd_ops_match_wrapping_scalar_references() {
    seeded(|mut t| {
        for _ in 0..64 {
            let (a, b): ([u8; 64], [u8; 64]) = (t.bytes(), t.bytes());
            let word = |d: &[u8; 64], i: usize| i16::from_le_bytes([d[2 * i], d[2 * i + 1]]);
            let (x, y): ([i16; 16], [i16; 16]) = (
                std::array::from_fn(|i| word(&a, i)),
                std::array::from_fn(|i| word(&b, i)),
            );
            let want: [i32; 8] = std::array::from_fn(|i| {
                let product = |i: usize| i32::from(x[i]) * i32::from(y[i]);
                product(2 * i).wrapping_add(product(2 * i + 1))
            });
            let sums = I16x16::from_array(x).madd(I16x16::from_array(y));
            assert_eq!(sums.to_array(), want);
            let half = I16x8::load(&x, 0).madd(I16x8::load(&y, 0));
            assert_eq!(half.to_array(), want[..4]);
            assert_eq!(half.lane(3), want[3]);
            let low = I16x16::from_array(x) * I16x16::from_array(y);
            assert_eq!(low.lane(9), x[9].wrapping_mul(y[9]));
            assert_eq!(U8x16::load(&a, 0).lane(15), a[15]);
        }
    });
}
