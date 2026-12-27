//! Translated from `std.tests.result`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/result_tests.blood
#[test]
#[cfg(test)]
fn try_on_a_borrowed_view_or_slice_read_keeps_both_lanes_testable_without_taking_the_view() {
    rt::testing::check(|| {
        let s = Shelf {
            rows: vec![rt::result_tests::make_payload(7, "row")],
            cells: vec![
                ShelfCell::Int(-5),
                ShelfCell::Text(Str::lit("cell-beyond-inline-capacity")),
            ],
            bytes: vec![1, 2, 3],
            label: Str::lit("shelf-label-beyond-inline-capacity"),
        };
        let row_missing = rt::result_tests::shelf_row(&s, 9);
        assert!(matches!(row_missing, Err(ShelfFault::Usage)));
        assert!(!matches!(row_missing, Ok(_)));
        let row_found = rt::result_tests::shelf_row(&s, 0);
        assert!(matches!(row_found, Ok(_)));
        assert!(!matches!(row_found, Err(_)));
        assert!(matches!(
            rt::result_tests::shelf_row(&s, 1),
            Err(ShelfFault::Usage)
        ));
        assert!(matches!(rt::result_tests::shelf_row(&s, 0), Ok(_)));
        assert!(rt::result_tests::shelf_row_refused(&s, 3));
        assert!(!rt::result_tests::shelf_row_refused(&s, 0));
        let code: u64 = match row_found {
            Ok(p) => p.code + p.items.len() as u64,
            Err(_) => 0,
        };
        assert_eq!(code, 9);
        let fault: u64 = match row_missing {
            Ok(_) => 0,
            Err(e) => {
                if matches!(e, ShelfFault::Usage) {
                    1
                } else {
                    2
                }
            }
        };
        assert_eq!(fault, 1);
        let cell_missing = rt::result_tests::shelf_cell(&s, 2);
        assert!(matches!(cell_missing, Err(ShelfFault::Usage)));
        assert!(matches!(
            rt::result_tests::shelf_cell(&s, 5),
            Err(ShelfFault::Usage)
        ));
        let cell_found = rt::result_tests::shelf_cell(&s, 1);
        assert!(matches!(cell_found, Ok(_)));
        let text_len: u64 = match cell_found {
            Ok(c) => {
                if let ShelfCell::Text(t) = &c {
                    t.len() as u64
                } else {
                    0
                }
            }
            Err(_) => 0,
        };
        assert_eq!(text_len, 27);
        let bytes_missing = rt::result_tests::shelf_bytes(&s, 1);
        assert!(matches!(bytes_missing, Err(ShelfFault::Usage)));
        assert!(matches!(
            rt::result_tests::shelf_bytes(&s, 4),
            Err(ShelfFault::Usage)
        ));
        let bytes_found = rt::result_tests::shelf_bytes(&s, 0);
        assert!(matches!(bytes_found, Ok(_)));
        let last: u8 = match bytes_found {
            Ok(b) => b[b.len() - 1],
            Err(_) => 0,
        };
        assert_eq!(last, 3);
        let label_missing = rt::result_tests::shelf_label(&s, 1);
        assert!(matches!(label_missing, Err(ShelfFault::Corrupt)));
        assert!(!matches!(label_missing, Err(ShelfFault::Usage)));
        let label_found = rt::result_tests::shelf_label(&s, 0);
        assert!(matches!(label_found, Ok(_)));
        assert!(
            (match label_found {
                Ok(l) => l == "shelf-label-beyond-inline-capacity",
                Err(_) => false,
            })
        );
        assert!(s.rows.len() == 1 && s.cells.len() == 2 && s.bytes.len() == 3);
        Ok(())
    });
}
