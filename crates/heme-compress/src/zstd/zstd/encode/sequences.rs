//! `pkg/zstd/zstd/encode/sequences.blood`.
use super::*;

/// Packs a raw `(ll, ml, ov)` sequence into `SeqCode` with the combined extra-bit payload in
/// `a | (b << 32)` (LSB-first: LL, ML, OF) and `lc | (oc << 8) | (mc << 16) | (width << 24)` in `c`.
/// Since `lb <= 16`, `mb <= 16`, and `oc <= 31`, `width <= 63` always fits in a single `u64`.
#[inline]
pub(crate) fn pack_seq_extra(ll: u64, ml: u64, ov: u64) -> SeqCode {
    let oc: u64 = 63u64.wrapping_sub((ov | 1).leading_zeros() as u64) & 31;
    let oex: u64 = ov.wrapping_sub(1u64.wrapping_shl(oc as u32));
    if ll < 16 && ml < 35 {
        return SeqCode {
            a: oex as u32,
            b: 0,
            c: (ll | (oc << 8u64) | (ml.wrapping_sub(3) << 16u64) | (oc << 24u64)) as u32,
            pad: 0,
        };
    }
    let mut lc: u64 = ll;
    let mut lex: u64 = 0;
    let mut lb: u64 = 0;
    if ll >= 16 {
        if ll < 64 {
            let e: u64 = LL_FAST[ll as usize] as u64;
            lc = e & 63;
            lb = (e >> 8u64) & 31;
            lex = e >> 16u64;
        } else {
            lc = ll_code(ll) & 63;
            let li: u64 = LL_INFO[lc as usize];
            lex = ll.wrapping_sub((li >> 8u64));
            lb = li & 31;
        }
    }
    let mut mc: u64 = ml.wrapping_sub(3) & 63;
    let mut mex: u64 = 0;
    let mut mb: u64 = 0;
    if ml >= 35 {
        if ml < 131 {
            let e: u64 = ML_FAST[ml as usize] as u64;
            mc = e & 63;
            mb = (e >> 8u64) & 31;
            mex = e >> 16u64;
        } else {
            mc = ml_code(ml) & 63;
            let mi: u64 = ML_INFO[mc as usize];
            mex = ml.wrapping_sub((mi >> 8u64));
            mb = mi & 31;
        }
    }
    let extra: u64 = lex | (mex << (lb & 63)) | (oex << (lb.wrapping_add(mb) & 63));
    let width: u64 = lb.wrapping_add(mb).wrapping_add(oc);
    SeqCode {
        a: extra as u32,
        b: (extra >> 32u64) as u32,
        c: (lc | (oc << 8u64) | (mc << 16u64) | (width << 24u64)) as u32,
        pad: 0,
    }
}

