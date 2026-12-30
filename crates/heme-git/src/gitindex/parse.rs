//! `pkg/gitindex/parse.blood`.
use super::*;

/// Decodes one `.git/index` buffer with the default [[Options]].
pub fn parse(bytes: &[u8]) -> Result<Index, Error> {
    parse_with(bytes, Options::default())
}

/// Decodes one `.git/index` buffer. The count in the header bounds the entry loop, the buffer's
/// own length bounds every read, and the extension area must decompose exactly up to the checksum;
/// a buffer that fails any of those becomes one typed [[Error]].
pub fn parse_with(bytes: &[u8], options: Options) -> Result<Index, Error> {
    if bytes.len() < 12 {
        return Err(Error::TooShort(bytes.len() as u64));
    }
    if load_u32_be(bytes, 0) != 0x4449_5243 {
        return Err(Error::BadMagic);
    }
    let version: u32 = load_u32_be(bytes, 4);
    if version < MIN_VERSION || version > MAX_VERSION {
        return Err(Error::UnsupportedVersion(version));
    }
    match options.object {
        crate::git::ObjectFormat::Sha1 => {
            parse_layout(bytes, options, crate::git::ObjectFormat::Sha1, version)
        }
        crate::git::ObjectFormat::Sha256 => {
            parse_layout(bytes, options, crate::git::ObjectFormat::Sha256, version)
        }
        crate::git::ObjectFormat::Auto => auto_layout(bytes, options, version),
    }
}

/// One layout attempt as a value, so [[auto_layout]] can keep the first refusal without a nested
/// `try`.
#[derive(Clone, Debug)]
pub(crate) enum Attempt {
    Decoded(Index),
    Refused(Error),
}

/// One parse of `bytes` under `fmt`, answering the index or the refusal.
pub(crate) fn attempt(
    bytes: &[u8],
    opts: Options,
    fmt: crate::git::ObjectFormat,
    version: u32,
) -> Attempt {
    match 'try_1: {
        let ix: Index = match parse_layout(bytes, opts, fmt, version) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(Attempt::Decoded(ix))
    } {
        Ok(v) => v,
        Err(error) => Attempt::Refused(error),
    }
}

/// How far a layout attempt progressed before refusing. `UnsupportedExtension` is only returned
/// after the trailing checksum verifies, so it outranks `BadChecksum`, which outranks an extension
/// framing failure, which outranks an entry or path failure.
pub(crate) fn error_rank(err: Error) -> u8 {
    match err {
        Error::UnsupportedExtension(..) => 4,
        Error::BadChecksum(..) => 3,
        Error::BadExtension(..) => 2,
        Error::BadEntry(..) => 1,
        Error::BadPath(..) => 1,
        Error::Truncated(..) => 0,
        Error::TooShort(..) => 0,
        Error::BadMagic => 0,
        Error::UnsupportedVersion(..) => 0,
        Error::NotARepo => 0,
        Error::BadGitFile => 0,
    }
}

/// Whether `err` comes from the shared 12-byte header or minimum SHA-1 length, where SHA-256 cannot
/// succeed or produce a better diagnosis.
pub(crate) fn is_header_error(err: Error) -> bool {
    matches!(err, Error::TooShort(..))
        || matches!(err, Error::BadMagic)
        || matches!(err, Error::UnsupportedVersion(..))
}

/// Whether `bytes` ends with a valid trailing checksum for `fmt`, reusing `err` whenever
/// [[parse_layout]] already proved the answer.
pub(crate) fn format_checksum_matches(
    bytes: &[u8],
    fmt: crate::git::ObjectFormat,
    err: Error,
) -> bool {
    if matches!(err, Error::UnsupportedExtension(..)) {
        return true;
    }
    if matches!(err, Error::BadChecksum(..)) || matches!(err, Error::TooShort(..)) {
        return false;
    }
    let width: u64 = fmt.checksum();
    if (bytes.len() as u64) < 12 + width {
        return false;
    }
    matches!(
        checksum_mismatch(bytes, bytes.len() as u64 - width, fmt),
        None
    )
}

/// The [[git.ObjectFormat.Auto]] read: try SHA-1 first and SHA-256 second. When both refuse, shared
/// header refusals return immediately; otherwise prefer the layout whose trailing checksum matches
/// the buffer, then the one that progressed further, breaking ties to SHA-1.
pub(crate) fn auto_layout(bytes: &[u8], opts: Options, version: u32) -> Result<Index, Error> {
    let sha1_err: Error = match attempt(bytes, opts, crate::git::ObjectFormat::Sha1, version) {
        Attempt::Decoded(index) => return Ok(index),
        Attempt::Refused(error) => error,
    };
    if is_header_error(sha1_err) {
        return Err(sha1_err);
    }
    let sha256_err: Error = match attempt(bytes, opts, crate::git::ObjectFormat::Sha256, version) {
        Attempt::Decoded(index) => return Ok(index),
        Attempt::Refused(error) => error,
    };
    if sha1_err == sha256_err {
        return Err(sha1_err);
    }
    let sha1_ok: bool = format_checksum_matches(bytes, crate::git::ObjectFormat::Sha1, sha1_err);
    let sha256_ok: bool =
        format_checksum_matches(bytes, crate::git::ObjectFormat::Sha256, sha256_err);
    if sha256_ok && !sha1_ok {
        return Err(sha256_err);
    }
    if sha1_ok && !sha256_ok {
        return Err(sha1_err);
    }
    if error_rank(sha256_err) > error_rank(sha1_err) {
        return Err(sha256_err);
    }
    Err(sha1_err)
}

/// Initial capacity caps for the decoded entry and path buffers so an unauthenticated header with a
/// huge extension or entry count cannot force a multi-hundred-megabyte preallocation up front.
pub(crate) const MAX_INIT_ENTRIES: u64 = 65_536;

pub(crate) const MAX_INIT_PATH_BYTES: u64 = 1_048_576;

/// Upper bound on reconstructed path bytes, matching [[MAX_INDEX_BYTES]].
pub(crate) const MAX_PATH_SLAB_BYTES: u64 = MAX_INDEX_BYTES;

