//! Address-coded `RtTrap` program diagnostics. Site records follow the pinned compiler's
//! relative/absolute C layouts, which std's allocation profiler also reads.
use core::ffi::{CStr, c_char};
use core::ptr;

unsafe extern "C" {
    fn _exit(status: i32) -> !;
}

struct SiteText {
    owner: &'static str,
    location: Option<&'static str>,
    expression: i32,
}

fn c_text(ptr: *const c_char) -> &'static str {
    // SAFETY: The checked compiler stores NUL-terminated static UTF-8 labels and source
    // locations in its site records. Raw runtime code passes these records opaquely.
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .expect("checked trap site text")
}

fn trim_hash(owner: &str) -> &str {
    let bytes = owner.as_bytes();
    if let Some(off) = bytes.len().checked_sub(13).filter(|&n| n != 0) {
        if bytes[off] == b'#'
            && bytes[off + 1..]
                .iter()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
        {
            return &owner[..off];
        }
    }
    owner
}

fn decode(site: u64, located_expr: i32) -> SiteText {
    if site <= 1 {
        return SiteText {
            owner: "<std.rt>",
            location: None,
            expression: 0,
        };
    }
    let base = ptr::with_exposed_provenance::<u8>(site as usize);
    // SAFETY: Non-sentinel words passed to RtTrap name compiler-produced static records;
    // both site forms have two i32 words at the start.
    let (owner_offset, expression) = unsafe {
        (
            base.cast::<i32>().read_unaligned(),
            base.add(4).cast::<i32>().read_unaligned(),
        )
    };
    let located = expression == located_expr;
    let owner = if owner_offset == 0 {
        let offset = if located { 16 } else { 8 };
        // SAFETY: A zero owner offset is the absolute site form. Its layout contains the
        // static owner pointer at the checked offset for located or unlocated metadata.
        unsafe { base.add(offset).cast::<*const c_char>().read_unaligned() }
    } else {
        ptr::with_exposed_provenance(site.wrapping_add_signed(i64::from(owner_offset)) as usize)
    };
    let location = if located {
        // SAFETY: The located expression sentinel means this record has the third i32 word,
        // a relative offset to the static, NUL-terminated file-and-line string.
        let offset = unsafe { base.add(8).cast::<i32>().read_unaligned() };
        Some(c_text(ptr::with_exposed_provenance(
            site.wrapping_add_signed(i64::from(offset)) as usize,
        )))
    } else {
        None
    };
    SiteText {
        owner: trim_hash(c_text(owner)),
        location,
        expression,
    }
}

/// Dispatches the native program trap kind. Reserved kind values exit silently.
#[cold]
pub fn raw_trap(
    kind: u8,
    site: u64,
    fatal_flag: u8,
    names: &[&str],
    utf8_kind: u8,
    utf8_hint: &str,
    located_expr: i32,
) -> ! {
    let code = kind & !fatal_flag;
    if let Some(name) = code.checked_sub(1).and_then(|i| names.get(i as usize)) {
        let SiteText {
            owner,
            location,
            expression,
        } = decode(site, located_expr);
        if let Some(loc) = location {
            crate::process::diagnostic(format_args!("blood trap: {name} in {owner} at {loc}"));
        } else {
            crate::process::diagnostic(format_args!(
                "blood trap: {name} in {owner} (expr {expression})"
            ));
        }
        if code == utf8_kind {
            crate::process::diagnostic(format_args!("{}", utf8_hint.trim_end_matches('\n')));
        }
    }
    // SAFETY: A native Program-mode trap never returns, unwinds through Rust, or runs atexit.
    unsafe { _exit(101) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_runtime_sentinel_and_relative_located_layout() {
        #[repr(C)]
        struct Record {
            owner: i32,
            expr: i32,
            loc: i32,
            payload: [u8; 26],
        }
        static SITE: Record = Record {
            owner: 12,
            expr: -2,
            loc: 31,
            payload: *b"probe#123456abcdef\0src:17\0",
        };
        let sentinel = decode(1, -2);
        assert_eq!((sentinel.owner, sentinel.expression), ("<std.rt>", 0));
        let located = decode((&raw const SITE).expose_provenance() as u64, -2);
        assert_eq!((located.owner, located.location), ("probe", Some("src:17")));
    }
}
