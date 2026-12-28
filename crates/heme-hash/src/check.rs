//! `apps/bhash/check.blood`.
use crate::*;

pub const CHECK_CHUNK: u64 = 65536;

/// Hard per-line memory ceiling (1 MiB) so pathological newline-free lists stay flat in RSS.
pub const MAX_CHECK_LINE: u64 = 1048576;

/// One parsed checksum line with exact raw OS path bytes and decoded 32-byte digest.
#[derive(Debug)]
pub struct CheckLine {
    pub want: [u8; 32],
    pub path: Bytes,
    pub alg: Option<Alg>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ParsedRef {
    pub(crate) want: [u8; 32],
    pub(crate) path_start: u64,
    pub(crate) path_end: u64,
    pub(crate) escaped: bool,
    pub(crate) alg: Option<Alg>,
}

/// Parses 64 ASCII hex digits starting at `at` into a raw 32-byte digest, or `None`. The digit
/// values are `std.enc.HEX_VALUES`, the one hex table (either case), and `255` rejects a byte.
pub(crate) fn hex_digest_at(text: &[u8], at: u64) -> Option<[u8; 32]> {
    let mut out: [u8; 32] = [0u8; 32];
    let mut bad: u8 = 0;
    for i in 0..32u64 {
        let hi: u8 = rt::enc::HEX_VALUES[text[(at + i * 2) as usize] as u64 as usize];
        let lo: u8 = rt::enc::HEX_VALUES[text[(at + i * 2 + 1) as usize] as u64 as usize];
        bad = bad | hi | lo;
        out[i as usize] = (hi << 4u8) | lo;
    }
    if (bad & 0xf0) != 0 {
        return None;
    }
    Some(out)
}

/// `line[base..line.len]` as a GNU record: 64 hex digits, a space, a text/binary flag (space or
/// `*`), and a non-empty raw path.
pub(crate) fn parse_gnu_ref(line: &[u8], base: u64, escaped: bool) -> Option<ParsedRef> {
    let blen: u64 = line.len() as u64 - base;
    if blen < 67 {
        return None;
    }
    if line[(base + 64) as usize] != 32 {
        return None;
    }
    let flag: u8 = line[(base + 65) as usize];
    if flag != 32 && flag != 42 {
        return None;
    }
    match hex_digest_at(line, base) {
        None => None,
        Some(want) => Some(ParsedRef {
            want,
            path_start: base + 66,
            path_end: line.len() as u64,
            escaped,
            alg: None,
        }),
    }
}

/// `bhash --tag`'s own record: `BLAKE3 (path) = <hex>` or `SHA256 (path) = <hex>`.
pub(crate) fn parse_tag_ref(line: &[u8], base: u64, escaped: bool) -> Option<ParsedRef> {
    let blen: u64 = line.len() as u64 - base;
    if blen < 8 + 1 + 4 + 64 {
        return None;
    }
    let body = &line[base as usize..line.len()];
    let alg: Alg = if body.starts_with(b"BLAKE3 (") {
        Alg::Blake3
    } else if body.starts_with(b"SHA256 (") {
        Alg::Sha256
    } else {
        return None;
    };
    let hex_at: u64 = line.len() as u64 - 64;
    if line[(hex_at - 4) as usize] != 41
        || line[(hex_at - 3) as usize] != 32
        || line[(hex_at - 2) as usize] != 61
        || line[(hex_at - 1) as usize] != 32
    {
        return None;
    }
    match hex_digest_at(line, hex_at) {
        None => None,
        Some(want) => Some(ParsedRef {
            want,
            path_start: base + 8,
            path_end: hex_at - 4,
            escaped,
            alg: Some(alg),
        }),
    }
}

pub(crate) fn parse_line_ref(line: &[u8], has_nul_checked: bool) -> Option<ParsedRef> {
    if !has_nul_checked && rt::bytes::find_byte(line, 0, line.len() as u64, 0) < line.len() as u64 {
        return None;
    }
    let mut start: u64 = 0;
    while start < line.len() as u64
        && (line[start as usize] == b' ' || line[start as usize] == b'\t')
    {
        start += 1;
    }
    let escaped: bool = start < line.len() as u64 && line[start as usize] == 92;
    let base: u64 = if escaped { start + 1 } else { start };
    match parse_gnu_ref(line, base, escaped) {
        Some(rec) => Some(rec),
        None => parse_tag_ref(line, base, escaped),
    }
}

/// Parses one raw checksum line (accepting GNU leading spaces/tabs before the record marker,
/// rejecting embedded NUL bytes).
pub(crate) fn parse_line_bytes(line: &[u8]) -> Option<CheckLine> {
    match parse_line_ref(line, false) {
        None => None,
        Some(rec) => {
            let raw = &line[rec.path_start as usize..rec.path_end as usize];
            let path: Bytes = if rec.escaped {
                match unescape_bytes(raw) {
                    Some(p) => p,
                    None => return None,
                }
            } else {
                bytes_from_slice(raw)
            };
            Some(CheckLine {
                want: rec.want,
                path,
                alg: rec.alg,
            })
        }
    }
}

pub fn digests_equal(a: [u8; 32], b: [u8; 32]) -> bool {
    rt::crypto::ed_key_equal(a, b)
}

pub fn format_verdict_into(out: &mut Bytes, path: &[u8], status: &str) {
    push_display_path_bytes(out, path);
    rt::push_bytes(out, ": ".as_bytes());
    rt::push_bytes(out, status.as_bytes());
    rt::push_byte(out, 10);
}

/// Buffered stdout for `-c` verdicts: once a write hits `EPIPE`, further verdicts and flushes are
/// skipped so checking finishes and preserves its exit status; other write errors still fail.
#[derive(Debug)]
pub struct VerdictOut {
    pub buf: StdoutWriter,
    pub silenced: bool,
}

pub fn new_verdict_out() -> VerdictOut {
    VerdictOut {
        buf: new_out(),
        silenced: false,
    }
}

pub(crate) fn flush_verdicts(out: &mut VerdictOut) -> Result<(), Fault> {
    if out.silenced {
        return Ok(());
    }
    let open: bool = match 'try_3: {
        match out.buf.flush() {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(IoError { kind, .. }) => {
            if matches!(kind, IoKind::BrokenPipe) {
                false
            } else {
                return Err(Fault::StdoutIo(kind));
            }
        }
    };
    if !open {
        out.silenced = true;
    };
    Ok(())
}

pub(crate) fn push_verdict_bytes(
    out: &mut VerdictOut,
    path: &[u8],
    status: &str,
) -> Result<(), Fault> {
    if out.silenced {
        return Ok(());
    }
    let open: bool = match 'try_4: {
        match out
            .buf
            .write_with(|b: &mut Bytes| format_verdict_into(b, path, status))
        {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(IoError { kind, .. }) => {
            if matches!(kind, IoKind::BrokenPipe) {
                false
            } else {
                return Err(Fault::StdoutIo(kind));
            }
        }
    };
    if !open {
        out.silenced = true;
    };
    Ok(())
}

pub(crate) fn report_list_msg(list: &[u8], number: u64, text: &str) {
    let mut msg: Bytes = Bytes::with_capacity(list.len() + text.len() + 32);
    rt::push_bytes(&mut msg, "hhash: ".as_bytes());
    push_display_path_bytes(&mut msg, list);
    rt::push_bytes(&mut msg, ": ".as_bytes());
    if number > 0 {
        rt::bytes::bytes_::push_u64(&mut msg, number);
        rt::push_bytes(&mut msg, ": ".as_bytes());
    }
    rt::push_bytes(&mut msg, text.as_bytes());
    emit_stderr_line(&mut msg);
}

#[derive(Clone, Copy, Debug)]
pub enum LineSkip {
    None,
    Malformed,
    Comment,
}

#[derive(Clone, Copy, Debug)]
pub struct CheckStats {
    pub good: u64,
    pub failed: u64,
    pub malformed: u64,
    pub number: u64,
    pub skip: LineSkip,
}

pub(crate) const PAR_CHECK_MIN: u64 = 32;

pub(crate) const CHECK_BATCH_CHUNK: u64 = 262144;

#[derive(Clone, Copy, Debug)]
pub(crate) struct BatchJob {
    pub(crate) want: [u8; 32],
    pub(crate) path_start: u64,
    pub(crate) path_end: u64,
    pub(crate) alg: Alg,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CheckOutcome {
    Ok,
    Mismatch,
    IoErr(IoKind),
    NonReg,
}

pub(crate) fn record_verdict(
    quiet: bool,
    path: &[u8],
    res: CheckOutcome,
    st: &mut CheckStats,
    out: &mut VerdictOut,
) -> Result<(), Fault> {
    match res {
        CheckOutcome::Ok => {
            st.good += 1;
            if !quiet {
                push_verdict_bytes(out, path, "OK")?;
            };
            Ok(())
        }
        CheckOutcome::Mismatch => {
            st.failed += 1;
            push_verdict_bytes(out, path, "FAILED")
        }
        CheckOutcome::IoErr(kind) => {
            flush_verdicts(out)?;
            report_io_err(path, kind);
            st.failed += 1;
            push_verdict_bytes(out, path, "FAILED open or read")
        }
        CheckOutcome::NonReg => Ok(()),
    }
}

pub(crate) fn verify_raw_path(
    base: &DirFd,
    path: &[u8],
    want: [u8; 32],
    alg: Alg,
    cfg: RunCfg,
    hash_buf: &mut Bytes,
) -> CheckOutcome {
    match 'try_5: {
        let got: [u8; 32] = if rt::bytes::eq(path, b"-") {
            match digest_stdin_fast(alg, hash_buf, cfg) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            }
        } else {
            match digest_file_fast(base, path, alg, hash_buf, true, cfg) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            }
        };
        Ok(if digests_equal(want, got) {
            CheckOutcome::Ok
        } else {
            CheckOutcome::Mismatch
        })
    } {
        Ok(v) => v,
        Err(IoError { kind, .. }) => CheckOutcome::IoErr(kind),
    }
}

