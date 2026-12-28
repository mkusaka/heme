use super::*;

// Leaf acceptance for bulk.blood: the test-only in-memory pack sink and its
// cases, then the streaming builder, ordered runs, spool, sorted builds and VACUUM MAIN.
/// The largest image the test-only pack sink will produce: 512 MiB.
pub const MAX_PACK_IMAGE: u64 = 536_870_912;

pub fn bk_field(s: i64) -> Result<Field, Error> {
    if s == -1 {
        return Ok(Field::NullAlias);
    }
    if s == -2 {
        return Ok(Field::Rowid);
    }
    if s < 0 {
        return Err(Error::Usage);
    }
    if s > 4_294_967_295 {
        return Err(Error::Usage);
    }
    Ok(Field::Column(ColumnId { raw: s as u32 }))
}

pub fn bk_row_index(order: &[u64], rows: &[WriteRow], j: u64) -> Result<u64, Error> {
    if order.is_empty() {
        if j >= rows.len() as u64 {
            return Err(Error::Usage);
        }
        return Ok(j);
    }
    if j >= order.len() as u64 {
        return Err(Error::Usage);
    }
    let ri = order[j as usize];
    if ri >= rows.len() as u64 {
        return Err(Error::Usage);
    }
    Ok(ri)
}

/// Append a whole table or index tree to image, rooted at root, leaving page 1's
/// first 100 bytes and every page's [U, S) bytes untouched. rows are taken in
/// order ([] = all rows); slots: [] = declared values, -1 NULL, -2 rowid, k column k.
/// Non-increasing table rowids are Corrupt; bad geometry or root is Usage.
pub fn pack_tree(
    image: &mut Vec<u8>,
    ps: u64,
    root: u32,
    kind: PayloadKind,
    rows: &Vec<WriteRow>,
    order: &Vec<u64>,
    slots: &Vec<i64>,
) -> Result<(), Error> {
    if !page_size_valid(ps) {
        return Err(Error::Usage);
    }
    if root == 0 {
        return Err(Error::Usage);
    }
    if image.is_empty() || image.len() as u64 % ps != 0 {
        return Err(Error::Usage);
    }
    let pages0 = image.len() as u64 / ps;
    if root as u64 > pages0 {
        return Err(Error::Usage);
    }
    if image.len() as u64 > MAX_PACK_IMAGE {
        return Err(Error::ResourceLimit);
    }
    let reserved = image[20] as u64;
    if reserved >= ps || ps - reserved < MIN_USABLE_SIZE {
        return Err(Error::Usage);
    }
    let g = geometry(ps, image[20])?;
    let usable = g.usable;
    let mut fields: Vec<Field> = Vec::new();
    for &s in slots.iter() {
        fields.push(bk_field(s)?);
    }
    let seq = if !order.is_empty() {
        order.len() as u64
    } else {
        rows.len() as u64
    };
    let mut prev = 0i64;
    let mut has = false;
    let mut scan = 0u64;
    while scan < seq {
        let ri = bk_row_index(order, rows, scan)?;
        if matches!(kind, PayloadKind::Table) {
            let id = rows[ri as usize].id;
            if has && id <= prev {
                return Err(Error::Corrupt);
            }
            prev = id;
            has = true;
        }
        scan += 1;
    }
    let mut b = builder(PageId { raw: root }, kind, g);
    let mut payload = Bytes::new();
    let mut input: Feed<'_> = Feed::Finish;
    let mut j = 0u64;
    if seq > 0 {
        let ri = bk_row_index(order, rows, 0)?;
        put_record(
            &rows[ri as usize].vals,
            rows[ri as usize].id,
            &fields,
            &mut payload,
        )?;
        input = Feed::Cell(rows[ri as usize].id, &payload);
    }
    loop {
        match feed(&mut b, input)? {
            Demand::More => {
                j += 1;
                input = Feed::Finish;
                if j < seq {
                    let ri = bk_row_index(order, rows, j)?;
                    put_record(
                        &rows[ri as usize].vals,
                        rows[ri as usize].id,
                        &fields,
                        &mut payload,
                    )?;
                    input = Feed::Cell(rows[ri as usize].id, &payload);
                }
            }
            Demand::Allocate(_) => {
                if image.len() as u64 > MAX_PACK_IMAGE - ps {
                    return Err(Error::ResourceLimit);
                }
                let zeros = vec![0; ps as usize];
                image.push_bytes(&zeros);
                let next = image.len() as u64 / ps;
                if next > 0xffff_fffe {
                    return Err(Error::ResourceLimit);
                }
                input = Feed::Address(PageId { raw: next as u32 });
            }
            Demand::Emit(id) => {
                let view = pending_page(&b);
                let low = page_header_off(id.raw);
                if view.len() as u64 != usable || low > usable {
                    return Err(Error::Corrupt);
                }
                if id.raw == 0 || id.raw as u64 > image.len() as u64 / ps {
                    return Err(Error::Corrupt);
                }
                let base = (id.raw as u64 - 1) * ps;
                if base > image.len() as u64 || usable > image.len() as u64 - base {
                    return Err(Error::Corrupt);
                }
                let mut k = low;
                while k < usable {
                    image[(base + k) as usize] = view[k as usize];
                    k += 1;
                }
                input = Feed::Written;
            }
            Demand::Done => return Ok(()),
        }
    }
}

pub fn bk_t16(b: &mut Vec<u8>, at: u64, v: u64) {
    b[at as usize] = ((v >> 8) & 0xff) as u8;
    b[(at + 1) as usize] = (v & 0xff) as u8;
}

pub fn bk_t32(b: &mut Vec<u8>, at: u64, v: u32) {
    b[at as usize] = (v >> 24) as u8;
    b[(at + 1) as usize] = ((v >> 16) & 0xff) as u8;
    b[(at + 2) as usize] = ((v >> 8) & 0xff) as u8;
    b[(at + 3) as usize] = (v & 0xff) as u8;
}

/// A valid page-1 header followed by `pages - 1` zero pages.
pub fn bk_header_image(ps: u64, pages: u64) -> Vec<u8> {
    let mut img = vec![0; (pages * ps) as usize];
    for i in 0u64..16 {
        img[i as usize] = DB_MAGIC[i as usize];
    }
    bk_t16(&mut img, 16, if ps == MAX_PAGE_SIZE { 1 } else { ps });
    img[18] = 1;
    img[19] = 1;
    img[20] = 0;
    img[21] = 64;
    img[22] = 32;
    img[23] = 32;
    bk_t32(&mut img, 24, 1);
    bk_t32(&mut img, 28, pages as u32);
    bk_t32(&mut img, 44, 4);
    bk_t32(&mut img, 56, 1);
    bk_t32(&mut img, 92, 1);
    img
}

pub fn bk_read_payload(
    image: &Vec<u8>,
    ps: u64,
    total: u64,
    local: u64,
    page: &[u8],
    start: u64,
) -> Result<Vec<u8>, Error> {
    if start > page.len() as u64 || local > page.len() as u64 - start {
        return Err(Error::Corrupt);
    }
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&page[start as usize..(start + local) as usize]);
    let mut left: u64 = total - local;
    let mut over: u32 = if local < total {
        be32(page, start + local)?
    } else {
        0
    };
    while left > 0 {
        if over == 0 {
            return Err(Error::Corrupt);
        }
        let base: u64 = (over as u64 - 1) * ps;
        if base + ps > image.len() as u64 {
            return Err(Error::Corrupt);
        }
        let opage = &image[base as usize..(base + ps) as usize];
        let take: u64 = if left < ps - 4 { left } else { ps - 4 };
        out.extend_from_slice(&opage[4..(4 + take) as usize]);
        left -= take;
        over = be32(opage, 0)?;
    }
    Ok(out)
}

