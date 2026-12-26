//! regex.pattern: a split pattern written the way its language writes it, parsed by the
//! checker into the table `regex.reader` reads, with the classes its own atoms name.
//!
//! `regex.compile` takes a hand-built NFA over caller-numbered classes. This takes the text:
//!
//!     const O200K: regex.Compiled = regex.pattern(
//!         "[^\\r\\n\\p{L}\\p{N}]?[\\p{N}]{1,3}|\\s+",
//!         regex.Unicode { general: GC_16, properties: PROPS_16, folding: FOLD_16 },
//!     )?;
//!     const O_READER: regex.Scanner = regex.scanner(O200K);
//!
//! **The alphabet is derived, never numbered.** Every atom the text names is one set of scalars.
//! Scalars that every atom matches both or neither are one class, so a literal like `'` or `/`
//! becomes a class of its own, `(?i:'s)` gives `s` and `ſ` the same one, and `[^\\s\\p{L}\\p{N}]`
//! becomes a class mask. End of input is the class after the last. The reader's class map comes
//! from the same partition: 128 ASCII classes inline, then one 256-scalar page per `scalar >> 8`,
//! deduplicated.
//!
//! `regex.parse` is the first half, the text into a tree; a refusal is the failure value of
//! the `const` that calls this, so the checker draws it under the pattern text.
use crate::*;

/// A compiled pattern: the minimized table, and the class map its atoms named for `reader`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compiled {
    pub(crate) table: Table,
    pub(crate) alphabet: Alphabet,
}

/// A run of scalars no atom splits: every atom holds all of it or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Piece {
    pub(crate) lo: usize,
    pub(crate) hi: usize,
    pub(crate) class: usize,
}

/// The shortest UTF-8 text with one scalar per class, in class order: the witness `compile`
/// prints and the byte widths its work check measures.
pub(crate) fn pat_representatives(pieces: &[Piece], count: usize) -> String {
    let mut first = vec![0; count];
    let mut seen = vec![0; count];
    for i in 0..pieces.len() {
        let x = pieces[i];
        if seen[x.class] == 0 {
            seen[x.class] = 1;
            first[x.class] = if x.lo >= 55296 && x.lo < 57344 {
                57344
            } else {
                x.lo
            };
        }
    }
    let mut out = String::new();
    for k in 0..count {
        out.push_str(&from_scalar(first[k] as u32));
    }
    out
}

/// How many `u64` words each class signature needs for `atoms` distinct sets (at least 1).
pub(crate) fn pat_sig_words(atoms: usize) -> usize {
    if atoms == 0 { 1 } else { (atoms + 63) >> 6 }
}

/// `0..PAT_SCALARS` cut into the classes the atoms name, with `sig[class * words + (a >> 6)]`
/// holding bit `a & 63` for every atom that holds the whole class. Compacts early when dead
/// classes accumulate, folding the surrogate block onto U+E000 first so a surrogate-only class
/// cannot trip the cap, and stops as soon as surviving classes already reach `PAT_CLASSES`.
pub(crate) fn pat_partition(sets: &[Set], sig: &mut Vec<usize>, words: usize) -> Vec<Piece> {
    pat_partition_mode(sets, sig, words, false)
}