pub(crate) fn report_malformed(
    list: &[u8],
    st: &mut CheckStats,
    out: &mut VerdictOut,
    msg: &str,
) -> Result<(), Fault> {
    st.malformed += 1;
    flush_verdicts(out)?;
    report_list_msg(list, st.number, msg);
    Ok(())
}

pub(crate) fn verify_parsed_path(
    base: &DirFd,
    o: &Options,
    list: &[u8],
    from_stdin: bool,
    cfg: RunCfg,
    path: &[u8],
    want: [u8; 32],
    rec_alg: Option<Alg>,
    st: &mut CheckStats,
    hash_buf: &mut Bytes,
    out: &mut VerdictOut,
) -> Result<(), Fault> {
    if o.alg_explicit
        && let Some(ta) = rec_alg
        && ta != o.alg
    {
        report_malformed(
            list,
            st,
            out,
            &rt::text(&[
                &"improperly formatted checksum line (expected ",
                &alg_name(o.alg),
                &", got ",
                &alg_name(ta),
                &")",
            ]),
        )?;
        return Ok(());
    }
    if from_stdin && rt::bytes::eq(path, b"-") {
        report_malformed(list, st, out, "improperly formatted checksum line")?;
        return Ok(());
    }
    if !out.buf.is_empty()
        && (rt::bytes::eq(path, b"-") || (par_cpus(cfg) >= 2 && !is_par_reg_file(base, path)))
    {
        flush_verdicts(out)?;
    }
    let alg: Alg = match rec_alg {
        Some(a) => a,
        None => o.alg,
    };
    record_verdict(
        o.quiet,
        path,
        verify_raw_path(base, path, want, alg, cfg, hash_buf),
        st,
        out,
    )
}

