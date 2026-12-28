use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ErgAppErr {
    pub code: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ErgOtherErr {
    pub tag: u8,
}
/// What one closure can fail with; Blood lists the three types on the closure.
#[derive(Debug)]
pub enum ErgErr {
    Engine(Error),
    App(ErgAppErr),
    Other(ErgOtherErr),
}
impl std::fmt::Display for ErgErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for ErgErr {}
impl From<Error> for ErgErr {
    fn from(e: Error) -> Self {
        Self::Engine(e)
    }
}
impl From<ErgAppErr> for ErgErr {
    fn from(e: ErgAppErr) -> Self {
        Self::App(e)
    }
}
impl From<ErgOtherErr> for ErgErr {
    fn from(e: ErgOtherErr) -> Self {
        Self::Other(e)
    }
}

pub fn erg_check_val_zero_alloc(
    v_null: &OwnedVal,
    v_int: &OwnedVal,
    v_zero: &OwnedVal,
    v_neg: &OwnedVal,
    v_real: &OwnedVal,
    v_text: &OwnedVal,
    v_blob: &OwnedVal,
) -> bool {
    let _budget = AllocBudget::new(0);
    if !v_null.is_null() {
        return false;
    }
    if v_int.is_null() || v_real.is_null() || v_text.is_null() || v_blob.is_null() {
        return false;
    }
    if v_int.as_i64() != Some(42) {
        return false;
    }
    if matches!(v_null.as_i64(), Some(_))
        || matches!(v_real.as_i64(), Some(_))
        || matches!(v_text.as_i64(), Some(_))
        || matches!(v_blob.as_i64(), Some(_))
    {
        return false;
    }
    if v_real.as_f64() != Some(3.5) {
        return false;
    }
    if matches!(v_null.as_f64(), Some(_))
        || matches!(v_int.as_f64(), Some(_))
        || matches!(v_text.as_f64(), Some(_))
        || matches!(v_blob.as_f64(), Some(_))
    {
        return false;
    }
    let blob_ok = if let Some(b) = v_blob.as_blob() {
        b == &[0, 0x7f, 0xff]
    } else {
        false
    };
    if !blob_ok {
        return false;
    }
    if matches!(v_null.as_blob(), Some(_))
        || matches!(v_int.as_blob(), Some(_))
        || matches!(v_real.as_blob(), Some(_))
        || matches!(v_text.as_blob(), Some(_))
    {
        return false;
    }
    if v_int.as_bool() != Some(true) {
        return false;
    }
    if v_zero.as_bool() != Some(false) {
        return false;
    }
    if v_neg.as_bool() != Some(true) {
        return false;
    }
    if matches!(v_null.as_bool(), Some(_))
        || matches!(v_real.as_bool(), Some(_))
        || matches!(v_text.as_bool(), Some(_))
        || matches!(v_blob.as_bool(), Some(_))
    {
        return false;
    }
    true
}

pub fn erg_check_rowset_zero_alloc(empty: &RowSet, filled: &RowSet) -> bool {
    let _budget = AllocBudget::new(0);
    if empty.len() != 0 || !empty.is_empty() {
        return false;
    }
    if matches!(empty.get(0), Some(_)) {
        return false;
    }
    if filled.len() != 2 || filled.is_empty() {
        return false;
    }
    if matches!(filled.get(2), Some(_)) {
        return false;
    }
    let r0_ok = if let Some(r) = filled.get(0) {
        r.vals.len() == 2 && r.vals[0].as_i64() == Some(10)
    } else {
        false
    };
    let r1_ok = if let Some(r) = filled.get(1) {
        r.vals.len() == 2 && r.vals[0].as_i64() == Some(20)
    } else {
        false
    };
    let c0_ok = if let Some(v) = filled.cell(0, 0) {
        v.as_i64() == Some(10)
    } else {
        false
    };
    let c1_ok = if let Some(v) = filled.cell(1, 1) {
        matches!(v.as_blob(), Some(b) if b == &[1, 2])
    } else {
        false
    };
    r0_ok && r1_ok && c0_ok && c1_ok
}

pub fn erg_open_mem() -> Result<Database, Error> {
    Database::open_memory(&[], Access::Exclusive)
}

pub fn erg_count(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let rs = db.query(sql)?;
    let Some(cell) = rs.cell(0, 0) else {
        return Err(Error::Corrupt);
    };
    let Some(n) = cell.as_i64() else {
        return Err(Error::Corrupt);
    };
    Ok(n)
}

pub fn erg_early_return_tx(db: &mut Database, stop_early: bool) -> Result<i64, Error> {
    db.transaction(|tx: &mut Database| {
        let _ = tx.exec_params(
            "INSERT INTO t(id, name) VALUES(?, ?)",
            &[OwnedVal::Int(1), OwnedVal::Text(b"first".to_vec())],
        )?;
        if stop_early {
            return Ok(11);
        }
        let _ = tx.exec_params(
            "INSERT INTO t(id, name) VALUES(?, ?)",
            &[OwnedVal::Int(2), OwnedVal::Text(b"second".to_vec())],
        )?;
        Ok(22)
    })
}

#[test]
fn ownedval_extractors_return_typed_options_and_reject_mismatched_variants_or_bad_utf_8()
-> TestResult {
    let v_null = OwnedVal::Null;
    let v_int = OwnedVal::Int(42);
    let v_zero = OwnedVal::Int(0);
    let v_neg = OwnedVal::Int(-7);
    let v_real = OwnedVal::Real(3.5);
    let v_text = OwnedVal::Text(b"hello".to_vec());
    let v_blob = OwnedVal::Blob(vec![0, 0x7f, 0xff]);
    assert!(erg_check_val_zero_alloc(
        &v_null, &v_int, &v_zero, &v_neg, &v_real, &v_text, &v_blob
    ));
    assert!(v_text.as_str() == Some(Str::lit("hello")));
    let v_empty_text = OwnedVal::Text(Vec::new());
    assert!(v_empty_text.as_str() == Some(Str::new()));
    let v_long_text =
        OwnedVal::Text(b"this string is definitely longer than twenty-three bytes".to_vec());
    assert!(
        v_long_text.as_str()
            == Some(Str::lit(
                "this string is definitely longer than twenty-three bytes"
            ))
    );
    let v_bad_utf8 = OwnedVal::Text(vec![0xff, 0xfe]);
    assert!(matches!(v_bad_utf8.as_str(), None));
    assert!(matches!(v_null.as_str(), None));
    assert!(matches!(v_int.as_str(), None));
    assert!(matches!(v_real.as_str(), None));
    assert!(matches!(v_blob.as_str(), None));
    let v_empty_blob = OwnedVal::Blob(Vec::new());
    assert!(matches!(v_empty_blob.as_blob(), Some(b) if b.is_empty()));
    assert!(OwnedVal::Int(i64::MIN).as_bool() == Some(true));
    assert!(OwnedVal::Int(i64::MAX).as_i64() == Some(i64::MAX));
    Ok(())
}

#[test]
fn rowset_len_is_empty_get_and_cell_compose_with_ownedval_extractors() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = erg_open_mem()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE items(id INTEGER PRIMARY KEY, raw BLOB, label TEXT)")?;
        let empty = db.query("SELECT id, raw FROM items ORDER BY id")?;
        let _ = db.exec_params(
            "INSERT INTO items VALUES(?, ?, ?)",
            &[
                OwnedVal::Int(10),
                OwnedVal::Blob(vec![9]),
                OwnedVal::Text(b"alpha".to_vec()),
            ],
        )?;
        let _ = db.exec_params(
            "INSERT INTO items VALUES(?, ?, ?)",
            &[
                OwnedVal::Int(20),
                OwnedVal::Blob(vec![1, 2]),
                OwnedVal::Text(b"beta".to_vec()),
            ],
        )?;
        let filled = db.query("SELECT id, raw FROM items ORDER BY id")?;
        assert!(erg_check_rowset_zero_alloc(&empty, &filled));
        let labeled = db.query("SELECT id, label FROM items ORDER BY id")?;
        let mut sum = 0i64;
        for row in labeled.rows.iter() {
            sum += row.vals[0].as_i64().unwrap_or(0);
        }
        assert_eq!(sum, 30);
        assert!(matches!(labeled.cell(0, 1), Some(v) if v.as_str() == Some(Str::lit("alpha"))));
        assert!(matches!(labeled.cell(1, 1), Some(v) if v.as_str() == Some(Str::lit("beta"))));
        assert!(matches!(labeled.cell(2, 0), None));
        assert!(matches!(labeled.cell(0, 2), None));
        Ok(())
    }
}

