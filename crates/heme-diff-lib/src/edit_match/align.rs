//! `pkg/diff/edit_match/align.blood`.
use crate::*;

/// Which line ending a region uses.
#[derive(Clone, Copy, Debug)]
pub enum Ending {
    Lf,
    Crlf,
}

/// A region split at `\r?\n`: line `i`'s text is `starts[i]..text_ends[i]`, and `endings[i]` is
/// its own `\r\n` or `\n` (empty for a last line the region did not end with).
#[derive(Clone, Debug)]
pub struct SplitRegion {
    pub starts: Vec<u64>,
    pub text_ends: Vec<u64>,
    pub endings: Vec<MatchSpan>,
}

pub fn push_ending(out: &mut Bytes, e: Ending) {
    match e {
        Ending::Lf => rt::push_byte(out, b'\n'),
        Ending::Crlf => {
            rt::push_byte(out, b'\r');
            rt::push_byte(out, b'\n');
        }
    }
}

/// Whether `d` holds a `\r\n`: the scan jumps carriage return to carriage return.
pub fn contains_crlf(d: &[u8]) -> bool {
    let mut at: u64 = 0;
    while at < d.len() as u64 {
        let cr = rt::bytes::find_byte(d, at, d.len() as u64, 0x0d);
        if cr + 1 >= d.len() as u64 {
            return false;
        }
        if d[(cr + 1) as usize] == 0x0a {
            return true;
        }
        at = cr + 1;
    }
    false
}

/// `lineEnding`: the dominant ending of `d`, or `fallback` when there is none or they tie.
pub fn ending_of(d: &[u8], fallback: Ending) -> Ending {
    let mut crlf: u64 = 0;
    let mut lf: u64 = 0;
    let mut at: u64 = 0;
    if d.len() >= 64 {
        let nlv = U8x32::splat(0x0a);
        let crv = U8x32::splat(0x0d);
        let mut prev_cr: u64 = 0;
        let lim = (d.len() as u64).wrapping_sub(64);
        while at <= lim {
            let w0_: &[_; 64] = rt::window(d, at);
            let v0 = U8x32::load(w0_, 0);
            let v1 = U8x32::load(w0_, 32);
            let nl_m = v0.eq(nlv).bitmask() as u64 | ((v1.eq(nlv).bitmask() as u64) << 32);
            let cr_m = v0.eq(crv).bitmask() as u64 | ((v1.eq(crv).bitmask() as u64) << 32);
            if nl_m != 0 {
                lf = lf.wrapping_add(nl_m.count_ones() as u64);
                crlf = crlf.wrapping_add((nl_m & ((cr_m << 1) | prev_cr)).count_ones() as u64);
            }
            prev_cr = cr_m >> 63;
            at = at.wrapping_add(64);
        }
    }
    while at < d.len() as u64 {
        let nl = rt::bytes::find_byte(d, at, d.len() as u64, 0x0a);
        if nl >= d.len() as u64 {
            break;
        }
        lf = lf.wrapping_add(1);
        if nl > 0 && d[nl.wrapping_sub(1) as usize] == 0x0d {
            crlf = crlf.wrapping_add(1);
        }
        at = nl.wrapping_add(1);
    }
    if crlf == 0 {
        return if lf > 0 { Ending::Lf } else { fallback };
    }
    let bare = lf.wrapping_sub(crlf);
    if crlf == bare {
        return fallback;
    }
    if crlf > bare {
        Ending::Crlf
    } else {
        Ending::Lf
    }
}

/// `hasBareLf`: an `\n` that is not part of a `\r\n`.
pub fn has_bare_lf(d: &[u8]) -> bool {
    let mut at: u64 = 0;
    while at < d.len() as u64 {
        let nl = rt::bytes::find_byte(d, at, d.len() as u64, 0x0a);
        if nl >= d.len() as u64 {
            return false;
        }
        if nl == 0 || d[(nl - 1) as usize] != 0x0d {
            return true;
        }
        at = nl + 1;
    }
    false
}