pub(crate) fn pat_partition_mode(
    sets: &[Set],
    sig: &mut Vec<usize>,
    words: usize,
    keep_surrogates: bool,
) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut out: Vec<Piece> = Vec::new();
    let mut split_stk: [usize; 64] = [usize::MAX; 64];
    let mut split_gen: [u32; 64] = [0; 64];
    let mut gen_: u32 = 0;
    pieces.push(Piece {
        lo: 0,
        hi: PAT_SCALARS,
        class: 0,
    });
    for a in 0..sets.len() {
        let s = &sets[a];
        let word_idx = a >> 6;
        let bit = 1usize.wrapping_shl((a & 63) as u32);
        let mut n_classes = sig.len() / words;
        let use_stk = n_classes <= 64;
        gen_ = gen_.wrapping_add(1);
        if gen_ == 0 {
            split_gen = [0; 64];
            gen_ = 1;
        }
        let mut split = if use_stk {
            Vec::new()
        } else {
            vec![usize::MAX; n_classes]
        };
        out.clear();
        {
            let ps = &pieces[..];
            let rs = &s.ranges[..];
            let mut r: usize = 0;
            for q in 0..ps.len() {
                let pc = ps[q];
                while r < rs.len() && rs[r].hi <= pc.lo {
                    r = r.wrapping_add(1);
                }
                let mut at = pc.lo;
                loop {
                    if at >= pc.hi {
                        break;
                    }
                    if r >= rs.len() || rs[r].lo >= pc.hi {
                        out.push(Piece {
                            lo: at,
                            hi: pc.hi,
                            class: pc.class,
                        });
                        break;
                    }
                    let x = rs[r];
                    if x.lo > at {
                        let stop: usize = if x.lo < pc.hi { x.lo } else { pc.hi };
                        out.push(Piece {
                            lo: at,
                            hi: stop,
                            class: pc.class,
                        });
                        at = stop;
                        if at >= pc.hi {
                            break;
                        }
                    }
                    let to: usize = if x.hi < pc.hi { x.hi } else { pc.hi };
                    let mut k: usize = if use_stk {
                        if split_gen[pc.class] == gen_ {
                            split_stk[pc.class]
                        } else {
                            usize::MAX
                        }
                    } else {
                        split[pc.class]
                    };
                    if k == usize::MAX {
                        let base = pc.class.wrapping_mul(words);
                        let old = sig[base.wrapping_add(word_idx)];
                        if (old & bit) != 0 {
                            k = pc.class;
                        } else {
                            k = n_classes;
                            for w in 0..words {
                                let v = sig[base.wrapping_add(w)];
                                sig.push(if w == word_idx { v | bit } else { v });
                            }
                            n_classes = n_classes.wrapping_add(1);
                        }
                        if use_stk {
                            split_gen[pc.class] = gen_;
                            split_stk[pc.class] = k;
                        } else {
                            split[pc.class] = k;
                        }
                    }
                    out.push(Piece {
                        lo: at,
                        hi: to,
                        class: k,
                    });
                    at = to;
                    if at >= pc.hi {
                        break;
                    }
                    if x.hi <= at {
                        r = r.wrapping_add(1);
                    }
                    continue;
                }
            }
        }
        std::mem::swap(&mut pieces, &mut out);
        if n_classes >= PAT_CLASSES {
            let joined = if keep_surrogates {
                pieces
            } else {
                pat_coalesce_surrogates(pieces)
            };
            pieces = pat_compact(&joined, sig, words);
            if sig.len() / words >= PAT_CLASSES {
                break;
            }
        }
    }
    pieces
}

/// Fold the UTF-16 surrogate block (`0xD800..0xE000`) onto the class of scalar `U+E000`. No valid
/// UTF-8 text can spell a surrogate, so a piece made only of them is a table column no reader can
/// ever take; joining it to its neighbour keeps `pieces` contiguous over `0..PAT_SCALARS`, which
/// `pat_page_hash` reads, and `pat_compact` drops the class no piece names any more.
pub(crate) fn pat_coalesce_surrogates(pieces: Vec<Piece>) -> Vec<Piece> {
    let sur_lo: usize = 55296;
    let sur_hi: usize = 57344;
    let mut sur_class: usize = 0;
    let found = 'scan: {
        for i in 0..pieces.len() {
            let p = pieces[i];
            if p.lo <= sur_hi && p.hi > sur_hi {
                sur_class = p.class;
                break 'scan true;
            }
        }
        false
    };
    if !found {
        return pieces;
    }
    let mut out: Vec<Piece> = Vec::new();
    for i in 0..pieces.len() {
        let p = pieces[i];
        if p.hi <= sur_lo || p.lo >= sur_hi {
            pat_push_piece(&mut out, p.lo, p.hi, p.class);
            continue;
        }
        if p.lo < sur_lo {
            pat_push_piece(&mut out, p.lo, sur_lo, p.class);
        }
        let mid_lo: usize = if p.lo > sur_lo { p.lo } else { sur_lo };
        let mid_hi: usize = if p.hi < sur_hi { p.hi } else { sur_hi };
        pat_push_piece(&mut out, mid_lo, mid_hi, sur_class);
        if p.hi > sur_hi {
            pat_push_piece(&mut out, sur_hi, p.hi, p.class);
        }
    }
    out
}

/// Append `[lo, hi)` of class `class`, merging it into the trailing piece when it continues it.
pub(crate) fn pat_push_piece(out: &mut Vec<Piece>, lo: usize, hi: usize, class: usize) {
    if lo >= hi {
        return;
    }
    let n = out.len();
    if n > 0 && out[n - 1].class == class && out[n - 1].hi == lo {
        let last = out[n - 1];
        out[n - 1] = Piece {
            lo: last.lo,
            hi,
            class,
        };
    } else {
        out.push(Piece { lo, hi, class });
    }
}

/// Number the classes that survived the split from 0, in the order their first scalar appears, and
/// drop the ones an atom emptied. A class no scalar belongs to would be a table column the reader
/// can never take, and `compile` rightly refuses an input class nothing can match.
pub(crate) fn pat_compact(pieces: &[Piece], sig: &mut Vec<usize>, words: usize) -> Vec<Piece> {
    let mut map = vec![usize::MAX; sig.len() / words];
    let mut order: Vec<usize> = Vec::new();
    let mut out: Vec<Piece> = Vec::new();
    for i in 0..pieces.len() {
        let x = pieces[i];
        let k = map[x.class];
        let id: usize = if k == usize::MAX {
            let fresh = order.len();
            map[x.class] = fresh;
            order.push(x.class);
            fresh
        } else {
            k
        };
        out.push(Piece {
            lo: x.lo,
            hi: x.hi,
            class: id,
        });
    }
    let mut next: Vec<usize> = Vec::new();
    for i in 0..order.len() {
        let base = order[i] * words;
        for w in 0..words {
            next.push(sig[base + w]);
        }
    }
    *sig = next;
    out
}