#[test]
fn database_exec_params_executes_parameterized_dml_safely_and_returns_affected_row_count()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = erg_open_mem()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE users(id INTEGER PRIMARY KEY, name TEXT UNIQUE, note TEXT, active INT, score REAL, data BLOB)")?;
        let payload = b"alice'); DROP TABLE users; -- ?1".to_vec();
        let n1 = db.exec_params(
            "INSERT INTO users(id, name, note, active, score, data) VALUES(?, ?, ?, ?, ?, ?)",
            &[
                OwnedVal::Int(1),
                OwnedVal::Text(payload.clone()),
                OwnedVal::Null,
                OwnedVal::Int(1),
                OwnedVal::Real(9.25),
                OwnedVal::Blob(vec![0, 1, 255]),
            ],
        )?;
        assert_eq!(n1, 1);
        assert_eq!(db.last_insert_rowid(), 1);
        // Numbered and repeated slots plus embedded NUL in bound text.
        let n2 = db.exec_params(
            "INSERT INTO users(id, name, note, active, score, data) VALUES(?2, ?1, ?1, ?3, ?4, ?5)",
            &[
                OwnedVal::Text(b"b\x00b".to_vec()),
                OwnedVal::Int(2),
                OwnedVal::Int(0),
                OwnedVal::Real(-1.5),
                OwnedVal::Blob(Vec::new()),
            ],
        )?;
        assert_eq!(n2, 1);
        assert_eq!(db.last_insert_rowid(), 2);
        // Multi-row UPDATE, zero-row UPDATE, DELETE, zero-row DELETE.
        let nu = db.exec_params(
            "UPDATE users SET active = ? WHERE id >= ?",
            &[OwnedVal::Int(1), OwnedVal::Int(1)],
        )?;
        assert_eq!(nu, 2);
        let nu0 = db.exec_params(
            "UPDATE users SET active = ? WHERE id > ?",
            &[OwnedVal::Int(0), OwnedVal::Int(999)],
        )?;
        assert_eq!(nu0, 0);
        // INSERT ... RETURNING drains rows and still reports changes().
        let nr = db.exec_params("INSERT INTO users(id, name, note, active, score, data) VALUES(?, ?, NULL, 1, 0.0, x'') RETURNING id, name;", &[OwnedVal::Int(3), OwnedVal::Text(b"carol".to_vec())])?;
        assert_eq!(nr, 1);
        let nd = db.exec_params("DELETE FROM users WHERE id = ?1", &[OwnedVal::Int(3)])?;
        assert_eq!(nd, 1);
        let nd0 = db.exec_params("DELETE FROM users WHERE id = ?", &[OwnedVal::Int(3)])?;
        assert_eq!(nd0, 0);
        // Stored payload was never interpreted as SQL, and table survived.
        let rs = db.query("SELECT id, name, note, active, score, data FROM users ORDER BY id")?;
        assert_eq!(rs.len(), 2);
        assert!(
            matches!(rs.cell(0, 1), Some(v) if v.as_str() == Some(Str::lit("alice'); DROP TABLE users; -- ?1")))
        );
        assert!(matches!(rs.cell(0, 2), Some(v) if v.is_null()));
        assert!(matches!(rs.cell(0, 3), Some(v) if v.as_bool() == Some(true)));
        assert!(matches!(rs.cell(0, 4), Some(v) if v.as_f64() == Some(9.25)));
        assert!(
            (if let Some(v) = rs.cell(0, 5)
                && let Some(b) = v.as_blob()
                && b == &[0, 1, 255]
            {
                true
            } else {
                false
            })
        );
        assert!(
            (if let Some(r) = rs.get(1)
                && let OwnedVal::Text(raw) = &r.vals[1]
                && raw == b"b\x00b"
            {
                true
            } else {
                false
            })
        );
        // Arity mismatches, slot holes, multi-statement SQL, empty SQL, embedded NUL, and constraints.
        assert!(matches!(
            db.exec_params(
                "INSERT INTO users(id, name) VALUES(?, ?)",
                &[OwnedVal::Int(10)]
            ),
            Err(Error::Usage)
        ));
        assert!(matches!(
            db.exec_params(
                "INSERT INTO users(id, name) VALUES(?, ?)",
                &[
                    OwnedVal::Int(10),
                    OwnedVal::Text(b"x".to_vec()),
                    OwnedVal::Int(1)
                ]
            ),
            Err(Error::Usage)
        ));
        assert!(matches!(
            db.exec_params(
                "INSERT INTO users(id, name) VALUES(?1, ?3)",
                &[OwnedVal::Int(10), OwnedVal::Text(b"x".to_vec())]
            ),
            Err(Error::Usage)
        ));
        assert!(matches!(
            db.exec_params(
                "INSERT INTO users(id, name) VALUES(10, 'x')",
                &[OwnedVal::Int(1)]
            ),
            Err(Error::Usage)
        ));
        assert!(matches!(
            db.exec_params(
                "INSERT INTO users(id, name) VALUES(?, 'a'); DROP TABLE users",
                &[OwnedVal::Int(10)]
            ),
            Err(Error::Usage)
        ));
        assert!(matches!(db.exec_params("", &[]), Err(Error::Usage)));
        assert!(matches!(
            db.exec_params("DELETE FROM users\x00WHERE id = 1", &[]),
            Err(Error::Usage)
        ));
        assert!(matches!(
            db.exec_params(
                "INSERT INTO users(id, name) VALUES(?, ?)",
                &[OwnedVal::Int(10), OwnedVal::Text(payload)]
            ),
            Err(Error::Constraint)
        ));
        assert_eq!(erg_count(db, "SELECT count(*) FROM users")?, 2);
        // Parameter-count zero works when SQL has no placeholders.
        let n_zero = db.exec_params("INSERT INTO users(id, name) VALUES(4, 'dave')", &[])?;
        assert_eq!(n_zero, 1);
        assert_eq!(erg_count(db, "SELECT count(*) FROM users")?, 3);
        Ok(())
    }
}

#[test]
fn database_transaction_commits_on_normal_return_and_rolls_back_on_failure() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = erg_open_mem()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, name TEXT UNIQUE)")?;
        assert!(!db.is_in_transaction());
        // Normal commit returning a value.
        let total = db.transaction(|tx: &mut Database| {
            assert!(tx.is_in_transaction());
            let a = tx.exec_params(
                "INSERT INTO t(id, name) VALUES(?, ?)",
                &[OwnedVal::Int(1), OwnedVal::Text(b"one".to_vec())],
            )?;
            let b = tx.exec_params(
                "INSERT INTO t(id, name) VALUES(?, ?)",
                &[OwnedVal::Int(2), OwnedVal::Text(b"two".to_vec())],
            )?;
            Ok::<_, Error>(a + b)
        })?;
        assert_eq!(total, 2);
        assert!(!db.is_in_transaction());
        assert_eq!(erg_count(db, "SELECT count(*) FROM t")?, 2);
        // Rollback on Error.Constraint.
        let dup = db.transaction(|tx: &mut Database| {
            let _ = tx.exec_params(
                "INSERT INTO t(id, name) VALUES(?, ?)",
                &[OwnedVal::Int(3), OwnedVal::Text(b"three".to_vec())],
            )?;
            let _ = tx.exec_params(
                "INSERT INTO t(id, name) VALUES(?, ?)",
                &[OwnedVal::Int(4), OwnedVal::Text(b"one".to_vec())],
            )?;
            Ok(())
        });
        assert!(matches!(dup, Err(Error::Constraint)));
        assert!(!db.is_in_transaction());
        assert_eq!(erg_count(db, "SELECT count(*) FROM t")?, 2);
        // Rollback on custom caller error (multi-error closure with Error + ErgAppErr + ErgOtherErr).
        let caught: u64 = match db.transaction(|tx: &mut Database| {
            let _ = tx.exec_params(
                "INSERT INTO t(id, name) VALUES(?, ?)",
                &[OwnedVal::Int(5), OwnedVal::Text(b"five".to_vec())],
            )?;
            if erg_count(tx, "SELECT count(*) FROM t")? == 99 {
                return Err(ErgOtherErr { tag: 9 }.into());
            }
            Err(ErgAppErr { code: 77 }.into())
        }) {
            Ok(v) => v,
            Err(ErgErr::App(ErgAppErr { code })) => code,
            Err(ErgErr::Other(ErgOtherErr { tag })) => tag as u64,
            Err(e) => return Err(e.into()),
        };
        assert_eq!(caught, 77);
        assert!(!db.is_in_transaction());
        assert_eq!(erg_count(db, "SELECT count(*) FROM t")?, 2);
        // Infallible closure returning a non-Copy owned value.
        let label = db.transaction(|_tx: &mut Database| {
            Ok::<_, Error>(Str::lit("done-without-errors-in-body"))
        })?;
        assert_eq!(&*label, "done-without-errors-in-body");
        assert!(!db.is_in_transaction());
        Ok(())
    }
}

