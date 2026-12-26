//! The tests of pkg/html/entity_tests.blood for the part of pkg/html that `md` uses.
use super::kit::*;
use crate::entity::testing::{entries, named_entity_into};

fn zero_alloc_named_probes(small: &mut [u8]) -> [usize; 7] {
    let mut out = [0; 6];
    no_alloc(|| {
        [
            named_entity_into(b"amp", &mut out),
            named_entity_into(b"CounterClockwiseContourIntegral", &mut out),
            named_entity_into(b"nGt", &mut out),
            named_entity_into(b"NotAnEntity", &mut out),
            named_entity_into(b"", &mut out),
            named_entity_into(b"CounterClockwiseContourIntegralX", &mut out),
            named_entity_into(b"nGt", small),
        ]
    })
}

/// named_entity_into runs with zero heap allocations and checks bounds
#[test]
fn named_entity_into_runs_with_zero_heap_allocations_and_checks_bounds() {
    let mut small = [0x5a; 5];
    assert_eq!(zero_alloc_named_probes(&mut small), [1, 3, 6, 0, 0, 0, 0]);
    // Undersized destination must stay untouched when returning 0.
    assert_eq!(small, [0x5a; 5]);
    assert_eq!(named_entity_into(b"amp", &mut []), 0);

    // Exact lookup is case-sensitive and rejects `&`, `;`, and non-alphanumerics.
    let mut out = [0; 6];
    assert_eq!(named_entity_into(b"amp;", &mut out), 0);
    assert_eq!(named_entity_into(b"&amp", &mut out), 0);
    assert_eq!(named_entity_into(b"am-p", &mut out), 0);
    assert_eq!(named_entity_into(b"Amp", &mut out), 0);
    assert_eq!(named_entity_into(b"AMP", &mut out), 1);
    assert_eq!(out[0], b'&');
    assert_eq!(named_entity_into(b"apos", &mut out), 1);
    assert_eq!(out[0], b'\'');
    assert_eq!(named_entity_into(b"iexcl", &mut out), 2);
    assert_eq!(out[..2], [0xc2, 0xa1]);
}

/// all 2125 semicolon-terminated entries match, 93 are dual-codepoint, and length bound holds
///
/// `md` has no references without a semicolon and no decoder for whole strings, so the original's
/// count of such names is left out and `entity_lookup` stands in for `decode_entities`.
#[test]
fn all_2125_semicolon_terminated_entries_match_93_are_dual_codepoint_and_length_bound_holds() {
    let mut out = [0; 6];
    let (mut total, mut dual_count, mut expanded_count) = (0, 0, 0);
    for (name, val) in entries() {
        total += 1;
        assert!(name.len() <= 31);
        assert!((1..=6).contains(&val.len()));
        let got_len = named_entity_into(name.as_bytes(), &mut out);
        assert_eq!(&out[..got_len], val.as_bytes());

        let enc = format!("&{name};");
        let (next, decoded) = entity_lookup(&enc, 0);
        assert_eq!((next, &decoded[..]), (enc.len(), val.as_bytes()));

        let chars = val.chars().count();
        assert!(chars == 1 || chars == 2);
        if chars == 2 {
            dual_count += 1;
        }
        // Only &nGt; and &nLt; expand (5 encoded bytes -> 6 UTF-8 bytes); all others are <=.
        if val.len() > enc.len() {
            assert!(name == "nGt" || name == "nLt");
            assert_eq!((enc.len(), val.len()), (5, 6));
            expanded_count += 1;
        }
    }
    assert_eq!((total, dual_count, expanded_count), (2125, 93, 2));
}
