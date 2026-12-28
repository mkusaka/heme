//! `apps/bhash/main.blood`.
use crate::*;

/// The release triple: the one place this build's `X.Y.Z` is stated. `--version` derives from it.
pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

/// `--version`'s line passed to `cli.with_version`, derived so the number above is
/// the only copy.
pub const VERSION: &str = concat!("hhash ", env!("CARGO_PKG_VERSION"));

pub const HELP: &str = "usage: hhash [OPTION]... [FILE]...\nPrint or check BLAKE3 (default) or SHA-256 checksums.\n  -a, --algorithm NAME   blake3 (default) or sha256\n      --blake3           same as -a blake3\n      --sha256           same as -a sha256\n  -c, --check            verify the checksums listed in the FILEs (standard input when none)\n      --tag              BSD-style output: ALG (FILE) = HEX\n  -q, --quiet            print only failed checks when checking\n  -h, --help             show this help\n  -V, --version          show the version\nWith no FILE, or when FILE is -, read standard input (use -- - for a literal -).\n";

#[derive(Clone, Copy, Debug)]
pub enum Fault {
    Help,
    Version,
    Usage,
    BrokenPipe,
    StdoutIo(IoKind),
}

#[derive(Clone, Copy, Debug)]
pub enum Mode {
    Hash,
    Check,
}

#[derive(Debug)]
pub struct Options {
    pub alg: Alg,
    pub alg_explicit: bool,
    pub mode: Mode,
    pub tag: bool,
    pub quiet: bool,
    pub files: Vec<Source>,
}

pub(crate) const OUT_FLUSH: u64 = 8192;

pub fn new_out() -> StdoutWriter {
    rt::StdoutWriter::with_capacity(if rt::sys::stdio::is_tty(1) {
        0
    } else {
        OUT_FLUSH
    })
}

pub(crate) fn stdout_fault(e: &IoError) -> Fault {
    if matches!(e.kind, IoKind::BrokenPipe) {
        Fault::BrokenPipe
    } else {
        Fault::StdoutIo(e.kind)
    }
}

pub fn flush_out(o: &mut StdoutWriter) -> Result<(), Fault> {
    o.flush().map_err(|e| stdout_fault(&e))?;
    Ok(())
}

pub fn write_out_with(o: &mut StdoutWriter, mut f: impl FnMut(&mut Bytes)) -> Result<(), Fault> {
    o.write_with(&mut f).map_err(|e| stdout_fault(&e))?;
    Ok(())
}

#[derive(Debug)]
pub(crate) struct Cli {
    pub algorithm: Vec<Str>,
    pub blake3: bool,
    pub sha256: bool,
    pub check: bool,
    pub tag: bool,
    pub quiet: bool,
}

pub(crate) fn alg_of(text: &str) -> Result<Alg, Fault> {
    if text == "blake3" {
        Ok(Alg::Blake3)
    } else if text == "sha256" {
        Ok(Alg::Sha256)
    } else {
        Err(Fault::Usage)
    }
}

pub(crate) fn takes_alg_next_bytes(w: &[u8]) -> bool {
    if rt::bytes::eq(w, b"--algorithm") {
        return true;
    }
    if w.len() < 2 || w[0] != 45 || w[1] == 45 {
        return false;
    }
    for j in 1..w.len() as u64 {
        if w[j as usize] == 97 {
            return j + 1 == w.len() as u64;
        }
    }
    false
}

pub fn bytes_from_slice(s: &[u8]) -> Bytes {
    let mut out: Bytes = Bytes::with_capacity(s.len());
    rt::push_bytes(&mut out, s);
    out
}

/// Display label for `src`: `-` for stdin, `./-` for a literal `-` file so `-c` reads the file
/// instead of stdin, and the exact raw path bytes otherwise.
pub(crate) fn source_label(src: &Source) -> Bytes {
    match src {
        Source::Stdin => bytes_from_slice(b"-"),
        Source::File(path) => {
            let pv = path;
            if rt::bytes::eq(pv, b"-") {
                bytes_from_slice(b"./-")
            } else {
                bytes_from_slice(pv)
            }
        }
    }
}

