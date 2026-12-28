use crate::threads::translated::os;
use crate::threads::translated::tests::shim::{rt, *};
use crate::threads::translated::*;

/// `k` threads, or the pool's width when it has fewer: every job of a wave this wide runs at once.
pub(crate) fn shared_pool_n(k: u64) -> u64 {
    let w = rt::tasks::width();
    if w < k { w } else { k }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SharedPoint {
    pub x: u64,
    pub y: u64,
    pub z: u64,
}

#[derive(Clone, Copy, Debug)]
#[repr(align(16))]
pub(crate) struct SharedAlign16 {
    pub a: u64,
    pub b: u64,
}

#[test]
fn shared_t_pure_vm_size_and_alignment_invariants() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<Shared<u8>>() as u64, 8);
        assert_eq!(std::mem::size_of::<Shared<u64>>() as u64, 8);
        assert_eq!(std::mem::size_of::<Shared<Mutex<u64>>>() as u64, 8);
        assert_eq!(std::mem::align_of::<Shared<u64>>() as u64, 8);
        assert_eq!(std::mem::align_of::<SharedAlign16>() as u64, 16);
        Ok(())
    });
}

#[test]
fn shared_layout_math_and_pure_vm_alignment_invariants() {
    rt::testing::check(|| {
        assert_eq!(std::mem::align_of::<u8>() as u64, 1);
        assert_eq!(std::mem::align_of::<u64>() as u64, 8);
        assert_eq!(std::mem::align_of::<SharedAlign16>() as u64, 16);
        assert_eq!(std::mem::size_of::<Shared<u64>>() as u64, 8);
        assert_eq!(std::mem::size_of::<Shared<Mutex<u64>>>() as u64, 8);
        let s_u8 = Shared::<u8>::new(200);
        assert_eq!(s_u8.with(|&b| b), 200);
        Shared::<u8>::release(s_u8);
        let s_b = Shared::<bool>::new(true);
        assert!(s_b.with(|&b| b));
        Shared::<bool>::release(s_b);
        Ok(())
    });
}

#[test]
fn shared_u64_new_clone_strong_count_with_try_unwrap_and_release_on_1_0() {
    rt::testing::check(|| {
        let s1 = Shared::<u64>::new(42);
        assert_eq!(s1.strong_count(), 1);
        assert_eq!(s1.with(|&v| v * 2), 84);
        let s2 = s1.share();
        let s3 = s2.share();
        assert!(s1.strong_count() == 3 && s2.strong_count() == 3 && s3.strong_count() == 3);
        assert_eq!(s3.with(|&v| v + 8), 50);
        let fail_res = Shared::<u64>::try_unwrap(s3);
        let stayed_err = match fail_res {
            Err(error) => {
                let c = error.strong_count();
                Shared::<u64>::release(error);
                c == 3
            }
            Ok(value) => {
                let _ = value;
                false
            }
        };
        assert!(stayed_err);
        Shared::<u64>::release(s1);
        assert_eq!(s2.strong_count(), 1);
        assert_eq!(s2.with(|&v| v), 42);
        assert_eq!(s2.strong_count(), 1);
        let ok_res = Shared::<u64>::try_unwrap(s2);
        let unwrapped = match ok_res {
            Ok(value) => value,
            Err(error) => {
                Shared::<u64>::release(error);
                assert!(false);
                0
            }
        };
        assert_eq!(unwrapped, 42);
        let solo = Shared::<u64>::new(99);
        assert_eq!(solo.strong_count(), 1);
        Shared::<u64>::release(solo);
        Ok(())
    });
}

#[test]
fn std_rt_shared_with_at_borrows_the_payload_without_a_refcount_bump() {
    rt::testing::check(|| {
        let root = Shared::<u64>::new(41);
        let raw: Boxed = shared_raw_ptr::<u64>(&root);
        let seen = shared_with_at::<u64, u64>(raw, |&x| {
            assert_eq!(root.strong_count(), 1);
            x + 1
        });
        assert_eq!(seen, 42);
        assert_eq!(root.strong_count(), 1);
        Shared::<u64>::release(root);
        Ok(())
    });
}

#[test]
fn shared_u64_shared_mutex_u64_pure_bir_vm_lifecycle_0_gap_misses() {
    rt::testing::check(|| {
        let a = Shared::<u64>::new(100);
        let b = a.share();
        assert!(a.strong_count() == 2 && b.strong_count() == 2);
        assert_eq!(b.with(|&v| v + 23), 123);
        let busy = Shared::<u64>::try_unwrap(b);
        let still_two = match busy {
            Err(error) => {
                let c = error.strong_count();
                Shared::<u64>::release(error);
                c == 2
            }
            Ok(value) => {
                let _ = value;
                false
            }
        };
        assert!(still_two && a.strong_count() == 1);
        let unwrapped = match Shared::<u64>::try_unwrap(a) {
            Ok(value) => value,
            Err(error) => {
                Shared::<u64>::release(error);
                assert!(false);
                0
            }
        };
        assert_eq!(unwrapped, 100);
        let pt = Shared::<SharedPoint>::new(SharedPoint { x: 3, y: 4, z: 5 });
        assert_eq!(pt.with(|&p| p.x * p.y + p.z), 17);
        Shared::<SharedPoint>::release(pt);
        let al = Shared::<SharedAlign16>::new(SharedAlign16 { a: 19, b: 23 });
        assert_eq!(al.with(|&x| x.a + x.b), 42);
        Shared::<SharedAlign16>::release(al);
        let sm = Shared::<Mutex<u64>>::new_mutex(30);
        let sm2 = sm.share();
        assert_eq!(sm.strong_count(), 2);
        Shared::<Mutex<u64>>::release_mutex(sm2);
        assert_eq!(sm.strong_count(), 1);
        let mval = match Shared::<Mutex<u64>>::try_unwrap_mutex(sm) {
            Ok(value) => value,
            Err(error) => {
                Shared::<Mutex<u64>>::release_mutex(error);
                assert!(false);
                0
            }
        };
        assert_eq!(mval, 30);
        Ok(())
    });
}

