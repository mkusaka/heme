use super::*;

// Leaf acceptance for the local edit planner (node.blood). Pages are built
// with the spine's encode_node; every expected layout follows SQLite's
// allocateSpace / pageFindSlot / freeSpace / defragmentPage.
/// Table-leaf cells (rowid, payload length) packed into a 2-page-sized image
/// of page id at size S with reserved bytes R; payload byte k of row r is r + k.
pub fn ne_table(id: u32, size: u64, reserved: u8, rows: &[(i64, u64)]) -> Result<Bytes, Error> {
    let g = geometry(size, reserved)?;
    let mut nb = neighborhood_new();
    let mut body = Bytes::new();
    for &row in rows.iter() {
        let (r, n) = row;
        let payload = ne_payload(r, n);
        cell_body(
            NodeKind::TableLeaf,
            Some(r),
            &payload,
            None,
            g.usable,
            &mut body,
        )?;
        nb_push(&mut nb, &body, None, Some(r))?;
    }
    bl_single(&mut nb);
    let site: NodeSite = NodeSite::Root(pg(id));
    let mut out = encoded_new();
    encode_node(&nb, 0, NodeKind::TableLeaf, g.usable as u32, site, &mut out)?;
    let mut page = vec![0; size as usize];
    for i in 0..100u64 {
        if id == 1 {
            page[i as usize] = (i * 7 + 3) as u8;
        }
    }
    copy_bytes(
        &mut page,
        page_header_off(id),
        &out.bytes,
        0,
        out.bytes.len() as u64,
    );
    for j in g.usable..size {
        page[j as usize] = 0xa5;
    }
    Ok(page)
}

pub fn ne_payload(r: i64, n: u64) -> Bytes {
    let mut b = Bytes::new();
    for k in 0..n {
        b.push(((r as u64 + k) & 0xff) as u8);
    }
    b
}

/// The stored table-leaf cell for (r, n).
pub fn ne_cell(r: i64, n: u64) -> Result<Bytes, Error> {
    let mut out = Bytes::new();
    let payload = ne_payload(r, n);
    cell_body(NodeKind::TableLeaf, Some(r), &payload, None, 512, &mut out)?;
    Ok(out)
}

/// Plan, then apply through the same validated program runner patch_page uses.
pub fn ne_edit(
    page: &mut Bytes,
    id: u32,
    g: Geometry,
    spec: &TreeSpec,
    edit: LocalEdit,
    cell: &[u8],
) -> Result<bool, Error> {
    let mut tmp = layout_new();
    let mut out = encoded_new();
    let fits = plan_edit(page, pg(id), g, spec, edit, cell, &mut tmp, &mut out)?;
    if !fits {
        if !out.ops.is_empty() {
            return Err(Error::Corrupt);
        }
        return Ok(false);
    }
    run_program(page, page_header_off(id), g.usable, &out.ops, &out.bytes)?;
    Ok(true)
}

pub fn ne_node(page: &Bytes, id: u32, g: Geometry, spec: &TreeSpec) -> Result<Node, Error> {
    let mut tmp = layout_new();
    check_node(page, pg(id), g, spec, &mut tmp)
}

pub fn ne_be16(page: &Bytes, at: u64) -> Result<u64, Error> {
    Ok(be16(page, at)? as u64)
}

/// Directory entries of a node with header at h.
pub fn ne_ptrs(page: &Bytes, h: u64, width: u64) -> Result<Vec<u64>, Error> {
    let n = ne_be16(page, h + 3)?;
    let mut out: Vec<u64> = Vec::new();
    for i in 0..n {
        out.push(ne_be16(page, h + width + 2 * i)?);
    }
    Ok(out)
}

pub fn ne_ptrs_are(page: &Bytes, h: u64, want: &[u64]) -> Result<bool, Error> {
    let got = ne_ptrs(page, h, 8)?;
    Ok(ne_same(&got, want))
}

pub fn ne_same(a: &[u64], b: &[u64]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() as u64 {
        if a[i as usize] != b[i as usize] {
            return false;
        }
    }
    true
}

pub fn ne_four() -> Result<Bytes, Error> {
    ne_table(2, 512, 0, &[(1, 10), (2, 20), (3, 30), (4, 40)])
}

