//! `pkg/gzip/gzip/oneshot.blood`.
use super::*;

// ------------------------------- the one-shot path -------------------------------
/// The RFC 1952 header of one member, parsed straight from the buffer: its magic, method, flags,
/// optional FEXTRA/FNAME/FCOMMENT spans and the FHCRC check, in the order the streaming machine
/// reads them, so the same bytes are accepted and the same bytes refused. Returns where the
/// deflate body starts. Computes CRC-32 only once, and only when `FHCRC` is set.
pub(crate) fn member_body_at(input: &[u8], at0: u64) -> Result<u64, Error> {
    let n: u64 = input.len() as u64;
    if n - at0 >= 10 {
        let pfx: u32 = load_u32_le(input, at0);
        if pfx == HEADER_MAGIC_PLAIN {
            return Ok(at0 + 10);
        }
        if (pfx & 0xe0ff_ffff) == HEADER_MAGIC_PLAIN {
            let flags: u64 = (pfx >> 24u32) as u64;
            let mut at: u64 = at0 + 10;
            if (flags & 0x04) != 0 {
                if n - at < 2 {
                    return Err(Error::Truncated);
                }
                let xlen: u64 = load_u16_le(input, at) as u64;
                at += 2;
                if xlen > n - at {
                    return Err(Error::Truncated);
                }
                at += xlen;
            }
            if (flags & 0x08) != 0 {
                at = cstr_end(input, at)? + 1;
            }
            if (flags & 0x10) != 0 {
                at = cstr_end(input, at)? + 1;
            }
            if (flags & 0x02) != 0 {
                if n - at < 2 {
                    return Err(Error::Truncated);
                }
                let want: u64 = load_u16_le(input, at) as u64;
                if (rt::hash::crc32_from(0, &input[at0 as usize..at as usize]) & 0xffff) as u64
                    != want
                {
                    return Err(Error::ChecksumMismatch);
                }
                at += 2;
            }
            return Ok(at);
        }
    }
    // Short or malformed fixed prefix: match the streaming machine's byte-by-byte refusal order
    // so a lone non-0x1f byte yields `BadMagic` while a lone `0x1f` yields `Truncated`.
    if n - at0 < 1 {
        return Err(Error::Truncated);
    }
    if input[at0 as usize] != 0x1f {
        return Err(Error::BadMagic);
    }
    if n - at0 < 2 {
        return Err(Error::Truncated);
    }
    if input[(at0 + 1) as usize] != 0x8b {
        return Err(Error::BadMagic);
    }
    if n - at0 < 3 {
        return Err(Error::Truncated);
    }
    if input[(at0 + 2) as usize] != 0x08 {
        return Err(Error::Corrupt);
    }
    if n - at0 < 4 {
        return Err(Error::Truncated);
    }
    if (input[(at0 + 3) as usize] as u64 & 0xe0) != 0 {
        return Err(Error::Corrupt);
    }
    Err(Error::Truncated)
}

/// The first NUL-terminated name or comment's terminator (the byte RFC 1952 makes the string's
/// end), or `Truncated` when the buffer ends first.
#[inline]
pub(crate) fn cstr_end(input: &[u8], at: u64) -> Result<u64, Error> {
    let end: u64 = rt::bytes::find_byte(input, at, input.len() as u64, 0);
    if end == input.len() as u64 {
        return Err(Error::Truncated);
    }
    Ok(end)
}

/// One refusal set: a DEFLATE body's refusal is the member's. Block limits and dictionaries are
/// zlib's and never reach a gzip body, which decodes with no block limit.
pub(crate) fn body_error(e: crate::deflate::Error) -> Error {
    match e {
        crate::deflate::Error::Truncated => Error::Truncated,
        crate::deflate::Error::OutputTooLarge => Error::OutputTooLarge,
        crate::deflate::Error::ChecksumMismatch => Error::ChecksumMismatch,
        crate::deflate::Error::Malformed
        | crate::deflate::Error::BlockLimit
        | crate::deflate::Error::UnsupportedDictionary => Error::Corrupt,
    }
}

/// The first allocation for a stream: the last member's ISIZE names its own decoded size, so the
/// trailer sizes the buffer for the common one-member case. That number is attacker-chosen, so it
/// is clamped to the 64 MiB eager cap, to the caller's cap and to what RFC 1951's 1032:1 bound
/// could expand this input into; a member that outgrows it still grows (or is refused) as it decodes.
pub(crate) fn trailer_hint(input: &[u8], limit: u64) -> u64 {
    if input.len() < 18 {
        return 0;
    }
    let declared: u64 = load_u32_le(input, input.len() as u64 - 4) as u64;
    let reach: u64 = if input.len() > 8_000_000_000_000 {
        u64::MAX
    } else {
        input.len() as u64 * 1_064 + 4_096
    };
    declared.min(DEFAULT_MAX_OUT).min(reach.min(limit))
}