#[test]
fn database_transaction_handles_closure_local_early_return_nesting_and_manual_end() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = erg_open_mem()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, name TEXT)")?;
        assert_eq!(erg_early_return_tx(db, true)?, 11);
        assert!(!db.is_in_transaction());
        assert_eq!(erg_count(db, "SELECT count(*) FROM t")?, 1);
        let _ = db.exec("DELETE FROM t")?;
        assert_eq!(erg_early_return_tx(db, false)?, 22);
        assert!(!db.is_in_transaction());
        assert_eq!(erg_count(db, "SELECT count(*) FROM t")?, 2);
        // Nested transaction fails Transaction without rolling back the outer transaction.
        db.transaction(|tx: &mut Database| {
            let _ = tx.exec_params(
                "INSERT INTO t(id, name) VALUES(?, ?)",
                &[OwnedVal::Int(3), OwnedVal::Text(b"outer".to_vec())],
            )?;
            let nested = tx.transaction(|inner: &mut Database| {
                let _ = inner.exec_params(
                    "INSERT INTO t(id, name) VALUES(?, ?)",
                    &[OwnedVal::Int(4), OwnedVal::Text(b"inner".to_vec())],
                )?;
                Ok(())
            });
            assert!(matches!(nested, Err(Error::Transaction)));
            assert!(tx.is_in_transaction());
            Ok::<_, Error>(())
        })?;
        assert!(!db.is_in_transaction());
        assert_eq!(erg_count(db, "SELECT count(*) FROM t")?, 3);
        // Manually rolling back inside body and returning fails Transaction on trailing COMMIT.
        let manual_ok = db.transaction(|tx: &mut Database| {
            let _ = tx.exec_params(
                "INSERT INTO t(id, name) VALUES(?, ?)",
                &[OwnedVal::Int(5), OwnedVal::Text(b"gone".to_vec())],
            )?;
            let _ = tx.exec("ROLLBACK")?;
            Ok(())
        });
        assert!(matches!(manual_ok, Err(Error::Transaction)));
        assert!(!db.is_in_transaction());
        assert_eq!(erg_count(db, "SELECT count(*) FROM t")?, 3);
        // Manually rolling back inside body and then failing preserves the caller error.
        let manual_err: u64 = match db.transaction(|tx: &mut Database| {
            let _ = tx.exec_params(
                "INSERT INTO t(id, name) VALUES(?, ?)",
                &[OwnedVal::Int(6), OwnedVal::Text(b"gone".to_vec())],
            )?;
            let _ = tx.exec("ROLLBACK")?;
            Err(ErgAppErr { code: 55 }.into())
        }) {
            Ok(v) => v,
            Err(ErgErr::App(ErgAppErr { code })) => code,
            Err(e) => return Err(e.into()),
        };
        assert_eq!(manual_err, 55);
        assert!(!db.is_in_transaction());
        assert_eq!(erg_count(db, "SELECT count(*) FROM t")?, 3);
        Ok(())
    }
}

#[test]
fn database_transaction_rolls_back_on_deferred_fk_commit_failure_and_preserves_primary_error_when_rollback_fails()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = erg_open_mem()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA foreign_keys = ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(pid INT REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED)")?;
        let fk_fail = db.transaction(|tx: &mut Database| {
            let _ = tx.exec_params("INSERT INTO c(pid) VALUES(?)", &[OwnedVal::Int(999)])?;
            Ok(())
        });
        assert!(matches!(fk_fail, Err(Error::Constraint)));
        assert!(!db.is_in_transaction());
        assert_eq!(erg_count(db, "SELECT count(*) FROM c")?, 0);
    }
    // Poisoned connection: COMMIT EIO poisons the pager so ROLLBACK fails Error.Io,
    // yet the primary ErgAppErr from body is preserved.
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            let db = Database::open_writer("/erg_poison.db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ =
                db.exec("PRAGMA journal_mode=WAL; CREATE TABLE q(k INT); INSERT INTO q VALUES(0)")?;
            let primary: u64 = match db.transaction(|tx: &mut Database| {
                let _ = tx.exec_params("UPDATE q SET k = ?", &[OwnedVal::Int(1)])?;
                {
                    let got = disk::faults(SimFsFaults {
                        eio_at: 1,
                        space: 0,
                        eintr_mask: 0,
                        read_eio_at: 0,
                        meta_eio_at: 0,
                        short_write_at: 0,
                        drop_dirty_on_sync_eio: false,
                        ordered_volatile: false,
                        subsector_tear: false,
                    });
                    got
                };
                assert!(matches!(tx.exec("COMMIT"), Err(Error::Io)));
                assert!(tx.is_in_transaction());
                Err(ErgAppErr { code: 314 }.into())
            }) {
                Ok(v) => v,
                Err(ErgErr::App(ErgAppErr { code })) => code,
                Err(e) => return Err(e.into()),
            };
            assert_eq!(primary, 314);
        }
    }
    // Read-only connection: exec_params refuses DML with Transaction; read-only transaction commits.
    {
        let _fs = MemRoot::new();

        fs::write("/erg_ro.db", &fixture(&FIXTURE_BASIC))?;
        let ro = Database::open("/erg_ro.db")?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        assert!(matches!(
            ro.exec_params("DELETE FROM t WHERE a = ?", &[OwnedVal::Int(1)]),
            Err(Error::Transaction)
        ));
        let n = ro.transaction(|tx: &mut Database| erg_count(tx, "SELECT count(*) FROM t"))?;
        assert_eq!(n, 8);
        assert!(!ro.is_in_transaction());
        Ok(())
    }
}

pub fn erg_open_rw_err(path: &str) -> Option<Error> {
    let db = match Database::open_rw(path) {
        Ok(v) => v,
        Err(e) => return Some(e),
    };
    Database::close(db);
    None
}

