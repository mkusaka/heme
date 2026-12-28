//! `pkg/diff/merge3.blood`.
use crate::*;

/// How a conflicting hunk renders: `Merge` writes only `<<<<<<<` / `=======` / `>>>>>>>`,
/// `Diff3` adds the `|||||||` base section, and `Zdiff3` peels the lines both sides already
/// agree on out of the hunk before marking what is left.
#[derive(Clone, Copy, Debug)]
pub enum ConflictStyle {
    Merge,
    Diff3,
    Zdiff3,
}

/// One 3-way line merge's knobs: the marker width (Git's `%L`), the style, the labels Git hands
/// a driver, and whether a one-line list conflict may resolve by set union.
#[derive(Clone, Debug)]
pub struct Merge3Options {
    /// `0` means 7, and anything over 64 counts as 64.
    pub marker_size: u64,
    pub style: ConflictStyle,
    pub base_label: Str,
    pub ours_label: Str,
    pub theirs_label: Str,
    /// Resolve a 1-line list conflict (`@derive(Eq, Show)`, `needs { a, b }`) by union when the
    /// prefix, the suffix and every element are pure atoms. The caller re-parses the result.
    pub union_lists: bool,
    /// Optional explicit EOL (`\r\n` or `\n`) for conflict markers and synthesized line breaks.
    /// Empty means auto-detect from `ours` / `base` / `theirs`.
    pub eol: Str,
}

/// A merged file's bytes and how many hunks conflicted.
#[derive(Clone, Debug)]
pub struct Merge3Out {
    pub bytes: Bytes,
    pub conflicts: u64,
}

/// One side's changed run: base lines `[b0, b1)` became that side's `[s0, s1)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Change {
    pub(crate) b0: u64,
    pub(crate) b1: u64,
    pub(crate) s0: u64,
    pub(crate) s1: u64,
}

/// One side's changed runs, a `Delete` and the `Insert` that touches it coalesced into one
/// replacement: left apart, the other side's edit at the seam reads as independent and lands
/// between the halves.
pub(crate) fn changes_of(edits: &Vec<Edit>) -> Vec<Change> {
    let mut out: Vec<Change> = Vec::with_capacity(edits.len());
    for &e in edits.iter() {
        if matches!(e.op, EditOp::Equal) {
            continue;
        }
        let c = Change {
            b0: e.a_start,
            b1: e.a_start + e.a_len,
            s0: e.b_start,
            s1: e.b_start + e.b_len,
        };
        let n = out.len() as u64;
        if n > 0 && out[(n - 1) as usize].b1 == c.b0 && out[(n - 1) as usize].s1 == c.s0 {
            out[(n - 1) as usize] = Change {
                b0: out[(n - 1) as usize].b0,
                b1: c.b1,
                s0: out[(n - 1) as usize].s0,
                s1: c.s1,
            };
            continue;
        }
        out.push(c);
    }
    out
}

/// The line ending a synthesized line takes: CRLF when the bytes hold one, else LF.
pub(crate) fn eol_of(d: &[u8]) -> Str {
    let mut at: u64 = 0;
    while at < d.len() as u64 {
        let cr = rt::bytes::find_byte(d, at, d.len() as u64, b'\r');
        if cr >= d.len() as u64 {
            break;
        }
        if cr + 1 < d.len() as u64 && d[(cr + 1) as usize] == b'\n' {
            return Str::lit("\r\n");
        }
        at = cr + 1;
    }
    Str::lit("\n")
}

pub(crate) fn resolve_eol(opts: &Merge3Options, d: &[u8]) -> Str {
    if !opts.eol.is_empty() {
        opts.eol.clone()
    } else {
        eol_of(d)
    }
}

/// Ends `out` with `eol` unless it is empty or already ends a line, so a marker never glues
/// onto a code line whose file had no final newline.
pub(crate) fn ensure_eol(out: &mut Bytes, eol: &str) {
    if !out.is_empty() && out[out.len() - 1] != b'\n' {
        rt::push_bytes(out, eol.as_bytes());
    }
}

pub(crate) fn push_range(out: &mut Bytes, d: &[u8], l: &Lines, from: u64, to: u64) {
    if from >= to || to > l.len() {
        return;
    }
    rt::push_bytes(
        out,
        &d[l.starts[from as usize] as usize..l.starts[to as usize] as usize],
    );
}

pub(crate) fn push_marker(out: &mut Bytes, ch: u8, width: u64, label: &str, eol: &str) {
    ensure_eol(out, eol);
    let mut k: u64 = 0;
    while k < width {
        rt::push_byte(out, ch);
        k += 1;
    }
    if label != "" {
        rt::push_byte(out, b' ');
        rt::push_bytes(out, label.as_bytes());
    }
    rt::push_bytes(out, eol.as_bytes());
}

