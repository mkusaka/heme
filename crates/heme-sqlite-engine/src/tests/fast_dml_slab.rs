use super::*;

pub fn w8_open(path: &str, fast: bool) -> Result<Database, Error> {
    let mut db = Database::open_writer(path, "")?;
    db.session.pager.fast_paths = fast;
    Ok(db)
}

pub fn w8_exec_args(db: &mut Database, sql: &str, args: &[OwnedVal]) -> Result<(), Error> {
    let mut st = db.prepare(sql)?;
    let run = 'try_1: {
        for i in 0..args.len() as u64 {
            match st.bind((i + 1) as u32, &args[i as usize]) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        Ok(match fd_step(&mut st, db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        })
    };
    checked_finish(st, db)?;
    match run {
        Ok(r) => {
            if r != StepResult::Done {
                return Err(Error::Corrupt);
            };
            Ok(())
        }
        Err(e) => Err(e),
    }
}

pub fn w8_try_args(db: &mut Database, sql: &str, args: &[OwnedVal]) -> Result<bool, Error> {
    let mut st = db.prepare(sql)?;
    let run = 'try_2: {
        for i in 0..args.len() as u64 {
            match st.bind((i + 1) as u32, &args[i as usize]) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
        }
        let _ = match fd_step(&mut st, db) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(())
    };
    checked_finish(st, db)?;
    Ok(matches!(run, Ok(_)))
}

pub fn w8_exact_free(page: &[u8], low: u64, n: Node) -> u32 {
    let gap = low + ne_width(n.kind) + 2 * n.count as u64;
    let mut total = n.content as u64 - gap + page[(low + 7) as usize] as u64;
    let mut cur = load_u16_be(page, low + 1) as u64;
    while cur != 0 {
        let (nxt, sz) = ne_fb_pair(page, cur);
        total += sz;
        cur = nxt;
    }
    total as u32
}

pub fn w8_apply_swap_known(
    page: &mut Bytes,
    low: u64,
    usable: u64,
    n: Node,
    slot: u32,
    begin: u64,
    same_span: bool,
    fp: FreePlan,
    rowid: i64,
    payload: &[u8],
) -> Result<(), Error> {
    let mut io = SlabBytes {
        bytes: std::mem::replace(page, Bytes::new()),
        base: 0,
    };
    let r = slab_apply(
        &mut io,
        low,
        usable,
        SlabOp::Local(
            n,
            LocalEdit::Swap(slot),
            begin,
            same_span,
            fp,
            CellSrc::Leaf(rowid),
        ),
        payload,
    );
    let _ = std::mem::replace(page, io.bytes);
    if let Err(e) = r {
        return Err(e);
    };
    Ok(())
}

#[test]
fn slab_copy_bytes_slice_put_varint_fd_int_be_and_fd_put_int_at_cover_all_widths_and_boundaries()
-> TestResult {
    let mut dst = vec![0; 128];
    let mut src = vec![0; 128];
    for i in 0..128u64 {
        src[i as usize] = ((i * 73 + 19) & 0xff) as u8;
    }
    for &n in [
        0u64, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 17, 23, 24, 25, 31, 32, 33, 48, 64,
    ]
    .iter()
    {
        for &off in [0u64, 1, 3, 7, 8].iter() {
            for k in 0..128u64 {
                dst[k as usize] = 0xa5;
            }
            let slice = &src[5..(5 + n) as usize];
            slab_copy_bytes(&mut dst, off, slice);
            for k in 0..off {
                assert_eq!(dst[k as usize], 0xa5);
            }
            for k in 0..n {
                assert_eq!(dst[(off + k) as usize], slice[k as usize]);
            }
            for k in (off + n)..128 {
                assert_eq!(dst[k as usize], 0xa5);
            }
        }
    }
    for &v in [
        0u64,
        1,
        0x7f,
        0x80,
        0x3fff,
        0x4000,
        0x1fffff,
        0x200000,
        0x0fffffff,
        0x7fff_ffff_ffff_ffff,
        u64::MAX,
    ]
    .iter()
    {
        let mut ref_v = Bytes::new();
        put_varint(&mut ref_v, v);
        let mut buf = vec![0; 16];
        let end = {
            let bs = &mut buf[..16];
            slice_put_varint(bs, 2, v)
        };
        assert_eq!(end, 2 + ref_v.len() as u64);
        assert!(matches!(
            cmp_bytes(&buf[2..end as usize], &ref_v),
            Ordering::Equal
        ));
    }
    for &iv in [
        i64::MIN,
        -140_737_488_355_329,
        -140_737_488_355_328,
        -2_147_483_649,
        -2_147_483_648,
        -8_388_609,
        -8_388_608,
        -32769,
        -32768,
        -129,
        -128,
        -2,
        -1,
        0,
        1,
        2,
        127,
        128,
        32767,
        32768,
        8_388_607,
        8_388_608,
        2_147_483_647,
        2_147_483_648,
        140_737_488_355_327,
        140_737_488_355_328,
        i64::MAX,
    ]
    .iter()
    {
        let ty = serial_int(iv);
        let w = tr_int_width(ty);
        let mut ref_b = Bytes::new();
        tr_put_int(&mut ref_b, iv, w);
        let mut buf = vec![0; 16];
        fd_put_int_at(&mut buf, 3, iv, w);
        assert!(matches!(
            cmp_bytes(&buf[3..(3 + w) as usize], &ref_b),
            Ordering::Equal
        ));
        assert_eq!(fd_int_be(&buf, 3, ty), iv);
        assert_eq!(fd_int_be(&buf[..(3 + w) as usize], 3, ty), iv);
    }
    Ok(())
}

