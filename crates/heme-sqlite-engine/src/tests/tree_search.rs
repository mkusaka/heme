use super::*;

pub fn w9_make_pay(len: u64, seed: u64) -> Bytes {
    let mut p = vec![0; len as usize];
    for i in 0..len {
        p[i as usize] = ((i * 37 + seed) & 0xff) as u8;
    }
    p
}

pub fn w9_build_leaf(usable: u64, keys: &[i64], lens: &[u64]) -> Result<(Bytes, u64), Error> {
    assert_eq!(keys.len() as u64, lens.len() as u64);
    let mut page = vec![0; usable as usize];
    page[0] = PAGE_LEAF_TABLE;
    store_u16_be(&mut page, 3, keys.len() as u64 as u16);
    let mut brk = usable;
    let mut cell = Bytes::new();
    for i in 0..keys.len() as u64 {
        let pay = w9_make_pay(lens[i as usize], i + 3);
        cell_body(
            NodeKind::TableLeaf,
            Some(keys[i as usize]),
            &pay,
            None,
            usable,
            &mut cell,
        )?;
        let nbyte = (cell.len() as u64).max(4u64);
        brk -= nbyte;
        copy_bytes(&mut page, brk, &cell, 0, cell.len() as u64);
        store_u16_be(&mut page, 8 + 2 * i, brk as u16);
    }
    store_u16_be(
        &mut page,
        5,
        (if brk == MAX_PAGE_SIZE { 0u64 } else { brk }) as u16,
    );
    Ok((page, brk))
}

pub fn w9_build_branch(usable: u64, keys: &[i64]) -> (Bytes, u64) {
    let mut page = vec![0; usable as usize];
    page[0] = PAGE_INTERIOR_TABLE;
    store_u16_be(&mut page, 3, keys.len() as u64 as u16);
    store_u32_be(&mut page, 8, (keys.len() as u64 + 100) as u32);
    let mut brk = usable;
    let mut vb = Bytes::new();
    for i in 0..keys.len() as u64 {
        vb.clear();
        put_varint(&mut vb, keys[i as usize] as u64);
        let nbyte = 4 + vb.len() as u64;
        brk -= nbyte;
        store_u32_be(&mut page, brk, (i + 2) as u32);
        copy_bytes(&mut page, brk + 4, &vb, 0, vb.len() as u64);
        store_u16_be(&mut page, 12 + 2 * i, brk as u16);
    }
    store_u16_be(
        &mut page,
        5,
        (if brk == MAX_PAGE_SIZE { 0u64 } else { brk }) as u16,
    );
    (page, brk)
}

#[test]
fn page_varint_fast_1_3_byte_slow_4_9_byte_and_truncated_edge_cases() -> TestResult {
    let vals = [
        0u64,
        1,
        0x7f,
        0x80,
        0x81,
        0x3fff,
        0x4000,
        0x4001,
        0x1fffff,
        0x200000,
        0x0fffffff,
        0x10000000,
        0x7fff_ffff_ffff_ffff,
        0x8000_0000_0000_0000,
        u64::MAX,
    ];
    let mut buf = Bytes::new();
    for &v in vals.iter() {
        buf.clear();
        buf.push(0xaa);
        put_varint(&mut buf, v);
        let want_end = buf.len() as u64;
        let (got, end) = page_varint(&buf, 1);
        assert!(got == v && end == want_end);
        let (sgot, send) = page_varint_slow(&buf, 1);
        assert!(sgot == v && send == want_end);
        // Truncate at every prefix shorter than the full encoding.
        for cut in 1..want_end {
            let (tv, te) = page_varint(&buf[..cut as usize], 1);
            assert!(tv == 0 && te == 0);
        }
    }
    // Empty and out-of-bounds offsets.
    let empty = Bytes::new();
    assert!(page_varint(&empty, 0) == (0, 0));
    assert!(page_varint(&empty, 5) == (0, 0));
    // 1..3-byte varints at exact end of buffer (no trailing padding bytes).
    for &v in [0u64, 0x7f, 0x80, 0x3fff, 0x4000, 0x1fffff].iter() {
        buf.clear();
        put_varint(&mut buf, v);
        let (got, end) = page_varint(&buf, 0);
        assert!(got == v && end == buf.len() as u64);
    }
    Ok(())
}

#[test]
fn tr_leaf_slot_ge_tr_branch_slot_ge_and_tr_rt_search_boundaries_and_corrupt_inputs() -> TestResult
{
    // Dense leaf (width == count - 1, zero-div path) with count >= 8.
    let mut dkeys: Vec<i64> = Vec::new();
    let mut dlens: Vec<u64> = Vec::new();
    for k in 1000i64..1040 {
        dkeys.push(k);
        dlens.push(if k == 1000 { 1 } else { 6 });
    }
    let (dpage, dcont) = w9_build_leaf(4096, &dkeys, &dlens)?;
    let g = geometry(4096, 0)?;
    let spec = layout_tree(3, TreeKind::Rowids(TableId { raw: 0 }));
    let mut check = layout_scratch();
    let dn = check_node(&dpage, pg(3), g, &spec, &mut check)?;
    assert_eq!(tr_leaf_slot_ge(&dpage, 8, dcont, 40, 999), 0);
    assert_eq!(tr_leaf_slot_ge(&dpage, 8, dcont, 40, 1000), 0);
    assert_eq!(tr_leaf_slot_ge(&dpage, 8, dcont, 40, 1025), 25);
    assert_eq!(tr_leaf_slot_ge(&dpage, 8, dcont, 40, 1039), 39);
    assert_eq!(tr_leaf_slot_ge(&dpage, 8, dcont, 40, 1040), 40);
    assert_eq!(
        tr_rowid_slot(&dpage, pg(3), g, dn, 1025, true, Probe::Key)?,
        26
    );
    assert_eq!(
        tr_rowid_slot(&dpage, pg(3), g, dn, i64::MAX, true, Probe::Key)?,
        40
    );
    assert_eq!(
        tr_rowid_slot(&dpage, pg(3), g, dn, i64::MAX, false, Probe::Key)?,
        40
    );
    // Skewed sparse leaf crossing 1B/2B/3B/4B/9B rowids + 4-byte cell at usable - 4 + gallop left & right.
    let mut skeys: Vec<i64> = Vec::new();
    let mut slens: Vec<u64> = Vec::new();
    let base_keys = [
        1i64, 2, 127, 128, 129, 200, 300, 400, 500, 600, 700, 800, 900, 1000, 16383, 16384, 16385,
        20000, 30000, 40000, 50000, 60000, 70000, 80000, 2097151, 2097152, 2097153, 5000000,
        5000001, 5000002,
    ];
    for i in 0..base_keys.len() as u64 {
        skeys.push(base_keys[i as usize]);
        // First cell placed at usable - 4 (pay_len=1, rowid=1 => 3 bytes padded to 4).
        slens.push(if i == 0 {
            1
        } else if i == 15 {
            130
        } else {
            4
        });
    }
    let (spage, scont) = w9_build_leaf(4096, &skeys, &slens)?;
    for i in 0..base_keys.len() as u64 {
        let k = base_keys[i as usize];
        assert_eq!(
            tr_leaf_slot_ge(&spage, 8, scont, base_keys.len() as u64 as u32, k),
            i as u32
        );
        assert_eq!(
            tr_leaf_slot_ge(&spage, 8, scont, base_keys.len() as u64 as u32, k - 1),
            (if i > 0 && base_keys[(i - 1) as usize] == k - 1 {
                i - 1
            } else {
                i
            }) as u32
        );
    }
    assert_eq!(
        tr_leaf_slot_ge(&spage, 8, scont, base_keys.len() as u64 as u32, 0),
        0
    );
    assert_eq!(
        tr_leaf_slot_ge(&spage, 8, scont, base_keys.len() as u64 as u32, 9999999),
        base_keys.len() as u64 as u32
    );
    // Branch page with 1B/2B/3B/4B/9B rowids (including gallop both directions and i64.MAX).
    let mut bkeys: Vec<i64> = Vec::new();
    for &k in base_keys.iter() {
        bkeys.push(k);
    }
    bkeys.push(i64::MAX - 1);
    let (bpage, bcont) = w9_build_branch(4096, &bkeys);
    for i in 0..bkeys.len() as u64 {
        let k = bkeys[i as usize];
        assert_eq!(
            tr_branch_slot_ge(&bpage, 12, bcont, bkeys.len() as u64 as u32, k),
            i as u32
        );
    }
    assert_eq!(
        tr_branch_slot_ge(&bpage, 12, bcont, bkeys.len() as u64 as u32, i64::MAX),
        bkeys.len() as u64 as u32
    );
    // Empty and small (< 8) pages.
    let (epage, econt) = w9_build_leaf(512, &[], &[])?;
    assert_eq!(tr_leaf_slot_ge(&epage, 8, econt, 0, 1), 0);
    let (tpage, tcont) = w9_build_leaf(512, &[10, 200, 20000], &[4, 4, 4])?;
    assert_eq!(tr_leaf_slot_ge(&tpage, 8, tcont, 3, 200), 1);
    assert_eq!(tr_leaf_slot_ge(&tpage, 8, tcont, 3, 20001), 3);
    // Corrupt pointers and truncated varints return NO_FRAME.
    let mut bad = Bytes::new();
    bad.extend_from_slice(&tpage);
    store_u16_be(&mut bad, 8, (tcont - 1) as u16); // off < content
    assert_eq!(tr_leaf_slot_ge(&bad, 8, tcont, 3, 10), NO_FRAME);
    store_u16_be(&mut bad, 8, 512); // off >= usable
    assert_eq!(tr_leaf_slot_ge(&bad, 8, tcont, 3, 10), NO_FRAME);
    assert_eq!(tr_leaf_slot_ge(&bad, 8, 600, 3, 10), NO_FRAME); // content > len
    let mut badb = Bytes::new();
    badb.extend_from_slice(&bpage);
    store_u16_be(&mut badb, 12, 4092); // off + 4 >= len (no room for rowid)
    assert_eq!(
        tr_branch_slot_ge(&badb, 12, bcont, bkeys.len() as u64 as u32, 1),
        NO_FRAME
    );
    // tr_rt_search boundaries.
    assert_eq!(tr_rt_search(&[], 5), 0);
    assert_eq!(tr_rt_search(&[10], 9), 0);
    assert_eq!(tr_rt_search(&[10], 10), 0);
    assert_eq!(tr_rt_search(&[10], 11), 1);
    for i in 0..base_keys.len() as u64 {
        assert_eq!(tr_rt_search(&base_keys, base_keys[i as usize]), i as u32);
    }
    assert_eq!(tr_rt_search(&base_keys, 0), 0);
    assert_eq!(
        tr_rt_search(&base_keys, 9999999),
        base_keys.len() as u64 as u32
    );
    Ok(())
}

