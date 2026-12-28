use super::*;

pub fn admission_counts(p: &Pager) -> Result<(u64, u64, u64, u64), Error> {
    let Proof::Closed(lease, snap) = p.proof else {
        return Err(Error::Corrupt);
    };
    if lease != p.lease.id || snap != p.snap.id || !matches!(p.phase, Phase::Snapshot) {
        return Err(Error::Corrupt);
    }
    let (claims, blocks) = proof_totals(p);
    let mut leaves = 0u64;
    for i in 0..p.pool.frames.len() as u64 {
        if let Some(f) = p.pool.frames[i as usize] {
            let page = page_view(p, ticket_for(FrameId::of(i), f))?;
            let kind = page[page_header_off(f.tag.page.raw) as usize];
            if kind == PAGE_LEAF_TABLE || kind == PAGE_LEAF_INDEX {
                leaves += 1;
            }
        }
    }
    let windows =
        (p.pool.frames.len() as u64 * p.pool.geometry.size + WINDOW_BYTES - 1) / WINDOW_BYTES;
    Ok((windows, leaves, blocks, claims))
}

// Stock SQLite 3.55.0, S=512, two index-format roots:
// CREATE TABLE c(pk INTEGER PRIMARY KEY,k INT) WITHOUT ROWID;
// CREATE INDEX ck ON c(k);
// Only the nonzero ranges of the 3-page fixtures are embedded. Both
// inputs pass stock integrity_check. The real case started at 1.5; its
// two binary64 fields were changed to 1.0 without changing serial code 7.
#[derive(Clone, Copy, Debug)]
pub enum ClusterCase {
    Integers,
    SerialSeven,
}

pub fn cluster_seed(kind: ClusterCase) -> Vec<u8> {
    let mut b = vec![0; 1536];
    copy_bytes(&mut b, 0, b"SQLite format 3\x00\x02\x00\x01\x01\x00@  \x00\x00\x00\x03\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x04\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x03\x00.\x9d\x98\x0d\x00\x00\x00\x02\x01\x8d\x00\x01\xb5\x01\x8d", 0, 112);
    copy_bytes(&mut b, 397, b"&\x02\x06\x17\x11\x0f\x01;indexckc\x03CREATE INDEX ck ON c(k)I\x01\x07\x17\x0f\x0f\x01\x81\x01tablecc\x02CREATE TABLE c(pk INTEGER PRIMARY KEY,k INT) WITHOUT ROWID", 0, 115);
    match kind {
        ClusterCase::Integers => {
            // (1,10), (2,NULL), (3,16394). Both integers collide in bucket 10.
            copy_bytes(
                &mut b,
                512,
                b"\x0a\x00\x00\x00\x03\x01\xef\x00\x01\xfb\x01\xf6\x01\xef",
                0,
                14,
            );
            copy_bytes(
                &mut b,
                1007,
                b"\x06\x03\x01\x02\x03@\x0a\x04\x03\x01\x00\x02\x04\x03\x09\x01\x0a",
                0,
                17,
            );
            copy_bytes(
                &mut b,
                1024,
                b"\x0a\x00\x00\x00\x03\x01\xef\x00\x01\xf6\x01\xfb\x01\xef",
                0,
                14,
            );
            copy_bytes(
                &mut b,
                1519,
                b"\x06\x03\x02\x01@\x0a\x03\x04\x03\x00\x01\x02\x04\x03\x01\x09\x0a",
                0,
                17,
            );
        }
        ClusterCase::SerialSeven => {
            // (1,10), (2,1.0 REAL), (3,20).
            copy_bytes(
                &mut b,
                512,
                b"\x0a\x00\x00\x00\x03\x01\xe8\x00\x01\xfb\x01\xee\x01\xe8",
                0,
                14,
            );
            copy_bytes(&mut b, 1000, b"\x05\x03\x01\x01\x03\x14\x0c\x03\x01\x07\x02?\xf0\x00\x00\x00\x00\x00\x00\x04\x03\x09\x01\x0a", 0, 24);
            copy_bytes(
                &mut b,
                1024,
                b"\x0a\x00\x00\x00\x03\x01\xe8\x00\x01\xee\x01\xfb\x01\xe8",
                0,
                14,
            );
            copy_bytes(&mut b, 1512, b"\x05\x03\x01\x01\x14\x03\x0c\x03\x07\x01?\xf0\x00\x00\x00\x00\x00\x00\x02\x04\x03\x01\x09\x0a", 0, 24);
        }
    }
    b
}

#[test]
fn admit_traverses_the_schema_table_and_secondary_overflow_tails_without_warming_the_leaves()
-> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/basic", &test_bytes(&FIXTURE_BASIC))?;
        let p = test_pager("/basic", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut evidence = empty_evidence();
        let cat = admit_writer(p, &mut evidence)?;
        assert!(cat.epoch == p.schema_epoch && cat.schema.tables.len() == 3);
        assert!(cat.trees.len() == 5 && cat.tables.len() == 3);
        assert!(matches!(cat.trees[0].kind, TreeKind::Schema) && cat.trees[0].root == pg(1));
        let (slabs, leaves, blocks, claims) = admission_counts(p)?;
        assert!(slabs <= 1 && leaves == 0 && blocks == 1 && claims == 13);
        assert!(p.requests >= 13 && p.bytes_read >= 13 * 512);
        assert!(matches!(p.io.proof_run, None) && matches!(p.work.meta_file, None));
        assert!(p.work.bits.chunks.is_empty() && p.work.bits.blocks.is_empty());
        let disk = fs::read("/basic")?;
        assert!(&disk == &FIXTURE_BASIC);
        Ok(())
    }
}

