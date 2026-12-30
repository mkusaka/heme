//! `apps/bdu/tui.blood`.
use crate::*;

pub(crate) fn mk_style(fg: heme_terminal::Color, bg: heme_terminal::Color, attr: heme_terminal::Attr) -> heme_terminal::Style {
heme_terminal::Style { fg, bg, attr }
}

pub(crate) fn fill_row(g: &mut heme_terminal::Grid, row: u64, style: heme_terminal::Style) {
if row < g.rows {
{ let r = heme_terminal::rect(0, row, g.cols, 1); heme_terminal::clear_rect(g, r, style) };
}
}

pub(crate) fn sort_tag(key: SortKey, order: SortOrder, apparent: bool) -> Str {
let k: &str = match key {
SortKey::Size => "size",
SortKey::Apparent => "apparent",
SortKey::Name => "name",
SortKey::Count => "count",
};
let arrow: &str = match order {
SortOrder::Desc => "↓",
SortOrder::Asc => "↑",
};
rt::text(&[&" ", &(if apparent {
"apparent"
} else {
"disk"
}), &" · ", &k, &arrow, &" "])
}

pub(crate) fn badge_for(n: Node) -> Str {
if n.flags.has(FLAG_READ_ERR) {
Str::lit("!")
} else if !matches!(n.flags.exclude(), ExcludeKind::None) {
Str::lit("e")
} else if n.flags.has(FLAG_HARDLINK) {
Str::lit("H")
} else if matches!(n.flags.kind(), EntryKind::Symlink) {
Str::lit("@")
} else if n.flags.has(FLAG_DATALESS) {
Str::lit("o")
} else if n.flags.has(FLAG_COMPRESSED) {
Str::lit("z")
} else {
Str::lit(" ")
}
}

pub(crate) fn heat_bar_color(milli: u64) -> heme_terminal::Color {
if milli >= 500 {
heme_terminal::hex_color(0xF87171)
} else if milli >= 200 {
heme_terminal::hex_color(0xFBBF24)
} else if milli >= 50 {
heme_terminal::hex_color(0x34D399)
} else {
heme_terminal::hex_color(0x60A5FA)
}
}

pub(crate) fn paint_heat_bar(g: &mut heme_terminal::Grid, col: u64, row: u64, milli: u64, width: u64, is_sel: bool) {
let clamped: u64 = if milli > 1000 {
1000
} else {
milli
};
let eighths: u64 = (clamped * width * 8 + 500) / 1000;
let full: u64 = eighths / 8;
let rem: u8 = (eighths % 8) as u8;
let sty: heme_terminal::Style = mk_style(heat_bar_color(clamped), heme_terminal::hex_color(if is_sel {
0x2A3648
} else {
0x1B202C
}), heme_terminal::ATTR_NONE);
for i in 0..width {
heme_terminal::put_eighth_h(g, col + i, row, if i < full {
8
} else if i == full {
rem
} else {
0
}, sty);
}
}

pub(crate) fn scratch_str(b: &Bytes) -> Str {
bytes_to_str_lossy(b, 0, b.len() as u64)
}

/// Appends an entry's name the way a terminal can show it: every control byte is an escape
/// (`\n`, `\r`, `\x1b`) and every byte that is not UTF-8 is U+FFFD, so `nl\nfake.txt` and
/// `nlfake.txt` can never paint the same row.
pub fn push_name_visible(tree: &Tree, id: NodeId, out: &mut Bytes) {
let mut raw: Bytes = Bytes::with_capacity(64);
tree.push_name_into(id, &mut raw);
push_human_sanitized(&raw, u64::MAX, out);
}