pub fn check_slot_ge_shape(keys: &[i64]) -> Result<(), Error> {
    let mut lengths: Vec<u64> = Vec::new();
    for _ in 0..keys.len() as u64 {
        lengths.push(4);
    }
    let (leaf, leaf_content) = w9_build_leaf(4096, keys, &lengths)?;
    let (branch, branch_content) = w9_build_branch(4096, keys);
    let count = keys.len() as u64 as u32;
    for index in 0..keys.len() as u64 {
        let key = keys[index as usize];
        assert_eq!(
            tr_leaf_slot_ge(&leaf, 8, leaf_content, count, key),
            index as u32
        );
        assert_eq!(
            tr_branch_slot_ge(&branch, 12, branch_content, count, key),
            index as u32
        );
        if key > i64::MIN {
            let before = if index > 0 && keys[(index - 1) as usize] == key - 1 {
                index - 1
            } else {
                index
            };
            assert_eq!(
                tr_leaf_slot_ge(&leaf, 8, leaf_content, count, key - 1),
                before as u32
            );
            assert_eq!(
                tr_branch_slot_ge(&branch, 12, branch_content, count, key - 1),
                before as u32
            );
        }
        if key < i64::MAX {
            let after = (index + 1) as u32;
            assert_eq!(
                tr_leaf_slot_ge(&leaf, 8, leaf_content, count, key + 1),
                after
            );
            assert_eq!(
                tr_branch_slot_ge(&branch, 12, branch_content, count, key + 1),
                after
            );
        }
    }
    Ok(())
}

#[test]
fn slot_searches_find_lower_bounds_on_skewed_and_wide_varint_pages_and_reject_corrupt_branch_keys()
-> TestResult {
    // Right-side and left-side interpolation misses leaving remaining spans of 8, 9, and 24.
    for &total in [11u64, 12u64, 27u64].iter() {
        let ceiling = if total == 27 { 100000i64 } else { 10000 };
        let mut right_miss: Vec<i64> = Vec::new();
        for slot in 0..(total - 1) {
            right_miss.push((slot * 10) as i64);
        }
        right_miss.push(ceiling);
        check_slot_ge_shape(&right_miss)?;
        let mut left_miss: Vec<i64> = Vec::new();
        left_miss.push(0);
        for slot in 1..total {
            left_miss.push(ceiling - ((total - 1 - slot) * 10) as i64);
        }
        check_slot_ge_shape(&left_miss)?;
        // On span 9 (count 12), verify the seeded near-edge probe returns NO_FRAME on a corrupt pointer.
        if total == 12 {
            let (mut bad_right, right_content) = w9_build_branch(4096, &right_miss);
            store_u16_be(&mut bad_right, 12 + 2 * 5, 4092);
            assert_eq!(
                tr_branch_slot_ge(&bad_right, 12, right_content, 12, 15),
                NO_FRAME
            );
            let (mut bad_left, left_content) = w9_build_branch(4096, &left_miss);
            store_u16_be(&mut bad_left, 12 + 2 * 6, 4092);
            assert_eq!(
                tr_branch_slot_ge(&bad_left, 12, left_content, 12, 9985),
                NO_FRAME
            );
        }
    }
    // Threshold counts 7 (plain binary search) and 8 (interpolated, span 6).
    check_slot_ge_shape(&[10, 25, 40, 100, 500, 900, 1200])?;
    check_slot_ge_shape(&[10, 25, 40, 100, 500, 900, 1200, 5000])?;
    // 3-byte, 4-byte, and 5-byte varint boundaries within a 32-bit interpolation span.
    check_slot_ge_shape(&[
        0x1f_ffff,
        0x20_0000,
        0x20_0001,
        0x50_0000,
        0x0100_0000,
        0x0400_0000,
        0x0800_0000,
        0x0fff_fffe,
        0x0fff_ffff,
        0x1000_0000,
    ])?;
    // Span wider than std.u32.MAX (skips interpolation) with negative 9-byte and extreme rowids.
    check_slot_ge_shape(&[
        i64::MIN,
        -1,
        0,
        0x7f,
        0x80,
        0x3fff,
        0x4000,
        0x1f_ffff,
        0x20_0000,
        0x0fff_ffff,
        0x1000_0000,
        i64::MAX,
    ])?;
    // Single branch cell placed flush against the end of a 512-byte page (1..5-byte and 9-byte varints).
    for &key in [
        0x7fi64,
        0x3fff,
        0x1f_ffff,
        0x20_0000,
        0x0fff_ffff,
        0x1000_0000,
        -1,
    ]
    .iter()
    {
        let (page, content) = w9_build_branch(512, &[key]);
        assert_eq!(tr_branch_slot_ge(&page, 12, content, 1, key - 1), 0);
        assert_eq!(tr_branch_slot_ge(&page, 12, content, 1, key), 0);
        assert_eq!(tr_branch_slot_ge(&page, 12, content, 1, key + 1), 1);
    }
    // Overlong 4-byte varint encoding of 5 matches page_varint.
    let mut overlong = vec![0; 512];
    overlong[0] = PAGE_INTERIOR_TABLE;
    store_u16_be(&mut overlong, 3, 1);
    store_u16_be(&mut overlong, 5, 504);
    store_u16_be(&mut overlong, 12, 504);
    overlong[508] = 0x80;
    overlong[509] = 0x80;
    overlong[510] = 0x80;
    overlong[511] = 0x05;
    let (decoded_overlong, overlong_end) = page_varint(&overlong, 508);
    assert_eq!(decoded_overlong, 5);
    assert_eq!(overlong_end, 512);
    assert_eq!(tr_branch_slot_ge(&overlong, 12, 504, 1, 5), 0);
    assert_eq!(tr_branch_slot_ge(&overlong, 12, 504, 1, 6), 1);
    // Pointer below content, truncated 5-byte varint (4 bytes left), and truncated 4-byte varint (3 bytes left).
    store_u16_be(&mut overlong, 12, 503);
    assert_eq!(tr_branch_slot_ge(&overlong, 12, 504, 1, 5), NO_FRAME);
    store_u16_be(&mut overlong, 12, 504);
    overlong[508] = 0x81;
    overlong[511] = 0x80;
    assert_eq!(tr_branch_slot_ge(&overlong, 12, 504, 1, 5), NO_FRAME);
    store_u16_be(&mut overlong, 12, 505);
    overlong[509] = 0x81;
    assert_eq!(tr_branch_slot_ge(&overlong, 12, 505, 1, 5), NO_FRAME);
    Ok(())
}

#[test]
fn ne_repack_end_branchless_fast_path_and_1695_total_0() -> TestResult {
    let mut p = vec![0; 512];
    // 1-byte pay=1, 1-byte rowid=1 => body=pc+2, stop=pc+3 -> padded to pc+4 (at exact usable-4 = 508).
    p[508] = 1;
    p[509] = 1;
    assert_eq!(ne_repack_end(&p, 0, 512, true, 477, 508)?, 512);
    // 1-byte pay=5, 1-byte rowid=127 => pc+2+5 = pc+7.
    p[100] = 5;
    p[101] = 0x7f;
    assert_eq!(ne_repack_end(&p, 0, 512, true, 477, 100)?, 107);
    // 1-byte pay=5, 2-byte rowid=128 (0x81, 0x00) => pc+3+5 = pc+8.
    p[120] = 5;
    p[121] = 0x81;
    p[122] = 0x00;
    assert_eq!(ne_repack_end(&p, 0, 512, true, 477, 120)?, 128);
    // 1-byte pay=5, 3-byte rowid=16384 (0x81, 0x80, 0x00) => pc+4+5 = pc+9.
    p[140] = 5;
    p[141] = 0x81;
    p[142] = 0x80;
    p[143] = 0x00;
    assert_eq!(ne_repack_end(&p, 0, 512, true, 477, 140)?, 149);
    // 4-byte rowid fallback (0x81, 0x80, 0x80, 0x00) => pc+5+5 = pc+10.
    p[160] = 5;
    p[161] = 0x81;
    p[162] = 0x80;
    p[163] = 0x80;
    p[164] = 0x00;
    assert_eq!(ne_repack_end(&p, 0, 512, true, 477, 160)?, 170);
    // 2-byte pay=130 fallback (0x81, 0x02), rowid=1 => pc+3+130 = pc+133.
    p[200] = 0x81;
    p[201] = 0x02;
    p[202] = 1;
    assert_eq!(ne_repack_end(&p, 0, 512, true, 477, 200)?, 333);
    // total == 0 must bypass the fast path and delegate to ne_span (invalid header 0x00 proves delegation;
    // valid PAGE_LEAF_TABLE matches ne_span's exact stop).
    p[0] = 0;
    p[400] = 0;
    p[401] = 1;
    assert!(matches!(
        ne_repack_end(&p, 0, 512, true, 477, 400),
        Err(Error::Corrupt)
    ));
    p[0] = PAGE_LEAF_TABLE;
    let (_, want_stop, _) = ne_span(&p, 0, 400, 512)?;
    assert_eq!(ne_repack_end(&p, 0, 512, true, 477, 400)?, want_stop);
    // Cell spilling past usable -> Corrupt.
    p[490] = 30;
    p[491] = 1;
    assert!(matches!(
        ne_repack_end(&p, 0, 512, true, 477, 490),
        Err(Error::Corrupt)
    ));
    Ok(())
}

