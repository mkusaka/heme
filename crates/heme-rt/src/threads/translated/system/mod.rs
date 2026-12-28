//! By hand: the calls of the system, the words of a thread and of the process, and the records behind the addresses that Blood uses. All
//! memory that the translated code reaches through a number is reached here.
pub(crate) mod hand;
pub(crate) mod os;
#[cfg(not(loom))]
pub mod over;
#[cfg(not(loom))]
mod poll;
pub(crate) mod regions;
pub(crate) mod structs;
