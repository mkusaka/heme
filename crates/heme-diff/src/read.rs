//! `apps/bdiff/read.blood`.
use crate::*;

pub(crate) const SCAN_CHUNK: u64 = 65_536;

pub(crate) const STRIPE_SIZE: u64 = 16 * SCAN_CHUNK;

/// Compare independent ranges with positioned reads. A worker returns
/// the first unverified chunk, never a claim about bytes past a short
/// read. Descriptors stay open in the parent until every task joins.
pub(crate) fn equal_until(a: i32, b: i32, start: u64, end: u64) -> u64 {
    let mut left = Bytes::with_capacity(SCAN_CHUNK as usize);
    let mut right = Bytes::with_capacity(SCAN_CHUNK as usize);
    let mut at = start;
    while at < end {
        let n = SCAN_CHUNK.min(end - at);
        left.clear();
        right.clear();
        let na = match rt::bytes::bytes_::read_at(&mut left, a, at, n) {
            Ok(v) => v,
            Err(Errno { .. }) => return at,
        };
        let nb = match rt::bytes::bytes_::read_at(&mut right, b, at, n) {
            Ok(v) => v,
            Err(Errno { .. }) => return at,
        };
        if na != n || nb != n || !rt::bytes::eq(&left, &right) {
            break;
        }
        at += n;
    }
    at
}

/// Reduce from the front: matches after the first difference cannot
/// extend the prefix. Keep cuts on the serial scanner's chunk grid.
pub(crate) fn prefix_wave(a: i32, b: i32, start: u64, end: u64, width: u64) -> u64 {
    if width == 1 {
        return equal_until(a, b, start, end);
    }
    // Range `k` is `cuts[k]..cuts[k + 1]`; each cut splits its prefix on the chunk grid.
    let mut cuts: Vec<u64> = vec![start; (width + 1) as usize];
    cuts[width as usize] = end;
    for j in 0..width - 1 {
        let k = width - j;
        let chunks = (cuts[k as usize] - start - 1) / SCAN_CHUNK + 1;
        cuts[(k - 1) as usize] = start + chunks * (k - 1) / k * SCAN_CHUNK;
    }
    let mut ks: Vec<u64> = Vec::with_capacity(width as usize);
    for k in 0..width {
        ks.push(k);
    }
    let stops = rt::tasks::par_map(&ks, |&k| {
        equal_until(a, b, cuts[k as usize], cuts[(k + 1) as usize])
    });
    for k in 0..width - 1 {
        if stops[k as usize] < cuts[(k + 1) as usize] {
            return stops[k as usize];
        }
    }
    stops[(width - 1) as usize]
}

/// Bound speculative I/O on a same-size edit. A wave reads at most
/// 1 MiB per worker before checking for a mismatch in earlier ranges.
pub(crate) fn parallel_prefix(a: i32, b: i32, start: u64, end: u64, width: u64) -> u64 {
    let mut at = start;
    let wave = width * STRIPE_SIZE;
    while at < end {
        let stop = at + (end - at).min(wave);
        let n = width.min((stop - at - 1) / SCAN_CHUNK + 1);
        at = prefix_wave(a, b, at, stop, n);
        if at < stop {
            break;
        }
    }
    at
}

/// Linux diffutils probes one filesystem block, not the editor library's
/// 8 KiB sniff. The CLI always probes the start of the *original* input.
pub(crate) const PROBE: u64 = 4096;

pub(crate) fn binary(d: &[u8]) -> bool {
    heme_diff_lib::is_binary(&d[..(d.len() as u64).min(PROBE) as usize])
}

pub(crate) fn incomplete(d: &[u8]) -> bool {
    !d.is_empty() && d[d.len() - 1] != b'\n'
}

pub(crate) fn stats_line(o: &Options, pair: &Pair, s: heme_diff_lib::Stats) -> Result<u8, IoError> {
    message(
        o,
        pair,
        "",
        " -> ",
        &rt::text(&[
            &": +",
            &s.added,
            &" -",
            &s.deleted,
            &" (",
            &s.equal,
            &" unchanged)\n",
        ]),
        NameStyle::Raw,
    )?;
    if s.added + s.deleted == 0 {
        Ok(0)
    } else {
        Ok(1)
    }
}

pub(crate) fn same_result(
    o: &Options,
    pair: &Pair,
    binary_file: bool,
    lines: u64,
) -> Result<u8, IoError> {
    if !o.stat || o.brief {
        return Ok(0);
    }
    if binary_file {
        return identical(o, pair);
    }
    stats_line(
        o,
        pair,
        heme_diff_lib::Stats {
            added: 0,
            deleted: 0,
            equal: lines,
        },
    )
}

/// Whole lines skipped by the file scanner. Renderers need the first
/// line number; --stat needs both counts to recover the original baseline.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Omitted {
    pub(crate) before: u64,
    pub(crate) after: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TrimState {
    Unclipped,
    Pretrimmed(heme_diff_lib::Window),
}

#[inline(always)]
pub(crate) fn is_hws(c: u8) -> bool {
    c == b' ' || (c <= 13 && c >= 9 && c != b'\n')
}

