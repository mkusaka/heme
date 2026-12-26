//! One run: the terminal, color, decoration and paging decisions, then each input.
use crate::buf::Buf;
use crate::cli::{self, Action, Config, Env};
use crate::input::{self, Reader, Wait, error_text};
use crate::render::{self, Selection, can_passthrough, render_bytes};
use crate::sink::{Output, Probe, Sink, SinkErr, pager_is_blank};
use crate::types::*;
use crate::{detect, theme};
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, IsTerminal, Write};
use std::os::fd::AsFd;

/// Smaller files are read; mapping them would cost more than the copy.
const MMAP_MIN_LEN: u64 = 65_536;
/// Room past a file's size, so the last short read does not grow the buffer.
const READ_HEADROOM: usize = 65_536;

/// What a run takes from the process around it. Tests supply their own.
pub struct Host {
    pub env: Box<Env>,
    pub out: Box<dyn Write>,
    pub err: Box<dyn Write>,
    pub stdout_tty: bool,
}

/// Fails every write like the closed descriptor it stands for.
struct Closed;

impl Write for Closed {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::from_raw_os_error(libc::EBADF))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Host {
    pub fn process() -> Self {
        // Not through `io::stdout`, which buffers lines and hides a descriptor that cannot be
        // written.
        let out = io::stdout().as_fd().try_clone_to_owned();
        let (out, stdout_tty): (Box<dyn Write>, _) = match out {
            Ok(fd) if !input::fd_is_closed(1) => {
                (Box::new(File::from(fd)), io::stdout().is_terminal())
            }
            _ => (Box::new(Closed), false),
        };
        Host {
            env: Box::new(|name| std::env::var(name).ok()),
            out,
            err: Box::new(io::stderr()),
            stdout_tty,
        }
    }
}

macro_rules! report {
    ($err:expr, $($arg:tt)*) => {
        // Nothing useful is left to do when standard error fails.
        let _ = writeln!($err, "[hbat error]: {}", format_args!($($arg)*));
    };
}

/// Run the command line `args`, without the program name. Returns the exit code.
pub fn exec(args: &[OsString], host: &mut Host) -> u8 {
    match cli::parse(args, &*host.env) {
        Err(message) => {
            report!(host.err, "{message}");
            2
        }
        Ok(Action::Help(text)) => print_text(host, &text),
        Ok(Action::Version) => print_text(host, &format!("hbat {}\n", cli::VERSION)),
        Ok(Action::ListLanguages) => print_text(host, &detect::format_language_list()),
        Ok(Action::ListThemes) => print_text(host, &(theme::format_theme_list() + "\n")),
        Ok(Action::Run(cfg)) => run(&cfg, host),
    }
}

fn print_text(host: &mut Host, text: &str) -> u8 {
    match host.out.write_all(text.as_bytes()) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => {
            report!(host.err, "<stdout>: {}", error_text(&e));
            1
        }
        _ => 0,
    }
}

/// `auto` honors `NO_COLOR`, `FORCE_COLOR`, `CLICOLOR_FORCE`, `CLICOLOR` and `TERM`.
fn color_enabled(when: When, stdout_tty: bool, env: &Env) -> bool {
    let forces = |name| env(name).is_some_and(|v| !v.is_empty() && v != "0");
    match when {
        When::Always => true,
        When::Never => false,
        When::Auto if env("NO_COLOR").is_some_and(|v| !v.is_empty()) => false,
        When::Auto if forces("FORCE_COLOR") || forces("CLICOLOR_FORCE") => true,
        When::Auto => {
            stdout_tty
                && env("CLICOLOR").as_deref() != Some("0")
                && env("TERM").as_deref() != Some("dumb")
        }
    }
}

