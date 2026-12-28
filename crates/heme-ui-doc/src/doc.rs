//! `pkg/ui_doc/doc.blood`.
use crate::*;

/// One committed splice, kept for undo and redo: the forward delta plus the exact bytes it
/// replaced and inserted. Replay uses those bytes, so a splice that fused clusters still
/// restores the original seam.
#[derive(Clone, Debug)]
pub struct Change {
pub delta: EditDelta,
pub removed: Str,
pub inserted: Str,
}

/// At most this many history slots are reserved at construction, whatever the limit asks for.
pub const HISTORY_SLOTS: u64 = 64;

/// Bounded undo and redo stacks, owned by the one `Document` that may write them.
///
/// Invariant: `undo_bytes` and `redo_bytes` equal the exact sums of `deleted_len + inserted_len`
/// across `undo` and `redo`, with `undo_bytes + redo_bytes <= limit.bytes <= std.u64.MAX` and
/// `undo.len() + redo.len() <= limit.edits`. Maintained by `remember`, `shift_bytes` (paired with
/// `undo_step`/`redo_step`'s stack transfer and `trim_evict` fallback when it returns `false`),
/// and `trim_evict` (which recomputes counters newest-to-oldest and drops any overflowing or
/// over-limit suffix, clearing `undo` whenever any `redo` entry is dropped). Same-namespace callers
/// that mutate `undo`, `redo`, `undo_bytes`, `redo_bytes`, or `limit` directly must re-establish
/// the invariant via `trim_evict` before calling fast-path helpers.
#[derive(Clone, Debug)]
pub struct History {
pub(crate) limit: HistoryLimit,
pub(crate) undo: Vec<Change>,
pub(crate) redo: Vec<Change>,
/// Cached sum of `delta.deleted_len + delta.inserted_len` across `undo`.
pub(crate) undo_bytes: u64,
/// Cached sum of `delta.deleted_len + delta.inserted_len` across `redo`.
pub(crate) redo_bytes: u64,
}

impl History {
pub fn new(limit: HistoryLimit) -> History {
let cap: u64 = if limit.edits < HISTORY_SLOTS {
limit.edits
} else {
HISTORY_SLOTS
};
History { limit, undo: Vec::with_capacity(cap as usize), redo: Vec::with_capacity(cap as usize), undo_bytes: 0, redo_bytes: 0 }
}
}

impl History {
/// Number of undo entries currently retained in `h`.
#[inline]
pub fn undo_len(&self) -> u64 {
self.undo.len() as u64
}
}

impl History {
/// Number of redo entries currently retained in `h`.
#[inline]
pub fn redo_len(&self) -> u64 {
self.redo.len() as u64
}
}

/// Refuse a stale base before touching the text, then commit one splice or replay one step.
pub fn apply_edit(doc: &mut Document, base_rev: u64, edit: &Edit) -> Option<EditDelta> {
if base_rev != doc.rev {
return None;
}
match edit {
Edit::Replace { selection, text } => replace(doc, *selection, text),
Edit::Undo => undo_step(doc),
Edit::Redo => redo_step(doc),
}
}

/// Updates `doc.newlines` for replacing `removed` with `inserted`, recounting on underflow
/// (e.g. after a white-box `doc.text` overwrite in tests).
pub(crate) fn shift_newlines(doc: &mut Document, rem_nl: u64, ins_nl: u64) {
if rem_nl <= doc.newlines {
doc.newlines = doc.newlines - rem_nl + ins_nl;
} else {
doc.newlines = rt::bytes::count_byte(doc.text.as_bytes(), 10);
}
}

