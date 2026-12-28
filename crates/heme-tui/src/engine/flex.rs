//! `pkg/tui/engine/flex.blood`.
use crate::*;

/// Fill weight of child `c` along the main axis, or `0` when its length is not `Fill`.
pub(crate) fn main_fill_weight(d: &Decl, c: u64, horizontal: bool) -> u64 {
let lenv = if horizontal {
d.w[c as usize]
} else {
d.h[c as usize]
};
match lenv {
Sizing::Fill => 1,
Sizing::FillWeight(weight) => if weight == 0 {
1
} else {
weight as u64
},
_ => 0,
}
}

/// Fixed (non-`Fill`) main-axis size of child `c` before overflow scaling.
pub(crate) fn main_fixed(d: &Decl, l: &mut Laid, c: u64, horizontal: bool, inner_main: u64, inner_cross: u64, parent_align: u8, depth: u64) -> u64 {
let lenv = if horizontal {
d.w[c as usize]
} else {
d.h[c as usize]
};
let minv = if horizontal {
d.min_w[c as usize] as u64
} else {
d.min_h[c as usize] as u64
};
let maxv = if horizontal {
d.max_w[c as usize] as u64
} else {
d.max_h[c as usize] as u64
};
match lenv {
Sizing::Fixed(cells) => clamp_axis(cells as u64, minv, maxv),
Sizing::Percent(percent) => clamp_axis((inner_main * percent as u64) / 100, minv, maxv),
Sizing::Fill | Sizing::FillWeight(_) => 0,
Sizing::Hug => {
let raw = if horizontal {
if inner_cross > 0 && depth < MAX_TREE_DEPTH && has_w_dep_h(l, c) {
let w0 = clamp_axis(l.pref_w[c as usize] as u64, minv, maxv);
let probe_w = if w0 > inner_main {
inner_main
} else {
w0
};
let ch_alloc = row_child_height(d, l, c, probe_w, inner_cross, parent_align, depth);
width_for_height(d, l, c, ch_alloc, depth)
} else {
l.pref_w[c as usize] as u64
}
} else {
col_auto_height(d, l, c, inner_cross, parent_align, depth)
};
clamp_axis(raw, minv, maxv)
},
}
}

pub(crate) fn rem_clear(l: &mut Laid) {
l.rem_node.clear();
l.rem_val.clear();
l.rem_ord.clear();
}

pub(crate) fn rem_push(l: &mut Laid, node: u32, rem: u64) {
let ord = l.rem_node.len() as u64 as u32;
l.rem_node.push(node);
l.rem_val.push(rem);
l.rem_ord.push(ord);
}

#[inline]
pub(crate) fn rem_better(ra: u64, oa: u32, rb: u64, ob: u32) -> bool {
ra > rb || (ra == rb && oa < ob)
}

pub(crate) fn rem_sift_down(l: &mut Laid, start: u64, len: u64) {
let mut root = start;
loop {
let left = root * 2 + 1;
if left >= len {
break;
}
let mut best = root;
let mut best_r = l.rem_val[best as usize];
let mut best_o = l.rem_ord[best as usize];
let lr = l.rem_val[left as usize];
let lo = l.rem_ord[left as usize];
if rem_better(lr, lo, best_r, best_o) {
best = left;
best_r = lr;
best_o = lo;
}
let right = left + 1;
if right < len {
let rr = l.rem_val[right as usize];
let ro = l.rem_ord[right as usize];
if rem_better(rr, ro, best_r, best_o) {
best = right;
}
}
if best == root {
break;
}
let tn = l.rem_node[root as usize];
let bn = l.rem_node[best as usize];
l.rem_node[root as usize] = bn;
l.rem_node[best as usize] = tn;
let tv = l.rem_val[root as usize];
let bv = l.rem_val[best as usize];
l.rem_val[root as usize] = bv;
l.rem_val[best as usize] = tv;
let to = l.rem_ord[root as usize];
let bo = l.rem_ord[best as usize];
l.rem_ord[root as usize] = bo;
l.rem_ord[best as usize] = to;
root = best;
}
}