pub fn w8_page_op_churn(pid_raw: u32, usable: u64, t: &mut Tape) -> Result<(), Error> {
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
    let mut ref_img = Bytes::new();
    let mut out_img = Bytes::new();
    let mut cell = Bytes::new();
    let mut payload = Bytes::new();
    let mut check = layout_scratch();
    let (mut packed, mut slide, mut noroom, mut swaps) = (0u64, 0u64, 0u64, 0u64);
    for step in 0..1200u64 {
        let n = check_node(&page, pid, g, &spec, &mut check)?;
        let r1 = t.pick_any();
        let pick = r1 % 10;
        let slot = if n.count == 0 {
            0u32
        } else {
            ((r1 >> 8) % n.count as u64) as u32
        };
        let r2 = t.pick_any();
        let size = if step % 23 == 0 {
            1u64
        } else if n.count > 8 && pick >= 3 {
            4 + r2 % 14
        } else {
            10 + r2 % 20
        };
        payload.clear();
        for k in 0..size {
            payload.push((k * 17 + step) as u8);
        }
        let rowid = if step % 19 == 0 {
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
        let edit = if n.count == 0 || pick < 3 {
            let ins_slot = if step % 7 == 0 {
                0u32
            } else if step % 7 == 1 {
                n.count
            } else {
                slot
            };
            LocalEdit::Insert(ins_slot)
        } else if pick == 3 {
            LocalEdit::Remove(slot)
        } else {
            LocalEdit::Swap(slot)
        };
        let want = fd_image(&page, low, usable, n, edit, &cell, &mut ref_img)?;
        let sc = if let LocalEdit::Swap(s) = edit {
            let beg = load_u16_be(&page, n.first as u64 + 2 * s as u64) as u64;
            let (_, end, whole) =
                ne_span(&(&page)[low as usize..usable as usize], low, beg, usable)?;
            if !whole {
                t.show("step", step);
                return Err(Error::Corrupt);
            }
            slab_check_swap_known(
                &page,
                low,
                usable,
                8,
                n.count as u64,
                n.content as u64,
                beg,
                end - beg,
                CellSrc::Leaf(rowid),
                &payload,
                cell.len() as u64,
            )?
        } else {
            slab_check_edit(
                &page,
                pid,
                g,
                &spec,
                n,
                edit,
                CellSrc::Leaf(rowid),
                &payload,
            )?
        };
        match sc {
            SlabCheck::Noop => {
                let same = matches!(
                    cmp_bytes(&(&page)[low as usize..usable as usize], &ref_img),
                    Ordering::Equal
                );
                if !(want && same) {
                    t.show("step", step);
                    return Err(Error::Corrupt);
                }
            }
            SlabCheck::Reject => {
                if want {
                    t.show("step", step);
                    return Err(Error::Corrupt);
                }
            }
            SlabCheck::DirectGap(pos, clen) => {
                if !want {
                    t.show("step", step);
                    return Err(Error::Corrupt);
                }
                let LocalEdit::Insert(s) = edit else {
                    t.show("step", step);
                    return Err(Error::Corrupt);
                };
                slab_insert_gap(
                    &mut page,
                    0,
                    low,
                    usable,
                    pos,
                    8,
                    n.count as u64,
                    s as u64,
                    clen,
                    CellSrc::Leaf(rowid),
                    &payload,
                )?;
                let same = matches!(
                    cmp_bytes(&(&page)[low as usize..usable as usize], &ref_img),
                    Ordering::Equal
                );
                if !same {
                    t.show("step", step);
                    return Err(Error::Corrupt);
                }
            }
            SlabCheck::Direct(begin, same_span, fp) => {
                if !want {
                    t.show("step", step);
                    return Err(Error::Corrupt);
                }
                match edit {
                    LocalEdit::Remove(s) => {
                        slab_remove(&mut page, 0, low, usable, 8, n.count as u64, s as u64, fp)?
                    }
                    LocalEdit::Swap(s) => {
                        w8_apply_swap_known(
                            &mut page, low, usable, n, s, begin, same_span, fp, rowid, &payload,
                        )?;
                        swaps += 1;
                    }
                    LocalEdit::Insert(_) => {
                        let mut io = SlabBytes {
                            bytes: std::mem::replace(&mut page, Bytes::new()),
                            base: 0,
                        };
                        let r = slab_apply(
                            &mut io,
                            low,
                            usable,
                            SlabOp::Local(n, edit, begin, same_span, fp, CellSrc::Leaf(rowid)),
                            &payload,
                        );
                        let _ = std::mem::replace(&mut page, io.bytes);
                        if let Err(e) = r {
                            return Err(e);
                        }
                    }
                }
                let same = matches!(
                    cmp_bytes(&(&page)[low as usize..usable as usize], &ref_img),
                    Ordering::Equal
                );
                if !same {
                    t.show("step", step);
                    return Err(Error::Corrupt);
                }
            }
            SlabCheck::Fallback => {
                let dp = plan_defrag_image(
                    &page,
                    pid,
                    g,
                    n,
                    edit,
                    CellSrc::Leaf(rowid),
                    &payload,
                    &mut out_img,
                )?;
                match dp {
                    DefragPlan::NoRoom => {
                        if want {
                            t.show("step", step);
                            return Err(Error::Corrupt);
                        }
                        noroom += 1;
                    }
                    DefragPlan::Packed => {
                        if !want {
                            t.show("step", step);
                            return Err(Error::Corrupt);
                        }
                        let same = matches!(cmp_bytes(&out_img, &ref_img), Ordering::Equal);
                        if !same {
                            t.show("step", step);
                            return Err(Error::Corrupt);
                        }
                        copy_bytes(&mut page, low, &out_img, 0, usable - low);
                        packed += 1;
                    }
                    DefragPlan::Slide => {
                        slide += 1;
                        if want {
                            copy_bytes(&mut page, low, &ref_img, 0, usable - low);
                        }
                    }
                }
            }
        }
    }
    if !(swaps > 100 && packed > 0) {
        t.show("swaps", swaps);
        t.show("packed", packed);
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn w8_trial_ok(t: &mut Tape, res: Result<bool, Error>) -> bool {
    match res {
        Ok(ok) => ok,
        Err(err) => {
            t.show("err", err);
            false
        }
    }
}

pub fn w8_page_op_churn_trial(pid_raw: u32, usable: u64, t: &mut Tape) -> bool {
    let res = match 'try_3: {
        let _ = match w8_page_op_churn(pid_raw, usable, t) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(Ok(true))
    } {
        Ok(v) => v,
        Err(e) => Err(e),
    };
    w8_trial_ok(t, res)
}

#[test]
fn plan_defrag_image_and_slab_check_swap_known_match_fd_image_byte_for_byte() -> TestResult {
    for &(pid_raw, usable) in [(3u32, 512u64), (1u32, 512u64), (4u32, 1024u64)].iter() {
        let seed = 0x9e3779b97f4a7c15 ^ pid_raw as u64 ^ usable;
        property(
            &Str::from(format!("w8_page_op_churn_{pid_raw}_{usable}")),
            seed,
            1,
            |t: &mut Tape| {
                t.show("pid", pid_raw);
                t.show("usable", usable);
                w8_page_op_churn_trial(pid_raw, usable, t)
            },
        );
    }
    Ok(())
}

#[test]
fn slab_check_swap_known_and_plan_defrag_image_handle_frags_57_first_fit_slack_and_corrupt_chains()
-> TestResult {
    let g = geometry(512, 0)?;
    let spec = layout_tree(3, TreeKind::Rowids(TableId { raw: 0 }));
    let mut check = layout_scratch();
    // Header [0,8), 4 ptrs [8,16), content=18 (gap_free=2), frags=58 at [454,512).
    // cell 0 [18,30) len 12, fb1 [30,42) size 12, cell 1 [42,54) len 12, fb2 [54,74) size 20,
    // cell 2 [74,442) len 368 (payload 365 = 0x82 0x6d), cell 3 [442,454) len 12.
    let mut b2 = vec![0; 512];
    b2[0] = PAGE_LEAF_TABLE;
    store_u16_be(&mut b2, 1, 30);
    store_u16_be(&mut b2, 3, 4);
    store_u16_be(&mut b2, 5, 18);
    b2[7] = 58;
    store_u16_be(&mut b2, 8, 18);
    store_u16_be(&mut b2, 10, 42);
    store_u16_be(&mut b2, 12, 74);
    store_u16_be(&mut b2, 14, 442);
    b2[18] = 10;
    b2[19] = 1;
    store_u16_be(&mut b2, 30, 54);
    store_u16_be(&mut b2, 32, 12);
    b2[42] = 10;
    b2[43] = 2;
    store_u16_be(&mut b2, 54, 0);
    store_u16_be(&mut b2, 56, 20);
    b2[74] = 0x82;
    b2[75] = 0x6d;
    b2[76] = 3;
    b2[442] = 10;
    b2[443] = 4;
    let n2 = check_node(&b2, pg(3), g, &spec, &mut check)?;
    // Case A: nbyte=10 -> fb1 slack = 2 < 4 (with frags=58) -> must defrag even though fb2=20!
    let pay8 = *b"\x01\x01\x02\x03\x04\x05\x06\x07";
    let sc = slab_check_swap_known(&b2, 0, 512, 8, 4, 18, 442, 12, CellSrc::Leaf(4), &pay8, 10)?;
    assert!(matches!(sc, SlabCheck::Fallback));
    let mut out_img = Bytes::new();
    let dp = plan_defrag_image(
        &b2,
        pg(3),
        g,
        n2,
        LocalEdit::Swap(3),
        CellSrc::Leaf(4),
        &pay8,
        &mut out_img,
    )?;
    assert!(matches!(dp, DefragPlan::Packed));
    let mut cell10 = Bytes::new();
    cell_body(NodeKind::TableLeaf, Some(4), &pay8, None, 512, &mut cell10)?;
    let mut ref_img = Bytes::new();
    assert!(fd_image(
        &b2,
        0,
        512,
        n2,
        LocalEdit::Swap(3),
        &cell10,
        &mut ref_img
    )?);
    assert!(matches!(cmp_bytes(&out_img, &ref_img), Ordering::Equal));
    // Case B: nbyte=8 -> fb1 slack = 4 >= 4 -> takes .Direct without defrag, matching fd_image!
    let pay6 = *b"\x01\x01\x02\x03\x04\x05";
    let sc2 = slab_check_swap_known(&b2, 0, 512, 8, 4, 18, 442, 12, CellSrc::Leaf(4), &pay6, 8)?;
    let SlabCheck::Direct(beg2, same2, fp2) = sc2 else {
        assert!(false);
        return Ok(());
    };
    assert!(!same2);
    let mut copy_b = Bytes::new();
    copy_b.extend_from_slice(&b2);
    w8_apply_swap_known(&mut copy_b, 0, 512, n2, 3, beg2, same2, fp2, 4, &pay6)?;
    let mut cell8 = Bytes::new();
    cell_body(NodeKind::TableLeaf, Some(4), &pay6, None, 512, &mut cell8)?;
    assert!(fd_image(
        &b2,
        0,
        512,
        n2,
        LocalEdit::Swap(3),
        &cell8,
        &mut ref_img
    )?);
    assert!(matches!(cmp_bytes(&copy_b, &ref_img), Ordering::Equal));
    // Case C: corrupt tail freeblock (cycle back to 30) must fail Corrupt even when can_gap is true.
    let mut bad = vec![0; 512];
    bad[0] = PAGE_LEAF_TABLE;
    store_u16_be(&mut bad, 1, 220);
    store_u16_be(&mut bad, 3, 2);
    store_u16_be(&mut bad, 5, 200); // gap=12, huge gap_free=188 (can_gap=true)
    bad[7] = 0;
    store_u16_be(&mut bad, 8, 200);
    bad[200] = 10;
    bad[201] = 1; // cell 0 [200,212)
    store_u16_be(&mut bad, 10, 260);
    bad[260] = 10;
    bad[261] = 2; // cell 1 [260,272)
    store_u16_be(&mut bad, 220, 240);
    store_u16_be(&mut bad, 222, 6); // fb1 size 6 (< nbyte=16)
    store_u16_be(&mut bad, 240, 220);
    store_u16_be(&mut bad, 242, 6); // fb2 cycles backward to 220!
    let pay14 = *b"0123456789abcd";
    assert!(matches!(
        slab_check_swap_known(
            &bad,
            0,
            512,
            8,
            2,
            200,
            200,
            12,
            CellSrc::Leaf(1),
            &pay14,
            16
        ),
        Err(Error::Corrupt)
    ));
    // Out-of-bounds freeblock size fails Corrupt.
    store_u16_be(&mut bad, 240, 0);
    store_u16_be(&mut bad, 242, 400);
    assert!(matches!(
        slab_check_swap_known(
            &bad,
            0,
            512,
            8,
            2,
            200,
            200,
            12,
            CellSrc::Leaf(1),
            &pay14,
            16
        ),
        Err(Error::Corrupt)
    ));
    // plan_defrag_image rejects corrupt tail too.
    let bad_n = Node {
        kind: NodeKind::TableLeaf,
        first: 8,
        count: 2,
        content: 200,
        right: None,
        free_bytes: 0,
    };
    assert!(matches!(
        plan_defrag_image(
            &bad,
            pg(3),
            g,
            bad_n,
            LocalEdit::Swap(0),
            CellSrc::Leaf(1),
            &pay14,
            &mut out_img
        ),
        Err(Error::Corrupt)
    ));
    Ok(())
}

pub fn w8_remove_counted_walk(t: &mut Tape) -> Result<(), Error> {
    let g = geometry(512, 0)?;
    let root_spec = layout_tree(3, TreeKind::Rowids(TableId { raw: 0 }));
    let child_spec = layout_tree(2, TreeKind::Rowids(TableId { raw: 0 }));
    let mut page = fd_leaf(3, 512);
    let mut check = layout_scratch();
    let mut cell = Bytes::new();
    let mut payload = Bytes::new();
    for i in 0..24u64 {
        payload.clear();
        for k in 0..10u64 {
            payload.push((i + k) as u8);
        }
        cell_body(
            NodeKind::TableLeaf,
            Some((i + 1) as i64),
            &payload,
            None,
            512,
            &mut cell,
        )?;
        let mut img = Bytes::new();
        let n = check_node(&page, pg(3), g, &root_spec, &mut check)?;
        if fd_image(
            &page,
            0,
            512,
            n,
            LocalEdit::Insert(i as u32),
            &cell,
            &mut img,
        )? {
            copy_bytes(&mut page, 0, &img, 0, 512);
        }
    }
    let mut cached_free: Option<u32> = None;
    let mut quiet_hits = 0u64;
    let mut rebal = false;
    for step in 0..30u64 {
        let n = check_node(&page, pg(3), g, &child_spec, &mut check)?;
        if n.count == 0 {
            t.show("step", step);
            return Err(Error::Corrupt);
        }
        let slot = (t.pick_any() % n.count as u64) as u32;
        let begin = load_u16_be(&page, 8 + 2 * slot as u64) as u64;
        let (_, end, _) = ne_span(&page, 0, begin, 512)?;
        let stored = end - begin;
        let mut out_c: Option<u32> = None;
        let mut out_u: Option<u32> = None;
        let fp_c = slab_check_remove_counted(
            &page,
            pg(3),
            g,
            &child_spec,
            n,
            slot,
            begin,
            stored,
            cached_free,
            &mut out_c,
        )?;
        let fp_u = slab_check_remove_counted(
            &page,
            pg(3),
            g,
            &child_spec,
            n,
            slot,
            begin,
            stored,
            None,
            &mut out_u,
        )?;
        match (fp_c, fp_u) {
            (Some(pc), Some(pu)) => {
                if !(pc.link == pu.link
                    && pc.first == pu.first
                    && pc.after == pu.after
                    && pc.size == pu.size
                    && pc.frags == pu.frags
                    && pc.write_frags == pu.write_frags)
                {
                    t.show("step", step);
                    return Err(Error::Corrupt);
                }
                slab_remove(&mut page, 0, 0, 512, 8, n.count as u64, slot as u64, pc)?;
                let n_after = check_node(&page, pg(3), g, &child_spec, &mut check)?;
                let exact = w8_exact_free(&page, 0, n_after);
                if !(out_c == Some(exact) && out_u == Some(exact)) {
                    t.show("step", step);
                    t.show("exact", exact);
                    return Err(Error::Corrupt);
                }
                cached_free = out_c;
                quiet_hits += 1;
            }
            (None, None) => {
                rebal = true;
                break;
            }
            _ => {
                t.show("step", step);
                return Err(Error::Corrupt);
            }
        }
    }
    if !(quiet_hits > 5 && rebal) {
        t.show("quiet_hits", quiet_hits);
        t.show("rebal", rebal);
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn w8_remove_counted_walk_trial(t: &mut Tape) -> bool {
    let res = match 'try_4: {
        let _ = match w8_remove_counted_walk(t) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        Ok(Ok(true))
    } {
        Ok(v) => v,
        Err(e) => Err(e),
    };
    w8_trial_ok(t, res)
}

#[test]
fn slab_check_remove_counted_maintains_exact_free_bytes_and_matches_uncached_across_coalescing()
-> TestResult {
    property(
        "w8_remove_counted_coalesce",
        0x123456789abcdef,
        1,
        |t: &mut Tape| w8_remove_counted_walk_trial(t),
    );
    Ok(())
}

pub fn w8_leaf_cache_walk(t: &mut Tape) -> Result<(), Error> {
    let a = w8_open("/w8a", true)?;
    let mut a_scope = Scoped::new(a, Database::close);
    let a = &mut *a_scope;
    let b = w8_open("/w8b", false)?;
    let mut b_scope = Scoped::new(b, Database::close);
    let b = &mut *b_scope;
    // Use 512-byte pages so 400 rows span ~30+ pages and reliably exceed the cache_size floor (10 frames).
    let _ = a.exec("PRAGMA page_size = 512")?;
    let _ = b.exec("PRAGMA page_size = 512")?;
    let ddl =
        "CREATE TABLE t(id INTEGER PRIMARY KEY, k INT, s INT, v INT NOT NULL, r REAL, tx TEXT)";
    let _ = a.exec(ddl)?;
    let _ = b.exec(ddl)?;
    let _ = a.exec("BEGIN")?;
    let _ = b.exec("BEGIN")?;
    for i in 1..400i64 {
        let v = if i % 7 == 0 {
            0i64
        } else if i % 7 == 1 {
            1
        } else {
            (i * 1103515245 + 12345) & 0x7fffffff
        };
        let args: &[OwnedVal] = &[
            OwnedVal::Int(i),
            OwnedVal::Int(i % 10),
            OwnedVal::Int(i * 3),
            OwnedVal::Int(v),
        ];
        w8_exec_args(a, "INSERT INTO t VALUES(?1, ?2, ?3, ?4, 1.5, 'hi')", args)?;
        w8_exec_args(b, "INSERT INTO t VALUES(?1, ?2, ?3, ?4, 1.5, 'hi')", args)?;
    }
    let _ = a.exec("COMMIT")?;
    let _ = b.exec("COMMIT")?;
    // Shrink cache to force root/leaf eviction while LeafCache is hot.
    let _ = a.exec("PRAGMA cache_size=4")?;
    let _ = a.exec("BEGIN")?;
    let _ = b.exec("BEGIN")?;
    for step in 0..320u64 {
        if step == 60 {
            let _ = a.exec("SAVEPOINT s1")?;
            let _ = b.exec("SAVEPOINT s1")?;
        }
        if step == 140 {
            let _ = a.exec("SAVEPOINT s2")?;
            let _ = b.exec("SAVEPOINT s2")?;
        }
        if step == 200 {
            let _ = a.exec("ROLLBACK TO s2")?;
            let _ = b.exec("ROLLBACK TO s2")?;
        }
        if step == 240 {
            let _ = a.exec("RELEASE s1")?;
            let _ = b.exec("RELEASE s1")?;
        }
        let x = t.pick_any();
        let id = (1 + (x % 405)) as i64;
        let op = (x >> 16) % 4;
        if op == 0 {
            let nv = if step % 5 == 0 {
                0i64
            } else if step % 5 == 1 {
                1
            } else if step % 5 == 2 {
                id * 7 + 3
            } else {
                id * 100000 + 9
            };
            let args: &[OwnedVal] = &[OwnedVal::Int(id), OwnedVal::Int(nv)];
            w8_exec_args(a, "UPDATE t SET v = ?2 WHERE id = ?1", args)?;
            w8_exec_args(b, "UPDATE t SET v = ?2 WHERE id = ?1", args)?;
        } else if op == 1 {
            let args: &[OwnedVal] = &[OwnedVal::Int(id)];
            w8_exec_args(a, "UPDATE t SET v = v + 1 WHERE id = ?1", args)?;
            w8_exec_args(b, "UPDATE t SET v = v + 1 WHERE id = ?1", args)?;
        } else if op == 2 {
            let args: &[OwnedVal] = &[OwnedVal::Int(id)];
            w8_exec_args(a, "DELETE FROM t WHERE id = ?1", args)?;
            w8_exec_args(b, "DELETE FROM t WHERE id = ?1", args)?;
        } else {
            // NOT NULL refusal must match cleanly without partial mutation.
            let args: &[OwnedVal] = &[OwnedVal::Int(id), OwnedVal::Null];
            let oka = w8_try_args(a, "UPDATE t SET v = ?2 WHERE id = ?1", args)?;
            let okb = w8_try_args(b, "UPDATE t SET v = ?2 WHERE id = ?1", args)?;
            if oka != okb {
                t.show("step", step);
                t.show("id", id);
                t.show("attempt_a", oka);
                t.show("attempt_b", okb);
                return Err(Error::Corrupt);
            }
        }
        let ca = a.changes();
        let cb = b.changes();
        let ta = a.total_changes();
        let tb = b.total_changes();
        let ia = a.last_insert_rowid();
        let ib = b.last_insert_rowid();
        if !(ca == cb && ta == tb && ia == ib) {
            t.show("step", step);
            t.show("id", id);
            t.show("op", op);
            t.show("changes_a", ca);
            t.show("changes_b", cb);
            return Err(Error::Corrupt);
        }
    }
    // REAL affinity, TEXT affinity, NULL key, ADD COLUMN short record, and STRICT table.
    let _ = a.exec("UPDATE t SET r = 42 WHERE id = 10")?;
    let _ = b.exec("UPDATE t SET r = 42 WHERE id = 10")?;
    let _ = a.exec("UPDATE t SET tx = 99 WHERE id = 10")?;
    let _ = b.exec("UPDATE t SET tx = 99 WHERE id = 10")?;
    let null_args: &[OwnedVal] = &[OwnedVal::Null, OwnedVal::Int(5)];
    w8_exec_args(a, "UPDATE t SET v = ?2 WHERE id = ?1", null_args)?;
    w8_exec_args(b, "UPDATE t SET v = ?2 WHERE id = ?1", null_args)?;
    if !(a.changes() == 0 && b.changes() == 0) {
        t.show("phase", "null_key");
        return Err(Error::Corrupt);
    }
    let _ = a.exec("COMMIT")?;
    let _ = b.exec("COMMIT")?;
    let _ = a.exec("ALTER TABLE t ADD COLUMN extra INT DEFAULT 77")?;
    let _ = b.exec("ALTER TABLE t ADD COLUMN extra INT DEFAULT 77")?;
    let _ = a.exec("BEGIN; UPDATE t SET v = 123 WHERE id = 10; COMMIT")?;
    let _ = b.exec("BEGIN; UPDATE t SET v = 123 WHERE id = 10; COMMIT")?;
    if !fd_same(
        a,
        b,
        "SELECT count(*) || ':' || coalesce(sum(v), 0) || ':' || coalesce(sum(extra), 0) || ':' || coalesce(sum(typeof(r)='real'), 0) || ':' || coalesce(sum(typeof(tx)='text'), 0) FROM t",
    )? {
        t.show("phase", "alter_affinity");
        return Err(Error::Corrupt);
    }
    // Full ROLLBACK invalidates LeafCache cleanly.
    let _ = a.exec("BEGIN; UPDATE t SET v = 999999 WHERE id = 10; ROLLBACK")?;
    let _ = b.exec("BEGIN; UPDATE t SET v = 999999 WHERE id = 10; ROLLBACK")?;
    if !fd_same(a, b, "SELECT coalesce(sum(v), 0) || '' FROM t")? {
        t.show("phase", "rollback");
        return Err(Error::Corrupt);
    }
    // STRICT table + overflow blob row parity.
    let _ = a.exec("CREATE TABLE st(id INTEGER PRIMARY KEY, x INT, p TEXT) STRICT")?;
    let _ = b.exec("CREATE TABLE st(id INTEGER PRIMARY KEY, x INT, p TEXT) STRICT")?;
    let big = "z".repeat(6000);
    let ins_big = Str::from(format!(
        "BEGIN; INSERT INTO st VALUES(1, 0, '{big}'), (2, 1, 'ok'); UPDATE st SET x = x + 1 WHERE id = 1; UPDATE st SET x = 1 WHERE id = 2; UPDATE st SET x = 50000 WHERE id = 2; COMMIT"
    ));
    let _ = a.exec(&ins_big)?;
    let _ = b.exec(&ins_big)?;
    if !fd_same(
        a,
        b,
        "SELECT id || ':' || x || ':' || length(p) FROM st ORDER BY id",
    )? {
        t.show("phase", "strict");
        return Err(Error::Corrupt);
    }
    if !(fd_ok(a)? && fd_ok(b)?) {
        t.show("phase", "integrity");
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn w8_leaf_cache_walk_trial(t: &mut Tape) -> bool {
    let res = match 'try_5: {
        let _ = match w8_leaf_cache_walk(t) {
            Ok(v) => v,
            Err(e) => break 'try_5 Err(e),
        };
        Ok(Ok(true))
    } {
        Ok(v) => v,
        Err(e) => Err(e),
    };
    w8_trial_ok(t, res)
}

#[test]
fn leafcache_and_single_set_update_delete_match_fast_paths_0_across_savepoints_rollbacks_eviction_and_edge_types()
-> TestResult {
    // 0 shrink replays: each fixed DB walk takes seconds, so shrinking would exhaust the 30s test timeout before printing the trace.
    property(
        "w8_leaf_cache_churn",
        0xdeadbeef12345678,
        1,
        |t: &mut Tape| {
            let _fs = MemRoot::new();

            w8_leaf_cache_walk_trial(t)
        },
    );
    Ok(())
}

#[test]
fn fd_walk_arith1_matches_fast_paths_0_across_width_boundaries_null_text_rows_overflow_and_savepoints()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let a = w8_open("/w8sa", true)?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = w8_open("/w8sb", false)?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let ddl = "CREATE TABLE w(id INTEGER PRIMARY KEY, val)";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        let _ = a.exec("BEGIN")?;
        let _ = b.exec("BEGIN")?;
        for &(id, v) in [
            (1i64, 0i64),
            (2, 1),
            (3, 127),
            (4, -128),
            (5, 32767),
            (6, -32768),
            (7, 8_388_607),
            (8, 2_147_483_647),
        ]
        .iter()
        {
            let args: &[OwnedVal] = &[OwnedVal::Int(id), OwnedVal::Int(v)];
            w8_exec_args(a, "INSERT INTO w VALUES(?1, ?2)", args)?;
            w8_exec_args(b, "INSERT INTO w VALUES(?1, ?2)", args)?;
        }
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        // Pure int multi-boundary +7, -3, *2 inside transaction + same-width +0 noop.
        for &sql in [
            "UPDATE w SET val = val + 7",
            "UPDATE w SET val = val + 0",
            "UPDATE w SET val = val - 3",
            "UPDATE w SET val = val * 2",
        ]
        .iter()
        {
            let oa = a.exec(sql)?;
            let ob = b.exec(sql)?;
            assert!(oa.changes == ob.changes && a.total_changes() == b.total_changes());
            assert!(fd_same(
                a,
                b,
                "SELECT group_concat(id || '=' || typeof(val) || ':' || val, ',') FROM w"
            )?);
        }
        // Savepoint rollback after unfiltered scan update.
        let _ = a.exec("BEGIN; SAVEPOINT p; UPDATE w SET val = val + 11; ROLLBACK TO p; COMMIT")?;
        let _ = b.exec("BEGIN; SAVEPOINT p; UPDATE w SET val = val + 11; ROLLBACK TO p; COMMIT")?;
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || '=' || val, ',') FROM w"
        )?);
        // Mixed NULL and TEXT rows (must fall back cleanly without double-updating).
        let _ = a.exec("INSERT INTO w VALUES(9, NULL), (10, 'abc'), (11, 100)")?;
        let _ = b.exec("INSERT INTO w VALUES(9, NULL), (10, 'abc'), (11, 100)")?;
        let oa2 = a.exec("UPDATE w SET val = val + 7")?;
        let ob2 = b.exec("UPDATE w SET val = val + 7")?;
        assert_eq!(oa2.changes, ob2.changes);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || '=' || typeof(val) || ':' || coalesce(val, 'N'), ',') FROM w"
        )?);
        // i64.MAX + 7 promotes to REAL via ordinary DML fallback.
        let _ = a.exec("INSERT INTO w VALUES(12, 9223372036854775807)")?;
        let _ = b.exec("INSERT INTO w VALUES(12, 9223372036854775807)")?;
        let oa3 = a.exec("UPDATE w SET val = val + 7")?;
        let ob3 = b.exec("UPDATE w SET val = val + 7")?;
        assert_eq!(oa3.changes, ob3.changes);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || '=' || typeof(val), ',') FROM w"
        )?);
        // Rowid range scan update.
        let oa4 = a.exec("UPDATE w SET val = val + 2 WHERE id >= 2 AND id <= 6")?;
        let ob4 = b.exec("UPDATE w SET val = val + 2 WHERE id >= 2 AND id <= 6")?;
        assert_eq!(oa4.changes, ob4.changes);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || '=' || val, ',') FROM w WHERE id <= 8"
        )?);
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

