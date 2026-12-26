//! Blood's names for the private parts of the terminal renderer (pkg/md/render_ansi.blood).
use super::*;
use crate::tests::kit::Out;

pub use super::{Cell as AnsCell, Context as AnsCtx, Intensity as AnsIntensity, Style as AnsStyle};
pub use crate::inline::Inline as InlScratch;
pub use crate::unicode::Cluster;

/// "No position" in the results of `ans_fit_bytes`.
pub const INL_NONE: usize = usize::MAX;

/// Scratch buffers of one renderer.
pub struct Scratch {
    pub inl: Inline,
    pub cell_buf: Out,
    pub cell_unesc: Out,
}

pub fn block_scratch_new() -> Scratch {
    Scratch {
        inl: Inline::new(Flavor::Document),
        cell_buf: Out::new(0),
        cell_unesc: Out::new(0),
    }
}
pub fn out_reserve(o: &mut Out, n: usize) {
    o.0.reserve(n);
}

pub fn width_of(s: &[u8]) -> usize {
    super::width_of(s)
}
pub fn fit_prefix(s: &[u8], width: usize) -> (usize, usize) {
    super::fit_prefix(s, width)
}
pub fn ans_nest_width(width: usize, step: usize) -> usize {
    nest_width(width, step)
}
/// Blood counts every attribute with `ans_enter` and `ans_leave`; here `Style` does it per tag and
/// `underlined` for links, so the pair is replayed on a depth of its own.
pub fn ans_enter(o: &mut Out, depth: &mut usize, seq: &[u8]) {
    let mut style = Style {
        italic: *depth,
        ..Style::default()
    };
    if style.open(Tag::Em).is_some() {
        o.raw(seq);
    }
    *depth = style.italic;
}
pub fn ans_leave(o: &mut Out, depth: &mut usize, seq: &[u8]) {
    let mut style = Style {
        italic: *depth,
        ..Style::default()
    };
    if style.close(Tag::Em).is_some() {
        o.raw(seq);
    }
    *depth = style.italic;
}
pub fn ans_leave_dim(o: &mut Out, attrs: AnsStyle) {
    attrs.leave_dim(&mut o.0);
}
pub fn ans_open(o: &mut Out, tag: Tag, attrs: &mut AnsStyle) {
    if let Some(seq) = attrs.open(tag) {
        o.raw(seq);
    }
}
pub fn ans_close(o: &mut Out, tag: Tag, attrs: &mut AnsStyle) {
    if let Some(seq) = attrs.close(tag) {
        o.raw(seq);
    }
}
pub fn ans_stage_open(
    o: &mut Out,
    buf: &mut [u8; 64],
    len: &mut usize,
    tag: Tag,
    attrs: &mut AnsStyle,
) {
    if let Some(seq) = attrs.open(tag) {
        stage_put(o, buf, len, seq);
    }
}
pub fn ans_stage_close(
    o: &mut Out,
    buf: &mut [u8; 64],
    len: &mut usize,
    tag: Tag,
    attrs: &mut AnsStyle,
) {
    if let Some(seq) = attrs.close(tag) {
        stage_put(o, buf, len, seq);
    }
}
/// Runs `Stage::put` on a caller's buffer.
fn stage_put(o: &mut Out, buf: &mut [u8; 64], len: &mut usize, seq: &[u8]) {
    let mut stage = Stage::<64>::new();
    stage.push(&buf[..*len]);
    stage.put(&mut o.0, seq);
    *len = stage.len();
    buf[..*len].copy_from_slice(stage.since(0));
}
pub fn ans_clean_str(s: impl AsRef<[u8]>) -> String {
    let mut o = Out::default();
    ans_push_clean(&mut o, s);
    o.finish()
}
pub fn ans_wrap_ascii_core(
    o: &mut Out,
    s: &[u8],
    width: usize,
    lead: &[u8],
    cont: &[u8],
    at_first: bool,
    has_pfx: bool,
) -> bool {
    // With prefixes the caller is `wrap_lines`; see `ans_wrap_ascii_pfx`.
    assert!(lead.is_empty() && cont.is_empty() && !at_first && !has_pfx);
    wrap_ascii_into(&mut o.0, s, width)
}
pub fn ans_ascii_end(s: impl AsRef<[u8]>, from: usize, low: u8) -> usize {
    ascii_end(s.as_ref(), from, low)
}
pub fn ans_esc_end(s: impl AsRef<[u8]>, at: usize) -> usize {
    escape_end(s.as_ref(), at)
}
pub fn ans_ctrl_at(s: impl AsRef<[u8]>, from: usize, allow_nl: bool) -> usize {
    find_unclean(s.as_ref(), from, allow_nl)
}
pub fn ans_plain_scalar_width(cp: usize) -> usize {
    plain_width(cp as u32)
}
pub fn ans_plain_scalar_at(s: impl AsRef<[u8]>, at: usize) -> (usize, usize) {
    plain_scalar(s.as_ref(), at)
}
pub fn ans_nonjoining_at(s: impl AsRef<[u8]>, at: usize) -> bool {
    starts_apart(s.as_ref(), at)
}
pub fn ans_is_plain_ascii(s: impl AsRef<[u8]>, gfm: bool, allow_nl: bool) -> bool {
    is_plain_ascii(s.as_ref(), gfm, allow_nl, allow_nl)
}
pub fn ans_is_plain_ascii_ex(
    s: impl AsRef<[u8]>,
    gfm: bool,
    allow_nl: bool,
    check_nl_ws: bool,
) -> bool {
    is_plain_ascii(s.as_ref(), gfm, allow_nl, check_nl_ws)
}
pub fn ans_advance(s: impl AsRef<[u8]>, at: usize, low: u8) -> Cluster {
    advance(s.as_ref(), at, low)
}
pub fn ans_next_cluster(s: impl AsRef<[u8]>, at: usize) -> Cluster {
    cluster_at(s.as_ref(), at)
}
pub fn ans_push_clean(o: &mut Out, s: impl AsRef<[u8]>) {
    push_clean(&mut o.0, s.as_ref());
}
/// Blood measures bytes and strings with two functions; here one serves both.
pub fn ans_width_bytes(s: impl AsRef<[u8]>) -> usize {
    super::width_of(s.as_ref())
}
pub fn ans_fit_bytes(s: impl AsRef<[u8]>, width: usize) -> (usize, usize) {
    fit_plain(s.as_ref(), width).unwrap_or((INL_NONE, 0))
}
pub fn ans_fit_prefix(s: impl AsRef<[u8]>, width: usize) -> (usize, usize) {
    super::fit_prefix(s.as_ref(), width)
}

