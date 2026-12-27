//! `std/rt/str_tests.blood`. A borrowed text of Blood (`STR_CAP_BORROWED`) is a `&str` here, and an address
//! with a length is a slice of bytes.
use super::{INLINE, Str};
use crate::heap_allocs;
use std::panic::{AssertUnwindSafe, catch_unwind};

const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
/// 23 for Blood's `SSO_CEIL`: whether the text is inside of the value.
fn inside(s: &Str) -> bool {
    let at = std::ptr::from_ref(s).addr();
    s.parts().2 < 0 && (at..at + 24).contains(&s.as_ptr().addr())
}
fn on_heap(s: &Str) -> bool {
    s.parts().2 > 0 && !inside(s)
}
/// Two pages, of which only the first one may be read.
struct Pages(*mut u8);
const PAGE: usize = 65536;
impl Pages {
    fn new() -> Pages {
        // SAFETY: a new mapping touches nothing that exists, and the second half of it is locked.
        unsafe {
            let p = libc::mmap(
                std::ptr::null_mut(),
                PAGE * 2,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            );
            assert_ne!(p, libc::MAP_FAILED);
            assert_eq!(libc::mprotect(p.add(PAGE), PAGE, libc::PROT_NONE), 0);
            Pages(p.cast())
        }
    }
    /// The last `n` bytes that may be read.
    fn last(&mut self, n: usize) -> &mut [u8] {
        assert!(n <= PAGE);
        // SAFETY: they are in the first half, and `self` is lent to change.
        unsafe { std::slice::from_raw_parts_mut(self.0.add(PAGE - n), n) }
    }
}
impl Drop for Pages {
    fn drop(&mut self) {
        // SAFETY: the mapping was made with this size and is not used again.
        unsafe { libc::munmap(self.0.cast(), PAGE * 2) };
    }
}
fn text(b: &[u8]) -> &str {
    std::str::from_utf8(b).unwrap()
}

#[test]
#[cfg_attr(miri, ignore = "protects a page")]
fn borrowed_str_clone_val_reads_exactly_0_through_64_bytes_at_a_protected_page_boundary() {
    let mut pages = Pages::new();
    for n in 0..65 {
        let src = pages.last(n);
        // From 33 and not from 65 as in Blood: 65 + 63 is no ASCII, and text of Rust is always valid.
        (0..n).for_each(|i| src[i] = 33 + i as u8);
        let before = heap_allocs();
        let s = Str::from(text(src));
        if n <= INLINE {
            assert!(inside(&s) && heap_allocs() == before);
        } else {
            assert!(on_heap(&s) && s.as_ptr() != src.as_ptr());
        }
        assert_eq!(s.as_bytes(), src);
    }
}

#[test]
fn borrowed_str_free_val_drop_is_inert_and_push_copies_short_and_heap_length_lenders() {
    let source = "a".repeat(64);
    for n in [0, 1, 7, 16, 23, 24, 48] {
        let mut out = Str::from(&source[..n]);
        out.push_str(&source[..1]);
        assert_eq!(out, "a".repeat(n + 1));
        assert_eq!(source, "a".repeat(64));
    }
}

#[test]
fn str_clone_val_leaves_immortal_and_inline_cells_intact_and_detaches_short_owned_cells() {
    let lit = Str::lit(&LETTERS[..7]);
    assert_eq!((lit.clone().parts(), lit.parts().2), (lit.parts(), 0));
    // Short text in a block.
    let mut s = Str::with_capacity(24);
    s.push_str("bbbbbbb");
    assert!(on_heap(&s));
    let c = s.clone();
    assert!(inside(&c) && c == s);
    let d = c.clone();
    assert!(inside(&d) && d == c && d.parts().2 == c.parts().2);
}