#[test]
fn slab_check_swap_into_alloc_kind_0_1_2_3_count_1_swap_forged_hints_and_reserved_64k() -> TestResult
{
    let g = geometry(512, 0)?;
    let spec = layout_tree(3, TreeKind::Rowids(TableId { raw: 0 }));
    let mut check = layout_scratch();
    let mut cell_buf = Bytes::new();
    let mut ref_img = Bytes::new();
    // Helper page with 3 cells: [480..512) (32B), [440..480) (40B), [400..440) (40B).
    let (p, _) = w9_build_leaf(512, &[1, 2, 3], &[30, 38, 38])?;
    let n = check_node(&p, pg(3), g, &spec, &mut check)?;
    // Case A: alloc_kind == 1 (unlink unmerged self freeblock, x = 1..3).
    // Swap slot 1 (begin=440, old_len=40) with pay=36 (cell_len=38, x=2).
    let pay36 = w9_make_pay(36, 11);
    let mut fp = empty_free_plan();
    let k = slab_check_swap_into(
        &p,
        0,
        512,
        8,
        3,
        400,
        440,
        40,
        CellSrc::Leaf(2),
        &pay36,
        38,
        &mut fp,
    )?;
    assert!(k == SWAP_DIRECT && fp.alloc_kind == 1);
    let mut got = Bytes::new();
    got.extend_from_slice(&p);
    w8_apply_swap_known(&mut got, 0, 512, n, 1, 440, false, fp, 2, &pay36)?;
    cell_body(
        NodeKind::TableLeaf,
        Some(2),
        &pay36,
        None,
        512,
        &mut cell_buf,
    )?;
    assert!(fd_image(
        &p,
        0,
        512,
        n,
        LocalEdit::Swap(1),
        &cell_buf,
        &mut ref_img
    )?);
    assert!(matches!(cmp_bytes(&got, &ref_img), Ordering::Equal));
    // Case B: alloc_kind == 2 (shrink unmerged self freeblock, x >= 4).
    // Swap slot 1 (40B) with pay=28 (cell_len=30, x=10).
    let pay28 = w9_make_pay(28, 12);
    let k2 = slab_check_swap_into(
        &p,
        0,
        512,
        8,
        3,
        400,
        440,
        40,
        CellSrc::Leaf(2),
        &pay28,
        30,
        &mut fp,
    )?;
    assert!(k2 == SWAP_DIRECT && fp.alloc_kind == 2);
    got.clear();
    got.extend_from_slice(&p);
    w8_apply_swap_known(&mut got, 0, 512, n, 1, 440, false, fp, 2, &pay28)?;
    cell_body(
        NodeKind::TableLeaf,
        Some(2),
        &pay28,
        None,
        512,
        &mut cell_buf,
    )?;
    assert!(fd_image(
        &p,
        0,
        512,
        n,
        LocalEdit::Swap(1),
        &cell_buf,
        &mut ref_img
    )?);
    assert!(matches!(cmp_bytes(&got, &ref_img), Ordering::Equal));
    // Case C: alloc_kind == 3 with fp.size == 0 (slot 2 touches content=400, grows to 50B).
    let pay48 = w9_make_pay(48, 13);
    let k3 = slab_check_swap_into(
        &p,
        0,
        512,
        8,
        3,
        400,
        400,
        40,
        CellSrc::Leaf(3),
        &pay48,
        50,
        &mut fp,
    )?;
    assert!(k3 == SWAP_DIRECT && fp.alloc_kind == 3 && fp.size == 0);
    got.clear();
    got.extend_from_slice(&p);
    w8_apply_swap_known(&mut got, 0, 512, n, 2, 400, false, fp, 3, &pay48)?;
    cell_body(
        NodeKind::TableLeaf,
        Some(3),
        &pay48,
        None,
        512,
        &mut cell_buf,
    )?;
    assert!(fd_image(
        &p,
        0,
        512,
        n,
        LocalEdit::Swap(2),
        &cell_buf,
        &mut ref_img
    )?);
    assert!(matches!(cmp_bytes(&got, &ref_img), Ordering::Equal));
    // Case D: alloc_kind == 3 with fp.size != 0 (slot 1 interior 40B, grows to 50B -> gap).
    let k4 = slab_check_swap_into(
        &p,
        0,
        512,
        8,
        3,
        400,
        440,
        40,
        CellSrc::Leaf(2),
        &pay48,
        50,
        &mut fp,
    )?;
    assert!(k4 == SWAP_DIRECT && fp.alloc_kind == 3 && fp.size == 40);
    got.clear();
    got.extend_from_slice(&p);
    w8_apply_swap_known(&mut got, 0, 512, n, 1, 440, false, fp, 2, &pay48)?;
    cell_body(
        NodeKind::TableLeaf,
        Some(2),
        &pay48,
        None,
        512,
        &mut cell_buf,
    )?;
    assert!(fd_image(
        &p,
        0,
        512,
        n,
        LocalEdit::Swap(1),
        &cell_buf,
        &mut ref_img
    )?);
    assert!(matches!(cmp_bytes(&got, &ref_img), Ordering::Equal));
    // Case E: merged self-fit (slot 0 at 480..512 merges with adjacent freeblock 440..480 -> 72B, alloc_kind == 2).
    let n_got = check_node(&got, pg(3), g, &spec, &mut check)?;
    let pay20 = w9_make_pay(20, 14);
    let k5 = slab_check_swap_into(
        &got,
        0,
        512,
        8,
        3,
        350,
        480,
        32,
        CellSrc::Leaf(1),
        &pay20,
        22,
        &mut fp,
    )?;
    assert!(k5 == SWAP_DIRECT && fp.alloc_kind == 2);
    let mut got2 = Bytes::new();
    got2.extend_from_slice(&got);
    w8_apply_swap_known(&mut got2, 0, 512, n_got, 0, 480, false, fp, 1, &pay20)?;
    cell_body(
        NodeKind::TableLeaf,
        Some(1),
        &pay20,
        None,
        512,
        &mut cell_buf,
    )?;
    assert!(fd_image(
        &got,
        0,
        512,
        n_got,
        LocalEdit::Swap(0),
        &cell_buf,
        &mut ref_img
    )?);
    assert!(matches!(cmp_bytes(&got2, &ref_img), Ordering::Equal));
    // Case E2: alloc_kind == 0 (non-adjacent earlier freeblock wins -> slab_alloc_proved shrink with put_u32_be).
    // 4 cells: 0=[480..512), 1=[450..480), 2=[410..450), 3=[380..410). Free slot 2 -> freeblock [410..450) (40B).
    let (mut p4, _) = w9_build_leaf(512, &[1, 2, 3, 4], &[30, 28, 38, 28])?;
    let n4a = check_node(&p4, pg(3), g, &spec, &mut check)?;
    let mut of4: Option<u32> = None;
    let Some(fp4) =
        slab_check_remove_counted(&p4, pg(3), g, &spec, n4a, 2, 410, 40, None, &mut of4)?
    else {
        assert!(false);
        return Ok(());
    };
    let mut io4 = SlabBytes {
        bytes: std::mem::replace(&mut p4, Bytes::new()),
        base: 0,
    };
    slab_apply(&mut io4, 0, 512, SlabOp::Remove(n4a, 2, fp4), &[])?;
    let _ = std::mem::replace(&mut p4, io4.bytes);
    let n4b = check_node(&p4, pg(3), g, &spec, &mut check)?;
    let k5b = slab_check_swap_into(
        &p4,
        0,
        512,
        8,
        3,
        380,
        480,
        32,
        CellSrc::Leaf(1),
        &pay20,
        22,
        &mut fp,
    )?;
    assert!(k5b == SWAP_DIRECT && fp.alloc_kind == 0);
    let mut p4c = Bytes::new();
    p4c.extend_from_slice(&p4);
    w8_apply_swap_known(&mut p4c, 0, 512, n4b, 0, 480, false, fp, 1, &pay20)?;
    cell_body(
        NodeKind::TableLeaf,
        Some(1),
        &pay20,
        None,
        512,
        &mut cell_buf,
    )?;
    assert!(fd_image(
        &p4,
        0,
        512,
        n4b,
        LocalEdit::Swap(0),
        &cell_buf,
        &mut ref_img
    )?);
    assert!(matches!(cmp_bytes(&p4c, &ref_img), Ordering::Equal));
    let (fnxt, fsz) = ne_fb_pair(&p4c, 410);
    assert!(fnxt == 480 && fsz == 18);
    // Case F: count == 1 swap preserves header count == 1 (after slab_reset_empty).
    let (mut p1, _) = w9_build_leaf(512, &[7], &[10])?;
    let n1 = check_node(&p1, pg(3), g, &spec, &mut check)?;
    let pay14 = w9_make_pay(14, 15);
    let k1 = slab_check_swap_into(
        &p1,
        0,
        512,
        8,
        1,
        500,
        500,
        12,
        CellSrc::Leaf(7),
        &pay14,
        16,
        &mut fp,
    )?;
    assert_eq!(k1, SWAP_DIRECT);
    w8_apply_swap_known(&mut p1, 0, 512, n1, 0, 500, false, fp, 7, &pay14)?;
    assert_eq!(load_u16_be(&p1, 3), 1);
    // Case G: frags == 58 with x == 2 -> cannot unlink small, falls back to gap (alloc_kind == 3).
    let mut pf58 = vec![0; 512];
    pf58[0] = PAGE_LEAF_TABLE;
    store_u16_be(&mut pf58, 3, 2);
    store_u16_be(&mut pf58, 5, 300);
    pf58[7] = 58;
    store_u16_be(&mut pf58, 8, 300);
    store_u16_be(&mut pf58, 10, 400);
    assert_eq!(
        slab_check_swap_into(
            &pf58,
            0,
            512,
            8,
            2,
            300,
            400,
            40,
            CellSrc::Leaf(2),
            &pay36,
            38,
            &mut fp
        )?,
        SWAP_DIRECT
    );
    assert_eq!(fp.alloc_kind, 3);
    // Case H: Forged FreePlan hints rejected with Err(.Corrupt).
    let mut forged = Bytes::new();
    forged.extend_from_slice(&p);
    assert!(matches!(
        w8_apply_swap_known(
            &mut forged,
            0,
            512,
            n,
            1,
            440,
            false,
            FreePlan {
                link: 1,
                first: 440,
                after: 0,
                size: 40,
                frags: 0,
                write_frags: false,
                alloc_kind: 4
            },
            2,
            &pay36
        ),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        w8_apply_swap_known(
            &mut forged,
            0,
            512,
            n,
            1,
            440,
            false,
            FreePlan {
                link: 1,
                first: 440,
                after: 0,
                size: 40,
                frags: 58,
                write_frags: true,
                alloc_kind: 1
            },
            2,
            &pay36
        ),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        w8_apply_swap_known(
            &mut forged,
            0,
            512,
            n,
            1,
            440,
            false,
            FreePlan {
                link: 2,
                first: 440,
                after: 0,
                size: 40,
                frags: 0,
                write_frags: false,
                alloc_kind: 1
            },
            2,
            &pay36
        ),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        w8_apply_swap_known(
            &mut forged,
            0,
            512,
            n,
            1,
            440,
            false,
            FreePlan {
                link: 440,
                first: 440,
                after: 0,
                size: 40,
                frags: 0,
                write_frags: false,
                alloc_kind: 1
            },
            2,
            &pay36
        ),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        w8_apply_swap_known(
            &mut forged,
            0,
            512,
            n,
            1,
            440,
            false,
            FreePlan {
                link: 1,
                first: 440,
                after: 0,
                size: 40,
                frags: 0,
                write_frags: false,
                alloc_kind: 2
            },
            2,
            &pay36
        ),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        w8_apply_swap_known(
            &mut forged,
            0,
            512,
            n,
            1,
            440,
            false,
            FreePlan {
                link: 0,
                first: 50,
                after: 0,
                size: 0,
                frags: 0,
                write_frags: false,
                alloc_kind: 3
            },
            2,
            &pay48
        ),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        w8_apply_swap_known(
            &mut forged,
            0,
            512,
            n,
            1,
            440,
            false,
            FreePlan {
                link: 0,
                first: 400,
                after: 0,
                size: 0,
                frags: 61,
                write_frags: true,
                alloc_kind: 3
            },
            2,
            &pay20
        ),
        Err(Error::Corrupt)
    ));
    // Case I: Reserved space (usable = 480) + 65,536-byte page (content == 0).
    let gr = geometry(512, 32)?;
    let mut pr = vec![0; 512];
    pr[0] = PAGE_LEAF_TABLE;
    store_u16_be(&mut pr, 3, 2);
    store_u16_be(&mut pr, 5, 420);
    store_u16_be(&mut pr, 8, 420);
    store_u16_be(&mut pr, 10, 450);
    pr[420] = 28;
    pr[421] = 1;
    pr[450] = 28;
    pr[451] = 2;
    let nr = check_node(&pr, pg(3), gr, &spec, &mut check)?;
    let p20 = w9_make_pay(20, 1);
    let kr = slab_check_swap_into(
        &pr,
        0,
        480,
        8,
        2,
        420,
        450,
        30,
        CellSrc::Leaf(2),
        &p20,
        22,
        &mut fp,
    )?;
    assert!(kr == SWAP_DIRECT && fp.alloc_kind == 2);
    let mut pr2 = Bytes::new();
    pr2.extend_from_slice(&pr);
    w8_apply_swap_known(&mut pr2, 0, 480, nr, 1, 450, false, fp, 2, &p20)?;
    cell_body(NodeKind::TableLeaf, Some(2), &p20, None, 480, &mut cell_buf)?;
    assert!(fd_image(
        &pr,
        0,
        480,
        nr,
        LocalEdit::Swap(1),
        &cell_buf,
        &mut ref_img
    )?);
    assert!(matches!(
        cmp_bytes(&pr2[..480], &ref_img[..480]),
        Ordering::Equal
    ));
    let g64 = geometry(65536, 0)?;
    let mut p64 = vec![0; 65536];
    p64[0] = PAGE_LEAF_TABLE;
    store_u16_be(&mut p64, 3, 2);
    store_u16_be(&mut p64, 5, 65496);
    store_u16_be(&mut p64, 8, 65496);
    store_u16_be(&mut p64, 10, 65516);
    p64[65496] = 18;
    p64[65497] = 1;
    p64[65516] = 18;
    p64[65517] = 2;
    let n64 = check_node(&p64, pg(3), g64, &spec, &mut check)?;
    let p10 = w9_make_pay(10, 2);
    let k64 = slab_check_swap_into(
        &p64,
        0,
        65536,
        8,
        2,
        65496,
        65516,
        20,
        CellSrc::Leaf(2),
        &p10,
        12,
        &mut fp,
    )?;
    assert!(k64 == SWAP_DIRECT && fp.alloc_kind == 2);
    let mut p64b = Bytes::new();
    p64b.extend_from_slice(&p64);
    w8_apply_swap_known(&mut p64b, 0, 65536, n64, 1, 65516, false, fp, 2, &p10)?;
    cell_body(
        NodeKind::TableLeaf,
        Some(2),
        &p10,
        None,
        65536,
        &mut cell_buf,
    )?;
    assert!(fd_image(
        &p64,
        0,
        65536,
        n64,
        LocalEdit::Swap(1),
        &cell_buf,
        &mut ref_img
    )?);
    assert!(matches!(cmp_bytes(&p64b, &ref_img), Ordering::Equal));
    Ok(())
}

