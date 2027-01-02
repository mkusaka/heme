//! Translated from `std/map_tests.blood`.
// The translation keeps the shape of the original assertions.
#![allow(clippy::all, dead_code, unused_imports, unused_mut, unused_variables)]
use super::*;
// `Piece::put` would hide `Map::put`, so another `Piece` stands in for it here.
use support::{Bytes, NoPiece as Piece, expect_trap_msg, now_ns, set_at, text};
mod support;

#[test]
fn owned_rust_text_matches_blood_text_keys_and_borrowed_probes() {
    let keys = ["", "a\0b", "é", "0123456789abcdef0123456789abcdef"];
    let mut rust_keys = Map::<String, usize>::new();
    let mut blood_keys = Map::<Str, usize>::new();
    for (i, key) in keys.into_iter().enumerate() {
        let owned = key.to_owned();
        let blood = Str::from(key);
        assert_eq!(Hash::hash(&owned), Hash::hash(&blood));
        assert!(Hash::same(&owned, &key.to_owned()));
        rust_keys.insert(owned, i);
        blood_keys.insert(blood, i);
    }
    let embedded_nul = keys[1];
    let mut set = Set::<String>::new();
    assert!(set.insert_borrowed(embedded_nul));
    {
        let _budget = AllocBudget::new(0);
        assert!(!rust_keys.insert_borrowed(embedded_nul, 23));
        assert!(!set.insert_borrowed(embedded_nul));
    }
    blood_keys.insert_str_view(embedded_nul, 23);
    assert!(rust_keys.insert_borrowed("new", 47));
    blood_keys.insert_str_view("new", 47);
    for key in keys.into_iter().chain(["a", "a\0", "e", "new"]) {
        let _budget = AllocBudget::new(0);
        assert_eq!(rust_keys.contains(key), blood_keys.contains_str(key));
        assert_eq!(rust_keys.lookup(key), blood_keys.lookup_str(key));
    }
}

pub(crate) fn check_mt_bytes_flip_miss_zero_alloc(lm: &Map<Str, u64>, ls: &Set<Str>, fv: &[u8]) {
    let _budget = AllocBudget::new(0);
    assert!(
        !lm.contains_bytes(fv) && matches!(lm.lookup_bytes(fv), None) && !ls.contains_bytes(fv)
    );
}

pub(crate) fn check_mt_bytes_nul_zero_alloc(m: &Map<Str, u64>, s: &Set<Str>, nul_mid: &[u8]) {
    let _budget = AllocBudget::new(0);
    assert!(nul_mid.len() >= 1);
    assert!(m.lookup_bytes(nul_mid) == Some(99));
    assert!(s.contains_bytes(nul_mid));
    assert!(m.lookup_bytes(&nul_mid[..1]) == Some(4));
}

pub(crate) fn check_mt_drain_64_zero_alloc(drained: &mut Map<CollideKey, u64>) {
    let _budget = AllocBudget::new(0);
    for i in 0..64u64 {
        assert!(drained.remove(&CollideKey { bucket: 7, id: i }) == Some(i * 2));
    }
}

pub(crate) fn mt_refill_96_zero_alloc(drained: &mut Map<CollideKey, u64>) {
    let _budget = AllocBudget::new(0);
    for i in 0..96u64 {
        drained.insert(
            CollideKey {
                bucket: 7,
                id: 1000 + i,
            },
            i,
        );
    }
}

pub(crate) fn check_mt_ensure_100_zero_alloc(one_res: &mut Map<CollideKey, u64>) {
    let _budget = AllocBudget::new(0);
    for i in 0..100u64 {
        let pos: u64 = one_res.ensure(
            CollideKey {
                bucket: 13,
                id: 1000 + i,
            },
            i + 500,
        );
        assert!(pos == i + 1 && one_res.capacity() == 512);
    }
}

pub(crate) fn mt_ensure_collide_zero_alloc(
    m: &mut Map<CollideKey, u64>,
    bucket: u64,
    id: u64,
    val: u64,
) -> u64 {
    let _budget = AllocBudget::new(0);
    m.ensure(CollideKey { bucket, id }, val)
}

pub(crate) fn mt_insert_collide_zero_alloc(
    m: &mut Map<CollideKey, u64>,
    bucket: u64,
    id: u64,
    val: u64,
) {
    let _budget = AllocBudget::new(0);
    m.insert(CollideKey { bucket, id }, val);
}

pub(crate) fn check_mt_replace_vec_8_zero_alloc(
    m: &mut Map<u64, Vec<u64>>,
    fresh_in: Vec<u64>,
) -> Vec<u64> {
    let _budget = AllocBudget::new(0);
    let mut fresh: Vec<u64> = fresh_in;
    for i in 0u64..8 {
        match m.replace(i * 11 + 1, fresh) {
            Some(value) => {
                assert!(value.len() == 3 && value[0] == i && value[2] == i + 20);
                fresh = value;
            }
            None => {
                assert!(false);
                fresh = Vec::new();
            }
        }
    }
    fresh
}

pub(crate) fn check_mt_borrowed_str_41_zero_alloc(m: &mut Map<Str, u64>, kv: &[Str]) {
    let _budget = AllocBudget::new(0);
    assert!(kv.len() >= 41);
    for len in 0u64..41 {
        let want: u64 = len * 100 + 1;
        assert!(m.contains_str(&kv[len as usize]));
        assert_eq!(m.get_str(&kv[len as usize]).unwrap_or(0), want);
        assert!(m.lookup_str(&kv[len as usize]) == Some(want));
        assert_eq!(m.index_of_str(&kv[len as usize]).unwrap_or(999), len);
        assert!(m.index_of_str_opt(&kv[len as usize]) == Some(len));
        assert_eq!(m.ensure_str(&kv[len as usize], 999999), len);
        match m.get_view_str(&kv[len as usize]) {
            Some(value) => {
                assert_eq!(*value, want);
            }
            None => {
                assert!(false);
            }
        }
        m.insert_str_view(&kv[len as usize], want + 5);
        assert_eq!(m.get_str(&kv[len as usize]).unwrap_or(0), want + 5);
    }
}

pub(crate) fn check_mt_seek_slow_hits_zero_alloc(wm: &mut Map<Str, u64>, wv: &[Str]) {
    let _budget = AllocBudget::new(0);
    for i in 0..wv.len() as u64 {
        let want: u64 = i + 1;
        assert!(wm.contains_str(&wv[i as usize]));
        assert_eq!(wm.get_str(&wv[i as usize]).unwrap_or(0), want);
        assert_eq!(wm.index_of_str(&wv[i as usize]).unwrap_or(9999), i);
        assert_eq!(wm.ensure_str(&wv[i as usize], 999999), i);
        wm.insert_str_view(&wv[i as usize], want + 10);
        assert_eq!(wm.get(&wv[i as usize]).unwrap_or(0), want + 10);
    }
}

pub(crate) fn mt_insert_tag_12_zero_alloc(m: &mut Map<Str, u64>) {
    let _budget = AllocBudget::new(0);
    for i in 0u64..12 {
        let mut k: Str = Str::lit("tag_");
        rt::Piece::put(&i, &mut k);
        m.insert(k, i * 10);
    }
}

pub(crate) fn check_mt_replace_tag5_reserve0_zero_alloc(m: &mut Map<Str, u64>) {
    let _budget = AllocBudget::new(0);
    assert!(m.replace(Str::lit("tag_5"), 555) == Some(50));
    m.reserve(0);
}

pub(crate) fn mt_overwrite_tag3_long_zero_alloc(m: &mut Map<Str, u64>) {
    let _budget = AllocBudget::new(0);
    m.insert(Str::lit("tag_3"), 333);
    m.insert(Str::lit("long_key_1234"), 99);
}

pub(crate) fn mt_clear_u64_zero_alloc(pre: &mut Map<u64, u64>) {
    let _budget = AllocBudget::new(0);
    pre.clear();
}

pub(crate) fn check_mt_clear_refill_collide_zero_alloc(u: &mut Map<CollideKey, u64>) {
    let _budget = AllocBudget::new(0);
    u.clear();
    for i in 0u64..24 {
        u.insert(
            CollideKey {
                bucket: 5,
                id: i + 100,
            },
            i * 3,
        );
    }
    assert!(u.replace(CollideKey { bucket: 5, id: 105 }, 999) == Some(15));
}

pub(crate) fn check_mt_ensure_insert_view_zero_alloc(ms: &mut Map<Str, u64>, kv: &[Str]) {
    let _budget = AllocBudget::new(0);
    for i in 0..kv.len() as u64 {
        assert_eq!(ms.ensure_str(&kv[i as usize], 999999), i);
        assert_eq!(ms.get_str(&kv[i as usize]).unwrap_or(999999), i * 11);
    }
    for i in 0..kv.len() as u64 {
        ms.insert_str_view(&kv[i as usize], i * 100 + 1);
    }
}

pub(crate) fn check_mt_remove_empty_wide_zero_alloc(
    e_new: &mut Map<u64, WideMapVal>,
    e_cap: &mut Map<u64, WideMapVal>,
    e_clr: &mut Map<u64, WideMapVal>,
    e_drain: &mut Map<u64, WideMapVal>,
) {
    let _budget = AllocBudget::new(0);
    assert!(matches!(e_new.remove(&1), None));
    assert!(matches!(e_cap.remove(&1), None));
    assert!(matches!(e_clr.remove(&1), None));
    assert!(matches!(e_drain.remove(&7), None));
}

pub(crate) fn check_mt_remove_collide_zero_alloc(tm: &mut Map<CollideKey, u64>) {
    let _budget = AllocBudget::new(0);
    assert!(matches!(tm.remove(&CollideKey { id: 99, bucket: 0 }), None));
    assert!(tm.remove(&CollideKey { id: 18, bucket: 0 }) == Some(180));
    assert!(tm.remove(&CollideKey { id: 16, bucket: 0 }) == Some(160));
    assert!(matches!(tm.remove(&CollideKey { id: 18, bucket: 0 }), None));
}

pub(crate) fn check_mt_replace_wide_64_pair_zero_alloc(pm: &mut Map<u64, WideMapVal>) {
    let _budget = AllocBudget::new(0);
    for i in 0..64u64 {
        assert!(matches!(
            pm.replace(i * 17 + 3, wide_map_val_empty(i)),
            None
        ));
    }
    assert_eq!(pm.len(), 64);
    for i in 0..64u64 {
        match pm.replace(i * 17 + 3, wide_map_val_empty(i + 100)) {
            Some(prev) => {
                assert_eq!(prev.tag, i);
            }
            None => {
                assert!(false);
            }
        }
    }
    assert_eq!(pm.len(), 64);
}

pub(crate) fn check_mt_replace_wide_64_refill_zero_alloc(pm: &mut Map<u64, WideMapVal>) {
    let _budget = AllocBudget::new(0);
    for i in 0..64u64 {
        assert!(matches!(
            pm.replace(i * 19 + 5, wide_map_val_empty(i + 200)),
            None
        ));
    }
    assert_eq!(pm.len(), 64);
}

pub(crate) fn check_mt_set_insert_hits_zero_alloc(
    s: &mut Set<Str>,
    empty_slice: &str,
    short_slice: &str,
    mid_slice: &str,
    word_slice: &str,
    long_slice: &str,
    packed: &str,
) {
    let _budget = AllocBudget::new(0);
    assert!(packed.len() >= 12);
    assert!(!s.insert_str_view(""));
    assert!(!s.insert_str_view(empty_slice));
    assert!(!s.insert_str_view(short_slice));
    assert!(!s.insert_str_view("alpha"));
    assert!(!s.insert_str_view(mid_slice));
    assert!(!s.insert_str_view(word_slice));
    assert!(!s.insert_str_view(long_slice));
    assert!(!s.insert_str_view(&packed[7..12]));
}

pub(crate) fn check_mt_set_insert_200_hits_zero_alloc(s: &mut Set<Str>, kv: &[Str]) {
    let _budget = AllocBudget::new(0);
    assert!(kv.len() >= 200);
    for i in 0..200u64 {
        assert!(!s.insert_str_view(&kv[i as usize]));
    }
}

pub(crate) fn mt_new_u64_first_insert_at_most_five() -> Map<u64, u64> {
    let _budget = AllocBudget::new(5);
    let mut mu: Map<u64, u64> = Map::<u64, u64>::new();
    mu.insert(42, 99);
    mu
}

pub(crate) fn check_mt_u64_insert_1_12_zero_alloc(mu: &mut Map<u64, u64>) {
    let _budget = AllocBudget::new(0);
    assert!(mu.len() == 1 && mu.capacity() == 16);
    assert_eq!(mu.get(&42).unwrap_or(0), 99);
    for i in 1..12u64 {
        mu.insert(i, i * 10);
    }
}

pub(crate) fn mt_new_str_first_ensure_at_most_five() -> (Map<Str, u64>, u64) {
    let _budget = AllocBudget::new(5);
    let mut ms: Map<Str, u64> = Map::<Str, u64>::new();
    let s0: u64 = ms.ensure_str("alpha", 7);
    (ms, s0)
}

pub(crate) fn check_mt_map_eq_zero_alloc(
    m1: &Map<Str, u64>,
    m2: &Map<Str, u64>,
    m_diff_val: &Map<Str, u64>,
    m_diff_key: &Map<Str, u64>,
    m_short: &Map<Str, u64>,
    empty_m: &Map<Str, u64>,
) {
    let _budget = AllocBudget::new(0);
    assert!(m1 == m1 && m1 == m2 && m2 == m1);
    assert!(m1 != m_diff_val && m1 != m_diff_key && m1 != m_short && m1 != empty_m);
}

pub(crate) fn check_mt_set_eq_zero_alloc(
    s1: &Set<Str>,
    s2: &Set<Str>,
    s3: &Set<Str>,
    empty_s: &Set<Str>,
) {
    let _budget = AllocBudget::new(0);
    assert!(s1 == s1 && s1 == s2 && s2 == s1);
    assert!(s1 != s3 && s1 != empty_s);
}

pub(crate) fn check_mt_for_each_empty_zero_alloc(empty: &Map<Str, u64>) {
    let _budget = AllocBudget::new(0);
    let mut seen_e: u64 = 0;
    rt::sure(
        empty.for_each(|_k: &Str, &_v| -> Result<_, std::convert::Infallible> {
            seen_e += 1;
            Ok(())
        }),
    );
    assert_eq!(seen_e, 0);
}

pub(crate) fn check_mt_for_each_one_zero_alloc(one: &Map<u64, u64>) {
    let _budget = AllocBudget::new(0);
    let mut got_k: u64 = 0;
    let mut got_v: u64 = 0;
    let mut seen_one: u64 = 0;
    rt::sure(
        one.for_each(|&k, &v| -> Result<_, std::convert::Infallible> {
            seen_one += 1;
            got_k = k;
            got_v = v;
            Ok(())
        }),
    );
    assert!(seen_one == 1 && got_k == 7 && got_v == 70);
}

pub(crate) fn check_mt_for_each_multi_zero_alloc(m: &Map<u64, u64>) {
    let _budget = AllocBudget::new(0);
    let mut sum: u64 = 0;
    let mut first: u64 = 0;
    let mut last: u64 = 0;
    let mut seen: u64 = 0;
    rt::sure(m.for_each(|&k, &v| -> Result<_, std::convert::Infallible> {
        if seen == 0 {
            first = k;
        }
        last = k;
        sum += v;
        seen += 1;
        Ok(())
    }));
    assert!(seen == 3 && first == 1 && last == 3 && sum == 60);
}

pub(crate) fn check_mt_for_each_buckets_zero_alloc(buckets: &Map<u64, MapBucket>) {
    let _budget = AllocBudget::new(0);
    let mut total: u64 = 0;
    let mut items: u64 = 0;
    let mut keys: u64 = 0;
    rt::sure(
        buckets.for_each(|&k, b: &MapBucket| -> Result<_, std::convert::Infallible> {
            total += b.total;
            items += b.items.len() as u64;
            keys += k;
            Ok(())
        }),
    );
    assert!(total == 130 && items == 3 && keys == 13);
}

pub(crate) fn mt_for_each_mut_zero_alloc(m: &mut Map<Str, u64>) -> (u64, u64) {
    let _budget = AllocBudget::new(0);
    let mut key_bytes: u64 = 0;
    let mut order_hash: u64 = 0;
    rt::sure(
        m.for_each_mut(|k: &Str, v| -> Result<_, std::convert::Infallible> {
            *v += 10;
            key_bytes += k.len() as u64;
            order_hash = order_hash * 257 + k.as_bytes()[0] as u64;
            Ok(())
        }),
    );
    (key_bytes, order_hash)
}

pub(crate) fn check_mt_values_view_mut_zero_alloc(m: &mut Map<Str, u64>) {
    let _budget = AllocBudget::new(0);
    let mut vs = m.values_view_mut();
    assert_eq!(vs.len() as u64, 3);
    vs[0] = 100;
    vs[1] = 200;
    vs[2] = 300;
}

pub(crate) fn mt_remove_owned_zero_alloc(
    m: &mut Map<OwnedMapKey, OwnedMapVal>,
    id: u64,
    tag: Str,
) -> Option<OwnedMapVal> {
    let _budget = AllocBudget::new(0);
    m.remove(&OwnedMapKey { id, tag })
}

pub(crate) fn mt_shift_remove_owned_zero_alloc(
    m: &mut Map<OwnedMapKey, OwnedMapVal>,
    id: u64,
    tag: Str,
) -> Option<OwnedMapVal> {
    let _budget = AllocBudget::new(0);
    m.shift_remove(&OwnedMapKey { id, tag })
}

pub(crate) fn check_mt_set_remove_owned_zero_alloc(s: &mut Set<OwnedMapKey>) {
    let _budget = AllocBudget::new(0);
    assert!(s.remove(&OwnedMapKey {
        id: 10,
        tag: Str::lit("s10")
    }));
    assert!(!s.remove(&OwnedMapKey {
        id: 10,
        tag: Str::lit("s10")
    }));
    assert!(s.shift_remove(&OwnedMapKey {
        id: 30,
        tag: Str::lit("s30")
    }));
}

pub(crate) fn check_mt_get_view_str_zero_alloc(ms: &Map<Str, Str>) {
    let _budget = AllocBudget::new(0);
    assert!(
        (match ms.get_view(&Str::lit("a")) {
            Some(v) => v == "alpha" && v.len() == 5,
            None => false,
        })
    );
    assert!(
        (match ms.get_view(&Str::lit("b")) {
            Some(v) => v == "beta" && v.len() == 4,
            None => false,
        })
    );
    assert!(
        (match ms.get_view(&Str::lit("c")) {
            Some(v) => v == "gamma" && v.len() == 5,
            None => false,
        })
    );
    assert!(matches!(ms.get_view(&Str::lit("missing")), None));
}

pub(crate) fn check_mt_get_view_u64_zero_alloc(mu: &Map<Str, u64>) {
    let _budget = AllocBudget::new(0);
    assert!(
        (match mu.get_view(&Str::lit("ten")) {
            Some(v) => *v == 10,
            None => false,
        })
    );
    assert!(
        (match mu.get_view(&Str::lit("twenty")) {
            Some(v) => *v == 20,
            None => false,
        })
    );
    assert!(matches!(mu.get_view(&Str::lit("none")), None));
}

pub(crate) fn check_mt_get_view_owned_zero_alloc(
    mo: &Map<OwnedMapKey, OwnedMapVal>,
    k1: &OwnedMapKey,
    k2: &OwnedMapKey,
    km: &OwnedMapKey,
) {
    let _budget = AllocBudget::new(0);
    assert!(
        (match mo.get_view(k1) {
            Some(v) => v.score == 11 && v.note == "n1",
            None => false,
        })
    );
    assert!(
        (match mo.get_view(k2) {
            Some(v) => v.score == 22 && v.note == "n2",
            None => false,
        })
    );
    assert!(matches!(mo.get_view(km), None));
}

pub(crate) fn check_mt_replace_ensure_60_zero_alloc(m: &mut Map<u64, u64>) {
    let _budget = AllocBudget::new(0);
    for i in 0u64..60 {
        let prev: Option<u64> = m.replace(i * 13 + 1, i * 100 + 1);
        assert!(prev == Some(i * 100));
        assert_eq!(m.ensure(i * 13 + 1, 999999), i);
    }
}

pub(crate) fn check_mt_str_view_hits_zero_alloc(m: &mut Map<Str, u64>, parts: &Vec<&str>) {
    let _budget = AllocBudget::new(0);
    assert_eq!(m.ensure_str(parts[4], 999), 0);
    assert_eq!(m.ensure_str(parts[5], 999), 2);
    assert!(m.contains_str(parts[0]) && m.contains_str(parts[1]) && m.contains_str(parts[3]));
    assert!(!m.contains_str(parts[6]));
    assert_eq!(m.get_str(parts[0]).unwrap_or(0), 10);
    assert_eq!(m.get_str(parts[2]).unwrap_or(0), 30);
    assert!(m.lookup_str(parts[1]) == Some(20));
    assert!(matches!(m.lookup_str(parts[6]), None));
    assert!(
        (match m.get_view_str(parts[3]) {
            Some(v) => *v == 40,
            None => false,
        })
    );
    assert!(matches!(m.get_view_str(parts[6]), None));
    assert_eq!(m.index_of_str(parts[2]).unwrap_or(99), 2);
    assert!(m.index_of_str_opt(parts[3]) == Some(3));
    assert!(matches!(m.index_of_str_opt(parts[6]), None));
    m.insert_str_view(parts[1], 25);
    assert_eq!(m.get_str(parts[1]).unwrap_or(0), 25);
}

pub(crate) fn check_mt_str_view_utf8_zero_alloc(m: &mut Map<Str, u64>) {
    let _budget = AllocBudget::new(0);
    assert_eq!(m.get_str("").unwrap_or(0), 1);
    assert_eq!(m.get_str("café-λ").unwrap_or(0), 2);
    assert_eq!(m.ensure_str("café-λ", 99), 6);
}

pub(crate) fn check_mt_set_contains_empty_zero_alloc(s: &Set<Str>, p0: &str, alpha_slice: &str) {
    let _budget = AllocBudget::new(0);
    assert!(!s.contains_str(""));
    assert!(!s.contains_str("alpha"));
    assert!(!s.contains_str(p0));
    assert!(!s.contains_str(alpha_slice));
}

pub(crate) fn check_mt_set_contains_hits_zero_alloc(
    s: &Set<Str>,
    parts: &Vec<&str>,
    alpha_slice: &str,
    trimmed: &str,
) {
    let _budget = AllocBudget::new(0);
    assert!(s.contains_str(parts[0]) && s.contains_str(parts[1]) && s.contains_str(parts[2]));
    assert!(s.contains_str(alpha_slice) && s.contains_str(trimmed));
    assert!(s.contains_str("alpha") && s.contains_str("beta"));
    assert!(s.contains_str("") && s.contains_str(parts[4]));
    assert!(s.contains_str("café-λ") && s.contains_str(parts[5]));
    assert!(!s.contains_str(parts[3]) && !s.contains_str("omega") && !s.contains_str("café-μ"));
}

pub(crate) fn check_mt_set_contains_removed_zero_alloc(s: &Set<Str>, p1: &str) {
    let _budget = AllocBudget::new(0);
    assert!(!s.contains_str(p1) && !s.contains_str("beta"));
}

#[test]
fn retain_keeps_accepted_entries_findable_and_never_repeats_a_key() {
    rt::testing::check(|| {
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        m.insert(Str::lit("a"), 1);
        m.insert(Str::lit("b"), 2);
        m.insert(Str::lit("c"), 3);
        m.insert(Str::lit("d"), 4);
        m.insert(Str::lit("e"), 5);
        m.insert(Str::lit("f"), 6);
        m.insert(Str::lit("g"), 7);
        m.insert(Str::lit("h"), 8);
        rt::sure(
            m.retain(|k: &Str, &_v| -> Result<_, std::convert::Infallible> {
                Ok(k == "b" || k == "e" || k == "h")
            }),
        );
        assert_eq!(m.len(), 3);
        let ks: Vec<Str> = m.keys();
        assert!(ks.len() == 3 && ks[0] == "b" && ks[1] == "e" && ks[2] == "h");
        let vs: Vec<u64> = m.values();
        assert!(vs.len() == 3 && vs[0] == 2 && vs[1] == 5 && vs[2] == 8);
        assert!(
            m.contains(&Str::lit("b")) && m.contains(&Str::lit("e")) && m.contains(&Str::lit("h"))
        );
        assert!(
            !m.contains(&Str::lit("a"))
                && !m.contains(&Str::lit("d"))
                && !m.contains(&Str::lit("f"))
        );
        assert_eq!(m.get(&Str::lit("h")).unwrap_or(0), 8);
        m.insert(Str::lit("a"), 10);
        assert!(m.len() == 4 && m.get(&Str::lit("a")).unwrap_or(0) == 10);
        assert!(m.remove(&Str::lit("e")) == Some(5));
        assert!(m.get(&Str::lit("b")).unwrap_or(0) == 2 && m.get(&Str::lit("h")).unwrap_or(0) == 8);
        Ok(())
    });
}

#[test]
fn retain_keeps_every_accepted_entry_and_empties_the_map_when_it_accepts_none() {
    rt::testing::check(|| {
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        m.insert(Str::lit("a"), 1);
        m.insert(Str::lit("b"), 2);
        rt::sure(m.retain(|_k: &Str, &_v| -> Result<_, std::convert::Infallible> { Ok(true) }));
        assert!(
            m.len() == 2
                && m.get(&Str::lit("a")).unwrap_or(0) == 1
                && m.get(&Str::lit("b")).unwrap_or(0) == 2
        );
        rt::sure(m.retain(|_k: &Str, &_v| -> Result<_, std::convert::Infallible> { Ok(false) }));
        assert!(m.len() == 0 && !m.contains(&Str::lit("a")) && !m.contains(&Str::lit("b")));
        rt::sure(m.retain(|_k: &Str, &_v| -> Result<_, std::convert::Infallible> { Ok(true) }));
        assert_eq!(m.len(), 0);
        m.insert(Str::lit("a"), 3);
        assert!(m.len() == 1 && m.get(&Str::lit("a")).unwrap_or(0) == 3);
        Ok(())
    });
}

#[derive(Clone, Debug)]
pub struct OwnedMapKey {
    pub id: u64,
    pub tag: Str,
}

#[derive(Debug)]
pub struct OwnedMapVal {
    pub score: u64,
    pub note: Str,
}

impl PartialEq for OwnedMapKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.tag == other.tag
    }
}
impl Eq for OwnedMapKey {}

impl Hash for OwnedMapKey {
    fn hash(&self) -> u64 {
        Hash::hash(&self.id)
    }
}

#[test]
fn map_remove_shift_remove_retain_and_set_remove_shift_remove_run_in_place_with_zero_heap_allocations()
 {
    rt::testing::check(|| {
        let mut m: Map<OwnedMapKey, OwnedMapVal> = Map::<OwnedMapKey, OwnedMapVal>::new();
        for i in 1u64..6 {
            m.insert(
                OwnedMapKey {
                    id: i,
                    tag: rt::text(&[&"k", &i]),
                },
                OwnedMapVal {
                    score: i * 10,
                    note: rt::text(&[&"v", &i]),
                },
            );
        }
        let r2: Option<OwnedMapVal> = mt_remove_owned_zero_alloc(&mut m, 2, Str::lit("k2"));
        assert!(
            (match r2 {
                Some(value) => value.score == 20,
                None => false,
            })
        );
        assert!(
            m.len() == 4
                && !m.contains(&OwnedMapKey {
                    id: 2,
                    tag: Str::lit("k2")
                })
                && m.contains(&OwnedMapKey {
                    id: 5,
                    tag: Str::lit("k5")
                })
        );
        let r_miss: Option<OwnedMapVal> = m.remove(&OwnedMapKey {
            id: 99,
            tag: Str::lit("k99"),
        });
        assert!(r_miss.is_none());
        let sr3: Option<OwnedMapVal> = mt_shift_remove_owned_zero_alloc(&mut m, 3, Str::lit("k3"));
        assert!(
            (match sr3 {
                Some(value) => value.score == 30,
                None => false,
            })
        );
        assert_eq!(m.len(), 3);
        let ks: Vec<OwnedMapKey> = m.keys();
        assert!(ks[0].id == 1 && ks[1].id == 5 && ks[2].id == 4);
        rt::sure(m.retain(
            |k: &OwnedMapKey, v: &OwnedMapVal| -> Result<_, std::convert::Infallible> {
                Ok(k.id == 1 || v.score == 40)
            },
        ));
        assert!(
            m.len() == 2
                && m.contains(&OwnedMapKey {
                    id: 1,
                    tag: Str::lit("k1")
                })
                && m.contains(&OwnedMapKey {
                    id: 4,
                    tag: Str::lit("k4")
                })
        );
        let mut s: Set<OwnedMapKey> = Set::<OwnedMapKey>::new();
        assert!(s.insert(OwnedMapKey {
            id: 10,
            tag: Str::lit("s10")
        }));
        assert!(s.insert(OwnedMapKey {
            id: 20,
            tag: Str::lit("s20")
        }));
        assert!(s.insert(OwnedMapKey {
            id: 30,
            tag: Str::lit("s30")
        }));
        check_mt_set_remove_owned_zero_alloc(&mut s);
        assert!(
            s.len() == 1
                && s.contains(&OwnedMapKey {
                    id: 20,
                    tag: Str::lit("s20")
                })
        );
        Ok(())
    });
}

