//! `std.json`: the entry points. The writers are translated.
pub use crate::made::json::*;

/// What [`encode`] writes: anything with `std.Json`, and text that is only borrowed.
pub trait Encode {
    fn write(&self, out: &mut [u8], at: &mut u64);
}
impl<T: crate::Json> Encode for T {
    fn write(&self, out: &mut [u8], at: &mut u64) {
        self.to_json(out, at);
    }
}
impl Encode for str {
    fn write(&self, out: &mut [u8], at: &mut u64) {
        put_str(out, at, self);
    }
}