#[test]
fn node_edit_removal_frees_a_block_merges_its_neighbors_and_finally_raises_the_content_start()
-> TestResult {
    let g = geometry(512, 0)?;
    let spec = tt_table(2);
    let mut page = ne_four()?;
    assert!(ne_ptrs_are(&page, 0, &[500, 478, 446, 404])?);
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Remove(1), b"")?);
    assert!(ne_ptrs_are(&page, 0, &[500, 446, 404])?);
    assert!(ne_be16(&page, 1)? == 478 && ne_be16(&page, 478)? == 0 && ne_be16(&page, 480)? == 22);
    assert!(
        ne_be16(&page, 5)? == 404 && page[7] == 0 && ne_node(&page, 2, g, &spec)?.free_bytes == 412
    );
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Remove(1), b"")?);
    assert!(ne_ptrs_are(&page, 0, &[500, 404])?);
    assert!(ne_be16(&page, 1)? == 446 && ne_be16(&page, 446)? == 0 && ne_be16(&page, 448)? == 54);
    assert_eq!(ne_node(&page, 2, g, &spec)?.free_bytes, 446);
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Remove(1), b"")?);
    assert!(ne_ptrs_are(&page, 0, &[500])?);
    assert!(
        ne_be16(&page, 1)? == 0
            && ne_be16(&page, 5)? == 500
            && ne_node(&page, 2, g, &spec)?.free_bytes == 490
    );
    Ok(())
}

#[test]
fn node_edit_insertion_takes_the_end_of_a_fitting_freeblock_then_a_whole_block_with_its_leftover_as_fragments()
-> TestResult {
    let g = geometry(512, 0)?;
    let spec = tt_table(2);
    let mut page = ne_four()?;
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Remove(1), b"")?);
    let small = ne_cell(2, 4)?;
    assert_eq!(small.len() as u64, 6);
    assert!(ne_edit(
        &mut page,
        2,
        g,
        &spec,
        LocalEdit::Insert(1),
        &small
    )?);
    assert!(ne_ptrs_are(&page, 0, &[500, 494, 446, 404])?);
    assert!(ne_be16(&page, 1)? == 478 && ne_be16(&page, 480)? == 16 && page[7] == 0);
    assert!(&page[494..500] == &small);
    assert_eq!(ne_node(&page, 2, g, &spec)?.free_bytes, 404);
    let mid = ne_cell(5, 12)?;
    assert_eq!(mid.len() as u64, 14);
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Insert(4), &mid)?);
    assert!(ne_ptrs_are(&page, 0, &[500, 494, 446, 404, 478])?);
    assert!(ne_be16(&page, 1)? == 0 && page[7] == 2 && ne_be16(&page, 5)? == 404);
    assert!(&page[478..492] == &mid);
    assert_eq!(ne_node(&page, 2, g, &spec)?.free_bytes, 388);
    Ok(())
}

#[test]
fn node_edit_an_insert_with_enough_total_space_but_no_fitting_hole_compacts_the_page_first()
-> TestResult {
    let g = geometry(512, 0)?;
    let spec = tt_table(2);
    let mut rows: Vec<(i64, u64)> = Vec::new();
    for r in 1i64..11 {
        rows.push((r, 44));
    }
    let mut page = ne_table(2, 512, 0, &rows)?;
    assert_eq!(ne_be16(&page, 5)?, 52);
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Remove(1), b"")?);
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Remove(2), b"")?);
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Remove(3), b"")?);
    assert!(ne_be16(&page, 1)? == 236 && ne_node(&page, 2, g, &spec)?.free_bytes == 168);
    let wide = ne_cell(20, 58)?;
    assert_eq!(wide.len() as u64, 60);
    assert!(ne_edit(
        &mut page,
        2,
        g,
        &spec,
        LocalEdit::Insert(7),
        &wide
    )?);
    let n = ne_node(&page, 2, g, &spec)?;
    assert!(n.count == 8 && ne_be16(&page, 1)? == 0 && page[7] == 0 && ne_be16(&page, 5)? == 130);
    assert!(ne_be16(&page, 8 + 14)? == 130 && &page[130..190] == &wide);
    let huge = ne_cell(21, 200)?;
    let before = (&page).to_vec();
    assert!(!ne_edit(
        &mut page,
        2,
        g,
        &spec,
        LocalEdit::Insert(8),
        &huge
    )?);
    assert!(&page == &before);
    Ok(())
}

