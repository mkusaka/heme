//! `apps/bpm/bpm_tests.blood`.
use crate::*;

pub(crate) fn row(pid: u32, ppid: u32, name: &str, cpu: u64, rss: u64, start: i64) -> Row {
Row { pid, ppid, uid: 1000, ruid: 1000, kind: Kind::User, user: Str::lit("alice"), state: State::Sleeping, threads: 1, cpu_tenths: cpu, rss_bytes: rss, mem_tenths: rss / 1000, start_unix: start, elapsed_secs: 10, name: rt::owned(&name), args: vec![rt::owned(&name), Str::lit("--flag")], start_usec: 0 }
}

pub(crate) fn sample() -> Vec<Row> {
vec![row(1, 0, "init", 0, 5000, 100), row(20, 1, "shell", 50, 9000, 200), row(31, 20, "editor", 300, 2000, 300), row(32, 20, "Builder", 900, 1000, 400), row(40, 1, "daemon", 10, 7000, 150)]
}

pub(crate) fn pids(rows: &[Row], lines: &[Line]) -> Vec<u32> {
let mut out: Vec<u32> = Vec::new();
for l in lines.iter() {
out.push(rows[l.row as usize].pid);
}
out
}

pub(crate) fn order(rows: &[Row], opts: &ViewOpts) -> Vec<u32> {
let lines: Vec<Line> = arrange(rows, opts);
pids(rows, &lines)
}

#[test]
fn the_default_sort_is_busiest_first_ties_by_pid() {
rt::testing::check(|| {
let rows: Vec<Row> = sample();
let lines: Vec<Line> = arrange(&rows, &ViewOpts { sort: SortKey::Cpu, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 });
assert!(pids(&rows, &lines) == vec![32, 31, 20, 40, 1]);
Ok(())
});
}

#[test]
fn each_sort_key_orders_its_way_and_reverse_flips_it() {
rt::testing::check(|| {
let rows: Vec<Row> = sample();
assert!(order(&rows, &ViewOpts { sort: SortKey::Mem, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }) == vec![20, 40, 1, 31, 32]);
assert!(order(&rows, &ViewOpts { sort: SortKey::Pid, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }) == vec![1, 20, 31, 32, 40]);
assert!(order(&rows, &ViewOpts { sort: SortKey::Name, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }) == vec![32, 40, 31, 1, 20]);
assert!(order(&rows, &ViewOpts { sort: SortKey::Start, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }) == vec![32, 31, 20, 40, 1]);
assert!(order(&rows, &ViewOpts { sort: SortKey::Pid, reverse: true, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }) == vec![40, 32, 31, 20, 1]);
Ok(())
});
}

#[test]
fn hiding_the_kernel_drops_kernel_threads_in_a_flat_list_and_in_the_tree() {
rt::testing::check(|| {
let mut rows: Vec<Row> = sample();
rows[4].kind = Kind::Kernel;
assert!(order(&rows, &ViewOpts { sort: SortKey::Pid, kernel: KernelView::Hide, reverse: false, filter: Str::new(), layout: Layout::Flat, own: 0 }) == vec![1, 20, 31, 32]);
assert!(order(&rows, &ViewOpts { sort: SortKey::Pid, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }) == vec![1, 20, 31, 32]);
assert_eq!(order(&rows, &ViewOpts { sort: SortKey::Pid, kernel: KernelView::Show, reverse: false, filter: Str::new(), layout: Layout::Flat, own: 0 }).len() as u64, 5);
assert!(order(&rows, &ViewOpts { layout: Layout::Tree, kernel: KernelView::Hide, sort: SortKey::Cpu, reverse: false, filter: Str::new(), own: 0 }) == vec![1, 20, 32, 31]);
Ok(())
});
}

#[test]
fn hiding_the_kernel_keeps_kernel_ancestors_out_of_the_tree_and_promotes_their_children() {
rt::testing::check(|| {
let mut rows: Vec<Row> = vec![row(0, 0, "kernel_task", 0, 0, 0), row(1, 0, "launchd", 0, 1000, 10), row(2, 1, "khelper", 0, 0, 20), row(3, 2, "worker", 10, 500, 30), row(4, 1, "shell", 5, 500, 40)];
rows[0].kind = Kind::Kernel;
rows[2].kind = Kind::Kernel;
let lines: Vec<Line> = arrange(&rows, &ViewOpts { layout: Layout::Tree, sort: SortKey::Pid, kernel: KernelView::Hide, reverse: false, filter: Str::new(), own: 0 });
assert!(pids(&rows, &lines) == vec![1, 4, 3]);
assert!(lines[0].depth == 0 && lines[0].guide == "");
assert!(lines[1].depth == 1 && lines[1].guide == "└─");
assert!(lines[2].depth == 0 && lines[2].guide == "");
let filtered: Vec<Line> = arrange(&rows, &ViewOpts { layout: Layout::Tree, kernel: KernelView::Hide, filter: Str::lit("shell"), sort: SortKey::Cpu, reverse: false, own: 0 });
assert!(pids(&rows, &filtered) == vec![1, 4]);
assert!(filtered[0].depth == 0 && filtered[0].guide == "");
assert!(order(&rows, &ViewOpts { layout: Layout::Tree, sort: SortKey::Pid, kernel: KernelView::Show, reverse: false, filter: Str::new(), own: 0 }) == vec![0, 1, 2, 3, 4]);
Ok(())
});
}

#[test]
fn a_filter_never_matches_bpm_itself_and_without_a_filter_bpm_is_listed() {
rt::testing::check(|| {
let rows: Vec<Row> = sample();
assert!(rt::vec_::contains(&order(&rows, &ViewOpts { filter: Str::lit("32"), sort: SortKey::Cpu, reverse: false, layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }), &32));
assert!(!rt::vec_::contains(&order(&rows, &ViewOpts { filter: Str::lit("32"), own: 32, sort: SortKey::Cpu, reverse: false, layout: Layout::Flat, kernel: KernelView::Hide }), &32));
assert_eq!(order(&rows, &ViewOpts { sort: SortKey::Pid, own: 32, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide }).len() as u64, 5);
Ok(())
});
}

#[test]
fn the_sort_key_cycles_through_every_key_and_back() {
rt::testing::check(|| {
assert!(SortKey::Cpu.next() == SortKey::Mem);
assert!(SortKey::Mem.next() == SortKey::Pid);
assert!(SortKey::Pid.next() == SortKey::Name);
assert!(SortKey::Name.next() == SortKey::Start);
assert!(SortKey::Start.next() == SortKey::Cpu);
assert!(sort_key_named("name") == Some(SortKey::Name));
assert!(matches!(sort_key_named("bogus"), None));
Ok(())
});
}

#[test]
fn the_filter_matches_name_command_user_and_exact_pid_ignoring_ascii_case() {
rt::testing::check(|| {
let rows: Vec<Row> = sample();
assert!(order(&rows, &ViewOpts { filter: Str::lit("BUILD"), sort: SortKey::Cpu, reverse: false, layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }) == vec![32]);
assert_eq!(order(&rows, &ViewOpts { filter: Str::lit("--flag"), sort: SortKey::Cpu, reverse: false, layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }).len() as u64, 5);
assert!(order(&rows, &ViewOpts { filter: Str::lit("40"), sort: SortKey::Cpu, reverse: false, layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }) == vec![40]);
assert_eq!(order(&rows, &ViewOpts { filter: Str::lit("nothing"), sort: SortKey::Cpu, reverse: false, layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }).len() as u64, 0);
Ok(())
});
}

#[test]
fn the_tree_puts_children_under_parents_with_guides_siblings_in_sort_order() {
rt::testing::check(|| {
let rows: Vec<Row> = sample();
let lines: Vec<Line> = arrange(&rows, &ViewOpts { layout: Layout::Tree, sort: SortKey::Cpu, reverse: false, filter: Str::new(), kernel: KernelView::Hide, own: 0 });
assert!(pids(&rows, &lines) == vec![1, 20, 32, 31, 40]);
assert!(lines[0].guide == "" && lines[0].depth == 0);
assert_eq!(&*lines[1].guide, "├─");
assert!(lines[2].guide == "│ ├─" && lines[2].depth == 2);
assert_eq!(&*lines[3].guide, "│ └─");
assert_eq!(&*lines[4].guide, "└─");
Ok(())
});
}

#[test]
fn a_filtered_tree_keeps_the_ancestors_of_every_match() {
rt::testing::check(|| {
let rows: Vec<Row> = sample();
let lines: Vec<Line> = arrange(&rows, &ViewOpts { layout: Layout::Tree, filter: Str::lit("editor"), sort: SortKey::Cpu, reverse: false, kernel: KernelView::Hide, own: 0 });
assert!(pids(&rows, &lines) == vec![1, 20, 31]);
Ok(())
});
}

#[test]
fn a_process_that_is_its_own_parent_or_has_none_in_the_table_is_a_root() {
rt::testing::check(|| {
let rows: Vec<Row> = vec![row(5, 5, "self", 0, 0, 0), row(6, 999, "orphan", 0, 0, 0)];
let lines: Vec<Line> = arrange(&rows, &ViewOpts { layout: Layout::Tree, sort: SortKey::Pid, reverse: false, filter: Str::new(), kernel: KernelView::Hide, own: 0 });
assert!(pids(&rows, &lines) == vec![5, 6]);
Ok(())
});
}

#[test]
fn visible_text_escapes_controls_escape_sequences_c1_and_bidi_overrides() {
rt::testing::check(|| {
assert_eq!(&*visible("plain name"), "plain name");
assert_eq!(&*visible("a\x1b]0;pwn\x07b"), "a\\e]0;pwn\\x07b");
assert_eq!(&*visible("x\ny\tz\r"), "x\\ny\\tz\\r");
assert_eq!(&*visible("back\\slash"), "back\\\\slash");
assert_eq!(&*visible("c1:\u{9b}31m"), "c1:\\u{009b}31m");
assert_eq!(&*visible("rtl\u{202e}gpj.exe"), "rtl\\u{202e}gpj.exe");
assert_eq!(&*visible("del\u{7f}"), "del\\x7f");
assert_eq!(&*visible("héllo ✓"), "héllo ✓");
Ok(())
});
}

#[test]
fn no_escaped_name_holds_a_byte_a_terminal_acts_on() {
rt::testing::check(|| {
let evil: Str = Str::lit("\x1b[2J\x1b]52;c;aGk=\x07\u{9b}6n\u{2028}\x00");
let v_text__ = visible(&evil);
let v = v_text__.as_bytes();
for &b in v.iter() {
assert!(b >= 0x20 && b != 0x7F);
}
assert!(!visible(&evil).contains("\u{9b}"));
Ok(())
});
}

pub(crate) fn json_of(rows: &[Row], lines: &[Line]) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(1024);
render_json(rows, lines, &mut out);
out
}

#[test]
fn the_json_snapshot_parses_and_hands_back_the_exact_name_a_process_chose() {
rt::testing::check(|| {
let evil: Str = Str::lit("x\x1b]0;pwn\x07\"q\"\\\u{202e}\n");
let rows: Vec<Row> = vec![row(7, 1, &evil, 1234, 4096, 99)];
let lines: Vec<Line> = arrange(&rows, &ViewOpts { sort: SortKey::Cpu, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 });
let out: Bytes = json_of(&rows, &lines);
for &b in (&out).iter() {
assert!((b >= 0x20 || b == b'\n'));
}
let v: Value = rt::json::decode_value_bytes(&out, 16)?;
let first: Value = v.at(0)?;
assert!(first.get("name")? == Value::Str(evil.clone()));
assert!(matches!(first.get("pid")?, Value::Number(..)));
assert!(matches!(first.get("ruid")?, Value::Number(..)));
let args: Value = first.get("args")?;
assert!(args.at(0)? == Value::Str(evil.clone()));
assert!(bytes_to_str(&out)?.contains("\"cpu_percent\":123.4"));
Ok(())
});
}