#[test]
fn shared_t_aggregate_struct_16_byte_aligned_payload_and_shared_mutex_vec_u64_zero_cow() {
    rt::testing::check(|| {
        let sp = Shared::<SharedPoint>::new(SharedPoint {
            x: 10,
            y: 20,
            z: 30,
        });
        let sp2 = sp.share();
        assert_eq!(sp.with(|&p| p.x + p.y + p.z), 60);
        assert_eq!(sp2.with(|&p| p.x + p.y + p.z), 60);
        Shared::<SharedPoint>::release(sp);
        let pt_res = Shared::<SharedPoint>::try_unwrap(sp2);
        let pt = match pt_res {
            Ok(value) => value,
            Err(error) => {
                Shared::<SharedPoint>::release(error);
                assert!(false);
                SharedPoint { x: 0, y: 0, z: 0 }
            }
        };
        assert!(pt.x == 10 && pt.y == 20 && pt.z == 30);
        let sa = Shared::<SharedAlign16>::new(SharedAlign16 { a: 111, b: 222 });
        assert_eq!(sa.with(|&x| x.a + x.b), 333);
        Shared::<SharedAlign16>::release(sa);
        let mut v: Vec<u64> = Vec::new();
        buf_reserve(&mut v, 32);
        v.push(7);
        let sm = Shared::<Mutex<Vec<u64>>>::new_mutex(v);
        let sm2 = sm.share();
        assert_eq!(sm.strong_count(), 2);
        let addr1 = sm.with(|m: &Mutex<Vec<u64>>| os::address(&mutex_state_addr::<Vec<u64>>(m)));
        let addr2 = sm2.with(|m: &Mutex<Vec<u64>>| os::address(&mutex_state_addr::<Vec<u64>>(m)));
        assert!(addr1 == addr2 && addr1 != 0);
        let allocs_before = heap_allocs();
        let len1 = rt::sure(Shared::with_mutex(
            &sm,
            |vec: &mut Vec<u64>| -> Result<_, std::convert::Infallible> {
                vec.push(11);
                Ok(vec.len() as u64)
            },
        ));
        let len2 = rt::sure(Shared::with_mutex(
            &sm2,
            |vec: &mut Vec<u64>| -> Result<_, std::convert::Infallible> {
                vec.push(13);
                Ok(vec.len() as u64)
            },
        ));
        let w1 = sm.with(|m: &Mutex<Vec<u64>>| {
            rt::sure(m.with(
                |vec: &mut Vec<u64>| -> Result<_, std::convert::Infallible> {
                    Ok(vec.len() as u64)
                },
            ))
        });
        let w2 = sm2.with(|m: &Mutex<Vec<u64>>| {
            rt::sure(m.with(
                |vec: &mut Vec<u64>| -> Result<_, std::convert::Infallible> {
                    Ok(vec[0] + vec[1] + vec[2])
                },
            ))
        });
        let allocs_after = heap_allocs();
        assert!(
            len1 == 2u64 && len2 == 3u64 && w1 == 3 && w2 == 31 && allocs_after == allocs_before
        );
        let busy_res = Shared::<Mutex<Vec<u64>>>::try_unwrap_mutex(sm2);
        let stayed_busy = match busy_res {
            Err(error) => {
                let c = error.strong_count();
                Shared::<Mutex<Vec<u64>>>::release_mutex(error);
                c == 2
            }
            Ok(value) => {
                let _ = value;
                false
            }
        };
        assert!(stayed_busy);
        assert_eq!(sm.strong_count(), 1);
        let m_res = Shared::<Mutex<Vec<u64>>>::try_unwrap_mutex(sm);
        let out_v: Vec<u64> = match m_res {
            Ok(value) => value,
            Err(error) => {
                Shared::<Mutex<Vec<u64>>>::release_mutex(error);
                assert!(false);
                Vec::new()
            }
        };
        assert!(out_v.len() == 3 && out_v[0] == 7 && out_v[1] == 11 && out_v[2] == 13);
        let mut dv: Vec<u64> = Vec::new();
        dv.push(1);
        dv.push(2);
        let sd = Shared::<Mutex<Vec<u64>>>::new_mutex(dv);
        Shared::<Mutex<Vec<u64>>>::release_mutex(sd);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SharedStressJob {
    pub raw: Boxed,
    pub ready_a: u64,
    pub need: u32,
    pub iters: u64,
}

pub(crate) fn shared_u64_worker(job: SharedStressJob) -> u64 {
    let _ = t::word::<u32>(job.ready_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    loop {
        if t::word::<u32>(job.ready_a).load(rt::sync::Ordering::Acquire) >= job.need {
            break;
        }
        continue;
    }
    let mut acc: u64 = 0;
    for _i in 0u64..job.iters {
        let c = shared_clone_at::<u64>(job.raw);
        let v = c.with(|&x| x);
        acc = acc + v;
        Shared::<u64>::release(c);
    }
    acc
}

#[test]
fn shared_u64_8_thread_native_stress_10_000x_clone_read_release_each() {
    rt::testing::check(|| {
        let root = Shared::<u64>::new(7);
        let ready = Atomic::<u32>::new(0);
        let n = shared_pool_n(8);
        let iters: u64 = 10000;
        let job = SharedStressJob {
            raw: shared_raw_ptr::<u64>(&root),
            ready_a: os::address(&ready),
            need: n as u32,
            iters,
        };
        let jobs: Vec<SharedStressJob> = vec![job; n as usize];
        let outs: Vec<u64> = rt::tasks::par_map(&jobs, |&x| shared_u64_worker(x));
        assert_eq!(outs.len() as u64, n);
        for &sum in outs.iter() {
            assert_eq!(sum, iters * 7);
        }
        assert_eq!(root.strong_count(), 1);
        assert_eq!(Atomic::into_inner(ready), n as u32);
        let unwrap_res = Shared::<u64>::try_unwrap(root);
        let val = match unwrap_res {
            Ok(value) => value,
            Err(error) => {
                Shared::<u64>::release(error);
                assert!(false);
                0
            }
        };
        assert_eq!(val, 7);
        Ok(())
    });
}

pub(crate) fn shared_mutex_worker(job: SharedStressJob) -> u64 {
    let _ = t::word::<u32>(job.ready_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    loop {
        if t::word::<u32>(job.ready_a).load(rt::sync::Ordering::Acquire) >= job.need {
            break;
        }
        continue;
    }
    for _i in 0u64..job.iters {
        let c = shared_mutex_clone_at::<u64>(job.raw);
        let _ = rt::sure(Shared::with_mutex(
            &c,
            |v| -> Result<_, std::convert::Infallible> {
                *v = *v + 1;
                Ok(*v)
            },
        ));
        Shared::<Mutex<u64>>::release_mutex(c);
    }
    job.iters
}

#[test]
fn shared_mutex_u64_8_thread_native_stress_10_000x_clone_lock_inc_release_each_0_lost_increments() {
    rt::testing::check(|| {
        let root = Shared::<Mutex<u64>>::new_mutex(0);
        let ready = Atomic::<u32>::new(0);
        let n = shared_pool_n(8);
        let iters: u64 = 10000;
        let job = SharedStressJob {
            raw: shared_mutex_raw_ptr::<u64>(&root),
            ready_a: os::address(&ready),
            need: n as u32,
            iters,
        };
        let jobs: Vec<SharedStressJob> = vec![job; n as usize];
        let outs: Vec<u64> = rt::tasks::par_map(&jobs, |&x| shared_mutex_worker(x));
        assert_eq!(outs.len() as u64, n);
        assert_eq!(root.strong_count(), 1);
        assert_eq!(Atomic::into_inner(ready), n as u32);
        let unwrap_res = Shared::<Mutex<u64>>::try_unwrap_mutex(root);
        let final_count = match unwrap_res {
            Ok(value) => value,
            Err(error) => {
                Shared::<Mutex<u64>>::release_mutex(error);
                assert!(false);
                0
            }
        };
        assert_eq!(final_count, n * iters);
        Ok(())
    });
}

// Let the workers drop both handles before joining: retaining a root on the parent
// would order the last release after both workers and hide the race from TSan.
#[test]
fn shared_last_release_sees_both_workers_writes_before_dropping_the_mutex() {
    rt::testing::check(|| {
        for _ in 0..64u64 {
            let first = Shared::<Mutex<u64>>::new_mutex(0);
            let mut pair: Vec<Shared<Mutex<u64>>> = Vec::new();
            pair.push(first.share());
            pair.push(first);
            let handles = Mutex::<Vec<Shared<Mutex<u64>>>>::new(pair);
            let total = Atomic::<u64>::new(0);
            rt::tasks::for_n_unordered(2, 2, |_| {
                let mine = rt::sure(handles.with(
                    |h: &mut Vec<Shared<Mutex<u64>>>| -> Result<_, std::convert::Infallible> {
                        Ok(rt::vec_::try_remove(h, 0))
                    },
                ));
                if let Some(s) = mine {
                    rt::sure(s.with_mutex(|n| -> Result<_, std::convert::Infallible> {
                        *n += 1;
                        Ok(())
                    }));
                    Shared::release_mutex_with(s, |n| {
                        let _ = total.fetch_add(n, rt::sync::Ordering::Relaxed);
                    });
                }
            });
            Mutex::into_inner(handles)
                .into_iter()
                .for_each(|s| Shared::release_mutex(s));
            assert_eq!(Atomic::into_inner(total), 2);
        }
        Ok(())
    });
}

#[test]
fn shared_with_borrows_shared_mutex_t_via_view_without_zeroing_or_dropping_pure_bir_vm() {
    rt::testing::check(|| {
        let sp = Shared::<SharedPoint>::new(SharedPoint {
            x: 11,
            y: 22,
            z: 33,
        });
        let sp2 = sp.share();
        assert_eq!(sp.with(|&p| p.x + p.y + p.z), 66);
        assert_eq!(sp2.with(|&p| p.x * 100 + p.y * 10 + p.z), 1353);
        assert_eq!(sp.with(|&p| p.z - p.x), 22);
        Shared::<SharedPoint>::release(sp2);
        let unwrapped_pt = match Shared::<SharedPoint>::try_unwrap(sp) {
            Ok(value) => value,
            Err(error) => {
                Shared::<SharedPoint>::release(error);
                assert!(false);
                SharedPoint { x: 0, y: 0, z: 0 }
            }
        };
        assert!(unwrapped_pt.x == 11 && unwrapped_pt.y == 22 && unwrapped_pt.z == 33);
        let mut v: Vec<u64> = Vec::new();
        v.push(10);
        let sm = Shared::<Mutex<Vec<u64>>>::new_mutex(v);
        let len1 = sm.with(|m: &Mutex<Vec<u64>>| {
            rt::sure(
                m.with(|xs: &mut Vec<u64>| -> Result<_, std::convert::Infallible> {
                    xs.push(20);
                    Ok(xs.len() as u64)
                }),
            )
        });
        let sum2 = sm.with(|m: &Mutex<Vec<u64>>| {
            rt::sure(
                m.with(|xs: &mut Vec<u64>| -> Result<_, std::convert::Infallible> {
                    xs.push(30);
                    Ok(xs[0] + xs[1] + xs[2])
                }),
            )
        });
        assert!(len1 == 2 && sum2 == 60);
        let out: Vec<u64> = match Shared::<Mutex<Vec<u64>>>::try_unwrap_mutex(sm) {
            Ok(value) => value,
            Err(error) => {
                Shared::<Mutex<Vec<u64>>>::release_mutex(error);
                assert!(false);
                Vec::new()
            }
        };
        assert!(out.len() == 3 && out[0] == 10 && out[1] == 20 && out[2] == 30);
        Ok(())
    });
}

#[test]
fn shared_mutex_u64_with_mutex_and_multi_offset_rtalloc_slots_run_pure_in_bir_vm() {
    rt::testing::check(|| {
        let raw = t::cell(32, 8);
        assert!(raw != 0);
        t::word::<u64>(raw).store(11, rt::sync::Ordering::Relaxed);
        t::word::<u32>(raw + 8).store(22, rt::sync::Ordering::Relaxed);
        t::word::<u32>(raw + 12).store(33, rt::sync::Ordering::Relaxed);
        t::put::<u64>(raw + 16, 44);
        assert_eq!(t::word::<u64>(raw).load(rt::sync::Ordering::Relaxed), 11);
        assert_eq!(
            t::word::<u32>(raw + 8).load(rt::sync::Ordering::Relaxed),
            22
        );
        assert_eq!(
            t::word::<u32>(raw + 12).load(rt::sync::Ordering::Relaxed),
            33
        );
        assert_eq!(t::moved_out::<u64>(raw + 16), 44);
        t::free(raw, 8);
        let sm = Shared::<Mutex<u64>>::new_mutex(30);
        let sm2 = sm.share();
        let (sa, oa, va) = sm.with(|m: &Mutex<u64>| {
            (
                os::address(&mutex_state_addr::<u64>(m)),
                os::address(&mutex_owner_addr::<u64>(m)),
                mutex_value_addr::<u64>(m).addr(),
            )
        });
        assert!(sa != 0 && oa != 0 && va != 0 && sa != oa && sa != va && oa != va);
        let r1 = rt::sure(Shared::with_mutex(
            &sm,
            |v| -> Result<_, std::convert::Infallible> {
                *v = *v + 12;
                Ok(*v)
            },
        ));
        let r2 = rt::sure(Shared::with_mutex(
            &sm2,
            |v| -> Result<_, std::convert::Infallible> {
                *v = *v + 8;
                Ok(*v)
            },
        ));
        assert!(r1 == 42 && r2 == 50);
        Shared::<Mutex<u64>>::release_mutex(sm2);
        let final_v = match Shared::<Mutex<u64>>::try_unwrap_mutex(sm) {
            Ok(value) => value,
            Err(error) => {
                Shared::<Mutex<u64>>::release_mutex(error);
                assert!(false);
                0
            }
        };
        assert_eq!(final_v, 50);
        Ok(())
    });
}

#[test]
fn shared_mutex_map_str_vec_u8_with_mutex_a_closure_inserts_and_reads_map_entries_in_place() {
    rt::testing::check(|| {
        let sm = Shared::<Mutex<Map<Str, Vec<u8>>>>::new_mutex(rt::Map::<Str, Vec<u8>>::new());
        let n = rt::sure(Shared::with_mutex(
            &sm,
            |m: &mut Map<Str, Vec<u8>>| -> Result<_, std::convert::Infallible> {
                let mut v: Vec<u8> = Vec::new();
                v.push(7);
                m.insert(Str::lit("a"), v);
                Ok(m.len())
            },
        ));
        let seven = rt::sure(Shared::with_mutex(
            &sm,
            |m: &mut Map<Str, Vec<u8>>| -> Result<_, std::convert::Infallible> {
                match m.get_view(&Str::lit("a")) {
                    Some(value) => Ok(value.len() == 1 && value[0] == 7),
                    None => Ok(false),
                }
            },
        ));
        assert!(n == 1u64 && seven);
        let back = match Shared::<Mutex<Map<Str, Vec<u8>>>>::try_unwrap_mutex(sm) {
            Ok(value) => value,
            Err(error) => {
                Shared::<Mutex<Map<Str, Vec<u8>>>>::release_mutex(error);
                assert!(false);
                rt::Map::<Str, Vec<u8>>::new()
            }
        };
        assert!(back.len() == 1 && back.contains(&Str::lit("a")));
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
#[repr(align(32))]
pub(crate) struct SharedAlign32 {
    pub value: u64,
}

#[test]
fn shared_aligns_32_byte_values_through_share_unwrap_and_release() {
    rt::testing::check(|| {
        assert_eq!(std::mem::align_of::<SharedAlign32>() as u64, 32);
        let s = Shared::<SharedAlign32>::new(SharedAlign32 { value: 42 });
        assert_eq!((s.ptr.addr() + shared_off_for(32)) % 32, 0);
        let other = s.share();
        assert_eq!(other.with(|&v| v.value), 42);
        Shared::<SharedAlign32>::release(s);
        match Shared::<SharedAlign32>::try_unwrap(other) {
            Ok(value) => {
                assert_eq!(value.value, 42);
            }
            Err(error) => {
                Shared::<SharedAlign32>::release(error);
                assert!(false);
            }
        }
        let m = Shared::<Mutex<SharedAlign32>>::new_mutex(SharedAlign32 { value: 7 });
        assert_eq!(
            (m.ptr.addr() + shared_off_for(std::mem::align_of::<Mutex<SharedAlign32>>() as u64))
                % 32,
            0
        );
        match Shared::<Mutex<SharedAlign32>>::try_unwrap_mutex(m) {
            Ok(value) => {
                assert_eq!(value.value, 7);
                Ok(())
            }
            Err(error) => {
                Shared::<Mutex<SharedAlign32>>::release_mutex(error);
                assert!(false);
                Ok(())
            }
        }
    });
}

#[derive(Clone, Copy, Debug)]
#[repr(align(64))]
pub(crate) struct SharedAlign64 {
    pub value: u64,
}

#[test]
fn shared_aligns_64_byte_values_through_share_unwrap_and_release() {
    rt::testing::check(|| {
        assert_eq!(std::mem::align_of::<SharedAlign64>() as u64, 64);
        let s = Shared::<SharedAlign64>::new(SharedAlign64 { value: 42 });
        assert_eq!((s.ptr.addr() + shared_off_for(64)) % 64, 0);
        let other = s.share();
        assert_eq!(other.with(|&v| v.value), 42);
        Shared::<SharedAlign64>::release(s);
        match Shared::<SharedAlign64>::try_unwrap(other) {
            Ok(value) => {
                assert_eq!(value.value, 42);
            }
            Err(error) => {
                Shared::<SharedAlign64>::release(error);
                assert!(false);
            }
        }
        let m = Shared::<Mutex<SharedAlign64>>::new_mutex(SharedAlign64 { value: 7 });
        assert_eq!(
            (m.ptr.addr() + shared_off_for(std::mem::align_of::<Mutex<SharedAlign64>>() as u64))
                % 64,
            0
        );
        match Shared::<Mutex<SharedAlign64>>::try_unwrap_mutex(m) {
            Ok(value) => {
                assert_eq!(value.value, 7);
                Ok(())
            }
            Err(error) => {
                Shared::<Mutex<SharedAlign64>>::release_mutex(error);
                assert!(false);
                Ok(())
            }
        }
    });
}

#[derive(Clone, Copy, Debug)]
#[repr(align(128))]
pub(crate) struct SharedAlign128 {
    pub value: u64,
}

#[test]
fn shared_aligns_128_byte_values_through_share_unwrap_and_release() {
    rt::testing::check(|| {
        assert_eq!(std::mem::align_of::<SharedAlign128>() as u64, 128);
        let s = Shared::<SharedAlign128>::new(SharedAlign128 { value: 42 });
        assert_eq!((s.ptr.addr() + shared_off_for(128)) % 128, 0);
        let other = s.share();
        assert_eq!(other.with(|&v| v.value), 42);
        Shared::<SharedAlign128>::release(s);
        match Shared::<SharedAlign128>::try_unwrap(other) {
            Ok(value) => {
                assert_eq!(value.value, 42);
            }
            Err(error) => {
                Shared::<SharedAlign128>::release(error);
                assert!(false);
            }
        }
        let m = Shared::<Mutex<SharedAlign128>>::new_mutex(SharedAlign128 { value: 7 });
        assert_eq!(
            (m.ptr.addr() + shared_off_for(std::mem::align_of::<Mutex<SharedAlign128>>() as u64))
                % 128,
            0
        );
        match Shared::<Mutex<SharedAlign128>>::try_unwrap_mutex(m) {
            Ok(value) => {
                assert_eq!(value.value, 7);
                Ok(())
            }
            Err(error) => {
                Shared::<Mutex<SharedAlign128>>::release_mutex(error);
                assert!(false);
                Ok(())
            }
        }
    });
}

pub(crate) fn shared_zero_budget_u64() {
    let _budget = AllocBudget::new(0);
    let s = Shared::<u64>::new(1);
    Shared::<u64>::release(s);
}

pub(crate) fn shared_zero_budget_wide() {
    let _budget = AllocBudget::new(0);
    let s = Shared::<SharedAlign64>::new(SharedAlign64 { value: 1 });
    Shared::<SharedAlign64>::release(s);
}

pub(crate) fn shared_zero_budget_mutex() {
    let _budget = AllocBudget::new(0);
    let s = Shared::<Mutex<u64>>::new_mutex(1);
    Shared::<Mutex<u64>>::release_mutex(s);
}

pub(crate) fn hot_zero_budget_box() {
    let _budget = AllocBudget::new(0);
    let h: u64 = rt::hot::box_new::<u64>(1);
    rt::hot::box_drop::<u64>(h);
}

pub(crate) fn shared_one_budget_u64() -> u64 {
    let _budget = AllocBudget::new(1);
    let s = Shared::<u64>::new(77);
    let c = s.share();
    let v: u64 = c.with(|&x| x);
    Shared::<u64>::release(c);
    Shared::<u64>::release(s);
    v
}

pub(crate) fn shared_alloc_in_worker(x: u64) -> u64 {
    let s = Shared::<u64>::new(x);
    let v: u64 = s.with(|&n| n + 1);
    Shared::<u64>::release(s);
    v
}

#[test]
fn shared_new_charges_std_perf_heap_allocs_once_and_shared_share_charges_zero() {
    rt::testing::check(|| {
        let a0: u64 = heap_allocs();
        let b0: u64 = rt::perf::heap_bytes();
        let s = Shared::<u64>::new(42);
        assert_eq!(heap_allocs(), a0 + 1);
        assert!(rt::perf::heap_bytes() >= b0 + 16);
        let c = s.share();
        assert_eq!(heap_allocs(), a0 + 1);
        Shared::<u64>::release(c);
        Shared::<u64>::release(s);
        let a1: u64 = heap_allocs();
        let m = Shared::<Mutex<u64>>::new_mutex(9);
        assert_eq!(heap_allocs(), a1 + 1);
        Shared::<Mutex<u64>>::release_mutex(m);
        assert_eq!(shared_one_budget_u64(), 77);
        Ok(())
    });
}

#[test]
fn shared_new_remains_worker_safe_under_par_map_after_heap_charging() {
    rt::testing::check(|| {
        let inputs: Vec<u64> = vec![10, 20, 30, 40];
        let outs: Vec<u64> = rt::tasks::par_map(&inputs, |&x| shared_alloc_in_worker(x));
        assert!(outs.len() == 4 && outs[0] == 11 && outs[3] == 41);
        Ok(())
    });
}

/// `run` must die through a runtime trap (exit 101), whatever it names.
pub(crate) fn expect_requires_trap(run: impl FnOnce()) {
    rt::test::expect_exit(101, run);
}

#[test]
fn shared_new_shared_new_mutex_wide_shared_and_std_hot_box_new_trap_under_budget_max_heap_allocs_0()
{
    rt::testing::check(|| {
        let a0: u64 = heap_allocs();
        let b0: u64 = rt::perf::heap_bytes();
        let w = Shared::<SharedAlign64>::new(SharedAlign64 { value: 5 });
        assert_eq!(heap_allocs(), a0 + 1);
        assert_eq!(rt::perf::heap_bytes(), b0 + (128 + 64 + 8));
        Shared::<SharedAlign64>::release(w);
        let a1: u64 = heap_allocs();
        let b1: u64 = rt::perf::heap_bytes();
        let h: u64 = rt::hot::box_new::<u64>(99);
        assert_eq!(heap_allocs(), a1 + 1);
        assert_eq!(rt::perf::heap_bytes(), b1 + (40 + 32 + 8));
        rt::hot::box_drop::<u64>(h);
        {
            rt::testing::expect_trap_msg("heap_budget_exceeded", || {
                shared_zero_budget_u64();
            });
            rt::testing::expect_trap_msg("heap_budget_exceeded", || {
                shared_zero_budget_wide();
            });
            rt::testing::expect_trap_msg("heap_budget_exceeded", || {
                shared_zero_budget_mutex();
            });
            rt::testing::expect_trap_msg("heap_budget_exceeded", || {
                hot_zero_budget_box();
            });
            Ok(())
        }
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SharedFailA {
    pub code: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SharedFailB {
    pub tag: u8,
}

pub trait SharedLayerSvc: Send + Sync {
    fn append_or_fail(
        &self,
        byte: u8,
        mode: u8,
    ) -> Result<u64, rt::OneOf2<SharedFailA, SharedFailB>> {
        rt::service::undefined("SharedLayerSvc.append_or_fail")
    }
    fn try_len(&self) -> Option<u64> {
        rt::service::undefined("SharedLayerSvc.try_len")
    }
}
pub static SHARED_LAYER_SVC: rt::service::Service<dyn SharedLayerSvc> = rt::service::Service::new();
pub mod shared_layer_svc {
    use super::*;
    pub fn append_or_fail(byte: u8, mode: u8) -> Result<u64, rt::OneOf2<SharedFailA, SharedFailB>> {
        match SHARED_LAYER_SVC.active() {
            Some(layer) => layer.append_or_fail(byte, mode),
            None => SHARED_LAYER_SVC
                .required("SharedLayerSvc")
                .append_or_fail(byte, mode),
        }
    }
    pub fn try_len() -> Option<u64> {
        match SHARED_LAYER_SVC.active() {
            Some(layer) => layer.try_len(),
            None => SHARED_LAYER_SVC.required("SharedLayerSvc").try_len(),
        }
    }
}

pub struct SharedLayerMem {
    box_: Shared<Mutex<Bytes>>,
}
impl SharedLayerMem {
    pub fn provide() -> rt::service::Provided {
        let box_ = Shared::<Mutex<Bytes>>::new_mutex(Bytes::new());
        let layer = std::sync::Arc::new(Self { box_ });
        SHARED_LAYER_SVC.provide(layer)
    }
}
impl SharedLayerSvc for SharedLayerMem {
    fn append_or_fail(
        &self,
        byte: u8,
        mode: u8,
    ) -> Result<u64, rt::OneOf2<SharedFailA, SharedFailB>> {
        Ok(Shared::<Mutex<Bytes>>::with_mutex(
            &self.box_,
            |b: &mut Bytes| -> Result<_, rt::OneOf2<SharedFailA, SharedFailB>> {
                rt::push_byte(b, byte);
                if mode == 1 {
                    return Err(rt::OneOf2::A(SharedFailA {
                        code: b.len() as u64,
                    }));
                }
                if mode == 2 {
                    return Err(rt::OneOf2::B(SharedFailB { tag: byte }));
                }
                Ok(b.len() as u64)
            },
        )?)
    }
    fn try_len(&self) -> Option<u64> {
        rt::sure(Shared::try_with_mutex(
            &self.box_,
            |b: &mut Bytes| -> Result<_, std::convert::Infallible> { Ok(b.len() as u64) },
        ))
    }
}

#[test]
fn shared_with_mutex_and_try_with_mutex_propagate_fails_directly_inside_stateful_layers_and_preserve_heap_bytes()
 {
    rt::testing::check(|| {
        {
            let _layer_8 = SharedLayerMem::provide();

            assert_eq!(shared_layer_svc::append_or_fail(0x11, 0)?, 1);
            let e1: u64 = match shared_layer_svc::append_or_fail(0x22, 1) {
                Ok(v) => v,
                Err(rt::OneOf2::A(SharedFailA { code })) => code,
                Err(rt::OneOf2::B(SharedFailB { .. })) => 0,
            };
            assert_eq!(e1, 2);
            let e2: u8 = match 'try_7: {
                let _ = match shared_layer_svc::append_or_fail(0x33, 2) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::A(SharedFailA { .. })) => 0,
                Err(rt::OneOf2::B(SharedFailB { tag })) => tag,
            };
            assert_eq!(e2, 0x33);
            assert!(shared_layer_svc::try_len() == Some(3));
            assert_eq!(shared_layer_svc::append_or_fail(0x44, 0)?, 4);
        }
        // try_with_mutex returns None when already held and forwards failure when free
        let sm: Shared<Mutex<Vec<u64>>> = Shared::<Mutex<Vec<u64>>>::new_mutex(vec![10]);
        let busy: bool = rt::sure(Shared::with_mutex(
            &sm,
            |xs: &mut Vec<u64>| -> Result<_, std::convert::Infallible> {
                let _ = xs.len() as u64;
                let r: Option<u64> = match Shared::<Mutex<Vec<u64>>>::try_with_mutex(
                    &sm,
                    |_inner: &mut Vec<u64>| -> Result<_, SharedFailA> {
                        Err(SharedFailA { code: 99 })
                    },
                ) {
                    Ok(v) => v,
                    Err(SharedFailA { .. }) => Some(1),
                };
                Ok(matches!(r, None))
            },
        ));
        assert!(busy);
        let tf: u64 = match 'try_9: {
            Ok(
                match match Shared::<Mutex<Vec<u64>>>::try_with_mutex(
                    &sm,
                    |xs: &mut Vec<u64>| -> Result<_, SharedFailA> {
                        xs.push(20);
                        Err(SharedFailA {
                            code: xs.len() as u64,
                        })
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                } {
                    Some(value) => value,
                    None => 0,
                },
            )
        } {
            Ok(v) => v,
            Err(SharedFailA { code }) => code,
        };
        assert_eq!(tf, 2);
        let out: Vec<u64> = match Shared::<Mutex<Vec<u64>>>::try_unwrap_mutex(sm) {
            Ok(value) => value,
            Err(error) => {
                Shared::<Mutex<Vec<u64>>>::release_mutex(error);
                assert!(false);
                Vec::new()
            }
        };
        assert!(out.len() == 2 && out[0] == 10 && out[1] == 20);
        Ok(())
    });
}

#[test]
fn shared_shared_mutex_and_wide_aligned_shared_release_mutex_clean_up_without_leaks() {
    rt::testing::check(|| {
        let su = Shared::<()>::new(());
        let su2 = su.share();
        assert_eq!(su.strong_count(), 2);
        assert_eq!(su2.with(|&_u| 7), 7);
        Shared::<()>::release(su);
        match Shared::<()>::try_unwrap(su2) {
            Ok(..) => {}
            Err(error) => {
                Shared::<()>::release(error);
                assert!(false);
            }
        }
        let smu = Shared::<Mutex<()>>::new_mutex(());
        assert!(
            rt::sure(Shared::with_mutex(
                &smu,
                |_u| -> Result<_, std::convert::Infallible> { Ok(9) }
            )) == 9u64
        );
        Shared::<Mutex<()>>::release_mutex(smu);
        let m32 = Shared::<Mutex<SharedAlign32>>::new_mutex(SharedAlign32 { value: 32 });
        let m64 = Shared::<Mutex<SharedAlign64>>::new_mutex(SharedAlign64 { value: 64 });
        let m128 = Shared::<Mutex<SharedAlign128>>::new_mutex(SharedAlign128 { value: 128 });
        assert!(
            rt::sure(Shared::with_mutex(
                &m32,
                |x| -> Result<_, std::convert::Infallible> { Ok(x.value) }
            )) == 32u64
        );
        assert!(
            rt::sure(Shared::with_mutex(
                &m64,
                |x| -> Result<_, std::convert::Infallible> { Ok(x.value) }
            )) == 64u64
        );
        assert!(
            rt::sure(Shared::with_mutex(
                &m128,
                |x| -> Result<_, std::convert::Infallible> { Ok(x.value) }
            )) == 128u64
        );
        Shared::<Mutex<SharedAlign32>>::release_mutex(m32);
        Shared::<Mutex<SharedAlign64>>::release_mutex(m64);
        Shared::<Mutex<SharedAlign128>>::release_mutex(m128);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DropRaceJob {
    pub id: u64,
    pub raw: Boxed,
    pub ready_a: u64,
    pub need: u32,
    pub pat: u8,
    pub len: u64,
}

pub(crate) fn shared_drop_race_worker(job: DropRaceJob) -> u64 {
    let handle = Shared::of(job.raw);
    let _ = t::word::<u32>(job.ready_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    loop {
        if t::word::<u32>(job.ready_a).load(rt::sync::Ordering::Acquire) >= job.need {
            break;
        }
        continue;
    }
    let ok = handle.with(|xs: &Vec<u8>| {
        xs.len() as u64 == job.len
            && xs[0] == job.pat
            && xs[(job.len - 1) as usize] == (job.pat ^ 0x5A)
    });
    if !ok {
        Shared::<Vec<u8>>::release(handle);
        return 99;
    }
    if (job.id & 1) == 0 {
        match Shared::<Vec<u8>>::try_unwrap(handle) {
            Ok(value) => {
                if value.len() as u64 == job.len && value[0] == job.pat {
                    1
                } else {
                    99
                }
            }
            Err(error) => {
                Shared::<Vec<u8>>::release(error);
                0
            }
        }
    } else {
        Shared::<Vec<u8>>::release(handle);
        0
    }
}

#[test]
fn shared_vec_u8_8_thread_last_drop_and_try_unwrap_race_frees_heap_payload_once_with_zero_uaf_under_poison()
 {
    rt::testing::check(|| {
        let n = shared_pool_n(8);
        if n < 2 {
            return Ok(());
        }
        for trial in 0u64..48 {
            let len: u64 = 128 + (trial % 7) * 64;
            let pat: u8 = ((trial * 13 + 7) & 255) as u8;
            let mut v: Vec<u8> = vec![pat; len as usize];
            v[(len - 1) as usize] = pat ^ 0x5A;
            let root = Shared::<Vec<u8>>::new(v);
            let raw: Boxed = shared_ptr_of::<Vec<u8>>(&root);
            // Pre-mint n exact references (root counts as 1, add n - 1), then hand ownership to workers.
            for _k in 1u64..n {
                let _ = shared_inc(raw);
            }
            let _ = root.ptr;
            let ready = Atomic::<u32>::new(0);
            let jobs: Vec<DropRaceJob> = (0u64..n)
                .map(|i| DropRaceJob {
                    id: i,
                    raw,
                    ready_a: os::address(&ready),
                    need: n as u32,
                    pat,
                    len,
                })
                .collect::<Vec<_>>();
            let outs: Vec<u64> = rt::tasks::par_map(&jobs, |&x| shared_drop_race_worker(x));
            let mut unwraps: u64 = 0;
            for &o in outs.iter() {
                assert!(o != 99);
                unwraps = unwraps + o;
            }
            assert!(unwraps <= 1);
            assert_eq!(Atomic::into_inner(ready), n as u32);
        }
        Ok(())
    });
}

pub(crate) fn shared_mutex_fail_worker(job: SharedStressJob) -> u64 {
    let _ = t::word::<u32>(job.ready_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    loop {
        if t::word::<u32>(job.ready_a).load(rt::sync::Ordering::Acquire) >= job.need {
            break;
        }
        continue;
    }
    let mut errs: u64 = 0;
    for i in 0u64..job.iters {
        let c = shared_mutex_clone_at::<u64>(job.raw);
        let failed: bool = match 'try_16: {
            let _ = match Shared::<Mutex<u64>>::with_mutex(&c, |v| -> Result<_, SharedFailA> {
                *v = *v + 1;
                if (i & 1) == 0 {
                    return Err(SharedFailA { code: *v });
                }
                Ok(*v)
            }) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(SharedFailA { .. }) => true,
        };
        if failed {
            errs = errs + 1;
        }
        Shared::<Mutex<u64>>::release_mutex(c);
    }
    errs
}

#[test]
fn shared_mutex_u64_with_mutex_8_thread_native_stress_mixing_failing_and_succeeding_callbacks_loses_zero_updates()
 {
    rt::testing::check(|| {
        let root = Shared::<Mutex<u64>>::new_mutex(0);
        let ready = Atomic::<u32>::new(0);
        let n = shared_pool_n(8);
        let iters: u64 = 2000;
        let job = SharedStressJob {
            raw: shared_mutex_raw_ptr::<u64>(&root),
            ready_a: os::address(&ready),
            need: n as u32,
            iters,
        };
        let jobs: Vec<SharedStressJob> = vec![job; n as usize];
        let outs: Vec<u64> = rt::tasks::par_map(&jobs, |&x| shared_mutex_fail_worker(x));
        for &e in outs.iter() {
            assert_eq!(e, iters / 2);
        }
        assert_eq!(root.strong_count(), 1);
        let final_v = match Shared::<Mutex<u64>>::try_unwrap_mutex(root) {
            Ok(value) => value,
            Err(error) => {
                Shared::<Mutex<u64>>::release_mutex(error);
                assert!(false);
                0
            }
        };
        assert_eq!(final_v, n * iters);
        assert_eq!(Atomic::into_inner(ready), n as u32);
        Ok(())
    });
}

pub(crate) fn shared_overflow_trap_body() {
    let s = Shared::<u64>::new(1);
    s.ptr
        .count()
        .store(SHARED_MAX_COUNT, rt::sync::Ordering::Relaxed);
    let dup = s.share();
    Shared::<u64>::release(dup);
    Shared::<u64>::release(s);
}

pub(crate) fn shared_underflow_trap_body() {
    let s = Shared::<u64>::new(1);
    s.ptr.count().store(0, rt::sync::Ordering::Relaxed);
    Shared::<u64>::release(s);
}

pub(crate) fn shared_inc_zero_trap_body() {
    let s = Shared::<u64>::new(1);
    s.ptr.count().store(0, rt::sync::Ordering::Relaxed);
    let dup = s.share();
    Shared::<u64>::release(dup);
    Shared::<u64>::release(s);
}

#[test]
fn shared_traps_deterministically_on_refcount_overflow_shared_max_count_and_zero_underflow_resurrection()
 {
    rt::testing::check(|| {
        rt::testing::expect_trap(shared_overflow_trap_body);
        rt::testing::expect_trap(shared_underflow_trap_body);
        rt::testing::expect_trap(shared_inc_zero_trap_body);
        Ok(())
    });
}

pub(crate) fn fiber_try_unwrap_shared(raw: Boxed) -> u64 {
    let h = Shared::of(raw);
    rt::tasks::fiber_yield();
    let seen = h.with(|&x| x);
    rt::tasks::fiber_yield();
    match Shared::<u64>::try_unwrap(h) {
        Ok(value) => {
            if value == seen {
                1
            } else {
                99
            }
        }
        Err(error) => {
            Shared::<u64>::release(error);
            0
        }
    }
}

#[test]
fn shared_u64_concurrent_try_unwrap_and_release_across_deterministic_vm_fibers_succeeds_at_most_once()
 {
    fn run(seed: u64) -> TestResult {
        let probe = rt::tasks::fiber_spawn(|| {});
        rt::tasks::fiber_join(probe);
        if probe == 0 {
            return Ok(());
        }
        rt::tasks::fiber_seed(seed);
        {
            let _layer_19 = rt::tasks::deterministic();

            let root = Shared::<u64>::new(12345);
            let raw: Boxed = shared_ptr_of::<u64>(&root);
            let _ = shared_inc(raw);
            let _ = shared_inc(raw);
            let _ = shared_inc(raw);
            let _ = root.ptr;
            let wins = rt::tasks::scope(|scope_18__| {
                let a = scope_18__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(fiber_try_unwrap_shared(raw))
                });
                let b = scope_18__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(fiber_try_unwrap_shared(raw))
                });
                let c = scope_18__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(fiber_try_unwrap_shared(raw))
                });
                let d = scope_18__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(fiber_try_unwrap_shared(raw))
                });
                let mut w: u64 = 0;
                w += match a.join() {
                    Ok(value) => value,
                    Err(..) => 0,
                };
                w += match b.join() {
                    Ok(value) => value,
                    Err(..) => 0,
                };
                w += match c.join() {
                    Ok(value) => value,
                    Err(..) => 0,
                };
                w += match d.join() {
                    Ok(value) => value,
                    Err(..) => 0,
                };
                w
            });
            assert_eq!(wins, 1);
            Ok(())
        }
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MutexDropRaceJob {
    pub id: u64,
    pub raw: Boxed,
    pub ready_a: u64,
    pub need: u32,
    pub pat: u8,
}

pub(crate) fn mutex_check_and_push(m: &Mutex<Vec<u8>>, pat: u8) -> bool {
    rt::sure(
        m.with(|xs: &mut Vec<u8>| -> Result<_, std::convert::Infallible> {
            let ok = xs.len() >= 16 && xs[0] == pat;
            xs.push(pat ^ 0x33);
            Ok(ok)
        }),
    )
}

pub(crate) fn shared_mutex_drop_race_worker(job: MutexDropRaceJob) -> u64 {
    let handle = Shared::of(job.raw);
    let _ = t::word::<u32>(job.ready_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    loop {
        if t::word::<u32>(job.ready_a).load(rt::sync::Ordering::Acquire) >= job.need {
            break;
        }
        continue;
    }
    // Exercise ?Discard Shared.share + Shared.with + failing/succeeding with_mutex & try_with_mutex
    let extra = handle.share();
    let seen_ok: bool = extra.with(|m: &Mutex<Vec<u8>>| mutex_check_and_push(m, job.pat));
    if !seen_ok {
        Shared::<Mutex<Vec<u8>>>::release_mutex(extra);
        Shared::<Mutex<Vec<u8>>>::release_mutex(handle);
        return 99;
    }
    let _ = match 'try_21: {
        let _ = match extra.with_mutex(|xs: &mut Vec<u8>| -> Result<_, SharedFailA> {
            xs.push(job.pat ^ 0x55);
            Err(SharedFailA { code: job.id })
        }) {
            Ok(v) => v,
            Err(e) => break 'try_21 Err(e),
        };
        Ok(0u64)
    } {
        Ok(v) => v,
        Err(SharedFailA { .. }) => 1,
    };
    let _ = match 'try_22: {
        let _ = match extra.try_with_mutex(|xs: &mut Vec<u8>| -> Result<_, SharedFailA> {
            xs.push(job.pat ^ 0x77);
            if (job.id & 1) == 0 {
                return Err(SharedFailA { code: job.id });
            }
            Ok(xs.len() as u64)
        }) {
            Ok(v) => v,
            Err(e) => break 'try_22 Err(e),
        };
        Ok(0u64)
    } {
        Ok(v) => v,
        Err(SharedFailA { .. }) => 1,
    };
    Shared::<Mutex<Vec<u8>>>::release_mutex(extra);
    // Final ref race: half try_unwrap_mutex, half release_mutex under poison.
    if (job.id & 1) == 0 {
        match Shared::<Mutex<Vec<u8>>>::try_unwrap_mutex(handle) {
            Ok(value) => {
                if value.len() >= 16 && value[0] == job.pat {
                    1
                } else {
                    99
                }
            }
            Err(error) => {
                Shared::<Mutex<Vec<u8>>>::release_mutex(error);
                0
            }
        }
    } else {
        Shared::<Mutex<Vec<u8>>>::release_mutex(handle);
        0
    }
}

#[test]
fn shared_mutex_vec_u8_8_thread_discard_share_with_with_mutex_fail_try_unwrap_mutex_release_mutex_race_under_poison()
 {
    rt::testing::check(|| {
        let n = shared_pool_n(8);
        if n < 2 {
            return Ok(());
        }
        for trial in 0u64..48 {
            let pat: u8 = ((trial * 17 + 5) & 255) as u8;
            let v: Vec<u8> = vec![pat; 16];
            let root = Shared::<Mutex<Vec<u8>>>::new_mutex(v);
            let raw: Boxed = shared_mutex_raw_ptr::<Vec<u8>>(&root);
            for _k in 1u64..n {
                let _ = shared_inc(raw);
            }
            let _ = root.ptr;
            let ready = Atomic::<u32>::new(0);
            let jobs: Vec<MutexDropRaceJob> = (0u64..n)
                .map(|i| MutexDropRaceJob {
                    id: i,
                    raw,
                    ready_a: os::address(&ready),
                    need: n as u32,
                    pat,
                })
                .collect::<Vec<_>>();
            let outs: Vec<u64> = rt::tasks::par_map(&jobs, |&x| shared_mutex_drop_race_worker(x));
            let mut unwraps: u64 = 0;
            for &o in outs.iter() {
                assert!(o != 99);
                unwraps = unwraps + o;
            }
            assert!(unwraps <= 1);
            assert_eq!(Atomic::into_inner(ready), n as u32);
        }
        Ok(())
    });
}

/// Simulates a trap unwind mid-`Shared.with_mutex` after a parked contender had moved `sa` to
/// `MUTEX_LOCKED_CONTENDED`: poisons the cell (the transition a trap-unwind guard performs), moves
/// `Vec<u8>` out of `va` and reallocates it so stale `va` bytes would double-free if dropped, while
/// the outer `Shared<Mutex<T>>` box itself must still be freed on `1 -> 0` / `try_unwrap_mutex`.
pub(crate) fn simulate_contended_poison_unwind(sa: &Atomic<u32>, oa: &Atomic<u64>, va: u64) {
    mutex_lock_at(sa, oa);
    sa.store(MUTEX_LOCKED_CONTENDED, rt::sync::Ordering::Release);
    mutex_poison_at(sa, oa);
    let mut moved_out: Vec<u8> = t::moved_out::<Vec<u8>>(va);
    buf_reserve(&mut moved_out, 4096);
    moved_out.push(0xA5);
}

pub(crate) fn shared_contended_poison_try_unwrap_trap_body() {
    let s: Shared<Mutex<Vec<u8>>> = Shared::<Mutex<Vec<u8>>>::new_mutex(vec![0x66; 24]);
    let (sa, oa, va) = s.with(|m: &Mutex<Vec<u8>>| t::numbers(mutex_addrs::<Vec<u8>>(m)));
    simulate_contended_poison_unwind(t::word::<u32>(sa), t::word::<u64>(oa), va);
    match Shared::<Mutex<Vec<u8>>>::try_unwrap_mutex(s) {
        Ok(value) => {
            let _ = value;
        }
        Err(error) => Shared::<Mutex<Vec<u8>>>::release_mutex(error),
    }
}

#[test]
fn a16_p2_1_shared_release_mutex_and_try_unwrap_mutex_reclaim_a_poisoned_box_without_double_dropping_t()
 {
    rt::testing::check(|| {
        assert!(mutex_is_poisoned_state(MUTEX_POISONED));
        assert!(!mutex_is_poisoned_state(MUTEX_UNLOCKED));
        assert!(!mutex_is_poisoned_state(MUTEX_LOCKED));
        assert!(!mutex_is_poisoned_state(MUTEX_LOCKED_CONTENDED));
        // Direct proof that `shared_reclaim_poisoned_mutex_box` frees both standard and 64B-aligned boxes
        // on MUTEX_POISONED, and leaves live locked/contended boxes intact.
        let p3: Boxed = shared_alloc_box(16, 32);
        assert!(shared_reclaim_poisoned_mutex_box(p3, 16, MUTEX_POISONED));
        let p4: Boxed = shared_alloc_box(64, 64);
        assert!(shared_reclaim_poisoned_mutex_box(p4, 64, MUTEX_POISONED));
        let p_live: Boxed = shared_alloc_box(16, 32);
        assert!(!shared_reclaim_poisoned_mutex_box(p_live, 16, MUTEX_LOCKED));
        assert!(!shared_reclaim_poisoned_mutex_box(
            p_live,
            16,
            MUTEX_LOCKED_CONTENDED
        ));
        t::free(p_live.addr(), 16);
        // End-to-end `Shared.release_mutex` on a poisoned `Shared<Mutex<Vec<u8>>>` and wide-aligned payload.
        for _round in 0u64..64 {
            let s1: Shared<Mutex<Vec<u8>>> = Shared::<Mutex<Vec<u8>>>::new_mutex(vec![0x5A; 32]);
            let s2 = s1.share();
            let (sa, oa, va) = s2.with(|m: &Mutex<Vec<u8>>| t::numbers(mutex_addrs::<Vec<u8>>(m)));
            simulate_contended_poison_unwind(t::word::<u32>(sa), t::word::<u64>(oa), va);
            assert_eq!(
                t::word::<u32>(sa).load(rt::sync::Ordering::Acquire),
                MUTEX_POISONED
            );
            Shared::<Mutex<Vec<u8>>>::release_mutex(s2);
            Shared::<Mutex<Vec<u8>>>::release_mutex(s1);
            let w = Shared::<Mutex<SharedAlign64>>::new_mutex(SharedAlign64 { value: 99 });
            let (wsa, woa, _wva) =
                w.with(|m: &Mutex<SharedAlign64>| t::numbers(mutex_addrs::<SharedAlign64>(m)));
            mutex_lock_at(t::word::<u32>(wsa), t::word::<u64>(woa));
            mutex_poison_at(t::word::<u32>(wsa), t::word::<u64>(woa));
            Shared::<Mutex<SharedAlign64>>::release_mutex(w);
        }
        rt::testing::expect_trap(shared_contended_poison_try_unwrap_trap_body);
        Ok(())
    });
}

/// The held-critical-section head and export depth this thread published, read as the emitted
/// unwinder reads them (`std.rt.RtTls` words 7 and 8).
pub(crate) fn shared_unwind_head() -> u64 {
    os::tls_get(TLS_HELD_MUTEX)
}

pub(crate) fn shared_unwind_word(head: u64, off: u64) -> u64 {
    t::word::<u64>(head + off).load(rt::sync::Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SharedMutexBoom {
    pub code: u64,
}

#[test]
fn p0_4_shared_with_mutex_and_try_with_mutex_link_the_same_unwind_node_and_pop_it_on_every_exit() {
    rt::testing::check(|| {
        let s: Shared<Mutex<Vec<u8>>> = Shared::<Mutex<Vec<u8>>>::new_mutex(vec![0x71; 2]);
        let (sa, oa, _va) = s.with(|m: &Mutex<Vec<u8>>| t::numbers(mutex_addrs::<Vec<u8>>(m)));
        let base = shared_unwind_head();
        let saved_depth = os::tls_get(TLS_EXPORT_DEPTH);
        // Stand in for the `@export` frame a host call enters: the boxed section must tag its node too.
        os::tls_set(TLS_EXPORT_DEPTH, 5);
        let end_27__ = {
            let (n_state, n_owner, n_depth) = rt::sure(s.with_mutex(
                |v: &mut Vec<u8>| -> Result<_, std::convert::Infallible> {
                    v.push(0x72);
                    let h = shared_unwind_head();
                    Ok((
                        shared_unwind_word(h, 8),
                        shared_unwind_word(h, 16),
                        shared_unwind_word(h, 24),
                    ))
                },
            ));
            assert!(n_state == sa && n_owner == oa && n_depth == 5);
            assert_eq!(shared_unwind_head(), base);
            assert!(!s.with(|m: &Mutex<Vec<u8>>| m.is_poisoned()));
            // A normal `fail` writes the value back, pops the node and unlocks.
            let failed_depth = match s.with_mutex(|v: &mut Vec<u8>| -> Result<_, SharedMutexBoom> {
                v.push(0x73);
                Err(SharedMutexBoom {
                    code: shared_unwind_word(shared_unwind_head(), 24),
                })
            }) {
                Ok(v) => v,
                Err(SharedMutexBoom { code }) => code,
            };
            assert!(failed_depth == 5 && shared_unwind_head() == base);
            assert_eq!(
                t::word::<u32>(sa).load(rt::sync::Ordering::Acquire),
                MUTEX_UNLOCKED
            );
            let tried = rt::sure(s.try_with_mutex(
                |v: &mut Vec<u8>| -> Result<_, std::convert::Infallible> {
                    v.push(0x74);
                    Ok(shared_unwind_word(shared_unwind_head(), 24))
                },
            ));
            assert!(tried == Some(5) && shared_unwind_head() == base);
            // A held box reports `None` and links nothing.
            mutex_lock_at(t::word::<u32>(sa), t::word::<u64>(oa));
            let busy = rt::sure(s.try_with_mutex(
                |v: &mut Vec<u8>| -> Result<_, std::convert::Infallible> { Ok(v.len() as u64) },
            ));
            assert!(busy == None && shared_unwind_head() == base);
            mutex_unlock_at(t::word::<u32>(sa), t::word::<u64>(oa));
            assert!(!s.with(|m: &Mutex<Vec<u8>>| m.is_poisoned()));
            assert_eq!(
                rt::sure(
                    s.with_mutex(|v: &mut Vec<u8>| -> Result<_, std::convert::Infallible> {
                        Ok(v.len() as u64)
                    })
                ),
                5
            );
            Shared::<Mutex<Vec<u8>>>::release_mutex(s);
            Ok(())
        };
        os::tls_set(TLS_EXPORT_DEPTH, saved_depth);
        end_27__
    });
}

/// `seal` keeps the payload linear (a scalar `Atomic` is affine) while it stays `Shareable`.
#[derive(Debug)]
pub(crate) struct SharedLinComposite {
    pub counter: Atomic<u64>,
    pub tag: Atomic<u32>,
    pub payload: Vec<u8>,
    pub seal: AtomicCell,
}

pub(crate) fn shared_lin_make(counter: u64, tag: u32, payload: Vec<u8>) -> SharedLinComposite {
    SharedLinComposite {
        counter: Atomic::<u64>::new(counter),
        tag: Atomic::<u32>::new(tag),
        payload,
        seal: rt::AtomicCell::new(0),
    }
}

pub(crate) fn shared_lin_consume(v: SharedLinComposite) -> (u64, u32, u64) {
    let SharedLinComposite {
        counter,
        tag,
        payload,
        seal,
    } = v;
    let _ = seal.into_addr();
    (
        Atomic::<u64>::into_inner(counter),
        Atomic::<u32>::into_inner(tag),
        payload.len() as u64,
    )
}

#[test]
fn shared_atomic_u64_and_shared_atomic_u32_new_atomic_with_release_atomic_try_unwrap_atomic_and_shared_atomic_addr()
 {
    rt::testing::check(|| {
        // 64-bit atomic box: mutate through Shared.with, share, release one, read through other, try_unwrap_atomic
        let a1 = Shared::<Atomic<u64>>::new_atomic(&10);
        let a2 = a1.share();
        assert!(a1.strong_count() == 2 && a2.strong_count() == 2);
        let prev64 = a1.with(|x: &Atomic<u64>| x.fetch_add(5, rt::sync::Ordering::AcqRel));
        assert_eq!(prev64, 10);
        let addr64 = shared_atomic_addr::<u64>(&a2);
        let (_, cas_ok) = t::word::<u64>(addr64).compare_exchange(
            15,
            42,
            rt::sync::Ordering::AcqRel,
            rt::sync::Ordering::Acquire,
        );
        assert!(cas_ok);
        // Busy try_unwrap_atomic returns Err with intact handle
        let busy64 = Shared::<Atomic<u64>>::try_unwrap_atomic(a1);
        let busy_ok = match busy64 {
            Err(error) => {
                let c = error.strong_count();
                Shared::<Atomic<u64>>::release_atomic(error);
                c == 2
            }
            Ok(value) => {
                let _ = value;
                false
            }
        };
        assert!(busy_ok);
        assert_eq!(a2.strong_count(), 1);
        assert_eq!(
            a2.with(|x: &Atomic<u64>| x.load(rt::sync::Ordering::Acquire)),
            42
        );
        let unwrapped64 = match Shared::<Atomic<u64>>::try_unwrap_atomic(a2) {
            Ok(value) => value,
            Err(error) => {
                Shared::<Atomic<u64>>::release_atomic(error);
                assert!(false);
                0
            }
        };
        assert_eq!(unwrapped64, 42);
        // 32-bit atomic box: mutate through Shared.with, release one handle, read updated value, try_unwrap_atomic
        let b1 = Shared::<Atomic<u32>>::new_atomic(&7);
        let b2 = b1.share();
        assert_eq!(b1.strong_count(), 2);
        let prev32 = b1.with(|x: &Atomic<u32>| x.fetch_add(11, rt::sync::Ordering::AcqRel));
        assert_eq!(prev32, 7);
        let addr32 = shared_atomic_addr::<u32>(&b2);
        assert_eq!(t::word::<u32>(addr32).load(rt::sync::Ordering::Acquire), 18);
        b2.with(|x: &Atomic<u32>| x.store(99, rt::sync::Ordering::Release));
        Shared::<Atomic<u32>>::release_atomic(b1);
        assert_eq!(b2.strong_count(), 1);
        assert_eq!(
            b2.with(|x: &Atomic<u32>| x.load(rt::sync::Ordering::Acquire)),
            99
        );
        let unwrapped32 = match Shared::<Atomic<u32>>::try_unwrap_atomic(b2) {
            Ok(value) => value,
            Err(error) => {
                Shared::<Atomic<u32>>::release_atomic(error);
                assert!(false);
                0
            }
        };
        assert_eq!(unwrapped32, 99);
        Ok(())
    });
}

#[test]
fn shared_new_and_shared_release_with_manage_a_composite_linear_struct_cleanly() {
    rt::testing::check(|| {
        let comp = shared_lin_make(100, 3, vec![0x10, 0x20, 0x30]);
        let s1 = Shared::<SharedLinComposite>::new(comp);
        let s2 = s1.share();
        assert_eq!(s1.strong_count(), 2);
        let old_c =
            s1.with(|c: &SharedLinComposite| c.counter.fetch_add(23, rt::sync::Ordering::AcqRel));
        assert_eq!(old_c, 100);
        s2.with(|c: &SharedLinComposite| {
            let _ = c.tag.fetch_add(4, rt::sync::Ordering::AcqRel);
        });
        let mut drop_calls: u64 = 0;
        let mut final_counter: u64 = 0;
        let mut final_tag: u32 = 0;
        let mut final_len: u64 = 0;
        // First release (2 -> 1) must NOT invoke drop_value.
        Shared::<SharedLinComposite>::release_with(s1, |v: SharedLinComposite| {
            let _ = shared_lin_consume(v);
            drop_calls = drop_calls + 1;
        });
        assert!(drop_calls == 0 && s2.strong_count() == 1);
        assert_eq!(
            s2.with(|c: &SharedLinComposite| c.counter.load(rt::sync::Ordering::Acquire)),
            123
        );
        // Last release (1 -> 0) frees the Shared box before calling drop_value once.
        Shared::<SharedLinComposite>::release_with(s2, |v: SharedLinComposite| {
            let (fc, ft, fl) = shared_lin_consume(v);
            final_counter = fc;
            final_tag = ft;
            final_len = fl;
            drop_calls = drop_calls + 1;
        });
        assert!(drop_calls == 1 && final_counter == 123 && final_tag == 7 && final_len == 3);
        Ok(())
    });
}

#[derive(Debug)]
pub(crate) struct SharedLinearHandle {
    pub value: u64,
    pub consumed_a: u64,
}

/// `seal` keeps the cell linear (a scalar `Atomic` is affine) while it stays `Shareable`.
#[derive(Debug)]
pub(crate) struct SharedLinearCell {
    pub value: Atomic<u64>,
    pub consumed_a: u64,
    pub seal: AtomicCell,
}

#[derive(Debug)]
pub(crate) struct SharedLinearOut {
    pub tag: u64,
    pub consumed_a: u64,
}

pub(crate) fn shared_lin_h_consume(h: SharedLinearHandle) -> u64 {
    let SharedLinearHandle { value, consumed_a } = h;
    let _ = t::word::<u64>(consumed_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    value
}

pub(crate) fn shared_lin_cell_consume(c: SharedLinearCell) -> u64 {
    let SharedLinearCell {
        value,
        consumed_a,
        seal,
    } = c;
    let _ = seal.into_addr();
    let _ = t::word::<u64>(consumed_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    Atomic::<u64>::into_inner(value)
}

pub(crate) fn shared_lin_out_consume(o: SharedLinearOut) -> u64 {
    let SharedLinearOut { tag, consumed_a } = o;
    let _ = t::word::<u64>(consumed_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    tag
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SharedLinBoom {
    pub code: u64,
}

#[test]
fn shared_supports_discard_return_from_with_and_try_unwrap_on_linear_payloads() {
    rt::testing::check(|| {
        let h_drops = Atomic::<u64>::new(0);
        let o_drops = Atomic::<u64>::new(0);
        let h_a = &h_drops;
        let o_a = &o_drops;
        let s1 = Shared::<SharedLinearCell>::new(SharedLinearCell {
            value: Atomic::<u64>::new(55),
            consumed_a: os::address(h_a),
            seal: rt::AtomicCell::new(0),
        });
        let s2 = s1.share();
        assert_eq!(s1.strong_count(), 2);
        let out = s1.with(|h: &SharedLinearCell| SharedLinearOut {
            tag: Atomic::load(&h.value, rt::sync::Ordering::Acquire) + 5,
            consumed_a: os::address(o_a),
        });
        assert_eq!(shared_lin_out_consume(out), 60);
        let s1_back = match Shared::<SharedLinearCell>::try_unwrap(s1) {
            Err(error) => error,
            Ok(value) => {
                let _ = shared_lin_cell_consume(value);
                assert!(false);
                s2.share()
            }
        };
        assert_eq!(s1_back.strong_count(), 2);
        let mut released: u64 = 0;
        Shared::<SharedLinearCell>::release_with(s1_back, |v: SharedLinearCell| {
            let _ = shared_lin_cell_consume(v);
            released = released + 1;
        });
        assert!(released == 0 && s2.strong_count() == 1);
        let unwrapped = match Shared::<SharedLinearCell>::try_unwrap(s2) {
            Ok(value) => shared_lin_cell_consume(value),
            Err(error) => {
                Shared::<SharedLinearCell>::release_with(error, |v: SharedLinearCell| {
                    let _ = shared_lin_cell_consume(v);
                });
                0
            }
        };
        assert_eq!(unwrapped, 55);
        assert_eq!(Atomic::<u64>::into_inner(h_drops), 1);
        assert_eq!(Atomic::<u64>::into_inner(o_drops), 1);
        Ok(())
    });
}

#[test]
fn shared_mutex_t_supports_discard_payloads_and_returns_across_non_dropping_methods() {
    rt::testing::check(|| {
        let h_drops = Atomic::<u64>::new(0);
        let o_drops = Atomic::<u64>::new(0);
        let h_a = &h_drops;
        let o_a = &o_drops;
        let s1 = Shared::<Mutex<SharedLinearHandle>>::new_mutex(SharedLinearHandle {
            value: 12,
            consumed_a: os::address(h_a),
        });
        let s2 = s1.share();
        assert_eq!(s1.strong_count(), 2);
        let out1 = rt::sure(s1.with_mutex(
            |h: &mut SharedLinearHandle| -> Result<_, std::convert::Infallible> {
                h.value = h.value + 8;
                Ok(SharedLinearOut {
                    tag: h.value,
                    consumed_a: os::address(o_a),
                })
            },
        ));
        assert_eq!(shared_lin_out_consume(out1), 20);
        let boom = match 'try_28: {
            let out_err =
                match s2.with_mutex(|h: &mut SharedLinearHandle| -> Result<_, SharedLinBoom> {
                    h.value = h.value + 3;
                    if h.value > 0 {
                        return Err(SharedLinBoom { code: h.value });
                    }
                    Ok(SharedLinearOut {
                        tag: 0,
                        consumed_a: os::address(o_a),
                    })
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                };
            Ok(shared_lin_out_consume(out_err))
        } {
            Ok(v) => v,
            Err(SharedLinBoom { code }) => code,
        };
        assert_eq!(boom, 23);
        let busy = rt::sure(s1.with_mutex(
            |h: &mut SharedLinearHandle| -> Result<_, std::convert::Infallible> {
                let _ = h.value;
                match rt::sure(s2.try_with_mutex(
                    |inner: &mut SharedLinearHandle| -> Result<_, std::convert::Infallible> {
                        Ok(SharedLinearOut {
                            tag: inner.value,
                            consumed_a: os::address(o_a),
                        })
                    },
                )) {
                    None => Ok(true),
                    Some(value) => {
                        let _ = shared_lin_out_consume(value);
                        Ok(false)
                    }
                }
            },
        ));
        assert!(busy);
        let tried = rt::sure(s2.try_with_mutex(
            |h: &mut SharedLinearHandle| -> Result<_, std::convert::Infallible> {
                h.value = h.value + 7;
                Ok(SharedLinearOut {
                    tag: h.value,
                    consumed_a: os::address(o_a),
                })
            },
        ));
        let tried_tag = match tried {
            Some(value) => shared_lin_out_consume(value),
            None => 0,
        };
        assert_eq!(tried_tag, 30);
        let s1_back = match Shared::<Mutex<SharedLinearHandle>>::try_unwrap_mutex(s1) {
            Err(error) => error,
            Ok(value) => {
                let _ = shared_lin_h_consume(value);
                assert!(false);
                s2.share()
            }
        };
        Shared::<Mutex<SharedLinearHandle>>::release_with(
            s1_back,
            |m: Mutex<SharedLinearHandle>| {
                let inner = Mutex::<SharedLinearHandle>::into_inner(m);
                let _ = shared_lin_h_consume(inner);
            },
        );
        assert!(s2.strong_count() == 1 && Atomic::load(&h_drops, rt::sync::Ordering::Acquire) == 0);
        let final_val = match Shared::<Mutex<SharedLinearHandle>>::try_unwrap_mutex(s2) {
            Ok(value) => shared_lin_h_consume(value),
            Err(error) => {
                Shared::<Mutex<SharedLinearHandle>>::release_with(
                    error,
                    |m: Mutex<SharedLinearHandle>| {
                        let _ = shared_lin_h_consume(Mutex::<SharedLinearHandle>::into_inner(m));
                    },
                );
                0
            }
        };
        assert_eq!(final_val, 30);
        let s3 = Shared::<Mutex<SharedLinearHandle>>::new_mutex(SharedLinearHandle {
            value: 99,
            consumed_a: os::address(h_a),
        });
        let via_try_unwrap = match Shared::<Mutex<SharedLinearHandle>>::try_unwrap(s3) {
            Ok(value) => shared_lin_h_consume(Mutex::<SharedLinearHandle>::into_inner(value)),
            Err(error) => {
                Shared::<Mutex<SharedLinearHandle>>::release_with(
                    error,
                    |m: Mutex<SharedLinearHandle>| {
                        let _ = shared_lin_h_consume(Mutex::<SharedLinearHandle>::into_inner(m));
                    },
                );
                0
            }
        };
        assert_eq!(via_try_unwrap, 99);
        assert_eq!(Atomic::<u64>::into_inner(h_drops), 2);
        assert_eq!(Atomic::<u64>::into_inner(o_drops), 2);
        Ok(())
    });
}

pub(crate) fn shared_eq_same<T: PartialEq>(sh: &Shared<Mutex<u64>>, a: &T, b: &T) -> bool {
    rt::sure(sh.with_mutex(|_calls| -> Result<_, std::convert::Infallible> { Ok(a == b) }))
}

pub(crate) fn shared_eq_same_locked<T: Portable + PartialEq>(
    sh: &Shared<Mutex<T>>,
    want: &T,
) -> bool {
    rt::sure(
        sh.with_mutex(|cur: &mut T| -> Result<_, std::convert::Infallible> { Ok(*cur == *want) }),
    )
}

pub(crate) fn shared_eq_same_opt<T: PartialEq>(
    sh: &Shared<Mutex<u64>>,
    a: &Option<T>,
    b: &Option<T>,
) -> bool {
    rt::sure(sh.with_mutex(|_calls| -> Result<_, std::convert::Infallible> { Ok(a == b) }))
}

pub(crate) fn shared_accept_storable<T>(_x: &T) -> bool {
    true
}

pub(crate) fn shared_check_storable<T>(sh: &Shared<Mutex<u64>>, a: &T) -> bool {
    rt::sure(
        sh.with_mutex(|_calls| -> Result<_, std::convert::Infallible> {
            Ok(shared_accept_storable::<T>(a))
        }),
    )
}

pub(crate) fn shared_push_storable<T: Portable>(sh: &Shared<Mutex<Vec<T>>>, item: T) -> u64 {
    rt::sure(sh.with_mutex(
        |items: &mut Vec<T>| -> Result<_, std::convert::Infallible> {
            items.push(item);
            Ok(items.len() as u64)
        },
    ))
}

pub(crate) fn shared_swap_storable<T: Portable>(sh: &Shared<Mutex<T>>, next: T) -> T {
    rt::sure(
        sh.with_mutex(|cur: &mut T| -> Result<_, std::convert::Infallible> {
            Ok(std::mem::replace(cur, next))
        }),
    )
}

pub(crate) fn shared_fail_storable<T: PartialEq>(
    sh: &Shared<Mutex<u64>>,
    a: &T,
    b: &T,
) -> Result<bool, SharedFailA> {
    Ok(sh.with_mutex(|_calls| -> Result<_, SharedFailA> {
        if a == b {
            Ok(true)
        } else {
            Err(SharedFailA { code: 7 })
        }
    })?)
}

#[test]
fn shared_with_mutex_accepts_generic_eq_and_storable_bounds_direct_nested_and_non_copy() {
    rt::testing::check(|| {
        let sh = Shared::<Mutex<u64>>::new_mutex(0);
        assert!(shared_eq_same::<u64>(&sh, &2, &2));
        assert!(!shared_eq_same::<u64>(&sh, &2, &3));
        assert!(shared_eq_same_opt::<u64>(&sh, &Some(9), &Some(9)));
        assert!(!shared_eq_same_opt::<u64>(&sh, &Some(9), &None));
        assert!(shared_eq_same::<Str>(
            &sh,
            &Str::lit("alpha"),
            &Str::lit("alpha")
        ));
        assert!(!shared_eq_same_opt::<Str>(
            &sh,
            &Some(Str::lit("alpha")),
            &None
        ));
        assert!(shared_check_storable::<u64>(&sh, &4));
        assert!(shared_check_storable::<Str>(&sh, &Str::lit("alpha")));
        let ok_f = match shared_fail_storable::<u64>(&sh, &5, &5) {
            Ok(v) => v,
            Err(SharedFailA { .. }) => false,
        };
        let err_f = match 'try_29: {
            let _ = match shared_fail_storable::<u64>(&sh, &5, &6) {
                Ok(v) => v,
                Err(e) => break 'try_29 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(SharedFailA { code }) => code == 7,
        };
        assert!(ok_f && err_f);
        Shared::<Mutex<u64>>::release_mutex(sh);
        let typed = Shared::<Mutex<u64>>::new_mutex(11);
        assert!(shared_eq_same_locked::<u64>(&typed, &11));
        assert!(!shared_eq_same_locked::<u64>(&typed, &12));
        Shared::<Mutex<u64>>::release_mutex(typed);
        let ssh = Shared::<Mutex<Str>>::new_mutex(Str::lit("alpha"));
        assert!(shared_eq_same_locked::<Str>(&ssh, &Str::lit("alpha")));
        assert!(!shared_eq_same_locked::<Str>(&ssh, &Str::lit("beta")));
        assert_eq!(
            &*shared_swap_storable::<Str>(&ssh, Str::lit("beta")),
            "alpha"
        );
        let cur_s = rt::sure(ssh.with_mutex(
            |cur: &mut Str| -> Result<_, std::convert::Infallible> { Ok(cur.clone()) },
        ));
        assert_eq!(&*cur_s, "beta");
        Shared::<Mutex<Str>>::release_mutex(ssh);
        let vsh: Shared<Mutex<Vec<u64>>> = Shared::<Mutex<Vec<u64>>>::new_mutex(Vec::new());
        assert_eq!(shared_push_storable::<u64>(&vsh, 42), 1);
        let items = rt::sure(vsh.with_mutex(
            |xs: &mut Vec<u64>| -> Result<_, std::convert::Infallible> { Ok(rt::clone_vec(xs)) },
        ));
        assert!(items.len() == 1 && items[0] == 42);
        Shared::<Mutex<Vec<u64>>>::release_mutex(vsh);
        let svsh = Shared::<Mutex<Vec<Str>>>::new_mutex(Vec::new());
        assert_eq!(shared_push_storable::<Str>(&svsh, Str::lit("one")), 1);
        let sitems = rt::sure(svsh.with_mutex(
            |xs: &mut Vec<Str>| -> Result<_, std::convert::Infallible> { Ok(rt::clone_vec(xs)) },
        ));
        assert!(sitems.len() == 1 && sitems[0] == "one");
        Shared::<Mutex<Vec<Str>>>::release_mutex(svsh);
        Ok(())
    });
}
