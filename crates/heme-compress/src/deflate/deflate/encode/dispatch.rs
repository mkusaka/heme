//! `pkg/deflate/deflate/encode/dispatch.blood`.
use super::*;

impl BlockPlan {
    pub(crate) fn new() -> BlockPlan {
        BlockPlan {
            lit_lens: [0u8; 288],
            dist_lens: [0u8; 32],
            cl_lens: [0u8; 20],
            run_syms: [0u8; 320],
            run_extras: [0u8; 320],
            run_len: 0,
            hlit: 257,
            hdist: 1,
            hclen: 4,
        }
    }
}

impl TokStream {
    pub(crate) fn new(
        tok_off: u64,
        cap: u64,
        rows_off: u64,
        apart: u64,
        max_marks: u64,
    ) -> TokStream {
        TokStream {
            from: 0,
            count: 0,
            cap,
            tok_off,
            rows_off,
            apart,
            mark_count: 1,
            max_marks,
            seen: [0u32; 320],
            mark_tok: [0u64; 256],
            mark_byte: [0u64; 256],
            plan: BlockPlan::new(),
        }
    }
}

impl Counts {
    pub(crate) fn new(data: &[u8]) -> Counts {
        let mut lately = [8u32; 320];
        counts_init_lately(&mut lately, data);
        Counts {
            lately,
            seen: [0u32; 320],
        }
    }
}

