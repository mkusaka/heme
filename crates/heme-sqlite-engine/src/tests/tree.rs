use super::*;

// Spine witnesses for freelist grants and frees, overflow chains,
// cursor order and the one bottom-up balance over all four node kinds at
// tiny pages with four frames. Every test runs on real temporary files.
pub fn tt_stamp(n: u64, j: u64) -> u8 {
    ((n >> (8 * (3 - j % 4))) & 0xff) as u8
}

/// Page 1 an empty schema leaf, then one empty leaf root per kind byte, then
/// spare zeroed pages. Every trailer byte [U, S) carries its page number as a
/// repeated BE32 stamp.
pub fn tt_image(size: u64, reserved: u8, kinds: &[u8], spare: u64) -> Result<Vec<u8>, Error> {
    let mut h = virtual_head();
    h.header.page_size = size;
    h.header.reserved = reserved;
    let n = 1 + kinds.len() as u64 + spare;
    h.header.page_count = n;
    let u = size - reserved as u64;
    let mut b = vec![0; (n * size) as usize];
    encode_head(h, &mut b)?;
    for i in 0..n {
        let base = i * size;
        let off = if i == 0 { 100u64 } else { 0 };
        if i <= kinds.len() as u64 {
            b[(base + off) as usize] = if i == 0 {
                PAGE_LEAF_TABLE
            } else {
                kinds[(i - 1) as usize]
            };
            if u != 65536 {
                store_u16_le(&mut b, base + off + 5, (u as u16).swap_bytes());
            }
        }
        for j in u..size {
            b[(base + j) as usize] = tt_stamp(i + 1, j - u);
        }
    }
    Ok(b)
}

pub fn tt_table(root: u32) -> TreeSpec {
    TreeSpec {
        id: TreeId { raw: 1 },
        root: pg(root),
        kind: TreeKind::Rowids(TableId { raw: 0 }),
        slots: Vec::new(),
        order: Vec::new(),
        unique: UniquePrefix::None,
        partial: None,
    }
}

