//! Translated from `std.sys.Command`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys.blood
#[cfg(test)]
impl Command {
    /// Builds a Windows `cmd.exe` shell command (`"<comspec>" /d /s /c "<raw>"`) whose command
    /// string is passed verbatim inside `/s`'s outer quotes without MSVCRT `\"` escaping, while
    /// keeping `args` populated as `["/d", "/s", "/c", raw]` for inspection and test fakes.
    pub fn win_shell(comspec: &str, raw: &str) -> Command {
        let mut c: Command = rt::sys::command(comspec);
        c.args.push(Str::lit("/d"));
        c.args.push(Str::lit("/s"));
        c.args.push(Str::lit("/c"));
        c.args.push(rt::owned(&raw));
        c.raw_win_args = Some(rt::text(&[&"/d /s /c \"", &raw, &"\""]));
        c
    }
}
