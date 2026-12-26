//! `hbat`: a `cat` clone with syntax highlighting, git change marks, line ranges and a pager.
mod ansi;
mod buf;
mod cli;
mod detect;
mod input;
mod lex;
mod lut;
mod render;
mod sink;
mod theme;
mod types;
mod width;

use buf::Buf;
use cli::{Action, Config, env_str};
use input::{Reader, Wait, error_text};
use render::{Selection, can_passthrough, render_bytes};
use sink::{Sink, SinkErr};
use std::fs::File;
use std::io::{self, IsTerminal, Write};
use std::os::fd::AsFd;
use std::process::ExitCode;
use types::*;

/// Smaller files are read; mapping them would cost more than the copy.
const MMAP_MIN_LEN: u64 = 65_536;

macro_rules! report {
    ($($arg:tt)*) => {
        // Nothing useful is left to do when standard error fails.
        let _ = writeln!(io::stderr(), "[hbat error]: {}", format_args!($($arg)*));
    };
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    ExitCode::from(match cli::parse(&args) {
        Err(message) => {
            report!("{message}");
            2
        }
        Ok(Action::Help(text)) => print_text(&text),
        Ok(Action::Version) => print_text(&format!("hbat {}\n", cli::VERSION)),
        Ok(Action::ListLanguages) => print_text(&detect::format_language_list()),
        Ok(Action::ListThemes) => {
            let names: Vec<&str> = theme::THEMES.iter().map(|t| t.name).collect();
            print_text(&(names.join("\n") + "\n"))
        }
        Ok(Action::Run(cfg)) => run(&cfg),
    })
}

fn print_text(text: &str) -> u8 {
    // Not through `io::stdout`, which hides a descriptor that cannot be written.
    let result = if input::fd_is_closed(1) {
        Err(io::Error::from_raw_os_error(libc::EBADF))
    } else {
        io::stdout()
            .as_fd()
            .try_clone_to_owned()
            .and_then(|fd| File::from(fd).write_all(text.as_bytes()))
    };
    match result {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => {
            report!("<stdout>: {}", error_text(&e));
            1
        }
        _ => 0,
    }
}

/// `auto` honors `NO_COLOR`, `FORCE_COLOR`, `CLICOLOR_FORCE`, `CLICOLOR` and `TERM`.
fn color_enabled(when: When, stdout_tty: bool) -> bool {
    let forces = |name| env_str(name).is_some_and(|v| !v.is_empty() && v != "0");
    match when {
        When::Always => true,
        When::Never => false,
        When::Auto if env_str("NO_COLOR").is_some_and(|v| !v.is_empty()) => false,
        When::Auto if forces("FORCE_COLOR") || forces("CLICOLOR_FORCE") => true,
        When::Auto => {
            stdout_tty
                && env_str("CLICOLOR").as_deref() != Some("0")
                && env_str("TERM").as_deref() != Some("dumb")
        }
    }
}

fn color_depth(stdout_tty: bool) -> ColorDepth {
    let has = |v: &str, words: &[&str]| words.iter().any(|w| v.contains(w));
    let full = &["truecolor", "24bit"];
    let term = env_str("TERM").unwrap_or_default();
    if has(&env_str("COLORTERM").unwrap_or_default(), full) {
        ColorDepth::TrueColor
    } else if term == "dumb" {
        ColorDepth::Ansi16
    } else if has(&term, full) {
        ColorDepth::TrueColor
    } else if term.contains("256color") || term.is_empty() && !stdout_tty {
        ColorDepth::Ansi256
    } else {
        ColorDepth::TrueColor
    }
}

/// The width of whichever standard descriptor is a terminal, then `COLUMNS`, then 80.
fn terminal_width(cfg: &Config) -> usize {
    use rustix::termios::tcgetwinsize;
    let cols = |size: rustix::io::Result<rustix::termios::Winsize>| {
        size.ok().map(|s| usize::from(s.ws_col)).filter(|w| *w > 0)
    };
    let width = cfg.terminal_width.unwrap_or_else(|| {
        let base = cols(tcgetwinsize(io::stdout()))
            .or_else(|| cols(tcgetwinsize(io::stderr())))
            .or_else(|| cols(tcgetwinsize(io::stdin())))
            .or_else(|| env_str("COLUMNS")?.parse().ok().filter(|w| *w > 0))
            .unwrap_or(80);
        base.saturating_add_signed(cfg.terminal_width_delta)
    });
    width.clamp(1, MAX_TERMINAL_WIDTH)
}