#[test]
fn node_edit_an_equal_size_replacement_patches_only_the_changed_byte_range() -> TestResult {
    let g = geometry(512, 0)?;
    let spec = tt_table(2);
    let mut page = ne_four()?;
    let same = ne_cell(3, 30)?;
    let mut tmp = layout_new();
    let mut out = encoded_new();
    assert!(plan_edit(
        &page,
        pg(2),
        g,
        &spec,
        LocalEdit::Swap(2),
        &same,
        &mut tmp,
        &mut out
    )?);
    assert_eq!(out.ops.len() as u64, 0);
    let mut changed = ne_cell(3, 30)?;
    for &k in [12u64, 13, 14].iter() {
        changed[k as usize] = 0xee;
    }
    assert!(plan_edit(
        &page,
        pg(2),
        g,
        &spec,
        LocalEdit::Swap(2),
        &changed,
        &mut tmp,
        &mut out
    )?);
    assert_eq!(out.ops.len() as u64, 1);
    match out.ops[0] {
        Op::Copy(dst, _, n) => {
            assert!(dst == 458 && n == 3);
        }
        _ => {
            assert!(false);
        }
    }
    run_program(&mut page, 0, 512, &out.ops, &out.bytes)?;
    assert!(&page[446..478] == &changed);
    Ok(())
}

#[test]
fn node_edit_a_size_changing_replacement_removes_then_inserts_at_the_same_slot() -> TestResult {
    let g = geometry(512, 0)?;
    let spec = tt_table(2);
    let mut page = ne_four()?;
    let grown = ne_cell(1, 30)?;
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Swap(0), &grown)?);
    assert!(ne_ptrs_are(&page, 0, &[372, 478, 446, 404])?);
    assert!(ne_be16(&page, 1)? == 500 && ne_be16(&page, 502)? == 12 && ne_be16(&page, 5)? == 372);
    assert!(&page[372..404] == &grown);
    assert_eq!(ne_node(&page, 2, g, &spec)?.count, 4);
    Ok(())
}

#[test]
fn node_edit_page_1_keeps_its_100_byte_prefix_and_every_page_keeps_its_reserved_trailer()
-> TestResult {
    let g = geometry(512, 32)?;
    let spec = tt_schema();
    let mut page = ne_table(1, 512, 32, &[(1, 10), (2, 20)])?;
    let prefix = page[..100].to_vec();
    assert!(ne_ptrs_are(&page, 100, &[468, 446])?);
    let cell = ne_cell(3, 30)?;
    assert!(ne_edit(
        &mut page,
        1,
        g,
        &spec,
        LocalEdit::Insert(2),
        &cell
    )?);
    assert!(ne_ptrs_are(&page, 100, &[468, 446, 414])?);
    assert!(ne_edit(&mut page, 1, g, &spec, LocalEdit::Remove(0), b"")?);
    let swapped = ne_cell(2, 21)?;
    assert!(ne_edit(
        &mut page,
        1,
        g,
        &spec,
        LocalEdit::Swap(0),
        &swapped
    )?);
    assert!(&page[..100] == &prefix);
    for j in 480u64..512 {
        assert_eq!(page[j as usize], 0xa5);
    }
    assert_eq!(ne_node(&page, 1, g, &spec)?.count, 2);
    Ok(())
}

