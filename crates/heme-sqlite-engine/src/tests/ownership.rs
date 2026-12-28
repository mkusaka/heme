use super::*;

// Frozen public consumer tests, kept verbatim with the same-file helpers they
// (or another public file) use; 1 helper adapted where marked.
// A local commit must not silently edit a second owner of the leaf.
// A corrupt input must remain byte-identical with no RETURNING output.
pub fn refuse_shared_leaf(image: &Vec<u8>, sql: &str) -> Result<(), IoError> {
    fs::write("/db", image)?;
    assert!(
        (match 'try_1: {
            let _ = match write_test_script(sql) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(fs::stat("/out")?.len == 0 && fs::read("/db")? == *image);
    assert!(!fs::exists("/db-journal")? && !fs::exists("/db-wal")?);
    Ok(())
}

#[test]
fn local_ownership_an_overflow_chain_in_another_table_s_index_claims_every_page() -> TestResult {
    if target_os() as u8 == 2 {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        let body = mem_repeat_str(1000, b'x');
        let sql = Str::from(format!(
            "PRAGMA page_size=512; BEGIN; CREATE TABLE t(id INTEGER PRIMARY KEY,v TEXT); INSERT INTO t VALUES(1,'old'); CREATE TABLE b(k TEXT); CREATE INDEX by_k ON b(k); INSERT INTO b VALUES('{body}'); COMMIT"
        ));
        let _ = write_test_script(&sql)?;
        let mut image = fs::read("/db")?;
        let root = &(&image)[1536..2048];
        let h = page_layout(root, 0)?;
        assert!(h.kind == PAGE_LEAF_INDEX && h.count == 1);
        let c = index_cell(root, h, 0)?;
        assert!(c.total > c.local + 508);
        let edit = "UPDATE t SET v='new' WHERE id=1 RETURNING id";
        assert_eq!(&*write_test_script(edit)?, "1\n");
        put_be32(&mut image, 1536 + c.payload_off + c.local, 2);
        refuse_shared_leaf(&image, edit)?;
        Ok(())
    }
}

#[test]
fn local_ownership_a_secondary_child_cannot_also_be_a_primary_leaf() -> TestResult {
    if target_os() as u8 == 2 {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&Str::from(format!(
            "{}; PRAGMA journal_mode=DELETE",
            edit_seed(144)
        )))?;
        let mut image = fs::read("/db")?;
        assert!(image[512] == PAGE_INTERIOR_TABLE && image[1024] == PAGE_INTERIOR_INDEX);
        let last = be32(&image, 512 + 8)?;
        assert_eq!(image[((last as u64 - 1) * 512) as usize], PAGE_LEAF_TABLE);
        put_be32(&mut image, 1024 + 8, last);
        refuse_shared_leaf(&image, "UPDATE t SET v='edit' WHERE id=144 RETURNING id")?;
        Ok(())
    }
}

// Adapted helper (test bodies stay verbatim): the frozen version called
// catalog_row, link_freelist, bump_header and zero_image, writer internals
// that were later removed. The same image is built here with island pack_tree and
// the bk_t32 header writes those helpers performed.
pub fn ownership_wal() -> Result<Vec<u8>, Error> {
    let mut image = bk_header_image(512, 4);
    image[18] = 2;
    image[19] = 2;
    let catalog: Vec<WriteRow> = vec![
        WriteRow {
            id: 1,
            vals: vec![
                OwnedVal::Text(own_bytes(b"table")),
                OwnedVal::Text(own_bytes(b"t")),
                OwnedVal::Text(own_bytes(b"t")),
                OwnedVal::Int(2),
                OwnedVal::Text(own_bytes(b"CREATE TABLE t(id INTEGER PRIMARY KEY,v TEXT)")),
            ],
        },
        WriteRow {
            id: 2,
            vals: vec![
                OwnedVal::Text(own_bytes(b"table")),
                OwnedVal::Text(own_bytes(b"b")),
                OwnedVal::Text(own_bytes(b"b")),
                OwnedVal::Int(3),
                OwnedVal::Text(own_bytes(b"CREATE TABLE b(x)")),
            ],
        },
    ];
    pack_tree(
        &mut image,
        512,
        1,
        PayloadKind::Table,
        &catalog,
        &Vec::new(),
        &Vec::new(),
    )?;
    let rows: Vec<WriteRow> = vec![WriteRow {
        id: 1,
        vals: vec![OwnedVal::Null, OwnedVal::Text(own_bytes(b"old"))],
    }];
    pack_tree(
        &mut image,
        512,
        2,
        PayloadKind::Table,
        &rows,
        &Vec::new(),
        &Vec::new(),
    )?;
    let other: Vec<WriteRow> = vec![WriteRow {
        id: 1,
        vals: vec![OwnedVal::Blob(vec![0; 1000])],
    }];
    pack_tree(
        &mut image,
        512,
        3,
        PayloadKind::Table,
        &other,
        &Vec::new(),
        &Vec::new(),
    )?;
    // link_freelist(image, 512, [4]): one trunk page with no leaves.
    bk_t32(&mut image, 32, 4);
    bk_t32(&mut image, 36, 1);
    bk_t32(&mut image, 3 * 512, 0);
    bk_t32(&mut image, 3 * 512 + 4, 0);
    // bump_header(image, 512): change counter, page count, version-valid-for, writer version.
    let counter = be32(&image, 24)?.wrapping_add(1);
    bk_t32(&mut image, 24, counter);
    {
        let v = (image.len() as u64 / 512) as u32;
        bk_t32(&mut image, 28, v)
    };
    bk_t32(&mut image, 92, counter);
    bk_t32(&mut image, 96, 3_055_000);
    Ok(image)
}

pub fn borrow_target(image: &mut Vec<u8>) -> Result<(), Error> {
    let page = &image[1024..1536];
    let c = table_leaf_cell(page, page_cell_off(page, 0, 0)?, 512)?;
    assert!(c.total > c.local + 508);
    put_be32(image, 1024 + c.payload_off + c.local, 2);
    Ok(())
}

#[test]
fn local_ownership_wal_validates_resident_and_staged_writers_before_publishing_pages() -> TestResult
{
    if target_os() as u8 == 2 {
        return Ok(());
    }
    for &edit in ["INSERT INTO t VALUES(2,'new') RETURNING id", "BEGIN; UPDATE t SET v='new' WHERE id=1 RETURNING id; UPDATE t SET v='end' WHERE id=1; COMMIT", "BEGIN; SAVEPOINT s; UPDATE t SET v='new' WHERE id=1 RETURNING id; RELEASE s; COMMIT"].iter() {
{
let _fs = MemRoot::new();

let mut image = ownership_wal()?;
borrow_target(&mut image)?;
refuse_shared_leaf(&image, edit)?;
}
}
    Ok(())
}

#[test]
fn local_ownership_inherited_wal_uses_current_page_edges_and_refuses_a_second_owner() -> TestResult
{
    if target_os() as u8 == 2 {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        let mut image = ownership_wal()?;
        fs::write("/db", &image)?;
        assert_eq!(
            &*write_test_script("UPDATE t SET v='one' WHERE id=1 RETURNING v")?,
            "one\n"
        );
        let wal = fs::read("/db-wal")?;
        assert_eq!(
            wal.len() as u64,
            WAL_HEADER_LEN + 512 + WAL_FRAME_HEADER_LEN
        );
        borrow_target(&mut image)?;
        fs::write("/db", &image)?;
        let edit = "UPDATE t SET v='two' WHERE id=1 RETURNING v";
        assert!(
            (match 'try_2: {
                let _ = match write_test_script(edit) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        assert!(fs::stat("/out")?.len == 0 && fs::read("/db")? == image);
        assert!(fs::read("/db-wal")? == wal);
        Ok(())
    }
}

#[test]
fn local_ownership_trailing_leaf_index_cell_overflow_cannot_alias_the_target_leaf() -> TestResult {
    if target_os() as u8 == 2 {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        let body = mem_repeat_str(1000, b'y');
        let sql = Str::from(format!(
            "PRAGMA page_size=512; BEGIN; CREATE TABLE t(id INTEGER PRIMARY KEY,v TEXT); INSERT INTO t VALUES(1,'old'); CREATE TABLE b(k TEXT); CREATE INDEX by_k ON b(k); INSERT INTO b VALUES('a'); INSERT INTO b VALUES('b'); INSERT INTO b VALUES('{body}'); COMMIT"
        ));
        let _ = write_test_script(&sql)?;
        let mut image = fs::read("/db")?;
        let root = &(&image)[1536..2048];
        let h = page_layout(root, 0)?;
        assert!(h.kind == PAGE_LEAF_INDEX && h.count == 3);
        let c = index_cell(root, h, 2)?;
        assert!(c.total > c.local + 508);
        let edit = "UPDATE t SET v='new' WHERE id=1 RETURNING id";
        assert_eq!(&*write_test_script(edit)?, "1\n");
        put_be32(&mut image, 1536 + c.payload_off + c.local, 2);
        refuse_shared_leaf(&image, edit)?;
        Ok(())
    }
}