/// The class mask of every one of `atoms` atoms: bit `class` for each class the atom holds whole.
/// One mask per atom, not per class: an atom can add no class at all when another atom already
/// separates everything it names (`[\s\S]` beside `\s`).
pub(crate) fn pat_masks(sig: &[usize], words: usize, atoms: usize) -> Vec<usize> {
    let count = sig.len() / words;
    let mut masks: Vec<usize> = Vec::new();
    for a in 0..atoms {
        let w = a >> 6;
        let bit = 1 << (a & 63);
        let mut mask: usize = 0;
        for k in 0..count {
            if (sig[k * words + w] & bit) != 0 {
                mask |= 1 << k;
            }
        }
        masks.push(mask);
    }
    masks
}

/// The reader's class map from the same partition: 128 ASCII classes inline, then one page per
/// `scalar >> 8`, deduplicated, so a wide scalar is `cells[pages[c >> 8] << 8 | (c & 255)]`.
///
/// A page is hashed and compared as the *runs* of classes it holds, not as 256 bytes: a page
/// inside one piece is two numbers, and only a distinct row is ever written out. That keeps the
/// whole map to a walk over the pieces plus one 256-byte row per distinct page.
///
/// A partition that splits nothing beyond ASCII needs neither stage: 128 inline classes cover the
/// input, and every scalar at or above 128 is the one class `cells[0]` names. `.` and `[^a]`
/// take this path, so compiling them never walks the 4,352 pages or writes their cells.
pub(crate) fn pat_alphabet_mode(pieces: &[Piece], raw_ill: bool) -> Alphabet {
    let mut a = pat_alphabet(pieces);
    a.raw_ill = raw_ill;
    a
}

pub(crate) fn pat_alphabet(pieces: &[Piece]) -> Alphabet {
    let mut ascii: [u8; 128] = [0; 128];
    let mut q: usize = 0;
    for b in 0..128 {
        while q + 1 < pieces.len() && pieces[q].hi <= b {
            q += 1;
        }
        ascii[b] = pieces[q].class as u8;
    }
    let wide: Option<u8> = pat_ascii_wide(pieces);
    if let Some(k) = wide {
        return Alphabet {
            ascii,
            pages: Vec::new(),
            cells: vec![k],
            raw_ill: false,
        };
    }
    pat_alphabet_pages(pieces, &ascii)
}

/// The one class every scalar at or above 128 has, when the partition never splits them apart.
pub(crate) fn pat_ascii_wide(pieces: &[Piece]) -> Option<u8> {
    let mut wide = usize::MAX;
    let same = 'scan: {
        for i in 0..pieces.len() {
            let x = pieces[i];
            if x.hi > 128 {
                if wide == usize::MAX {
                    wide = x.class;
                } else if x.class != wide {
                    break 'scan false;
                }
            }
        }
        true
    };
    if !same {
        None
    } else if wide == usize::MAX {
        Some(0)
    } else {
        Some(wide as u8)
    }
}