#[test]
fn total_0_cells_fail_corrupt_in_nb_take_run_tr_rowid_hit_tr_rowid_lookup_and_fd_walk_arith1()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = w8_open("/w8z", true)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size = 512; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(10, 100), (20, 200), (30, 300)")?;
        let _ = db.exec("BEGIN")?;
        let cat_ref = db.session.catalog.clone();
        let Some(cat) = &cat_ref else {
            assert!(false);
            return Ok(());
        };
        let primary = &cat.trees[cat.tables[0].primary.raw as usize];
        let root = primary.root;
        let g = db.session.pager.pool.geometry;
        // Build a corrupt copy of the leaf where cell 1 (rowid 20) has total = 0.
        let t0 = fetch(
            &mut db.session.pager,
            root,
            VisibilityAt::Current,
            ReadHint::Seek,
        )?;
        let mut bad = Bytes::new();
        bad.extend_from_slice(&page_view(&db.session.pager, t0)?[..g.usable as usize]);
        let c1 = load_u16_be(&bad, 10) as u64;
        bad[c1 as usize] = 0; // total = 0 (invalid SQLite record)
        let n_bad = tr_table_head(&bad, root, g, primary)?;
        // nb_take_run must reject total == 0 with Corrupt.
        let mut nb = neighborhood_new();
        assert!(matches!(
            nb_take_run(&bad, root, g, n_bad, 0, n_bad.count, &mut nb, None),
            Err(Error::Corrupt)
        ));
        // Patch the live leaf image directly so tr_rowid_hit / tr_rowid_lookup / fd_walk_arith1 observe total == 0.
        let permit = permit_page(&db.session.pager, root, WriteCause::Existing)?;
        let w = writable_known(&mut db.session.pager, permit, t0)?;
        patch_page(&mut db.session.pager, w, Patch::Replace(c1 as u32, b"\x00"))?;
        // Both miss (rowid != target) and hit (rowid == target) must fail Corrupt.
        assert!(matches!(
            tr_rowid_hit(
                &mut db.session.pager,
                primary,
                15,
                &mut db.session.tree.path
            ),
            Err(Error::Corrupt)
        ));
        assert!(matches!(
            tr_rowid_hit(
                &mut db.session.pager,
                primary,
                20,
                &mut db.session.tree.path
            ),
            Err(Error::Corrupt)
        ));
        let mut hit = empty_rowid_hit();
        assert!(matches!(
            tr_rowid_lookup(
                &mut db.session.pager,
                primary,
                15,
                &mut db.session.tree,
                &mut hit
            ),
            Err(Error::Corrupt)
        ));
        assert!(matches!(
            tr_rowid_lookup(
                &mut db.session.pager,
                primary,
                20,
                &mut db.session.tree,
                &mut hit
            ),
            Err(Error::Corrupt)
        ));
        // fd_walk_arith1 must reject out-of-range total == 0 on a boundary leaf (range excludes 20).
        let r_lo = RowRange { lo: 10, hi: 10 };
        let r_hi = RowRange { lo: 30, hi: 30 };
        assert!(matches!(
            fd_walk_arith1(
                &mut db.session,
                primary,
                r_lo,
                2,
                1,
                OP_ADD,
                1,
                FdPass::Prove
            ),
            Err(Error::Corrupt)
        ));
        assert!(matches!(
            fd_walk_arith1(
                &mut db.session,
                primary,
                r_hi,
                2,
                1,
                OP_ADD,
                1,
                FdPass::Prove
            ),
            Err(Error::Corrupt)
        ));
        let _ = db.exec("ROLLBACK")?;
    }
    // Out-of-range overflow cell with truncated local extent in fd_walk_arith1, plus truncated cell varint.
    {
        let _fs = MemRoot::new();

        let db = w8_open("/w8z2", true)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size = 512; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(10, 100), (20, 200)")?;
        let _ = db.exec("BEGIN")?;
        let cat_ref = db.session.catalog.clone();
        let Some(cat) = &cat_ref else {
            assert!(false);
            return Ok(());
        };
        let primary = &cat.trees[cat.tables[0].primary.raw as usize];
        let root = primary.root;
        let t0 = fetch(
            &mut db.session.pager,
            root,
            VisibilityAt::Current,
            ReadHint::Seek,
        )?;
        let c0 = load_u16_be(page_view(&db.session.pager, t0)?, 8) as u64;
        let c1 = load_u16_be(page_view(&db.session.pager, t0)?, 10) as u64;
        // Corrupt cell 1 (rowid 20, out of range [10, 10]) to declare total = 1000 (> max_local=477) near end of page.
        // Varint 1000 = 0x87, 0x68; rowid 20 = 0x14.
        let p = permit_page(&db.session.pager, root, WriteCause::Existing)?;
        let w = writable_known(&mut db.session.pager, p, t0)?;
        patch_page(
            &mut db.session.pager,
            w,
            Patch::Replace(c1 as u32, b"\x87\x68\x14"),
        )?;
        let r_only10 = RowRange { lo: 10, hi: 10 };
        assert!(matches!(
            fd_walk_arith1(
                &mut db.session,
                primary,
                r_only10,
                2,
                1,
                OP_ADD,
                1,
                FdPass::Prove
            ),
            Err(Error::Corrupt)
        ));
        // Corrupt cell 0 pointer to point at byte 511 with 0x80 (unterminated varint) -> Truncated.
        let t1 = fetch(
            &mut db.session.pager,
            root,
            VisibilityAt::Current,
            ReadHint::Seek,
        )?;
        let p2 = permit_page(&db.session.pager, root, WriteCause::Existing)?;
        let w2 = writable_known(&mut db.session.pager, p2, t1)?;
        let _ = c0;
        patch_page(&mut db.session.pager, w2, Patch::Replace(8, b"\x01\xff"))?;
        let t2 = fetch(
            &mut db.session.pager,
            root,
            VisibilityAt::Current,
            ReadHint::Seek,
        )?;
        let p3 = permit_page(&db.session.pager, root, WriteCause::Existing)?;
        let w3 = writable_known(&mut db.session.pager, p3, t2)?;
        patch_page(&mut db.session.pager, w3, Patch::Replace(511, b"\x80"))?;
        assert!(matches!(
            fd_walk_arith1(
                &mut db.session,
                primary,
                r_only10,
                2,
                1,
                OP_ADD,
                1,
                FdPass::Prove
            ),
            Err(Error::Truncated)
        ));
        let _ = db.exec("ROLLBACK")?;
        Ok(())
    }
}

