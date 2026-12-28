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

#[test]
fn h08_c001_fast_upsert_rejects_explicit_rowid_alias_column_target_and_preserves_pk_semantics()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/h08_c001", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE u(id INTEGER PRIMARY KEY, k TEXT UNIQUE, v INT); CREATE TABLE p(id INTEGER PRIMARY KEY, v INT); BEGIN; INSERT INTO u VALUES(1, 'a', 10); INSERT INTO p VALUES(1, 10)")?;
        // Certify u's unique secondary index so fast_upsert_unique is eligible.
        db.session.pager.fast_paths = false;
        let _ = db.exec("INSERT INTO u(k, v) VALUES('a', 0) ON CONFLICT(k) DO NOTHING")?;
        db.session.pager.fast_paths = true;
        // 1. SQL-level: explicit IPK upsert declines fast path, keeps explicit id,
        //    and enforces PK conflict and datatype checks (unlike overwriting args[ci]).
        let q_exp_upd = "INSERT INTO u(id, k, v) VALUES(?1, ?2, ?3) ON CONFLICT(k) DO UPDATE SET v = excluded.v";
        let q_exp_nop = "INSERT INTO u(id, k, v) VALUES(?1, ?2, ?3) ON CONFLICT(k) DO NOTHING";
        let q_exp_all =
            "INSERT INTO u VALUES(?1, ?2, ?3) ON CONFLICT(k) DO UPDATE SET v = excluded.v";
        let q_omit =
            "INSERT INTO u(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.v";
        assert_eq!(fd_kind(db, q_exp_upd)?, 0);
        assert_eq!(fd_kind(db, q_exp_nop)?, 0);
        assert_eq!(fd_kind(db, q_exp_all)?, 0);
        assert_eq!(
            fd_kind(
                db,
                "INSERT INTO u(rowid, k, v) VALUES(?1, ?2, ?3) ON CONFLICT(k) DO NOTHING"
            )?,
            0
        );
        assert_eq!(fd_kind(db, q_omit)?, 6);
        // Explicit id=42 is preserved (not overwritten with auto-assigned 2).
        assert!(matches!(
            h08_step_err(
                db,
                q_exp_upd,
                &[
                    OwnedVal::Int(42),
                    OwnedVal::Text(fd_bytes("b")),
                    OwnedVal::Int(20)
                ]
            )?,
            Ok(_)
        ));
        // Conflicting PK id=1 on a distinct unique key fails Constraint.
        assert!(
            (match h08_step_err(
                db,
                q_exp_upd,
                &[
                    OwnedVal::Int(1),
                    OwnedVal::Text(fd_bytes("c")),
                    OwnedVal::Int(30)
                ]
            )? {
                Err(Error::Constraint) => true,
                _ => false,
            })
        );
        assert!(
            (match h08_step_err(
                db,
                q_exp_nop,
                &[
                    OwnedVal::Int(42),
                    OwnedVal::Text(fd_bytes("c2")),
                    OwnedVal::Int(31)
                ]
            )? {
                Err(Error::Constraint) => true,
                _ => false,
            })
        );
        // Non-integer IPK value fails Mismatch (not silently replaced by auto-assigned rowid).
        assert!(
            (match h08_step_err(
                db,
                q_exp_upd,
                &[
                    OwnedVal::Text(fd_bytes("not-an-int")),
                    OwnedVal::Text(fd_bytes("d")),
                    OwnedVal::Int(40)
                ]
            )? {
                Err(Error::Mismatch) => true,
                _ => false,
            })
        );
        assert!(
            (match h08_step_err(
                db,
                q_exp_nop,
                &[
                    OwnedVal::Blob(vec![1, 2]),
                    OwnedVal::Text(fd_bytes("e")),
                    OwnedVal::Int(50)
                ]
            )? {
                Err(Error::Mismatch) => true,
                _ => false,
            })
        );
        // Explicit non-conflicting id=99 with conflicting unique key updates victim id=1 without inserting id=99.
        assert!(matches!(
            h08_step_err(
                db,
                q_exp_upd,
                &[
                    OwnedVal::Int(99),
                    OwnedVal::Text(fd_bytes("a")),
                    OwnedVal::Int(11)
                ]
            )?,
            Ok(_)
        ));
        // Omitting id still takes fast_upsert_unique on miss and hit.
        assert!(fd_try_one(
            db,
            q_omit,
            &[OwnedVal::Text(fd_bytes("f")), OwnedVal::Int(60)]
        )?);
        assert!(fd_try_one(
            db,
            q_omit,
            &[OwnedVal::Text(fd_bytes("f")), OwnedVal::Int(61)]
        )?);
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT group_concat(id || ':' || k || ':' || v, ',') FROM (SELECT id, k, v FROM u ORDER BY id)"
            )?,
            b"1:a:11,42:b:20,43:f:61"
        ));
        // 2. Direct InsertProgram with un-normalized Target.Column(0) (rowid_alias):
        //    both fast_upsert_plan and fast_upsert_unique / fast_upsert_ipk must refuse
        //    without mutating the pager, for explicit int, conflicting PK, bad type, and NULL.
        let cat_ref = db.session.catalog.clone();
        let Some(cat) = &cat_ref else {
            return Err(Error::Corrupt.into());
        };
        let Some(ui) = cat.schema.table_index("u") else {
            return Err(Error::Corrupt.into());
        };
        let Some(pi) = cat.schema.table_index("p") else {
            return Err(Error::Corrupt.into());
        };
        let utid = TableId { raw: ui as u32 };
        let ptid = TableId { raw: pi as u32 };
        let urules = &cat.tables[ui as usize];
        let prules = &cat.tables[pi as usize];
        let usec = urules.secondaries[0];
        let ufast = FastUpsert {
            kind: UpsertKind::Unique,
            table: utid,
            unique_tree: usec,
            defaults: vec![OwnedVal::Null, OwnedVal::Null, OwnedVal::Null],
            action: UpsertAction::Nothing,
            has_do_update_ops: false,
        };
        let pfast = FastUpsert {
            kind: UpsertKind::Ipk,
            table: ptid,
            unique_tree: prules.primary,
            defaults: vec![OwnedVal::Null, OwnedVal::Null],
            action: UpsertAction::Nothing,
            has_do_update_ops: false,
        };
        let mut0 = db.session.pager.mutation;
        let ucases: &[(OwnedVal, Str)] = &[
            (OwnedVal::Int(99), Str::lit("u_explicit")),
            (OwnedVal::Int(1), Str::lit("u_conflict")),
            (OwnedVal::Text(fd_bytes("bad")), Str::lit("u_type")),
            (OwnedVal::Null, Str::lit("u_null")),
        ];
        for uc in ucases.iter() {
            let utargets: Vec<Target> = vec![
                Target::Column(ColumnId { raw: 0 }),
                Target::Column(ColumnId { raw: 1 }),
                Target::Column(ColumnId { raw: 2 }),
            ];
            let ufields: Vec<ValueField> = vec![
                ValueField::Literal(uc.0.clone()),
                ValueField::Literal(OwnedVal::Text(fd_bytes(&uc.1))),
                ValueField::Literal(OwnedVal::Int(7)),
            ];
            let uorder: Vec<TreeId> = vec![urules.primary, usec];
            let plan = h08_alias_insert_plan(utid, utargets, ufields, Some(usec), uorder);
            assert!(matches!(fast_upsert_plan(cat, &plan), None));
            assert!(!fast_upsert_unique(&mut db.session, &ufast, &plan, &[])?);
            assert!(db.session.pager.mutation == mut0);
        }
        let pcases: &[OwnedVal] = &[
            OwnedVal::Int(99),
            OwnedVal::Int(1),
            OwnedVal::Text(fd_bytes("bad")),
            OwnedVal::Null,
        ];
        for pv in pcases.iter() {
            let ptargets: Vec<Target> = vec![
                Target::Column(ColumnId { raw: 0 }),
                Target::Column(ColumnId { raw: 1 }),
            ];
            let pfields: Vec<ValueField> = vec![
                ValueField::Literal(pv.clone()),
                ValueField::Literal(OwnedVal::Int(7)),
            ];
            let porder: Vec<TreeId> = vec![prules.primary];
            let plan = h08_alias_insert_plan(ptid, ptargets, pfields, Some(prules.primary), porder);
            assert!(matches!(fast_upsert_plan(cat, &plan), None));
            assert!(!fast_upsert_ipk(&mut db.session, &pfast, &plan, &[])?);
            assert!(db.session.pager.mutation == mut0);
        }
        let _ = db.exec("COMMIT")?;
        assert!(fd_ok(db)?);
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT group_concat(id || ':' || k || ':' || v, ',') FROM (SELECT id, k, v FROM u ORDER BY id)"
            )?,
            b"1:a:11,42:b:20,43:f:61"
        ));
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT group_concat(id || ':' || v, ',') FROM (SELECT id, v FROM p ORDER BY id)"
            )?,
            b"1:10"
        ));
        Ok(())
    }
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