#[test]
fn ownedval_text_blob_and_bool_construct_expected_variants_and_round_trip_utf_8() -> TestResult {
    let empty_t = OwnedVal::text("");
    assert!(empty_t.as_str() == Some(Str::new()));
    let ascii_t = OwnedVal::text("hello");
    assert!(ascii_t.as_str() == Some(Str::lit("hello")));
    let utf8_t = OwnedVal::text("café naïve — 日本語 🌍 (longer than inline)");
    assert!(utf8_t.as_str() == Some(Str::lit("café naïve — 日本語 🌍 (longer than inline)")));
    let nul_t = OwnedVal::text("a\x00b");
    assert!(matches!(&nul_t, OwnedVal::Text(raw) if raw == b"a\x00b"));
    let empty_b = OwnedVal::blob(&[]);
    assert!(matches!(empty_b.as_blob(), Some(b) if b.is_empty()));
    let data_b = OwnedVal::blob(&[0, 1, 0x80, 0xff]);
    assert!(matches!(data_b.as_blob(), Some(b) if b == &[0, 1, 0x80, 0xff]));
    let bt = OwnedVal::bool(true);
    let bf = OwnedVal::bool(false);
    assert!(bt.as_i64() == Some(1) && bt.as_bool() == Some(true));
    assert!(bf.as_i64() == Some(0) && bf.as_bool() == Some(false));
    // Round-trip through SQLite using returning_params.
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE vals(s TEXT, b BLOB, flag INT)")?;
        let rs = db.returning_params(
            "INSERT INTO vals(s, b, flag) VALUES(?, ?, ?) RETURNING s, b, flag",
            &[
                OwnedVal::text("héllo 🌍"),
                OwnedVal::blob(&[0xde, 0xad]),
                OwnedVal::bool(true),
            ],
        )?;
        assert_eq!(rs.len(), 1);
        assert!(matches!(rs.cell(0, 0), Some(v) if v.as_str() == Some(Str::lit("héllo 🌍"))));
        assert!(
            (if let Some(v) = rs.cell(0, 1)
                && let Some(b) = v.as_blob()
                && b == &[0xde, 0xad]
            {
                true
            } else {
                false
            })
        );
        assert!(matches!(rs.cell(0, 2), Some(v) if v.as_bool() == Some(true)));
        Ok(())
    }
}

#[test]
fn database_open_rw_creates_missing_parent_directories_handles_invalid_paths_and_spills_past_64_kib()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // Missing nested parent directory is created; database file remains lazy until commit.
        assert!(!fs::exists("/nested/sub")?);
        {
            let db = Database::open_rw("/nested/sub/app.db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(fs::exists("/nested/sub")?);
            assert!(!fs::exists("/nested/sub/app.db")?);
            let _ = db.exec("CREATE TABLE blobs(id INTEGER PRIMARY KEY, body TEXT)")?;
            assert!(fs::exists("/nested/sub/app.db")?);
            // Spill the RETURNING result past the 64 KiB inline spool budget (20 * 5 KiB = 100 KiB)
            // using the auto-created parent directory as scratch.
            let mut chunk = Bytes::with_capacity(5120);
            for _ in 0..5120u64 {
                chunk.push(b'x');
            }
            let payload = bytes_to_str(&chunk)?;
            for i in 1..21i64 {
                let _ = db.exec_params(
                    "INSERT INTO blobs(id, body) VALUES(?, ?)",
                    &[OwnedVal::Int(i), OwnedVal::text(&payload)],
                )?;
            }
            let rs = db.returning_params(
                "UPDATE blobs SET id = id WHERE id >= ? RETURNING id, body",
                &[OwnedVal::Int(1)],
            )?;
            assert_eq!(rs.len(), 20);
            assert!(rs.outcome.rows == 20 && rs.outcome.changes == 20);
            assert!(matches!(rs.cell(19, 0), Some(v) if v.as_i64() == Some(20)));
            assert!(matches!(rs.cell(19, 1), Some(v) if v.as_str() == Some(payload)));
        }
        // Reopen existing DB when parent directory already exists (fast path).
        let db2 = Database::open_rw("/nested/sub/app.db")?;
        let mut db2_scope = Scoped::new(db2, Database::close);
        let db2 = &mut *db2_scope;
        assert_eq!(erg_count(db2, "SELECT count(*) FROM blobs")?, 20);
        // Invalid paths fail Io without creating directories.
        assert!(erg_open_rw_err("") == Some(Error::Io));
        assert!(erg_open_rw_err("/bad\x00/app.db") == Some(Error::Io));
        assert!(erg_open_rw_err("/trail/sub/") == Some(Error::Io));
        assert!(!fs::exists("/trail")?);
        // Dot-leaf and root paths fail Io without creating parent directories.
        assert!(erg_open_rw_err("/newdir/.") == Some(Error::Io));
        assert!(erg_open_rw_err("/newdir/..") == Some(Error::Io));
        assert!(!fs::exists("/newdir")?);
        assert!(erg_open_rw_err(".") == Some(Error::Io));
        assert!(erg_open_rw_err("..") == Some(Error::Io));
        assert!(erg_open_rw_err("/") == Some(Error::Io));
        // Bare and "./"-prefixed relative filenames open cleanly.
        {
            let bare = Database::open_rw("foo.db")?;
            let mut bare_scope = Scoped::new(bare, Database::close);
            let bare = &mut *bare_scope;
            let _ = bare.exec("CREATE TABLE r(x INT); INSERT INTO r VALUES(1)")?;
            assert_eq!(erg_count(bare, "SELECT count(*) FROM r")?, 1);
        }
        {
            let dot = Database::open_rw("./bar.db")?;
            let mut dot_scope = Scoped::new(dot, Database::close);
            let dot = &mut *dot_scope;
            let _ = dot.exec("CREATE TABLE r(x INT); INSERT INTO r VALUES(2)")?;
            assert_eq!(erg_count(dot, "SELECT count(*) FROM r")?, 1);
        }
        // Regular file in place of parent directory fails Io.
        fs::write("/blocker", b"not-a-dir")?;
        assert!(erg_open_rw_err("/blocker/app.db") == Some(Error::Io));
        assert!(erg_open_rw_err("/blocker/deep/app.db") == Some(Error::Io));
    }
    // Symlink-to-directory parent succeeds; symlink-to-file, dangling, and loop fail Io.
    if target_os() as u8 != 2 {
        {
            let tmp = TempDir::with_prefix("erg-open-sym")?;
            let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
            let tmp = &mut *tmp_scope;
            let root = tmp.path();
            let real_dir = Str::from(format!("{root}/real_dir"));
            let real_file = Str::from(format!("{root}/real_file"));
            fs::make_dir_all(&real_dir)?;
            fs::write(&real_file, b"file")?;
            let dir_link = Str::from(format!("{root}/dir_link"));
            let file_link = Str::from(format!("{root}/file_link"));
            let dead_link = Str::from(format!("{root}/dead_link"));
            let loop_link = Str::from(format!("{root}/loop_link"));
            fs::symlink(&real_dir, &dir_link)?;
            fs::symlink(&real_file, &file_link)?;
            fs::symlink(&Str::from(format!("{root}/missing_target")), &dead_link)?;
            fs::symlink(&loop_link, &loop_link)?;
            {
                let db = Database::open_rw(&Str::from(format!("{dir_link}/app.db")))?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec("CREATE TABLE s(x INT); INSERT INTO s VALUES(9)")?;
                assert_eq!(erg_count(db, "SELECT x FROM s")?, 9);
            }
            assert!(fs::exists(&Str::from(format!("{real_dir}/app.db")))?);
            assert!(erg_open_rw_err(&Str::from(format!("{file_link}/app.db"))) == Some(Error::Io));
            assert!(erg_open_rw_err(&Str::from(format!("{dead_link}/app.db"))) == Some(Error::Io));
            assert!(erg_open_rw_err(&Str::from(format!("{loop_link}/app.db"))) == Some(Error::Io));
        }
    };
    Ok(())
}