/// Paints the full Option A truecolor browser frame into `g` (pure over `Grid` — testable headless).
pub fn paint_browser(g: &mut heme_terminal::Grid, tree: &Tree, st: &BrowserState, stats: ScanStats, scratch: &mut Bytes) {
if g.rows < 4 || g.cols < 20 {
return;
}
let chrome_bg: heme_terminal::Color = heme_terminal::hex_color(0x161922);
let sel_bg: heme_terminal::Color = heme_terminal::hex_color(0x1F2937);
let fg_main: heme_terminal::Color = heme_terminal::hex_color(0xE5E7EB);
let fg_muted: heme_terminal::Color = heme_terminal::hex_color(0x9CA3AF);
let fg_blue: heme_terminal::Color = heme_terminal::hex_color(0x60A5FA);
let fg_pill: heme_terminal::Color = heme_terminal::hex_color(0x93C5FD);
let fg_teal: heme_terminal::Color = heme_terminal::hex_color(0x2DD4BF);
let fg_amber: heme_terminal::Color = heme_terminal::hex_color(0xFBBF24);
let fg_err: heme_terminal::Color = heme_terminal::hex_color(0xF87171);
let hdr_s: heme_terminal::Style = mk_style(fg_main, chrome_bg, heme_terminal::ATTR_BOLD);
let sub_s: heme_terminal::Style = mk_style(fg_muted, heme_terminal::Color::Default, heme_terminal::ATTR_NONE);
fill_row(g, 0, hdr_s);
// The mode badge is painted where it fits and the path is shortened around it, never the
// other way round: a long path must not hide that this browse is read-only or a snapshot.
let mut suffix_b: Bytes = Bytes::with_capacity(32);
if !stats.done {
rt::push_bytes(&mut suffix_b, "  ● scanning".as_bytes());
}
if st.imported {
rt::push_bytes(&mut suffix_b, "  [snapshot]".as_bytes());
} else if st.read_only {
rt::push_bytes(&mut suffix_b, "  [read-only]".as_bytes());
}
let suffix: Str = scratch_str(&suffix_b);
let sw: u64 = rt::text::str_width(&suffix);
// The sort pill owns the right edge; the mode badge sits just left of it and the path is
// shortened to whatever is left, so neither is ever painted over.
let tag: Str = sort_tag(st.sort_key, st.sort_order, st.apparent);
let tag_w: u64 = rt::text::str_width(&tag);
let tag_x: u64 = if g.cols > tag_w + 2 {
g.cols - tag_w - 1
} else {
g.cols
};
let badge_x: u64 = if sw > 0 && tag_x > sw + 2 {
tag_x - sw
} else {
g.cols
};
let path_w: u64 = if badge_x < g.cols {
badge_x
} else {
tag_x
};
scratch.clear();
rt::push_bytes(scratch, " hdu  ".as_bytes());
let mut pathbuf: Bytes = Bytes::with_capacity(128);
tree.push_path_into(st.cur_dir, &mut pathbuf);
push_human_sanitized(&pathbuf, u64::MAX, scratch);
let _ = heme_terminal::put_str_clipped(g, 0, 0, path_w, &scratch_str(scratch), hdr_s);
if sw > 0 && badge_x < g.cols {
let _ = heme_terminal::put_str_clipped(g, badge_x, 0, sw, &suffix, mk_style(fg_pill, chrome_bg, heme_terminal::ATTR_NONE));
}
if tag_x < g.cols {
let _ = heme_terminal::put_str_clipped(g, tag_x, 0, tag_w, &tag, mk_style(fg_pill, chrome_bg, heme_terminal::ATTR_NONE));
}
fill_row(g, 1, sub_s);
let cur_total: u64 = tree.bytes_of(st.cur_dir, st.apparent);
scratch.clear();
rt::push_bytes(scratch, " Total ".as_bytes());
push_bytes_human(scratch, cur_total, st.si);
rt::push_bytes(scratch, "  ·  Items ".as_bytes());
rt::bytes::bytes_::push_u64(scratch, tree.items_of(st.cur_dir));
rt::push_bytes(scratch, "  ·  Files ".as_bytes());
rt::bytes::bytes_::push_u64(scratch, stats.files);
if stats.symlinks > 0 {
rt::push_bytes(scratch, "  ·  Symlinks ".as_bytes());
rt::bytes::bytes_::push_u64(scratch, stats.symlinks);
}
rt::push_bytes(scratch, "  ·  Dirs ".as_bytes());
rt::bytes::bytes_::push_u64(scratch, stats.dirs);
if stats.errors > 0 {
rt::push_bytes(scratch, "  ·  Err ".as_bytes());
rt::bytes::bytes_::push_u64(scratch, stats.errors);
}
rt::push_bytes(scratch, "  (".as_bytes());
rt::bytes::bytes_::push_u64(scratch, stats.elapsed_ms);
rt::push_bytes(scratch, "ms)".as_bytes());
if !st.filter.is_empty() {
rt::push_bytes(scratch, "  ·  /".as_bytes());
rt::push_bytes(scratch, st.filter.as_bytes());
rt::push_byte(scratch, b'/');
}
let _ = { let max_cols = g.cols; heme_terminal::put_str_clipped(g, 0, 1, max_cols, &scratch_str(scratch), sub_s) };
let list_rows: u64 = g.rows - 3;
let total_r: u64 = st.total_rows();
for vr in 0..list_rows {
let row_idx: u64 = st.scroll + vr;
let gy: u64 = 2 + vr;
if row_idx >= total_r {
break;
}
let is_sel: bool = row_idx == st.cursor;
let row_bg: heme_terminal::Color = if is_sel {
sel_bg
} else {
heme_terminal::Color::Default
};
if is_sel {
fill_row(g, gy, mk_style(fg_main, sel_bg, heme_terminal::ATTR_NONE));
heme_terminal::put_char(g, 0, gy, rt::text::Char(0x258D), mk_style(fg_blue, sel_bg, heme_terminal::ATTR_BOLD));
}
if st.has_parent_row && row_idx == 0 {
let _ = { let max_cols = g.cols - 2; heme_terminal::put_str_clipped(g, 2, gy, max_cols, "           /..", mk_style(fg_blue, row_bg, heme_terminal::ATTR_BOLD)) };
continue;
}
let id: NodeId = st.rows[(if st.has_parent_row {
row_idx - 1
} else {
row_idx
}) as usize];
let node: Node = tree.nodes[id.raw as u64 as usize];
let kind: EntryKind = node.flags.kind();
let is_d: bool = matches!(kind, EntryKind::Dir);
let sz: u64 = if st.apparent {
node.asize
} else {
node.dsize
};
let name_fg: heme_terminal::Color = if node.flags.has(FLAG_READ_ERR) {
fg_err
} else if !matches!(node.flags.exclude(), ExcludeKind::None) {
fg_muted
} else if is_d {
fg_blue
} else if matches!(kind, EntryKind::Symlink) {
fg_teal
} else {
fg_main
};
let name_attr: heme_terminal::Attr = if is_d || node.flags.has(FLAG_READ_ERR) {
heme_terminal::ATTR_BOLD
} else {
heme_terminal::ATTR_NONE
};
let sz_sty: heme_terminal::Style = mk_style(if is_sel {
fg_main
} else {
fg_muted
}, row_bg, heme_terminal::ATTR_NONE);
let _ = heme_terminal::put_str_clipped(g, 1, gy, 1, &badge_for(node), mk_style(if node.flags.has(FLAG_READ_ERR) {
fg_err
} else {
fg_amber
}, row_bg, heme_terminal::ATTR_NONE));
scratch.clear();
push_pad_left(scratch, &format_bytes_str(sz, st.si), 10);
let mut x: u64 = heme_terminal::put_str_clipped(g, 2, gy, 10, &scratch_str(scratch), sz_sty) + 2;
let milli: u64 = scale_ratio(sz, cur_total, 1000, false);
match st.bar_mode {
BarMode::BarAndPct => if x + 19 < g.cols {
paint_heat_bar(g, x, gy, milli, 10, is_sel);
x += 11;
scratch.clear();
push_pct(scratch, sz, cur_total);
x = heme_terminal::put_str_clipped(g, x, gy, 6, &scratch_str(scratch), sz_sty) + 2;
},
BarMode::Bar => if x + 12 < g.cols {
paint_heat_bar(g, x, gy, milli, 10, is_sel);
x += 12;
},
BarMode::Pct => {
scratch.clear();
push_pct(scratch, sz, cur_total);
x = heme_terminal::put_str_clipped(g, x, gy, 6, &scratch_str(scratch), sz_sty) + 2;
},
BarMode::Off => {},
}
if x < g.cols {
scratch.clear();
if is_d {
rt::push_byte(scratch, b'/');
}
push_name_visible(tree, id, scratch);
let _ = { let max_cols = g.cols - x; heme_terminal::put_str_clipped(g, x, gy, max_cols, &scratch_str(scratch), mk_style(name_fg, row_bg, name_attr)) };
}
}
let fy: u64 = g.rows - 1;
let (footer, ftr_fg) = match st.modal {
Modal::Filter => (rt::text(&[&" /", &st.filter, &"▏  (Enter keep · Esc clear)"]), fg_main),
Modal::ConfirmDelete(target) => (rt::text(&[&" Delete '", &human_sanitize_str(&tree.name_of(target)), &"'?  [y] confirm  [n/Esc] cancel"]), fg_err),
Modal::Help => (Str::lit(" Help — press any key to close"), fg_pill),
Modal::None => if !st.status.is_empty() {
(rt::text(&[&" ", &st.status]), fg_amber)
} else {
(Str::lit(" j/k move · Enter open · h/Bksp up · s/n/C/a sort · g bar · / filter · d del · r rescan · ? help · q/Esc quit"), fg_muted)
},
};
fill_row(g, fy, mk_style(ftr_fg, chrome_bg, heme_terminal::ATTR_NONE));
let _ = { let max_cols = g.cols; heme_terminal::put_str_clipped(g, 0, fy, max_cols, &footer, mk_style(ftr_fg, chrome_bg, heme_terminal::ATTR_NONE)) };
match st.modal {
Modal::Help => if g.rows >= 14 && g.cols >= 50 {
paint_help_modal(g, chrome_bg, fg_main, fg_blue);
},
Modal::ConfirmDelete(target) => if st.can_confirm_delete() {
paint_confirm_modal(g, tree, st, target, chrome_bg, fg_main, fg_err);
},
Modal::None | Modal::Filter => {},
}
}

