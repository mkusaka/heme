//! Translated from `std/rt/term_exit/state_tests.blood`.
use crate::term_exit::*;

pub fn te_test_uts(off: u64, text: &str) -> [u8; 1536] {
    let mut buf: [u8; 1536] = [0u8; 1536];
    let mut i: u64 = 0;
    while i < text.len() as u64 && off + i < 1536 {
        buf[(off + i) as usize] = str_byte(text, i);
        i = i + 1;
    }
    buf
}

#[test]
fn term_exit_te_off_cpu_arch_sits_cleanly_in_line_1_padding_without_overlapping_fields() {
    rt::testing::check(|| {
        assert_eq!(TE_OFF_CPU_ARCH, 120);
        assert_eq!((TE_OFF_CPU_ARCH & 3), 0);
        assert!(TE_OFF_OSC8_CLOSE + 7 <= TE_OFF_CPU_ARCH);
        assert!(TE_OFF_CPU_ARCH + 4 <= TE_OFF_OWNED_SEQ);
        Ok(())
    });
}

#[test]
fn term_exit_arch_parser_matches_exact_nul_terminated_machine_names_and_fails_closed() {
    rt::testing::check(|| {
        // Linux (offset 260, cap 65)
        assert_eq!(
            te_parse_uts_machine(te_test_uts(260, "x86_64"), 0),
            TE_ARCH_X86_64
        );
        assert_eq!(
            te_parse_uts_machine(te_test_uts(260, "amd64"), 0),
            TE_ARCH_X86_64
        );
        assert_eq!(
            te_parse_uts_machine(te_test_uts(260, "aarch64"), 0),
            TE_ARCH_AARCH64
        );
        assert_eq!(
            te_parse_uts_machine(te_test_uts(260, "arm64"), 0),
            TE_ARCH_AARCH64
        );
        assert_eq!(
            te_parse_uts_machine(te_test_uts(260, ""), 0),
            TE_ARCH_UNKNOWN
        );
        assert_eq!(
            te_parse_uts_machine(te_test_uts(260, "x86_64foo"), 0),
            TE_ARCH_UNKNOWN
        );
        assert_eq!(
            te_parse_uts_machine(te_test_uts(260, "aarch64_be"), 0),
            TE_ARCH_UNKNOWN
        );
        assert_eq!(
            te_parse_uts_machine(te_test_uts(260, "riscv64"), 0),
            TE_ARCH_UNKNOWN
        );
        assert_eq!(
            te_parse_uts_machine(te_test_uts(260, "i386"), 0),
            TE_ARCH_UNKNOWN
        );
        // NUL-terminated string with trailing garbage after NUL still matches
        let mut nul_pad: [u8; 1536] = te_test_uts(260, "aarch64");
        nul_pad[267] = 0;
        nul_pad[268] = 120;
        assert_eq!(te_parse_uts_machine(nul_pad, 0), TE_ARCH_AARCH64);
        // Full 65-byte non-NUL-terminated Linux machine field stays bounded and returns unknown
        let mut full: [u8; 1536] = [0u8; 1536];
        let mut k: u64 = 0;
        while k < 65 {
            full[(260 + k) as usize] = 120;
            k = k + 1;
        }
        assert_eq!(te_parse_uts_machine(full, 0), TE_ARCH_UNKNOWN);
        // Darwin (offset 1024, cap 256)
        assert_eq!(
            te_parse_uts_machine(te_test_uts(1024, "x86_64"), 1),
            TE_ARCH_X86_64
        );
        assert_eq!(
            te_parse_uts_machine(te_test_uts(1024, "arm64"), 1),
            TE_ARCH_AARCH64
        );
        assert_eq!(
            te_parse_uts_machine(te_test_uts(1024, "aarch64"), 1),
            TE_ARCH_AARCH64
        );
        assert_eq!(
            te_parse_uts_machine(te_test_uts(1024, "arm64e"), 1),
            TE_ARCH_UNKNOWN
        );
        assert_eq!(
            te_parse_uts_machine(te_test_uts(1024, ""), 1),
            TE_ARCH_UNKNOWN
        );
        // Linux offset ignored on Darwin and vice versa
        assert_eq!(
            te_parse_uts_machine(te_test_uts(260, "arm64"), 1),
            TE_ARCH_UNKNOWN
        );
        assert_eq!(
            te_parse_uts_machine(te_test_uts(1024, "x86_64"), 0),
            TE_ARCH_UNKNOWN
        );
        // Non-POSIX OS tags fail closed
        assert_eq!(
            te_parse_uts_machine(te_test_uts(260, "x86_64"), 2),
            TE_ARCH_UNKNOWN
        );
        assert_eq!(
            te_parse_uts_machine(te_test_uts(1024, "arm64"), 3),
            TE_ARCH_UNKNOWN
        );
        // Direct slice helper bounds checks
        assert_eq!(te_parse_machine_bytes(b"x86_64", 0, 6), TE_ARCH_X86_64);
        assert_eq!(te_parse_machine_bytes(b"arm64", 0, 5), TE_ARCH_AARCH64);
        assert_eq!(te_parse_machine_bytes(b"aarch64", 0, 7), TE_ARCH_AARCH64);
        assert_eq!(te_parse_machine_bytes(b"", 0, 0), TE_ARCH_UNKNOWN);
        assert_eq!(te_parse_machine_bytes(b"x86", 0, 8), TE_ARCH_UNKNOWN);
        Ok(())
    });
}