pub(crate) const SCAN_SLOW: u64 = 0xFFFF_FFFF_FFFF_FFFF;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ParseState {
    pub(crate) pos: u64,
    pub(crate) sorted: bool,
    pub(crate) sparse: Option<u64>,
    pub(crate) split: Option<u64>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct V4Prev {
    pub(crate) in_slab: bool,
    pub(crate) off: u64,
    pub(crate) len: u64,
    pub(crate) sa: u64,
    pub(crate) tail_dot: bool,
    pub(crate) cap: u64,
}

/// Bitmask of rejected extended flags derived once from [[Options]].
#[inline(always)]
pub(crate) fn opts_reject_ext(opts: Options) -> u16 {
    (if !opts.include_intent_to_add {
        EXT_INTENT_TO_ADD
    } else {
        0
    }) | (if !opts.include_skip_worktree {
        EXT_SKIP_WORKTREE
    } else {
        0
    })
}

/// Pre-allocation check on entry 0 so an `Auto` SHA-1 probe on a SHA-256 buffer or a malformed
/// first record skips upfront allocation before failing on entry 0.
#[inline]
pub(crate) fn entry0_plausible(bytes: &[u8], limit: u64, version: u32, header: u64) -> bool {
    if 12u64.wrapping_add(header) > limit {
        return false;
    }
    let flags: u16 = load_u16_be(bytes, 12u64.wrapping_add(header).wrapping_sub(2));
    let mut at: u64 = 12u64.wrapping_add(header);
    if (flags & FLAG_EXTENDED) != 0 {
        if version < 3 || at.wrapping_add(2) > limit {
            return false;
        }
        let ext: u16 = load_u16_be(bytes, at);
        if (ext & (EXT_SKIP_WORKTREE | EXT_INTENT_TO_ADD)) != ext {
            return false;
        }
        at = at.wrapping_add(2);
    }
    if version == 4 {
        if at >= limit || bytes[at as usize] != 0 {
            return false;
        }
        at = at.wrapping_add(1);
    }
    let hint: u64 = (flags & FLAG_NAME_MASK) as u64;
    hint >= NAME_SATURATED
        || (hint < limit.wrapping_sub(at) && bytes[at.wrapping_add(hint) as usize] == 0)
}

/// Decodes one buffer whose object names and trailing checksum are `fmt`'s width.
pub(crate) fn parse_layout(
    bytes: &[u8],
    opts: Options,
    fmt: crate::git::ObjectFormat,
    version: u32,
) -> Result<Index, Error> {
    let header: u64 = fmt.entry_header();
    let checksum: u64 = fmt.checksum();
    let blen: u64 = bytes.len() as u64;
    if blen < 12u64.wrapping_add(checksum) {
        return Err(Error::TooShort(blen));
    }
    let limit: u64 = blen.wrapping_sub(checksum);
    let count: u32 = load_u32_be(bytes, 8);
    let count_u64: u64 = count as u64;
    // The smallest possible record is one header, one path byte and its terminator, so an
    // impossible count is refused before it sizes a single allocation.
    if count_u64.wrapping_mul(header.wrapping_add(1)) > limit.wrapping_sub(12) {
        return Err(Error::Truncated(12));
    }
    let mut entries_cap: u64 = 0;
    let mut path_cap: u64 = 0;
    if count > 0 && entry0_plausible(bytes, limit, version, header) {
        let rem: u64 = limit
            .wrapping_sub(12)
            .wrapping_sub(count_u64.wrapping_mul(header));
        entries_cap = if count_u64 > MAX_INIT_ENTRIES {
            MAX_INIT_ENTRIES
        } else {
            count_u64
        };
        let est: u64 = if count_u64 > MAX_INIT_PATH_BYTES / 64 {
            MAX_INIT_PATH_BYTES
        } else {
            count_u64.wrapping_mul(64)
        };
        let rem_est: u64 = if version == 4 {
            if rem < MAX_INIT_PATH_BYTES / 4 {
                rem.wrapping_mul(4)
            } else {
                MAX_INIT_PATH_BYTES
            }
        } else {
            rem
        };
        path_cap = if rem_est < est { rem_est } else { est };
        if path_cap.wrapping_add(64) <= MAX_INIT_PATH_BYTES {
            path_cap = path_cap.wrapping_add(64);
        }
    }
    let oid_len: u64 = fmt.hash_len();
    let (st, entries, paths, oids, stat_meta) = if version == 4 {
        parse_v4(
            bytes,
            limit,
            count,
            header,
            oid_len,
            entries_cap,
            path_cap,
            opts,
        )?
    } else {
        parse_v23(
            bytes,
            limit,
            version,
            count,
            header,
            oid_len,
            entries_cap,
            path_cap,
            opts,
        )?
    };
    let Some(ext) = scan_extensions(bytes, st.pos, checksum) else {
        return Err(Error::BadExtension(st.pos));
    };
    verify_checksum(bytes, ext.end, fmt)?;
    if let Some(bad_at) = deferred_bad_path(st.sparse, st.split, ext) {
        return Err(Error::BadPath(bad_at));
    }
    if let Some(code) = ext.refused {
        return Err(Error::UnsupportedExtension(code));
    }
    let mut has_conflicts: bool = false;
    let mut has_ita: bool = false;
    let mut has_gitlinks: bool = false;
    for &e in entries.iter() {
        if e.stage != 0 {
            has_conflicts = true;
        }
        if e.intent_to_add() {
            has_ita = true;
        }
        if (e.mode & MODE_KIND_MASK) == MODE_GITLINK {
            has_gitlinks = true;
        }
        if has_conflicts && has_ita && has_gitlinks {
            break;
        }
    }
    let mut tree_ext: Vec<u8> = Vec::new();
    if opts.include_oids && ext.tree_len > 0 {
        tree_ext = Vec::<u8>::with_capacity(ext.tree_len as usize);
        tree_ext.extend_from_slice(
            &bytes[ext.tree_off as usize..ext.tree_off.wrapping_add(ext.tree_len) as usize],
        );
    }
    Ok(Index {
        version,
        declared: count,
        object: fmt,
        sorted: st.sorted,
        has_conflicts,
        has_intent_to_add: has_ita,
        has_gitlinks,
        entries,
        paths,
        oids,
        stat_meta,
        tree_ext,
    })
}

#[cold]
pub(crate) fn grow_paths(
    paths: &mut Vec<u8>,
    cap: u64,
    used: u64,
    need: u64,
    done: u64,
    total: u64,
) -> u64 {
    paths.truncate(used as usize);
    let want: u64 = used.wrapping_add(need);
    let mut new_cap: u64 = if cap == 0 { 256 } else { cap.wrapping_mul(2) };
    if done > 0 && total > done && cap >= MAX_INIT_PATH_BYTES {
        let avg: u64 = (used / done).wrapping_add(2);
        let rem: u64 = total.wrapping_sub(done);
        let cap4: u64 = cap.wrapping_mul(4);
        let est: u64 = if rem > cap4 / avg {
            cap4
        } else {
            used.wrapping_add(rem.wrapping_mul(avg)).wrapping_add(128)
        };
        if est > new_cap {
            new_cap = if est > cap4 { cap4 } else { est };
        }
    }
    let max_cap: u64 = MAX_PATH_SLAB_BYTES.wrapping_add(128);
    if new_cap > max_cap {
        new_cap = max_cap;
    }
    if new_cap < want {
        new_cap = want;
    }
    rt::vec_::reserve_u8(paths, new_cap.wrapping_sub(used));
    new_cap
}

#[cold]
pub(crate) fn grow_entries(
    entries: &mut Vec<Entry>,
    idx: u64,
    total: u64,
    rem_bytes: u64,
    header: u64,
) -> u64 {
    let rem: u64 = total.wrapping_sub(idx);
    let by_b: u64 = rem_bytes / header.wrapping_add(2);
    let want: u64 = if rem < by_b { rem } else { by_b };
    if want > 0 {
        buf_reserve(entries, want);
    }
    total
}

#[inline(always)]
pub(crate) fn read_flags(
    bytes: &[u8],
    hdr: &[u8],
    es: u64,
    limit: u64,
    version: u32,
) -> Result<(u16, u16, u64), Error> {
    let flags: u16 = load_u16_be(hdr, (hdr.len() as u64).wrapping_sub(2));
    let at: u64 = es.wrapping_add(hdr.len() as u64);
    if (flags & FLAG_EXTENDED) == 0 {
        return Ok((flags, 0, at));
    }
    if version < 3 {
        return Err(Error::BadEntry(es));
    }
    if 2 > limit.wrapping_sub(at) {
        return Err(Error::Truncated(at));
    }
    let ext: u16 = load_u16_be(bytes, at);
    if (ext & (EXT_SKIP_WORKTREE | EXT_INTENT_TO_ADD)) != ext {
        return Err(Error::BadEntry(es));
    }
    Ok((flags, ext, at.wrapping_add(2)))
}

#[inline(always)]
pub(crate) fn make_entry(
    hdr: &[u8],
    off: u64,
    plen: u64,
    mode: u32,
    flags: u16,
    ext: u16,
    stage: u8,
) -> Entry {
    Entry {
        path_off: off as u32,
        path_len: plen as u32,
        mode,
        mtime_s: load_u32_be(hdr, 8),
        size: load_u32_be(hdr, 36),
        flags,
        extended: ext,
        stage,
    }
}

pub(crate) fn read_stat_meta(hdr: &[u8]) -> StatMeta {
    StatMeta {
        mtime_ns: load_u32_be(hdr, 12),
        ctime_s: load_u32_be(hdr, 0),
        ctime_ns: load_u32_be(hdr, 4),
        ino: load_u32_be(hdr, 20),
    }
}

/// Checks `valid` low lanes of `v` for NUL, `'\\'`, empty segments, and dot-leading segments;
/// returns `SCAN_SLOW` if any appear, otherwise the masked 32-bit `'/'` bitmask.
#[inline(always)]
pub(crate) fn chunk32_slashes(v: U8x32, valid: u32, prev_slash: u32) -> u64 {
    let bad: u32 = (v.eq(U8x32::splat(0)) | v.eq(U8x32::splat(92))).bitmask() & valid;
    let sm: u32 = v.eq(U8x32::splat(47)).bitmask() & valid;
    let dm: u32 = v.eq(U8x32::splat(46)).bitmask() & valid;
    if (bad | (((sm << 1u32) | prev_slash) & (sm | dm) & valid)) != 0 {
        SCAN_SLOW
    } else {
        sm as u64
    }
}

/// Cold multi-chunk/tail SIMD scan for `bytes[at..at+len]` (`len > 0`, `at + len < limit <= blen - 20`).
#[cold]
pub(crate) fn scan_plain_rest(
    bytes: &[u8],
    at: u64,
    len: u64,
    ps0: u32,
    base_off: u64,
    init_sa: u64,
) -> u64 {
    let blen: u64 = bytes.len() as u64;
    let mut ps: u32 = ps0;
    let mut sa: u64 = init_sa;
    let mut i: u64 = 0;
    if blen >= 32 {
        while i < len && at.wrapping_add(i) <= blen.wrapping_sub(32) {
            let k: u32 = if len.wrapping_sub(i) >= 32 {
                32
            } else {
                len.wrapping_sub(i) as u32
            };
            let r: u64 = chunk32_slashes(
                U8x32::load(bytes, at.wrapping_add(i) as usize),
                0xFFFF_FFFFu32.wrapping_shr(32u32.wrapping_sub(k)),
                ps,
            );
            if r == SCAN_SLOW {
                return SCAN_SLOW;
            }
            let sm: u32 = r as u32;
            if sm != 0 {
                sa = base_off
                    .wrapping_add(i)
                    .wrapping_add(32u64.wrapping_sub(sm.leading_zeros() as u32 as u64));
            }
            ps = sm.wrapping_shr(k.wrapping_sub(1)) & 1;
            i = i.wrapping_add(32);
        }
    }
    if i < len {
        let k: u32 = len.wrapping_sub(i) as u32;
        let valid: u32 = 0xFFFFu32.wrapping_shr(16u32.wrapping_sub(k));
        let v16: U8x16 = U8x16::load(bytes, at.wrapping_add(i) as usize);
        let bad: u32 = (v16.eq(U8x16::splat(0)) | v16.eq(U8x16::splat(92))).bitmask() & valid;
        let sm: u32 = v16.eq(U8x16::splat(47)).bitmask() & valid;
        let dm: u32 = v16.eq(U8x16::splat(46)).bitmask() & valid;
        if (bad | (((sm << 1u32) | ps) & (sm | dm) & valid)) != 0 {
            return SCAN_SLOW;
        }
        if sm != 0 {
            sa = base_off
                .wrapping_add(i)
                .wrapping_add(32u64.wrapping_sub(sm.leading_zeros() as u32 as u64));
        }
        ps = sm.wrapping_shr(k.wrapping_sub(1)) & 1;
    }
    if ps != 0 { SCAN_SLOW } else { sa }
}

#[cold]
pub(crate) fn cmp_bytes_le(bytes: &[u8], pa: u64, pl: u64, at: u64, len: u64) -> bool {
    !matches!(
        rt::bytes::cmp(
            &bytes[pa as usize..(pa + pl) as usize],
            &bytes[at as usize..(at + len) as usize]
        ),
        Ordering::Greater
    )
}

#[inline(always)]
pub(crate) fn cmp_diff32_gt(
    prev_w: &[u8],
    cw: &[u8],
    base: u64,
    d: u32,
    pl: u64,
    hint: u64,
) -> bool {
    let k: u64 = base.wrapping_add((d.trailing_zeros() as u32 & 31) as u64);
    let m: u64 = if pl < hint { pl } else { hint };
    if k < m {
        prev_w[k as usize] > cw[k as usize]
    } else {
        pl > hint
    }
}

#[inline(always)]
pub(crate) fn parse_v23_run_h(
    bytes: &[u8],
    limit: u64,
    header: u64,
    ext_ok: bool,
    stage_mask: u16,
    reject_ext: u16,
    idx0: u64,
    total: u64,
    pos0: u64,
    used0: u64,
    cap: u64,
    pa0: u64,
    pl0: u64,
    sorted0: bool,
    paths: &mut Vec<u8>,
    entries: &mut Vec<Entry>,
) -> (u64, u64, u64, u64, u64, bool) {
    let win: u64 = header.wrapping_add(74);
    if limit < win || cap < 64 {
        return (idx0, pos0, used0, pa0, pl0, sorted0);
    }
    let safe_lim: u64 = limit.wrapping_sub(win);
    if pos0 > safe_lim {
        return (idx0, pos0, used0, pa0, pl0, sorted0);
    }
    let cap_lim: u64 = if cap.wrapping_sub(64) < 0xFFFF_FFFF - 64 {
        cap.wrapping_sub(64)
    } else {
        0xFFFF_FFFF - 64
    };
    let max_slab: u64 = if cap < MAX_PATH_SLAB_BYTES {
        cap
    } else {
        MAX_PATH_SLAB_BYTES
    };
    let mut idx: u64 = idx0;
    let mut pos: u64 = pos0;
    let mut used: u64 = used0;
    let mut pa: u64 = pa0;
    let mut pl: u64 = pl0;
    let mut sorted: bool = sorted0;
    let mut prev_w = &bytes[pa as usize..pa.wrapping_add(64) as usize];
    while idx < total && pos <= safe_lim && used <= cap_lim {
        let rec = &bytes[pos as usize..pos.wrapping_add(win) as usize];
        let flags: u16 = load_u16_be(rec, header.wrapping_sub(2));
        let hint: u64 = (flags & FLAG_NAME_MASK) as u64;
        if hint == 0 {
            break;
        }
        let mut ext: u16 = 0;
        let mut p_off: u64 = header;
        if (flags & FLAG_EXTENDED) != 0 {
            if !ext_ok {
                break;
            }
            ext = load_u16_be(rec, header);
            if (ext & (EXT_SKIP_WORKTREE | EXT_INTENT_TO_ADD)) != ext {
                break;
            }
            p_off = header.wrapping_add(2);
        }
        let keep_entry: bool = (flags & stage_mask) == 0 && (ext & reject_ext) == 0;
        if keep_entry && (used > max_slab || hint > max_slab.wrapping_sub(used)) {
            break;
        }
        if hint > 64 {
            let at: u64 = pos.wrapping_add(p_off);
            if hint >= NAME_SATURATED
                || hint >= limit.wrapping_sub(at)
                || bytes[at.wrapping_add(hint) as usize] != 0
            {
                break;
            }
            let padded: u64 = p_off.wrapping_add(hint).wrapping_add(8) & 0xFFFF_FFFF_FFFF_FFF8;
            if padded > limit.wrapping_sub(pos) {
                break;
            }
            let mode: u32 = load_u32_be(rec, 24);
            if (mode & MODE_KIND_MASK) == MODE_DIR
                || (rec[p_off.wrapping_add(1) as usize] == 58
                    && (rec[p_off as usize] | 32).wrapping_sub(97) <= 25)
            {
                break;
            }
            if scan_plain_rest(bytes, at, hint, 1, 0, 0) == SCAN_SLOW {
                break;
            }
            if keep_entry {
                rt::bytes::buf_copy(paths, used, bytes, at, hint);
                entries.push(make_entry(
                    rec,
                    used,
                    hint,
                    mode,
                    flags,
                    ext,
                    (flags.wrapping_shr(FLAG_STAGE_SHIFT as u32) & 3) as u8,
                ));
                used = used.wrapping_add(hint);
            }
            if sorted && pl > 0 && !cmp_bytes_le(bytes, pa, pl, at, hint) {
                sorted = false;
            }
            pa = at;
            pl = hint;
            prev_w = &bytes[at as usize..at.wrapping_add(64) as usize];
            pos = pos.wrapping_add(padded);
            idx = idx.wrapping_add(1);
            continue;
        }
        if rec[p_off.wrapping_add(hint) as usize] != 0 {
            break;
        }
        let mode: u32 = load_u32_be(rec, 24);
        let cw = &rec[p_off as usize..p_off.wrapping_add(64) as usize];
        if (mode & MODE_KIND_MASK) == MODE_DIR
            || (hint >= 2 && cw[1] == 58 && (cw[0] | 32).wrapping_sub(97) <= 25)
        {
            break;
        }
        let v0: U8x32 = U8x32::load(cw, 0);
        if hint <= 32 {
            let k0: u32 = hint as u32;
            let r0: u64 =
                chunk32_slashes(v0, 0xFFFF_FFFFu32.wrapping_shr(32u32.wrapping_sub(k0)), 1);
            if r0 == SCAN_SLOW || ((r0 as u32).wrapping_shr(k0.wrapping_sub(1)) & 1) != 0 {
                break;
            }
            if keep_entry {
                rt::bytes::buf_copy(paths, used, cw, 0, 32);
            }
            if sorted && pl > 0 {
                let d0: u32 = !U8x32::load(prev_w, 0).eq(v0).bitmask();
                if (if d0 != 0 {
                    cmp_diff32_gt(prev_w, cw, 0, d0, pl, hint)
                } else {
                    pl > hint
                }) {
                    sorted = false;
                }
            }
        } else {
            let r0: u64 = chunk32_slashes(v0, 0xFFFF_FFFF, 1);
            if r0 == SCAN_SLOW {
                break;
            }
            let v1: U8x32 = U8x32::load(cw, 32);
            let k1: u32 = hint.wrapping_sub(32) as u32;
            let r1: u64 = chunk32_slashes(
                v1,
                0xFFFF_FFFFu32.wrapping_shr(32u32.wrapping_sub(k1)),
                r0 as u32 >> 31u32,
            );
            if r1 == SCAN_SLOW || ((r1 as u32).wrapping_shr(k1.wrapping_sub(1)) & 1) != 0 {
                break;
            }
            if keep_entry {
                rt::bytes::buf_copy(paths, used, cw, 0, 64);
            }
            if sorted && pl > 0 {
                let d0: u32 = !U8x32::load(prev_w, 0).eq(v0).bitmask();
                if d0 != 0 {
                    if cmp_diff32_gt(prev_w, cw, 0, d0, pl, hint) {
                        sorted = false;
                    }
                } else if pl > 32 {
                    let d1: u32 = !U8x32::load(prev_w, 32).eq(v1).bitmask();
                    if (if d1 != 0 {
                        cmp_diff32_gt(prev_w, cw, 32, d1, pl, hint)
                    } else {
                        pl > hint
                    }) {
                        sorted = false;
                    }
                }
            }
        }
        if keep_entry {
            entries.push(make_entry(
                rec,
                used,
                hint,
                mode,
                flags,
                ext,
                (flags.wrapping_shr(FLAG_STAGE_SHIFT as u32) & 3) as u8,
            ));
            used = used.wrapping_add(hint);
        }
        pa = pos.wrapping_add(p_off);
        pl = hint;
        prev_w = cw;
        pos = pos.wrapping_add(p_off.wrapping_add(hint).wrapping_add(8) & 0xFFFF_FFFF_FFFF_FFF8);
        idx = idx.wrapping_add(1);
    }
    (idx, pos, used, pa, pl, sorted)
}

#[cold]
pub(crate) fn parse_v23_other(
    bytes: &[u8],
    limit: u64,
    version: u32,
    header: u64,
    oid_len: u64,
    keep_oids: bool,
    pos: u64,
    used0: u64,
    cap0: u64,
    pa: u64,
    pl: u64,
    sorted0: bool,
    reject_stage: bool,
    reject_ext: u16,
    entries: &mut Vec<Entry>,
    paths: &mut Vec<u8>,
    oids: &mut Vec<u8>,
    stat_meta: &mut Vec<StatMeta>,
) -> Result<(u64, u64, u64, u64, u64, bool, PathKind), Error> {
    let es: u64 = pos;
    if header > limit.wrapping_sub(pos) {
        return Err(Error::Truncated(pos));
    }
    let hdr = &bytes[pos as usize..pos.wrapping_add(header) as usize];
    if hdr.len() < 62 {
        return Err(Error::Truncated(pos));
    }
    let (flags, ext, at): (u16, u16, u64) = read_flags(bytes, hdr, es, limit, version)?;
    let mode: u32 = load_u32_be(hdr, 24);
    let stage: u8 = (flags.wrapping_shr(FLAG_STAGE_SHIFT as u32) & 3) as u8;
    let keep_entry: bool = !(reject_stage && stage != 0) && (ext & reject_ext) == 0;
    let mut cap: u64 = cap0;
    paths.truncate(used0 as usize);
    let end: u64 = rt::bytes::find_byte(bytes, at, limit, 0);
    if end >= limit {
        return Err(Error::Truncated(at));
    }
    let plen: u64 = end.wrapping_sub(at);
    check_path(if keep_entry { used0 } else { 0 }, plen, flags, es)?;
    let entry: Entry = make_entry(hdr, used0, plen, mode, flags, ext, stage);
    let kind: PathKind = check_path_kind(&bytes[at as usize..end as usize], 0, entry, es)?;
    let padded: u64 =
        at.wrapping_sub(es).wrapping_add(plen).wrapping_add(8) & 0xFFFF_FFFF_FFFF_FFF8;
    if padded > limit.wrapping_sub(es) {
        return Err(Error::Truncated(es));
    }
    let sorted: bool = sorted0 && (pl == 0 || (plen > 0 && cmp_bytes_le(bytes, pa, pl, at, plen)));
    if keep_entry {
        if plen.wrapping_add(64) > cap.wrapping_sub(used0) {
            cap = grow_paths(paths, cap, used0, plen.wrapping_add(64), 0, 0);
        }
        if plen > 0 {
            rt::bytes::buf_copy(paths, used0, bytes, at, plen);
        }
        entries.push(entry);
        if keep_oids {
            oids.extend_from_slice(&hdr[40..40u64.wrapping_add(oid_len) as usize]);
            stat_meta.push(read_stat_meta(hdr));
        }
        return Ok((
            es.wrapping_add(padded),
            used0.wrapping_add(plen),
            cap,
            at,
            plen,
            sorted,
            kind,
        ));
    }
    Ok((es.wrapping_add(padded), used0, cap, at, plen, sorted, kind))
}

pub(crate) fn parse_v23(
    bytes: &[u8],
    limit: u64,
    version: u32,
    count: u32,
    header: u64,
    oid_len: u64,
    entries_cap0: u64,
    cap0: u64,
    opts: Options,
) -> Result<(ParseState, Vec<Entry>, Vec<u8>, Vec<u8>, Vec<StatMeta>), Error> {
    if limit > bytes.len() as u64 {
        return Err(Error::Truncated(limit));
    }
    let keep_oids: bool = opts.include_oids;
    let mut entries: Vec<Entry> = Vec::with_capacity(entries_cap0 as usize);
    let mut paths: Vec<u8> = Vec::<u8>::with_capacity(cap0 as usize);
    let mut oids: Vec<u8> = if keep_oids {
        Vec::<u8>::with_capacity(entries_cap0.wrapping_mul(oid_len) as usize)
    } else {
        Vec::new()
    };
    let mut stat_meta: Vec<StatMeta> = if keep_oids {
        Vec::with_capacity(entries_cap0 as usize)
    } else {
        Vec::new()
    };
    let reject_stage: bool = matches!(opts.stages, StagePolicy::Stage0);
    let reject_ext: u16 = opts_reject_ext(opts);
    let stage_mask: u16 = if reject_stage { 0x3000 } else { 0 };
    let ext_ok: bool = version >= 3;
    let is_s1: bool = header == 62;
    let mut pos: u64 = 12;
    let mut used: u64 = 0;
    let mut cap: u64 = cap0;
    let mut pa: u64 = 0;
    let mut pl: u64 = 0;
    let mut sorted: bool = true;
    let mut sparse: Option<u64> = None;
    let mut split: Option<u64> = None;
    let total: u64 = count as u64;
    let mut idx: u64 = 0;
    let mut ecap: u64 = entries_cap0;
    while idx < total {
        if ecap == MAX_INIT_ENTRIES && idx >= ecap {
            ecap = grow_entries(&mut entries, idx, total, limit.wrapping_sub(pos), header);
        }
        let run_end: u64 = if ecap < total && ecap == MAX_INIT_ENTRIES {
            ecap
        } else {
            total
        };
        if !keep_oids && cap >= 64 && used <= cap.wrapping_sub(64) {
            let (ni, np, nu, npa, npl, ns): (u64, u64, u64, u64, u64, bool) = if is_s1 {
                parse_v23_run_h(
                    bytes,
                    limit,
                    62,
                    ext_ok,
                    stage_mask,
                    reject_ext,
                    idx,
                    run_end,
                    pos,
                    used,
                    cap,
                    pa,
                    pl,
                    sorted,
                    &mut paths,
                    &mut entries,
                )
            } else {
                parse_v23_run_h(
                    bytes,
                    limit,
                    74,
                    ext_ok,
                    stage_mask,
                    reject_ext,
                    idx,
                    run_end,
                    pos,
                    used,
                    cap,
                    pa,
                    pl,
                    sorted,
                    &mut paths,
                    &mut entries,
                )
            };
            idx = ni;
            pos = np;
            used = nu;
            pa = npa;
            pl = npl;
            sorted = ns;
        }
        if idx >= total {
            break;
        }
        if ecap == MAX_INIT_ENTRIES && idx >= ecap {
            ecap = grow_entries(&mut entries, idx, total, limit.wrapping_sub(pos), header);
            continue;
        }
        if idx > 0 && (cap == 0 || cap.wrapping_sub(used) < 64) {
            cap = grow_paths(&mut paths, cap, used, 128, idx, total);
            continue;
        }
        let (np, nu, nc, npa, npl, ns, kind) = parse_v23_other(
            bytes,
            limit,
            version,
            header,
            oid_len,
            keep_oids,
            pos,
            used,
            cap,
            pa,
            pl,
            sorted,
            reject_stage,
            reject_ext,
            &mut entries,
            &mut paths,
            &mut oids,
            &mut stat_meta,
        )?;
        if matches!(kind, PathKind::SparseDir) && matches!(sparse, None) {
            sparse = Some(pos);
        } else if matches!(kind, PathKind::SplitReplace) && matches!(split, None) {
            split = Some(pos);
        }
        pos = np;
        used = nu;
        cap = nc;
        pa = npa;
        pl = npl;
        sorted = ns;
        idx = idx.wrapping_add(1);
    }
    paths.truncate(used as usize);
    Ok((
        ParseState {
            pos,
            sorted,
            sparse,
            split,
        },
        entries,
        paths,
        oids,
        stat_meta,
    ))
}

/// Byte offset immediately after the last `'/'` in `buf[off..off+keep]`, or `0` if none.
#[inline(always)]
pub(crate) fn last_slash_after_in(buf: &[u8], off: u64, keep: u64) -> u64 {
    if keep == 0 {
        return 0;
    }
    if buf[off.wrapping_add(keep).wrapping_sub(1) as usize] == 47 {
        return keep;
    }
    if keep >= 32 {
        let sm: u32 = U8x32::load(buf, off.wrapping_add(keep).wrapping_sub(32) as usize)
            .eq(U8x32::splat(47))
            .bitmask();
        if sm != 0 {
            return keep.wrapping_sub(sm.leading_zeros() as u32 as u64);
        }
        return rfind_slash_cold(buf, off, keep.wrapping_sub(32));
    }
    rfind_slash_cold(buf, off, keep.wrapping_sub(1))
}

#[cold]
pub(crate) fn rfind_slash_cold(buf: &[u8], off: u64, keep: u64) -> u64 {
    if keep == 0 {
        return 0;
    }
    if keep >= 16 {
        return match rt::bytes::rfind_byte(&buf[off as usize..off.wrapping_add(keep) as usize], 47)
        {
            Some(idx) => idx.wrapping_add(1),
            None => 0,
        };
    }
    let mut s: u64 = keep;
    while s > 0 && buf[off.wrapping_add(s).wrapping_sub(1) as usize] != 47 {
        s = s.wrapping_sub(1);
    }
    s
}

/// Copies a v4 path into `prev_buf` when an entry is dropped so filtered paths never enter `paths`.
#[cold]
pub(crate) fn update_prev_buf(
    bytes: &[u8],
    after: u64,
    suffix: u64,
    keep: u64,
    pv: V4Prev,
    paths: &Vec<u8>,
    prev_buf: &mut Vec<u8>,
) {
    if pv.in_slab {
        prev_buf.truncate(0);
        if keep > 0 {
            prev_buf.extend_from_slice(&paths[pv.off as usize..pv.off.wrapping_add(keep) as usize]);
        }
    } else {
        prev_buf.truncate(keep as usize);
    }
    if suffix > 0 {
        prev_buf.extend_from_slice(&bytes[after as usize..after.wrapping_add(suffix) as usize]);
    }
}

#[inline(always)]
pub(crate) fn parse_v4_run_h(
    bytes: &[u8],
    limit: u64,
    header: u64,
    bad_flags: u16,
    idx0: u64,
    total: u64,
    pos0: u64,
    used0: u64,
    cap: u64,
    pv_off0: u64,
    pv_len0: u64,
    pv_sa0: u64,
    pv_dot0: bool,
    sorted0: bool,
    paths: &mut Vec<u8>,
    entries: &mut Vec<Entry>,
) -> Result<(u64, u64, u64, u64, u64, u64, bool, bool), Error> {
    let win: u64 = header.wrapping_add(34);
    if limit < win || cap < 96 {
        return Ok((
            idx0, pos0, used0, pv_off0, pv_len0, pv_sa0, pv_dot0, sorted0,
        ));
    }
    let safe_lim: u64 = limit.wrapping_sub(win);
    let max_slab: u64 = if cap < MAX_PATH_SLAB_BYTES {
        cap
    } else {
        MAX_PATH_SLAB_BYTES
    };
    let mut idx: u64 = idx0;
    let mut pos: u64 = pos0;
    let mut used: u64 = used0;
    let mut pv_off: u64 = pv_off0;
    let mut pv_len: u64 = pv_len0;
    let mut pv_sa: u64 = pv_sa0;
    let mut pv_dot: bool = pv_dot0;
    let mut sorted: bool = sorted0;
    while idx < total && pos <= safe_lim {
        let rec = &bytes[pos as usize..pos.wrapping_add(win) as usize];
        let flags: u16 = load_u16_be(rec, header.wrapping_sub(2));
        let b0: u8 = rec[header as usize];
        if (flags & bad_flags) != 0 || b0 >= 0x80 {
            break;
        }
        let strip: u64 = b0 as u64;
        if strip > pv_len {
            return Err(Error::BadPath(pos.wrapping_add(header)));
        }
        let keep: u64 = pv_len.wrapping_sub(strip);
        let hint: u64 = (flags & FLAG_NAME_MASK) as u64;
        if keep < 2 || hint < keep || hint >= NAME_SATURATED {
            break;
        }
        let suffix: u64 = hint.wrapping_sub(keep);
        if suffix > 32 || rec[header.wrapping_add(1).wrapping_add(suffix) as usize] != 0 {
            break;
        }
        let mode: u32 = load_u32_be(rec, 24);
        if (mode & MODE_KIND_MASK) == MODE_DIR {
            break;
        }
        if used > max_slab || hint.wrapping_add(64) > max_slab.wrapping_sub(used) {
            break;
        }
        let sl = &*paths;
        let mut base_sa: u64 = pv_sa;
        let mut base_dot: bool = pv_dot;
        if keep < pv_sa {
            base_sa = last_slash_after_in(sl, pv_off, keep);
            base_dot = base_sa < keep && sl[pv_off.wrapping_add(base_sa) as usize] == 46;
        }
        if base_dot && keep > base_sa && keep.wrapping_sub(base_sa) <= 4 {
            break;
        }
        let mut new_sa: u64 = SCAN_SLOW;
        if suffix == 0 {
            if keep > base_sa {
                new_sa = base_sa;
            }
        } else {
            let ps0: u32 = if keep == base_sa { 1 } else { 0 };
            let k: u32 = suffix as u32;
            let r: u64 = chunk32_slashes(
                U8x32::load(rec, header.wrapping_add(1) as usize),
                0xFFFF_FFFFu32.wrapping_shr(32u32.wrapping_sub(k)),
                ps0,
            );
            if r != SCAN_SLOW && ((r as u32).wrapping_shr(k.wrapping_sub(1)) & 1) == 0 {
                let sm: u32 = r as u32;
                new_sa = if sm != 0 {
                    keep.wrapping_add(32u64.wrapping_sub(sm.leading_zeros() as u32 as u64))
                } else {
                    base_sa
                };
            }
        }
        if new_sa == SCAN_SLOW {
            break;
        }
        if sorted
            && strip > 0
            && (suffix == 0
                || sl[pv_off.wrapping_add(keep) as usize] >= rec[header.wrapping_add(1) as usize])
        {
            sorted = false;
        }
        if keep <= 32 && pv_off.wrapping_add(32) <= sl.len() as u64 {
            rt::bytes::buf_copy_within(paths, used, pv_off, 32);
        } else if keep <= 64 && pv_off.wrapping_add(64) <= sl.len() as u64 {
            rt::bytes::buf_copy_within(paths, used, pv_off, 64);
        } else {
            rt::bytes::buf_copy_within(paths, used, pv_off, keep);
        }
        if suffix > 0 {
            rt::bytes::buf_copy(
                paths,
                used.wrapping_add(keep),
                rec,
                header.wrapping_add(1),
                32,
            );
        }
        entries.push(make_entry(
            rec,
            used,
            hint,
            mode,
            flags,
            0,
            (flags.wrapping_shr(FLAG_STAGE_SHIFT as u32) & 3) as u8,
        ));
        pv_off = used;
        used = used.wrapping_add(hint);
        pv_len = hint;
        pv_sa = new_sa;
        pv_dot = new_sa == base_sa && keep > base_sa && base_dot;
        pos = pos.wrapping_add(header.wrapping_add(2).wrapping_add(suffix));
        idx = idx.wrapping_add(1);
    }
    paths.truncate(used as usize);
    Ok((idx, pos, used, pv_off, pv_len, pv_sa, pv_dot, sorted))
}

pub(crate) fn parse_v4_other(
    bytes: &[u8],
    limit: u64,
    header: u64,
    oid_len: u64,
    keep_oids: bool,
    pos: u64,
    used0: u64,
    pv0: V4Prev,
    sorted0: bool,
    reject_stage: bool,
    reject_ext: u16,
    done: u64,
    total: u64,
    entries: &mut Vec<Entry>,
    paths: &mut Vec<u8>,
    prev_buf: &mut Vec<u8>,
    oids: &mut Vec<u8>,
    stat_meta: &mut Vec<StatMeta>,
) -> Result<(u64, u64, V4Prev, bool, PathKind), Error> {
    let es: u64 = pos;
    let blen: u64 = bytes.len() as u64;
    if header > limit.wrapping_sub(pos) {
        return Err(Error::Truncated(pos));
    }
    let hdr = &bytes[pos as usize..pos.wrapping_add(header) as usize];
    if hdr.len() < 62 {
        return Err(Error::Truncated(pos));
    }
    let (flags, ext, at): (u16, u16, u64) = read_flags(bytes, hdr, es, limit, 4)?;
    if at >= limit {
        return Err(Error::BadPath(at));
    }
    let b0: u8 = bytes[at as usize];
    let mut strip: u64 = b0 as u64;
    let mut after: u64 = at.wrapping_add(1);
    if b0 >= 0x80 {
        let Some((sv, sa)) = decode_varint(bytes, at, limit) else {
            return Err(Error::BadPath(at));
        };
        strip = sv;
        after = sa;
    }
    if strip > pv0.len {
        return Err(Error::BadPath(at));
    }
    let keep: u64 = pv0.len.wrapping_sub(strip);
    let mode: u32 = load_u32_be(hdr, 24);
    let stage: u8 = (flags.wrapping_shr(FLAG_STAGE_SHIFT as u32) & 3) as u8;
    let keep_entry: bool = !(reject_stage && stage != 0) && (ext & reject_ext) == 0;
    let hint: u64 = (flags & FLAG_NAME_MASK) as u64;
    if keep >= 2
        && hint >= keep
        && hint < NAME_SATURATED
        && (mode & MODE_KIND_MASK) != MODE_DIR
        && (!keep_entry || used0 <= MAX_PATH_SLAB_BYTES.wrapping_sub(hint))
    {
        let suffix: u64 = hint.wrapping_sub(keep);
        if suffix < limit.wrapping_sub(after) && bytes[after.wrapping_add(suffix) as usize] == 0 {
            let mut base_sa: u64 = pv0.sa;
            let mut base_dot: bool = pv0.tail_dot;
            let sl = if pv0.in_slab {
                &paths[..]
            } else {
                &prev_buf[..]
            };
            let po: u64 = if pv0.in_slab { pv0.off } else { 0 };
            if keep < pv0.sa {
                base_sa = last_slash_after_in(sl, po, keep);
                base_dot = base_sa < keep && sl[po.wrapping_add(base_sa) as usize] == 46;
            }
            if !(base_dot && keep > base_sa && keep.wrapping_sub(base_sa) <= 4) {
                let mut new_sa: u64 = SCAN_SLOW;
                if suffix == 0 {
                    if keep > base_sa {
                        new_sa = base_sa;
                    }
                } else {
                    let ps0: u32 = if keep == base_sa { 1 } else { 0 };
                    if suffix <= 32 && blen >= 32 && after <= blen.wrapping_sub(32) {
                        let k: u32 = suffix as u32;
                        let r: u64 = chunk32_slashes(
                            U8x32::load(bytes, after as usize),
                            0xFFFF_FFFFu32.wrapping_shr(32u32.wrapping_sub(k)),
                            ps0,
                        );
                        if r != SCAN_SLOW && ((r as u32).wrapping_shr(k.wrapping_sub(1)) & 1) == 0 {
                            let sm: u32 = r as u32;
                            new_sa = if sm != 0 {
                                keep.wrapping_add(
                                    32u64.wrapping_sub(sm.leading_zeros() as u32 as u64),
                                )
                            } else {
                                base_sa
                            };
                        }
                    } else {
                        new_sa = scan_plain_rest(bytes, after, suffix, ps0, keep, base_sa);
                    }
                }
                if new_sa != SCAN_SLOW {
                    let sorted: bool = sorted0
                        && (strip == 0
                            || (suffix > 0
                                && sl[po.wrapping_add(keep) as usize] < bytes[after as usize]));
                    let mut cap: u64 = pv0.cap;
                    let dot: bool = new_sa == base_sa && keep > base_sa && base_dot;
                    if keep_entry {
                        if hint.wrapping_add(96) > cap.wrapping_sub(used0) {
                            cap = grow_paths(paths, cap, used0, hint.wrapping_add(96), done, total);
                        }
                        if pv0.in_slab {
                            rt::bytes::buf_copy_within(paths, used0, pv0.off, keep);
                        } else {
                            rt::bytes::buf_copy(paths, used0, prev_buf, 0, keep);
                        }
                        if suffix > 0 {
                            rt::bytes::buf_copy(
                                paths,
                                used0.wrapping_add(keep),
                                bytes,
                                after,
                                suffix,
                            );
                        }
                        entries.push(make_entry(hdr, used0, hint, mode, flags, ext, stage));
                        if keep_oids {
                            oids.extend_from_slice(&hdr[40..40u64.wrapping_add(oid_len) as usize]);
                            stat_meta.push(read_stat_meta(hdr));
                        }
                        return Ok((
                            after.wrapping_add(suffix).wrapping_add(1),
                            used0.wrapping_add(hint),
                            V4Prev {
                                in_slab: true,
                                off: used0,
                                len: hint,
                                sa: new_sa,
                                tail_dot: dot,
                                cap,
                            },
                            sorted,
                            PathKind::Normal,
                        ));
                    }
                    update_prev_buf(bytes, after, suffix, keep, pv0, paths, prev_buf);
                    return Ok((
                        after.wrapping_add(suffix).wrapping_add(1),
                        used0,
                        V4Prev {
                            in_slab: false,
                            off: 0,
                            len: hint,
                            sa: new_sa,
                            tail_dot: dot,
                            cap,
                        },
                        sorted,
                        PathKind::Normal,
                    ));
                }
            }
        }
    }
    let end: u64 = rt::bytes::find_byte(bytes, after, limit, 0);
    if end >= limit {
        return Err(Error::Truncated(after));
    }
    let suffix: u64 = end.wrapping_sub(after);
    let plen: u64 = keep.wrapping_add(suffix);
    check_path(if keep_entry { used0 } else { 0 }, plen, flags, es)?;
    let mut sorted: bool = sorted0;
    if sorted
        && strip > 0
        && (suffix == 0
            || (if pv0.in_slab {
                paths[pv0.off.wrapping_add(keep) as usize]
            } else {
                prev_buf[keep as usize]
            }) >= bytes[after as usize])
    {
        sorted = false;
    }
    let entry: Entry = make_entry(hdr, used0, plen, mode, flags, ext, stage);
    let mut cap: u64 = pv0.cap;
    if keep_entry {
        if plen.wrapping_add(96) > cap.wrapping_sub(used0) {
            cap = grow_paths(paths, cap, used0, plen.wrapping_add(96), done, total);
        }
        if pv0.in_slab {
            if keep > 0 {
                rt::bytes::buf_copy_within(paths, used0, pv0.off, keep);
            }
        } else if keep > 0 {
            rt::bytes::buf_copy(paths, used0, prev_buf, 0, keep);
        }
        if suffix > 0 {
            rt::bytes::buf_copy(paths, used0.wrapping_add(keep), bytes, after, suffix);
        }
        let sl = &*paths;
        let base_sa: u64 = if keep == 0 {
            0
        } else if keep >= pv0.sa {
            pv0.sa
        } else {
            last_slash_after_in(sl, used0, keep)
        };
        let kind: PathKind = check_path_kind_sa(
            &sl[used0 as usize..used0.wrapping_add(plen) as usize],
            keep,
            base_sa,
            entry,
            es,
        )?;
        let tail_sa: u64 = last_slash_after_in(sl, used0.wrapping_add(keep), suffix);
        let sa: u64 = if tail_sa > 0 {
            keep.wrapping_add(tail_sa)
        } else {
            base_sa
        };
        entries.push(entry);
        if keep_oids {
            oids.extend_from_slice(&hdr[40..40u64.wrapping_add(oid_len) as usize]);
            stat_meta.push(read_stat_meta(hdr));
        }
        return Ok((
            end.wrapping_add(1),
            used0.wrapping_add(plen),
            V4Prev {
                in_slab: true,
                off: used0,
                len: plen,
                sa,
                tail_dot: sa < plen && sl[used0.wrapping_add(sa) as usize] == 46,
                cap,
            },
            sorted,
            kind,
        ));
    }
    update_prev_buf(bytes, after, suffix, keep, pv0, paths, prev_buf);
    let sl = &*prev_buf;
    let base_sa: u64 = if keep == 0 {
        0
    } else if keep >= pv0.sa {
        pv0.sa
    } else {
        last_slash_after_in(sl, 0, keep)
    };
    let kind: PathKind = check_path_kind_sa(sl, keep, base_sa, entry, es)?;
    let tail_sa: u64 = last_slash_after_in(sl, keep, suffix);
    let sa: u64 = if tail_sa > 0 {
        keep.wrapping_add(tail_sa)
    } else {
        base_sa
    };
    Ok((
        end.wrapping_add(1),
        used0,
        V4Prev {
            in_slab: false,
            off: 0,
            len: plen,
            sa,
            tail_dot: sa < plen && sl[sa as usize] == 46,
            cap,
        },
        sorted,
        kind,
    ))
}

pub(crate) fn parse_v4(
    bytes: &[u8],
    limit: u64,
    count: u32,
    header: u64,
    oid_len: u64,
    entries_cap0: u64,
    cap0: u64,
    opts: Options,
) -> Result<(ParseState, Vec<Entry>, Vec<u8>, Vec<u8>, Vec<StatMeta>), Error> {
    if limit > bytes.len() as u64 {
        return Err(Error::Truncated(limit));
    }
    let keep_oids: bool = opts.include_oids;
    let mut entries: Vec<Entry> = Vec::with_capacity(entries_cap0 as usize);
    let mut paths: Vec<u8> = Vec::<u8>::with_capacity(cap0 as usize);
    let mut oids: Vec<u8> = if keep_oids {
        Vec::<u8>::with_capacity(entries_cap0.wrapping_mul(oid_len) as usize)
    } else {
        Vec::new()
    };
    let mut stat_meta: Vec<StatMeta> = if keep_oids {
        Vec::with_capacity(entries_cap0 as usize)
    } else {
        Vec::new()
    };
    let reject_stage: bool = matches!(opts.stages, StagePolicy::Stage0);
    let reject_ext: u16 = opts_reject_ext(opts);
    let bad_flags: u16 = if reject_stage { 0x7000 } else { FLAG_EXTENDED };
    let mut pos: u64 = 12;
    let mut used: u64 = 0;
    let mut cap: u64 = cap0;
    let mut sorted: bool = true;
    let mut sparse: Option<u64> = None;
    let mut split: Option<u64> = None;
    let mut in_slab: bool = true;
    let mut pv_off: u64 = 0;
    let mut pv_len: u64 = 0;
    let mut pv_sa: u64 = 0;
    let mut pv_dot: bool = false;
    let mut prev_buf: Vec<u8> = Vec::new();
    let total: u64 = count as u64;
    let mut idx: u64 = 0;
    let mut ecap: u64 = entries_cap0;
    let is_s1: bool = header == 62;
    while idx < total {
        if ecap == MAX_INIT_ENTRIES && idx >= ecap {
            ecap = grow_entries(&mut entries, idx, total, limit.wrapping_sub(pos), header);
        }
        let run_end: u64 = if ecap < total && ecap == MAX_INIT_ENTRIES {
            ecap
        } else {
            total
        };
        if !keep_oids && in_slab && pv_len >= 2 && cap >= 96 && used <= cap.wrapping_sub(96) {
            let (ni, np, nu, noff, nlen, nsa, ndot, ns): (
                u64,
                u64,
                u64,
                u64,
                u64,
                u64,
                bool,
                bool,
            ) = if is_s1 {
                parse_v4_run_h(
                    bytes,
                    limit,
                    62,
                    bad_flags,
                    idx,
                    run_end,
                    pos,
                    used,
                    cap,
                    pv_off,
                    pv_len,
                    pv_sa,
                    pv_dot,
                    sorted,
                    &mut paths,
                    &mut entries,
                )?
            } else {
                parse_v4_run_h(
                    bytes,
                    limit,
                    74,
                    bad_flags,
                    idx,
                    run_end,
                    pos,
                    used,
                    cap,
                    pv_off,
                    pv_len,
                    pv_sa,
                    pv_dot,
                    sorted,
                    &mut paths,
                    &mut entries,
                )?
            };
            idx = ni;
            pos = np;
            used = nu;
            pv_off = noff;
            pv_len = nlen;
            pv_sa = nsa;
            pv_dot = ndot;
            sorted = ns;
        }
        if idx >= total {
            break;
        }
        if ecap == MAX_INIT_ENTRIES && idx >= ecap {
            ecap = grow_entries(&mut entries, idx, total, limit.wrapping_sub(pos), header);
            continue;
        }
        let pv: V4Prev = V4Prev {
            in_slab,
            off: pv_off,
            len: pv_len,
            sa: pv_sa,
            tail_dot: pv_dot,
            cap,
        };
        let (np, nu, npv, ns, kind) = parse_v4_other(
            bytes,
            limit,
            header,
            oid_len,
            keep_oids,
            pos,
            used,
            pv,
            sorted,
            reject_stage,
            reject_ext,
            idx,
            total,
            &mut entries,
            &mut paths,
            &mut prev_buf,
            &mut oids,
            &mut stat_meta,
        )?;
        if matches!(kind, PathKind::SparseDir) && matches!(sparse, None) {
            sparse = Some(pos);
        } else if matches!(kind, PathKind::SplitReplace) && matches!(split, None) {
            split = Some(pos);
        }
        pos = np;
        used = nu;
        sorted = ns;
        idx = idx.wrapping_add(1);
        in_slab = npv.in_slab;
        pv_off = npv.off;
        pv_len = npv.len;
        pv_sa = npv.sa;
        pv_dot = npv.tail_dot;
        cap = npv.cap;
    }
    paths.truncate(used as usize);
    Ok((
        ParseState {
            pos,
            sorted,
            sparse,
            split,
        },
        entries,
        paths,
        oids,
        stat_meta,
    ))
}

/// Validate a v4 prefix-compressed path whose first `keep` bytes came verbatim from a prior
/// validated entry (a path that passed `path_safe`, a sparse-directory path whose prefix before
/// its single trailing `/` passed `path_safe`, or empty when `keep == 0`). Only the boundary
/// segment containing `keep` and the appended suffix need scanning (plus the drive-prefix check
/// whenever `keep <= 1`).
pub(crate) fn path_safe_v4_sa(p: &[u8], keep: u64, base_sa: u64) -> bool {
    if keep == 0 {
        return path_safe(p);
    }
    if keep <= 1 && p.len() >= 2 && p[1] == 58 {
        let c: u8 = p[0];
        if (c >= 65 && c <= 90) || (c >= 97 && c <= 122) {
            return false;
        }
    }
    path_safe_scan(p, base_sa, keep)
}

#[inline(always)]
pub(crate) fn path_safe_scan(p: &[u8], start0: u64, from: u64) -> bool {
    let mut start: u64 = start0;
    let mut i: u64 = from;
    let n: u64 = p.len() as u64;
    while i < n && n - i >= 16 {
        let hit: u64 = rt::bytes::find_byte3(p, i, n, 0, 92, 47);
        if hit >= n {
            return !segment_bad(&p[start as usize..n as usize]);
        }
        if p[hit as usize] != 47 {
            return false;
        }
        if segment_bad(&p[start as usize..hit as usize]) {
            return false;
        }
        start = hit + 1;
        i = start;
    }
    while i < n {
        let c: u8 = p[i as usize];
        if c == 0 || c == 92 {
            return false;
        }
        if c == 47 {
            if segment_bad(&p[start as usize..i as usize]) {
                return false;
            }
            start = i + 1;
        }
        i += 1;
    }
    !segment_bad(&p[start as usize..n as usize])
}

/// Whether `p` is a relative path that can never leave the worktree on either host flavor: no
/// leading separator, no empty, `.`, `..` or exact `.git` segment, no NUL or backslash, and no
/// Windows drive prefix. A tracked path is always `/`-separated in the index, so a backslash would
/// become a separator (and `..\\` an escape) on Windows.
pub(crate) fn path_safe(p: &[u8]) -> bool {
    if p.is_empty() || p[0] == 47 {
        return false;
    }
    if p.len() >= 2 && p[1] == 58 {
        let c: u8 = p[0];
        if (c >= 65 && c <= 90) || (c >= 97 && c <= 122) {
            return false;
        }
    }
    path_safe_scan(p, 0, 0)
}

/// Whether a single path segment is forbidden: empty, `.`, `..` or exact `.git`.
pub(crate) fn segment_bad(seg: &[u8]) -> bool {
    if seg.is_empty() {
        return true;
    }
    if seg.len() == 1 && seg[0] == 46 {
        return true;
    }
    if seg.len() == 2 && seg[0] == 46 && seg[1] == 46 {
        return true;
    }
    seg.len() == 4 && seg[0] == 46 && seg[1] == 103 && seg[2] == 105 && seg[3] == 116
}

/// First byte offset where `bytes[at..at + fmt.checksum()]` disagrees with the recomputed hash over
/// `bytes[0..at]`, or `None` when the trailing checksum matches. Callers prove
/// `at + fmt.checksum() <= bytes.len()`.
pub(crate) fn checksum_mismatch(
    bytes: &[u8],
    at: u64,
    fmt: crate::git::ObjectFormat,
) -> Option<u64> {
    if matches!(fmt, crate::git::ObjectFormat::Sha256) {
        let got: [u8; 32] = rt::crypto::sha256(&bytes[..at as usize]);
        for i in 0..32u64 {
            if bytes[(at + i) as usize] != got[i as usize] {
                return Some(at + i);
            }
        }
    } else {
        let got: [u8; 20] = rt::crypto::sha1(&bytes[..at as usize]);
        for i in 0..20u64 {
            if bytes[(at + i) as usize] != got[i as usize] {
                return Some(at + i);
            }
        }
    }
    None
}

/// Recomputes the trailing hash over everything before it (SHA-1 for v2-v4 in a normal
/// repository, SHA-256 under `extensions.objectFormat = sha256`) and refuses the first byte that
/// differs. The extension scan already proved `at` is `bytes.len() - fmt.checksum()`.
pub(crate) fn verify_checksum(
    bytes: &[u8],
    at: u64,
    fmt: crate::git::ObjectFormat,
) -> Result<(), Error> {
    if let Some(bad) = checksum_mismatch(bytes, at, fmt) {
        return Err(Error::BadChecksum(bad));
    };
    Ok(())
}

/// `S_IFMT` (`0170000`): file-type bits of an index entry's `mode`.
pub(crate) const MODE_KIND_MASK: u32 = 0xF000;

/// `S_IFDIR` (`040000`): exact mode carried by sparse-directory entries under `sdir`.
pub(crate) const MODE_DIR: u32 = 0x4000;

/// Mandatory extension signatures authorizing deferred entry paths: `sdir` (sparse-directory
/// entries ending in `/`) and `link` (empty-name split-index replacements).
pub(crate) const EXT_SDIR: u32 = 0x7364_6972;

pub(crate) const EXT_LINK: u32 = 0x6C69_6E6B;

/// How an entry's path passed validation: safe as-is, or permitted only when the matching mandatory
/// extension (`sdir` or `link`) is authenticated after extension framing and checksum verification.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PathKind {
    Normal,
    SparseDir,
    SplitReplace,
}