#[inline(always)]
pub(crate) fn step_ws(
    a: &[u8],
    i: &mut u64,
    b: &[u8],
    j: &mut u64,
    space: heme_diff_lib::Space,
    prev_ws: bool,
) -> u8 {
    let i0 = *i;
    let j0 = *j;
    while *i < a.len() as u64 && is_hws(a[*i as usize]) {
        *i = (*i).wrapping_add(1);
    }
    while *j < b.len() as u64 && is_hws(b[*j as usize]) {
        *j = (*j).wrapping_add(1);
    }
    if *i == i0 && *j == j0 {
        return 0;
    }
    if (*i == a.len() as u64 || a[*i as usize] == b'\n')
        && (*j == b.len() as u64 || b[*j as usize] == b'\n')
    {
        if *i < a.len() as u64 {
            *i = (*i).wrapping_add(1);
        }
        if *j < b.len() as u64 {
            *j = (*j).wrapping_add(1);
        }
        return 2;
    }
    if space == heme_diff_lib::Space::Trailing
        || (space == heme_diff_lib::Space::Change && !prev_ws && (*i == i0 || *j == j0))
    {
        0
    } else {
        1
    }
}

pub(crate) fn same_lines_ws_tail(
    a: &[u8],
    i0: u64,
    b: &[u8],
    j0: u64,
    space: heme_diff_lib::Space,
    icase: bool,
    bol: bool,
    pws: bool,
) -> bool {
    let mut i = i0;
    let mut j = j0;
    let mut at_bol = bol;
    let mut prev_ws = pws;
    while i < a.len() as u64 && j < b.len() as u64 {
        let s = i;
        if icase {
            while i < a.len() as u64
                && j < b.len() as u64
                && a[i as usize].to_ascii_lowercase() == b[j as usize].to_ascii_lowercase()
            {
                i = i.wrapping_add(1);
                j = j.wrapping_add(1);
            }
        } else {
            while i < a.len() as u64 && j < b.len() as u64 && a[i as usize] == b[j as usize] {
                i = i.wrapping_add(1);
                j = j.wrapping_add(1);
            }
        }
        if i > s {
            let c = a[i.wrapping_sub(1) as usize];
            at_bol = c == b'\n';
            prev_ws = is_hws(c);
        }
        if i == a.len() as u64 || j == b.len() as u64 {
            break;
        }
        let st = step_ws(a, &mut i, b, &mut j, space, prev_ws);
        if st == 0 {
            return false;
        }
        at_bol = st == 2;
        prev_ws = false;
    }
    if !at_bol {
        while i < a.len() as u64 && is_hws(a[i as usize]) {
            i = i.wrapping_add(1);
        }
        if i < a.len() as u64 && a[i as usize] == b'\n' {
            i = i.wrapping_add(1);
        }
        while j < b.len() as u64 && is_hws(b[j as usize]) {
            j = j.wrapping_add(1);
        }
        if j < b.len() as u64 && b[j as usize] == b'\n' {
            j = j.wrapping_add(1);
        }
    }
    i == a.len() as u64 && j == b.len() as u64
}

pub(crate) fn same_lines_ws(a: &[u8], b: &[u8], space: heme_diff_lib::Space) -> bool {
    let mut i: u64 = 0;
    let mut j: u64 = 0;
    let mut at_bol = true;
    let mut prev_ws = false;
    if a.len() >= 32 && b.len() >= 32 {
        let lima = (a.len() as u64).wrapping_sub(32);
        let limb = (b.len() as u64).wrapping_sub(32);
        while i <= lima && j <= limb {
            let i0 = i;
            while i <= lima && j <= limb {
                let m = (!U8x32::load(a, i as usize).eq(U8x32::load(b, j as usize))).bitmask();
                if m != 0 {
                    let d = m.trailing_zeros() as u32 as u64;
                    i = i.wrapping_add(d);
                    j = j.wrapping_add(d);
                    break;
                }
                i = i.wrapping_add(32);
                j = j.wrapping_add(32);
            }
            prev_ws = if i > i0 {
                let c = a[i.wrapping_sub(1) as usize];
                at_bol = c == b'\n';
                is_hws(c)
            } else {
                false
            };
            if i > lima || j > limb {
                break;
            }
            let st = step_ws(a, &mut i, b, &mut j, space, prev_ws);
            if st == 0 {
                return false;
            }
            at_bol = st == 2;
            prev_ws = false;
        }
    }
    same_lines_ws_tail(a, i, b, j, space, false, at_bol, prev_ws)
}