#[test]
fn an_empty_json_snapshot_is_an_empty_array() {
rt::testing::check(|| {
let rows: Vec<Row> = Vec::new();
let out: Bytes = json_of(&rows, &[]);
assert_eq!(&*bytes_to_str(&out)?, "[]\n");
Ok(())
});
}

#[test]
fn the_plain_snapshot_escapes_names_and_keeps_the_whole_command() {
rt::testing::check(|| {
let long: Str = Str::lit("a-very-long-argument-that-would-never-fit-a-terminal-row-anywhere-near-eighty-cells-wide-at-all");
let rows: Vec<Row> = vec![row(7, 1, "evil\x1b[31m", 0, 0, 0), row(8, 1, &long, 0, 0, 0)];
let lines: Vec<Line> = arrange(&rows, &ViewOpts { sort: SortKey::Pid, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 });
let mut out: Bytes = Bytes::with_capacity(512);
render_plain(&rows, &lines, &mut out);
let text: Str = bytes_to_str(&out)?;
assert!(text.starts_with("PID USER    CPU%  MEM%"));
assert!(text.contains("evil\\e[31m --flag\n"));
assert!(text.contains(&*long));
assert!(!text.contains("\x1b"));
Ok(())
});
}

#[test]
fn numbers_print_the_way_the_columns_expect() {
rt::testing::check(|| {
assert_eq!(&*tenths_str(998), "99.8");
assert_eq!(&*tenths_str(5), "0.5");
assert_eq!(&*bytes_str(512), "512B");
assert_eq!(&*bytes_str(6_815_744), "6.5M");
assert_eq!(&*bytes_str(622_854_144), "594M");
assert_eq!(&*bytes_str(1024 * 1024 * 1024 * 2 + 1024 * 1024 * 210), "2.2G");
assert_eq!(&*elapsed_str(59), "00:59");
assert_eq!(&*elapsed_str(3_723), "01:02:03");
assert_eq!(&*elapsed_str(90_061), "1-01:01:01");
Ok(())
});
}

#[test]
fn flags_decode_into_a_plan_and_bad_ones_are_refused() {
rt::testing::check(|| {
let c: Cli = heme_cli::parse_versioned::<Cli>("hpm", VERSION, &vec![Str::lit("--sort"), Str::lit("mem"), Str::lit("--reverse"), Str::lit("--tree"), Str::lit("--filter"), Str::lit("ssh"), Str::lit("--json")])?;
let p: Plan = plan_of(&c)?;
assert!(p.view.sort == SortKey::Mem && p.view.reverse && p.view.layout == Layout::Tree);
assert_eq!(&*p.view.filter, "ssh");
assert!(p.out == Output::Json);
let bad: Cli = heme_cli::parse_versioned::<Cli>("hpm", VERSION, &vec![Str::lit("--sort"), Str::lit("colour")])?;
let refused: bool = match 'try_4: {
let _ = match plan_of(&bad) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage) => true, };
assert!(refused);
Ok(())
});
}

// ── TUI ──
pub(crate) fn key(c: u32) -> heme_terminal::Event {
heme_terminal::Event::Key { code: c, mods: 0, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None }
}

pub(crate) fn ui_with(rows: Vec<Row>) -> Ui {
let mut u: Ui = Ui { view: ViewOpts { sort: SortKey::Cpu, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }, height: 12, rows: Vec::new(), kernel_count: 0, pid_index: rt::Map::new(), lines: Vec::new(), totals: Totals { cpu_tenths: 0, mem_used: 0, mem_total: 0 }, load: None, cursor: 0, scroll: 0, sel: None, modal: Modal::None, status: None, width: 80, pane: Pane::List, detail: None, pal: palette_dark(), home: Str::new() };
u.set_rows(rows, Totals { cpu_tenths: 125, mem_used: 1u64 << 30, mem_total: 1u64 << 32 }, Some((52, 120, 300)));
u
}

pub(crate) fn screen_row(g: &heme_terminal::Grid, y: u64) -> Str {
let mut s: Str = Str::new();
for x in 0..g.cols {
s.push_str(&heme_terminal::cell_text(g, x, y));
}
s
}

#[test]
fn keys_move_the_cursor_which_follows_its_pid_through_a_re_sort() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
assert!(matches!(u.sel, None));
assert!(u.cursor_pid() == Some(32));
assert!(u.on_event(key(b'j' as u32)) == Act::Stay);
assert!(u.sel == Some(31));
let _ = u.on_event(key(b's' as u32));
assert!(u.view.sort == SortKey::Mem);
assert!(u.sel == Some(31));
assert_eq!(u.rows[u.lines[u.cursor as usize].row as usize].pid, 31);
let _ = u.on_event(key(heme_terminal::KEY_END));
assert_eq!(u.cursor, 4);
let _ = u.on_event(key(b'g' as u32));
assert!(u.cursor == 0 && matches!(u.sel, None));
let _ = u.on_event(key(b't' as u32));
assert!(u.view.layout == Layout::Tree);
Ok(())
});
}

#[test]
fn an_untouched_cursor_stays_on_the_top_row_through_a_re_sort() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
let mut rows: Vec<Row> = sample();
rows[4].cpu_tenths = 5000;
let t: Totals = u.totals;
u.set_rows(rows, t, None);
assert_eq!(u.cursor, 0);
assert!(u.cursor_pid() == Some(40));
Ok(())
});
}

#[test]
fn a_pinned_process_that_exits_hands_the_cursor_to_its_neighbour() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
let _ = u.on_event(key(b'j' as u32));
assert!(u.sel == Some(31));
let mut rows: Vec<Row> = sample();
let _ = swap_remove_at(&mut rows, 2)?;
let t: Totals = u.totals;
u.set_rows(rows, t, None);
assert_eq!(u.cursor, 1);
assert!(u.sel == u.cursor_pid());
Ok(())
});
}

#[test]
fn typing_a_filter_narrows_the_list_and_esc_clears_it() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
let _ = u.on_event(key(b'/' as u32));
assert!(u.modal == Modal::Filter);
let _ = u.on_event(key(b'e' as u32));
let _ = u.on_event(key(b'd' as u32));
assert_eq!(&*u.view.filter, "ed");
assert_eq!(u.lines.len() as u64, 1);
let _ = u.on_event(key(heme_terminal::KEY_BACKSPACE));
assert_eq!(&*u.view.filter, "e");
let _ = u.on_event(key(0x1B));
let _ = u.on_event(key(heme_terminal::KEY_ESCAPE));
assert!(u.view.filter == "" && u.modal == Modal::None);
assert_eq!(u.lines.len() as u64, 5);
Ok(())
});
}

#[test]
fn a_filter_never_takes_a_control_character() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
let _ = u.on_event(key(b'/' as u32));
let _ = u.on_event(key(0x9B));
let _ = u.on_event(key(0x202E));
assert_eq!(&*u.view.filter, "");
Ok(())
});
}

#[test]
fn the_signal_box_picks_a_signal_and_sends_it_to_the_selected_pid() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
let s400: StartTime = StartTime { secs: 400, usec: 0 };
let _ = u.on_event(key(b'x' as u32));
assert!(u.modal == (Modal::Signal { pid: 32, start: s400, choice: 0 }));
let _ = u.on_event(key(heme_terminal::KEY_DOWN));
assert!(u.on_event(key(heme_terminal::KEY_ENTER)) == (Act::Send { pid: 32, start: s400, sig: Signal::Kill }));
assert!(u.modal == Modal::None);
let _ = u.on_event(key(b'x' as u32));
let _ = u.on_event(key(b'5' as u32));
assert!(u.on_event(key(heme_terminal::KEY_ENTER)) == (Act::Send { pid: 32, start: s400, sig: Signal::Stop }));
let _ = u.on_event(key(b'x' as u32));
assert!(u.on_event(key(heme_terminal::KEY_ESCAPE)) == Act::Stay);
assert!(u.modal == Modal::None);
let _ = u.on_event(key(b'x' as u32));
assert!(u.on_event(key(b'n' as u32)) == Act::Stay);
assert!(u.modal == Modal::None);
Ok(())
});
}

#[test]
fn q_esc_and_ctrl_c_quit() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
assert!(u.on_event(key(b'q' as u32)) == Act::Quit);
assert!(u.on_event(key(heme_terminal::KEY_ESCAPE)) == Act::Quit);
assert!(u.on_event(heme_terminal::Event::Key { code: b'c' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None }) == Act::Quit);
Ok(())
});
}

pub(crate) fn mod_key(code: u32, mods: u8) -> heme_terminal::Event {
heme_terminal::Event::Key { code, mods, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None }
}

#[test]
fn chord_modifiers_do_not_trigger_bpm_shortcuts_filter_text_or_signal_confirm() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
let s400: StartTime = StartTime { secs: 400, usec: 0 };
// List shortcuts ignore Ctrl/Alt/Super chords (including legacy LF decoded as Ctrl-J).
assert!(u.on_event(mod_key(b'q' as u32, heme_terminal::MOD_CTRL)) == Act::Stay);
assert!(u.on_event(mod_key(b'q' as u32, heme_terminal::MOD_ALT)) == Act::Stay);
assert!(u.on_event(mod_key(b'j' as u32, heme_terminal::MOD_CTRL)) == Act::Stay);
assert!(u.on_event(mod_key(b'x' as u32, heme_terminal::MOD_CTRL)) == Act::Stay);
assert!(u.on_event(mod_key(b'x' as u32, heme_terminal::MOD_SUPER)) == Act::Stay);
assert!(u.cursor == 0 && u.modal == Modal::None);
// Shift and lock modifiers remain allowed for shifted bindings.
assert!(u.on_event(mod_key(b'G' as u32, heme_terminal::MOD_SHIFT)) == Act::Stay);
assert_eq!(u.cursor, u.lines.len() as u64 - 1);
assert!(u.on_event(mod_key(b'g' as u32, heme_terminal::MOD_NUM_LOCK)) == Act::Stay);
assert_eq!(u.cursor, 0);
// Filter ignores Ctrl/Alt letters and keeps shifted letters.
let _ = u.on_event(key(b'/' as u32));
let _ = u.on_event(mod_key(b'a' as u32, heme_terminal::MOD_CTRL));
let _ = u.on_event(mod_key(b'a' as u32, heme_terminal::MOD_ALT));
assert_eq!(&*u.view.filter, "");
let _ = u.on_event(mod_key(b'A' as u32, heme_terminal::MOD_SHIFT));
assert_eq!(&*u.view.filter, "A");
let _ = u.on_event(key(heme_terminal::KEY_ESCAPE));
// Signal modal ignores Ctrl-Y, Alt-Y, and Ctrl-J; plain y (even with NumLock) confirms.
let _ = u.on_event(key(b'x' as u32));
assert!(u.on_event(mod_key(b'y' as u32, heme_terminal::MOD_CTRL)) == Act::Stay);
assert!(u.on_event(mod_key(b'y' as u32, heme_terminal::MOD_ALT)) == Act::Stay);
assert!(u.on_event(mod_key(b'j' as u32, heme_terminal::MOD_CTRL)) == Act::Stay);
assert!(u.modal == (Modal::Signal { pid: 32, start: s400, choice: 0 }));
assert!(u.on_event(mod_key(b'y' as u32, heme_terminal::MOD_NUM_LOCK)) == (Act::Send { pid: 32, start: s400, sig: Signal::Term }));
Ok(())
});
}

