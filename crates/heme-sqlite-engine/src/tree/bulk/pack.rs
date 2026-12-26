use crate::*;

// ---- the pure public pack sink --------------------------------------------
/// Validate the page size independently of any header.
pub fn bk_page_size(ps: u64) -> bool {
    if ps < MIN_PAGE_SIZE || ps > MAX_PAGE_SIZE {
        return false;
    }
    if ps % 2 != 0 {
        return false;
    }
    let mut probe = MIN_PAGE_SIZE;
    while probe < ps {
        probe *= 2;
    }
    probe == ps
}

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
    if !bk_page_size(ps) {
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
                image.extend_from_slice(&zeros);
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
