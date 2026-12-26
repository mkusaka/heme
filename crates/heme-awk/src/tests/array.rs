//! Port of `array_tests.blood`: one array, its iterators and its memory.
//!
//! Blood stores the parts of a value in pages of their own, numbers its string slots and
//! gives iterators positions. Here a position holds a whole `Value`, strings count their
//! references themselves and an iterator gives out keys, so the same facts are read off
//! those.

use super::*;
use crate::tests::*;
use crate::vm::ported::{add_count_to, add_num_to, frame_arrays};

/// Compares values bit by bit.
fn same_value(v: Option<&Value>, want: &Value) -> bool {
    match (v, want) {
        (Some(Value::Uninit), Value::Uninit) => true,
        (Some(Value::Num(a)), Value::Num(b)) => a.to_bits() == b.to_bits(),
        (Some(Value::Str(a)), Value::Str(b)) | (Some(Value::Input(a)), Value::Input(b)) => {
            a.as_bytes() == b.as_bytes()
        }
        _ => false,
    }
}

fn key(s: &(impl AsRef<[u8]> + ?Sized)) -> Key<'_> {
    Key::Text(s.as_ref())
}

fn set(a: &mut Array, k: impl AsRef<[u8]>, v: Value) {
    *a.entry(key(&k)) = v;
}

fn set_str(a: &mut Array, k: impl AsRef<[u8]>, v: &str) {
    set(a, k, Value::str(v.as_bytes()));
}

fn has(a: &Array, k: impl AsRef<[u8]>, want: &Value) -> bool {
    same_value(a.get(key(&k)), want)
}

fn num(x: f64) -> Value {
    Value::Num(x)
}

fn string(s: &str) -> Value {
    Value::str(s.as_bytes())
}

/// Entries of the table, and what it can hold before it grows.
fn slots(a: &Array) -> (usize, usize) {
    (a.table.len(), a.table.capacity())
}

/// Checks everything that must hold between the parts of an array.
fn check_arr_invariants(a: &Array) {
    let dense = a.dense.is_some();
    for (p, page) in a.vals.pages.iter().enumerate() {
        if p + 1 < a.vals.pages.len() {
            assert!(page.len() == PAGE);
        } else {
            assert!(page.len() <= PAGE);
        }
    }
    let total: usize = a.vals.pages.iter().map(Vec::len).sum();
    assert!(total == a.vals.len);
    if dense {
        assert!(a.keys.len == 0 && a.table.is_empty() && a.live == a.vals.len);
        return;
    }
    assert!(a.keys.len == a.vals.len);
    let mut live = 0;
    for (i, (k, v)) in a.keys.iter().zip(a.vals.iter()).enumerate() {
        if k.len == DEAD {
            assert!(matches!(v, Value::Uninit));
        } else {
            live += 1;
            assert!(a.hashed_at(a.texts.get(k)) == Some(i));
        }
    }
    assert!(live == a.live);
    assert!(a.table.len() == a.live);
    let mut seen = vec![false; a.vals.len];
    for i in &a.table {
        assert!(!std::mem::replace(&mut seen[*i as usize], true));
    }
}

/// Checks that exactly `extra` strings live besides those in `a`.
fn assert_balanced(a: &Array, before: usize, extra: usize) {
    check_arr_invariants(a);
    let mut blocks: Vec<*const u8> = a
        .vals
        .iter()
        .filter_map(|v| match v {
            Value::Str(s) | Value::Input(s) if s.len() > 0 => Some(s.as_bytes().as_ptr()),
            _ => None,
        })
        .collect();
    blocks.sort_unstable();
    blocks.dedup();
    assert!(crate::bstr::live() == before + blocks.len() + extra);
}