/// `newString.split("\n")`: the replacement's lines, each keeping everything up to its own `\n`,
/// so a bare `\r` immediately before the newline stays content — the one place `edit.ts` splits
/// differently from the region it replaces.
pub fn split_replacement(d: &[u8]) -> SplitRegion {
    let mut starts: Vec<u64> = Vec::new();
    let mut text_ends: Vec<u64> = Vec::new();
    let mut endings: Vec<MatchSpan> = Vec::new();
    let mut at: u64 = 0;
    while at <= d.len() as u64 {
        let nl = rt::bytes::find_byte(d, at, d.len() as u64, b'\n');
        starts.push(at);
        if nl >= d.len() as u64 {
            text_ends.push(d.len() as u64);
            at = d.len() as u64 + 1;
        } else {
            text_ends.push(nl);
            endings.push(MatchSpan {
                start: nl,
                end: nl + 1,
            });
            at = nl + 1;
        }
    }
    SplitRegion {
        starts,
        text_ends,
        endings,
    }
}

pub fn split_region(d: &[u8]) -> SplitRegion {
    let mut starts: Vec<u64> = Vec::new();
    let mut text_ends: Vec<u64> = Vec::new();
    let mut endings: Vec<MatchSpan> = Vec::new();
    let mut at: u64 = 0;
    while at <= d.len() as u64 {
        let nl = rt::bytes::find_byte(d, at, d.len() as u64, b'\n');
        if nl >= d.len() as u64 {
            starts.push(at);
            text_ends.push(d.len() as u64);
            at = d.len() as u64 + 1;
        } else {
            if nl > at && d[(nl - 1) as usize] == 0x0d {
                starts.push(at);
                text_ends.push(nl - 1);
                endings.push(MatchSpan {
                    start: nl - 1,
                    end: nl + 1,
                });
            } else {
                starts.push(at);
                text_ends.push(nl);
                endings.push(MatchSpan {
                    start: nl,
                    end: nl + 1,
                });
            }
            at = nl + 1;
        }
    }
    SplitRegion {
        starts,
        text_ends,
        endings,
    }
}

/// `alignLines`: for each line of the replacement, the region line it keeps or takes the place of,
/// by the same longest-common-subsequence walk and the same `>=` tie (the old side advances first).
/// Lines are interned into 32-bit IDs via `key_hash` buckets confirmed once per line with
/// `key_same`, so both walks compare single integers and the table is four bytes a cell.
pub fn align_lines(
    reg: &[u8],
    before: &SplitRegion,
    after: &[u8],
    after_ranges: &SplitRegion,
) -> Vec<i64> {
    let bl = before.starts.len() as u64;
    let al = after_ranges.starts.len() as u64;
    let mut out: Vec<i64> = vec![-1; al as usize];
    if bl == 0 || al == 0 {
        return out;
    }
    if bl + 1 > ALIGN_MAX_CELLS / (al + 1) {
        return out;
    }
    let width = al + 1;
    let mut table: Vec<u32> = vec![0; ((bl + 1) * width) as usize];
    let mut b_ids: Vec<u32> = Vec::with_capacity(bl as usize);
    let mut a_ids: Vec<u32> = Vec::with_capacity(al as usize);
    // Index the shorter side (`< 2,000` lines under `ALIGN_MAX_CELLS`) so the bucket table stays small.
    if bl <= al {
        assign_align_ids(reg, before, after, after_ranges, &mut b_ids, &mut a_ids);
    } else {
        assign_align_ids(after, after_ranges, reg, before, &mut a_ids, &mut b_ids);
    }
    {
        let tbl = &mut table[..((bl + 1) * width) as usize];
        fill_align_table(tbl, &b_ids, &a_ids, bl, al);
    }
    // A "gap" is the run of old and new lines between two kept lines: `gi`/`gj` mark where it
    // started, so flushing needs no accumulator and a file with many gaps stays exact (an
    // accumulator that is not cleared between gaps pairs later gaps with earlier ones).
    let mut pi: u64 = 0;
    let mut pj: u64 = 0;
    let mut gi: u64 = 0;
    let mut gj: u64 = 0;
    while pi < bl && pj < al {
        if b_ids[pi as usize] == a_ids[pj as usize] {
            flush_gap(&mut out, gi, gj, pi, pj);
            out[pj as usize] = pi as i64;
            pj += 1;
            pi += 1;
            gi = pi;
            gj = pj;
        } else if table[((pi + 1) * width + pj) as usize] >= table[(pi * width + pj + 1) as usize] {
            pi += 1;
        } else {
            pj += 1;
        }
    }
    flush_gap(&mut out, gi, gj, bl, al);
    out
}