/// Emits the reverse FSE sequence bitstream from [[pack_seq_extra]] records (zero length-code or
/// base/bits lookups in the loop). Combines each sequence's three FSE bitfields and extra bits off
/// the loop-carried `bits`/`used` chain and performs one 64-bit store whenever `width <= 30` (where
/// `b == 0`, `used <= 7`, and RFC 8878 `onb + mnb + lnb <= 8 + 9 + 9 = 26` keep `nu <= 63`).
/// Caller guarantees every active symbol exists in `ft.ll`, `ft.of`, and `ft.ml`.
pub(crate) fn fse_emit_sequences_quad(
    seqv: &[SeqCode],
    count: u64,
    ft: &mut FseTriple,
    dst: &mut Vec<u8>,
) -> bool {
    if count == 0 || (seqv.len() as u64) < count {
        return false;
    }
    let dbase: u64 = dst.len() as u64;
    // Bound `count < 2^58` and `dbase < 2^62` so `dbase + count * 12 + 64 <= 7 * 2^60 + 51 < 2^63`
    // without wrapping, and without keeping `wneed` / `dbase` in a live subtract across the
    // hot loop under `@overflow(wrap)` (which added a stack reload per sequence).
    if (count >> 58u64) != 0 || (dbase >> 62u64) != 0 {
        return false;
    }
    let wneed: u64 = count.wrapping_mul(12).wrapping_add(64);
    let mut commit: u64 = dbase;
    if (dst.len() as u64) < dbase.wrapping_add(wneed) {
        zstd_grow_u8(dst, dbase, dbase.wrapping_add(wneed));
    }
    let end_1__ = 'defer_1: {
        let wdst = &mut dst[dbase as usize..dbase.wrapping_add(wneed) as usize];
        let wlim: u64 = wneed.wrapping_sub(24);
        let mut idx: u64 = count.wrapping_sub(1);
        let s0: SeqCode = seqv[idx as usize];
        let pk0: u64 = s0.c as u64;
        let mut ls: u64 =
            ft.ll.occ[(ft.ll.first[(pk0 & 63) as usize] as u64 & 511) as usize] as u64;
        let mut os: u64 =
            ft.of.occ[(ft.of.first[((pk0 >> 8u64) & 31) as usize] as u64 & 511) as usize] as u64;
        let mut ms: u64 =
            ft.ml.occ[(ft.ml.first[((pk0 >> 16u64) & 63) as usize] as u64 & 511) as usize] as u64;
        let mut bits: u64 = s0.a as u64 | ((s0.b as u64) << 32u64);
        let mut used: u64 = pk0 >> 24u64;
        store_u64_le(wdst, 0, bits);
        let mut pos: u64 = used >> 3u64;
        bits = bits >> (used & 56);
        used = used & 7;
        while idx > 0 {
            idx = idx.wrapping_sub(1);
            let s: SeqCode = seqv[idx as usize];
            let pk: u64 = s.c as u64;
            let opk: u64 = ft.of.delta[((pk >> 8u64) & 31) as usize];
            let mpk: u64 = ft.ml.delta[((pk >> 16u64) & 63) as usize];
            let lpk: u64 = ft.ll.delta[(pk & 63) as usize];
            let onb: u64 = os.wrapping_add((opk & 0xffff_ffff)) >> 16u64;
            let mnb: u64 = ms.wrapping_add((mpk & 0xffff_ffff)) >> 16u64;
            let lnb: u64 = ls.wrapping_add((lpk & 0xffff_ffff)) >> 16u64;
            let ob: u64 = os & (1u64 << (onb & 63)).wrapping_sub(1);
            let mbv: u64 = ms & (1u64 << (mnb & 63)).wrapping_sub(1);
            let lbv: u64 = ls & (1u64 << (lnb & 63)).wrapping_sub(1);
            os = ft.of.occ[((os >> (onb & 63)).wrapping_add((opk >> 32u64)) & 511) as usize] as u64;
            ms = ft.ml.occ[((ms >> (mnb & 63)).wrapping_add((mpk >> 32u64)) & 511) as usize] as u64;
            ls = ft.ll.occ[((ls >> (lnb & 63)).wrapping_add((lpk >> 32u64)) & 511) as usize] as u64;
            let om_nb: u64 = onb.wrapping_add(mnb);
            let fse_nb: u64 = om_nb.wrapping_add(lnb);
            let fse_bits: u64 = ob | (mbv << (onb & 63)) | (lbv << (om_nb & 63));
            let ew: u64 = pk >> 24u64;
            if pos > wlim {
                break 'defer_1 false;
            }
            if ew <= 30 {
                let all_bits: u64 = fse_bits | ((s.a as u64) << (fse_nb & 63));
                let all_nb: u64 = fse_nb.wrapping_add(ew);
                bits = bits | (all_bits << (used & 63));
                let nu: u64 = used.wrapping_add(all_nb);
                store_u64_le(wdst, pos, bits);
                pos = pos.wrapping_add((nu >> 3u64));
                bits = bits >> (nu & 56);
                used = nu & 7;
            } else {
                let ex: u64 = s.a as u64 | ((s.b as u64) << 32u64);
                bits = bits | (fse_bits << (used & 63));
                used = used.wrapping_add(fse_nb);
                store_u64_le(wdst, pos, bits);
                pos = pos.wrapping_add((used >> 3u64));
                bits = bits >> (used & 56);
                used = used & 7;
                if used.wrapping_add(ew) >= 64 {
                    let lo: u64 = 64u64.wrapping_sub(used);
                    store_u64_le(wdst, pos, bits | (ex << (used & 63)));
                    pos = pos.wrapping_add(8);
                    bits = ex >> (lo & 63);
                    used = ew.wrapping_sub(lo);
                } else {
                    bits = bits | (ex << (used & 63));
                    used = used.wrapping_add(ew);
                    store_u64_le(wdst, pos, bits);
                    pos = pos.wrapping_add((used >> 3u64));
                    bits = bits >> (used & 56);
                    used = used & 7;
                }
            }
        }
        bits = bits | (ms.wrapping_sub(ft.ml.size) << (used & 63));
        used = used.wrapping_add(ft.ml.log);
        bits = bits | (os.wrapping_sub(ft.of.size) << (used & 63));
        used = used.wrapping_add(ft.of.log);
        bits = bits | (ls.wrapping_sub(ft.ll.size) << (used & 63));
        used = used.wrapping_add(ft.ll.log);
        bits = bits | (1u64 << (used & 63));
        used = used.wrapping_add(1);
        if pos > wlim.wrapping_add(8) {
            break 'defer_1 false;
        }
        store_u64_le(wdst, pos, bits);
        pos = pos.wrapping_add((used >> 3u64));
        bits = bits >> (used & 56);
        used = used & 7;
        if used != 0 {
            wdst[pos as usize] = bits as u8;
            pos = pos.wrapping_add(1);
        }
        if pos == 0 {
            break 'defer_1 false;
        }
        if pos > wneed {
            break 'defer_1 false;
        }
        commit = dbase.wrapping_add(pos);
        true
    };
    dst.truncate(commit as usize);
    end_1__
}

