//! Blood's tests of the interactive list, one for one. Everything runs without a terminal.
use super::*;
use crate::view::blood::{order, row, sample, view};
use heme_terminal::cell::UNDERLINE;
use heme_terminal::input::KeyKind;

const TOTALS: Totals = Totals {
    cpu: 125,
    used: 1 << 30,
    total: 1 << 32,
};

fn code(code: u32, mods: u8) -> Event {
    Event::Key {
        code,
        mods,
        kind: KeyKind::Press,
        key: code,
        us_key: None,
    }
}

fn press(u: &mut Ui, keys: &str) -> Action {
    let mut last = Action::None;
    for c in keys.chars() {
        last = u.event(code(c as u32, 0));
    }
    last
}

const ENTER: &str = "\r";
const ESC: &str = "\x1b";
const BACKSPACE: &str = "\x7f";
const RIGHT: &str = "\u{e007}";

fn ui(rows: Vec<Row>) -> Ui {
    let size = (0, 12, 0, 0);
    let mut u = Session::new(view(Sort::Cpu), size, |_| Some("truecolor".into())).ui;
    u.cols = 80;
    u.pal = DARK;
    u.home = String::new();
    u.set_rows(rows, TOTALS, Some([52, 120, 300]));
    u
}

fn resize(u: &mut Ui, cols: usize, height: usize) {
    (u.cols, u.height) = (cols, height);
    u.follow();
}

fn painted(u: &Ui, cols: usize, rows: usize) -> Grid {
    let mut g = Grid::new(cols, rows);
    u.paint(&mut g);
    g
}

fn all(g: &Grid) -> String {
    (0..g.rows).map(|y| g.row_text(y)).collect()
}

fn cursor_pid(u: &Ui) -> Option<u32> {
    u.cursor_row().map(|r| r.p.pid)
}

fn send(pid: u32, start: Start, sig: &str) -> Action {
    let choice = SIGNALS.iter().position(|s| s.0 == sig).unwrap();
    Action::Send(pid, start, choice)
}

fn gone() -> Option<(String, bool)> {
    Some((GONE.into(), true))
}

const TOO_SMALL: &str = "window too small, nothing sent";

#[test]
fn keys_move_the_cursor_which_follows_its_pid_through_a_re_sort() {
    let mut u = ui(sample());
    assert_eq!((u.pinned, cursor_pid(&u)), (None, Some(32)));
    assert_eq!(press(&mut u, "j"), Action::None);
    assert_eq!(u.pinned, Some(31));
    press(&mut u, "s");
    assert_eq!((u.view.sort, u.pinned), (Sort::Mem, Some(31)));
    assert_eq!(cursor_pid(&u), Some(31));
    u.event(code(input::END as u32, 0));
    assert_eq!(u.cursor, 4);
    press(&mut u, "g");
    assert_eq!((u.cursor, u.pinned), (0, None));
    press(&mut u, "t");
    assert!(u.view.tree);
}

#[test]
fn an_untouched_cursor_stays_on_the_top_row_through_a_re_sort() {
    let mut u = ui(sample());
    let mut rows = sample();
    rows[4].cpu = 5000;
    u.set_rows(rows, TOTALS, None);
    assert_eq!((u.cursor, cursor_pid(&u)), (0, Some(40)));
}

#[test]
fn a_pinned_process_that_exits_hands_the_cursor_to_its_neighbour() {
    let mut u = ui(sample());
    press(&mut u, "j");
    assert_eq!(u.pinned, Some(31));
    let mut rows = sample();
    rows.swap_remove(2);
    u.set_rows(rows, TOTALS, None);
    assert_eq!(u.cursor, 1);
    assert_eq!(u.pinned, cursor_pid(&u));
}

#[test]
fn typing_a_filter_narrows_the_list_and_esc_clears_it() {
    let mut u = ui(sample());
    press(&mut u, "/");
    assert!(u.modal == Modal::Filter);
    press(&mut u, "ed");
    assert_eq!((&u.view.filter[..], u.lines.len()), ("ed", 1));
    press(&mut u, BACKSPACE);
    assert_eq!(u.view.filter, "e");
    press(&mut u, ESC);
    assert!(u.view.filter.is_empty() && u.modal == Modal::None);
    assert_eq!(u.lines.len(), 5);
}

#[test]
fn a_filter_never_takes_a_control_character() {
    let mut u = ui(sample());
    press(&mut u, "/\u{9b}\u{202e}");
    assert_eq!(u.view.filter, "");
}

