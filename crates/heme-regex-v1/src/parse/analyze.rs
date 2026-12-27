//! AST analysis helpers (lookaround, literal-alternative, lead/required literal, node-cost,
//! newline, non-ASCII atom, zero-width, and start-anchor checks) for `pkg/regex/parse.blood`.
use crate::*;

/// Whether any part is a `(?!X)` assertion. The arena is flat, so one scan sees nested ones.
pub(crate) fn pat_has_lookaround(parts: &[Part]) -> bool {
    for i in 0..parts.len() {
        if matches!(parts[i], Part::Not { .. }) {
            return true;
        }
    }
    false
}

/// The outermost part with non-capturing groups and captures peeled off (`(?:ab)`, `((ab))`).
pub(crate) fn pat_bare_root(parts: &[Part], id: usize) -> usize {
    match &parts[id] {
        Part::Capture { body, .. } => pat_bare_root(parts, *body),
        _ => id,
    }
}

/// One scalar as text, or empty when `s` is not exactly one Unicode scalar (a raw byte class
/// under `(?-u)` names a byte, not a scalar).
pub(crate) fn pat_literal_scalar(s: &Set) -> Option<String> {
    let c = literal_scalar(s)?;
    Some(from_scalar(c as u32))
}

/// The text of a part that is one or more single-scalar atoms (`ab`, `\x66oo`, `[a]yz`), or empty
/// when any node names something a byte search would not reproduce exactly.
pub(crate) fn pat_literal_arm(parts: &[Part], sets: &[Set], id: usize) -> Option<String> {
    match &parts[id] {
        Part::Sym { set } => pat_literal_scalar(&sets[*set]),
        Part::Capture { body, .. } => pat_literal_arm(parts, sets, *body),
        Part::Series { kids } => {
            if kids.is_empty() {
                return None;
            }
            let mut out = String::new();
            for k in 0..kids.len() {
                match pat_literal_arm(parts, sets, kids[k]) {
                    Some(s) => {
                        out.push_str(&s);
                    }
                    None => {
                        return None;
                    }
                }
            }
            Some(out)
        }
        _ => None,
    }
}

/// Every arm of a pattern that is exactly a choice of plain literal runs (`foo|bar`, `(?:ab)`,
/// `\x66oo|bar`), in order; empty when any path names more than literal scalars. Every arm is one
/// or more single-scalar atoms, so a folded `(?i:a)` arm (two scalars) is not literal.
pub(crate) fn pat_literal_alts(parsed: &Parsed) -> Vec<String> {
    let root = pat_bare_root(&parsed.parts, parsed.root);
    let mut out: Vec<String> = Vec::new();
    match &parsed.parts[root] {
        Part::Choice { kids } => {
            if kids.len() < 2 {
                return out;
            }
            for k in 0..kids.len() {
                match pat_literal_arm(&parsed.parts, &parsed.sets, kids[k]) {
                    Some(s) => {
                        out.push(s);
                    }
                    None => {
                        return Vec::new();
                    }
                }
            }
        }
        _ => {
            if let Some(s) = pat_literal_arm(&parsed.parts, &parsed.sets, root) {
                out.push(s);
            }
        }
    }
    out
}

/// Whether `parsed` is one atom that must consume at least one scalar and whose class holds no
/// ASCII scalar at all (`\p{Greek}`, `\p{Greek}+`, `\p{Han}{2,3}`), so a match implies a
/// non-ASCII byte. `\n` counts as ASCII here: skipping ASCII-only input must skip it too.
pub(crate) fn pat_required_non_ascii_atom(parsed: &Parsed) -> bool {
    let root = pat_bare_root(&parsed.parts, parsed.root);
    let set_id: Option<usize> = match &parsed.parts[root] {
        Part::Sym { set } => Some(*set),
        Part::Repeat { body, min, max, .. } => {
            if *min >= 1 && *max >= 1 {
                match &parsed.parts[pat_bare_root(&parsed.parts, *body)] {
                    Part::Sym { set } => Some(*set),
                    _ => None,
                }
            } else {
                None
            }
        }
        _ => None,
    };
    match set_id {
        None => false,
        Some(id) => {
            // Ranges normalize ascending, so the lowest one under 128 is exactly "holds an ASCII
            // scalar"; a folded class (`(?i)ſ` also holds `s`/`S`) fails here immediately.
            let s = &parsed.sets[id];
            !s.ranges.is_empty() && s.ranges[0].lo >= 128
        }
    }
}