#[test]
fn admit_rejects_a_repeated_incoming_overflow_edge_and_a_nonzero_last_link_even_off_the_target_tree()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // Page 8 belongs to the index, page 4 to the primary. Redirecting
        // 8 -> 4 splices in a same-length tail, so length checks alone pass.
        for &n in [8u64, 11].iter() {
            let mut bytes = test_bytes(&FIXTURE_BASIC);
            bytes[((n - 1) * 512 + 3) as usize] = 4;
            fs::write("/bad", &bytes)?;
            let p = test_pager("/bad", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let mut facts = empty_evidence();
            assert!(
                (match 'try_1: {
                    let _ = match admit_writer(p, &mut facts) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
            assert!(!matches!(p.proof, Proof::Closed(..)));
            let disk = fs::read("/bad")?;
            assert!(&disk == &bytes);
        }
        Ok(())
    }
}

#[test]
fn admit_treats_freelist_entries_as_ownership_edges_and_refuses_an_unclaimed_or_repeated_page()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut b = numbered_pages(3)?;
        store_u32_le(&mut b, 32, 0x02000000);
        store_u32_le(&mut b, 36, 0x02000000);
        store_u32_le(&mut b, 512, 0);
        store_u32_le(&mut b, 516, 0x01000000);
        store_u32_le(&mut b, 520, 0x03000000);
        fs::write("/free", &test_bytes(&b))?;
        let mut p = test_pager("/free", 4)?;
        let mut facts = empty_evidence();
        let _ = admit_writer(&mut p, &mut facts)?;
        let counts = admission_counts(&p)?;
        assert_eq!(counts.3, 3);
        Pager::close(p);
        for &leaf in [2u32, 0].iter() {
            store_u32_le(&mut b, 520, leaf.swap_bytes());
            if leaf == 0 {
                store_u32_le(&mut b, 36, 0x01000000);
                store_u32_le(&mut b, 516, 0);
            }
            fs::write("/free", &test_bytes(&b))?;
            let q = test_pager("/free", 4)?;
            let mut q_scope = Scoped::new(q, Pager::close);
            let q = &mut *q_scope;
            let mut fresh = empty_evidence();
            assert!(
                (match 'try_2: {
                    let _ = match admit_writer(q, &mut fresh) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
            assert!(!matches!(q.proof, Proof::Closed(..)));
        }
        Ok(())
    }
}

#[test]
fn admit_compiles_clustered_and_secondary_slots_counts_integer_collisions_and_disqualifies_integral_real()
-> TestResult {
    {
        let _fs = MemRoot::new();

        for &kind in [ClusterCase::Integers, ClusterCase::SerialSeven].iter() {
            fs::write("/cluster", &cluster_seed(kind))?;
            let p = test_pager("/cluster", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let mut facts = empty_evidence();
            let cat = admit_writer(p, &mut facts)?;
            assert!(cat.tables.len() == 1 && cat.trees.len() == 3);
            assert!(cat.schema.tables[0].without_rowid && cat.tables[0].secondaries.len() == 1);
            let main = cat.tables[0].primary.raw;
            let second = cat.tables[0].secondaries[0].raw;
            assert!(
                matches!(cat.trees[main as usize].kind, TreeKind::Clustered(_))
                    && cat.trees[main as usize].root == pg(2)
            );
            assert!(
                matches!(cat.trees[second as usize].kind, TreeKind::Secondary(_))
                    && cat.trees[second as usize].root == pg(3)
            );
            assert_eq!(cat.trees[second as usize].slots.len() as u64, 2);
            assert!(cat.trees[second as usize].slots[1] == (Field::Column(ColumnId { raw: 0 })));
            let owner = TableId { raw: 0 };
            let k = ColumnId { raw: 1 };
            if matches!(kind, ClusterCase::Integers) {
                assert!(class_bound(&facts, owner, k, 10) == Some(2));
                assert!(class_bound(&facts, owner, k, 99) == Some(0));
            } else {
                assert!(matches!(class_bound(&facts, owner, k, 1), None));
                assert!(matches!(class_bound(&facts, owner, k, 10), None));
            }
        }
        Ok(())
    }
}

// Nine-page stock-checked tree (512 B). Rowids 1,2 | 4. Both the table
// and the index store the 600-byte q key, each with its own overflow page.
// The index order is leaf 'a', promoted 'qq...', leaf 'z'.
pub fn branch_seed(fence: u8) -> Result<Vec<u8>, Error> {
    let mut b = numbered_pages(9)?;
    for i in 1u64..9 {
        store_u32_le(&mut b, i * 512, 0);
    }
    copy_bytes(
        &mut b,
        100,
        b"\x0d\x00\x00\x00\x02\x01\x9b\x00\x01\xc3\x01\x9b",
        0,
        12,
    );
    copy_bytes(&mut b, 411, b"&\x02\x06\x17\x11\x0f\x01;indexixt\x03CREATE INDEX ix on t(k);\x01\x06\x17\x0f\x0f\x01gtablett\x02CREATE TABLE t(id INTEGER PRIMARY KEY,k TEXT)", 0, 101);
    copy_bytes(
        &mut b,
        512,
        b"\x05\x00\x00\x00\x01\x01\xfb\x00\x00\x00\x00\x05\x01\xfb",
        0,
        14,
    );
    b[1022] = 4;
    b[1023] = fence;
    copy_bytes(
        &mut b,
        1024,
        b"\x02\x00\x00\x00\x01\x01\x95\x00\x00\x00\x00\x07\x01\x95",
        0,
        14,
    );
    copy_bytes(
        &mut b,
        1429,
        b"\x00\x00\x00\x06\x84\x5d\x04\x89\x3d\x01",
        0,
        10,
    );
    for i in 1439u64..1532 {
        b[i as usize] = b'q';
    }
    b[1535] = 8;
    copy_bytes(
        &mut b,
        1536,
        b"\x0d\x00\x00\x00\x02\x01\x93\x00\x01\xfa\x01\x93",
        0,
        12,
    );
    copy_bytes(&mut b, 1939, b"\x84\x5c\x02\x04\x00\x89\x3d", 0, 7);
    for i in 1946u64..2038 {
        b[i as usize] = b'q';
    }
    b[2041] = 9;
    copy_bytes(&mut b, 2042, b"\x04\x01\x03\x00\x0fa", 0, 6);
    copy_bytes(
        &mut b,
        2048,
        b"\x0d\x00\x00\x00\x01\x01\xfa\x00\x01\xfa",
        0,
        10,
    );
    copy_bytes(&mut b, 2554, b"\x04\x04\x03\x00\x0fz", 0, 6);
    copy_bytes(
        &mut b,
        2560,
        b"\x0a\x00\x00\x00\x01\x01\xfb\x00\x01\xfb",
        0,
        10,
    );
    copy_bytes(&mut b, 3067, b"\x04\x03\x0f\x09a", 0, 5);
    copy_bytes(
        &mut b,
        3072,
        b"\x0a\x00\x00\x00\x01\x01\xfa\x00\x01\xfa",
        0,
        10,
    );
    copy_bytes(&mut b, 3578, b"\x05\x03\x0f\x01z\x04", 0, 6);
    for i in 3588u64..4095 {
        b[i as usize] = b'q';
    }
    b[4095] = 2;
    for i in 4100u64..4608 {
        b[i as usize] = b'q';
    }
    Ok(b)
}

pub fn branch_admission(data: &Vec<u8>) -> Result<(), Error> {
    fs::write("/branches", data).map_err(|_| Error::Io)?;
    let p = test_pager("/branches", 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let mut facts = empty_evidence();
    let cat = admit_writer(p, &mut facts)?;
    let (slabs, leaves, blocks, count) = admission_counts(p)?;
    assert!(cat.trees.len() == 3 && count == 9 && blocks == 1 && slabs <= 1 && leaves == 0);
    Ok(())
}

#[test]
fn admit_branch_ordering_visits_the_promoted_overflow_record_between_its_children() -> TestResult {
    {
        let _fs = MemRoot::new();

        branch_admission(&branch_seed(2)?)?;
        for &at in [3071u64, 3582, 3587, 4099, 1535].iter() {
            let mut b = branch_seed(2)?;
            // A left or right key across the divider, two nonzero tails, shared overflow.
            b[at as usize] = if at == 3071 {
                b'r'
            } else if at == 3582 {
                b'p'
            } else {
                9
            };
            assert!(
                (match 'try_3: {
                    match branch_admission(&b) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
        }
        Ok(())
    }
}

#[test]
fn admit_branch_ordering_accepts_an_inclusive_loose_table_fence_but_never_a_crossed_fence()
-> TestResult {
    {
        let _fs = MemRoot::new();

        branch_admission(&branch_seed(3)?)?;
        for &bad in [1u8, 4].iter() {
            let b = branch_seed(bad)?;
            assert!(
                (match 'try_4: {
                    match branch_admission(&b) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
        }
        Ok(())
    }
}

/// WITHOUT ROWID clustered tree with (1,NULL), promoted (2,10), (3,16394).
/// There must be two hits in low-bit bucket 10, not just the leaf's one.
pub fn clustered_branches() -> Vec<u8> {
    let mut b = vec![0; (5 * 512) as usize];
    let seed = cluster_seed(ClusterCase::Integers);
    copy_bytes(&mut b, 0, &seed, 0, 512);
    b[31] = 5;
    copy_bytes(
        &mut b,
        512,
        b"\x02\x00\x00\x00\x01\x01\xf6\x00\x00\x00\x00\x05\x01\xf6",
        0,
        14,
    );
    copy_bytes(
        &mut b,
        1014,
        b"\x00\x00\x00\x04\x05\x03\x01\x01\x02\x0a",
        0,
        10,
    );
    copy_bytes(
        &mut b,
        1024,
        b"\x0a\x00\x00\x00\x03\x01\xef\x00\x01\xfc\x01\xf6\x01\xef",
        0,
        14,
    );
    copy_bytes(
        &mut b,
        1519,
        b"\x06\x03\x02\x01\x40\x0a\x03\x05\x03\x01\x01\x0a\x02\x03\x03\x00\x09",
        0,
        17,
    );
    copy_bytes(
        &mut b,
        1536,
        b"\x0a\x00\x00\x00\x01\x01\xfc\x00\x01\xfc",
        0,
        10,
    );
    copy_bytes(&mut b, 2044, b"\x03\x03\x09\x00", 0, 4);
    copy_bytes(
        &mut b,
        2048,
        b"\x0a\x00\x00\x00\x01\x01\xf9\x00\x01\xf9",
        0,
        10,
    );
    copy_bytes(&mut b, 2553, b"\x06\x03\x01\x02\x03\x40\x0a", 0, 7);
    b
}

#[test]
fn admit_counts_promoted_clustered_keys_once_retains_committed_counts_and_rejects_a_null_primary_key()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut data = clustered_branches();
        fs::write("/clustered", &data)?;
        let p = test_pager("/clustered", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut facts = empty_evidence();
        let cat = admit_writer(p, &mut facts)?;
        let t = TableId { raw: 0 };
        let key = ColumnId { raw: 0 };
        let k = ColumnId { raw: 1 };
        assert!(cat.trees[1].kind == TreeKind::Clustered(t));
        assert!(
            matches!(facts.current, ClassWork::Same)
                && facts.committed.len() == 2
                && matches!(facts.coverage[0], Coverage::Unknown)
        );
        assert!(
            class_bound(&facts, t, key, 2) == Some(1) && class_bound(&facts, t, k, 10) == Some(2)
        );
        facts.current = ClassWork::Unavailable;
        assert!(matches!(class_bound(&facts, t, k, 10), None));
        for &off in [2046u64, 1535].iter() {
            data[off as usize] = 0;
            fs::write("/missing-key", &data)?;
            let q = test_pager("/missing-key", 4)?;
            let mut q_scope = Scoped::new(q, Pager::close);
            let q = &mut *q_scope;
            for _ in 0u64..2 {
                assert!(
                    (match 'try_5: {
                        let _ = match admit_writer(q, &mut facts) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Corrupt),
                    })
                );
                assert!(
                    facts.committed.is_empty()
                        && matches!(q.proof, Proof::Needed)
                        && matches!(q.io.proof_run, None)
                );
                assert!(q.work.bits.chunks.is_empty() && q.work.bits.blocks.is_empty());
            }
            data[off as usize] = 9;
        }
        Ok(())
    }
}

/// SQLite 3.55: two rows precede ADD COLUMN k INTEGER DEFAULT 7.
pub fn default_rows() -> Result<Vec<u8>, Error> {
    let mut b = numbered_pages(3)?;
    copy_bytes(
        &mut b,
        100,
        b"\x0d\x00\x00\x00\x02\x01\x82\x00\x01\xaa\x01\x82",
        0,
        12,
    );
    copy_bytes(&mut b, 386, b"&\x02\x06\x17\x11\x0f\x01;indexixt\x03CREATE INDEX ix on t(k)T\x01\x07\x17\x0f\x0f\x01\x81\x17tablett\x02CREATE TABLE t(id INTEGER PRIMARY KEY, big TEXT, k INTEGER DEFAULT 7)", 0, 126);
    copy_bytes(
        &mut b,
        512,
        b"\x0d\x00\x00\x00\x04\x01\xe4\x00\x01\xfa\x01\xf4\x01\xed\x01\xe4",
        0,
        16,
    );
    copy_bytes(&mut b, 996, b"\x07\x04\x04\x00\x0f\x02d@\x07\x05\x03\x04\x00\x0f\x00c\x04\x02\x03\x00\x0fb\x04\x01\x03\x00\x0fa", 0, 28);
    copy_bytes(
        &mut b,
        1024,
        b"\x0a\x00\x00\x00\x04\x01\xe9\x00\x01\xfb\x01\xf6\x01\xf0\x01\xe9",
        0,
        16,
    );
    copy_bytes(&mut b, 1513, b"\x06\x03\x02\x01@\x07\x04\x05\x03\x01\x01\x07\x02\x04\x03\x01\x09\x07\x04\x03\x00\x01\x03", 0, 23);
    Ok(b)
}

/// SQLite 3.55: a late rowid index and two different WITHOUT ROWID locators.
pub fn collated_keys() -> Result<Vec<u8>, Error> {
    let mut b = numbered_pages(6)?;
    copy_bytes(
        &mut b,
        100,
        b"\x0d\x01\xbb\x00\x05\x00\xbe\x00\x01\xc3\x01\x1f\x01\x98\x00\xe6\x00\xbe",
        0,
        18,
    );
    copy_bytes(&mut b, 190, b"&\x05\x06\x17\x11\x0f\x01;indexaia\x06CREATE INDEX ai on a(k)7\x04\x06\x17\x11\x0f\x01]indexcic\x05CREATE INDEX ci on c(t COLLATE BINARY,x)w\x02\x07\x17\x0f\x0f\x01\x81]tablecc\x03CREATE TABLE c(pk INTEGER, t TEXT, x INT, primary key(t COLLATE NOCASE DESC,pk),unique(x)) WITHOUT ROWID!\x03\x06\x175\x0f\x01\x00indexsqlite_autoindex_c_2c\x04\x00\x00\x00\x08\x00\x00\x00\x00;\x01\x06\x17\x0f\x0f\x01gtableaa\x02CREATE TABLE a(id INTEGER PRIMARY KEY, k INT)", 0, 322);
    copy_bytes(
        &mut b,
        512,
        b"\x0d\x00\x00\x00\x02\x01\xf6\x00\x01\xfb\x01\xf6",
        0,
        12,
    );
    copy_bytes(
        &mut b,
        1014,
        b"\x03\x08\x03\x00\x09\x03\x07\x03\x00\x08",
        0,
        10,
    );
    copy_bytes(
        &mut b,
        1024,
        b"\x0a\x00\x00\x00\x03\x01\xea\x00\x01\xf2\x01\xf9\x01\xea",
        0,
        14,
    );
    copy_bytes(
        &mut b,
        1514,
        b"\x07\x04\x0f\x01\x01a\x04\x0b\x06\x04\x0f\x01\x00B\x03\x06\x04\x0f\x01\x00a\x02",
        0,
        22,
    );
    copy_bytes(
        &mut b,
        1536,
        b"\x0a\x00\x00\x00\x03\x01\xea\x00\x01\xf9\x01\xf2\x01\xea",
        0,
        14,
    );
    copy_bytes(
        &mut b,
        2026,
        b"\x07\x04\x01\x0f\x01\x0ba\x04\x06\x04\x00\x0f\x01B\x03\x06\x04\x00\x0f\x01a\x02",
        0,
        22,
    );
    copy_bytes(
        &mut b,
        2048,
        b"\x0a\x00\x00\x00\x03\x01\xe4\x00\x01\xee\x01\xf7\x01\xe4",
        0,
        14,
    );
    copy_bytes(&mut b, 2532, b"\x09\x05\x0f\x01\x0f\x01a\x0ba\x04\x08\x05\x0f\x00\x0f\x01BB\x03\x08\x05\x0f\x00\x0f\x01aa\x02", 0, 28);
    copy_bytes(
        &mut b,
        2560,
        b"\x0a\x00\x00\x00\x02\x01\xf6\x00\x01\xfb\x01\xf6",
        0,
        12,
    );
    copy_bytes(
        &mut b,
        3062,
        b"\x04\x03\x09\x01\x08\x04\x03\x08\x01\x07",
        0,
        10,
    );
    Ok(b)
}

#[test]
fn admit_short_records_resolve_default_7_but_do_not_count_an_explicit_null_or_the_rowid_placeholder()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut data = default_rows()?;
        fs::write("/short", &data)?;
        let p = test_pager("/short", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut facts = empty_evidence();
        let _ = admit_writer(p, &mut facts)?;
        let t = TableId { raw: 0 };
        let k = ColumnId { raw: 2 };
        assert!(class_bound(&facts, t, k, 7) == Some(3));
        assert!(class_bound(&facts, t, k, 3) == Some(0));
        assert!(matches!(
            class_bound(&facts, t, ColumnId { raw: 0 }, 1),
            None
        ));
        // Two equal-length short records. Only the trailing serial changes
        // in the second: a cached header must not hide its impossible width.
        data[1016] = 6;
        fs::write("/bad-width", &data)?;
        let q = test_pager("/bad-width", 4)?;
        let mut q_scope = Scoped::new(q, Pager::close);
        let q = &mut *q_scope;
        assert!(
            (match 'try_6: {
                let _ = match admit_writer(q, &mut facts) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        Ok(())
    }
}

#[test]
fn admit_matches_read_projection_for_interleaved_indexes_and_distinct_collations_on_a_descending_pk()
-> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/ordered", &collated_keys()?)?;
        let p = test_pager("/ordered", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut facts = empty_evidence();
        let w = admit_writer(p, &mut facts)?;
        let r = read_catalog(p, VisibilityAt::Committed)?;
        assert!(w.trees.len() == 6 && r.trees.len() == w.trees.len());
        for i in 0..w.trees.len() as u64 {
            let a = &w.trees[i as usize];
            let b = &r.trees[i as usize];
            assert!(a.id == b.id && a.kind == b.kind && a.root == b.root);
            assert!(
                a.slots.len() == b.slots.len()
                    && a.order.len() == b.order.len()
                    && a.unique == b.unique
            );
            for j in 0..a.order.len() as u64 {
                assert!(
                    a.slots[j as usize] == b.slots[j as usize]
                        && a.order[j as usize].field == b.order[j as usize].field
                );
                assert!(
                    a.order[j as usize].direction == b.order[j as usize].direction
                        && a.order[j as usize].coll == b.order[j as usize].coll
                );
            }
            if let TreeKind::Secondary(id) = a.kind {
                let x = &w.schema.indexes[id.raw as usize];
                let y = &r.schema.indexes[id.raw as usize];
                assert!(a.root.raw == x.root && x.root == y.root && x.unique == y.unique);
                assert!(
                    x.layout.arity == y.layout.arity && x.layout.keys.len() == y.layout.keys.len()
                );
            }
        }
        let implicit = &w.trees[w.tables[1].secondaries[0].raw as usize];
        let explicit = &w.trees[w.tables[1].secondaries[1].raw as usize];
        assert!(implicit.unique == UniquePrefix::Terms(1) && implicit.order.len() == 3);
        assert!(
            matches!(implicit.order[1].coll, Collation::NoCase)
                && matches!(implicit.order[1].direction, Direction::Asc)
        );
        assert!(explicit.order.len() == 4 && explicit.slots[0] == explicit.slots[2]);
        assert!(
            matches!(explicit.order[0].coll, Collation::Binary)
                && matches!(explicit.order[2].coll, Collation::NoCase)
        );
        assert!(matches!(explicit.order[2].direction, Direction::Desc));
        Ok(())
    }
}

#[test]
fn admit_captures_a_split_integer_and_a_split_serial_header_without_retaining_the_blob()
-> TestResult {
    {
        let _fs = MemRoot::new();

        for which in 0u64..2 {
            let mut b = numbered_pages(3)?;
            let n = if which == 0 { 2u32 } else { 40 };
            let x = if which == 0 {
                0x1122334455667788i64
            } else {
                49
            };
            if which == 0 {
                // The first four bytes of k are local; the last four
                // start at offset 4 of the overflow page.
                copy_bytes(
                    &mut b,
                    100,
                    b"\x0d\x00\x00\x00\x01\x01\xb1\x00\x01\xb1",
                    0,
                    10,
                );
                copy_bytes(&mut b, 433, b"M\x01\x07\x17\x0f\x0f\x01\x81\x09tablexx\x02CREATE TABLE x(id INTEGER PRIMARY KEY,b BLOB,k INTEGER,z BLOB)\x0d\x00\x00\x00\x01\x01\xcf\x00\x01\xcf", 0, 89);
                copy_bytes(&mut b, 975, b"\x84&\x01\x06\x00L\x06\x87|", 0, 9);
                copy_bytes(
                    &mut b,
                    1016,
                    b"\x11\x223D\x00\x00\x00\x03\x00\x00\x00\x00Ufw\x88",
                    0,
                    16,
                );
            } else {
                // The last serial is itself on overflow. Its INTEGER
                // follows all 502 bytes of the unprojected first value.
                copy_bytes(&mut b, 100, b"\x0d\x00\x00\x00\x01\x01C\x00\x01C", 0, 10);
                copy_bytes(&mut b, 323, b"\x81:\x01\x07\x17\x0f\x0f\x01\x82ctablett\x02CREATE TABLE t(v0,v1,v2,v3,v4,v5,v6,v7,v8,v9,v10,v11,v12,v13,v14,v15,v16,v17,v18,v19,v20,v21,v22,v23,v24,v25,v26,v27,v28,v29,v30,v31,v32,v33,v34,v35,v36,v37,v38,v39,k INT)\x0d\x00\x00\x00\x01\x01\xd2\x00\x01\xd2", 0, 199);
                copy_bytes(&mut b, 978, b"\x84\x22\x01+\x87x", 0, 6);
                copy_bytes(&mut b, 1023, b"\x03\x00\x00\x00\x00\x00\x00\x00\x01", 0, 9);
                copy_bytes(&mut b, 1534, b"1", 0, 1);
            }
            fs::write("/pieces", &b)?;
            let p = test_pager("/pieces", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let mut facts = empty_evidence();
            let _ = admit_writer(p, &mut facts)?;
            let col = ColumnId { raw: n };
            assert!(class_bound(&facts, TableId { raw: 0 }, col, x) == Some(1));
            assert!(class_bound(&facts, TableId { raw: 0 }, col, 0) == Some(0));
            assert_eq!(admission_counts(p)?.3, 3);
        }
        Ok(())
    }
}

// Stock SQLite 3.55.0, S=512, integrity_check ok. One table per value rule:
// p(id INTEGER PRIMARY KEY, x REAL NOT NULL)            (1, 1.5)
// w(pk REAL PRIMARY KEY, k INT) WITHOUT ROWID, wk(k)    (1.5, 10)
// o(id INTEGER PRIMARY KEY, b BLOB, x REAL NOT NULL)    (1, zeroblob(1024), 1.5)
// q(id INTEGER PRIMARY KEY, b BLOB, x REAL NOT NULL, tail BLOB)
//                                                       (1, zeroblob(28), 1.5, zeroblob(504))
// STRICT si(x INT) (1,2) (2,4609434218613702656); sr(x REAL NOT NULL, y REAL)
// (1,1.5,NULL) (2,42.0,2.5) (3,3.5,2.5); st(x TEXT) 'a'; sb(x BLOB) x'61';
// sa(x ANY) 1, 1.5, 'abc', x'00', NULL, 42.0. Every STRICT table has id
// INTEGER PRIMARY KEY. sr stores 42.0 as integer serial 1; sa keeps serial 7.
// o.x lies wholly on its overflow page; q.x starts in the local prefix.
pub fn values_seed() -> Bytes {
    let mut b = vec![0; 8192];
    copy_bytes(
        &mut b,
        0,
        b"SQLite format 3\x00\x02\x00\x01\x01\x00\x40  \x00\x00\x00\x13\x00\x00\x00\x10",
        0,
        32,
    );
    copy_bytes(&mut b, 43, b"\x0a\x00\x00\x00\x04", 0, 5);
    copy_bytes(&mut b, 59, b"\x01", 0, 1);
    copy_bytes(&mut b, 95, b"\x13\x00.\x9d\x98\x05\x00\x00\x00\x01\x01\xfb\x00\x00\x00\x00\x0a\x01\xfb\x00\xf9\x00\x9e\x00\x96", 0, 25);
    copy_bytes(&mut b, 150, b"\x06\x06\x06\x00\x00\x00\x00\x00Y\x05\x07\x17\x0f\x0f\x01\x81\x21tableqq\x06CREATE TABLE q(id INTEGER PRIMARY KEY, b BLOB, x REAL NOT NULL, tail BLOB)N\x04\x07\x17\x0f\x0f\x01\x81\x0btableoo\x05CREATE TABLE o(id INTEGER PRIMARY KEY, b BLOB, x REAL NOT NULL)\x26\x03\x06\x17\x11\x0f\x01;indexwkw\x04CREATE INDEX wk ON w(k)F\x02\x06\x17\x0f\x0f\x01\x7dtableww\x03CREATE TABLE w(pk REAL PRIMARY KEY, k INT) WITHOUT ROWIDE\x01\x06\x17\x0f\x0f\x01\x7btablepp\x02CREATE TABLE p(id INTEGER PRIMARY KEY, x REAL NOT \x00\x00\x00\x08\x04\x0d\x00\x00\x00\x01\x01\xf3\x00\x01\xf3", 0, 372);
    copy_bytes(&mut b, 1011, b"\x0b\x01\x03\x00\x07\x3f\xf8\x00\x00\x00\x00\x00\x00\x0a\x00\x00\x00\x01\x01\xf3\x00\x01\xf3", 0, 23);
    copy_bytes(&mut b, 1523, b"\x0c\x03\x07\x01\x3f\xf8\x00\x00\x00\x00\x00\x00\x0a\x0a\x00\x00\x00\x01\x01\xf3\x00\x01\xf3", 0, 23);
    copy_bytes(&mut b, 2035, b"\x0c\x03\x01\x07\x0a\x3f\xf8\x00\x00\x00\x00\x00\x00\x0d\x00\x00\x00\x01\x01\xd2\x00\x01\xd2", 0, 23);
    copy_bytes(&mut b, 2514, b"\x88\x0d\x01\x05\x00\x90\x0c\x07", 0, 8);
    copy_bytes(
        &mut b,
        2559,
        b"\x0e\x0d\x00\x00\x00\x01\x01\xd2\x00\x01\xd2",
        0,
        11,
    );
    copy_bytes(&mut b, 3026, b"\x84\x22\x01\x06\x00D\x07\x87\x7c", 0, 9);
    copy_bytes(
        &mut b,
        3063,
        b"\x3f\xf8\x00\x00\x00\x00\x00\x00\x10\x0d\x00\x00\x00\x02\x01\xed\x00\x01\xfa\x01\xed",
        0,
        21,
    );
    copy_bytes(&mut b, 3565, b"\x0b\x02\x03\x00\x06\x3f\xf8\x00\x00\x00\x00\x00\x00\x04\x01\x03\x00\x01\x02\x0d\x00\x00\x00\x04\x00\xf9\x00\x01\xb9\x01q\x01I\x00\xf9\x00\x9e\x00W\x00O", 0, 41);
    copy_bytes(&mut b, 3634, b"\x06\x06\x06\x00\x00\x00\x00\x00Y\x05\x07\x17\x0f\x0f\x01\x81\x21tableqq\x06CREA\x06\x07\x06\x00\x00\x00\x00\x00E\x06\x06\x17\x11\x11\x01wtablesisi\x07CREATE TABLE si(id INTEGER PRIMARY KEY, x INT) STRICTY\x05\x07\x17\x0f\x0f\x01\x81\x21tableqq\x06CREATE TABLE q(id INTEGER PRIMARY KEY, b BLOB, x REAL NOT NULL, tail BLOB)N\x04\x07\x17\x0f\x0f\x01\x81\x0btableoo\x05CREATE TABLE o(id INTEGER PRIMARY KEY, b BLOB, x REAL NOT NULL)\x26\x03\x06\x17\x11\x0f\x01;indexwkw\x04CREATE INDEX wk ON w(k)F\x02\x06\x17\x0f\x0f\x01\x7dtableww\x03CREATE TABLE w(pk REAL PRIMARY KEY, k INT) WITHOUT ROWIDE\x01\x06\x17\x0f\x0f\x01\x7btablepp\x02CREATE TABLE p(id INTEGER PRIMARY KEY, x REAL NOT NULL)\x0d\x00\x00\x00\x03\x01\xcd\x00\x01\xf2\x01\xe3\x01\xcd", 0, 476);
    copy_bytes(&mut b, 4557, b"\x14\x03\x04\x00\x07\x07\x40\x0c\x00\x00\x00\x00\x00\x00\x40\x04\x00\x00\x00\x00\x00\x00\x0d\x02\x04\x00\x01\x07\x2a\x40\x04\x00\x00\x00\x00\x00\x00\x0c\x01\x04\x00\x07\x00\x3f\xf8\x00\x00\x00\x00\x00\x00\x0d\x00\x00\x00\x06\x00\x2d\x00\x01\xa5\x01\x5e\x01\x04\x00\xbc\x00t\x00\x2d", 0, 71);
    copy_bytes(&mut b, 4653, b"E\x0a\x06\x17\x11\x11\x01wtablesasa\x0dCREATE TABLE sa(id INTEGER PRIMARY KEY, x ANY) STRICTF\x09\x06\x17\x11\x11\x01ytablesbsb\x0cCREATE TABLE sb(id INTEGER PRIMARY KEY, x BLOB) STRICTF\x08\x06\x17\x11\x11\x01ytablestst\x0bCREATE TABLE st(id INTEGER PRIMARY KEY, x TEXT) STRICTX\x07\x07\x17\x11\x11\x01\x81\x1btablesrsr\x09CREATE TABLE sr(id INTEGER PRIMARY KEY, x REAL NOT NULL, y REAL) STRICTE\x06\x06\x17\x11\x11\x01wtablesisi\x07CREATE TABLE si(id INTEGER PRIMARY KEY, x INT) STRICTY\x05\x07\x17\x0f\x0f\x01\x81\x21tableqq\x06CREATE TABLE q(id INTEGER PRIMARY KEY, b BLOB, x REAL NOT NULL, tail BLOB)\x0d\x00\x00\x00\x01\x01\xfa\x00\x01\xfa", 0, 477);
    copy_bytes(
        &mut b,
        5626,
        b"\x04\x01\x03\x00\x0fa\x0d\x00\x00\x00\x01\x01\xfa\x00\x01\xfa",
        0,
        16,
    );
    copy_bytes(&mut b, 6138, b"\x04\x01\x03\x00\x0ea\x0d\x00\x00\x00\x06\x01\xce\x00\x01\xfb\x01\xee\x01\xe6\x01\xe0\x01\xdb\x01\xce", 0, 26);
    copy_bytes(&mut b, 6606, b"\x0b\x06\x03\x00\x07\x40E\x00\x00\x00\x00\x00\x00\x03\x05\x03\x00\x00\x04\x04\x03\x00\x0e\x00\x06\x03\x03\x00\x13abc\x0b\x02\x03\x00\x07\x3f\xf8\x00\x00\x00\x00\x00\x00\x03\x01\x03\x00\x09\x00\x00\x00\x0f", 0, 54);
    copy_bytes(&mut b, 7654, b"\x3f\xf8", 0, 2);
    b
}

/// Admit the seed with one patch: true for a certificate, false for Corrupt.
pub fn values_admit(at: u64, patch: &[u8]) -> Result<bool, Error> {
    let mut b = values_seed();
    copy_bytes(&mut b, at, patch, 0, patch.len() as u64);
    fs::write("/values", &b).map_err(|_| Error::Io)?;
    let p = test_pager("/values", 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let mut facts = empty_evidence();
    Ok(
        match 'try_7: {
            let _ = match admit_writer(p, &mut facts) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(e) => {
                assert!(matches!(e, Error::Corrupt) && matches!(p.proof, Proof::Needed));
                false
            }
        },
    )
}

#[test]
fn admit_reads_a_required_nan_real_as_null_in_a_leaf_a_without_rowid_locator_and_an_overflow_tail()
-> TestResult {
    {
        let _fs = MemRoot::new();

        assert!(values_admit(0, b"")?);
        // 1.5 becomes NaN 0x7ff8... with serial 7 unchanged; 2.5 stays a number.
        assert!(!values_admit(1016, b"\x7f")?);
        assert!(values_admit(1016, b"\x40\x04")?);
        assert!(!values_admit(2040, b"\x7f")?);
        assert!(!values_admit(7654, b"\x7f")?);
        assert!(values_admit(7654, b"\x40\x04")?);
        assert!(!values_admit(3063, b"\x7f")?);
        Ok(())
    }
}

#[test]
fn admit_holds_strict_columns_to_their_storage_class_and_lets_a_nullable_real_read_nan_as_null()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // INT: text 'a' (serial 15), then the 8-byte integer relabelled REAL 1.5.
        assert!(!values_admit(3582, b"\x0fa")?);
        assert!(!values_admit(3569, b"\x07")?);
        assert!(!values_admit(4600, b"\x7f")?);
        assert!(values_admit(4571, b"\x7f\xf8")?);
        // TEXT holding integer 97, BLOB holding text 'a'.
        assert!(!values_admit(5630, b"\x01")?);
        assert!(!values_admit(6142, b"\x0f")?);
        Ok(())
    }
}

// Stock SQLite 3.55.0, S=512, integrity_check ok:
// t(id INTEGER PRIMARY KEY, k INT, d INT, e INT); ik(k); UNIQUE iu(d); ie(e DESC).
// k = e: -1, 127, 128, -32769, 2^40, -2^63, 2^63-1, 0, 1, -129, 8388608,
// -2147483649, every integer serial; d = -k except 5 for -2^63.
pub fn ints_seed() -> Bytes {
    let mut b = vec![0; 2560];
    copy_bytes(
        &mut b,
        0,
        b"SQLite format 3\x00\x02\x00\x01\x01\x00\x40  \x00\x00\x00\x05\x00\x00\x00\x05",
        0,
        32,
    );
    copy_bytes(&mut b, 43, b"\x04\x00\x00\x00\x04", 0, 5);
    copy_bytes(&mut b, 59, b"\x01", 0, 1);
    copy_bytes(
        &mut b,
        95,
        b"\x05\x00.\x9d\x98\x0d\x00\x00\x00\x04\x010\x00\x01\xb4\x01\x8c\x01\x5d\x010",
        0,
        21,
    );
    copy_bytes(&mut b, 304, b"\x2b\x04\x06\x17\x11\x0f\x01Eindexiet\x05CREATE INDEX ie ON t(e DESC)\x2d\x03\x06\x17\x11\x0f\x01Iindexiut\x04CREATE UNIQUE INDEX iu ON t(d)\x26\x02\x06\x17\x11\x0f\x01;indexikt\x03CREATE INDEX ik ON t(k)J\x01\x07\x17\x0f\x0f\x01\x81\x03tablett\x02CREATE TABLE t(id INTEGER PRIMARY KEY, k INT, d INT, e INT)\x0d\x00\x00\x00\x0c\x01:\x00\x01\xf7\x01\xed\x01\xe1\x01\xd1\x01\xb8\x01\xa0\x01\x81\x01z\x01r\x01e\x01S\x01:", 0, 240);
    copy_bytes(&mut b, 826, b"\x17\x0c\x05\x00\x05\x05\x05\xff\xff\x7f\xff\xff\xff\x00\x00\x80\x00\x00\x01\xff\xff\x7f\xff\xff\xff\x10\x0b\x05\x00\x04\x03\x04\x00\x80\x00\x00\x80\x00\x00\x00\x80\x00\x00\x0b\x0a\x05\x00\x02\x02\x02\xff\x7f\x00\x81\xff\x7f\x06\x09\x05\x00\x09\x01\x09\xff\x05\x08\x05\x00\x08\x08\x08\x1d\x07\x05\x00\x06\x06\x06\x7f\xff\xff\xff\xff\xff\xff\xff\x80\x00\x00\x00\x00\x00\x00\x01\x7f\xff\xff\xff\xff\xff\xff\xff\x16\x06\x05\x00\x06\x01\x06\x80\x00\x00\x00\x00\x00\x00\x00\x05\x80\x00\x00\x00\x00\x00\x00\x00\x17\x05\x05\x00\x05\x05\x05\x01\x00\x00\x00\x00\x00\xff\x00\x00\x00\x00\x00\x01\x00\x00\x00\x00\x00\x0e\x04\x05\x00\x03\x03\x03\xff\x7f\xff\x00\x80\x01\xff\x7f\xff\x0a\x03\x05\x00\x02\x01\x02\x00\x80\x80\x00\x80\x08\x02\x05\x00\x01\x01\x01\x7f\x81\x7f\x07\x01\x05\x00\x01\x09\x01\xff\xff\x0a\x00\x00\x00\x0c\x01\x9c\x00\x01\xce\x01\x9c\x01\xe6\x01\xb0\x01\xfb\x01\xbc\x01\xb7\x01\xf5\x01\xee\x01\xa7\x01\xdb\x01\xc1", 0, 230);
    copy_bytes(&mut b, 1436, b"\x0a\x03\x05\x01\xff\xff\x7f\xff\xff\xff\x0c\x08\x03\x04\x01\x00\x80\x00\x00\x0b\x06\x03\x02\x01\xff\x7f\x0a\x04\x03\x09\x01\x09\x04\x03\x08\x01\x08\x0c\x03\x06\x01\x7f\xff\xff\xff\xff\xff\xff\xff\x07\x0c\x03\x06\x01\x80\x00\x00\x00\x00\x00\x00\x00\x06\x0a\x03\x05\x01\x01\x00\x00\x00\x00\x00\x05\x07\x03\x03\x01\xff\x7f\xff\x04\x06\x03\x02\x01\x00\x80\x03\x05\x03\x01\x01\x7f\x02\x04\x03\x01\x09\xff\x0a\x00\x00\x00\x0c\x01\xa5\x00\x01\xca\x01\xdd\x01\xb0\x01\xf0\x01\xf6\x01\xbf\x01\xc5\x01\xfc\x01\xd7\x01\xb8\x01\xe8\x01\xa5", 0, 132);
    copy_bytes(&mut b, 1957, b"\x0a\x03\x05\x01\x00\x00\x80\x00\x00\x01\x0c\x07\x03\x03\x01\x80\x00\x00\x0b\x06\x03\x02\x01\x00\x81\x0a\x05\x03\x01\x01\xff\x09\x04\x03\x08\x01\x08\x0c\x03\x06\x01\x80\x00\x00\x00\x00\x00\x00\x01\x07\x05\x03\x01\x01\x05\x06\x0a\x03\x05\x01\xff\x00\x00\x00\x00\x00\x05\x07\x03\x03\x01\x00\x80\x01\x04\x05\x03\x01\x01\x80\x03\x05\x03\x01\x01\x81\x02\x03\x03\x09\x09\x0a\x00\x00\x00\x0c\x01\x9c\x00\x01\xc1\x01\xdb\x01\xa7\x01\xee\x01\xf5\x01\xb7\x01\xbc\x01\xfb\x01\xb0\x01\xe6\x01\x9c\x01\xce", 0, 123);
    copy_bytes(&mut b, 2460, b"\x0a\x03\x05\x01\xff\xff\x7f\xff\xff\xff\x0c\x08\x03\x04\x01\x00\x80\x00\x00\x0b\x06\x03\x02\x01\xff\x7f\x0a\x04\x03\x09\x01\x09\x04\x03\x08\x01\x08\x0c\x03\x06\x01\x7f\xff\xff\xff\xff\xff\xff\xff\x07\x0c\x03\x06\x01\x80\x00\x00\x00\x00\x00\x00\x00\x06\x0a\x03\x05\x01\x01\x00\x00\x00\x00\x00\x05\x07\x03\x03\x01\xff\x7f\xff\x04\x06\x03\x02\x01\x00\x80\x03\x05\x03\x01\x01\x7f\x02\x04\x03\x01\x09\xff", 0, 100);
    b
}

pub fn ints_admit(at: u64, patch: &[u8]) -> Result<Option<Evidence>, Error> {
    let mut b = ints_seed();
    copy_bytes(&mut b, at, patch, 0, patch.len() as u64);
    fs::write("/ints", &b).map_err(|_| Error::Io)?;
    let p = test_pager("/ints", 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let mut facts = empty_evidence();
    let ok = match 'try_8: {
        let _ = match admit_writer(p, &mut facts) {
            Ok(v) => v,
            Err(e) => break 'try_8 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(e) => {
            assert!(matches!(e, Error::Corrupt) && matches!(p.proof, Proof::Needed));
            false
        }
    };
    if ok { Ok(Some(facts)) } else { Ok(None) }
}

#[test]
fn admit_decodes_every_integer_width_and_sign_on_the_small_record_path_and_keeps_its_order_proofs()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let Some(facts) = ints_admit(0, b"")? else {
            assert!(false);
            return Ok(());
        };
        let t = TableId { raw: 0 };
        let k = ColumnId { raw: 1 };
        let d = ColumnId { raw: 2 };
        // Buckets are the low 14 bits: a one-byte -1 or -128 needs its sign.
        assert!(
            class_bound(&facts, t, k, -1) == Some(4) && class_bound(&facts, t, k, 0) == Some(4)
        );
        assert!(
            class_bound(&facts, t, k, 128) == Some(1) && class_bound(&facts, t, k, -129) == Some(1)
        );
        assert!(
            class_bound(&facts, t, d, -128) == Some(1) && class_bound(&facts, t, d, -1) == Some(1)
        );
        assert!(class_bound(&facts, t, d, 1) == Some(4) && class_bound(&facts, t, d, 0) == Some(3));
        // Two swapped cell pointers in ik, in DESC ie and in the table, then
        // a UNIQUE d made equal to its neighbour.
        assert!(matches!(ints_admit(1039, b"\xfb\x01\xb0")?, None));
        assert!(matches!(ints_admit(2063, b"\xf5\x01\xee")?, None));
        assert!(matches!(ints_admit(527, b"\xb8\x01\xd1")?, None));
        assert!(matches!(ints_admit(1987, b"\x81")?, None));
        Ok(())
    }
}

#[test]
fn packed_table_runs_recheck_each_key_and_serial_count_distinct_values_and_stop_at_a_shape_change()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY,k INT,v TEXT); INSERT INTO t VALUES(20000,300,'aaaaaa'),(20002,301,'bbbbbb'),(20003,300,'cccccc'),(20004,302,'dddddd'),(20005,-5,'eeeee')";
        assert_eq!(&*write_test_script(sql)?, "");
        assert_eq!(
            &*write_test_script("SELECT count(*),sum(k) FROM t")?,
            "5\t1198\n"
        );
        let mut p = test_pager("/db", 4)?;
        let mut facts = empty_evidence();
        let _ = admit_writer(&mut p, &mut facts)?;
        assert!(class_bound(&facts, TableId { raw: 0 }, ColumnId { raw: 1 }, 300) == Some(2));
        assert!(class_bound(&facts, TableId { raw: 0 }, ColumnId { raw: 1 }, 302) == Some(1));
        let size = page_size(&p);
        Pager::close(p);
        // BEGIN IMMEDIATE opens a writer session so script admission runs;
        // deferred BEGIN stays read-only and skips full-file admission.
        assert_eq!(&*write_test_script("BEGIN IMMEDIATE;ROLLBACK")?, "");
        let mut db = fs::read("/db")?;
        let at = size + be16(&db, size + 12)? as u64;
        let old = db[(at + 3) as usize];
        db[(at + 3) as usize] = old - 1;
        fs::write("/db", &db)?;
        assert!(matches!(write_test_script("SELECT sum(k) FROM t"), Err(_)));
        assert!(matches!(
            write_test_script("BEGIN IMMEDIATE;ROLLBACK"),
            Err(Error::Corrupt)
        ));
        db[(at + 3) as usize] = old;
        db[(at + 6) as usize] = 6;
        fs::write("/db", &db)?;
        assert!(matches!(
            write_test_script("BEGIN IMMEDIATE;ROLLBACK"),
            Err(Error::Corrupt)
        ));
        Ok(())
    }
}

