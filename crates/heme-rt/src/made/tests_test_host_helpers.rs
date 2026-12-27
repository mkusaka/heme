//! Translated from `std.tests.test_host_helpers`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/host_helpers_tests.blood
#[test]
#[cfg(test)]
fn process_run_keeps_the_nonzero_output_of_exactly_one_call_to_the_selected_layer() {
    rt::testing::check(|| {
        let _layer_3 = rt::ProcTapeMem::provide();
        let _layer_4 = rt::TapeProcess::provide();

        rt::proc_tape::set_reply(7, "no such object");
        let cmd = rt::sys::command("probe");
        {
            let _layer_1 = rt::sys::process::Test::provide();

            assert!(matches!(rt::sys::process::run(&cmd)?.status, Exit::Code(0)));
        }
        assert_eq!(rt::proc_tape::calls(), 0);
        assert!(
            (match 'try_2: {
                let _ = match rt::sys::process::run(&cmd) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::B(Nonzero { output })) =>
                    matches!(output.status, Exit::Code(7)) && output.stderr == "no such object",
                Err(rt::OneOf2::A(IoError { .. })) => false,
            })
        );
        assert_eq!(rt::proc_tape::calls(), 1);
        assert_eq!(&*rt::proc_tape::last_program(), "probe");
        Ok(())
    });
}

// std/test/host_helpers_tests.blood
#[test]
#[cfg(test)]
fn find_clang_in_honors_blood_cc_probes_path_and_falls_back_to_clang_clang_exe() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::env::Test::provide();
        let _layer_2 = rt::sys::MemFs::provide();

        assert_eq!(&*rt::test::find_clang_in(PathFlavor::Posix), "clang");
        assert_eq!(&*rt::test::find_clang_in(PathFlavor::Windows), "clang.exe");
        rt::sys::fs::make_dir_all("/tools/llvm/bin")?;
        rt::sys::fs::write("/tools/llvm/bin/clang", &vec![1])?;
        rt::sys::env::Test::set("PATH", "/missing:/tools/llvm/bin");
        assert_eq!(
            &*rt::test::find_clang_in(PathFlavor::Posix),
            "/tools/llvm/bin/clang"
        );
        rt::sys::env::Test::set("BLOOD_CC", "/custom/clang-23");
        assert_eq!(
            &*rt::test::find_clang_in(PathFlavor::Posix),
            "/custom/clang-23"
        );
        assert_eq!(
            &*rt::test::find_clang_in(PathFlavor::Windows),
            "/custom/clang-23"
        );
        Ok(())
    });
}

// std/test/host_helpers_tests.blood
#[test]
#[cfg(test)]
fn make_dir_link_in_and_try_make_file_link_in_build_posix_ln_s_and_windows_mklink_commands() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::env::Test::provide();
            let _layer_4 = rt::ProcTapeMem::provide();
            let _layer_5 = rt::TapeProcess::provide();

            rt::test::make_dir_link_in(PathFlavor::Posix, "/tmp/link", "/tmp/real")?;
            assert_eq!(&*rt::proc_tape::last_program(), "ln");
            let posix_args: Vec<Str> = rt::proc_tape::last_args();
            assert!(
                posix_args.len() == 4
                    && posix_args[0] == "-s"
                    && posix_args[1] == "--"
                    && posix_args[2] == "/tmp/real"
                    && posix_args[3] == "/tmp/link"
            );
            // Default Windows shell resolves to C:\Windows\System32\cmd.exe via std.sys.shell_command_for.
            // Default Windows shell resolves to C:\Windows\System32\cmd.exe via std.sys.shell_command_for.
            rt::test::make_dir_link_in(PathFlavor::Windows, "C:\\tmp\\link", "real")?;
            assert_eq!(
                &*rt::proc_tape::last_program(),
                "C:\\Windows\\System32\\cmd.exe"
            );
            assert!(
                matches!(rt::proc_tape::last_raw_win(), Some(j_raw) if j_raw == "/d /s /c \"mklink /J \"C:\\tmp\\link\" \"C:\\tmp\\real\"\"")
            );
            rt::sys::env::Test::set("ComSpec", "D:\\Win\\System32\\cmd.exe");
            assert!(rt::test::try_make_file_link_in(
                PathFlavor::Windows,
                "C:\\tmp/sub/link.txt",
                "target.txt"
            )?);
            assert_eq!(
                &*rt::proc_tape::last_program(),
                "D:\\Win\\System32\\cmd.exe"
            );
            assert!(
                matches!(rt::proc_tape::last_raw_win(), Some(f_raw) if f_raw == "/d /s /c \"mklink \"C:\\tmp\\sub\\link.txt\" \"target.txt\"\"")
            );
            // Reject '!' (registry DelayedExpansion metacharacter) on Windows mklink args.
            // Reject '!' (registry DelayedExpansion metacharacter) on Windows mklink args.
            let bang_refused: bool = match 'try_1: {
                let _ = match rt::test::try_make_file_link_in(
                    PathFlavor::Windows,
                    "C:\\tmp\\a!b",
                    "C:\\tmp\\c",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError {
                    kind: IoKind::Invalid,
                    ..
                }) => true,
                Err(IoError { .. }) => false,
            };
            assert!(bang_refused);
            // Windows ERROR_PRIVILEGE_NOT_HELD returns false cleanly without failing.
            // Windows ERROR_PRIVILEGE_NOT_HELD returns false cleanly without failing.
            rt::proc_tape::set_reply(
                1,
                "You do not have sufficient privilege to perform this operation.\r\n",
            );
            assert!(!rt::test::try_make_file_link_in(
                PathFlavor::Windows,
                "C:\\tmp\\a",
                "C:\\tmp\\b"
            )?);
            // Non-privilege mklink failure still raises IoError.
            // Non-privilege mklink failure still raises IoError.
            rt::proc_tape::set_reply(1, "Cannot create a file when that file already exists.\r\n");
            let failed: bool = match 'try_2: {
                let _ = match rt::test::try_make_file_link_in(
                    PathFlavor::Windows,
                    "C:\\tmp\\a",
                    "C:\\tmp\\b",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError {
                    kind: IoKind::Invalid,
                    ..
                }) => true,
                Err(IoError { .. }) => false,
            };
            assert!(failed);
            Ok(())
        }
    });
}

