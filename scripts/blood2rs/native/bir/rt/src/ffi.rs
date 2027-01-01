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
            #[link_name = $symbol]
            fn blood_c_target();
        }
        // No call through this declaration: the checked consumer provides the full ABI.
        (blood_c_target as *const ()).expose_provenance() as u64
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

#[inline]
pub fn errno() -> i32 {
    // This runs immediately after the C failure; no intervening linker call is emitted.
    std::io::Error::last_os_error().raw_os_error().expect("native OS error")
}
