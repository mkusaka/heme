//! The browser on a terminal: chrome in `#161922`, the selected row in `#1F2937` with a `▍`, heat
//! bars of eighths of a cell, rounded boxes, and climbing up to `/`, all as synchronized updates.
use crate::*;
use heme_terminal::cell::{BOLD, Color, Style};
use heme_terminal::encode::Encoder;
use heme_terminal::grid::Grid;
use heme_terminal::host::{Host, Input};
use heme_terminal::input::{Event, InputStream};
use heme_terminal::text;

const CHROME_BG: Color = Some(0x161922);
const FG_MAIN: Color = Some(0xE5E7EB);
const FG_BLUE: Color = Some(0x60A5FA);
const FG_PILL: Color = Some(0x93C5FD);
const FG_AMBER: Color = Some(0xFBBF24);
const FG_ERR: Color = Some(0xF87171);

fn mk_style(fg: Color, bg: Color, attr: u16) -> Style {
    Style { fg, bg, attr }
}
fn fill_row(g: &mut Grid, row: usize, style: Style) {
    if row < g.rows {
        g.fill(0, row, g.cols, 1, style);
    }
}

pub fn sort_tag(key: SortKey, order: SortOrder, apparent: bool) -> String {
    let k = match key {
        SortKey::Size => "size",
        SortKey::Apparent => "apparent",
        SortKey::Name => "name",
        SortKey::Count => "count",
    };
    let arrow = match order {
        SortOrder::Desc => "↓",
        SortOrder::Asc => "↑",
    };
    let unit = if apparent { "apparent" } else { "disk" };
    format!(" {unit} · {k}{arrow} ")
}

fn badge_for(n: Node) -> &'static str {
    if n.flags.has(FLAG_READ_ERR) {
        "!"
    } else if n.flags.exclude() != ExcludeKind::None {
        "e"
    } else if n.flags.has(FLAG_HARDLINK) {
        "H"
    } else if n.flags.kind() == EntryKind::Symlink {
        "@"
    } else if n.flags.has(FLAG_DATALESS) {
        "o"
    } else if n.flags.has(FLAG_COMPRESSED) {
        "z"
    } else {
        " "
    }
}

fn heat_bar_color(milli: usize) -> Color {
    match milli {
        500.. => FG_ERR,
        200.. => FG_AMBER,
        50.. => Some(0x34D399),
        _ => FG_BLUE,
    }
}

fn paint_heat_bar(g: &mut Grid, col: usize, row: usize, milli: usize, width: usize, is_sel: bool) {
    let clamped = milli.min(1000);
    let eighths = (clamped * width * 8 + 500) / 1000;
    let track = Some(if is_sel { 0x2A3648 } else { 0x1B202C });
    let style = mk_style(heat_bar_color(clamped), track, 0);
    for i in 0..width {
        let fill = eighths.saturating_sub(i * 8).min(8);
        g.put_eighth(col + i, row, fill as u32, style);
    }
}

fn scratch_str(b: &[u8]) -> String {
    bytes_to_str_lossy(b, 0, b.len())
}

/// Appends an entry's name the way a terminal can show it: every control byte is an escape
/// (`\n`, `\r`, `\x1b`) and every byte that is not UTF-8 is U+FFFD, so `nl\nfake.txt` and
/// `nlfake.txt` can never paint the same row.
pub fn push_name_visible(tree: &Tree, id: NodeId, out: &mut Vec<u8>) {
    let mut raw = Vec::with_capacity(64);
    tree.push_name_into(id, &mut raw);
    push_human_sanitized(&raw, usize::MAX, out);
}