pub fn bk_walk_records(
    image: &Vec<u8>,
    ps: u64,
    pgno: u32,
    depth: u64,
    out: &mut Vec<Vec<u8>>,
) -> Result<(), Error> {
    if depth > MAX_BTREE_DEPTH {
        return Err(Error::Corrupt);
    }
    let base: u64 = (pgno as u64 - 1) * ps;
    if base + ps > image.len() as u64 {
        return Err(Error::Corrupt);
    }
    let page = &image[base as usize..(base + ps) as usize];
    let hdr: u64 = if pgno == 1 { DB_HEADER_LEN } else { 0 };
    let ty: u8 = page_type(page, hdr)?;
    let n: u64 = page_ncells(page, hdr)?;
    if ty == PAGE_LEAF_TABLE {
        for i in 0..n {
            let c = table_leaf_cell(page, page_cell_off(page, hdr, i)?, ps)?;
            out.push(bk_read_payload(
                image,
                ps,
                c.total,
                c.local,
                page,
                c.payload_off,
            )?);
        }
        return Ok(());
    }
    if ty == PAGE_LEAF_INDEX {
        for i in 0..n {
            let c = index_leaf_cell(page, page_cell_off(page, hdr, i)?, ps)?;
            out.push(bk_read_payload(
                image,
                ps,
                c.total,
                c.local,
                page,
                c.payload_off,
            )?);
        }
        return Ok(());
    }
    if ty == PAGE_INTERIOR_TABLE {
        for i in 0..n {
            let child: u32 = interior_table_child(page, page_cell_off(page, hdr, i)?)?;
            bk_walk_records(image, ps, child, depth + 1, out)?;
        }
        bk_walk_records(image, ps, page_right_child(page, hdr)?, depth + 1, out)?;
        return Ok(());
    }
    if ty == PAGE_INTERIOR_INDEX {
        for i in 0..n {
            let at: u64 = page_cell_off(page, hdr, i)?;
            bk_walk_records(image, ps, be32(page, at)?, depth + 1, out)?;
            let (total, start) = varint(page, at + 4)?;
            let local = local_payload_size(PayloadKind::Index, total, ps);
            out.push(bk_read_payload(image, ps, total, local, page, start)?);
        }
        bk_walk_records(image, ps, page_right_child(page, hdr)?, depth + 1, out)?;
        return Ok(());
    }
    Err(Error::Corrupt)
}

pub fn bk_walk_ids(
    image: &Vec<u8>,
    ps: u64,
    pgno: u32,
    depth: u64,
    out: &mut Vec<i64>,
) -> Result<(), Error> {
    if depth > MAX_BTREE_DEPTH {
        return Err(Error::Corrupt);
    }
    let base: u64 = (pgno as u64 - 1) * ps;
    if base + ps > image.len() as u64 {
        return Err(Error::Corrupt);
    }
    let page = &image[base as usize..(base + ps) as usize];
    let hdr: u64 = if pgno == 1 { DB_HEADER_LEN } else { 0 };
    let ty: u8 = page_type(page, hdr)?;
    let n: u64 = page_ncells(page, hdr)?;
    if ty == PAGE_LEAF_TABLE {
        for i in 0..n {
            let c = table_leaf_cell(page, page_cell_off(page, hdr, i)?, ps)?;
            out.push(c.rowid);
        }
        return Ok(());
    }
    if ty != PAGE_INTERIOR_TABLE {
        return Err(Error::Corrupt);
    }
    for i in 0..n {
        let child: u32 = interior_table_child(page, page_cell_off(page, hdr, i)?)?;
        bk_walk_ids(image, ps, child, depth + 1, out)?;
    }
    bk_walk_ids(image, ps, page_right_child(page, hdr)?, depth + 1, out)
}

pub fn bk_rec_int(payload: &[u8], i: u64) -> Result<i64, Error> {
    let mut rec = Rec {
        types: Vec::new(),
        offs: Vec::new(),
        body: 0,
    };
    rec_fill(payload, i + 1, &mut rec)?;
    match rec_val(payload, &rec, i)? {
        Val::Int(n) => Ok(n),
        _ => Ok(-1),
    }
}

pub fn bk_rec_text(payload: &[u8], i: u64) -> Result<Str, Error> {
    let mut rec = Rec {
        types: Vec::new(),
        offs: Vec::new(),
        body: 0,
    };
    rec_fill(payload, i + 1, &mut rec)?;
    let v = rec_val(payload, &rec, i)?;
    let buf = Buf {
        row: payload,
        lits: b"",
        agg: b"",
    };
    Ok(bytes_to_str(val_bytes(v, buf)).unwrap_or_default())
}

pub fn bk_same(a: &Vec<u8>, b: &Vec<u8>) -> bool {
    a == b
}

pub fn bk_record(vals: &Vec<OwnedVal>, id: i64, slots: &Vec<i64>) -> Result<Vec<u8>, Error> {
    tt_record(vals, id, slots)
}

/// Drive the builder protocol into an image: Allocate gets the next page past
/// the image, Emit copies the pending usable bytes (page 1 keeps its header).
pub fn bk_drive(
    image: &mut Bytes,
    ps: u64,
    root: u32,
    kind: PayloadKind,
    ids: &[i64],
    payloads: &[Bytes],
) -> Result<u64, Error> {
    let g = geometry(ps, image[20])?;
    let mut b = builder(pg(root), kind, g);
    let mut i = 0u64;
    let mut input = if ids.is_empty() {
        Feed::Finish
    } else {
        Feed::Cell(ids[0], &payloads[0])
    };
    let mut emitted = 0u64;
    loop {
        match feed(&mut b, input)? {
            Demand::More => {
                i += 1;
                input = if i < ids.len() as u64 {
                    Feed::Cell(ids[i as usize], &payloads[i as usize])
                } else {
                    Feed::Finish
                };
            }
            Demand::Allocate(_) => {
                let next = image.len() as u64 / ps + 1;
                image.resize((image.len() as u64 + ps) as usize, 0);
                input = Feed::Address(pg(next as u32));
            }
            Demand::Emit(id) => {
                let low = page_header_off(id.raw);
                let view = pending_page(&b);
                if view.len() as u64 != g.usable
                    || id.raw == 0
                    || id.raw as u64 * ps > image.len() as u64
                {
                    return Err(Error::Corrupt);
                }
                copy_bytes(
                    image,
                    (id.raw as u64 - 1) * ps + low,
                    view,
                    low,
                    g.usable - low,
                );
                emitted += 1;
                input = Feed::Written;
            }
            Demand::Done => return Ok(emitted),
        }
    }
}

/// Seal an image's page count and open it as a pager.
pub fn bk_open(dir: &str, name: &str, image: &mut Bytes, ps: u64) -> Result<Pager, Error> {
    let pages = ((image.len() as u64 / ps) as u32).swap_bytes();
    store_u32_le(image, 28, pages);
    lp_seed(&Str::from(format!("{dir}/{name}")), image)?;
    lp_open(&Str::from(format!("{dir}/{name}")), dir, 4)
}

pub fn bk_catalog(p: &mut Pager, roots: &[u32]) -> Result<Catalog, Error> {
    let mut cat = read_catalog(p, VisibilityAt::Current)?;
    for &r in roots.iter() {
        let mut ix = tt_index(r);
        ix.id = TreeId {
            raw: cat.trees.len() as u64 as u32,
        };
        cat.trees.push(ix);
    }
    Ok(cat)
}

pub fn bk_text(id: u64) -> Vec<u8> {
    let mut t = b"v".to_vec();
    for &d in [1000u64, 100, 10, 1].iter() {
        t.push((48 + (id / d) % 10) as u8);
    }
    t
}

