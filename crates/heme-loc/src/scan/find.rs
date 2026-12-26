//! Search for the next byte of a small set.

/// A set of bytes to stop at.
pub struct Needles([bool; 256]);

impl Needles {
    pub fn new(set: &[u8]) -> Needles {
        let mut t = [false; 256];
        for b in set {
            t[usize::from(*b)] = true;
        }
        Needles(t)
    }
    pub fn find(&self, d: &[u8], from: usize) -> Option<usize> {
        let n = d[from..].iter().position(|b| self.0[usize::from(*b)])?;
        Some(from + n)
    }
}
