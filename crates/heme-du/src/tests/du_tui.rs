//! Interactive TUI view reducer, grid paint, async session, and TTY gating tests for `bdu`.
use super::*;
use heme_terminal::cell::REVERSE;

pub(crate) fn key_ev(ch: u32) -> Event {
    Event::Key {
        code: ch,
        mods: 0,
        kind: input::KeyKind::Press,
        key: ch,
        us_key: None,
    }
}

/// The grid as rows of text. The second half of a wide character is a blank.
pub(crate) fn grid_rows(g: &Grid) -> Vec<String> {
    (0..g.rows).map(|row| grid_row_text(g, row)).collect()
}
pub(crate) fn grid_row_text(g: &Grid, row: usize) -> String {
    g.row_text(row)
}

#[test]
fn option_a_tui_view_reducer_climbparent_imported_rescan_guard_and_zero_attr_reverse_truecolor_grid_paint()
 {
    assert_eq!(
        normalize_abs_path("/Users/demo", "code/./project/.."),
        "/Users/demo/code"
    );
    assert_eq!(
        climb_parent_path("/Users/demo/code", "/"),
        Some(("/Users/demo".to_string(), "code".to_string()))
    );
    assert_eq!(
        climb_parent_path("/Users", "/"),
        Some(("/".to_string(), "Users".to_string()))
    );
    assert!(climb_parent_path("/", "/").is_none());
    let mut t = Tree::new("/Users/demo", "/Users/demo", 0, 4096, 4096, 0);
    let mut nb = Vec::new();
    let mut es: Vec<RawEntry> = Vec::new();
    es.push(mk_entry(
        &mut nb,
        "alpha",
        EntryKind::Dir,
        4096,
        4096,
        0,
        1,
        1,
    ));
    es.push(mk_entry(
        &mut nb,
        "big.log",
        EntryKind::File,
        16384,
        15000,
        0,
        2,
        1,
    ));
    es.push(mk_entry(
        &mut nb,
        "tiny.txt",
        EntryKind::File,
        4096,
        12,
        0,
        3,
        1,
    ));
    let _ = apply_span_dirs(&mut t, zero_own(0), &es, &nb, ROOT_ID);
    let mut st = BrowserState::new(BrowserOpts {
        apparent: false,
        si: false,
        read_only: false,
        imported: false,
    });
    st.refresh(&t);
    // Live non-root directory has `/..` at row 0 and starts cursor on row 1 ("alpha")
    assert!(
        st.has_parent_row
            && st.rows.len() == 3
            && st.cursor == 1
            && t.name_of(st.rows[0]) == "alpha"
    );
    let _ = st.on_event(&t, &key_ev('j' as u32));
    assert_eq!(st.cursor, 2);
    let _ = st.on_event(&t, &key_ev('k' as u32));
    assert_eq!(st.cursor, 1);
    let _ = st.on_event(&t, &key_ev(input::ENTER as u32));
    assert!(st.cur_dir != ROOT_ID && st.has_parent_row);
    let _ = st.on_event(&t, &key_ev('h' as u32));
    assert!(st.cur_dir == ROOT_ID && st.cursor == 1);
    // Climbing above starting root via 'h' or Enter on `/..` emits UiAction.ClimbParent!
    assert!(matches!(
        st.on_event(&t, &key_ev('h' as u32)),
        UiAction::ClimbParent
    ));
    let _ = st.on_event(&t, &key_ev('k' as u32));
    assert_eq!(st.cursor, 0);
    assert!(matches!(
        st.on_event(&t, &key_ev(input::ENTER as u32)),
        UiAction::ClimbParent
    ));
    // Re-anchoring via pending_anchor_name selects "big.log"
    st.pending_anchor_name = "big.log".to_string();
    st.refresh(&t);
    assert_eq!(st.selected_node(), find_child(&t, ROOT_ID, "big.log"));
    let _ = st.on_event(&t, &key_ev('g' as u32));
    assert!(matches!(st.bar_mode, BarMode::Bar));
    let _ = st.on_event(&t, &key_ev('a' as u32));
    assert!(st.apparent);
    let _ = st.on_event(&t, &key_ev('n' as u32));
    assert!(matches!(st.sort_key, SortKey::Name));
    let _ = st.on_event(&t, &key_ev('/' as u32));
    let _ = st.on_event(&t, &key_ev('b' as u32));
    let _ = st.on_event(&t, &key_ev('i' as u32));
    assert!(st.rows.len() == 1 && t.name_of(st.rows[0]) == "big.log");
    let _ = st.on_event(&t, &key_ev(input::ESCAPE as u32));
    assert_eq!(st.rows.len(), 3);
    // Ensure cursor is on an actual entry (not `/..`) before testing delete
    st.cursor = 1;
    let _ = st.on_event(&t, &key_ev('d' as u32));
    assert!(matches!(st.modal, Modal::ConfirmDelete { .. }));
    let mut grid = Grid::new(80, 24);
    let mut scratch = Vec::with_capacity(256);
    let stats = ScanStats {
        files: 2,
        symlinks: 0,
        dirs: 1,
        errors: 0,
        excluded: 0,
        elapsed_ms: 1,
        done: true,
    };
    paint_browser(&mut grid, &t, &st, &stats, &mut scratch);
    // Verify zero ATTR_REVERSE anywhere in Option A truecolor frame + #161922 header + ▍ accent
    for row in 0..24 {
        for x in 0..80 {
            assert_eq!(grid.style_at(x, row).attr & REVERSE, 0);
        }
    }
    assert_eq!(grid.style_at(0, 0).bg, Some(0x161922));
    assert_eq!(grid.text_at(0, 3), "▍");
    assert_eq!(grid.style_at(0, 3).bg, Some(0x1F2937));
    assert!(
        matches!(st.on_event(&t, &key_ev('n' as u32)), UiAction::None)
            && matches!(st.modal, Modal::None)
    );
    let _ = st.on_event(&t, &key_ev('d' as u32));
    assert!(matches!(
        st.on_event(&t, &key_ev('y' as u32)),
        UiAction::Delete { .. }
    ));
    st.read_only = true;
    let _ = st.on_event(&t, &key_ev('d' as u32));
    assert!(matches!(st.modal, Modal::None) && st.status.contains("read-only"));
    let _ = st.on_event(&t, &key_ev('?' as u32));
    assert!(matches!(st.modal, Modal::Help));
    grid.clear();
    paint_browser(&mut grid, &t, &st, &stats, &mut scratch);
    let _ = st.on_event(&t, &key_ev(input::ESCAPE as u32));
    assert!(matches!(
        st.on_event(&t, &key_ev('r' as u32)),
        UiAction::Rescan
    ));
    // Audit B6: imported snapshot disables Rescan ('r') and climbing above snapshot root!
    let mut st_imp = BrowserState::new(BrowserOpts {
        apparent: false,
        si: false,
        read_only: true,
        imported: true,
    });
    st_imp.refresh(&t);
    assert!(!st_imp.has_parent_row);
    assert!(matches!(
        st_imp.on_event(&t, &key_ev('h' as u32)),
        UiAction::None
    ));
    assert!(matches!(
        st_imp.on_event(&t, &key_ev('r' as u32)),
        UiAction::None
    ));
    assert_eq!(st_imp.status, "imported snapshot: rescan disabled");
    assert!(matches!(
        st.on_event(&t, &key_ev('q' as u32)),
        UiAction::Quit
    ));
}