#[test]
fn h08_c002_free_chain_rejects_short_boundary_and_trunk_crossing_cycles_without_mutating_freelist()
-> TestResult {
    let tmp = TempDir::with_prefix("h08-c002")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // Trunk-crossing cycle: 512B page, reserved 32 => usable 480, trunk_fill_limit m = 112.
    // A -> P1 -> ... -> P_{m+1} -> A (m + 2 = 114 distinct pages, count = m + 3 = 115).
    // Previously promoted A as trunk (zeroing A[0..4]), filled A, promoted P_{m+1},
    // then revisited A at last==true seeing raw==0 and double-inserted A as a leaf!
    let m = 112u64;
    h08_run_chain_cycle(dir, "trunk_cross", m + 2, m + 3, 3)?;
    // Self-cycle A -> A (count = 2) and short cycle A -> B -> A (count = 3, 4).
    h08_run_chain_cycle(dir, "self", 1, 2, 3)?;
    h08_run_chain_cycle(dir, "short3", 2, 3, 3)?;
    h08_run_chain_cycle(dir, "short4", 2, 4, 3)?;
    // Lasso A -> B -> C -> B (count = 4).
    h08_run_chain_cycle(dir, "lasso", 3, 4, 4)?;
    // Inline/heap threshold boundaries (16 and 17).
    h08_run_chain_cycle(dir, "edge16", 15, 16, 3)?;
    h08_run_chain_cycle(dir, "edge17", 16, 17, 3)?;
    // Also ensure A is not double-granted: allocate across a valid m + 3 chain and confirm
    // trunk_fill_limit matches, all 115 pages are freed and re-granted without duplicates.
    let valid_n = m + 3;
    let vimg = tt_image(512, 32, &[PAGE_LEAF_TABLE], valid_n)?;
    let mut vb = vimg;
    for i in 0..valid_n {
        let cur = (3 + i) as u32;
        h08_put_next(&mut vb, 512, cur, if i + 1 < valid_n { cur + 1 } else { 0 });
    }
    let vp = tt_open(dir, "valid_trunk", &vb, 4)?;
    let mut vp_scope = Scoped::new(vp, Pager::close);
    let vp = &mut *vp_scope;
    assert_eq!(trunk_fill_limit(vp.pool.geometry), m);
    let cap = overflow_capacity(vp.pool.geometry);
    begin(vp, Transaction::Explicit)?;
    let spec = tt_table(2);
    let pos = Place {
        page: pg(2),
        slot: CellId { raw: 0 },
        side: Side::At,
        height: 0,
        revision: vp.mutation,
    };
    let vchain = match take_chain(
        vp,
        &spec,
        pos,
        Payload {
            page: pg(2),
            off: 0,
            total: valid_n * cap + 10,
            local: 10,
            first: Some(pg(3)),
        },
    )? {
        Some(c) => c,
        None => return Err(Error::Corrupt.into()),
    };
    free_chain(vp, vchain)?;
    assert_eq!(header(vp).freelist_pages, valid_n as u32);
    let mut granted = std::collections::HashMap::with_capacity(valid_n as usize);
    for _ in 0..valid_n {
        let d = allocate_page(vp, PageUse::FreeTrunk)?;
        let id = detached_page(&d).raw;
        attach_page(vp, d, pg(1), 0)?;
        granted.insert(id, true);
    }
    assert_eq!(granted.len() as u64, valid_n);
    assert!(header(vp).freelist_pages == 0 && header(vp).freelist_trunk == 0);
    // Valid boundary chains at inline/heap threshold (16 and 17 pages).
    for &bn in [16u64, 17u64].iter() {
        let bimg = tt_image(512, 32, &[PAGE_LEAF_TABLE], bn)?;
        let mut bb = bimg;
        for i in 0..bn {
            let cur = (3 + i) as u32;
            h08_put_next(&mut bb, 512, cur, if i + 1 < bn { cur + 1 } else { 0 });
        }
        let bp = tt_open(dir, &Str::from(format!("valid_{bn}")), &bb, 4)?;
        let mut bp_scope = Scoped::new(bp, Pager::close);
        let bp = &mut *bp_scope;
        begin(bp, Transaction::Explicit)?;
        let bpos = Place {
            page: pg(2),
            slot: CellId { raw: 0 },
            side: Side::At,
            height: 0,
            revision: bp.mutation,
        };
        let bchain = match take_chain(
            bp,
            &spec,
            bpos,
            Payload {
                page: pg(2),
                off: 0,
                total: bn * cap + 10,
                local: 10,
                first: Some(pg(3)),
            },
        )? {
            Some(c) => c,
            None => return Err(Error::Corrupt.into()),
        };
        free_chain(bp, bchain)?;
        assert_eq!(freelist_pages(bp)?.len() as u64, bn);
    }
    // Valid single-page chain (count = 1) and overflowing byte count (u64.MAX).
    let simg = tt_image(512, 32, &[PAGE_LEAF_TABLE], 2)?;
    let sp = tt_open(dir, "single", &simg, 4)?;
    let mut sp_scope = Scoped::new(sp, Pager::close);
    let sp = &mut *sp_scope;
    begin(sp, Transaction::Explicit)?;
    let spos = Place {
        page: pg(2),
        slot: CellId { raw: 0 },
        side: Side::At,
        height: 0,
        revision: sp.mutation,
    };
    let schain = match take_chain(
        sp,
        &spec,
        spos,
        Payload {
            page: pg(2),
            off: 0,
            total: 10 + 1,
            local: 10,
            first: Some(pg(3)),
        },
    )? {
        Some(c) => c,
        None => return Err(Error::Corrupt.into()),
    };
    free_chain(sp, schain)?;
    assert_eq!(header(sp).freelist_pages, 1);
    let hbefore = sp.mutation;
    let hpos = Place {
        page: pg(2),
        slot: CellId { raw: 0 },
        side: Side::At,
        height: 0,
        revision: sp.mutation,
    };
    let hchain = match take_chain(
        sp,
        &spec,
        hpos,
        Payload {
            page: pg(2),
            off: 0,
            total: u64::MAX,
            local: 0,
            first: Some(pg(4)),
        },
    )? {
        Some(c) => c,
        None => return Err(Error::Corrupt.into()),
    };
    let hres = free_chain(sp, hchain);
    assert!(
        (match hres {
            Err(Error::Corrupt) => true,
            _ => false,
        })
    );
    assert!(
        phase_name(sp) == "Poisoned" && sp.mutation == hbefore && header(sp).freelist_pages == 1
    );
    Ok(())
}