/// Accepts a safe relative path for a non-directory mode, a sparse-directory entry (exact mode
/// `040000`, skip-worktree, and a safe relative prefix followed by one trailing `/`), or an empty
/// split-index replacement name (whose zero length hint [[check_path]] already verified). Any
/// non-empty directory-mode (`S_IFDIR`) entry without the complete sparse-directory shape fails
/// `BadPath` immediately instead of passing as an ordinary tracked file. `keep` is the leading
/// byte count copied verbatim from the previous validated entry (`0` for v2/v3 or a fresh v4 path).
pub(crate) fn check_path_kind(
    p: &[u8],
    keep: u64,
    entry: Entry,
    at: u64,
) -> Result<PathKind, Error> {
    let base_sa: u64 = if keep == 0 {
        0
    } else {
        last_slash_after_in(p, 0, keep)
    };
    check_path_kind_sa(p, keep, base_sa, entry, at)
}

pub(crate) fn check_path_kind_sa(
    p: &[u8],
    keep: u64,
    base_sa: u64,
    entry: Entry,
    at: u64,
) -> Result<PathKind, Error> {
    if p.is_empty() {
        return Ok(PathKind::SplitReplace);
    }
    if (entry.mode & MODE_KIND_MASK) == MODE_DIR {
        if entry.mode == MODE_DIR && entry.skip_worktree() && p.len() > 1 && p[p.len() - 1] == b'/'
        {
            let trimmed: u64 = p.len() as u64 - 1;
            let prefix_keep: u64 = if keep > trimmed { trimmed } else { keep };
            let p_sa: u64 = if prefix_keep >= base_sa {
                base_sa
            } else {
                last_slash_after_in(p, 0, prefix_keep)
            };
            if path_safe_v4_sa(&p[..trimmed as usize], prefix_keep, p_sa) {
                return Ok(PathKind::SparseDir);
            }
        }
        return Err(Error::BadPath(at));
    }
    if path_safe_v4_sa(p, keep, base_sa) {
        return Ok(PathKind::Normal);
    }
    Err(Error::BadPath(at))
}