/// A scripted key: armed once any painted row contains `after` (at once when empty), then sent
/// `delay_ns` later.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FakeKey {
    pub(crate) after: String,
    pub(crate) delay_ns: usize,
    pub(crate) bytes: String,
}

/// What a `FakeTui` saw, readable after the session consumed the port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FakeLog {
    pub(crate) first_frame_ns: usize,
    pub(crate) scanning_frame_ns: usize,
    pub(crate) slow_ns: usize,
    pub(crate) slow_row: String,
    pub(crate) key_ns: usize,
    pub(crate) abandon_ns: usize,
    pub(crate) frames: usize,
    pub(crate) rows: Vec<String>,
}

/// A scripted in-memory terminal: real monotonic time, keys sent on cue, every painted grid read
/// back as text rows.
#[derive()]
pub(crate) struct FakeTui {
    pub(crate) t0: usize,
    pub(crate) cols: usize,
    pub(crate) keys: Vec<FakeKey>,
    pub(crate) next_key: usize,
    pub(crate) armed_ns: usize,
    pub(crate) slow_needle: String,
    pub(crate) log: Arc<sync::Mutex<FakeLog>>,
    pub(crate) nap: sync::WaitFlag,
}

pub(crate) const FAKE_CLOSE_CODE: i32 = 0;

pub(crate) const FAKE_ABANDON_CODE: i32 = 77;

pub(crate) fn rows_find(rows: &[String], needle: &str) -> Option<usize> {
    (0..rows.len()).find(|&i| rows[i].contains(needle))
}

impl FakeTui {
    /// The next scripted bytes: how many, 0 for a timeout, or -1 at the end.
    fn next_input(&mut self, deadline: usize, dest: &mut [u8]) -> i64 {
        loop {
            let now = now_ns();
            if self.next_key < self.keys.len() {
                if self.armed_ns == 0 && self.keys[self.next_key].after.is_empty() {
                    self.armed_ns = now + self.keys[self.next_key].delay_ns;
                }
                if self.armed_ns != 0 && now >= self.armed_ns {
                    let k: String = self.keys[self.next_key].bytes.clone();
                    dest[..k.len()].copy_from_slice(k.as_bytes());
                    self.next_key += 1;
                    self.armed_ns = 0;
                    let at = now - self.t0;
                    self.log.with(|l: &mut FakeLog| {
                        l.key_ns = at;
                    });
                    return k.len() as i64;
                }
            } else if deadline == 0 {
                return -1;
            }
            if deadline != 0 && now >= deadline {
                return 0;
            }
            let mut until = now + 2_000_000;
            if deadline != 0 && deadline < until {
                until = deadline;
            }
            if self.armed_ns != 0 && self.armed_ns < until {
                until = self.armed_ns;
            }
            let _ = self
                .nap
                .wait_timeout(if until > now { until - now } else { 1 });
        }
    }
}

impl TuiPort for FakeTui {
    fn live(&self) -> bool {
        self.cols > 0
    }
    fn size(&self) -> (usize, usize) {
        (self.cols, 24)
    }
    fn read(&mut self, deadline: usize, dest: &mut [u8]) -> (i64, bool) {
        (self.next_input(deadline, dest), false)
    }
    fn write(&mut self, frame: &[u8]) -> bool {
        self.cols > 0 && !frame.is_empty()
    }
    fn frame(&mut self, g: &Grid, now_ns: usize) {
        let rows = grid_rows(g);
        if self.armed_ns == 0 && self.next_key < self.keys.len() {
            let after: String = self.keys[self.next_key].after.clone();
            if !after.is_empty() && rows_find(&rows, &after).is_some() {
                self.armed_ns = now_ns + self.keys[self.next_key].delay_ns;
            }
        }
        let at = now_ns - self.t0;
        let slow_at: Option<usize> = if !self.slow_needle.is_empty() {
            rows_find(&rows, &self.slow_needle)
        } else {
            None
        };
        let scan_at: Option<usize> = rows_find(&rows, "● scanning");
        self.log.with(|l: &mut FakeLog| {
            l.frames += 1;
            if l.first_frame_ns == 0 {
                l.first_frame_ns = at;
            }
            if l.scanning_frame_ns == 0 && scan_at.is_some() {
                l.scanning_frame_ns = at;
            }
            if l.slow_ns == 0
                && let Some(i) = slow_at
                && rows[i].contains("slow: ")
            {
                l.slow_ns = at;
                l.slow_row = rows[i].clone();
            }
            l.rows = rows.clone();
        });
    }
    fn close(&mut self) -> i32 {
        FAKE_CLOSE_CODE
    }
    fn abandon(&mut self) -> i32 {
        let at = now_ns() - self.t0;
        self.log.with(|l: &mut FakeLog| l.abandon_ns = at);
        FAKE_ABANDON_CODE
    }
}

pub(crate) fn fake_log() -> Arc<sync::Mutex<FakeLog>> {
    Arc::new(sync::Mutex::new(FakeLog {
        first_frame_ns: 0,
        scanning_frame_ns: 0,
        slow_ns: 0,
        slow_row: String::new(),
        key_ns: 0,
        abandon_ns: 0,
        frames: 0,
        rows: Vec::new(),
    }))
}