pub(crate) fn paint_help_modal(g: &mut heme_terminal::Grid, bg: heme_terminal::Color, fg: heme_terminal::Color, border_fg: heme_terminal::Color) {
let bw: u64 = 48;
let bh: u64 = 12;
let bx: u64 = (g.cols - bw) / 2;
let by: u64 = (g.rows - bh) / 2;
let area: heme_ui_tokens::Area = heme_terminal::rect(bx, by, bw, bh);
let body_s: heme_terminal::Style = mk_style(fg, bg, heme_terminal::ATTR_NONE);
let bdr_s: heme_terminal::Style = mk_style(border_fg, bg, heme_terminal::ATTR_BOLD);
heme_terminal::clear_rect(g, area, body_s);
heme_terminal::draw_box(g, area, heme_terminal::Border::Rounded, bdr_s);
let _ = heme_terminal::put_str_clipped(g, bx + 2, by, bw - 4, " hdu keys ", bdr_s);
let lines: [Str; 9] = [Str::lit("j/k, Up/Down    move selection"), Str::lit("Enter/l/Right   open directory"), Str::lit("h/Bksp/Left     parent dir (climbs to /)"), Str::lit("s / A / n / C   sort size/app/name/count"), Str::lit("a / t           toggle apparent / dirs-1st"), Str::lit("g               cycle heat bar / percent"), Str::lit("/               live substring filter"), Str::lit("d / r           delete (y/N) / rescan"), Str::lit("? / q           toggle help / quit")];
for i in 0..9u64 {
let _ = heme_terminal::put_str_clipped(g, bx + 2, by + 1 + i, bw - 4, &lines[i as usize], body_s);
}
}

pub(crate) fn paint_confirm_modal(g: &mut heme_terminal::Grid, tree: &Tree, st: &BrowserState, target: NodeId, bg: heme_terminal::Color, fg: heme_terminal::Color, border_fg: heme_terminal::Color) {
let bw: u64 = if g.cols > 58 {
54
} else {
g.cols - 4
};
let bh: u64 = 7;
let bx: u64 = (g.cols - bw) / 2;
let by: u64 = (g.rows - bh) / 2;
let area: heme_ui_tokens::Area = heme_terminal::rect(bx, by, bw, bh);
let body_s: heme_terminal::Style = mk_style(fg, bg, heme_terminal::ATTR_NONE);
let bdr_s: heme_terminal::Style = mk_style(border_fg, bg, heme_terminal::ATTR_BOLD);
heme_terminal::clear_rect(g, area, body_s);
heme_terminal::draw_box(g, area, heme_terminal::Border::Rounded, bdr_s);
let _ = heme_terminal::put_str_clipped(g, bx + 2, by, bw - 4, " Confirm Delete ", bdr_s);
let sz_txt: Str = format_bytes_str(tree.bytes_of(target, st.apparent), st.si);
let kind_lbl: &str = if tree.is_dir(target) {
"directory"
} else {
"entry"
};
let _ = heme_terminal::put_str_clipped(g, bx + 2, by + 2, bw - 4, &rt::text(&[&"Delete ", &kind_lbl, &" '", &human_sanitize_str(&tree.name_of(target)), &"' (", &sz_txt, &")?"]), body_s);
let _ = heme_terminal::put_str_clipped(g, bx + 2, by + 4, bw - 4, "[y] Permanently delete    [n / Esc] Cancel", bdr_s);
}

