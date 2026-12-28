use crate::*;

pub const BM25_K1: f64 = 1.2;

pub const BM25_B: f64 = 0.75;

pub const BM25_MIN_IDF: f64 = 1.0e-6;

pub const BM25_INLINE_WEIGHTS: u64 = 8;

pub const BM25_MAX_VARINT_BYTES: u64 = 9;

#[derive(Clone, Copy, Debug)]
pub struct Bm25ColumnCount {
    pub count: u64,
    pub column: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Bm25Document {
    pub rowid: i64,
    pub start: u64,
    pub end: u64,
}

#[derive(Debug)]
pub struct Bm25Phrase {
    pub n_hit: u64,
    pub repeats: u64,
    /// Sorted ascending by `rowid`; holds only rows surviving the running AND intersection.
    pub docs: Vec<Bm25Document>,
    pub counts: Vec<Bm25ColumnCount>,
}

#[derive(Debug)]
pub struct Bm25Index {
    pub phrases: Vec<Bm25Phrase>,
}

pub fn checked_mul_retained(count: u64, elem_bytes: u64) -> Result<u64, Error> {
    if count > MAX_RETAINED / elem_bytes {
        return Err(Error::ResourceLimit);
    }
    Ok(count * elem_bytes)
}

pub fn fts_query_has_bm25(q: &Query) -> bool {
    for &node in q.exprs.iter() {
        if let ExprKind::Call(c) = node.kind
            && matches!(c.func, Scalar::Core(CoreFn::Bm25))
        {
            return true;
        }
    }
    false
}

/// Rewrite `bm25(tbl, ...)` calls whose first argument resolves to an FTS5
/// source's hidden table-name column into internal `CoreFn.FtsBm25` calls.
/// `fts_bind_bm25_slots` binds each recorded `arg0` directly to its source's
/// non-addressable `Visibility.Internal` stats column after `prepare_sources`.
/// `bm25(tbl COLLATE ...)` stays `CoreFn.Bm25` with `arg0` bound to the source's
/// `Visibility.Rowid` slot (without enabling stats collection) so source
/// dependencies stay intact, empty inputs and `LIMIT 0` return zero rows, and
/// evaluated rows fail `Sql`.
/// Unmatched calls stay `CoreFn.Bm25` for normal name resolution in `bind_query`.
pub fn fts_lower_bm25(
    q: &mut Query,
    s: &Schema,
    fts_srcs: &[(u64, u64)],
    src_cols: &[Option<FtsSrcCols>],
    plans: &mut Vec<FtsSourcePlan>,
) -> Result<(), Error> {
    let n_exprs = q.exprs.len() as u64;
    for i in 0..n_exprs {
        let ExprKind::Call(c) = q.exprs[i as usize].kind else {
            continue;
        };
        if !matches!(c.func, Scalar::Core(CoreFn::Bm25)) || c.count == 0 {
            continue;
        }
        let arg0 = q.args[c.first as u64 as usize];
        let anode = q.exprs[arg0.raw as usize];
        let ExprKind::Name(span) = anode.kind else {
            continue;
        };
        let name = span_str(&q.lits, span);
        let qual = match anode.qualifier {
            Some(qs) => Some(span_str(&q.lits, qs)),
            None => None,
        };
        let scope = if anode.in_main {
            FtsTargetScope::MainOnly
        } else {
            FtsTargetScope::Any
        };
        let resolved = {
            let vis_end = q.sources.len() as u64;
            fts_resolve_target(q, s, fts_srcs, src_cols, vis_end, &name, &qual, scope)
        }?;
        let Some((chosen, None)) = resolved else {
            continue;
        };
        q.exprs[arg0.raw as usize].kind = ExprKind::Lit(Val::Null);
        q.exprs[arg0.raw as usize].qualifier = None;
        q.exprs[arg0.raw as usize].in_main = false;
        if anode.collate.is_some() {
            plans[chosen as usize].bm25_collated_args.push(arg0);
            continue;
        }
        q.exprs[i as usize].kind = ExprKind::Call(Call {
            func: Scalar::Core(CoreFn::FtsBm25),
            first: c.first,
            count: c.count,
        });
        plans[chosen as usize].bm25_args.push(arg0);
    }
    Ok(())
}

pub fn find_source_slot(cols: &[ColSpec], source_idx: u64, want: Visibility) -> Result<u32, Error> {
    for ci in 0..cols.len() as u64 {
        if cols[ci as usize].source as u64 == source_idx && cols[ci as usize].visibility == want {
            return Ok(ci as u32);
        }
    }
    Err(Error::Corrupt)
}

/// Bind each lowered `CoreFn.FtsBm25` first argument to its owning FTS5
/// source's `Visibility.Internal` stats column, and each collated unlowered
/// `CoreFn.Bm25` first argument to its `Visibility.Rowid` slot.
pub fn fts_bind_bm25_slots(
    q: &mut Query,
    cols: &[ColSpec],
    plans: &[FtsSourcePlan],
) -> Result<(), Error> {
    for fp in plans.iter() {
        if !fp.bm25_args.is_empty() {
            let col_idx = find_source_slot(cols, fp.source_idx, Visibility::Internal)?;
            for &arg in fp.bm25_args.iter() {
                q.exprs[arg.raw as usize].kind = ExprKind::Col(col_idx);
            }
        }
        if !fp.bm25_collated_args.is_empty() {
            let rowid_idx = find_source_slot(cols, fp.source_idx, Visibility::Rowid)?;
            for &arg in fp.bm25_collated_args.iter() {
                q.exprs[arg.raw as usize].kind = ExprKind::Col(rowid_idx);
            }
        }
    }
    Ok(())
}

pub fn fts_append_bm25_col(rel: &mut Relation, ncols: u64) {
    let mut col = result_column(Str::new(), Affinity::None, Collation::Binary, ncols + 1);
    col.visibility = Visibility::Internal;
    rel.cols.push(col);
    rel.set_coll.push(None);
    rel.in_coll.push(Collation::Binary);
}

pub fn fts_attach_empty_bm25(rel: &mut Relation, base_retained: u64) -> Result<(), Error> {
    let mut live = base_retained;
    charge(&mut live, rel.retained)?;
    for ri in 0..rel.rows.len() as u64 {
        charge(&mut live, 32)?;
        charge(&mut rel.retained, 32)?;
        rel.rows[ri as usize].bytes += 32;
        rel.rows[ri as usize].vals.push(OwnedVal::Blob(Vec::new()));
    }
    Ok(())
}

pub fn compact_phrase_hits(
    hits: &[FtsTokenHit],
    keep_ids: &[i64],
    ncols: u64,
    repeats: u64,
    retained: &mut u64,
) -> Result<Bm25Phrase, Error> {
    charge(retained, checked_mul_retained(keep_ids.len() as u64, 24)?)?;
    let mut docs = Vec::with_capacity(keep_ids.len());
    let mut counts: Vec<Bm25ColumnCount> = Vec::new();
    let mut hi: u64 = 0;
    let mut ki: u64 = 0;
    while hi < hits.len() as u64 && ki < keep_ids.len() as u64 {
        let rid = hits[hi as usize].rowid;
        if rid < keep_ids[ki as usize] {
            hi += 1;
            continue;
        }
        if rid > keep_ids[ki as usize] {
            ki += 1;
            continue;
        }
        let start = counts.len() as u64;
        let positions = &hits[hi as usize].positions;
        let mut pi: u64 = 0;
        while pi < positions.len() as u64 {
            let column = positions[pi as usize] >> 32;
            if column >= ncols {
                return Err(Error::Corrupt);
            }
            let mut count: u64 = 1;
            pi += 1;
            while pi < positions.len() as u64 && (positions[pi as usize] >> 32) == column {
                count += 1;
                pi += 1;
            }
            charge(retained, 16)?;
            counts.push(Bm25ColumnCount {
                count,
                column: column as u32,
            });
        }
        docs.push(Bm25Document {
            rowid: rid,
            start,
            end: counts.len() as u64,
        });
        hi += 1;
        ki += 1;
    }
    Ok(Bm25Phrase {
        n_hit: hits.len() as u64,
        repeats,
        docs,
        counts,
    })
}

pub fn checked_add_corrupt(a: u64, b: u64) -> Result<u64, Error> {
    a.checked_add(b).ok_or(Error::Corrupt)
}

pub fn read_bm25_varint(raw: &[u8], at: u64) -> Result<(u64, u64), Error> {
    if at >= raw.len() as u64 {
        return Err(Error::Corrupt);
    }
    varint(raw, at)
}

pub fn read_doc_tokens(
    p: &mut Pager,
    sh: &FtsShadows,
    ft: &FtsTable,
    rowid: i64,
    d: &mut Decode,
) -> Result<u64, Error> {
    let sz_raw = if matches!(ft.content, FtsContent::ContentlessDelete) {
        let Some((sz, _)) = fts_get_docsize_cd(p, &sh.docsize, rowid, d)? else {
            return Err(Error::Corrupt);
        };
        sz
    } else {
        let Some(sz) = fts_get_blob(p, &sh.docsize, rowid, d)? else {
            return Err(Error::Corrupt);
        };
        sz
    };
    let b = &sz_raw;
    let mut at: u64 = 0;
    let mut total: u64 = 0;
    for _ in 0..ft.cols.len() as u64 {
        let (len_v, next) = read_bm25_varint(b, at)?;
        total = checked_add_corrupt(total, len_v)?;
        at = next;
    }
    if at != b.len() as u64 {
        return Err(Error::Corrupt);
    }
    Ok(total)
}

pub fn find_bm25_doc(docs: &[Bm25Document], rowid: i64) -> Option<Bm25Document> {
    let mut lo: u64 = 0;
    let mut hi = docs.len() as u64;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if docs[mid as usize].rowid < rowid {
            lo = mid + 1;
        } else if docs[mid as usize].rowid > rowid {
            hi = mid;
        } else {
            return Some(docs[mid as usize]);
        }
    }
    None
}