#[inline]
pub(crate) fn check_member_trailer(
    input: &[u8],
    at: u64,
    out: &[u8],
    start: u64,
    body: crate::deflate::InflatedInto,
) -> Result<u64, Error> {
    let trailer_at: u64 = at + body.consumed;
    if input.len() as u64 - trailer_at < 8 {
        return Err(Error::Truncated);
    }
    let want_crc: u32 = load_u32_le(input, trailer_at);
    let want_size: u64 = load_u32_le(input, trailer_at + 4) as u64;
    if (body.written & 0xffff_ffff) != want_size {
        return Err(Error::ChecksumMismatch);
    }
    if rt::hash::crc32_from(0, &out[start as usize..(start + body.written) as usize]) != want_crc {
        return Err(Error::ChecksumMismatch);
    }
    Ok(trailer_at + 8)
}

/// Decodes the member whose body starts at `at` onto the end of `out` under `budget` and checks
/// its trailer. Returns the offset just past its trailer.
pub(crate) fn member_into(
    input: &[u8],
    at: u64,
    budget: u64,
    hint: u64,
    out: &mut Vec<u8>,
) -> Result<u64, Error> {
    let start: u64 = out.len() as u64;
    let options = crate::deflate::Options {
        max_out: budget,
        max_blocks: u64::MAX,
        size_hint: hint,
    };
    let body: crate::deflate::InflatedInto = crate::deflate::inflate_consumed_into(
        &input[at as usize..input.len()],
        options,
        WINDOW,
        out,
    )
    .map_err(|e| body_error(e))?;
    check_member_trailer(input, at, out, start, body)
}

/// Decodes a subsequent concatenated member reusing `scratch`'s DEFLATE decode tables.
pub(crate) fn member_into_scratch(
    input: &[u8],
    at: u64,
    budget: u64,
    hint: u64,
    scratch: &mut crate::deflate::InflateScratch,
    out: &mut Vec<u8>,
) -> Result<u64, Error> {
    let start: u64 = out.len() as u64;
    let options = crate::deflate::Options {
        max_out: budget,
        max_blocks: u64::MAX,
        size_hint: hint,
    };
    let body: crate::deflate::InflatedInto = crate::deflate::inflate_consumed_with_scratch_into(
        &input[at as usize..input.len()],
        options,
        WINDOW,
        scratch,
        out,
    )
    .map_err(|e| body_error(e))?;
    check_member_trailer(input, at, out, start, body)
}

/// Returns the body offset of the gzip member starting at `at`, fast-pathing plain `FLG == 0` headers.
#[inline]
pub(crate) fn body_at_fast(input: &[u8], at: u64) -> Result<u64, Error> {
    if input.len() as u64 - at >= 10 && load_u32_le(input, at) == HEADER_MAGIC_PLAIN {
        Ok(at + 10)
    } else {
        member_body_at(input, at)
    }
}

#[inline]
pub(crate) fn multi_reserve_want(
    first_out: u64,
    at: u64,
    rem_in: u64,
    rem_budget: u64,
    slack: u64,
) -> u64 {
    let reach: u64 = if rem_in > 8_000_000_000_000 {
        DEFAULT_MAX_OUT
    } else {
        rem_in * 1_064 + 4_096
    };
    let est: u64 = if first_out > 0 && at > 0 && first_out <= 1_048_576 && rem_in <= 67_108_864 {
        (first_out * rem_in) / at + first_out
    } else if rem_in <= 16_777_216 {
        rem_in * 4
    } else {
        DEFAULT_MAX_OUT
    };
    let est_s: u64 = if slack > 0 && est < DEFAULT_MAX_OUT - slack {
        est + slack
    } else {
        est.min(DEFAULT_MAX_OUT)
    };
    est_s.min(reach.min(rem_budget))
}

