//! Pre-parse pattern scanning (literal newline/CR break offsets, escape/octal/hex decoders,
//! and `needs_pcre` / `pcre_only_semantics` detection) for `pkg/regex/pcre.blood`.
use crate::*;

/// The first literal `\n` (10) and `\r` (13) a PCRE pattern spells outside negated classes and
/// `(?x)` whitespace/comments. `\Q...\E` is quoted text, `[...]` nests with set operators, and a
/// class range (`[\x0b-\x0f]`) names every scalar between its ends. `apps/bgrep` asks this for the
/// PCRE-only syntax `pkg/regex` refuses to parse, instead of re-reading pattern text itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PcreBreaks {
    pub nl: Option<usize>,
    pub cr: Option<usize>,
}

/// The first literal `\n` in a PCRE-only `pattern`: the line searcher refuses one.
pub fn pcre_literal_nl_at(pattern: &str) -> Option<usize> {
    let breaks = pcre_literal_breaks(pattern);
    breaks.nl
}

/// The first literal `\r` in a PCRE-only `pattern`: `--crlf` refuses one.
pub fn pcre_literal_cr_at(pattern: &str) -> Option<usize> {
    let breaks = pcre_literal_breaks(pattern);
    breaks.cr
}

/// Up to three octal digits starting at `start`, including the leading zero if present.
pub(crate) fn pcre_octal(pat: &str, start: usize) -> (usize, usize) {
    let mut at = start;
    let mut v: usize = 0;
    while at < pat.len() && at - start < 3 {
        let b = pat.as_bytes()[at];
        if !(b'0'..=b'7').contains(&b) {
            break;
        }
        v = v * 8 + (b - b'0') as usize;
        at += 1;
    }
    (at, v)
}

/// Saved group frame while scanning a PCRE pattern for literal line breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PcreScanFrame {
    pub(crate) x_mode: bool,
    pub(crate) is_branch_reset: bool,
    pub(crate) base_caps: usize,
    pub(crate) max_caps: usize,
}

/// Scalar and next byte of a backslash sequence. Outside classes, nonzero digits
/// follow `parse.blood`'s octal-vs-backreference rule against `captures`.
pub(crate) fn pcre_escape_scalar(
    pat: &str,
    bs: usize,
    in_class: bool,
    captures: usize,
) -> (usize, Option<u32>) {
    if bs + 1 >= pat.len() {
        return (pat.len(), None);
    }
    let e = pat.as_bytes()[bs + 1];
    if e == b'0' || (in_class && (b'1'..=b'7').contains(&e)) {
        let (next, v) = pcre_octal(pat, bs + 1);
        return (next, Some(v as u32));
    }
    if (b'1'..=b'9').contains(&e) {
        let mut k = bs + 1;
        let mut n: usize = 0;
        let mut over = false;
        while k < pat.len() && pat.as_bytes()[k] >= b'0' && pat.as_bytes()[k] <= b'9' {
            let d = (pat.as_bytes()[k] - b'0') as usize;
            if n > 65535 || n * 10 + d > 65535 {
                over = true;
            } else {
                n = n * 10 + d;
            }
            k += 1;
        }
        if n < 10 || e >= b'8' || (!over && n <= captures) {
            return (k, None);
        }
        let (next, v) = pcre_octal(pat, bs + 1);
        return (next, Some(v as u32));
    }
    if e == b'r' {
        return (bs + 2, Some(13));
    }
    if e == b'n' {
        return (bs + 2, Some(10));
    }
    if e == b't' {
        return (bs + 2, Some(9));
    }
    if e == b'f' {
        return (bs + 2, Some(12));
    }
    if e == b'v' {
        return (bs + 2, Some(11));
    }
    if e == b'a' {
        return (bs + 2, Some(7));
    }
    if e == b'x' || e == b'u' || e == b'U' {
        if bs + 2 < pat.len() && pat.as_bytes()[bs + 2] == b'{' {
            if let Some(pair) = pcre_braced_hex(pat, bs + 2) {
                let (nxt, v) = pair;
                return (nxt, Some(v));
            }
            return (bs + 2, None);
        }
        let n: usize = if e == b'x' {
            2
        } else if e == b'u' {
            4
        } else {
            8
        };
        if let Some(v) = pcre_hex_run(pat, bs + 2, n) {
            return (bs + 2 + n, Some(v));
        }
        return (bs + 2, None);
    }
    if e == b'p' || e == b'P' {
        if bs + 2 < pat.len() && pat.as_bytes()[bs + 2] == b'{' {
            let mut k = bs + 3;
            while k < pat.len() && pat.as_bytes()[k] != b'}' {
                k += 1;
            }
            return (if k < pat.len() { k + 1 } else { pat.len() }, None);
        }
        return (
            if bs + 3 <= pat.len() {
                bs + 3
            } else {
                pat.len()
            },
            None,
        );
    }
    if e >= 128 {
        return (bs + 1 + scalar_len(e), None);
    }
    if !is_ascii_alpha(e) && !is_ascii_digit(e) && e != 95 {
        return (bs + 2, Some(e as u32));
    }
    (bs + 2, None)
}

