//! Translated from `std.tests.unicode_ascii_bounded`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/unicode_ascii_bounded_tests.blood
#[test]
#[cfg(test)]
fn cluster_bounded_printable_ascii_shortcut_matches_strict_limit_and_unicode_boundary_semantics() {
    rt::testing::check(|| {
        assert!((*rt::CB_ASCII_MID).end == 2 && (*rt::CB_ASCII_MID).width == 1);
        assert!((*rt::CB_ASCII_CUT).end == 1 && (*rt::CB_ASCII_CUT).width == 1);
        assert!((*rt::CB_ASCII_END).end == 1 && (*rt::CB_ASCII_END).width == 1);
        assert!((*rt::CB_EMPTY).end == 3 && (*rt::CB_EMPTY).width == 0);
        // Every printable ASCII byte alone, before every ASCII byte, and before non-ASCII joiners.
        // Every printable ASCII byte alone, before every ASCII byte, and before non-ASCII joiners.
        for b0 in 32u8..127 {
            let s1: Str = rt::text::from_utf8_lossy(&[b0]);
            let c1: Cluster = rt::text::cluster_bounded(&s1, 0, 1);
            assert!(c1.end == 1 && c1.width == 1);
            let c_hi: Cluster = rt::text::cluster_bounded(&s1, 0, 99);
            assert!(c_hi.end == 1 && c_hi.width == 1);
            for b1 in 0u8..128 {
                let s2: Str = rt::text::from_utf8_lossy(&[b0, b1]);
                let c2: Cluster = rt::text::cluster_bounded(&s2, 0, 2);
                assert!(c2.end == 1 && c2.width == 1);
                let cc: Cluster = rt::text::cluster_bounded(&s2, 0, 1);
                assert!(cc.end == 1 && cc.width == 1);
            }
        }
        // Printable ASCII followed by combining mark, VS16, or Indic conjunct linker must NOT take shortcut.
        // Printable ASCII followed by combining mark, VS16, or Indic conjunct linker must NOT take shortcut.
        let e_comb: Cluster = rt::text::cluster_bounded("e\u{0301}x", 0, 4);
        assert!(e_comb.end == 3 && e_comb.width == 1);
        let sp_comb: Cluster = rt::text::cluster_bounded(" \u{0301}x", 0, 4);
        assert!(sp_comb.end == 3 && sp_comb.width == 1);
        let hash_vs16: Cluster = rt::text::cluster_bounded("#\u{FE0F}", 0, 4);
        assert!(hash_vs16.end == 4 && hash_vs16.width == 2);
        let hash_cut1: Cluster = rt::text::cluster_bounded("#\u{FE0F}", 0, 1);
        assert!(hash_cut1.end == 1 && hash_cut1.width == 1);
        let hash_cut2: Cluster = rt::text::cluster_bounded("#\u{FE0F}", 0, 2);
        assert!(hash_cut2.end == 1 && hash_cut2.width == 1);
        let a_indic: Cluster = rt::text::cluster_bounded("a\u{094D}\u{0924}", 0, 7);
        assert!(a_indic.end == 7 && a_indic.width == 1);
        let keycap: Cluster = rt::text::cluster_bounded("1\u{FE0F}\u{20E3}", 0, 7);
        assert!(keycap.end == 7 && keycap.width == 2);
        // Controls, CR/LF, DEL, and out-of-range/inverted limits stay on exact Unicode path.
        // Controls, CR/LF, DEL, and out-of-range/inverted limits stay on exact Unicode path.
        let crlf: Cluster = rt::text::cluster_bounded("\r\nx", 0, 3);
        assert!(crlf.end == 2 && crlf.width == 0);
        let cr_cut: Cluster = rt::text::cluster_bounded("\r\n", 0, 1);
        assert!(cr_cut.end == 1 && cr_cut.width == 0);
        let tab: Cluster = rt::text::cluster_bounded("\tx", 0, 2);
        assert!(tab.end == 1 && tab.width == 0);
        let del: Cluster = rt::text::cluster_bounded("\u{007F}x", 0, 2);
        assert!(del.end == 1 && del.width == 0);
        let nul: Cluster = rt::text::cluster_bounded("\u{0000}x", 0, 2);
        assert!(nul.end == 1 && nul.width == 0);
        let inv: Cluster = rt::text::cluster_bounded("abc", 3, 1);
        assert!(inv.end == 1 && inv.width == 0);
        let oob: Cluster = rt::text::cluster_bounded("abc", 9, 99);
        assert!(oob.end == 3 && oob.width == 0);
        // RI pair and ZWJ sequence unchanged.
        // RI pair and ZWJ sequence unchanged.
        let flag: Cluster = rt::text::cluster_bounded("\u{1F1FA}\u{1F1F8}", 0, 8);
        assert!(flag.end == 8 && flag.width == 2);
        let fam: Cluster = rt::text::cluster_bounded("\u{1F469}\u{200D}\u{1F680}", 0, 11);
        assert!(fam.end == 11 && fam.width == 2);
        // Match cluster_at across full printable ASCII string and mixed string.
        // Match cluster_at across full printable ASCII string and mixed string.
        let mix: Str = Str::lit("fn main() -> ! // e\u{0301} 日本語 1\u{FE0F}\u{20E3} \r\n");
        let n: u64 = mix.len() as u64;
        {
            let mut i: u64 = 0;
            loop {
                if i >= n {
                    break;
                }
                let cb: Cluster = rt::text::cluster_bounded(&mix, i, n);
                let ca: Cluster = rt::text::cluster_at(&mix, i);
                assert!(cb.end == ca.end && cb.width == ca.width);
                {
                    i = cb.end;
                    continue;
                };
            }
        };
        Ok(())
    });
}
