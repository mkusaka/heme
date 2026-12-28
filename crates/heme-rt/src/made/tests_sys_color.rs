//! Translated from `std.tests.sys_color`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/color_tests.blood
#[test]
#[cfg(test)]
fn colormode_parse_accepts_never_always_auto_and_refuses_other_spellings() {
    rt::testing::check(|| {
        assert!(rt::ColorMode::parse("never")? == ColorMode::Never);
        assert!(rt::ColorMode::parse("always")? == ColorMode::Always);
        assert!(rt::ColorMode::parse("auto")? == ColorMode::Auto);
        for &bad in ["", "Auto", "neon", "always "].iter() {
            let refused: bool = match 'try_2: {
                let _ = match rt::ColorMode::parse(bad) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Malformed { at }) => at == 0,
            };
            assert!(refused);
        }
        Ok(())
    });
}

// std/sys/color_tests.blood
#[test]
#[cfg(test)]
fn colormode_is_enabled_resolves_auto_against_no_color_force_color_and_stdout_tty() {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::EnvNone::provide();
            let _layer_3 = rt::StdioTty::provide();

            assert!(
                ColorMode::Auto.is_enabled(1)
                    && !ColorMode::Never.is_enabled(1)
                    && !ColorMode::Auto.is_enabled(2)
            );
            let wrote: bool = match 'try_1: {
                match rt::sys::stdio::write_out(b"ok") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            assert!(wrote && rt::os::args().len() == 1);
        }
        {
            let _layer_4 = rt::EnvNone::provide();
            let _layer_5 = rt::sys::stdio::Null::provide();

            assert!(!ColorMode::Auto.is_enabled(1));
            assert!(ColorMode::Always.is_enabled(1));
        }
        let no_color_env = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[
                (Str::lit("NO_COLOR"), Str::lit("1")),
                (Str::lit("FORCE_COLOR"), Str::lit("1")),
            ],
        )?;
        {
            let _layer_6 = rt::sys::env::Fixed::provide(no_color_env.clone());
            let _layer_7 = rt::StdioTty::provide();

            assert!(!ColorMode::Auto.is_enabled(1));
            assert!(ColorMode::Always.is_enabled(1));
        }
        let force_env = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[
                (Str::lit("FORCE_COLOR"), Str::lit("1")),
                (Str::lit("NO_COLOR"), Str::new()),
            ],
        )?;
        {
            let _layer_8 = rt::sys::env::Fixed::provide(force_env.clone());
            let _layer_9 = rt::sys::stdio::Null::provide();

            assert!(ColorMode::Auto.is_enabled(1));
            assert!(!ColorMode::Never.is_enabled(1));
            Ok(())
        }
    });
}

// std/sys/color_tests.blood
#[test]
#[cfg(test)]
fn colormode_is_enabled_forces_on_non_empty_non_0_force_color_and_clicolor_force() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::env::Test::provide();
        let _layer_2 = rt::sys::stdio::Capture::provide();

        rt::sys::stdio::Capture::set_tty(false);
        rt::sys::env::Test::unset("NO_COLOR");
        rt::sys::env::Test::unset("FORCE_COLOR");
        rt::sys::env::Test::unset("CLICOLOR_FORCE");
        assert!(!ColorMode::Auto.is_enabled(1));
        rt::sys::env::Test::set("FORCE_COLOR", "");
        assert!(!ColorMode::Auto.is_enabled(1));
        rt::sys::env::Test::set("FORCE_COLOR", "0");
        assert!(!ColorMode::Auto.is_enabled(1));
        rt::sys::env::Test::set("FORCE_COLOR", "1");
        assert!(ColorMode::Auto.is_enabled(1));
        rt::sys::env::Test::set("FORCE_COLOR", "2");
        assert!(ColorMode::Auto.is_enabled(1));
        rt::sys::env::Test::set("FORCE_COLOR", "true");
        assert!(ColorMode::Auto.is_enabled(1));
        rt::sys::env::Test::unset("FORCE_COLOR");
        rt::sys::env::Test::set("CLICOLOR_FORCE", "");
        assert!(!ColorMode::Auto.is_enabled(1));
        rt::sys::env::Test::set("CLICOLOR_FORCE", "0");
        assert!(!ColorMode::Auto.is_enabled(1));
        rt::sys::env::Test::set("CLICOLOR_FORCE", "1");
        assert!(ColorMode::Auto.is_enabled(1));
        rt::sys::env::Test::set("CLICOLOR_FORCE", "2");
        assert!(ColorMode::Auto.is_enabled(1));
        rt::sys::env::Test::set("CLICOLOR_FORCE", "true");
        assert!(ColorMode::Auto.is_enabled(1));
        rt::sys::env::Test::unset("CLICOLOR_FORCE");
        Ok(())
    });
}