/// Earliest deferred path offset whose corresponding mandatory extension (`sdir` or `link`) is
/// absent from `ext`.
pub(crate) fn deferred_bad_path(
    sparse: Option<u64>,
    split: Option<u64>,
    ext: ExtScan,
) -> Option<u64> {
    let bad: Option<u64> = if ext.has_sdir { None } else { sparse };
    if ext.has_link {
        return bad;
    }
    let Some(at) = split else {
        return bad;
    };
    let Some(prev) = bad else {
        return Some(at);
    };
    if at < prev { Some(at) } else { Some(prev) }
}

/// Refuses a path length no index entry may carry: one past [[MAX_PATH]], one that would exceed
/// [[MAX_PATH_SLAB_BYTES]], or one that contradicts its 12-bit length hint. An empty path must
/// still carry a zero hint and is classified by [[check_path_kind]] so split-index replacements can
/// wait for `link` verification. Version 4 checks the reconstructed path as versions 2 and 3 do.
pub(crate) fn check_path(slab_len: u64, plen: u64, flags: u16, at: u64) -> Result<(), Error> {
    if plen > MAX_PATH {
        return Err(Error::BadPath(at));
    }
    if slab_len > MAX_PATH_SLAB_BYTES || plen > MAX_PATH_SLAB_BYTES - slab_len {
        return Err(Error::BadPath(at));
    }
    let hint: u64 = (flags & FLAG_NAME_MASK) as u64;
    let want_hint: u64 = if plen >= NAME_SATURATED {
        NAME_SATURATED
    } else {
        plen
    };
    if hint != want_hint {
        return Err(Error::BadPath(at));
    };
    Ok(())
}