/// Evaluates bit cost (in Q12 bits) of `hist` against a 64-entry cost table, or `u64.MAX` if any
/// present symbol is absent from the table.
pub(crate) fn fse_hist_cost_q12(hist: [u64; 64], max_sym: u64, log: u64, cost: [u16; 64]) -> u64 {
    let mut tot: u64 = log << 12u64;
    for s in 0u64..max_sym.wrapping_add(1) {
        let c: u64 = hist[s as usize];
        if c > 0 {
            let k: u64 = cost[s as usize] as u64;
            if k == FSE_COST_ABSENT as u64 {
                return u64::MAX;
            }
            tot = tot.wrapping_add(c.wrapping_mul(k));
        }
    }
    tot
}

/// Evaluates bit cost (in Q12 bits) of `hist` against a slice-backed repeat cost table.
pub(crate) fn fse_rep_cost_q12(
    hist: [u64; 64],
    max_sym: u64,
    log: u64,
    costs: &[u16],
    base: u64,
) -> u64 {
    if (costs.len() as u64) < base.wrapping_add(64) {
        return u64::MAX;
    }
    let mut tot: u64 = log << 12u64;
    for s in 0u64..max_sym.wrapping_add(1) {
        let c: u64 = hist[s as usize];
        if c > 0 {
            let k: u64 = costs[base.wrapping_add(s) as usize] as u64;
            if k == FSE_COST_ABSENT as u64 {
                return u64::MAX;
            }
            tot = tot.wrapping_add(c.wrapping_mul(k));
        }
    }
    tot
}

