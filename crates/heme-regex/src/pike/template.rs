//! `pkg/regex/pike/template.blood`.
use crate::*;

#[inline]
pub(crate) fn tpl_is_ident(b: u8) -> bool {
(b >= b'0' && b <= b'9') || (b >= b'A' && b <= b'Z') || (b >= b'a' && b <= b'z') || b == b'_'
}

/// Braced references can contain Unicode and punctuation; bare `$name` ends at
/// the first byte outside the ASCII identifier alphabet.
pub(crate) fn tpl_braced_end(d: &[u8], start: u64) -> u64 {
let mut end = start;
while end < d.len() as u64 {
let b = d[end as usize];
if b < 128 && !tpl_is_ident(b) && b != b'.' && b != b'[' && b != b']' {
break;
}
end += 1;
}
end
}

/// Parse an all-ASCII-digit non-empty token into a `u64`, or `None` if non-numeric / overflowing.
pub(crate) fn tpl_parse_index(s: &str) -> Option<u64> {
if s.is_empty() {
return None;
}
let mut val: u64 = 0;
for i in 0..s.len() as u64 {
let b: u8 = s.as_bytes()[i as usize];
if b < b'0' || b > b'9' {
return None;
}
let d: u64 = (b - 48) as u64;
if val > (u64::MAX - d) / 10 {
return None;
}
val = val * 10 + d;
}
Some(val)
}

pub(crate) fn tpl_push_ref(out: &mut Bytes, key: &str, hay: &[u8], caps: &Captures, name_map: &mut Map<Str, u64>, name_map_ready: &mut bool) {
let hit: Option<Span> = match tpl_parse_index(key) {
Some(idx) => caps.get(idx),
None => if caps.names.len() > 16 {
if !*name_map_ready {
for i in 0u64..caps.names.len() as u64 {
let nm = &caps.names[i as usize];
if !nm.is_empty() && matches!(name_map.lookup_str(nm), None) {
name_map.insert(rt::owned(&nm), i + 1);
}
}
*name_map_ready = true;
}
match name_map.lookup_str(key) {
Some(idx) => caps.get(idx),
None => None,
}
} else {
caps.name(key)
},
};
if let Some(sp) = hit {
if sp.hi <= hay.len() as u64 {
rt::push_bytes(out, &hay[sp.lo as usize..sp.hi as usize]);
}
}
}

/// Expand replacement template `tpl` into a fresh `Bytes` (`$$`, `$0`, `$1`, `$name`, `${...}`).
/// Leaves unclosed `${` literal and expands unmatched or unknown groups to empty string.
pub fn expand_template(tpl: &str, hay: &[u8], caps: &Captures) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(tpl.len());
expand_template_into(tpl, hay, caps, &mut out);
out
}

/// Append expanded replacement template `tpl` to `out` (`$$`, `$0`, `$1`, `$name`, `${...}`).
pub fn expand_template_into(tpl: &str, hay: &[u8], caps: &Captures, out: &mut Bytes) {
let tb = tpl.as_bytes();
let mut name_map: Map<Str, u64> = rt::Map::<Str, u64>::new();
let mut name_map_ready: bool = false;
let mut at: u64 = 0;
while at < tb.len() as u64 {
let dollar: u64 = if (tb.len() as u64).wrapping_sub(at) >= 64 {
rt::bytes::find_byte(tb, at, tb.len() as u64, 36)
} else {
let mut p: u64 = at;
while p < tb.len() as u64 && tb[p as usize] != 36 {
p = p.wrapping_add(1);
}
p
};
if dollar > at {
rt::push_bytes(out, &tb[at as usize..dollar as usize]);
at = dollar;
if at >= tb.len() as u64 {
break;
}
}
if at.wrapping_add(1) >= tb.len() as u64 {
rt::push_byte(out, 36);
break;
}
let nb: u8 = tb[at.wrapping_add(1) as usize];
if nb >= 48 && nb <= 57 && (at.wrapping_add(2) >= tb.len() as u64 || !tpl_is_ident(tb[at.wrapping_add(2) as usize])) {
if let Some(sp) = caps.get(nb.wrapping_sub(48) as u64) {
if sp.hi <= hay.len() as u64 {
rt::push_bytes(out, &hay[sp.lo as usize..sp.hi as usize]);
}
}
at = at.wrapping_add(2);
} else if nb == 36 {
rt::push_byte(out, 36);
at = at.wrapping_add(2);
} else if nb == b'{' {
let end = tpl_braced_end(tb, at.wrapping_add(2));
if end > at.wrapping_add(2) && end < tb.len() as u64 && tb[end as usize] == b'}' {
tpl_push_ref(out, &tpl[at.wrapping_add(2) as usize..end as usize], hay, caps, &mut name_map, &mut name_map_ready);
at = end.wrapping_add(1);
} else {
rt::push_byte(out, b'$');
at = at.wrapping_add(1);
}
} else if tpl_is_ident(nb) {
let mut end: u64 = at.wrapping_add(2);
while end < tb.len() as u64 && tpl_is_ident(tb[end as usize]) {
end = end.wrapping_add(1);
}
tpl_push_ref(out, &tpl[at.wrapping_add(1) as usize..end as usize], hay, caps, &mut name_map, &mut name_map_ready);
at = end;
} else {
rt::push_byte(out, 36);
at = at.wrapping_add(1);
}
}
}

