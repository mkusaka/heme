//! Translated from `std.sim`.
pub use crate::made::sim_cut_sweep_target as cut_sweep_target;
pub use crate::made::sim_disk as disk;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sim/fs.blood
/// A fresh `SimFs` behind a lock for each `provide`; a crash outlives the `std.sys.SimFs`
/// provides inside it, as a disk outlives the process.
pub struct SimDisk {
    fs: std::sync::Arc<rt::sync::Mutex<rt::made::types::SimFs>>,
}
impl SimDisk {
    pub fn provide() -> rt::service::Provided {
        let fs = std::sync::Arc::new(rt::sync::Mutex::new(rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 0,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        })));
        let layer = std::sync::Arc::new(Self { fs });
        rt::sim::DISK.provide(layer)
    }
}
impl Disk for SimDisk {
    fn run(&self, op: &SimOp) -> Result<SimOut, IoError> {
        let mut got: Result<SimOut, IoError> = Err(rt::simfs_odd());
        (|m: &mut rt::made::types::SimFs| -> () {
            got = match 'try_1: {
                Ok(Ok(match rt::sim::sim_fs_run(m, op) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }))
            } {
                Ok(v) => v,
                Err(e) => Err(e),
            };
        })(&mut *self.fs.lock());
        match got {
            Ok(value) => Ok(value),
            Err(error) => Err(error),
        }
    }
    fn crash(&self, seed: u64) {
        (|m: &mut rt::made::types::SimFs| rt::sim::sim_fs_crash(m, seed))(&mut *self.fs.lock());
    }
    fn crash_from(&self, t: &mut Tape) {
        (|m: &mut rt::made::types::SimFs| rt::sim::sim_fs_crash_from(m, t))(&mut *self.fs.lock());
    }
    fn faults(&self, f: SimFsFaults) {
        (|m: &mut rt::made::types::SimFs| rt::simfs_set_faults(m, f))(&mut *self.fs.lock());
    }
    fn faults_from(&self, t: &mut Tape, max_eio_op: u64, max_space: u64) {
        let f: SimFsFaults = rt::sim::sim_fs_faults_from(t, max_eio_op, max_space);
        (|m: &mut rt::made::types::SimFs| rt::simfs_set_faults(m, f))(&mut *self.fs.lock());
    }
}

// std/sim/fs.blood
pub fn mem_tree_symlink(fs: &mut MemTree, link_path: &str, target: &str) -> Result<(), IoError> {
    let p: Str = rt::memtree_symlink_path(fs, link_path, target)?;
    fs.links.insert(p, rt::owned(&target));
    Ok(())
}

// std/sim/fs.blood
/// An empty `SimFs` (`"/"` and `"."` in both tiers) that injects `faults`.
pub fn sim_fs(faults: SimFsFaults) -> rt::made::types::SimFs {
    SimFs {
        live: rt::sim::mem_tree(),
        disk: rt::sim::mem_tree(),
        ino: rt::Map::new(),
        disk_ino: rt::Map::new(),
        synced: rt::Map::new(),
        files_by_id: rt::Map::new(),
        pending: Vec::new(),
        fds: Vec::new(),
        ranges: Vec::new(),
        next_id: 0,
        ops: 0,
        faults,
        edges: 0,
        cut_at: 0,
        cut_before: false,
        cut_hit: false,
        disk_link_ino: rt::Map::new(),
        disk_dir_ino: rt::Map::new(),
        mtime_by_id: rt::Map::new(),
        disk_mtime: rt::Map::new(),
        clock_ns: 0,
        pending_exchanges: Vec::new(),
        same_parent_origins: Vec::new(),
        next_seq: 1,
        free_fds: Vec::new(),
        diverged_inodes: rt::Set::new(),
        dirty_sync: rt::Map::new(),
        has_unlinked_open: false,
        read_ops: 0,
        meta_ops: 0,
        eintr_ops: 0,
        write_ops: 0,
        ordered_epoch: 0,
        barriers: Vec::new(),
    }
}

// std/sim/fs.blood
/// Replay every mutating write/sync/rename-style edge of `run` through the `std.sim.Disk` and
/// `std.sys.SimFs` in scope, so a crash test is one call instead of a hand-rolled `Cuts`/`Process`
/// harness:
///
/// 1. `setup` establishes the pre-operation state on a fresh disk (its edges are not swept).
/// 2. A baseline `run` records how many mutating edges it makes.
/// 3. After a completed run, every crash seed in `0..CUT_CRASH_SEEDS` replays a power loss, so
///    unsynced directory entries and dirty bytes are dropped or torn even when `run` returned
///    success.
/// 4. For every edge `1..=N`, the disk resets, `setup` runs again, the operation is cut *before*
///    then *after* that edge, and each crash seed replays a power loss (names land or drop, dirty
///    bytes stay durable, land whole, or tear).
/// 5. `verify` checks every recovered tree; a durable writer must accept the old or new bytes,
///    never a torn or missing result.
///
/// A cut is signalled as an ordinary `IoError` (`Other { code: 91 }`), so an operation stops at
/// the edge without a trap or a `std.sys.Process` dependency. Once a cut fires, every further
/// mutating or sync op fails the same way, so an `errdefer` cleanup cannot hide a temp file.
/// The sweep records the first failing edge and continues; a failure after a completed run
/// reports `first_bad() == (0, true)`.
pub fn sim_fs_cut_sweep() -> Result<CutSweep, IoError> {
    let mut edges: u64 = 0;
    let mut checks: u64 = 0;
    let mut passed: bool = true;
    let mut baseline_ok: bool = false;
    let mut bad_at: u64 = 0;
    let mut bad_before: bool = false;
    let mut has_bad: bool = false;
    let _ = rt::sim::disk::run(&SimOp::Reset)?;
    rt::sim::cut_sweep_target::setup()?;
    let _ = rt::sim::disk::run(&SimOp::Cut {
        at: 0,
        before: false,
    })?;
    baseline_ok = match 'try_1: {
        match rt::sim::cut_sweep_target::run() {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(e) => {
            let _ = e;
            false
        }
    };
    if baseline_ok {
        match rt::sim::disk::run(&SimOp::CutState)? {
            SimOut::Cut { edges: n, .. } => {
                edges = n;
            }
            _ => {}
        }
        // A successful run still has to survive a power loss: unsynced names and dirty file
        // bytes may land late, so the committed state is replayed even when no edge cut fires.
        // A successful run still has to survive a power loss: unsynced names and dirty file
        // bytes may land late, so the committed state is replayed even when no edge cut fires.
        for seed in 0u64..rt::sim::CUT_CRASH_SEEDS {
            checks += 1;
            let _ = rt::sim::disk::run(&SimOp::Reset)?;
            rt::sim::cut_sweep_target::setup()?;
            let _ = rt::sim::disk::run(&SimOp::Cut {
                at: 0,
                before: false,
            })?;
            let ran: bool = match 'try_3: {
                match rt::sim::cut_sweep_target::run() {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(e) => {
                    let _ = e;
                    false
                }
            };
            if !ran {
                passed = false;
                if !has_bad {
                    has_bad = true;
                    bad_before = true;
                }
            } else {
                let _ = rt::sim::disk::run(&SimOp::CutCrash(seed))?;
                let ok: bool = match rt::sim::cut_sweep_target::verify() {
                    Ok(v) => v,
                    Err(e) => {
                        let _ = e;
                        false
                    }
                };
                if !ok {
                    passed = false;
                    if !has_bad {
                        has_bad = true;
                        bad_before = true;
                    }
                }
            }
        }
        for k in 1u64..edges + 1 {
            for &before in [true, false].iter() {
                for seed in 0u64..rt::sim::CUT_CRASH_SEEDS {
                    checks += 1;
                    let _ = rt::sim::disk::run(&SimOp::Reset)?;
                    rt::sim::cut_sweep_target::setup()?;
                    let _ = rt::sim::disk::run(&SimOp::Cut { at: k, before })?;
                    let _ = match 'try_7: {
                        match rt::sim::cut_sweep_target::run() {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        Ok(true)
                    } {
                        Ok(v) => v,
                        Err(e) => {
                            let _ = e;
                            false
                        }
                    };
                    let hit: bool = match rt::sim::disk::run(&SimOp::CutState)? {
                        SimOut::Cut { hit, .. } => hit,
                        _ => false,
                    };
                    if !hit {
                        passed = false;
                        if !has_bad {
                            has_bad = true;
                            bad_at = k;
                            bad_before = before;
                        }
                    } else {
                        let _ = rt::sim::disk::run(&SimOp::CutCrash(seed))?;
                        let ok: bool = match rt::sim::cut_sweep_target::verify() {
                            Ok(v) => v,
                            Err(e) => {
                                let _ = e;
                                false
                            }
                        };
                        if !ok {
                            passed = false;
                            if !has_bad {
                                has_bad = true;
                                bad_at = k;
                                bad_before = before;
                            }
                        }
                    }
                }
            }
        }
    } else {
        passed = false;
    }
    Ok(CutSweep {
        edges,
        checks,
        passed,
        baseline_ok,
        first_bad_at: bad_at,
        first_bad_before: bad_before,
    })
}

