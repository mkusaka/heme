//! `s///`: match selection, empty-match rules and replacement expansion.
use crate::err::Res;
use crate::regex::{Caps, Regex, Span};
use crate::script::{Case, Part, Subst};

/// Writes one piece under the current case conversion. `\u` and `\l` affect a single byte.
fn emit(out: &mut Vec<u8>, bytes: &[u8], all: Option<Case>, next: &mut Option<Case>) {
    let start = out.len();
    out.extend_from_slice(bytes);
    let new = &mut out[start..];
    match all {
        Some(Case::Upper) => new.make_ascii_uppercase(),
        Some(Case::Lower) => new.make_ascii_lowercase(),
        _ => {}
    }
    if let (Some(b), Some(c)) = (new.first_mut(), &next) {
        *b = if *c == Case::UpperNext {
            bytes[0].to_ascii_uppercase()
        } else {
            bytes[0].to_ascii_lowercase()
        };
        *next = None;
    }
}

fn expand(parts: &[Part], hay: &[u8], caps: &Caps, out: &mut Vec<u8>) {
    let (mut all, mut next) = (None, None);
    for p in parts {
        match p {
            Part::Literal(l) => emit(out, l, all, &mut next),
            Part::Group(g) => {
                if let Some(s) = caps[*g] {
                    emit(out, &hay[s.lo..s.hi], all, &mut next);
                }
            }
            Part::Case(c @ (Case::UpperNext | Case::LowerNext)) => next = Some(*c),
            Part::Case(c) => (all, next) = (Some(*c), None),
        }
    }
}

struct State {
    copied: usize,
    seen: u64,
    replaced: bool,
}

/// Substitutes within `hay[lo..hi]`; `true` once a non-global command has done its work.
fn segment(
    sub: &Subst,
    re: &mut Regex,
    hay: &[u8],
    (lo, hi): (usize, usize),
    st: &mut State,
    out: &mut Vec<u8>,
) -> Res<bool> {
    let seg = &hay[lo..hi];
    let mut from = 0;
    // An empty match right after a non-empty one does not count.
    let mut blocked = None;
    while from <= seg.len() {
        let caps = if sub.max_group > 0 {
            re.captures_at(seg, from)?
        } else {
            re.find_at(seg, from)?.map(|sp| {
                let mut c = Caps::default();
                c[0] = Some(sp);
                c
            })
        };
        let Some((caps, sp)) = caps.and_then(|c| Some((c, c[0]?))) else {
            break;
        };
        let Span { lo: start, hi: end } = sp;
        let empty = start == end;
        if !(empty && blocked == Some(end)) {
            st.seen += 1;
            if st.seen >= sub.nth {
                out.extend_from_slice(&hay[st.copied..lo + start]);
                expand(&sub.parts, seg, &caps, out);
                st.copied = lo + end;
                st.replaced = true;
                if !sub.global {
                    return Ok(true);
                }
            }
        }
        (from, blocked) = if empty {
            (end + 1, None)
        } else {
            (end, Some(end))
        };
    }
    Ok(false)
}

/// Appends the rewritten `hay` to `out`, or leaves `out` alone and returns `false`.
pub fn apply(sub: &Subst, re: &mut Regex, hay: &[u8], out: &mut Vec<u8>) -> Res<bool> {
    if sub.nth <= 1
        && let Some(text) = sub.plain()
    {
        let parts = if re.is_anchor_start() {
            Some([text, hay])
        } else if re.is_anchor_end() {
            Some([hay, text])
        } else {
            None
        };
        if let Some([a, b]) = parts {
            out.extend_from_slice(a);
            out.extend_from_slice(b);
            return Ok(true);
        }
    }
    let mut st = State {
        copied: 0,
        seen: 0,
        replaced: false,
    };
    if re.nul_multiline {
        let mut lo = 0;
        for seg in hay.split(|b| *b == 0) {
            let hi = lo + seg.len();
            if segment(sub, re, hay, (lo, hi), &mut st, out)? {
                break;
            }
            lo = hi + 1;
        }
    } else {
        segment(sub, re, hay, (0, hay.len()), &mut st, out)?;
    }
    if st.replaced {
        out.extend_from_slice(&hay[st.copied..]);
    }
    Ok(st.replaced)
}

/// `s///g` over a block of lines at once, with the block form of its regex. Only for patterns
/// that cannot match the empty string: those need the per-line rules.
pub fn apply_block(sub: &Subst, re: &mut Regex, block: &[u8], out: &mut Vec<u8>) -> Res<()> {
    let mut st = State {
        copied: 0,
        seen: 0,
        replaced: false,
    };
    segment(sub, re, block, (0, block.len()), &mut st, out)?;
    out.extend_from_slice(&block[st.copied..]);
    Ok(())
}