/// A real schema (t with alias a and text b, index ix on b), n rows, then every
/// row not divisible by 3 deleted in a second commit: a freelist and stamped trailers.
pub fn bk_vacuum_seed(dir: &str, name: &str, n: u64, wal: bool) -> Result<u64, Error> {
    let image = tt_image(512, 32, &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX], 0)?;
    lp_seed(&Str::from(format!("{dir}/{name}")), &image)?;
    let mut cfg = Settings {
        sync: SyncPolicy::Default,
        threshold: 1000,
        fullfsync: false,
        exclusive: false,
        temp_store: 0,
    };
    let mut w = tree_work();
    let mut row = Bytes::new();
    let mut key = Bytes::new();
    {
        let p = lp_open(&Str::from(format!("{dir}/{name}")), dir, 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        begin(p, Transaction::Explicit)?;
        let t: Vec<OwnedVal> = vec![
            OwnedVal::Text(b"table".to_vec()),
            OwnedVal::Text(b"t".to_vec()),
            OwnedVal::Text(b"t".to_vec()),
            OwnedVal::Int(2),
            OwnedVal::Text(b"CREATE TABLE t(a INTEGER PRIMARY KEY, b TEXT)".to_vec()),
        ];
        put_record(&t, 1, &[], &mut row)?;
        change_cell(p, &tt_schema(), Change::Add(Key::Rowid(1), &row), &mut w)?;
        let ix: Vec<OwnedVal> = vec![
            OwnedVal::Text(b"index".to_vec()),
            OwnedVal::Text(b"ix".to_vec()),
            OwnedVal::Text(b"t".to_vec()),
            OwnedVal::Int(3),
            OwnedVal::Text(b"CREATE INDEX ix ON t(b)".to_vec()),
        ];
        put_record(&ix, 2, &[], &mut row)?;
        change_cell(p, &tt_schema(), Change::Add(Key::Rowid(2), &row), &mut w)?;
        tt_cookie(p)?;
        for i in 1..n + 1 {
            let vals: Vec<OwnedVal> = vec![OwnedVal::Null, OwnedVal::Text(bk_text(i))];
            put_record(&vals, i as i64, &[], &mut row)?;
            change_cell(
                p,
                &tt_table(2),
                Change::Add(Key::Rowid(i as i64), &row),
                &mut w,
            )?;
            let kv: Vec<OwnedVal> = vec![OwnedVal::Text(bk_text(i)), OwnedVal::Int(i as i64)];
            put_record(&kv, i as i64, &[], &mut key)?;
            change_cell(
                p,
                &tt_index(3),
                Change::Add(Key::Record(&key, 2), &key),
                &mut w,
            )?;
        }
        match seal(p)? {
            Some(batch) => publish(p, batch, cfg)?,
            None => return Err(Error::Corrupt),
        }
    }
    // Stamp every committed page's [480..512) physical trailer in main before opening DELETE/WAL deletions
    // so P06 verifies compact_main preserves real pre-existing destination trailers across every reused page.
    let mut seeded = lp_read(&Str::from(format!("{dir}/{name}")))?;
    let pages = seeded.len() as u64 / 512;
    for pg_i in 0..pages {
        for j in 480u64..512 {
            seeded[(pg_i * 512 + j) as usize] = tt_stamp(pg_i + 1, j - 480);
        }
    }
    lp_seed(&Str::from(format!("{dir}/{name}")), &seeded)?;
    let p = lp_open(&Str::from(format!("{dir}/{name}")), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    if wal {
        change_mode(p, MainMode::Wal, &mut cfg)?;
    }
    begin(p, Transaction::Explicit)?;
    for i in 1..n + 1 {
        if i % 3 == 0 {
            continue;
        }
        change_cell(
            p,
            &tt_table(2),
            Change::Remove(Key::Rowid(i as i64)),
            &mut w,
        )?;
        let kv: Vec<OwnedVal> = vec![OwnedVal::Text(bk_text(i)), OwnedVal::Int(i as i64)];
        put_record(&kv, i as i64, &[], &mut key)?;
        change_cell(
            p,
            &tt_index(3),
            Change::Remove(Key::Record(&key, 2)),
            &mut w,
        )?;
    }
    match seal(p)? {
        Some(batch) => publish(p, batch, cfg)?,
        None => return Err(Error::Corrupt),
    }
    Ok(page_count(p))
}

#[test]
fn bulk_pack_non_increasing_table_rowids_are_corrupt_and_bad_geometry_is_usage() -> TestResult {
    let ps: u64 = 512;
    let mut img = bk_header_image(ps, 1);
    let rows: Vec<WriteRow> = vec![
        WriteRow {
            id: 5,
            vals: vec![OwnedVal::Int(1)],
        },
        WriteRow {
            id: 5,
            vals: vec![OwnedVal::Int(2)],
        },
    ];
    assert!(
        (match 'try_1: {
            match pack_tree(
                &mut img,
                ps,
                1,
                PayloadKind::Table,
                &rows,
                &Vec::new(),
                &Vec::new(),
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
    let none: Vec<WriteRow> = Vec::new();
    assert!(
        (match 'try_2: {
            match pack_tree(
                &mut img,
                1000,
                1,
                PayloadKind::Table,
                &none,
                &Vec::new(),
                &Vec::new(),
            ) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Usage),
        })
    );
    let none2: Vec<WriteRow> = Vec::new();
    assert!(
        (match 'try_3: {
            match pack_tree(
                &mut img,
                ps,
                0,
                PayloadKind::Table,
                &none2,
                &Vec::new(),
                &Vec::new(),
            ) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Usage),
        })
    );
    let none3: Vec<WriteRow> = Vec::new();
    assert!(
        (match 'try_4: {
            match pack_tree(
                &mut img,
                ps,
                9,
                PayloadKind::Table,
                &none3,
                &Vec::new(),
                &Vec::new(),
            ) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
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
fn bulk_pack_keeps_page_1_s_prefix_and_every_page_s_reserved_trailer() -> TestResult {
    let ps: u64 = 512;
    let mut img = bk_header_image(ps, 1);
    img[20] = 32;
    for j in 480u64..512 {
        img[j as usize] = 0x5a;
    }
    let mut prefix: Vec<u8> = Vec::new();
    for i in 0..100u64 {
        prefix.push(img[i as usize]);
    }
    let mut rows: Vec<WriteRow> = Vec::new();
    for i in 0u64..400 {
        rows.push(WriteRow {
            id: i as i64 + 1,
            vals: vec![OwnedVal::Blob(vec![7; (30 + i % 200) as usize])],
        });
    }
    pack_tree(
        &mut img,
        ps,
        1,
        PayloadKind::Table,
        &rows,
        &Vec::new(),
        &Vec::new(),
    )?;
    for i in 0..100u64 {
        assert_eq!(img[i as usize], prefix[i as usize]);
    }
    for j in 480u64..512 {
        assert_eq!(img[j as usize], 0x5a);
    }
    let mut ids: Vec<i64> = Vec::new();
    bk_walk_ids(&img, ps, 1, 0, &mut ids)?;
    assert_eq!(ids.len() as u64, 400);
    Ok(())
}

#[test]
fn bulk_builder_streams_a_table_tree_through_allocate_and_emit_into_a_fixed_root_that_proves()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-build")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let mut image = tt_image(512, 16, &[PAGE_LEAF_TABLE], 0)?;
    let mut ids: Vec<i64> = Vec::new();
    let mut rows: Vec<Bytes> = Vec::new();
    for i in 0..900u64 {
        ids.push(i as i64 * 3 - 1000);
        rows.push(tt_row(
            i as i64 * 3 - 1000,
            if i % 50 == 0 { 1500 } else { 10 + i % 60 },
        )?);
    }
    let emitted = bk_drive(&mut image, 512, 2, PayloadKind::Table, &ids, &rows)?;
    assert_eq!(emitted, image.len() as u64 / 512 - 1);
    let p = bk_open(dir, "db", &mut image, 512)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let got = tt_scan(p, &tt_table(2), Direction::Asc)?;
    assert_eq!(got.len() as u64, 900);
    for i in 0..900u64 {
        assert_eq!(got[i as usize], ids[i as usize]);
    }
    assert!(tt_account(p, &[tt_table(2)], &[1])?);
    assert!(matches!(
        tt_node(p, &tt_table(2), 2)?.kind,
        NodeKind::TableBranch
    ));
    let mut unordered = builder(pg(2), PayloadKind::Table, geometry(512, 0)?);
    let first = tt_row(5, 4)?;
    assert!(matches!(
        feed(&mut unordered, Feed::Cell(5, &first))?,
        Demand::More
    ));
    assert!(
        (match 'try_5: {
            let _ = match feed(&mut unordered, Feed::Cell(5, &first)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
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
fn bulk_builder_promotes_real_index_keys_and_forms_the_fixed_root_last_even_at_page_1() -> TestResult
{
    let tmp = TempDir::with_prefix("w2-ibuild")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let mut image = tt_image(512, 0, &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX], 0)?;
    let mut ids: Vec<i64> = Vec::new();
    let mut keys: Vec<Bytes> = Vec::new();
    for k in 0..700u64 {
        ids.push(k as i64);
        keys.push(tt_key(
            k,
            k as i64,
            if k % 97 == 0 { 300 } else { 20 + k % 40 },
        )?);
    }
    let _ = bk_drive(&mut image, 512, 3, PayloadKind::Index, &ids, &keys)?;
    let p = bk_open(dir, "db", &mut image, 512)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let got = tt_kscan(p, &tt_index(3), Direction::Asc)?;
    assert_eq!(got.len() as u64, 700);
    for k in 0..700u64 {
        assert_eq!(got[k as usize], k as i64);
    }
    assert!(tt_account(p, &[tt_table(2), tt_index(3)], &[1])?);
    let root = tt_node(p, &tt_index(3), 3)?;
    assert!(matches!(root.kind, NodeKind::IndexBranch) && root.count >= 1);
    Ok(())
}

#[test]
fn bulk_sorter_orders_by_tree_semantic_key_and_sequence_removal_first_for_secondary_changes()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-sort")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(
        512,
        0,
        &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX, PAGE_LEAF_INDEX],
        0,
    )?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let cat = bk_catalog(p, &[3, 4])?;
    let mut r = sort_new(StreamKind::BuildKeys);
    let n = 20000u64;
    for i in 0..n {
        let k = tt_scramble(i, n);
        let tree = TreeId {
            raw: if k % 2 == 0 { 1 } else { 2 },
        };
        let key = tt_key(k % 9973, k as i64, 40)?;
        sort_add(&mut p.work, &mut r, &cat, tree, ChangeKind::Add, i, &key)?;
    }
    sort_seal(&mut p.work, &mut r, &cat)?;
    let mut key = Bytes::new();
    let mut count = 0u64;
    let mut last_tree = 0u32;
    let mut prev = Bytes::new();
    let mut d = decode_new();
    while let Some(item) = sort_next(&mut p.work, &mut r, &mut key)? {
        assert!(item.tree.raw >= last_tree && item.len == key.len() as u64);
        if item.tree.raw == last_tree && !prev.is_empty() {
            assert!(!matches!(
                compare_split(&tt_index(3), &prev, &key, 2, &mut d.left, &mut d.right)?,
                Ordering::Greater
            ));
        }
        last_tree = item.tree.raw;
        prev.clear();
        prev.extend_from_slice(&key);
        count += 1;
    }
    assert_eq!(count, n);
    let mut s = sort_new(StreamKind::SecondaryChanges);
    let same = tt_key(7, 7, 12)?;
    sort_add(
        &mut p.work,
        &mut s,
        &cat,
        TreeId { raw: 1 },
        ChangeKind::Add,
        1,
        &same,
    )?;
    sort_add(
        &mut p.work,
        &mut s,
        &cat,
        TreeId { raw: 1 },
        ChangeKind::Remove,
        2,
        &same,
    )?;
    let mut ties = sort_new(StreamKind::BuildKeys);
    sort_add(
        &mut p.work,
        &mut ties,
        &cat,
        TreeId { raw: 1 },
        ChangeKind::Add,
        5,
        &same,
    )?;
    sort_add(
        &mut p.work,
        &mut ties,
        &cat,
        TreeId { raw: 1 },
        ChangeKind::Add,
        3,
        &same,
    )?;
    sort_seal(&mut p.work, &mut s, &cat)?;
    sort_seal(&mut p.work, &mut ties, &cat)?;
    let Some(a) = sort_next(&mut p.work, &mut s, &mut key)? else {
        return Err(Error::Corrupt.into());
    };
    let Some(b) = sort_next(&mut p.work, &mut s, &mut key)? else {
        return Err(Error::Corrupt.into());
    };
    assert!(
        matches!(a.kind, ChangeKind::Remove)
            && matches!(b.kind, ChangeKind::Add)
            && matches!(sort_next(&mut p.work, &mut s, &mut key)?, None)
    );
    let Some(x) = sort_next(&mut p.work, &mut ties, &mut key)? else {
        return Err(Error::Corrupt.into());
    };
    assert_eq!(x.sequence, 3);
    Ok(())
}

#[test]
fn bulk_spool_returns_every_row_once_in_arrival_order_across_the_spill_boundary() -> TestResult {
    let tmp = TempDir::with_prefix("w2-spool")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 0, &[PAGE_LEAF_TABLE], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let mut s = spool_new();
    for i in 0..3000u64 {
        let row = tt_text(i, (i * 37) % 2001);
        spool_row(&mut p.work, &mut s, &row)?;
    }
    let mut got = Bytes::new();
    for i in 0..3000u64 {
        assert!(spool_next(&mut p.work, &mut s, &mut got)?);
        let want = tt_text(i, (i * 37) % 2001);
        assert!(&got == &want);
    }
    assert!(!spool_next(&mut p.work, &mut s, &mut got)?);
    Ok(())
}

#[test]
fn bulk_build_sorted_fills_an_empty_index_root_in_order_and_refuses_a_repeated_unique_prefix()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-bsort")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 0, &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let cat = bk_catalog(p, &[3])?;
    let mut spec = tt_index(3);
    spec.id = TreeId { raw: 1 };
    let mut r = sort_new(StreamKind::BuildKeys);
    for i in 0..2000u64 {
        let k = tt_scramble(i, 2000);
        let key = tt_key(k, k as i64, 25)?;
        sort_add(&mut p.work, &mut r, &cat, spec.id, ChangeKind::Add, i, &key)?;
    }
    sort_seal(&mut p.work, &mut r, &cat)?;
    let mut w = tree_work();
    begin(p, Transaction::Explicit)?;
    build_sorted(p, &spec, &mut r, &mut w)?;
    let got = tt_kscan(p, &spec, Direction::Asc)?;
    assert_eq!(got.len() as u64, 2000);
    for k in 0..2000u64 {
        assert_eq!(got[k as usize], k as i64);
    }
    assert!(tt_account(p, &[tt_table(2), spec], &[1])?);
    abort(p)?;
    let mut unique = tt_index(3);
    unique.id = TreeId { raw: 1 };
    unique.unique = UniquePrefix::Terms(1);
    let mut u = sort_new(StreamKind::BuildKeys);
    let a = tt_key(4, 1, 25)?;
    let b = tt_key(4, 2, 25)?;
    sort_add(&mut p.work, &mut u, &cat, unique.id, ChangeKind::Add, 0, &a)?;
    sort_add(&mut p.work, &mut u, &cat, unique.id, ChangeKind::Add, 1, &b)?;
    sort_seal(&mut p.work, &mut u, &cat)?;
    begin(p, Transaction::Explicit)?;
    assert!(
        (match 'try_6: {
            match build_sorted(p, &unique, &mut u, &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Constraint),
        })
    );
    Ok(())
}