#[test]
fn slab_check_remove_counted_known_free_path_matches_exact_walk_across_multi_freeblock_page()
-> TestResult {
    let g = geometry(512, 0)?;
    let spec = layout_tree(3, TreeKind::Rowids(TableId { raw: 0 }));
    let mut check = layout_scratch();
    let (mut p, _) = w9_build_leaf(512, &[1, 2, 3, 4, 5, 6], &[10, 10, 10, 10, 10, 10])?;
    // Remove slot 1 (488..500) and slot 3 (464..476) first to create 2 disjoint freeblocks.
    let n0 = check_node(&p, pg(3), g, &spec, &mut check)?;
    let mut of0: Option<u32> = None;
    let Some(fp0) = slab_check_remove_counted(&p, pg(3), g, &spec, n0, 1, 488, 12, None, &mut of0)?
    else {
        assert!(false);
        return Ok(());
    };
    let mut io = SlabBytes {
        bytes: std::mem::replace(&mut p, Bytes::new()),
        base: 0,
    };
    slab_apply(&mut io, 0, 512, SlabOp::Remove(n0, 1, fp0), &[])?;
    let _ = std::mem::replace(&mut p, io.bytes);
    let n1 = check_node(&p, pg(3), g, &spec, &mut check)?;
    let exact1 = w8_exact_free(&p, 0, n1);
    assert!(of0 == Some(exact1));
    // Remove slot 2 (now at 464..476) using known_free vs .None.
    let mut of_known: Option<u32> = None;
    let mut of_none: Option<u32> = None;
    let Some(fp_k) = slab_check_remove_counted(
        &p,
        pg(3),
        g,
        &spec,
        n1,
        2,
        464,
        12,
        Some(exact1),
        &mut of_known,
    )?
    else {
        assert!(false);
        return Ok(());
    };
    let Some(fp_n) =
        slab_check_remove_counted(&p, pg(3), g, &spec, n1, 2, 464, 12, None, &mut of_none)?
    else {
        assert!(false);
        return Ok(());
    };
    assert!(of_known == of_none);
    assert!(
        fp_k.link == fp_n.link
            && fp_k.first == fp_n.first
            && fp_k.after == fp_n.after
            && fp_k.size == fp_n.size
    );
    Ok(())
}

#[test]
fn compact_leafcache_root_separator_cache_eviction_savepoints_and_fast_paths_0_parity() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let a = w8_open("/w9_fast", true)?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = w8_open("/w9_slow", false)?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let _ = a.exec(
            "PRAGMA page_size=512; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, pad TEXT)",
        )?;
        let _ = b.exec(
            "PRAGMA page_size=512; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, pad TEXT)",
        )?;
        let _ = a.exec("PRAGMA cache_size=4")?;
        let _ = b.exec("PRAGMA cache_size=4")?;
        // Out-of-order inserts exercising tr_rowid_hit hoisted edit_memo + tr_local_leaf head==0 fast path + splits.
        let _ = a.exec("BEGIN")?;
        let _ = b.exec("BEGIN")?;
        for i in 0..240i64 {
            let k = ((i * 73) % 240) + 1;
            let pa = if (i & 3) == 0 {
                own_bytes(b"abcdefghijklmnopqrstuvwx")
            } else {
                own_bytes(b"xy")
            };
            let pb = if (i & 3) == 0 {
                own_bytes(b"abcdefghijklmnopqrstuvwx")
            } else {
                own_bytes(b"xy")
            };
            w8_exec_args(
                a,
                "INSERT INTO t VALUES(?, ?, ?)",
                &[OwnedVal::Int(k), OwnedVal::Int(i * 11), OwnedVal::Text(pa)],
            )?;
            w8_exec_args(
                b,
                "INSERT INTO t VALUES(?, ?, ?)",
                &[OwnedVal::Int(k), OwnedVal::Int(i * 11), OwnedVal::Text(pb)],
            )?;
        }
        // Duplicate key rejected cleanly on both.
        assert!(!w8_try_args(
            a,
            "INSERT INTO t VALUES(?, ?, ?)",
            &[
                OwnedVal::Int(42),
                OwnedVal::Int(0),
                OwnedVal::Text(own_bytes(b"dup"))
            ]
        )?);
        assert!(!w8_try_args(
            b,
            "INSERT INTO t VALUES(?, ?, ?)",
            &[
                OwnedVal::Int(42),
                OwnedVal::Int(0),
                OwnedVal::Text(own_bytes(b"dup"))
            ]
        )?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_same(
            a,
            b,
            "SELECT count(*) || ':' || coalesce(sum(id), 0) || ':' || coalesce(sum(v), 0) FROM t"
        )?);
        // Updates & deletes across multi-level tree populate rt_* on fast, NOT on slow.
        let _ = a.exec("BEGIN")?;
        let _ = b.exec("BEGIN")?;
        for i in 1..120i64 {
            let k = ((i * 29) % 240) + 1;
            let nv = if (i & 1) == 0 { i * 100000 } else { i };
            w8_exec_args(
                a,
                "UPDATE t SET v = ? WHERE id = ?",
                &[OwnedVal::Int(nv), OwnedVal::Int(k)],
            )?;
            w8_exec_args(
                b,
                "UPDATE t SET v = ? WHERE id = ?",
                &[OwnedVal::Int(nv), OwnedVal::Int(k)],
            )?;
        }
        assert!(a.session.tree.rt_gen != 0 && !a.session.tree.rt_keys.is_empty());
        assert!(b.session.tree.rt_gen == 0 && b.session.tree.lc_entries.is_empty());
        // Nested savepoints: rollback discards edits and invalidates/re-syncs cache safely.
        let _ = a.exec("SAVEPOINT s1")?;
        let _ = b.exec("SAVEPOINT s1")?;
        for i in 1..40i64 {
            let k = i * 5;
            w8_exec_args(a, "DELETE FROM t WHERE id = ?", &[OwnedVal::Int(k)])?;
            w8_exec_args(b, "DELETE FROM t WHERE id = ?", &[OwnedVal::Int(k)])?;
        }
        let _ = a.exec("SAVEPOINT s2")?;
        let _ = b.exec("SAVEPOINT s2")?;
        w8_exec_args(
            a,
            "UPDATE t SET v = ? WHERE id = ?",
            &[OwnedVal::Int(-999), OwnedVal::Int(1)],
        )?;
        w8_exec_args(
            b,
            "UPDATE t SET v = ? WHERE id = ?",
            &[OwnedVal::Int(-999), OwnedVal::Int(1)],
        )?;
        let _ = a.exec("ROLLBACK TO s2")?;
        let _ = b.exec("ROLLBACK TO s2")?;
        assert!(fd_same(
            a,
            b,
            "SELECT count(*) || ':' || coalesce(sum(id), 0) || ':' || coalesce(sum(v), 0) FROM t"
        )?);
        let _ = a.exec("RELEASE s1")?;
        let _ = b.exec("RELEASE s1")?;
        // Grow past root split to force rt_gen invalidation.
        for i in 241..340i64 {
            w8_exec_args(
                a,
                "INSERT INTO t VALUES(?, ?, ?)",
                &[
                    OwnedVal::Int(i),
                    OwnedVal::Int(i * 3),
                    OwnedVal::Text(own_bytes(b"grow_payload_123456")),
                ],
            )?;
            w8_exec_args(
                b,
                "INSERT INTO t VALUES(?, ?, ?)",
                &[
                    OwnedVal::Int(i),
                    OwnedVal::Int(i * 3),
                    OwnedVal::Text(own_bytes(b"grow_payload_123456")),
                ],
            )?;
        }
        let _ = a.exec("UPDATE t SET v = 777 WHERE id = 300")?;
        let _ = b.exec("UPDATE t SET v = 777 WHERE id = 300")?;
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_same(
            a,
            b,
            "SELECT count(*) || ':' || coalesce(sum(id), 0) || ':' || coalesce(sum(v), 0) FROM t"
        )?);
        assert!(fd_ok(a)? && fd_ok(b)?);
        // Explicit tr_lc_drop clears rt_gen when root matches.
        let r_raw = a.session.tree.rt_root;
        if r_raw != 0 {
            a.session.tree.rt_gen = 1;
            a.session.tree.lc_gen = 1;
            {
                let mutation = a.session.pager.mutation;
                tr_lc_drop(&mut a.session.tree, PageId { raw: r_raw }, mutation)
            };
            assert_eq!(a.session.tree.rt_gen, 0);
        };
        Ok(())
    }
}

