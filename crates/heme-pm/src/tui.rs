//! `apps/bpm/tui.blood`.
use crate::*;

/// What is open over the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modal {
None,
/// Typing a filter: keys edit `ViewOpts.filter`.
Filter,
/// Choosing a signal for `pid`, which started at `start` when the picker opened; `choice`
/// indexes `procs.SIGNALS`. A pid whose start differs is another process.
Signal { pid: u32, start: StartTime, choice: u64 },
}
rt::shown_piece!(Modal);
impl std::fmt::Display for Modal {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Modal::None => f.write_str("Modal.None"),
Modal::Filter => f.write_str("Modal.Filter"),
Modal::Signal { pid: v0, start: v1, choice: v2 } => write!(f, "Modal.Signal {{ pid: {}, start: {}, choice: {} }}", v0, v1, v2),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
Info,
Error,
}
rt::shown_piece!(Tone);
impl std::fmt::Display for Tone {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Tone::Info => f.write_str("Tone.Info"),
Tone::Error => f.write_str("Tone.Error"),
}
}
}

/// Whether the detail pane is open under the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
List,
Detail,
}
rt::shown_piece!(Pane);
impl std::fmt::Display for Pane {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Pane::List => f.write_str("Pane.List"),
Pane::Detail => f.write_str("Pane.Detail"),
}
}
}

/// Rows the detail section takes, its rule included, and the least height that still shows it.
pub const DETAIL_ROWS: u64 = 9;

pub(crate) const DETAIL_MIN_HEIGHT: u64 = 20;

/// The first list row: only the column names sit above it.
pub const LIST_TOP: u64 = 1;

pub(crate) const MIN_COLS: u64 = 40;

pub(crate) const MIN_ROWS: u64 = 8;

pub(crate) const SIGNAL_NAME_CAP: u64 = 20;

pub(crate) const SIGNAL_NAME_MIN_WITH_ALL: u64 = 4;

pub(crate) const SIGNAL_NAME_MIN_WITH_POS: u64 = 8;

pub(crate) const SIGNAL_CONFIRM_HINT: &str = "y/n";

/// What a key asks the loop to do beyond repainting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
Stay,
Quit,
Send { pid: u32, start: StartTime, sig: Signal },
}
rt::shown_piece!(Act);
impl std::fmt::Display for Act {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Act::Stay => f.write_str("Act.Stay"),
Act::Quit => f.write_str("Act.Quit"),
Act::Send { pid: v0, start: v1, sig: v2 } => write!(f, "Act.Send {{ pid: {}, start: {}, sig: {} }}", v0, v1, v2),
}
}
}

#[derive(Debug)]
pub struct Ui {
pub view: ViewOpts,
pub rows: Vec<Row>,
pub kernel_count: u64,
pub pid_index: Map<u32, u64>,
pub lines: Vec<Line>,
pub totals: Totals,
pub load: Option<(u64, u64, u64)>,
pub cursor: u64,
pub scroll: u64,
/// The process the user moved to: the cursor follows it across refreshes and re-sorts.
/// `None` until a key moves the cursor (and again after Home): the cursor stays on top.
pub sel: Option<u32>,
pub modal: Modal,
pub status: Option<(Str, Tone)>,
pub width: u64,
pub height: u64,
pub pane: Pane,
/// The detail last fetched, and for which pid; the loop fills it.
pub detail: Option<(u32, Detail)>,
pub pal: Palette,
/// This user's home directory, shown as `~` in commands.
pub home: Str,
}

impl Ui {
/// Whether the detail pane is open and the window is tall enough to show it.
pub fn detail_shown(&self) -> bool {
matches!(self.pane, Pane::Detail) && self.height >= DETAIL_MIN_HEIGHT
}
}

impl Ui {
/// The pid the detail pane wants and does not have yet.
pub fn detail_wanted(&self) -> Option<u32> {
if !self.detail_shown() {
return None;
}
let Some(pid) = self.cursor_pid() else {
return None;
};
match &self.detail {
Some(d) => {
let (have, _) = d;
if *have == pid {
None
} else {
Some(pid)
}
},
None => Some(pid),
}
}
}

impl Ui {
/// The rows of the list area: the screen minus the header block, the footer and any detail.
pub fn page(&self) -> u64 {
let used: u64 = LIST_TOP + 1 + (if self.detail_shown() {
DETAIL_ROWS
} else {
0
});
if self.height > used {
self.height - used
} else {
1
}
}
}

pub(crate) fn ui_follow(u: &mut Ui) {
let page: u64 = u.page();
if u.cursor < u.scroll {
u.scroll = u.cursor;
}
if u.cursor >= u.scroll + page {
u.scroll = u.cursor + 1 - page;
}
let n: u64 = u.lines.len() as u64;
if n <= page {
u.scroll = 0;
} else if u.scroll > n - page {
u.scroll = n - page;
}
}

impl Ui {
/// The pid under the cursor.
pub fn cursor_pid(&self) -> Option<u32> {
if self.cursor < self.lines.len() as u64 {
Some(self.rows[self.lines[self.cursor as usize].row as usize].pid)
} else {
None
}
}
}

/// Moves the cursor to line `k` and pins the process there.
pub(crate) fn ui_pin(u: &mut Ui, k: u64) {
u.cursor = k;
u.sel = u.cursor_pid();
ui_follow(u);
}

impl Ui {
/// Re-runs `arrange` and puts the cursor back on the selected pid, or as near its old place
/// as the list now allows.
pub fn rearrange(&mut self) {
self.lines = arrange(&self.rows, &self.view);
let n: u64 = self.lines.len() as u64;
let found: Option<u64> = match self.sel {
Some(pid) => 'find_1: { for k in 0..n {
if self.rows[self.lines[k as usize].row as usize].pid == pid {
break 'find_1 Some(k);
}
}
None
 },
None => None,
};
self.cursor = match found {
Some(k) => k,
None => if matches!(self.sel, None) || n == 0 {
0
} else if self.cursor >= n {
n - 1
} else {
self.cursor
},
};
// A pinned process that left the list hands the pin to whatever now sits under the cursor.
if matches!(self.sel, Some(_)) && matches!(found, None) {
self.sel = self.cursor_pid();
}
ui_follow(self);
}
}

impl Ui {
/// Takes a fresh set of rows.
pub fn set_rows(&mut self, rows: Vec<Row>, totals: Totals, load: Option<(u64, u64, u64)>) {
self.rows = rows;
self.kernel_count = count_kernel(&self.rows);
self.pid_index.clear();
for i in 0..self.rows.len() as u64 {
let pid: u32 = self.rows[i as usize].pid;
if matches!(self.pid_index.get_view(&pid), None) {
self.pid_index.insert(pid, i);
}
}
self.totals = totals;
self.load = load;
self.rearrange();
}
}

impl Ui {
pub fn resize(&mut self, cols: u64, rows: u64) {
self.width = cols;
self.height = rows;
ui_follow(self);
}
}

pub(crate) fn ui_move(u: &mut Ui, delta: i64) {
let n: u64 = u.lines.len() as u64;
if n == 0 {
return;
}
let at: i64 = u.cursor as i64 + delta;
ui_pin(u, if at < 0 {
0
} else if at as u64 >= n {
n - 1
} else {
at as u64
});
}

pub(crate) fn ui_say(u: &mut Ui, text: Str, tone: Tone) {
u.status = Some((text, tone));
}

pub(crate) fn key_of(ev: heme_terminal::Event) -> Option<(u32, u8)> {
match ev {
heme_terminal::Event::Key { code, mods, kind, .. } => if kind == heme_terminal::KEY_RELEASE {
None
} else {
Some((code, mods))
},
_ => None,
}
}