#[test]
fn slice_v2_distinguishes_immortal_and_heap_lenders_and_owns_sso_slices() {
    let owned = Str::from(&LETTERS[..36]);
    for n in 0..8 {
        let view = &owned[1..1 + n];
        assert_eq!(view.as_ptr().addr(), owned.as_ptr().addr() + 1);
        assert_eq!(Str::from(view), LETTERS[1..1 + n]);
    }
    let short = Str::from(&LETTERS[..7]);
    let before = heap_allocs();
    let part = Str::from(&short[1..4]);
    assert!(inside(&part) && part == "bcd" && heap_allocs() == before);
    let copy = Str::from(&owned[1..30]);
    assert!(
        on_heap(&copy)
            && copy == "bcdefghijklmnopqrstuvwxyz0123"
            && copy.as_ptr().addr() != owned.as_ptr().addr() + 1
    );
}

/// The bytes that Blood counts are those of whole blocks, with a guard of 8 bytes. Here a block has none.
#[test]
fn str_block_take_accounts_state_heap_bytes_on_both_slab_bump_and_free_list_paths() {
    let before = crate::heap_bytes();
    let a = Str::from(&LETTERS[..24]);
    let middle = crate::heap_bytes();
    let b = Str::from(&LETTERS[..40]);
    assert_eq!((middle - before, crate::heap_bytes() - middle), (24, 56));
    drop((a, b));
    let before = crate::heap_bytes();
    assert_eq!(
        (
            Str::from(&LETTERS[..24]).len(),
            crate::heap_bytes() - before
        ),
        (24, 24)
    );
}

#[test]
fn str_copy_bytes_str_slice_v2_and_str_push_bytes_honor_exact_n_23_vs_n_24_sso_boundary() {
    let before = heap_allocs();
    let s = Str::from(&LETTERS[..23]);
    assert!(inside(&s) && s == LETTERS[..23] && heap_allocs() == before);
    let t = Str::from(&LETTERS[..24]);
    assert!(on_heap(&t) && t == LETTERS[..24] && heap_allocs() == before + 1);

    let heap = Str::from(&LETTERS[..30]);
    let before = heap_allocs();
    assert!(inside(&Str::from(&heap[1..24])) && heap_allocs() == before);
    assert!(on_heap(&Str::from(&heap[1..25])) && heap_allocs() == before + 1);

    let mut s = Str::from(&LETTERS[..22]);
    let before = heap_allocs();
    s.push_str(&LETTERS[22..23]);
    assert!(inside(&s) && s.len() == 23 && heap_allocs() == before);
    s.push_str(&LETTERS[23..24]);
    assert!(on_heap(&s) && s == LETTERS[..24] && heap_allocs() == before + 1);
}

