use super::*;

impl Membership {
    pub fn insert_key(&mut self, v: Val, lits: &[u8], slot: u64) {
        let mut bytes = Bytes::new();
        set_key(
            v,
            KeyCoercion::Direct,
            self.coll,
            Buf {
                row: b"",
                lits,
                agg: b"",
            },
            &mut bytes,
        );
        self.index.insert(own_bytes(&bytes), slot);
    }
}

impl Query {
    pub fn push_expr(&mut self, kind: ExprKind) -> ExprId {
        let id = push_node(self, kind);
        self.facts.push(ExprFacts {
            aff: Affinity::None,
            declared: None,
            explicit: None,
            ep_collate: false,
            depth: 1,
            aggregate: false,
            window: false,
            need: 0,
        });
        id
    }
}

impl Query {
    pub fn push_concat(&mut self, a: &[u8], b: &[u8]) -> Result<ExprId, Error> {
        let va = push_lit_bytes(&mut self.lits, a)?;
        let vb = push_lit_bytes(&mut self.lits, b)?;
        let la = self.push_expr(ExprKind::Lit(va));
        let lb = self.push_expr(ExprKind::Lit(vb));
        Ok(self.push_expr(ExprKind::Bin(ExprBin {
            op: OP_CONCAT,
            lhs: la,
            rhs: lb,
        })))
    }
}

#[test]
fn lookup_set_index_handles_scratch_backed_probes_numeric_coercion_null_and_restores_tmp()
-> TestResult {
    let mut lits: Vec<u8> = Vec::new();
    let alpha = push_lit_bytes(&mut lits, b"alpha")?;
    let json = push_lit_bytes(&mut lits, b"{\"a\":1}")?;
    let blob_off = lits.len() as u64 as u32;
    lits.extend_from_slice(b"\x00\xff");
    let blob = Val::LitBlob {
        off: blob_off,
        len: 2,
    };
    let mut set = empty_row_membership(0, 1);
    set.insert_key(alpha, &lits, 0);
    set.insert_key(json, &lits, 1);
    set.insert_key(blob, &lits, 2);
    set.insert_key(Val::Int(42), &lits, 3);
    let mut tmp = Bytes::new();
    tmp.extend_from_slice(b"keep");
    let a_off = tmp.len() as u64 as u32;
    tmp.extend_from_slice(b"alpha");
    let j_off = tmp.len() as u64 as u32;
    tmp.extend_from_slice(b"{\"a\":1}");
    let b_off = tmp.len() as u64 as u32;
    tmp.extend_from_slice(b"\x00\xff");
    let n_off = tmp.len() as u64 as u32;
    tmp.extend_from_slice(b"42");
    let m_off = tmp.len() as u64 as u32;
    tmp.extend_from_slice(b"nope");
    let before = tmp.len() as u64;
    let row_bytes = *b"xxalpha";
    let cases: [(Val, Option<u64>); 8] = [
        (Val::AggText { off: a_off, len: 5 }, Some(0)),
        (Val::JsonText { off: j_off, len: 7 }, Some(1)),
        (Val::AggBlob { off: b_off, len: 2 }, Some(2)),
        (alpha, Some(0)),
        (Val::Text { off: 2, len: 5 }, Some(0)),
        (Val::Int(42), Some(3)),
        (Val::Null, None),
        (Val::AggText { off: m_off, len: 4 }, None),
    ];
    for &(probe, want) in cases.iter() {
        let pos = lookup_set_index(&set, probe, &row_bytes, &lits, &mut tmp);
        assert_eq!(tmp.len() as u64, before);
        let got = match pos {
            Some(i) => Some(set_index_entry(&set, i)?),
            None => None,
        };
        assert!(got == want);
    }
    let mut num_set = empty_row_membership(0, 1);
    num_set.probe_mode = KeyCoercion::Number;
    num_set.insert_key(Val::Int(42), b"", 7);
    let hit = lookup_set_index(
        &num_set,
        Val::AggText { off: n_off, len: 2 },
        b"",
        b"",
        &mut tmp,
    );
    assert_eq!(tmp.len() as u64, before);
    let Some(hi) = hit else {
        return Err(Error::Corrupt.into());
    };
    assert_eq!(set_index_entry(&num_set, hi)?, 7);
    assert!(matches!(
        lookup_set_index(
            &num_set,
            Val::AggText { off: m_off, len: 4 },
            b"",
            b"",
            &mut tmp
        ),
        None
    ));
    assert_eq!(tmp.len() as u64, before);
    Ok(())
}