pub fn detect_color_depth(stdout_tty: bool, env: &Env) -> ColorDepth {
    let has = |v: &str, words: &[&str]| words.iter().any(|w| v.contains(w));
    let full = &["truecolor", "24bit"];
    let term = env("TERM").unwrap_or_default();
    if has(&env("COLORTERM").unwrap_or_default(), full) {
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
fn terminal_width(env: &Env) -> usize {
    use rustix::termios::tcgetwinsize;
    let cols = |size: rustix::io::Result<rustix::termios::Winsize>| {
        size.ok().map(|s| usize::from(s.ws_col)).filter(|w| *w > 0)
    };
    cols(tcgetwinsize(io::stdout()))
        .or_else(|| cols(tcgetwinsize(io::stderr())))
        .or_else(|| cols(tcgetwinsize(io::stdin())))
        .or_else(|| env("COLUMNS")?.parse().ok().filter(|w| *w > 0))
        .unwrap_or(80)
}

/// `base` shifted by `delta` columns, within `0..=MAX_TERMINAL_WIDTH`.
pub fn adjust_width(base: usize, delta: isize) -> usize {
    base.saturating_add_signed(delta).min(MAX_TERMINAL_WIDTH)
}

pub fn clamp_width(width: usize) -> usize {
    width.clamp(1, MAX_TERMINAL_WIDTH)
}

/// Whether decorations are written. An explicit `--style` does not decorate a pipe; `-n`, the
/// `cat -n` alias, does. A plain run stays undecorated even on a terminal.
pub fn resolve_deco_enabled(cfg: &Config, env: &TermEnv) -> bool {
    match cfg.decorations {
        When::Always => true,
        When::Never => false,
        When::Auto => cfg.plain_count == 0 && (env.stdout_tty || cfg.number_from_cli),
    }
}

/// Whether this run pages. A blank pager outranks `--paging=always`.
pub fn should_page(cfg: &Config, env: &TermEnv) -> bool {
    !pager_is_blank(cfg.pager.as_deref())
        && match cfg.paging {
            When::Always => true,
            When::Never => false,
            When::Auto => env.stdout_tty && cfg.plain_count < 2,
        }
}

/// A pager and an input that both read the terminal would compete for its keys.
pub fn should_page_inputs(cfg: &Config, env: &TermEnv, stdin_tty: bool) -> bool {
    let reads_stdin = |i: &InputSpec| i.is_stdin || input::fd_alias(&i.path) == Some(0);
    should_page(cfg, env) && !(stdin_tty && cfg.inputs.iter().any(reads_stdin))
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
    sink: Sink<'a>,
    err: &'a mut dyn Write,
    forced_lang: Option<Lang>,
    out: Buf,
    scratch: Box<render::Dst>,
    spans: Vec<TokenSpan>,
    /// Input bytes, reused across files.
    data: Vec<u8>,
}

fn run(cfg: &Config, host: &mut Host) -> u8 {
    let stdin_closed = input::fd_is_closed(0);
    // Look before any internal descriptor can reuse a closed number.
    let closed: Vec<bool> = cfg
        .inputs
        .iter()
        .map(|i| match input::fd_alias(&i.path) {
            _ if i.is_stdin => stdin_closed,
            Some(fd) => input::fd_is_closed(fd),
            None => false,
        })
        .collect();
    let host_env = &*host.env;
    let env = TermEnv {
        stdout_tty: host.stdout_tty,
        width: terminal_width(host_env),
        color_depth: detect_color_depth(host.stdout_tty, host_env),
    };
    let term_width = clamp_width(match cfg.terminal_width {
        Some(w) => w,
        None => adjust_width(env.width, cfg.terminal_width_delta),
    });
    let color_enabled = color_enabled(cfg.color, env.stdout_tty, host_env);
    let deco_enabled = resolve_deco_enabled(cfg, &env);
    let Some(theme) = theme::resolve_theme(cfg.theme.as_deref()) else {
        report!(
            host.err,
            "unknown theme '{}'",
            cfg.theme.as_deref().unwrap_or("")
        );
        return 1;
    };
    let forced_lang = match &cfg.language {
        None => None,
        Some(name) => match detect::parse_lang_name(name) {
            None => {
                report!(host.err, "unknown language '{name}'");
                return 1;
            }
            lang => lang,
        },
    };
    let sgr = if color_enabled {
        theme::bake_theme_sgr(theme, env.color_depth)
    } else {
        theme::ThemeSgr::none()
    };
    let path = host_env("PATH").unwrap_or_default();
    let mut r = Run {
        cfg,
        sink: Sink::stdout(&mut *host.out),
        err: &mut *host.err,
        forced_lang,
        out: Buf::new(8192),
        scratch: Box::new([0; render::SCRATCH_CAP]),
        spans: Vec::with_capacity(256),
        data: Vec::new(),
    };
    let stdin_tty = !stdin_closed && io::stdin().is_terminal();
    if should_page_inputs(cfg, &env, stdin_tty)
        && !cfg
            .inputs
            .iter()
            .any(|i| !i.is_stdin && input::is_tty_path(&i.os_path))
    {
        r.sink.want_pager(cfg.pager.clone(), path);
    }
    let (mut failed, mut printed_files) = (false, 0);
    for (idx, input) in cfg.inputs.iter().enumerate() {
        let opts = RenderOpts {
            lang: Lang::Plaintext,
            color_enabled,
            color_depth: env.color_depth,
            deco_enabled,
            style: cfg.style,
            theme,
            sgr: &sgr,
            term_width,
            show_all: cfg.show_all,
            show_all_notation: cfg.show_all_notation,
            tabs: cfg.tabs,
            wrap: cfg.wrap,
            squeeze_blank: cfg.squeeze_blank,
            squeeze_limit: cfg.squeeze_limit,
            strip_ansi: cfg.strip_ansi,
            diff_only: cfg.diff_only,
            diff_context: cfg.diff_context,
            is_tty: env.stdout_tty,
            file_index: printed_files,
            file_size: None,
        };
        let outcome = if closed[idx] {
            r.read_error(input, &io::Error::from_raw_os_error(libc::EBADF))
        } else {
            let name = match cfg.file_names.get(idx) {
                Some(name) => name,
                None if input.is_stdin => "STDIN",
                None => &input.path,
            };
            r.input(input, name, opts)
        };
        match outcome {
            Outcome::Done(printed) => printed_files += usize::from(printed),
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
    fn read_error(&mut self, input: &InputSpec, e: &io::Error) -> Outcome {
        if input.is_stdin {
            report!(self.err, "<stdin>: {}", error_text(e));
        } else {
            report!(self.err, "'{}': {}", input.path, error_text(e));
        }
        Outcome::Failed
    }

    fn input(&mut self, input: &InputSpec, name: &str, mut opts: RenderOpts) -> Outcome {
        // A raw pipe copies the input before any language is chosen, so `--strip-ansi=auto`
        // has nothing to strip there.
        let raw = can_passthrough(&opts, &self.cfg.ranges, &self.cfg.highlight_lines);
        let mut regular_len = 0;
        let reader = if input.is_stdin {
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
                report!(self.err, "'{}' is a directory", input.path);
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
        let mut data = std::mem::take(&mut self.data);
        let outcome = self.input_open(input, name, opts, reader, raw, &mut data, regular_len);
        data.clear();
        self.data = data;
        outcome
    }

    #[allow(clippy::too_many_arguments)]
    fn input_open(
        &mut self,
        input: &InputSpec,
        name: &str,
        opts: RenderOpts,
        mut reader: Reader,
        raw: bool,
        data: &mut Vec<u8>,
        regular_len: u64,
    ) -> Outcome {
        data.reserve(regular_len as usize + READ_HEADROOM);
        loop {
            match reader.read(data, &mut self.sink) {
                Wait::PagerExited => return Outcome::Stop,
                Wait::Ready(Err(e)) => return self.read_error(input, &e),
                Wait::Ready(Ok(false)) => break,
                Wait::Ready(Ok(true)) if raw => {
                    if let Some(end) = self.copy(input, data) {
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
        self.render(data, input, name, opts)
    }

    /// Write raw bytes; an outcome means the run has to stop.
    fn copy(&mut self, input: &InputSpec, data: &[u8]) -> Option<Outcome> {
        if !data.is_empty() {
            self.sink.ensure_pager();
        }
        match self.sink.write(data) {
            Ok(()) => None,
            Err(SinkErr::BrokenPipe) => Some(Outcome::Stop),
            Err(SinkErr::Io | SinkErr::ProbeOverflow) => {
                if input.is_stdin {
                    report!(self.err, "<stdin>: cannot write the output");
                } else {
                    report!(self.err, "'{}': cannot write the output", input.path);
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
            highlight: &self.cfg.highlight_lines,
            changes: &changes,
        };
        self.out.clear();
        if self.sink.pager_wanted() {
            // Render into a bounded buffer first: an input that prints nothing opens no pager.
            let mut probe = Probe::default();
            let result = render_bytes(
                data,
                name,
                &opts,
                &selection,
                &mut self.out,
                &mut self.scratch,
                &mut self.spans,
                &mut probe,
            );
            if result.is_ok() {
                return match self.copy_probe(&probe.0) {
                    Err(e) => self.sink_failed(e),
                    Ok(()) => Outcome::Done(!probe.0.is_empty()),
                };
            }
            self.out.clear();
            self.sink.ensure_pager();
        }
        let result = render_bytes(
            data,
            name,
            &opts,
            &selection,
            &mut self.out,
            &mut self.scratch,
            &mut self.spans,
            &mut self.sink,
        );
        match result {
            Ok(printed) => Outcome::Done(printed),
            Err(e) => self.sink_failed(e),
        }
    }

    fn copy_probe(&mut self, bytes: &[u8]) -> Result<(), SinkErr> {
        if !bytes.is_empty() {
            self.sink.ensure_pager();
        }
        self.sink.write(bytes)
    }

    fn sink_failed(&mut self, e: SinkErr) -> Outcome {
        if e == SinkErr::BrokenPipe {
            return Outcome::Stop;
        }
        report!(self.err, "cannot write the output");
        Outcome::SinkFailed
    }
}

/// Map a large regular file, or `None` to read it instead.
fn map_file(input: &InputSpec) -> Option<memmap2::Mmap> {
    let file = File::open(&input.os_path).ok()?;
    // SAFETY: the mapping is private and read-only. As in the original, truncating the file
    // while it is printed can raise SIGBUS; no reference outlives the mapping.
    unsafe { memmap2::Mmap::map(&file) }.ok()
}