pub(crate) fn process_check_line(
    base: &DirFd,
    o: &Options,
    list: &[u8],
    from_stdin: bool,
    cfg: RunCfg,
    line: &[u8],
    nul_free: bool,
    path_scratch: &mut Bytes,
    st: &mut CheckStats,
    hash_buf: &mut Bytes,
    out: &mut VerdictOut,
) -> Result<(), Fault> {
    st.number += 1;
    if line.is_empty() || line[0] == 35 {
        return Ok(());
    }
    let Some(rec) = parse_line_ref(line, nul_free) else {
        report_malformed(list, st, out, "improperly formatted checksum line")?;
        return Ok(());
    };
    let raw = &line[rec.path_start as usize..rec.path_end as usize];
    if rec.escaped {
        if !unescape_into(raw, path_scratch) {
            report_malformed(list, st, out, "improperly formatted checksum line")?;
            return Ok(());
        }
        verify_parsed_path(
            base,
            o,
            list,
            from_stdin,
            cfg,
            path_scratch,
            rec.want,
            rec.alg,
            st,
            hash_buf,
            out,
        )
    } else {
        verify_parsed_path(
            base, o, list, from_stdin, cfg, raw, rec.want, rec.alg, st, hash_buf, out,
        )
    }
}

pub(crate) fn flush_check_batch(
    base: &DirFd,
    o: &Options,
    cfg: RunCfg,
    cpus: u64,
    chunk: &[u8],
    jobs: &mut Vec<BatchJob>,
    st: &mut CheckStats,
    hash_buf: &mut Bytes,
    out: &mut VerdictOut,
) -> Result<(), Fault> {
    let n: u64 = jobs.len() as u64;
    if n == 0 {
        return Ok(());
    }
    let mut tail: u64 = 0;
    if n >= PAR_CHECK_MIN && cpus >= 2 {
        let raw_dir: i32 = base.borrow_dir().raw_fd();
        let seq: RunCfg = RunCfg {
            native_stdin: false,
            parallel: false,
        };
        let mut reg: Vec<u8> = vec![0; n as usize];
        let mut probed: bool = false;
        let mut probed_from: u64 = 0;
        let mut i: u64 = 0;
        while i < n {
            while i < n {
                let job: BatchJob = jobs[i as usize];
                let pv = &chunk[job.path_start as usize..job.path_end as usize];
                if (if probed {
                    reg[(i - probed_from) as usize] != 0
                } else {
                    is_par_reg_file(base, pv)
                }) {
                    break;
                }
                flush_verdicts(out)?;
                record_verdict(
                    o.quiet,
                    pv,
                    verify_raw_path(base, pv, job.want, job.alg, cfg, hash_buf),
                    st,
                    out,
                )?;
                i += 1;
            }
            let rem: u64 = n - i;
            if rem < PAR_CHECK_MIN {
                break;
            }
            let base_i: u64 = i;
            if !probed {
                reg.truncate(rem as usize);
                let c_len: u64 = ((rem + cpus - 1) / cpus).max(1);
                {
                    let jv0 = &*jobs;
                    rt::tasks::par_for_chunks_mut::<u8>(&mut reg, c_len, |ci, slot| {
                        let dfd: DirFd = rt::DirFd::from_raw(raw_dir);
                        {
                            for k in 0..slot.len() as u64 {
                                let job: BatchJob = jv0[(base_i + ci * c_len + k) as usize];
                                slot[k as usize] = if is_par_reg_file(
                                    &dfd,
                                    &chunk[job.path_start as usize..job.path_end as usize],
                                ) {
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
                }
                probed = true;
                probed_from = base_i;
            }
            let rel: u64 = base_i - probed_from;
            let mut off: u64 = 0;
            while off < rem && reg[(rel + off) as usize] != 0 {
                off += 1;
            }
            let run: u64 = base_i + off;
            if off >= PAR_CHECK_MIN {
                let chunk_len: u64 = ((off + cpus - 1) / cpus).max(1);
                let mut results: Vec<CheckOutcome> = vec![CheckOutcome::Mismatch; off as usize];
                let jv = &*jobs;
                rt::tasks::par_for_chunks_mut::<CheckOutcome>(
                    &mut results,
                    chunk_len,
                    |ci, slot| {
                        let start: u64 = base_i + ci * chunk_len;
                        let mut wbuf: Bytes = Bytes::with_capacity(4096);
                        let dfd: DirFd = rt::DirFd::from_raw(raw_dir);
                        {
                            for k in 0..slot.len() as u64 {
                                let job: BatchJob = jv[(start + k) as usize];
                                slot[k as usize] = match 'try_13: {
                                    Ok(
                                        match match digest_posix_reg_only(
                                            &dfd,
                                            &chunk[job.path_start as usize..job.path_end as usize],
                                            job.alg,
                                            &mut wbuf,
                                            seq,
                                        ) {
                                            Ok(v) => v,
                                            Err(e) => break 'try_13 Err(e),
                                        } {
                                            Some(got) => {
                                                if digests_equal(job.want, got) {
                                                    CheckOutcome::Ok
                                                } else {
                                                    CheckOutcome::Mismatch
                                                }
                                            }
                                            None => CheckOutcome::NonReg,
                                        },
                                    )
                                } {
                                    Ok(v) => v,
                                    Err(IoError { kind, .. }) => CheckOutcome::IoErr(kind),
                                };
                            }
                        }
                        {
                            let _ = rt::DirFd::into_raw(dfd);
                        }
                    },
                );
                for k in 0..off {
                    let job: BatchJob = jobs[(base_i + k) as usize];
                    let pv = &chunk[job.path_start as usize..job.path_end as usize];
                    let r: CheckOutcome = if matches!(results[k as usize], CheckOutcome::NonReg) {
                        flush_verdicts(out)?;
                        verify_raw_path(base, pv, job.want, job.alg, cfg, hash_buf)
                    } else {
                        results[k as usize]
                    };
                    record_verdict(o.quiet, pv, r, st, out)?;
                }
            } else {
                for j in base_i..run {
                    let job: BatchJob = jobs[j as usize];
                    let pv = &chunk[job.path_start as usize..job.path_end as usize];
                    record_verdict(
                        o.quiet,
                        pv,
                        verify_raw_path(base, pv, job.want, job.alg, cfg, hash_buf),
                        st,
                        out,
                    )?;
                }
            }
            if off < rem {
                flush_verdicts(out)?;
                let job: BatchJob = jobs[run as usize];
                let pv = &chunk[job.path_start as usize..job.path_end as usize];
                record_verdict(
                    o.quiet,
                    pv,
                    verify_raw_path(base, pv, job.want, job.alg, cfg, hash_buf),
                    st,
                    out,
                )?;
                i = run + 1;
            } else {
                i = run;
            }
        }
        tail = i;
    }
    for i in tail..n {
        let job: BatchJob = jobs[i as usize];
        let pv = &chunk[job.path_start as usize..job.path_end as usize];
        if cpus >= 2 && !out.buf.is_empty() && !is_par_reg_file(base, pv) {
            flush_verdicts(out)?;
        }
        record_verdict(
            o.quiet,
            pv,
            verify_raw_path(base, pv, job.want, job.alg, cfg, hash_buf),
            st,
            out,
        )?;
    }
    jobs.clear();
    Ok(())
}

pub(crate) fn strip_cr(line: &[u8]) -> &[u8] {
    if !line.is_empty() && line[line.len() - 1] == b'\r' {
        &line[..line.len() - 1]
    } else {
        line
    }
}

pub(crate) fn end_skipped_line(
    list: &[u8],
    st: &mut CheckStats,
    out: &mut VerdictOut,
) -> Result<(), Fault> {
    st.number += 1;
    if matches!(st.skip, LineSkip::Malformed) {
        st.malformed += 1;
        flush_verdicts(out)?;
        report_list_msg(list, st.number, "improperly formatted checksum line");
    }
    st.skip = LineSkip::None;
    Ok(())
}

pub(crate) fn feed_check_chunk_with(
    base: &DirFd,
    o: &Options,
    list: &[u8],
    from_stdin: bool,
    cfg: RunCfg,
    cpus: u64,
    chunk: &[u8],
    pending: &mut Bytes,
    path_scratch: &mut Bytes,
    jobs: &mut Vec<BatchJob>,
    st: &mut CheckStats,
    hash_buf: &mut Bytes,
    out: &mut VerdictOut,
) -> Result<(), Fault> {
    let nul_free: bool =
        rt::bytes::find_byte(chunk, 0, chunk.len() as u64, 0) == chunk.len() as u64;
    let mut pos: u64 = 0;
    while pos < chunk.len() as u64 {
        let nl: u64 = rt::bytes::find_byte(chunk, pos, chunk.len() as u64, 10);
        if nl < chunk.len() as u64 {
            if !matches!(st.skip, LineSkip::None) {
                if !jobs.is_empty() {
                    flush_check_batch(base, o, cfg, cpus, chunk, jobs, st, hash_buf, out)?;
                }
                end_skipped_line(list, st, out)?;
            } else if pending.is_empty() {
                let line = strip_cr(&chunk[pos as usize..nl as usize]);
                if cpus >= 2 && !line.is_empty() && line[0] != 35 {
                    if let Some(rec) = parse_line_ref(line, nul_free)
                        && !rec.escaped
                    {
                        let alg_ok: bool =
                            !(o.alg_explicit && matches!(rec.alg, Some(ta) if ta != o.alg));
                        if alg_ok
                            && !rt::bytes::eq(
                                &line[rec.path_start as usize..rec.path_end as usize],
                                b"-",
                            )
                        {
                            let alg: Alg = match rec.alg {
                                Some(a) => a,
                                None => o.alg,
                            };
                            st.number += 1;
                            jobs.push(BatchJob {
                                want: rec.want,
                                path_start: pos + rec.path_start,
                                path_end: pos + rec.path_end,
                                alg,
                            });
                            pos = nl + 1;
                            continue;
                        }
                    }
                    if !jobs.is_empty() {
                        flush_check_batch(base, o, cfg, cpus, chunk, jobs, st, hash_buf, out)?;
                        flush_verdicts(out)?;
                    }
                } else if !jobs.is_empty() && (line.is_empty() || line[0] == 35) {
                    st.number += 1;
                    pos = nl + 1;
                    continue;
                }
                process_check_line(
                    base,
                    o,
                    list,
                    from_stdin,
                    cfg,
                    line,
                    nul_free,
                    path_scratch,
                    st,
                    hash_buf,
                    out,
                )?;
            } else {
                let seg = &chunk[pos as usize..nl as usize];
                if pending.len() as u64 + seg.len() as u64 > MAX_CHECK_LINE {
                    st.skip = if pending[0] == 35 {
                        LineSkip::Comment
                    } else {
                        LineSkip::Malformed
                    };
                    pending.clear();
                    end_skipped_line(list, st, out)?;
                } else {
                    rt::push_bytes(pending, seg);
                    process_check_line(
                        base,
                        o,
                        list,
                        from_stdin,
                        cfg,
                        strip_cr(pending),
                        false,
                        path_scratch,
                        st,
                        hash_buf,
                        out,
                    )?;
                    pending.clear();
                }
            }
            pos = nl + 1;
        } else {
            if matches!(st.skip, LineSkip::None) {
                let seg = &chunk[pos as usize..chunk.len()];
                if pending.len() as u64 + seg.len() as u64 > MAX_CHECK_LINE {
                    let is_c: bool = if !pending.is_empty() {
                        pending[0] == 35
                    } else {
                        !seg.is_empty() && seg[0] == 35
                    };
                    pending.clear();
                    st.skip = if is_c {
                        LineSkip::Comment
                    } else {
                        LineSkip::Malformed
                    };
                } else {
                    rt::push_bytes(pending, seg);
                }
            }
            pos = chunk.len() as u64;
        }
    }
    if !jobs.is_empty() {
        flush_check_batch(base, o, cfg, cpus, chunk, jobs, st, hash_buf, out)?;
    };
    Ok(())
}

pub(crate) fn feed_check_chunk(
    base: &DirFd,
    o: &Options,
    list: &[u8],
    from_stdin: bool,
    chunk: &[u8],
    pending: &mut Bytes,
    st: &mut CheckStats,
    hash_buf: &mut Bytes,
    out: &mut VerdictOut,
) -> Result<(), Fault> {
    {
        let _layer_18 = rt::tasks::deterministic();

        let mut scratch: Bytes = Bytes::new();
        let mut jobs: Vec<BatchJob> = Vec::new();
        feed_check_chunk_with(
            base,
            o,
            list,
            from_stdin,
            RunCfg {
                native_stdin: false,
                parallel: false,
            },
            1,
            chunk,
            pending,
            &mut scratch,
            &mut jobs,
            st,
            hash_buf,
            out,
        )
    }
}

pub(crate) fn finish_check_stream_with(
    base: &DirFd,
    o: &Options,
    list: &[u8],
    from_stdin: bool,
    cfg: RunCfg,
    pending: &mut Bytes,
    path_scratch: &mut Bytes,
    st: &mut CheckStats,
    hash_buf: &mut Bytes,
    out: &mut VerdictOut,
) -> Result<u8, Fault> {
    if !matches!(st.skip, LineSkip::None) {
        end_skipped_line(list, st, out)?;
    } else if !pending.is_empty() {
        process_check_line(
            base,
            o,
            list,
            from_stdin,
            cfg,
            strip_cr(pending),
            false,
            path_scratch,
            st,
            hash_buf,
            out,
        )?;
        pending.clear();
    }
    if st.good + st.failed + st.malformed == 0 {
        flush_verdicts(out)?;
        report_list_msg(list, 0, "no properly formatted checksum lines found");
        return Ok(1);
    }
    if st.failed > 0 || st.malformed > 0 {
        Ok(1)
    } else {
        Ok(0)
    }
}

pub(crate) fn finish_check_stream(
    base: &DirFd,
    o: &Options,
    list: &[u8],
    from_stdin: bool,
    pending: &mut Bytes,
    st: &mut CheckStats,
    hash_buf: &mut Bytes,
    out: &mut VerdictOut,
) -> Result<u8, Fault> {
    {
        let _layer_19 = rt::tasks::deterministic();

        let mut scratch: Bytes = Bytes::new();
        finish_check_stream_with(
            base,
            o,
            list,
            from_stdin,
            RunCfg {
                native_stdin: false,
                parallel: false,
            },
            pending,
            &mut scratch,
            st,
            hash_buf,
            out,
        )
    }
}

pub(crate) fn check_stream(
    base: &DirFd,
    o: &Options,
    reader: Reader,
    list: &[u8],
    from_stdin: bool,
    cfg: RunCfg,
    raw_read: bool,
    cpus: u64,
    rlimit: u64,
    rbuf: &mut Bytes,
    pending: &mut Bytes,
    path_scratch: &mut Bytes,
    jobs: &mut Vec<BatchJob>,
    hash_buf: &mut Bytes,
    out: &mut VerdictOut,
) -> Result<u8, Fault> {
    let mut st: CheckStats = CheckStats {
        good: 0,
        failed: 0,
        malformed: 0,
        number: 0,
        skip: LineSkip::None,
    };
    loop {
        rbuf.clear();
        let got: u64 = match 'try_21: {
            Ok(if raw_read {
                match read_raw_fd_once(
                    match reader {
                        Reader::Fd(raw) => raw,
                        Reader::Stdin => 0,
                    },
                    rbuf,
                    rlimit,
                    "",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }
            } else {
                match reader.read(rbuf) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }
            })
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => {
                flush_verdicts(out)?;
                report_io_err(list, kind);
                return Ok(2);
            }
        };
        if got == 0 {
            break;
        }
        feed_check_chunk_with(
            base,
            o,
            list,
            from_stdin,
            cfg,
            cpus,
            rbuf,
            pending,
            path_scratch,
            jobs,
            &mut st,
            hash_buf,
            out,
        )?;
    }
    finish_check_stream_with(
        base,
        o,
        list,
        from_stdin,
        cfg,
        pending,
        path_scratch,
        &mut st,
        hash_buf,
        out,
    )
}

pub(crate) fn check_one(
    base: &DirFd,
    o: &Options,
    src: &Source,
    cfg: RunCfg,
    cpus: u64,
    rlimit: u64,
    rbuf: &mut Bytes,
    pending: &mut Bytes,
    path_scratch: &mut Bytes,
    jobs: &mut Vec<BatchJob>,
    hash_buf: &mut Bytes,
    out: &mut VerdictOut,
) -> Result<u8, Fault> {
    pending.clear();
    let posix: bool = is_posix_fast();
    match src {
        Source::Stdin => check_stream(
            base,
            o,
            Reader::Stdin,
            b"-",
            true,
            cfg,
            cfg.native_stdin && posix,
            cpus,
            rlimit,
            rbuf,
            pending,
            path_scratch,
            jobs,
            hash_buf,
            out,
        ),
        Source::File(path) => {
            let pv = path;
            let fd: Fd = match 'try_22: {
                Ok(if posix {
                    match base.open_at_bytes(pv, rt::os::O_RDONLY, 0) {
                        Ok(v) => v,
                        Err(Errno { code }) => break 'try_22 Err(rt::sys::io_of(code, "")),
                    }
                } else {
                    match open_raw_ro(base, pv) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }
                })
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => {
                    flush_verdicts(out)?;
                    report_io_err(pv, kind);
                    return Ok(2);
                }
            };
            let end_23__ = {
                check_stream(
                    base,
                    o,
                    Reader::Fd(fd.raw),
                    pv,
                    false,
                    cfg,
                    posix,
                    if posix { cpus } else { 1 },
                    if posix { rlimit } else { CHECK_CHUNK },
                    rbuf,
                    pending,
                    path_scratch,
                    jobs,
                    hash_buf,
                    out,
                )
            };
            if posix {
                let _ = rt::os::close(fd);
            } else {
                let _ = rt::sys::fs::close(fd);
            }
            end_23__
        }
    }
}