pub(crate) fn read_log(log: &Arc<sync::Mutex<FakeLog>>) -> FakeLog {
    log.with(|l: &mut FakeLog| FakeLog {
        first_frame_ns: l.first_frame_ns,
        scanning_frame_ns: l.scanning_frame_ns,
        slow_ns: l.slow_ns,
        slow_row: l.slow_row.clone(),
        key_ns: l.key_ns,
        abandon_ns: l.abandon_ns,
        frames: l.frames,
        rows: l.rows.clone(),
    })
}

/// The way from the key that quits to the exit of an abandoned scan: Blood's 20 ms, and its parts.
fn quit_stages(limits: &mut TimeLimits, seen: &FakeLog, end: &TuiEnd, t0: usize) {
    let quit_at = end.quit_ns - t0;
    limits.note("key read to pump end", quit_at - seen.key_ns);
    limits.note("cancel and 12 ms grace wait", seen.abandon_ns - quit_at);
    limits.note("abandon", end.end_ns - t0 - seen.abandon_ns);
    limits.at_most("quit to exit", end.end_ns - end.quit_ns, 20_000_000);
}

/// Runs a whole TUI session over `FakeTui` against `root`, scanning first (as `bdu` on a TTY).
pub(crate) fn run_fake_session<H: OpenHook>(
    root: &str,
    threads: usize,
    t0: usize,
    keys: Vec<FakeKey>,
    slow_needle: &str,
    log: &Arc<sync::Mutex<FakeLog>>,
    st: &mut BrowserState,
    hook: &H,
) -> TuiEnd {
    let mut fake = FakeTui {
        t0,
        cols: 160,
        keys,
        next_key: 0,
        armed_ns: 0,
        slow_needle: slow_needle.to_string(),
        log: log.clone(),
        nap: sync::WaitFlag::new(),
    };
    let mut rb = Vec::with_capacity(root.len());
    rb.extend_from_slice(root.as_bytes());
    let mut opts = ScanOpts::default();
    opts.threads = threads;
    run_tui_with(
        &mut fake,
        st,
        Tree::new(root, root, 0, 0, 0, 0),
        root,
        &rb,
        "/",
        &opts,
        true,
        hook,
    )
}

pub(crate) fn tui_state() -> BrowserState {
    BrowserState::new(BrowserOpts {
        apparent: false,
        si: false,
        read_only: true,
        imported: false,
    })
}

#[test]
fn phase_2_tui_paints_its_first_frame_while_the_root_openat_is_stalled_then_lands_the_exact_tree() {
    within_time(|limits| {
        let root = fresh_dir("p2-first-frame").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/sub"));
        write_n(&format!("{root}/big.bin"), 65536).unwrap();
        write_n(&format!("{root}/small.bin"), 100).unwrap();
        write_n(&format!("{root}/sub/c.bin"), 4096).unwrap();
        let hook = DepthStallHook {
            needle: "p2-first-frame".to_string(),
            stall_ns: 600_000_000,
            max_stalls: 1,
            entered: AtomicUsize::new(0),
            release: sync::WaitFlag::new(),
        };
        let log = fake_log();
        let mut st = tui_state();
        let t0 = now_ns();
        let end = run_fake_session(
            &root,
            4,
            t0,
            vec![FakeKey {
                after: "big.bin".to_string(),
                delay_ns: 0,
                bytes: "q".to_string(),
            }],
            "",
            &log,
            &mut st,
            &hook,
        );
        let DepthStallHook { entered, .. } = hook;
        let _ = entered.into_inner();
        let seen = read_log(&log);
        let (mut gt, mut gsc) = scan_at(&root, ScanOpts::default());
        gsc.scan_all(&mut gt);
        assert!(seen.key_ns >= 600_000_000);
        assert!(end.code == FAKE_CLOSE_CODE && !end.abandoned && end.root_errno == 0);
        assert!(
            end.tree.file_count == 3
                && end.tree.dir_count == gt.dir_count
                && end.tree.nodes[0].dsize == gt.nodes[0].dsize
                && end.tree.nodes[0].asize == gt.nodes[0].asize
        );
        assert!(
            rows_find(&seen.rows, "big.bin").is_some() && rows_find(&seen.rows, "/sub").is_some()
        );
        assert!(rows_find(&seen.rows, "● scanning").is_none());
        limits.at_most("first frame", seen.first_frame_ns, 100_000_000);
        limits.at_most("scanning frame", seen.scanning_frame_ns, 100_000_000);
    });
}

#[test]
fn phase_2_a_worker_stalled_2s_shows_its_live_path_in_the_status_bar_and_q_exits_in_20_ms() {
    within_time(|limits| {
        let root = fresh_dir("p2-slow").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/w/l2/l3/deep_wedge"));
        write_n(&format!("{root}/w/l2/l3/deep_wedge/f.bin"), 64).unwrap();
        write_n(&format!("{root}/top.bin"), 64).unwrap();
        let hook = DepthStallHook {
            needle: "deep_wedge".to_string(),
            stall_ns: 2_900_000_000,
            max_stalls: 0,
            entered: AtomicUsize::new(0),
            release: sync::WaitFlag::new(),
        };
        let log = fake_log();
        let mut st = tui_state();
        let t0 = now_ns();
        let end = run_fake_session(
            &root,
            4,
            t0,
            vec![FakeKey {
                after: "slow: ".to_string(),
                delay_ns: 0,
                bytes: "q".to_string(),
            }],
            "deep_wedge",
            &log,
            &mut st,
            &hook,
        );
        let DepthStallHook { entered, .. } = hook;
        let got_entered = entered.into_inner();
        let seen = read_log(&log);
        assert_eq!(got_entered, 1);
        assert!(seen.slow_ns >= 2_000_000_000);
        assert!(seen.slow_row.contains(&format!(
            " slow: {root}/w/l2/l3/deep_wedge (2s in the kernel)"
        )));
        assert!(end.abandoned && end.code == FAKE_ABANDON_CODE);
        limits.at_most("slow path shown", seen.slow_ns, 2_400_000_000);
        limits.at_most("q taken", end.quit_ns - t0, 2_900_000_000);
        quit_stages(limits, &seen, &end, t0);
    });
}