pub(crate) fn fill_align_table(tbl: &mut [u32], b_ids: &[u32], a_ids: &[u32], bl: u64, al: u64) {
    let width = al.wrapping_add(1);
    if (tbl.len() as u64) < bl.wrapping_add(1).wrapping_mul(width)
        || (b_ids.len() as u64) < bl
        || (a_ids.len() as u64) < al
    {
        return;
    }
    let mut i = bl;
    while i > 0 {
        i = i.wrapping_sub(1);
        let bi = b_ids[i as usize];
        let ri = i.wrapping_mul(width);
        let ri1 = ri.wrapping_add(width);
        let mut right: u32 = 0;
        let mut diag: u32 = 0;
        let mut j = al;
        while j > 0 {
            j = j.wrapping_sub(1);
            let down = tbl[ri1.wrapping_add(j) as usize];
            let v: u32 = if bi == a_ids[j as usize] {
                diag.wrapping_add(1)
            } else if down >= right {
                down
            } else {
                right
            };
            tbl[ri.wrapping_add(j) as usize] = v;
            right = v;
            diag = down;
        }
    }
}

/// The 1-based ID in the bucket starting at `head` whose normalized, right-trimmed line matches
/// `probe[p0..p1]`, or `0` when absent.
pub(crate) fn find_align_id(
    indexed: &[u8],
    indexed_ranges: &SplitRegion,
    hashes: &[u64],
    next: &[u32],
    head: u32,
    h: u64,
    probe: &[u8],
    p0: u64,
    p1: u64,
) -> u32 {
    let mut cur = head;
    while cur != 0 {
        let rep = (cur - 1) as u64;
        if hashes[rep as usize] == h {
            if key_same(
                indexed,
                indexed_ranges.starts[rep as usize],
                indexed_ranges.text_ends[rep as usize],
                probe,
                p0,
                p1,
            ) {
                return cur;
            }
        }
        cur = next[rep as usize];
    }
    0
}

/// Assigns 1-based exact line IDs to `indexed` (the shorter side, `< 2,000` lines under
/// `ALIGN_MAX_CELLS`) and matching IDs (or `0` when absent) to `probed`, deduplicating in
/// `key_hash` buckets confirmed with `key_same`.
pub(crate) fn assign_align_ids(
    indexed: &[u8],
    indexed_ranges: &SplitRegion,
    probed: &[u8],
    probed_ranges: &SplitRegion,
    indexed_ids: &mut Vec<u32>,
    probed_ids: &mut Vec<u32>,
) {
    let n = indexed_ranges.starts.len() as u64;
    let m = probed_ranges.starts.len() as u64;
    let cap = next_pow2(n * 2);
    let mask = cap - 1;
    let mut heads: Vec<u32> = vec![0; cap as usize];
    let mut next: Vec<u32> = vec![0; n as usize];
    let mut hashes: Vec<u64> = Vec::with_capacity(n as usize);
    for i in 0..n {
        let s = indexed_ranges.starts[i as usize];
        let e = indexed_ranges.text_ends[i as usize];
        let h = key_hash(indexed, s, e);
        hashes.push(h);
        let bucket = (h.wrapping_mul(HASH_MIX) >> 32) & mask;
        let found = find_align_id(
            indexed,
            indexed_ranges,
            &hashes,
            &next,
            heads[bucket as usize],
            h,
            indexed,
            s,
            e,
        );
        if found != 0 {
            indexed_ids.push(found);
        } else {
            let id = (i + 1) as u32;
            next[i as usize] = heads[bucket as usize];
            heads[bucket as usize] = id;
            indexed_ids.push(id);
        }
    }
    for j in 0..m {
        let s = probed_ranges.starts[j as usize];
        let e = probed_ranges.text_ends[j as usize];
        let h = key_hash(probed, s, e);
        let bucket = (h.wrapping_mul(HASH_MIX) >> 32) & mask;
        probed_ids.push(find_align_id(
            indexed,
            indexed_ranges,
            &hashes,
            &next,
            heads[bucket as usize],
            h,
            probed,
            s,
            e,
        ));
    }
}