/// Paints the whole browser frame. It only touches the grid, so tests need no terminal.
pub fn paint_browser(
    g: &mut Grid,
    tree: &Tree,
    st: &BrowserState,
    stats: &ScanStats,
    scratch: &mut Vec<u8>,
) {
    const SEL_BG: Color = Some(0x1F2937);
    const FG_MUTED: Color = Some(0x9CA3AF);
    const FG_TEAL: Color = Some(0x2DD4BF);
    if g.rows < 4 || g.cols < 20 {
        return;
    }
    let hdr_s = mk_style(FG_MAIN, CHROME_BG, BOLD);
    let sub_s = mk_style(FG_MUTED, None, 0);
    let pill_s = mk_style(FG_PILL, CHROME_BG, 0);

    fill_row(g, 0, hdr_s);
    // The mode badge is painted where it fits and the path is shortened around it, never the
    // other way round: a long path must not hide that this browse is read-only or a snapshot.
    let mut suffix = String::new();
    if !stats.done {
        suffix.push_str("  ● scanning");
    }
    if st.imported {
        suffix.push_str("  [snapshot]");
    } else if st.read_only {
        suffix.push_str("  [read-only]");
    }
    let sw = text::width(&suffix);
    // The sort pill owns the right edge; the mode badge sits just left of it and the path is
    // shortened to whatever is left, so neither is ever painted over.
    let tag = sort_tag(st.sort_key, st.sort_order, st.apparent);
    let tag_w = text::width(&tag);
    let tag_x = if g.cols > tag_w + 2 {
        g.cols - tag_w - 1
    } else {
        g.cols
    };
    let badge_x = if sw > 0 && tag_x > sw + 2 {
        tag_x - sw
    } else {
        g.cols
    };
    let path_w = if badge_x < g.cols { badge_x } else { tag_x };
    scratch.clear();
    scratch.extend_from_slice(b" hdu  ");
    let mut pathbuf = Vec::with_capacity(128);
    tree.push_path_into(st.cur_dir, &mut pathbuf);
    push_human_sanitized(&pathbuf, usize::MAX, scratch);
    g.put_str(0, 0, path_w, &scratch_str(scratch), hdr_s);
    if sw > 0 && badge_x < g.cols {
        g.put_str(badge_x, 0, sw, &suffix, pill_s);
    }
    if tag_x < g.cols {
        g.put_str(tag_x, 0, tag_w, &tag, pill_s);
    }
    fill_row(g, 1, sub_s);
    let cur_total = tree.bytes_of(st.cur_dir, st.apparent);
    let mut sub = format!(
        " Total {}  ·  Items {}  ·  Files {}",
        format_bytes_str(cur_total, st.si),
        tree.items_of(st.cur_dir),
        stats.files
    );
    if stats.symlinks > 0 {
        sub += &format!("  ·  Symlinks {}", stats.symlinks);
    }
    sub += &format!("  ·  Dirs {}", stats.dirs);
    if stats.errors > 0 {
        sub += &format!("  ·  Err {}", stats.errors);
    }
    sub += &format!("  ({}ms)", stats.elapsed_ms);
    if !st.filter.is_empty() {
        sub += &format!("  ·  /{}/", st.filter);
    }
    g.put_str(0, 1, g.cols, &sub, sub_s);

    let list_rows = g.rows - 3;
    let total_r = st.total_rows();
    for vr in 0..list_rows {
        let row_idx = st.scroll + vr;
        let gy = 2 + vr;
        if row_idx >= total_r {
            break;
        }
        let is_sel = row_idx == st.cursor;
        let row_bg = if is_sel { SEL_BG } else { None };
        if is_sel {
            fill_row(g, gy, mk_style(FG_MAIN, SEL_BG, 0));
            g.put_char(0, gy, '▍', mk_style(FG_BLUE, SEL_BG, BOLD));
        }
        if st.has_parent_row && row_idx == 0 {
            let style = mk_style(FG_BLUE, row_bg, BOLD);
            g.put_str(2, gy, g.cols - 2, "           /..", style);
            continue;
        }
        let id = st.rows[row_idx - usize::from(st.has_parent_row)];
        let node = tree.nodes[id.raw as usize];
        let kind = node.flags.kind();
        let is_d = kind == EntryKind::Dir;
        let read_err = node.flags.has(FLAG_READ_ERR);
        let sz = if st.apparent { node.asize } else { node.dsize };
        let name_fg = if read_err {
            FG_ERR
        } else if node.flags.exclude() != ExcludeKind::None {
            FG_MUTED
        } else if is_d {
            FG_BLUE
        } else if kind == EntryKind::Symlink {
            FG_TEAL
        } else {
            FG_MAIN
        };
        let name_attr = if is_d || read_err { BOLD } else { 0 };
        let sz_sty = mk_style(if is_sel { FG_MAIN } else { FG_MUTED }, row_bg, 0);

        let badge_fg = if read_err { FG_ERR } else { FG_AMBER };
        g.put_str(1, gy, 1, badge_for(node), mk_style(badge_fg, row_bg, 0));
        scratch.clear();
        push_pad_left(scratch, &format_bytes_str(sz, st.si), 10);
        let mut x = g.put_str(2, gy, 10, &scratch_str(scratch), sz_sty) + 2;

        let milli = scale_ratio(sz, cur_total, 1000, false);
        let mut put_pct = |g: &mut Grid, x: usize| {
            scratch.clear();
            push_pct(scratch, sz, cur_total);
            g.put_str(x, gy, 6, &scratch_str(scratch), sz_sty) + 2
        };
        match st.bar_mode {
            BarMode::BarAndPct if x + 19 < g.cols => {
                paint_heat_bar(g, x, gy, milli, 10, is_sel);
                x = put_pct(g, x + 11);
            }
            BarMode::Bar if x + 12 < g.cols => {
                paint_heat_bar(g, x, gy, milli, 10, is_sel);
                x += 12;
            }
            BarMode::Pct => x = put_pct(g, x),
            BarMode::BarAndPct | BarMode::Bar | BarMode::Off => {}
        }
        if x < g.cols {
            scratch.clear();
            if is_d {
                scratch.push(b'/');
            }
            push_name_visible(tree, id, scratch);
            let style = mk_style(name_fg, row_bg, name_attr);
            g.put_str(x, gy, g.cols - x, &scratch_str(scratch), style);
        }
    }

    let fy = g.rows - 1;
    let (footer, ftr_fg) = match st.modal {
        Modal::Filter => (
            format!(" /{}▏  (Enter keep · Esc clear)", st.filter),
            FG_MAIN,
        ),
        Modal::ConfirmDelete { target } => (
            format!(
                " Delete '{}'?  [y] confirm  [n/Esc] cancel",
                human_sanitize_str(&tree.name_of(target))
            ),
            FG_ERR,
        ),
        Modal::Help => (" Help — press any key to close".to_string(), FG_PILL),
        Modal::None if !st.status.is_empty() => (format!(" {}", st.status), FG_AMBER),
        Modal::None => (
            " j/k move · Enter open · h/Bksp up · s/n/C/a sort · g bar · / filter · d del · \
             r rescan · ? help · q/Esc quit"
                .to_string(),
            FG_MUTED,
        ),
    };
    let ftr_s = mk_style(ftr_fg, CHROME_BG, 0);
    fill_row(g, fy, ftr_s);
    g.put_str(0, fy, g.cols, &footer, ftr_s);

    match st.modal {
        Modal::Help if g.rows >= 14 && g.cols >= 50 => paint_help_modal(g),
        Modal::ConfirmDelete { target } if st.can_confirm_delete() => {
            paint_confirm_modal(g, tree, st, target);
        }
        _ => {}
    }
}