pub(crate) fn push_section(out: &mut Bytes, d: &[u8], eol: &str) {
    if d.is_empty() {
        return;
    }
    rt::push_bytes(out, d);
    if d[d.len() - 1] != b'\n' {
        rt::push_bytes(out, eol.as_bytes());
    }
}

/// Git's `conflict-marker-size`: `0` means its default, and anything past 64 clamps.
pub(crate) fn marker_width(n: u64) -> u64 {
    if n == 0 {
        7
    } else if n > 64 {
        64
    } else {
        n
    }
}

/// Whether `d` is exactly one line (its only `\n`, if any, is its last byte).
pub(crate) fn one_line(d: &[u8]) -> bool {
    let mut i: u64 = 0;
    while i < d.len() as u64 {
        if d[i as usize] == b'\n' {
            return i + 1 == d.len() as u64;
        }
        i += 1;
    }
    true
}

/// The order-preserving set union of one list line's elements over `(ours, base, theirs)`: start
/// from ours' written order, drop what theirs deleted, append what theirs added. Elements are byte
/// ranges of the line they came from, so nothing but the answer allocates.
pub(crate) fn union_list_line(base: &str, ours: &str, theirs: &str) -> Option<Str> {
    let ob: (u64, u64) = match union_bounds(base) {
        Some(v) => v,
        None => return None,
    };
    let oa: (u64, u64) = match union_bounds(ours) {
        Some(v) => v,
        None => return None,
    };
    let ot: (u64, u64) = match union_bounds(theirs) {
        Some(v) => v,
        None => return None,
    };
    // The prefix and the suffix are the same text on all three lines, or this is no list.
    if !rt::bytes::eq(
        (&base[..ob.0 as usize]).as_bytes(),
        (&ours[..oa.0 as usize]).as_bytes(),
    ) || !rt::bytes::eq(
        (&theirs[..ot.0 as usize]).as_bytes(),
        (&ours[..oa.0 as usize]).as_bytes(),
    ) {
        return None;
    }
    if !rt::bytes::eq(
        (&base[ob.1 as usize..base.len()]).as_bytes(),
        (&ours[oa.1 as usize..ours.len()]).as_bytes(),
    ) || !rt::bytes::eq(
        (&theirs[ot.1 as usize..theirs.len()]).as_bytes(),
        (&ours[oa.1 as usize..ours.len()]).as_bytes(),
    ) {
        return None;
    }
    let eo = match atom_ranges(base, 2, ob.0, ob.1) {
        Some(v) => v,
        None => return None,
    };
    let ea = match atom_ranges(ours, 0, oa.0, oa.1) {
        Some(v) => v,
        None => return None,
    };
    let et = match atom_ranges(theirs, 1, ot.0, ot.1) {
        Some(v) => v,
        None => return None,
    };
    let sorted_inputs: bool = atoms_sorted(ours, &ea) && atoms_sorted(base, &eo);
    let mut out: Vec<AtomRef> = Vec::with_capacity(ea.len() + et.len());
    if eo.len() + ea.len() + et.len() <= 16 {
        for &x in ea.iter() {
            if atoms_hold_mixed(&eo, base, x, ours) && !atoms_hold_mixed(&et, theirs, x, ours) {
                continue;
            }
            if !atom_refs_hold(ours, ours, &out, x) {
                out.push(x);
            }
        }
        for &y in et.iter() {
            if !atoms_hold_mixed(&eo, base, y, theirs) && !atom_refs_hold(ours, theirs, &out, y) {
                out.push(y);
            }
        }
    } else {
        let mut base_set: Set<Str> = rt::Set::new();
        for &r in eo.iter() {
            let _ = base_set.insert(Str::from(&base[r.lo as usize..r.hi as usize]));
        }
        let mut theirs_set: Set<Str> = rt::Set::new();
        for &r in et.iter() {
            let _ = theirs_set.insert(Str::from(&theirs[r.lo as usize..r.hi as usize]));
        }
        let mut out_set: Set<Str> = rt::Set::new();
        for &x in ea.iter() {
            let s = &ours[x.lo as usize..x.hi as usize];
            if base_set.contains_str(s) && !theirs_set.contains_str(s) {
                continue;
            }
            if !out_set.contains_str(s) {
                let _ = out_set.insert(rt::owned(&s));
                out.push(x);
            }
        }
        for &y in et.iter() {
            let s = &theirs[y.lo as usize..y.hi as usize];
            if !base_set.contains_str(s) && !out_set.contains_str(s) {
                let _ = out_set.insert(rt::owned(&s));
                out.push(y);
            }
        }
    }
    if out.is_empty() {
        return None;
    }
    if sorted_inputs && out.len() > 1 {
        if out.len() <= 16 {
            let mut i: u64 = 1;
            while i < out.len() as u64 {
                let mut j: u64 = i;
                while j > 0 && atom_ref_lt(ours, theirs, out[j as usize], out[(j - 1) as usize]) {
                    let tmp = out[j as usize];
                    out[j as usize] = out[(j - 1) as usize];
                    out[(j - 1) as usize] = tmp;
                    j -= 1;
                }
                i += 1;
            }
        } else {
            rt::sure(rt::vec_::sort_by(
                &mut out,
                |&a, &b| -> Result<_, std::convert::Infallible> {
                    let la = atom_line(ours, theirs, a);
                    let lb = atom_line(ours, theirs, b);
                    Ok(rt::text::cmp(
                        &la[a.lo as usize..a.hi as usize],
                        &lb[b.lo as usize..b.hi as usize],
                    ))
                },
            ));
        }
    }
    let mut line: Str = Str::from(&ours[..oa.0 as usize]);
    let mut k: u64 = 0;
    while k < out.len() as u64 {
        if k > 0 {
            line.push_str(", ");
        }
        let r = out[k as usize];
        let src_line = atom_line(ours, theirs, r);
        line.push_str(&src_line[r.lo as usize..r.hi as usize]);
        k += 1;
    }
    line.push_str(&ours[oa.1 as usize..ours.len()]);
    Some(line)
}

