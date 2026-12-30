//! `apps/bdu/du_tui_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_du_cli::*;
#[allow(unused_imports)]
use crate::tests_du_ncdu::*;
#[allow(unused_imports)]
use crate::tests_du_scan::*;
#[allow(unused_imports)]
use crate::tests_du::*;
#[allow(unused_imports)]
use crate::tests_report_parity::*;
#[allow(unused_imports)]
use crate::tests_sum_fast::*;

pub(crate) fn key_ev(ch: u32) -> heme_terminal::Event {
heme_terminal::Event::Key { code: ch, mods: 0, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None }
}

pub(crate) fn mod_key_ev(ch: u32, mods: u8) -> heme_terminal::Event {
heme_terminal::Event::Key { code: ch, mods, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None }
}

#[test]
fn chord_modifiers_do_not_trigger_bdu_shortcuts_or_confirm_permanent_delete() {
rt::testing::check(|| {
let mut t: Tree = Tree::new("/Users/demo", "/Users/demo", 0, 4096, 4096, 0);
let mut nb: Bytes = Bytes::new();
let mut es: Vec<RawEntry> = Vec::new();
es.push(mk_entry(&mut nb, "alpha", EntryKind::Dir, 4096, 4096, 0, 1, 1));
es.push(mk_entry(&mut nb, "big.log", EntryKind::File, 16384, 15000, 0, 2, 1));
es.push(mk_entry(&mut nb, "tiny.txt", EntryKind::File, 4096, 12, 0, 3, 1));
let _ = apply_span_dirs(&mut t, zero_own(0), &es, &nb, ROOT_ID);
let opts = BrowserOpts { apparent: false, si: false, read_only: false, imported: false };
let mut st: BrowserState = BrowserState::new(opts);
st.refresh(&t);
st.status = Str::lit("keep");
assert!(matches!(st.on_event(&t, mod_key_ev(b'q' as u32, heme_terminal::MOD_CTRL)), UiAction::None));
assert!(matches!(st.on_event(&t, mod_key_ev(b'q' as u32, heme_terminal::MOD_ALT)), UiAction::None));
assert!(matches!(st.on_event(&t, mod_key_ev(b'j' as u32, heme_terminal::MOD_CTRL)), UiAction::None));
assert!(matches!(st.on_event(&t, mod_key_ev(b'k' as u32, heme_terminal::MOD_CTRL)), UiAction::None));
assert!(matches!(st.on_event(&t, mod_key_ev(b'd' as u32, heme_terminal::MOD_ALT)), UiAction::None));
assert!(matches!(st.on_event(&t, mod_key_ev(b'd' as u32, heme_terminal::MOD_SUPER)), UiAction::None));
assert!(st.cursor == 1 && matches!(st.modal, Modal::None) && st.status == "keep");
// Shift+G still jumps to the end; Ctrl-U pages up while Ctrl-Alt-U is ignored.
let _ = st.on_event(&t, mod_key_ev(b'G' as u32, heme_terminal::MOD_SHIFT));
assert!(st.cursor == 3 && st.status == "");
let _ = st.on_event(&t, mod_key_ev(b'u' as u32, heme_terminal::MOD_CTRL | heme_terminal::MOD_ALT));
assert_eq!(st.cursor, 3);
let _ = st.on_event(&t, mod_key_ev(b'u' as u32, heme_terminal::MOD_CTRL));
assert!(st.cursor < 3);
// Filter ignores chorded keys (including Ctrl-Escape) and keeps Shift/lock-modified text.
let _ = st.on_event(&t, key_ev(b'/' as u32));
let _ = st.on_event(&t, mod_key_ev(b'a' as u32, heme_terminal::MOD_CTRL));
let _ = st.on_event(&t, mod_key_ev(heme_terminal::KEY_ESCAPE, heme_terminal::MOD_CTRL));
assert!(matches!(st.modal, Modal::Filter) && st.filter == "");
let _ = st.on_event(&t, mod_key_ev(b'b' as u32, heme_terminal::MOD_NUM_LOCK));
assert_eq!(&*st.filter, "b");
let _ = st.on_event(&t, key_ev(heme_terminal::KEY_ESCAPE));
// ConfirmDelete rejects Ctrl-Y and Alt-Y (cancelling) and accepts Shift+Y.
st.cursor = 1;
for &m in [heme_terminal::MOD_CTRL, heme_terminal::MOD_ALT, heme_terminal::MOD_SUPER].iter() {
let _ = st.on_event(&t, key_ev(b'd' as u32));
assert!(matches!(st.modal, Modal::ConfirmDelete(..)));
assert!(matches!(st.on_event(&t, mod_key_ev(b'y' as u32, m)), UiAction::None));
assert!(matches!(st.modal, Modal::None) && st.status == "delete cancelled");
}
let _ = st.on_event(&t, key_ev(b'd' as u32));
assert!(matches!(st.on_event(&t, mod_key_ev(b'Y' as u32, heme_terminal::MOD_SHIFT)), UiAction::Delete(..)));
Ok(())
});
}

