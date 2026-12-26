use super::*;

// DST-1 power-loss cut sweeps using std.sim.sim_fs_cut_sweep under the
// upgraded 512 B sector-reorder, single-sector tear, and zero-extension model.
pub fn dst_err() -> IoError {
    io_error(IoKind::Invalid, "/db")
}

pub fn dst_page(p: &mut Pager, n: u32) -> Result<Vec<u8>, Error> {
    let t = fetch(p, pg(n), VisibilityAt::Current, ReadHint::Seek)?;
    Ok(page_view(p, t)?.to_vec())
}

pub fn dst_wal_commit_run() -> Result<(), IoError> {
    'try_1: {
        let p = match lp_open("/db", "/", 8) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let span = vec![0x5A; 2048];
        match lp_commit(
            p,
            2,
            1000,
            &span,
            Settings {
                sync: SyncPolicy::Full,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            },
        ) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }
        Ok(())
    }
    .map_err(|_| dst_err())?;
    Ok(())
}

pub fn dst_wal_pages() -> Result<(Vec<u8>, Vec<u8>), Error> {
    let p = lp_open("/db", "/", 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    Ok((dst_page(p, 1)?, dst_page(p, 2)?))
}

pub fn dst_rb_commit_run() -> Result<(), IoError> {
    'try_2: {
        let p = match lp_open("/db", "/", 4) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        match begin(p, Transaction::Auto) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        match vt_put(p, 2, 16, b"RB_A") {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        match vt_put(p, 2, 1600, b"RB_B") {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        match vt_put(p, 3, 2500, b"RB_C") {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        match match seal(p) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        } {
            Some(batch) => match publish(
                p,
                batch,
                Settings {
                    sync: SyncPolicy::Full,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            },
            None => break 'try_2 Err(Error::Corrupt),
        }
        Ok(())
    }
    .map_err(|_| dst_err())?;
    Ok(())
}

pub fn dst_rb_pages() -> Result<(Vec<u8>, Vec<u8>, Vec<u8>), Error> {
    let p = lp_open("/db", "/", 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    Ok((dst_page(p, 1)?, dst_page(p, 2)?, dst_page(p, 3)?))
}

#[derive(Debug)]
pub struct DstWalRef {
    pub b1: Vec<u8>,
    pub b2: Vec<u8>,
    pub a1: Vec<u8>,
    pub a2: Vec<u8>,
    pub ok: bool,
}

pub fn dst_wal_ref() -> DstWalRef {
    let got = {
        let _fs = MemRoot::new();

        match 'try_3: {
            match lp_seed("/db", &FIXTURE_WAL_DB) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match lp_seed("/db-wal", &FIXTURE_WAL) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            let (b1, b2) = match dst_wal_pages() {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match dst_wal_commit_run() {
                Ok(v) => v,
                Err(_) => break 'try_3 Err(Error::Io),
            };
            let (a1, a2) = match dst_wal_pages() {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(Some(DstWalRef {
                ok: b2 != a2,
                b1,
                b2,
                a1,
                a2,
            }))
        } {
            Ok(v) => v,
            Err(e) => {
                let _ = e;
                None
            }
        }
    };
    got.unwrap_or_else(|| DstWalRef {
        b1: Vec::new(),
        b2: Vec::new(),
        a1: Vec::new(),
        a2: Vec::new(),
        ok: false,
    })
}

pub fn dst_enable_subsector_tear() {
    {
        let got = service(&DISK).faults(SimFsFaults {
            eio_at: 0,
            space: 0,
            subsector_tear: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
        });
        got
    }
}

pub struct DstWalCommitTarget {
    want: DstWalRef,
}
impl DstWalCommitTarget {
    pub fn provide() -> Rc<Self> {
        let want = dst_wal_ref();
        Rc::new(Self { want })
    }
}
impl CutSweepTarget for DstWalCommitTarget {
    fn setup(&self) -> Result<(), IoError> {
        dst_enable_subsector_tear();
        'try_4: {
            match lp_seed("/db", &FIXTURE_WAL_DB) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match lp_seed("/db-wal", &FIXTURE_WAL) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            }
            Ok(())
        }
        .map_err(|_| dst_err())?;
        Ok(())
    }
    fn run(&self) -> Result<(), IoError> {
        dst_wal_commit_run()
    }
    fn verify(&self) -> Result<bool, IoError> {
        if !self.want.ok {
            return Ok(false);
        }
        Ok(
            match 'try_5: {
                let (p1, p2) = match dst_wal_pages() {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok((p1 == self.want.b1 && p2 == self.want.b2)
                    || (p1 == self.want.a1 && p2 == self.want.a2))
            } {
                Ok(v) => v,
                Err(e) => {
                    let _ = e;
                    false
                }
            },
        )
    }
}

pub fn dst_cp_ref() -> DstWalRef {
    let got = {
        let _fs = MemRoot::new();

        match 'try_6: {
            match lp_seed("/db", &FIXTURE_WAL_DB) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match lp_seed("/db-wal", &FIXTURE_WAL) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            let (b1, b2) = match dst_wal_pages() {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(Some(DstWalRef {
                b1,
                b2,
                a1: Vec::new(),
                a2: Vec::new(),
                ok: true,
            }))
        } {
            Ok(v) => v,
            Err(e) => {
                let _ = e;
                None
            }
        }
    };
    got.unwrap_or_else(|| DstWalRef {
        b1: Vec::new(),
        b2: Vec::new(),
        a1: Vec::new(),
        a2: Vec::new(),
        ok: false,
    })
}

pub struct DstWalCheckpointTarget {
    want: DstWalRef,
}
impl DstWalCheckpointTarget {
    pub fn provide() -> Rc<Self> {
        let want = dst_cp_ref();
        Rc::new(Self { want })
    }
}
impl CutSweepTarget for DstWalCheckpointTarget {
    fn setup(&self) -> Result<(), IoError> {
        dst_enable_subsector_tear();
        'try_7: {
            match lp_seed("/db", &FIXTURE_WAL_DB) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match lp_seed("/db-wal", &FIXTURE_WAL) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            }
            Ok(())
        }
        .map_err(|_| dst_err())?;
        Ok(())
    }
    fn run(&self) -> Result<(), IoError> {
        'try_8: {
            let p = match lp_open("/db", "/", 4) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let _ = match checkpoint(p, Checkpoint::Truncate) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(())
        }
        .map_err(|_| dst_err())?;
        Ok(())
    }
    fn verify(&self) -> Result<bool, IoError> {
        if !self.want.ok {
            return Ok(false);
        }
        Ok(
            match 'try_9: {
                let (p1, p2) = match dst_wal_pages() {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(p1 == self.want.b1 && p2 == self.want.b2)
            } {
                Ok(v) => v,
                Err(e) => {
                    let _ = e;
                    false
                }
            },
        )
    }
}

