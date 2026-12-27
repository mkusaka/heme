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
impl PartialEq for rt::slice_tests::Wide64 {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
#[cfg(test)]
impl Eq for rt::slice_tests::Wide64 {}

// std/slice_tests.blood
#[cfg(test)]
impl PartialOrd for rt::slice_tests::Wide64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for rt::slice_tests::Wide64 {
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
    rt::testing::check(|| (0..8).try_for_each(run));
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
    rt::testing::check(|| (0..8).try_for_each(run));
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
    rt::testing::check(|| (0..8).try_for_each(run));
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
    rt::testing::check(|| (0..8).try_for_each(run));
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
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn eq_and_cmp_handle_block_boundaries_custom_equality_nested_json_and_floats() {
    rt::testing::check(|| {
        {
            for n in 0u64..=40 {
                let a = &mut rt::filled::<u8>(0, n)[..];
                let b = &mut rt::filled::<u8>(0, n)[..];
                for i in 0..n {
                    let v = ((i * 13 + 5) & 255) as u8;
                    a[i as usize] = v;
                    b[i as usize] = v;
                }
                assert!(a == b);
                assert!(!(a == &mut rt::filled::<u8>(0, n + 1)[..]));
                for pos in 0..n {
                    b[pos as usize] = a[pos as usize] ^ 1;
                    assert!(!(a == b));
                    b[pos as usize] = a[pos as usize];
                }
            }
            for &n in rt::slice_tests::CMP_BOUND_LENS.iter() {
                let a = &mut rt::filled::<u8>(0, n)[..];
                let b = &mut rt::filled::<u8>(0, n)[..];
                for i in 0..n {
                    let v = ((i * 7 + 3) & 255) as u8;
                    a[i as usize] = v;
                    b[i as usize] = v;
                }
                assert!(a == b);
                assert!(matches!(rt::slice::cmp(a, b), Ordering::Equal));
                if n > 0 {
                    b[(n - 1) as usize] = b[(n - 1) as usize].wrapping_add(1);
                    let g = rt::slice::cmp(a, b);
                    assert!(!(a == b), "{}", rt::text(&[&"eq tail n=", &n]));
                    assert!(
                        if a[(n - 1) as usize] < b[(n - 1) as usize] {
                            matches!(g, Ordering::Less)
                        } else {
                            matches!(g, Ordering::Greater)
                        },
                        "{}",
                        rt::text(&[&"cmp tail n=", &n])
                    );
                }
            }
            let pa = &mut rt::filled::<ParityByte>(ParityByte { v: 2 }, 20)[..];
            let pb = &mut rt::filled::<ParityByte>(ParityByte { v: 4 }, 20)[..];
            assert!(pa == pb);
            pb[19] = ParityByte { v: 5 };
            assert!(!(pa == pb));
            let n64: f64 = f64::NAN;
            let n32: f32 = f32::NAN;
            assert!(!(&[n64] == &[n64]));
            assert!(!(&[n32] == &[n32]));
            assert!(&[-0.0] == &[0.0]);
            assert!(&[-0.0f32] == &[0.0f32]);
            let fa = &mut rt::filled::<f64>(1.5, 20)[..];
            let fb = &mut rt::filled::<f64>(1.5, 20)[..];
            assert!(fa == fb);
            fa[10] = n64;
            fb[10] = n64;
            assert!(!(fa == fb));
            assert!(!(fa == fa));
        }
        for &n in [127u64, 128, 129, 256, 257].iter() {
            let x: Vec<u8> = vec![3; n as usize];
            let mut y: Vec<u8> = vec![3; n as usize];
            assert!(&x == &y);
            for &pos in [0u64, 31, 32, 63, 64, 95, 96, 126, n - 1].iter() {
                y[pos as usize] = 4;
                assert!(!(&x == &y));
                y[pos as usize] = 3;
            }
        }
        let sa = (0u64..20)
            .map(|i| rt::text(&[&"item-", &i]))
            .collect::<Vec<_>>();
        let mut sb = rt::clone_vec(&sa);
        assert!(&sa == &sb);
        sb[1] = Str::lit("different");
        assert!(!(&sa == &sb));
        sb[1] = Str::lit("item-1");
        sb[19] = Str::lit("different-tail");
        assert!(!(&sa == &sb));
        // Depth-64 nested JSON arrays must visit each element once (no exponential blowup).
        // Depth-64 nested JSON arrays must visit each element once (no exponential blowup).
        let mut js = Str::new();
        for _ in 0u64..64 {
            js.push_str("[");
        }
        js.push_str("1");
        for _ in 0u64..64 {
            js.push_str("]");
        }
        assert!(rt::slice_tests::json_eq_linear(
            &rt::json::decode::<Value>(&js)?,
            &rt::json::decode::<Value>(&js)?
        ));
        let mut x1: Vec<u64> = vec![7; 17];
        let mut x2: Vec<u64> = vec![7; 17];
        assert!(&x1 == &x2);
        assert!(matches!((&x1).cmp(&&x2), Ordering::Equal));
        x2[16] = 8;
        assert!(!(&x1 == &x2));
        assert!(matches!((&x1).cmp(&&x2), Ordering::Less));
        x2[16] = 7;
        x2[1] = 6;
        assert!(matches!((&x1).cmp(&&x2), Ordering::Greater));
        x1[0] = 5;
        assert!(matches!((&x1).cmp(&&x2), Ordering::Less));
        let p = (0u64..40).map(|i| i * 11).collect::<Vec<_>>();
        let mut q = rt::clone_vec(&p);
        q[23] += 1;
        assert!(!(&p == &q));
        assert!(matches!(rt::slice::cmp(&p, &q), Ordering::Less));
        assert!(matches!(rt::slice::cmp(&q, &p), Ordering::Greater));
        Ok(())
    });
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
    rt::testing::check(|| (0..8).try_for_each(run));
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
            None => assert!(false, "{}", "binary_search_by missed duplicate 2"),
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
    rt::testing::check(|| (0..8).try_for_each(run));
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
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn rotate_copy_within_and_chunks_mut_each_trap_on_invalid_bounds() {
    rt::testing::check(|| {
        for &(n, a, m, b) in rt::slice_tests::ROTATE_TRAPS.iter() {
            rt::testing::expect_trap_msg("requires_violation", || {
                let xs = &mut rt::filled::<u64>(0, n)[..];
                rt::slice::rotate(xs, a, m, b);
            });
        }
        for &(n, at, from, cnt) in rt::slice_tests::COPY_WITHIN_TRAPS.iter() {
            rt::testing::expect_trap_msg("requires_violation", || {
                let xs = &mut rt::filled::<u64>(0, n)[..];
                copy_within(xs, at, from, cnt);
            });
        }
        rt::testing::expect_trap_msg("requires_violation", || {
            let xs = &mut rt::filled::<u64>(0, 4)[..];
            rt::slice::chunks_mut_each(xs, 0, |_, _ch| {});
        });
        Ok(())
    });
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
        av.push(rt::Atomic::new(5));
        av.push(rt::Atomic::new(15));
        av.push(rt::Atomic::new(25));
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
// ── Stable sorting ───────────────────────────────────────────────────────────────────────────────
#[test]
#[cfg(test)]
fn stable_sort_preserves_order_and_ties_on_fixed_small_and_medium_slices() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<TaggedU16>() as u64, 4);
        assert_eq!(std::mem::size_of::<TaggedU32>() as u64, 8);
        assert_eq!(std::mem::size_of::<TaggedI32>() as u64, 8);
        assert_eq!(std::mem::size_of::<TaggedI64>() as u64, 16);
        assert_eq!(std::mem::size_of::<NonCopyU32>() as u64, 8);
        let mut desc = (0u64..300).map(|i| 300 - i).collect::<Vec<_>>();
        rt::slice_tests::sort_vec(&mut desc, AllocMode::ZeroAlloc);
        for i in 0u64..300 {
            assert_eq!(desc[i as usize], i + 1);
        }
        let mut words = (0u64..40)
            .map(|i| rt::text(&[&"k_", &((39 - i) % 11)]))
            .collect::<Vec<_>>();
        let ww = rt::slice_tests::ref_sort(&words);
        rt::slice_tests::sort_vec(&mut words, AllocMode::ZeroAlloc);
        assert!(words == ww);
        for n in 0u64..=64 {
            for &s in rt::slice_tests::DET_TAGGED.iter() {
                rt::slice_tests::check_tagged_u32_det(n, s);
            }
        }
        for &n in rt::slice_tests::TAGGED_LARGE_SIZES.iter() {
            for &s in rt::slice_tests::DET_TAGGED.iter() {
                rt::slice_tests::check_tagged_u32_det(n, s);
            }
        }
        for n in 0u64..=32 {
            let mut vs: Vec<TaggedStr> = Vec::with_capacity(n as usize);
            for i in 0..n {
                vs.push(TaggedStr {
                    key: (i % 4) as u32,
                    tag: i as u32,
                    payload: rt::text(&[&"owned_payload_prefix_exceeds_sso_", &i]),
                });
            }
            rt::slice_tests::check_tagged_str_vec(&mut vs);
        }
        for &n in [7u64, 33, 255, 256].iter() {
            let mut iv = (0..n)
                .map(|i| {
                    rt::slice_tests::I64_SORT_POOL[((rt::slice_tests::I64_SORT_POOL.len() as u64
                        - 1)
                        - (i % rt::slice_tests::I64_SORT_POOL.len() as u64))
                        as usize]
                })
                .collect::<Vec<_>>();
            let iw = rt::slice_tests::ref_sort(&iv);
            rt::slice_tests::sort_vec(&mut iv, AllocMode::ZeroAlloc);
            assert!(iv == iw);
        }
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn stable_sort_matches_the_reference_and_preserves_ties_on_random_small_and_medium_slices() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for &n in [0u64, 1, 2, 16, 32, 33, 100, 255, 256, 257, 300].iter() {
            let mut xs = (0..n)
                .map(|_| rt::slice_tests::word(&mut t))
                .collect::<Vec<_>>();
            let w = rt::slice_tests::ref_sort(&xs);
            rt::slice_tests::sort_vec(
                &mut xs,
                (if n <= 256 {
                    AllocMode::ZeroAlloc
                } else {
                    AllocMode::ExactOne
                }),
            );
            rt::slice_tests::assert_eq_vec(&xs, &w, &rt::text(&[&"sort u64 n=", &n]));
        }
        for n in 0u64..=64 {
            for &s in rt::slice_tests::RAND_TAGGED.iter() {
                rt::slice_tests::check_tagged_u32_rand(n, s, &mut t);
            }
        }
        for &n in rt::slice_tests::TAGGED_LARGE_SIZES.iter() {
            for &s in rt::slice_tests::RAND_TAGGED.iter() {
                rt::slice_tests::check_tagged_u32_rand(n, s, &mut t);
            }
            let mut v16 = (0..n)
                .map(|i| TaggedU16 {
                    key: t.pick(8) as u16,
                    tag: i as u16,
                })
                .collect::<Vec<_>>();
            rt::slice_tests::sort_vec(
                &mut v16,
                (if n <= 256 {
                    AllocMode::ZeroAlloc
                } else {
                    AllocMode::AtMostOne
                }),
            );
            let k16 = (0..n)
                .map(|i| v16[i as usize].key as u64)
                .collect::<Vec<_>>();
            let t16 = (0..n)
                .map(|i| v16[i as usize].tag as u64)
                .collect::<Vec<_>>();
            rt::slice_tests::assert_stable_kt(&k16, &t16, &rt::text(&[&"u16 n=", &n]));
        }
        for &n in [100u64, 256].iter() {
            let mut vs: Vec<TaggedStr> = Vec::with_capacity(n as usize);
            for i in 0..n {
                vs.push(TaggedStr {
                    key: t.pick(8) as u32,
                    tag: i as u32,
                    payload: rt::text(&[&"owned_payload_prefix_exceeds_sso_", &i]),
                });
            }
            rt::slice_tests::check_tagged_str_vec(&mut vs);
        }
        for &n in [33u64, 40, 64, 100, 255, 256].iter() {
            let mut v: Vec<NonCopyU32> = Vec::with_capacity(n as usize);
            for i in 0..n {
                v.push(NonCopyU32 {
                    key: t.pick(8) as u32,
                    tag: i as u32,
                });
            }
            rt::slice_tests::sort_vec(&mut v, AllocMode::ZeroAlloc);
            let ks = (0..n).map(|i| v[i as usize].key as u64).collect::<Vec<_>>();
            let ts = (0..n).map(|i| v[i as usize].tag as u64).collect::<Vec<_>>();
            rt::slice_tests::assert_stable_kt(&ks, &ts, &rt::text(&[&"noncopy n=", &n]));
        }
        let p32: [i32; 5] = [i32::MIN, -1, 0, 1, i32::MAX];
        for &n in [33u64, 255, 256].iter() {
            let mut iv = (0..n)
                .map(|_| {
                    rt::slice_tests::I64_SORT_POOL
                        [t.pick(rt::slice_tests::I64_SORT_POOL.len() as u64) as usize]
                })
                .collect::<Vec<_>>();
            let iw = rt::slice_tests::ref_sort(&iv);
            rt::slice_tests::sort_vec(&mut iv, AllocMode::ZeroAlloc);
            assert!(iv == iw);
            let mut t32 = (0..n)
                .map(|i| TaggedI32 {
                    key: p32[t.pick(p32.len() as u64) as usize],
                    tag: i as u32,
                })
                .collect::<Vec<_>>();
            rt::slice_tests::sort_vec(&mut t32, AllocMode::ZeroAlloc);
            let mut t64 = (0..n)
                .map(|i| TaggedI64 {
                    key: rt::slice_tests::I64_SORT_POOL
                        [t.pick(rt::slice_tests::I64_SORT_POOL.len() as u64) as usize],
                    tag: i,
                })
                .collect::<Vec<_>>();
            rt::slice_tests::sort_vec(&mut t64, AllocMode::ZeroAlloc);
            let k32 = (0..n)
                .map(|i| (t32[i as usize].key as u32 ^ 0x8000_0000) as u64)
                .collect::<Vec<_>>();
            let g32 = (0..n)
                .map(|i| t32[i as usize].tag as u64)
                .collect::<Vec<_>>();
            let k64 = (0..n)
                .map(|i| t64[i as usize].key as u64 ^ 0x8000_0000_0000_0000)
                .collect::<Vec<_>>();
            let g64 = (0..n).map(|i| t64[i as usize].tag).collect::<Vec<_>>();
            rt::slice_tests::assert_stable_kt(&k32, &g32, &rt::text(&[&"i32 n=", &n]));
            rt::slice_tests::assert_stable_kt(&k64, &g64, &rt::text(&[&"i64 n=", &n]));
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn stable_sort_preserves_order_and_ties_across_deterministic_shapes_through_513() {
    rt::testing::check(|| {
        for n in 0u64..=513 {
            for &shape in rt::slice_tests::DET_WIDE.iter() {
                rt::slice_tests::check_stable_pair64_det(n, shape);
            }
        }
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
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn stable_sort_preserves_order_and_ties_on_fixed_large_and_wide_element_slices() {
    rt::testing::check(|| {
        for &n in rt::slice_tests::PAIR_LARGE_SIZES.iter() {
            for &shape in rt::slice_tests::DET_WIDE.iter() {
                rt::slice_tests::check_stable_pair64_det(n, shape);
            }
        }
        for &n in rt::slice_tests::PAIR_BOUNDARY_SIZES.iter() {
            for &shape in rt::slice_tests::DET_ASC_DESC.iter() {
                rt::slice_tests::check_stable_pair64_det(n, shape);
            }
        }
        for &n in rt::slice_tests::WIDE64_STABLE_SIZES.iter() {
            let mut ws = (0..n)
                .map(|i| rt::slice_tests::Wide64 {
                    key: if i % 2 == 0 { n - i } else { i },
                    tag: i,
                    pad: rt::slice_tests::wide64_pad(i),
                })
                .collect::<Vec<_>>();
            rt::slice_tests::check_wide64_stable(
                &mut ws,
                &rt::text(&[&"w64 stable n=", &n, &" zigzag"]),
            );
        }
        Ok(())
    });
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
                    .map(|i| rt::slice_tests::Wide64 {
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
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn sort_by_stays_stable_honors_allocation_bounds_and_forwards_comparator_rows_on_random_slices() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        {
            for &n in rt::slice_tests::PAIR_SORT_BY_SIZES.iter() {
                for &mode in rt::slice_tests::PAIR_RAND_MODES.iter() {
                    let xs = &mut rt::filled::<Pair64>(Pair64 { key: 0, tag: 0 }, n)[..];
                    for i in 0..n {
                        xs[i as usize] = Pair64 {
                            key: match mode {
                                PairRandMode::Pick64 => t.pick(64),
                                PairRandMode::Pick5 => t.pick(5),
                            },
                            tag: i,
                        };
                    }
                    rt::slice_tests::run_slice(
                        xs,
                        (if n <= 256 {
                            AllocMode::ZeroAlloc
                        } else {
                            AllocMode::ExactOne
                        }),
                        |s| {
                            rt::sure(rt::slice::sort_by(
                                s,
                                |&a, &b| -> Result<_, std::convert::Infallible> {
                                    Ok(a.key.cmp(&b.key))
                                },
                            ))
                        },
                    );
                    rt::slice_tests::assert_pairs_stable(
                        xs,
                        &rt::text(&[&"sort_by pair n=", &n, &" m=", &mode]),
                    );
                }
            }
        }
        for &n in [256u64, 300].iter() {
            let mut a = (0..n)
                .map(|i| {
                    if i % 2 == 0 {
                        rt::text(&[&"key_", &t.pick(1_000_003)])
                    } else {
                        rt::text(&[&"long_shared_heap_prefix_0123456789_", &t.pick(1_000_003)])
                    }
                })
                .collect::<Vec<_>>();
            let w = rt::slice_tests::ref_sort(&a);
            rt::slice_tests::run_vec(
                &mut a,
                (if n <= 256 {
                    AllocMode::ZeroAlloc
                } else {
                    AllocMode::ExactOne
                }),
                |s| {
                    rt::sure(rt::slice::sort_by(
                        s,
                        |x, y| -> Result<_, std::convert::Infallible> { Ok(x.cmp(y)) },
                    ))
                },
            );
            assert!(a == w);
        }
        for &n in rt::slice_tests::FWD_U32_SIZES.iter() {
            let mut xs = (0..n)
                .map(|_| rt::slice_tests::word(&mut t))
                .collect::<Vec<_>>();
            let xw = rt::slice_tests::ref_sort(&xs);
            {
                let s = &mut xs[..n as usize];
                rt::sure(rt::slice_tests::fwd_sort_by(
                    s,
                    |&a, &b| -> Result<_, std::convert::Infallible> { Ok(a.cmp(&b)) },
                ));
            }
            assert!(xs == xw);
            let mut ps = (0..n)
                .map(|i| TaggedU32 {
                    key: t.pick(4) as u32,
                    tag: i as u32,
                })
                .collect::<Vec<_>>();
            rt::sure(rt::vec_::sort_by(
                &mut ps,
                |&a, &b| -> Result<_, std::convert::Infallible> { Ok(a.key.cmp(&b.key)) },
            ));
            let ks = (0..n)
                .map(|i| ps[i as usize].key as u64)
                .collect::<Vec<_>>();
            let ts = (0..n)
                .map(|i| ps[i as usize].tag as u64)
                .collect::<Vec<_>>();
            rt::slice_tests::assert_stable_kt(&ks, &ts, &rt::text(&[&"fwd u32 n=", &n, &" rand"]));
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn stable_and_unstable_sort_preserve_all_items_on_fixed_non_transitive_inputs() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<CyclicU32>() as u64, 8);
        assert_eq!(std::mem::size_of::<WrapU32>() as u64, 8);
        // Minimal prefix bypassing the trivial-run shortcut at n = 33.
        // Minimal prefix bypassing the trivial-run shortcut at n = 33.
        let pfx: [u32; 6] = [0, 1, 2, 0, 2, 1];
        let mut c33 = (0u64..33)
            .map(|i| CyclicU32 {
                key: if i < pfx.len() as u64 {
                    pfx[i as usize]
                } else {
                    (i % 3) as u32
                },
                tag: i as u32,
            })
            .collect::<Vec<_>>();
        rt::slice_tests::sort_vec(&mut c33, AllocMode::ZeroAlloc);
        let t33 = (0u64..33)
            .map(|i| c33[i as usize].tag as u64)
            .collect::<Vec<_>>();
        rt::slice_tests::assert_perm(&t33, 33, "cyclic 33");
        for &n in [16u64, 64].iter() {
            let mut xs = (0..n)
                .map(|i| Wide144 {
                    key: i % 3,
                    tag: i,
                    pad: [i; 16],
                })
                .collect::<Vec<_>>();
            rt::sure(rt::vec_::sort_unstable_by(
                &mut xs,
                |a, b| -> Result<_, std::convert::Infallible> {
                    if a.key == b.key {
                        Ok(Ordering::Equal)
                    } else if (a.key + 1) % 3 == b.key {
                        Ok(Ordering::Less)
                    } else {
                        Ok(Ordering::Greater)
                    }
                },
            ));
            let ts = (0..n).map(|i| xs[i as usize].tag).collect::<Vec<_>>();
            rt::slice_tests::assert_perm(&ts, n, &rt::text(&[&"cyclic w144 n=", &n]));
            for i in 0..n {
                rt::slice_tests::assert_wide144_fields(&xs[i as usize], xs[i as usize].tag % 3);
            }
        }
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn unstable_sort_uses_exact_linear_comparisons_on_monotonic_and_constant_runs() {
    rt::testing::check(|| {
        let one = &mut rt::filled::<u64>(5, 1)[..];
        assert_eq!(rt::slice_tests::sort_cmps_0(one), 0);
        assert_eq!(one[0], 5);
        for &(n, kind) in rt::slice_tests::RUN_CMP_CASES.iter() {
            let xs = &mut rt::filled::<u64>(42, n)[..];
            match kind {
                RunKind::Asc => {
                    for i in 0..n {
                        xs[i as usize] = i * 2;
                    }
                }
                RunKind::Desc => {
                    for i in 0..n {
                        xs[i as usize] = n - 1 - i;
                    }
                }
                RunKind::Const => {}
            }
            assert_eq!(rt::slice_tests::sort_cmps_0(xs), n - 1);
            for i in 0..n {
                let want: u64 = match kind {
                    RunKind::Asc => i * 2,
                    RunKind::Desc => i,
                    RunKind::Const => 42,
                };
                assert_eq!(xs[i as usize], want);
            }
        }
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn unstable_sort_keeps_comparisons_within_linear_bounds_on_random_duplicate_slices() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        {
            let bits = &mut rt::filled::<u64>(0, 1000)[..];
            for i in 0u64..1000 {
                bits[i as usize] = t.pick(2);
            }
            bits[0] = 0;
            bits[1] = 1;
            let bits_want = rt::slice_tests::ref_sort(bits);
            assert!(rt::slice_tests::sort_cmps_0(bits) < 3000);
            rt::slice_tests::assert_eq_vec(bits, &bits_want, "cmps bits 1000");
            assert_eq!(bits[0], 0);
            assert_eq!(bits[999], 1);
            let runs = &mut rt::filled::<u64>(0, 1024)[..];
            for i in 0u64..1024 {
                runs[i as usize] = t.pick(4);
            }
            runs[0] = 0;
            runs[1] = 3;
            let runs_want = rt::slice_tests::ref_sort(runs);
            assert!(rt::slice_tests::sort_cmps_0(runs) < 6000);
            rt::slice_tests::assert_eq_vec(runs, &runs_want, "cmps runs 1024");
            assert_eq!(runs[0], 0);
            assert_eq!(runs[1023], 3);
            Ok(())
        }
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn to_vec_allocates_one_buffer_for_flat_u64_items_and_copies_str_slices() {
    rt::testing::check(|| {
        let flat: Vec<u64> = vec![10, 20, 30, 40];
        let h0 = heap_allocs();
        let flat_copy = rt::slice_tests::to_vec_u64_1(&flat);
        assert_eq!(heap_allocs(), h0 + 1);
        assert!(flat_copy == flat);
        let words: Vec<Str> = vec![
            Str::lit("alpha"),
            Str::lit("beta"),
            Str::lit("gamma"),
            Str::lit("omega"),
        ];
        assert!((&words).to_vec() == words);
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn to_vec_on_empty_slices_returns_len_0_with_zero_heap_allocations() {
    rt::testing::check(|| {
        let empty_u8: Vec<u8> = Vec::new();
        let out_u8: Vec<u8> = rt::slice_tests::to_vec_empty_u8_zero_alloc(&empty_u8);
        assert_eq!(out_u8.len() as u64, 0);
        let empty_u64: Vec<u64> = Vec::new();
        let out_u64: Vec<u64> = rt::slice_tests::to_vec_empty_u64_zero_alloc(&empty_u64);
        assert_eq!(out_u64.len() as u64, 0);
        let empty_str: Vec<Str> = Vec::new();
        let out_str: Vec<Str> = (&empty_str).to_vec();
        assert_eq!(out_str.len() as u64, 0);
        let empty_unit: Vec<()> = Vec::new();
        let out_unit: Vec<()> = (&empty_unit).to_vec();
        assert_eq!(out_unit.len() as u64, 0);
        Ok(())
    });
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

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn to_vec_copies_copy_structs_zsts_refined_scalars_and_generic_copy_storable_slices() {
    rt::testing::check(|| {
        let pairs: Vec<ToVecCopyPair> = vec![
            ToVecCopyPair { a: 1, b: 100 },
            ToVecCopyPair { a: 2, b: 200 },
            ToVecCopyPair { a: 3, b: 300 },
        ];
        let mut pairs_copy: Vec<ToVecCopyPair> = (&pairs).to_vec();
        assert_eq!(pairs_copy.len() as u64, 3);
        assert_eq!(pairs_copy[0].a, 1);
        assert_eq!(pairs_copy[2].b, 300);
        pairs_copy[1] = ToVecCopyPair { a: 9, b: 999 };
        assert_eq!(pairs[1].a, 2);
        assert_eq!(pairs[1].b, 200);
        // ZST slice: preserves exact length on both non-empty and generic paths.
        // ZST slice: preserves exact length on both non-empty and generic paths.
        let units: Vec<()> = vec![(), (), (), (), ()];
        let units_copy: Vec<()> = (&units).to_vec();
        assert_eq!(units_copy.len() as u64, 5);
        let units_gen: Vec<()> = rt::slice_tests::to_vec_generic_copy::<()>(&units);
        assert_eq!(units_gen.len() as u64, 5);
        // Refined u8 (erases to u8 -> must truncate back to slice length, never spare cap) and refined u64.
        // Refined u8 (erases to u8 -> must truncate back to slice length, never spare cap) and refined u64.
        let smalls: Vec<u8> = vec![1, 3, 5, 7, 2];
        let smalls_copy: Vec<u8> = (&smalls).to_vec();
        assert_eq!(smalls_copy.len() as u64, 5);
        assert_eq!(smalls_copy[0], 1);
        assert_eq!(smalls_copy[4], 2);
        let words: Vec<u64> = vec![10, 20, 30];
        let words_copy: Vec<u64> = (&words).to_vec();
        assert_eq!(words_copy.len() as u64, 3);
        assert_eq!(words_copy[0], 10);
        assert_eq!(words_copy[2], 30);
        // Generic <T: Copy + Storable> instantiated at both u8 (needs truncate) and u64.
        // Generic <T: Copy + Storable> instantiated at both u8 (needs truncate) and u64.
        let bsrc: Vec<u8> = vec![9, 8, 7, 6, 5];
        let bcopy: Vec<u8> = rt::slice_tests::to_vec_generic_copy::<u8>(&bsrc);
        assert_eq!(bcopy.len() as u64, 5);
        assert_eq!(bcopy[0], 9);
        assert_eq!(bcopy[4], 5);
        let wsrc: Vec<u64> = vec![111, 222, 333];
        let wcopy: Vec<u64> = rt::slice_tests::to_vec_generic_copy::<u64>(&wsrc);
        assert_eq!(wcopy.len() as u64, 3);
        assert_eq!(wcopy[0], 111);
        assert_eq!(wcopy[2], 333);
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn to_vec_preserves_exact_heap_accounting_capacity_and_1_mib_u8_bulk_copy() {
    rt::testing::check(|| {
        // Empty slices allocate zero heap blocks and have cap 0.
        // Empty slices allocate zero heap blocks and have cap 0.
        let empty_u8: Vec<u8> = Vec::new();
        let a0 = heap_allocs();
        let out_e8: Vec<u8> = (&empty_u8).to_vec();
        assert_eq!(heap_allocs(), a0);
        assert_eq!(out_e8.len() as u64, 0);
        assert_eq!(out_e8.capacity() as u64, 0);
        let empty_u64: Vec<u64> = Vec::new();
        let a1 = heap_allocs();
        let out_e64: Vec<u64> = (&empty_u64).to_vec();
        assert_eq!(heap_allocs(), a1);
        assert_eq!(out_e64.len() as u64, 0);
        assert_eq!(out_e64.capacity() as u64, 0);
        // Odd 4097-byte buffer allocates exactly one block with cap >= len.
        // Odd 4097-byte buffer allocates exactly one block with cap >= len.
        let mut odd: Vec<u8> = Vec::with_capacity(4097);
        for i in 0u64..4097 {
            odd.push(((i * 31 + 7) & 255) as u8);
        }
        let a_odd = heap_allocs();
        let odd_copy: Vec<u8> = (&odd).to_vec();
        assert_eq!(heap_allocs(), a_odd + 1);
        assert_eq!(odd_copy.len() as u64, 4097);
        assert!(odd_copy.capacity() >= 4097);
        assert_eq!(odd_copy[0], odd[0]);
        assert_eq!(odd_copy[4096], odd[4096]);
        // 1 MiB u8 slice allocates exactly one block and copies without aliasing.
        // 1 MiB u8 slice allocates exactly one block and copies without aliasing.
        let big_n: u64 = 1_048_576;
        let mut big: Vec<u8> = vec![0x5A; big_n as usize];
        big[0] = 0x12;
        big[(big_n / 2) as usize] = 0x34;
        big[(big_n - 1) as usize] = 0x78;
        let a_big = heap_allocs();
        let mut big_copy: Vec<u8> = (&big).to_vec();
        assert_eq!(heap_allocs(), a_big + 1);
        assert_eq!(big_copy.len() as u64, big_n);
        assert!(big_copy.capacity() as u64 >= big_n);
        assert_eq!(big_copy[0], 0x12);
        assert_eq!(big_copy[1], 0x5A);
        assert_eq!(big_copy[(big_n / 2) as usize], 0x34);
        assert_eq!(big_copy[(big_n - 1) as usize], 0x78);
        big_copy[(big_n / 2) as usize] = 0xEE;
        assert_eq!(big[(big_n / 2) as usize], 0x34);
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn to_vec_deep_clones_non_copy_owning_and_affine_elements_safely_across_source_drops() {
    rt::testing::check(|| {
        // Heap-allocated strings (> 23 bytes so they own heap blocks; critical under BLOOD_RT_SCRUB=1).
        // Heap-allocated strings (> 23 bytes so they own heap blocks; critical under BLOOD_RT_SCRUB=1).
        let cloned_strs: Vec<Str> = {
            let mut src: Vec<Str> = Vec::new();
            for i in 0u64..16 {
                src.push(rt::text(&[
                    &"heap-owned-string-element-number-",
                    &i,
                    &"-with-tail",
                ]));
            }
            (&src).to_vec()
        };
        assert_eq!(cloned_strs.len() as u64, 16);
        for i in 0u64..16 {
            assert_eq!(
                &*cloned_strs[i as usize],
                &*rt::text(&[&"heap-owned-string-element-number-", &i, &"-with-tail"])
            );
        }
        // Nested Vec<u8> elements (empty + heap-owned): source drops before copy is read & mutated.
        // Nested Vec<u8> elements (empty + heap-owned): source drops before copy is read & mutated.
        let cloned_vecs: Vec<Vec<u8>> = {
            let mut src: Vec<Vec<u8>> = vec![Vec::new(), vec![1, 2, 3], vec![0xAB; 64]];
            let out: Vec<Vec<u8>> = (&src).to_vec();
            src[1][0] = 0xFF;
            src[2][63] = 0x00;
            out
        };
        assert_eq!(cloned_vecs.len() as u64, 3);
        assert_eq!(cloned_vecs[0].len() as u64, 0);
        assert_eq!(cloned_vecs[1].len() as u64, 3);
        assert_eq!(cloned_vecs[1][0], 1);
        assert_eq!(cloned_vecs[1][2], 3);
        assert_eq!(cloned_vecs[2].len() as u64, 64);
        assert_eq!(cloned_vecs[2][0], 0xAB);
        assert_eq!(cloned_vecs[2][63], 0xAB);
        // Struct owning both heap str and Vec<u8>: source drops before copy is read.
        // Struct owning both heap str and Vec<u8>: source drops before copy is read.
        let cloned_rows: Vec<ToVecOwningRow> = {
            let mut src: Vec<ToVecOwningRow> = Vec::new();
            for i in 0u64..8 {
                src.push(ToVecOwningRow {
                    tag: rt::text(&[&"owning-row-label-", &i, &"-0123456789abcdef"]),
                    bytes: vec![(i + 1) as u8; (32 + i) as usize],
                    seq: i * 10,
                });
            }
            (&src).to_vec()
        };
        assert_eq!(cloned_rows.len() as u64, 8);
        for i in 0u64..8 {
            assert_eq!(
                &*cloned_rows[i as usize].tag,
                &*rt::text(&[&"owning-row-label-", &i, &"-0123456789abcdef"])
            );
            assert_eq!(cloned_rows[i as usize].bytes.len() as u64, 32 + i);
            assert_eq!(cloned_rows[i as usize].bytes[0], (i + 1) as u8);
            assert_eq!(cloned_rows[i as usize].seq, i * 10);
        }
        // Generic <T: Clone> path for both Copy and owning instantiations.
        // Generic <T: Clone> path for both Copy and owning instantiations.
        let gen_u8_src: Vec<u8> = vec![4, 5, 6];
        let gen_u8: Vec<u8> = rt::slice_tests::to_vec_generic_clone::<u8>(&gen_u8_src);
        assert_eq!(gen_u8.len() as u64, 3);
        assert_eq!(gen_u8[0], 4);
        assert_eq!(gen_u8[2], 6);
        let gen_str_src: Vec<Str> = vec![Str::lit("heap-generic-clone-string-alpha-0123456789")];
        let gen_str: Vec<Str> = rt::slice_tests::to_vec_generic_clone::<Str>(&gen_str_src);
        assert_eq!(gen_str.len() as u64, 1);
        assert_eq!(&*gen_str[0], "heap-generic-clone-string-alpha-0123456789");
        Ok(())
    });
}

// std/slice_tests.blood
#[test]
#[cfg(test)]
fn to_vec_copies_9_level_nested_copy_structs_for_empty_and_non_empty_slices_across_vm_and_native() {
    rt::testing::check(|| {
        let empty: Vec<ToVecDeep9> = Vec::new();
        let empty_copy: Vec<ToVecDeep9> = (&empty).to_vec();
        assert_eq!(empty_copy.len() as u64, 0);
        let item0 = ToVecDeep9 {
            a: ToVecDeep8 {
                a: ToVecDeep7 {
                    a: ToVecDeep6 {
                        a: ToVecDeep5 {
                            a: ToVecDeep4 {
                                a: ToVecDeep3 {
                                    a: ToVecDeep2 {
                                        a: ToVecDeep1 {
                                            a: ToVecDeep0 { x: 42 },
                                        },
                                    },
                                },
                            },
                        },
                    },
                },
            },
        };
        let item1 = ToVecDeep9 {
            a: ToVecDeep8 {
                a: ToVecDeep7 {
                    a: ToVecDeep6 {
                        a: ToVecDeep5 {
                            a: ToVecDeep4 {
                                a: ToVecDeep3 {
                                    a: ToVecDeep2 {
                                        a: ToVecDeep1 {
                                            a: ToVecDeep0 { x: 99 },
                                        },
                                    },
                                },
                            },
                        },
                    },
                },
            },
        };
        let src: Vec<ToVecDeep9> = vec![item0, item1];
        let mut out: Vec<ToVecDeep9> = (&src).to_vec();
        assert_eq!(out.len() as u64, 2);
        assert_eq!(out[0].a.a.a.a.a.a.a.a.a.x, 42);
        assert_eq!(out[1].a.a.a.a.a.a.a.a.a.x, 99);
        out[0] = item1;
        assert_eq!(src[0].a.a.a.a.a.a.a.a.a.x, 42);
        Ok(())
    });
}
