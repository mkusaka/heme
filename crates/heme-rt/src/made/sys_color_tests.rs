//! Translated from `std.sys.color_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/color_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn color_test_env_map_envforcecolor() -> EnvMap {
    rt::sys::color_tests::color_test_env_map(&[
        (Str::lit("FORCE_COLOR"), Str::lit("1")),
        (Str::lit("NO_COLOR"), Str::new()),
    ])
}

// std/sys/color_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn color_test_env_map_envnocolor() -> EnvMap {
    rt::sys::color_tests::color_test_env_map(&[
        (Str::lit("NO_COLOR"), Str::lit("1")),
        (Str::lit("FORCE_COLOR"), Str::lit("1")),
    ])
}

// std/sys/color_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn color_test_env_map_envforcecolorzero() -> EnvMap {
    rt::sys::color_tests::color_test_env_map(&[(Str::lit("FORCE_COLOR"), Str::lit("0"))])
}

// std/sys/color_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn color_test_env_map_envnocolorzero() -> EnvMap {
    rt::sys::color_tests::color_test_env_map(&[
        (Str::lit("NO_COLOR"), Str::lit("0")),
        (Str::lit("FORCE_COLOR"), Str::lit("2")),
    ])
}

// std/sys/color_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn color_test_env_map_envclicolorforceandnocolor() -> EnvMap {
    rt::sys::color_tests::color_test_env_map(&[
        (Str::lit("CLICOLOR_FORCE"), Str::lit("1")),
        (Str::lit("NO_COLOR"), Str::lit("1")),
    ])
}

// std/sys/color_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn color_test_env_map_envclicolorforceon() -> EnvMap {
    rt::sys::color_tests::color_test_env_map(&[(Str::lit("CLICOLOR_FORCE"), Str::lit("1"))])
}

// std/sys/color_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn color_test_env_map_envclicolorforcezero() -> EnvMap {
    rt::sys::color_tests::color_test_env_map(&[(Str::lit("CLICOLOR_FORCE"), Str::lit("0"))])
}

// std/sys/color_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn color_test_env_map(pairs: &[(Str, Str)]) -> EnvMap {
    rt::EnvMap::from_in(EnvCase::Exact, pairs)
        .ok()
        .unwrap_or_else(|| rt::EnvMap::empty_in(EnvCase::Exact))
}