/// Chooses the smallest RFC 8878 FSE mode (0 Predef, 1 RLE, 2 Custom, 3 Repeat) for one sequence
/// stream (`kind`: 0 LL, 1 OF, 2 ML), writes its table descriptor (if RLE/Custom) to `dst`,
/// populates `t`, and returns `(mode, ok)`.
pub(crate) fn fse_select_stream(
    kind: u64,
    hist: [u64; 64],
    count: u64,
    prev_ok: bool,
    prev_log: u64,
    prev_size: u64,
    prev_delta: &[u64],
    prev_occ: &[u16],
    prev_cost: &[u16],
    t: &mut FseTable,
    tmp: &mut Vec<u8>,
    dst: &mut Vec<u8>,
) -> Result<(u64, bool), Error> {
    let max_sym: u64 = if kind == 0 {
        35
    } else if kind == 1 {
        31
    } else {
        52
    };
    let max_log: u64 = if kind == 1 { 8 } else { 9 };
    let mut active: u64 = 0;
    let mut only_sym: u64 = 0;
    let mut total: u64 = 0;
    for s in 0u64..max_sym.wrapping_add(1) {
        let c: u64 = hist[s as usize];
        if c > 0 {
            active = active.wrapping_add(1);
            only_sym = s;
            total = total.wrapping_add(c);
        }
    }
    if active == 0 {
        return Ok((0, false));
    }
    let mut best_mode: u64 = 4;
    let mut best_cost: u64 = u64::MAX;
    // Mode 0: Predefined (0 B header)
    let p_log: u64 = if kind == 1 { 5 } else { 6 };
    let p_cost: u64 = if kind == 0 {
        fse_hist_cost_q12(hist, max_sym, p_log, PREDEF_COST_LL)
    } else if kind == 1 {
        fse_hist_cost_q12(hist, max_sym, p_log, PREDEF_COST_OF)
    } else {
        fse_hist_cost_q12(hist, max_sym, p_log, PREDEF_COST_ML)
    };
    if p_cost < best_cost {
        best_cost = p_cost;
        best_mode = 0;
    }
    // Mode 3: Repeat (0 B header)
    let d_off: u64 = kind.wrapping_mul(64);
    let o_off: u64 = kind.wrapping_mul(576);
    if prev_ok {
        let r_cost: u64 = fse_rep_cost_q12(hist, max_sym, prev_log, prev_cost, d_off);
        if r_cost < best_cost {
            best_cost = r_cost;
            best_mode = 3;
        }
    }
    // Mode 1: RLE (1 B header = 32768 Q12 bits, 0 bits per sequence)
    if active == 1 {
        if 32768 < best_cost {
            fse_table_rle(only_sym, t);
            dst.push(only_sym as u8);
            return Ok((1, true));
        }
    } else {
        // Mode 2: Custom — skip normalization only when no valid table at `est_acc` can satisfy
        // `c_cost + need_gain < best_cost`. `log2_q12_any(total) - (log2_q12_any(h) + 26)` is
        // strictly below `4096 * log2(total / h)`, and subtracting `ceil(total / 2)` Q12 units
        // covers `LOG2_Q12` rounding up by at most 0.5 Q12 unit per symbol in `c_cost`, so by
        // Gibbs' inequality `ent_lb <= c_cost` holds unconditionally.
        let need_gain: u64 = if best_mode == 3 { 32_768 } else { 0 };
        let mut try_custom: bool = best_mode == 4;
        if !try_custom && best_cost > need_gain {
            let est_acc: u64 = fse_pick_acc(total, active, max_log);
            let min_dbytes: u64 = fse_min_desc_bytes(est_acc, active);
            let mut ent_lb: u64 = (est_acc << 12u64).wrapping_add((min_dbytes << 15u64));
            let tot_q12: u64 = log2_q12_any(total);
            let mut sym_ent: u64 = 0;
            for s in 0u64..max_sym.wrapping_add(1) {
                let h: u64 = hist[s as usize];
                if h > 0 {
                    let h_ub: u64 = log2_q12_any(h).wrapping_add(26);
                    if tot_q12 > h_ub {
                        sym_ent = sym_ent.wrapping_add(h.wrapping_mul(tot_q12.wrapping_sub(h_ub)));
                    }
                }
            }
            let round_slack: u64 = total.wrapping_add(1) >> 1u64;
            if sym_ent > round_slack {
                ent_lb = ent_lb.wrapping_add(sym_ent.wrapping_sub(round_slack));
            }
            try_custom = ent_lb < best_cost.wrapping_sub(need_gain);
        }
        if try_custom {
            let mut counts: [i64; 64] = [0i64; 64];
            let (acc, clen): (u64, u64) =
                fse_normalize_ex(hist, max_sym, max_log, true, &mut counts);
            if acc > 0 {
                tmp.truncate(0);
                fse_write_desc(counts, clen, acc, tmp);
                let dbytes: u64 = tmp.len() as u64;
                let acc_q12: u64 = acc << 12u64;
                let mut c_cost: u64 = acc_q12.wrapping_add((dbytes << 15u64));
                for s in 0u64..clen {
                    let h: u64 = hist[s as usize];
                    if h > 0 {
                        let nv: i64 = counts[s as usize];
                        let n_u: u64 = if nv == -1 { 1 } else { nv as u64 };
                        c_cost = c_cost
                            .wrapping_add(h.wrapping_mul(acc_q12.wrapping_sub(log2_q12(n_u))));
                    }
                }
                if best_cost == u64::MAX
                    || (c_cost < best_cost && best_cost.wrapping_sub(c_cost) > need_gain)
                {
                    if fse_table_custom(counts, clen, acc, t)? {
                        append_bytes(dst, tmp, 0, dbytes);
                        return Ok((2, true));
                    }
                }
            }
        }
    }
    if best_mode == 0 {
        *t = if kind == 0 {
            PREDEF_ENC_LL
        } else if kind == 1 {
            PREDEF_ENC_OF
        } else {
            PREDEF_ENC_ML
        };
        return Ok((0, true));
    }
    if best_mode == 3
        && prev_delta.len() as u64 >= d_off.wrapping_add(64)
        && prev_occ.len() as u64 >= o_off.wrapping_add(576)
    {
        t.log = prev_log;
        t.size = prev_size;
        for s in 0u64..64 {
            let dk: u64 = prev_delta[d_off.wrapping_add(s) as usize];
            t.delta[s as usize] = dk;
            t.first[s as usize] = prev_occ[o_off.wrapping_add(512).wrapping_add(s) as usize];
            t.count[s as usize] = if dk == FSE_EMPTY_DELTA { 0 } else { 1 };
        }
        for i in 0u64..prev_size {
            t.occ[i as usize] = prev_occ[o_off.wrapping_add(i) as usize];
        }
        return Ok((3, true));
    }
    let _ = count;
    Ok((0, false))
}

