//! Translated from `std.option_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/option_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_note(id: u64, tag: &str) -> OwnedNote {
    let body = rt::str_concat("owned-note-payload-beyond-inline-", tag);
    OwnedNote {
        id,
        body,
        tags: vec![id, id + 10, id + 20],
    }
}

// std/option_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn unwrap_or_zero_alloc(
    present: Option<OwnedNote>,
    fb1: OwnedNote,
    absent: Option<OwnedNote>,
    fb2: OwnedNote,
) -> (u64, u64, u64, u64) {
    let _budget = AllocBudget::new(0);
    let a = present.unwrap_or(fb1);
    let b = absent.unwrap_or(fb2);
    (
        a.id,
        a.body.len() as u64 + a.tags.len() as u64,
        b.id,
        b.body.len() as u64 + b.tags.len() as u64,
    )
}

// std/option_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn get_tok_or_zero(o: Option<Tok>) -> u64 {
    match 'try_1: {
        Ok(rt::option_tests::consume_tok(match rt::option_::get(o) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(NotFound {}) => 0,
    }
}

// std/option_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn option_take_zero_alloc(
    a: Option<u64>,
    b: Option<Str>,
    c: Option<Tok>,
) -> (u64, u64, u64, bool) {
    let _budget = AllocBudget::new(0);
    let mut sa = a;
    let mut sb = b;
    let mut sc = c;
    let ta = rt::option_::take(&mut sa);
    let tb = rt::option_::take(&mut sb);
    let tc = rt::option_::take(&mut sc);
    let emptied = sa.is_none() && sb.is_none() && sc.is_none();
    let _ = rt::option_tests::get_tok_or_zero(sc);
    let na = ta.unwrap_or(0);
    let nb = match tb {
        Some(s) => s.len() as u64,
        None => 0,
    };
    let nc = rt::option_tests::get_tok_or_zero(tc);
    (na, nb, nc, emptied)
}

// std/option_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn consume_tok(t: Tok) -> u64 {
    let Tok { n } = t;
    n
}