/// Distributes `extra0` leftover cells one by one to the cached eligible children in
/// `l.rem_node`/`l.rem_val`/`l.rem_ord` with the strictly largest fractional remainder
/// (ties broken by ascending declaration order), in `O(n + k log n)` without reallocating.
pub(crate) fn give_remainders(l: &mut Laid, extra0: u64) {
let n = l.rem_node.len() as u64;
if extra0 == 0 || n == 0 {
return;
}
if extra0 >= n {
for i in 0..n {
let bu = l.rem_node[i as usize] as u64;
l.main_sz[bu as usize] = l.main_sz[bu as usize] + 1;
l.main_frozen[bu as usize] = 2;
}
return;
}
let mut i = n / 2;
while i > 0 {
i -= 1;
rem_sift_down(l, i, n);
}
let mut end = n;
let mut take = extra0;
while take > 0 && end > 0 {
let bu = l.rem_node[0] as u64;
l.main_sz[bu as usize] = l.main_sz[bu as usize] + 1;
l.main_frozen[bu as usize] = 2;
end -= 1;
if end > 0 {
let ln = l.rem_node[end as usize];
let lv = l.rem_val[end as usize];
let lo = l.rem_ord[end as usize];
l.rem_node[0] = ln;
l.rem_val[0] = lv;
l.rem_ord[0] = lo;
rem_sift_down(l, 0, end);
}
take -= 1;
}
}

/// Advances unsigned positive/negative fill-violation totals for one unfrozen child without
/// signed overflow. Passing `pos_cap = rem_left * w_left + 1` strictly bounds the total negative
/// violation across all unfrozen siblings, so capping `pos` preserves the exact sign of `pos - neg`.
#[inline]
pub fn tui_viol_step(pos: u64, neg: u64, pos_cap: u64, share_num: u64, min_num: u64, max_num: u64) -> (u64, u64, bool) {
if share_num < min_num {
let delta = min_num - share_num;
let next_pos = if pos >= pos_cap || delta >= pos_cap - pos {
pos_cap
} else {
pos + delta
};
(next_pos, neg, true)
} else if share_num > max_num {
let delta = share_num - max_num;
(pos, neg.saturating_add(delta), true)
} else {
(pos, neg, false)
}
}

/// Scales overflowing main-axis children proportionally toward `inner_main` (clamping to min
/// sizes when `total_min <= inner_main`) and distributes remaining cells via largest-remainder.
pub(crate) fn solve_overflow(d: &Decl, l: &mut Laid, first: u32, inner_main: u64, horizontal: bool, fixed_used: u64, fixed_min: u64, fill_min: u64, total_min: u64, budget: u64) {
let reserve_floors = total_min <= budget;
let mut c0 = first;
loop {
let cu = c0 as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
if l.main_frozen[cu as usize] == 0 {
let minv = if horizontal {
d.min_w[cu as usize] as u64
} else {
d.min_h[cu as usize] as u64
};
l.main_sz[cu as usize] = if reserve_floors {
minv
} else {
0
};
l.main_frozen[cu as usize] = 1;
} else {
l.main_frozen[cu as usize] = 0;
}
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
c0 = nx;
}
}
let mut rem_budget = if reserve_floors {
budget - fill_min
} else {
budget
};
let mut rem_used = fixed_used;
// Freeze fixed children whose scaled size would dip below their minimum floor whenever
// all floors fit within budget; otherwise fall back to proportional scaling.
if reserve_floors && fixed_min > 0 && rem_used > 0 {
loop {
let snap_budget = rem_budget;
let snap_used = rem_used;
if snap_used == 0 {
break;
}
let mut froze = false;
let mut cf = first;
loop {
let cu = cf as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) && l.main_frozen[cu as usize] == 0 {
let s0 = l.main_sz[cu as usize];
let minv = if horizontal {
d.min_w[cu as usize] as u64
} else {
d.min_h[cu as usize] as u64
};
let floor = if minv > s0 {
s0
} else {
minv
};
if floor > 0 && s0 * snap_budget < floor * snap_used {
let take = if floor > rem_budget {
rem_budget
} else {
floor
};
l.main_sz[cu as usize] = take;
l.main_frozen[cu as usize] = 1;
rem_budget -= take;
rem_used -= s0;
froze = true;
}
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
cf = nx;
}
}
if !froze {
break;
}
}
}
rem_clear(l);
let mut scaled_sum = 0u64;
let mut c = first;
loop {
let cu = c as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) && l.main_frozen[cu as usize] == 0 {
if rem_used > 0 {
let s0 = l.main_sz[cu as usize];
let sc = (s0 * rem_budget) / rem_used;
l.main_sz[cu as usize] = sc;
scaled_sum += sc;
if s0 > 0 && sc < s0 && sc < inner_main {
rem_push(l, c, (rem_budget * s0) % rem_used);
}
} else {
l.main_sz[cu as usize] = 0;
l.main_frozen[cu as usize] = 1;
}
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
c = nx;
}
}
let ov_extra = rem_budget.saturating_sub(scaled_sum);
give_remainders(l, ov_extra);
}

