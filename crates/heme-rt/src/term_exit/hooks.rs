//! Ends of the process that Blood's compiler ties to this module: a trap calls `te_restore_abnormal_exit` before it
//! exits, and the handler of a crash calls `te_restore_abnormal_exit_async` before it raises the signal again. Here a trap
//! is a panic. Written by hand; `te_root_hooks` stands for Blood's function of this name, which only keeps the entry
//! points alive, and is called when the state is made.
use super::*;
use std::cell::UnsafeCell;
use std::sync::Once;
use std::sync::atomic::AtomicBool;