/// Saturating upper bound on lowered NFA/PikeVM nodes for `id`, rejecting nested repeat blowup
/// in O(AST) before lowering.
pub(crate) fn pat_node_cost(parts: &[Part], id: usize) -> usize {
    match &parts[id] {
        Part::StartSearch
        | Part::EndTextOptNl { .. }
        | Part::Atomic { .. }
        | Part::Look { .. }
        | Part::Backref { .. }
        | Part::ResetStart
        | Part::Grapheme => usize::MAX,
        Part::Nothing => 0,
        Part::Sym { .. }
        | Part::AtEnd
        | Part::AtStart
        | Part::LineStart { .. }
        | Part::LineEnd { .. }
        | Part::Not { .. }
        | Part::WordBound { .. } => 1,
        Part::Capture { body, .. } => pat_saturating_add(2, pat_node_cost(parts, *body)),
        Part::Series { kids } => {
            let mut total: usize = 0;
            for k in 0..kids.len() {
                total = pat_saturating_add(total, pat_node_cost(parts, kids[k]));
            }
            total
        }
        Part::Choice { kids } => {
            let mut total: usize = if kids.len() > 1 { kids.len() - 1 } else { 0 };
            for k in 0..kids.len() {
                total = pat_saturating_add(total, pat_node_cost(parts, kids[k]));
            }
            total
        }
        Part::Repeat {
            body,
            min,
            max,
            possessive,
            ..
        } => {
            if *max == 0 {
                return 0;
            }
            let bc = pat_node_cost(parts, *body);
            let step: usize = if bc == 0 { 1 } else { bc };
            if *max == usize::MAX {
                let extra: usize = if *possessive { 2 } else { 1 };
                pat_saturating_add(pat_saturating_mul(pat_saturating_add(*min, 1), step), extra)
            } else {
                let req = pat_saturating_mul(*min, step);
                let opt = pat_saturating_mul(*max - *min, pat_saturating_add(step, 1));
                let extra: usize = if *possessive { 1 } else { 0 };
                pat_saturating_add(pat_saturating_add(req, opt), extra)
            }
        }
    }
}