#[test]
fn bulk_p06_compact_main_empties_the_freelist_relocates_roots_and_keeps_every_reused_trailer_in_both_modes()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-vacuum")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    for &wal in [false, true].iter() {
        let name = if wal { "wal" } else { "del" };
        let old = bk_vacuum_seed(dir, name, 600, wal)?;
        let p = lp_open(&Str::from(format!("{dir}/{name}")), dir, 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let cookie = header(p).schema_cookie;
        assert!(header(p).freelist_pages != 0);
        let cat = read_catalog(p, VisibilityAt::Committed)?;
        let mut w = tree_work();
        let mut sw = statement_work();
        compact_main(
            p,
            &cat,
            Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            },
            &mut sw,
            &mut w,
        )?;
        assert!(
            !in_transaction(p) && header(p).freelist_pages == 0 && header(p).freelist_trunk == 0
        );
        assert!(header(p).schema_cookie == cookie + 1 && page_count(p) < old);
        let now = read_catalog(p, VisibilityAt::Current)?;
        let ids = tt_scan(p, &now.trees[1], Direction::Asc)?;
        let keyed = tt_kscan(p, &now.trees[2], Direction::Asc)?;
        assert!(ids.len() == 200 && keyed.len() == 200);
        for i in 0..200u64 {
            assert!(
                ids[i as usize] == (3 * (i + 1)) as i64 && keyed[i as usize] == ids[i as usize]
            );
        }
        assert!(tt_account(
            p,
            &[tt_schema(), now.trees[1].clone(), now.trees[2].clone()],
            &[]
        )?);
        let main = lp_read(&Str::from(format!("{dir}/{name}")))?;
        assert_eq!(main.len() as u64, page_count(p) * 512);
        for n in 0..page_count(p) {
            for j in 480u64..512 {
                assert_eq!(main[(n * 512 + j) as usize], tt_stamp(n + 1, j - 480));
            }
        }
        if wal {
            assert_eq!(wal_pages(p), 0);
        } else {
            assert!(!lp_exists(&Str::from(format!("{dir}/{name}-journal")))?);
        }
    }
    Ok(())
}

#[test]
fn bulk_pack_a_small_table_tree_is_a_table_leaf_with_every_row_in_rowid_order() -> TestResult {
    let ps: u64 = 512;
    let mut img = bk_header_image(ps, 1);
    let a = b"alpha".to_vec();
    let b = b"beta".to_vec();
    let c = b"gamma".to_vec();
    let rows: Vec<WriteRow> = vec![
        WriteRow {
            id: 1,
            vals: vec![OwnedVal::Text(a)],
        },
        WriteRow {
            id: 2,
            vals: vec![OwnedVal::Null],
        },
        WriteRow {
            id: 3,
            vals: vec![OwnedVal::Text(b)],
        },
        WriteRow {
            id: 9,
            vals: vec![OwnedVal::Text(c)],
        },
    ];
    pack_tree(
        &mut img,
        ps,
        1,
        PayloadKind::Table,
        &rows,
        &Vec::new(),
        &Vec::new(),
    )?;
    let page = &(&img)[..ps as usize];
    assert_eq!(page_type(page, DB_HEADER_LEN)?, PAGE_LEAF_TABLE);
    assert_eq!(page_ncells(page, DB_HEADER_LEN)?, 4);
    let c0 = table_leaf_cell(page, page_cell_off(page, DB_HEADER_LEN, 0)?, ps)?;
    assert_eq!(c0.rowid, 1);
    assert_eq!(c0.local, c0.total);
    let p0 = &page[c0.payload_off as usize..(c0.payload_off + c0.total) as usize];
    assert_eq!(&*bk_rec_text(p0, 0)?, "alpha");
    let c3 = table_leaf_cell(page, page_cell_off(page, DB_HEADER_LEN, 3)?, ps)?;
    assert_eq!(c3.rowid, 9);
    let p3 = &page[c3.payload_off as usize..(c3.payload_off + c3.total) as usize];
    assert_eq!(&*bk_rec_text(p3, 0)?, "gamma");
    Ok(())
}