#[test]
fn database_returning_params_collects_insert_update_delete_returning_empty_sets_and_rolls_back_on_failure()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE items(id INTEGER PRIMARY KEY, name TEXT UNIQUE, qty INT)")?;
        // INSERT ... RETURNING (multiple rows, column names, outcome counters).
        let ins = db.returning_params(
            "INSERT INTO items(name, qty) VALUES(?, ?), (?, ?) RETURNING id, name, qty",
            &[
                OwnedVal::text("apple"),
                OwnedVal::Int(3),
                OwnedVal::text("banana"),
                OwnedVal::Int(5),
            ],
        )?;
        assert!(ins.len() == 2 && !ins.is_empty());
        assert_eq!(ins.columns.len() as u64, 3);
        assert!(
            ins.columns[0].name == "id"
                && ins.columns[1].name == "name"
                && ins.columns[2].name == "qty"
        );
        assert!(ins.outcome.rows == 2 && ins.outcome.peak_rows == 2);
        assert!(ins.outcome.changes == 2 && ins.outcome.last_insert_rowid == 2);
        assert!(matches!(ins.cell(0, 0), Some(v) if v.as_i64() == Some(1)));
        assert!(matches!(ins.cell(0, 1), Some(v) if v.as_str() == Some(Str::lit("apple"))));
        assert!(matches!(ins.cell(1, 0), Some(v) if v.as_i64() == Some(2)));
        assert!(matches!(ins.cell(1, 2), Some(v) if v.as_i64() == Some(5)));
        // UPDATE ... RETURNING with numbered and repeated ?1 slots.
        let upd = db.returning_params("UPDATE items SET qty = qty + ?1 WHERE id = ?2 AND qty < ?1 * 10 RETURNING id, qty AS new_qty", &[OwnedVal::Int(10), OwnedVal::Int(1)])?;
        assert_eq!(upd.len(), 1);
        assert!(upd.columns.len() == 2 && upd.columns[1].name == "new_qty");
        assert_eq!(upd.outcome.changes, 1);
        assert!(matches!(upd.cell(0, 1), Some(v) if v.as_i64() == Some(13)));
        // Empty RETURNING (zero matching rows) preserves column metadata.
        let empty = db.returning_params(
            "UPDATE items SET qty = ? WHERE id = ? RETURNING id, name",
            &[OwnedVal::Int(99), OwnedVal::Int(999)],
        )?;
        assert!(empty.is_empty() && empty.columns.len() == 2 && empty.outcome.changes == 0);
        // DELETE ... RETURNING.
        let del = db.returning_params(
            "DELETE FROM items WHERE id = ? RETURNING name",
            &[OwnedVal::Int(2)],
        )?;
        assert!(del.len() == 1 && del.outcome.changes == 1);
        assert!(matches!(del.cell(0, 0), Some(v) if v.as_str() == Some(Str::lit("banana"))));
        // Statement without RETURNING succeeds with 0 rows and 0 columns.
        let plain = db.returning_params(
            "INSERT INTO items(name, qty) VALUES(?, ?)",
            &[OwnedVal::text("cherry"), OwnedVal::Int(2)],
        )?;
        assert!(plain.is_empty() && plain.columns.is_empty() && plain.outcome.changes == 1);
        // Constraint error on second row rolls back statement atomically and releases statement cleanly.
        let fail_ins = db.returning_params(
            "INSERT INTO items(name, qty) VALUES(?, ?), (?, ?) RETURNING id, name",
            &[
                OwnedVal::text("date"),
                OwnedVal::Int(4),
                OwnedVal::text("apple"),
                OwnedVal::Int(1),
            ],
        );
        assert!(matches!(fail_ins, Err(Error::Constraint)));
        assert!(!db.is_in_transaction());
        assert_eq!(erg_count(db, "SELECT count(*) FROM items")?, 2);
        // Statement was released: subsequent DDL and queries do not fail with Busy.
        let _ = db.exec("CREATE TABLE extra(x INT)")?;
        let sel = db.returning_params("SELECT ? + 1 AS total", &[OwnedVal::Int(41)])?;
        assert!(sel.len() == 1 && sel.columns.len() == 1 && sel.columns[0].name == "total");
        assert!(matches!(sel.cell(0, 0), Some(v) if v.as_i64() == Some(42)));
        // Constraint error inside an explicit transaction leaves earlier tx rows intact.
        db.transaction(|tx: &mut Database| {
            let _ = tx.exec_params("INSERT INTO extra(x) VALUES(?)", &[OwnedVal::Int(10)])?;
            let bad = tx.returning_params(
                "INSERT INTO items(name, qty) VALUES(?, ?) RETURNING id",
                &[OwnedVal::text("apple"), OwnedVal::Int(9)],
            );
            assert!(matches!(bad, Err(Error::Constraint)));
            assert!(tx.is_in_transaction());
            Ok::<_, Error>(())
        })?;
        assert_eq!(erg_count(db, "SELECT count(*) FROM extra")?, 1);
        // Validation errors match exec_params and release cleanly.
        assert!(matches!(
            db.returning_params("INSERT INTO items(name) VALUES(?)", &[]),
            Err(Error::Usage)
        ));
        assert!(matches!(
            db.returning_params(
                "INSERT INTO items(name) VALUES(?)",
                &[OwnedVal::text("a"), OwnedVal::text("b")]
            ),
            Err(Error::Usage)
        ));
        assert!(matches!(db.returning_params("", &[]), Err(Error::Usage)));
        assert!(matches!(
            db.returning_params("SELECT 1; SELECT 2", &[]),
            Err(Error::Usage)
        ));
        Ok(())
    }
}

#[test]
fn database_returning_executes_parameterless_returning_statements_and_validates_input() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE items(id INTEGER PRIMARY KEY, name TEXT UNIQUE, qty INT)")?;
        // INSERT ... RETURNING.
        let ins = db.returning(
            "INSERT INTO items(name, qty) VALUES('cherry', 7) RETURNING id, name, qty",
        )?;
        assert!(ins.len() == 1 && ins.columns.len() == 3);
        assert_eq!(ins.outcome.changes, 1);
        assert!(matches!(ins.cell(0, 0), Some(v) if v.as_i64() == Some(1)));
        assert!(matches!(ins.cell(0, 1), Some(v) if v.as_str() == Some(Str::lit("cherry"))));
        assert!(matches!(ins.cell(0, 2), Some(v) if v.as_i64() == Some(7)));
        // UPDATE ... RETURNING with a matching row.
        let upd = db.returning("UPDATE items SET qty = 8 WHERE name = 'cherry' RETURNING qty")?;
        assert!(upd.len() == 1 && upd.outcome.changes == 1);
        assert!(matches!(upd.cell(0, 0), Some(v) if v.as_i64() == Some(8)));
        // UPDATE ... RETURNING with zero matching rows.
        let miss = db.returning("UPDATE items SET qty = 9 WHERE name = 'missing' RETURNING id")?;
        assert!(miss.is_empty() && miss.outcome.changes == 0);
        // DELETE ... RETURNING.
        let del = db.returning("DELETE FROM items WHERE name = 'cherry' RETURNING name")?;
        assert!(del.len() == 1 && del.outcome.changes == 1);
        assert!(matches!(del.cell(0, 0), Some(v) if v.as_str() == Some(Str::lit("cherry"))));
        // Validation errors match returning_params and release cleanly.
        assert!(matches!(db.returning(""), Err(Error::Usage)));
        assert!(matches!(
            db.returning("SELECT 1; SELECT 2"),
            Err(Error::Usage)
        ));
        assert!(matches!(
            db.returning("INSERT INTO items(name) VALUES(?)"),
            Err(Error::Usage)
        ));
        assert!(matches!(db.returning("SELECT 1\0"), Err(Error::Usage)));
        // Plain read still works and leaves no transaction open.
        let sel = db.returning("SELECT 42 AS n")?;
        // Plain SELECT preserves prior DML changes() count in SQLite.
        assert!(sel.len() == 1 && sel.outcome.changes == 1);
        assert!(matches!(sel.cell(0, 0), Some(v) if v.as_i64() == Some(42)));
        assert!(!db.is_in_transaction());
        Ok(())
    }
}

