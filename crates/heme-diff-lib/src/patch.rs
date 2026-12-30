//! `pkg/diff/patch.blood`.
use crate::*;

/// Why a patch could not be applied: it holds no hunk, a hunk header does not parse, or a
/// context or deleted line does not match the file at the line the header named. Every `at`
/// field is the 0-based patch line index where the error occurred.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchError {
    NotAPatch,
    BadHunk(u64),
    Mismatch(u64),
    /// A second `--- ` or `diff --git ` header: one file's hunks cannot be applied to another.
    MultiFile(u64),
}
rt::shown_piece!(PatchError);
impl std::fmt::Display for PatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PatchError::NotAPatch => f.write_str("PatchError.NotAPatch"),
            PatchError::BadHunk(v0) => write!(f, "PatchError.BadHunk {{ at: {} }}", v0),
            PatchError::Mismatch(v0) => write!(f, "PatchError.Mismatch {{ at: {} }}", v0),
            PatchError::MultiFile(v0) => write!(f, "PatchError.MultiFile {{ at: {} }}", v0),
        }
    }
}

/// One parsed `@@` header: the 1-based starts and the line counts it names, so a renderer reads
/// a patch's own counts instead of scanning the same digits a second time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HunkHeader {
    pub a_start: u64,
    pub a_count: u64,
    pub b_start: u64,
    pub b_count: u64,
}
rt::shown_piece!(HunkHeader);
impl std::fmt::Display for HunkHeader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "HunkHeader {{ a_start: {}, a_count: {}, b_start: {}, b_count: {} }}",
            self.a_start, self.a_count, self.b_start, self.b_count
        )
    }
}

/// Half-open byte span `[start, end)` into the patch slice passed to [[patch_rows]].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: u64,
    pub end: u64,
}
rt::shown_piece!(Span);
impl std::fmt::Display for Span {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Span {{ start: {}, end: {} }}", self.start, self.end)
    }
}

impl Span {
    /// Byte length of `span` (`0` when `span.start >= span.end`).
    #[inline(always)]
    pub fn len(self) -> u64 {
        if self.end >= self.start {
            self.end - self.start
        } else {
            0
        }
    }
}

impl Span {
    /// Whether `span` covers zero bytes.
    #[inline(always)]
    pub fn is_empty(self) -> bool {
        self.start >= self.end
    }
}

impl Span {
    /// Borrow `data[span.start..span.end]`, returning an empty slice when out of bounds.
    #[inline(always)]
    pub fn slice(self, data: &[u8]) -> &[u8] {
        if self.start <= self.end && self.end <= data.len() as u64 {
            &data[self.start as usize..self.end as usize]
        } else {
            &data[..0]
        }
    }
}

/// Which preceding hunk row a `\ No newline at end of file` marker qualifies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoNewlineTarget {
    Context,
    Add,
    Delete,
    Unknown,
}
rt::shown_piece!(NoNewlineTarget);
impl std::fmt::Display for NoNewlineTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NoNewlineTarget::Context => f.write_str("NoNewlineTarget.Context"),
            NoNewlineTarget::Add => f.write_str("NoNewlineTarget.Add"),
            NoNewlineTarget::Delete => f.write_str("NoNewlineTarget.Delete"),
            NoNewlineTarget::Unknown => f.write_str("NoNewlineTarget.Unknown"),
        }
    }
}

