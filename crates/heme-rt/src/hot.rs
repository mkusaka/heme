//! `std.hot` as far as `pkg/terminal` names it: boxes behind handles, for the event of a Windows console. No other system
//! reaches these functions.
use std::marker::PhantomData;

pub struct BoxKey<T>(PhantomData<fn(T)>);
impl<T> Clone for BoxKey<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for BoxKey<T> {}
pub struct BoxTicket<T>(PhantomData<T>);
pub struct BoxLease<T>(PhantomData<T>);
pub enum BoxClaim<T> {
    Claimed(T),
    Invalid,
    Busy,
}
pub const fn box_key<T>() -> BoxKey<T> {
    BoxKey(PhantomData)
}
pub fn try_box_ticket<T>(_raw: u64, _key: BoxKey<T>) -> BoxClaim<BoxTicket<T>> {
    crate::service::undefined("std.hot.try_box_ticket")
}
pub fn box_open<T>(_ticket: BoxTicket<T>) -> (BoxLease<T>, T) {
    crate::service::undefined("std.hot.box_open")
}
pub fn box_restore<T>(_lease: BoxLease<T>, _value: T) {
    crate::service::undefined("std.hot.box_restore")
}
pub fn box_retire<T>(_lease: BoxLease<T>) {
    crate::service::undefined("std.hot.box_retire")
}
pub fn try_box_new_shared_with_key<T>(_value: T, _key: BoxKey<T>) -> Result<u64, T> {
    crate::service::undefined("std.hot.try_box_new_shared_with_key")
}