#[test]
fn fd_walk_arith1_fallback_bypasses_arith1_on_write_no_per_row_bounce_and_handles_long_text_hdr_128_0_1_and_overflow()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let a = w8_open("/w8fa", true)?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = w8_open("/w8fb", false)?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let _ = a.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, pad TEXT)")?;
        let _ = b.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, pad TEXT)")?;
        // 60 rows with 80-byte TEXT (serial type 172 >= 128, triggering !small fallback).
        let long_txt = "x".repeat(80);
        let _ = a.exec("BEGIN")?;
        let _ = b.exec("BEGIN")?;
        for i in 1..61i64 {
            let v = if i % 5 == 0 {
                OwnedVal::Null
            } else if i % 5 == 1 {
                OwnedVal::Int(0)
            } else {
                OwnedVal::Int(i + 10)
            };
            let sql = Str::from(format!("INSERT INTO t VALUES({i}, ?1, '{long_txt}')"));
            let args: &[OwnedVal] = &[v.clone()];
            w8_exec_args(a, &sql, args)?;
            w8_exec_args(b, &sql, &[v])?;
        }
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        // Measure pager mutations: 60 rows x ~95 B = ~2-3 leaves. General fd_walk patches once per leaf
        // (<= 20 mutations), NOT once per row (>= 100 mutations).
        let _ = a.exec("BEGIN")?;
        let _ = b.exec("BEGIN")?;
        let m0 = a.session.pager.mutation.raw;
        let oa = a.exec("UPDATE t SET v = v + 1")?;
        let m1 = a.session.pager.mutation.raw;
        let ob = b.exec("UPDATE t SET v = v + 1")?;
        assert_eq!(oa.changes, ob.changes);
        assert!(m1 - m0 < 20);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || '=' || coalesce(v, 'N'), ',') FROM t"
        )?);
        // Second update crosses 1 -> 0 (same 0-byte width, serial 9 -> 8) and 11 -> 10.
        let m2 = a.session.pager.mutation.raw;
        let oa_sub = a.exec("UPDATE t SET v = v - 1")?;
        let m3 = a.session.pager.mutation.raw;
        let ob_sub = b.exec("UPDATE t SET v = v - 1")?;
        assert_eq!(oa_sub.changes, ob_sub.changes);
        assert!(m3 - m2 < 20);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || '=' || coalesce(v, 'N'), ',') FROM t"
        )?);
        // Wide table with hdr_len >= 128 (130 columns).
        let mut cols = Str::lit("id INTEGER PRIMARY KEY, v INT");
        let mut vals = Str::lit("1, 100");
        for k in 0u64..128 {
            cols.push_str(&Str::from(format!(", c{k} INT")));
            vals.push_str(&Str::from(format!(", {k}")));
        }
        let _ = a.exec(&Str::from(format!(
            "CREATE TABLE wide({cols}); INSERT INTO wide VALUES({vals})"
        )))?;
        let _ = b.exec(&Str::from(format!(
            "CREATE TABLE wide({cols}); INSERT INTO wide VALUES({vals})"
        )))?;
        let _ = a.exec("UPDATE wide SET v = v + 5")?;
        let _ = b.exec("UPDATE wide SET v = v + 5")?;
        assert!(fd_same(a, b, "SELECT v || ':' || c127 FROM wide")?);
        // Payload-overflow row (6000-byte TEXT) alongside normal rows -> falls back cleanly to ordinary DML.
        let big = "q".repeat(6000);
        let _ = a.exec(&Str::from(format!("CREATE TABLE ov(id INTEGER PRIMARY KEY, v INT, p TEXT); INSERT INTO ov VALUES(1, 50, 's'), (2, 60, '{big}'), (3, 70, 'e')")))?;
        let _ = b.exec(&Str::from(format!("CREATE TABLE ov(id INTEGER PRIMARY KEY, v INT, p TEXT); INSERT INTO ov VALUES(1, 50, 's'), (2, 60, '{big}'), (3, 70, 'e')")))?;
        let o1 = a.exec("UPDATE ov SET v = v + 3")?;
        let o2 = b.exec("UPDATE ov SET v = v + 3")?;
        assert_eq!(o1.changes, o2.changes);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || '=' || v || ':' || length(p), ',') FROM ov"
        )?);
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

#[test]
fn slab_check_swap_known_defensive_bounds_tr_append_now_top_usable_reserved_space_and_65536_byte_pages()
-> TestResult {
    // 1. Defensive bounds in slab_check_swap_known (no panic, no silent accept).
    let mut page = vec![0; 512];
    page[0] = PAGE_LEAF_TABLE;
    store_u16_be(&mut page, 3, 1);
    store_u16_be(&mut page, 5, 400);
    page[7] = 0;
    assert!(matches!(
        slab_check_swap_known(
            &page,
            0,
            512,
            8,
            1,
            400,
            390,
            10,
            CellSrc::Leaf(1),
            b"abcdefgh",
            10
        ),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        slab_check_swap_known(
            &page,
            0,
            512,
            8,
            1,
            400,
            400,
            u64::MAX,
            CellSrc::Leaf(1),
            b"abcdefgh",
            10
        ),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        slab_check_swap_known(
            &page,
            0,
            512,
            8,
            1,
            400,
            508,
            4,
            CellSrc::Raw,
            b"01234567",
            4
        ),
        Err(Error::Corrupt)
    ));
    page[7] = 61;
    assert!(matches!(
        slab_check_swap_known(
            &page,
            0,
            512,
            8,
            1,
            400,
            400,
            12,
            CellSrc::Leaf(1),
            b"abcdefgh",
            10
        ),
        Err(Error::Corrupt)
    ));
    // 2. tr_append_now rejects top > usable cleanly without poisoning pager.phase.
    {
        let _fs = MemRoot::new();

        let db = w8_open("/w8ta", true)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size = 512; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")?;
        let _ = db.exec("BEGIN")?;
        let cat_ref = db.session.catalog.clone();
        let Some(cat) = &cat_ref else {
            assert!(false);
            return Ok(());
        };
        let root = cat.trees[cat.tables[0].primary.raw as usize].root;
        let mut img = vec![0; 512];
        img[0] = PAGE_LEAF_TABLE;
        store_u16_be(&mut img, 5, 600); // top = 600 > usable = 512
        let edge = RightEdge {
            page: root,
            initial: 0,
            count: 0,
            last: None,
            revision: db.session.pager.mutation,
            ticket: None,
        };
        assert!(matches!(
            tr_append_now(
                &mut db.session.pager,
                edge,
                1,
                b"\x02\x08",
                &mut img,
                &mut db.session.tree
            ),
            Err(Error::Corrupt)
        ));
        assert!(matches!(db.session.pager.phase, Phase::Editing));
        let _ = db.exec("ROLLBACK")?;
    }
    // 3. Reserved space (usable = 480 < page_size = 512) and 65536-byte page (content == 0).
    let g_res = geometry(512, 32)?;
    assert_eq!(g_res.usable, 480);
    let mut p_res = vec![0; 512];
    p_res[0] = PAGE_LEAF_TABLE;
    store_u16_be(&mut p_res, 1, 30);
    store_u16_be(&mut p_res, 3, 4);
    store_u16_be(&mut p_res, 5, 18);
    p_res[7] = 58;
    store_u16_be(&mut p_res, 8, 18);
    store_u16_be(&mut p_res, 10, 42);
    store_u16_be(&mut p_res, 12, 74);
    store_u16_be(&mut p_res, 14, 410);
    p_res[18] = 10;
    p_res[19] = 1;
    store_u16_be(&mut p_res, 30, 54);
    store_u16_be(&mut p_res, 32, 12);
    p_res[42] = 10;
    p_res[43] = 2;
    store_u16_be(&mut p_res, 54, 0);
    store_u16_be(&mut p_res, 56, 20);
    // cell 2 [74, 410) len 336 (payload 333 = 2*128 + 77 = 0x82, 0x4d)
    p_res[74] = 0x82;
    p_res[75] = 0x4d;
    p_res[76] = 3;
    p_res[410] = 10;
    p_res[411] = 4; // frags [422, 480) = 58
    let mut check = layout_scratch();
    let spec = layout_tree(3, TreeKind::Rowids(TableId { raw: 0 }));
    let n_res = check_node(&p_res, pg(3), g_res, &spec, &mut check)?;
    let mut out_img = Bytes::new();
    let mut ref_img = Bytes::new();
    let pay8 = *b"\x01\x01\x02\x03\x04\x05\x06\x07";
    assert!(matches!(
        plan_defrag_image(
            &p_res,
            pg(3),
            g_res,
            n_res,
            LocalEdit::Swap(3),
            CellSrc::Leaf(4),
            &pay8,
            &mut out_img
        )?,
        DefragPlan::Packed
    ));
    let mut cell10 = Bytes::new();
    cell_body(NodeKind::TableLeaf, Some(4), &pay8, None, 480, &mut cell10)?;
    assert!(fd_image(
        &p_res,
        0,
        480,
        n_res,
        LocalEdit::Swap(3),
        &cell10,
        &mut ref_img
    )?);
    assert!(matches!(cmp_bytes(&out_img, &ref_img), Ordering::Equal));
    // 65536-byte page: raw content header word == 0 means 65536; swap last cell to fill and verify.
    let g64 = geometry(65536, 0)?;
    let mut p64 = vec![0; 65536];
    p64[0] = PAGE_LEAF_TABLE;
    store_u16_be(&mut p64, 3, 1);
    store_u16_be(&mut p64, 5, 65524);
    p64[7] = 0;
    store_u16_be(&mut p64, 8, 65524);
    p64[65524] = 10;
    p64[65525] = 1;
    let n64 = check_node(&p64, pg(3), g64, &spec, &mut check)?;
    let sc64 = slab_check_swap_known(
        &p64,
        0,
        65536,
        8,
        1,
        65524,
        65524,
        12,
        CellSrc::Leaf(1),
        &pay8,
        10,
    )?;
    let SlabCheck::Direct(beg64, same64, fp64) = sc64 else {
        assert!(false);
        return Ok(());
    };
    assert_eq!(fp64.first, 65536);
    let mut copy64 = Bytes::new();
    copy64.extend_from_slice(&p64);
    w8_apply_swap_known(&mut copy64, 0, 65536, n64, 0, beg64, same64, fp64, 1, &pay8)?;
    cell_body(
        NodeKind::TableLeaf,
        Some(1),
        &pay8,
        None,
        65536,
        &mut cell10,
    )?;
    assert!(fd_image(
        &p64,
        0,
        65536,
        n64,
        LocalEdit::Swap(0),
        &cell10,
        &mut ref_img
    )?);
    assert!(matches!(cmp_bytes(&copy64, &ref_img), Ordering::Equal));
    // Also remove the sole cell -> raw content word becomes 0 (65536).
    slab_remove(
        &mut copy64,
        0,
        0,
        65536,
        8,
        1,
        0,
        FreePlan {
            link: 0,
            first: 65536,
            after: 0,
            size: 0,
            frags: 0,
            write_frags: false,
            alloc_kind: 0,
        },
    )?;
    assert_eq!(load_u16_be(&copy64, 5), 0);
    // plan_defrag_image on a 65536-byte page (full repack matching fd_image).
    let mut d64 = vec![0; 65536];
    d64[0] = PAGE_LEAF_TABLE;
    store_u16_be(&mut d64, 1, 30);
    store_u16_be(&mut d64, 3, 4);
    store_u16_be(&mut d64, 5, 18);
    d64[7] = 58;
    store_u16_be(&mut d64, 8, 18);
    store_u16_be(&mut d64, 10, 42);
    store_u16_be(&mut d64, 12, 74);
    store_u16_be(&mut d64, 14, 65466);
    d64[18] = 10;
    d64[19] = 1;
    store_u16_be(&mut d64, 30, 54);
    store_u16_be(&mut d64, 32, 12);
    d64[42] = 10;
    d64[43] = 2;
    store_u16_be(&mut d64, 54, 0);
    store_u16_be(&mut d64, 56, 20);
    // cell 2 [74, 65466) len 65392 = 3B varint (65388 = 0x83 0xfe 0x6c) + 1B rowid 3 + 65388B payload.
    d64[74] = 0x83;
    d64[75] = 0xfe;
    d64[76] = 0x6c;
    d64[77] = 3;
    d64[65466] = 10;
    d64[65467] = 4; // frags [65478, 65536) = 58
    let nd64 = check_node(&d64, pg(3), g64, &spec, &mut check)?;
    assert!(matches!(
        plan_defrag_image(
            &d64,
            pg(3),
            g64,
            nd64,
            LocalEdit::Swap(3),
            CellSrc::Leaf(4),
            &pay8,
            &mut out_img
        )?,
        DefragPlan::Packed
    ));
    cell_body(
        NodeKind::TableLeaf,
        Some(4),
        &pay8,
        None,
        65536,
        &mut cell10,
    )?;
    assert!(fd_image(
        &d64,
        0,
        65536,
        nd64,
        LocalEdit::Swap(3),
        &cell10,
        &mut ref_img
    )?);
    assert!(matches!(cmp_bytes(&out_img, &ref_img), Ordering::Equal));
    Ok(())
}