#[test]
fn phase_2_ctrl_c_during_a_wedged_root_openat_on_j_1_restores_the_terminal_and_exits_in_20_ms() {
    within_time(|limits| {
        let root = fresh_dir("p2-ctrlc-root").unwrap();
        let _later = Defer(|| remove_all(&root));
        write_n(&format!("{root}/a.bin"), 64).unwrap();
        let hook = DepthStallHook {
            needle: "p2-ctrlc-root".to_string(),
            stall_ns: 1_500_000_000,
            max_stalls: 1,
            entered: AtomicUsize::new(0),
            release: sync::WaitFlag::new(),
        };
        let log = fake_log();
        let mut st = tui_state();
        let t0 = now_ns();
        let end = run_fake_session(
            &root,
            1,
            t0,
            vec![FakeKey {
                after: "● scanning".to_string(),
                delay_ns: 150_000_000,
                bytes: "\x03".to_string(),
            }],
            "",
            &log,
            &mut st,
            &hook,
        );
        let DepthStallHook { entered, .. } = hook;
        let _ = entered.into_inner();
        let seen = read_log(&log);
        assert!(seen.key_ns >= 150_000_000);
        assert!(end.abandoned && end.code == FAKE_ABANDON_CODE);
        limits.at_most("first frame", seen.first_frame_ns, 100_000_000);
        limits.at_most("ctrl-c sent", seen.key_ns, 400_000_000);
        limits.at_most("ctrl-c taken", end.quit_ns - t0, 1_500_000_000);
        quit_stages(limits, &seen, &end, t0);
    });
}

#[test]
fn phase_2_unstalled_scan_joins_cleanly_r_rescans_in_the_background_keeping_sort_q_closes() {
    {
        let root = fresh_dir("p2-rescan").unwrap();
        let _later = Defer(|| remove_all(&root));
        for i in 0..6 {
            make_dir_all(&format!("{root}/d{i}/e"));
            write_n(&format!("{root}/d{i}/e/f.bin"), 512 * (i + 1)).unwrap();
        }
        write_n(&format!("{root}/zeta.bin"), 9000).unwrap();
        let log = fake_log();
        let mut st = tui_state();
        let t0 = now_ns();
        let keys: Vec<FakeKey> = vec![
            FakeKey {
                after: "zeta.bin".to_string(),
                delay_ns: 0,
                bytes: "n".to_string(),
            },
            FakeKey {
                after: "name".to_string(),
                delay_ns: 0,
                bytes: "r".to_string(),
            },
            FakeKey {
                after: String::new(),
                delay_ns: 300_000_000,
                bytes: "q".to_string(),
            },
        ];
        let end = run_fake_session(&root, 4, t0, keys, "", &log, &mut st, &NoOpenHook {});
        let seen = read_log(&log);
        let (mut gt, mut gsc) = scan_at(&root, ScanOpts::default());
        gsc.scan_all(&mut gt);
        assert!(end.code == FAKE_CLOSE_CODE && !end.abandoned && end.root_errno == 0);
        assert!(
            end.tree.file_count == gt.file_count
                && end.tree.dir_count == gt.dir_count
                && end.tree.nodes[0].dsize == gt.nodes[0].dsize
        );
        assert!(
            matches!(st.sort_key, SortKey::Name)
                && st.rows.len() == 7
                && end.tree.name_of(st.rows[0]) == "d0"
        );
        assert!(
            rows_find(&seen.rows, "zeta.bin").is_some()
                && rows_find(&seen.rows, "● scanning").is_none()
        );
    };
}

#[test]
fn interactive_tui_gates_on_isatty_0_isatty_1_and_falls_back_cleanly_when_stdin_is_not_a_tty() {
    let auto_opts = parse_args(&["."]).unwrap();
    let no_tui_opts = parse_args(&["--no-tui", "."]).unwrap();
    let json_opts = parse_args(&["--json", "."]).unwrap();
    {
        let tty = |on| capture::with(|s| s.tty = on);
        {
            tty([true, true, false]);
            assert!(should_use_tui(&auto_opts));
            assert!(!should_use_tui(&no_tui_opts));
            assert!(!should_use_tui(&json_opts));
        };
        {
            tty([false, true, false]);
            assert!(!should_use_tui(&auto_opts));
        };
        {
            tty([true, false, false]);
            assert!(!should_use_tui(&auto_opts));
        };
        tty([false; 3]);
        assert!(!should_use_tui(&auto_opts));
    };
    // PTY EOF / Ctrl-D in raw mode also exits BrowserState cleanly so `script ... </dev/null` never hangs.
    let tree = Tree::new("/r", "/r", 0, 0, 0, 0);
    let mut st = tui_state();
    let mut ks = InputStream::new();
    let ev_eof = ks.decode(b"\x04\x00", 0, false).unwrap();
    assert!(matches!(st.on_event(&tree, &ev_eof), UiAction::Quit));
    let ev_nul = ks.decode(b"\x04\x00", 0, false).unwrap();
    assert!(matches!(st.on_event(&tree, &ev_nul), UiAction::Quit));
    {
        let root = fresh_dir("tty-gate").unwrap();
        let _later = Defer(|| remove_all(&root));
        write_n(&format!("{root}/alpha.bin"), 4096).unwrap();
        {
            let rc = run_words(&[&root]).unwrap();
            let out = capture::stdout_text();
            assert_eq!(rc, 0);
            assert!(out.contains("hdu:") && out.contains("alpha.bin"));
            assert!(!out.contains("\x1b[?1049h"));
        };
        capture::clear_stdout();
        {
            let rc2 = run_words(&[&root]).unwrap();
            let out2 = capture::stdout_text();
            assert_eq!(rc2, 0);
            assert!(out2.contains("hdu:") && out2.contains("alpha.bin"));
            assert!(!out2.contains("\x1b[?1049h"));
        }
    };
}