pub(crate) fn fse_save_prev(kind: u64, t: &mut FseTable, sc: &mut CompScratch) {
    if sc.prev_fse_delta.len() < 192 {
        sc.prev_fse_delta = vec![FSE_EMPTY_DELTA; 192];
    }
    if sc.prev_fse_occ.len() < 1728 {
        sc.prev_fse_occ = vec![0; 1728];
    }
    if sc.prev_fse_cost.len() < 192 {
        sc.prev_fse_cost = vec![FSE_COST_ABSENT; 192];
    }
    let d_off: u64 = kind.wrapping_mul(64);
    let o_off: u64 = kind.wrapping_mul(576);
    let dp = &mut sc.prev_fse_delta[..192];
    let op = &mut sc.prev_fse_occ[..1728];
    let cp = &mut sc.prev_fse_cost[..192];
    let log_q12: u64 = t.log << 12u64;
    for s in 0u64..64 {
        dp[d_off.wrapping_add(s) as usize] = t.delta[s as usize];
        op[o_off.wrapping_add(512).wrapping_add(s) as usize] = t.first[s as usize];
        let c: u64 = t.count[s as usize] as u64;
        cp[d_off.wrapping_add(s) as usize] = if c == 0 {
            FSE_COST_ABSENT
        } else {
            log_q12.wrapping_sub(log2_q12(c)) as u16
        };
    }
    for i in 0u64..t.size {
        op[o_off.wrapping_add(i) as usize] = t.occ[i as usize];
    }
    sc.prev_fse_log[kind as usize] = t.log;
    sc.prev_fse_size[kind as usize] = t.size;
    sc.prev_fse_mask = sc.prev_fse_mask | 1u64.wrapping_shl(kind as u32);
}

#[inline]
pub(crate) fn comp_reset_entropy(sc: &mut CompScratch) {
    sc.prev_huff_valid = false;
    sc.prev_fse_mask = 0;
}