impl Ui {
/// One event's effect on the view. Keys: arrows, `j`/`k`, PgUp/PgDn, Home/End (`g`/`G`) and
/// the wheel move; `s` cycles the sort and `r` reverses it; `t` toggles the tree and `K` the
/// kernel threads; `/` types a filter (Enter keeps it, Esc clears it); Enter opens the detail;
/// `x`, Delete or F9 opens the signal picker; `q`, Esc or Ctrl-C quits.
pub fn on_event(&mut self, ev: heme_terminal::Event) -> Act {
if let heme_terminal::Event::Mouse { kind, row, button, .. } = ev {
if kind == heme_terminal::MOUSE_SCROLL_UP {
ui_move(self, -3);
} else if kind == heme_terminal::MOUSE_SCROLL_DOWN {
ui_move(self, 3);
} else if kind == heme_terminal::MOUSE_PRESS && button == 0 && matches!(self.modal, Modal::None) && row as u64 >= LIST_TOP {
let k: u64 = self.scroll + row as u64 - LIST_TOP;
if k < self.lines.len() as u64 && (row as u64) < LIST_TOP + self.page() {
ui_pin(self, k);
}
}
return Act::Stay;
}
// The terminal said what it draws on: keep the colours legible on a light background.
if let heme_terminal::Event::Background { light, .. } = ev {
if !self.pal.mono {
self.pal = if light {
palette_light()
} else {
palette_dark()
};
}
return Act::Stay;
}
let Some(key) = key_of(ev) else {
return Act::Stay;
};
let (code, mods) = key;
if (mods & heme_terminal::MOD_CTRL) != 0 && (code == b'c' as u32 || code == 3) {
return Act::Quit;
}
if (mods & (heme_tui::KEY_MOD_MASK & !heme_terminal::MOD_SHIFT)) != 0 {
return Act::Stay;
}
match self.modal {
Modal::Filter => {
filter_key(self, code);
Act::Stay
},
Modal::Signal { pid, start, choice } => signal_key(self, code, pid, start, choice),
Modal::None => list_key(self, code),
}
}
}

pub(crate) fn filter_key(u: &mut Ui, code: u32) {
if code == heme_terminal::KEY_ESCAPE {
u.view.filter = Str::new();
u.modal = Modal::None;
} else if code == heme_terminal::KEY_ENTER {
u.modal = Modal::None;
} else if code == heme_terminal::KEY_BACKSPACE {
let f: Str = u.view.filter.clone();
let cut: u64 = {
let mut i: u64 = f.len() as u64;
loop {
if i == 0 {
break 0;
}
if rt::text::is_char_boundary(&f, i - 1) {
break i - 1;
}
{
i = i - 1;
continue;
};
}
};
u.view.filter = Str::from(&f[..cut as usize]);
} else if code >= 0x20 && code != 0x7F && code < 0x110000 && (code < 0xD800 || code > 0xDFFF) && (code < 0xE000 || code > 0xF8FF) && !is_hazard(code) {
let mut f: Str = u.view.filter.clone();
rt::text::push_char(&mut f, rt::text::Char(code));
u.view.filter = f;
}
u.rearrange();
}

pub(crate) fn signal_key(u: &mut Ui, code: u32, pid: u32, start: StartTime, choice: u64) -> Act {
let n: u64 = SIGNALS.len() as u64;
if code == heme_terminal::KEY_ESCAPE || code == b'q' as u32 || code == b'n' as u32 {
u.modal = Modal::None;
return Act::Stay;
}
if code == heme_terminal::KEY_LEFT || code == heme_terminal::KEY_UP || code == b'h' as u32 || code == b'k' as u32 {
u.modal = Modal::Signal { pid, start, choice: (choice + n - 1) % n };
return Act::Stay;
}
if code == heme_terminal::KEY_RIGHT || code == heme_terminal::KEY_DOWN || code == b'l' as u32 || code == b'j' as u32 || code == heme_terminal::KEY_TAB {
u.modal = Modal::Signal { pid, start, choice: (choice + 1) % n };
return Act::Stay;
}
if code >= b'1' as u32 && code < b'1' as u32 + n as u32 {
u.modal = Modal::Signal { pid, start, choice: (code - b'1' as u32) as u64 };
return Act::Stay;
}
if code == heme_terminal::KEY_ENTER || code == b'y' as u32 {
u.modal = Modal::None;
let sig: Signal = SIGNALS[choice as usize];
if !signal_visible(u.width, u.height, pid, sig) {
ui_say(u, Str::from(TOO_SMALL), Tone::Error);
return Act::Stay;
}
// The pid alone is not the process: one that exited, or whose number now names a newer
// process, is never signalled.
let same: bool = match row_of_pid(u, pid) {
Some(i) => u.rows[i as usize].start() == start,
None => false,
};
if !same {
ui_say(u, Str::from(NOTHING_SENT), Tone::Error);
return Act::Stay;
}
return Act::Send { pid, start, sig };
}
Act::Stay
}

pub(crate) fn list_key(u: &mut Ui, code: u32) -> Act {
let page: i64 = u.page() as i64;
if code == b'q' as u32 {
return Act::Quit;
}
if code == heme_terminal::KEY_ESCAPE {
if !u.view.filter.is_empty() {
u.view.filter = Str::new();
u.rearrange();
return Act::Stay;
}
if matches!(u.status, Some(_)) {
u.status = None;
return Act::Stay;
}
return Act::Quit;
}
u.status = None;
if code == heme_terminal::KEY_UP || code == b'k' as u32 {
ui_move(u, -1);
} else if code == heme_terminal::KEY_DOWN || code == b'j' as u32 {
ui_move(u, 1);
} else if code == heme_terminal::KEY_PAGE_UP {
ui_move(u, -page);
} else if code == heme_terminal::KEY_PAGE_DOWN || code == b' ' as u32 {
ui_move(u, page);
} else if code == heme_terminal::KEY_HOME || code == b'g' as u32 {
u.cursor = 0;
u.sel = None;
ui_follow(u);
} else if code == heme_terminal::KEY_END || code == b'G' as u32 {
{ let delta = u.lines.len() as u64 as i64; ui_move(u, delta) };
} else if code == b's' as u32 {
u.view.sort = u.view.sort.next();
u.view.reverse = false;
u.rearrange();
} else if code == b'r' as u32 {
u.view.reverse = !u.view.reverse;
u.rearrange();
} else if code == b't' as u32 {
u.view.layout = if matches!(u.view.layout, Layout::Flat) {
Layout::Tree
} else {
Layout::Flat
};
u.rearrange();
} else if code == b'K' as u32 {
u.view.kernel = if matches!(u.view.kernel, KernelView::Hide) {
KernelView::Show
} else {
KernelView::Hide
};
u.rearrange();
} else if code == b'/' as u32 || code == b'f' as u32 {
u.modal = Modal::Filter;
} else if code == heme_terminal::KEY_ENTER || code == b'd' as u32 {
u.pane = if matches!(u.pane, Pane::List) {
Pane::Detail
} else {
Pane::List
};
{ let k = u.cursor; ui_pin(u, k) };
} else if code == b'x' as u32 || code == heme_terminal::KEY_DELETE || code == heme_terminal::KEY_F1 + 8 {
// Pin the target first: a refresh that re-sorts must not slide another process under it.
{ let k = u.cursor; ui_pin(u, k) };
match u.cursor_pid() {
Some(pid) => match row_of_pid(u, pid) {
Some(i) => { u.modal = Modal::Signal { pid, start: u.rows[i as usize].start(), choice: 0 }; },
None => {},
},
None => {},
}
}
Act::Stay
}

/// The row the signal picker names, by pid.
pub(crate) fn row_of_pid(u: &Ui, pid: u32) -> Option<u64> {
if u.pid_index.len() == 0 && !u.rows.is_empty() {
return 'find_5: { for i in 0..u.rows.len() as u64 {
if u.rows[i as usize].pid == pid {
break 'find_5 Some(i);
}
}
None
 };
}
u.pid_index.get_cloned(&pid)
}

/// What the footer says when the picker's target is no longer the process it opened on.
pub const NOTHING_SENT: &str = "process exited, nothing sent";

/// What the footer says when the window cannot display the chosen signal and target PID.
pub const TOO_SMALL: &str = "window too small, nothing sent";

/// Sends `sig` to `pid` only if it still started at `start`, read fresh from the kernel, and
/// answers what the footer says.
pub fn send_checked(pid: u32, start: StartTime, sig: Signal, name: &str) -> (Str, Tone) {
if procs::start_time(pid) != Some(start) {
return (Str::from(NOTHING_SENT), Tone::Error);
}
let err: Option<i32> = match 'try_7: {
match procs::signal(pid, sig) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Errno { code }) => Some(code), };
send_report(pid, name, sig, err)
}