#[test]
fn record_classes_and_preserve_classes_reject_reader_catalogs_and_mismatched_rules() -> TestResult {
    {
        let _fs = MemRoot::new();

        let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY,k INT NOT NULL,v TEXT); CREATE TABLE s(id INT PRIMARY KEY,n INT) STRICT; INSERT INTO t VALUES(1,10,'a'); INSERT INTO s VALUES(2,20)";
        assert_eq!(&*write_test_script(sql)?, "");
        let p = test_pager("/db", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut facts = empty_evidence();
        let w = admit_writer(p, &mut facts)?;
        let r = read_catalog(p, VisibilityAt::Committed)?;
        let mut out: Vec<Classes> = Vec::new();
        assert!(matches!(
            record_classes(p, &r, TableId { raw: 0 }, &mut out),
            Err(Error::Usage)
        ));
        assert!(matches!(
            record_classes(p, &r, TableId { raw: 1 }, &mut out),
            Err(Error::Usage)
        ));
        assert!(matches!(
            record_classes(p, &w, TableId { raw: 9 }, &mut out),
            Err(Error::Usage)
        ));
        let mut bad_req = w.clone();
        bad_req.tables[0].required.clear();
        assert!(matches!(
            record_classes(p, &bad_req, TableId { raw: 0 }, &mut out),
            Err(Error::Usage)
        ));
        assert!(matches!(
            preserve_classes(p, &w, &bad_req, &mut facts),
            Err(Error::Usage)
        ));
        let mut bad_len = w.clone();
        bad_len.tables.clear();
        assert!(matches!(
            record_classes(p, &bad_len, TableId { raw: 0 }, &mut out),
            Err(Error::Usage)
        ));
        assert!(matches!(
            preserve_classes(p, &bad_len, &w, &mut facts),
            Err(Error::Usage)
        ));
        assert!(matches!(
            preserve_classes(p, &w, &r, &mut facts),
            Err(Error::Usage)
        ));
        assert!(matches!(
            preserve_classes(p, &r, &w, &mut facts),
            Err(Error::Usage)
        ));
        assert!(matches!(
            preserve_classes(p, &r, &r, &mut facts),
            Err(Error::Usage)
        ));
        let mut unavail = Evidence {
            coverage: Vec::new(),
            committed: Vec::new(),
            current: ClassWork::Unavailable,
            trusted: false,
        };
        assert!(matches!(
            preserve_classes(p, &w, &r, &mut unavail),
            Err(Error::Usage)
        ));
        assert_eq!(out.len() as u64, 0);
        record_classes(p, &w, TableId { raw: 0 }, &mut out)?;
        record_classes(p, &w, TableId { raw: 1 }, &mut out)?;
        assert!(!out.is_empty());
        assert!(matches!(
            preserve_classes(p, &w, &w, &mut facts)?,
            ClassWork::Active(_)
        ));
        assert!(matches!(
            preserve_classes(p, &w, &w, &mut unavail)?,
            ClassWork::Unavailable
        ));
        Ok(())
    }
}

