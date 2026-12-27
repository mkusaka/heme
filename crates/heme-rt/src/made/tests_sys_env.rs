//! Translated from `std.tests.sys_env`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/env_tests.blood
#[test]
#[cfg(test)]
fn envcase_host_matches_the_current_os() {
    rt::testing::check(|| {
        let want: EnvCase = { EnvCase::Exact };
        assert!(rt::EnvCase::host() == want);
        assert!(rt::EnvMap::empty().case_mode() == want);
        let host_map: EnvMap = rt::EnvMap::from(&[(Str::lit("PATH"), Str::lit("/usr/bin"))])?;
        assert!(host_map.case_mode() == want);
        assert!(host_map.get("PATH") == Some(Str::lit("/usr/bin")));
        Ok(())
    });
}

// std/sys/env_tests.blood
#[test]
#[cfg(test)]
fn envmap_distinguishes_unset_from_empty_and_applies_first_wins_lookup() {
    rt::testing::check(|| {
        let m: EnvMap = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[
                (Str::lit("EMPTY"), Str::new()),
                (Str::lit("DUP"), Str::lit("first")),
                (Str::lit("OTHER"), Str::lit("ok")),
                (Str::lit("DUP"), Str::lit("second")),
                (Str::lit("dup"), Str::lit("lower")),
            ],
        )?;
        assert_eq!(m.len(), 5);
        assert!(!m.is_empty());
        assert!(matches!(m.get("MISSING"), None));
        assert!(m.get("EMPTY") == Some(Str::new()));
        assert!(m.get("DUP") == Some(Str::lit("first")));
        assert!(m.get("dup") == Some(Str::lit("lower")));
        assert!(matches!(m.get(""), None));
        assert!(matches!(m.get("DUP=first"), None));
        assert!(matches!(m.get("DU\0P"), None));
        assert!(matches!(m.get_bytes(""), None));
        assert!(matches!(m.get_bytes("DUP=x"), None));
        assert!(matches!(m.get_bytes("DU\0P"), None));
        let folded: EnvMap = rt::EnvMap::from_in(
            EnvCase::AsciiFold,
            &[
                (Str::lit("Path"), Str::lit("/first")),
                (Str::lit("OTHER"), Str::lit("keep")),
                (Str::lit("PATH"), Str::lit("/second")),
                (Str::lit("path"), Str::lit("/third")),
            ],
        )?;
        assert!(folded.get("PATH") == Some(Str::lit("/first")));
        assert!(folded.get("path") == Some(Str::lit("/first")));
        assert!(folded.get("PaTh") == Some(Str::lit("/first")));
        Ok(())
    });
}

// std/sys/env_tests.blood
#[test]
#[cfg(test)]
fn envmap_set_preserves_first_slot_and_set_unset_purge_all_matching_duplicates() {
    rt::testing::check(|| {
        let m: EnvMap = rt::EnvMap::from_in(
            EnvCase::AsciiFold,
            &[
                (Str::lit("Path"), Str::lit("/a")),
                (Str::lit("MID"), Str::lit("1")),
                (Str::lit("PATH"), Str::lit("/b")),
                (Str::lit("TAIL"), Str::lit("2")),
                (Str::lit("path"), Str::lit("/c")),
            ],
        )?;
        let updated: EnvMap = m.set("PATH", "/new")?;
        assert_eq!(updated.len(), 3);
        assert!(updated.get("path") == Some(Str::lit("/new")));
        let rows: Vec<EnvEntryBytes> = updated.entries_bytes();
        assert_eq!(&*bytes_to_str(&rows[0].key)?, "PATH");
        assert_eq!(&*bytes_to_str(&rows[0].value)?, "/new");
        assert_eq!(&*bytes_to_str(&rows[1].key)?, "MID");
        assert_eq!(&*bytes_to_str(&rows[2].key)?, "TAIL");
        let duped: EnvMap = rt::EnvMap::from_in(
            EnvCase::AsciiFold,
            &[
                (Str::lit("Path"), Str::lit("/a")),
                (Str::lit("KEEP"), Str::lit("yes")),
                (Str::lit("PATH"), Str::lit("/b")),
            ],
        )?;
        let cleared: EnvMap = duped
            .unset("path")
            .unset("")
            .unset("KEEP=yes")
            .unset("KE\0EP");
        assert_eq!(cleared.len(), 1);
        assert!(matches!(cleared.get("Path"), None));
        assert!(matches!(cleared.get("PATH"), None));
        assert!(cleared.get("KEEP") == Some(Str::lit("yes")));
        // Exact mode keeps distinct ASCII cases and appends new keys.
        // Exact mode keeps distinct ASCII cases and appends new keys.
        let exact: EnvMap = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[
                (Str::lit("FOO"), Str::lit("1")),
                (Str::lit("foo"), Str::lit("2")),
            ],
        )?
        .unset("FOO")
        .set("BAR", "3")?;
        assert_eq!(exact.len(), 2);
        assert!(matches!(exact.get("FOO"), None));
        assert!(exact.get("foo") == Some(Str::lit("2")));
        assert!(exact.get("BAR") == Some(Str::lit("3")));
        // Non-ASCII UTF-8 bytes are not folded in AsciiFold mode.
        // Non-ASCII UTF-8 bytes are not folded in AsciiFold mode.
        let uni: EnvMap = rt::EnvMap::from_in(
            EnvCase::AsciiFold,
            &[
                (Str::lit("CAFÉ"), Str::lit("upper")),
                (Str::lit("café"), Str::lit("lower")),
            ],
        )?;
        assert!(uni.get("CAFÉ") == Some(Str::lit("upper")));
        assert!(uni.get("café") == Some(Str::lit("lower")));
        assert!(uni.get("cafÉ") == Some(Str::lit("upper")));
        Ok(())
    });
}

