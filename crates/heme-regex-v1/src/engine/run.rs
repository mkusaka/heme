//! A positive run needs one counter. Expanding every start into an NFA thread or every
//! subset into a DFA row loses that fact, especially on long runs and near misses.
use crate::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RunAtom {
    Bytes {
        set: ByteSet,
    },
    /// The ASCII set extends runs, the starts set skips nonmembers, and the usual
    /// Unicode page map classifies high bytes after a valid scalar decodes.
    Scalars {
        ascii: ByteSet,
        wide: usize,
        starts: ByteSet,
    },
    Literal {
        unit: String,
    },
}

/// A counted transition. Bounds are scalar counts for Scalars, byte lengths otherwise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CountedRun {
    pub(crate) atom: RunAtom,
    pub(crate) min: usize,
    pub(crate) max: usize,
    pub(crate) lazy: bool,
    /// Sole matching byte (`0..=255`) when `atom` is a single-byte `Bytes` set, else `256`.
    pub(crate) single: u16,
    pub(crate) groups: RunGroups,
}

/// Extract the sole byte of a `Single` `ByteSet`, or `256` otherwise.
pub(crate) fn run_single_of(set: ByteSet) -> u16 {
    if !matches!(set.mode(), ByteSetMode::Single) {
        return 256;
    }
    let bm = set.bitmap();
    for w in 0..4 {
        if bm[w] != 0 {
            return (w * 64 + bm[w].trailing_zeros() as usize) as u16;
        }
    }
    256
}