pub fn cached_multi_proof(page: &[u8], body: u64, size: u64, o0: u64, o1: u64) -> RecordProof {
    let mut r = record_proof();
    let shape = short_shape(page, body, size);
    let slot = short_shape_slot(shape);
    r.short_keys[slot as usize] = shape;
    r.short_offs[slot as usize] = (o0 | (o1 << 8)) as u16;
    r
}

#[test]
fn packed_table_runs_cache_alternating_shapes_across_two_integer_plans_and_rowid_widths()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, v INT); INSERT INTO t VALUES(1,0,1,70000),(2,10,300,70000),(127,-5,-129,70000),(128,70000,-70000,70000),(129,NULL,1000000000,70000),(16383,0,1,70000),(16384,10,300,70000),(16385,70000,-70000,70000),(20000,NULL,1000000000,70000),(20001,-5,-129,70000)";
        assert_eq!(&*write_test_script(sql)?, "");
        let mut p = test_pager("/db", 4)?;
        let mut facts = empty_evidence();
        let _ = admit_writer(&mut p, &mut facts)?;
        let t = TableId { raw: 0 };
        let a = ColumnId { raw: 1 };
        let b = ColumnId { raw: 2 };
        assert!(class_bound(&facts, t, a, 0) == Some(2));
        assert!(class_bound(&facts, t, a, 10) == Some(2));
        assert!(class_bound(&facts, t, a, -5) == Some(2));
        assert!(class_bound(&facts, t, a, 70000) == Some(2));
        assert!(class_bound(&facts, t, b, 1) == Some(2));
        assert!(class_bound(&facts, t, b, 300) == Some(2));
        assert!(class_bound(&facts, t, b, -129) == Some(2));
        assert!(class_bound(&facts, t, b, -70000) == Some(2));
        assert!(class_bound(&facts, t, b, 1000000000) == Some(2));
        let size = page_size(&p);
        Pager::close(p);
        assert_eq!(&*write_test_script("BEGIN IMMEDIATE;ROLLBACK")?, "");
        let mut db = fs::read("/db")?;
        let at = size + be16(&db, size + 8 + 2 * 9)? as u64;
        let old_rowid = db[(at + 3) as usize];
        let old_serial = db[(at + 6) as usize];
        let old_len = db[at as usize];
        db[(at + 3) as usize] = old_rowid - 1;
        fs::write("/db", &db)?;
        assert!(matches!(
            write_test_script("BEGIN IMMEDIATE;ROLLBACK"),
            Err(Error::Corrupt)
        ));
        db[(at + 3) as usize] = old_rowid;
        db[(at + 6) as usize] = 6;
        fs::write("/db", &db)?;
        assert!(matches!(
            write_test_script("BEGIN IMMEDIATE;ROLLBACK"),
            Err(Error::Corrupt)
        ));
        db[(at + 6) as usize] = old_serial;
        db[at as usize] = old_len + 1;
        fs::write("/db", &db)?;
        assert!(matches!(
            write_test_script("BEGIN IMMEDIATE;ROLLBACK"),
            Err(Error::Corrupt)
        ));
        db[at as usize] = old_len;
        fs::write("/db", &db)?;
        assert_eq!(&*write_test_script("BEGIN IMMEDIATE;ROLLBACK")?, "");
        Ok(())
    }
}