/// The scalar of a braced hex escape (`\x{1F600}`, `\u{5c}`) and the byte after its `}`.
pub(crate) fn pcre_braced_hex(pat: &str, brace_at: usize) -> Option<(usize, u32)> {
    let mut k = brace_at + 1;
    let mut v: u32 = 0;
    let mut saw = false;
    while k < pat.len() && pat.as_bytes()[k] != b'}' {
        let hv = hex_nibble(pat.as_bytes()[k])?;
        saw = true;
        if v <= 0x10FFFF {
            v = (v << 4) | hv as u32;
        }
        k += 1;
    }
    if !saw || k >= pat.len() {
        return None;
    }
    Some((k + 1, v))
}

/// The scalar of a fixed-width hex escape (`\x41`, `\u005c`, `\U0000005c`).
pub(crate) fn pcre_hex_run(pat: &str, start: usize, count: usize) -> Option<u32> {
    if start + count > pat.len() {
        return None;
    }
    let mut v: u32 = 0;
    for i in 0..count {
        let c = pat.as_bytes()[start + i];
        let hv = hex_nibble(c)?;
        v = (v << 4) | hv as u32;
    }
    Some(v)
}

pub(crate) fn pcre_literal_breaks(pat: &str) -> PcreBreaks {
    let mut nl: Option<usize> = None;
    let mut cr: Option<usize> = None;
    let mut cls_neg: Vec<bool> = Vec::new();
    let mut cls_first: Vec<bool> = Vec::new();
    let mut cls_prev: Option<u32> = None;
    let mut x_mode = false;
    let mut x_stack: Vec<PcreScanFrame> = Vec::new();
    let mut captures: usize = 0;
    let mut i: usize = 0;
    while i < pat.len() {
        let c = pat.as_bytes()[i];
        let depth = cls_neg.len();
        if depth > 0 {
            let is_neg = cls_neg[depth - 1];
            let is_first = cls_first[depth - 1];
            if c == b']' && !is_first {
                let _ = cls_neg.pop();
                let _ = cls_first.pop();
                cls_prev = None;
                i += 1;
                continue;
            }
            cls_first[depth - 1] = false;
            if c == b'[' && i + 1 < pat.len() {
                let nb = pat.as_bytes()[i + 1];
                if nb == b':' || nb == b'.' || nb == b'=' {
                    let mut j = i + 2;
                    while j + 1 < pat.len()
                        && !(pat.as_bytes()[j] == nb && pat.as_bytes()[j + 1] == b']')
                    {
                        j += 1;
                    }
                    if j + 1 < pat.len() {
                        cls_prev = None;
                        i = j + 2;
                        continue;
                    }
                }
                // PCRE2 has no nested character classes: an unclaimed `[` inside `[...]` is literal.
                cls_prev = Some(91);
                i += 1;
                continue;
            }
            if c == b'\\' && i + 1 < pat.len() && pat.as_bytes()[i + 1] == b'Q' {
                // Inside `[...]` PCRE quotes metacharacters until `\E`: `[\Q]\E]` is a class
                // holding one `]`, and `[\Q\r\E]` holds a backslash and an `r`, never a CR.
                // Empty `\Q\E` emits no item, so `cls_first` and `cls_prev` stay unchanged.
                let mut emitted = false;
                i += 2;
                while i < pat.len() {
                    if pat.as_bytes()[i] == b'\\'
                        && i + 1 < pat.len()
                        && pat.as_bytes()[i + 1] == b'E'
                    {
                        i += 2;
                        break;
                    }
                    let qb = pat.as_bytes()[i];
                    let qsc: u32 = if qb >= 128 {
                        scalar_at(pat, i)
                    } else {
                        qb as u32
                    };
                    if !is_neg {
                        if qb == 10 && nl.is_none() {
                            nl = Some(i);
                        }
                        if qb == 13 && cr.is_none() {
                            cr = Some(i);
                        }
                    }
                    cls_prev = Some(qsc);
                    emitted = true;
                    i += if qb >= 128 { scalar_len(qb) } else { 1 };
                }
                if !emitted {
                    cls_first[depth - 1] = is_first;
                }
                continue;
            }
            if c == b'\\' && i + 1 < pat.len() && pat.as_bytes()[i + 1] == b'E' {
                // Stray `\E` inside `[...]` is zero-width in `pat_class_gap`.
                cls_first[depth - 1] = is_first;
                i += 2;
                continue;
            }
            if c == b'-' && cls_prev.is_some() && i + 1 < pat.len() && pat.as_bytes()[i + 1] != b']'
            {
                let (nxt, hi_opt) = if pat.as_bytes()[i + 1] == b'\\' {
                    pcre_escape_scalar(pat, i + 1, true, captures)
                } else if pat.as_bytes()[i + 1] >= 128 {
                    (
                        i + 1 + scalar_len(pat.as_bytes()[i + 1]),
                        Some(scalar_at(pat, i + 1)),
                    )
                } else {
                    (i + 2, Some(pat.as_bytes()[i + 1] as u32))
                };
                if !is_neg
                    && let Some(lo) = cls_prev
                    && let Some(hi) = hi_opt
                {
                    if lo <= 13 && 13 <= hi && cr.is_none() {
                        cr = Some(i);
                    }
                    if lo <= 10 && 10 <= hi && nl.is_none() {
                        nl = Some(i);
                    }
                }
                cls_prev = None;
                i = nxt;
                continue;
            }
            if c == b'\\' {
                let (nxt, sc_opt) = pcre_escape_scalar(pat, i, true, captures);
                if !is_neg {
                    if matches!(sc_opt, Some(10)) && nl.is_none() {
                        nl = Some(i);
                    }
                    if matches!(sc_opt, Some(13)) && cr.is_none() {
                        cr = Some(i);
                    }
                }
                cls_prev = sc_opt;
                i = nxt;
                continue;
            }
            if c == b'\n' {
                if !is_neg && nl.is_none() {
                    nl = Some(i);
                }
                cls_prev = Some(10);
                i += 1;
                continue;
            }
            if c == b'\r' {
                if !is_neg && cr.is_none() {
                    cr = Some(i);
                }
                cls_prev = Some(13);
                i += 1;
                continue;
            }
            if c >= 128 {
                cls_prev = Some(scalar_at(pat, i));
                i += scalar_len(c);
            } else {
                cls_prev = Some(c as u32);
                i += 1;
            }
            continue;
        }
        if x_mode {
            if c == b'#' {
                let mut k = i + 1;
                while k < pat.len() && pat.as_bytes()[k] != b'\n' {
                    k += 1;
                }
                i = if k < pat.len() { k + 1 } else { pat.len() };
                continue;
            }
            if c == b' ' || c == b'\t' || c == b'\n' || c == 11 || c == 12 || c == b'\r' {
                i += 1;
                continue;
            }
        }
        if c == b'\\' {
            if i + 1 < pat.len() && pat.as_bytes()[i + 1] == b'Q' {
                i += 2;
                while i < pat.len() {
                    if pat.as_bytes()[i] == b'\\'
                        && i + 1 < pat.len()
                        && pat.as_bytes()[i + 1] == b'E'
                    {
                        i += 2;
                        break;
                    }
                    if pat.as_bytes()[i] == b'\n' && nl.is_none() {
                        nl = Some(i);
                    }
                    if pat.as_bytes()[i] == b'\r' && cr.is_none() {
                        cr = Some(i);
                    }
                    i += 1;
                }
                continue;
            }
            let (nxt, sc_opt) = pcre_escape_scalar(pat, i, false, captures);
            if matches!(sc_opt, Some(10)) && nl.is_none() {
                nl = Some(i);
            }
            if matches!(sc_opt, Some(13)) && cr.is_none() {
                cr = Some(i);
            }
            i = nxt;
            continue;
        }
        if c == b'\n' {
            if nl.is_none() {
                nl = Some(i);
            }
            i += 1;
            continue;
        }
        if c == b'\r' {
            if cr.is_none() {
                cr = Some(i);
            }
            i += 1;
            continue;
        }
        if c == b'[' {
            let mut nxt = i + 1;
            let mut nneg = false;
            if nxt < pat.len() && pat.as_bytes()[nxt] == b'^' {
                nneg = true;
                nxt += 1;
            }
            cls_neg.push(nneg);
            cls_first.push(true);
            cls_prev = None;
            i = nxt;
            continue;
        }
        if c == b'(' {
            if i + 2 < pat.len() && pat.as_bytes()[i + 1] == b'?' && pat.as_bytes()[i + 2] == b'#' {
                i += 3;
                while i < pat.len() {
                    let cb = pat.as_bytes()[i];
                    if cb == b'\\' && i + 1 < pat.len() {
                        i += 2;
                    } else if cb == b')' {
                        i += 1;
                        break;
                    } else {
                        i += 1;
                    }
                }
                continue;
            }
            if i + 1 < pat.len() && pat.as_bytes()[i + 1] == b'?' {
                if i + 2 < pat.len() && pat.as_bytes()[i + 2] == b'|' {
                    x_stack.push(PcreScanFrame {
                        x_mode,
                        is_branch_reset: true,
                        base_caps: captures,
                        max_caps: captures,
                    });
                    i += 3;
                    continue;
                }
                if i + 2 < pat.len() && pat.as_bytes()[i + 2] == b'<' {
                    if i + 3 < pat.len() {
                        let after = pat.as_bytes()[i + 3];
                        if after != b'=' && after != b'!' {
                            captures += 1;
                        }
                    }
                    x_stack.push(PcreScanFrame {
                        x_mode,
                        is_branch_reset: false,
                        base_caps: 0,
                        max_caps: 0,
                    });
                    i += 3;
                    continue;
                }
                if i + 2 < pat.len() && pat.as_bytes()[i + 2] == b'P' && i + 3 < pat.len() {
                    let pk = pat.as_bytes()[i + 3];
                    if pk == b'<' {
                        captures += 1;
                        x_stack.push(PcreScanFrame {
                            x_mode,
                            is_branch_reset: false,
                            base_caps: 0,
                            max_caps: 0,
                        });
                        i += 4;
                        continue;
                    }
                    if pk == b'=' {
                        let mut k = i + 4;
                        while k < pat.len() && pat.as_bytes()[k] != b')' {
                            k += 1;
                        }
                        i = if k < pat.len() { k + 1 } else { pat.len() };
                        continue;
                    }
                }
                let mut k = i + 2;
                let mut next_x = x_mode;
                let mut neg_f = false;
                let mut valid_f = true;
                let mut saw_f = false;
                while k < pat.len() {
                    let fc = pat.as_bytes()[k];
                    if fc == b':' || fc == b')' {
                        break;
                    }
                    if fc == b'-' {
                        neg_f = true;
                        saw_f = true;
                    } else if fc == b'x' {
                        next_x = !neg_f;
                        saw_f = true;
                    } else if fc == b'i'
                        || fc == b'm'
                        || fc == b's'
                        || fc == b'U'
                        || fc == b'u'
                        || fc == b'R'
                    {
                        saw_f = true;
                    } else {
                        valid_f = false;
                        break;
                    }
                    k += 1;
                }
                if valid_f && saw_f && k < pat.len() && pat.as_bytes()[k] == b')' {
                    x_mode = next_x;
                    i = k + 1;
                    continue;
                }
                if valid_f && saw_f && k < pat.len() && pat.as_bytes()[k] == b':' {
                    x_stack.push(PcreScanFrame {
                        x_mode,
                        is_branch_reset: false,
                        base_caps: 0,
                        max_caps: 0,
                    });
                    x_mode = next_x;
                    i = k + 1;
                    continue;
                }
                x_stack.push(PcreScanFrame {
                    x_mode,
                    is_branch_reset: false,
                    base_caps: 0,
                    max_caps: 0,
                });
                i += 1;
                continue;
            }
            captures += 1;
            x_stack.push(PcreScanFrame {
                x_mode,
                is_branch_reset: false,
                base_caps: 0,
                max_caps: 0,
            });
            i += 1;
            continue;
        }
        if c == b'|' {
            let slen = x_stack.len();
            if slen > 0 {
                let mut top = x_stack[slen - 1];
                if top.is_branch_reset {
                    if captures > top.max_caps {
                        top.max_caps = captures;
                        x_stack[slen - 1] = top;
                    }
                    captures = top.base_caps;
                }
            }
            i += 1;
            continue;
        }
        if c == b')' {
            if let Some(prev) = x_stack.pop() {
                x_mode = prev.x_mode;
                if prev.is_branch_reset && prev.max_caps > captures {
                    captures = prev.max_caps;
                }
            }
            i += 1;
            continue;
        }
        i += 1;
    }
    PcreBreaks { nl, cr }
}

