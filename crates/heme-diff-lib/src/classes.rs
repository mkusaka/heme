//! `pkg/diff/classes.blood`.
use crate::*;

/// 1-based equivalence classes. Within the dictionary "left" is the
/// indexed input (the shorter of the two) and "right" probes it. Zero
/// means "no match". A tag hit always needs a representative byte check.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Class {
    pub(crate) line: u32,
    pub(crate) len: u32,
    pub(crate) left: u32,
    pub(crate) right: u32,
}

pub(crate) const SMALL_ID_MASK: u32 = 0x000f_ffff;

pub(crate) const SMALL_TAG_MASK: u32 = 0xfff0_0000;

pub(crate) const SMALL_LIMIT: u64 = 0x000f_ffff;

/// Open-addressed table packing `(tag << 32) | id` into 8-byte slots, or `(tag12 << 20) | id20`
/// into 4-byte `small` slots when the indexed side has fewer than 1,048,575 lines (halving
/// table footprint and L2/L3 cache misses at the same low load factor).
#[derive(Clone, Debug)]
pub(crate) struct Dictionary {
    pub(crate) slots: Vec<u64>,
    pub(crate) small: Vec<u32>,
    pub(crate) items: Vec<Class>,
    pub(crate) active_cap: u64,
}

#[inline(always)]
pub(crate) fn dict_init_cap(na: u64) -> (u64, u64) {
    let mut cap: u64 = 16;
    while cap < 16384 && (cap >> 1) <= na {
        cap <<= 1;
    }
    (cap, if na < 4096 { na } else { 4096 })
}

#[inline(always)]
pub(crate) fn match_class(a: &[u8], sa: &[u64], c: Class, line: &[u8]) -> bool {
    c.len as u64 == line.len() as u64
        && bytes_eq_inline(
            &a[sa[c.line as u64 as usize] as usize..sa[(c.line as u64 + 1) as usize] as usize],
            line,
        )
}

#[inline(always)]
pub(crate) fn try_sync_run(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    left: &[u32],
    items: &mut [Class],
    right: &mut Vec<u32>,
    na: u64,
    nb: u64,
    next_a: &mut u64,
    j: &mut u64,
) -> bool {
    let sa0 = sa[*next_a as usize];
    let sa1 = sa[(*next_a).wrapping_add(1) as usize];
    let sb0 = sb[*j as usize];
    let sb1 = sb[(*j).wrapping_add(1) as usize];
    if sa1.wrapping_sub(sa0) != sb1.wrapping_sub(sb0)
        || !bytes_eq_inline(
            &a[sa0 as usize..sa1 as usize],
            &b[sb0 as usize..sb1 as usize],
        )
    {
        return false;
    }
    let id = left[*next_a as usize];
    items[(id as u64).wrapping_sub(1) as usize].right = items[(id as u64).wrapping_sub(1) as usize]
        .right
        .wrapping_add(1);
    right.push(id);
    *next_a = (*next_a).wrapping_add(1);
    *j = (*j).wrapping_add(1);
    // If a second consecutive line also aligns, SIMD-scan the whole synchronized run.
    if *next_a < na && *j < nb {
        let s2a0 = sa[*next_a as usize];
        let s2b0 = sb[*j as usize];
        if sa[(*next_a).wrapping_add(1) as usize].wrapping_sub(s2a0)
            == sb[(*j).wrapping_add(1) as usize].wrapping_sub(s2b0)
            && bytes_eq_inline(
                &a[s2a0 as usize..sa[(*next_a).wrapping_add(1) as usize] as usize],
                &b[s2b0 as usize..sb[(*j).wrapping_add(1) as usize] as usize],
            )
        {
            let a_lim = s2a0.wrapping_add(common_prefix_bytes(
                &a[s2a0 as usize..sa[na as usize] as usize],
                &b[s2b0 as usize..sb[nb as usize] as usize],
            ));
            while *next_a < na
                && *j < nb
                && sa[(*next_a).wrapping_add(1) as usize] <= a_lim
                && sa[(*next_a).wrapping_add(1) as usize].wrapping_sub(sa[*next_a as usize])
                    == sb[(*j).wrapping_add(1) as usize].wrapping_sub(sb[*j as usize])
            {
                let rid = left[*next_a as usize];
                items[(rid as u64).wrapping_sub(1) as usize].right = items
                    [(rid as u64).wrapping_sub(1) as usize]
                    .right
                    .wrapping_add(1);
                right.push(rid);
                *next_a = (*next_a).wrapping_add(1);
                *j = (*j).wrapping_add(1);
            }
        }
    }
    true
}