/// Whether `tpl` references any numbered or named capture group beyond group `0` (`$0`, `$00`, `${0}`, `${00}`).
pub fn template_needs_captures(tpl: &str) -> bool {
let tb = tpl.as_bytes();
let mut at: u64 = 0;
while at < tb.len() as u64 {
let dollar: u64 = rt::bytes::find_byte(tb, at, tb.len() as u64, b'$');
if dollar + 1 >= tb.len() as u64 {
break;
}
at = dollar;
let nb: u8 = tb[(at + 1) as usize];
if nb == b'$' {
at += 2;
} else if nb == b'{' {
let end = tpl_braced_end(tb, at + 2);
if end > at + 2 && end < tb.len() as u64 && tb[end as usize] == b'}' {
match tpl_parse_index(&tpl[(at + 2) as usize..end as usize]) {
Some(idx) => if idx > 0 {
return true;
},
None => return true,
}
at = end + 1;
} else {
at += 1;
}
} else if tpl_is_ident(nb) {
let mut end: u64 = at + 2;
while end < tb.len() as u64 && tpl_is_ident(tb[end as usize]) {
end += 1;
}
match tpl_parse_index(&tpl[(at + 1) as usize..end as usize]) {
Some(idx) => if idx > 0 {
return true;
},
None => return true,
}
at = end;
} else {
at += 1;
}
}
false
}

/// Validate replacement template `tpl` against `names` (1-based slice) and explicit `captures`
/// count, refusing unclosed `${`, empty `${}`, out-of-range group indices, and unknown names.
pub fn validate_template(tpl: &str, names: &[Str], captures: u64) -> Result<(), Refused> {
let mut name_set: rt::Set<Str> = rt::Set::<Str>::new();
let mut name_set_ready: bool = false;
let mut at: u64 = 0;
while at < tpl.len() as u64 {
if tpl.as_bytes()[at as usize] != 36 || at + 1 >= tpl.len() as u64 {
at = at + 1;
continue;
}
let nb: u8 = tpl.as_bytes()[(at + 1) as usize];
if nb == 36 {
at = at + 2;
continue;
}
let mut key_lo: u64 = at + 1;
let mut key_hi: u64 = at + 1;
let mut next_at: u64 = at + 1;
if nb == 123 {
// The key alphabet `expand_template_into` and `template_needs_captures` read, so a
// `${a-b}` is refused here exactly where expansion would leave it literal.
let tb = tpl.as_bytes();
let end: u64 = tpl_braced_end(tb, at + 2);
if end >= tpl.len() as u64 || tpl.as_bytes()[end as usize] != b'}' {
return Err(Refused { from: at, to: tpl.len() as u64, why: Str::lit("unclosed `${` capture reference in replacement template") });
}
if end == at + 2 {
return Err(Refused { from: at, to: end + 1, why: Str::lit("empty `${}` capture reference in replacement template") });
}
key_lo = at + 2;
key_hi = end;
next_at = end + 1;
} else if tpl_is_ident(nb) {
let mut end: u64 = at + 2;
while end < tpl.len() as u64 && tpl_is_ident(tpl.as_bytes()[end as usize]) {
end = end + 1;
}
key_lo = at + 1;
key_hi = end;
next_at = end;
} else {
at = at + 1;
continue;
}
let key = &tpl[key_lo as usize..key_hi as usize];
match tpl_parse_index(key) {
Some(idx) => {
if idx > captures {
return Err(Refused { from: at, to: next_at, why: Str::lit("capture group index out of range in replacement template") });
}
},
None => {
let found: bool = if names.len() > 16 {
if !name_set_ready {
for i in 0u64..names.len() as u64 {
if !names[i as usize].is_empty() {
let _ = name_set.insert(names[i as usize].clone());
}
}
name_set_ready = true;
}
name_set.contains(key)
} else {
let hit: bool = 'find_12: { for i in 0u64..names.len() as u64 {
if names[i as usize] == *key {
break 'find_12 true;
}
}
false
 };
hit
};
if !found {
return Err(Refused { from: at, to: next_at, why: Str::lit("unknown capture group name in replacement template") });
}
},
}
at = next_at;
}
Ok(())
}
