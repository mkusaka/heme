use super::*;

pub fn layout_scratch() -> LayoutScratch {
    LayoutScratch {
        occupied: Vec::new(),
        starts: Vec::new(),
        ends: Vec::new(),
    }
}

pub fn layout_tree(root: u32, kind: TreeKind) -> TreeSpec {
    TreeSpec {
        id: TreeId { raw: 0 },
        root: pg(root),
        kind,
        slots: Vec::new(),
        order: Vec::new(),
        unique: UniquePrefix::None,
        partial: None,
    }
}

#[test]
fn node_only_schema_page_one_may_hold_a_zero_cell_table_interior_with_exactly_one_child()
-> TestResult {
    let g = geometry(512, 0)?;
    let schema = layout_tree(1, TreeKind::Schema);
    let mut scratch = layout_scratch();
    let mut bytes = vec![0; 512];
    bytes[100] = PAGE_INTERIOR_TABLE;
    bytes[105] = 2;
    bytes[111] = 3;
    let h = check_node(&bytes, pg(1), g, &schema, &mut scratch)?;
    assert!(
        matches!(h.kind, NodeKind::TableBranch)
            && h.count == 0
            && h.right == Some(pg(3))
            && h.free_bytes == 400
    );
    assert!(
        count_ok(NodeSite::Root(pg(1)), NodeKind::TableBranch, 0)
            && !count_ok(NodeSite::Child, NodeKind::TableBranch, 0)
    );
    assert!(
        !count_ok(NodeSite::Root(pg(1)), NodeKind::IndexBranch, 0)
            && !count_ok(NodeSite::Root(pg(2)), NodeKind::TableBranch, 0)
    );
    assert!(
        count_ok(NodeSite::Root(pg(2)), NodeKind::IndexLeaf, 0)
            && !count_ok(NodeSite::Child, NodeKind::IndexLeaf, 0)
    );
    for &child in [0u32, 1, 2097153].iter() {
        store_u32_le(&mut bytes, 108, child.swap_bytes());
        assert!(
            (match 'try_1: {
                let _ = match check_node(&bytes, pg(1), g, &schema, &mut scratch) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
    }
    let table = layout_tree(2, TreeKind::Rowids(TableId { raw: 0 }));
    bytes[0] = PAGE_INTERIOR_TABLE;
    bytes[5] = 2;
    bytes[11] = 3;
    assert!(
        (match 'try_2: {
            let _ = match check_node(&bytes, pg(2), g, &table, &mut scratch) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    Ok(())
}

#[test]
fn node_layout_accounts_for_every_cell_freeblock_and_fragment_with_one_scratch_bitmap() -> TestResult
{
    let table = layout_tree(2, TreeKind::Rowids(TableId { raw: 0 }));
    let g = geometry(512, 0)?;
    let mut scratch = layout_scratch();
    let mut b = vec![0; 512];
    // Content from 496: two fragments, the [498,502) freeblock, two more
    // fragments at 502, then two 4-byte table cells.
    copy_bytes(
        &mut b,
        0,
        b"\x0d\x01\xf2\x00\x02\x01\xf0\x04\x01\xf8\x01\xfc",
        0,
        12,
    );
    b[501] = 4;
    copy_bytes(&mut b, 504, b"\x02\x01\x02\x09\x02\x02\x02\x08", 0, 8);
    let h = check_node(&b, pg(2), g, &table, &mut scratch)?;
    assert!(h.free_bytes == 492 && h.content == 496 && h.count == 2);
    b[7] = 1;
    assert!(
        (match 'try_3: {
            let _ = match check_node(&b, pg(2), g, &table, &mut scratch) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    b[7] = 4;
    b[11] = 248;
    assert!(
        (match 'try_4: {
            let _ = match check_node(&b, pg(2), g, &table, &mut scratch) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    b[11] = 252;
    b[501] = 8;
    assert!(
        (match 'try_5: {
            let _ = match check_node(&b, pg(2), g, &table, &mut scratch) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    b[501] = 4;
    b[498] = 1;
    b[499] = 242;
    assert!(
        (match 'try_6: {
            let _ = match check_node(&b, pg(2), g, &table, &mut scratch) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    Ok(())
}

#[test]
fn node_interior_index_record_with_a_one_byte_length_can_still_require_overflow() -> TestResult {
    let g = geometry(512, 32)?;
    let mut b = vec![0; 480];
    b[439] = 4;
    b[440] = 95;
    b[479] = 5;
    let (cell, record) = checked_cell(&b, pg(3), g, NodeKind::IndexBranch, 436)?;
    let Some(data) = record else {
        return Err(Error::Corrupt.into());
    };
    assert!(
        cell.begin == 436
            && cell.end == 480
            && cell.left == Some(pg(4))
            && matches!(cell.rowid, None)
    );
    assert!(data.off == 441 && data.total == 95 && data.local == 35 && data.first == Some(pg(5)));
    b[479] = 0;
    assert!(
        (match 'try_7: {
            let _ = match checked_cell(&b, pg(3), g, NodeKind::IndexBranch, 436) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    Ok(())
}

#[test]
fn node_65536_is_a_valid_exclusive_content_boundary_only_at_full_usable_size() -> TestResult {
    let spec = layout_tree(2, TreeKind::Secondary(IndexId { raw: 0 }));
    let mut b = vec![0; 65536];
    b[0] = PAGE_LEAF_INDEX;
    let mut scratch = layout_scratch();
    let h = check_node(&b, pg(2), geometry(65536, 0)?, &spec, &mut scratch)?;
    assert!(h.content == 65536 && h.count == 0 && h.free_bytes == 65528);
    assert!(
        (match 'try_8: {
            let _ = match check_node(
                &b[..65535],
                pg(2),
                match geometry(65536, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                },
                &spec,
                &mut scratch,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    Ok(())
}

#[test]
fn node_prefix_decoder_proves_the_trailing_serial_widths_even_when_the_body_is_on_overflow()
-> TestResult {
    let mut rec = Rec {
        types: Vec::new(),
        offs: Vec::new(),
        body: 0,
    };
    checked_record(b"\x04\x01\x07\x0d", 13, &mut rec)?;
    assert!(rec.body == 4 && rec.types.len() == 3 && rec.types[1] == 7 && rec.offs[2] == 13);
    assert!(
        (match 'try_9: {
            match checked_record(b"\x04\x01\x07\x0d", 12, &mut rec) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(
        (match 'try_10: {
            match checked_record(b"\x04\x01\x07\x0d", 14, &mut rec) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(
        (match 'try_11: {
            match checked_record(b"\x02\x0a", 2, &mut rec) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Unsupported),
        })
    );
    Ok(())
}

#[test]
fn node_branch_ordering_separates_a_table_fence_from_a_promoted_index_payload() -> TestResult {
    let g = geometry(512, 0)?;
    let data = branch_seed(3)?;
    let table = layout_tree(2, TreeKind::Rowids(TableId { raw: 0 }));
    let ix = layout_tree(3, TreeKind::Secondary(IndexId { raw: 0 }));
    let mut scratch = layout_scratch();
    let page = &(&data)[512..1024];
    let h = check_node(page, pg(2), g, &table, &mut scratch)?;
    let (c, none) = checked_cell(page, pg(2), g, h.kind, scratch.starts[0])?;
    assert!(
        h.right == Some(pg(5))
            && c.left == Some(pg(4))
            && c.rowid == Some(3)
            && matches!(none, None)
    );
    let idx = &(&data)[1024..1536];
    let branch = check_node(idx, pg(3), g, &ix, &mut scratch)?;
    let (divider, value) = checked_cell(idx, pg(3), g, branch.kind, scratch.starts[0])?;
    let Some(v) = value else {
        return Err(Error::Corrupt.into());
    };
    assert!(
        branch.right == Some(pg(7)) && divider.left == Some(pg(6)) && matches!(divider.rowid, None)
    );
    assert!(v.total == 605 && v.local == 97 && v.first == Some(pg(8)) && divider.end == 512);
    Ok(())
}

#[test]
fn node_fragment_accounting_charges_unlinked_bytes_by_their_total_like_sqlite_and_accepts_a_cell_crossing_a_bitmap_word()
-> TestResult {
    let spec = layout_tree(2, TreeKind::Rowids(TableId { raw: 0 }));
    let g = geometry(512, 0)?;
    let mut bytes = vec![0; 512];
    let mut tmp = layout_scratch();
    // One 68-byte cell covers [444,512), including bit 63 of both words.
    copy_bytes(
        &mut bytes,
        0,
        b"\x0d\x00\x00\x00\x01\x01\xbc\x00\x01\xbc",
        0,
        10,
    );
    bytes[444] = 66;
    bytes[445] = 1;
    bytes[446] = 3;
    bytes[447] = 129;
    bytes[448] = 10;
    let h = check_node(&bytes, pg(2), g, &spec, &mut tmp)?;
    assert!(
        h.count == 1 && tmp.starts[0] == 444 && tmp.ends[0] == 512 && tmp.occupied[7] == u64::MAX
    );
    // Four contiguous unlinked bytes are four fragments when the header says
    // so (stock SQLite writes such runs); any other count is Corrupt.
    bytes[6] = 184;
    bytes[7] = 4;
    assert_eq!(
        check_node(&bytes, pg(2), g, &spec, &mut tmp)?.free_bytes,
        h.free_bytes
    );
    bytes[7] = 3;
    assert!(
        (match 'try_12: {
            let _ = match check_node(&bytes, pg(2), g, &spec, &mut tmp) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    bytes[7] = 5;
    assert!(
        (match 'try_13: {
            let _ = match check_node(&bytes, pg(2), g, &spec, &mut tmp) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    // The same four bytes as a freeblock, with a fragment run below it.
    bytes[6] = 180;
    bytes[7] = 4;
    bytes[1] = 1;
    bytes[2] = 184;
    bytes[443] = 4;
    assert_eq!(
        check_node(&bytes, pg(2), g, &spec, &mut tmp)?.free_bytes,
        h.free_bytes
    );
    // A freeblock covering a byte at the high end of the first bitmap
    // word must conflict even though almost all the cell is in the next.
    bytes[443] = 8;
    assert!(
        (match 'try_14: {
            let _ = match check_node(&bytes, pg(2), g, &spec, &mut tmp) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    Ok(())
}

#[test]
fn node_a_truncated_varint_inside_a_complete_page_is_structural_corruption() -> TestResult {
    let g = geometry(512, 0)?;
    let mut b = vec![0; 512];
    b[511] = 0x80;
    assert!(
        (match 'try_15: {
            let _ = match checked_cell(&b, pg(4), g, NodeKind::TableLeaf, 511) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    let mut rec = Rec {
        types: Vec::new(),
        offs: Vec::new(),
        body: 0,
    };
    assert!(
        (match 'try_16: {
            match checked_record(b"\x02\x80", 2, &mut rec) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    Ok(())
}

#[test]
fn node_a_stock_sqlite_3_55_0_index_leaf_with_a_five_byte_fragment_run_is_admitted() -> TestResult {
    // Page 104 of oracle/w2/witness/stock-frag-run5.db, written by stock
    // SQLite: 10 cells, 7 fragment bytes, five of them contiguous at 230.
    let g = geometry(512, 0)?;
    let spec = tt_index(2);
    let mut tmp = layout_scratch();
    let page = *b"\x0a\x01\x14\x00\x0a\x00\x39\x07\x01\xe3\x01\xc5\x01\xa4\x01\x5f\x01\x3b\x00\xc1\x00\xeb\x00\x39\x00\x65\x00\x92\x00\x92\x00\x92\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x2b\x03\x59\x02\x30\x31\x38\x35\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x00\xb9\x2c\x03\x5b\x02\x30\x31\x38\x36\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x00\xba\x2e\x03\x5f\x02\x30\x31\x38\x38\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x00\xbc\x24\x03\x4b\x02\x30\x31\x37\x38\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x00\xb2\x78\x00\xb5\x78\x00\x28\x03\x53\x02\x30\x31\x38\x32\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x00\xb6\x01\x82\x00\x25\x30\x31\x37\x38\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x00\xb2\x00\xb4\x23\x03\x49\x02\x30\x31\x37\x37\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x00\xb1\x22\x03\x47\x02\x30\x31\x37\x36\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x00\xb0\x00\x00\x00\x22\x30\x31\x37\x35\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x00\xaf\x20\x03\x43\x02\x30\x31\x37\x34\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x00\xae\x1d\x03\x3d\x02\x30\x31\x37\x31\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x00\xab\x1c\x03\x3b\x02\x30\x31\x37\x30\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x78\x00\xaa";
    assert!(page.len() == 512 && page[0] == 10 && page[7] == 7);
    let h = check_node(&page, pg(104), g, &spec, &mut tmp)?;
    assert!(h.count == 10 && h.content == 57);
    Ok(())
}

#[test]
fn node_admission_rejects_a_late_overlap_with_the_packed_suffix_even_when_byte_totals_match()
-> TestResult {
    let g = geometry(512, 0)?;
    let spec = tt_table(2);
    let mut page = ne_table(2, 512, 0, &[(1, 30), (2, 30), (3, 30)])?;
    let mut scratch = layout_new();
    // Account for three equal-size cells but point slot 2 back into slot 0.
    // Only overlap detection, not the byte total, distinguishes this layout.
    let first = be16(&page, 8)?;
    store_u16_le(&mut page, 12, first.swap_bytes());
    let mut pass = begin_layout(&page, pg(2), g, &spec, &mut scratch)?;
    let mut leaf = LocalLeaf {
        rowid: 0,
        body: 0,
        total: 0,
    };
    for _ in 0..2u64 {
        assert!(layout_local(&page, &mut scratch, &mut pass, &mut leaf)?);
    }
    assert!(
        (match 'try_17: {
            let _ = match layout_local(&page, &mut scratch, &mut pass, &mut leaf) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    Ok(())
}

pub fn ref_diff_ops(page: &[u8], low: u64, usable: u64, img: &[u8]) -> Vec<(u32, u32, u32)> {
    let mut want: Vec<(u32, u32, u32)> = Vec::new();
    let mut k = low;
    while k < usable {
        if img[(k - low) as usize] == page[k as usize] {
            k += 1;
            continue;
        }
        let s = k;
        k += 1;
        while k < usable && img[(k - low) as usize] != page[k as usize] {
            k += 1;
        }
        want.push((s as u32, (s - low) as u32, (k - s) as u32));
    }
    want
}

pub fn assert_ne_diff_eq(page: &[u8], low: u64, usable: u64, out: &mut Encoded) {
    out.ops.clear();
    ne_diff(page, low, usable, out);
    let want = ref_diff_ops(page, low, usable, &out.bytes);
    assert_eq!(out.ops.len() as u64, want.len() as u64);
    for i in 0..want.len() as u64 {
        let Op::Copy(d, s, n) = out.ops[i as usize] else {
            assert!(false);
            break;
        };
        assert!(d == want[i as usize].0 && s == want[i as usize].1 && n == want[i as usize].2);
    }
}

#[test]
fn ne_diff_word_skipping_matches_scalar_scan_on_aligned_unaligned_and_tail_edits() -> TestResult {
    for &(low, usable) in [(0u64, 512u64), (100u64, 512u64), (100u64, 509u64)].iter() {
        let mut base = vec![0; 512];
        for i in 0..512u64 {
            base[i as usize] = ((i * 31 + 7) & 0xff) as u8;
        }
        let mut out = encoded_new();
        out.bytes
            .extend_from_slice(&(&base)[low as usize..usable as usize]);
        assert_ne_diff_eq(&base, low, usable, &mut out);
        assert_eq!(out.ops.len() as u64, 0);
        // Single-byte mutations across first 10 bytes, mid-page and final byte.
        for &off in [
            low,
            low + 1,
            low + 2,
            low + 3,
            low + 4,
            low + 5,
            low + 6,
            low + 7,
            low + 8,
            low + 9,
            usable - 9,
            usable - 8,
            usable - 2,
            usable - 1,
        ]
        .iter()
        {
            out.bytes.clear();
            out.bytes
                .extend_from_slice(&(&base)[low as usize..usable as usize]);
            out.bytes[(off - low) as usize] = base[off as usize] ^ 0xff;
            assert_ne_diff_eq(&base, low, usable, &mut out);
            assert_eq!(out.ops.len() as u64, 1);
        }
        // Multi-byte runs straddling 8-byte boundaries separated by varying equal gaps.
        out.bytes.clear();
        out.bytes
            .extend_from_slice(&(&base)[low as usize..usable as usize]);
        for &off in [
            low + 5,
            low + 6,
            low + 7,
            low + 8,
            low + 9,
            low + 18,
            low + 19,
            low + 36,
            usable - 3,
            usable - 2,
            usable - 1,
        ]
        .iter()
        {
            out.bytes[(off - low) as usize] = base[off as usize] ^ 0x5a;
        }
        assert_ne_diff_eq(&base, low, usable, &mut out);
    }
    Ok(())
}

#[test]
fn slab_check_remove_honors_exact_2_3_quiet_boundary_corrupt_chains_and_forged_freeplan()
-> TestResult {
    let g = geometry(512, 0)?;
    let child_spec = layout_tree(2, TreeKind::Rowids(TableId { raw: 0 }));
    let root_spec = layout_tree(3, TreeKind::Rowids(TableId { raw: 0 }));
    // Build a 2-cell leaf at content=200 (gap=12, gap_free=188), cell 0 at [200, 220) (len 20),
    // freeblock A at [222, 300) (2-byte frag gap after cell 0, size 78),
    // freeblock B at [340, 391) (size 51) -> total free = 188 + 2 + 78 + 51 = 319.
    // cap = (512 * 2) / 3 = 341; limit = 341 - 20 - 1 = 320. So 319 is quiet, 320 is not.
    let mut b = vec![0; 512];
    b[0] = PAGE_LEAF_TABLE;
    store_u16_be(&mut b, 1, 222);
    store_u16_be(&mut b, 3, 2);
    store_u16_be(&mut b, 5, 200);
    b[7] = 2;
    store_u16_be(&mut b, 8, 200);
    store_u16_be(&mut b, 10, 400);
    b[200] = 18;
    b[201] = 1;
    store_u16_be(&mut b, 222, 340);
    store_u16_be(&mut b, 224, 78);
    store_u16_be(&mut b, 340, 0);
    store_u16_be(&mut b, 342, 51);
    b[400] = 18;
    b[401] = 2;
    let n = Node {
        kind: NodeKind::TableLeaf,
        first: 8,
        count: 2,
        content: 200,
        right: None,
        free_bytes: 0,
    };
    let fp = slab_check_remove(&b, pg(3), g, &child_spec, n, 0, 200, 20)?;
    assert!(matches!(fp, Some(_)));
    // Applying the plan matches node_free_space + ne_drop_slot byte for byte (absorbs 2 frags + block A, raises content to 300).
    let mut ref_img = Bytes::new();
    ref_img.extend_from_slice(&b);
    node_free_space(&mut ref_img, b"", 0, 512, 200, 20)?;
    ne_drop_slot(&mut ref_img, 0, 512, 8, 0)?;
    let mut got = Bytes::new();
    got.extend_from_slice(&b);
    let Some(plan) = fp else {
        assert!(false);
        return Ok(());
    };
    slab_remove(&mut got, 0, 0, 512, 8, 2, 0, plan)?;
    assert!(matches!(cmp_bytes(&got, &ref_img), Ordering::Equal));
    assert!(be16(&got, 1)? == 340 && be16(&got, 5)? == 300 && got[7] == 0);
    // Bumping tail block B from 51 to 52 pushes free to 320 == limit -> must rebalance for non-root, still quiet for root.
    store_u16_be(&mut b, 342, 52);
    assert!(matches!(
        slab_check_remove(&b, pg(3), g, &child_spec, n, 0, 200, 20)?,
        None
    ));
    assert!(matches!(
        slab_check_remove(&b, pg(3), g, &root_spec, n, 0, 200, 20)?,
        Some(_)
    ));
    // Corrupt descending tail pointer is rejected.
    store_u16_be(&mut b, 342, 40);
    store_u16_be(&mut b, 340, 222);
    assert!(
        (match 'try_18: {
            let _ = match slab_check_remove(&b, pg(3), g, &child_spec, n, 0, 200, 20) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    // Frags > 60 after absorption is rejected.
    store_u16_be(&mut b, 340, 0);
    b[7] = 63;
    assert!(
        (match 'try_19: {
            let _ = match slab_check_remove(&b, pg(3), g, &root_spec, n, 0, 200, 20) {
                Ok(v) => v,
                Err(e) => break 'try_19 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    // Forged FreePlan fails Corrupt with zero bytes written.
    let mut before = Bytes::new();
    before.extend_from_slice(&got);
    let bad = FreePlan {
        link: 1,
        first: 510,
        after: 0,
        size: 12,
        frags: 0,
        write_frags: true,
        alloc_kind: 0,
    };
    assert!(
        (match 'try_20: {
            match slab_remove(&mut got, 0, 0, 512, 8, 1, 0, bad) {
                Ok(v) => v,
                Err(e) => break 'try_20 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(matches!(cmp_bytes(&got, &before), Ordering::Equal));
    Ok(())
}

#[test]
fn slab_check_edit_and_slab_apply_leaf_payload_match_raw_cell_body_across_directgap_swap_and_remove()
-> TestResult {
    for &(pid_raw, usable) in [(3u32, 512u64), (1u32, 512u64)].iter() {
        let g = geometry(usable, 0)?;
        let pid = pg(pid_raw);
        let low = page_header_off(pid_raw);
        let spec = layout_tree(
            pid_raw,
            if pid_raw == 1 {
                TreeKind::Schema
            } else {
                TreeKind::Rowids(TableId { raw: 0 })
            },
        );
        let mut page = fd_leaf(pid_raw, usable);
        let mut img = Bytes::new();
        let mut cell = Bytes::new();
        let mut payload = Bytes::new();
        let mut check = layout_scratch();
        let mut x = 0x517cc1b727220a95 ^ pid_raw as u64;
        let mut hits_gap = 0u64;
        let mut hits_swap = 0u64;
        let mut hits_rem = 0u64;
        for step in 0..800u64 {
            let n = check_node(&page, pid, g, &spec, &mut check)?;
            x = fd_next(x);
            let pick = x % 10;
            let slot = if n.count == 0 {
                0u32
            } else {
                ((x >> 8) % n.count as u64) as u32
            };
            x = fd_next(x);
            let size = if step % 19 == 0 { 1u64 } else { 1 + x % 36 };
            payload.clear();
            for k in 0..size {
                payload.push((k * 13 + step) as u8);
            }
            let rowid = if step % 17 == 0 {
                -(step as i64 + 1)
            } else {
                (step + 1) as i64
            };
            cell_body(
                NodeKind::TableLeaf,
                Some(rowid),
                &payload,
                None,
                usable,
                &mut cell,
            )?;
            let edit = if n.count == 0 || pick < 4 {
                LocalEdit::Insert(if n.count == 0 { 0 } else { slot })
            } else if pick < 7 {
                LocalEdit::Remove(slot)
            } else {
                LocalEdit::Swap(slot)
            };
            let want = fd_image(&page, low, usable, n, edit, &cell, &mut img)?;
            let sc = slab_check_edit(
                &page,
                pid,
                g,
                &spec,
                n,
                edit,
                CellSrc::Leaf(rowid),
                &payload,
            )?;
            match sc {
                SlabCheck::Noop => {
                    assert!(
                        want && matches!(
                            cmp_bytes(&(&page)[low as usize..usable as usize], &img),
                            Ordering::Equal
                        )
                    );
                }
                SlabCheck::Reject => {
                    assert!(!want);
                }
                SlabCheck::Fallback => {}
                SlabCheck::DirectGap(pos, clen) => {
                    assert!(want);
                    let LocalEdit::Insert(s) = edit else {
                        assert!(false);
                        break;
                    };
                    slab_insert_gap(
                        &mut page,
                        0,
                        low,
                        usable,
                        pos,
                        ne_width(n.kind),
                        n.count as u64,
                        s as u64,
                        clen,
                        CellSrc::Leaf(rowid),
                        &payload,
                    )?;
                    assert!(matches!(
                        cmp_bytes(&(&page)[low as usize..usable as usize], &img),
                        Ordering::Equal
                    ));
                    hits_gap += 1;
                }
                SlabCheck::Direct(begin, same_span, fp) => {
                    assert!(want);
                    if let LocalEdit::Remove(s) = edit {
                        slab_remove(
                            &mut page,
                            0,
                            low,
                            usable,
                            ne_width(n.kind),
                            n.count as u64,
                            s as u64,
                            fp,
                        )?;
                        hits_rem += 1;
                    } else {
                        let mut io = SlabBytes {
                            bytes: std::mem::replace(&mut page, Bytes::new()),
                            base: 0,
                        };
                        slab_apply(
                            &mut io,
                            low,
                            usable,
                            SlabOp::Local(n, edit, begin, same_span, fp, CellSrc::Leaf(rowid)),
                            &payload,
                        )?;
                        let _ = std::mem::replace(&mut page, io.bytes);
                        if matches!(edit, LocalEdit::Swap(_)) {
                            hits_swap += 1;
                        }
                    }
                    assert!(matches!(
                        cmp_bytes(&(&page)[low as usize..usable as usize], &img),
                        Ordering::Equal
                    ));
                }
            }
        }
        assert!(hits_gap > 10 && hits_swap > 20 && hits_rem > 50);
    }
    Ok(())
}

#[test]
fn page_leaf_count_fast_matches_page_layout_on_freeblock_free_table_leaves_and_rejects_edge_headers()
-> TestResult {
    let mut buf = vec![0; 512];
    buf[0] = PAGE_LEAF_TABLE;
    buf[5] = 0x02;
    buf[6] = 0x00;
    assert!(page_leaf_count_fast(&buf, 512) == Some(0));
    buf[4] = 3;
    buf[5] = 0x01;
    buf[6] = 0xf4;
    buf[7] = 60;
    assert!(page_leaf_count_fast(&buf, 512) == Some(3));
    assert_eq!(page_layout(&buf, 0)?.count, 3);
    // start=0 encodes MAX_PAGE_SIZE (65536): rejected on 512 B, accepted on 65536 B when count=0.
    buf[4] = 0;
    buf[5] = 0;
    buf[6] = 0;
    buf[7] = 0;
    assert!(matches!(page_leaf_count_fast(&buf, 512), None));
    assert!(matches!(page_layout(&buf, 0), Err(Error::Corrupt)));
    let mut big = vec![0; 65_536];
    big[0] = PAGE_LEAF_TABLE;
    assert!(page_leaf_count_fast(&big, 65_536) == Some(0));
    assert_eq!(page_layout(&big, 0)?.content, MAX_PAGE_SIZE);
    // Multi-byte cell count (258 = 0x0102) checks the high byte of count.
    big[3] = 0x01;
    big[4] = 0x02;
    big[5] = 0x80;
    big[6] = 0x00;
    assert!(page_leaf_count_fast(&big, 65_536) == Some(258));
    assert_eq!(page_layout(&big, 0)?.count, 258);
    // Valid non-leaf kinds defer to page_layout and keep their kind.
    for &kind in [PAGE_INTERIOR_TABLE, PAGE_LEAF_INDEX, PAGE_INTERIOR_INDEX].iter() {
        buf[0] = kind;
        buf[1] = 0;
        buf[2] = 0;
        buf[3] = 0;
        buf[4] = 0;
        buf[5] = 0x02;
        buf[6] = 0x00;
        buf[7] = 0;
        assert!(matches!(page_leaf_count_fast(&buf, 512), None));
        assert_eq!(page_layout(&buf, 0)?.kind, kind);
    }
    // Valid freeblocks (low byte only at 0x00f0, high byte only at 0x0100) defer to page_layout.
    buf[0x00f3] = 4;
    buf[0x0103] = 4;
    let valid_freeblocks: [(u8, u8); 2] = [(0x00, 0xf0), (0x01, 0x00)];
    for &(freeblock_hi, freeblock_lo) in valid_freeblocks.iter() {
        buf[0] = PAGE_LEAF_TABLE;
        buf[1] = freeblock_hi;
        buf[2] = freeblock_lo;
        buf[3] = 0;
        buf[4] = 1;
        buf[5] = 0x00;
        buf[6] = 0xf0;
        buf[7] = 0;
        assert!(matches!(page_leaf_count_fast(&buf, 512), None));
        let h = page_layout(&buf, 0)?;
        assert!(h.kind == PAGE_LEAF_TABLE && h.count == 1);
    }
    // Corrupt headers: freeblock below content, frags > MAX_FRAG_BYTES,
    // pointer/content overlap, insufficient 4-byte-per-cell space, and short usable_len.
    let corrupt: [(u8, u8, u8, u8, u8, u8, u64); 6] = [
        (0, 1, 1, 0x01, 0xf0, 0, 512),
        (1, 0, 1, 0x01, 0xf0, 0, 512),
        (0, 0, 1, 0x01, 0xf0, 61, 512),
        (0, 0, 4, 0x00, 0x0f, 0, 512),
        (0, 0, 3, 0x01, 0xf5, 0, 512),
        (0, 0, 0, 0x00, 0x08, 0, 7),
    ];
    for &(freeblock_hi, freeblock_lo, count, start_hi, start_lo, frags, usable_len) in
        corrupt.iter()
    {
        buf[0] = PAGE_LEAF_TABLE;
        buf[1] = freeblock_hi;
        buf[2] = freeblock_lo;
        buf[3] = 0;
        buf[4] = count;
        buf[5] = start_hi;
        buf[6] = start_lo;
        buf[7] = frags;
        assert!(matches!(page_leaf_count_fast(&buf, usable_len), None));
        assert!(matches!(
            page_layout(&(&buf)[..usable_len as usize], 0),
            Err(Error::Corrupt)
        ));
    }
    buf[0] = PAGE_LEAF_TABLE;
    buf[1] = 0;
    buf[2] = 0;
    buf[4] = 0;
    buf[5] = 0x02;
    buf[6] = 0;
    buf[7] = 0;
    assert!(matches!(page_leaf_count_fast(&buf, 1024), None));
    // page_interior_child reads cell-0 and right-most child, and rejects bad offsets/indices.
    buf[0] = PAGE_INTERIOR_TABLE;
    buf[4] = 1;
    buf[5] = 0x01;
    buf[6] = 0xf0;
    buf[11] = 9;
    buf[12] = 0x01;
    buf[13] = 0xf0;
    buf[0x01f3] = 7;
    let ih = page_layout(&buf, 0)?;
    assert!(page_interior_child(ih, &buf, 0, 0) == Some(7));
    assert!(page_interior_child(ih, &buf, 0, 1) == Some(9));
    assert!(matches!(page_interior_child(ih, &buf, 0, 2), None));
    buf[12] = 0x01;
    buf[13] = 0xef;
    assert!(matches!(page_interior_child(ih, &buf, 0, 0), None));
    buf[12] = 0x01;
    buf[13] = 0xfd;
    assert!(matches!(page_interior_child(ih, &buf, 0, 0), None));
    Ok(())
}