#[test]
fn packed_table_runs_bail_atomically_before_double_counting_plan_0_on_plan_1_transition()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, v INT); INSERT INTO t VALUES(1,10,20,1),(2,10,300,2),(3,300,20,3),(4,300,7,4),(5,20,300,5),(6,20,7,6),(100,4242,'txt',1),(101,4243,1.5,2),(102,4242,7,3)";
        assert_eq!(&*write_test_script(sql)?, "");
        let mut p = test_pager("/db", 4)?;
        let mut facts = empty_evidence();
        let _ = admit_writer(&mut p, &mut facts)?;
        let t = TableId { raw: 0 };
        let a = ColumnId { raw: 1 };
        let b = ColumnId { raw: 2 };
        assert!(class_bound(&facts, t, a, 4242) == Some(2));
        assert!(class_bound(&facts, t, a, 4243) == Some(1));
        assert!(matches!(class_bound(&facts, t, b, 20), None));
        assert!(matches!(class_bound(&facts, t, b, 300), None));
        Pager::close(p);
    }
    {
        let _fs = MemRoot::new();

        let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, v INT); INSERT INTO t VALUES(1,10,20,1),(2,10,300,2),(3,300,20,3),(4,4242,'txt',4),(5,4243,7,5)";
        assert_eq!(&*write_test_script(sql)?, "");
        let mut p = test_pager("/db", 4)?;
        let mut facts = empty_evidence();
        let _ = admit_writer(&mut p, &mut facts)?;
        let t = TableId { raw: 0 };
        let a = ColumnId { raw: 1 };
        let b = ColumnId { raw: 2 };
        assert!(class_bound(&facts, t, a, 4242) == Some(1));
        assert!(class_bound(&facts, t, a, 4243) == Some(1));
        assert!(class_bound(&facts, t, a, 300) == Some(1));
        assert!(matches!(class_bound(&facts, t, b, 20), None));
        Pager::close(p);
    }
    {
        let _fs = MemRoot::new();

        let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, v INT); INSERT INTO t VALUES(1,10,20,1),(2,10,300,2),(3,300,20,3),(4,4244,'txt',4)";
        assert_eq!(&*write_test_script(sql)?, "");
        let mut p = test_pager("/db", 4)?;
        let mut facts = empty_evidence();
        let _ = admit_writer(&mut p, &mut facts)?;
        let t = TableId { raw: 0 };
        let a = ColumnId { raw: 1 };
        let b = ColumnId { raw: 2 };
        assert!(class_bound(&facts, t, a, 4244) == Some(1));
        assert!(matches!(class_bound(&facts, t, b, 20), None));
        Pager::close(p);
    }
    {
        let _fs = MemRoot::new();

        let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, v INT); INSERT INTO t VALUES(1,10,20,1),(2,10,300,2),(3,300,20,3),(4,4242,'txt',4),(5,4244,'txt',5),(6,4244,7,6)";
        assert_eq!(&*write_test_script(sql)?, "");
        let mut p = test_pager("/db", 4)?;
        let mut facts = empty_evidence();
        let _ = admit_writer(&mut p, &mut facts)?;
        let t = TableId { raw: 0 };
        let a = ColumnId { raw: 1 };
        let b = ColumnId { raw: 2 };
        assert!(class_bound(&facts, t, a, 4242) == Some(1));
        assert!(class_bound(&facts, t, a, 4244) == Some(2));
        assert!(matches!(class_bound(&facts, t, b, 20), None));
        Pager::close(p);
    }
    // Row 1 has a cached two-plan integer shape (a=4245, b=77), but b's
    // bucket is saturated: stop before committing a=4245.
    let mut b1 = vec![0; 64];
    store_u16_be(&mut b1, 2, 21);
    b1[21] = 9;
    b1[22] = 2;
    b1[23] = 5;
    b1[24] = 0;
    b1[25] = 2;
    b1[26] = 1;
    b1[27] = 1;
    b1[28] = 0x10;
    b1[29] = 0x95;
    b1[30] = 77;
    b1[31] = 1;
    let page1 = &b1;
    let r1 = cached_multi_proof(page1, 23, 9, 5, 7);
    let mut c0a = vec![0u16; CLASS_BUCKETS as usize];
    let mut c1a = vec![0u16; CLASS_BUCKETS as usize];
    let run1_ok = packed_rows_multi(
        page1, 8, 64, 0, 2, 1, 32, 32, 1, true, 1, &mut c0a, true, 2, &mut c1a, &r1,
    );
    assert!(run1_ok.idx == 2 && run1_ok.end == 21 && run1_ok.rem == 21 && run1_ok.last == 2);
    assert!(c0a[4245] == 1 && c1a[77] == 1);
    c0a[4245] = 0;
    c1a[77] = u16::MAX;
    let run1 = packed_rows_multi(
        page1, 8, 64, 0, 2, 1, 32, 32, 1, true, 1, &mut c0a, true, 2, &mut c1a, &r1,
    );
    assert!(run1.idx == 1 && run1.end == 32 && run1.rem == 32 && run1.last == 1);
    assert!(c0a[4245] == 0 && c1a[77] == u16::MAX);
    let mut empty_c1: [u16; 0] = [];
    let run1_lazy = packed_rows_multi(
        page1,
        8,
        64,
        0,
        2,
        1,
        32,
        32,
        1,
        true,
        1,
        &mut c0a,
        true,
        2,
        &mut empty_c1,
        &r1,
    );
    assert_eq!(run1_lazy.idx, 1);
    assert_eq!(c0a[4245], 0);
    // Row 1 has a cached shape whose b serial is 13 (empty TEXT): stop
    // before committing a=55 while plan 0 is still active.
    let mut b2 = vec![0; 64];
    store_u16_be(&mut b2, 2, 22);
    b2[22] = 8;
    b2[23] = 2;
    b2[24] = 5;
    b2[25] = 0;
    b2[26] = 1;
    b2[27] = 13;
    b2[28] = 2;
    b2[29] = 55;
    b2[30] = 0x01;
    b2[31] = 0x2c;
    let page2 = &b2;
    let r2 = cached_multi_proof(page2, 24, 8, 5, 6);
    let mut c0b = vec![0u16; CLASS_BUCKETS as usize];
    let mut c1b = vec![0u16; CLASS_BUCKETS as usize];
    let run2 = packed_rows_multi(
        page2, 8, 64, 0, 2, 1, 32, 32, 1, true, 1, &mut c0b, true, 2, &mut c1b, &r2,
    );
    assert!(run2.idx == 1 && c0b[55] == 0);
    // Row 1 has a cached shape (t0=1, t1=4) whose b value would start in
    // the last seven bytes of the page slice: stop before committing a=9.
    let mut b3 = vec![0; 36];
    store_u16_be(&mut b3, 2, 19);
    b3[19] = 11;
    b3[20] = 2;
    b3[21] = 5;
    b3[22] = 0;
    b3[23] = 1;
    b3[24] = 4;
    b3[25] = 1;
    b3[26] = 9;
    b3[27] = 0;
    b3[28] = 0;
    b3[29] = 1;
    b3[30] = 0xf4;
    b3[31] = 1;
    let page3 = &b3;
    let r3 = cached_multi_proof(page3, 21, 11, 5, 6);
    let mut c0c = vec![0u16; CLASS_BUCKETS as usize];
    let mut c1c = vec![0u16; CLASS_BUCKETS as usize];
    let run3_ok = packed_rows_multi(
        page3, 8, 36, 0, 2, 1, 32, 32, 1, true, 1, &mut c0c, true, 2, &mut c1c, &r3,
    );
    assert!(run3_ok.idx == 2 && c0c[9] == 1 && c1c[500] == 1);
    c0c[9] = 0;
    c1c[500] = 0;
    let run3 = packed_rows_multi(
        page3, 8, 34, 0, 2, 1, 32, 32, 1, true, 1, &mut c0c, true, 2, &mut c1c, &r3,
    );
    assert!(run3.idx == 1 && c0c[9] == 0);
    Ok(())
}

