//! Every path of the sorts that works on addresses, with lengths on both sides of each limit. The tests are small enough for Miri, which looks for
//! undefined behavior in them. What the sorts have to answer is worked out by the stable sort of Rust.
use crate::*;
use std::cmp::Ordering;

/// Numbers that repeat and use all bytes (`mask`), from a generator with a fixed seed.
fn mixed(n: usize, mask: u64) -> Vec<u64> {
    let mut x = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    (0..n).map(|_| next() & mask).collect()
}
const ALL: u64 = u64::MAX;
/// All bytes vary, only the lowest one, only the highest one, and two far apart.
const MASKS: [u64; 4] = [ALL, 0xff, 0xff << 56, 0xff00_0000_0000_00ff];

fn check<T: Clone + PartialEq + std::fmt::Debug>(
    given: &[T],
    sort: impl FnOnce(&mut [T]),
    cmp: impl Fn(&T, &T) -> Ordering,
    what: &str,
) {
    let mut want = given.to_vec();
    want.sort_by(cmp);
    let mut got = given.to_vec();
    sort(&mut got);
    assert_eq!(got, want, "{what} with {} items", given.len());
}
fn numbers<T: Ord + Copy + std::fmt::Debug>(
    n: usize,
    mask: u64,
    from: impl Fn(u64) -> T,
    sort: impl Fn(&mut [T]),
) {
    let given: Vec<T> = mixed(n, mask).into_iter().map(from).collect();
    check(&given, &sort, T::cmp, "mixed");
    let mut runs = given;
    runs.sort();
    check(&runs, &sort, T::cmp, "sorted");
    runs.reverse();
    check(&runs, &sort, T::cmp, "reversed");
}

/// `radix_insertion` up to 16 or 64 items, then one of the radix sorts.
#[test]
fn numbers_by_radix_around_the_limits_of_small_inputs() {
    for n in [2, 3, 16, 17, 64, 65, 255, 256, 257] {
        for mask in MASKS {
            numbers(n, mask, |x| x, slice::sort_u64);
            numbers(n, mask, |x| x as i64, slice::sort_i64);
            numbers(n, mask, |x| x, slice::sort_unstable);
            numbers(n, mask, |x| (x >> 8) as u32, slice::sort_unstable);
            numbers(n, mask, |x| x as i32, slice::sort_unstable);
        }
    }
}
/// The limits of the arrays on the stack: 512, 1,024 and 4,096 items.
#[test]
fn numbers_by_radix_around_the_limits_of_the_stack() {
    for n in [511, 512, 1024, 1025, 4096, 4097] {
        numbers(n, ALL, |x| x, slice::sort_u64);
        numbers(n, ALL, |x| x, slice::sort_unstable);
        numbers(n, ALL, |x| x as u32, slice::sort_unstable);
    }
}
/// The first bytes first, and on the heap from 16,385 items on.
#[test]
fn numbers_by_radix_around_the_limit_of_the_heap() {
    for n in [16384, 16385] {
        numbers(n, ALL, |x| x, slice::sort_u64);
        numbers(n, ALL, |x| x, slice::sort_unstable);
    }
}
#[test]
fn floats_by_their_bits() {
    let key = |a: &f64, b: &f64| f64_cmp(*a, *b);
    for n in [2, 16, 17, 64, 65, 256, 257, 512] {
        let mut given: Vec<f64> = mixed(n, ALL)
            .into_iter()
            .map(|x| (x as i64) as f64 / 1e9)
            .collect();
        given[0] = f64::INFINITY;
        given[n / 2] = f64::NEG_INFINITY;
        check(&given, slice::sort_f64_stable, key, "stable");
        check(&given, slice::sort_f64, key, "unstable");
    }
}

#[test]
fn short_floats_by_their_bits() {
    let key = |a: &f32, b: &f32| f32_cmp(*a, *b);
    for n in [2, 16, 17, 64, 65, 256, 257, 512] {
        let given: Vec<f32> = mixed(n, ALL)
            .into_iter()
            .map(|x| (x as i32) as f32 / 1e3)
            .collect();
        check(&given, slice::sort_f32_stable, key, "stable");
        check(&given, slice::sort_f32, key, "unstable");
    }
}
/// `sort` of numbers: networks of 4, 8 and 16 items, whose results are merged in tiles.
#[test]
fn numbers_by_the_stable_sort() {
    for n in [2, 4, 5, 8, 9, 16, 17, 32, 33, 255, 256, 257, 700] {
        for mask in [ALL, 7] {
            numbers(n, mask, |x| x, slice::sort);
            numbers(n, mask, |x| x as u8, slice::sort);
        }
    }
}

