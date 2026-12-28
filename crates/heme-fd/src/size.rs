//! `apps/bfd/size.blood`.
use crate::*;

/// One size constraint: an inclusive minimum, an inclusive maximum, or both the same (exact).
#[derive(Clone, Copy, Debug)]
pub(crate) struct SizeRange {
pub(crate) min: Option<u64>,
pub(crate) max: Option<u64>,
}

/// `value * 10 + digit`, or `.None` when that leaves `u64`.
pub(crate) fn size_push_digit(value: u64, digit: u64) -> Option<u64> {
let next: u64 = match 'try_1: {
Ok(match (match value.checked_mul(10).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }).checked_add(digit).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_1 Err(e) })
} { Ok(v) => v, Err(Overflow {  }) => return None, };
Some(next)
}

/// The multiplier `unit` names, lowercased: `b`, `k`, `m`, `g`, `t` and their `i` binary
/// forms, each optionally followed by a trailing `b`.
pub(crate) fn size_multiplier(unit: &str) -> Option<u64> {
let n: u64 = unit.len() as u64;
if n == 0 {
return None;
}
let head: u8 = unit.as_bytes()[0];
if head == b'b' {
return if n == 1 {
Some(1)
} else {
None
};
}
let (decimal, binary): (u64, u64) = match head {
b'k' => (1_000, 1024),
b'm' => (1_000_000, 1_048_576),
b'g' => (1_000_000_000, 1_073_741_824),
b't' => (1_000_000_000_000, 1_099_511_627_776),
_ => return None,
};
let mut i: u64 = 1;
let mut mult: u64 = decimal;
if i < n && unit.as_bytes()[i as usize] == b'i' {
mult = binary;
i += 1;
}
if i < n && unit.as_bytes()[i as usize] == b'b' {
i += 1;
}
if i != n {
return None;
}
Some(mult)
}

/// Parses one `-S` value. `Some` is the constraint; `None` is every spelling `fd` refuses
/// (no sign but no number, a missing unit, an unknown prefix, a value past `u64`).
pub fn parse_size(spec: &str) -> Option<SizeRange> {
let s: Str = rt::owned(&spec);
let n: u64 = s.len() as u64;
if n == 0 {
return None;
}
let first: u8 = s.as_bytes()[0];
let max_side: bool = first == b'-';
let min_side: bool = first == b'+';
let mut at: u64 = if max_side || min_side {
1
} else {
0
};
let digits_start: u64 = at;
let mut value: u64 = 0;
while at < n && s.as_bytes()[at as usize].is_ascii_digit() {
let Some(next) = size_push_digit(value, (s.as_bytes()[at as usize] - b'0') as u64) else {
return None;
};
value = next;
at += 1;
}
if at == digits_start {
return None;
}
if at >= n {
return None;
}
let unit: Str = rt::text::lower(&Str::from(&s[at as usize..n as usize]));
let Some(mult) = size_multiplier(&unit) else {
return None;
};
let size: u64 = match value.checked_mul(mult).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
if max_side {
Some(SizeRange { min: None, max: Some(size) })
} else if min_side {
Some(SizeRange { min: Some(size), max: None })
} else {
Some(SizeRange { min: Some(size), max: Some(size) })
}
}

/// Whether `range` admits a file of `len` bytes.
pub(crate) fn size_range_ok(range: SizeRange, len: u64) -> bool {
let min_ok: bool = match range.min {
Some(lo) => len >= lo,
None => true,
};
let max_ok: bool = match range.max {
Some(hi) => len <= hi,
None => true,
};
min_ok && max_ok
}

/// Whether every `-S` filter admits `len`, as `fd` reads repeated `-S` as one conjunction
/// (`-S +100b -S -2k` is files between 100 and 2000 bytes); no filter at all admits every size.
pub fn size_ok(ranges: &[SizeRange], len: u64) -> bool {
for i in 0..ranges.len() as u64 {
if !size_range_ok(ranges[i as usize], len) {
return false;
}
}
true
}