#[test]
fn node_edit_branch_cells_carry_their_child_link_in_and_out() -> TestResult {
    let g = geometry(512, 0)?;
    let spec = tt_index(2);
    let mut nb = neighborhood_new();
    let mut body = Bytes::new();
    for k in 0..3u64 {
        let key = tt_key(k * 10, k as i64, 20)?;
        cell_body(NodeKind::IndexLeaf, None, &key, None, 512, &mut body)?;
        nb_push(&mut nb, &body, Some(pg((5 + k) as u32)), None)?;
    }
    nb.right = Some(pg(9));
    bl_single(&mut nb);
    let mut out = encoded_new();
    encode_node(
        &nb,
        0,
        NodeKind::IndexBranch,
        512,
        NodeSite::Root(pg(2)),
        &mut out,
    )?;
    let mut page = vec![0; 512];
    copy_bytes(&mut page, 0, &out.bytes, 0, out.bytes.len() as u64);
    let free = ne_node(&page, 2, g, &spec)?.free_bytes;
    let key = tt_key(15, 15, 20)?;
    let mut cell = Bytes::new();
    push_be32(&mut cell, 12);
    cell_body(NodeKind::IndexLeaf, None, &key, None, 512, &mut body)?;
    cell.extend_from_slice(&body);
    assert!(ne_edit(
        &mut page,
        2,
        g,
        &spec,
        LocalEdit::Insert(2),
        &cell
    )?);
    let n = ne_node(&page, 2, g, &spec)?;
    let (got, _) = tr_cell_at(&page, pg(2), g, n, 2)?;
    assert!(n.count == 4 && got.left == Some(pg(12)) && n.right == Some(pg(9)));
    assert_eq!(n.free_bytes as u64, free as u64 - 2 - cell.len() as u64);
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Remove(2), b"")?);
    assert_eq!(ne_node(&page, 2, g, &spec)?.free_bytes, free);
    Ok(())
}

