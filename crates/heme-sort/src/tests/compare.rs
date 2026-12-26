use super::Kind::{Byte, Fold, Num};
use super::tables::*;
use super::*;
use crate::compare::{Decimal, cmp_random, cmp_version, fold_word, wyhash};
use crate::general::{decimal, eisel_lemire, general, slow};
use crate::key::*;
use crate::radix::keys::{all_printable, bytes_word, pack, text_word};
use crate::radix::version::version_word;
use Ordering::{Equal, Greater, Less};

/// Heap allocations of this thread.
mod heap {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    thread_local!(static COUNT: Cell<usize> = const { Cell::new(0) });

    struct Counting;

    // SAFETY: every call is passed on to the system allocator unchanged, and the
    // counter is a constant-initialized thread local, which does not allocate.
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            COUNT.set(COUNT.get() + 1);
            // SAFETY: the caller's contract is that of `System`.
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
            // SAFETY: as above.
            unsafe { System.dealloc(p, layout) }
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;

    /// Runs `f`, which must not allocate: upstream's `@budget(max_heap_allocs: 0)`.
    #[track_caller]
    pub fn none<T>(f: impl FnOnce() -> T) -> T {
        let before = COUNT.get();
        let result = f();
        assert_eq!(COUNT.get(), before, "allocated");
        result
    }
}
pub use heap::none as without_allocating;

/// What the filters leave of `s`, also when there are none.
pub fn filtered(s: &[u8], f: Flags) -> Vec<u8> {
    let mut out = vec![];
    if f.modified() {
        normalize(s, f, &mut out);
    } else {
        out.extend_from_slice(s);
    }
    out
}

pub fn filtered_hash(s: &[u8], f: Flags, seed: u64) -> u64 {
    if f.modified() {
        with_normalized(s, f, |s| wyhash(s, seed))
    } else {
        wyhash(s, seed)
    }
}

/// Independent oracle for `-d`, `-i` and `-f`.
pub fn reference_filter(c: u8, f: Flags) -> Option<u8> {
    let in_dictionary = matches!(c, b' ' | b'\t' | b'\n') || c.is_ascii_alphanumeric();
    let keep = if f.dictionary {
        in_dictionary
    } else {
        !f.printable || (b' '..=b'~').contains(&c)
    };
    keep.then(|| if f.fold { c.to_ascii_uppercase() } else { c })
}

/// The word of `s` after `skip` bytes, the plain way.
pub fn reference_word(s: &[u8], skip: usize) -> u64 {
    let mut word = [0; 8];
    for (to, from) in word.iter_mut().zip(s.iter().skip(skip)) {
        *to = *from;
    }
    u64::from_be_bytes(word)
}

fn sep_slow(data: &[u8], len: usize, n: usize, sep: u8) -> Span {
    sep_field_slow(data, 0, len, n, sep)
}

fn blank_slow(data: &[u8], len: usize, n: usize, skip: bool) -> Span {
    blank_field_slow(data, 0, len, n, skip)
}

#[test]
fn key_mask_decoders_and_field_extractors_match_slow_paths_across_short_lines_and_guards() {
    let tagged = |mask: u64| mask | LOADED;
    assert_eq!(decode_sep(10, 10, 2, tagged(0xffff)), Some((10, 10)));
    assert_eq!(decode_sep(0, 40, 5, tagged(0xffff)), None);
    let d = b"  ab\t  cd   ef!,,,,zzzzzzzzzzzzzzzzzzzzzzzzzzzzzz";
    for len in 0..16 {
        for n in 1..6 {
            for skip in [false, true] {
                assert_eq!(blank_field(d, 0, len, n, skip), blank_slow(d, len, n, skip));
            }
        }
    }
    let c = b"a,bb,ccc,dddd,eeeee,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,";
    for len in 0..20 {
        for n in 1..6 {
            assert_eq!(sep_field(c, 0, len, n, b','), sep_slow(c, len, n, b','));
        }
    }
    let key = options(&["-k2,2"]).keys[0];
    assert!(key.is_blank_field(None) && !key.is_blank_field(Some(b',')));
    let m = b"  abc\t\tdef  ghi\tjkl                                        ";
    assert_eq!(blank_field_at(m, 0, 0, 1, true, tagged(0)), (0, 0));
    let (lo, hi) = blank_field_at(b"a bc", 0, 4, 2, true, tagged(0xffff_ffff));
    assert!(lo <= hi && hi <= 4);
    let mask = blank_mask(m, 0);
    assert!(mask & LOADED != 0);
    for n in 1..6 {
        assert_eq!(
            blank_field_at(m, 0, 19, n, false, mask),
            blank_slow(m, 19, n, false)
        );
        assert_eq!(
            blank_field_at(m, 0, 19, n, true, mask),
            blank_slow(m, 19, n, true)
        );
        assert_eq!(
            blank_field_at(m, 0, 40, n, true, mask),
            blank_slow(m, 40, n, true)
        );
    }
    for (len, n, skip, mask) in [
        (10, 5, false, 0),
        (40, 1, false, 0),
        (40, 1, true, 0xffff_ffff),
    ] {
        assert_eq!(decode_blank(0, len, n, skip, tagged(mask)), None);
    }
    // "  ab\tcd " has blanks at bits 0, 1, 4 and 7.
    for (lo, len, n, skip, mask, a, b) in [
        (4, 0, 1, false, 0, 4, 4),
        (2, 5, 1, true, 0x1f, 7, 7),
        (2, 5, 1, false, 0x1f, 2, 7),
        (10, 8, 1, false, 0x93, 10, 14),
        (10, 8, 1, true, 0x93, 12, 14),
        (10, 8, 2, false, 0x93, 14, 17),
        (10, 8, 2, true, 0x93, 15, 17),
        (10, 8, 3, false, 0x93, 17, 18),
        (10, 8, 3, true, 0x93, 18, 18),
    ] {
        let got = decode_blank(lo, lo + len, n, skip, tagged(mask));
        assert_eq!(got, Some((a, b)), "{lo} {len} {n} {skip}");
    }
}

