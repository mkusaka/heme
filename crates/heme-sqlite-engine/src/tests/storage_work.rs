use super::*;

pub fn pressure_limits() -> WorkLimits {
    WorkLimits {
        flat_keys: 8,
        hot_versions: 8,
        claim_blocks: 4,
        meta_tiles: 4,
    }
}

#[test]
fn workspace_colliding_flat_keys_64_bit_values_and_the_ninth_key_migration_have_one_ordered_authority()
-> TestResult {
    let tmp = TempDir::with_prefix("w1-flat")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let w = workspace_new(ScratchPolicy::Directory(tmp.path().to_string()));
    let mut w_scope = Scoped::new(w, close_workspace);
    let w = &mut *w_scope;
    w.limits = pressure_limits();
    let mut d = empty_directory(DirectoryKind::Heads);
    for i in 0u64..8 {
        let id = pg((1 + 16 * i) as u32);
        set_entry(
            w,
            &mut d,
            id,
            Some(Entry::Head(VersionId {
                raw: 0x1_0000_0000 + i,
            })),
        )?;
    }
    set_entry(w, &mut d, pg(17), None)?;
    assert!(
        matches!(flat_get(&w.heads, pg(17)), None)
            && flat_get(&w.heads, pg(113)) == Some(0x1_0000_0007)
    );
    set_entry(w, &mut d, pg(17), Some(Entry::Head(VersionId { raw: 71 })))?;
    set_entry(w, &mut d, pg(1), Some(Entry::Head(VersionId { raw: 91 })))?;
    assert!(matches!(d.mode, DirMode::Flat) && d.count == 8 && matches!(w.meta_file, None));
    set_entry(
        w,
        &mut d,
        pg(0x8000_0001),
        Some(Entry::Head(VersionId { raw: 8 })),
    )?;
    assert!(matches!(d.mode, DirMode::Tiled(_)) && d.count == 9 && w.heads.slots.is_empty());
    let Some(Entry::Head(v)) = lookup_entry(w, d, pg(113))? else {
        return Err(Error::Corrupt.into());
    };
    assert_eq!(v.raw, 0x1_0000_0007);
    order_dir(w, d)?;
    let mut it = scan_dir(d);
    for &id in [1u32, 17, 33, 49, 65, 81, 97, 113, 0x8000_0001].iter() {
        let Some(e) = next_entry(w, d, &mut it)? else {
            return Err(Error::Corrupt.into());
        };
        assert!(e.0 == pg(id) && matches!(e.1, Entry::Head(_)));
    }
    assert!(matches!(next_entry(w, d, &mut it)?, None));
    drop_dir(w, &mut d)?;
    assert!(matches!(d.mode, DirMode::Flat) && d.count == 0);
    Ok(())
}

