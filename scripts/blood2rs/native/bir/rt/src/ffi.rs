//! Calls at checked BIR C ABI sites. Macro expansion keeps the declaration and
//! its exact platform ABI visible to rustc (including C variadic argument lowering).
use crate::{P, Slice, memory};
use core::ffi::{c_char, c_void};

mod argv;
pub use argv::{CArgvTemp, argv_valid, stage_c_argv};

unsafe extern "C" {
    fn memchr(data: *const c_void, needle: i32, len: usize) -> *mut c_void;
}

/// Bytes in each native C string scratch slot; larger strings use libc heap storage.
pub const C_STRING_STACK_BYTES: usize = 256;

pub fn contains_nul(bytes: Slice<u8>) -> bool {
    if bytes.len == 0 {
        return false;
    }
    // SAFETY: A checked CStr argument lends an initialized byte span; the C scan
    // reads precisely its nonempty length and does not retain the address.
    !unsafe { memchr(bytes.data.as_raw().cast(), 0, bytes.len as usize) }.is_null()
}

pub struct CStringTemp {
    ptr: *const c_char,
    heap: u64,
}

impl CStringTemp {
    pub fn as_ptr(&self) -> *const c_char {
        self.ptr
    }

    pub fn release(self) {
        if self.heap != 0 {
            memory::dealloc(self.heap);
        }
    }
}

/// Copy a validated CStr into its caller-owned scratch slot or a single libc allocation.
/// The emitted caller scans every argument before staging any, retains the slot for the
/// synchronous C call, and releases heap copies in reverse argument order afterwards.
pub fn stage_c_str(bytes: Slice<u8>, stack: P<[u8; C_STRING_STACK_BYTES]>) -> Option<CStringTemp> {
    let n = bytes.len.checked_add(1)?;
    let (addr, heap) = if n <= C_STRING_STACK_BYTES as u64 {
        (stack.expose_address(), 0)
    } else {
        let heap = memory::alloc(n);
        if heap == 0 {
            return None;
        }
        (heap, heap)
    };
    memory::copy(addr, 0, bytes.data.expose_address(), 0, bytes.len);
    memory::store_u8(addr, bytes.len, 0);
    Some(CStringTemp {
        ptr: P::<c_char>::from_address(addr).as_raw(),
        heap,
    })
}

#[macro_export]
macro_rules! call_c {
    ($symbol:literal, ($($decl:tt)*), $ret:ty, ($($value:expr),* $(,)?)) => {{
        unsafe extern "C" {
            #[link_name = $symbol]
            fn blood_c_target($($decl)*) -> $ret;
        }
        // SAFETY: Closed Blood BIR resolves the symbol and checks its C ABI signature and
        // argument ownership, lifetimes, and pointer direction. The converter preserves these.
        unsafe { blood_c_target($($value),*) }
    }};
}

#[macro_export]
macro_rules! addr_c {
    ($symbol:literal) => {{
        unsafe extern "C" {
            // This declaration supplies a function relocation, not a call signature.
            // Real call declarations still go through their checked C signature.
            #[allow(clashing_extern_declarations)]
            #[link_name = $symbol]
            fn blood_c_symbol();
        }
        (blood_c_symbol as *const ()).expose_provenance() as u64
    }};
}

#[macro_export]
macro_rules! call_c_indirect {
    ($address:expr, ($($decl:tt)*), $ret:ty, ($($value:expr),* $(,)?)) => {{
        let target = core::ptr::with_exposed_provenance::<()>($address as usize);
        // SAFETY: The checked Blood indirect call supplies a live C function pointer with
        // exactly this compiler-checked signature. BIR has already guarded null/narrowing.
        let target: unsafe extern "C" fn($($decl)*) -> $ret = unsafe { core::mem::transmute(target) };
        // SAFETY: The compiler checks the same call-site arguments as for a direct C call.
        unsafe { target($($value),*) }
    }};
}

#[macro_export]
macro_rules! export_c {
    ($symbol:literal, $name:ident, ($($decl:tt)*), $ret:ty, $inner:ident, ($($value:expr),* $(,)?)) => {
        // SAFETY: The Blood linker validates C export names, reserves runtime names, and
        // selects one definition for this symbol. The thunk uses its classified C signature.
        #[unsafe(export_name = $symbol)]
        pub extern "C" fn $name($($decl)*) -> $ret {
            $inner($($value),*)
        }
    };
}

#[inline]
pub fn errno() -> i32 {
    // This runs immediately after the C failure; no intervening linker call is emitted.
    std::io::Error::last_os_error()
        .raw_os_error()
        .expect("native OS error")
}

#[cfg(test)]
mod tests {
    use core::ffi::c_char;

    fn adjust(up: bool, value: i32) -> i32 {
        if up { value + 1 } else { value - 1 }
    }

    export_c!("blood_bir_test_scalar_export", scalar_export, (up: bool, value: i32), i32, adjust, (up, value));

    #[test]
    fn scalar_c_export_can_be_called_directly_and_by_address() {
        let symbol = "blood_bir_test_scalar_export";
        // The macro requires a literal so the declaration is a link-time C symbol.
        let direct =
            call_c!("blood_bir_test_scalar_export", (up: bool, value: i32), i32, (true, 41));
        let address = addr_c!("blood_bir_test_scalar_export");
        let indirect = call_c_indirect!(address, (up: bool, value: i32), i32, (false, 43));
        assert_eq!((direct, indirect), (42, 42), "{symbol}");
    }

    #[test]
    fn c_variadic_uses_native_argument_classes() {
        let format = c"%d %.1f".as_ptr();
        let n = call_c!("snprintf", (dst: *mut c_char, size: usize, fmt: *const c_char, ...), i32,
            (core::ptr::null_mut::<c_char>(), 0, format, -42i32, 1.5f64));
        assert_eq!(n, 7);
    }

    #[test]
    fn c_strings_stage_on_both_sides_of_the_native_stack_threshold() {
        use crate::{P, Slice, Slot};
        let stack = Slot::uninit();
        for len in [0usize, 255, 256] {
            let text = vec![b'x'; len];
            let bytes = Slice {
                data: P::from_raw(text.as_ptr().cast_mut()),
                len: len as u64,
            };
            assert!(!super::contains_nul(bytes));
            let cstr = super::stage_c_str(bytes, stack.ptr()).unwrap();
            assert_eq!(cstr.heap != 0, len == 256);
            let measured = call_c!("strlen", (text: *const c_char), usize, (cstr.as_ptr()));
            assert_eq!(measured, len);
            cstr.release();
        }
        let bytes = Slice {
            data: P::from_raw(b"x\0y".as_ptr().cast_mut()),
            len: 3,
        };
        assert!(super::contains_nul(bytes));
    }

    #[cfg(unix)]
    #[test]
    fn reads_errno_after_the_failed_c_operation() {
        let result = call_c!("close", (fd: i32), i32, (-1));
        let error = super::errno();
        assert_eq!(result, -1);
        assert_eq!(error, 9); // EBADF on the supported Unix targets.
    }
}