#[test]
fn a_refused_signal_says_why_in_words() {
rt::testing::check(|| {
let (text, tone) = send_report(5, "x\x1b[2J", Signal::Term, Some(libc::EPERM));
assert!(tone == Tone::Error);
assert!(text.contains("not permitted"));
assert!(!text.contains("\x1b"));
let (unsup, tu) = send_report(5, "sleep", Signal::Stop, Some(libc::ENOTSUP));
assert!(tu == Tone::Error && unsup.contains("not supported") && unsup.contains("ENOTSUP"));
let (ok, t2) = send_report(5, "sleep", Signal::Kill, None);
assert!(ok == "sent KILL to 5 sleep" && t2 == Tone::Info);
Ok(())
});
}

#[test]
fn the_frame_is_flush_column_names_first_rows_edge_to_edge_footer_last_names_escaped() {
rt::testing::check(|| {
let mut rows: Vec<Row> = sample();
rows.push(row(66, 1, "pwn\x1b]0;owned\x07", 0, 0, 0));
let u: Ui = ui_with(rows);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(120, 12);
paint(&mut g, &u);
let top: Str = screen_row(&g, 0);
assert!(top.starts_with("     pid  user"));
assert!(top.contains("cpu ↓") && top.contains("command"));
assert!(!top.contains("sort"));
let mut all: Str = Str::new();
for y in 0..12u64 {
all.push_str(&screen_row(&g, y));
}
for &ch in ["╭", "╮", "╰", "╯", "│", "┐", "└"].iter() {
assert!(!all.contains(ch));
}
assert_eq!(LIST_TOP, 1);
assert!(screen_row(&g, 1).starts_with("▍     32  alice"));
assert!(screen_row(&g, 1).contains("Builder --flag"));
assert!(!screen_row(&g, 11).contains("load"));
assert!(screen_row(&g, 11).contains("↑↓ move"));
assert!(screen_row(&g, 11).ends_with("1/6 "));
assert!(all.contains("pwn\\e]0;owned\\x07"));
assert!(!all.contains("\x1b"));
Ok(())
});
}

#[test]
fn the_footer_adds_the_totals_only_where_they_fit_and_keeps_a_kept_filter_in_view() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
u.resize(200, 12);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(200, 12);
paint(&mut g, &u);
let foot: Str = screen_row(&g, 11);
assert!(foot.contains("cpu 12.5%   mem 1.0G/4.0G   load 0.52 1.20 3.00   1/5 "));
let _ = u.on_event(key(b'/' as u32));
let _ = u.on_event(key(b'b' as u32));
let _ = u.on_event(key(heme_terminal::KEY_ENTER));
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(200, 12);
paint(&mut g2, &u);
assert!(screen_row(&g2, 11).starts_with("/ b   ↑↓ move"));
Ok(())
});
}

#[test]
fn the_selected_row_is_tinted_edge_to_edge_with_a_marker() {
rt::testing::check(|| {
let u: Ui = ui_with(sample());
let mut g: heme_terminal::Grid = heme_terminal::new_grid(120, 12);
paint(&mut g, &u);
assert_eq!(&*heme_terminal::cell_text(&g, 0, LIST_TOP), "▍");
assert!(heme_terminal::cell_style(&g, 119, LIST_TOP).bg == u.pal.sel);
assert!(heme_terminal::cell_style(&g, 119, LIST_TOP + 1).bg == heme_terminal::Color::Default);
Ok(())
});
}

#[test]
fn no_color_paints_only_the_terminal_s_own_colours_the_selection_reversed() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
u.pal = palette_mono();
let mut g: heme_terminal::Grid = heme_terminal::new_grid(120, 12);
paint(&mut g, &u);
for y in 0..12u64 {
for x in 0..120u64 {
let st: heme_terminal::Style = heme_terminal::cell_style(&g, x, y);
assert!(st.fg == heme_terminal::Color::Default && st.bg == heme_terminal::Color::Default);
}
}
assert!(heme_terminal::attr_has(heme_terminal::cell_style(&g, 5, LIST_TOP).attr, heme_terminal::ATTR_REVERSE));
Ok(())
});
}

#[test]
fn a_light_terminal_background_switches_to_the_light_palette() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
let _ = u.on_event(heme_terminal::Event::Background { light: true, rgb: Some(0xFFFFFF) });
assert!(u.pal.sel == palette_light().sel);
u.pal = palette_mono();
let _ = u.on_event(heme_terminal::Event::Background { light: false, rgb: None });
assert!(u.pal.mono);
Ok(())
});
}

#[test]
fn the_signal_picker_sits_in_the_footer_names_its_target_and_pins_it() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
let _ = u.on_event(key(b'x' as u32));
assert!(u.sel == Some(32));
let _ = u.on_event(key(heme_terminal::KEY_RIGHT));
let mut g: heme_terminal::Grid = heme_terminal::new_grid(120, 16);
u.resize(120, 16);
paint(&mut g, &u);
let foot: Str = screen_row(&g, 15);
assert!(foot.contains("signal Builder 32"));
assert!(foot.contains(" TERM ") && foot.contains(" KILL ") && foot.contains(" CONT "));
let mut rows: Vec<Row> = sample();
rows[0].cpu_tenths = 9999;
let t: Totals = u.totals;
u.set_rows(rows, t, None);
assert!(u.cursor_pid() == Some(32));
assert!(u.on_event(key(heme_terminal::KEY_ENTER)) == (Act::Send { pid: 32, start: StartTime { secs: 400, usec: 0 }, sig: Signal::Kill }));
Ok(())
});
}

#[test]
fn a_picker_whose_process_exited_refuses_to_send_and_says_so() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
let _ = u.on_event(key(b'x' as u32));
let mut rows: Vec<Row> = sample();
let _ = swap_remove_at(&mut rows, 3)?;
let t: Totals = u.totals;
u.set_rows(rows, t, None);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(120, 12);
paint(&mut g, &u);
assert!(screen_row(&g, 11).contains("signal gone 32"));
assert!(u.on_event(key(heme_terminal::KEY_ENTER)) == Act::Stay);
assert!(u.status == Some((Str::from(NOTHING_SENT), Tone::Error)));
assert!(u.modal == Modal::None);
Ok(())
});
}

#[test]
fn a_picker_whose_pid_now_names_a_newer_process_refuses_with_y_too() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
let _ = u.on_event(key(b'x' as u32));
let mut rows: Vec<Row> = sample();
rows[3].start_unix = 999;
let t: Totals = u.totals;
u.set_rows(rows, t, None);
assert!(u.on_event(key(b'y' as u32)) == Act::Stay);
assert!(u.status == Some((Str::from(NOTHING_SENT), Tone::Error)));
Ok(())
});
}

/// A process table where pid 32 started at 400 and every signal is refused with EPERM, so a test
/// can tell a signal that was attempted from one that was never sent.
pub struct FakeProcs;
impl FakeProcs {
pub fn provide() -> rt::service::Provided {
PROCS.provide_fixed(&(&Self as &dyn Procs))
}
}
impl Procs for FakeProcs {
fn read(&self) -> Result<Reading, IoError> {
Err(rt::sys::io_of(libc::ENOSYS, "fake"))
}
fn users(&self) -> Map<u64, Str> {
rt::Map::new()
}
fn signal(&self, pid: u32, sig: Signal) -> Result<(), Errno> {
let _ = pid;
let _ = sig;
Err(Errno { code: libc::EPERM })
}
fn detail(&self, pid: u32) -> Detail {
let _ = pid;
Detail { cwd: None, exe: None, fds: None, listening: Vec::new(), files: Vec::new() }
}
fn start_time(&self, pid: u32) -> Option<StartTime> {
if pid == 32 {
Some(StartTime { secs: 400, usec: 0 })
} else if pid == 33 {
Some(StartTime { secs: 400, usec: 250_000 })
} else {
None
}
}
}

#[test]
fn sending_re_reads_the_start_time_and_refuses_a_pid_that_changed_hands() {
rt::testing::check(|| {
{
let _layer_10 = FakeProcs::provide();

let (sent, tone) = send_checked(32, StartTime { secs: 400, usec: 0 }, Signal::Term, "Builder");
assert!(tone == Tone::Error && sent.contains("not permitted"));
let (reused, t2) = send_checked(32, StartTime { secs: 401, usec: 0 }, Signal::Term, "Builder");
assert!(reused == NOTHING_SENT && t2 == Tone::Error);
let (sub_ok, t3) = send_checked(33, StartTime { secs: 400, usec: 250_000 }, Signal::Term, "Worker");
assert!(t3 == Tone::Error && sub_ok.contains("not permitted"));
let (sub_reused, t4) = send_checked(33, StartTime { secs: 400, usec: 250_001 }, Signal::Term, "Worker");
assert!(sub_reused == NOTHING_SENT && t4 == Tone::Error);
let (gone, _t5) = send_checked(77, StartTime { secs: 1, usec: 0 }, Signal::Kill, "x");
assert_eq!(&*gone, NOTHING_SENT);
Ok(())
}
});
}

#[test]
fn the_filter_prompt_takes_the_footer() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
let _ = u.on_event(key(b'/' as u32));
let _ = u.on_event(key(b'e' as u32));
let mut g: heme_terminal::Grid = heme_terminal::new_grid(120, 12);
paint(&mut g, &u);
assert!(screen_row(&g, 11).starts_with("/ e▏"));
Ok(())
});
}

#[test]
fn k_hides_and_shows_kernel_threads_and_its_hint_counts_the_hidden_ones() {
rt::testing::check(|| {
let mut rows: Vec<Row> = sample();
rows[4].kind = Kind::Kernel;
let mut u: Ui = Ui { view: ViewOpts { kernel: KernelView::Hide, sort: SortKey::Cpu, reverse: false, filter: Str::new(), layout: Layout::Flat, own: 0 }, height: 12, rows: Vec::new(), kernel_count: 0, pid_index: rt::Map::new(), lines: Vec::new(), totals: Totals { cpu_tenths: 0, mem_used: 0, mem_total: 0 }, load: None, cursor: 0, scroll: 0, sel: None, modal: Modal::None, status: None, width: 80, pane: Pane::List, detail: None, pal: palette_dark(), home: Str::new() };
u.set_rows(rows, Totals { cpu_tenths: 0, mem_used: 0, mem_total: 1 }, None);
assert_eq!(u.lines.len() as u64, 4);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(120, 12);
paint(&mut g, &u);
assert!(screen_row(&g, 11).contains("K kernel (1 hidden)"));
assert!(screen_row(&g, 11).ends_with("1/4 "));
let _ = u.on_event(key(b'K' as u32));
assert_eq!(u.lines.len() as u64, 5);
Ok(())
});
}

#[test]
fn columns_give_way_as_the_window_narrows_the_command_keeping_room() {
rt::testing::check(|| {
assert!(cols_for(200) == (Cols { threads: true, elapsed: true, user_w: 10 }));
assert!(cols_for(95) == (Cols { threads: false, elapsed: true, user_w: 8 }));
assert!(cols_for(80) == (Cols { threads: false, elapsed: false, user_w: 8 }));
let mut u: Ui = ui_with(sample());
for &w in [80u64, 100, 124, 150, 240].iter() {
let mut g: heme_terminal::Grid = heme_terminal::new_grid(w, 12);
u.resize(w, 12);
paint(&mut g, &u);
let line: Str = screen_row(&g, LIST_TOP);
assert!(line.contains("Builder"));
}
Ok(())
});
}