// ---- zero-copy index/clustered key comparison & slot search parity tests ----
pub fn w9_rec_spec(terms: &[SortTerm], nslots: u64) -> TreeSpec {
    let mut slots: Vec<Field> = Vec::new();
    for i in 0..nslots {
        slots.push(Field::Column(ColumnId { raw: i as u32 }));
    }
    let mut order: Vec<SortTerm> = Vec::new();
    for &t in terms.iter() {
        order.push(t);
    }
    TreeSpec {
        id: TreeId { raw: 9 },
        root: pg(2),
        kind: TreeKind::Clustered(TableId { raw: 0 }),
        slots,
        order,
        unique: UniquePrefix::None,
        partial: None,
    }
}

pub fn w9_encode_vals(vals: &[OwnedVal]) -> Result<Bytes, Error> {
    let mut out = Bytes::new();
    put_record(vals, 0, &[], &mut out)?;
    Ok(out)
}

pub fn w9_ord_code(o: Ordering) -> i8 {
    match o {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

pub fn w9_err_code(e: Error) -> i8 {
    if matches!(e, Error::Corrupt) {
        10
    } else if matches!(e, Error::Unsupported) {
        11
    } else {
        12
    }
}

pub fn w9_assert_cmp_parity(spec: &TreeSpec, left: &[u8], right: &[u8], terms: u32) {
    let mut lrec = rec_new();
    let mut rrec = rec_new();
    let ref_res = compare_split_slow(spec, left, right, terms, &mut lrec, &mut rrec);
    let fast_res = compare_split(spec, left, right, terms, &mut lrec, &mut rrec);
    let ref_code = match ref_res {
        Ok(o) => w9_ord_code(o),
        Err(e) => w9_err_code(e),
    };
    let fast_code = match fast_res {
        Ok(o) => w9_ord_code(o),
        Err(e) => w9_err_code(e),
    };
    assert_eq!(ref_code, fast_code);
    let probe = key_probe_new(spec, right, terms);
    let kp = compare_probe_local(&probe, left, right);
    if kp != KP_FALLBACK {
        assert_eq!(kp, ref_code);
    }
}

pub fn w9_raw_rec(raw: &[u8]) -> Bytes {
    let mut b = Bytes::new();
    b.extend_from_slice(raw);
    b
}

#[test]
fn zero_copy_comparator_parity_across_all_serial_types_and_int_vs_real_edges() -> TestResult {
    // Serial 0: NULL
    // Serial 8/9: 0 and 1 constants
    // Explicit 1-byte ints carrying 0 and 1 (non-canonical serial 1)
    // Serial 1..6: 1/2/3/4/6/8-byte signed ints
    // Serial 7: IEEE-754 f64 edges
    // TEXT (odd >= 13) and BLOB (even >= 12)
    // Reserved serials 10 and 11
    // Truncated / corrupt records
    let cands: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Null])?,
        w9_encode_vals(&[OwnedVal::Int(0)])?,
        w9_encode_vals(&[OwnedVal::Int(1)])?,
        w9_raw_rec(&[2, 1, 0]),
        w9_raw_rec(&[2, 1, 1]),
        w9_encode_vals(&[OwnedVal::Int(-128)])?,
        w9_encode_vals(&[OwnedVal::Int(127)])?,
        w9_encode_vals(&[OwnedVal::Int(-32768)])?,
        w9_encode_vals(&[OwnedVal::Int(32767)])?,
        w9_encode_vals(&[OwnedVal::Int(-8_388_608)])?,
        w9_encode_vals(&[OwnedVal::Int(8_388_607)])?,
        w9_encode_vals(&[OwnedVal::Int(-2_147_483_648)])?,
        w9_encode_vals(&[OwnedVal::Int(2_147_483_647)])?,
        w9_encode_vals(&[OwnedVal::Int(-140_737_488_355_328)])?,
        w9_encode_vals(&[OwnedVal::Int(140_737_488_355_327)])?,
        w9_encode_vals(&[OwnedVal::Int(i64::MIN)])?,
        w9_encode_vals(&[OwnedVal::Int(i64::MAX)])?,
        w9_encode_vals(&[OwnedVal::Int(9_007_199_254_740_991)])?,
        w9_encode_vals(&[OwnedVal::Int(9_007_199_254_740_992)])?,
        w9_encode_vals(&[OwnedVal::Int(9_007_199_254_740_993)])?,
        w9_encode_vals(&[OwnedVal::Int(-9_007_199_254_740_993)])?,
        w9_encode_vals(&[OwnedVal::Real(0.0)])?,
        w9_encode_vals(&[OwnedVal::Real(-0.0)])?,
        w9_encode_vals(&[OwnedVal::Real(1.0)])?,
        w9_encode_vals(&[OwnedVal::Real(f64::from_bits(1.0f64.to_bits() + 1))])?,
        w9_encode_vals(&[OwnedVal::Real(-1.5)])?,
        w9_encode_vals(&[OwnedVal::Real(9007199254740992.0)])?,
        w9_encode_vals(&[OwnedVal::Real(-9223372036854775808.0)])?,
        w9_encode_vals(&[OwnedVal::Real(-1.0e20)])?,
        w9_encode_vals(&[OwnedVal::Real(9223372036854775808.0)])?,
        w9_encode_vals(&[OwnedVal::Real(9223372036854774784.0)])?,
        w9_encode_vals(&[OwnedVal::Real(f64::INFINITY)])?,
        w9_encode_vals(&[OwnedVal::Real(-f64::INFINITY)])?,
        w9_encode_vals(&[OwnedVal::Real(f64::from_bits(0x7ff8_0000_0000_0000))])?,
        w9_encode_vals(&[OwnedVal::Real(f64::from_bits(0xfff8_0000_0000_0001))])?,
        w9_encode_vals(&[OwnedVal::Text(Vec::new())])?,
        w9_encode_vals(&[OwnedVal::Text(b"a".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"Z".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"0123456789abcdef".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(tt_text(1, 70))])?,
        w9_encode_vals(&[OwnedVal::Blob(Vec::new())])?,
        w9_encode_vals(&[OwnedVal::Blob(vec![0])])?,
        w9_encode_vals(&[OwnedVal::Blob(b"a".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Blob(tt_text(2, 70))])?,
        w9_raw_rec(&[2, 10]),
        w9_raw_rec(&[2, 11]),
        w9_raw_rec(&[]),
        w9_raw_rec(&[0]),
        w9_raw_rec(&[5, 1, 2]),
        w9_raw_rec(&[2, 4, 1, 2]),
        w9_raw_rec(&[2, 1, 7, 9]),
        w9_raw_rec(&[2, 0x81]),
    ];
    let colls: &[Collation] = &[Collation::Binary, Collation::NoCase, Collation::RTrim];
    let dirs: &[Direction] = &[Direction::Asc, Direction::Desc];
    for &c in colls.iter() {
        for &d in dirs.iter() {
            let spec = w9_rec_spec(
                &[SortTerm {
                    field: 0,
                    coll: c,
                    direction: d,
                }],
                1,
            );
            for i in 0..cands.len() as u64 {
                for j in 0..cands.len() as u64 {
                    w9_assert_cmp_parity(&spec, &cands[i as usize], &cands[j as usize], 1);
                }
            }
        }
    }
    // Verify specific exact SQLite int-vs-real & NaN outcomes explicitly.
    let asc = w9_rec_spec(
        &[SortTerm {
            field: 0,
            coll: Collation::Binary,
            direction: Direction::Asc,
        }],
        1,
    );
    let mut lr = rec_new();
    let mut rr = rec_new();
    let r_null = w9_encode_vals(&[OwnedVal::Null])?;
    let r_nan = w9_encode_vals(&[OwnedVal::Real(f64::from_bits(0x7ff8_0000_0000_0000))])?;
    let r_zero = w9_encode_vals(&[OwnedVal::Int(0)])?;
    let r_nzero = w9_encode_vals(&[OwnedVal::Real(-0.0)])?;
    let r_p53 = w9_encode_vals(&[OwnedVal::Int(9_007_199_254_740_992)])?;
    let r_p53_1 = w9_encode_vals(&[OwnedVal::Int(9_007_199_254_740_993)])?;
    let r_fp53 = w9_encode_vals(&[OwnedVal::Real(9007199254740992.0)])?;
    let r_imax = w9_encode_vals(&[OwnedVal::Int(i64::MAX)])?;
    let r_f2_63 = w9_encode_vals(&[OwnedVal::Real(9223372036854775808.0)])?;
    let r_fmax = w9_encode_vals(&[OwnedVal::Real(9223372036854774784.0)])?;
    let r_imin = w9_encode_vals(&[OwnedVal::Int(i64::MIN)])?;
    let r_fmin = w9_encode_vals(&[OwnedVal::Real(-9223372036854775808.0)])?;
    assert!(matches!(
        compare_split(&asc, &r_nan, &r_null, 1, &mut lr, &mut rr)?,
        Ordering::Equal
    ));
    assert!(matches!(
        compare_split(&asc, &r_zero, &r_nzero, 1, &mut lr, &mut rr)?,
        Ordering::Equal
    ));
    assert!(matches!(
        compare_split(&asc, &r_p53, &r_fp53, 1, &mut lr, &mut rr)?,
        Ordering::Equal
    ));
    assert!(matches!(
        compare_split(&asc, &r_p53_1, &r_fp53, 1, &mut lr, &mut rr)?,
        Ordering::Greater
    ));
    assert!(matches!(
        compare_split(&asc, &r_imax, &r_f2_63, 1, &mut lr, &mut rr)?,
        Ordering::Less
    ));
    assert!(matches!(
        compare_split(&asc, &r_imax, &r_fmax, 1, &mut lr, &mut rr)?,
        Ordering::Greater
    ));
    assert!(matches!(
        compare_split(&asc, &r_imin, &r_fmin, 1, &mut lr, &mut rr)?,
        Ordering::Equal
    ));
    Ok(())
}

#[test]
fn zero_copy_comparator_collations_across_lengths_0_40_boundaries_nul_and_rtrim() -> TestResult {
    let mut strs: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Text(Vec::new())])?,
        w9_encode_vals(&[OwnedVal::Text(b"@".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"A".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"Z".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"[".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"`".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"a".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"z".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"{".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(vec![0x80, 0xc3, 0x89, 0xff])])?,
        w9_encode_vals(&[OwnedVal::Text(vec![0x80, 0xc3, 0xa9, 0xff])])?,
        w9_encode_vals(&[OwnedVal::Text(b"a\x00".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"a\x00A".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"a\x00z".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"a\x00AZ".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"01234567\x00A".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"01234567\x00z".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"abc".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"abc   ".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"abc\t".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"abc\x00".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"abc\t  ".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"   ".to_vec())])?,
    ];
    for n in 0..41u64 {
        let mut up: Vec<u8> = Vec::new();
        let mut lo: Vec<u8> = Vec::new();
        for k in 0..n {
            let ch = (65 + (k % 26)) as u8;
            up.push(ch);
            lo.push(ch + 32);
        }
        strs.push(w9_encode_vals(&[OwnedVal::Text(up)])?);
        strs.push(w9_encode_vals(&[OwnedVal::Text(lo)])?);
    }
    for &c in [Collation::Binary, Collation::NoCase, Collation::RTrim].iter() {
        for &d in [Direction::Asc, Direction::Desc].iter() {
            let spec = w9_rec_spec(
                &[SortTerm {
                    field: 0,
                    coll: c,
                    direction: d,
                }],
                1,
            );
            for i in 0..strs.len() as u64 {
                for j in 0..strs.len() as u64 {
                    w9_assert_cmp_parity(&spec, &strs[i as usize], &strs[j as usize], 1);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn zero_copy_comparator_composite_repeated_column_trailing_payload_and_8_term_fallback()
-> TestResult {
    // 2-col, 3-col, 4-col composite with mixed collations & directions + trailing non-PK columns.
    let spec4 = w9_rec_spec(
        &[
            SortTerm {
                field: 0,
                coll: Collation::NoCase,
                direction: Direction::Asc,
            },
            SortTerm {
                field: 1,
                coll: Collation::Binary,
                direction: Direction::Desc,
            },
            SortTerm {
                field: 2,
                coll: Collation::RTrim,
                direction: Direction::Asc,
            },
            SortTerm {
                field: 3,
                coll: Collation::Binary,
                direction: Direction::Asc,
            },
        ],
        10,
    );
    let r1 = w9_encode_vals(&[
        OwnedVal::Text(b"Alpha".to_vec()),
        OwnedVal::Int(10),
        OwnedVal::Text(b"x  ".to_vec()),
        OwnedVal::Int(1),
        OwnedVal::Text(b"trail1".to_vec()),
        OwnedVal::Int(99),
    ])?;
    let r2 = w9_encode_vals(&[
        OwnedVal::Text(b"alpha".to_vec()),
        OwnedVal::Int(10),
        OwnedVal::Text(b"x".to_vec()),
        OwnedVal::Int(2),
        OwnedVal::Text(b"trail2".to_vec()),
        OwnedVal::Null,
    ])?;
    let r3 = w9_encode_vals(&[
        OwnedVal::Text(b"alpha".to_vec()),
        OwnedVal::Int(9),
        OwnedVal::Text(b"z".to_vec()),
        OwnedVal::Int(0),
    ])?;
    for &terms in [1u32, 2u32, 3u32, 4u32].iter() {
        w9_assert_cmp_parity(&spec4, &r1, &r2, terms);
        w9_assert_cmp_parity(&spec4, &r2, &r1, terms);
        w9_assert_cmp_parity(&spec4, &r1, &r3, terms);
    }
    // Trailing non-PK column with reserved serial 10 must fall back and report Unsupported.
    let bad_trail = w9_raw_rec(&[3, 8, 10]);
    let good_pk = w9_encode_vals(&[OwnedVal::Int(0), OwnedVal::Int(5)])?;
    let spec1 = w9_rec_spec(
        &[SortTerm {
            field: 0,
            coll: Collation::Binary,
            direction: Direction::Asc,
        }],
        2,
    );
    w9_assert_cmp_parity(&spec1, &bad_trail, &good_pk, 1);
    let mut lr = rec_new();
    let mut rr = rec_new();
    assert!(
        (match 'try_1: {
            match compare_split(&spec1, &bad_trail, &good_pk, 1, &mut lr, &mut rr) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Unsupported),
        })
    );
    // Repeated column with different collations & directions (non-sequential field mapping).
    let rep_spec = w9_rec_spec(
        &[
            SortTerm {
                field: 0,
                coll: Collation::NoCase,
                direction: Direction::Asc,
            },
            SortTerm {
                field: 0,
                coll: Collation::Binary,
                direction: Direction::Desc,
            },
        ],
        2,
    );
    let ra = w9_encode_vals(&[OwnedVal::Text(b"AbC".to_vec()), OwnedVal::Int(1)])?;
    let rb = w9_encode_vals(&[OwnedVal::Text(b"abc".to_vec()), OwnedVal::Int(2)])?;
    w9_assert_cmp_parity(&rep_spec, &ra, &rb, 2);
    w9_assert_cmp_parity(&rep_spec, &rb, &ra, 2);
    // "AbC" == "abc" under NOCASE; "AbC" < "abc" under BINARY -> flipped to Greater under DESC.
    assert!(matches!(
        compare_split(&rep_spec, &ra, &rb, 2, &mut lr, &mut rr)?,
        Ordering::Greater
    ));
    // Out-of-order fields [1, 0].
    let ooo_spec = w9_rec_spec(
        &[
            SortTerm {
                field: 1,
                coll: Collation::Binary,
                direction: Direction::Asc,
            },
            SortTerm {
                field: 0,
                coll: Collation::Binary,
                direction: Direction::Asc,
            },
        ],
        2,
    );
    w9_assert_cmp_parity(&ooo_spec, &ra, &rb, 2);
    // 9-term composite (> KP_MAX_TERMS = 8) falls back cleanly.
    let mut t9: Vec<SortTerm> = Vec::new();
    let mut v9a: Vec<OwnedVal> = Vec::new();
    let mut v9b: Vec<OwnedVal> = Vec::new();
    for i in 0..9u32 {
        t9.push(SortTerm {
            field: i,
            coll: Collation::Binary,
            direction: Direction::Asc,
        });
        v9a.push(OwnedVal::Int(i as i64));
        v9b.push(OwnedVal::Int(if i == 8 { 99 } else { i as i64 }));
    }
    let spec9 = w9_rec_spec(&t9, 9);
    let rec9a = w9_encode_vals(&v9a)?;
    let rec9b = w9_encode_vals(&v9b)?;
    assert!(!key_probe_new(&spec9, &rec9b, 9).valid);
    w9_assert_cmp_parity(&spec9, &rec9a, &rec9b, 9);
    assert!(matches!(
        compare_split(&spec9, &rec9a, &rec9b, 9, &mut lr, &mut rr)?,
        Ordering::Less
    ));
    Ok(())
}

#[test]
fn index_tree_4_frame_eviction_overflow_leaf_branch_keys_mixed_serials_and_remove_exact()
-> TestResult {
    {
        let tmp = TempDir::with_prefix("w9-idx-evict")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        // 512-byte pages: max_local for index is (512-12)*64/255 - 23 = 102 bytes.
        let img = tt_image(512, 0, &[PAGE_LEAF_INDEX], 0)?;
        let p = tt_open(dir, "db", &img, 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let spec = TreeSpec {
            id: TreeId { raw: 1 },
            root: pg(2),
            kind: TreeKind::Secondary(IndexId { raw: 0 }),
            slots: vec![Field::Column(ColumnId { raw: 0 }), Field::Rowid],
            order: vec![
                SortTerm {
                    field: 0,
                    coll: Collation::NoCase,
                    direction: Direction::Asc,
                },
                SortTerm {
                    field: 1,
                    coll: Collation::Binary,
                    direction: Direction::Asc,
                },
            ],
            unique: UniquePrefix::None,
            partial: None,
        };
        let mut w = tree_work();
        begin(p, Transaction::Explicit)?;
        // Mix short (1-byte serial), 2-byte serial (len 70), overflow (len 260), NULL, INT, REAL, BLOB.
        let mut keys: Vec<Bytes> = Vec::new();
        for i in 0..80i64 {
            let k = (i * 37) % 80;
            let val = if (k % 7) == 0 {
                OwnedVal::Text(tt_text(k as u64, 260))
            } else if (k % 7) == 1 {
                OwnedVal::Text(tt_text(k as u64, 70))
            } else if (k % 7) == 2 {
                OwnedVal::Null
            } else if (k % 7) == 3 {
                OwnedVal::Int(k * 1000 - 40000)
            } else if (k % 7) == 4 {
                OwnedVal::Real(k as f64 + 0.25)
            } else if (k % 7) == 5 {
                OwnedVal::Blob(tt_text(k as u64, 12))
            } else {
                OwnedVal::Text(tt_text(k as u64, 10))
            };
            let rec = w9_encode_vals(&[val, OwnedVal::Int(k)])?;
            change_cell(p, &spec, Change::Add(Key::Record(&rec, 2), &rec), &mut w)?;
            keys.push(rec);
        }
        // Collation-equal stranger must fail tr_remove_exact_in with Corrupt without deleting the entry.
        let orig = w9_encode_vals(&[OwnedVal::Text(own_bytes(b"HelloKey")), OwnedVal::Int(999)])?;
        let stranger =
            w9_encode_vals(&[OwnedVal::Text(own_bytes(b"hellokey")), OwnedVal::Int(999)])?;
        change_cell(p, &spec, Change::Add(Key::Record(&orig, 2), &orig), &mut w)?;
        assert!(
            (match 'try_2: {
                match tr_remove_exact_in(p, None, &spec, &stranger, &mut w) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        tr_remove_exact_in(p, None, &spec, &orig, &mut w)?;
        // Remove half of the keys (covering both local & overflow, leaf & interior branch deletes).
        for i in 0..40u64 {
            tr_remove_exact_in(p, None, &spec, &keys[i as usize], &mut w)?;
        }
        // Remaining half must be found by exact tr_find_record and seek, deleted half must not.
        for i in 0..keys.len() as u64 {
            let found = tr_find_record(p, &spec, &keys[i as usize], 2, &mut w)?.0;
            assert!(found == (i >= 40));
            let mut c = open_cursor(p, &spec, VisibilityAt::Current, Direction::Asc);
            let pos = seek(
                p,
                &spec,
                &mut c,
                Key::Record(&keys[i as usize], 2),
                BoundKind::Lower,
                &mut w.decode,
            )?;
            if i >= 40 {
                let Some(pl) = pos else {
                    return Err(Error::Corrupt.into());
                };
                let d = payload_at(p, &spec, &c, pl)?;
                load_payload(p, VisibilityAt::Current, d, &mut w.decode.bytes)?;
                assert!(mu_bytes(&w.decode.bytes, &keys[i as usize]));
            }
        }
        assert!(tt_account(p, &[spec], &[1])?);
        abort(p)?;
    }
    {
        let _fs = MemRoot::new();

        let db = w8_open("/w9_wr_stress", true)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; PRAGMA cache_size=4;")?;
        let _ = db.exec(
            "CREATE TABLE wr(k TEXT, id INT, v INT, pad TEXT, PRIMARY KEY(k, id)) WITHOUT ROWID;",
        )?;
        let _ = db.exec("CREATE INDEX idx_pad ON wr(pad);")?;
        let _ = db.exec("BEGIN")?;
        for i in 0..160i64 {
            let k = (i * 53) % 160;
            let key_txt = if (k % 5) == 0 {
                tt_text(k as u64, 180)
            } else {
                tt_text(k as u64, 12)
            };
            let pad_txt = tt_text((k + 3) as u64, if (k % 4) == 0 { 140 } else { 14 });
            w8_exec_args(
                db,
                "INSERT INTO wr VALUES(?, ?, ?, ?)",
                &[
                    OwnedVal::Text(key_txt),
                    OwnedVal::Int(k),
                    OwnedVal::Int(k * 7),
                    OwnedVal::Text(pad_txt),
                ],
            )?;
        }
        for i in 0..80i64 {
            let k = (i * 19) % 160;
            let key_txt = if (k % 5) == 0 {
                tt_text(k as u64, 180)
            } else {
                tt_text(k as u64, 12)
            };
            w8_exec_args(
                db,
                "INSERT OR REPLACE INTO wr VALUES(?, ?, ?, ?)",
                &[
                    OwnedVal::Text(key_txt),
                    OwnedVal::Int(k),
                    OwnedVal::Int(k * 100),
                    OwnedVal::Text(own_bytes(b"replaced")),
                ],
            )?;
        }
        for i in 0..40i64 {
            let k = i * 4;
            let key_txt = if (k % 5) == 0 {
                tt_text(k as u64, 180)
            } else {
                tt_text(k as u64, 12)
            };
            w8_exec_args(
                db,
                "DELETE FROM wr WHERE k = ? AND id = ?",
                &[OwnedVal::Text(key_txt), OwnedVal::Int(k)],
            )?;
        }
        let _ = db.exec("COMMIT")?;
        assert!(fd_ok(db)?);
        assert_eq!(fd_pragma(db, "SELECT count(*) FROM wr")?, 120);
        Ok(())
    }
}

#[test]
fn tr_record_slot_matches_linear_compare_split_slow_on_binary_int_composite_desc_mixed_pages()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = w8_open("/w9_wr_shapes", true)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; PRAGMA cache_size=4;")?;
        let _ = db.exec("CREATE TABLE t_txt(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID;")?;
        let _ = db.exec("CREATE TABLE t_txt_d(k TEXT PRIMARY KEY DESC, v INT) WITHOUT ROWID;")?;
        let _ = db.exec("CREATE TABLE t_int(k INT PRIMARY KEY, v INT) WITHOUT ROWID;")?;
        let _ = db.exec(
            "CREATE TABLE t_ii(a INT, b INT, v INT, PRIMARY KEY(a, b DESC)) WITHOUT ROWID;",
        )?;
        let _ = db.exec("BEGIN")?;
        for i in 0..120i64 {
            let k = (i * 43) % 120;
            let mut s1 = tt_text(
                k as u64,
                if (k % 9) == 0 {
                    72
                } else if (k % 5) == 0 {
                    16
                } else {
                    8
                },
            );
            s1[0] = (48 + (k / 100) % 10) as u8;
            s1[1] = (48 + (k / 10) % 10) as u8;
            s1[2] = (48 + k % 10) as u8;
            let s2 = s1.clone();
            w8_exec_args(
                db,
                "INSERT INTO t_txt VALUES(?, ?)",
                &[OwnedVal::Text(s1), OwnedVal::Int(k)],
            )?;
            w8_exec_args(
                db,
                "INSERT INTO t_txt_d VALUES(?, ?)",
                &[OwnedVal::Text(s2), OwnedVal::Int(k)],
            )?;
            w8_exec_args(
                db,
                "INSERT INTO t_int VALUES(?, ?)",
                &[OwnedVal::Int(k * 1000 - 60000), OwnedVal::Int(k)],
            )?;
            w8_exec_args(
                db,
                "INSERT INTO t_ii VALUES(?, ?, ?)",
                &[
                    OwnedVal::Int(k % 15),
                    OwnedVal::Int(k * 17),
                    OwnedVal::Int(k),
                ],
            )?;
        }
        // Trigger descending seek + range seek + update + replace on all 4 shapes.
        let _ = db.exec("INSERT OR REPLACE INTO t_txt VALUES('aaaaaaaa', 999);")?;
        let _ = db.exec("DELETE FROM t_int WHERE k = -60000;")?;
        let _ = db.exec("DELETE FROM t_ii WHERE a = 0 AND b = 0;")?;
        let _ = db.exec("COMMIT")?;
        assert!(fd_ok(db)?);
        assert_eq!(fd_pragma(db, "SELECT count(*) FROM t_txt_d")?, 120);
        assert_eq!(fd_pragma(db, "SELECT count(*) FROM t_int")?, 119);
        assert_eq!(fd_pragma(db, "SELECT count(*) FROM t_ii")?, 119);
        // Compare tr_record_slot directly against linear compare_split_slow on every
        // leaf and interior branch page of the 4 WITHOUT ROWID trees above.
        let Some(cat) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let mut clustered = 0u64;
        let mut leaves = 0u64;
        let mut branches = 0u64;
        let mut done_hits = 0u64;
        for ts in cat.trees.iter() {
            if matches!(ts.kind, TreeKind::Clustered(_)) {
                clustered += 1;
                w9_check_tree_pages(
                    &mut db.session.pager,
                    ts,
                    &mut leaves,
                    &mut branches,
                    &mut done_hits,
                )?;
            }
        }
        assert!(clustered == 4 && leaves > 0 && branches > 0 && done_hits > 0);
    }
    // Direct parity on synthetic local Leaf and Branch pages (both usable=512 -> max_local=102
    // and usable=1024 -> max_local=230 >= 127) covering every tr_record_slot dispatch path:
    // text1, text1 DESC, int1 (1-col and 2-col hlen==3), text+int2 (ASC and ASC/DESC),
    // int+int2 DESC, and mixed/collated, including before/between/after miss probes.
    let txt_spec = w9_rec_spec(
        &[SortTerm {
            field: 0,
            coll: Collation::Binary,
            direction: Direction::Asc,
        }],
        2,
    );
    let txt_recs: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Text(Vec::new()), OwnedVal::Int(0)])?,
        w9_encode_vals(&[OwnedVal::Text(b"alpha".to_vec()), OwnedVal::Int(1)])?,
        w9_encode_vals(&[OwnedVal::Text(b"beta".to_vec()), OwnedVal::Int(2)])?,
        w9_encode_vals(&[OwnedVal::Text(b"beta".to_vec()), OwnedVal::Int(3)])?,
        w9_encode_vals(&[OwnedVal::Text(b"gamma".to_vec()), OwnedVal::Int(4)])?,
    ];
    let txt_probes: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Text(Vec::new())])?,
        w9_encode_vals(&[OwnedVal::Text(b"a".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"alpha".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"alpha0".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"beta".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"delta".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"gamma".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"zeta".to_vec())])?,
    ];
    w9_check_idx_page_shapes(&txt_spec, 1, &txt_recs, &txt_probes)?;
    let txt_desc_spec = w9_rec_spec(
        &[SortTerm {
            field: 0,
            coll: Collation::Binary,
            direction: Direction::Desc,
        }],
        2,
    );
    let txt_desc_recs: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Text(b"gamma".to_vec()), OwnedVal::Int(4)])?,
        w9_encode_vals(&[OwnedVal::Text(b"beta".to_vec()), OwnedVal::Int(2)])?,
        w9_encode_vals(&[OwnedVal::Text(b"beta".to_vec()), OwnedVal::Int(3)])?,
        w9_encode_vals(&[OwnedVal::Text(b"alpha".to_vec()), OwnedVal::Int(1)])?,
        w9_encode_vals(&[OwnedVal::Text(Vec::new()), OwnedVal::Int(0)])?,
    ];
    w9_check_idx_page_shapes(&txt_desc_spec, 1, &txt_desc_recs, &txt_probes)?;
    let int_spec = w9_rec_spec(
        &[SortTerm {
            field: 0,
            coll: Collation::Binary,
            direction: Direction::Asc,
        }],
        1,
    );
    let int_recs: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Int(-1000)])?,
        w9_encode_vals(&[OwnedVal::Int(0)])?,
        w9_encode_vals(&[OwnedVal::Int(1)])?,
        w9_encode_vals(&[OwnedVal::Int(42)])?,
        w9_encode_vals(&[OwnedVal::Int(100000)])?,
    ];
    let int_probes: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Int(-2000)])?,
        w9_encode_vals(&[OwnedVal::Int(-1000)])?,
        w9_encode_vals(&[OwnedVal::Int(-1)])?,
        w9_encode_vals(&[OwnedVal::Int(0)])?,
        w9_encode_vals(&[OwnedVal::Int(1)])?,
        w9_encode_vals(&[OwnedVal::Int(2)])?,
        w9_encode_vals(&[OwnedVal::Int(42)])?,
        w9_encode_vals(&[OwnedVal::Int(999999)])?,
    ];
    w9_check_idx_page_shapes(&int_spec, 1, &int_recs, &int_probes)?;
    // 2-column int1 records (hlen == 3, non-reserved trailing serial type) hit kp_slot_int1's
    // max_local >= 127 specialized leaf loop when usable == 1024.
    let int2c_spec = w9_rec_spec(
        &[SortTerm {
            field: 0,
            coll: Collation::Binary,
            direction: Direction::Asc,
        }],
        2,
    );
    let int2c_recs: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Int(-1000), OwnedVal::Int(7)])?,
        w9_encode_vals(&[OwnedVal::Int(0), OwnedVal::Int(7)])?,
        w9_encode_vals(&[OwnedVal::Int(1), OwnedVal::Int(7)])?,
        w9_encode_vals(&[OwnedVal::Int(42), OwnedVal::Int(7)])?,
        w9_encode_vals(&[OwnedVal::Int(100000), OwnedVal::Int(7)])?,
    ];
    w9_check_idx_page_shapes(&int2c_spec, 1, &int2c_recs, &int_probes)?;
    let ti_spec = w9_rec_spec(
        &[
            SortTerm {
                field: 0,
                coll: Collation::Binary,
                direction: Direction::Asc,
            },
            SortTerm {
                field: 1,
                coll: Collation::Binary,
                direction: Direction::Asc,
            },
        ],
        2,
    );
    let ti_recs: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Text(b"a".to_vec()), OwnedVal::Int(1)])?,
        w9_encode_vals(&[OwnedVal::Text(b"a".to_vec()), OwnedVal::Int(5)])?,
        w9_encode_vals(&[OwnedVal::Text(b"b".to_vec()), OwnedVal::Int(-3)])?,
        w9_encode_vals(&[OwnedVal::Text(b"b".to_vec()), OwnedVal::Int(2)])?,
    ];
    let ti_probes: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Text(b"a".to_vec()), OwnedVal::Int(0)])?,
        w9_encode_vals(&[OwnedVal::Text(b"a".to_vec()), OwnedVal::Int(1)])?,
        w9_encode_vals(&[OwnedVal::Text(b"a".to_vec()), OwnedVal::Int(3)])?,
        w9_encode_vals(&[OwnedVal::Text(b"a".to_vec()), OwnedVal::Int(9)])?,
        w9_encode_vals(&[OwnedVal::Text(b"b".to_vec()), OwnedVal::Int(-3)])?,
        w9_encode_vals(&[OwnedVal::Text(b"b".to_vec()), OwnedVal::Int(10)])?,
        w9_encode_vals(&[OwnedVal::Text(b"c".to_vec()), OwnedVal::Int(0)])?,
    ];
    w9_check_idx_page_shapes(&ti_spec, 2, &ti_recs, &ti_probes)?;
    let ti_desc_spec = w9_rec_spec(
        &[
            SortTerm {
                field: 0,
                coll: Collation::Binary,
                direction: Direction::Asc,
            },
            SortTerm {
                field: 1,
                coll: Collation::Binary,
                direction: Direction::Desc,
            },
        ],
        2,
    );
    let ti_desc_recs: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Text(b"a".to_vec()), OwnedVal::Int(5)])?,
        w9_encode_vals(&[OwnedVal::Text(b"a".to_vec()), OwnedVal::Int(1)])?,
        w9_encode_vals(&[OwnedVal::Text(b"b".to_vec()), OwnedVal::Int(2)])?,
        w9_encode_vals(&[OwnedVal::Text(b"b".to_vec()), OwnedVal::Int(2)])?,
        w9_encode_vals(&[OwnedVal::Text(b"b".to_vec()), OwnedVal::Int(-3)])?,
    ];
    w9_check_idx_page_shapes(&ti_desc_spec, 2, &ti_desc_recs, &ti_probes)?;
    let ii_desc_spec = w9_rec_spec(
        &[
            SortTerm {
                field: 0,
                coll: Collation::Binary,
                direction: Direction::Asc,
            },
            SortTerm {
                field: 1,
                coll: Collation::Binary,
                direction: Direction::Desc,
            },
        ],
        2,
    );
    let ii_desc_recs: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Int(1), OwnedVal::Int(20)])?,
        w9_encode_vals(&[OwnedVal::Int(1), OwnedVal::Int(10)])?,
        w9_encode_vals(&[OwnedVal::Int(1), OwnedVal::Int(10)])?,
        w9_encode_vals(&[OwnedVal::Int(1), OwnedVal::Int(-5)])?,
        w9_encode_vals(&[OwnedVal::Int(3), OwnedVal::Int(7)])?,
        w9_encode_vals(&[OwnedVal::Int(3), OwnedVal::Int(0)])?,
    ];
    let ii_probes: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Int(0), OwnedVal::Int(99)])?,
        w9_encode_vals(&[OwnedVal::Int(1), OwnedVal::Int(50)])?,
        w9_encode_vals(&[OwnedVal::Int(1), OwnedVal::Int(20)])?,
        w9_encode_vals(&[OwnedVal::Int(1), OwnedVal::Int(15)])?,
        w9_encode_vals(&[OwnedVal::Int(1), OwnedVal::Int(10)])?,
        w9_encode_vals(&[OwnedVal::Int(1), OwnedVal::Int(0)])?,
        w9_encode_vals(&[OwnedVal::Int(1), OwnedVal::Int(-9)])?,
        w9_encode_vals(&[OwnedVal::Int(2), OwnedVal::Int(0)])?,
        w9_encode_vals(&[OwnedVal::Int(3), OwnedVal::Int(7)])?,
        w9_encode_vals(&[OwnedVal::Int(3), OwnedVal::Int(-1)])?,
        w9_encode_vals(&[OwnedVal::Int(4), OwnedVal::Int(0)])?,
    ];
    w9_check_idx_page_shapes(&ii_desc_spec, 2, &ii_desc_recs, &ii_probes)?;
    let mix_spec = w9_rec_spec(
        &[SortTerm {
            field: 0,
            coll: Collation::NoCase,
            direction: Direction::Asc,
        }],
        2,
    );
    let mix_recs: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Null, OwnedVal::Int(0)])?,
        w9_encode_vals(&[OwnedVal::Int(-5), OwnedVal::Int(1)])?,
        w9_encode_vals(&[OwnedVal::Real(1.5), OwnedVal::Int(2)])?,
        w9_encode_vals(&[OwnedVal::Int(10), OwnedVal::Int(3)])?,
        w9_encode_vals(&[OwnedVal::Text(b"Apple".to_vec()), OwnedVal::Int(4)])?,
        w9_encode_vals(&[OwnedVal::Text(b"banana".to_vec()), OwnedVal::Int(5)])?,
        w9_encode_vals(&[OwnedVal::Blob(vec![1, 2]), OwnedVal::Int(6)])?,
    ];
    let mix_probes: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Null])?,
        w9_encode_vals(&[OwnedVal::Int(-10)])?,
        w9_encode_vals(&[OwnedVal::Int(-5)])?,
        w9_encode_vals(&[OwnedVal::Int(1)])?,
        w9_encode_vals(&[OwnedVal::Real(1.5)])?,
        w9_encode_vals(&[OwnedVal::Real(10.0)])?,
        w9_encode_vals(&[OwnedVal::Text(b"apple".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"BANANA".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Text(b"cherry".to_vec())])?,
        w9_encode_vals(&[OwnedVal::Blob(vec![0])])?,
        w9_encode_vals(&[OwnedVal::Blob(vec![1, 2])])?,
        w9_encode_vals(&[OwnedVal::Blob(vec![9])])?,
    ];
    w9_check_idx_page_shapes(&mix_spec, 1, &mix_recs, &mix_probes)?;
    Ok(())
}