#[test]
fn map_get_view_borrows_str_u64_and_owned_struct_values_in_place_with_zero_heap_allocations() {
    rt::testing::check(|| {
        let mut ms: Map<Str, Str> = Map::<Str, Str>::new();
        ms.insert(Str::lit("a"), Str::lit("alpha"));
        ms.insert(Str::lit("b"), Str::lit("beta"));
        ms.insert(Str::lit("c"), Str::lit("gamma"));
        check_mt_get_view_str_zero_alloc(&ms);
        let mut mu: Map<Str, u64> = Map::<Str, u64>::new();
        mu.insert(Str::lit("ten"), 10);
        mu.insert(Str::lit("twenty"), 20);
        check_mt_get_view_u64_zero_alloc(&mu);
        let mut mo: Map<OwnedMapKey, OwnedMapVal> = Map::<OwnedMapKey, OwnedMapVal>::new();
        mo.insert(
            OwnedMapKey {
                id: 1,
                tag: Str::lit("k1"),
            },
            OwnedMapVal {
                score: 11,
                note: Str::lit("n1"),
            },
        );
        mo.insert(
            OwnedMapKey {
                id: 2,
                tag: Str::lit("k2"),
            },
            OwnedMapVal {
                score: 22,
                note: Str::lit("n2"),
            },
        );
        let k1 = OwnedMapKey {
            id: 1,
            tag: Str::lit("k1"),
        };
        let k2 = OwnedMapKey {
            id: 2,
            tag: Str::lit("k2"),
        };
        let km = OwnedMapKey {
            id: 9,
            tag: Str::lit("km"),
        };
        check_mt_get_view_owned_zero_alloc(&mo, &k1, &k2, &km);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub struct CollideKey {
    pub id: u64,
    pub bucket: u64,
}

impl PartialEq for CollideKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.bucket == other.bucket
    }
}
impl Eq for CollideKey {}

impl Hash for CollideKey {
    fn hash(&self) -> u64 {
        self.bucket
    }
}

#[test]
fn swisstable_handles_full_group_tombstones_tombstone_reuse_and_h2_collisions() {
    rt::testing::check(|| {
        let mut m: Map<CollideKey, u64> = Map::<CollideKey, u64>::new();
        for i in 0u64..25 {
            m.insert(CollideKey { id: i, bucket: 42 }, i * 10);
        }
        assert_eq!(m.len(), 25);
        for i in 0u64..10 {
            assert!(m.remove(&CollideKey { id: i, bucket: 42 }) == Some(i * 10));
        }
        assert_eq!(m.len(), 15);
        for i in 0u64..10 {
            assert!(!m.contains(&CollideKey { id: i, bucket: 42 }));
        }
        for i in 10u64..25 {
            assert_eq!(
                m.get(&CollideKey { id: i, bucket: 42 }).unwrap_or(9999),
                i * 10
            );
        }
        for i in 100u64..110 {
            m.insert(CollideKey { id: i, bucket: 42 }, i * 10);
        }
        assert_eq!(m.len(), 25);
        for i in 10u64..25 {
            assert_eq!(
                m.get(&CollideKey { id: i, bucket: 42 }).unwrap_or(9999),
                i * 10
            );
        }
        for i in 100u64..110 {
            assert_eq!(
                m.get(&CollideKey { id: i, bucket: 42 }).unwrap_or(9999),
                i * 10
            );
        }
        assert!(m.shift_remove(&CollideKey { id: 12, bucket: 42 }) == Some(120));
        assert!(m.len() == 24 && !m.contains(&CollideKey { id: 12, bucket: 42 }));
        let ks: Vec<CollideKey> = m.keys();
        for j in 0..ks.len() as u64 {
            assert_eq!(m.index_of(&ks[j as usize]).unwrap_or(9999), j);
        }
        Ok(())
    });
}

#[test]
fn swisstable_87_5_load_boundaries_and_single_probe_ensure_replace() {
    rt::testing::check(|| {
        let mut m: Map<u64, u64> = Map::<u64, u64>::new();
        for i in 0u64..60 {
            let idx: u64 = m.ensure(i * 13 + 1, i * 100);
            assert!(idx == i && m.len() == i + 1);
            assert!(m.index_of_opt(&(i * 13 + 1)) == Some(i));
        }
        check_mt_replace_ensure_60_zero_alloc(&mut m);
        let ks: Vec<u64> = m.keys();
        let vs: Vec<u64> = m.values();
        assert!(ks.len() == 60 && vs.len() == 60);
        for i in 0u64..60 {
            assert!(ks[i as usize] == i * 13 + 1 && vs[i as usize] == i * 100 + 1);
        }
        Ok(())
    });
}

#[test]
fn map_view_str_lookup_and_interning_get_str_contains_str_ensure_str_insert_str_view_do_zero_allocs_on_hit()
 {
    rt::testing::check(|| {
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        let src: Str = Str::lit("alpha,beta,gamma,delta,alpha,gamma,omega");
        let parts = rt::text::split_views(&src, Str::lit(","));
        let i0: u64 = m.ensure_str(parts[0], 10);
        let i1: u64 = m.ensure_str(parts[1], 20);
        let i2: u64 = m.ensure_str(parts[2], 30);
        let i3: u64 = m.ensure_str(parts[3], 40);
        assert!(i0 == 0 && i1 == 1 && i2 == 2 && i3 == 3 && m.len() == 4);
        check_mt_str_view_hits_zero_alloc(&mut m, &parts);
        let dyn_buf: Str = Str::lit("  omega_key  ");
        let trimmed = rt::text::trim_view(&dyn_buf);
        m.insert_str_view(trimmed, 77);
        assert!(m.len() == 5 && m.get(&Str::lit("omega_key")).unwrap_or(0) == 77);
        assert_eq!(m.get_str("omega_key").unwrap_or(0), 77);
        m.insert(Str::new(), 1);
        m.insert(Str::lit("café-λ"), 2);
        check_mt_str_view_utf8_zero_alloc(&mut m);
        assert!(m.remove(&Str::lit("beta")) == Some(25));
        assert!(!m.contains_str(parts[1]));
        assert_eq!(m.ensure_str(parts[1], 200), m.len() - 1);
        assert_eq!(m.get_str(parts[1]).unwrap_or(0), 200);
        Ok(())
    });
}

#[test]
fn set_view_str_lookup_contains_str_probes_slices_splits_literals_empty_and_unicode_with_zero_allocs()
 {
    rt::testing::check(|| {
        let mut s: Set<Str> = Set::<Str>::new();
        let src: Str = Str::lit("alpha,beta,gamma,omega,,café-λ");
        let parts = rt::text::split_views(&src, Str::lit(","));
        let alpha_slice = &src[..5];
        let trimmed_buf: Str = Str::lit("  gamma  ");
        let trimmed = rt::text::trim_view(&trimmed_buf);
        check_mt_set_contains_empty_zero_alloc(&s, parts[0], alpha_slice);
        assert!(s.insert(Str::lit("alpha")));
        assert!(s.insert(Str::lit("beta")));
        assert!(s.insert(Str::lit("gamma")));
        assert!(s.insert(Str::new()));
        assert!(s.insert(Str::lit("café-λ")));
        check_mt_set_contains_hits_zero_alloc(&s, &parts, alpha_slice, trimmed);
        assert!(s.remove(&Str::lit("beta")));
        check_mt_set_contains_removed_zero_alloc(&s, parts[1]);
        Ok(())
    });
}

#[test]
fn set_insert_str_view_inserts_slices_and_empty_strings_with_zero_allocs_on_hit() {
    rt::testing::check(|| {
        let mut s: Set<Str> = Set::<Str>::new();
        let src: Str = Str::lit("x,alpha,eight_88,a_long_heap_allocated_view_key_0123456789");
        let empty_slice = &src[..0];
        let short_slice = &src[..1];
        let mid_slice = &src[2..7];
        let word_slice = &src[8..16];
        let long_slice = &src[17..58];
        let packed: Str = Str::lit("prefix:gamma:suffix");
        assert!(s.insert_str_view(empty_slice));
        assert!(s.insert_str_view(short_slice));
        assert!(s.insert_str_view(mid_slice));
        assert!(s.insert_str_view(word_slice));
        assert!(s.insert_str_view(long_slice));
        assert!(s.insert_str_view(&packed[7..12]));
        assert_eq!(s.len(), 6);
        check_mt_set_insert_hits_zero_alloc(
            &mut s,
            empty_slice,
            short_slice,
            mid_slice,
            word_slice,
            long_slice,
            &packed,
        );
        assert_eq!(s.len(), 6);
        assert!(s.contains_str("") && s.contains_str("x") && s.contains_str("alpha"));
        assert!(
            s.contains_str("eight_88") && s.contains_str(long_slice) && s.contains_str("gamma")
        );
        assert!(s.remove(&Str::lit("alpha")) && s.len() == 5);
        assert!(s.insert_str_view(mid_slice) && !s.insert_str_view(mid_slice) && s.len() == 6);
        Ok(())
    });
}

#[test]
fn set_insert_str_view_grows_across_rehash_with_zero_allocs_on_hit() {
    rt::testing::check(|| {
        let mut s: Set<Str> = Set::<Str>::new();
        let mut keys: Vec<Str> = Vec::new();
        for i in 0..200u64 {
            let k: Str = overflow_key("long_set_rehash_key_prefix_", i);
            assert!(s.insert_str_view(&k));
            keys.push(k);
        }
        assert!(s.len() == 200 && s.capacity() >= 256);
        let kv = &keys[..];
        check_mt_set_insert_200_hits_zero_alloc(&mut s, kv);
        assert_eq!(s.len(), 200);
        for i in 0..200u64 {
            if i % 2 == 0 {
                assert!(s.remove(&kv[i as usize]));
            }
        }
        assert_eq!(s.len(), 100);
        for i in 0..200u64 {
            assert!(s.insert_str_view(&kv[i as usize]) == (i % 2 == 0));
        }
        assert_eq!(s.len(), 200);
        Ok(())
    });
}

pub(crate) fn probe_bytes_heap_free(
    m: &Map<Str, u64>,
    ms: &Map<Str, Str>,
    s: &Set<Str>,
    key: &[u8],
) -> (bool, Option<u64>, bool, bool) {
    let _budget = AllocBudget::new(0);
    let mc: bool = m.contains_bytes(key);
    let ml: Option<u64> = m.lookup_bytes(key);
    let msc: bool = ms.contains_bytes(key);
    let sc: bool = s.contains_bytes(key);
    (mc, ml, msc, sc)
}

pub(crate) fn lookup_bytes_str_miss_heap_free(ms: &Map<Str, Str>, key: &[u8]) -> bool {
    let _budget = AllocBudget::new(0);
    matches!(ms.lookup_bytes(key), None)
}

#[test]
fn map_and_set_borrowed_byte_lookup_contains_bytes_lookup_bytes_probes_slices_utf_8_invalid_utf_8_and_removals_with_zero_al()
 {
    rt::testing::check(|| {
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        let mut ms: Map<Str, Str> = Map::<Str, Str>::new();
        let mut s: Set<Str> = Set::<Str>::new();
        // Backed by an owned Bytes buffer so probes exercise non-str [u8] views and non-zero sub-slices.
        let mut wire: Bytes = Bytes::new();
        rt::push_bytes(
            &mut wire,
            "  alpha,beta,gamma,omega,,café-λ,日本語-🦀  ".as_bytes(),
        );
        let wv = &wire[..];
        let b_alpha = &wv[2..7];
        let b_beta = &wv[8..12];
        let b_gamma = &wv[13..18];
        let b_omega = &wv[19..24];
        let b_empty = &wv[25..25];
        let b_utf8 = "café-λ".as_bytes();
        let b_utf8_sub = &wv[26..26 + b_utf8.len()];
        let b_cjk = "日本語-🦀".as_bytes();
        let b_cjk_sub = &wv[26 + b_utf8.len() + 1..26 + b_utf8.len() + 1 + b_cjk.len()];
        // Split inside multi-byte 'é' (0xC3 0xA9): invalid UTF-8 sub-slice of a valid buffer.
        let b_cut_utf8 = &b_utf8_sub[..4];
        let bad_ff: Vec<u8> = vec![0xFF];
        let bad_cont: Vec<u8> = vec![0x80];
        let bad_pair: Vec<u8> = vec![0xC3, 0x28];
        let bad_4: Vec<u8> = vec![0xFE, 0xFF, 0xFF, 0xFF];
        let bad_8: Vec<u8> = vec![0x61, 0x62, 0x63, 0xFF, 0x64, 0x65, 0x66, 0x67];
        let bad_16: Vec<u8> = vec![
            0xFF, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6C, 0x6D,
            0x6E, 0x80,
        ];
        let nul_mid: Vec<u8> = vec![0x61, 0x00, 0x62];
        let mut bad_long: Vec<u8> = Vec::with_capacity(40);
        for i in 0u64..40 {
            bad_long.push(if i == 19 { 0xFF } else { 0x61 + (i % 26) as u8 });
        }
        // Empty containers: hit nothing, zero allocs.
        assert!(probe_bytes_heap_free(&m, &ms, &s, b_empty) == (false, None, false, false));
        assert!(probe_bytes_heap_free(&m, &ms, &s, b_alpha) == (false, None, false, false));
        assert!(probe_bytes_heap_free(&m, &ms, &s, &bad_ff) == (false, None, false, false));
        assert!(lookup_bytes_str_miss_heap_free(&ms, b_alpha));
        let heap_val: Str = Str::lit("heap_allocated_value_exceeding_inline_cap_23");
        assert!(heap_val.len() > 23);
        m.insert(Str::lit("alpha"), 10);
        ms.insert(Str::lit("alpha"), heap_val.clone());
        assert!(s.insert(Str::lit("alpha")));
        m.insert(Str::lit("beta"), 20);
        ms.insert(Str::lit("beta"), heap_val.clone());
        assert!(s.insert(Str::lit("beta")));
        m.insert(Str::lit("gamma"), 30);
        ms.insert(Str::lit("gamma"), heap_val.clone());
        assert!(s.insert(Str::lit("gamma")));
        m.insert(Str::new(), 1);
        ms.insert(Str::new(), heap_val.clone());
        assert!(s.insert(Str::new()));
        m.insert(Str::lit("café-λ"), 2);
        ms.insert(Str::lit("café-λ"), heap_val.clone());
        assert!(s.insert(Str::lit("café-λ")));
        m.insert(Str::lit("日本語-🦀"), 3);
        ms.insert(Str::lit("日本語-🦀"), heap_val.clone());
        assert!(s.insert(Str::lit("日本語-🦀")));
        m.insert(Str::lit("a"), 4);
        ms.insert(Str::lit("a"), heap_val.clone());
        assert!(s.insert(Str::lit("a")));
        assert!(probe_bytes_heap_free(&m, &ms, &s, b_alpha) == (true, Some(10), true, true));
        assert!(probe_bytes_heap_free(&m, &ms, &s, b_beta) == (true, Some(20), true, true));
        assert!(probe_bytes_heap_free(&m, &ms, &s, b_gamma) == (true, Some(30), true, true));
        assert!(probe_bytes_heap_free(&m, &ms, &s, b_empty) == (true, Some(1), true, true));
        assert!(probe_bytes_heap_free(&m, &ms, &s, b_utf8_sub) == (true, Some(2), true, true));
        assert!(probe_bytes_heap_free(&m, &ms, &s, b_cjk_sub) == (true, Some(3), true, true));
        assert!(probe_bytes_heap_free(&m, &ms, &s, b_omega) == (false, None, false, false));
        assert!(
            probe_bytes_heap_free(&m, &ms, &s, "café-μ".as_bytes()) == (false, None, false, false)
        );
        assert!(probe_bytes_heap_free(&m, &ms, &s, b_cut_utf8) == (false, None, false, false));
        assert!(probe_bytes_heap_free(&m, &ms, &s, &bad_ff) == (false, None, false, false));
        assert!(probe_bytes_heap_free(&m, &ms, &s, &bad_cont) == (false, None, false, false));
        assert!(probe_bytes_heap_free(&m, &ms, &s, &bad_pair) == (false, None, false, false));
        assert!(probe_bytes_heap_free(&m, &ms, &s, &bad_4) == (false, None, false, false));
        assert!(probe_bytes_heap_free(&m, &ms, &s, &bad_8) == (false, None, false, false));
        assert!(probe_bytes_heap_free(&m, &ms, &s, &bad_16) == (false, None, false, false));
        assert!(probe_bytes_heap_free(&m, &ms, &s, &bad_long) == (false, None, false, false));
        assert!(probe_bytes_heap_free(&m, &ms, &s, &nul_mid) == (false, None, false, false));
        assert!(lookup_bytes_str_miss_heap_free(&ms, b_omega));
        assert!(lookup_bytes_str_miss_heap_free(&ms, &bad_ff));
        assert!(ms.lookup_bytes(b_utf8_sub) == Some(heap_val.clone()));
        assert!(ms.lookup_bytes(b_cjk_sub) == Some(heap_val));
        // Post-remove (tombstone): removed key misses with zero allocs; others stay findable.
        assert!(m.remove(&Str::lit("beta")) == Some(20));
        assert!(ms.remove(&Str::lit("beta")).is_some());
        assert!(s.remove(&Str::lit("beta")));
        assert!(probe_bytes_heap_free(&m, &ms, &s, b_beta) == (false, None, false, false));
        assert!(probe_bytes_heap_free(&m, &ms, &s, b_alpha) == (true, Some(10), true, true));
        assert!(probe_bytes_heap_free(&m, &ms, &s, b_cjk_sub) == (true, Some(3), true, true));
        // Every length 0..65 (including >23B heap-allocated str keys and >32B std.bytes.eq path)
        // and single-byte flips agree with str hashing and stay heap-free.
        let corpus: Str =
            Str::lit("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_-!");
        assert_eq!(corpus.len() as u64, 65);
        let mut corpus_bytes: Bytes = Bytes::new();
        rt::push_bytes(&mut corpus_bytes, corpus.as_bytes());
        let cv = &corpus_bytes[..];
        let mut lm: Map<Str, u64> = Map::<Str, u64>::new();
        let mut lms: Map<Str, Str> = Map::<Str, Str>::new();
        let mut ls: Set<Str> = Set::<Str>::new();
        for len in 0u64..66 {
            let k: Str = Str::from(&corpus[..len as usize]);
            lm.insert(k.clone(), len * 7 + 3);
            lms.insert(k.clone(), k.clone());
            assert!(ls.insert(k));
        }
        for len in 0u64..66 {
            let sub = &cv[..len as usize];
            assert!(
                probe_bytes_heap_free(&lm, &lms, &ls, sub) == (true, Some(len * 7 + 3), true, true)
            );
        }
        let mut scratch: Vec<u8> = Vec::with_capacity(65);
        for len in 1u64..40 {
            scratch.clear();
            for j in 0..len {
                scratch.push(cv[j as usize]);
            }
            let sv = &scratch[..];
            assert!(lm.contains_bytes(sv) && ls.contains_bytes(sv));
            for pos in 0..len {
                let orig: u8 = scratch[pos as usize];
                set_at(&mut scratch, pos, orig ^ 1)?;
                let fv = &scratch[..];
                check_mt_bytes_flip_miss_zero_alloc(&lm, &ls, fv);
                set_at(&mut scratch, pos, orig)?;
            }
        }
        // Tombstones across a grown table (66 entries -> 128 slots): evens hit, odds miss, zero allocs.
        for len in 0u64..66 {
            if len % 2 == 1 {
                assert!(lm.remove(&Str::from(&corpus[..len as usize])) == Some(len * 7 + 3));
                assert!(lms.remove(&Str::from(&corpus[..len as usize])).is_some());
                assert!(ls.remove(&Str::from(&corpus[..len as usize])));
            }
        }
        for len in 0u64..66 {
            let sub = &cv[..len as usize];
            if len % 2 == 0 {
                assert!(
                    probe_bytes_heap_free(&lm, &lms, &ls, sub)
                        == (true, Some(len * 7 + 3), true, true)
                );
            } else {
                assert!(probe_bytes_heap_free(&lm, &lms, &ls, sub) == (false, None, false, false));
            }
        }
        // Embedded NUL byte inside a valid str matches identical bytes and misses truncated prefix.
        let mut nul_str: Str = Str::new();
        text::push_byte(&mut nul_str, 0x61);
        text::push_byte(&mut nul_str, 0x00);
        text::push_byte(&mut nul_str, 0x62);
        m.insert(nul_str, 99);
        assert!(s.insert(m.keys_view()[(m.len() - 1) as usize].clone()));
        check_mt_bytes_nul_zero_alloc(&m, &s, &nul_mid);
        Ok(())
    });
}

#[test]
fn map_grows_through_every_reindex_with_each_key_still_findable() {
    rt::testing::check(|| {
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        for i in 0u64..300 {
            let mut k: Str = Str::lit("entry_");
            rt::Piece::put(&i, &mut k);
            m.insert(k, i);
        }
        assert_eq!(m.len(), 300);
        for i in 0u64..300 {
            let mut k: Str = Str::lit("entry_");
            rt::Piece::put(&i, &mut k);
            assert_eq!(m.get(&k).unwrap_or(9999), i);
        }
        let mut kept: u64 = 0;
        rt::sure(
            m.retain(|_k: &Str, &v| -> Result<_, std::convert::Infallible> { Ok(v % 3 == 0) }),
        );
        for i in 0u64..300 {
            let mut k: Str = Str::lit("entry_");
            rt::Piece::put(&i, &mut k);
            if i % 3 == 0 {
                assert_eq!(m.get(&k).unwrap_or(9999), i);
                kept = kept + 1;
            } else {
                assert!(!m.contains(&k));
            }
        }
        assert!(kept == 100 && m.len() == 100);
        Ok(())
    });
}

#[test]
fn str_hashing_reads_every_word_so_equal_bytes_agree_and_a_flipped_byte_anywhere_differs() {
    rt::testing::check(|| {
        let a: Str = Str::lit("abcdefghmid0000012345678");
        let b: Str = Str::lit("abcdefghmid9999912345678");
        let a_again: Str = a.clone();
        assert!(a.len() == 24 && b.len() == 24);
        assert!(a == a_again && a == a_again);
        assert_eq!(Hash::hash(&a), Hash::hash(&a_again));
        assert!(a != b && Hash::hash(&a) != Hash::hash(&b));
        let short_same: Str = Str::lit("abc");
        assert_eq!(Hash::hash(&short_same), Hash::hash("abc"));
        assert!(Hash::hash("") != Hash::hash("a"));
        assert!(Hash::hash("ab") != Hash::hash("ba"));
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        m.insert(a.clone(), 1);
        m.insert(b.clone(), 2);
        m.insert(Str::lit("abc"), 3);
        m.insert(Str::new(), 4);
        assert!(m.get(&a).unwrap_or(0) == 1 && m.get(&b).unwrap_or(0) == 2);
        assert!(
            m.get(&Str::lit("abc")).unwrap_or(0) == 3 && m.get(&Str::lit("")).unwrap_or(0) == 4
        );
        assert_eq!(m.len(), 4);
        Ok(())
    });
}

/// Two 32-byte keys differing only at byte 10: the old fold read the head (0..8), a middle word at
/// 12..20 and the tail (24..32), so byte 10 was invisible and this pair collided on every probe.
#[test]
fn a_32_byte_key_differing_only_at_byte_10_hashes_distinctly() {
    rt::testing::check(|| {
        let a: Str = Str::lit("0123456789abcdefghijklmnopqrstuv");
        let b: Str = Str::lit("0123456789Xbcdefghijklmnopqrstuv");
        assert!(a.len() == 32 && b.len() == 32);
        assert!(a != b && Hash::hash(&a) != Hash::hash(&b));
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        m.insert(a.clone(), 1);
        m.insert(b.clone(), 2);
        assert!(m.len() == 2 && m.get(&a).unwrap_or(0) == 1 && m.get(&b).unwrap_or(0) == 2);
        Ok(())
    });
}

/// `Hash for str` and `Eq for str` carry no `@budget` of their own, because a budget costs every
/// call a thread-local save and restore and keeps them from being copied into a `Map`'s unit.
/// This helper holds them to zero heap allocations instead: an allocation in either traps.
pub(crate) fn str_hash_eq_heap_free(a: &str, b: &str) -> u64 {
    let _budget = AllocBudget::new(0);
    let h: u64 = Hash::hash(a) ^ Hash::hash(b).wrapping_mul(31);
    if a == b { h } else { h.wrapping_add(1) }
}

#[test]
fn str_hash_and_eq_stay_heap_free_at_every_length_a_probe_meets() {
    rt::testing::check(|| {
        let lit: Str = Str::lit("0123456789abcdefghijklmnopqrstuvwxyz01234");
        assert_eq!(lit.len() as u64, 41);
        let mut n: u64 = 0;
        for len in 0u64..41 {
            let k: Str = Str::from(&lit[..len as usize]);
            let again: Str = k.clone();
            let other: Str = Str::from(&(&lit[1..41])[..len as usize]);
            let same: u64 = str_hash_eq_heap_free(&k, &again);
            let diff: u64 = str_hash_eq_heap_free(&k, &other);
            assert!(k == again && (len == 0 || !(k == other)));
            if len > 0 {
                assert!(same != diff);
            }
            n = n + 1;
        }
        assert_eq!(n, 41);
        Ok(())
    });
}

/// Cloning a short owned `str` (`len <= 23`) returns inline SSO words untouched; for borrowed or
/// heap-backed strings, `str_clone_val` returns zero words when empty and packs 1..=23 bytes via
/// `str_small_words` using exact-length reads (never past `len`). Each length across the word
/// boundary must keep only its own bytes after `k` mutates.
#[test]
fn copying_a_short_owned_str_keeps_exactly_its_bytes_at_every_length_below_the_word() {
    rt::testing::check(|| {
        let lit: Str = Str::lit("abcdefghij");
        for len in 0u64..10 {
            let mut k: Str = Str::new();
            k.push_str(&lit[..len as usize]);
            let c: Str = k.clone();
            assert!(c.len() as u64 == len && c == k && c == *&lit[..len as usize]);
            k.push_str("!");
            assert!(c.len() as u64 == len && c == *&lit[..len as usize]);
        }
        Ok(())
    });
}

/// A probe takes its slot from the first group holding a free byte, but its control word must come
/// from that same group: a key that passes a group of only `DELETED` bytes and stops at the next
/// group's empty byte takes the tombstone, and pairing that slot with the second group's word makes
/// `place_vacant` overwrite the other 7 control bytes of the first group, so every key stored
/// there stops being found.
///
/// 1792 entries is 7/8 of 2048, the highest load a rebuild allows, so about a third of the groups
/// are full; removing every second key leaves those groups holding only tombstones and no empty
/// byte, which is the shape a following insert has to cross.
#[test]
fn probe_across_a_fully_tombstoned_group_keeps_the_keys_beside_it_findable() {
    rt::testing::check(|| {
        let mut m: Map<u64, u64> = Map::<u64, u64>::new();
        for i in 0u64..1792 {
            m.insert(i, i * 3 + 1);
        }
        for i in 0u64..1792 {
            if i % 2 == 0 {
                assert!(m.remove(&i) == Some(i * 3 + 1));
            }
        }
        assert_eq!(m.len(), 896);
        for i in 1792u64..2092 {
            m.insert(i, i * 5 + 7);
        }
        assert_eq!(m.len(), 1196);
        for i in 0u64..1792 {
            if i % 2 == 1 {
                assert_eq!(m.get(&i).unwrap_or(9999), i * 3 + 1);
            }
        }
        for i in 1792u64..2092 {
            assert_eq!(m.get(&i).unwrap_or(9999), i * 5 + 7);
        }
        Ok(())
    });
}

#[test]
fn str_probe_across_a_fully_tombstoned_group_keeps_the_keys_beside_it_findable() {
    rt::testing::check(|| {
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        for i in 0u64..1792 {
            let mut k: Str = Str::lit("key_");
            rt::Piece::put(&i, &mut k);
            m.insert(k, i * 3 + 1);
        }
        for i in 0u64..1792 {
            if i % 2 == 0 {
                let mut k: Str = Str::lit("key_");
                rt::Piece::put(&i, &mut k);
                assert!(m.remove(&k) == Some(i * 3 + 1));
            }
        }
        assert_eq!(m.len(), 896);
        for i in 1792u64..2092 {
            let mut k: Str = Str::lit("key_");
            rt::Piece::put(&i, &mut k);
            m.insert(k, i * 5 + 7);
        }
        assert_eq!(m.len(), 1196);
        for i in 0u64..1792 {
            if i % 2 == 1 {
                let mut k: Str = Str::lit("key_");
                rt::Piece::put(&i, &mut k);
                assert_eq!(m.get(&k).unwrap_or(9999), i * 3 + 1);
            }
        }
        for i in 1792u64..2092 {
            let mut k: Str = Str::lit("key_");
            rt::Piece::put(&i, &mut k);
            assert_eq!(m.get(&k).unwrap_or(9999), i * 5 + 7);
        }
        Ok(())
    });
}

/// Every 1- to 3-byte key over six letters: the branchless first, middle and last byte read must
/// keep each one apart, and the map grows through 8, 32, 128 and 512 slots on the way.
#[test]
fn short_str_keys_hash_apart_and_stay_findable_across_every_growth_step() {
    rt::testing::check(|| {
        let abc: Str = Str::lit("abcdef");
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        let mut n: u64 = 0;
        for a in 0u64..6 {
            m.insert(Str::from(&abc[a as usize..(a + 1) as usize]), n);
            n = n + 1;
            for b in 0u64..6 {
                let mut two: Str = Str::from(&abc[a as usize..(a + 1) as usize]);
                two.push_str(&abc[b as usize..(b + 1) as usize]);
                m.insert(two.clone(), n);
                n = n + 1;
                for c in 0u64..6 {
                    let mut three: Str = two.clone();
                    three.push_str(&abc[c as usize..(c + 1) as usize]);
                    m.insert(three, n);
                    n = n + 1;
                }
            }
        }
        assert!(n == 258 && m.len() == 258);
        assert!(Hash::hash("aba") != Hash::hash("aab") && Hash::hash("ab") != Hash::hash("abb"));
        assert!(
            m.get(&Str::lit("a")).unwrap_or(999) == 0
                && m.get(&Str::lit("ab")).unwrap_or(999) == 8
                && m.get(&Str::lit("fff")).unwrap_or(999) == 257
        );
        assert!(
            !m.contains(&Str::lit(""))
                && !m.contains(&Str::lit("abcd"))
                && !m.contains(&Str::lit("g"))
        );
        Ok(())
    });
}

/// `str_clone_val` takes a 24- to 56-byte copy's block inline and `str_free_val` lists it
/// inline: such a copy charges exactly one heap allocation, while a copy of 23 bytes or fewer stays
/// inline in the value's own words and charges none. Every copy keeps exactly its bytes, and a free
/// list pushed past its depth hands the rest back without losing a block.
#[test]
fn short_owned_str_copies_charge_one_allocation_each_and_free_back_cleanly() {
    rt::testing::check(|| {
        let lit: Str = Str::lit("0123456789abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMN");
        for len in 1u64..61 {
            let mut k: Str = Str::new();
            k.push_str(&lit[..len as usize]);
            let start: u64 = heap_allocs();
            let c: Str = k.clone();
            assert_eq!(heap_allocs(), if len <= 23 { start } else { start + 1 });
            k.push_str("!");
            assert!(c.len() as u64 == len && c == *&lit[..len as usize]);
        }
        let mut k: Str = Str::new();
        k.push_str("key_0123456789_abcdefghij");
        let mut held: Vec<Str> = vec![k.clone()];
        for i in 1u64..600 {
            let c: Str = held[(i - 1) as usize].clone();
            held.push(c);
        }
        held = Vec::new();
        held.push(k.clone());
        for i in 1u64..600 {
            let c: Str = held[(i - 1) as usize].clone();
            held.push(c);
        }
        assert!(held.len() == 600 && held[0] == k && held[599] == k);
        Ok(())
    });
}

#[test]
fn keys_view_and_values_view_borrow_the_entries_in_order_and_put_keeps_an_entry_s_index() {
    rt::testing::check(|| {
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        assert_eq!(m.put(Str::lit("a"), 1), 0);
        assert_eq!(m.put(Str::lit("b"), 2), 1);
        assert_eq!(m.put(Str::lit("a"), 3), 0);
        assert_eq!(m.len(), 2);
        let ks = m.keys_view();
        let vs = m.values_view();
        assert!(ks.len() == 2 && ks[0] == "a" && ks[1] == "b");
        assert!(vs.len() == 2 && vs[0] == 3 && vs[1] == 2);
        let owned: Vec<Str> = m.keys();
        assert!(owned.len() == 2 && owned[1] == "b");
        Ok(())
    });
}

#[test]
fn push_at_pop_at_and_with_value_mut_change_one_entry_where_it_stands() {
    rt::testing::check(|| {
        let mut m: Map<u64, Vec<u64>> = Map::<u64, Vec<u64>>::new();
        let i: u64 = m.ensure(7, vec![1, 2]);
        assert_eq!(m.values_view()[i as usize].len() as u64, 2);
        m.push_at(i, 3);
        assert_eq!(m.values_view()[i as usize].len() as u64, 3);
        assert_eq!(m.pop_at(i)?, 3);
        assert_eq!(m.pop_at(i)?, 2);
        assert_eq!(m.values_view()[i as usize].len() as u64, 1);
        let mut e: Map<u64, Vec<u64>> = Map::<u64, Vec<u64>>::new();
        let j: u64 = e.ensure(1, Vec::new());
        let got: Option<u64> = match 'try_60: {
            Ok(Some(match e.pop_at(j) {
                Ok(v) => v,
                Err(e) => break 'try_60 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(NotFound {}) => None,
        };
        assert!(got == None);
        let mut n: Map<u64, u64> = Map::<u64, u64>::new();
        let k: u64 = n.ensure(1, 10);
        n.with_value_mut(k, |v| {
            *v = *v + 5;
        });
        assert_eq!(n.get(&1).unwrap_or(0), 15);
        Ok(())
    });
}

/// The first `n` bytes of `base`, with byte `flip` replaced by `!` when it is below `n`.
pub fn key_of(base: &str, n: u64, flip: u64) -> Str {
    let mut k: Str = Str::new();
    if flip < n {
        k.push_str(&base[..flip as usize]);
        k.push_str("!");
        k.push_str(&base[(flip + 1) as usize..n as usize]);
    } else {
        k.push_str(&base[..n as usize]);
    }
    k
}

/// `Eq for str` reads 4 to 16 bytes as two overlapping words a side, so a byte flipped anywhere
/// in a key of any length, or a length one off, must still tell two keys apart, and a `Map` must
/// find each key by an equal copy and by no near miss.
#[test]
fn str_eq_and_a_str_keyed_map_tell_apart_every_flipped_byte_and_length_up_to_40() {
    rt::testing::check(|| {
        let base: Str = Str::lit("abcdefghijklmnopqrstuvwxyz0123456789ABCDE");
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        for n in 0u64..41 {
            let a: Str = key_of(&base, n, 99);
            assert!(a == key_of(&base, n, 99));
            assert!(!(a == key_of(&base, n + 1, 99)));
            for i in 0..n {
                assert!(!(a == key_of(&base, n, i)));
            }
            m.insert(a, n);
        }
        for n in 0u64..41 {
            assert_eq!(m.get(&key_of(&base, n, 99)).unwrap_or(99), n);
            for i in 0..n {
                assert!(matches!(m.lookup(&key_of(&base, n, i)), None));
            }
        }
        Ok(())
    });
}

/// `with_capacity` sizes the table and the three entry rows for `n` entries at 87.5% load in one
/// allocation, so the `n` inserts that follow neither rebuild the table nor grow a row, and the
/// entry past `n` still lands (the table rebuilds once there).
#[test]
fn with_capacity_sizes_the_table_for_its_n_inserts_and_keeps_every_key_findable() {
    rt::testing::check(|| {
        let mut m: Map<u64, u64> = Map::<u64, u64>::with_capacity(100);
        assert!(m.len() == 0 && m.capacity() >= 100);
        for i in 0u64..100 {
            m.insert(i, i * 2);
        }
        assert!(m.len() == 100 && m.capacity() >= 100);
        for i in 0u64..100 {
            assert_eq!(m.get(&i).unwrap_or(0), i * 2);
        }
        assert!(!m.contains(&100));
        m.insert(100, 999);
        assert!(m.len() == 101 && m.get(&100).unwrap_or(0) == 999);
        assert!(m.remove(&50) == Some(100));
        assert!(m.len() == 100 && !m.contains(&50) && m.get(&99).unwrap_or(0) == 198);
        assert!(m.remove(&99) == Some(198));
        assert!(m.len() == 99 && m.get(&0).unwrap_or(0) == 0);
        Ok(())
    });
}

/// `reserve` keeps a table that is already wide enough, so the entries before it stay findable
/// and the entries it makes room for insert without a rebuild: a str-keyed map exercises the
/// same rows through a key that owns its bytes.
#[test]
fn reserve_after_inserting_keeps_every_entry_and_one_on_an_empty_map_sizes_it() {
    rt::testing::check(|| {
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        m.insert(Str::lit("a"), 1);
        m.insert(Str::lit("b"), 2);
        let wide: u64 = m.capacity();
        m.reserve(1000);
        assert!(m.capacity() > wide && m.len() == 2);
        assert!(m.get(&Str::lit("a")).unwrap_or(0) == 1 && m.get(&Str::lit("b")).unwrap_or(0) == 2);
        for i in 0u64..1000 {
            let mut k: Str = Str::lit("k");
            rt::Piece::put(&i, &mut k);
            m.insert(k, i);
        }
        assert!(m.len() == 1002 && m.get(&Str::lit("a")).unwrap_or(0) == 1);
        assert!(
            m.contains(&Str::lit("b"))
                && m.contains(&Str::lit("k999"))
                && !m.contains(&Str::lit("k1000"))
        );
        m.reserve(0);
        assert_eq!(m.len(), 1002);
        let mut fresh: Map<u64, u64> = Map::<u64, u64>::with_capacity(0);
        assert!(fresh.len() == 0 && fresh.capacity() == 0);
        fresh.reserve(0);
        assert_eq!(fresh.capacity(), 0);
        Ok(())
    });
}

/// `reserve`'s contract on a table that has been churned: the room it makes is what the inserts
/// that follow use, so the table neither grows nor rebuilds under them, every entry stays findable,
/// and a later `reserve(0)` changes nothing. A table whose slots are tombstones counts as full, so
/// this covers the branch where the table is already wide enough but has no empty slot left.
#[test]
fn reserve_s_room_survives_the_entries_it_was_made_for_after_churn() {
    rt::testing::check(|| {
        let mut m: Map<u64, u64> = Map::<u64, u64>::with_capacity(0);
        for round in 0..3u64 {
            for i in 0..200u64 {
                m.insert(round * 1000 + i, i);
            }
            for i in 0..200u64 {
                let gone: Option<u64> = m.remove(&(round * 1000 + i));
                assert!(gone != None);
            }
        }
        assert_eq!(m.len(), 0);
        m.reserve(200);
        let sized: u64 = m.capacity();
        assert!(sized >= 200);
        for i in 0..200u64 {
            m.insert(i, i * 2);
        }
        assert!(m.len() == 200 && m.capacity() == sized);
        for i in 0..200u64 {
            assert_eq!(m.get(&i).unwrap_or(0), i * 2);
        }
        m.reserve(0);
        assert!(m.len() == 200 && m.capacity() == sized);
        Ok(())
    });
}

pub(crate) fn mt_sweep_str_key(i: u64) -> Str {
    match i {
        0 => Str::lit("mapkey00"),
        1 => Str::lit("mapkey02"),
        2 => Str::lit("mapkey04"),
        3 => Str::lit("mapkey05"),
        4 => Str::lit("mapkey07"),
        5 => Str::lit("mapkey08"),
        6 => Str::lit("mapkey10"),
        7 => Str::lit("mapkey11"),
        8 => Str::lit("mapkey12"),
        9 => Str::lit("mapkey13"),
        10 => Str::lit("mapkey19"),
        11 => Str::lit("mapkey21"),
        12 => Str::lit("mapkey23"),
        13 => Str::lit("mapkey26"),
        14 => Str::lit("mapkey28"),
        15 => Str::lit("mapkey29"),
        _ => Str::lit("mapkey31"),
    }
}

pub(crate) fn mt_sweep_str_val(i: u64) -> Str {
    let mut v: Str = Str::lit("val_");
    rt::Piece::put(&i, &mut v);
    v
}

pub(crate) fn mt_sweep_u64_churn_zero_alloc(m: &mut Map<u64, u64>, k: u64, want: u64) {
    let _budget = AllocBudget::new(0);
    assert!(m.remove(&k) == Some(want));
    assert!(!m.contains(&k) && matches!(m.lookup(&k), None));
    m.insert(k, want);
}

pub(crate) fn mt_shrunk_refill_zero_alloc(m: &mut Map<u64, u64>) {
    let _budget = AllocBudget::new(0);
    for j in 300..310u64 {
        m.insert(j << 34u64, j * 7 + 5);
    }
    assert!(m.capacity() == 32 && m.len() == 23 && m.growth_left == 1);
}

pub(crate) fn mt_sweep_reserve_same_size_zero_alloc(m: &mut Map<u64, u64>, additional: u64) {
    let _budget = AllocBudget::new(0);
    m.reserve(additional);
    assert!(m.capacity() == 32 && m.growth_left == 14);
}

pub(crate) fn mt_insert_six_zero_alloc(m: &mut Map<u64, u64>) {
    let _budget = AllocBudget::new(0);
    for j in 400..406u64 {
        m.insert(j << 34u64, j * 3 + 1);
    }
    assert!(m.capacity() == 32 && m.len() == 16 && m.growth_left == 8);
}

/// A same-size tombstone sweep reuses `ctrl` and `idx` in place: keys chosen to share home group 0
/// of a 32-slot table fill it and spill, so delete/reinsert churn forces repeated 32->32 reindex
/// sweeps while every survivor stays exact and every removed key stays absent. Emptying, growing
/// past 75% load, and shrinking through another sweep stay exact for integer and owned-str keys.
#[test]
fn map_same_size_tombstone_sweeps_reuse_ctrl_and_idx_and_keep_u64_and_str_entries_exact() {
    rt::testing::check(|| {
        // swar_mix(i << 34) & 2 == 0, so all 17 keys home in group 0 of a 32-slot table.
        let mut m: Map<u64, u64> = Map::<u64, u64>::with_capacity(17);
        assert_eq!(m.capacity(), 32);
        for i in 0..17u64 {
            m.insert(i << 34u64, i * 10 + 1);
        }
        assert_eq!(m.len(), 17);
        // Warm one sweep so `reindex` grows the entry rows to `map_max_load(32) + 1` (25) — under the
        // 1.5x + 8 buffer classes, `with_capacity(17)` allocates 24-element rows — then assert every
        // subsequent `32 -> 32` sweep reuses `ctrl` and `idx` in place with zero heap allocations.
        let mut warmed: bool = false;
        let mut zero_alloc_sweeps: u64 = 0;
        for round in 0..40u64 {
            let idx: u64 = round % 17;
            let k: u64 = idx << 34u64;
            let want: u64 = idx * 10 + 1;
            let had_tomb: bool = m.growth_left >= 0x8000_0000_0000_0000;
            if warmed {
                mt_sweep_u64_churn_zero_alloc(&mut m, k, want);
                if had_tomb && m.growth_left == 7 {
                    zero_alloc_sweeps += 1;
                }
            } else {
                assert!(m.remove(&k) == Some(want));
                assert!(!m.contains(&k) && matches!(m.lookup(&k), None));
                m.insert(k, want);
                if had_tomb && m.growth_left == 7 {
                    warmed = true;
                }
            }
            assert!(m.capacity() == 32 && m.len() == 17);
            let j: u64 = (idx + 7) % 17;
            assert_eq!(m.get(&(j << 34u64)).unwrap_or(0), j * 10 + 1);
        }
        assert!(warmed && zero_alloc_sweeps >= 2);
        for i in 0..17u64 {
            assert_eq!(m.get(&(i << 34u64)).unwrap_or(0), i * 10 + 1);
        }
        assert!(matches!(m.lookup(&999), None));
        for i in 0..17u64 {
            assert!(m.remove(&(i << 34u64)) == Some(i * 10 + 1));
        }
        assert!(m.len() == 0 && matches!(m.lookup(&0), None));
        for i in 0..17u64 {
            m.insert(i << 34u64, i * 7 + 2);
        }
        for i in 0..17u64 {
            assert_eq!(m.get(&(i << 34u64)).unwrap_or(0), i * 7 + 2);
        }
        for i in 0..8u64 {
            m.insert(2000 + i, i * 3);
        }
        assert!(m.capacity() == 128 && m.len() == 25);
        for i in 0..17u64 {
            assert_eq!(m.get(&(i << 34u64)).unwrap_or(0), i * 7 + 2);
        }
        // Drain 14 keys from a full home group, then reinsert 8 to exhaust growth_left and reindex
        // down to 16 slots with 11 entries still exact.
        let mut sh: Map<u64, u64> = Map::<u64, u64>::with_capacity(17);
        for i in 0..17u64 {
            sh.insert(i << 34u64, i * 5 + 3);
        }
        for i in 0..14u64 {
            assert!(sh.remove(&(i << 34u64)) == Some(i * 5 + 3));
        }
        for i in 0..8u64 {
            sh.insert(i << 34u64, i * 5 + 3);
        }
        assert!(sh.capacity() == 16 && sh.len() == 11);
        for i in 0..8u64 {
            assert_eq!(sh.get(&(i << 34u64)).unwrap_or(0), i * 5 + 3);
        }
        for i in 8..14u64 {
            assert!(!sh.contains(&(i << 34u64)));
        }
        for i in 14..17u64 {
            assert_eq!(sh.get(&(i << 34u64)).unwrap_or(0), i * 5 + 3);
        }
        // swar_mix(hash_bytes(mt_sweep_str_key(i))) & 2 == 0 for each of the 17 8-byte keys.
        let mut sm: Map<Str, Str> = Map::<Str, Str>::with_capacity(17);
        assert_eq!(sm.capacity(), 32);
        for i in 0..17u64 {
            sm.insert(mt_sweep_str_key(i), mt_sweep_str_val(i));
        }
        assert_eq!(sm.len(), 17);
        for round in 0..40u64 {
            let idx: u64 = round % 17;
            assert!(sm.remove(&mt_sweep_str_key(idx)) == Some(mt_sweep_str_val(idx)));
            assert!(!sm.contains_str(&mt_sweep_str_key(idx)));
            sm.insert(mt_sweep_str_key(idx), mt_sweep_str_val(idx));
            assert!(sm.capacity() == 32 && sm.len() == 17);
            let j: u64 = (idx + 7) % 17;
            assert!(sm.lookup_str(&mt_sweep_str_key(j)) == Some(mt_sweep_str_val(j)));
        }
        for i in 0..17u64 {
            assert!(sm.lookup_str(&mt_sweep_str_key(i)) == Some(mt_sweep_str_val(i)));
        }
        for i in 0..17u64 {
            assert!(sm.remove(&mt_sweep_str_key(i)) == Some(mt_sweep_str_val(i)));
        }
        assert!(sm.len() == 0 && !sm.contains_str(&mt_sweep_str_key(0)));
        for i in 0..17u64 {
            sm.insert(mt_sweep_str_key(i), mt_sweep_str_val(i + 100));
        }
        for i in 0..17u64 {
            assert!(sm.lookup_str(&mt_sweep_str_key(i)) == Some(mt_sweep_str_val(i + 100)));
        }
        for i in 0..8u64 {
            let mut k: Str = Str::lit("grow_");
            rt::Piece::put(&i, &mut k);
            sm.insert(k, mt_sweep_str_val(i + 200));
        }
        assert!(sm.capacity() == 128 && sm.len() == 25);
        for i in 0..17u64 {
            assert!(sm.lookup_str(&mt_sweep_str_key(i)) == Some(mt_sweep_str_val(i + 100)));
        }
        let mut ss: Map<Str, Str> = Map::<Str, Str>::with_capacity(17);
        for i in 0..17u64 {
            ss.insert(mt_sweep_str_key(i), mt_sweep_str_val(i));
        }
        for i in 0..14u64 {
            assert!(ss.remove(&mt_sweep_str_key(i)) == Some(mt_sweep_str_val(i)));
        }
        for i in 0..8u64 {
            ss.insert(mt_sweep_str_key(i), mt_sweep_str_val(i));
        }
        assert!(ss.capacity() == 16 && ss.len() == 11);
        for i in 0..8u64 {
            assert!(ss.lookup_str(&mt_sweep_str_key(i)) == Some(mt_sweep_str_val(i)));
        }
        for i in 8..14u64 {
            assert!(!ss.contains_str(&mt_sweep_str_key(i)));
        }
        for i in 14..17u64 {
            assert!(ss.lookup_str(&mt_sweep_str_key(i)) == Some(mt_sweep_str_val(i)));
        }
        Ok(())
    });
}

#[test]
fn map_same_size_tombstone_sweep_with_shrinking_occupancy_ignores_stale_nonzero_idx_slots() {
    rt::testing::check(|| {
        // swar_mix(i << 34) & 2 == 0, so every key below homes in group 0 of a 32-slot table.
        let mut m: Map<u64, u64> = Map::<u64, u64>::with_capacity(23);
        assert_eq!(m.capacity(), 32);
        for i in 0..22u64 {
            m.insert(i << 34u64, i * 11 + 3);
        }
        assert!(m.capacity() == 32 && m.len() == 22 && m.growth_left == 2);
        for i in 12..22u64 {
            assert!(m.remove(&(i << 34u64)) == Some(i * 11 + 3));
        }
        assert!(m.len() == 12 && (m.growth_left & 0x7fff_ffff_ffff_ffff) == 2);
        assert!(m.growth_left >= 0x8000_0000_0000_0000);
        for i in 100..102u64 {
            m.insert(i << 34u64, i);
        }
        for i in 100..102u64 {
            assert!(m.remove(&(i << 34u64)) == Some(i));
        }
        assert!(m.len() == 12 && (m.growth_left & 0x7fff_ffff_ffff_ffff) == 0);
        assert!(m.growth_left >= 0x8000_0000_0000_0000);
        // Occupancy shrank from 22 to 12 and growth_left is exhausted, so inserting key 102 rebuilds
        // the 32-slot table in place, leaving stale idx entries only under empty control bytes.
        m.insert(102u64 << 34u64, 999);
        assert!(m.capacity() == 32 && m.len() == 13 && m.growth_left == 11);
        let slots: u64 = (m.ctrl.len() as u64) << 3u64;
        let mut occ: u64 = 0;
        let mut empty: u64 = 0;
        let mut tomb: u64 = 0;
        let mut stale_nonzero: u64 = 0;
        let mut stale_oob: u64 = 0;
        let live: u32 = m.len() as u32;
        for s in 0..slots {
            let w: u64 = m.ctrl[(s >> 3u64) as usize];
            let b: u8 = (w >> ((s & 7) << 3u64)) as u8;
            if b < 0x80 {
                occ += 1;
            } else if b == 0x80 {
                empty += 1;
                let e: u32 = m.idx[s as usize];
                if e > 0 {
                    stale_nonzero += 1;
                }
                if e >= live {
                    stale_oob += 1;
                }
            } else {
                tomb += 1;
            }
        }
        assert!(slots == 32 && occ == 13 && empty == 19 && tomb == 0);
        assert!(stale_nonzero > 0 && stale_oob > 0);
        for i in 0..12u64 {
            let k: u64 = i << 34u64;
            let v: u64 = i * 11 + 3;
            assert!(m.get(&k).unwrap_or(0) == v && m.lookup(&k) == Some(v));
        }
        assert_eq!(m.get(&(102u64 << 34u64)).unwrap_or(0), 999);
        assert!(m.lookup(&(102u64 << 34u64)) == Some(999));
        for i in 12..22u64 {
            assert!(!m.contains(&(i << 34u64)) && matches!(m.lookup(&(i << 34u64)), None));
        }
        assert!(!m.contains(&(100u64 << 34u64)) && matches!(m.lookup(&(100u64 << 34u64)), None));
        assert!(!m.contains(&(101u64 << 34u64)) && matches!(m.lookup(&(101u64 << 34u64)), None));
        for i in 200..232u64 {
            assert!(!m.contains(&(i << 34u64)) && matches!(m.lookup(&(i << 34u64)), None));
        }
        mt_shrunk_refill_zero_alloc(&mut m);
        assert!(m.len() == 23 && m.growth_left == 1);
        for i in 0..12u64 {
            let k: u64 = i << 34u64;
            let v: u64 = i * 11 + 3;
            assert!(m.get(&k).unwrap_or(0) == v && m.lookup(&k) == Some(v));
        }
        assert_eq!(m.get(&(102u64 << 34u64)).unwrap_or(0), 999);
        for j in 300..310u64 {
            assert_eq!(m.get(&(j << 34u64)).unwrap_or(0), j * 7 + 5);
            assert!(m.lookup(&(j << 34u64)) == Some(j * 7 + 5));
        }
        for i in 12..22u64 {
            assert!(!m.contains(&(i << 34u64)) && matches!(m.lookup(&(i << 34u64)), None));
        }
        assert!(!m.contains(&(100u64 << 34u64)) && matches!(m.lookup(&(100u64 << 34u64)), None));
        assert!(!m.contains(&(101u64 << 34u64)) && matches!(m.lookup(&(101u64 << 34u64)), None));
        for i in 200..232u64 {
            assert!(!m.contains(&(i << 34u64)) && matches!(m.lookup(&(i << 34u64)), None));
        }
        let mut stale_left: u64 = 0;
        for s in 0..slots {
            let w: u64 = m.ctrl[(s >> 3u64) as usize];
            let b: u8 = (w >> ((s & 7) << 3u64)) as u8;
            if b == 0x80 && m.idx[s as usize] > 0 {
                stale_left += 1;
            }
        }
        assert_eq!(stale_left, 0);
        Ok(())
    });
}

#[test]
fn map_reserve_performs_same_size_tombstone_rebuild_without_allocating_ctrl_or_idx() {
    rt::testing::check(|| {
        let mut m: Map<u64, u64> = Map::<u64, u64>::with_capacity(23);
        assert_eq!(m.capacity(), 32);
        for i in 0..20u64 {
            m.insert(i << 34u64, i * 13 + 7);
        }
        assert!(m.capacity() == 32 && m.len() == 20 && m.growth_left == 4);
        for i in 10..20u64 {
            assert!(m.remove(&(i << 34u64)) == Some(i * 13 + 7));
        }
        assert!(m.len() == 10 && (m.growth_left & 0x7fff_ffff_ffff_ffff) == 4);
        assert!(m.growth_left >= 0x8000_0000_0000_0000);
        mt_sweep_reserve_same_size_zero_alloc(&mut m, 6);
        assert!(m.len() == 10 && m.growth_left == 14);
        let slots: u64 = (m.ctrl.len() as u64) << 3u64;
        let mut occ: u64 = 0;
        let mut empty: u64 = 0;
        let mut tomb: u64 = 0;
        let mut stale_oob: u64 = 0;
        let live: u32 = m.len() as u32;
        for s in 0..slots {
            let w: u64 = m.ctrl[(s >> 3u64) as usize];
            let b: u8 = (w >> ((s & 7) << 3u64)) as u8;
            if b < 0x80 {
                occ += 1;
            } else if b == 0x80 {
                empty += 1;
                if m.idx[s as usize] >= live {
                    stale_oob += 1;
                }
            } else {
                tomb += 1;
            }
        }
        assert!(slots == 32 && occ == 10 && empty == 22 && tomb == 0);
        assert!(stale_oob > 0);
        for i in 0..10u64 {
            let k: u64 = i << 34u64;
            let v: u64 = i * 13 + 7;
            assert!(m.get(&k).unwrap_or(0) == v && m.lookup(&k) == Some(v));
        }
        for i in 10..20u64 {
            assert!(!m.contains(&(i << 34u64)) && matches!(m.lookup(&(i << 34u64)), None));
        }
        mt_insert_six_zero_alloc(&mut m);
        assert!(m.len() == 16 && m.growth_left == 8);
        for i in 0..10u64 {
            let k: u64 = i << 34u64;
            let v: u64 = i * 13 + 7;
            assert!(m.get(&k).unwrap_or(0) == v && m.lookup(&k) == Some(v));
        }
        for j in 400..406u64 {
            assert_eq!(m.get(&(j << 34u64)).unwrap_or(0), j * 3 + 1);
            assert!(m.lookup(&(j << 34u64)) == Some(j * 3 + 1));
        }
        for i in 10..20u64 {
            assert!(!m.contains(&(i << 34u64)) && matches!(m.lookup(&(i << 34u64)), None));
        }
        // Map.reserve rebuilds the same-size table before reserving entry rows still below 24 slots
        // (such as `values`, and `keys` under the 1.5x + 8 buffer classes), keeping survivors and
        // later inserts exact.
        let mut m2: Map<u64, Str> = Map::<u64, Str>::with_capacity(13);
        assert_eq!(m2.capacity(), 32);
        for i in 0..16u64 {
            m2.insert(i << 34u64, mt_sweep_str_val(i));
        }
        for i in 10..16u64 {
            assert!(m2.remove(&(i << 34u64)) == Some(mt_sweep_str_val(i)));
        }
        assert!(m2.len() == 10 && m2.capacity() == 32);
        assert_eq!((m2.growth_left & 0x7fff_ffff_ffff_ffff), 8);
        assert!(m2.growth_left >= 0x8000_0000_0000_0000);
        for i in 0..10u64 {
            assert!(m2.lookup(&(i << 34u64)) == Some(mt_sweep_str_val(i)));
        }
        for i in 10..16u64 {
            assert!(!m2.contains(&(i << 34u64)) && matches!(m2.lookup(&(i << 34u64)), None));
        }
        m2.reserve(13);
        assert!(m2.capacity() == 32 && m2.len() == 10 && m2.growth_left == 14);
        for j in 0..13u64 {
            let k: u64 = (500 + j) << 34u64;
            m2.insert(k, mt_sweep_str_val(500 + j));
        }
        assert!(m2.capacity() == 32 && m2.len() == 23 && m2.growth_left == 1);
        for i in 0..10u64 {
            assert!(m2.lookup(&(i << 34u64)) == Some(mt_sweep_str_val(i)));
        }
        for i in 10..16u64 {
            assert!(!m2.contains(&(i << 34u64)) && matches!(m2.lookup(&(i << 34u64)), None));
        }
        for j in 0..13u64 {
            let k: u64 = (500 + j) << 34u64;
            assert!(m2.lookup(&k) == Some(mt_sweep_str_val(500 + j)));
        }
        Ok(())
    });
}

#[test]
fn set_with_capacity_sizes_one_map_row_and_its_items_stay_findable() {
    rt::testing::check(|| {
        let mut s: Set<Str> = Set::<Str>::with_capacity(32);
        assert!(s.len() == 0 && s.is_empty() && s.capacity() >= 32);
        for i in 0u64..32 {
            let mut k: Str = Str::lit("s");
            rt::Piece::put(&i, &mut k);
            assert!(s.insert(k));
        }
        assert!(s.len() == 32 && s.contains(&Str::lit("s0")) && s.contains(&Str::lit("s31")));
        assert!(!s.contains(&Str::lit("s32")));
        s.reserve(64);
        assert!(s.len() == 32 && s.contains(&Str::lit("s17")));
        assert!(!s.insert(Str::lit("s17")));
        assert!(s.insert(Str::lit("s40")) && s.len() == 33);
        assert!(s.remove(&Str::lit("s0")) && s.len() == 32 && !s.contains(&Str::lit("s0")));
        Ok(())
    });
}

#[test]
fn map_replace_swaps_owned_vec_values_in_place_with_zero_heap_allocations_and_map_put_handles_collisions()
 {
    rt::testing::check(|| {
        let mut m: Map<u64, Vec<u64>> = Map::<u64, Vec<u64>>::with_capacity(16);
        for i in 0u64..8 {
            m.insert(i * 11 + 1, vec![i, i + 10, i + 20]);
        }
        let fresh: Vec<u64> = vec![99, 100, 101];
        let fresh: Vec<u64> = check_mt_replace_vec_8_zero_alloc(&mut m, fresh);
        assert!(fresh.len() == 3 && fresh[0] == 7);
        assert!(matches!(m.replace(999, vec![42]), None) && m.len() == 9);
        let mut cm: Map<CollideKey, u64> = Map::<CollideKey, u64>::new();
        for i in 0u64..20 {
            let idx: u64 = cm.put(CollideKey { id: i, bucket: 7 }, i * 10);
            assert_eq!(idx, i);
        }
        for i in 0u64..20 {
            let idx: u64 = cm.put(CollideKey { id: i, bucket: 7 }, i * 10 + 1);
            assert!(
                idx == i && cm.get(&CollideKey { id: i, bucket: 7 }).unwrap_or(0) == i * 10 + 1
            );
        }
        Ok(())
    });
}

#[test]
fn map_borrowed_str_fast_slow_paths_match_generic_insert_across_lengths_0_41_and_single_byte_flips()
{
    rt::testing::check(|| {
        let mut keys: Vec<Str> = Vec::new();
        for len in 0u64..41 {
            let mut s: Str = Str::new();
            for j in 0..len {
                let b: u8 = (97 + ((len * 7 + j * 13) % 26)) as u8;
                text::push_byte(&mut s, b);
            }
            keys.push(s);
        }
        let kv = &keys[..];
        // Generic insert -> borrowed *_str lookup/ensure/insert_str_view parity (incl. empty map edge).
        let mut empty: Map<Str, u64> = Map::<Str, u64>::new();
        assert!(
            !empty.contains_str(&kv[0])
                && !empty.contains_str(&kv[12])
                && !empty.contains_str(&kv[24])
        );
        assert!(
            matches!(empty.lookup_str(&kv[12]), None)
                && matches!(empty.index_of_str_opt(&kv[12]), None)
        );
        assert!(empty.ensure_str(&kv[12], 77) == 0 && empty.get_str(&kv[12]).unwrap_or(0) == 77);
        assert!(empty.ensure_str(&kv[4], 88) == 1 && empty.get_str(&kv[4]).unwrap_or(0) == 88);
        assert!(empty.ensure_str(&kv[24], 99) == 2 && empty.get_str(&kv[24]).unwrap_or(0) == 99);
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        for len in 0u64..41 {
            m.insert(kv[len as usize].clone(), len * 100 + 1);
        }
        check_mt_borrowed_str_41_zero_alloc(&mut m, kv);
        // Single-byte flips at every position across 1..33 must miss all borrowed str probes.
        for len in 1u64..33 {
            for pos in 0..len {
                let mut flipped: Str = Str::new();
                for j in 0..len {
                    let raw: u8 = kv[len as usize].as_bytes()[j as usize];
                    let flip: u8 = if j == pos { raw ^ 1 } else { raw };
                    if flip < 128 {
                        text::push_byte(&mut flipped, flip);
                    } else {
                        text::push(&mut flipped, &text::from_scalar(flip as u32));
                    }
                }
                assert!(!m.contains_str(&flipped));
                assert!(matches!(m.index_of_str_opt(&flipped), None));
            }
        }
        // ensure_str on fresh keys across every length 0..41 agrees with generic get.
        let mut m2: Map<Str, u64> = Map::<Str, u64>::new();
        for len in 0u64..41 {
            assert_eq!(m2.ensure_str(&kv[len as usize], len + 10), len);
            assert_eq!(m2.ensure_str(&kv[len as usize], 999999), len);
            assert_eq!(m2.get(&kv[len as usize]).unwrap_or(0), len + 10);
        }
        Ok(())
    });
}

#[test]
fn map_insert_handles_home_group_updates_full_group_collisions_and_growth_reindex() {
    rt::testing::check(|| {
        let mut cm: Map<CollideKey, u64> = Map::<CollideKey, u64>::new();
        for i in 0u64..40 {
            cm.insert(CollideKey { id: i, bucket: 3 }, i * 7);
        }
        assert_eq!(cm.len(), 40);
        for i in 0u64..40 {
            cm.insert(CollideKey { id: i, bucket: 3 }, i * 7 + 2);
            assert_eq!(
                cm.get(&CollideKey { id: i, bucket: 3 }).unwrap_or(0),
                i * 7 + 2
            );
        }
        assert_eq!(cm.len(), 40);
        // Update every key again at full-load boundary (after reserve + exact fill)
        let mut sm: Map<Str, u64> = Map::<Str, u64>::new();
        for i in 0u64..64 {
            let mut k: Str = Str::lit("sym_key_");
            rt::Piece::put(&i, &mut k);
            sm.insert(k, i);
        }
        for i in 0u64..64 {
            let mut k: Str = Str::lit("sym_key_");
            rt::Piece::put(&i, &mut k);
            sm.insert(k, i * 3 + 1);
        }
        assert_eq!(sm.len(), 64);
        for i in 0u64..64 {
            let mut k: Str = Str::lit("sym_key_");
            rt::Piece::put(&i, &mut k);
            assert_eq!(sm.get_str(&k).unwrap_or(0), i * 3 + 1);
        }
        Ok(())
    });
}

#[test]
fn map_seek_slow_insert_slow_lane_0_skip_and_4_7b_borrowed_str_hits_survive_collisions_and_tombstones()
 {
    rt::testing::check(|| {
        // Empty map misses on generic seek fast path.
        let empty_c: Map<CollideKey, u64> = Map::<CollideKey, u64>::new();
        assert!(!empty_c.contains(&CollideKey { id: 0, bucket: 9 }));
        assert!(matches!(
            empty_c.lookup(&CollideKey { id: 0, bucket: 9 }),
            None
        ));
        // 40 keys sharing one hash bucket force multi-lane h2 collisions and multi-group overflow.
        let mut cm: Map<CollideKey, u64> = Map::<CollideKey, u64>::new();
        for i in 0u64..40 {
            cm.insert(CollideKey { id: i, bucket: 9 }, i * 11 + 3);
        }
        // Delete every even key to leave 0xFE tombstones in full groups (including home lane 0).
        for i in 0u64..20 {
            let removed: Option<u64> = cm.remove(&CollideKey {
                id: i * 2,
                bucket: 9,
            });
            assert!(removed == Some((i * 2) * 11 + 3));
        }
        assert_eq!(cm.len(), 20);
        for i in 0u64..40 {
            let k: CollideKey = CollideKey { id: i, bucket: 9 };
            if (i & 1) == 0 {
                assert!(!cm.contains(&k));
                assert!(matches!(cm.lookup(&k), None));
            } else {
                assert_eq!(cm.get(&k).unwrap_or(0), i * 11 + 3);
                cm.insert(k, i * 13 + 5);
                assert_eq!(cm.get(&k).unwrap_or(0), i * 13 + 5);
            }
        }
        assert_eq!(cm.len(), 20);
        assert!(!cm.contains(&CollideKey { id: 999, bucket: 9 }));
        // 256 7-byte keys ("word100".."word355", which include real home-group h2 collisions)
        // plus 4..=6B keys across all borrowed *_str paths with zero hit allocations.
        let mut words: Vec<Str> = Vec::new();
        for i in 0u64..256 {
            let mut w: Str = Str::lit("word");
            rt::Piece::put(&(i + 100), &mut w);
            words.push(w);
        }
        words.push(Str::lit("a444"));
        words.push(Str::lit("b5555"));
        words.push(Str::lit("c66666"));
        let wv = &words[..];
        let mut wm: Map<Str, u64> = Map::<Str, u64>::new();
        for i in 0..wv.len() as u64 {
            assert_eq!(wm.ensure_str(&wv[i as usize], i + 1), i);
        }
        check_mt_seek_slow_hits_zero_alloc(&mut wm, wv);
        assert!(
            !wm.contains_str("word999") && !wm.contains_str("z444") && !wm.contains_str("z66666")
        );
        // Remove half of the 7B keys and re-verify remaining hits and removed misses.
        for i in 0u64..128 {
            assert!(wm.remove(&wv[(i * 2) as usize]).is_some());
        }
        for i in 0u64..256 {
            if (i & 1) == 0 {
                assert!(
                    !wm.contains_str(&wv[i as usize]) && matches!(wm.lookup(&wv[i as usize]), None)
                );
            } else {
                assert_eq!(wm.get_str(&wv[i as usize]).unwrap_or(0), i + 11);
            }
        }
        Ok(())
    });
}

#[test]
fn map_75_load_growth_tight_reserve_1_replace_scratch_reserve_0_and_insert_slow_overwrites() {
    rt::testing::check(|| {
        let mut m: Map<Str, u64> = Map::<Str, u64>::with_capacity(12);
        let cap0: u64 = m.capacity();
        assert!(cap0 >= 16);
        mt_insert_tag_12_zero_alloc(&mut m);
        assert!(m.capacity() == cap0 && m.len() == 12);
        // Scratch slot keeps in-place replace and reserve(0) heap-free right at the reserved count.
        check_mt_replace_tag5_reserve0_zero_alloc(&mut m);
        assert_eq!(m.get_str("tag_5").unwrap_or(0), 555);
        // Out-of-line insert_slow overwrites both 4..=7B and 8..=16B keys with zero allocs.
        m.insert(Str::lit("long_key_1234"), 1);
        mt_overwrite_tag3_long_zero_alloc(&mut m);
        assert!(
            m.get_str("tag_3").unwrap_or(0) == 333 && m.get_str("long_key_1234").unwrap_or(0) == 99
        );
        // 16-slot SIMD group grows cleanly past 75% max load (12 live entries in a 16-slot table).
        let mut g: Map<u64, u64> = Map::<u64, u64>::new();
        for i in 0..13u64 {
            g.insert(i, i + 100);
        }
        assert!(g.len() == 13 && g.capacity() == 32);
        for i in 0..13u64 {
            assert_eq!(g.get(&i).unwrap_or(0), i + 100);
        }
        Ok(())
    });
}

#[test]
fn map_get_fast_slow_paths_and_rotate_right_32_swar_mix_hash_lo_parity_across_reindex_and_remove() {
    rt::testing::check(|| {
        // Empty map returns NotFound without reading ctrl/idx.
        let empty: Map<u64, u64> = Map::<u64, u64>::new();
        let empty_miss: bool = match 'try_157: {
            let _ = match empty.get(&0) {
                Ok(v) => v,
                Err(e) => break 'try_157 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(NotFound {}) => true,
        };
        assert!(empty_miss);
        // Colliding keys fill >1 16-slot SIMD group, forcing Map.get through seek_slow (multi-lane, overflow, tombstone).
        let mut cm: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(24);
        for i in 0..22u64 {
            cm.insert(CollideKey { bucket: 7, id: i }, i * 100 + 1);
        }
        for i in 0..22u64 {
            assert_eq!(
                cm.get(&CollideKey { bucket: 7, id: i }).unwrap_or(0),
                i * 100 + 1
            );
        }
        assert!(
            (match 'try_160: {
                let _ = match cm.get(&CollideKey { bucket: 7, id: 99 }) {
                    Ok(v) => v,
                    Err(e) => break 'try_160 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(NotFound {}) => true,
            })
        );
        // Delete from the home group to leave tombstones, then verify overflow keys remain reachable via get.
        for i in 0..4u64 {
            assert!(cm.remove(&CollideKey { bucket: 7, id: i }) == Some(i * 100 + 1));
        }
        for i in 0..4u64 {
            assert!(
                (match 'try_163: {
                    let _ = match cm.get(&CollideKey { bucket: 7, id: i }) {
                        Ok(v) => v,
                        Err(e) => break 'try_163 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(NotFound {}) => true,
                })
            );
        }
        for i in 4..22u64 {
            assert_eq!(
                cm.get(&CollideKey { bucket: 7, id: i }).unwrap_or(0),
                i * 100 + 1
            );
        }
        // Grow & reserve reindex must match swar_mix for high-32-bit, strided, and negative-bit u64 keys.
        let mut um: Map<u64, u64> = Map::<u64, u64>::new();
        for i in 0..128u64 {
            let k_hi: u64 = i << 32;
            let k_neg: u64 = u64::wrapping_sub(u64::MAX, i * 17);
            um.insert(k_hi, i + 10);
            let _ = um.put(k_neg, i + 1000);
        }
        um.reserve(512);
        for i in 0..128u64 {
            assert_eq!(um.get(&(i << 32)).unwrap_or(0), i + 10);
            assert_eq!(
                um.get(&u64::wrapping_sub(u64::MAX, i * 17)).unwrap_or(0),
                i + 1000
            );
        }
        for i in 0..64u64 {
            assert!(um.remove(&(i << 32)) == Some(i + 10));
        }
        for i in 64..128u64 {
            assert_eq!(um.get(&(i << 32)).unwrap_or(0), i + 10);
            assert!(um.replace(i << 32, i + 20) == Some(i + 10));
            assert_eq!(um.get(&(i << 32)).unwrap_or(0), i + 20);
        }
        Ok(())
    });
}

#[test]
fn tomb_bit_in_growth_left_falls_back_to_ctrl_empty16_on_full_group_tombstones_and_clears_on_reindex()
 {
    rt::testing::check(|| {
        let mut m: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(24);
        for i in 0..16u64 {
            m.insert(CollideKey { bucket: 11, id: i }, i * 10);
        }
        // Key 16 overflows past the full 16-slot home group; removing keys 0..4 writes 0xFE tombstones (sets TOMB_BIT).
        m.insert(CollideKey { bucket: 11, id: 16 }, 160);
        for i in 0..4u64 {
            assert!(m.remove(&CollideKey { bucket: 11, id: i }) == Some(i * 10));
        }
        // insert() and put() must update overflowing key 16 in place, never duplicating into a 0xFE lane.
        m.insert(CollideKey { bucket: 11, id: 16 }, 800);
        assert_eq!(m.len(), 13);
        assert_eq!(m.get(&CollideKey { bucket: 11, id: 16 }).unwrap_or(0), 800);
        let p16: u64 = m.put(CollideKey { bucket: 11, id: 16 }, 888);
        assert_eq!(m.len(), 13);
        assert_eq!(m.get(&CollideKey { bucket: 11, id: 16 }).unwrap_or(0), 888);
        assert_eq!(m.values_view()[p16 as usize], 888);
        // New insert while TOMB_BIT is set keeps key 16 reachable, and reindex clears tombstones + TOMB_BIT.
        m.insert(CollideKey { bucket: 11, id: 17 }, 170);
        assert!(m.len() == 14 && m.get(&CollideKey { bucket: 11, id: 17 }).unwrap_or(0) == 170);
        for i in 18..48u64 {
            m.insert(CollideKey { bucket: 11, id: i }, i * 10);
        }
        assert_eq!(m.len(), 44);
        assert_eq!(m.get(&CollideKey { bucket: 11, id: 16 }).unwrap_or(0), 888);
        assert_eq!(m.get(&CollideKey { bucket: 11, id: 47 }).unwrap_or(0), 470);
        // reserve() masks TOMB_BIT when checking remaining growth_left (must not appear >= 2^63).
        let mut r: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(24);
        for i in 0..16u64 {
            r.insert(CollideKey { bucket: 19, id: i }, i);
        }
        let _ = r.remove(&CollideKey { bucket: 19, id: 0 });
        r.reserve(24);
        let rcap: u64 = r.capacity();
        for i in 20..44u64 {
            r.insert(CollideKey { bucket: 19, id: i }, i);
        }
        assert!(r.capacity() == rcap && r.len() == 39);
        Ok(())
    });
}

#[test]
fn map_new_first_insert_initializes_16_slot_simd_group_in_at_most_5_allocations_without_reallocating_hash_lo_or_str_keys()
 {
    rt::testing::check(|| {
        let mut mu: Map<u64, u64> = mt_new_u64_first_insert_at_most_five();
        check_mt_u64_insert_1_12_zero_alloc(&mut mu);
        assert!(mu.len() == 12 && mu.capacity() == 16);
        let (mut ms, s0) = mt_new_str_first_ensure_at_most_five();
        assert_eq!(s0, 0);
        assert!(ms.len() == 1 && ms.capacity() == 16);
        assert_eq!(ms.get_str("alpha").unwrap_or(0), 7);
        for i in 1..12u64 {
            let mut w: Str = Str::lit("word_");
            rt::Piece::put(&i, &mut w);
            let _ = ms.ensure_str(&w, i + 10);
        }
        assert!(ms.len() == 12 && ms.capacity() == 16);
        let _ = ms.ensure_str("eta_13", 13);
        assert!(ms.len() == 13 && ms.capacity() == 32);
        assert_eq!(ms.get_str("alpha").unwrap_or(0), 7);
        assert_eq!(ms.get_str("eta_13").unwrap_or(0), 13);
        Ok(())
    });
}

#[test]
fn t_16_byte_simd_group_wrap_around_100_collision_chains_tombstones_rehash_and_determinism_across_cap_0_65536()
 {
    rt::testing::check(|| {
        // cap = 0 empty probes and mutations stay bounds-safe.
        let mut e: Map<CollideKey, u64> = Map::<CollideKey, u64>::new();
        assert!(e.capacity() == 0 && e.len() == 0);
        assert!(!e.contains(&CollideKey { bucket: 0, id: 0 }));
        assert!(matches!(e.lookup(&CollideKey { bucket: 0, id: 0 }), None));
        assert!(matches!(e.remove(&CollideKey { bucket: 0, id: 0 }), None));
        assert!(matches!(
            e.shift_remove(&CollideKey { bucket: 0, id: 0 }),
            None
        ));
        let es: Map<Str, u64> = Map::<Str, u64>::new();
        assert!(
            !es.contains_str("") && !es.contains_str("short") && !es.contains_str("medium_key_12")
        );
        // TAIL_BUCKET mixes to 0xffff_ffff_ffff_fffe, landing on the final aligned 16-byte group (nw - 2)
        // for every power-of-two capacity and wrapping triangularly into group 0 on overflow.
        let tail_bucket: u64 = 0x2e7fbd5b85ab1c43;
        let caps: [u64; 8] = [11, 23, 95, 383, 1535, 6143, 24575, 48000];
        let want_caps: [u64; 8] = [16, 32, 128, 512, 2048, 8192, 32768, 131072];
        for ci in 0..8u64 {
            let mut m: Map<CollideKey, u64> =
                Map::<CollideKey, u64>::with_capacity(caps[ci as usize]);
            assert_eq!(m.capacity(), want_caps[ci as usize]);
            let chain: u64 = if want_caps[ci as usize] == 16 { 12 } else { 24 };
            // 100%-collision chain at the tail group wraps across the end of ctrl/idx into group 0.
            for i in 0..chain {
                if (i & 1) == 0 {
                    m.insert(
                        CollideKey {
                            bucket: tail_bucket,
                            id: i,
                        },
                        i * 7 + 3,
                    );
                } else {
                    let pos: u64 = m.put(
                        CollideKey {
                            bucket: tail_bucket,
                            id: i,
                        },
                        i * 7 + 3,
                    );
                    assert_eq!(pos, i);
                }
            }
            assert!(m.capacity() == want_caps[ci as usize] && m.len() == chain);
            for i in 0..chain {
                assert_eq!(
                    m.get(&CollideKey {
                        bucket: tail_bucket,
                        id: i
                    })
                    .unwrap_or(0),
                    i * 7 + 3
                );
            }
            assert!(
                (match 'try_178: {
                    let _ = match m.get(&CollideKey {
                        bucket: tail_bucket,
                        id: 999,
                    }) {
                        Ok(v) => v,
                        Err(e) => break 'try_178 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(NotFound {}) => true,
                })
            );
            // Delete half of the tail home group (creating 0xFE tombstones when chain == 24), then overwrite and insert.
            for i in 0..6u64 {
                assert!(
                    m.remove(&CollideKey {
                        bucket: tail_bucket,
                        id: i
                    }) == Some(i * 7 + 3)
                );
            }
            for i in 6..chain {
                assert_eq!(
                    m.get(&CollideKey {
                        bucket: tail_bucket,
                        id: i
                    })
                    .unwrap_or(0),
                    i * 7 + 3
                );
            }
            if chain == 24 {
                assert!(
                    m.shift_remove(&CollideKey {
                        bucket: tail_bucket,
                        id: 20
                    }) == Some(143)
                );
                assert_eq!(
                    m.get(&CollideKey {
                        bucket: tail_bucket,
                        id: 23
                    })
                    .unwrap_or(0),
                    164
                );
                m.insert(
                    CollideKey {
                        bucket: tail_bucket,
                        id: 23,
                    },
                    2300,
                );
                assert_eq!(
                    m.get(&CollideKey {
                        bucket: tail_bucket,
                        id: 23
                    })
                    .unwrap_or(0),
                    2300
                );
            }
        }
        // 40-entry 100%-collision chain across 3 full 16-byte SIMD groups + retain + rehash + determinism.
        let mut a: Map<CollideKey, u64> = Map::<CollideKey, u64>::new();
        let mut b: Map<CollideKey, u64> = Map::<CollideKey, u64>::new();
        for i in 0..40u64 {
            a.insert(
                CollideKey {
                    bucket: tail_bucket,
                    id: i,
                },
                i + 500,
            );
            b.insert(
                CollideKey {
                    bucket: tail_bucket,
                    id: i,
                },
                i + 500,
            );
        }
        for i in 0..10u64 {
            assert!(
                a.shift_remove(&CollideKey {
                    bucket: tail_bucket,
                    id: i * 3
                }) == (b.shift_remove(&CollideKey {
                    bucket: tail_bucket,
                    id: i * 3
                }))
            );
        }
        rt::sure(
            a.retain(|&k, &_v| -> Result<_, std::convert::Infallible> { Ok((k.id & 1) == 0) }),
        );
        rt::sure(
            b.retain(|&k, &_v| -> Result<_, std::convert::Infallible> { Ok((k.id & 1) == 0) }),
        );
        a.reserve(1024);
        assert_eq!(a.len(), b.len());
        let ak = a.keys_view();
        let bk = b.keys_view();
        let av = a.values_view();
        let bv = b.values_view();
        for i in 0..ak.len() as u64 {
            assert!(ak[i as usize] == bk[i as usize] && av[i as usize] == bv[i as usize]);
            assert_eq!(a.get(&ak[i as usize]).unwrap_or(0), av[i as usize]);
        }
        Ok(())
    });
}

#[derive(Debug, PartialEq, Eq)]
pub struct MapSetBundle {
    pub scores: Map<Str, u64>,
    pub tags: Set<Str>,
}
rt::shown_piece!(MapSetBundle);
impl std::fmt::Display for MapSetBundle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "MapSetBundle {{ scores: {}, tags: {} }}",
            self.scores, self.tags
        )
    }
}

