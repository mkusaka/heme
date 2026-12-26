//! Blood's `defer f(move x)` as a guard.

use std::ops::{Deref, DerefMut};

/// Owns a value and hands it to a closing function when the scope ends.
#[derive(Debug)]
pub struct Scoped<T, F: FnMut(T)> {
    value: Option<T>,
    close: F,
}

impl<T, F: FnMut(T)> Scoped<T, F> {
    pub fn new(value: T, close: F) -> Self {
        Self {
            value: Some(value),
            close,
        }
    }

    /// Take the value back; nothing is closed.
    pub fn release(mut self) -> T {
        self.value.take().expect("the value lives until drop")
    }
}

impl<T, F: FnMut(T)> Deref for Scoped<T, F> {
    type Target = T;
    fn deref(&self) -> &T {
        self.value.as_ref().expect("the value lives until drop")
    }
}

impl<T, F: FnMut(T)> DerefMut for Scoped<T, F> {
    fn deref_mut(&mut self) -> &mut T {
        self.value.as_mut().expect("the value lives until drop")
    }
}

impl<T, F: FnMut(T)> Drop for Scoped<T, F> {
    fn drop(&mut self) {
        if let Some(v) = self.value.take() {
            (self.close)(v);
        }
    }
}
