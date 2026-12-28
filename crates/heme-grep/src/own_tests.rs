//! What the tests of bgrep do not ask.
use crate::*;

/// Blood's `trim` takes away the five spaces of ASCII. Rust's also takes these.
#[test]
fn a_config_line_keeps_spaces_that_are_not_ascii() {
    for space in ["\u{a0}", "\u{3000}", "\u{85}", "\u{2028}", "\u{b}"] {
        let line = format!("{space}-i{space}");
        let got = parse_config_bytes(format!(" \t{line}\u{c} \n").as_bytes());
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].as_str(), line);
    }
}
