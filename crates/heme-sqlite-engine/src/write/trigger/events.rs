use crate::*;

#[derive(Clone, Copy, Debug)]
pub struct CallBudget {
    pub frames: u32,
    pub work: u64,
    pub bytes: u64,
}

#[derive(Debug)]
pub struct ScopedRows {
    pub spool: Spool,
    pub count: u64,
    pub width: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowVerb {
    Insert,
    Update,
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FireAt {
    Before,
    After,
    Instead,
}

#[derive(Debug)]
pub struct EventFrame {
    pub target: ObjectRef,
    pub verb: RowVerb,
    pub assigned: Vec<Target>,
    pub old: Option<WriteRow>,
    pub new: Option<WriteRow>,
    pub caller: Option<ObjectRef>,
    pub mentioned: Vec<Str>,
    pub automatic: bool,
    pub silent: bool,
    pub internal: bool,
}

#[derive(Debug)]
pub enum RaiseAction {
    Ignore,
    Fail(Str),
    Abort(Str),
    Rollback(Str),
}

#[derive(Debug)]
pub enum TriggerFlow {
    Continue,
    Raise(RaiseAction),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventStage {
    Before,
    Check,
    Apply,
    Actions,
    After,
    Done,
}

#[derive(Debug)]
pub struct EventResume {
    pub event: EventFrame,
    pub stage: EventStage,
    pub command: u32,
    pub floor: u64,
    pub jobs: ScopedRows,
    pub retained: u64,
    pub mode: Option<ConflictPolicy>,
    pub cursor: Option<TriggerCursor>,
    pub single_done: bool,
    pub firing: Option<ObjectRef>,
    pub peer: u64,
    pub called: bool,
    pub checked_keys: u32,
    pub protected: bool,
    pub trigger_outer_sql: Option<SqlState>,
    pub action_rule: Option<RuleKey>,
    pub action_rows: u64,
}

#[derive(Debug)]
pub struct TriggerStack {
    pub active: Vec<ObjectRef>,
    pub frames: Vec<EventResume>,
    pub command_rows: Vec<i64>,
    pub budget: CallBudget,
}

pub fn needs_events(cat: &Catalog, state: &RuleState, table: TableId) -> bool {
    let Some(objects) = &cat.objects else {
        return false;
    };
    if !objects.triggers.is_empty() {
        for rule in objects.triggers.iter() {
            if name_eq(&rule.owner, &cat.schema.tables[table.raw as usize].name) {
                return true;
            }
        }
    }
    if !state.foreign_keys {
        return false;
    }
    for rule in objects.references.iter() {
        if rule.owner == table || matches!(&rule.resolved, Some(key) if key.table == table) {
            return true;
        }
    }
    false
}

pub fn row_event(
    target: ObjectRef,
    change: RowChange,
    assigned: Vec<Target>,
    caller: Option<ObjectRef>,
) -> EventFrame {
    match change {
        RowChange::Insert(r) => EventFrame {
            target,
            verb: RowVerb::Insert,
            old: None,
            new: Some(r),
            assigned,
            caller,
            mentioned: Vec::new(),
            automatic: false,
            silent: false,
            internal: false,
        },
        RowChange::Delete(r) => EventFrame {
            target,
            verb: RowVerb::Delete,
            old: Some(r),
            new: None,
            assigned,
            caller,
            mentioned: Vec::new(),
            automatic: false,
            silent: false,
            internal: false,
        },
        RowChange::Update(a, b) => EventFrame {
            target,
            verb: RowVerb::Update,
            old: Some(a),
            new: Some(b),
            assigned,
            caller,
            mentioned: Vec::new(),
            automatic: false,
            silent: false,
            internal: false,
        },
    }
}

pub fn event_change(event: &mut EventFrame) -> Result<RowChange, Error> {
    let old = event.old.take();
    let next = event.new.take();
    if event.verb == RowVerb::Insert {
        let Some(b) = next else {
            return Err(Error::Corrupt);
        };
        return Ok(RowChange::Insert(b));
    }
    let Some(a) = old else {
        return Err(Error::Corrupt);
    };
    if event.verb == RowVerb::Delete {
        return Ok(RowChange::Delete(a));
    }
    let Some(b) = next else {
        return Err(Error::Corrupt);
    };
    Ok(RowChange::Update(a, b))
}

pub fn restore_event(event: &mut EventFrame, change: RowChange) {
    match change {
        RowChange::Insert(r) => {
            event.new = Some(r);
        }
        RowChange::Delete(r) => {
            event.old = Some(r);
        }
        RowChange::Update(a, b) => {
            event.old = Some(a);
            event.new = Some(b);
        }
    }
}

pub fn event_bytes(row: &WriteRow) -> u64 {
    let mut n = row.vals.len() as u64 * 64;
    for val in row.vals.iter() {
        n += binding_bytes(val);
    }
    n
}

pub fn frame_size(event: &EventFrame) -> u64 {
    let mut retained = 1536 + event.assigned.len() as u64 * 16;
    for name in event.mentioned.iter() {
        retained += 32 + name.len() as u64;
    }
    if let Some(a) = &event.old {
        retained += event_bytes(a);
    }
    if let Some(b) = &event.new {
        retained += event_bytes(b);
    }
    retained
}

pub fn push_event(
    stack: &mut TriggerStack,
    event: EventFrame,
    mode: Option<ConflictPolicy>,
    floor: u64,
) -> Result<(), Error> {
    // A self-referencing cascade also invokes the final empty child scan.
    if stack.budget.frames > 1000 {
        return Err(Error::Sql(0));
    }
    let retained = frame_size(&event);
    charge(&mut stack.budget.bytes, retained)?;
    stack.budget.frames += 1;
    let jobs = ScopedRows {
        spool: spool_new(),
        width: 4,
        count: 0,
    };
    stack.frames.push(EventResume {
        event,
        stage: EventStage::Before,
        command: 0,
        floor,
        jobs,
        retained,
        mode,
        cursor: None,
        single_done: false,
        firing: None,
        peer: 0,
        called: false,
        checked_keys: 0,
        protected: false,
        trigger_outer_sql: None,
        action_rule: None,
        action_rows: 0,
    });
    Ok(())
}

pub fn collect_event(
    p: &mut Pager,
    cat: &Catalog,
    state: &RuleState,
    facts: &mut Evidence,
    tmp: &mut TreeWork,
    frame: &mut EventResume,
    budget: &mut CallBudget,
) -> Result<(), Error> {
    if !state.foreign_keys || frame.event.verb == RowVerb::Insert {
        return Ok(());
    }
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    for rule in objects.references.iter() {
        if let Some(key) = &rule.resolved
            && table_object(cat, key.table)? == frame.event.target
            && !matches!(
                reference_action_for(frame.event.verb, rule),
                RefAction::NoAction | RefAction::Restrict
            )
            && budget.frames > 1000
        {
            return Err(Error::Sql(0));
        }
        let before = frame.jobs.count;
        collect_actions(p, cat, &frame.event, rule, facts, tmp, &mut frame.jobs)?;
        if frame.jobs.count != before
            && !state.defer_all
            && reference_action_for(frame.event.verb, rule) == RefAction::Restrict
        {
            fail_constraint(p, EXT_CONSTRAINT_FOREIGNKEY)?;
        }
    }
    let memory = spool_retained(&frame.jobs.spool);
    charge(&mut budget.bytes, memory)?;
    frame.retained += memory;
    Ok(())
}

/// A BEFORE program may have changed the target. Never edit secondary
/// keys using an image which no longer owns them. Keep the simultaneously
/// evaluated SET values, but refresh all other columns from the live row.
pub fn refresh_event(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    frame: &mut EventResume,
    d: &mut Decode,
) -> Result<bool, Error> {
    if frame.event.verb == RowVerb::Insert {
        return Ok(true);
    }
    let Some(old) = &frame.event.old else {
        return Err(Error::Corrupt);
    };
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    let key = child_locator(primary, old)?;
    let Some(live) = current_child(p, cat, table, &key, d)? else {
        return Ok(false);
    };
    // Once replacement starts, the proposed row (including defaults) is
    // frozen. Refresh the physical before-image, not the proposal.
    if frame.checked_keys != 0 {
        frame.event.old = Some(live);
        return Ok(true);
    }
    let t = &cat.schema.tables[table.raw as usize];
    let pending = frame.event.new.take();
    if let Some(mut next) = pending {
        for i in 0..t.cols.len() as u64 {
            if !assigned_field(t, &frame.event.assigned, ColumnId { raw: i as u32 }) {
                next.vals[i as usize] = live.vals[i as usize].clone();
            }
        }
        frame.event.new = Some(next);
    }
    frame.event.old = Some(live);
    Ok(true)
}

pub fn prepare_effect(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    frame: &mut EventResume,
    d: &mut Decode,
    budget: &mut CallBudget,
) -> Result<(), Error> {
    if frame.called && !refresh_event(p, cat, table, frame, d)? {
        frame.stage = EventStage::Done;
        return Ok(());
    }
    frame.stage = EventStage::Check;
    let pending = frame.event.new.take();
    let Some(mut next) = pending else {
        return Ok(());
    };
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    let mut seq_cache: SeqCache = SeqCache::Unknown;
    if frame.event.automatic {
        if t.autoincrement.is_some() {
            next.id = autoinc_next_cached(
                p,
                cat,
                &t.name,
                &cat.trees[rules.primary.raw as usize],
                &mut seq_cache,
            )?;
        } else {
            next.id = mu_next_id(p, &cat.trees[rules.primary.raw as usize], &t.name, d)?;
        }
        if let Some(ci) = t.rowid_alias {
            next.vals[ci as usize] = OwnedVal::Int(next.id);
        }
    }
    if frame.event.verb == RowVerb::Insert
        && t.autoincrement.is_some()
        && frame.mode != Some(ConflictPolicy::Fail)
    {
        seq_advance_cached(p, cat, &t.name, next.id, &mut seq_cache)?;
    }
    let check_budget = p.stepped || frame.event.caller.is_some() || !rules.defaults.is_empty();
    if frame.mode == Some(ConflictPolicy::Replace) {
        let defaults = trigger_table_defaults(t, p.sql.now_ns)?;
        let mut dtmp = Bytes::new();
        let mut data: u64 = 0;
        for i in 0..next.vals.len() as u64 {
            if t.cols[i as usize].generated {
                next.vals[i as usize] = OwnedVal::Null;
            } else if check_budget {
                charge_buffered(&mut data, &next.vals[i as usize])?;
            }
        }
        for i in 0..next.vals.len() as u64 {
            if rules.required[i as usize] && matches!(next.vals[i as usize], OwnedVal::Null) {
                let mut col_data: u64 = if check_budget { data } else { 0 };
                let val = eval_col_default(
                    t,
                    rules,
                    &defaults,
                    i,
                    live_sql(p),
                    &mut dtmp,
                    &mut col_data,
                )?;
                if check_budget {
                    data = col_data;
                }
                next.vals[i as usize] = val;
            }
        }
    }
    if !t.generated_order.is_empty() {
        let mut gtmp = Bytes::new();
        compute_generated_row(t, &mut next, &mut gtmp, live_sql(p))?;
    }
    if check_budget {
        write_budget(cat, rules, &next, IndexSet::All)?;
    }
    frame.event.new = Some(next);
    recount_event(frame, budget)
}

pub fn recount_event(frame: &mut EventResume, budget: &mut CallBudget) -> Result<(), Error> {
    let size = frame_size(&frame.event);
    budget.bytes -= frame.retained;
    charge(&mut budget.bytes, size)?;
    frame.retained = size;
    Ok(())
}

/// IGNORE skips the row, FAIL retains the completed prefix, ROLLBACK
/// unwinds the transaction. DO NOTHING and false DO UPDATE predicates
/// do not represent constraint failures and never call this function.
pub fn reject_effect(p: &mut Pager, mode: Option<ConflictPolicy>) -> Result<TriggerFlow, Error> {
    if mode == Some(ConflictPolicy::Ignore) {
        p.err_ext = 0;
        return Ok(TriggerFlow::Continue);
    }
    if mode == Some(ConflictPolicy::Fail) {
        return Ok(TriggerFlow::Raise(RaiseAction::Fail(Str::new())));
    }
    if mode == Some(ConflictPolicy::Rollback) {
        return Ok(TriggerFlow::Raise(RaiseAction::Rollback(Str::new())));
    }
    if p.err_ext == 0 {
        p.err_ext = EXT_CONSTRAINT_UNIQUE;
    }
    Err(Error::Constraint)
}

/// The position guard belongs to a recursive victim DELETE program. Foreign
/// key actions alone do not reserve the UPDATE cursor. Match the program
/// before evaluating WHEN, just as the trigger scheduler does.
pub fn replacement_guard(cat: &Catalog, target: ObjectRef) -> bool {
    let Some(objects) = &cat.objects else {
        return false;
    };
    for rule in objects.triggers.iter() {
        if fires_for(rule, target, RowVerb::Delete, &[]) {
            return true;
        }
    }
    false
}

/// REPLACE on UPDATE is only safe with a scheduler that consumes and
/// revalidates each victim. The public check/apply pair keeps refusing it.
pub fn check_effect(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    facts: &Evidence,
    recursive: bool,
    frame: &mut EventResume,
    work: &mut StatementWork,
) -> Result<Decision, Error> {
    // Ask only for a row decision. An error (including STRICT conversion,
    // bad rowid, I/O or a broken index) is never a policy-controlled skip.
    let mode = if statement_policy(frame.mode) {
        Conflict::Ignore
    } else {
        row_policy(frame.mode)
    };
    if frame.event.verb != RowVerb::Delete && mode == Conflict::Replace {
        if p.schema_epoch != cat.epoch {
            return Err(Error::Corrupt);
        }
        let Some(row) = &frame.event.new else {
            return Err(Error::Corrupt);
        };
        work.conflicts.clear();
        let rules = &cat.tables[table.raw as usize];
        let rej = {
            let sql = live_sql(p);
            mu_accepts(p, &cat.schema.tables[table.raw as usize], rules, row, sql)
        }?;
        if rej != 0 {
            fail_constraint(p, rej)?;
        }
        let primary = &cat.trees[rules.primary.raw as usize];
        let old = if let Some(before) = &frame.event.old {
            mu_locator(primary, before, &mut work.key_buf.bytes)?;
            Some(mu_key(primary, &work.key_buf.bytes)?)
        } else {
            None
        };
        let mut hits: Vec<UniqueHit> = Vec::new();
        let mut d = decode_new();
        // The same primary/secondary sequence as UPSERT, including the
        // physical PK's position in a WITHOUT ROWID table. Consume just
        // the first victim: a nested write can invalidate all later hits.
        let order = unique_order(cat, table);
        probe_uniques(p, cat, table, &order, row, old, facts, &mut d, &mut hits)?;
        if !hits.is_empty() {
            hits.reverse();
            let hit = hits.pop().ok_or(NotFound {}).map_err(|_| Error::Corrupt)?;
            // A DELETE program can introduce a new conflict on a key
            // already processed. This is a failed recheck, not permission
            // to start another chain of replacements on the same key.
            let mut pos = 0u64;
            while pos < order.len() as u64 && order[pos as usize] != hit.tree {
                pos += 1;
            }
            if pos == order.len() as u64 {
                return Err(Error::Corrupt);
            }
            if pos < frame.checked_keys as u64 {
                fail_constraint(
                    p,
                    key_conflict_ext(cat, table, &cat.trees[hit.tree.raw as usize]),
                )?;
            }
            frame.checked_keys = (pos + 1) as u32;
            frame.protected = frame.event.verb == RowVerb::Update
                && !matches!(cat.trees[hit.tree.raw as usize].kind, TreeKind::Rowids(_))
                && recursive
                && replacement_guard(cat, frame.event.target);
            work.conflicts.push(hit.victim);
        }
        return Ok(Decision::Apply);
    }
    let change = event_change(&mut frame.event)?;
    let decision = check_change(p, cat, table, IndexSet::All, facts, &change, mode, work)?;
    restore_event(&mut frame.event, change);
    Ok(decision)
}

pub fn stage_effect(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    work: &mut StatementWork,
    frame: &mut EventResume,
    returning: &Option<Query>,
    header: bool,
    out: &mut Output,
) -> Result<(), Error> {
    if returning.is_some()
        && frame.event.verb == RowVerb::Insert
        && let Some(row) = &frame.event.new
    {
        note_live_last(p, &cat.schema.tables[table.raw as usize], row.id);
    }
    event_result(
        p,
        &cat.schema.tables[table.raw as usize],
        work,
        frame,
        returning,
        header,
        out,
    )
}

pub fn event_result(
    p: &mut Pager,
    t: &Table,
    work: &mut StatementWork,
    frame: &mut EventResume,
    returning: &Option<Query>,
    header: bool,
    out: &mut Output,
) -> Result<(), Error> {
    if let Some(q) = returning {
        if header && work.affected == 0 && work.view_rows == 0 {
            put_header(q, out)?;
        }
        if let Some(row) = &frame.event.new {
            {
                let sql = live_sql(p);
                mu_return(&mut p.work, t, q, row, &mut work.val_buf.bytes, out, sql)
            }?;
        } else {
            let Some(row) = &frame.event.old else {
                return Err(Error::Corrupt);
            };
            {
                let sql = live_sql(p);
                mu_return(&mut p.work, t, q, row, &mut work.val_buf.bytes, out, sql)
            }?;
        }
        // Nested scratch is allocated strictly above this output prefix.
        frame.floor = p.work.spool_top;
    };
    Ok(())
}

/// Record obligations before entering a cascade when explicit programs
/// can interrupt it. IGNORE may skip one child, FAIL may stop the whole
/// queue. The ordinary child effect pays or transfers each obligation.
pub fn guard_actions(
    p: &mut Pager,
    cat: &Catalog,
    facts: &Evidence,
    state: &mut RuleState,
    frame: &mut EventResume,
    d: &mut Decode,
) -> Result<(), Error> {
    if frame.jobs.count == 0 {
        return Ok(());
    }
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    if objects.triggers.is_empty() {
        return Ok(());
    }
    let count = frame.jobs.count;
    while let Some(job) = next_action(p, cat, &mut frame.jobs)? {
        let rule = rule_by_key(objects, job.rule)?;
        let Some(child) = current_child(p, cat, rule.owner, &job.child, d)? else {
            continue;
        };
        if foreign_missing(p, cat, rule, &child, facts, d, true)? {
            let overridden = state.defer_all && rule.timing == RefTime::Immediate;
            let immediate = !state.defer_all && rule.timing == RefTime::Immediate;
            let missing = Violation {
                rule: job.rule,
                child: job.child,
                overridden,
            };
            open_debt(&mut state.log, missing, immediate)?;
        }
    }
    frame.jobs.spool.pos = 0;
    frame.jobs.count = count;
    Ok(())
}

pub fn depart_event(stack: &mut TriggerStack, frame: &EventResume) {
    stack.budget.frames -= 1;
    stack.budget.bytes -= frame.retained;
}

pub fn record_nested_changes(p: &mut Pager, work: &mut StatementWork, n: u64) {
    if n == 0 {
        return;
    }
    work.nested_total += n;
    if let Some(live) = p.live_sql {
        let mut st = live;
        st.total_changes += n as i64;
        p.live_sql = Some(st);
    }
}

pub fn flush_action_changes(p: &mut Pager, work: &mut StatementWork, frame: &mut EventResume) {
    record_nested_changes(p, work, frame.action_rows);
    frame.action_rows = 0;
    frame.action_rule = None;
}

pub fn finish_event(
    w: &mut Workspace,
    stack: &mut TriggerStack,
    frame: &EventResume,
) -> Result<(), Error> {
    if frame.stage != EventStage::Done || frame.floor > w.spool_top {
        return Err(Error::Corrupt);
    }
    rewind_spool(w, frame.floor);
    depart_event(stack, frame);
    Ok(())
}

/// Run one depth-first row program. Frame-local marks concern scratch
/// only; there is exactly one pager and one SQL statement boundary. Every
/// nested write uses the same check, edit and proof-advancement functions.
pub fn drive_event(
    p: &mut Pager,
    cat: &Catalog,
    facts: &mut Evidence,
    state: &mut RuleState,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
    event: EventFrame,
    mode: Option<ConflictPolicy>,
    upsert: &Option<UpsertPlan>,
    bindings: &[OwnedVal],
    returning: &Option<Query>,
    header: bool,
    out: &mut Output,
    stack: &mut TriggerStack,
) -> Result<TriggerFlow, Error> {
    push_event(stack, event, mode, p.work.spool_top)?;
    while !stack.frames.is_empty() {
        let mut frame = stack
            .frames
            .pop()
            .ok_or(NotFound {})
            .map_err(|_| Error::Corrupt)?;
        let dest = event_target(cat, frame.event.target)?;
        let nested = !stack.frames.is_empty();
        stack.budget.work += 1;
        if stack.budget.work > 100_000_000 {
            return Err(Error::ResourceLimit);
        }
        if let ChangeTarget::Virtual(vid) = dest {
            if let Some(m) = frame.mode
                && m != ConflictPolicy::Abort
            {
                return Err(Error::Unsupported);
            }
            let fi = fts_slot(cat, vid)?;
            let mut sets_last = false;
            let changed: bool;
            let mut rid: i64 = 0;
            match frame.event.verb {
                RowVerb::Insert => {
                    let Some(row) = frame.event.new.take() else {
                        return Err(Error::Corrupt);
                    };
                    rid = fts_apply_insert(
                        p,
                        cat,
                        fi,
                        &mut work.fts,
                        &row,
                        frame.event.automatic,
                        facts,
                        tmp,
                    )?;
                    changed = true;
                    sets_last = true;
                }
                RowVerb::Update => {
                    let Some(old) = frame.event.old.take() else {
                        return Err(Error::Corrupt);
                    };
                    let Some(row) = frame.event.new.take() else {
                        return Err(Error::Corrupt);
                    };
                    rid = row.id;
                    changed = fts_apply_update(
                        p,
                        cat,
                        &cat.schema.fts[fi as usize],
                        old.id,
                        &row,
                        facts,
                        tmp,
                    )?;
                    sets_last = changed;
                }
                RowVerb::Delete => {
                    let Some(row) = frame.event.old.take() else {
                        return Err(Error::Corrupt);
                    };
                    changed =
                        fts_apply_delete(p, cat, &cat.schema.fts[fi as usize], row.id, facts, tmp)?;
                }
            }
            if changed {
                if !nested {
                    work.affected += 1;
                    if sets_last && work.record_last {
                        work.last_rowid = rid;
                        work.has_insert = true;
                    }
                } else {
                    if !frame.event.internal {
                        if let Some(caller) = frame.event.caller {
                            for i in 0..stack.active.len() as u64 {
                                let slot = stack.active.len() as u64 - 1 - i;
                                if stack.active[slot as usize] == caller {
                                    stack.command_rows[slot as usize] += 1;
                                    break;
                                }
                            }
                        } else if !stack.frames.is_empty() {
                            let slot = stack.frames.len() as u64 - 1;
                            stack.frames[slot as usize].action_rows += 1;
                        }
                    }
                    state.callbacks = true;
                }
            }
            if sets_last && let Some(live) = p.live_sql {
                let mut lst = live;
                lst.last_insert_rowid = rid;
                p.live_sql = Some(lst);
            }
            frame.stage = EventStage::Done;
            finish_event(&mut p.work, stack, &frame)?;
            continue;
        }
        if frame.stage == EventStage::Before || frame.stage == EventStage::After {
            let at = if matches!(dest, ChangeTarget::View(_)) {
                FireAt::Instead
            } else if frame.stage == EventStage::Before {
                FireAt::Before
            } else {
                FireAt::After
            };
            let result = run_triggers(p, cat, state, facts, &mut frame, at, stack, work)?;
            match result {
                TriggerStepFlow::Submit(child, policy) => {
                    stack.frames.push(frame);
                    push_event(stack, child, policy, p.work.spool_top)?;
                    continue;
                }
                TriggerStepFlow::Raise(action) => {
                    if !matches!(action, RaiseAction::Ignore) {
                        return Ok(TriggerFlow::Raise(action));
                    }
                    frame.stage = EventStage::Done;
                }
                TriggerStepFlow::Complete => {
                    frame.peer = 0;
                    if at == FireAt::After {
                        frame.stage = EventStage::Done;
                    }
                    if at == FireAt::Instead {
                        if !nested && returning.is_some() {
                            let t = target_meta(cat, &state.cache.views, dest)?;
                            event_result(p, t, work, &mut frame, returning, header, out)?;
                            work.view_rows += 1;
                        }
                        frame.stage = EventStage::Done;
                    }
                }
            }
        }
        // A rootless view can submit nested events, never a physical edit.
        if frame.stage == EventStage::Done {
            finish_event(&mut p.work, stack, &frame)?;
            continue;
        }
        let ChangeTarget::Table(table) = dest else {
            return Err(Error::Corrupt);
        };
        if frame.stage == EventStage::Before {
            if nested && state.foreign_keys {
                validate_event(cat, table, frame.event.verb, &frame.event.assigned, false)?;
            }
            let prep_rev = p.mutation;
            prepare_effect(
                p,
                cat,
                table,
                &mut frame,
                &mut tmp.decode,
                &mut stack.budget,
            )?;
            mu_advance_seq(facts, cat, prep_rev, p.mutation);
            if !nested
                && frame.event.verb == RowVerb::Insert
                && let Some(plan) = upsert
            {
                let Some(row) = &frame.event.new else {
                    return Err(Error::Corrupt);
                };
                let choice = arbitrate_upsert(p, cat, table, plan, row, bindings, facts, tmp)?;
                match choice {
                    Arbitration::Rejected(rej) => {
                        p.err_ext = rej;
                        let flow = reject_effect(p, frame.mode)?;
                        if matches!(flow, TriggerFlow::Raise(_)) {
                            return Ok(flow);
                        }
                        frame.stage = EventStage::Done;
                    }
                    Arbitration::Ignore => {
                        frame.stage = EventStage::Done;
                    }
                    Arbitration::Insert => {}
                    Arbitration::Update(old, next, i) => {
                        let arm = &plan.arms[i as usize];
                        let UpsertEffect::Assign(fields, _, _) = &arm.effect else {
                            return Err(Error::Corrupt);
                        };
                        let mut update = row_event(
                            frame.event.target,
                            RowChange::Update(old, next),
                            fields.clone(),
                            None,
                        );
                        update.mentioned = arm.mentioned.clone();
                        depart_event(stack, &frame);
                        push_event(stack, update, Some(ConflictPolicy::Abort), p.work.spool_top)?;
                        continue;
                    }
                }
            }
        }
        if frame.stage == EventStage::Check {
            if frame.checked_keys != 0 {
                if !refresh_event(p, cat, table, &mut frame, &mut tmp.decode)? {
                    frame.stage = EventStage::Done;
                }
                recount_event(&mut frame, &mut stack.budget)?;
            }
            if frame.stage == EventStage::Check
                && frame.event.verb != RowVerb::Delete
                && !cat.tables[table.raw as usize].secondaries.is_empty()
            {
                mu_batch(p, cat, table, IndexSet::All, facts, tmp)?;
            }
            if frame.stage == EventStage::Check
                && matches!(
                    check_effect(p, cat, table, facts, state.recursive, &mut frame, work)?,
                    Decision::Skip
                )
            {
                let flow = reject_effect(p, frame.mode)?;
                if matches!(flow, TriggerFlow::Raise(_)) {
                    return Ok(flow);
                }
                frame.stage = EventStage::Done;
            }
        }
        if frame.stage == EventStage::Check {
            if !work.conflicts.is_empty() {
                // One REPLACE victim at a time. A callback may remove or
                // redirect any other one; arbitrate again on resumption.
                let victim = current_child(p, cat, table, &work.conflicts[0], &mut tmp.decode)?;
                let Some(gone) = victim else {
                    return Err(Error::Corrupt);
                };
                let mut deletion = row_event(
                    frame.event.target,
                    RowChange::Delete(gone),
                    Vec::new(),
                    None,
                );
                deletion.silent = !state.recursive;
                deletion.internal = true;
                work.conflicts.clear();
                stack.frames.push(frame);
                push_event(
                    stack,
                    deletion,
                    Some(ConflictPolicy::Replace),
                    p.work.spool_top,
                )?;
                continue;
            }
            if !nested {
                stage_effect(p, cat, table, work, &mut frame, returning, header, out)?;
            }
            collect_event(p, cat, state, facts, tmp, &mut frame, &mut stack.budget)?;
            frame.stage = EventStage::Apply;
        }
        if frame.stage == EventStage::Apply {
            // A recursive DELETE program can remove the direct victim,
            // but no deeper event can move its guarded UPDATE cursor.
            if nested {
                for i in 0..stack.frames.len() as u64 - 1 {
                    let parent = &stack.frames[i as usize];
                    if parent.protected
                        && parent.stage == EventStage::Check
                        && parent.event.target == frame.event.target
                    {
                        fail_constraint(p, EXT_CONSTRAINT_TRIGGER)?;
                    }
                }
            }
            let change = event_change(&mut frame.event)?;
            let change_inserted = matches!(change, RowChange::Insert(_));
            let change_id: i64 = if let RowChange::Insert(row) = &change {
                row.id
            } else {
                0
            };
            let saved_record = work.record_last;
            work.record_last = !nested;
            apply_checked(p, cat, table, IndexSet::All, facts, &change, work, tmp)?;
            work.record_last = saved_record;
            restore_event(&mut frame.event, change);
            if frame.mode == Some(ConflictPolicy::Fail) && frame.event.verb == RowVerb::Insert {
                let tt = &cat.schema.tables[table.raw as usize];
                if tt.autoincrement.is_some() {
                    let Some(row) = &frame.event.new else {
                        return Err(Error::Corrupt);
                    };
                    let seq_rev = p.mutation;
                    seq_advance(p, cat, &tt.name, row.id)?;
                    mu_advance_seq(facts, cat, seq_rev, p.mutation);
                }
            }
            if nested && !frame.event.internal {
                if let Some(caller) = frame.event.caller {
                    for i in 0..stack.active.len() as u64 {
                        let slot = stack.active.len() as u64 - 1 - i;
                        if stack.active[slot as usize] == caller {
                            stack.command_rows[slot as usize] += 1;
                            break;
                        }
                    }
                } else if !stack.frames.is_empty() {
                    let slot = stack.frames.len() as u64 - 1;
                    stack.frames[slot as usize].action_rows += 1;
                }
            }
            if change_inserted {
                note_live_last(p, &cat.schema.tables[table.raw as usize], change_id);
            }
            if nested {
                work.affected -= 1;
                state.callbacks = true;
            }
            if state.foreign_keys {
                child_effect(p, cat, table, &frame.event, facts, state, &mut tmp.decode)?;
                guard_actions(p, cat, facts, state, &mut frame, &mut tmp.decode)?;
            }
            frame.stage = EventStage::Actions;
        }
        if frame.stage == EventStage::Actions {
            if let Some(job) = next_action(p, cat, &mut frame.jobs)? {
                if let Some(prev) = frame.action_rule
                    && prev != job.rule
                {
                    flush_action_changes(p, work, &mut frame);
                }
                let action =
                    action_event(p, cat, &frame.event, &job, facts, state, &mut tmp.decode)?;
                if action.is_some() {
                    frame.action_rule = Some(job.rule);
                }
                stack.frames.push(frame);
                if let Some(child) = action {
                    let child_mode = fk_action_mode(child.verb);
                    push_event(stack, child, child_mode, p.work.spool_top)?;
                }
                continue;
            }
            flush_action_changes(p, work, &mut frame);
            frame.stage = EventStage::After;
            stack.frames.push(frame);
            continue;
        }
        finish_event(&mut p.work, stack, &frame)?;
    }
    Ok(TriggerFlow::Continue)
}

pub fn run_event(
    p: &mut Pager,
    cat: &Catalog,
    facts: &mut Evidence,
    state: &mut RuleState,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
    event: EventFrame,
    mode: Option<ConflictPolicy>,
    upsert: &Option<UpsertPlan>,
    bindings: &[OwnedVal],
    returning: &Option<Query>,
    header: bool,
    out: &mut Output,
) -> Result<(), Error> {
    let mut stack = TriggerStack {
        active: Vec::new(),
        frames: Vec::new(),
        command_rows: Vec::new(),
        budget: CallBudget {
            frames: 0,
            work: 0,
            bytes: 0,
        },
    };
    let result = drive_event(
        p, cat, facts, state, work, tmp, event, mode, upsert, bindings, returning, header, out,
        &mut stack,
    )?;
    if matches!(result, TriggerFlow::Raise(_)) {
        state.flow = result;
        if p.err_ext == 0 {
            p.err_ext = EXT_CONSTRAINT_TRIGGER;
        }
        return Err(Error::Constraint);
    };
    Ok(())
}

pub fn submit_event(
    s: &mut Session,
    mut event: EventFrame,
    stack: &mut TriggerStack,
) -> Result<TriggerFlow, Error> {
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    let mut out = Output::memory();
    event.silent = true;
    drive_event(
        &mut s.pager,
        cat,
        &mut s.facts,
        &mut s.rules,
        &mut s.work,
        &mut s.tree,
        event,
        None,
        &None,
        &[],
        &None,
        false,
        &mut out,
        stack,
    )
}
