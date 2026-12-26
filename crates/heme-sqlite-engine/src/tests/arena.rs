use super::*;

#[test]
fn varint_len_matches_all_8_sqlite_threshold_boundaries() -> TestResult {
    assert_eq!(varint_len(0), 1);
    assert_eq!(varint_len(0x7f), 1);
    assert_eq!(varint_len(0x80), 2);
    assert_eq!(varint_len(0x3fff), 2);
    assert_eq!(varint_len(0x4000), 3);
    assert_eq!(varint_len(0x1f_ffff), 3);
    assert_eq!(varint_len(0x20_0000), 4);
    assert_eq!(varint_len(0x0fff_ffff), 4);
    assert_eq!(varint_len(0x1000_0000), 5);
    assert_eq!(varint_len(0x07_ffff_ffff), 5);
    assert_eq!(varint_len(0x08_0000_0000), 6);
    assert_eq!(varint_len(0x03ff_ffff_ffff), 6);
    assert_eq!(varint_len(0x0400_0000_0000), 7);
    assert_eq!(varint_len(0x01_ffff_ffff_ffff), 7);
    assert_eq!(varint_len(0x02_0000_0000_0000), 8);
    assert_eq!(varint_len(0x00ff_ffff_ffff_ffff), 8);
    assert_eq!(varint_len(0x0100_0000_0000_0000), 9);
    assert_eq!(varint_len(0xffff_ffff_ffff_ffff), 9);
    Ok(())
}

#[test]
fn rtrim_len_simd_boundaries_0_300_and_tab_retention() -> TestResult {
    let mut b = Bytes::new();
    b.resize(300, 32);
    for len in 0u64..301 {
        assert_eq!(rtrim_len(&(&b)[..len as usize]), 0);
    }
    for off in 0u64..300 {
        let s = &mut b[..300];
        s[off as usize] = 65;
        assert_eq!(rtrim_len(s), off + 1);
        s[off as usize] = 9;
        assert_eq!(rtrim_len(s), off + 1);
        s[off as usize] = 32;
    }
    let mut tab_sp: Vec<u8> = Vec::new();
    tab_sp.push(9);
    for _ in 0u64..128 {
        tab_sp.push(32);
    }
    assert_eq!(rtrim_len(&tab_sp), 1);
    Ok(())
}

#[test]
fn compare_text_nocase_simd_mixed_case_resume_and_nul_termination() -> TestResult {
    let mut a: Vec<u8> = Vec::new();
    let mut b: Vec<u8> = Vec::new();
    for i in 0u64..160 {
        let lo: u8 = 97 + (i % 26) as u8;
        let hi: u8 = lo - 32;
        a.push(if (i & 1) == 0 { hi } else { lo });
        b.push(if (i & 1) == 0 { lo } else { hi });
    }
    assert!(compare_text(&a, &b, Collation::NoCase) == Ordering::Equal);
    let mut n1: Vec<u8> = Vec::new();
    let mut n2: Vec<u8> = Vec::new();
    for _ in 0u64..31 {
        n1.push(97);
        n2.push(65);
    }
    n1.push(0);
    n1.push(121);
    n2.push(0);
    n2.push(122);
    assert!(compare_text(&n1, &n2, Collation::NoCase) == Ordering::Equal);
    let mut x = Bytes::new();
    let mut y = Bytes::new();
    x.resize(128, 97);
    y.resize(128, 65);
    for off in 0u64..120 {
        let sx = &mut x[..128];
        let sy = &mut y[..128];
        sx[off as usize] = 0;
        sy[off as usize] = 0;
        sx[(off + 1) as usize] = 98;
        sy[(off + 1) as usize] = 122;
        assert!(compare_text(sx, sy, Collation::NoCase) == Ordering::Equal);
        sx[off as usize] = 97;
        sy[off as usize] = 65;
        sx[(off + 1) as usize] = 97;
        sy[(off + 1) as usize] = 65;
    }
    Ok(())
}

#[test]
fn like_contains_ci_nul_300b_offsets_nul_cutoff_and_false_positive_128b_re_entry() -> TestResult {
    let mut t = Bytes::new();
    t.resize(320, 120);
    let needle: [u8; 3] = [97, 98, 99];
    for off in 0u64..317 {
        let s = &mut t[..320];
        s[off as usize] = 65;
        s[(off + 1) as usize] = 98;
        s[(off + 2) as usize] = 67;
        assert!(like_contains_ci_nul(s, &needle[..3], 97, 0x20, 99, 0x20));
        if off > 0 {
            s[(off - 1) as usize] = 0;
            assert!(!like_contains_ci_nul(s, &needle[..3], 97, 0x20, 99, 0x20));
            s[(off - 1) as usize] = 120;
        }
        s[off as usize] = 120;
        s[(off + 1) as usize] = 120;
        s[(off + 2) as usize] = 120;
    }
    let mut fp = Bytes::new();
    fp.resize(300, 97);
    let aba: [u8; 3] = [97, 98, 97];
    assert!(!like_contains_ci_nul(&fp, &aba[..3], 97, 0x20, 97, 0x20));
    let sfp = &mut fp[..300];
    sfp[280] = 66;
    assert!(like_contains_ci_nul(sfp, &aba[..3], 97, 0x20, 97, 0x20));
    Ok(())
}