pub fn w9_check_tree_pages(
    p: &mut Pager,
    ts: &TreeSpec,
    leaves: &mut u64,
    branches: &mut u64,
    done_hits: &mut u64,
) -> Result<(), Error> {
    let g = p.pool.geometry;
    let u = g.usable;
    let max_local = (u - 12) * 64 / 255 - 23;
    let lock_pg = lock_page(g) as u32;
    let mut stack: Vec<PageId> = vec![ts.root];
    let terms = ts.order.len() as u64 as u32;
    while !stack.is_empty() {
        let pid = match stack.pop().ok_or(NotFound {}) {
            Ok(v) => v,
            Err(_) => return Err(Error::Corrupt),
        };
        let tk = fetch(p, pid, VisibilityAt::Current, ReadHint::Seek)?;
        let mut snap = Bytes::new();
        let nd = {
            let pv = page_view(p, tk)?;
            snap.extend_from_slice(&pv[..u as usize]);
            tr_head(pv, pid, g, ts)?
        };
        let is_branch = matches!(nd.kind, NodeKind::IndexBranch);
        if is_branch {
            *branches += 1;
        } else {
            *leaves += 1;
        }
        let sk = if is_branch {
            SlotKind::Branch
        } else {
            SlotKind::Leaf
        };
        let page = &snap;
        let first = nd.first as u64;
        let mut recs: Vec<Bytes> = Vec::new();
        for i in 0..nd.count {
            let at = first + 2 * i as u64;
            let off = ((page[at as usize] as u64) << 8) | page[(at + 1) as usize] as u64;
            let start = if is_branch {
                stack.push(pg(load_u32_be(page, off)));
                off + 4
            } else {
                off
            };
            let (total, body) = page_varint(page, start);
            assert!(body != 0 && total <= max_local && body + total <= u);
            recs.push(w9_raw_rec(&page[body as usize..(body + total) as usize]));
        }
        if is_branch {
            let Some(rp) = nd.right else {
                return Err(Error::Corrupt);
            };
            stack.push(rp);
        }
        for pi in 0..recs.len() as u64 {
            let probe_bytes = &recs[pi as usize];
            for t in 1u32..(terms + 1) {
                *done_hits += w9_check_slot_vs_slow(
                    page,
                    pid.raw,
                    lock_pg,
                    first,
                    nd.content as u64,
                    nd.count,
                    sk,
                    max_local,
                    ts,
                    t,
                    &recs,
                    probe_bytes,
                )?;
            }
        }
    }
    Ok(())
}

