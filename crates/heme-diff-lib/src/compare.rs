//! `pkg/diff/compare.blood`.
use crate::*;

/// How to compare horizontal and vertical whitespace *within* a line.
/// Change keeps leading whitespace significant, but not its amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    Exact,
    Trailing,
    Change,
    All,
}

/// The default filters likely noise and bounds the search on a difficult
/// rewrite. Minimal keeps every candidate and searches to the true meeting
/// point (possibly quadratic, as with `diff -d`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    Standard,
    Minimal,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub space: Space,
    pub ignore_case: bool,
    pub ignore_blank: bool,
    pub algorithm: Algorithm,
}

impl Options {
    pub fn normalizes(self) -> bool {
        self.ignore_case || self.space != Space::Exact
    }
}

#[inline]
pub(crate) fn white(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\r' || c == 11 || c == 12
}

#[inline]
pub(crate) fn trimmed(d: &[u8]) -> &[u8] {
    let mut end = d.len() as u64;
    while end > 0 && white(d[(end - 1) as usize]) {
        end -= 1;
    }
    &d[..end as usize]
}

/// One unit of the comparison key. On a trimmed line a run of whitespace
/// always has a following byte. -b keeps the run but forgets its length.
#[inline]
pub(crate) fn unit(line: &[u8], at: &mut u64, o: Options) -> u8 {
    if matches!(o.space, Space::All | Space::Change) && white(line[*at as usize]) {
        while *at < line.len() as u64 && white(line[*at as usize]) {
            *at += 1;
        }
        if matches!(o.space, Space::Change) {
            return b' ';
        }
    }
    let c = line[*at as usize];
    *at += 1;
    if o.ignore_case {
        c.to_ascii_lowercase()
    } else {
        c
    }
}

pub(crate) fn bytes_eq_icase(a: &[u8], b: &[u8]) -> bool {
    let n = a.len() as u64;
    if n != b.len() as u64 {
        return false;
    }
    let mut i: u64 = 0;
    if a.len() as u64 == n && b.len() as u64 == n && n >= 64 {
        let lim64 = n.wrapping_sub(64);
        while i <= lim64 {
            let w0_: &[_; 64] = rt::window(a, i);
            let a0 = U8x32::load(w0_, 0).to_ascii_lower();
            let w1_: &[_; 64] = rt::window(b, i);
            let b0 = U8x32::load(w1_, 0).to_ascii_lower();
            let a1 = U8x32::load(w0_, 32).to_ascii_lower();
            let b1 = U8x32::load(w1_, 32).to_ascii_lower();
            if ((!a0.eq(b0)) | (!a1.eq(b1))).any() {
                return false;
            }
            i = i.wrapping_add(64);
        }
    }
    if n.wrapping_sub(i) >= 32 {
        let av = U8x32::load(a, i as usize).to_ascii_lower();
        let bv = U8x32::load(b, i as usize).to_ascii_lower();
        if (!av.eq(bv)).any() {
            return false;
        }
        i = i.wrapping_add(32);
    }
    if n.wrapping_sub(i) >= 16 {
        let av = U8x16::load(a, i as usize).to_ascii_lower();
        let bv = U8x16::load(b, i as usize).to_ascii_lower();
        if (!av.eq(bv)).any() {
            return false;
        }
        i = i.wrapping_add(16);
    }
    for k in i..n {
        if a[k as usize] != b[k as usize]
            && a[k as usize].to_ascii_lowercase() != b[k as usize].to_ascii_lowercase()
        {
            return false;
        }
    }
    true
}

pub(crate) fn ascii_lower_in_place(dst: &mut [u8], from: u64) {
    let n = dst.len() as u64;
    let mut at = from;
    if n >= 64 {
        let lim64 = n.wrapping_sub(64);
        while at <= lim64 {
            let w2_: &[_; 64] = rt::window(dst, at);
            let v0 = U8x32::load(w2_, 0).to_ascii_lower();
            let v1 = U8x32::load(w2_, 32).to_ascii_lower();
            v0.store(dst, at as usize);
            v1.store(dst, at.wrapping_add(32) as usize);
            at = at.wrapping_add(64);
        }
    }
    if n.wrapping_sub(at) >= 32 {
        let v = U8x32::load(dst, at as usize).to_ascii_lower();
        v.store(dst, at as usize);
        at = at.wrapping_add(32);
    }
    if n.wrapping_sub(at) >= 16 {
        let v = U8x16::load(dst, at as usize).to_ascii_lower();
        v.store(dst, at as usize);
        at = at.wrapping_add(16);
    }
    while at < n {
        dst[at as usize] = dst[at as usize].to_ascii_lowercase();
        at = at.wrapping_add(1);
    }
}