/// Distributes remaining main-axis space across two or more `Fill` children using CSS flexbox
/// min/max freeze and largest-remainder rounding into `l.main_sz`.
pub(crate) fn solve_fill_multi(d: &Decl, l: &mut Laid, first: u32, inner_main: u64, horizontal: bool, rem: u64, total_weight: u64) {
// Freeze constrained fill children (CSS flexbox min/max violation rule) before rounding.
let mut rem_left = rem;
let mut w_left = total_weight;
loop {
if w_left == 0 {
break;
}
let neg_bound = rem_left.saturating_mul(w_left);
let pos_cap = neg_bound.saturating_add(1);
let mut pos_viol = 0u64;
let mut neg_viol = 0u64;
let mut any_viol = false;
let mut c = first;
loop {
let cu = c as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) && l.main_frozen[cu as usize] == 0 {
let weight = main_fill_weight(d, cu, horizontal);
let minv = if horizontal {
d.min_w[cu as usize] as u64
} else {
d.min_h[cu as usize] as u64
};
let maxv0 = if horizontal {
d.max_w[cu as usize] as u64
} else {
d.max_h[cu as usize] as u64
};
let maxv = if maxv0 < minv {
minv
} else {
maxv0
};
let share_num = rem_left * weight;
let min_num = minv * w_left;
let max_num = maxv * w_left;
let (np, nn, hv) = tui_viol_step(pos_viol, neg_viol, pos_cap, share_num, min_num, max_num);
pos_viol = np;
neg_viol = nn;
if hv {
any_viol = true;
}
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
c = nx;
}
}
if !any_viol {
break;
}
let snap_w = w_left;
let snap_rem = rem_left;
let mut froze = false;
let mut c2 = first;
loop {
let cu = c2 as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) && l.main_frozen[cu as usize] == 0 {
let weight = main_fill_weight(d, cu, horizontal);
let minv = if horizontal {
d.min_w[cu as usize] as u64
} else {
d.min_h[cu as usize] as u64
};
let maxv0 = if horizontal {
d.max_w[cu as usize] as u64
} else {
d.max_h[cu as usize] as u64
};
let maxv = if maxv0 < minv {
minv
} else {
maxv0
};
let share_num = snap_rem * weight;
let min_num = minv * snap_w;
let max_num = maxv * snap_w;
if pos_viol >= neg_viol && share_num < min_num {
let take = if minv > rem_left {
rem_left
} else {
minv
};
l.main_sz[cu as usize] = take;
l.main_frozen[cu as usize] = 1;
rem_left -= take;
w_left -= weight;
froze = true;
} else if neg_viol >= pos_viol && share_num > max_num {
let take = if maxv > rem_left {
rem_left
} else {
maxv
};
l.main_sz[cu as usize] = take;
l.main_frozen[cu as usize] = 1;
rem_left -= take;
w_left -= weight;
froze = true;
}
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
c2 = nx;
}
}
if !froze {
break;
}
}
if w_left > 0 {
rem_clear(l);
let mut base_sum = 0u64;
let mut c3 = first;
loop {
let cu = c3 as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) && l.main_frozen[cu as usize] == 0 {
let weight = main_fill_weight(d, cu, horizontal);
let base = (rem_left * weight) / w_left;
l.main_sz[cu as usize] = base;
base_sum += base;
if weight > 0 {
let maxv = if horizontal {
d.max_w[cu as usize] as u64
} else {
d.max_h[cu as usize] as u64
};
if base < maxv && base < inner_main {
rem_push(l, c3, (rem_left * weight) % w_left);
}
}
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
c3 = nx;
}
}
let fill_extra = rem_left.saturating_sub(base_sum);
give_remainders(l, fill_extra);
}
}