// std/sys/env_tests.blood
#[test]
#[cfg(test)]
fn envmap_and_envpatch_reject_empty_equals_and_nul_bytes_with_exact_offsets() {
    rt::testing::check(|| {
        assert!(rt::sys::env_tests::set_err("", "v") == Some(0));
        assert!(rt::sys::env_tests::set_err("=A", "v") == Some(0));
        assert!(rt::sys::env_tests::set_err("A=B", "v") == Some(1));
        assert!(rt::sys::env_tests::set_err("AB\0C", "v") == Some(2));
        assert!(rt::sys::env_tests::set_err("A", "\0") == Some(0));
        assert!(rt::sys::env_tests::set_err("A", "xy\0z") == Some(2));
        assert!(rt::sys::env_tests::patch_set_err("", "v") == Some(0));
        assert!(rt::sys::env_tests::patch_set_err("K=V", "v") == Some(1));
        assert!(rt::sys::env_tests::patch_set_err("K\0", "v") == Some(1));
        assert!(rt::sys::env_tests::patch_set_err("K", "a\0b") == Some(1));
        assert!(rt::sys::env_tests::set_bytes_err(&[], &[65]) == Some(0));
        assert!(rt::sys::env_tests::set_bytes_err(&[65, 61], &[66]) == Some(1));
        assert!(rt::sys::env_tests::set_bytes_err(&[65, 0], &[66]) == Some(1));
        assert!(rt::sys::env_tests::set_bytes_err(&[65], &[66, 0, 67]) == Some(1));
        let bad_entries: Vec<EnvEntryBytes> = vec![
            EnvEntryBytes {
                key: rt::sys::env_tests::make_str_bytes("OK"),
                value: rt::sys::env_tests::make_str_bytes("1"),
            },
            EnvEntryBytes {
                key: rt::sys::env_tests::make_str_bytes("BAD=KEY"),
                value: rt::sys::env_tests::make_str_bytes("2"),
            },
        ];
        let bad_at: Option<u64> = match 'try_1: {
            let _ = match rt::EnvMap::from_entries_in(EnvCase::Exact, bad_entries) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => Some(at),
        };
        assert!(bad_at == Some(3));
        Ok(())
    });
}

// std/sys/env_tests.blood
#[test]
#[cfg(test)]
fn envmap_raw_bytes_stay_lossless_while_get_returns_none_on_invalid_utf_8() {
    rt::testing::check(|| {
        let raw: [u8; 3] = [0xff, 0x61, 0xfe];
        let entries: Vec<EnvEntryBytes> = vec![EnvEntryBytes {
            key: rt::sys::env_tests::make_str_bytes("RAW"),
            value: rt::sys::env_tests::make_bytes(&raw),
        }];
        let m: EnvMap = rt::EnvMap::from_entries_in(EnvCase::Exact, entries)?
            .set_bytes(&[66, 73, 78], &[0x80, 0x81])?;
        assert!(matches!(m.get("RAW"), None));
        assert!(matches!(m.get("BIN"), None));
        assert!(rt::sys::env_tests::opt_bytes_eq(&m.get_bytes("RAW"), &raw));
        assert!(rt::sys::env_tests::opt_bytes_eq(
            &m.get_bytes("BIN"),
            &[0x80, 0x81]
        ));
        Ok(())
    });
}

