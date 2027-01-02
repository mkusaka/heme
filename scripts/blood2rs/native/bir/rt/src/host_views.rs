//! Header constructors for the checked raw-parts operations of native 64-bit BIR.
use crate::{Buf, P, Slice, Str};

/// Blood's raw-parts validators trap via `llvm.trap`, not the formatted Blood trap path.
#[cold]
#[inline(never)]
pub fn invalid_raw_parts() -> ! {
    #[cfg(target_arch = "aarch64")]
    // SAFETY: The invalid contract reaches Blood's unconditional hardware trap. The
    // instruction cannot return and does not access any memory or stack storage.
    unsafe {
        core::arch::asm!("brk #1", options(noreturn, nomem, nostack));
    }
    #[cfg(target_arch = "x86_64")]
    // SAFETY: The invalid contract reaches Blood's unconditional hardware trap. The
    // instruction cannot return and does not access any memory or stack storage.
    unsafe {
        core::arch::asm!("ud2", options(noreturn, nomem, nostack));
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    compile_error!("no LLVM trap equivalent for this BIR target");
}

#[inline]
pub fn buf_from_parts<T>(
    data: u64,
    len: u64,
    cap: u64,
    cap_limit: u64,
    guard_bytes: u64,
) -> Buf<T> {
    if len > cap {
        invalid_raw_parts();
    }
    if cap == 0 {
        if data != 0 {
            invalid_raw_parts();
        }
        return Buf::empty();
    }
    // T is the representation generated from the checked target layout, not an
    // application Rust type chosen by name. Native allocation aligns to at least 8.
    let align = (core::mem::align_of::<T>() as u64).max(8);
    if data == 0 || cap >= cap_limit || data & (align - 1) != 0 {
        invalid_raw_parts();
    }
    let total = cap
        .checked_mul(core::mem::size_of::<T>() as u64)
        .and_then(|bytes| bytes.checked_add(guard_bytes))
        .filter(|&bytes| bytes <= i64::MAX as u64)
        .unwrap_or_else(|| invalid_raw_parts());
    if data.checked_add(total).is_none() {
        invalid_raw_parts();
    }
    Buf {
        data: P::from_address(data),
        len,
        cap,
    }
}

/// Reconstitute a checked raw-parts slice. The compiler supplies the shared sentinel with
/// the checked element alignment, including the separately aligned over-aligned case.
#[inline]
pub fn slice_from_parts<T>(data: u64, len: u64, cap_limit: u64, empty: P<T>) -> Slice<T> {
    if len == 0 {
        return Slice { data: empty, len };
    }
    let align = core::mem::align_of::<T>() as u64;
    if data == 0 || len >= cap_limit || data & (align - 1) != 0 || usize::try_from(data).is_err() {
        invalid_raw_parts();
    }
    let size = core::mem::size_of::<T>() as u64;
    if size != 0 {
        let bytes = len
            .checked_mul(size)
            .filter(|&n| n <= isize::MAX as u64)
            .unwrap_or_else(|| invalid_raw_parts());
        if data
            .checked_add(bytes)
            .is_none_or(|end| usize::try_from(end).is_err())
        {
            invalid_raw_parts();
        }
    }
    Slice {
        data: P::from_address(data),
        len,
    }
}

#[inline]
pub fn str_from_parts(data: u64, len: u64, owner: u64, sso_ceil: u64, cap_limit: u64) -> Str {
    let inline = (owner as i64) < (sso_ceil as i64);
    if !inline {
        if data == 0 {
            // The native runtime uses its one-byte newline global for a collapsed null str.
            static NEWLINE: u8 = b'\n';
            return Str {
                data: P::from_raw((&raw const NEWLINE).cast_mut()),
                len_word: 0,
                cap: 0,
            };
        }
        if len >= cap_limit || (owner as i64) >= cap_limit as i64 {
            invalid_raw_parts();
        }
    }
    Str {
        data: P::from_address(data),
        len_word: len,
        cap: owner,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Slot;
    const CAP_LIMIT: u64 = 1 << 48;
    const SSO_CEIL: u64 = 0xa000_0000_0000_0000;

    #[test]
    fn null_owner_parts_collapse_but_inline_words_do_not() {
        let empty = str_from_parts(0, u64::MAX, 1, SSO_CEIL, CAP_LIMIT);
        assert_eq!(empty.len_word, 0);
        assert_eq!(empty.cap, 0);
        assert_eq!(empty.data.read(), b'\n');
        let inline = Slot::uninit();
        inline.ptr().write(str_from_parts(
            0,
            0,
            0x8100_0000_0000_0000,
            SSO_CEIL,
            CAP_LIMIT,
        ));
        let text = inline.ptr().text_parts(SSO_CEIL, 56, 31);
        assert_eq!(text.len, 1);
        assert_eq!(text.data.read(), 0);
    }

    #[test]
    fn buf_parts_preserve_pointer_length_and_capacity() {
        let mut allocation = [0u64; 4];
        let data = allocation.as_mut_ptr().expose_provenance() as u64;
        let buf = buf_from_parts::<u64>(data, 2, 3, CAP_LIMIT, 8);
        assert_eq!(buf.data.expose_address(), data);
        assert_eq!((buf.len, buf.cap), (2, 3));
        buf.data.element(1).write(17);
        assert_eq!(allocation[1], 17);
        let no_allocation = buf_from_parts::<u64>(0, 0, 0, CAP_LIMIT, 8);
        assert!(no_allocation.data.as_raw().is_null());
    }

    #[test]
    fn slice_parts_share_the_checked_empty_pointer_or_preserve_a_live_span() {
        let mut values = [5u32, 11u32];
        let data = P::from_raw(values.as_mut_ptr());
        let empty = P::from_raw(values.as_mut_ptr().wrapping_add(2));
        let zero = slice_from_parts(u64::MAX, 0, CAP_LIMIT, empty);
        assert_eq!((zero.data.as_raw(), zero.len), (empty.as_raw(), 0));
        let whole = slice_from_parts(data.expose_address(), 2, CAP_LIMIT, empty);
        assert_eq!((whole.data.as_raw(), whole.len), (data.as_raw(), 2));
        assert_eq!(whole.data.element(1).read(), 11);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_raw_slice_wrap_and_misalignment_with_a_machine_trap() {
        use std::os::unix::process::ExitStatusExt;
        use std::process::{Command, Stdio};

        const CHILD: &str = "BIR_TEST_INVALID_SLICE_PARTS";
        if let Ok(case) = std::env::var(CHILD) {
            let empty = P::<u64>::from_address(0);
            let addr = if case == "wrap" { u64::MAX - 7 } else { 5 };
            let _ = slice_from_parts(addr, 1, CAP_LIMIT, empty);
            return;
        }
        for case in ["wrap", "misaligned"] {
            let status = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "memory::views::tests::rejects_raw_slice_wrap_and_misalignment_with_a_machine_trap"])
                .env(CHILD, case)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status().unwrap();
            let expected = if cfg!(target_arch = "aarch64") { 5 } else { 4 };
            assert_eq!(status.signal(), Some(expected));
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_length_past_capacity_with_a_machine_trap() {
        use std::os::unix::process::ExitStatusExt;
        use std::process::{Command, Stdio};

        const CHILD: &str = "BIR_TEST_INVALID_BUF_PARTS";
        if std::env::var_os(CHILD).is_some() {
            let _ = buf_from_parts::<u8>(0, 1, 0, CAP_LIMIT, 8);
            return;
        }
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "memory::views::tests::rejects_length_past_capacity_with_a_machine_trap",
            ])
            .env(CHILD, "1")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        let expected = if cfg!(target_arch = "aarch64") { 5 } else { 4 };
        assert_eq!(status.signal(), Some(expected));
    }
}