pub(crate) fn needs_pcre_skip_x(pattern: &str, at: usize, x_mode: bool) -> usize {
    if !x_mode {
        return at;
    }
    let n = pattern.len();
    let mut k = at;
    while k < n {
        let c = pattern.as_bytes()[k];
        if c == b'#' {
            while k < n && pattern.as_bytes()[k] != b'\n' {
                k += 1;
            }
            if k < n {
                k += 1;
            }
        } else if c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' || c == 11 || c == 12 {
            k += 1;
        } else {
            break;
        }
    }
    k
}

/// Whether a possessive quantifier (`*+`, `++`, `?+`, or `{m,n}+`) immediately follows at `at`.
pub(crate) fn needs_pcre_possessive_after(pattern: &str, at: usize, x_mode: bool) -> bool {
    let n = pattern.len();
    let k0 = needs_pcre_skip_x(pattern, at, x_mode);
    if k0 >= n {
        return false;
    }
    let q = pattern.as_bytes()[k0];
    if q == b'*' || q == b'+' || q == b'?' {
        let k1 = needs_pcre_skip_x(pattern, k0 + 1, x_mode);
        return k1 < n && pattern.as_bytes()[k1] == b'+';
    }
    if q == b'{' {
        let mut k = k0 + 1;
        let d0 = k;
        while k < n && pattern.as_bytes()[k] >= b'0' && pattern.as_bytes()[k] <= b'9' {
            k += 1;
        }
        if k == d0 {
            return false;
        }
        if k < n && pattern.as_bytes()[k] == b',' {
            k += 1;
            while k < n && pattern.as_bytes()[k] >= b'0' && pattern.as_bytes()[k] <= b'9' {
                k += 1;
            }
        }
        if k < n && pattern.as_bytes()[k] == b'}' {
            let k1 = needs_pcre_skip_x(pattern, k + 1, x_mode);
            return k1 < n && pattern.as_bytes()[k1] == b'+';
        }
    }
    false
}