/// One list element as a byte range of the line it was read from: `src` 0 is ours, 1 is theirs,
/// 2 is base. Only ours' and theirs' elements reach `atom_line`; base's are read through
/// their own line (`atoms_sorted`, `atoms_hold_mixed`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct AtomRef {
    pub(crate) src: u8,
    pub(crate) lo: u64,
    pub(crate) hi: u64,
}

pub(crate) fn atom_line<'a>(ours: &'a str, theirs: &'a str, a: AtomRef) -> &'a str {
    if a.src == 0 { ours } else { theirs }
}

pub(crate) fn atom_ref_eq(ours: &str, theirs: &str, a: AtomRef, b: AtomRef) -> bool {
    let la = atom_line(ours, theirs, a);
    let lb = atom_line(ours, theirs, b);
    rt::bytes::eq(
        (&la[a.lo as usize..a.hi as usize]).as_bytes(),
        (&lb[b.lo as usize..b.hi as usize]).as_bytes(),
    )
}

/// Lexicographic byte order of two elements.
pub(crate) fn atom_ref_lt(ours: &str, theirs: &str, a: AtomRef, b: AtomRef) -> bool {
    atom_lt(atom_line(ours, theirs, a), a, atom_line(ours, theirs, b), b)
}

/// Lexicographic byte order of element `a` of line `la` against element `b` of line `lb`.
pub(crate) fn atom_lt(la: &str, a: AtomRef, lb: &str, b: AtomRef) -> bool {
    let n = a.hi - a.lo;
    let m = b.hi - b.lo;
    let lim = if n < m { n } else { m };
    let mut i: u64 = 0;
    while i < lim {
        let ba = la.as_bytes()[(a.lo + i) as usize];
        let bb = lb.as_bytes()[(b.lo + i) as usize];
        if ba < bb {
            return true;
        }
        if ba > bb {
            return false;
        }
        i += 1;
    }
    n < m
}

pub(crate) fn atom_refs_hold(ours: &str, theirs: &str, rs: &Vec<AtomRef>, x: AtomRef) -> bool {
    for &r in rs.iter() {
        if atom_ref_eq(ours, theirs, r, x) {
            return true;
        }
    }
    false
}

/// Whether `rs` (elements of `rs_line`) holds `x`, comparing element bytes only.
pub(crate) fn atoms_hold_mixed(rs: &Vec<AtomRef>, rs_line: &str, x: AtomRef, x_line: &str) -> bool {
    for &r in rs.iter() {
        if rt::bytes::eq(
            (&rs_line[r.lo as usize..r.hi as usize]).as_bytes(),
            (&x_line[x.lo as usize..x.hi as usize]).as_bytes(),
        ) {
            return true;
        }
    }
    false
}

/// A list element's first byte after leading spaces.
pub(crate) fn atom_lo(line: &str, lo: u64, hi: u64) -> u64 {
    let mut i: u64 = lo;
    while i < hi && (line.as_bytes()[i as usize] == b' ' || line.as_bytes()[i as usize] == b'\t') {
        i += 1;
    }
    i
}