pub fn w8_hints16_on_chain(page: &[u8], low: u64, hints: &[u16]) -> bool {
    for b in 0u64..hints.len() as u64 {
        let h = hints[b as usize] as u64;
        if h == 0 {
            continue;
        }
        let mut cur = load_u16_be(page, low + 1) as u64;
        let mut found = false;
        while cur != 0 {
            if cur == h {
                found = true;
                break;
            }
            let (nxt, _) = ne_fb_pair(page, cur);
            cur = nxt;
        }
        if !found {
            return false;
        }
    }
    true
}

pub fn w8_hints16_all_zero(hints: &[u16]) -> bool {
    for b in 0u64..hints.len() as u64 {
        if hints[b as usize] != 0 {
            return false;
        }
    }
    true
}

pub fn w8_class_state_eq(a: &ClassCounts, b: &ClassCounts) -> bool {
    match (a, b) {
        (ClassCounts::Unavailable, ClassCounts::Unavailable)
        | (ClassCounts::Zero, ClassCounts::Zero) => true,
        (ClassCounts::Ready(ca), ClassCounts::Ready(cb))
        | (ClassCounts::Collecting(ca), ClassCounts::Collecting(cb)) => {
            if ca.len() != cb.len() {
                return false;
            }
            for k in 0..ca.len() as u64 {
                if ca[k as usize] != cb[k as usize] {
                    return false;
                }
            }
            true
        }
        _ => false,
    }
}

pub fn w8_evidence_eq(a: &Evidence, b: &Evidence) -> bool {
    let (ca, cb) = (&a.committed, &b.committed);
    if ca.len() != cb.len() {
        return false;
    }
    for i in 0..ca.len() as u64 {
        if ca[i as usize].table != cb[i as usize].table
            || ca[i as usize].column.raw != cb[i as usize].column.raw
            || !w8_class_state_eq(&ca[i as usize].state, &cb[i as usize].state)
        {
            return false;
        }
    }
    match (&a.current, &b.current) {
        (ClassWork::Same, ClassWork::Same) | (ClassWork::Unavailable, ClassWork::Unavailable) => {
            true
        }
        (ClassWork::Active(wa), ClassWork::Active(wb)) => {
            if wa.len() != wb.len() {
                return false;
            }
            for i in 0..wa.len() as u64 {
                let sa = match &wa[i as usize].state {
                    ClassEntry::Owned(s) => s,
                    ClassEntry::Inherited(k) if *k < ca.len() as u64 => &ca[*k as usize].state,
                    _ => return false,
                };
                let sb = match &wb[i as usize].state {
                    ClassEntry::Owned(s) => s,
                    ClassEntry::Inherited(k) if *k < cb.len() as u64 => &cb[*k as usize].state,
                    _ => return false,
                };
                if wa[i as usize].table != wb[i as usize].table
                    || wa[i as usize].column.raw != wb[i as usize].column.raw
                    || !w8_class_state_eq(&sa, &sb)
                {
                    return false;
                }
            }
            true
        }
        _ => false,
    }
}

#[test]
fn slab_check_remove_known_matches_uncached_and_keeps_every_16_lane_hint_on_a_live_freeblock()
-> TestResult {
    for &psize in [512u64, 4096u64].iter() {
        let g = geometry(psize, 0)?;
        let root_spec = layout_tree(3, TreeKind::Rowids(TableId { raw: 0 }));
        let child_spec = layout_tree(2, TreeKind::Rowids(TableId { raw: 0 }));
        let mut page = fd_leaf(3, psize);
        let mut check = layout_scratch();
        let mut cell = Bytes::new();
        let mut payload = Bytes::new();
        let target_rows = if psize == 512 { 28u64 } else { 220 };
        for i in 0u64..target_rows {
            payload.clear();
            for k in 0u64..10 {
                payload.push(((i + k) & 0xff) as u8);
            }
            cell_body(
                NodeKind::TableLeaf,
                Some((i + 1) as i64),
                &payload,
                None,
                psize,
                &mut cell,
            )?;
            let mut img = Bytes::new();
            let n = check_node(&page, pg(3), g, &root_spec, &mut check)?;
            if fd_image(
                &page,
                0,
                psize,
                n,
                LocalEdit::Insert(i as u32),
                &cell,
                &mut img,
            )? {
                copy_bytes(&mut page, 0, &img, 0, psize);
            } else {
                break;
            }
        }
        let mut base_img = Bytes::new();
        base_img.extend_from_slice(&page);
        for &is_child in [false, true].iter() {
            let mut p = Bytes::new();
            p.extend_from_slice(&base_img);
            let spec = if is_child {
                child_spec.clone()
            } else {
                root_spec.clone()
            };
            let mut cached_free: Option<u32> = None;
            let mut hints = Vec::with_capacity(LC_FB_LANES as usize);
            for _ in 0u64..LC_FB_LANES {
                hints.push(0);
            }
            let mut has_hints = false;
            let mut hint_hits = 0u64;
            let mut rng = if is_child {
                0x9e3779b97f4a7c15u64
            } else {
                0x123456789abcdef1
            };
            loop {
                let n = check_node(&p, pg(3), g, &spec, &mut check)?;
                if n.count == 0 {
                    break;
                }
                rng = rng
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let slot = ((rng >> 17u64) % n.count as u64) as u32;
                let begin = load_u16_be(&p, 8 + 2 * slot as u64) as u64;
                let (_, end, _) = ne_span(&p, 0, begin, psize)?;
                let stored = end - begin;
                let mut out_h: Option<u32> = None;
                let mut out_u: Option<u32> = None;
                let mut out_link = 0u32;
                let mut seed = [0; 16];
                let mut seeded = false;
                let fp_h = match cached_free {
                    Some(kf) => {
                        let hv = if has_hints { &hints } else { &Vec::new() };
                        if has_hints && fb_hint16_pick(hv, begin, psize) != 0 {
                            hint_hits += 1;
                        }
                        let r = slab_check_remove_known(
                            &p,
                            pg(3),
                            g,
                            &spec,
                            n,
                            slot,
                            begin,
                            stored,
                            kf,
                            hv,
                            &mut out_link,
                        )?;
                        if matches!(r, Some(_)) {
                            out_h = Some(
                                (if n.count == 1 {
                                    psize - 8
                                } else {
                                    kf as u64 + stored + 2
                                }) as u32,
                            );
                        }
                        r
                    }
                    None => slab_check_remove_uncached(
                        &p,
                        pg(3),
                        g,
                        &spec,
                        n,
                        slot,
                        begin,
                        stored,
                        &mut out_h,
                        &mut seed,
                        &mut seeded,
                    )?,
                };
                let fp_u = slab_check_remove_counted(
                    &p,
                    pg(3),
                    g,
                    &spec,
                    n,
                    slot,
                    begin,
                    stored,
                    None,
                    &mut out_u,
                )?;
                match (fp_h, fp_u) {
                    (Some(ph), Some(pu)) => {
                        assert!(
                            ph.link == pu.link
                                && ph.first == pu.first
                                && ph.after == pu.after
                                && ph.size == pu.size
                                && ph.frags == pu.frags
                                && ph.write_frags == pu.write_frags
                        );
                        slab_remove(&mut p, 0, 0, psize, 8, n.count as u64, slot as u64, ph)?;
                        if n.count <= 1 {
                            for b in 0u64..LC_FB_LANES {
                                hints[b as usize] = 0;
                            }
                            has_hints = false;
                        } else if matches!(cached_free, Some(_)) && has_hints {
                            let hs = &mut hints[..LC_FB_LANES as usize];
                            if out_link != 0 {
                                fb_hint16_record(hs, psize, out_link as u64);
                            }
                            fb_hint16_after_remove(hs, psize, ph);
                        } else if matches!(cached_free, None) && seeded {
                            for b in 0u64..LC_FB_LANES {
                                hints[b as usize] = seed[b as usize];
                            }
                            let hs = &mut hints[..LC_FB_LANES as usize];
                            fb_hint16_after_remove(hs, psize, ph);
                            has_hints = true;
                        } else {
                            has_hints = false;
                        }
                        let n_after = check_node(&p, pg(3), g, &spec, &mut check)?;
                        let exact = w8_exact_free(&p, 0, n_after);
                        if is_child || matches!(out_h, Some(_)) {
                            assert!(out_h == Some(exact));
                        }
                        if is_child || matches!(out_u, Some(_)) {
                            assert!(out_u == Some(exact));
                        }
                        if has_hints {
                            assert!(w8_hints16_on_chain(&p, 0, &hints));
                        }
                        cached_free = out_h;
                    }
                    (None, None) => break,
                    _ => {
                        assert!(false);
                        break;
                    }
                }
            }
            if !is_child {
                assert!(!has_hints && w8_hints16_all_zero(&hints));
            }
            if psize == 4096 {
                assert!(hint_hits > 40);
            }
        }
    }
    // Corrupt freeblock head <= content fails Corrupt on both known and uncached paths.
    let g5 = geometry(512, 0)?;
    let sp = layout_tree(2, TreeKind::Rowids(TableId { raw: 0 }));
    let mut bad = vec![0; 512];
    bad[0] = PAGE_LEAF_TABLE;
    store_u16_be(&mut bad, 1, 200);
    store_u16_be(&mut bad, 3, 2);
    store_u16_be(&mut bad, 5, 200);
    store_u16_be(&mut bad, 8, 200);
    store_u16_be(&mut bad, 10, 220);
    let bn = Node {
        kind: NodeKind::TableLeaf,
        first: 8,
        count: 2,
        content: 200,
        right: None,
        free_bytes: 0,
    };
    let mut of: Option<u32> = None;
    let mut sd = [0; 16];
    let mut ok_s = false;
    let mut lnk = 0u32;
    assert!(matches!(
        slab_check_remove_uncached(
            &bad,
            pg(3),
            g5,
            &sp,
            bn,
            0,
            200,
            12,
            &mut of,
            &mut sd,
            &mut ok_s
        ),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        slab_check_remove_known(&bad, pg(3), g5, &sp, bn, 0, 200, 12, 180, &[], &mut lnk),
        Err(Error::Corrupt)
    ));
    Ok(())
}

