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

/// How a block with a `defer` was left. The deferred action runs before the program goes on there.
pub enum Flow<V, R, E, J> {
    /// The end of the block, with its value.
    Value(V),
    /// `return`, or an error that leaves the function.
    Return(R),
    /// An error for the `try` around the block.
    Fail(E),
    /// `break` or `continue` of the loop around the block.
    Loop(J),
}
/// Where a loop goes on after [`Flow::Loop`].
pub enum Jump {
    Break,
    Continue,
}
