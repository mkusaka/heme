//! `pkg/toml/fmt.blood`.
use crate::*;

/// Maximum spaces per indentation level accepted by `format_with` and `format_bytes_with`.
pub(crate) const MAX_INDENT: u64 = 64;

pub(crate) const MAX_INDENT_COLS: u64 = (MAX_DEPTH + 1) * MAX_INDENT;

/// Formatting options for `format_with` and `format_bytes_with` (`indent` must be `<= 64`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FmtOptions {
    pub indent: u64,
    pub sort_keys: bool,
    pub spec: Spec,
}

#[inline(always)]
pub(crate) fn indent_cols(depth: u64, step: u64) -> u64 {
    let clamped: u64 = if step > MAX_INDENT { MAX_INDENT } else { step };
    let prod: u64 = depth.saturating_mul(clamped);
    if prod > MAX_INDENT_COLS {
        MAX_INDENT_COLS
    } else {
        prod
    }
}

#[inline]
pub(crate) fn write_indent(out: &mut Bytes, count: u64) {
    if count > 0 {
        out.resize((out.len() as u64 + count) as usize, b' ');
    }
}

#[inline(always)]
pub(crate) fn sp_push_bytes(w: &mut SpareWriter, src: &[u8]) -> bool {
    if w.remaining() < src.len() as u64 {
        return false;
    }
    w.push_bytes(src);
    true
}

#[inline(always)]
pub(crate) fn sp_push_byte(w: &mut SpareWriter, b: u8) -> bool {
    if w.remaining() < 1 {
        return false;
    }
    w.push(b);
    true
}

#[inline]
pub(crate) fn sp_write_indent(w: &mut SpareWriter, count: u64) -> bool {
    if count == 0 {
        return true;
    }
    if w.remaining() < count {
        return false;
    }
    w.fill(b' ', count);
    true
}

#[inline]
pub(crate) fn sp_write_comment_trimmed(w: &mut SpareWriter, s: &[u8], sp: Span) -> bool {
    let mut end: u64 = sp.end;
    while end > sp.start
        && (s[end.wrapping_sub(1) as usize] == b' ' || s[end.wrapping_sub(1) as usize] == b'\t')
    {
        end = end.wrapping_sub(1);
    }
    sp_push_bytes(w, &s[sp.start as usize..end as usize])
}

pub(crate) fn write_comment_trimmed(out: &mut Bytes, s: &[u8], sp: Span) {
    let mut end: u64 = sp.end;
    while end > sp.start && (s[(end - 1) as usize] == b' ' || s[(end - 1) as usize] == b'\t') {
        end -= 1;
    }
    rt::push_bytes(out, &s[sp.start as usize..end as usize]);
}

/// Emit a scalar span verbatim, normalizing any CRLF inside multiline strings to LF.
pub(crate) fn write_scalar_lf(out: &mut Bytes, s: &[u8], sp: Span) {
    let first_cr: u64 = rt::bytes::find_byte(s, sp.start, sp.end, b'\r');
    if first_cr >= sp.end {
        rt::push_bytes(out, &s[sp.start as usize..sp.end as usize]);
        return;
    }
    let mut seg: u64 = sp.start;
    let mut i: u64 = first_cr;
    while i < sp.end {
        if s[i as usize] == b'\r' && i + 1 < sp.end && s[(i + 1) as usize] == b'\n' {
            if i > seg {
                rt::push_bytes(out, &s[seg as usize..i as usize]);
            }
            seg = i + 1;
            i += 2;
        } else {
            let next_cr: u64 = rt::bytes::find_byte(s, i + 1, sp.end, b'\r');
            i = next_cr;
        }
    }
    if seg < sp.end {
        rt::push_bytes(out, &s[seg as usize..sp.end as usize]);
    }
}

pub(crate) fn write_cst_keys(out: &mut Bytes, s: &[u8], keys: &[KeySegment]) {
    for i in 0..keys.len() as u64 {
        if i > 0 {
            rt::push_byte(out, b'.');
        }
        let sp: Span = keys[i as usize].span;
        rt::push_bytes(out, &s[sp.start as usize..sp.end as usize]);
    }
}

pub(crate) fn trivia_has_comment(trivia: &[ArrayTrivia]) -> bool {
    for &t in trivia.iter() {
        if matches!(t, ArrayTrivia::Comment(..)) {
            return true;
        }
    }
    false
}

#[inline]
pub(crate) fn span_has_newline(s: &[u8], sp: Span) -> bool {
    rt::bytes::find_byte(s, sp.start, sp.end, b'\n') < sp.end
}

pub(crate) fn value_has_newline(s: &[u8], val: &CstValue) -> bool {
    match val {
        CstValue::Scalar(sp) => span_has_newline(s, *sp),
        CstValue::Array(arr) => array_should_multiline(s, arr),
        CstValue::InlineTable(tbl) => inline_table_has_newline(s, tbl),
    }
}