pub fn write_stdout_bytes(bytes: &[u8]) -> Result<(), Fault> {
    rt::sys::stdio::write_out(bytes).map_err(|e| stdout_fault(&e))?;
    Ok(())
}

pub fn emit_stderr_line(msg: &mut Bytes) {
    let wrote: bool = match 'try_2: {
        let s: Str = match bytes_to_str(msg) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        rt::sys::stdio::eprintln(&s);
        Ok(true)
    } {
        Ok(v) => v,
        Err(Malformed { .. }) => false,
    };
    if !wrote {
        rt::push_byte(msg, 10);
        rt::os::write_stderr(msg);
    }
}

pub fn report_io_err(path: &[u8], kind: IoKind) {
    let mut msg: Bytes = Bytes::with_capacity(path.len() + 32);
    rt::push_bytes(&mut msg, "hhash: ".as_bytes());
    push_display_path_bytes(&mut msg, path);
    rt::push_bytes(&mut msg, rt::text(&[&": ", &kind]).as_bytes());
    emit_stderr_line(&mut msg);
}

/// Splits raw OS arguments into UTF-8 flag words (decoded by `cli.Command`) and exact raw-byte
/// positional sources so `-` before `--` reads stdin, `-- -` reads the literal file `-`, and
/// non-UTF-8 paths never undergo lossy `U+FFFD` aliasing.
pub fn parse_raw_words(raw_words: &Vec<Bytes>) -> Result<Options, Fault> {
    let mut flags: Vec<Str> = Vec::new();
    let mut files: Vec<Source> = Vec::new();
    let mut literal: bool = false;
    let mut need_alg: bool = false;
    for i in 0..raw_words.len() as u64 {
        let w = &raw_words[i as usize];
        {
            let ws = w;
            if need_alg {
                let s: Str = match bytes_to_str(ws) {
                    Ok(v) => v,
                    Err(Malformed { .. }) => return Err(Fault::Usage),
                };
                flags.push(s);
                need_alg = false;
            } else if literal {
                files.push(Source::File(bytes_from_slice(ws)));
            } else if rt::bytes::eq(ws, b"--") {
                literal = true;
            } else if rt::bytes::eq(ws, b"-") {
                files.push(Source::Stdin);
            } else if ws.len() > 1 && ws[0] == 45 {
                let s: Str = match bytes_to_str(ws) {
                    Ok(v) => v,
                    Err(Malformed { .. }) => return Err(Fault::Usage),
                };
                flags.push(s);
                need_alg = takes_alg_next_bytes(ws);
            } else {
                files.push(Source::File(bytes_from_slice(ws)));
            }
        }
    }
    let m: heme_cli::Matches = match heme_cli::matches(
        heme_cli::with_version(heme_cli::describe::<Cli>("hhash"), VERSION),
        &flags,
    ) {
        Ok(v) => v,
        Err(heme_cli::Usage { kind, .. }) => {
            return Err(match kind {
                heme_cli::UsageKind::Version => Fault::Version,
                heme_cli::UsageKind::Help(_) | heme_cli::UsageKind::Completion(_) => Fault::Help,
                heme_cli::UsageKind::Error(_) => Fault::Usage,
            });
        }
    };
    let mut c: Cli = match <Cli as heme_cli::Command>::decode(&m, heme_cli::ROOT_CMD) {
        Ok(v) => v,
        Err(heme_cli::Usage { .. }) => return Err(Fault::Usage),
    };
    for name in c.algorithm.iter() {
        let _ = alg_of(name)?;
    }
    let (alg, alg_explicit) = match heme_cli::last_of(
        &m,
        heme_cli::ROOT_CMD,
        &vec![
            Str::lit("algorithm"),
            Str::lit("blake3"),
            Str::lit("sha256"),
        ],
    ) {
        Some(value) => (
            if value == "sha256" {
                Alg::Sha256
            } else if value == "blake3" {
                Alg::Blake3
            } else {
                alg_of(&c.algorithm.pop().unwrap_or_default())?
            },
            true,
        ),
        None => (Alg::Blake3, false),
    };
    Ok(Options {
        alg,
        alg_explicit,
        mode: if c.check { Mode::Check } else { Mode::Hash },
        tag: c.tag,
        quiet: c.quiet,
        files,
    })
}