pub fn w9_build_index_page(
    usable: u64,
    recs: &[Bytes],
    branch: bool,
) -> Result<(Bytes, u64), Error> {
    let mut page = vec![0; usable as usize];
    page[0] = if branch {
        PAGE_INTERIOR_INDEX
    } else {
        PAGE_LEAF_INDEX
    };
    store_u16_be(&mut page, 3, recs.len() as u64 as u16);
    let first: u64 = if branch { 12 } else { 8 };
    if branch {
        store_u32_be(&mut page, 8, (recs.len() as u64 + 100) as u32);
    }
    let mut brk = usable;
    let mut cell = Bytes::new();
    for i in 0..recs.len() as u64 {
        let kind = if branch {
            NodeKind::IndexBranch
        } else {
            NodeKind::IndexLeaf
        };
        cell_body(kind, None, &recs[i as usize], None, usable, &mut cell)?;
        let prefix: u64 = if branch { 4 } else { 0 };
        let nbyte = (prefix + cell.len() as u64).max(4u64);
        brk -= nbyte;
        if branch {
            store_u32_be(&mut page, brk, (i + 10) as u32);
        }
        copy_bytes(&mut page, brk + prefix, &cell, 0, cell.len() as u64);
        store_u16_be(&mut page, first + 2 * i, brk as u16);
    }
    store_u16_be(
        &mut page,
        5,
        (if brk == MAX_PAGE_SIZE { 0u64 } else { brk }) as u16,
    );
    Ok((page, brk))
}