/// Whether `pattern` uses PCRE-only syntax: lookahead (`(?=...)`, `(?!...)`), lookbehind
/// (`(?<=...)`, `(?<!...)`), atomic groups (`(?>...)`), backreferences (`\1`..`\99`, `\g<10>`,
/// `\g{-1}`, `\g{name}`, `\k<name>`, `\k'name'`, `\k{name}`, `(?P=name)`), `\K`, `\Z`, or group possessive
/// quantifiers (`(?:ab)++`), ignoring escapes, nested `[...]` character classes, `(?#...)`
/// comments, and `(?x)` `#` comments.
pub fn needs_pcre(pattern: &str) -> bool {
    needs_pcre_scan(pattern, false)
}

/// Whether `pattern` requires `PcreMatcher` when `-P` is explicitly active (either because Rust
/// `regex-syntax` refuses it or because PCRE2 assigns different semantics, e.g. UCP `[[:...:]]`,
/// `\v`/`\V`, `\<`/`\>`, `\p{...}`, or `[...]` set operators).
pub fn pcre_only_semantics(pattern: &str) -> bool {
    needs_pcre_scan(pattern, true)
}

pub(crate) fn pcre_is_rust_brace_quant(text: &str, at: usize, x_mode: bool) -> bool {
    let mut k = needs_pcre_skip_x(text, at + 1, x_mode);
    let d0 = k;
    while k < text.len() && text.as_bytes()[k] >= b'0' && text.as_bytes()[k] <= b'9' {
        k += 1;
    }
    if k == d0 {
        return false;
    }
    k = needs_pcre_skip_x(text, k, x_mode);
    if k < text.len() && text.as_bytes()[k] == b',' {
        k = needs_pcre_skip_x(text, k + 1, x_mode);
        while k < text.len() && text.as_bytes()[k] >= b'0' && text.as_bytes()[k] <= b'9' {
            k += 1;
        }
        k = needs_pcre_skip_x(text, k, x_mode);
    }
    k < text.len() && text.as_bytes()[k] == b'}'
}

