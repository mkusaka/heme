//! Translated from `std.sys.tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/stdio_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn write_err_via_stdio(xs: &[u8]) -> Result<(), IoError> {
    rt::sys::stdio::write_err_bytes(xs)
}

// std/sys/stdio_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn stdio_count_byte(xs: &[u8], needle: u8) -> u64 {
    let mut n: u64 = 0;
    for &b in xs.iter() {
        if b == needle {
            n += 1;
        }
    }
    n
}

// std/sys/stdio_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn stdio_fork_probe(msg: &[u8]) -> (bool, bool) {
    let owned: Vec<u8> = msg.to_vec();
    rt::tasks::scope(|scope_1__| {
        let t: rt::tasks::Task<'_, Result<(bool, bool), std::convert::Infallible>> = {
            let owned = &owned;
            scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                let ok: bool = match 'try_2: {
                    match rt::sys::stdio::write_out(owned) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(true)
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                };
                Ok((ok, rt::sys::stdio::is_tty(1)))
            })
        };
        t.join().ok().unwrap_or_else(|| (false, true))
    })
}

// std/sys/stdio_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn stdio_check_skipped_entries() -> i32 {
    let b0 = rt::sys::tests::stdio_probe_block_token();
    if !rt::rt::block_token_held(b0) {
        return 100;
    }
    match 'try_1: {
        let b_tty = rt::sys::tests::stdio_probe_block_token();
        let tty: bool = rt::sys::stdio::is_tty(-1);
        let a_tty = rt::sys::tests::stdio_probe_block_token();
        if tty || !rt::sys::tests::stdio_gen_skipped(b_tty, a_tty) {
            return 11;
        }
        let mut buf: Bytes = Bytes::new();
        let b_rd = rt::sys::tests::stdio_probe_block_token();
        let rd_n: u64 = match rt::sys::stdio::read_in_max(&mut buf, 0) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let a_rd = rt::sys::tests::stdio_probe_block_token();
        if rd_n != 0 || buf.capacity() != 0 || !rt::sys::tests::stdio_gen_skipped(b_rd, a_rd) {
            return 12;
        }
        let b_wo = rt::sys::tests::stdio_probe_block_token();
        match rt::sys::stdio::write_out(b"") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let a_wo = rt::sys::tests::stdio_probe_block_token();
        if !rt::sys::tests::stdio_gen_skipped(b_wo, a_wo) {
            return 13;
        }
        let b_we = rt::sys::tests::stdio_probe_block_token();
        match rt::sys::stdio::write_err_bytes(b"") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let a_we = rt::sys::tests::stdio_probe_block_token();
        if !rt::sys::tests::stdio_gen_skipped(b_we, a_we) {
            return 14;
        }
        let b_won = rt::sys::tests::stdio_probe_block_token();
        match rt::sys::stdio::write_out_no_sigpipe(b"") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let a_won = rt::sys::tests::stdio_probe_block_token();
        if !rt::sys::tests::stdio_gen_skipped(b_won, a_won) {
            return 19;
        }
        let b_wn = rt::sys::tests::stdio_probe_block_token();
        match rt::sys::stdio::write_err_bytes_no_sigpipe(b"") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let a_wn = rt::sys::tests::stdio_probe_block_token();
        if !rt::sys::tests::stdio_gen_skipped(b_wn, a_wn) {
            return 15;
        }
        let b_we_ne = rt::sys::tests::stdio_probe_block_token();
        let _ = rt::sys::stdio::write_err_bytes(b" ").is_ok();
        let a_we_ne = rt::sys::tests::stdio_probe_block_token();
        if !rt::sys::tests::stdio_gen_blocking(b_we_ne, a_we_ne) {
            return 16;
        }
        let b_wn_ne = rt::sys::tests::stdio_probe_block_token();
        let _ = rt::sys::stdio::write_err_bytes_no_sigpipe(b" ").is_ok();
        let a_wn_ne = rt::sys::tests::stdio_probe_block_token();
        if !rt::sys::tests::stdio_gen_blocking(b_wn_ne, a_wn_ne) {
            return 17;
        }
        let b_ep = rt::sys::tests::stdio_probe_block_token();
        rt::sys::stdio::eprintln("");
        let a_ep = rt::sys::tests::stdio_probe_block_token();
        if !rt::sys::tests::stdio_gen_blocking(b_ep, a_ep) {
            return 18;
        }
        Ok(0)
    } {
        Ok(v) => v,
        Err(IoError { .. }) => 1,
    }
}

// std/sys/stdio_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn stdio_chunks_read(
    pos: &std::sync::Arc<rt::sync::Mutex<u64>>,
    into: &mut Bytes,
    max_bytes: u64,
) -> u64 {
    if max_bytes == 0 {
        return 0;
    }
    let slice: &[u8] = b"abcdef";
    let (start, take): (u64, u64) = (|at: &mut u64| -> (u64, u64) {
        if *at >= slice.len() as u64 {
            return (slice.len() as u64, 0);
        }
        let left: u64 = slice.len() as u64 - *at;
        let chunk: u64 = if left > 2 { 2 } else { left };
        let want: u64 = if chunk > max_bytes { max_bytes } else { chunk };
        let s: u64 = *at;
        *at = *at + want;
        (s, want)
    })(&mut *pos.lock());
    if take > 0 {
        rt::push_bytes(into, &slice[start as usize..(start + take) as usize]);
    }
    take
}

// std/sys/stdio_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn stdio_gen_blocking(b: BlockToken, a: BlockToken) -> bool {
    rt::rt::block_token_held(b)
        && rt::rt::block_token_held(a)
        && a.slot == b.slot
        && a.gen_ == b.gen_ + 4
}

// std/sys/stdio_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn stdio_gen_skipped(b: BlockToken, a: BlockToken) -> bool {
    rt::rt::block_token_held(b)
        && rt::rt::block_token_held(a)
        && a.slot == b.slot
        && a.gen_ == b.gen_ + 2
}

// std/sys/stdio_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn stdio_probe_block_token() -> BlockToken {
    let tok = rt::rt::enter_blocking(rt::rt::BlockKind::Syscall);
    rt::rt::exit_blocking(tok);
    tok
}