/// A list element's last byte before trailing spaces.
pub(crate) fn atom_hi(line: &str, lo: u64, hi: u64) -> u64 {
    let mut i: u64 = hi;
    while i > lo
        && (line.as_bytes()[(i - 1) as usize] == b' ' || line.as_bytes()[(i - 1) as usize] == b'\t')
    {
        i -= 1;
    }
    i
}

/// A pure list atom: an identifier or a dotted path, and nothing else. A quoted string, a call,
/// a nested delimiter, an operator or a number makes the line ordinary code, which keeps the
/// ordinary conflict: a positional argument is not a set member.
pub(crate) fn atom_bytes_ok(line: &str, lo: u64, hi: u64) -> bool {
    if lo >= hi {
        return false;
    }
    let first = line.as_bytes()[lo as usize];
    let lead = (first >= b'A' && first <= b'Z')
        || (first >= b'a' && first <= b'z')
        || first == b'_'
        || first == b'.';
    if !lead {
        return false;
    }
    for i in lo..hi {
        let b = line.as_bytes()[i as usize];
        let ok = (b >= b'A' && b <= b'Z')
            || (b >= b'a' && b <= b'z')
            || (b >= b'0' && b <= b'9')
            || b == b'_'
            || b == b'.';
        if !ok {
            return false;
        }
    }
    true
}

/// The byte ranges one `,`-separated list body holds, or `None` when an element is no atom.
pub(crate) fn atom_ranges(line: &str, src: u8, lo: u64, hi: u64) -> Option<Vec<AtomRef>> {
    let mut out: Vec<AtomRef> = Vec::new();
    let mut start: u64 = lo;
    let mut i: u64 = lo;
    while i <= hi {
        if i == hi || line.as_bytes()[i as usize] == b',' {
            let a = atom_lo(line, start, i);
            let b = atom_hi(line, a, i);
            if !atom_bytes_ok(line, a, b) {
                return None;
            }
            out.push(AtomRef { src, lo: a, hi: b });
            start = i + 1;
        }
        i += 1;
    }
    Some(out)
}

/// Whether `rs`, every one an element of `line`, are in ascending byte order.
pub(crate) fn atoms_sorted(line: &str, rs: &Vec<AtomRef>) -> bool {
    let mut i: u64 = 0;
    while i + 1 < rs.len() as u64 {
        if atom_lt(line, rs[(i + 1) as usize], line, rs[i as usize]) {
            return false;
        }
        i += 1;
    }
    true
}

/// Where a set-like declaration clause's elements start and end. Only two shapes qualify: an
/// `@derive(...)` attribute line and a `needs { ... }` / `fails { ... }` clause line, each the
/// whole trimmed line with one matching close right before its newline. Any other line is
/// ordinary code, so a list-looking expression in a body keeps the ordinary conflict.
pub(crate) fn union_bounds(line: &str) -> Option<(u64, u64)> {
    let lb = line.as_bytes();
    let end: u64 = rt::bytes::find_byte(lb, 0, lb.len() as u64, 10);
    let mut i: u64 = 0;
    while i < end && (line.as_bytes()[i as usize] == b' ' || line.as_bytes()[i as usize] == b'\t') {
        i += 1;
    }
    let open: u64 = if clause_starts(line, i, end, "@derive(") {
        i + 8
    } else if clause_starts(line, i, end, "needs {") {
        i + 7
    } else if clause_starts(line, i, end, "fails {") {
        i + 7
    } else {
        return None;
    };
    let opener: u8 = line.as_bytes()[(open - 1) as usize];
    let mut hi: u64 = end;
    while hi > open
        && (line.as_bytes()[(hi - 1) as usize] == b' '
            || line.as_bytes()[(hi - 1) as usize] == b'\t'
            || line.as_bytes()[(hi - 1) as usize] == b'\r')
    {
        hi -= 1;
    }
    if hi <= open {
        return None;
    }
    let want: u8 = if opener == b'(' { b')' } else { b'}' };
    if line.as_bytes()[(hi - 1) as usize] != want {
        return None;
    }
    let mut start: u64 = open;
    let body_hi: u64 = hi - 1;
    let mut stop: u64 = body_hi;
    while start < body_hi
        && (line.as_bytes()[start as usize] == b' ' || line.as_bytes()[start as usize] == b'\t')
    {
        start += 1;
    }
    while stop > start
        && (line.as_bytes()[(stop - 1) as usize] == b' '
            || line.as_bytes()[(stop - 1) as usize] == b'\t')
    {
        stop -= 1;
    }
    if start == stop {
        return None;
    }
    Some((start, stop))
}