#[test]
fn ascii_classifiers_filter_tables_and_fold_word_match_references_across_all_256_bytes() {
    let table = |dictionary, fold| {
        filter(Flags {
            dictionary,
            printable: !dictionary,
            fold,
            ..Flags::default()
        })
    };
    for b in 0..=255u8 {
        let up = b.to_ascii_uppercase();
        assert_eq!(is_blank(b), b == b' ' || b == b'\t' || b == b'\n');
        let in_dictionary = is_blank(b) || b.is_ascii_alphanumeric();
        let printable = (b' '..=b'~').contains(&b);
        let i = usize::from(b);
        assert_eq!(table(true, false)[i], if in_dictionary { b } else { 0 });
        assert_eq!(table(true, true)[i], if in_dictionary { up } else { 0 });
        assert_eq!(table(false, false)[i], if printable { b } else { 0 });
        assert_eq!(table(false, true)[i], if printable { up } else { 0 });
        assert_eq!(
            fold_word(u64::from_ne_bytes([b; 8])),
            u64::from_ne_bytes([up; 8])
        );
    }
    assert_eq!(fold_word(0x6061_7a7b_7f80_faff), 0x6041_5a7b_7f80_faff);
    for w in [
        0x2020_2020_2020_2020,
        0x7e7e_7e7e_7e7e_7e7e,
        0x4142_4344_4546_4748,
    ] {
        assert!(all_printable(w));
    }
    for lane in 0..8 {
        for bad in [0x00, 0x1f, 0x7f, 0x80, 0xff] {
            let mut w = [0x41; 8];
            w[lane] = bad;
            assert!(!all_printable(u64::from_ne_bytes(w)), "{w:?}");
        }
    }
    for (c, exact, folded) in UNIT_LUT_PINS {
        assert_eq!(Decimal::unit_order(Some(&c), false), u64::from(exact));
        assert_eq!(Decimal::unit_order(Some(&c), true), u64::from(folded));
    }
}

/// Every combination of `-d`, `-i` and `-f`.
fn filters() -> impl Iterator<Item = Flags> {
    (0..8).map(|i| Flags {
        dictionary: i & 4 != 0,
        printable: i & 2 != 0,
        fold: i & 1 != 0,
        ..Flags::default()
    })
}