#[test]
fn node_edit_a_corrupt_layout_or_slot_fails_corrupt_before_any_plan() -> TestResult {
    let g = geometry(512, 0)?;
    let spec = tt_table(2);
    let mut page = ne_four()?;
    let mut tmp = layout_new();
    let mut out = encoded_new();
    assert!(
        (match 'try_1: {
            let _ = match plan_edit(
                &page,
                pg(2),
                g,
                &spec,
                LocalEdit::Remove(4),
                b"",
                &mut tmp,
                &mut out,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    let nine = ne_cell(9, 4)?;
    assert!(
        (match 'try_2: {
            let _ = match plan_edit(
                &page,
                pg(2),
                g,
                &spec,
                LocalEdit::Insert(5),
                &nine,
                &mut tmp,
                &mut out,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Remove(1), b"")?);
    store_u16_le(&mut page, 478, 478u16.swap_bytes());
    assert!(
        (match 'try_3: {
            let _ = match plan_edit(
                &page,
                pg(2),
                g,
                &spec,
                LocalEdit::Remove(0),
                b"",
                &mut tmp,
                &mut out,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    let mut frag = ne_four()?;
    frag[7] = 61;
    assert!(
        (match 'try_4: {
            let _ = match plan_edit(
                &frag,
                pg(2),
                g,
                &spec,
                LocalEdit::Remove(0),
                b"",
                &mut tmp,
                &mut out,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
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
fn node_edit_defragment_repacks_in_directory_order_from_the_usable_end_with_a_zeroed_gap()
-> TestResult {
    let g = geometry(512, 0)?;
    let spec = tt_table(2);
    let mut page = ne_four()?;
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Remove(1), b"")?);
    let two = ne_cell(2, 4)?;
    let five = ne_cell(5, 12)?;
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Insert(1), &two)?);
    assert!(ne_edit(
        &mut page,
        2,
        g,
        &spec,
        LocalEdit::Insert(4),
        &five
    )?);
    let mut cells: Vec<Vec<u8>> = Vec::new();
    for &at in [500u64, 494, 446, 404, 478].iter() {
        cells.push(
            page[at as usize
                ..(at
                    + (if at == 500 {
                        12
                    } else if at == 494 {
                        6
                    } else if at == 446 {
                        32
                    } else if at == 404 {
                        42
                    } else {
                        14
                    })) as usize]
                .to_vec(),
        );
    }
    let mut tmp = layout_new();
    let mut out = encoded_new();
    plan_defragment(&page, pg(2), g, &spec, &mut tmp, &mut out)?;
    run_program(&mut page, 0, 512, &out.ops, &out.bytes)?;
    assert!(ne_ptrs_are(&page, 0, &[500, 494, 462, 420, 406])?);
    assert!(ne_be16(&page, 1)? == 0 && page[7] == 0 && ne_be16(&page, 5)? == 406);
    let starts = [500u64, 494, 462, 420, 406];
    for i in 0..5u64 {
        assert!(
            &page[starts[i as usize] as usize
                ..(starts[i as usize] + cells[i as usize].len() as u64) as usize]
                == &cells[i as usize]
        );
    }
    for j in 18u64..406 {
        assert_eq!(page[j as usize], 0);
    }
    assert_eq!(ne_node(&page, 2, g, &spec)?.free_bytes, 388);
    Ok(())
}

#[test]
fn node_pack_small_leaf_returns_a_whole_cell_or_nothing_when_it_must_overflow() -> TestResult {
    let row = WriteRow {
        id: 7,
        vals: vec![OwnedVal::Int(42)],
    };
    let cell = pack_small_leaf(&row, &Vec::new(), 512)?;
    assert!(!cell.is_empty());
    let (total, at) = varint(&cell, 0)?;
    let (rowid, body) = varint(&cell, at)?;
    assert_eq!(rowid as i64, 7);
    assert_eq!(total, cell.len() as u64 - body);
    let mut rec = rec_new();
    rec_fill(
        &(&cell)[body as usize..(body + total) as usize],
        1,
        &mut rec,
    )?;
    assert!(matches!(
        rec_val(&(&cell)[body as usize..(body + total) as usize], &rec, 0)?,
        Val::Int(42)
    ));
    let blob = vec![1; 2000];
    let big = WriteRow {
        id: 8,
        vals: vec![OwnedVal::Blob(blob)],
    };
    let none = pack_small_leaf(&big, &Vec::new(), 512)?;
    assert_eq!(none.len() as u64, 0);
    let text = b"x".to_vec();
    let keyed = WriteRow {
        id: -5,
        vals: vec![OwnedVal::Int(10), OwnedVal::Text(text)],
    };
    let slotted = pack_small_leaf(&keyed, &vec![-2, -1, 0], 512)?;
    assert!(&(&slotted)[slotted.len() - 6..slotted.len()] == b"\x04\x01\x00\x01\xfb\x0a");
    assert!(
        (match 'try_5: {
            let _ = match pack_small_leaf(
                &WriteRow {
                    id: 1,
                    vals: Vec::new(),
                },
                &vec![3],
                512,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Usage),
        })
    );
    assert!(
        (match 'try_6: {
            let _ = match pack_small_leaf(
                &WriteRow {
                    id: 1,
                    vals: Vec::new(),
                },
                &Vec::new(),
                100,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Usage),
        })
    );
    Ok(())
}

#[test]
fn node_edit_defragment_in_allocatespace_slides_around_at_most_two_freeblocks_and_keeps_the_fragments()
-> TestResult {
    let g = geometry(512, 0)?;
    let spec = tt_table(2);
    let mut rows: Vec<(i64, u64)> = Vec::new();
    for r in 1i64..11 {
        rows.push((r, 44));
    }
    let mut page = ne_table(2, 512, 0, &rows)?;
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Remove(1), b"")?);
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Remove(2), b"")?);
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Remove(3), b"")?);
    let leftover = ne_cell(31, 41)?;
    assert_eq!(leftover.len() as u64, 43);
    assert!(ne_edit(
        &mut page,
        2,
        g,
        &spec,
        LocalEdit::Insert(7),
        &leftover
    )?);
    // First fit took the whole 46-byte block at 236; its 3 spare bytes are fragments.
    assert!(page[7] == 3 && ne_be16(&page, 1)? == 328 && ne_be16(&page, 8 + 14)? == 236);
    let wide = ne_cell(32, 58)?;
    assert_eq!(wide.len() as u64, 60);
    assert!(ne_edit(
        &mut page,
        2,
        g,
        &spec,
        LocalEdit::Insert(8),
        &wide
    )?);
    // Two blocks and 3 <= min(4, nFree - 62) fragments: the runs slide up in
    // place and the fragments stay; the gap below the content is zeroed.
    assert!(ne_ptrs_are(
        &page,
        0,
        &[466, 420, 374, 282, 236, 190, 144, 328, 84]
    )?);
    assert!(page[7] == 3 && ne_be16(&page, 1)? == 0 && ne_be16(&page, 5)? == 84);
    for j in 26u64..84 {
        assert_eq!(page[j as usize], 0);
    }
    assert!(&page[84..144] == &wide);
    assert_eq!(ne_node(&page, 2, g, &spec)?.count, 9);
    Ok(())
}