fn wants_pager(cfg: &Config, stdout_tty: bool, stdin_closed: bool) -> bool {
    let wanted = match cfg.paging {
        When::Always => true,
        When::Never => false,
        When::Auto => stdout_tty && cfg.plain_count < 2,
    };
    // A pager and an input that both read the terminal would compete for its keys.
    let reads_terminal = || {
        let stdin_tty = !stdin_closed && io::stdin().is_terminal();
        cfg.inputs.iter().any(|i| {
            if i.is_stdin {
                stdin_tty
            } else {
                stdin_tty && input::fd_alias(&i.name) == Some(0) || input::is_tty_path(&i.os_path)
            }
        })
    };
    wanted && !sink::pager_is_blank(cfg.pager.as_deref()) && !reads_terminal()
}

/// How one input ended.
enum Outcome {
    /// Finished; `true` when it printed something through the renderer.
    Done(bool),
    /// Could not be read; the run continues with the next input.
    Failed,
    /// The reader or the pager went away: stop quietly.
    Stop,
    /// Output failed: stop with an error.
    SinkFailed,
}

/// State shared by all inputs of a run.
struct Run<'a> {
    cfg: &'a Config,
    sink: Sink,
    forced_lang: Option<Lang>,
    out: Buf,
    spans: Vec<TokenSpan>,
}

fn run(cfg: &Config) -> u8 {
    let stdin_closed = input::fd_is_closed(0);
    // Look before any internal descriptor can reuse a closed number.
    let closed: Vec<bool> = cfg
        .inputs
        .iter()
        .map(|i| match input::fd_alias(&i.name) {
            _ if i.is_stdin => stdin_closed,
            Some(fd) => input::fd_is_closed(fd),
            None => false,
        })
        .collect();
    let stdout_tty = !input::fd_is_closed(1) && io::stdout().is_terminal();
    let term_width = terminal_width(cfg);
    let color_enabled = color_enabled(cfg.color, stdout_tty);
    let depth = color_depth(stdout_tty);
    let Some(theme) = theme::resolve_theme(cfg.theme.as_deref()) else {
        report!("unknown theme '{}'", cfg.theme.as_deref().unwrap_or(""));
        return 1;
    };
    let forced_lang = match &cfg.language {
        None => None,
        Some(name) => match detect::parse_lang_name(name) {
            None => {
                report!("unknown language '{name}'");
                return 1;
            }
            lang => lang,
        },
    };
    let deco_enabled = match cfg.decorations {
        When::Always => true,
        When::Never => false,
        When::Auto => cfg.plain_count == 0 && (stdout_tty || cfg.number),
    };
    let sgr = if color_enabled {
        theme::bake_theme_sgr(theme, depth)
    } else {
        theme::ThemeSgr::none()
    };
    sink::reset_ignored_sigchld();
    let mut r = Run {
        cfg,
        sink: Sink::stdout(input::fd_is_closed(1)),
        forced_lang,
        out: Buf::new(IO_BUF_CAP / 2),
        spans: Vec::with_capacity(256),
    };
    if wants_pager(cfg, stdout_tty, stdin_closed) {
        r.sink.want_pager(cfg.pager.clone());
    }
    let (mut failed, mut first_file) = (false, true);
    for (idx, input) in cfg.inputs.iter().enumerate() {
        let opts = RenderOpts {
            lang: Lang::Plaintext,
            color_enabled,
            color_depth: depth,
            deco_enabled,
            style: cfg.style,
            theme,
            sgr: &sgr,
            term_width,
            show_all: cfg.show_all,
            notation: cfg.notation,
            tabs: cfg.tabs,
            wrap: cfg.wrap,
            squeeze_blank: cfg.squeeze_blank,
            squeeze_limit: cfg.squeeze_limit,
            strip_ansi: cfg.strip_ansi,
            diff_only: cfg.diff_only,
            diff_context: cfg.diff_context,
            is_tty: stdout_tty,
            first_file,
            file_size: None,
        };
        let outcome = if closed[idx] {
            r.read_error(input, &io::Error::from_raw_os_error(libc::EBADF))
        } else {
            let name = match cfg.file_names.get(idx) {
                Some(name) => name,
                None if input.is_stdin => "STDIN",
                None => &input.name,
            };
            r.input(input, name, opts)
        };
        match outcome {
            Outcome::Done(printed) => first_file &= !printed,
            Outcome::Failed => failed = true,
            Outcome::Stop => break,
            Outcome::SinkFailed => {
                failed = true;
                break;
            }
        }
    }
    let closed_well = r.sink.close();
    u8::from(failed || !closed_well)
}