#[test]
fn array_basic_insert_get_overwrite_delete_and_key_edge_cases() {
    let live = crate::bstr::live();
    let mut arr = Array::default();
    assert!(arr.len() == 0);
    assert!(!arr.contains(key("missing")));
    assert!(arr.get(key("missing")).is_none());

    // Deleting from an empty array does nothing.
    arr.remove(key("missing"));
    assert!(arr.len() == 0 && arr.vals.len == 0 && arr.epoch == 0);

    // Keys of every short length 0..=12.
    let keys = [
        "",
        "a",
        "ab",
        "abc",
        "abcd",
        "abcde",
        "abcdef",
        "abcdefg",
        "abcdefgh",
        "abcdefghi",
        "abcdefghij",
        "abcdefghijk",
        "abcdefghijkl",
    ];
    for (i, k) in keys.iter().enumerate() {
        set(&mut arr, k, num(i as f64 * 10.0));
    }
    assert!(arr.len() == keys.len());
    assert!(crate::bstr::live() == live);
    for (i, k) in keys.iter().enumerate() {
        assert!(arr.contains(key(k)));
        assert!(has(&arr, k, &num(i as f64 * 10.0)));
    }

    // Embedded NUL bytes stay distinct.
    let (k1, k2) = (b"a\0b", b"a\0c");
    set(&mut arr, k1, num(111.0));
    set(&mut arr, k2, num(222.0));
    assert!(arr.len() == keys.len() + 2);
    assert!(has(&arr, k1, &num(111.0)));
    assert!(has(&arr, k2, &num(222.0)));

    // Deleting an absent key leaves the counts alone.
    let (entries, used) = (arr.vals.len, slots(&arr).0);
    arr.remove(key("not_there"));
    assert!(arr.vals.len == entries && slots(&arr).0 == used);

    // Overwrite and read twice.
    set(&mut arr, "abcd", num(-42.0));
    assert!(has(&arr, "abcd", &num(-42.0)));
    assert!(has(&arr, "abcd", &num(-42.0)));

    // Deleting the last key without an iteration resets the array at once.
    arr.remove(key(k1));
    arr.remove(key(k2));
    for k in keys {
        arr.remove(key(k));
        assert!(!arr.contains(key(k)));
    }
    assert!(arr.len() == 0);
    assert!(arr.vals.len == 0);
    assert!(slots(&arr).0 == 0);
    assert!(arr.epoch == 1);
    assert_balanced(&arr, live, 0);
}

#[test]
fn array_value_variants_str_id_pages_laziness_and_refcount_ownership() {
    let live = crate::bstr::live();
    let mut arr = Array::default();

    // Numbers, nothing and the empty string need no string.
    let (i53_min, i53_max) = (-9_007_199_254_740_992.0, 9_007_199_254_740_992.0);
    set(&mut arr, "u", Value::Uninit);
    set(&mut arr, "i_min", num(i53_min));
    set(&mut arr, "i_max", num(i53_max));
    set(&mut arr, "neg0", num(-0.0));
    set(&mut arr, "pos0", num(0.0));
    set(&mut arr, "inf", num(f64::INFINITY));
    set(&mut arr, "nan", num(f64::NAN));
    set(&mut arr, "empty_s", Value::Str(Str::EMPTY));
    assert!(crate::bstr::live() == live);

    assert!(has(&arr, "u", &Value::Uninit));
    assert!(has(&arr, "i_min", &num(i53_min)));
    assert!(has(&arr, "i_max", &num(i53_max)));
    assert!(has(&arr, "neg0", &num(-0.0)));
    assert!(has(&arr, "pos0", &num(0.0)));
    assert!(has(&arr, "inf", &num(f64::INFINITY)));
    assert!(matches!(arr.get(key("nan")), Some(Value::Num(x)) if x.is_nan()));
    assert!(has(&arr, "empty_s", &string("")));

    set(&mut arr, "k1", string("hello world"));
    assert!(crate::bstr::live() == live + 1);
    set(&mut arr, "k2", string("second string"));
    set(&mut arr, "kn", Value::input(b" 3.25 "));
    set(&mut arr, "kc", string("constant"));
    assert_balanced(&arr, live, 0);
    let kn = arr.get(key("kn")).unwrap();
    assert!(kn.num() == 3.25 && same_value(Some(kn), &Value::input(b" 3.25 ")));
    assert!(has(&arr, "kc", &string("constant")));

    // Assigning a value to itself keeps one reference.
    let dup = arr.get(key("k1")).unwrap().clone();
    set(&mut arr, "k1", dup);
    let refs = |v: &Value| match v {
        Value::Str(s) | Value::Input(s) => s.refs(),
        _ => 0,
    };
    assert!(refs(arr.get(key("k1")).unwrap()) == 1);
    assert_balanced(&arr, live, 0);
    assert!(has(&arr, "k1", &string("hello world")));

    // Share one string across 25 keys and a local.
    let shared = string("shared payload");
    for i in 0..25 {
        set(&mut arr, format!("sh_{i}"), shared.clone());
    }
    assert!(refs(&shared) == 26);
    assert_balanced(&arr, live, 0);

    // Overwrites release what was there.
    set(&mut arr, "k1", num(7.0));
    set(&mut arr, "k2", Value::input(b"99"));
    set(&mut arr, "kn", num(2.5));
    set(&mut arr, "sh_0", Value::Str(Str::EMPTY));
    set(&mut arr, "sh_1", Value::Uninit);
    arr.remove(key("sh_2"));
    arr.remove(key("kc"));
    assert!(refs(&shared) == 23);
    assert_balanced(&arr, live, 0);

    // Clearing releases the rest and keeps the empty first page for `split`.
    arr.clear();
    assert!(arr.len() == 0 && arr.vals.pages.len() == 1 && arr.vals.pages[0].is_empty());
    assert!(refs(&shared) == 1);
    drop(shared);
    assert_balanced(&arr, live, 0);
}