pub fn alg_name(alg: Alg) -> Str {
    if matches!(alg, Alg::Blake3) {
        Str::lit("BLAKE3")
    } else {
        Str::lit("SHA256")
    }
}

/// Whether GNU's leading-backslash escape is needed for raw path bytes `name`: a path holding a
/// backslash, newline, or carriage return starts its line with `\\` and escapes them as `\\\\`,
/// `\\n`, and `\\r`.
pub fn needs_escape_bytes(name: &[u8]) -> bool {
    for i in 0..name.len() as u64 {
        let c: u8 = name[i as usize];
        if c == b'\\' || c == b'\n' || c == b'\r' {
            return true;
        }
    }
    false
}

/// Appends `name` with `\\`, `\n`, and `\r` escaped into `out`, copying plain runs verbatim
/// (preserving arbitrary non-UTF-8 bytes).
pub fn push_escaped_bytes(out: &mut Bytes, name: &[u8]) {
    let mut start: u64 = 0;
    for i in 0..name.len() as u64 {
        let c: u8 = name[i as usize];
        if c == b'\\' || c == b'\n' || c == b'\r' {
            if i > start {
                rt::push_bytes(out, &name[start as usize..i as usize]);
            }
            rt::push_byte(out, 92);
            rt::push_byte(
                out,
                if c == b'\\' {
                    92
                } else if c == b'\n' {
                    110
                } else {
                    114
                },
            );
            start = i + 1;
        }
    }
    if start < name.len() as u64 {
        rt::push_bytes(out, &name[start as usize..name.len()]);
    }
}

/// Appends `path` formatted the way GNU `sha256sum -c` prints verdict paths.
pub fn push_display_path_bytes(out: &mut Bytes, path: &[u8]) {
    if needs_escape_bytes(path) {
        rt::push_byte(out, 92);
        push_escaped_bytes(out, path);
    } else {
        rt::push_bytes(out, path);
    }
}

/// Decodes GNU record escapes (`\\`, `\n`, `\r`) into cleared `out`; returns `false` on
/// unknown escapes or trailing lone backslashes, matching GNU `sha256sum -c`.
pub(crate) fn unescape_into(name: &[u8], out: &mut Bytes) -> bool {
    out.clear();
    let mut start: u64 = 0;
    let mut i: u64 = 0;
    while i < name.len() as u64 {
        if name[i as usize] == 92 {
            if i + 1 >= name.len() as u64 {
                return false;
            }
            if i > start {
                rt::push_bytes(out, &name[start as usize..i as usize]);
            }
            let d: u8 = name[(i + 1) as usize];
            if d == 92 {
                rt::push_byte(out, 92);
            } else if d == 110 {
                rt::push_byte(out, 10);
            } else if d == 114 {
                rt::push_byte(out, 13);
            } else {
                return false;
            }
            i = i + 2;
            start = i;
        } else {
            i = i + 1;
        }
    }
    if start < name.len() as u64 {
        rt::push_bytes(out, &name[start as usize..name.len()]);
    }
    true
}

pub(crate) fn unescape_bytes(name: &[u8]) -> Option<Bytes> {
    let mut out: Bytes = Bytes::with_capacity(name.len());
    if unescape_into(name, &mut out) {
        Some(out)
    } else {
        None
    }
}