/// Whether `line[at..end]` opens with `pat`.
pub(crate) fn clause_starts(line: &str, at: u64, end: u64, pat: &str) -> bool {
    if at + pat.len() as u64 > end {
        return false;
    }
    let mut k: u64 = 0;
    while k < pat.len() as u64 {
        if line.as_bytes()[(at + k) as usize] != pat.as_bytes()[k as usize] {
            return false;
        }
        k += 1;
    }
    true
}

/// Render one side over a base region with `n` of its own changes consumed: unchanged base
/// lines come from the side's own bytes, so nothing the writer shaped is reformatted.
pub(crate) fn render_cluster(
    out: &mut Bytes,
    side: &[u8],
    ls: &Lines,
    changes: &Vec<Change>,
    ci: u64,
    n: u64,
    region_b0: u64,
    region_b1: u64,
    side_at: &mut u64,
) -> u64 {
    let mut at = region_b0;
    let mut k: u64 = 0;
    while k < n {
        let c = changes[(ci + k) as usize];
        push_range(out, side, ls, *side_at, *side_at + (c.b0 - at));
        *side_at += c.b0 - at;
        push_range(out, side, ls, c.s0, c.s1);
        *side_at = c.s1;
        at = c.b1;
        k += 1;
    }
    push_range(out, side, ls, *side_at, *side_at + (region_b1 - at));
    *side_at + (region_b1 - at)
}

/// Reconstructs changed-line masks from `diff_prepared` and runs `slide` across the shared merge
/// window, letting changed runs move across pair-local trim and patience-anchor boundaries.
pub(crate) fn aligned_changes(base: &[u8], lb: &Lines, side: &[u8], ls: &Lines) -> Vec<Change> {
    let edits = diff_prepared(base, lb, side, ls);
    let mut left: Vec<u8> = vec![KEEP; lb.len() as usize];
    let mut right: Vec<u8> = vec![KEEP; ls.len() as usize];
    for &e in edits.iter() {
        match e.op {
            EditOp::Equal => {}
            EditOp::Delete => {
                for k in e.a_start..e.a_start + e.a_len {
                    left[k as usize] = DROP;
                }
            }
            EditOp::Insert => {
                for k in e.b_start..e.b_start + e.b_len {
                    right[k as usize] = DROP;
                }
            }
        }
    }
    slide(base, &lb.starts, &mut left, &right);
    slide(side, &ls.starts, &mut right, &left);
    let mut slid: Vec<Edit> = Vec::with_capacity(edits.len());
    append_script(&mut slid, &left, &right, 0, 0);
    changes_of(&slid)
}

/// Bytes of `tail` matching repeated cycles of `src` lines `[from, from + span)`.
pub(crate) fn slide_tail_bytes(
    src: &[u8],
    starts: &[u64],
    from: u64,
    span: u64,
    tail: &[u8],
) -> u64 {
    if span == 0 {
        return 0;
    }
    let mut at: u64 = 0;
    let mut step: u64 = 0;
    while at < tail.len() as u64 {
        let nl = rt::bytes::find_byte(tail, at, tail.len() as u64, b'\n');
        let next = if nl < tail.len() as u64 {
            nl + 1
        } else {
            tail.len() as u64
        };
        let idx = from + (step % span);
        if !bytes_eq_inline(
            &src[starts[idx as usize] as usize..starts[(idx + 1) as usize] as usize],
            &tail[at as usize..next as usize],
        ) {
            break;
        }
        at = next;
        step += 1;
    }
    at
}

/// Bytes of the shared suffix `tail` that a trailing pure insertion or deletion can slide across,
/// matching `slide` on the untrimmed file without indexing the rest of `tail`.
pub(crate) fn trailing_slide_bytes(
    changes: &Vec<Change>,
    base: &[u8],
    lb: &Lines,
    side: &[u8],
    ls: &Lines,
    tail: &[u8],
) -> u64 {
    if changes.is_empty() || tail.is_empty() {
        return 0;
    }
    let last = changes[changes.len() - 1];
    if last.b1 != lb.len() || last.s1 != ls.len() {
        return 0;
    }
    if last.b0 == last.b1 {
        return slide_tail_bytes(side, &ls.starts, last.s0, last.s1 - last.s0, tail);
    }
    if last.s0 == last.s1 {
        return slide_tail_bytes(base, &lb.starts, last.b0, last.b1 - last.b0, tail);
    }
    0
}

/// Whether a single-side edit window `[p, base.len - s)` -> `[p, side.len - s)` trimmed by maximal
/// common prefix `p` and complete-line suffix `s > 0` cannot slide past `base.len - s` under
/// `slide`: a pure insertion or deletion is already at its rightmost anchor by maximality of `p`,
/// and a one-line replacement stays pinned to its opposite changed line.
pub(crate) fn pinned_window(base: &[u8], side: &[u8], p: u64, s: u64) -> bool {
    let e = base.len() as u64 - s;
    let f = side.len() as u64 - s;
    if e == p || f == p {
        return true;
    }
    one_line(&base[p as usize..e as usize]) && one_line(&side[p as usize..f as usize])
}