#[test]
fn array_get_or_vivify_and_add_num_semantics() {
    let live = crate::bstr::live();
    let mut arr = Array::default();

    // Looking an element up creates it.
    assert!(matches!(arr.entry(key("viv")), Value::Uninit));
    assert!(arr.len() == 1);
    assert!(arr.contains(key("viv")));

    // Looking it up again neither copies nor changes it.
    set_str(&mut arr, "viv", "keep");
    let Value::Str(v1) = arr.entry(key("viv")) else {
        panic!("not a string")
    };
    assert!(v1.as_bytes() == b"keep" && v1.refs() == 1);

    let mut add = |k: &str, x: f64| add_num_to(arr.entry(key(k)), x);
    assert!(add("cnt", 1.0) == 1.0);
    assert!(add("cnt", 0.5) == 1.5);
    assert!(add("cnt", 0.5) == 2.0);
    let r_z = add("z", -0.0);
    assert!(r_z == 0.0 && r_z.to_bits() == 0);
    assert!(has(&arr, "cnt", &num(2.0)));
    assert!(has(&arr, "z", &num(0.0)));

    set(&mut arr, "nz", num(-0.0));
    let r_nz = add_num_to(arr.entry(key("nz")), -0.0);
    assert!(r_nz.to_bits() == 1 << 63);
    assert!(has(&arr, "nz", &num(-0.0)));

    let i53_max = 9_007_199_254_740_992.0;
    set(&mut arr, "big", num(i53_max));
    assert!(add_num_to(arr.entry(key("big")), 3.0) == i53_max + 3.0);

    // Adding to text replaces it.
    for (k, v, x, want) in [
        ("sn", Value::input(b"42.5"), 7.5, 50.0),
        ("ds", string("  12.5xyz"), 2.5, 15.0),
        ("ns", string("nope"), 5.0, 5.0),
        ("cs", string("99abc"), 1.0, 100.0),
        ("es", Value::Str(Str::EMPTY), 3.0, 3.0),
    ] {
        set(&mut arr, k, v);
        assert!(add_num_to(arr.entry(key(k)), x) == want);
        assert!(has(&arr, k, &num(want)));
    }
    assert_balanced(&arr, live, 0);
    arr.clear();
    assert!(crate::bstr::live() == live);
}

#[test]
fn array_rehash_and_12k_keys_with_strings_and_balanced_pool() {
    let live = crate::bstr::live();
    let mut arr = Array::default();
    let n = 12_000;
    for i in 0..n {
        let v = if i % 2 == 0 {
            string(&format!("val_{i}"))
        } else {
            num(f64::from(i))
        };
        set(&mut arr, format!("key_{i}"), v);
    }
    assert!(arr.len() == n as usize);
    assert!(slots(&arr).1 >= n as usize);

    for i in 0..n {
        let want = if i % 2 == 0 {
            string(&format!("val_{i}"))
        } else {
            num(f64::from(i))
        };
        assert!(has(&arr, format!("key_{i}"), &want));
    }

    // Deleting two thirds of the keys compacts the array.
    for i in (0..n).filter(|i| i % 3 != 0) {
        arr.remove(key(&format!("key_{i}")));
    }
    assert!(arr.len() == n as usize / 3);
    assert_balanced(&arr, live, 0);

    arr.clear();
    assert!(arr.len() == 0);
    assert!(crate::bstr::live() == live);
}