// std/sys/color_tests.blood
#[test]
#[cfg(test)]
fn colormode_is_enabled_treats_no_color_0_as_present_and_force_color_0_as_off() {
    rt::testing::check(|| {
        let no_color_env = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[
                (Str::lit("NO_COLOR"), Str::lit("0")),
                (Str::lit("FORCE_COLOR"), Str::lit("2")),
            ],
        )?;
        {
            let _layer_1 = rt::sys::env::Fixed::provide(no_color_env.clone());
            let _layer_2 = rt::StdioTty::provide();

            assert!(!ColorMode::Auto.is_enabled(1) && ColorMode::Always.is_enabled(1));
        }
        let force_zero_env =
            rt::EnvMap::from_in(EnvCase::Exact, &[(Str::lit("FORCE_COLOR"), Str::lit("0"))])?;
        {
            let _layer_3 = rt::sys::env::Fixed::provide(force_zero_env.clone());
            let _layer_4 = rt::sys::stdio::Null::provide();

            assert!(!ColorMode::Auto.is_enabled(1));
            Ok(())
        }
    });
}

// std/sys/color_tests.blood
#[test]
#[cfg(test)]
fn clicolor_force_enables_auto_on_pipes_while_yielding_to_no_color_and_colormode_never() {
    rt::testing::check(|| {
        let clicolor_force_on_env = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[(Str::lit("CLICOLOR_FORCE"), Str::lit("1"))],
        )?;
        {
            let _layer_1 = rt::sys::env::Fixed::provide(clicolor_force_on_env.clone());
            let _layer_2 = rt::sys::stdio::Null::provide();

            assert!(ColorMode::Auto.is_enabled(1));
            assert!(!ColorMode::Never.is_enabled(1));
        }
        let clicolor_force_zero_env = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[(Str::lit("CLICOLOR_FORCE"), Str::lit("0"))],
        )?;
        {
            let _layer_3 = rt::sys::env::Fixed::provide(clicolor_force_zero_env.clone());
            let _layer_4 = rt::sys::stdio::Null::provide();

            assert!(!ColorMode::Auto.is_enabled(1));
        }
        let no_color_env = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[
                (Str::lit("CLICOLOR_FORCE"), Str::lit("1")),
                (Str::lit("NO_COLOR"), Str::lit("1")),
            ],
        )?;
        {
            let _layer_5 = rt::sys::env::Fixed::provide(no_color_env.clone());
            let _layer_6 = rt::sys::stdio::Null::provide();

            assert!(!ColorMode::Auto.is_enabled(1));
            assert!(ColorMode::Always.is_enabled(1));
            Ok(())
        }
    });
}

// std/sys/color_tests.blood
#[test]
#[cfg(test)]
fn colormode_is_enabled_does_not_trap_when_no_color_force_color_or_clicolor_force_hold_non_utf_8_bytes()
 {
    rt::testing::check(|| {
        let bad_env: EnvMap = rt::EnvMap::empty_in(EnvCase::Exact)
            .set_bytes(b"NO_COLOR", &[0xFF])?
            .set_bytes(b"FORCE_COLOR", &[0xFF])?
            .set_bytes(b"CLICOLOR_FORCE", &[0xFF])?;
        {
            let _layer_1 = rt::sys::env::Fixed::provide(bad_env.clone());
            let _layer_2 = rt::sys::stdio::Null::provide();

            assert!(!ColorMode::Auto.is_enabled(1));
            assert!(ColorMode::Always.is_enabled(1));
            assert!(!ColorMode::Never.is_enabled(1));
            let raw: Option<Bytes> = rt::sys::env::var_bytes("NO_COLOR");
            assert!(matches!(&raw, Some(v) if rt::bytes::eq(v, &[0xFF])));
        }
        let bad_tty: EnvMap =
            rt::EnvMap::empty_in(EnvCase::Exact).set_bytes(b"NO_COLOR", &[0xFF])?;
        {
            let _layer_3 = rt::sys::env::Fixed::provide(bad_tty.clone());
            let _layer_4 = rt::StdioTty::provide();

            assert!(ColorMode::Auto.is_enabled(1));
            Ok(())
        }
    });
}