#[test]
fn bulk_pack_an_index_tree_keeps_dividers_in_interior_pages_and_every_record_once() -> TestResult {
    let ps: u64 = 512;
    let mut img = bk_header_image(ps, 1);
    let mut rows: Vec<WriteRow> = Vec::new();
    for i in 0u64..300 {
        let mut k: Vec<u8> = Vec::new();
        k.push((i >> 8) as u8);
        k.push((i & 0xff) as u8);
        rows.push(WriteRow {
            id: i as i64,
            vals: vec![OwnedVal::Blob(k)],
        });
    }
    let slots: Vec<i64> = vec![0, -2];
    let mut expected: Vec<Vec<u8>> = Vec::new();
    for i in 0..rows.len() as u64 {
        expected.push(bk_record(
            &rows[i as usize].vals,
            rows[i as usize].id,
            &slots,
        )?);
    }
    pack_tree(
        &mut img,
        ps,
        1,
        PayloadKind::Index,
        &rows,
        &Vec::new(),
        &slots,
    )?;
    let page = &(&img)[..ps as usize];
    assert_eq!(page_type(page, DB_HEADER_LEN)?, PAGE_INTERIOR_INDEX);
    let mut got: Vec<Vec<u8>> = Vec::new();
    bk_walk_records(&img, ps, 1, 0, &mut got)?;
    assert_eq!(got.len() as u64, 300);
    for i in 0u64..300 {
        assert!(bk_same(&got[i as usize], &expected[i as usize]));
    }
    Ok(())
}

#[test]
fn bulk_pack_an_overflow_payload_is_split_into_a_chain_and_reads_back_byte_exact() -> TestResult {
    let ps: u64 = 512;
    let mut img = bk_header_image(ps, 1);
    let blob = vec![0xab; 2000];
    let row = WriteRow {
        id: 4,
        vals: vec![OwnedVal::Blob(blob)],
    };
    let expected = bk_record(&row.vals, 4, &Vec::new())?;
    let rows: Vec<WriteRow> = vec![row];
    pack_tree(
        &mut img,
        ps,
        1,
        PayloadKind::Table,
        &rows,
        &Vec::new(),
        &Vec::new(),
    )?;
    let page = &(&img)[..ps as usize];
    let c = table_leaf_cell(page, page_cell_off(page, DB_HEADER_LEN, 0)?, ps)?;
    assert!(c.local < c.total);
    assert!(img.len() as u64 > 2 * ps);
    let mut got: Vec<Vec<u8>> = Vec::new();
    bk_walk_records(&img, ps, 1, 0, &mut got)?;
    assert_eq!(got.len() as u64, 1);
    assert!(bk_same(&got[0], &expected));
    Ok(())
}

#[test]
fn bulk_pack_negative_and_large_rowids_survive_table_interior_keys() -> TestResult {
    let ps: u64 = 512;
    let mut img = bk_header_image(ps, 1);
    let mut rows: Vec<WriteRow> = Vec::new();
    for i in 0u64..200 {
        let id: i64 = i as i64 - 100;
        rows.push(WriteRow {
            id,
            vals: vec![OwnedVal::Int(i as i64)],
        });
    }
    pack_tree(
        &mut img,
        ps,
        1,
        PayloadKind::Table,
        &rows,
        &Vec::new(),
        &Vec::new(),
    )?;
    let page = &(&img)[..ps as usize];
    assert_eq!(page_type(page, DB_HEADER_LEN)?, PAGE_INTERIOR_TABLE);
    let mut ids: Vec<i64> = Vec::new();
    bk_walk_ids(&img, ps, 1, 0, &mut ids)?;
    assert_eq!(ids.len() as u64, 200);
    for i in 0u64..200 {
        assert_eq!(ids[i as usize], i as i64 - 100);
    }
    Ok(())
}

#[test]
fn bulk_pack_a_table_root_leaf_too_large_for_page_1_grows_a_one_cell_interior_root() -> TestResult {
    let ps: u64 = 512;
    let mut img = bk_header_image(ps, 1);
    let mut rows: Vec<WriteRow> = Vec::new();
    for i in 0u64..75 {
        rows.push(WriteRow {
            id: i as i64 + 1,
            vals: vec![OwnedVal::Int(1)],
        });
    }
    pack_tree(
        &mut img,
        ps,
        1,
        PayloadKind::Table,
        &rows,
        &Vec::new(),
        &Vec::new(),
    )?;
    let page = &(&img)[..ps as usize];
    assert_eq!(page_type(page, DB_HEADER_LEN)?, PAGE_INTERIOR_TABLE);
    assert_eq!(page_ncells(page, DB_HEADER_LEN)?, 1);
    let mut ids: Vec<i64> = Vec::new();
    bk_walk_ids(&img, ps, 1, 0, &mut ids)?;
    assert_eq!(ids.len() as u64, 75);
    for i in 0u64..75 {
        assert_eq!(ids[i as usize], i as i64 + 1);
    }
    Ok(())
}

#[test]
fn bulk_pack_an_index_root_leaf_too_large_for_page_1_also_grows_an_interior_root() -> TestResult {
    let ps: u64 = 512;
    let mut img = bk_header_image(ps, 1);
    let mut rows: Vec<WriteRow> = Vec::new();
    for i in 0u64..65 {
        let mut k: Vec<u8> = Vec::new();
        k.push((i >> 8) as u8);
        k.push((i & 0xff) as u8);
        rows.push(WriteRow {
            id: i as i64,
            vals: vec![OwnedVal::Blob(k)],
        });
    }
    let slots: Vec<i64> = vec![0, -2];
    let mut expected: Vec<Vec<u8>> = Vec::new();
    for i in 0..rows.len() as u64 {
        expected.push(bk_record(
            &rows[i as usize].vals,
            rows[i as usize].id,
            &slots,
        )?);
    }
    pack_tree(
        &mut img,
        ps,
        1,
        PayloadKind::Index,
        &rows,
        &Vec::new(),
        &slots,
    )?;
    let page = &(&img)[..ps as usize];
    assert_eq!(page_type(page, DB_HEADER_LEN)?, PAGE_INTERIOR_INDEX);
    let mut got: Vec<Vec<u8>> = Vec::new();
    bk_walk_records(&img, ps, 1, 0, &mut got)?;
    assert_eq!(got.len() as u64, 65);
    for i in 0u64..65 {
        assert!(bk_same(&got[i as usize], &expected[i as usize]));
    }
    Ok(())
}

#[test]
fn bulk_pack_an_empty_tree_is_a_single_empty_leaf_root() -> TestResult {
    let ps: u64 = 4096;
    let mut img = bk_header_image(ps, 1);
    pack_tree(
        &mut img,
        ps,
        1,
        PayloadKind::Table,
        &Vec::new(),
        &Vec::new(),
        &Vec::new(),
    )?;
    let page = &(&img)[..ps as usize];
    assert_eq!(page_type(page, DB_HEADER_LEN)?, PAGE_LEAF_TABLE);
    assert_eq!(page_ncells(page, DB_HEADER_LEN)?, 0);
    let mut got: Vec<Vec<u8>> = Vec::new();
    bk_walk_records(&img, ps, 1, 0, &mut got)?;
    assert_eq!(got.len() as u64, 0);
    Ok(())
}

#[test]
fn bulk_pack_order_selects_rows_and_a_64k_page_keeps_its_content_offset() -> TestResult {
    let ps: u64 = 65_536;
    let mut img = bk_header_image(ps, 1);
    let a = b"a".to_vec();
    let b = b"b".to_vec();
    let c = b"c".to_vec();
    let rows: Vec<WriteRow> = vec![
        WriteRow {
            id: 3,
            vals: vec![OwnedVal::Text(c)],
        },
        WriteRow {
            id: 1,
            vals: vec![OwnedVal::Text(a)],
        },
        WriteRow {
            id: 2,
            vals: vec![OwnedVal::Text(b)],
        },
    ];
    pack_tree(
        &mut img,
        ps,
        1,
        PayloadKind::Table,
        &rows,
        &vec![1, 2, 0],
        &Vec::new(),
    )?;
    let page = &(&img)[..ps as usize];
    assert_eq!(page_ncells(page, DB_HEADER_LEN)?, 3);
    let mut ids: Vec<i64> = Vec::new();
    bk_walk_ids(&img, ps, 1, 0, &mut ids)?;
    assert_eq!(ids[0], 1);
    assert_eq!(ids[1], 2);
    assert_eq!(ids[2], 3);
    Ok(())
}