#[test]
fn map_is_empty_and_clear_reset_tombstones_drop_owned_entries_and_preserve_capacity_with_zero_refill_allocs()
 {
    rt::testing::check(|| {
        let mut m: Map<OwnedMapKey, OwnedMapVal> = Map::<OwnedMapKey, OwnedMapVal>::new();
        assert!(m.is_empty() && m.len() == 0);
        m.clear();
        assert!(m.is_empty() && m.capacity() == 0);
        let mut pre: Map<u64, u64> = Map::<u64, u64>::with_capacity(11);
        let pre_cap: u64 = pre.capacity();
        assert!(pre.is_empty() && pre_cap == 16);
        mt_clear_u64_zero_alloc(&mut pre);
        assert!(pre.capacity() == pre_cap && pre.is_empty());
        for i in 0u64..12 {
            m.insert(
                OwnedMapKey {
                    id: i,
                    tag: rt::text(&[&"key_owned_long_heap_string_", &i]),
                },
                OwnedMapVal {
                    score: i * 10,
                    note: rt::text(&[&"val_owned_long_heap_string_", &i]),
                },
            );
        }
        assert!(!m.is_empty() && m.len() == 12);
        let cap16: u64 = m.capacity();
        assert_eq!(cap16, 16);
        m.clear();
        assert!(m.is_empty() && m.len() == 0 && m.capacity() == cap16);
        assert!(!m.contains(&OwnedMapKey {
            id: 0,
            tag: Str::lit("key_owned_long_heap_string_0")
        }));
        // Refilling up to max_load (12) + replace uses the retained buffers with zero table allocations.
        let mut u: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(24);
        let ucap: u64 = u.capacity();
        for i in 0u64..20 {
            u.insert(CollideKey { bucket: 5, id: i }, i + 1);
        }
        // Remove from a full 16-slot home group to set TOMB_BIT and leave 0xFE tombstones, then remove the rest.
        for i in 0u64..20 {
            assert!(u.remove(&CollideKey { bucket: 5, id: i }) == Some(i + 1));
        }
        assert!(u.is_empty());
        check_mt_clear_refill_collide_zero_alloc(&mut u);
        assert!(u.capacity() == ucap && u.len() == 24 && !u.is_empty());
        for i in 0u64..24 {
            let want: u64 = if i == 5 { 999 } else { i * 3 };
            assert_eq!(
                u.get(&CollideKey {
                    bucket: 5,
                    id: i + 100
                })
                .unwrap_or(99999),
                want
            );
        }
        Ok(())
    });
}