#[test]
fn option_a_tui_view_reducer_climbparent_imported_rescan_guard_and_zero_attr_reverse_truecolor_grid_paint() {
rt::testing::check(|| {
assert_eq!(&*normalize_abs_path("/Users/demo", "code/./project/..", rt::path::host_flavor()), "/Users/demo/code");
assert!(climb_parent_path("/Users/demo/code", "/", rt::path::host_flavor()) == Some((Str::lit("/Users/demo"), Str::lit("code"))));
assert!(climb_parent_path("/Users", "/", rt::path::host_flavor()) == Some((Str::lit("/"), Str::lit("Users"))));
assert!(matches!(climb_parent_path("/", "/", rt::path::host_flavor()), None));
let mut t: Tree = Tree::new("/Users/demo", "/Users/demo", 0, 4096, 4096, 0);
let mut nb: Bytes = Bytes::new();
let mut es: Vec<RawEntry> = Vec::new();
es.push(mk_entry(&mut nb, "alpha", EntryKind::Dir, 4096, 4096, 0, 1, 1));
es.push(mk_entry(&mut nb, "big.log", EntryKind::File, 16384, 15000, 0, 2, 1));
es.push(mk_entry(&mut nb, "tiny.txt", EntryKind::File, 4096, 12, 0, 3, 1));
let _ = apply_span_dirs(&mut t, zero_own(0), &es, &nb, ROOT_ID);
let mut st: BrowserState = BrowserState::new(BrowserOpts { apparent: false, si: false, read_only: false, imported: false });
st.refresh(&t);
// Live non-root directory has `/..` at row 0 and starts cursor on row 1 ("alpha")
assert!(st.has_parent_row && st.rows.len() == 3 && st.cursor == 1 && t.name_of(st.rows[0]) == "alpha");
let _ = st.on_event(&t, key_ev(b'j' as u32));
assert_eq!(st.cursor, 2);
let _ = st.on_event(&t, key_ev(b'k' as u32));
assert_eq!(st.cursor, 1);
let _ = st.on_event(&t, key_ev(heme_terminal::KEY_ENTER));
assert!(st.cur_dir != ROOT_ID && st.has_parent_row);
let _ = st.on_event(&t, key_ev(b'h' as u32));
assert!(st.cur_dir == ROOT_ID && st.cursor == 1);
// Climbing above starting root via 'h' or Enter on `/..` emits UiAction.ClimbParent!
assert!(matches!(st.on_event(&t, key_ev(b'h' as u32)), UiAction::ClimbParent));
let _ = st.on_event(&t, key_ev(b'k' as u32));
assert_eq!(st.cursor, 0);
assert!(matches!(st.on_event(&t, key_ev(heme_terminal::KEY_ENTER)), UiAction::ClimbParent));
// Re-anchoring via pending_anchor_name selects "big.log"
st.pending_anchor_name = Str::lit("big.log");
st.refresh(&t);
assert!(st.selected_node() == find_child(&t, ROOT_ID, "big.log"));
let _ = st.on_event(&t, key_ev(b'g' as u32));
assert!(matches!(st.bar_mode, BarMode::Bar));
let _ = st.on_event(&t, key_ev(b'a' as u32));
assert!(st.apparent);
let _ = st.on_event(&t, key_ev(b'n' as u32));
assert!(matches!(st.sort_key, SortKey::Name));
let _ = st.on_event(&t, key_ev(b'/' as u32));
let _ = st.on_event(&t, key_ev(b'b' as u32));
let _ = st.on_event(&t, key_ev(b'i' as u32));
assert!(st.rows.len() == 1 && t.name_of(st.rows[0]) == "big.log");
let _ = st.on_event(&t, key_ev(heme_terminal::KEY_ESCAPE));
assert_eq!(st.rows.len() as u64, 3);
// Ensure cursor is on an actual entry (not `/..`) before testing delete
st.cursor = 1;
let _ = st.on_event(&t, key_ev(b'd' as u32));
assert!(matches!(st.modal, Modal::ConfirmDelete(..)));
let mut grid: heme_terminal::Grid = heme_terminal::new_grid(80, 24);
let mut scratch: Bytes = Bytes::with_capacity(256);
let stats: ScanStats = ScanStats { files: 2, symlinks: 0, dirs: 1, errors: 0, excluded: 0, elapsed_ms: 1, done: true };
paint_browser(&mut grid, &t, &st, stats, &mut scratch);
// Verify zero ATTR_REVERSE anywhere in Option A truecolor frame + #161922 header + ▍ accent
for idx in 0..(80u64 * 24) {
assert!(!heme_terminal::attr_has(heme_terminal::unpack_attr(grid.next_a[idx as usize]), heme_terminal::ATTR_REVERSE));
}
assert!(heme_terminal::unpack_bg(grid.next_b[0]) == heme_terminal::hex_color(0x161922));
assert_eq!(heme_terminal::unpack_glyph(grid.next_a[(3 * 80) as usize]), 0x258D);
assert!(heme_terminal::unpack_bg(grid.next_b[(3 * 80) as usize]) == heme_terminal::hex_color(0x1F2937));
assert!(matches!(st.on_event(&t, key_ev(b'n' as u32)), UiAction::None) && matches!(st.modal, Modal::None));
let _ = st.on_event(&t, key_ev(b'd' as u32));
assert!(matches!(st.on_event(&t, key_ev(b'y' as u32)), UiAction::Delete(..)));
st.read_only = true;
let _ = st.on_event(&t, key_ev(b'd' as u32));
assert!(matches!(st.modal, Modal::None) && st.status.contains("read-only"));
let _ = st.on_event(&t, key_ev(b'?' as u32));
assert!(matches!(st.modal, Modal::Help));
heme_terminal::clear(&mut grid);
paint_browser(&mut grid, &t, &st, stats, &mut scratch);
let _ = st.on_event(&t, key_ev(heme_terminal::KEY_ESCAPE));
assert!(matches!(st.on_event(&t, key_ev(b'r' as u32)), UiAction::Rescan));
// Audit B6: imported snapshot disables Rescan ('r') and climbing above snapshot root!
let mut st_imp: BrowserState = BrowserState::new(BrowserOpts { apparent: false, si: false, read_only: true, imported: true });
st_imp.refresh(&t);
assert!(!st_imp.has_parent_row);
assert!(matches!(st_imp.on_event(&t, key_ev(b'h' as u32)), UiAction::None));
assert!(matches!(st_imp.on_event(&t, key_ev(b'r' as u32)), UiAction::None));
assert_eq!(&*st_imp.status, "imported snapshot: rescan disabled");
assert!(matches!(st.on_event(&t, key_ev(b'q' as u32)), UiAction::Quit));
Ok(())
});
}

/// A scripted key: armed once any painted row contains `after` (at once when empty), then sent
/// `delay_ns` later.
#[derive(Debug)]
pub(crate) struct FakeKey {
pub(crate) after: Str,
pub(crate) delay_ns: u64,
pub(crate) bytes: Str,
}

/// What a `FakeTui` saw, readable after the session consumed the port.
#[derive(Debug)]
pub(crate) struct FakeLog {
pub(crate) first_frame_ns: u64,
pub(crate) scanning_frame_ns: u64,
pub(crate) slow_ns: u64,
pub(crate) slow_row: Str,
pub(crate) key_ns: u64,
pub(crate) frames: u64,
pub(crate) rows: Vec<Str>,
}

/// A scripted in-memory terminal: real monotonic time, keys sent on cue, every painted grid read
/// back as text rows.
#[derive(Debug)]
pub(crate) struct FakeTui {
pub(crate) t0: u64,
pub(crate) cols: u64,
pub(crate) keys: Vec<FakeKey>,
pub(crate) next_key: u64,
pub(crate) armed_ns: u64,
pub(crate) slow_needle: Str,
pub(crate) log: std::sync::Arc<rt::sync::Mutex<FakeLog>>,
pub(crate) nap: WaitFlag,
}

pub(crate) const FAKE_CLOSE_CODE: i32 = 0;

pub(crate) const FAKE_ABANDON_CODE: i32 = 77;

pub(crate) fn grid_rows(g: &heme_terminal::Grid) -> Vec<Str> {
let mut out: Vec<Str> = Vec::with_capacity(g.rows as usize);
for r in 0..g.rows {
let mut s: Str = Str::new();
for c in 0..g.cols {
let cp: u32 = heme_terminal::unpack_glyph(g.next_a[(r * g.cols + c) as usize]);
if cp < 32 || cp >= 0x110000 {
s.push_str(" ");
} else {
s.push_str(&rt::text::from_scalar(cp));
}
}
out.push(s);
}
out
}

pub(crate) fn rows_find(rows: &Vec<Str>, needle: &str) -> Option<u64> {
for i in 0..rows.len() as u64 {
if rows[i as usize].contains(needle) {
return Some(i);
}
}
None
}

pub(crate) fn fake_close(p: FakeTui) {
let FakeTui { log, nap, .. } = p;
rt::Shared::release_mutex::<FakeLog>(log);
rt::WaitFlag::close(nap);
}