/// Places a `Row`, `Col` or `Overlay` node's non-overlay children inside `inner`.
/// Solves main-axis child sizes into `l.main_sz` (overflow scaling, CSS flexbox min/max freeze,
/// and largest-remainder rounding). Returns `(count, gap_eff, gaps_eff, total_main)`.
pub(crate) fn solve_main_axis(d: &Decl, l: &mut Laid, first: u32, inner_main: u64, inner_cross: u64, gap: u64, align: u8, horizontal: bool, depth: u64) -> (u64, u64, u64, u64) {
if first == NO_NODE {
return (0, 0, 0, 0);
}
let mut count = 0u64;
let mut fixed_used = 0u64;
let mut fixed_min = 0u64;
let mut fill_min = 0u64;
let mut total_weight = 0u64;
let mut fill_count = 0u64;
let mut sole_fill = 0u64;
let mut c = first;
loop {
let cu = c as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let weight = main_fill_weight(d, cu, horizontal);
let minv = if horizontal {
d.min_w[cu as usize] as u64
} else {
d.min_h[cu as usize] as u64
};
if weight > 0 {
total_weight += weight;
fill_min = fill_min.saturating_add(minv);
fill_count += 1;
sole_fill = cu;
l.main_sz[cu as usize] = 0;
l.main_frozen[cu as usize] = 0;
} else {
let s0 = main_fixed(d, l, cu, horizontal, inner_main, inner_cross, align, depth);
let floor = if minv > s0 {
s0
} else {
minv
};
fixed_used += s0;
fixed_min = fixed_min.saturating_add(floor);
l.main_sz[cu as usize] = s0;
l.main_frozen[cu as usize] = 1;
}
count += 1;
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
c = nx;
}
}
if count == 0 {
return (0, 0, 0, 0);
}
let total_min = fixed_min.saturating_add(fill_min);
let floors_fit = total_min <= inner_main;
let used = if floors_fit {
fixed_used + fill_min
} else {
fixed_used
};
let gaps0 = if count > 1 {
gap * (count - 1)
} else {
0
};
let gap_eff = if count > 1 && used + gaps0 > inner_main {
let gap_room = inner_main.saturating_sub(used);
gap_room / (count - 1)
} else {
gap
};
let gaps_eff = if count > 1 {
gap_eff * (count - 1)
} else {
0
};
let overflow = used + gaps_eff > inner_main;
if !overflow {
if fill_count == 0 {
return (count, gap_eff, gaps_eff, fixed_used + gaps_eff);
}
let rem = inner_main - fixed_used - gaps_eff;
if fill_count == 1 {
let maxv0 = if horizontal {
d.max_w[sole_fill as usize] as u64
} else {
d.max_h[sole_fill as usize] as u64
};
let maxv = if maxv0 < fill_min {
fill_min
} else {
maxv0
};
let ms = if rem < fill_min {
rem
} else if rem > maxv {
maxv
} else {
rem
};
l.main_sz[sole_fill as usize] = ms;
return (count, gap_eff, gaps_eff, fixed_used + ms + gaps_eff);
}
solve_fill_multi(d, l, first, inner_main, horizontal, rem, total_weight);
} else {
let budget = inner_main.saturating_sub(gaps_eff);
solve_overflow(d, l, first, inner_main, horizontal, fixed_used, fixed_min, fill_min, total_min, budget);
}
let mut sum = 0u64;
let mut cc = first;
loop {
let cu = cc as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let ms = if l.main_sz[cu as usize] > inner_main {
inner_main
} else {
l.main_sz[cu as usize]
};
l.main_sz[cu as usize] = ms;
sum += ms;
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
cc = nx;
}
}
(count, gap_eff, gaps_eff, sum + gaps_eff)
}