pub(crate) fn open_parent_dir_nofollow(tree: &Tree, target: NodeId) -> Result<DirFd, Errno> {
let mut segs: Vec<NodeId> = Vec::new();
let mut p: NodeId = tree.nodes[target.raw as u64 as usize].parent;
while p != ROOT_ID {
segs.push(p);
p = tree.nodes[p.raw as u64 as usize].parent;
}
let mut rbuf: Bytes = Bytes::with_capacity(tree.root_path.len());
tree.push_root_raw_into(&mut rbuf);
let root_fd: DirFd = if tree.follow_root {
rt::DirFd::open_dir_bytes(&rbuf)?
} else {
rt::DirFd::open_dir_nofollow_bytes(&rbuf)?
};
let mut seg_buf: Bytes = Bytes::with_capacity(64);
Ok({
let (mut cur, mut rem): (DirFd, u64) = (root_fd, segs.len() as u64);
loop {
if rem == 0 {
break cur;
}
seg_buf.clear();
tree.push_raw_leaf_into(segs[(rem - 1) as usize], &mut seg_buf);
let next: DirFd = match cur.open_dir_at_nofollow_bytes(&seg_buf) { Ok(v) => v, Err(Errno { code }) => {
rt::DirFd::close_quiet(cur);
return Err(Errno { code });
}, };
rt::DirFd::close_quiet(cur);
{
(cur, rem) = (next, rem - 1);
continue;
};
}
})
}

/// Deletes `target` relative to its `O_NOFOLLOW` parent `DirFd` via
/// `std.os.DirFd.remove_tree_at_bytes`. Answers the errno text that stopped it, so the status bar
/// can say why a delete failed instead of folding every refusal into one silent `false`.
pub fn delete_node_safe(tree: &Tree, target: NodeId) -> Result<(), Str> {
if target == ROOT_ID {
return Err(Str::lit("the root cannot be deleted"));
}
if tree.is_deleted(target) {
return Err(Str::lit("already deleted"));
}
let mut leaf_buf: Bytes = Bytes::with_capacity(64);
tree.push_raw_leaf_into(target, &mut leaf_buf);
let n: u64 = leaf_buf.len() as u64;
if n == 0 || (leaf_buf[0] == b'.' && (n == 1 || (n == 2 && leaf_buf[1] == b'.'))) {
return Err(Str::lit("refused a '.' or '..' entry"));
}
let refused: Option<Str> = match 'try_6: {
let parent: DirFd = match open_parent_dir_nofollow(tree, target) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
let mut parent_scope = Scoped::new(parent, rt::DirFd::close_quiet);
let parent = &mut *parent_scope;
Ok({
let leaf = &leaf_buf[..];
let kind: EntryKind = tree.kind_of(target);
if mode_to_kind(rt::sys::stat_mode(match parent.fstatat_bytes(leaf, STAT_FLAGS) { Ok(v) => v, Err(e) => break 'try_6 Err(e) })) != kind {
Some(Str::lit("the entry changed on disk"))
} else {
if matches!(kind, EntryKind::Dir) {
match parent.remove_tree_at_bytes(leaf) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
} else {
match parent.unlink_at_bytes(leaf, 0) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
}
None
}
})
} { Ok(v) => v, Err(Errno { code }) => Some(rt::text(&[&"errno ", &code, &" (", &rt::Errno::name(Errno { code }), &")"])), };
match refused {
Some(why) => Err(why),
None => Ok(()),
}
}

/// What stops the event loop: the scan it shows finishing (`ScanDone`, also "keep browsing"), a
/// quit, the terminal going away, or a new scan to start (`Rescan`, `ClimbParent`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiStop {
ScanDone,
Quit,
Closed,
Rescan,
ClimbParent,
}
rt::shown_piece!(UiStop);
impl std::fmt::Display for UiStop {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
UiStop::ScanDone => f.write_str("UiStop.ScanDone"),
UiStop::Quit => f.write_str("UiStop.Quit"),
UiStop::Closed => f.write_str("UiStop.Closed"),
UiStop::Rescan => f.write_str("UiStop.Rescan"),
UiStop::ClimbParent => f.write_str("UiStop.ClimbParent"),
}
}
}

/// How long a quit waits for cancelled workers before abandoning a wedged one, so `q` to exit
/// stays under 20 ms.
pub const QUIT_GRACE_NS: u64 = 12_000_000;

/// Repaint period while a scan runs: 125 Hz for its first 200 ms (a fast scan lands at once),
/// then 25 Hz.
pub const SCAN_PAINT_FAST_NS: u64 = 8_000_000;

pub const SCAN_PAINT_NS: u64 = 40_000_000;

pub const SCAN_FAST_WINDOW_NS: u64 = 200_000_000;

/// A worker held on one path at least this long is named in the status bar.
pub const SLOW_SHOW_NS: u64 = 2_000_000_000;

/// Pure terminal edge driven by `run_tui_with` (e.g. a scripted in-memory terminal in tests);
/// `run_tui` drives `terminal.Host` directly through `SessionPort.Host`.
pub trait TuiPort: Send + Sync {
fn port_live(&self) -> bool;
fn port_size(&self) -> (u64, u64);
fn port_read(&mut self, deadline: u64, dest: &mut [u8]) -> i64;
fn port_write(&mut self, frame: &[u8]) -> bool;
/// Sees each painted grid before it is encoded (a test's eyes; `terminal.Host` ignores it).
fn port_frame(&mut self, g: &heme_terminal::Grid, now_ns: u64);
fn port_close(self) -> i32;
/// Ends the port when a scan worker stays wedged in a kernel call past `QUIT_GRACE_NS`.
fn port_abandon(self) -> i32;
}

