//! Translated from `std.json.Cursor`.
use crate::json::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/json/cursor.blood
impl Cursor<'_> {
    /// Creates a zero-allocation cursor positioned at byte 0 of `src`.
    #[inline]
    pub fn new(src: &[u8]) -> Cursor<'_> {
        Cursor {
            src,
            at: 0,
            depth: 0,
            state: CursorState::Value,
            valid: false,
        }
    }
}

// std/json/cursor.blood
impl Cursor<'_> {
    /// Streams the next top-level JSON document from an NDJSON or concatenated-JSON stream, returning
    /// a bounded child `Cursor` over that document and advancing `c` past it. Returns `Option.None`
    /// once only RFC 8259 whitespace remains. Strictly validates RFC 8259 and `MAX_DEPTH` with zero
    /// heap allocations.
    pub fn next_doc(&mut self) -> Result<Option<Cursor<'_>>, Bad> {
        if !matches!(self.state, CursorState::Value) {
            return Err(rt::cursor_not_value_err(self.at));
        }
        if self.valid && self.at == 0 && !self.src.is_empty() {
            self.at = self.src.len() as u64;
            return Ok(Some(Cursor {
                src: self.src,
                at: 0,
                depth: self.depth,
                state: CursorState::Value,
                valid: true,
            }));
        }
        let start: u64 = rt::json::skip_ws(self.src, self.at);
        if start >= self.src.len() as u64 {
            self.at = start;
            return Ok(None);
        }
        let mut end: u64 = start;
        rt::skip_value_core(self.src, &mut end, self.depth, self.scalar_delim())?;
        self.at = end;
        Ok(Some(Cursor {
            src: &self.src[start as usize..end as usize],
            at: 0,
            depth: self.depth,
            state: CursorState::Value,
            valid: true,
        }))
    }
}

// std/json/cursor.blood
impl Cursor<'_> {
    /// Current byte offset within the cursor's slice.
    #[inline]
    pub fn offset(self) -> u64 {
        self.at
    }
}

// std/json/cursor.blood
impl Cursor<'_> {
    #[inline(always)]
    pub(crate) fn scalar_delim(self) -> ScalarDelim {
        rt::delim_for_depth(self.depth)
    }
}