/// One display-oriented row yielded by [[PatchRows]].
///
/// `raw` covers the line's exact original bytes in the input slice, including its trailing
/// `\r\n` or `\n` when present, so yielded rows partition `0..patch.len()` without gaps or
/// overlaps. `label`, `section`, and `text` omit the row's leading marker (when any) and any
/// trailing `\r\n` or `\n` (a bare `\r` without `\n` is kept).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchRow {
    /// A `--- ` or `---\t` old-file header outside an active hunk. `label` follows the 4-byte prefix.
    OldFile { label: Span, raw: Span },
    /// A `+++ ` or `+++\t` new-file header outside an active hunk. `label` follows the 4-byte prefix.
    NewFile { label: Span, raw: Span },
    /// A `@@ -A[,N] +B[,M] @@` header parsed with [[hunk_header]]. `section` holds the optional
    /// heading after the closing `@@`, skipping at most one separating space or tab.
    HunkHeader {
        header: HunkHeader,
        section: Span,
        raw: Span,
    },
    /// An unchanged hunk line (prefixed with `' '`, or a bare empty line inside a hunk).
    /// `old_line` and `new_line` are 1-based and saturate at `std.u64.MAX`.
    Context {
        old_line: u64,
        new_line: u64,
        text: Span,
        raw: Span,
    },
    /// An added hunk line (prefixed with `'+'`). `new_line` is 1-based and saturates at `std.u64.MAX`.
    Add {
        new_line: u64,
        text: Span,
        raw: Span,
    },
    /// A deleted hunk line (prefixed with `'-'`). `old_line` is 1-based and saturates at `std.u64.MAX`.
    Delete {
        old_line: u64,
        text: Span,
        raw: Span,
    },
    /// A `\ ` missing-newline marker inside a hunk or immediately following its last body line.
    NoNewline { target: NoNewlineTarget, raw: Span },
    /// Any other line outside an active hunk: `diff --git`, `index`, mode or rename lines, binary
    /// notices, preamble text, unparseable `@@` lines, or trailing lines after a completed hunk.
    Meta { text: Span, raw: Span },
}
rt::shown_piece!(PatchRow);
impl std::fmt::Display for PatchRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PatchRow::OldFile { label: v0, raw: v1 } => {
                write!(f, "PatchRow.OldFile {{ label: {}, raw: {} }}", v0, v1)
            }
            PatchRow::NewFile { label: v0, raw: v1 } => {
                write!(f, "PatchRow.NewFile {{ label: {}, raw: {} }}", v0, v1)
            }
            PatchRow::HunkHeader {
                header: v0,
                section: v1,
                raw: v2,
            } => write!(
                f,
                "PatchRow.HunkHeader {{ header: {}, section: {}, raw: {} }}",
                v0, v1, v2
            ),
            PatchRow::Context {
                old_line: v0,
                new_line: v1,
                text: v2,
                raw: v3,
            } => write!(
                f,
                "PatchRow.Context {{ old_line: {}, new_line: {}, text: {}, raw: {} }}",
                v0, v1, v2, v3
            ),
            PatchRow::Add {
                new_line: v0,
                text: v1,
                raw: v2,
            } => write!(
                f,
                "PatchRow.Add {{ new_line: {}, text: {}, raw: {} }}",
                v0, v1, v2
            ),
            PatchRow::Delete {
                old_line: v0,
                text: v1,
                raw: v2,
            } => write!(
                f,
                "PatchRow.Delete {{ old_line: {}, text: {}, raw: {} }}",
                v0, v1, v2
            ),
            PatchRow::NoNewline {
                target: v0,
                raw: v1,
            } => write!(f, "PatchRow.NoNewline {{ target: {}, raw: {} }}", v0, v1),
            PatchRow::Meta { text: v0, raw: v1 } => {
                write!(f, "PatchRow.Meta {{ text: {}, raw: {} }}", v0, v1)
            }
        }
    }
}

impl PatchRow {
    /// The full input span `raw` (including any trailing `\r\n` or `\n`) covered by `row`.
    #[inline(always)]
    pub fn raw(self) -> Span {
        match self {
            PatchRow::OldFile { raw, .. } => raw,
            PatchRow::NewFile { raw, .. } => raw,
            PatchRow::HunkHeader { raw, .. } => raw,
            PatchRow::Context { raw, .. } => raw,
            PatchRow::Add { raw, .. } => raw,
            PatchRow::Delete { raw, .. } => raw,
            PatchRow::NoNewline { raw, .. } => raw,
            PatchRow::Meta { raw, .. } => raw,
        }
    }
}

/// Zero-copy, pull-based cursor over the display rows of a unified patch (including multi-file
/// `git diff` output and arbitrary preamble text). Copy a cursor to bookmark and rewind.
///
/// The cursor borrows the caller's `[u8]` slice without copying or allocating; do not use it after
/// the underlying slice's storage is freed or mutated.
#[derive(Clone, Copy, Debug)]
pub struct PatchRows<'a> {
    pub(crate) patch: &'a [u8],
    pub(crate) at: u64,
    pub(crate) a_line: u64,
    pub(crate) b_line: u64,
    pub(crate) a_rem: u64,
    pub(crate) b_rem: u64,
    pub(crate) last_target: NoNewlineTarget,
}

