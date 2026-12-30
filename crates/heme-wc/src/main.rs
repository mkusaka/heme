//! `apps/bwc/main.blood`.
use crate::*;

/// The release triple: the one place this build's `X.Y.Z` is stated. `--version` derives from it.
pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

/// `--version`'s line and the name `cli.parse_versioned` is told, derived so the number above is
/// the only copy.
pub const VERSION: &str = concat!("hwc ", env!("CARGO_PKG_VERSION"));

pub const HELP: &str = "usage: hwc [OPTION]... [FILE]...\nPrint newline, word, character, byte and maximum line length counts.\n  -l, --lines            count newlines\n  -w, --words            count whitespace-separated words\n  -c, --bytes            count bytes\n  -m, --chars            count UTF-8 characters\n  -L, --max-line-length  longest display line\n  -h, --help             show this help\n  -V, --version          show the version\nWith no FILE, or when FILE is `-` before `--`, read standard input.\nPass `-- -` to read a literal file named `-`. The default is -l -w -c.\nExits 0 on success, 1 on an invalid flag or an I/O error.\n";

#[derive(Clone, Copy, Debug)]
pub enum Fault {
    Help,
    Version,
    Completion(heme_cli::Shell),
    Usage,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum WriteRes {
    Ok,
    BrokenPipe,
    Err,
}

/// One resolved input operand and the lossless OS path printed beside its counts.
#[derive(Debug)]
pub struct Input {
    pub path: OsPath,
    pub stdin: bool,
}

#[derive(Debug)]
pub struct Options {
    pub want: Wants,
    pub inputs: Vec<Input>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Cli {
    pub(crate) lines: bool,
    pub(crate) words: bool,
    pub(crate) bytes: bool,
    pub(crate) chars: bool,
    pub(crate) max_line_length: bool,
}

pub(crate) fn bwc_spec() -> heme_cli::Spec {
    heme_cli::with_version(heme_cli::describe::<Cli>("hwc"), VERSION)
}

pub fn parse_raw_words(raw_words: &Vec<Bytes>) -> Result<Options, Fault> {
    let spec: heme_cli::Spec = bwc_spec();
    let mut flag_words: Vec<Str> = Vec::with_capacity(raw_words.len());
    let mut inputs: Vec<Input> = Vec::new();
    let mut after_dash: bool = false;
    let mut skip: u64 = 0;
    for rw in raw_words.iter() {
        let v = rw;
        if after_dash {
            inputs.push(Input {
                path: rt::OsPath::from_bytes(v),
                stdin: false,
            });
        } else if skip > 0 {
            skip -= 1;
            let s: Str = match bytes_to_str(v) {
                Ok(v) => v,
                Err(Malformed { .. }) => return Err(Fault::Usage),
            };
            flag_words.push(s);
        } else if rt::bytes::eq(v, b"--") {
            after_dash = true;
            flag_words.push(Str::lit("--"));
        } else if rt::bytes::eq(v, b"-") {
            inputs.push(Input {
                path: rt::OsPath::from_str("-"),
                stdin: true,
            });
        } else if v.len() > 1 && v[0] == b'-' {
            let s: Str = match bytes_to_str(v) {
                Ok(v) => v,
                Err(Malformed { .. }) => return Err(Fault::Usage),
            };
            skip = heme_cli::next_value_words_bytes(&spec, v);
            flag_words.push(s);
        } else {
            inputs.push(Input {
                path: rt::OsPath::from_bytes(v),
                stdin: false,
            });
        }
    }
    let m: heme_cli::Matches = match heme_cli::matches(spec, &flag_words) {
        Ok(v) => v,
        Err(heme_cli::Usage { kind, .. }) => {
            return Err(match kind {
                heme_cli::UsageKind::Version => Fault::Version,
                heme_cli::UsageKind::Help(_) => Fault::Help,
                heme_cli::UsageKind::Completion(shell) => Fault::Completion(shell),
                heme_cli::UsageKind::Error(_) => Fault::Usage,
            });
        }
    };
    let c: Cli = match <Cli as heme_cli::Command>::decode(&m, heme_cli::ROOT_CMD) {
        Ok(v) => v,
        Err(heme_cli::Usage { .. }) => return Err(Fault::Usage),
    };
    let any: bool = c.lines || c.words || c.bytes || c.chars || c.max_line_length;
    let want: Wants = if any {
        Wants {
            lines: c.lines,
            words: c.words,
            bytes: c.bytes,
            chars: c.chars,
            max_line: c.max_line_length,
        }
    } else {
        Wants::standard()
    };
    Ok(Options { want, inputs })
}

/// How many columns the options print.
pub fn column_count(w: Wants) -> u64 {
    let mut n: u64 = 0;
    if w.lines {
        n = n + 1;
    }
    if w.words {
        n = n + 1;
    }
    if w.chars {
        n = n + 1;
    }
    if w.bytes {
        n = n + 1;
    }
    if w.max_line {
        n = n + 1;
    }
    n
}

/// Appends `n` right-aligned in `width` ASCII spaces onto `out`.
pub(crate) fn push_padded(out: &mut Bytes, n: u64, width: u64) {
    let d: u64 = rt::text::decimal_len(n);
    if width > d {
        for _i in 0..width - d {
            rt::push_byte(out, b' ');
        }
    }
    rt::bytes::bytes_::push_u64(out, n);
}

/// GNU `wc`'s print width, which it settles from the inputs' sizes before reading any of them:
/// the digits of the regular inputs' total size, raised to seven when any input is not a regular
/// file (a pipe or a device). An input that could not be statted adds nothing, even first. A lone
/// input printing a single column is never statted at all, so its width is one.
pub fn number_width(sizeds: &Vec<Sized>) -> u64 {
    let mut minimum: u64 = 1;
    let mut total: u64 = 0;
    for &s in sizeds.iter() {
        if s.statted {
            if s.regular {
                total = sat_add(total, s.len);
            } else {
                minimum = 7;
            }
        }
    }
    let d: u64 = rt::text::decimal_len(total);
    if d < minimum { minimum } else { d }
}

/// Appends `name` as GNU `wc` renders it: raw bytes unless `name` contains a newline, in
/// which case shell-escaped single-quoted segments (`'a'$'\n''b'`) keep one file on one row.
pub(crate) fn push_wc_name(out: &mut Bytes, name: &[u8]) {
    if rt::bytes::find_byte(name, 0, name.len() as u64, b'\n') >= name.len() as u64 {
        rt::push_bytes(out, name);
        return;
    }
    rt::push_byte(out, b'\'');
    let mut in_q: bool = true;
    let mut i: u64 = 0;
    while i < name.len() as u64 {
        let b: u8 = name[i as usize];
        if b == b'\n' {
            if in_q {
                rt::push_byte(out, b'\'');
                in_q = false;
            }
            rt::push_bytes(out, "$'".as_bytes());
            while i < name.len() as u64 && name[i as usize] == b'\n' {
                rt::push_bytes(out, "\\n".as_bytes());
                i += 1;
            }
            rt::push_byte(out, b'\'');
        } else if b == b'\'' {
            if in_q {
                rt::push_byte(out, b'\'');
            }
            rt::push_bytes(out, "\\''".as_bytes());
            in_q = true;
            i += 1;
        } else {
            if !in_q {
                rt::push_byte(out, b'\'');
                in_q = true;
            }
            rt::push_byte(out, b);
            i += 1;
        }
    }
    if in_q {
        rt::push_byte(out, b'\'');
    }
}

/// Appends one `wc` line (columns in GNU's order, optional escaped `name`, and `'\n'`) onto `out`.
pub(crate) fn push_row(out: &mut Bytes, w: Wants, c: Counts, width: u64, name: &[u8]) {
    let start: u64 = out.len() as u64;
    if w.lines {
        push_padded(out, c.lines, width);
    }
    if w.words {
        if out.len() as u64 > start {
            rt::push_byte(out, b' ');
        }
        push_padded(out, c.words, width);
    }
    if w.chars {
        if out.len() as u64 > start {
            rt::push_byte(out, b' ');
        }
        push_padded(out, c.chars, width);
    }
    if w.bytes {
        if out.len() as u64 > start {
            rt::push_byte(out, b' ');
        }
        push_padded(out, c.bytes, width);
    }
    if w.max_line {
        if out.len() as u64 > start {
            rt::push_byte(out, b' ');
        }
        push_padded(out, c.max_line, width);
    }
    if !name.is_empty() {
        if out.len() as u64 > start {
            rt::push_byte(out, b' ');
        }
        push_wc_name(out, name);
    }
    rt::push_byte(out, b'\n');
}

/// Formats one `wc` line with raw non-UTF-8 `name` bytes into a `Bytes` buffer.
pub(crate) fn render_bytes(w: Wants, c: Counts, width: u64, name: &[u8]) -> Bytes {
    let mut out: Bytes = Bytes::with_capacity(name.len() + 64);
    push_row(&mut out, w, c, width, name);
    out
}

/// One `wc` line as UTF-8 `str`: the requested columns in GNU's order, then the name.
pub fn render(w: Wants, c: Counts, width: u64, name: &str) -> Str {
    let out: Bytes = render_bytes(w, c, width, name.as_bytes());
    match bytes_to_str(&out) {
        Ok(v) => v,
        Err(Malformed { .. }) => rt::text::from_utf8_lossy(&out),
    }
}

pub(crate) fn write_stdout_bytes(data: &[u8]) -> WriteRes {
    match 'try_6: {
        Ok(
            if match rt::sys::stdio::write_out_or_broken_pipe(data) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            } {
                WriteRes::Ok
            } else {
                WriteRes::BrokenPipe
            },
        )
    } {
        Ok(v) => v,
        Err(IoError { kind, .. }) => {
            rt::sys::stdio::eprintln(&rt::text(&[&"hwc: <stdout>: ", &kind]));
            WriteRes::Err
        }
    }
}