#[derive(Debug)]
pub struct DstRbRef {
    pub orig: Vec<u8>,
    pub b1: Vec<u8>,
    pub b2: Vec<u8>,
    pub b3: Vec<u8>,
    pub a1: Vec<u8>,
    pub a2: Vec<u8>,
    pub a3: Vec<u8>,
    pub ok: bool,
}

pub fn dst_rb_ref() -> DstRbRef {
    let got = {
        let _fs = MemRoot::new();

        match 'try_10: {
            let orig = match lp_pages(4096, 3) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            match fs::write("/db", &orig) {
                Ok(v) => v,
                Err(_) => break 'try_10 Err(Error::Io),
            };
            let (b1, b2, b3) = match dst_rb_pages() {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            match dst_rb_commit_run() {
                Ok(v) => v,
                Err(_) => break 'try_10 Err(Error::Io),
            };
            let (a1, a2, a3) = match dst_rb_pages() {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(Some(DstRbRef {
                ok: b2 != a2 && b3 != a3,
                orig,
                b1,
                b2,
                b3,
                a1,
                a2,
                a3,
            }))
        } {
            Ok(v) => v,
            Err(e) => {
                let _ = e;
                None
            }
        }
    };
    got.unwrap_or_else(|| DstRbRef {
        orig: Vec::new(),
        b1: Vec::new(),
        b2: Vec::new(),
        b3: Vec::new(),
        a1: Vec::new(),
        a2: Vec::new(),
        a3: Vec::new(),
        ok: false,
    })
}

pub struct DstRollbackTarget {
    want: DstRbRef,
}
impl DstRollbackTarget {
    pub fn provide() -> Rc<Self> {
        let want = dst_rb_ref();
        Rc::new(Self { want })
    }
}
impl CutSweepTarget for DstRollbackTarget {
    fn setup(&self) -> Result<(), IoError> {
        dst_enable_subsector_tear();
        fs::write("/db", &self.want.orig)
    }
    fn run(&self) -> Result<(), IoError> {
        dst_rb_commit_run()
    }
    fn verify(&self) -> Result<bool, IoError> {
        if !self.want.ok {
            return Ok(false);
        }
        Ok(
            match 'try_11: {
                let (p1, p2, p3) = match dst_rb_pages() {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                };
                Ok(
                    (p1 == self.want.b1 && p2 == self.want.b2 && p3 == self.want.b3)
                        || (p1 == self.want.a1 && p2 == self.want.a2 && p3 == self.want.a3),
                )
            } {
                Ok(v) => v,
                Err(e) => {
                    let _ = e;
                    false
                }
            },
        )
    }
}

#[test]
fn dst_1_wal_commit_survives_sim_fs_cut_sweep_across_every_cut_edge() -> TestResult {
    let sweep = {
        let _layer_0 = provide(&DISK, SimDisk::provide());
        let _layer_1 = provide(&FS, SimFsLayer::provide());
        let _layer_2 = provide(&CUT_SWEEP_TARGET, DstWalCommitTarget::provide());

        sim_fs_cut_sweep()?
    };
    assert!(
        sweep.baseline()
            && sweep.passed()
            && sweep.edges() >= 2
            && sweep.checks() > sweep.edges() * 2
    );
    Ok(())
}

#[test]
fn dst_1_wal_truncate_checkpoint_survives_sim_fs_cut_sweep_across_every_cut_edge() -> TestResult {
    let sweep = {
        let _layer_0 = provide(&DISK, SimDisk::provide());
        let _layer_1 = provide(&FS, SimFsLayer::provide());
        let _layer_2 = provide(&CUT_SWEEP_TARGET, DstWalCheckpointTarget::provide());

        sim_fs_cut_sweep()?
    };
    assert!(
        sweep.baseline()
            && sweep.passed()
            && sweep.edges() >= 2
            && sweep.checks() > sweep.edges() * 2
    );
    Ok(())
}

#[test]
fn dst_1_rollback_journal_commit_survives_sim_fs_cut_sweep_across_every_cut_edge() -> TestResult {
    let sweep = {
        let _layer_0 = provide(&DISK, SimDisk::provide());
        let _layer_1 = provide(&FS, SimFsLayer::provide());
        let _layer_2 = provide(&CUT_SWEEP_TARGET, DstRollbackTarget::provide());

        sim_fs_cut_sweep()?
    };
    assert!(
        sweep.baseline()
            && sweep.passed()
            && sweep.edges() >= 2
            && sweep.checks() > sweep.edges() * 2
    );
    Ok(())
}