// std/sys/color_tests.blood
#[test]
#[cfg(test)]
fn colormode_is_enabled_honors_no_color_clicolor_clicolor_force_force_color_term_dumb_and_tty() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::env::Test::provide();
            let _layer_2 = rt::sys::stdio::Capture::provide();

            // Pipe (non-TTY): Auto is false, Always is true, Never is false.
            // Pipe (non-TTY): Auto is false, Always is true, Never is false.
            rt::sys::stdio::Capture::set_tty(false);
            assert!(!ColorMode::Auto.is_enabled(1));
            assert!(ColorMode::Always.is_enabled(1));
            assert!(!ColorMode::Never.is_enabled(1));
            // FORCE_COLOR / CLICOLOR_FORCE enable Auto even on a pipe ("0" does not force).
            // FORCE_COLOR / CLICOLOR_FORCE enable Auto even on a pipe ("0" does not force).
            rt::sys::env::Test::set("FORCE_COLOR", "0");
            assert!(!ColorMode::Auto.is_enabled(1));
            rt::sys::env::Test::set("FORCE_COLOR", "1");
            assert!(ColorMode::Auto.is_enabled(1));
            assert!(!ColorMode::Never.is_enabled(1));
            rt::sys::env::Test::unset("FORCE_COLOR");
            rt::sys::env::Test::set("CLICOLOR_FORCE", "1");
            assert!(ColorMode::Auto.is_enabled(1));
            rt::sys::env::Test::unset("CLICOLOR_FORCE");
            // TTY: Auto is true by default (even when TERM is unset, matching Windows Terminal).
            // TTY: Auto is true by default (even when TERM is unset, matching Windows Terminal).
            rt::sys::stdio::Capture::set_tty(true);
            assert!(ColorMode::Auto.is_enabled(1));
            // TERM=dumb disables Auto on TTY; xterm enables it.
            // TERM=dumb disables Auto on TTY; xterm enables it.
            rt::sys::env::Test::set("TERM", "dumb");
            assert!(!ColorMode::Auto.is_enabled(1));
            assert!(ColorMode::Always.is_enabled(1));
            rt::sys::env::Test::set("TERM", "xterm-256color");
            assert!(ColorMode::Auto.is_enabled(1));
            // CLICOLOR=0 disables Auto on TTY; CLICOLOR=1 leaves it enabled.
            // CLICOLOR=0 disables Auto on TTY; CLICOLOR=1 leaves it enabled.
            rt::sys::env::Test::set("CLICOLOR", "0");
            assert!(!ColorMode::Auto.is_enabled(1));
            rt::sys::env::Test::set("CLICOLOR", "1");
            assert!(ColorMode::Auto.is_enabled(1));
            // Non-empty NO_COLOR beats TTY and FORCE_COLOR; empty NO_COLOR does not disable.
            // Non-empty NO_COLOR beats TTY and FORCE_COLOR; empty NO_COLOR does not disable.
            rt::sys::env::Test::set("NO_COLOR", "");
            assert!(ColorMode::Auto.is_enabled(1));
            rt::sys::env::Test::set("FORCE_COLOR", "1");
            rt::sys::env::Test::set("NO_COLOR", "1");
            assert!(!ColorMode::Auto.is_enabled(1));
            assert!(ColorMode::Always.is_enabled(1));
            Ok(())
        }
    });
}