#[test]
fn packed_table_runs_accept_zero_tracked_integer_plans_with_alternating_text_shapes() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT, y TEXT); INSERT INTO t VALUES(1,'aaaa','bbbbb'),(2,'ddddd','cccc'),(3,'eeee','fffff'),(4,'bbbbb','aaaa'),(5,'cccc','ddddd'),(6,'fffff','eeee')";
        assert_eq!(&*write_test_script(sql)?, "");
        let mut p = test_pager("/db", 4)?;
        let mut facts = empty_evidence();
        let _ = admit_writer(&mut p, &mut facts)?;
        Pager::close(p);
        assert_eq!(&*write_test_script("SELECT count(*) FROM t")?, "6\n");
        Ok(())
    }
}

#[test]
fn packed_table_runs_isolate_not_null_corruption_on_alternating_zero_width_integer_serial()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT NOT NULL, v INT); INSERT INTO t VALUES(1,10,1,70000),(2,300,0,70000),(3,10,1,70000),(4,300,0,70000),(5,10,1,70000)";
        assert_eq!(&*write_test_script(sql)?, "");
        let mut p = test_pager("/db", 4)?;
        let mut facts = empty_evidence();
        let _ = admit_writer(&mut p, &mut facts)?;
        let size = page_size(&p);
        Pager::close(p);
        assert_eq!(&*write_test_script("SELECT count(*) FROM t")?, "5\n");
        let mut db = fs::read("/db")?;
        let at = size + be16(&db, size + 8 + 2 * 4)? as u64;
        assert_eq!(db[(at + 5) as usize], 9);
        db[(at + 5) as usize] = 0;
        fs::write("/db", &db)?;
        assert!(matches!(
            write_test_script("BEGIN IMMEDIATE;ROLLBACK"),
            Err(Error::Corrupt)
        ));
        db[(at + 5) as usize] = 9;
        fs::write("/db", &db)?;
        assert_eq!(&*write_test_script("BEGIN IMMEDIATE;ROLLBACK")?, "");
        Ok(())
    }
}