pub(crate) fn needs_pcre_scan(pattern: &str, explicit_pcre: bool) -> bool {
    let (found, nested) = needs_pcre_scan_mode(pattern, explicit_pcre, false);
    if found {
        return true;
    }
    // `[` nested inside `[...]` is Rust's class syntax, but PCRE2 reads it literally. When the
    // Rust reading leaves a class open the text is not a Rust regex at all, so re-read it flat and
    // still see a trailing `\1` such as the one in `([a[])\1`.
    if !explicit_pcre && nested {
        let (flat_found, _) = needs_pcre_scan_mode(pattern, explicit_pcre, true);
        return flat_found;
    }
    false
}

/// The scan itself: `flat` reads `[` inside `[...]` as an ordinary member (PCRE2's rule) instead
/// of opening Rust's nested class, and the second return says whether a nested class was opened
/// and left unclosed.
pub(crate) fn needs_pcre_scan_mode(pattern: &str, explicit_pcre: bool, flat: bool) -> (bool, bool) {
    let n = pattern.len();
    let mut i: usize = 0;
    let mut cls_first: Vec<bool> = Vec::new();
    let mut x_mode = false;
    let mut x_stack: Vec<bool> = Vec::new();
    let mut saw_nested = false;
    while i < n {
        let b = pattern.as_bytes()[i];
        let depth = cls_first.len();
        if depth > 0 {
            let first = cls_first[depth - 1];
            if b == b'\\' && i + 1 < n {
                let esc = pattern.as_bytes()[i + 1];
                if esc == b'Q' || esc == b'E' || esc == b'h' || esc == b'H' {
                    return (true, saw_nested);
                }
                if explicit_pcre
                    && (esc == b'v'
                        || esc == b'V'
                        || esc == b'<'
                        || esc == b'>'
                        || esc == b'p'
                        || esc == b'P'
                        || esc == b'w'
                        || esc == b'W'
                        || esc.is_ascii_digit())
                {
                    return (true, saw_nested);
                }
                i += 2;
                cls_first[depth - 1] = false;
                continue;
            }
            if b == b'[' && i + 1 < n {
                if explicit_pcre {
                    return (true, saw_nested);
                }
                let nb = pattern.as_bytes()[i + 1];
                if nb == b':' || nb == b'.' || nb == b'=' {
                    let mut j = i + 2;
                    while j + 1 < n
                        && !(pattern.as_bytes()[j] == nb && pattern.as_bytes()[j + 1] == b']')
                    {
                        j += 1;
                    }
                    if j + 1 < n {
                        i = j + 2;
                        cls_first[depth - 1] = false;
                        continue;
                    }
                }
                cls_first[depth - 1] = false;
                i += 1;
                if flat {
                    continue;
                }
                saw_nested = true;
                if i < n && pattern.as_bytes()[i] == b'^' {
                    i += 1;
                }
                cls_first.push(true);
                continue;
            }
            if explicit_pcre
                && (b == b'&' || b == b'-' || b == b'~')
                && i + 1 < n
                && pattern.as_bytes()[i + 1] == b
            {
                return (true, saw_nested);
            }
            if b == b']' && !first {
                let _ = cls_first.pop();
                i += 1;
                continue;
            }
            cls_first[depth - 1] = false;
            i += 1;
            continue;
        }
        if x_mode && b == b'#' {
            i += 1;
            while i < n && pattern.as_bytes()[i] != b'\n' {
                i += 1;
            }
            if i < n {
                i += 1;
            }
            continue;
        }
        if explicit_pcre && b == b'$' {
            // PCRE2's `$` matches before one final newline, unlike Rust's end-of-text anchor.
            return (true, saw_nested);
        }
        if b == b'\\' {
            if i + 1 < n {
                let nb = pattern.as_bytes()[i + 1];
                if (b'1'..=b'9').contains(&nb)
                    || nb == b'K'
                    || nb == b'Z'
                    || nb == b'Q'
                    || nb == b'E'
                    || nb == b'h'
                    || nb == b'H'
                    || nb == b'R'
                    || nb == b'X'
                    || nb == b'G'
                {
                    return (true, saw_nested);
                }
                if explicit_pcre
                    && (nb == b'v'
                        || nb == b'V'
                        || nb == b'<'
                        || nb == b'>'
                        || nb == b'p'
                        || nb == b'P'
                        || nb == b'w'
                        || nb == b'W'
                        || nb == b'b'
                        || nb == b'B')
                {
                    return (true, saw_nested);
                }
                if nb == b'k' && i + 2 < n {
                    let d = pattern.as_bytes()[i + 2];
                    if d == b'<' || d == b'\'' || d == b'{' {
                        return (true, saw_nested);
                    }
                }
                if nb == b'g' && i + 2 < n {
                    let d = pattern.as_bytes()[i + 2];
                    if d.is_ascii_digit()
                        || d == b'+'
                        || d == b'-'
                        || d == b'{'
                        || d == b'<'
                        || d == b'\''
                    {
                        return (true, saw_nested);
                    }
                }
                if explicit_pcre && nb == b'0' && i + 2 < n {
                    let d = pattern.as_bytes()[i + 2];
                    if (b'0'..=b'7').contains(&d) {
                        return (true, saw_nested);
                    }
                }
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if b == b'{' && (explicit_pcre || !pcre_is_rust_brace_quant(pattern, i, x_mode)) {
            return (true, saw_nested);
        }
        if explicit_pcre && (b == b'*' || b == b'+' || b == b'?') {
            let k1 = needs_pcre_skip_x(pattern, i + 1, x_mode);
            if k1 < n && pattern.as_bytes()[k1] == b'+' {
                return (true, saw_nested);
            }
        }
        if b == b'[' {
            i += 1;
            if i < n && pattern.as_bytes()[i] == b'^' {
                i += 1;
            }
            cls_first.push(true);
            continue;
        }
        if b == b'(' {
            if i + 2 < n && pattern.as_bytes()[i + 1] == b'?' {
                let c2 = pattern.as_bytes()[i + 2];
                if c2 == b'=' || c2 == b'!' || c2 == b'>' || c2 == b'|' {
                    return (true, saw_nested);
                }
                if c2 == b'<' && i + 3 < n {
                    let c3 = pattern.as_bytes()[i + 3];
                    if c3 == b'=' || c3 == b'!' {
                        return (true, saw_nested);
                    }
                }
                if c2 == b'P' && i + 3 < n && pattern.as_bytes()[i + 3] == b'=' {
                    return (true, saw_nested);
                }
                if c2 == b'#' {
                    i += 3;
                    while i < n {
                        let cb = pattern.as_bytes()[i];
                        if cb == b'\\' && i + 1 < n {
                            i += 2;
                        } else if cb == b')' {
                            i += 1;
                            break;
                        } else {
                            i += 1;
                        }
                    }
                    continue;
                }
                let mut k = i + 2;
                let mut next_x = x_mode;
                let mut neg_f = false;
                let mut valid_f = true;
                let mut saw_f = false;
                while k < n {
                    let fc = pattern.as_bytes()[k];
                    if fc == b':' || fc == b')' {
                        break;
                    }
                    if fc == b'-' {
                        neg_f = true;
                        saw_f = true;
                    } else if fc == b'x' {
                        next_x = !neg_f;
                        saw_f = true;
                    } else if fc == b'R' {
                        // `R` is the regular dialect's CRLF flag; under `-P` it is `(?R)` recursion,
                        // which the PCRE compiler must see itself so it can refuse it.
                        if explicit_pcre {
                            return (true, saw_nested);
                        }
                        saw_f = true;
                    } else if fc == b'i' || fc == b'm' || fc == b's' || fc == b'U' || fc == b'u' {
                        saw_f = true;
                    } else {
                        valid_f = false;
                        break;
                    }
                    k += 1;
                }
                if valid_f && saw_f && k < n && pattern.as_bytes()[k] == b')' {
                    x_mode = next_x;
                    i = k + 1;
                    continue;
                }
                if valid_f && saw_f && k < n && pattern.as_bytes()[k] == b':' {
                    if explicit_pcre && x_stack.len() + 1 >= PAT_DEPTH {
                        return (true, saw_nested);
                    }
                    if !explicit_pcre && x_stack.len() + 1 >= PCRE_MAX_DEPTH {
                        return (true, saw_nested);
                    }
                    x_stack.push(x_mode);
                    x_mode = next_x;
                    i = k + 1;
                    continue;
                }
            }
            if explicit_pcre && x_stack.len() + 1 >= PAT_DEPTH {
                return (true, saw_nested);
            }
            if !explicit_pcre && x_stack.len() + 1 >= PCRE_MAX_DEPTH {
                return (true, saw_nested);
            }
            x_stack.push(x_mode);
            i += 1;
            continue;
        }
        if b == b')' {
            if let Some(prev_x) = x_stack.pop() {
                x_mode = prev_x;
            }
            if needs_pcre_possessive_after(pattern, i + 1, x_mode) {
                return (true, saw_nested);
            }
            i += 1;
            continue;
        }
        i += 1;
    }
    (false, saw_nested && !cls_first.is_empty())
}
