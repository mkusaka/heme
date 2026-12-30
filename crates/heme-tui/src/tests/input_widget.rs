//! `pkg/tui/input_widget_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_budget::*;
#[allow(unused_imports)]
use crate::tests_harness::*;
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

#[test]
fn tui_input_insert_unicode_and_grapheme_backspace() {
rt::testing::check(|| {
let mut s: TextInputState = TextInputState::single_line().with_text(Str::new());
assert!(s.is_empty() && s.caret() == 0);
assert!(s.insert("ab"));
assert!(s.insert("中"));
assert!(s.insert("😀"));
assert!(!s.is_empty());
assert_eq!(&*s.text(), "ab中😀");
assert_eq!(s.caret(), "ab中😀".len() as u64);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_BACKSPACE, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "ab中");
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_BACKSPACE, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "ab");
s.set_text(Str::lit("e\u{301}x"));
assert_eq!(s.caret(), "e\u{301}x".len() as u64);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_BACKSPACE, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "e\u{301}");
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_BACKSPACE, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "");
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_BACKSPACE, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
Ok(())
});
}

#[test]
fn tui_input_left_right_graphemes_and_words() {
rt::testing::check(|| {
let mut s: TextInputState = TextInputState::single_line().with_text(Str::lit("a中😀b"));
assert_eq!(s.caret(), 9);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 8);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 4);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 1);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_RIGHT, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 4);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_RIGHT, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 8);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_RIGHT, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 9);
let mut w: TextInputState = TextInputState::single_line().with_text(Str::lit("foo bar baz"));
assert_eq!(w.caret(), 11);
assert!(w.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: heme_terminal::MOD_ALT, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(w.caret(), 8);
assert!(w.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(w.caret(), 4);
assert!(w.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: heme_terminal::MOD_ALT, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(w.caret(), 0);
assert!(w.handle_key(KeyEvent { code: heme_terminal::KEY_RIGHT, mods: heme_terminal::MOD_ALT, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(w.caret(), 3);
assert!(w.handle_key(KeyEvent { code: heme_terminal::KEY_RIGHT, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(w.caret(), 7);
assert!(w.handle_key(KeyEvent { code: heme_terminal::KEY_RIGHT, mods: heme_terminal::MOD_ALT, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(w.caret(), 11);
Ok(())
});
}

#[test]
fn tui_input_printable_keys_release_and_cancel() {
rt::testing::check(|| {
let mut s: TextInputState = TextInputState::single_line();
assert!(s.handle_key(KeyEvent { code: b'h' as u32, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert!(s.handle_key(KeyEvent { code: b'i' as u32, kind: heme_terminal::KEY_REPEAT, mods: 0 }) == InputAction::Changed);
assert!(s.handle_key(KeyEvent { code: b'!' as u32, kind: heme_terminal::KEY_RELEASE, mods: 0 }) == InputAction::None);
assert_eq!(&*s.text(), "hi");
assert!(s.handle_key(KeyEvent { code: 20013, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "hi中");
assert!(s.handle_key(KeyEvent { code: 128512, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "hi中😀");
assert!(s.handle_key(KeyEvent { code: 0xD800, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_ESCAPE, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Cancel);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_ESCAPE, kind: heme_terminal::KEY_RELEASE, mods: 0 }) == InputAction::None);
assert_eq!(&*s.text(), "hi中😀");
Ok(())
});
}

#[test]
fn tui_input_ctrl_a_e_k_u_w_single_line() {
rt::testing::check(|| {
let mut s: TextInputState = TextInputState::single_line().with_text(Str::lit("hello world"));
assert!(s.handle_key(KeyEvent { code: b'a' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 0);
assert!(s.handle_key(KeyEvent { code: b'e' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 11);
for _i in 0..5u64 {
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS });
}
assert_eq!(s.caret(), 6);
assert!(s.handle_key(KeyEvent { code: b'k' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "hello ");
assert_eq!(s.caret(), 6);
assert!(s.handle_key(KeyEvent { code: b'u' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "");
assert_eq!(s.caret(), 0);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_END, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 0);
assert!(s.handle_key(KeyEvent { code: b'k' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
let mut w: TextInputState = TextInputState::single_line().with_text(Str::lit("hello big world"));
assert!({ let key = KeyEvent { code: b'w' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }; w.handle_key(key) } == InputAction::Changed);
assert_eq!(&*w.text(), "hello big ");
assert_eq!(w.caret(), 10);
assert!({ let key = KeyEvent { code: b'w' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }; w.handle_key(key) } == InputAction::Changed);
assert_eq!(&*w.text(), "hello ");
assert_eq!(w.caret(), 6);
assert!({ let key = KeyEvent { code: b'w' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }; w.handle_key(key) } == InputAction::Changed);
assert_eq!(&*w.text(), "");
assert_eq!(w.caret(), 0);
assert!({ let key = KeyEvent { code: b'w' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }; w.handle_key(key) } == InputAction::None);
Ok(())
});
}

#[test]
fn tui_input_multiline_line_chords_and_kill() {
rt::testing::check(|| {
let mut s: TextInputState = TextInputState::multiline().with_text(Str::lit("one\ntwo\nthree"));
assert_eq!(s.caret(), 13);
assert!(s.handle_key(KeyEvent { code: b'a' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 8);
assert!(s.handle_key(KeyEvent { code: b'e' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 13);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 11);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_HOME, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 8);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_END, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 13);
assert!(s.handle_key(KeyEvent { code: b'a' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 7);
assert!(s.handle_key(KeyEvent { code: b'k' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "one\ntwothree");
assert_eq!(s.caret(), 7);
let mut u: TextInputState = TextInputState::multiline().with_text(Str::lit("one\ntwo"));
assert!(u.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(u.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(u.caret(), 5);
assert!({ let key = KeyEvent { code: b'u' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }; u.handle_key(key) } == InputAction::Changed);
assert_eq!(&*u.text(), "one\nwo");
assert_eq!(u.caret(), 4);
Ok(())
});
}

#[test]
fn tui_input_multiline_enter_submit_vs_shift_enter() {
rt::testing::check(|| {
let mut s: TextInputState = TextInputState::multiline().with_text(Str::lit("ab"));
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_ENTER, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Submit);
assert_eq!(&*s.text(), "ab");
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_ENTER, mods: heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "ab\n");
assert_eq!(s.caret(), 3);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_ENTER, mods: heme_terminal::MOD_ALT, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "ab\n\n");
assert!(s.handle_key(KeyEvent { code: 10, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "ab\n\n\n");
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_ENTER, mods: heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_RELEASE }) == InputAction::None);
assert_eq!(&*s.text(), "ab\n\n\n");
let mut single: TextInputState = TextInputState::single_line().with_text(Str::lit("x"));
assert!(single.handle_key(KeyEvent { code: heme_terminal::KEY_ENTER, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Submit);
assert!(single.handle_key(KeyEvent { code: heme_terminal::KEY_ENTER, mods: heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS }) == InputAction::Submit);
assert_eq!(&*single.text(), "x");
Ok(())
});
}

#[test]
fn tui_input_undo_redo_chords() {
rt::testing::check(|| {
let mut s: TextInputState = TextInputState::single_line();
assert!(s.insert("abc"));
assert!(s.handle_key(KeyEvent { code: b'z' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "");
assert_eq!(s.caret(), 0);
assert!(s.handle_key(KeyEvent { code: b'y' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "abc");
assert_eq!(s.caret(), 3);
assert!(s.handle_key(KeyEvent { code: b'z' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "");
assert!(s.handle_key(KeyEvent { code: b'z' as u32, mods: heme_terminal::MOD_CTRL | heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "abc");
assert!(s.handle_key(KeyEvent { code: b'z' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "");
assert!(s.insert("x"));
assert!(s.handle_key(KeyEvent { code: b'y' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(&*s.text(), "x");
Ok(())
});
}

#[test]
fn tui_input_paste_sanitizes_and_flattens() {
rt::testing::check(|| {
let mut s: TextInputState = TextInputState::single_line().with_text(Str::lit("> "));
let raw: Str = Str::lit("a\u{1b}[31mb\r\nc\td");
assert!(s.paste(&raw));
assert_eq!(&*s.text(), "> ab c d");
assert!(s.paste("plain"));
assert_eq!(&*s.text(), "> ab c dplain");
let mut ml: TextInputState = TextInputState::multiline();
let raw_ml: Str = Str::lit("x\u{1b}[31my\nz");
assert!(ml.paste(&raw_ml));
assert_eq!(&*ml.text(), "xy\nz");
assert_eq!(ml.caret(), 4);
assert!(!ml.paste(""));
Ok(())
});
}

#[test]
fn tui_input_multiline_paste_normalizes_cr_line_breaks() {
rt::testing::check(|| {
let mut ml = TextInputState::multiline();
let _ = ml.paste("one\rtwo");
assert_eq!(&*ml.text(), "one\ntwo");
assert_eq!(ml.line_count(), 2);
let mut mixed = TextInputState::multiline();
let _ = mixed.paste("\ra\r\nb\r\rc\u{1b}[31md\re\r");
assert_eq!(&*mixed.text(), "\na\nb\n\ncd\ne\n");
let mut wide = TextInputState::multiline();
let _ = wide.paste("中\r文\r\n!");
assert_eq!(&*wide.text(), "中\n文\n!");
let mut osc = TextInputState::multiline();
let _ = osc.paste("x\u{1b}]0;hi\r\nthere\u{07}y\rz");
assert_eq!(&*osc.text(), "xy\nz");
let mut only_cr = TextInputState::multiline();
assert!(only_cr.paste("\r"));
assert_eq!(&*only_cr.text(), "\n");
assert_eq!(only_cr.line_count(), 2);
// Single-line paste still drops bare CR instead of inserting a line break.
let mut sl = TextInputState::single_line();
assert!(sl.paste("one\rtwo"));
assert_eq!(&*sl.text(), "onetwo");
Ok(())
});
}

#[test]
fn tui_input_cursor_coords_and_vertical_motion() {
rt::testing::check(|| {
let mut s: TextInputState = TextInputState::single_line().with_text(Str::lit("ab中"));
let (cx, cy) = s.cursor_coords();
assert!(cx == 4 && cy == 0);
let mut ml: TextInputState = TextInputState::multiline().with_text(Str::lit("hello\nab\nworld"));
let (mx, my) = ml.cursor_coords();
assert!(mx == 5 && my == 2);
assert!(ml.handle_key(KeyEvent { code: heme_terminal::KEY_UP, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(ml.caret(), 8);
assert!(ml.handle_key(KeyEvent { code: heme_terminal::KEY_UP, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(ml.caret(), 5);
assert!(ml.handle_key(KeyEvent { code: heme_terminal::KEY_DOWN, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(ml.caret(), 8);
assert!(ml.handle_key(KeyEvent { code: heme_terminal::KEY_DOWN, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(ml.caret(), 14);
let (vx, vy) = ml.cursor_coords();
assert!(vx == 5 && vy == 2);
let mut w: TextInputState = TextInputState::multiline().with_text(Str::lit("中x\nab"));
let (wx, wy) = w.cursor_coords();
assert!(wx == 2 && wy == 1);
assert!(w.handle_key(KeyEvent { code: heme_terminal::KEY_UP, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(w.caret(), 3);
assert!(w.handle_key(KeyEvent { code: heme_terminal::KEY_DOWN, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(w.caret(), 7);
let mut single: TextInputState = TextInputState::single_line().with_text(Str::lit("abc"));
assert!(single.handle_key(KeyEvent { code: heme_terminal::KEY_UP, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(single.caret(), 3);
Ok(())
});
}

#[test]
fn tui_input_vertical_sticky_goal_col() {
rt::testing::check(|| {
let up = KeyEvent { code: heme_terminal::KEY_UP, mods: 0, kind: heme_terminal::KEY_PRESS };
let down = KeyEvent { code: heme_terminal::KEY_DOWN, mods: 0, kind: heme_terminal::KEY_PRESS };
let left = KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS };
let right = KeyEvent { code: heme_terminal::KEY_RIGHT, mods: 0, kind: heme_terminal::KEY_PRESS };
let home = KeyEvent { code: heme_terminal::KEY_HOME, mods: 0, kind: heme_terminal::KEY_PRESS };
let end = KeyEvent { code: heme_terminal::KEY_END, mods: 0, kind: heme_terminal::KEY_PRESS };
// Crossing an empty line preserves the remembered column in both directions.
let mut gap: TextInputState = TextInputState::multiline().with_text(Str::lit("hello\n\nworld"));
let _ = gap.handle_key(up);
assert_eq!(gap.caret(), 6);
let _ = gap.handle_key(up);
assert_eq!(gap.caret(), 5);
let _ = gap.handle_key(down);
assert_eq!(gap.caret(), 6);
let _ = gap.handle_key(down);
assert_eq!(gap.caret(), 12);
// Hitting the top or bottom boundary on a shorter line keeps the remembered column.
let mut top: TextInputState = TextInputState::multiline().with_text(Str::lit("ab\nhello"));
let _ = top.handle_key(up);
assert_eq!(top.caret(), 2);
let _ = top.handle_key(up);
assert_eq!(top.caret(), 2);
let _ = top.handle_key(down);
assert_eq!(top.caret(), 8);
let mut bot: TextInputState = TextInputState::multiline().with_text(Str::lit("hello\nab"));
let _ = bot.handle_key(up);
let _ = bot.handle_key(end);
assert_eq!(bot.caret(), 5);
let _ = bot.handle_key(down);
assert_eq!(bot.caret(), 8);
let _ = bot.handle_key(down);
assert_eq!(bot.caret(), 8);
let _ = bot.handle_key(up);
assert_eq!(bot.caret(), 5);
// Horizontal movement (including no-op presses at line/doc edges) clears the goal column.
let mut hl: TextInputState = TextInputState::multiline().with_text(Str::lit("hello\nab\nworld"));
let _ = hl.handle_key(up);
let _ = hl.handle_key(left);
let _ = hl.handle_key(down);
assert_eq!(hl.caret(), 10);
let mut hl0: TextInputState = TextInputState::multiline().with_text(Str::lit("\nhello"));
let _ = hl0.handle_key(up);
let _ = hl0.handle_key(left);
let _ = hl0.handle_key(down);
assert_eq!(hl0.caret(), 1);
let mut hr: TextInputState = TextInputState::multiline().with_text(Str::lit("hello\nab\nworld"));
let _ = hr.handle_key(up);
let _ = hr.handle_key(right);
let _ = hr.handle_key(up);
assert_eq!(hr.caret(), 6);
let mut hh: TextInputState = TextInputState::multiline().with_text(Str::lit("hello\n\nworld"));
let _ = hh.handle_key(up);
let _ = hh.handle_key(home);
let _ = hh.handle_key(down);
assert_eq!(hh.caret(), 7);
let mut he: TextInputState = TextInputState::multiline().with_text(Str::lit("hello\nab\nworld"));
let _ = he.handle_key(up);
let _ = he.handle_key(end);
let _ = he.handle_key(down);
assert_eq!(he.caret(), 11);
// Committed edits and undo clear the goal column; a no-op empty paste preserves it.
let mut ed: TextInputState = TextInputState::multiline().with_text(Str::lit("abcd\n\nabcd"));
let _ = ed.handle_key(up);
assert!(!ed.paste(""));
let _ = ed.handle_key(down);
assert_eq!(ed.caret(), 10);
let _ = ed.handle_key(up);
assert!(ed.paste("x\r\ny"));
assert_eq!(&*ed.text(), "abcd\nx\ny\nabcd");
let _ = ed.handle_key(down);
assert_eq!(ed.caret(), 10);
let mut un: TextInputState = TextInputState::multiline().with_text(Str::lit("abcd\n\nabcd"));
let _ = un.handle_key(up);
assert!(un.insert("z"));
let _ = un.handle_key(down);
let _ = un.handle_key(end);
let _ = un.handle_key(up);
assert!(un.handle_key(KeyEvent { code: b'z' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
let _ = un.handle_key(down);
assert_eq!(un.caret(), 6);
// set_text clears the goal column.
let mut st: TextInputState = TextInputState::multiline().with_text(Str::lit("hello\nab\nworld"));
let _ = st.handle_key(up);
st.set_text(Str::lit("hello\nab"));
let _ = st.handle_key(up);
assert_eq!(st.caret(), 2);
// Unchanged width_method (including per-frame rendering) preserves the goal column;
// changing it via set_width_method or sync_scroll_with clears it.
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut wm: TextInputState = TextInputState::multiline().with_text(Str::lit("hello\nab\nworld"));
let _ = wm.handle_key(up);
wm.set_width_method(heme_ui_tokens::WidthMethod::Unicode);
let mut vw: View<u64> = View::<u64>::new(8, 20, 4, &pal);
text_input_themed(&mut vw, "wm", &mut wm, "", TextInputOptions { height: Sizing::fixed(3), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
let _ = wm.handle_key(down);
assert_eq!(wm.caret(), 14);
let _ = wm.handle_key(up);
wm.set_width_method(heme_ui_tokens::WidthMethod::Wcwidth);
let _ = wm.handle_key(down);
assert_eq!(wm.caret(), 11);
let mut ws: TextInputState = TextInputState::multiline().with_text(Str::lit("hello\nab\nworld"));
let _ = ws.handle_key(up);
ws.sync_scroll_with(20, 4, heme_ui_tokens::WidthMethod::Wcwidth);
let _ = ws.handle_key(down);
assert_eq!(ws.caret(), 11);
// Stepping across a 2-cell grapheme that floors col 3 to col 2 keeps goal col 3.
let mut wide: TextInputState = TextInputState::multiline().with_text(Str::lit("abcde\n中中\n12345"));
let _ = wide.handle_key(left);
let _ = wide.handle_key(left);
assert_eq!(wide.caret(), 16);
let _ = wide.handle_key(up);
assert_eq!(wide.caret(), 9);
let _ = wide.handle_key(up);
assert_eq!(wide.caret(), 3);
let _ = wide.handle_key(down);
assert_eq!(wide.caret(), 9);
let _ = wide.handle_key(down);
assert_eq!(wide.caret(), 16);
Ok(())
});
}

#[test]
fn tui_input_set_clear_delete_home_end() {
rt::testing::check(|| {
let mut s: TextInputState = TextInputState::single_line().with_text(Str::lit("abcdef"));
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_HOME, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 0);
assert_eq!(&*s.text(), "abcdef");
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_DELETE, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "bcdef");
assert_eq!(s.caret(), 0);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_RIGHT, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(s.caret(), 1);
assert!(s.handle_key(KeyEvent { code: heme_terminal::KEY_BACKSPACE, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "cdef");
assert_eq!(s.caret(), 0);
s.set_text(Str::lit("xyz"));
assert!(s.text() == "xyz" && s.caret() == 3 && !s.is_empty());
s.clear();
assert!(s.text() == "" && s.caret() == 0 && s.is_empty());
Ok(())
});
}

#[test]
fn tui_input_text_input_builder_and_scroll() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let mut v: View<u64> = View::<u64>::new(16, 40, 8, &pal);
let mut s: TextInputState = TextInputState::single_line().with_text(Str::lit("hello"));
text_input_themed(&mut v, "name", &mut s, "Type...", TextInputOptions { border: Border::Single, height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
let id: Id = v.last_id();
v.finish_build();
assert_eq!(v.decl.len(), 1);
assert!(matches!(v.decl.kind[0], NodeKind::Input));
assert!(v.decl.id[0] == id);
assert_eq!(v.decl.inputs.len() as u64, 1);
assert!(v.decl.inputs[0].cursor_col == 5u16 as u32);
assert!(v.decl.inputs[0].cursor_row == 0u16 as u32);
assert!(!v.decl.inputs[0].multiline);
assert!(!v.decl.inputs[0].is_placeholder);
assert_eq!(&*v.decl.text, "hello");
let mut v2: View<u64> = View::<u64>::new(16, 40, 8, &pal);
let mut empty: TextInputState = TextInputState::single_line();
text_input_themed(&mut v2, "search", &mut empty, "Search...", TextInputOptions { border: Border::Single, height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
let id2: Id = v2.last_id();
v2.finish_build();
assert!(matches!(v2.decl.kind[0], NodeKind::Input));
assert!(v2.decl.id[0] == id2);
assert!(v2.decl.inputs[0].is_placeholder);
assert_eq!(&*v2.decl.text, "Search...");
let mut sc: TextInputState = TextInputState::single_line().with_text(Str::lit("0123456789"));
sc.sync_scroll(5, 1);
let mut v3: View<u64> = View::<u64>::new(16, 40, 8, &pal);
text_input_themed(&mut v3, "sc", &mut sc, "", TextInputOptions { height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
v3.finish_build();
assert!(v3.decl.inputs[0].cursor_col == 10u16 as u32);
assert_eq!(v3.decl.inputs[0].scroll_x, 6);
assert_eq!(v3.decl.inputs[0].scroll_y, 0);
let mut ms: TextInputState = TextInputState::multiline().with_text(Str::lit("a\nb\nc\nd"));
ms.sync_scroll(10, 2);
let mut v4: View<u64> = View::<u64>::new(16, 40, 8, &pal);
text_input_themed(&mut v4, "ms", &mut ms, "", TextInputOptions { border: Border::Rounded, height: Sizing::fixed(4), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
v4.finish_build();
assert!(v4.decl.inputs[0].multiline);
assert!(v4.decl.inputs[0].cursor_row == 3u16 as u32);
assert_eq!(v4.decl.inputs[0].scroll_y, 2);
Ok(())
});
}

#[test]
fn tui_input_edit_delta_rev_and_replace_range() {
rt::testing::check(|| {
let mut s: TextInputState = TextInputState::single_line();
assert!(s.rev() == 0 && matches!(s.take_last_edit(), None));
assert!(s.insert("hello"));
assert_eq!(s.rev(), 1);
let Some(e1) = s.take_last_edit() else {
assert!(false);
return Ok(());
};
assert!(e1.kind == EditKind::Replace && e1.delta == (heme_ui_doc::EditDelta { at: 0, deleted_len: 0, inserted_len: 5, rev: 1 }));
assert!(matches!(s.take_last_edit(), None));
assert!(s.replace_range(1, 4, "i"));
assert!(s.text() == "hio" && s.caret() == 2 && s.rev() == 2);
let Some(e2) = s.take_last_edit() else {
assert!(false);
return Ok(());
};
assert!(e2.kind == EditKind::Replace && e2.delta == (heme_ui_doc::EditDelta { at: 1, deleted_len: 3, inserted_len: 1, rev: 2 }));
// No-op replace leaves revision untouched and clears any stale pending edit.
assert!(!s.replace_range(0, 1, "h"));
assert!(s.rev() == 2 && matches!(s.take_last_edit(), None));
assert!(s.handle_key(KeyEvent { code: 26, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert!(s.text() == "hello" && s.rev() == 3);
let Some(e3) = s.take_last_edit() else {
assert!(false);
return Ok(());
};
assert!(e3.kind == EditKind::Undo && e3.delta == (heme_ui_doc::EditDelta { at: 1, deleted_len: 1, inserted_len: 3, rev: 3 }));
assert!(s.handle_key(KeyEvent { code: 25, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert!(s.text() == "hio" && s.rev() == 4);
let Some(e4) = s.take_last_edit() else {
assert!(false);
return Ok(());
};
assert!(e4.kind == EditKind::Redo && e4.delta == (heme_ui_doc::EditDelta { at: 1, deleted_len: 3, inserted_len: 1, rev: 4 }));
// set_text resets revision and drops an unconsumed edit delta.
assert!(s.insert("!"));
s.set_text(Str::lit("fresh"));
assert!(s.rev() == 0 && s.text() == "fresh" && matches!(s.take_last_edit(), None));
// Custom history limit is preserved across set_text and undo_len/redo_len reflect trimming.
let lim = heme_ui_doc::HistoryLimit { edits: 2, bytes: 16 };
s.set_history_limit(lim);
s.set_text(Str::new());
assert!(s.undo_len() == 0 && s.redo_len() == 0);
assert!(s.insert("a") && s.undo_len() == 1);
assert!(s.insert("b") && s.undo_len() == 2);
assert!(s.insert("c") && s.undo_len() == 2);
assert!(s.handle_key(KeyEvent { code: b'z' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert!(s.undo_len() == 1 && s.redo_len() == 1);
assert!(s.handle_key(KeyEvent { code: b'y' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert!(s.undo_len() == 2 && s.redo_len() == 0);
// Oversized edit clears undo history under the preserved byte budget.
assert!(s.insert("0123456789abcdefX"));
assert!(s.undo_len() == 0 && s.redo_len() == 0);
Ok(())
});
}

#[test]
fn tui_input_crlf_wide_scroll_and_width_method_sync() {
rt::testing::check(|| {
// CRLF: End lands before CR, Ctrl-K kills content without joining lines, second Ctrl-K removes CRLF.
let mut cr: TextInputState = TextInputState::multiline().with_text(Str::lit("ab\r\ncd"));
let _ = cr.handle_key(KeyEvent { code: heme_terminal::KEY_UP, mods: 0, kind: heme_terminal::KEY_PRESS });
let _ = cr.handle_key(KeyEvent { code: heme_terminal::KEY_END, mods: 0, kind: heme_terminal::KEY_PRESS });
assert_eq!(cr.caret(), 2);
let _ = cr.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS });
assert!(cr.handle_key(KeyEvent { code: b'k' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*cr.text(), "a\r\ncd");
assert!(cr.handle_key(KeyEvent { code: b'k' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*cr.text(), "acd");
assert!(cr.handle_key(KeyEvent { code: b'z' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*cr.text(), "a\r\ncd");
assert_eq!(cr.caret(), 1);
// Wide logical coordinates (> 65535) keep scroll and caret accurate instead of saturating at u16::MAX.
let mut long_s: Str = Str::with_capacity(70000);
for _i in 0u64..70000 {
long_s.push_str("x");
}
let mut li: TextInputState = TextInputState::single_line().with_text(long_s);
li.sync_scroll(10, 1);
let (lx, ly) = li.cursor_coords();
assert!(lx == 70000 && ly == 0);
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut vl: View<u64> = View::<u64>::new(8, 10, 2, &pal);
text_input_themed(&mut vl, "li", &mut li, "", TextInputOptions { height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
assert_eq!(vl.decl.inputs[0].scroll_x, 69991);
assert_eq!(vl.decl.inputs[0].cursor_col, 70000);
// Narrow Wcwidth emoji input: sync_scroll under default Unicode followed by Wcwidth View recomputes scroll.
let fam: Str = Str::lit("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}");
let mut ei: TextInputState = TextInputState::single_line().with_text(fam);
ei.sync_scroll(3, 1);
let mut vw: View<u64> = View::<u64>::new(8, 10, 2, &pal);
vw.width_method = heme_ui_tokens::WidthMethod::Wcwidth;
text_input_themed(&mut vw, "ei", &mut ei, "", TextInputOptions { height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
assert_eq!(vw.decl.inputs[0].cursor_col, 6);
assert_eq!(vw.decl.inputs[0].scroll_x, 4);
Ok(())
});
}

pub(crate) fn test_scroll(s: &mut TextInputState, pal: &Theme) -> (u32, u32) {
let mut v: View<u64> = View::<u64>::new(4, 40, 8, pal);
text_input_themed(&mut v, "s", s, "", TextInputOptions { height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
(v.decl.inputs[0].scroll_x, v.decl.inputs[0].scroll_y)
}

#[test]
fn r5_sync_scroll_clamps_stale_bounds_on_delete_and_viewport_growth_while_keeping_in_window_nav() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut s: TextInputState = TextInputState::single_line().with_text(Str::lit("0123456789"));
s.sync_scroll(5, 1);
let (sx0, sy0) = test_scroll(&mut s, &pal);
assert!(sx0 == 6 && sy0 == 0);
// Moving left within the visible window preserves scroll_x until crossing the left edge.
for _i in 0u64..4 {
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS });
s.sync_scroll(5, 1);
}
let (sx_nav, _sy1) = test_scroll(&mut s, &pal);
assert_eq!(sx_nav, 6);
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS });
s.sync_scroll(5, 1);
let (sx_left, _sy2) = test_scroll(&mut s, &pal);
assert_eq!(sx_left, 5);
// Deleting from the end pulls scroll_x back so remaining text stays visible (with 1 cell for caret).
let mut d: TextInputState = TextInputState::single_line().with_text(Str::lit("0123456789"));
d.sync_scroll(5, 1);
for _i in 0u64..4 {
assert!(d.handle_key(KeyEvent { code: heme_terminal::KEY_BACKSPACE, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
d.sync_scroll(5, 1);
}
assert!(d.text() == "012345" && d.caret() == 6);
let (sx_del, _sy3) = test_scroll(&mut d, &pal);
assert_eq!(sx_del, 2);
// Growing viewport resets scroll_x to 0.
d.sync_scroll(20, 1);
let (sx_wide, _sy4) = test_scroll(&mut d, &pal);
assert_eq!(sx_wide, 0);
// Vertical scroll clamps on viewport growth and trailing line deletion.
let mut m: TextInputState = TextInputState::multiline().with_text(Str::lit("a\nb\nc\nd"));
m.sync_scroll(10, 2);
let (_sx1, sy_init) = test_scroll(&mut m, &pal);
assert_eq!(sy_init, 2);
m.sync_scroll(10, 10);
let (_sx2, sy_tall) = test_scroll(&mut m, &pal);
assert_eq!(sy_tall, 0);
m.sync_scroll(10, 2);
assert!(m.handle_key(KeyEvent { code: heme_terminal::KEY_BACKSPACE, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert!(m.handle_key(KeyEvent { code: heme_terminal::KEY_BACKSPACE, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
m.sync_scroll(10, 2);
let (_sx3, sy_short) = test_scroll(&mut m, &pal);
assert_eq!(sy_short, 1);
Ok(())
});
}

#[test]
fn ctrl_shortcuts_reject_extra_kitty_modifiers_and_shift_except_ctrl_shift_z_redo() {
rt::testing::check(|| {
let mut s: TextInputState = TextInputState::single_line().with_text(Str::lit("abc def"));
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS });
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS });
let pos0: u64 = s.caret_pos;
let bad_mods: [u8; 5] = [heme_terminal::MOD_CTRL | 32, heme_terminal::MOD_CTRL | 16, heme_terminal::MOD_CTRL | heme_terminal::MOD_SUPER, heme_terminal::MOD_CTRL | heme_terminal::MOD_ALT, heme_terminal::MOD_CTRL | heme_terminal::MOD_SHIFT];
for mi in 0u64..5 {
let m: u8 = bad_mods[mi as usize];
assert!(s.handle_key(KeyEvent { code: b'u' as u32, mods: m, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(s.handle_key(KeyEvent { code: b'k' as u32, mods: m, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(s.handle_key(KeyEvent { code: b'w' as u32, mods: m, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(s.handle_key(KeyEvent { code: b'a' as u32, mods: m, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(s.handle_key(KeyEvent { code: b'e' as u32, mods: m, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(s.handle_key(KeyEvent { code: b'y' as u32, mods: m, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
}
assert!(s.text() == "abc def" && s.caret_pos == pos0);
// Plain Ctrl+U still kills to start; Ctrl+Shift+Meta+Z does not redo; Ctrl+Shift+Z does redo.
assert!(s.handle_key(KeyEvent { code: b'u' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "ef");
assert!(s.handle_key(KeyEvent { code: b'z' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "abc def");
assert!(s.handle_key(KeyEvent { code: b'z' as u32, mods: heme_terminal::MOD_CTRL | heme_terminal::MOD_SHIFT | 32, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(&*s.text(), "abc def");
assert!(s.handle_key(KeyEvent { code: b'z' as u32, mods: heme_terminal::MOD_CTRL | heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*s.text(), "ef");
// C0 Ctrl+J (code == 10) enforces the same modifier guard in single-line and multiline inputs.
let mut sl_j: TextInputState = TextInputState::single_line().with_text(Str::lit("hi"));
let mut ml_j: TextInputState = TextInputState::multiline().with_text(Str::lit("hi"));
assert!(sl_j.handle_key(KeyEvent { code: 10, mods: heme_terminal::MOD_CTRL | heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(sl_j.handle_key(KeyEvent { code: 10, mods: heme_terminal::MOD_CTRL | heme_terminal::MOD_ALT, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(sl_j.handle_key(KeyEvent { code: 10, mods: heme_terminal::MOD_CTRL | 32, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(sl_j.handle_key(KeyEvent { code: 10, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(sl_j.handle_key(KeyEvent { code: 10, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Submit);
assert!(ml_j.handle_key(KeyEvent { code: 10, mods: heme_terminal::MOD_CTRL | heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(ml_j.handle_key(KeyEvent { code: 10, mods: heme_terminal::MOD_CTRL | heme_terminal::MOD_ALT, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(ml_j.handle_key(KeyEvent { code: 10, mods: heme_terminal::MOD_CTRL | 32, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(ml_j.handle_key(KeyEvent { code: 10, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*ml_j.text(), "hi\n");
Ok(())
});
}

pub(crate) fn read_only_text(s: &TextInputState) -> Str {
s.text()
}

#[test]
fn r16_handle_key_modifier_guards_on_enter_nav_delete_and_immutable_textinputstate_text() {
rt::testing::check(|| {
let mut sl: TextInputState = TextInputState::single_line().with_text(Str::lit("abc def"));
let mut ml: TextInputState = TextInputState::multiline().with_text(Str::lit("ab\ncd\nef"));
assert_eq!(&*read_only_text(&sl), "abc def");
let bad_enter: [u8; 4] = [heme_terminal::MOD_CTRL, heme_terminal::MOD_SUPER, 16, 32];
for i in 0u64..4 {
let m: u8 = bad_enter[i as usize];
assert!(sl.handle_key(KeyEvent { code: heme_terminal::KEY_ENTER, mods: m, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(ml.handle_key(KeyEvent { code: heme_terminal::KEY_ENTER, mods: m, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
}
assert!(sl.handle_key(KeyEvent { code: heme_terminal::KEY_ENTER, mods: heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS }) == InputAction::Submit);
assert!(ml.handle_key(KeyEvent { code: heme_terminal::KEY_ENTER, mods: heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*ml.text(), "ab\ncd\nef\n");
let _ = ml.handle_key(KeyEvent { code: heme_terminal::KEY_UP, mods: 0, kind: heme_terminal::KEY_PRESS });
let _ = ml.handle_key(KeyEvent { code: heme_terminal::KEY_BACKSPACE, mods: 0, kind: heme_terminal::KEY_PRESS });
let mut nav: TextInputState = TextInputState::single_line().with_text(Str::lit("abc def"));
let _ = nav.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS });
let _ = nav.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS });
let p0: u64 = nav.caret();
let bad_lr: [u8; 4] = [heme_terminal::MOD_SHIFT, heme_terminal::MOD_SUPER, 16, 32];
for i in 0u64..4 {
let m: u8 = bad_lr[i as usize];
let _ = nav.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: m, kind: heme_terminal::KEY_PRESS });
let _ = nav.handle_key(KeyEvent { code: heme_terminal::KEY_RIGHT, mods: m, kind: heme_terminal::KEY_PRESS });
assert_eq!(nav.caret(), p0);
}
let all_mods: [u8; 6] = [heme_terminal::MOD_SHIFT, heme_terminal::MOD_ALT, heme_terminal::MOD_CTRL, heme_terminal::MOD_SUPER, 16, 32];
for i in 0u64..6 {
let m: u8 = all_mods[i as usize];
let _ = nav.handle_key(KeyEvent { code: heme_terminal::KEY_HOME, mods: m, kind: heme_terminal::KEY_PRESS });
let _ = nav.handle_key(KeyEvent { code: heme_terminal::KEY_END, mods: m, kind: heme_terminal::KEY_PRESS });
assert!(nav.handle_key(KeyEvent { code: heme_terminal::KEY_BACKSPACE, mods: m, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(nav.handle_key(KeyEvent { code: heme_terminal::KEY_DELETE, mods: m, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert!(nav.caret() == p0 && nav.text() == "abc def");
}
// Non-lock modifiers reject KEY_ESCAPE; plain and lock-bit presses still cancel.
for i in 0u64..6 {
assert!(nav.handle_key(KeyEvent { code: heme_terminal::KEY_ESCAPE, mods: all_mods[i as usize], kind: heme_terminal::KEY_PRESS }) == InputAction::None);
}
assert!(nav.handle_key(KeyEvent { code: heme_terminal::KEY_ESCAPE, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Cancel);
assert!(nav.handle_key(KeyEvent { code: heme_terminal::KEY_ESCAPE, mods: 64 | 128, kind: heme_terminal::KEY_PRESS }) == InputAction::Cancel);
// Lock bits alone still allow backspace/delete.
assert!(nav.handle_key(KeyEvent { code: heme_terminal::KEY_BACKSPACE, mods: 64, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*nav.text(), "abc ef");
let mut mv: TextInputState = TextInputState::multiline().with_text(Str::lit("11\n22\n33"));
let _ = mv.handle_key(KeyEvent { code: heme_terminal::KEY_UP, mods: 0, kind: heme_terminal::KEY_PRESS });
let mp0: u64 = mv.caret();
for i in 0u64..6 {
let m: u8 = all_mods[i as usize];
let _ = mv.handle_key(KeyEvent { code: heme_terminal::KEY_UP, mods: m, kind: heme_terminal::KEY_PRESS });
let _ = mv.handle_key(KeyEvent { code: heme_terminal::KEY_DOWN, mods: m, kind: heme_terminal::KEY_PRESS });
assert_eq!(mv.caret(), mp0);
}
Ok(())
});
}

#[test]
fn r23_sync_scroll_reveals_wide_grapheme_starting_at_rightmost_visible_column() {
rt::testing::check(|| {
let mut s: TextInputState = TextInputState::single_line().with_text(Str::lit("abc中"));
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_HOME, mods: 0, kind: heme_terminal::KEY_PRESS });
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_RIGHT, mods: 0, kind: heme_terminal::KEY_PRESS });
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_RIGHT, mods: 0, kind: heme_terminal::KEY_PRESS });
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_RIGHT, mods: 0, kind: heme_terminal::KEY_PRESS });
assert_eq!(s.caret(), 3);
s.sync_scroll(4, 1);
assert_eq!(s.scroll_x, 1);
// Single-column viewport clamps caret_w to 1 without underflow.
let mut s1: TextInputState = TextInputState::single_line().with_text(Str::lit("中"));
let _ = s1.handle_key(KeyEvent { code: heme_terminal::KEY_HOME, mods: 0, kind: heme_terminal::KEY_PRESS });
s1.sync_scroll(1, 1);
assert_eq!(s1.scroll_x, 0);
Ok(())
});
}

#[test]
fn tui_input_key_event_defaults_and_named_constructors() {
rt::testing::check(|| {
let def: KeyEvent = KeyEvent { code: b'a' as u32, mods: 0, kind: heme_terminal::KEY_PRESS };
assert!(def.code == b'a' as u32 && def.mods == 0 && def.kind == heme_terminal::KEY_PRESS);
assert!(def == (KeyEvent { code: b'a' as u32, mods: 0, kind: heme_terminal::KEY_PRESS }));
assert!(def != (KeyEvent { code: b'a' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }));
assert!(def != (KeyEvent { code: b'a' as u32, kind: heme_terminal::KEY_RELEASE, mods: 0 }));
let mut sl: TextInputState = TextInputState::single_line();
assert!(sl.handle_key(KeyEvent { code: b'x' as u32, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert!(sl.handle_key(KeyEvent { code: heme_terminal::KEY_ENTER, mods: heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS }) == InputAction::Submit);
assert!(sl.handle_key(KeyEvent { code: b'j' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(&*sl.text(), "x");
let mut ml: TextInputState = TextInputState::multiline().with_history_limit(heme_ui_doc::HistoryLimit { edits: 2, bytes: 16 });
assert!(ml.handle_key(KeyEvent { code: b'x' as u32, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert!(ml.handle_key(KeyEvent { code: heme_terminal::KEY_ENTER, mods: heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert!(ml.handle_key(KeyEvent { code: b'y' as u32, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert!(ml.text() == "x\ny" && ml.undo_len() == 2);
ml.set_text(Str::new());
assert!(ml.insert("1") && ml.insert("2") && ml.insert("3"));
assert_eq!(ml.undo_len(), 2);
Ok(())
});
}

#[test]
fn tui_input_with_text_preserves_mode_and_history_limit() {
rt::testing::check(|| {
let mut sl: TextInputState = TextInputState::single_line().with_text(Str::lit("a\r\nb"));
assert!(sl.text() == "a b" && sl.caret() == 3 && sl.rev() == 0 && sl.undo_len() == 0);
assert!(sl.handle_key(KeyEvent { code: heme_terminal::KEY_ENTER, mods: heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS }) == InputAction::Submit);
let lim: heme_ui_doc::HistoryLimit = heme_ui_doc::HistoryLimit { edits: 2, bytes: 16 };
let mut ml1: TextInputState = TextInputState::multiline().with_history_limit(lim).with_text(Str::lit("hi\nthere"));
let mut ml2: TextInputState = TextInputState::multiline().with_text(Str::lit("hi\nthere")).with_history_limit(lim);
assert!(ml1.text() == "hi\nthere" && ml1.caret() == 8 && ml1.line_count() == 2 && ml1.rev() == 0);
assert!(ml2.text() == "hi\nthere" && ml2.caret() == 8 && ml2.line_count() == 2 && ml2.rev() == 0);
assert!(ml1.insert("1") && ml1.insert("2") && ml1.insert("3") && ml1.undo_len() == 2);
assert!(ml2.insert("1") && ml2.insert("2") && ml2.insert("3") && ml2.undo_len() == 2);
Ok(())
});
}

#[test]
fn undo_and_redo_restore_recorded_caret_across_edits_and_history_trimming() {
rt::testing::check(|| {
let undo = KeyEvent { code: b'z' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS };
let redo = KeyEvent { code: b'y' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS };
let del = KeyEvent { code: heme_terminal::KEY_DELETE, mods: 0, kind: heme_terminal::KEY_PRESS };
let key_cases: [(Str, u64, KeyEvent, Str, u64, u64); 8] = [(Str::lit("中ab"), 3, del, Str::lit("ab"), 0, 0), (Str::lit("abcd"), 3, del, Str::lit("acd"), 1, 1), (Str::lit("\u{1F1FA}x\u{1F1F8}"), 2, del, Str::lit("\u{1F1FA}\u{1F1F8}"), 8, 4), (Str::lit("中ab"), 2, KeyEvent { code: heme_terminal::KEY_BACKSPACE, mods: 0, kind: heme_terminal::KEY_PRESS }, Str::lit("ab"), 0, 3), (Str::lit("abcd"), 2, KeyEvent { code: b'X' as u32, mods: 0, kind: heme_terminal::KEY_PRESS }, Str::lit("abXcd"), 3, 2), (Str::lit("ab cd"), 3, KeyEvent { code: b'k' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }, Str::lit("ab"), 2, 2), (Str::lit("ab cd"), 2, KeyEvent { code: b'u' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }, Str::lit("cd"), 0, 3), (Str::lit("ab cd"), 0, KeyEvent { code: b'w' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }, Str::lit("ab "), 3, 5)];
for (seed, steps, key, want, after_c, undo_c) in key_cases.iter() {
let mut s = TextInputState::single_line().with_text(rt::owned(&seed));
for _ in 0..*steps {
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_LEFT, mods: 0, kind: heme_terminal::KEY_PRESS });
}
assert!(s.handle_key(*key) == InputAction::Changed);
assert_eq!(&*s.text(), AsRef::<str>::as_ref(&want));
assert_eq!(s.caret(), *after_c);
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_END, mods: 0, kind: heme_terminal::KEY_PRESS });
assert!(s.handle_key(undo) == InputAction::Changed);
assert_eq!(&*s.text(), AsRef::<str>::as_ref(&seed));
assert_eq!(s.caret(), *undo_c);
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_HOME, mods: 0, kind: heme_terminal::KEY_PRESS });
assert!(s.handle_key(redo) == InputAction::Changed);
assert_eq!(&*s.text(), AsRef::<str>::as_ref(&want));
assert_eq!(s.caret(), *after_c);
}
let ranges: [(Str, u64, u64, Str, Str, u64, u64); 3] = [(Str::lit("abcdef"), 1, 4, Str::lit("XY"), Str::lit("aXYef"), 3, 4), (Str::lit("abcdef"), 4, 1, Str::lit("XY"), Str::lit("aXYef"), 3, 1), (Str::lit("one two"), 4, 0, Str::new(), Str::lit("two"), 0, 0)];
for (seed, from, to, repl, want, after_c, undo_c) in ranges.iter() {
let mut s = TextInputState::single_line().with_text(rt::owned(&seed));
assert!(s.replace_range(*from, *to, repl));
assert_eq!(&*s.text(), AsRef::<str>::as_ref(&want));
assert_eq!(s.caret(), *after_c);
assert!(s.handle_key(undo) == InputAction::Changed);
assert_eq!(&*s.text(), AsRef::<str>::as_ref(&seed));
assert_eq!(s.caret(), *undo_c);
assert!(s.handle_key(redo) == InputAction::Changed);
assert_eq!(&*s.text(), AsRef::<str>::as_ref(&want));
assert_eq!(s.caret(), *after_c);
}
let limit = heme_ui_doc::HistoryLimit { edits: 2, bytes: 16 };
let mut t = TextInputState::single_line().with_history_limit(limit).with_text(Str::lit("abcd"));
let seq: [u32; 6] = [heme_terminal::KEY_HOME, heme_terminal::KEY_DELETE, heme_terminal::KEY_END, heme_terminal::KEY_BACKSPACE, heme_terminal::KEY_HOME, heme_terminal::KEY_DELETE];
for &code in seq.iter() {
let _ = t.handle_key(KeyEvent { code, mods: 0, kind: heme_terminal::KEY_PRESS });
}
assert_eq!(&*t.text(), "c");
assert_eq!(t.undo_len(), 2);
let replay: [(KeyEvent, InputAction, Str, u64); 5] = [(undo, InputAction::Changed, Str::lit("bc"), 0), (undo, InputAction::Changed, Str::lit("bcd"), 3), (undo, InputAction::None, Str::lit("bcd"), 3), (redo, InputAction::Changed, Str::lit("bc"), 2), (redo, InputAction::Changed, Str::lit("c"), 0)];
for (key, act, want, caret) in replay.iter() {
assert!(t.handle_key(*key) == *act);
assert_eq!(&*t.text(), AsRef::<str>::as_ref(&want));
assert_eq!(t.caret(), *caret);
}
Ok(())
});
}