pub fn w9_check_slot_vs_slow(
    page: &[u8],
    id_raw: u32,
    lock_pg: u32,
    first: u64,
    content: u64,
    count: u32,
    kind: SlotKind,
    max_local: u64,
    spec: &TreeSpec,
    terms: u32,
    recs: &[Bytes],
    probe: &[u8],
) -> Result<u64, Error> {
    let kp = key_probe_new(spec, probe, terms);
    assert!(kp.valid);
    let mut lrec = rec_new();
    let mut rrec = rec_new();
    let mut done_count = 0u64;
    for &strict in [false, true].iter() {
        let mut want_slot = count;
        let mut want_eq = false;
        for i in 0..count {
            let o =
                compare_split_slow(spec, &recs[i as usize], probe, terms, &mut lrec, &mut rrec)?;
            if !(matches!(o, Ordering::Less) || (strict && matches!(o, Ordering::Equal))) {
                want_slot = i;
                want_eq = matches!(o, Ordering::Equal);
                break;
            }
        }
        let mut lo = 0u32;
        let mut hi = count;
        let mut eq = NO_FRAME;
        let done = tr_record_slot(
            page, id_raw, lock_pg, first, content, count, kind, max_local, &kp, probe, strict,
            &mut lo, &mut hi, &mut eq,
        );
        assert!(done);
        assert!(lo == hi && lo == want_slot && eq == (if want_eq { lo } else { NO_FRAME }));
        done_count += 1;
    }
    Ok(done_count)
}

pub fn w9_check_idx_page_shapes(
    spec: &TreeSpec,
    terms: u32,
    recs: &[Bytes],
    probes: &[Bytes],
) -> Result<(), Error> {
    for &usable in [512u64, 1024u64].iter() {
        let max_local = (usable - 12) * 64 / 255 - 23;
        for &branch in [false, true].iter() {
            let (page, content) = w9_build_index_page(usable, recs, branch)?;
            let first: u64 = if branch { 12 } else { 8 };
            let sk = if branch {
                SlotKind::Branch
            } else {
                SlotKind::Leaf
            };
            for pi in 0..probes.len() as u64 {
                let _ = w9_check_slot_vs_slow(
                    &page,
                    2,
                    0,
                    first,
                    content,
                    recs.len() as u64 as u32,
                    sk,
                    max_local,
                    spec,
                    terms,
                    recs,
                    &probes[pi as usize],
                )?;
            }
        }
    }
    Ok(())
}