#[inline]
pub(crate) fn try_fixed_member_into(
    input: &[u8],
    body_at: u64,
    b0: u8,
    pos0: u64,
    dst: &mut [u8],
) -> Result<Option<(u64, u64)>, Error> {
    let mut bits = crate::deflate::Bits {
        at: body_at + 1,
        buffer: (b0 >> 3u8) as u64,
        count: 5,
    };
    let dlen = dst.len() as u64;
    if pos0 >= dlen {
        return Ok(None);
    }
    let mut rel_pos = 0u64;
    let st = step_compressed_fast(
        input,
        &mut bits,
        &FIXED_LIT_TABLE,
        9,
        &FIXED_DIST_TABLE,
        5,
        &mut rel_pos,
        &mut dst[pos0 as usize..dlen as usize],
    );
    let pos = pos0 + rel_pos;
    if st == 1 {
        align_byte(&mut bits);
        let trailer_at: u64 = bits.at - (bits.count >> 3u64);
        if input.len() as u64 - trailer_at < 8 {
            return Err(Error::Truncated);
        }
        if ((pos - pos0) & 0xffff_ffff) != load_u32_le(input, trailer_at + 4) as u64
            || rt::hash::crc32_from(0, &dst[pos0 as usize..pos as usize])
                != load_u32_le(input, trailer_at)
        {
            return Err(Error::ChecksumMismatch);
        }
        return Ok(Some((trailer_at + 8, pos)));
    }
    if st == 2 {
        return Err(Error::Corrupt);
    }
    Ok(None)
}

#[inline]
pub(crate) fn try_stored_member_into(
    input: &[u8],
    body_at: u64,
    left: u64,
    pos: u64,
    grown: bool,
    cur_cap: u64,
    out: &mut Vec<u8>,
) -> Result<Option<(u64, u64, bool)>, Error> {
    if input.len() as u64 - body_at < 13 {
        return Ok(None);
    }
    let len: u64 = load_u16_le(input, body_at + 1) as u64;
    if (len ^ 0xffff) != load_u16_le(input, body_at + 3) as u64
        || len > left
        || len > input.len() as u64 - body_at - 13
    {
        return Ok(None);
    }
    let pstart: u64 = body_at + 5;
    let pend: u64 = pstart + len;
    let want_crc: u32 = load_u32_le(input, pend);
    if (len & 0xffff_ffff) != load_u32_le(input, pend + 4) as u64
        || rt::hash::crc32_from(0, &input[pstart as usize..pend as usize]) != want_crc
    {
        return Err(Error::ChecksumMismatch);
    }
    let mut still_grown: bool = grown;
    if len > 0 {
        if still_grown && pos + len <= cur_cap {
            rt::bytes::buf_copy(out, pos, input, pstart, len);
        } else {
            if still_grown {
                out.truncate(pos as usize);
                still_grown = false;
            }
            out.extend_from_slice(&input[pstart as usize..pend as usize]);
        }
    }
    Ok(Some((pend + 8, pos + len, still_grown)))
}

pub(crate) fn decompress_loop_scratch(
    input: &[u8],
    start_at: u64,
    base: u64,
    max_out: u64,
    per_hint: u64,
    scratch: &mut crate::deflate::InflateScratch,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    let n: u64 = input.len() as u64;
    let mut at: u64 = start_at;
    while at < n {
        let body_at: u64 = body_at_fast(input, at)?;
        let left: u64 = max_out - (out.len() as u64 - base);
        at = member_into_scratch(input, body_at, left, per_hint.min(left), scratch, out)?;
        while at < n && input[at as usize] == 0 {
            at += 1;
        }
    }
    Ok(())
}

/// Out-of-line multi-member continuation reusing one lazily created `InflateScratch`. Kept out of
/// `decompress_into` so single-member and all-fixed/stored streams never zero its ~6 KiB stack frame.
#[cold]
pub(crate) fn decompress_tail_scratch(
    input: &[u8],
    start_at: u64,
    base: u64,
    max_out: u64,
    per_hint: u64,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    let mut scratch = crate::deflate::InflateScratch::new();
    decompress_loop_scratch(input, start_at, base, max_out, per_hint, &mut scratch, out)
}

#[cold]
pub(crate) fn decompress_multi_dynamic(
    input: &[u8],
    first: u64,
    base: u64,
    max_out: u64,
    hint0: u64,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    let n: u64 = input.len() as u64;
    let tail_len: u64 = n - first;
    let first_hint: u64 = max_out.min(DEFAULT_MAX_OUT.min(if tail_len <= 16_777_216 {
        tail_len * 4
    } else {
        DEFAULT_MAX_OUT
    }));
    if first_hint > 0 {
        rt::vec_::reserve_u8(out, first_hint);
    }
    let mut scratch = crate::deflate::InflateScratch::new();
    let mut at: u64 = member_into_scratch(
        input,
        first,
        max_out,
        (hint0 + 328).min(max_out),
        &mut scratch,
        out,
    )?;
    while at < n && input[at as usize] == 0 {
        at += 1;
    }
    if at >= n {
        return Ok(());
    }
    let first_out: u64 = out.len() as u64 - base;
    let want: u64 = multi_reserve_want(first_out, at, n - at, max_out - first_out, 0);
    if want > 0 {
        rt::vec_::reserve_u8(out, want);
    }
    let per_hint: u64 = if first_out > 0 && first_out <= 65_536 {
        first_out + 328
    } else {
        4_096
    };
    decompress_loop_scratch(input, at, base, max_out, per_hint, &mut scratch, out)
}

