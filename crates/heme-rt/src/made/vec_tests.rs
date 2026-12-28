//! Translated from `std.vec_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn mixed_text(i: u64) -> Str {
    if i % 2 == 0 {
        rt::text(&[&"s", &i])
    } else {
        rt::text(&[&"item-", &i, &"-0123456789abcdefghij"])
    }
}

// std/vec_tests.blood
#[cfg(test)]
/// Drives `Vec` operations alongside a naive reference updated strictly via `push`/`set`/`truncate`.
#[cfg(test)]
pub(crate) fn walk_vec<T: PartialEq + Clone + Default>(
    t: &mut Tape,
    steps: u64,
    max_len: u64,
    mut val: impl FnMut(u64) -> T,
) -> Result<(), NotFound> {
    let mut v: Vec<T> = Vec::new();
    let mut r: Vec<T> = Vec::new();
    for _ in 0..steps {
        let n = r.len() as u64;
        let snap = rt::clone_vec(&v);
        let prev = rt::clone_vec(&r);
        match t.pick(14) {
            0 => {
                if n < max_len {
                    let x = val(t.pick(12));
                    v.push(x.clone());
                    r.push(x);
                }
            }
            1 => {
                let got: Option<T> = v.pop().ok_or(NotFound {}).ok();
                assert!(
                    got == (if n == 0 {
                        None
                    } else {
                        Some(rt::vec_tests::ref_remove(&mut r, n - 1)?)
                    })
                );
            }
            2 => {
                assert!(
                    rt::vec_tests::try_pop_0(&mut v)
                        == (if n == 0 {
                            None
                        } else {
                            Some(rt::vec_tests::ref_remove(&mut r, n - 1)?)
                        })
                );
            }
            3 => {
                if n < max_len {
                    let i = t.pick(n + 3);
                    let x = val(t.pick(12));
                    let ok = match 'try_2: {
                        match insert_at(&mut v, i, x.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        Ok(true)
                    } {
                        Ok(v) => v,
                        Err(NotFound {}) => false,
                    };
                    assert!(ok == (i <= n));
                    if i <= n {
                        rt::vec_tests::ref_insert(&mut r, i, x)?;
                    }
                }
            }
            4 => {
                let i = if t.bool() { t.pick(n + 2) } else { u64::MAX };
                let got: Option<T> = rt::vec_tests::remove_0(&mut v, i).ok();
                assert!(
                    got == (if i < n {
                        Some(rt::vec_tests::ref_remove(&mut r, i)?)
                    } else {
                        None
                    })
                );
            }
            5 => {
                let i = if t.bool() { t.pick(n + 2) } else { u64::MAX };
                assert!(
                    rt::vec_tests::try_remove_0(&mut v, i)
                        == (if i < n {
                            Some(rt::vec_tests::ref_remove(&mut r, i)?)
                        } else {
                            None
                        })
                );
            }
            6 => {
                let i = t.pick(n + 2);
                let got: Option<T> = rt::vec_tests::swap_remove_0(&mut v, i).ok();
                let want: Option<T> = if i < n {
                    let old = r[i as usize].clone();
                    let last = rt::vec_tests::ref_remove(&mut r, n - 1)?;
                    if i < n - 1 {
                        set_at(&mut r, i, last)?;
                    }
                    Some(old)
                } else {
                    None
                };
                assert!(got == want);
            }
            7 => {
                let i = if t.bool() { t.pick(n + 2) } else { u64::MAX };
                let x = val(t.pick(12));
                let got: Option<T> = rt::vec_tests::replace_0(&mut v, i, x.clone()).ok();
                let want: Option<T> = if i < n {
                    let old = r[i as usize].clone();
                    set_at(&mut r, i, x)?;
                    Some(old)
                } else {
                    None
                };
                assert!(got == want);
            }
            8 => {
                let i = t.pick(n + 2);
                let got: Option<T> = rt::vec_tests::take_0(&mut v, i).ok();
                let want: Option<T> = if i < n {
                    let old = r[i as usize].clone();
                    set_at(&mut r, i, Default::default())?;
                    Some(old)
                } else {
                    None
                };
                assert!(got == want);
            }
            9 => {
                if n > 0 {
                    let i = t.pick(n);
                    let j = t.pick(n);
                    v.swap(i as usize, j as usize);
                    let a = r[i as usize].clone();
                    let b = r[j as usize].clone();
                    set_at(&mut r, i, b)?;
                    set_at(&mut r, j, a)?;
                }
            }
            10 => {
                rt::vec_tests::reverse_0(&mut v);
                let out = (0..n)
                    .map(|k| r[(n - 1 - k) as usize].clone())
                    .collect::<Vec<_>>();
                r = out;
            }
            11 => {
                let d = if t.bool() { t.pick(n + 2) } else { u64::MAX };
                rt::vec_tests::drop_front_0(&mut v, d);
                let k = d.min(n);
                let out = (k..n).map(|i| r[i as usize].clone()).collect::<Vec<_>>();
                r = out;
            }
            12 => {
                let mut len_now = n;
                let mut has_adj = false;
                for i in 1..len_now {
                    if r[(i - 1) as usize] == r[i as usize] {
                        has_adj = true;
                    }
                }
                if !has_adj && len_now > 0 {
                    if len_now < max_len {
                        let at = t.pick(len_now);
                        let dup = r[at as usize].clone();
                        insert_at(&mut v, at, dup.clone())?;
                        rt::vec_tests::ref_insert(&mut r, at, dup)?;
                        len_now += 1;
                    } else if len_now >= 2 {
                        let at = t.pick(len_now - 1);
                        let dup = r[at as usize].clone();
                        set_at(&mut v, at + 1, dup.clone())?;
                        set_at(&mut r, at + 1, dup)?;
                    }
                }
                rt::vec_tests::dedup_0(&mut v);
                let mut out: Vec<T> = Vec::new();
                for i in 0..len_now {
                    if out.is_empty() || out[out.len() - 1] != r[i as usize] {
                        out.push(r[i as usize].clone());
                    }
                }
                r = out;
            }
            _ => {
                if t.bool() {
                    v.clear();
                    r.truncate(0);
                } else {
                    let k = t.pick((max_len - n + 1).min(4));
                    let more = (0..k).map(|_| val(t.pick(12))).collect::<Vec<_>>();
                    let ms = rt::clone_vec(&more);
                    rt::vec_::append_cloned(&mut v, &more);
                    assert!(more == ms);
                    for x in ms.iter() {
                        r.push(x.clone());
                    }
                }
            }
        }
        assert!(v == r);
        assert_eq!(v.len() as u64, r.len() as u64);
        assert!(v.is_empty() == r.is_empty());
        assert!(snap == prev);
        let q = t.pick(r.len() as u64 + 2);
        assert!(
            v.get(q as usize).cloned()
                == (if q < r.len() as u64 {
                    Some(r[q as usize].clone())
                } else {
                    None
                })
        );
        assert!(
            (match v.get(q as usize) {
                Some(got) => q < r.len() as u64 && *got == r[q as usize],
                None => q >= r.len() as u64,
            })
        );
        let needle = val(t.pick(12));
        let at = ('find_6: {
            for i in 0..r.len() as u64 {
                if r[i as usize] == needle {
                    break 'find_6 i;
                }
            }
            r.len() as u64
        });
        assert!(rt::vec_::contains(&v, &needle) == (at < r.len() as u64));
        let found: Option<u64> = rt::vec_::index_of(&v, &needle).ok();
        assert!(found == (if at < r.len() as u64 { Some(at) } else { None }));
    }
    assert!(v[..0].to_vec().is_empty());
    assert!(v[r.len()..r.len()].to_vec().is_empty());
    assert!(v[..r.len()].to_vec() == r);
    if r.len() >= 2 {
        let lo = 1 + t.pick(r.len() as u64 - 1);
        let hi = lo + 1 + t.pick(r.len() as u64 - lo);
        let ws = (lo..hi).map(|i| r[i as usize].clone()).collect::<Vec<_>>();
        assert!(v[lo as usize..hi as usize].to_vec() == ws);
    }
    assert!(v == r);
    Ok(())
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn drop_front_0<T>(v: &mut Vec<T>, n: u64) {
    let _budget = AllocBudget::new(0);
    rt::vec_::drop_front(v, n);
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn insert_0<T>(v: &mut Vec<T>, i: u64, x: T) -> Result<(), NotFound> {
    let _budget = AllocBudget::new(0);
    insert_at(v, i, x)
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn remove_0<T>(v: &mut Vec<T>, i: u64) -> Result<T, NotFound> {
    let _budget = AllocBudget::new(0);
    remove_at(v, i)
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn retain_item_lt3_0(v: &mut Vec<rt::vec_tests::Item>) {
    let _budget = AllocBudget::new(0);
    v.retain(|x| x.key < 3);
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn reverse_0<T>(v: &mut Vec<T>) {
    let _budget = AllocBudget::new(0);
    v.reverse();
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sort_0<T: Ord>(v: &mut Vec<T>) {
    let _budget = AllocBudget::new(0);
    rt::vec_::sort(v);
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sort_by_item_0(v: &mut Vec<rt::vec_tests::Item>) {
    let _budget = AllocBudget::new(0);
    rt::sure(rt::vec_::sort_by(
        v,
        |a, b| -> Result<_, std::convert::Infallible> { Ok(a.key.cmp(&b.key)) },
    ));
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn swap_remove_0<T>(v: &mut Vec<T>, i: u64) -> Result<T, NotFound> {
    let _budget = AllocBudget::new(0);
    swap_remove_at(v, i)
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_get_view_0(
    nums: &Vec<u64>,
    words: &Vec<Str>,
    want0: &str,
    want1: &str,
    items: &Vec<rt::vec_tests::Item>,
) {
    let _budget = AllocBudget::new(0);
    assert!(
        (match nums.get(0) {
            Some(v) => *v == 10,
            None => false,
        })
    );
    assert!(
        (match nums.get(1) {
            Some(v) => *v == 20,
            None => false,
        })
    );
    assert!(
        (match nums.get(2) {
            Some(v) => *v == 30,
            None => false,
        })
    );
    assert!(matches!(nums.get(3), None));
    assert!(
        (match words.get(0) {
            Some(v) => v == want0 && v.len() == want0.len(),
            None => false,
        })
    );
    assert!(
        (match words.get(1) {
            Some(v) => v == want1 && v.len() == want1.len(),
            None => false,
        })
    );
    assert!(matches!(words.get(2), None));
    assert!(
        (match items.get(0) {
            Some(it) => it.key == 100 && it.name == "first" && it.id == 1,
            None => false,
        })
    );
    assert!(
        (match items.get(1) {
            Some(it) => it.key == 200 && it.name == "second" && it.id == 2,
            None => false,
        })
    );
    assert!(matches!(items.get(2), None));
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn get_cloned_0<T: Clone>(v: &Vec<T>, i: u64) -> Option<T> {
    let _budget = AllocBudget::new(0);
    v.get(i as usize).cloned()
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn owned_text(s: &str) -> Str {
    let mut out = Str::with_capacity(s.len() + 1);
    out.push_str(s);
    out
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn replace_0<T>(v: &mut Vec<T>, i: u64, x: T) -> Result<T, NotFound> {
    let _budget = AllocBudget::new(0);
    rt::vec_::replace(v, i, x)
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn take_0<T: Default>(v: &mut Vec<T>, i: u64) -> Result<T, NotFound> {
    let _budget = AllocBudget::new(0);
    rt::vec_::take(v, i)
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn try_remove_0<T>(v: &mut Vec<T>, i: u64) -> Option<T> {
    let _budget = AllocBudget::new(0);
    rt::vec_::try_remove(v, i)
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn dedup_0<T: PartialEq>(v: &mut Vec<T>) {
    let _budget = AllocBudget::new(0);
    rt::vec_::dedup(v);
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn dedup_decade_0(v: &mut Vec<u64>) {
    let _budget = AllocBudget::new(0);
    rt::sure(rt::vec_::dedup_by(
        v,
        |&a, &b| -> Result<_, std::convert::Infallible> { Ok(a / 10 == b / 10) },
    ));
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn copy_within_0<T: Copy>(v: &mut Vec<T>, at: u64, from: u64, count: u64) {
    let _budget = AllocBudget::new(0);
    copy_within(v, at, from, count);
}

// std/vec_tests.blood
#[cfg(test)]
// --- Shared constants ---------------------------------------------------------------------------
#[cfg(test)]
pub const BLOCK_LENS: [u64; 9] = [0, 1, 15, 16, 17, 31, 32, 33, 65];

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn bsearch_0<T: Ord>(v: &Vec<T>, x: &T) -> Result<u64, NotFound> {
    let _budget = AllocBudget::new(0);
    rt::vec_::binary_search(v, x)
}

// std/vec_tests.blood
#[cfg(test)]
// --- General helpers ----------------------------------------------------------------------------
#[cfg(test)]
pub(crate) fn row_text(i: u64) -> Str {
    rt::text(&[&"row-", &i])
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static BULK_ROUND: std::sync::LazyLock<u64> =
    std::sync::LazyLock::new(|| rt::vec_tests::bulk_round());

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn bulk_round() -> u64 {
    let mut v: Vec<u64> = Vec::new();
    v.push(1);
    v.push(2);
    v.push(3);
    v.extend_from_slice(&vec![4, 5]);
    let gone = match remove_at(&mut v, 0) {
        Ok(v) => v,
        Err(NotFound {}) => return 0,
    };
    let ok = match 'try_1: {
        match insert_at(&mut v, 0, 9) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(NotFound {}) => false,
    };
    if !ok {
        return 0;
    }
    let mut sum: u64 = 0;
    for &x in v.iter() {
        sum += x;
    }
    sum * 10 + gone
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const PUSH_BULK_LENS: [u64; 4] = [127, 128, 129, 256];

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_push_case(pre: &Vec<u8>, src: &[u8], off: u64, n: u64, cap: u64) {
    let mut v: Vec<u8> = Vec::with_capacity(cap as usize);
    for &b in pre.iter() {
        v.push(b);
    }
    v.extend_from_slice(&src[off as usize..(off + n) as usize]);
    assert_eq!(v.len() as u64, pre.len() as u64 + n);
    for i in 0..pre.len() as u64 {
        assert_eq!(v[i as usize], pre[i as usize]);
    }
    for i in 0..n {
        assert_eq!(v[(pre.len() as u64 + i) as usize], src[(off + i) as usize]);
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn write_spare_empty_0(v: &mut Vec<u8>) -> u64 {
    let _budget = AllocBudget::new(0);
    write_spare(v, 0, |w| {
        assert_eq!(w.capacity(), 0);
        assert_eq!(w.remaining(), 0);
        assert_eq!(w.written_len(), 0);
    })
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn write_zeroed_empty_0(v: &mut Vec<u8>) -> u64 {
    let _budget = AllocBudget::new(0);
    rt::sure(rt::write_zeroed_u8(
        v,
        0,
        |dst| -> Result<_, std::convert::Infallible> {
            assert_eq!(dst.len() as u64, 0);
            Ok(0)
        },
    ))
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn write_zeroed_warm_0(v: &mut Vec<u8>, n: u64) -> u64 {
    let _budget = AllocBudget::new(0);
    rt::sure(rt::write_zeroed_u8(
        v,
        n,
        |dst| -> Result<_, std::convert::Infallible> {
            for i in 0..n {
                assert_eq!(dst[i as usize], 0);
            }
            dst[0] = 0x11;
            dst[(n - 1) as usize] = 0x7F;
            Ok(n)
        },
    ))
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn trip() -> Result<(), Boom> {
    Err(Boom {})
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const SORT_BIG_LENS: [u64; 11] = [0, 1, 2, 32, 33, 64, 100, 128, 256, 257, 320];

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const SORT_BY_LENS: [u64; 12] = [0, 1, 2, 15, 16, 17, 63, 64, 128, 255, 256, 257];

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const SORT_REF_LENS: [u64; 16] = [
    0, 1, 2, 3, 15, 16, 17, 31, 32, 33, 48, 64, 65, 128, 129, 260,
];

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const SORT_SMALL_LENS: [u64; 21] = [
    0, 1, 2, 3, 15, 16, 17, 32, 33, 48, 63, 64, 65, 99, 100, 128, 129, 255, 256, 257, 400,
];

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn build_rows(mode: u64, n: u64, seed: u64) -> Vec<rt::vec_tests::Row> {
    (0..n)
        .map(|i| rt::vec_tests::Row {
            key: rt::vec_tests::ord_key(mode, i, n, seed),
            tag: i,
            text: rt::vec_tests::row_text(i),
        })
        .collect::<Vec<_>>()
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn build_small_rows(mode: u64, n: u64, seed: u64) -> Vec<SmallOrd> {
    (0..n)
        .map(|i| SmallOrd {
            key: rt::vec_tests::ord_key(mode, i, n, seed) as u32,
            tag: i as u32,
        })
        .collect::<Vec<_>>()
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_row_stable(v: &Vec<rt::vec_tests::Row>, n: u64) {
    assert_eq!(v.len() as u64, n);
    let mut seen: Vec<bool> = vec![false; n as usize];
    for i in 0..n {
        let t = v[i as usize].tag;
        assert!(t < n);
        assert!(!seen[t as usize]);
        assert_eq!(&*v[i as usize].text, &*rt::vec_tests::row_text(t));
        seen[t as usize] = true;
        if i > 0 {
            assert!(v[(i - 1) as usize].key <= v[i as usize].key);
            assert!(
                (v[(i - 1) as usize].key != v[i as usize].key
                    || v[(i - 1) as usize].tag < v[i as usize].tag)
            );
        }
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_small_stable(v: &Vec<SmallOrd>, n: u64) {
    assert_eq!(v.len() as u64, n);
    let mut seen: Vec<bool> = vec![false; n as usize];
    for i in 0..n {
        let t = v[i as usize].tag as u64;
        assert!(t < n);
        assert!(!seen[t as usize]);
        seen[t as usize] = true;
        if i > 0 {
            assert!(v[(i - 1) as usize].key <= v[i as usize].key);
            assert!(
                (v[(i - 1) as usize].key != v[i as usize].key
                    || v[(i - 1) as usize].tag < v[i as usize].tag)
            );
        }
    }
}

// std/vec_tests.blood
#[cfg(test)]
/// Key shapes: 0 scrambled with ties, 1 ascending, 2 descending, 3 descending with ties, 4 equal, 5 alternating 0/1.
#[cfg(test)]
pub(crate) fn ord_key(mode: u64, i: u64, n: u64, seed: u64) -> u64 {
    match mode {
        0 => {
            (i.wrapping_mul(6364136223846793005).wrapping_add(seed) >> 33)
                % (if n > 7 { n / 4 + 1 } else { 3 })
        }
        1 => i,
        2 => n - 1 - i,
        3 => (n - 1 - i) / 3,
        4 => 7,
        _ => i & 1,
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ref_sort(a: &mut Vec<u64>) -> Result<(), NotFound> {
    let n = a.len() as u64;
    for i in 0..n {
        let mut m = i;
        for j in i + 1..n {
            if a[j as usize] < a[m as usize] {
                m = j;
            }
        }
        if m != i {
            let ai = a[i as usize];
            let am = a[m as usize];
            set_at(a, i, am)?;
            set_at(a, m, ai)?;
        }
    }
    Ok(())
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sort_by_row_0(v: &mut Vec<rt::vec_tests::Row>) {
    let _budget = AllocBudget::new(0);
    rt::sure(rt::vec_::sort_by(
        v,
        |a, b| -> Result<_, std::convert::Infallible> { Ok(a.key.cmp(&b.key)) },
    ));
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sort_by_tier<T: Ord>(v: &mut Vec<T>, n: u64, mode: u64) {
    if n <= 256 || mode == 1 || mode == 2 || mode == 4 {
        rt::vec_tests::sort_0(v);
    } else {
        let a0 = heap_allocs();
        rt::vec_tests::sort_1(v);
        assert_eq!(heap_allocs(), a0 + 1);
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_compaction_failure(stop: u64, expected: &Vec<u64>) {
    let mut values: Vec<u64> = vec![10, 20, 21, 22, 30, 31, 40];
    let mut retained = rt::clone_vec(&values);
    assert!(
        (match 'try_1: {
            match rt::vec_::retain(&mut retained, |&x| -> Result<_, Boom> {
                if x == stop {
                    rt::vec_tests::trip()?;
                }
                Ok(x % 10 == 0)
            }) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Boom {}) => true,
        })
    );
    assert!(retained == *expected);
    if stop == values[0] {
        return;
    }
    assert!(
        (match 'try_2: {
            match rt::vec_::dedup_by(&mut values, |&a, &b| -> Result<_, Boom> {
                if b == stop {
                    rt::vec_tests::trip()?;
                }
                Ok(a / 10 == b / 10)
            }) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Boom {}) => true,
        })
    );
    assert!(values == *expected);
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn run_dedup_by_boom(rows: &mut Vec<Vec<u8>>, stop: u8) -> Result<(), Boom> {
    let _budget = AllocBudget::new(0);
    rt::vec_tests::forward_dedup_by(rows, |a, b| -> Result<_, Boom> {
        if b[1] == stop {
            rt::vec_tests::trip()?;
        }
        Ok(a[0] == b[0])
    })
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn run_retain_boom(words: &mut Vec<Str>, stop: &str) -> Result<(), Boom> {
    let _budget = AllocBudget::new(0);
    rt::vec_tests::forward_retain(words, |s| -> Result<_, Boom> {
        if s.ends_with(stop) {
            rt::vec_tests::trip()?;
        }
        Ok(s.ends_with("1"))
    })
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static RESERVE_SEED: std::sync::LazyLock<Vec<u8>> =
    std::sync::LazyLock::new(|| rt::vec_tests::build_reserve_seed());

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn buf_push_u64_0(b: &mut Vec<u64>, n: u64, scale: u64, bias: u64) {
    let _budget = AllocBudget::new(0);
    for i in 0..n {
        b.push(i * scale + bias);
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn buf_push_u8_0(b: &mut Vec<u8>, n: u64, mask: u64, bias: u64) {
    let _budget = AllocBudget::new(0);
    for i in 0..n {
        b.push(((i + bias) & mask) as u8);
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn buf_reserve_0<T>(b: &mut Vec<T>, spare: u64) {
    let _budget = AllocBudget::new(0);
    buf_reserve(b, spare);
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn buf_reserve_1<T>(b: &mut Vec<T>, spare: u64) {
    let _budget = AllocBudget::new(1);
    buf_reserve(b, spare);
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_buf_reserve_u8(b: &mut Vec<u8>, spare: u64, mask: u64) {
    let before = b.len() as u64;
    let a0 = heap_allocs();
    rt::vec_tests::buf_reserve_1(b, spare);
    assert_eq!(heap_allocs(), a0 + 1);
    rt::vec_tests::buf_push_u8_0(b, spare, mask, 0);
    assert_eq!(b.len() as u64, before + spare);
    for i in 0..spare {
        assert_eq!(b[(before + i) as usize], (i & mask) as u8);
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_vec_reserve_u8(v: &mut Vec<u8>, spare: u64) {
    let before = v.len() as u64;
    let a0 = heap_allocs();
    rt::vec_tests::reserve_1(v, spare);
    assert_eq!(heap_allocs(), a0 + 1);
    rt::vec_tests::push_u8_0(v, spare, 255);
    assert_eq!(v.len() as u64, before + spare);
    for i in 0..spare {
        assert_eq!(v[(before + i) as usize], (i & 255) as u8);
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn push_u64_0(v: &mut Vec<u64>, n: u64, bias: u64) {
    let _budget = AllocBudget::new(0);
    for i in 0..n {
        v.push(bias + i);
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn reserve_0<T>(v: &mut Vec<T>, spare: u64) {
    let _budget = AllocBudget::new(0);
    buf_reserve(v, spare);
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn filter_evens_1(v: &Vec<u64>) -> Vec<u64> {
    let _budget = AllocBudget::new(1);
    rt::vec_::filter(v, |&x| x % 2 == 0)
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn filter_gt_0(v: &Vec<u64>, lo: u64) -> Vec<u64> {
    let _budget = AllocBudget::new(0);
    rt::vec_::filter(v, |&x| x > lo)
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn filter_gt_1(v: &Vec<u64>, lo: u64) -> Vec<u64> {
    let _budget = AllocBudget::new(1);
    rt::vec_::filter(v, |&x| x > lo)
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn buf_clear_0<T>(b: &mut Vec<T>) {
    let _budget = AllocBudget::new(0);
    b.clear();
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn buf_push_0<T>(b: &mut Vec<T>, x: T) {
    let _budget = AllocBudget::new(0);
    b.push(x);
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn drain_atom_sum(v: Vec<Atomic<u64>>) -> u64 {
    let mut s: u64 = 0;
    v.into_iter().for_each(|a| {
        s += a.into_inner();
    });
    s
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn drop_tok(t: rt::vec_tests::Tok) -> u64 {
    let rt::vec_tests::Tok { id, label } = t;
    let _ = label;
    id
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn drop_zst(z: LinZst) {
    let LinZst {} = z;
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn expect_empty_atom(v: Vec<Atomic<u64>>) {
    assert!(
        (match rt::into_empty(v) {
            Ok(_) => true,
            Err(l) => {
                let _ = rt::vec_tests::drain_atom_sum(l);
                false
            }
        })
    );
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn expect_empty_tok(v: Vec<rt::vec_tests::Tok>) {
    assert!(
        (match rt::into_empty(v) {
            Ok(_) => true,
            Err(l) => {
                l.into_iter().for_each(|t| {
                    let _ = rt::vec_tests::drop_tok(t);
                });
                false
            }
        })
    );
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn pop_tok_sum(v: &mut Vec<rt::vec_tests::Tok>) -> u64 {
    let mut s: u64 = 0;
    let rem = v.len() as u64;
    for _ in 0..rem {
        let ok = match 'try_2: {
            s += rt::vec_tests::drop_tok(match v.pop().ok_or(NotFound {}) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            });
            Ok(true)
        } {
            Ok(v) => v,
            Err(NotFound {}) => false,
        };
        assert!(ok);
    }
    assert!(v.is_empty());
    s
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn push_atom_lin_0(v: &mut Vec<Atomic<u64>>, n: u64, scale: u64, bias: u64) {
    let _budget = AllocBudget::new(0);
    for i in 0..n {
        v.push(rt::Atomic::new(i * scale + bias));
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn push_tok_short_0(v: &mut Vec<rt::vec_tests::Tok>, n: u64) {
    let _budget = AllocBudget::new(0);
    for i in 0..n {
        v.push(rt::vec_tests::Tok {
            id: i,
            label: Str::lit("short"),
        });
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn reserve_1<T>(v: &mut Vec<T>, spare: u64) {
    let _budget = AllocBudget::new(1);
    buf_reserve(v, spare);
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn tok(id: u64, label: &str) -> rt::vec_tests::Tok {
    rt::vec_tests::Tok {
        id,
        label: rt::owned(&label),
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn with_capacity_1<T>(cap: u64) -> Vec<T> {
    let _budget = AllocBudget::new(1);
    Vec::with_capacity(cap as usize)
}

// std/vec_tests.blood
#[cfg(test)]
// --- Budgeted wrappers --------------------------------------------------------------------------
#[cfg(test)]
pub(crate) fn with_capacity_zero_0<T>() -> Vec<T> {
    let _budget = AllocBudget::new(0);
    Vec::with_capacity(0)
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn drain_ord(v: Vec<LinOrd>) {
    v.into_iter().for_each(|t| {
        let _ = rt::vec_tests::drop_ord(t);
    });
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn drop_byte(b: LinByte) -> u8 {
    let LinByte { val } = b;
    val
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn drop_ord(t: LinOrd) -> u64 {
    let LinOrd { id } = t;
    id
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn expect_empty_byte(v: Vec<LinByte>) {
    assert!(
        (match rt::into_empty(v) {
            Ok(_) => true,
            Err(l) => {
                l.into_iter().for_each(|b| {
                    let _ = rt::vec_tests::drop_byte(b);
                });
                false
            }
        })
    );
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn expect_empty_ord(v: Vec<LinOrd>) {
    assert!(
        (match rt::into_empty(v) {
            Ok(_) => true,
            Err(l) => {
                rt::vec_tests::drain_ord(l);
                false
            }
        })
    );
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn push_0<T>(v: &mut Vec<T>, x: T) {
    let _budget = AllocBudget::new(0);
    v.push(x);
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn push_atom_0(v: &mut Vec<Atomic<u64>>, n: u64, scale: u64, bias: u64) {
    let _budget = AllocBudget::new(0);
    for i in 0..n {
        v.push(rt::Atomic::new(i * scale + bias));
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn drop_opt_tok(o: Option<rt::vec_tests::Tok>) -> u64 {
    match o {
        None => 0,
        Some(t) => rt::vec_tests::drop_tok(t),
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn try_pop_0<T>(v: &mut Vec<T>) -> Option<T> {
    let _budget = AllocBudget::new(0);
    v.pop()
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn unpack_opt_tok(o: Option<rt::vec_tests::Tok>) -> (u64, Str) {
    match o {
        None => (0, Str::new()),
        Some(t) => rt::vec_tests::unpack_tok(t),
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn unpack_tok(t: rt::vec_tests::Tok) -> (u64, Str) {
    let rt::vec_tests::Tok { id, label } = t;
    (id, label)
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const PUSH_LE_CASES: [(u64, u64); 9] = [
    (0x1122_3344_5566_7788, 0),
    (0xAA, 1),
    (0xCCBB, 2),
    (0xFFEEDD, 3),
    (0x4433_2211, 4),
    (0x5544_3322_11, 5),
    (0x6655_4433_2211, 6),
    (0x7766_5544_3322_11, 7),
    (0x8877_6655_4433_2211, 8),
];

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const COPY_WITHIN_TRAPS: [CopyTrap; 8] = [
    CopyTrap {
        cap: 16,
        len: 5,
        at: 2,
        from: 0,
        count: 5,
    },
    CopyTrap {
        cap: 16,
        len: 5,
        at: 6,
        from: 0,
        count: 0,
    },
    CopyTrap {
        cap: 16,
        len: 5,
        at: 0,
        from: 6,
        count: 0,
    },
    CopyTrap {
        cap: 5,
        len: 5,
        at: 0,
        from: 3,
        count: 3,
    },
    CopyTrap {
        cap: 5,
        len: 5,
        at: u64::MAX,
        from: 0,
        count: 1,
    },
    CopyTrap {
        cap: 5,
        len: 5,
        at: 0,
        from: u64::MAX,
        count: 1,
    },
    CopyTrap {
        cap: 5,
        len: 5,
        at: 1,
        from: 0,
        count: u64::MAX,
    },
    CopyTrap {
        cap: 8,
        len: 0,
        at: 0,
        from: 0,
        count: 1,
    },
];

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn slice_borrowed_empty(w: &SliceWrap, xs: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>) {
    let _budget = AllocBudget::new(0);
    (
        rt::vec_tests::slice_peek(w).v[..0].to_vec(),
        (&xs[..1])[0][..0].to_vec(),
    )
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn slice_run_cb(cb: impl FnOnce() -> u64) -> u64 {
    cb()
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn slice_rval_empty(n: u64) -> Vec<u8> {
    let _budget = AllocBudget::new(1);
    vec![1u8; n as usize][..0].to_vec()
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn slice_rval_some(n: u64, sl: u64) -> Vec<u8> {
    let _budget = AllocBudget::new(2);
    vec![1u8; n as usize][..sl as usize].to_vec()
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn slice_wrap_clone<T: Clone>(v: &Vec<T>, from: u64, to: u64) -> Vec<T> {
    v[from as usize..to as usize].to_vec()
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ref_insert<T: Clone>(r: &mut Vec<T>, i: u64, x: T) -> Result<(), NotFound> {
    let mut k = r.len() as u64;
    r.push(x.clone());
    while k > i {
        let prev = r[(k - 1) as usize].clone();
        set_at(r, k, prev)?;
        k -= 1;
    }
    set_at(r, i, x)
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ref_remove<T: Clone>(r: &mut Vec<T>, i: u64) -> Result<T, NotFound> {
    let out = r[i as usize].clone();
    let n = r.len() as u64;
    for k in i + 1..n {
        let next = r[k as usize].clone();
        set_at(r, k - 1, next)?;
    }
    r.truncate((n - 1) as usize);
    Ok(out)
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sort_1<T: Ord>(v: &mut Vec<T>) {
    let _budget = AllocBudget::new(1);
    rt::vec_::sort(v);
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn forward_dedup_by<E>(
    v: &mut Vec<Vec<u8>>,
    mut same: impl FnMut(&Vec<u8>, &Vec<u8>) -> Result<bool, E>,
) -> Result<(), E> {
    rt::vec_::dedup_by(v, &mut same)
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn forward_retain<E>(
    v: &mut Vec<Str>,
    mut keep: impl FnMut(&str) -> Result<bool, E>,
) -> Result<(), E> {
    rt::vec_::retain(v, |s: &Str| keep(s))
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn build_reserve_seed() -> Vec<u8> {
    let mut b: Vec<u8> = Vec::new();
    b.push(10);
    b.push(20);
    b.push(30);
    b
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn push_u8_0(v: &mut Vec<u8>, n: u64, mask: u64) {
    let _budget = AllocBudget::new(0);
    for i in 0..n {
        v.push((i & mask) as u8);
    }
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn slice_peek(w: &SliceWrap) -> &SliceWrap {
    w
}

// std/vec_tests.blood
// --- Types --------------------------------------------------------------------------------------
/// Owning `> 8`-byte key-only `Ord` row without `Eq` (indirect sort path, no `Eq` bound).
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct Row {
    pub key: u64,
    pub tag: u64,
    pub text: Str,
}

// std/vec_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct Nil {}

// std/vec_tests.blood
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg(test)]
pub struct Item {
    pub key: u64,
    pub name: Str,
    pub id: u64,
}

// std/vec_tests.blood
#[derive(Debug)]
#[cfg(test)]
pub struct Tok {
    pub id: u64,
    pub label: Str,
}