/// Commit `text` over the cluster-expanded span of `sel`, or refuse a stale, out-of-bounds
/// or byte-identical edit without a write.
pub(crate) fn replace(doc: &mut Document, sel: Selection, text: &str) -> Option<EditDelta> {
let n: u64 = doc.text.len() as u64;
if sel.anchor > n || sel.caret > n {
return None;
}
let lo0: u64 = if sel.anchor < sel.caret {
sel.anchor
} else {
sel.caret
};
let hi0: u64 = if sel.anchor < sel.caret {
sel.caret
} else {
sel.anchor
};
let lo: u64 = snap(&doc.text, lo0, Edge::Before);
let hi: u64 = if hi0 == lo0 {
lo
} else {
snap(&doc.text, hi0, Edge::After)
};
if &doc.text[lo as usize..hi as usize] == text {
return None;
}
let deleted: u64 = hi - lo;
let inserted: u64 = text.len() as u64;
let removed: Str = Str::from(&doc.text[lo as usize..hi as usize]);
let kept: Str = rt::owned(&text);
let rev: u64 = doc.rev + 1;
let delta: EditDelta = EditDelta { at: lo, deleted_len: deleted, inserted_len: inserted, rev };
let rem_nl: u64 = rt::bytes::count_byte(removed.as_bytes(), 10);
let ins_nl: u64 = rt::bytes::count_byte(kept.as_bytes(), 10);
splice_in_place(&mut doc.text, lo, hi, text);
shift_newlines(doc, rem_nl, ins_nl);
doc.rev = rev;
doc.last_delta = Some(delta);
remember(&mut doc.history, Change { delta, removed, inserted: kept });
Some(delta)
}

/// Replay the newest commit exactly: take back its inserted bytes and put its removed bytes
/// back, then hand the same record to redo under a fresh revision.
pub(crate) fn undo_step(doc: &mut Document) -> Option<EditDelta> {
let counted: u64 = doc.history.undo.len() as u64;
if counted == 0 {
return None;
}
let d: EditDelta = doc.history.undo[(counted - 1) as usize].delta;
let n: u64 = doc.text.len() as u64;
if d.at > n || d.inserted_len > n - d.at {
return None;
}
let change: Change = match doc.history.undo.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => return None, };
let rem_nl: u64 = rt::bytes::count_byte((&doc.text[d.at as usize..(d.at + d.inserted_len) as usize]).as_bytes(), 10);
let ins_nl: u64 = rt::bytes::count_byte(change.removed.as_bytes(), 10);
let rev: u64 = doc.rev + 1;
let delta: EditDelta = EditDelta { at: d.at, deleted_len: d.inserted_len, inserted_len: d.deleted_len, rev };
splice_in_place(&mut doc.text, d.at, d.at + d.inserted_len, &change.removed);
shift_newlines(doc, rem_nl, ins_nl);
doc.rev = rev;
doc.last_delta = Some(delta);
doc.history.redo.push(change);
if shift_bytes(&mut doc.history, d, true) {
trim(&mut doc.history);
} else {
trim_evict(&mut doc.history);
}
Some(delta)
}

/// Reapply the newest undone record: its deleted bytes go and its inserted bytes return.
pub(crate) fn redo_step(doc: &mut Document) -> Option<EditDelta> {
let counted: u64 = doc.history.redo.len() as u64;
if counted == 0 {
return None;
}
let d: EditDelta = doc.history.redo[(counted - 1) as usize].delta;
let n: u64 = doc.text.len() as u64;
if d.at > n || d.deleted_len > n - d.at {
return None;
}
let change: Change = match doc.history.redo.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => return None, };
let rem_nl: u64 = rt::bytes::count_byte((&doc.text[d.at as usize..(d.at + d.deleted_len) as usize]).as_bytes(), 10);
let ins_nl: u64 = rt::bytes::count_byte(change.inserted.as_bytes(), 10);
let rev: u64 = doc.rev + 1;
let delta: EditDelta = EditDelta { at: d.at, deleted_len: d.deleted_len, inserted_len: d.inserted_len, rev };
splice_in_place(&mut doc.text, d.at, d.at + d.deleted_len, &change.inserted);
shift_newlines(doc, rem_nl, ins_nl);
doc.rev = rev;
doc.last_delta = Some(delta);
doc.history.undo.push(change);
if shift_bytes(&mut doc.history, d, false) {
trim(&mut doc.history);
} else {
trim_evict(&mut doc.history);
}
Some(delta)
}