/// What the footer says after a signal: what was sent to whom, or why the kernel refused.
pub fn send_report(pid: u32, name: &str, sig: Signal, err: Option<i32>) -> (Str, Tone) {
match err {
None => (rt::text(&[&"sent ", &sig.name(), &" to ", &pid, &" ", &visible(name)]), Tone::Info),
Some(code) => {
let why_own__;
let why: &str = if code == libc::EPERM {
"not permitted"
} else if code == libc::ESRCH {
"no such process"
} else if code == libc::ENOTSUP || code == libc::ENOSYS {
"not supported"
} else {
why_own__ = rt::text(&[&"errno ", &code]);
&*why_own__
};
(rt::text(&[&sig.name(), &" ", &pid, &": ", &why, &" (", &rt::Errno::name(Errno { code }), &")"]), Tone::Error)
},
}
}

// ── painting ────────────────────────────────────────────────────────────────────────────────
/// The few colours the view uses. `mono` (`NO_COLOR`) paints the terminal's own colours and
/// says everything with bold, dim and reverse instead.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
pub strong: heme_terminal::Color,
pub text: heme_terminal::Color,
pub muted: heme_terminal::Color,
pub faint: heme_terminal::Color,
pub accent: heme_terminal::Color,
pub sel: heme_terminal::Color,
pub good: u32,
pub warm: u32,
pub hot: u32,
pub mono: bool,
}

/// On a dark background: `apps/bdu`'s greys, blue and heat colours.
pub fn palette_dark() -> Palette {
Palette { strong: heme_terminal::hex_color(0xF3F4F6), text: heme_terminal::hex_color(0xD1D5DB), muted: heme_terminal::hex_color(0x9CA3AF), faint: heme_terminal::hex_color(0x6B7280), accent: heme_terminal::hex_color(0x60A5FA), sel: heme_terminal::hex_color(0x1F2937), good: 0x34D399, warm: 0xFBBF24, hot: 0xF87171, mono: false }
}

/// On a light background: the same roles, darker inks.
pub fn palette_light() -> Palette {
Palette { strong: heme_terminal::hex_color(0x111827), text: heme_terminal::hex_color(0x1F2937), muted: heme_terminal::hex_color(0x4B5563), faint: heme_terminal::hex_color(0x9CA3AF), accent: heme_terminal::hex_color(0x2563EB), sel: heme_terminal::hex_color(0xE5E7EB), good: 0x059669, warm: 0xB45309, hot: 0xDC2626, mono: false }
}

/// `NO_COLOR`: the terminal's own colours.
pub fn palette_mono() -> Palette {
Palette { strong: heme_terminal::Color::Default, text: heme_terminal::Color::Default, muted: heme_terminal::Color::Default, faint: heme_terminal::Color::Default, accent: heme_terminal::Color::Default, sel: heme_terminal::Color::Default, good: 0, warm: 0, hot: 0, mono: true }
}

pub(crate) fn mix(a: u32, b: u32, t: u64) -> u32 {
let mut out: u32 = 0;
for k in 0..3u64 {
let shift: u32 = (k * 8) as u32;
let x: u64 = ((a >> shift) & 0xFF) as u64;
let y: u64 = ((b >> shift) & 0xFF) as u64;
let v: u64 = (x * (1000 - t) + y * t) / 1000;
out = out | ((v as u32) << shift);
}
out
}

/// The heat colour for `t` (0..=1000): calm, then warm, then hot.
pub fn heat(p: Palette, t: u64) -> heme_terminal::Color {
if p.mono {
return heme_terminal::Color::Default;
}
let c: u64 = if t > 1000 {
1000
} else {
t
};
heme_terminal::hex_color(if c <= 500 {
mix(p.good, p.warm, c * 2)
} else {
mix(p.warm, p.hot, (c - 500) * 2)
})
}

/// What one row is painted on: the selection tint or the terminal's own ground.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ground {
pub(crate) bg: heme_terminal::Color,
pub(crate) attr: heme_terminal::Attr,
}

pub(crate) fn ground_of(p: Palette, selected: bool) -> Ground {
if !selected {
return Ground { bg: heme_terminal::Color::Default, attr: heme_terminal::ATTR_NONE };
}
if p.mono {
Ground { bg: heme_terminal::Color::Default, attr: heme_terminal::ATTR_REVERSE }
} else {
Ground { bg: p.sel, attr: heme_terminal::ATTR_NONE }
}
}

pub(crate) fn ink(c: heme_terminal::Color, gr: Ground) -> heme_terminal::Style {
heme_terminal::Style { fg: c, bg: gr.bg, attr: gr.attr }
}

pub(crate) fn ink_bold(c: heme_terminal::Color, gr: Ground) -> heme_terminal::Style {
heme_terminal::Style { fg: c, bg: gr.bg, attr: heme_terminal::attr_with(gr.attr, heme_terminal::ATTR_BOLD) }
}

pub(crate) fn ink_dim(p: Palette, c: heme_terminal::Color, gr: Ground) -> heme_terminal::Style {
heme_terminal::Style { fg: c, bg: gr.bg, attr: if p.mono {
heme_terminal::attr_with(gr.attr, heme_terminal::ATTR_DIM)
} else {
gr.attr
} }
}

pub(crate) fn plain() -> Ground {
Ground { bg: heme_terminal::Color::Default, attr: heme_terminal::ATTR_NONE }
}

/// Which optional columns fit `w` cells: threads, age and the user column's width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cols {
pub threads: bool,
pub elapsed: bool,
pub user_w: u64,
}
rt::shown_piece!(Cols);
impl std::fmt::Display for Cols {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Cols {{ threads: {}, elapsed: {}, user_w: {} }}", self.threads, self.elapsed, self.user_w)
}
}

pub(crate) const W_MARK: u64 = 1;

pub(crate) const W_PID: u64 = 7;

pub(crate) const W_PCT: u64 = 5;

pub(crate) const W_RSS: u64 = 5;

pub(crate) const W_THR: u64 = 4;

pub(crate) const W_ELAPSED: u64 = 6;

pub(crate) const GAP: u64 = 2;

pub(crate) const STANDARD_COLS: u64 = 74;

pub(crate) const NS_PER_MS: u64 = 1_000_000;

/// Horizontal span of one table column; `w == 0` omits the column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Col {
pub(crate) x: u64,
pub(crate) w: u64,
}
rt::shown_piece!(Col);
impl std::fmt::Display for Col {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Col {{ x: {}, w: {} }}", self.x, self.w)
}
}

/// Shared column positions and widths for both the header and every process row.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ColumnLayout {
pub(crate) pid: Col,
pub(crate) user: Col,
pub(crate) cpu: Col,
pub(crate) mem: Col,
pub(crate) rss: Col,
pub(crate) thr: Col,
pub(crate) state: Col,
pub(crate) elapsed: Col,
pub(crate) cmd: Col,
}
rt::shown_piece!(ColumnLayout);
impl std::fmt::Display for ColumnLayout {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ColumnLayout {{ pid: {}, user: {}, cpu: {}, mem: {}, rss: {}, thr: {}, state: {}, elapsed: {}, cmd: {} }}", self.pid, self.user, self.cpu, self.mem, self.rss, self.thr, self.state, self.elapsed, self.cmd)
}
}

pub(crate) fn place_col(x: &mut u64, w: u64) -> Col {
let at: u64 = *x;
if w > 0 {
*x = (*x).saturating_add(w + GAP);
}
Col { x: at, w }
}

pub fn cols_for(w: u64) -> Cols {
Cols { threads: w >= 100, elapsed: w >= 90, user_w: if w >= 100 {
10
} else if w >= 54 {
8
} else {
0
} }
}