/// Emits the Sequences_Section for `count` sequences in `quads`, choosing the smallest RFC 8878
/// mode (Predef, RLE, Custom, Repeat) independently for LL, OF and ML. Writes packed
/// `(m_ll, m_of, m_ml)` as `m_ll | (m_of << 4) | (m_ml << 8)` plus `1 << 12` on success.
pub(crate) fn emit_sequences_quad(
    dst: &mut Vec<u8>,
    seqv: &mut [SeqCode],
    count: u64,
    prev_mask: u64,
    prev_log: [u64; 3],
    prev_size: [u64; 3],
    prev_delta: &[u64],
    prev_occ: &[u16],
    prev_cost: &[u16],
    ft: &mut FseTriple,
    tmp: &mut Vec<u8>,
) -> Result<u64, Error> {
    if count == 0 || (seqv.len() as u64) < count {
        return Ok(0);
    }
    let mut ll0: [u32; 64] = [0u32; 64];
    let mut ll1: [u32; 64] = [0u32; 64];
    let mut ll2: [u32; 64] = [0u32; 64];
    let mut ll3: [u32; 64] = [0u32; 64];
    let mut of0: [u32; 32] = [0u32; 32];
    let mut of1: [u32; 32] = [0u32; 32];
    let mut of2: [u32; 32] = [0u32; 32];
    let mut of3: [u32; 32] = [0u32; 32];
    let mut ml0: [u32; 64] = [0u32; 64];
    let mut ml1: [u32; 64] = [0u32; 64];
    let mut ml2: [u32; 64] = [0u32; 64];
    let mut ml3: [u32; 64] = [0u32; 64];
    let mut i: u64 = 0;
    if count >= 4 {
        let lim4: u64 = count.wrapping_sub(4);
        while i <= lim4 {
            let s0: SeqCode = seqv[i as usize];
            let r0: SeqCode = pack_seq_extra(s0.a as u64, s0.b as u64, s0.c as u64);
            seqv[i as usize] = r0;
            let s1: SeqCode = seqv[i.wrapping_add(1) as usize];
            let r1: SeqCode = pack_seq_extra(s1.a as u64, s1.b as u64, s1.c as u64);
            seqv[i.wrapping_add(1) as usize] = r1;
            let s2: SeqCode = seqv[i.wrapping_add(2) as usize];
            let r2: SeqCode = pack_seq_extra(s2.a as u64, s2.b as u64, s2.c as u64);
            seqv[i.wrapping_add(2) as usize] = r2;
            let s3: SeqCode = seqv[i.wrapping_add(3) as usize];
            let r3: SeqCode = pack_seq_extra(s3.a as u64, s3.b as u64, s3.c as u64);
            seqv[i.wrapping_add(3) as usize] = r3;
            let c0: u64 = r0.c as u64;
            let c1: u64 = r1.c as u64;
            let c2: u64 = r2.c as u64;
            let c3: u64 = r3.c as u64;
            let l0: u64 = c0 & 63;
            ll0[l0 as usize] = ll0[l0 as usize].wrapping_add(1);
            let l1: u64 = c1 & 63;
            ll1[l1 as usize] = ll1[l1 as usize].wrapping_add(1);
            let l2: u64 = c2 & 63;
            ll2[l2 as usize] = ll2[l2 as usize].wrapping_add(1);
            let l3: u64 = c3 & 63;
            ll3[l3 as usize] = ll3[l3 as usize].wrapping_add(1);
            let o0: u64 = (c0 >> 8u64) & 31;
            of0[o0 as usize] = of0[o0 as usize].wrapping_add(1);
            let o1: u64 = (c1 >> 8u64) & 31;
            of1[o1 as usize] = of1[o1 as usize].wrapping_add(1);
            let o2: u64 = (c2 >> 8u64) & 31;
            of2[o2 as usize] = of2[o2 as usize].wrapping_add(1);
            let o3: u64 = (c3 >> 8u64) & 31;
            of3[o3 as usize] = of3[o3 as usize].wrapping_add(1);
            let m0: u64 = (c0 >> 16u64) & 63;
            ml0[m0 as usize] = ml0[m0 as usize].wrapping_add(1);
            let m1: u64 = (c1 >> 16u64) & 63;
            ml1[m1 as usize] = ml1[m1 as usize].wrapping_add(1);
            let m2: u64 = (c2 >> 16u64) & 63;
            ml2[m2 as usize] = ml2[m2 as usize].wrapping_add(1);
            let m3: u64 = (c3 >> 16u64) & 63;
            ml3[m3 as usize] = ml3[m3 as usize].wrapping_add(1);
            i = i.wrapping_add(4);
        }
    }
    while i < count {
        let s: SeqCode = seqv[i as usize];
        let r: SeqCode = pack_seq_extra(s.a as u64, s.b as u64, s.c as u64);
        seqv[i as usize] = r;
        let c: u64 = r.c as u64;
        let l: u64 = c & 63;
        ll0[l as usize] = ll0[l as usize].wrapping_add(1);
        let o: u64 = (c >> 8u64) & 31;
        of0[o as usize] = of0[o as usize].wrapping_add(1);
        let m: u64 = (c >> 16u64) & 63;
        ml0[m as usize] = ml0[m as usize].wrapping_add(1);
        i = i.wrapping_add(1);
    }
    let mut llh: [u64; 64] = [0u64; 64];
    let mut ofh: [u64; 64] = [0u64; 64];
    let mut mlh: [u64; 64] = [0u64; 64];
    for s in 0u64..36 {
        llh[s as usize] = ll0[s as usize]
            .wrapping_add(ll1[s as usize])
            .wrapping_add(ll2[s as usize])
            .wrapping_add(ll3[s as usize]) as u64;
    }
    for s in 0u64..32 {
        ofh[s as usize] = of0[s as usize]
            .wrapping_add(of1[s as usize])
            .wrapping_add(of2[s as usize])
            .wrapping_add(of3[s as usize]) as u64;
    }
    for s in 0u64..53 {
        mlh[s as usize] = ml0[s as usize]
            .wrapping_add(ml1[s as usize])
            .wrapping_add(ml2[s as usize])
            .wrapping_add(ml3[s as usize]) as u64;
    }
    if count < 128 {
        put(dst, count, 1);
    } else if count < 0x7f00 {
        put(dst, (count >> 8u64).wrapping_add(128), 1);
        put(dst, count & 255, 1);
    } else {
        dst.push(255);
        put(dst, count.wrapping_sub(0x7f00), 2);
    }
    let mode_at: u64 = dst.len() as u64;
    dst.push(0);
    let (m_ll, ok_ll): (u64, bool) = fse_select_stream(
        0,
        llh,
        count,
        (prev_mask & 1) != 0,
        prev_log[0],
        prev_size[0],
        prev_delta,
        prev_occ,
        prev_cost,
        &mut ft.ll,
        tmp,
        dst,
    )?;
    if !ok_ll {
        return Ok(0);
    }
    let (m_of, ok_of): (u64, bool) = fse_select_stream(
        1,
        ofh,
        count,
        (prev_mask & 2) != 0,
        prev_log[1],
        prev_size[1],
        prev_delta,
        prev_occ,
        prev_cost,
        &mut ft.of,
        tmp,
        dst,
    )?;
    if !ok_of {
        return Ok(0);
    }
    let (m_ml, ok_ml): (u64, bool) = fse_select_stream(
        2,
        mlh,
        count,
        (prev_mask & 4) != 0,
        prev_log[2],
        prev_size[2],
        prev_delta,
        prev_occ,
        prev_cost,
        &mut ft.ml,
        tmp,
        dst,
    )?;
    if !ok_ml {
        return Ok(0);
    }
    dst[mode_at as usize] = ((m_ll << 6u64) | (m_of << 4u64) | (m_ml << 2u64)) as u8;
    if !fse_emit_sequences_quad(seqv, count, ft, dst) {
        return Ok(0);
    }
    Ok((1u64 << 12u64) | m_ll | (m_of << 4u64) | (m_ml << 8u64))
}
