//! `pkg/zstd/zstd/decode/literals.blood`.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct LitSpan {
    pub(crate) is_raw: bool,
    pub(crate) start: u64,
    pub(crate) len: u64,
}

pub(crate) fn ensure_lits(lits: &mut Vec<u8>, size: u64) {
    let want: u64 = size + 32;
    if want > lits.len() as u64 {
        zstd_grow_u8(lits, 0, want);
    }
}

#[inline]
pub(crate) fn literals_huff(
    input: &[u8],
    at: &mut u64,
    start: u64,
    format: u64,
    read_tree: bool,
    use_dict: bool,
    dict_huff: &[u16],
    block_limit: u64,
    limit: u64,
    table: &mut Huff,
    lits: &mut Vec<u8>,
    dict_mask: &mut u8,
) -> Result<LitSpan, Error> {
    let width: u64 = if format < 2 {
        10
    } else if format == 2 {
        14
    } else {
        18
    };
    *at = start;
    let header: u64 = take(
        input,
        at,
        if format < 2 {
            3
        } else if format == 2 {
            4
        } else {
            5
        },
    )?;
    let mask: u64 = 1u64.wrapping_shl(width as u32).wrapping_sub(1);
    let size: u64 = (header >> 4u64) & mask;
    let compressed: u64 = header.wrapping_shr(4u64.wrapping_add(width) as u32) & mask;
    if size > block_limit {
        return Err(Error::Corrupt);
    }
    if size > limit {
        return Err(Error::OutputTooLarge);
    }
    if *at > input.len() as u64 || compressed > (input.len() as u64).wrapping_sub(*at) {
        return Err(Error::Truncated);
    }
    let end: u64 = (*at).wrapping_add(compressed);
    if format != 0 && size < 6 {
        return Err(Error::Corrupt);
    }
    let min_rem: u64 = if format == 0 { 1 } else { 6 };
    if read_tree {
        huff_read(&input[..end as usize], at, min_rem, table)?;
    }
    if use_dict {
        if table.log == 0 || table.log > 11 || dict_huff.len() < 2048 {
            return Err(Error::Corrupt);
        }
    } else if table.rows.is_empty() || table.log == 0 {
        return Err(Error::Corrupt);
    }
    if format == 0 {
        let slen: u64 = end.wrapping_sub(*at);
        if slen == 0 {
            return Err(Error::Truncated);
        }
        if size > slen.wrapping_mul(8).wrapping_sub(1) {
            return Err(Error::Corrupt);
        }
        if end >= input.len() as u64 || *at > end {
            return Err(Error::Truncated);
        }
        ensure_lits(lits, size);
        if (lits.len() as u64) < size {
            return Err(Error::Corrupt);
        }
        let dst = &mut lits[..size as usize];
        if use_dict {
            huff_stream(
                &input[*at as usize..end as usize],
                size,
                table.log,
                dict_huff,
                dst,
                0,
            )?;
        } else {
            let hrows = &table.rows[..table.rows.len()];
            huff_stream(
                &input[*at as usize..end as usize],
                size,
                table.log,
                hrows,
                dst,
                0,
            )?;
        }
    } else {
        if end > input.len() as u64 || *at > end {
            return Err(Error::Truncated);
        }
        let n1: u64 = take(&input[..end as usize], at, 2)?;
        let n2: u64 = take(&input[..end as usize], at, 2)?;
        let n3: u64 = take(&input[..end as usize], at, 2)?;
        if *at > end {
            return Err(Error::Truncated);
        }
        let rem_s: u64 = end.wrapping_sub(*at);
        if n1.wrapping_add(n2).wrapping_add(n3) >= rem_s {
            return Err(Error::Corrupt);
        }
        let n4: u64 = rem_s.wrapping_sub(n1.wrapping_add(n2).wrapping_add(n3));
        if n1 == 0 || n2 == 0 || n3 == 0 {
            return Err(Error::Truncated);
        }
        let each: u64 = size.wrapping_add(3) / 4;
        let last_n: u64 = size.wrapping_sub(each.wrapping_mul(3));
        if each > n1.wrapping_mul(8).wrapping_sub(1)
            || each > n2.wrapping_mul(8).wrapping_sub(1)
            || each > n3.wrapping_mul(8).wrapping_sub(1)
            || last_n > n4.wrapping_mul(8).wrapping_sub(1)
        {
            return Err(Error::Corrupt);
        }
        if end >= input.len() as u64 || *at > end {
            return Err(Error::Truncated);
        }
        ensure_lits(lits, size);
        if (lits.len() as u64) < size {
            return Err(Error::Corrupt);
        }
        let dst = &mut lits[..size as usize];
        let want_2sym: bool = rem_s.wrapping_mul(16) <= size.wrapping_mul(10)
            && (size >= 16384 || (!use_dict && table.has_rows2 && size >= 2048));
        if want_2sym {
            if use_dict {
                if table.rows.len() < 2048 {
                    huff_grow_rows(table);
                }
                if table.rows.len() < 2048 {
                    return Err(Error::Corrupt);
                }
                rt::bytes::buf_copy(&mut table.rows, 0, dict_huff, 0, 2048);
                *dict_mask = *dict_mask & 14;
                table.has_rows2 = false;
            }
            huff_ensure_rows2(table);
            if !table.has_rows2 {
                return Err(Error::Corrupt);
            }
            let hrows1 = &table.rows[..table.rows.len()];
            let hrows2 = &table.rows2[..table.rows2.len()];
            huff_4stream_2sym(
                &input[*at as usize..end as usize],
                n1,
                n2,
                n3,
                each,
                last_n,
                table.log,
                hrows1,
                hrows2,
                dst,
            )?;
        } else if use_dict {
            huff_4stream(
                &input[*at as usize..end as usize],
                n1,
                n2,
                n3,
                each,
                last_n,
                table.log,
                dict_huff,
                dst,
            )?;
        } else {
            let hrows = &table.rows[..table.rows.len()];
            huff_4stream(
                &input[*at as usize..end as usize],
                n1,
                n2,
                n3,
                each,
                last_n,
                table.log,
                hrows,
                dst,
            )?;
        }
    }
    *at = end;
    Ok(LitSpan {
        is_raw: false,
        start: 0,
        len: size,
    })
}

