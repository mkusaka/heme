use super::*;

/// Whether a one-row statement answers exactly the text `want`.
pub fn mm_text(db: &mut Database, sql: &str, want: &[u8]) -> Result<bool, Error> {
    let mut st = db.prepare(sql)?;
    let read: Result<bool, Error> = 'try_1: {
        if !matches!(
            match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            },
            StepResult::Row
        ) {
            break 'try_1 Err(Error::Corrupt);
        }
        Ok(text_is(
            match st.column(0) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            },
            want,
        ))
    };
    checked_finish(st, db)?;
    match read {
        Ok(same) => Ok(same),
        Err(e) => Err(e),
    }
}

/// No scratch descriptor and no main, journal or log file behind the pager.
pub fn mm_no_files(p: &Pager) -> bool {
    matches!(p.work.meta_file, None)
        && matches!(p.work.bodies, None)
        && matches!(p.work.spool_file, None)
        && matches!(p.files.main, None)
        && matches!(p.files.journal, None)
        && matches!(p.files.wal, None)
        && matches!(p.files.shm, None)
}
