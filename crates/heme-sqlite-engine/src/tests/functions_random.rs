use super::*;
use crate::random::block;

struct TestRandom(usize, u8);
impl heme_rt::sys::Random for TestRandom {
    fn bytes(&self, n: u64) -> Result<Vec<u8>, heme_rt::Errno> {
        assert_eq!(n, 32);
        if self.0 == 0 {
            return Err(heme_rt::Errno { code: 5 });
        }
        Ok(vec![self.1; self.0])
    }
}

#[test]
fn seed_random_and_execute_script_stdio_validate_random_bytes_32() -> TestResult {
    let _fs = MemRoot::new();
    let mut db = Scoped::new(Database::open_memory_rw()?, Database::close);
    for source in [TestRandom(0, 0), TestRandom(31, 0x11), TestRandom(33, 0x22)] {
        let _random = heme_rt::sys::RANDOM.provide(Arc::new(source));
        assert!(matches!(db.seed_random(), Err(Error::Io)));
    }
    assert!(matches!(
        db.query("SELECT random()"),
        Err(Error::UnseededRandom)
    ));
    {
        let _random = heme_rt::sys::RANDOM.provide(Arc::new(TestRandom(32, 0x33)));
        db.seed_random()?;
    }
    assert_eq!(int(&mut db, "SELECT random()")?, expected(&[0x33; 32], 0));
    {
        let _random = heme_rt::sys::RANDOM.provide(Arc::new(TestRandom(16, 0x44)));
        assert!(matches!(db.seed_random(), Err(Error::Io)));
    }
    assert_eq!(int(&mut db, "SELECT random()")?, expected(&[0x33; 32], 1));
    let _capture = heme_rt::sys::stdio::Capture::provide();
    let _clock = heme_rt::sys::clock::Fixed::provide();
    {
        let _random = heme_rt::sys::RANDOM.provide(Arc::new(TestRandom(32, 0x77)));
        stdout::clear_stdout();
        execute_script_stdio(
            "/stdio_rt.db",
            "SELECT length(randomblob(32)), random() != random()",
            false,
            "",
        )?;
        assert_eq!(stdout::stdout_bytes().as_slice(), b"32\t1\n");
    }
    let _random = heme_rt::sys::RANDOM.provide(Arc::new(TestRandom(0, 0)));
    assert!(matches!(
        execute_script_stdio("/stdio_rt.db", "SELECT 1", false, ""),
        Err(Error::Io)
    ));
    Ok(())
}

fn int(db: &mut Database, sql: &str) -> Result<i64, Error> {
    integer_cell(&db.query(sql)?.rows[0].vals[0])
}
fn expected(seed: &[u8; 32], nonce: u64) -> i64 {
    let mut b = [0; 64];
    block(seed, nonce, 0, &mut b);
    i64::from_le_bytes(b[..8].try_into().unwrap())
}

#[test]
fn unseeded_connections_and_fd_script_helpers_refuse_random_and_randomblob() -> TestResult {
    let _fs = MemRoot::new();
    let mut mem = Scoped::new(Database::open_memory_rw()?, Database::close);
    for sql in [
        "SELECT random()",
        "SELECT randomblob(16)",
        "SELECT randomblob(1024)",
    ] {
        assert!(matches!(mem.query(sql), Err(Error::UnseededRandom)));
    }
    mem.exec("CREATE TABLE t(id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))), v INT)")?;
    assert!(matches!(
        mem.exec("INSERT INTO t(v) VALUES (1)"),
        Err(Error::UnseededRandom)
    ));
    for writer in [true, false] {
        let mut db = Scoped::new(
            if writer {
                Database::open_writer("/rt.db", "")?
            } else {
                Database::open("/rt.db")?
            },
            Database::close,
        );
        if writer {
            db.exec("CREATE TABLE s(x INT)")?;
        }
        for sql in ["SELECT random()", "SELECT randomblob(8)"] {
            assert!(matches!(db.query(sql), Err(Error::UnseededRandom)));
        }
    }
    let fd = fs::open("/out", OpenHow::Truncate).map_err(|_| Error::Io)?;
    for sql in ["SELECT random()", "SELECT randomblob(16)"] {
        assert!(matches!(
            execute_script("/rt.db", sql, false, fd.raw),
            Err(Error::UnseededRandom)
        ));
        assert!(matches!(
            execute_script_in("/rt.db", sql, false, fd.raw, "/"),
            Err(Error::UnseededRandom)
        ));
    }
    close_quiet(fd);
    assert_eq!(size_of::<SqlState>(), 56);
    assert_eq!(size_of::<Error>(), 16);
    Ok(())
}

#[test]
fn set_random_seed_matches_chacha20_blocks_advances_nonce_and_reseeds_in_place() -> TestResult {
    let mut db = Scoped::new(Database::open_memory_rw()?, Database::close);
    let a = std::array::from_fn(|i| i as u8 + 1);
    let b = std::array::from_fn(|i| i as u8 + 0xa0);
    db.set_random_seed([0; 32])?;
    assert_eq!(
        int(&mut db, "SELECT random()")?,
        i64::from_le_bytes([0x76, 0xb8, 0xe0, 0xad, 0xa0, 0xf1, 0x3d, 0x90])
    );
    db.set_random_seed(a)?;
    let handle = db.session.pager.sql.rng;
    assert_ne!(handle, 0);
    let first = int(&mut db, "SELECT random()")?;
    assert_eq!(first, expected(&a, 0));
    for (nonce, n) in [(1, 1), (2, 64), (3, 200)] {
        let rows = db.query(&format!("SELECT randomblob({n})"))?;
        let OwnedVal::Blob(bytes) = &rows.rows[0].vals[0] else {
            panic!()
        };
        assert_eq!(bytes.len(), n);
        for (i, part) in bytes.chunks(64).enumerate() {
            let mut buf = [0; 64];
            block(&a, nonce, i as u32, &mut buf);
            assert_eq!(part, &buf[..part.len()]);
        }
    }
    db.set_random_seed(b)?;
    assert_eq!(db.session.pager.sql.rng, handle);
    let other = int(&mut db, "SELECT random()")?;
    assert_eq!(other, expected(&b, 0));
    assert_ne!(first, other);
    db.set_random_seed(a)?;
    assert_eq!(int(&mut db, "SELECT random()")?, first);
    db.exec("CREATE TABLE ids(id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))), v INT)")?;
    db.exec("INSERT INTO ids(v) VALUES (1), (2), (3)")?;
    assert_eq!(int(&mut db, "SELECT count(DISTINCT id) FROM ids")?, 3);
    Ok(())
}