/// Reads git's index-v4 prefix-strip varint: `value = (value + 1) << 7 | (byte & 0x7f)` while the
/// continuation bit is set. Answers `(value, next_at)`, or `None` when the varint runs past
/// `limit` or could name a strip longer than any accepted path.
#[cold]
pub(crate) fn decode_varint(bytes: &[u8], at: u64, limit: u64) -> Option<(u64, u64)> {
    if at >= limit {
        return None;
    }
    let mut p: u64 = at;
    let mut byte: u8 = bytes[p as usize];
    p += 1;
    let mut value: u64 = (byte & 0x7F) as u64;
    while (byte & 0x80) != 0 {
        if value > MAX_PATH {
            return None;
        }
        if p >= limit {
            return None;
        }
        value = (value + 1) << 7;
        byte = bytes[p as usize];
        p += 1;
        value |= (byte & 0x7F) as u64;
    }
    if value > MAX_PATH {
        return None;
    }
    Some((value, p))
}

/// Optional `TREE` cache-tree extension signature (`"TREE"`).
pub(crate) const EXT_TREE: u32 = 0x5452_4545;

/// Maximum depth, node count, and cumulative path bytes accepted when decoding the optional `TREE` cache-tree extension.
pub(crate) const MAX_CACHE_TREE_DEPTH: u64 = 128;