/// The full two-stage page map for a partition with real non-ASCII classes, deduplicated via
/// an open-addressed hash table (stores `id + 1`; `0` is empty) sized for `PAT_PAGES = 4352`.
pub(crate) fn pat_alphabet_pages(pieces: &[Piece], ascii: &[u8; 128]) -> Alphabet {
    let mut pages: Vec<u16> = Vec::with_capacity(PAT_PAGES);
    let mut cells: Vec<u8> = Vec::new();
    let mut keys: Vec<usize> = Vec::new();
    let mut rows: Vec<usize> = Vec::new();
    let mut firsts: Vec<usize> = Vec::new();
    let mut uniform: [u16; 64] = [0xffff; 64];
    let mut cap: usize = 512;
    let mut index = vec![0; cap];
    let mut at: usize = 0;
    let plen = pieces.len();
    let mut page: usize = 0;
    while page < PAT_PAGES {
        while at + 1 < plen && pieces[at].hi <= page * PAT_PAGE {
            at += 1;
        }
        let cur_p = pieces[at];
        let page_hi = (page + 1) * PAT_PAGE;
        if cur_p.hi >= page_hi && cur_p.class < 64 {
            let cls = cur_p.class;
            let mut uid = uniform[cls];
            if uid == 0xffff {
                let fresh = keys.len();
                keys.push(0);
                rows.push(page);
                firsts.push(at);
                let kb = cls as u8;
                for _c in 0..PAT_PAGE {
                    cells.push(kb);
                }
                uid = fresh as u16;
                uniform[cls] = uid;
            }
            let mut end_page = cur_p.hi / PAT_PAGE;
            if end_page > PAT_PAGES {
                end_page = PAT_PAGES;
            }
            while page < end_page {
                pages.push(uid);
                page += 1;
            }
            continue;
        }
        let h = pat_page_hash(pieces, at, page);
        if keys.len() * 2 >= cap {
            cap *= 2;
            index = vec![0; cap];
            let rmask = cap - 1;
            for j in 0..keys.len() {
                let mut rs = keys[j] & rmask;
                while index[rs] != 0 {
                    rs = (rs + 1) & rmask;
                }
                index[rs] = j + 1;
            }
        }
        let mask = cap - 1;
        let mut slot = h & mask;
        let id: usize = loop {
            let entry = index[slot];
            if entry == 0 {
                let fresh = keys.len();
                keys.push(h);
                rows.push(page);
                firsts.push(at);
                pat_page_out(&mut cells, pieces, at, page);
                index[slot] = fresh + 1;
                break fresh;
            }
            let i = entry - 1;
            if keys[i] == h && pat_page_same(pieces, rows[i], page, firsts[i], at) {
                break i;
            }
            slot = (slot + 1) & mask;
        };
        pages.push(id as u16);
        page += 1;
    }
    Alphabet {
        ascii: *ascii,
        pages,
        cells,
        raw_ill: false,
    }
}

/// The run of `pieces` that holds the scalar at the page's start: the piece index to walk from.
pub(crate) fn pat_page_piece(pieces: &[Piece], at: usize, page: usize) -> usize {
    let c = page * PAT_PAGE;
    let mut i = at;
    while i + 1 < pieces.len() && pieces[i].hi <= c {
        i += 1;
    }
    i
}

/// One `PAT_PAGE`-scalar page's classes as a hash over its runs: each run is its length and class.
pub(crate) fn pat_page_hash(pieces: &[Piece], at: usize, page: usize) -> usize {
    let mut h = FNV_BASIS;
    let hi = (page + 1) * PAT_PAGE;
    let mut c = page * PAT_PAGE;
    let mut i = pat_page_piece(pieces, at, page);
    loop {
        if c >= hi {
            break h;
        }
        let p = pieces[i];
        let stop: usize = if p.hi < hi { p.hi } else { hi };
        h = (h ^ (stop - c)).wrapping_mul(FNV_PRIME);
        h = (h ^ p.class).wrapping_mul(FNV_PRIME);
        c = stop;
        if i + 1 < pieces.len() {
            i += 1;
        }
        continue;
    }
}

/// Whether pages `a` and `b` hold the same runs of classes, starting from the pieces `ai` and `bi`
/// their first scalars are in.
pub(crate) fn pat_page_same(
    pieces: &[Piece],
    a: usize,
    b: usize,
    from_a: usize,
    from_b: usize,
) -> bool {
    let same;
    let ahi = (a + 1) * PAT_PAGE;
    let bhi = (b + 1) * PAT_PAGE;
    let mut ca = a * PAT_PAGE;
    let mut cb = b * PAT_PAGE;
    let mut ai = from_a;
    let mut bi = from_b;
    loop {
        if ca >= ahi || cb >= bhi {
            same = ca >= ahi && cb >= bhi;
            break;
        }
        let pa = pieces[ai];
        let pb = pieces[bi];
        let astop: usize = if pa.hi < ahi { pa.hi } else { ahi };
        let bstop: usize = if pb.hi < bhi { pb.hi } else { bhi };
        if astop - ca != bstop - cb || pa.class != pb.class {
            same = false;
            break;
        }
        ca = astop;
        cb = bstop;
        if ai + 1 < pieces.len() {
            ai += 1;
        }
        if bi + 1 < pieces.len() {
            bi += 1;
        }
        continue;
    }
    same
}

/// Write one page's `PAT_PAGE` classes onto `cells`.
pub(crate) fn pat_page_out(cells: &mut Vec<u8>, pieces: &[Piece], at: usize, page: usize) {
    let hi = (page + 1) * PAT_PAGE;
    let mut c = page * PAT_PAGE;
    let ps = pieces;
    let mut i = pat_page_piece(pieces, at, page);
    cells.reserve(PAT_PAGE);
    while c < hi {
        let p = ps[i];
        let stop: usize = if p.hi < hi { p.hi } else { hi };
        let k = p.class as u8;
        let n = stop - c;
        for _ in 0..n {
            cells.push(k);
        }
        c = stop;
        if i + 1 < ps.len() {
            i += 1;
        }
    }
}

/// The scanner for a compiled pattern, ready for `end` and `end_open`: the table plus the class
/// map its atoms named. Bind it once outside the piece loop.
pub fn scanner(c: &Compiled) -> Scanner {
    reader(&c.table, &c.alphabet)
}