pub(crate) fn same_lines_ws_ic(a: &[u8], b: &[u8], space: heme_diff_lib::Space) -> bool {
    let mut i: u64 = 0;
    let mut j: u64 = 0;
    let mut at_bol = true;
    let mut prev_ws = false;
    if a.len() >= 32 && b.len() >= 32 {
        let lima = (a.len() as u64).wrapping_sub(32);
        let limb = (b.len() as u64).wrapping_sub(32);
        while i <= lima && j <= limb {
            let i0 = i;
            while i <= lima && j <= limb {
                let va = U8x32::load(a, i as usize).to_ascii_lower();
                let vb = U8x32::load(b, j as usize).to_ascii_lower();
                let m = (!va.eq(vb)).bitmask();
                if m != 0 {
                    let d = m.trailing_zeros() as u32 as u64;
                    i = i.wrapping_add(d);
                    j = j.wrapping_add(d);
                    break;
                }
                i = i.wrapping_add(32);
                j = j.wrapping_add(32);
            }
            prev_ws = if i > i0 {
                let c = a[i.wrapping_sub(1) as usize];
                at_bol = c == b'\n';
                is_hws(c)
            } else {
                false
            };
            if i > lima || j > limb {
                break;
            }
            let st = step_ws(a, &mut i, b, &mut j, space, prev_ws);
            if st == 0 {
                return false;
            }
            at_bol = st == 2;
            prev_ws = false;
        }
    }
    same_lines_ws_tail(a, i, b, j, space, true, at_bol, prev_ws)
}

#[inline(always)]
pub(crate) fn crlf_matches_lf(cr: &[u8], i: u64, lf: &[u8], j: u64) -> bool {
    (cr.len() as u64).wrapping_sub(i) > 1
        && cr[i as usize] == b'\r'
        && cr[i.wrapping_add(1) as usize] == b'\n'
        && lf[j as usize] == b'\n'
        && (j == 0 || lf[j.wrapping_sub(1) as usize] != b'\r')
}

pub(crate) fn same_without_crlf(a: &[u8], b: &[u8]) -> bool {
    let mut i: u64 = 0;
    let mut j: u64 = 0;
    if a.len() >= 32 && b.len() >= 32 {
        let lima = (a.len() as u64).wrapping_sub(32);
        let limb = (b.len() as u64).wrapping_sub(32);
        while i <= lima && j <= limb {
            let m = (!U8x32::load(a, i as usize).eq(U8x32::load(b, j as usize))).bitmask();
            if m == 0 {
                i = i.wrapping_add(32);
                j = j.wrapping_add(32);
                continue;
            }
            let d = m.trailing_zeros() as u32 as u64;
            i = i.wrapping_add(d);
            j = j.wrapping_add(d);
            if crlf_matches_lf(a, i, b, j) {
                i = i.wrapping_add(2);
                j = j.wrapping_add(1);
            } else if crlf_matches_lf(b, j, a, i) {
                i = i.wrapping_add(1);
                j = j.wrapping_add(2);
            } else {
                return false;
            }
        }
    }
    while i < a.len() as u64 && j < b.len() as u64 {
        if a[i as usize] == b[j as usize] {
            i = i.wrapping_add(1);
            j = j.wrapping_add(1);
        } else if crlf_matches_lf(a, i, b, j) {
            i = i.wrapping_add(2);
            j = j.wrapping_add(1);
        } else if crlf_matches_lf(b, j, a, i) {
            i = i.wrapping_add(1);
            j = j.wrapping_add(2);
        } else {
            return false;
        }
    }
    i == a.len() as u64 && j == b.len() as u64
}

pub(crate) fn eq_and_count_nl(a: &[u8], b: &[u8]) -> (bool, u64) {
    let n = a.len() as u64;
    if n != b.len() as u64 {
        return (false, 0);
    }
    let mut total: u64 = 0;
    let mut at: u64 = 0;
    if n >= 128 {
        let nl = U8x32::splat(b'\n');
        let vz = U8x32::splat(0);
        let vo = U8x32::splat(1);
        while n.wrapping_sub(at) >= 128 {
            let rem = n.wrapping_sub(at) >> 7u64;
            let span = (if rem < 255 { rem } else { 255 }) << 7u64;
            let ba = &a[at as usize..at.wrapping_add(span) as usize];
            let bb = &b[at as usize..at.wrapping_add(span) as usize];
            if ba.len() >= 128 && bb.len() == ba.len() {
                let mut a0 = vz;
                let mut a1 = vz;
                let mut a2 = vz;
                let mut a3 = vz;
                let mut j: u64 = 0;
                let lim = (ba.len() as u64).wrapping_sub(128);
                while j <= lim {
                    let w0_: &[_; 128] = rt::window(ba, j);
                    let x0 = U8x32::load(w0_, 0);
                    let x1 = U8x32::load(w0_, 32);
                    let x2 = U8x32::load(w0_, 64);
                    let x3 = U8x32::load(w0_, 96);
                    let w1_: &[_; 128] = rt::window(bb, j);
                    let e0 = x0.eq(U8x32::load(w1_, 0)) & x1.eq(U8x32::load(w1_, 32));
                    let e1 = x2.eq(U8x32::load(w1_, 64)) & x3.eq(U8x32::load(w1_, 96));
                    if !(e0 & e1).all() {
                        return (false, 0);
                    }
                    a0 = a0 + x0.eq(nl).select(vo, vz);
                    a1 = a1 + x1.eq(nl).select(vo, vz);
                    a2 = a2 + x2.eq(nl).select(vo, vz);
                    a3 = a3 + x3.eq(nl).select(vo, vz);
                    j = j.wrapping_add(128);
                }
                let r0 = a0.to_array();
                let r1 = a1.to_array();
                let r2 = a2.to_array();
                let r3 = a3.to_array();
                for k in 0u64..32 {
                    total = total.wrapping_add(
                        (r0[k as usize] as u64)
                            .wrapping_add(r1[k as usize] as u64)
                            .wrapping_add(r2[k as usize] as u64)
                            .wrapping_add(r3[k as usize] as u64),
                    );
                }
            }
            at = at.wrapping_add(span);
        }
    }
    if at < n {
        if !rt::bytes::eq(&a[at as usize..n as usize], &b[at as usize..n as usize]) {
            return (false, 0);
        }
        total = total.wrapping_add(rt::bytes::count_byte(&a[at as usize..n as usize], b'\n'));
    }
    (true, total)
}

