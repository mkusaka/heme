//! What the ported tests use from Blood's `std`.

use heme_math::single;

pub const SIGN64: u64 = 1 << 63;
pub const SIGN32: u32 = 1 << 31;
pub const INF64: u64 = 0x7ff0_0000_0000_0000;
pub const INF32: u32 = 0x7f80_0000;

/// Blood draws a fresh seed for every run.
pub const SEEDS: std::ops::Range<u64> = 0..32;

pub fn bb64(x: f64) -> f64 {
    std::hint::black_box(x)
}

pub fn bb32(x: f32) -> f32 {
    std::hint::black_box(x)
}

pub fn assert_msg(ok: bool, label: &str) {
    assert!(ok, "{label}");
}

/// `std.Tape`: uniform draws.
pub struct Tape(u64);

impl Tape {
    pub fn fresh(seed: u64) -> Tape {
        Tape(seed)
    }

    /// SplitMix64.
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn bool(&mut self) -> bool {
        self.next() & 1 == 1
    }

    pub fn pick(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// Both ends are included.
    pub fn uint_span(&mut self, lo: u64, hi: u64) -> u64 {
        match (hi - lo).checked_add(1) {
            Some(n) => lo + self.pick(n),
            None => self.next(),
        }
    }

    pub fn int_span(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.uint_span(0, (hi - lo) as u64) as i64
    }
}

macro_rules! methods {
    ($trait:ident, $float:ty, $module:ident; $($method:ident $name:ident),*; $($method2:ident $name2:ident),*) => {
        #[allow(dead_code)] // The set of functions, whether or not a test calls each as a method.
        pub trait $trait: Sized {
            $(fn $method(self) -> $float;)*
            $(fn $method2(self, y: $float) -> $float;)*
            fn b_sin_cos(self) -> ($float, $float);
        }
        impl $trait for $float {
            $(fn $method(self) -> $float { $module::$name(self) })*
            $(fn $method2(self, y: $float) -> $float { $module::$name2(self, y) })*
            fn b_sin_cos(self) -> ($float, $float) { $module::sin_cos(self) }
        }
    };
}
macro_rules! both {
    ($($rest:tt)*) => {
        methods!(Math64, f64, heme_math; $($rest)*);
        methods!(Math32, f32, single; $($rest)*);
    };
}
both!(
    b_exp exp, b_exp2 exp2, b_expm1 expm1, b_ln ln, b_log1p log1p, b_log2 log2, b_log10 log10,
    b_sin sin, b_cos cos, b_tan tan, b_asin asin, b_acos acos, b_atan atan,
    b_sinh sinh, b_cosh cosh, b_tanh tanh, b_erf erf, b_erfc erfc, b_cbrt cbrt;
    b_atan2 atan2, b_hypot hypot, b_pow pow
);