pub(crate) const MAX_CACHE_TREE_NODES: u64 = 1_000_000;

pub(crate) const MAX_CACHE_TREE_BYTES: u64 = 67_108_864;

/// What one extension-area scan found: where the checksum starts, the first block whose signature
/// is not an optional extension this reader may skip (`None` when every block is one), whether
/// the mandatory `sdir` or `link` extension appeared anywhere in the area, and the byte span of
/// the optional `TREE` cache-tree extension if present.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ExtScan {
    pub(crate) end: u64,
    pub(crate) refused: Option<u32>,
    pub(crate) has_sdir: bool,
    pub(crate) has_link: bool,
    pub(crate) tree_off: u64,
    pub(crate) tree_len: u64,
}

/// Walks extension headers from `from` to `bytes.len - trailer`. `None` means the trail does not
/// decompose into whole blocks, so the checksum width was wrong or the area is malformed.
///
/// A signature that starts with an uppercase `'A'..'Z'` letter is an optional extension and is
/// skipped; every other first byte is refused — a lowercase letter is a mandatory extension this
/// reader does not implement, and a NUL, digit or punctuation byte is not a legal signature at all.
/// The scan never stops at the first refusal: every remaining block must still decompose exactly to
/// the checksum, so a garbage area is [[Error.BadExtension]], not a wrong-width guess.
pub(crate) fn scan_extensions(bytes: &[u8], from: u64, trailer: u64) -> Option<ExtScan> {
    if (bytes.len() as u64) < trailer {
        return None;
    }
    let end: u64 = bytes.len() as u64 - trailer;
    if from > end {
        return None;
    }
    let mut at: u64 = from;
    let mut refused: Option<u32> = None;
    let mut has_sdir: bool = false;
    let mut has_link: bool = false;
    let mut tree_off: u64 = 0;
    let mut tree_len: u64 = 0;
    while at < end {
        if end - at < 8 {
            return None;
        }
        let size: u64 = load_u32_be(bytes, at + 4) as u64;
        if size > end - at - 8 {
            return None;
        }
        let sig: u8 = bytes[at as usize];
        if sig < b'A' || sig > b'Z' {
            let code: u32 = load_u32_be(bytes, at);
            if matches!(refused, None) {
                refused = Some(code);
            }
            if code == EXT_SDIR {
                has_sdir = true;
            }
            if code == EXT_LINK {
                has_link = true;
            }
        } else if sig == b'T' && load_u32_be(bytes, at) == EXT_TREE && tree_len == 0 {
            tree_off = at + 8;
            tree_len = size;
        }
        at += 8 + size;
    }
    if at == end {
        Some(ExtScan {
            end,
            refused,
            has_sdir,
            has_link,
            tree_off,
            tree_len,
        })
    } else {
        None
    }
}

