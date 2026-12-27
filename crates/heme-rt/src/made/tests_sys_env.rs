//! Translated from `std.tests.sys_env`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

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