#[test]
fn a_command_splits_into_a_dim_directory_a_bright_name_and_dim_arguments() {
rt::testing::check(|| {
assert!(split_program("/usr/bin/nvim") == (Str::lit("/usr/bin/"), Str::lit("nvim")));
assert!(split_program("nvim") == (Str::new(), Str::lit("nvim")));
assert!(split_program("sshd: alice [priv]") == (Str::new(), Str::lit("sshd: alice [priv]")));
assert!(split_program("/tmp/x\x1b[2J/evil") == (Str::lit("/tmp/x\\e[2J/"), Str::lit("evil")));
assert!(program_and_args(&vec![Str::lit("/opt/chrome/chrome --type=renderer --x")]) == (Str::lit("/opt/chrome/chrome"), Str::lit("--type=renderer --x")));
assert!(program_and_args(&vec![Str::lit("sshd: alice [priv]")]) == (Str::lit("sshd: alice [priv]"), Str::new()));
let app: Str = Str::lit("/System/Applications/Utilities/Activity Monitor.app/Contents/MacOS/Activity Monitor");
assert!(program_and_args(&vec![app.clone()]) == (app.clone(), Str::new()));
assert!(split_program(&app) == (Str::lit("/System/Applications/Utilities/Activity Monitor.app/Contents/MacOS/"), Str::lit("Activity Monitor")));
assert!(split_program("sshd: /usr/bin/sshd") == (Str::new(), Str::lit("sshd: /usr/bin/sshd")));
assert!(split_program("C:\\Windows\\System32\\svchost.exe") == (Str::lit("C:\\\\Windows\\\\System32\\\\"), Str::lit("svchost.exe")));
assert!(split_program("C:\\tmp\\x\x1b[2J\\evil.exe") == (Str::lit("C:\\\\tmp\\\\x\\e[2J\\\\"), Str::lit("evil.exe")));
assert!(split_program("\\\\srv\\share\\app.exe") == (Str::lit("\\\\\\\\srv\\\\share\\\\"), Str::lit("app.exe")));
assert!(program_and_args(&vec![Str::lit("sleep"), Str::lit("30\n")]) == (Str::lit("sleep"), Str::lit("30\\n")));
assert_eq!(&*short_dir("/usr/bin/", 18), "/usr/bin/");
assert_eq!(&*short_dir("/home/alice/.bun/install/global/node_modules/bin/", 18), "/home/…/bin/");
assert_eq!(&*tilde_dir("/home/alice/.config/opencode-x64/", "/home/alice"), "~/.config/opencode-x64/");
assert_eq!(&*short_dir(&tilde_dir("/home/alice/.config/ai.opencode/cli/0.0.0-1365-x64/", "/home/alice"), 24), "~/…/0.0.0-1365-x64/");
assert_eq!(&*short_dir("/a/very-long-directory-name-here/", 12), "/a/ver…here/");
assert_eq!(&*tilde_dir("/home/other/bin/", "/home/alice"), "~other/bin/");
assert_eq!(&*tilde_dir("/home/aliceter/bin/", "/home/alice"), "~aliceter/bin/");
assert_eq!(&*tilde_dir("/usr/bin/", "/home/alice"), "/usr/bin/");
Ok(())
});
}

#[test]
fn user_names_and_ages_fit_their_columns() {
rt::testing::check(|| {
assert_eq!(&*fit("systemd-resolve", 10), "systemd-r…");
assert_eq!(&*fit("alice", 10), "alice");
assert_eq!(&*age_str(45), "45s");
assert_eq!(&*age_str(635), "10m35s");
assert_eq!(&*age_str(41_940), "11h39m");
assert_eq!(&*age_str(1_645_200), "19d01h");
assert_eq!(&*age_str(200 * 86400), "200d");
Ok(())
});
}

// ── snapshot, end to end ──
pub(crate) fn seed(path: &str, text: &str) -> Result<(), IoError> {
rt::sys::fs::write(path, &text.as_bytes().to_vec())
}

pub(crate) fn seed_proc(pid: u64, ppid: u64, comm: &str, cmdline: &str) -> Result<(), IoError> {
rt::sys::fs::make_dir_all(&rt::text(&[&"/proc/", &pid]))?;
seed(&rt::text(&[&"/proc/", &pid, &"/stat"]), &rt::text(&[&pid, &" (", &comm, &") S ", &ppid, &" 1 1 0 -1 0 0 0 0 0 5 5 0 0 20 0 1 0 100 0 0 0\n"]))?;
seed(&rt::text(&[&"/proc/", &pid, &"/status"]), "Uid:\t0\t0\t0\t0\nVmRSS:\t8 kB\n")?;
seed(&rt::text(&[&"/proc/", &pid, &"/cmdline"]), cmdline)
}

/// The Linux `/proc` reader over whatever `Fs` is provided, on any host: `SystemProcs` picks its
/// backend by the OS it runs on, so a macOS test run would read the real kernel instead of the
/// fixture.
pub struct MemProcs;
impl MemProcs {
pub fn provide() -> rt::service::Provided {
PROCS.provide_fixed(&(&Self as &dyn Procs))
}
}
impl Procs for MemProcs {
fn read(&self) -> Result<Reading, IoError> {
linux_reading(0, 2000)
}
fn users(&self) -> Map<u64, Str> {
let mut b: Bytes = Bytes::with_capacity(256);
match rt::sys::fs::read_into("/etc/passwd", &mut b) { Ok(()) => {}, Err(IoError { .. }) => b.clear(), };
parse_passwd(&b)
}
fn signal(&self, pid: u32, sig: Signal) -> Result<(), Errno> {
let _ = pid;
let _ = sig;
Err(Errno { code: libc::EPERM })
}
fn detail(&self, pid: u32) -> Detail {
linux_detail(pid)
}
fn start_time(&self, pid: u32) -> Option<StartTime> {
linux_start_time(pid)
}
}

#[test]
fn a_snapshot_run_reads_proc_and_prints_escaped_plain_text_and_valid_json() {
rt::testing::check(|| {
{
let _layer_12 = rt::sys::MemFs::provide();
let _layer_13 = rt::sys::clock::Fixed::provide();
let _layer_14 = rt::sys::stdio::Capture::provide();
let _layer_15 = rt::sys::env::Test::provide();
let _layer_16 = MemProcs::provide();

rt::sys::fs::make_dir_all("/proc")?;
rt::sys::fs::make_dir_all("/etc")?;
seed("/proc/stat", "cpu0 1\nbtime 1000\n")?;
seed("/proc/meminfo", "MemTotal: 1024 kB\n")?;
seed("/etc/passwd", "root:x:0:0::/root:/bin/sh\n")?;
seed_proc(1, 0, "init", "/sbin/init")?;
seed_proc(2, 1, "a) S 9 (\x1b[2J", "evil\x1b]0;t\x07")?;
rt::sys::fs::make_dir_all("/proc/3")?;
seed("/proc/3/stat", "3 (kworker/0:0) I 2 0 0 0 -1 2097152 0 0 0 0 0 0 0 0 20 0 1 0 100 0 0 0\n")?;
seed("/proc/3/status", "Uid:\t0\t0\t0\t0\n")?;
seed("/proc/3/cmdline", "")?;
assert_eq!(exec_words(&vec![Str::lit("--once"), Str::lit("--sort"), Str::lit("pid")]), 0);
let text: Str = rt::sys::stdio::Capture::stdout_text()?;
assert!(text.starts_with("PID USER"));
assert!(text.contains(" root "));
assert!(text.contains("/sbin/init\n"));
assert!(text.contains("evil\\e]0;t\\x07\n"));
assert!(!text.contains("\x1b"));
assert!(!text.contains("kworker"));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--once"), Str::lit("--kernel")]), 0);
assert!(rt::sys::stdio::Capture::stdout_text()?.contains("[kworker/0:0]"));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--kernel"), Str::lit("--no-kernel")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--json"), Str::lit("--tree"), Str::lit("--kernel")]), 0);
let json: Str = rt::sys::stdio::Capture::stdout_text()?;
let v: Value = rt::json::decode_value_bytes(json.as_bytes(), 16)?;
assert!(v.at(1)?.get("name")? == Value::Str(Str::lit("a) S 9 (\x1b[2J")));
assert!(matches!(v.at(1)?.get("depth")?, Value::Number(..)));
assert!(json.contains("\"kernel\":true"));
assert_eq!(exec_words(&vec![Str::lit("--sort"), Str::lit("nope")]), 2);
Ok(())
}
});
}

pub struct EnospcStdout;
impl EnospcStdout {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for EnospcStdout {
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
let _ = into.len() as u64;
Ok(0)
}
fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
let _ = bytes.len() as u64;
Err(IoError { kind: IoKind::Other(libc::ENOSPC), path: Str::new() })
}
fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_err_bytes(bytes)
}
fn eprintln(&self, s: &str) {
rt::sys::stdio::eprintln(s);
}
fn is_tty(&self, fd: i32) -> bool {
let _ = fd;
false
}
}

pub struct BrokenPipeStdout;
impl BrokenPipeStdout {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for BrokenPipeStdout {
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
let _ = into.len() as u64;
Ok(0)
}
fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
let _ = bytes.len() as u64;
Err(IoError { kind: IoKind::BrokenPipe, path: Str::new() })
}
fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_err_bytes(bytes)
}
fn eprintln(&self, s: &str) {
rt::sys::stdio::eprintln(s);
}
fn is_tty(&self, fd: i32) -> bool {
let _ = fd;
false
}
}

