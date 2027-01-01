//! The closed program's two-word callable value. This is not a Rust closure.

#[derive(Clone, Copy)]
#[repr(C)]
pub struct FnValue {
    pub code: *const (),
    pub env: *mut (),
}

impl FnValue {
    /// Restore the thunk's Rust function-pointer type at a checked indirect call.
    /// Only generated code may call this, with the signature of the callable's BIR type.
    #[inline]
    pub fn thunk<F: Copy>(self) -> F {
        const { assert!(core::mem::size_of::<F>() == core::mem::size_of::<*const ()>()) };
        // SAFETY: The Blood verifier checks the signature and conventions of every
        // MakeFn/MakeStackFn/CallFn and callable conversion. The emitter stores the
        // address of a thunk of that signature; generated calls supply that exact
        // function-pointer type F. The pointer retains provenance through the header.
        unsafe { core::mem::transmute_copy(&self.code) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callable_header_preserves_code_and_environment_words() {
        fn add_at_env(env: *mut (), value: i64) -> i64 {
            if env.is_null() { value + 1 } else { value + 2 }
        }

        let mut stack = 0u64;
        let env = (&raw mut stack).cast();
        let v = FnValue {
            code: add_at_env as *const (),
            env,
        };
        assert_eq!(
            core::mem::size_of::<FnValue>(),
            2 * core::mem::size_of::<usize>()
        );
        assert_eq!(
            core::mem::offset_of!(FnValue, env),
            core::mem::size_of::<usize>()
        );
        let thunk: fn(*mut (), i64) -> i64 = v.thunk();
        assert_eq!(thunk(v.env, 40), 42);
        assert_eq!(thunk(core::ptr::null_mut(), 40), 41);
    }
}
