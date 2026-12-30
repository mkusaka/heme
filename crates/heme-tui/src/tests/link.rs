//! `pkg/tui/link_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_budget::*;
#[allow(unused_imports)]
use crate::tests_harness::*;
#[allow(unused_imports)]
use crate::tests_input_widget::*;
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

pub(crate) fn link_at(g: &heme_terminal::Grid, col: u64, row: u64) -> u64 {
if col >= g.cols || row >= g.rows {
return 0;
}
heme_terminal::cell_link(heme_terminal::cell(g, col, row).a)
}

pub(crate) fn link_paint_warm(d: &Decl, l: &Laid, pal: &Theme, g: &mut heme_terminal::Grid) {
let _budget = AllocBudget::new(0);
for _i in 0..4u64 {
paint(d, l, pal, g);
}
}

#[test]
fn linked_rich_spans_stamp_only_their_own_cells_and_keep_full_urls_when_truncated_wrapped_or_clipped() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let docs_url: Str = Str::lit("https://example.com/docs");
let long_url: Str = Str::lit("https://example.com/very/long/path?item=42");
let wrap_url: Str = Str::lit("https://example.com/wrapped");
let clipped_left_url: Str = Str::lit("https://example.com/clipped-left");
let clipped_right_url: Str = Str::lit("https://example.com/clipped-right");
let mut v: View<i32> = View::<i32>::new(32, 16, 6, &pal);
v.col_keyed("root", Box { width: Sizing::fixed(16), height: Sizing::fixed(6), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
// Row 0: adjacent unlinked, linked, empty-link, control-only-link, unlinked.
v.rich(TextOptions { width: Sizing::fixed(16), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("a", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.link_span("bc", &docs_url, Style { foreground: pal.link.foreground, underline: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, reverse: false, strike: false });
v.link_span("d", "", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.link_span("e", "\u{1b}\u{7}", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("f", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
// Row 1: truncated linked span keeps the full URL on both prefix and ellipsis.
v.rich(TextOptions { width: Sizing::fixed(8), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.link_span(&long_url, &long_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
// Rows 2..4: wrapped linked span keeps the same full URL on both lines.
v.rich(TextOptions { width: Sizing::fixed(4), wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }, |v| v.link_span("aa bb", &wrap_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
// Row 4: horizontally clipped linked span flanked by fully clipped-out linked spans.
v.scroll("sc", Scroll { width: Sizing::fixed(4), height: Sizing::fixed(1), offset_x: 3, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false }, |v| v.rich(TextOptions { width: Sizing::fixed(16), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.link_span("01", &clipped_left_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.link_span("23456789", &long_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.link_span("ab", &clipped_right_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
}));
});
v.finish_build();
let mut l: Laid = Laid::new(32);
layout(&v.decl, 16, 6, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(16, 6);
paint(&v.decl, &l, &pal, &mut g);
let s_docs = link_at(&g, 1, 0);
assert!(s_docs != 0 && g.links[(s_docs - 1) as usize] == docs_url);
assert!(link_at(&g, 0, 0) == 0 && link_at(&g, 2, 0) == s_docs);
assert!(link_at(&g, 3, 0) == 0 && link_at(&g, 4, 0) == 0 && link_at(&g, 5, 0) == 0);
let s_long = link_at(&g, 0, 1);
assert!(s_long != 0 && g.links[(s_long - 1) as usize] == long_url);
assert!(heme_terminal::cell_text(&g, 7, 1) == "…" && link_at(&g, 7, 1) == s_long);
assert_eq!(link_at(&g, 8, 1), 0);
let s_wrap = link_at(&g, 0, 2);
assert!(s_wrap != 0 && g.links[(s_wrap - 1) as usize] == wrap_url);
assert!(link_at(&g, 1, 2) == s_wrap && link_at(&g, 0, 3) == s_wrap && link_at(&g, 1, 3) == s_wrap);
assert!(link_at(&g, 0, 4) == s_long && link_at(&g, 3, 4) == s_long && link_at(&g, 4, 4) == 0);
// Fully clipped-out linked spans are never interned into g.links.
assert_eq!(g.links.len() as u64, 3);
for i in 0..g.links.len() as u64 {
assert!(g.links[i as usize] != clipped_left_url && g.links[i as usize] != clipped_right_url);
}
assert!(heme_terminal::verify_invariants(&g));
// Scissor-clipped set_link and clearing via slot 0.
heme_terminal::push_clip(&mut g, heme_ui_tokens::Area::new(2, 5, 2, 1));
heme_terminal::set_link(&mut g, 0, 5, 8, s_docs);
heme_terminal::pop_clip(&mut g);
assert!(link_at(&g, 1, 5) == 0 && link_at(&g, 2, 5) == s_docs && link_at(&g, 3, 5) == s_docs && link_at(&g, 4, 5) == 0);
heme_terminal::set_link(&mut g, 2, 5, 2, 0);
assert!(link_at(&g, 2, 5) == 0 && heme_terminal::verify_invariants(&g));
// Reset clears link arena; empty link leaves it untouched.
v.reset(16, 6, 1, Id::none(), Id::none(), &pal);
v.rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.link_span("plain", "", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
assert!(v.decl.span_links.is_empty() && v.decl.link_text.is_empty());
Ok(())
});
}

#[test]
fn warm_paint_of_linked_rich_spans_allocates_nothing_for_clean_and_sanitized_urls() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let clean_url: Str = Str::lit("https://example.com/docs/guide");
let dirty_url: Str = Str::lit("https://example.com/docs\u{7}/other");
let dirty_clean: Str = Str::lit("https://example.com/docs/other");
assert!(clean_url.len() >= 24 && dirty_url.len() >= 24);
let mut v: View<i32> = View::<i32>::new(32, 16, 4, &pal);
v.col_keyed("root", Box { width: Sizing::fixed(16), height: Sizing::fixed(4), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.rich(TextOptions { width: Sizing::fixed(16), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.link_span("guide", &clean_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span(" ", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.link_span("other", &dirty_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
v.rich(TextOptions { width: Sizing::fixed(4), wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }, |v| v.link_span("aa bb", &dirty_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
});
v.finish_build();
let mut l: Laid = Laid::new(32);
layout(&v.decl, 16, 4, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(16, 4);
paint(&v.decl, &l, &pal, &mut g);
let s_clean = link_at(&g, 0, 0);
let s_dirty = link_at(&g, 6, 0);
assert!(s_clean != 0 && g.links[(s_clean - 1) as usize] == clean_url);
assert!(s_dirty != 0 && g.links[(s_dirty - 1) as usize] == dirty_clean);
assert!(link_at(&g, 0, 1) == s_dirty && link_at(&g, 0, 2) == s_dirty);
// Linear-scan path (<= 16 links).
link_paint_warm(&v.decl, &l, &pal, &mut g);
// Hash-index path (> 16 links): warm the index once, then verify zero heap allocs.
for i in 0..18u64 {
let extra: Str = rt::str_concat("https://example.com/item/", &rt::text::from_scalar(0x61 + i as u32));
let _ = heme_terminal::link_slot(&mut g, &extra);
}
assert!(g.links.len() > 16);
paint(&v.decl, &l, &pal, &mut g);
link_paint_warm(&v.decl, &l, &pal, &mut g);
assert!(link_at(&g, 0, 0) == s_clean && link_at(&g, 6, 0) == s_dirty);
Ok(())
});
}

pub(crate) fn fill_links_to_cap(g: &mut heme_terminal::Grid, first_url: &str) {
let s1 = heme_terminal::link_slot(g, first_url);
assert!(s1 != 0);
let link_cap = (1u64 << (64 - heme_ui_tokens::CELL_FLAGS_SHIFT)) - 1;
while (g.links.len() as u64) < link_cap {
g.links.push(Str::lit("x"));
}
}

#[test]
fn mid_frame_grid_links_rollover_preserves_earlier_links_in_paint_and_runtime_render() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let first_url: Str = Str::lit("https://example.com/first");
let next_url: Str = Str::lit("https://example.com/next");
// 1. Direct paint: already-interned span followed by a new span that rolls over g.links.
let mut v: View<i32> = View::<i32>::new(32, 16, 4, &pal);
v.col_keyed("root", Box { width: Sizing::fixed(16), height: Sizing::fixed(4), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.rich(TextOptions { width: Sizing::fixed(16), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.link_span("aa", &first_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span(" ", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.link_span("bb", &next_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
}));
v.finish_build();
let mut l: Laid = Laid::new(32);
layout(&v.decl, 16, 4, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(16, 4);
fill_links_to_cap(&mut g, &first_url);
assert_eq!(heme_terminal::link_generation(&g), 0);
paint(&v.decl, &l, &pal, &mut g);
assert_eq!(heme_terminal::link_generation(&g), 1);
let sa = link_at(&g, 0, 0);
let sb = link_at(&g, 3, 0);
assert!(sa != 0 && sb != 0 && sa != sb);
assert!(g.links[(sa - 1) as usize] == first_url && g.links[(sb - 1) as usize] == next_url);
// 1b. Standalone paint_base also retries once on a mid-frame rollover.
let mut gb: heme_terminal::Grid = heme_terminal::new_grid(16, 4);
fill_links_to_cap(&mut gb, &first_url);
paint_base(&v.decl, &l, &pal, &mut gb);
assert_eq!(heme_terminal::link_generation(&gb), 1);
let ba = link_at(&gb, 0, 0);
let bb = link_at(&gb, 3, 0);
assert!(ba != 0 && bb != 0 && gb.links[(ba - 1) as usize] == first_url && gb.links[(bb - 1) as usize] == next_url);
// 2. Runtime.render: overlay link triggers rollover after base link was already painted.
let caps = heme_terminal::caps_for_env("ghostty", "truecolor", &None, &Some(Str::lit("ghostty")), false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(16, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { probes: false, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
fill_links_to_cap(&mut rt.grid, &first_url);
let _ = rt.render(0, |v| {
v.rich(TextOptions { width: Sizing::fixed(16), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.link_span("aa", &first_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
v.overlay("ov", Overlay { width: Sizing::fixed(8), height: Sizing::fixed(1), anchor: Anchor::Absolute, offset_x: 0, offset_y: 2, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.rich(TextOptions { width: Sizing::fixed(8), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.link_span("bb", &next_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false })));
});
assert!(heme_terminal::link_generation(&rt.grid) == 1 && !rt.dirty);
let ra = link_at(&rt.grid, 0, 0);
let rb = link_at(&rt.grid, 0, 2);
assert!(ra != 0 && rb != 0 && ra != rb);
assert!(rt.grid.links[(ra - 1) as usize] == first_url && rt.grid.links[(rb - 1) as usize] == next_url);
// 3. Runtime.paint_with_canvas: overlay rollover marks dirty instead of calling after_paint twice.
let mut rt2: Runtime<u32> = Runtime::<u32>::new(16, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { probes: false, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
fill_links_to_cap(&mut rt2.grid, &first_url);
let mut calls: u64 = 0;
rt::sure(rt2.paint_with_canvas(0, |v| {
v.rich(TextOptions { width: Sizing::fixed(16), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.link_span("aa", &first_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
v.overlay("ov", Overlay { width: Sizing::fixed(8), height: Sizing::fixed(1), anchor: Anchor::Absolute, offset_x: 0, offset_y: 2, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.rich(TextOptions { width: Sizing::fixed(8), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.link_span("bb", &next_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false })));
}, |_d, _l, _g| -> Result<_, std::convert::Infallible> {
calls += 1;
Ok(())
}));
assert!(calls == 1 && rt2.dirty && heme_terminal::link_generation(&rt2.grid) == 1);
rt::sure(rt2.paint_with_canvas(1, |v| {
v.rich(TextOptions { width: Sizing::fixed(16), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.link_span("aa", &first_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
v.overlay("ov", Overlay { width: Sizing::fixed(8), height: Sizing::fixed(1), anchor: Anchor::Absolute, offset_x: 0, offset_y: 2, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.rich(TextOptions { width: Sizing::fixed(8), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.link_span("bb", &next_url, Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false })));
}, |_d, _l, _g| -> Result<_, std::convert::Infallible> {
Ok(())
}));
assert!(!rt2.dirty);
let ca = link_at(&rt2.grid, 0, 0);
let cb = link_at(&rt2.grid, 0, 2);
assert!(ca != 0 && cb != 0 && ca != cb);
assert!(rt2.grid.links[(ca - 1) as usize] == first_url && rt2.grid.links[(cb - 1) as usize] == next_url);
// 4. Over-capacity canvas rolling over on every frame retries at most once in both
//    paint_with_canvas and render_with_canvas, and re-arms on an external mark_dirty().
for &use_render in [false, true].iter() {
let mut rt3: Runtime<u32> = Runtime::<u32>::new(16, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { probes: false, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let mut step: u64 = 0;
// Initial retry settles after one extra frame; mark_dirty() re-arms (including mid-retry)
// for both paint_with_canvas and render_with_canvas, then settles again.
for &(mark_before, want_dirty) in [(false, true), (false, false), (true, true), (true, true), (false, false)].iter() {
if mark_before {
rt3.mark_dirty();
}
step += 1;
let url = rt::text(&[&"https://example.com/over-", &step]);
let prev_gen = heme_terminal::link_generation(&rt3.grid);
if use_render {
let _ = rt::sure(rt3.render_with_canvas(step, |_v| {}, |_d, _l, g| -> Result<_, std::convert::Infallible> {
fill_links_to_cap(g, &first_url);
let _ = heme_terminal::link_slot(g, &url);
Ok(())
}));
} else {
rt::sure(rt3.paint_with_canvas(step, |_v| {}, |_d, _l, g| -> Result<_, std::convert::Infallible> {
fill_links_to_cap(g, &first_url);
let _ = heme_terminal::link_slot(g, &url);
Ok(())
}));
}
assert_eq!(heme_terminal::link_generation(&rt3.grid), prev_gen + 1);
assert!(rt3.is_dirty() == want_dirty && !rt3.layout_dirty);
}
}
Ok(())
});
}