#[test]
fn node_edit_removing_the_last_cell_resets_the_header_to_an_empty_page() -> TestResult {
    let g = geometry(512, 0)?;
    let spec = tt_table(2);
    let mut one = ne_table(2, 512, 0, &[(1, 30)])?;
    assert!(ne_edit(&mut one, 2, g, &spec, LocalEdit::Remove(0), b"")?);
    assert!(
        ne_be16(&one, 1)? == 0 && ne_be16(&one, 3)? == 0 && ne_be16(&one, 5)? == 512 && one[7] == 0
    );
    assert_eq!(ne_node(&one, 2, g, &spec)?.free_bytes, 504);
    Ok(())
}

#[test]
fn node_edit_an_equal_size_replacement_of_an_overflowing_cell_is_planned_as_drop_and_insert()
-> TestResult {
    let g = geometry(512, 0)?;
    let spec = tt_table(2);
    let mut nb = neighborhood_new();
    let mut body = Bytes::new();
    let big = ne_payload(1, 600);
    cell_body(
        NodeKind::TableLeaf,
        Some(1),
        &big,
        Some(pg(7)),
        512,
        &mut body,
    )?;
    nb_push(&mut nb, &body, None, Some(1))?;
    let small = ne_payload(2, 10);
    let mut sbody = Bytes::new();
    cell_body(NodeKind::TableLeaf, Some(2), &small, None, 512, &mut sbody)?;
    nb_push(&mut nb, &sbody, None, Some(2))?;
    bl_single(&mut nb);
    let mut enc = encoded_new();
    encode_node(
        &nb,
        0,
        NodeKind::TableLeaf,
        512,
        NodeSite::Root(pg(2)),
        &mut enc,
    )?;
    let mut page = vec![0; 512];
    copy_bytes(&mut page, 0, &enc.bytes, 0, enc.bytes.len() as u64);
    assert!(body.len() == 99 && ne_be16(&page, 8)? == 413);
    let mut same = Bytes::new();
    same.extend_from_slice(&body);
    *same.last_mut().unwrap() = 8;
    // dropCell frees [413, 512) as the head block; insertCell's first fit takes
    // it whole, so SQLite lands the new cell at the same address.
    assert!(ne_edit(&mut page, 2, g, &spec, LocalEdit::Swap(0), &same)?);
    assert!(ne_be16(&page, 8)? == 413 && ne_be16(&page, 1)? == 0 && page[7] == 0);
    assert!(&page[413..512] == &same);
    assert_eq!(ne_node(&page, 2, g, &spec)?.count, 2);
    Ok(())
}

