//! Translated from `std.tests.slice`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for Pair64 {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
#[cfg(test)]
impl Eq for Pair64 {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for Pair64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for Pair64 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for TaggedU16 {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
#[cfg(test)]
impl Eq for TaggedU16 {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for TaggedU16 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for TaggedU16 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for TaggedU32 {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
#[cfg(test)]
impl Eq for TaggedU32 {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for TaggedU32 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for TaggedU32 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for TaggedI32 {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
#[cfg(test)]
impl Eq for TaggedI32 {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for TaggedI32 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for TaggedI32 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for TaggedI64 {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
#[cfg(test)]
impl Eq for TaggedI64 {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for TaggedI64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for TaggedI64 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for TaggedStr {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
#[cfg(test)]
impl Eq for TaggedStr {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for TaggedStr {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for TaggedStr {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for NonCopyU32 {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
#[cfg(test)]
impl Eq for NonCopyU32 {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for NonCopyU32 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for NonCopyU32 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for CyclicU32 {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        (self.key % 3) == (other.key % 3)
    }
}
#[cfg(test)]
impl Eq for CyclicU32 {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for CyclicU32 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for CyclicU32 {
    fn cmp(&self, other: &Self) -> Ordering {
        let d = ((self.key % 3) + 3 - (other.key % 3)) % 3;
        if d == 0 {
            Ordering::Equal
        } else if d == 1 {
            Ordering::Greater
        } else {
            Ordering::Less
        }
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for WrapU32 {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
#[cfg(test)]
impl Eq for WrapU32 {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for WrapU32 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for WrapU32 {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.key.wrapping_sub(other.key) as i32).cmp(&0)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for Wide32 {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
#[cfg(test)]
impl Eq for Wide32 {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for Wide32 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for Wide32 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for Wide40 {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
#[cfg(test)]
impl Eq for Wide40 {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for Wide40 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for Wide40 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for Wide64 {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
#[cfg(test)]
impl Eq for Wide64 {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for Wide64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for Wide64 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for Wide144 {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
#[cfg(test)]
impl Eq for Wide144 {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for Wide144 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for Wide144 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for RevU64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for RevU64 {
    fn cmp(&self, other: &Self) -> Ordering {
        other.raw.cmp(&self.raw)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for LinTok {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
#[cfg(test)]
impl Eq for LinTok {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for LinTok {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for LinTok {
    fn cmp(&self, other: &Self) -> Ordering {
        self.id.cmp(&other.id)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl rt::Hash for LinTok {
    fn hash(&self) -> u64 {
        rt::Hash::hash(&self.id)
    }
}

// std/slice_tests.blood
#[cfg(test)]
impl PartialEq for ParityByte {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        (self.v & 1) == (other.v & 1)
    }
}
#[cfg(test)]
impl Eq for ParityByte {}

// std/slice_tests.blood
// ── Buffer operations, search, comparison, and hashing ───────────────────────────────────────────
#[test]
#[cfg(test)]
fn swap_and_fill_handle_scalars_structs_arrays_units_and_owning_strings() {
    rt::testing::check(|| {
        {
            let pairs = &mut rt::filled::<Pair64>(Pair64 { key: 0, tag: 0 }, 3)[..];
            for i in 0u64..3 {
                pairs[i as usize] = Pair64 {
                    key: i + 1,
                    tag: (i + 1) * 100,
                };
            }
            rt::slice_tests::swap_0(pairs, 0, 2);
            rt::slice_tests::swap_0(pairs, 1, 1);
            assert_eq!(pairs[0].key, 3);
            assert_eq!(pairs[0].tag, 300);
            assert_eq!(pairs[1].key, 2);
            assert_eq!(pairs[1].tag, 200);
            assert_eq!(pairs[2].key, 1);
            assert_eq!(pairs[2].tag, 100);
            let empty = &mut rt::filled::<u64>(0, 0)[..];
            rt::slice_tests::fill_0(empty, &99);
            assert_eq!(empty.len(), 0);
            let dst = &mut rt::filled::<u64>(0, 5)[..];
            for i in 0u64..5 {
                dst[i as usize] = (i + 1) * 10;
            }
            rt::slice_tests::fill_0(&mut dst[1..4], &7);
            assert_eq!(dst[0], 10);
            assert_eq!(dst[1], 7);
            assert_eq!(dst[2], 7);
            assert_eq!(dst[3], 7);
            assert_eq!(dst[4], 50);
            dst.fill(3);
            assert_eq!(dst[0], 3);
            assert_eq!(dst[4], 3);
        }
        let mut bytes: Vec<u8> = vec![10, 20, 30, 40];
        {
            let s = &mut bytes[..4];
            rt::slice_tests::swap_0(s, 0, 3);
            rt::slice_tests::swap_0(s, 1, 1);
        }
        assert!(bytes == vec![40, 20, 30, 10]);
        let mut units: Vec<()> = vec![(), (), ()];
        {
            let s = &mut units[..3];
            rt::slice_tests::swap_0(s, 0, 2);
            rt::slice_tests::swap_0(s, 1, 1);
        }
        let mut arr: [u64; 5] = [1, 2, 3, 4, 5];
        rt::slice_tests::fill_0::<u64>(&mut arr, &42);
        for &x in arr.iter() {
            assert_eq!(x, 42);
        }
        let long = "heap-allocated-fill-value-0123456789";
        let mut ss: Vec<Str> = vec![
            Str::lit("alpha"),
            Str::lit("long-existing-heap-string-0123456789"),
            Str::lit("gamma"),
        ];
        rt::slice::fill::<Str>(&mut ss, &Str::from(long));
        for i in 0u64..3 {
            assert_eq!(&*ss[i as usize], AsRef::<str>::as_ref(&long));
        }
        let mut se: Vec<Str> = Vec::new();
        rt::slice::fill::<Str>(&mut se, &Str::from(long));
        assert_eq!(se.len() as u64, 0);
        assert_eq!(units.len() as u64, 3);
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn swap_and_fill_match_an_elementwise_reference_on_random_slices() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for _ in 0u64..80 {
            let n = t.pick(24);
            let mut got = (0..n)
                .map(|_| rt::slice_tests::word(&mut t))
                .collect::<Vec<_>>();
            let mut want = rt::clone_vec(&got);
            for _ in 0..t.pick(12) {
                if n > 0 && t.bool() {
                    let i = t.pick(n);
                    let j = t.pick(n);
                    {
                        let s = &mut got[..n as usize];
                        rt::slice_tests::swap_0(s, i, j);
                    }
                    let tmp = want[i as usize];
                    want[i as usize] = want[j as usize];
                    want[j as usize] = tmp;
                } else {
                    let lo = t.pick(n + 1);
                    let hi = lo + t.pick(n - lo + 1);
                    let val = rt::slice_tests::word(&mut t);
                    {
                        let s = &mut got[lo as usize..hi as usize];
                        rt::slice_tests::fill_0(s, &val);
                    }
                    for k in lo..hi {
                        want[k as usize] = val;
                    }
                }
            }
            assert!(got == want);
        }
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn copy_from_and_copy_bytes_handle_boundaries_alignments_and_truncation() {
    rt::testing::check(|| {
        {
            let e = &mut rt::filled::<u64>(0, 0)[..];
            let dst = &mut rt::filled::<u64>(0, 6)[..];
            for i in 0u64..6 {
                dst[i as usize] = i + 1;
            }
            let src = &mut rt::filled::<u64>(0, 3)[..];
            src[0] = u64::MAX;
            src[1] = 0;
            src[2] = 700;
            let nd = &mut rt::filled::<u64>(0, 0)[..];
            assert_eq!(rt::slice_tests::copy_from_0(dst, e), 0);
            for i in 0u64..6 {
                assert_eq!(dst[i as usize], i + 1);
            }
            assert_eq!(rt::slice_tests::copy_from_0(nd, src), 0);
            assert_eq!(src[0], u64::MAX);
            assert_eq!(src[1], 0);
            assert_eq!(src[2], 700);
            let ea = &mut rt::filled::<u8>(0, 0)[..];
            let eb = &mut rt::filled::<u8>(0, 0)[..];
            assert_eq!(rt::slice_tests::copy_from_0(eb, ea), 0);
            assert_eq!(ea.len(), 0);
            assert_eq!(eb.len(), 0);
            assert_eq!(rt::slice_tests::copy_from_0(dst, src), 3);
            assert_eq!(dst[0], u64::MAX);
            assert_eq!(dst[1], 0);
            assert_eq!(dst[2], 700);
            assert_eq!(dst[3], 4);
            assert_eq!(dst[4], 5);
            assert_eq!(dst[5], 6);
            assert_eq!(src[0], u64::MAX);
            assert_eq!(src[1], 0);
            assert_eq!(src[2], 700);
            let u32s = &mut rt::filled::<u32>(0, 3)[..];
            u32s[0] = u32::MAX;
            u32s[2] = 12345;
            let u32d = &mut rt::filled::<u32>(0, 3)[..];
            assert_eq!(rt::slice_tests::copy_from_0(u32d, u32s), 3);
            assert_eq!(u32d[0], u32::MAX);
            assert_eq!(u32d[1], 0);
            assert_eq!(u32d[2], 12345);
            let ps = &mut rt::filled::<Pair64>(Pair64 { key: 1, tag: 10 }, 2)[..];
            ps[1] = Pair64 { key: 2, tag: 20 };
            let pd = &mut rt::filled::<Pair64>(Pair64 { key: 0, tag: 0 }, 2)[..];
            assert_eq!(rt::slice_tests::copy_from_0(pd, ps), 2);
            assert_eq!(pd[0].key, 1);
            assert_eq!(pd[0].tag, 10);
            assert_eq!(pd[1].key, 2);
            assert_eq!(pd[1].tag, 20);
            let ss = &mut rt::filled::<u64>(0, 8)[..];
            for i in 0u64..8 {
                ss[i as usize] = (i + 1) * 100;
            }
            let sd = &mut rt::filled::<u64>(0, 5)[..];
            for i in 0u64..5 {
                sd[i as usize] = 900 + i;
            }
            assert_eq!(rt::slice_tests::copy_from_0(&mut sd[1..3], &ss[2..6]), 2);
            assert_eq!(sd[0], 900);
            assert_eq!(sd[1], 300);
            assert_eq!(sd[2], 400);
            assert_eq!(sd[3], 903);
            assert_eq!(sd[4], 904);
            for i in 0u64..8 {
                assert_eq!(ss[i as usize], (i + 1) * 100);
            }
            let bs = &mut rt::filled::<u8>(0, 128)[..];
            for i in 0u64..128 {
                bs[i as usize] = ((i * 7 + 3) & 255) as u8;
            }
            for &(dn, dlo, dhi, slo, shi, want, sent) in rt::slice_tests::COPY_SUB_CASES.iter() {
                let d = &mut rt::filled::<u8>(sent, dn)[..];
                assert!(
                    rt::slice_tests::copy_bytes_0(
                        &mut d[dlo as usize..dhi as usize],
                        &bs[slo as usize..shi as usize]
                    ) == want,
                    "{}",
                    rt::text(&[&"copy_bytes sub len=", &want])
                );
                for i in 0..dn {
                    assert_eq!(
                        d[i as usize],
                        (if i >= dlo && i < dlo + want {
                            bs[(slo + (i - dlo)) as usize]
                        } else {
                            sent
                        })
                    );
                }
            }
            let ud = &mut rt::filled::<u8>(0x11, 8)[..];
            assert_eq!(copy_into(ud, &bs[..8]), 8);
            for i in 0u64..8 {
                assert_eq!(ud[i as usize], bs[i as usize]);
            }
            let uw = &mut rt::filled::<u64>(0, 2)[..];
            let uws = &mut rt::filled::<u64>(99, 2)[..];
            uws[0] = u64::MAX;
            assert_eq!(rt::slice::copy_from(uw, uws), 2);
            assert_eq!(uw[0], u64::MAX);
            assert_eq!(uw[1], 99);
            assert_eq!(uws[0], u64::MAX);
            assert_eq!(uws[1], 99);
            for i in 0u64..128 {
                assert_eq!(bs[i as usize], ((i * 7 + 3) & 255) as u8);
            }
        }
        let mut lens = (0u64..=72).map(|n| n).collect::<Vec<_>>();
        lens.push(8192);
        lens.push(10003);
        for &n in lens.iter() {
            let s = (0..n)
                .map(|i| ((i * 37 + 11) & 255) as u8)
                .collect::<Vec<_>>();
            let mut d: Vec<u8> = vec![0xAA; (n + 1) as usize];
            {
                let dm = &mut d[..(n + 1) as usize];
                assert_eq!(rt::slice_tests::copy_bytes_0(dm, &s), n);
            }
            for i in 0..n {
                assert_eq!(d[i as usize], s[i as usize]);
            }
            assert_eq!(d[n as usize], 0xAA);
        }
        let big = (0u64..10003)
            .map(|i| ((i * 13 + 5) & 255) as u8)
            .collect::<Vec<_>>();
        let mut sm: Vec<u8> = vec![0xFF; 40];
        {
            let dm = &mut sm[..40];
            assert_eq!(rt::slice_tests::copy_bytes_0(dm, &big), 40);
        }
        for i in 0u64..40 {
            assert_eq!(sm[i as usize], big[i as usize]);
        }
        assert_eq!(big[40], ((40u64 * 13 + 5) & 255) as u8);
        assert_eq!(big[10002], ((10002u64 * 13 + 5) & 255) as u8);
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn copy_from_and_copy_bytes_match_byte_for_byte_on_random_ranges() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for _ in 0u64..80 {
            let sn = t.pick(96);
            let dn = t.pick(96);
            let s = (0..sn).map(|_| t.pick(256) as u8).collect::<Vec<_>>();
            let mut d = (0..dn).map(|_| t.pick(256) as u8).collect::<Vec<_>>();
            let d0 = rt::clone_vec(&d);
            let s0 = rt::clone_vec(&s);
            let slo = t.pick(sn + 1);
            let shi = slo + t.pick(sn - slo + 1);
            let dlo = t.pick(dn + 1);
            let dhi = dlo + t.pick(dn - dlo + 1);
            let got = {
                let dm = &mut d[dlo as usize..dhi as usize];
                if t.bool() {
                    rt::slice_tests::copy_bytes_0(dm, &s[slo as usize..shi as usize])
                } else {
                    rt::slice_tests::copy_from_0(dm, &s[slo as usize..shi as usize])
                }
            };
            let wn = (shi - slo).min(dhi - dlo);
            assert_eq!(got, wn);
            assert!(s == s0);
            for i in 0..dn {
                assert_eq!(
                    d[i as usize],
                    (if i >= dlo && i < dlo + wn {
                        s[(slo + (i - dlo)) as usize]
                    } else {
                        d0[i as usize]
                    })
                );
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn copy_within_handles_disjoint_overlapping_typed_and_sub_slice_fixtures() {
    rt::testing::check(|| {
        rt::slice_tests::check_cw_u64(7, 0, 4, 3);
        rt::slice_tests::check_cw_u64(7, 4, 0, 3);
        rt::slice_tests::check_cw_u64(0, 0, 0, 0);
        for &(at, from, cnt) in rt::slice_tests::COPY_WITHIN_NOOP_CASES.iter() {
            rt::slice_tests::check_cw_u64(5, at, from, cnt);
        }
        for cnt in 1u64..=9 {
            for sh in 1u64..=3 {
                rt::slice_tests::check_cw_u64(cnt + sh + 2, 1, 1 + sh, cnt);
                rt::slice_tests::check_cw_u64(cnt + sh + 2, 1 + sh, 1, cnt);
            }
        }
        {
            let par = &mut rt::filled::<u64>(0, 8)[..];
            for i in 0u64..8 {
                par[i as usize] = 900 + i;
            }
            rt::slice_tests::copy_within_0(&mut par[2..7], 1, 0, 4);
            assert_eq!(par[0], 900);
            assert_eq!(par[1], 901);
            assert_eq!(par[2], 902);
            assert_eq!(par[3], 902);
            assert_eq!(par[4], 903);
            assert_eq!(par[5], 904);
            assert_eq!(par[6], 905);
            assert_eq!(par[7], 907);
            let bs = &mut rt::filled::<u8>(0, 6)[..];
            for i in 0u64..6 {
                bs[i as usize] = (0x80 + i) as u8;
            }
            rt::slice_tests::copy_within_0(bs, 2, 0, 4);
            assert_eq!(bs[0], 0x80);
            assert_eq!(bs[1], 0x81);
            assert_eq!(bs[2], 0x80);
            assert_eq!(bs[3], 0x81);
            assert_eq!(bs[4], 0x82);
            assert_eq!(bs[5], 0x83);
            let sg = &mut rt::filled::<i32>(0, 5)[..];
            sg[0] = -10;
            sg[1] = -20;
            sg[2] = 30;
            sg[3] = -40;
            sg[4] = 50;
            rt::slice_tests::copy_within_0(sg, 0, 2, 3);
            assert_eq!(sg[0], 30);
            assert_eq!(sg[1], -40);
            assert_eq!(sg[2], 50);
            assert_eq!(sg[3], -40);
            assert_eq!(sg[4], 50);
            let ps = &mut rt::filled::<Pair64>(Pair64 { key: 0, tag: 0 }, 5)[..];
            for i in 0u64..5 {
                ps[i as usize] = Pair64 {
                    key: u64::MAX - i,
                    tag: i * 11,
                };
            }
            rt::slice_tests::copy_within_0(ps, 1, 0, 3);
            assert_eq!(ps[0].key, u64::MAX);
            assert_eq!(ps[0].tag, 0);
            assert_eq!(ps[1].key, u64::MAX);
            assert_eq!(ps[1].tag, 0);
            assert_eq!(ps[2].key, u64::MAX - 1);
            assert_eq!(ps[2].tag, 11);
            assert_eq!(ps[3].key, u64::MAX - 2);
            assert_eq!(ps[3].tag, 22);
            assert_eq!(ps[4].key, u64::MAX - 4);
            assert_eq!(ps[4].tag, 44);
        }
        for &n in [15u64, 32, 255, 256, 257, 512, 700, 2048].iter() {
            let o = (0..n)
                .map(|i| ((i * 31 + 7) & 255) as u8)
                .collect::<Vec<_>>();
            let mut c1 = rt::clone_vec(&o);
            {
                let s = &mut c1[..n as usize];
                rt::slice_tests::copy_within_0(s, 3, 0, n - 3);
            }
            let mut c2 = rt::clone_vec(&o);
            {
                let s = &mut c2[..n as usize];
                rt::slice_tests::copy_within_0(s, 0, 3, n - 3);
            }
            for i in 0u64..3 {
                assert_eq!(c1[i as usize], o[i as usize]);
                assert_eq!(c2[(n - 3 + i) as usize], o[(n - 3 + i) as usize]);
            }
            for i in 0..(n - 3) {
                assert_eq!(c1[(i + 3) as usize], o[i as usize]);
                assert_eq!(c2[i as usize], o[(i + 3) as usize]);
            }
        }
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn copy_within_matches_a_reference_on_random_ranges() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for _ in 0u64..100 {
            let n = t.pick(80);
            let cnt = t.pick(n + 1);
            rt::slice_tests::check_cw_u64(n, t.pick(n - cnt + 1), t.pick(n - cnt + 1), cnt);
        }
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn rotate_matches_a_cyclic_shift_on_fixed_unit_and_large_slices() {
    rt::testing::check(|| {
        for &(n, a, m, b) in rt::slice_tests::ROTATE_CASES.iter() {
            rt::slice_tests::check_rot_u64(n, a, m, b);
        }
        for &n in [1u64, 2, 3, 7, 16, 31].iter() {
            for m in 0..=n {
                rt::slice_tests::check_rot_u64(n, 0, m, n);
            }
        }
        for &n in [1u64, 2, 15, 32, 33, 255, 256, 257, 512, 700, 2048].iter() {
            let o = (0..n)
                .map(|i| ((i * 31 + 7) & 255) as u8)
                .collect::<Vec<_>>();
            let mut c = rt::clone_vec(&o);
            for &m in [0u64, 1, 13, 255, 256, 257, n >> 1, n - 1, n].iter() {
                if m <= n {
                    {
                        let s = &mut c[..n as usize];
                        let _ = rt::slice_tests::copy_from_0(s, &o);
                        rt::slice_tests::rotate_0(s, 0, m, n);
                    }
                    for i in 0..n {
                        assert_eq!(c[i as usize], o[((i + m) % n) as usize]);
                    }
                }
            }
        }
        let mut zs: [(); 5] = [(); 5];
        rt::slice_tests::rotate_0::<()>(&mut zs, 0, 2, 5);
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn rotate_matches_a_cyclic_shift_on_random_sub_slices() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for _ in 0u64..100 {
            let n = t.pick(80);
            let a = t.pick(n + 1);
            let b = a + t.pick(n - a + 1);
            rt::slice_tests::check_rot_u64(n, a, a + t.pick(b - a + 1), b);
        }
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn chunks_mut_each_visits_disjoint_chunks_across_tails_max_length_units_and_owning_items() {
    rt::testing::check(|| {
        {
            let empty = &mut rt::filled::<u64>(0, 0)[..];
            let mut calls = 0u64;
            rt::slice::chunks_mut_each(empty, 4, |_, _ch| {
                calls += 1;
            });
            rt::slice::chunks_mut_each(empty, u64::MAX, |_, _ch| {
                calls += 1;
            });
            assert_eq!(calls, 0);
            let one = &mut rt::filled::<u64>(5, 1)[..];
            let mut one_order_ok = true;
            let mut one_len_ok = true;
            rt::slice::chunks_mut_each(one, 1, |idx, ch| {
                if idx != 0 {
                    one_order_ok = false;
                }
                if ch.len() != 1 {
                    one_len_ok = false;
                }
                ch[0] = ch[0] + 10;
            });
            assert!(one_order_ok);
            assert!(one_len_ok);
            assert_eq!(one[0], 15);
            rt::slice::chunks_mut_each(one, 8, |idx, ch| {
                if idx != 0 {
                    one_order_ok = false;
                }
                if ch.len() != 1 {
                    one_len_ok = false;
                }
                ch[0] = ch[0] + 20;
            });
            assert!(one_order_ok);
            assert!(one_len_ok);
            assert_eq!(one[0], 35);
            let xs = &mut rt::filled::<u64>(0, 11)[..];
            let p1 = rt::slice_tests::chunks_mut_0(xs, 4, 3, 3);
            assert!(p1.order_ok);
            assert!(p1.len_ok);
            assert_eq!(p1.seen, 3);
            for i in 0u64..11 {
                assert_eq!(xs[i as usize], (i / 4) * 100 + (i % 4));
            }
            let seven = &mut rt::filled::<u64>(3, 7)[..];
            let p2 = rt::slice_tests::chunks_mut_0(seven, u64::MAX, 1, 7);
            assert!(p2.order_ok);
            assert!(p2.len_ok);
            assert_eq!(p2.seen, 1);
            for i in 0u64..7 {
                assert_eq!(seven[i as usize], 3 + i);
            }
        }
        let mut zv: Vec<()> = vec![(), (), (), (), (), (), ()];
        let mut zt = 0u64;
        let mut zc = 0u64;
        let mut zok = true;
        {
            let zs = &mut zv[..7];
            rt::slice::chunks_mut_each(zs, 3, |idx, ch| {
                if idx != zc {
                    zok = false;
                }
                zc += 1;
                zt += ch.len() as u64;
            });
        }
        assert!(zok);
        assert_eq!(zc, 3);
        assert_eq!(zt, 7);
        let mut sv: Vec<Str> = vec![
            Str::lit("a"),
            Str::lit("b"),
            Str::lit("c"),
            Str::lit("d"),
            Str::lit("e"),
        ];
        {
            let ss = &mut sv[..5];
            rt::slice::chunks_mut_each(ss, 2, |idx, ch| {
                for j in 0..ch.len() as u64 {
                    ch[j as usize] = rt::text(&[&"heap-chunk-", &idx, &"-slot-", &j, &"-payload"]);
                }
            });
        }
        assert_eq!(&*sv[0], "heap-chunk-0-slot-0-payload");
        assert_eq!(&*sv[1], "heap-chunk-0-slot-1-payload");
        assert_eq!(&*sv[2], "heap-chunk-1-slot-0-payload");
        assert_eq!(&*sv[3], "heap-chunk-1-slot-1-payload");
        assert_eq!(&*sv[4], "heap-chunk-2-slot-0-payload");
        let mut nested: Vec<Vec<u64>> = vec![vec![1], vec![2, 3], vec![4], vec![5, 6], vec![7]];
        {
            let ns = &mut nested[..5];
            rt::slice::chunks_mut_each(ns, 2, |idx, ch| {
                for j in 0..ch.len() as u64 {
                    let r: Vec<u64> = vec![idx, j + 10];
                    ch[j as usize] = r;
                }
            });
        }
        assert!(nested[0] == vec![0, 10]);
        assert!(nested[1] == vec![0, 11]);
        assert!(nested[2] == vec![1, 10]);
        assert!(nested[3] == vec![1, 11]);
        assert!(nested[4] == vec![2, 10]);
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn chunks_mut_each_partitions_random_slices_into_expected_chunk_sizes() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for _ in 0u64..60 {
            let n = t.pick(60);
            let k = if t.pick(8) == 0 {
                u64::MAX
            } else {
                1 + t.pick(n + 5)
            };
            let mut v: Vec<u64> = vec![0; n as usize];
            let mut vis = 0u64;
            let mut chunks = 0u64;
            let mut order_ok = true;
            let mut len_ok = true;
            {
                let s = &mut v[..n as usize];
                rt::slice::chunks_mut_each(s, k, |idx, ch| {
                    if idx != chunks {
                        order_ok = false;
                    }
                    if ch.len() as u64 != (n - vis).min(k) {
                        len_ok = false;
                    }
                    chunks += 1;
                    for j in 0..ch.len() as u64 {
                        ch[j as usize] = idx * 1000 + j + 1;
                    }
                    vis += ch.len() as u64;
                });
            }
            assert!(order_ok);
            assert!(len_ok);
            assert_eq!(vis, n);
            for i in 0..n {
                assert_eq!(v[i as usize], (i / k) * 1000 + (i % k) + 1);
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn eq_and_cmp_match_element_by_element_on_random_byte_slices() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for _ in 0u64..80 {
            let na = t.pick(90);
            let nb = if t.bool() { na } else { t.pick(90) };
            let a = (0..na).map(|_| t.pick(256) as u8).collect::<Vec<_>>();
            let b: Vec<u8> = if na == nb && t.bool() {
                let mut c = rt::clone_vec(&a);
                if na > 0 && t.bool() {
                    let at = t.pick(na);
                    c[at as usize] = c[at as usize].wrapping_add((1 + t.pick(255)) as u8);
                }
                c
            } else {
                (0..nb).map(|_| t.pick(256) as u8).collect::<Vec<_>>()
            };
            let m = na.min(nb);
            let want = {
                let mut i: u64 = 0u64;
                loop {
                    if i == m {
                        break na.cmp(&nb);
                    }
                    let o = a[i as usize].cmp(&b[i as usize]);
                    if !matches!(o, Ordering::Equal) {
                        break o;
                    }
                    {
                        i = i + 1;
                        continue;
                    };
                }
            };
            assert!((&a == &b) == matches!(want, Ordering::Equal));
            assert!(rt::slice::cmp(&a, &b) == want);
        }
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn binary_search_by_and_partition_point_match_fixed_cases() {
    rt::testing::check(|| {
        let wp = rt::slice_tests::wrap_search_probe();
        assert_eq!(wp.p1, 2);
        assert_eq!(wp.p2, 5);
        assert!(wp.hit == Some(3));
        assert!(matches!(wp.miss, None));
        for n in 0u64..=33 {
            let xs = (0..n).map(|i| i * 2).collect::<Vec<_>>();
            for cut in 0..=n {
                let tgt = cut * 2;
                assert_eq!(
                    rt::sure(rt::slice::partition_point(
                        &xs,
                        |&x| -> Result<_, std::convert::Infallible> { Ok(x < tgt) }
                    )),
                    cut
                );
                assert!(
                    rt::slice_tests::found_u64(&xs, tgt)
                        == (if cut < n { Some(cut) } else { None })
                );
                assert!(matches!(rt::slice_tests::found_u64(&xs, tgt + 1), None));
            }
        }
        for &n in [255u64, 256, 257].iter() {
            let xs = (0..n).map(|i| i).collect::<Vec<_>>();
            assert_eq!(
                rt::sure(rt::slice::partition_point(
                    &xs,
                    |&x| -> Result<_, std::convert::Infallible> { Ok(x < 0) }
                )),
                0
            );
            assert_eq!(
                rt::sure(rt::slice::partition_point(
                    &xs,
                    |&x| -> Result<_, std::convert::Infallible> { Ok(x < n / 2) }
                )),
                n / 2
            );
            assert_eq!(
                rt::sure(rt::slice::partition_point(
                    &xs,
                    |&x| -> Result<_, std::convert::Infallible> { Ok(x < n - 1) }
                )),
                n - 1
            );
            assert_eq!(
                rt::sure(rt::slice::partition_point(
                    &xs,
                    |&x| -> Result<_, std::convert::Infallible> { Ok(x < n) }
                )),
                n
            );
        }
        let eq: Vec<u64> = vec![7; 19];
        assert_eq!(
            rt::sure(rt::slice::partition_point(
                &eq,
                |&x| -> Result<_, std::convert::Infallible> { Ok(x < 7) }
            )),
            0
        );
        assert_eq!(
            rt::sure(rt::slice::partition_point(
                &eq,
                |&x| -> Result<_, std::convert::Infallible> { Ok(x <= 7) }
            )),
            19
        );
        let ties: [u64; 9] = [1, 1, 1, 4, 4, 4, 9, 9, 9];
        assert!(matches!(rt::slice_tests::found_u64(&ties, 4), Some(at) if at >= 3 && at < 6));
        let dup: [u64; 7] = [1, 2, 2, 2, 5, 5, 9];
        match rt::slice::binary_search_by(&dup, |&x| -> Result<_, std::convert::Infallible> {
            Ok(x.cmp(&2))
        })
        .ok()
        {
            Some(dup_at) => {
                assert!(dup_at >= 1);
                assert!(dup_at < 4);
                assert_eq!(dup[dup_at as usize], 2);
            }
            None => panic!("{}", "binary_search_by missed duplicate 2"),
        }
        assert!(matches!(
            rt::slice::binary_search_by(&dup, |&x| -> Result<_, std::convert::Infallible> {
                Ok(x.cmp(&0))
            })
            .ok(),
            None
        ));
        assert!(matches!(
            rt::slice::binary_search_by(&dup, |&x| -> Result<_, std::convert::Infallible> {
                Ok(x.cmp(&10))
            })
            .ok(),
            None
        ));
        let empty_arr: [u64; 0] = [];
        assert!(matches!(
            rt::slice::binary_search_by(&empty_arr, |&x| -> Result<_, std::convert::Infallible> {
                Ok(x.cmp(&0))
            })
            .ok(),
            None
        ));
        let words: Vec<Str> = vec![
            Str::lit("alpha"),
            Str::lit("beta"),
            Str::lit("gamma"),
            Str::lit("omega"),
        ];
        assert!(rt::slice_tests::found_str(&words, "gamma") == Some(2));
        assert!(matches!(rt::slice_tests::found_str(&words, "delta"), None));
        assert_eq!(
            rt::sure(rt::slice::partition_point(
                &words,
                |w| -> Result<_, std::convert::Infallible> {
                    Ok(matches!(w.as_str().cmp("gamma"), Ordering::Less))
                }
            )),
            2
        );
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn binary_search_by_and_partition_point_match_a_linear_scan_on_random_slices() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for _ in 0u64..100 {
            let n = t.pick(80);
            let raw = (0..n).map(|_| t.pick(40)).collect::<Vec<_>>();
            let xs = rt::slice_tests::ref_sort(&raw);
            let tgt = t.pick(45);
            let wp = {
                let mut i: u64 = 0u64;
                loop {
                    if i == n || xs[i as usize] >= tgt {
                        break i;
                    }
                    {
                        i = i + 1;
                        continue;
                    };
                }
            };
            assert_eq!(
                rt::sure(rt::slice::partition_point(
                    &xs,
                    |&x| -> Result<_, std::convert::Infallible> { Ok(x < tgt) }
                )),
                wp
            );
            match rt::slice_tests::found_u64(&xs, tgt) {
                Some(at) => {
                    assert!(at < n);
                    assert_eq!(xs[at as usize], tgt);
                }
                None => {
                    assert!((wp == n || xs[wp as usize] != tgt));
                }
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn str_byte_slices_and_vec_u8_hashes_agree_on_corpus_prefixes_maps_and_enums() {
    rt::testing::check(|| {
        let abc_b: &[u8] = b"abc";
        let abc_v: Vec<u8> = b"abc".to_vec();
        assert_eq!(rt::Hash::hash("abc"), rt::Hash::hash(abc_b));
        assert_eq!(
            rt::Hash::hash("abc"),
            rt::slice_tests::hash_via_trait::<[u8]>(abc_b)
        );
        assert_eq!(rt::Hash::hash("abc"), rt::Hash::hash(abc_b));
        assert_eq!(rt::Hash::hash("abc"), rt::Hash::hash(&abc_v));
        assert_eq!(rt::Hash::hash("abc"), rt::Hash::hash(&abc_v));
        let corpus = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_café-λ!";
        for n in 0..=corpus.len() as u64 {
            if !rt::text::is_char_boundary(corpus, n) {
                continue;
            }
            let ss = Str::from(&corpus[..n as usize]);
            let mut raw = Bytes::new();
            rt::push_bytes(&mut raw, ss.as_bytes());
            let sb = &raw[..];
            let sv = sb.to_vec();
            let hs = rt::Hash::hash(&ss);
            assert_eq!(hs, rt::Hash::hash(&ss));
            assert_eq!(hs, rt::Hash::hash(sb));
            assert_eq!(hs, rt::slice_tests::hash_via_trait::<[u8]>(sb));
            assert_eq!(hs, rt::Hash::hash(sb));
            assert_eq!(hs, rt::Hash::hash(&sv));
            if n >= 5
                && rt::text::is_char_boundary(&ss, 2)
                && rt::text::is_char_boundary(&ss, n - 1)
            {
                assert_eq!(
                    rt::Hash::hash(&Str::from(&ss[2..(n - 1) as usize])),
                    rt::Hash::hash(&sb[2..(n - 1) as usize])
                );
            }
        }
        let mut m: Map<Vec<u8>, u64> = rt::Map::new();
        m.insert(b"abc".to_vec(), 11);
        m.insert(b"eight_to_sixteen".to_vec(), 22);
        m.insert(b"0123456789abcdefghijklmnopqrstuv_long".to_vec(), 33);
        let b0: &[u8] = b"abc";
        let b1: &[u8] = b"eight_to_sixteen";
        let b2: &[u8] = b"0123456789abcdefghijklmnopqrstuv_long";
        assert_eq!(m.index_of_slice(b0)?, 0);
        assert_eq!(rt::slice_tests::find_by_str_hash(&m, "abc", b0)?, 0);
        assert_eq!(m.index_of_slice(b1)?, 1);
        assert_eq!(
            rt::slice_tests::find_by_str_hash(&m, "eight_to_sixteen", b1)?,
            1
        );
        assert_eq!(m.index_of_slice(b2)?, 2);
        assert_eq!(
            rt::slice_tests::find_by_str_hash(&m, "0123456789abcdefghijklmnopqrstuv_long", b2)?,
            2
        );
        let ta: Vec<OneByteTag> = vec![OneByteTag::Alpha, OneByteTag::Beta, OneByteTag::Gamma];
        let tb: Vec<OneByteTag> = vec![OneByteTag::Alpha, OneByteTag::Gamma, OneByteTag::Beta];
        assert!(rt::Hash::hash(&ta) != rt::Hash::hash(&tb));
        assert_eq!(
            rt::slice_tests::hash_via_trait::<[OneByteTag]>(&ta),
            rt::Hash::hash(&ta)
        );
        for &n in [3u64, 4, 8, 17].iter() {
            let ia = (0..n).map(|i| -(i as i8) - 1).collect::<Vec<_>>();
            let mut ib = rt::clone_vec(&ia);
            ib[(n - 1) as usize] = ib[(n - 1) as usize] - 1;
            assert!(rt::Hash::hash(&ia) != rt::Hash::hash(&ib));
        }
        let eu: Vec<u8> = Vec::new();
        assert_eq!(rt::Hash::hash(&eu), rt::Hash::hash(""));
        assert_eq!(rt::Hash::hash(""), 0);
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn str_byte_slices_and_vec_u8_hashes_agree_across_random_word_boundaries_and_flips() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for &n in rt::slice_tests::HASH_WORD_LENS.iter() {
            let bs = (0..n).map(|_| (33 + t.pick(90)) as u8).collect::<Vec<_>>();
            let s = bytes_to_str(&bs)?;
            let h = rt::Hash::hash(&bs);
            assert_eq!(h, rt::Hash::hash(&s));
            assert_eq!(h, rt::slice_tests::hash_via_trait::<[u8]>(&bs));
            assert_eq!(h, rt::Hash::hash(&bs));
            if n > 0 {
                let mut fl = rt::clone_vec(&bs);
                let pos = t.pick(n);
                fl[pos as usize] = fl[pos as usize] ^ (1u8 << t.pick(7) as u8);
                let lo = t.pick(n + 1);
                let hi = lo + t.pick(n - lo + 1);
                assert!(rt::Hash::hash(&fl) != h);
                assert_eq!(
                    rt::Hash::hash(&Str::from(&s[lo as usize..hi as usize])),
                    rt::Hash::hash(&bs[lo as usize..hi as usize])
                );
            }
            let mut longer = rt::clone_vec(&bs);
            longer.push(0);
            assert!(rt::Hash::hash(&longer) != h);
        }
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn slice_helpers_work_directly_on_linear_structs_and_atomics() {
    rt::testing::check(|| {
        let mut va = rt::slice_tests::lin_vec(10, 20, 30, 40);
        let vb = rt::slice_tests::lin_vec(10, 20, 30, 40);
        {
            let a = &va[..];
            let b = &vb[..];
            assert_eq!(a.len() as u64, 4);
            assert!(!rt::slice::is_empty(a));
            assert!(a == b);
            assert!(matches!(rt::slice::cmp(a, b), Ordering::Equal));
            assert_eq!(rt::Hash::hash(a), rt::Hash::hash(b));
            assert_eq!(rt::Hash::hash(a), rt::Hash::hash(a));
            let mut sum = 0u64;
            rt::slice::for_each(a, |tok| {
                sum += tok.id;
            });
            assert_eq!(sum, 100);
            assert!(rt::slice::find_index(a, |tok| tok.id == 30) == Some(2));
            assert!(matches!(rt::slice::find_index(a, |tok| tok.id == 99), None));
            assert!(rt::slice::any(a, |tok| tok.id == 40));
            assert!(!rt::slice::any(a, |tok| tok.id == 99));
            assert!(rt::slice::all(a, |tok| tok.id >= 10));
            assert!(!rt::slice::all(a, |tok| tok.id > 10));
            assert!(
                rt::slice::binary_search_by(a, |tok| -> Result<_, std::convert::Infallible> {
                    Ok(tok.id.cmp(&30))
                })
                .ok()
                    == Some(2)
            );
            assert!(matches!(
                rt::slice::binary_search_by(a, |tok| -> Result<_, std::convert::Infallible> {
                    Ok(tok.id.cmp(&25))
                })
                .ok(),
                None
            ));
            assert_eq!(
                rt::sure(rt::slice::partition_point(
                    a,
                    |tok| -> Result<_, std::convert::Infallible> { Ok(tok.id < 30) }
                )),
                2
            );
        }
        rt::slice_tests::lin_swap_rotate(&mut va[..4]);
        assert!(matches!(rt::slice::cmp(&va, &vb), Ordering::Greater));
        let mut da = 0u64;
        let mut db = 0u64;
        va.into_iter().for_each(|tok: LinTok| {
            da += rt::slice_tests::lin_drop(tok);
        });
        vb.into_iter().for_each(|tok: LinTok| {
            db += rt::slice_tests::lin_drop(tok);
        });
        assert_eq!(da, 100);
        assert_eq!(db, 100);
        let mut av: Vec<Atomic<u64>> = Vec::with_capacity(3);
        av.push(rt::Atomic::<u64>::new(5));
        av.push(rt::Atomic::<u64>::new(15));
        av.push(rt::Atomic::<u64>::new(25));
        {
            let s = &av[..];
            assert_eq!(s.len() as u64, 3);
            assert!(!rt::slice::is_empty(s));
            assert!(rt::slice::any(s, |x| x.load(rt::sync::Ordering::Relaxed) == 15));
            assert!(rt::slice::all(s, |x| x.load(rt::sync::Ordering::Relaxed) >= 5));
        }
        av.into_iter().for_each(|x: Atomic<u64>| {
            let _ = x.into_inner();
        });
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn stable_sort_preserves_order_and_ties_across_random_shapes_through_513() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for n in 0u64..=513 {
            for &shape in rt::slice_tests::RAND_WIDE.iter() {
                rt::slice_tests::check_stable_pair64_rand(n, shape, &mut t);
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn stable_sort_preserves_order_and_ties_on_random_large_and_wide_element_slices() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for &n in rt::slice_tests::PAIR_LARGE_SIZES.iter() {
            for &shape in rt::slice_tests::RAND_WIDE.iter() {
                rt::slice_tests::check_stable_pair64_rand(n, shape, &mut t);
            }
        }
        for &n in rt::slice_tests::PAIR_BOUNDARY_SIZES.iter() {
            rt::slice_tests::check_stable_pair64_rand(n, RandShape::Word, &mut t);
        }
        for &n in rt::slice_tests::WIDE64_STABLE_SIZES.iter() {
            for &mode in rt::slice_tests::WIDE64_RAND_MODES.iter() {
                let mut st = rt::slice_tests::sub_tape(&mut t);
                let mut ws = (0..n)
                    .map(|i| Wide64 {
                        key: match mode {
                            Wide64RandMode::Pick128 => st.pick(128),
                            Wide64RandMode::Pick4 => st.pick(4),
                        },
                        tag: i,
                        pad: rt::slice_tests::wide64_pad(i),
                    })
                    .collect::<Vec<_>>();
                rt::slice_tests::check_wide64_stable(
                    &mut ws,
                    &rt::text(&[&"w64 stable n=", &n, &" m=", &mode]),
                );
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
// ── Unstable sorting ─────────────────────────────────────────────────────────────────────────────
#[test]
#[cfg(test)]
fn unstable_sort_matches_the_reference_on_fixed_shapes_adversarial_patterns_and_all_27_pivot_triples()
 {
    rt::testing::check(|| {
        for &n in [0u64, 1, 2, 16, 17].iter() {
            let mut xs = (0..n).map(|i| n - i).collect::<Vec<_>>();
            rt::slice_tests::check_u_matches(&mut xs, &rt::text(&[&"tiny n=", &n]));
        }
        for &s in rt::slice_tests::DET_1K.iter() {
            let mut xs = (0u64..1000)
                .map(|i| rt::slice_tests::gen_det_key(s, 1000, i))
                .collect::<Vec<_>>();
            rt::slice_tests::check_u_matches(&mut xs, &rt::text(&[&"1k s=", &s]));
        }
        let mut sg = (0u64..1000)
            .map(|i| i as i64 * 37 - 500)
            .collect::<Vec<_>>();
        rt::slice_tests::check_u_matches(&mut sg, "signed 1k");
        for a in 0u64..3 {
            for b in 0u64..3 {
                for c in 0u64..3 {
                    let mut xs: Vec<u64> = (0u64..19)
                        .map(|i| (i * 7 + a + b * 3 + c * 5) % 3)
                        .collect::<Vec<_>>();
                    xs[0] = a;
                    xs[9] = b;
                    xs[18] = c;
                    let want = rt::slice_tests::ref_sort(&xs);
                    rt::slice_tests::run_vec(&mut xs, AllocMode::ZeroAlloc, |s| {
                        s.sort_unstable_by(|&x, &y| x.cmp(&y))
                    });
                    rt::slice_tests::assert_eq_vec(
                        &xs,
                        &want,
                        &rt::text(&[&"triple ", &a, &b, &c]),
                    );
                }
            }
        }
        let n = 512u64;
        let half = n / 2;
        for &s in rt::slice_tests::ADV_SHAPES.iter() {
            let mut xs: Vec<u64> = (0..n)
                .map(|i| match s {
                    AdvShape::Asc => i,
                    AdvShape::Desc => n - 1 - i,
                    AdvShape::Const => 42,
                    AdvShape::OrganPipe => {
                        if i < half {
                            i
                        } else {
                            n - 1 - i
                        }
                    }
                    AdvShape::AntiQsort => {
                        if i < half {
                            if i % 2 == 0 { i + 1 } else { half + i }
                        } else {
                            (i - half) * 2 + 2
                        }
                    }
                    AdvShape::TwoExtremes => {
                        if i % 3 == 0 {
                            0
                        } else {
                            u64::MAX
                        }
                    }
                })
                .collect::<Vec<_>>();
            rt::slice_tests::check_u_matches(&mut xs, &rt::text(&[&"adv s=", &s]));
        }
        for m in 17u64..=300 {
            for &s in rt::slice_tests::DET_UNSTABLE.iter() {
                let mut xs = (0..m)
                    .map(|i| rt::slice_tests::gen_det_key(s, m, i))
                    .collect::<Vec<_>>();
                rt::slice_tests::check_u_matches(&mut xs, &rt::text(&[&"u n=", &m, &" s=", &s]));
            }
        }
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn unstable_sort_matches_the_reference_across_random_shapes() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let mut x1k = (0u64..1000)
            .map(|_| rt::slice_tests::gen_rand_key(RandShape::Word, &mut t))
            .collect::<Vec<_>>();
        rt::slice_tests::check_u_matches(&mut x1k, "1k s=Word");
        let mut adv = (0u64..512).map(|_| t.pick(5)).collect::<Vec<_>>();
        rt::slice_tests::check_u_matches(&mut adv, "adv pick5");
        for m in 17u64..=300 {
            for &s in rt::slice_tests::RAND_UNSTABLE.iter() {
                let mut st = rt::slice_tests::sub_tape(&mut t);
                let mut xs = (0..m)
                    .map(|_| rt::slice_tests::gen_rand_key(s, &mut st))
                    .collect::<Vec<_>>();
                rt::slice_tests::check_u_matches(&mut xs, &rt::text(&[&"u n=", &m, &" s=", &s]));
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn unstable_sort_matches_the_reference_on_random_duplicate_slices_without_allocating() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let mut dups = (0u64..10_000).map(|_| t.pick(7)).collect::<Vec<_>>();
        rt::slice_tests::check_u_matches(&mut dups, "dups 10k");
        let mut ticks = (0u64..300)
            .map(|i| Tick {
                at: t.pick(5),
                seq: i,
            })
            .collect::<Vec<_>>();
        rt::slice_tests::check_u_matches(&mut ticks, "ticks 300");
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn unstable_sort_handles_mcilroy_adversarial_inputs() {
    rt::testing::check(|| {
        for &n in [0u64, 1, 2, 3, 4, 17, 63, 64, 127, 128].iter() {
            let xs = &mut rt::filled::<u64>(0, n)[..];
            let val = &mut rt::filled::<u64>(n, n)[..];
            for i in 0..n {
                xs[i as usize] = i;
            }
            let mut nsolid = if n >= 3 {
                val[0] = 0;
                val[1] = 2;
                val[2] = 1;
                3u64
            } else {
                0
            };
            let mut cand = 0u64;
            xs.sort_unstable_by(|&x, &y| {
                if val[x as usize] == n && val[y as usize] == n {
                    if x == cand {
                        val[x as usize] = nsolid;
                    } else {
                        val[y as usize] = nsolid;
                    }
                    nsolid += 1;
                }
                if val[x as usize] == n {
                    cand = x;
                    Ordering::Greater
                } else if val[y as usize] == n {
                    cand = y;
                    Ordering::Less
                } else {
                    val[x as usize].cmp(&val[y as usize])
                }
            });
            rt::slice_tests::assert_perm(xs, n, &rt::text(&[&"mcilroy n=", &n]));
            for i in 1..n {
                assert!(val[xs[(i - 1) as usize] as usize] <= val[xs[i as usize] as usize]);
            }
            let mut ks = (0..n)
                .map(|i| {
                    if val[i as usize] == n {
                        n + (n - 1 - i)
                    } else {
                        val[i as usize]
                    }
                })
                .collect::<Vec<_>>();
            rt::slice_tests::check_u_matches(&mut ks, &rt::text(&[&"mcilroy keys n=", &n]));
        }
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn unstable_sort_matches_the_reference_on_random_inline_heap_shared_prefix_and_unicode_strings() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let mut nums = (0u64..300)
            .map(|_| rt::text(&[&t.pick(50)]))
            .collect::<Vec<_>>();
        let mut nst = rt::clone_vec(&nums);
        let nw = rt::slice_tests::ref_sort(&nums);
        rt::slice_tests::run_vec(&mut nums, AllocMode::ZeroAlloc, |s| {
            s.sort_unstable_by(|a, b| a.cmp(b))
        });
        rt::slice_tests::run_vec(&mut nst, AllocMode::ExactOne, |s| {
            s.sort_by(|a, b| a.cmp(b))
        });
        assert!(nums == nw);
        assert!(nst == nw);
        let mut mixed: Vec<Str> = Vec::with_capacity(160);
        for i in 0u64..160 {
            let p = if i % 3 == 0 {
                ""
            } else if i % 3 == 1 {
                "sso_"
            } else {
                "shared_long_heap_string_prefix_01234567_"
            };
            let tail = if i % 5 == 0 {
                "_tail_extra_bytes_for_heap_path"
            } else {
                ""
            };
            mixed.push(rt::text(&[&p, &t.pick(97), &tail]));
        }
        rt::slice_tests::check_u_matches(&mut mixed, "str mixed 160");
        for &domain in rt::slice_tests::STR_DOMAINS.iter() {
            let mut xs: Vec<Str> = Vec::with_capacity(257);
            for i in 0u64..257 {
                let k = rt::slice_tests::draw_key(domain, &mut t) % 900_000_000 + 100_000_000;
                xs.push(if (i & 1) == 0 {
                    rt::text(&[&"k_", &k])
                } else {
                    rt::text(&[&"heap_string_prefix_exceeding_sso_", &k])
                });
            }
            rt::slice_tests::check_u_matches(&mut xs, &rt::text(&[&"str dup domain=", &domain]));
        }
        let mut v: Vec<Str> = Vec::with_capacity(664);
        let pfx = "pppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppp";
        for _ in 0u64..64 {
            v.push(rt::text(&[&pfx, &(t.pick(97) + 10)]));
        }
        let base = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_-";
        for k in 0u64..600 {
            let n = t.pick(41);
            if (k & 7) == 0 {
                let st = t.pick(20);
                v.push(Str::from(&base[st as usize..(st + n) as usize]));
            } else {
                let mut raw = Bytes::with_capacity((n + 4) as usize);
                for _ in 0..n {
                    rt::push_byte(&mut raw, (97 + t.pick(26)) as u8);
                }
                if (k & 15) == 3 {
                    rt::push_bytes(&mut raw, "\u{00FF}".as_bytes());
                }
                v.push(bytes_to_str(&raw)?);
            }
        }
        rt::slice_tests::check_u_matches(&mut v, "str corpus");
        let mut adv = (0u64..2048)
            .map(|_| rt::text(&[&rt::slice_tests::word(&mut t)]))
            .collect::<Vec<_>>();
        rt::slice_tests::check_u_matches(&mut adv, "str adv 2048");
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn unstable_sort_matches_the_reference_on_50_000_random_and_repeated_u64_and_u8_items() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for &shape in rt::slice_tests::BULK_SHAPES.iter() {
            let mut st = rt::slice_tests::sub_tape(&mut t);
            let mut g64: Vec<u64> = Vec::with_capacity(50_000);
            let mut g8: Vec<u8> = Vec::with_capacity(50_000);
            for _ in 0u64..50_000 {
                let w = rt::slice_tests::word(&mut st);
                let k = match shape {
                    BulkShape::Full => w,
                    BulkShape::Mod1000 => w % 1000,
                };
                g64.push(k);
                g8.push((k >> 7) as u8);
            }
            rt::slice_tests::check_u_matches(&mut g64, &rt::text(&[&"50k u64 s=", &shape]));
            rt::slice_tests::check_u_matches(&mut g8, &rt::text(&[&"50k u8 s=", &shape]));
        }
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
// ── Scalar radix and float sorting ───────────────────────────────────────────────────────────────
#[test]
#[cfg(test)]
fn sort_u64_matches_the_reference_across_fixed_tiers_distributions_and_sentinel_guards() {
    rt::testing::check(|| {
        for &n in rt::slice_tests::U64_RADIX_SIZES.iter() {
            for &mode in rt::slice_tests::U64_DET_MODES.iter() {
                let mut v: Vec<u64> = (0..n)
                    .map(|i| match mode {
                        U64DetMode::Asc => i,
                        U64DetMode::Desc => n - 1 - i,
                        U64DetMode::DescTriples => (n - 1 - i) / 3,
                        U64DetMode::Const => 0xDEAD_BEEF_CAFE_BABE,
                        U64DetMode::AltExtremes => {
                            if (i & 1) == 0 {
                                u64::MAX
                            } else {
                                0
                            }
                        }
                        U64DetMode::DescHighPairs => {
                            (((n - 1 - i) >> 1) << 51) | ((i & 1) * 77 + 3)
                        }
                        U64DetMode::ClusteredHigh => ((i / 6) << 50) | (6 - (i % 6)),
                        U64DetMode::MidMaxOutlier => {
                            if i == n / 2 {
                                u64::MAX
                            } else {
                                (n - i) % 509
                            }
                        }
                    })
                    .collect::<Vec<_>>();
                let w = rt::slice_tests::ref_sort(&v);
                let alloc: AllocMode = match mode {
                    U64DetMode::Asc
                    | U64DetMode::Desc
                    | U64DetMode::DescTriples
                    | U64DetMode::Const => AllocMode::ZeroAlloc,
                    U64DetMode::AltExtremes | U64DetMode::MidMaxOutlier => AllocMode::AtMostOne,
                    U64DetMode::DescHighPairs | U64DetMode::ClusteredHigh => {
                        if n <= 4096 {
                            AllocMode::ZeroAlloc
                        } else {
                            AllocMode::AtMostOne
                        }
                    }
                };
                rt::slice_tests::run_vec(&mut v, alloc, |xs| xs.sort_unstable());
                rt::slice_tests::assert_eq_vec(
                    &v,
                    &w,
                    &rt::text(&[&"sort_u64 n=", &n, &" m=", &mode]),
                );
            }
        }
        let mut guard: Vec<u64> = vec![999, 888, 50, 10, 40, 20, 30, 777, 666];
        {
            let sub = &mut guard[2..7];
            rt::slice_tests::run_slice(sub, AllocMode::ZeroAlloc, |xs| xs.sort_unstable());
        }
        assert!(guard == vec![999, 888, 10, 20, 30, 40, 50, 777, 666]);
        let mut sk = (0u64..64)
            .map(|i| {
                if i == 0 {
                    0x8000_0000_0000_0000u64
                } else {
                    (64 - i) & 15
                }
            })
            .collect::<Vec<_>>();
        let skw = rt::slice_tests::ref_sort(&sk);
        rt::slice_tests::run_vec(&mut sk, AllocMode::AtMostOne, |xs| xs.sort_unstable());
        assert!(sk == skw);
        assert_eq!(sk[63], 0x8000_0000_0000_0000);
        for &n in rt::slice_tests::SMALL_NET_SIZES.iter() {
            let mut a = (0..n)
                .map(|i| {
                    if i == 0 {
                        u64::MAX
                    } else if i == 1 {
                        0
                    } else {
                        i.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    }
                })
                .collect::<Vec<_>>();
            let w = rt::slice_tests::ref_sort(&a);
            rt::slice_tests::run_vec(&mut a, AllocMode::ZeroAlloc, |xs| xs.sort_unstable());
            rt::slice_tests::assert_eq_vec(&a, &w, &rt::text(&[&"net det n=", &n]));
        }
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn sort_u64_matches_the_reference_across_random_distributions_and_small_networks() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for &n in rt::slice_tests::U64_RADIX_SIZES.iter() {
            let alloc: AllocMode = if n <= 4096 {
                AllocMode::ZeroAlloc
            } else {
                AllocMode::AtMostOne
            };
            for &mode in rt::slice_tests::U64_RAND_MODES.iter() {
                let mut st = rt::slice_tests::sub_tape(&mut t);
                let mut v: Vec<u64> = (0..n)
                    .map(|_| match mode {
                        U64RandMode::Pick17 => st.pick(17),
                        U64RandMode::HiPrefix8 => 0xAA00_0000_0000_0000 | st.pick(256),
                        U64RandMode::HiPrefix32 => {
                            0xFFFF_FFF0_0000_0000 | (rt::slice_tests::word(&mut st) & 0xFFFF_FFFF)
                        }
                        U64RandMode::Full => rt::slice_tests::word(&mut st),
                    })
                    .collect::<Vec<_>>();
                let w = rt::slice_tests::ref_sort(&v);
                rt::slice_tests::run_vec(&mut v, alloc, |xs| xs.sort_unstable());
                rt::slice_tests::assert_eq_vec(
                    &v,
                    &w,
                    &rt::text(&[&"sort_u64 n=", &n, &" m=", &mode]),
                );
            }
        }
        for &n in rt::slice_tests::SMALL_NET_SIZES.iter() {
            let mut a = (0..n)
                .map(|_| rt::slice_tests::word(&mut t))
                .collect::<Vec<_>>();
            let w = rt::slice_tests::ref_sort(&a);
            rt::slice_tests::run_vec(&mut a, AllocMode::ZeroAlloc, |xs| xs.sort_unstable());
            rt::slice_tests::assert_eq_vec(&a, &w, &rt::text(&[&"net n=", &n]));
        }
        Ok(())
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn to_vec_on_u8_slices_copies_1_byte_small_odd_subslice_const_and_arena_buffers_without_aliasing() {
    rt::testing::check(|| {
        let sizes: [u64; 17] = [
            1, 2, 3, 4, 7, 8, 15, 16, 17, 24, 31, 32, 33, 63, 64, 65, 257,
        ];
        for si in 0u64..sizes.len() as u64 {
            let n = sizes[si as usize];
            let mut src: Vec<u8> = Vec::with_capacity(n as usize);
            for i in 0u64..n {
                src.push(((i * 31 + 17 + si) & 255) as u8);
            }
            let mut out: Vec<u8> = (&src).to_vec();
            assert_eq!(out.len() as u64, n);
            for i in 0u64..n {
                assert_eq!(out[i as usize], src[i as usize]);
            }
            // Mutating the copy does not touch the source, and mutating the source does not touch the copy.
            // Mutating the copy does not touch the source, and mutating the source does not touch the copy.
            let orig0 = src[0];
            let orig_last = src[(n - 1) as usize];
            out[0] = orig0 ^ 255;
            assert_eq!(src[0], orig0);
            src[(n - 1) as usize] = orig_last ^ 170;
            let expect_out_last = if n == 1 { orig0 ^ 255 } else { orig_last };
            assert_eq!(out[(n - 1) as usize], expect_out_last);
        }
        // Unaligned subslice copy preserves exact range and independence.
        // Unaligned subslice copy preserves exact range and independence.
        let mut host: Vec<u8> = Vec::with_capacity(100);
        for i in 0u64..100 {
            host.push(((i * 13 + 5) & 255) as u8);
        }
        let mut sub: Vec<u8> = host[3..95].to_vec();
        assert_eq!(sub.len() as u64, 92);
        for i in 0u64..92 {
            assert_eq!(sub[i as usize], host[(i + 3) as usize]);
        }
        sub[0] = 0;
        assert_eq!(host[3], ((3u64 * 13 + 5) & 255) as u8);
        // Const array coerced to slice yields an owned mutable Vec<u8>.
        // Const array coerced to slice yields an owned mutable Vec<u8>.
        let mut from_const: Vec<u8> = rt::slice_tests::TO_VEC_CONST_BYTES.to_vec();
        assert_eq!(from_const.len() as u64, 7);
        assert_eq!(from_const[0], 11);
        assert_eq!(from_const[6], 77);
        from_const[0] = 99;
        assert_eq!(from_const[0], 99);
        assert_eq!(rt::slice_tests::TO_VEC_CONST_BYTES[0], 11);
        // Arena slice escapes its region via to_vec as an independent owned Vec<u8>.
        // Arena slice escapes its region via to_vec as an independent owned Vec<u8>.
        let escaped: Vec<u8> = {
            let s = &mut rt::filled::<u8>(0, 29)[..];
            for i in 0u64..29 {
                s[i as usize] = (i + 100) as u8;
            }
            s.to_vec()
        };
        assert_eq!(escaped.len() as u64, 29);
        assert_eq!(escaped[0], 100);
        assert_eq!(escaped[28], 128);
        Ok(())
    });
}