/// Append one encoded BM25 stats blob per surviving row of `rel`.
/// Layout: `norm: f64 LE`, `n_phrases: varint`, then for each phrase
/// `idf: f64 LE`, `repeats: varint`, `n_pairs: varint`, and `n_pairs`
/// `(column: varint, count: varint)` entries with `count > 0`.
pub fn fts_attach_bm25_col(
    p: &mut Pager,
    s: &Schema,
    ft: &FtsTable,
    bm: &Bm25Index,
    base_retained: u64,
    rel: &mut Relation,
) -> Result<(), Error> {
    if rel.rows.is_empty() {
        return Ok(());
    }
    let mut live = base_retained;
    charge(&mut live, rel.retained)?;
    let sh = fts_open_shadows_read(p, s, ft)?;
    let mut d = decode_new();
    let avg = fts_read_avg(p, &sh, ft.cols.len() as u64, &mut d)?;
    let mut total_tokens: u64 = 0;
    for &sum in avg.sums.iter() {
        total_tokens = checked_add_corrupt(total_tokens, sum)?;
    }
    if avg.n_row == 0 || total_tokens == 0 {
        return Err(Error::Corrupt);
    }
    charge(&mut live, checked_mul_retained(bm.phrases.len() as u64, 8)?)?;
    let mut idfs = Vec::with_capacity(bm.phrases.len());
    for ph in bm.phrases.iter() {
        if ph.n_hit == 0 || ph.n_hit > avg.n_row {
            return Err(Error::Corrupt);
        }
        let raw_idf = (((avg.n_row - ph.n_hit) as f64 + 0.5) / (ph.n_hit as f64 + 0.5)).ln();
        idfs.push(if raw_idf <= 0.0 {
            BM25_MIN_IDF
        } else {
            raw_idf
        });
    }
    let avgdl = total_tokens as f64 / avg.n_row as f64;
    let mut out = Bytes::new();
    for ri in 0..rel.rows.len() as u64 {
        let OwnedVal::Int(rid) = &rel.rows[ri as usize].vals[0] else {
            return Err(Error::Corrupt);
        };
        let doc_tokens = read_doc_tokens(p, &sh, ft, *rid, &mut d)?;
        let norm = BM25_K1 * (1.0 - BM25_B + BM25_B * doc_tokens as f64 / avgdl);
        if out.capacity() > 4_096 {
            out = Bytes::new();
        } else {
            out.clear();
        }
        let mut scratch_cap = live;
        charge(&mut scratch_cap, 8 + BM25_MAX_VARINT_BYTES)?;
        out.push_bytes(&norm.to_bits().to_le_bytes());
        put_varint(&mut out, bm.phrases.len() as u64);
        for pi in 0..bm.phrases.len() as u64 {
            let ph = &bm.phrases[pi as usize];
            let Some(doc) = find_bm25_doc(&ph.docs, *rid) else {
                return Err(Error::Corrupt);
            };
            let pair_count = doc.end - doc.start;
            let phrase_bound = 8 + 2 * BM25_MAX_VARINT_BYTES;
            charge(&mut scratch_cap, phrase_bound)?;
            charge(
                &mut scratch_cap,
                checked_mul_retained(pair_count, 2 * BM25_MAX_VARINT_BYTES)?,
            )?;
            out.push_bytes(&idfs[pi as usize].to_bits().to_le_bytes());
            put_varint(&mut out, ph.repeats);
            put_varint(&mut out, pair_count);
            for ci in doc.start..doc.end {
                let entry = ph.counts[ci as usize];
                put_varint(&mut out, entry.column as u64);
                put_varint(&mut out, entry.count);
            }
        }
        let mut add: u64 = 32;
        charge(&mut add, out.len() as u64)?;
        let mut copy_live = live;
        charge(&mut copy_live, add)?;
        charge(&mut copy_live, out.capacity() as u64)?;
        charge(&mut live, add)?;
        charge(&mut rel.retained, add)?;
        let blob = own_bytes(&out);
        rel.rows[ri as usize].bytes += add;
        rel.rows[ri as usize].vals.push(OwnedVal::Blob(blob));
    }
    Ok(())
}

