//! Pure interactive browser state and key reducer (zero TTY/IO — unit-tested headless).
use crate::*;
use heme_terminal::input::{self, Event, MouseKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarMode {
    BarAndPct,
    Bar,
    Pct,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modal {
    None,
    Filter,
    ConfirmDelete { target: NodeId },
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    None,
    Quit,
    Delete { target: NodeId },
    Rescan,
    ClimbParent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserState {
    pub cur_dir: NodeId,
    pub cursor: usize,
    pub scroll: usize,
    pub anchor: Option<NodeId>,
    pub pending_anchor_name: String,
    pub rows: Vec<NodeId>,
    pub has_parent_row: bool,
    pub sort_key: SortKey,
    pub sort_order: SortOrder,
    pub dirs_first: bool,
    pub apparent: bool,
    pub bar_mode: BarMode,
    pub si: bool,
    pub read_only: bool,
    pub imported: bool,
    pub filter: String,
    pub modal: Modal,
    pub status: String,
    pub viewport_rows: usize,
    /// The terminal the confirmation modal has to fit in. A delete is only offered when the
    /// modal that asks for it can actually be painted, so `y` never confirms a prompt nobody saw.
    pub term_cols: usize,
    pub term_rows: usize,
}

/// The smallest grid the delete confirmation fits in: a 46x9 rounded box with room for the
/// name, the size and both keys.
pub const CONFIRM_MIN_COLS: usize = 46;

pub const CONFIRM_MIN_ROWS: usize = 9;

impl BrowserState {
    pub fn set_terminal(&mut self, cols: usize, rows: usize) {
        self.term_cols = cols;
        self.term_rows = rows;
        self.viewport_rows = if rows > 3 { rows - 3 } else { 1 };
    }
}

impl BrowserState {
    pub fn can_confirm_delete(&self) -> bool {
        self.term_rows >= CONFIRM_MIN_ROWS && self.term_cols >= CONFIRM_MIN_COLS
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrowserOpts {
    pub apparent: bool,
    pub si: bool,
    pub read_only: bool,
    pub imported: bool,
}

impl BrowserState {
    pub fn new(opts: BrowserOpts) -> BrowserState {
        BrowserState {
            cur_dir: ROOT_ID,
            cursor: 0,
            scroll: 0,
            anchor: None,
            pending_anchor_name: String::new(),
            rows: Vec::new(),
            has_parent_row: false,
            sort_key: if opts.apparent {
                SortKey::Apparent
            } else {
                SortKey::Size
            },
            sort_order: SortOrder::Desc,
            dirs_first: true,
            apparent: opts.apparent,
            bar_mode: BarMode::BarAndPct,
            si: opts.si,
            read_only: opts.read_only,
            imported: opts.imported,
            filter: String::new(),
            modal: Modal::None,
            status: String::new(),
            viewport_rows: 20,
            term_cols: 80,
            term_rows: 24,
        }
    }
}

pub fn cycle_bar_mode(m: BarMode) -> BarMode {
    match m {
        BarMode::BarAndPct => BarMode::Bar,
        BarMode::Bar => BarMode::Pct,
        BarMode::Pct => BarMode::Off,
        BarMode::Off => BarMode::BarAndPct,
    }
}

impl BrowserState {
    pub fn can_climb_above_root(&self, tree: &Tree) -> bool {
        !self.imported && !is_root_path(&tree.root_path)
    }
}

impl BrowserState {
    pub fn total_rows(&self) -> usize {
        self.rows.len() + (if self.has_parent_row { 1 } else { 0 })
    }
}

impl BrowserState {
    pub fn selected_node(&self) -> Option<NodeId> {
        if self.has_parent_row {
            if self.cursor == 0 {
                return None;
            }
            let idx = self.cursor - 1;
            if idx < self.rows.len() {
                Some(self.rows[idx])
            } else {
                None
            }
        } else if self.cursor < self.rows.len() {
            Some(self.rows[self.cursor])
        } else {
            None
        }
    }
}

impl BrowserState {
    pub fn clamp_scroll(&mut self) {
        let total = self.total_rows();
        if total == 0 {
            self.cursor = 0;
            self.scroll = 0;
            return;
        }
        if self.cursor >= total {
            self.cursor = total - 1;
        }
        let vp: usize = if self.viewport_rows == 0 {
            1
        } else {
            self.viewport_rows
        };
        if self.cursor < self.scroll {
            self.scroll = self.cursor;
        } else if self.cursor >= self.scroll + vp {
            self.scroll = self.cursor - vp + 1;
        }
        self.anchor = self.selected_node();
    }
}

impl BrowserState {
    pub fn refresh(&mut self, tree: &Tree) {
        let first_root_paint = self.cur_dir == ROOT_ID
            && self.rows.is_empty()
            && self.anchor.is_none()
            && self.cursor == 0;
        self.rows.clear();
        self.has_parent_row = (self.cur_dir != ROOT_ID) || self.can_climb_above_root(tree);
        if tree.is_dir(self.cur_dir) {
            let dm = tree.dirs[tree.nodes[self.cur_dir.raw as usize].aux as usize];
            let cs = dm.child_start as usize;
            for i in cs..(cs + dm.child_len as usize) {
                let cid = tree.children[i];
                if tree.is_deleted(cid) {
                    continue;
                }
                let cn = tree.nodes[cid.raw as usize];
                if !self.filter.is_empty()
                    && !tree
                        .names
                        .contains_ci_at(cn.name_off, cn.name_len, &self.filter)
                {
                    continue;
                }
                self.rows.push(cid);
            }
            tree.sort_ids(
                &mut self.rows,
                self.sort_key,
                self.sort_order,
                self.dirs_first,
            );
        }
        let off: usize = if self.has_parent_row { 1 } else { 0 };
        let mut matched_pending = false;
        if !self.pending_anchor_name.is_empty() {
            for i in 0..self.rows.len() {
                if tree.name_of(self.rows[i]) == self.pending_anchor_name {
                    self.cursor = i + off;
                    self.anchor = Some(self.rows[i]);
                    self.pending_anchor_name = String::new();
                    matched_pending = true;
                    break;
                }
            }
        }
        if !matched_pending {
            if let Some(want) = self.anchor {
                for i in 0..self.rows.len() {
                    if self.rows[i] == want {
                        self.cursor = i + off;
                        break;
                    }
                }
            } else if first_root_paint && self.has_parent_row && !self.rows.is_empty() {
                self.cursor = 1;
            }
        }
        self.clamp_scroll();
    }
}

impl BrowserState {
    pub fn set_sort(&mut self, tree: &Tree, key: SortKey, default_order: SortOrder) {
        if self.sort_key == key {
            self.sort_order = match self.sort_order {
                SortOrder::Desc => SortOrder::Asc,
                SortOrder::Asc => SortOrder::Desc,
            };
        } else {
            self.sort_key = key;
            self.sort_order = default_order;
        }
        self.refresh(tree);
    }
}

impl BrowserState {
    pub fn step_up_dir(&mut self, tree: &Tree) -> UiAction {
        if self.cur_dir == ROOT_ID {
            return if self.can_climb_above_root(tree) {
                UiAction::ClimbParent
            } else {
                UiAction::None
            };
        }
        let prev = self.cur_dir;
        self.cur_dir = tree.nodes[prev.raw as usize].parent;
        self.filter = String::new();
        self.anchor = Some(prev);
        self.cursor = 0;
        self.scroll = 0;
        self.refresh(tree);
        UiAction::None
    }
}

impl BrowserState {
    pub fn open_selected(&mut self, tree: &Tree) -> UiAction {
        if self.has_parent_row && self.cursor == 0 {
            return self.step_up_dir(tree);
        }
        if let Some(id) = self.selected_node()
            && tree.is_dir(id)
        {
            self.cur_dir = id;
            self.filter = String::new();
            self.anchor = None;
            self.cursor = 1;
            self.scroll = 0;
            self.refresh(tree);
        }
        UiAction::None
    }
}

impl BrowserState {
    pub fn move_by(&mut self, delta: i64) {
        let total = self.total_rows();
        if total == 0 {
            return;
        }
        if delta < 0 {
            let step = (-delta) as usize;
            self.cursor = self.cursor.saturating_sub(step);
        } else {
            let next = self.cursor + delta as usize;
            self.cursor = if next >= total { total - 1 } else { next };
        }
        self.clamp_scroll();
    }
}

pub fn pop_last_utf8_char(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    let mut k = s.len() - 1;
    while k > 0 && !s.is_char_boundary(k) {
        k -= 1;
    }
    s[..k].to_string()
}

impl BrowserState {
    pub fn on_filter_key(&mut self, tree: &Tree, code: char, mods: u8) -> UiAction {
        if code == input::ESCAPE {
            self.filter = String::new();
            self.modal = Modal::None;
            self.refresh(tree);
        } else if code == input::ENTER {
            self.modal = Modal::None;
        } else if code == input::BACKSPACE {
            self.filter = pop_last_utf8_char(&self.filter);
            self.cursor = 0;
            self.refresh(tree);
        } else if (mods == 0 || mods == input::SHIFT) && code >= ' ' {
            self.filter.push(code);
            self.cursor = 0;
            self.refresh(tree);
        }
        UiAction::None
    }
}

impl BrowserState {
    pub fn on_event(&mut self, tree: &Tree, ev: &Event) -> UiAction {
        if let Event::Mouse {
            kind, button, row, ..
        } = *ev
        {
            if !matches!(self.modal, Modal::None) {
                return UiAction::None;
            }
            if kind == MouseKind::ScrollUp {
                self.move_by(-3);
                return UiAction::None;
            }
            if kind == MouseKind::ScrollDown {
                self.move_by(3);
                return UiAction::None;
            }
            if kind == MouseKind::Press && button == 0 && row >= 2 {
                let idx = self.scroll + (row - 2) as usize;
                if idx < self.total_rows() {
                    if self.cursor == idx {
                        return self.open_selected(tree);
                    }
                    self.cursor = idx;
                    self.clamp_scroll();
                }
            }
            return UiAction::None;
        }
        let Some((code, mods)) = ev.typed() else {
            return UiAction::None;
        };
        if (mods & input::CTRL) != 0 && matches!(code, 'c' | 'C' | 'd' | 'D' | ' ') {
            return UiAction::Quit;
        }
        match self.modal {
            Modal::Help => {
                self.modal = Modal::None;
                return UiAction::None;
            }
            Modal::ConfirmDelete { target } => {
                self.modal = Modal::None;
                if code == 'y' || code == 'Y' {
                    // The modal is only painted when it fits; if a resize hid it between the key that
                    // opened it and this one, `y` must not delete something nobody was shown.
                    if !self.can_confirm_delete() {
                        self.status =
                            "delete refused: the terminal is too small to show the confirmation"
                                .to_string();
                        return UiAction::None;
                    }
                    return UiAction::Delete { target };
                }
                self.status = "delete cancelled".to_string();
                return UiAction::None;
            }
            Modal::Filter => {
                return self.on_filter_key(tree, code, mods);
            }
            Modal::None => {}
        }
        self.status = String::new();
        let page: i64 = if self.viewport_rows > 1 {
            (self.viewport_rows - 1) as i64
        } else {
            1
        };
        if code == 'q' {
            return UiAction::Quit;
        }
        if code == 'j' || code == input::DOWN {
            self.move_by(1);
            return UiAction::None;
        }
        if code == 'k' || code == input::UP {
            self.move_by(-1);
            return UiAction::None;
        }
        if code == input::PAGE_DOWN {
            self.move_by(page);
            return UiAction::None;
        }
        if code == input::PAGE_UP || ((mods & input::CTRL) != 0 && code == 'u') {
            self.move_by(-page);
            return UiAction::None;
        }
        if code == input::HOME {
            self.cursor = 0;
            self.clamp_scroll();
            return UiAction::None;
        }
        if code == input::END || code == 'G' {
            let tot = self.total_rows();
            if tot > 0 {
                self.cursor = tot - 1;
                self.clamp_scroll();
            }
            return UiAction::None;
        }
        if code == input::ENTER || code == 'l' || code == input::RIGHT {
            return self.open_selected(tree);
        }
        if code == input::BACKSPACE || code == 'h' || code == input::LEFT {
            return self.step_up_dir(tree);
        }
        if code == 's' {
            self.set_sort(tree, SortKey::Size, SortOrder::Desc);
        } else if code == 'A' {
            self.set_sort(tree, SortKey::Apparent, SortOrder::Desc);
        } else if code == 'n' {
            self.set_sort(tree, SortKey::Name, SortOrder::Asc);
        } else if code == 'C' {
            self.set_sort(tree, SortKey::Count, SortOrder::Desc);
        } else if code == 'a' {
            self.apparent = !self.apparent;
            self.sort_key = if self.apparent {
                SortKey::Apparent
            } else {
                SortKey::Size
            };
            self.refresh(tree);
        } else if code == 'g' {
            self.bar_mode = cycle_bar_mode(self.bar_mode);
        } else if code == 't' {
            self.dirs_first = !self.dirs_first;
            self.refresh(tree);
        } else if code == '/' {
            self.modal = Modal::Filter;
        } else if code == '?' {
            self.modal = Modal::Help;
        } else if code == 'r' {
            if self.imported {
                self.status = "imported snapshot: rescan disabled".to_string();
            } else {
                return UiAction::Rescan;
            }
        } else if code == 'd' {
            if self.read_only {
                self.status = "read-only mode: delete disabled".to_string();
            } else if !self.can_confirm_delete() {
                self.status = format!(
                    "delete refused: the terminal is too small to show the confirmation (need {CONFIRM_MIN_COLS}x{CONFIRM_MIN_ROWS})"
                );
            } else if let Some(target) = self.selected_node() {
                self.modal = Modal::ConfirmDelete { target };
            }
        } else if code == input::ESCAPE {
            if self.filter.is_empty() {
                return UiAction::Quit;
            }
            self.filter = String::new();
            self.refresh(tree);
        }
        UiAction::None
    }
}