#[test]
fn set_is_empty_clear_items_view_for_each_and_retain_work_in_place_and_preserve_state_on_failure() {
    rt::testing::check(|| {
        let mut s: Set<Str> = Set::<Str>::new();
        assert!(s.is_empty() && s.len() == 0);
        rt::sure(s.retain(|_x: &Str| -> Result<_, std::convert::Infallible> { Ok(false) }));
        assert!(s.is_empty());
        assert!(s.insert(Str::lit("alpha")));
        assert!(s.insert(Str::lit("drop")));
        assert!(s.insert(Str::lit("beta")));
        assert!(s.insert(Str::lit("gamma")));
        assert!(!s.is_empty() && s.len() == 4);
        {
            let iv = s.items_view();
            assert!(
                iv.len() == 4
                    && iv[0] == "alpha"
                    && iv[1] == "drop"
                    && iv[2] == "beta"
                    && iv[3] == "gamma"
            );
        }
        // Keep-all retain leaves every item intact in order.
        rt::sure(s.retain(|_item: &Str| -> Result<_, std::convert::Infallible> { Ok(true) }));
        assert!(s.len() == 4 && s.contains(&Str::lit("drop")) && s.contains(&Str::lit("beta")));
        // Passing retain compacts in place keeping insertion order.
        rt::sure(
            s.retain(|item: &Str| -> Result<_, std::convert::Infallible> {
                Ok(item != "drop" && item != "gamma")
            }),
        );
        assert!(
            s.len() == 2
                && s.contains(&Str::lit("alpha"))
                && s.contains(&Str::lit("beta"))
                && !s.contains(&Str::lit("drop"))
                && !s.contains(&Str::lit("gamma"))
        );
        let mut joined: Str = Str::new();
        rt::sure(
            s.for_each(|item: &Str| -> Result<_, std::convert::Infallible> {
                if !joined.is_empty() {
                    joined.push_str(",");
                }
                joined.push_str(item);
                Ok(())
            }),
        );
        assert_eq!(&*joined, "alpha,beta");
        let cap_before: u64 = s.capacity();
        s.clear();
        assert!(s.is_empty() && s.len() == 0 && s.capacity() == cap_before);
        assert!(s.insert(Str::lit("alpha")) && s.len() == 1);
        let nums: Set<u64> = Set::from_iter([10, 20, 30, 40]);
        let mut acc_s: u64 = 0;
        rt::sure(nums.for_each(|&x| -> Result<_, std::convert::Infallible> {
            acc_s += x;
            Ok(())
        }));
        assert_eq!(acc_s, 100);
        Ok(())
    });
}

#[test]
fn map_and_set_eq_and_show_support_order_independent_equality_literal_formatting_and_derive_eq_show()
 {
    rt::testing::check(|| {
        let empty_m: Map<Str, u64> = Map::new();
        let empty_s: Set<Str> = Set::new();
        assert!(text::show(&empty_m) == "[]" && text::show(&empty_s) == "[]");
        let mut m1: Map<Str, u64> = Map::new();
        m1.insert(Str::lit("a"), 1);
        m1.insert(Str::lit("b"), 2);
        m1.insert(Str::lit("c"), 3);
        let mut m2: Map<Str, u64> = Map::new();
        m2.insert(Str::lit("c"), 3);
        m2.insert(Str::lit("a"), 1);
        m2.insert(Str::lit("b"), 2);
        let mut m_diff_val: Map<Str, u64> = Map::<Str, u64>::new();
        m_diff_val.insert(Str::lit("a"), 1);
        m_diff_val.insert(Str::lit("b"), 99);
        m_diff_val.insert(Str::lit("c"), 3);
        let mut m_diff_key: Map<Str, u64> = Map::<Str, u64>::new();
        m_diff_key.insert(Str::lit("a"), 1);
        m_diff_key.insert(Str::lit("x"), 2);
        m_diff_key.insert(Str::lit("c"), 3);
        let mut m_short: Map<Str, u64> = Map::<Str, u64>::new();
        m_short.insert(Str::lit("a"), 1);
        m_short.insert(Str::lit("b"), 2);
        check_mt_map_eq_zero_alloc(&m1, &m2, &m_diff_val, &m_diff_key, &m_short, &empty_m);
        assert_eq!(&*text::show(&m1), "[a: 1, b: 2, c: 3]");
        let s1: Set<Str> = Set::from_iter([Str::lit("ui"), Str::lit("perf"), Str::lit("std")]);
        let s2: Set<Str> = Set::from_iter([Str::lit("std"), Str::lit("ui"), Str::lit("perf")]);
        let s3: Set<Str> = Set::from_iter([Str::lit("ui"), Str::lit("perf"), Str::lit("other")]);
        check_mt_set_eq_zero_alloc(&s1, &s2, &s3, &empty_s);
        assert_eq!(&*text::show(&s1), "[ui, perf, std]");
        let t_fc: Set<Str> = Set::from_iter([Str::lit("fast"), Str::lit("clean")]);
        let t_cf1: Set<Str> = Set::from_iter([Str::lit("clean"), Str::lit("fast")]);
        let t_cf2: Set<Str> = Set::from_iter([Str::lit("clean"), Str::lit("fast")]);
        let mut sc1: Map<Str, u64> = Map::<Str, u64>::new();
        sc1.insert(Str::lit("x"), 10);
        sc1.insert(Str::lit("y"), 20);
        let mut sc2: Map<Str, u64> = Map::<Str, u64>::new();
        sc2.insert(Str::lit("y"), 20);
        sc2.insert(Str::lit("x"), 10);
        let mut sc3: Map<Str, u64> = Map::<Str, u64>::new();
        sc3.insert(Str::lit("x"), 10);
        sc3.insert(Str::lit("y"), 21);
        let b1 = MapSetBundle {
            scores: sc1,
            tags: t_fc,
        };
        let b2 = MapSetBundle {
            scores: sc2,
            tags: t_cf1,
        };
        let b3 = MapSetBundle {
            scores: sc3,
            tags: t_cf2,
        };
        assert!(b1 == b2 && b1 != b3);
        assert_eq!(
            &*text::show(&b1),
            "MapSetBundle { scores: [x: 10, y: 20], tags: [fast, clean] }"
        );
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub struct ZstMapKey {}

impl PartialEq for ZstMapKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        true
    }
}
impl Eq for ZstMapKey {}

impl Hash for ZstMapKey {
    fn hash(&self) -> u64 {
        0
    }
}

impl Default for ZstMapKey {
    fn default() -> ZstMapKey {
        ZstMapKey {}
    }
}

rt::shown_piece!(ZstMapKey);
impl std::fmt::Display for ZstMapKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        s.push_str("Zst");
        f.write_str(&s)
    }
}

#[derive(Clone, Copy, Debug)]
#[repr(align(32))]
pub struct Align32Entry {
    pub a: u64,
    pub b: u64,
    pub c: u64,
    pub d: u64,
}

impl PartialEq for Align32Entry {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.a == other.a && self.b == other.b && self.c == other.c && self.d == other.d
    }
}
impl Eq for Align32Entry {}

impl Hash for Align32Entry {
    fn hash(&self) -> u64 {
        self.a ^ self.b ^ self.c ^ self.d
    }
}

#[test]
fn map_tombstone_saturation_reuse_drained_graveyard_auto_clear_1_live_early_reindex_and_monotonic_reserve()
 {
    rt::testing::check(|| {
        // 1. 120 waves of 16 colliding inserts + removes never exceed len 16 and keep probe chains short via tombstone reuse.
        let mut waves: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(4000);
        for w in 0..120u64 {
            for i in 0..16u64 {
                let k: CollideKey = CollideKey {
                    bucket: 9,
                    id: w * 16 + i,
                };
                let slot: u64 = waves.ensure(k, w * 100 + i);
                assert_eq!(slot, i);
            }
            assert_eq!(waves.len(), 16);
            for i in 0..16u64 {
                let k: CollideKey = CollideKey {
                    bucket: 9,
                    id: w * 16 + i,
                };
                assert_eq!(waves.get(&k).unwrap_or(0), w * 100 + i);
                assert_eq!(waves.ensure(k, 999999), i);
            }
            for i in 0..16u64 {
                let k: CollideKey = CollideKey {
                    bucket: 9,
                    id: w * 16 + i,
                };
                assert!(waves.remove(&k) == Some(w * 100 + i));
            }
            assert!(waves.is_empty());
        }
        // 2. Draining >= slots/4 tombstoned entries auto-clears ctrl in place with zero heap allocations.
        let mut drained: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(95);
        let dcap: u64 = drained.capacity();
        assert_eq!(dcap, 128);
        for i in 0..64u64 {
            drained.insert(CollideKey { bucket: 7, id: i }, i * 2);
        }
        check_mt_drain_64_zero_alloc(&mut drained);
        assert!(drained.is_empty() && drained.capacity() == dcap);
        // Refilling up to max_load (96) needs zero table reindex because auto-clear restored growth_left & cleared TOMB_BIT.
        mt_refill_96_zero_alloc(&mut drained);
        assert!(drained.capacity() == dcap && drained.len() == 96);
        // 3. 1-live-sentinel graveyard (len == 1 after deep collision removes) triggers early reindex on next deep probe.
        let mut one: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(200);
        assert_eq!(one.capacity(), 512);
        for i in 0..200u64 {
            one.insert(CollideKey { bucket: 13, id: i }, i + 10);
        }
        for i in 1..200u64 {
            assert!(one.remove(&CollideKey { bucket: 13, id: i }) == Some(i + 10));
        }
        assert!(one.len() == 1 && one.capacity() == 512);
        let idx_new: u64 = one.ensure(
            CollideKey {
                bucket: 13,
                id: 9999,
            },
            777,
        );
        assert!(idx_new == 1 && one.len() == 2 && one.capacity() == 16);
        assert_eq!(one.get(&CollideKey { bucket: 13, id: 0 }).unwrap_or(0), 10);
        assert_eq!(
            one.get(&CollideKey {
                bucket: 13,
                id: 9999
            })
            .unwrap_or(0),
            777
        );
        // Calling reserve(100) on that same 1-live-sentinel graveyard reclaims tombstones at 512 slots
        // so 100 colliding inserts keep the 512-slot capacity with zero heap allocations.
        let mut one_res: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(200);
        assert_eq!(one_res.capacity(), 512);
        for i in 0..200u64 {
            one_res.insert(CollideKey { bucket: 13, id: i }, i + 10);
        }
        for i in 1..200u64 {
            assert!(one_res.remove(&CollideKey { bucket: 13, id: i }) == Some(i + 10));
        }
        assert!(one_res.len() == 1 && one_res.capacity() == 512);
        one_res.reserve(100);
        assert!(one_res.len() == 1 && one_res.capacity() == 512);
        check_mt_ensure_100_zero_alloc(&mut one_res);
        assert!(one_res.len() == 101 && one_res.capacity() == 512);
        assert_eq!(
            one_res.get(&CollideKey { bucket: 13, id: 0 }).unwrap_or(0),
            10
        );
        assert!(!one_res.contains(&CollideKey { bucket: 13, id: 1 }));
        for i in 0..100u64 {
            assert_eq!(
                one_res
                    .get(&CollideKey {
                        bucket: 13,
                        id: 1000 + i
                    })
                    .unwrap_or(0),
                i + 500
            );
        }
        // Exact early-rebuild boundary: 64 dead slots in a 512-slot table (nw == 64) with 8 full groups.
        let mut edge_res: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(200);
        assert_eq!(edge_res.capacity(), 512);
        for i in 0..128u64 {
            edge_res.insert(CollideKey { bucket: 17, id: i }, i);
        }
        for i in 0..64u64 {
            assert!(edge_res.remove(&CollideKey { bucket: 17, id: i }) == Some(i));
        }
        assert!(edge_res.len() == 64 && edge_res.capacity() == 512);
        edge_res.reserve(1);
        assert_eq!(edge_res.capacity(), 512);
        let edge_pos: u64 = mt_ensure_collide_zero_alloc(&mut edge_res, 17, 1000, 1000);
        assert!(edge_pos == 64 && edge_res.capacity() == 512);
        assert_eq!(
            edge_res
                .get(&CollideKey {
                    bucket: 17,
                    id: 1000
                })
                .unwrap_or(0),
            1000
        );
        assert_eq!(
            edge_res
                .get(&CollideKey {
                    bucket: 17,
                    id: 127
                })
                .unwrap_or(0),
            127
        );
        // 4. Tombstone reuse never duplicates overflowing keys across insert, put, ensure, ensure_default, and replace.
        let mut ov: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(24);
        for i in 0..24u64 {
            ov.insert(CollideKey { bucket: 21, id: i }, i * 10);
        }
        for i in 0..8u64 {
            assert!(ov.remove(&CollideKey { bucket: 21, id: i }) == Some(i * 10));
        }
        assert!(ov.ensure(CollideKey { bucket: 21, id: 20 }, 999) < ov.len());
        assert_eq!(ov.get(&CollideKey { bucket: 21, id: 20 }).unwrap_or(0), 200);
        assert!(ov.ensure_default(CollideKey { bucket: 21, id: 21 }) < ov.len());
        assert_eq!(ov.get(&CollideKey { bucket: 21, id: 21 }).unwrap_or(0), 210);
        assert!(ov.replace(CollideKey { bucket: 21, id: 22 }, 2222) == Some(220));
        let _ = ov.put(CollideKey { bucket: 21, id: 23 }, 2333);
        assert_eq!(ov.len(), 16);
        for i in 100..108u64 {
            let pos: u64 = ov.ensure(CollideKey { bucket: 21, id: i }, i);
            assert_eq!(ov.values_view()[pos as usize], i);
        }
        assert_eq!(ov.len(), 24);
        assert_eq!(
            ov.get(&CollideKey { bucket: 21, id: 22 }).unwrap_or(0),
            2222
        );
        assert_eq!(
            ov.get(&CollideKey { bucket: 21, id: 23 }).unwrap_or(0),
            2333
        );
        // 5. reserve(additional) is monotonic in capacity() even when rebuilding to reclaim tombstones.
        let mut mono: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(95);
        assert_eq!(mono.capacity(), 128);
        for i in 0..96u64 {
            mono.insert(CollideKey { bucket: 3, id: i }, i);
        }
        for i in 0..90u64 {
            let _ = mono.remove(&CollideKey { bucket: 3, id: i });
        }
        assert!(mono.len() == 6 && mono.capacity() == 128);
        mono.reserve(1);
        assert_eq!(mono.capacity(), 128);
        mt_insert_collide_zero_alloc(&mut mono, 3, 500, 500);
        assert!(mono.len() == 7 && mono.capacity() == 128);
        for i in 90..96u64 {
            assert_eq!(mono.get(&CollideKey { bucket: 3, id: i }).unwrap_or(0), i);
        }
        // 6. shift_remove and retain drain cleanly to empty after full-group tombstones.
        let mut sr: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(95);
        for i in 0..48u64 {
            sr.insert(CollideKey { bucket: 5, id: i }, i);
        }
        for i in 0..48u64 {
            assert!(sr.shift_remove(&CollideKey { bucket: 5, id: i }) == Some(i));
        }
        assert!(sr.is_empty());
        for i in 0..48u64 {
            sr.insert(CollideKey { bucket: 5, id: i }, i + 1);
        }
        rt::sure(sr.retain(|&_k, &_v| -> Result<_, std::convert::Infallible> { Ok(false) }));
        assert!(sr.is_empty() && !sr.contains(&CollideKey { bucket: 5, id: 0 }));
        Ok(())
    });
}