/// Clears a centred box and draws its frame and title. Returns its left and top edge.
fn paint_box(g: &mut Grid, bw: usize, bh: usize, title: &str, border_fg: Color) -> (usize, usize) {
    let (bx, by) = ((g.cols - bw) / 2, (g.rows - bh) / 2);
    let bdr_s = mk_style(border_fg, CHROME_BG, BOLD);
    g.fill(bx, by, bw, bh, mk_style(FG_MAIN, CHROME_BG, 0));
    g.frame(bx, by, bw, bh, bdr_s);
    g.put_str(bx + 2, by, bw - 4, title, bdr_s);
    (bx, by)
}

fn paint_help_modal(g: &mut Grid) {
    const LINES: [&str; 9] = [
        "j/k, Up/Down    move selection",
        "Enter/l/Right   open directory",
        "h/Bksp/Left     parent dir (climbs to /)",
        "s / A / n / C   sort size/app/name/count",
        "a / t           toggle apparent / dirs-1st",
        "g               cycle heat bar / percent",
        "/               live substring filter",
        "d / r           delete (y/N) / rescan",
        "? / q           toggle help / quit",
    ];
    let bw = 48;
    let (bx, by) = paint_box(g, bw, 12, " hdu keys ", FG_BLUE);
    for (i, line) in LINES.iter().enumerate() {
        let body_s = mk_style(FG_MAIN, CHROME_BG, 0);
        g.put_str(bx + 2, by + 1 + i, bw - 4, line, body_s);
    }
}