#[test]
fn help_and_version_report_stdout_write_failures_and_ignore_broken_pipes() {
rt::testing::check(|| {
{
let _layer_18 = rt::sys::clock::Fixed::provide();
let _layer_19 = rt::sys::stdio::Capture::provide();
let _layer_20 = rt::sys::env::Test::provide();
let _layer_21 = FakeProcs::provide();

{
let _layer_17 = EnospcStdout::provide();

assert_eq!(exec_words(&vec![Str::lit("--help")]), 1);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("hpm: <stdout>:"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--version")]), 1);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("hpm: <stdout>:"));
}
}
{
let _layer_23 = rt::sys::clock::Fixed::provide();
let _layer_24 = rt::sys::stdio::Capture::provide();
let _layer_25 = rt::sys::env::Test::provide();
let _layer_26 = FakeProcs::provide();

{
let _layer_22 = BrokenPipeStdout::provide();

assert_eq!(exec_words(&vec![Str::lit("--help")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--version")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
Ok(())
}
}
});
}

// ── narrow widths, detail pane, esc UTF-8 validation, and run_tui dispatch ──
#[test]
fn paint_handles_narrow_widths_40_43_and_degenerate_sizes_without_trapping() {
rt::testing::check(|| {
let mut base: Ui = ui_with(sample());
let mut by_name: Ui = Ui { view: ViewOpts { sort: SortKey::Name, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }, height: 24, pane: Pane::Detail, rows: Vec::new(), kernel_count: 0, pid_index: rt::Map::new(), lines: Vec::new(), totals: Totals { cpu_tenths: 0, mem_used: 0, mem_total: 0 }, load: None, cursor: 0, scroll: 0, sel: None, modal: Modal::None, status: None, width: 80, detail: None, pal: palette_dark(), home: Str::new() };
by_name.set_rows(sample(), base.totals, base.load);
let mut filtering: Ui = ui_with(sample());
filtering.modal = Modal::Filter;
filtering.view.filter = Str::lit("very-long-filter-text-exceeding-narrow-window");
let mut signaling: Ui = ui_with(sample());
signaling.modal = Modal::Signal { pid: 32, start: StartTime { secs: 400, usec: 0 }, choice: 0 };
let mut empty: Ui = ui_with(Vec::new());
empty.view.filter = Str::lit("abcdefghijklmnopqrstuvwxyz0123456789extra");
for &w in [0u64, 1, 20, 39, 40, 41, 42, 43, 44, 45, 80].iter() {
for &h in [0u64, 1, 7, 8, 10, 20].iter() {
let mut g1: heme_terminal::Grid = heme_terminal::new_grid(w, h);
base.resize(w, h);
paint(&mut g1, &base);
// Keep by_name.height at 24 to verify paint also checks g.rows before paint_detail.
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(w, h);
paint(&mut g2, &by_name);
let mut g3: heme_terminal::Grid = heme_terminal::new_grid(w, h);
paint(&mut g3, &filtering);
let mut g4: heme_terminal::Grid = heme_terminal::new_grid(w, h);
paint(&mut g4, &signaling);
let mut g5: heme_terminal::Grid = heme_terminal::new_grid(w, h);
paint(&mut g5, &empty);
}
}
for &w in [40u64, 41, 42, 43].iter() {
let mut g: heme_terminal::Grid = heme_terminal::new_grid(w, 10);
base.resize(w, 10);
paint(&mut g, &base);
assert!(screen_row(&g, 0).starts_with("     pid"));
assert!(screen_row(&g, LIST_TOP).contains("32"));
}
let mut small: heme_terminal::Grid = heme_terminal::new_grid(39, 10);
paint(&mut small, &base);
assert!(screen_row(&small, 0).contains("hpm needs a bigger window"));
Ok(())
});
}

#[test]
fn detail_pane_shows_cwd_exe_sockets_files_escapes_hazards_and_handles_inaccessible_fds() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
u.resize(120, 24);
assert!(matches!(u.detail_wanted(), None));
let _ = u.on_event(key(heme_terminal::KEY_ENTER));
assert!(u.detail_shown());
assert!(u.detail_wanted() == Some(32));
u.detail = Some((32, Detail { cwd: Some(Str::lit("/srv/app\x1b[31m")), exe: Some(Str::lit("/bin/app")), fds: Some(5), listening: vec![Socket { proto: Proto::Tcp, addr: Str::lit("127.0.0.1:8080"), inode: 1 }], files: vec![Str::lit("/var/log/a.log")] }));
assert!(matches!(u.detail_wanted(), None));
let mut g: heme_terminal::Grid = heme_terminal::new_grid(120, 24);
paint(&mut g, &u);
let mut all: Str = Str::new();
for y in 0..24u64 {
all.push_str(&screen_row(&g, y));
}
assert!(all.contains("/srv/app\\e[31m"));
assert!(all.contains("/bin/app"));
assert!(all.contains("tcp 127.0.0.1:8080"));
assert!(all.contains("5 open"));
assert!(all.contains("/var/log/a.log"));
assert!(!all.contains("\x1b"));
u.detail = Some((32, Detail { cwd: None, exe: None, fds: None, listening: Vec::new(), files: Vec::new() }));
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(120, 24);
paint(&mut g2, &u);
let mut all2: Str = Str::new();
for y in 0..24u64 {
all2.push_str(&screen_row(&g2, y));
}
assert!(all2.contains("not visible to this user"));
Ok(())
});
}

pub(crate) fn json_bytes_str(raw: &[u8]) -> Str {
let mut out: Bytes = Bytes::with_capacity(64);
push_json_bytes(&mut out, raw);
assert!(rt::bytes::is_valid_utf8(&out));
rt::text::from_utf8_lossy(&out)
}

#[test]
fn esc_decodes_valid_utf_8_and_fails_closed_on_invalid_byte_sequences() {
rt::testing::check(|| {
let mut out: Bytes = Bytes::with_capacity(64);
push_json_str(&mut out, "a\"b\\c\n\t\r\x00\x1b\u{7f}\u{9b}\u{202e}é✓🚀");
let s: Str = bytes_to_str(&out)?;
assert_eq!(&*s, "\"a\\\"b\\\\c\\n\\t\\r\\u0000\\u001b\\u007f\\u009b\\u202eé✓🚀\"");
// Lone continuation, truncated 2-byte/3-byte, overlong, surrogate, out-of-range, 0xFF.
assert_eq!(&*json_bytes_str(&[0x80]), "\"\\ufffd\"");
assert_eq!(&*json_bytes_str(&[0xC3]), "\"\\ufffd\"");
assert_eq!(&*json_bytes_str(&[0xE2, 0x82]), "\"\\ufffd\\ufffd\"");
assert_eq!(&*json_bytes_str(&[0xC0, 0xAF]), "\"\\ufffd\\ufffd\"");
assert_eq!(&*json_bytes_str(&[0xE0, 0x80, 0xAF]), "\"\\ufffd\\ufffd\\ufffd\"");
assert_eq!(&*json_bytes_str(&[0xED, 0xA0, 0x80]), "\"\\ufffd\\ufffd\\ufffd\"");
assert_eq!(&*json_bytes_str(&[0xF4, 0x90, 0x80, 0x80]), "\"\\ufffd\\ufffd\\ufffd\\ufffd\"");
assert_eq!(&*json_bytes_str(&[0xFF]), "\"\\ufffd\"");
// Truncated lead byte must never swallow the following ASCII quote.
let trailing: Str = json_bytes_str(&[0xC3, 0x22]);
assert_eq!(&*trailing, "\"\\ufffd\\\"\"");
let parsed: Value = rt::json::decode_value_bytes(trailing.as_bytes(), 8)?;
assert!(parsed == Value::Str(Str::lit("\u{fffd}\"")));
Ok(())
});
}

pub struct DetailFakeProcs;
impl DetailFakeProcs {
pub fn provide() -> rt::service::Provided {
PROCS.provide_fixed(&(&Self as &dyn Procs))
}
}
impl Procs for DetailFakeProcs {
fn read(&self) -> Result<Reading, IoError> {
Ok(Reading { procs: Vec::new(), taken_ns: 10, now_unix: 2000, ncpu: 1, mem_total: 1024, mem_available: Some(512), load: None, boot_unix: 0 })
}
fn users(&self) -> Map<u64, Str> {
rt::Map::new()
}
fn signal(&self, pid: u32, sig: Signal) -> Result<(), Errno> {
let _ = pid;
let _ = sig;
Err(Errno { code: libc::EPERM })
}
fn detail(&self, pid: u32) -> Detail {
Detail { cwd: Some(rt::text(&[&"/proc-cwd/", &pid])), exe: Some(Str::lit("/bin/x")), fds: Some(3), listening: Vec::new(), files: Vec::new() }
}
fn start_time(&self, pid: u32) -> Option<StartTime> {
if pid == 32 {
Some(StartTime { secs: 400, usec: 0 })
} else {
None
}
}
}

#[test]
fn run_tui_config_no_color_route_event_dispatch_detail_fetch_and_initial_read_failure() {
rt::testing::check(|| {
let cfg: heme_tui::RunConfig = tui_config();
assert!(cfg.alt_screen && cfg.mouse && cfg.kitty && cfg.probes);
let plan: Plan = Plan { view: ViewOpts { sort: SortKey::Cpu, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }, out: Output::Tui, interval_ms: 1500, kernel: None };
// NO_COLOR pins mono palette and resists Truecolor / Background probes.
{
let _layer_32 = rt::sys::env::Test::provide();
let _layer_33 = FakeProcs::provide();

rt::sys::env::Test::set("NO_COLOR", "1");
rt::sys::env::Test::set("COLORTERM", "truecolor");
rt::sys::env::Test::set("HOME", "/home/alice");
let mut s: TuiSession = init_tui(&plan, test_ws(80, 24));
assert!(s.u.pal.mono && s.rt.caps.color == ColorDepth::Mono);
assert_eq!(&*s.u.home, "/home/alice");
let mut next_read: u64 = 1_000_000;
assert!(!step_tui_event(&mut s, heme_terminal::Event::Truecolor, 100, &mut next_read));
assert!(!step_tui_event(&mut s, heme_terminal::Event::Background { light: true, rgb: Some(0xFFFFFF) }, 100, &mut next_read));
assert!(s.u.pal.mono && s.rt.caps.color == ColorDepth::Mono);
}
// Without NO_COLOR: DECRQM 2026 toggles rt.enc.sync, resize updates rt & u, keys/detail/send/quit work.
{
let _layer_34 = rt::sys::env::Test::provide();
let _layer_35 = DetailFakeProcs::provide();

rt::sys::env::Test::set("TERM", "xterm-256color");
rt::sys::env::Test::set("COLORTERM", "truecolor");
let mut s: TuiSession = init_tui(&plan, test_ws(80, 24));
assert!(!s.u.pal.mono && s.rt.modes.mouse);
s.u.set_rows(sample(), Totals { cpu_tenths: 0, mem_used: 0, mem_total: 1024 }, None);
let mut next_read: u64 = 999;
let mut events: Vec<heme_terminal::Event> = Vec::new();
assert!(!step_tui_bytes(&mut s, b"\x1b[?2026;2$y", 10, &mut next_read, &mut events));
assert!(s.rt.enc.sync);
assert!(!step_tui_event(&mut s, heme_terminal::Event::Mode { mode: 2026, value: 4 }, 11, &mut next_read));
assert!(!s.rt.enc.sync);
assert!(!step_tui_event(&mut s, heme_terminal::Event::Resize { cols: 42, rows: 15, width: 0, height: 0, inband: false }, 12, &mut next_read));
assert!(s.rt.cols == 42 && s.rt.rows == 15 && s.u.height == 15 && s.dirty);
assert!(render_tui(&mut s.rt, &s.u, 12) > 0);
s.dirty = false;
// Move down, resize tall enough for detail, open detail, fetch via Procs.detail.
assert!(!step_tui_event(&mut s, key(b'j' as u32), 13, &mut next_read));
assert!(s.u.cursor_pid() == Some(31));
assert!(!step_tui_event(&mut s, heme_terminal::Event::Resize { cols: 100, rows: 24, width: 0, height: 0, inband: false }, 14, &mut next_read));
assert!(!step_tui_event(&mut s, key(heme_terminal::KEY_ENTER), 15, &mut next_read));
fill_tui_detail(&mut s.u);
let Some((dpid, ref det)) = s.u.detail else {
assert!(false);
return Ok(());
};
assert!(dpid == 31 && det.cwd == Some(Str::lit("/proc-cwd/31")));
// Signal send updates status and reschedules next_read.
assert!(!step_tui_event(&mut s, key(b'k' as u32), 16, &mut next_read));
assert!(!step_tui_event(&mut s, key(b'x' as u32), 17, &mut next_read));
assert!(!step_tui_event(&mut s, key(heme_terminal::KEY_ENTER), 500, &mut next_read));
assert_eq!(next_read, 500 + SAMPLE_GAP_NS);
assert!(matches!(s.u.status, Some(_)));
// Refresh clears cached detail.
let mut prev: Reading = procs::read()?;
refresh_tui(&mut s.u, &mut prev, &rt::Map::new());
assert!(matches!(s.u.detail, None));
// Quit returns true.
assert!(step_tui_event(&mut s, key(b'q' as u32), 501, &mut next_read));
}
// Initial Procs.read failure exits 1 with stderr message without opening a TTY.
{
let _layer_36 = rt::sys::stdio::Capture::provide();
let _layer_37 = rt::sys::env::Test::provide();
let _layer_38 = FakeProcs::provide();

assert_eq!(run_tui(&plan), 1);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("hpm: fake:"));
Ok(())
}
});
}