pub(crate) fn array_should_multiline(s: &[u8], arr: &CstArray) -> bool {
    if arr.items.is_empty() {
        return trivia_has_comment(&arr.trailing);
    }
    if arr.multiline {
        return true;
    }
    // Validated TOML cannot put a comment or multiline child inside a span with no '\n'.
    // Keep the recursive walk when '\n' is present so empty `[\n]` / `{\n}` still stay inline.
    if !span_has_newline(s, arr.span) {
        return false;
    }
    if trivia_has_comment(&arr.trailing) {
        return true;
    }
    for item in arr.items.iter() {
        if trivia_has_comment(&item.leading)
            || matches!(item.same_line_pre_comma, Some(_))
            || trivia_has_comment(&item.pre_comma_trivia)
            || matches!(item.inline_comment, Some(_))
            || value_has_newline(s, &item.value)
        {
            return true;
        }
    }
    false
}

pub(crate) fn inline_table_should_multiline(tbl: &CstInlineTable) -> bool {
    if tbl.entries.is_empty() {
        return trivia_has_comment(&tbl.trailing);
    }
    tbl.multiline
}

pub(crate) fn inline_table_has_newline(s: &[u8], tbl: &CstInlineTable) -> bool {
    if inline_table_should_multiline(tbl) {
        return true;
    }
    if tbl.entries.is_empty() || !span_has_newline(s, tbl.span) {
        return false;
    }
    for entry in tbl.entries.iter() {
        if value_has_newline(s, &entry.value) {
            return true;
        }
    }
    false
}

/// Emit trivia inside a multiline array or inline table, collapsing consecutive blanks and
/// suppressing leading blanks (when `!allow_leading_blank`) or trailing blanks (when `strip_trailing`).
pub(crate) fn emit_container_trivia(
    out: &mut Bytes,
    s: &[u8],
    trivia: &[ArrayTrivia],
    indent_cols: u64,
    allow_leading_blank: bool,
    strip_trailing_blank: bool,
) -> bool {
    let mut end: u64 = trivia.len() as u64;
    if strip_trailing_blank {
        while end > 0 && matches!(trivia[(end - 1) as usize], ArrayTrivia::Blank) {
            end -= 1;
        }
    }
    let mut start: u64 = 0;
    if !allow_leading_blank {
        while start < end && matches!(trivia[start as usize], ArrayTrivia::Blank) {
            start += 1;
        }
    }
    let mut prev_blank: bool = false;
    let mut emitted: bool = false;
    for i in start..end {
        match trivia[i as usize] {
            ArrayTrivia::Blank => {
                if !prev_blank {
                    rt::push_byte(out, b'\n');
                    prev_blank = true;
                    emitted = true;
                }
            }
            ArrayTrivia::Comment(sp) => {
                write_indent(out, indent_cols);
                write_comment_trimmed(out, s, sp);
                rt::push_byte(out, b'\n');
                prev_blank = false;
                emitted = true;
            }
        }
    }
    emitted
}

