//! `pkg/toml/cst_path_tests.blood`.
#[allow(unused_imports)]
use crate::tests_edit_fmt::*;
#[allow(unused_imports)]
use crate::tests_rules::*;
#[allow(unused_imports)]
use crate::tests_toml::*;
use crate::*;

#[test]
fn parse_path_reports_the_byte_offset_and_column_of_a_negative_bracket_index() {
    rt::testing::check(|| {
        let e1: Error = match 'try_1: {
            let _ = match parse_path("a.b[-1]") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(Error {
                line: 0,
                col: 0,
                offset: 0,
                msg: Str::new(),
            })
        } {
            Ok(v) => v,
            Err(e) => e.clone(),
        };
        assert!(
            e1 == (Error {
                line: 1,
                col: 4,
                offset: 3,
                msg: Str::lit("negative bracket index requires parse_segments")
            })
        );
        let e2: Error = match 'try_2: {
            let _ = match parse_path("a[0].items[-2][-3]") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(Error {
                line: 0,
                col: 0,
                offset: 0,
                msg: Str::new(),
            })
        } {
            Ok(v) => v,
            Err(e) => e.clone(),
        };
        assert!(e2.line == 1 && e2.col == 11 && e2.offset == 10);
        // Quoted non-ASCII key: UTF-8 byte offset differs from 1-based Unicode scalar column.
        let e3: Error = match 'try_3: {
            let _ = match parse_path("\"caf\u{00e9}\"[-1]") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(Error {
                line: 0,
                col: 0,
                offset: 0,
                msg: Str::new(),
            })
        } {
            Ok(v) => v,
            Err(e) => e.clone(),
        };
        assert!(e3.line == 1 && e3.col == 7 && e3.offset == 7);
        // Later syntax errors in parse_segments still take precedence over the negative-index rejection.
        let e4: Error = match 'try_4: {
            let _ = match parse_path_with("a[-1].", Spec::V1_1) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(Error {
                line: 0,
                col: 0,
                offset: 0,
                msg: Str::new(),
            })
        } {
            Ok(v) => v,
            Err(e) => e,
        };
        assert!(e4.offset == 6 && e4.msg != "negative bracket index requires parse_segments");
        Ok(())
    });
}

#[test]
fn find_aot_count_with_tail_bounds_probe_steps_rejects_non_power_of_two_tables_and_guards_slot_indices()
 {
    rt::testing::check(|| {
        let counts: Vec<AotCount> = vec![AotCount {
            prefix: vec![AddrPart {
                key: Str::lit("alpha"),
                aot_index: None,
            }],
            count: 2,
        }];
        let empty_prefix: &[AddrPart] = &[];
        // Full table with no zero sentinel and out-of-range entries returns None without looping or trapping.
        let full_bad: Vec<u64> = vec![99; 4];
        assert!(matches!(
            find_aot_count_with_tail(&counts, &full_bad, empty_prefix, "alpha"),
            None
        ));
        // Full table containing u64.MAX also terminates cleanly.
        let full_max: Vec<u64> = vec![u64::MAX; 4];
        assert!(matches!(
            find_aot_count_with_tail(&counts, &full_max, empty_prefix, "missing"),
            None
        ));
        // Non-power-of-two slot table returns None without trapping.
        let odd_slots: Vec<u64> = vec![1; 3];
        assert!(matches!(
            find_aot_count_with_tail(&counts, &odd_slots, empty_prefix, "alpha"),
            None
        ));
        // An out-of-range slot ahead of the real entry is skipped safely during linear probing.
        let h: u64 = hash_addr_prefix_tail(empty_prefix, "alpha");
        let start: u64 = h & 3;
        let next: u64 = (start + 1) & 3;
        let mut probe_slots: Vec<u64> = vec![0; 4];
        probe_slots[start as usize] = 42;
        probe_slots[next as usize] = 1;
        assert!(matches!(
            find_aot_count_with_tail(&counts, &probe_slots, empty_prefix, "alpha"),
            Some(0)
        ));
        Ok(())
    });
}