#[test]
fn packed_table_runs_restore_cached_plan_offsets_when_short_shape_changes_after_a_packed_run()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, v INT); INSERT INTO t VALUES(1,10,111,70000),(2,300,222,70000),(3,12,113,70000),(2097152,11,112,70000)";
        assert_eq!(&*write_test_script(sql)?, "");
        let mut p = test_pager("/db", 4)?;
        let mut facts = empty_evidence();
        let _ = admit_writer(&mut p, &mut facts)?;
        let t = TableId { raw: 0 };
        let a = ColumnId { raw: 1 };
        let b = ColumnId { raw: 2 };
        assert!(class_bound(&facts, t, a, 10) == Some(1));
        assert!(class_bound(&facts, t, a, 300) == Some(1));
        assert!(class_bound(&facts, t, a, 12) == Some(1));
        assert!(class_bound(&facts, t, a, 11) == Some(1));
        assert!(class_bound(&facts, t, b, 111) == Some(1));
        assert!(class_bound(&facts, t, b, 222) == Some(1));
        assert!(class_bound(&facts, t, b, 113) == Some(1));
        assert!(class_bound(&facts, t, b, 112) == Some(1));
        Pager::close(p);
        Ok(())
    }
}

#[test]
fn writer_catalog_and_preserve_classes_match_indexed_paths_above_admit_index_min() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut script = Bytes::with_capacity(4096);
        for i in 0u64..20 {
            script.extend_from_slice(Str::from(format!("CREATE TABLE T_{i}(id INTEGER PRIMARY KEY, u INT UNIQUE, k INT); CREATE INDEX Ix_{i} ON t_{i}(k);")).as_bytes());
        }
        assert_eq!(&*write_test_script(&bytes_to_str(&script)?)?, "");
        let p = test_pager("/db", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut facts = empty_evidence();
        let w = admit_writer(p, &mut facts)?;
        assert_eq!(w.schema.tables.len() as u64, 20);
        assert_eq!(w.schema.indexes.len() as u64, 40);
        let mut out: Vec<Classes> = Vec::new();
        for ti in 0u64..20 {
            record_classes(p, &w, TableId { raw: ti as u32 }, &mut out)?;
        }
        let mut ev = Evidence {
            coverage: Vec::new(),
            committed: out,
            current: ClassWork::Same,
            trusted: false,
        };
        let kept = preserve_classes(p, &w, &w, &mut ev)?;
        assert!(matches!(kept, ClassWork::Active(_)));
        Ok(())
    }
}

#[test]
fn signed_classdelta_records_add_sub_cancels_at_capacity_guards_bounds_and_applies_per_class_and_via_preserve_classes()
-> TestResult {
    assert_eq!(CLASS_BUCKETS, 16_384);
    assert_eq!(CLASS_DELTA_SLOT_MASK as u64, CLASS_BUCKETS - 1);
    assert_eq!((CLASS_DELTA_SLOT_MASK & CLASS_DELTA_SUB), 0);
    let mut b0 = vec![0u16; CLASS_BUCKETS as usize];
    b0[10] = 2;
    b0[16_383] = 65535;
    let mut b1 = vec![0u16; CLASS_BUCKETS as usize];
    b1[20] = 1;
    let committed: Vec<Classes> = vec![
        Classes {
            table: TableId { raw: 0 },
            column: ColumnId { raw: 1 },
            state: ClassCounts::Ready(b0),
        },
        Classes {
            table: TableId { raw: 0 },
            column: ColumnId { raw: 2 },
            state: ClassCounts::Ready(b1),
        },
    ];
    let mut d = ClassDelta {
        entries: [0; 4],
        len: 0,
    };
    // Underflow on 0 and saturation on 65535 are rejected for .Delta (caller materializes & retires).
    assert!(!class_delta_record(
        &mut d,
        &committed[0].state,
        0,
        5,
        ClassDeltaDir::Sub
    ));
    assert!(!class_delta_record(
        &mut d,
        &committed[0].state,
        0,
        16_383,
        ClassDeltaDir::Add
    ));
    assert_eq!(d.len, 0);
    // Record 4 signed entries (filling CLASS_DELTA_CAP == 4): three decrements and one increment.
    assert!(class_delta_record(
        &mut d,
        &committed[0].state,
        0,
        10,
        ClassDeltaDir::Sub
    ));
    assert!(class_delta_record(
        &mut d,
        &committed[0].state,
        0,
        16_383,
        ClassDeltaDir::Sub
    ));
    assert!(class_delta_record(
        &mut d,
        &committed[1].state,
        1,
        20,
        ClassDeltaDir::Sub
    ));
    assert!(class_delta_record(
        &mut d,
        &committed[1].state,
        1,
        30,
        ClassDeltaDir::Add
    ));
    assert_eq!(d.len, 4);
    // A 5th distinct entry overflows capacity, while cancelling an existing entry succeeds at cap!
    assert!(!class_delta_record(
        &mut d,
        &committed[0].state,
        0,
        7,
        ClassDeltaDir::Add
    ));
    assert!(class_delta_record(
        &mut d,
        &committed[0].state,
        0,
        16_383,
        ClassDeltaDir::Add
    ));
    assert_eq!(d.len, 3);
    assert_eq!(class_delta_net(d, 0, 16_383), 0);
    assert_eq!(class_delta_net(d, 0, 10), -1);
    assert_eq!(class_delta_net(d, 1, 20), -1);
    assert_eq!(class_delta_net(d, 1, 30), 1);
    // apply_class_delta_one applies only entries targeting the requested class index.
    let mut one0 = copy_class_state(&committed[0].state);
    let mut one1 = copy_class_state(&committed[1].state);
    apply_class_delta_one(&mut one0, 0, d);
    apply_class_delta_one(&mut one1, 1, d);
    assert!(
        (match one0 {
            ClassCounts::Ready(c) => c[10] == 1 && c[16_383] == 65535 && c[30] == 0,
            _ => false,
        })
    );
    assert!(
        (match one1 {
            ClassCounts::Ready(c) => c[10] == 0 && c[20] == 0 && c[30] == 1,
            _ => false,
        })
    );
    // class_bound reflects signed .Delta accurately without mutating committed.
    let mut ev = Evidence {
        coverage: Vec::new(),
        committed,
        current: ClassWork::Delta(d),
        trusted: false,
    };
    assert!(class_bound(&ev, TableId { raw: 0 }, ColumnId { raw: 1 }, 10) == Some(1));
    assert!(class_bound(&ev, TableId { raw: 0 }, ColumnId { raw: 1 }, -1) == Some(65535));
    assert!(class_bound(&ev, TableId { raw: 0 }, ColumnId { raw: 2 }, 20) == Some(0));
    assert!(class_bound(&ev, TableId { raw: 0 }, ColumnId { raw: 2 }, 30) == Some(1));
    // Applying signed deltas updates committed in place and matches materialized counts.
    let mat = materialize_class_deltas(&ev.committed, d);
    let (base_v, mat_v) = (&ev.committed, &mat);
    assert!(
        work_ready_bound(base_v, mat_v, TableId { raw: 0 }, ColumnId { raw: 1 }, 10) == Some(1)
    );
    assert!(
        work_ready_bound(base_v, mat_v, TableId { raw: 0 }, ColumnId { raw: 2 }, 20) == Some(0)
    );
    assert!(
        work_ready_bound(base_v, mat_v, TableId { raw: 0 }, ColumnId { raw: 2 }, 30) == Some(1)
    );
    apply_class_deltas(&mut ev.committed, d);
    ev.current = ClassWork::Same;
    assert!(ready_bound(&ev.committed, TableId { raw: 0 }, ColumnId { raw: 1 }, 10) == Some(1));
    assert!(ready_bound(&ev.committed, TableId { raw: 0 }, ColumnId { raw: 1 }, -1) == Some(65535));
    assert!(ready_bound(&ev.committed, TableId { raw: 0 }, ColumnId { raw: 2 }, 20) == Some(0));
    assert!(ready_bound(&ev.committed, TableId { raw: 0 }, ColumnId { raw: 2 }, 30) == Some(1));
    // preserve_classes applies signed .Delta directly when carrying histograms across DDL.
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "CREATE TABLE p(id INTEGER PRIMARY KEY, a INT, b INT); INSERT INTO p VALUES(1, 10, 20), (2, 10, 20)"
            )?,
            ""
        );
        let p = test_pager("/db", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut pf = empty_evidence();
        let w = admit_writer(p, &mut pf)?;
        let mut pd = ClassDelta {
            entries: [0; 4],
            len: 0,
        };
        assert!(class_delta_record(
            &mut pd,
            &pf.committed[0].state,
            0,
            10,
            ClassDeltaDir::Sub
        ));
        assert!(class_delta_record(
            &mut pd,
            &pf.committed[1].state,
            1,
            20,
            ClassDeltaDir::Sub
        ));
        assert!(class_delta_record(
            &mut pd,
            &pf.committed[1].state,
            1,
            30,
            ClassDeltaDir::Add
        ));
        pf.current = ClassWork::Delta(pd);
        let kept = preserve_classes(p, &w, &w, &mut pf)?;
        pf.current = kept;
        assert!(matches!(pf.current, ClassWork::Active(_)));
        assert!(class_bound(&pf, TableId { raw: 0 }, ColumnId { raw: 1 }, 10) == Some(1));
        assert!(class_bound(&pf, TableId { raw: 0 }, ColumnId { raw: 2 }, 20) == Some(1));
        assert!(class_bound(&pf, TableId { raw: 0 }, ColumnId { raw: 2 }, 30) == Some(1));
    }
    // Non-.Ready and wrong-length .Ready states are rejected by class_delta_record.
    let col_state = ClassCounts::Collecting(vec![0; CLASS_BUCKETS as usize]);
    let short_state = ClassCounts::Ready(Vec::new());
    let mut d2 = ClassDelta {
        entries: [0; 4],
        len: 0,
    };
    assert!(!class_delta_record(
        &mut d2,
        &col_state,
        0,
        0,
        ClassDeltaDir::Add
    ));
    assert!(!class_delta_record(
        &mut d2,
        &short_state,
        0,
        0,
        ClassDeltaDir::Add
    ));
    assert!(!class_delta_record(
        &mut d2,
        &ClassCounts::Unavailable,
        0,
        0,
        ClassDeltaDir::Add
    ));
    Ok(())
}