pub(crate) fn cmp_key_segs(a: &[KeySegment], b: &[KeySegment]) -> Ordering {
    let min_len: u64 = if a.len() < b.len() {
        a.len() as u64
    } else {
        b.len() as u64
    };
    for i in 0..min_len {
        let ord: Ordering = rt::text::cmp(&a[i as usize].name, &b[i as usize].name);
        if !matches!(ord, Ordering::Equal) {
            return ord;
        }
    }
    if a.len() < b.len() {
        Ordering::Less
    } else if a.len() > b.len() {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

pub(crate) fn cmp_addr(a: &[AddrPart], b: &[AddrPart]) -> Ordering {
    let min_len: u64 = if a.len() < b.len() {
        a.len() as u64
    } else {
        b.len() as u64
    };
    for i in 0..min_len {
        let kord: Ordering = rt::text::cmp(&a[i as usize].key, &b[i as usize].key);
        if !matches!(kord, Ordering::Equal) {
            return kord;
        }
        let ai: u64 = a[i as usize].aot_index.unwrap_or(0);
        let bi: u64 = b[i as usize].aot_index.unwrap_or(0);
        if ai < bi {
            return Ordering::Less;
        }
        if ai > bi {
            return Ordering::Greater;
        }
    }
    if a.len() < b.len() {
        Ordering::Less
    } else if a.len() > b.len() {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

pub(crate) fn fmt_post_comments_multiline(
    out: &mut Bytes,
    s: &[u8],
    same_line_pre: Option<Span>,
    pre_trivia: &[ArrayTrivia],
    inline_comment: Option<Span>,
    indent_cols: u64,
) {
    // Prefer same-line inline comment after `,`; if there was also a same-line comment before `,`,
    // keep the first inline after `,` and put any second one on its own line below.
    let first_inline: Option<Span> = match same_line_pre {
        Some(sp) => Some(sp),
        None => inline_comment,
    };
    let extra_inline: Option<Span> = match same_line_pre {
        Some(_) => inline_comment,
        None => None,
    };
    if let Some(sp) = first_inline {
        rt::push_byte(out, b' ');
        write_comment_trimmed(out, s, sp);
    }
    rt::push_byte(out, b'\n');
    let _ = emit_container_trivia(out, s, pre_trivia, indent_cols, false, true);
    if let Some(sp) = extra_inline {
        write_indent(out, indent_cols);
        write_comment_trimmed(out, s, sp);
        rt::push_byte(out, b'\n');
    }
}

pub(crate) fn fmt_array(
    out: &mut Bytes,
    s: &[u8],
    arr: &CstArray,
    depth: u64,
    opts: FmtOptions,
    has_cr: bool,
) {
    if !array_should_multiline(s, arr) {
        rt::push_byte(out, b'[');
        for i in 0..arr.items.len() as u64 {
            if i > 0 {
                rt::push_bytes(out, ", ".as_bytes());
            }
            fmt_value(out, s, &arr.items[i as usize].value, depth, opts, has_cr);
        }
        rt::push_byte(out, b']');
        return;
    }
    let child_indent: u64 = indent_cols(depth.saturating_add(1), opts.indent);
    let close_indent: u64 = indent_cols(depth, opts.indent);
    rt::push_bytes(out, "[\n".as_bytes());
    let mut had_content: bool = false;
    for i in 0..arr.items.len() as u64 {
        let _ = emit_container_trivia(
            out,
            s,
            &arr.items[i as usize].leading,
            child_indent,
            had_content,
            false,
        );
        write_indent(out, child_indent);
        fmt_value(
            out,
            s,
            &arr.items[i as usize].value,
            depth + 1,
            opts,
            has_cr,
        );
        rt::push_byte(out, b',');
        fmt_post_comments_multiline(
            out,
            s,
            arr.items[i as usize].same_line_pre_comma,
            &arr.items[i as usize].pre_comma_trivia,
            arr.items[i as usize].inline_comment,
            child_indent,
        );
        had_content = true;
    }
    let _ = emit_container_trivia(out, s, &arr.trailing, child_indent, had_content, true);
    write_indent(out, close_indent);
    rt::push_byte(out, b']');
}

pub(crate) fn sorted_inline_indices(entries: &[CstInlineEntry]) -> Vec<u64> {
    let mut order: Vec<u64> = Vec::with_capacity(entries.len());
    for i in 0..entries.len() as u64 {
        order.push_grown(i);
    }
    rt::sure(rt::vec_::sort_by(
        &mut order,
        |&a, &b| -> Result<_, std::convert::Infallible> {
            Ok(cmp_key_segs(
                &entries[a as usize].keys,
                &entries[b as usize].keys,
            ))
        },
    ));
    order
}

pub(crate) fn fmt_inline_table(
    out: &mut Bytes,
    s: &[u8],
    tbl: &CstInlineTable,
    depth: u64,
    opts: FmtOptions,
    has_cr: bool,
) {
    let n: u64 = tbl.entries.len() as u64;
    let order: Vec<u64> = if opts.sort_keys && n > 1 {
        sorted_inline_indices(&tbl.entries)
    } else {
        Vec::new()
    };
    if !inline_table_should_multiline(tbl) {
        if n == 0 {
            rt::push_bytes(out, "{}".as_bytes());
            return;
        }
        rt::push_bytes(out, "{ ".as_bytes());
        for pos in 0..n {
            if pos > 0 {
                rt::push_bytes(out, ", ".as_bytes());
            }
            let idx: u64 = if !order.is_empty() {
                order[pos as usize]
            } else {
                pos
            };
            write_cst_keys(out, s, &tbl.entries[idx as usize].keys);
            rt::push_bytes(out, " = ".as_bytes());
            fmt_value(
                out,
                s,
                &tbl.entries[idx as usize].value,
                depth,
                opts,
                has_cr,
            );
        }
        rt::push_bytes(out, " }".as_bytes());
        return;
    }
    let child_indent: u64 = indent_cols(depth.saturating_add(1), opts.indent);
    let close_indent: u64 = indent_cols(depth, opts.indent);
    rt::push_bytes(out, "{\n".as_bytes());
    let mut had_content: bool = false;
    for pos in 0..n {
        let idx: u64 = if !order.is_empty() {
            order[pos as usize]
        } else {
            pos
        };
        let _ = emit_container_trivia(
            out,
            s,
            &tbl.entries[idx as usize].leading,
            child_indent,
            had_content && !opts.sort_keys,
            false,
        );
        write_indent(out, child_indent);
        write_cst_keys(out, s, &tbl.entries[idx as usize].keys);
        rt::push_bytes(out, " = ".as_bytes());
        fmt_value(
            out,
            s,
            &tbl.entries[idx as usize].value,
            depth + 1,
            opts,
            has_cr,
        );
        rt::push_byte(out, b',');
        fmt_post_comments_multiline(
            out,
            s,
            tbl.entries[idx as usize].same_line_pre_comma,
            &tbl.entries[idx as usize].pre_comma_trivia,
            tbl.entries[idx as usize].inline_comment,
            child_indent,
        );
        had_content = true;
    }
    let _ = emit_container_trivia(out, s, &tbl.trailing, child_indent, had_content, true);
    write_indent(out, close_indent);
    rt::push_byte(out, b'}');
}

pub(crate) fn fmt_value(
    out: &mut Bytes,
    s: &[u8],
    val: &CstValue,
    depth: u64,
    opts: FmtOptions,
    has_cr: bool,
) {
    match val {
        CstValue::Scalar(sp) => {
            if has_cr {
                write_scalar_lf(out, s, *sp);
            } else {
                rt::push_bytes(out, &s[sp.start as usize..sp.end as usize]);
            }
        }
        CstValue::Array(arr) => fmt_array(out, s, arr, depth, opts, has_cr),
        CstValue::InlineTable(tbl) => fmt_inline_table(out, s, tbl, depth, opts, has_cr),
    }
}

pub(crate) fn fmt_entry(
    out: &mut Bytes,
    s: &[u8],
    entry: &CstEntry,
    opts: FmtOptions,
    has_cr: bool,
) {
    write_cst_keys(out, s, &entry.keys);
    rt::push_bytes(out, " = ".as_bytes());
    fmt_value(out, s, &entry.value, 0, opts, has_cr);
    if let Some(sp) = entry.inline_comment {
        rt::push_byte(out, b' ');
        write_comment_trimmed(out, s, sp);
    }
    rt::push_byte(out, b'\n');
}

pub(crate) fn section_has_content(sec: &CstSection) -> bool {
    if !matches!(sec.kind, HeaderKind::Root) {
        return true;
    }
    for item in sec.items.iter() {
        if !matches!(item, Item::Blank(..)) {
            return true;
        }
    }
    false
}

/// One sortable entry group: an item index of an `Item.Entry` plus any contiguous comments
/// immediately preceding it.
#[derive(Clone, Debug)]
pub(crate) struct EntryGroup {
    pub(crate) comments: Vec<Span>,
    pub(crate) item_idx: u64,
}

pub(crate) fn fmt_section_items_unsorted(
    out: &mut Bytes,
    s: &[u8],
    items: &[Item],
    opts: FmtOptions,
    has_cr: bool,
) {
    let mut start: u64 = 0;
    let mut end: u64 = items.len() as u64;
    while start < end && matches!(items[start as usize], Item::Blank(..)) {
        start += 1;
    }
    while end > start && matches!(items[(end - 1) as usize], Item::Blank(..)) {
        end -= 1;
    }
    let mut prev_blank: bool = false;
    for i in start..end {
        match &items[i as usize] {
            Item::Blank(..) => {
                if !prev_blank {
                    rt::push_byte(out, b'\n');
                    prev_blank = true;
                }
            }
            Item::Comment { text_span, .. } => {
                write_comment_trimmed(out, s, *text_span);
                rt::push_byte(out, b'\n');
                prev_blank = false;
            }
            Item::Entry(entry) => {
                fmt_entry(out, s, entry, opts, has_cr);
                prev_blank = false;
            }
        }
    }
}

pub(crate) fn fmt_section_items_sorted(
    out: &mut Bytes,
    s: &[u8],
    items: &[Item],
    opts: FmtOptions,
    has_cr: bool,
) {
    // Every blank-separated comment paragraph before the first entry stays at the top, in order.
    let mut head_paragraphs: Vec<Vec<Span>> = Vec::new();
    let mut tail_comments: Vec<Span> = Vec::new();
    let mut groups: Vec<EntryGroup> = Vec::new();
    let mut pending: Vec<Span> = Vec::new();
    let mut saw_entry: bool = false;
    for i in 0..items.len() as u64 {
        match &items[i as usize] {
            Item::Comment { text_span, .. } => pending.push_grown(*text_span),
            Item::Blank(..) => {
                if !pending.is_empty() {
                    if !saw_entry {
                        let para: Vec<Span> = pending;
                        pending = Vec::new();
                        head_paragraphs.push_grown(para);
                    } else {
                        for &sp in pending.iter() {
                            tail_comments.push_grown(sp);
                        }
                        pending.clear();
                    }
                }
            }
            Item::Entry(..) => {
                let c: Vec<Span> = pending;
                pending = Vec::new();
                groups.push_grown(EntryGroup {
                    comments: c,
                    item_idx: i,
                });
                saw_entry = true;
            }
        }
    }
    for &sp in pending.iter() {
        tail_comments.push_grown(sp);
    }
    rt::sure(rt::vec_::sort_by(
        &mut groups,
        |a: &EntryGroup, b: &EntryGroup| -> Result<_, std::convert::Infallible> {
            let Item::Entry(ea) = &items[a.item_idx as usize] else {
                return Ok(Ordering::Equal);
            };
            let Item::Entry(eb) = &items[b.item_idx as usize] else {
                return Ok(Ordering::Equal);
            };
            Ok(cmp_key_segs(&ea.keys, &eb.keys))
        },
    ));
    let mut emitted_any: bool = false;
    for para in head_paragraphs.iter() {
        if emitted_any {
            rt::push_byte(out, b'\n');
        }
        for &sp in para.iter() {
            write_comment_trimmed(out, s, sp);
            rt::push_byte(out, b'\n');
        }
        emitted_any = true;
    }
    if !groups.is_empty() {
        if emitted_any {
            rt::push_byte(out, b'\n');
        }
        for g in groups.iter() {
            for &sp in g.comments.iter() {
                write_comment_trimmed(out, s, sp);
                rt::push_byte(out, b'\n');
            }
            if let Item::Entry(entry) = &items[g.item_idx as usize] {
                fmt_entry(out, s, entry, opts, has_cr);
            }
        }
        emitted_any = true;
    }
    if !tail_comments.is_empty() {
        if emitted_any {
            rt::push_byte(out, b'\n');
        }
        for &sp in tail_comments.iter() {
            write_comment_trimmed(out, s, sp);
            rt::push_byte(out, b'\n');
        }
    }
}

pub(crate) fn fmt_section(
    out: &mut Bytes,
    s: &[u8],
    sec: &CstSection,
    opts: FmtOptions,
    has_cr: bool,
) {
    for &lc in sec.leading_comments.iter() {
        write_comment_trimmed(out, s, lc.text_span);
        rt::push_byte(out, b'\n');
    }
    match sec.kind {
        HeaderKind::Root => {}
        HeaderKind::Table => {
            rt::push_byte(out, b'[');
            write_cst_keys(out, s, &sec.header_keys);
            rt::push_byte(out, b']');
            if let Some(sp) = sec.header_inline_comment {
                rt::push_byte(out, b' ');
                write_comment_trimmed(out, s, sp);
            }
            rt::push_byte(out, b'\n');
        }
        HeaderKind::ArrayTable => {
            rt::push_bytes(out, "[[".as_bytes());
            write_cst_keys(out, s, &sec.header_keys);
            rt::push_bytes(out, "]]".as_bytes());
            if let Some(sp) = sec.header_inline_comment {
                rt::push_byte(out, b' ');
                write_comment_trimmed(out, s, sp);
            }
            rt::push_byte(out, b'\n');
        }
    }
    if opts.sort_keys {
        fmt_section_items_sorted(out, s, &sec.items, opts, has_cr);
    } else {
        fmt_section_items_unsorted(out, s, &sec.items, opts, has_cr);
    }
}

#[inline(always)]
pub(crate) fn scan_simple_scalar(s: &[u8], vi: u64) -> u64 {
    let vc: u8 = s[vi as usize];
    if vc == b'"' {
        scan_plain_str_at(s, vi)
    } else if vc == b'\'' {
        scan_plain_lit_at(s, vi)
    } else {
        cst_scan_unquoted_scalar(s, vi)
    }
}

/// Scans any already-validated quoted string starting at `at` (`"` or `'`), returning end.
#[inline(always)]
pub(crate) fn scan_quoted_any(s: &[u8], at: u64) -> u64 {
    let e: u64 = if s[at as usize] == b'"' {
        scan_plain_str_at(s, at)
    } else {
        scan_plain_lit_at(s, at)
    };
    if e > 0 {
        return e;
    }
    let mut i: u64 = at;
    cst_skip_quoted_slow(&mut i, s);
    i
}

/// Scans one tight key segment (bare or single-line quoted) starting at `at`, returning end or `0`.
#[inline(always)]
pub(crate) fn scan_key_seg_tight(s: &[u8], at: u64) -> u64 {
    if at >= s.len() as u64 {
        return 0;
    }
    let c: u8 = s[at as usize];
    if is_bare(c) {
        scan_bare_end(s, at)
    } else if c == b'"' || c == b'\'' {
        scan_quoted_any(s, at)
    } else {
        0
    }
}

/// Scans a whitespace-free bare or dotted-bare key `a.b.c` starting at `at`. Returns end or `0`.
#[inline(always)]
pub(crate) fn scan_dotted_bare_tight(s: &[u8], at: u64) -> u64 {
    let n: u64 = s.len() as u64;
    if at >= n || !is_bare(s[at as usize]) {
        return 0;
    }
    let mut i: u64 = scan_bare_end(s, at);
    while i.wrapping_add(1) < n && s[i as usize] == b'.' && is_bare(s[i.wrapping_add(1) as usize]) {
        i = scan_bare_end(s, i.wrapping_add(1));
    }
    i
}

/// Scans a bare (or tight dotted-bare when `allow_dot`) `[k]` or `[[k]]` header. Returns end or `0`.
#[inline(always)]
pub(crate) fn scan_bare_header(
    s: &[u8],
    at: u64,
    allow_dot: bool,
    is_aot: &mut bool,
    kf: &mut u64,
    kt: &mut u64,
) -> u64 {
    let n: u64 = s.len() as u64;
    *is_aot = at.wrapping_add(1) < n && s[at.wrapping_add(1) as usize] == b'[';
    let mut i: u64 = at.wrapping_add((if *is_aot { 2 } else { 1 }));
    if i < n && (s[i as usize] == b' ' || s[i as usize] == b'\t') {
        cst_skip_ws(&mut i, s);
    }
    if i >= n || !is_bare(s[i as usize]) {
        return 0;
    }
    *kf = i;
    *kt = if allow_dot {
        scan_dotted_bare_tight(s, *kf)
    } else {
        scan_bare_end(s, *kf)
    };
    i = *kt;
    if i < n && (s[i as usize] == b' ' || s[i as usize] == b'\t') {
        cst_skip_ws(&mut i, s);
    }
    let close: u64 = if *is_aot { 2 } else { 1 };
    if i.wrapping_add(close) > n
        || s[i as usize] != b']'
        || (*is_aot && s[i.wrapping_add(1) as usize] != b']')
    {
        return 0;
    }
    i.wrapping_add(close)
}

/// Scans a comment-free, flat scalar array starting at `[`. Appends item spans when `collect` is true.
#[inline]
pub(crate) fn scan_simple_array(
    s: &[u8],
    vi: u64,
    collect: bool,
    ml: &mut bool,
    out: &mut Vec<Span>,
) -> u64 {
    let n: u64 = s.len() as u64;
    let mut j: u64 = vi.wrapping_add(1);
    loop {
        let mut nls: u64 = 0;
        while j < n {
            let b: u8 = s[j as usize];
            if b == b'\n' {
                *ml = true;
                nls = nls.wrapping_add(1);
                j = j.wrapping_add(1);
            } else if b == b' ' || b == b'\t' {
                j = j.wrapping_add(1);
            } else {
                break;
            }
        }
        if j >= n || s[j as usize] == b'#' || s[j as usize] == b'[' || s[j as usize] == b'{' {
            return 0;
        }
        if s[j as usize] == b']' {
            return j.wrapping_add(1);
        }
        if collect && !out.is_empty() && nls >= 2 {
            return 0;
        }
        let ee: u64 = scan_simple_scalar(s, j);
        if ee == 0 {
            return 0;
        }
        if collect {
            out.push_grown(Span { start: j, end: ee });
        }
        j = ee;
        while j < n && (s[j as usize] == b' ' || s[j as usize] == b'\t') {
            j = j.wrapping_add(1);
        }
        if j < n && s[j as usize] == b',' {
            j = j.wrapping_add(1);
        } else if j < n && s[j as usize] == b']' {
            return j.wrapping_add(1);
        } else {
            return 0;
        }
    }
}

#[inline(always)]
pub(crate) fn sp_flush_comments(
    w: &mut SpareWriter,
    s: &[u8],
    pending: &mut Vec<Span>,
    lead_blank: bool,
) -> bool {
    if lead_blank && !sp_push_byte(w, b'\n') {
        return false;
    }
    for &sp in pending.iter() {
        if !sp_write_comment_trimmed(w, s, sp) || !sp_push_byte(w, b'\n') {
            return false;
        }
    }
    pending.clear();
    true
}

#[inline(always)]
pub(crate) fn scan_tail_eol(s: &[u8], from: u64, ic_s: &mut u64, ic_e: &mut u64) -> u64 {
    let n: u64 = s.len() as u64;
    let mut i: u64 = from;
    if i < n && (s[i as usize] == b' ' || s[i as usize] == b'\t') {
        cst_skip_ws(&mut i, s);
    }
    if i < n && s[i as usize] == b'#' {
        *ic_s = i;
        *ic_e = rt::bytes::find_byte(s, i, n, b'\n');
        i = *ic_e;
    } else {
        *ic_e = 0;
    }
    if i >= n {
        n
    } else if s[i as usize] == b'\n' {
        i.wrapping_add(1)
    } else {
        u64::MAX
    }
}

#[inline(always)]
pub(crate) fn sp_emit_inline_arr(w: &mut SpareWriter, s: &[u8], arr_s: &[Span]) -> bool {
    if !sp_push_byte(w, b'[') {
        return false;
    }
    for idx in 0..arr_s.len() as u64 {
        if (idx > 0 && !sp_push_bytes(w, b", "))
            || !sp_push_bytes(
                w,
                &s[arr_s[idx as usize].start as usize..arr_s[idx as usize].end as usize],
            )
        {
            return false;
        }
    }
    sp_push_byte(w, b']')
}

/// Emits a single-line, comment-free inline table `{ k = v, ... }` directly into `w`; returns end or `0`.
#[inline]
pub(crate) fn sp_fmt_simple_inline(
    w: &mut SpareWriter,
    s: &[u8],
    vi: u64,
    arr_s: &mut Vec<Span>,
) -> u64 {
    let (n, mut j, mut first): (u64, u64, bool) = (s.len() as u64, vi.wrapping_add(1), true);
    if j < n && (s[j as usize] == b' ' || s[j as usize] == b'\t') {
        cst_skip_ws(&mut j, s);
    }
    if j >= n || s[j as usize] == b'\n' || s[j as usize] == b'#' {
        return 0;
    }
    if s[j as usize] == b'}' {
        return if sp_push_bytes(w, b"{}") {
            j.wrapping_add(1)
        } else {
            0
        };
    }
    if !sp_push_bytes(w, b"{ ") {
        return 0;
    }
    loop {
        let ke: u64 = scan_dotted_bare_tight(s, j);
        let mut vv: u64 = ke;
        if ke == 0
            || !scan_assign_ws(&mut vv, s)
            || vv >= n
            || s[vv as usize] == b'{'
            || s[vv as usize] == b'\n'
            || s[vv as usize] == b'#'
        {
            return 0;
        }
        if (!first && !sp_push_bytes(w, b", "))
            || !sp_push_bytes(w, &s[j as usize..ke as usize])
            || !sp_push_bytes(w, b" = ")
        {
            return 0;
        }
        let ve: u64 = if s[vv as usize] == b'[' {
            let mut ml: bool = false;
            arr_s.clear();
            let ae: u64 = scan_simple_array(s, vv, true, &mut ml, arr_s);
            if ae == 0 || ml || !sp_emit_inline_arr(w, s, arr_s) {
                return 0;
            }
            ae
        } else {
            let se: u64 = scan_simple_scalar(s, vv);
            if se == 0 || !sp_push_bytes(w, &s[vv as usize..se as usize]) {
                return 0;
            }
            se
        };
        j = ve;
        if j < n && (s[j as usize] == b' ' || s[j as usize] == b'\t') {
            cst_skip_ws(&mut j, s);
        }
        if j >= n {
            return 0;
        }
        if s[j as usize] == b'}' {
            return if sp_push_bytes(w, b" }") {
                j.wrapping_add(1)
            } else {
                0
            };
        }
        if s[j as usize] != b',' {
            return 0;
        }
        j = j.wrapping_add(1);
        if j < n && (s[j as usize] == b' ' || s[j as usize] == b'\t') {
            cst_skip_ws(&mut j, s);
        }
        first = false;
    }
}

/// Zero-CST streaming formatter for already-validated LF-only unsorted TOML.
pub(crate) fn sp_fmt_stream(w: &mut SpareWriter, s: &[u8], opts: FmtOptions) -> bool {
    let n: u64 = s.len() as u64;
    let (mut at, mut emitted_sec, mut sec_body, mut blk_b, mut blk_a): (
        u64,
        bool,
        bool,
        bool,
        bool,
    ) = (0, false, false, false, false);
    let (mut pending, mut arr_s) = (Vec::new(), Vec::new());
    let (mut ic_s, mut ic_e, mut kf, mut kt, mut is_aot): (u64, u64, u64, u64, bool) =
        (0, 0, 0, 0, false);
    while at < n {
        if s[at as usize] == b' ' || s[at as usize] == b'\t' {
            cst_skip_ws(&mut at, s);
        }
        if at >= n {
            break;
        }
        let c: u8 = s[at as usize];
        if c == b'\n' {
            if !pending.is_empty() {
                blk_a = true;
            } else if sec_body {
                blk_b = true;
            }
            at = at.wrapping_add(1);
            continue;
        }
        if c == b'#' {
            let ce: u64 = rt::bytes::find_byte(s, at, n, b'\n');
            if blk_a && !pending.is_empty() {
                if !sp_flush_comments(w, s, &mut pending, blk_b && sec_body) {
                    return false;
                }
                emitted_sec = true;
                sec_body = true;
                blk_b = true;
                blk_a = false;
            }
            pending.push_grown(Span { start: at, end: ce });
            at = if ce < n { ce.wrapping_add(1) } else { n };
            continue;
        }
        if c == b'[' {
            let he: u64 = scan_bare_header(s, at, true, &mut is_aot, &mut kf, &mut kt);
            if he == 0 {
                return false;
            }
            let next: u64 = scan_tail_eol(s, he, &mut ic_s, &mut ic_e);
            if next == u64::MAX {
                return false;
            }
            at = next;
            if blk_a && !pending.is_empty() {
                if !sp_flush_comments(w, s, &mut pending, blk_b && sec_body) {
                    return false;
                }
                emitted_sec = true;
            }
            if !sp_flush_comments(w, s, &mut pending, emitted_sec) {
                return false;
            }
            let (op, cl) = if is_aot {
                (&b"[["[..], &b"]]"[..])
            } else {
                (&b"["[..], &b"]"[..])
            };
            if !sp_push_bytes(w, op)
                || !sp_push_bytes(w, &s[kf as usize..kt as usize])
                || !sp_push_bytes(w, cl)
            {
                return false;
            }
            if ic_e > 0
                && (!sp_push_byte(w, b' ')
                    || !sp_write_comment_trimmed(
                        w,
                        s,
                        Span {
                            start: ic_s,
                            end: ic_e,
                        },
                    ))
            {
                return false;
            }
            if !sp_push_byte(w, b'\n') {
                return false;
            }
            emitted_sec = true;
            sec_body = false;
            blk_b = false;
            blk_a = false;
            continue;
        }
        kf = at;
        kt = if is_bare(c) {
            scan_bare_end(s, kf)
        } else {
            scan_key_seg_tight(s, kf)
        };
        if kt == 0 {
            return false;
        }
        while kt < n && s[kt as usize] == b'.' {
            kt = scan_key_seg_tight(s, kt.wrapping_add(1));
            if kt == 0 {
                return false;
            }
        }
        let mut vi: u64 = kt;
        if !scan_assign_ws(&mut vi, s) || vi >= n {
            return false;
        }
        let (inl_mode, arr_mode, mut arr_ml): (bool, bool, bool) =
            (s[vi as usize] == b'{', s[vi as usize] == b'[', false);
        let mut ve: u64 = 0;
        if !inl_mode {
            arr_s.clear();
            if arr_mode {
                ve = scan_simple_array(s, vi, true, &mut arr_ml, &mut arr_s);
            } else {
                ve = if s[vi as usize] == b'"' || s[vi as usize] == b'\'' {
                    scan_quoted_any(s, vi)
                } else {
                    cst_scan_unquoted_scalar(s, vi)
                };
            }
            if ve == 0 {
                return false;
            }
        }
        emitted_sec = true;
        if !pending.is_empty() {
            if !sp_flush_comments(w, s, &mut pending, blk_b && sec_body) {
                return false;
            }
            sec_body = true;
            blk_b = blk_a;
            blk_a = false;
        }
        if blk_b && sec_body && !sp_push_byte(w, b'\n') {
            return false;
        }
        blk_b = false;
        sec_body = true;
        if !sp_push_bytes(w, &s[kf as usize..kt as usize]) || !sp_push_bytes(w, b" = ") {
            return false;
        }
        if inl_mode {
            ve = sp_fmt_simple_inline(w, s, vi, &mut arr_s);
            if ve == 0 {
                return false;
            }
        } else if !arr_mode {
            if !sp_push_bytes(w, &s[vi as usize..ve as usize]) {
                return false;
            }
        } else if arr_s.is_empty() {
            if !sp_push_bytes(w, b"[]") {
                return false;
            }
        } else if !arr_ml {
            if !sp_emit_inline_arr(w, s, &arr_s) {
                return false;
            }
        } else {
            if !sp_push_bytes(w, b"[\n") {
                return false;
            }
            for &sp in arr_s.iter() {
                if !sp_write_indent(w, opts.indent)
                    || !sp_push_bytes(w, &s[sp.start as usize..sp.end as usize])
                    || !sp_push_bytes(w, b",\n")
                {
                    return false;
                }
            }
            if !sp_push_byte(w, b']') {
                return false;
            }
        }
        let next: u64 = scan_tail_eol(s, ve, &mut ic_s, &mut ic_e);
        if next == u64::MAX {
            return false;
        }
        at = next;
        if ic_e > 0
            && (!sp_push_byte(w, b' ')
                || !sp_write_comment_trimmed(
                    w,
                    s,
                    Span {
                        start: ic_s,
                        end: ic_e,
                    },
                ))
        {
            return false;
        }
        if !sp_push_byte(w, b'\n') {
            return false;
        }
    }
    pending.is_empty() || sp_flush_comments(w, s, &mut pending, blk_b && sec_body)
}

/// Format TOML bytes canonically under `opts`, preserving all comments and exact scalar values.
pub fn format_bytes_with(bytes: &[u8], opts: FmtOptions) -> Result<Bytes, Error> {
    if opts.indent > MAX_INDENT {
        return Err(err_at(bytes, 0, "indent must be between 0 and 64"));
    }
    let has_cr: bool = check_bytes_with_cr(bytes, opts.spec)?;
    if !opts.sort_keys && !has_cr {
        let cap: u64 = bytes.len() as u64 * 2 + 256;
        let mut out = Bytes::with_capacity(cap as usize);
        let mut ok: bool = false;
        let _ = write_spare(&mut out, cap, |w: &mut SpareWriter| {
            ok = sp_fmt_stream(w, bytes, opts);
        });
        if ok {
            if !rt::bytes::eq(&out, bytes) {
                let mut dummy = Bytes::new();
                let _ = parse_doc_checked(
                    &out,
                    "",
                    false,
                    Focus::Skip,
                    Focus::Keep,
                    &[],
                    opts.spec,
                    &mut dummy,
                )?;
            }
            return Ok(out);
        }
    }
    let doc: CstDoc = parse_cst_bytes_validated(bytes, opts.spec, opts.sort_keys, has_cr)?;
    let nsec: u64 = doc.sections.len() as u64;
    let mut out = Bytes::with_capacity(bytes.len() + 64);
    let order: Vec<u64> = if opts.sort_keys && nsec > 2 {
        let mut rest: Vec<u64> = Vec::with_capacity((nsec - 1) as usize);
        for i in 1..nsec {
            rest.push_grown(i);
        }
        rt::sure(rt::vec_::sort_by(
            &mut rest,
            |&a, &b| -> Result<_, std::convert::Infallible> {
                Ok(cmp_addr(
                    &doc.sections[a as usize].addr,
                    &doc.sections[b as usize].addr,
                ))
            },
        ));
        rest
    } else {
        Vec::new()
    };
    let mut emitted_sec: bool = false;
    for pos in 0..nsec {
        let si: u64 = if pos > 0 && !order.is_empty() {
            order[(pos - 1) as usize]
        } else {
            pos
        };
        if !section_has_content(&doc.sections[si as usize]) {
            continue;
        }
        if emitted_sec {
            rt::push_byte(&mut out, b'\n');
        }
        fmt_section(&mut out, bytes, &doc.sections[si as usize], opts, has_cr);
        emitted_sec = true;
    }
    // Invariant gate: formatted output must always be spec-valid TOML under `opts.spec`.
    check_bytes_with(&out, opts.spec)?;
    Ok(out)
}

/// Format a TOML string canonically under `opts`.
pub fn format_with(text: &str, opts: FmtOptions) -> Result<Str, Error> {
    let out: Bytes = format_bytes_with(text.as_bytes(), opts)?;
    decode_bytes_owned(out)
}

/// Format a TOML 1.1 string canonically with default options (2-space indent, original key order).
pub fn format(text: &str) -> Result<Str, Error> {
    format_with(
        text,
        FmtOptions {
            indent: 2,
            sort_keys: false,
            spec: Spec::V1_1,
        },
    )
}