/// Closed pure port used as the type argument when `SessionPort` holds a live `terminal.Host`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NoPort {
}

impl TuiPort for NoPort {
fn port_live(&self) -> bool {
let _ = *self;
false
}
fn port_size(&self) -> (u64, u64) {
let _ = *self;
(0, 0)
}
fn port_read(&mut self, deadline: u64, dest: &mut [u8]) -> i64 {
let _ = *self;
let _ = deadline;
let _ = dest;
-1
}
fn port_write(&mut self, frame: &[u8]) -> bool {
let _ = *self;
let _ = frame;
false
}
fn port_frame(&mut self, g: &heme_terminal::Grid, now_ns: u64) {
let _ = *self;
let _ = g;
let _ = now_ns;
}
fn port_close(self) -> i32 {
let _ = self;
0
}
fn port_abandon(self) -> i32 {
let _ = self;
0
}
}

/// Closed dispatch between the live `terminal.Host` (with an optional pre-read byte from stdin EOF
/// probing) and any pure `TuiPort` implementation.
#[derive(Debug)]
pub enum SessionPort<P> {
Host { host: heme_terminal::Host, pre: Option<u8> },
Pure(P),
}

impl<P> SessionPort<P> {
pub(crate) fn live(self) -> (SessionPort<P>, bool)
where P: TuiPort {
match self {
SessionPort::Host { host, pre } => {
let ok: bool = host.is_tty();
(SessionPort::Host { host, pre }, ok)
},
SessionPort::Pure(port) => {
let ok: bool = port.port_live();
(SessionPort::Pure(port), ok)
},
}
}
}

impl<P> SessionPort<P> {
pub(crate) fn size(self) -> (SessionPort<P>, u64, u64)
where P: TuiPort {
match self {
SessionPort::Host { host, pre } => {
let ws: heme_terminal::Winsize = host.size();
(SessionPort::Host { host, pre }, ws.ws_col as u64, ws.ws_row as u64)
},
SessionPort::Pure(port) => {
let (cols, rows) = port.port_size();
(SessionPort::Pure(port), cols, rows)
},
}
}
}

impl<P> SessionPort<P> {
pub(crate) fn sync_input_deadline(self, due: u64) -> SessionPort<P>
where P: TuiPort {
match self {
SessionPort::Host { mut host, pre } => {
host.sync_input_deadline(due);
SessionPort::Host { host, pre }
},
SessionPort::Pure(port) => SessionPort::Pure(port),
}
}
}

impl<P> SessionPort<P> {
pub(crate) fn read(self, deadline: u64, dest: &mut [u8]) -> (SessionPort<P>, i64, bool)
where P: TuiPort {
match self {
SessionPort::Host { mut host, pre } => {
if !dest.is_empty() {
if let Some(b) = pre {
dest[0] = b;
return (SessionPort::Host { host, pre: None }, 1, false);
}
}
let n: i64 = host.read(deadline, dest);
let is_report: bool = n > 0 && host.last_read_was_report();
(SessionPort::Host { host, pre }, n, is_report)
},
SessionPort::Pure(mut port) => {
let n: i64 = port.port_read(deadline, dest);
(SessionPort::Pure(port), n, false)
},
}
}
}

impl<P> SessionPort<P> {
pub(crate) fn write(self, frame: &[u8]) -> (SessionPort<P>, bool)
where P: TuiPort {
match self {
SessionPort::Host { mut host, pre } => {
let ok: bool = host.write(frame);
(SessionPort::Host { host, pre }, ok)
},
SessionPort::Pure(mut port) => {
let ok: bool = port.port_write(frame);
(SessionPort::Pure(port), ok)
},
}
}
}

impl<P> SessionPort<P> {
pub(crate) fn frame(self, g: &heme_terminal::Grid, now_ns: u64) -> SessionPort<P>
where P: TuiPort {
match self {
SessionPort::Host { host, pre } => {
let _ = g;
let _ = now_ns;
SessionPort::Host { host, pre }
},
SessionPort::Pure(mut port) => {
port.port_frame(g, now_ns);
SessionPort::Pure(port)
},
}
}
}

impl<P> SessionPort<P> {
pub(crate) fn close(self) -> i32
where P: TuiPort {
match self {
SessionPort::Host { host, .. } => heme_terminal::Host::close(host),
SessionPort::Pure(port) => port.port_close(),
}
}
}

impl<P> SessionPort<P> {
pub(crate) fn abandon(self) -> i32
where P: TuiPort {
match self {
SessionPort::Host { host, .. } => {
let code: i32 = heme_terminal::Host::close(host);
rt::os::exit(code as u8);
code
},
SessionPort::Pure(port) => port.port_abandon(),
}
}
}

/// The grid, encoder and buffers the loop repaints into, kept across scans.
#[derive(Debug)]
pub struct TuiUi {
pub g: heme_terminal::Grid,
pub enc: heme_terminal::Encoder,
pub out: Bytes,
pub rx: Bytes,
pub scratch: Bytes,
pub keys: heme_terminal::InputStream,
}

impl TuiUi {
pub fn new(cols: u64, rows: u64) -> TuiUi {
TuiUi { g: heme_terminal::new_grid(cols, rows), enc: heme_terminal::new_encoder(true), out: Bytes::with_capacity(heme_terminal::frame_capacity(cols, rows) as usize), rx: Bytes::with_capacity(512), scratch: Bytes::with_capacity(512), keys: heme_terminal::input_stream() }
}
}