// std/sys/env_tests.blood
#[test]
#[cfg(test)]
fn envpatch_apply_semantics_and_childenv_variants() {
    rt::testing::check(|| {
        let p: EnvPatch = rt::EnvPatch::new();
        assert!(p.is_empty());
        assert_eq!(p.len(), 0);
        let patch: EnvPatch = p
            .unset("")
            .unset("BAD=1")
            .unset("BAD\0")
            .set("CC", "clang")?
            .set("TMP", "gone")?
            .unset("tmp")
            .unset("REBORN")
            .set("REBORN", "yes")?
            .set_bytes(&[82], &[0xff])?
            .unset_all(&[Str::lit("DROP_A"), Str::lit("DROP_B"), Str::lit("NO=OP")]);
        assert_eq!(patch.len(), 8);
        let base: EnvMap = rt::EnvMap::from_in(
            EnvCase::AsciiFold,
            &[
                (Str::lit("KEEP"), Str::lit("stay")),
                (Str::lit("cc"), Str::lit("gcc")),
                (Str::lit("TMP"), Str::lit("old")),
                (Str::lit("reborn"), Str::lit("no")),
                (Str::lit("drop_a"), Str::lit("1")),
                (Str::lit("DROP_A"), Str::lit("2")),
                (Str::lit("DROP_B"), Str::lit("3")),
            ],
        )?;
        let out: EnvMap = base.apply(&patch);
        assert!(out.get("KEEP") == Some(Str::lit("stay")));
        assert!(out.get("CC") == Some(Str::lit("clang")));
        assert!(matches!(out.get("TMP"), None));
        assert!(out.get("REBORN") == Some(Str::lit("yes")));
        assert!(matches!(out.get("DROP_A"), None));
        assert!(matches!(out.get("DROP_B"), None));
        assert!(matches!(out.get("R"), None));
        assert!(rt::sys::env_tests::opt_bytes_eq(
            &out.get_bytes("R"),
            &[0xff]
        ));
        assert_eq!(out.len(), 4);
        let cleared: ChildEnv = rt::ChildEnv::clear();
        assert!(cleared == ChildEnv::Exact(rt::EnvMap::empty()));
        let inherit: ChildEnv = ChildEnv::Inherit;
        let with_patch: ChildEnv = ChildEnv::InheritWith(patch);
        assert!(matches!(inherit, ChildEnv::Inherit));
        assert!(matches!(with_patch, ChildEnv::InheritWith(..)));
        Ok(())
    });
}

// std/sys/env_tests.blood
#[test]
#[cfg(test)]
fn envmap_edge_cases_shadowing_equals_in_value_nul_values_bulk_offsets_and_eq() {
    rt::testing::check(|| {
        // Invalid UTF-8 first entry returns None from get without falling through to a later valid duplicate.
        // Invalid UTF-8 first entry returns None from get without falling through to a later valid duplicate.
        let shadowed: EnvMap = rt::EnvMap::from_entries_in(
            EnvCase::Exact,
            vec![
                EnvEntryBytes {
                    key: rt::sys::env_tests::make_str_bytes("DUP"),
                    value: rt::sys::env_tests::make_bytes(&[0xff]),
                },
                EnvEntryBytes {
                    key: rt::sys::env_tests::make_str_bytes("DUP"),
                    value: rt::sys::env_tests::make_str_bytes("later"),
                },
                EnvEntryBytes {
                    key: rt::sys::env_tests::make_str_bytes("EQ"),
                    value: rt::sys::env_tests::make_str_bytes("a=b=c"),
                },
            ],
        )?;
        assert!(matches!(shadowed.get("DUP"), None));
        assert!(rt::sys::env_tests::opt_bytes_eq(
            &shadowed.get_bytes("DUP"),
            &[0xff]
        ));
        assert!(shadowed.get("EQ") == Some(Str::lit("a=b=c")));
        // NUL byte inside value in from_entries_in.
        // NUL byte inside value in from_entries_in.
        let nul_val_at: Option<u64> = match 'try_1: {
            let _ = match rt::EnvMap::from_entries_in(
                EnvCase::Exact,
                vec![EnvEntryBytes {
                    key: rt::sys::env_tests::make_str_bytes("K"),
                    value: rt::sys::env_tests::make_bytes(&[65, 0, 66]),
                }],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => Some(at),
        };
        assert!(nul_val_at == Some(1));
        // from_in and EnvPatch.set_bytes offsets.
        // from_in and EnvPatch.set_bytes offsets.
        let from_at: Option<u64> = match 'try_2: {
            let _ = match rt::EnvMap::from_in(
                EnvCase::Exact,
                &[
                    (Str::lit("OK"), Str::lit("1")),
                    (Str::lit("NO=PE"), Str::lit("2")),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => Some(at),
        };
        assert!(from_at == Some(2));
        let pbytes_at: Option<u64> = match 'try_3: {
            let _ = match rt::EnvPatch::new().set_bytes(&[65], &[0]) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => Some(at),
        };
        assert!(pbytes_at == Some(0));
        // Structural equality across non-empty EnvMap and EnvPatch (including Set vs Unset).
        // Structural equality across non-empty EnvMap and EnvPatch (including Set vs Unset).
        let m1: EnvMap = rt::EnvMap::from_in(EnvCase::Exact, &[(Str::lit("A"), Str::lit("1"))])?;
        let m2: EnvMap = rt::EnvMap::from_in(EnvCase::Exact, &[(Str::lit("A"), Str::lit("1"))])?;
        let m3: EnvMap =
            rt::EnvMap::from_in(EnvCase::AsciiFold, &[(Str::lit("A"), Str::lit("1"))])?;
        assert!(m1 == m2 && m1 != m3);
        let ps1: EnvPatch = rt::EnvPatch::new().set("A", "1")?;
        let ps2: EnvPatch = rt::EnvPatch::new().set("A", "1")?;
        let pu: EnvPatch = rt::EnvPatch::new().unset("A");
        assert!(ps1 == ps2 && ps1 != pu);
        Ok(())
    });
}