#[test]
fn node_edit_a_freeblock_at_the_content_start_is_corrupt_before_any_plan_like_stock_sqlite()
-> TestResult {
    let g = geometry(512, 0)?;
    let spec = tt_table(3);
    let mut page = ne_table(2, 512, 0, &[(1, 99)])?;
    let start = ne_be16(&page, 5)?;
    assert_eq!(start, 411);
    // A 12-byte block at 399 with the content start also at 399.
    store_u16_le(&mut page, 1, 399u16.swap_bytes());
    store_u16_le(&mut page, 5, 399u16.swap_bytes());
    store_u16_le(&mut page, 399, 0);
    store_u16_le(&mut page, 401, 12u16.swap_bytes());
    let mut tmp = layout_new();
    assert!(
        (match 'try_7: {
            let _ = match check_node(&page, pg(2), g, &spec, &mut tmp) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    let mut out = encoded_new();
    let cell = ne_cell(2, 380)?;
    assert!(
        (match 'try_8: {
            let _ = match plan_edit(
                &page,
                pg(2),
                g,
                &spec,
                LocalEdit::Insert(1),
                &cell,
                &mut tmp,
                &mut out,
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
    // One byte higher, after the cell would start, the block is legal.
    store_u16_le(&mut page, 5, 398u16.swap_bytes());
    page[7] = 1;
    assert_eq!(check_node(&page, pg(2), g, &spec, &mut tmp)?.count, 1);
    Ok(())
}

#[test]
fn node_edit_removing_a_node_s_only_cell_is_declined_unless_that_node_may_be_empty() -> TestResult {
    let g = geometry(512, 0)?;
    let page = ne_table(2, 512, 0, &[(1, 30)])?;
    let mut tmp = layout_new();
    let mut out = encoded_new();
    // A nonroot leaf may not be emptied in place: the caller balances.
    assert!(!plan_edit(
        &page,
        pg(2),
        g,
        &tt_table(3),
        LocalEdit::Remove(0),
        b"",
        &mut tmp,
        &mut out
    )?);
    assert!(out.ops.is_empty() && out.bytes.is_empty());
    // A root leaf may.
    assert!(plan_edit(
        &page,
        pg(2),
        g,
        &tt_table(2),
        LocalEdit::Remove(0),
        b"",
        &mut tmp,
        &mut out
    )?);
    // A one-cell interior index root may not.
    let mut nb = neighborhood_new();
    let mut body = Bytes::new();
    let key = tt_key(5, 5, 10)?;
    cell_body(NodeKind::IndexBranch, None, &key, None, 512, &mut body)?;
    nb_push(&mut nb, &body, Some(pg(3)), None)?;
    nb.right = Some(pg(4));
    bl_single(&mut nb);
    let mut enc = encoded_new();
    encode_node(
        &nb,
        0,
        NodeKind::IndexBranch,
        512,
        NodeSite::Root(pg(2)),
        &mut enc,
    )?;
    let mut branch = vec![0; 512];
    copy_bytes(&mut branch, 0, &enc.bytes, 0, enc.bytes.len() as u64);
    assert!(!plan_edit(
        &branch,
        pg(2),
        g,
        &tt_index(2),
        LocalEdit::Remove(0),
        b"",
        &mut tmp,
        &mut out
    )?);
    Ok(())
}

#[test]
fn node_pack_small_leaf_refuses_a_usable_size_past_the_largest_page() -> TestResult {
    let row = WriteRow {
        id: 1,
        vals: vec![OwnedVal::Int(5)],
    };
    assert!(
        (match 'try_9: {
            let _ = match pack_small_leaf(&row, &Vec::new(), 131_072) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Usage),
        })
    );
    assert!(
        (match 'try_10: {
            let _ = match pack_small_leaf(&row, &Vec::new(), 479) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Usage),
        })
    );
    assert!(!pack_small_leaf(&row, &Vec::new(), 65_536)?.is_empty());
    Ok(())
}

#[test]
fn node_edit_ne_fb_read_rejects_sz_4_and_overlapping_or_out_of_page_nxt_pointers() -> TestResult {
    let mut page = vec![0; 512];
    // sz = 0 and sz = 3 are too small for a 4-byte freeblock header.
    store_u16_be(&mut page, 200, 0);
    store_u16_be(&mut page, 202, 0);
    assert!(matches!(
        ne_fb_read(&page, 200, 9, 512),
        Err(Error::Corrupt)
    ));
    store_u16_be(&mut page, 202, 3);
    assert!(matches!(
        ne_fb_read(&page, 200, 9, 512),
        Err(Error::Corrupt)
    ));
    // sz = 4, nxt = 0 is valid.
    store_u16_be(&mut page, 202, 4);
    let (n0, s0) = ne_fb_read(&page, 200, 9, 512)?;
    assert!(n0 == 0 && s0 == 4);
    // Overlapping or truncated nxt rejected; boundary nxt accepted.
    store_u16_be(&mut page, 202, 10);
    for &bad_nxt in [200u16, 205u16, 209u16, 509u16, 60_000u16].iter() {
        store_u16_be(&mut page, 200, bad_nxt);
        assert!(matches!(
            ne_fb_read(&page, 200, 9, 512),
            Err(Error::Corrupt)
        ));
    }
    store_u16_be(&mut page, 200, 210);
    let (n1, s1) = ne_fb_read(&page, 200, 9, 512)?;
    assert!(n1 == 210 && s1 == 10);
    store_u16_be(&mut page, 200, 508);
    let (n2, s2) = ne_fb_read(&page, 200, 9, 512)?;
    assert!(n2 == 508 && s2 == 10);
    Ok(())
}

pub fn ne_test_fp(link: u32, first: u32, after: u32, size: u32) -> FreePlan {
    FreePlan {
        link,
        first,
        after,
        size,
        frags: 0,
        write_frags: false,
        alloc_kind: 0,
    }
}

#[test]
fn node_edit_free_plan_ok_validates_bounds_link_targets_including_coalesced_link_first_and_after()
-> TestResult {
    // Valid plans: head link, prior link >= 4 bytes before first, coalesced link == first, page-1 low=100.
    assert!(free_plan_ok(ne_test_fp(1, 200, 0, 20), 0, 512, 512, 0));
    assert!(free_plan_ok(ne_test_fp(200, 200, 0, 20), 0, 512, 512, 0));
    assert!(free_plan_ok(ne_test_fp(100, 200, 220, 20), 0, 512, 512, 0));
    assert!(free_plan_ok(ne_test_fp(100, 200, 508, 20), 0, 512, 512, 0));
    assert!(free_plan_ok(ne_test_fp(1, 500, 0, 12), 0, 512, 512, 0));
    assert!(free_plan_ok(ne_test_fp(101, 200, 0, 20), 100, 512, 512, 0));
    assert!(free_plan_ok(ne_test_fp(200, 200, 0, 20), 100, 512, 512, 0));
    // Out-of-page span.
    assert!(!free_plan_ok(ne_test_fp(1, 500, 0, 13), 0, 512, 512, 0));
    // Bad link targets: header bytes other than low + 1, overlapping first, or past first.
    for &bad_link in [0u32, 2u32, 7u32, 197u32, 201u32].iter() {
        assert!(!free_plan_ok(
            ne_test_fp(bad_link, 200, 0, 20),
            0,
            512,
            512,
            0
        ));
    }
    for &bad_p1 in [100u32, 102u32, 107u32].iter() {
        assert!(!free_plan_ok(
            ne_test_fp(bad_p1, 200, 0, 20),
            100,
            512,
            512,
            0
        ));
    }
    // Bad after pointers when size > 0.
    for &bad_after in [10u32, 219u32, 509u32, 60_000u32].iter() {
        assert!(!free_plan_ok(
            ne_test_fp(1, 200, bad_after, 20),
            0,
            512,
            512,
            0
        ));
    }
    // size == 0 branch: preserves end bound and validates after strictly past end.
    assert!(free_plan_ok(ne_test_fp(0, 300, 0, 0), 0, 512, 512, 0));
    assert!(free_plan_ok(ne_test_fp(0, 300, 340, 0), 0, 512, 512, 0));
    assert!(free_plan_ok(ne_test_fp(0, 300, 508, 0), 0, 512, 512, 0));
    assert!(!free_plan_ok(ne_test_fp(0, 300, 300, 0), 0, 512, 512, 0));
    assert!(!free_plan_ok(ne_test_fp(0, 300, 200, 0), 0, 512, 512, 0));
    assert!(!free_plan_ok(ne_test_fp(0, 300, 509, 0), 0, 512, 512, 0));
    assert!(free_plan_ok(
        ne_test_fp(0, 65_536, 0, 0),
        0,
        65_536,
        65_536,
        0
    ));
    assert!(!free_plan_ok(
        ne_test_fp(0, 65_536, 100, 0),
        0,
        65_536,
        65_536,
        0
    ));
    // slab_remove leaves page bytes untouched when free_plan_ok rejects a plan.
    let mut buf = vec![0; 512];
    buf[0] = PAGE_LEAF_TABLE;
    store_u16_be(&mut buf, 3, 1);
    let mut snap = Bytes::new();
    snap.extend_from_slice(&buf);
    assert!(matches!(
        slab_remove(&mut buf, 0, 0, 512, 8, 1, 0, ne_test_fp(2, 200, 0, 20)),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        slab_remove(&mut buf, 0, 0, 512, 8, 1, 0, ne_test_fp(1, 500, 0, 16)),
        Err(Error::Corrupt)
    ));
    assert!(&buf == &snap);
    Ok(())
}