#[test]
fn bulk_builder_keeps_at_most_about_two_pages_of_pending_cells_per_level_while_streaming()
-> TestResult {
    let g = geometry(512, 0)?;
    let mut b = builder(pg(2), PayloadKind::Table, g);
    let cap = node_capacity(NodeKind::TableLeaf, 512, NodeSite::Child)?;
    let mut next = 3u32;
    for i in 0..4000u64 {
        let row = tt_row(i as i64 + 1, 10 + i % 70)?;
        let mut input: Feed<'_> = Feed::Cell(i as i64 + 1, &row);
        loop {
            match feed(&mut b, input)? {
                Demand::More => break,
                Demand::Allocate(_) => {
                    input = Feed::Address(pg(next));
                    next += 1;
                }
                Demand::Emit(_) => {
                    input = Feed::Written;
                }
                Demand::Done => return Err(Error::Corrupt.into()),
            }
        }
        for l in 0..b.levels.len() as u64 {
            let kind = if l == 0 {
                NodeKind::TableLeaf
            } else {
                NodeKind::TableBranch
            };
            assert!(bl_used(&b.levels[l as usize].left, kind) <= 2 * cap);
        }
    }
    assert!(b.levels.len() >= 2 && next > 200);
    Ok(())
}

#[test]
fn bulk_compact_main_keeps_sqlite_schema_rowids_and_refuses_to_run_inside_a_transaction()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-vrowid")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 0, &[PAGE_LEAF_TABLE], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let mut w = tree_work();
    let mut sw = statement_work();
    let mut row = Bytes::new();
    begin(p, Transaction::Explicit)?;
    let t: Vec<OwnedVal> = vec![
        OwnedVal::Text(b"table".to_vec()),
        OwnedVal::Text(b"t".to_vec()),
        OwnedVal::Text(b"t".to_vec()),
        OwnedVal::Int(2),
        OwnedVal::Text(b"CREATE TABLE t(a INTEGER PRIMARY KEY, b TEXT)".to_vec()),
    ];
    put_record(&t, 7, &[], &mut row)?;
    change_cell(p, &tt_schema(), Change::Add(Key::Rowid(7), &row), &mut w)?;
    tt_cookie(p)?;
    for i in 1i64..300 {
        tt_put(p, &tt_table(2), i, 30, &mut w)?;
    }
    let cat = read_catalog(p, VisibilityAt::Current)?;
    assert!(
        (match 'try_7: {
            match compact_main(
                p,
                &cat,
                Settings {
                    sync: SyncPolicy::Default,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
                &mut sw,
                &mut w,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Transaction),
        })
    );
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
    let committed = read_catalog(p, VisibilityAt::Committed)?;
    compact_main(
        p,
        &committed,
        Settings {
            sync: SyncPolicy::Default,
            threshold: 1000,
            fullfsync: false,
            exclusive: false,
            temp_store: 0,
        },
        &mut sw,
        &mut w,
    )?;
    let ids = tt_scan(p, &tt_schema(), Direction::Asc)?;
    assert!(ids.len() == 1 && ids[0] == 7);
    let now = read_catalog(p, VisibilityAt::Current)?;
    assert_eq!(tt_scan(p, &now.trees[1], Direction::Asc)?.len() as u64, 299);
    assert!(now.trees[1].root == pg(2));
    Ok(())
}

pub fn bk_rec(vals: &Vec<OwnedVal>, id: i64, slots: &Vec<Field>) -> Result<Bytes, Error> {
    let mut out = Bytes::new();
    put_record(vals, id, slots, &mut out)?;
    Ok(out)
}

pub fn bk_sorted(
    p: &mut Pager,
    cat: &Catalog,
    spec: &TreeSpec,
    keys: &[Bytes],
) -> Result<Sorter, Error> {
    let mut r = sort_new(StreamKind::BuildKeys);
    for i in 0..keys.len() as u64 {
        sort_add(
            &mut p.work,
            &mut r,
            cat,
            spec.id,
            ChangeKind::Add,
            i,
            &keys[i as usize],
        )?;
    }
    sort_seal(&mut p.work, &mut r, cat)?;
    Ok(r)
}

#[test]
fn bulk_build_sorted_lets_nulls_repeat_under_a_unique_prefix_and_a_real_repeat_leaves_the_transaction_live()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-unulls")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(
        512,
        0,
        &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX, PAGE_LEAF_INDEX],
        0,
    )?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let mut cat = bk_catalog(p, &[3])?;
    let one: Vec<Field> = vec![Field::Column(ColumnId { raw: 0 }), Field::Rowid];
    let two: Vec<Field> = vec![
        Field::Column(ColumnId { raw: 0 }),
        Field::Column(ColumnId { raw: 1 }),
        Field::Rowid,
    ];
    // ix ON t(k) UNIQUE: (NULL,1) (NULL,2) ('alpha',3) (NULL,4), as stock accepts.
    let mut spec = cat.trees[1].clone();
    spec.unique = UniquePrefix::Terms(1);
    let keys: Vec<Bytes> = vec![
        bk_rec(&vec![OwnedVal::Null], 1, &one)?,
        bk_rec(&vec![OwnedVal::Null], 2, &one)?,
        bk_rec(&vec![OwnedVal::Text(b"alpha".to_vec())], 3, &one)?,
        bk_rec(&vec![OwnedVal::Null], 4, &one)?,
    ];
    let mut r = bk_sorted(p, &cat, &spec, &keys)?;
    let mut w = tree_work();
    begin(p, Transaction::Explicit)?;
    build_sorted(p, &spec, &mut r, &mut w)?;
    let got = tt_kscan(p, &spec, Direction::Asc)?;
    assert!(got.len() == 4 && got[0] == 1 && got[1] == 2 && got[2] == 4 && got[3] == 3);
    abort(p)?;
    // A composite unique prefix (a, b) with b NULL repeats freely too.
    let pair = TreeSpec {
        id: TreeId {
            raw: cat.trees.len() as u64 as u32,
        },
        root: pg(4),
        kind: TreeKind::Secondary(IndexId { raw: 1 }),
        slots: two.clone(),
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
            SortTerm {
                field: 2,
                coll: Collation::Binary,
                direction: Direction::Asc,
            },
        ],
        unique: UniquePrefix::Terms(2),
        partial: None,
    };
    cat.trees.push(pair.clone());
    let pkeys: Vec<Bytes> = vec![
        bk_rec(&vec![OwnedVal::Int(1), OwnedVal::Null], 7, &two)?,
        bk_rec(&vec![OwnedVal::Int(1), OwnedVal::Null], 8, &two)?,
    ];
    let mut pr = bk_sorted(p, &cat, &pair, &pkeys)?;
    begin(p, Transaction::Explicit)?;
    build_sorted(p, &pair, &mut pr, &mut w)?;
    abort(p)?;
    // A non-NULL repeat is Constraint before any page moves; ROLLBACK TO works.
    let dup: Vec<Bytes> = vec![
        bk_rec(&vec![OwnedVal::Text(b"a".to_vec())], 1, &one)?,
        bk_rec(&vec![OwnedVal::Text(b"a".to_vec())], 2, &one)?,
    ];
    let mut d = bk_sorted(p, &cat, &spec, &dup)?;
    begin(p, Transaction::Explicit)?;
    tt_put(p, &tt_table(2), 9, 20, &mut w)?;
    let pages = page_count(p);
    let sp = push_mark(p, LevelName::Statement)?;
    assert!(
        (match 'try_8: {
            match build_sorted(p, &spec, &mut d, &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Constraint),
        })
    );
    assert!(phase_name(p) == "Editing" && page_count(p) == pages);
    rollback_to(p, sp)?;
    assert_eq!(tt_scan(p, &tt_table(2), Direction::Asc)?.len() as u64, 1);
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
    assert_eq!(tt_scan(p, &tt_table(2), Direction::Asc)?.len() as u64, 1);
    Ok(())
}