#[test]
fn the_signal_box_picks_a_signal_and_sends_it_to_the_selected_pid() {
    let mut u = ui(sample());
    let start = (400, 0);
    press(&mut u, "x");
    let open = Modal::Signal {
        pid: 32,
        start,
        choice: 0,
    };
    assert!(u.modal == open);
    u.event(code(input::DOWN as u32, 0));
    assert_eq!(press(&mut u, ENTER), send(32, start, "KILL"));
    assert!(u.modal == Modal::None);
    assert_eq!(press(&mut u, "x5\r"), send(32, start, "STOP"));
    assert_eq!(press(&mut u, "x\x1b"), Action::None);
    assert!(u.modal == Modal::None);
    assert_eq!(press(&mut u, "xn"), Action::None);
    assert!(u.modal == Modal::None);
}

#[test]
fn q_esc_and_ctrl_c_quit() {
    let mut u = ui(sample());
    assert_eq!(press(&mut u, "q"), Action::Quit);
    assert_eq!(press(&mut u, ESC), Action::Quit);
    assert_eq!(u.event(code('c' as u32, CTRL)), Action::Quit);
}

#[test]
fn a_refused_signal_says_why_in_words() {
    let (text, bad) = report_signal(5, "x\x1b[2J", 0, Err(libc::EPERM));
    assert!(bad && text.contains("not permitted") && !text.contains('\x1b'));
    let sent = report_signal(5, "sleep", 1, Ok(()));
    assert_eq!(sent, ("sent KILL to 5 sleep".into(), false));
}

#[test]
fn the_frame_is_flush_column_names_first_rows_edge_to_edge_footer_last_names_escaped() {
    let mut rows = sample();
    rows.push(row(66, 1, "pwn\x1b]0;owned\x07", 0, 0, 0));
    let u = ui(rows);
    let g = painted(&u, 120, 12);
    let top = g.row_text(0);
    assert!(top.starts_with("     pid  user"), "{top}");
    assert!(top.contains("cpu ↓") && top.contains("command") && !top.contains("sort"));
    let all = all(&g);
    assert!(!all.contains(['╭', '╮', '╰', '╯', '│', '┐', '└']));
    assert_eq!(LIST_TOP, 1);
    assert!(g.row_text(1).starts_with("▍     32  alice"));
    assert!(g.row_text(1).contains("Builder --flag"));
    let foot = g.row_text(11);
    assert!(!foot.contains("load") && foot.contains("↑↓ move") && foot.ends_with("1/6 "));
    assert!(all.contains("pwn\\e]0;owned\\x07") && !all.contains('\x1b'));
}

#[test]
fn the_footer_adds_the_totals_only_where_they_fit_and_keeps_a_kept_filter_in_view() {
    let mut u = ui(sample());
    resize(&mut u, 200, 12);
    let foot = painted(&u, 200, 12).row_text(11);
    assert!(foot.contains("cpu 12.5%   mem 1.0G/4.0G   load 0.52 1.20 3.00   1/5 "));
    press(&mut u, "/b\r");
    let foot = painted(&u, 200, 12).row_text(11);
    assert!(foot.starts_with("/ b   ↑↓ move"), "{foot}");
}

#[test]
fn the_selected_row_is_tinted_edge_to_edge_with_a_marker() {
    let u = ui(sample());
    let g = painted(&u, 120, 12);
    assert_eq!(g.text_at(0, LIST_TOP), "▍");
    assert_eq!(g.style_at(119, LIST_TOP).bg, u.pal.sel);
    assert_eq!(g.style_at(119, LIST_TOP + 1).bg, None);
}

#[test]
fn no_color_paints_only_the_terminals_own_colours_the_selection_reversed() {
    let mut u = ui(sample());
    u.pal = MONO;
    let g = painted(&u, 120, 12);
    for (x, y) in (0..12).flat_map(|y| (0..120).map(move |x| (x, y))) {
        let s = g.style_at(x, y);
        assert_eq!((s.fg, s.bg), (None, None));
    }
    let attr = g.style_at(5, LIST_TOP).attr;
    assert!(attr & REVERSE != 0 && attr & UNDERLINE == 0);
}

#[test]
fn a_light_terminal_background_switches_to_the_light_palette() {
    let mut u = ui(sample());
    let heard = |light| Event::Background {
        light,
        rgb: Some(0xFFFFFF),
    };
    u.event(heard(true));
    assert_eq!(u.pal.sel, LIGHT.sel);
    u.pal = MONO;
    u.event(heard(false));
    assert!(u.pal.mono);
}