// std/sim/fs.blood
/// Runs `op` against `fs`, as the host would.
pub fn sim_fs_run(fs: &mut SimFs, op: &SimOp) -> Result<SimOut, IoError> {
    let edges_before: u64 = fs.edges;
    let mut mutated: bool = false;
    let end_1__ = 'defer_1: {
        match op {
            SimOp::Reset => {
                *fs = rt::sim::sim_fs(SimFsFaults {
                    eio_at: 0,
                    space: 0,
                    eintr_mask: 0,
                    read_eio_at: 0,
                    meta_eio_at: 0,
                    short_write_at: 0,
                    drop_dirty_on_sync_eio: false,
                    ordered_volatile: false,
                    subsector_tear: false,
                });
                Ok(SimOut::Done)
            }
            SimOp::Cut { at, before } => {
                fs.edges = 0;
                fs.cut_at = *at;
                fs.cut_before = *before;
                fs.cut_hit = false;
                Ok(SimOut::Done)
            }
            SimOp::CutState => Ok(SimOut::Cut {
                edges: fs.edges,
                hit: fs.cut_hit,
            }),
            SimOp::CutCrash(seed) => {
                rt::sim::sim_fs_crash(fs, *seed);
                // The crash ends the cut episode: the recovered disk may be read or repaired until
                // the next Reset arms another one.
                // The crash ends the cut episode: the recovered disk may be read or repaired until
                // the next Reset arms another one.
                fs.cut_at = 0;
                fs.cut_hit = false;
                fs.edges = 0;
                Ok(SimOut::Done)
            }
            SimOp::Dump => Ok(rt::simfs_dump(fs)),
            SimOp::OrderedVolatile => Ok(SimOut::Flag(fs.faults.ordered_volatile)),
            SimOp::Read(path) => {
                match rt::simfs_check_path(path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_read_fault(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Bytes(
                    match rt::sim::mem_tree_read(&fs.live, path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    },
                ))
            }
            SimOp::Write { path, bytes } => {
                let wp: Str = match rt::sim::mem_tree_walk(&fs.live, path, true) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                if fs.live.dirs.contains(&wp) {
                    break 'defer_1 Err(rt::sys::io(IoKind::IsDir, path));
                }
                if rt::sim::mem_tree_has_trailing_slash(path) {
                    break 'defer_1 Err(rt::sys::io(IoKind::NotDir, path));
                }
                match rt::simfs_eintr(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_edge(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match {
                    let held = match rt::simfs_kept(fs, &wp) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    };
                    rt::simfs_fault(fs, path, held, bytes.len() as u64)
                } {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::sim::mem_tree_write(&mut fs.live, path, bytes) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                rt::simfs_drain_barriers(fs);
                let _ = fs.live.links.shift_remove(&wp);
                // Whole-file atomic replacement allocates a fresh inode so hardlinks and open fds stay on the old one.
                // Whole-file atomic replacement allocates a fresh inode so hardlinks and open fds stay on the old one.
                let old_id: Option<u64> = fs.ino.shift_remove(&wp);
                let id: u64 = rt::simfs_bind(fs, &wp);
                rt::simfs_drop_origin_at(fs, &wp);
                fs.synced.insert(id, rt::clone_vec(bytes));
                fs.files_by_id.insert(id, rt::clone_vec(bytes));
                rt::simfs_sync_dir_with(fs, &rt::simfs_parent(&wp), old_id, SimMtimeMode::Sync);
                rt::simfs_prune(fs);
                match rt::simfs_edge_done(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::List(path) => {
                match rt::simfs_check_path(path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_meta_fault(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Entries(
                    match rt::sim::mem_tree_list(&fs.live, path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    },
                ))
            }
            SimOp::Stat(path) => {
                match rt::simfs_check_path(path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_meta_fault(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Meta(match rt::simfs_stat(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                }))
            }
            SimOp::Remove(path) => {
                match rt::simfs_check_path(path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_edge(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_meta_fault(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::sim::mem_tree_remove(&mut fs.live, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                rt::simfs_prune(fs);
                match rt::simfs_edge_done(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::Rename { from, to } => {
                match rt::memtree_reject_dot_leaf(from) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::memtree_reject_dot_leaf(to) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                let f: Str = match rt::sim::mem_tree_walk(&fs.live, from, true) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                let t: Str = match rt::sim::mem_tree_walk(&fs.live, to, true) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, from) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_edge(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_meta_fault(fs, from) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                if fs.live.dirs.contains(&f) {
                    match rt::simfs_rename_dir(fs, &f, &t, from, to) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    };
                    if f != t {
                        rt::simfs_prune(fs);
                    }
                } else {
                    let was_file: bool = fs.live.files.contains(&f);
                    let was_link: bool = fs.live.links.contains(&f);
                    let fid: u64 = match fs.ino.get_view(&f) {
                        Some(id) => *id,
                        None => 0,
                    };
                    let tid: u64 = match fs.ino.get_view(&t) {
                        Some(id) => *id,
                        None => 0,
                    };
                    let same_ino: bool = f != t
                        && fid != 0
                        && tid == fid
                        && ((was_file && fs.live.files.contains(&t))
                            || (was_link && fs.live.links.contains(&t)));
                    if !same_ino {
                        let src_id: u64 = if f != t && (was_file || was_link) {
                            rt::simfs_bind(fs, &f)
                        } else {
                            0
                        };
                        match rt::sim::mem_tree_rename(&mut fs.live, from, to) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e),
                        };
                        if f != t {
                            if was_file {
                                let _ = fs.live.links.shift_remove(&t);
                            } else if was_link {
                                let _ = fs.live.files.shift_remove(&t);
                            }
                            let _ = fs.ino.shift_remove(&f);
                            if src_id != 0 {
                                fs.ino.insert(t.clone(), src_id);
                                if rt::simfs_parent(&f) != rt::simfs_parent(&t) {
                                    rt::simfs_drop_origin_at(fs, &t);
                                    rt::simfs_flush_same_parent_origin(fs, &f, src_id, was_link);
                                    let seq: u64 = rt::simfs_next_seq(fs);
                                    fs.pending.push(SimRename {
                                        from: f.clone(),
                                        id: src_id,
                                        seq,
                                        from_origin: false,
                                        is_link: false,
                                    });
                                } else {
                                    if !fs.same_parent_origins.is_empty() {
                                        let mut origins: Vec<SimOrigin> =
                                            std::mem::take(&mut fs.same_parent_origins);
                                        for i in 0u64..origins.len() as u64 {
                                            let mut o: SimOrigin = std::mem::replace(
                                                &mut origins[i as usize],
                                                SimOrigin {
                                                    from: Str::new(),
                                                    cur: Str::new(),
                                                    id: 0,
                                                    seq: 0,
                                                },
                                            );
                                            if o.cur == t {
                                                continue;
                                            } else if o.cur == f && o.id == src_id {
                                                if t != o.from {
                                                    o.cur = t.clone();
                                                    fs.same_parent_origins.push(o);
                                                }
                                            } else {
                                                fs.same_parent_origins.push(o);
                                            }
                                        }
                                    }
                                    if rt::simfs_path_may_be_durable_id(fs, &f, src_id, was_link) {
                                        let seq: u64 = rt::simfs_next_seq(fs);
                                        fs.same_parent_origins.push(SimOrigin {
                                            from: f.clone(),
                                            cur: t.clone(),
                                            id: src_id,
                                            seq,
                                        });
                                    }
                                }
                            }
                            rt::simfs_prune(fs);
                        }
                    }
                }
                match rt::simfs_edge_done(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::Exchange { from, to } => {
                let (f, t) = match rt::memtree_exchange_paths(&fs.live, from, to) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, from) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_edge(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_meta_fault(fs, from) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                if f != t {
                    let f_is_dir: bool = fs.live.dirs.contains(&f);
                    let t_is_dir: bool = fs.live.dirs.contains(&t);
                    let f_is_file: bool = fs.live.files.contains(&f);
                    let t_is_file: bool = fs.live.files.contains(&t);
                    let f_is_link: bool = fs.live.links.contains(&f);
                    let t_is_link: bool = fs.live.links.contains(&t);
                    let fid0: u64 = match fs.ino.get_view(&f) {
                        Some(id) => *id,
                        None => 0,
                    };
                    let tid0: u64 = match fs.ino.get_view(&t) {
                        Some(id) => *id,
                        None => 0,
                    };
                    let same_ino: bool = fid0 != 0
                        && tid0 == fid0
                        && ((f_is_file && t_is_file) || (f_is_link && t_is_link));
                    if !same_ino {
                        let id_f: u64 = rt::simfs_bind(fs, &f);
                        let id_t: u64 = rt::simfs_bind(fs, &t);
                        rt::memtree_swap_checked(&mut fs.live, &f, &t, f_is_dir, t_is_dir);
                        rt::memtree_exchange_ino(&mut fs.ino, &f, &t, f_is_dir, t_is_dir);
                        // Record both halves in `pending` unconditionally and link both inodes and
                        // parent directories in `pending_exchanges` so any sync touching either inode
                        // or either directory reconciles both sides together without dropping or
                        // duplicating an entry on crash.
                        // Record both halves in `pending` unconditionally and link both inodes and
                        // parent directories in `pending_exchanges` so any sync touching either inode
                        // or either directory reconciles both sides together without dropping or
                        // duplicating an entry on crash.
                        rt::simfs_flush_same_parent_origin(fs, &f, id_f, f_is_link);
                        rt::simfs_flush_same_parent_origin(fs, &t, id_t, t_is_link);
                        if (f_is_dir || t_is_dir) && !fs.same_parent_origins.is_empty() {
                            for i in 0u64..fs.same_parent_origins.len() as u64 {
                                let c = &fs.same_parent_origins[i as usize].cur;
                                if f_is_dir && rt::simfs_under(c, &f) {
                                    fs.same_parent_origins[i as usize].cur =
                                        rt::sim::mem_tree_moved(c, &f, &t);
                                } else if t_is_dir && rt::simfs_under(c, &t) {
                                    fs.same_parent_origins[i as usize].cur =
                                        rt::sim::mem_tree_moved(c, &t, &f);
                                }
                            }
                        }
                        let seq_f: u64 = rt::simfs_next_seq(fs);
                        let seq_t: u64 = rt::simfs_next_seq(fs);
                        let seq_ex: u64 = rt::simfs_next_seq(fs);
                        fs.pending.push(SimRename {
                            from: f.clone(),
                            id: id_f,
                            seq: seq_f,
                            from_origin: false,
                            is_link: false,
                        });
                        fs.pending.push(SimRename {
                            from: t.clone(),
                            id: id_t,
                            seq: seq_t,
                            from_origin: false,
                            is_link: false,
                        });
                        fs.pending_exchanges.push(SimExchange {
                            id_a: id_f,
                            id_b: id_t,
                            dir_a: rt::simfs_parent(&f),
                            dir_b: rt::simfs_parent(&t),
                            seq: seq_ex,
                        });
                    }
                }
                match rt::simfs_edge_done(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::Link { from, to } => {
                if from.is_empty() {
                    break 'defer_1 Err(rt::sys::io(IoKind::NotFound, from));
                }
                if to.is_empty() {
                    break 'defer_1 Err(rt::sys::io(IoKind::NotFound, to));
                }
                let f: Str = match rt::sim::mem_tree_walk(&fs.live, from, true) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                if fs.live.dirs.contains(&f) {
                    break 'defer_1 Err(rt::sys::io(IoKind::NotPermitted, from));
                }
                let was_file: bool = fs.live.files.contains(&f);
                let was_link: bool = fs.live.links.contains(&f);
                if !was_file && !was_link {
                    break 'defer_1 Err(rt::sys::io(IoKind::NotFound, from));
                }
                if rt::sim::mem_tree_has_trailing_slash(to) {
                    break 'defer_1 Err(rt::sys::io(IoKind::NotDir, to));
                }
                let t: Str = match rt::sim::mem_tree_walk(&fs.live, to, true) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                if rt::sim::mem_tree_has_dot_leaf(to) {
                    break 'defer_1 Err(rt::sys::io(IoKind::Exists, to));
                }
                if fs.live.files.contains(&t)
                    || fs.live.dirs.contains(&t)
                    || fs.live.links.contains(&t)
                {
                    break 'defer_1 Err(rt::sys::io(IoKind::Exists, to));
                }
                match rt::simfs_eintr(fs, from) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_edge(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_meta_fault(fs, from) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                let src_id: u64 = rt::simfs_bind(fs, &f);
                if was_file {
                    let bytes: Vec<u8> = fs.live.files.get_cloned(&f).unwrap_or_else(|| Vec::new());
                    match rt::sim::mem_tree_write(&mut fs.live, to, &bytes) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    };
                    if !fs.files_by_id.contains(&src_id) {
                        fs.files_by_id.insert(src_id, bytes);
                    }
                } else {
                    let target: Str = fs.live.links.get_cloned(&f).unwrap_or_default();
                    match rt::sim::mem_tree_symlink(&mut fs.live, to, &target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    };
                }
                fs.ino.insert(t, src_id);
                match rt::simfs_edge_done(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::Symlink { target, link } => {
                let p: Str = match rt::memtree_symlink_path(&fs.live, link, target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_edge(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_meta_fault(fs, link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                fs.live.links.insert(p.clone(), rt::owned(&target));
                let _ = rt::simfs_bind(fs, &p);
                match rt::simfs_edge_done(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::SetTimes {
                path,
                atime,
                mtime,
                follow,
            } => {
                let _ = *atime;
                let key: Str = match rt::sim::mem_tree_set_times_key(&fs.live, path, *follow) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_edge(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_meta_fault(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                if let Some(ns) = rt::sim::mem_tree_resolve_mtime(&mut fs.clock_ns, *mtime) {
                    let id: u64 = rt::simfs_bind(fs, &key);
                    rt::sim::mem_tree_store_mtime(&mut fs.mtime_by_id, id, ns);
                }
                match rt::simfs_edge_done(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::CreateDir(path) => {
                match rt::simfs_check_path(path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_edge(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_meta_fault(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::sim::mem_tree_create_dir(&mut fs.live, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                rt::simfs_dirs_land(fs);
                match rt::simfs_edge_done(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::ReadLink(path) => {
                match rt::simfs_check_path(path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Text(
                    match rt::sim::mem_tree_read_link(&fs.live, path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    },
                ))
            }
            SimOp::Resolve(path) => {
                match rt::simfs_check_path(path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Text(
                    match rt::sim::mem_tree_resolve(&fs.live, path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    },
                ))
            }
            SimOp::Exists(path) => {
                match rt::simfs_check_path(path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Flag(
                    match rt::sim::mem_tree_exists(&fs.live, path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    },
                ))
            }
            SimOp::MakeDirAll(path) => {
                match rt::simfs_check_path(path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_edge(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_meta_fault(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::sim::mem_tree_make_dir_all(&mut fs.live, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                rt::simfs_dirs_land(fs);
                match rt::simfs_edge_done(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::RemoveTree(path) => {
                match rt::simfs_check_path(path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_edge(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_meta_fault(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::sim::mem_tree_remove_tree(&mut fs.live, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                rt::simfs_prune(fs);
                match rt::simfs_edge_done(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::Open { path, how } => {
                match rt::simfs_check_path(path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                let mutates: bool = rt::simfs_open_mutates(*how);
                if mutates {
                    match rt::simfs_edge(fs) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    };
                }
                match rt::simfs_meta_fault(fs, path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                let raw: i32 = match rt::simfs_open(fs, path, *how) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                if mutates {
                    match rt::simfs_edge_done(fs) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    };
                }
                Ok(SimOut::Fd(raw))
            }
            SimOp::ReadSome(fd) => rt::simfs_read_some(fs, *fd, rt::sys::READ_SPARE),
            SimOp::ReadSomeMax { fd, max_bytes } => {
                if *max_bytes == 0 {
                    Ok(SimOut::Bytes(Vec::new()))
                } else {
                    let cap: u64 = if *max_bytes > rt::sys::READ_SPARE {
                        rt::sys::READ_SPARE
                    } else {
                        *max_bytes
                    };
                    rt::simfs_read_some(fs, *fd, cap)
                }
            }
            SimOp::ReadAt { fd, at, len } => {
                let d: SimFd = match rt::simfs_reader(fs, *fd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                if *at > rt::sys::MAX_FILE_LEN {
                    break 'defer_1 Err(rt::sys::io(IoKind::Invalid, &d.path));
                }
                match rt::simfs_eintr(fs, &d.path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_read_fault(fs, &d.path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Bytes(match rt::simfs_slice(fs, d.id, *at, *len) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                }))
            }
            SimOp::WriteAt { fd, at, bytes } => {
                let d: SimFd = match rt::simfs_fd(fs, *fd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                if d.dir {
                    break 'defer_1 Err(rt::sys::io(IoKind::IsDir, &d.path));
                }
                if matches!(
                    d.how,
                    OpenHow::Read
                        | OpenHow::ReadNonBlock
                        | OpenHow::ReadNonBlockNoFollow
                        | OpenHow::ReadCreate
                ) {
                    break 'defer_1 Err(rt::sys::io_of(libc::EBADF, &d.path));
                }
                if d.how == OpenHow::Append {
                    break 'defer_1 Err(rt::sys::io(IoKind::Invalid, &d.path));
                }
                if *at > rt::sys::MAX_FILE_LEN || bytes.len() as u64 > rt::sys::MAX_FILE_LEN - *at {
                    break 'defer_1 Err(rt::sys::io(IoKind::Invalid, &d.path));
                }
                let cur_len: u64 = match rt::simfs_bytes_len(fs, d.id) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, &d.path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_edge(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                if bytes.is_empty() {
                    match rt::simfs_fault(fs, &d.path, cur_len, cur_len) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    };
                    match rt::simfs_edge_done(fs) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    };
                    break 'defer_1 Ok(SimOut::Done);
                }
                let new_len: u64 = if *at + bytes.len() as u64 > cur_len {
                    *at + bytes.len() as u64
                } else {
                    cur_len
                };
                match rt::simfs_fault(fs, &d.path, cur_len, new_len) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                let short: bool =
                    rt::simfs_short_write(fs, d.id, *at, bytes, cur_len, &mut mutated);
                if short {
                    if mutated {
                        match rt::simfs_edge_done(fs) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e),
                        };
                    }
                    break 'defer_1 Err(rt::sys::io(IoKind::Other(libc::EIO), &d.path));
                }
                match rt::simfs_edge_done(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::WriteFd { fd, bytes } => {
                let mut d: SimFd = match rt::simfs_writer(fs, *fd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                let cur_len: u64 = match rt::simfs_bytes_len(fs, d.id) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                let at: u64 = if d.how == OpenHow::Append {
                    cur_len
                } else {
                    d.pos
                };
                if at > rt::sys::MAX_FILE_LEN || bytes.len() as u64 > rt::sys::MAX_FILE_LEN - at {
                    break 'defer_1 Err(rt::sys::io(IoKind::Invalid, &d.path));
                }
                let len: u64 = bytes.len() as u64;
                match rt::simfs_eintr(fs, &d.path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_edge(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                if len == 0 {
                    match rt::simfs_fault(fs, &d.path, cur_len, cur_len) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    };
                    match rt::simfs_edge_done(fs) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    };
                    break 'defer_1 Ok(SimOut::Done);
                }
                let new_len: u64 = if at + len > cur_len {
                    at + len
                } else {
                    cur_len
                };
                match rt::simfs_fault(fs, &d.path, cur_len, new_len) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                let short: bool = rt::simfs_short_write(fs, d.id, at, bytes, cur_len, &mut mutated);
                let err_path_own__;
                let err_path: &str = if short {
                    err_path_own__ = d.path.clone();
                    &*err_path_own__
                } else {
                    ""
                };
                d.pos = at + (if short { len / 2 } else { len });
                rt::simfs_set(fs, rt::simfs_slot(*fd), Some(d));
                if short {
                    if mutated {
                        match rt::simfs_edge_done(fs) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e),
                        };
                    }
                    break 'defer_1 Err(rt::sys::io(IoKind::Other(libc::EIO), err_path));
                }
                match rt::simfs_edge_done(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::Sync(fd) => {
                match rt::simfs_sync(fs, *fd, SyncMode::Stable, &mut mutated) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::SyncAs { fd, mode } => {
                match rt::simfs_sync(fs, *fd, *mode, &mut mutated) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::Lock { fd, how } => {
                let d: SimFd = match rt::simfs_fd(fs, *fd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::sim::mem_tree_lock(
                    &mut fs.fds,
                    &mut fs.ranges,
                    d,
                    rt::simfs_slot(*fd),
                    *how,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::StatFd(fd) => {
                let d: SimFd = match rt::simfs_fd(fs, *fd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, &d.path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_meta_fault(fs, &d.path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                let stat: Stat = if d.dir {
                    match rt::simfs_key_of(&fs.ino, d.id) {
                        Some(cur_path) => match rt::simfs_stat(fs, &cur_path) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e),
                        },
                        None => Stat {
                            kind: FileKind::Dir,
                            len: 0,
                            modified: rt::sim::mem_tree_get_mtime(&fs.mtime_by_id, d.id),
                            inode: d.id,
                            inode_hi: 0,
                            mode: 0,
                            dev: 0,
                            changed: Timestamp { ns: 0 },
                            nlink: 0,
                        },
                    }
                } else {
                    Stat {
                        kind: FileKind::File,
                        len: match rt::simfs_bytes_len(fs, d.id) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e),
                        },
                        modified: rt::sim::mem_tree_get_mtime(&fs.mtime_by_id, d.id),
                        inode: d.id,
                        nlink: rt::sim::mem_tree_nlink(&fs.ino, d.id),
                        inode_hi: 0,
                        mode: 0,
                        dev: 0,
                        changed: Timestamp { ns: 0 },
                    }
                };
                Ok(SimOut::Meta(stat))
            }
            SimOp::Truncate { fd, len } => {
                let d: SimFd = match rt::simfs_writer(fs, *fd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                let cur_len: u64 = match rt::simfs_bytes_len(fs, d.id) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, &d.path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_edge(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_fault(fs, &d.path, cur_len, *len) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                if *len > rt::sys::MAX_FILE_LEN {
                    break 'defer_1 Err(rt::sys::io(IoKind::Invalid, &d.path));
                }
                rt::simfs_truncate_inode(fs, d.id, *len);
                match rt::simfs_edge_done(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::SetTimesFd { fd, atime, mtime } => {
                let _ = *atime;
                let d: SimFd = match rt::simfs_fd(fs, *fd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_eintr(fs, &d.path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_edge(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                match rt::simfs_meta_fault(fs, &d.path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                if let Some(ns) = rt::sim::mem_tree_resolve_mtime(&mut fs.clock_ns, *mtime) {
                    rt::sim::mem_tree_store_mtime(&mut fs.mtime_by_id, d.id, ns);
                }
                match rt::simfs_edge_done(fs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                Ok(SimOut::Done)
            }
            SimOp::Close(fd) => {
                let slot: u64 = rt::simfs_slot(*fd);
                let closed_id: u64 = match rt::simfs_close_slot(fs, slot) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                };
                rt::sim::mem_tree_drop_ranges(&mut fs.ranges, slot);
                fs.free_fds.push(slot);
                if fs.has_unlinked_open || !rt::simfs_has_ino(&fs.ino, closed_id) {
                    rt::simfs_prune(fs);
                }
                Ok(SimOut::Done)
            }
        }
    };
    if end_1__.is_err() {
        if !fs.cut_hit && !mutated {
            fs.edges = edges_before;
        }
    }
    end_1__
}

// std/sim/fs.blood
/// The disk a `std.sys.SimFs` writes through: `run` one op, `crash` or `crash_from` it, or set
/// its `faults` directly or from a `std.Tape`.
pub trait Disk: Send + Sync {
    fn run(&self, op: &SimOp) -> Result<SimOut, IoError> {
        rt::service::undefined("std.sim.Disk.run")
    }
    fn crash(&self, seed: u64) {
        rt::service::undefined("std.sim.Disk.crash")
    }
    fn crash_from(&self, t: &mut Tape) {
        rt::service::undefined("std.sim.Disk.crash_from")
    }
    /// Replaces the fault policy. The operation counts carry on, except that a different
    /// `eintr_mask` restarts its own.
    fn faults(&self, f: SimFsFaults) {
        rt::service::undefined("std.sim.Disk.faults")
    }
    fn faults_from(&self, t: &mut Tape, max_eio_op: u64, max_space: u64) {
        rt::service::undefined("std.sim.Disk.faults_from")
    }
}
pub static DISK: rt::service::Service<dyn Disk> = rt::service::Service::new();

// std/sim/fs.blood
/// A power loss: each directory's unlanded names land or not, wholesale (a rename is atomic),
/// then each durable file whose live bytes never flushed keeps its durable bytes, the live
/// ones, or a torn prefix of the live ones over the durable tail, all drawn from `seed`.
/// Flushed bytes under landed names always survive. After it the disk is all there is: every
/// descriptor and lock is gone and live equals durable.
pub fn sim_fs_crash(fs: &mut SimFs, seed: u64) {
    let mut r: u64 = seed;
    let n_bar: u64 = fs.barriers.len() as u64;
    if n_bar > 0 {
        r = rt::hash::mix64(r.wrapping_add(rt::SIMFS_MIX));
        rt::simfs_select_barrier(fs, r % (n_bar + 1));
    }
    let subsector: bool = fs.faults.subsector_tear;
    for d in fs.live.dirs.items().iter() {
        r = rt::hash::mix64(r.wrapping_add(rt::SIMFS_MIX));
        if r % 2 == 1 {
            rt::simfs_sync_dir_with(fs, d, None, SimMtimeMode::Skip);
        }
    }
    for k in fs.disk.files.keys().iter() {
        let id: u64 = match fs.disk_ino.get_view(k) {
            Some(v) => *v,
            None => 0,
        };
        if let Some(cur) = rt::simfs_live_bytes_of(fs, k, id) {
            if let Some(base) = rt::simfs_dirty_base(&fs.disk.files, k, &cur) {
                r = rt::hash::mix64(r.wrapping_add(rt::SIMFS_MIX));
                fs.disk
                    .files
                    .insert(rt::owned(&k), rt::simfs_cut(base, cur, r, subsector));
            }
        }
    }
    rt::simfs_finish_crash(fs);
}

// std/sim/fs.blood
/// Tape-driven power loss: each directory's unlanded names land or drop (`t.pick(2)`, choice `0`
/// drops), and each dirty durable file keeps its durable bytes (`0`), lands whole (`1`), or tears
/// at a tape-drawn cut (`2`), making crash schedules replayable and shrinkable on `std.Tape`.
pub fn sim_fs_crash_from(fs: &mut SimFs, t: &mut Tape) {
    let n_bar: u64 = fs.barriers.len() as u64;
    if n_bar > 0 {
        rt::simfs_select_barrier(fs, t.pick(n_bar + 1));
    }
    let subsector: bool = fs.faults.subsector_tear;
    for d in fs.live.dirs.items().iter() {
        if t.pick(2) == 1 {
            rt::simfs_sync_dir_with(fs, d, None, SimMtimeMode::Skip);
        }
    }
    for k in fs.disk.files.keys().iter() {
        let id: u64 = match fs.disk_ino.get_view(k) {
            Some(v) => *v,
            None => 0,
        };
        if let Some(cur) = rt::simfs_live_bytes_of(fs, k, id) {
            if let Some(base) = rt::simfs_dirty_base(&fs.disk.files, k, &cur) {
                fs.disk
                    .files
                    .insert(rt::owned(&k), rt::simfs_cut_from(base, cur, t, subsector));
            }
        }
    }
    rt::simfs_finish_crash(fs);
}

// std/sim/fs.blood
/// Draws a `SimFsFaults` configuration from `t`: choice `0` disables each fault so shrinking
/// settles at a clean disk.
pub fn sim_fs_faults_from(t: &mut Tape, max_eio_op: u64, max_space: u64) -> SimFsFaults {
    let eio_at: u64 = if max_eio_op == 0 {
        0
    } else {
        t.pick(max_eio_op + 1)
    };
    let space: u64 = if max_space == 0 {
        0
    } else {
        t.pick(max_space + 1)
    };
    SimFsFaults {
        eio_at,
        space,
        eintr_mask: 0,
        read_eio_at: 0,
        meta_eio_at: 0,
        short_write_at: 0,
        drop_dirty_on_sync_eio: false,
        ordered_volatile: false,
        subsector_tear: false,
    }
}

// std/sim/fs.blood
/// A file's bytes as an owned `str`, or `Malformed` when they are not UTF-8.
pub fn mem_tree_text(bytes: &Vec<u8>) -> Result<Str, Malformed> {
    bytes_to_str(bytes)
}

// std/sim/fs.blood
/// A fresh `MemTree` with `"/"` and `"."` directories and no files.
pub fn mem_tree() -> MemTree {
    let mut dirs: Set<Str> = rt::Set::new();
    dirs.insert(Str::from(&*rt::path::ROOTS[0]));
    dirs.insert(Str::from(&*rt::path::ROOTS[1]));
    MemTree {
        files: rt::Map::new(),
        dirs,
        links: rt::Map::new(),
    }
}

// std/sim/fs.blood
/// Crash seeds one cut replays. Enough seeds touch base, whole-live and torn writeback plus both
/// directory-landing outcomes, while the order and count stay deterministic.
pub const CUT_CRASH_SEEDS: u64 = 16;

// std/sim/fs.blood
/// `std.sys.Fs.create_dir` over `fs`.
pub fn mem_tree_create_dir(fs: &mut MemTree, path: &str) -> Result<(), IoError> {
    let p: Str = rt::sim::mem_tree_walk(fs, path, false)?;
    if rt::sim::mem_tree_has_dot_leaf(path)
        || fs.dirs.contains(&p)
        || fs.files.contains(&p)
        || fs.links.contains(&p)
    {
        return Err(rt::sys::io(IoKind::Exists, path));
    }
    rt::sim::mem_tree_require_parent(fs, path, &p)?;
    fs.dirs.insert(p);
    Ok(())
}

// std/sim/fs.blood
/// Drops every byte-range lock held by open descriptor `slot`.
pub fn mem_tree_drop_ranges(ranges: &mut Vec<SimRangeLock>, slot: u64) {
    let mut kept: Vec<SimRangeLock> = Vec::new();
    for &r in ranges.iter() {
        if r.slot != slot {
            kept.push(r);
        }
    }
    *ranges = kept;
}

// std/sim/fs.blood
/// `std.sys.Fs.exists` over `fs`: a file, directory or symlink at `path`; `""` is nothing.
pub fn mem_tree_exists(fs: &MemTree, path: &str) -> Result<bool, IoError> {
    if path.is_empty() {
        Ok(false)
    } else {
        if rt::sim::mem_tree_has_nul(path) {
            return Err(rt::sys::io(IoKind::Invalid, path));
        }
        Ok(
            match 'try_1: {
                Ok(if rt::sim::mem_tree_has_trailing_slash(path) {
                    let _ = match rt::sim::mem_tree_stat_key(fs, path) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    true
                } else {
                    let p: Str = match rt::sim::mem_tree_walk(fs, path, false) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    fs.dirs.contains(&p) || fs.files.contains(&p) || fs.links.contains(&p)
                })
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => match kind {
                    IoKind::NotFound | IoKind::NotDir => false,
                    _ => return Err(rt::sys::io(kind, path)),
                },
            },
        )
    }
}

// std/sim/fs.blood
/// Reads inode `id`'s stored modification timestamp, defaulting to Unix epoch (`ns: 0`).
pub fn mem_tree_get_mtime(mtimes: &Map<u64, i64>, id: u64) -> Timestamp {
    if id == 0 || mtimes.is_empty() {
        return Timestamp { ns: 0 };
    }
    match mtimes.get_view(&id) {
        Some(v) => Timestamp { ns: *v },
        None => Timestamp { ns: 0 },
    }
}

// std/sim/fs.blood
/// Whether `path` has `.` or `..` as its syntactic final component (before any symlink
/// resolution, ignoring trailing `/` or `\`).
pub fn mem_tree_has_dot_leaf(path: &str) -> bool {
    if path.is_empty() {
        return false;
    }
    let norm: Str = rt::memtree_slash(path);
    rt::memtree_ends_in_dot(&norm) || rt::memtree_ends_in_dotdot(&norm)
}

// std/sim/fs.blood
pub fn mem_tree_has_trailing_slash(path: &str) -> bool {
    if path.is_empty() || !rt::memtree_is_sep(path.as_bytes()[path.len() - 1]) {
        return false;
    }
    let mut end: u64 = path.len() as u64;
    while end > 0 && rt::memtree_is_sep(path.as_bytes()[(end - 1) as usize]) {
        end = end - 1;
    }
    end > 0
}

// std/sim/fs.blood
/// `std.sys.Fs.list` over `fs`: the direct children of `dir` (following symbolic links).
pub fn mem_tree_list(fs: &MemTree, dir: &str) -> Result<Vec<DirEntry>, IoError> {
    let d: Str = rt::sim::mem_tree_walk_follow(fs, dir)?;
    if fs.files.contains(&d) {
        Err(rt::sys::io(IoKind::NotDir, dir))
    } else if !fs.dirs.contains(&d) {
        Err(rt::sys::io(IoKind::NotFound, dir))
    } else {
        let mut out: Vec<DirEntry> = Vec::new();
        rt::sim::mem_tree_collect_children(&fs.dirs.items(), &d, FileKind::Dir, &mut out);
        rt::sim::mem_tree_collect_children(&fs.files.keys(), &d, FileKind::File, &mut out);
        rt::sim::mem_tree_collect_children(&fs.links.keys(), &d, FileKind::Symlink, &mut out);
        Ok(out)
    }
}

// std/sim/fs.blood
/// Applies whole-file advisory `flock` or Open File Description byte-range lock `how` on open
/// descriptor `d` at `slot`, rejecting conflicts on the same inode with `IoKind.WouldBlock`.
pub fn mem_tree_lock(
    fds: &mut Vec<Option<SimFd>>,
    ranges: &mut Vec<SimRangeLock>,
    mut d: SimFd,
    slot: u64,
    how: FlockMode,
) -> Result<(), IoError> {
    match how {
        FlockMode::RangeShared { start, len } => {
            rt::simfs_range_op(ranges, &d, slot, start, len, 0)?;
            return Ok(());
        }
        FlockMode::RangeExclusive { start, len } => {
            rt::simfs_range_op(ranges, &d, slot, start, len, 1)?;
            return Ok(());
        }
        FlockMode::RangeTestExclusive { start, len } => {
            rt::simfs_range_op(ranges, &d, slot, start, len, 2)?;
            return Ok(());
        }
        FlockMode::RangeUnlock { start, len } => {
            rt::simfs_range_op(ranges, &d, slot, start, len, 3)?;
            return Ok(());
        }
        _ => {}
    }
    let want: SimLock = match how {
        FlockMode::Shared | FlockMode::SharedNonBlocking => SimLock::Shared,
        FlockMode::Unlock => SimLock::Free,
        _ => SimLock::Exclusive,
    };
    if want != SimLock::Free {
        for i in 0..fds.len() as u64 {
            if let Some(o) = &fds[i as usize] {
                let clash: bool = o.lock == SimLock::Exclusive
                    || (o.lock == SimLock::Shared && want == SimLock::Exclusive);
                if i != slot && o.id == d.id && clash {
                    return Err(rt::sys::io(IoKind::WouldBlock, &d.path));
                }
            }
        }
    }
    if slot >= fds.len() as u64 {
        return Err(rt::sys::io(IoKind::Invalid, &d.path));
    }
    d.lock = want;
    set_at(fds, slot, Some(d)).unwrap_or_else(|_| ());
    Ok(())
}

// std/sim/fs.blood
/// Creates each missing directory before stepping through `..`. A final symlink is
/// accepted as-is, but intermediate symlinks must lead to existing directories.
/// A blocking file fails `Exists` at that step, or `NotDir` on the original path
/// when traversed by `..` or a terminal `.`.
pub fn mem_tree_make_dir_all(fs: &mut MemTree, path: &str) -> Result<(), IoError> {
    rt::simfs_check_path(path)?;
    let norm = rt::memtree_slash(path);
    let ends_dot = rt::memtree_ends_in_dot(&norm);
    let mut w = rt::path::resolve_start("", &norm);
    // The caller's remaining components sit below the expanded target on the queue.
    // The caller's remaining components sit below the expanded target on the queue.
    let mut remaining: Option<u64> = None;
    while let Some(cand) = rt::memtree_resolve_next(&mut w) {
        if let Some(base) = remaining
            && w.queue.len() as u64 >= base
        {
            rt::memtree_walk_directory(fs, &mut w, path, &cand)?;
            continue;
        }
        remaining = None;
        if fs.dirs.contains(&cand) {
            continue;
        }
        if let Some(target) = fs.links.get_cloned(&cand) {
            if !w.queue.is_empty() || ends_dot {
                remaining = Some(w.queue.len() as u64);
                let _ = rt::memtree_expand_link(&mut w, &target, path)?;
            }
            continue;
        }
        if fs.files.contains(&cand) {
            let terminal_dot = w.queue.is_empty() && ends_dot;
            if terminal_dot || rt::resolve_next_is_parent(&w) {
                return Err(rt::sys::io(IoKind::NotDir, path));
            }
            return Err(rt::sys::io(IoKind::Exists, &cand));
        }
        rt::sim::mem_tree_require_parent(fs, path, &cand)?;
        let _ = fs.dirs.insert(cand);
    }
    Ok(())
}

// std/sim/fs.blood
pub fn mem_tree_moved(k: &str, f: &str, t: &str) -> Str {
    rt::text(&[&t, &&k[f.len()..k.len()]])
}

// std/sim/fs.blood
/// Counts the live names bound to an inode in a `MemFs` or `SimFs` volume.
pub fn mem_tree_nlink(ino: &Map<Str, u64>, id: u64) -> u64 {
    let mut count: u64 = 0;
    for &bound in ino.values_view().iter() {
        if bound == id {
            count += 1;
        }
    }
    count
}

// std/sim/fs.blood
pub fn mem_tree_read(fs: &MemTree, path: &str) -> Result<Vec<u8>, IoError> {
    let p: Str = rt::memtree_file_key(fs, path)?;
    Ok(match fs.files.get(&p) {
        Ok(v) => v,
        Err(NotFound {}) => {
            return Err(IoError {
                kind: IoKind::NotFound,
                path: rt::owned(&path),
            });
        }
    })
}

// std/sim/fs.blood
/// `std.sys.Fs.read_link` over `fs`: the symlink's target, `Invalid` on anything else.
pub fn mem_tree_read_link(fs: &MemTree, path: &str) -> Result<Str, IoError> {
    let p: Str = rt::sim::mem_tree_walk(fs, path, true)?;
    Ok(match fs.links.get(&p) {
        Ok(v) => v,
        Err(NotFound {}) => {
            return Err(IoError {
                kind: if fs.dirs.contains(&p) || fs.files.contains(&p) {
                    IoKind::Invalid
                } else {
                    IoKind::NotFound
                },
                path: rt::owned(&path),
            });
        }
    })
}

// std/sim/fs.blood
/// `std.sys.Fs.remove` over `fs`: a file, a symlink or an empty directory.
pub fn mem_tree_remove(fs: &mut MemTree, path: &str) -> Result<(), IoError> {
    if path.is_empty() {
        return Err(rt::sys::io(IoKind::NotFound, path));
    }
    if rt::sim::mem_tree_has_nul(path) {
        return Err(rt::sys::io(IoKind::Invalid, path));
    }
    let norm_in: Str = rt::memtree_slash(path);
    if rt::memtree_ends_in_dotdot(&norm_in) {
        return Err(rt::sys::io(IoKind::Invalid, path));
    }
    let p: Str = rt::sim::mem_tree_walk(fs, path, true)?;
    if rt::memtree_ends_in_dot(&norm_in) {
        return Err(rt::sys::io(IoKind::Invalid, path));
    }
    if rt::path::is_root(&p) {
        Err(rt::sys::io(IoKind::IsDir, path))
    } else if fs.files.shift_remove(&p).is_some() || fs.links.shift_remove(&p).is_some() {
        Ok(())
    } else if fs.dirs.contains(&p) {
        if !rt::memtree_dir_empty(fs, &p) {
            return Err(rt::sys::io(IoKind::NotEmpty, path));
        }
        let _ = fs.dirs.shift_remove(&p);
        Ok(())
    } else {
        Err(rt::sys::io(IoKind::NotFound, path))
    }
}

// std/sim/fs.blood
/// `std.sys.Fs.remove_tree` over `fs`: a file or symlink, or a directory and everything under
/// it. A missing `path` is done; terminal `.`/`..` fail `Invalid` before symlink resolution
/// (matching `std.os.remove_all`), and a root refuses with `IsDir`, as `remove` does.
pub fn mem_tree_remove_tree(fs: &mut MemTree, path: &str) -> Result<(), IoError> {
    rt::memtree_reject_dot_leaf(path)?;
    let p: Str = match rt::sim::mem_tree_walk(fs, path, true) {
        Ok(v) => v,
        Err(IoError {
            kind: IoKind::NotFound,
            ..
        }) => return Ok(()),
        Err(e) => return Err(e),
    };
    if rt::path::is_root(&p) {
        return Err(rt::sys::io(IoKind::IsDir, path));
    } else if fs.files.shift_remove(&p).is_some() || fs.links.shift_remove(&p).is_some() {
    } else if fs.dirs.contains(&p) {
        if !fs.files.is_empty() {
            rt::sure(
                fs.files
                    .retain(|k, _v| -> Result<_, std::convert::Infallible> {
                        Ok(!rt::sim::mem_tree_under(k, &p))
                    }),
            );
        }
        if !fs.links.is_empty() {
            rt::sure(
                fs.links
                    .retain(|k, _v| -> Result<_, std::convert::Infallible> {
                        Ok(!rt::sim::mem_tree_under(k, &p))
                    }),
            );
        }
        rt::sure(fs.dirs.retain(|k| -> Result<_, std::convert::Infallible> {
            Ok(*k != p && !rt::sim::mem_tree_under(k, &p))
        }));
    };
    Ok(())
}

// std/sim/fs.blood
/// `std.sys.Fs.rename` over `fs`: moves a file, symlink, or directory tree.
pub fn mem_tree_rename(fs: &mut MemTree, from: &str, to: &str) -> Result<(), IoError> {
    rt::memtree_reject_dot_leaf(from)?;
    rt::memtree_reject_dot_leaf(to)?;
    let f: Str = rt::sim::mem_tree_walk(fs, from, true)?;
    let t: Str = rt::sim::mem_tree_walk(fs, to, true)?;
    if fs.dirs.contains(&f) {
        if rt::path::is_root(&f) || rt::path::is_root(&t) {
            return Err(rt::sys::io(IoKind::Invalid, from));
        }
        if f == t {
            return Ok(());
        }
        if rt::sim::mem_tree_under(&t, &f) {
            return Err(rt::sys::io(IoKind::Invalid, to));
        }
        rt::sim::mem_tree_require_parent(fs, to, &t)?;
        if fs.files.contains(&t) || fs.links.contains(&t) {
            return Err(rt::sys::io(IoKind::NotDir, to));
        }
        if fs.dirs.contains(&t) {
            if !rt::memtree_dir_empty(fs, &t) {
                return Err(rt::sys::io(IoKind::NotEmpty, to));
            }
            let _ = fs.dirs.shift_remove(&t);
        }
        let dirs: Vec<Str> = fs
            .dirs
            .items_view()
            .iter()
            .filter(|&k| *k == f || rt::sim::mem_tree_under(k, &f))
            .map(|k| rt::owned(&k))
            .collect::<Vec<_>>();
        let files: Vec<Str> = fs
            .files
            .keys_view()
            .iter()
            .filter(|&k| rt::sim::mem_tree_under(k, &f))
            .map(|k| rt::owned(&k))
            .collect::<Vec<_>>();
        let links: Vec<Str> = fs
            .links
            .keys_view()
            .iter()
            .filter(|&k| rt::sim::mem_tree_under(k, &f))
            .map(|k| rt::owned(&k))
            .collect::<Vec<_>>();
        if dirs.len() >= 4 {
            rt::sure(fs.dirs.retain(|k| -> Result<_, std::convert::Infallible> {
                Ok(!(*k == f || rt::sim::mem_tree_under(k, &f)))
            }));
            for k in dirs.iter() {
                let _ = fs.dirs.insert(rt::sim::mem_tree_moved(k, &f, &t));
            }
        } else {
            for k in dirs.iter() {
                let _ = fs.dirs.shift_remove(k);
                let _ = fs.dirs.insert(rt::sim::mem_tree_moved(k, &f, &t));
            }
        }
        if files.len() >= 4 {
            rt::simfs_move_map_under(&mut fs.files, &f, &t, false, files.len() as u64);
        } else {
            for k in files.iter() {
                if let Some(data) = fs.files.shift_remove(k) {
                    let _ = fs.files.insert(rt::sim::mem_tree_moved(k, &f, &t), data);
                }
            }
        }
        if links.len() >= 4 {
            rt::simfs_move_map_under(&mut fs.links, &f, &t, false, links.len() as u64);
        } else {
            for k in links.iter() {
                if let Some(target) = fs.links.shift_remove(k) {
                    let _ = fs.links.insert(rt::sim::mem_tree_moved(k, &f, &t), target);
                }
            }
        }
        return Ok(());
    }
    rt::sim::mem_tree_require_parent(fs, to, &t)?;
    let dst_dir: bool = fs.dirs.contains(&t);
    if dst_dir || f == t {
        if !fs.files.contains(&f) && !fs.links.contains(&f) {
            return Err(rt::sys::io(IoKind::NotFound, from));
        } else if dst_dir {
            return Err(rt::sys::io(IoKind::IsDir, to));
        };
        Ok(())
    } else if rt::sim::mem_tree_has_trailing_slash(to) {
        Err(rt::sys::io(IoKind::NotDir, to))
    } else {
        match 'try_5: {
            let data: Vec<u8> = match rt::option_::get(fs.files.shift_remove(&f)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            let _ = fs.links.shift_remove(&t);
            fs.files.insert(t.clone(), data);
            Ok(())
        } {
            Ok(()) => {}
            Err(NotFound {}) => {
                let target: Str = match fs.links.shift_remove(&f) {
                    Some(v) => v,
                    None => return Err(rt::sys::io(IoKind::NotFound, from)),
                };
                let _ = fs.files.shift_remove(&t);
                fs.links.insert(t, target);
            }
        };
        Ok(())
    }
}

// std/sim/fs.blood
/// `std.sys.Fs.resolve` over `fs`: walks `.` and `..` and follows symlinks to the final path,
/// clamping `..` at `.` for relative keys and `/` for absolute keys. Fails
/// `NotFound` or `NotDir` before folding `..` across a missing or non-directory component
/// (matching POSIX path resolution while leaving missing trailing components folded).
pub fn mem_tree_resolve(fs: &MemTree, path: &str) -> Result<Str, IoError> {
    if path.is_empty() {
        return Err(rt::sys::io(IoKind::NotFound, path));
    }
    if rt::sim::mem_tree_has_nul(path) {
        return Err(rt::sys::io(IoKind::Invalid, path));
    }
    let norm_in = rt::memtree_slash(path);
    let mut w = rt::path::resolve_start("", &norm_in);
    let mut need_dir = rt::resolve_needs_dir_in(PathFlavor::Posix, &norm_in);
    let mut missing = false;
    Ok(loop {
        match rt::memtree_resolve_next(&mut w) {
            None => {
                let fin = rt::path::resolve_finish(&w);
                if need_dir && !missing && fs.files.contains(&fin) {
                    return Err(rt::sys::io(IoKind::NotDir, path));
                }
                break fin;
            }
            Some(cand) => {
                if missing {
                    if rt::resolve_next_is_parent(&w) {
                        return Err(rt::sys::io(IoKind::NotFound, path));
                    }
                    continue;
                }
                if fs.files.contains(&rt::simfs_parent(&cand)) {
                    return Err(rt::sys::io(IoKind::NotDir, path));
                }
                if let Some(link) = fs.links.get_cloned(&cand) {
                    if rt::sim::mem_tree_has_nul(&link) {
                        return Err(rt::sys::io(IoKind::Invalid, path));
                    }
                    let link_norm = rt::memtree_slash(&link);
                    rt::resolve_follow_link(&mut w, &link_norm, path, &mut need_dir)?;
                } else if !w.queue.is_empty() {
                    if fs.files.contains(&cand) {
                        return Err(rt::sys::io(IoKind::NotDir, path));
                    }
                    if !fs.dirs.contains(&cand) {
                        if rt::resolve_next_is_parent(&w) {
                            return Err(rt::sys::io(IoKind::NotFound, path));
                        }
                        missing = true;
                    }
                }
                continue;
            }
        }
    })
}

// std/sim/fs.blood
/// Resolves `mtime` against a deterministic monotonic nanosecond counter (`1, 2, ...`), returning
/// `None` for `FileTime.Omit`.
pub fn mem_tree_resolve_mtime(clock_ns: &mut i64, mtime: FileTime) -> Option<i64> {
    match mtime {
        FileTime::Omit => None,
        FileTime::Now => {
            if *clock_ns < i64::MAX {
                *clock_ns = *clock_ns + 1;
            }
            Some(*clock_ns)
        }
        FileTime::At(value) => Some(value.ns),
    }
}

// std/sim/fs.blood
/// Resolves the target entry key for [[std.sys.Fs.set_times]] (`follow == true`) or
/// [[std.sys.Fs.set_times_nofollow]] (`follow == false`), failing if missing or invalid (reporting
/// `path`). A trailing slash forces symlink resolution and requires a directory target.
pub fn mem_tree_set_times_key(fs: &MemTree, path: &str, follow: bool) -> Result<Str, IoError> {
    if follow || rt::sim::mem_tree_has_trailing_slash(path) {
        let resolved: Str = rt::sim::mem_tree_walk_follow(fs, path)?;
        if fs.dirs.contains(&resolved) || fs.files.contains(&resolved) {
            return Ok(resolved);
        }
        return Err(rt::sys::io(IoKind::NotFound, path));
    }
    let (_st, key) = rt::sim::mem_tree_stat_key(fs, path)?;
    Ok(key)
}

// std/sim/fs.blood
/// Stores inode `id`'s modification timestamp in nanoseconds, omitting entries at epoch `0`.
pub fn mem_tree_store_mtime(mtimes: &mut Map<u64, i64>, id: u64, ns: i64) {
    if ns == 0 {
        let _ = mtimes.shift_remove(&id);
    } else {
        let _ = mtimes.insert(id, ns);
    }
}

// std/sim/fs.blood
/// Validates every traversed parent/dot/dot-dot directory component of `raw_path` (following
/// intermediate symbolic links before applying `..`) and returns its normalized key without
/// following a final symbolic link. When `require_dir_if_slash` is true and `raw_path` ends
/// with `/`, rejects regular files/symlinks with `NotDir`.
pub fn mem_tree_walk(
    fs: &MemTree,
    raw_path: &str,
    require_dir_if_slash: bool,
) -> Result<Str, IoError> {
    let mode: MemTreeLeafMode = if require_dir_if_slash {
        MemTreeLeafMode::NoFollow
    } else {
        MemTreeLeafMode::NoFollowIgnoreSlash
    };
    let (p, _) = rt::memtree_walk_links_info(fs, raw_path, mode)?;
    Ok(p)
}

// std/sim/fs.blood
/// `std.sys.Fs.write` over `fs`: a new file, or a directory refuses with `IsDir`.
pub fn mem_tree_write(fs: &mut MemTree, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
    let p: Str = rt::sim::mem_tree_walk(fs, path, true)?;
    if fs.dirs.contains(&p) {
        return Err(rt::sys::io(IoKind::IsDir, path));
    }
    if rt::sim::mem_tree_has_trailing_slash(path) {
        return Err(rt::sys::io(IoKind::NotDir, path));
    }
    rt::sim::mem_tree_require_parent(fs, path, &p)?;
    let _ = fs.links.shift_remove(&p);
    fs.files.insert(p, rt::clone_vec(bytes));
    Ok(())
}

// std/sim/fs.blood
/// `std.sys.Fs.exchange` over `fs`: atomically swaps two existing entries (files, symlinks, or
/// directory trees, including mixed kinds) without following trailing symlinks.
pub fn mem_tree_exchange(fs: &mut MemTree, from: &str, to: &str) -> Result<(), IoError> {
    let (f, t) = rt::memtree_exchange_paths(fs, from, to)?;
    if f != t {
        let f_is_dir: bool = fs.dirs.contains(&f);
        let t_is_dir: bool = fs.dirs.contains(&t);
        rt::memtree_swap_checked(fs, &f, &t, f_is_dir, t_is_dir);
    };
    Ok(())
}

// std/sim/fs.blood
/// `std.sys.Fs.read_into` over `fs`: the file's bytes land in `into`.
pub fn mem_tree_read_into(fs: &MemTree, path: &str, into: &mut Bytes) -> Result<(), IoError> {
    let p: Str = rt::memtree_file_key(fs, path)?;
    match fs.files.get_view_str(&p) {
        Some(bytes) => {
            rt::push_bytes(into, bytes);
            Ok(())
        }
        None => Err(IoError {
            kind: IoKind::NotFound,
            path: rt::owned(&path),
        }),
    }
}

// std/sim/fs.blood
/// `std.sys.Fs.read_text` over `fs`: the file's bytes as an owned `str`.
pub fn mem_tree_read_text(fs: &MemTree, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
    let p: Str = rt::memtree_file_key(fs, path).map_err(rt::OneOf2::A)?;
    match fs.files.get_view_str(&p) {
        Some(bytes) => Ok(bytes_to_str(bytes).map_err(rt::OneOf2::B)?),
        None => Err(rt::OneOf2::A(IoError {
            kind: IoKind::NotFound,
            path: rt::owned(&path),
        })),
    }
}

// std/sim/fs.blood
/// `std.sys.Fs.stat` over `fs`: kind and length, with no time and no inode (a memory file has
/// neither).
pub fn mem_tree_stat(fs: &MemTree, path: &str) -> Result<Stat, IoError> {
    let (st, _key) = rt::sim::mem_tree_stat_key(fs, path)?;
    Ok(st)
}

// std/sim/fs.blood
/// `std.sys.Fs.exchange` over `fs` and its accompanying path-to-inode map `ino`.
pub fn mem_tree_exchange_with_ino(
    fs: &mut MemTree,
    ino: &mut Map<Str, u64>,
    from: &str,
    to: &str,
) -> Result<(), IoError> {
    let (f, t) = rt::memtree_exchange_paths(fs, from, to)?;
    if f != t {
        let f_is_dir: bool = fs.dirs.contains(&f);
        let t_is_dir: bool = fs.dirs.contains(&t);
        rt::memtree_swap_checked(fs, &f, &t, f_is_dir, t_is_dir);
        rt::memtree_exchange_ino(ino, &f, &t, f_is_dir, t_is_dir);
    };
    Ok(())
}

// std/sim/fs.blood
pub fn mem_tree_has_nul(s: &str) -> bool {
    rt::text::find_byte_in(s, 0, s.len() as u64, 0) < s.len() as u64
}

// std/sim/fs.blood
/// Whether `key` lies inside directory `dir`, at any depth.
pub fn mem_tree_under(key: &str, dir: &str) -> bool {
    if dir == "/" {
        key.len() > 1 && key.as_bytes()[0] == 47
    } else {
        key.len() > dir.len() && key.starts_with(dir) && key.as_bytes()[dir.len()] == 47
    }
}

// std/sim/fs.blood
/// `mem_tree_stat` together with the normalized key `MemTree` binds the inode to, walking and
/// resolving `path` once so the layer's `stat` need not repeat the path walk.
pub fn mem_tree_stat_key(fs: &MemTree, path: &str) -> Result<(Stat, Str), IoError> {
    // POSIX `lstat("/link/")` follows a trailing symlink through the trailing slash and answers the
    // target's kind (a directory, or `NotDir` for a regular file), unlike statting the link itself.
    // POSIX `lstat("/link/")` follows a trailing symlink through the trailing slash and answers the
    // target's kind (a directory, or `NotDir` for a regular file), unlike statting the link itself.
    if rt::sim::mem_tree_has_trailing_slash(path) {
        let resolved: Str = rt::sim::mem_tree_walk_follow(fs, path)?;
        if fs.files.contains(&resolved) {
            return Err(rt::sys::io(IoKind::NotDir, path));
        }
        if fs.dirs.contains(&resolved) {
            return Ok((rt::memtree_meta(FileKind::Dir, 0), resolved));
        }
        return Err(rt::sys::io(IoKind::NotFound, path));
    }
    let p: Str = rt::sim::mem_tree_walk(fs, path, true)?;
    if fs.dirs.contains(&p) {
        Ok((rt::memtree_meta(FileKind::Dir, 0), p))
    } else {
        match fs.files.get_view_str(&p) {
            Some(value) => Ok((rt::memtree_meta(FileKind::File, value.len() as u64), p)),
            None => match fs.links.get_view_str(&p) {
                Some(value) => Ok((rt::memtree_meta(FileKind::Symlink, value.len() as u64), p)),
                None => Err(rt::sys::io(IoKind::NotFound, path)),
            },
        }
    }
}

// std/sim/fs.blood
/// Walks `raw_path` through `fs` following both intermediate and final symbolic links (before
/// applying `..`), rejecting non-directory or missing intermediate components and enforcing
/// `std.path.MAX_SYMLINKS` (`ELOOP`).
pub fn mem_tree_walk_follow(fs: &MemTree, raw_path: &str) -> Result<Str, IoError> {
    let (p, _) = rt::memtree_walk_links_info(fs, raw_path, MemTreeLeafMode::Follow)?;
    Ok(p)
}

// std/sim/fs.blood
pub fn mem_tree_copy_resolved(
    c: &mut MemTreeCopy,
    to: &str,
    resolved: Str,
) -> Result<MemTreeCopyNeed, IoError> {
    match std::mem::replace(&mut c.stage, MemTreeCopyStage::Done) {
        MemTreeCopyStage::ResolveFrom => {
            c.stage = MemTreeCopyStage::ResolveTo(resolved);
            Ok(MemTreeCopyNeed::Resolve(true))
        }
        MemTreeCopyStage::ResolveTo(from_abs) => {
            // Hard links to one inode are a self-copy, as `(st_dev, st_ino)` is on `SystemFs`.
            // Hard links to one inode are a self-copy, as `(st_dev, st_ino)` is on `SystemFs`.
            if c.same_inode || from_abs == resolved {
                return Err(rt::sys::io(IoKind::Invalid, to));
            }
            Ok(MemTreeCopyNeed::Ready(resolved))
        }
        _ => Err(rt::sys::io(IoKind::Invalid, "")),
    }
}

// std/sim/fs.blood
pub fn mem_tree_copy_start(
    from: &str,
    to: &str,
    opts: CopyOptions,
) -> Result<(MemTreeCopy, MemTreeCopyNeed), IoError> {
    let fail_if_exists: bool = matches!(opts.overwrite, CopyOverwrite::FailIfExists);
    if from.is_empty() {
        return Err(rt::sys::io(IoKind::NotFound, from));
    }
    if rt::sim::mem_tree_has_nul(from) {
        return Err(rt::sys::io(IoKind::Invalid, from));
    }
    if rt::sim::mem_tree_has_trailing_slash(from) {
        return Ok((
            MemTreeCopy {
                fail_if_exists,
                stage: MemTreeCopyStage::TrailFrom,
                same_inode: false,
            },
            MemTreeCopyNeed::Stat {
                is_to: false,
                allow_missing: false,
            },
        ));
    }
    if to.is_empty() {
        return Err(rt::sys::io(IoKind::NotFound, to));
    }
    if rt::sim::mem_tree_has_nul(to) {
        return Err(rt::sys::io(IoKind::Invalid, to));
    }
    if rt::sim::mem_tree_has_trailing_slash(to) {
        return Ok((
            MemTreeCopy {
                fail_if_exists,
                stage: MemTreeCopyStage::TrailTo,
                same_inode: false,
            },
            MemTreeCopyNeed::Stat {
                is_to: true,
                allow_missing: false,
            },
        ));
    }
    Ok((
        MemTreeCopy {
            fail_if_exists,
            stage: MemTreeCopyStage::Src,
            same_inode: false,
        },
        MemTreeCopyNeed::Stat {
            is_to: false,
            allow_missing: false,
        },
    ))
}

// std/sim/fs.blood
pub fn mem_tree_copy_stat(
    c: &mut MemTreeCopy,
    from: &str,
    to: &str,
    got: Option<Stat>,
) -> Result<MemTreeCopyNeed, IoError> {
    match std::mem::replace(&mut c.stage, MemTreeCopyStage::Done) {
        MemTreeCopyStage::TrailFrom => {
            let Some(st) = got else {
                return Err(rt::sys::io(IoKind::NotFound, from));
            };
            Err(rt::sys::io(
                if matches!(st.kind, FileKind::Dir) {
                    IoKind::IsDir
                } else {
                    IoKind::NotDir
                },
                from,
            ))
        }
        MemTreeCopyStage::TrailTo => {
            let Some(st) = got else {
                return Err(rt::sys::io(IoKind::NotFound, to));
            };
            Err(rt::sys::io(
                if matches!(st.kind, FileKind::Dir) {
                    IoKind::IsDir
                } else {
                    IoKind::NotDir
                },
                to,
            ))
        }
        MemTreeCopyStage::Src => {
            let Some(src_st) = got else {
                return Err(rt::sys::io(IoKind::NotFound, from));
            };
            if !matches!(src_st.kind, FileKind::File) {
                return Err(rt::sys::io(
                    if matches!(src_st.kind, FileKind::Dir) {
                        IoKind::IsDir
                    } else {
                        IoKind::Invalid
                    },
                    from,
                ));
            }
            c.stage = MemTreeCopyStage::Dst(src_st.inode);
            Ok(MemTreeCopyNeed::Stat {
                is_to: true,
                allow_missing: true,
            })
        }
        MemTreeCopyStage::Dst(src_inode) => {
            if let Some(dst) = got {
                if c.fail_if_exists {
                    return Err(rt::sys::io(IoKind::Exists, to));
                }
                if !matches!(dst.kind, FileKind::File) {
                    return Err(rt::sys::io(
                        if matches!(dst.kind, FileKind::Dir) {
                            IoKind::IsDir
                        } else {
                            IoKind::Invalid
                        },
                        to,
                    ));
                }
                // Defer same-inode rejection to `ResolveTo` so `SimFs` still dispatches
                // `Resolve(from)` and `Resolve(to)` before failing `Invalid` (and before `Read`/`Write`).
                // Defer same-inode rejection to `ResolveTo` so `SimFs` still dispatches
                // `Resolve(from)` and `Resolve(to)` before failing `Invalid` (and before `Read`/`Write`).
                c.same_inode = src_inode != 0 && src_inode == dst.inode;
            }
            c.stage = MemTreeCopyStage::ResolveFrom;
            Ok(MemTreeCopyNeed::Resolve(false))
        }
        _ => Err(rt::sys::io(IoKind::Invalid, "")),
    }
}

// std/sim/fs.blood
pub fn mem_tree_require_parent(fs: &MemTree, raw_path: &str, norm: &str) -> Result<(), IoError> {
    let parent: Str = rt::simfs_parent(norm);
    if fs.files.contains(&parent) || fs.links.contains(&parent) {
        return Err(rt::sys::io(IoKind::NotDir, raw_path));
    } else if !fs.dirs.contains(&parent) {
        return Err(rt::sys::io(IoKind::NotFound, raw_path));
    };
    Ok(())
}

// std/sim/fs.blood
/// The three steps one cut sweep drives: a pre-operation tree, the operation under test, and the
/// recovery invariant. A caller implements this layer beside `std.sim.Disk` and `std.sys.SimFs`
/// instead of hand-rolling a `Cuts`/`Process` harness (a closure cannot carry `needs { Fs }`
/// into a non-inline helper, so the body arrives as a service).
pub trait CutSweepTarget: Send + Sync {
    fn setup(&self) -> Result<(), IoError> {
        rt::service::undefined("std.sim.CutSweepTarget.setup")
    }
    fn run(&self) -> Result<(), IoError> {
        rt::service::undefined("std.sim.CutSweepTarget.run")
    }
    fn verify(&self) -> Result<bool, IoError> {
        rt::service::undefined("std.sim.CutSweepTarget.verify")
    }
}
pub static CUT_SWEEP_TARGET: rt::service::Service<dyn CutSweepTarget> = rt::service::Service::new();

// std/sim/fs.blood
/// Appends direct children of `dir` from `keys` with `kind` to `out`.
pub fn mem_tree_collect_children(
    keys: &Vec<Str>,
    dir: &str,
    kind: FileKind,
    out: &mut Vec<DirEntry>,
) {
    for k in keys.iter() {
        if !rt::path::is_root(k) && rt::simfs_parent_is(k, dir) {
            match match 'try_2: {
                Ok(Some(match rt::path::file_name(k) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }))
            } {
                Ok(v) => v,
                Err(NotFound {}) => None,
            } {
                Some(name) if !name.is_empty() => out.push(DirEntry {
                    name,
                    kind,
                    hidden: false,
                }),
                _ => {}
            }
        }
    }
}

// std/sim/fs.blood
/// The inode id normalized key `p` already reaches in `ino`, or a fresh non-zero id when unbound.
pub fn mem_tree_bind(ino: &mut Map<Str, u64>, next_id: &mut u64, p: &str) -> u64 {
    if let Some(id) = ino.get_view(p) {
        *id
    } else {
        *next_id += 1;
        ino.insert(rt::owned(&p), *next_id);
        *next_id
    }
}

// std/sim/fs.blood
/// Normalizes trailing and consecutive slashes (and `'\\'` -> `'/'`) on a non-empty `MemTree` path,
/// clamping `..` at `.` for relative paths and `/` for absolute paths. Fails `NotFound` when
/// `path == ""` and `Invalid` when `path` carries an embedded NUL byte (matching `SystemFs`).
pub fn mem_tree_norm(path: &str) -> Result<Str, IoError> {
    if path.is_empty() {
        Err(rt::sys::io(IoKind::NotFound, path))
    } else if rt::sim::mem_tree_has_nul(path) {
        Err(rt::sys::io(IoKind::Invalid, path))
    } else if rt::text::find_byte_in(path, 0, path.len() as u64, 92) == path.len() as u64 {
        Ok(rt::memtree_normalize(path))
    } else {
        Ok(rt::memtree_normalize(&rt::memtree_slash(path)))
    }
}

// std/sim/fs.blood
/// Resolves `path` in `tree` for `how`, checks `OpenHow` existence, symlink, directory and
/// trailing-separator rules, creates a missing regular file when allowed, binds its inode id,
/// and appends an unlocked descriptor to `fds`.
pub fn mem_tree_open(
    tree: &mut MemTree,
    ino: &mut Map<Str, u64>,
    next_id: &mut u64,
    fds: &mut Vec<Option<SimFd>>,
    path: &str,
    how: OpenHow,
) -> Result<MemTreeOpened, IoError> {
    let (raw_p, raw_need_dir) =
        rt::memtree_walk_links_info(tree, path, MemTreeLeafMode::NoFollowIgnoreSlash)?;
    let mut need_dir: bool = raw_need_dir || rt::sim::mem_tree_has_trailing_slash(path);
    let p: Str = if tree.links.contains(&raw_p) {
        if matches!(how, OpenHow::CreateNew | OpenHow::ReadWriteCreateNew) {
            return Err(rt::sys::io(IoKind::Exists, path));
        }
        // `O_NOFOLLOW` reports `ELOOP`, which `std.sys.IoKind.Invalid` carries.
        // `O_NOFOLLOW` reports `ELOOP`, which `std.sys.IoKind.Invalid` carries.
        if how == OpenHow::ReadWriteCreateNoFollow
            || how == OpenHow::ReadWriteNoFollow
            || how == OpenHow::ReadNonBlockNoFollow
            || how == OpenHow::WriteOnlyNoFollow
        {
            return Err(rt::sys::io(IoKind::Invalid, path));
        }
        let (resolved, follow_need_dir) =
            rt::memtree_walk_links_info(tree, path, MemTreeLeafMode::Follow)?;
        if follow_need_dir {
            need_dir = true;
        }
        rt::simfs_check_path(&resolved)?;
        resolved
    } else {
        if tree.files.contains(&raw_p) && need_dir {
            return Err(rt::sys::io(IoKind::NotDir, path));
        }
        raw_p
    };
    let existed: bool = tree.files.contains(&p);
    let is_dir: bool = tree.dirs.contains(&p);
    if (existed || is_dir) && matches!(how, OpenHow::CreateNew | OpenHow::ReadWriteCreateNew) {
        return Err(rt::sys::io(IoKind::Exists, path));
    }
    if is_dir
        && !matches!(
            how,
            OpenHow::Read | OpenHow::ReadNonBlock | OpenHow::ReadNonBlockNoFollow
        )
    {
        return Err(rt::sys::io(IoKind::IsDir, path));
    }
    if !existed
        && !is_dir
        && matches!(
            how,
            OpenHow::Read
                | OpenHow::ReadNonBlock
                | OpenHow::ReadNonBlockNoFollow
                | OpenHow::WriteOnly
                | OpenHow::WriteOnlyNoFollow
                | OpenHow::ReadWrite
                | OpenHow::ReadWriteNoFollow
        )
    {
        return Err(rt::sys::io(IoKind::NotFound, path));
    }
    if !is_dir && need_dir {
        return Err(rt::sys::io(IoKind::NotDir, path));
    }
    if !existed && !is_dir {
        rt::sim::mem_tree_write(tree, &p, &Vec::new())?;
    }
    let id: u64 = rt::sim::mem_tree_bind(ino, next_id, &p);
    fds.push(Some(SimFd {
        path: p.clone(),
        id,
        dir: is_dir,
        pos: 0,
        how,
        lock: SimLock::Free,
    }));
    Ok(MemTreeOpened {
        path: p,
        id,
        existed,
        is_dir,
        raw: (fds.len() as u64 + 2) as i32,
    })
}

// std/sim/fs.blood
/// Keeps tracked sync baselines only for inodes in `held`.
pub(crate) fn simfs_retain_dirty(fs: &mut SimFs, held: &Set<u64>) {
    if !fs.dirty_sync.is_empty() {
        rt::sure(
            fs.dirty_sync
                .retain(|&id, _| -> Result<_, std::convert::Infallible> { Ok(held.contains(&id)) }),
        );
    }
}

// std/sim/fs.blood
/// Drops any tracked sync baseline for `id` so its next stable sync copies in full.
pub(crate) fn simfs_forget_dirty(fs: &mut SimFs, id: u64) {
    if !fs.dirty_sync.is_empty() {
        let _ = fs.dirty_sync.remove(&id);
    }
}

// std/sim/fs.blood
/// Widens `id`'s tracked dirty span when it already has a verified sync baseline.
pub(crate) fn simfs_mark_dirty(fs: &mut SimFs, id: u64, delta: SimSyncDirty) {
    if matches!(delta, SimSyncDirty::Clean) || fs.dirty_sync.is_empty() {
        return;
    }
    if let Some(idx) = fs.dirty_sync.index_of_opt(&id) {
        fs.dirty_sync.with_value_mut(idx, |slot| {
            *slot = rt::simfs_dirty_merge(*slot, delta);
        });
    }
}

// std/sim/fs.blood
/// Flushes `files_by_id[id]` into `synced` and durable aliases in `disk.files`, patching only
/// `dirty_sync[id]` in place when a verified baseline exists.
pub(crate) fn simfs_sync_file_stable(fs: &mut SimFs, id: u64) -> Result<(), IoError> {
    let Some(src_view) = fs.files_by_id.get_view(&id) else {
        return Err(rt::sys::io(IoKind::Invalid, ""));
    };
    let src = src_view;
    let diverged = fs.diverged_inodes.contains(&id);
    if !diverged {
        if let Some(didx) = fs.dirty_sync.index_of_opt(&id) {
            let span = fs.dirty_sync.values_view()[didx as usize];
            if let Some(sidx) = fs.synced.index_of_opt(&id) {
                if !matches!(span, SimSyncDirty::Clean) {
                    fs.synced
                        .with_value_mut(sidx, |dst| rt::simfs_apply_dirty(dst, src, span));
                    let keys = fs.disk_ino.keys_view();
                    let vals = fs.disk_ino.values_view();
                    for i in 0..keys.len() as u64 {
                        if vals[i as usize] == id {
                            if let Some(aidx) = fs.disk.files.index_of_str_opt(&keys[i as usize]) {
                                fs.disk.files.with_value_mut(aidx, |dst| {
                                    rt::simfs_apply_dirty(dst, src, span)
                                });
                            }
                        }
                    }
                    fs.dirty_sync.with_value_mut(didx, |slot| {
                        *slot = SimSyncDirty::Clean;
                    });
                }
                return Ok(());
            }
        }
    }
    if diverged {
        rt::simfs_store_aliases_view(&mut fs.live.files, &fs.ino, id, src);
        let _ = fs.diverged_inodes.remove(&id);
    }
    rt::simfs_store_aliases_view(&mut fs.disk.files, &fs.disk_ino, id, src);
    fs.synced.insert(id, src.to_vec());
    let _ = fs.dirty_sync.insert(id, SimSyncDirty::Clean);
    Ok(())
}

// std/sim/fs.blood
/// Clears every tracked sync baseline on crash reset.
pub(crate) fn simfs_clear_dirty(fs: &mut SimFs) {
    if !fs.dirty_sync.is_empty() {
        fs.dirty_sync = rt::Map::new();
    }
}

// std/sim/fs.blood
/// The errno-shaped signal an armed [[std.sim.SimOp.Cut]] raises: an operation sees an
/// interrupted call, never a trap, so the sweep can stop at the edge and replay a power loss.
pub const CUT_ERRNO: i32 = 91;