#[test]
fn array_crosses_65536_entry_page_boundary_and_key_chunk_boundaries() {
    let mut arr = Array::default();

    // Into a second page.
    let n = PAGE + 500;
    for i in 0..n {
        set(&mut arr, format!("p{i}"), num(i as f64));
    }
    assert!(arr.len() == n);
    assert!(arr.keys.pages.len() == 2 && arr.vals.pages.len() == 2);
    assert!(arr.keys.pages[0].len() == PAGE);
    assert!(arr.keys.pages[1].len() == 500);

    for k in [0, 1, 65_535, 65_536, 65_537, n - 1] {
        assert!(has(&arr, format!("p{k}"), &num(k as f64)));
    }

    // Iteration across the page boundary visits every entry.
    let mut it = arr.iter_start();
    let mut visited = 0;
    while arr.iter_next(&mut it).is_some() {
        visited += 1;
    }
    arr.iter_end();
    assert!(visited == n);

    // Clearing drops a huge table and all pages but the first.
    arr.clear();
    assert!(slots(&arr).1 == 0);
    assert!(arr.keys.pages.len() == 1);
    assert!(arr.keys.pages[0].is_empty());

    // More than 1 MiB of key text, and one key of more than 1 MiB.
    let big_val = "x".repeat(8192);
    for i in 0..150 {
        set(&mut arr, format!("c{i}{big_val}"), num(f64::from(i)));
    }
    assert!(arr.texts.0.len() >= 2);
    assert!(has(&arr, format!("c149{big_val}"), &num(149.0)));

    let huge = "y".repeat(1_100_000);
    set(&mut arr, &huge, num(999.0));
    assert!(has(&arr, &huge, &num(999.0)));
    set(&mut arr, "after", num(1.0));
    assert!(has(&arr, &huge, &num(999.0)) && has(&arr, "after", &num(1.0)));

    arr.clear();
    assert!(arr.texts.0.len() == 1 && arr.texts.0[0].is_empty());

    // An oversized first chunk is dropped.
    let mut arr2 = Array::default();
    set(&mut arr2, &huge, num(1.0));
    assert!(arr2.texts.0.len() == 1);
    arr2.clear();
    assert!(arr2.texts.0.is_empty());
}

#[test]
fn array_for_in_copy_key_into_deletes_current_and_next_and_skips_reinserts() {
    let live = crate::bstr::live();
    let mut arr = Array::default();

    // Empty iteration.
    let mut it = arr.iter_start();
    let epoch = it.epoch;
    assert!(it.limit == 0 && arr.iters == 1);
    assert!(arr.iter_next(&mut it).is_none());
    arr.iter_end();
    assert!(arr.iters == 0 && arr.epoch == epoch);

    // Ten keys including the empty one.
    set_str(&mut arr, "", "empty");
    for i in 1..10 {
        let k = format!("k{i}");
        set_str(&mut arr, &k, &k);
    }
    assert!(arr.len() == 10);

    // Delete every other key when it is current, "k9" on the first step, and "k2" and
    // insert it again.
    let mut it = arr.iter_start();
    assert!(it.limit == 10 && arr.iters == 1);
    let (mut seen_k9, mut seen_k2, mut seen) = (false, 0, 0);
    while let Some(k) = arr.iter_next(&mut it) {
        let idx = it.at - 1;
        assert!(idx < it.limit);
        let k = k.as_bytes();
        seen += 1;
        if seen == 1 {
            arr.remove(key("k9"));
        }
        seen_k9 |= k == b"k9";
        if k == b"k2" {
            seen_k2 += 1;
            arr.remove(key("k2"));
            // This lands behind the limit and is not visited.
            set_str(&mut arr, "k2", "k2_new");
        } else if idx % 2 == 0 {
            arr.remove(key(k));
            assert!(arr.keys.get(idx).len == DEAD);
        }
    }
    assert!(!seen_k9);
    assert!(seen_k2 == 1);
    // All but "k9".
    assert!(seen == 9);
    assert!(arr.vals.len == 11);
    arr.iter_end();
    assert!(arr.iters == 0);

    assert!(has(&arr, "k2", &string("k2_new")));
    assert_balanced(&arr, live, 0);
    arr.clear();
    assert!(crate::bstr::live() == live);
}

