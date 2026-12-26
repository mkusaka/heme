use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultOp {
    None,
    WriteAt,
    OpenCreate,
    OpenReadWrite,
    OpenReadWriteShm,
    Sync,
    SyncWal,
    SyncDir,
    Truncate,
    MakeDir,
}

#[derive(Clone, Copy, Debug)]
pub struct FaultState {
    pub op: FaultOp,
    pub kind: IoKind,
}

pub fn integrity_ok(db: &mut Database) -> Result<bool, Error> {
    let rs = db.query("PRAGMA integrity_check")?;
    Ok(rs.rows.len() == 1
        && rs.rows[0].vals.len() == 1
        && matches!(&rs.rows[0].vals[0], OwnedVal::Text(b) if b == b"ok"))
}

pub fn query_count(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let rs = db.query(sql)?;
    match &rs.rows[0].vals[0] {
        OwnedVal::Int(n) => Ok(*n),
        _ => Ok(-1),
    }
}

pub fn exec_writer(path: &str, sql: &str) -> Result<(), Error> {
    let db = Database::open_writer(path, "/")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let _ = db.exec(sql)?;
    Ok(())
}

pub fn exec_writer_error(path: &str, sql: &str) -> Result<Option<Error>, Error> {
    let db = Database::open_writer(path, "/")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    match db.exec(sql) {
        Ok(_) => Ok(None),
        Err(e) => Ok(Some(e)),
    }
}

#[test]
fn io_to_err_maps_enospc_and_target_edquot_to_full_and_other_ioerrors_to_io() -> TestResult {
    assert!(io_to_err(&io_of(libc::ENOSPC, "/db")) == Error::Full);
    assert_eq!(&*error_text(Error::Full), "database or disk is full");
    if let Some(code) = posix_edquot() {
        assert!(io_to_err(&io_error(IoKind::Other(code), "/db")) == Error::Full);
    }
    assert!(io_to_err(&io_error(IoKind::Denied, "/db")) == Error::Io);
    assert!(io_to_err(&io_error(IoKind::NotFound, "/db")) == Error::Io);
    assert!(io_to_err(&io_error(IoKind::BrokenPipe, "/db")) == Error::Io);
    assert!(io_to_err(&io_error(IoKind::Invalid, "/db")) == Error::Io);
    assert!(io_to_err(&io_of(libc::EIO, "/db")) == Error::Io);
    assert!(io_to_err(&io_of(libc::EROFS, "/db")) == Error::Io);
    assert!(io_to_err(&io_of(libc::EFBIG, "/db")) == Error::Io);
    Ok(())
}