/// Each line of a gap `[i0, i1)` x `[j0, j1)` takes the place of the region line at the same offset
/// in the gap; a gap with more replacement lines than region lines leaves the rest with no
/// counterpart.
pub(crate) fn flush_gap(out: &mut Vec<i64>, i0: u64, j0: u64, i1: u64, j1: u64) {
    let mut i = i0;
    let mut j = j0;
    while j < j1 {
        out[j as usize] = if i < i1 { i as i64 } else { -1 };
        i += 1;
        j += 1;
    }
}

/// `replacement.replaceAll("\n", ending)`.
pub fn expand_endings(replacement: &[u8], e: Ending) -> Bytes {
    let mut out = Bytes::with_capacity(
        (replacement.len() as u64 + replacement.len() as u64 / 8 + 8) as usize,
    );
    let mut at: u64 = 0;
    while at < replacement.len() as u64 {
        let nl = rt::bytes::find_byte(replacement, at, replacement.len() as u64, b'\n');
        if nl >= replacement.len() as u64 {
            rt::push_bytes(&mut out, &replacement[at as usize..replacement.len()]);
            break;
        }
        if nl > at {
            rt::push_bytes(&mut out, &replacement[at as usize..nl as usize]);
        }
        push_ending(&mut out, e);
        at = nl + 1;
    }
    out
}

/// `withRegionEndings`: a replacement line that keeps a region line reuses that line's ending, a
/// line that changes in place reuses the ending of the line it replaces, and only lines past those
/// take `fallback`.
pub fn with_region_endings(reg: &[u8], replacement: &[u8], fallback: Ending) -> Bytes {
    let repl_nl = rt::bytes::find_byte(replacement, 0, replacement.len() as u64, b'\n')
        < replacement.len() as u64;
    if !repl_nl {
        return copy_bytes(replacement);
    }
    let reg_nl = rt::bytes::find_byte(reg, 0, reg.len() as u64, b'\n') < reg.len() as u64;
    if !reg_nl {
        if matches!(fallback, Ending::Lf) {
            return copy_bytes(replacement);
        }
        return expand_endings(replacement, fallback);
    }
    if matches!(fallback, Ending::Lf) && !contains_crlf(reg) {
        return copy_bytes(replacement);
    }
    if matches!(fallback, Ending::Crlf) && !has_bare_lf(reg) {
        return expand_endings(replacement, Ending::Crlf);
    }
    let before = split_region(reg);
    let after = split_replacement(replacement);
    let align = align_lines(reg, &before, replacement, &after);
    let mut fixed =
        Bytes::with_capacity((replacement.len() as u64 + reg.len() as u64 / 4 + 16) as usize);
    for j in 0..after.starts.len() as u64 {
        rt::push_bytes(
            &mut fixed,
            &replacement[after.starts[j as usize] as usize..after.text_ends[j as usize] as usize],
        );
        if j + 1 < after.starts.len() as u64 {
            let e = region_ending(&before, align[j as usize], fallback);
            push_ending(&mut fixed, e);
        }
    }
    fixed
}

/// The ending the alignment names, or `fallback` when the line has no region counterpart (or sits
/// past the last recorded one, exactly as JavaScript indexes past the array).
pub(crate) fn region_ending(before: &SplitRegion, idx: i64, fallback: Ending) -> Ending {
    if idx < 0 {
        return fallback;
    }
    let k = idx as u64;
    if k >= before.endings.len() as u64 {
        return fallback;
    }
    let e = before.endings[k as usize];
    if e.end - e.start == 2 {
        Ending::Crlf
    } else {
        Ending::Lf
    }
}