pub(crate) fn write_stdout(text: &str) -> WriteRes {
    write_stdout_bytes(text.as_bytes())
}

pub(crate) fn write_info(text: &str) -> u8 {
    if matches!(write_stdout(text), WriteRes::Err) {
        1
    } else {
        0
    }
}

/// Writes `bwc: <path>: <kind>\n` to stderr preserving raw non-UTF-8 `path` bytes; a failed write is dropped.
pub(crate) fn write_stderr_path_err(path: &[u8], kind: IoKind) {
    let mut line: Bytes = Bytes::with_capacity(path.len() + 32);
    rt::push_bytes(&mut line, "hwc: ".as_bytes());
    rt::push_bytes(&mut line, path);
    rt::push_bytes(&mut line, rt::text(&[&": ", &kind, &"\n"]).as_bytes());
    let _ = rt::sys::stdio::write_err_bytes(&line).ok();
}

pub(crate) const OUT_BUF_BYTES: u64 = 65_536;

pub(crate) const BATCH_MIN_FILES: u64 = 16;

pub(crate) const BATCH_MIN_BYTES: u64 = 524_288;

pub(crate) const BATCH_MAX_FILES: u64 = 256;

pub(crate) const BATCH_MAX_BYTES: u64 = 33_554_432;

pub(crate) const PAR_STAT_MIN_FILES: u64 = 64;