/// Exact one-to-one line equality under the selected folding rules. No
/// copies or indexes. With -B a false result still requires finding the
/// changed runs: only a *whole* blank change can be ignored.
pub fn same_lines(a: &[u8], b: &[u8], o: Options) -> bool {
    if o.space == Space::Exact {
        return if !o.ignore_case {
            rt::bytes::eq(a, b)
        } else {
            bytes_eq_icase(a, b)
        };
    }
    let ic = o.ignore_case;
    let mut i: u64 = 0;
    let mut j: u64 = 0;
    let mut a_bol = true;
    let mut b_bol = true;
    loop {
        let rem = (a.len() as u64)
            .wrapping_sub(i)
            .min((b.len() as u64).wrapping_sub(j));
        let mut k: u64 = 0;
        if !ic {
            while rem.wrapping_sub(k) >= 32 {
                let m = (!U8x32::load(a, i.wrapping_add(k) as usize)
                    .eq(U8x32::load(b, j.wrapping_add(k) as usize)))
                .bitmask();
                if m != 0 {
                    k = k.wrapping_add(m.trailing_zeros() as u32 as u64);
                    break;
                }
                k = k.wrapping_add(32);
            }
            while k < rem && a[i.wrapping_add(k) as usize] == b[j.wrapping_add(k) as usize] {
                k = k.wrapping_add(1);
            }
        } else {
            while rem.wrapping_sub(k) >= 32 {
                let m = (!U8x32::load(a, i.wrapping_add(k) as usize)
                    .to_ascii_lower()
                    .eq(U8x32::load(b, j.wrapping_add(k) as usize).to_ascii_lower()))
                .bitmask();
                if m != 0 {
                    k = k.wrapping_add(m.trailing_zeros() as u32 as u64);
                    break;
                }
                k = k.wrapping_add(32);
            }
            while k < rem
                && a[i.wrapping_add(k) as usize].to_ascii_lowercase()
                    == b[j.wrapping_add(k) as usize].to_ascii_lowercase()
            {
                k = k.wrapping_add(1);
            }
        }
        if k > 0 {
            i = i.wrapping_add(k);
            j = j.wrapping_add(k);
            let nl = a[i.wrapping_sub(1) as usize] == b'\n';
            a_bol = nl;
            b_bol = nl;
        }
        let ae = i >= a.len() as u64;
        let be = j >= b.len() as u64;
        if ae && be {
            return true;
        }
        if (ae || be) && a_bol && b_bol {
            return false;
        }
        let ca: u8 = if !ae { a[i as usize] } else { b'\n' };
        let cb: u8 = if !be { b[j as usize] } else { b'\n' };
        if o.space == Space::All {
            if white(ca) {
                while i < a.len() as u64 && white(a[i as usize]) {
                    i = i.wrapping_add(1);
                }
                a_bol = false;
                continue;
            }
            if white(cb) {
                while j < b.len() as u64 && white(b[j as usize]) {
                    j = j.wrapping_add(1);
                }
                b_bol = false;
                continue;
            }
        } else if o.space == Space::Change && (white(ca) || white(cb)) {
            let prev = !a_bol
                && !b_bol
                && i > 0
                && j > 0
                && white(a[i.wrapping_sub(1) as usize])
                && white(b[j.wrapping_sub(1) as usize]);
            let wa = white(ca);
            let wb = white(cb);
            if wa {
                while i < a.len() as u64 && white(a[i as usize]) {
                    i = i.wrapping_add(1);
                }
                a_bol = false;
            }
            if wb {
                while j < b.len() as u64 && white(b[j as usize]) {
                    j = j.wrapping_add(1);
                }
                b_bol = false;
            }
            if (wa && wb)
                || prev
                || ((i >= a.len() as u64 || a[i as usize] == b'\n')
                    && (j >= b.len() as u64 || b[j as usize] == b'\n'))
            {
                continue;
            }
            return false;
        } else if o.space == Space::Trailing && (white(ca) || white(cb)) {
            if white(ca) {
                while i < a.len() as u64 && white(a[i as usize]) {
                    i = i.wrapping_add(1);
                }
                a_bol = false;
            }
            if white(cb) {
                while j < b.len() as u64 && white(b[j as usize]) {
                    j = j.wrapping_add(1);
                }
                b_bol = false;
            }
            if (i >= a.len() as u64 || a[i as usize] == b'\n')
                && (j >= b.len() as u64 || b[j as usize] == b'\n')
            {
                continue;
            }
            return false;
        } else if ca != cb {
            return false;
        }
        if !ae && ca == b'\n' && !be && cb == b'\n' {
            i = i.wrapping_add(1);
            j = j.wrapping_add(1);
            a_bol = true;
            b_bol = true;
            continue;
        }
        if !ae && ca == b'\n' && be {
            return i.wrapping_add(1) == a.len() as u64;
        }
        return !be && cb == b'\n' && ae && j.wrapping_add(1) == b.len() as u64;
    }
}