/// Starts a [[PatchRows]] cursor at byte `0` of `patch`. `str` and `Bytes` coerce to `[u8]`.
#[inline(always)]
pub fn patch_rows(patch: &[u8]) -> PatchRows<'_> {
    PatchRows {
        patch,
        at: 0,
        a_line: 0,
        b_line: 0,
        a_rem: 0,
        b_rem: 0,
        last_target: NoNewlineTarget::Unknown,
    }
}

impl PatchRows<'_> {
    /// Advances `r` by one physical line and classifies it, returning `.None` at EOF and on every
    /// subsequent call. Allocates no heap memory and never traps on truncated or malformed input.
    pub fn next(&mut self) -> Option<PatchRow> {
        let d = self.patch;
        let n = d.len() as u64;
        let start = self.at;
        if start >= n {
            return None;
        }
        let nl = rt::bytes::find_byte(d, start, n, b'\n');
        let next_at = if nl < n { nl + 1 } else { n };
        let line_end = if nl > start && nl < n && d[(nl - 1) as usize] == b'\r' {
            nl - 1
        } else {
            nl
        };
        self.at = next_at;
        let raw = Span {
            start,
            end: next_at,
        };
        let a_rem = self.a_rem;
        let b_rem = self.b_rem;
        let in_hunk = a_rem > 0 || b_rem > 0;
        if (in_hunk || !matches!(self.last_target, NoNewlineTarget::Unknown))
            && is_no_newline(d, start, line_end)
        {
            let target = self.last_target;
            self.last_target = NoNewlineTarget::Unknown;
            return Some(PatchRow::NoNewline { target, raw });
        }
        if in_hunk {
            if a_rem > 0 && b_rem > 0 && (line_end == start || d[start as usize] == b' ') {
                let old_line = self.a_line;
                let new_line = self.b_line;
                self.a_line = old_line.saturating_add(1);
                self.b_line = new_line.saturating_add(1);
                self.a_rem = a_rem - 1;
                self.b_rem = b_rem - 1;
                self.last_target = NoNewlineTarget::Context;
                let text_start = if line_end == start { start } else { start + 1 };
                return Some(PatchRow::Context {
                    old_line,
                    new_line,
                    text: Span {
                        start: text_start,
                        end: line_end,
                    },
                    raw,
                });
            }
            if line_end > start {
                let tag = d[start as usize];
                if tag == b'-' && a_rem > 0 {
                    let old_line = self.a_line;
                    self.a_line = old_line.saturating_add(1);
                    self.a_rem = a_rem - 1;
                    self.last_target = NoNewlineTarget::Delete;
                    return Some(PatchRow::Delete {
                        old_line,
                        text: Span {
                            start: start + 1,
                            end: line_end,
                        },
                        raw,
                    });
                }
                if tag == b'+' && b_rem > 0 {
                    let new_line = self.b_line;
                    self.b_line = new_line.saturating_add(1);
                    self.b_rem = b_rem - 1;
                    self.last_target = NoNewlineTarget::Add;
                    return Some(PatchRow::Add {
                        new_line,
                        text: Span {
                            start: start + 1,
                            end: line_end,
                        },
                        raw,
                    });
                }
            }
            self.a_rem = 0;
            self.b_rem = 0;
        }
        self.last_target = NoNewlineTarget::Unknown;
        if line_end > start {
            let first = d[start as usize];
            if first == b'@'
                && let Some(parsed) = hunk_header_with_end(d, start, line_end)
            {
                let (header, after) = parsed;
                let sec_start = if after < line_end
                    && (d[after as usize] == b' ' || d[after as usize] == b'\t')
                {
                    after + 1
                } else {
                    after
                };
                self.a_line = header.a_start;
                self.b_line = header.b_start;
                self.a_rem = header.a_count;
                self.b_rem = header.b_count;
                return Some(PatchRow::HunkHeader {
                    header,
                    section: Span {
                        start: sec_start,
                        end: line_end,
                    },
                    raw,
                });
            }
            if first == b'-' && is_file_header(d, start, line_end) {
                return Some(PatchRow::OldFile {
                    label: Span {
                        start: start + 4,
                        end: line_end,
                    },
                    raw,
                });
            }
            if first == b'+' && is_plus_header(d, start, line_end) {
                return Some(PatchRow::NewFile {
                    label: Span {
                        start: start + 4,
                        end: line_end,
                    },
                    raw,
                });
            }
        }
        Some(PatchRow::Meta {
            text: Span {
                start,
                end: line_end,
            },
            raw,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FilePhase {
    BeforeFile,
    AfterGitHeader,
    InFile,
    InSignature,
}

/// `a` and `b` as one unified patch: `--- label_a`, `+++ label_b`, then one `@@` hunk per change
/// group. Lines are copied byte for byte, and a side whose last line has no newline gets the
/// `\ No newline at end of file` marker, so `/bin/patch` reads exactly what `diff -u` writes.
pub fn format_unified(a: &[u8], b: &[u8], label_a: &str, label_b: &str, context: u64) -> Bytes {
    format_unified_raw(a, b, label_a.as_bytes(), label_b.as_bytes(), context)
}

/// Bound the byte count without allocating hunk vectors. The old span
/// includes every context and deletion line; only insertions remain.
pub(crate) fn patch_capacity(c: &Comparison, a: &[u8], b: &[u8], context: u64) -> u64 {
    let mut size: u64 = 74; // two title delimiters and up to two EOF markers
    let mut at: u64 = 0;
    while let Some(h) = c.next(a, b, context, &mut at) {
        size += 96 + (h.a1 - h.a0) + c.left[h.a1 as usize] - c.left[h.a0 as usize];
        for i in h.from..h.to {
            let e = c.edits[i as usize];
            if matches!(e.op, EditOp::Insert) {
                size +=
                    e.b_len + c.right[(e.b_start + e.b_len) as usize] - c.right[e.b_start as usize];
            }
        }
    }
    size
}

/// Exact label bytes, including labels not representable as UTF-8. Labels containing `\n` or `\r`
/// are C-quoted by [[push_title]] so they stay on a single header line.
pub fn format_unified_raw(
    a: &[u8],
    b: &[u8],
    label_a: &[u8],
    label_b: &[u8],
    context: u64,
) -> Bytes {
    let margin = context_gap(context);
    let w = if a.len() == b.len() {
        let raw_pref = rt::bytes::common_prefix_len(a, b);
        if raw_pref == a.len() as u64 {
            return Bytes::with_capacity(0);
        }
        window_from_raw(a, b, raw_pref, margin)
    } else {
        let (raw_pref, pref_lines) = common_prefix_with_lines(a, b);
        window_from_prefix(a, b, raw_pref, pref_lines, margin)
    };
    let wa = &a[w.start as usize..w.a_end as usize];
    let wb = &b[w.start as usize..w.b_end as usize];
    let base = w.base;
    let c = compare_pretrimmed(
        wa,
        wb,
        Options {
            space: Space::Exact,
            ignore_case: false,
            ignore_blank: false,
            algorithm: Algorithm::Standard,
        },
        w,
        context,
    );
    let mut out = Bytes::with_capacity(
        (label_a.len() as u64 + label_b.len() as u64 + patch_capacity(&c, wa, wb, context))
            as usize,
    );
    push_title(&mut out, "--- ", label_a, false);
    push_title(&mut out, "+++ ", label_b, false);
    let mut at: u64 = 0;
    while let Some(h) = c.next(wa, wb, context, &mut at) {
        let mut w = Unified {
            step: 0,
            rows: Rows {
                done: 0,
                offset: 0,
                column: 0,
            },
        };
        let _ = w.push(
            &mut out,
            wa,
            wb,
            &c,
            h,
            base,
            Presentation {
                color: false,
                expand_tabs: false,
                initial_tab: false,
                suppress_blank_empty: false,
            },
            u64::MAX,
        );
    }
    out
}

/// Maximum `base.len() + patch.len()` written through one pre-sized `SpareWriter` pass.
pub(crate) const APPLY_SPARE_LIMIT: u64 = 67_108_864;

/// Monomorphized output target sharing [[apply_unified_into]] between the pre-sized
/// [[std.bytes.SpareWriter]] buffer and the growing [[std.bytes.Bytes]] buffer.
pub trait PatchSink {
    fn patch_push(&mut self, src: &[u8]);
    fn patch_tail(&mut self, src: &[u8]);
}

impl PatchSink for SpareWriter {
    #[inline(always)]
    fn patch_push(&mut self, src: &[u8]) {
        spare_push_bytes_fast(self, src);
    }
    #[inline(always)]
    fn patch_tail(&mut self, src: &[u8]) {
        self.push_bytes(src);
    }
}

impl PatchSink for Bytes {
    #[inline(always)]
    fn patch_push(&mut self, src: &[u8]) {
        rt::push_bytes(self, src);
    }
    #[inline(always)]
    fn patch_tail(&mut self, src: &[u8]) {
        rt::push_bytes(self, src);
    }
}

/// Shared hunk walker and validator feeding either output sink identically.
pub(crate) fn apply_unified_into<S: PatchSink>(
    sink: &mut S,
    base: &[u8],
    patch: &[u8],
    ps: &[u64],
) -> Result<(), PatchError> {
    let p_len = (ps.len() as u64).wrapping_sub(1);
    let mut bi: u64 = 0;
    let mut b_pos: u64 = 0;
    let mut at: u64 = 0;
    let mut applied: u64 = 0;
    let mut phase = FilePhase::BeforeFile;
    let mut ended_no_nl = false;
    let mut ended_at: u64 = 0;
    while at < p_len {
        let start = ps[at as usize];
        let end = ps[at.wrapping_add(1) as usize];
        let first_b = if start < end {
            patch[start as usize]
        } else {
            0
        };
        if first_b == b'd' && has_prefix(patch, start, end, b"diff --git ") {
            match phase {
                FilePhase::BeforeFile => {
                    phase = FilePhase::AfterGitHeader;
                }
                FilePhase::AfterGitHeader | FilePhase::InFile | FilePhase::InSignature => {
                    return Err(PatchError::MultiFile(at));
                }
            }
            at = at.wrapping_add(1);
        } else if first_b == b'-' && is_file_header(patch, start, end) {
            match phase {
                FilePhase::BeforeFile | FilePhase::AfterGitHeader => {
                    phase = FilePhase::InFile;
                }
                FilePhase::InFile | FilePhase::InSignature => {
                    return Err(PatchError::MultiFile(at));
                }
            }
            at = at.wrapping_add(1);
        } else if first_b == b'-'
            && applied > 0
            && matches!(phase, FilePhase::InFile)
            && is_mail_signature(patch, start, end)
        {
            phase = FilePhase::InSignature;
            at = at.wrapping_add(1);
        } else if first_b == b'@'
            && end.wrapping_sub(start) >= 2
            && patch[start.wrapping_add(1) as usize] == b'@'
        {
            if matches!(phase, FilePhase::InSignature) {
                return Err(PatchError::BadHunk(at));
            }
            let h = parse_hunk(patch, start, end, at)?;
            if (h.a_count > 0 && h.a_start == 0) || (h.b_count > 0 && h.b_start == 0) {
                return Err(PatchError::BadHunk(at));
            }
            let target = if h.a_count == 0 {
                h.a_start
            } else {
                h.a_start.wrapping_sub(1)
            };
            if target < bi {
                return Err(PatchError::BadHunk(at));
            }
            if bi < target {
                let want = target.wrapping_sub(bi);
                let (next_pos, moved) = advance_lines_lazy(base, b_pos, want);
                if moved < want {
                    return Err(PatchError::Mismatch(at));
                }
                if ended_no_nl {
                    return Err(PatchError::BadHunk(at));
                }
                sink.patch_push(&base[b_pos as usize..next_pos as usize]);
                if next_pos > b_pos && base[next_pos.wrapping_sub(1) as usize] != b'\n' {
                    ended_no_nl = true;
                    ended_at = at;
                }
                b_pos = next_pos;
                bi = target;
            }
            at = at.wrapping_add(1);
            let mut seen: u64 = 0;
            let mut made: u64 = 0;
            while at < p_len {
                let s = ps[at as usize];
                let e = ps[at.wrapping_add(1) as usize];
                let raw_tag = patch[s as usize];
                let blank = raw_tag == b'\n'
                    || (raw_tag == b'\r'
                        && e.wrapping_sub(s) == 2
                        && patch[s.wrapping_add(1) as usize] == b'\n');
                if blank && seen == h.a_count && made == h.b_count {
                    break;
                }
                let tag = if blank { b' ' } else { raw_tag };
                let text = if blank { s } else { s.wrapping_add(1) };
                if seen == h.a_count && made == h.b_count && raw_tag == b'-' {
                    if is_mail_signature(patch, s, e) {
                        break;
                    }
                    if is_file_header(patch, s, e)
                        && at.wrapping_add(1) < p_len
                        && is_plus_header(
                            patch,
                            ps[at.wrapping_add(1) as usize],
                            ps[at.wrapping_add(2) as usize],
                        )
                    {
                        break;
                    }
                }
                if tag == b' ' || tag == b'-' || tag == b'+' {
                    if e <= text || patch[e.wrapping_sub(1) as usize] != b'\n' {
                        return Err(PatchError::BadHunk(at));
                    }
                    let mut body = e;
                    let mut next = at.wrapping_add(1);
                    let mut has_no_nl = false;
                    if next < p_len
                        && patch[ps[next as usize] as usize] == b'\\'
                        && is_no_newline(
                            patch,
                            ps[next as usize],
                            ps[next.wrapping_add(1) as usize],
                        )
                    {
                        if blank {
                            return Err(PatchError::BadHunk(at));
                        }
                        body = body.wrapping_sub(1);
                        next = next.wrapping_add(1);
                        has_no_nl = true;
                    }
                    if tag == b' ' {
                        if ended_no_nl || seen == h.a_count || made == h.b_count {
                            return Err(PatchError::BadHunk(at));
                        }
                        let line_end = context_line(base, b_pos, patch, text, body, at)?;
                        sink.patch_push(&base[b_pos as usize..line_end as usize]);
                        b_pos = line_end;
                        bi = bi.wrapping_add(1);
                        seen = seen.wrapping_add(1);
                        made = made.wrapping_add(1);
                        if has_no_nl {
                            ended_no_nl = true;
                            ended_at = at;
                        }
                    } else if tag == b'-' {
                        if seen == h.a_count {
                            return Err(PatchError::BadHunk(at));
                        }
                        b_pos = context_line(base, b_pos, patch, s.wrapping_add(1), body, at)?;
                        bi = bi.wrapping_add(1);
                        seen = seen.wrapping_add(1);
                    } else {
                        if ended_no_nl || made == h.b_count {
                            return Err(PatchError::BadHunk(at));
                        }
                        sink.patch_push(&patch[s.wrapping_add(1) as usize..body as usize]);
                        made = made.wrapping_add(1);
                        if has_no_nl {
                            ended_no_nl = true;
                            ended_at = at;
                        }
                    }
                    at = next;
                } else {
                    break;
                }
            }
            if seen != h.a_count || made != h.b_count {
                return Err(PatchError::BadHunk(at));
            }
            phase = FilePhase::InFile;
            applied = applied.wrapping_add(1);
        } else {
            at = at.wrapping_add(1);
        }
    }
    if applied == 0 {
        return Err(PatchError::NotAPatch);
    }
    if b_pos < base.len() as u64 {
        if ended_no_nl {
            return Err(PatchError::BadHunk(ended_at));
        }
        sink.patch_tail(&base[b_pos as usize..base.len()]);
    };
    Ok(())
}

pub(crate) fn apply_unified_spare(
    sw: &mut SpareWriter,
    base: &[u8],
    patch: &[u8],
    ps: &[u64],
) -> Result<(), PatchError> {
    apply_unified_into::<SpareWriter>(sw, base, patch, ps)
}

pub(crate) fn apply_unified_with_limit(
    base: &[u8],
    patch: &[u8],
    spare_limit: u64,
) -> Result<Bytes, PatchError> {
    let ps_vec = split_starts(patch);
    let ps = &ps_vec[..];
    let fits_spare = (base.len() as u64) <= u64::MAX - patch.len() as u64
        && (base.len() as u64 + patch.len() as u64) <= spare_limit;
    let max_out: u64 = if fits_spare {
        base.len() as u64 + patch.len() as u64
    } else if base.len() as u64 > u64::MAX - 4096 {
        base.len() as u64
    } else {
        base.len() as u64 + 4096
    };
    let mut out = Bytes::with_capacity(max_out as usize);
    if fits_spare {
        let mut err: Option<PatchError> = None;
        let _ = rt::sure(rt::write_spare_or(
            &mut out,
            max_out,
            |sw: &mut SpareWriter| -> Result<_, std::convert::Infallible> {
                {
                    if let Err(e) = apply_unified_spare(sw, base, patch, ps) {
                        err = Some(e);
                    };
                    Ok(())
                }
            },
        ));
        if let Some(e) = err {
            return Err(e);
        }
        return Ok(out);
    }
    apply_unified_into::<Bytes>(&mut out, base, patch, ps)?;
    Ok(out)
}

/// Rebuilds `base` with `patch` applied. Every context and deleted line is compared byte for byte
/// against the line the header names, so a patch that does not fit its file is refused by name
/// rather than producing a file that is silently wrong.
pub fn apply_unified(base: &[u8], patch: &[u8]) -> Result<Bytes, PatchError> {
    apply_unified_with_limit(base, patch, APPLY_SPARE_LIMIT)
}

#[inline(always)]
pub(crate) fn has_prefix(d: &[u8], start: u64, end: u64, prefix: &[u8]) -> bool {
    end.wrapping_sub(start) >= prefix.len() as u64
        && bytes_eq_inline(
            &d[start as usize..start.wrapping_add(prefix.len() as u64) as usize],
            prefix,
        )
}

/// Whether `d[start..end]` is the RFC 3676 / `git format-patch` signature separator (`-- `).
#[inline(always)]
pub(crate) fn is_mail_signature(d: &[u8], start: u64, end: u64) -> bool {
    let body = if end > start && d[end.wrapping_sub(1) as usize] == b'\n' {
        end.wrapping_sub(1)
    } else {
        end
    };
    let trimmed = if body < end && body > start && d[body.wrapping_sub(1) as usize] == b'\r' {
        body.wrapping_sub(1)
    } else {
        body
    };
    trimmed.wrapping_sub(start) == 3
        && d[start as usize] == b'-'
        && d[start.wrapping_add(1) as usize] == b'-'
        && d[start.wrapping_add(2) as usize] == b' '
}

/// Whether `d[start..end]` is the `--- label` (space or tab) line that opens a file section.
#[inline(always)]
pub(crate) fn is_file_header(d: &[u8], start: u64, end: u64) -> bool {
    end.wrapping_sub(start) >= 4
        && d[start as usize] == b'-'
        && d[start.wrapping_add(1) as usize] == b'-'
        && d[start.wrapping_add(2) as usize] == b'-'
        && (d[start.wrapping_add(3) as usize] == b' ' || d[start.wrapping_add(3) as usize] == b'\t')
}

/// Whether `d[start..end]` is the `+++ label` (space or tab) line paired with a `---` header.
#[inline(always)]
pub(crate) fn is_plus_header(d: &[u8], start: u64, end: u64) -> bool {
    end.wrapping_sub(start) >= 4
        && d[start as usize] == b'+'
        && d[start.wrapping_add(1) as usize] == b'+'
        && d[start.wrapping_add(2) as usize] == b'+'
        && (d[start.wrapping_add(3) as usize] == b' ' || d[start.wrapping_add(3) as usize] == b'\t')
}

/// Locale-safe check for `\ No newline at end of file` (GNU `patch` checks the `\ ` prefix).
#[inline(always)]
pub(crate) fn is_no_newline(d: &[u8], start: u64, end: u64) -> bool {
    end.wrapping_sub(start) >= 2
        && d[start as usize] == b'\\'
        && d[start.wrapping_add(1) as usize] == b' '
}

/// The base line at `b_pos` must be exactly `d[from..to]`, the patch line's bytes without its tag.
#[inline(always)]
pub(crate) fn context_line(
    base: &[u8],
    b_pos: u64,
    d: &[u8],
    from: u64,
    to: u64,
    at: u64,
) -> Result<u64, PatchError> {
    if b_pos >= base.len() as u64 {
        return Err(PatchError::Mismatch(at));
    }
    let want = to.wrapping_sub(from);
    if (base.len() as u64).wrapping_sub(b_pos) < want {
        return Err(PatchError::Mismatch(at));
    }
    let end = b_pos.wrapping_add(want);
    if (want == 0 || d[to.wrapping_sub(1) as usize] != b'\n') && end != base.len() as u64 {
        return Err(PatchError::Mismatch(at));
    }
    if !bytes_eq_inline(
        &base[b_pos as usize..end as usize],
        &d[from as usize..to as usize],
    ) {
        return Err(PatchError::Mismatch(at));
    }
    Ok(end)
}

/// Shared `@@ -A[,N] +B[,M] @@` parser returning the header and the offset immediately after `@@`.
pub(crate) fn hunk_header_with_end(d: &[u8], start: u64, end: u64) -> Option<(HunkHeader, u64)> {
    if end < start
        || end - start < 2
        || d[start as usize] != b'@'
        || d[(start + 1) as usize] != b'@'
    {
        return None;
    }
    let mut at = start + 2;
    let spaces_a = at;
    while at < end && d[at as usize] == b' ' {
        at += 1;
    }
    if at == spaces_a || at >= end || d[at as usize] != b'-' {
        return None;
    }
    at += 1;
    let (a_start, after_a) = match hunk_u64(d, at, end) {
        Some(value) => value,
        None => return None,
    };
    at = after_a;
    let mut a_count: u64 = 1;
    if at < end && d[at as usize] == b',' {
        at += 1;
        let (count, after_count) = match hunk_u64(d, at, end) {
            Some(value) => value,
            None => return None,
        };
        a_count = count;
        at = after_count;
    }
    let spaces_b = at;
    while at < end && d[at as usize] == b' ' {
        at += 1;
    }
    if at == spaces_b || at >= end || d[at as usize] != b'+' {
        return None;
    }
    at += 1;
    let (b_start, after_b) = match hunk_u64(d, at, end) {
        Some(value) => value,
        None => return None,
    };
    at = after_b;
    let mut b_count: u64 = 1;
    if at < end && d[at as usize] == b',' {
        at += 1;
        let (count, after_count) = match hunk_u64(d, at, end) {
            Some(value) => value,
            None => return None,
        };
        b_count = count;
        at = after_count;
    }
    let spaces_end = at;
    while at < end && d[at as usize] == b' ' {
        at += 1;
    }
    if at == spaces_end || !has_prefix(d, at, end, b"@@") {
        return None;
    }
    let after = at + 2;
    if after < end
        && d[after as usize] != b' '
        && d[after as usize] != b'\t'
        && d[after as usize] != b'\n'
        && d[after as usize] != b'\r'
    {
        return None;
    }
    if (a_count > 0 && a_start == 0) || (b_count > 0 && b_start == 0) {
        return None;
    }
    Some((
        HunkHeader {
            a_start,
            a_count,
            b_start,
            b_count,
        },
        after,
    ))
}

/// The `@@ -A[,N] +B[,M] @@` header on the one line `d[start..end]`, or `.None` when that line
/// is not a hunk header. `apply_unified` refuses such a line by name, while a renderer (a pager
/// coloring a patch it did not make) reads the counts the patch already carries. When a count is
/// `0`, its start is the line before, which can be `0` (`@@ -0,0 +1 @@`), so check the count before
/// you subtract 1.
pub fn hunk_header(d: &[u8], start: u64, end: u64) -> Option<HunkHeader> {
    match hunk_header_with_end(d, start, end) {
        Some(parsed) => {
            let (header, _) = parsed;
            Some(header)
        }
        None => None,
    }
}

/// A decimal number at `at` and the offset just past it, or `.None` when no digit is there or the
/// run passes eighteen digits (past any file).
#[inline(always)]
pub(crate) fn hunk_u64(d: &[u8], at: u64, end: u64) -> Option<(u64, u64)> {
    let from = at;
    let mut i = at;
    let mut v: u64 = 0;
    while i < end && d[i as usize] >= b'0' && d[i as usize] <= b'9' {
        if i.wrapping_sub(from) >= 18 {
            return None;
        }
        v = v
            .wrapping_mul(10)
            .wrapping_add(d[i as usize].wrapping_sub(b'0') as u64);
        i = i.wrapping_add(1);
    }
    if i == from {
        return None;
    }
    Some((v, i))
}

/// `@@ -A[,N] +B[,M] @@`: the first two numbers of each side, defaulting a missing count to one.
pub(crate) fn parse_hunk(
    d: &[u8],
    start: u64,
    end: u64,
    line: u64,
) -> Result<HunkHeader, PatchError> {
    match hunk_header(d, start, end) {
        Some(h) => Ok(h),
        None => Err(PatchError::BadHunk(line)),
    }
}