impl TuiPort for FakeTui {
fn port_live(&self) -> bool {
self.cols > 0
}
fn port_size(&self) -> (u64, u64) {
(self.cols, 24)
}
fn port_read(&mut self, deadline: u64, dest: &mut [u8]) -> i64 {
loop {
let now: u64 = now_ns();
if self.next_key < self.keys.len() as u64 {
if self.armed_ns == 0 && self.keys[self.next_key as usize].after.is_empty() {
self.armed_ns = now + self.keys[self.next_key as usize].delay_ns;
}
if self.armed_ns != 0 && now >= self.armed_ns {
let k: Str = self.keys[self.next_key as usize].bytes.clone();
for i in 0..k.len() as u64 {
dest[i as usize] = k.as_bytes()[i as usize];
}
self.next_key += 1;
self.armed_ns = 0;
let at: u64 = now - self.t0;
(|l: &mut FakeLog| -> ()  {
l.key_ns = at;
})(&mut *self.log.lock());
return k.len() as u64 as i64;
}
} else if deadline == 0 {
return -1;
}
if deadline != 0 && now >= deadline {
return 0;
}
let mut until: u64 = now + 2_000_000;
if deadline != 0 && deadline < until {
until = deadline;
}
if self.armed_ns != 0 && self.armed_ns < until {
until = self.armed_ns;
}
let _ = self.nap.wait_timeout(if until > now {
until - now
} else {
1
});
}
}
fn port_write(&mut self, frame: &[u8]) -> bool {
self.cols > 0 && !frame.is_empty()
}
fn port_frame(&mut self, g: &heme_terminal::Grid, now_ns: u64) {
let rows: Vec<Str> = grid_rows(g);
if self.armed_ns == 0 && self.next_key < self.keys.len() as u64 {
let after: Str = self.keys[self.next_key as usize].after.clone();
if !after.is_empty() && matches!(rows_find(&rows, &after), Some(_)) {
self.armed_ns = now_ns + self.keys[self.next_key as usize].delay_ns;
}
}
let at: u64 = now_ns - self.t0;
let slow_at: Option<u64> = if !self.slow_needle.is_empty() {
rows_find(&rows, &self.slow_needle)
} else {
None
};
let scan_at: Option<u64> = rows_find(&rows, "● scanning");
(|l: &mut FakeLog| -> ()  {
l.frames += 1;
if l.first_frame_ns == 0 {
l.first_frame_ns = at;
}
if l.scanning_frame_ns == 0 && matches!(scan_at, Some(_)) {
l.scanning_frame_ns = at;
}
if l.slow_ns == 0 {
if let Some(i) = slow_at {
if rows[i as usize].contains("slow: ") {
l.slow_ns = at;
l.slow_row = rows[i as usize].clone();
}
}
}
l.rows = rt::clone_vec(&rows);
})(&mut *self.log.lock());
}
fn port_close(self) -> i32 {
fake_close(self);
FAKE_CLOSE_CODE
}
fn port_abandon(self) -> i32 {
fake_close(self);
FAKE_ABANDON_CODE
}
}

pub(crate) fn fake_log() -> std::sync::Arc<rt::sync::Mutex<FakeLog>> {
std::sync::Arc::new(rt::sync::Mutex::new(FakeLog { first_frame_ns: 0, scanning_frame_ns: 0, slow_ns: 0, slow_row: Str::new(), key_ns: 0, frames: 0, rows: Vec::new() }))
}

pub(crate) fn read_log(log: &std::sync::Arc<rt::sync::Mutex<FakeLog>>) -> FakeLog {
(|l: &mut FakeLog| FakeLog { first_frame_ns: l.first_frame_ns, scanning_frame_ns: l.scanning_frame_ns, slow_ns: l.slow_ns, slow_row: l.slow_row.clone(), key_ns: l.key_ns, frames: l.frames, rows: rt::clone_vec(&l.rows) })(&mut *log.lock())
}

/// Runs a whole TUI session over `FakeTui` against `root`, scanning first (as `bdu` on a TTY).
pub(crate) fn run_fake_session<H: OpenHook>(root: &str, threads: u64, t0: u64, keys: Vec<FakeKey>, slow_needle: &str, log: &std::sync::Arc<rt::sync::Mutex<FakeLog>>, st: &mut BrowserState, hook: &H) -> TuiEnd {
let fake = FakeTui { t0, cols: 160, keys, next_key: 0, armed_ns: 0, slow_needle: rt::owned(&slow_needle), log: std::sync::Arc::clone(log), nap: rt::WaitFlag::new() };
let mut rb: Bytes = Bytes::with_capacity(root.len());
rt::push_bytes(&mut rb, root.as_bytes());
let mut opts: ScanOpts = ScanOpts::default();
opts.threads = threads;
run_tui_with::<FakeTui, H>(SessionPort::Pure(fake), st, Tree::new(root, root, 0, 0, 0, 0), root, &rb, "/", &opts, true, hook)
}

pub(crate) fn tui_state() -> BrowserState {
BrowserState::new(BrowserOpts { apparent: false, si: false, read_only: true, imported: false })
}

#[test]
fn phase_2_tui_paints_its_first_frame_while_the_root_openat_is_stalled_then_lands_the_exact_tree() {
rt::testing::check(|| {
{
let _layer_9 = rt::sys::SystemEnv::provide();
let _layer_10 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("p2-first-frame")?;
let end_8__ = 'defer_8: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/sub"])) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/big.bin"]), 65536) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/small.bin"]), 100) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/sub/c.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_8 Err(e.into()) };
let hook = DepthStallHook { needle: Str::lit("p2-first-frame"), stall_ns: 600_000_000, max_stalls: 1, entered: rt::Atomic::<u64>::new(0), release: rt::WaitFlag::new() };
let log = fake_log();
let mut st: BrowserState = tui_state();
let t0: u64 = now_ns();
let end: TuiEnd = run_fake_session::<DepthStallHook>(&root, 4, t0, vec![FakeKey { after: Str::lit("big.bin"), delay_ns: 0, bytes: Str::lit("q") }], "", &log, &mut st, &hook);
let DepthStallHook { entered, release, .. } = hook;
let _ = rt::Atomic::<u64>::into_inner(entered);
rt::WaitFlag::close(release);
let seen: FakeLog = read_log(&log);
rt::Shared::release_mutex::<FakeLog>(log);
let (mut gt, mut gsc) = scan_at(&root, ScanOpts::default());
gsc.scan_all(&mut gt);
assert!(seen.first_frame_ns < 100_000_000 && seen.scanning_frame_ns < 100_000_000);
assert!(seen.key_ns >= 600_000_000);
assert!(end.code == FAKE_CLOSE_CODE && !end.abandoned && end.root_errno == 0);
assert!(end.tree.file_count == 3 && end.tree.dir_count == gt.dir_count && end.tree.nodes[0].dsize == gt.nodes[0].dsize && end.tree.nodes[0].asize == gt.nodes[0].asize);
assert!(matches!(rows_find(&seen.rows, "big.bin"), Some(_)) && matches!(rows_find(&seen.rows, "/sub"), Some(_)));
assert!(matches!(rows_find(&seen.rows, "● scanning"), None));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_8__
}
});
}

#[test]
fn phase_2_a_worker_stalled_2s_shows_its_live_path_in_the_status_bar_and_q_exits_in_20_ms() {
rt::testing::check(|| {
{
let _layer_12 = rt::sys::SystemEnv::provide();
let _layer_13 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("p2-slow")?;
let end_11__ = 'defer_11: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/w/l2/l3/deep_wedge"])) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/w/l2/l3/deep_wedge/f.bin"]), 64) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/top.bin"]), 64) { Ok(v) => v, Err(e) => break 'defer_11 Err(e.into()) };
let hook = DepthStallHook { needle: Str::lit("deep_wedge"), stall_ns: 2_900_000_000, max_stalls: 0, entered: rt::Atomic::<u64>::new(0), release: rt::WaitFlag::new() };
let log = fake_log();
let mut st: BrowserState = tui_state();
let t0: u64 = now_ns();
let end: TuiEnd = run_fake_session::<DepthStallHook>(&root, 4, t0, vec![FakeKey { after: Str::lit("slow: "), delay_ns: 0, bytes: Str::lit("q") }], "deep_wedge", &log, &mut st, &hook);
let DepthStallHook { entered, release, .. } = hook;
let got_entered: u64 = rt::Atomic::<u64>::into_inner(entered);
rt::WaitFlag::close(release);
let seen: FakeLog = read_log(&log);
rt::Shared::release_mutex::<FakeLog>(log);
assert_eq!(got_entered, 1);
assert!(seen.slow_ns >= 2_000_000_000 && seen.slow_ns <= 2_400_000_000);
assert!(seen.slow_row.contains(&*rt::text(&[&" slow: ", &root, &"/w/l2/l3/deep_wedge (2s in the kernel)"])));
assert!(end.abandoned && end.code == FAKE_ABANDON_CODE);
assert!(end.quit_ns - t0 < 2_900_000_000 && end.end_ns - end.quit_ns <= 20_000_000);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_11__
}
});
}