#[test]
fn database_transaction_immediate_acquires_write_lock_upfront_commits_and_rolls_back_on_error()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE jobs(id INTEGER PRIMARY KEY, state TEXT)")?;
        assert!(!db.is_in_transaction());
        // Normal commit returning value.
        let claimed = db.transaction_immediate(|tx: &mut Database| {
            assert!(tx.is_in_transaction());
            let rs = tx.returning_params(
                "INSERT INTO jobs(state) VALUES(?) RETURNING id",
                &[OwnedVal::text("running")],
            )?;
            if let Some(v) = rs.cell(0, 0) {
                Ok::<_, Error>(v.as_i64().unwrap_or_else(|| -1))
            } else {
                Ok(-1)
            }
        })?;
        assert_eq!(claimed, 1);
        assert!(!db.is_in_transaction());
        assert_eq!(erg_count(db, "SELECT count(*) FROM jobs")?, 1);
        // Rollback on custom error.
        let err_code: u64 = match db.transaction_immediate(|tx: &mut Database| {
            let _ = tx.exec_params(
                "INSERT INTO jobs(state) VALUES(?)",
                &[OwnedVal::text("aborted")],
            )?;
            Err(ErgAppErr { code: 88 }.into())
        }) {
            Ok(v) => v,
            Err(ErgErr::App(ErgAppErr { code })) => code,
            Err(e) => return Err(e.into()),
        };
        assert_eq!(err_code, 88);
        assert!(!db.is_in_transaction());
        assert_eq!(erg_count(db, "SELECT count(*) FROM jobs")?, 1);
        // Nesting fails Transaction without rolling back the outer transaction.
        db.transaction_immediate(|tx: &mut Database| {
            let _ = tx.exec_params(
                "INSERT INTO jobs(state) VALUES(?)",
                &[OwnedVal::text("kept")],
            )?;
            let nested = tx.transaction_immediate(|_inner: &mut Database| Ok(()));
            assert!(matches!(nested, Err(Error::Transaction)));
            assert!(tx.is_in_transaction());
            Ok::<_, Error>(())
        })?;
        assert!(!db.is_in_transaction());
        assert_eq!(erg_count(db, "SELECT count(*) FROM jobs")?, 2);
        // Read-only database rejects BEGIN IMMEDIATE with Transaction.
        fs::write("/erg_imm_ro.db", &fixture(&FIXTURE_BASIC))?;
        let ro = Database::open("/erg_imm_ro.db")?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        assert!(matches!(
            ro.transaction_immediate(|_tx: &mut Database| Ok(())),
            Err(Error::Transaction)
        ));
        assert!(!ro.is_in_transaction());
    }
    // On POSIX WAL, BEGIN IMMEDIATE takes the write lock before any DML runs,
    // so a second writer fails Busy on BEGIN IMMEDIATE (and open_rw creates nested dir on disk).
    if target_os() as u8 != 2 {
        {
            let tmp = TempDir::with_prefix("erg-imm-wal")?;
            let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
            let tmp = &mut *tmp_scope;
            let db_path = Str::from(format!("{}/nested/wal.db", tmp.path()));
            let w1 = Database::open_rw(&db_path)?;
            let mut w1_scope = Scoped::new(w1, Database::close);
            let w1 = &mut *w1_scope;
            let _ = w1.exec("PRAGMA journal_mode=WAL; CREATE TABLE q(x INT)")?;
            let w2 = Database::open_rw(&db_path)?;
            let mut w2_scope = Scoped::new(w2, Database::close);
            let w2 = &mut *w2_scope;
            w1.transaction_immediate(|_tx: &mut Database| {
                // w1 has issued no write yet, yet w2 cannot begin IMMEDIATE.
                let rival = w2.transaction_immediate(|_t2: &mut Database| Ok(()));
                assert!(matches!(rival, Err(Error::Busy)));
                assert!(!w2.is_in_transaction());
                Ok::<_, Error>(())
            })?;
            // Once w1 commits, w2 can enter transaction_immediate immediately.
            w2.transaction_immediate(|tx: &mut Database| {
                let _ = tx.exec_params("INSERT INTO q(x) VALUES(?)", &[OwnedVal::Int(1)])?;
                Ok::<_, Error>(())
            })?;
            assert_eq!(erg_count(w1, "SELECT count(*) FROM q")?, 1);
        }
    };
    Ok(())
}

#[test]
fn database_returning_params_rolls_back_active_drain_on_mid_drain_resourcelimit() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v TEXT)")?;
        assert_eq!(
            db.exec_params("INSERT INTO t(v) VALUES(?)", &[OwnedVal::text("seed")])?,
            1
        );
        assert!(db.total_changes() == 1 && db.last_insert_rowid() == 1);
        // Autocommit: first row fits in 200 bytes (80 + 32 + 32 + 1 = 145), second row trips
        // ResourceLimit mid-drain. Neither row may commit, and counters/locks stay clean;
        // per SQLite and publish_aborted (see dml_counters_tests.blood), last_insert_rowid retains
        // rowid 3 from the already-applied INSERT rows even when the drain is cancelled.
        let ac_err = returning_params_with_cap(
            db,
            "INSERT INTO t(v) VALUES(?), (?) RETURNING id, v",
            &[OwnedVal::text("a"), OwnedVal::text("b")],
            200,
        );
        assert!(matches!(ac_err, Err(Error::ResourceLimit)));
        assert!(!db.is_in_transaction());
        assert!(db.changes() == 0 && db.total_changes() == 1 && db.last_insert_rowid() == 3);
        assert_eq!(erg_count(db, "SELECT count(*) FROM t")?, 1);
        // Subsequent write succeeds without Busy.
        assert_eq!(
            db.exec_params("INSERT INTO t(v) VALUES(?)", &[OwnedVal::text("after-ac")])?,
            1
        );
        assert_eq!(erg_count(db, "SELECT count(*) FROM t")?, 2);
        // Explicit transaction: prior statement stays intact, failing statement rolls back,
        // and subsequent writes inside the same transaction still succeed and commit.
        db.transaction(|tx: &mut Database| {
            assert_eq!(
                tx.exec_params("INSERT INTO t(v) VALUES(?)", &[OwnedVal::text("kept")])?,
                1
            );
            let tx_err = returning_params_with_cap(
                tx,
                "INSERT INTO t(v) VALUES(?), (?) RETURNING id, v",
                &[OwnedVal::text("x"), OwnedVal::text("y")],
                200,
            );
            assert!(matches!(tx_err, Err(Error::ResourceLimit)));
            assert!(tx.is_in_transaction());
            assert_eq!(tx.changes(), 0);
            assert_eq!(erg_count(tx, "SELECT count(*) FROM t")?, 3);
            assert_eq!(
                tx.exec_params("INSERT INTO t(v) VALUES(?)", &[OwnedVal::text("after-tx")])?,
                1
            );
            Ok::<_, Error>(())
        })?;
        assert!(!db.is_in_transaction());
        assert_eq!(erg_count(db, "SELECT count(*) FROM t")?, 4);
        Ok(())
    }
}

#[test]
fn database_returning_params_describes_columns_after_step_rebind_and_preserves_metadata()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v TEXT COLLATE NOCASE); INSERT INTO t VALUES(1, 'old')")?;
        // Non-empty RETURNING * after ALTER TABLE ADD COLUMN between prepare and first step.
        let mut st1 = db.prepare("UPDATE t SET v = ? WHERE k = ? RETURNING *")?;
        let alt1 = db.exec("ALTER TABLE t ADD COLUMN extra INT DEFAULT 88");
        if let Err(e) = alt1 {
            let _ = finish_on_owner(&mut st1, db);
            release_statement(st1);
            return Err(e.into());
        }
        let rs1 = returning_stmt_with_cap(
            db,
            st1,
            &[OwnedVal::text("new"), OwnedVal::Int(1)],
            MAX_RETAINED,
        )?;
        assert!(rs1.len() == 1 && rs1.columns.len() == 3);
        assert!(rs1.columns[0].name == "k" && matches!(rs1.columns[0].affinity, Affinity::Integer));
        assert!(
            rs1.columns[1].name == "v"
                && matches!(rs1.columns[1].affinity, Affinity::Text)
                && matches!(rs1.columns[1].coll, Collation::NoCase)
        );
        assert!(
            rs1.columns[2].name == "extra" && matches!(rs1.columns[2].affinity, Affinity::Integer)
        );
        assert!(matches!(rs1.cell(0, 0), Some(v) if v.as_i64() == Some(1)));
        assert!(matches!(rs1.cell(0, 1), Some(v) if v.as_str() == Some(Str::lit("new"))));
        assert!(matches!(rs1.cell(0, 2), Some(v) if v.as_i64() == Some(88)));
        // Zero-row RETURNING * after a second schema change describes the rebound columns at .Done.
        let mut st2 = db.prepare("UPDATE t SET v = ? WHERE k = ? RETURNING *")?;
        let alt2 = db.exec("ALTER TABLE t ADD COLUMN tag TEXT DEFAULT 'z'");
        if let Err(e) = alt2 {
            let _ = finish_on_owner(&mut st2, db);
            release_statement(st2);
            return Err(e.into());
        }
        let rs2 = returning_stmt_with_cap(
            db,
            st2,
            &[OwnedVal::text("none"), OwnedVal::Int(999)],
            MAX_RETAINED,
        )?;
        assert!(rs2.is_empty() && rs2.columns.len() == 4);
        assert!(rs2.columns[3].name == "tag" && matches!(rs2.columns[3].affinity, Affinity::Text));
        Ok(())
    }
}