impl Run<'_> {
    fn read_error(&self, input: &InputSpec, e: &io::Error) -> Outcome {
        if input.is_stdin {
            report!("<stdin>: {}", error_text(e));
        } else {
            report!("'{}': {}", input.name, error_text(e));
        }
        Outcome::Failed
    }

    fn input(&mut self, input: &InputSpec, name: &str, mut opts: RenderOpts) -> Outcome {
        // A raw pipe copies the input before any language is chosen, so `--strip-ansi=auto`
        // has nothing to strip there.
        let raw = can_passthrough(&opts, &self.cfg.ranges, &self.cfg.highlight);
        let mut regular_len = 0;
        let mut reader = if input.is_stdin {
            match Reader::stdin() {
                Ok(r) => r,
                Err(e) => return self.read_error(input, &e),
            }
        } else {
            let meta = match std::fs::metadata(&input.os_path) {
                Ok(m) => m,
                Err(e) => return self.read_error(input, &e),
            };
            if meta.is_dir() {
                report!("'{}' is a directory", input.name);
                return Outcome::Failed;
            }
            opts.file_size = Some(meta.len());
            if meta.is_file() {
                regular_len = meta.len();
            }
            if regular_len >= MMAP_MIN_LEN
                && let Some(map) = map_file(input)
            {
                return if raw {
                    self.copy(input, &map).unwrap_or(Outcome::Done(false))
                } else {
                    self.render(&map, input, name, opts)
                };
            }
            match input::open(&input.os_path, &mut self.sink) {
                Wait::PagerExited => return Outcome::Stop,
                Wait::Ready(Err(e)) => return self.read_error(input, &e),
                Wait::Ready(Ok(f)) => Reader::new(f),
            }
        };
        if !input.is_stdin
            && (self.sink.pager_wanted() || self.sink.pager_running())
            && reader.is_terminal()
        {
            self.sink.disable_pager();
        }
        let mut data = Vec::with_capacity(regular_len as usize + IO_BUF_CAP);
        loop {
            match reader.read(&mut data, &mut self.sink) {
                Wait::PagerExited => return Outcome::Stop,
                Wait::Ready(Err(e)) => return self.read_error(input, &e),
                Wait::Ready(Ok(false)) => break,
                Wait::Ready(Ok(true)) if raw => {
                    if let Some(end) = self.copy(input, &data) {
                        return end;
                    }
                    data.clear();
                }
                Wait::Ready(Ok(true)) => {}
            }
        }
        if raw {
            return Outcome::Done(false);
        }
        self.render(&data, input, name, opts)
    }

    /// Write raw bytes; an outcome means the run has to stop.
    fn copy(&mut self, input: &InputSpec, data: &[u8]) -> Option<Outcome> {
        match self.sink.write(data) {
            Ok(()) => None,
            Err(SinkErr::BrokenPipe) => Some(Outcome::Stop),
            Err(SinkErr::Io) => {
                if input.is_stdin {
                    report!("<stdin>: cannot write the output");
                } else {
                    report!("'{}': cannot write the output", input.name);
                }
                Some(Outcome::SinkFailed)
            }
        }
    }

    fn render(
        &mut self,
        data: &[u8],
        input: &InputSpec,
        name: &str,
        mut opts: RenderOpts,
    ) -> Outcome {
        opts.lang = self
            .forced_lang
            .unwrap_or_else(|| detect::detect_lang(name, data));
        let wants_changes =
            !input.is_stdin && (opts.deco_enabled && opts.style.changes || opts.diff_only);
        let mut changes = Vec::new();
        if wants_changes {
            if self.sink.pager_exited() {
                return Outcome::Stop;
            }
            if let Some(path) = input.os_path.to_str() {
                changes = detect::compute_git_changes(path);
            }
        }
        let selection = Selection {
            ranges: &self.cfg.ranges,
            highlight: &self.cfg.highlight,
            changes: &changes,
        };
        self.out.clear();
        let result = render_bytes(
            data,
            name,
            &opts,
            &selection,
            &mut self.out,
            &mut self.spans,
            &mut self.sink,
        );
        match result {
            Ok(printed) => Outcome::Done(printed),
            Err(SinkErr::BrokenPipe) => Outcome::Stop,
            Err(SinkErr::Io) => {
                report!("cannot write the output");
                Outcome::SinkFailed
            }
        }
    }
}

/// Map a large regular file, or `None` to read it instead.
fn map_file(input: &InputSpec) -> Option<memmap2::Mmap> {
    let file = File::open(&input.os_path).ok()?;
    // SAFETY: the mapping is private and read-only. As in the original, truncating the file
    // while it is printed can raise SIGBUS; no reference outlives the mapping.
    unsafe { memmap2::Mmap::map(&file) }.ok()
}