fn paint_confirm_modal(g: &mut Grid, tree: &Tree, st: &BrowserState, target: NodeId) {
    let bw = if g.cols > 58 { 54 } else { g.cols - 4 };
    let (bx, by) = paint_box(g, bw, 7, " Confirm Delete ", FG_ERR);
    let question = format!(
        "Delete {} '{}' ({})?",
        if tree.is_dir(target) {
            "directory"
        } else {
            "entry"
        },
        human_sanitize_str(&tree.name_of(target)),
        format_bytes_str(tree.bytes_of(target, st.apparent), st.si)
    );
    let body_s = mk_style(FG_MAIN, CHROME_BG, 0);
    g.put_str(bx + 2, by + 2, bw - 4, &question, body_s);
    let keys = "[y] Permanently delete    [n / Esc] Cancel";
    g.put_str(
        bx + 2,
        by + 4,
        bw - 4,
        keys,
        mk_style(FG_ERR, CHROME_BG, BOLD),
    );
}

/// Opens the directory that holds `target`, from the root down and without following a link.
pub fn open_parent_dir_nofollow(tree: &Tree, target: NodeId) -> Result<os::DirFd, os::Errno> {
    let mut segs: Vec<NodeId> = vec![];
    let mut p = tree.nodes[target.raw as usize].parent;
    while p != ROOT_ID {
        segs.push(p);
        p = tree.nodes[p.raw as usize].parent;
    }
    let mut buf = Vec::with_capacity(tree.root_path.len());
    tree.push_root_raw_into(&mut buf);
    let mut cur = if tree.follow_root {
        os::DirFd::open_dir_bytes(&buf)?
    } else {
        os::DirFd::open_dir_nofollow_bytes(&buf)?
    };
    for seg in segs.into_iter().rev() {
        buf.clear();
        tree.push_raw_leaf_into(seg, &mut buf);
        cur = cur.open_dir_at_nofollow_bytes(&buf)?;
    }
    Ok(cur)
}

