use crate::*;

/// Atomically replace a page's entire usable body [low, U) through the write
/// barrier. When there is no reserved trailer and no page-1 header, installs
/// `view` straight into a fresh reserved frame before linking it, so evicted
/// victim bytes are never visible and the replaced page need not be read.
pub fn overwrite_usable(p: &mut Pager, page: PageId, view: &[u8]) -> Result<(), Error> {
    let g = p.pool.geometry;
    let low = page_header_off(page.raw);
    if view.len() as u64 != g.usable || low > g.usable {
        return Err(Error::Corrupt);
    }
    require_edit(p)?;
    let permit = permit_page(p, page, WriteCause::Existing)?;
    let Permit {
        page: _,
        cause: _,
        revision: _,
    } = permit;
    if g.usable == g.size && page.raw != 1 {
        let level = top_level(p)?;
        let head = head_of(p, page)?;
        let owned = match head {
            Some(h) => {
                let node = get_version(&mut p.work, h)?;
                if node.page != page {
                    return Err(Error::Corrupt);
                }
                node.owner == level
            }
            None => false,
        };
        if !owned {
            let result: Result<_, Error> = (|| {
                let first = p.edits.levels[level.raw as usize].first;
                let id = add_version(
                    &mut p.work,
                    &mut p.edits.store,
                    VersionNode {
                        page,
                        owner: level,
                        prior: head,
                        next: first,
                        body: Body::Resident(None),
                        proven_changed: false,
                    },
                )?;
                let slot = reserve_frame(p)?;
                let stamp = tick(&mut p.clock)?;
                let ticket = load_bytes(&mut p.pool, slot, private_tag(page, id), stamp, view)?;
                set_head(p, page, Some(id))?;
                p.edits.levels[level.raw as usize].first = Some(id);
                edit_memo_note(p, ticket);
                seq_cache_touch(&mut p.edits.seq, page);
                p.mutation = tick(&mut p.clock)?;
                Ok(())
            })();
            if result.is_err() {
                p.phase = Phase::Poisoned;
            }
            return result;
        }
    }
    let w = {
        let permit = permit_page(p, page, WriteCause::Existing)?;
        writable(p, permit)
    }?;
    patch_page(
        p,
        w,
        Patch::Replace(low as u32, &view[low as usize..g.usable as usize]),
    )
}

/// writable with a caller-held Ticket: skip head_of and the second fetch when
/// it already names this level's current resident private version.
pub fn writable_known(p: &mut Pager, permit: Permit, ticket: Ticket) -> Result<WriteTicket, Error> {
    let Permit {
        page,
        cause,
        revision,
    } = permit;
    require_edit(p)?;
    if revision != p.mutation {
        return Err(Error::Corrupt);
    }
    let level = top_level(p)?;
    if p.edits.live.is_none() {
        return Err(Error::Corrupt);
    }
    if matches!(cause, WriteCause::Existing) && ticket.tag.page.raw == page.raw {
        if let VersionKey::Private(v) = ticket.tag.version {
            let slot = ticket.slot.raw as u64;
            if slot < p.pool.frames.len() as u64
                && let Some(f) = p.pool.frames[slot as usize]
                && f.incarnation.raw == ticket.incarnation.raw
                && f.content.raw == ticket.content.raw
                && f.tag.page.raw == page.raw
                && is_private_version(f.tag.version, v)
                && v.raw != 0
                && v.raw <= p.work.limits.hot_versions as u64
                && v.raw <= p.work.nodes.len() as u64
                && let Version::Live(node) = p.work.nodes[(v.raw - 1) as usize]
                && node.page.raw == page.raw
                && node.owner.raw == level.raw
            {
                let stamp = match tick(&mut p.clock) {
                    Ok(v) => v,
                    Err(e) => {
                        p.phase = Phase::Poisoned;
                        return Err(e);
                    }
                };
                if node.proven_changed {
                    let mut cleared = node;
                    cleared.proven_changed = false;
                    p.work.nodes[(v.raw - 1) as usize] = Version::Live(cleared);
                }
                seq_cache_touch(&mut p.edits.seq, page);
                p.mutation = stamp;
                return Ok(WriteTicket {
                    frame: ticket,
                    version: v,
                });
            }
        } else if let VersionKey::Main(ep) = ticket.tag.version
            && p.edits.heads.count == 0
            && matches!(p.snap.base, Base::Main)
            && ep.raw == p.snap.main_epoch.raw
        {
            let pg = page.raw as u64;
            let slot = ticket.slot.raw as u64;
            if let Some(live) = p.edits.live
                && !matches!(live.extent, Extent::Virtual)
                && pg != 0
                && pg <= extent_pages(live)
                && pg <= extent_pages(p.snap.head)
                && pg <= p.snap.main_bytes / p.pool.geometry.size
                && pg != lock_page(p.pool.geometry)
                && slot < p.pool.frames.len() as u64
                && let Some(f) = p.pool.frames[slot as usize]
                && f.incarnation.raw == ticket.incarnation.raw
                && f.content.raw == ticket.content.raw
                && f.tag.page.raw == page.raw
                && version_eq(f.tag.version, ticket.tag.version)
            {
                seq_cache_touch(&mut p.edits.seq, page);
                let result: Result<_, Error> = (|| {
                    count_request(p)?;
                    touch_frame(&mut p.pool, ticket.slot, ReadHint::Seek);
                    let first = p.edits.levels[level.raw as usize].first;
                    let id = add_version(
                        &mut p.work,
                        &mut p.edits.store,
                        VersionNode {
                            page,
                            owner: level,
                            prior: None,
                            next: first,
                            body: Body::Resident(None),
                            proven_changed: false,
                        },
                    )?;
                    let forked = fork_frame(p, ticket, id)?;
                    set_head(p, page, Some(id))?;
                    p.edits.levels[level.raw as usize].first = Some(id);
                    edit_memo_note(p, forked);
                    p.mutation = tick(&mut p.clock)?;
                    Ok(WriteTicket {
                        frame: forked,
                        version: id,
                    })
                })();
                if result.is_err() {
                    p.phase = Phase::Poisoned;
                }
                return result;
            }
        }
    }
    writable(
        p,
        Permit {
            page,
            cause,
            revision,
        },
    )
}