/// Multi-member continuation after member 0, keeping `out.items` grown once (strictly bounded by
/// `max_out`, `DEFAULT_MAX_OUT`, and `1064:1` reach) across consecutive fixed/stored members.
pub(crate) fn decompress_multi_rest(
    input: &[u8],
    start_at: u64,
    base: u64,
    max_out: u64,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    let n: u64 = input.len() as u64;
    let mut pos: u64 = out.len() as u64;
    let first_out: u64 = pos - base;
    let mut at: u64 = start_at;
    let want: u64 = multi_reserve_want(first_out, at, n - at, max_out - first_out, FAST_SLACK)
        .min(u64::MAX - pos);
    let per_hint: u64 = if first_out > 0 && first_out <= 65_536 {
        first_out + 328
    } else {
        4_096
    };
    let mut grown: bool = false;
    let mut cur_cap: u64 = 0;
    if want > FAST_SLACK {
        gzip_grow_u8(out, pos, pos + want);
        cur_cap = (out.len() as u64).min(pos + want);
        grown = true;
    } else if want > 0 {
        rt::vec_::reserve_u8(out, want);
    }
    while at < n {
        let body_at: u64 = body_at_fast(input, at)?;
        let left: u64 = max_out - (pos - base);
        if body_at < n {
            let b0: u8 = input[body_at as usize];
            let tag: u8 = b0 & 7;
            if tag == 3 && n - body_at >= 10 {
                if !grown || cur_cap <= pos + FAST_SLACK {
                    let rem_c: u64 = n - body_at;
                    let reach_c: u64 = if rem_c > 8_000_000_000_000 {
                        DEFAULT_MAX_OUT
                    } else {
                        rem_c * 1_064 + 4_096
                    };
                    let cap_rem: u64 = DEFAULT_MAX_OUT.min(reach_c).min(left.min(u64::MAX - pos));
                    let cur_used: u64 = if cur_cap > base { cur_cap - base } else { 0 };
                    let step_grow: u64 =
                        cap_rem.min(if cur_used > 0 && cur_used < DEFAULT_MAX_OUT {
                            cur_used * 2
                        } else if cur_used > 0 {
                            DEFAULT_MAX_OUT
                        } else {
                            4_096
                        });
                    if step_grow > FAST_SLACK {
                        gzip_grow_u8(out, pos, pos + step_grow);
                        cur_cap = (out.len() as u64).min(pos + step_grow);
                        grown = true;
                    }
                }
                if grown && cur_cap > pos + FAST_SLACK {
                    let dst = &mut out[..cur_cap as usize];
                    if let Some((next_at, new_pos)) =
                        try_fixed_member_into(input, body_at, b0, pos, dst)?
                    {
                        pos = new_pos;
                        at = next_at;
                        while at < n && input[at as usize] == 0 {
                            at += 1;
                        }
                        continue;
                    }
                }
            } else if tag == 1 {
                if let Some((next_at, new_pos, sg)) =
                    try_stored_member_into(input, body_at, left, pos, grown, cur_cap, out)?
                {
                    pos = new_pos;
                    at = next_at;
                    grown = sg;
                    while at < n && input[at as usize] == 0 {
                        at += 1;
                    }
                    continue;
                }
            }
        }
        if grown {
            out.truncate(pos as usize);
            grown = false;
        }
        if body_at < n && (input[body_at as usize] & 7) == 3 && n - body_at < 4_000 {
            at = member_into(input, body_at, left, per_hint.min(left), out)?;
            pos = out.len() as u64;
            while at < n && input[at as usize] == 0 {
                at += 1;
            }
            continue;
        }
        decompress_tail_scratch(input, at, base, max_out, per_hint, out)?;
        return Ok(());
    }
    if grown {
        out.truncate(pos as usize);
    };
    Ok(())
}