/// One digest as 64 lowercase hex digits formatted on the stack via `std.enc.hex_digit_lower`
/// (zero heap allocation per file).
pub(crate) fn push_hex_32(out: &mut Bytes, d: [u8; 32]) {
    let mut hex: [u8; 64] = [0u8; 64];
    for i in 0..32u64 {
        let b: u64 = d[i as usize] as u64;
        hex[(i * 2) as usize] = rt::enc::hex_digit_lower(b >> 4u64);
        hex[(i * 2 + 1) as usize] = rt::enc::hex_digit_lower(b);
    }
    rt::push_bytes(out, &hex);
}

/// Appends one digest in GNU's shape (or BSD's `ALG (FILE) =` with `--tag`), preserving raw bytes.
pub(crate) fn emit(
    out: &mut StdoutWriter,
    o: &Options,
    name: &[u8],
    d: [u8; 32],
) -> Result<(), Fault> {
    write_out_with(out, |b: &mut Bytes| {
        let escaped: bool = needs_escape_bytes(name);
        if escaped {
            rt::push_byte(b, 92);
        }
        if o.tag {
            rt::push_bytes(b, alg_name(o.alg).as_bytes());
            rt::push_bytes(b, " (".as_bytes());
            if escaped {
                push_escaped_bytes(b, name);
            } else {
                rt::push_bytes(b, name);
            }
            rt::push_bytes(b, ") = ".as_bytes());
            push_hex_32(b, d);
            rt::push_byte(b, 10);
        } else {
            push_hex_32(b, d);
            rt::push_bytes(b, "  ".as_bytes());
            if escaped {
                push_escaped_bytes(b, name);
            } else {
                rt::push_bytes(b, name);
            }
            rt::push_byte(b, 10);
        }
    })
}

pub(crate) const HASH_OUT_FLUSH: u64 = 65536;

pub(crate) const PAR_FILES_MIN: u64 = 32;

#[derive(Clone, Copy, Debug)]
pub(crate) enum HashOutcome {
    Ok([u8; 32]),
    Err(IoKind),
    NonReg,
}

pub(crate) fn report_or_emit(
    out: &mut StdoutWriter,
    o: &Options,
    label: &[u8],
    res: HashOutcome,
) -> Result<bool, Fault> {
    match res {
        HashOutcome::Ok(digest) => {
            emit(out, o, label, digest)?;
            Ok(false)
        }
        HashOutcome::Err(kind) => {
            flush_out(out)?;
            report_io_err(label, kind);
            Ok(true)
        }
        HashOutcome::NonReg => Ok(false),
    }
}

pub(crate) fn hash_one_seq(
    base: &DirFd,
    o: &Options,
    src: &Source,
    cfg: RunCfg,
    probe: bool,
    buf: &mut Bytes,
    out: &mut StdoutWriter,
) -> Result<bool, Fault> {
    match src {
        Source::Stdin => report_or_emit(
            out,
            o,
            b"-",
            match 'try_9: {
                Ok(HashOutcome::Ok(match digest_stdin_fast(o.alg, buf, cfg) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }))
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => HashOutcome::Err(kind),
            },
        ),
        Source::File(path) => {
            let pv = path;
            let lv: &[u8] = if rt::bytes::eq(pv, b"-") {
                &b"./-"[..]
            } else {
                pv
            };
            report_or_emit(
                out,
                o,
                lv,
                match 'try_10: {
                    Ok(HashOutcome::Ok(
                        match digest_file_fast(base, pv, o.alg, buf, probe, cfg) {
                            Ok(v) => v,
                            Err(e) => break 'try_10 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => HashOutcome::Err(kind),
                },
            )
        }
    }
}