#[test]
fn the_signal_picker_sits_in_the_footer_names_its_target_and_pins_it() {
    let mut u = ui(sample());
    press(&mut u, "x");
    assert_eq!(u.pinned, Some(32));
    press(&mut u, RIGHT);
    resize(&mut u, 120, 16);
    let foot = painted(&u, 120, 16).row_text(15);
    assert!(foot.contains("signal Builder 32"), "{foot}");
    assert!(
        [" TERM ", " KILL ", " CONT "]
            .iter()
            .all(|s| foot.contains(s))
    );
    let mut rows = sample();
    rows[0].cpu = 9999;
    u.set_rows(rows, TOTALS, None);
    assert_eq!(cursor_pid(&u), Some(32));
    assert_eq!(press(&mut u, ENTER), send(32, (400, 0), "KILL"));
}

#[test]
fn a_picker_whose_process_exited_refuses_to_send_and_says_so() {
    let mut u = ui(sample());
    press(&mut u, "x");
    let mut rows = sample();
    rows.swap_remove(3);
    u.set_rows(rows, TOTALS, None);
    assert!(painted(&u, 120, 12).row_text(11).contains("signal gone 32"));
    assert_eq!(press(&mut u, ENTER), Action::None);
    assert_eq!(u.status, gone());
    assert!(u.modal == Modal::None);
}

#[test]
fn a_picker_whose_pid_now_names_a_newer_process_refuses_with_y_too() {
    let mut u = ui(sample());
    press(&mut u, "x");
    let mut rows = sample();
    rows[3].p.start = (999, 0);
    u.set_rows(rows, TOTALS, None);
    assert_eq!(press(&mut u, "y"), Action::None);
    assert_eq!(u.status, gone());
}

/// A system where every signal is refused, to tell one that was tried from one that was not.
const FAKE: Ops = Ops {
    read: |_| Err((libc::EIO, "fake")),
    start_time: |pid| match pid {
        32 => Some((400, 0)),
        33 => Some((400, 250_000)),
        _ => None,
    },
    signal: |_, _| Err(libc::EPERM),
};

#[test]
fn sending_re_reads_the_start_time_and_refuses_a_pid_that_changed_hands() {
    let try_send = |pid, start| send_checked(&FAKE, pid, start, 0, "Builder");
    let (text, bad) = try_send(32, (400, 0));
    assert!(bad && text.contains("not permitted"));
    assert_eq!(Some(try_send(32, (401, 0))), gone());
    let (text, bad) = try_send(33, (400, 250_000));
    assert!(bad && text.contains("not permitted"));
    assert_eq!(Some(try_send(33, (400, 250_001))), gone());
    assert_eq!(Some(try_send(77, (1, 0))), gone());
}

#[test]
fn the_filter_prompt_takes_the_footer() {
    let mut u = ui(sample());
    press(&mut u, "/e");
    assert!(painted(&u, 120, 12).row_text(11).starts_with("/ e▏"));
}

#[test]
fn k_hides_and_shows_kernel_threads_and_its_hint_counts_the_hidden_ones() {
    let mut rows = sample();
    rows[4].p.kernel = true;
    let mut u = ui(rows);
    assert_eq!(u.lines.len(), 4);
    let foot = painted(&u, 120, 12).row_text(11);
    assert!(foot.contains("K kernel (1 hidden)") && foot.ends_with("1/4 "));
    press(&mut u, "K");
    assert_eq!(u.lines.len(), 5);
}

/// Whether threads and age are shown, and the width of the user.
fn optional(w: usize) -> (bool, bool, usize) {
    let c = Columns::new(w);
    (c.threads.1 > 0, c.age.1 > 0, c.user.1)
}

#[test]
fn columns_give_way_as_the_window_narrows_the_command_keeping_room() {
    assert_eq!(optional(200), (true, true, 10));
    assert_eq!(optional(95), (false, true, 8));
    assert_eq!(optional(80), (false, false, 8));
    let mut u = ui(sample());
    for w in [80, 100, 124, 150, 240] {
        resize(&mut u, w, 12);
        assert!(painted(&u, w, 12).row_text(LIST_TOP).contains("Builder"));
    }
}

