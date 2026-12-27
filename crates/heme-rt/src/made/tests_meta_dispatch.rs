//! Translated from `std.tests.meta_dispatch`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/meta/dispatch_tests.blood
#[cfg(test)]
pub trait Fx: Sized {
    fn fx_name(&self) -> Str;
    fn fx_process(&mut self, acc: &mut u64);
    fn fx_finish(self) -> u64;
    fn fx_boom(&self) -> Result<u64, FxErr>;
    fn fx_scale(&mut self, by: u64, leftover: &mut u64);
    fn fx_double(self) -> Self;
}

// std/meta/dispatch_tests.blood
#[cfg(test)]
impl Fx for Chorus {
    fn fx_name(&self) -> Str {
        Str::lit("chorus")
    }
    fn fx_process(&mut self, acc: &mut u64) {
        self.gain += *acc;
        *acc = self.gain;
    }
    fn fx_finish(self) -> u64 {
        self.gain
    }
    fn fx_boom(&self) -> Result<u64, FxErr> {
        if self.live {
            Ok(self.gain)
        } else {
            Err(FxErr::Dead)
        }
    }
    fn fx_scale(&mut self, by: u64, leftover: &mut u64) {
        self.gain *= by;
        *leftover = self.gain;
    }
    fn fx_double(self) -> Chorus {
        Chorus {
            gain: self.gain * 2,
            live: self.live,
        }
    }
}

// std/meta/dispatch_tests.blood
#[cfg(test)]
impl Fx for Delay {
    fn fx_name(&self) -> Str {
        Str::lit("delay")
    }
    fn fx_process(&mut self, acc: &mut u64) {
        self.ms += *acc;
        *acc = self.ms;
    }
    fn fx_finish(self) -> u64 {
        self.ms
    }
    fn fx_boom(&self) -> Result<u64, FxErr> {
        if self.ms > 0 {
            Ok(self.ms)
        } else {
            Err(FxErr::Quiet)
        }
    }
    fn fx_scale(&mut self, by: u64, leftover: &mut u64) {
        self.ms *= by;
        *leftover = self.ms;
    }
    fn fx_double(self) -> Delay {
        Delay { ms: self.ms * 2 }
    }
}

// std/meta/dispatch_tests.blood
#[cfg(test)]
impl Fx for Reverb {
    fn fx_name(&self) -> Str {
        Str::lit("reverb")
    }
    fn fx_process(&mut self, acc: &mut u64) {
        self.tail += *acc;
        *acc = self.tail;
    }
    fn fx_finish(self) -> u64 {
        self.tail
    }
    fn fx_boom(&self) -> Result<u64, FxErr> {
        Ok(self.tail)
    }
    fn fx_scale(&mut self, by: u64, leftover: &mut u64) {
        self.tail *= by;
        *leftover = self.tail;
    }
    fn fx_double(self) -> Reverb {
        Reverb {
            tail: self.tail * 2,
        }
    }
}

// std/meta/dispatch_tests.blood
#[cfg(test)]
pub trait DispatchMix {
    fn mix(&self, inner_0: f32) -> f32;
}

// std/meta/dispatch_tests.blood
#[cfg(test)]
impl DispatchMix for f32 {
    fn mix(&self, inner_0: f32) -> f32 {
        *self * inner_0
    }
}

// std/meta/dispatch_tests.blood
#[cfg(test)]
pub trait DispatchBump {
    fn bump(&mut self, delta: i64) -> i64;
}

// std/meta/dispatch_tests.blood
#[cfg(test)]
impl DispatchBump for i64 {
    fn bump(&mut self, delta: i64) -> i64 {
        *self += delta;
        *self
    }
}

// std/meta/dispatch_tests.blood
#[cfg(test)]
pub trait Step {
    fn step(&mut self, delta: u64) -> Result<u64, StepErr>;
    fn peek(&self) -> u64;
}

// std/meta/dispatch_tests.blood
#[cfg(test)]
impl Step for StepBox {
    fn step(&mut self, delta: u64) -> Result<u64, StepErr> {
        self.count += delta;
        self.last = delta;
        if self.count >= 10 {
            return Err(StepErr::Boom);
        }
        Ok(self.count)
    }
    fn peek(&self) -> u64 {
        self.count
    }
}