#[test]
fn t_40_column_signal_footer_keeps_the_chosen_signal_and_pid_visible_across_every_signal() {
rt::testing::check(|| {
let long_ascii: Str = Str::lit("very-long-worker-process-name-exceeding-sixty-characters-total-012345");
let long_cjk: Str = Str::lit("日本語プロセス名前テスト長いアプリケーション識別子名前テスト長い名前データ");
let start: StartTime = StartTime { secs: 400, usec: 120_000 };
let mut r1: Row = row(123456, 1, &long_ascii, 500, 1000, 400);
r1.start_usec = 120_000;
let mut u: Ui = ui_with(vec![r1]);
u.resize(40, 12);
for i in 0..SIGNALS.len() as u64 {
let _ = u.on_event(key(b'x' as u32));
for _ in 0..i {
let _ = u.on_event(key(heme_terminal::KEY_RIGHT));
}
let expected: Signal = SIGNALS[i as usize];
let mut g: heme_terminal::Grid = heme_terminal::new_grid(40, 12);
paint(&mut g, &u);
let foot: Str = screen_row(&g, 11);
assert!(foot.starts_with(&*rt::text(&[&" ", &expected.name(), &" "])));
assert!(foot.contains("123456"));
assert!(foot.contains("y/n"));
assert!(foot.contains("…"));
assert!(rt::text::str_width(&foot) <= 40);
assert!(heme_terminal::attr_has(heme_terminal::cell_style(&g, 1, 11).attr, heme_terminal::ATTR_BOLD));
assert!(u.on_event(key(heme_terminal::KEY_ENTER)) == (Act::Send { pid: 123456, start, sig: expected }));
}
// Wide UTF-8 name and max 10-digit PID still keep the chosen signal, PID and hint inside 40 cols.
let mut r2: Row = row(4294967295, 1, &long_cjk, 500, 1000, 400);
r2.start_usec = 120_000;
let mut u2: Ui = ui_with(vec![r2]);
u2.resize(40, 12);
let _ = u2.on_event(key(b'x' as u32));
for i in 0..SIGNALS.len() as u64 {
let expected: Signal = SIGNALS[i as usize];
let mut g: heme_terminal::Grid = heme_terminal::new_grid(40, 12);
paint(&mut g, &u2);
let foot: Str = screen_row(&g, 11);
assert!(foot.starts_with(&*rt::text(&[&" ", &expected.name(), &" "])));
assert!(foot.contains("4294967295"));
assert!(foot.contains("y/n"));
assert!(foot.contains("…"));
assert!(rt::text::str_width(&foot) <= 40);
let _ = u2.on_event(key(heme_terminal::KEY_RIGHT));
}
// Intermediate widths where only the chosen signal fits still show the active selection.
for &w in [45u64, 55, 65].iter() {
let r3: Row = row(123456, 1, &long_ascii, 500, 1000, 400);
let mut u3: Ui = ui_with(vec![r3]);
u3.resize(w, 12);
let _ = u3.on_event(key(b'x' as u32));
let _ = u3.on_event(key(b'6' as u32));
let mut g: heme_terminal::Grid = heme_terminal::new_grid(w, 12);
paint(&mut g, &u3);
let foot: Str = screen_row(&g, 11);
assert!(foot.contains(" CONT "));
assert!(foot.contains("123456"));
assert!(rt::text::str_width(&foot) <= w);
assert!(u3.on_event(key(b'y' as u32)) == (Act::Send { pid: 123456, start: StartTime { secs: 400, usec: 0 }, sig: Signal::Cont }));
}
Ok(())
});
}

#[test]
fn signal_confirmation_is_refused_when_the_window_cannot_show_signal_and_target() {
rt::testing::check(|| {
assert!(matches!(signal_layout(10, 0, 12345, Signal::Kill), None));
assert!(matches!(signal_layout(20, 0, 12345, Signal::Kill), Some(_)));
let mut u: Ui = ui_with(sample());
u.resize(10, 10);
let _ = u.on_event(key(b'x' as u32));
assert!(u.on_event(key(heme_terminal::KEY_ENTER)) == Act::Stay);
assert!(u.status == Some((Str::from(TOO_SMALL), Tone::Error)));
assert!(u.modal == Modal::None);
let _ = u.on_event(key(b'x' as u32));
assert!(u.on_event(key(b'y' as u32)) == Act::Stay);
assert!(u.status == Some((Str::from(TOO_SMALL), Tone::Error)));
// Shrinking below paint's 40x8 minimum after opening the picker also blocks confirmation.
u.resize(80, 24);
let _ = u.on_event(key(b'x' as u32));
u.resize(39, 10);
assert!(u.on_event(key(heme_terminal::KEY_ENTER)) == Act::Stay);
assert!(u.status == Some((Str::from(TOO_SMALL), Tone::Error)));
u.resize(80, 24);
let _ = u.on_event(key(b'x' as u32));
u.resize(40, 7);
assert!(u.on_event(key(b'y' as u32)) == Act::Stay);
assert!(u.status == Some((Str::from(TOO_SMALL), Tone::Error)));
// End-to-end session resize propagates cols to Ui and refuses before touching Procs.signal.
let plan: Plan = Plan { view: ViewOpts { sort: SortKey::Cpu, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }, out: Output::Tui, interval_ms: 1500, kernel: None };
{
let _layer_43 = rt::sys::env::Test::provide();
let _layer_44 = FakeProcs::provide();

let mut s: TuiSession = init_tui(&plan, test_ws(80, 24));
s.u.set_rows(sample(), Totals { cpu_tenths: 0, mem_used: 0, mem_total: 1024 }, None);
let mut next_read: u64 = 999;
assert!(!step_tui_event(&mut s, key(b'x' as u32), 10, &mut next_read));
assert!(!step_tui_event(&mut s, heme_terminal::Event::Resize { cols: 10, rows: 10, width: 0, height: 0, inband: false }, 11, &mut next_read));
assert!(s.u.width == 10 && s.u.height == 10);
assert!(!step_tui_event(&mut s, key(heme_terminal::KEY_ENTER), 12, &mut next_read));
assert!(s.u.status == Some((Str::from(TOO_SMALL), Tone::Error)));
Ok(())
}
});
}

#[test]
fn a_picker_refuses_a_pid_reused_within_the_same_second_and_sorts_start_by_microsecond() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
let mut r_old: Vec<Row> = sample();
r_old[3].start_usec = 120_000;
let t: Totals = u.totals;
u.set_rows(r_old, t, None);
let _ = u.on_event(key(b'x' as u32));
let mut r_new: Vec<Row> = sample();
r_new[3].start_usec = 130_000;
u.set_rows(r_new, t, None);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(120, 12);
paint(&mut g, &u);
assert!(screen_row(&g, 11).contains("signal gone 32"));
assert!(u.on_event(key(heme_terminal::KEY_ENTER)) == Act::Stay);
assert!(u.status == Some((Str::from(NOTHING_SENT), Tone::Error)));
let mut earlier: Row = row(10, 1, "a", 0, 0, 500);
earlier.start_usec = 100;
let mut later: Row = row(11, 1, "b", 0, 0, 500);
later.start_usec = 200;
assert!(order(&[earlier, later], &ViewOpts { sort: SortKey::Start, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }) == vec![11, 10]);
Ok(())
});
}