#[test]
fn set_index_entry_and_lookup_row_scalar_bounds_check_set_err_bit_across_eval_set_and_eval_row_set()
-> TestResult {
    let mut q = empty_query();
    let k_ok = push_lit_bytes(&mut q.lits, b"ok")?;
    let k_err = push_lit_bytes(&mut q.lits, b"err")?;
    let k_oob = push_lit_bytes(&mut q.lits, b"oob")?;
    let mut set = empty_row_membership(0, 2);
    set.cols_aff = vec![Affinity::None, Affinity::None];
    set.payload = vec![Val::Int(10), Val::Int(20), Val::Int(30), Val::Int(40)];
    set.errs = vec![Error::IntegerOverflow];
    let offset_miss = set.payload.len() as u64;
    set.insert_key(Val::Int(1), &q.lits, 0);
    set.insert_key(Val::Int(2), &q.lits, 1);
    // First invalid row index (`payload.len() / width == 2`) and `index_set`'s `OFFSET`-miss sentinel (`payload.len() == 4`).
    set.insert_key(Val::Int(3), &q.lits, 2);
    set.insert_key(Val::Int(7), &q.lits, offset_miss);
    set.insert_key(Val::Int(4), &q.lits, SET_ERR_BIT | 0);
    set.insert_key(Val::Int(5), &q.lits, SET_ERR_BIT | 1);
    set.insert_key(Val::Int(6), &q.lits, u64::MAX);
    set.insert_key(k_ok, &q.lits, 1);
    set.insert_key(k_err, &q.lits, SET_ERR_BIT | 0);
    set.insert_key(k_oob, &q.lits, SET_ERR_BIT | 1);
    let mut tmp = Bytes::new();
    assert!(matches!(
        lookup_row_scalar(&set, Val::Null, b"", &q.lits, &mut tmp)?,
        None
    ));
    assert!(matches!(
        lookup_row_scalar(&set, Val::Int(99), b"", &q.lits, &mut tmp)?,
        None
    ));
    assert!(lookup_row_scalar(&set, Val::Int(1), b"", &q.lits, &mut tmp)? == Some(0));
    assert!(lookup_row_scalar(&set, Val::Int(2), b"", &q.lits, &mut tmp)? == Some(1));
    assert!(matches!(
        lookup_row_scalar(&set, Val::Int(3), b"", &q.lits, &mut tmp)?,
        None
    ));
    assert!(matches!(
        lookup_row_scalar(&set, Val::Int(7), b"", &q.lits, &mut tmp)?,
        None
    ));
    assert!(matches!(
        lookup_row_scalar(&set, Val::Int(4), b"", &q.lits, &mut tmp),
        Err(Error::IntegerOverflow)
    ));
    assert!(matches!(
        lookup_row_scalar(&set, Val::Int(5), b"", &q.lits, &mut tmp),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        lookup_row_scalar(&set, Val::Int(6), b"", &q.lits, &mut tmp),
        Err(Error::Corrupt)
    ));
    assert_eq!(tmp.len() as u64, 0);
    // Zero-width membership returns `.None` instead of dividing by zero.
    let mut zero_width = empty_row_membership(0, 0);
    zero_width.payload = vec![Val::Int(10)];
    zero_width.insert_key(Val::Int(1), b"", 0);
    assert!(matches!(
        lookup_row_scalar(&zero_width, Val::Int(1), b"", b"", &mut tmp)?,
        None
    ));
    // Empty `errs` with `SET_ERR_BIT | 0` also reports `.Corrupt` instead of indexing OOB.
    let mut empty_errs = empty_row_membership(0, 1);
    empty_errs.insert_key(Val::Int(1), b"", SET_ERR_BIT);
    let Some(ep) = lookup_set_index(&empty_errs, Val::Int(1), b"", b"", &mut tmp) else {
        return Err(Error::Corrupt.into());
    };
    assert!(matches!(
        set_index_entry(&empty_errs, ep),
        Err(Error::Corrupt)
    ));
    // `eval_set` (`.Scalar` and `.SelfIn`) surfaces recorded errors and `.Corrupt` on OOB.
    let p1 = q.push_expr(ExprKind::Lit(Val::Int(1)));
    let p4 = q.push_expr(ExprKind::Lit(Val::Int(4)));
    let p5 = q.push_expr(ExprKind::Lit(Val::Int(5)));
    let p_ok = q.push_concat(b"o", b"k")?;
    let p_err = q.push_concat(b"e", b"rr")?;
    let p_oob = q.push_concat(b"o", b"ob")?;
    let rhs0 = q.push_expr(ExprKind::Lit(Val::Int(30)));
    let rhs1 = q.push_expr(ExprKind::Lit(Val::Int(40)));
    set.probe_first = q.args.len() as u64 as u32;
    q.args.push(rhs0);
    q.args.push(rhs1);
    q.sets.push(set);
    let row = RowView {
        table: TableRef {
            cols: &[],
            rowid_alias: None,
            root: 0,
            without_rowid: false,
            generated: None,
        },
        payload: b"",
        types: &[],
        offsets: &[],
        rowid: 0,
        values: &[],
        aggs: &[],
        wins: None,
        missing: false,
        sql: SqlState {
            changes: 0,
            total_changes: 0,
            last_insert_rowid: 0,
            now_ns: 0,
            now_set: false,
            zone_offset_s: 0,
            schema: false,
        },
    };
    assert!(matches!(
        eval_set(
            &q,
            &row,
            SetTest {
                probe: p1,
                id: 0,
                kind: TestKind::Scalar(Val::Null, 0)
            },
            &mut tmp
        )?,
        Val::Int(10)
    ));
    assert!(matches!(
        eval_set(
            &q,
            &row,
            SetTest {
                probe: p1,
                id: 0,
                kind: TestKind::SelfIn(false)
            },
            &mut tmp
        )?,
        Val::Int(1)
    ));
    assert!(matches!(
        eval_set(
            &q,
            &row,
            SetTest {
                probe: p4,
                id: 0,
                kind: TestKind::Scalar(Val::Null, 0)
            },
            &mut tmp
        ),
        Err(Error::IntegerOverflow)
    ));
    assert!(matches!(
        eval_set(
            &q,
            &row,
            SetTest {
                probe: p5,
                id: 0,
                kind: TestKind::Scalar(Val::Null, 0)
            },
            &mut tmp
        ),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        eval_set(
            &q,
            &row,
            SetTest {
                probe: p4,
                id: 0,
                kind: TestKind::SelfIn(false)
            },
            &mut tmp
        ),
        Err(Error::IntegerOverflow)
    ));
    assert!(matches!(
        eval_set(
            &q,
            &row,
            SetTest {
                probe: p5,
                id: 0,
                kind: TestKind::SelfIn(false)
            },
            &mut tmp
        ),
        Err(Error::Corrupt)
    ));
    // `eval_row_set` truncates scratch bytes appended by the probe expression back to `mark` on hit and lookup errors.
    tmp.clear();
    tmp.extend_from_slice(b"pfx");
    assert!(matches!(
        eval_row_set(
            &q,
            &row,
            &q.sets[0],
            SetTest {
                probe: p_ok,
                id: 0,
                kind: TestKind::RowScalar(CMP_EQ, false, 0)
            },
            &mut tmp
        )?,
        Val::Int(1)
    ));
    assert_eq!(tmp.len() as u64, 3);
    assert!(matches!(
        eval_row_set(
            &q,
            &row,
            &q.sets[0],
            SetTest {
                probe: p_err,
                id: 0,
                kind: TestKind::RowScalar(CMP_EQ, false, 0)
            },
            &mut tmp
        ),
        Err(Error::IntegerOverflow)
    ));
    assert_eq!(tmp.len() as u64, 3);
    assert!(matches!(
        eval_row_set(
            &q,
            &row,
            &q.sets[0],
            SetTest {
                probe: p_oob,
                id: 0,
                kind: TestKind::RowScalar(CMP_EQ, false, 0)
            },
            &mut tmp
        ),
        Err(Error::Corrupt)
    ));
    assert_eq!(tmp.len() as u64, 3);
    Ok(())
}