pub(crate) fn report(
    a: &[u8],
    b: &[u8],
    o: &Options,
    pair: &Pair,
    omitted: Omitted,
    trim: TrimState,
) -> Result<u8, IoError> {
    let columns = matches!(o.style, Style::Columns) && !o.suppress_common && !o.brief && !o.stat;
    if !columns && !o.stat && o.comparison.normalizes() {
        let sp = o.comparison.space;
        let eq = if sp == heme_diff_lib::Space::Exact {
            heme_diff_lib::same_lines(a, b, o.comparison)
        } else if o.comparison.ignore_case {
            same_lines_ws_ic(a, b, sp)
        } else {
            same_lines_ws(a, b, sp)
        };
        if eq {
            return Ok(0);
        }
        if o.brief && !o.comparison.ignore_blank {
            return differ(o, pair);
        }
    }
    let c = match trim {
        TrimState::Pretrimmed(win) => {
            heme_diff_lib::compare_pretrimmed(a, b, o.comparison, win, o.margin())
        }
        TrimState::Unclipped => heme_diff_lib::compare(a, b, o.comparison, o.margin()),
    };
    if o.stat && !o.brief {
        let mut counts = c.visible_stats(a, b);
        counts.equal += omitted.before + omitted.after;
        return stats_line(o, pair, counts);
    }
    let changed = c.changed(a, b);
    if !changed && !columns {
        return Ok(0);
    }
    if o.brief {
        return differ(o, pair);
    }
    let mut out = Bytes::with_capacity(65536);
    push_preamble(&mut out, o, pair, rt::path::host_flavor())?;
    render(&mut out, a, b, &c, o, omitted.before)?;
    if changed { Ok(1) } else { Ok(0) }
}

/// Use the same line snapping as the in-memory patch API, even after a
/// coarser block trim. A short middle never builds indexes for either tail.
pub(crate) fn text_window(
    a: &[u8],
    b: &[u8],
    o: &Options,
    pair: &Pair,
    skipped: Omitted,
) -> Result<u8, IoError> {
    if (matches!(o.style, Style::Columns) && !o.suppress_common && !o.stat)
        || a.len() + b.len() < 4096
    {
        return report(a, b, o, pair, skipped, TrimState::Unclipped);
    }
    let w = heme_diff_lib::window(a, b, heme_diff_lib::context_gap(o.margin()));
    let mut omitted = skipped;
    omitted.before += w.base();
    if o.stat {
        omitted.after += heme_diff_lib::line_count(&a[w.a_end() as usize..a.len()]);
    }
    let trim = if o.comparison.normalizes() {
        TrimState::Unclipped
    } else {
        TrimState::Pretrimmed(w)
    };
    report(
        &a[w.start() as usize..w.a_end() as usize],
        &b[w.start() as usize..w.b_end() as usize],
        o,
        pair,
        omitted,
        trim,
    )
}

pub(crate) fn prepare_text(d: &[u8], o: &Options, ed_script: bool) -> Bytes {
    let mut out = Bytes::with_capacity(d.len() + 1);
    let _ = write_spare(&mut out, d.len() as u64 + 1, |sw: &mut SpareWriter| {
        let mut start: u64 = 0;
        if o.strip_cr {
            let mut at: u64 = 0;
            while at < d.len() as u64 {
                let cr = rt::bytes::find_byte(d, at, d.len() as u64, b'\r');
                if cr + 1 >= d.len() as u64 {
                    break;
                }
                if d[(cr + 1) as usize] == b'\n' {
                    sw.push_bytes(&d[start as usize..cr as usize]);
                    start = cr + 1;
                }
                at = cr + 1;
            }
        }
        sw.push_bytes(&d[start as usize..d.len()]);
        if ed_script && incomplete(d) {
            sw.push(b'\n');
        }
    });
    out
}