#[test]
fn fast_delete_inline_class_count_decrement_matches_slow_path_across_widths_nulls_and_fallbacks()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let fast = w8_open("/fd_del_cls_fast.db", true)?;
        let mut fast_scope = Scoped::new(fast, Database::close);
        let fast = &mut *fast_scope;
        let slow = w8_open("/fd_del_cls_slow.db", false)?;
        let mut slow_scope = Scoped::new(slow, Database::close);
        let slow = &mut *slow_scope;
        let ddl = "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, note)";
        let _ = fast.exec(ddl)?;
        let _ = slow.exec(ddl)?;
        let _ = fast.exec("BEGIN")?;
        let _ = slow.exec("BEGIN")?;
        let vals: &[i64] = &[
            0,
            1,
            -1,
            -128,
            127,
            -129,
            32767,
            -32768,
            8388607,
            -8388608,
            2147483647,
            -2147483648,
            140737488355327,
            -140737488355328,
            9223372036854775807,
            -9223372036854775807 - 1,
        ];
        for i in 0u64..vals.len() as u64 {
            let id = (i + 1) as i64;
            let a = if i % 4 == 0 {
                OwnedVal::Null
            } else {
                OwnedVal::Int(vals[i as usize])
            };
            let b = OwnedVal::Int(vals[(vals.len() as u64 - 1 - i) as usize]);
            let note = if i == 10 {
                OwnedVal::Text(vec![104, 105])
            } else if i == 11 {
                OwnedVal::Real(3.5)
            } else {
                OwnedVal::Int(id)
            };
            w8_exec_args(
                fast,
                "INSERT INTO t VALUES(?1, ?2, ?3, ?4)",
                &[OwnedVal::Int(id), a.clone(), b.clone(), note.clone()],
            )?;
            w8_exec_args(
                slow,
                "INSERT INTO t VALUES(?1, ?2, ?3, ?4)",
                &[OwnedVal::Int(id), a, b, note],
            )?;
        }
        // Delete rows covering NULL and all integer serial types (1..=6, 8, 9), including int24
        // (id = 7, 8, 10), while evidence is live and .Active (before any SAVEPOINT rollback).
        for &id in [
            1i64, 2i64, 3i64, 4i64, 5i64, 6i64, 7i64, 8i64, 10i64, 16i64, 999i64,
        ]
        .iter()
        {
            w8_exec_args(fast, "DELETE FROM t WHERE id = ?1", &[OwnedVal::Int(id)])?;
            w8_exec_args(slow, "DELETE FROM t WHERE id = ?1", &[OwnedVal::Int(id)])?;
        }
        assert!(w8_evidence_eq(&fast.session.facts, &slow.session.facts));
        let saw_ready = match &fast.session.facts.current {
            ClassWork::Active(cs) => {
                let base = &fast.session.facts.committed;
                'find_6: {
                    for c in cs.iter() {
                        if matches!(class_entry_kind(base, &c.state), ClassSlotKind::Ready) {
                            break 'find_6 true;
                        }
                    }
                    false
                }
            }
            _ => false,
        };
        assert!(saw_ready);
        // Directly verify fd_delete_class_slots accepts a valid 4-field 1-byte-header record
        // and falls back (-1) on missing tracked .Ready trailing fields, reserved tags,
        // >8 fields, and non-integer values in a tracked column.
        if let Some(cat) = &fast.session.catalog {
            let tid = TableId { raw: 0 };
            let tbl = &cat.schema.tables[0];
            let pri = &cat.trees[cat.tables[0].primary.raw as usize];
            let mut slots = [0; 8];
            let ok_rec: [u8; 5] = [5, 0, 9, 8, 0];
            assert_eq!(
                fd_delete_class_slots(&fast.session.facts, tbl, pri, tid, 42, &ok_rec, &mut slots),
                2
            );
            assert!((slots[0] & 0xFFFF) == 1 && (slots[1] & 0xFFFF) == 0);
            let short_rec: [u8; 3] = [3, 0, 9];
            assert_eq!(
                fd_delete_class_slots(
                    &fast.session.facts,
                    tbl,
                    pri,
                    tid,
                    42,
                    &short_rec,
                    &mut slots
                ),
                -1
            );
            let res_rec: [u8; 5] = [5, 0, 10, 8, 0];
            assert_eq!(
                fd_delete_class_slots(&fast.session.facts, tbl, pri, tid, 42, &res_rec, &mut slots),
                -1
            );
            let wide_rec: [u8; 10] = [10, 0, 8, 8, 0, 0, 0, 0, 0, 0];
            assert_eq!(
                fd_delete_class_slots(
                    &fast.session.facts,
                    tbl,
                    pri,
                    tid,
                    42,
                    &wide_rec,
                    &mut slots
                ),
                -1
            );
            let text_rec: [u8; 7] = [5, 0, 17, 8, 0, 104, 105];
            assert_eq!(
                fd_delete_class_slots(
                    &fast.session.facts,
                    tbl,
                    pri,
                    tid,
                    42,
                    &text_rec,
                    &mut slots
                ),
                -1
            );
        } else {
            assert!(false);
        }
        // Verify equal-size in-place UPDATE (int32 -> int32) on a live cached leaf retains
        // known_free while clearing LC_HAS_FB.
        let mut leaf_idx = LC_SLOTS;
        let mut before_page = 0u32;
        let mut before_free = 0u32;
        for i in 0u64..fast.session.tree.lc_entries.len() as u64 {
            let e = fast.session.tree.lc_entries[i as usize];
            if e.gen_ == fast.session.tree.lc_gen
                && e.free_bytes != LC_NO_FREE
                && (e.free_bytes & LC_HAS_FB) != 0
            {
                leaf_idx = i;
                before_page = e.page;
                before_free = e.free_bytes;
                break;
            }
        }
        assert!(leaf_idx < LC_SLOTS);
        w8_exec_args(
            fast,
            "UPDATE t SET a = ?2 WHERE id = ?1",
            &[OwnedVal::Int(11), OwnedVal::Int(1_000_000_000)],
        )?;
        w8_exec_args(
            slow,
            "UPDATE t SET a = ?2 WHERE id = ?1",
            &[OwnedVal::Int(11), OwnedVal::Int(1_000_000_000)],
        )?;
        let after_upd = fast.session.tree.lc_entries[leaf_idx as usize];
        assert!(after_upd.gen_ == fast.session.tree.lc_gen && after_upd.page == before_page);
        assert_eq!(after_upd.free_bytes, (before_free & LC_FREE_MASK));
        assert!(w8_evidence_eq(&fast.session.facts, &slow.session.facts));
        // Verify SAVEPOINT / ROLLBACK TO parity both before and after rollback (rows 12, 13, 14 survive rollback).
        let _ = fast.exec("SAVEPOINT sp1")?;
        let _ = slow.exec("SAVEPOINT sp1")?;
        for &id in [12i64, 13i64, 14i64].iter() {
            w8_exec_args(fast, "DELETE FROM t WHERE id = ?1", &[OwnedVal::Int(id)])?;
            w8_exec_args(slow, "DELETE FROM t WHERE id = ?1", &[OwnedVal::Int(id)])?;
        }
        assert!(w8_evidence_eq(&fast.session.facts, &slow.session.facts));
        let _ = fast.exec("ROLLBACK TO sp1; RELEASE sp1")?;
        let _ = slow.exec("ROLLBACK TO sp1; RELEASE sp1")?;
        for &id in [9i64, 15i64].iter() {
            w8_exec_args(fast, "DELETE FROM t WHERE id = ?1", &[OwnedVal::Int(id)])?;
            w8_exec_args(slow, "DELETE FROM t WHERE id = ?1", &[OwnedVal::Int(id)])?;
        }
        let _ = fast.exec("COMMIT")?;
        let _ = slow.exec("COMMIT")?;
        assert!(w8_evidence_eq(&fast.session.facts, &slow.session.facts));
        // Verify ALTER TABLE ADD COLUMN + DELETE parity and lc_gen wraparound clearing lc_fb.
        let _ = fast.exec("INSERT INTO t VALUES(100, 7, 8, 9), (101, 10, 11, 12)")?;
        let _ = slow.exec("INSERT INTO t VALUES(100, 7, 8, 9), (101, 10, 11, 12)")?;
        let _ = fast.exec("ALTER TABLE t ADD COLUMN c INT DEFAULT 7")?;
        let _ = slow.exec("ALTER TABLE t ADD COLUMN c INT DEFAULT 7")?;
        let _ = fast.exec("BEGIN")?;
        let _ = slow.exec("BEGIN")?;
        w8_exec_args(fast, "DELETE FROM t WHERE id = ?1", &[OwnedVal::Int(100)])?;
        w8_exec_args(slow, "DELETE FROM t WHERE id = ?1", &[OwnedVal::Int(100)])?;
        assert_eq!(fast.session.tree.lc_entries.len() as u64, LC_SLOTS);
        assert_eq!(fast.session.tree.lc_fb.len() as u64, LC_SLOTS * LC_FB_LANES);
        fast.session.tree.lc_fb[0] = 0xbeef;
        fast.session.tree.lc_gen = u32::MAX;
        fast.session.tree.lc_mutation = Epoch {
            raw: fast.session.tree.lc_mutation.raw.wrapping_add(1),
        };
        w8_exec_args(fast, "DELETE FROM t WHERE id = ?1", &[OwnedVal::Int(101)])?;
        w8_exec_args(slow, "DELETE FROM t WHERE id = ?1", &[OwnedVal::Int(101)])?;
        let _ = fast.exec("COMMIT")?;
        let _ = slow.exec("COMMIT")?;
        assert_eq!(fast.session.tree.lc_gen, 1);
        assert!((fast.session.tree.lc_fb.is_empty() || fast.session.tree.lc_fb[0] == 0));
        assert!(w8_evidence_eq(&fast.session.facts, &slow.session.facts));
        // Verify class_counts_dec decrements a nonzero bucket and retires on underflow.
        let mut buckets = vec![0u16; CLASS_BUCKETS as usize];
        buckets[3] = 2;
        let mut cc: ClassCounts = ClassCounts::Ready(buckets);
        class_counts_dec(&mut cc, 3);
        assert!(
            (match &cc {
                ClassCounts::Ready(v) => v[3] == 1,
                _ => false,
            })
        );
        class_counts_dec(&mut cc, 0);
        assert!(matches!(cc, ClassCounts::Unavailable));
        Ok(())
    }
}