pub fn vs_extend(p: &mut Pager, page: PageId, cause: WriteCause) -> Result<(), Error> {
    if !matches!(cause, WriteCause::Extend) && !matches!(cause, WriteCause::FirstPage) {
        return Ok(());
    }
    let Some(live) = p.edits.live else {
        return Err(Error::Corrupt);
    };
    let mut h = live;
    h.extent = Extent::Stored(page.raw);
    h.header.page_count = page.raw as u64;
    p.edits.live = Some(h);
    Ok(())
}

/// Header fields are edited only here, in the one live value. No counter
/// bump or physical encode until a real seal.
pub fn edit_header(p: &mut Pager, h: DbHeader) -> Result<(), Error> {
    require_edit(p)?;
    let Some(live) = p.edits.live else {
        return Err(Error::Corrupt);
    };
    let old = live.header;
    // The only encoding change is an unformatted database taking UTF-8.
    let first_format =
        old.schema_format == 0 && old.text_encoding == 0 && h.text_encoding == SQLITE_TEXT_UTF8;
    if h.page_size != old.page_size
        || h.reserved != old.reserved
        || (h.text_encoding != old.text_encoding && !first_format)
        || h.change_counter != old.change_counter
        || h.page_count != old.page_count
        || h.write_version != h.read_version
        || h.write_version < 1
        || h.write_version > 2
        || h.schema_format > 4
    {
        return Err(Error::Corrupt);
    }
    let mut next = live;
    next.header = h;
    p.edits.live = Some(next);
    if h.schema_cookie != old.schema_cookie {
        p.schema_epoch = tick(&mut p.clock)?;
    }
    p.mutation = tick(&mut p.clock)?;
    Ok(())
}

/// Shrink the live extent. Versions above it are dropped at seal; a later
/// Extend initializes the address again rather than reviving them.
pub fn set_extent(p: &mut Pager, pages: u64) -> Result<(), Error> {
    require_edit(p)?;
    let Some(live) = p.edits.live else {
        return Err(Error::Corrupt);
    };
    if matches!(live.extent, Extent::Virtual) || pages == 0 || pages > extent_pages(live) {
        return Err(Error::Corrupt);
    }
    let mut next = live;
    next.extent = Extent::Stored(pages as u32);
    next.header.page_count = pages;
    p.edits.live = Some(next);
    edit_memo_reset(p);
    seq_cache_clear(&mut p.edits.seq);
    p.mutation = tick(&mut p.clock)?;
    Ok(())
}

/// Geometry-only setup of a clean virtual snapshot, before any mark.
/// Creates no file; a persistent write later materializes page 1.
pub fn virtual_geometry(p: &mut Pager, size: u64, reserved: u8) -> Result<(), Error> {
    if !matches!(p.phase, Phase::Snapshot) || !vs_genesis(p) || !p.edits.levels.is_empty() {
        return Err(Error::Transaction);
    }
    let g = geometry(size, reserved)?;
    let frames = p.pool.ceiling as u64;
    p.pool = pool_new(g, frames * g.size)?;
    memo_reset_all(p);
    p.snap.head.header.page_size = size;
    p.snap.head.header.reserved = reserved;
    p.snap.id = tick(&mut p.clock)?;
    p.io.proof_run = None;
    Ok(())
}

/// Unwind one level's list: every node must be its page's head; restore
/// the prior, discard the private tag and keep the body slot as a spare.
/// Returns true if page 1 was unwound.
pub fn unwind_level(p: &mut Pager, k: u64) -> Result<bool, Error> {
    let mut cur = p.edits.levels[k as usize].first;
    let mut touched_root = false;
    loop {
        let Some(v) = cur else {
            break;
        };
        let node = get_version(&mut p.work, v)?;
        if node.owner.raw as u64 != k || head_of(p, node.page)? != Some(v) {
            return Err(Error::Corrupt);
        }
        if node.page.raw == 1 {
            touched_root = true;
        }
        set_head(p, node.page, node.prior)?;
        invalidate(&mut p.pool, private_tag(node.page, v));
        vs_free(&mut p.work, &mut p.edits.store, v, body_slot(node.body))?;
        cur = node.next;
    }
    p.edits.levels[k as usize].first = None;
    Ok(touched_root)
}

