//! Calls at checked BIR C ABI sites. Macro expansion keeps the declaration and
//! its exact platform ABI visible to rustc (including C variadic argument lowering).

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

    #[cfg(unix)]
    #[test]
    fn reads_errno_after_the_failed_c_operation() {
        let result = call_c!("close", (fd: i32), i32, (-1));
        let error = super::errno();
        assert_eq!(result, -1);
        assert_eq!(error, 9); // EBADF on the supported Unix targets.
    }
}