#[test]
fn map_ensure_ensure_str_ensure_default_and_insert_str_view_handle_all_lengths_owned_values_zsts_and_align_32()
 {
    rt::testing::check(|| {
        // All length tiers (0, 1, 3, 4, 7, 8, 12, 16, 17, 24, 40) with owned heap str values:
        // miss inserts owned value; hit drops candidate value with zero key allocation.
        let keys: Vec<Str> = vec![
            Str::new(),
            Str::lit("a"),
            Str::lit("xyz"),
            Str::lit("k123"),
            Str::lit("seven_7"),
            Str::lit("eight_88"),
            Str::lit("twelve_12345"),
            Str::lit("sixteen_12345678"),
            Str::lit("seventeen_1234567"),
            Str::lit("twenty_four_bytes_key_01"),
            Str::lit("forty_bytes_long_heap_interner_key_01234"),
        ];
        let mut ms: Map<Str, u64> = Map::<Str, u64>::new();
        let kv = &keys[..];
        for i in 0..kv.len() as u64 {
            assert_eq!(ms.ensure_str(&kv[i as usize], i * 11), i);
        }
        check_mt_ensure_insert_view_zero_alloc(&mut ms, kv);
        for i in 0..kv.len() as u64 {
            assert_eq!(ms.get_str(&kv[i as usize]).unwrap_or(0), i * 100 + 1);
        }
        // Owned Vec<u64> values through ensure_str hit + miss and ensure_default hit + miss.
        let mut mv: Map<Str, Vec<u64>> = Map::<Str, Vec<u64>>::new();
        for i in 0..kv.len() as u64 {
            let mut payload: Vec<u64> = Vec::new();
            payload.push(i);
            payload.push(i + 100);
            let idx: u64 = mv.ensure_str(&kv[i as usize], payload);
            assert_eq!(idx, i);
            let mut discard: Vec<u64> = Vec::new();
            discard.push(999);
            assert_eq!(mv.ensure_str(&kv[i as usize], discard), i);
            assert!(
                mv.values_view()[i as usize].len() == 2 && mv.values_view()[i as usize][0] == i
            );
        }
        let mut md: Map<u64, Vec<u64>> = Map::<u64, Vec<u64>>::with_capacity(40);
        for i in 0..40u64 {
            let slot: u64 = md.ensure_default(i);
            assert_eq!(slot, i);
            md.push_at(slot, i * 3);
            assert_eq!(md.ensure_default(i), i);
            assert_eq!(md.values_view()[slot as usize].len() as u64, 1);
        }
        md.push_entry(99, 10);
        md.push_entry(99, 20);
        let s99: u64 = md.index_of_opt(&99).unwrap_or(999);
        assert_eq!(
            (match md.pop_at(s99) {
                Ok(v) => v,
                Err(NotFound {}) => 0,
            }),
            20
        );
        assert_eq!(
            (match md.pop_at(s99) {
                Ok(v) => v,
                Err(NotFound {}) => 0,
            }),
            10
        );
        assert!(
            (match 'try_213: {
                let _ = match md.pop_at(s99) {
                    Ok(v) => v,
                    Err(e) => break 'try_213 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(NotFound {}) => true,
            })
        );
        // Resize boundaries (0, 1, 11, 12, 13, 23, 24, 25, 95, 96, 97) + take_or / take_or_default.
        let mut mb: Map<u64, u64> = Map::<u64, u64>::new();
        assert!(mb.take_or(&1, 77) == 77 && mb.take_or_default(&1) == 0);
        for i in 0..100u64 {
            assert_eq!(mb.ensure(i, i * 5), i);
            assert_eq!(mb.len(), i + 1);
        }
        assert!(mb.take_or(&50, 0) == 250 && mb.take_or(&50, 88) == 88);
        assert!(mb.take_or_default(&12) == 60 && mb.take_or_default(&12) == 0);
        // Zero-sized values & keys: Map<u64, ()>, Map<str, ()>, Map<ZstMapKey, ZstMapKey>, Set<ZstMapKey>.
        let mut mu: Map<u64, ()> = Map::<u64, ()>::new();
        for i in 0..64u64 {
            assert_eq!(mu.ensure(i, ()), i);
        }
        assert!(matches!(mu.replace(32, ()), Some(_)));
        assert!(matches!(mu.replace(999, ()), None));
        assert!(matches!(mu.remove(&32), Some(_)) && matches!(mu.shift_remove(&0), Some(_)));
        rt::sure(mu.retain(|&k, &_v| -> Result<_, std::convert::Infallible> { Ok((k & 1) == 0) }));
        assert_eq!(mu.len(), 30);
        let mut mz: Map<ZstMapKey, ZstMapKey> = Map::<ZstMapKey, ZstMapKey>::new();
        assert_eq!(mz.ensure(ZstMapKey {}, ZstMapKey {}), 0);
        assert_eq!(mz.ensure_default(ZstMapKey {}), 0);
        assert!(mz.len() == 1 && text::show(&mz) == "[Zst: Zst]");
        assert!(matches!(mz.replace(ZstMapKey {}, ZstMapKey {}), Some(_)));
        assert!(matches!(mz.remove(&ZstMapKey {}), Some(_)) && mz.is_empty());
        let mut sz: Set<ZstMapKey> = Set::<ZstMapKey>::new();
        assert!(sz.insert(ZstMapKey {}) && !sz.insert(ZstMapKey {}) && sz.len() == 1);
        assert!(sz.remove(&ZstMapKey {}) && sz.is_empty());
        // Over-aligned @align(32) keys and values.
        let mut ma: Map<Align32Entry, Align32Entry> = Map::<Align32Entry, Align32Entry>::new();
        for i in 0..40u64 {
            let k: Align32Entry = Align32Entry {
                a: i,
                b: i * 2,
                c: i * 3,
                d: i * 4,
            };
            let v: Align32Entry = Align32Entry {
                a: i + 100,
                b: i,
                c: 0,
                d: 999,
            };
            assert_eq!(ma.ensure(k, v), i);
        }
        let hit32: Align32Entry = ma
            .get(&Align32Entry {
                a: 31,
                b: 62,
                c: 93,
                d: 124,
            })
            .unwrap_or_else(|_| Align32Entry {
                a: 0,
                b: 0,
                c: 0,
                d: 0,
            });
        assert!(ma.len() == 40 && hit32.a == 131 && hit32.d == 999);
        Ok(())
    });
}

#[test]
fn map_and_set_with_capacity_reserve_reject_sizes_map_max_load_before_allocating() {
    rt::testing::check(|| {
        let cap_exact: u64 = 0xE000_0000 + (now_ns() >> 63);
        let cap_5fff: u64 = 0x5fff_ffff_ffff_ffff + (now_ns() >> 63);
        let cap_max: u64 = u64::MAX - (now_ns() >> 63);
        let add_edge: u64 = 0xDFFF_FFFF + (now_ns() >> 63);
        expect_trap_msg("std.capacity_for", || {
            let _m: Map<u64, u64> = Map::<u64, u64>::with_capacity(cap_exact);
        });
        expect_trap_msg("std.capacity_for", || {
            let _m: Map<u64, u64> = Map::<u64, u64>::with_capacity(cap_5fff);
        });
        expect_trap_msg("std.capacity_for", || {
            let _m: Map<u64, u64> = Map::<u64, u64>::with_capacity(cap_max);
        });
        expect_trap_msg("std.capacity_for", || {
            let _s: Set<u64> = Set::<u64>::with_capacity(cap_exact);
        });
        expect_trap_msg("std.capacity_for", || {
            let mut m: Map<u64, u64> = Map::<u64, u64>::new();
            m.insert(1, 2);
            m.reserve(add_edge);
        });
        expect_trap_msg("std.capacity_for", || {
            let mut m: Map<u64, u64> = Map::<u64, u64>::new();
            m.insert(1, 2);
            m.reserve(cap_max);
        });
        Ok(())
    });
}

/// The key entry `i` takes under `prefix`.
pub(crate) fn overflow_key(prefix: &str, i: u64) -> Str {
    let mut k: Str = Str::new();
    k.push_str(prefix);
    rt::Piece::put(&i, &mut k);
    k
}

/// Key prefixes driving each `insert_str_view` length path: 2..=5 bytes (cold below 4, then the
/// 4..=7 path), 5..=8 (both inline paths), and past 16 (cold).
pub(crate) fn overflow_prefixes() -> Vec<Str> {
    vec![
        Str::lit("k"),
        Str::lit("key_"),
        Str::lit("a_long_cold_path_prefix_"),
    ]
}

/// 1500 keys under `prefix`, entry `i` holding `i`: 2048 slots filled to 73%, just under the 75%
/// that rebuilds, so some home groups are full and the keys that hashed to them live in a later group.
pub(crate) fn overflow_map(prefix: &str) -> Map<Str, u64> {
    let mut m: Map<Str, u64> = Map::<Str, u64>::new();
    for i in 0u64..1500 {
        let k: Str = overflow_key(prefix, i);
        m.insert(k, i);
    }
    m
}

/// Whether every key of `m` is stored once.
pub(crate) fn keys_unique(m: &Map<Str, u64>) -> bool {
    let mut seen: Map<Str, u64> = Map::<Str, u64>::new();
    for k in m.keys_view().iter() {
        let before: u64 = seen.len();
        let _ = seen.ensure_str(k, 0);
        if seen.len() != before + 1 {
            return false;
        }
    }
    true
}

/// `insert_str_view` overwrites a key stored past its full home group, where no `h2` byte matches
/// it: before the fix the inline paths handed it to an insert-if-absent helper, which found the key
/// and kept the old value.
#[test]
fn insert_str_view_overwrites_a_key_stored_past_its_full_home_group() {
    rt::testing::check(|| {
        for prefix in overflow_prefixes().iter() {
            let mut m: Map<Str, u64> = overflow_map(prefix);
            assert!(m.len() == 1500 && m.capacity() == 2048);
            for i in 0u64..1500 {
                let k: Str = overflow_key(prefix, i);
                m.insert_str_view(&k, i + 10000);
            }
            assert!(m.len() == 1500 && keys_unique(&m));
            for i in 0u64..1500 {
                let k: Str = overflow_key(prefix, i);
                assert_eq!(m.get_str(&k).unwrap_or(0), i + 10000);
            }
        }
        Ok(())
    });
}

/// The same overwrite once removing every second key has left tombstones in the full home groups
/// (`TOMB_BIT` set): the key is found in its overflow group, overwritten there, and never placed a
/// second time into a home tombstone.
#[test]
fn insert_str_view_overwrites_a_key_stored_past_a_home_group_holding_tombstones() {
    rt::testing::check(|| {
        for prefix in overflow_prefixes().iter() {
            let mut m: Map<Str, u64> = overflow_map(prefix);
            assert!(m.len() == 1500 && m.capacity() == 2048);
            for i in 0u64..1500 {
                if i % 2 == 0 {
                    let k: Str = overflow_key(prefix, i);
                    assert!(m.remove(&k) == Some(i));
                }
            }
            assert_eq!(m.len(), 750);
            for i in 0u64..1500 {
                if i % 2 == 1 {
                    let k: Str = overflow_key(prefix, i);
                    m.insert_str_view(&k, i + 20000);
                }
            }
            assert!(m.len() == 750 && keys_unique(&m));
            for i in 0u64..1500 {
                let k: Str = overflow_key(prefix, i);
                if i % 2 == 1 {
                    assert_eq!(m.get_str(&k).unwrap_or(0), i + 20000);
                } else {
                    assert!(!m.contains_str(&k));
                }
            }
        }
        Ok(())
    });
}

/// Owned affine value holding a heap `Vec<str>` to prove `update_or_insert`, `modify`,
/// `for_each_mut`, and `into_entries` move or mutate it in place without cloning.
#[derive(Debug)]
pub struct MapBucket {
    pub total: u64,
    pub items: Vec<Str>,
}

#[test]
fn map_get_or_insert_with_update_or_insert_and_modify_cover_hits_misses_tombstones_and_rehash_boundaries()
 {
    rt::testing::check(|| {
        // get_or_insert_with: lazy on hit, inserts on miss across rehash boundaries.
        let mut gm: Map<Str, u64> = Map::<Str, u64>::new();
        let mut made_g: u64 = 0;
        for i in 0u64..80 {
            let k: Str = rt::text(&[&"g_", &i]);
            let v1: u64 = rt::sure(gm.get_or_insert_with(
                k.clone(),
                || -> Result<_, std::convert::Infallible> {
                    made_g += 1;
                    Ok(i * 3 + 1)
                },
            ));
            let v2: u64 = rt::sure(gm.get_or_insert_with(
                k,
                || -> Result<_, std::convert::Infallible> {
                    made_g += 1;
                    Ok(999999)
                },
            ));
            assert!(v1 == i * 3 + 1 && v2 == i * 3 + 1);
        }
        assert!(gm.len() == 80 && made_g == 80);
        // update_or_insert on scalars: single-probe insert/increment across 12 -> 24 -> 48 -> 96 rehashes.
        let mut counts: Map<Str, u64> = Map::<Str, u64>::new();
        let mut make_calls: u64 = 0;
        let mut update_calls: u64 = 0;
        for round in 0u64..3 {
            for i in 0u64..100 {
                let k: Str = rt::text(&[&"k_", &i]);
                let idx: u64 = rt::sure(counts.update_or_insert(
                    k,
                    || -> Result<_, std::convert::Infallible> {
                        make_calls += 1;
                        Ok(1)
                    },
                    |v| {
                        update_calls += 1;
                        *v += 1;
                        Ok(())
                    },
                ));
                assert_eq!(idx, i);
            }
            assert!(counts.len() == 100 && round < 3);
        }
        assert!(make_calls == 100 && update_calls == 200);
        for i in 0u64..100 {
            assert_eq!(counts.get(&rt::text(&[&"k_", &i])).unwrap_or(0), 3);
        }
        // Tombstone reuse + re-insertion via update_or_insert and modify.
        for i in 0u64..50 {
            assert!(counts.remove(&rt::text(&[&"k_", &i])) == Some(3));
        }
        assert_eq!(counts.len(), 50);
        assert!(!rt::sure(counts.modify(
            &Str::lit("k_0"),
            |v| -> Result<_, std::convert::Infallible> {
                *v = 777;
                Ok(())
            }
        )));
        assert!(rt::sure(counts.modify(
            &Str::lit("k_50"),
            |v| -> Result<_, std::convert::Infallible> {
                *v += 10;
                Ok(())
            }
        )));
        assert_eq!(counts.get(&Str::lit("k_50")).unwrap_or(0), 13);
        for i in 0u64..50 {
            let _ = rt::sure(counts.update_or_insert(
                rt::text(&[&"k_", &i]),
                || -> Result<_, std::convert::Infallible> { Ok(100 + i) },
                |v| {
                    *v += 9999;
                    Ok(())
                },
            ));
        }
        assert_eq!(counts.len(), 100);
        for i in 0u64..50 {
            assert_eq!(counts.get(&rt::text(&[&"k_", &i])).unwrap_or(0), 100 + i);
        }
        // Non-Clone owned container values mutated in place (zero Clone bound, poison-safe).
        let mut buckets: Map<u64, MapBucket> = Map::<u64, MapBucket>::new();
        for i in 0u64..40 {
            let bkey: u64 = i % 10;
            let _ = rt::sure(buckets.update_or_insert(
                bkey,
                || -> Result<_, std::convert::Infallible> {
                    Ok(MapBucket {
                        total: i,
                        items: vec![rt::text(&[&"it_", &i])],
                    })
                },
                |b: &mut MapBucket| {
                    b.total += i;
                    b.items.push(rt::text(&[&"it_", &i]));
                    Ok(())
                },
            ));
        }
        assert_eq!(buckets.len(), 10);
        let mut touched: u64 = 0;
        assert!(rt::sure(buckets.modify(
            &3,
            |b: &mut MapBucket| -> Result<_, std::convert::Infallible> {
                touched = b.items.len() as u64;
                b.total += 1000;
                b.items.push(Str::lit("extra"));
                Ok(())
            }
        )));
        assert_eq!(touched, 4);
        assert!(!rt::sure(buckets.modify(
            &999,
            |b: &mut MapBucket| -> Result<_, std::convert::Infallible> {
                b.total = 0;
                Ok(())
            }
        )));
        let bi: u64 = buckets.index_of(&3)?;
        let vs = buckets.values_view();
        assert_eq!(vs[bi as usize].total, 3 + 13 + 23 + 33 + 1000);
        assert!(vs[bi as usize].items.len() == 5 && vs[bi as usize].items[4] == "extra");
        Ok(())
    });
}

pub(crate) fn map_const_vm_probe() -> u64 {
    let mut m: Map<Str, u64> = Map::<Str, u64>::with_capacity(16);
    m.insert(Str::lit("alpha"), 10);
    let p1: u64 = m.put(Str::lit("beta"), 20);
    let p2: u64 = m.ensure(Str::lit("gamma"), 30);
    m.insert(Str::lit("alpha"), 15);
    m.get(&Str::lit("alpha")).unwrap_or(0)
        + m.get(&Str::lit("beta")).unwrap_or(0)
        + m.get(&Str::lit("gamma")).unwrap_or(0)
        + p1 * 100
        + p2 * 1000
}

pub(crate) static MAP_CONST_VM_OK: std::sync::LazyLock<u64> =
    std::sync::LazyLock::new(|| map_const_vm_probe());

#[test]
fn map_256k_slot_87_5_load_tier_home_group_placement_and_single_match_hash_lo_collision_filters() {
    rt::testing::check(|| {
        assert_eq!((*MAP_CONST_VM_OK), 2165);
        // Tier boundary: 75% below 262,144 slots (131,072 * 3/4 = 98,304) and 87.5% at >= 262,144 slots (262,144 * 7/8 = 229,376).
        let t_lo: Map<u64, u64> = Map::<u64, u64>::with_capacity(98303);
        let t_mid: Map<u64, u64> = Map::<u64, u64>::with_capacity(98304);
        let t_200k: Map<u64, u64> = Map::<u64, u64>::with_capacity(200000);
        let t_edge: Map<u64, u64> = Map::<u64, u64>::with_capacity(229375);
        let t_next: Map<u64, u64> = Map::<u64, u64>::with_capacity(229376);
        assert_eq!(t_lo.capacity(), 131072);
        assert_eq!(t_mid.capacity(), 262144);
        assert_eq!(t_200k.capacity(), 262144);
        assert_eq!(t_edge.capacity(), 262144);
        assert_eq!(t_next.capacity(), 524288);
        // Crafted keys sharing home group g2 = 2 and h2 = 0x2D:
        // b0 & b1 differ in hash_lo (inline single-match filter), b0 & b2 share hash_lo (slow-path eq).
        let b0: u64 = 0x66a9c77a00000000;
        let b1: u64 = 0xbb8d847a00000000;
        let b2: u64 = 0xbdd526617a54e3bd;
        let mut cm: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(64);
        assert_eq!(cm.capacity(), 128);
        cm.insert(CollideKey { id: 1, bucket: b0 }, 10);
        // Single h2 match in home group with distinct hash_lo -> fast inline home placement.
        cm.insert(CollideKey { id: 2, bucket: b1 }, 20);
        // Overwrite and multi-match h2 + matching hash_lo collisions across insert, put, ensure, and get.
        cm.insert(CollideKey { id: 1, bucket: b0 }, 11);
        assert_eq!(cm.put(CollideKey { id: 3, bucket: b2 }, 30), 2);
        assert_eq!(cm.put(CollideKey { id: 2, bucket: b1 }, 22), 1);
        assert_eq!(cm.ensure(CollideKey { id: 3, bucket: b2 }, 999), 2);
        assert_eq!(cm.ensure(CollideKey { id: 4, bucket: b0 }, 40), 3);
        for lane in 5..22u64 {
            let pos: u64 = cm.put(
                CollideKey {
                    id: lane,
                    bucket: b1,
                },
                lane * 100,
            );
            assert_eq!(pos, lane - 1);
        }
        assert_eq!(cm.len(), 21);
        assert_eq!(cm.get(&CollideKey { id: 1, bucket: b0 }).unwrap_or(0), 11);
        assert_eq!(cm.get(&CollideKey { id: 2, bucket: b1 }).unwrap_or(0), 22);
        assert_eq!(cm.get(&CollideKey { id: 3, bucket: b2 }).unwrap_or(0), 30);
        assert_eq!(cm.get(&CollideKey { id: 4, bucket: b0 }).unwrap_or(0), 40);
        for lane in 5..22u64 {
            assert_eq!(
                cm.get(&CollideKey {
                    id: lane,
                    bucket: b1
                })
                .unwrap_or(0),
                lane * 100
            );
        }
        Ok(())
    });
}

#[test]
fn map_for_each_borrows_every_entry_in_entry_order_and_allocates_nothing_for_empty_single_and_multi_entry_maps()
 {
    rt::testing::check(|| {
        let empty: Map<Str, u64> = Map::<Str, u64>::new();
        check_mt_for_each_empty_zero_alloc(&empty);
        let mut one: Map<u64, u64> = Map::<u64, u64>::new();
        one.insert(7, 70);
        check_mt_for_each_one_zero_alloc(&one);
        let mut m: Map<u64, u64> = Map::<u64, u64>::new();
        m.insert(1, 10);
        m.insert(2, 20);
        m.insert(3, 30);
        check_mt_for_each_multi_zero_alloc(&m);
        let mut words: Map<Str, Str> = Map::<Str, Str>::new();
        words.insert(Str::lit("a"), Str::lit("alpha"));
        words.insert(Str::lit("b"), Str::lit("beta"));
        words.insert(Str::lit("c"), Str::lit("gamma"));
        let mut joined: Str = Str::new();
        rt::sure(
            words.for_each(|k: &Str, v: &Str| -> Result<_, std::convert::Infallible> {
                if !joined.is_empty() {
                    joined.push_str(",");
                }
                joined.push_str(k);
                joined.push_str("=");
                joined.push_str(v);
                Ok(())
            }),
        );
        assert_eq!(&*joined, "a=alpha,b=beta,c=gamma");
        Ok(())
    });
}

#[test]
fn map_for_each_lends_non_clone_owned_struct_values_without_copying_them() {
    rt::testing::check(|| {
        let mut buckets: Map<u64, MapBucket> = Map::<u64, MapBucket>::new();
        buckets.insert(
            4,
            MapBucket {
                total: 40,
                items: vec![Str::lit("it_4")],
            },
        );
        buckets.insert(
            9,
            MapBucket {
                total: 90,
                items: vec![Str::lit("it_9"), Str::lit("it_99")],
            },
        );
        check_mt_for_each_buckets_zero_alloc(&buckets);
        Ok(())
    });
}

#[test]
fn map_for_each_mut_lends_each_scalar_value_in_place_in_entry_order_with_zero_heap_allocations() {
    rt::testing::check(|| {
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        m.insert(Str::lit("a"), 1);
        m.insert(Str::lit("b"), 2);
        m.insert(Str::lit("c"), 3);
        let (key_bytes, order_hash) = mt_for_each_mut_zero_alloc(&mut m);
        assert_eq!(key_bytes, 3);
        assert_eq!(order_hash, (97 * 257 + 98) * 257 + 99);
        assert!(
            m.get(&Str::lit("a")).unwrap_or(0) == 11
                && m.get(&Str::lit("b")).unwrap_or(0) == 12
                && m.get(&Str::lit("c")).unwrap_or(0) == 13
        );
        Ok(())
    });
}

#[test]
fn map_for_each_mut_edits_non_clone_owned_struct_values_in_place_and_keeps_keys_findable() {
    rt::testing::check(|| {
        let mut buckets: Map<u64, MapBucket> = Map::<u64, MapBucket>::new();
        buckets.insert(
            1,
            MapBucket {
                total: 10,
                items: vec![Str::lit("it_1")],
            },
        );
        buckets.insert(
            2,
            MapBucket {
                total: 20,
                items: vec![Str::lit("it_2")],
            },
        );
        rt::sure(buckets.for_each_mut(
            |&k, b: &mut MapBucket| -> Result<_, std::convert::Infallible> {
                b.total += k;
                b.items.push(Str::lit("x"));
                Ok(())
            },
        ));
        let i1: u64 = buckets.index_of(&1)?;
        let i2: u64 = buckets.index_of(&2)?;
        let vs = buckets.values_view();
        assert!(
            vs[i1 as usize].total == 11
                && vs[i1 as usize].items.len() == 2
                && vs[i1 as usize].items[1] == "x"
        );
        assert!(
            vs[i2 as usize].total == 22
                && vs[i2 as usize].items.len() == 2
                && vs[i2 as usize].items[1] == "x"
        );
        assert!(buckets.len() == 2 && buckets.contains(&1) && buckets.contains(&2));
        Ok(())
    });
}

#[test]
fn map_values_view_mut_edits_every_value_in_place_with_zero_heap_allocations_and_no_key_changes() {
    rt::testing::check(|| {
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        m.insert(Str::lit("a"), 1);
        m.insert(Str::lit("b"), 2);
        m.insert(Str::lit("c"), 3);
        check_mt_values_view_mut_zero_alloc(&mut m);
        assert_eq!(m.get(&Str::lit("a")).unwrap_or(0), 100);
        assert_eq!(m.get(&Str::lit("b")).unwrap_or(0), 200);
        assert_eq!(m.get(&Str::lit("c")).unwrap_or(0), 300);
        let ks: Vec<Str> = m.keys();
        assert!(ks.len() == 3 && ks[0] == "a" && ks[1] == "b" && ks[2] == "c");
        assert_eq!(m.index_of(&Str::lit("b"))?, 1);
        Ok(())
    });
}

#[test]
fn map_entries_clones_owned_pairs_in_entry_order_for_empty_single_and_multi_entry_maps() {
    rt::testing::check(|| {
        let empty: Map<Str, Str> = Map::<Str, Str>::new();
        let ze: Vec<(Str, Str)> = empty.entries();
        assert_eq!(ze.len() as u64, 0);
        let mut one: Map<Str, Str> = Map::<Str, Str>::new();
        one.insert(Str::lit("one"), Str::lit("first"));
        let oe: Vec<(Str, Str)> = one.entries();
        assert!(oe.len() == 1 && oe[0].0 == "one" && oe[0].1 == "first");
        let mut m: Map<Str, Str> = Map::<Str, Str>::new();
        m.insert(Str::lit("a"), Str::lit("alpha"));
        m.insert(Str::lit("b"), Str::lit("beta"));
        m.insert(Str::lit("c"), Str::lit("gamma"));
        let es: Vec<(Str, Str)> = m.entries();
        assert_eq!(es.len() as u64, 3);
        assert!(es[0].0 == "a" && es[0].1 == "alpha");
        assert!(es[1].0 == "b" && es[1].1 == "beta");
        assert!(es[2].0 == "c" && es[2].1 == "gamma");
        m.insert(Str::lit("d"), Str::lit("delta"));
        assert!(
            es.len() == 3
                && m.get(&Str::lit("d")).unwrap_or_default() == "delta"
                && m.get(&Str::lit("a")).unwrap_or_default() == "alpha"
        );
        Ok(())
    });
}

#[test]
fn map_into_entries_moves_every_non_clone_pair_out_in_entry_order() {
    rt::testing::check(|| {
        let mut m: Map<u64, MapBucket> = Map::<u64, MapBucket>::new();
        m.insert(
            10,
            MapBucket {
                total: 1,
                items: vec![Str::lit("t1")],
            },
        );
        m.insert(
            20,
            MapBucket {
                total: 2,
                items: vec![Str::lit("t2"), Str::lit("t22")],
            },
        );
        m.insert(
            30,
            MapBucket {
                total: 3,
                items: vec![Str::lit("t3")],
            },
        );
        let es: Vec<(u64, MapBucket)> = Map::into_entries(m);
        assert_eq!(es.len() as u64, 3);
        assert!(es[0].0 == 10 && es[0].1.total == 1 && es[0].1.items[0] == "t1");
        assert!(es[1].0 == 20 && es[1].1.total == 2 && es[1].1.items[1] == "t22");
        assert!(es[2].0 == 30 && es[2].1.total == 3 && es[2].1.items[0] == "t3");
        Ok(())
    });
}

#[test]
fn map_into_entries_moves_owned_struct_keys_and_values_without_clone_on_either_side() {
    rt::testing::check(|| {
        let mut mk: Map<OwnedMapKey, OwnedMapVal> = Map::<OwnedMapKey, OwnedMapVal>::new();
        mk.insert(
            OwnedMapKey {
                id: 1,
                tag: Str::lit("k1"),
            },
            OwnedMapVal {
                score: 11,
                note: Str::lit("n1"),
            },
        );
        mk.insert(
            OwnedMapKey {
                id: 2,
                tag: Str::lit("k2"),
            },
            OwnedMapVal {
                score: 22,
                note: Str::lit("n2"),
            },
        );
        let es: Vec<(OwnedMapKey, OwnedMapVal)> = Map::into_entries(mk);
        assert_eq!(es.len() as u64, 2);
        assert!(
            es[0].0.id == 1 && es[0].0.tag == "k1" && es[0].1.score == 11 && es[0].1.note == "n1"
        );
        assert!(
            es[1].0.id == 2 && es[1].0.tag == "k2" && es[1].1.score == 22 && es[1].1.note == "n2"
        );
        Ok(())
    });
}

#[test]
fn map_into_entries_answers_an_empty_vector_for_an_empty_and_a_single_entry_map() {
    rt::testing::check(|| {
        let empty: Map<u64, MapBucket> = Map::<u64, MapBucket>::new();
        let ze: Vec<(u64, MapBucket)> = Map::into_entries(empty);
        assert_eq!(ze.len() as u64, 0);
        let mut one: Map<u64, MapBucket> = Map::<u64, MapBucket>::new();
        one.insert(
            5,
            MapBucket {
                total: 50,
                items: vec![Str::lit("solo")],
            },
        );
        let oe: Vec<(u64, MapBucket)> = Map::into_entries(one);
        assert!(oe.len() == 1 && oe[0].0 == 5 && oe[0].1.total == 50 && oe[0].1.items[0] == "solo");
        Ok(())
    });
}

/// Heap text that is not a static literal, so a clone of it costs one heap block.
pub(crate) fn owned_text(s: &str) -> Str {
    let mut out: Str = text::with_capacity(s.len() as u64 + 1);
    out.push_str(s);
    out
}