/// Parses an ASCII signed 32-bit decimal count from `buf[lo..hi]` (supporting `-1` for
/// invalidated cache-tree entries).
pub(crate) fn parse_ct_i32(buf: &[u8], lo: u64, hi: u64) -> Option<i32> {
    if lo >= hi || hi - lo > 11 {
        return None;
    }
    let mut p: u64 = lo;
    let mut neg: bool = false;
    if buf[p as usize] == b'-' {
        neg = true;
        p += 1;
    }
    if p >= hi {
        return None;
    }
    let mut acc: i64 = 0;
    while p < hi {
        let c: u8 = buf[p as usize];
        if c < b'0' || c > b'9' {
            return None;
        }
        acc = acc * 10 + (c - b'0') as i64;
        if acc > 0x7FFF_FFFF {
            return None;
        }
        p += 1;
    }
    let val: i64 = if neg { -acc } else { acc };
    if val < -1 || val > 0x7FFF_FFFF {
        return None;
    }
    Some(val as i32)
}

/// Parses an ASCII unsigned 32-bit decimal subtree count from `buf[lo..hi]`.
pub(crate) fn parse_ct_u32(buf: &[u8], lo: u64, hi: u64) -> Option<u32> {
    if lo >= hi || hi - lo > 10 {
        return None;
    }
    let mut acc: u64 = 0;
    for p in lo..hi {
        let c: u8 = buf[p as usize];
        if c < b'0' || c > b'9' {
            return None;
        }
        acc = acc * 10 + (c - b'0') as u64;
        if acc > 0xFFFF_FFFF {
            return None;
        }
    }
    Some(acc as u32)
}