/// Computes the table layout for `w` cells, keeping `w >= 74` identical to the standard table and
/// dropping lower-priority columns below `74` so the command column stays visible down to 40 cols.
pub(crate) fn column_layout(w: u64) -> ColumnLayout {
let c: Cols = cols_for(w);
let mut x: u64 = W_MARK;
let pid: Col = place_col(&mut x, W_PID.min(w.saturating_sub(W_MARK)));
let user: Col = place_col(&mut x, c.user_w);
let cpu: Col = place_col(&mut x, if w >= 20 {
W_PCT
} else {
0
});
let mem: Col = place_col(&mut x, if w >= 65 {
W_PCT
} else {
0
});
let rss: Col = place_col(&mut x, if w >= 30 {
W_RSS
} else {
0
});
let thr: Col = place_col(&mut x, if c.threads {
W_THR
} else {
0
});
let state: Col = place_col(&mut x, if w >= STANDARD_COLS {
1
} else {
0
});
let elapsed: Col = place_col(&mut x, if c.elapsed {
W_ELAPSED
} else {
0
});
let cmd: Col = Col { x, w: w.saturating_sub(x) };
ColumnLayout { pid, user, cpu, mem, rss, thr, state, elapsed, cmd }
}

/// `s` in at most `w` cells, cut on the right with `…` when it does not fit.
pub fn fit(s: &str, w: u64) -> Str {
heme_ui_tokens::fit(s, w, heme_ui_tokens::Cut::Right)
}

/// The program (unescaped, so callers pass it to `split_program` or `visible` once without
/// double-escaping backslashes) and the rest of the command line, escaped. A process that rewrote
/// its title as one word with spaces (`chrome --type=renderer ...`) splits at its first ` -`.
pub fn program_and_args(args: &Vec<Str>) -> (Str, Str) {
if args.is_empty() {
return (Str::new(), Str::new());
}
if args.len() == 1 {
let a = &args[0];
let b = a.as_bytes();
// Split at the first " -" only: a macOS bundle path keeps its spaces (`/Applications/Activity
// Monitor.app/...`) and a title with no flags (`sshd: alice [priv]`) stays whole.
let sp: u64 = 'find_9: { for i in 0..b.len() as u64 {
if b[i as usize] == b' ' && i + 1 < b.len() as u64 && b[(i + 1) as usize] == b'-' {
break 'find_9 i;
}
}
b.len() as u64
 };
if sp > 0 && sp < b.len() as u64 {
return (Str::from(&a[..sp as usize]), visible(&Str::from(&a[(sp + 1) as usize..b.len()])));
}
return (rt::owned(&a), Str::new());
}
let mut rest: Vec<Str> = Vec::new();
for i in 1..args.len() as u64 {
rest.push(visible(&args[i as usize]));
}
(args[0].clone(), rt::text::join(&rest, " "))
}

/// A program path as (directory, name): `/usr/bin/` and `nvim`, or `C:\\Windows\\` and
/// `explorer.exe`. Only a path (starting `/`, `.` or `~`, or a fully qualified Windows path)
/// splits, so a title like `sshd: alice [priv]` is all name. Both are escaped once.
pub fn split_program(argv0: &str) -> (Str, Str) {
if !argv0.is_empty() && argv0.as_bytes()[0] != b'/' && rt::path::is_fully_qualified_win(argv0) {
let raw = argv0.as_bytes();
let cut: u64 = {
let mut i: u64 = raw.len() as u64;
loop {
if i == 0 {
break 0;
}
if raw[(i - 1) as usize] == b'\\' || raw[(i - 1) as usize] == b'/' {
break i;
}
{
i = i - 1;
continue;
};
}
};
if cut == 0 || cut == raw.len() as u64 {
return (Str::new(), visible(argv0));
}
return (visible(&argv0[..cut as usize]), visible(&argv0[cut as usize..raw.len()]));
}
let v: Str = visible(argv0);
let b = v.as_bytes();
if b.is_empty() || !(b[0] == b'/' || b[0] == b'.' || b[0] == b'~') {
return (Str::new(), v);
}
let cut: u64 = {
let mut i: u64 = b.len() as u64;
loop {
if i == 0 {
break 0;
}
if b[(i - 1) as usize] == b'/' {
break i;
}
{
i = i - 1;
continue;
};
}
};
if cut == 0 || cut == b.len() as u64 {
return (Str::new(), v);
}
(Str::from(&v[..cut as usize]), Str::from(&v[cut as usize..b.len()]))
}

/// `dir` with a home directory written as `~`: `home` (this user's) becomes `~/`, and another
/// user's `/home/<name>/` or `/Users/<name>/` becomes `~<name>/`, so a cut never lands inside a
/// user name.
pub fn tilde_dir(dir: &str, home: &str) -> Str {
if home.len() > 1 && dir.starts_with(home) && dir.len() > home.len() && dir.as_bytes()[home.len()] == b'/' {
return rt::text(&[&"~", &&dir[home.len()..dir.len()]]);
}
for &root in ["/home/", "/Users/"].iter() {
if dir.starts_with(root) && dir.len() > root.len() {
return rt::text(&[&"~", &&dir[root.len()..dir.len()]]);
}
}
rt::owned(&dir)
}

/// A directory in at most `w` cells, its middle elided (`/home/…/bin/`): both ends say most.
pub fn short_dir(dir: &str, w: u64) -> Str {
if rt::text::str_width(dir) <= w {
return rt::owned(&dir);
}
let b = dir.as_bytes();
let first: u64 = 'find_15: { for i in 1..b.len() as u64 {
if b[i as usize] == b'/' {
break 'find_15 i + 1;
}
}
b.len() as u64
 };
let last: u64 = {
let mut i: u64 = if b.len() > 1 {
b.len() as u64 - 1
} else {
0
};
loop {
if i == 0 {
break 0;
}
if b[(i - 1) as usize] == b'/' {
break i;
}
{
i = i - 1;
continue;
};
}
};
if first < last && first + (b.len() as u64 - last) + 2 <= w {
return rt::text(&[&&dir[..first as usize], &"…/", &&dir[last as usize..b.len()]]);
}
heme_ui_tokens::fit(dir, w, heme_ui_tokens::Cut::Middle)
}

pub(crate) fn hundredths_str(v: u64) -> Str {
let mut b: Bytes = Bytes::with_capacity(8);
rt::bytes::bytes_::push_u64(&mut b, v / 100);
rt::push_byte(&mut b, b'.');
if v % 100 < 10 {
rt::push_byte(&mut b, b'0');
}
rt::bytes::bytes_::push_u64(&mut b, v % 100);
rt::text::from_utf8_lossy(&b)
}

/// `s` right-aligned in a `w`-cell column at `x`; answers the column after it.
pub(crate) fn right(g: &mut heme_terminal::Grid, x: u64, y: u64, w: u64, s: &str, style: heme_terminal::Style) -> u64 {
let sw: u64 = rt::text::str_width(s);
let _ = heme_terminal::put_str_clipped(g, if sw < w {
x + w - sw
} else {
x
}, y, w, s, style);
x + w
}

pub(crate) fn left(g: &mut heme_terminal::Grid, x: u64, y: u64, w: u64, s: &str, style: heme_terminal::Style) -> u64 {
let _ = heme_terminal::put_str_clipped(g, x, y, w, s, style);
x + w
}

/// Paints the whole screen for `u` into `g`.
pub fn paint(g: &mut heme_terminal::Grid, u: &Ui) {
let w: u64 = g.cols;
let h: u64 = g.rows;
let p: Palette = u.pal;
if w < MIN_COLS || h < MIN_ROWS {
if w > 1 && h > 0 {
let _ = heme_terminal::put_str_clipped(g, 1, 0, w - 1, "hpm needs a bigger window", ink(p.muted, plain()));
}
return;
}
paint_rows(g, u);
if u.detail_shown() && h >= DETAIL_MIN_HEIGHT {
paint_detail(g, u);
}
paint_footer(g, u);
}

pub(crate) fn count_kernel(rows: &[Row]) -> u64 {
let mut n: u64 = 0;
for r in rows.iter() {
if matches!(r.kind, Kind::Kernel) {
n += 1;
}
}
n
}