pub(crate) fn deflate_one_table(
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    data: &[u8],
    level: u8,
    sc: &mut EncScratch,
) {
    let n: u64 = data.len() as u64;
    if n > (1u64 << 60) {
        return;
    }
    let is_l1: bool = level < 2;
    let use_wide16: bool = is_l1 && n > 2u64.wrapping_mul(WINDOW);
    let use_wide: bool = is_l1 && n > WINDOW && !use_wide16;
    let (bits, size): (u64, u64) = if n <= 2_048 {
        (11, 2_048)
    } else if n <= 8_192 {
        (13, 8_192)
    } else if use_wide16 {
        (16, 65_536)
    } else if use_wide {
        (15, 32_768)
    } else if is_l1 {
        (14, 16_384)
    } else {
        (15, 32_768)
    };
    let shift: u64 = 64u64.wrapping_sub(bits);
    let mask: u64 = size.wrapping_sub(1);
    let waiting: u64 = if use_wide16 {
        60u64.wrapping_mul(ENC_STRETCH)
    } else if use_wide {
        29u64.wrapping_mul(ENC_STRETCH)
    } else if is_l1 {
        20u64.wrapping_mul(ENC_STRETCH)
    } else {
        61u64.wrapping_mul(ENC_STRETCH)
    };
    let tok_cap: u64 = u64::wrapping_add(
        (if n < waiting { n } else { waiting }),
        2u64.wrapping_mul(ENC_STRETCH),
    );
    let apart: u64 = if use_wide16 {
        4_096
    } else if is_l1 {
        u64::MAX
    } else {
        8_192
    };
    let max_marks: u64 = if use_wide16 {
        24
    } else if is_l1 {
        1
    } else {
        16
    };
    let use_slab_seen: bool = is_l1 && (bits == 14 || use_wide || use_wide16);
    let e_need: u64 = if use_slab_seen { 0 } else { size };
    let e_new: bool = (sc.entries_u32.len() as u64) < e_need;
    if e_new {
        grow_u32_zeroed(&mut sc.entries_u32, e_need);
    }
    let seen_off: u64 = if use_wide16 {
        65_536
    } else if use_wide {
        32_768
    } else {
        16_384
    };
    let tok_off: u64 = if use_slab_seen {
        seen_off.wrapping_add(SYM_STRIDE)
    } else {
        0
    };
    let rows_off: u64 = tok_off.wrapping_add(tok_cap);
    let raw_need: u64 = rows_off.wrapping_add(max_marks.wrapping_mul(SYM_STRIDE));
    let u32_need: u64 = if use_wide16 && raw_need < 131_072 {
        131_072
    } else if use_slab_seen && raw_need < 65_536 {
        65_536
    } else {
        raw_need
    };
    if (sc.slab_u32.len() as u64) < u32_need {
        let _ = ensure_u32_raw(&mut sc.slab_u32, u32_need);
    }
    if (sc.entries_u32.len() as u64) < e_need || (sc.slab_u32.len() as u64) < u32_need {
        return;
    }
    let entries = &mut sc.entries_u32[..e_need as usize];
    if !e_new && !use_slab_seen {
        zero_u32_range(entries, 0, size);
    }
    let slab = &mut sc.slab_u32[..u32_need as usize];
    if use_slab_seen {
        zero_u32_range(slab, 0, seen_off.wrapping_add(SYM_STRIDE));
    }
    zero_u32_range(slab, rows_off, rows_off.wrapping_add(SYM_STRIDE));
    let mut ts = TokStream::new(tok_off, tok_cap, rows_off, apart, max_marks);
    let mut klen: u32 = 5;
    let mut key: u64 = hash_factor(klen);
    let mut at: u64 = 0;
    let mut since: u64 = 0;
    let mut tokens: u64 = 0;
    let mut rate: u64 = 0;
    let mut sparse: bool = false;
    let enc_tail: u64 = if use_wide || use_wide16 {
        ENC_TAIL_32
    } else {
        ENC_TAIL
    };
    let sparse_lim: u64 = if use_wide16 {
        ONE_SPARSE_16
    } else if use_wide {
        ONE_SPARSE_15
    } else {
        ONE_SPARSE
    };
    while n.wrapping_sub(at) > enc_tail {
        if at.wrapping_sub(since) >= WINDOW {
            let cur_rate: u64 = tokens.wrapping_mul(256) / at.wrapping_sub(since);
            let nk: u32 = if use_wide16 {
                let t3: u64 = if klen == 3 { 94 } else { 110 };
                let t4: u64 = if klen <= 4 { 70 } else { 88 };
                let t5: u64 = if klen <= 5 { 42 } else { 56 };
                let t6: u64 = if klen <= 6 { 20 } else { 32 };
                if cur_rate > t3 {
                    3
                } else if cur_rate > t4 {
                    4
                } else if cur_rate > t5 {
                    5
                } else if cur_rate > t6 {
                    6
                } else {
                    7
                }
            } else {
                let for5: u64 = if klen == 5 { 56 } else { 70 };
                let for6: u64 = if klen == 7 { 37 } else { 28 };
                if cur_rate > for5 {
                    5
                } else if cur_rate > for6 {
                    6
                } else {
                    7
                }
            };
            if nk != klen {
                klen = nk;
                key = hash_factor(klen);
                let mut fill: u64 = if at > WINDOW {
                    at.wrapping_sub(WINDOW)
                } else {
                    0
                };
                if use_wide16 {
                    one_rehash_16_slab(data, fill, at, key, slab);
                } else if use_slab_seen {
                    while fill < at {
                        let _ = one_note_hash(slab, mask, shift, key, data, fill);
                        fill = fill.wrapping_add(4);
                    }
                } else {
                    while fill < at {
                        let _ = one_note_hash(entries, mask, shift, key, data, fill);
                        fill = fill.wrapping_add(4);
                    }
                }
            }
            since = at;
            tokens = 0;
        }
        let need_mark: bool = use_wide16
            && ts.mark_count > 0
            && ts.mark_count.wrapping_add(1) < ts.max_marks
            && ts
                .count
                .wrapping_sub(ts.mark_tok[ts.mark_count.wrapping_sub(1) as usize])
                >= ts.apart;
        if !is_l1 || ts.cap.wrapping_sub(ts.count) < ENC_STRETCH.wrapping_add(9) || need_mark {
            if use_slab_seen {
                for si in 0..SYM_STRIDE {
                    ts.seen[si as usize] = slab[seen_off.wrapping_add(si) as usize];
                }
            }
            ts_reserve(slab, &mut ts, w, out, data, at, ENC_STRETCH.wrapping_add(9));
            if use_slab_seen {
                for si in 0..SYM_STRIDE {
                    slab[seen_off.wrapping_add(si) as usize] = ts.seen[si as usize];
                }
            }
        }
        sparse = rate >= sparse_lim && !sparse;
        let most: u64 = if sparse {
            if use_wide || use_wide16 { 512 } else { 256 }
        } else if rate >= sparse_lim {
            16
        } else {
            ENC_STRETCH
        };
        let rem: u64 = n.wrapping_sub(at).wrapping_sub(enc_tail);
        let stop: u64 = at.wrapping_add((if rem < most { rem } else { most }));
        let from: u64 = at;
        let c0: u64 = ts.count;
        let (nat, ncnt_raw): (u64, u64) = if sparse && use_wide16 {
            one_by_pairs_8_16(data, at, stop, key, slab, tok_off.wrapping_add(c0))
        } else if sparse && use_wide {
            one_by_pairs_8_15(data, at, stop, key, slab, tok_off.wrapping_add(c0))
        } else if sparse && use_slab_seen {
            one_by_pairs_8_14(data, at, stop, key, slab, tok_off.wrapping_add(c0))
        } else if sparse {
            one_by_pairs_8(
                data,
                at,
                stop,
                key,
                entries,
                mask,
                shift,
                slab,
                tok_off.wrapping_add(c0),
                &mut ts.seen,
            )
        } else if use_wide16 {
            one_by_pairs_2_16_slab(data, at, stop, key, slab, tok_off.wrapping_add(c0))
        } else if use_wide {
            one_by_pairs_2_15_slab(data, at, stop, key, slab, tok_off.wrapping_add(c0))
        } else if use_slab_seen {
            one_by_pairs_2_14_slab(data, at, stop, key, slab, tok_off.wrapping_add(c0))
        } else if bits == 13 && klen == 5 {
            one_by_pairs_2_13_k5(
                data,
                at,
                stop,
                entries,
                slab,
                tok_off.wrapping_add(c0),
                &mut ts.seen,
            )
        } else {
            one_by_pairs_2_gen(
                data,
                at,
                stop,
                key,
                entries,
                mask,
                shift,
                slab,
                tok_off.wrapping_add(c0),
                &mut ts.seen,
            )
        };
        let ncnt: u64 = ncnt_raw.wrapping_sub(tok_off);
        at = nat;
        ts.count = ncnt;
        let found: u64 = ncnt.wrapping_sub(c0);
        rate = found.wrapping_mul(256) / at.wrapping_sub(from);
        tokens = tokens.wrapping_add(found);
    }
    if use_slab_seen {
        for si in 0..SYM_STRIDE {
            ts.seen[si as usize] = slab[seen_off.wrapping_add(si) as usize];
        }
    }
    ts_reserve(slab, &mut ts, w, out, data, at, n.wrapping_sub(at));
    ts_literals(slab, &mut ts, data, at, n);
    ts_finish(slab, &mut ts, w, out, data);
}

