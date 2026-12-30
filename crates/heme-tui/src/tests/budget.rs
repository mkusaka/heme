//! `pkg/tui/budget_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_harness::*;
#[allow(unused_imports)]
use crate::tests_input_widget::*;
#[allow(unused_imports)]
use crate::tests_link::*;
#[allow(unused_imports)]
use crate::tests_paint::*;
#[allow(unused_imports)]
use crate::tests_r10::*;
#[allow(unused_imports)]
use crate::tests_r11::*;
#[allow(unused_imports)]
use crate::tests_runtime::*;
#[allow(unused_imports)]
use crate::tests_spine::*;
#[allow(unused_imports)]
use crate::tests_table::*;
#[allow(unused_imports)]
use crate::tests_vlist::*;
#[allow(unused_imports)]
use crate::tests_widgets::*;

pub(crate) fn budget_color_and_id() -> u64 {
let _budget = AllocBudget::new(0);
let d = heme_ui_tokens::PackedColor::default();
let r = heme_ui_tokens::PackedColor::from_raw(d.raw());
let rgb = heme_ui_tokens::PackedColor::rgb(10, 20, 30);
let hx = heme_ui_tokens::PackedColor::hex(0x112233);
let pal = heme_ui_tokens::PackedColor::palette(42);
let an = heme_ui_tokens::PackedColor::ansi(3);
let tinted = heme_ui_tokens::PackedColor::tint(rgb, hx, 128);
let _tc = heme_terminal::unpack_color(tinted.raw());
let _ts = to_term_style(pal, an, 1);
let root = Id::root();
let none = Id::none();
let ch = root.child("panel");
let ix = ch.index(7);
let au = auto_id(ch, 0);
let acc = r.raw() as u64 ^ tinted.raw() as u64 ^ ix.bits ^ au.bits;
let f0: u64 = if d.is_default() {
1
} else {
0
};
let f1: u64 = if none.is_none() {
1
} else {
0
};
acc.wrapping_add(f0).wrapping_add(f1)
}

pub(crate) fn budget_style_and_input() -> u64 {
let _budget = AllocBudget::new(0);
let b: Border = Border::Rounded;
let _tb = b.to_term();
let bi = b.insets();
let part: u64 = if b.is_partial() {
1
} else {
0
};
let _s0 = Sizing::hug();
let _s1 = Sizing::fixed(12);
let _s2 = Sizing::fill();
let _s3 = Sizing::fill_weight(2);
let _s4 = Sizing::percent(50);
let i0 = Insets::zero();
let i1 = Insets::all(1);
let i2 = Insets::xy(2, 3);
let i3 = Insets::x(4);
let i4 = Insets::y(5);
let st0 = Style::plain();
let st1 = Style::from_pen(InkPen { foreground: heme_ui_tokens::PackedColor::ansi(2), attributes: 1 });
let to = st1.to_text();
let st2 = to.to_style();
let bx0 = Box::fill();
let bx1 = Box::hug();
let bx2 = Box::fixed(10, 4);
let bx3 = Box::row(2);
let sc = bx0.to_scroll();
let ov = bx1.to_overlay();
let _bx4 = sc.to_box();
let _bx5 = ov.to_box();
let a_st = st0.resolved_attributes() + st2.resolved_attributes();
let a_to = to.resolved_attributes();
let a_btn = (ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }).resolved_attributes();
let a_in = (InputOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false }).resolved_attributes();
let a_ti = (TextInputOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false }).resolved_attributes();
part + bi.top as u64 + i0.top as u64 + i1.left as u64 + i2.right as u64 + i3.left as u64 + i4.bottom as u64 + bx2.gap as u64 + bx3.gap as u64 + a_st as u64 + a_to as u64 + a_btn as u64 + a_in as u64 + a_ti as u64
}

pub(crate) fn budget_engine_pure() -> u64 {
let _budget = AllocBudget::new(0);
let (s, e) = line_bounds("alpha\nbeta", 0, 10);
let lc = lower_ascii(b'Z' as u32);
let bc = pack_border(Border::Single);
let _ub = unpack_border(bc);
let al = pack_align_enum(Align::Center, Justify::SpaceBetween);
let an = pack_anchor(Anchor::TopRight);
let ins = pack_insets(Insets::all(1));
let ts = TuiStyle { fg: 0, bg: 0, attr: 0, border: bc, gap: 1, align: al, flags: 0 };
let ca = ts.cross_align();
let ju = ts.justify();
let _cut = ts.cut();
let _bk = border_kind(bc);
let bp: u64 = if border_is_partial(bc) {
1
} else {
0
};
let (bt, br, bb, bl) = border_insets(bc);
let _rts = raw_to_term_style(0, 0, 0);
let m = id_mix(1, 2);
let st = id_step(m, 3);
let mut sc = PaintScratch::new();
sc.clear();
s + e + lc as u64 + an as u64 + ins as u64 + ca as u64 + ju as u64 + bp + bt as u64 + br as u64 + bb as u64 + bl as u64 + (st & 0xff)
}

