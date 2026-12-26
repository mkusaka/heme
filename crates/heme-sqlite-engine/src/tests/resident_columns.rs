use super::*;

#[test]
fn resident_aggregates_read_pending_rows_defer_arguments_and_skip_unused_payload() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, b INTEGER, pad BLOB, amount, label TEXT); INSERT INTO t VALUES(1,4,x'0001',8,'one'),(2,8,x'ff',5,'two'),(3,NULL,NULL,1,'three'),(4,4,NULL,NULL,'four')",
        )?;
        assert_eq!(
            &*write_test_script(
                "BEGIN; UPDATE t SET amount='9' WHERE id=1; DELETE FROM t WHERE id=2; SELECT count(*),sum(amount),sum(rowid),group_concat(label,'|') FROM t WHERE b BETWEEN 3 AND 6; SELECT count(*),coalesce(sum(amount),0) FROM t WHERE b>6; ROLLBACK"
            )?,
            "2\t9\t5\tone|four\n0\t0\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT count(*),sum(id) FROM t; SELECT sum(amount) FILTER(WHERE b=4),hex(max(pad)) FROM t"
            )?,
            "4\t10\n8\tFF\n"
        );
        Ok(())
    }
}

#[test]
fn resident_aggregates_remap_primary_key_slots_and_retain_grouped_text_samples() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE w(label TEXT, pad BLOB, n INTEGER, k TEXT COLLATE NOCASE PRIMARY KEY) WITHOUT ROWID; INSERT INTO w VALUES('x',x'ff',2,'A'),('x',NULL,4,'b'),('y',NULL,6,'c')",
        )?;
        assert_eq!(
            &*write_test_script(
                "BEGIN; SELECT label,max(k),sum(n) FROM w WHERE k>='B' GROUP BY label ORDER BY label; SELECT count(*) FROM w WHERE n>1 AND label='x'; ROLLBACK"
            )?,
            "x\tb\t4\ny\tc\t6\n2\n"
        );
        Ok(())
    }
}