#[test]
fn map_get_view_copies_nothing_and_map_get_cloned_clones_on_a_hit_each_answering_none_on_a_miss() {
    rt::testing::check(|| {
        // Longer than the inline SSO limit, so the stored value and its clone own heap blocks.
        let mut m: Map<Str, Str> = Map::<Str, Str>::new();
        m.insert(Str::lit("a"), owned_text("alpha-0123456789abcdefghij"));
        let a0 = heap_allocs();
        assert!(
            (match m.get_view(&Str::lit("a")) {
                Some(v) => v == "alpha-0123456789abcdefghij" && v.len() == 26,
                None => false,
            })
        );
        assert!(matches!(m.get_view(&Str::lit("missing")), None));
        assert_eq!(heap_allocs(), a0);
        let a1 = heap_allocs();
        assert!(matches!(m.get_cloned(&Str::lit("missing")), None));
        assert!(matches!(m.get_cloned_str("missing"), None));
        assert_eq!(heap_allocs(), a1);
        let clone: Option<Str> = m.get_cloned(&Str::lit("a"));
        let by_key: Option<Str> = m.get_cloned_str("a");
        assert!(heap_allocs() > a1);
        match &clone {
            Some(v) => {
                assert!(v == "alpha-0123456789abcdefghij" && v.len() == 26);
            }
            None => {
                assert!(false);
            }
        }
        match by_key {
            Some(v) => {
                assert_eq!(&*v, "alpha-0123456789abcdefghij");
            }
            None => {
                assert!(false);
            }
        }
        // The clone owns its bytes: replacing the stored value leaves the copy intact.
        m.insert(Str::lit("a"), owned_text("ALPHA-0123456789abcdefghij"));
        match clone {
            Some(v) => {
                assert_eq!(&*v, "alpha-0123456789abcdefghij");
            }
            None => {
                assert!(false);
            }
        }
        match m.get_view(&Str::lit("a")) {
            Some(v) => {
                {
                    assert_eq!(AsRef::<str>::as_ref(&v), "ALPHA-0123456789abcdefghij");
                };
                Ok(())
            }
            None => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    });
}

#[test]
fn map_get_view_and_map_get_cloned_read_a_vec_value_without_copying_and_clone_it_when_asked() {
    rt::testing::check(|| {
        let mut m: Map<Str, Vec<u64>> = Map::<Str, Vec<u64>>::new();
        m.insert(Str::lit("items"), vec![3, 4]);
        let a0 = heap_allocs();
        assert!(
            (match m.get_view(&Str::lit("items")) {
                Some(v) => v.len() == 2 && v[1] == 4,
                None => false,
            })
        );
        assert!(matches!(m.get_view(&Str::lit("gone")), None));
        assert_eq!(heap_allocs(), a0);
        let a1 = heap_allocs();
        assert!(matches!(m.get_cloned(&Str::lit("gone")), None));
        assert_eq!(heap_allocs(), a1);
        let copy: Option<Vec<u64>> = m.get_cloned(&Str::lit("items"));
        assert!(heap_allocs() > a1);
        match &copy {
            Some(v) => {
                assert!(v.len() == 2 && v[0] == 3);
            }
            None => {
                assert!(false);
            }
        }
        m.insert(Str::lit("items"), vec![9]);
        match copy {
            Some(v) => {
                {
                    assert!(v.len() == 2 && v[1] == 4);
                };
                Ok(())
            }
            None => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SmallCollideKey {
    pub id: u64,
}

impl PartialEq for SmallCollideKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for SmallCollideKey {}

impl Hash for SmallCollideKey {
    fn hash(&self) -> u64 {
        7
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TinyCollideKey {
    pub id: u32,
}

impl PartialEq for TinyCollideKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for TinyCollideKey {}

impl Hash for TinyCollideKey {
    fn hash(&self) -> u64 {
        19
    }
}

pub(crate) fn map_const_vm_compact_probe() -> u64 {
    let mut m: Map<u64, u64> = Map::<u64, u64>::with_capacity(16);
    m.insert(1, 10);
    m.insert(2, 20);
    let _ = m.remove(&1);
    let a: u64 = m.get(&1).unwrap_or(100);
    let b: u64 = m.get(&2).unwrap_or(0);
    let mut c: Map<SmallCollideKey, u64> = Map::<SmallCollideKey, u64>::with_capacity(16);
    c.insert(SmallCollideKey { id: 1 }, 3);
    c.insert(SmallCollideKey { id: 2 }, 5);
    c.insert(SmallCollideKey { id: 3 }, 7);
    a + b
        + c.get(&SmallCollideKey { id: 3 }).unwrap_or(0)
        + c.index_of_opt(&SmallCollideKey { id: 2 }).unwrap_or(99)
}

pub(crate) static MAP_CONST_VM_COMPACT_OK: std::sync::LazyLock<u64> =
    std::sync::LazyLock::new(|| map_const_vm_compact_probe());

#[test]
fn map_compact_key_seek_slow_inline_handles_collisions_multi_group_overflow_tombstones_and_const_vm()
 {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<TinyCollideKey>() as u64, 4);
        assert_eq!(std::mem::size_of::<SmallCollideKey>() as u64, 8);
        assert_eq!(std::mem::size_of::<CollideKey>() as u64, 16);
        assert_eq!((*MAP_CONST_VM_COMPACT_OK), 128);
        // 8-byte colliding keys fill >1 16-slot group and wrap, covering seek_slow_inline via both get and seek.
        let mut sm: Map<SmallCollideKey, u64> = Map::<SmallCollideKey, u64>::with_capacity(24);
        for i in 0..22u64 {
            sm.insert(SmallCollideKey { id: i }, i * 10 + 3);
        }
        for i in 0..22u64 {
            let k: SmallCollideKey = SmallCollideKey { id: i };
            assert_eq!(sm.get(&k).unwrap_or(0), i * 10 + 3);
            assert!(sm.lookup(&k) == Some(i * 10 + 3));
            assert!(sm.index_of_opt(&k) == Some(i));
            assert!(sm.contains(&k));
        }
        let sm_miss: SmallCollideKey = SmallCollideKey { id: 99 };
        assert!(
            (match 'try_238: {
                let _ = match sm.get(&sm_miss) {
                    Ok(v) => v,
                    Err(e) => break 'try_238 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(NotFound {}) => true,
            })
        );
        assert!(matches!(sm.index_of_opt(&sm_miss), None));
        assert!(!sm.contains(&sm_miss));
        // Leave tombstones across the home group, verify overflow entries stay reachable, then re-insert.
        for i in 0..6u64 {
            assert!(sm.remove(&SmallCollideKey { id: i }) == Some(i * 10 + 3));
        }
        for i in 0..6u64 {
            assert!(!sm.contains(&SmallCollideKey { id: i }));
            assert!(
                (match 'try_241: {
                    let _ = match sm.get(&SmallCollideKey { id: i }) {
                        Ok(v) => v,
                        Err(e) => break 'try_241 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(NotFound {}) => true,
                })
            );
        }
        for i in 6..22u64 {
            let k: SmallCollideKey = SmallCollideKey { id: i };
            assert_eq!(sm.get(&k).unwrap_or(0), i * 10 + 3);
            assert!(sm.contains(&k));
        }
        assert!(
            (match 'try_243: {
                let _ = match sm.get(&sm_miss) {
                    Ok(v) => v,
                    Err(e) => break 'try_243 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(NotFound {}) => true,
            })
        );
        sm.insert(SmallCollideKey { id: 0 }, 777);
        assert_eq!(sm.get(&SmallCollideKey { id: 0 }).unwrap_or(0), 777);
        // 4-byte colliding keys and 1-byte u8 keys also route through seek_slow_inline.
        let mut tm: Map<TinyCollideKey, u64> = Map::<TinyCollideKey, u64>::with_capacity(24);
        for i in 0u32..20 {
            tm.insert(TinyCollideKey { id: i }, i as u64 + 50);
        }
        assert!(tm.remove(&TinyCollideKey { id: 0 }) == Some(50));
        assert_eq!(tm.get(&TinyCollideKey { id: 19 }).unwrap_or(0), 69);
        assert!(matches!(tm.lookup(&TinyCollideKey { id: 0 }), None));
        let mut bm: Map<u8, u64> = Map::<u8, u64>::new();
        for i in 0u8..40 {
            bm.insert(i, i as u64 * 2);
        }
        assert_eq!(bm.get(&0).unwrap_or(999), 0);
        assert_eq!(bm.get(&39).unwrap_or(999), 78);
        assert!(matches!(bm.lookup(&200), None));
        Ok(())
    });
}

#[derive(Debug)]
pub(crate) struct AllocDefaultVal {
    pub items: Vec<u64>,
}

impl Default for AllocDefaultVal {
    fn default() -> AllocDefaultVal {
        let mut v: Vec<u64> = Vec::with_capacity(8);
        v.push(42);
        AllocDefaultVal { items: v }
    }
}

#[test]
fn map_ensure_default_skips_v_default_on_fast_path_full_table_and_collision_tombstone_hits() {
    rt::testing::check(|| {
        let mut m: Map<CollideKey, AllocDefaultVal> =
            Map::<CollideKey, AllocDefaultVal>::with_capacity(11);
        for i in 0..12u64 {
            let mut v: Vec<u64> = Vec::new();
            v.push(i);
            m.insert(
                CollideKey {
                    bucket: i * 17,
                    id: i,
                },
                AllocDefaultVal { items: v },
            );
        }
        // Full 16-slot table (growth_left == 0): fast-path home hit still skips V.default() with zero allocs.
        assert_eq!(m.capacity(), 16);
        let a0: u64 = heap_allocs();
        let h0: u64 = m.ensure_default(CollideKey { bucket: 0, id: 0 });
        assert!(heap_allocs() == a0 && m.values_view()[h0 as usize].items[0] == 0);
        // Collision + tombstone slow-path hit skips V.default(); tombstone-table miss invokes it once.
        let mut cm: Map<CollideKey, AllocDefaultVal> =
            Map::<CollideKey, AllocDefaultVal>::with_capacity(24);
        for i in 0..18u64 {
            let mut v: Vec<u64> = Vec::new();
            v.push(100 + i);
            assert_eq!(
                cm.put(
                    CollideKey { bucket: 7, id: i },
                    AllocDefaultVal { items: v }
                ),
                i
            );
        }
        let _ = cm.remove(&CollideKey { bucket: 7, id: 0 });
        let a1: u64 = heap_allocs();
        let hc: u64 = cm.ensure_default(CollideKey { bucket: 7, id: 17 });
        assert!(heap_allocs() == a1 && cm.values_view()[hc as usize].items[0] == 117);
        let a2: u64 = heap_allocs();
        let hm: u64 = cm.ensure_default(CollideKey {
            bucket: 999,
            id: 999,
        });
        assert!(heap_allocs() > a2 && cm.values_view()[hm as usize].items[0] == 42);
        let a3: u64 = heap_allocs();
        assert!(
            cm.ensure_default(CollideKey {
                bucket: 999,
                id: 999
            }) == hm
                && heap_allocs() == a3
        );
        // Non-full clean table: fast-path empty-home miss calls V.default() once; fast-path hit skips it.
        let mut fm: Map<u64, AllocDefaultVal> = Map::<u64, AllocDefaultVal>::with_capacity(16);
        let af0: u64 = heap_allocs();
        let hf: u64 = fm.ensure_default(1);
        assert!(heap_allocs() > af0 && fm.values_view()[hf as usize].items[0] == 42);
        let af1: u64 = heap_allocs();
        assert!(fm.ensure_default(1) == hf && heap_allocs() == af1);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeekTrapHash {
    pub x: u64,
}

impl Hash for SeekTrapHash {
    fn hash(&self) -> u64 {
        assert!(self.x != 999);
        self.x
    }
}

#[derive(Debug)]
pub struct OwnedSeekKey {
    pub label: Str,
}

impl PartialEq for OwnedSeekKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.label == other.label
    }
}
impl Eq for OwnedSeekKey {}

impl Hash for OwnedSeekKey {
    fn hash(&self) -> u64 {
        0x55AA_55AA
    }
}

pub fn seek_owned_zero_alloc(m: &Map<Str, u64>, k: &str) -> bool {
    let _budget = AllocBudget::new(0);
    m.contains(k)
        && matches!(m.get_view(k), Some(_))
        && (match 'try_248: {
            Ok((match m.get(k) {
                Ok(v) => v,
                Err(e) => break 'try_248 Err(e),
            }) == 42)
        } {
            Ok(v) => v,
            Err(NotFound {}) => false,
        })
}

pub fn seek_owned_collide_zero_alloc(m: &Map<OwnedSeekKey, u64>, k: &OwnedSeekKey) -> u64 {
    let _budget = AllocBudget::new(0);
    match m.get(k) {
        Ok(v) => v,
        Err(NotFound {}) => 0,
    }
}

pub fn seek_vec_zero_alloc(m: &Map<Vec<u8>, u64>, k: &Vec<u8>) -> bool {
    let _budget = AllocBudget::new(0);
    m.contains(k)
}

#[test]
fn seek_and_get_skip_hashing_on_pre_sized_or_cleared_maps_and_borrow_owned_keys_with_zero_allocs() {
    rt::testing::check(|| {
        let mut mt: Map<SeekTrapHash, u64> = Map::<SeekTrapHash, u64>::with_capacity(64);
        assert!(!mt.contains(&SeekTrapHash { x: 999 }));
        assert!(matches!(mt.get_cloned(&SeekTrapHash { x: 999 }), None));
        assert!(
            (match 'try_250: {
                match mt.get(&SeekTrapHash { x: 999 }) {
                    Ok(v) => v,
                    Err(e) => break 'try_250 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(NotFound {}) => false,
            }) == false
        );
        for i in 0..16u64 {
            mt.insert(SeekTrapHash { x: i }, i);
        }
        mt.clear();
        assert!(mt.capacity() >= 64);
        assert!(!mt.contains(&SeekTrapHash { x: 999 }));
        assert!(matches!(mt.get_view(&SeekTrapHash { x: 999 }), None));
        assert!(
            (match 'try_253: {
                match mt.get(&SeekTrapHash { x: 999 }) {
                    Ok(v) => v,
                    Err(e) => break 'try_253 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(NotFound {}) => false,
            }) == false
        );
        // Drained map via removals also short-circuits before hashing.
        mt.insert(SeekTrapHash { x: 1 }, 10);
        assert!(mt.remove(&SeekTrapHash { x: 1 }) == Some(10));
        assert!(!mt.contains(&SeekTrapHash { x: 999 }));
        let mut ms: Map<Str, u64> = Map::<Str, u64>::with_capacity(64);
        assert!(!ms.contains_bytes(b"abc") && matches!(ms.lookup_bytes(b"abc"), None));
        let mut k1: Str = Str::lit("heap-allocated-map-seek-key-longer-than-23-bytes-");
        k1.push_str("1");
        let mut k2: Str = Str::lit("heap-allocated-map-seek-key-longer-than-23-bytes-");
        k2.push_str("2");
        ms.insert(k1.clone(), 42);
        assert!(seek_owned_zero_alloc(&ms, &k1));
        assert!(!ms.contains(&k2));
        ms.clear();
        assert!(!ms.contains_bytes(b"abc") && matches!(ms.lookup_bytes(b"abc"), None));
        let mut mc: Map<OwnedSeekKey, u64> = Map::<OwnedSeekKey, u64>::with_capacity(32);
        for i in 0..20u64 {
            let s: Str = rt::text(&[&"colliding-heap-allocated-key-over-23-bytes-", &i]);
            mc.insert(OwnedSeekKey { label: s }, i + 1);
        }
        let probe: OwnedSeekKey = OwnedSeekKey {
            label: Str::lit("colliding-heap-allocated-key-over-23-bytes-19"),
        };
        assert_eq!(seek_owned_collide_zero_alloc(&mc, &probe), 20);
        let mut mv: Map<Vec<u8>, u64> = Map::<Vec<u8>, u64>::with_capacity(16);
        let v1: Vec<u8> = vec![1, 2, 3, 4, 5, 6, 7, 8];
        assert!(matches!(mv.index_of_slice_opt(&v1), None));
        mv.insert(rt::clone_vec(&v1), 99);
        assert!(seek_vec_zero_alloc(&mv, &v1));
        mv.clear();
        assert!(matches!(mv.index_of_slice_opt(&v1), None));
        // Map.get clones an owned Vec value once (no extra intermediate retain copy).
        let mut mg: Map<u64, Vec<u64>> = Map::<u64, Vec<u64>>::new();
        mg.insert(7, vec![10, 20, 30]);
        let a0: u64 = heap_allocs();
        let got: Vec<u64> = match mg.get(&7) {
            Ok(v) => v,
            Err(NotFound {}) => Vec::new(),
        };
        assert!(heap_allocs() == a0 + 1 && got.len() == 3 && got[2] == 30);
        Ok(())
    });
}

#[derive(Debug)]
pub(crate) struct WideMapVal {
    pub tag: u64,
    pub a: Vec<u64>,
    pub b: Vec<u64>,
    pub c: Vec<u64>,
    pub d: Vec<u64>,
    pub e: Vec<u64>,
}

pub(crate) fn wide_map_val(tag: u64) -> WideMapVal {
    WideMapVal {
        tag,
        a: vec![tag, tag + 1],
        b: vec![tag + 2],
        c: Vec::new(),
        d: vec![tag + 3, tag + 4, tag + 5],
        e: Vec::new(),
    }
}

pub(crate) fn wide_map_val_empty(tag: u64) -> WideMapVal {
    WideMapVal {
        tag,
        a: Vec::new(),
        b: Vec::new(),
        c: Vec::new(),
        d: Vec::new(),
        e: Vec::new(),
    }
}

#[test]
fn map_remove_inline_miss_fast_path_and_first_lane_slow_hit_handle_empty_cleared_collisions_overflow_and_tombstones()
 {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<WideMapVal>() as u64, 128);
        // Empty (unallocated, pre-sized, cleared, and drained) return None with zero allocations.
        let mut e_new: Map<u64, WideMapVal> = Map::<u64, WideMapVal>::new();
        let mut e_cap: Map<u64, WideMapVal> = Map::<u64, WideMapVal>::with_capacity(64);
        let mut e_clr: Map<u64, WideMapVal> = Map::<u64, WideMapVal>::new();
        e_clr.insert(1, wide_map_val(10));
        e_clr.insert(2, wide_map_val(20));
        e_clr.clear();
        let mut e_drain: Map<u64, WideMapVal> = Map::<u64, WideMapVal>::new();
        e_drain.insert(7, wide_map_val(70));
        match e_drain.remove(&7) {
            Some(v) => {
                assert!(v.tag == 70 && v.a.len() == 2 && v.d[2] == 75);
            }
            None => {
                assert!(false);
            }
        }
        check_mt_remove_empty_wide_zero_alloc(&mut e_new, &mut e_cap, &mut e_clr, &mut e_drain);
        // Same-bucket h2 collisions: first-lane hit, non-first-lane hit, and colliding miss.
        let mut cm: Map<CollideKey, WideMapVal> = Map::<CollideKey, WideMapVal>::with_capacity(16);
        for i in 0..4u64 {
            cm.insert(CollideKey { id: i, bucket: 7 }, wide_map_val(100 + i));
        }
        assert!(matches!(cm.remove(&CollideKey { id: 99, bucket: 7 }), None));
        assert!(matches!(
            cm.remove(&CollideKey {
                id: 99,
                bucket: 123
            }),
            None
        ));
        match cm.remove(&CollideKey { id: 0, bucket: 7 }) {
            Some(v) => {
                assert!(v.tag == 100 && v.b[0] == 102);
            }
            None => {
                assert!(false);
            }
        }
        match cm.remove(&CollideKey { id: 3, bucket: 7 }) {
            Some(v) => {
                assert!(v.tag == 103 && v.a[1] == 104);
            }
            None => {
                assert!(false);
            }
        }
        assert!(cm.len() == 2 && matches!(cm.remove(&CollideKey { id: 0, bucket: 7 }), None));
        assert!(matches!(cm.remove(&CollideKey { id: 3, bucket: 7 }), None));
        // Overflow past a fully tombstoned 16-slot home group: must probe past 0xFE lanes.
        let mut tm: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(20);
        for i in 0..20u64 {
            tm.insert(CollideKey { id: i, bucket: 0 }, i * 10);
        }
        for i in 0..16u64 {
            assert!(tm.remove(&CollideKey { id: i, bucket: 0 }) == Some(i * 10));
        }
        check_mt_remove_collide_zero_alloc(&mut tm);
        assert!(tm.len() == 2 && tm.get(&CollideKey { id: 17, bucket: 0 }).unwrap_or(0) == 170);
        assert_eq!(tm.get(&CollideKey { id: 19, bucket: 0 }).unwrap_or(0), 190);
        // ZST key and value.
        let mut zm: Map<ZstMapKey, ZstMapKey> = Map::<ZstMapKey, ZstMapKey>::new();
        assert!(matches!(zm.remove(&ZstMapKey {}), None));
        zm.insert(ZstMapKey {}, ZstMapKey {});
        assert!(
            matches!(zm.remove(&ZstMapKey {}), Some(_)) && matches!(zm.remove(&ZstMapKey {}), None)
        );
        Ok(())
    });
}

#[test]
fn map_replace_inline_miss_fast_path_inserts_cleanly_and_falls_back_on_tombstones_full_home_half_word_and_growth()
 {
    rt::testing::check(|| {
        // Empty (nw < 2) inserts via replace_slow, then subsequent hits replace in place.
        let mut m: Map<u64, WideMapVal> = Map::<u64, WideMapVal>::new();
        assert!(matches!(m.replace(1, wide_map_val_empty(11)), None));
        match m.replace(1, wide_map_val_empty(22)) {
            Some(prev) => {
                assert_eq!(prev.tag, 11);
            }
            None => {
                assert!(false);
            }
        }
        assert_eq!(m.len(), 1);
        // Pre-sized and cleared maps take the inline home-lane commit with zero heap allocations.
        let mut pm: Map<u64, WideMapVal> = Map::<u64, WideMapVal>::with_capacity(64);
        check_mt_replace_wide_64_pair_zero_alloc(&mut pm);
        pm.clear();
        check_mt_replace_wide_64_refill_zero_alloc(&mut pm);
        // Crosses growth_left == 0 and reindexes cleanly (16-slot table max_load is 12).
        let mut gm: Map<u64, u64> = Map::<u64, u64>::with_capacity(10);
        for i in 0..40u64 {
            assert!(matches!(gm.replace(i, i * 2), None));
        }
        assert_eq!(gm.len(), 40);
        for i in 0..40u64 {
            assert!(gm.replace(i, i * 2 + 1) == Some(i * 2));
        }
        // Full 8-lane home half-word falls back to replace_slow (sibling half-word / overflow).
        let mut hm: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(32);
        for i in 0..18u64 {
            assert!(matches!(
                hm.replace(CollideKey { id: i, bucket: 5 }, i),
                None
            ));
        }
        assert_eq!(hm.len(), 18);
        for i in 0..18u64 {
            assert!(hm.replace(CollideKey { id: i, bucket: 5 }, i + 50) == Some(i));
        }
        assert_eq!(hm.len(), 18);
        // With TOMB_BIT set, replace must probe past tombstones instead of inserting a duplicate.
        let mut tm: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(20);
        for i in 0..20u64 {
            tm.insert(CollideKey { id: i, bucket: 0 }, i);
        }
        for i in 0..16u64 {
            assert!(tm.remove(&CollideKey { id: i, bucket: 0 }) == Some(i));
        }
        assert!(tm.replace(CollideKey { id: 19, bucket: 0 }, 190) == Some(19));
        assert!(tm.len() == 4 && tm.get(&CollideKey { id: 19, bucket: 0 }).unwrap_or(0) == 190);
        assert!(matches!(
            tm.replace(CollideKey { id: 42, bucket: 0 }, 420),
            None
        ));
        assert!(tm.len() == 5 && tm.get(&CollideKey { id: 42, bucket: 0 }).unwrap_or(0) == 420);
        let mut seen19: u64 = 0;
        rt::sure(
            tm.for_each(|&k, &_v| -> Result<_, std::convert::Infallible> {
                {
                    if k.id == 19 {
                        seen19 += 1;
                    };
                    Ok(())
                }
            }),
        );
        assert_eq!(seen19, 1);
        // Removing from a non-full group refunds growth_left with TOMB_BIT clear; replace stays sound.
        let mut rm: Map<u64, u64> = Map::<u64, u64>::with_capacity(32);
        for i in 0..8u64 {
            rm.insert(i, i);
        }
        assert!(rm.remove(&3) == Some(3));
        assert!(matches!(rm.replace(3, 30), None));
        assert!(rm.replace(3, 31) == Some(30));
        assert_eq!(rm.len(), 8);
        // ZST key and value.
        let mut zm: Map<ZstMapKey, ZstMapKey> = Map::<ZstMapKey, ZstMapKey>::new();
        assert!(matches!(zm.replace(ZstMapKey {}, ZstMapKey {}), None));
        assert!(matches!(zm.replace(ZstMapKey {}, ZstMapKey {}), Some(_)) && zm.len() == 1);
        Ok(())
    });
}

#[test]
fn map_lookup_and_map_lookup_str_match_get_cloned_and_get_cloned_str() {
    rt::testing::check(|| {
        let mut m: Map<Str, Vec<u64>> = Map::<Str, Vec<u64>>::new();
        m.insert(Str::lit("k"), vec![4, 5]);
        let a0: u64 = heap_allocs();
        assert!(matches!(m.lookup(&Str::lit("missing")), None));
        assert!(matches!(m.lookup_str("missing"), None));
        assert!(matches!(m.get_cloned(&Str::lit("missing")), None));
        assert!(matches!(m.get_cloned_str("missing"), None));
        assert_eq!(heap_allocs(), a0);
        let a1: u64 = heap_allocs();
        let from_lookup: Option<Vec<u64>> = m.lookup(&Str::lit("k"));
        let from_lookup_str: Option<Vec<u64>> = m.lookup_str("k");
        let from_cloned: Option<Vec<u64>> = m.get_cloned(&Str::lit("k"));
        let from_cloned_str: Option<Vec<u64>> = m.get_cloned_str("k");
        assert!(heap_allocs() > a1);
        m.insert(Str::lit("k"), vec![9]);
        match from_lookup {
            Some(v) => {
                assert!(v.len() == 2 && v[0] == 4 && v[1] == 5);
            }
            None => {
                assert!(false);
            }
        }
        match from_lookup_str {
            Some(v) => {
                assert!(v.len() == 2 && v[0] == 4 && v[1] == 5);
            }
            None => {
                assert!(false);
            }
        }
        match from_cloned {
            Some(v) => {
                assert!(v.len() == 2 && v[0] == 4 && v[1] == 5);
            }
            None => {
                assert!(false);
            }
        }
        match from_cloned_str {
            Some(v) => {
                assert!(v.len() == 2 && v[0] == 4 && v[1] == 5);
            }
            None => {
                assert!(false);
            }
        }
        // Scalar key parity including removal.
        let mut mi: Map<u64, u64> = Map::<u64, u64>::new();
        assert!(mi.lookup(&7) == mi.get_cloned(&7) && matches!(mi.lookup(&7), None));
        mi.insert(7, 70);
        assert!(mi.lookup(&7) == Some(70) && mi.get_cloned(&7) == Some(70));
        let _ = mi.remove(&7);
        assert!(matches!(mi.lookup(&7), None) && matches!(mi.get_cloned(&7), None));
        Ok(())
    });
}

/// Exact-length key with a numeric head padded by `fill`: unique per `seed` once the numeric
/// head fits inside `len`.
pub(crate) fn mt_hash_reuse_pad_num(seed: u64, fill: &str, len: u64) -> Str {
    let mut s: Str = Str::new();
    rt::Piece::put(&seed, &mut s);
    while (s.len() as u64) < len {
        s.push_str(fill);
    }
    s
}

/// An absent key of exactly `len` bytes, disjoint from the present generator's `x` padding.
pub(crate) fn mt_hash_reuse_absent(len: u64, j: u64) -> Str {
    if len == 0 {
        return Str::new();
    }
    if len == 1 {
        let alpha: Str = Str::lit("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-_");
        let at: u64 = j % 54;
        return Str::from(&alpha[at as usize..(at + 1) as usize]);
    }
    mt_hash_reuse_pad_num(600 + j, "q", len)
}

/// Whether `get_str` on `m` raises `std.NotFound` for `key`.
pub(crate) fn mt_hash_reuse_misses(m: &Map<Str, u64>, key: &str) -> bool {
    match 'try_266: {
        let _ = match m.get_str(key) {
            Ok(v) => v,
            Err(e) => break 'try_266 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(NotFound {}) => true,
    }
}

/// Home group of `key` in `m` (an aligned 16-slot group spans two `u64` control words).
pub(crate) fn mt_hash_reuse_group(m: &Map<Str, u64>, key: &str) -> u64 {
    let mixed: u64 = Hash::hash(key)
        .wrapping_mul(0xd134_2543_de82_ef95)
        .rotate_right(32 as u32);
    (mixed & (m.ctrl.len() as u64 - 2)) >> 1u64
}

/// Whether all 16 control bytes of aligned group `g` are non-empty (no `0x80` empty byte; treats `0xFE` tombstones as non-empty).
pub(crate) fn mt_ctrl_group_full(m: &Map<Str, u64>, g: u64) -> bool {
    let w0: u64 = m.ctrl[(g * 2) as usize];
    let w1: u64 = m.ctrl[(g * 2 + 1) as usize];
    for b in 0..8u64 {
        if ((w0 >> (b * 8)) & 0xff) == 0x80 {
            return false;
        }
        if ((w1 >> (b * 8)) & 0xff) == 0x80 {
            return false;
        }
    }
    true
}

/// Whether aligned group `g` holds at least one `0xFE` tombstone byte.
pub(crate) fn mt_ctrl_group_has_tomb(m: &Map<Str, u64>, g: u64) -> bool {
    let w0: u64 = m.ctrl[(g * 2) as usize];
    let w1: u64 = m.ctrl[(g * 2 + 1) as usize];
    for b in 0..8u64 {
        if ((w0 >> (b * 8)) & 0xff) == 0xFE {
            return true;
        }
        if ((w1 >> (b * 8)) & 0xff) == 0xFE {
            return true;
        }
    }
    false
}

/// Whether `key` sits in its own aligned 16-slot home group in `m`.
pub(crate) fn mt_in_home_group(m: &Map<Str, u64>, key: &str) -> bool {
    let g: u64 = mt_hash_reuse_group(m, key);
    for lane in 0..16u64 {
        let w: u64 = m.ctrl[(g * 2 + (lane >> 3u64)) as usize];
        let b: u64 = (w >> ((lane & 7) * 8)) & 0xff;
        if b < 0x80 && m.keys[m.idx[(g * 16 + lane) as usize] as u64 as usize] == *key {
            return true;
        }
    }
    false
}

#[test]
fn map_get_str_reuses_hash_across_empty_short_4_16_long_colliding_and_tombstone_bearing_tables() {
    rt::testing::check(|| {
        let lens: Vec<u64> = vec![0, 1, 3, 4, 7, 8, 12, 16, 17, 24];
        let digits: Str = Str::lit("0123456789");
        // Empty map: every length misses through seek_str_slow's early table check.
        let em: Map<Str, u64> = Map::<Str, u64>::new();
        for &len in lens.iter() {
            let miss: Str = if len == 0 {
                Str::new()
            } else {
                mt_hash_reuse_absent(len, 100)
            };
            assert!(mt_hash_reuse_misses(&em, &miss));
            assert!(!em.contains_str(&miss));
        }
        // One-entry maps: the single hash path hits and the slow path reuses it on misses.
        for &len in lens.iter() {
            let mut om: Map<Str, u64> = Map::<Str, u64>::new();
            let present: Str = if len == 0 {
                Str::new()
            } else if len == 1 {
                Str::from(&digits[..1])
            } else {
                mt_hash_reuse_pad_num(100, "x", len)
            };
            om.insert(present.clone(), 7);
            assert_eq!(om.get_str(&present).unwrap_or(0), 7);
            assert!(om.contains_str(&present));
            if len == 0 {
                assert!(mt_hash_reuse_misses(&om, "x"));
            } else {
                let miss: Str = mt_hash_reuse_absent(len, 100);
                assert!(mt_hash_reuse_misses(&om, &miss));
                assert!(!om.contains_str(&miss));
            }
        }
        // Dense map: 1,500 keys across the listed lengths (1 empty + 10 single-byte + 289 swept +
        // 600 length-6 + 600 length-12) fill 73% of a 2,048-slot table (1,536 max load) so many of
        // aligned 16-slot home groups are full and keys hashing to them land in later groups, while
        // hash reuse covers both sides of the 4..=16 paths.
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        let mut keys: Vec<Str> = Vec::new();
        let mut vals: Vec<u64> = Vec::new();
        let empty_key: Str = Str::new();
        m.insert(empty_key.clone(), 1);
        keys.push(empty_key);
        vals.push(1);
        for j in 0..10u64 {
            let k1: Str = Str::from(&digits[j as usize..(j + 1) as usize]);
            let v1: u64 = 100000 + j + 1;
            m.insert(k1.clone(), v1);
            keys.push(k1);
            vals.push(v1);
        }
        for &len in [3u64, 4u64, 5u64, 7u64, 8u64, 12u64, 16u64, 17u64, 24u64].iter() {
            let cnt: u64 = if len == 24 { 49 } else { 30 };
            for j in 0..cnt {
                let k: Str = mt_hash_reuse_pad_num(100 + j, "x", len);
                let val: u64 = len * 100000 + 100 + j + 1;
                m.insert(k.clone(), val);
                keys.push(k);
                vals.push(val);
            }
        }
        for j in 0..600u64 {
            let k6: Str = mt_hash_reuse_pad_num(100 + j, "x", 6);
            let v6: u64 = 6 * 100000 + 1000 + j + 1;
            let k12: Str = mt_hash_reuse_pad_num(1000 + j, "x", 12);
            let v12: u64 = 12 * 100000 + 1000 + j + 1;
            if j % 2 == 0 {
                m.insert(k6.clone(), v6);
                keys.push(k6);
                vals.push(v6);
                m.insert(k12.clone(), v12);
                keys.push(k12);
                vals.push(v12);
            } else {
                m.insert(k12.clone(), v12);
                keys.push(k12);
                vals.push(v12);
                m.insert(k6.clone(), v6);
                keys.push(k6);
                vals.push(v6);
            }
        }
        assert!(m.len() == 1500 && keys.len() == 1500);
        assert!(m.capacity() == 2048 && m.ctrl.len() == 256);
        let groups: u64 = m.ctrl.len() as u64 >> 1u64;
        let mut full_groups: u64 = 0;
        for g in 0..groups {
            if mt_ctrl_group_full(&m, g) {
                full_groups += 1;
            }
        }
        assert!(full_groups > 0);
        let mut full6: u64 = 0;
        let mut full12: u64 = 0;
        for i in 0..keys.len() as u64 {
            let n: u64 = keys[i as usize].len() as u64;
            if n == 6 || n == 12 {
                let g: u64 = mt_hash_reuse_group(&m, &keys[i as usize]);
                if mt_ctrl_group_full(&m, g) {
                    if n == 6 {
                        full6 += 1;
                    } else {
                        full12 += 1;
                    }
                }
            }
        }
        assert!(full6 > 0 && full12 > 0);
        let mut off_home6: u64 = 0;
        let mut off_home12: u64 = 0;
        for i in 0..keys.len() as u64 {
            let n: u64 = keys[i as usize].len() as u64;
            if (n == 6 || n == 12) && !mt_in_home_group(&m, &keys[i as usize]) {
                if n == 6 {
                    off_home6 += 1;
                } else {
                    off_home12 += 1;
                }
            }
        }
        assert!(off_home6 > 0 && off_home12 > 0);
        for i in 0..keys.len() as u64 {
            assert_eq!(m.get_str(&keys[i as usize]).unwrap_or(0), vals[i as usize]);
        }
        let absent_lens: Vec<u64> = vec![1, 3, 4, 5, 6, 7, 8, 12, 16, 17, 20, 24];
        let mut absent_full6: u64 = 0;
        let mut absent_full12: u64 = 0;
        for &len in absent_lens.iter() {
            for j in 0..256u64 {
                let miss: Str = mt_hash_reuse_absent(len, j);
                assert!(mt_hash_reuse_misses(&m, &miss));
                assert!(!m.contains_str(&miss));
                if mt_ctrl_group_full(&m, mt_hash_reuse_group(&m, &miss)) {
                    if len == 6 {
                        absent_full6 += 1;
                    }
                    if len == 12 {
                        absent_full12 += 1;
                    }
                }
            }
        }
        assert!(absent_full6 > 0 && absent_full12 > 0);
        // Remove every other key: full groups become 0xFE tombstones and TOMB_BIT is set, then
        // re-check hits, removed keys, and absent keys (including the removed empty key and fresh
        // 4..=20B keys hashing into tombstone-bearing groups).
        for i in 0..keys.len() as u64 {
            if i % 2 == 0 {
                assert!(m.remove(&keys[i as usize]) == Some(vals[i as usize]));
            }
        }
        assert_eq!(m.len(), 750);
        assert!(m.growth_left >= 0x8000_0000_0000_0000);
        let mut surv_off6: u64 = 0;
        let mut surv_off12: u64 = 0;
        for i in 0..keys.len() as u64 {
            if i % 2 != 0 {
                let n: u64 = keys[i as usize].len() as u64;
                if (n == 6 || n == 12) && !mt_in_home_group(&m, &keys[i as usize]) {
                    if n == 6 {
                        surv_off6 += 1;
                    } else {
                        surv_off12 += 1;
                    }
                }
            }
        }
        assert!(surv_off6 > 0 && surv_off12 > 0);
        let mut tomb_groups: u64 = 0;
        for g in 0..groups {
            if mt_ctrl_group_has_tomb(&m, g) {
                tomb_groups += 1;
            }
        }
        assert!(tomb_groups > 0);
        for i in 0..keys.len() as u64 {
            if i % 2 == 0 {
                assert!(mt_hash_reuse_misses(&m, &keys[i as usize]));
                assert!(!m.contains_str(&keys[i as usize]));
                if i == 0 {
                    assert!(mt_hash_reuse_misses(&m, ""));
                }
            } else {
                assert_eq!(m.get_str(&keys[i as usize]).unwrap_or(0), vals[i as usize]);
                assert!(m.contains_str(&keys[i as usize]));
            }
        }
        for &len in absent_lens.iter() {
            let mut into_tomb: u64 = 0;
            for j in 0..256u64 {
                let miss: Str = mt_hash_reuse_absent(len, j);
                assert!(mt_hash_reuse_misses(&m, &miss));
                assert!(!m.contains_str(&miss));
                if mt_ctrl_group_has_tomb(&m, mt_hash_reuse_group(&m, &miss)) {
                    into_tomb += 1;
                }
            }
            if len == 4 || len == 6 || len == 8 || len == 12 || len == 16 || len == 20 {
                assert!(into_tomb > 0);
            }
        }
        // Explicitly cover contains_str and index_of_str_opt on 4B, 12B and 20B hits and misses.
        let mut cm: Map<Str, u64> = Map::<Str, u64>::new();
        let k4: Str = Str::lit("abcd");
        let k12: Str = Str::lit("abcdefghijkl");
        let k20: Str = Str::lit("abcdefghijklmnopqrst");
        cm.insert(k4.clone(), 4);
        cm.insert(k12.clone(), 12);
        cm.insert(k20.clone(), 20);
        assert!(cm.contains_str(&k4) && cm.index_of_str_opt(&k4) == Some(0));
        assert!(cm.contains_str(&k12) && cm.index_of_str_opt(&k12) == Some(1));
        assert!(cm.contains_str(&k20) && cm.index_of_str_opt(&k20) == Some(2));
        let miss4: Str = Str::lit("wxyz");
        let miss12: Str = Str::lit("wxyzabcdefgh");
        let miss20: Str = Str::lit("wxyzabcdefghijklmnop");
        assert!(!cm.contains_str(&miss4) && matches!(cm.index_of_str_opt(&miss4), None));
        assert!(!cm.contains_str(&miss12) && matches!(cm.index_of_str_opt(&miss12), None));
        assert!(!cm.contains_str(&miss20) && matches!(cm.index_of_str_opt(&miss20), None));
        assert!(mt_hash_reuse_misses(&cm, &miss4));
        assert!(mt_hash_reuse_misses(&cm, &miss12));
        assert!(mt_hash_reuse_misses(&cm, &miss20));
        Ok(())
    });
}

pub(crate) fn check_mt_short_str_zero_alloc(
    m: &mut Map<Str, u64>,
    present: &str,
    absent: &str,
    want: u64,
) {
    let _budget = AllocBudget::new(0);
    assert_eq!(m.get_str(present).unwrap_or(0), want);
    assert!(m.lookup_str(present) == Some(want));
    assert!(m.get_cloned_str(present) == Some(want));
    assert!(matches!(m.get_view_str(present), Some(_)));
    assert!(m.contains_str(present));
    assert!(matches!(m.index_of_str_opt(present), Some(_)));
    assert!(matches!(m.lookup_str(absent), None));
    assert!(matches!(m.get_view_str(absent), None));
    assert!(!m.contains_str(absent));
    assert!(matches!(m.index_of_str_opt(absent), None));
    let idx: u64 = m.ensure_str(present, 999999);
    assert_eq!(m.get_str(present).unwrap_or(0), want);
    m.insert_str_view(present, want + 1);
    assert_eq!(m.get_str(present).unwrap_or(0), want + 1);
    let uidx: u64 = rt::sure(m.update_or_insert_str(
        present,
        || -> Result<_, std::convert::Infallible> { Ok(888888) },
        |v| {
            *v = want;
            Ok(())
        },
    ));
    assert!(uidx == idx && m.get_str(present).unwrap_or(0) == want);
}

pub(crate) fn check_mt_has_empty_churn_zero_alloc(m: &mut Map<u64, u64>, key_a: u64, key_b: u64) {
    let _budget = AllocBudget::new(0);
    for round in 0..256u64 {
        assert!(m.remove(&key_a) == Some(round + 10));
        assert!(!m.contains(&key_a));
        m.insert(key_a, round + 11);
        assert!(m.remove(&key_b) == Some(round + 20));
        let _ = m.put(key_b, round + 21);
    }
}

pub(crate) fn map_pr2_const_vm_probe() -> u64 {
    let mut m: Map<Str, u64> = Map::<Str, u64>::new();
    m.insert_str_view("", 1);
    m.insert_str_view("a", 2);
    m.insert_str_view("to", 3);
    m.insert_str_view("the", 4);
    let e_hit: u64 = m.ensure_str("the", 99);
    let e_new: u64 = m.ensure_str("and", 5);
    let u0: u64 = rt::sure(m.update_or_insert_str(
        "to",
        || -> Result<_, std::convert::Infallible> { Ok(0) },
        |c| {
            *c += 10;
            Ok(())
        },
    ));
    let u1: u64 = rt::sure(m.update_or_insert_str(
        "of",
        || -> Result<_, std::convert::Infallible> { Ok(6) },
        |c| {
            *c += 10;
            Ok(())
        },
    ));
    let rem: u64 = m.remove(&Str::lit("a")).unwrap_or(0);
    let miss_ok: u64 = if m.contains_str("a")
        || m.contains_str("z")
        || m.contains_str("ab")
        || m.contains_str("thx")
    {
        0
    } else {
        100
    };
    m.get_str("").unwrap_or(0)
        + m.get_str("to").unwrap_or(0)
        + m.get_str("the").unwrap_or(0)
        + m.get_str("and").unwrap_or(0)
        + m.get_str("of").unwrap_or(0)
        + rem
        + e_hit
        + e_new
        + u0
        + u1
        + miss_ok
}

pub(crate) static MAP_PR2_CONST_VM_OK: std::sync::LazyLock<u64> =
    std::sync::LazyLock::new(|| map_pr2_const_vm_probe());

#[test]
fn map_0_3b_probes_empty_and_hash_short1_3_proven_miss_emptygroup_shortcuts_and_single_tag_h2_collision_misses()
 {
    rt::testing::check(|| {
        // 1 + 13 + 4 + 5 + 6 + 2 + 3 + 4 + 2 + 5 + 100 = 145
        assert_eq!((*MAP_PR2_CONST_VM_OK), 145);
        // Exhaustive 0..=3 byte distinctness: first/middle/last byte differences, UTF-8 multi-byte,
        // borrowed view str slices, static literals, and owned clones.
        let corpus: Str = Str::lit(
            "a|b|z|ab|ac|ba|bb|abc|abd|adc|bbc|xyz|é|€|word4|word_seven7|eight_123456|twenty_bytes_key_001",
        );
        let samples: Vec<Str> = vec![
            Str::new(),
            Str::lit("a"),
            Str::lit("b"),
            Str::lit("z"),
            Str::lit("ab"),
            Str::lit("ac"),
            Str::lit("ba"),
            Str::lit("bb"),
            Str::lit("abc"),
            Str::lit("abd"),
            Str::lit("adc"),
            Str::lit("bbc"),
            Str::lit("xyz"),
            Str::lit("é"),
            Str::lit("€"),
            Str::lit("word"),
            Str::lit("word4"),
            Str::lit("word_77"),
            Str::lit("eight_12"),
            Str::lit("sixteen_bytes_16"),
            Str::lit("twenty_bytes_key_001"),
        ];
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        for i in 0..samples.len() as u64 {
            let want: u64 = (i + 1) * 17;
            if i % 3 == 0 {
                m.insert(samples[i as usize].clone(), want);
            } else if i % 3 == 1 {
                m.insert_str_view(&samples[i as usize], want);
            } else {
                let pos: u64 = m.ensure_str(&samples[i as usize], want);
                assert_eq!(pos, i);
            }
        }
        assert_eq!(m.len(), samples.len() as u64);
        // Exact insertion order preserved across mixed insert / insert_str_view / ensure_str.
        let ks = m.keys_view();
        let vs = m.values_view();
        for i in 0..samples.len() as u64 {
            assert!(ks[i as usize] == samples[i as usize] && vs[i as usize] == (i + 1) * 17);
            assert_eq!(
                m.get(&samples[i as usize].clone()).unwrap_or(0),
                (i + 1) * 17
            );
            assert_eq!(m.get_str(&samples[i as usize]).unwrap_or(0), (i + 1) * 17);
        }
        // Borrowed sub-slices from `corpus` hit with zero allocations; near-neighbor 1..=3B misses
        // ("c", "ad", "abb", "abe", "xbc") take the inline EmptyGroup miss path with zero allocations.
        let sl_a = &corpus[..1];
        let sl_ab = &corpus[6..8];
        let sl_abc = &corpus[18..21];
        check_mt_short_str_zero_alloc(&mut m, "", "c", 17);
        check_mt_short_str_zero_alloc(&mut m, sl_a, "d", 34);
        check_mt_short_str_zero_alloc(&mut m, sl_ab, "ad", 85);
        check_mt_short_str_zero_alloc(&mut m, sl_abc, "abe", 153);
        // Single-lane h2 collision with free lanes in home group: find 3-byte keys that land in the
        // same aligned 16-slot group AND share h2 (`(mixed >> 25) & 0x7F`).
        let mut single_coll: Map<Str, u64> = Map::<Str, u64>::with_capacity(32);
        assert_eq!(single_coll.capacity(), 128);
        let alpha: Str = Str::lit("abcdefghijklmnopqrstuvwxyz0123456789");
        let base3: Str = Str::lit("the");
        let base3_mix: u64 = Hash::hash(&base3)
            .wrapping_mul(0xd134_2543_de82_ef95)
            .rotate_right(32 as u32);
        let base3_g2: u64 = base3_mix & 14;
        let base3_h2: u64 = (base3_mix >> 25u64) & 0x7F;
        single_coll.insert_str_view(&base3, 777);
        let mut found_same_h2_3: Vec<Str> = Vec::new();
        for a in 0..alpha.len() as u64 {
            for b in 0..alpha.len() as u64 {
                for c in 0..alpha.len() as u64 {
                    if found_same_h2_3.len() < 3 {
                        let mut cand: Str = Str::new();
                        cand.push_str(&alpha[a as usize..(a + 1) as usize]);
                        cand.push_str(&alpha[b as usize..(b + 1) as usize]);
                        cand.push_str(&alpha[c as usize..(c + 1) as usize]);
                        if cand != base3 {
                            let cmix: u64 = Hash::hash(&cand)
                                .wrapping_mul(0xd134_2543_de82_ef95)
                                .rotate_right(32 as u32);
                            if (cmix & 14) == base3_g2 && ((cmix >> 25u64) & 0x7F) == base3_h2 {
                                found_same_h2_3.push(cand);
                            }
                        }
                    }
                }
            }
        }
        assert!(found_same_h2_3.len() >= 2);
        // Only 1 lane in home group has h2 == base3_h2, and 15 lanes are 0x80:
        // found_same_h2_3[0] hits h2, fails hash_short1_3 equality, sees (ms & (ms - 1)) == 0 and free != 0 -> inline miss!
        check_mt_short_str_zero_alloc(&mut single_coll, &base3, &found_same_h2_3[0], 777);
        // Now insert found_same_h2_3[0]: 2 lanes in home group share h2!
        // Lookups/updates on found_same_h2_3[0] must NOT take single-lane miss shortcut; they must find lane 2!
        single_coll.insert_str_view(&found_same_h2_3[0], 888);
        assert_eq!(single_coll.len(), 2);
        check_mt_short_str_zero_alloc(
            &mut single_coll,
            &found_same_h2_3[0],
            &found_same_h2_3[1],
            888,
        );
        assert_eq!(single_coll.get_str(&base3).unwrap_or(0), 777);
        Ok(())
    });
}

#[test]
fn map_update_or_insert_str_single_probe_upsert_covers_0_24b_keys_non_clone_values_overflow_groups_and_tombstones()
 {
    rt::testing::check(|| {
        let mut counts: Map<Str, u64> = Map::<Str, u64>::new();
        let words: Vec<Str> = vec![
            Str::new(),
            Str::lit("a"),
            Str::lit("of"),
            Str::lit("the"),
            Str::lit("that"),
            Str::lit("which"),
            Str::lit("swisstable"),
            Str::lit("sixteen_bytes_ok"),
            Str::lit("overflow_long_word_key_25"),
        ];
        let mut made: u64 = 0;
        let mut updated: u64 = 0;
        for round in 0..4u64 {
            for i in 0..words.len() as u64 {
                let idx: u64 = rt::sure(counts.update_or_insert_str(
                    &words[i as usize],
                    || -> Result<_, std::convert::Infallible> {
                        made += 1;
                        Ok(10 + i)
                    },
                    |v| {
                        updated += 1;
                        *v += 100;
                        Ok(())
                    },
                ));
                assert!(idx == i && round < 4);
            }
        }
        assert_eq!(counts.len(), words.len() as u64);
        assert!(made == words.len() as u64 && updated == words.len() as u64 * 3);
        for i in 0..words.len() as u64 {
            assert_eq!(counts.get_str(&words[i as usize]).unwrap_or(0), 310 + i);
        }
        // Non-Clone MapBucket values + overflow/tombstone 1..=3B & >16B keys.
        let mut buckets: Map<Str, MapBucket> = Map::<Str, MapBucket>::new();
        for i in 0..117u64 {
            let q: u64 = i / 3;
            let key: Str = if i % 3 == 0 {
                let mut s: Str = Str::lit("x");
                rt::Piece::put(&(q % 9), &mut s);
                s
            } else if i % 3 == 1 {
                let mut s: Str = Str::lit("mid_");
                rt::Piece::put(&(q % 15), &mut s);
                s
            } else {
                let mut s: Str = Str::lit("long_bucket_identifier_");
                rt::Piece::put(&(q % 15), &mut s);
                s
            };
            let _ = rt::sure(buckets.update_or_insert_str(
                &key,
                || -> Result<_, std::convert::Infallible> {
                    Ok(MapBucket {
                        total: i,
                        items: vec![key.clone()],
                    })
                },
                |b: &mut MapBucket| {
                    b.total += i;
                    b.items.push(key.clone());
                    Ok(())
                },
            ));
        }
        assert_eq!(buckets.len(), 39);
        // Remove half, creating tombstones, then update survivors and reinsert removed keys via update_or_insert_str.
        for d in 0..9u64 {
            if d % 2 == 0 {
                let mut k: Str = Str::lit("x");
                rt::Piece::put(&d, &mut k);
                assert!(matches!(buckets.remove(&k), Some(_)));
            }
        }
        for d in 0..9u64 {
            let mut k: Str = Str::lit("x");
            rt::Piece::put(&d, &mut k);
            let _ = rt::sure(buckets.update_or_insert_str(
                &k,
                || -> Result<_, std::convert::Infallible> {
                    Ok(MapBucket {
                        total: 5000 + d,
                        items: vec![Str::lit("reinserted")],
                    })
                },
                |b: &mut MapBucket| {
                    b.total += 1;
                    Ok(())
                },
            ));
        }
        assert!(buckets.len() == 39 && buckets.contains_str("x0") && buckets.contains_str("x1"));
        Ok(())
    });
}

#[test]
fn map_16_lane_home_group_commits_fill_both_ctrl_half_words_inline_before_overflowing_and_preserve_insertion_order()
 {
    rt::testing::check(|| {
        // Select 17 buckets whose swar_mix all target low half-word wi == 0 (`(mixed & 15) == 0`)
        // in a 128-slot table (`nw == 16, nmask == 14`) with 17 distinct h2 values (`0..127`).
        let mut buckets17: Vec<u64> = Vec::new();
        let mut seen_h2: Vec<u64> = Vec::new();
        let mut cand: u64 = 1;
        while buckets17.len() < 17 {
            let mixed: u64 = cand
                .wrapping_mul(0xd134_2543_de82_ef95)
                .rotate_right(32 as u32);
            if (mixed & 15) == 0 {
                let h2: u64 = (mixed >> 25u64) & 0x7F;
                let mut dup: bool = false;
                for &prev in seen_h2.iter() {
                    if prev == h2 {
                        dup = true;
                    }
                }
                if !dup {
                    seen_h2.push(h2);
                    buckets17.push(cand);
                }
            }
            cand += 1;
        }
        // 1. Map.put / Map.insert: all first 16 keys targeting half-word 0 fill all 16 lanes of group 0
        // (words 0 AND 1) without spilling to group 1; key 16 (17th) overflows cleanly to group 1.
        let mut m_put: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(64);
        let mut m_ens: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(64);
        let mut m_rep: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(64);
        assert_eq!(m_put.capacity(), 128);
        for i in 0..16u64 {
            let k: CollideKey = CollideKey {
                id: i,
                bucket: buckets17[i as usize],
            };
            assert_eq!(m_put.put(k, i * 10), i);
            assert_eq!(m_ens.ensure(k, i * 10), i);
            assert!(matches!(m_rep.replace(k, i * 10), None));
        }
        // Verify group 0 (both ctrl[0] and ctrl[1]) has all 16 lanes occupied (< 0x80).
        let w0_put: u64 = m_put.ctrl[0];
        let w1_put: u64 = m_put.ctrl[1];
        assert_eq!((w0_put & 0x8080_8080_8080_8080), 0);
        assert_eq!((w1_put & 0x8080_8080_8080_8080), 0);
        assert_eq!((m_ens.ctrl[0] & 0x8080_8080_8080_8080), 0);
        assert_eq!((m_ens.ctrl[1] & 0x8080_8080_8080_8080), 0);
        assert_eq!((m_rep.ctrl[0] & 0x8080_8080_8080_8080), 0);
        assert_eq!((m_rep.ctrl[1] & 0x8080_8080_8080_8080), 0);
        // 17th key overflows into group 1 (words 2..3).
        let k16: CollideKey = CollideKey {
            id: 16,
            bucket: buckets17[16],
        };
        assert_eq!(m_put.put(k16, 160), 16);
        assert_eq!(m_ens.ensure(k16, 160), 16);
        assert!(matches!(m_rep.replace(k16, 160), None));
        // Exact insertion order across all 17 entries.
        let pk = m_put.keys_view();
        let pv = m_put.values_view();
        for i in 0..17u64 {
            assert!(pk[i as usize].id == i && pv[i as usize] == i * 10);
            assert_eq!(
                m_put
                    .get(&CollideKey {
                        id: i,
                        bucket: buckets17[i as usize]
                    })
                    .unwrap_or(999),
                i * 10
            );
            assert_eq!(
                m_ens
                    .get(&CollideKey {
                        id: i,
                        bucket: buckets17[i as usize]
                    })
                    .unwrap_or(999),
                i * 10
            );
            assert_eq!(
                m_rep
                    .get(&CollideKey {
                        id: i,
                        bucket: buckets17[i as usize]
                    })
                    .unwrap_or(999),
                i * 10
            );
        }
        Ok(())
    });
}

#[test]
fn map_removal_reinsertion_tombstone_chains_cover_erasegroup_hasempty_full_and_unknown_overflow_groups()
 {
    rt::testing::check(|| {
        // 1. HasEmpty removal refunds growth_left (TOMB_BIT stays clear) -> unlimited steady-state churn in 0 allocs.
        let mut steady: Map<u64, u64> = Map::<u64, u64>::with_capacity(32);
        steady.insert(101, 10);
        steady.insert(202, 20);
        steady.insert(303, 30);
        assert!(steady.growth_left < 0x8000_0000_0000_0000);
        check_mt_has_empty_churn_zero_alloc(&mut steady, 101, 202);
        assert!(steady.len() == 3 && steady.growth_left < 0x8000_0000_0000_0000);
        assert_eq!(steady.get(&101).unwrap_or(0), 266);
        assert_eq!(steady.get(&202).unwrap_or(0), 276);
        assert_eq!(steady.get(&303).unwrap_or(0), 30);
        // 2. Full home group (16 entries) + overflow entry in group 1:
        //    - Removing from full group 0 uses EraseGroup.Full -> writes 0xFE and sets TOMB_BIT.
        //    - Overflow entry in group 1 remains findable across the 0xFE tombstone.
        //    - Removing the overflow entry in group 1 uses EraseGroup.Unknown -> group 1 has 0x80 lanes so it clears to 0x80.
        //    - Reinserting never duplicates keys and shift_remove preserves relative entry order.
        let mut tm: Map<CollideKey, u64> = Map::<CollideKey, u64>::with_capacity(64);
        for i in 0..18u64 {
            tm.insert(CollideKey { id: i, bucket: 0 }, i + 1000);
        }
        assert!(tm.len() == 18 && tm.growth_left < 0x8000_0000_0000_0000);
        // Remove home-group entry 0 -> group 0 was full, so 0xFE tombstone written and TOMB_BIT set.
        assert!(tm.remove(&CollideKey { id: 0, bucket: 0 }) == Some(1000));
        assert!(tm.growth_left >= 0x8000_0000_0000_0000);
        // Overflow entries 16 and 17 still hit, and swap-removed tail entry (17 -> index 0) reseated cleanly.
        assert_eq!(tm.get(&CollideKey { id: 16, bucket: 0 }).unwrap_or(0), 1016);
        assert_eq!(tm.get(&CollideKey { id: 17, bucket: 0 }).unwrap_or(0), 1017);
        // Remove overflow entry 16 (group 1 still has 14 empty 0x80 lanes -> EraseGroup.Unknown).
        assert!(tm.remove(&CollideKey { id: 16, bucket: 0 }) == Some(1016));
        assert!(!tm.contains(&CollideKey { id: 16, bucket: 0 }));
        // Overwrite remaining overflow entry 17 via put, ensure, and replace (must not duplicate into group 0's tombstone!).
        assert_eq!(tm.put(CollideKey { id: 17, bucket: 0 }, 2017), 0);
        assert_eq!(tm.ensure(CollideKey { id: 17, bucket: 0 }, 9999), 0);
        assert!(tm.replace(CollideKey { id: 17, bucket: 0 }, 3017) == Some(2017));
        assert_eq!(tm.len(), 16);
        // shift_remove preserves relative order of all surviving entries.
        let mut before_order: Vec<u64> = Vec::new();
        for &k in tm.keys_view().iter() {
            if k.id != 5 {
                before_order.push(k.id);
            }
        }
        assert!(tm.shift_remove(&CollideKey { id: 5, bucket: 0 }) == Some(1005));
        let after_keys = tm.keys_view();
        assert_eq!(after_keys.len() as u64, before_order.len() as u64);
        for i in 0..before_order.len() as u64 {
            assert_eq!(after_keys[i as usize].id, before_order[i as usize]);
            assert_eq!(
                tm.get(&after_keys[i as usize]).unwrap_or(0),
                (if after_keys[i as usize].id == 17 {
                    3017
                } else {
                    after_keys[i as usize].id + 1000
                })
            );
        }
        Ok(())
    });
}

#[test]
fn map_cold_str_home_probe_covers_init_empty_hit_and_slow_branches_across_ensure_str_insert_str_view_and_update_or_insert_s()
 {
    rt::testing::check(|| {
        // Init: empty tables take map_init_first for all three borrowed-str entry points.
        let mut init_ensure: Map<Str, u64> = Map::<Str, u64>::new();
        let init_ensure_idx: u64 = init_ensure.ensure_str("cold_probe_init_ensure_key", 7);
        assert!(init_ensure_idx == 0 && init_ensure.len() == 1);
        assert_eq!(
            init_ensure
                .get_str("cold_probe_init_ensure_key")
                .unwrap_or(0),
            7
        );
        let mut init_insert: Map<Str, u64> = Map::<Str, u64>::new();
        init_insert.insert_str_view("cold_probe_init_insert_key", 8);
        assert!(
            init_insert.len() == 1
                && init_insert
                    .get_str("cold_probe_init_insert_key")
                    .unwrap_or(0)
                    == 8
        );
        let mut init_update: Map<Str, u64> = Map::<Str, u64>::new();
        let mut init_made: u64 = 0;
        let mut init_updated: u64 = 0;
        let init_update_idx: u64 = rt::sure(init_update.update_or_insert_str(
            "cold_probe_init_update_key",
            || -> Result<_, std::convert::Infallible> {
                init_made += 1;
                Ok(9)
            },
            |_v| {
                init_updated += 1;
                Ok(())
            },
        ));
        assert!(init_update_idx == 0 && init_update.len() == 1);
        assert!(init_made == 1 && init_updated == 0);
        assert_eq!(
            init_update
                .get_str("cold_probe_init_update_key")
                .unwrap_or(0),
            9
        );
        // A failing make on an empty table leaves it empty and never runs update.
        let mut init_fail: Map<Str, u64> = Map::<Str, u64>::new();
        let mut init_fail_updated: u64 = 0;
        let init_fail_caught: bool = match 'try_307: {
            let _ = match init_fail.update_or_insert_str(
                "cold_probe_init_fail_key",
                || Err(NotFound {}),
                |_v| {
                    init_fail_updated += 1;
                    Ok(())
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_307 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(NotFound {}) => true,
        };
        assert!(
            init_fail_caught
                && init_fail.len() == 0
                && init_fail.capacity() == 0
                && init_fail_updated == 0
        );
        assert!(!init_fail.contains_str("cold_probe_init_fail_key"));
        // Pick a long key whose h2 differs from the seed key so it misses the home group's h2 scan.
        let seed: Str = Str::lit("seed");
        let seed_mix: u64 = Hash::hash(&seed)
            .wrapping_mul(0xd134_2543_de82_ef95)
            .rotate_right(32 as u32);
        let seed_h2: u64 = (seed_mix >> 25u64) & 0x7F;
        let mut empty_key_i: u64 = 0;
        let mut found_empty_key: bool = false;
        while !found_empty_key {
            let cand: Str = rt::text(&[&"cold_probe_empty_long_key_", &empty_key_i]);
            let cmix: u64 = Hash::hash(&cand)
                .wrapping_mul(0xd134_2543_de82_ef95)
                .rotate_right(32 as u32);
            if ((cmix >> 25u64) & 0x7F) != seed_h2 {
                found_empty_key = true;
            } else {
                empty_key_i += 1;
            }
        }
        let empty_key: Str = rt::text(&[&"cold_probe_empty_long_key_", &empty_key_i]);
        // Empty: a long miss with a free home lane commits straight into that home slot.
        let mut empty_ensure: Map<Str, u64> = Map::<Str, u64>::new();
        empty_ensure.insert_str_view(&seed, 1);
        let empty_ensure_idx: u64 = empty_ensure.ensure_str(&empty_key, 20);
        assert!(empty_ensure_idx == 1 && empty_ensure.len() == 2);
        assert_eq!(empty_ensure.get_str(&empty_key).unwrap_or(0), 20);
        let mut empty_insert: Map<Str, u64> = Map::<Str, u64>::new();
        empty_insert.insert_str_view(&seed, 1);
        empty_insert.insert_str_view(&empty_key, 21);
        assert!(empty_insert.len() == 2 && empty_insert.get_str(&empty_key).unwrap_or(0) == 21);
        let mut empty_update: Map<Str, u64> = Map::<Str, u64>::new();
        empty_update.insert_str_view(&seed, 1);
        let mut empty_made: u64 = 0;
        let mut empty_updated: u64 = 0;
        let empty_update_idx: u64 = rt::sure(empty_update.update_or_insert_str(
            &empty_key,
            || -> Result<_, std::convert::Infallible> {
                empty_made += 1;
                Ok(22)
            },
            |_v| {
                empty_updated += 1;
                Ok(())
            },
        ));
        assert!(empty_update_idx == 1 && empty_update.len() == 2);
        assert!(empty_made == 1 && empty_updated == 0);
        assert_eq!(empty_update.get_str(&empty_key).unwrap_or(0), 22);
        // A failing make on the home-slot miss leaves the table untouched.
        let mut empty_fail: Map<Str, u64> = Map::<Str, u64>::new();
        empty_fail.insert_str_view(&seed, 1);
        let mut empty_fail_updated: u64 = 0;
        let empty_fail_caught: bool = match 'try_309: {
            let _ = match empty_fail.update_or_insert_str(
                &empty_key,
                || Err(NotFound {}),
                |_v| {
                    empty_fail_updated += 1;
                    Ok(())
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_309 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(NotFound {}) => true,
        };
        assert!(empty_fail_caught && empty_fail.len() == 1 && empty_fail_updated == 0);
        assert!(!empty_fail.contains_str(&empty_key));
        // Hit: a stored long key is the home group's first h2 match for all three APIs.
        let mut hit_map: Map<Str, u64> = Map::<Str, u64>::new();
        hit_map.insert_str_view(&seed, 1);
        hit_map.insert_str_view(&empty_key, 10);
        assert_eq!(hit_map.len(), 2);
        let hit_ensure_idx: u64 = hit_map.ensure_str(&empty_key, 999);
        assert!(hit_ensure_idx == 1 && hit_map.len() == 2);
        assert_eq!(hit_map.get_str(&empty_key).unwrap_or(0), 10);
        hit_map.insert_str_view(&empty_key, 11);
        assert!(hit_map.len() == 2 && hit_map.get_str(&empty_key).unwrap_or(0) == 11);
        let mut hit_made: u64 = 0;
        let mut hit_updated: u64 = 0;
        let hit_update_idx: u64 = rt::sure(hit_map.update_or_insert_str(
            &empty_key,
            || -> Result<_, std::convert::Infallible> {
                hit_made += 1;
                Ok(500)
            },
            |v| {
                hit_updated += 1;
                *v += 100;
                Ok(())
            },
        ));
        assert!(hit_update_idx == 1 && hit_map.len() == 2);
        assert!(hit_made == 0 && hit_updated == 1);
        assert_eq!(hit_map.get_str(&empty_key).unwrap_or(0), 111);
        let hit_fail_caught: bool = match 'try_310: {
            let _ = match hit_map.update_or_insert_str(
                &empty_key,
                || {
                    hit_made += 1;
                    Ok(500)
                },
                |_v| Err(NotFound {}),
            ) {
                Ok(v) => v,
                Err(e) => break 'try_310 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(NotFound {}) => true,
        };
        assert!(hit_fail_caught && hit_map.len() == 2 && hit_made == 0);
        assert_eq!(hit_map.get_str(&empty_key).unwrap_or(0), 111);
        // Find two long keys sharing the same home group (g2) and h2 in a 128-slot table.
        let mut coll_a_i: u64 = 0;
        let mut coll_b_i: u64 = 0;
        let mut coll_seen_codes: Vec<u64> = Vec::new();
        let mut coll_seen_is: Vec<u64> = Vec::new();
        let mut coll_found: bool = false;
        let mut coll_ci: u64 = 0;
        while !coll_found {
            let cand: Str = rt::text(&[&"cold_probe_collision_long_key_", &coll_ci]);
            let cmix: u64 = Hash::hash(&cand)
                .wrapping_mul(0xd134_2543_de82_ef95)
                .rotate_right(32 as u32);
            let code: u64 = ((cmix & 14) << 8u64) | ((cmix >> 25u64) & 0x7F);
            let mut matched: bool = false;
            let mut j: u64 = 0;
            while j < coll_seen_codes.len() as u64 {
                if !matched && coll_seen_codes[j as usize] == code {
                    coll_a_i = coll_seen_is[j as usize];
                    coll_b_i = coll_ci;
                    matched = true;
                }
                j += 1;
            }
            if matched {
                coll_found = true;
            } else {
                coll_seen_codes.push(code);
                coll_seen_is.push(coll_ci);
            }
            coll_ci += 1;
        }
        let coll_key_a: Str = rt::text(&[&"cold_probe_collision_long_key_", &coll_a_i]);
        let coll_key_b: Str = rt::text(&[&"cold_probe_collision_long_key_", &coll_b_i]);
        // Slow: two long keys sharing (g2, h2) send misses and hits into the overflow probe.
        let mut coll_ensure: Map<Str, u64> = Map::<Str, u64>::with_capacity(32);
        assert_eq!(coll_ensure.capacity(), 128);
        coll_ensure.insert_str_view(&coll_key_a, 10);
        let coll_b_idx: u64 = coll_ensure.ensure_str(&coll_key_b, 20);
        assert!(coll_b_idx == 1 && coll_ensure.len() == 2);
        assert_eq!(coll_ensure.get_str(&coll_key_b).unwrap_or(0), 20);
        let coll_b_hit: u64 = coll_ensure.ensure_str(&coll_key_b, 999);
        assert!(coll_b_hit == 1 && coll_ensure.len() == 2);
        assert_eq!(coll_ensure.get_str(&coll_key_b).unwrap_or(0), 20);
        coll_ensure.insert_str_view(&coll_key_b, 21);
        assert!(coll_ensure.len() == 2 && coll_ensure.get_str(&coll_key_b).unwrap_or(0) == 21);
        let mut coll_updated: u64 = 0;
        let mut coll_made: u64 = 0;
        let coll_upd_idx: u64 = rt::sure(coll_ensure.update_or_insert_str(
            &coll_key_b,
            || -> Result<_, std::convert::Infallible> {
                coll_made += 1;
                Ok(500)
            },
            |v| {
                coll_updated += 1;
                *v += 100;
                Ok(())
            },
        ));
        assert!(coll_upd_idx == 1 && coll_ensure.len() == 2);
        assert!(coll_made == 0 && coll_updated == 1);
        assert_eq!(coll_ensure.get_str(&coll_key_b).unwrap_or(0), 121);
        let coll_fail_caught: bool = match 'try_313: {
            let _ = match coll_ensure.update_or_insert_str(
                &coll_key_b,
                || {
                    coll_made += 1;
                    Ok(500)
                },
                |_v| Err(NotFound {}),
            ) {
                Ok(v) => v,
                Err(e) => break 'try_313 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(NotFound {}) => true,
        };
        assert!(coll_fail_caught && coll_ensure.len() == 2 && coll_made == 0);
        assert_eq!(coll_ensure.get_str(&coll_key_b).unwrap_or(0), 121);
        assert!(keys_unique(&coll_ensure));
        let mut coll_insert: Map<Str, u64> = Map::<Str, u64>::with_capacity(32);
        coll_insert.insert_str_view(&coll_key_a, 30);
        coll_insert.insert_str_view(&coll_key_b, 31);
        assert!(coll_insert.len() == 2 && coll_insert.get_str(&coll_key_b).unwrap_or(0) == 31);
        coll_insert.insert_str_view(&coll_key_b, 32);
        assert!(coll_insert.len() == 2 && coll_insert.get_str(&coll_key_b).unwrap_or(0) == 32);
        assert!(keys_unique(&coll_insert));
        let mut coll_update: Map<Str, u64> = Map::<Str, u64>::with_capacity(32);
        coll_update.insert_str_view(&coll_key_a, 40);
        let mut cu_made: u64 = 0;
        let mut cu_updated: u64 = 0;
        let cu_idx: u64 = rt::sure(coll_update.update_or_insert_str(
            &coll_key_b,
            || -> Result<_, std::convert::Infallible> {
                cu_made += 1;
                Ok(41)
            },
            |v| {
                cu_updated += 1;
                *v += 1;
                Ok(())
            },
        ));
        assert!(cu_idx == 1 && coll_update.len() == 2 && cu_made == 1 && cu_updated == 0);
        assert_eq!(coll_update.get_str(&coll_key_b).unwrap_or(0), 41);
        let cu_idx2: u64 = rt::sure(coll_update.update_or_insert_str(
            &coll_key_b,
            || -> Result<_, std::convert::Infallible> {
                cu_made += 1;
                Ok(99)
            },
            |v| {
                cu_updated += 1;
                *v += 1;
                Ok(())
            },
        ));
        assert!(cu_idx2 == 1 && coll_update.len() == 2 && cu_made == 1 && cu_updated == 1);
        assert_eq!(coll_update.get_str(&coll_key_b).unwrap_or(0), 42);
        assert!(keys_unique(&coll_update));
        // Slow via TOMB_BIT: fill one aligned 16-lane home group with long keys, remove three to
        // set TOMB_BIT, then drive all three APIs through the overflow probe without duplicates.
        let tomb_keys = collect_group0_keys("cold_probe_tomb_long_key_", 16);
        let mut tomb = make_full_group0_map(&tomb_keys);
        for j in 0u64..3 {
            assert!(tomb.remove(&tomb_keys[j as usize]) == Some(j));
        }
        assert!(tomb.len() == 13 && tomb.growth_left >= 0x8000_0000_0000_0000);
        let mut tomb_used_g2: Vec<u64> = Vec::new();
        let mut tomb_used_h2: Vec<u64> = Vec::new();
        let tomb_ensure_key = pick_nonzero_g2_key(
            "cold_probe_tomb_ensure_long_key_",
            &mut tomb_used_g2,
            &mut tomb_used_h2,
        );
        let tomb_ensure_idx: u64 = tomb.ensure_str(&tomb_ensure_key, 60);
        assert!(tomb_ensure_idx == 13 && tomb.len() == 14);
        assert!(tomb.growth_left >= 0x8000_0000_0000_0000);
        let tomb_ensure_again: u64 = tomb.ensure_str(&tomb_ensure_key, 999);
        assert!(tomb_ensure_again == 13 && tomb.len() == 14);
        assert_eq!(tomb.get_str(&tomb_ensure_key).unwrap_or(0), 60);
        let tomb_insert_key = pick_nonzero_g2_key(
            "cold_probe_tomb_insert_long_key_",
            &mut tomb_used_g2,
            &mut tomb_used_h2,
        );
        tomb.insert_str_view(&tomb_insert_key, 70);
        assert!(tomb.len() == 15 && tomb.get_str(&tomb_insert_key).unwrap_or(0) == 70);
        assert!(tomb.growth_left >= 0x8000_0000_0000_0000);
        tomb.insert_str_view(&tomb_insert_key, 71);
        assert!(tomb.len() == 15 && tomb.get_str(&tomb_insert_key).unwrap_or(0) == 71);
        let tomb_update_key = pick_nonzero_g2_key(
            "cold_probe_tomb_update_long_key_",
            &mut tomb_used_g2,
            &mut tomb_used_h2,
        );
        let mut tomb_made: u64 = 0;
        let mut tomb_updated: u64 = 0;
        let tomb_update_idx: u64 = rt::sure(tomb.update_or_insert_str(
            &tomb_update_key,
            || -> Result<_, std::convert::Infallible> {
                tomb_made += 1;
                Ok(80)
            },
            |v| {
                tomb_updated += 1;
                *v += 1;
                Ok(())
            },
        ));
        assert!(tomb_update_idx == 15 && tomb.len() == 16);
        assert!(tomb.growth_left >= 0x8000_0000_0000_0000);
        assert!(
            tomb_made == 1
                && tomb_updated == 0
                && tomb.get_str(&tomb_update_key).unwrap_or(0) == 80
        );
        let tomb_update_idx2: u64 = rt::sure(tomb.update_or_insert_str(
            &tomb_update_key,
            || -> Result<_, std::convert::Infallible> {
                tomb_made += 1;
                Ok(999)
            },
            |v| {
                tomb_updated += 1;
                *v += 1;
                Ok(())
            },
        ));
        assert!(tomb_update_idx2 == 15 && tomb.len() == 16);
        assert!(
            tomb_made == 1
                && tomb_updated == 1
                && tomb.get_str(&tomb_update_key).unwrap_or(0) == 81
        );
        let tomb_fail_caught: bool = match 'try_315: {
            let _ = match tomb.update_or_insert_str(
                &tomb_update_key,
                || {
                    tomb_made += 1;
                    Ok(999)
                },
                |_v| Err(NotFound {}),
            ) {
                Ok(v) => v,
                Err(e) => break 'try_315 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(NotFound {}) => true,
        };
        assert!(tomb_fail_caught && tomb.len() == 16 && tomb_made == 1);
        assert_eq!(tomb.get_str(&tomb_update_key).unwrap_or(0), 81);
        assert!(keys_unique(&tomb));
        Ok(())
    });
}

pub(crate) fn cold_probe_mix(key: &str) -> u64 {
    Hash::hash(key)
        .wrapping_mul(0xd134_2543_de82_ef95)
        .rotate_right(32 as u32)
}

pub(crate) fn cold_probe_h2(mixed: u64) -> u64 {
    (mixed >> 25) & 0x7F
}

pub(crate) fn short_str_fold(s: &str) -> u64 {
    let b = s.as_bytes();
    let n = b.len() as u64;
    b[0] as u64
        | ((b[(n >> 1) as usize] as u64) << 8)
        | ((b[(n - 1) as usize] as u64) << 16)
        | (n << 24)
}

pub(crate) fn collect_group0_keys(prefix: &str, count: u64) -> Vec<Str> {
    let mut keys: Vec<Str> = Vec::new();
    let mut used_h2: Vec<u64> = Vec::new();
    let mut i: u64 = 0;
    while (keys.len() as u64) < count {
        let cand = rt::text(&[&prefix, &i]);
        let mixed = cold_probe_mix(&cand);
        if (mixed & 14) == 0 {
            let h2 = cold_probe_h2(mixed);
            if !used_h2.contains(&h2) {
                used_h2.push(h2);
                keys.push(cand);
            }
        }
        i += 1;
    }
    keys
}

pub(crate) fn pick_nonzero_g2_key(
    prefix: &str,
    used_g2: &mut Vec<u64>,
    used_h2: &mut Vec<u64>,
) -> Str {
    {
        let mut i: u64 = 0;
        loop {
            let cand = rt::text(&[&prefix, &i]);
            let mixed = cold_probe_mix(&cand);
            let g2 = mixed & 14;
            let h2 = cold_probe_h2(mixed);
            if g2 != 0 && !used_g2.contains(&g2) && !used_h2.contains(&h2) {
                used_g2.push(g2);
                used_h2.push(h2);
                break cand;
            }
            {
                i = i + 1;
                continue;
            };
        }
    }
}

pub(crate) fn check_short_str_probe_lane1(seed: &str, key: &str) {
    let mut probe: Map<Str, u64> = Map::<Str, u64>::new();
    probe.insert_str_view(seed, 0);
    probe.insert_str_view(key, 1);
    assert_eq!(probe.len(), 2);
    let mixed = cold_probe_mix(key);
    let w = probe.ctrl[0];
    assert_eq!((w >> 8) as u8, cold_probe_h2(mixed) as u8);
    assert_eq!(probe.hash_lo[1], mixed as u32);
}

pub(crate) fn make_full_group0_map(keys: &[Str]) -> Map<Str, u64> {
    let mut m: Map<Str, u64> = Map::<Str, u64>::with_capacity(32);
    assert_eq!(m.capacity(), 128);
    for j in 0u64..16 {
        m.insert_str_view(&keys[j as usize], j);
    }
    assert!(m.len() == 16 && m.growth_left > 0 && m.growth_left < 0x8000_0000_0000_0000);
    assert_eq!((m.ctrl[0] & 0x8080_8080_8080_8080), 0);
    assert_eq!((m.ctrl[1] & 0x8080_8080_8080_8080), 0);
    m
}

#[test]
fn hash_short1_3_matches_hash_bytes_and_std_hash_hash_is_injective_and_map_ops_agree() {
    rt::testing::check(|| {
        let mut hashes: Vec<u64> = Vec::new();
        let mut samples: Vec<Str> = Vec::new();
        // hash_short1_3 is priv in namespace std, so verify it through public std.Hash.hash plus
        // Map's private ctrl and hash_lo fields (readable inside package std): lane 1 stores the
        // swar_mix h2 tag and dense entry 1 stores the low 32 bits of the mixed hash.
        // Every 1-byte ASCII key, including NUL and DEL.
        for i in 0u64..128 {
            let mut s = Str::new();
            rt::text::push_byte(&mut s, i as u8);
            let folded = short_str_fold(&s);
            assert_eq!(Hash::hash(&s), folded);
            hashes.push(folded);
            samples.push(s);
        }
        // Representative 2- and 3-byte ASCII keys differing in first, middle, or last byte, plus
        // multi-byte UTF-8 ("é" is 2 bytes, "€" is 3 bytes); all fold through the same 1..=3-byte path.
        assert!("é".len() == 2 && "€".len() == 3);
        let literals: Vec<Str> = vec![
            Str::lit("ab"),
            Str::lit("ac"),
            Str::lit("ba"),
            Str::lit("bb"),
            Str::lit("abc"),
            Str::lit("abd"),
            Str::lit("adc"),
            Str::lit("bbc"),
            Str::lit("xyz"),
            Str::lit("é"),
            Str::lit("€"),
        ];
        for s in literals {
            let folded = short_str_fold(&s);
            assert_eq!(Hash::hash(&s), folded);
            hashes.push(folded);
            samples.push(s);
        }
        // Sliced view str values from a corpus use the same fold and stay distinct from the rest.
        let view_start = samples.len() as u64;
        let corpus = "x|cd|pqr|ñ|λ|日|zz";
        let parts = rt::text::split_views(corpus, Str::lit("|"));
        for j in 1u64..7 {
            let sl = parts[j as usize];
            let owned = rt::owned(&sl);
            let folded = short_str_fold(sl);
            assert!(Hash::hash(sl) == folded && Hash::hash(&owned) == folded);
            hashes.push(folded);
            samples.push(owned);
        }
        for i in 0..hashes.len() as u64 {
            for j in (i + 1)..hashes.len() as u64 {
                assert!(hashes[i as usize] != hashes[j as usize]);
            }
        }
        // The seed fills slot and entry 0, so the next key exposes `swar_mix(std.Hash.hash(key))`
        // through slot and entry 1.
        let seed = "probe_seed_long_key_over_sixteen_bytes";
        assert!(seed.len() > 16);
        for s in samples.iter() {
            check_short_str_probe_lane1(seed, s);
        }
        for j in 1u64..7 {
            check_short_str_probe_lane1(seed, parts[j as usize]);
        }
        let mut m: Map<Str, u64> = Map::<Str, u64>::new();
        for i in 0..samples.len() as u64 {
            let want = i + 1;
            if i % 4 == 0 {
                let mut key = Str::new();
                key.push_str(&samples[i as usize]);
                m.insert(key, want);
            } else if i % 4 == 1 {
                assert_eq!(m.ensure_str(&samples[i as usize], want), i);
            } else if i % 4 == 2 {
                m.insert_str_view(&samples[i as usize], want);
            } else {
                let mut made_here: u64 = 0;
                let mut updated_here: u64 = 0;
                let idx = rt::sure(m.update_or_insert_str(
                    &samples[i as usize],
                    || -> Result<_, std::convert::Infallible> {
                        made_here += 1;
                        Ok(want)
                    },
                    |v| {
                        updated_here += 1;
                        *v += 1000;
                        Ok(())
                    },
                ));
                assert!(idx == i && made_here == 1 && updated_here == 0);
            }
        }
        assert_eq!(m.len(), samples.len() as u64);
        for i in 0..samples.len() as u64 {
            let want = i + 1;
            assert_eq!(m.get_str(&samples[i as usize]).unwrap_or(0), want);
            assert_eq!(m.get(&samples[i as usize]).unwrap_or(0), want);
            assert_eq!(m.ensure_str(&samples[i as usize], 9999), i);
            assert_eq!(m.get_str(&samples[i as usize]).unwrap_or(0), want);
        }
        let mut updated_all: u64 = 0;
        for i in 0..samples.len() as u64 {
            let idx = rt::sure(m.update_or_insert_str(
                &samples[i as usize],
                || -> Result<_, std::convert::Infallible> { Ok(0) },
                |v| {
                    updated_all += 1;
                    *v += 100;
                    Ok(())
                },
            ));
            assert_eq!(idx, i);
        }
        assert_eq!(updated_all, samples.len() as u64);
        for i in 0..samples.len() as u64 {
            assert_eq!(m.get_str(&samples[i as usize]).unwrap_or(0), i + 101);
        }
        for j in 0u64..6 {
            let part = parts[(j + 1) as usize];
            assert_eq!(m.get_str(part).unwrap_or(0), view_start + j + 101);
        }
        Ok(())
    });
}

#[test]
fn coldstrhome_slow_covers_exhausted_growth_left_and_full_16_lane_home_groups_across_str_writes() {
    rt::testing::check(|| {
        // Exhausted headroom: a fresh 16-slot table holds max_load 12 entries, leaving growth_left 0
        // with TOMB_BIT clear.
        let mut headroom_keys: Vec<Str> = Vec::new();
        let mut headroom_h2s: Vec<u64> = Vec::new();
        for i in 0u64..12 {
            let k = rt::text(&[&"headroom_key_", &i]);
            headroom_h2s.push(cold_probe_h2(cold_probe_mix(&k)));
            headroom_keys.push(k);
        }
        let headroom_key = {
            let mut i: u64 = 0;
            loop {
                let cand = rt::text(&[&"cold_probe_exhausted_headroom_long_key_", &i]);
                let ch2 = cold_probe_h2(cold_probe_mix(&cand));
                if !headroom_h2s.contains(&ch2) {
                    break cand;
                }
                {
                    i = i + 1;
                    continue;
                };
            }
        };
        assert!(headroom_key.len() > 16);
        let mut ex_ensure: Map<Str, u64> = Map::<Str, u64>::new();
        let mut ex_insert: Map<Str, u64> = Map::<Str, u64>::new();
        let mut ex_update: Map<Str, u64> = Map::<Str, u64>::new();
        let mut ex_fail: Map<Str, u64> = Map::<Str, u64>::new();
        for i in 0u64..12 {
            ex_ensure.insert_str_view(&headroom_keys[i as usize], i);
            ex_insert.insert_str_view(&headroom_keys[i as usize], i);
            ex_update.insert_str_view(&headroom_keys[i as usize], i);
            ex_fail.insert_str_view(&headroom_keys[i as usize], i);
        }
        assert!(ex_ensure.capacity() == 16 && ex_ensure.len() == 12 && ex_ensure.growth_left == 0);
        assert!(ex_insert.capacity() == 16 && ex_insert.len() == 12 && ex_insert.growth_left == 0);
        assert!(ex_update.capacity() == 16 && ex_update.len() == 12 && ex_update.growth_left == 0);
        assert!(ex_fail.capacity() == 16 && ex_fail.len() == 12 && ex_fail.growth_left == 0);
        let ex_ens_idx = ex_ensure.ensure_str(&headroom_key, 70);
        assert!(ex_ens_idx == 12 && ex_ensure.len() == 13);
        assert!(ex_ensure.capacity() == 32 && ex_ensure.growth_left == 11);
        assert_eq!(ex_ensure.get_str(&headroom_key).unwrap_or(0), 70);
        assert!(ex_ensure.ensure_str(&headroom_key, 999) == 12 && ex_ensure.len() == 13);
        assert_eq!(ex_ensure.get_str(&headroom_key).unwrap_or(0), 70);
        assert!(keys_unique(&ex_ensure));
        ex_insert.insert_str_view(&headroom_key, 71);
        assert!(ex_insert.len() == 13 && ex_insert.get_str(&headroom_key).unwrap_or(0) == 71);
        assert!(ex_insert.capacity() == 32 && ex_insert.growth_left == 11);
        ex_insert.insert_str_view(&headroom_key, 72);
        assert!(ex_insert.len() == 13 && ex_insert.get_str(&headroom_key).unwrap_or(0) == 72);
        assert!(keys_unique(&ex_insert));
        let mut ex_made: u64 = 0;
        let mut ex_updated: u64 = 0;
        let ex_upd_idx = rt::sure(ex_update.update_or_insert_str(
            &headroom_key,
            || -> Result<_, std::convert::Infallible> {
                ex_made += 1;
                Ok(73)
            },
            |v| {
                ex_updated += 1;
                *v += 1;
                Ok(())
            },
        ));
        assert!(ex_upd_idx == 12 && ex_update.len() == 13 && ex_made == 1 && ex_updated == 0);
        assert!(ex_update.capacity() == 32 && ex_update.growth_left == 11);
        assert_eq!(ex_update.get_str(&headroom_key).unwrap_or(0), 73);
        let ex_upd_idx2 = rt::sure(ex_update.update_or_insert_str(
            &headroom_key,
            || -> Result<_, std::convert::Infallible> {
                ex_made += 1;
                Ok(999)
            },
            |v| {
                ex_updated += 1;
                *v += 1;
                Ok(())
            },
        ));
        assert!(ex_upd_idx2 == 12 && ex_update.len() == 13 && ex_made == 1 && ex_updated == 1);
        assert_eq!(ex_update.get_str(&headroom_key).unwrap_or(0), 74);
        assert!(keys_unique(&ex_update));
        let mut ex_fail_made: u64 = 0;
        let mut ex_fail_updated: u64 = 0;
        let ex_fail_caught = match 'try_334: {
            let _ = match ex_fail.update_or_insert_str(
                &headroom_key,
                || {
                    ex_fail_made += 1;
                    Err(NotFound {})
                },
                |_v| {
                    ex_fail_updated += 1;
                    Ok(())
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_334 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(NotFound {}) => true,
        };
        assert!(ex_fail_caught && ex_fail_made == 1 && ex_fail_updated == 0);
        assert!(ex_fail.len() == 12 && ex_fail.capacity() == 16 && ex_fail.growth_left == 0);
        assert!(!ex_fail.contains_str(&headroom_key));
        // Full 16-lane home group: positions 0..16 fill group 0 of a 128-slot table with 16
        // distinct-h2 long keys; positions 16..19 drive the three str write APIs.
        let group_keys = collect_group0_keys("cold_probe_full_group_long_key_", 19);
        let mut full_ensure = make_full_group0_map(&group_keys);
        let full_ens_idx = full_ensure.ensure_str(&group_keys[16], 80);
        assert!(full_ens_idx == 16 && full_ensure.len() == 17);
        assert_eq!(full_ensure.get_str(&group_keys[16]).unwrap_or(0), 80);
        assert!(full_ensure.ensure_str(&group_keys[16], 999) == 16 && full_ensure.len() == 17);
        assert_eq!(full_ensure.get_str(&group_keys[16]).unwrap_or(0), 80);
        assert!(keys_unique(&full_ensure));
        let mut full_insert = make_full_group0_map(&group_keys);
        full_insert.insert_str_view(&group_keys[17], 81);
        assert!(full_insert.len() == 17 && full_insert.get_str(&group_keys[17]).unwrap_or(0) == 81);
        full_insert.insert_str_view(&group_keys[17], 82);
        assert!(full_insert.len() == 17 && full_insert.get_str(&group_keys[17]).unwrap_or(0) == 82);
        assert!(keys_unique(&full_insert));
        let mut full_update = make_full_group0_map(&group_keys);
        let mut full_made: u64 = 0;
        let mut full_updated: u64 = 0;
        let full_upd_idx = rt::sure(full_update.update_or_insert_str(
            &group_keys[18],
            || -> Result<_, std::convert::Infallible> {
                full_made += 1;
                Ok(83)
            },
            |v| {
                full_updated += 1;
                *v += 1;
                Ok(())
            },
        ));
        assert!(
            full_upd_idx == 16 && full_update.len() == 17 && full_made == 1 && full_updated == 0
        );
        assert_eq!(full_update.get_str(&group_keys[18]).unwrap_or(0), 83);
        let full_upd_idx2 = rt::sure(full_update.update_or_insert_str(
            &group_keys[18],
            || -> Result<_, std::convert::Infallible> {
                full_made += 1;
                Ok(999)
            },
            |v| {
                full_updated += 1;
                *v += 1;
                Ok(())
            },
        ));
        assert!(
            full_upd_idx2 == 16 && full_update.len() == 17 && full_made == 1 && full_updated == 1
        );
        assert_eq!(full_update.get_str(&group_keys[18]).unwrap_or(0), 84);
        assert!(keys_unique(&full_update));
        Ok(())
    });
}

#[test]
fn map_tombstone_reindex_grows_near_max_load_and_keeps_cap_8_headroom() {
    // swar_mix(i << 38) & 0x1E == 0: every key below homes in group 0 of tables up to 512 slots.
    // n = 20 at cap 32 keeps headroom 24 - 20 == 4 == 32 / 8, so tombstone rebuilds stay at 32.
    let mut m20: Map<u64, u64> = Map::with_capacity(20);
    assert!(m20.capacity() == 32u64);
    for i in 0..20u64 {
        m20.insert(i << 38u64, i * 2u64 + 1u64);
    }
    assert!(m20.growth_left == 4u64);
    for r in 0..10u64 {
        assert!(m20.remove(&(r << 38u64)) == Some(r * 2u64 + 1u64));
        m20.insert((1000u64 + r) << 38u64, 100000u64 + r);
    }
    assert!(m20.capacity() == 32u64);
    assert!(m20.len() == 20u64);
    assert!(m20.growth_left == 4u64);
    for i in 10..20u64 {
        assert!(m20.get(&(i << 38u64)).unwrap_or(0) == i * 2u64 + 1u64);
    }
    for r in 0..10u64 {
        assert!(m20.get(&((1000u64 + r) << 38u64)).unwrap_or(0) == 100000u64 + r);
        assert!(!m20.contains(&(r << 38u64)));
    }
    // n = 21 at cap 32: 24 - 21 == 3 < 32 / 8, so a tombstone rebuild grows to 128 slots.
    let mut g21: Map<u64, u64> = Map::with_capacity(21);
    for i in 0..21u64 {
        g21.insert(i << 38u64, i * 2u64 + 1u64);
    }
    assert!(g21.capacity() == 32u64);
    assert!(g21.growth_left == 3u64);
    for r in 0..4u64 {
        assert!(g21.remove(&(r << 38u64)) == Some(r * 2u64 + 1u64));
        g21.insert((1000u64 + r) << 38u64, 100000u64 + r);
    }
    assert!(g21.capacity() == 128u64);
    assert!(g21.len() == 21u64);
    assert!(g21.growth_left == 75u64);
    for i in 4..21u64 {
        assert!(g21.get(&(i << 38u64)).unwrap_or(0) == i * 2u64 + 1u64);
    }
    for r in 0..4u64 {
        assert!(g21.get(&((1000u64 + r) << 38u64)).unwrap_or(0) == 100000u64 + r);
        assert!(!g21.contains(&(r << 38u64)));
    }
    // n = 23 at cap 32 (one growth slot): a tombstone rebuild grows to 128 slots.
    let mut g23: Map<u64, u64> = Map::with_capacity(23);
    for i in 0..23u64 {
        g23.insert(i << 38u64, i * 2u64 + 1u64);
    }
    assert!(g23.capacity() == 32u64);
    assert!(g23.growth_left == 1u64);
    for r in 0..2u64 {
        assert!(g23.remove(&(r << 38u64)) == Some(r * 2u64 + 1u64));
        g23.insert((1000u64 + r) << 38u64, 100000u64 + r);
    }
    assert!(g23.capacity() == 128u64);
    assert!(g23.len() == 23u64);
    assert!(g23.growth_left == 73u64);
    for i in 2..23u64 {
        assert!(g23.get(&(i << 38u64)).unwrap_or(0) == i * 2u64 + 1u64);
    }
    for r in 0..2u64 {
        assert!(g23.get(&((1000u64 + r) << 38u64)).unwrap_or(0) == 100000u64 + r);
        assert!(!g23.contains(&(r << 38u64)));
    }
    // A 128-slot table rebuilt at n = 22 must stay 128 (not shrink to 32 with 2 slots headroom).
    let mut sh: Map<u64, u64> = Map::with_capacity(95);
    for i in 0..96u64 {
        sh.insert(i << 38u64, i * 2u64 + 1u64);
    }
    assert!(sh.capacity() == 128u64);
    assert!(sh.len() == 96u64);
    assert!(sh.growth_left == 0u64);
    for i in 0..75u64 {
        assert!(sh.remove(&(i << 38u64)) == Some(i * 2u64 + 1u64));
    }
    assert!(sh.len() == 21u64);
    assert!(sh.growth_left == 0x8000_0000_0000_0000u64);
    sh.insert(1000u64 << 38u64, 100000u64);
    assert!(sh.capacity() == 128u64);
    assert!(sh.len() == 22u64);
    assert!(sh.growth_left == 74u64);
    for i in 75..96u64 {
        assert!(sh.get(&(i << 38u64)).unwrap_or(0) == i * 2u64 + 1u64);
    }
    assert!(sh.get(&(1000u64 << 38u64)).unwrap_or(0) == 100000u64);
    for i in 0..75u64 {
        assert!(!sh.contains(&(i << 38u64)));
    }
}