pub(crate) fn paint_rows(g: &mut heme_terminal::Grid, u: &Ui) {
let w: u64 = g.cols;
let p: Palette = u.pal;
let lay: ColumnLayout = column_layout(w);
let pl: Ground = plain();
let arrow: &str = if u.view.sort.descending() != u.view.reverse {
"↓"
} else {
"↑"
};
let y: u64 = LIST_TOP - 1;
let lit: heme_terminal::Style = ink_bold(p.accent, pl);
let dim: heme_terminal::Style = ink_dim(p, p.faint, pl);
if lay.pid.w > 0 {
let _ = right(g, lay.pid.x, y, lay.pid.w, &(if matches!(u.view.sort, SortKey::Pid) {
rt::text(&[&"pid ", &arrow])
} else {
Str::lit("pid")
}), if matches!(u.view.sort, SortKey::Pid) {
lit
} else {
dim
});
}
if lay.user.w > 0 {
let _ = left(g, lay.user.x, y, lay.user.w, "user", dim);
}
if lay.cpu.w > 0 {
let borrow: u64 = lay.cpu.x.min(GAP);
let _ = right(g, lay.cpu.x - borrow, y, lay.cpu.w + borrow, &(if matches!(u.view.sort, SortKey::Cpu) {
rt::text(&[&"cpu ", &arrow])
} else {
Str::lit("cpu%")
}), if matches!(u.view.sort, SortKey::Cpu) {
lit
} else {
dim
});
}
if lay.mem.w > 0 {
let borrow: u64 = lay.mem.x.min(GAP);
let _ = right(g, lay.mem.x - borrow, y, lay.mem.w + borrow, &(if matches!(u.view.sort, SortKey::Mem) {
rt::text(&[&"mem ", &arrow])
} else {
Str::lit("mem%")
}), if matches!(u.view.sort, SortKey::Mem) {
lit
} else {
dim
});
}
if lay.rss.w > 0 {
let rss_sorted: bool = matches!(u.view.sort, SortKey::Mem) && lay.mem.w == 0;
let _ = right(g, lay.rss.x, y, lay.rss.w, &(if rss_sorted {
rt::text(&[&"rss ", &arrow])
} else {
Str::lit("rss")
}), if rss_sorted {
lit
} else {
dim
});
}
if lay.thr.w > 0 {
let _ = right(g, lay.thr.x, y, lay.thr.w, "thr", dim);
}
if lay.state.w > 0 {
let _ = left(g, lay.state.x, y, lay.state.w, "s", dim);
}
if lay.elapsed.w > 0 {
let _ = right(g, lay.elapsed.x, y, lay.elapsed.w, &(if matches!(u.view.sort, SortKey::Start) {
rt::text(&[&"age ", &arrow])
} else {
Str::lit("age")
}), if matches!(u.view.sort, SortKey::Start) {
lit
} else {
dim
});
}
if lay.cmd.w > 0 {
let _ = left(g, lay.cmd.x, y, lay.cmd.w, &(if matches!(u.view.sort, SortKey::Name) {
rt::text(&[&"command ", &arrow])
} else {
Str::lit("command")
}), if matches!(u.view.sort, SortKey::Name) {
lit
} else {
dim
});
}
let page: u64 = u.page();
for vr in 0..page {
let k: u64 = u.scroll + vr;
if k >= u.lines.len() as u64 {
break;
}
paint_row(g, u, &lay, k, LIST_TOP + vr);
}
if u.lines.is_empty() {
let msg_own__;
let msg: &str = if !u.view.filter.is_empty() {
msg_own__ = rt::text(&[&"nothing matches \"", &fit(&visible(&u.view.filter), 40), &"\""]);
&*msg_own__
} else {
"no processes"
};
if w > W_MARK {
let _ = heme_terminal::put_str_clipped(g, W_MARK, LIST_TOP + 1, w - W_MARK, msg, ink(p.muted, pl));
}
}
}

pub(crate) fn paint_row(g: &mut heme_terminal::Grid, u: &Ui, lay: &ColumnLayout, k: u64, y: u64) {
let w: u64 = g.cols;
let p: Palette = u.pal;
let line = &u.lines[k as usize];
let r = &u.rows[line.row as usize];
let selected: bool = k == u.cursor;
let gr: Ground = ground_of(p, selected);
if selected {
heme_terminal::clear_rect(g, heme_terminal::rect(0, y, w, 1), ink(p.text, gr));
if !p.mono {
heme_terminal::put_char(g, 0, y, rt::text::Char(0x258D), ink_bold(p.accent, gr));
}
}
let kernel: bool = matches!(r.kind, Kind::Kernel);
let text: heme_terminal::Style = if selected {
ink(p.strong, gr)
} else {
ink(p.text, gr)
};
let muted: heme_terminal::Style = ink(p.muted, gr);
let faint: heme_terminal::Style = ink_dim(p, p.faint, gr);
if lay.pid.w > 0 {
let _ = right(g, lay.pid.x, y, lay.pid.w, &rt::text(&[&r.pid]), muted);
}
if lay.user.w > 0 {
let _ = left(g, lay.user.x, y, lay.user.w, &fit(&visible(&r.user), lay.user.w), if r.uid == 0 {
faint
} else {
muted
});
}
if lay.cpu.w > 0 {
let cpu_txt: Str = if r.cpu_tenths >= 10000 {
rt::text(&[&(r.cpu_tenths / 10)])
} else {
tenths_str(r.cpu_tenths)
};
let cpu_style: heme_terminal::Style = if r.cpu_tenths == 0 {
faint
} else {
ink(heat(p, r.cpu_tenths), gr)
};
let _ = right(g, lay.cpu.x, y, lay.cpu.w, &cpu_txt, cpu_style);
}
if lay.mem.w > 0 {
let mem_style: heme_terminal::Style = if r.mem_tenths == 0 {
faint
} else {
ink(heat(p, r.mem_tenths * 4), gr)
};
let _ = right(g, lay.mem.x, y, lay.mem.w, &tenths_str(r.mem_tenths), mem_style);
}
if lay.rss.w > 0 {
let _ = right(g, lay.rss.x, y, lay.rss.w, &(if r.rss_bytes == 0 {
Str::lit("-")
} else {
bytes_str(r.rss_bytes)
}), if r.rss_bytes == 0 {
faint
} else {
text
});
}
if lay.thr.w > 0 {
let _ = right(g, lay.thr.x, y, lay.thr.w, &rt::text(&[&r.threads]), faint);
}
if lay.state.w > 0 {
let st_style: heme_terminal::Style = match r.state {
State::Running => ink_bold(heat(p, 0), gr),
State::DiskSleep => ink(heat(p, 500), gr),
State::Zombie | State::Dead => ink(heat(p, 1000), gr),
State::Stopped | State::Traced => ink(p.accent, gr),
_ => faint,
};
let _ = left(g, lay.state.x, y, lay.state.w, &rt::text::from_utf8_lossy(&[r.state.letter()]), st_style);
}
if lay.elapsed.w > 0 {
let _ = right(g, lay.elapsed.x, y, lay.elapsed.w, &age_str(r.elapsed_secs), faint);
}
if lay.cmd.w == 0 {
return;
}
let cmd_end: u64 = lay.cmd.x + lay.cmd.w;
let mut cx: u64 = heme_terminal::put_str_clipped(g, lay.cmd.x, y, lay.cmd.w, &line.guide, ink_dim(p, p.faint, gr));
if r.args.is_empty() || kernel {
if cx < cmd_end {
let _ = heme_terminal::put_str_clipped(g, cx, y, cmd_end - cx, &visible(&command_of(r)), faint);
}
return;
}
let (prog, rest) = program_and_args(&r.args);
let (dir, base) = split_program(&prog);
if !dir.is_empty() && cx < cmd_end {
let rem: u64 = cmd_end - cx;
let dir_cap: u64 = if w >= STANDARD_COLS {
24
} else {
rem.saturating_sub(rt::text::str_width(&base)).min(24)
};
if dir_cap >= 4 {
cx = heme_terminal::put_str_clipped(g, cx, y, rem, &short_dir(&tilde_dir(&dir, &u.home), dir_cap), faint);
}
}
if cx < cmd_end {
cx = heme_terminal::put_str_clipped(g, cx, y, cmd_end - cx, &base, if selected {
ink_bold(p.strong, gr)
} else {
ink(p.strong, gr)
});
}
if !rest.is_empty() && cx + 1 < cmd_end {
let _ = heme_terminal::put_str_clipped(g, cx + 1, y, cmd_end - cx - 1, &rest, muted);
}
}