pub(crate) fn part_can_match_nl(parts: &[Part], sets: &[Set], id: usize) -> bool {
    match &parts[id] {
        Part::Sym { set } => pat_holds(&sets[*set], 10),
        Part::Series { kids } | Part::Choice { kids } => {
            for k in 0..kids.len() {
                if part_can_match_nl(parts, sets, kids[k]) {
                    return true;
                }
            }
            false
        }
        Part::Capture { body, .. } => part_can_match_nl(parts, sets, *body),
        Part::Repeat { body, max, .. } => *max > 0 && part_can_match_nl(parts, sets, *body),
        _ => false,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LeadEntry {
    pub(crate) text: String,
    pub(crate) open: bool,
}

pub(crate) fn lead_close(cur: &mut [LeadEntry]) {
    for item in cur.iter_mut() {
        item.open = false;
    }
}

pub(crate) fn lead_open(cur: &[LeadEntry]) -> usize {
    let mut n: usize = 0;
    for i in 0..cur.len() {
        if cur[i].open {
            n += 1;
        }
    }
    n
}

pub(crate) fn lead_lits_walk(
    parts: &[Part],
    sets: &[Set],
    id: usize,
    cur: &mut Vec<LeadEntry>,
    depth: usize,
) {
    let open_cnt = lead_open(cur);
    if depth > PAT_DEPTH || open_cnt == 0 {
        lead_close(cur);
        return;
    }
    match &parts[id] {
        Part::StartSearch
        | Part::EndTextOptNl { .. }
        | Part::Atomic { .. }
        | Part::Look { .. }
        | Part::Backref { .. }
        | Part::ResetStart
        | Part::Grapheme => {
            lead_close(cur);
        }
        Part::Nothing
        | Part::AtStart
        | Part::LineStart { .. }
        | Part::WordBound { .. }
        | Part::Not { .. } => {}
        Part::AtEnd | Part::LineEnd { .. } => {
            lead_close(cur);
        }
        Part::Capture { body, .. } => {
            lead_lits_walk(parts, sets, *body, cur, depth + 1);
        }
        Part::Sym { set } => {
            let Some(ch) = pat_literal_scalar(&sets[*set]) else {
                lead_close(cur);
                return;
            };
            for item in cur.iter_mut() {
                if item.open && item.text.len() + ch.len() <= LITERAL_LIMIT {
                    item.text.push_str(&ch);
                } else {
                    item.open = false;
                }
            }
        }
        Part::Series { kids } => {
            for k in 0..kids.len() {
                lead_lits_walk(parts, sets, kids[k], cur, depth + 1);
                if lead_open(cur) == 0 {
                    return;
                }
            }
        }
        Part::Choice { kids } => {
            let n = kids.len();
            if n <= 1 {
                if n == 1 {
                    lead_lits_walk(parts, sets, kids[0], cur, depth + 1);
                }
                return;
            }
            if n > 64 || open_cnt > 64 / n || (cur.len() - open_cnt) + open_cnt * n > 64 {
                lead_close(cur);
                return;
            }
            let mut next = Vec::with_capacity((cur.len() - open_cnt) + open_cnt * n);
            for i in 0..cur.len() {
                if !cur[i].open {
                    next.push(LeadEntry {
                        text: cur[i].text.clone(),
                        open: false,
                    });
                    continue;
                }
                for k in 0..n {
                    let mut sub: Vec<LeadEntry> = vec![LeadEntry {
                        text: cur[i].text.clone(),
                        open: true,
                    }];
                    lead_lits_walk(parts, sets, kids[k], &mut sub, depth + 1);
                    if next.len() + sub.len() > 64 {
                        lead_close(cur);
                        return;
                    }
                    next.reserve(sub.len());
                    for item in sub.iter_mut() {
                        next.push(LeadEntry {
                            text: std::mem::take(&mut item.text),
                            open: item.open,
                        });
                    }
                }
            }
            *cur = next;
        }
        Part::Repeat { body, min, max, .. } => {
            if *max == 0 {
                return;
            }
            let reps: usize = if *min <= 64 { *min } else { 64 };
            for _r in 0..reps {
                lead_lits_walk(parts, sets, *body, cur, depth + 1);
                if lead_open(cur) == 0 {
                    return;
                }
            }
            if *max > *min || *min > reps {
                lead_close(cur);
            }
        }
    }
}

pub(crate) fn extract_lead_literals(parsed: &Parsed) -> Vec<String> {
    let mut cur: Vec<LeadEntry> = vec![LeadEntry {
        text: String::new(),
        open: true,
    }];
    lead_lits_walk(&parsed.parts, &parsed.sets, parsed.root, &mut cur, 0);
    let mut out = Vec::with_capacity(cur.len());
    for item in cur.iter_mut() {
        if item.text.is_empty() {
            return Vec::new();
        }
        out.push(std::mem::take(&mut item.text));
    }
    out
}

pub(crate) const REQ_MAX_ARMS: usize = 8;

pub(crate) fn req_min_len(lits: &[RequiredLiteral]) -> usize {
    if lits.is_empty() {
        return 0;
    }
    let mut mn = lits[0].text.len();
    for i in 1..lits.len() {
        if lits[i].text.len() < mn {
            mn = lits[i].text.len();
        }
    }
    mn
}

pub(crate) fn req_any_fold(lits: &[RequiredLiteral]) -> bool {
    for i in 0..lits.len() {
        if lits[i].fold {
            return true;
        }
    }
    false
}

pub(crate) const REQ_FREQ_CEIL: usize = 1200;

pub(crate) fn req_lit_min_freq(rl: &RequiredLiteral) -> usize {
    let mut best = REQ_FREQ_CEIL;
    for i in 0..rl.text.len() {
        let b = rl.text.as_bytes()[i];
        let lb: u8 = if rl.fold && b.is_ascii_uppercase() {
            b | 32
        } else {
            b
        };
        let f = entry_freq(lb, rl.fold);
        if f < best {
            best = f;
        }
    }
    best
}

pub(crate) fn req_score(lits: &[RequiredLiteral]) -> usize {
    let n = lits.len();
    if n == 0 {
        return 0;
    }
    let mn = req_min_len(lits);
    if mn == 0 {
        return 0;
    }
    let mut worst: usize = 0;
    for i in 0..n {
        let f = req_lit_min_freq(&lits[i]);
        if f > worst {
            worst = f;
        }
    }
    let capped: usize = if mn > 16 { 16 } else { mn };
    let trigram_bonus: usize = if mn >= 3 { 100000 } else { 0 };
    let arm_score: usize = if n <= REQ_MAX_ARMS {
        (REQ_MAX_ARMS + 1 - n) * 2000
    } else {
        0
    };
    let rarity_bonus = REQ_FREQ_CEIL - worst;
    let exact_bonus: usize = if req_any_fold(lits) { 0 } else { 50 };
    trigram_bonus + arm_score + rarity_bonus + capped * 15 + exact_bonus
}

pub(crate) fn req_pick_better(
    cur: Vec<RequiredLiteral>,
    cand: Vec<RequiredLiteral>,
) -> Vec<RequiredLiteral> {
    if req_score(&cand[..]) > req_score(&cur[..]) {
        cand
    } else {
        cur
    }
}

pub(crate) fn req_append_byte(cur: &mut [RequiredLiteral], b: u8, fold: bool) -> bool {
    if cur.is_empty() {
        return false;
    }
    for i in 0..cur.len() {
        if cur[i].text.len() >= LITERAL_LIMIT {
            return false;
        }
    }
    let ch = from_scalar(b as u32);
    for item in cur.iter_mut() {
        item.text.push_str(&ch);
        if fold {
            item.fold = true;
        }
    }
    true
}

pub(crate) fn req_dedup_push(dst: &mut Vec<RequiredLiteral>, item: RequiredLiteral) -> bool {
    for i in 0..dst.len() {
        if dst[i].text == item.text && dst[i].fold == item.fold {
            return true;
        }
    }
    if dst.len() >= REQ_MAX_ARMS {
        return false;
    }
    dst.push(item);
    true
}

/// Returns a sound exhaustive disjunction of required contiguous ASCII literals for `id`,
/// or an empty vec when `id` may match without any fixed ASCII literal.
pub(crate) fn req_lits_walk(
    parts: &[Part],
    sets: &[Set],
    id: usize,
    depth: usize,
) -> Vec<RequiredLiteral> {
    if depth > PAT_DEPTH {
        return Vec::new();
    }
    match &parts[id] {
        Part::StartSearch
        | Part::EndTextOptNl { .. }
        | Part::Atomic { .. }
        | Part::Look { .. }
        | Part::Backref { .. }
        | Part::ResetStart
        | Part::Grapheme => Vec::new(),
        Part::Nothing
        | Part::AtStart
        | Part::AtEnd
        | Part::LineStart { .. }
        | Part::LineEnd { .. }
        | Part::WordBound { .. }
        | Part::Not { .. } => Vec::new(),
        Part::Capture { body, .. } => req_lits_walk(parts, sets, *body, depth + 1),
        Part::Sym { set } => {
            let ExactByte { ok, b, fold } = exact_ascii(&sets[*set]);
            if !ok {
                return Vec::new();
            }
            vec![RequiredLiteral {
                text: from_scalar(b as u32),
                fold,
            }]
        }
        Part::Series { kids } => {
            let mut best: Vec<RequiredLiteral> = Vec::new();
            let mut run: Vec<RequiredLiteral> = vec![RequiredLiteral {
                text: String::new(),
                fold: false,
            }];
            for k in 0..kids.len() {
                let kid = kids[k];
                match &parts[kid] {
                    Part::Nothing
                    | Part::AtStart
                    | Part::LineStart { .. }
                    | Part::WordBound { .. }
                    | Part::Not { .. } => {}
                    Part::AtEnd | Part::LineEnd { .. } => {
                        best = req_pick_better(best, run);
                        run = vec![RequiredLiteral {
                            text: String::new(),
                            fold: false,
                        }];
                    }
                    Part::Sym { set } => {
                        let ExactByte { ok, b, fold } = exact_ascii(&sets[*set]);
                        if ok && req_append_byte(&mut run, b, fold) {
                        } else {
                            best = req_pick_better(best, run);
                            run = vec![RequiredLiteral {
                                text: String::new(),
                                fold: false,
                            }];
                        }
                    }
                    Part::Repeat { body, min, max, .. } => {
                        let mut handled = false;
                        if *min >= 1
                            && *max >= *min
                            && let Part::Sym { set } = &parts[*body]
                        {
                            let ExactByte { ok, b, fold } = exact_ascii(&sets[*set]);
                            if ok {
                                let reps: usize = if *min <= LITERAL_LIMIT {
                                    *min
                                } else {
                                    LITERAL_LIMIT
                                };
                                for _r in 0..reps {
                                    if !req_append_byte(&mut run, b, fold) {
                                        break;
                                    }
                                }
                                if *max > *min || *min > reps {
                                    best = req_pick_better(best, run);
                                    run = vec![RequiredLiteral {
                                        text: String::new(),
                                        fold: false,
                                    }];
                                }
                                handled = true;
                            }
                        }
                        if !handled {
                            best = req_pick_better(best, run);
                            run = vec![RequiredLiteral {
                                text: String::new(),
                                fold: false,
                            }];
                            if *min >= 1 && *max >= *min {
                                let sub = req_lits_walk(parts, sets, *body, depth + 1);
                                best = req_pick_better(best, sub);
                            }
                        }
                    }
                    _ => {
                        let sub = req_lits_walk(parts, sets, kid, depth + 1);
                        let mut appended = false;
                        // Extend the current contiguous run when `kid` is a capture or small exact
                        // series (e.g. `(?:TODO)` or `(a|b)`), preserving full-run selectivity.
                        if matches!(parts[kid], Part::Capture { .. }) {
                            let bare = pat_bare_root(parts, kid);
                            if let Part::Sym { set } = &parts[bare] {
                                let ExactByte { ok, b, fold } = exact_ascii(&sets[*set]);
                                if ok && req_append_byte(&mut run, b, fold) {
                                    appended = true;
                                }
                            }
                        }
                        if !appended {
                            best = req_pick_better(best, run);
                            best = req_pick_better(best, sub);
                            run = vec![RequiredLiteral {
                                text: String::new(),
                                fold: false,
                            }];
                        }
                    }
                }
            }
            req_pick_better(best, run)
        }
        Part::Choice { kids } => {
            if kids.is_empty() {
                return Vec::new();
            }
            let mut out: Vec<RequiredLiteral> = Vec::new();
            for k in 0..kids.len() {
                let mut arm = req_lits_walk(parts, sets, kids[k], depth + 1);
                if arm.is_empty() || req_min_len(&arm[..]) == 0 {
                    return Vec::new();
                }
                for item in arm.iter_mut() {
                    if !req_dedup_push(
                        &mut out,
                        RequiredLiteral {
                            text: std::mem::take(&mut item.text),
                            fold: item.fold,
                        },
                    ) {
                        return Vec::new();
                    }
                }
            }
            out
        }
        Part::Repeat { body, min, max, .. } => {
            if *min == 0 || *max == 0 {
                return Vec::new();
            }
            if let Part::Sym { set } = &parts[*body] {
                let ExactByte { ok, b, fold } = exact_ascii(&sets[*set]);
                if ok {
                    let reps: usize = if *min <= LITERAL_LIMIT {
                        *min
                    } else {
                        LITERAL_LIMIT
                    };
                    let mut s = String::new();
                    let ch = from_scalar(b as u32);
                    for _r in 0..reps {
                        s.push_str(&ch);
                    }
                    return vec![RequiredLiteral { text: s, fold }];
                }
            }
            req_lits_walk(parts, sets, *body, depth + 1)
        }
    }
}

pub(crate) fn extract_required_literals(parsed: &Parsed) -> Vec<RequiredLiteral> {
    let raw = req_lits_walk(&parsed.parts, &parsed.sets, parsed.root, 0);
    if raw.is_empty() || req_min_len(&raw[..]) == 0 {
        return Vec::new();
    }
    raw
}

pub(crate) fn small_ascii_set(s: &Set, max_n: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for i in 0..s.ranges.len() {
        let r = s.ranges[i];
        if r.lo >= r.hi {
            continue;
        }
        if r.hi > 128 {
            return Vec::new();
        }
        if out.len() + (r.hi - r.lo) > max_n {
            return Vec::new();
        }
        for v in r.lo..r.hi {
            if v == 10 {
                return Vec::new();
            }
            out.push(v as u8);
        }
    }
    out
}

pub(crate) fn str_push_unique(dst: &mut Vec<String>, s: String, max_n: usize) -> bool {
    for i in 0..dst.len() {
        if dst[i] == s {
            return true;
        }
    }
    if dst.len() >= max_n {
        return false;
    }
    dst.push(s);
    true
}

pub(crate) fn arms_product(a: &[String], b: &[String], max_n: usize) -> Vec<String> {
    if a.is_empty() || b.is_empty() || a.len() > max_n || b.len() > max_n / a.len() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(a.len() * b.len());
    for i in 0..a.len() {
        for j in 0..b.len() {
            if a[i].len() + b[j].len() > LITERAL_LIMIT {
                return Vec::new();
            }
            let joined = format!("{}{}", a[i], b[j]);
            if !str_push_unique(&mut out, joined, max_n) {
                return Vec::new();
            }
        }
    }
    out
}

pub(crate) fn exact_ascii_arms(
    parts: &[Part],
    sets: &[Set],
    id: usize,
    max_n: usize,
    depth: usize,
) -> Vec<String> {
    if depth > PAT_DEPTH || max_n == 0 {
        return Vec::new();
    }
    match &parts[id] {
        Part::Capture { body, .. } => exact_ascii_arms(parts, sets, *body, max_n, depth + 1),
        Part::Sym { set } => {
            let bs = small_ascii_set(&sets[*set], max_n);
            let mut out = Vec::with_capacity(bs.len());
            for i in 0..bs.len() {
                out.push(from_scalar(bs[i] as u32));
            }
            out
        }
        Part::Series { kids } => {
            if kids.is_empty() {
                return Vec::new();
            }
            let mut acc: Vec<String> = vec![String::new()];
            for k in 0..kids.len() {
                let arms = exact_ascii_arms(parts, sets, kids[k], max_n, depth + 1);
                if arms.is_empty() {
                    return Vec::new();
                }
                acc = arms_product(&acc[..], &arms[..], max_n);
                if acc.is_empty() {
                    return Vec::new();
                }
            }
            for i in 0..acc.len() {
                if acc[i].is_empty() {
                    return Vec::new();
                }
            }
            acc
        }
        Part::Choice { kids } => {
            if kids.is_empty() {
                return Vec::new();
            }
            let mut out: Vec<String> = Vec::new();
            for k in 0..kids.len() {
                let mut arms = exact_ascii_arms(parts, sets, kids[k], max_n, depth + 1);
                if arms.is_empty() || arms.len() > max_n {
                    return Vec::new();
                }
                for item in arms.iter_mut() {
                    if !str_push_unique(&mut out, std::mem::take(item), max_n) {
                        return Vec::new();
                    }
                }
            }
            out
        }
        Part::Repeat { body, min, max, .. } => {
            if *min == 0 || *min != *max || *min > 8 {
                return Vec::new();
            }
            let unit = exact_ascii_arms(parts, sets, *body, max_n, depth + 1);
            if unit.is_empty() {
                return Vec::new();
            }
            if *min == 1 {
                return unit;
            }
            let mut acc = arms_product(&unit[..], &unit[..], max_n);
            if acc.is_empty() {
                return Vec::new();
            }
            for _r in 2..*min {
                acc = arms_product(&acc[..], &unit[..], max_n);
                if acc.is_empty() {
                    return Vec::new();
                }
            }
            acc
        }
        _ => Vec::new(),
    }
}

pub(crate) fn flush_alt_run(run: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
    if out.len() < 64 && run.len() >= 2 && run.len() <= REQ_MAX_ARMS {
        let mut mn = run[0].len();
        for i in 1..run.len() {
            if run[i].len() < mn {
                mn = run[i].len();
            }
        }
        if mn >= 3 {
            out.push(std::mem::take(run));
        }
    }
    *run = vec![String::new()];
}

/// Handles a mandatory repeat (`min >= 1`) without a full exact expansion (either `min != max` or
/// an exact `min == max` power exceeding `REQ_MAX_ARMS`, `LITERAL_LIMIT`, or `min > 8`): joins one
/// copy of `body` onto `run` and flushes (later copies separate the first copy from any following
/// sibling), or recurses into `body` when it has no bounded exact ASCII arm set.
pub(crate) fn collect_repeat_body_fallback(
    parts: &[Part],
    sets: &[Set],
    body: usize,
    depth: usize,
    run: &mut Vec<String>,
    out: &mut Vec<Vec<String>>,
) {
    let arms = exact_ascii_arms(parts, sets, body, REQ_MAX_ARMS, depth + 1);
    let prod = arms_product(&run[..], &arms[..], REQ_MAX_ARMS);
    if !prod.is_empty() {
        *run = prod;
        flush_alt_run(run, out);
    } else {
        flush_alt_run(run, out);
        if !arms.is_empty() {
            let mut tmp_run = arms;
            flush_alt_run(&mut tmp_run, out);
        } else {
            collect_required_alt_sets(parts, sets, body, depth + 1, out);
        }
    }
}

/// Handles a `Part.Repeat` node in `collect_required_alt_sets`, sharing exact-power expansion and
/// `collect_repeat_body_fallback` between standalone repeats and `Part.Series` children.
pub(crate) fn collect_repeat_node(
    parts: &[Part],
    sets: &[Set],
    node: usize,
    body: usize,
    min: usize,
    max: usize,
    depth: usize,
    run: &mut Vec<String>,
    out: &mut Vec<Vec<String>>,
) {
    if min == 0 || max < min {
        flush_alt_run(run, out);
    } else if min == max {
        let arms = exact_ascii_arms(parts, sets, node, REQ_MAX_ARMS, depth + 1);
        let prod = arms_product(&run[..], &arms[..], REQ_MAX_ARMS);
        if !prod.is_empty() {
            *run = prod;
        } else if !arms.is_empty() {
            flush_alt_run(run, out);
            *run = arms;
        } else {
            collect_repeat_body_fallback(parts, sets, body, depth, run, out);
        }
    } else {
        collect_repeat_body_fallback(parts, sets, body, depth, run, out);
    }
}

pub(crate) fn collect_required_alt_sets(
    parts: &[Part],
    sets: &[Set],
    id: usize,
    depth: usize,
    out: &mut Vec<Vec<String>>,
) {
    if depth > PAT_DEPTH || out.len() >= 64 {
        return;
    }
    match &parts[id] {
        Part::Capture { body, .. } => {
            collect_required_alt_sets(parts, sets, *body, depth + 1, out);
        }
        Part::Choice { .. } => {
            let mut arms = exact_ascii_arms(parts, sets, id, REQ_MAX_ARMS, depth);
            if arms.len() >= 2 {
                flush_alt_run(&mut arms, out);
            }
        }
        Part::Repeat { body, min, max, .. } => {
            let mut run: Vec<String> = vec![String::new()];
            collect_repeat_node(parts, sets, id, *body, *min, *max, depth, &mut run, out);
            flush_alt_run(&mut run, out);
        }
        Part::Series { kids } => {
            let mut run: Vec<String> = vec![String::new()];
            for k in 0..kids.len() {
                let kid = kids[k];
                let bare = pat_bare_root(parts, kid);
                match &parts[bare] {
                    Part::Nothing => {}
                    Part::Repeat { body, min, max, .. } => {
                        collect_repeat_node(
                            parts, sets, bare, *body, *min, *max, depth, &mut run, out,
                        );
                    }
                    _ => {
                        let arms = exact_ascii_arms(parts, sets, bare, REQ_MAX_ARMS, depth + 1);
                        if !arms.is_empty() {
                            let prod = arms_product(&run[..], &arms[..], REQ_MAX_ARMS);
                            if !prod.is_empty() {
                                run = prod;
                            } else {
                                flush_alt_run(&mut run, out);
                                run = arms;
                            }
                        } else {
                            flush_alt_run(&mut run, out);
                            collect_required_alt_sets(parts, sets, bare, depth + 1, out);
                        }
                    }
                }
            }
            flush_alt_run(&mut run, out);
        }
        _ => {}
    }
}

pub(crate) fn extract_required_literal_sets(parsed: &Parsed) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut whole = exact_ascii_arms(&parsed.parts, &parsed.sets, parsed.root, REQ_MAX_ARMS, 0);
    if whole.len() >= 2 {
        flush_alt_run(&mut whole, &mut out);
        if !out.is_empty() {
            return out;
        }
    }
    collect_required_alt_sets(&parsed.parts, &parsed.sets, parsed.root, 0, &mut out);
    out
}

/// Whether every path through part `i` consumes zero scalars (anchors, empty, lookaheads, `{0}`).
pub(crate) fn pat_always_zero(parts: &[Part], i: usize) -> bool {
    match &parts[i] {
        Part::Sym { .. } => false,
        Part::Capture { body, .. } => pat_always_zero(parts, *body),
        Part::Series { kids } | Part::Choice { kids } => {
            for k in 0..kids.len() {
                if !pat_always_zero(parts, kids[k]) {
                    return false;
                }
            }
            true
        }
        Part::Repeat { body, max, .. } => *max == 0 || pat_always_zero(parts, *body),
        _ => true,
    }
}

/// Whether every reachable `Part.AtStart` in part `i` can only execute at byte 0 when the match
/// begins here (`front == true`). When false, the DFA cannot drop `Part.AtStart` and `Matcher`
/// routes through PikeVM to evaluate `AssertKind.StartText` at runtime.
pub(crate) fn pat_front(parts: &[Part], i: usize, front: bool) -> bool {
    match &parts[i] {
        Part::AtStart => front,
        Part::Series { kids } => {
            let mut at_front = front;
            for k in 0..kids.len() {
                let kid = kids[k];
                if !pat_front(parts, kid, at_front) {
                    return false;
                }
                if at_front && !pat_always_zero(parts, kid) {
                    at_front = false;
                }
            }
            true
        }
        Part::Choice { kids } => {
            for k in 0..kids.len() {
                if !pat_front(parts, kids[k], front) {
                    return false;
                }
            }
            true
        }
        Part::Capture { body, .. } => pat_front(parts, *body, front),
        Part::Repeat { body, max, .. } => {
            if *max == 0 {
                true
            } else if front && pat_always_zero(parts, *body) {
                pat_front(parts, *body, true)
            } else {
                pat_front(parts, *body, false)
            }
        }
        _ => true,
    }
}

/// Where `^` sits in a part: nowhere, at the front of every way through it, or in only some.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Front {
    None,
    All,
    Some,
}