pub(crate) fn find_ascii_upper_bytes(d: &[u8]) -> u64 {
    let n = d.len() as u64;
    let mut first: u64 = 0;
    if n >= 64 {
        let lim64 = n.wrapping_sub(64);
        while first <= lim64 {
            let w3_: &[_; 64] = rt::window(d, first);
            let m0 = U8x32::load(w3_, 0).in_range(65, 90);
            let m1 = U8x32::load(w3_, 32).in_range(65, 90);
            if (m0 | m1).any() {
                break;
            }
            first = first.wrapping_add(64);
        }
    }
    while first < n {
        let c = d[first as usize];
        if c >= 65 && c <= 90 {
            break;
        }
        first = first.wrapping_add(1);
    }
    first
}

/// Copy `d` while lowercasing ASCII bytes from `first` in L1-resident chunks so
/// multi-megabyte inputs avoid a second full pass across the output buffer.
pub(crate) fn lower_copy_from(d: &[u8], first: u64) -> Bytes {
    let mut out = Bytes::with_capacity((d.len() as u64).wrapping_add(1) as usize);
    if first > 0 {
        rt::push_bytes(&mut out, &d[..first as usize]);
    }
    let mut at = first;
    while at < d.len() as u64 {
        let chunk = (d.len() as u64).wrapping_sub(at).min(32768u64);
        let base = out.len() as u64;
        rt::push_bytes(&mut out, &d[at as usize..at.wrapping_add(chunk) as usize]);
        let dst = &mut out[base as usize..base.wrapping_add(chunk) as usize];
        ascii_lower_in_place(dst, 0);
        at = at.wrapping_add(chunk);
    }
    out
}

/// Copy `1..=32` bytes using a single branchless 32-byte SIMD load/store (trailing bytes
/// beyond the committed length are overwritten by subsequent writes or truncated at EOF).
#[inline(always)]
pub(crate) fn copy_word_wild(dst: &mut [u8], wp: u64, d: &[u8], src: u64) {
    U8x32::load(d, src as usize).store(dst, wp as usize);
}

#[inline(always)]
pub(crate) fn flush_sp(dst: &mut [u8], wp: &mut u64, pending: &mut bool) {
    if *pending {
        dst[*wp as usize] = b' ';
        *wp = (*wp).wrapping_add(1);
        *pending = false;
    }
}

