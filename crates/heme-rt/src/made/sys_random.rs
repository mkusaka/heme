//! Translated from `std.sys.random`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/rand.blood
/// A deterministic `Random` for tests: `bytes(n)` is always the first `n` bytes of one fixed
/// stream (SplitMix64 from seed 0, eight bytes a word, high byte first), so the same test gets the
/// same draws on every run. It holds no state, so two calls give the same bytes: a test that needs
/// a stream that moves on between calls waits on layer state.
pub struct Fixed;
impl Fixed {
    pub fn provide() -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self);
        RANDOM.provide(layer)
    }
}
impl Random for Fixed {
    fn bytes(&self, n: u64) -> Result<Vec<u8>, Errno> {
        Ok(rt::rand::stream_bytes(0, n))
    }
}

// std/rand.blood
/// The operating system's cryptographic random source: `BCryptGenRandom` on Windows, and
/// `getentropy` in steps of at most 256 bytes on POSIX.
pub struct Live;
impl Live {
    pub fn provide() -> Option<rt::service::Provided> {
        RANDOM.active()?;
        Some(RANDOM.provide(std::sync::Arc::new(Self)))
    }
}
impl Random for Live {
    fn bytes(&self, n: u64) -> Result<Vec<u8>, Errno> {
        let mut out: Vec<u8> = Vec::with_capacity(n as usize);
        {
            {
                let mut left: u64 = n;
                loop {
                    if left == 0 {
                        break;
                    }
                    let step: u64 = if left > rt::RAND_MAX_ENTROPY {
                        rt::RAND_MAX_ENTROPY
                    } else {
                        left
                    };
                    rt::rand_entropy_into(step, &mut out)?;
                    {
                        left = left - step;
                        continue;
                    };
                }
            }
        }
        Ok(out)
    }
}

// std/rand.blood
/// `n` bytes, each of the 256 values equally likely and independent of every earlier call.
/// The system layer fails with the operating system's error when it cannot answer.
pub fn bytes(n: u64) -> Result<Vec<u8>, Errno> {
    match RANDOM.active() {
        Some(layer) => layer.bytes(n),
        None => Live.bytes(n),
    }
}