#[test]
fn phase_2_ctrl_c_during_a_wedged_root_openat_on_j_1_restores_the_terminal_and_exits_in_20_ms() {
rt::testing::check(|| {
{
let _layer_15 = rt::sys::SystemEnv::provide();
let _layer_16 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("p2-ctrlc-root")?;
let end_14__ = 'defer_14: {
match write_n(&rt::text(&[&root, &"/a.bin"]), 64) { Ok(v) => v, Err(e) => break 'defer_14 Err(e.into()) };
let hook = DepthStallHook { needle: Str::lit("p2-ctrlc-root"), stall_ns: 1_500_000_000, max_stalls: 1, entered: rt::Atomic::<u64>::new(0), release: rt::WaitFlag::new() };
let log = fake_log();
let mut st: BrowserState = tui_state();
let t0: u64 = now_ns();
let end: TuiEnd = run_fake_session::<DepthStallHook>(&root, 1, t0, vec![FakeKey { after: Str::lit("● scanning"), delay_ns: 150_000_000, bytes: Str::lit("\u{3}") }], "", &log, &mut st, &hook);
let DepthStallHook { entered, release, .. } = hook;
let _ = rt::Atomic::<u64>::into_inner(entered);
rt::WaitFlag::close(release);
let seen: FakeLog = read_log(&log);
rt::Shared::release_mutex::<FakeLog>(log);
assert!(seen.first_frame_ns < 100_000_000 && seen.key_ns >= 150_000_000 && seen.key_ns < 400_000_000);
assert!(end.abandoned && end.code == FAKE_ABANDON_CODE);
assert!(end.end_ns - end.quit_ns <= 20_000_000 && end.quit_ns - t0 < 1_500_000_000);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_14__
}
});
}

#[test]
fn phase_2_unstalled_scan_joins_cleanly_r_rescans_in_the_background_keeping_sort_q_closes() {
rt::testing::check(|| {
{
let _layer_19 = rt::sys::SystemEnv::provide();
let _layer_20 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("p2-rescan")?;
let end_17__ = 'defer_17: {
for i in 0..6u64 {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/d", &i, &"/e"])) { Ok(v) => v, Err(e) => break 'defer_17 Err(e.into()) };
match write_n(&rt::text(&[&root, &"/d", &i, &"/e/f.bin"]), 512 * (i + 1)) { Ok(v) => v, Err(e) => break 'defer_17 Err(e.into()) };
}
match write_n(&rt::text(&[&root, &"/zeta.bin"]), 9000) { Ok(v) => v, Err(e) => break 'defer_17 Err(e.into()) };
let log = fake_log();
let mut st: BrowserState = tui_state();
let t0: u64 = now_ns();
let keys: Vec<FakeKey> = vec![FakeKey { after: Str::lit("zeta.bin"), delay_ns: 0, bytes: Str::lit("n") }, FakeKey { after: Str::lit("name"), delay_ns: 0, bytes: Str::lit("r") }, FakeKey { after: Str::new(), delay_ns: 300_000_000, bytes: Str::lit("q") }];
let end: TuiEnd = run_fake_session::<NoOpenHook>(&root, 4, t0, keys, "", &log, &mut st, &NoOpenHook {  });
let seen: FakeLog = read_log(&log);
rt::Shared::release_mutex::<FakeLog>(log);
let (mut gt, mut gsc) = scan_at(&root, ScanOpts::default());
gsc.scan_all(&mut gt);
assert!(end.code == FAKE_CLOSE_CODE && !end.abandoned && end.root_errno == 0);
assert!(end.tree.file_count == gt.file_count && end.tree.dir_count == gt.dir_count && end.tree.nodes[0].dsize == gt.nodes[0].dsize);
assert!(matches!(st.sort_key, SortKey::Name) && st.rows.len() == 7 && end.tree.name_of(st.rows[0]) == "d0");
assert!(matches!(rows_find(&seen.rows, "zeta.bin"), Some(_)) && matches!(rows_find(&seen.rows, "● scanning"), None));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_17__
}
});
}

pub struct BothTtyStdio;
impl BothTtyStdio {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for BothTtyStdio {
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::stdio::read_in(into)
}
fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_out(bytes)
}
fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_err_bytes(bytes)
}
fn eprintln(&self, s: &str) {
rt::sys::stdio::eprintln(s);
}
fn is_tty(&self, fd: i32) -> bool {
fd == 0 || fd == 1
}
}

pub struct StdoutOnlyTtyStdio;
impl StdoutOnlyTtyStdio {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for StdoutOnlyTtyStdio {
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::stdio::read_in(into)
}
fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_out(bytes)
}
fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_err_bytes(bytes)
}
fn eprintln(&self, s: &str) {
rt::sys::stdio::eprintln(s);
}
fn is_tty(&self, fd: i32) -> bool {
fd == 1
}
}

pub struct StdinOnlyTtyStdio;
impl StdinOnlyTtyStdio {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for StdinOnlyTtyStdio {
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::stdio::read_in(into)
}
fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_out(bytes)
}
fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_err_bytes(bytes)
}
fn eprintln(&self, s: &str) {
rt::sys::stdio::eprintln(s);
}
fn is_tty(&self, fd: i32) -> bool {
fd == 0
}
}

#[test]
fn interactive_tui_gates_on_isatty_0_isatty_1_and_falls_back_cleanly_when_stdin_is_not_a_tty() {
rt::testing::check(|| {
let auto_opts: AppOpts = parse_args(&vec![Str::lit(".")])?;
let no_tui_opts: AppOpts = parse_args(&vec![Str::lit("--no-tui"), Str::lit(".")])?;
let json_opts: AppOpts = parse_args(&vec![Str::lit("--json"), Str::lit(".")])?;
{
let _layer_24 = rt::sys::stdio::Capture::provide();

{
let _layer_21 = BothTtyStdio::provide();

assert!(should_use_tui(&auto_opts));
assert!(!should_use_tui(&no_tui_opts));
assert!(!should_use_tui(&json_opts));
}
{
let _layer_22 = StdoutOnlyTtyStdio::provide();

assert!(!should_use_tui(&auto_opts));
}
{
let _layer_23 = StdinOnlyTtyStdio::provide();

assert!(!should_use_tui(&auto_opts));
}
assert!(!should_use_tui(&auto_opts));
}
// PTY EOF / Ctrl-D in raw mode also exits BrowserState cleanly so `script ... </dev/null` never hangs.
let tree: Tree = Tree::new("/r", "/r", 0, 0, 0, 0);
let mut st: BrowserState = tui_state();
let mut ks: heme_terminal::InputStream = heme_terminal::input_stream();
let ev_eof: heme_terminal::Event = heme_terminal::decode(&mut ks, b"\x04\x00", 0);
assert!(matches!(st.on_event(&tree, ev_eof), UiAction::Quit));
let ev_nul: heme_terminal::Event = heme_terminal::decode(&mut ks, b"\x04\x00", 0);
assert!(matches!(st.on_event(&tree, ev_nul), UiAction::Quit));
{
let _layer_28 = rt::tasks::deterministic();
let _layer_29 = rt::sys::SystemFs::provide();
let _layer_30 = rt::sys::SystemEnv::provide();
let _layer_31 = rt::sys::clock::Live::provide();
let _layer_32 = rt::sys::stdio::Capture::provide();

let root: Str = fresh_dir("tty-gate")?;
let end_25__ = 'defer_25: {
match write_n(&rt::text(&[&root, &"/alpha.bin"]), 4096) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
{
let _layer_26 = StdoutOnlyTtyStdio::provide();

let rc: u8 = match run_words(&vec![root.clone()]) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
let out: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
assert_eq!(rc, 0);
assert!(out.contains("hdu:") && out.contains("alpha.bin"));
assert!(!out.contains("\u{1b}[?1049h"));
}
rt::sys::stdio::Capture::clear_stdout();
{
let _layer_27 = StdinOnlyTtyStdio::provide();

let rc2: u8 = match run_words(&vec![root.clone()]) { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
let out2: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_25 Err(e.into()) };
assert_eq!(rc2, 0);
assert!(out2.contains("hdu:") && out2.contains("alpha.bin"));
assert!(!out2.contains("\u{1b}[?1049h"));
Ok(())
}
};
let _ = rt::os::remove_all(&root);
end_25__
}
});
}