/// `a + b`, or `std.u64.MAX` where the sum would trap: a hostile nest of `{64}`s must refuse
/// cleanly under a checked build, not overflow.
pub(crate) fn pat_saturating_add(a: usize, b: usize) -> usize {
    (a).saturating_add(b)
}

/// `a * b`, or `std.u64.MAX` where the product would trap: see `pat_saturating_add`.
pub(crate) fn pat_saturating_mul(a: usize, b: usize) -> usize {
    (a).saturating_mul(b)
}

/// The fewest scalars any input of part `i` can consume, saturating rather than trapping. A split
/// pattern that could match nothing would leave the reader where it started, so `pattern` refuses
/// one; every deeper nest is refused for its node count, so only the zero matters.
pub(crate) fn pat_least(parts: &[Part], i: usize) -> usize {
    match &parts[i] {
        Part::StartSearch
        | Part::EndTextOptNl { .. }
        | Part::Atomic { .. }
        | Part::Look { .. }
        | Part::Backref { .. }
        | Part::ResetStart
        | Part::Grapheme => 0,
        Part::Nothing => 0,
        Part::Sym { .. } => 1,
        Part::AtEnd => 0,
        Part::AtStart => 0,
        Part::LineStart { .. } => 0,
        Part::LineEnd { .. } => 0,
        Part::Capture { body, .. } => pat_least(parts, *body),
        Part::Not { .. } => 0,
        Part::WordBound { .. } => 0,
        Part::Series { kids } => {
            let mut total: usize = 0;
            for k in 0..kids.len() {
                total = pat_saturating_add(total, pat_least(parts, kids[k]));
            }
            total
        }
        Part::Choice { kids } => {
            let mut least = usize::MAX;
            for k in 0..kids.len() {
                let n = pat_least(parts, kids[k]);
                if n < least {
                    least = n;
                }
            }
            least
        }
        Part::Repeat { body, min, .. } => pat_saturating_mul(*min, pat_least(parts, *body)),
    }
}

/// The NFA for part `i` whose continuation is `to`: the same ordered Thompson program `compile`
/// takes, built backwards through the tree. A repeat is greedy, so its loop prefers the body and
/// falls back to the exit; `{m,}` is `m` copies then a star (`a{2,}` is `a a a*`) and `{m,n}` is
/// `m` copies then `n - m` optionals, innermost first.
pub(crate) fn close_repeat_lazy(n: &mut Nfa, r: Repeat, body: usize) -> usize {
    if n.over || r.head >= n.nodes.len() {
        return r.head;
    }
    n.nodes[r.head] = Node::Fork {
        first: r.exit,
        second: body,
    };
    r.head
}

/// Whether a parsed pattern permits strict Unicode `(?!X)` checks: neither `parsed.raw_bytes`
/// (distinct from `PikeProg.raw_bytes`, which is also set for large Unicode alphabets) nor
/// lossy (`parsed.raw_ill`).
///
/// Callers combine this with each node's `Part.Not.unicode` flag so scoped or re-toggled
/// `(?-u)` / `(?u)` groups apply locally rather than reading end-of-parse `parsed.byte_mode`.
/// A non-empty strict Unicode `(?!X)` rejects an ill-formed UTF-8 byte at the lookahead site;
/// an impossible empty class is always allowed, and `parsed.raw_bytes` or `parsed.raw_ill`
/// patterns inspect raw bytes instead.
pub(crate) fn pat_strict_not(parsed: &Parsed) -> bool {
    !parsed.raw_bytes && !parsed.raw_ill
}