/// Transfers `d`'s retained byte count between `undo_bytes` and `redo_bytes` without trapping.
/// Returns `false` if `d`'s byte sum overflows `u64` or would underflow/overflow a counter (for
/// example after a direct white-box stack push), signalling the caller to recompute via `trim_evict`.
pub(crate) fn shift_bytes(h: &mut History, d: EditDelta, to_redo: bool) -> bool {
if d.deleted_len > u64::MAX - d.inserted_len {
return false;
}
let sz: u64 = d.deleted_len + d.inserted_len;
if to_redo {
if sz > h.undo_bytes || sz > u64::MAX - h.redo_bytes {
return false;
}
h.undo_bytes -= sz;
h.redo_bytes += sz;
} else {
if sz > h.redo_bytes || sz > u64::MAX - h.undo_bytes {
return false;
}
h.redo_bytes -= sz;
h.undo_bytes += sz;
}
true
}

/// Record one committed change and drop redo, or forget the history when this change alone is
/// past the byte cap or when the cap allows no entry at all.
pub(crate) fn remember(h: &mut History, change: Change) {
let d: EditDelta = change.delta;
h.redo.clear();
h.redo_bytes = 0;
if h.limit.edits == 0 || d.deleted_len > h.limit.bytes || d.inserted_len > h.limit.bytes - d.deleted_len {
h.undo.clear();
h.undo_bytes = 0;
return;
}
let size: u64 = d.deleted_len + d.inserted_len;
h.undo.push(change);
if (h.undo.len() as u64) <= h.limit.edits && h.undo_bytes <= h.limit.bytes && size <= h.limit.bytes - h.undo_bytes {
h.undo_bytes += size;
return;
}
trim_evict(h);
}

/// Evict the oldest entries until the count and the retained-byte cap both hold, returning in
/// O(1) when the cached byte counters and lengths already fit within `h.limit`. The oldest undo
/// entry goes first; a redo entry only goes when undo is already empty.
pub(crate) fn trim(h: &mut History) {
let ulen: u64 = h.undo.len() as u64;
let rlen: u64 = h.redo.len() as u64;
if ulen <= h.limit.edits && rlen <= h.limit.edits - ulen && h.undo_bytes <= h.limit.bytes && h.redo_bytes <= h.limit.bytes - h.undo_bytes {
return;
}
trim_evict(h);
}

/// Full-scan fallback for `trim`: drops the oldest entries past `h.limit` (undo before redo) and
/// recomputes exact `undo_bytes` and `redo_bytes` from the surviving stacks.
pub(crate) fn trim_evict(h: &mut History) {
let ulen: u64 = h.undo.len() as u64;
let mut rem_edits: u64 = h.limit.edits;
let mut rem_bytes: u64 = h.limit.bytes;
let drop_redo: u64 = trim_drop_count(&h.redo, &mut rem_edits, &mut rem_bytes);
h.redo_bytes = h.limit.bytes - rem_bytes;
let drop_undo: u64 = if drop_redo > 0 {
h.undo_bytes = 0;
ulen
} else {
let before_undo: u64 = rem_bytes;
let du: u64 = trim_drop_count(&h.undo, &mut rem_edits, &mut rem_bytes);
h.undo_bytes = before_undo - rem_bytes;
du
};
if drop_undo > 0 {
rt::vec_::drop_front(&mut h.undo, drop_undo);
}
if drop_redo > 0 {
rt::vec_::drop_front(&mut h.redo, drop_redo);
}
}

/// Number of oldest entries to drop from `stack` so its trailing suffix fits inside `rem_edits`
/// and `rem_bytes`, deducting each kept entry from both budgets without overflow.
pub(crate) fn trim_drop_count(stack: &Vec<Change>, rem_edits: &mut u64, rem_bytes: &mut u64) -> u64 {
let mut i: u64 = stack.len() as u64;
while i > 0 {
if *rem_edits == 0 {
return i;
}
let d: EditDelta = stack[(i - 1) as usize].delta;
if d.deleted_len > *rem_bytes || d.inserted_len > *rem_bytes - d.deleted_len {
return i;
}
*rem_edits -= 1;
*rem_bytes -= d.deleted_len + d.inserted_len;
i -= 1;
}
0
}

