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

pub fn dst_cp_ref() -> DstWalRef {
    let got = {
        let _fs = MemRoot::new();
        match 'try_4: {
            match lp_seed("/db", &FIXTURE_WAL_DB) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match lp_seed("/db-wal", &FIXTURE_WAL) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            let (b1, b2) = match dst_wal_pages() {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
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