pub(crate) fn pat_lower(
    n: &mut Nfa,
    parts: &[Part],
    i: usize,
    masks: &[usize],
    eof: usize,
    all: usize,
    strict_not: bool,
    to: usize,
) -> usize {
    if n.over {
        return to;
    }
    match &parts[i] {
        Part::StartSearch
        | Part::EndTextOptNl { .. }
        | Part::Atomic { .. }
        | Part::Look { .. }
        | Part::Backref { .. }
        | Part::ResetStart
        | Part::Grapheme => {
            n.over = true;
            to
        }
        Part::Nothing => to,
        Part::Sym { set } => take(n, masks[*set], to),
        Part::AtEnd => ahead(n, eof, to),
        Part::AtStart => to,
        Part::LineStart { .. } => to,
        Part::LineEnd { .. } => to,
        Part::Capture { body, .. } => pat_lower(n, parts, *body, masks, eof, all, strict_not, to),
        Part::Not { set, unicode } => {
            let nm = masks[*set] ^ all;
            if !(strict_not && *unicode) || nm == all {
                ahead_inv(n, nm, to)
            } else {
                ahead(n, nm, to)
            }
        }
        Part::WordBound { .. } => to,
        Part::Series { kids } => {
            let mut p = to;
            for k in 0..kids.len() {
                p = pat_lower(
                    n,
                    parts,
                    kids[kids.len() - 1 - k],
                    masks,
                    eof,
                    all,
                    strict_not,
                    p,
                );
            }
            p
        }
        Part::Choice { kids } => {
            let mut p = pat_lower(
                n,
                parts,
                kids[kids.len() - 1],
                masks,
                eof,
                all,
                strict_not,
                to,
            );
            for k in 0..kids.len() - 1 {
                let j = kids.len() - 2 - k;
                let first = pat_lower(n, parts, kids[j], masks, eof, all, strict_not, to);
                p = alt(n, first, p);
            }
            p
        }
        Part::Repeat {
            body,
            min,
            max,
            possessive: is_possessive,
            lazy,
        } => {
            let mut mask: usize = 0;
            if *is_possessive {
                match &parts[*body] {
                    Part::Sym { set } => {
                        mask = masks[*set];
                    }
                    _ => {
                        mask = 0;
                    }
                }
            }
            if mask != 0 {
                possessive(n, mask, *min, *max, to)
            } else if *max == usize::MAX {
                let mut q: usize = match &parts[*body] {
                    Part::Sym { set } => star_shared(n, masks[*set], to, *lazy),
                    _ => {
                        let r = open_repeat(n, to);
                        let inner = pat_lower(n, parts, *body, masks, eof, all, strict_not, r.head);
                        if *lazy {
                            close_repeat_lazy(n, r, inner)
                        } else {
                            close_repeat(n, r, inner)
                        }
                    }
                };
                for _k in 0..*min {
                    q = pat_lower(n, parts, *body, masks, eof, all, strict_not, q);
                }
                q
            } else if *max == 0 {
                to
            } else {
                let mut p = to;
                for _k in 0..*max - *min {
                    let step = pat_lower(n, parts, *body, masks, eof, all, strict_not, p);
                    p = if *lazy {
                        alt(n, to, step)
                    } else {
                        alt(n, step, to)
                    };
                }
                let mut q = p;
                for _k in 0..*min {
                    q = pat_lower(n, parts, *body, masks, eof, all, strict_not, q);
                }
                q
            }
        }
    }
}

pub(crate) const WB_NONE: usize = usize::MAX;

pub(crate) const WB_MIXED: usize = usize::MAX - 1;

/// Whether a word-boundary set counts Unicode `\w` scalars (anything above 127), the set whose
/// members are scalars `rg` can call a word where an ASCII set has only raw bytes.
pub(crate) fn wb_unicode(s: &Set) -> bool {
    !s.ranges.is_empty() && s.ranges[s.ranges.len() - 1].hi > 128
}

/// Whether `parts` holds a `\b{start-half}` over the Unicode word set: no scalar can stand before
/// the match there, so a start next to a stray ill-formed byte is refused rather than called non-word.
pub(crate) fn pat_start_half_unicode(parts: &[Part], sets: &[Set]) -> bool {
    for i in 0..parts.len() {
        if let Part::WordBound { set, kind } = &parts[i]
            && matches!(*kind, WordBoundKind::StartHalf)
        {
            let s = &sets[*set];
            if wb_unicode(s) {
                return true;
            }
        }
    }
    false
}

/// Unique `Part.WordBound.set` in `parts`, `WB_NONE` when absent, or `WB_MIXED` if two differ.
pub(crate) fn pat_wb_set(parts: &[Part]) -> usize {
    let mut found = WB_NONE;
    for i in 0..parts.len() {
        if let Part::WordBound { set, .. } = &parts[i] {
            if found == WB_NONE {
                found = *set;
            } else if found != *set {
                return WB_MIXED;
            }
        }
    }
    found
}

/// Entry NFA nodes for the two previous-scalar lanes: non-word (`nw`) and word (`w`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LanePair {
    pub(crate) nw: usize,
    pub(crate) w: usize,
}