// std/sys/color_tests.blood
#[test]
#[cfg(test)]
fn colormode_auto_force_color_and_clicolor_force_override_clicolor_0_and_term_dumb_but_yield_to_no_color()
 {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::env::Test::provide();
        let _layer_4 = rt::sys::stdio::Capture::provide();

        for &tty in [true, false].iter() {
            rt::sys::stdio::Capture::set_tty(tty);
            for &block in ["CLICOLOR", "TERM"].iter() {
                rt::sys::env::Test::unset("NO_COLOR");
                rt::sys::env::Test::unset("FORCE_COLOR");
                rt::sys::env::Test::unset("CLICOLOR_FORCE");
                rt::sys::env::Test::unset("CLICOLOR");
                rt::sys::env::Test::unset("TERM");
                rt::sys::env::Test::set(block, if block == "CLICOLOR" { "0" } else { "dumb" });
                assert!(!ColorMode::Auto.is_enabled(1));
                assert!(ColorMode::Always.is_enabled(1));
                rt::sys::env::Test::set("FORCE_COLOR", "0");
                assert!(!ColorMode::Auto.is_enabled(1));
                rt::sys::env::Test::set("CLICOLOR_FORCE", "0");
                assert!(!ColorMode::Auto.is_enabled(1));
                rt::sys::env::Test::unset("CLICOLOR_FORCE");
                rt::sys::env::Test::set("FORCE_COLOR", "1");
                assert!(ColorMode::Auto.is_enabled(1));
                rt::sys::env::Test::set("NO_COLOR", "1");
                assert!(!ColorMode::Auto.is_enabled(1));
                assert!(ColorMode::Always.is_enabled(1));
                rt::sys::env::Test::unset("NO_COLOR");
                rt::sys::env::Test::unset("FORCE_COLOR");
                rt::sys::env::Test::set("CLICOLOR_FORCE", "1");
                assert!(ColorMode::Auto.is_enabled(1));
                rt::sys::env::Test::set("NO_COLOR", "1");
                assert!(!ColorMode::Auto.is_enabled(1));
                assert!(ColorMode::Always.is_enabled(1));
                rt::sys::env::Test::unset("NO_COLOR");
                rt::sys::env::Test::unset("CLICOLOR_FORCE");
            }
        }
        Ok(())
    });
}

// std/sys/color_tests.blood
#[test]
#[cfg(test)]
fn colormode_is_enabled_resolves_stdout_fd_1_and_stderr_fd_2_independently_and_checks_forced_console_vt()
 {
    rt::testing::check(|| {
        // Stdout is a TTY while stderr is redirected: Auto enables only fd=1.
        // Stdout is a TTY while stderr is redirected: Auto enables only fd=1.
        {
            let _layer_1 = rt::EnvNone::provide();
            let _layer_2 = rt::StdioTty::provide();

            assert!(ColorMode::Auto.is_enabled(1));
            assert!(!ColorMode::Auto.is_enabled(2));
            assert!(ColorMode::Always.is_enabled(1));
            assert!(ColorMode::Always.is_enabled(2));
            assert!(!ColorMode::Never.is_enabled(1));
            assert!(!ColorMode::Never.is_enabled(2));
        }
        // Stdout is piped while stderr is a TTY: Auto enables only fd=2.
        // Stdout is piped while stderr is a TTY: Auto enables only fd=2.
        {
            let _layer_3 = rt::EnvNone::provide();
            let _layer_4 = rt::StdioStderrOnlyTty::provide();

            assert!(!ColorMode::Auto.is_enabled(1));
            assert!(ColorMode::Auto.is_enabled(2));
            assert!(ColorMode::Always.is_enabled(1));
            assert!(ColorMode::Always.is_enabled(2));
            assert!(!ColorMode::Never.is_enabled(1));
            assert!(!ColorMode::Never.is_enabled(2));
        }
        // Forced color (Always / FORCE_COLOR / CLICOLOR_FORCE) still succeeds on piped fds
        // (enable_vt_if_console returns true on pipes and non-Windows targets).
        // Forced color (Always / FORCE_COLOR / CLICOLOR_FORCE) still succeeds on piped fds
        // (enable_vt_if_console returns true on pipes and non-Windows targets).
        let force_env = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[
                (Str::lit("FORCE_COLOR"), Str::lit("1")),
                (Str::lit("NO_COLOR"), Str::new()),
            ],
        )?;
        {
            let _layer_5 = rt::sys::env::Fixed::provide(force_env.clone());
            let _layer_6 = rt::sys::stdio::Null::provide();

            assert!(ColorMode::Auto.is_enabled(1));
            assert!(ColorMode::Auto.is_enabled(2));
            assert!(ColorMode::Always.is_enabled(1));
            assert!(ColorMode::Always.is_enabled(2));
            assert!(!ColorMode::Never.is_enabled(1));
            assert!(!ColorMode::Never.is_enabled(2));
        }
        let clicolor_force_on_env = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[(Str::lit("CLICOLOR_FORCE"), Str::lit("1"))],
        )?;
        {
            let _layer_7 = rt::sys::env::Fixed::provide(clicolor_force_on_env.clone());
            let _layer_8 = rt::sys::stdio::Null::provide();

            assert!(ColorMode::Auto.is_enabled(1));
            assert!(ColorMode::Auto.is_enabled(2));
            Ok(())
        }
    });
}