#[test]
fn text_filters_and_fold_match_across_comparison_transform_hash_and_radix_paths() {
    let d = Flags {
        dictionary: true,
        ..Flags::default()
    };
    let i = Flags {
        printable: true,
        ..Flags::default()
    };
    let f = Flags {
        fold: true,
        ..Flags::default()
    };
    for (a, b, flags, want) in [
        (&b"a-b.c!"[..], &b"abc"[..], d, Equal),
        (b"a-b.c!", b"abd", d, Less),
        (b"aBc", b"AbC", f, Equal),
        (b"aBc", b"ABD", f, Less),
        (b"a\x01b\x7f", b"ab", i, Equal),
    ] {
        assert_eq!(cmp_field(a, b, flags, 0), want);
    }
    let sample = b"\x00\t\n\x1f !09AmZ[az{~\x7f\x80\xff-prefix!Tail_99~";
    for flags in filters() {
        for c in 0..=255u8 {
            let one = [c];
            let want: Vec<u8> = reference_filter(c, flags).into_iter().collect();
            assert_eq!(filtered(&one, flags), want);
            assert_eq!(filtered_hash(&one, flags, 42), wyhash(&want, 42));
            let word = without_allocating(|| text_word(&one, flags, 0));
            assert_eq!(word, reference_word(&want, 0));
            let order = if want.is_empty() { Equal } else { Greater };
            assert_eq!(cmp_field(&one, b"", flags, 0), order);
        }
        let whole = filtered(sample, flags);
        let want: Vec<u8> = sample
            .iter()
            .filter_map(|c| reference_filter(*c, flags))
            .collect();
        assert_eq!(whole, want);
        for skip in [0, 8, 16, 24, 64] {
            let word = without_allocating(|| text_word(sample, flags, skip));
            assert_eq!(word, reference_word(&whole, skip));
        }
    }
    // -d overrides -i, so a tab and a newline are kept under -dfi.
    let dfi = Flags {
        dictionary: true,
        printable: true,
        fold: true,
        ..Flags::default()
    };
    for (c, want) in [
        (b'\t', "\t"),
        (b'\n', "\n"),
        (0, ""),
        (0x1f, ""),
        (b' ', " "),
        (b'a', "A"),
        (b'z', "Z"),
        (b'~', ""),
        (0x7f, ""),
        (0x80, ""),
        (0xff, ""),
    ] {
        assert_eq!(filtered(&[c], dfi), want.as_bytes());
    }
    assert_eq!(filtered(b"\t\n~", i), b"~");
    let lines = b"  !b-Z0\x7f\n\ta_z9\x80\n\x00Alpha\xff\n\x1falpha~\nsamePREFIX-0001-b\nsamePREFIX_0001!A\n   \n\t!\nZebra~\nzebra\x00\n";
    let nuls = b"a\nb\x00a b\x00A\tB\x00ab\x00a!b\x00";
    let mut o = options(&[]);
    for flags in filters() {
        for blanks_start in [false, true] {
            o.global = Flags {
                blanks_start,
                ..flags
            };
            o.zero = false;
            assert_sorts_like_reference(lines, &o);
            o.global.reverse = true;
            assert_sorts_like_reference(lines, &o);
            o.global.reverse = false;
            o.zero = true;
            assert_sorts_like_reference(nuls, &o);
        }
    }
}

#[test]
fn filtered_short_random_and_version_keys_compare_and_pack_with_zero_heap_allocations() {
    let folded = Flags {
        dictionary: true,
        fold: true,
        ..Flags::default()
    };
    let random = Flags {
        mode: Mode::Random,
        ..folded
    };
    let versioned = Flags {
        mode: Mode::Version,
        ..folded
    };
    let a = b"Alpha-beta 01! Gamma.007.tar.gz lower UPPER\tZeta-omega_1234567890! @#$%^&*() []{}";
    let b = b"alpha-beta 01! GAMMA.008.tar.gz LOWER upper\tEta-omega_1234567890! @#$%^&*() []{}";
    let (fa, fb) = (filtered(a, folded), filtered(b, folded));
    assert_eq!(
        without_allocating(|| filtered_hash(a, folded, 99)),
        wyhash(&fa, 99)
    );
    let word = without_allocating(|| pack(a, random, 99, 0, &mut Vec::new()));
    assert_eq!(word, wyhash(&fa, 99));
    let order = without_allocating(|| cmp_field(a, b, random, 99));
    assert_eq!(order, cmp_random(&fa, &fb, 99));
    let printable = Flags {
        printable: true,
        fold: true,
        ..Flags::default()
    };
    let hash = without_allocating(|| filtered_hash(a, printable, 7));
    assert_eq!(hash, wyhash(&filtered(a, printable), 7));

    let (va, vb) = (b"File-1.2.tar.gz", b"file-1.10.TAR.GZ");
    let (vaf, vbf) = (filtered(va, folded), filtered(vb, folded));
    let order = without_allocating(|| cmp_field(va, vb, versioned, 0));
    assert_eq!(order, cmp_version(&vaf, &vbf));
    let mut scratch = Vec::with_capacity(256);
    for (s, plain) in [(&va[..], &vaf), (vb, &vbf)] {
        let word = without_allocating(|| pack(s, versioned, 0, 0, &mut scratch));
        assert_eq!(word, version_word(plain, 0).0);
    }
    let la = "alpha-1.2.".repeat(20) + "a";
    let lb = "ALPHA-1.2.".repeat(20) + "b";
    let (laf, lbf) = (
        filtered(la.as_bytes(), folded),
        filtered(lb.as_bytes(), folded),
    );
    assert!(laf.len() > 128 && lbf.len() > 128);
    let order = cmp_field(la.as_bytes(), lb.as_bytes(), versioned, 0);
    assert_eq!((order, cmp_version(&laf, &lbf)), (Less, Less));
}

