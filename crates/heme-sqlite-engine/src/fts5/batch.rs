use crate::*;

// Approximate encoded size: a rowid delta and poslist length per posting,
// position bytes, and the term and its header once per segment. Also bound
// dictionary growth for all-distinct inputs. Spill only between documents.
pub const FTS_BATCH_BYTES: u64 = 1_048_576;

#[derive(Debug)]
pub struct FtsSetup {
    pub sh: FtsShadows,
    pub cfg: FtsConfig,
}

#[derive(Debug)]
pub struct FtsBatch {
    pub slot: u64,
    pub setup: Option<Box<FtsSetup>>,
    pub avg: FtsAvg,
    pub terms: FtsTerms,
    pub bytes: u64,
}

#[derive(Debug)]
pub struct FtsMark {
    pub bytes: u64,
    pub keys: u64,
    pub posts: u64,
    pub avg: FtsAvg,
}

/// Only DML with a rollback mark can activate deferred posting writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FtsBatchPhase {
    Off,
    Eligible,
    Active,
}

#[derive(Clone, Copy)]
pub enum FtsBatchKind {
    Insert,
    Delete,
}

impl Default for FtsBatch {
    fn default() -> Self {
        Self {
            slot: 0,
            setup: None,
            bytes: 0,
            avg: FtsAvg {
                n_row: 0,
                sums: Vec::new(),
            },
            terms: FtsTerms {
                ids: SecureMap::with_key(default_hash_key()),
                posts: Vec::new(),
                positions: Bytes::new(),
                delete: false,
            },
        }
    }
}

/// A statement appends directly to prior. If it spills, hold the first
/// batch until the pager releases the statement mark. Only that batch can
/// include rows accepted before this statement.
#[derive(Debug)]
pub struct FtsPending {
    pub prior: FtsBatch,
    pub mark: Option<FtsMark>,
    pub saved: Option<Box<FtsBatch>>,
    pub batch: FtsBatchPhase,
}

pub fn fts_write_batch(
    p: &mut Pager,
    cat: &Catalog,
    b: &FtsBatch,
    facts: &mut Evidence,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    if b.bytes == 0 {
        return Ok(());
    }
    let Some(ctx_box) = &b.setup else {
        return Err(Error::Corrupt);
    };
    let ctx = &**ctx_box;
    let before = p.mutation;
    fts_write_avg(p, &ctx.sh, &b.avg, tmp)?;
    fts_append_terms(p, &ctx.sh, ctx.cfg, &b.terms, tmp)?;
    fts_advance_facts(cat, &ctx.sh, before, p.mutation, facts);
    Ok(())
}

pub fn fts_spill(
    p: &mut Pager,
    cat: &Catalog,
    f: &mut FtsPending,
    facts: &mut Evidence,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    fts_write_batch(p, cat, &f.prior, facts, tmp)?;
    if f.saved.is_none()
        && let Some(m) = &f.mark
        && m.bytes != 0
    {
        f.saved = Some(Box::new(std::mem::take(&mut f.prior)));
    } else {
        f.prior = FtsBatch::default();
    }
    Ok(())
}

// Direct inserts reject duplicate rowids; content removal prevents duplicate
// deletes. Commands, updates, triggers and V2 origin accounting stay eager.
pub fn fts_batch_slot(cat: &Catalog, prog: &Program) -> Result<Option<u64>, Error> {
    if let ProgramBody::Delete(m) = &prog.body {
        let ChangeTarget::Virtual(id) = m.target else {
            return Ok(None);
        };
        if m.returning.is_some() || matches!(m.policy, Some(pol) if pol != ConflictPolicy::Abort) {
            return Ok(None);
        }
        let slot = fts_slot(cat, id)?;
        return Ok(
            matches!(cat.schema.fts[slot as usize].content, FtsContent::Normal).then_some(slot),
        );
    }
    let ProgramBody::Insert(ins) = &prog.body else {
        return Ok(None);
    };
    let ChangeTarget::Virtual(id) = ins.target else {
        return Ok(None);
    };
    if !matches!(ins.input, InsertSource::Values | InsertSource::Select(_))
        || ins.policy.is_some()
        || ins.returning.is_some()
        || ins.upsert.is_some()
    {
        return Ok(None);
    }
    let slot = fts_slot(cat, id)?;
    let ft = &cat.schema.fts[slot as usize];
    if matches!(ft.content, FtsContent::ContentlessDelete) {
        return Ok(None);
    }
    for &dest in ins.targets.iter() {
        if let Target::Column(ci) = dest
            && ci.raw as u64 >= ft.cols.len() as u64
        {
            return Ok(None);
        }
    }
    Ok(Some(slot))
}