/// Recursively decodes one `TREE` cache-tree node and its subtrees from `data[pos..]`.
/// Returns `false` on any framing or bound violation, a `"."` or `".."` segment, or a segment
/// that is not valid UTF-8, so malformed optional extensions safely fall back to an empty
/// cache-tree.
pub(crate) fn parse_cache_tree_node(
    data: &[u8],
    fmt: crate::git::ObjectFormat,
    hash_len: u64,
    parent: &str,
    depth: u64,
    budget: u64,
    used_bytes: &mut u64,
    pos: &mut u64,
    out: &mut Vec<CacheTreeEntry>,
) -> bool {
    if depth > MAX_CACHE_TREE_DEPTH || out.len() as u64 >= MAX_CACHE_TREE_NODES {
        return false;
    }
    let n: u64 = data.len() as u64;
    if *pos >= n {
        return false;
    }
    let nul: u64 = rt::bytes::find_byte(data, *pos, n, 0);
    if nul >= n {
        return false;
    }
    let seg = &data[*pos as usize..nul as usize];
    let mut full_path: Str = Str::new();
    if depth == 0 {
        if !seg.is_empty() {
            return false;
        }
    } else {
        if seg.is_empty()
            || seg.len() as u64 > MAX_PATH
            || (!parent.is_empty() && seg.len() as u64 >= MAX_PATH - parent.len() as u64)
            || rt::bytes::find_byte(seg, 0, seg.len() as u64, b'/') < seg.len() as u64
        {
            return false;
        }
        if (seg.len() == 1 && seg[0] == b'.')
            || (seg.len() == 2 && seg[0] == b'.' && seg[1] == b'.')
        {
            return false;
        }
        let need_len: u64 = if parent.is_empty() {
            seg.len() as u64
        } else {
            parent.len() as u64 + 1 + seg.len() as u64
        };
        if need_len > MAX_PATH || need_len > budget - *used_bytes {
            return false;
        }
        if !rt::bytes::is_valid_utf8(seg) {
            return false;
        }
        let seg_str: Str = match bytes_to_str(seg) {
            Ok(v) => v,
            Err(Malformed { .. }) => return false,
        };
        *used_bytes += need_len;
        full_path = if parent.is_empty() {
            seg_str
        } else {
            rt::text(&[&parent, &"/", &seg_str])
        };
    }
    let after_nul: u64 = nul + 1;
    let sp: u64 = rt::bytes::find_byte(data, after_nul, n, b' ');
    if sp >= n {
        return false;
    }
    let Some(entry_count) = parse_ct_i32(data, after_nul, sp) else {
        return false;
    };
    let nl: u64 = rt::bytes::find_byte(data, sp + 1, n, b'\n');
    if nl >= n {
        return false;
    }
    let Some(sub_count) = parse_ct_u32(data, sp + 1, nl) else {
        return false;
    };
    *pos = nl + 1;
    let mut oid: crate::git::Oid = crate::git::Oid::zero(fmt);
    if entry_count >= 0 {
        if hash_len > n - *pos {
            return false;
        }
        let Some(parsed) =
            crate::git::Oid::try_from_bytes(fmt, &data[*pos as usize..(*pos + hash_len) as usize])
        else {
            return false;
        };
        oid = parsed;
        *pos += hash_len;
    }
    out.push(CacheTreeEntry {
        path: full_path.clone(),
        entry_count,
        oid,
    });
    if sub_count as u64 > MAX_CACHE_TREE_NODES - out.len() as u64 {
        return false;
    }
    for _ in 0u64..sub_count as u64 {
        if !parse_cache_tree_node(
            data,
            fmt,
            hash_len,
            &full_path,
            depth + 1,
            budget,
            used_bytes,
            pos,
            out,
        ) {
            return false;
        }
    }
    true
}

/// Decodes Git's optional `TREE` cache-tree extension into a path-sorted list of entries.
/// Any malformed or truncated payload, overlong path, exceeded cumulative path-byte budget,
/// `"."` or `".."` segment, invalid UTF-8 segment, or duplicate path returns `[]` safely
/// (falling back to full tree comparison).
pub(crate) fn parse_cache_tree(data: &[u8], fmt: crate::git::ObjectFormat) -> Vec<CacheTreeEntry> {
    let est: u64 = if data.len() > 64 {
        data.len() as u64 / 36
    } else {
        4
    };
    let cap: u64 = if est > 65_536 { 65_536 } else { est };
    let mut out: Vec<CacheTreeEntry> = Vec::with_capacity(cap as usize);
    let budget: u64 = if data.len() as u64 > MAX_CACHE_TREE_BYTES / 4 {
        MAX_CACHE_TREE_BYTES
    } else {
        data.len() as u64 * 4
    };
    let mut used_bytes: u64 = 0;
    let mut pos: u64 = 0;
    let ok: bool = parse_cache_tree_node(
        data,
        fmt,
        fmt.hash_len(),
        "",
        0,
        budget,
        &mut used_bytes,
        &mut pos,
        &mut out,
    );
    if !ok || pos != data.len() as u64 {
        return Vec::new();
    }
    let sorted: bool = 'find_18: {
        for i in 1u64..out.len() as u64 {
            if matches!(
                out[(i - 1) as usize].path.cmp(&out[i as usize].path),
                Ordering::Greater
            ) {
                break 'find_18 false;
            }
        }
        true
    };
    if !sorted {
        rt::sure(rt::vec_::sort_by(
            &mut out,
            |a: &CacheTreeEntry, b: &CacheTreeEntry| -> Result<_, std::convert::Infallible> {
                Ok(a.path.cmp(&b.path))
            },
        ));
    }
    for i in 1u64..out.len() as u64 {
        if out[(i - 1) as usize].path == out[i as usize].path {
            return Vec::new();
        }
    }
    out
}