pub(crate) fn strip_window(
    a: &[u8],
    b: &[u8],
    o: &Options,
    pair: &Pair,
    skipped: Omitted,
    ed_script: bool,
) -> Result<u8, IoError> {
    let columns = matches!(o.style, Style::Columns) && !o.suppress_common && !o.brief && !o.stat;
    if o.strip_cr
        && !ed_script
        && !columns
        && !o.stat
        && !o.comparison.normalizes()
        && !o.comparison.ignore_blank
    {
        if same_without_crlf(a, b) {
            return Ok(0);
        }
        if o.brief {
            return differ(o, pair);
        }
    }
    let na = (ed_script && incomplete(a))
        || (o.strip_cr && rt::bytes::find_byte(a, 0, a.len() as u64, b'\r') < a.len() as u64);
    let nb = (ed_script && incomplete(b))
        || (o.strip_cr && rt::bytes::find_byte(b, 0, b.len() as u64, b'\r') < b.len() as u64);
    if !na && !nb {
        return text_window(a, b, o, pair, skipped);
    }
    if na && !nb {
        let sa = prepare_text(a, o, ed_script);
        return text_window(&sa, b, o, pair, skipped);
    }
    if !na && nb {
        let sb = prepare_text(b, o, ed_script);
        return text_window(a, &sb, o, pair, skipped);
    }
    let sa = prepare_text(a, o, ed_script);
    let sb = prepare_text(b, o, ed_script);
    text_window(&sa, &sb, o, pair, skipped)
}

pub(crate) fn warn_ed(f: &File, label: &Option<OsPath>) {
    if let Some(l) = label {
        diagnostic("", l.view_of(), ": No newline at end of file\n");
    } else {
        diagnostic("", f.path.view_of(), ": No newline at end of file\n");
    }
}

pub(crate) fn loaded(a: &[u8], b: &[u8], o: &Options, pair: &Pair) -> Result<u8, IoError> {
    let bin = !o.text && (binary(a) || binary(b));
    let script =
        matches!(o.style, Style::Ed | Style::ForwardEd) && (!o.brief || o.ignores()) && !o.stat;
    let warn = script && !bin && (incomplete(a) || incomplete(b));
    if !warn
        && (bin || o.brief || o.style != Style::Columns || o.suppress_common)
        && rt::bytes::eq(a, b)
    {
        return same_result(
            o,
            pair,
            bin,
            if o.stat {
                heme_diff_lib::line_count(a)
            } else {
                0
            },
        );
    }
    if bin || (o.brief && !o.ignores()) {
        return differ(o, pair);
    }
    if !warn && !o.strip_cr {
        return text_window(
            a,
            b,
            o,
            pair,
            Omitted {
                before: 0,
                after: 0,
            },
        );
    }
    if warn {
        if incomplete(a) {
            warn_ed(&pair.a, &o.label_a);
        }
        if incomplete(b) {
            warn_ed(&pair.b, &o.label_b);
        }
    }
    let code = strip_window(
        a,
        b,
        o,
        pair,
        Omitted {
            before: 0,
            after: 0,
        },
        script,
    )?;
    if warn { Ok(2) } else { Ok(code) }
}

pub(crate) fn materialize(f: &File) -> Result<Bytes, IoError> {
    if matches!(f.source, Source::Missing) {
        return Ok(Bytes::new());
    }
    read_operand(&f.path)
}

/// On macOS, `/dev/fd` lives on `devfs`: `stat` on `/dev/fd/N`, `/dev/std*`, or any symlink to
/// them reports that `devfs` device while `open` duplicates the caller's open file description.
pub(crate) fn macos_devfs_dev() -> Option<u64> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    match 'try_23: {
        Ok(Some(rt::sys::stat_dev(
            match rt::os::stat_bytes(b"/dev/fd") {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            },
        )))
    } {
        Ok(v) => v,
        Err(Errno { .. }) => None,
    }
}

pub(crate) fn fd_is_linux_kernfs(raw: i32) -> bool {
    let dir = rt::DirFd::from_raw(raw);
    let kern = dir.is_linux_kernfs();
    let _ = rt::DirFd::into_raw(dir);
    kern
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RegularProbe {
    /// `fstat` identity and `SEEK_CUR` when `fd` is a seekable regular file.
    pub(crate) at: Option<(Identity, u64)>,
    /// Length when `fd` is safe for positioned `scan` from byte 0 (offset 0, matching `inspect`
    /// device on POSIX, and not a Linux zero-block kernel pseudo-file).
    pub(crate) scan_len: Option<u64>,
}

pub(crate) fn probe_regular(fd: Fd, expected_dev: u64) -> RegularProbe {
    let st = match fd.fstat() {
        Ok(v) => v,
        Err(Errno { .. }) => {
            return RegularProbe {
                at: None,
                scan_len: None,
            };
        }
    };
    let info = rt::sys::stat_meta(st);
    if info.kind != FileKind::File {
        return RegularProbe {
            at: None,
            scan_len: None,
        };
    }
    // Positioned reads and mmap always start at byte 0; a non-zero or unseekable
    // cursor (such as a shared open file description) must stream sequentially.
    let pos = match fd.lseek(0, rt::os::SEEK_CUR) {
        Ok(v) => v,
        Err(Errno { .. }) => {
            return RegularProbe {
                at: None,
                scan_len: None,
            };
        }
    };
    let id = Identity {
        device: info.dev,
        inode: info.inode,
    };
    let at: Option<(Identity, u64)> = Some((id, pos));
    if pos != 0 {
        return RegularProbe { at, scan_len: None };
    }
    // On macOS, stat on /dev/fd/N (including via a symlink) reports the devfs device while fstat
    // reports the underlying file's device; stream sequentially so the shared cursor advances.
    if expected_dev != 0 && id.device != expected_dev {
        return RegularProbe { at, scan_len: None };
    }
    // A Linux procfs file can be nonempty with st_size zero.
    if rt::sys::stat_blocks(st) <= 0 && cfg!(target_os = "linux") && fd_is_linux_kernfs(fd.raw) {
        return RegularProbe { at, scan_len: None };
    }
    RegularProbe {
        at,
        scan_len: Some(info.len),
    }
}

pub(crate) fn fill(fd: Fd, file: &File, at: u64, n: u64, buf: &mut Bytes) -> Result<bool, IoError> {
    buf.clear();
    let got = match rt::bytes::bytes_::read_at(buf, fd.raw, at, n) {
        Ok(v) => v,
        Err(Errno { code }) => return Err(rt::sys::io_of(code, &file.path.to_str_lossy())),
    };
    Ok(got == n)
}

/// Whole matching blocks on both ends. The prefix carries the newline
/// count, so a later mismatch never requires a second walk from byte zero.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Edges {
    pub(crate) prefix: u64,
    pub(crate) suffix: u64,
    pub(crate) lines: Omitted,
    pub(crate) prefix_counted: bool,
}