#[test]
fn audit_p0_control_bytes_stay_visible_in_the_tui_and_a_delete_nobody_can_see_is_refused() {
    {
        let mut t = Tree::new(
            "/var/tmp/very/long/path/that/leaves/room/for/one/badge",
            "root",
            0,
            0,
            0,
            0,
        );
        let mut nb = Vec::new();
        let mut es: Vec<RawEntry> = Vec::new();
        es.push(mk_entry(
            &mut nb,
            "nl\nfake.txt",
            EntryKind::File,
            9000,
            9000,
            0,
            1,
            1,
        ));
        es.push(mk_entry(
            &mut nb,
            "nlfake.txt",
            EntryKind::File,
            8000,
            8000,
            0,
            2,
            1,
        ));
        es.push(mk_entry(
            &mut nb,
            "nlfake2.txt",
            EntryKind::File,
            7000,
            7000,
            0,
            3,
            1,
        ));
        let _ = apply_span_dirs(&mut t, zero_own(0), &es, &nb, ROOT_ID);
        let mut st = BrowserState::new(BrowserOpts {
            apparent: false,
            si: false,
            read_only: true,
            imported: false,
        });
        st.refresh(&t);
        let mut grid = Grid::new(80, 24);
        let mut scratch = Vec::with_capacity(256);
        let stats = ScanStats {
            files: 3,
            symlinks: 0,
            dirs: 0,
            errors: 0,
            excluded: 0,
            elapsed_ms: 1,
            done: true,
        };
        paint_browser(&mut grid, &t, &st, &stats, &mut scratch);
        // `nl\nfake.txt` and `nlfake.txt` must never paint the same row: the newline is escaped.
        let mut fb = Vec::with_capacity(512);
        for r in 0..6 {
            fb.extend_from_slice(grid_row_text(&grid, r).as_bytes());
        }
        let frame = bytes_to_str_lossy(&fb, 0, fb.len());
        assert!(frame.contains("nl\\nfake.txt") && frame.contains("nlfake.txt"));
        // The read-only badge survives a path long enough to be clipped.
        assert!(grid_row_text(&grid, 0).contains("[read-only]"));
        // A terminal too small to paint the confirmation refuses the delete instead of asking.
        st.read_only = false;
        st.set_terminal(40, 8);
        assert!(matches!(
            st.on_event(&t, &key_ev('d' as u32)),
            UiAction::None
        ));
        assert!(matches!(st.modal, Modal::None) && st.status.contains("too small"));
        st.set_terminal(80, 24);
        let _ = st.on_event(&t, &key_ev('d' as u32));
        assert!(matches!(st.modal, Modal::ConfirmDelete { .. }));
        st.set_terminal(30, 6);
        assert!(
            matches!(st.on_event(&t, &key_ev('y' as u32)), UiAction::None)
                && st.status.contains("too small")
        );
        st.set_terminal(80, 24);
        let _ = st.on_event(&t, &key_ev('d' as u32));
        assert!(matches!(
            st.on_event(&t, &key_ev('n' as u32)),
            UiAction::None
        ));
    };
}

/// Recorded activity from a single `tui_pump` call over `ScriptedScanPort`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PumpLog {
    pub(crate) reads: usize,
    pub(crate) frames: usize,
    pub(crate) saw_zero_deadline: bool,
    pub(crate) saw_nonzero_deadline: bool,
    pub(crate) saw_scanning_banner: bool,
}

/// Two-flag handshake so `ScriptedScanPort` can ask a sibling task to call `SlowProgress.finish`
/// on a chosen read and wait until it completes, with no sleeps.
#[derive()]
pub(crate) struct FinishGate {
    pub(crate) go: sync::WaitFlag,
    pub(crate) done: sync::WaitFlag,
}

pub(crate) fn finish_on_gate(gate: &Arc<FinishGate>, prog: &SlowProgress) {
    let signaled = gate.go.wait_timeout(5_000_000_000);
    if signaled {
        prog.finish();
    }

    gate.done.notify_all();
}

/// Deterministic `TuiPort` that feeds scripted byte chunks on each `port_read` (empty string means
/// a timeout `0`; exhausted inputs return `-1` EOF) and optionally triggers `gate` on one read.
#[derive()]
pub(crate) struct ScriptedScanPort {
    pub(crate) inputs: Vec<String>,
    pub(crate) next_read: usize,
    pub(crate) finish_on_read: usize,
    pub(crate) gate: Option<Arc<FinishGate>>,
    pub(crate) log: Arc<sync::Mutex<PumpLog>>,
}

pub(crate) fn pump_log() -> Arc<sync::Mutex<PumpLog>> {
    Arc::new(sync::Mutex::new(PumpLog {
        reads: 0,
        frames: 0,
        saw_zero_deadline: false,
        saw_nonzero_deadline: false,
        saw_scanning_banner: false,
    }))
}

pub(crate) fn read_pump_log(log: &Arc<sync::Mutex<PumpLog>>) -> PumpLog {
    log.with(|l: &mut PumpLog| PumpLog {
        reads: l.reads,
        frames: l.frames,
        saw_zero_deadline: l.saw_zero_deadline,
        saw_nonzero_deadline: l.saw_nonzero_deadline,
        saw_scanning_banner: l.saw_scanning_banner,
    })
}

impl ScriptedScanPort {
    /// The next scripted bytes: how many, 0 for a timeout, or -1 at the end.
    fn next_input(&mut self, deadline: usize, dest: &mut [u8]) -> i64 {
        let idx: usize = self.next_read;
        self.next_read += 1;
        self.log.with(|l: &mut PumpLog| {
            l.reads += 1;
            if deadline == 0 {
                l.saw_zero_deadline = true;
            } else {
                l.saw_nonzero_deadline = true;
            }
        });
        if idx == self.finish_on_read
            && let Some(sg) = &self.gate
        {
            sg.go.notify_all();
            let _ = sg.done.wait_timeout(5_000_000_000);
        }
        if idx >= self.inputs.len() {
            return -1;
        }
        let chunk: String = self.inputs[idx].clone();
        dest[..chunk.len()].copy_from_slice(chunk.as_bytes());
        chunk.len() as i64
    }
}

impl TuiPort for ScriptedScanPort {
    fn live(&self) -> bool {
        let _ = self;
        true
    }
    fn size(&self) -> (usize, usize) {
        let _ = self;
        (80, 24)
    }
    fn read(&mut self, deadline: usize, dest: &mut [u8]) -> (i64, bool) {
        (self.next_input(deadline, dest), false)
    }
    fn write(&mut self, frame: &[u8]) -> bool {
        let _ = self;
        !frame.is_empty()
    }
    fn frame(&mut self, g: &Grid, now_ns: usize) {
        let _ = now_ns;
        let has_banner = rows_find(&grid_rows(g), "● scanning").is_some();
        self.log.with(|l: &mut PumpLog| {
            l.frames += 1;
            if has_banner {
                l.saw_scanning_banner = true;
            }
        });
    }
    fn close(&mut self) -> i32 {
        FAKE_CLOSE_CODE
    }
    fn abandon(&mut self) -> i32 {
        FAKE_CLOSE_CODE
    }
}