/// Every list named on the command line (standard input when none): all of them are checked;
/// an unreadable list (2) takes precedence over a verification failure (1). A broken pipe on
/// stdout silences further verdicts without stopping verification or hiding that exit code.
pub(crate) fn check_lists(base: &DirFd, o: &Options, cfg: RunCfg) -> Result<u8, Fault> {
    let cpus: u64 = par_cpus(cfg);
    let rlimit: u64 = if cpus >= 2 {
        CHECK_BATCH_CHUNK
    } else {
        CHECK_CHUNK
    };
    let mut hash_buf: Bytes = Bytes::with_capacity(4096);
    let mut rbuf: Bytes = Bytes::with_capacity(rlimit as usize);
    let mut pending: Bytes = Bytes::with_capacity(256);
    let mut path_scratch: Bytes = Bytes::with_capacity(256);
    let mut jobs: Vec<BatchJob> = if cpus >= 2 {
        Vec::with_capacity(1024)
    } else {
        Vec::new()
    };
    let mut out: VerdictOut = new_verdict_out();
    if o.files.is_empty() {
        let rc: u8 = check_one(
            base,
            o,
            &Source::Stdin,
            cfg,
            cpus,
            rlimit,
            &mut rbuf,
            &mut pending,
            &mut path_scratch,
            &mut jobs,
            &mut hash_buf,
            &mut out,
        )?;
        flush_verdicts(&mut out)?;
        return Ok(rc);
    }
    let mut code: u8 = 0;
    for i in 0..o.files.len() as u64 {
        let rc: u8 = check_one(
            base,
            o,
            &o.files[i as usize],
            cfg,
            cpus,
            rlimit,
            &mut rbuf,
            &mut pending,
            &mut path_scratch,
            &mut jobs,
            &mut hash_buf,
            &mut out,
        )?;
        if rc > code {
            code = rc;
        }
    }
    flush_verdicts(&mut out)?;
    Ok(code)
}