/// Paints the running scan over row 1 (root, live bytes, files, dirs, seconds) and, once a
/// worker has sat on one path for `SLOW_SHOW_NS`, that path in the status bar.
pub(crate) fn paint_scan_banner(g: &mut heme_terminal::Grid, prog: &SlowProgress, scan_root: &str, si: bool, modal: Modal, now: u64, scratch: &mut Bytes) {
if g.rows < 4 || g.cols < 20 {
return;
}
let chrome_bg: heme_terminal::Color = heme_terminal::hex_color(0x161922);
let fg_amber: heme_terminal::Color = heme_terminal::hex_color(0xFBBF24);
let sub_s: heme_terminal::Style = mk_style(heme_terminal::hex_color(0x93C5FD), heme_terminal::Color::Default, heme_terminal::ATTR_NONE);
let (files, dirs, bytes) = SlowProgress::live(prog);
let secs: u64 = if now > prog.cfg.start_ns {
(now - prog.cfg.start_ns) / 1_000_000_000
} else {
0
};
fill_row(g, 1, sub_s);
scratch.clear();
rt::push_bytes(scratch, " ● scanning ".as_bytes());
push_human_str(scan_root, scratch);
rt::push_bytes(scratch, "  ·  ".as_bytes());
push_bytes_human(scratch, bytes, si);
rt::push_bytes(scratch, "  ·  Files ".as_bytes());
rt::bytes::bytes_::push_u64(scratch, files);
rt::push_bytes(scratch, "  ·  Dirs ".as_bytes());
rt::bytes::bytes_::push_u64(scratch, dirs);
rt::push_bytes(scratch, "  (".as_bytes());
rt::bytes::bytes_::push_u64(scratch, secs);
rt::push_bytes(scratch, "s)".as_bytes());
let _ = { let max_cols = g.cols; heme_terminal::put_str_clipped(g, 0, 1, max_cols, &scratch_str(scratch), sub_s) };
if matches!(modal, Modal::Filter) {
return;
}
let mut path: Bytes = Bytes::with_capacity(SLOW_SLOT_CAP as usize);
let entered: u64 = SlowProgress::oldest_active(prog, &mut path).unwrap_or(now);
if now <= entered || now - entered < SLOW_SHOW_NS {
return;
}
scratch.clear();
rt::push_bytes(scratch, " slow: ".as_bytes());
push_human_sanitized(&path, SLOW_SLOT_CAP, scratch);
rt::push_bytes(scratch, " (".as_bytes());
rt::bytes::bytes_::push_u64(scratch, (now - entered) / 1_000_000_000);
rt::push_bytes(scratch, "s in the kernel) · q quits now".as_bytes());
if cfg!(target_os = "macos") && scratch_str(&path).contains("/Library/") {
rt::push_bytes(scratch, " · Full Disk Access may be missing".as_bytes());
}
let fy: u64 = g.rows - 1;
let st: heme_terminal::Style = mk_style(fg_amber, chrome_bg, heme_terminal::ATTR_BOLD);
fill_row(g, fy, st);
let _ = { let max_cols = g.cols; heme_terminal::put_str_clipped(g, 0, fy, max_cols, &scratch_str(scratch), st) };
}

/// Runs the event loop until something stops it. When `scanning` is true, the caller owns an
/// unconsumed scan on `prog` (which may already have finished before entry), so the loop repaints
/// live progress, never touches the filesystem, turns `r`/`h` into a cancel plus a pending stop,
/// and returns once `SlowProgress.is_finished(prog)` is true; a quit returns at once. When false,
/// the loop browses `tree` without consulting `SlowProgress.is_finished(prog)`.
pub(crate) fn tui_pump<P: TuiPort>(port: SessionPort<P>, ui: &mut TuiUi, st: &mut BrowserState, tree: &mut Tree, stats: ScanStats, prog: &SlowProgress, scan_root: &str, scanning: bool) -> (SessionPort<P>, UiStop) {
let mut p: SessionPort<P> = port;
let mut pending: UiStop = UiStop::ScanDone;
let mut dirty: bool = true;
let mut next_paint: u64 = 0;
loop {
let (p_live, alive) = SessionPort::<P>::live(p);
p = p_live;
if !alive {
return (p, UiStop::Closed);
}
if scanning && SlowProgress::is_finished(prog) {
return (p, pending);
}
let now: u64 = now_ns();
if scanning && now >= next_paint {
dirty = true;
}
if dirty {
let mut shown: ScanStats = stats;
shown.done = !scanning;
heme_terminal::clear(&mut ui.g);
paint_browser(&mut ui.g, tree, st, shown, &mut ui.scratch);
if scanning {
paint_scan_banner(&mut ui.g, prog, scan_root, st.si, st.modal, now, &mut ui.scratch);
}
p = SessionPort::<P>::frame(p, &ui.g, now);
ui.out.clear();
let _ = heme_terminal::diff(&mut ui.g, &mut ui.enc, &mut ui.out);
if !ui.out.is_empty() {
let (p_w, ok) = SessionPort::<P>::write(p, &ui.out);
p = p_w;
if !ok {
return (p, UiStop::Closed);
}
}
dirty = false;
let fast: bool = now < prog.cfg.start_ns + SCAN_FAST_WINDOW_NS;
next_paint = now + (if fast {
SCAN_PAINT_FAST_NS
} else {
SCAN_PAINT_NS
});
}
heme_terminal::compact_input(&mut ui.keys, &mut ui.rx);
let kd: u64 = ui.keys.deadline;
let wait_until: u64 = if !scanning {
kd
} else if kd != 0 && kd < next_paint {
kd
} else {
next_paint
};
let mut in_buf: [u8; 128] = [0u8; 128];
p = SessionPort::<P>::sync_input_deadline(p, kd);
let (p_r, got, is_report) = SessionPort::<P>::read(p, wait_until, &mut in_buf);
if got > 0 {
rt::push_bytes(&mut ui.rx, &in_buf[..got as u64 as usize]);
}
p = p_r;
if got < 0 {
return (p, UiStop::Closed);
}
loop {
let ev: heme_terminal::Event = if is_report {
heme_terminal::decode_host_report(&mut ui.keys, &ui.rx, now_ns())
} else {
heme_terminal::decode(&mut ui.keys, &ui.rx, now_ns())
};
if matches!(ev, heme_terminal::Event::None) {
break;
}
if let heme_terminal::Event::Resize { cols, rows, .. } = ev {
let nc: u64 = if cols > 0 {
cols as u64
} else {
80
};
let nr: u64 = if rows > 0 {
rows as u64
} else {
24
};
heme_terminal::resize(&mut ui.g, nc, nr);
heme_terminal::redraw(&mut ui.g, &mut ui.enc);
st.set_terminal(nc, nr);
st.refresh(tree);
dirty = true;
continue;
}
match st.on_event(tree, ev) {
UiAction::Quit => return (p, UiStop::Quit),
UiAction::Delete(target) => {
if scanning {
st.status = Str::lit("delete waits for the scan to finish");
} else if st.read_only {
st.status = Str::lit("delete refused: read-only browse");
} else {
match delete_node_safe(tree, target) {
Ok(..) => {
let name: Str = human_sanitize_str(&tree.name_of(target));
tree.tombstone_delete(target);
st.refresh(tree);
st.status = rt::text(&[&"deleted ", &name]);
},
Err(why) => {
st.status = rt::text(&[&"delete failed: ", &why]);
},
}
}
dirty = true;
},
UiAction::Rescan => {
if !scanning {
return (p, UiStop::Rescan);
}
SlowProgress::cancel(prog);
pending = UiStop::Rescan;
st.status = Str::lit("restarting the scan...");
dirty = true;
},
UiAction::ClimbParent => {
if !scanning {
return (p, UiStop::ClimbParent);
}
SlowProgress::cancel(prog);
pending = UiStop::ClimbParent;
st.status = Str::lit("climbing once the scan stops...");
dirty = true;
},
UiAction::None => {
dirty = true;
},
}
}
}
}