pub(crate) fn mk_scripted_port(
    inputs: Vec<String>,
    finish_on_read: usize,
    gate: Option<Arc<FinishGate>>,
    log: &Arc<sync::Mutex<PumpLog>>,
) -> ScriptedScanPort {
    ScriptedScanPort {
        inputs,
        next_read: 0,
        finish_on_read,
        gate,
        log: log.clone(),
    }
}

#[test]
fn tui_pump_returns_scandone_when_scan_finished_before_entry_stays_idle_after_and_handles_mid_pump_finish()
 {
    {
        let root = fresh_dir("tui-pump-scan-done").unwrap();
        let _later = Defer(|| remove_all(&root));
        let stale_path = join_host_path(&root, "stale.bin");
        write_n(&stale_path, 64).unwrap();
        let (mut tree, mut sc) = scan_at(&root, ScanOpts::default());
        sc.scan_all(&mut tree);
        let target = match find_child(&tree, ROOT_ID, "stale.bin") {
            Some(id) => id,
            None => ROOT_ID,
        };
        assert!(target != ROOT_ID);
        let stats = tree_stats(&tree);
        let mut ui = TuiUi::new(80, 24);
        let mut st = BrowserState::new(BrowserOpts {
            apparent: false,
            si: false,
            read_only: false,
            imported: false,
        });
        st.set_terminal(80, 24);
        st.refresh(&tree);
        assert_eq!(st.selected_node(), Some(target));
        // 1. Scan already finished before `tui_pump` starts: returns `ScanDone` immediately without
        // painting the stale tree or consuming queued delete input against it.
        let mut prog = SlowProgress::new(1, 0, SLOW_SCAN_INTERVAL_NS, true);
        prog.restart(100);
        prog.finish();
        assert!(prog.is_finished());
        let log1 = pump_log();
        let stop1 = tui_pump(
            &mut mk_scripted_port(vec!["dy".to_string(), "q".to_string()], 99, None, &log1),
            &mut ui,
            &mut st,
            &mut tree,
            &stats,
            &prog,
            &root,
            true,
        );
        let seen1 = read_pump_log(&log1);
        assert_eq!(stop1, UiStop::ScanDone);
        assert!(seen1.frames == 0 && seen1.reads == 0);
        assert!(!tree.is_deleted(target) && exists(&stale_path));
        // 2. Subsequent idle calls after consumption reuse the finished `prog` without spuriously
        // returning `ScanDone`.
        let log2 = pump_log();
        let stop2 = tui_pump(
            &mut mk_scripted_port(vec!["q".to_string()], 99, None, &log2),
            &mut ui,
            &mut st,
            &mut tree,
            &stats,
            &prog,
            &root,
            false,
        );
        let seen2 = read_pump_log(&log2);
        assert_eq!(stop2, UiStop::Quit);
        assert!(seen2.frames == 1 && seen2.reads == 1);
        assert!(
            seen2.saw_zero_deadline && !seen2.saw_nonzero_deadline && !seen2.saw_scanning_banner
        );
        let log3 = pump_log();
        let stop3 = tui_pump(
            &mut mk_scripted_port(Vec::new(), 99, None, &log3),
            &mut ui,
            &mut st,
            &mut tree,
            &stats,
            &prog,
            &root,
            false,
        );
        let seen3 = read_pump_log(&log3);
        assert!(stop3 == UiStop::Closed && seen3.reads == 1);
        // 3. Running scan stays active across idle timeouts, blocks delete against the stale tree,
        // and returns `ScanDone` once `SlowProgress.finish` runs mid-pump.
        prog.restart(200);
        let gate = Arc::new(FinishGate {
            go: sync::WaitFlag::new(),
            done: sync::WaitFlag::new(),
        });
        let log4 = pump_log();
        let stop4 = thread::scope(|scope| {
            let t = scope.spawn(|| finish_on_gate(&gate, &prog));
            let stop = tui_pump(
                &mut mk_scripted_port(
                    vec![String::new(), "dy".to_string(), String::new()],
                    2,
                    Some(gate.clone()),
                    &log4,
                ),
                &mut ui,
                &mut st,
                &mut tree,
                &stats,
                &prog,
                &root,
                true,
            );
            gate.go.notify_all();
            let _ = t.join();
            stop
        });
        let seen4 = read_pump_log(&log4);
        assert_eq!(stop4, UiStop::ScanDone);
        assert!(seen4.reads == 3 && seen4.frames >= 2);
        assert!(
            !seen4.saw_zero_deadline && seen4.saw_nonzero_deadline && seen4.saw_scanning_banner
        );
        assert_eq!(st.status, "delete waits for the scan to finish");
        assert!(!tree.is_deleted(target) && exists(&stale_path));
        // 4. Running scan that stays unfinished returns `Quit` when `q` arrives.
        prog.restart(300);
        let log5 = pump_log();
        let stop5 = tui_pump(
            &mut mk_scripted_port(vec![String::new(), "q".to_string()], 99, None, &log5),
            &mut ui,
            &mut st,
            &mut tree,
            &stats,
            &prog,
            &root,
            true,
        );
        let seen5 = read_pump_log(&log5);
        assert!(stop5 == UiStop::Quit && seen5.reads == 2);
        assert!(
            !seen5.saw_zero_deadline && seen5.saw_nonzero_deadline && seen5.saw_scanning_banner
        );
    };
}