pub fn tt_index(root: u32) -> TreeSpec {
    TreeSpec {
        id: TreeId { raw: 2 },
        root: pg(root),
        kind: TreeKind::Secondary(IndexId { raw: 0 }),
        slots: vec![Field::Column(ColumnId { raw: 0 }), Field::Rowid],
        order: vec![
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
        unique: UniquePrefix::None,
        partial: None,
    }
}

pub fn tt_schema() -> TreeSpec {
    TreeSpec {
        id: TreeId { raw: 0 },
        root: pg(1),
        kind: TreeKind::Schema,
        slots: Vec::new(),
        order: Vec::new(),
        unique: UniquePrefix::None,
        partial: None,
    }
}

pub fn tt_text(id: u64, width: u64) -> Vec<u8> {
    let mut text: Vec<u8> = Vec::new();
    for k in 0..width {
        text.push((97 + id.wrapping_add(k) % 26) as u8);
    }
    text
}

/// Table row: (id, text of width bytes).
pub fn tt_row(id: i64, width: u64) -> Result<Bytes, Error> {
    let vals: Vec<OwnedVal> = vec![OwnedVal::Int(id), OwnedVal::Text(tt_text(id as u64, width))];
    let mut out = Bytes::new();
    put_record(&vals, id, &[], &mut out)?;
    Ok(out)
}

/// Index key: four-digit k padded with x to width, then the rowid.
pub fn tt_key(k: u64, id: i64, width: u64) -> Result<Bytes, Error> {
    let mut text: Vec<u8> = Vec::new();
    for &d in [1000u64, 100, 10, 1].iter() {
        text.push((48 + (k / d) % 10) as u8);
    }
    while (text.len() as u64) < width {
        text.push(120);
    }
    let vals: Vec<OwnedVal> = vec![OwnedVal::Text(text)];
    let mut out = Bytes::new();
    let slots: Vec<Field> = vec![Field::Column(ColumnId { raw: 0 }), Field::Rowid];
    put_record(&vals, id, &slots, &mut out)?;
    Ok(out)
}

pub fn tt_open(dir: &str, name: &str, image: &[u8], frames: u64) -> Result<Pager, Error> {
    lp_seed(&Str::from(format!("{dir}/{name}")), image)?;
    let p = lp_open(&Str::from(format!("{dir}/{name}")), dir, frames)?;
    Ok(p)
}

pub fn tt_put(
    p: &mut Pager,
    spec: &TreeSpec,
    id: i64,
    width: u64,
    w: &mut TreeWork,
) -> Result<(), Error> {
    let row = tt_row(id, width)?;
    change_cell(p, spec, Change::Add(Key::Rowid(id), &row), w)
}

pub fn tt_del(p: &mut Pager, spec: &TreeSpec, id: i64, w: &mut TreeWork) -> Result<(), Error> {
    change_cell(p, spec, Change::Remove(Key::Rowid(id)), w)
}

pub fn tt_kput(
    p: &mut Pager,
    spec: &TreeSpec,
    k: u64,
    id: i64,
    width: u64,
    w: &mut TreeWork,
) -> Result<(), Error> {
    let key = tt_key(k, id, width)?;
    change_cell(p, spec, Change::Add(Key::Record(&key, 2), &key), w)
}

pub fn tt_kdel(
    p: &mut Pager,
    spec: &TreeSpec,
    k: u64,
    id: i64,
    width: u64,
    w: &mut TreeWork,
) -> Result<(), Error> {
    let key = tt_key(k, id, width)?;
    change_cell(p, spec, Change::Remove(Key::Record(&key, 2)), w)
}

/// Rowids in cursor order.
pub fn tt_scan(p: &mut Pager, spec: &TreeSpec, dir: Direction) -> Result<Vec<i64>, Error> {
    let mut c = open_cursor(p, spec, VisibilityAt::Current, dir);
    let mut d = decode_new();
    let mut out: Vec<i64> = Vec::new();
    let mut at = first(p, spec, &mut c)?;
    while let Some(pos) = at {
        out.push(place_rowid(p, spec, &c, pos)?);
        at = advance(p, spec, &mut c, &mut d)?;
    }
    Ok(out)
}

/// The rowid field of an index entry's full payload.
pub fn tt_entry_id(
    p: &mut Pager,
    spec: &TreeSpec,
    c: &Cursor,
    pos: Place,
    d: &mut Decode,
) -> Result<i64, Error> {
    let data = payload_at(p, spec, c, pos)?;
    load_payload(p, c.at, data, &mut d.bytes)?;
    rec_fill(&d.bytes, 2, &mut d.left)?;
    match rec_val(&d.bytes, &d.left, 1)? {
        Val::Int(x) => Ok(x),
        _ => Err(Error::Corrupt),
    }
}

/// Index rowids in cursor order.
pub fn tt_kscan(p: &mut Pager, spec: &TreeSpec, dir: Direction) -> Result<Vec<i64>, Error> {
    let mut c = open_cursor(p, spec, VisibilityAt::Current, dir);
    let mut d = decode_new();
    let mut out: Vec<i64> = Vec::new();
    let mut at = first(p, spec, &mut c)?;
    while let Some(pos) = at {
        out.push(tt_entry_id(p, spec, &c, pos, &mut d)?);
        at = advance(p, spec, &mut c, &mut d)?;
    }
    Ok(out)
}

pub fn tt_seek(
    p: &mut Pager,
    spec: &TreeSpec,
    dir: Direction,
    key: i64,
    bound: BoundKind,
) -> Result<Option<i64>, Error> {
    let mut c = open_cursor(p, spec, VisibilityAt::Current, dir);
    let mut d = decode_new();
    match seek(p, spec, &mut c, Key::Rowid(key), bound, &mut d)? {
        Some(pos) => Ok(Some(place_rowid(p, spec, &c, pos)?)),
        None => Ok(None),
    }
}

/// Prove every node, uniform leaf depth, table fences and chain links; record each
/// tree and overflow page once. Returns the subtree's rowid range for table trees.
pub fn tt_walk(
    p: &mut Pager,
    spec: &TreeSpec,
    id: PageId,
    depth: u64,
    leaf_depth: &mut u64,
    seen: &mut Vec<u32>,
    check: &mut LayoutScratch,
) -> Result<Option<(i64, i64)>, Error> {
    if depth > MAX_BTREE_DEPTH {
        return Err(Error::Corrupt);
    }
    seen.push(id.raw);
    let n = tr_checked(p, spec, id, check)?;
    let g = p.pool.geometry;
    let mut lo: Option<i64> = None;
    let mut hi: Option<i64> = None;
    for k in 0..n.count {
        let (cell, data) = tr_cell(p, VisibilityAt::Current, id, n, k)?;
        if let Some(dd) = data {
            if let Some(f) = dd.first {
                let mut left = dd.total - dd.local as u64;
                let mut cur = f;
                loop {
                    seen.push(cur.raw);
                    let t = fetch(p, cur, VisibilityAt::Current, ReadHint::Seek)?;
                    let raw = be32(page_view(p, t)?, 0)?;
                    let take = left.min(g.usable - 4);
                    left -= take;
                    if left == 0 {
                        if raw != 0 {
                            return Err(Error::Corrupt);
                        }
                        break;
                    }
                    cur = node_page_ref(g, cur, raw)?;
                }
            }
        }
        if matches!(n.kind, NodeKind::TableLeaf) {
            let Some(r) = cell.rowid else {
                return Err(Error::Corrupt);
            };
            if matches!(lo, None) {
                lo = Some(r);
            }
            if let Some(h) = hi {
                if h >= r {
                    return Err(Error::Corrupt);
                }
            }
            hi = Some(r);
        }
    }
    if tr_leaf(n.kind) {
        if *leaf_depth == 0 {
            *leaf_depth = depth + 1;
        } else if *leaf_depth != depth + 1 {
            return Err(Error::Corrupt);
        }
        if let Some(a) = lo {
            if let Some(b) = hi {
                return Ok(Some((a, b)));
            }
        }
        return Ok(None);
    }
    let mut prev: Option<i64> = None;
    let mut out_lo: Option<i64> = None;
    let mut out_hi: Option<i64> = None;
    for k in 0..n.count + 1 {
        let child = tr_child(p, VisibilityAt::Current, id, n, k)?;
        let range = tt_walk(p, spec, child, depth + 1, leaf_depth, seen, check)?;
        if matches!(n.kind, NodeKind::TableBranch) {
            let Some((a, b)) = range else {
                return Err(Error::Corrupt);
            };
            if let Some(f) = prev {
                if a <= f {
                    return Err(Error::Corrupt);
                }
            }
            if k < n.count {
                let (cell, _) = tr_cell(p, VisibilityAt::Current, id, n, k)?;
                let Some(fence) = cell.rowid else {
                    return Err(Error::Corrupt);
                };
                if b > fence {
                    return Err(Error::Corrupt);
                }
                prev = Some(fence);
            }
            if matches!(out_lo, None) {
                out_lo = Some(a);
            }
            out_hi = Some(b);
        }
    }
    if let Some(a) = out_lo {
        if let Some(b) = out_hi {
            return Ok(Some((a, b)));
        }
    }
    Ok(None)
}

/// Every page from 1 to the extent is exactly one of: a fixed page, a tree or
/// overflow page of the given trees, or a freelist entry.
pub fn tt_account(p: &mut Pager, trees: &[TreeSpec], fixed: &[u32]) -> Result<bool, Error> {
    let mut seen: Vec<u32> = Vec::new();
    for &f in fixed.iter() {
        seen.push(f);
    }
    let mut check = layout_new();
    for spec in trees.iter() {
        let mut depth = 0u64;
        let _ = tt_walk(p, spec, spec.root, 0, &mut depth, &mut seen, &mut check)?;
    }
    for &f in freelist_pages(p)?.iter() {
        seen.push(f);
    }
    let n = page_count(p);
    let mut marks = vec![false; (n + 1) as usize];
    for &s in seen.iter() {
        if s == 0 || s as u64 > n || marks[s as u64 as usize] {
            return Ok(false);
        }
        marks[s as u64 as usize] = true;
    }
    Ok(seen.len() as u64 == n)
}

pub fn tt_width(k: u64, wide: u64) -> u64 {
    if k == 12 {
        8
    } else if k == 36 {
        56
    } else if k == 40 {
        58
    } else if k % 4 == 3 {
        wide
    } else {
        57
    }
}

/// Pull a bare chain through the same walk a cell payload uses.
pub fn tt_pull(
    p: &mut Pager,
    first_page: PageId,
    total: u64,
    got: &mut Bytes,
) -> Result<(), Error> {
    let mut walk = walk_payload(Payload {
        page: pg(2),
        off: 0,
        total,
        local: 0,
        first: Some(first_page),
    })?;
    pull_payload(p, VisibilityAt::Current, &mut walk, total, got)?;
    if matches!(walk.next, Some(_)) {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn tt_link(p: &mut Pager, page: u32, next: u8) -> Result<(), Error> {
    let mut link = vec![0; 4];
    link[3] = next;
    let wt = {
        let permit = permit_page(p, pg(page), WriteCause::Existing)?;
        writable(p, permit)
    }?;
    patch_page(p, wt, Patch::Replace(0, &link))
}

/// A schema body change publishes only with its cookie change.
pub fn tt_cookie(p: &mut Pager) -> Result<(), Error> {
    let mut h = header(p);
    h.schema_cookie += 1;
    edit_header(p, h)
}

/// The frozen encode_record shape over put_record: -1 NULL, -2 rowid, k column k.
pub fn tt_record(vals: &Vec<OwnedVal>, id: i64, slots: &Vec<i64>) -> Result<Vec<u8>, Error> {
    let mut fields: Vec<Field> = Vec::new();
    for &s in slots.iter() {
        if s == -1 {
            fields.push(Field::NullAlias);
        } else if s == -2 {
            fields.push(Field::Rowid);
        } else if s < 0 {
            return Err(Error::Usage);
        } else {
            fields.push(Field::Column(ColumnId { raw: s as u32 }));
        }
    }
    let mut out = Bytes::new();
    put_record(vals, id, &fields, &mut out)?;
    Ok(out)
}

pub fn tt_scramble(i: u64, n: u64) -> u64 {
    (i * 7919 + 13) % n
}

pub fn tt_node(p: &mut Pager, spec: &TreeSpec, id: u32) -> Result<Node, Error> {
    let mut check = layout_new();
    tr_checked(p, spec, pg(id), &mut check)
}

#[test]
fn tree_table_rows_split_the_fixed_root_scan_both_ways_and_seek_both_bounds_at_512_bytes_with_four_frames()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-table")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 0, &[PAGE_LEAF_TABLE], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let spec = tt_table(2);
    let mut w = tree_work();
    begin(p, Transaction::Explicit)?;
    let n = 400u64;
    for i in 0..n {
        let id = tt_scramble(i, n);
        let width = if id % 37 == 0 {
            700u64
        } else {
            4 + (id * 13) % 117
        };
        tt_put(p, &spec, (id * 2) as i64, width, &mut w)?;
    }
    assert!(tt_account(p, &[tt_table(2)], &[1])?);
    let root = tt_node(p, &spec, 2)?;
    assert!(matches!(root.kind, NodeKind::TableBranch) && root.count >= 1);
    let asc = tt_scan(p, &spec, Direction::Asc)?;
    assert_eq!(asc.len() as u64, n);
    for i in 0..n {
        assert_eq!(asc[i as usize], (2 * i) as i64);
    }
    let desc = tt_scan(p, &spec, Direction::Desc)?;
    for i in 0..n {
        assert_eq!(desc[i as usize], (2 * (n - 1 - i)) as i64);
    }
    assert!(tt_seek(p, &spec, Direction::Asc, 101, BoundKind::Lower)? == Some(102));
    assert!(tt_seek(p, &spec, Direction::Asc, 102, BoundKind::Lower)? == Some(102));
    assert!(tt_seek(p, &spec, Direction::Asc, 102, BoundKind::Upper)? == Some(104));
    assert!(tt_seek(p, &spec, Direction::Desc, 101, BoundKind::Lower)? == Some(100));
    assert!(tt_seek(p, &spec, Direction::Desc, 102, BoundKind::Lower)? == Some(102));
    assert!(tt_seek(p, &spec, Direction::Desc, 102, BoundKind::Upper)? == Some(100));
    assert!(matches!(
        tt_seek(p, &spec, Direction::Asc, 798, BoundKind::Upper)?,
        None
    ));
    assert!(matches!(
        tt_seek(p, &spec, Direction::Desc, 0, BoundKind::Upper)?,
        None
    ));
    assert!(tt_seek(p, &spec, Direction::Asc, -5, BoundKind::Lower)? == Some(0));
    assert!(
        (match 'try_1: {
            match tt_put(p, &spec, 10, 8, &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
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
fn tree_table_deletes_shrink_to_one_row_then_an_empty_root_leaf_with_every_page_accounted()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-shrink")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 0, &[PAGE_LEAF_TABLE], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let spec = tt_table(2);
    let mut w = tree_work();
    begin(p, Transaction::Explicit)?;
    let n = 300u64;
    for i in 0..n {
        tt_put(
            p,
            &spec,
            i as i64,
            if i % 29 == 0 { 900 } else { 30 },
            &mut w,
        )?;
    }
    for i in 0..n {
        let id = tt_scramble(i, n);
        if id != 77 {
            tt_del(p, &spec, id as i64, &mut w)?;
        }
        if i % 50 == 0 {
            assert!(tt_account(p, &[tt_table(2)], &[1])?);
        }
    }
    let one = tt_scan(p, &spec, Direction::Asc)?;
    assert!(one.len() == 1 && one[0] == 77);
    let root = tt_node(p, &spec, 2)?;
    assert!(matches!(root.kind, NodeKind::TableLeaf) && root.count == 1);
    assert!(
        (match 'try_2: {
            match tt_del(p, &spec, 78, &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    tt_del(p, &spec, 77, &mut w)?;
    let empty = tt_node(p, &spec, 2)?;
    assert!(matches!(empty.kind, NodeKind::TableLeaf) && empty.count == 0);
    assert!(tt_account(p, &[tt_table(2)], &[1])?);
    assert_eq!(freelist_pages(p)?.len() as u64, page_count(p) - 2);
    Ok(())
}

#[test]
fn tree_replace_moves_a_row_into_overflow_and_back_freeing_the_old_chain_once() -> TestResult {
    let tmp = TempDir::with_prefix("w2-replace")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 32, &[PAGE_LEAF_TABLE], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let spec = tt_table(2);
    let mut w = tree_work();
    begin(p, Transaction::Explicit)?;
    for i in 0..6u64 {
        tt_put(p, &spec, i as i64, 20, &mut w)?;
    }
    let big = tt_row(3, 2200)?;
    change_cell(p, &spec, Change::Replace(Key::Rowid(3), &big), &mut w)?;
    assert!(tt_account(p, &[tt_table(2)], &[1])?);
    let grown = page_count(p);
    assert!(grown >= 2 + (2200 / 476));
    let small = tt_row(3, 20)?;
    change_cell(p, &spec, Change::Replace(Key::Rowid(3), &small), &mut w)?;
    assert!(tt_account(p, &[tt_table(2)], &[1])?);
    assert_eq!(freelist_pages(p)?.len() as u64, grown - 2);
    let mut c = open_cursor(p, &spec, VisibilityAt::Current, Direction::Asc);
    let mut d = decode_new();
    let pos = seek(p, &spec, &mut c, Key::Rowid(3), BoundKind::Lower, &mut d)?;
    let Some(at) = pos else {
        return Err(Error::Corrupt.into());
    };
    let data = payload_at(p, &spec, &c, at)?;
    load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
    assert!(&d.bytes == &small);
    assert!(
        (match 'try_3: {
            let x = match tt_row(99, 4) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match change_cell(p, &spec, Change::Replace(Key::Rowid(99), &x), &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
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
fn tree_index_entries_promote_real_records_and_branch_deletes_keep_every_other_key_exactly_once()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-index")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 0, &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let spec = tt_index(3);
    let mut w = tree_work();
    begin(p, Transaction::Explicit)?;
    let n = 360u64;
    for i in 0..n {
        let k = tt_scramble(i, n);
        tt_kput(
            p,
            &spec,
            k,
            k as i64,
            if k % 41 == 0 { 140 } else { 30 },
            &mut w,
        )?;
    }
    assert!(tt_account(p, &[tt_table(2), tt_index(3)], &[1])?);
    let root = tt_node(p, &spec, 3)?;
    assert!(matches!(root.kind, NodeKind::IndexBranch));
    let ids = tt_kscan(p, &spec, Direction::Asc)?;
    assert_eq!(ids.len() as u64, n);
    for i in 0..n {
        assert_eq!(ids[i as usize], i as i64);
    }
    assert!(
        (match 'try_4: {
            match tt_kput(p, &spec, 5, 5, 30, &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    // Delete whatever key sits first in the root, repeatedly: each is a branch hit.
    let mut gone: Vec<i64> = Vec::new();
    for _round in 0u64..25 {
        let top = tt_node(p, &spec, 3)?;
        if !matches!(top.kind, NodeKind::IndexBranch) {
            break;
        }
        let (_, data) = tr_cell(p, VisibilityAt::Current, pg(3), top, 0)?;
        let Some(dd) = data else {
            return Err(Error::Corrupt.into());
        };
        load_payload(p, VisibilityAt::Current, dd, &mut w.decode.aux)?;
        rec_fill(&w.decode.aux, 2, &mut w.decode.right)?;
        let id = match rec_val(&w.decode.aux, &w.decode.right, 1)? {
            Val::Int(x) => x,
            _ => return Err(Error::Corrupt.into()),
        };
        tt_kdel(
            p,
            &spec,
            id as u64,
            id,
            if id % 41 == 0 { 140 } else { 30 },
            &mut w,
        )?;
        gone.push(id);
        assert!(tt_account(p, &[tt_table(2), tt_index(3)], &[1])?);
    }
    assert!(gone.len() >= 3);
    let left = tt_kscan(p, &spec, Direction::Asc)?;
    assert_eq!(left.len() as u64, n - gone.len() as u64);
    let back = tt_kscan(p, &spec, Direction::Desc)?;
    for i in 0..left.len() as u64 {
        assert_eq!(back[i as usize], left[(left.len() as u64 - 1 - i) as usize]);
    }
    for i in 1..left.len() as u64 {
        assert!(left[(i - 1) as usize] < left[i as usize]);
    }
    for &g in gone.iter() {
        for &x in left.iter() {
            assert!(x != g);
        }
    }
    for &x in left.iter() {
        tt_kdel(
            p,
            &spec,
            x as u64,
            x,
            if x % 41 == 0 { 140 } else { 30 },
            &mut w,
        )?;
    }
    let empty = tt_node(p, &spec, 3)?;
    assert!(matches!(empty.kind, NodeKind::IndexLeaf) && empty.count == 0);
    assert!(tt_account(p, &[tt_table(2), tt_index(3)], &[1])?);
    Ok(())
}

#[test]
fn tree_p05_page_1_takes_a_zero_cell_0x05_top_for_one_445_byte_schema_record_and_collapses_on_delete()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-genesis")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 0, &[], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let spec = tt_schema();
    let mut w = tree_work();
    let row = tt_row(1, 441)?;
    assert_eq!(row.len() as u64, 445);
    begin(p, Transaction::Explicit)?;
    change_cell(p, &spec, Change::Add(Key::Rowid(1), &row), &mut w)?;
    let top = tt_node(p, &spec, 1)?;
    let Some(child) = top.right else {
        return Err(Error::Corrupt.into());
    };
    assert!(matches!(top.kind, NodeKind::TableBranch) && top.count == 0 && child.raw == 2);
    let below = tt_node(p, &spec, 2)?;
    assert!(matches!(below.kind, NodeKind::TableLeaf) && below.count == 1);
    assert_eq!(tt_scan(p, &spec, Direction::Asc)?.len() as u64, 1);
    tt_cookie(p)?;
    match seal(p)? {
        Some(batch) => publish(
            p,
            batch,
            Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            },
        )?,
        None => return Err(Error::Corrupt.into()),
    }
    let main = lp_read(&Str::from(format!("{dir}/db")))?;
    assert!(
        main[100] == PAGE_INTERIOR_TABLE
            && main[103] == 0
            && main[104] == 0
            && be32(&main, 108)? == 2
    );
    begin(p, Transaction::Explicit)?;
    tt_del(p, &spec, 1, &mut w)?;
    tt_cookie(p)?;
    let back = tt_node(p, &spec, 1)?;
    assert!(matches!(back.kind, NodeKind::TableLeaf) && back.count == 0);
    let free = freelist_pages(p)?;
    assert!(free.len() == 1 && free[0] == 2);
    assert!(tt_account(p, &[tt_schema()], &[])?);
    Ok(())
}

#[test]
fn tree_a_three_level_index_root_delete_installs_the_wider_predecessor_exactly_once() -> TestResult
{
    let tmp = TempDir::with_prefix("w2-donor")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    for &wide in [34u64, 110].iter() {
        let image = tt_image(512, 0, &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX], 0)?;
        let p = tt_open(dir, &Str::from(format!("db{wide}")), &image, 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let spec = tt_index(3);
        let mut w = tree_work();
        begin(p, Transaction::Explicit)?;
        for k in 1..200u64 {
            tt_kput(p, &spec, k, k as i64, tt_width(k, wide), &mut w)?;
        }
        let top = tt_node(p, &spec, 3)?;
        assert!(matches!(top.kind, NodeKind::IndexBranch));
        let (_, data) = tr_cell(p, VisibilityAt::Current, pg(3), top, 0)?;
        let Some(dd) = data else {
            return Err(Error::Corrupt.into());
        };
        load_payload(p, VisibilityAt::Current, dd, &mut w.decode.aux)?;
        rec_fill(&w.decode.aux, 2, &mut w.decode.right)?;
        let id = match rec_val(&w.decode.aux, &w.decode.right, 1)? {
            Val::Int(x) => x,
            _ => return Err(Error::Corrupt.into()),
        };
        tt_kdel(p, &spec, id as u64, id, tt_width(id as u64, wide), &mut w)?;
        assert!(matches!(w.pending_replace, None));
        let ids = tt_kscan(p, &spec, Direction::Asc)?;
        assert_eq!(ids.len() as u64, 198);
        let mut j = 0u64;
        for k in 1..200u64 {
            if k as i64 == id {
                continue;
            }
            assert_eq!(ids[j as usize], k as i64);
            j += 1;
        }
        assert!(tt_account(p, &[tt_table(2), tt_index(3)], &[1])?);
        assert!(matches!(tt_node(p, &spec, 3)?.kind, NodeKind::IndexBranch));
    }
    Ok(())
}

#[test]
fn tree_committed_trees_reopen_intact_and_an_aborted_transaction_leaves_no_trace() -> TestResult {
    let tmp = TempDir::with_prefix("w2-reopen")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 0, &[PAGE_LEAF_TABLE], 0)?;
    lp_seed(&Str::from(format!("{dir}/db")), &image)?;
    let spec = tt_table(2);
    let mut w = tree_work();
    {
        let p = lp_open(&Str::from(format!("{dir}/db")), dir, 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        begin(p, Transaction::Explicit)?;
        for i in 0..150u64 {
            tt_put(p, &spec, i as i64, 40, &mut w)?;
        }
        match seal(p)? {
            Some(batch) => publish(
                p,
                batch,
                Settings {
                    sync: SyncPolicy::Default,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            )?,
            None => return Err(Error::Corrupt.into()),
        }
    }
    let q = lp_open(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut q_scope = Scoped::new(q, Pager::close);
    let q = &mut *q_scope;
    assert_eq!(tt_scan(q, &spec, Direction::Asc)?.len() as u64, 150);
    begin(q, Transaction::Explicit)?;
    for i in 150..300u64 {
        tt_put(q, &spec, i as i64, 40, &mut w)?;
    }
    for i in 0..100u64 {
        tt_del(q, &spec, i as i64, &mut w)?;
    }
    assert_eq!(tt_scan(q, &spec, Direction::Asc)?.len() as u64, 200);
    abort(q)?;
    let ids = tt_scan(q, &spec, Direction::Asc)?;
    assert!(ids.len() == 150 && ids[0] == 0 && ids[149] == 149);
    Ok(())
}

#[test]
fn space_freelist_pops_the_head_trunk_s_last_leaf_then_the_empty_trunk_then_extends_frees_respect_u_4_8()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-free")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 32, &[], 140)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let g = p.pool.geometry;
    assert!(trunk_capacity(g) == 118 && trunk_fill_limit(g) == 112);
    begin(p, Transaction::Explicit)?;
    for n in 2u32..115 {
        free_page(
            p,
            Detached {
                page: pg(n),
                use_as: PageUse::FreeTrunk,
            },
        )?;
    }
    assert!(header(p).freelist_trunk == 2 && header(p).freelist_pages == 113);
    free_page(
        p,
        Detached {
            page: pg(115),
            use_as: PageUse::FreeTrunk,
        },
    )?;
    let list = freelist_pages(p)?;
    assert!(
        list.len() == 114 && list[0] == 115 && list[1] == 2 && list[2] == 3 && list[113] == 114
    );
    let a = allocate_page(p, PageUse::FreeTrunk)?;
    let aid = detached_page(&a);
    free_page(p, a)?;
    assert!(aid == pg(115));
    let b = allocate_page(p, PageUse::FreeTrunk)?;
    let bid = detached_page(&b);
    attach_page(p, b, pg(1), 0)?;
    assert!(bid == pg(115));
    let c = allocate_page(p, PageUse::FreeTrunk)?;
    let cid = detached_page(&c);
    attach_page(p, c, pg(1), 0)?;
    assert!(cid == pg(114) && header(p).freelist_pages == 112);
    let q = tt_open(dir, "db2", &image, 4)?;
    let mut q_scope = Scoped::new(q, Pager::close);
    let q = &mut *q_scope;
    begin(q, Transaction::Explicit)?;
    for n in 2u32..6 {
        free_page(
            q,
            Detached {
                page: pg(n),
                use_as: PageUse::FreeTrunk,
            },
        )?;
    }
    for &want in [5u32, 4, 3, 2, 142, 143].iter() {
        let d = allocate_page(q, PageUse::Node(TreeId { raw: 1 }))?;
        let did = detached_page(&d);
        attach_page(q, d, pg(1), 0)?;
        assert!(did == pg(want));
    }
    assert!(header(q).freelist_trunk == 0 && header(q).freelist_pages == 0 && page_count(q) == 143);
    Ok(())
}

#[test]
fn space_a_trunk_over_floor_u_4_2_leaves_is_corrupt_before_any_grant() -> TestResult {
    let tmp = TempDir::with_prefix("w2-trunk")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 32, &[], 130)?;
    let mut bytes = image;
    store_u32_le(&mut bytes, 32, 2u32.swap_bytes());
    store_u32_le(&mut bytes, 36, 120u32.swap_bytes());
    store_u32_le(&mut bytes, 512 + 4, 119u32.swap_bytes());
    for i in 0..119u64 {
        store_u32_le(&mut bytes, 512 + 8 + 4 * i, ((3 + i) as u32).swap_bytes());
    }
    let p = tt_open(dir, "db", &bytes, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    begin(p, Transaction::Explicit)?;
    assert!(
        (match 'try_5: {
            let d = match allocate_page(p, PageUse::FreeTrunk) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            abort_detached(p, d);
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    Ok(())
}

#[test]
fn space_freelist_pages_preserves_encounter_order_across_trunks_and_rejects_cycles_duplicates_and_huge_counts()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-free-dup")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // Large valid multi-trunk chain: 6 trunks of 100 leaves each (606 free pages, 512B page, usable 480).
    let (trunks, per_trunk) = (6u64, 100u64);
    let total = trunks * (1 + per_trunk);
    let big_img = tt_image(512, 32, &[], total)?;
    let mut big = big_img;
    store_u32_be(&mut big, 32, 2);
    store_u32_be(&mut big, 36, total as u32);
    let mut expected = Vec::with_capacity(total as usize);
    let mut cursor = 2u32;
    for ti in 0..trunks {
        let tpg = cursor;
        cursor += 1;
        expected.push(tpg);
        let base = (tpg as u64 - 1) * 512;
        store_u32_be(
            &mut big,
            base,
            if ti + 1 < trunks {
                tpg + 1 + per_trunk as u32
            } else {
                0
            },
        );
        store_u32_be(&mut big, base + 4, per_trunk as u32);
        for li in 0..per_trunk {
            let lpg = cursor;
            cursor += 1;
            expected.push(lpg);
            store_u32_be(&mut big, base + 8 + 4 * li, lpg);
        }
    }
    let pb = tt_open(dir, "big", &big, 8)?;
    let mut pb_scope = Scoped::new(pb, Pager::close);
    let pb = &mut *pb_scope;
    begin(pb, Transaction::Explicit)?;
    let got = freelist_pages(pb)?;
    assert_eq!(got.len() as u64, expected.len() as u64);
    for i in 0..expected.len() as u64 {
        assert_eq!(got[i as usize], expected[i as usize]);
    }
    // Empty freelist returns empty.
    let empty_img = tt_image(512, 32, &[], 4)?;
    let pe = tt_open(dir, "empty", &empty_img, 4)?;
    let mut pe_scope = Scoped::new(pe, Pager::close);
    let pe = &mut *pe_scope;
    begin(pe, Transaction::Explicit)?;
    assert_eq!(freelist_pages(pe)?.len() as u64, 0);
    // Corrupt cases: (name, extra_pages, trunk, count, patches of (off, val)).
    // 0: zero trunk + nonzero count; 1: self-cycle 2->2; 2: 2-trunk cycle 2->3->2;
    // 3: duplicate leaf 3 across trunks 2 and 4; 4: leaf equals trunk 2;
    // 5: inflated header count > page_count - 1; 6: trunk leaf count exceeds remaining.
    let cases: &[(Str, u64, u32, u32, &[(u64, u32)])] = &[
        (Str::lit("zbad"), 4, 0, 1, &[]),
        (Str::lit("cyc1"), 4, 2, 3, &[(512, 2)]),
        (Str::lit("cyc2"), 6, 2, 4, &[(512, 3), (1024, 2)]),
        (
            Str::lit("dupl"),
            6,
            2,
            4,
            &[
                (512, 4),
                (516, 1),
                (520, 3),
                (1536, 0),
                (1540, 1),
                (1544, 3),
            ],
        ),
        (Str::lit("lself"), 4, 2, 2, &[(516, 1), (520, 2)]),
        (Str::lit("huge"), 4, 2, 0x7fff_ffff, &[]),
        (Str::lit("over"), 6, 2, 2, &[(516, 2), (520, 3), (524, 4)]),
    ];
    for c in cases.iter() {
        let img = tt_image(512, 32, &[], c.1)?;
        let mut b = img;
        store_u32_be(&mut b, 32, c.2);
        store_u32_be(&mut b, 36, c.3);
        for &pw in c.4.iter() {
            store_u32_be(&mut b, pw.0, pw.1);
        }
        let p = tt_open(dir, &c.0, &b, 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        begin(p, Transaction::Explicit)?;
        assert!(matches!(freelist_pages(p), Err(Error::Corrupt)));
    }
    Ok(())
}

#[test]
fn space_overflow_chains_take_ceil_len_u_4_pages_end_in_a_zero_link_and_free_exactly_once()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-chain")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 32, &[PAGE_LEAF_TABLE], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let spec = tt_table(2);
    begin(p, Transaction::Explicit)?;
    let data = tt_text(5, 1000);
    let chain = write_chain(p, &spec, &data)?;
    let bytes = chain_bytes(&chain);
    let first_page = chain_first(&chain);
    let mut got = Bytes::new();
    let pulled = tt_pull(p, first_page, 1000, &mut got);
    free_chain(p, chain)?;
    assert!(matches!(pulled, Ok(_)) && bytes == 1000 && page_count(p) == 5);
    assert!(&got == &data);
    assert_eq!(freelist_pages(p)?.len() as u64, 3);
    let bad = write_chain(p, &spec, &data)?;
    let broke = tt_link(p, 5, 9);
    let freed = free_chain(p, bad);
    assert!(matches!(broke, Ok(_)));
    assert!(
        (match freed {
            Ok(_) => false,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    Ok(())
}

#[test]
fn space_trailers_survive_reuse_at_their_physical_addresses_and_new_addresses_get_zero_trailers()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-trailer")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 32, &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let spec = tt_table(2);
    let ix = tt_index(3);
    let mut w = tree_work();
    let mut original = 3u64;
    for round in 0..4u64 {
        begin(p, Transaction::Explicit)?;
        let _ = push_mark(p, LevelName::Named(Str::lit("grow")))?;
        for i in 0..12u64 {
            if round == 0 {
                tt_put(p, &spec, i as i64, 90, &mut w)?;
            }
        }
        let big = tt_row(5, 2200)?;
        change_cell(p, &spec, Change::Replace(Key::Rowid(5), &big), &mut w)?;
        tt_kput(p, &ix, round, round as i64, 91, &mut w)?;
        if round == 1 {
            {
                let level = mark_named(p, "grow")?;
                rollback_to(p, level)
            }?;
        }
        let small = tt_row(5, 90)?;
        change_cell(p, &spec, Change::Replace(Key::Rowid(5), &small), &mut w)?;
        match seal(p)? {
            Some(batch) => publish(
                p,
                batch,
                Settings {
                    sync: SyncPolicy::Default,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            )?,
            None => {}
        }
        if round == 0 {
            original = page_count(p);
        }
    }
    assert!(tt_account(p, &[tt_table(2), tt_index(3)], &[1])?);
    let main = lp_read(&Str::from(format!("{dir}/db")))?;
    let pages = main.len() as u64 / 512;
    assert_eq!(pages, page_count(p));
    for n in 0..pages {
        for j in 480u64..512 {
            let want = if n < 3 { tt_stamp(n + 1, j - 480) } else { 0 };
            assert_eq!(main[(n * 512 + j) as usize], want);
        }
    }
    assert!(original >= 8);
    Ok(())
}

#[test]
fn space_the_extent_skips_the_lock_page_when_it_grows_past_1_gib_at_4096_bytes() -> TestResult {
    let tmp = TempDir::with_prefix("w2-lock")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    uj_sparse(&Str::from(format!("{dir}/db")), 262144)?;
    let p = lp_open(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    begin(p, Transaction::Explicit)?;
    let d = allocate_page(p, PageUse::FreeTrunk)?;
    let did = detached_page(&d);
    let count = page_count(p);
    free_page(p, d)?;
    assert!(did == pg(262146) && count == 262146);
    assert_eq!(freelist_pages(p)?.len() as u64, 1);
    Ok(())
}

#[test]
fn tree_a_full_65536_byte_leaf_spells_its_empty_content_area_as_zero() -> TestResult {
    let tmp = TempDir::with_prefix("w2-wide")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(65536, 0, &[PAGE_LEAF_TABLE], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let spec = tt_table(2);
    let mut w = tree_work();
    begin(p, Transaction::Explicit)?;
    for i in 0..40u64 {
        tt_put(p, &spec, i as i64, 3000, &mut w)?;
    }
    assert!(matches!(tt_node(p, &spec, 2)?.kind, NodeKind::TableBranch));
    for i in 0..40u64 {
        tt_del(p, &spec, i as i64, &mut w)?;
    }
    let t = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
    let v = page_view(p, t)?;
    assert!(v[0] == PAGE_LEAF_TABLE && v[3] == 0 && v[4] == 0 && v[5] == 0 && v[6] == 0);
    assert!(tt_account(p, &[tt_table(2)], &[1])?);
    Ok(())
}

#[test]
fn tree_random_long_sequences_at_512_bytes_and_four_frames_match_a_model_commit_and_reopen()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-random")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 16, &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX], 0)?;
    lp_seed(&Str::from(format!("{dir}/db")), &image)?;
    let spec = tt_table(2);
    let ix = tt_index(3);
    let mut w = tree_work();
    let keys = 300u64;
    let mut model = vec![0; keys as usize];
    let mut rng = Rng { state: 7 };
    for round in 0..3u64 {
        let p = lp_open(&Str::from(format!("{dir}/db")), dir, 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        begin(p, Transaction::Explicit)?;
        for _op in 0..700u64 {
            let r = rng.next();
            let k = r % keys;
            let width = if (r >> 12) % 23 == 0 {
                600 + (r >> 20) % 900
            } else {
                1 + (r >> 16) % 90
            };
            let id = k as i64;
            if model[k as usize] == 0 {
                tt_put(p, &spec, id, width, &mut w)?;
                tt_kput(p, &ix, k, id, 4 + width % 50, &mut w)?;
                model[k as usize] = width;
            } else if (r >> 8) % 3 == 0 {
                let row = tt_row(id, width)?;
                change_cell(p, &spec, Change::Replace(Key::Rowid(id), &row), &mut w)?;
                tt_kdel(p, &ix, k, id, 4 + model[k as usize] % 50, &mut w)?;
                tt_kput(p, &ix, k, id, 4 + width % 50, &mut w)?;
                model[k as usize] = width;
            } else {
                tt_del(p, &spec, id, &mut w)?;
                tt_kdel(p, &ix, k, id, 4 + model[k as usize] % 50, &mut w)?;
                model[k as usize] = 0;
            }
        }
        let mut want: Vec<i64> = Vec::new();
        for k in 0..keys {
            if model[k as usize] != 0 {
                want.push(k as i64);
            }
        }
        let got = tt_scan(p, &spec, Direction::Asc)?;
        let kgot = tt_kscan(p, &ix, Direction::Asc)?;
        assert!(got.len() == want.len() && kgot.len() == want.len());
        for i in 0..want.len() as u64 {
            assert!(got[i as usize] == want[i as usize] && kgot[i as usize] == want[i as usize]);
        }
        assert!(tt_account(p, &[tt_table(2), tt_index(3)], &[1])?);
        if round == 1 {
            abort(p)?;
            for _undo in 0..700u64 {
                let _ = rng.next();
            }
        } else {
            match seal(p)? {
                Some(batch) => publish(
                    p,
                    batch,
                    Settings {
                        sync: SyncPolicy::Default,
                        threshold: 1000,
                        fullfsync: false,
                        exclusive: false,
                        temp_store: 0,
                    },
                )?,
                None => return Err(Error::Corrupt.into()),
            }
        }
        if round == 1 {
            // The aborted round's model changes are undone by replaying the committed state.
            let q = lp_open(&Str::from(format!("{dir}/db")), dir, 4)?;
            let mut q_scope = Scoped::new(q, Pager::close);
            let q = &mut *q_scope;
            let back = tt_scan(q, &spec, Direction::Asc)?;
            for k in 0..keys {
                model[k as usize] = 0;
            }
            for &x in back.iter() {
                let mut c = open_cursor(q, &spec, VisibilityAt::Current, Direction::Asc);
                let mut d = decode_new();
                let Some(pos) = seek(q, &spec, &mut c, Key::Rowid(x), BoundKind::Lower, &mut d)?
                else {
                    return Err(Error::Corrupt.into());
                };
                let data = payload_at(q, &spec, &c, pos)?;
                load_payload(q, VisibilityAt::Current, data, &mut d.bytes)?;
                rec_fill(&d.bytes, 2, &mut d.left)?;
                let text = rec_val(&d.bytes, &d.left, 1)?;
                let n = match text {
                    Val::Text { off: _, len } => len as u64,
                    _ => return Err(Error::Corrupt.into()),
                };
                model[x as u64 as usize] = n;
            }
        }
    }
    Ok(())
}

#[test]
fn tree_codec_varints_round_trip_every_width_including_negative_rowids() -> TestResult {
    let vals: Vec<u64> = vec![
        0,
        1,
        127,
        128,
        16_383,
        16_384,
        2_097_151,
        2_097_152,
        34_359_738_367,
        34_359_738_368,
        4_398_046_511_103,
        562_949_953_421_311,
        72_057_594_037_927_935,
        18_014_398_509_481_983,
        u64::MAX,
    ];
    for &v in vals.iter() {
        let mut out = Bytes::new();
        put_varint(&mut out, v);
        let (enc, enc_n) = encode_varint(v);
        assert_eq!(out.len() as u64, varint_len(v));
        assert!(&enc[..enc_n as usize] == &out);
        let (got, next) = varint(&out, 0)?;
        assert_eq!(got, v);
        assert_eq!(next, out.len() as u64);
    }
    for &neg in [-1i64, i64::MIN].iter() {
        let mut out = Bytes::new();
        put_varint(&mut out, neg as u64);
        let (enc, enc_n) = encode_varint(neg as u64);
        assert_eq!(out.len() as u64, 9);
        assert!(&enc[..enc_n as usize] == &out);
        let (got, _) = varint(&out, 0)?;
        assert_eq!(got as i64, neg);
    }
    Ok(())
}

#[test]
fn tree_codec_a_record_uses_the_smallest_serial_type_and_sqlite_constant_encodings() -> TestResult {
    let text = b"hi".to_vec();
    let blob = b"\x01\x02".to_vec();
    let vals: Vec<OwnedVal> = vec![
        OwnedVal::Int(0),
        OwnedVal::Int(1),
        OwnedVal::Int(-1),
        OwnedVal::Null,
        OwnedVal::Text(text),
        OwnedVal::Blob(blob),
        OwnedVal::Real(1.5),
    ];
    let got = tt_record(&vals, 7, &Vec::new())?;
    let want =
        b"\x08\x08\x09\x01\x00\x11\x10\x07\xff\x68\x69\x01\x02\x3f\xf8\x00\x00\x00\x00\x00\x00"
            .to_vec();
    assert!(bk_same(&got, &want));
    Ok(())
}

#[test]
fn tree_codec_slots_encode_null_and_the_rowid_in_the_caller_s_field_order() -> TestResult {
    let text = b"x".to_vec();
    let vals: Vec<OwnedVal> = vec![OwnedVal::Int(10), OwnedVal::Text(text)];
    let got = tt_record(&vals, -5, &vec![-2, -1, 0])?;
    let want = b"\x04\x01\x00\x01\xfb\x0a".to_vec();
    assert!(bk_same(&got, &want));
    assert!(matches!(
        tt_record(&Vec::new(), 1, &vec![3]),
        Err(Error::Usage)
    ));
    Ok(())
}

#[test]
fn tree_a_virtual_database_materializes_page_1_once_before_its_first_node_write_or_grant()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-virtual")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let p = acquire(&Str::from(format!("{dir}/db")), Access::Exclusive, dir)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    virtual_geometry(p, 512, 0)?;
    assert!(is_virtual(p) && page_count(p) == 1);
    begin(p, Transaction::Explicit)?;
    let mut w = tree_work();
    let vals: Vec<OwnedVal> = vec![
        OwnedVal::Text(b"table".to_vec()),
        OwnedVal::Text(b"t".to_vec()),
        OwnedVal::Text(b"t".to_vec()),
        OwnedVal::Int(2),
        OwnedVal::Text(b"CREATE TABLE t(a INTEGER PRIMARY KEY, b TEXT)".to_vec()),
    ];
    let mut row = Bytes::new();
    put_record(&vals, 1, &[], &mut row)?;
    change_cell(p, &tt_schema(), Change::Add(Key::Rowid(1), &row), &mut w)?;
    let grant = allocate_page(p, PageUse::Root(TreeId { raw: 1 }))?;
    let id = detached_page(&grant);
    let r = tt_leaf_root(p, &grant);
    match r {
        Ok(_) => attach_page(p, grant, pg(1), 0)?,
        Err(e) => {
            abort_detached(p, grant);
            return Err(e.into());
        }
    }
    assert!(id == pg(2) && page_count(p) == 2);
    tt_put(p, &tt_table(2), 7, 30, &mut w)?;
    tt_cookie(p)?;
    match seal(p)? {
        Some(batch) => publish(
            p,
            batch,
            Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            },
        )?,
        None => return Err(Error::Corrupt.into()),
    }
    assert!(!is_virtual(p) && lp_read(&Str::from(format!("{dir}/db")))?.len() == 1024);
    let q = lp_open(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut q_scope = Scoped::new(q, Pager::close);
    let q = &mut *q_scope;
    let got = tt_scan(q, &tt_table(2), Direction::Asc)?;
    assert!(got.len() == 1 && got[0] == 7);
    Ok(())
}

pub fn tt_leaf_root(p: &mut Pager, grant: &Detached) -> Result<(), Error> {
    let mut leaf = vec![0; 8];
    leaf[0] = PAGE_LEAF_TABLE;
    store_u16_le(&mut leaf, 5, 512u16.swap_bytes());
    let permit = permit_new(p, grant)?;
    let w = writable(p, permit)?;
    patch_page(p, w, Patch::Replace(0, &leaf))
}

#[test]
fn tree_local_edits_patch_the_leaf_in_place_keep_its_trailer_and_fall_back_to_balance_when_full()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-local")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 16, &[PAGE_LEAF_TABLE], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let spec = tt_table(2);
    let mut w = tree_work();
    begin(p, Transaction::Explicit)?;
    for id in 1i64..5 {
        tt_put(p, &spec, id, 20, &mut w)?;
    }
    tt_del(p, &spec, 2, &mut w)?;
    let t = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
    let page = page_view(p, t)?.to_vec();
    // A rebuild would have compacted; the local path leaves SQLite's freeblock.
    let head = be16(&page, 1)? as u64;
    assert!(head != 0 && be16(&page, 3)? == 3);
    for j in 496u64..512 {
        assert_eq!(page[j as usize], tt_stamp(2, j - 496));
    }
    let row = tt_row(3, 5)?;
    change_cell(p, &spec, Change::Replace(Key::Rowid(3), &row), &mut w)?;
    assert_eq!(tt_scan(p, &spec, Direction::Asc)?.len() as u64, 3);
    let mut id = 10i64;
    while matches!(tt_node(p, &spec, 2)?.kind, NodeKind::TableLeaf) {
        tt_put(p, &spec, id, 20, &mut w)?;
        id += 1;
    }
    assert!(matches!(tt_node(p, &spec, 2)?.kind, NodeKind::TableBranch));
    assert!(tt_account(p, &[spec.clone()], &[1])?);
    let t2 = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
    let again = page_view(p, t2)?;
    for j in 496u64..512 {
        assert_eq!(again[j as usize], tt_stamp(2, j - 496));
    }
    match seal(p)? {
        Some(batch) => publish(
            p,
            batch,
            Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            },
        )?,
        None => return Err(Error::Corrupt.into()),
    }
    assert_eq!(
        tt_scan(p, &spec, Direction::Asc)?.len() as u64,
        (id - 10 + 3) as u64
    );
    Ok(())
}

#[test]
fn tree_a_failed_cell_operation_is_close_only_once_editing_started_and_recoverable_before()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-poison")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let mut page = ne_table(2, 512, 0, &[(1, 99)])?;
    store_u16_le(&mut page, 1, 399u16.swap_bytes());
    store_u16_le(&mut page, 5, 399u16.swap_bytes());
    store_u16_le(&mut page, 399, 0);
    store_u16_le(&mut page, 401, 12u16.swap_bytes());
    let mut image = tt_image(512, 0, &[PAGE_LEAF_TABLE, PAGE_LEAF_TABLE], 0)?;
    for k in 0..512u64 {
        image[(1024 + k) as usize] = page[k as usize];
    }
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let mut w = tree_work();
    begin(p, Transaction::Explicit)?;
    tt_put(p, &tt_table(2), 1, 600, &mut w)?;
    let spec = tt_table(3);
    let free = header(p).freelist_pages;
    // The unabsorbed block fails at the check, before the old chain or the
    // page moves: the transaction stays live.
    let row = tt_row(1, 10)?;
    assert!(
        (match 'try_6: {
            match change_cell(p, &spec, Change::Replace(Key::Rowid(1), &row), &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(phase_name(p) == "Editing" && header(p).freelist_pages == free);
    // So does a missing key.
    assert!(
        (match 'try_7: {
            match change_cell(p, &tt_table(2), Change::Remove(Key::Rowid(77)), &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert_eq!(&*phase_name(p), "Editing");
    // An abort after an edit started pins the pager even with nothing staged.
    tr_abort(p, None);
    assert_eq!(&*phase_name(p), "Poisoned");
    Ok(())
}

pub fn tt_check_ovf_bounds(p: &mut Pager, first_page: PageId, data: &[u8]) -> Result<(), Error> {
    let mut got_big = Bytes::new();
    let mut w_big = walk_payload(Payload {
        page: pg(2),
        off: 0,
        total: 2_147_483_647,
        local: 0,
        first: Some(first_page),
    })?;
    assert!(matches!(
        pull_payload(p, VisibilityAt::Current, &mut w_big, 476, &mut got_big),
        Err(Error::Corrupt)
    ));
    assert_eq!(got_big.len() as u64, 0);
    let mut got_b = Bytes::new();
    let mut w_p2_over = walk_payload(Payload {
        page: pg(2),
        off: 0,
        total: 4 * 476,
        local: 0,
        first: Some(first_page),
    })?;
    assert!(matches!(
        pull_payload(p, VisibilityAt::Current, &mut w_p2_over, 16, &mut got_b),
        Err(Error::Corrupt)
    ));
    let mut w_p1_over = walk_payload(Payload {
        page: pg(1),
        off: 0,
        total: 5 * 476,
        local: 0,
        first: Some(first_page),
    })?;
    assert!(matches!(
        pull_payload(p, VisibilityAt::Current, &mut w_p1_over, 16, &mut got_b),
        Err(Error::Corrupt)
    ));
    let mut w_self = walk_payload(Payload {
        page: pg(2),
        off: 0,
        total: 476,
        local: 0,
        first: Some(pg(2)),
    })?;
    assert!(matches!(
        pull_payload(p, VisibilityAt::Current, &mut w_self, 16, &mut got_b),
        Err(Error::Corrupt)
    ));
    let mut w_p1_first = walk_payload(Payload {
        page: pg(2),
        off: 0,
        total: 476,
        local: 0,
        first: Some(pg(1)),
    })?;
    assert!(matches!(
        pull_payload(p, VisibilityAt::Current, &mut w_p1_first, 16, &mut got_b),
        Err(Error::Corrupt)
    ));
    let mut got_part = Bytes::new();
    let mut w_part = walk_payload(Payload {
        page: pg(2),
        off: 0,
        total: 1000,
        local: 0,
        first: Some(first_page),
    })?;
    while w_part.remaining > 0 {
        let take = w_part.remaining.min(17u64);
        pull_payload(p, VisibilityAt::Current, &mut w_part, take, &mut got_part)?;
    }
    assert!(&got_part == data);
    Ok(())
}

pub fn tt_check_ovf_cycles(p: &mut Pager, first_page: PageId) -> Result<(), Error> {
    assert!(page_count(p) >= 12);
    let p3 = first_page.raw;
    let p4 = p3 + 1;
    tt_link(p, p3, p4 as u8)?;
    tt_link(p, p4, p3 as u8)?;
    let mut got_cyc = Bytes::new();
    assert!(matches!(
        tt_pull(p, first_page, 4 * 476, &mut got_cyc),
        Err(Error::Corrupt)
    ));
    tt_link(p, p3, 2)?;
    let mut got_leaf = Bytes::new();
    assert!(matches!(
        tt_pull(p, first_page, 3 * 476, &mut got_leaf),
        Err(Error::Corrupt)
    ));
    Ok(())
}

#[test]
fn pull_payload_rejects_oversized_overflow_claims_and_overflow_cycles_including_across_partial_pulls()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // usable = 512 - 32 = 480, cap = 476 bytes per overflow page.
        let image = tt_image(512, 32, &[PAGE_LEAF_TABLE], 0)?;
        let p = tt_open("/", "ovf-bound", &image, 16)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let spec = tt_table(2);
        begin(p, Transaction::Explicit)?;
        let data = tt_text(5, 1000);
        let chain = write_chain(p, &spec, &data)?;
        let first_page = chain_first(&chain);
        let ok1 = 'try_8: {
            assert_eq!(page_count(p), 5);
            match tt_check_ovf_bounds(p, first_page, &data) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            }
            Ok(())
        };
        let pad = tt_text(9, 4000);
        let extra = match write_chain(p, &spec, &pad) {
            Ok(e) => e,
            Err(err) => {
                let _ = free_chain(p, chain);
                return Err(err.into());
            }
        };
        let ok2 = if matches!(ok1, Ok(_)) {
            tt_check_ovf_cycles(p, first_page)
        } else {
            Ok(())
        };
        let fe = free_chain(p, extra);
        let fc = free_chain(p, chain);
        if let Err(err) = ok1 {
            return Err(err.into());
        }
        if let Err(err) = ok2 {
            return Err(err.into());
        }
        if let Err(err) = fe {
            return Err(err.into());
        }
        assert!(matches!(fc, Err(Error::Corrupt)));
        Ok(())
    }
}

pub fn tt_be16_set(img: &mut Vec<u8>, off: u64, v: u64) {
    img[off as usize] = ((v >> 8) & 0xff) as u8;
    img[(off + 1) as usize] = (v & 0xff) as u8;
}

pub fn tt_be32_set(img: &mut Vec<u8>, off: u64, v: u64) {
    img[off as usize] = ((v >> 24) & 0xff) as u8;
    img[(off + 1) as usize] = ((v >> 16) & 0xff) as u8;
    img[(off + 2) as usize] = ((v >> 8) & 0xff) as u8;
    img[(off + 3) as usize] = (v & 0xff) as u8;
}

pub fn tt_corrupt_gap_image() -> Result<Vec<u8>, Error> {
    let mut img = tt_image(
        512,
        0,
        &[PAGE_INTERIOR_TABLE, PAGE_LEAF_TABLE, PAGE_LEAF_TABLE],
        0,
    )?;
    // Page 2: interior root with left child 3 (key 2) and right child 4.
    let p2 = 512u64;
    tt_be16_set(&mut img, p2 + 3, 1);
    tt_be16_set(&mut img, p2 + 5, 507);
    tt_be32_set(&mut img, p2 + 8, 4);
    tt_be16_set(&mut img, p2 + 12, 507);
    tt_be32_set(&mut img, p2 + 507, 3);
    img[(p2 + 511) as usize] = 2;
    // Page 4: non-empty right sibling leaf holding rowid 100.
    let r4 = tt_row(100, 12)?;
    let mut c4 = Bytes::new();
    cell_body(NodeKind::TableLeaf, Some(100), &r4, None, 512, &mut c4)?;
    let p4 = 3u64 * 512;
    let o4 = 512 - c4.len() as u64;
    tt_be16_set(&mut img, p4 + 3, 1);
    tt_be16_set(&mut img, p4 + 5, o4);
    tt_be16_set(&mut img, p4 + 8, o4);
    for k in 0..c4.len() as u64 {
        img[(p4 + o4 + k) as usize] = (&c4)[k as usize];
    }
    // Page 3: non-root leaf with two cells separated by a 1-byte unaccounted gap
    // plus a 4-byte freeblock and frag = 0; deleting rowid 1 is quiet and must
    // fail Corrupt with identical pager phase under fast_paths 1 and 0.
    let r0 = tt_row(1, 2)?;
    let mut c0 = Bytes::new();
    cell_body(NodeKind::TableLeaf, Some(1), &r0, None, 512, &mut c0)?;
    let r1 = tt_row(2, 290)?;
    let mut c1 = Bytes::new();
    cell_body(NodeKind::TableLeaf, Some(2), &r1, None, 512, &mut c1)?;
    let o1 = 512 - c1.len() as u64;
    let fb = o1 - 4;
    let o0 = fb - 1 - c0.len() as u64;
    let p3 = 2u64 * 512;
    tt_be16_set(&mut img, p3 + 1, fb);
    tt_be16_set(&mut img, p3 + 3, 2);
    tt_be16_set(&mut img, p3 + 5, o0);
    img[(p3 + 7) as usize] = 0;
    tt_be16_set(&mut img, p3 + 8, o0);
    tt_be16_set(&mut img, p3 + 10, o1);
    for k in 0..c0.len() as u64 {
        img[(p3 + o0 + k) as usize] = (&c0)[k as usize];
    }
    tt_be16_set(&mut img, p3 + fb, 0);
    tt_be16_set(&mut img, p3 + fb + 2, 4);
    for k in 0..c1.len() as u64 {
        img[(p3 + o1 + k) as usize] = (&c1)[k as usize];
    }
    Ok(img)
}

pub fn tt_phase_tag(p: &Pager) -> u8 {
    match p.phase {
        Phase::Poisoned => 1,
        Phase::Editing => 2,
        _ => 3,
    }
}

#[test]
fn tr_remove_hit_matches_fast_paths_1_0_error_and_poison_phase_on_corrupt_freeblock_and_inflated_frags()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let gap_img = tt_corrupt_gap_image()?;
        let mut phases: [u8; 2] = [0, 0];
        for run in 0u64..2 {
            let p = tt_open("/", &Str::from(format!("rem-gap-{run}")), &gap_img, 16)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            p.fast_paths = run == 0;
            begin(p, Transaction::Explicit)?;
            let mut w = tree_work();
            assert!(matches!(
                tt_del(p, &tt_table(2), 1, &mut w),
                Err(Error::Corrupt)
            ));
            phases[run as usize] = tt_phase_tag(p);
        }
        assert!(phases[0] == 1 && phases[1] == 1);
        // Root leaf with head == 0 and frags == 60 (within MAX_FRAG_BYTES so tr_table_head
        // admits it) while total cell extent < 60, exercising tr_remove_hit's nf guard and
        // fallthrough to begin_layout before editing begins.
        let mut frag_img = tt_image(512, 0, &[PAGE_LEAF_TABLE], 0)?;
        let ra = tt_row(1, 20)?;
        let mut ca = Bytes::new();
        cell_body(NodeKind::TableLeaf, Some(1), &ra, None, 512, &mut ca)?;
        let rb = tt_row(2, 20)?;
        let mut cb = Bytes::new();
        cell_body(NodeKind::TableLeaf, Some(2), &rb, None, 512, &mut cb)?;
        let ob = 512 - cb.len() as u64;
        let oa = ob - ca.len() as u64;
        assert!(512 - oa < 60);
        let base = 512u64;
        tt_be16_set(&mut frag_img, base + 3, 2);
        tt_be16_set(&mut frag_img, base + 5, oa);
        frag_img[(base + 7) as usize] = 60;
        tt_be16_set(&mut frag_img, base + 8, oa);
        tt_be16_set(&mut frag_img, base + 10, ob);
        for k in 0..ca.len() as u64 {
            frag_img[(base + oa + k) as usize] = (&ca)[k as usize];
        }
        for k in 0..cb.len() as u64 {
            frag_img[(base + ob + k) as usize] = (&cb)[k as usize];
        }
        for run in 0u64..2 {
            let p = tt_open("/", &Str::from(format!("rem-frag-{run}")), &frag_img, 16)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            p.fast_paths = run == 0;
            begin(p, Transaction::Explicit)?;
            let mut w = tree_work();
            assert!(matches!(
                tt_del(p, &tt_table(2), 1, &mut w),
                Err(Error::Corrupt)
            ));
            phases[run as usize] = tt_phase_tag(p);
        }
        assert!(phases[0] == 2 && phases[1] == 2);
        Ok(())
    }
}

pub fn ref_serial_int(v: i64) -> u64 {
    if v == 0 {
        8
    } else if v == 1 {
        9
    } else if v >= -128 && v <= 127 {
        1
    } else if v >= -32_768 && v <= 32_767 {
        2
    } else if v >= -8_388_608 && v <= 8_388_607 {
        3
    } else if v >= -2_147_483_648 && v <= 2_147_483_647 {
        4
    } else if v >= -140_737_488_355_328 && v <= 140_737_488_355_327 {
        5
    } else {
        6
    }
}

#[test]
fn serial_int_and_tr_int_width_match_sqlite_integer_serial_boundaries() -> TestResult {
    let mut cases: Vec<i64> = vec![
        i64::MIN,
        i64::MIN + 1,
        i64::MIN + 2,
        -2,
        -1,
        0,
        1,
        2,
        i64::MAX - 2,
        i64::MAX - 1,
        i64::MAX,
    ];
    for k in 0..63u64 {
        let p = (1u64 << k) as i64;
        for &d in [-2i64, -1i64, 0i64, 1i64, 2i64].iter() {
            cases.push(p + d);
            cases.push(-p + d);
        }
    }
    for &v in cases.iter() {
        assert_eq!(serial_int(v), ref_serial_int(v));
    }
    let widths: [u64; 17] = [0, 1, 2, 3, 4, 6, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    for t in 0..17u64 {
        assert_eq!(tr_int_width(t), widths[t as usize]);
    }
    // Values above 6, including u8 truncation edges and low bytes in 1..=6, must return 0.
    for &t in [
        127u64,
        128u64,
        255u64,
        256u64,
        257u64,
        262u64,
        0x1_0000_0001u64,
        u64::MAX,
    ]
    .iter()
    {
        assert_eq!(tr_int_width(t), 0);
    }
    Ok(())
}