/// What a scan phase hands back: the port with the stop the loop saw and the scan's result, or
/// only the close status once a wedged worker made the phase end the process.
#[derive(Debug)]
pub(crate) enum PhaseEnd<P> {
Ended { port: P, stop: UiStop, tree: Tree, sc: Scanner },
Abandoned { code: i32, quit_ns: u64, end_ns: u64 },
}

/// One scan of `raw_root` on its own `PoolTasks` thread while this thread runs the loop. A
/// quit cancels the workers and waits `QUIT_GRACE_NS` for them; a worker still inside a kernel
/// call after that is abandoned with the process (`TuiPort.port_abandon`), the terminal restored
/// first. Every other stop joins the scan thread, so nothing outlives the phase.
pub(crate) fn tui_scan_phase<P: TuiPort, H: OpenHook>(port: SessionPort<P>, ui: &mut TuiUi, st: &mut BrowserState, tree: &mut Tree, stats: ScanStats, raw_root: &[u8], label: &str, opts: &ScanOpts, plan: heme_walk::FdPlan, prog: &SlowProgress, hook: &H) -> PhaseEnd<SessionPort<P>> {
let start_ns: u64 = prog.cfg.start_ns;
SlowProgress::set_active(prog, 0, raw_root, start_ns);
let done: WaitFlag = rt::WaitFlag::new();
let end: PhaseEnd<SessionPort<P>> = rt::tasks::scope(|scope_9__| {
let t = {
let done = &done;
scope_9__.fork(move || -> Result<_, std::convert::Infallible> { Ok(run_tree_scan_bg::<H>(raw_root, opts, start_ns, plan, prog, hook, done)) })
};
let (p, stop) = tui_pump::<P>(port, ui, st, tree, stats, prog, label, true);
let quit_ns: u64 = now_ns();
let quitting: bool = stop == UiStop::Quit || stop == UiStop::Closed;
if quitting {
SlowProgress::cancel(prog);
}
if quitting && !done.wait_timeout(QUIT_GRACE_NS) {
t.cancel();
let code: i32 = SessionPort::<P>::abandon(p);
PhaseEnd::Abandoned { code, quit_ns, end_ns: now_ns() }
} else {
match t.join() {
Ok(value) => {
let (nt, nsc) = value;
PhaseEnd::Ended { port: p, stop, tree: nt, sc: nsc }
},
Err(..) => PhaseEnd::Ended { port: p, stop, tree: Tree::new(label, label, 0, 0, 0, 0), sc: Scanner::idle() },
}
}
});
rt::WaitFlag::close(done);
end
}

/// How a TUI session ended: the terminal's close status, the tree last shown, the errno of a
/// first scan that could not open its root, and (in tests only, since production never returns
/// from it) whether a wedged scan took the abandon path, with the quit and exit times.
#[derive(Debug)]
pub struct TuiEnd {
pub code: i32,
pub tree: Tree,
pub root_errno: i32,
pub abandoned: bool,
pub quit_ns: u64,
pub end_ns: u64,
}

pub(crate) fn tree_stats(t: &Tree) -> ScanStats {
ScanStats { files: t.file_count, symlinks: t.symlink_count, dirs: t.dir_count, errors: t.error_count, excluded: t.excluded_count, elapsed_ms: 0, done: true }
}

