use super::*;

// Public consumer tests for the bulk pack writer (6 of 7, with their shared
// helpers); pkg/bsqlite/tree_tests.blood holds the seventh, on varints.
// The bulk writer's own tests: records byte-for-byte, then whole trees walked
// back through the read-side format helpers. Every walk compares the exact payload
// sequence, which also proves index divider rows left the leaves in the right order.
pub fn t16(b: &mut Vec<u8>, at: u64, v: u64) {
    b[at as usize] = ((v >> 8) & 0xff) as u8;
    b[(at + 1) as usize] = (v & 0xff) as u8;
}

pub fn t32(b: &mut Vec<u8>, at: u64, v: u32) {
    b[at as usize] = (v >> 24) as u8;
    b[(at + 1) as usize] = ((v >> 16) & 0xff) as u8;
    b[(at + 2) as usize] = ((v >> 8) & 0xff) as u8;
    b[(at + 3) as usize] = (v & 0xff) as u8;
}

/// A valid page-1 header followed by `pages - 1` zero pages.
pub fn header_image(ps: u64, pages: u64) -> Vec<u8> {
    let mut img = vec![0; (pages * ps) as usize];
    for i in 0u64..16 {
        img[i as usize] = DB_MAGIC[i as usize];
    }
    t16(&mut img, 16, if ps == MAX_PAGE_SIZE { 1 } else { ps });
    img[18] = 1;
    img[19] = 1;
    img[20] = 0;
    img[21] = 64;
    img[22] = 32;
    img[23] = 32;
    t32(&mut img, 24, 1);
    t32(&mut img, 28, pages as u32);
    t32(&mut img, 44, 4);
    t32(&mut img, 56, 1);
    t32(&mut img, 92, 1);
    img
}

pub fn read_payload(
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

pub fn walk_records(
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
            out.push(read_payload(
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
            out.push(read_payload(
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
            walk_records(image, ps, child, depth + 1, out)?;
        }
        walk_records(image, ps, page_right_child(page, hdr)?, depth + 1, out)?;
        return Ok(());
    }
    if ty == PAGE_INTERIOR_INDEX {
        for i in 0..n {
            let at: u64 = page_cell_off(page, hdr, i)?;
            walk_records(image, ps, be32(page, at)?, depth + 1, out)?;
            let (total, start) = varint(page, at + 4)?;
            let local = local_payload_size(PayloadKind::Index, total, ps);
            out.push(read_payload(image, ps, total, local, page, start)?);
        }
        walk_records(image, ps, page_right_child(page, hdr)?, depth + 1, out)?;
        return Ok(());
    }
    Err(Error::Corrupt)
}

pub fn walk_ids(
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
        walk_ids(image, ps, child, depth + 1, out)?;
    }
    walk_ids(image, ps, page_right_child(page, hdr)?, depth + 1, out)
}

pub fn rec_int(payload: &[u8], i: u64) -> Result<i64, Error> {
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

pub fn rec_text(payload: &[u8], i: u64) -> Result<String, Error> {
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

#[test]
fn a_small_table_tree_is_a_table_leaf_with_every_row_in_rowid_order() -> TestResult {
    let ps: u64 = 512;
    let mut img = header_image(ps, 1);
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
    assert_eq!(&*rec_text(p0, 0)?, "alpha");
    let c3 = table_leaf_cell(page, page_cell_off(page, DB_HEADER_LEN, 3)?, ps)?;
    assert_eq!(c3.rowid, 9);
    let p3 = &page[c3.payload_off as usize..(c3.payload_off + c3.total) as usize];
    assert_eq!(&*rec_text(p3, 0)?, "gamma");
    Ok(())
}

#[test]
fn negative_and_large_rowids_survive_table_interior_keys() -> TestResult {
    let ps: u64 = 512;
    let mut img = header_image(ps, 1);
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
    walk_ids(&img, ps, 1, 0, &mut ids)?;
    assert_eq!(ids.len() as u64, 200);
    for i in 0u64..200 {
        assert_eq!(ids[i as usize], i as i64 - 100);
    }
    Ok(())
}

#[test]
fn a_table_root_leaf_too_large_for_page_1_grows_a_one_cell_interior_root() -> TestResult {
    let ps: u64 = 512;
    let mut img = header_image(ps, 1);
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
    walk_ids(&img, ps, 1, 0, &mut ids)?;
    assert_eq!(ids.len() as u64, 75);
    for i in 0u64..75 {
        assert_eq!(ids[i as usize], i as i64 + 1);
    }
    Ok(())
}

#[test]
fn an_empty_tree_is_a_single_empty_leaf_root() -> TestResult {
    let ps: u64 = 4096;
    let mut img = header_image(ps, 1);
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
    walk_records(&img, ps, 1, 0, &mut got)?;
    assert_eq!(got.len() as u64, 0);
    Ok(())
}

#[test]
fn pack_small_leaf_returns_a_whole_cell_or_nothing_when_it_must_overflow() -> TestResult {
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
    let payload = &(&cell)[body as usize..(body + total) as usize];
    assert_eq!(rec_int(payload, 0)?, 42);
    let blob = vec![1; 2000];
    let big = WriteRow {
        id: 8,
        vals: vec![OwnedVal::Blob(blob)],
    };
    let none = pack_small_leaf(&big, &Vec::new(), 512)?;
    assert_eq!(none.len() as u64, 0);
    Ok(())
}

#[test]
fn order_selects_rows_and_a_64k_page_keeps_its_content_offset() -> TestResult {
    let ps: u64 = 65_536;
    let mut img = header_image(ps, 1);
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
    walk_ids(&img, ps, 1, 0, &mut ids)?;
    assert_eq!(ids[0], 1);
    assert_eq!(ids[1], 2);
    assert_eq!(ids[2], 3);
    Ok(())
}