pub(crate) fn budget_slab_clear(d: &mut Decl, l: &mut Laid) {
let _budget = AllocBudget::new(0);
d.clear();
l.clear();
// Also exercise the probe_gen wraparound branch of laid_reset_probe_memo.
l.probe_gen = 0xffff_ffff;
l.clear();
}

pub(crate) fn budget_view_static(v: &mut View<u8>, tok: IdScope, g: Group) -> u64 {
let _budget = AllocBudget::new(0);
let th = v.theme();
let _cd = v.color_depth();
v.pop_scope(tok);
v.end(g);
require_lifo(1, 1);
require_frame_gen(1, 1);
require_scope_depth(2, 1);
require_closed(0, NO_NODE);
require_rich_ok(true);
let _auto = next_auto_id(v);
th.base.raw() as u64
}

pub(crate) fn budget_view_runtime(v: &mut View<u8>, theme: &Theme) {
let _budget = AllocBudget::new(0);
// Exercises file-private Group.open, IdScope.open, and RichGroup.{open,close} on warmed buffers.
let g = v.open_box(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false });
let gf = v.open_box(Box { focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false });
v.end(gf);
let gh = v.open_row(Box { hover_background: heme_ui_tokens::PackedColor::hex(0x405060), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false });
v.end(gh);
let gk = v.open_box_keyed("kb", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false });
v.end(gk);
let tok = v.push_key("k");
v.pop_scope(tok);
let itok = v.push_index(0);
v.pop_scope(itok);
let rg = v.open_rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.end_rich(rg);
v.end(g);
v.reset(80, 24, 3, Id::none(), Id::none(), theme);
}

pub(crate) fn budget_vlist_static(l: &VList, bit: &Vec<i64>) -> i64 {
let _budget = AllocBudget::new(0);
let lb = lowbit(12);
let p2 = pow2_at_least(17);
let cl = rt::clamp(50i64, 0i64, 10i64);
let vh = clamp_viewport_h(20);
let mo = max_offset(100, vh);
let bp = bit_prefix(bit, 2);
let eo = effective_offset(l, vh);
let sk = l.seek(5);
let sr = seek_raw(l, 5);
let vr = l.visible_range(vh, 2);
let ft: i64 = if l.is_following_tail() {
1
} else {
0
};
lb as i64 + p2 as i64 + cl + mo + bp + eo + l.len() as i64 + l.total_rows() + l.offset() + l.height(0) + l.top(0) + sk.top + sr.top + vr.first_y + ft
}

pub(crate) fn budget_vlist_runtime(l: &mut VList, bit: &mut Vec<i64>) -> bool {
let _budget = AllocBudget::new(0);
bit_add(bit, 4, 0, 3);
let changed = l.set_height(0, 7);
rebuild_bit(l);
// 10 items at lo=4 -> new_lo=3 (shift left); after truncate(2), new_lo=7 (shift right).
recenter(l);
let popped = l.pop();
l.truncate(2);
recenter(l);
l.clear();
changed && popped
}

#[test]
fn color_id_style_input_and_pure_engine_helpers_allocate_zero_heap_bytes() {
rt::testing::check(|| {
assert!(budget_color_and_id() > 0);
assert!(budget_style_and_input() > 0);
assert!(budget_engine_pure() > 0);
Ok(())
});
}

#[test]
fn slab_clears_view_token_closes_and_warm_view_reset_allocate_zero_heap_bytes() {
rt::testing::check(|| {
let mut d = Decl::new(8);
let mut l = Laid::new(8);
l.probe_gens.push(1);
l.probe_gens.push(2);
budget_slab_clear(&mut d, &mut l);
assert_eq!(l.probe_gen, 1);
let theme = Theme::dark(ColorDepth::Truecolor);
let mut v = View::<u8>::new(8, 80, 24, &theme);
// Warm one frame first so View.reset reuses its retained buffers.
v.reset(80, 24, 1, Id::none(), Id::none(), &theme);
let g = v.open_box(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false });
let tok = v.push_key("k");
assert_eq!(budget_view_static(&mut v, tok, g), theme.base.raw() as u64);
// Warm the rich-text buffers before checking zero-alloc reuse.
let rg = v.open_rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.end_rich(rg);
v.reset(80, 24, 2, Id::none(), Id::none(), &theme);
budget_view_runtime(&mut v, &theme);
Ok(())
});
}

#[test]
fn vlist_queries_and_in_place_mutations_allocate_zero_heap_bytes() {
rt::testing::check(|| {
let mut l = VList::new(16);
for i in 0u64..10 {
assert!(l.push((i + 1) as i64));
}
let mut bit: Vec<i64> = vec![0; 5];
assert!(budget_vlist_static(&l, &bit) > 0);
assert!(budget_vlist_runtime(&mut l, &mut bit));
assert_eq!(l.len(), 0);
Ok(())
});
}
