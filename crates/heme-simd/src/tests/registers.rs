use super::*;

doubles! {
    scalar::R16: 32;
    scalar::R32: 64;
}

fn load<R: Raw>(b: &[u8]) -> R {
    assert!(b.len() >= R::N);
    // SAFETY: there are at least `N` bytes.
    unsafe { R::load(b.as_ptr()) }
}
fn bytes<R: Raw>(v: R) -> Vec<u8> {
    let mut b = vec![0; R::N];
    // SAFETY: there are `N` bytes.
    unsafe { v.store(b.as_mut_ptr()) };
    b
}

/// Compares the registers `A` and `B`, which have the same size, in every operation.
fn agree<A: Raw, B: Raw>(mut t: Tape) {
    assert_eq!(A::N, B::N);
    for _ in 0..300 {
        let (a, b, c): ([u8; 64], [u8; 64], [u8; 64]) = (t.bytes(), t.bytes(), t.bytes());
        let mask = c.map(|b| if b < 128 { 0 } else { 255 });
        let small = b.map(|b| b & 15);
        macro_rules! same {
            ($($f:ident($($arg:expr),*);)*) => {$(
                assert_eq!(
                    bytes(load::<A>(&a).$f($(load($arg)),*)),
                    bytes(load::<B>(&a).$f($(load($arg)),*)),
                    concat!(stringify!($f), " {:?} {:?}"), a, b
                );
            )*};
        }
        same! {
            and(&b);
            or(&b);
            xor(&b);
            and_not(&b);
            not();
            add8(&b);
            sub8(&b);
            sat_add8(&b);
            sat_sub8(&b);
            min8(&b);
            max8(&b);
            eq8(&b);
            ge8(&b);
            gt8(&b);
            gt_i8(&b);
            popcount8();
            add16(&b);
            sub16(&b);
            mul16(&b);
            madd16(&b);
            min16(&b);
            max16(&b);
            eq16(&b);
            gt16(&b);
            eq32(&b);
            add32(&b);
            sub32(&b);
            mul32(&b);
            swizzle(&b);
            swizzle_low(&small);
        }
        assert_eq!(load::<A>(&a).sum32(), load::<B>(&a).sum32());
        // Equal lanes are rare in two random texts.
        let near: [u8; 64] = std::array::from_fn(|i| if c[i] < 200 { a[i] } else { b[i] });
        same! {
            eq8(&near);
            eq16(&near);
            eq32(&near);
        }
        let selected = |v: Vec<u8>, w: Vec<u8>| assert_eq!(v, w, "select");
        selected(
            bytes(load::<A>(&mask).select(load(&a), load(&b))),
            bytes(load::<B>(&mask).select(load(&a), load(&b))),
        );
        macro_rules! shifts {
            ($($k:literal)*) => {$(
                let want = bytes(load::<B>(&a).shr8::<$k>());
                assert_eq!(bytes(load::<A>(&a).shr8::<$k>()), want);
                assert_eq!(bytes(load::<A>(&a).shr8_by(A::splat8($k))), want);
                assert_eq!(bytes(load::<B>(&a).shr8_by(B::splat8($k))), want);
            )*};
        }
        shifts!(0 1 2 3 4 5 6 7);
        for k in 0..32 {
            let (x, y) = (load::<A>(&a), load::<B>(&a));
            let (l, r) = (x.shl32_by(A::splat32(k)), y.shl32_by(B::splat32(k)));
            assert_eq!(bytes(l), bytes(r), "shl32 {k}");
            let (l, r) = (x.shr32_by(A::splat32(k)), y.shr32_by(B::splat32(k)));
            assert_eq!(bytes(l), bytes(r), "shr32 {k}");
        }
        for k in 0..16 {
            let of = (
                load::<A>(&a).shr16_by(A::splat_u16(k)),
                load::<B>(&a).shr16_by(B::splat_u16(k)),
            );
            assert_eq!(bytes(of.0), bytes(of.1), "shr16 {k}");
            let of = (
                load::<A>(&a).shl16_by(A::splat_u16(k)),
                load::<B>(&a).shl16_by(B::splat_u16(k)),
            );
            assert_eq!(bytes(of.0), bytes(of.1), "shl16 {k}");
        }
        if A::N <= 32 {
            for k in 0..=A::N as i32 {
                let of = (
                    shift::<A>(load(&a), load(&b), k),
                    shift::<B>(load(&a), load(&b), k),
                );
                assert_eq!(bytes(of.0), bytes(of.1), "alignr {k}");
            }
        }
        assert_eq!(bytes(A::splat8(a[0])), bytes(B::splat8(a[0])));
        let wide = i16::from_le_bytes([a[1], a[2]]);
        assert_eq!(bytes(A::splat16(wide)), bytes(B::splat16(wide)));
        let word = u32::from_le_bytes([a[3], a[4], a[5], a[6]]);
        assert_eq!(bytes(A::splat32(word)), bytes(B::splat32(word)));
        assert_eq!(load::<A>(&a).sum8(), load::<B>(&a).sum8());
        let ascii = a.map(|b| b & 0x7f);
        for v in [a, ascii] {
            assert_eq!(load::<A>(&v).any_high(), load::<B>(&v).any_high());
        }
        // From here on lanes are all ones or all zeros.
        for m in [mask, [0; 64], [255; 64]] {
            let (x, y) = (load::<A>(&m), load::<B>(&m));
            assert_eq!(x.bits(), y.bits());
            // Whole lanes of 32 bits.
            let words: [u8; 64] = std::array::from_fn(|i| m[i & !3]);
            let bits = |r: u64| (0..A::N / 4).fold(0, |b, i| b | (r >> (4 * i) & 1) << i) as u32;
            assert_eq!(load::<A>(&words).bits32(), bits(load::<A>(&words).bits()));
            assert_eq!(load::<B>(&words).bits32(), bits(load::<A>(&words).bits()));
            assert_eq!((x.any(), x.all(), x.count()), (y.any(), y.all(), y.count()));
            assert_eq!(x.first().min(A::N), y.first().min(B::N));
            if A::N <= 32 {
                assert_eq!(A::bits2(x, load(&mask)), B::bits2(y, load(&mask)));
            }
            if A::N <= 16 {
                let parts = |i: usize| &mask[16 * i..];
                assert_eq!(
                    A::bits4([load(parts(0)), load(parts(1)), x, load(parts(3))]),
                    B::bits4([load(parts(0)), load(parts(1)), y, load(parts(3))]),
                );
            }
        }
    }
}