/// An item that owns memory and is 40 bytes long: more than the 32 up to which items are swapped each time.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Wide(Str, [u64; 2]);
fn wide(n: usize, mask: u64) -> Vec<Wide> {
    let put = |(i, x): (usize, u64)| {
        Wide(
            text(&[&"a name that is longer than 23 bytes ", &x]),
            [i as u64, x],
        )
    };
    mixed(n, mask).into_iter().enumerate().map(put).collect()
}
/// Networks up to 16 items, `u8` places on the stack up to 256, and `u32` places on the heap from there on.
#[test]
fn stable_sorts_around_their_limits() {
    for n in [2, 4, 8, 16, 17, 32, 33, 128, 255, 256, 257, 300] {
        let pairs: Vec<(u64, usize)> = mixed(n, 0x1f)
            .into_iter()
            .enumerate()
            .map(|(i, x)| (x, i))
            .collect();
        check(
            &pairs,
            |xs| {
                sure(slice::sort_by(xs, |a, b| {
                    Ok::<_, std::convert::Infallible>(a.0.cmp(&b.0))
                }))
            },
            |a, b| a.0.cmp(&b.0),
            "pairs",
        );
        check(&wide(n, 0xf), slice::sort, Wide::cmp, "wide items");
        let texts: Vec<Str> = wide(n, 0xfff).into_iter().map(|w| w.0).collect();
        check(&texts, slice::sort, Str::cmp, "texts");
    }
}
/// Insertion up to 16 items, the middle of three, of nine from 128 on, and blocks from 256 on.
#[test]
fn unstable_sorts_around_their_limits() {
    for n in [2, 16, 17, 127, 128, 255, 256, 257, 513] {
        for mask in [ALL, 3] {
            let mut given = wide(n, mask);
            check(&given, slice::sort_unstable, Wide::cmp, "wide items");
            let by = |a: &Wide, b: &Wide| b.cmp(a);
            check(
                &given,
                |xs| {
                    sure(slice::sort_unstable_by(xs, |a, b| {
                        Ok::<_, std::convert::Infallible>(by(a, b))
                    }))
                },
                by,
                "wide items downward",
            );
            given.sort();
            check(&given, slice::sort_unstable, Wide::cmp, "sorted wide items");
            let texts: Vec<Str> = given.into_iter().rev().map(|w| w.0).collect();
            check(&texts, slice::sort_unstable, Str::cmp, "reversed texts");
        }
    }
}
/// Many equal items, which stand together after one pass. An unstable sort may exchange them, so only what is compared is looked at.
#[test]
fn unstable_sorts_of_many_equal_items() {
    fn all<T: Clone>(given: &[T], key: impl Fn(&T) -> u64) {
        let mut got = given.to_vec();
        sure(slice::sort_unstable_by(&mut got, |a, b| {
            Ok::<_, std::convert::Infallible>(key(a).cmp(&key(b)))
        }));
        let mut want: Vec<u64> = given.iter().map(&key).collect();
        want.sort();
        assert_eq!(got.iter().map(&key).collect::<Vec<u64>>(), want);
    }
    for n in [16, 17, 64, 128, 300, 700] {
        for mask in [0, 1, 7] {
            all(&wide(n, mask), |w| w.1[1]);
            all(&mixed(n, mask), |x| *x);
            all(
                &mixed(n, mask)
                    .into_iter()
                    .map(|x| [x; 10])
                    .collect::<Vec<_>>(),
                |x| x[0],
            );
        }
    }
}
/// A comparison that never agrees with itself still leaves every item there once.
#[test]
fn a_comparison_without_an_order_loses_no_item() {
    for n in [17, 129, 300] {
        let mut turn = 0_u32;
        let mut cmp = |_: &Str, _: &Str| {
            turn = turn.wrapping_mul(5).wrapping_add(1);
            Ok::<_, std::convert::Infallible>(if turn & 8 == 0 {
                Ordering::Less
            } else {
                Ordering::Greater
            })
        };
        let given: Vec<Str> = wide(n, ALL).into_iter().map(|w| w.0).collect();
        let (mut a, mut b) = (given.clone(), given.clone());
        sure(slice::sort_by(&mut a, &mut cmp));
        sure(slice::sort_unstable_by(&mut b, &mut cmp));
        for mut got in [a, b] {
            got.sort();
            let mut want = given.clone();
            want.sort();
            assert_eq!(got, want);
        }
    }
}

