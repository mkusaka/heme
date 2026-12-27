//! Replacement template parsing, expansion, and validation (`tpl_*`, `expand_template*`,
//! `template_needs_captures`, and `validate_template`) for `pkg/regex/pike.blood`.
use crate::*;
use std::collections::{HashMap, HashSet};

#[inline]
pub(crate) fn tpl_is_ident(b: u8) -> bool {
    b.is_ascii_digit() || b.is_ascii_uppercase() || b.is_ascii_lowercase() || b == b'_'
}

/// Braced references can contain Unicode and punctuation; bare `$name` ends at
/// the first byte outside the ASCII identifier alphabet.
pub(crate) fn tpl_braced_end(d: &[u8], start: usize) -> usize {
    let mut end = start;
    while end < d.len() {
        let b = d[end];
        if b < 128 && !tpl_is_ident(b) && b != b'.' && b != b'[' && b != b']' {
            break;
        }
        end += 1;
    }
    end
}

/// Parse an all-ASCII-digit non-empty token into a `u64`, or `None` if non-numeric / overflowing.
pub(crate) fn tpl_parse_index(s: &str) -> Option<usize> {
    if s.is_empty() {
        return None;
    }
    let mut val: usize = 0;
    for i in 0..s.len() {
        let b = s.as_bytes()[i];
        if !b.is_ascii_digit() {
            return None;
        }
        let d = (b - 48) as usize;
        if val > (usize::MAX - d) / 10 {
            return None;
        }
        val = val * 10 + d;
    }
    Some(val)
}

pub(crate) fn tpl_push_ref(
    out: &mut Vec<u8>,
    key: &str,
    hay: &[u8],
    caps: &Captures,
    name_map: &mut HashMap<String, usize>,
    name_map_ready: &mut bool,
) {
    let hit: Option<Span> = match tpl_parse_index(key) {
        Some(idx) => caps.get(idx),
        None => {
            if caps.names.len() > 16 {
                if !*name_map_ready {
                    for i in 0..caps.names.len() {
                        let nm = &caps.names[i];
                        if !nm.is_empty() && name_map.get(nm).copied().is_none() {
                            name_map.insert(nm.to_string(), i + 1);
                        }
                    }
                    *name_map_ready = true;
                }
                match name_map.get(key).copied() {
                    Some(idx) => caps.get(idx),
                    None => None,
                }
            } else {
                caps.name(key)
            }
        }
    };
    if let Some(sp) = hit
        && sp.hi <= hay.len()
    {
        out.extend_from_slice(&hay[sp.lo..sp.hi]);
    }
}

/// Expand replacement template `tpl` into a fresh `Bytes` (`$$`, `$0`, `$1`, `$name`, `${...}`).
/// Leaves unclosed `${` literal and expands unmatched or unknown groups to empty string.
pub fn expand_template(tpl: &str, hay: &[u8], caps: &Captures) -> Vec<u8> {
    let mut out = Vec::with_capacity(tpl.len());
    expand_template_into(tpl, hay, caps, &mut out);
    out
}

/// Append expanded replacement template `tpl` to `out` (`$$`, `$0`, `$1`, `$name`, `${...}`).
pub fn expand_template_into(tpl: &str, hay: &[u8], caps: &Captures, out: &mut Vec<u8>) {
    let tb = tpl.as_bytes();
    let mut name_map = HashMap::new();
    let mut name_map_ready = false;
    let mut at: usize = 0;
    while at < tb.len() {
        let dollar: usize = if tb.len().wrapping_sub(at) >= 64 {
            find_byte(tb, at, tb.len(), 36)
        } else {
            let mut p = at;
            while p < tb.len() && tb[p] != 36 {
                p = p.wrapping_add(1);
            }
            p
        };
        if dollar > at {
            out.extend_from_slice(&tb[at..dollar]);
            at = dollar;
            if at >= tb.len() {
                break;
            }
        }
        if at.wrapping_add(1) >= tb.len() {
            out.push(36);
            break;
        }
        let nb = tb[at.wrapping_add(1)];
        if (48..=57).contains(&nb)
            && (at.wrapping_add(2) >= tb.len() || !tpl_is_ident(tb[at.wrapping_add(2)]))
        {
            if let Some(sp) = caps.get(nb.wrapping_sub(48) as usize)
                && sp.hi <= hay.len()
            {
                out.extend_from_slice(&hay[sp.lo..sp.hi]);
            }
            at = at.wrapping_add(2);
        } else if nb == 36 {
            out.push(36);
            at = at.wrapping_add(2);
        } else if nb == b'{' {
            let end = tpl_braced_end(tb, at.wrapping_add(2));
            if end > at.wrapping_add(2) && end < tb.len() && tb[end] == b'}' {
                tpl_push_ref(
                    out,
                    &tpl[at.wrapping_add(2)..end],
                    hay,
                    caps,
                    &mut name_map,
                    &mut name_map_ready,
                );
                at = end.wrapping_add(1);
            } else {
                out.push(b'$');
                at = at.wrapping_add(1);
            }
        } else if tpl_is_ident(nb) {
            let mut end = at.wrapping_add(2);
            while end < tb.len() && tpl_is_ident(tb[end]) {
                end = end.wrapping_add(1);
            }
            tpl_push_ref(
                out,
                &tpl[at.wrapping_add(1)..end],
                hay,
                caps,
                &mut name_map,
                &mut name_map_ready,
            );
            at = end;
        } else {
            out.push(36);
            at = at.wrapping_add(1);
        }
    }
}