#[test]
fn single_set_in_place_1_to_3_byte_integer_shrink_matches_fast_paths_0_across_boundaries_and_savepoints()
-> TestResult {
    let mut page = vec![0; 512];
    let view = &page;
    assert!(slab_shrink_in_place_frags(view, 0, 512, 2, 100, 120, 16, 16) == Some(0));
    assert!(slab_shrink_in_place_frags(view, 0, 512, 2, 100, 120, 16, 15) == Some(1));
    assert!(slab_shrink_in_place_frags(view, 0, 512, 2, 100, 120, 16, 13) == Some(3));
    assert!(slab_shrink_in_place_frags(view, 0, 512, 2, 100, 120, 7, 4) == Some(3));
    assert!(matches!(
        slab_shrink_in_place_frags(view, 0, 512, 1, 100, 120, 16, 15),
        None
    ));
    assert!(matches!(
        slab_shrink_in_place_frags(view, 0, 512, 2, 100, 120, 16, 17),
        None
    ));
    assert!(matches!(
        slab_shrink_in_place_frags(view, 0, 512, 2, 100, 120, 16, 12),
        None
    ));
    assert!(matches!(
        slab_shrink_in_place_frags(view, 0, 512, 2, 100, 120, 6, 3),
        None
    ));
    assert!(matches!(
        slab_shrink_in_place_frags(view, 0, 512, 2, 100, 100, 16, 15),
        None
    ));
    assert!(matches!(
        slab_shrink_in_place_frags(view, 0, 512, 2, 4, 120, 16, 15),
        None
    ));
    assert!(matches!(
        slab_shrink_in_place_frags(view, 0, 512, 2, 100, 500, 16, 15),
        None
    ));
    page[7] = MAX_FRAG_FAST as u8;
    assert!(
        slab_shrink_in_place_frags(&page, 0, 512, 2, 100, 120, 16, 13)
            == Some(MAX_FRAG_BYTES as u8)
    );
    page[7] = (MAX_FRAG_FAST + 1) as u8;
    assert!(matches!(
        slab_shrink_in_place_frags(&page, 0, 512, 2, 100, 120, 16, 15),
        None
    ));
    page[7] = 0;
    store_u16_be(&mut page, 1, 200);
    assert!(matches!(
        slab_shrink_in_place_frags(&page, 0, 512, 2, 100, 120, 16, 15),
        None
    ));
    {
        let _fs = MemRoot::new();

        let fast = w8_open("/fd_shrink_fast.db", true)?;
        let mut fast_scope = Scoped::new(fast, Database::close);
        let fast = &mut *fast_scope;
        let slow = w8_open("/fd_shrink_slow.db", false)?;
        let mut slow_scope = Scoped::new(slow, Database::close);
        let slow = &mut *slow_scope;
        let ddl = "CREATE TABLE t(id INTEGER PRIMARY KEY, mid, tail)";
        let _ = fast.exec(ddl)?;
        let _ = slow.exec(ddl)?;
        // Seed 100 rows with 4-byte integers on one leaf, plus mixed-type rows.
        let _ = fast.exec("BEGIN")?;
        let _ = slow.exec("BEGIN")?;
        for i in 1u64..101 {
            let id = i as i64;
            let big = 1_000_000_000 + id;
            w8_exec_args(
                fast,
                "INSERT INTO t VALUES(?1, ?2, ?3)",
                &[
                    OwnedVal::Int(id),
                    OwnedVal::Int(big),
                    OwnedVal::Int(big + 7),
                ],
            )?;
            w8_exec_args(
                slow,
                "INSERT INTO t VALUES(?1, ?2, ?3)",
                &[
                    OwnedVal::Int(id),
                    OwnedVal::Int(big),
                    OwnedVal::Int(big + 7),
                ],
            )?;
        }
        // Row 101: 3-byte int -> 0 (serial type 8, new_width=0, delta=3); row 102: 2-byte -> 1 (serial type 9).
        // Row 103: 8-byte REAL -> 6-byte int (delta=2); row 104: 3-byte TEXT -> 1-byte int (delta=2).
        // Row 105: 8-byte int -> 1-byte int (delta=7, swap fallback with count > 1).
        // Row 106: topmost cell, deleted first to seed LeafCache free_bytes while keeping head == 0.
        let extra = "INSERT INTO t VALUES(101, 100000, 100000), (102, 1000, 1000), (103, 1.5, 2.5), (104, 'abc', 'xyz'), (105, 9000000000000000, 9000000000000000), (106, 42, 42)";
        let _ = fast.exec(extra)?;
        let _ = slow.exec(extra)?;
        let _ = fast.exec("COMMIT")?;
        let _ = slow.exec("COMMIT")?;
        let _ = fast.exec("BEGIN")?;
        let _ = slow.exec("BEGIN")?;
        w8_exec_args(fast, "DELETE FROM t WHERE id = ?1", &[OwnedVal::Int(106)])?;
        w8_exec_args(slow, "DELETE FROM t WHERE id = ?1", &[OwnedVal::Int(106)])?;
        let lc_idx = (2 & LC_MASK) as u64;
        let entry_before = fast.session.tree.lc_entries[lc_idx as usize];
        assert_eq!(entry_before.page, 2);
        let free_before = entry_before.free_bytes;
        {
            let p2 = slot_bytes(
                &fast.session.pager.pool,
                FrameId {
                    raw: entry_before.slot,
                },
            );
            assert_eq!(load_u16_be(p2, 1), 0);
            let cnt = load_u16_be(p2, 3) as u64;
            let content = load_u16_be(p2, 5) as u64;
            assert_eq!(free_before, (content - (8 + cnt * 2) + p2[7] as u64) as u32);
        }
        // Exercise serial types 8/9, REAL->int, and TEXT->int while head == 0 and frags <= MAX_FRAG_FAST.
        w8_exec_args(
            fast,
            "UPDATE t SET mid = ?2 WHERE id = ?1",
            &[OwnedVal::Int(101), OwnedVal::Int(0)],
        )?;
        w8_exec_args(
            slow,
            "UPDATE t SET mid = ?2 WHERE id = ?1",
            &[OwnedVal::Int(101), OwnedVal::Int(0)],
        )?;
        assert_eq!(
            fast.session.tree.lc_entries[lc_idx as usize].free_bytes,
            free_before + 3
        );
        w8_exec_args(
            fast,
            "UPDATE t SET tail = ?2 WHERE id = ?1",
            &[OwnedVal::Int(102), OwnedVal::Int(1)],
        )?;
        w8_exec_args(
            slow,
            "UPDATE t SET tail = ?2 WHERE id = ?1",
            &[OwnedVal::Int(102), OwnedVal::Int(1)],
        )?;
        assert_eq!(
            fast.session.tree.lc_entries[lc_idx as usize].free_bytes,
            free_before + 5
        );
        w8_exec_args(
            fast,
            "UPDATE t SET mid = ?2 WHERE id = ?1",
            &[OwnedVal::Int(103), OwnedVal::Int(100_000_000_000)],
        )?;
        w8_exec_args(
            slow,
            "UPDATE t SET mid = ?2 WHERE id = ?1",
            &[OwnedVal::Int(103), OwnedVal::Int(100_000_000_000)],
        )?;
        assert_eq!(
            fast.session.tree.lc_entries[lc_idx as usize].free_bytes,
            free_before + 7
        );
        w8_exec_args(
            fast,
            "UPDATE t SET mid = ?2 WHERE id = ?1",
            &[OwnedVal::Int(104), OwnedVal::Int(7)],
        )?;
        w8_exec_args(
            slow,
            "UPDATE t SET mid = ?2 WHERE id = ?1",
            &[OwnedVal::Int(104), OwnedVal::Int(7)],
        )?;
        assert_eq!(
            fast.session.tree.lc_entries[lc_idx as usize].free_bytes,
            free_before + 9
        );
        // Pin exact page-header free bytes and byte-for-byte parity of leaf 2 against fast_paths=false.
        let fast_tk = fetch(
            &mut fast.session.pager,
            PageId { raw: 2 },
            VisibilityAt::Current,
            ReadHint::Seek,
        )?;
        let slow_tk = fetch(
            &mut slow.session.pager,
            PageId { raw: 2 },
            VisibilityAt::Current,
            ReadHint::Seek,
        )?;
        {
            let fp2 = slot_bytes(&fast.session.pager.pool, fast_tk.slot);
            let sp2 = slot_bytes(&slow.session.pager.pool, slow_tk.slot);
            assert_eq!(load_u16_be(fp2, 1), 0);
            assert_eq!(fp2[7], 9);
            let cnt = load_u16_be(fp2, 3) as u64;
            let content = load_u16_be(fp2, 5) as u64;
            assert_eq!(
                free_before + 9,
                (content - (8 + cnt * 2) + fp2[7] as u64) as u32
            );
            assert!(fp2 == sp2);
        }
        // Inner savepoint over an already-private leaf while head == 0 and frags <= MAX_FRAG_FAST:
        // private_known_slot rejects the outer-level ticket so the update forks via swap, and rollback
        // preserves the outer shrinks.
        let _ = fast.exec("SAVEPOINT sp")?;
        let _ = slow.exec("SAVEPOINT sp")?;
        w8_exec_args(
            fast,
            "UPDATE t SET tail = ?2 WHERE id = ?1",
            &[OwnedVal::Int(101), OwnedVal::Int(0)],
        )?;
        w8_exec_args(
            slow,
            "UPDATE t SET tail = ?2 WHERE id = ?1",
            &[OwnedVal::Int(101), OwnedVal::Int(0)],
        )?;
        w8_exec_args(
            fast,
            "UPDATE t SET mid = ?2 WHERE id = ?1",
            &[OwnedVal::Int(102), OwnedVal::Int(1)],
        )?;
        w8_exec_args(
            slow,
            "UPDATE t SET mid = ?2 WHERE id = ?1",
            &[OwnedVal::Int(102), OwnedVal::Int(1)],
        )?;
        assert_eq!(
            &*tp_rows(
                fast,
                "SELECT id, mid, tail FROM t WHERE id IN (101, 102) ORDER BY id"
            ),
            "101,0,0;102,1,1"
        );
        assert_eq!(
            &*tp_rows(
                slow,
                "SELECT id, mid, tail FROM t WHERE id IN (101, 102) ORDER BY id"
            ),
            "101,0,0;102,1,1"
        );
        let _ = fast.exec("ROLLBACK TO sp; RELEASE sp")?;
        let _ = slow.exec("ROLLBACK TO sp; RELEASE sp")?;
        assert_eq!(
            &*tp_rows(
                fast,
                "SELECT id, mid, tail FROM t WHERE id IN (101, 102) ORDER BY id"
            ),
            "101,0,100000;102,1000,1"
        );
        assert_eq!(
            &*tp_rows(
                slow,
                "SELECT id, mid, tail FROM t WHERE id IN (101, 102) ORDER BY id"
            ),
            "101,0,100000;102,1000,1"
        );
        // Shrink trailing and middle columns by 1, 2, and 3 bytes past MAX_FRAG_FAST (57) into swap fallback.
        for i in 1u64..101 {
            let id = i as i64;
            let next_val = if i % 3 == 0 {
                50_000 + id
            } else if i % 3 == 1 {
                500 + id
            } else {
                (i % 100) as i64
            };
            let sql = if i % 2 == 0 {
                "UPDATE t SET tail = ?2 WHERE id = ?1"
            } else {
                "UPDATE t SET mid = ?2 WHERE id = ?1"
            };
            w8_exec_args(fast, sql, &[OwnedVal::Int(id), OwnedVal::Int(next_val)])?;
            w8_exec_args(slow, sql, &[OwnedVal::Int(id), OwnedVal::Int(next_val)])?;
        }
        // delta = 7 (8-byte int -> 1-byte int) on a multi-row leaf, plus delete creating a freeblock (head != 0).
        w8_exec_args(
            fast,
            "UPDATE t SET mid = ?2 WHERE id = ?1",
            &[OwnedVal::Int(105), OwnedVal::Int(9)],
        )?;
        w8_exec_args(
            slow,
            "UPDATE t SET mid = ?2 WHERE id = ?1",
            &[OwnedVal::Int(105), OwnedVal::Int(9)],
        )?;
        w8_exec_args(fast, "DELETE FROM t WHERE id = ?1", &[OwnedVal::Int(50)])?;
        w8_exec_args(slow, "DELETE FROM t WHERE id = ?1", &[OwnedVal::Int(50)])?;
        w8_exec_args(
            fast,
            "UPDATE t SET tail = ?2 WHERE id = ?1",
            &[OwnedVal::Int(101), OwnedVal::Int(5)],
        )?;
        w8_exec_args(
            slow,
            "UPDATE t SET tail = ?2 WHERE id = ?1",
            &[OwnedVal::Int(101), OwnedVal::Int(5)],
        )?;
        let _ = fast.exec("COMMIT")?;
        let _ = slow.exec("COMMIT")?;
        assert_eq!(
            &*tp_rows(
                fast,
                "SELECT id, typeof(mid), mid, typeof(tail), tail FROM t ORDER BY id"
            ),
            &*tp_rows(
                slow,
                "SELECT id, typeof(mid), mid, typeof(tail), tail FROM t ORDER BY id"
            )
        );
        assert_eq!(&*tp_rows(fast, "PRAGMA integrity_check"), "ok");
        // Single-row leaf (count == 1) and delta >= 4 shrink.
        let _ = fast.exec("CREATE TABLE one(id INTEGER PRIMARY KEY, v INT); INSERT INTO one VALUES(1, 9000000000000000); BEGIN;")?;
        let _ = slow.exec("CREATE TABLE one(id INTEGER PRIMARY KEY, v INT); INSERT INTO one VALUES(1, 9000000000000000); BEGIN;")?;
        w8_exec_args(
            fast,
            "UPDATE one SET v = ?2 WHERE id = ?1",
            &[OwnedVal::Int(1), OwnedVal::Int(1_000_000_000)],
        )?;
        w8_exec_args(
            slow,
            "UPDATE one SET v = ?2 WHERE id = ?1",
            &[OwnedVal::Int(1), OwnedVal::Int(1_000_000_000)],
        )?;
        w8_exec_args(
            fast,
            "UPDATE one SET v = ?2 WHERE id = ?1",
            &[OwnedVal::Int(1), OwnedVal::Int(5)],
        )?;
        w8_exec_args(
            slow,
            "UPDATE one SET v = ?2 WHERE id = ?1",
            &[OwnedVal::Int(1), OwnedVal::Int(5)],
        )?;
        let _ = fast.exec("COMMIT")?;
        let _ = slow.exec("COMMIT")?;
        assert_eq!(&*tp_rows(fast, "SELECT id, v FROM one"), "1,5");
        assert_eq!(&*tp_rows(slow, "SELECT id, v FROM one"), "1,5");
        Ok(())
    }
}