pub(crate) fn mapped(
    a: &[u8],
    b: &[u8],
    edges: Edges,
    o: &Options,
    pair: &Pair,
) -> Result<u8, IoError> {
    if edges.prefix == 0 && edges.suffix == 0 {
        return text_window(
            a,
            b,
            o,
            pair,
            Omitted {
                before: 0,
                after: 0,
            },
        );
    }
    // Either chunk boundary can bisect a line. Include one extra on each
    // side before snapping precisely inside this smaller window.
    let margin = heme_diff_lib::context_gap(o.margin()).min(a.len() as u64) + 1;
    let start = heme_diff_lib::rewind_lines(a, edges.prefix, margin);
    let end = heme_diff_lib::advance_lines(a, a.len() as u64 - edges.suffix, margin);
    let mut omitted = edges.lines;
    if edges.prefix_counted {
        omitted.before -= rt::bytes::count_byte(&a[start as usize..edges.prefix as usize], b'\n');
    } else {
        omitted.before = rt::bytes::count_byte(&a[..start as usize], b'\n');
    }
    if o.stat {
        omitted.after -=
            heme_diff_lib::line_count(&a[(a.len() as u64 - edges.suffix) as usize..end as usize]);
    }
    text_window(
        &a[start as usize..end as usize],
        &b[start as usize..(b.len() as u64 - (a.len() as u64 - end)) as usize],
        o,
        pair,
        omitted,
    )
}