pub fn erg_finish(st: Statement, db: &mut Database) -> Option<Error> {
    match Statement::finish(st, db) {
        StatementEnd::Closed => None,
        StatementEnd::Failed(e) => Some(e),
        StatementEnd::WrongOwner(still) => {
            release_statement(still);
            Some(Error::Usage)
        }
    }
}

#[test]
fn database_last_constraint_kind_classifies_constraints_and_clears_staleness() -> TestResult {
    assert!(constraint_kind_of_ext(0) == None);
    assert!(constraint_kind_of_ext(EXT_BUSY_SNAPSHOT) == None);
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(db.last_constraint_kind() == None);
        let _ = db.exec(
            "    PRAGMA foreign_keys = ON;
    CREATE TABLE p(id INTEGER PRIMARY KEY, u INT UNIQUE, nn INT NOT NULL, ck INT CHECK(ck > 0));
    INSERT INTO p VALUES(1, 10, 1, 5);
    CREATE TABLE tp(k TEXT PRIMARY KEY);
    INSERT INTO tp VALUES('a');
    CREATE TABLE cp(a INT, b INT, PRIMARY KEY(a, b));
    INSERT INTO cp VALUES(1, 2);
    CREATE TABLE c(id INT, pid INT REFERENCES p(id));
    CREATE TABLE dc(pid INT REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED);
    CREATE TABLE r(v INT);
    INSERT INTO r(rowid, v) VALUES(7, 1);
    CREATE TRIGGER tr_r BEFORE INSERT ON r WHEN NEW.v < 0 BEGIN SELECT RAISE(ABORT, 'neg'); END;
    CREATE TABLE stt(x INT) STRICT;",
        )?;
        assert!(db.last_constraint_kind() == None);
        // UNIQUE
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(2, 10, 1, 5)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        // INTEGER PRIMARY KEY, TEXT PRIMARY KEY, composite PRIMARY KEY
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(1, 20, 1, 5)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::PrimaryKey));
        assert!(matches!(
            db.exec("INSERT INTO tp VALUES('a')"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::PrimaryKey));
        assert!(matches!(
            db.exec("INSERT INTO cp VALUES(1, 2)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::PrimaryKey));
        // Explicit rowid on table without declared PRIMARY KEY
        assert!(matches!(
            db.exec("INSERT INTO r(rowid, v) VALUES(7, 2)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::RowId));
        // FOREIGN KEY, NOT NULL, CHECK, TRIGGER, STRICT DATATYPE
        assert!(matches!(
            db.exec("INSERT INTO c VALUES(1, 999)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::ForeignKey));
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(2, 20, NULL, 5)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::NotNull));
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(2, 20, 1, -1)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Check));
        assert!(matches!(
            db.exec("INSERT INTO r(v) VALUES(-5)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Trigger));
        assert!(matches!(
            db.exec("INSERT INTO stt VALUES('bad')"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::DataType));
        // Succeeding query, exec, INSERT, and INSERT OR IGNORE clear last_constraint_kind.
        let _ = db.query("SELECT 1")?;
        assert!(db.last_constraint_kind() == None);
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(2, 10, 1, 5)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        let _ = db.exec("INSERT INTO p VALUES(2, 20, 1, 5)")?;
        assert!(db.last_constraint_kind() == None);
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(3, 10, 1, 5)"),
            Err(Error::Constraint)
        ));
        let _ = db.exec("INSERT OR IGNORE INTO p VALUES(3, 30, NULL, 5)")?;
        assert!(db.last_constraint_kind() == None);
        // Subsequent non-constraint failure (syntax / usage) clears stale Unique.
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(3, 10, 1, 5)"),
            Err(Error::Constraint)
        ));
        assert!(matches!(
            db.exec("SELECT 'unterminated"),
            Err(Error::Sql(_))
        ));
        assert!(db.last_constraint_kind() == None);
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(3, 10, 1, 5)"),
            Err(Error::Constraint)
        ));
        assert!(matches!(db.exec("SELECT 1\0"), Err(Error::Usage)));
        assert!(db.last_constraint_kind() == None);
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(3, 10, 1, 5)"),
            Err(Error::Constraint)
        ));
        match db.prepare("SELECT (") {
            Ok(st) => {
                let _ = erg_finish(st, db);
                assert!(false);
            }
            Err(Error::Sql(_)) => {}
            Err(_) => {
                assert!(false);
            }
        }
        assert!(db.last_constraint_kind() == None);
        // Statement.step failure survives repeated step and Statement.finish; query clears it.
        let mut st1 = db.prepare("INSERT INTO p VALUES(3, 10, 1, 5)")?;
        assert!(matches!(st1.step(db), Err(Error::Constraint)));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        assert!(matches!(st1.step(db), Err(Error::Constraint)));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        assert!(erg_finish(st1, db) == Some(Error::Constraint));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        let _ = db.query("SELECT 1")?;
        assert!(db.last_constraint_kind() == None);
        // Failed Statement.reset re-reports the error and preserves kind; reset once Ready clears it.
        let mut st2 = db.prepare("INSERT INTO p VALUES(3, 10, 1, 5)")?;
        assert!(matches!(st2.step(db), Err(Error::Constraint)));
        assert!(matches!(st2.reset(db), Err(Error::Constraint)));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        assert!(matches!(st2.reset(db), Ok(_)));
        assert!(db.last_constraint_kind() == None);
        assert!(erg_finish(st2, db) == None);
        // exec_params and returning_params preserve constraint kind and clear on subsequent success.
        assert!(matches!(
            db.exec_params("INSERT INTO p VALUES(3, ?, 1, 5)", &[OwnedVal::Int(10)]),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        assert!(matches!(
            db.returning_params(
                "INSERT INTO p VALUES(3, 30, ?, 5) RETURNING id",
                &[OwnedVal::Null]
            ),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::NotNull));
        let ok_rs = db.returning_params("INSERT INTO p VALUES(3, 30, 1, 5) RETURNING id", &[])?;
        assert!(ok_rs.len() == 1 && db.last_constraint_kind() == None);
        // Database.transaction and transaction_immediate preserve kind across internal ROLLBACK.
        let tx_dup = db.transaction(|tx: &mut Database| {
            let _ = tx.exec("INSERT INTO p VALUES(4, 10, 1, 5)")?;
            Ok(())
        });
        assert!(matches!(tx_dup, Err(Error::Constraint)));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        let tx_fk = db.transaction_immediate(|tx: &mut Database| {
            let _ = tx.exec("INSERT INTO dc VALUES(999)")?;
            Ok(())
        });
        assert!(matches!(tx_fk, Err(Error::Constraint)));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::ForeignKey));
        // Explicit ROLLBACK is a new statement and clears last_constraint_kind.
        let _ = db.exec("BEGIN")?;
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(4, 10, 1, 5)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        let _ = db.exec("ROLLBACK")?;
        assert!(db.last_constraint_kind() == None);
        // Interleaved failed statements preserve their own extended code across step/reset/finish/cancel.
        let mut st_nn = db.prepare("INSERT INTO p VALUES(4, 40, NULL, 5)")?;
        let mut st_uq = match db.prepare("INSERT INTO p VALUES(4, 10, 1, 5)") {
            Ok(s) => s,
            Err(e) => {
                let _ = erg_finish(st_nn, db);
                return Err(e.into());
            }
        };
        assert!(matches!(st_nn.step(db), Err(Error::Constraint)));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::NotNull));
        assert!(matches!(st_uq.step(db), Err(Error::Constraint)));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        assert!(matches!(st_nn.step(db), Err(Error::Constraint)));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::NotNull));
        assert!(matches!(st_uq.step(db), Err(Error::Constraint)));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        assert!(matches!(st_nn.reset(db), Err(Error::Constraint)));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::NotNull));
        assert!(erg_finish(st_uq, db) == Some(Error::Constraint));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        // Once reset to Ready, failed_ext is cleared and resetting again clears pager err_ext.
        assert!(matches!(st_nn.reset(db), Ok(_)));
        assert!(db.last_constraint_kind() == None);
        assert!(erg_finish(st_nn, db) == None);
        let mut st_ck = db.prepare("INSERT INTO p VALUES(4, 40, 1, -1)")?;
        let mut st_fk = match db.prepare("INSERT INTO c VALUES(1, 999)") {
            Ok(s) => s,
            Err(e) => {
                let _ = erg_finish(st_ck, db);
                return Err(e.into());
            }
        };
        assert!(matches!(st_ck.step(db), Err(Error::Constraint)));
        assert!(matches!(st_fk.step(db), Err(Error::Constraint)));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::ForeignKey));
        assert!(erg_finish(st_ck, db) == Some(Error::Constraint));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Check));
        assert!(erg_finish(st_fk, db) == Some(Error::Constraint));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::ForeignKey));
        let mut st_nn_cancel = db.prepare("INSERT INTO p VALUES(4, 40, NULL, 5)")?;
        assert!(matches!(st_nn_cancel.step(db), Err(Error::Constraint)));
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(4, 10, 1, 5)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        assert!(
            (match Statement::cancel(st_nn_cancel, db) {
                StatementEnd::Failed(Error::Constraint) => true,
                StatementEnd::Closed | StatementEnd::Failed(_) => false,
                StatementEnd::WrongOwner(back) => {
                    let _ = erg_finish(back, db);
                    false
                }
            })
        );
        assert!(db.last_constraint_kind() == Some(ConstraintKind::NotNull));
        // Non-constraint failed statement re-reported after UNIQUE clears stale Unique.
        let _ = db.exec("BEGIN")?;
        let mut st_tx = db.prepare("BEGIN")?;
        assert!(matches!(st_tx.step(db), Err(Error::Transaction)));
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(4, 10, 1, 5)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        assert!(matches!(st_tx.step(db), Err(Error::Transaction)));
        assert!(db.last_constraint_kind() == None);
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(4, 10, 1, 5)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        assert!(erg_finish(st_tx, db) == Some(Error::Transaction));
        assert!(db.last_constraint_kind() == None);
        let _ = db.exec("ROLLBACK")?;
        // Busy statement interleaved with UNIQUE clears stale Unique across step/reset/finish.
        let mut seed_db = Database::open_writer("/erg_busy_interleave.db", "/")?;
        let seed_res = seed_db.exec("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(u INT UNIQUE); INSERT INTO t VALUES(1)");
        Database::close(seed_db);
        assert!(matches!(seed_res, Ok(_)));
        let db_b = Database::open_writer("/erg_busy_interleave.db", "/")?;
        let mut db_b_scope = Scoped::new(db_b, Database::close);
        let db_b = &mut *db_b_scope;
        let db_a = Database::open_writer("/erg_busy_interleave.db", "/")?;
        let mut db_a_scope = Scoped::new(db_a, Database::close);
        let db_a = &mut *db_a_scope;
        db_a.set_busy_timeout(Duration { ns: 0 * 1_000_000 });
        let mut st_busy = db_a.prepare("BEGIN IMMEDIATE")?;
        let mut st_busy2 = match db_a.prepare("BEGIN IMMEDIATE") {
            Ok(s) => s,
            Err(e) => {
                let _ = erg_finish(st_busy, db_a);
                return Err(e.into());
            }
        };
        assert!(matches!(db_b.exec("BEGIN IMMEDIATE"), Ok(_)));
        assert!(matches!(st_busy.step(db_a), Err(Error::Busy)));
        assert!(matches!(st_busy2.step(db_a), Err(Error::Busy)));
        assert!(matches!(db_b.exec("ROLLBACK"), Ok(_)));
        assert!(matches!(
            db_a.exec("INSERT INTO t VALUES(1)"),
            Err(Error::Constraint)
        ));
        assert!(db_a.last_constraint_kind() == Some(ConstraintKind::Unique));
        assert!(matches!(st_busy.step(db_a), Err(Error::Busy)));
        assert!(db_a.last_constraint_kind() == None);
        assert!(matches!(
            db_a.exec("INSERT INTO t VALUES(1)"),
            Err(Error::Constraint)
        ));
        assert!(db_a.last_constraint_kind() == Some(ConstraintKind::Unique));
        assert!(matches!(st_busy.reset(db_a), Err(Error::Busy)));
        assert!(db_a.last_constraint_kind() == None);
        assert!(erg_finish(st_busy, db_a) == None);
        assert!(matches!(
            db_a.exec("INSERT INTO t VALUES(1)"),
            Err(Error::Constraint)
        ));
        assert!(db_a.last_constraint_kind() == Some(ConstraintKind::Unique));
        assert!(erg_finish(st_busy2, db_a) == Some(Error::Busy));
        assert!(db_a.last_constraint_kind() == None);
        // WrongOwner on finish and cancel clears stale last_constraint_kind for symmetry with step/reset.
        let st_other = db_a.prepare("SELECT 1")?;
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(4, 10, 1, 5)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        let st_other2 = match Statement::finish(st_other, db) {
            StatementEnd::WrongOwner(back) => back,
            StatementEnd::Closed | StatementEnd::Failed(_) => {
                assert!(false);
                return Err(Error::Usage.into());
            }
        };
        assert!(db.last_constraint_kind() == None);
        assert!(matches!(
            db.exec("INSERT INTO p VALUES(4, 10, 1, 5)"),
            Err(Error::Constraint)
        ));
        assert!(db.last_constraint_kind() == Some(ConstraintKind::Unique));
        let st_other3 = match Statement::cancel(st_other2, db) {
            StatementEnd::WrongOwner(back) => back,
            StatementEnd::Closed | StatementEnd::Failed(_) => {
                assert!(false);
                return Err(Error::Usage.into());
            }
        };
        assert!(db.last_constraint_kind() == None);
        assert!(erg_finish(st_other3, db_a) == None);
        Ok(())
    }
}