pub(crate) fn deflate_two_tables(
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    data: &[u8],
    sc: &mut EncScratch,
) {
    let n: u64 = data.len() as u64;
    if n > (1u64 << 60) {
        return;
    }
    let mut size: u64 = 256;
    while size < WINDOW && size < n {
        size <<= 1;
    }
    let use_slab32: bool = size == WINDOW;
    let waiting: u64 = 61u64.wrapping_mul(ENC_STRETCH);
    let tok_cap: u64 = u64::wrapping_add(
        (if n < waiting { n } else { waiting }),
        2u64.wrapping_mul(ENC_STRETCH),
    );
    let max_marks: u64 = 36;
    let seen_off: u64 = size.wrapping_mul(2);
    let tok_off: u64 = seen_off.wrapping_add(SYM_STRIDE);
    let rows_off: u64 = tok_off.wrapping_add(tok_cap).wrapping_add(1_024);
    let raw_need: u64 = rows_off.wrapping_add(max_marks.wrapping_mul(SYM_STRIDE));
    let u32_need: u64 = if use_slab32 && raw_need < 131_072 {
        131_072
    } else {
        raw_need
    };
    if (sc.slab_u32.len() as u64) < u32_need {
        let _ = ensure_u32_raw(&mut sc.slab_u32, u32_need);
    }
    if (sc.slab_u32.len() as u64) < u32_need {
        return;
    }
    let slab = &mut sc.slab_u32[..u32_need as usize];
    zero_u32_range(slab, 0, tok_off);
    zero_u32_range(slab, rows_off, rows_off.wrapping_add(SYM_STRIDE));
    let mut ts = TokStream::new(tok_off, tok_cap, rows_off, 2_048, max_marks);
    let mut at: u64 = 0;
    let mut since: u64 = 0;
    let mut tokens: u64 = 0;
    let mut cls: u32 = 1;
    while n.wrapping_sub(at) > ENC_TAIL {
        let was: u32 = cls;
        if at.wrapping_sub(since) >= WINDOW {
            let rate: u64 = tokens.wrapping_mul(256) / at.wrapping_sub(since);
            // two_stretch emits 1 token per literal and 1 token per match, matching [110, 70, 33].
            if cls > 0 {
                let hi: u64 = if cls == 1 {
                    110
                } else if cls == 2 {
                    70
                } else {
                    33
                };
                if rate > hi.wrapping_add((hi >> 3)) {
                    cls = cls.wrapping_sub(1);
                }
            }
            if cls == was && cls < 3 {
                let lo: u64 = if cls == 0 {
                    110
                } else if cls == 1 {
                    70
                } else {
                    33
                };
                if rate < lo.wrapping_sub((lo >> 3)) {
                    cls = cls.wrapping_add(1);
                }
            }
            since = at;
            tokens = 0;
        }
        let kl: u32 = 3u32.wrapping_add(cls);
        let lkl: u32 = if 2u32.wrapping_mul(kl).wrapping_sub(1) > 8 {
            8
        } else {
            2u32.wrapping_mul(kl).wrapping_sub(1)
        };
        let key: u64 = hash_factor(kl);
        let long_key: u64 = hash_factor(lkl);
        if cls != was {
            let fill: u64 = if at > WINDOW {
                at.wrapping_sub(WINDOW)
            } else {
                0
            };
            // `at - since >= WINDOW` implies `n > WINDOW`, so `use_slab32` holds (`size == WINDOW`).
            if use_slab32 {
                two_rehash_slab_32k(data, fill, at, key, long_key, slab);
            }
        }
        let fast_slab: bool = use_slab32 && n > ENC_TAIL_32 && at < n.wrapping_sub(ENC_TAIL_32);
        let tail_guard: u64 = if fast_slab { ENC_TAIL_32 } else { ENC_TAIL };
        let rem: u64 = n.wrapping_sub(at).wrapping_sub(tail_guard);
        let stop: u64 = at.wrapping_add((if rem < ENC_STRETCH { rem } else { ENC_STRETCH }));
        // Reserve `ENC_STRETCH + 2` so `tok_off + ts.count <= 129,343 <= 130,040` on every call.
        let need_mark: bool = ts.mark_count > 0
            && ts.mark_count.wrapping_add(1) < ts.max_marks
            && ts
                .count
                .wrapping_sub(ts.mark_tok[ts.mark_count.wrapping_sub(1) as usize])
                >= ts.apart;
        if ts.cap.wrapping_sub(ts.count) < ENC_STRETCH.wrapping_add(2) || need_mark {
            for si in 0..SYM_STRIDE {
                ts.seen[si as usize] = slab[seen_off.wrapping_add(si) as usize];
            }
            ts_reserve(slab, &mut ts, w, out, data, at, ENC_STRETCH.wrapping_add(2));
            for si in 0..SYM_STRIDE {
                slab[seen_off.wrapping_add(si) as usize] = ts.seen[si as usize];
            }
        }
        let c0: u64 = ts.count;
        let (nat, ncnt): (u64, u64) = if fast_slab {
            let (na, no) = two_stretch_slab(
                data,
                at,
                stop,
                key,
                long_key,
                slab,
                tok_off.wrapping_add(c0),
            );
            (na, no.wrapping_sub(tok_off))
        } else {
            two_stretch_slab_tail(data, at, stop, key, long_key, size, slab, tok_off, c0)
        };
        at = nat;
        ts.count = ncnt;
        tokens = tokens.wrapping_add(ncnt.wrapping_sub(c0));
    }
    for si in 0..SYM_STRIDE {
        ts.seen[si as usize] = slab[seen_off.wrapping_add(si) as usize];
    }
    ts_reserve(slab, &mut ts, w, out, data, at, n.wrapping_sub(at));
    ts_literals(slab, &mut ts, data, at, n);
    ts_finish(slab, &mut ts, w, out, data);
}