#[test]
fn array_for_in_deleting_final_live_element_never_compacts_or_clears_early() {
    let live = crate::bstr::live();
    let mut arr = Array::default();
    set_str(&mut arr, "only", "one");
    let mut it = arr.iter_start();
    assert!(it.limit == 1 && arr.iters == 1);

    // Delete the last element while iterating.
    arr.remove(key("only"));
    assert!(arr.len() == 0);
    assert!(arr.vals.len == 1);
    assert!(arr.epoch == it.epoch);
    assert!(arr.iters == 1);

    // A new element lies behind the limit and is not visited.
    set_str(&mut arr, "fresh", "two");
    assert!(arr.vals.len == 2);
    assert!(arr.iter_next(&mut it).is_none());
    arr.iter_end();
    assert!(arr.iters == 0);
    assert!(arr.len() == 1);
    assert!(arr.contains(key("fresh")));
    assert_balanced(&arr, live, 0);

    // Deleting everything clears the array when the iteration ends.
    let mut it2 = arr.iter_start();
    arr.remove(key("fresh"));
    assert!(arr.len() == 0);
    assert!(arr.vals.len == 2);
    assert!(arr.epoch == it2.epoch);
    assert!(arr.iter_next(&mut it2).is_none());
    arr.iter_end();
    assert!(arr.iters == 0);
    assert!(arr.vals.len == 0);
    assert!(slots(&arr).0 == 0);
    assert!(arr.epoch == it2.epoch + 1);
    assert!(crate::bstr::live() == live);
}

#[test]
fn array_for_in_rehash_during_iteration_and_nested_deferred_compaction() {
    let live = crate::bstr::live();
    let mut arr = Array::default();
    for i in 0..200 {
        let k = format!("n_{i}");
        set_str(&mut arr, &k, &k);
    }

    let mut outer = arr.iter_start();
    let mut inner = arr.iter_start();
    assert!(arr.iters == 2);
    assert!(outer.limit == 200 && inner.limit == 200);

    // Delete all but one, far more than makes the array compact itself.
    for i in 1..200 {
        arr.remove(key(&format!("n_{i}")));
    }
    assert!(arr.len() == 1);
    assert!(arr.vals.len == 200);

    // The inner iterator sees only the first.
    assert!(
        arr.iter_next(&mut inner)
            .is_some_and(|k| k.as_bytes() == b"n_0")
    );
    assert!(arr.iter_next(&mut inner).is_none());

    // The outer one is still open, so nothing moves.
    arr.iter_end();
    assert!(arr.iters == 1);
    assert!(arr.vals.len == 200);

    // The table grows meanwhile.
    let before = slots(&arr).1;
    for i in 0..1_000 {
        set(&mut arr, format!("add_{i}"), num(f64::from(i)));
    }
    assert!(slots(&arr).1 > before);
    assert!(arr.vals.len == 1_200);
    for i in 0..1_000 {
        arr.remove(key(&format!("add_{i}")));
    }
    assert!(arr.vals.len == 1_200 && arr.len() == 1);

    assert!(
        arr.iter_next(&mut outer)
            .is_some_and(|k| k.as_bytes() == b"n_0")
    );
    assert!(arr.iter_next(&mut outer).is_none());

    // With the last iterator gone the array compacts itself and the table shrinks.
    arr.iter_end();
    assert!(arr.iters == 0);
    assert!(arr.len() == 1);
    assert!(arr.vals.len == 1);
    assert!(slots(&arr).0 == 1);
    assert!(slots(&arr).1 <= 16);
    assert!(has(&arr, "n_0", &string("n_0")));
    assert_balanced(&arr, live, 0);

    // The same with only numbers left.
    set(&mut arr, "n_0", num(42.0));
    for i in 0..100 {
        set(&mut arr, format!("t_{i}"), num(1.0));
    }
    arr.iter_start();
    for i in 0..100 {
        arr.remove(key(&format!("t_{i}")));
    }
    arr.iter_end();
    assert!(arr.len() == 1 && arr.vals.len == 1);
    assert!(has(&arr, "n_0", &num(42.0)));
    assert_balanced(&arr, live, 0);
    arr.clear();
    assert!(crate::bstr::live() == live);
}