#[test]
fn direct_read_stops_frame_when_start_frame_fails() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db-direct-read-stop", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("CREATE TABLE t(a INTEGER PRIMARY KEY, b TEXT); INSERT INTO t VALUES(1, 'x')")?;
        fresh_catalog(&mut db.session)?;
        let Some(d) = compile_direct(&mut db.session, "SELECT b FROM t WHERE a=?", 1)? else {
            return Err(Error::Corrupt.into());
        };
        let _ = db.exec("DROP TABLE t")?;
        fresh_catalog(&mut db.session)?;
        let Some(cat) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let mut frames: Vec<ReadCursor> = vec![empty_cursor(&(&*d.plan).source)];
        frames[0].resume = ScanResume::Point(77);
        frames[0].mutation = Some(db.session.pager.mutation);
        let mut rel = relation();
        assert!(matches!(
            direct_read(
                &mut db.session.pager,
                &cat.schema,
                &d,
                &[OwnedVal::Int(1)],
                &mut frames,
                &mut rel
            ),
            Err(Error::Corrupt)
        ));
        assert!(
            matches!(frames[0].resume, ScanResume::End)
                && matches!(frames[0].mutation, None)
                && !frames[0].use_bound_lits
                && frames[0].bound_lits.is_empty()
        );
        let mut fresh: Vec<ReadCursor> = Vec::new();
        let mut rel2 = relation();
        assert!(matches!(
            direct_read(
                &mut db.session.pager,
                &cat.schema,
                &d,
                &[OwnedVal::Int(1)],
                &mut fresh,
                &mut rel2
            ),
            Err(Error::Corrupt)
        ));
        assert!(
            fresh.len() == 1
                && matches!(fresh[0].resume, ScanResume::End)
                && matches!(fresh[0].mutation, None)
        );
        Ok(())
    }
}