/// Two-lane Thompson lowering for patterns with `\b`/`\B`. Word symbols step into `to.w` and
/// non-word symbols into `to.nw`, turning `\b`/`\B` into ordinary one-symbol `Ahead` nodes.
pub(crate) fn pat_lower_wb(
    n: &mut Nfa,
    parts: &[Part],
    i: usize,
    masks: &[usize],
    word_mask: usize,
    word_uni: bool,
    eof: usize,
    all: usize,
    strict_not: bool,
    to: LanePair,
) -> LanePair {
    if n.over {
        return to;
    }
    let nw_mask = all ^ word_mask;
    match &parts[i] {
        Part::StartSearch
        | Part::EndTextOptNl { .. }
        | Part::Atomic { .. }
        | Part::Look { .. }
        | Part::Backref { .. }
        | Part::ResetStart
        | Part::Grapheme => {
            n.over = true;
            to
        }
        Part::Nothing => to,
        Part::AtStart => to,
        Part::LineStart { .. } => to,
        Part::LineEnd { .. } => to,
        Part::Capture { body, .. } => pat_lower_wb(
            n, parts, *body, masks, word_mask, word_uni, eof, all, strict_not, to,
        ),
        Part::AtEnd => LanePair {
            nw: ahead(n, eof, to.nw),
            w: ahead(n, eof, to.w),
        },
        Part::Not { set, unicode } => {
            let nm = masks[*set] ^ all;
            if !(strict_not && *unicode) || nm == all {
                LanePair {
                    nw: ahead_inv(n, nm, to.nw),
                    w: ahead_inv(n, nm, to.w),
                }
            } else {
                LanePair {
                    nw: ahead(n, nm, to.nw),
                    w: ahead(n, nm, to.w),
                }
            }
        }
        Part::WordBound { kind, .. } => match *kind {
            WordBoundKind::Boundary => LanePair {
                nw: ahead(n, word_mask, to.nw),
                w: ahead_inv(n, nw_mask, to.w),
            },
            WordBoundKind::NotBoundary => {
                if word_uni {
                    LanePair {
                        nw: ahead(n, nw_mask, to.nw),
                        w: ahead(n, word_mask, to.w),
                    }
                } else {
                    LanePair {
                        nw: ahead_inv(n, nw_mask, to.nw),
                        w: ahead(n, word_mask, to.w),
                    }
                }
            }
            WordBoundKind::Start => LanePair {
                nw: ahead(n, word_mask, to.nw),
                w: ahead(n, 0, to.w),
            },
            WordBoundKind::End => LanePair {
                nw: ahead(n, 0, to.nw),
                w: ahead_inv(n, nw_mask, to.w),
            },
            // `\b{start-half}` reads only the scalar before it, so the word lane dies outright.
            // The start itself refuses an ill-formed byte before the match (`ill_prev_word`).
            WordBoundKind::StartHalf => LanePair {
                nw: to.nw,
                w: ahead(n, 0, to.w),
            },
            // `\b{end-half}` reads only the scalar after it, so both lanes survive it intact. A
            // stray ill-formed byte there is no scalar `rg` can call non-word, so the Unicode set
            // takes a plain `Ahead` (EOF included: `nw_mask` holds the end-of-input class) while an
            // ASCII set takes `ahead_inv`, where a raw byte above 127 is simply a non-word byte.
            WordBoundKind::EndHalf => {
                if word_uni {
                    LanePair {
                        nw: ahead(n, nw_mask, to.nw),
                        w: ahead(n, nw_mask, to.w),
                    }
                } else {
                    LanePair {
                        nw: ahead_inv(n, nw_mask, to.nw),
                        w: ahead_inv(n, nw_mask, to.w),
                    }
                }
            }
        },
        Part::Sym { set } => {
            let sm = masks[*set];
            let wm = sm & word_mask;
            let nm = sm & nw_mask;
            let p: usize = if wm != 0 && nm != 0 {
                let tw = take(n, wm, to.w);
                let tn = take(n, nm, to.nw);
                alt(n, tw, tn)
            } else if wm != 0 {
                take(n, wm, to.w)
            } else {
                take(n, nm, to.nw)
            };
            LanePair { nw: p, w: p }
        }
        Part::Series { kids } => {
            let mut p = to;
            for k in 0..kids.len() {
                p = pat_lower_wb(
                    n,
                    parts,
                    kids[kids.len() - 1 - k],
                    masks,
                    word_mask,
                    word_uni,
                    eof,
                    all,
                    strict_not,
                    p,
                );
            }
            p
        }
        Part::Choice { kids } => {
            let mut p = pat_lower_wb(
                n,
                parts,
                kids[kids.len() - 1],
                masks,
                word_mask,
                word_uni,
                eof,
                all,
                strict_not,
                to,
            );
            for k in 0..kids.len() - 1 {
                let f = pat_lower_wb(
                    n,
                    parts,
                    kids[kids.len() - 2 - k],
                    masks,
                    word_mask,
                    word_uni,
                    eof,
                    all,
                    strict_not,
                    to,
                );
                p = LanePair {
                    nw: alt(n, f.nw, p.nw),
                    w: alt(n, f.w, p.w),
                };
            }
            p
        }
        Part::Repeat {
            body,
            min,
            max,
            possessive: is_pos,
            lazy,
        } => {
            let mut pm: usize = 0;
            if *is_pos && let Part::Sym { set } = &parts[*body] {
                pm = masks[*set];
            }
            let ex = if pm != 0 {
                LanePair {
                    nw: ahead_inv(n, pm ^ all, to.nw),
                    w: ahead_inv(n, pm ^ all, to.w),
                }
            } else {
                to
            };
            if *max == usize::MAX {
                let r0 = open_repeat(n, ex.nw);
                let r1 = open_repeat(n, ex.w);
                let inner = pat_lower_wb(
                    n,
                    parts,
                    *body,
                    masks,
                    word_mask,
                    word_uni,
                    eof,
                    all,
                    strict_not,
                    LanePair {
                        nw: r0.head,
                        w: r1.head,
                    },
                );
                let mut q = if *lazy {
                    LanePair {
                        nw: close_repeat_lazy(n, r0, inner.nw),
                        w: close_repeat_lazy(n, r1, inner.w),
                    }
                } else {
                    LanePair {
                        nw: close_repeat(n, r0, inner.nw),
                        w: close_repeat(n, r1, inner.w),
                    }
                };
                for _k in 0..*min {
                    q = pat_lower_wb(
                        n, parts, *body, masks, word_mask, word_uni, eof, all, strict_not, q,
                    );
                }
                q
            } else if *max == 0 {
                to
            } else {
                let mut p = to;
                for _k in 0..*max - *min {
                    let step = pat_lower_wb(
                        n, parts, *body, masks, word_mask, word_uni, eof, all, strict_not, p,
                    );
                    p = if *lazy {
                        LanePair {
                            nw: alt(n, ex.nw, step.nw),
                            w: alt(n, ex.w, step.w),
                        }
                    } else {
                        LanePair {
                            nw: alt(n, step.nw, ex.nw),
                            w: alt(n, step.w, ex.w),
                        }
                    };
                }
                let mut q = p;
                for _k in 0..*min {
                    q = pat_lower_wb(
                        n, parts, *body, masks, word_mask, word_uni, eof, all, strict_not, q,
                    );
                }
                q
            }
        }
    }
}