#[derive(Clone, Copy, Debug)]
pub(crate) enum FlushMode {
    Buffered,
    Now,
}

pub(crate) fn flush_out(out: &mut Bytes) -> WriteRes {
    if out.is_empty() {
        return WriteRes::Ok;
    }
    let res: WriteRes = write_stdout_bytes(out);
    out.clear();
    res
}

/// Whether raw OS `path` names a canonical POSIX descriptor alias kept as a batch barrier.
/// Non-Linux targets are gated out by `supports_file_batch` because Darwin `/dev/fd/N` shares
/// open file descriptions across alternate spellings (such as `/dev/./fd/0`) and symlinks.
pub(crate) fn is_fd_alias(path: &[u8]) -> bool {
    rt::bytes::eq(path, b"/dev/stdin")
        || rt::bytes::eq(path, b"/dev/stdout")
        || rt::bytes::eq(path, b"/dev/stderr")
        || path.starts_with(b"/dev/fd/")
        || path.starts_with(b"/proc/self/fd/")
        || path.starts_with(b"/proc/thread-self/fd/")
}

pub(crate) fn stdin_sized(stdin_mode: StdinMode) -> Sized {
    if matches!(stdin_mode, StdinMode::NativeFd) {
        probe_stdin()
    } else {
        Sized {
            statted: true,
            regular: false,
            len: 0,
            rest: 0,
        }
    }
}