/// Clamp `at` to the document, then round it to an extended grapheme edge: `.Before` to the
/// last edge at or before it, `.After` to the first edge at or after it.
pub fn snap(text: &str, at: u64, edge: Edge) -> u64 {
let n: u64 = text.len() as u64;
let p: u64 = if at > n {
n
} else {
at
};
if p == 0 || p == n {
return p;
}
let prev_b: u8 = text.as_bytes()[(p - 1) as usize];
let cur_b: u8 = text.as_bytes()[p as usize];
if prev_b < 128 && cur_b < 128 && !(prev_b == 13 && cur_b == 10) {
return p;
}
let mut cb: u64 = p;
while cb > 0 && !rt::text::is_char_boundary(text, cb) {
cb -= 1;
}
let mut i: u64 = if cb == 0 {
0
} else {
rt::text::prev_grapheme(text, cb)
};
while i < p {
let next: u64 = rt::text::next_grapheme(text, i);
if next > p {
let round: u64 = match edge {
Edge::Before => i,
Edge::After => next,
};
return round;
}
i = next;
}
i
}

/// Bias-aware byte transform across one splice: offsets strictly before `delta.at` stay put,
/// offsets in `[delta.at, delta.at + delta.deleted_len]` stick to `delta.at` for `.Before` or
/// `delta.at + delta.inserted_len` for `.After`, and offsets strictly after shift by the signed
/// length delta. Growth saturates at `std.u64.MAX`; callers clamp to the post-edit text.
pub fn map_offset_biased(pos: u64, delta: EditDelta, edge: Edge) -> u64 {
if pos < delta.at {
pos
} else if pos - delta.at <= delta.deleted_len {
match edge {
Edge::Before => delta.at,
Edge::After => delta.at.saturating_add(delta.inserted_len),
}
} else if delta.inserted_len >= delta.deleted_len {
pos.saturating_add(delta.inserted_len - delta.deleted_len)
} else {
pos - (delta.deleted_len - delta.inserted_len)
}
}

/// Like `map_offset_biased`, returning `.None` when `pos` sits strictly inside the deleted span
/// `(delta.at, delta.at + delta.deleted_len)` so point markers/widgets vanish with removed text.
pub fn map_offset_tracked(pos: u64, delta: EditDelta, edge: Edge) -> Option<u64> {
if pos > delta.at && pos - delta.at < delta.deleted_len {
return None;
}
Some(map_offset_biased(pos, delta, edge))
}

/// Right-biased byte transform (`map_offset_biased(pos, delta, .After)`).
pub fn map_offset(pos: u64, delta: EditDelta) -> u64 {
map_offset_biased(pos, delta, Edge::After)
}

/// Admit `delta` only when it matches the document's latest committed delta and is exactly the
/// revision after the one the pane has seen, then remap once and snap both endpoints forward. Raw
/// lengths cannot see a cluster that fused across the seam, so the new text decides the edges.
pub fn reconcile(sel: Selection, seen: u64, doc: &Document, delta: EditDelta) -> Option<Selection> {
if delta.rev == 0 || seen != delta.rev - 1 {
return None;
}
if delta.rev != doc.rev {
return None;
}
let Some(last) = doc.last_delta else {
return None;
};
if last != delta {
return None;
}
if delta.at > doc.text.len() as u64 || delta.inserted_len > doc.text.len() as u64 - delta.at {
return None;
}
let moved: Selection = remap_selection(sel, delta);
Some(Selection { anchor: snap(&doc.text, moved.anchor, Edge::After), caret: snap(&doc.text, moved.caret, Edge::After) })
}

/// Replaces `target[start..end]` with `insert` (`start <= end <= target.len()`), appending in
/// place when `start == target.len() && end == target.len()` so tail insertions stay O(1)
/// amortized instead of copying the existing prefix.
pub(crate) fn splice_in_place(target: &mut Str, start: u64, end: u64, insert: &str) {
let len = target.len() as u64;
if start == len && end == len {
target.push_str(insert);
return;
}
let mut out: Str = Str::new();
rt::text_reserve(&mut out, len - (end - start) + insert.len() as u64);
out.push_str(&target[..start as usize]);
out.push_str(insert);
out.push_str(&target[end as usize..len as usize]);
*target = out;
}