pub(crate) fn grid_row_text(g: &heme_terminal::Grid, row: u64) -> Str {
let mut b: Bytes = Bytes::with_capacity((g.cols * 4) as usize);
for c in 0..g.cols {
let gl: u32 = heme_terminal::unpack_glyph(g.next_a[(row * g.cols + c) as usize]);
if gl != 0 {
rt::push_bytes(&mut b, rt::text::from_scalar(gl).as_bytes());
}
}
bytes_to_str_lossy(&b, 0, b.len() as u64)
}

#[test]
fn audit_p0_control_bytes_stay_visible_in_the_tui_and_a_delete_nobody_can_see_is_refused() {
rt::testing::check(|| {
{
let _layer_35 = rt::tasks::deterministic();
let _layer_36 = rt::sys::SystemEnv::provide();
let _layer_37 = rt::sys::SystemFs::provide();

let mut t: Tree = Tree::new("/var/tmp/very/long/path/that/leaves/room/for/one/badge", "root", 0, 0, 0, 0);
let mut nb: Bytes = Bytes::new();
let mut es: Vec<RawEntry> = Vec::new();
es.push(mk_entry(&mut nb, "nl\nfake.txt", EntryKind::File, 9000, 9000, 0, 1, 1));
es.push(mk_entry(&mut nb, "nlfake.txt", EntryKind::File, 8000, 8000, 0, 2, 1));
es.push(mk_entry(&mut nb, "nlfake2.txt", EntryKind::File, 7000, 7000, 0, 3, 1));
let _ = apply_span_dirs(&mut t, zero_own(0), &es, &nb, ROOT_ID);
let mut st: BrowserState = BrowserState::new(BrowserOpts { apparent: false, si: false, read_only: true, imported: false });
st.refresh(&t);
let mut grid: heme_terminal::Grid = heme_terminal::new_grid(80, 24);
let mut scratch: Bytes = Bytes::with_capacity(256);
let stats: ScanStats = ScanStats { files: 3, symlinks: 0, dirs: 0, errors: 0, excluded: 0, elapsed_ms: 1, done: true };
paint_browser(&mut grid, &t, &st, stats, &mut scratch);
// `nl\nfake.txt` and `nlfake.txt` must never paint the same row: the newline is escaped.
let mut fb: Bytes = Bytes::with_capacity(512);
for r in 0..6u64 {
rt::push_bytes(&mut fb, grid_row_text(&grid, r).as_bytes());
}
let frame: Str = bytes_to_str_lossy(&fb, 0, fb.len() as u64);
assert!(frame.contains("nl\\nfake.txt") && frame.contains("nlfake.txt"));
// The read-only badge survives a path long enough to be clipped.
assert!(grid_row_text(&grid, 0).contains("[read-only]"));
// A terminal too small to paint the confirmation refuses the delete instead of asking.
st.read_only = false;
st.set_terminal(40, 8);
assert!(matches!(st.on_event(&t, key_ev(b'd' as u32)), UiAction::None));
assert!(matches!(st.modal, Modal::None) && st.status.contains("too small"));
st.set_terminal(80, 24);
let _ = st.on_event(&t, key_ev(b'd' as u32));
assert!(matches!(st.modal, Modal::ConfirmDelete(..)));
st.set_terminal(30, 6);
assert!(matches!(st.on_event(&t, key_ev(b'y' as u32)), UiAction::None) && st.status.contains("too small"));
st.set_terminal(80, 24);
let _ = st.on_event(&t, key_ev(b'd' as u32));
assert!(matches!(st.on_event(&t, key_ev(b'n' as u32)), UiAction::None));
Ok(())
}
});
}

/// Recorded activity from a single `tui_pump` call over `ScriptedScanPort`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PumpLog {
pub(crate) reads: u64,
pub(crate) frames: u64,
pub(crate) saw_zero_deadline: bool,
pub(crate) saw_nonzero_deadline: bool,
pub(crate) saw_scanning_banner: bool,
}

/// Two-flag handshake so `ScriptedScanPort` can ask a sibling task to call `SlowProgress.finish`
/// on a chosen read and wait until it completes, with no sleeps.
#[derive(Debug)]
pub(crate) struct FinishGate {
pub(crate) go: WaitFlag,
pub(crate) done: WaitFlag,
}

pub(crate) fn release_finish_gate(gate: std::sync::Arc<FinishGate>) {
rt::Shared::release_with::<FinishGate>(gate, |g: FinishGate| {
let FinishGate { go, done } = g;
rt::WaitFlag::close(go);
rt::WaitFlag::close(done);
});
}

pub(crate) fn finish_on_gate(gate: &std::sync::Arc<FinishGate>, prog: &SlowProgress) {
let signaled: bool = rt::sync::with(&gate, |g: &FinishGate| g.go.wait_timeout(5_000_000_000));
if signaled {
SlowProgress::finish(prog);
}
rt::sync::with(&gate, |g: &FinishGate| g.done.notify_all());
}

/// Deterministic `TuiPort` that feeds scripted byte chunks on each `port_read` (empty string means
/// a timeout `0`; exhausted inputs return `-1` EOF) and optionally triggers `gate` on one read.
#[derive(Debug)]
pub(crate) struct ScriptedScanPort {
pub(crate) inputs: Vec<Str>,
pub(crate) next_read: u64,
pub(crate) finish_on_read: u64,
pub(crate) gate: Option<std::sync::Arc<FinishGate>>,
pub(crate) log: std::sync::Arc<rt::sync::Mutex<PumpLog>>,
}

pub(crate) fn pump_log() -> std::sync::Arc<rt::sync::Mutex<PumpLog>> {
std::sync::Arc::new(rt::sync::Mutex::new(PumpLog { reads: 0, frames: 0, saw_zero_deadline: false, saw_nonzero_deadline: false, saw_scanning_banner: false }))
}

pub(crate) fn read_pump_log(log: &std::sync::Arc<rt::sync::Mutex<PumpLog>>) -> PumpLog {
(|l: &mut PumpLog| PumpLog { reads: l.reads, frames: l.frames, saw_zero_deadline: l.saw_zero_deadline, saw_nonzero_deadline: l.saw_nonzero_deadline, saw_scanning_banner: l.saw_scanning_banner })(&mut *log.lock())
}

pub(crate) fn scripted_close(p: ScriptedScanPort) -> i32 {
let ScriptedScanPort { gate, log, .. } = p;
match gate {
Some(g) => release_finish_gate(g),
None => {},
}
rt::Shared::release_mutex::<PumpLog>(log);
FAKE_CLOSE_CODE
}