#[cold]
pub(crate) fn grow_small_to(dict: &mut Dictionary, cap: u64, a: &[u8], sa: &[u64]) {
    let mask = cap.wrapping_sub(1);
    if (dict.small.len() as u64) < cap {
        dict.small = vec![0; cap as usize];
    } else {
        let clr = &mut dict.small[..cap as usize];
        for item in clr.iter_mut() {
            *item = 0;
        }
    }
    let small = &mut dict.small[..cap as usize];
    for id0 in 0..dict.items.len() as u64 {
        let rep = dict.items[id0 as usize].line as u64;
        let tag =
            hash_line(&a[sa[rep as usize] as usize..sa[rep.wrapping_add(1) as usize] as usize])
                .wrapping_mul(HASH_MIX)
                >> 32;
        let mut j = tag & mask;
        while small[j as usize] != 0 {
            j = j.wrapping_add(1) & mask;
        }
        small[j as usize] = ((tag >> 20) << 20) as u32 | id0.wrapping_add(1) as u32;
    }
    dict.active_cap = cap;
}

/// Shared line-indexing loop for `index_into_dict_small` (`small_mode = true`, 32-bit packed
/// slots) and `index_into_dict` (`small_mode = false`, 64-bit slots). Always inlined so
/// `small_mode` constant-folds at both wrappers.
#[inline(always)]
pub(crate) fn index_into_dict_with(
    a: &[u8],
    sa: &[u64],
    left: &mut Vec<u32>,
    dict: &mut Dictionary,
    small_mode: bool,
) {
    let na = (sa.len() as u64).wrapping_sub(1);
    if small_mode {
        dict.slots.clear();
    } else {
        dict.small.clear();
    }
    let (mut cap, init_items) = dict_init_cap(na);
    if small_mode {
        if (dict.small.len() as u64) < cap {
            dict.small = vec![0; cap as usize];
        } else {
            let clr = &mut dict.small[..cap as usize];
            for item in clr.iter_mut() {
                *item = 0;
            }
        }
    } else {
        if (dict.slots.len() as u64) < cap {
            dict.slots = vec![0; cap as usize];
        } else {
            let clr = &mut dict.slots[..cap as usize];
            for item in clr.iter_mut() {
                *item = 0;
            }
        }
    }
    dict.active_cap = cap;
    dict.items.clear();
    buf_reserve(&mut dict.items, init_items);
    if na == 0 || sa.len() as u64 != na.wrapping_add(1) {
        return;
    }
    let mut mask = cap.wrapping_sub(1);
    let mut thresh = cap.wrapping_mul(2).wrapping_add(2) / 3;
    let mut sampled = false;
    let mut prev = sa[0];
    let mut i: u64 = 0;
    while i < na {
        if !sampled && i == 4096 && na > 8192 {
            sampled = true;
            let est = (dict.items.len() as u64).wrapping_mul(na) / 4096;
            let want = next_pow2(est.wrapping_mul(2));
            if want > cap {
                if small_mode {
                    grow_small_to(dict, want, a, sa);
                } else {
                    grow_to(dict, want);
                }
                cap = dict.active_cap;
                mask = cap.wrapping_sub(1);
                thresh = cap.wrapping_mul(2).wrapping_add(2) / 3;
            }
            if est > dict.items.len() as u64 {
                {
                    let spare__ = est.wrapping_sub(dict.items.len() as u64);
                    buf_reserve(&mut dict.items, spare__)
                };
            }
        }
        let mut items_len = dict.items.len() as u64;
        if items_len >= thresh {
            if small_mode {
                grow_small_to(dict, cap.wrapping_mul(2), a, sa);
            } else {
                grow_to(dict, cap.wrapping_mul(2));
            }
            cap = dict.active_cap;
            mask = cap.wrapping_sub(1);
            thresh = cap.wrapping_mul(2).wrapping_add(2) / 3;
        }
        let small = &mut dict.small[..(if small_mode { cap } else { 0 }) as usize];
        let slots = &mut dict.slots[..(if small_mode { 0 } else { cap }) as usize];
        let batch_end = if !sampled && na > 8192 && i < 4096 {
            4096u64
        } else {
            na
        };
        if (if small_mode {
            small.len() as u64
        } else {
            slots.len() as u64
        }) == cap
        {
            while i < batch_end && items_len < thresh {
                let cur = sa[i.wrapping_add(1) as usize];
                let line = &a[prev as usize..cur as usize];
                let tag = hash_line(line).wrapping_mul(HASH_MIX) >> 32;
                let fp = ((tag >> 20) << 20) as u32;
                let mut at = tag & mask;
                loop {
                    let entry = if small_mode {
                        small[at as usize] as u64
                    } else {
                        slots[at as usize]
                    };
                    if entry == 0 {
                        items_len = items_len.wrapping_add(1);
                        let fresh = items_len as u32;
                        dict.items.push(Class {
                            line: i as u32,
                            len: line.len() as u64 as u32,
                            left: 1,
                            right: 0,
                        });
                        if small_mode {
                            small[at as usize] = fp | fresh;
                        } else {
                            slots[at as usize] = (tag << 32) | fresh as u64;
                        }
                        left.push(fresh);
                        break;
                    }
                    let hit = if small_mode {
                        (entry as u32 & SMALL_TAG_MASK) == fp
                    } else {
                        (entry >> 32) == tag
                    };
                    if hit {
                        let id = if small_mode {
                            entry as u32 & SMALL_ID_MASK
                        } else {
                            (entry & 0xffff_ffff) as u32
                        };
                        let pos = (id as u64).wrapping_sub(1);
                        if match_class(a, sa, dict.items[pos as usize], line) {
                            dict.items[pos as usize].left =
                                dict.items[pos as usize].left.wrapping_add(1);
                            left.push(id);
                            break;
                        }
                    }
                    at = at.wrapping_add(1) & mask;
                }
                prev = cur;
                i = i.wrapping_add(1);
            }
        }
    }
}