#[test]
fn bulk_build_sorted_refuses_a_null_without_rowid_primary_term_before_writing_any_page()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-cnull")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 0, &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let mut cat = read_catalog(p, VisibilityAt::Current)?;
    let cols: Vec<Field> = vec![
        Field::Column(ColumnId { raw: 0 }),
        Field::Column(ColumnId { raw: 1 }),
    ];
    let spec = TreeSpec {
        id: TreeId {
            raw: cat.trees.len() as u64 as u32,
        },
        root: pg(3),
        kind: TreeKind::Clustered(TableId { raw: 1 }),
        slots: cols.clone(),
        order: vec![SortTerm {
            field: 0,
            coll: Collation::Binary,
            direction: Direction::Asc,
        }],
        unique: UniquePrefix::Terms(1),
        partial: None,
    };
    cat.trees.push(spec.clone());
    let bad: Vec<Bytes> = vec![
        bk_rec(
            &vec![OwnedVal::Int(1), OwnedVal::Text(b"x".to_vec())],
            0,
            &cols,
        )?,
        bk_rec(
            &vec![OwnedVal::Null, OwnedVal::Text(b"y".to_vec())],
            0,
            &cols,
        )?,
    ];
    let mut r = bk_sorted(p, &cat, &spec, &bad)?;
    let mut w = tree_work();
    begin(p, Transaction::Explicit)?;
    let pages = page_count(p);
    assert!(
        (match 'try_9: {
            match build_sorted(p, &spec, &mut r, &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Constraint),
        })
    );
    assert!(phase_name(p) == "Editing" && page_count(p) == pages);
    let one: Vec<Bytes> = vec![bk_rec(
        &vec![OwnedVal::Null, OwnedVal::Text(b"z".to_vec())],
        0,
        &cols,
    )?];
    let mut r1 = bk_sorted(p, &cat, &spec, &one)?;
    assert!(
        (match 'try_10: {
            match build_sorted(p, &spec, &mut r1, &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Constraint),
        })
    );
    let good: Vec<Bytes> = vec![
        bk_rec(
            &vec![OwnedVal::Int(2), OwnedVal::Text(b"y".to_vec())],
            0,
            &cols,
        )?,
        bk_rec(
            &vec![OwnedVal::Int(1), OwnedVal::Text(b"x".to_vec())],
            0,
            &cols,
        )?,
    ];
    let mut g = bk_sorted(p, &cat, &spec, &good)?;
    build_sorted(p, &spec, &mut g, &mut w)?;
    assert_eq!(tt_node(p, &spec, 3)?.count, 2);
    Ok(())
}

