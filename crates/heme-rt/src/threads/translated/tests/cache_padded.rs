use crate::threads::translated::os;
use crate::threads::translated::tests::shim::{rt, *};
use crate::threads::translated::*;

pub(crate) fn cache_padded_native() -> bool {
    os::steps() == 0
}

#[derive(Debug)]
pub(crate) struct CachePaddedPair {
    pub a: CachePadded<Atomic<u64>>,
    pub b: CachePadded<Atomic<u64>>,
}

#[test]
fn cachepadded_t_aligns_to_cache_line_bytes_and_pads_to_whole_lines() {
    rt::testing::check(|| {
        assert_eq!(
            std::mem::align_of::<CachePadded<u8>>() as u64,
            CACHE_LINE_BYTES
        );
        assert_eq!(
            std::mem::size_of::<CachePadded<u8>>() as u64,
            CACHE_LINE_BYTES
        );
        assert_eq!(
            std::mem::align_of::<CachePadded<Atomic<u64>>>() as u64,
            CACHE_LINE_BYTES
        );
        assert_eq!(
            std::mem::size_of::<CachePadded<[u64; 17]>>() as u64,
            2 * CACHE_LINE_BYTES
        );
        let pair = CachePaddedPair {
            a: CachePadded::<Atomic<u64>>::new(Atomic::<u64>::new(1)),
            b: CachePadded::<Atomic<u64>>::new(Atomic::<u64>::new(2)),
        };
        if cache_padded_native() {
            let a = &pair.a.value;
            let b = &pair.b.value;
            assert!(
                os::address(a) % CACHE_LINE_BYTES == 0 && os::address(b) % CACHE_LINE_BYTES == 0
            );
            assert!(os::address(b) - os::address(a) >= CACHE_LINE_BYTES);
        }
        pair.b.value.store(9, rt::sync::Ordering::Relaxed);
        let CachePaddedPair { a: pa, b: pb } = pair;
        assert_eq!(pa.into_inner().into_inner(), 1);
        assert_eq!(pb.into_inner().into_inner(), 9);
        Ok(())
    });
}

#[test]
fn shared_cachepadded_atomic_u64_puts_the_payload_on_a_128_byte_line() {
    rt::testing::check(|| {
        let s =
            Shared::<CachePadded<Atomic<u64>>>::new(CachePadded::<Atomic<u64>>::new(
                Atomic::<u64>::new(5),
            ));
        let addr = s.with(|p| {
            p.value.fetch_add(1, rt::sync::Ordering::Relaxed);
            os::address(&p.value)
        });
        if cache_padded_native() {
            assert_eq!(
                (s.ptr.addr()
                    + shared_off_for(std::mem::align_of::<CachePadded<Atomic<u64>>>() as u64))
                    % CACHE_LINE_BYTES,
                0
            );
            assert_eq!(addr % CACHE_LINE_BYTES, 0);
        }
        assert_eq!(s.with(|p| p.value.load(rt::sync::Ordering::Relaxed)), 6);
        Shared::<CachePadded<Atomic<u64>>>::release(s);
        Ok(())
    });
}