/// Extends a bounded run of consecutive non-stdin regular files smaller than `STRIPE_MIN`.
/// Stdin, fd aliases, missing paths, directories, FIFOs/devices, and large files act as barriers
/// so we never race shared descriptors, block on a FIFO open, or nest striping inside a batch.
pub(crate) fn plan_file_batch(inputs: &[Input], sizeds: &[Sized], start: u64) -> (u64, u64) {
    let mut j: u64 = start;
    let mut bytes: u64 = 0;
    while j < inputs.len() as u64 && j - start < BATCH_MAX_FILES {
        if inputs[j as usize].stdin || is_fd_alias(inputs[j as usize].path.view_of()) {
            break;
        }
        let s: Sized = sizeds[j as usize];
        if !s.statted || !s.regular || s.len >= STRIPE_MIN {
            break;
        }
        if j > start && sat_add(bytes, s.len) > BATCH_MAX_BYTES {
            break;
        }
        bytes = sat_add(bytes, s.len);
        j += 1;
    }
    (j, bytes)
}

/// Emits one operand's error (if any) and row in input order, returning `(write_res, pushed_row)`.
pub(crate) fn emit_outcome(
    out_buf: &mut Bytes,
    total: &mut Counts,
    bad: &mut bool,
    inp: &Input,
    outcome: Result<Counts, IoKind>,
    err_path: &str,
    want: Wants,
    enc: Encoding,
    width: u64,
    flush_mode: FlushMode,
) -> (WriteRes, bool) {
    let pushed: bool = match outcome {
        Ok(counts) => {
            add(total, counts);
            push_row(out_buf, want, counts, width, inp.path.view_of());
            true
        }
        Err(kind) => {
            let fr: WriteRes = flush_out(out_buf);
            if !matches!(fr, WriteRes::Ok) {
                return (fr, false);
            }
            if inp.stdin {
                let label_own__;
                let label: &str = if !err_path.is_empty() {
                    err_path
                } else {
                    label_own__ = inp.path.to_str_lossy();
                    &*label_own__
                };
                rt::sys::stdio::eprintln(&rt::text(&[&"hwc: ", &label, &": ", &kind]));
            } else {
                write_stderr_path_err(inp.path.view_of(), kind);
            }
            *bad = true;
            // GNU prints a zero row when stdin or an opened directory fails at read time; a
            // missing, unreadable, or unopened path (including mode-000 dirs) prints none.
            if inp.stdin || matches!(kind, IoKind::IsDir) {
                push_row(out_buf, want, Counts::new(enc), width, inp.path.view_of());
                true
            } else {
                false
            }
        }
    };
    if pushed && (matches!(flush_mode, FlushMode::Now) || out_buf.len() as u64 >= OUT_BUF_BYTES) {
        return (flush_out(out_buf), true);
    }
    (WriteRes::Ok, pushed)
}