pub(crate) fn index_into_dict_small(
    a: &[u8],
    sa: &[u64],
    left: &mut Vec<u32>,
    dict: &mut Dictionary,
) {
    if sa.is_empty() {
        dict.slots.clear();
        dict.small.clear();
        dict.items.clear();
        dict.active_cap = 0;
        return;
    }
    index_into_dict_with(a, sa, left, dict, true);
}

pub(crate) fn probe_classes_small(
    dict: &mut Dictionary,
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    left: &[u32],
    right: &mut Vec<u32>,
) -> bool {
    if sa.is_empty() || sb.is_empty() {
        return false;
    }
    let na = (sa.len() as u64).wrapping_sub(1);
    let nb = (sb.len() as u64).wrapping_sub(1);
    if (left.len() as u64) < na {
        return false;
    }
    let cap = if dict.active_cap > 0 {
        dict.active_cap
    } else {
        dict.small.len() as u64
    };
    if cap == 0 || cap > dict.small.len() as u64 {
        return false;
    }
    let small = &(&dict.small)[..cap as usize];
    let items_n = dict.items.len() as u64;
    let items = &mut dict.items[..items_n as usize];
    if cap == 0
        || sa.len() as u64 != na.wrapping_add(1)
        || sb.len() as u64 != nb.wrapping_add(1)
        || items.len() as u64 != items_n
    {
        return false;
    }
    let mask = cap.wrapping_sub(1);
    let mut shared = false;
    let mut next_a: u64 = 0;
    let mut j: u64 = 0;
    while j < nb {
        if next_a < na
            && try_sync_run(
                a,
                sa,
                b,
                sb,
                left,
                items,
                right,
                na,
                nb,
                &mut next_a,
                &mut j,
            )
        {
            shared = true;
            continue;
        }
        let line = &b[sb[j as usize] as usize..sb[j.wrapping_add(1) as usize] as usize];
        let tag = hash_line(line).wrapping_mul(HASH_MIX) >> 32;
        let fp = ((tag >> 20) << 20) as u32;
        let mut at = tag & mask;
        let mut found: u32 = 0;
        loop {
            let entry = small[at as usize];
            if entry == 0 {
                break;
            }
            if (entry & SMALL_TAG_MASK) == fp {
                let id = entry & SMALL_ID_MASK;
                let pos = (id as u64).wrapping_sub(1);
                if match_class(a, sa, items[pos as usize], line) {
                    items[pos as usize].right = items[pos as usize].right.wrapping_add(1);
                    found = id;
                    next_a = (items[pos as usize].line as u64).wrapping_add(1);
                    break;
                }
            }
            at = at.wrapping_add(1) & mask;
        }
        if found != 0 {
            shared = true;
        } else {
            next_a = na;
        }
        right.push(found);
        j = j.wrapping_add(1);
    }
    shared
}