/// Where part `i`'s `^` sits. A series scans past zero-width prefixes (`^^alpha`, `()^foo`,
/// `^?^foo`), a choice merges every branch, and a repeat propagates `Front.All` when `min > 0`
/// (`^+foo`) or `Front.Some` when `min == 0` (`^?foo`). `Front.Some` (or `!pat_front`) sets
/// `Parsed.mixed_anchor` so `Matcher` routes through PikeVM instead of pinning every branch to 0.
pub(crate) fn pat_starting(parts: &[Part], i: usize) -> Front {
    match &parts[i] {
        Part::AtStart => Front::All,
        Part::Capture { body, .. } => pat_starting(parts, *body),
        Part::Series { kids } => {
            let mut saw_some = false;
            for k in 0..kids.len() {
                let kid = kids[k];
                match pat_starting(parts, kid) {
                    Front::All => {
                        return Front::All;
                    }
                    Front::Some => {
                        saw_some = true;
                    }
                    Front::None => {}
                }
                if !pat_always_zero(parts, kid) {
                    break;
                }
            }
            if saw_some { Front::Some } else { Front::None }
        }
        Part::Choice { kids } => {
            let mut all = true;
            let mut any = false;
            for k in 0..kids.len() {
                match pat_starting(parts, kids[k]) {
                    Front::All => {
                        any = true;
                    }
                    Front::Some => {
                        all = false;
                        any = true;
                    }
                    Front::None => {
                        all = false;
                    }
                }
            }
            if !all && any {
                Front::Some
            } else if !kids.is_empty() && all {
                Front::All
            } else {
                Front::None
            }
        }
        Part::Repeat { body, min, max, .. } => {
            if *max == 0 {
                Front::None
            } else {
                match pat_starting(parts, *body) {
                    Front::All => {
                        if *min > 0 {
                            Front::All
                        } else {
                            Front::Some
                        }
                    }
                    Front::Some => Front::Some,
                    Front::None => Front::None,
                }
            }
        }
        _ => Front::None,
    }
}