#[test]
fn fd_ready_memo_caches_rowid_readiness_and_invalidates_on_ddl_savepoint_table_and_fk_mode()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = w8_open("/fd_ready_memo.db", true)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA foreign_keys = OFF; CREATE TABLE p(id INTEGER PRIMARY KEY, v INT); CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id)); CREATE TABLE chk(id INTEGER PRIMARY KEY, v INT CHECK(v >= 0)); CREATE TABLE wr(id INT PRIMARY KEY, v INT) WITHOUT ROWID; CREATE TABLE log(x INT); INSERT INTO p VALUES(1, 10);")?;
        assert!(db.session.insert.ready.fk_mode == ReadyFkMode::Empty);
        let _ = db.exec("BEGIN; INSERT INTO p VALUES(2, 20);")?;
        let Some(cat0) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let Some(pi) = cat0.schema.table_index("p") else {
            return Err(Error::Corrupt.into());
        };
        let Some(ci) = cat0.schema.table_index("c") else {
            return Err(Error::Corrupt.into());
        };
        let Some(chki) = cat0.schema.table_index("chk") else {
            return Err(Error::Corrupt.into());
        };
        let Some(wri) = cat0.schema.table_index("wr") else {
            return Err(Error::Corrupt.into());
        };
        let p_id = TableId { raw: pi as u32 };
        let c_id = TableId { raw: ci as u32 };
        let chk_id = TableId { raw: chki as u32 };
        let wr_id = TableId { raw: wri as u32 };
        let ep0 = db.session.pager.schema_epoch;
        // Warm memo for p with foreign_keys = OFF; verify repeated hit and
        // non-ready sibling tables (CHECK, WITHOUT ROWID) do not alias p's slot.
        assert!(fd_ready(&mut db.session, p_id));
        assert!(
            db.session.insert.ready.epoch == ep0
                && db.session.insert.ready.table == p_id
                && db.session.insert.ready.fk_mode == ReadyFkMode::Off
        );
        assert!(fd_ready(&mut db.session, p_id));
        assert!(!fd_ready(&mut db.session, chk_id));
        assert!(!fd_ready(&mut db.session, wr_id));
        assert!(fd_ready(&mut db.session, c_id));
        assert!(
            db.session.insert.ready.table == c_id
                && db.session.insert.ready.fk_mode == ReadyFkMode::Off
        );
        // Same-epoch foreign_keys toggle must miss the .Off memo entry and
        // reject both child and referenced parent tables (while keeping p/c
        // uncached for .On).
        db.session.rules.foreign_keys = true;
        assert!(!fd_ready(&mut db.session, c_id));
        assert!(!fd_ready(&mut db.session, p_id));
        assert!(db.session.insert.ready.fk_mode == ReadyFkMode::Off);
        db.session.rules.foreign_keys = false;
        assert!(fd_ready(&mut db.session, p_id));
        // DDL inside a savepoint bumps schema_epoch and invalidates the memo;
        // rolling back the savepoint advances schema_epoch again and restores readiness.
        let _ = db.exec("SAVEPOINT sp; CREATE TRIGGER tr_p AFTER INSERT ON p BEGIN INSERT INTO log VALUES(NEW.id); END;")?;
        let ep1 = db.session.pager.schema_epoch;
        assert!(ep1.raw > ep0.raw);
        assert!(!fd_ready(&mut db.session, p_id));
        w8_exec_args(
            db,
            "INSERT INTO p VALUES(?1, ?2)",
            &[OwnedVal::Int(3), OwnedVal::Int(30)],
        )?;
        assert_eq!(&*tp_rows(db, "SELECT x FROM log"), "3");
        let _ = db.exec("ROLLBACK TO sp; RELEASE sp;")?;
        let ep2 = db.session.pager.schema_epoch;
        assert!(ep2.raw > ep1.raw);
        // Catalog stays at ep1 until the next fresh_catalog reload, so fd_ready fails closed first.
        assert!(!fd_ready(&mut db.session, p_id));
        fresh_catalog(&mut db.session)?;
        assert!(fd_ready(&mut db.session, p_id));
        assert!(
            db.session.insert.ready.epoch == ep2
                && db.session.insert.ready.fk_mode == ReadyFkMode::Off
        );
        // Missing catalog and stale catalog epoch must fail closed even if memo matches.
        let saved_cat = std::mem::replace(&mut db.session.catalog, None);
        assert!(!fd_ready(&mut db.session, p_id));
        db.session.catalog = saved_cat;
        db.session.pager.schema_epoch = Epoch { raw: ep2.raw + 1 };
        assert!(!fd_ready(&mut db.session, p_id));
        db.session.pager.schema_epoch = ep2;
        assert!(fd_ready(&mut db.session, p_id));
        // Cross-transaction PRAGMA foreign_keys = ON rejects a dangling insert
        // and updates the memo to .On for an unrelated table (log).
        let _ = db.exec("COMMIT; PRAGMA foreign_keys = ON; BEGIN;")?;
        w8_exec_args(db, "INSERT INTO log VALUES(?1)", &[OwnedVal::Int(99)])?;
        let Some(cat1) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let Some(li) = cat1.schema.table_index("log") else {
            return Err(Error::Corrupt.into());
        };
        let log_id = TableId { raw: li as u32 };
        assert!(fd_ready(&mut db.session, log_id));
        assert!(
            db.session.insert.ready.table == log_id
                && db.session.insert.ready.fk_mode == ReadyFkMode::On
        );
        assert!(!fd_ready(&mut db.session, c_id));
        assert!(!w8_try_args(
            db,
            "INSERT INTO c VALUES(?1, ?2)",
            &[OwnedVal::Int(1), OwnedVal::Int(999)]
        )?);
        w8_exec_args(
            db,
            "INSERT INTO c VALUES(?1, ?2)",
            &[OwnedVal::Int(1), OwnedVal::Int(1)],
        )?;
        let _ = db.exec("COMMIT;")?;
        assert_eq!(&*tp_rows(db, "SELECT id, pid FROM c"), "1,1");
        assert_eq!(&*tp_rows(db, "SELECT x FROM log"), "99");
        Ok(())
    }
}

#[test]
fn nb_take_run_matches_nb_take_on_valid_table_leaf_cells_applies_left_overrides_and_rejects_corrupt_bounds()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = w8_open("/w8nb", true)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("PRAGMA page_size = 1024; CREATE TABLE t(id INTEGER PRIMARY KEY, b BLOB)")?;
        // 9-byte (negative), 1-byte, 2-byte, 3-byte, and 4-byte rowids, plus
        // exact total == 127 (fast path), total == 128 (fallback), and overflow.
        let _ = db.exec("INSERT INTO t VALUES(-5, X'aa'), (7, X'bb'), (300, X'cc'), (20000, X'dd'), (3000000, X'ee'), (4000000, zeroblob(123)), (5000000, zeroblob(124)), (6000000, zeroblob(1100))")?;
        let _ = db.exec("BEGIN")?;
        let cat_ref = db.session.catalog.clone();
        let Some(cat) = &cat_ref else {
            return Err(Error::Corrupt.into());
        };
        let primary = &cat.trees[cat.tables[0].primary.raw as usize];
        let root = primary.root;
        let g = db.session.pager.pool.geometry;
        let u = g.usable;
        let t0 = fetch(
            &mut db.session.pager,
            root,
            VisibilityAt::Current,
            ReadHint::Seek,
        )?;
        let mut page = Bytes::new();
        page.extend_from_slice(&page_view(&db.session.pager, t0)?[..u as usize]);
        let n = tr_table_head(&page, root, g, primary)?;
        assert!(matches!(n.kind, NodeKind::TableLeaf));
        assert_eq!(n.count, 8);
        // Confirm slots 5, 6, and 7 sit on total == 127, total == 128, and overflow.
        let off5 = load_u16_be(&page, n.first as u64 + 10) as u64;
        let off6 = load_u16_be(&page, n.first as u64 + 12) as u64;
        let off7 = load_u16_be(&page, n.first as u64 + 14) as u64;
        let (tot5, _) = cell_varint(&page, off5)?;
        let (tot6, _) = cell_varint(&page, off6)?;
        let (_, data7) = node_cell(&page, root, g, n.kind, off7 as u32)?;
        assert_eq!(tot5, 127);
        assert_eq!(tot6, 128);
        let Some(pay7) = data7 else {
            return Err(Error::Corrupt.into());
        };
        assert!(matches!(pay7.first, Some(_)));
        // Full run with base (0) < content exercises the wrapping bias and matches nb_take.
        assert!(n.content > 0);
        let mut got = neighborhood_new();
        let mut want = neighborhood_new();
        nb_take_run(&page, root, g, n, 0, n.count, &mut got, None)?;
        for k in 0..n.count {
            nb_take(&page, root, g, n, k, &mut want, None)?;
        }
        assert_eq!(got.cells.len() as u64, want.cells.len() as u64);
        for i in 0..want.cells.len() as u64 {
            assert!(got.cells[i as usize].rowid == want.cells[i as usize].rowid);
            assert!(got.cells[i as usize].left == want.cells[i as usize].left);
            assert!(nb_body(&got, i)? == nb_body(&want, i)?);
        }
        // Subrange with base > content and a prior cell checks non-wrapping bias and left override.
        let prior_left = PageId { raw: 77 };
        let override_left = PageId { raw: 9 };
        let mut sub = neighborhood_new();
        nb_push(&mut sub, &page, Some(prior_left), Some(1))?;
        assert!(sub.bytes.len() as u64 > n.content as u64);
        nb_take_run(&page, root, g, n, 1, 7, &mut sub, Some(override_left))?;
        assert_eq!(sub.cells.len() as u64, 7);
        assert!(sub.cells[0].left == Some(prior_left));
        assert!(sub.cells[1].left == Some(override_left));
        for j in 2u64..7 {
            assert!(matches!(sub.cells[j as usize].left, None));
        }
        for j in 1u64..7 {
            assert!(sub.cells[j as usize].rowid == want.cells[j as usize].rowid);
            assert!(nb_body(&sub, j)? == nb_body(&want, j)?);
        }
        // An empty range with a left override pushes nothing and succeeds.
        let mut empty = neighborhood_new();
        nb_take_run(&page, root, g, n, 3, 3, &mut empty, Some(override_left))?;
        assert_eq!(empty.cells.len() as u64, 0);
        // A pointer array that runs past u fails Corrupt before any cell is pushed.
        let mut bad_nb = neighborhood_new();
        let n_past = Node {
            first: (u + 1) as u32,
            ..n
        };
        assert!(matches!(
            nb_take_run(&page, root, g, n_past, 0, 1, &mut bad_nb, None),
            Err(Error::Corrupt)
        ));
        assert_eq!(bad_nb.cells.len() as u64, 0);
        let n_odd = Node {
            first: (u - 1) as u32,
            ..n
        };
        assert!(matches!(
            nb_take_run(&page, root, g, n_odd, 0, 1, &mut bad_nb, None),
            Err(Error::Corrupt)
        ));
        assert_eq!(bad_nb.cells.len() as u64, 0);
        let mut tail_page = Bytes::new();
        tail_page.extend_from_slice(&page);
        let off0 = load_u16_be(&page, n.first as u64);
        store_u16_be(&mut tail_page, u - 2, off0);
        let n_short = Node {
            first: (u - 2) as u32,
            ..n
        };
        assert!(matches!(
            nb_take_run(&tail_page, root, g, n_short, 0, 2, &mut bad_nb, None),
            Err(Error::Corrupt)
        ));
        assert_eq!(bad_nb.cells.len() as u64, 0);
        // Corrupt cell offsets: below content, equal to u, and a 3-byte cell at u - 3.
        let mut bad = Bytes::new();
        bad.extend_from_slice(&page);
        let p0 = n.first as u64;
        store_u16_be(&mut bad, p0, (n.content - 1) as u16);
        assert!(matches!(
            nb_take_run(&bad, root, g, n, 0, 1, &mut bad_nb, None),
            Err(Error::Corrupt)
        ));
        store_u16_be(&mut bad, p0, u as u16);
        assert!(matches!(
            nb_take_run(&bad, root, g, n, 0, 1, &mut bad_nb, None),
            Err(Error::Corrupt)
        ));
        let near_end = u - 3;
        store_u16_be(&mut bad, p0, near_end as u16);
        bad[near_end as usize] = 1;
        bad[(near_end + 1) as usize] = 1;
        bad[(near_end + 2) as usize] = 0;
        assert!(matches!(
            nb_take_run(&bad, root, g, n, 0, 1, &mut bad_nb, None),
            Err(Error::Corrupt)
        ));
        let _ = db.exec("ROLLBACK")?;
        Ok(())
    }
}