fn parts(args: &[&str]) -> (String, String) {
    split_command(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

fn pair(a: &str, b: &str) -> (String, String) {
    (a.into(), b.into())
}

#[test]
fn a_command_splits_into_a_dim_directory_a_bright_name_and_dim_arguments() {
    assert_eq!(split_program("/usr/bin/nvim"), pair("/usr/bin/", "nvim"));
    assert_eq!(split_program("nvim"), pair("", "nvim"));
    let title = "sshd: alice [priv]";
    assert_eq!(split_program(title), pair("", title));
    assert_eq!(
        split_program("/tmp/x\x1b[2J/evil"),
        pair("/tmp/x\\e[2J/", "evil")
    );
    let chrome = "/opt/chrome/chrome";
    assert_eq!(
        parts(&["/opt/chrome/chrome --type=renderer --x"]),
        pair(chrome, "--type=renderer --x")
    );
    assert_eq!(parts(&[title]), pair(title, ""));
    let dir = "/System/Applications/Utilities/Activity Monitor.app/Contents/MacOS/";
    let app = format!("{dir}Activity Monitor");
    assert_eq!(parts(&[&app]), pair(&app, ""));
    assert_eq!(split_program(&app), pair(dir, "Activity Monitor"));
    let title = "sshd: /usr/bin/sshd";
    assert_eq!(split_program(title), pair("", title));
    assert_eq!(parts(&["sleep", "30\n"]), pair("sleep", "30\\n"));
    assert_eq!(short_dir("/usr/bin/", 18), "/usr/bin/");
    let deep = "/home/alice/.bun/install/global/node_modules/bin/";
    assert_eq!(short_dir(deep, 18), "/home/…/bin/");
    let home = "/home/alice";
    let config = "/home/alice/.config/opencode-x64/";
    assert_eq!(tilde(config, home), "~/.config/opencode-x64/");
    let deep = tilde("/home/alice/.config/ai.opencode/cli/0.0.0-1365-x64/", home);
    assert_eq!(short_dir(&deep, 24), "~/…/0.0.0-1365-x64/");
    let long = "/a/very-long-directory-name-here/";
    assert_eq!(short_dir(long, 12), "/a/ver…here/");
    assert_eq!(tilde("/home/other/bin/", home), "~other/bin/");
    assert_eq!(tilde("/home/aliceter/bin/", home), "~aliceter/bin/");
    assert_eq!(tilde("/usr/bin/", home), "/usr/bin/");
}

#[test]
fn paint_handles_narrow_widths_40_to_43_and_degenerate_sizes() {
    let mut base = ui(sample());
    let mut by_name = ui(sample());
    by_name.view.sort = Sort::Name;
    // The view keeps its own height, so painting has to check the grid's as well.
    (by_name.height, by_name.show_detail) = (24, true);
    by_name.rearrange();
    let mut filtering = ui(sample());
    filtering.modal = Modal::Filter;
    filtering.view.filter = "very-long-filter-text-exceeding-narrow-window".into();
    let mut signaling = ui(sample());
    signaling.modal = Modal::Signal {
        pid: 32,
        start: (400, 0),
        choice: 0,
    };
    let mut empty = ui(vec![]);
    empty.view.filter = "abcdefghijklmnopqrstuvwxyz0123456789extra".into();
    for w in [0, 1, 20, 39, 40, 41, 42, 43, 44, 45, 80] {
        for h in [0, 1, 7, 8, 10, 20] {
            resize(&mut base, w, h);
            for u in [&base, &by_name, &filtering, &signaling, &empty] {
                painted(u, w, h);
            }
        }
    }
    for w in [40, 41, 42, 43] {
        resize(&mut base, w, 10);
        let g = painted(&base, w, 10);
        assert!(g.row_text(0).starts_with("     pid"));
        assert!(g.row_text(LIST_TOP).contains("32"));
    }
    let small = painted(&base, 39, 10).row_text(0);
    assert!(small.contains("hpm needs a bigger window"));
}

#[test]
fn detail_pane_shows_cwd_exe_sockets_files_escapes_hazards_and_handles_inaccessible_fds() {
    let mut u = ui(sample());
    resize(&mut u, 120, 24);
    assert_eq!(u.detail_wanted(), None);
    press(&mut u, ENTER);
    assert!(u.detail_visible());
    assert_eq!(u.detail_wanted(), Some(32));
    let detail = Detail {
        cwd: Some("/srv/app\x1b[31m".into()),
        exe: Some("/bin/app".into()),
        fds: Some(5),
        listening: vec![Socket {
            proto: "tcp",
            addr: "127.0.0.1:8080".into(),
        }],
        files: vec!["/var/log/a.log".into()],
    };
    u.detail = Some((32, detail));
    assert_eq!(u.detail_wanted(), None);
    let text = all(&painted(&u, 120, 24));
    for s in [
        "/srv/app\\e[31m",
        "/bin/app",
        "tcp 127.0.0.1:8080",
        "5 open",
        "/var/log/a.log",
    ] {
        assert!(text.contains(s), "{s}");
    }
    assert!(!text.contains('\x1b'));
    u.detail = Some((32, Detail::default()));
    let text = all(&painted(&u, 120, 24));
    assert!(text.contains("not visible to this user"));
}

fn session(vars: &[(&str, &str)], size: (u16, u16, u16, u16)) -> Session {
    let find = |k: &str| vars.iter().find(|v| v.0 == k).map(|v| v.1.to_owned());
    Session::new(view(Sort::Cpu), size, find)
}

fn size(cols: usize, rows: usize) -> Event {
    Event::Resize {
        cols,
        rows,
        width: 0,
        height: 0,
        inband: false,
    }
}

#[test]
fn a_session_keeps_no_color_routes_events_fetches_details_and_survives_a_failed_reading() {
    // Blood's four options are fixed here: the alternate screen, the mouse, the Kitty keyboard, and
    // the questions to the terminal.
    let turns_on = |b: &[u8]| heme_terminal::host::ENTER.iter().any(|e| e.0 == b);
    assert!(turns_on(b"\x1b[?1049h") && turns_on(b"\x1b[?1003h") && turns_on(b"\x1b[?1006h"));
    assert!(heme_terminal::host::PROBES.ends_with(b"\x1b[?u\x1b[c"));

    // NO_COLOR wins over every later answer of the terminal.
    let vars = [
        ("NO_COLOR", "1"),
        ("COLORTERM", "truecolor"),
        ("HOME", "/home/alice"),
    ];
    let mut s = session(&vars, (80, 24, 0, 0));
    let mono = |s: &Session| s.ui.pal.mono && s.rt.caps.depth == Depth::Mono;
    assert!(mono(&s));
    assert_eq!(s.ui.home, "/home/alice");
    let mut due = 1_000_000;
    let light = Event::Background {
        light: true,
        rgb: Some(0xFFFFFF),
    };
    for e in [Event::TrueColor, light] {
        assert!(!s.step(e, 100, &mut due, &FAKE));
    }
    assert!(mono(&s));

    let vars = [("TERM", "xterm-256color"), ("COLORTERM", "truecolor")];
    let mut s = session(&vars, (80, 24, 0, 0));
    assert!(!s.ui.pal.mono && s.rt.modes.kitty != 0);
    s.ui.set_rows(sample(), TOTALS, None);
    let mut due = 999;
    for e in s.rt.decode(b"\x1b[?2026;2$y", false, 10) {
        assert!(!s.step(e, 10, &mut due, &FAKE));
    }
    assert!(s.rt.is_synchronized());
    let off = Event::Mode {
        mode: 2026,
        value: 4,
    };
    assert!(!s.step(off, 11, &mut due, &FAKE));
    assert!(!s.rt.is_synchronized());
    assert!(!s.step(size(42, 15), 12, &mut due, &FAKE));
    assert_eq!((s.rt.grid.cols, s.rt.grid.rows, s.ui.height), (42, 15, 15));
    assert!(s.dirty);
    s.paint();
    assert!(!s.rt.frame().is_empty());

    let mut key = |s: &mut Session, c: char, now| s.step(code(c as u32, 0), now, &mut due, &FAKE);
    assert!(!key(&mut s, 'j', 13));
    assert_eq!(cursor_pid(&s.ui), Some(31));
    let mut other = 0;
    assert!(!s.step(size(100, 24), 14, &mut other, &FAKE));
    assert!(!key(&mut s, '\r', 15));
    s.ui.fill_detail(|pid| Detail {
        cwd: Some(format!("/proc-cwd/{pid}")),
        ..Detail::default()
    });
    let (pid, d) = s.ui.detail.clone().unwrap();
    assert_eq!((pid, d.cwd.as_deref()), (31, Some("/proc-cwd/31")));

    // A signal is reported, and the next reading comes early.
    assert!(!key(&mut s, 'k', 16) && !key(&mut s, 'x', 17) && !key(&mut s, '\r', 500));
    assert_eq!(due, 500 + GAP);
    assert!(s.ui.status.is_some());

    let empty = Reading {
        procs: vec![],
        taken: std::time::Instant::now(),
        now: 2000,
        ncpu: 1,
        mem_total: 1024,
        mem_available: Some(512),
        load: None,
    };
    let mut prev = empty.clone();
    s.ui.refresh(&mut prev, Ok(empty), &mut Users::of(&[]));
    assert!(s.ui.detail.is_none());
    s.ui.refresh(&mut prev, Err((libc::EIO, "fake")), &mut Users::of(&[]));
    assert_eq!(s.ui.status, Some(("read failed: fake".into(), true)));
    assert!(s.step(code('q' as u32, 0), 501, &mut other, &FAKE));

    // The first reading comes before the terminal is opened.
    let (code, message) = crate::run_tui(view(Sort::Cpu), 1500, &FAKE).unwrap_err();
    assert_eq!(code, 1);
    assert!(message.starts_with("hpm: fake:"), "{message}");
}

#[test]
fn a_40_column_signal_footer_keeps_the_chosen_signal_and_pid_visible_across_every_signal() {
    let ascii = "very-long-worker-process-name-exceeding-sixty-characters-total-012345";
    let cjk = "日本語プロセス名前テスト長いアプリケーション識別子名前テスト長い名前データ";
    let start = (400, 120_000);
    let long = |pid, name, start| {
        let mut r = row(pid, 1, name, 500, 1000, 400);
        r.p.start = start;
        ui(vec![r])
    };
    let mut u = long(123_456, ascii, start);
    resize(&mut u, 40, 12);
    for (i, (name, _)) in SIGNALS.iter().enumerate() {
        press(&mut u, &format!("x{}", RIGHT.repeat(i)));
        let g = painted(&u, 40, 12);
        let foot = g.row_text(11);
        assert!(foot.starts_with(&format!(" {name} ")), "{foot}");
        assert!(["123456", "y/n", "…"].iter().all(|s| foot.contains(s)));
        assert!(width(&foot) <= 40);
        assert!(g.style_at(1, 11).attr & BOLD != 0);
        assert_eq!(press(&mut u, ENTER), send(123_456, start, name));
    }

    let mut u = long(u32::MAX, cjk, start);
    resize(&mut u, 40, 12);
    press(&mut u, "x");
    for (name, _) in SIGNALS {
        let foot = painted(&u, 40, 12).row_text(11);
        assert!(foot.starts_with(&format!(" {name} ")), "{foot}");
        assert!(["4294967295", "y/n", "…"].iter().all(|s| foot.contains(s)));
        assert!(width(&foot) <= 40);
        press(&mut u, RIGHT);
    }

    for w in [45, 55, 65] {
        let mut u = long(123_456, ascii, (400, 0));
        resize(&mut u, w, 12);
        press(&mut u, "x6");
        let foot = painted(&u, w, 12).row_text(11);
        assert!(foot.contains(" CONT ") && foot.contains("123456"), "{foot}");
        assert!(width(&foot) <= w);
        assert_eq!(press(&mut u, "y"), send(123_456, (400, 0), "CONT"));
    }
}

#[test]
fn signal_confirmation_is_refused_when_the_window_cannot_show_signal_and_target() {
    assert!(signal_layout(10, 0, 12345, 1).is_none());
    assert!(signal_layout(20, 0, 12345, 1).is_some());
    let small = Some((TOO_SMALL.to_owned(), true));
    let mut u = ui(sample());
    resize(&mut u, 10, 10);
    for confirm in [ENTER, "y"] {
        assert_eq!(press(&mut u, &format!("x{confirm}")), Action::None);
        assert_eq!(u.status, small);
        assert!(u.modal == Modal::None);
    }
    // The window may shrink after the picker opened.
    for (w, h, confirm) in [(39, 10, ENTER), (40, 7, "y")] {
        resize(&mut u, 80, 24);
        press(&mut u, "x");
        resize(&mut u, w, h);
        assert_eq!(press(&mut u, confirm), Action::None);
        assert_eq!(u.status, small);
    }

    let mut s = session(&[], (80, 24, 0, 0));
    s.ui.set_rows(sample(), TOTALS, None);
    let mut due = 999;
    let never = Ops {
        read: FAKE.read,
        start_time: |_| panic!("the system was asked"),
        signal: |_, _| panic!("a signal was sent"),
    };
    let x = code('x' as u32, 0);
    let enter = code('\r' as u32, 0);
    for (e, now) in [(x, 10), (size(10, 10), 11), (enter, 12)] {
        assert!(!s.step(e, now, &mut due, &never));
    }
    assert_eq!((s.ui.cols, s.ui.height), (10, 10));
    assert_eq!(s.ui.status, small);
}

#[test]
fn a_picker_refuses_a_pid_reused_within_the_same_second_and_sorts_start_by_microsecond() {
    let mut u = ui(sample());
    let with_start = |usec| {
        let mut rows = sample();
        rows[3].p.start = (400, usec);
        rows
    };
    u.set_rows(with_start(120_000), TOTALS, None);
    press(&mut u, "x");
    u.set_rows(with_start(130_000), TOTALS, None);
    assert!(painted(&u, 120, 12).row_text(11).contains("signal gone 32"));
    assert_eq!(press(&mut u, ENTER), Action::None);
    assert_eq!(u.status, gone());

    let mut rows = [row(10, 1, "a", 0, 0, 500), row(11, 1, "b", 0, 0, 500)];
    rows[0].p.start.1 = 100;
    rows[1].p.start.1 = 200;
    assert_eq!(order(&rows, &view(Sort::Start)), [11, 10]);
}

/// The other half of Blood's test is in `main_tests.rs`.
#[test]
fn refresh_deadlines_saturate() {
    let m = u64::MAX;
    assert_eq!(next_read(1_000, 1500), 1_500_001_000);
    assert_eq!(next_read(0, m), m);
    assert_eq!(next_read(100, m / 1_000_000 + 1), m);
    assert_eq!(next_read(m - 10, 100), m);
    assert_eq!(next_read(m, 0), m);
    assert_eq!(next_read(m, 1), m);
    let mut s = session(&[], (80, 24, 0, 0));
    s.ui.set_rows(sample(), TOTALS, None);
    let mut due = 0;
    for c in ['x', '\r'] {
        assert!(!s.step(code(c as u32, 0), m - 10, &mut due, &FAKE));
    }
    assert_eq!(due, m);
}

fn columns(w: usize) -> [Col; 9] {
    let c = Columns::new(w);
    [
        c.pid, c.user, c.cpu, c.mem, c.rss, c.threads, c.state, c.age, c.cmd,
    ]
}

fn check_bounds(w: usize) {
    let mut end = 0;
    for Col(x, width) in columns(w).into_iter().filter(|c| c.1 > 0) {
        assert!(x + width <= w, "at {w}");
        assert!(end == 0 || x == end + 2, "at {w}");
        end = x + width;
    }
}

#[test]
fn narrow_columns_stay_within_width_keep_the_command_from_40_to_73_and_preserve_74_and_more() {
    for w in [0, 1, 5, 10, 20, 30, 39] {
        check_bounds(w);
        let mut u = ui(sample());
        resize(&mut u, w, 12);
        let mut g = painted(&u, w, 12);
        assert!((0..12).all(|y| width(&g.row_text(y)) <= w));
        g.clear();
        u.paint_list(&mut g);
        assert!([0, LIST_TOP].iter().all(|y| width(&g.row_text(*y)) <= w));
    }
    let at = |w: usize, i: usize| (columns(w)[i].0, columns(w)[i].1);
    let [pid, user, cpu, mem, rss, threads, state, age, cmd] = [0, 1, 2, 3, 4, 5, 6, 7, 8];
    assert_eq!((at(74, pid), at(74, user)), ((1, 7), (10, 8)));
    assert_eq!(
        (at(74, cpu), at(74, mem), at(74, rss)),
        ((20, 5), (27, 5), (34, 5))
    );
    assert_eq!(
        (at(74, threads).1, at(74, state), at(74, age).1),
        (0, (41, 1), 0)
    );
    assert_eq!((at(74, cmd), at(80, cmd)), ((44, 30), (44, 36)));
    assert_eq!((at(90, age), at(90, cmd)), ((44, 6), (52, 38)));
    assert_eq!(
        (at(100, user), at(100, threads), at(100, cmd)),
        ((10, 10), (43, 4), (60, 40))
    );
    assert_eq!(optional(74), (false, false, 8));
    assert_eq!(optional(40), (false, false, 0));

    let widths = |w| (at(w, user).1, at(w, mem).1, at(w, state).1, at(w, cmd));
    assert_eq!(widths(40), (0, 0, 0, (24, 16)));
    assert_eq!(widths(54), (8, 0, 0, (34, 20)));
    assert_eq!(widths(65), (8, 5, 0, (41, 24)));

    let mut u = ui(sample());
    for w in 40..74 {
        check_bounds(w);
        assert_eq!((at(w, pid).1, at(w, cpu).1, at(w, rss).1), (7, 5, 5));
        let (x, cmd_w) = at(w, cmd);
        assert!(cmd_w >= 16 && x + cmd_w == w);
        resize(&mut u, w, 12);
        let g = painted(&u, w, 12);
        let (head, top) = (g.row_text(0), g.row_text(LIST_TOP));
        assert!(width(&head) <= w && width(&top) <= w);
        assert!(head.starts_with("     pid"));
        assert!(["cpu", "rss", "command"].iter().all(|s| head.contains(s)));
        assert!(["32", "90.0", "Builder"].iter().all(|s| top.contains(s)));
        assert_eq!(
            (g.text_at(x, 0), g.text_at(x, LIST_TOP)),
            ("c".into(), "B".into())
        );
    }
    for w in [74, 80, 120] {
        check_bounds(w);
        resize(&mut u, w, 12);
        let g = painted(&u, w, 12);
        let (head, top) = (g.row_text(0), g.row_text(LIST_TOP));
        assert!(width(&head) <= w && width(&top) <= w);
        assert!(["user", "mem%", "command"].iter().all(|s| head.contains(s)));
        assert!(top.contains("Builder --flag"));
    }

    let mut deep = row(77, 1, "my-service", 120, 4096, 500);
    deep.p.args = vec![
        "/usr/local/libexec/deep/my-service".into(),
        "--serve".into(),
    ];
    let mut u = ui(vec![deep]);
    for w in [40, 50, 60, 73] {
        resize(&mut u, w, 10);
        assert!(painted(&u, w, 10).row_text(LIST_TOP).contains("my-service"));
    }

    let mut u = ui(sample());
    u.view.sort = Sort::Mem;
    resize(&mut u, 40, 10);
    assert!(painted(&u, 40, 10).row_text(0).contains("rss ↓"));
}

#[test]
fn split_command_keeps_argv0_raw_for_single_pass_escaping_in_split_program_and_painted_rows() {
    let evil = "/tmp/x\x1b[2J/evil";
    assert_eq!(parts(&[evil]), pair(evil, ""));
    let (program, rest) = parts(&["/tmp/x\x1b[2J/evil --flag\x07"]);
    assert_eq!((&program[..], &rest[..]), (evil, "--flag\\x07"));
    assert_eq!(split_program(&program), pair("/tmp/x\\e[2J/", "evil"));
    let raw = "/tmp/a\\b\x1b[31m";
    assert_eq!(parts(&[raw, "30\n"]), pair(raw, "30\\n"));
    let mut r = row(66, 1, "evil", 10, 1000, 10);
    r.p.args = vec!["/tmp/x\x1b[2J/a\\b".into(), "--go".into()];
    let mut u = ui(vec![r]);
    resize(&mut u, 120, 12);
    let line = painted(&u, 120, 12).row_text(LIST_TOP);
    assert!(line.contains("/tmp/x\\e[2J/a\\\\b --go"), "{line}");
    assert!(!line.contains("\\\\e[2J") && !line.contains('\x1b'));
}

#[test]
fn the_filter_rejects_surrogates_private_use_and_out_of_range_codes_and_keeps_high_scalars() {
    let mut u = ui(sample());
    press(&mut u, "/");
    let up = input::UP as u32;
    for bad in [
        0, 0x1F, 0x7F, 0x80, 0x9B, 0x202E, 0xD800, 0xDFFF, 0xE000, up, F9 as u32, 0xF8FF, 0x110000,
    ] {
        u.event(code(bad, 0));
    }
    assert_eq!(u.view.filter, "");
    press(&mut u, "\u{f900}🚀");
    assert_eq!(u.view.filter, "\u{f900}🚀");
    resize(&mut u, 80, 12);
    assert!(painted(&u, 80, 12).row_text(11).contains('🚀'));
    press(&mut u, BACKSPACE);
    assert_eq!(u.view.filter, "\u{f900}");
}

#[test]
fn a_session_forwards_the_cell_size_at_startup() {
    let cell = |size| session(&[], size).rt.form().cell;
    assert_eq!(cell((80, 24, 800, 480)), (10, 20));
    assert_eq!(cell((80, 24, 0, 0)), (0, 0));
}