#[inline(always)]
pub(crate) fn norm_ws_buf(dst: &mut [u8], d: &[u8], starts: &mut Vec<u64>, collapse: bool) -> u64 {
    let n = d.len() as u64;
    if (dst.len() as u64) < n.wrapping_add(1) {
        return 0;
    }
    let sp = U8x32::splat(32);
    let mut pending_sp = false;
    let mut wp: u64 = 0;
    let mut base: u64 = 0;
    if n >= 64 {
        let lim = n.wrapping_sub(64);
        while base <= lim && wp <= base {
            let v = U8x32::load(d, base as usize);
            let raw_m = v.le(sp).bitmask();
            // Isolated single `' '` strictly between bytes `> 32` inside this chunk (excluding
            // bit 31 and any space adjacent to `pending_sp`) stays verbatim when collapsing.
            let keep_sp = if collapse {
                let sp_m = v.eq(sp).bitmask();
                let prev_m = (raw_m << 1u32) | (if pending_sp { 1 } else { 0 });
                sp_m & 0x7fff_fffe & (prev_m ^ 0xffff_ffff) & ((raw_m >> 1u32) ^ 0xffff_ffff)
            } else {
                0
            };
            let mut lo_m = raw_m & (keep_sp ^ 0xffff_ffff);
            if lo_m == 0 {
                if collapse {
                    flush_sp(dst, &mut wp, &mut pending_sp);
                }
                v.store(dst, wp as usize);
                wp = wp.wrapping_add(32);
                base = base.wrapping_add(32);
                continue;
            }
            let mut pos: u64 = 0;
            while lo_m != 0 {
                let tz = lo_m.trailing_zeros() as u32 as u64;
                if tz > pos {
                    if collapse {
                        flush_sp(dst, &mut wp, &mut pending_sp);
                    }
                    copy_word_wild(dst, wp, d, base.wrapping_add(pos));
                    wp = wp.wrapping_add(tz.wrapping_sub(pos));
                }
                let c = d[base.wrapping_add(tz) as usize];
                if c == b' ' {
                    if collapse {
                        pending_sp = true;
                    }
                } else if c == b'\n' {
                    if collapse {
                        pending_sp = false;
                    }
                    dst[wp as usize] = b'\n';
                    wp = wp.wrapping_add(1);
                    starts.push(wp);
                } else if white(c) {
                    if collapse {
                        pending_sp = true;
                    }
                } else {
                    if collapse {
                        flush_sp(dst, &mut wp, &mut pending_sp);
                    }
                    dst[wp as usize] = c;
                    wp = wp.wrapping_add(1);
                }
                pos = tz.wrapping_add(1);
                lo_m &= lo_m.wrapping_sub(1);
            }
            if pos < 32 {
                if collapse {
                    flush_sp(dst, &mut wp, &mut pending_sp);
                }
                copy_word_wild(dst, wp, d, base.wrapping_add(pos));
                wp = wp.wrapping_add(32u64.wrapping_sub(pos));
            }
            base = base.wrapping_add(32);
        }
    }
    while base < n {
        let c = d[base as usize];
        if white(c) {
            if collapse {
                pending_sp = true;
            }
        } else if c == b'\n' {
            if collapse {
                pending_sp = false;
            }
            dst[wp as usize] = b'\n';
            wp = wp.wrapping_add(1);
            starts.push(wp);
        } else {
            if collapse {
                flush_sp(dst, &mut wp, &mut pending_sp);
            }
            dst[wp as usize] = c;
            wp = wp.wrapping_add(1);
        }
        base = base.wrapping_add(1);
    }
    if n > 0 && d[n.wrapping_sub(1) as usize] != b'\n' {
        dst[wp as usize] = b'\n';
        wp = wp.wrapping_add(1);
        starts.push(wp);
    }
    wp
}

pub(crate) fn norm_trailing_spare(sw: &mut SpareWriter, d: &[u8], starts: &mut Vec<u64>) {
    let mut at: u64 = 0;
    let mut run: u64 = 0;
    while at < d.len() as u64 {
        let nl = rt::bytes::find_byte(d, at, d.len() as u64, b'\n');
        if nl < d.len() as u64 && (nl == at || !white(d[nl.wrapping_sub(1) as usize])) {
            starts.push(
                sw.written_len()
                    .wrapping_add(nl.wrapping_add(1).wrapping_sub(run)),
            );
        } else {
            if at > run {
                spare_push_bytes_fast(sw, &d[run as usize..at as usize]);
            }
            let line = trimmed(&d[at as usize..nl as usize]);
            if !line.is_empty() {
                spare_push_bytes_fast(sw, line);
            }
            sw.push(b'\n');
            starts.push(sw.written_len());
            run = if nl < d.len() as u64 {
                nl.wrapping_add(1)
            } else {
                d.len() as u64
            };
        }
        at = nl.wrapping_add(1);
    }
    if d.len() as u64 > run {
        sw.push_bytes(&d[run as usize..d.len()]);
    }
}