pub(crate) fn count_all_with(o: &Options, stdin_mode: StdinMode) -> u8 {
    let enc: Encoding = encoding();
    let n_inputs: u64 = o.inputs.len() as u64;
    let operands: u64 = if n_inputs == 0 { 1 } else { n_inputs };
    // GNU skips the pre-read stat for a lone input printing a single column; a byte-only count
    // still needs a regular file's size to answer without reading.
    let want_stats: bool = !(operands == 1 && column_count(o.want) == 1);
    let stat_files: bool = want_stats || stat_sized(o.want, enc);
    let mut bad: bool = false;
    if n_inputs == 0 {
        let stdin_size: Sized = if stat_files {
            stdin_sized(stdin_mode)
        } else {
            Sized::missing()
        };
        let mut sizeds: Vec<Sized> = Vec::with_capacity(1);
        sizeds.push(stdin_size);
        let width: u64 = if want_stats { number_width(&sizeds) } else { 1 };
        let counts: Counts = match 'try_8: {
            Ok(
                match try_native_stdin(o.want, enc, stdin_size, stat_files, stdin_mode) {
                    Some(done) => done,
                    None => match count_source(&Source::Stdin, o.want, enc, stdin_size) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    },
                },
            )
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => {
                rt::sys::stdio::eprintln(&rt::text(&[&"hwc: <stdin>: ", &kind]));
                bad = true;
                // Standard input is already open, so read errors (e.g. `< dir`, `<&-`) print a
                // zero-count row before exiting 1, matching GNU `wc`.
                Counts::new(enc)
            }
        };
        return match write_stdout(&render(o.want, counts, width, "")) {
            WriteRes::Ok | WriteRes::BrokenPipe => {
                if bad {
                    1
                } else {
                    0
                }
            }
            WriteRes::Err => 1,
        };
    }
    // Pre-stat every operand upfront (like GNU `wc`) so column width is fixed once and rows stream
    // immediately without buffering all `Row`s or hanging on later inputs after `EPIPE`.
    let is_stat_sized: bool = stat_sized(o.want, enc);
    let multi_cpu: bool = n_inputs > 2 && rt::os::cpu_count() > 1;
    let sizeds: Vec<Sized> =
        if stat_files && !is_stat_sized && multi_cpu && n_inputs >= PAR_STAT_MIN_FILES {
            rt::tasks::par_map(&o.inputs, |inp: &Input| {
                if inp.stdin {
                    stdin_sized(stdin_mode)
                } else {
                    probe_path(inp.path.view_of())
                }
            })
        } else {
            let mut out: Vec<Sized> = Vec::with_capacity(n_inputs as usize);
            for inp in o.inputs.iter() {
                let sized: Sized = if !stat_files {
                    Sized::missing()
                } else if inp.stdin {
                    stdin_sized(stdin_mode)
                } else {
                    probe_path(inp.path.view_of())
                };
                out.push(sized);
            }
            out
        };
    let width: u64 = if want_stats { number_width(&sizeds) } else { 1 };
    let mut total: Counts = Counts::new(enc);
    let mut out_buf: Bytes =
        Bytes::with_capacity((if n_inputs > 1 { OUT_BUF_BYTES } else { 128 }) as usize);
    let mut read_buf: Bytes = Bytes::new();
    let mut can_par_files: bool =
        stat_files && !is_stat_sized && multi_cpu && supports_file_batch(target_os());
    let mut pool_w: u64 = 0;
    let mut slots: Vec<FileWorkerSlot> = Vec::new();
    let mut flushed_first: bool = false;
    let mut i: u64 = 0;
    while i < n_inputs {
        if flushed_first && can_par_files {
            let (end_i, batch_bytes): (u64, u64) = plan_file_batch(&o.inputs, &sizeds, i);
            let batch_len: u64 = end_i - i;
            let worth_par: bool =
                batch_len >= 2 && (batch_len >= BATCH_MIN_FILES || batch_bytes >= BATCH_MIN_BYTES);
            if worth_par {
                if pool_w == 0 {
                    pool_w = rt::tasks::width().min(MAX_STRIPES);
                    if pool_w <= 1 {
                        can_par_files = false;
                    }
                }
                if pool_w > 1 {
                    let results = count_file_batch(
                        &(&o.inputs)[i as usize..end_i as usize],
                        o.want,
                        enc,
                        pool_w,
                        &mut slots,
                    );
                    let mut k: u64 = 0;
                    for entry in results {
                        let idx: u64 = i + k;
                        let outcome: Result<Counts, IoKind> = match entry {
                            Some(r) => r,
                            None => {
                                // Flush prior rows before a blocking retry (e.g. swapped FIFO).
                                match flush_out(&mut out_buf) {
                                    WriteRes::Ok => {}
                                    WriteRes::BrokenPipe => return if bad { 1 } else { 0 },
                                    WriteRes::Err => return 1,
                                }
                                match 'try_12: {
                                    Ok(Ok(
                                        match count_file_bytes(
                                            o.inputs[idx as usize].path.view_of(),
                                            o.want,
                                            enc,
                                            Sized::missing(),
                                            false,
                                            &mut read_buf,
                                        ) {
                                            Ok(v) => v,
                                            Err(e) => break 'try_12 Err(e),
                                        },
                                    ))
                                } {
                                    Ok(v) => v,
                                    Err(IoError { kind, .. }) => Err(kind),
                                }
                            }
                        };
                        let (wr, _pushed) = emit_outcome(
                            &mut out_buf,
                            &mut total,
                            &mut bad,
                            &o.inputs[idx as usize],
                            outcome,
                            "",
                            o.want,
                            enc,
                            width,
                            FlushMode::Buffered,
                        );
                        match wr {
                            WriteRes::Ok => {}
                            WriteRes::BrokenPipe => return if bad { 1 } else { 0 },
                            WriteRes::Err => return 1,
                        }
                        k += 1;
                    }
                    // Flush each bounded batch so a closed stdout pipe halts before the next batch.
                    match flush_out(&mut out_buf) {
                        WriteRes::Ok => {}
                        WriteRes::BrokenPipe => return if bad { 1 } else { 0 },
                        WriteRes::Err => return 1,
                    }
                    i = end_i;
                    continue;
                }
            }
        }
        let inp = &o.inputs[i as usize];
        let sized: Sized = sizeds[i as usize];
        if inp.stdin {
            match flush_out(&mut out_buf) {
                WriteRes::Ok => {}
                WriteRes::BrokenPipe => return if bad { 1 } else { 0 },
                WriteRes::Err => return 1,
            }
        }
        let mut err_path: Str = Str::new();
        let outcome: Result<Counts, IoKind> = match 'try_13: {
            let counts: Counts = if inp.stdin {
                match try_native_stdin(o.want, enc, sized, stat_files, stdin_mode) {
                    Some(done) => done,
                    None => match count_source_buf(
                        &Source::Stdin,
                        o.want,
                        enc,
                        sized,
                        stat_files,
                        &mut read_buf,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    },
                }
            } else {
                match count_file_bytes(
                    inp.path.view_of(),
                    o.want,
                    enc,
                    sized,
                    stat_files,
                    &mut read_buf,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                }
            };
            Ok(Ok(counts))
        } {
            Ok(v) => v,
            Err(IoError { kind, path }) => {
                err_path = path;
                Err(kind)
            }
        };
        let large: bool = sized.regular && sized.len >= STRIPE_MIN;
        let fm: FlushMode = if !flushed_first || large {
            FlushMode::Now
        } else {
            FlushMode::Buffered
        };
        let (wr, pushed) = emit_outcome(
            &mut out_buf,
            &mut total,
            &mut bad,
            inp,
            outcome,
            &err_path,
            o.want,
            enc,
            width,
            fm,
        );
        match wr {
            WriteRes::Ok => {}
            WriteRes::BrokenPipe => return if bad { 1 } else { 0 },
            WriteRes::Err => return 1,
        }
        if pushed {
            flushed_first = true;
        }
        i += 1;
    }
    if n_inputs > 1 {
        push_row(&mut out_buf, o.want, total, width, b"total");
    }
    match flush_out(&mut out_buf) {
        WriteRes::Ok | WriteRes::BrokenPipe => {
            if bad {
                1
            } else {
                0
            }
        }
        WriteRes::Err => 1,
    }
}

pub(crate) fn exec_raw_words_with(raw_words: &Vec<Bytes>, stdin_mode: StdinMode) -> u8 {
    match 'try_14: {
        let o: Options = match parse_raw_words(raw_words) {
            Ok(v) => v,
            Err(e) => break 'try_14 Err(e),
        };
        Ok(count_all_with(&o, stdin_mode))
    } {
        Ok(v) => v,
        Err(Fault::Help) => write_info(HELP),
        Err(Fault::Version) => write_info(&rt::text(&[&VERSION, &"\n"])),
        Err(Fault::Completion(shell)) => write_info(&heme_cli::complete(&bwc_spec(), shell)),
        Err(Fault::Usage) => {
            rt::sys::stdio::eprintln("hwc: bad command line; try `hwc --help`");
            1
        }
    }
}

pub fn main() -> u8 {
    {
        rt::sys::process::ignore_sigpipe();
        let raw_args: Vec<Bytes> = rt::os::args_bytes();
        exec_raw_words_with(&raw_args, StdinMode::NativeFd)
    }
}