/// Evaluate an unlowered `bm25(...)` call: evaluate arguments first so operand
/// errors (such as a missing external-content row) surface, then fail `Sql`.
pub fn eval_unlowered_bm25(
    q: &Query,
    row: &RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    for k in 0..args.len() as u64 {
        let _ = arg_at(q, row, args, k, tmp)?;
    }
    Err(Error::Sql(0))
}

/// Evaluate a lowered internal `CoreFn.FtsBm25(stats_blob, w0, w1, ...)` call.
pub fn eval_fts_bm25(
    q: &Query,
    row: &RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    if args.is_empty() {
        return Err(Error::Corrupt);
    }
    let mut inline_weights = [1.0; 8];
    let mut extra_weights: Vec<f64> = Vec::new();
    let n_weights = args.len() as u64 - 1;
    for k in 0..n_weights {
        let wv = arg_at(q, row, args, k + 1, tmp)?;
        let w = real_of(numeric(wv, row.buf(q, tmp)));
        if k < BM25_INLINE_WEIGHTS {
            inline_weights[k as usize] = w;
        } else {
            extra_weights.push(w);
        }
    }
    let stats = arg_at(q, row, args, 0, tmp)?;
    if matches!(stats, Val::Null) {
        return Err(Error::Sql(0));
    }
    if !matches!(
        stats,
        Val::Blob { .. } | Val::LitBlob { .. } | Val::AggBlob { .. }
    ) {
        return Err(Error::Corrupt);
    }
    let raw = val_bytes(stats, row.buf(q, tmp));
    if raw.is_empty() {
        return Ok(Val::Real(0.0));
    }
    if raw.len() < 8 {
        return Err(Error::Corrupt);
    }
    let norm = f64::from_bits(load_u64_le(raw, 0));
    let (n_phrases, mut at) = read_bm25_varint(raw, 8)?;
    let mut score: f64 = 0.0;
    for _ in 0..n_phrases {
        if raw.len() as u64 - at < 8 {
            return Err(Error::Corrupt);
        }
        let idf = f64::from_bits(load_u64_le(raw, at));
        let (repeats, at1) = read_bm25_varint(raw, at + 8)?;
        let (n_pairs, at2) = read_bm25_varint(raw, at1)?;
        at = at2;
        let mut freq: f64 = 0.0;
        for _ in 0..n_pairs {
            let (col, at3) = read_bm25_varint(raw, at)?;
            let (count, at4) = read_bm25_varint(raw, at3)?;
            at = at4;
            let weight = if col < n_weights {
                if col < BM25_INLINE_WEIGHTS {
                    inline_weights[col as usize]
                } else {
                    extra_weights[(col - BM25_INLINE_WEIGHTS) as usize]
                }
            } else {
                1.0
            };
            freq += weight * count as f64;
        }
        if freq != 0.0 {
            let numerator = freq * (BM25_K1 + 1.0);
            let denominator = freq + norm;
            let ratio = if denominator == 0.0 {
                if numerator > 0.0 {
                    f64::INFINITY
                } else if numerator < 0.0 {
                    -f64::INFINITY
                } else {
                    f64::NAN
                }
            } else {
                numerator / denominator
            };
            let term = idf * ratio;
            score += if repeats == 1 {
                term
            } else {
                term * repeats as f64
            };
        }
    }
    if at != raw.len() as u64 {
        return Err(Error::Corrupt);
    }
    Ok(number_result(if score == 0.0 { 0.0 } else { -score }))
}