pub(crate) fn normalized_space_indexed(
    d: &[u8],
    options: Options,
    lines_hint: u64,
) -> (Bytes, Vec<u64>) {
    let mut starts: Vec<u64> = Vec::with_capacity((lines_hint + 1) as usize);
    starts.push(0);
    let mut out = if matches!(options.space, Space::Change | Space::All) {
        let mut buf: Vec<u8> = vec![0; d.len() + 1];
        let wp = {
            let dst = &mut buf[..d.len() + 1];
            if matches!(options.space, Space::Change) {
                norm_ws_buf(dst, d, &mut starts, true)
            } else {
                norm_ws_buf(dst, d, &mut starts, false)
            }
        };
        buf.truncate(wp as usize);
        buf
    } else {
        let mut b = Bytes::with_capacity(d.len() + 1);
        let _ = write_spare(&mut b, d.len() as u64 + 1, |sw: &mut SpareWriter| {
            norm_trailing_spare(sw, d, &mut starts)
        });
        b
    };
    if options.ignore_case && !out.is_empty() {
        let first = find_ascii_upper_bytes(&out);
        if first < out.len() as u64 {
            let dst = &mut out[..];
            ascii_lower_in_place(dst, first);
        }
    }
    (out, starts)
}

/// Preserve the line count, even for a whitespace-only unterminated last
/// line. Space-insensitive comparison ignores the final line terminator.
pub(crate) fn normalized(d: &[u8], o: Options) -> Bytes {
    if o.space == Space::Exact {
        if o.ignore_case {
            let first = find_ascii_upper_bytes(d);
            if first < d.len() as u64 {
                return lower_copy_from(d, first);
            }
        }
        let mut out = Bytes::with_capacity(d.len() + 1);
        rt::push_bytes(&mut out, d);
        return out;
    }
    let (out, _) = normalized_space_indexed(d, o, (d.len() as u64 >> 5) + 2);
    out
}

/// The complete line index and edit script, ready for one or more renderers.
/// Only offsets survive the search: all bytes still belong to the caller.
/// In particular, normalized comparison never leaks normalized text into a patch.
#[derive(Clone, Debug)]
pub struct Comparison {
    pub left: Vec<u64>,
    pub right: Vec<u64>,
    pub edits: Vec<Edit>,
    pub opts: Options,
}

pub(crate) fn clamp_edges(sa_len: u64, sb_len: u64, head: u64, tail: u64) -> (u64, u64) {
    let na = if sa_len > 0 { sa_len - 1 } else { 0 };
    let nb = if sb_len > 0 { sb_len - 1 } else { 0 };
    let max_lines = na.min(nb);
    if tail > max_lines || head > max_lines - tail {
        (0, 0)
    } else {
        (head, tail)
    }
}

pub(crate) fn compare_with_edges(
    a: &[u8],
    b: &[u8],
    opts: Options,
    head: u64,
    tail: u64,
) -> Comparison {
    let left = split_starts(a);
    let right = split_starts(b);
    compare_indexed(a, left, b, right, opts, head, tail)
}