/// Splice two strictly disjoint single-side edit windows around an unchanged middle slice of `base`.
pub(crate) fn disjoint_merge(
    base: &[u8],
    first: &[u8],
    p1: u64,
    s1: u64,
    second: &[u8],
    p2: u64,
    s2: u64,
) -> Merge3Out {
    let e1 = base.len() as u64 - s1;
    let mut out = Bytes::with_capacity(
        ((first.len() as u64 - s1) + (p2 - e1) + (second.len() as u64 - p2)) as usize,
    );
    rt::push_bytes(&mut out, &base[..p1 as usize]);
    rt::push_bytes(
        &mut out,
        &first[p1 as usize..(first.len() as u64 - s1) as usize],
    );
    rt::push_bytes(&mut out, &base[e1 as usize..p2 as usize]);
    rt::push_bytes(
        &mut out,
        &second[p2 as usize..(second.len() as u64 - s2) as usize],
    );
    rt::push_bytes(
        &mut out,
        &base[(base.len() as u64 - s2) as usize..base.len()],
    );
    Merge3Out {
        bytes: out,
        conflicts: 0,
    }
}

/// The whole of `ours` against `theirs` with `base` as the ancestor, as Git's 3-way text merge
/// would answer it. Every byte the two sides agree on is copied verbatim; a hunk only one side
/// changed is that side's own bytes; a hunk both changed is theirs when the two agree, else the
/// `%L`-wide conflict block (one count per hunk).
pub fn merge_lines_3way(
    base: &[u8],
    ours: &[u8],
    theirs: &[u8],
    opts: &Merge3Options,
) -> Merge3Out {
    let p_bo = common_prefix_bytes(base, ours);
    if p_bo == base.len() as u64 && p_bo == ours.len() as u64 {
        return Merge3Out {
            bytes: copy_bytes(theirs),
            conflicts: 0,
        };
    }
    let p_bt = common_prefix_bytes(base, theirs);
    if p_bt == base.len() as u64 && p_bt == theirs.len() as u64 {
        return Merge3Out {
            bytes: copy_bytes(ours),
            conflicts: 0,
        };
    }
    if ours.len() == theirs.len() && rt::bytes::eq(ours, theirs) {
        return Merge3Out {
            bytes: copy_bytes(ours),
            conflicts: 0,
        };
    }
    let pref_bo = snap_prefix_line(base, p_bo);
    let pref_bt = snap_prefix_line(base, p_bt);
    let suf_bo = common_suffix_lines(base, ours, pref_bo);
    let suf_bt = common_suffix_lines(base, theirs, pref_bt);
    if base.len() as u64 - suf_bo < pref_bt
        && base[(pref_bt - 1) as usize] == b'\n'
        && pinned_window(base, ours, pref_bo, suf_bo)
    {
        return disjoint_merge(base, ours, pref_bo, suf_bo, theirs, pref_bt, suf_bt);
    }
    if base.len() as u64 - suf_bt < pref_bo
        && base[(pref_bo - 1) as usize] == b'\n'
        && pinned_window(base, theirs, pref_bt, suf_bt)
    {
        return disjoint_merge(base, theirs, pref_bt, suf_bt, ours, pref_bo, suf_bo);
    }
    let pref = pref_bo.min(pref_bt);
    let mut suf = suf_bo.min(suf_bt);
    let mut mb = &base[pref as usize..(base.len() as u64 - suf) as usize];
    let mut mo = &ours[pref as usize..(ours.len() as u64 - suf) as usize];
    let mut mt = &theirs[pref as usize..(theirs.len() as u64 - suf) as usize];
    let eol_src = if !ours.is_empty() {
        ours
    } else {
        if !base.is_empty() { base } else { theirs }
    };
    let mut eol_set = false;
    let mut eol: Str = Str::new();
    let width = marker_width(opts.marker_size);
    let cap = (base.len() as u64).max((ours.len() as u64).max(theirs.len() as u64)) + 64;
    let mut out = Bytes::with_capacity(cap as usize);
    if pref > 0 {
        rt::push_bytes(&mut out, &base[..pref as usize]);
    }
    let mut lb = split_lines(mb);
    let mut la = split_lines(mo);
    let mut lt = split_lines(mt);
    let mut ca = aligned_changes(mb, &lb, mo, &la);
    let mut cb = aligned_changes(mb, &lb, mt, &lt);
    if suf > 0 {
        let tail = &base[(base.len() as u64 - suf) as usize..base.len()];
        let extra = trailing_slide_bytes(&ca, mb, &lb, mo, &la, tail)
            .max(trailing_slide_bytes(&cb, mb, &lb, mt, &lt, tail));
        if extra > 0 {
            suf -= extra;
            mb = &base[pref as usize..(base.len() as u64 - suf) as usize];
            mo = &ours[pref as usize..(ours.len() as u64 - suf) as usize];
            mt = &theirs[pref as usize..(theirs.len() as u64 - suf) as usize];
            lb = split_lines(mb);
            la = split_lines(mo);
            lt = split_lines(mt);
            ca = aligned_changes(mb, &lb, mo, &la);
            cb = aligned_changes(mb, &lb, mt, &lt);
        }
    }
    let mut ours_slice = Bytes::new();
    let mut theirs_slice = Bytes::new();
    let mut conflicts: u64 = 0;
    let mut cur: u64 = 0;
    let mut side_a: u64 = 0;
    let mut side_b: u64 = 0;
    let mut ia: u64 = 0;
    let mut ib: u64 = 0;
    while ia < ca.len() as u64 || ib < cb.len() as u64 {
        let a_start = if ia < ca.len() as u64 {
            ca[ia as usize].b0
        } else {
            u64::MAX
        };
        let a_end = if ia < ca.len() as u64 {
            ca[ia as usize].b1
        } else {
            u64::MAX
        };
        let b_start = if ib < cb.len() as u64 {
            cb[ib as usize].b0
        } else {
            u64::MAX
        };
        let b_end = if ib < cb.len() as u64 {
            cb[ib as usize].b1
        } else {
            u64::MAX
        };
        // One side's run is independent only when at least one unchanged base line separates it
        // from the other's start (strict `<`, matching Git's `xdiff`). Touching changes coalesce
        // into one conflict region below unless both sides wrote identical bytes.
        let has_a: bool = ia < ca.len() as u64;
        let has_b: bool = ib < cb.len() as u64;
        let a_only: bool = has_a && (!has_b || a_end < b_start);
        let b_only: bool = has_b && (!has_a || b_end < a_start);
        if a_only {
            let a = ca[ia as usize];
            // Theirs kept base `[cur, a.b1)` unchanged, so its cursor moves past all of it.
            push_range(&mut out, mb, &lb, cur, a.b0);
            side_b += a.b1 - cur;
            push_range(&mut out, mo, &la, a.s0, a.s1);
            side_a = a.s1;
            cur = a.b1;
            ia += 1;
            continue;
        }
        if b_only {
            let b = cb[ib as usize];
            push_range(&mut out, mb, &lb, cur, b.b0);
            side_a += b.b1 - cur;
            push_range(&mut out, mt, &lt, b.s0, b.s1);
            side_b = b.s1;
            cur = b.b1;
            ib += 1;
            continue;
        }
        // Both sides changed one region: coalesce every change that touches it.
        let region_b0 = if a_start < b_start { a_start } else { b_start };
        let mut region_b1 = if a_end > b_end { a_end } else { b_end };
        let mut na: u64 = 0;
        let mut nb: u64 = 0;
        loop {
            let mut grew = false;
            while ia + na < ca.len() as u64 && ca[(ia + na) as usize].b0 <= region_b1 {
                let c = ca[(ia + na) as usize];
                if c.b1 > region_b1 {
                    region_b1 = c.b1;
                }
                na += 1;
                grew = true;
            }
            while ib + nb < cb.len() as u64 && cb[(ib + nb) as usize].b0 <= region_b1 {
                let c = cb[(ib + nb) as usize];
                if c.b1 > region_b1 {
                    region_b1 = c.b1;
                }
                nb += 1;
                grew = true;
            }
            if !grew {
                break;
            }
        }
        push_range(&mut out, mb, &lb, cur, region_b0);
        side_a += region_b0 - cur;
        side_b += region_b0 - cur;
        cur = region_b1;
        ours_slice.clear();
        theirs_slice.clear();
        let next_a = render_cluster(
            &mut ours_slice,
            mo,
            &la,
            &ca,
            ia,
            na,
            region_b0,
            region_b1,
            &mut side_a,
        );
        let next_b = render_cluster(
            &mut theirs_slice,
            mt,
            &lt,
            &cb,
            ib,
            nb,
            region_b0,
            region_b1,
            &mut side_b,
        );
        side_a = next_a;
        side_b = next_b;
        ia += na;
        ib += nb;
        let base_lo = lb.starts[region_b0 as usize];
        let base_hi = lb.starts[region_b1 as usize];
        let base_slice = &mb[base_lo as usize..base_hi as usize];
        if rt::bytes::eq(&ours_slice, &theirs_slice) {
            rt::push_bytes(&mut out, &ours_slice);
        } else {
            let mut merged_line: Option<Str> = None;
            if opts.union_lists
                && one_line(&ours_slice)
                && one_line(&theirs_slice)
                && one_line(base_slice)
            {
                let bs: Str = bytes_to_str(base_slice).unwrap_or_default();
                let os: Str = bytes_to_str(&ours_slice).unwrap_or_default();
                let ts: Str = bytes_to_str(&theirs_slice).unwrap_or_default();
                if !os.is_empty() && !ts.is_empty() && !bs.is_empty() {
                    merged_line = union_list_line(&bs, &os, &ts);
                }
            }
            match &merged_line {
                Some(line) => rt::push_bytes(&mut out, line.as_bytes()),
                None => {
                    if !eol_set {
                        eol = resolve_eol(opts, eol_src);
                        eol_set = true;
                    }
                    conflicts += push_conflict(
                        &mut out,
                        base_slice,
                        &ours_slice,
                        &theirs_slice,
                        opts,
                        &eol,
                        width,
                    );
                }
            }
        }
    }
    push_range(&mut out, mb, &lb, cur, lb.len());
    if suf > 0 {
        rt::push_bytes(
            &mut out,
            &base[(base.len() as u64 - suf) as usize..base.len()],
        );
    }
    Merge3Out {
        bytes: out,
        conflicts,
    }
}

