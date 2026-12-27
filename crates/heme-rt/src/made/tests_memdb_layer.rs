//! Translated from `std.tests.memdb_layer`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/memdb_layer_tests.blood
#[test]
#[cfg(test)]
fn pure_vm_provide_topological_wiring_helper_forwarding_and_lifo_cleanup_on() {
    rt::testing::check(|| {
        let _layer_2 = rt::FixedKvClock::provide();
        let _layer_3 = rt::TaggedKvPrefix::provide();

        let mut rows: Map<Str, u64> = rt::Map::new();
        let mut log: Vec<u64> = Vec::new();
        let failed = match 'try_1: {
            match rt::test::kv_tx(&mut rows, &mut log, true) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(KvTxErr { code }) => code == 42,
        };
        assert!(failed);
        assert!(log.len() == 2 && log[0] == 1 && log[1] == 2);
        assert!(rows.contains(&Str::lit("k1")) && !rows.contains(&Str::lit("k2")));
        let mut log2: Vec<u64> = Vec::new();
        rt::test::kv_tx(&mut rows, &mut log2, false)?;
        assert!(log2.len() == 2 && log2[0] == 1 && log2[1] == 2);
        assert!(rows.contains(&Str::lit("k1")) && rows.contains(&Str::lit("k2")));
        assert_eq!(rows.lookup(&Str::lit("k1")).unwrap_or(0), 107);
        Ok(())
    });
}

// std/memdb_layer_tests.blood
#[test]
#[cfg(test)]
fn closures_and_higher_order_calls_inside_needs_kvprefix_and_provide_execute_cleanly_in_pure_vm() {
    rt::testing::check(|| {
        let _layer_1 = rt::FixedKvClock::provide();
        let _layer_2 = rt::TaggedKvPrefix::provide();

        let mut rows: Map<Str, u64> = rt::Map::new();
        let mut total: u64 = 10;
        let r1 = rt::test::kv_work_with_closures(&mut rows, &mut total, "a", 5);
        let r2 = rt::test::kv_work_with_closures(&mut rows, &mut total, "b", 8);
        let r3 = rt::test::kv_pipe(3, |v| rt::kv_prefix::tag() + v);
        assert!(r1 == 122 && r2 == 237 && r3 == 110);
        assert_eq!(rows.lookup(&Str::lit("a")).unwrap_or(0), 112);
        assert_eq!(rows.lookup(&Str::lit("b")).unwrap_or(0), 115);
        assert_eq!(total, 237);
        Ok(())
    });
}