pub(crate) fn compare_indexed(
    a: &[u8],
    left: Vec<u64>,
    b: &[u8],
    right: Vec<u64>,
    opts: Options,
    head: u64,
    tail: u64,
) -> Comparison {
    let (h, t) = clamp_edges(left.len() as u64, right.len() as u64, head, tail);
    let na_l = if !left.is_empty() {
        left.len() as u64 - 1
    } else {
        0
    };
    let nb_l = if !right.is_empty() {
        right.len() as u64 - 1
    } else {
        0
    };
    let edits = if opts.normalizes() {
        if (h > 0 || t > 0)
            && left[h as usize] + (a.len() as u64 - left[(na_l - t) as usize]) >= TRIM_MIN_BYTES
        {
            let a0 = left[h as usize];
            let b0 = right[h as usize];
            let ma = &a[a0 as usize..left[(na_l - t) as usize] as usize];
            let mb = &b[b0 as usize..right[(nb_l - t) as usize] as usize];
            let mid = if opts.space == Space::Exact {
                let fa = find_ascii_upper_bytes(ma);
                let fb = find_ascii_upper_bytes(mb);
                if fa == ma.len() as u64 && fb == mb.len() as u64 {
                    return {
                        let item_25__ = aligned(a, &left, b, &right, h, t, opts.algorithm);
                        Comparison {
                            left,
                            right,
                            edits: item_25__,
                            opts,
                        }
                    };
                }
                let na = if fa == ma.len() as u64 {
                    copy_bytes(ma)
                } else {
                    lower_copy_from(ma, fa)
                };
                let nb = if fb == mb.len() as u64 {
                    copy_bytes(mb)
                } else {
                    lower_copy_from(mb, fb)
                };
                let mut sa: Vec<u64> = Vec::with_capacity((na_l - t - h + 1) as usize);
                for k in h..na_l - t + 1 {
                    sa.push(left[k as usize] - a0);
                }
                let mut sb: Vec<u64> = Vec::with_capacity((nb_l - t - h + 1) as usize);
                for k in h..nb_l - t + 1 {
                    sb.push(right[k as usize] - b0);
                }
                aligned(&na, &sa, &nb, &sb, 0, 0, opts.algorithm)
            } else {
                let (na, sa) = normalized_space_indexed(ma, opts, na_l - t - h + 1);
                let (nb, sb) = normalized_space_indexed(mb, opts, nb_l - t - h + 1);
                aligned(&na, &sa, &nb, &sb, 0, 0, opts.algorithm)
            };
            let mut out = Vec::with_capacity(mid.len() + 2);
            if h > 0 {
                emit(&mut out, EditOp::Equal, 0, h, 0, h);
            }
            for &e in mid.iter() {
                emit(
                    &mut out,
                    e.op,
                    e.a_start + h,
                    e.a_len,
                    e.b_start + h,
                    e.b_len,
                );
            }
            if t > 0 {
                emit(&mut out, EditOp::Equal, na_l - t, t, nb_l - t, t);
            }
            return Comparison {
                left,
                right,
                edits: merge_edits(out),
                opts,
            };
        }
        if opts.space == Space::Exact {
            // ASCII folding never moves a line boundary; skip copying inputs already lowercase.
            let fa = find_ascii_upper_bytes(a);
            let fb = find_ascii_upper_bytes(b);
            if fa == a.len() as u64 && fb == b.len() as u64 {
                aligned(a, &left, b, &right, h, t, opts.algorithm)
            } else if fa == a.len() as u64 {
                let nb = lower_copy_from(b, fb);
                aligned(a, &left, &nb, &right, h, t, opts.algorithm)
            } else if fb == b.len() as u64 {
                let na = lower_copy_from(a, fa);
                aligned(&na, &left, b, &right, h, t, opts.algorithm)
            } else {
                let na = lower_copy_from(a, fa);
                let nb = lower_copy_from(b, fb);
                aligned(&na, &left, &nb, &right, h, t, opts.algorithm)
            }
        } else {
            let (na, sa) = normalized_space_indexed(a, opts, left.len() as u64);
            let (nb, sb) = normalized_space_indexed(b, opts, right.len() as u64);
            let (nh, nt) = clamp_edges(sa.len() as u64, sb.len() as u64, h, t);
            aligned(&na, &sa, &nb, &sb, nh, nt, opts.algorithm)
        }
    } else {
        aligned(a, &left, b, &right, h, t, opts.algorithm)
    };
    Comparison {
        left,
        right,
        edits,
        opts,
    }
}

/// Builds `right` line offsets by copying `left`'s matching prefix/suffix and indexing only `b`'s middle.
pub(crate) fn split_right_shared(
    left: &[u64],
    a_len: u64,
    b: &[u8],
    pref: u64,
    pref_lines: u64,
    suf: u64,
    suf_lines: u64,
) -> Vec<u64> {
    let mid = split_starts(&b[pref as usize..(b.len() as u64).wrapping_sub(suf) as usize]);
    let a_suf_i = (left.len() as u64).wrapping_sub(1).wrapping_sub(suf_lines);
    let mut right: Vec<u64> = Vec::with_capacity(
        pref_lines
            .wrapping_add(mid.len() as u64)
            .wrapping_add(suf_lines)
            .wrapping_add(1) as usize,
    );
    for k in 0..pref_lines.wrapping_add(1) {
        right.push(left[k as usize]);
    }
    for k in 1..mid.len() as u64 {
        right.push(pref.wrapping_add(mid[k as usize]));
    }
    if suf > 0 {
        let delta = (b.len() as u64).wrapping_sub(a_len);
        for k in a_suf_i.wrapping_add(1)..left.len() as u64 {
            right.push(left[k as usize].wrapping_add(delta));
        }
    }
    right
}