/// Deletes `target` relative to its parent, which is reached without following a link. The error
/// says what stopped it, so the status bar can.
pub fn delete_node_safe(tree: &Tree, target: NodeId) -> Result<(), String> {
    if target == ROOT_ID {
        return Err("the root cannot be deleted".to_string());
    }
    if tree.is_deleted(target) {
        return Err("already deleted".to_string());
    }
    let mut leaf = Vec::with_capacity(64);
    tree.push_raw_leaf_into(target, &mut leaf);
    if matches!(&leaf[..], b"" | b"." | b"..") {
        return Err("refused a '.' or '..' entry".to_string());
    }
    let run = || -> Result<bool, os::Errno> {
        let parent = open_parent_dir_nofollow(tree, target)?;
        let kind = tree.kind_of(target);
        let now = parent.fstatat_bytes(&leaf, STAT_FLAGS)?;
        if mode_to_kind(sys::stat_mode(&now)) != kind {
            return Ok(false);
        }
        if kind == EntryKind::Dir {
            parent.remove_tree_at_bytes(&leaf)?;
        } else {
            parent.unlink_at_bytes(&leaf, 0)?;
        }
        Ok(true)
    };
    match run() {
        Ok(true) => Ok(()),
        Ok(false) => Err("the entry changed on disk".to_string()),
        Err(e) => Err(format!("errno {} ({})", e.code, e.name())),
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

/// How long a quit waits for cancelled workers before abandoning a wedged one, so `q` to exit
/// stays under 20 ms.
pub const QUIT_GRACE_NS: usize = 12_000_000;
/// Repaint period while a scan runs: 125 Hz for its first 200 ms (a fast scan lands at once),
/// then 25 Hz.
pub const SCAN_PAINT_FAST_NS: usize = 8_000_000;
pub const SCAN_PAINT_NS: usize = 40_000_000;
pub const SCAN_FAST_WINDOW_NS: usize = 200_000_000;
/// A worker held on one path at least this long is named in the status bar.
pub const SLOW_SHOW_NS: usize = 2_000_000_000;

/// The terminal under `run_tui_with`: the real one, or a script in tests.
pub trait TuiPort {
    fn live(&self) -> bool;
    fn size(&self) -> (usize, usize);
    /// Announces when the input has to be read again even if nothing comes.
    fn sync_input_deadline(&mut self, _due: usize) {}
    /// Reads until `deadline`, where 0 is never. Returns the number of bytes, negative when the
    /// terminal is gone, and whether they are a report of its size instead of input.
    fn read(&mut self, deadline: usize, dest: &mut [u8]) -> (i64, bool);
    fn write(&mut self, frame: &[u8]) -> bool;
    /// Sees each painted grid before it is encoded.
    fn frame(&mut self, _g: &Grid, _now_ns: usize) {}
    /// Gives the terminal back and returns the status to exit with.
    fn close(&mut self) -> i32;
    /// Ends the port when a scan worker stays wedged in a kernel call past `QUIT_GRACE_NS`. For
    /// the real terminal this is the end of the process.
    fn abandon(&mut self) -> i32;
}

/// The real terminal, with a byte that was read before it was opened.
pub struct HostPort {
    host: Host,
    pre: Option<u8>,
    live: bool,
}

impl TuiPort for HostPort {
    fn live(&self) -> bool {
        self.live
    }
    fn size(&self) -> (usize, usize) {
        let (cols, rows, ..) = self.host.size();
        (usize::from(cols), usize::from(rows))
    }
    fn sync_input_deadline(&mut self, due: usize) {
        self.host.sync_deadline(due as u64);
    }
    fn read(&mut self, deadline: usize, dest: &mut [u8]) -> (i64, bool) {
        if let Some(b) = self.pre.take() {
            dest[0] = b;
            return (1, false);
        }
        match self.host.read(deadline as u64, dest) {
            Input::Bytes(n) => (n as i64, false),
            Input::Report(n) => (n as i64, true),
            Input::Timeout => (0, false),
            Input::Closed => {
                self.live = false;
                (-1, false)
            }
        }
    }
    fn write(&mut self, frame: &[u8]) -> bool {
        self.live &= self.host.write(frame);
        self.live
    }
    fn close(&mut self) -> i32 {
        self.host.close();
        0
    }
    fn abandon(&mut self) -> i32 {
        self.host.close();
        std::process::exit(0);
    }
}

/// The grid, encoder and buffers the loop repaints into, kept across scans.
pub struct TuiUi {
    g: Grid,
    enc: Encoder,
    out: Vec<u8>,
    rx: Vec<u8>,
    scratch: Vec<u8>,
    keys: InputStream,
}

impl TuiUi {
    pub fn new(cols: usize, rows: usize) -> TuiUi {
        TuiUi {
            g: Grid::new(cols, rows),
            enc: Encoder::new(true),
            out: vec![],
            rx: Vec::with_capacity(512),
            scratch: Vec::with_capacity(512),
            keys: InputStream::new(),
        }
    }
}

/// Paints the running scan over row 1 (root, live bytes, files, dirs, seconds) and, once a
/// worker has sat on one path for `SLOW_SHOW_NS`, that path in the status bar.
fn paint_scan_banner(
    g: &mut Grid,
    prog: &SlowProgress,
    scan_root: &str,
    si: bool,
    modal: Modal,
    now: usize,
    scratch: &mut Vec<u8>,
) {
    if g.rows < 4 || g.cols < 20 {
        return;
    }
    let sub_s = mk_style(FG_PILL, None, 0);
    let (files, dirs, bytes) = prog.live();
    let secs = now.saturating_sub(prog.cfg.start_ns) / 1_000_000_000;
    fill_row(g, 1, sub_s);
    scratch.clear();
    scratch.extend_from_slice(" ● scanning ".as_bytes());
    push_human_str(scan_root, scratch);
    let size = format_bytes_str(bytes, si);
    let rest = format!("  ·  {size}  ·  Files {files}  ·  Dirs {dirs}  ({secs}s)");
    scratch.extend_from_slice(rest.as_bytes());
    g.put_str(0, 1, g.cols, &scratch_str(scratch), sub_s);
    if modal == Modal::Filter {
        return;
    }
    let mut path = Vec::with_capacity(SLOW_SLOT_CAP);
    let entered = prog.oldest_active(&mut path).unwrap_or(now);
    let held = now.saturating_sub(entered);
    if held < SLOW_SHOW_NS {
        return;
    }
    scratch.clear();
    scratch.extend_from_slice(b" slow: ");
    push_human_sanitized(&path, SLOW_SLOT_CAP, scratch);
    let rest = format!(" ({}s in the kernel) · q quits now", held / 1_000_000_000);
    scratch.extend_from_slice(rest.as_bytes());
    if os::target_os() == 1 && scratch_str(&path).contains("/Library/") {
        scratch.extend_from_slice(" · Full Disk Access may be missing".as_bytes());
    }
    let fy = g.rows - 1;
    let st = mk_style(FG_AMBER, CHROME_BG, BOLD);
    fill_row(g, fy, st);
    g.put_str(0, fy, g.cols, &scratch_str(scratch), st);
}

/// Runs the event loop until something stops it. When `scanning` is true, a scan runs on `prog`
/// (and may already have finished), so the loop repaints live progress, never touches the
/// filesystem, turns `r`/`h` into a cancel plus a pending stop, and returns once `prog` is
/// finished; a quit returns at once. When false, the loop browses `tree` and ignores `prog`.
pub fn tui_pump<P: TuiPort>(
    p: &mut P,
    ui: &mut TuiUi,
    st: &mut BrowserState,
    tree: &mut Tree,
    stats: &ScanStats,
    prog: &SlowProgress,
    scan_root: &str,
    scanning: bool,
) -> UiStop {
    let mut pending = UiStop::ScanDone;
    let mut dirty = true;
    let mut next_paint = 0;
    loop {
        if !p.live() {
            return UiStop::Closed;
        }
        if scanning && prog.is_finished() {
            return pending;
        }
        let now = now_ns();
        if dirty || scanning && now >= next_paint {
            let shown = ScanStats {
                done: !scanning,
                ..*stats
            };
            ui.g.clear();
            paint_browser(&mut ui.g, tree, st, &shown, &mut ui.scratch);
            if scanning {
                let scratch = &mut ui.scratch;
                paint_scan_banner(&mut ui.g, prog, scan_root, st.si, st.modal, now, scratch);
            }
            p.frame(&ui.g, now);
            ui.out.clear();
            ui.enc.diff(&mut ui.g, &mut ui.out);
            if !ui.out.is_empty() && !p.write(&ui.out) {
                return UiStop::Closed;
            }
            dirty = false;
            let fast = now < prog.cfg.start_ns + SCAN_FAST_WINDOW_NS;
            next_paint = now
                + if fast {
                    SCAN_PAINT_FAST_NS
                } else {
                    SCAN_PAINT_NS
                };
        }
        ui.keys.compact(&mut ui.rx);
        let kd = ui.keys.deadline as usize;
        let wait_until = if !scanning || kd != 0 && kd < next_paint {
            kd
        } else {
            next_paint
        };
        let mut in_buf = [0; 128];
        p.sync_input_deadline(kd);
        let (got, is_report) = p.read(wait_until, &mut in_buf);
        let Ok(got) = usize::try_from(got) else {
            return UiStop::Closed;
        };
        ui.rx.extend_from_slice(&in_buf[..got]);
        while let Some(ev) = ui.keys.decode(&ui.rx, now_ns() as u64, is_report) {
            dirty = true;
            if let Event::Resize { cols, rows, .. } = ev {
                let nc = if cols > 0 { cols } else { 80 };
                let nr = if rows > 0 { rows } else { 24 };
                ui.g.resize(nc, nr);
                ui.enc.redraw(&mut ui.g);
                st.set_terminal(nc, nr);
                st.refresh(tree);
                continue;
            }
            match st.on_event(tree, &ev) {
                UiAction::Quit => return UiStop::Quit,
                UiAction::Delete { .. } if scanning => {
                    st.status = "delete waits for the scan to finish".to_string();
                }
                UiAction::Delete { .. } if st.read_only => {
                    st.status = "delete refused: read-only browse".to_string();
                }
                UiAction::Delete { target } => match delete_node_safe(tree, target) {
                    Ok(()) => {
                        let name = human_sanitize_str(&tree.name_of(target));
                        tree.tombstone_delete(target);
                        st.refresh(tree);
                        st.status = format!("deleted {name}");
                    }
                    Err(why) => st.status = format!("delete failed: {why}"),
                },
                UiAction::Rescan if scanning => {
                    prog.cancel();
                    pending = UiStop::Rescan;
                    st.status = "restarting the scan...".to_string();
                }
                UiAction::Rescan => return UiStop::Rescan,
                UiAction::ClimbParent if scanning => {
                    prog.cancel();
                    pending = UiStop::ClimbParent;
                    st.status = "climbing once the scan stops...".to_string();
                }
                UiAction::ClimbParent => return UiStop::ClimbParent,
                UiAction::None => {}
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Makes every scan of this thread end before the event loop starts.
    pub static SCAN_BEFORE_PUMP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What a scan phase hands back: the stop the loop saw and the scan's result, or only the close
/// status once a wedged worker made the phase end the process.
enum PhaseEnd {
    Ended {
        stop: UiStop,
        tree: Box<Tree>,
        sc: Scanner,
    },
    Abandoned {
        code: i32,
        quit_ns: usize,
        end_ns: usize,
    },
}

/// One scan of `raw_root` on its own thread while this one runs the loop. A quit cancels the
/// workers and waits `QUIT_GRACE_NS` for them; a worker still inside a kernel call after that is
/// abandoned with the process (`TuiPort::abandon`), the terminal restored first. Every other stop
/// joins the scan thread, so nothing outlives the phase.
fn tui_scan_phase<P: TuiPort, H: OpenHook>(
    port: &mut P,
    ui: &mut TuiUi,
    st: &mut BrowserState,
    tree: &mut Tree,
    stats: &ScanStats,
    raw_root: &[u8],
    label: &str,
    opts: &ScanOpts,
    plan: heme_walk::FdPlan,
    prog: &SlowProgress,
    hook: &H,
) -> PhaseEnd {
    let start_ns = prog.cfg.start_ns;
    prog.set_active(0, raw_root, start_ns);
    let done = sync::WaitFlag::new();
    thread::scope(|scope| {
        let t = scope.spawn(|| run_tree_scan_bg(raw_root, opts, start_ns, plan, prog, hook, &done));
        #[cfg(test)]
        if SCAN_BEFORE_PUMP.get() {
            done.wait_timeout(usize::MAX >> 1);
        }
        let stop = tui_pump(port, ui, st, tree, stats, prog, label, true);
        let quit_ns = now_ns();
        if matches!(stop, UiStop::Quit | UiStop::Closed) {
            prog.cancel();
            if !done.wait_timeout(QUIT_GRACE_NS) {
                let code = port.abandon();
                let end_ns = now_ns();
                return PhaseEnd::Abandoned {
                    code,
                    quit_ns,
                    end_ns,
                };
            }
        }
        let (tree, sc) = joined(t);
        PhaseEnd::Ended {
            stop,
            tree: Box::new(tree),
            sc,
        }
    })
}

/// How a TUI session ended: the terminal's close status, the tree last shown, the errno of a
/// first scan that could not open its root, and (in tests only, since production never returns
/// from it) whether a wedged scan took the abandon path, with the quit and exit times.
pub struct TuiEnd {
    pub code: i32,
    #[cfg_attr(not(test), expect(dead_code, reason = "only tests read it"))]
    pub tree: Tree,
    pub root_errno: i32,
    #[cfg_attr(not(test), expect(dead_code, reason = "only tests read it"))]
    pub abandoned: bool,
    #[cfg_attr(not(test), expect(dead_code, reason = "only tests read it"))]
    pub quit_ns: usize,
    #[cfg_attr(not(test), expect(dead_code, reason = "only tests read it"))]
    pub end_ns: usize,
}

impl TuiEnd {
    fn new(code: i32, tree: Tree) -> TuiEnd {
        TuiEnd {
            code,
            tree,
            root_errno: 0,
            abandoned: false,
            quit_ns: 0,
            end_ns: 0,
        }
    }
}

pub fn tree_stats(t: &Tree) -> ScanStats {
    ScanStats {
        files: t.file_count,
        symlinks: t.symlink_count,
        dirs: t.dir_count,
        errors: t.error_count,
        excluded: t.excluded_count,
        elapsed_ms: 0,
        done: true,
    }
}

/// The interactive session on `port`: the first frame paints before any filesystem call
/// (`scan_first` scans `start_raw` in the background), every scan streams live progress, and the
/// finished tree replaces the shown one keeping sort, bar and filter settings.
pub fn run_tui_with<P: TuiPort, H: OpenHook>(
    port: &mut P,
    st: &mut BrowserState,
    tree_in: Tree,
    start_root: &str,
    start_raw: &[u8],
    cwd: &str,
    opts: &ScanOpts,
    scan_first: bool,
    hook: &H,
) -> TuiEnd {
    let (cols, rows) = port.size();
    let ui = &mut TuiUi::new(cols, rows);
    let mut tree = tree_in;
    st.set_terminal(cols, rows);
    st.refresh(&tree);
    // Same `-L` clamp as the CLI: one worker keeps the local cycle/visited guards sound.
    let plan = heme_walk::compute_fd_plan_reserved(scan_threads(opts), TUI_FD_RESERVE);
    let mut prog = SlowProgress::new(plan.workers, now_ns(), SLOW_SCAN_INTERVAL_NS, true);
    let mut cur_root = start_root.to_string();
    let mut root_raw = start_raw.to_vec();
    let mut stats = tree_stats(&tree);
    let mut first = scan_first;
    let mut next = if scan_first {
        UiStop::Rescan
    } else {
        UiStop::ScanDone
    };
    loop {
        let climbing = match next {
            UiStop::Quit | UiStop::Closed => return TuiEnd::new(port.close(), tree),
            UiStop::ScanDone => {
                next = tui_pump(port, ui, st, &mut tree, &stats, &prog, &cur_root, false);
                continue;
            }
            UiStop::Rescan => false,
            UiStop::ClimbParent => true,
        };
        let (label, leaf, raw) = if climbing {
            let Some((parent, leaf)) = climb_parent_path(&cur_root, cwd) else {
                next = UiStop::ScanDone;
                continue;
            };
            let raw = parent.as_bytes().to_vec();
            (parent, leaf, raw)
        } else {
            (cur_root.clone(), String::new(), root_raw.clone())
        };
        prog.restart(now_ns());
        let phase = tui_scan_phase(
            port, ui, st, &mut tree, &stats, &raw, &label, opts, plan, &prog, hook,
        );
        let (stop, nt, nsc) = match phase {
            PhaseEnd::Abandoned {
                code,
                quit_ns,
                end_ns,
            } => {
                return TuiEnd {
                    abandoned: true,
                    quit_ns,
                    end_ns,
                    ..TuiEnd::new(code, tree)
                };
            }
            PhaseEnd::Ended { stop, tree, sc } => (stop, tree, sc),
        };
        next = stop;
        if stop != UiStop::ScanDone {
            continue;
        }
        if nsc.root_errno != 0 && climbing {
            st.status = format!("cannot open parent '{}'", human_sanitize_str(&label));
            continue;
        }
        if nsc.root_errno != 0 && first {
            return TuiEnd {
                root_errno: nsc.root_errno,
                ..TuiEnd::new(port.close(), *nt)
            };
        }
        tree = *nt;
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
        if matches!(st.modal, Modal::ConfirmDelete { .. }) {
            st.modal = Modal::None;
        }
        if climbing {
            st.filter.clear();
            st.pending_anchor_name = leaf;
        }
        if st.status.starts_with("restarting") || st.status.starts_with("climbing") {
            st.status.clear();
        }
        st.refresh(&tree);
    }
}

/// Opens the terminal before any filesystem call, then runs the session: `tree_opt` is an
/// imported snapshot, or `None` to scan `raw_root` in the background.
pub fn run_tui(
    tree_opt: Option<Tree>,
    st: &mut BrowserState,
    initial_root: &str,
    raw_root: &[u8],
    opts: &ScanOpts,
    init_byte: Option<u8>,
) -> Result<u8, sys::IoError> {
    let host = Host::open().map_err(|code| sys::io_of(code, initial_root))?;
    let cwd = std::env::current_dir().map_or("/".to_string(), |p| p.to_string_lossy().into_owned());
    let cur_root = if st.imported {
        initial_root.to_string()
    } else {
        normalize_abs_path(&cwd, initial_root)
    };
    let scan_first = tree_opt.is_none();
    let tree = tree_opt.unwrap_or_else(|| Tree::new(&cur_root, &cur_root, 0, 0, 0, 0));
    let mut port = HostPort {
        host,
        pre: init_byte,
        live: true,
    };
    let hook = &NoOpenHook {};
    let end = run_tui_with(
        &mut port, st, tree, &cur_root, raw_root, &cwd, opts, scan_first, hook,
    );
    if end.root_errno != 0 {
        return Err(sys::io_of(end.root_errno, initial_root));
    }
    Ok(end.code as u8)
}