#[test]
fn copy_on_write_class_histograms_keep_siblings_inherited_across_ddl_and_overflow() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/cow.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("BEGIN")?;
        for i in 0u64..40 {
            let _ = db.exec(&format!(
                "CREATE TABLE t_{i}(id INTEGER PRIMARY KEY, a INT, b INT)"
            ))?;
            if i >= 2 {
                let _ = db.exec(&format!("INSERT INTO t_{i} VALUES(1, 1, 2)"))?;
            }
        }
        let b_idx = heap_bytes();
        let _ = db.exec("CREATE INDEX ix_0 ON t_0(a)")?;
        // 40 tables = 80 histograms (2.5 MiB each for primary_sink + copy); stays far below.
        assert!(heap_bytes() - b_idx < 1_000_000);
        // Blood also counts copies of buffers here. The bytes show the same.
        let _ = db.exec("CREATE TABLE t_40(id INTEGER PRIMARY KEY, a INT, b INT); COMMIT")?;
        assert_eq!(db.session.facts.committed.len() as u64, 82);
        let (t0, t1, ca, cb) = (
            TableId { raw: 0 },
            TableId { raw: 1 },
            ColumnId { raw: 1 },
            ColumnId { raw: 2 },
        );
        let _ = db.exec("INSERT INTO t_1 VALUES(1, 55, 66); BEGIN")?;
        let _ = db.exec("INSERT INTO t_0 VALUES(1, 10, 20), (2, 11, 21)")?;
        assert!(matches!(db.session.facts.current, ClassWork::Delta(_)));
        // 5th/6th delta (row 3) forks only t_0's two slots; t_1 stays .Inherited even after NULL.
        let b_ov = heap_bytes();
        let _ = db.exec("INSERT INTO t_0 VALUES(3, 12, 22)")?;
        assert!(heap_bytes() - b_ov < 256_000);
        let b_null = heap_bytes();
        let _ = db.exec("INSERT INTO t_1 VALUES(2, NULL, NULL)")?;
        assert!(heap_bytes() - b_null < CLASS_BUCKETS * 2);
        assert!(
            matches!(&db.session.facts.current, ClassWork::Active(ws) if matches!(ws[0].state, ClassEntry::Owned(_)) && matches!(ws[2].state, ClassEntry::Inherited(_)))
        );
        let _ = db.exec("CREATE TABLE t_mid(id INTEGER PRIMARY KEY, a INT); ROLLBACK")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert_eq!(db.session.facts.committed.len() as u64, 82);
        assert!(class_bound(&db.session.facts, t0, ca, 12) == Some(0));
        assert!(class_bound(&db.session.facts, t1, ca, 55) == Some(1));
        // Mixed DML + DDL + savepoint release + TEXT retirement + commit (moves .Inherited).
        let _ = db.exec("BEGIN; INSERT INTO t_0 VALUES(1, 10, NULL), (2, 11, 21), (3, 12, 22)")?;
        let _ = db.exec("SAVEPOINT s1; CREATE TABLE t_41(id INTEGER PRIMARY KEY, a INT)")?;
        let _ = db.exec("INSERT INTO t_0 VALUES(4, 'txt', 23); RELEASE s1; COMMIT")?;
        assert!(class_bound(&db.session.facts, t0, ca, 10).is_none());
        assert!(class_bound(&db.session.facts, t0, cb, 23) == Some(1));
        assert!(class_bound(&db.session.facts, t1, ca, 55) == Some(1));
        // Reordered/dropped and duplicate-name preservation keep counts without aliasing.
        let p = test_pager("/cow.db", 8)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut pf = empty_evidence();
        let w = admit_writer(p, &mut pf)?;
        let mut rev = w.clone();
        rev.schema.tables = vec![w.schema.tables[1].clone(), w.schema.tables[0].clone()];
        rev.tables = vec![w.tables[1].clone(), w.tables[0].clone()];
        let mut dup = rev.clone();
        dup.schema.tables = vec![rev.schema.tables[0].clone(), rev.schema.tables[0].clone()];
        dup.tables = vec![rev.tables[0].clone(), rev.tables[0].clone()];
        let kept_rev = preserve_classes(p, &w, &rev, &mut pf)?;
        pf.current = kept_rev;
        commit_class_work(&mut pf);
        assert_eq!(pf.committed.len() as u64, 4);
        assert!(class_bound(&pf, t0, ca, 55) == Some(1));
        assert!(class_bound(&pf, t1, cb, 23) == Some(1));
        let kept_dup = preserve_classes(p, &rev, &dup, &mut pf)?;
        pf.current = kept_dup;
        commit_class_work(&mut pf);
        assert!(class_bound(&pf, t0, ca, 55) == Some(1));
        assert!(class_bound(&pf, t1, ca, 55) == Some(1));
        for &ddl in [
            "SAVEPOINT sp; INSERT INTO t_1 VALUES(2, 7, 8); ROLLBACK TO sp",
            "DROP TABLE t_41",
            "ALTER TABLE t_41 ADD COLUMN c INT",
        ]
        .iter()
        {
            let _ = db.exec(&format!("BEGIN; {ddl}"))?;
            assert!(matches!(db.session.facts.current, ClassWork::Unavailable));
            let _ = db.exec("ROLLBACK")?;
            assert!(matches!(db.session.facts.current, ClassWork::Same));
        }
        Ok(())
    }
}

#[test]
fn empty_and_all_null_integer_columns_stay_classcounts_zero_until_first_integer() -> TestResult {
    assert_eq!(std::mem::size_of::<ClassCounts>() as u64, 32);
    let mut d = ClassDelta {
        entries: [0; 4],
        len: 0,
    };
    assert!(!class_delta_record(
        &mut d,
        &ClassCounts::Zero,
        0,
        7,
        ClassDeltaDir::Sub
    ));
    assert!(class_delta_record(
        &mut d,
        &ClassCounts::Zero,
        0,
        7,
        ClassDeltaDir::Add
    ));
    assert!(class_delta_record(
        &mut d,
        &ClassCounts::Zero,
        0,
        7,
        ClassDeltaDir::Sub
    ));
    assert_eq!(d.len, 0);
    let mut dec: ClassCounts = ClassCounts::Zero;
    class_counts_dec(&mut dec, 0);
    assert!(matches!(dec, ClassCounts::Unavailable));
    {
        let _fs = MemRoot::new();

        {
            let setup = Database::open_writer("/zero.db", "")?;
            let mut setup_scope = Scoped::new(setup, Database::close);
            let setup = &mut *setup_scope;
            let _ = setup.exec("BEGIN")?;
            for i in 0u64..40 {
                let _ = setup.exec(&format!(
                    "CREATE TABLE e_{i}(id INTEGER PRIMARY KEY, a INT, b INT)"
                ))?;
            }
            let _ =
                setup.exec("INSERT INTO e_1 VALUES(1,NULL,NULL),(2,NULL,NULL),(3,NULL,NULL)")?;
            let _ =
                setup.exec("INSERT INTO e_2 VALUES(1,10,NULL),(2,10,NULL),(3,11,99),(4,10,99)")?;
            let _ = setup.exec("COMMIT")?;
        }
        let before = heap_bytes();
        let db = Database::open_writer("/zero.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // 78 unallocated 32 KiB histograms save ~2.5 MiB on open (only e_2's 2 allocate).
        assert!(heap_bytes() - before < 2_000_000);
        let (t0, t1, t2) = (TableId { raw: 0 }, TableId { raw: 1 }, TableId { raw: 2 });
        let (ca, cb) = (ColumnId { raw: 1 }, ColumnId { raw: 2 });
        for i in 0u64..4 {
            assert!(matches!(
                db.session.facts.committed[i as usize].state,
                ClassCounts::Zero
            ));
        }
        for i in 4u64..6 {
            assert!(matches!(
                db.session.facts.committed[i as usize].state,
                ClassCounts::Ready(_)
            ));
        }
        assert!(class_bound(&db.session.facts, t0, ca, 42) == Some(0));
        assert!(class_bound(&db.session.facts, t1, cb, 0) == Some(0));
        assert!(class_bound(&db.session.facts, t2, ca, 10) == Some(3));
        assert!(class_bound(&db.session.facts, t2, ca, 11) == Some(1));
        assert!(class_bound(&db.session.facts, t2, cb, 99) == Some(2));
        // NULL commit, cancelled delta, and rolled-back insert keep e_0.a as .Zero.
        let _ = db.exec("INSERT INTO e_0 VALUES(1, NULL, NULL)")?;
        assert!(matches!(
            db.session.facts.committed[0].state,
            ClassCounts::Zero
        ));
        let _ = db.exec("BEGIN; INSERT INTO e_0 VALUES(2, 42, NULL)")?;
        assert!(matches!(db.session.facts.current, ClassWork::Delta(_)));
        assert!(class_bound(&db.session.facts, t0, ca, 42) == Some(1));
        let _ = db.exec("DELETE FROM e_0 WHERE id = 2; COMMIT")?;
        assert!(matches!(
            db.session.facts.committed[0].state,
            ClassCounts::Zero
        ));
        let _ = db.exec("BEGIN; INSERT INTO e_0 VALUES(2, 42, NULL); ROLLBACK")?;
        assert!(matches!(
            db.session.facts.committed[0].state,
            ClassCounts::Zero
        ));
        // Committing an integer promotes only that column; TEXT retires directly.
        let _ = db.exec("INSERT INTO e_0 VALUES(2, 42, NULL)")?;
        assert!(matches!(
            db.session.facts.committed[0].state,
            ClassCounts::Ready(_)
        ));
        assert!(matches!(
            db.session.facts.committed[1].state,
            ClassCounts::Zero
        ));
        assert!(class_bound(&db.session.facts, t0, ca, 42) == Some(1));
        let _ = db.exec("INSERT INTO e_0 VALUES(3, NULL, 'txt')")?;
        assert!(matches!(
            db.session.facts.committed[1].state,
            ClassCounts::Unavailable
        ));
        assert!(class_bound(&db.session.facts, t0, cb, 0).is_none());
        Ok(())
    }
}