pub fn fts_begin_dml(
    p: &mut Pager,
    cat: &Catalog,
    prog: &Program,
    f: &mut FtsPending,
    facts: &mut Evidence,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let slot = if f.batch == FtsBatchPhase::Eligible {
        fts_batch_slot(cat, prog)?
    } else {
        None
    };
    f.batch = if slot.is_some() {
        FtsBatchPhase::Active
    } else {
        FtsBatchPhase::Off
    };
    if f.batch != FtsBatchPhase::Active && f.prior.bytes == 0 {
        return Ok(());
    }
    f.mark = Some(FtsMark {
        bytes: f.prior.bytes,
        keys: f.prior.terms.ids.len(),
        posts: f.prior.terms.posts.len() as u64,
        avg: f.prior.avg.clone(),
    });
    // SELECT and DELETE materialize their input before the write loop.
    let reads_db = match &prog.body {
        ProgramBody::Insert(ins) => matches!(ins.input, InsertSource::Select(_)),
        ProgramBody::Delete(_) => true,
        _ => false,
    };
    if !reads_db && slot == Some(f.prior.slot) && !f.prior.terms.delete {
        return Ok(());
    }
    if f.prior.bytes != 0 {
        fts_spill(p, cat, f, facts, tmp)?;
    };
    Ok(())
}

#[inline(always)]
pub fn fts_finish_statement(f: &mut FtsPending, accept: bool) {
    f.batch = FtsBatchPhase::Off;
    // A compile failure can cancel a statement before fts_begin_dml.
    if f.mark.is_none() {
        return;
    }
    if accept {
        fts_accept_mark(f);
    } else {
        fts_rollback_mark(f);
    }
}

#[inline(never)]
fn fts_accept_mark(f: &mut FtsPending) {
    f.mark = None;
    f.saved = None;
}

#[cold]
fn fts_rollback_mark(f: &mut FtsPending) {
    let Some(m) = f.mark.take() else {
        return;
    };
    if m.bytes == 0 {
        f.prior = FtsBatch::default();
        return;
    }
    if let Some(old) = f.saved.take() {
        f.prior = *old;
    }
    f.prior.avg = m.avg;
    f.prior.bytes = m.bytes;
    f.prior.terms.posts.truncate(m.posts as usize);
    let end = if m.posts == 0 {
        0u64
    } else {
        f.prior.terms.posts[(m.posts - 1) as usize].end as u64
    };
    f.prior.terms.positions.truncate(end as usize);
    // SecureMap moves its last entry on removal. Pop in reverse so the
    // retained postings keep the same dense term IDs.
    while f.prior.terms.ids.len() > m.keys {
        let last = f.prior.terms.ids.len() - 1;
        let key = f.prior.terms.ids.keys[last as usize].clone();
        let _ = f.prior.terms.ids.remove(&key);
    }
}

/// Materialize before a read, schema change or control boundary. A failed
/// flush rolls back only its own pages and leaves the batch retryable.
#[inline(always)]
pub fn fts_flush(s: &mut Session) -> Result<(), Error> {
    if s.work.fts.prior.bytes == 0 {
        return Ok(());
    }
    fts_flush_slow(s)
}

#[cold]
fn fts_flush_slow(s: &mut Session) -> Result<(), Error> {
    let boundary = WriteBoundary::Nested(mark_session(s, LevelName::Statement)?);
    let result = 'try_1: {
        let Some(cat) = &s.catalog else {
            break 'try_1 Err(Error::Corrupt);
        };
        match fts_write_batch(
            &mut s.pager,
            cat,
            &s.work.fts.prior,
            &mut s.facts,
            &mut s.tree,
        ) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }
        Ok(())
    };
    if let Err(e) = result {
        cancel_statement(s, boundary)?;
        return Err(e);
    }
    accept_statement(s, boundary)?;
    s.work.fts.prior = FtsBatch::default();
    Ok(())
}