pub(crate) fn hash_all(base: &DirFd, o: &Options, cfg: RunCfg) -> Result<u8, Fault> {
    let mut bad: bool = false;
    let mut out: StdoutWriter = rt::StdoutWriter::with_capacity(if rt::sys::stdio::is_tty(1) {
        0
    } else {
        HASH_OUT_FLUSH
    });
    let n: u64 = o.files.len() as u64;
    let mut buf: Bytes = Bytes::with_capacity((if n > 1 { 4096 } else { READ_CHUNK }) as usize);
    let mut tail: u64 = 0;
    if n >= PAR_FILES_MIN {
        let cpus: u64 = par_cpus(cfg);
        if cpus >= 2 {
            let raw_dir: i32 = base.borrow_dir().raw_fd();
            let alg: Alg = o.alg;
            let seq: RunCfg = RunCfg {
                native_stdin: false,
                parallel: false,
            };
            let files = &o.files[..];
            let mut reg: Vec<u8> = vec![0; n as usize];
            let mut i: u64 = 0;
            while i < n {
                while i < n
                    && !matches!(&files[i as usize], Source::File(path) if is_par_reg_file(base, path))
                {
                    flush_out(&mut out)?;
                    if hash_one_seq(base, o, &o.files[i as usize], cfg, true, &mut buf, &mut out)? {
                        bad = true;
                    }
                    i += 1;
                }
                let rem: u64 = n - i;
                if rem < PAR_FILES_MIN {
                    break;
                }
                let base_i: u64 = i;
                let win: u64 = if base_i == 0 { rem } else { rem.min(4096) };
                reg.truncate(win as usize);
                let c_len: u64 = ((win + cpus - 1) / cpus).max(1);
                rt::tasks::par_for_chunks_mut::<u8>(&mut reg, c_len, |ci, slot| {
                    let dfd: DirFd = rt::DirFd::from_raw(raw_dir);
                    {
                        for k in 0..slot.len() as u64 {
                            slot[k as usize] = if let Source::File(path) =
                                &files[(base_i + ci * c_len + k) as usize]
                                && is_par_reg_file(&dfd, path)
                            {
                                1
                            } else {
                                0
                            };
                        }
                    }
                    {
                        let _ = rt::DirFd::into_raw(dfd);
                    }
                });
                let mut off: u64 = 0;
                while off < win && reg[off as usize] != 0 {
                    off += 1;
                }
                let run: u64 = base_i + off;
                if off >= PAR_FILES_MIN {
                    let chunk_len: u64 = ((off + cpus - 1) / cpus).max(1);
                    let mut results: Vec<HashOutcome> =
                        vec![HashOutcome::Err(IoKind::Invalid); off as usize];
                    rt::tasks::par_for_chunks_mut::<HashOutcome>(
                        &mut results,
                        chunk_len,
                        |ci, slot| {
                            let start: u64 = base_i + ci * chunk_len;
                            let mut wbuf: Bytes = Bytes::with_capacity(4096);
                            let dfd: DirFd = rt::DirFd::from_raw(raw_dir);
                            {
                                for k in 0..slot.len() as u64 {
                                    if let Source::File(path) = &files[(start + k) as usize] {
                                        slot[k as usize] = match 'try_18: {
                                            Ok(
                                                match match digest_posix_reg_only(
                                                    &dfd, path, alg, &mut wbuf, seq,
                                                ) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'try_18 Err(e),
                                                } {
                                                    Some(digest) => HashOutcome::Ok(digest),
                                                    None => HashOutcome::NonReg,
                                                },
                                            )
                                        } {
                                            Ok(v) => v,
                                            Err(IoError { kind, .. }) => HashOutcome::Err(kind),
                                        };
                                    }
                                }
                            }
                            {
                                let _ = rt::DirFd::into_raw(dfd);
                            }
                        },
                    );
                    for k in 0..off {
                        if matches!(results[k as usize], HashOutcome::NonReg) {
                            flush_out(&mut out)?;
                            if hash_one_seq(
                                base,
                                o,
                                &o.files[(base_i + k) as usize],
                                cfg,
                                true,
                                &mut buf,
                                &mut out,
                            )? {
                                bad = true;
                            }
                        } else if let Source::File(path) = &o.files[(base_i + k) as usize]
                            && report_or_emit(&mut out, o, path, results[k as usize])?
                        {
                            bad = true;
                        }
                    }
                } else {
                    for j in base_i..run {
                        if hash_one_seq(
                            base,
                            o,
                            &o.files[j as usize],
                            cfg,
                            true,
                            &mut buf,
                            &mut out,
                        )? {
                            bad = true;
                        }
                    }
                }
                if off < win {
                    flush_out(&mut out)?;
                    if hash_one_seq(
                        base,
                        o,
                        &o.files[run as usize],
                        cfg,
                        true,
                        &mut buf,
                        &mut out,
                    )? {
                        bad = true;
                    }
                    i = run + 1;
                } else {
                    i = run;
                }
            }
            tail = i;
        }
    }
    if n == 0 {
        bad = hash_one_seq(base, o, &Source::Stdin, cfg, false, &mut buf, &mut out)?;
    } else {
        for j in tail..n {
            if tail > 0
                && !out.is_empty()
                && !matches!(&o.files[j as usize], Source::File(path) if is_par_reg_file(base, path))
            {
                flush_out(&mut out)?;
            }
            if hash_one_seq(
                base,
                o,
                &o.files[j as usize],
                cfg,
                n > 1,
                &mut buf,
                &mut out,
            )? {
                bad = true;
            }
        }
    }
    flush_out(&mut out)?;
    if bad { Ok(2) } else { Ok(0) }
}