/// Parse `text` against the pinned `u` and compile it, or refuse it with the bytes that made it
/// impossible. Most of the work is reading the pinned UCD files.
///
/// The classes are the coarsest alphabet the pattern's own atoms name, so nobody numbers a class
/// by hand: `[^\s\p{L}\p{N}]`, `'`, `/` and `\p{N}` each become one mask. A `^` is
/// refused by name: a splitter reads pieces, so it has no line for one to anchor to.
pub fn pattern(text: &str, u: &Unicode) -> Result<Compiled, Refused> {
    pattern_from_parsed(text, &parse(text, u)?)
}

/// Parse `text` against the builtin pinned UCD 16.0.0 tables and compile it into a Mealy scanner,
/// or refuse it with the bytes that made it impossible.
///
/// Supports inline `(?-u)` / `(?u)` flags; refuses `^`, empty-matching patterns, unsupported
/// syntax, or unknown properties.
pub fn pattern_unicode(text: &str) -> Result<Compiled, Refused> {
    pattern_from_parsed(text, &parse_unicode(text)?)
}

pub(crate) fn pattern_from_parsed(text: &str, parsed: &Parsed) -> Result<Compiled, Refused> {
    if parsed.anchored || parsed.mixed_anchor || parsed.has_multiline {
        return Err(Refused {
            from: 0,
            to: text.len(),
            why: "a splitter reads pieces, so `^` has no line to anchor to".to_string(),
        });
    }
    if pat_wb_set(&parsed.parts) != WB_NONE {
        return Err(Refused {
            from: 0,
            to: text.len(),
            why: "a splitter reads pieces, so `\\b`/`\\B` is not supported".to_string(),
        });
    }
    if pat_least(&parsed.parts, parsed.root) == 0 {
        return Err(Refused {
            from: 0,
            to: text.len(),
            why: "a split pattern must consume at least one symbol".to_string(),
        });
    }
    let words = pat_sig_words(parsed.sets.len());
    let mut sig = vec![0; words];
    let split = pat_partition(&parsed.sets, &mut sig, words);
    let joined = pat_coalesce_surrogates(split);
    let pieces = pat_compact(&joined, &mut sig, words);
    let count = sig.len() / words;
    if count + 1 > PAT_CLASSES {
        return Err(Refused {
            from: 0,
            to: text.len(),
            why: "the pattern names more classes than one mask holds".to_string(),
        });
    }
    let masks = pat_masks(&sig, words, parsed.sets.len());
    let all: usize = if count + 1 >= 64 {
        usize::MAX
    } else {
        (1 << (count + 1)) - 1
    };
    let eof = 1 << count;
    let reps = pat_representatives(&pieces, count);
    let alphabet = pat_alphabet(&pieces);
    let mut n = nfa();
    let end = accept(&mut n);
    let start = pat_lower(
        &mut n,
        &parsed.parts,
        parsed.root,
        &masks,
        eof,
        all,
        pat_strict_not(parsed),
        end,
    );
    match compile(&n, start, &reps) {
        Build::Ready { table } => Ok(Compiled { table, alphabet }),
        Build::Refused { reason } => Err(Refused {
            from: 0,
            to: text.len(),
            why: reason,
        }),
    }
}