/// Keys that are numbers go into a buffer with the place of their item: 32 pairs on the stack, 128 by insertion after one pass, then byte by byte.
/// The items are moved through a buffer up to 64 bytes each, or in circles.
#[test]
fn sorts_by_key_around_their_limits() {
    fn all<T: Clone + PartialEq + std::fmt::Debug>(
        n: usize,
        mask: u64,
        item: impl Fn(u64, usize) -> T,
        key: impl Fn(&T) -> u64,
    ) {
        let given: Vec<T> = mixed(n, mask)
            .into_iter()
            .enumerate()
            .map(|(i, x)| item(x, i))
            .collect();
        let by = |a: &T, b: &T| key(a).cmp(&key(b));
        check(
            &given,
            |xs| {
                sure(slice::sort_by_key(xs, |x| {
                    Ok::<_, std::convert::Infallible>(key(x))
                }))
            },
            by,
            "key u64",
        );
        let short = |x: &T| (key(x) >> 7) as u32;
        check(
            &given,
            |xs| {
                sure(slice::sort_by_key(xs, |x| {
                    Ok::<_, std::convert::Infallible>(short(x))
                }))
            },
            |a, b| short(a).cmp(&short(b)),
            "key u32",
        );
        let signed = |x: &T| key(x) as i64;
        check(
            &given,
            |xs| {
                sure(slice::sort_by_key(xs, |x| {
                    Ok::<_, std::convert::Infallible>(signed(x))
                }))
            },
            |a, b| signed(a).cmp(&signed(b)),
            "key i64",
        );
        let mut down = given;
        down.sort_by(|a, b| by(b, a));
        check(
            &down,
            |xs| {
                sure(slice::sort_by_key(xs, |x| {
                    Ok::<_, std::convert::Infallible>(key(x))
                }))
            },
            by,
            "from the end",
        );
    }
    for n in [2, 3, 32, 33, 128, 129, 255, 256, 257] {
        for mask in MASKS {
            all(n, mask, |x, _| x, |x| *x);
            all(n, mask, |x, _| x as u32, |x| u64::from(*x));
            all(n, mask, |x, i| (x, i), |x| x.0);
            all(
                n,
                mask,
                |x, i| [x, i as u64, 1, 2, 3, 4, 5, 6, 7, 8],
                |x| x[0],
            );
        }
        all(n, 0xff, |x, i| Wide(text(&[&x]), [x, i as u64]), |x| x.1[0]);
    }
}
/// 2,048 pairs of 16 bytes, and 8,192 of 8 bytes, which are sorted by eleven bits at a time.
#[test]
fn sorts_by_key_of_long_lists() {
    for n in [2048, 2049] {
        let given: Vec<(u64, usize)> = mixed(n, ALL)
            .into_iter()
            .enumerate()
            .map(|(i, x)| (x, i))
            .collect();
        check(
            &given,
            |xs| {
                sure(slice::sort_by_key(xs, |x| {
                    Ok::<_, std::convert::Infallible>(x.0)
                }))
            },
            |a, b| a.0.cmp(&b.0),
            "u64",
        );
    }
    for n in [8191, 8192] {
        let given: Vec<u32> = mixed(n, ALL).into_iter().map(|x| x as u32).collect();
        check(
            &given,
            |xs| {
                sure(slice::sort_by_key(xs, |x| {
                    Ok::<_, std::convert::Infallible>(*x)
                }))
            },
            u32::cmp,
            "u32",
        );
    }
}
/// Keys that are floats, which are put in order by their bits.
#[test]
fn sorts_by_key_of_floats() {
    for n in [3, 32, 33, 129, 257] {
        let given: Vec<(u64, usize)> = mixed(n, ALL)
            .into_iter()
            .enumerate()
            .map(|(i, x)| (x, i))
            .collect();
        let long = |x: &(u64, usize)| F64Ord((x.0 as i64) as f64 / 1e9);
        let short = |x: &(u64, usize)| F32Ord((x.0 as i32) as f32 / 1e3);
        check(
            &given,
            |xs| {
                sure(slice::sort_by_key(xs, |x| {
                    Ok::<_, std::convert::Infallible>(long(x))
                }))
            },
            |a, b| long(a).cmp(&long(b)),
            "f64",
        );
        check(
            &given,
            |xs| {
                sure(slice::sort_by_key(xs, |x| {
                    Ok::<_, std::convert::Infallible>(short(x))
                }))
            },
            |a, b| short(a).cmp(&short(b)),
            "f32",
        );
    }
}
/// Keys that are no numbers.
#[test]
fn sorts_by_key_of_texts() {
    for n in [2, 3, 16, 17, 64, 129, 300] {
        check(
            &wide(n, 0x1f),
            |xs| {
                sure(slice::sort_by_key(xs, |x| {
                    Ok::<_, std::convert::Infallible>(x.0.clone())
                }))
            },
            |a, b| a.0.cmp(&b.0),
            "texts",
        );
    }
}