/// What a slab does with a block that another thread frees is tested in `heme-alloc`.
#[test]
fn cross_thread_small_strs_drop_to_owner_slabs_without_entering_caller_tls_cache() {
    let make = |job: usize| {
        let (mut a, mut b) = (Str::new(), Str::new());
        a.push_str("0123456789abcdefghijklm");
        a.push_str(if job & 1 == 0 { "n" } else { "o" });
        b.push_str("0123456789abcdefghijklmnopqrstuvwxyzABC");
        b.push_str(if job & 1 == 0 { "D" } else { "E" });
        (a, b)
    };
    let outs: Vec<(Str, Str)> = std::thread::scope(|s| {
        let all: Vec<_> = (0..16).map(|job| s.spawn(move || make(job))).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    for (job, (a, b)) in outs.iter().enumerate() {
        assert_eq!((a.capacity(), b.capacity()), (24, 56));
        assert_eq!((a, b), (&make(job).0, &make(job).1));
    }
    drop(outs);
    let mine: Vec<(Str, Str)> = (0..16).map(make).collect();
    std::thread::scope(|s| {
        mine.into_iter().for_each(|pair| {
            s.spawn(move || assert_eq!((pair.0.len(), pair.1.len()), (24, 40)));
        });
    });
}

#[test]
fn a_str_grows_one_byte_at_a_time_across_the_23_byte_sso_boundary_and_drops_cleanly() {
    let mut s = Str::new();
    for n in 0..40 {
        s.push_str("x");
        assert_eq!(s, "x".repeat(n + 1));
        assert_eq!(inside(&s), n < INLINE);
    }
}

#[test]
fn clearing_a_str_keeps_its_capacity_and_refills_it_in_place() {
    let mut s = Str::with_capacity(64);
    s.push_str("aaaaaaaaaa");
    assert_eq!((s.len(), s.capacity()), (10, 64));
    let (data, before) = (s.as_ptr(), heap_allocs());
    s.clear();
    assert_eq!((s.len(), s.capacity()), (0, 64));
    s.push_str("aaaaaaaaaa");
    assert_eq!((&*s, s.capacity(), s.as_ptr()), ("aaaaaaaaaa", 64, data));
    assert_eq!(heap_allocs(), before);
}

#[test]
fn str_equal_agrees_across_sso_and_heap_spellings_of_the_same_bytes() {
    for n in 0..40 {
        let (a, b) = (Str::from(&LETTERS[..n]), Str::from(&LETTERS[..n]));
        assert_eq!(a, b);
        let mut c = Str::with_capacity(64);
        c.push_str(&a);
        assert_eq!(a, c);
        if n > 0 {
            assert_ne!(a, Str::from(&LETTERS[..n - 1]));
        }
    }
}

/// Rust does not lend a text to itself, so the copy is made before.
#[test]
fn a_str_appends_itself_at_the_sso_and_heap_boundaries() {
    for n in [0, 1, 7, 8, 15, 16, 22, 23, 24, 40] {
        let mut s = Str::with_capacity(n + 8);
        (0..n).for_each(|_| s.push('z'));
        assert_eq!(s.len(), n);
        let own = s.clone();
        s.push_str(&own);
        assert_eq!(s, "z".repeat(n * 2));
    }
}

fn stops<T>(f: impl FnOnce() -> T) -> bool {
    catch_unwind(AssertUnwindSafe(f)).is_err()
}
#[test]
fn str_join_alloc_traps_arena_out_of_memory_instead_of_integer_overflow_on_u64_length_wrap() {
    let mut s = Str::from("a");
    assert!(stops(|| s.reserve(usize::MAX)) && stops(|| s.reserve(usize::MAX / 2 + 2)));
    assert_eq!(s, "a");
    assert!(stops(|| Str::with_capacity(usize::MAX)));
}

#[test]
fn str_slice_v2_traps_bounds_check_on_out_of_bounds_indices_and_utf8_boundary_mid_codepoint() {
    let (a, e) = (Str::from("abcd"), Str::from("\u{e9}!"));
    let part = |s: &Str, from: usize, to: usize| stops(|| s[from..to].len());
    assert!(part(&a, 3, 1) && part(&a, 0, 5) && part(&e, 1, 9) && part(&e, 1, 2) && part(&e, 0, 1));
    assert!(!part(&a, 1, 3) && !part(&e, 0, 2));
}

// `str_utf8_valid` is the check of Rust's `str`, and `str_utf8_find_invalid` is `validate_utf8`.

/// `utf8_oracle_at`: the first wrong byte, or the length where the text is cut off.
fn oracle(b: &[u8]) -> Option<usize> {
    let mut i = 0;
    while i < b.len() {
        let (w, low, high) = match b[i] {
            0..=0x7f => {
                i += 1;
                continue;
            }
            0..0xc2 | 0xf5.. => return Some(i),
            0xe0 => (3, 0xa0, 0xbf),
            0xed => (3, 0x80, 0x9f),
            0xf0 => (4, 0x90, 0xbf),
            0xf4 => (4, 0x80, 0x8f),
            0xc2..=0xdf => (2, 0x80, 0xbf),
            0xe1..=0xef => (3, 0x80, 0xbf),
            _ => (4, 0x80, 0xbf),
        };
        for k in 1..w {
            let range = if k == 1 { low..=high } else { 0x80..=0xbf };
            match b.get(i + k) {
                None => return Some(b.len()),
                Some(c) if !range.contains(c) => return Some(i + k),
                Some(_) => {}
            }
        }
        i += w;
    }
    None
}
/// `utf8_judge`
fn judge(to: &mut [u8], pre: usize, bytes: &[u8], post: usize) -> bool {
    let n = pre + bytes.len() + post;
    to[..pre].fill(b'a');
    to[pre..pre + bytes.len()].copy_from_slice(bytes);
    to[pre + bytes.len()..n].fill(b'z');
    let text = &to[..n];
    let good = std::str::from_utf8(text).is_ok();
    assert_eq!(
        crate::bytes_to_str(text).err().map(|e| e.at as usize),
        oracle(text),
        "{text:x?}"
    );
    assert_eq!(good, oracle(text).is_none(), "{text:x?}");
    good
}

#[test]
#[cfg_attr(miri, ignore = "slow")]
fn str_utf8_valid_every_rfc_3629_edge_holds_behind_0_17_ascii_bytes_ahead_of_0_9_more_at_every_alignment()
 {
    let cases: [(&[u8], bool); 35] = [
        (b"", true),
        (b"A", true),
        (b"\0", true),
        (b"\x7f", true),
        (b"\xc2\x80", true),
        (b"\xdf\xbf", true),
        (b"\xc0\x80", false),
        (b"\xc1\xbf", false),
        (b"\xe0\xa0\x80", true),
        (b"\xe0\x9f\xbf", false),
        (b"\xed\x9f\xbf", true),
        (b"\xed\xa0\x80", false),
        (b"\xed\xbf\xbf", false),
        (b"\xee\x80\x80", true),
        (b"\xef\xbf\xbf", true),
        (b"\xf0\x90\x80\x80", true),
        (b"\xf0\x8f\xbf\xbf", false),
        (b"\xf4\x8f\xbf\xbf", true),
        (b"\xf4\x90\x80\x80", false),
        (b"\xf5\x80\x80\x80", false),
        (b"\xf8\x88\x80\x80\x80", false),
        (b"\xff", false),
        (b"\xfe", false),
        (b"\x80", false),
        (b"\xbf", false),
        (b"\xc2\x80\x80", false),
        (b"\xc2", false),
        (b"\xe0\xa0", false),
        (b"\xf0\x90\x80", false),
        (b"\xf4", false),
        (b"\xc2\x41", false),
        (b"\xe1\x80\x41", false),
        (b"\xf1\x80\x80\x41", false),
        (b"\xf1\xc0\x80\x80", false),
        (b"\xe2\x82\xac\xf0\x9f\x98\x80\xc3\xa9", true),
    ];
    let mut buf = [0; 64];
    for (bytes, good) in cases {
        for align in 0..8 {
            for pre in 0..18 {
                for post in 0..10 {
                    assert_eq!(
                        judge(&mut buf[align..], pre, bytes, post),
                        good,
                        "{bytes:x?}"
                    );
                }
            }
        }
    }
}

#[test]
#[cfg_attr(miri, ignore = "slow")]
fn str_utf8_valid_matches_the_arithmetic_oracle_on_every_2_byte_pair_and_the_3_and_4_byte_boundary_bytes()
 {
    let mut buf = [0; 64];
    for a in 0..=255 {
        for b in 0..=255 {
            judge(&mut buf, 0, &[a, b], 0);
            judge(&mut buf, 7, &[a, b], 7);
        }
    }
    const EDGES: [u8; 10] = [0x00, 0x7f, 0x80, 0x8f, 0x90, 0x9f, 0xa0, 0xbf, 0xc0, 0xff];
    for lead in 0xe0..=0xff {
        for b in 0x70..0xd0 {
            for c in EDGES {
                judge(&mut buf, 5, &[lead, b, c], 1);
                for d in EDGES {
                    judge(&mut buf, 3, &[lead, b, c, d], 9);
                }
            }
        }
    }
}

#[test]
#[cfg_attr(miri, ignore = "slow")]
fn str_utf8_valid_matches_the_arithmetic_oracle_on_4000_seeded_strings_half_of_them_corrupted_at_one_byte()
 {
    const TOKENS: [&[u8]; 8] = [
        b"a",
        b"\0",
        b"\x7f",
        b"\xc3\xa9",
        b"\xe2\x82\xac",
        b"\xed\x9f\xbf",
        b"\xf0\x9f\x98\x80",
        b"\xf4\x8f\xbf\xbf",
    ];
    const NOISE: &[u8] = b"\x80\xbf\xc0\xc1\xc2\xe0\xed\xf0\xf4\xf5\xff\xa0\x90\x8f\x41";
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        seed as usize
    };
    let mut buf = [0; 112];
    let mut valid = 0;
    for round in 0..4000 {
        let count = (next() >> 33) % 24;
        let mut bytes: Vec<u8> = (0..count)
            .flat_map(|_| TOKENS[(next() >> 40) % TOKENS.len()])
            .copied()
            .collect();
        let x = next();
        if x >> 63 == 1 && !bytes.is_empty() {
            let at = (x >> 20) % bytes.len();
            bytes[at] = NOISE[(x >> 8) % NOISE.len()];
        }
        valid += usize::from(judge(&mut buf[round % 8..], 0, &bytes, 0));
    }
    assert!(valid > 1800 && valid < 3800, "{valid}");
}

#[test]
#[cfg_attr(miri, ignore = "protects a page")]
fn str_utf8_valid_never_loads_past_n_0_to_31_bytes_ending_on_a_prot_none_page() {
    let mut pages = Pages::new();
    for n in 0..32 {
        assert!(judge(pages.last(n), n, b"", 0));
        if n >= 3 {
            assert!(judge(pages.last(n), n - 3, b"\xe2\x82\xac", 0));
            assert!(!judge(pages.last(n), n - 3, b"\xf0\x9f\x98", 0));
        }
    }
}

#[test]
fn str_zeroize_wipes_full_heap_capacity_including_bytes_past_len_after_str_clear_and_keeps_block() {
    let mut s = Str::with_capacity(64);
    s.push_str("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ!!");
    s.clear();
    // The address without a borrow of the text, which the changes below would end.
    let (data, cap, before) = (s.data, s.capacity(), heap_allocs());
    // SAFETY: all bytes of the block were written, and it stays where it is.
    let byte = |i: usize| unsafe { data.add(i).read() };
    assert!(cap == 64 && byte(0) == b'0' && byte(63) == b'!');
    s.zeroize();
    assert_eq!(
        (&*s, s.data, s.capacity(), heap_allocs()),
        ("", data, cap, before)
    );
    assert!((0..cap).all(|i| byte(i) == 0));
    s.push_str("reused-after-zeroize-0123456789");
    assert_eq!(
        (&*s, heap_allocs()),
        ("reused-after-zeroize-0123456789", before)
    );
    assert!(byte(0) == b'r' && byte(cap - 1) == 0);
    s.zeroize();
    assert!(s.is_empty() && s.capacity() == cap && (0..cap).all(|i| byte(i) == 0));
}

#[test]
fn str_zeroize_wipes_all_24_raw_slot_bytes_for_inline_sso_strings_of_lengths_1_through_23() {
    for n in 1..24 {
        let mut s = Str::from(&LETTERS[..n]);
        s.zeroize();
        assert_eq!(s, "");
        // SAFETY: all 24 bytes of a `Str` are initialized.
        let raw = unsafe { std::ptr::from_ref(&s).cast::<[u8; 24]>().read() };
        // The last byte says that the text is inside.
        assert_eq!((&raw[..23], raw[23]), (&[0; 23][..], 0x80));
        s.push_str("next");
        assert_eq!(s, "next");
    }
}

#[test]
fn str_zeroize_leaves_static_empty_null_data_and_str_cap_borrowed_backing_bytes_untouched() {
    let long = "a read-only static literal strictly longer than twenty-three bytes";
    let before = heap_allocs();
    for lit in ["", "short literal", long] {
        let mut s = Str::lit(lit);
        s.zeroize();
        assert!(s.is_empty() && s.parts().2 <= 0);
    }
    assert_eq!((long.len(), heap_allocs()), (66, before));
}

#[test]
fn str_reserve_keeps_sso_up_to_23_bytes_promotes_cleanly_at_24_and_grows_heap_without_losing_data()
{
    let before = heap_allocs();
    let mut s = Str::new();
    s.reserve(0);
    s.reserve(23);
    s.push_str("12345678901234567890123");
    assert!(inside(&s) && heap_allocs() == before);

    let mut s = Str::from("1234567890123456789012");
    s.reserve(1);
    assert!(inside(&s) && heap_allocs() == before);
    s.reserve(2);
    assert!(
        s.capacity() >= 24
            && on_heap(&s)
            && s == "1234567890123456789012"
            && heap_allocs() == before + 1
    );
    s.push_str("34");
    assert!(s == "123456789012345678901234" && heap_allocs() == before + 1);

    let mut h = Str::with_capacity(64);
    h.push_str("prefix:");
    let (data, cap, before) = (h.as_ptr(), h.capacity(), heap_allocs());
    h.reserve(cap - h.len());
    assert_eq!(
        (h.as_ptr(), h.capacity(), heap_allocs()),
        (data, cap, before)
    );
    let more = cap - h.len() + 1;
    h.reserve(more);
    assert!(h.capacity() > cap && h == "prefix:");
    let before = heap_allocs();
    (0..more).for_each(|_| h.push('x'));
    assert!(h.len() == cap + 1 && h.starts_with("prefix:xxx") && heap_allocs() == before);
    h.clear();
    let (data, cap) = (h.as_ptr(), h.capacity());
    h.reserve(cap);
    assert_eq!(
        (h.as_ptr(), h.capacity(), heap_allocs()),
        (data, cap, before)
    );
}

#[test]
fn str_reserve_promotes_static_str_cap_borrowed_and_null_data_headers_without_freeing_them() {
    let before = heap_allocs();
    let mut s = Str::lit("hello");
    s.reserve(18);
    assert!(s == "hello" && heap_allocs() == before);
    s.reserve(40);
    assert!(s == "hello" && s.capacity() >= 45 && heap_allocs() == before + 1);
    s.push_str("0123456789012345678901234567890123456789");
    assert!(s.len() == 45 && heap_allocs() == before + 1);

    let long = "a static literal strictly longer than twenty-three bytes";
    let mut s = Str::lit(long);
    s.reserve(8);
    assert!(s.capacity() >= long.len() + 8);
    let before = heap_allocs();
    s.push_str(":tail!");
    assert!(s.ends_with("bytes:tail!") && heap_allocs() == before);

    let owner = Str::from("borrowed-owner-must-stay-intact-0123");
    let mut s = Str::from(&*owner);
    s.push_str("-appended-safely");
    assert_eq!(s, "borrowed-owner-must-stay-intact-0123-appended-safely");
    assert_eq!(owner, "borrowed-owner-must-stay-intact-0123");
}

#[test]
fn str_spare_begin_slot_commit_reuses_heap_capacity_with_zero_allocations_and_promotes_sso_static_borrowed()
 {
    assert!(!Str::new().push_with(0, |_| unreachable!()));
    let mut s = Str::from("abc");
    assert!(!s.push_with(20, |_| unreachable!()) && s == "abc");
    let write = |c: u8, n: usize| {
        move |to: &mut [u8]| {
            to[..n].fill(c);
            n as u64
        }
    };
    assert!(s.push_with(32, |to| write(b'x', 24)(&mut to[..32])));
    assert!(s.len() == 27 && s.starts_with("abc") && s.ends_with("xxxx"));

    let mut h = Str::with_capacity(128);
    let (data, cap, before) = (h.as_ptr(), h.capacity(), heap_allocs());
    for round in 0..3 {
        h.clear();
        assert!(h.push_with(64, write(b'a' + round, 64)) && h.push_with(40, write(b'Z', 16)));
        assert_eq!(h.len(), 80);
    }
    assert_eq!(
        (h.as_ptr(), h.capacity(), heap_allocs()),
        (data, cap, before)
    );
    assert_eq!((h.as_bytes()[0], h.as_bytes()[64]), (b'c', b'Z'));
    assert!(h.push_with(16, |_| 0) && h.len() == 80);

    let mut lit = Str::lit("static-prefix-0123456789abcdef");
    assert!(lit.push_with(16, write(b'!', 4)));
    assert_eq!(lit, "static-prefix-0123456789abcdef!!!!");
    assert!(stops(|| lit.push_with(16, |_| 17)) && stops(|| lit.push_with(16, write(0xff, 1))));
    assert_eq!(lit, "static-prefix-0123456789abcdef!!!!");
}

#[test]
fn str_clone_val_and_str_free_val_handle_empty_static_sso_borrowed_and_heap_headers_by_value() {
    let before = heap_allocs();
    for s in [
        Str::new(),
        Str::lit(""),
        Str::lit(&LETTERS[..12]),
        Str::from("12345678"),
    ] {
        assert_eq!((s.clone(), s.clone().parts().2), (s.clone(), s.parts().2));
    }
    let mut empty = Str::with_capacity(24);
    assert!(inside(&empty.clone()) && heap_allocs() == before + 1);
    for n in [1, 4, 8, 15, 16, 23] {
        empty.clear();
        empty.push_str(&LETTERS[..n]);
        for c in [empty.clone(), Str::from(&LETTERS[..n])] {
            assert!(inside(&c) && c == LETTERS[..n] && (c.parts().2 >> 56) & 31 == n as i64);
        }
    }
    assert_eq!(heap_allocs(), before + 1);
    for n in [24, 25, 56, 57, 80] {
        let src = Str::from("0123456789".repeat(8)[..n].to_string());
        let before = heap_allocs();
        let c = src.clone();
        assert!(
            heap_allocs() == before + 1
                && on_heap(&c)
                && c == src
                && c.as_ptr() != src.as_ptr()
                && c.capacity() >= n
        );
    }
}

#[test]
fn str_push_bytes_appends_short_and_long_n_gt_32_payloads_in_place_without_reallocating() {
    let src: String = (0..133u8).map(|i| char::from(33 + i % 90)).collect();
    for n in [0, 1, 3, 4, 8, 16, 24, 32, 33, 64, 128] {
        let mut s = Str::with_capacity(256);
        s.push_str(&src[..5]);
        let (data, cap, before) = (s.as_ptr(), s.capacity(), heap_allocs());
        s.push_str(&src[5..5 + n]);
        assert_eq!(
            (&*s, s.as_ptr(), s.capacity(), heap_allocs()),
            (&src[..5 + n], data, cap, before)
        );
    }
}

#[test]
fn str_clone_val_copies_24_through_64_bytes_across_warm_and_flushed_caches() {
    let src: String = (0..64u8).map(|i| char::from(33 + i)).collect();
    for n in 24..65 {
        for _ in 0..2 {
            let a = Str::from(&src[..n]);
            let mut b = a.clone();
            assert!(on_heap(&b) && b == src[..n]);
            if n <= 56 {
                assert_eq!(b.capacity(), if n == 24 { 24 } else { 56 });
            }
            b.make_ascii_lowercase();
            assert_eq!(a, src[..n]);
        }
    }
}

#[test]
fn str_push_slow_place_appends_sso_cells_in_place_and_grows_empty_sso_and_heap_cells() {
    let src: String = (0..64u8).map(|i| char::from(33 + i)).collect();
    for (start, more) in [
        (0, 5),
        (0, 30),
        (5, 0),
        (5, 1),
        (5, 8),
        (5, 18),
        (10, 14),
        (10, 30),
        (24, 1),
        (24, 16),
        (24, 40),
    ] {
        let mut s = Str::from(&src[..start]);
        let before = heap_allocs();
        s.push_str(&src[start..start + more]);
        assert_eq!(s, src[..start + more]);
        assert_eq!(inside(&s), start + more <= INLINE);
        assert!(!inside(&s) || heap_allocs() == before);
        assert!(s.capacity() >= start + more);
    }
}