#[test]
fn array_clear_during_for_in_invalidates_open_iterators() {
    let live = crate::bstr::live();
    let mut arr = Array::default();
    for i in 0..5 {
        set_str(&mut arr, format!("m{i}"), "v");
    }
    let mut it1 = arr.iter_start();
    let mut it2 = arr.iter_start();
    assert!(
        arr.iter_next(&mut it1)
            .is_some_and(|k| k.as_bytes() == b"m0")
    );

    // Clearing ends both and releases the strings.
    arr.clear();
    assert!(arr.iters == 2);
    assert!(arr.epoch == it1.epoch + 1);
    assert!(arr.len() == 0);

    // A new key in the first position is seen by neither.
    set_str(&mut arr, "after_clear", "new");
    assert!(arr.vals.len == 1);
    assert!(arr.iter_next(&mut it1).is_none());
    assert!(arr.iter_next(&mut it2).is_none());
    arr.iter_end();
    arr.iter_end();
    assert!(arr.iters == 0);
    assert!(arr.len() == 1 && arr.contains(key("after_clear")));

    assert_balanced(&arr, live, 0);
    arr.clear();
    assert!(crate::bstr::live() == live);
}

#[test]
fn array_compaction_on_insert_churn_with_active_iters_zero() {
    let live = crate::bstr::live();
    let mut arr = Array::default();
    set_str(&mut arr, "anchor", "stay");
    for round in 0..500 {
        let k = format!("churn_{round}");
        set_str(&mut arr, &k, "tmp");
        arr.remove(key(&k));
    }
    assert!(arr.len() == 1);
    assert!(arr.vals.len < 128);
    assert!(arr.contains(key("anchor")));
    assert_balanced(&arr, live, 0);
    arr.clear();
    assert!(crate::bstr::live() == live);
}