// std/sys/env_tests.blood
#[test]
#[cfg(test)]
fn env_empty_env_fixed_env_overlay_derived_helpers_and_env_test_set_bytes() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::env::Empty::provide();

            assert!(matches!(rt::sys::env::var("PATH"), None));
            assert!(matches!(rt::sys::env::var_bytes("PATH"), None));
            assert!(rt::sys::env::vars_bytes().is_empty());
            assert!(rt::sys::env::vars().is_empty());
            assert!(matches!(rt::sys::env::arg(0), None));
            assert!(matches!(rt::sys::env::arg_bytes(0), None));
            assert_eq!(&*rt::sys::env::hostname()?, "");
        }
        let fixed: EnvMap = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[
                (Str::lit("OK"), Str::lit("val")),
                (Str::lit("EMPTY"), Str::new()),
            ],
        )?
        .set_bytes(&[66, 65, 68], &[0xff])?
        .set_bytes(&[0xfe], &[49])?;
        {
            let _layer_3 = rt::sys::env::Fixed::provide(fixed.clone());

            assert!(rt::sys::env::var("OK") == Some(Str::lit("val")));
            assert!(rt::sys::env::var("EMPTY") == Some(Str::new()));
            assert!(matches!(rt::sys::env::var_non_empty("EMPTY"), None));
            assert!(matches!(rt::sys::env::var_non_empty("MISSING"), None));
            assert!(rt::sys::env::var_non_empty("OK") == Some(Str::lit("val")));
            assert!(matches!(rt::sys::env::var("BAD"), None));
            assert!(rt::sys::env_tests::opt_bytes_eq(
                &rt::sys::env::var_bytes("BAD"),
                &[0xff]
            ));
            assert!(rt::sys::env::var_strict("OK")? == Some(Str::lit("val")));
            assert!(rt::sys::env::var_strict("EMPTY")? == Some(Str::new()));
            assert!(matches!(rt::sys::env::var_strict("MISSING")?, None));
            let strict_bad: bool = match 'try_2: {
                let _ = match rt::sys::env::var_strict("BAD") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Malformed { .. }) => true,
            };
            assert!(strict_bad);
            let text_vars: Vec<(Str, Str)> = rt::sys::env::vars();
            assert_eq!(text_vars.len() as u64, 2);
            assert!(text_vars[0].0 == "OK" && text_vars[0].1 == "val");
            assert!(text_vars[1].0 == "EMPTY" && text_vars[1].1 == "");
        }
        {
            let _layer_7 = rt::sys::env::Test::provide();

            rt::sys::env::Test::set("KEEP", "outer");
            rt::sys::env::Test::set("OVER", "outer-v");
            rt::sys::env::Test::set("SHADOW_BAD", "valid");
            rt::sys::env::Test::set("DROP", "bye");
            rt::sys::env::Test::set("BAD=KEY", "ignored");
            rt::sys::env::Test::set_bytes("RAW", &[0x80, 0x81])?;
            let rej: bool = match 'try_4: {
                match rt::sys::env::Test::set_bytes("RAW", &[0x41, 0]) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Malformed { at }) => at == 1,
            };
            assert!(rej);
            assert!(rt::sys::env::var("KEEP") == Some(Str::lit("outer")));
            assert!(rt::sys::env_tests::opt_bytes_eq(
                &rt::sys::env::var_bytes("RAW"),
                &[0x80, 0x81]
            ));
            rt::sys::env::Test::push_arg("arg0");
            rt::sys::env::Test::set_hostname("outer-host");
            let p1: EnvPatch = rt::EnvPatch::new()
                .set("OVER", "mid")?
                .set_bytes(b"SHADOW_BAD", &[0xff])?
                .unset("DROP");
            let p2: EnvPatch = rt::EnvPatch::new().set("OVER", "inner")?.set("NEW", "1")?;
            {
                let _layer_6 = rt::sys::env::Overlay::provide(p1.clone());

                {
                    let _layer_5 = rt::sys::env::Overlay::provide(p2.clone());

                    assert!(rt::sys::env::var("KEEP") == Some(Str::lit("outer")));
                    assert!(rt::sys::env::var("OVER") == Some(Str::lit("inner")));
                    assert!(rt::sys::env::var("NEW") == Some(Str::lit("1")));
                    assert!(matches!(rt::sys::env::var("DROP"), None));
                    assert!(matches!(rt::sys::env::var_bytes("DROP"), None));
                    // Invalid-UTF-8 overlay shadows valid outer value without falling through.
                    // Invalid-UTF-8 overlay shadows valid outer value without falling through.
                    assert!(matches!(rt::sys::env::var("SHADOW_BAD"), None));
                    assert!(rt::sys::env_tests::opt_bytes_eq(
                        &rt::sys::env::var_bytes("SHADOW_BAD"),
                        &[0xff]
                    ));
                    // Invalid names never leak through.
                    // Invalid names never leak through.
                    assert!(matches!(rt::sys::env::var(""), None));
                    assert!(matches!(rt::sys::env::var("KEEP=outer"), None));
                    // Non-var ops delegate via `..`.
                    // Non-var ops delegate via `..`.
                    assert!(rt::sys::env::arg(0) == Some(Str::lit("arg0")));
                    assert_eq!(&*rt::sys::env::hostname()?, "outer-host");
                    // snapshot() and vars_bytes() reflect both overlays.
                    // snapshot() and vars_bytes() reflect both overlays.
                    let snap: EnvMap = rt::sys::env::snapshot();
                    assert!(snap.get("OVER") == Some(Str::lit("inner")));
                    assert!(snap.get("NEW") == Some(Str::lit("1")));
                    assert!(matches!(snap.get("DROP"), None));
                    assert!(rt::sys::env_tests::opt_bytes_eq(
                        &snap.get_bytes("SHADOW_BAD"),
                        &[0xff]
                    ));
                }
            }
            // Outer layer is completely unchanged after overlay exits.
            // Outer layer is completely unchanged after overlay exits.
            assert!(rt::sys::env::var("OVER") == Some(Str::lit("outer-v")));
            assert!(rt::sys::env::var("DROP") == Some(Str::lit("bye")));
            assert!(matches!(rt::sys::env::var("NEW"), None));
            Ok(())
        }
    });
}