/// Whether `tpl` references any numbered or named capture group beyond group `0` (`$0`, `$00`, `${0}`, `${00}`).
pub fn template_needs_captures(tpl: &str) -> bool {
    let tb = tpl.as_bytes();
    let mut at: usize = 0;
    while at < tb.len() {
        let dollar = find_byte(tb, at, tb.len(), b'$');
        if dollar + 1 >= tb.len() {
            break;
        }
        at = dollar;
        let nb = tb[at + 1];
        if nb == b'$' {
            at += 2;
        } else if nb == b'{' {
            let end = tpl_braced_end(tb, at + 2);
            if end > at + 2 && end < tb.len() && tb[end] == b'}' {
                match tpl_parse_index(&tpl[at + 2..end]) {
                    Some(idx) => {
                        if idx > 0 {
                            return true;
                        }
                    }
                    None => {
                        return true;
                    }
                }
                at = end + 1;
            } else {
                at += 1;
            }
        } else if tpl_is_ident(nb) {
            let mut end = at + 2;
            while end < tb.len() && tpl_is_ident(tb[end]) {
                end += 1;
            }
            match tpl_parse_index(&tpl[at + 1..end]) {
                Some(idx) => {
                    if idx > 0 {
                        return true;
                    }
                }
                None => {
                    return true;
                }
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
pub fn validate_template(tpl: &str, names: &[String], captures: usize) -> Result<(), Refused> {
    let mut name_set = HashSet::new();
    let mut name_set_ready = false;
    let mut at: usize = 0;
    while at < tpl.len() {
        if tpl.as_bytes()[at] != 36 || at + 1 >= tpl.len() {
            at += 1;
            continue;
        }
        let nb = tpl.as_bytes()[at + 1];
        if nb == 36 {
            at += 2;
            continue;
        }

        let (key_lo, key_hi, next_at) = if nb == 123 {
            // The key alphabet `expand_template_into` and `template_needs_captures` read, so a
            // `${a-b}` is refused here exactly where expansion would leave it literal.
            let tb = tpl.as_bytes();
            let end = tpl_braced_end(tb, at + 2);
            if end >= tpl.len() || tpl.as_bytes()[end] != b'}' {
                return Err(Refused {
                    from: at,
                    to: tpl.len(),
                    why: "unclosed `${` capture reference in replacement template".to_string(),
                });
            }
            if end == at + 2 {
                return Err(Refused {
                    from: at,
                    to: end + 1,
                    why: "empty `${}` capture reference in replacement template".to_string(),
                });
            }
            (at + 2, end, end + 1)
        } else if tpl_is_ident(nb) {
            let mut end = at + 2;
            while end < tpl.len() && tpl_is_ident(tpl.as_bytes()[end]) {
                end += 1;
            }
            (at + 1, end, end)
        } else {
            at += 1;
            continue;
        };
        let key = &tpl[key_lo..key_hi];
        match tpl_parse_index(key) {
            Some(idx) => {
                if idx > captures {
                    return Err(Refused {
                        from: at,
                        to: next_at,
                        why: "capture group index out of range in replacement template".to_string(),
                    });
                }
            }
            None => {
                let found = if names.len() > 16 {
                    if !name_set_ready {
                        for i in 0..names.len() {
                            if !names[i].is_empty() {
                                let _ = name_set.insert(names[i].clone());
                            }
                        }
                        name_set_ready = true;
                    }
                    name_set.contains(key)
                } else {
                    'scan: {
                        for i in 0..names.len() {
                            if names[i] == key {
                                break 'scan true;
                            }
                        }
                        false
                    }
                };
                if !found {
                    return Err(Refused {
                        from: at,
                        to: next_at,
                        why: "unknown capture group name in replacement template".to_string(),
                    });
                }
            }
        }
        at = next_at;
    }
    Ok(())
}