pub(crate) fn literals(
    input: &[u8],
    at: &mut u64,
    block_limit: u64,
    limit: u64,
    table: &mut Huff,
    lits: &mut Vec<u8>,
) -> Result<LitSpan, Error> {
    let start: u64 = *at;
    let byte: u64 = take(input, at, 1)?;
    let kind: u64 = byte & 3;
    let format: u64 = (byte >> 2) & 3;
    if kind < 2 {
        let mut size: u64 = byte >> 3;
        if format == 1 {
            size = (byte >> 4) | (take(input, at, 1)? << 4);
        }
        if format == 3 {
            size = (byte >> 4) | (take(input, at, 2)? << 4);
        }
        if size > block_limit {
            return Err(Error::Corrupt);
        }
        if size > limit {
            return Err(Error::OutputTooLarge);
        }
        if kind == 0 {
            if size > (input.len() as u64).wrapping_sub(*at) {
                return Err(Error::Truncated);
            }
            let raw_start: u64 = *at;
            *at = (*at).wrapping_add(size);
            Ok(LitSpan {
                is_raw: true,
                start: raw_start,
                len: size,
            })
        } else {
            let value: u8 = take(input, at, 1)? as u8;
            if *at >= input.len() as u64 {
                return Err(Error::Truncated);
            }
            if size > 0 {
                ensure_lits(lits, size);
                fill_buf_fast(lits, 0, size, value);
            }
            Ok(LitSpan {
                is_raw: false,
                start: 0,
                len: size,
            })
        }
    } else {
        let empty_dict: &[u16] = &[];
        let mut unused_mask: u8 = 0;
        literals_huff(
            input,
            at,
            start,
            format,
            kind == 2,
            false,
            empty_dict,
            block_limit,
            limit,
            table,
            lits,
            &mut unused_mask,
        )
    }
}

/// Parses the entropy tables of a formatted dictionary starting after its 8-byte header,
/// returning the byte offset where the three repeat offsets begin. Tables load in RFC 8878 §5
/// order: Huffman literals, then Offset, Match_Length and Literal_Length FSE tables.
pub(crate) fn dict_parse_entropy(
    raw: &[u8],
    at: &mut u64,
    huff: &mut Huff,
    ll: &mut SeqTableMeta,
    of: &mut SeqTableMeta,
    ml: &mut SeqTableMeta,
    seq_rows: &mut Vec<u64>,
) -> Result<u64, Error> {
    huff_read(raw, at, 0, huff)?;
    // Mode 2 shares the frame decoder's `fse_read_counts_i16` / `seq_table_from_i16` path
    // with the RFC 8878 max symbol and accuracy-log limits (OF 31/8, ML 52/9, LL 35/9).
    sequence_table(raw, at, 2, 1, of, seq_rows)?;
    sequence_table(raw, at, 2, 2, ml, seq_rows)?;
    sequence_table(raw, at, 2, 0, ll, seq_rows)?;
    Ok(*at)
}