#[test]
fn refresh_interval_rejects_out_of_range_values_and_deadlines_saturate_at_u64_max() {
rt::testing::check(|| {
let low: Plan = plan_of(&heme_cli::parse_versioned::<Cli>("hpm", VERSION, &vec![Str::lit("--interval"), Str::lit("1")])?)?;
assert_eq!(low.interval_ms, MIN_INTERVAL_MS);
let below_min: Plan = plan_of(&heme_cli::parse_versioned::<Cli>("hpm", VERSION, &vec![Str::lit("--interval"), Str::lit("50")])?)?;
assert_eq!(below_min.interval_ms, MIN_INTERVAL_MS);
let at_min: Plan = plan_of(&heme_cli::parse_versioned::<Cli>("hpm", VERSION, &vec![Str::lit("--interval"), rt::text(&[&MIN_INTERVAL_MS])])?)?;
assert_eq!(at_min.interval_ms, MIN_INTERVAL_MS);
let at_max: Plan = plan_of(&heme_cli::parse_versioned::<Cli>("hpm", VERSION, &vec![Str::lit("--interval"), rt::text(&[&MAX_INTERVAL_MS])])?)?;
assert_eq!(at_max.interval_ms, MAX_INTERVAL_MS);
for bad_ms in [Str::lit("0"), rt::text(&[&(MAX_INTERVAL_MS + 1)]), rt::text(&[&u64::MAX])].iter() {
let c: Cli = heme_cli::parse_versioned::<Cli>("hpm", VERSION, &vec![Str::lit("--interval"), rt::owned(&bad_ms)])?;
let refused: bool = match 'try_46: {
let _ = match plan_of(&c) { Ok(v) => v, Err(e) => break 'try_46 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage) => true, };
assert!(refused);
}
{
let _layer_47 = rt::sys::clock::Fixed::provide();
let _layer_48 = rt::sys::stdio::Capture::provide();
let _layer_49 = rt::sys::env::Test::provide();
let _layer_50 = FakeProcs::provide();

assert_eq!(exec_words(&vec![Str::lit("--interval"), Str::lit("0")]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("--interval"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--interval"), rt::text(&[&u64::MAX])]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("--interval"));
}
assert_eq!(next_read_deadline(1_000, 1500), 1_500_001_000);
assert_eq!(next_read_deadline(0, u64::MAX), u64::MAX);
assert_eq!(next_read_deadline(100, u64::MAX / NS_PER_MS + 1), u64::MAX);
assert_eq!(next_read_deadline(u64::MAX - 10, 100), u64::MAX);
assert_eq!(next_read_deadline(u64::MAX, 0), u64::MAX);
assert_eq!(next_read_deadline(u64::MAX, 1), u64::MAX);
let plan: Plan = Plan { view: ViewOpts { sort: SortKey::Cpu, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }, out: Output::Tui, interval_ms: 1500, kernel: None };
{
let _layer_51 = rt::sys::env::Test::provide();
let _layer_52 = DetailFakeProcs::provide();

let mut s: TuiSession = init_tui(&plan, test_ws(80, 24));
s.u.set_rows(sample(), Totals { cpu_tenths: 0, mem_used: 0, mem_total: 1024 }, None);
let mut next_read: u64 = 0;
assert!(!step_tui_event(&mut s, key(b'x' as u32), u64::MAX - 10, &mut next_read));
assert!(!step_tui_event(&mut s, key(heme_terminal::KEY_ENTER), u64::MAX - 10, &mut next_read));
assert_eq!(next_read, u64::MAX);
Ok(())
}
});
}

pub(crate) fn check_layout_bounds(w: u64, lay: &ColumnLayout) {
let cols: [Col; 9] = [lay.pid, lay.user, lay.cpu, lay.mem, lay.rss, lay.thr, lay.state, lay.elapsed, lay.cmd];
let mut prev_end: u64 = 0;
for &c in cols.iter() {
if c.w == 0 {
continue;
}
assert!(c.x <= w && c.w <= w - c.x);
if prev_end > 0 {
assert_eq!(c.x, prev_end + GAP);
}
prev_end = c.x + c.w;
}
}

#[test]
fn narrow_tui_columns_stay_within_width_keep_command_visible_across_40_73_and_preserve_74() {
rt::testing::check(|| {
for &w in [0u64, 1, 5, 10, 20, 30, 39].iter() {
let lay: ColumnLayout = column_layout(w);
check_layout_bounds(w, &lay);
let mut u_tiny: Ui = ui_with(sample());
u_tiny.resize(w, 12);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(w, 12);
paint(&mut g, &u_tiny);
for y in 0..12u64 {
assert!(rt::text::str_width(&screen_row(&g, y)) <= w);
}
let mut g_rows: heme_terminal::Grid = heme_terminal::new_grid(w, 12);
paint_rows(&mut g_rows, &u_tiny);
assert!(rt::text::str_width(&screen_row(&g_rows, 0)) <= w);
assert!(rt::text::str_width(&screen_row(&g_rows, LIST_TOP)) <= w);
}
// Standard layout at >= 74 matches the original column geometry verbatim.
let l74: ColumnLayout = column_layout(74);
assert!(l74.pid == (Col { x: 1, w: 7 }) && l74.user == (Col { x: 10, w: 8 }));
assert!(l74.cpu == (Col { x: 20, w: 5 }) && l74.mem == (Col { x: 27, w: 5 }) && l74.rss == (Col { x: 34, w: 5 }));
assert!(l74.thr.w == 0 && l74.state == (Col { x: 41, w: 1 }) && l74.elapsed.w == 0);
assert!(l74.cmd == (Col { x: 44, w: 30 }));
assert!(column_layout(80).cmd == (Col { x: 44, w: 36 }));
assert!(column_layout(90).elapsed == (Col { x: 44, w: 6 }) && column_layout(90).cmd == (Col { x: 52, w: 38 }));
assert!(column_layout(100).user == (Col { x: 10, w: 10 }) && column_layout(100).thr == (Col { x: 43, w: 4 }));
assert!(column_layout(100).cmd == (Col { x: 60, w: 40 }));
assert!(cols_for(74) == (Cols { threads: false, elapsed: false, user_w: 8 }));
assert!(cols_for(40) == (Cols { threads: false, elapsed: false, user_w: 0 }));
// Progressive column visibility across 40..=73.
let l40: ColumnLayout = column_layout(40);
assert!(l40.user.w == 0 && l40.mem.w == 0 && l40.state.w == 0 && l40.cmd == (Col { x: 24, w: 16 }));
let l54: ColumnLayout = column_layout(54);
assert!(l54.user.w == 8 && l54.mem.w == 0 && l54.state.w == 0 && l54.cmd == (Col { x: 34, w: 20 }));
let l65: ColumnLayout = column_layout(65);
assert!(l65.user.w == 8 && l65.mem.w == 5 && l65.state.w == 0 && l65.cmd == (Col { x: 41, w: 24 }));
let mut u: Ui = ui_with(sample());
for w in 40..74u64 {
let lay: ColumnLayout = column_layout(w);
check_layout_bounds(w, &lay);
assert!(lay.pid.w == W_PID && lay.cpu.w == W_PCT && lay.rss.w == W_RSS);
assert!(lay.cmd.w >= 16 && lay.cmd.x + lay.cmd.w == w);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(w, 12);
u.resize(w, 12);
paint(&mut g, &u);
let hdr: Str = screen_row(&g, 0);
let top: Str = screen_row(&g, LIST_TOP);
assert!(rt::text::str_width(&hdr) <= w && rt::text::str_width(&top) <= w);
assert!(hdr.starts_with("     pid") && hdr.contains("cpu") && hdr.contains("rss") && hdr.contains("command"));
assert!(top.contains("32") && top.contains("90.0") && top.contains("Builder"));
assert_eq!(&*heme_terminal::cell_text(&g, lay.cmd.x, 0), "c");
assert_eq!(&*heme_terminal::cell_text(&g, lay.cmd.x, LIST_TOP), "B");
}
for &w in [74u64, 80, 120].iter() {
let lay: ColumnLayout = column_layout(w);
check_layout_bounds(w, &lay);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(w, 12);
u.resize(w, 12);
paint(&mut g, &u);
let hdr: Str = screen_row(&g, 0);
assert!(rt::text::str_width(&hdr) <= w && rt::text::str_width(&screen_row(&g, LIST_TOP)) <= w);
assert!(hdr.contains("user") && hdr.contains("mem%") && hdr.contains("command"));
assert!(screen_row(&g, LIST_TOP).contains("Builder --flag"));
}
// Long directory prefixes shrink before pushing the program basename out of narrow rows.
let mut deep: Row = row(77, 1, "my-service", 120, 4096, 500);
deep.args = vec![Str::lit("/usr/local/libexec/deep/my-service"), Str::lit("--serve")];
let mut u_deep: Ui = ui_with(vec![deep]);
for &w in [40u64, 50, 60, 73].iter() {
let mut g: heme_terminal::Grid = heme_terminal::new_grid(w, 10);
u_deep.resize(w, 10);
paint(&mut g, &u_deep);
assert!(screen_row(&g, LIST_TOP).contains("my-service"));
}
// When mem% is dropped at narrow widths, sorting by memory moves the sort arrow onto rss.
let mut u_mem: Ui = Ui { view: ViewOpts { sort: SortKey::Mem, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }, height: 10, rows: Vec::new(), kernel_count: 0, pid_index: rt::Map::new(), lines: Vec::new(), totals: Totals { cpu_tenths: 0, mem_used: 0, mem_total: 0 }, load: None, cursor: 0, scroll: 0, sel: None, modal: Modal::None, status: None, width: 80, pane: Pane::List, detail: None, pal: palette_dark(), home: Str::new() };
u_mem.set_rows(sample(), u.totals, None);
let mut g_mem: heme_terminal::Grid = heme_terminal::new_grid(40, 10);
u_mem.resize(40, 10);
paint(&mut g_mem, &u_mem);
assert!(screen_row(&g_mem, 0).contains("rss ↓"));
Ok(())
});
}

#[test]
fn view_defaults_and_plan_of_agree_on_hiding_kernel_threads() {
rt::testing::check(|| {
let def_opts: ViewOpts = ViewOpts { sort: SortKey::Cpu, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 };
assert!(def_opts.kernel == KernelView::Hide);
let base: Plan = plan_of(&heme_cli::parse_versioned::<Cli>("hpm", VERSION, &Vec::new())?)?;
assert!(base.view.kernel == def_opts.kernel);
assert!(matches!(base.kernel, None));
let show: Plan = plan_of(&heme_cli::parse_versioned::<Cli>("hpm", VERSION, &vec![Str::lit("--kernel")])?)?;
assert!(show.view.kernel == KernelView::Show);
assert!(show.kernel == Some(KernelView::Show));
let hide: Plan = plan_of(&heme_cli::parse_versioned::<Cli>("hpm", VERSION, &vec![Str::lit("--no-kernel")])?)?;
assert!(hide.view.kernel == KernelView::Hide);
assert!(hide.kernel == Some(KernelView::Hide));
let mut rows: Vec<Row> = sample();
rows[4].kind = Kind::Kernel;
assert!(order(&rows, &base.view) == vec![32, 31, 20, 1]);
assert!(order(&rows, &show.view) == vec![32, 31, 20, 40, 1]);
assert!(order(&rows, &hide.view) == vec![32, 31, 20, 1]);
Ok(())
});
}

#[test]
fn tree_view_retains_2_node_and_3_node_ppid_cycles_deterministically_with_attached_children() {
rt::testing::check(|| {
// 2-node cycle (10 <-> 20) plus child 30 under 10 and sibling root 5.
let two: Vec<Row> = vec![row(20, 10, "b", 900, 1000, 20), row(30, 10, "leaf", 10, 1000, 30), row(10, 20, "a", 100, 1000, 10), row(5, 0, "root", 50, 1000, 5)];
let l_pid: Vec<Line> = arrange(&two, &ViewOpts { layout: Layout::Tree, sort: SortKey::Pid, reverse: false, filter: Str::new(), kernel: KernelView::Hide, own: 0 });
assert!(pids(&two, &l_pid) == vec![5, 10, 20, 30]);
assert!(l_pid[0].depth == 0 && l_pid[0].guide == "");
assert!(l_pid[1].depth == 0 && l_pid[1].guide == "");
assert!(l_pid[2].depth == 1 && l_pid[2].guide == "├─");
assert!(l_pid[3].depth == 1 && l_pid[3].guide == "└─");
// Reversing input order keeps the exact same pid order and depths.
let two_rev: Vec<Row> = vec![row(5, 0, "root", 50, 1000, 5), row(10, 20, "a", 100, 1000, 10), row(30, 10, "leaf", 10, 1000, 30), row(20, 10, "b", 900, 1000, 20)];
let l_rev: Vec<Line> = arrange(&two_rev, &ViewOpts { layout: Layout::Tree, sort: SortKey::Pid, reverse: false, filter: Str::new(), kernel: KernelView::Hide, own: 0 });
assert!(pids(&two_rev, &l_rev) == vec![5, 10, 20, 30]);
// Sorting by CPU promotes 20 (the busiest cycle member) to root of its cycle.
let l_cpu: Vec<Line> = arrange(&two, &ViewOpts { layout: Layout::Tree, sort: SortKey::Cpu, reverse: false, filter: Str::new(), kernel: KernelView::Hide, own: 0 });
assert!(pids(&two, &l_cpu) == vec![20, 10, 30, 5]);
assert!(l_cpu[0].depth == 0 && l_cpu[1].depth == 1 && l_cpu[2].depth == 2 && l_cpu[3].depth == 0);
// 3-node cycle (10 -> 30 -> 20 -> 10) with two disjoint leaves (40 under 20, 50 under 30)
// ordered before the cycle to ensure every node on the entry walk settles cleanly.
let three: Vec<Row> = vec![row(40, 20, "twig", 10, 1000, 40), row(50, 30, "bud", 5, 1000, 50), row(30, 20, "c", 10, 1000, 30), row(20, 10, "b", 10, 1000, 20), row(10, 30, "a", 10, 1000, 10)];
let l3: Vec<Line> = arrange(&three, &ViewOpts { layout: Layout::Tree, sort: SortKey::Pid, reverse: false, filter: Str::new(), kernel: KernelView::Hide, own: 0 });
assert!(pids(&three, &l3) == vec![10, 20, 30, 50, 40]);
assert!(l3[0].depth == 0 && l3[0].guide == "");
assert!(l3[1].depth == 1 && l3[1].guide == "└─");
assert!(l3[2].depth == 2 && l3[2].guide == "  ├─");
assert!(l3[3].depth == 3 && l3[3].guide == "  │ └─");
assert!(l3[4].depth == 2 && l3[4].guide == "  └─");
// Filtering a leaf hanging off a cycle keeps the cycle ancestors and the leaf.
let lf: Vec<Line> = arrange(&three, &ViewOpts { layout: Layout::Tree, sort: SortKey::Pid, filter: Str::lit("twig"), reverse: false, kernel: KernelView::Hide, own: 0 });
assert!(pids(&three, &lf) == vec![10, 20, 30, 40]);
Ok(())
});
}

#[test]
fn program_and_args_keeps_argv0_raw_for_single_pass_escaping_in_split_program_and_painted_rows() {
rt::testing::check(|| {
assert!(program_and_args(&vec![Str::lit("/tmp/x\x1b[2J/evil")]) == (Str::lit("/tmp/x\x1b[2J/evil"), Str::new()));
let (prog, rest) = program_and_args(&vec![Str::lit("/tmp/x\x1b[2J/evil --flag\x07")]);
assert!(prog == "/tmp/x\x1b[2J/evil" && rest == "--flag\\x07");
assert!(split_program(&prog) == (Str::lit("/tmp/x\\e[2J/"), Str::lit("evil")));
assert!(program_and_args(&vec![Str::lit("/tmp/a\\b\x1b[31m"), Str::lit("30\n")]) == (Str::lit("/tmp/a\\b\x1b[31m"), Str::lit("30\\n")));
let mut r: Row = row(66, 1, "evil", 10, 1000, 10);
r.args = vec![Str::lit("/tmp/x\x1b[2J/a\\b"), Str::lit("--go")];
let mut u: Ui = ui_with(vec![r]);
u.resize(120, 12);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(120, 12);
paint(&mut g, &u);
let line: Str = screen_row(&g, LIST_TOP);
assert!(line.contains("/tmp/x\\e[2J/a\\\\b --go"));
assert!(!line.contains("\\\\e[2J"));
assert!(!line.contains("\x1b"));
Ok(())
});
}

#[test]
fn filter_key_rejects_surrogates_private_use_keys_and_out_of_range_codes_while_keeping_high_scalars() {
rt::testing::check(|| {
let mut u: Ui = ui_with(sample());
let _ = u.on_event(key(b'/' as u32));
for &bad in [0x00u32, 0x1F, 0x7F, 0x80, 0x9B, 0x202E, 0xD800, 0xDFFF, 0xE000, heme_terminal::KEY_UP, heme_terminal::KEY_F1, 0xF8FF, 0x110000].iter() {
let _ = u.on_event(key(bad));
}
assert_eq!(&*u.view.filter, "");
let _ = u.on_event(key(0xF900));
let _ = u.on_event(key(0x1F680));
assert_eq!(&*u.view.filter, "\u{f900}🚀");
let mut g: heme_terminal::Grid = heme_terminal::new_grid(80, 12);
u.resize(80, 12);
paint(&mut g, &u);
assert!(screen_row(&g, 11).contains("🚀"));
let _ = u.on_event(key(heme_terminal::KEY_BACKSPACE));
assert_eq!(&*u.view.filter, "\u{f900}");
Ok(())
});
}

pub(crate) fn naive_matches(r: &Row, needle: &str) -> bool {
if needle.is_empty() {
return true;
}
if rt::text(&[&r.pid]) == *needle {
return true;
}
rt::text::ascii_lower_str(&r.name).contains(needle) || rt::text::ascii_lower_str(&command_of(r)).contains(needle) || rt::text::ascii_lower_str(&r.user).contains(needle)
}

pub(crate) fn naive_compare_name(a: &Row, b: &Row) -> Ordering {
let o: Ordering = rt::text::ascii_lower_str(&a.name).cmp(&rt::text::ascii_lower_str(&b.name));
match o {
Ordering::Equal => a.pid.cmp(&b.pid),
_ => o,
}
}

pub(crate) fn order_code(o: Ordering) -> u64 {
match o {
Ordering::Less => 0,
Ordering::Equal => 1,
Ordering::Greater => 2,
}
}

pub(crate) fn match_budget(r: &Row, needle: &str) -> bool {
let _budget = AllocBudget::new(0);
matches(r, needle)
}

pub(crate) fn compare_name_budget(a: &Row, b: &Row) -> Ordering {
let _budget = AllocBudget::new(0);
compare(a, b, SortKey::Name)
}

#[test]
fn matches_keeps_exact_ascii_lower_str_semantics_with_zero_heap_allocation() {
rt::testing::check(|| {
let mut rows: Vec<Row> = vec![row(32, 0, "pidOnly", 0, 1000, 10), row(33, 1, "Builder", 0, 1000, 20), row(34, 1, "KWorker", 0, 1000, 30), row(35, 1, "App", 0, 1000, 40), row(36, 1, "Single", 0, 1000, 50), row(37, 1, "CAFÉ", 0, 1000, 60), row(38, 0, "plain", 0, 1000, 70), row(39, 1, "weird", 0, 1000, 80), row(u32::MAX, 0, "maxpid", 0, 1000, 90), row(42, 0, "useronly", 0, 1000, 100)];
rows[0].args = vec![Str::lit("pidOnly")];
rows[1].user = Str::lit("ALiCE");
rows[2].args = Vec::new();
rows[3].args = vec![Str::lit("/usr/bin/App"), Str::lit("--config"), Str::lit("Path With Space"), Str::lit("Tail")];
rows[4].args = vec![Str::lit("Single Arg Name")];
rows[5].args = vec![Str::lit("ÄBC"), Str::lit("日本語")];
rows[6].args = Vec::new();
rows[7].args = vec![Str::new(), Str::lit("A"), Str::new(), Str::lit("B")];
rows[8].args = vec![Str::lit("maxpid"), Str::lit("--flag")];
rows[9].args = vec![Str::lit("useronly")];
rows[9].user = Str::lit("RENÉE");
let needles: Vec<Str> = vec![Str::new(), Str::lit("32"), Str::lit("032"), Str::lit("0032"), Str::lit("+32"), Str::lit("-32"), Str::lit(" 32"), Str::lit("32 "), Str::lit("31"), Str::lit("33"), Str::lit("4294967295"), Str::lit("4294967296"), Str::lit("04294967295"), Str::lit("0"), Str::lit("00"), Str::lit("pid"), Str::lit("PIDONLY"), Str::lit("Pid"), Str::lit("build"), Str::lit("BUILDER"), Str::lit("build --flag"), Str::lit("ild --fl"), Str::lit("--flag"), Str::lit("AlIcE"), Str::lit("alice"), Str::lit("lic"), Str::lit("LIC"), Str::lit("kworker"), Str::lit("KWorker"), Str::lit("[kworker]"), Str::lit("[KWORKER]"), Str::lit("worker]"), Str::lit("r]"), Str::lit("[k"), Str::lit("[plain]"), Str::lit("plain]"), Str::lit("app"), Str::lit("usr/bin/app"), Str::lit("app --config"), Str::lit("config path"), Str::lit("path with space"), Str::lit("with space"), Str::lit("space tail"), Str::lit("config  path"), Str::lit("space  tail"), Str::lit("single arg name"), Str::lit("arg name"), Str::lit("single  arg"), Str::lit("cafÉ"), Str::lit("café"), Str::lit("CAFÉ"), Str::lit("caf"), Str::lit("É"), Str::lit("é"), Str::lit("Äbc"), Str::lit("ÄBC"), Str::lit("äbc"), Str::lit("bc"), Str::lit("日本語"), Str::lit("日本"), Str::lit("語"), Str::lit("Äbc 日本語"), Str::lit("bc 日本語"), Str::lit(" a  b"), Str::lit("a  b"), Str::lit(" "), Str::lit("  "), Str::lit("a  "), Str::lit(" b"), Str::lit("renÉe"), Str::lit("renée"), Str::lit("RENÉE"), Str::lit("maxpid"), Str::lit("maxpid --flag")];
for i in 0..rows.len() as u64 {
for ni in 0..needles.len() as u64 {
let needle = &needles[ni as usize];
let want: bool = naive_matches(&rows[i as usize], needle);
assert!(match_budget(&rows[i as usize], needle) == want);
assert!(matches(&rows[i as usize], needle) == want);
}
}
assert!(!matches(&rows[1], "BUILD"));
assert!(matches(&rows[1], "build"));
assert!(order(&rows, &ViewOpts { sort: SortKey::Pid, filter: Str::lit("BUILD"), reverse: false, layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }) == vec![33]);
assert!(order(&rows, &ViewOpts { sort: SortKey::Pid, filter: Str::lit("CAFÉ"), reverse: false, layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }) == vec![37]);
Ok(())
});
}

#[test]
fn compare_by_name_folds_only_ascii_breaks_ties_by_pid_and_allocates_nothing() {
rt::testing::check(|| {
let rows: Vec<Row> = vec![row(50, 0, "Builder", 0, 1000, 10), row(51, 0, "builder", 0, 1000, 20), row(52, 0, "CAFÉ", 0, 1000, 30), row(53, 0, "cafÉ", 0, 1000, 40), row(54, 0, "café", 0, 1000, 50), row(55, 0, "Ab", 0, 1000, 60), row(56, 0, "abc", 0, 1000, 70), row(57, 0, "Z", 0, 1000, 80), row(58, 0, "a", 0, 1000, 90), row(59, 0, "", 0, 1000, 100), row(60, 0, "É", 0, 1000, 110), row(61, 0, "é", 0, 1000, 120)];
for i in 0..rows.len() as u64 {
for j in 0..rows.len() as u64 {
assert_eq!(order_code(compare_name_budget(&rows[i as usize], &rows[j as usize])), order_code(naive_compare_name(&rows[i as usize], &rows[j as usize])));
}
}
assert!(matches!(compare(&rows[0], &rows[1], SortKey::Name), Ordering::Less));
assert!(matches!(compare(&rows[1], &rows[0], SortKey::Name), Ordering::Greater));
assert!(matches!(compare(&rows[2], &rows[3], SortKey::Name), Ordering::Less));
assert!(matches!(compare(&rows[3], &rows[4], SortKey::Name), Ordering::Less));
assert!(matches!(compare(&rows[7], &rows[8], SortKey::Name), Ordering::Greater));
assert!(matches!(compare(&rows[5], &rows[6], SortKey::Name), Ordering::Less));
assert!(matches!(compare(&rows[10], &rows[11], SortKey::Name), Ordering::Less));
let same_a: Row = row(70, 0, "Alpha", 0, 1000, 130);
let same_b: Row = row(70, 0, "alpha", 0, 1000, 140);
assert!(matches!(compare(&same_a, &same_b, SortKey::Name), Ordering::Equal));
assert!(matches!(naive_compare_name(&same_a, &same_b), Ordering::Equal));
assert!(order(&rows, &ViewOpts { sort: SortKey::Name, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }) == vec![59, 58, 55, 56, 50, 51, 52, 53, 54, 57, 60, 61]);
Ok(())
});
}

pub(crate) fn test_ws(cols: u16, rows: u16) -> heme_terminal::Winsize {
heme_terminal::Winsize { ws_row: rows, ws_col: cols, ws_xpixel: 0, ws_ypixel: 0 }
}

#[test]
fn init_tui_forwards_startup_host_winsize_pixel_geometry_into_runtime() {
rt::testing::check(|| {
let plan: Plan = Plan { view: ViewOpts { sort: SortKey::Cpu, reverse: false, filter: Str::new(), layout: Layout::Flat, kernel: KernelView::Hide, own: 0 }, out: Output::Tui, interval_ms: 1500, kernel: None };
{
let _layer_64 = rt::sys::env::Test::provide();
let _layer_65 = FakeProcs::provide();

let s: TuiSession = init_tui(&plan, heme_terminal::Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 800, ws_ypixel: 480 });
assert!(s.rt.keys.cursor.form.w == 10 && s.rt.keys.cursor.form.h == 20 && s.rt.keys.cursor.pixels_source == 1);
let s0: TuiSession = init_tui(&plan, heme_terminal::Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 });
assert!(s0.rt.keys.cursor.form.w == 0 && s0.rt.keys.cursor.form.h == 0 && s0.rt.keys.cursor.pixels_source == 0);
Ok(())
}
});
}