#[test]
fn array_keyed_sipkey_isolation_and_arraypool_reuse() {
    // Every array hashes with a seed of its own.
    let (mut a, mut b) = (Array::default(), Array::default());
    let mut diffs = 0;
    for i in 0..10 {
        let k = format!("iso_{i}");
        set(&mut a, &k, num(f64::from(i)));
        set(&mut b, &k, num(f64::from(i)));
        diffs += usize::from(a.hash(k.as_bytes()) != b.hash(k.as_bytes()));
    }
    assert!(diffs > 0);

    // Arrays of functions come back empty, without open iterations, and are used again.
    let live = crate::bstr::live();
    let (made, free) = frame_arrays(
        "function f(  x, y) {
            x[\"x\"] = \"pooled0\" 1; y[\"y\"] = \"pooled1\" 1
            for (k in x) return length(x) + length(y)
        }
        function g(  z) { z[\"z\"] = \"other\" 1; return length(z) }
        BEGIN { for (i = 0; i < 5; i++) s = s f() g(); print s }",
        "2121212121\n",
    );
    assert!(made == 2);
    assert!(free.len() == made);
    assert!(
        free.iter()
            .all(|(len, iters, epoch)| *len == 0 && *iters == 0 && *epoch >= 1)
    );
    assert!(crate::bstr::live() == live);
}

/// Blood adds to the integer in a slot directly and refuses to leave the exact range.
/// `add_count` does the same for counters; it cannot subtract.
#[test]
fn awkarray_add_int_at_i53_max_boundary_and_float_transition() {
    let live = crate::bstr::live();
    let i53_max = 9_007_199_254_740_992;
    let mut arr = Array::default();

    let iu = arr.position(key("u"));
    assert!(!add_count_to(arr.value_at(iu), i53_max + 1));
    assert!(matches!(arr.value_at(iu), Value::Uninit));
    assert!(add_count_to(arr.value_at(iu), 0));
    assert!(arr.value_at(iu).num() == 0.0);
    assert!(add_count_to(arr.value_at(iu), 7));
    assert!(has(&arr, "u", &num(7.0)));

    let near = 9_007_199_254_740_991;
    assert!(near + 1 == i53_max);
    let ib = arr.position(key("b"));
    let mut add = |n: usize| {
        let ok = add_count_to(arr.value_at(ib), n);
        (ok, arr.value_at(ib).num() as usize)
    };
    assert!(add(near) == (true, near));
    assert!(add(2) == (false, near));
    assert!(add(1) == (true, i53_max));
    assert!(add(0) == (true, i53_max));
    assert!(add(1) == (false, i53_max));
    assert!(add(2) == (false, i53_max));

    assert!(add_num_to(arr.value_at(ib), 2.0) == 9_007_199_254_740_994.0);
    assert!(!add_count_to(arr.value_at(ib), 1));

    // Text is left alone.
    let is = arr.position(key("s"));
    set_str(&mut arr, "s", "12");
    assert!(!add_count_to(arr.value_at(is), 1));
    assert!(has(&arr, "s", &string("12")));

    arr.clear();
    assert!(crate::bstr::live() == live);
}

#[test]
fn w33arr_uncompacted_rebuild_during_active_iteration_preserves_live_entries_and_clears_tombstones()
{
    let mut arr = Array::default();
    set(&mut arr, "keep", num(42.0));
    arr.iter_start();
    for i in 0..2000 {
        let k = format!("k{i}");
        set(&mut arr, &k, num(f64::from(i)));
        arr.remove(key(&k));
    }
    arr.iter_end();
    assert!(arr.len() == 1);
    assert!(slots(&arr).0 <= slots(&arr).1);
    assert!(has(&arr, "keep", &num(42.0)));
    assert!(arr.get(key("k0")).is_none());
    check_arr_invariants(&arr);
}

/// Blood's last-lookup cache, precomputed hashes and table sizes are private to its table
/// and have no counterpart. Iterating hands out strings here, so that part runs outside of
/// the budget.
fn exercise_array_zero_alloc(split: &Array, array: &mut Array, unlink: &mut Array) {
    let at = |s: &str| split.find(key(s));
    assert!(at("3") == Some(2));
    assert!(at("12") == Some(11));
    assert!(at("13").is_none());
    assert!(at("012").is_none());
    assert!(at("0").is_none());
    assert!(at("2x").is_none());

    assert!(array.len() == 3);
    assert!(array.contains(key("delta")));
    assert!(array.contains(key("beta")));
    assert!(array.contains(key("alpha")));
    assert!(!array.contains(key("gamma")));
    assert!(!array.contains(key("absent")));
    assert!(matches!(array.get(key("delta")), Some(Value::Num(4.0))));
    assert!(matches!(array.get(key("beta")), Some(Value::Str(s)) if s.as_bytes() == b"beta"));
    assert!(array.get(key("absent")).is_none());

    let mut it = array.iter_start();
    assert!(it.limit == 4 && it.epoch == array.epoch && array.iters == 1);
    it.epoch += 1;
    assert!(array.iter_next(&mut it).is_none());
    assert!(it.at == 0);
    array.iter_end();
    assert!(array.iters == 0);
    assert!(array.vals.len == 4);

    unlink.remove(key("second"));
    assert!(unlink.len() == 1);
    unlink.remove(key("absent"));
    unlink.remove(key("first"));
    assert!(unlink.len() == 0);
}

#[test]
fn bawk2_array_entry_points_perform_zero_heap_allocations() {
    let live = crate::bstr::live();
    let mut split = Array::default();
    split.fill([&b"p"[..]; 12].into_iter());
    let mut array = Array::default();
    set(&mut array, "alpha", num(1.0));
    set_str(&mut array, "beta", "beta");
    set(&mut array, "gamma", num(3.0));
    set(&mut array, "delta", num(4.0));
    array.remove(key("gamma"));
    let mut unlink = Array::default();
    let (first, second) = (Str::new(b"first"), Str::new(b"second"));
    set(&mut unlink, "first", Value::Str(first.clone()));
    set(&mut unlink, "second", Value::Str(second.clone()));
    assert!(first.refs() == 2 && second.refs() == 2);
    without_heap(|| exercise_array_zero_alloc(&split, &mut array, &mut unlink));
    assert!(first.refs() == 1 && second.refs() == 1);

    let mut it = array.iter_start();
    let mut next = || {
        array
            .iter_next(&mut it)
            .map(|k| (lossy(k.as_bytes()), it.at))
    };
    assert!(next() == Some(("alpha".into(), 1)));
    assert!(next() == Some(("beta".into(), 2)));
    assert!(next() == Some(("delta".into(), 4)));
    assert!(next().is_none());
    array.iter_end();

    drop((first, second, split, array, unlink));
    assert!(crate::bstr::live() == live);
}
