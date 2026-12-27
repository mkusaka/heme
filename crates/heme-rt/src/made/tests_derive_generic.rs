//! Translated from `std.tests.derive_generic`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/derive_generic_tests.blood
#[test]
#[cfg(test)]
fn a_derived_eq_on_a_generic_struct_compares_page_u64_and_page_str() {
    rt::testing::check(|| {
        let a: Page<u64> = Page::<u64> {
            items: vec![1, 2],
            total: 2,
        };
        let b: Page<u64> = Page::<u64> {
            items: vec![1, 2],
            total: 2,
        };
        let c: Page<u64> = Page::<u64> {
            items: vec![1, 3],
            total: 2,
        };
        assert!(a == b);
        assert!(a != c);
        let s = Page::<Str> {
            items: vec![Str::lit("x")],
            total: 1,
        };
        assert!(
            s == (Page::<Str> {
                items: vec![Str::lit("x")],
                total: 1
            })
        );
        assert!(
            s != (Page::<Str> {
                items: vec![Str::lit("y")],
                total: 1
            })
        );
        Ok(())
    });
}

// std/derive_generic_tests.blood
#[test]
#[cfg(test)]
fn a_derived_eq_instantiates_for_a_nested_page_page_u64() {
    rt::testing::check(|| {
        let inner: Page<u64> = Page::<u64> {
            items: vec![7],
            total: 1,
        };
        let a: Page<Page<u64>> = Page::<Page<u64>> {
            items: vec![inner.clone()],
            total: 1,
        };
        let b: Page<Page<u64>> = Page::<Page<u64>> {
            items: vec![inner.clone()],
            total: 1,
        };
        let c: Page<Page<u64>> = Page::<Page<u64>> {
            items: Vec::new(),
            total: 0,
        };
        assert!(a == b);
        assert!(a != c);
        Ok(())
    });
}

// std/derive_generic_tests.blood
#[test]
#[cfg(test)]
fn a_derived_ord_and_default_on_a_generic_struct_and_enum() {
    rt::testing::check(|| {
        let a: Page<u64> = Page::<u64> {
            items: vec![1],
            total: 1,
        };
        let b: Page<u64> = Page::<u64> {
            items: vec![2],
            total: 0,
        };
        assert!(matches!(a.cmp(&b), Ordering::Less));
        let d: Page<Str> = Default::default();
        assert!(
            d == (Page::<Str> {
                items: Vec::new(),
                total: 0
            })
        );
        let l: Either<u64, Str> = Either::Left(9);
        assert!(matches!(
            l.cmp(&Either::Right(Str::lit("a"))),
            Ordering::Less
        ));
        Ok(())
    });
}

// std/derive_generic_tests.blood
#[test]
#[cfg(test)]
fn a_derived_eq_on_a_recursive_enum_reads_through_buf_self() {
    rt::testing::check(|| {
        let deep = rt::derive_generic_tests::Chain::More {
            next: vec![rt::derive_generic_tests::Chain::More {
                next: vec![rt::derive_generic_tests::Chain::End],
                tag: Str::lit("in"),
            }],
            tag: Str::lit("out"),
        };
        let same = rt::derive_generic_tests::Chain::More {
            next: vec![rt::derive_generic_tests::Chain::More {
                next: vec![rt::derive_generic_tests::Chain::End],
                tag: Str::lit("in"),
            }],
            tag: Str::lit("out"),
        };
        let shallower = rt::derive_generic_tests::Chain::More {
            next: vec![rt::derive_generic_tests::Chain::End],
            tag: Str::lit("out"),
        };
        let retagged = rt::derive_generic_tests::Chain::More {
            next: vec![rt::derive_generic_tests::Chain::More {
                next: vec![rt::derive_generic_tests::Chain::End],
                tag: Str::lit("IN"),
            }],
            tag: Str::lit("out"),
        };
        assert!(deep == same);
        assert!(deep != shallower);
        assert!(deep != retagged);
        Ok(())
    });
}