#[test]
fn term_exit_uc_sigmask_lookup_matches_pinned_linux_darwin_offsets_and_rejects_unknown() {
    rt::testing::check(|| {
        assert!(te_uc_mask_for(0, TE_ARCH_X86_64) == (296, 128));
        assert!(te_uc_mask_for(0, TE_ARCH_AARCH64) == (40, 128));
        assert!(te_uc_mask_for(1, TE_ARCH_X86_64) == (4, 4));
        assert!(te_uc_mask_for(1, TE_ARCH_AARCH64) == (4, 4));
        assert!(te_uc_mask_for(0, TE_ARCH_UNKNOWN) == (0, 0));
        assert!(te_uc_mask_for(1, TE_ARCH_UNKNOWN) == (0, 0));
        assert!(te_uc_mask_for(2, TE_ARCH_X86_64) == (0, 0));
        Ok(())
    });
}

#[test]
fn term_exit_te_decode_stat_id_handles_144_byte_darwin_and_linux_64_bit_layouts() {
    rt::testing::check(|| {
        // Darwin x86_64 144-byte fstat$INODE64 (dev@0:4, mode@4:2, ino@8:8, rdev@24:4)
        let mut dx: [i64; 18] = [0i64; 18];
        let dx_dev: u64 = 0x9ac1_0001; // negative int32_t bit pattern
        let dx_ino: u64 = 0x0001_2345_0000_c22f; // >32-bit inode (would truncate under 120-byte layout)
        let dx_mode: u64 = 0x2190; // 020620 (S_IFCHR | 0620)
        let dx_rdev: u64 = 0x1000_0003;
        dx[0] = (dx_dev | (dx_mode << 32) | (1u64 << 48)) as i64;
        dx[1] = dx_ino as i64;
        dx[2] = 501 | (20i64 << 32); // st_uid/st_gid, not legacy st_rdev
        dx[3] = (dx_rdev | (0x5566_7788u64 << 32)) as i64;
        let id_dx = te_decode_stat_id(1, TE_ARCH_X86_64, dx);
        assert_eq!(id_dx.ok, 1);
        assert_eq!(id_dx.dev, dx_dev);
        assert_eq!(id_dx.ino, dx_ino);
        assert_eq!(id_dx.fmt, TE_S_IFCHR as u64);
        assert_eq!(id_dx.rdev, dx_rdev);
        // Darwin arm64 144-byte (dev@0:4, mode@4:2, ino@8:8, rdev@24:4)
        let mut da: [i64; 18] = [0i64; 18];
        da[0] = (0x0100_000e | (0x11b0u64 << 32u64)) as i64; // 010660 = S_IFIFO | 0660
        da[1] = 0x1234_5678_9abc_def0u64 as i64;
        da[3] = 0x0000_0042u64 as i64;
        let id_da: TeFdStatId = te_decode_stat_id(1, TE_ARCH_AARCH64, da);
        assert_eq!(id_da.ok, 1);
        assert!(id_da.dev == 0x0100_000e && id_da.ino == 0x1234_5678_9abc_def0);
        assert!(id_da.fmt == 0x1000 && id_da.rdev == 0x42);
        // Linux x86_64 (dev@0:8, ino@8:8, mode@24:4, rdev@40:8)
        let mut lx: [i64; 18] = [0i64; 18];
        lx[0] = 0x17;
        lx[1] = 0x9999_8888_7777;
        lx[3] = 0x2190;
        lx[5] = 0x8804;
        let id_lx: TeFdStatId = te_decode_stat_id(0, TE_ARCH_X86_64, lx);
        assert!(id_lx.ok == 1 && id_lx.dev == 0x17 && id_lx.ino == 0x9999_8888_7777);
        assert!(id_lx.fmt == TE_S_IFCHR as u64 && id_lx.rdev == 0x8804);
        // Linux aarch64 (dev@0:8, ino@8:8, mode@16:4, rdev@32:8)
        let mut la: [i64; 18] = [0i64; 18];
        la[0] = 0x18;
        la[1] = 0x5555_4444_3333;
        la[2] = 0x2190;
        la[4] = 0x8805;
        let id_la: TeFdStatId = te_decode_stat_id(0, TE_ARCH_AARCH64, la);
        assert!(id_la.ok == 1 && id_la.dev == 0x18 && id_la.ino == 0x5555_4444_3333);
        assert!(id_la.fmt == TE_S_IFCHR as u64 && id_la.rdev == 0x8805);
        // Unknown arch or non-POSIX fails closed
        assert_eq!(te_decode_stat_id(1, TE_ARCH_UNKNOWN, dx).ok, 0);
        assert_eq!(te_decode_stat_id(0, TE_ARCH_UNKNOWN, lx).ok, 0);
        assert_eq!(te_decode_stat_id(2, TE_ARCH_X86_64, lx).ok, 0);
        Ok(())
    });
}

#[test]
fn term_exit_cold_queries_leave_termexitstate_unmapped_root_term_state_exit_slot_stays_0() {
    rt::testing::check(|| {
        let ok: bool = if target_os() as u8 >= 2 {
            true
        } else {
            let cold_before: bool = te_get_state() == 0;
            let calls_ok: bool = {
                term_exit_resume_err() == 0
                    && term_exit_take_resumed() == 0
                    && term_exit_owns_out_fd(9999) == 0
                    && term_exit_finish_for(9999, 0) == 0
                    && term_exit_resume_err_for(9999) == 0
                    && term_exit_resume_err_for_wait(9999, -1) == 0
                    && term_exit_wait_watch_tty(9999, -1, -1, -1) == 1
                    && term_exit_replay_resume() == libc::EINVAL
                    && term_exit_finish() == 0
                    && term_exit_clear() == 0
            };
            cold_before && calls_ok && te_get_state() == 0
        };
        assert!(ok);
        Ok(())
    });
}