#[test]
fn random_stream_picks_up_post_prepare_seed_and_never_rewinds_on_rollback_or_prepare() -> TestResult
{
    let mut db = Scoped::new(Database::open_memory_rw()?, Database::close);
    let seed = [0x5a; 32];
    let mut st = db.prepare("SELECT random()")?;
    db.set_random_seed(seed)?;
    assert_eq!(st.step(&mut db)?, StepResult::Row);
    let v0 = test_integer(&st, 0)?;
    checked_finish(st, &mut db)?;
    assert_eq!(v0, expected(&seed, 0));
    db.exec("BEGIN")?;
    let v1 = int(&mut db, "SELECT random()")?;
    db.exec("ROLLBACK")?;
    let v2 = int(&mut db, "SELECT random()")?;
    assert_ne!(v0, v1);
    assert_ne!(v1, v2);
    assert_eq!(v2, expected(&seed, 2));
    db.exec("CREATE TABLE r(x INT); INSERT INTO r VALUES (1), (2)")?;
    let mut st = db.prepare("SELECT x, random() FROM r ORDER BY x")?;
    for n in 3..=4 {
        assert_eq!(st.step(&mut db)?, StepResult::Row);
        assert_eq!(test_integer(&st, 1)?, expected(&seed, n));
        if n == 3 {
            checked_finish(db.prepare("SELECT 1")?, &mut db)?;
        }
    }
    checked_finish(st, &mut db)?;
    let mut db = Scoped::new(Database::open_memory_rw()?, Database::close);
    db.exec("CREATE TABLE t(x INT); INSERT INTO t VALUES (1); CREATE TABLE dst(v INT)")?;
    let mut scan = db.prepare("SELECT x, random() FROM t")?;
    let mut join = db.prepare("SELECT a.x, random() FROM t a JOIN t b ON a.x = b.x")?;
    let mut insert = db.prepare("INSERT INTO dst VALUES (random())")?;
    db.set_random_seed(seed)?;
    for st in [&mut scan, &mut join] {
        assert_eq!(st.step(&mut db)?, StepResult::Row);
        st.reset(&mut db)?;
    }
    assert_eq!(insert.step(&mut db)?, StepResult::Done);
    for st in [insert, join, scan] {
        checked_finish(st, &mut db)?;
    }
    assert_eq!(int(&mut db, "SELECT count(*) FROM dst")?, 1);
    Ok(())
}

#[test]
fn limit_and_offset_with_random_and_randomblob_work_when_seeded_and_fail_when_unseeded()
-> TestResult {
    let mut db = Scoped::new(Database::open_memory_rw()?, Database::close);
    db.exec("CREATE TABLE t(x INT); INSERT INTO t VALUES (1),(2),(3),(4),(5)")?;
    let seed = [0x42; 32];
    let sql = "SELECT x FROM t ORDER BY x LIMIT abs(random() % 5)";
    assert!(matches!(db.query(sql), Err(Error::UnseededRandom)));
    let mut st = db.prepare("SELECT 1 LIMIT (random() & 1)")?;
    assert!(matches!(st.step(&mut db), Err(Error::UnseededRandom)));
    // Reset reports the previous step error and makes the statement ready again.
    assert!(matches!(st.reset(&mut db), Err(Error::UnseededRandom)));
    db.set_random_seed(seed)?;
    assert_eq!(
        st.step(&mut db)? == StepResult::Row,
        expected(&seed, 0) & 1 != 0
    );
    checked_finish(st, &mut db)?;
    db.set_random_seed(seed)?;
    assert_eq!(
        db.query(sql)?.len(),
        (expected(&seed, 0) % 5).unsigned_abs()
    );
    assert_eq!(int(&mut db, "SELECT random()")?, expected(&seed, 1));
    assert_eq!(db.query("SELECT 1 LIMIT length(randomblob(1))")?.len(), 1);
    for bounds in [
        "2 OFFSET length(randomblob(1))",
        "length(randomblob(1)), length(randomblob(2))",
    ] {
        assert_eq!(
            run_int_rows(
                &mut db,
                &format!("SELECT x FROM t ORDER BY x LIMIT {bounds}")
            )?,
            [2, 3]
        );
    }
    assert_eq!(
        db.query_params(
            "SELECT x FROM t ORDER BY x LIMIT ? + (random() & 0)",
            &[OwnedVal::Int(2)]
        )?
        .len(),
        2
    );
    assert_eq!(
        int(
            &mut db,
            "SELECT (SELECT x FROM t ORDER BY x LIMIT length(randomblob(3)) OFFSET length(randomblob(1)))"
        )?,
        2
    );
    Ok(())
}