/// The interactive session over a `SessionPort`: the first frame paints before any filesystem
/// call (`scan_first` scans `start_raw` in the background), every scan streams live progress, and
/// the finished tree replaces the shown one keeping sort, bar and filter settings.
pub fn run_tui_with<P: TuiPort, H: OpenHook>(port: SessionPort<P>, st: &mut BrowserState, tree_in: Tree, start_root: &str, start_raw: &Bytes, cwd: &str, opts: &ScanOpts, scan_first: bool, hook: &H) -> TuiEnd {
let (port0, cols, rows) = SessionPort::<P>::size(port);
let mut ui: TuiUi = TuiUi::new(cols, rows);
let mut tree: Tree = tree_in;
st.set_terminal(cols, rows);
st.refresh(&tree);
// Same `-L` clamp as the CLI: one worker keeps the local cycle/visited guards sound.
let plan: heme_walk::FdPlan = heme_walk::compute_fd_plan_reserved(scan_threads(opts), TUI_FD_RESERVE);
let mut prog: SlowProgress = SlowProgress::new(plan.workers, now_ns(), SLOW_SCAN_INTERVAL_NS, true);
let mut cur_root: Str = rt::owned(&start_root);
let mut root_raw: Bytes = rt::clone_vec(start_raw);
let mut stats: ScanStats = tree_stats(&tree);
let mut first: bool = scan_first;
let end: TuiEnd = {
let (mut p, mut next): (SessionPort<P>, UiStop) = (port0, if scan_first {
UiStop::Rescan
} else {
UiStop::ScanDone
});
loop {
if next == UiStop::Quit || next == UiStop::Closed {
break TuiEnd { code: SessionPort::<P>::close(p), tree, root_errno: 0, abandoned: false, quit_ns: 0, end_ns: 0 };
}
if next == UiStop::ScanDone {
let (p_next, stop) = tui_pump::<P>(p, &mut ui, st, &mut tree, stats, &prog, &cur_root, false);
{
(p, next) = (p_next, stop);
continue;
};
}
let climbing: bool = next == UiStop::ClimbParent;
let mut label: Str = Str::new();
let mut leaf: Str = Str::new();
let mut raw: Bytes = Bytes::new();
if climbing {
match climb_parent_path(&cur_root, cwd, rt::path::host_flavor()) {
Some(pair) => {
let (pd, lf) = pair;
label = pd;
leaf = lf;
rt::push_bytes(&mut raw, label.as_bytes());
},
None => {
next = UiStop::ScanDone;
continue;
},
}
} else {
label = cur_root.clone();
raw = rt::clone_vec(&root_raw);
}
SlowProgress::restart(&mut prog, now_ns());
let phase: PhaseEnd<SessionPort<P>> = tui_scan_phase::<P, H>(p, &mut ui, st, &mut tree, stats, &raw, &label, opts, plan, &prog, hook);
match phase {
PhaseEnd::Abandoned { code, quit_ns, end_ns } => break TuiEnd { code, tree, abandoned: true, quit_ns, end_ns, root_errno: 0 },
PhaseEnd::Ended { port: back, stop, tree: nt, sc: nsc } => {
if stop == UiStop::ScanDone {
if nsc.root_errno != 0 && climbing {
st.status = rt::text(&[&"cannot open parent '", &human_sanitize_str(&label), &"'"]);
{
(p, next) = (back, UiStop::ScanDone);
continue;
};
}
if nsc.root_errno != 0 && first {
break TuiEnd { code: SessionPort::<P>::close(back), tree: nt, root_errno: nsc.root_errno, abandoned: false, quit_ns: 0, end_ns: 0 };
}
tree = nt;
stats = nsc.stats(&tree);
tree.root_path = label.clone();
cur_root = label;
root_raw = raw;
first = false;
st.cur_dir = ROOT_ID;
st.anchor = None;
st.cursor = 0;
st.scroll = 0;
// Clear delete confirmation whose NodeId belonged to the previous tree; keep
// Filter/Help (no NodeId) so scan completion never drops keys into commands.
match st.modal {
Modal::ConfirmDelete(..) => {
st.modal = Modal::None;
},
Modal::None | Modal::Filter | Modal::Help => {},
}
if climbing {
st.filter = Str::new();
st.pending_anchor_name = leaf;
}
if st.status.starts_with("restarting") || st.status.starts_with("climbing") {
st.status = Str::new();
}
st.refresh(&tree);
}
{
(p, next) = (back, stop);
continue;
};
},
}
}
};
SlowProgress::close(prog);
end
}

/// Opens the terminal before any filesystem call, then runs the session: `tree_opt` is an
/// imported snapshot, or `None` to scan `raw_root` in the background.
pub fn run_tui(tree_opt: Option<Tree>, st: &mut BrowserState, initial_root: &str, raw_root: &Bytes, opts: &ScanOpts, init_byte: Option<u8>) -> Result<u8, IoError> {
let h: heme_terminal::Host = heme_terminal::Host::open();
if !h.is_tty() {
return Ok(heme_terminal::Host::close(h) as u8);
}
let cwd: Str = match rt::sys::cwd() { Ok(v) => v, Err(IoError { .. }) => {
Str::lit("/")
}, };
let cur_root: Str = if st.imported {
rt::owned(&initial_root)
} else {
normalize_abs_path(&cwd, initial_root, rt::path::host_flavor())
};
let scan_first: bool = matches!(tree_opt, None);
let tree: Tree = match tree_opt {
Some(t) => t,
None => Tree::new(&cur_root, &cur_root, 0, 0, 0, 0),
};
let end: TuiEnd = run_tui_with::<NoPort, NoOpenHook>(SessionPort::Host { host: h, pre: init_byte }, st, tree, &cur_root, raw_root, &cwd, opts, scan_first, &NoOpenHook {  });
if end.root_errno != 0 {
return Err(rt::sys::io_of(end.root_errno, initial_root));
}
Ok(end.code as u8)
}