/// ROLLBACK TO: unwind younger levels inside out, then the mark itself,
/// keep it empty and active, and restore live exactly. Page 1 is never
/// reparsed; schema_epoch advances only when a schema change or page-1
/// edit is unwound so data-only rollbacks keep the live catalog valid.
pub fn rollback_to(p: &mut Pager, level: LevelId) -> Result<(), Error> {
    let m = level.raw as u64;
    let n = p.edits.levels.len() as u64;
    if in_read_tx(p) {
        if m >= n {
            return Err(Error::Transaction);
        }
        truncate_levels(&mut p.edits, m + 1);
        return Ok(());
    }
    if !matches!(p.phase, Phase::Editing) {
        return Err(Error::Transaction);
    }
    if m >= n {
        return Err(Error::Transaction);
    }
    let result: Result<_, Error> = (|| {
        let saved_start = p.edits.levels[m as usize].start;
        let mut schema_changed = p.schema_epoch != p.edits.levels[m as usize].schema;
        let mut had_change = false;
        let mut k = n;
        while k > m {
            k -= 1;
            if p.edits.levels[k as usize].first.is_some() {
                if !had_change {
                    edit_memo_reset(p);
                    had_change = true;
                }
                if unwind_level(p, k)? {
                    schema_changed = true;
                }
            }
        }
        if p.edits.live != Some(saved_start) {
            if !had_change {
                edit_memo_reset(p);
                had_change = true;
            }
            p.edits.live = Some(saved_start);
        }
        if had_change || schema_changed {
            p.edits.wrote = true;
        }
        truncate_levels(&mut p.edits, m + 1);
        seq_cache_clear(&mut p.edits.seq);
        p.mutation = tick(&mut p.clock)?;
        if schema_changed {
            let next_schema = tick(&mut p.clock)?;
            p.schema_epoch = next_schema;
            if m > 0 {
                p.edits.levels[m as usize].schema = next_schema;
            }
        };
        Ok(())
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

/// Fold level k into k-1. A child above the parent's own version of the
/// page takes over that node: the body moves (a resident frame is
/// retagged, a spilled locator moves unchanged) and the child slot is
/// recycled with the displaced parent's body slot. Zero body I/O.
pub fn fold_level(p: &mut Pager, k: u64) -> Result<(), Error> {
    if k == 0 {
        return Err(Error::Corrupt);
    }
    let parent = LevelId {
        raw: (k - 1) as u32,
    };
    let mut cur = p.edits.levels[k as usize].first;
    loop {
        let Some(c) = cur else {
            break;
        };
        let child = get_version(&mut p.work, c)?;
        let after = child.next;
        if child.owner.raw as u64 != k || head_of(p, child.page)? != Some(c) {
            return Err(Error::Corrupt);
        }
        let mut into: Option<(VersionId, VersionNode)> = None;
        if let Some(pv) = child.prior {
            let older = get_version(&mut p.work, pv)?;
            if older.page != child.page || older.owner.raw >= child.owner.raw {
                return Err(Error::Corrupt);
            }
            if older.owner == parent {
                into = Some((pv, older));
            }
        }
        match into {
            Some((pv, older)) => {
                let displaced = body_slot(older.body);
                invalidate(&mut p.pool, private_tag(child.page, pv));
                let mut moved = older;
                moved.body = child.body;
                moved.proven_changed = false;
                if matches!(child.body, Body::Resident(_))
                    && !retag_frame(p, private_tag(child.page, c), private_tag(child.page, pv))?
                {
                    return Err(Error::Corrupt);
                }
                put_version(&mut p.work, pv, moved)?;
                set_head(p, child.page, Some(pv))?;
                vs_free(&mut p.work, &mut p.edits.store, c, displaced)?;
            }
            None => {
                let mut relinked = child;
                relinked.owner = parent;
                relinked.next = p.edits.levels[parent.raw as usize].first;
                relinked.proven_changed = false;
                put_version(&mut p.work, c, relinked)?;
                p.edits.levels[parent.raw as usize].first = Some(c);
            }
        }
        cur = after;
    }
    p.edits.levels[k as usize].first = None;
    Ok(())
}

/// RELEASE folds every level through the mark into its parent and keeps
/// live, including the child's header. Only the outer standalone
/// savepoint commits.
pub fn release_to(p: &mut Pager, level: LevelId) -> Result<ReleaseAction, Error> {
    let m = level.raw as u64;
    let n = p.edits.levels.len() as u64;
    if in_read_tx(p) {
        if m == 0 || m >= n {
            return Err(Error::Transaction);
        }
        let commit = matches!(p.edits.tx, Transaction::OuterSavepoint) && m == 1;
        truncate_levels(&mut p.edits, m);
        if commit {
            return Ok(ReleaseAction::Commit);
        }
        return Ok(ReleaseAction::Continue);
    }
    if !matches!(p.phase, Phase::Editing) {
        return Err(Error::Transaction);
    }
    if m == 0 || m >= n {
        return Err(Error::Transaction);
    }
    let commit = matches!(p.edits.tx, Transaction::OuterSavepoint) && m == 1;
    let result: Result<_, Error> = (|| {
        let mut had_change = false;
        let mut k = n;
        while k > m {
            k -= 1;
            if p.edits.levels[k as usize].first.is_some() {
                if !had_change {
                    edit_memo_reset(p);
                    had_change = true;
                }
                fold_level(p, k)?;
            }
        }
        truncate_levels(&mut p.edits, m);
        p.mutation = tick(&mut p.clock)?;
        if commit {
            return Ok(ReleaseAction::Commit);
        }
        Ok(ReleaseAction::Continue)
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

/// Transaction teardown: no private tag, record, directory, cold tile or
/// body address survives into the next transaction. The tag sweep visits
/// only the slots that took a private tag (note_private), never the version
/// graph or the whole pool.
pub fn clear_private(p: &mut Pager) -> Result<(), Error> {
    for k in 0..p.pool.private_slots.len() as u64 {
        let i = p.pool.private_slots[k as usize] as u64;
        if i < p.pool.frames.len() as u64
            && let Some(f) = p.pool.frames[i as usize]
            && matches!(f.tag.version, VersionKey::Private(_))
        {
            let tag = f.tag;
            invalidate(&mut p.pool, tag);
        }
    }
    p.pool.private_slots.clear();
    drop_dir(&mut p.work, &mut p.edits.heads)?;
    vs_drop_tiles(&mut p.work, &mut p.edits.store)?;
    p.work.nodes.clear();
    reset_bodies(&mut p.work);
    clear_levels(&mut p.edits);
    if p.edits.superseded.len() > 64 {
        p.edits.superseded = Vec::new();
    } else if !p.edits.superseded.is_empty() {
        p.edits.superseded.clear();
    }
    edit_memo_reset(p);
    seq_cache_clear(&mut p.edits.seq);
    p.edits.live = None;
    p.edits.tx = Transaction::Auto;
    p.mutation = tick(&mut p.clock)?;
    p.schema_epoch = tick(&mut p.clock)?;
    Ok(())
}

/// ROLLBACK: drop every private version and resume the same committed
/// snapshot. No durable I/O.
pub fn abort(p: &mut Pager) -> Result<(), Error> {
    if in_read_tx(p) {
        clear_levels(&mut p.edits);
        p.edits.tx = Transaction::Auto;
        release_tx_locks(p);
        return Ok(());
    }
    if !matches!(p.phase, Phase::Editing) {
        return Err(Error::Transaction);
    }
    let result: Result<_, Error> = (|| {
        clear_private(p)?;
        release_tx_locks(p);
        set_phase(p, Phase::Snapshot)
    })();
    if result.is_err() {
        {
            p.phase = Phase::Poisoned;
            release_tx_locks(p);
        }
    }
    result
}

pub fn abort_permit(p: &mut Pager, permit: Permit) {
    let Permit {
        page: _,
        cause: _,
        revision: _,
    } = permit;
    poison(p);
}

pub fn abort_write(p: &mut Pager, w: WriteTicket) {
    let WriteTicket {
        frame: _,
        version: _,
    } = w;
    poison(p);
}

pub fn abort_sealed(p: &mut Pager, batch: Sealed) {
    let Sealed {
        lease: _,
        snapshot: _,
        revision: _,
        from: _,
        to: _,
        changed: _,
        header_only_page1: _,
    } = batch;
    if !p.edits.superseded.is_empty() {
        p.edits.superseded.clear();
    }
    poison(p);
}

pub fn note_superseded(edits: &mut Versions, ceiling: u32, c: Ticket) {
    if !matches!(c.tag.version, VersionKey::Private(_))
        && (edits.superseded.len() as u64) < ceiling as u64
    {
        edits.superseded.push(Superseded {
            page: c.tag.page.raw,
            slot: c.slot.raw,
            incarnation: c.incarnation,
        });
    }
}

// ---- seal -------------------------------------------------------------------
/// Full S-byte equality with the committed preimage (page 1 from 100).
pub fn same_as_committed(p: &mut Pager, page: PageId, v: VersionId) -> Result<bool, Error> {
    let c = fetch(p, page, VisibilityAt::Committed, ReadHint::Seek)?;
    let low = page_header_off(page.raw);
    // A resident private head needs no fault, so both tickets stay current.
    // Otherwise detach the preimage before the fault can evict it.
    let kept = resident(&p.pool, private_tag(page, v));
    let held = kept.is_some();
    let t = match kept {
        Some(rt) => {
            count_request(p)?;
            touch_frame(&mut p.pool, rt.slot, ReadHint::Seek);
            rt
        }
        None => {
            p.io.fork.clear();
            p.io.fork.extend_from_slice(frame_view(&p.pool, c)?);
            fetch(p, page, VisibilityAt::Current, ReadHint::Seek)?
        }
    };
    if t.tag.version != VersionKey::Private(v) {
        return Err(Error::Corrupt);
    }
    let mine = frame_view(&p.pool, t)?;
    let base = if held {
        frame_view(&p.pool, c)?
    } else {
        &p.io.fork
    };
    if mine.len() != base.len() {
        return Err(Error::Corrupt);
    }
    let same = mine[low as usize..mine.len()] == base[low as usize..base.len()];
    if !same {
        {
            let ceiling = p.pool.ceiling;
            note_superseded(&mut p.edits, ceiling, c)
        };
    }
    Ok(same)
}

/// Only the seal writes page 1 [0..100), through the same barrier.
pub fn write_header(p: &mut Pager, w: WriteTicket, h: Head) -> Result<(), Error> {
    let WriteTicket { frame, version } = w;
    if frame.tag.page.raw != 1 || frame.tag.version != VersionKey::Private(version) {
        return Err(Error::Corrupt);
    }
    require_current(&p.pool, frame)?;
    p.io.fork.clear();
    p.io.fork.resize(DB_HEADER_LEN as usize, 0);
    encode_head(h, &mut p.io.fork)?;
    let (slab, base) = slab_address(p.pool.geometry, frame.slot);
    copy_bytes(
        &mut p.pool.slabs[slab.raw as usize],
        base,
        &p.io.fork,
        0,
        DB_HEADER_LEN,
    );
    let _ = restamp(p, frame.slot)?;
    Ok(())
}

/// Fold marks, drop pages above the final extent, prune byte-identical
/// versions, then decide: .None iff nothing remains, live is the snapshot
/// head and no virtual database is being materialized. Otherwise encode
/// page 1 exactly once (in WAL mode only when it changes) and freeze the
/// ordered dirty set.
pub fn seal(p: &mut Pager) -> Result<Option<Sealed>, Error> {
    require_edit(p)?;
    let result: Result<_, Error> = (|| {
        if !p.edits.superseded.is_empty() {
            p.edits.superseded.clear();
        }
        edit_memo_reset(p);
        seq_cache_clear(&mut p.edits.seq);
        let mut k = p.edits.levels.len() as u64;
        while k > 1 {
            k -= 1;
            if p.edits.levels[k as usize].first.is_some() {
                fold_level(p, k)?;
            }
        }
        truncate_levels(&mut p.edits, 1);
        let Some(mut live) = p.edits.live else {
            return Err(Error::Corrupt);
        };
        let last = extent_pages(live);
        let committed = extent_pages(p.snap.head);
        let mut remaining = 0u64;
        let mut schema_body = false;
        let mut prev: Option<VersionId> = None;
        let mut cur = p.edits.levels[0].first;
        loop {
            let Some(v) = cur else {
                break;
            };
            let node = get_version(&mut p.work, v)?;
            let after = node.next;
            if node.owner.raw != 0 || node.prior.is_some() {
                return Err(Error::Corrupt);
            }
            let pg = node.page.raw as u64;
            let keep = if pg > last {
                false
            } else if pg > committed {
                true
            } else if pg != 1 && node.proven_changed {
                if !matches!(p.lease.scope, LeaseScope::PrivateVolume) {
                    let ctag = resolve_tag(p, node.page, VisibilityAt::Committed)?;
                    if let Some(c) = resident(&p.pool, ctag) {
                        {
                            let ceiling = p.pool.ceiling;
                            note_superseded(&mut p.edits, ceiling, c)
                        };
                    }
                }
                true
            } else {
                !same_as_committed(p, node.page, v)?
            };
            if keep {
                if pg == 1 {
                    schema_body = true;
                } else {
                    remaining += 1;
                }
                prev = Some(v);
            } else {
                match prev {
                    None => {
                        p.edits.levels[0].first = after;
                    }
                    Some(pv) => {
                        let mut before = get_version(&mut p.work, pv)?;
                        before.next = after;
                        put_version(&mut p.work, pv, before)?;
                    }
                }
                set_head(p, node.page, None)?;
                invalidate(&mut p.pool, private_tag(node.page, v));
                vs_free(&mut p.work, &mut p.edits.store, v, body_slot(node.body))?;
            }
            cur = after;
        }
        // A changed schema body needs its header change; never drop it silently.
        if schema_body && live.header.schema_cookie == p.snap.head.header.schema_cookie {
            return Err(Error::Corrupt);
        }
        let materializing = matches!(p.snap.head.extent, Extent::Virtual)
            && !matches!(live.extent, Extent::Virtual);
        if remaining == 0 && !schema_body && live == p.snap.head && !materializing {
            clear_private(p)?;
            set_phase(p, Phase::Snapshot)?;
            return Ok(None);
        }
        if matches!(live.extent, Extent::Virtual) {
            // A real change to a database that does not exist yet creates its
            // first page through the one materializing write, exactly as a
            // stock header-only transaction on an empty file does.
            let w = {
                let permit = permit_page(p, PageId { raw: 1 }, WriteCause::FirstPage)?;
                writable(p, permit)
            }?;
            patch_page(p, w, Patch::Fill(DB_HEADER_LEN as u32, 0, 0))?;
            let Some(now) = p.edits.live else {
                return Err(Error::Corrupt);
            };
            if matches!(now.extent, Extent::Virtual) {
                return Err(Error::Corrupt);
            }
            live = now;
        }
        let wal = matches!(p.snap.base, Base::Wal(_));
        if wal && !schema_body && live == p.snap.head {
            // A stock WAL commit writes page 1 only when it changes: the commit
            // size rides on the last frame (walFrames) and no counter moves.
            return Ok(Some(seal_dirty(p, live, remaining, false)?));
        }
        let mut to = live;
        // WAL readers detect commits through the index, never the counter.
        if !wal {
            to.header.change_counter = live.header.change_counter.wrapping_add(1);
        }
        to.header.page_count = last;
        to.extent = Extent::Stored(last as u32);
        to.rest.count = CountWord::Valid;
        to.rest.writer = VS_WRITER;
        p.edits.live = Some(to);
        let fh = p.snap.head.header;
        let th = to.header;
        let header_only_fields = th.page_size == fh.page_size
            && th.write_version == fh.write_version
            && th.read_version == fh.read_version
            && th.reserved == fh.reserved
            && th.freelist_trunk == fh.freelist_trunk
            && th.freelist_pages == fh.freelist_pages
            && th.schema_cookie == fh.schema_cookie
            && th.schema_format == fh.schema_format
            && th.text_encoding == fh.text_encoding
            && th.user_version == fh.user_version
            && th.application_id == fh.application_id;
        let tag1_main = Tag {
            page: PageId { raw: 1 },
            version: VersionKey::Main(p.snap.main_epoch),
        };
        let header_only_page1 = matches!(p.lease.scope, LeaseScope::PrivateVolume)
            && !wal
            && !schema_body
            && !materializing
            && remaining > 0
            && committed >= 1
            && last >= committed
            && last <= MAX_DB_PAGES
            && matches!(p.snap.base, Base::Main)
            && matches!(p.snap.head.extent, Extent::Stored(_))
            && p.snap.head.rest.writer == VS_WRITER
            && matches!(p.snap.head.rest.count, CountWord::Valid)
            && to.rest == p.snap.head.rest
            && header_only_fields
            && resident(&p.pool, tag1_main).is_some()
            && head_of(p, PageId { raw: 1 })?.is_none();
        if header_only_page1 {
            let _ = geometry(th.page_size, th.reserved)?;
            return Ok(Some(seal_dirty(p, to, remaining, true)?));
        }
        if !schema_body && committed >= 1 {
            let tag1 = resolve_tag(p, PageId { raw: 1 }, VisibilityAt::Committed)?;
            if let Some(c1) = resident(&p.pool, tag1) {
                {
                    let ceiling = p.pool.ceiling;
                    note_superseded(&mut p.edits, ceiling, c1)
                };
            }
        }
        let permit = permit_page(p, PageId { raw: 1 }, WriteCause::Existing)?;
        let w = writable(p, permit)?;
        write_header(p, w, to)?;
        Ok(Some(seal_dirty(p, to, remaining + 1, false)?))
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

/// Freeze the ordered dirty set of exactly `changed` heads.
pub fn seal_dirty(
    p: &mut Pager,
    to: Head,
    changed: u64,
    header_only_page1: bool,
) -> Result<Sealed, Error> {
    let d = p.edits.heads;
    if d.count != changed {
        return Err(Error::Corrupt);
    }
    if !matches!(p.lease.scope, LeaseScope::PrivateVolume) {
        order_dir(&mut p.work, d)?;
    }
    set_phase(p, Phase::Sealed)?;
    Ok(Sealed {
        lease: p.lease.id,
        snapshot: p.snap.id,
        revision: p.mutation,
        from: p.snap.head,
        to,
        changed,
        header_only_page1,
    })
}

pub fn in_transaction(p: &Pager) -> bool {
    !p.edits.levels.is_empty()
}

pub fn is_virtual(p: &Pager) -> bool {
    matches!(p.snap.head.extent, Extent::Virtual)
}

pub fn phase_name(p: &Pager) -> String {
    match p.phase {
        Phase::Opening => "Opening".to_string(),
        Phase::Snapshot => "Snapshot".to_string(),
        Phase::Editing => "Editing".to_string(),
        Phase::Sealed => "Sealed".to_string(),
        Phase::Appending => "Appending".to_string(),
        Phase::Armed => "Armed".to_string(),
        Phase::Installing => "Installing".to_string(),
        Phase::Published => "Published".to_string(),
        Phase::Checkpointing => "Checkpointing".to_string(),
        Phase::Poisoned => "Poisoned".to_string(),
    }
}

/// The workspace's private I/O counters, for probes and judges.
pub fn private_io(p: &Pager) -> PrivateIo {
    p.work.io
}

pub fn sealed_from(batch: &Sealed) -> Head {
    batch.from
}

pub fn sealed_to(batch: &Sealed) -> Head {
    batch.to
}

pub fn sealed_changed(batch: &Sealed) -> u64 {
    batch.changed
}

pub fn check_batch(p: &Pager, batch: &Sealed) -> Result<(), Error> {
    if batch.lease != p.lease.id || batch.snapshot != p.snap.id || batch.revision != p.mutation {
        return Err(Error::Corrupt);
    }
    let ok = matches!(
        p.phase,
        Phase::Sealed | Phase::Appending | Phase::Armed | Phase::Installing
    );
    if !ok || p.edits.heads.count != batch.changed || p.edits.live != Some(batch.to) {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn dirty_scan(p: &Pager, batch: &Sealed) -> Result<DirtyScan, Error> {
    check_batch(p, batch)?;
    Ok(DirtyScan {
        iter: scan_dir(p.edits.heads),
        last: None,
    })
}

/// Strictly increasing non-1 pages, then page 1, when dirty, exactly once and last.
/// Only page IDs are returned, so a pass may evict and fault bodies.
pub fn next_dirty(
    p: &mut Pager,
    batch: &Sealed,
    scan: &mut DirtyScan,
) -> Result<Option<PageId>, Error> {
    check_batch(p, batch)?;
    let d = p.edits.heads;
    loop {
        let mut it = scan.iter;
        let step = next_entry(&mut p.work, d, &mut it)?;
        scan.iter = it;
        match step {
            Some((page, entry)) => {
                let Entry::Head(v) = entry else {
                    return Err(Error::Corrupt);
                };
                if page.raw != 1 {
                    scan.last = Some(v);
                    return Ok(Some(page));
                }
            }
            None => {
                let Some(one) = head_of(p, PageId { raw: 1 })? else {
                    return Ok(None);
                };
                if scan.last == Some(one) {
                    return Ok(None);
                }
                scan.last = Some(one);
                return Ok(Some(PageId { raw: 1 }));
            }
        }
    }
}

// ---- publication dispatch ---------------------------------------------------
pub fn publish_mode(p: &Pager) -> MainMode {
    if matches!(p.snap.base, Base::Wal(_)) {
        return MainMode::Wal;
    }
    MainMode::Rollback
}

pub fn all_dirty_resident(p: &mut Pager, batch: &Sealed) -> Result<bool, Error> {
    if p.edits.heads.count > p.pool.ceiling as u64 {
        return Ok(false);
    }
    if batch.header_only_page1 {
        let tag1 = Tag {
            page: PageId { raw: 1 },
            version: VersionKey::Main(p.snap.main_epoch),
        };
        if resident(&p.pool, tag1).is_none() {
            return Ok(false);
        }
    }
    let d = p.edits.heads;
    let mut it = scan_dir(d);
    let mut seen = 0u64;
    loop {
        let Some((id, entry)) = next_entry_raw(&mut p.work, d, &mut it)? else {
            break;
        };
        let Entry::Head(v) = entry else {
            return Err(Error::Corrupt);
        };
        if v.raw == 0 {
            return Err(Error::Corrupt);
        }
        if resident(&p.pool, private_tag(id, v)).is_none() {
            return Ok(false);
        }
        seen += 1;
    }
    if seen != batch.changed {
        return Err(Error::Corrupt);
    }
    Ok(true)
}

#[derive(Clone, Copy, Debug)]
pub struct SuccessorOptions {
    pub header_only_page1: bool,
    pub lazy_memory: bool,
}

/// Install the published head as the new protected snapshot: fresh
/// snapshot (and main) epochs, retained private frames rekeyed to their
/// committed tags, private state dropped, proof carried to the successor.
pub fn install_successor(p: &mut Pager, to: Head, mode: MainMode) -> Result<(), Error> {
    install_successor_with(
        p,
        to,
        mode,
        SuccessorOptions {
            header_only_page1: false,
            lazy_memory: false,
        },
    )
}

pub fn install_successor_with(
    p: &mut Pager,
    to: Head,
    mode: MainMode,
    opts: SuccessorOptions,
) -> Result<(), Error> {
    let header_only_page1 = opts.header_only_page1;
    let lazy_memory = opts.lazy_memory;
    set_phase(p, Phase::Published)?;
    let private_main =
        matches!(p.lease.scope, LeaseScope::PrivateVolume) && matches!(mode, MainMode::Rollback);
    // A private volume is only modified by install_memory (or lazy pool frames)
    // on p.edits.heads. When it stays on .Main without shrinking, keep main_epoch
    // stable so unchanged cached pages remain live hits instead of being orphaned
    // until the pool hits its ceiling.
    let keep_main = private_main
        && matches!(p.snap.base, Base::Main)
        && extent_pages(to) >= extent_pages(p.snap.head);
    if (header_only_page1 || lazy_memory) && !keep_main {
        return Err(Error::Corrupt);
    }
    p.snap.head = to;
    p.snap.id = tick(&mut p.clock)?;
    if matches!(mode, MainMode::Rollback) {
        if !keep_main {
            p.snap.main_epoch = tick(&mut p.clock)?;
        }
        p.snap.main_bytes = if matches!(p.lease.scope, LeaseScope::PrivateVolume) {
            extent_pages(to) * p.pool.geometry.size
        } else {
            slot_len(p.files.main)?
        };
        p.snap.base = Base::Main;
    }
    // Retire any read-ahead window backed by p.io.read (matching undo_journal):
    // when keep_main holds, Main(main_epoch) tags would otherwise still match
    // overwritten pages after a frame eviction, and .Window cursors key on stamp.
    if private_main {
        p.io.proof_run = None;
    }
    if header_only_page1 {
        let tag1 = Tag {
            page: PageId { raw: 1 },
            version: VersionKey::Main(p.snap.main_epoch),
        };
        forget_proven(&mut p.pool, tag1);
        match resident(&p.pool, tag1) {
            Some(t1) => {
                let idx = t1.slot.raw as u64;
                if (p.pool.slabs[idx as usize].len() as u64) < DB_HEADER_LEN
                    || to.header.page_count > MAX_DB_PAGES
                {
                    return Err(Error::Corrupt);
                }
                patch_header_12(&mut p.pool.slabs[idx as usize], to);
                let stamped = restamp(p, t1.slot)?;
                let Some(f0) = p.pool.frames[idx as usize] else {
                    return Err(Error::Corrupt);
                };
                let mut f = f0;
                f.incarnation = stamped.content;
                if lazy_memory && !f.memory_dirty {
                    f.memory_dirty = true;
                    p.pool.memory_dirty_count += 1;
                }
                p.pool.frames[idx as usize] = Some(f);
            }
            None => {
                if lazy_memory {
                    return Err(Error::Corrupt);
                }
            }
        }
    }
    let d = p.edits.heads;
    let mut it = scan_dir(d);
    loop {
        let Some((page, entry)) = next_entry_raw(&mut p.work, d, &mut it)? else {
            break;
        };
        let Entry::Head(v) = entry else {
            return Err(Error::Corrupt);
        };
        let mine = private_tag(page, v);
        if keep_main {
            let tag = Tag {
                page,
                version: VersionKey::Main(p.snap.main_epoch),
            };
            // Drop any prior Main(main_epoch) frame before probing mine (so
            // unlink_bucket cannot stale the bucket index, spilled dirty pages
            // drop their stale base, and retag installs mine and calls forget_proven).
            invalidate(&mut p.pool, tag);
            let at_opt = bucket(&p.pool, mine);
            let has_mine = match at_opt {
                Some(at) => p.pool.buckets[at as usize].frame.raw != NO_FRAME,
                None => false,
            };
            if !has_mine {
                forget_proven(&mut p.pool, tag);
                if lazy_memory {
                    return Err(Error::Corrupt);
                }
                continue;
            }
            let Some(at) = at_opt else {
                return Err(Error::Corrupt);
            };
            let slot = p.pool.buckets[at as usize].frame;
            let stamp = tick(&mut p.clock)?;
            let _ = retag_bucket_hashed(&mut p.pool, at, tag, tag_hash(tag), stamp, true)?;
            if lazy_memory {
                let idx = slot.raw as u64;
                let Some(f0) = p.pool.frames[idx as usize] else {
                    return Err(Error::Corrupt);
                };
                if f0.tag.page.raw != page.raw || f0.memory_dirty {
                    return Err(Error::Corrupt);
                }
                let mut f = f0;
                f.memory_dirty = true;
                p.pool.frames[idx as usize] = Some(f);
                p.pool.memory_dirty_count += 1;
            }
        } else {
            let Some(at) = bucket(&p.pool, mine) else {
                continue;
            };
            if p.pool.buckets[at as usize].frame.raw == NO_FRAME {
                continue;
            }
            let tag = if private_main {
                Tag {
                    page,
                    version: VersionKey::Main(p.snap.main_epoch),
                }
            } else {
                resolve_tag(p, page, VisibilityAt::Committed)?
            };
            let stamp = tick(&mut p.clock)?;
            let _ = retag_bucket_hashed(&mut p.pool, at, tag, tag_hash(tag), stamp, true)?;
        }
    }
    for i in 0..p.edits.superseded.len() as u64 {
        let s = p.edits.superseded[i as usize];
        let slot = s.slot as u64;
        if slot < p.pool.frames.len() as u64
            && let Some(f) = p.pool.frames[slot as usize]
            && f.incarnation.raw == s.incarnation.raw
            && f.tag.page.raw == s.page
            && !matches!(f.tag.version, VersionKey::Private(_))
        {
            let tag = f.tag;
            invalidate(&mut p.pool, tag);
        }
    }
    if private_main && !keep_main {
        let cur_main = p.snap.main_epoch.raw;
        for i in 0..p.pool.frames.len() as u64 {
            if let Some(f) = p.pool.frames[i as usize] {
                let stale = match f.tag.version {
                    VersionKey::Main(e) => e.raw != cur_main,
                    VersionKey::Virtual(_) => true,
                    _ => false,
                };
                if stale {
                    let tag = f.tag;
                    invalidate(&mut p.pool, tag);
                }
            }
        }
    }
    clear_private(p)?;
    p.proof = Proof::Closed(p.lease.id, p.snap.id);
    p.observed.successors += 1;
    set_phase(p, Phase::Snapshot)
}

/// Whether a commit's caller ran verify_commit_names since the last client
/// boundary, just before the seal.
#[derive(Clone, Copy, Debug)]
pub enum NameProof {
    Unproved,
    Proved,
}

/// The only consumer of a successful seal. WAL appends through wal_write;
/// rollback mode arms, installs and retires through undo_journal; a private
/// volume, which nobody else can open or recover, copies into memory. Any
/// failure after the right enters a publisher poisons the pager: a later
/// opener decides which complete transaction the files hold.
pub fn publish(p: &mut Pager, batch: Sealed, config: Settings) -> Result<(), Error> {
    publish_after(p, batch, config, NameProof::Unproved)
}

/// An EXCLUSIVE WAL lease whose names its committer proved through
/// check_lease is not looked up twice.
pub fn publish_after(
    p: &mut Pager,
    batch: Sealed,
    config: Settings,
    names: NameProof,
) -> Result<(), Error> {
    let mode = publish_mode(p);
    let mut lazy_memory = false;
    if let Err(e) = 'try_1: {
        match check_batch(p, &batch) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        if !matches!(p.phase, Phase::Sealed) {
            break 'try_1 Err(Error::Corrupt);
        }
        if batch.header_only_page1
            && !(matches!(p.lease.scope, LeaseScope::PrivateVolume)
                && matches!(mode, MainMode::Rollback))
        {
            break 'try_1 Err(Error::Corrupt);
        }
        if matches!(names, NameProof::Unproved) || !exclusive_wal(p) {
            match check_lease(p) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        if matches!(mode, MainMode::Wal) {
            match set_phase(p, Phase::Appending) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let _ = match append_log(p, &batch, config) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        } else if matches!(p.lease.scope, LeaseScope::PrivateVolume) {
            match set_phase(p, Phase::Installing) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let keep_main = matches!(p.snap.base, Base::Main)
                && extent_pages(batch.to) >= extent_pages(p.snap.head);
            if keep_main
                && (match all_dirty_resident(p, &batch) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                })
            {
                lazy_memory = true;
            } else {
                match flush_memory(p) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match install_memory(p, &batch) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
            }
        } else {
            match set_phase(p, Phase::Armed) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match arm_undo(p, &batch, config.sync) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match set_phase(p, Phase::Installing) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match install_dirty(p, &batch, config.sync) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match retire_undo(p, config.sync) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        if matches!(p.phase, Phase::Poisoned) {
            break 'try_1 Err(Error::Io);
        }
        Ok(())
    } {
        abort_sealed(p, batch);
        release_tx_locks(p);
        return Err(e);
    }
    let Sealed {
        lease: _,
        snapshot: _,
        revision: _,
        from: _,
        to,
        changed: _,
        header_only_page1,
    } = batch;
    if let Err(e) = install_successor_with(
        p,
        to,
        mode,
        SuccessorOptions {
            header_only_page1,
            lazy_memory,
        },
    ) {
        p.phase = Phase::Poisoned;
        release_tx_locks(p);
        return Err(e);
    }
    if matches!(mode, MainMode::Wal) {
        auto_checkpoint_after_commit(p, config)?;
    };
    Ok(())
}

/// One stable drain of a descriptor; Darwin may fall back to fsync at
/// this pin (strict media is a proposed std extension).
pub fn stable(fd: Fd) -> Result<(), Error> {
    fs::sync(fd, SyncMode::Stable).map_err(|e| io_to_err(&e))?;
    Ok(())
}

/// Drain the actual parent directory of a name.
pub fn sync_parent(path: &str) -> Result<(), Error> {
    let dir = fs::parent(path).unwrap_or(".");
    let at = if dir.is_empty() { "." } else { dir };
    fs::sync_dir_os(at).map_err(|e| io_to_err(&e))?;
    Ok(())
}