// std/test/host_helpers_tests.blood
#[test]
#[cfg(test)]
fn posix_dir_and_file_link_commands_emit_before_leading_dash_operands() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::env::Test::provide();
        let _layer_2 = rt::ProcTapeMem::provide();
        let _layer_3 = rt::TapeProcess::provide();

        rt::test::make_dir_link_in(PathFlavor::Posix, "-dir-link", "-dir-target")?;
        assert_eq!(&*rt::proc_tape::last_program(), "ln");
        let dir_args: Vec<Str> = rt::proc_tape::last_args();
        assert!(
            dir_args.len() == 4
                && dir_args[0] == "-s"
                && dir_args[1] == "--"
                && dir_args[2] == "-dir-target"
                && dir_args[3] == "-dir-link"
        );
        assert!(rt::test::try_make_file_link_in(
            PathFlavor::Posix,
            "/tmp/file-link",
            "--target"
        )?);
        assert_eq!(&*rt::proc_tape::last_program(), "ln");
        let file_args: Vec<Str> = rt::proc_tape::last_args();
        assert!(
            file_args.len() == 4
                && file_args[0] == "-s"
                && file_args[1] == "--"
                && file_args[2] == "--target"
                && file_args[3] == "/tmp/file-link"
        );
        assert!(rt::test::try_make_file_link_in(
            PathFlavor::Posix,
            "-file-link",
            "-f"
        )?);
        let both_args: Vec<Str> = rt::proc_tape::last_args();
        assert!(
            both_args.len() == 4
                && both_args[0] == "-s"
                && both_args[1] == "--"
                && both_args[2] == "-f"
                && both_args[3] == "-file-link"
        );
        Ok(())
    });
}