/// Compare with the boundary tie-break used for `context` lines of output.
/// The line index is retained, but the table and both frontiers die here.
pub fn compare(a: &[u8], b: &[u8], opts: Options, context: u64) -> Comparison {
    let (raw_pref, pref_lines) = common_prefix_with_lines(a, b);
    if raw_pref == a.len() as u64 && raw_pref == b.len() as u64 {
        let left = split_starts(a);
        let mut right: Vec<u64> = Vec::with_capacity(left.len());
        right.extend_from_slice(&left);
        let mut edits: Vec<Edit> = Vec::new();
        if left.len() > 1 {
            let n = left.len() as u64 - 1;
            emit(&mut edits, EditOp::Equal, 0, n, 0, n);
        }
        return Comparison {
            left,
            right,
            edits,
            opts,
        };
    }
    let pref = snap_prefix_line(a, raw_pref);
    let (suf, suf_nl) = common_suffix_lines_counted(a, b, pref);
    let start = rewind_lines(a, pref, context);
    let a_suf = a.len() as u64 - suf;
    let a_end = advance_lines(a, a_suf, context);
    let lead = line_count(&a[start as usize..pref as usize]);
    let trail = line_count(&a[a_suf as usize..a_end as usize]);
    let suf_lines = if suf == 0 {
        0
    } else if a[a.len() - 1] == b'\n' {
        suf_nl
    } else {
        suf_nl + 1
    };
    let head = pref_lines - lead;
    let tail = suf_lines - trail;
    if pref + suf >= 4096
        && (suf == 0 || b.len() as u64 == suf || b[(b.len() as u64 - suf - 1) as usize] == b'\n')
    {
        let left = split_starts(a);
        if pref_lines < left.len() as u64
            && left[pref_lines as usize] == pref
            && suf_lines < left.len() as u64
            && left[(left.len() as u64 - 1 - suf_lines) as usize] == a_suf
        {
            let right =
                split_right_shared(&left, a.len() as u64, b, pref, pref_lines, suf, suf_lines);
            return compare_indexed(a, left, b, right, opts, head, tail);
        }
        return compare_indexed(a, left, b, split_starts(b), opts, head, tail);
    }
    compare_with_edges(a, b, opts, head, tail)
}

/// Compare slices already clipped by `w = window(full_a, full_b, context_gap(context))`,
/// preserving the exact `head`/`tail` immovable edge horizons so `slide` never pushes a
/// mid-file insertion/deletion past its trailing or leading context lines.
#[inline(always)]
pub fn compare_pretrimmed(
    a: &[u8],
    b: &[u8],
    opts: Options,
    w: Window,
    context: u64,
) -> Comparison {
    let head = if w.lead > context {
        w.lead - context
    } else {
        0
    };
    let tail = if w.trail > context {
        w.trail - context
    } else {
        0
    };
    compare_with_edges(a, b, opts, head, tail)
}

pub(crate) fn blank_bytes(d: &[u8], space: Space) -> bool {
    for &c in d.iter() {
        if c != b'\n' && (space == Space::Exact || !white(c)) {
            return false;
        }
    }
    true
}

/// A half-open range of edits and the lines it covers, with context trimmed
/// at each edge. Starts stay zero-based; the renderer owns display numbering.
#[derive(Clone, Copy, Debug)]
pub struct Section {
    pub from: u64,
    pub to: u64,
    pub a0: u64,
    pub a1: u64,
    pub b0: u64,
    pub b1: u64,
}

pub(crate) fn section(edits: &[Edit], from: u64, to: u64, context: u64) -> Section {
    let lead = if from > 0 {
        context.min(edits[(from - 1) as usize].a_len)
    } else {
        0
    };
    let trail = if to < edits.len() as u64 {
        context.min(edits[to as usize].a_len)
    } else {
        0
    };
    let first = edits[from as usize];
    let last = edits[(to - 1) as usize];
    Section {
        from,
        to,
        a0: first.a_start - lead,
        a1: last.a_start + last.a_len + trail,
        b0: first.b_start - lead,
        b1: last.b_start + last.b_len + trail,
    }
}