pub(crate) fn deflate_lazy(
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    data: &[u8],
    base_depth: u64,
    apart: u64,
    sc: &mut EncScratch,
) {
    let n: u64 = data.len() as u64;
    if n == 0 || n > (1u64 << 60) {
        return;
    }
    let sz: u64 = if n < 2u64.wrapping_mul(WINDOW) {
        n
    } else {
        2u64.wrapping_mul(WINDOW)
    };
    let (mut lm, ltot) = links_meta_new(sz, 0);
    let (mut sm, stot) = links_meta_new(sz, ltot);
    let utot: u64 = ltot.wrapping_add(stot);
    let u_new: bool = (sc.uslab_u16.len() as u64) < utot;
    if u_new {
        grow_u16_zeroed(&mut sc.uslab_u16, utot);
    }
    if (sc.uslab_u16.len() as u64) < utot || utot > (1u64 << 60) {
        return;
    }
    if lm.earlier_off > utot
        || lm.earlier_len > utot.wrapping_sub(lm.earlier_off)
        || sm.earlier_off > utot
        || sm.earlier_len > utot.wrapping_sub(sm.earlier_off)
    {
        return;
    }
    let uslab = &mut sc.uslab_u16[..utot as usize];
    if !u_new {
        zero_u16_range(uslab, 0, utot);
    }
    let waiting: u64 = 61u64.wrapping_mul(ENC_STRETCH);
    let tok_cap: u64 = u64::wrapping_add(
        (if n < waiting { n } else { waiting }),
        2u64.wrapping_mul(ENC_STRETCH),
    );
    let max_marks: u64 = if apart <= 1_024 { 68 } else { 36 };
    let u32_need: u64 = tok_cap.wrapping_add(max_marks.wrapping_mul(SYM_STRIDE));
    if (sc.slab_u32.len() as u64) < u32_need {
        let _ = ensure_u32_raw(&mut sc.slab_u32, u32_need);
    }
    if (sc.slab_u32.len() as u64) < u32_need || tok_cap == 0 {
        return;
    }
    let slab = &mut sc.slab_u32[..u32_need as usize];
    zero_u32_range(slab, tok_cap, tok_cap.wrapping_add(SYM_STRIDE));
    let mut ts = TokStream::new(0, tok_cap, tok_cap, apart, max_marks);
    let mut counts = Counts::new(data);
    ts_literal(slab, &mut ts, data[0]);
    let mut at: u64 = 1;
    let mut linked: u64 = 0;
    let mut turn: u64 = 0;
    let mut is_dear: bool = true;
    while n.wrapping_sub(at) > ENC_TAIL {
        let rem: u64 = n.wrapping_sub(at).wrapping_sub(ENC_TAIL);
        let stop: u64 = at.wrapping_add((if rem < ENC_STRETCH { rem } else { ENC_STRETCH }));
        ts_reserve(slab, &mut ts, w, out, data, at, stop.wrapping_sub(at));
        turn = turn.wrapping_add(1);
        if (turn & 15) == 8 {
            counts_learn(&mut counts, ts.seen);
            let nd: bool = counts_are_dear(&counts, is_dear);
            if nd != is_dear {
                linked = if at > WINDOW {
                    at.wrapping_sub(WINDOW)
                } else {
                    0
                };
                is_dear = nd;
            }
        }
        let (least, key): (u32, u32) = if is_dear { (3, 5) } else { (4, 7) };
        let tail_room: u64 = n.wrapping_sub(8).wrapping_sub(stop);
        let ahead: u64 = stop.wrapping_add(
            (if tail_room < MAX_MATCH {
                tail_room
            } else {
                MAX_MATCH
            }),
        );
        links_add(uslab, &mut lm, data, linked, ahead, key);
        links_add(uslab, &mut sm, data, linked, ahead, least);
        linked = ahead;
        let learly =
            &uslab[lm.earlier_off as usize..lm.earlier_off.wrapping_add(lm.earlier_len) as usize];
        let searly =
            &uslab[sm.earlier_off as usize..sm.earlier_off.wrapping_add(sm.earlier_len) as usize];
        let depth: u64 = links_depth(learly, lm.mask, at, stop, base_depth);
        at = lazy_stretch(
            data,
            at,
            stop,
            least as u64,
            key.wrapping_sub(2) as u64,
            depth,
            learly,
            lm.mask,
            searly,
            sm.mask,
            slab,
            &mut ts,
        );
    }
    ts_reserve(slab, &mut ts, w, out, data, at, n.wrapping_sub(at));
    ts_literals(slab, &mut ts, data, at, n);
    ts_finish(slab, &mut ts, w, out, data);
}