/// Compare a pair of trusted regular files. Only the changed middle is
/// touched through the read-only maps. If a file shortens, or the host
/// refuses mapping, return None and let the ordinary reader handle it.
pub(crate) fn scan(
    fd_a: Fd,
    fd_b: Fd,
    na: u64,
    nb: u64,
    o: &Options,
    pair: &Pair,
) -> Result<Option<u8>, IoError> {
    if o.brief && !o.ignores() && na != nb {
        return Ok(Some(differ(o, pair)?));
    }
    let mut a = Bytes::new();
    let mut b = Bytes::new();
    let max_len = na.max(nb);
    if max_len <= COMPARE_CHUNK && (!o.brief || max_len <= PROBE * 2) {
        if !fill(fd_a, &pair.a, 0, na, &mut a)? || !fill(fd_b, &pair.b, 0, nb, &mut b)? {
            return Ok(None);
        }
        return Ok(Some(loaded(&a, &b, o, pair)?));
    }
    let min_len = na.min(nb);
    let mut e = Edges {
        prefix: 0,
        suffix: 0,
        lines: Omitted {
            before: 0,
            after: 0,
        },
        prefix_counted: false,
    };
    let mut bin = false;
    let mut last: u8 = b'\n';
    // Stay within L2 cache and below glibc's 128 KiB mmap threshold for fast identical scans.
    // When both files have equal length and --stat is off, defer prefix newline counting so
    // identical multi-MiB files skip counting newlines over bytes that produce zero output.
    let chunk = SCAN_CHUNK;
    let count_in_scan = o.stat || na != nb;
    let fork_at = if o.brief {
        PROBE + STRIPE_SIZE
    } else {
        STRIPE_SIZE
    };
    loop {
        let step = if e.prefix == 0 && o.brief {
            PROBE
        } else {
            chunk
        };
        let la = (na - e.prefix).min(step);
        let lb = (nb - e.prefix).min(step);
        if !fill(fd_a, &pair.a, e.prefix, la, &mut a)?
            || !fill(fd_b, &pair.b, e.prefix, lb, &mut b)?
        {
            return Ok(None);
        }
        if e.prefix == 0 {
            if !o.text {
                bin = binary(&a) || binary(&b);
            }
            e.prefix_counted = count_in_scan && (o.stat || (!o.brief && !bin));
        }
        if e.prefix_counted {
            let (eq, nl) = eq_and_count_nl(&a, &b);
            if !eq {
                break;
            }
            e.lines.before += nl;
            last = a[(la - 1) as usize];
        } else if !rt::bytes::eq(&a, &b) {
            break;
        }
        e.prefix += la;
        if e.prefix == min_len {
            break;
        }
        // Pay for workers only after a long equal prefix, never on the
        // first probe, unequal sizes or scans that need newline counts.
        // Retry the first unverified chunk here for ordinary diagnostics.
        if !count_in_scan && na >= 128 * STRIPE_SIZE && e.prefix == fork_at {
            let left = fd_a.raw;
            let right = fd_b.raw;
            // Only speculate on likely equal files. A differing tail or
            // failed probe leaves the ordinary scanner in charge.
            if equal_until(left, right, na - chunk, na) != na {
                continue;
            }
            e.prefix = parallel_prefix(left, right, e.prefix, na, rt::tasks::width().min(4));
            if e.prefix == na {
                break;
            }
        }
    }
    let same = na == nb && e.prefix == na;
    let whole_same = !o.stat
        && ((matches!(o.style, Style::Columns) && !o.suppress_common)
            || matches!(o.style, Style::Ed | Style::ForwardEd));
    let whole = o.strip_cr || whole_same;
    if same && (!whole_same || bin || (o.brief && !o.ignores())) {
        let lines = if last == b'\n' {
            e.lines.before
        } else {
            e.lines.before + 1
        };
        return Ok(Some(same_result(o, pair, bin, lines)?));
    }
    if bin || (o.brief && !o.ignores()) {
        return Ok(Some(differ(o, pair)?));
    }
    if !whole {
        while e.suffix < min_len - e.prefix {
            let n = (min_len - e.prefix - e.suffix).min(chunk);
            if !fill(fd_a, &pair.a, na - e.suffix - n, n, &mut a)?
                || !fill(fd_b, &pair.b, nb - e.suffix - n, n, &mut b)?
            {
                return Ok(None);
            }
            if o.stat {
                let (eq, nl) = eq_and_count_nl(&a, &b);
                if !eq {
                    break;
                }
                e.lines.after += nl;
                if e.suffix == 0 && a[(n - 1) as usize] != b'\n' {
                    e.lines.after += 1;
                }
            } else if !rt::bytes::eq(&a, &b) {
                break;
            }
            e.suffix += n;
        }
        let mid_a = na - e.prefix - e.suffix;
        let mid_b = nb - e.prefix - e.suffix;
        if (e.prefix_counted || e.prefix == 0)
            && (e.prefix > 0 || e.suffix > 0)
            && o.margin() <= 64
            && mid_a <= COMPARE_CHUNK
            && mid_b <= COMPARE_CHUNK
        {
            let lo = if e.prefix > PROBE {
                e.prefix - PROBE
            } else {
                0
            };
            let hi_a = na.min(na - e.suffix + PROBE);
            let hi_b = nb - (na - hi_a);
            if !fill(fd_a, &pair.a, lo, hi_a - lo, &mut a)?
                || !fill(fd_b, &pair.b, lo, hi_b - lo, &mut b)?
            {
                return Ok(None);
            }
            let wp = e.prefix - lo;
            let ws = hi_a - (na - e.suffix);
            let margin = heme_diff_lib::context_gap(o.margin()) + 1;
            if (lo == 0 || rt::bytes::count_byte(&a[..wp as usize], b'\n') > margin)
                && (hi_a == na
                    || rt::bytes::count_byte(&a[(a.len() as u64 - ws) as usize..], b'\n') >= margin)
            {
                let we = Edges {
                    prefix: wp,
                    suffix: ws,
                    lines: e.lines,
                    prefix_counted: true,
                };
                return Ok(Some(mapped(&a, &b, we, o, pair)?));
            }
        }
    }
    let ma = match rt::os::mmap_ro_fd(fd_a, na) {
        Ok(v) => v,
        Err(Errno { .. }) => return Ok(None),
    };
    let end_26__ = 'defer_26: {
        let mb = match rt::os::mmap_ro_fd(fd_b, nb) {
            Ok(v) => v,
            Err(Errno { .. }) => break 'defer_26 Ok(None),
        };
        let end_27__ = 'defer_27: {
            if whole {
                break 'defer_27 Ok(Some(match loaded(ma.view_of(), mb.view_of(), o, pair) {
                    Ok(v) => v,
                    Err(e) => break 'defer_27 Err(e),
                }));
            }
            Ok(Some(match mapped(ma.view_of(), mb.view_of(), e, o, pair) {
                Ok(v) => v,
                Err(e) => break 'defer_27 Err(e),
            }))
        };
        let _ = rt::ReadMap::close(mb);
        end_27__
    };
    let _ = rt::ReadMap::close(ma);
    end_26__
}

