use super::*;

#[derive(Clone, Copy, Debug)]
pub enum FailureSite {
    Commit,
    Exec,
    Reset,
    Finish,
}

pub fn fail_completion(db: &mut Database, site: FailureSite) -> Result<(), Error> {
    let sql = if matches!(site, FailureSite::Reset) || matches!(site, FailureSite::Finish) {
        "UPDATE q SET k=2 RETURNING k"
    } else {
        let _ = db.exec("BEGIN; UPDATE q SET k=1")?;
        "COMMIT"
    };
    let eio = SimFsFaults {
        eio_at: 1,
        space: 0,
        eintr_mask: 0,
        read_eio_at: 0,
        meta_eio_at: 0,
        short_write_at: 0,
        drop_dirty_on_sync_eio: false,
        ordered_volatile: false,
        subsector_tear: false,
    };
    if matches!(site, FailureSite::Exec) {
        {
            let got = service(&DISK).faults(eio);
            got
        };
        if !matches!(db.exec(sql), Err(Error::Io)) {
            return Err(Error::Corrupt);
        }
        return Ok(());
    }
    let mut st = db.prepare(sql)?;
    let result = 'try_1: {
        if matches!(site, FailureSite::Commit) {
            {
                let got = service(&DISK).faults(eio);
                got
            };
            if !matches!(st.step(db), Err(Error::Io)) {
                break 'try_1 Err(Error::Corrupt);
            }
        } else {
            if (match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }) != StepResult::Row
            {
                break 'try_1 Err(Error::Corrupt);
            }
            {
                let got = service(&DISK).faults(eio);
                got
            };
        }
        if !matches!(site, FailureSite::Finish) {
            if !matches!(st.reset(db), Err(Error::Io)) {
                break 'try_1 Err(Error::Corrupt);
            }
            if matches!(st.state, StatementPhase::Ready) {
                break 'try_1 Err(Error::Corrupt);
            }
            if !matches!(st.clear_bindings(), Err(Error::Io)) {
                break 'try_1 Err(Error::Corrupt);
            }
        }
        Ok(())
    };
    let retired = checked_finish(st, db);
    if let Err(e) = result {
        return Err(e);
    }
    if !matches!(retired, Err(Error::Io)) {
        return Err(Error::Corrupt);
    };
    Ok(())
}

#[test]
fn poison_at_execution_or_early_completion_spends_the_family_but_still_permits_cleanup()
-> TestResult {
    for &site in [
        FailureSite::Commit,
        FailureSite::Exec,
        FailureSite::Reset,
        FailureSite::Finish,
    ]
    .iter()
    {
        {
            let _layer_0 = provide(&DISK, TraceDisk::provide());

            {
                let _layer_0 = provide(&FS, SimFsLayer::provide());

                let db = Database::open_writer("/db", "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ =
                    db.exec("PRAGMA journal_mode=WAL; CREATE TABLE q(k); INSERT INTO q VALUES(0)")?;
                let mut read = db.prepare("SELECT ?1")?;
                let result = 'try_2: {
                    match read.bind(1, &OwnedVal::Int(17)) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    match fail_completion(db, site) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    assert!(matches!(db.session.pager.phase, Phase::Poisoned));
                    // Not even before the sibling's first step.
                    assert!(matches!(read.bind(1, &OwnedVal::Int(42)), Err(Error::Io)));
                    assert!(matches!(read.clear_bindings(), Err(Error::Io)));
                    assert!(matches!(read.step(db), Err(Error::Io)));
                    assert!(matches!(read.reset(db), Err(Error::Io)));
                    assert!(!matches!(read.state, StatementPhase::Ready));
                    assert!(matches!(read.bind(1, &OwnedVal::Int(42)), Err(Error::Io)));
                    assert!(matches!(read.clear_bindings(), Err(Error::Io)));
                    assert!(matches!(read.step(db), Err(Error::Io)));
                    assert!(matches!(db.query("SELECT 1"), Err(Error::Io)));
                    assert!(matches!(prepare_error(db, "SELECT 1"), Some(Error::Io)));
                    Ok(())
                };
                let retired = checked_finish(read, db);
                if let Err(e) = result {
                    return Err(e.into());
                }
                assert!(matches!(retired, Err(Error::Io)));
                assert!(matches!(&db.family, Some(f) if db.active_serial == 0 && f.children == 0));
            }
        }
    }
    Ok(())
}
