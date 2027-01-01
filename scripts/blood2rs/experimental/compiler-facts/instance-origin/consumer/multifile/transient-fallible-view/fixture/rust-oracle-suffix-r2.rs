
// Separately authored oracle tests for the exact synthetic Blood input cases.
// This is appended to actual unedited generated parse_next output, never a
// replacement implementation. Runtime variants are those of the real heme-rt.
#[cfg(test)]
mod transient_fallible_view_case_oracle {
    use super::parse_next;
    use heme_rt::{OneOf2, made::{num::parse_u64, types::{Malformed, Overflow}}};
    #[derive(Clone, Copy)]
    enum Expected { Ok(u64), Malformed(u64), Overflow }
    struct Case {
        name: &'static str,
        text: &'static str,
        i: u64,
        expected: Expected,
        default_zero: u64,
        alternate: u64,
    }
    const CASES: [Case; 25] = [
    Case { name: "zero", text: "0", i: 0u64, expected: Expected::Ok(0u64), default_zero: 0u64, alternate: 0u64 },
    Case { name: "plus-zero", text: "+0", i: 1u64, expected: Expected::Ok(0u64), default_zero: 0u64, alternate: 0u64 },
    Case { name: "simple", text: "42", i: 0u64, expected: Expected::Ok(42u64), default_zero: 42u64, alternate: 42u64 },
    Case { name: "plus", text: "+42", i: 1u64, expected: Expected::Ok(42u64), default_zero: 42u64, alternate: 42u64 },
    Case { name: "max", text: "18446744073709551615", i: 0u64, expected: Expected::Ok(18446744073709551615u64), default_zero: 18446744073709551615u64, alternate: 18446744073709551615u64 },
    Case { name: "plus-max", text: "+18446744073709551615", i: 1u64, expected: Expected::Ok(18446744073709551615u64), default_zero: 18446744073709551615u64, alternate: 18446744073709551615u64 },
    Case { name: "leading-zeros", text: "0000000000000000000018446744073709551615", i: 0u64, expected: Expected::Ok(18446744073709551615u64), default_zero: 18446744073709551615u64, alternate: 18446744073709551615u64 },
    Case { name: "long-zeros", text: "0000000000000000000000000000007", i: 1u64, expected: Expected::Ok(7u64), default_zero: 7u64, alternate: 7u64 },
    Case { name: "all-zeros", text: "000000000000000000000000000000", i: 0u64, expected: Expected::Ok(0u64), default_zero: 0u64, alternate: 0u64 },
    Case { name: "empty", text: "", i: 1u64, expected: Expected::Malformed(0u64), default_zero: 0u64, alternate: 99u64 },
    Case { name: "plus-only", text: "+", i: 0u64, expected: Expected::Malformed(1u64), default_zero: 0u64, alternate: 99u64 },
    Case { name: "negative", text: "-0", i: 1u64, expected: Expected::Malformed(0u64), default_zero: 0u64, alternate: 99u64 },
    Case { name: "leading-space", text: " 1", i: 0u64, expected: Expected::Malformed(0u64), default_zero: 0u64, alternate: 99u64 },
    Case { name: "trailing-space", text: "1 ", i: 1u64, expected: Expected::Malformed(1u64), default_zero: 0u64, alternate: 99u64 },
    Case { name: "underscore", text: "1_0", i: 0u64, expected: Expected::Malformed(1u64), default_zero: 0u64, alternate: 99u64 },
    Case { name: "double-plus", text: "++1", i: 1u64, expected: Expected::Malformed(1u64), default_zero: 0u64, alternate: 99u64 },
    Case { name: "plus-bad-tail", text: "+1234567a", i: 0u64, expected: Expected::Malformed(8u64), default_zero: 0u64, alternate: 99u64 },
    Case { name: "utf8", text: "1234é5678", i: 1u64, expected: Expected::Malformed(4u64), default_zero: 0u64, alternate: 99u64 },
    Case { name: "utf8-plus", text: "+é1", i: 0u64, expected: Expected::Malformed(1u64), default_zero: 0u64, alternate: 99u64 },
    Case { name: "utf8-wide", text: "12345678é", i: 1u64, expected: Expected::Malformed(8u64), default_zero: 0u64, alternate: 99u64 },
    Case { name: "max-plus-one", text: "18446744073709551616", i: 0u64, expected: Expected::Overflow, default_zero: 0u64, alternate: 99u64 },
    Case { name: "plus-max-plus-one", text: "+18446744073709551616", i: 1u64, expected: Expected::Overflow, default_zero: 0u64, alternate: 99u64 },
    Case { name: "earlier-overflow-before-malformed", text: "99999999999999999999a", i: 0u64, expected: Expected::Overflow, default_zero: 0u64, alternate: 99u64 },
    Case { name: "malformed-before-next-overflow", text: "18446744073709551615a", i: 1u64, expected: Expected::Malformed(20u64), default_zero: 0u64, alternate: 99u64 },
    Case { name: "bad-at-nineteen", text: "1844674407370955161x", i: 0u64, expected: Expected::Malformed(19u64), default_zero: 0u64, alternate: 99u64 },
    ];
    #[test]
    fn transient_indexed_text_default_and_real_runtime_variants() {
        let main_input: Vec<String> = vec!["unused".to_owned(), "42".to_owned(), "tail".to_owned()];
        assert!(parse_next(&main_input, 0u64) == 42u64 && main_input[1] == "42");
        for c in CASES {
            let mut initial = ["before", "after", "tail"];
            let pos = (c.i + 1) as usize;
            initial[pos] = c.text;
            let args: Vec<String> = initial.iter().map(|s| (*s).to_owned()).collect();
            // Same direct source shape, checked generated argument borrow.
            assert_eq!(parse_next(&args, c.i), c.default_zero, "{}", c.name);
            // The oracle calls the actual locked runtime on the same bytes.
            let raw = parse_u64(args[pos].as_str());
            match (&raw, c.expected) {
                (Ok(found), Expected::Ok(want)) => assert_eq!(*found, want, "{}", c.name),
                (Err(OneOf2::A(Malformed { at })), Expected::Malformed(want)) => {
                    assert_eq!(*at, want, "{}", c.name);
                }
                (Err(OneOf2::B(Overflow {})), Expected::Overflow) => (),
                _ => panic!("wrong actual parse outcome: {}", c.name),
            }
            assert_eq!(raw.unwrap_or(99u64), c.alternate, "{}", c.name);
            assert_eq!(args[pos], c.text, "{}", c.name);
            assert_eq!(args[0], "before", "{}", c.name);
        }
    }
}
