//! Translated from `std.vec_tests`.
pub use crate::made::types::*;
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
        assert!(v.contains(&needle) == (at < r.len() as u64));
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
pub(crate) fn buf_push_0<T>(b: &mut Vec<T>, x: T) {
    let _budget = AllocBudget::new(0);
    b.push(x);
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
pub(crate) fn drop_tok(t: Tok) -> u64 {
    let Tok { id, label } = t;
    let _ = label;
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
pub(crate) fn expect_empty_tok(v: Vec<Tok>) {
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
pub(crate) fn push_0<T>(v: &mut Vec<T>, x: T) {
    let _budget = AllocBudget::new(0);
    v.push(x);
}

// std/vec_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn tok(id: u64, label: &str) -> Tok {
    Tok {
        id,
        label: rt::owned(&label),
    }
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
pub(crate) fn drop_front_0<T>(v: &mut Vec<T>, n: u64) {
    let _budget = AllocBudget::new(0);
    rt::vec_::drop_front(v, n);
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
pub(crate) fn remove_0<T>(v: &mut Vec<T>, i: u64) -> Result<T, NotFound> {
    let _budget = AllocBudget::new(0);
    remove_at(v, i)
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
pub(crate) fn swap_remove_0<T>(v: &mut Vec<T>, i: u64) -> Result<T, NotFound> {
    let _budget = AllocBudget::new(0);
    swap_remove_at(v, i)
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
pub(crate) fn try_remove_0<T>(v: &mut Vec<T>, i: u64) -> Option<T> {
    let _budget = AllocBudget::new(0);
    rt::vec_::try_remove(v, i)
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