/// Opening one operand must not suppress a diagnostic for the other.
pub(crate) fn open_input(f: &File) -> Option<Fd> {
    match 'try_28: {
        Ok(Some(match open_arg_read(&f.path) {
            Ok(v) => v,
            Err(e) => break 'try_28 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(err) => {
            diagnostic(
                "",
                f.path.view_of(),
                &rt::text(&[&": ", &err.kind.message()]),
            );
            None
        }
    }
}

pub(crate) fn compare_files(o: &Options, pair: &Pair) -> Result<u8, IoError> {
    if matches!(pair.a.source, Source::Stdin) && matches!(pair.b.source, Source::Stdin) {
        if !o.stat && o.style != Style::Columns {
            return Ok(0);
        }
        let input = read_stdin_bytes()?;
        return loaded(&input, &input, o, pair);
    }
    if pair.a.source != Source::Disk || pair.b.source != Source::Disk {
        if o.brief && !o.ignores() {
            return brief_special(o, pair);
        }
        let a = materialize(&pair.a)?;
        let b = materialize(&pair.b)?;
        return loaded(&a, &b, o, pair);
    }
    let same_id = pair.a.id == pair.b.id;
    let brief_diff_len = o.brief
        && !o.ignores()
        && pair.a.len != pair.b.len
        && pair.a.allocated
        && pair.b.allocated
        && pair.a.kind == FileKind::File
        && pair.b.kind == FileKind::File;
    // Only macOS devfs (/dev/fd/N, /dev/std*, and symlinks to them) duplicates an existing open
    // file description on open; Linux creates a fresh offset-0 OFD for regular files. Non-regular
    // files (pipes/FIFOs) keep the pre-open same-inode shortcut on every platform.
    let devfs: Option<u64> = if cfg!(target_os = "macos")
        && ((same_id && pair.a.kind == FileKind::File && pair.b.kind == FileKind::File)
            || brief_diff_len)
    {
        macos_devfs_dev()
    } else {
        None
    };
    let shared_file = matches!(devfs, Some(d) if ((pair.a.kind == FileKind::File && pair.a.id.device == d) || (pair.b.kind == FileKind::File && pair.b.id.device == d)));
    let same_path = pair.a.path.eq_bytes(pair.b.path.view_of());
    if same_id && (!shared_file || same_path) && !o.stat && o.style != Style::Columns {
        return Ok(0);
    }
    // The size of an allocated regular file is useful even if it cannot
    // be opened. Zero-block entries may still be kernel pseudo-files, and
    // macOS devfs descriptor entries may share an offset past byte zero.
    if brief_diff_len && !shared_file {
        return differ(o, pair);
    }
    let fd_a = match open_input(&pair.a) {
        Some(fd) => fd,
        None => {
            match open_input(&pair.b) {
                Some(fd) => {
                    let _ = rt::sys::fs::close(fd);
                }
                None => {}
            }
            return Ok(2);
        }
    };
    let end_29__ = 'defer_29: {
        let fd_b = match open_input(&pair.b) {
            Some(fd) => fd,
            None => break 'defer_29 Ok(2),
        };
        let end_30__ = { compare_open_files(o, pair, fd_a, fd_b) };
        let _ = rt::sys::fs::close(fd_b);
        end_30__
    };
    let _ = rt::sys::fs::close(fd_a);
    end_29__
}

pub(crate) fn compare_open_files(
    o: &Options,
    pair: &Pair,
    fd_a: Fd,
    fd_b: Fd,
) -> Result<u8, IoError> {
    let pa = probe_regular(fd_a, pair.a.id.device);
    let pb = probe_regular(fd_b, pair.b.id.device);
    if let Some(na) = pa.scan_len
        && let Some(nb) = pb.scan_len
    {
        if let Some(status) = scan(fd_a, fd_b, na, nb, o, pair)? {
            return Ok(status);
        }
    }
    // Two un-scannable regular descriptors at the same (dev, ino) and SEEK_CUR may alias one
    // shared OFD (e.g. macOS /dev/stdin vs /dev/fd/0, 4<&3, or -y/--stat on /dev/fd/3 twice).
    // Avoid draining fd_a and reading EOF from fd_b; match the `- -` branch for --stat/-y.
    if matches!(pa.scan_len, None)
        && matches!(pb.scan_len, None)
        && let Some((id_a, pos_a)) = pa.at
        && let Some((id_b, pos_b)) = pb.at
        && id_a == id_b
        && pos_a == pos_b
    {
        if !o.stat && o.style != Style::Columns {
            return Ok(0);
        }
        let input = read_full_fd(fd_a, &pair.a.path.to_str_lossy(), 0)?;
        return loaded(&input, &input, o, pair);
    }
    if o.brief && !o.ignores() {
        return brief_streams(o, pair, Some(fd_a), Some(fd_b));
    }
    let a = read_full_fd(fd_a, &pair.a.path.to_str_lossy(), pa.scan_len.unwrap_or(0))?;
    let b = read_full_fd(fd_b, &pair.b.path.to_str_lossy(), pb.scan_len.unwrap_or(0))?;
    loaded(&a, &b, o, pair)
}

pub(crate) fn files_run(o: &Options, pair: &Pair) -> Result<u8, IoError> {
    // An ed warning can turn a text equality into trouble. Report -s only
    // after the final status, including warnings and output failures.
    let status = compare_files(o, pair)?;
    if status == 0 && (!o.stat || o.brief) {
        return identical(o, pair);
    }
    Ok(status)
}
