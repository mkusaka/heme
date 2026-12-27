//! Translated from `std.tests.rt_buf`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/rt/buf_tests.blood
#[cfg(test)]
impl DenseId for ReserveId {
    fn of(value: u64) -> ReserveId {
        ReserveId { index: value }
    }
    fn index(&self) -> u64 {
        self.index
    }
}

// std/rt/buf_tests.blood
#[test]
#[cfg(test)]
fn buf_cap_keeps_every_capacity_below_buf_cap_limit_the_1_48_none_niche() {
    rt::testing::check(|| {
        assert_eq!(rt::rt::BUF_CAP_LIMIT, 1u64 << 48u64);
        assert!(rt::rt::buf_cap(0) == 4 && rt::rt::buf_cap(5) == 8);
        assert_eq!(rt::rt::buf_cap(140737488355328), 140737488355328);
        assert_eq!(rt::rt::buf_cap(140737488355329), rt::rt::BUF_CAP_LIMIT - 1);
        assert_eq!(
            rt::rt::buf_cap(rt::rt::BUF_CAP_LIMIT),
            rt::rt::BUF_CAP_LIMIT - 1
        );
        assert!(rt::rt::buf_cap(18446744073709551615) < rt::rt::BUF_CAP_LIMIT);
        Ok(())
    });
}

// std/rt/buf_tests.blood
#[test]
#[cfg(test)]
fn a_vec_and_a_byte_buffer_grown_well_past_every_class_read_back_under_the_sanitizer_this_run_has()
{
    rt::testing::check(|| {
        let mut v: Vec<u64> = Vec::new();
        for i in 0u64..20000 {
            v.push(i * 7);
        }
        let mut ok = v.len() == 20000;
        for i in 0u64..20000 {
            ok = ok && v[i as usize] == i * 7;
        }
        assert!(ok);
        let mut text: Bytes = Bytes::new();
        for i in 0u64..20000 {
            rt::push_byte(&mut text, (i & 127) as u8);
        }
        let mut same = text.len() == 20000;
        for i in 0u64..20000 {
            same = same && text[i as usize] == (i & 127) as u8;
        }
        assert!(same);
        Ok(())
    });
}