#[test]
fn run_tui_with_consumes_pre_finished_scans_surfaces_root_errno_and_handles_pre_finished_rescan() {
    // Blood runs this test with tasks that end before their caller goes on.
    SCAN_BEFORE_PUMP.set(true);
    {
        let root = fresh_dir("tui-prefinished").unwrap();
        let _later = Defer(|| remove_all(&root));
        // Missing root: inline `Tasks.Deterministic` scan finishes before `tui_pump` starts;
        // `run_tui_with` must consume `ScanDone` and surface `ENOENT` instead of hanging empty.
        let missing = join_host_path(&root, "does-not-exist");
        let log_err = fake_log();
        let mut st_err = tui_state();
        let end_err = run_fake_session(
            &missing,
            1,
            now_ns(),
            Vec::new(),
            "",
            &log_err,
            &mut st_err,
            &NoOpenHook {},
        );
        let seen_err = read_log(&log_err);
        assert!(
            end_err.root_errno == os::ENOENT
                && end_err.code == FAKE_CLOSE_CODE
                && !end_err.abandoned
        );
        assert_eq!(seen_err.frames, 0);
        // Existing root + `r` rescan from inside a subdir: both scans finish before `tui_pump`
        // starts. Consuming the rescan's `ScanDone` resets `cur_dir` back to `ROOT_ID` and paints
        // `/a_sub` instead of staying stuck inside `a_sub` or looping `ScanDone`.
        let sub = join_host_path(&root, "a_sub");
        make_dir_all(&sub);
        write_n(&join_host_path(&sub, "inside.bin"), 1024).unwrap();
        let log_ok = fake_log();
        let mut st_ok = tui_state();
        let keys: Vec<FakeKey> = vec![
            FakeKey {
                after: "/a_sub".to_string(),
                delay_ns: 0,
                bytes: "\r".to_string(),
            },
            FakeKey {
                after: "inside.bin".to_string(),
                delay_ns: 0,
                bytes: "r".to_string(),
            },
            FakeKey {
                after: String::new(),
                delay_ns: 0,
                bytes: "q".to_string(),
            },
        ];
        let end_ok = run_fake_session(
            &root,
            1,
            now_ns(),
            keys,
            "",
            &log_ok,
            &mut st_ok,
            &NoOpenHook {},
        );
        let seen_ok = read_log(&log_ok);
        assert!(end_ok.code == FAKE_CLOSE_CODE && !end_ok.abandoned && end_ok.root_errno == 0);
        assert!(end_ok.tree.file_count == 1 && seen_ok.frames == 3);
        assert_eq!(st_ok.cur_dir, ROOT_ID);
        assert!(
            rows_find(&seen_ok.rows, "/a_sub").is_some()
                && rows_find(&seen_ok.rows, "inside.bin").is_none()
        );
        assert!(rows_find(&seen_ok.rows, "● scanning").is_none());
    };
}

/// Blocks a background scan's root open until the port has observed `ConfirmDelete` on screen.
#[derive()]
pub(crate) struct RescanGateHook {
    pub(crate) gate: Arc<FinishGate>,
}

impl OpenHook for RescanGateHook {
    fn before_open(&self, path: &[u8]) {
        let _ = path;

        let _ = self.gate.go.wait_timeout(5_000_000_000);
    }
}

/// Recorded observations across an `r` -> `d` (while scanning) -> `ScanDone` -> `y` -> `q` run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RescanModalLog {
    pub(crate) saw_confirm_scanning: bool,
    pub(crate) saw_confirm_after_swap: bool,
    pub(crate) sent_y: bool,
}

/// Deterministic `TuiPort` that triggers a rescan, opens `ConfirmDelete` while the scan is gated,
/// releases the scan once the confirmation frame paints, and sends `y` after the tree swaps.
#[derive()]
pub(crate) struct RescanModalPort {
    pub(crate) stage: u8,
    pub(crate) saw_confirm: bool,
    pub(crate) abort_ns: usize,
    pub(crate) gate: Arc<FinishGate>,
    pub(crate) log: Arc<sync::Mutex<RescanModalLog>>,
}

pub(crate) fn read_rescan_modal_log(log: &Arc<sync::Mutex<RescanModalLog>>) -> RescanModalLog {
    log.with(|l: &mut RescanModalLog| RescanModalLog {
        saw_confirm_scanning: l.saw_confirm_scanning,
        saw_confirm_after_swap: l.saw_confirm_after_swap,
        sent_y: l.sent_y,
    })
}

