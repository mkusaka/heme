//! Native assertion diagnostics emitted by checked BIR `TestCheck` edges.

use crate::Slice;
use core::ffi::{c_char, c_int};
use std::io::{self, Write};

unsafe extern "C" {
    fn _exit(status: c_int) -> !;
    fn snprintf(dst: *mut c_char, size: usize, format: *const c_char, ...) -> c_int;
}

#[derive(Clone, Copy)]
pub enum Site {
    Location(&'static str),
    Number(u64),
}

#[derive(Clone, Copy)]
pub enum Operand {
    Bool(bool),
    Signed(i64),
    Unsigned(u64),
    NarrowFloat(f64),
    WideFloat(f64),
    Text(Slice<u8>),
    Opaque,
}

fn header(out: &mut impl Write, owner: &str, site: Site) -> io::Result<()> {
    match site {
        Site::Location(location) => {
            writeln!(out, "blood failure: assert failed in {owner} ({location})")
        }
        Site::Number(site) => {
            writeln!(out, "blood failure: assert failed in {owner} (site {site})")
        }
    }
}

fn write_float(out: &mut impl Write, value: f64, narrow: bool) -> io::Result<()> {
    if value.is_nan() {
        return out.write_all(b"nan");
    }
    if value.is_infinite() {
        return out.write_all(if value.is_sign_negative() {
            b"-inf"
        } else {
            b"inf"
        });
    }
    if value == 0.0 {
        return out.write_all(if value.is_sign_negative() {
            b"-0.0"
        } else {
            b"0.0"
        });
    }
    let mut bytes = [0u8; 64];
    let format = if narrow { c"%.8e" } else { c"%.16e" };
    // SAFETY: The static C format takes one double, and bytes is writable for size bytes.
    // Using libc also preserves the native exponent spelling and current numeric locale.
    let len = unsafe {
        snprintf(
            bytes.as_mut_ptr().cast(),
            bytes.len(),
            format.as_ptr(),
            value,
        )
    };
    if len >= 0 && (len as usize) < bytes.len() {
        out.write_all(&bytes[..len as usize])?;
    }
    Ok(())
}

/// Preserve the native report encoding: tabs/newlines and UTF-8 pass through,
/// C0/C1 controls and DEL become lowercase hex escapes, and backslashes double.
fn write_text(
    out: &mut impl Write,
    len: usize,
    mut byte_at: impl FnMut(usize) -> u8,
) -> io::Result<()> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut bytes = [0u8; 256];
    bytes[0] = b'"';
    let mut used = 1;
    let mut i = 0;
    while i < len {
        let byte = byte_at(i);
        i += 1;
        let control = if byte == 0xc2 && i < len {
            let next = byte_at(i);
            if (0x80..=0x9f).contains(&next) {
                i += 1;
                Some(next)
            } else {
                None
            }
        } else if (byte < 32 && byte != b'\t' && byte != b'\n') || byte == 127 {
            Some(byte)
        } else {
            None
        };
        if let Some(code) = control {
            bytes[used..used + 4].copy_from_slice(&[
                b'\\',
                b'x',
                HEX[(code >> 4) as usize],
                HEX[(code & 15) as usize],
            ]);
            used += 4;
        } else if byte == b'\\' {
            bytes[used..used + 2].copy_from_slice(b"\\\\");
            used += 2;
        } else {
            bytes[used] = byte;
            used += 1;
        }
        if used > 252 {
            out.write_all(&bytes[..used])?;
            used = 0;
        }
    }
    bytes[used] = b'"';
    out.write_all(&bytes[..=used])
}

fn write_operand(out: &mut impl Write, operand: Operand) -> io::Result<()> {
    match operand {
        Operand::Bool(value) => write!(out, "{value}"),
        Operand::Signed(value) => write!(out, "{value}"),
        Operand::Unsigned(value) => write!(out, "{value}"),
        Operand::NarrowFloat(value) => write_float(out, value, true),
        Operand::WideFloat(value) => write_float(out, value, false),
        Operand::Text(value) => {
            let len = if value.data.as_raw().is_null() {
                0
            } else {
                value.len as usize
            };
            write_text(out, len, |i| value.data.element(i).read())
        }
        Operand::Opaque => out.write_all(b"<value not shown>"),
    }
}

fn comparison(
    out: &mut impl Write,
    owner: &str,
    site: Site,
    left: Operand,
    observed: &str,
    right: Operand,
) -> io::Result<()> {
    header(out, owner, site)?;
    write_operand(out, left)?;
    write!(out, " {observed} ")?;
    write_operand(out, right)?;
    out.write_all(b"\n")
}