// std/test/host_helpers_tests.blood
#[test]
#[cfg(test)]
fn find_clang_in_probes_windows_vs_18_2026_and_2022_llvm_roots_including_insiders() {
    rt::testing::check(|| {
        let versions: [Str; 3] = [Str::lit("18"), Str::lit("2026"), Str::lit("2022")];
        let pf_editions: [Str; 5] = [
            Str::lit("BuildTools"),
            Str::lit("Community"),
            Str::lit("Professional"),
            Str::lit("Enterprise"),
            Str::lit("Insiders"),
        ];
        let arches: [Str; 2] = [Str::lit("x64"), Str::lit("ARM64")];
        for ver in versions.iter() {
            for ed in pf_editions.iter() {
                for arch in arches.iter() {
                    let dir: Str = rt::text(&[
                        &"C:\\Program Files\\Microsoft Visual Studio\\",
                        &ver,
                        &"\\",
                        &ed,
                        &"\\VC\\Tools\\Llvm\\",
                        &arch,
                        &"\\bin",
                    ]);
                    let exe: Str = rt::text(&[&dir, &"\\clang.exe"]);
                    {
                        let _layer_4 = rt::sys::env::Test::provide();
                        let _layer_5 = rt::sys::MemFs::provide();

                        rt::sys::fs::make_dir_all(&dir)?;
                        rt::sys::fs::write(&exe, &vec![1])?;
                        assert_eq!(&*rt::test::find_clang_in(PathFlavor::Windows), &*exe);
                        assert_eq!(&*rt::test::find_clang_in(PathFlavor::Posix), "clang");
                    }
                }
            }
            for arch in arches.iter() {
                let dir: Str = rt::text(&[
                    &"C:\\Program Files (x86)\\Microsoft Visual Studio\\",
                    &ver,
                    &"\\BuildTools\\VC\\Tools\\Llvm\\",
                    &arch,
                    &"\\bin",
                ]);
                let exe: Str = rt::text(&[&dir, &"\\clang.exe"]);
                {
                    let _layer_7 = rt::sys::env::Test::provide();
                    let _layer_8 = rt::sys::MemFs::provide();

                    rt::sys::fs::make_dir_all(&dir)?;
                    rt::sys::fs::write(&exe, &vec![1])?;
                    assert_eq!(&*rt::test::find_clang_in(PathFlavor::Windows), &*exe);
                }
            }
            // Non-BuildTools editions under Program Files (x86) are excluded to match WINDOWS_VS_LLVM_ROOTS.
            // Non-BuildTools editions under Program Files (x86) are excluded to match WINDOWS_VS_LLVM_ROOTS.
            let skipped_editions: [Str; 4] = [
                Str::lit("Community"),
                Str::lit("Professional"),
                Str::lit("Enterprise"),
                Str::lit("Insiders"),
            ];
            for ed in skipped_editions.iter() {
                let dir: Str = rt::text(&[
                    &"C:\\Program Files (x86)\\Microsoft Visual Studio\\",
                    &ver,
                    &"\\",
                    &ed,
                    &"\\VC\\Tools\\Llvm\\x64\\bin",
                ]);
                let exe: Str = rt::text(&[&dir, &"\\clang.exe"]);
                {
                    let _layer_10 = rt::sys::env::Test::provide();
                    let _layer_11 = rt::sys::MemFs::provide();

                    rt::sys::fs::make_dir_all(&dir)?;
                    rt::sys::fs::write(&exe, &vec![1])?;
                    assert_eq!(&*rt::test::find_clang_in(PathFlavor::Windows), "clang.exe");
                }
            }
        }
        // Precedence: directories skipped, then VS 18 -> VS 2026 -> VS 2022, standalone LLVM first.
        // Precedence: directories skipped, then VS 18 -> VS 2026 -> VS 2022, standalone LLVM first.
        {
            let _layer_12 = rt::sys::env::Test::provide();
            let _layer_13 = rt::sys::MemFs::provide();

            let d22: Str = Str::lit(
                "C:\\Program Files\\Microsoft Visual Studio\\2022\\Insiders\\VC\\Tools\\Llvm\\x64\\bin",
            );
            let d26: Str = Str::lit(
                "C:\\Program Files\\Microsoft Visual Studio\\2026\\Insiders\\VC\\Tools\\Llvm\\ARM64\\bin",
            );
            let d18: Str = Str::lit(
                "C:\\Program Files\\Microsoft Visual Studio\\18\\Insiders\\VC\\Tools\\Llvm\\x64\\bin",
            );
            rt::sys::fs::make_dir_all(
                "C:\\Program Files\\Microsoft Visual Studio\\18\\BuildTools\\VC\\Tools\\Llvm\\x64\\bin\\clang.exe",
            )?;
            rt::sys::fs::make_dir_all(&d22)?;
            rt::sys::fs::write(&rt::text(&[&d22, &"\\clang.exe"]), &vec![1])?;
            assert_eq!(
                &*rt::test::find_clang_in(PathFlavor::Windows),
                &*rt::text(&[&d22, &"\\clang.exe"])
            );
            rt::sys::fs::make_dir_all(&d26)?;
            rt::sys::fs::write(&rt::text(&[&d26, &"\\clang.exe"]), &vec![1])?;
            assert_eq!(
                &*rt::test::find_clang_in(PathFlavor::Windows),
                &*rt::text(&[&d26, &"\\clang.exe"])
            );
            rt::sys::fs::make_dir_all(&d18)?;
            rt::sys::fs::write(&rt::text(&[&d18, &"\\clang.exe"]), &vec![1])?;
            assert_eq!(
                &*rt::test::find_clang_in(PathFlavor::Windows),
                &*rt::text(&[&d18, &"\\clang.exe"])
            );
        }
        {
            let _layer_14 = rt::sys::env::Test::provide();
            let _layer_15 = rt::sys::MemFs::provide();

            let d18: Str = Str::lit(
                "C:\\Program Files\\Microsoft Visual Studio\\18\\Insiders\\VC\\Tools\\Llvm\\x64\\bin",
            );
            let dpf: Str = Str::lit("C:\\Program Files\\LLVM\\bin");
            rt::sys::fs::make_dir_all(&d18)?;
            rt::sys::fs::write(&rt::text(&[&d18, &"\\clang.exe"]), &vec![1])?;
            rt::sys::fs::make_dir_all(&dpf)?;
            rt::sys::fs::write(&rt::text(&[&dpf, &"\\clang.exe"]), &vec![1])?;
            assert_eq!(
                &*rt::test::find_clang_in(PathFlavor::Windows),
                &*rt::text(&[&dpf, &"\\clang.exe"])
            );
            Ok(())
        }
    });
}