#[test]
fn registers_of_16_bytes_agree_with_a_loop() {
    seeded(agree::<R16, scalar::R16>);
}
#[test]
fn registers_of_32_bytes_agree_with_a_loop() {
    seeded(agree::<R32, scalar::R32>);
}
#[test]
fn two_registers_become_one() {
    seeded(|mut t| {
        let (a, b): ([u8; 16], [u8; 16]) = (t.bytes(), t.bytes());
        let want = bytes(scalar::join(load(&a), load(&b)));
        let both = arch::join(load(&a), load(&b));
        assert_eq!(bytes(both), want);
        assert_eq!(bytes(arch::low(both)), a);
        let (x, y) = (a.first_chunk().unwrap(), b.first_chunk().unwrap());
        assert_eq!(bytes(arch::halves(x, y)), [*x, *y].concat());
        assert_eq!(bytes(scalar::halves(x, y)), [*x, *y].concat());
        assert_eq!(
            bytes(arch::widen8(load(&a))),
            bytes(scalar::widen8(load(&a)))
        );
        assert_eq!(bytes(scalar::low(load(&want))), a);
        let mask = a.map(|b| if b < 128 { 0 } else { 255 });
        let each: Vec<u8> = mask.iter().flat_map(|b| [*b, *b]).collect();
        assert_eq!(bytes(arch::widen_mask8(load(&mask))), each);
        assert_eq!(bytes(scalar::widen_mask8(load(&mask))), each);
    });
}
#[test]
fn registers_of_64_bytes_agree_with_a_loop() {
    seeded(agree::<Two<R32>, Two<scalar::R32>>);
}

/// This fails if a build for a newer processor falls back to the old registers.
#[test]
fn avx2_is_used_if_the_build_has_it() {
    let one = std::mem::size_of::<U8x32>() == 32 && std::mem::align_of::<U8x32>() == 32;
    assert_eq!(one, cfg!(target_feature = "avx2"));
}

#[test]
fn neighbors_and_joined_masks_keep_their_order() {
    let text: [u8; 64] = std::array::from_fn(|i| i as u8);
    let (a, b) = (U8x32::load(&text, 0), U8x32::load(&text, 32));
    assert_eq!(b.after1(a).to_array(), text[31..63]);
    assert_eq!(b.after2(a).to_array(), text[30..62]);
    for at in 0..64u8 {
        assert_eq!(a.eq(at).join(b.eq(at)).bitmask(), 1 << at);
    }
}

#[test]
fn unsigned_16_bit_lanes_wrap_and_shift_in_zeros() {
    seeded(|mut t| {
        let (a, b): ([u8; 32], [u8; 32]) = (t.bytes(), t.bytes());
        let lanes = |v: [u8; 32]| -> [u16; 16] {
            std::array::from_fn(|i| u16::from_ne_bytes([v[2 * i], v[2 * i + 1]]))
        };
        let (x, y) = (U16x16::load_bytes(&a, 0), U16x16::load_bytes(&b, 0));
        let each = |f: fn(u16, u16) -> u16| {
            lanes(a)
                .into_iter()
                .zip(lanes(b))
                .map(move |(a, b)| f(a, b))
        };
        assert!(each(u16::wrapping_add).eq((x + y).to_array()));
        assert!(each(u16::wrapping_mul).eq((x * y).to_array()));
        assert!(each(|a, b| a & b).eq((x & y).to_array()));
        assert_eq!(lanes(a).map(|a| a >> 5), (x >> U16x16::splat(5)).to_array());
        assert!(each(|a, b| if a == b { a } else { b }).eq(x.eq(y).select_u16(x, y).to_array()));
        let mut sum = x;
        sum += y;
        assert_eq!(sum.to_array(), (x + y).to_array());
        assert_eq!(x.to_u8().to_u16().to_array(), x.to_array());
        assert_eq!(x.to_u8().to_array(), a);
        let mut out = [0u8; 34];
        x.store_bytes(&mut out, 1);
        assert_eq!(out[1..33], a);
        let mut words = [0; 17];
        x.store(&mut words, 1);
        assert_eq!(words[1..], x.to_array());

        let (v, w) = (U32x8::load_bytes(&a, 0), U32x8::load_bytes(&b, 0));
        assert_eq!(x.to_u32().to_array(), v.to_array());
        let signed = |v: U32x8| I32x8::from_array(v.to_array().map(u32::cast_signed));
        let mut both = signed(v);
        both += signed(w);
        assert_eq!(both.to_array(), signed(v + w).to_array());
        let same = v.eq(U32x8::from_array(std::array::from_fn(|i| {
            v.lane(i) ^ (i as u32 & 1)
        })));
        assert_eq!(same.bitmask(), 0b0101_0101);
        for n in 1..32 {
            let want = v.to_array().map(|x| x.rotate_left(n));
            assert_eq!(v.rotate_left(n).to_array(), want);
        }
        assert_eq!(both.reduce_add(), (v + w).reduce_add().cast_signed());
    });
}