#[expect(clippy::too_many_arguments, reason = "Blood's signature")]
pub fn ans_wrap_vec(
    s: &[u8],
    bad: usize,
    sp: usize,
    step: usize,
    i: &mut usize,
    col: &mut usize,
    space_at: &mut usize,
    space_col: &mut usize,
    have_space: &mut bool,
) -> usize {
    let mut w = Wrap::new(80);
    w.col = *col;
    let next = w.vector(s, *i, bad as u32, sp as u32, step, false);
    *i = next.unwrap_or(*i);
    (*col, *space_at, *space_col, *have_space) = (w.col, w.space, w.space_col, w.have_space);
    usize::from(next.is_some())
}
pub fn ans_wrap_ascii_into(o: &mut Out, s: impl AsRef<[u8]>, width: usize) -> bool {
    wrap_ascii_into(&mut o.0, s.as_ref(), width)
}
pub fn ans_wrap_ascii_pfx(
    o: &mut Out,
    s: impl AsRef<[u8]>,
    width: usize,
    ctx: &mut AnsCtx,
) -> bool {
    ctx.wrap_lines(&mut o.0, s.as_ref(), width)
}
#[expect(clippy::too_many_arguments, reason = "Blood's signature")]
pub fn ans_wrap_slow_tail(
    o: &mut Out,
    s: &str,
    width: usize,
    seg: &mut usize,
    col: &mut usize,
    space_at: &mut usize,
    space_col: &mut usize,
    have_space: &mut bool,
    i: &mut usize,
) {
    let mut w = Wrap {
        width,
        seg: *seg,
        col: *col,
        space: *space_at,
        space_col: *space_col,
        have_space: *have_space,
    };
    wrap_rest(&mut o.0, s.as_bytes(), &mut w, i);
    *seg = w.seg;
    (*col, *space_at, *space_col, *have_space) = (w.col, w.space, w.space_col, w.have_space);
}
pub fn ans_wrap_bytes_into(o: &mut Out, s: impl AsRef<[u8]>, width: usize) {
    wrap_clusters(&mut o.0, s.as_ref(), width);
}
/// A wrapped copy; 0 columns mean no wrapping.
pub fn ans_wrap(s: impl AsRef<[u8]>, width: usize) -> String {
    let mut out = vec![];
    if width == 0 {
        out.extend_from_slice(s.as_ref());
    } else {
        wrap_into(&mut out, s.as_ref(), width);
    }
    String::from_utf8_lossy(&out).into_owned()
}
pub fn ans_emit_rendered(
    o: &mut Out,
    s: &[u8],
    width: usize,
    open: &str,
    close: &str,
    ctx: &mut AnsCtx,
    wrap_buf: &mut Out,
) {
    let sgr = (open.as_bytes(), close.as_bytes());
    write_wrapped(&mut o.0, s, width, sgr, ctx, &mut wrap_buf.0);
}
#[expect(clippy::too_many_arguments, reason = "Blood's signature")]
pub fn ans_emit_inline(
    o: &mut Out,
    s: &[u8],
    width: usize,
    open: &str,
    close: &str,
    outer: AnsStyle,
    ctx: &mut AnsCtx,
    sc: &mut Scratch,
) {
    let mut r = Ansi::new(width);
    std::mem::swap(&mut r.styled, &mut sc.cell_buf.0);
    std::mem::swap(&mut r.wrapped, &mut sc.cell_unesc.0);
    let sgr = (open.as_bytes(), close.as_bytes(), outer);
    r.write_text(&mut o.0, s, width, sgr, ctx, &mut sc.inl);
    std::mem::swap(&mut r.styled, &mut sc.cell_buf.0);
    std::mem::swap(&mut r.wrapped, &mut sc.cell_unesc.0);
}
pub fn ans_inline_b(o: &mut Out, s: &[u8], inl: &mut InlScratch, outer: AnsStyle) {
    inline(&mut o.0, s, inl, outer);
}
pub fn ans_ctx_new() -> AnsCtx {
    Context::new()
}
pub fn ans_has_prefix(ctx: &AnsCtx) -> bool {
    ctx.has_prefix()
}
pub fn ans_write_line_pfx(o: &mut Out, ctx: &mut AnsCtx) {
    ctx.write_prefix(&mut o.0);
}
pub fn ans_push_qbar(buf: &mut Prefix) {
    buf.push_bar();
}
pub fn ans_pop_qbar(buf: &mut Prefix, len: usize, ends_dim: bool) {
    buf.pop_bar(len, ends_dim);
}
pub fn ans_apply_sgr_intensity(st: &mut AnsIntensity, code: usize) {
    st.apply(code);
}
pub fn ans_scan_intensity(s: &[u8], st: &mut AnsIntensity) {
    st.scan(s);
}
pub fn ans_restore_intensity(o: &mut Out, st: AnsIntensity) {
    st.restore(&mut o.0);
}
pub fn ans_emit_block_text(o: &mut Out, s: &[u8], open: &str, close: &str, ctx: &mut AnsCtx) {
    ctx.write_lines(&mut o.0, s, open.as_bytes(), close.as_bytes());
}
pub fn ans_capped_sum(widths: &[usize], cap: usize) -> usize {
    capped(widths, cap)
}
pub fn ans_shrink_cols(widths: &mut [usize], limit: usize) {
    shrink(widths, limit);
}
pub fn ans_record_cell(
    s: &[u8],
    span: Span,
    pool: &mut Out,
    sc: &mut Scratch,
    outer: AnsStyle,
    gfm: bool,
) -> AnsCell {
    assert_eq!(gfm, sc.inl.flavor == Flavor::Gfm);
    render_cell(
        s,
        &span,
        &mut pool.0,
        &mut sc.cell_buf.0,
        &mut sc.inl,
        outer,
    )
}
pub fn ans_pad_cell(o: &mut Out, c: AnsCell, s: &[u8], pool: &[u8], width: usize, align: Align) {
    pad_cell(&mut o.0, s, pool, c, width, align);
}
/// Pads a cell of its own instead of one in the pool.
pub fn ans_pad(o: &mut Out, cell: &str, vis: usize, width: usize, align: Align) {
    let c = Cell {
        st: 0,
        en: cell.len(),
        width: vis,
        pooled: false,
    };
    pad_cell(&mut o.0, cell.as_bytes(), b"", c, width, align);
}
pub fn ans_dashes(o: &mut Out, n: usize) {
    dashes(&mut o.0, n);
}
pub fn ans_code(o: &mut Out, text: &[u8], ctx: &mut AnsCtx) {
    code_block(&mut o.0, text, ctx);
}
pub fn ans_item(ctx: &mut AnsCtx, number: Option<usize>, task: Task) {
    let kind = number.map_or(List::Bullet, |n| List::Ordered(n as u64));
    ctx.begin_item(kind, task);
}
/// Only for events without text.
pub fn ans_leaf(
    o: &mut Out,
    event: Block,
    s: &[u8],
    heads: &[Column],
    width: usize,
    ctx: &mut AnsCtx,
    sc: &mut Scratch,
) {
    assert!(s.is_empty() && heads.is_empty());
    let b = Blocks::new(sc.inl.flavor);
    Ansi::new(width).leaf(&mut o.0, &event, &b, width, ctx, &mut sc.inl);
}