pub(crate) fn blank_change(c: &Comparison, a: &[u8], b: &[u8], from: u64, to: u64) -> bool {
    let s = section(&c.edits, from, to, 0);
    blank_bytes(
        &a[c.left[s.a0 as usize] as usize..c.left[s.a1 as usize] as usize],
        c.opts.space,
    ) && blank_bytes(
        &b[c.right[s.b0 as usize] as usize..c.right[s.b1 as usize] as usize],
        c.opts.space,
    )
}

/// With -B the lookahead depends on the *next* change. Keep an ignored
/// change if it lies inside the preceding change's trailing context; a
/// visible change can bridge two full context widths in the usual way.
pub(crate) fn next_nonblank(
    c: &Comparison,
    a: &[u8],
    b: &[u8],
    context: u64,
    gap: u64,
    at: &mut u64,
) -> Option<Section> {
    let edits = &c.edits[..];
    while *at < edits.len() as u64 {
        let from = *at;
        let mut to = next_hunk_end(edits, from, 0);
        let mut visible = !blank_change(c, a, b, from, to);
        while to + 1 < edits.len() as u64 && edits[to as usize].a_len <= gap {
            let end = next_hunk_end(edits, to + 1, 0);
            let blank = blank_change(c, a, b, to + 1, end);
            if blank && edits[to as usize].a_len >= context {
                break;
            }
            if !blank {
                visible = true;
            }
            to = end;
        }
        *at = to + 1;
        if visible {
            return Some(section(edits, from, to, context));
        }
    }
    None
}

impl Comparison {
    /// Advance over one reportable hunk without materializing it. Use context
    /// zero for normal format, ed or a yes/no question.
    pub fn next(&self, a: &[u8], b: &[u8], context: u64, at: &mut u64) -> Option<Section> {
        let edits = &self.edits[..];
        if *at < edits.len() as u64 && matches!(edits[*at as usize].op, EditOp::Equal) {
            *at += 1;
        }
        if *at >= edits.len() as u64 {
            return None;
        }
        let gap = context_gap(context);
        if self.opts.ignore_blank {
            return next_nonblank(self, a, b, context, gap, at);
        }
        let from = *at;
        *at = next_hunk_end(edits, from, gap);
        Some(section(edits, from, *at, context))
    }
}

impl Comparison {
    pub fn changed(&self, a: &[u8], b: &[u8]) -> bool {
        let mut at: u64 = 0;
        matches!(self.next(a, b, 0, &mut at), Some(_))
    }
}

impl Comparison {
    /// Count the changes the reader will see, before adding display context.
    /// An ignored deletion still belongs to the unchanged baseline; ignoring
    /// an insertion does not grow it. Blank lines inside a visible change count.
    pub fn visible_stats(&self, a: &[u8], b: &[u8]) -> Stats {
        let mut s = Stats {
            added: 0,
            deleted: 0,
            equal: self.left.len() as u64 - 1,
        };
        let mut at: u64 = 0;
        while let Some(h) = self.next(a, b, 0, &mut at) {
            s.added += h.b1 - h.b0;
            s.deleted += h.a1 - h.a0;
        }
        s.equal -= s.deleted;
        s
    }
}

impl Section {
    /// The first and last parts are the clipped context, possibly empty.
    /// All other parts directly index the original edit vector.
    pub fn parts(self) -> u64 {
        self.to - self.from + 2
    }
}

impl Section {
    pub fn part(self, edits: &[Edit], k: u64) -> Edit {
        if k == 0 {
            let n = edits[self.from as usize].a_start - self.a0;
            return Edit {
                op: EditOp::Equal,
                a_start: self.a0,
                a_len: n,
                b_start: self.b0,
                b_len: n,
            };
        }
        if k + 1 == self.parts() {
            let last = edits[(self.to - 1) as usize];
            let n = self.a1 - last.a_start - last.a_len;
            return Edit {
                op: EditOp::Equal,
                a_start: self.a1 - n,
                a_len: n,
                b_start: self.b1 - n,
                b_len: n,
            };
        }
        edits[(self.from + k - 1) as usize]
    }
}