pub(crate) fn run_raw_words(
    base: &DirFd,
    raw_words: &Vec<Bytes>,
    cfg: RunCfg,
) -> Result<u8, Fault> {
    let o: Options = match parse_raw_words(raw_words) {
        Ok(v) => v,
        Err(Fault::Help) => {
            write_stdout_bytes(HELP.as_bytes())?;
            return Ok(0);
        }
        Err(Fault::Version) => {
            write_stdout_bytes(rt::text(&[&VERSION, &"\n"]).as_bytes())?;
            return Ok(0);
        }
        Err(Fault::Usage) => return Err(Fault::Usage),
        Err(Fault::BrokenPipe) => return Err(Fault::BrokenPipe),
        Err(Fault::StdoutIo(kind)) => return Err(Fault::StdoutIo(kind)),
    };
    match o.mode {
        Mode::Hash => hash_all(base, &o, cfg),
        Mode::Check => check_lists(base, &o, cfg),
    }
}

pub(crate) fn exec_raw_words_cfg(base: &DirFd, raw_words: &Vec<Bytes>, cfg: RunCfg) -> u8 {
    match run_raw_words(base, raw_words, cfg) {
        Ok(v) => v,
        Err(Fault::BrokenPipe) => 0,
        Err(Fault::StdoutIo(kind)) => {
            rt::sys::stdio::eprintln(&rt::text(&[&"hhash: <stdout>: ", &kind]));
            2
        }
        Err(Fault::Usage) => {
            rt::sys::stdio::eprintln("hhash: bad command line; try `hhash --help`");
            2
        }
        Err(Fault::Help | Fault::Version) => 0,
    }
}

pub(crate) fn exec_raw_words_at(base: &DirFd, raw_words: &Vec<Bytes>) -> u8 {
    {
        let _layer_22 = rt::tasks::deterministic();

        exec_raw_words_cfg(
            base,
            raw_words,
            RunCfg {
                native_stdin: false,
                parallel: false,
            },
        )
    }
}

pub(crate) fn exec_raw_words(raw_words: &Vec<Bytes>) -> u8 {
    let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
    let end_23__ = { exec_raw_words_at(&cwd, raw_words) };
    let _ = rt::DirFd::into_raw(cwd);
    end_23__
}

pub fn main() -> u8 {
    {
        rt::sys::process::ignore_sigpipe();
        let raw_args: Vec<Bytes> = rt::os::args_bytes();
        let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
        let end_24__ = {
            exec_raw_words_cfg(
                &cwd,
                &raw_args,
                RunCfg {
                    native_stdin: true,
                    parallel: true,
                },
            )
        };
        let _ = rt::DirFd::into_raw(cwd);
        end_24__
    }
}