#[test]
fn bulk_build_sorted_reports_constraint_for_duplicate_full_unique_keys_and_corrupt_for_disorder()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-fulldup")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(
        512,
        0,
        &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX, PAGE_LEAF_INDEX],
        0,
    )?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let mut cat = read_catalog(p, VisibilityAt::Current)?;
    let cols: Vec<Field> = vec![
        Field::Column(ColumnId { raw: 0 }),
        Field::Column(ColumnId { raw: 1 }),
    ];
    let clustered = TreeSpec {
        id: TreeId {
            raw: cat.trees.len() as u64 as u32,
        },
        root: pg(3),
        kind: TreeKind::Clustered(TableId { raw: 1 }),
        slots: cols.clone(),
        order: vec![SortTerm {
            field: 0,
            coll: Collation::Binary,
            direction: Direction::Asc,
        }],
        unique: UniquePrefix::Terms(1),
        partial: None,
    };
    cat.trees.push(clustered.clone());
    let scol: Vec<Field> = vec![Field::Column(ColumnId { raw: 0 })];
    let sec = TreeSpec {
        id: TreeId {
            raw: cat.trees.len() as u64 as u32,
        },
        root: pg(4),
        kind: TreeKind::Secondary(IndexId { raw: 1 }),
        slots: scol.clone(),
        order: vec![SortTerm {
            field: 0,
            coll: Collation::Binary,
            direction: Direction::Asc,
        }],
        unique: UniquePrefix::Terms(1),
        partial: None,
    };
    cat.trees.push(sec.clone());
    let mut w = tree_work();
    begin(p, Transaction::Explicit)?;
    let pages = page_count(p);
    // Duplicate non-NULL key with unique == terms: PRIMARYKEY for clustered, UNIQUE for secondary.
    let cdup_keys: Vec<Bytes> = vec![
        bk_rec(
            &vec![OwnedVal::Int(1), OwnedVal::Text(b"x".to_vec())],
            0,
            &cols,
        )?,
        bk_rec(
            &vec![OwnedVal::Int(1), OwnedVal::Text(b"y".to_vec())],
            0,
            &cols,
        )?,
    ];
    let mut cdup = bk_sorted(p, &cat, &clustered, &cdup_keys)?;
    p.err_ext = 0;
    assert!(
        (match 'try_11: {
            match build_sorted(p, &clustered, &mut cdup, &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Constraint),
        })
    );
    assert!(
        p.err_ext == EXT_CONSTRAINT_PRIMARYKEY
            && phase_name(p) == "Editing"
            && page_count(p) == pages
    );
    let sdup_keys: Vec<Bytes> = vec![
        bk_rec(&vec![OwnedVal::Int(1)], 0, &scol)?,
        bk_rec(&vec![OwnedVal::Int(1)], 0, &scol)?,
    ];
    let mut sdup = bk_sorted(p, &cat, &sec, &sdup_keys)?;
    p.err_ext = 0;
    assert!(
        (match 'try_12: {
            match build_sorted(p, &sec, &mut sdup, &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Constraint),
        })
    );
    assert!(
        p.err_ext == EXT_CONSTRAINT_UNIQUE && phase_name(p) == "Editing" && page_count(p) == pages
    );
    // Duplicate NULL full key on a secondary index does not conflict under UNIQUE, so it stays Corrupt.
    let ndup_keys: Vec<Bytes> = vec![
        bk_rec(&vec![OwnedVal::Null], 0, &scol)?,
        bk_rec(&vec![OwnedVal::Null], 0, &scol)?,
    ];
    let mut ndup = bk_sorted(p, &cat, &sec, &ndup_keys)?;
    p.err_ext = 0;
    assert!(
        (match 'try_13: {
            match build_sorted(p, &sec, &mut ndup, &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(p.err_ext == 0 && phase_name(p) == "Editing" && page_count(p) == pages);
    // Out-of-order keys (Greater) remain Corrupt on both clustered and secondary trees.
    let cooo_keys: Vec<Bytes> = vec![
        bk_rec(
            &vec![OwnedVal::Int(1), OwnedVal::Text(b"a".to_vec())],
            0,
            &cols,
        )?,
        bk_rec(
            &vec![OwnedVal::Int(2), OwnedVal::Text(b"b".to_vec())],
            0,
            &cols,
        )?,
    ];
    let mut cooo = bk_sorted(p, &cat, &clustered, &cooo_keys)?;
    let cfirst = cooo.items[0];
    cooo.items[0] = cooo.items[1];
    cooo.items[1] = cfirst;
    p.err_ext = 0;
    assert!(
        (match 'try_14: {
            match build_sorted(p, &clustered, &mut cooo, &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(p.err_ext == 0 && phase_name(p) == "Editing" && page_count(p) == pages);
    let sooo_keys: Vec<Bytes> = vec![
        bk_rec(&vec![OwnedVal::Int(1)], 0, &scol)?,
        bk_rec(&vec![OwnedVal::Int(2)], 0, &scol)?,
    ];
    let mut sooo = bk_sorted(p, &cat, &sec, &sooo_keys)?;
    let sfirst = sooo.items[0];
    sooo.items[0] = sooo.items[1];
    sooo.items[1] = sfirst;
    p.err_ext = 0;
    assert!(
        (match 'try_15: {
            match build_sorted(p, &sec, &mut sooo, &mut w) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(p.err_ext == 0 && phase_name(p) == "Editing" && page_count(p) == pages);
    Ok(())
}

#[test]
fn bulk_sorter_serves_a_bounded_batch_from_memory_and_merges_spills_between_two_fixed_ranges()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-sortmem")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 0, &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let cat = bk_catalog(p, &[3])?;
    let tree = TreeId { raw: 1 };
    let mut key = Bytes::new();
    let mut small = sort_new(StreamKind::BuildKeys);
    let k1 = tt_key(7, 7, 20)?;
    sort_add(&mut p.work, &mut small, &cat, tree, ChangeKind::Add, 0, &k1)?;
    sort_seal(&mut p.work, &mut small, &cat)?;
    assert!(matches!(
        sort_next(&mut p.work, &mut small, &mut key)?,
        Some(_)
    ));
    assert!(&key == &k1);
    assert!(matches!(
        sort_next(&mut p.work, &mut small, &mut key)?,
        None
    ));
    assert!(p.work.spool_top == 0 && matches!(p.work.spool_file, None));
    let n = 15000u64;
    let mut r = sort_new(StreamKind::BuildKeys);
    for i in 0..n {
        let k = tt_scramble(i, n);
        let kb = tt_key(k, k as i64, 40)?;
        sort_add(&mut p.work, &mut r, &cat, tree, ChangeKind::Add, i, &kb)?;
    }
    sort_seal(&mut p.work, &mut r, &cat)?;
    // More than eight runs takes two merge passes; they reuse one second
    // range the size of the input instead of growing the spool per pass.
    assert!(r.input.runs > 8);
    assert!(p.work.spool_top <= r.input.span.start + 2 * r.input.span.len);
    let mut prev = Bytes::new();
    let mut d = decode_new();
    let mut count = 0u64;
    while matches!(sort_next(&mut p.work, &mut r, &mut key)?, Some(_)) {
        if count > 0 {
            assert!(matches!(
                compare_split(&cat.trees[1], &prev, &key, 2, &mut d.left, &mut d.right)?,
                Ordering::Less
            ));
        }
        prev.clear();
        prev.extend_from_slice(&key);
        count += 1;
    }
    assert_eq!(count, n);
    Ok(())
}

#[test]
fn bulk_compact_main_refuses_a_stale_catalog_and_compacts_a_virtual_empty_database_to_one_page()
-> TestResult {
    let tmp = TempDir::with_prefix("w2-vgen")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let p = acquire(&Str::from(format!("{dir}/db")), Access::Exclusive, dir)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    virtual_geometry(p, 512, 32)?;
    assert!(is_virtual(p));
    let mut w = tree_work();
    let mut sw = statement_work();
    let cat = read_catalog(p, VisibilityAt::Committed)?;
    compact_main(
        p,
        &cat,
        Settings {
            sync: SyncPolicy::Default,
            threshold: 1000,
            fullfsync: false,
            exclusive: false,
            temp_store: 0,
        },
        &mut sw,
        &mut w,
    )?;
    assert!(!is_virtual(p) && page_count(p) == 1 && header(p).freelist_pages == 0);
    assert_eq!(tt_scan(p, &tt_schema(), Direction::Asc)?.len() as u64, 0);
    // The cookie bump moved the schema epoch: the old catalog is stale.
    assert!(
        (match 'try_16: {
            match compact_main(
                p,
                &cat,
                Settings {
                    sync: SyncPolicy::Default,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
                &mut sw,
                &mut w,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert_eq!(&*phase_name(p), "Snapshot");
    let now = read_catalog(p, VisibilityAt::Committed)?;
    compact_main(
        p,
        &now,
        Settings {
            sync: SyncPolicy::Default,
            threshold: 1000,
            fullfsync: false,
            exclusive: false,
            temp_store: 0,
        },
        &mut sw,
        &mut w,
    )?;
    assert_eq!(page_count(p), 1);
    Ok(())
}

#[test]
fn bulk_vacuum_main_honors_pragma_synchronous_and_keeps_unreserved_pages_header_and_index_intact()
-> TestResult {
    let cases: [(Str, u64); 3] = [
        (Str::lit("FULL"), 5),
        (Str::lit("NORMAL"), 3),
        (Str::lit("OFF"), 0),
    ];
    for pair in cases.iter() {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                let db = Database::open_writer("/db", "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec("PRAGMA page_size=512; PRAGMA user_version=42; PRAGMA application_id=99; CREATE TABLE t(k INTEGER PRIMARY KEY, v INT, pad TEXT); CREATE INDEX iv ON t(v)")?;
                let _ = db.exec("BEGIN")?;
                for i in 1i64..201 {
                    let _ = db.exec(&Str::from(format!(
                        "INSERT INTO t VALUES({i}, {}, 'row-padding-bytes-0123456789')",
                        i % 17
                    )))?;
                }
                let _ = db.exec("COMMIT; DELETE FROM t WHERE k % 2 = 0")?;
                let _ = db.exec(&Str::from(format!("PRAGMA synchronous={}", pair.0)))?;
                let start = trace_lines()?.len() as u64;
                let _ = db.exec("VACUUM MAIN")?;
                let ev = lp_events(
                    start,
                    &[Str::lit("/db"), Str::lit("/db-journal"), Str::lit("/")],
                )?;
                let mut syncs = 0u64;
                for line in ev.iter() {
                    if line.starts_with("sync ") {
                        syncs += 1;
                    }
                }
                assert_eq!(syncs, pair.1);
                assert_eq!(wr_pragma(db, "PRAGMA freelist_count")?, 0);
                assert_eq!(wr_pragma(db, "PRAGMA user_version")?, 42);
                assert_eq!(wr_pragma(db, "PRAGMA application_id")?, 99);
                assert_eq!(rs_query_int(db, "SELECT count(*) FROM t")?, 100);
                assert_eq!(
                    rs_query_int(db, "SELECT sum(k) FROM t WHERE v >= 0")?,
                    10000
                );
            }
        }
    }
    Ok(())
}

#[test]
fn vacuum_main_preserves_rows_across_borrowed_and_evicted_source_leaves_including_overflow()
-> TestResult {
    {
        let _fs = MemRoot::new();

        for &cache in [64i64, 4i64].iter() {
            let path = Str::from(format!("/vac-{cache}"));
            let db = Database::open_writer(&path, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(&Str::from(format!("PRAGMA page_size=512; PRAGMA cache_size={cache}; CREATE TABLE t(k INTEGER PRIMARY KEY, v INT, body TEXT); CREATE INDEX iv ON t(v);")))?;
            let _ = db.exec("BEGIN")?;
            for i in 1i64..161 {
                if i == 37 || i == 113 {
                    let _ = db.exec(&Str::from(format!(
                        "INSERT INTO t VALUES({i}, {}, hex(zeroblob(450)))",
                        i % 13
                    )))?;
                } else {
                    let _ = db.exec(&Str::from(format!(
                        "INSERT INTO t VALUES({i}, {}, 'payload-item-{i}-padding')",
                        i % 13
                    )))?;
                }
            }
            let _ = db.exec("COMMIT; DELETE FROM t WHERE k % 3 = 0")?;
            let want_count = rs_query_int(db, "SELECT count(*) FROM t")?;
            let want_sum = rs_query_int(db, "SELECT sum(k) FROM t")?;
            let want_idx = rs_query_int(db, "SELECT count(*) FROM t WHERE v = 5")?;
            let _ = db.exec("VACUUM MAIN")?;
            assert_eq!(wr_pragma(db, "PRAGMA freelist_count")?, 0);
            assert_eq!(rs_query_int(db, "SELECT count(*) FROM t")?, want_count);
            assert_eq!(rs_query_int(db, "SELECT sum(k) FROM t")?, want_sum);
            assert_eq!(
                rs_query_int(db, "SELECT count(*) FROM t WHERE v = 5")?,
                want_idx
            );
            assert_eq!(
                rs_query_int(db, "SELECT length(body) FROM t WHERE k = 37")?,
                900
            );
            assert_eq!(
                rs_query_int(db, "SELECT length(body) FROM t WHERE k = 113")?,
                900
            );
        }
        Ok(())
    }
}

#[test]
fn bulk_compact_main_rejects_sharedwriter_without_tx_write_lock_and_succeeds_once_locked()
-> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(k INTEGER PRIMARY KEY, v TEXT); INSERT INTO t VALUES(1, 'a')",
        )?;
        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(
            matches!(db.session.pager.lease.access, Access::SharedWriter)
                && !db.session.pager.tx_write_lock
        );
        let cat = read_catalog(&mut db.session.pager, VisibilityAt::Committed)?;
        let mut sw = statement_work();
        let mut tw = tree_work();
        assert!(matches!(
            compact_main(
                &mut db.session.pager,
                &cat,
                Settings {
                    sync: SyncPolicy::Default,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0
                },
                &mut sw,
                &mut tw
            ),
            Err(Error::Transaction)
        ));
        acquire_wal_write_lock(&mut db.session.pager)?;
        let result: Result<_, AnyError> = (|| {
            assert!(db.session.pager.tx_write_lock);
            compact_main(
                &mut db.session.pager,
                &cat,
                Settings {
                    sync: SyncPolicy::Default,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
                &mut sw,
                &mut tw,
            )?;
            Ok(())
        })();
        release_tx_locks(&mut db.session.pager);
        result
    }
}

#[test]
fn bulk_vacuum_main_forwards_pragma_fullfsync_when_publishing_to_wal() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(k INTEGER PRIMARY KEY, v TEXT); INSERT INTO t VALUES(1, 'a'), (2, 'b');",
        )?;
        let reader = Database::open_writer("/db", "/")?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        let _ = reader.exec("BEGIN")?;
        assert_eq!(rs_query_int(reader, "SELECT count(*) FROM t")?, 2);
        let writer = Database::open_writer("/db", "/")?;
        let mut writer_scope = Scoped::new(writer, Database::close);
        let writer = &mut *writer_scope;
        let _ = writer.exec("PRAGMA synchronous=FULL; PRAGMA fullfsync=OFF; VACUUM MAIN")?;
        assert!(matches!(
            ww_log(&writer.session.pager)?.stable,
            Durability::Unknown
        ));
        let _ = writer.exec("PRAGMA synchronous=FULL; PRAGMA fullfsync=ON; VACUUM MAIN")?;
        assert!(matches!(
            ww_log(&writer.session.pager)?.stable,
            Durability::Through(..)
        ));
        Ok(())
    }
}
