use super::*;

pub fn h08_alias_insert_plan(
    table: TableId,
    targets: Vec<Target>,
    fields: Vec<ValueField>,
    unique: Option<TreeId>,
    order: Vec<TreeId>,
) -> InsertProgram {
    let arm = UpsertArm {
        unique,
        effect: UpsertEffect::Nothing,
        mentioned: Vec::new(),
        indexes: Vec::new(),
        touches_pk: false,
        fast_terms: false,
    };
    InsertProgram {
        target: ChangeTarget::Table(table),
        policy: None,
        targets,
        input: InsertSource::Values,
        returning: None,
        tuples: ValueList {
            fields,
            expressions: Vec::new(),
        },
        upsert: Some(UpsertPlan {
            arms: vec![arm],
            order,
            reads_proposed_rowid: false,
        }),
        suffix_bytes: 0,
    }
}

pub fn h08_step_err(
    db: &mut Database,
    sql: &str,
    vals: &[OwnedVal],
) -> Result<Result<(), Error>, Error> {
    let mut st = db.prepare(sql)?;
    let res: Result<(), Error> = 'try_1: {
        match fd_bind_all(&mut st, vals) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let _ = match fd_step(&mut st, db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(())
    };
    checked_finish(st, db)?;
    Ok(res)
}

pub fn h08_put_next(b: &mut Bytes, page_size: u64, page: u32, next: u32) {
    store_u32_be(b, (page as u64 - 1) * page_size, next);
}

pub fn h08_run_chain_cycle(
    dir: &str,
    name: &str,
    nodes: u64,
    count: u64,
    target: u32,
) -> Result<(), Error> {
    let page_size = 512u64;
    let reserved = 32u8;
    let img = tt_image(page_size, reserved, &[PAGE_LEAF_TABLE], nodes + 2)?;
    let mut b = img;
    // Link 3 -> 4 -> ... -> (3 + nodes - 1) -> target.
    for i in 0..nodes {
        let cur = (3 + i) as u32;
        let next = if i + 1 < nodes { cur + 1 } else { target };
        h08_put_next(&mut b, page_size, cur, next);
    }
    let p = tt_open(dir, name, &b, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let cap = overflow_capacity(p.pool.geometry);
    begin(p, Transaction::Explicit)?;
    let before = p.mutation;
    let spec = tt_table(2);
    let pos = Place {
        page: pg(2),
        slot: CellId { raw: 0 },
        side: Side::At,
        height: 0,
        revision: p.mutation,
    };
    let chain = match take_chain(
        p,
        &spec,
        pos,
        Payload {
            page: pg(2),
            off: 0,
            total: count * cap + 10,
            local: 10,
            first: Some(pg(3)),
        },
    )? {
        Some(c) => c,
        None => return Err(Error::Corrupt),
    };
    let res = free_chain(p, chain);
    assert!(
        (match res {
            Err(Error::Corrupt) => true,
            _ => false,
        })
    );
    assert_eq!(&*phase_name(p), "Poisoned");
    assert!(p.mutation == before);
    assert!(header(p).freelist_trunk == 0 && header(p).freelist_pages == 0);
    Ok(())
}