impl RescanModalPort {
    /// The next scripted bytes: how many, 0 for a timeout, or -1 at the end.
    fn next_input(&mut self, deadline: usize, dest: &mut [u8]) -> i64 {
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
            self.gate.go.notify_all();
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
            self.log.with(|l: &mut RescanModalLog| {
                l.sent_y = true;
            });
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
}

impl TuiPort for RescanModalPort {
    fn live(&self) -> bool {
        let _ = self;
        true
    }
    fn size(&self) -> (usize, usize) {
        let _ = self;
        (80, 24)
    }
    fn read(&mut self, deadline: usize, dest: &mut [u8]) -> (i64, bool) {
        (self.next_input(deadline, dest), false)
    }
    fn write(&mut self, frame: &[u8]) -> bool {
        let _ = self;
        !frame.is_empty()
    }
    fn frame(&mut self, g: &Grid, now_ns: usize) {
        let _ = now_ns;
        let rows = grid_rows(g);
        let has_confirm =
            rows_find(&rows, "Confirm Delete").is_some() || rows_find(&rows, "Delete '").is_some();
        let has_scanning = rows_find(&rows, "● scanning").is_some();
        if self.stage == 2 && has_confirm && has_scanning {
            self.saw_confirm = true;
            self.log.with(|l: &mut RescanModalLog| {
                l.saw_confirm_scanning = true;
            });
        }
        if self.stage >= 3 && !has_scanning && has_confirm {
            self.log.with(|l: &mut RescanModalLog| {
                l.saw_confirm_after_swap = true;
            });
        }
    }
    fn close(&mut self) -> i32 {
        self.gate.go.notify_all();
        FAKE_CLOSE_CODE
    }
    fn abandon(&mut self) -> i32 {
        self.gate.go.notify_all();
        FAKE_CLOSE_CODE
    }
}

pub(crate) fn run_scripted_scan(
    root: &str,
    keys: Vec<String>,
    st: &mut BrowserState,
    log: &Arc<sync::Mutex<PumpLog>>,
) -> TuiEnd {
    let mut rb = Vec::with_capacity(root.len());
    rb.extend_from_slice(root.as_bytes());
    let mut opts = ScanOpts::default();
    opts.threads = 1;
    let mut port = mk_scripted_port(keys, 99, None, log);
    run_tui_with(
        &mut port,
        st,
        Tree::new(root, root, 0, 0, 0, 0),
        root,
        &rb,
        "/",
        &opts,
        true,
        &NoOpenHook {},
    )
}

#[test]
fn run_tui_with_clears_confirmdelete_on_tree_swap_and_preserves_help_and_filter_modals() {
    // Blood runs this test with tasks that end before their caller goes on.
    SCAN_BEFORE_PUMP.set(true);
    {
        let root = fresh_dir("tui-modal-swap").unwrap();
        let _later = Defer(|| remove_all(&root));
        let victim_path = join_host_path(&root, "victim.bin");
        write_n(&victim_path, 64).unwrap();
        let (mut old_tree, mut old_sc) = scan_at(&root, ScanOpts::default());
        old_sc.scan_all(&mut old_tree);
        let old_id = match find_child(&old_tree, ROOT_ID, "victim.bin") {
            Some(id) => id,
            None => ROOT_ID,
        };
        assert!(old_id != ROOT_ID);
        // Replace `victim.bin` with `keep.bin` so the scanned tree reuses `old_id`.
        remove_all(&victim_path);
        let keep_path = join_host_path(&root, "keep.bin");
        write_n(&keep_path, 128).unwrap();
        // 1. Stale `ConfirmDelete` targeting `old_id` is cleared on swap, so `y` does not delete `keep.bin`.
        let mut st1 = BrowserState::new(BrowserOpts {
            apparent: false,
            si: false,
            read_only: false,
            imported: false,
        });
        st1.modal = Modal::ConfirmDelete { target: old_id };
        let log1 = pump_log();
        let end1 = run_scripted_scan(
            &root,
            vec!["y".to_string(), "q".to_string()],
            &mut st1,
            &log1,
        );
        let seen1 = read_pump_log(&log1);
        assert!(end1.code == FAKE_CLOSE_CODE && !end1.abandoned && end1.root_errno == 0);
        assert!(seen1.reads == 2 && matches!(st1.modal, Modal::None));
        assert_eq!(find_child(&end1.tree, ROOT_ID, "keep.bin"), Some(old_id));
        assert!(!end1.tree.is_deleted(old_id) && exists(&keep_path));
        // 2. Non-NodeId modals (`Help`, `Filter`) stay open across the tree swap so typing does not leak into commands.
        let mut st_help = BrowserState::new(BrowserOpts {
            apparent: false,
            si: false,
            read_only: false,
            imported: false,
        });
        st_help.modal = Modal::Help;
        let log_h = pump_log();
        let end_h = run_scripted_scan(&root, Vec::new(), &mut st_help, &log_h);
        assert!(end_h.code == FAKE_CLOSE_CODE && matches!(st_help.modal, Modal::Help));
        let mut st_flt = BrowserState::new(BrowserOpts {
            apparent: false,
            si: false,
            read_only: false,
            imported: false,
        });
        st_flt.modal = Modal::Filter;
        let log_f = pump_log();
        let end_f = run_scripted_scan(
            &root,
            vec!["d".to_string(), "y".to_string()],
            &mut st_flt,
            &log_f,
        );
        assert!(
            end_f.code == FAKE_CLOSE_CODE
                && matches!(st_flt.modal, Modal::Filter)
                && st_flt.filter == "dy"
                && exists(&keep_path)
        );
        // 3. Shrunk tree (only ROOT_ID): stale `ConfirmDelete { target: old_id }` must not index out of bounds on paint.
        remove_all(&keep_path);
        let mut st_empty = BrowserState::new(BrowserOpts {
            apparent: false,
            si: false,
            read_only: false,
            imported: false,
        });
        st_empty.modal = Modal::ConfirmDelete { target: old_id };
        let log_e = pump_log();
        let end_e = run_scripted_scan(
            &root,
            vec!["y".to_string(), "q".to_string()],
            &mut st_empty,
            &log_e,
        );
        assert!(end_e.code == FAKE_CLOSE_CODE && !end_e.abandoned && end_e.root_errno == 0);
        assert!(end_e.tree.file_count == 0 && matches!(st_empty.modal, Modal::None));
    };
}

#[test]
fn run_tui_with_clears_confirmdelete_opened_during_r_rescan_before_y_hits_reused_nodeid() {
    {
        let root = fresh_dir("tui-rescan-modal").unwrap();
        let _later = Defer(|| remove_all(&root));
        let victim_path = join_host_path(&root, "victim.bin");
        write_n(&victim_path, 64).unwrap();
        let (mut old_tree, mut old_sc) = scan_at(&root, ScanOpts::default());
        old_sc.scan_all(&mut old_tree);
        let old_id = match find_child(&old_tree, ROOT_ID, "victim.bin") {
            Some(id) => id,
            None => ROOT_ID,
        };
        assert!(old_id != ROOT_ID);
        remove_all(&victim_path);
        let keep_path = join_host_path(&root, "keep.bin");
        write_n(&keep_path, 128).unwrap();
        let gate = Arc::new(FinishGate {
            go: sync::WaitFlag::new(),
            done: sync::WaitFlag::new(),
        });
        let log = Arc::new(sync::Mutex::new(RescanModalLog {
            saw_confirm_scanning: false,
            saw_confirm_after_swap: false,
            sent_y: false,
        }));
        let mut port = RescanModalPort {
            stage: 0,
            saw_confirm: false,
            abort_ns: now_ns() + 5_000_000_000,
            gate: gate.clone(),
            log: log.clone(),
        };
        let hook = RescanGateHook { gate };
        let mut st = BrowserState::new(BrowserOpts {
            apparent: false,
            si: false,
            read_only: false,
            imported: false,
        });
        let mut rb = Vec::with_capacity(root.len());
        rb.extend_from_slice(root.as_bytes());
        let mut opts = ScanOpts::default();
        opts.threads = 1;
        let end = run_tui_with(
            &mut port, &mut st, old_tree, &root, &rb, "/", &opts, false, &hook,
        );
        let seen = read_rescan_modal_log(&log);
        assert!(end.code == FAKE_CLOSE_CODE && !end.abandoned && end.root_errno == 0);
        assert!(seen.saw_confirm_scanning && !seen.saw_confirm_after_swap && seen.sent_y);
        assert!(matches!(st.modal, Modal::None));
        assert_eq!(find_child(&end.tree, ROOT_ID, "keep.bin"), Some(old_id));
        assert!(!end.tree.is_deleted(old_id) && exists(&keep_path));
    };
}
