//! Translated from `std.sys.signals_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/signals_tests.blood
#[cfg(test)]
/// Whether `s` and its host number name each other.
#[cfg(test)]
pub(crate) fn number_round_trips(s: Signal) -> bool {
    match rt::Signal::from_number(rt::Signal::number(s)) {
        Some(value) => value == s,
        None => false,
    }
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Whether `sig` is the signal in `got`.
#[cfg(test)]
pub(crate) fn signal_is(got: Option<Signal>, sig: Signal) -> bool {
    match got {
        Some(value) => value == sig,
        None => false,
    }
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Whether the system layer refuses `w`, a tape's handle, with `Invalid` instead of reading a
/// descriptor no kernel opened.
#[cfg(test)]
pub(crate) fn system_refuses_tape(w: &SignalWatcher) -> bool {
    match 'try_1: {
        let _ = match rt::sys::signals::try_recv(w) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(IoError { kind, .. }) => kind == IoKind::Invalid,
    }
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Whether `one` or `two` is `sig`: two signals raised together reach a watcher in no promised
/// order, so a pair is checked as a set.
#[cfg(test)]
pub(crate) fn pair_has(one: Option<Signal>, two: Option<Signal>, sig: Signal) -> bool {
    rt::sys::signals_tests::signal_is(one, sig) || rt::sys::signals_tests::signal_is(two, sig)
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Sends `sig` to this process, so a live watcher has a real delivery to read.
#[cfg(test)]
pub(crate) fn signal_self(sig: Signal) -> Result<(), IoError> {
    match rt::sys::process::kill(rt::sys::process::pid() as u64, rt::Signal::number(sig)) {
        Ok(()) => {}
        Err(Errno { code }) => return Err(rt::sys::io_of(code, "")),
    };
    Ok(())
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// A real `/bin/sh` child that raises `sig` at itself and then exits `0`, so its status says what
/// it inherited: `Exit.Signal` with `sig`'s number when the default action ran, `Exit.Code 0` when
/// it ignored the signal (a leaked Darwin watcher `SIG_IGN`) or held it back (a leaked Linux watcher
/// mask). `grouped` gives it a budget, which spawns it as the leader of its own process group.
#[cfg(test)]
pub fn child_raising(sig: Signal, grouped: bool) -> Command {
    let n: i32 = rt::Signal::number(sig);
    let mut cmd: Command = rt::sys::command("/bin/sh");
    rt::sys::arg(&mut cmd, "-c");
    rt::sys::arg(&mut cmd, "kill -$1 $$; exit 0");
    rt::sys::arg(&mut cmd, "sh");
    rt::sys::arg(&mut cmd, &rt::text(&[&n]));
    if grouped {
        rt::sys::timeout(&mut cmd, 10000000000);
    }
    cmd
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Whether `status` is a child the default action of `sig` ended.
#[cfg(test)]
pub fn died_of(status: Exit, sig: Signal) -> bool {
    match status {
        Exit::Signal(number) => number as i32 == rt::Signal::number(sig),
        _ => false,
    }
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Changes this thread's mask by `how` with `sigs` and answers the mask it had.
#[cfg(test)]
pub(crate) fn mask_signals(how: i32, sigs: &Vec<Signal>) -> SigSet {
    let mut set: SigSet = rt::sys::signals_tests::set_of(sigs);
    let mut had: SigSet = SigSet { words: [0u64; 16] };
    let _ = rt::raw::sys::proc_sys::sigmask(how, &mut set, &mut had);
    had
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Puts back the dispositions [[swap_handlers]] answered.
#[cfg(test)]
pub(crate) fn restore_handlers(sigs: &Vec<Signal>, had: &Vec<u64>) {
    for i in 0..sigs.len() as u64 {
        let _ =
            rt::raw::sys::proc_sys::signal(rt::Signal::number(sigs[i as usize]), had[i as usize]);
    }
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Puts back the mask [[mask_signals]] answered.
#[cfg(test)]
pub(crate) fn restore_mask(had: SigSet) {
    let mut set: SigSet = had;
    let mut was: SigSet = SigSet { words: [0u64; 16] };
    let _ = rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_SETMASK, &mut set, &mut was);
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Sets `sigs` to `handler` and answers the dispositions they had, in order, for [[restore_handlers]].
#[cfg(test)]
pub(crate) fn swap_handlers(sigs: &Vec<Signal>, handler: u64) -> Vec<u64> {
    let mut had: Vec<u64> = Vec::new();
    for i in 0..sigs.len() as u64 {
        had.push(rt::raw::sys::proc_sys::signal(
            rt::Signal::number(sigs[i as usize]),
            handler,
        ));
    }
    had
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Whether `status` is a child that exited `0`: the signal it raised did not end it.
#[cfg(test)]
pub(crate) fn exited_zero(status: Exit) -> bool {
    match status {
        Exit::Code(code) => code == 0,
        _ => false,
    }
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// `sigs` as one `SigSet`.
#[cfg(test)]
pub(crate) fn set_of(sigs: &Vec<Signal>) -> SigSet {
    let mut set: SigSet = SigSet { words: [0u64; 16] };
    for i in 0..sigs.len() as u64 {
        set.words[0] = set.words[0] | (1u64 << (rt::Signal::number(sigs[i as usize]) - 1) as u64);
    }
    set
}
