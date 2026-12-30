//! `pkg/ui_doc/contract.blood`.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
pub anchor: u64,
pub caret: u64,
}

impl Selection {
/// Lower UTF-8 byte offset of `s`; reversed selections (`anchor > caret`) are legal.
#[inline]
pub fn start(self) -> u64 {
if self.anchor < self.caret {
self.anchor
} else {
self.caret
}
}
}

impl Selection {
/// Upper UTF-8 byte offset of `s`; reversed selections (`anchor > caret`) are legal.
#[inline]
pub fn end(self) -> u64 {
if self.anchor > self.caret {
self.anchor
} else {
self.caret
}
}
}

impl Selection {
/// Returns `true` when `s` is a collapsed caret (`anchor == caret`).
#[inline]
pub fn is_empty(self) -> bool {
self.anchor == self.caret
}
}

/// Half-open UTF-8 byte span `[start, end)` in a `Document`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByteSpan {
pub start: u64,
pub end: u64,
}

impl ByteSpan {
/// Byte length of `span` (`0` when empty or inverted).
#[inline]
pub fn len(self) -> u64 {
if self.end > self.start {
self.end - self.start
} else {
0
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
Before,
After,
}

/// Byte offsets in the pre-edit document. Reversed selections are legal.
#[derive(Clone, Debug)]
pub enum Edit {
Replace { selection: Selection, text: Str },
Undo,
Redo,
}

/// One committed splice. rev names the resulting document, including after undo/redo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditDelta {
pub at: u64,
pub deleted_len: u64,
pub inserted_len: u64,
pub rev: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct HistoryLimit {
pub edits: u64,
pub bytes: u64,
}

/// One writer. Revision zero names the initial value. Only apply changes it.
#[derive(Clone, Debug)]
pub struct Document {
pub(crate) text: Str,
pub(crate) newlines: u64,
pub(crate) rev: u64,
pub(crate) history: History,
pub(crate) last_delta: Option<EditDelta>,
pub(crate) last_caret: Option<u64>,
}

impl Document {
pub fn new(text: Str, limit: HistoryLimit) -> Document {
let newlines: u64 = rt::bytes::count_byte(text.as_bytes(), 10);
Document { text, newlines, rev: 0, history: History::new(limit), last_delta: None, last_caret: None }
}
}

impl Document {
/// Current document revision (0 for the initial text, incremented on every applied edit).
#[inline]
pub fn rev(&self) -> u64 {
self.rev
}
}

impl Document {
/// Number of undo entries currently retained after edit-count and byte-cap trimming.
#[inline]
pub fn undo_len(&self) -> u64 {
self.history.undo_len()
}
}

impl Document {
/// Number of redo entries currently retained after edit-count and byte-cap trimming.
#[inline]
pub fn redo_len(&self) -> u64 {
self.history.redo_len()
}
}

impl Document {
/// Caret UTF-8 byte offset for the latest committed edit. Returns `.None` after `Document.new`
/// (revision 0), `.Some` of the post-edit caret (end of the inserted span, snapped to `.After`)
/// after `Edit.Replace` or `Edit.Redo`, and `.Some` of the cluster-snapped pre-edit
/// `Edit.Replace.selection.caret` after `Edit.Undo`. A rejected `Document.apply` (returning
/// `.None`, such as a stale revision, out-of-bounds selection, no-op, or empty history) leaves
/// it unchanged.
#[inline]
pub fn last_caret(&self) -> Option<u64> {
self.last_caret
}
}

impl Document {
/// Current UTF-8 byte length of the document.
#[inline]
pub fn len(&self) -> u64 {
self.text.len() as u64
}
}

impl Document {
/// Number of newline-delimited lines in the committed text (at least 1).
#[inline]
pub fn line_count(&self) -> u64 {
self.newlines + 1
}
}

impl Document {
/// Appends the document's UTF-8 text into `out` without allocating a temporary copy.
pub fn push_text(&self, out: &mut Str) {
out.push_str(&self.text);
}
}

impl Document {
/// Borrows the document's committed UTF-8 text.
#[inline]
pub fn text(&self) -> &str {
&self.text
}
}

impl Document {
/// Clones the document's committed UTF-8 text.
pub fn to_str(&self) -> Str {
self.text.clone()
}
}

impl Document {
/// Reject stale bases, out-of-bounds edits, no-ops and unavailable history without
/// a write. Expand nonempty ranges outward to whole clusters; snap insertions down.
pub fn apply(&mut self, base_rev: u64, edit: &Edit) -> Option<EditDelta> {
apply_edit(self, base_rev, edit)
}
}

/// Clamp to the document, then round arbitrary bytes to an extended grapheme edge.
pub fn boundary(text: &str, at: u64, edge: Edge) -> u64 {
snap(text, at, edge)
}

/// Right-biased byte transform, preserving direction. A splice can join neighboring
/// clusters: use EditorSession.remap to publish the result against the new text.
pub fn remap_selection(sel: Selection, delta: EditDelta) -> Selection {
Selection { anchor: map_offset(sel.anchor, delta), caret: map_offset(sel.caret, delta) }
}

/// Remap a non-empty half-open `ByteSpan` across `delta`, biasing its start by `start_edge`
/// and its end by `end_edge` (e.g. `(.After, .Before)` stays exclusive and drops when the whole
/// span is replaced; `(.Before, .After)` stays inclusive and grows with edits at either edge).
/// Returns `.None` when `span` is empty/inverted or collapses to empty/inverted (including
/// `u64` saturation). A splice can join neighboring clusters: snap endpoints with `boundary`
/// against the post-edit text when grapheme alignment is required.
pub fn remap_span(span: ByteSpan, delta: EditDelta, start_edge: Edge, end_edge: Edge) -> Option<ByteSpan> {
if span.start >= span.end {
return None;
}
let lo: u64 = map_offset_biased(span.start, delta, start_edge);
let hi: u64 = map_offset_biased(span.end, delta, end_edge);
if lo < hi {
Some(ByteSpan { start: lo, end: hi })
} else {
None
}
}

/// The caller supplies its lifetime type. Panes never own a document copy.
#[derive(Clone, Copy, Debug)]
pub struct EditorSession<Key> {
pub owner: Key,
pub selection: Selection,
pub scroll_y: f32,
pub rev: u64,
}

impl<Key> EditorSession<Key> {
/// Consume the document's latest committed delta once when it is the exact revision
/// after the pane's, without writing the document or changing owner or scroll. Reject
/// gaps, stale deltas, replays and mismatched splices without moving the pane.
pub fn remap(&mut self, doc: &Document, delta: EditDelta) -> bool {
let Some(sel) = reconcile(self.selection, self.rev, doc, delta) else {
return false;
};
self.selection = sel;
self.rev = delta.rev;
true
}
}