impl TuiPort for ScriptedScanPort {
fn port_live(&self) -> bool {
let _ = self;
true
}
fn port_size(&self) -> (u64, u64) {
let _ = self;
(80, 24)
}
fn port_read(&mut self, deadline: u64, dest: &mut [u8]) -> i64 {
let idx: u64 = self.next_read;
self.next_read += 1;
(|l: &mut PumpLog| -> ()  {
l.reads += 1;
if deadline == 0 {
l.saw_zero_deadline = true;
} else {
l.saw_nonzero_deadline = true;
}
})(&mut *self.log.lock());
if idx == self.finish_on_read {
match &self.gate {
Some(sg) => {
rt::sync::with(&sg, |g: &FinishGate| {
g.go.notify_all();
let _ = g.done.wait_timeout(5_000_000_000);
});
},
None => {},
}
}
if idx >= self.inputs.len() as u64 {
return -1;
}
let chunk: Str = self.inputs[idx as usize].clone();
for i in 0..chunk.len() as u64 {
dest[i as usize] = chunk.as_bytes()[i as usize];
}
chunk.len() as u64 as i64
}
fn port_write(&mut self, frame: &[u8]) -> bool {
let _ = self;
!frame.is_empty()
}
fn port_frame(&mut self, g: &heme_terminal::Grid, now_ns: u64) {
let _ = now_ns;
let has_banner: bool = matches!(rows_find(&grid_rows(g), "● scanning"), Some(_));
(|l: &mut PumpLog| -> ()  {
l.frames += 1;
if has_banner {
l.saw_scanning_banner = true;
}
})(&mut *self.log.lock());
}
fn port_close(self) -> i32 {
scripted_close(self)
}
fn port_abandon(self) -> i32 {
scripted_close(self)
}
}

pub(crate) fn path_exists(p: &str) -> bool {
match rt::sys::fs::exists(p) { Ok(v) => v, Err(IoError { .. }) => false, }
}

pub(crate) fn close_scripted_port(p: SessionPort<ScriptedScanPort>) {
let _: i32 = match p {
SessionPort::Pure(port) => scripted_close(port),
SessionPort::Host { host, .. } => heme_terminal::Host::close(host),
};
}

pub(crate) fn mk_scripted_port(inputs: Vec<Str>, finish_on_read: u64, gate: Option<std::sync::Arc<FinishGate>>, log: &std::sync::Arc<rt::sync::Mutex<PumpLog>>) -> SessionPort<ScriptedScanPort> {
SessionPort::Pure(ScriptedScanPort { inputs, next_read: 0, finish_on_read, gate, log: std::sync::Arc::clone(log) })
}

#[test]
fn tui_pump_returns_scandone_when_scan_finished_before_entry_stays_idle_after_and_handles_mid_pump_finish() {
rt::testing::check(|| {
{
let _layer_41 = rt::sys::SystemEnv::provide();
let _layer_42 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("tui-pump-scan-done")?;
let end_39__ = 'defer_39: {
let stale_path: Str = join_host_path(&root, "stale.bin");
match write_n(&stale_path, 64) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let (mut tree, mut sc) = scan_at(&root, ScanOpts::default());
sc.scan_all(&mut tree);
let target: NodeId = match find_child(&tree, ROOT_ID, "stale.bin") {
Some(id) => id,
None => ROOT_ID,
};
assert!(target != ROOT_ID);
let stats: ScanStats = tree_stats(&tree);
let mut ui: TuiUi = TuiUi::new(80, 24);
let mut st: BrowserState = BrowserState::new(BrowserOpts { apparent: false, si: false, read_only: false, imported: false });
st.set_terminal(80, 24);
st.refresh(&tree);
assert!(st.selected_node() == Some(target));
// 1. Scan already finished before `tui_pump` starts: returns `ScanDone` immediately without
// painting the stale tree or consuming queued delete input against it.
let mut prog: SlowProgress = SlowProgress::new(1, 0, SLOW_SCAN_INTERVAL_NS, true);
SlowProgress::restart(&mut prog, 100);
SlowProgress::finish(&prog);
assert!(SlowProgress::is_finished(&prog));
let log1 = pump_log();
let (p1, stop1) = tui_pump::<ScriptedScanPort>(mk_scripted_port(vec![Str::lit("dy"), Str::lit("q")], 99, None, &log1), &mut ui, &mut st, &mut tree, stats, &prog, &root, true);
close_scripted_port(p1);
let seen1: PumpLog = read_pump_log(&log1);
rt::Shared::release_mutex::<PumpLog>(log1);
assert!(stop1 == UiStop::ScanDone);
assert!(seen1.frames == 0 && seen1.reads == 0);
assert!(!tree.is_deleted(target) && path_exists(&stale_path));
// 2. Subsequent idle calls after consumption reuse the finished `prog` without spuriously
// returning `ScanDone`.
let log2 = pump_log();
let (p2, stop2) = tui_pump::<ScriptedScanPort>(mk_scripted_port(vec![Str::lit("q")], 99, None, &log2), &mut ui, &mut st, &mut tree, stats, &prog, &root, false);
close_scripted_port(p2);
let seen2: PumpLog = read_pump_log(&log2);
rt::Shared::release_mutex::<PumpLog>(log2);
assert!(stop2 == UiStop::Quit);
assert!(seen2.frames == 1 && seen2.reads == 1);
assert!(seen2.saw_zero_deadline && !seen2.saw_nonzero_deadline && !seen2.saw_scanning_banner);
let log3 = pump_log();
let (p3, stop3) = tui_pump::<ScriptedScanPort>(mk_scripted_port(Vec::new(), 99, None, &log3), &mut ui, &mut st, &mut tree, stats, &prog, &root, false);
close_scripted_port(p3);
let seen3: PumpLog = read_pump_log(&log3);
rt::Shared::release_mutex::<PumpLog>(log3);
assert!(stop3 == UiStop::Closed && seen3.reads == 1);
// 3. Running scan stays active across idle timeouts, blocks delete against the stale tree,
// and returns `ScanDone` once `SlowProgress.finish` runs mid-pump.
SlowProgress::restart(&mut prog, 200);
let gate: std::sync::Arc<FinishGate> = rt::Shared::new::<FinishGate>(FinishGate { go: rt::WaitFlag::new(), done: rt::WaitFlag::new() });
let log4 = pump_log();
let stop4: UiStop = rt::tasks::scope(|scope_40__| {
let t = {
let gate = &gate;
let prog = &prog;
scope_40__.fork(move || -> Result<_, std::convert::Infallible> { { finish_on_gate(gate, prog); Ok(()) } })
};
let (p4, stop) = tui_pump::<ScriptedScanPort>(mk_scripted_port(vec![Str::new(), Str::lit("dy"), Str::new()], 2, Some(std::sync::Arc::clone(&gate)), &log4), &mut ui, &mut st, &mut tree, stats, &prog, &root, true);
close_scripted_port(p4);
rt::sync::with(&gate, |g: &FinishGate| g.go.notify_all());
let _ = t.join();
stop
});
release_finish_gate(gate);
let seen4: PumpLog = read_pump_log(&log4);
rt::Shared::release_mutex::<PumpLog>(log4);
assert!(stop4 == UiStop::ScanDone);
assert!(seen4.reads == 3 && seen4.frames >= 2);
assert!(!seen4.saw_zero_deadline && seen4.saw_nonzero_deadline && seen4.saw_scanning_banner);
assert_eq!(&*st.status, "delete waits for the scan to finish");
assert!(!tree.is_deleted(target) && path_exists(&stale_path));
// 4. Running scan that stays unfinished returns `Quit` when `q` arrives.
SlowProgress::restart(&mut prog, 300);
let log5 = pump_log();
let (p5, stop5) = tui_pump::<ScriptedScanPort>(mk_scripted_port(vec![Str::new(), Str::lit("q")], 99, None, &log5), &mut ui, &mut st, &mut tree, stats, &prog, &root, true);
close_scripted_port(p5);
SlowProgress::close(prog);
let seen5: PumpLog = read_pump_log(&log5);
rt::Shared::release_mutex::<PumpLog>(log5);
assert!(stop5 == UiStop::Quit && seen5.reads == 2);
assert!(!seen5.saw_zero_deadline && seen5.saw_nonzero_deadline && seen5.saw_scanning_banner);
Ok(())
};
let _ = rt::os::remove_all(&root);
end_39__
}
});
}