pub(crate) fn deflate_planned(
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    data: &[u8],
    level: u8,
    sc: &mut EncScratch,
) {
    let n: u64 = data.len() as u64;
    if n > (1u64 << 60) {
        return;
    }
    let eff: PlanEffort = plan_effort(level);
    let has_short: bool = eff.short_dear > 0;
    let (mut lm, ltot) = links_meta_new(n, 0);
    let (mut sm, stot) = if has_short {
        links_meta_new(n, ltot)
    } else {
        (lm, 0)
    };
    let u16_len: u64 = ltot.wrapping_add(stot);
    let hlen: u64 = lm.head_len;
    let waiting: u64 = 61u64.wrapping_mul(ENC_STRETCH);
    let tok_cap: u64 = if n <= LINK_PART {
        n.wrapping_add(16)
    } else {
        u64::wrapping_add(
            (if n < waiting { n } else { waiting }),
            2u64.wrapping_mul(ENC_STRETCH),
        )
    };
    let leads_len: u64 = if has_short {
        4u64.wrapping_mul(LINK_PART)
    } else {
        2u64.wrapping_mul(LINK_PART)
    };
    let est_marks: u64 = if eff.apart > 0 {
        (n / eff.apart).wrapping_add(4)
    } else {
        eff.max_marks
    };
    let max_marks: u64 = if est_marks < eff.max_marks {
        est_marks
    } else {
        eff.max_marks
    };
    let rows_off: u64 = tok_cap.wrapping_add(leads_len);
    let u32_need: u64 = rows_off.wrapping_add(max_marks.wrapping_mul(SYM_STRIDE));
    // One-shot calls allocate 4 Vec slabs (uslab_u16, slab_u32, table_u64, copy_u8).
    // Scratch-reused calls reuse uslab_u16 and zero only the hash-head slice via memset.
    let u_new: bool = (sc.uslab_u16.len() as u64) < u16_len;
    if u_new {
        grow_u16_zeroed(&mut sc.uslab_u16, u16_len);
    }
    if (sc.slab_u32.len() as u64) < u32_need {
        let _ = ensure_u32_raw(&mut sc.slab_u32, u32_need);
    }
    if (sc.table_u64.len() as u64) < PLAN_TABLE || !sc.table_init {
        ensure_table_u64(sc);
    }
    if (sc.copy_u8.len() as u64) < PLAN_WINDOW || !sc.copy_init {
        ensure_copy_window(sc);
    }
    if (sc.uslab_u16.len() as u64) < u16_len
        || (sc.slab_u32.len() as u64) < u32_need
        || (sc.table_u64.len() as u64) < PLAN_TABLE
        || (sc.copy_u8.len() as u64) < PLAN_WINDOW
    {
        return;
    }
    if u16_len > (1u64 << 60)
        || u32_need > (1u64 << 60)
        || tok_cap > u32_need
        || leads_len > u32_need.wrapping_sub(tok_cap)
        || lm.earlier_off > u16_len
        || lm.mask >= u16_len.wrapping_sub(lm.earlier_off)
        || sm.earlier_off > u16_len
        || sm.mask >= u16_len.wrapping_sub(sm.earlier_off)
    {
        return;
    }
    let mut dirty_lo: u64 = sc.copy_dirty_lo;
    let mut dirty_hi: u64 = sc.copy_dirty_hi;
    // Mark the full copy window dirty upfront so an unwinding trap restores 0xf7 sentinels
    // on the next call; narrow back to [dirty_lo, dirty_hi) on normal exit.
    sc.copy_dirty_lo = 0;
    sc.copy_dirty_hi = PLAN_WINDOW;
    let uslab = &mut sc.uslab_u16[..u16_len as usize];
    if !u_new {
        zero_u16_range(uslab, lm.head_off, lm.head_off.wrapping_add(hlen));
        if has_short {
            zero_u16_range(uslab, sm.head_off, sm.head_off.wrapping_add(hlen));
        }
    }
    let slab = &mut sc.slab_u32[..u32_need as usize];
    zero_u32_range(slab, rows_off, rows_off.wrapping_add(SYM_STRIDE));
    let table = &mut sc.table_u64[..PLAN_TABLE as usize];
    let wcopy = &mut sc.copy_u8[..PLAN_WINDOW as usize];
    let mut ts = TokStream::new(0, tok_cap, rows_off, eff.apart, max_marks);
    let mut counts = Counts::new(data);
    let mut from: u64 = 0;
    let mut at: u64 = 0;
    let mut is_dear: bool = true;
    let mut incomp_streak: u64 = 0;
    while from < n {
        let left: u64 = n.wrapping_sub(from);
        if left <= 8 {
            if at < n {
                ts_reserve(slab, &mut ts, w, out, data, at, n.wrapping_sub(at));
                ts_literals(slab, &mut ts, data, at, n);
                at = n;
            }
            break;
        }
        let len: u64 = if left < LINK_PART { left } else { LINK_PART };
        let part_end: u64 = from.wrapping_add(len);
        // Fast RLE skip for long uniform runs (>= 16 KiB, merging consecutive uniform 4 KiB parts).
        if left >= 4u64.wrapping_mul(LINK_PART)
            && from <= n.wrapping_sub(4u64.wrapping_mul(LINK_PART))
        {
            let b0: u8 = data[from as usize];
            let w0: u64 = (b0 as u64).wrapping_mul(0x0101_0101_0101_0101);
            if load_u64_le(data, from) == w0
                && load_u64_le(
                    data,
                    from.wrapping_add(4u64.wrapping_mul(LINK_PART))
                        .wrapping_sub(8),
                ) == w0
                && is_all_byte_simd(data, from, 4u64.wrapping_mul(LINK_PART), b0)
            {
                let (run_end, nat, ndear) = plan_rle_skip(
                    data,
                    from,
                    at,
                    b0,
                    w0,
                    eff,
                    has_short,
                    is_dear,
                    uslab,
                    &mut lm,
                    &mut sm,
                    slab,
                    &mut ts,
                    &mut counts,
                    w,
                    out,
                );
                from = run_end;
                at = nat;
                is_dear = ndear;
                incomp_streak = 0;
                continue;
            }
        }
        if incomp_streak >= 8
            && from >= PLAN_HERE
            && at == from
            && left >= LINK_PART
            && plan_part_high_entropy(data, from, 1_660)
        {
            let (run_end, is_done) = plan_stored_skip(
                data, from, has_short, &mut lm, &mut sm, slab, &mut ts, w, out,
            );
            if is_done {
                sc.copy_dirty_lo = dirty_lo;
                sc.copy_dirty_hi = dirty_hi;
                return;
            }
            from = run_end;
            at = run_end;
            incomp_streak = 0;
            continue;
        }
        let use_direct: bool = from >= PLAN_HERE && left >= PLAN_WINDOW.wrapping_sub(PLAN_HERE);
        if !use_direct {
            let before: u64 = if from < PLAN_HERE { from } else { PLAN_HERE };
            let after: u64 = if left < LINK_PART.wrapping_add(512) {
                left
            } else {
                LINK_PART.wrapping_add(512)
            };
            let new_lo: u64 = PLAN_HERE.wrapping_sub(before);
            let new_hi: u64 = PLAN_HERE.wrapping_add(after);
            if dirty_lo < new_lo {
                fill_u8_range(wcopy, dirty_lo, new_lo, 0xf7);
            }
            if new_hi < dirty_hi {
                fill_u8_range(wcopy, new_hi, dirty_hi, 0xf7);
            }
            copy_window_bytes(
                wcopy,
                new_lo,
                data,
                from.wrapping_sub(before),
                before.wrapping_add(after),
            );
            dirty_lo = new_lo;
            dirty_hi = new_hi;
        }
        let was_dear: bool = is_dear;
        if (from & 4u64.wrapping_mul(LINK_PART).wrapping_sub(1)) == 2u64.wrapping_mul(LINK_PART) {
            let reset: bool = (from & 64u64.wrapping_mul(LINK_PART).wrapping_sub(1))
                == 2u64.wrapping_mul(LINK_PART)
                && counts_doubt(&mut counts);
            is_dear = reset || counts_are_dear(&counts, was_dear);
        }
        let linked: u64 = if is_dear == was_dear {
            lm.next
        } else if from > WINDOW {
            from.wrapping_sub(WINDOW)
        } else {
            0
        };
        let max_link: u64 = if len < left.wrapping_sub(8) {
            len
        } else {
            left.wrapping_sub(8)
        };
        let to_link: u64 = from.wrapping_add(max_link);
        let lk: u32 = if is_dear { eff.key_dear } else { eff.key_cheap };
        let sk: u32 = if is_dear {
            eff.short_dear
        } else {
            eff.short_cheap
        };
        links_add(uslab, &mut lm, data, linked, to_link, lk);
        if has_short {
            let slinked: u64 = if is_dear == was_dear {
                sm.next
            } else if from > WINDOW {
                from.wrapping_sub(WINDOW)
            } else {
                0
            };
            links_add(uslab, &mut sm, data, slinked, to_link, sk);
        }
        let le_base: u64 = lm.earlier_off.wrapping_add((from & lm.mask));
        let se_base: u64 = sm.earlier_off.wrapping_add((from & sm.mask));
        if le_base > u16_len
            || LINK_PART > u16_len.wrapping_sub(le_base)
            || se_base > u16_len
            || LINK_PART > u16_len.wrapping_sub(se_base)
        {
            return;
        }
        if max_link < len {
            let mut z: u64 = max_link;
            while z < len {
                uslab[le_base.wrapping_add(z) as usize] = 0;
                if has_short {
                    uslab[se_base.wrapping_add(z) as usize] = 0;
                }
                z = z.wrapping_add(1);
            }
        }
        let win = if use_direct {
            &data[from.wrapping_sub(PLAN_HERE) as usize..n as usize]
        } else {
            &*wcopy
        };
        let check_base: u64 = if has_short { se_base } else { le_base };
        let is_planned: bool = len < LINK_PART
            || (check_base <= u16_len.wrapping_sub(LINK_PART)
                && plan_has_matches(
                    win,
                    from,
                    &uslab[check_base as usize..check_base.wrapping_add(LINK_PART) as usize],
                ));
        if is_planned {
            plan_lay_out(
                from,
                len,
                &uslab[le_base as usize..le_base.wrapping_add(len) as usize],
                slab,
                tok_cap,
            );
            if has_short {
                plan_lay_out(
                    from,
                    len,
                    &uslab[se_base as usize..se_base.wrapping_add(len) as usize],
                    slab,
                    tok_cap.wrapping_add(2u64.wrapping_mul(LINK_PART)),
                );
            }
            counts_price(&counts, table);
            let earlier = &uslab[lm.earlier_off as usize
                ..lm.earlier_off.wrapping_add(lm.mask).wrapping_add(1) as usize];
            let depth: u64 = links_depth(earlier, lm.mask, from, part_end, eff.depth);
            let leads = &slab[tok_cap as usize..tok_cap.wrapping_add(leads_len) as usize];
            if !has_short {
                plan_run_long(
                    win, from, len, depth, eff.cover, earlier, lm.mask, leads, table,
                );
            } else {
                if eff.long == 4 {
                    plan_run_both_4(
                        win, from, len, depth, eff.cover, earlier, lm.mask, leads, table,
                    );
                } else {
                    plan_run_both(
                        win, from, len, eff.long, depth, eff.cover, earlier, lm.mask, leads, table,
                    );
                }
            }
        }
        if (table.len() as u64) < PLAN_TABLE {
            return;
        }
        let steps = &table[PLAN_STEPS as usize..PLAN_TABLE as usize];
        while at < part_end {
            let rem_p: u64 = part_end.wrapping_sub(at);
            let stop: u64 = at.wrapping_add(
                (if rem_p < ENC_STRETCH {
                    rem_p
                } else {
                    ENC_STRETCH
                }),
            );
            ts_reserve(slab, &mut ts, w, out, data, at, stop.wrapping_sub(at));
            if is_planned {
                if use_direct {
                    let (nat, ncnt) = {
                        let cnt_in = ts.count;
                        plan_hurry_direct(from, at, stop, steps, slab, cnt_in, &mut ts.seen)
                    };
                    at = nat;
                    ts.count = ncnt;
                } else {
                    let (nat, ncnt) = {
                        let cnt_in = ts.count;
                        plan_hurry_edge(n, from, at, stop, steps, slab, cnt_in, &mut ts.seen)
                    };
                    at = nat;
                    ts.count = ncnt;
                }
                if at < stop {
                    at = plan_follow(data, from, at, stop, steps, slab, &mut ts);
                }
            } else {
                ts_literals(slab, &mut ts, data, at, stop);
                at = stop;
            }
        }
        incomp_streak = if is_planned {
            0
        } else {
            incomp_streak.wrapping_add(1)
        };
        if part_end < n {
            counts_learn(&mut counts, ts.seen);
        }
        from = part_end;
    }
    sc.copy_dirty_lo = dirty_lo;
    sc.copy_dirty_hi = dirty_hi;
    ts_finish(slab, &mut ts, w, out, data);
}