/// The longest prefix of `s` from byte `at` that fits `w` cells, as the byte it ends at.
pub(crate) fn fit_end(s: &str, at: u64, w: u64) -> u64 {
let mut end: u64 = at;
let mut used: u64 = 0;
loop {
if end >= s.len() as u64 {
break end;
}
let next: u64 = {
let mut i: u64 = end + 1;
loop {
if i >= s.len() as u64 || rt::text::is_char_boundary(s, i) {
break i;
}
{
i = i + 1;
continue;
};
}
};
let cw: u64 = rt::text::str_width_range(s, end, next);
if used + cw > w {
break end;
}
used += cw;
end = next;
}
}

pub(crate) fn detail_line(g: &mut heme_terminal::Grid, y: u64, label: &str, text: &str, style: heme_terminal::Style, p: Palette) {
if g.cols <= W_MARK + 12 {
return;
}
let _ = heme_terminal::put_str(g, W_MARK, y, label, ink_dim(p, p.faint, plain()));
let _ = { let col = W_MARK + 11; let max_cols = g.cols - W_MARK - 12; heme_terminal::put_str_clipped(g, col, y, max_cols, text, style) };
}

pub(crate) fn paint_detail(g: &mut heme_terminal::Grid, u: &Ui) {
let w: u64 = g.cols;
if g.rows <= DETAIL_ROWS + 1 || w <= W_MARK + 12 {
return;
}
let p: Palette = u.pal;
let pl: Ground = plain();
let top: u64 = g.rows - 1 - DETAIL_ROWS;
let rule: heme_terminal::Style = ink_dim(p, p.faint, pl);
for x in W_MARK..w - 1 {
heme_terminal::put_char(g, x, top + 1, rt::text::Char(0x2500), rule);
}
let Some(pid) = u.cursor_pid() else {
return;
};
let Some(i) = row_of_pid(u, pid) else {
return;
};
let r = &u.rows[i as usize];
let title: Str = rt::text(&[&" ", &visible(&r.name), &" "]);
let tx: u64 = heme_terminal::put_str(g, W_MARK + 2, top + 1, &title, ink_bold(p.strong, pl));
let _ = heme_terminal::put_str(g, tx, top + 1, &rt::text(&[&pid, &" "]), ink(p.muted, pl));
let text: heme_terminal::Style = ink(p.text, pl);
let who: Str = if r.uid == r.ruid {
visible(&r.user)
} else {
rt::text(&[&visible(&r.user), &" (started by uid ", &r.ruid, &")"])
};
detail_line(g, top + 2, "process", &rt::text(&[&"parent ", &r.ppid, &"  ·  ", &who, &"  ·  ", &r.state.name(), &"  ·  ", &r.threads, &" threads  ·  up ", &elapsed_str(r.elapsed_secs)]), text, p);
let cmd: Str = visible(&command_of(r));
let room: u64 = w - W_MARK - 12;
let mut at: u64 = 0;
for k in 0..2u64 {
if at >= cmd.len() as u64 {
break;
}
let end: u64 = fit_end(&cmd, at, room);
if end == at {
break;
}
detail_line(g, top + 3 + k, if k == 0 {
"command"
} else {
""
}, &Str::from(&cmd[at as usize..end as usize]), ink(p.strong, pl), p);
at = end;
}
let Some(dp) = &u.detail else {
return;
};
let (for_pid, d) = dp;
if *for_pid != pid {
return;
}
detail_line(g, top + 5, "cwd", &visible(d.cwd.as_deref().unwrap_or("–")), text, p);
detail_line(g, top + 6, "exe", &visible(d.exe.as_deref().unwrap_or("–")), text, p);
let mut socks: Str = Str::new();
for k in 0..d.listening.len() as u64 {
if k > 0 {
socks.push_str("   ");
}
socks.push_str(&rt::text(&[&d.listening[k as usize].proto.name(), &" ", &d.listening[k as usize].addr]));
}
let listening: &str = match d.fds {
None => "not visible to this user",
Some(_) => if socks.is_empty() {
"nothing"
} else {
&socks
},
};
detail_line(g, top + 7, "listening", listening, if !d.listening.is_empty() {
ink(heat(p, 0), pl)
} else {
ink(p.muted, pl)
}, p);
let files_own__;
let files: &str = match d.fds {
None => "not visible to this user",
Some(n) => {
let mut f: Str = rt::text(&[&n, &" open"]);
for k in 0..d.files.len() as u64 {
f.push_str(if k == 0 {
"   "
} else {
"  "
});
f.push_str(&visible(&d.files[k as usize]));
}
files_own__ = f;
&*files_own__
},
};
detail_line(g, top + 8, "files", files, ink(p.muted, pl), p);
}

/// The machine's totals, dim, right-aligned before the position, only when they fit after the
/// hints that end at `from`.
pub(crate) fn paint_totals(g: &mut heme_terminal::Grid, u: &Ui, from: u64, limit: u64, y: u64) {
let p: Palette = u.pal;
let pl: Ground = plain();
let mut parts: Vec<(Str, Str)> = vec![(Str::lit("cpu"), rt::text(&[&tenths_str(u.totals.cpu_tenths), &"%"])), (Str::lit("mem"), rt::text(&[&bytes_str(u.totals.mem_used), &"/", &bytes_str(u.totals.mem_total)]))];
match u.load {
Some(l) => {
let (a, b, c) = l;
parts.push((Str::lit("load"), rt::text(&[&hundredths_str(a), &" ", &hundredths_str(b), &" ", &hundredths_str(c)])));
},
None => {},
}
let mut w: u64 = 0;
for kv in parts.iter() {
let (l, v) = kv;
w += rt::text::str_width(l) + 1 + rt::text::str_width(v) + 3;
}
if from + 2 + w > limit + 2 {
return;
}
let mut x: u64 = limit + 2 - w;
for kv in parts.iter() {
let (l, v) = kv;
x = heme_terminal::put_str(g, x, y, l, ink_dim(p, p.faint, pl)) + 1;
x = heme_terminal::put_str(g, x, y, v, ink(p.muted, pl)) + 3;
}
}