#[cold]
fn exit_with(report: impl FnOnce(&mut io::StderrLock<'_>) -> io::Result<()>) -> ! {
    crate::process::flush_c_streams();
    exit_after_flush(report)
}

fn exit_after_flush(report: impl FnOnce(&mut io::StderrLock<'_>) -> io::Result<()>) -> ! {
    let _ = report(&mut io::stderr().lock());
    // SAFETY: A failed native test check terminates the test process immediately;
    // it does not report successful completion or run process-exit handlers.
    unsafe { _exit(1) }
}

#[cold]
pub fn fail_site(owner: &'static str, site: Site) -> ! {
    exit_with(|out| header(out, owner, site))
}

#[cold]
pub fn fail_comparison(
    owner: &'static str,
    site: Site,
    left: Operand,
    observed: &'static str,
    right: Operand,
) -> ! {
    exit_with(|out| comparison(out, owner, site, left, observed, right))
}

/// Try the armed Skip marker before reading the fallback's right operand.
#[cfg(unix)]
#[cold]
pub fn fail_skip(
    owner: &'static str,
    site: Site,
    left: impl FnOnce() -> Slice<u8>,
    observed: &'static str,
    right: impl FnOnce() -> Slice<u8>,
) -> ! {
    crate::process::flush_c_streams();
    let reason = left();
    crate::test_report::try_skip(reason);
    exit_after_flush(|out| {
        header(out, owner, site)?;
        write_operand(out, Operand::Text(reason))?;
        write!(out, " {observed} ")?;
        write_operand(out, Operand::Text(right()))?;
        out.write_all(b"\n")
    })
}

#[cold]
pub fn fail_dispatch(ordinal: u64) -> ! {
    exit_with(|out| writeln!(out, "blood failure: dispatched case {ordinal} failed"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::P;

    #[test]
    fn native_check_location_and_actual_comparison() {
        let mut out = Vec::new();
        comparison(
            &mut out,
            "example.check",
            Site::Location("src/check.blood:20"),
            Operand::Signed(-7),
            "!=",
            Operand::Unsigned(8),
        )
        .unwrap();
        assert_eq!(
            out,
            b"blood failure: assert failed in example.check (src/check.blood:20)\n-7 != 8\n"
        );
        out.clear();
        header(&mut out, "example.check", Site::Number(u64::MAX)).unwrap();
        assert_eq!(
            out,
            b"blood failure: assert failed in example.check (site 18446744073709551615)\n"
        );
    }

    #[test]
    fn native_check_float_spelling() {
        let mut out = Vec::new();
        for (operand, expected) in [
            (Operand::NarrowFloat(1.25), "1.25000000e+00"),
            (Operand::WideFloat(1.25), "1.2500000000000000e+00"),
            (Operand::WideFloat(f64::NAN), "nan"),
            (Operand::WideFloat(f64::INFINITY), "inf"),
            (Operand::WideFloat(f64::NEG_INFINITY), "-inf"),
            (Operand::WideFloat(0.0), "0.0"),
            (Operand::WideFloat(-0.0), "-0.0"),
        ] {
            out.clear();
            write_operand(&mut out, operand).unwrap();
            assert_eq!(out, expected.as_bytes());
        }
    }

    #[test]
    fn native_check_terminates_instead_of_unwinding_or_returning() {
        const CHILD_MODE: &str = "HEME_TEST_CHECK_CHILD_MODE";
        // A destructor message would contaminate the expected stderr if the
        // report edge began unwinding instead of exiting.
        struct NoUnwind;
        impl Drop for NoUnwind {
            fn drop(&mut self) {
                eprintln!("unexpected unwind");
            }
        }
        if let Ok(mode) = std::env::var(CHILD_MODE) {
            let _guard = NoUnwind;
            match mode.as_str() {
                "site" => fail_site("example.check", Site::Number(22)),
                "comparison" => fail_comparison(
                    "example.check",
                    Site::Location("src/check.blood:20"),
                    Operand::Bool(true),
                    "==",
                    Operand::Bool(true),
                ),
                "dispatch" => fail_dispatch(7),
                _ => panic!("unknown subprocess test mode"),
            }
        }
        for (mode, expected) in [
            (
                "site",
                "blood failure: assert failed in example.check (site 22)\n",
            ),
            (
                "comparison",
                "blood failure: assert failed in example.check (src/check.blood:20)\ntrue == true\n",
            ),
            ("dispatch", "blood failure: dispatched case 7 failed\n"),
        ] {
            let result = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "test_check::tests::native_check_terminates_instead_of_unwinding_or_returning",
                    "--nocapture",
                ])
                .env(CHILD_MODE, mode)
                .output()
                .unwrap();
            assert_eq!(result.status.code(), Some(1), "{mode}");
            assert_eq!(result.stderr, expected.as_bytes(), "{mode}");
        }
    }

    #[test]
    fn native_check_report_text_escapes_and_flushes_chunks() {
        let mut input = vec![b'x'; 251];
        input.extend_from_slice(b"\0\xc2\x80\x7f\\\"\t\n\xc2\xa0\xff");
        let mut expected = vec![b'"'];
        expected.extend_from_slice(&input[..251]);
        expected.extend_from_slice(b"\\x00\\x80\\x7f\\\\\"\t\n\xc2\xa0\xff\"");
        let mut out = Vec::new();
        write_operand(
            &mut out,
            Operand::Text(Slice {
                data: P::from_raw(input.as_mut_ptr()),
                len: input.len() as u64,
            }),
        )
        .unwrap();
        assert_eq!(out, expected);
        out.clear();
        write_operand(
            &mut out,
            Operand::Text(Slice {
                data: P::from_raw(core::ptr::null_mut()),
                len: 9,
            }),
        )
        .unwrap();
        assert_eq!(out, b"\"\"");
    }
}