#[test]
fn comparators_order_bytes_folds_numbers_general_floats_human_units_versions_and_months() {
    for (kind, a, b, want) in CMP_ORDER_CASES {
        assert_eq!(
            compare_as(kind, a.as_bytes(), b.as_bytes()),
            want,
            "{a} {b}"
        );
    }
    let big = b"12345678901234567890123456789012345678901234567890";
    let bigger = b"12345678901234567890123456789012345678901234567891";
    let shorter = b"9999999999999999999999999999999999999999999999999";
    assert_eq!(compare_as(Num, big, bigger), Less);
    assert_eq!(compare_as(Num, bigger, big), Greater);
    assert_eq!(compare_as(Num, shorter, big), Less);
    assert_eq!(compare_as(Num, big, big), Equal);
    let one = b"12345678901234567890123456789012345678901.0000000001";
    let two = b"12345678901234567890123456789012345678901.0000000002";
    let minus = b"-12345678901234567890123456789012345678901.0000000001";
    assert_eq!(compare_as(Num, one, two), Less);
    assert_eq!(compare_as(Num, minus, one), Less);
    for len in FOLD_EDGE_LENS {
        let lower: Vec<u8> = (0..len).map(|j| b'a' + (j % 26) as u8).collect();
        let upper = lower.to_ascii_uppercase();
        assert_eq!(compare_as(Fold, &lower, &upper), Equal);
        assert_eq!(compare_as(Byte, &lower, &lower), Equal);
        if len > 0 {
            let (mut x, mut y) = (lower, upper);
            x[len - 1] = b'a';
            y[len - 1] = b'B';
            assert_eq!(compare_as(Fold, &x, &y), Less);
            assert_eq!(compare_as(Fold, &y, &x), Greater);
            y.copy_from_slice(&x);
            y[len - 1] = b'b';
            assert_eq!(compare_as(Byte, &x, &y), Less);
            assert_eq!(compare_as(Byte, &y, &x), Greater);
        }
    }
    assert_eq!(
        compare_as(Fold, b"a\x7b\x80\xff", b"\x60\x7b\x80\xff"),
        Less
    );
}

#[test]
fn random_comparison_is_seed_stable_antisymmetric_and_equal_on_identical_keys() {
    assert_eq!(cmp_random(b"alpha", b"alpha", 11), Equal);
    let order = cmp_random(b"alpha", b"beta", 11);
    assert_eq!(order, cmp_random(b"beta", b"alpha", 11).reverse());
    assert_eq!(order, cmp_random(b"alpha", b"beta", 11));
    assert_ne!(order, Equal);
}

#[test]
fn eisel_lemire_and_decimal_match_slow_across_80_bit_boundaries() {
    assert_eq!(eisel_lemire(false, 0, 0), None);
    assert_eq!(eisel_lemire(true, 1, -326), None);
    assert_eq!(eisel_lemire(false, 1, 326), None);
    for neg in [false, true] {
        assert_eq!(slow(b"", neg).0, 0);
        assert_eq!(decimal(b"", neg), slow(b"", neg));
    }
    let tail = &b"x42.5"[1..];
    assert_eq!(decimal(tail, false), slow(tail, false));
    assert_ne!(decimal(tail, false).0, 0);
    let mut hits = 0;
    for e in -325..326 {
        let Some(got) = eisel_lemire(false, 123_456_789_012_345, e) else {
            continue;
        };
        hits += 1;
        let text = format!("123456789012345e{e}");
        assert_eq!(got, slow(text.as_bytes(), false), "{text}");
        let negative = eisel_lemire(true, 123_456_789_012_345, e);
        assert_eq!(negative, Some(slow(text.as_bytes(), true)), "-{text}");
    }
    assert!(hits > 0);
    for text in GEN_DEC_CASES {
        assert_eq!(
            general(text.as_bytes()),
            slow(text.as_bytes(), false),
            "{text}"
        );
    }
}

/// Used by the word tests, which need whole buffers.
pub fn word_of(s: &[u8]) -> u64 {
    bytes_word(s, 0, s.len())
}