/// Decodes a small first fixed-Huffman member into a 2 KiB stack buffer so `decompress_into` learns
/// the true per-member expansion ratio before issuing one single output-buffer allocation.
#[cold]
pub(crate) fn try_fixed_first_stack(
    input: &[u8],
    first: u64,
    b0: u8,
    max_out: u64,
    out: &mut Vec<u8>,
) -> Result<Option<u64>, Error> {
    if max_out < 2_048 || input.len() as u64 - first < 10 {
        return Ok(None);
    }
    let mut scratch: [u8; 2_048] = [0u8; 2_048];
    match try_fixed_member_into(input, first, b0, 0, &mut scratch)? {
        Some((next_at, written)) => {
            if written > max_out {
                return Err(Error::OutputTooLarge);
            }
            let mut at: u64 = next_at;
            while at < input.len() as u64 && input[at as usize] == 0 {
                at += 1;
            }
            let extra: u64 = if at < input.len() as u64 {
                multi_reserve_want(
                    written,
                    at,
                    input.len() as u64 - at,
                    max_out - written,
                    FAST_SLACK,
                )
            } else {
                0
            };
            let total_res: u64 = (written + extra)
                .min(DEFAULT_MAX_OUT.min(max_out.min(u64::MAX - out.len() as u64)));
            if total_res > 0 {
                rt::vec_::reserve_u8(out, total_res);
            }
            if written > 0 {
                out.extend_from_slice(&scratch[..written as usize]);
            }
            Ok(Some(at))
        }
        None => Ok(None),
    }
}

/// Decodes a whole gzip buffer (one member or many concatenated members) onto the end of `out` and
/// returns the bytes appended. `max_out` bounds only the bytes this call appends (`0` admits only
/// an empty result, and a caller that trusts its input passes `std.u64.MAX`). A match may reach
/// only its own member's bytes, never prior bytes in `out` or an earlier member. On failure `out`
/// keeps its prior contents. Bytes after a complete member may be zero padding, as `gzip` and
/// `rg -z` allow.
pub fn decompress_into(input: &[u8], max_out: u64, out: &mut Vec<u8>) -> Result<u64, Error> {
    let base: u64 = out.len() as u64;
    let end_len: u64 = match 'try_9: {
        let n: u64 = input.len() as u64;
        let first: u64 = match body_at_fast(input, 0) {
            Ok(v) => v,
            Err(e) => break 'try_9 Err(e),
        };
        let hint0: u64 = trailer_hint(input, max_out);
        let tail_len: u64 = n - first;
        let likely_multi: bool = tail_len > 4_096 && hint0 < 65_536 && tail_len > hint0 + 64;
        let first_tag: u8 = if first < n {
            input[first as usize] & 7
        } else {
            0
        };
        if likely_multi && first_tag != 1 && first_tag != 3 {
            match decompress_multi_dynamic(input, first, base, max_out, hint0, out) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
        } else {
            let at_opt: Option<u64> = if first_tag == 1 {
                match match try_stored_member_into(input, first, max_out, base, false, 0, out) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                } {
                    Some((na, _, _)) => Some(na),
                    None => None,
                }
            } else if likely_multi && first_tag == 3 && hint0 <= 1_024 {
                match try_fixed_first_stack(input, first, input[first as usize], max_out, out) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }
            } else {
                None
            };
            let mut at: u64 = match at_opt {
                Some(v) => v,
                None => match member_into(input, first, max_out, hint0, out) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                },
            };
            while at < n && input[at as usize] == 0 {
                at += 1;
            }
            if at < n {
                match decompress_multi_rest(input, at, base, max_out, out) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
            }
        }
        Ok(out.len() as u64)
    } {
        Ok(v) => v,
        Err(err) => {
            out.truncate(base as usize);
            return Err(err);
        }
    };
    Ok(end_len - base)
}

/// Decodes a whole gzip buffer (one member or many concatenated members). A plain stored first
/// member, a small fixed-Huffman first member of a multi-member stream, and later plain
/// stored/fixed members after a non-dynamic first member may take the direct fast paths; other
/// member bodies go through the shared `deflate` codec (`inflate_consumed_into` or
/// `inflate_consumed_with_scratch_into`), under what is left of `max_out`.
/// `max_out` is a hard bound on the total output: `0` admits only an empty result, and a caller
/// that trusts its input passes `std.u64.MAX`. A match may reach only its own member's bytes.
/// Bytes after a complete member may be zero padding, as `gzip` and `rg -z` allow.
pub fn decompress(input: &[u8], max_out: u64) -> Result<Vec<u8>, Error> {
    let mut out: Vec<u8> = Vec::new();
    let _ = decompress_into(input, max_out, &mut out)?;
    Ok(out)
}