#[cold]
pub(crate) fn grow_to(dict: &mut Dictionary, cap: u64) {
    if cap == 0 {
        return;
    }
    let old_cap = if dict.active_cap > 0 {
        dict.active_cap
    } else {
        dict.slots.len() as u64
    };
    let mask = cap.wrapping_sub(1);
    let mut slots: Vec<u64> = vec![0u64; cap as usize];
    for k in 0..old_cap {
        let entry = dict.slots[k as usize];
        if entry == 0 {
            continue;
        }
        let tag = entry >> 32;
        let mut j = tag & mask;
        while slots[j as usize] != 0 {
            j = j.wrapping_add(1) & mask;
        }
        slots[j as usize] = entry;
    }
    dict.slots = slots;
    dict.active_cap = cap;
}

#[inline(always)]
pub(crate) fn next_pow2(n: u64) -> u64 {
    if n <= 64 {
        64
    } else {
        1u64.wrapping_shl(64u64.wrapping_sub(n.wrapping_sub(1).leading_zeros() as u64) as u32)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Side {
    Left,
    Right,
}

/// Grow with the number of distinct lines, not the byte length or the
/// total number of lines. A file with two million braces keeps this table small,
/// while sampling the first 4096 lines avoids repeated rehashes on large source files.
/// Probing `b` predicts sequential runs in `a` and jumps across synchronized byte
/// spans via 64-byte SIMD comparison, skipping hashing and random hash lookups on
/// unchanged runs.
pub(crate) fn classify_lines(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    left: &mut Vec<u32>,
    right: &mut Vec<u32>,
    dict: &mut Dictionary,
) -> bool {
    index_into_dict(a, sa, left, dict);
    probe_classes(dict, a, sa, b, sb, left, right)
}

pub(crate) fn index_classes(a: &[u8], sa: &[u64], left: &mut Vec<u32>) -> Dictionary {
    let mut dict = Dictionary {
        slots: Vec::new(),
        items: Vec::new(),
        small: Vec::new(),
        active_cap: 0,
    };
    index_into_dict(a, sa, left, &mut dict);
    dict
}

pub(crate) fn index_into_dict(a: &[u8], sa: &[u64], left: &mut Vec<u32>, dict: &mut Dictionary) {
    if sa.is_empty() {
        dict.slots.clear();
        dict.small.clear();
        dict.items.clear();
        dict.active_cap = 0;
        return;
    }
    if (sa.len() as u64).wrapping_sub(1) < SMALL_LIMIT {
        index_into_dict_small(a, sa, left, dict);
        return;
    }
    index_into_dict_with(a, sa, left, dict, false);
}

/// The indexed side is immutable; only the revision's occurrence counts change.
pub(crate) fn probe_classes(
    dict: &mut Dictionary,
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    left: &[u32],
    right: &mut Vec<u32>,
) -> bool {
    if sa.is_empty() || sb.is_empty() {
        return false;
    }
    let na = (sa.len() as u64).wrapping_sub(1);
    let nb = (sb.len() as u64).wrapping_sub(1);
    if nb == 0 {
        return false;
    }
    if na == 0 || dict.items.is_empty() {
        if right.is_empty() {
            *right = vec![0; nb as usize];
        } else {
            let pad: Vec<u32> = vec![0; nb as usize];
            right.extend_from_slice(&pad);
        }
        return false;
    }
    if (left.len() as u64) < na {
        return false;
    }
    if !dict.small.is_empty() {
        return probe_classes_small(dict, a, sa, b, sb, left, right);
    }
    let cap = if dict.active_cap > 0 {
        dict.active_cap
    } else {
        dict.slots.len() as u64
    };
    if cap == 0 || cap > dict.slots.len() as u64 {
        return false;
    }
    let slots = &(&dict.slots)[..cap as usize];
    let items_n = dict.items.len() as u64;
    let items = &mut dict.items[..items_n as usize];
    if cap == 0
        || sa.len() as u64 != na.wrapping_add(1)
        || sb.len() as u64 != nb.wrapping_add(1)
        || items.len() as u64 != items_n
    {
        return false;
    }
    let mask = cap.wrapping_sub(1);
    let mut shared = false;
    let mut next_a: u64 = 0;
    let mut j: u64 = 0;
    while j < nb {
        if next_a < na
            && try_sync_run(
                a,
                sa,
                b,
                sb,
                left,
                items,
                right,
                na,
                nb,
                &mut next_a,
                &mut j,
            )
        {
            shared = true;
            continue;
        }
        let line = &b[sb[j as usize] as usize..sb[j.wrapping_add(1) as usize] as usize];
        let tag = hash_line(line).wrapping_mul(HASH_MIX) >> 32;
        let mut at = tag & mask;
        let mut found: u32 = 0;
        loop {
            let entry = slots[at as usize];
            if entry == 0 {
                break;
            }
            if (entry >> 32) == tag {
                let id = (entry & 0xffff_ffff) as u32;
                let pos = (id as u64).wrapping_sub(1);
                if match_class(a, sa, items[pos as usize], line) {
                    items[pos as usize].right = items[pos as usize].right.wrapping_add(1);
                    found = id;
                    next_a = (items[pos as usize].line as u64).wrapping_add(1);
                    break;
                }
            }
            at = at.wrapping_add(1) & mask;
        }
        if found != 0 {
            shared = true;
        } else {
            // A miss gives no predicted successor. A run of unrelated
            // lines should not keep comparing against the same stale row.
            next_a = na;
        }
        right.push(found);
        j = j.wrapping_add(1);
    }
    shared
}

pub(crate) const KEEP: u8 = 0;

pub(crate) const DROP: u8 = 1;

pub(crate) const FREQUENT: u8 = 2;

/// Scale in steps of two for every fourfold change in line count.
#[inline(always)]
pub(crate) fn root_scale(n: u64) -> u64 {
    if n < 4 {
        1
    } else {
        1u64.wrapping_shl((63u64.wrapping_sub(n.leading_zeros() as u64) >> 1) as u32)
    }
}

/// Restore a frequent line if it is near the edge of a changed block.
/// Three consecutive certain deletions make a firm edge.
pub(crate) fn keep_edge(marks: &mut [u8], lo: u64, hi: u64, side: Side) {
    let mut certain: u64 = 0;
    for k in 0..hi.wrapping_sub(lo) {
        let i = if matches!(side, Side::Left) {
            lo.wrapping_add(k)
        } else {
            hi.wrapping_sub(1).wrapping_sub(k)
        };
        if marks[i as usize] == DROP {
            certain = certain.wrapping_add(1);
            if certain == 3 || k >= 8 {
                break;
            }
        } else {
            marks[i as usize] = KEEP;
            certain = 0;
        }
    }
}

/// A lonely brace in a wholesale rewrite is a poor anchor. Only drop a
/// high-frequency match when it is surrounded by definite changes, sparse
/// in the block, and not itself part of a substantial repeated run.
pub(crate) fn prune_noise(marks: &mut [u8]) {
    let n = marks.len() as u64;
    let mut at: u64 = 0;
    while at < n {
        if marks[at as usize] != DROP {
            marks[at as usize] = KEEP;
            at = at.wrapping_add(1);
            continue;
        }
        let lo = at;
        let mut maybe: u64 = 0;
        while at < n && marks[at as usize] != KEEP {
            if marks[at as usize] == FREQUENT {
                maybe = maybe.wrapping_add(1);
            }
            at = at.wrapping_add(1);
        }
        let mut hi = at;
        while hi > lo && marks[hi.wrapping_sub(1) as usize] == FREQUENT {
            hi = hi.wrapping_sub(1);
            marks[hi as usize] = KEEP;
            maybe = maybe.wrapping_sub(1);
        }
        if maybe == 0 {
            continue;
        }
        let limit = if 4u64.wrapping_mul(maybe) > hi.wrapping_sub(lo) {
            1u64
        } else {
            1u64.wrapping_add(root_scale(hi.wrapping_sub(lo) / 4))
        };
        let mut i = lo;
        while i < hi {
            if marks[i as usize] == DROP {
                i = i.wrapping_add(1);
                continue;
            }
            let start = i;
            while i < hi && marks[i as usize] == FREQUENT {
                i = i.wrapping_add(1);
            }
            if i.wrapping_sub(start) >= limit {
                for k in start..i {
                    marks[k as usize] = KEEP;
                }
            }
        }
        keep_edge(marks, lo, hi, Side::Left);
        keep_edge(marks, lo, hi, Side::Right);
    }
}

/// Patience keeps rare matches in a rewrite. Standard filters noise;
/// minimal sends the unfiltered sequences straight to the search.
pub(crate) fn compact(
    ids: &mut Vec<u32>,
    items: &[Class],
    side: Side,
    mode: SearchKind,
    marks: &mut Vec<u8>,
) {
    let n = ids.len() as u64;
    if (marks.len() as u64) < n {
        *marks = vec![KEEP; n as usize];
    } else if marks.len() as u64 > n {
        marks.truncate(n as usize);
    }
    if n == 0 {
        return;
    }
    let ms = &mut marks[..n as usize];
    if matches!(mode, SearchKind::Exact(_)) {
        for item in ms.iter_mut() {
            *item = KEEP;
        }
        return;
    }
    let id_s = &mut ids[..n as usize];
    let many = 5u64.wrapping_mul(root_scale(n / 64));
    let is_std = matches!(mode, SearchKind::Standard);
    let is_left = matches!(side, Side::Left);
    if ms.len() as u64 == n && id_s.len() as u64 == n {
        for i in 0..n {
            let id = id_s[i as usize];
            if id == 0 {
                ms[i as usize] = DROP;
            } else {
                let info = items[(id as u64).wrapping_sub(1) as usize];
                let count = if is_left { info.right } else { info.left };
                let m = if is_std && count as u64 > many {
                    FREQUENT
                } else {
                    KEEP
                };
                ms[i as usize] = if count == 0 { DROP } else { m };
            }
        }
        if is_std {
            prune_noise(ms);
        }
        let mut next: u64 = 0;
        for i in 0..n {
            if ms[i as usize] == KEEP {
                if i != next {
                    id_s[next as usize] = id_s[i as usize];
                }
                next = next.wrapping_add(1);
            }
        }
        ids.truncate(next as usize);
    }
}

/// Walk the original rows once instead of keeping a u32 reverse map per
/// surviving line. All nonzero marks are now interchangeable.
pub(crate) fn expand_changes(marks: &mut Vec<u8>, ids: &[u32]) {
    let n = marks.len() as u64;
    let ms = &mut marks[..n as usize];
    let mut index: u64 = 0;
    for item in ms.iter_mut() {
        if *item == KEEP {
            if ids[index as usize] == 0 {
                *item = DROP;
            }
            index = index.wrapping_add(1);
        }
    }
}