#[test]
fn workspace_claims_stay_in_place_through_group_512_then_reject_a_duplicate_after_cold_eviction()
-> TestResult {
    let tmp = TempDir::with_prefix("w1-claims")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let w = workspace_new(ScratchPolicy::Directory(tmp.path().to_string()));
    let mut w_scope = Scoped::new(w, close_workspace);
    let w = &mut *w_scope;
    let mut c = Claims { count: 0 };
    for i in 0u64..512 {
        claim(w, &mut c, pg((1 + 32768 * i) as u32))?;
    }
    claim(w, &mut c, pg(32768))?;
    assert!(c.count == 513 && w.bits.blocks.len() == 512 && w.meta.bytes.is_empty());
    assert!(w.bits.blocks[0][0] == 1 && w.bits.blocks[0][511] == 0x8000_0000_0000_0000);
    assert!(
        (match 'try_1: {
            match claim(w, &mut c, pg(1)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(c.count == 513 && matches!(w.meta_file, None));
    w.limits.meta_tiles = 4;
    for i in 512u64..519 {
        claim(w, &mut c, pg((1 + 32768 * i) as u32))?;
    }
    assert!(matches!(w.bits.chunks[512], ClaimPart::Cold(_)) && w.bits.blocks.len() == 512);
    assert!(matches!(w.meta_file, Some(_)) && w.meta.bytes.len() <= 4);
    assert!(
        (match 'try_2: {
            match claim(w, &mut c, pg(16777217)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert_eq!(c.count, 520);
    finish_claims(w, &mut c)?;
    assert!(w.bits.blocks.is_empty() && w.bits.chunks.is_empty());
    Ok(())
}

#[test]
fn workspace_metadata_survives_replacement_and_a_recycled_block_cannot_resurrect_an_old_word()
-> TestResult {
    let tmp = TempDir::with_prefix("w1-meta")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let w = workspace_new(ScratchPolicy::Directory(tmp.path().to_string()));
    let mut w_scope = Scoped::new(w, close_workspace);
    let w = &mut *w_scope;
    w.limits = pressure_limits();
    let first = alloc_block(w, MetaKind::Bits)?;
    let k = load_block(w, first, MetaKind::Bits)?;
    store_u32_le(&mut w.meta.bytes[k.raw as usize], 4092, 0x10000007);
    for i in 0u64..8 {
        let _ = alloc_block(w, MetaKind::Radix)?;
    }
    let back = load_block(w, first, MetaKind::Bits)?;
    assert_eq!(le32(&w.meta.bytes[back.raw as usize], 4092)?, 0x10000007);
    free_block(w, first)?;
    let fresh = alloc_block(w, MetaKind::Versions)?;
    assert!(first == fresh);
    let clean = load_block(w, fresh, MetaKind::Versions)?;
    assert_eq!(le32(&w.meta.bytes[clean.raw as usize], 4092)?, 0);
    Ok(())
}

#[test]
fn workspace_private_bodies_verify_physical_and_page_ids_reuse_the_spare_and_reject_changed_bytes()
-> TestResult {
    let tmp = TempDir::with_prefix("w1-body")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let w = workspace_new(ScratchPolicy::Directory(tmp.path().to_string()));
    let mut w_scope = Scoped::new(w, close_workspace);
    let w = &mut *w_scope;
    let mut b = Bytes::new();
    let id = spill_body(w, None, pg(7), &FIXTURE_BASIC[..512])?;
    assert!(id.raw == 1 && w.body_high == 1);
    let Some(viewer) = w.bodies else {
        return Err(Error::Io.into());
    };
    let f = viewer;
    let r = fd_io(f.read, |fd| read_exact(fd, 0, 544, &mut b));
    assert!(matches!(r, Ok(_)) && le32(&b, 0)? == 6 && le32(&b, 4)? == 512);
    assert!(le32(&b, 8)? == 1 && le32(&b, 16)? == 7);
    assert!(&b[32..544] == &FIXTURE_BASIC[..512]);
    let sums = wal_cksum(&b[..24], 0, 0, false);
    let check = wal_cksum(&b[32..544], sums.0, sums.1, false);
    assert!(le32(&b, 24)? == check.0 && le32(&b, 28)? == check.1);
    let same = spill_body(w, Some(id), pg(9), &FIXTURE_BASIC[512..1024])?;
    assert!(same == id && w.body_high == 1);
    assert!(
        (match 'try_3: {
            match read_body(w, id, pg(7), 512, &mut b) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Io),
        })
    );
    read_body(w, id, pg(9), 512, &mut b)?;
    assert!(&b == &FIXTURE_BASIC[512..1024]);
    let put = fd_io(f.write, |fd| write_exact(fd, 32, b"\xff"));
    assert!(matches!(put, Ok(_)));
    assert!(
        (match 'try_4: {
            match read_body(w, id, pg(9), 512, &mut b) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Io),
        })
    );
    Ok(())
}

#[test]
fn workspace_spool_is_unlinked_independent_and_reused_until_teardown() -> TestResult {
    let tmp = TempDir::with_prefix("w1-spool")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let w = workspace_new(ScratchPolicy::Directory(dir.to_string()));
    let mut w_scope = Scoped::new(w, close_workspace);
    let w = &mut *w_scope;
    assert!(
        matches!(w.spool_file, None) && matches!(w.meta_file, None) && matches!(w.bodies, None)
    );
    ensure_private(w, ScratchRole::Spool)?;
    let Some(first) = w.spool_file else {
        return Err(Error::Io.into());
    };
    let f = first;
    ensure_private(w, ScratchRole::Bodies)?;
    ensure_private(w, ScratchRole::Spool)?;
    let Some(current) = w.spool_file else {
        return Err(Error::Io.into());
    };
    let Some(body) = w.bodies else {
        return Err(Error::Io.into());
    };
    assert!(current.id == f.id && current.read == f.read && current.write == f.write);
    assert!(current.id != body.id && current.read >= 0 && current.write >= 0);
    assert_eq!(fs::list(dir)?.len() as u64, 0);
    Ok(())
}

#[test]
fn workspace_pressure_charges_distinct_claim_groups_not_the_largest_page_number() -> TestResult {
    {
        let _fs = MemRoot::new();

        let w = workspace_new(ScratchPolicy::Directory("/".to_string()));
        let mut w_scope = Scoped::new(w, close_workspace);
        let w = &mut *w_scope;
        w.limits = pressure_limits();
        let mut c = Claims { count: 0 };
        for &n in [99u32, 80, 0, 4].iter() {
            claim(w, &mut c, pg(1 + n * 32768))?;
        }
        assert!(matches!(w.meta_file, None) && w.meta.tags.is_empty() && w.bits.blocks.len() == 4);
        assert!(
            matches!(w.bits.chunks[99], ClaimPart::Hot(_))
                && matches!(w.bits.chunks[80], ClaimPart::Hot(_))
        );
        claim(w, &mut c, pg(32769))?;
        assert!(c.count == 5 && matches!(w.bits.chunks[1], ClaimPart::Cold(_)));
        assert!(
            (match 'try_5: {
                match claim(w, &mut c, pg(0xffff_ffff)) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        finish_claims(w, &mut c)?;
        assert!(c.count == 0 && w.bits.chunks.is_empty() && w.bits.blocks.is_empty());
        Ok(())
    }
}

#[test]
fn workspace_pressure_tiled_scans_require_no_key_mirror_recycle_subtrees_and_preserve_order_after_faults()
-> TestResult {
    let dir = TempDir::with_prefix("w1-radix")?;
    let mut dir_scope = Scoped::new(dir, TempDir::close_quiet);
    let dir = &mut *dir_scope;
    let w = workspace_new(ScratchPolicy::Directory(dir.path().to_string()));
    let mut w_scope = Scoped::new(w, close_workspace);
    let w = &mut *w_scope;
    w.limits = pressure_limits();
    let mut d = empty_directory(DirectoryKind::Frames);
    let keys: &[u32] = &[
        1,
        15,
        511,
        512,
        513,
        262143,
        262144,
        263000,
        134217728,
        134217729,
        0x8000_0000,
        0xffff_fffe,
    ];
    let mut high = 0u64;
    for round in 0u64..2 {
        for j in 0..keys.len() as u64 {
            let k = keys[(keys.len() as u64 - j - 1) as usize];
            set_entry(w, &mut d, pg(k), Some(Entry::Frame(WalFrame { raw: k })))?;
        }
        assert!(
            d.count == keys.len() as u64
                && matches!(d.mode, DirMode::Tiled(_))
                && w.source.slots.is_empty()
        );
        if round == 0 {
            high = w.meta.high;
        } else {
            assert_eq!(w.meta.high, high);
        }
        order_dir(w, d)?;
        assert_eq!(w.source.ordered.len() as u64, 0);
        for _ in 0u64..2 {
            let mut it = scan_dir(d);
            for &k in keys.iter() {
                let Some((id, Entry::Frame(frame))) = next_entry(w, d, &mut it)? else {
                    return Err(Error::Corrupt.into());
                };
                assert!(id == pg(k) && frame.raw == k);
            }
            assert!(matches!(next_entry(w, d, &mut it)?, None));
        }
        for &k in keys.iter() {
            set_entry(w, &mut d, pg(k), None)?;
            assert!(matches!(lookup_entry(w, d, pg(k))?, None));
        }
        assert!(d.count == 0 && matches!(d.mode, DirMode::Flat));
    }
    Ok(())
}

#[test]
fn workspace_pressure_a_read_only_cap_allows_updates_but_refuses_a_new_key_without_touching_the_source()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let w = workspace_new(ScratchPolicy::ReadOnly);
        let mut w_scope = Scoped::new(w, close_workspace);
        let w = &mut *w_scope;
        w.limits = pressure_limits();
        let mut d = empty_directory(DirectoryKind::Frames);
        for j in 1u64..9 {
            set_entry(
                w,
                &mut d,
                pg(j as u32),
                Some(Entry::Frame(WalFrame { raw: 1 })),
            )?;
        }
        set_entry(w, &mut d, pg(1), Some(Entry::Frame(WalFrame { raw: 17 })))?;
        assert!(
            (match 'try_6: {
                match set_entry(w, &mut d, pg(9), Some(Entry::Frame(WalFrame { raw: 18 }))) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::ResourceLimit),
            })
        );
        assert!(
            flat_get(&w.source, pg(1)) == Some(17) && matches!(flat_get(&w.source, pg(9)), None)
        );
        assert!(d.count == 8 && matches!(d.mode, DirMode::Flat) && matches!(w.meta_file, None));
        assert!(
            (match 'try_7: {
                match set_entry(w, &mut d, pg(1), Some(Entry::UndoOffset(23))) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        assert!(
            (match 'try_8: {
                match set_entry(w, &mut d, pg(0xffff_ffff), None) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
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
fn workspace_pressure_fresh_tiles_are_dirty_verified_reloads_stay_clean_and_recycling_twice_fails()
-> TestResult {
    let dir = TempDir::with_prefix("w1-tiles")?;
    let mut dir_scope = Scoped::new(dir, TempDir::close_quiet);
    let dir = &mut *dir_scope;
    let w = workspace_new(ScratchPolicy::Directory(dir.path().to_string()));
    let mut w_scope = Scoped::new(w, close_workspace);
    let w = &mut *w_scope;
    w.limits.meta_tiles = 2;
    let one = alloc_block(w, MetaKind::Bits)?;
    let slot = load_block(w, one, MetaKind::Bits)?;
    let Some(fresh) = w.meta.tags[slot.raw as usize] else {
        return Err(Error::Corrupt.into());
    };
    assert!(matches!(fresh.state, Residency::Modified));
    store_u64_le(&mut w.meta.bytes[slot.raw as usize], 0, 77);
    let two = alloc_block(w, MetaKind::Radix)?;
    let three = alloc_block(w, MetaKind::Versions)?;
    let at = load_block(w, one, MetaKind::Bits)?;
    let Some(prior) = w.meta.tags[at.raw as usize] else {
        return Err(Error::Corrupt.into());
    };
    assert!(
        matches!(prior.state, Residency::Clean)
            && load_u64_le(&w.meta.bytes[at.raw as usize], 0) == 77
    );
    free_block(w, two)?;
    free_block(w, three)?;
    assert!(
        (match 'try_9: {
            match free_block(w, two) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(alloc_block(w, MetaKind::Bits)? == three);
    assert!(alloc_block(w, MetaKind::Bits)? == two);
    Ok(())
}

#[test]
fn workspace_a_damaged_metadata_victim_fails_closed_without_installing_a_tag() -> TestResult {
    let dir = TempDir::with_prefix("w1-verified")?;
    let mut dir_scope = Scoped::new(dir, TempDir::close_quiet);
    let dir = &mut *dir_scope;
    let w = workspace_new(ScratchPolicy::Directory(dir.path().to_string()));
    let mut w_scope = Scoped::new(w, close_workspace);
    let w = &mut *w_scope;
    w.limits.meta_tiles = 1;
    let id = alloc_block(w, MetaKind::Bits)?;
    let other = alloc_block(w, MetaKind::Radix)?;
    let Some(f) = w.meta_file else {
        return Err(Error::Io.into());
    };
    let result = fd_io(f.write, |fd| write_exact(fd, 4097, b"\x7f"));
    assert!(matches!(result, Ok(_)));
    assert!(
        (match 'try_10: {
            let _ = match load_block(w, id, MetaKind::Bits) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Io),
        })
    );
    assert!(matches!(w.meta.tags[0], None));
    let again = load_block(w, other, MetaKind::Radix)?;
    assert!(again.raw == 0 && (&w.meta.bytes[0])[0] == 0);
    Ok(())
}