pub(crate) fn encode_small_u16(
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    input: &[u8],
    bits: u64,
    head: &mut [u16],
    prev: &mut [u16],
    toks: &mut [u32],
) {
    let n: u64 = input.len() as u64;
    let hmask: u64 = (head.len() as u64).wrapping_sub(1);
    let shift: u64 = 64u64.wrapping_sub(bits) & 63;
    let factor: u64 = hash_factor(3);
    let mut lit_freq = [0u32; 286];
    let mut dist_freq = [0u32; 30];
    lit_freq[256] = 1;
    let scan_end: u64 = if n >= 3 { n.wrapping_sub(2) } else { 0 };
    let mut at: u64 = 0;
    let mut nt: u64 = 0;
    while at < scan_end {
        let v: u64 = input[at as usize] as u64
            | ((input[at.wrapping_add(1) as usize] as u64) << 8)
            | ((input[at.wrapping_add(2) as usize] as u64) << 16);
        let h: u64 = v.wrapping_mul(factor).wrapping_shr(shift as u32) & hmask;
        let c0: u16 = head[h as usize];
        prev[at as usize] = c0;
        head[h as usize] = at as u16;
        let (mut best, mut dist) = small_find_u16(input, at, c0, prev, 24);
        if best >= 3 {
            let mut ins: u64 = at.wrapping_add(1);
            if at.wrapping_add(1) < scan_end && best < 64 {
                let at2: u64 = at.wrapping_add(1);
                let v2: u64 = input[at2 as usize] as u64
                    | ((input[at2.wrapping_add(1) as usize] as u64) << 8)
                    | ((input[at2.wrapping_add(2) as usize] as u64) << 16);
                let h2: u64 = v2.wrapping_mul(factor).wrapping_shr(shift as u32) & hmask;
                let c2: u16 = head[h2 as usize];
                prev[at2 as usize] = c2;
                head[h2 as usize] = at2 as u16;
                ins = at2.wrapping_add(1);
                let (b2, d2) = small_find_u16(input, at2, c2, prev, 8);
                if b2 > best.wrapping_add(1) || (b2 == best.wrapping_add(1) && d2 < dist) {
                    let lb: u64 = input[at as usize] as u64;
                    lit_freq[lb as usize] = lit_freq[lb as usize].wrapping_add(1);
                    toks[nt as usize] = lb as u32;
                    nt = nt.wrapping_add(1);
                    at = at2;
                    best = b2;
                    dist = d2;
                }
            }
            let k_end: u64 = if at.wrapping_add(best) < scan_end {
                at.wrapping_add(best)
            } else {
                scan_end
            };
            let mut k: u64 = ins;
            while k < k_end {
                let vk: u64 = input[k as usize] as u64
                    | ((input[k.wrapping_add(1) as usize] as u64) << 8)
                    | ((input[k.wrapping_add(2) as usize] as u64) << 16);
                let hk: u64 = vk.wrapping_mul(factor).wrapping_shr(shift as u32) & hmask;
                prev[k as usize] = head[hk as usize];
                head[hk as usize] = k as u16;
                k = k.wrapping_add(1);
            }
            let li: u64 = LEN_SYM[best as usize] as u64;
            let di: u64 = distance_index(dist);
            lit_freq[257u64.wrapping_add(li) as usize] =
                lit_freq[257u64.wrapping_add(li) as usize].wrapping_add(1);
            dist_freq[di as usize] = dist_freq[di as usize].wrapping_add(1);
            toks[nt as usize] = pack_match(best, di, dist);
            nt = nt.wrapping_add(1);
            at = at.wrapping_add(best);
        } else {
            let bi: u64 = input[at as usize] as u64;
            lit_freq[bi as usize] = lit_freq[bi as usize].wrapping_add(1);
            toks[nt as usize] = bi as u32;
            nt = nt.wrapping_add(1);
            at = at.wrapping_add(1);
        }
    }
    while at < n {
        let bi: u64 = input[at as usize] as u64;
        lit_freq[bi as usize] = lit_freq[bi as usize].wrapping_add(1);
        toks[nt as usize] = bi as u32;
        nt = nt.wrapping_add(1);
        at = at.wrapping_add(1);
    }
    let mut plan = BlockPlan::new();
    emit_block_choice(
        w,
        out,
        input,
        0,
        n,
        true,
        &toks[..nt as usize],
        &lit_freq,
        &dist_freq,
        &mut plan,
    );
}