/// The key hints the footer shows, key then word, most needed first: a narrow window keeps the
/// front of the list.
pub(crate) const HINTS: [(&str, &str); 9] = [("↑↓", "move"), ("/", "filter"), ("s", "sort"), ("x", "signal"), ("↵", "detail"), ("t", "tree"), ("K", "kernel"), ("q", "quit"), ("r", "reverse")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SignalLayout {
pub(crate) all_chips: bool,
pub(crate) show_pos: bool,
pub(crate) name_cap: u64,
}

pub(crate) fn signal_chips_width() -> u64 {
let mut total: u64 = 0;
for i in 0..SIGNALS.len() as u64 {
if i > 0 {
total += 1;
}
total += rt::text::str_width(&SIGNALS[i as usize].name()) + 2;
}
total
}

/// Fits the signal confirmation footer into `w` columns (keeping `pos` when `limit` allows),
/// shrinking the process name before hiding the chosen signal or PID. Returns `None` when even
/// the chosen signal chip, PID and `y/n` hint do not fit.
pub(crate) fn signal_layout(w: u64, limit: u64, pid: u32, sig: Signal) -> Option<SignalLayout> {
let pid_w: u64 = rt::text::str_width(&rt::text(&[&pid]));
let full_fixed: u64 = 11 + pid_w + signal_chips_width();
if full_fixed + SIGNAL_NAME_MIN_WITH_ALL <= limit {
return Some(SignalLayout { all_chips: true, show_pos: true, name_cap: SIGNAL_NAME_CAP.min(limit - full_fixed) });
}
let chip_w: u64 = rt::text::str_width(&sig.name()) + 2;
let bare: u64 = chip_w + 1 + pid_w + 1 + rt::text::str_width(SIGNAL_CONFIRM_HINT);
let with_name: u64 = bare + 1;
if with_name + SIGNAL_NAME_MIN_WITH_POS <= limit {
return Some(SignalLayout { all_chips: false, show_pos: true, name_cap: SIGNAL_NAME_CAP.min(limit - with_name) });
}
if with_name + 1 <= w {
return Some(SignalLayout { all_chips: false, show_pos: false, name_cap: SIGNAL_NAME_CAP.min(w - with_name) });
}
if bare <= w {
return Some(SignalLayout { all_chips: false, show_pos: false, name_cap: 0 });
}
None
}

/// Whether `paint` draws the chosen signal chip, target PID and confirm hint at `(w, h)`.
pub(crate) fn signal_visible(w: u64, h: u64, pid: u32, sig: Signal) -> bool {
w >= MIN_COLS && h >= MIN_ROWS && matches!(signal_layout(w, 0, pid, sig), Some(_))
}

pub(crate) fn signal_chip_style(p: Palette, selected: bool) -> heme_terminal::Style {
if !selected {
return ink(p.muted, plain());
}
if p.mono {
heme_terminal::Style { fg: heme_terminal::Color::Default, bg: heme_terminal::Color::Default, attr: heme_terminal::attr_with(heme_terminal::ATTR_REVERSE, heme_terminal::ATTR_BOLD) }
} else {
heme_terminal::Style { fg: heme_terminal::hex_color(p.hot), bg: p.sel, attr: heme_terminal::ATTR_BOLD }
}
}

pub(crate) fn paint_footer(g: &mut heme_terminal::Grid, u: &Ui) {
let w: u64 = g.cols;
let y: u64 = g.rows - 1;
let p: Palette = u.pal;
let pl: Ground = plain();
let pos_own__;
let pos: &str = if u.lines.is_empty() {
"0"
} else {
pos_own__ = rt::text(&[&(u.cursor + 1), &"/", &(u.lines.len() as u64)]);
&*pos_own__
};
let pos_w: u64 = rt::text::str_width(pos);
let pos_x: u64 = if w > pos_w + 1 {
w - 1 - pos_w
} else {
0
};
let limit: u64 = if pos_x > 2 {
pos_x - 2
} else {
0
};
let sig_lay: Option<SignalLayout> = match u.modal {
Modal::Signal { pid, choice, .. } => signal_layout(w, limit, pid, SIGNALS[choice as usize]),
_ => None,
};
let show_pos: bool = match sig_lay {
Some(lay) => lay.show_pos,
None => !matches!(u.modal, Modal::Signal { .. }),
};
if show_pos && w > pos_x {
let _ = heme_terminal::put_str_clipped(g, pos_x, y, w - pos_x, pos, ink(p.muted, pl));
}
let key: heme_terminal::Style = ink_bold(p.text, pl);
let word: heme_terminal::Style = ink_dim(p, p.faint, pl);
match u.modal {
Modal::Filter => {
let mut x: u64 = heme_terminal::put_str(g, 0, y, "/", ink_bold(p.accent, pl)) + 1;
let f: Str = visible(&u.view.filter);
if x < limit {
x = heme_terminal::put_str_clipped(g, x, y, limit - x, &f, ink_bold(p.strong, pl));
}
if x < limit {
heme_terminal::put_char(g, x, y, rt::text::Char(0x258F), ink(p.accent, pl));
x += 3;
}
if x + 26 < limit {
x = heme_terminal::put_str(g, x, y, "↵", key) + 1;
x = heme_terminal::put_str(g, x, y, "keep", word) + 2;
x = heme_terminal::put_str(g, x, y, "esc", key) + 1;
let _ = heme_terminal::put_str(g, x, y, "clear", word);
}
},
Modal::Signal { pid, start, choice } => {
let Some(lay) = sig_lay else {
return;
};
let alive: bool = match row_of_pid(u, pid) {
Some(i) => u.rows[i as usize].start() == start,
None => false,
};
let raw_name_own__;
let raw_name: &str = match row_of_pid(u, pid) {
Some(i) => if alive {
raw_name_own__ = visible(&u.rows[i as usize].name);
&*raw_name_own__
} else {
"gone"
},
None => "gone",
};
if lay.all_chips {
let mut x: u64 = heme_terminal::put_str(g, 0, y, "signal", word) + 1;
x = heme_terminal::put_str_fit(g, x, y, lay.name_cap, raw_name, ink_bold(p.strong, pl), heme_ui_tokens::Cut::Right) + 1;
x = heme_terminal::put_str(g, x, y, &rt::text(&[&pid]), ink(p.muted, pl)) + 3;
for i in 0..SIGNALS.len() as u64 {
let lbl: Str = rt::text(&[&" ", &SIGNALS[i as usize].name(), &" "]);
x = heme_terminal::put_str(g, x, y, &lbl, signal_chip_style(p, i == choice)) + 1;
}
x += 2;
if x + 30 < limit {
x = heme_terminal::put_str(g, x, y, "←→", key) + 1;
x = heme_terminal::put_str(g, x, y, "pick", word) + 2;
x = heme_terminal::put_str(g, x, y, "↵", key) + 1;
x = heme_terminal::put_str(g, x, y, "send", word) + 2;
x = heme_terminal::put_str(g, x, y, "esc", key) + 1;
let _ = heme_terminal::put_str(g, x, y, "cancel", word);
}
} else {
let sig: Signal = SIGNALS[choice as usize];
let mut x: u64 = heme_terminal::put_str(g, 0, y, &rt::text(&[&" ", &sig.name(), &" "]), signal_chip_style(p, true)) + 1;
x = heme_terminal::put_str(g, x, y, &rt::text(&[&pid]), ink(p.muted, pl)) + 1;
if lay.name_cap > 0 {
let nx: u64 = heme_terminal::put_str_fit(g, x, y, lay.name_cap, raw_name, ink_bold(p.strong, pl), heme_ui_tokens::Cut::Right);
if nx > x {
x = nx + 1;
}
}
let _ = heme_terminal::put_str(g, x, y, SIGNAL_CONFIRM_HINT, key);
}
},
Modal::None => match &u.status {
Some(s) => {
let (text, tone) = s;
let (mark, colour) = if matches!(*tone, Tone::Error) {
(Str::lit("✗"), heat(p, 1000))
} else {
(Str::lit("✓"), heat(p, 0))
};
let x: u64 = heme_terminal::put_str(g, 0, y, &mark, ink_bold(colour, pl)) + 1;
if x < limit {
let _ = heme_terminal::put_str_clipped(g, x, y, limit - x, text, ink(p.text, pl));
}
},
None => {
let mut x: u64 = 0;
if !u.view.filter.is_empty() {
x = heme_terminal::put_str(g, x, y, "/", ink_bold(p.accent, pl)) + 1;
x = heme_terminal::put_str_clipped(g, x, y, 24, &fit(&visible(&u.view.filter), 24), ink_bold(heat(p, 600), pl)) + 3;
}
let hidden: u64 = if matches!(u.view.kernel, KernelView::Hide) {
u.kernel_count
} else {
0
};
for kv in HINTS.iter() {
let (k, wd0) = kv;
let wd_own__;
let wd: &str = if *k == "K" && hidden > 0 {
wd_own__ = rt::text(&[&"kernel (", &hidden, &" hidden)"]);
&*wd_own__
} else {
wd0
};
if x + rt::text::str_width(k) + 1 + rt::text::str_width(wd) > limit {
break;
}
x = heme_terminal::put_str(g, x, y, k, key) + 1;
x = heme_terminal::put_str(g, x, y, wd, word) + 2;
}
paint_totals(g, u, x, limit, y);
},
},
}
}

// ── the loop ────────────────────────────────────────────────────────────────────────────────
/// Refresh deadline `interval_ms` after `now_ns`, saturating at `std.u64.MAX`.
pub(crate) fn next_read_deadline(now_ns: u64, interval_ms: u64) -> u64 {
now_ns.saturating_add(interval_ms.saturating_mul(NS_PER_MS))
}

/// Rows and totals for `cur` measured against `prev`.
pub(crate) fn measure(prev: &Reading, cur: &Reading, users: &Map<u64, Str>) -> (Vec<Row>, Totals) {
let rows: Vec<Row> = rows_of(prev, cur, users);
let totals: Totals = totals_of(cur, &rows);
(rows, totals)
}

/// The interactive session. The first frame shows at once with no CPU figures; the first rates
/// follow `SAMPLE_GAP_NS` later, then every `interval_ms`. Quitting, Ctrl-C and a lost terminal
/// all leave through `Host.close`, which restores the terminal (the host's exit hook covers a
/// signal that ends the process).
/// Shared entry options passed to both `tui.open_host` and `tui.Runtime.new` so host probes,
/// mouse reporting, Kitty keyboard negotiation and runtime mode tracking stay aligned.
pub fn tui_config() -> heme_tui::RunConfig {
heme_tui::RunConfig { alt_screen: true, mouse: true, kitty: true, probes: true, inline_rows: 0, tick_ms: 0, title: Str::new(), init_cap: 256 }
}

/// Headless interactive session state driven by `run_tui` and unit tests without a TTY.
#[derive(Debug)]
pub struct TuiSession {
pub rt: heme_tui::Runtime<u8>,
pub u: Ui,
pub dirty: bool,
}

/// Initializes a `TuiSession` for `ws` (forwarding cell-pixel geometry into `Runtime`) using
/// `std.sys.Env` for colour depth (`NO_COLOR` selects monochrome) and `HOME`.
pub fn init_tui(p: &Plan, ws: heme_terminal::Winsize) -> TuiSession {
let cfg: heme_tui::RunConfig = tui_config();
let caps: heme_terminal::Caps = heme_terminal::caps_from_env();
let mut rt: heme_tui::Runtime<u8> = heme_tui::Runtime::<u8>::new(ws.ws_col, ws.ws_row, heme_ui_tokens::Theme::Dark, &caps, &cfg);
rt.note_host_size(ws);
let mono: bool = caps.color == ColorDepth::Mono;
let u: Ui = Ui { view: p.view.clone(), width: rt.cols as u64, height: rt.rows as u64, pal: if mono {
palette_mono()
} else {
palette_dark()
}, home: rt::sys::env::var("HOME").unwrap_or_default(), rows: Vec::new(), kernel_count: 0, pid_index: rt::Map::new(), lines: Vec::new(), totals: Totals { cpu_tenths: 0, mem_used: 0, mem_total: 0 }, load: None, cursor: 0, scroll: 0, sel: None, modal: Modal::None, status: None, pane: Pane::List, detail: None };
TuiSession { rt, u, dirty: true }
}

pub(crate) fn fill_tui_detail(u: &mut Ui) {
if let Some(pid) = u.detail_wanted() {
u.detail = Some((pid, procs::detail(pid)));
}
}

pub(crate) fn render_tui(rt: &mut heme_tui::Runtime<u8>, u: &Ui, now_ns: u64) -> u64 {
rt::sure(rt.render_with_canvas(now_ns, |v| v.col(heme_tui::Box::fill(), |v| v.canvas("hpm", heme_tui::CanvasOptions { background: heme_ui_tokens::PackedColor::default(), tag: 0, width: heme_tui::Sizing::Fill, height: heme_tui::Sizing::Fill, focusable: false })), |_d: &heme_tui::Decl, _l: &heme_tui::Laid, g: &mut heme_terminal::Grid| -> Result<_, std::convert::Infallible> {
heme_terminal::clear(g);
paint(g, u);
Ok(())
}))
}

pub(crate) fn refresh_tui(u: &mut Ui, prev: &mut Reading, users: &Map<u64, Str>) {
match procs::read() {
Ok(cur) => {
let (rs, ts) = measure(prev, &cur, users);
u.set_rows(rs, ts, cur.load);
*prev = cur;
// A refresh re-reads the open detail too: sockets come and go.
u.detail = None;
},
Err(e) => ui_say(u, rt::text(&[&"read failed: ", &visible(&e.path)]), Tone::Error),
}
}

/// Routes one decoded event through `s.rt.route_event` (so `Event.Mode` sync 2026, capabilities,
/// resize and mode requests stay current) and then into `s.u`. Returns `true` to quit.
pub fn step_tui_event(s: &mut TuiSession, ev: heme_terminal::Event, now_ns: u64, next_read: &mut u64) -> bool {
let _ = s.rt.route_event(ev);
if s.rt.is_dirty() {
s.dirty = true;
}
if matches!(ev, heme_terminal::Event::Resize { .. }) {
{ let cols = s.rt.cols as u64; let rows = s.rt.rows as u64; s.u.resize(cols, rows) };
s.dirty = true;
return false;
}
match s.u.on_event(ev) {
Act::Quit => true,
Act::Stay => {
match ev {
heme_terminal::Event::Key { .. } | heme_terminal::Event::Mouse { .. } | heme_terminal::Event::Background { .. } => {
s.dirty = true;
},
_ => {},
}
false
},
Act::Send { pid, start, sig } => {
let name_own__;
let name: &str = match row_of_pid(&s.u, pid) {
Some(i) => {
name_own__ = s.u.rows[i as usize].name.clone();
&*name_own__
},
None => "",
};
let (text, tone) = send_checked(pid, start, sig, name);
ui_say(&mut s.u, text, tone);
*next_read = now_ns.saturating_add(SAMPLE_GAP_NS);
s.dirty = true;
false
},
}
}

/// Decodes terminal `bytes` through `s.rt.step_host_bytes` (preserving host-synthesized report
/// provenance when `is_report` is true) and dispatches each event.
pub(crate) fn step_tui_host_bytes(s: &mut TuiSession, bytes: &[u8], is_report: bool, now_ns: u64, next_read: &mut u64, events: &mut Vec<heme_terminal::Event>) -> bool {
events.clear();
s.rt.step_host_bytes(bytes, is_report, now_ns, events);
for i in 0..events.len() as u64 {
if step_tui_event(s, events[i as usize], now_ns, next_read) {
return true;
}
}
false
}

/// Decodes raw terminal `bytes` through `s.rt.step_bytes` and dispatches each event.
pub(crate) fn step_tui_bytes(s: &mut TuiSession, bytes: &[u8], now_ns: u64, next_read: &mut u64, events: &mut Vec<heme_terminal::Event>) -> bool {
step_tui_host_bytes(s, bytes, false, now_ns, next_read, events)
}

pub fn run_tui(p: &Plan) -> u8 {
let users: Map<u64, Str> = procs::users();
let mut prev: Reading = match procs::read() { Ok(v) => v, Err(IoError { kind, path }) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hpm: ", &visible(&path), &": ", &kind]));
return 1;
}, };
let cfg: heme_tui::RunConfig = tui_config();
let mut host: heme_terminal::Host = heme_tui::open_host(&cfg);
if !host.is_tty() {
let _ = heme_terminal::Host::close(host);
rt::sys::stdio::eprintln("hpm: the interactive view needs a terminal; try --once or --json");
return 2;
}
let ws: heme_terminal::Winsize = host.size();
let mut s: TuiSession = init_tui(p, ws);
let (r0, t0) = measure(&prev, &prev, &users);
s.u.set_rows(r0, t0, prev.load);
let mut next_read: u64 = host.now().saturating_add(SAMPLE_GAP_NS);
let mut buf: [u8; 256] = [0u8; 256];
let mut events: Vec<heme_terminal::Event> = Vec::with_capacity(32);
loop {
if !host.is_tty() {
break;
}
fill_tui_detail(&mut s.u);
if s.rt.modes.want != 0 {
if !host.apply(&mut s.rt.modes) {
break;
}
}
if s.dirty {
let _ = render_tui(&mut s.rt, &s.u, host.now());
if !s.rt.flush(&mut host) {
break;
}
s.dirty = false;
}
let now: u64 = host.now();
if now >= next_read {
refresh_tui(&mut s.u, &mut prev, &users);
next_read = next_read_deadline(host.now(), p.interval_ms);
s.dirty = true;
continue;
}
let kd: u64 = s.rt.keys.deadline;
let wait: u64 = if kd != 0 && kd < next_read {
kd
} else {
next_read
};
host.sync_input_deadline(kd);
let got: i64 = host.read(wait, &mut buf);
if got < 0 {
break;
}
let is_report: bool = got > 0 && host.last_read_was_report();
let slice = if got > 0 {
&buf[..got as u64 as usize]
} else {
&[]
};
if step_tui_host_bytes(&mut s, slice, is_report, host.now(), &mut next_read, &mut events) {
break;
}
}
heme_terminal::Host::close(host) as u8
}