/// A conflict block around three whole slices, the shape a caller uses when it must give up on a
/// finer merge and keep every byte of both sides.
pub fn conflict_block(base: &[u8], ours: &[u8], theirs: &[u8], opts: &Merge3Options) -> Merge3Out {
    let eol: Str = resolve_eol(
        opts,
        if !ours.is_empty() {
            ours
        } else {
            if !base.is_empty() { base } else { theirs }
        },
    );
    let width = marker_width(opts.marker_size);
    let mut out = Bytes::with_capacity(base.len() + ours.len() + theirs.len() + 64);
    let count = push_conflict(&mut out, base, ours, theirs, opts, &eol, width);
    Merge3Out {
        bytes: out,
        conflicts: count,
    }
}

/// Write one hunk's conflict markers. `Zdiff3` moves the lines both sides agree on outside the
/// markers, so a reviewer sees only what actually differs.
pub(crate) fn push_conflict(
    out: &mut Bytes,
    base: &[u8],
    ours: &[u8],
    theirs: &[u8],
    opts: &Merge3Options,
    eol: &str,
    width: u64,
) -> u64 {
    if !matches!(opts.style, ConflictStyle::Zdiff3) {
        push_marker(out, b'<', width, &opts.ours_label, eol);
        push_section(out, ours, eol);
        if matches!(opts.style, ConflictStyle::Diff3) {
            push_marker(out, b'|', width, &opts.base_label, eol);
            push_section(out, base, eol);
        }
        push_marker(out, b'=', width, "", eol);
        push_section(out, theirs, eol);
        push_marker(out, b'>', width, &opts.theirs_label, eol);
        return 1;
    }
    let raw_p = common_prefix_bytes(ours, theirs);
    let p_end = if raw_p == ours.len() as u64 && raw_p == theirs.len() as u64 {
        raw_p
    } else {
        snap_prefix_line(ours, raw_p)
    };
    let s_len = common_suffix_lines(ours, theirs, p_end);
    let shared_pref = &ours[..p_end as usize];
    let shared_suf = &ours[(ours.len() as u64 - s_len) as usize..ours.len()];
    let raw_bp = common_prefix_bytes(base, shared_pref);
    let bp_end = if raw_bp == base.len() as u64 && raw_bp == shared_pref.len() as u64 {
        raw_bp
    } else {
        snap_prefix_line(base, raw_bp)
    };
    let bs_len = common_suffix_lines(&base[bp_end as usize..base.len()], shared_suf, 0);
    rt::push_bytes(out, shared_pref);
    push_marker(out, b'<', width, &opts.ours_label, eol);
    push_section(
        out,
        &ours[p_end as usize..(ours.len() as u64 - s_len) as usize],
        eol,
    );
    push_marker(out, b'|', width, &opts.base_label, eol);
    push_section(
        out,
        &base[bp_end as usize..(base.len() as u64 - bs_len) as usize],
        eol,
    );
    push_marker(out, b'=', width, "", eol);
    push_section(
        out,
        &theirs[p_end as usize..(theirs.len() as u64 - s_len) as usize],
        eol,
    );
    push_marker(out, b'>', width, &opts.theirs_label, eol);
    rt::push_bytes(out, shared_suf);
    1
}