// std/sys/env_tests.blood
#[test]
#[cfg(test)]
fn systemenv_and_env_snapshot_var_bytes_and_vars_bytes_expose_valid_split_entries() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::env::Snapshot::provide();

            let p: Option<Str> = rt::sys::env::var("PATH");
            let pb: Option<Bytes> = rt::sys::env::var_bytes("PATH");
            if let Some(pv) = &p {
                assert!(rt::sys::env_tests::opt_bytes_eq(
                    &pb,
                    &pv.as_bytes().to_vec()
                ));
            }
            let entries: Vec<EnvEntryBytes> = rt::sys::env::vars_bytes();
            for e in entries.iter() {
                assert!(!e.key.is_empty());
                for i in 0u64..e.key.len() as u64 {
                    assert!(e.key[i as usize] != b'=');
                }
            }
        }
        {
            let _layer_6 = rt::sys::SystemEnv::provide();

            let p: Option<Str> = rt::sys::env::var("PATH");
            let pb: Option<Bytes> = rt::sys::env::var_bytes("PATH");
            if let Some(pv) = &p {
                assert!(rt::sys::env_tests::opt_bytes_eq(
                    &pb,
                    &pv.as_bytes().to_vec()
                ));
            }
            let entries: Vec<EnvEntryBytes> = rt::sys::env::vars_bytes();
            for e in entries.iter() {
                assert!(!e.key.is_empty());
                for i in 0u64..e.key.len() as u64 {
                    assert!(e.key[i as usize] != b'=');
                }
            }
            Ok(())
        }
    });
}