/// Borrowed view of a pre-digested dictionary for zero-copy frame preload and block decoding.
#[derive(Clone, Debug)]
pub(crate) struct DictPreload<'a> {
    pub(crate) active: bool,
    pub(crate) has_tables: bool,
    pub(crate) id: u32,
    pub(crate) r0: u64,
    pub(crate) r1: u64,
    pub(crate) r2: u64,
    pub(crate) huff_log: u64,
    pub(crate) ll: SeqTableMeta,
    pub(crate) of: SeqTableMeta,
    pub(crate) ml: SeqTableMeta,
    pub(crate) content: &'a [u8],
    pub(crate) huff_rows: &'a [u16],
    pub(crate) seq_rows: &'a [u64],
}

/// Decodes a treeless (kind == 3) compressed literals section directly from a borrowed
/// pre-digested dictionary Huffman table, promoting into `table` only for large low-entropy
/// 4-stream blocks that benefit from the lazy 12-bit 2-symbol table.
pub(crate) fn literals_repeat_dict(
    input: &[u8],
    at: &mut u64,
    block_limit: u64,
    limit: u64,
    dict_huff: &[u16],
    table: &mut Huff,
    lits: &mut Vec<u8>,
    dict_mask: &mut u8,
) -> Result<LitSpan, Error> {
    if *at >= input.len() as u64 {
        return Err(Error::Truncated);
    }
    let start: u64 = *at;
    let byte: u64 = take(input, at, 1)?;
    if (byte & 3) != 3 {
        return Err(Error::Corrupt);
    }
    let format: u64 = (byte >> 2u64) & 3;
    literals_huff(
        input,
        at,
        start,
        format,
        false,
        true,
        dict_huff,
        block_limit,
        limit,
        table,
        lits,
        dict_mask,
    )
}

/// Copies any dictionary-backed sequence sub-tables retained as `Repeat` (mode 3) into `rows`
/// when another sequence table in the same block is replaced, then clears `dict_mask` bits 1..3.
pub(crate) fn materialize_dict_seq_tables(
    ll_m: u64,
    of_m: u64,
    ml_m: u64,
    ll_log: u64,
    of_log: u64,
    ml_log: u64,
    dict_seq: &[u64],
    rows: &mut Vec<u64>,
    dict_mask: &mut u8,
) -> Result<(), Error> {
    let dm: u8 = *dict_mask;
    let need_ll: bool = ll_m == 3 && (dm & 2) != 0;
    let need_of: bool = of_m == 3 && (dm & 4) != 0;
    let need_ml: bool = ml_m == 3 && (dm & 8) != 0;
    if need_ll || need_of || need_ml {
        if (dict_seq.len() as u64) < SEQ_TABLES_LEN {
            return Err(Error::Corrupt);
        }
        if (rows.len() as u64) < SEQ_TABLES_LEN {
            ensure_seq_tables(rows);
        }
        if (rows.len() as u64) < SEQ_TABLES_LEN {
            return Err(Error::Corrupt);
        }
        if need_ll {
            if ll_log > 9 {
                return Err(Error::Corrupt);
            }
            let n: u64 = 1u64 << (ll_log & 15);
            rt::bytes::buf_copy(rows, SEQ_LL_OFF, dict_seq, SEQ_LL_OFF, n);
        }
        if need_of {
            if of_log > 8 {
                return Err(Error::Corrupt);
            }
            let n: u64 = 1u64 << (of_log & 15);
            rt::bytes::buf_copy(rows, SEQ_OF_OFF, dict_seq, SEQ_OF_OFF, n);
        }
        if need_ml {
            if ml_log > 9 {
                return Err(Error::Corrupt);
            }
            let n: u64 = 1u64 << (ml_log & 15);
            rt::bytes::buf_copy(rows, SEQ_ML_OFF, dict_seq, SEQ_ML_OFF, n);
        }
    }
    *dict_mask = dm & 1;
    Ok(())
}

/// Preloads a matching dictionary's pre-digested entropy table metadata and repeat offsets into
/// `frame` for a new frame in O(1) without copying table rows. The frame state must already have
/// been reset; raw-content dictionaries leave the tables empty and `dict_mask == 0`.
pub(crate) fn frame_preload_dict(
    dp: &DictPreload<'_>,
    frame: &mut FrameState,
) -> Result<(), Error> {
    frame.r0 = dp.r0;
    frame.r1 = dp.r1;
    frame.r2 = dp.r2;
    if dp.has_tables {
        if dp.huff_log == 0
            || dp.huff_log > 11
            || dp.huff_rows.len() < 2048
            || (dp.seq_rows.len() as u64) < SEQ_TABLES_LEN
        {
            return Err(Error::Corrupt);
        }
        frame.huff.log = dp.huff_log;
        frame.huff.has_rows2 = false;
        frame.ll = dp.ll;
        frame.of = dp.of;
        frame.ml = dp.ml;
        frame.dict_mask = 15;
    };
    Ok(())
}