/// A byte sequence over one interned set is a run too. A greedy optional byte goes
/// to the first position that can take it. At any save point the consumed length is
/// `required + min(room, total_extra)`, even in the last copy of a fixed repetition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) struct RunPrefix {
    pub(crate) required: usize,
    pub(crate) room: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RunSave {
    pub(crate) slot: usize,
    pub(crate) prefix: RunPrefix,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RunGroups {
    Unit { outer: usize },
    Sequence { saves: Vec<RunSave> },
}

pub(crate) fn add_copies(base: RunPrefix, body: RunPrefix, copies: usize) -> RunPrefix {
    RunPrefix {
        required: base.required + body.required * copies,
        room: pat_saturating_add(base.room, pat_saturating_mul(body.room, copies)),
    }
}

/// Only a single symbol can vary in count. `(aa)?`, for instance, cannot yield one `a`.
/// A fixed count can copy a whole sequence: shift its saves to just before the final copy.
pub(crate) fn run_sequence(
    parts: &[Part],
    id: usize,
    at: &mut RunPrefix,
    saves: &mut Vec<RunSave>,
) -> bool {
    match &parts[id] {
        Part::Sym { .. } => {
            at.required += 1;
        }
        Part::Capture { idx, body, .. } => {
            saves.push(RunSave {
                slot: 2 * *idx,
                prefix: *at,
            });
            if !run_sequence(parts, *body, at, saves) {
                return false;
            }
            saves.push(RunSave {
                slot: 2 * *idx + 1,
                prefix: *at,
            });
        }
        Part::Series { kids } => {
            for i in 0..kids.len() {
                if !run_sequence(parts, kids[i], at, saves) {
                    return false;
                }
            }
        }
        Part::Repeat {
            body,
            min,
            max,
            possessive: false,
            lazy: false,
        } => {
            if matches!(parts[*body], Part::Sym { .. }) {
                at.required += *min;
                at.room = pat_saturating_add(at.room, *max - *min);
            } else {
                if *min == 0 || *min != *max {
                    return false;
                }
                let start = saves.len();
                let mut unit = RunPrefix::default();
                if !run_sequence(parts, *body, &mut unit, saves) {
                    return false;
                }
                let prefix = add_copies(*at, unit, *min - 1);
                for i in start..saves.len() {
                    saves[i].prefix = add_copies(prefix, saves[i].prefix, 1);
                }
                *at = add_copies(prefix, unit, 1);
            }
        }
        _ => {
            return false;
        }
    }
    true
}

pub(crate) fn sequence_plan(p: &Parsed, masks: &[usize]) -> Option<CountedRun> {
    if p.sets.len() != 1 {
        return None;
    }
    let Some(RunAtom::Bytes { set: ascii }) = run_symbol(p, masks, 0) else {
        return None;
    };
    let mut at = RunPrefix::default();
    let mut saves: Vec<RunSave> = Vec::new();
    if !run_sequence(&p.parts, p.root, &mut at, &mut saves) {
        return None;
    }
    let max = pat_saturating_add(at.required, at.room);
    // Variable-length single-set sequences (`at.room > 0`, including unbounded `max == std.u64.MAX`
    // such as `a*a{8}`) use the 8-byte `at.required` cutoff once `max >= 16`, so runs like
    // `a?^25 a^25` and captured `(a?){25}a{25}` use one counter instead of a DFA. Unlike `run_plan`
    // (which accepts single-symbol `+` and bounded repeats like `a{2,16}` with `min < 8`, while
    // rejecting unbounded `a{2,}` below 16), `sequence_plan` keeps `at.required < 8` on the
    // ordinary DFA/PikeVM even when `max == std.u64.MAX` (e.g. `a*a{7}`). Fixed exact sequences
    // (`at.room == 0`) keep the 64-byte cutoff so short literals stay on `LeadSkip.Exact`.
    let min_req: usize = if at.room > 0 && max >= 16 { 8 } else { 64 };
    if at.required < min_req {
        return None;
    }
    let single = run_single_of(ascii);
    Some(CountedRun {
        atom: RunAtom::Bytes { set: ascii },
        min: at.required,
        max,
        lazy: false,
        single,
        groups: RunGroups::Sequence { saves },
    })
}

pub(crate) fn run_symbol(p: &Parsed, masks: &[usize], set: usize) -> Option<RunAtom> {
    if p.raw_bytes {
        let (bm, wide) = pike_byte_mask(&p.sets[set]);
        if wide {
            return None;
        }
        return Some(RunAtom::Bytes {
            set: ByteSet::from_bitmap(&[bm.w0, bm.w1, bm.w2, bm.w3]),
        });
    }
    let mask = set_to_mask(&p.sets[set]);
    let ascii = ByteSet::from_bitmap(&[mask.lo, mask.hi, 0, 0]);
    if !mask.wide {
        return Some(RunAtom::Bytes { set: ascii });
    }
    // A high byte may begin a valid scalar. The page map settles it after the skip.
    let starts = ByteSet::from_bitmap(&[mask.lo, mask.hi, usize::MAX, usize::MAX]);
    Some(RunAtom::Scalars {
        ascii,
        wide: masks[set],
        starts,
    })
}

pub(crate) fn run_atom(p: &Parsed, masks: &[usize], body: usize) -> Option<RunAtom> {
    if let Part::Sym { set } = &p.parts[body] {
        return run_symbol(p, masks, *set);
    }
    // Bound the per-candidate work of std.bytes.find even for a highly periodic unit.
    // A capture strictly inside the unit needs general Save instructions.
    if pat_has_capture(&p.parts, body) {
        return None;
    }
    let unit = pat_literal_arm(&p.parts, &p.sets, body)?;
    if unit.is_empty() || unit.len() > PREFILTER_MAX_REQS {
        return None;
    }
    Some(RunAtom::Literal { unit })
}

/// Read the tree, never the source spelling. Only parentheses may enclose the run or its
/// unit, so the open-paren numbering alone tells which captures span the final iteration.
pub(crate) fn run_plan(p: &Parsed, masks: &[usize]) -> Option<CountedRun> {
    let mut id = p.root;
    let mut outer: usize = 0;
    while let Part::Capture { body, .. } = &p.parts[id] {
        outer += 1;
        id = *body;
    }
    if matches!(p.parts[id], Part::Series { .. }) {
        return sequence_plan(p, masks);
    }
    let Part::Repeat {
        body,
        min,
        max,
        possessive: false,
        lazy,
    } = &p.parts[id]
    else {
        return None;
    };
    if *min == 0 {
        return None;
    }
    // Small runs already fit the ordinary DFA. A single-class `+` still profits from
    // skipping entire ASCII stretches and decoding a matching scalar just once.
    let inner = pat_bare_root(&p.parts, *body);
    if *min == *max && !matches!(p.parts[inner], Part::Sym { .. }) {
        // A nested fixed repeat can have saves inside the unit: (a{1000}){1000}.
        if let Some(seq) = sequence_plan(p, masks) {
            return Some(seq);
        }
    }
    if *min < 16 && (*max < 16 || *max == usize::MAX) {
        if *min != 1 || *max != usize::MAX || *lazy {
            return None;
        }
        if !matches!(p.parts[inner], Part::Sym { .. }) {
            return None;
        }
    }
    let atom = run_atom(p, masks, inner)?;
    let width: usize = match &atom {
        RunAtom::Bytes { .. } | RunAtom::Scalars { .. } => 1,
        RunAtom::Literal { unit } => unit.len(),
    };
    let single: u16 = if let RunAtom::Bytes { set } = &atom {
        run_single_of(*set)
    } else {
        256
    };
    Some(CountedRun {
        atom,
        min: *min * width,
        max: pat_saturating_mul(*max, width),
        lazy: *lazy,
        single,
        groups: RunGroups::Unit { outer },
    })
}

pub(crate) fn counted_program(p: &Parsed, masks: &[usize]) -> Option<PikeProg> {
    let run = run_plan(p, masks)?;
    let mut prog = empty_pike_prog();
    prog.min_bytes = run.min;
    prog.byte_mode = p.raw_bytes || p.byte_mode;
    prog.captures = p.captures;
    prog.names = pike_clone_names(&p.capture_names);
    prog.has_names = pike_has_names(&prog.names);
    prog.run = Some(run);
    Some(prog)
}

/// For small bounds a block search beats repeated probes on sparse input.
pub(crate) const RUN_BLOCK: usize = 64;

/// First offset in `d[from..end]` not equal to `c`, or `end` when every byte equals `c`.
#[inline]
pub(crate) fn run_find_not_byte(c: u8, d: &[u8], from: usize, end: usize) -> usize {
    assert!(from <= end && end <= d.len());
    let rem = end.wrapping_sub(from);
    if rem >= 32 {
        let mut pos = from;
        let lim = end.wrapping_sub(32);
        while pos < lim {
            let m = (!U8x32::load(d, pos).eq(c)).bitmask();
            if m != 0 {
                return pos.wrapping_add(m.trailing_zeros() as usize);
            }
            pos = pos.wrapping_add(32);
        }
        let tail = (!U8x32::load(d, lim).eq(c)).bitmask();
        if tail != 0 {
            return lim.wrapping_add(tail.trailing_zeros() as usize);
        }
        return end;
    }
    if rem >= 16 {
        let m0 = (!U8x16::load(d, from).eq(c)).bitmask();
        if m0 != 0 {
            return from.wrapping_add(m0.trailing_zeros() as usize);
        }
        let lim = end.wrapping_sub(16);
        if lim > from {
            let m1 = (!U8x16::load(d, lim).eq(c)).bitmask();
            if m1 != 0 {
                return lim.wrapping_add(m1.trailing_zeros() as usize);
            }
        }
        return end;
    }
    let mut pos = from;
    while pos < end {
        if d[pos] != c {
            return pos;
        }
        pos = pos.wrapping_add(1);
    }
    end
}

/// Earliest start `>= from` in `d` where both `d[at]` and `d[at + need - 1]` equal `c`,
/// using a 128-byte SIMD first-byte gate with a second-byte check at `need - 1`. Returns the
/// tail position once fewer than 32 candidate starts remain.
pub(crate) fn run_skip_pair(c: u8, d: &[u8], from: usize, need: usize) -> usize {
    assert!(need >= 1 && from <= d.len() && need <= d.len().wrapping_sub(from));
    let starts = d.len().wrapping_sub(need).wrapping_add(1);
    let probe = need.wrapping_sub(1);
    let s1 = &d[..starts];
    let s2 = &d[probe..probe.wrapping_add(starts)];
    if s1.len() != starts || s2.len() != starts {
        return from;
    }
    let vc = U8x32::splat(c);
    let mut at = from;
    if starts >= 128 {
        let lim128 = starts.wrapping_sub(128);
        while at <= lim128 {
            let c0 = U8x32::load(s1, at).eq(vc);
            let c1 = U8x32::load(s1, at.wrapping_add(32)).eq(vc);
            let c2 = U8x32::load(s1, at.wrapping_add(64)).eq(vc);
            let c3 = U8x32::load(s1, at.wrapping_add(96)).eq(vc);
            if ((c0 | c1) | (c2 | c3)).any() {
                let ha = (c0 & U8x32::load(s2, at).eq(vc)).bitmask() as usize
                    | (((c1 & U8x32::load(s2, at.wrapping_add(32)).eq(vc)).bitmask() as usize)
                        << 32);
                if ha != 0 {
                    return at.wrapping_add(ha.trailing_zeros() as usize);
                }
                let hb = (c2 & U8x32::load(s2, at.wrapping_add(64)).eq(vc)).bitmask() as usize
                    | (((c3 & U8x32::load(s2, at.wrapping_add(96)).eq(vc)).bitmask() as usize)
                        << 32);
                if hb != 0 {
                    return at
                        .wrapping_add(64)
                        .wrapping_add(hb.trailing_zeros() as usize);
                }
            }
            at = at.wrapping_add(128);
        }
    }
    if starts >= 32 {
        let lim32 = starts.wrapping_sub(32);
        while at <= lim32 {
            let m = (U8x32::load(s1, at).eq(vc) & U8x32::load(s2, at).eq(vc)).bitmask();
            if m != 0 {
                return at.wrapping_add(m.trailing_zeros() as usize);
            }
            at = at.wrapping_add(32);
        }
    }
    at
}

/// Single-byte specialization of `run_bytes`, avoiding `ByteSet` copying and mode dispatch.
pub(crate) fn run_single_byte(
    c: u8,
    d: &[u8],
    from: usize,
    need: usize,
    limit: usize,
) -> Option<Span> {
    assert!(need >= 1 && from <= d.len());
    let len = d.len();
    let mut at = from;
    let probe_off = need.wrapping_sub(1);
    while need <= len.wrapping_sub(at) {
        if d[at.wrapping_add(probe_off)] != c {
            at = at.wrapping_add(need);
            let left = len.wrapping_sub(at);
            if need > left {
                return None;
            }
            if need < RUN_BLOCK {
                if need == 1 {
                    at = find_byte(d, at, len, c);
                } else if left >= need.wrapping_add(31) {
                    at = run_skip_pair(c, d, at, need);
                }
            }
            continue;
        }
        let rem = len.wrapping_sub(at);
        let end = at.wrapping_add(if limit < rem { limit } else { rem });
        let stop = run_find_not_byte(c, d, at, end);
        if stop.wrapping_sub(at) >= need {
            return Some(Span { lo: at, hi: stop });
        }
        at = stop.wrapping_add(1);
    }
    None
}

/// Test the last required byte first. A blocker rules out all `need` starts at once.
/// Otherwise extend to the first nonmember with SIMD. Failed runs are disjoint.
pub(crate) fn run_bytes(
    set: ByteSet,
    d: &[u8],
    from: usize,
    need: usize,
    limit: usize,
) -> Option<Span> {
    let mut at = from;
    while need <= d.len() - at {
        if !set.contains(d[at + need - 1]) {
            at += need;
            if need < RUN_BLOCK && at < d.len() {
                at = set.find_first(d, at).unwrap_or(d.len());
            }
            continue;
        }
        let end = at + limit.min(d.len() - at);
        let stop = set.find_first_not(&d[..end], at).unwrap_or(end);
        if stop - at >= need {
            return Some(Span { lo: at, hi: stop });
        }
        at = stop + 1;
    }
    None
}

/// With wide members only an ASCII nonmember at the probe is a certain blocker. A high
/// byte could be part of a scalar, so walk those in order and let invalid bytes end a run.
pub(crate) fn run_scalars(
    ascii: ByteSet,
    mask: usize,
    starts: ByteSet,
    alpha: &Alphabet,
    d: &[u8],
    from: usize,
    need: usize,
    limit: usize,
) -> Option<Span> {
    let mut at = if alpha.raw_ill {
        align_utf8_ceil(d, from)
    } else {
        from
    };
    let no_ascii = matches!(ascii.mode(), ByteSetMode::Empty);
    while need <= d.len() - at {
        if no_ascii {
            at = find_non_ascii(d, at, d.len());
            if need > d.len() - at {
                break;
            }
        }
        let probe = d[at + need - 1];
        if probe < 128 && !ascii.contains(probe) {
            at += need;
            if need < RUN_BLOCK {
                at = starts.find_first(d, at).unwrap_or(d.len());
            }
            continue;
        }
        let lo = at;
        let mut n: usize = 0;
        while at < d.len() && n < limit {
            if d[at] < 128 {
                let end = at + (limit - n).min(d.len() - at);
                let stop = ascii.find_first_not(&d[..end], at).unwrap_or(end);
                n += stop - at;
                at = stop;
                if at == end || d[at] < 128 {
                    break;
                }
            }
            let step = pike_step(alpha, d, at);
            if step.width == 0 || ((mask >> step.cls) & 1) == 0 {
                break;
            }
            n += 1;
            at += step.width;
        }
        if n >= need {
            return Some(Span { lo, hi: at });
        }
        if at == d.len() {
            break;
        }
        at = if alpha.raw_ill {
            align_utf8_ceil(d, at + 1)
        } else {
            at + 1
        };
    }
    None
}

/// `d[start..pos]` repeats the first unit. Extend by comparing two slices one period apart.
pub(crate) fn run_period_end(d: &[u8], start: usize, width: usize, end: usize) -> usize {
    let mut pos = start + width;
    while end - pos >= 32 {
        let a = U8x32::load(d, pos - width);
        let b = U8x32::load(d, pos);
        let diff = (!a.eq(b)).bitmask();
        if diff != 0 {
            return pos + (diff as usize).trailing_zeros() as usize;
        }
        pos += 32;
    }
    while pos < end && d[pos] == d[pos - width] {
        pos += 1;
    }
    pos
}

pub(crate) fn run_literal(
    unit: &[u8],
    d: &[u8],
    from: usize,
    need: usize,
    limit: usize,
) -> Option<Span> {
    let mut at = from;
    let last = d.len() - need;
    while at <= last {
        let lo = find_run(d, at, last + unit.len(), unit);
        if lo > last {
            break;
        }
        let end = lo + limit.min(d.len() - lo);
        let stop = run_period_end(d, lo, unit.len(), end);
        if stop - lo >= need {
            return Some(Span {
                lo,
                hi: stop - (stop - lo) % unit.len(),
            });
        }
        // The unequal pair at stop-width and stop eliminates every start through
        // stop-width. Keep the last width-1 bytes: the next unit can overlap them.
        at = stop - unit.len() + 1;
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunQuery {
    Any,
    First,
    Longest,
    Whole,
}

#[inline]
pub(crate) fn run_find(
    run: &CountedRun,
    alpha: &Alphabet,
    d: &[u8],
    from: usize,
    query: RunQuery,
) -> Option<Span> {
    let n = d.len();
    if from > n || run.min == 0 || run.min > n - from {
        return None;
    }
    let whole = matches!(query, RunQuery::Whole);
    let shortest = matches!(query, RunQuery::Any) || (run.lazy && matches!(query, RunQuery::First));
    let limit = if shortest { run.min } else { run.max };
    if run.single < 256 {
        if whole && n > limit {
            return None;
        }
        if whole && n == 0 {
            return None;
        }
        let need: usize = if whole { n } else { run.min };
        let hit = run_single_byte(run.single as u8, d, from, need, limit);
        if whole
            && let Some(sp) = hit
            && (sp.lo != 0 || sp.hi != n)
        {
            return None;
        }
        return hit;
    }
    let hit: Option<Span> = match &run.atom {
        RunAtom::Bytes { set } => {
            if whole && n > limit {
                return None;
            }
            run_bytes(*set, d, from, if whole { n } else { run.min }, limit)
        }
        RunAtom::Scalars {
            ascii,
            wide,
            starts,
        } => run_scalars(*ascii, *wide, *starts, alpha, d, from, run.min, limit),
        RunAtom::Literal { unit } => {
            if whole && (n > limit || !n.is_multiple_of(unit.len())) {
                return None;
            }
            run_literal(
                unit.as_bytes(),
                d,
                from,
                if whole { n } else { run.min },
                limit,
            )
        }
    };
    if whole
        && let Some(sp) = hit
        && (sp.lo != 0 || sp.hi != n)
    {
        return None;
    }
    hit
}

/// The implicit start/end saves and every explicit capture are known from the one span.
pub(crate) fn run_slots(run: &CountedRun, d: &[u8], sp: Span, nslots: usize, w: &mut PikeWork) {
    if nslots < 2 {
        return;
    }
    w.best_slots[0] = sp.lo;
    w.best_slots[1] = sp.hi;
    if nslots == 2 {
        return;
    }
    match &run.groups {
        RunGroups::Unit { outer } => {
            let last = match &run.atom {
                RunAtom::Bytes { .. } => sp.hi - 1,
                RunAtom::Scalars { .. } => {
                    // In lossy mode a stray continuation byte is a 1-byte unit, so only keep
                    // the backed-up offset when a valid UTF-8 scalar ends right at `sp.hi`.
                    let p = align_utf8_floor(d, sp.lo, sp.hi - 1);
                    if match_utf8(d, p) == sp.hi - p {
                        p
                    } else {
                        sp.hi - 1
                    }
                }
                RunAtom::Literal { unit } => sp.hi - unit.len(),
            };
            for i in 1..(nslots / 2) {
                w.best_slots[i * 2] = if i <= *outer { sp.lo } else { last };
                w.best_slots[i * 2 + 1] = sp.hi;
            }
        }
        RunGroups::Sequence { saves } => {
            let extra = sp.hi - sp.lo - run.min;
            for save in saves {
                let n = save.prefix.required + save.prefix.room.min(extra);
                w.best_slots[save.slot] = sp.lo + n;
            }
        }
    }
}