#[test]
fn run_tui_with_consumes_pre_finished_scans_surfaces_root_errno_and_handles_pre_finished_rescan() {
rt::testing::check(|| {
{
let _layer_44 = rt::tasks::deterministic();
let _layer_45 = rt::sys::SystemEnv::provide();
let _layer_46 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("tui-prefinished")?;
let end_43__ = 'defer_43: {
// Missing root: inline `Tasks.Deterministic` scan finishes before `tui_pump` starts;
// `run_tui_with` must consume `ScanDone` and surface `ENOENT` instead of hanging empty.
let missing: Str = join_host_path(&root, "does-not-exist");
let log_err = fake_log();
let mut st_err: BrowserState = tui_state();
let end_err: TuiEnd = run_fake_session::<NoOpenHook>(&missing, 1, now_ns(), Vec::new(), "", &log_err, &mut st_err, &NoOpenHook {  });
let seen_err: FakeLog = read_log(&log_err);
rt::Shared::release_mutex::<FakeLog>(log_err);
assert!(end_err.root_errno == libc::ENOENT && end_err.code == FAKE_CLOSE_CODE && !end_err.abandoned);
assert_eq!(seen_err.frames, 0);
// Existing root + `r` rescan from inside a subdir: both scans finish before `tui_pump`
// starts. Consuming the rescan's `ScanDone` resets `cur_dir` back to `ROOT_ID` and paints
// `/a_sub` instead of staying stuck inside `a_sub` or looping `ScanDone`.
let sub: Str = join_host_path(&root, "a_sub");
match rt::sys::fs::make_dir_all(&sub) { Ok(v) => v, Err(e) => break 'defer_43 Err(e.into()) };
match write_n(&join_host_path(&sub, "inside.bin"), 1024) { Ok(v) => v, Err(e) => break 'defer_43 Err(e.into()) };
let log_ok = fake_log();
let mut st_ok: BrowserState = tui_state();
let keys: Vec<FakeKey> = vec![FakeKey { after: Str::lit("/a_sub"), delay_ns: 0, bytes: Str::lit("\r") }, FakeKey { after: Str::lit("inside.bin"), delay_ns: 0, bytes: Str::lit("r") }, FakeKey { after: Str::new(), delay_ns: 0, bytes: Str::lit("q") }];
let end_ok: TuiEnd = run_fake_session::<NoOpenHook>(&root, 1, now_ns(), keys, "", &log_ok, &mut st_ok, &NoOpenHook {  });
let seen_ok: FakeLog = read_log(&log_ok);
rt::Shared::release_mutex::<FakeLog>(log_ok);
assert!(end_ok.code == FAKE_CLOSE_CODE && !end_ok.abandoned && end_ok.root_errno == 0);
assert!(end_ok.tree.file_count == 1 && seen_ok.frames == 3);
assert!(st_ok.cur_dir == ROOT_ID);
assert!(matches!(rows_find(&seen_ok.rows, "/a_sub"), Some(_)) && matches!(rows_find(&seen_ok.rows, "inside.bin"), None));
assert!(matches!(rows_find(&seen_ok.rows, "● scanning"), None));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_43__
}
});
}

/// Blocks a background scan's root open until the port has observed `ConfirmDelete` on screen.
#[derive(Debug)]
pub(crate) struct RescanGateHook {
pub(crate) gate: std::sync::Arc<FinishGate>,
}

impl OpenHook for RescanGateHook {
fn before_open(&self, path: &[u8]) {
let _ = path;
rt::sync::with(&self.gate, |g: &FinishGate| {
let _ = g.go.wait_timeout(5_000_000_000);
});
}
}

/// Recorded observations across an `r` -> `d` (while scanning) -> `ScanDone` -> `y` -> `q` run.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RescanModalLog {
pub(crate) saw_confirm_scanning: bool,
pub(crate) saw_confirm_after_swap: bool,
pub(crate) sent_y: bool,
}

/// Deterministic `TuiPort` that triggers a rescan, opens `ConfirmDelete` while the scan is gated,
/// releases the scan once the confirmation frame paints, and sends `y` after the tree swaps.
#[derive(Debug)]
pub(crate) struct RescanModalPort {
pub(crate) stage: u8,
pub(crate) saw_confirm: bool,
pub(crate) abort_ns: u64,
pub(crate) gate: std::sync::Arc<FinishGate>,
pub(crate) log: std::sync::Arc<rt::sync::Mutex<RescanModalLog>>,
}

pub(crate) fn rescan_modal_close(p: RescanModalPort) -> i32 {
let RescanModalPort { gate, log, .. } = p;
rt::sync::with(&gate, |g: &FinishGate| g.go.notify_all());
release_finish_gate(gate);
rt::Shared::release_mutex::<RescanModalLog>(log);
FAKE_CLOSE_CODE
}

pub(crate) fn read_rescan_modal_log(log: &std::sync::Arc<rt::sync::Mutex<RescanModalLog>>) -> RescanModalLog {
(|l: &mut RescanModalLog| RescanModalLog { saw_confirm_scanning: l.saw_confirm_scanning, saw_confirm_after_swap: l.saw_confirm_after_swap, sent_y: l.sent_y })(&mut *log.lock())
}

impl TuiPort for RescanModalPort {
fn port_live(&self) -> bool {
let _ = self;
true
}
fn port_size(&self) -> (u64, u64) {
let _ = self;
(80, 24)
}
fn port_read(&mut self, deadline: u64, dest: &mut [u8]) -> i64 {
if self.stage == 0 {
self.stage = 1;
dest[0] = b'r';
return 1;
}
if self.stage == 1 {
self.stage = 2;
dest[0] = b'd';
return 1;
}
if self.stage == 2 {
if !self.saw_confirm {
return -1;
}
self.stage = 3;
rt::sync::with(&self.gate, |g: &FinishGate| g.go.notify_all());
return 0;
}
if self.stage == 3 {
if deadline != 0 {
if now_ns() >= self.abort_ns {
return -1;
}
return 0;
}
self.stage = 4;
(|l: &mut RescanModalLog| -> ()  {
l.sent_y = true;
})(&mut *self.log.lock());
dest[0] = b'y';
return 1;
}
if self.stage == 4 {
self.stage = 5;
dest[0] = b'q';
return 1;
}
-1
}
fn port_write(&mut self, frame: &[u8]) -> bool {
let _ = self;
!frame.is_empty()
}
fn port_frame(&mut self, g: &heme_terminal::Grid, now_ns: u64) {
let _ = now_ns;
let rows: Vec<Str> = grid_rows(g);
let has_confirm: bool = matches!(rows_find(&rows, "Confirm Delete"), Some(_)) || matches!(rows_find(&rows, "Delete '"), Some(_));
let has_scanning: bool = matches!(rows_find(&rows, "● scanning"), Some(_));
if self.stage == 2 && has_confirm && has_scanning {
self.saw_confirm = true;
(|l: &mut RescanModalLog| -> ()  {
l.saw_confirm_scanning = true;
})(&mut *self.log.lock());
}
if self.stage >= 3 && !has_scanning && has_confirm {
(|l: &mut RescanModalLog| -> ()  {
l.saw_confirm_after_swap = true;
})(&mut *self.log.lock());
}
}
fn port_close(self) -> i32 {
rescan_modal_close(self)
}
fn port_abandon(self) -> i32 {
rescan_modal_close(self)
}
}

pub(crate) fn run_scripted_scan(root: &str, keys: Vec<Str>, st: &mut BrowserState, log: &std::sync::Arc<rt::sync::Mutex<PumpLog>>) -> TuiEnd {
let mut rb: Bytes = Bytes::with_capacity(root.len());
rt::push_bytes(&mut rb, root.as_bytes());
let mut opts: ScanOpts = ScanOpts::default();
opts.threads = 1;
let port: SessionPort<ScriptedScanPort> = mk_scripted_port(keys, 99, None, log);
run_tui_with::<ScriptedScanPort, NoOpenHook>(port, st, Tree::new(root, root, 0, 0, 0, 0), root, &rb, "/", &opts, true, &NoOpenHook {  })
}

#[test]
fn run_tui_with_clears_confirmdelete_on_tree_swap_and_preserves_help_and_filter_modals() {
rt::testing::check(|| {
{
let _layer_48 = rt::tasks::deterministic();
let _layer_49 = rt::sys::SystemEnv::provide();
let _layer_50 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("tui-modal-swap")?;
let end_47__ = 'defer_47: {
let victim_path: Str = join_host_path(&root, "victim.bin");
match write_n(&victim_path, 64) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let (mut old_tree, mut old_sc) = scan_at(&root, ScanOpts::default());
old_sc.scan_all(&mut old_tree);
let old_id: NodeId = match find_child(&old_tree, ROOT_ID, "victim.bin") {
Some(id) => id,
None => ROOT_ID,
};
assert!(old_id != ROOT_ID);
// Replace `victim.bin` with `keep.bin` so the scanned tree reuses `old_id`.
match rt::os::remove_all(&victim_path) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let keep_path: Str = join_host_path(&root, "keep.bin");
match write_n(&keep_path, 128) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
// 1. Stale `ConfirmDelete` targeting `old_id` is cleared on swap, so `y` does not delete `keep.bin`.
let mut st1: BrowserState = BrowserState::new(BrowserOpts { apparent: false, si: false, read_only: false, imported: false });
st1.modal = Modal::ConfirmDelete(old_id);
let log1 = pump_log();
let end1: TuiEnd = run_scripted_scan(&root, vec![Str::lit("y"), Str::lit("q")], &mut st1, &log1);
let seen1: PumpLog = read_pump_log(&log1);
rt::Shared::release_mutex::<PumpLog>(log1);
assert!(end1.code == FAKE_CLOSE_CODE && !end1.abandoned && end1.root_errno == 0);
assert!(seen1.reads == 2 && matches!(st1.modal, Modal::None));
assert!(find_child(&end1.tree, ROOT_ID, "keep.bin") == Some(old_id));
assert!(!end1.tree.is_deleted(old_id) && path_exists(&keep_path));
// 2. Non-NodeId modals (`Help`, `Filter`) stay open across the tree swap so typing does not leak into commands.
let mut st_help: BrowserState = BrowserState::new(BrowserOpts { apparent: false, si: false, read_only: false, imported: false });
st_help.modal = Modal::Help;
let log_h = pump_log();
let end_h: TuiEnd = run_scripted_scan(&root, Vec::new(), &mut st_help, &log_h);
rt::Shared::release_mutex::<PumpLog>(log_h);
assert!(end_h.code == FAKE_CLOSE_CODE && matches!(st_help.modal, Modal::Help));
let mut st_flt: BrowserState = BrowserState::new(BrowserOpts { apparent: false, si: false, read_only: false, imported: false });
st_flt.modal = Modal::Filter;
let log_f = pump_log();
let end_f: TuiEnd = run_scripted_scan(&root, vec![Str::lit("d"), Str::lit("y")], &mut st_flt, &log_f);
rt::Shared::release_mutex::<PumpLog>(log_f);
assert!(end_f.code == FAKE_CLOSE_CODE && matches!(st_flt.modal, Modal::Filter) && st_flt.filter == "dy" && path_exists(&keep_path));
// 3. Shrunk tree (only ROOT_ID): stale `ConfirmDelete { target: old_id }` must not index out of bounds on paint.
match rt::os::remove_all(&keep_path) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut st_empty: BrowserState = BrowserState::new(BrowserOpts { apparent: false, si: false, read_only: false, imported: false });
st_empty.modal = Modal::ConfirmDelete(old_id);
let log_e = pump_log();
let end_e: TuiEnd = run_scripted_scan(&root, vec![Str::lit("y"), Str::lit("q")], &mut st_empty, &log_e);
rt::Shared::release_mutex::<PumpLog>(log_e);
assert!(end_e.code == FAKE_CLOSE_CODE && !end_e.abandoned && end_e.root_errno == 0);
assert!(end_e.tree.file_count == 0 && matches!(st_empty.modal, Modal::None));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_47__
}
});
}

#[test]
fn run_tui_with_clears_confirmdelete_opened_during_r_rescan_before_y_hits_reused_nodeid() {
rt::testing::check(|| {
{
let _layer_52 = rt::sys::SystemEnv::provide();
let _layer_53 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("tui-rescan-modal")?;
let end_51__ = 'defer_51: {
let victim_path: Str = join_host_path(&root, "victim.bin");
match write_n(&victim_path, 64) { Ok(v) => v, Err(e) => break 'defer_51 Err(e.into()) };
let (mut old_tree, mut old_sc) = scan_at(&root, ScanOpts::default());
old_sc.scan_all(&mut old_tree);
let old_id: NodeId = match find_child(&old_tree, ROOT_ID, "victim.bin") {
Some(id) => id,
None => ROOT_ID,
};
assert!(old_id != ROOT_ID);
match rt::os::remove_all(&victim_path) { Ok(v) => v, Err(e) => break 'defer_51 Err(e.into()) };
let keep_path: Str = join_host_path(&root, "keep.bin");
match write_n(&keep_path, 128) { Ok(v) => v, Err(e) => break 'defer_51 Err(e.into()) };
let gate: std::sync::Arc<FinishGate> = rt::Shared::new::<FinishGate>(FinishGate { go: rt::WaitFlag::new(), done: rt::WaitFlag::new() });
let log = std::sync::Arc::new(rt::sync::Mutex::new(RescanModalLog { saw_confirm_scanning: false, saw_confirm_after_swap: false, sent_y: false }));
let port = RescanModalPort { stage: 0, saw_confirm: false, abort_ns: now_ns() + 5_000_000_000, gate: std::sync::Arc::clone(&gate), log: std::sync::Arc::clone(&log) };
let hook = RescanGateHook { gate };
let mut st: BrowserState = BrowserState::new(BrowserOpts { apparent: false, si: false, read_only: false, imported: false });
let mut rb: Bytes = Bytes::with_capacity(root.len());
rt::push_bytes(&mut rb, root.as_bytes());
let mut opts: ScanOpts = ScanOpts::default();
opts.threads = 1;
let end: TuiEnd = run_tui_with::<RescanModalPort, RescanGateHook>(SessionPort::Pure(port), &mut st, old_tree, &root, &rb, "/", &opts, false, &hook);
let RescanGateHook { gate: hgate } = hook;
release_finish_gate(hgate);
let seen: RescanModalLog = read_rescan_modal_log(&log);
rt::Shared::release_mutex::<RescanModalLog>(log);
assert!(end.code == FAKE_CLOSE_CODE && !end.abandoned && end.root_errno == 0);
assert!(seen.saw_confirm_scanning && !seen.saw_confirm_after_swap && seen.sent_y);
assert!(matches!(st.modal, Modal::None));
assert!(find_child(&end.tree, ROOT_ID, "keep.bin") == Some(old_id));
assert!(!end.tree.is_deleted(old_id) && path_exists(&keep_path));
Ok(())
};
let _ = rt::os::remove_all(&root);
end_51__
}
});
}
