//! `apps/blood-loc/report.blood`.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Code,
    Files,
    Lines,
    Comments,
    Blanks,
    Bytes,
    Name,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableStyle {
    Full,
    Compact,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RowKind {
    Summary,
    File,
}

#[derive(Clone, Copy, Debug)]
pub struct LangRow {
    pub lang: LangId,
    pub counts: Counts,
}

#[derive(Debug)]
pub struct FileRow {
    pub path: Str,
    pub lang: LangId,
    pub counts: Counts,
}

pub(crate) fn key_val(c: Counts, k: SortKey) -> u64 {
    match k {
        SortKey::Code => c.code,
        SortKey::Files => c.files,
        SortKey::Lines => c.lines,
        SortKey::Comments => c.comments,
        SortKey::Blanks => c.blanks,
        SortKey::Bytes => c.bytes,
        SortKey::Name => 0,
    }
}

/// Deterministic sort for aggregated language rows (`<= LANG_COUNT`).
pub fn sort_langs(rows: &mut Vec<LangRow>, k: SortKey) {
    rt::sure(rt::vec_::sort_by(
        rows,
        |&a, &b| -> Result<_, std::convert::Infallible> {
            Ok(key_val(b.counts, k)
                .cmp(&key_val(a.counts, k))
                .then(a.lang.name().cmp(&b.lang.name())))
        },
    ));
}

/// Deterministic sort for `--files` rows.
pub fn sort_files(rows: &mut Vec<FileRow>, k: SortKey) {
    rt::sure(rt::vec_::sort_by(
        rows,
        |a: &FileRow, b: &FileRow| -> Result<_, std::convert::Infallible> {
            Ok(key_val(b.counts, k)
                .cmp(&key_val(a.counts, k))
                .then(a.path.cmp(&b.path)))
        },
    ));
}

/// Groups already-sorted `files` indices by `lang` in a single O(N) pass so rendering avoids O(L * N) scans.
#[derive(Debug)]
pub(crate) struct FileBuckets {
    pub starts: Vec<u64>,
    pub order: Vec<u64>,
}

pub(crate) fn bucket_files(files: &Vec<FileRow>) -> FileBuckets {
    let mut counts: Vec<u64> = vec![0; LANG_COUNT as usize];
    for j in 0..files.len() as u64 {
        let l: u64 = files[j as usize].lang.index();
        counts[l as usize] = counts[l as usize] + 1;
    }
    let mut starts: Vec<u64> = vec![0; (LANG_COUNT + 1) as usize];
    let mut acc: u64 = 0;
    for l in 0..LANG_COUNT {
        starts[l as usize] = acc;
        acc = acc + counts[l as usize];
        counts[l as usize] = starts[l as usize];
    }
    starts[LANG_COUNT as usize] = acc;
    let mut order: Vec<u64> = vec![0; files.len()];
    for j in 0..files.len() as u64 {
        let l: u64 = files[j as usize].lang.index();
        let pos: u64 = counts[l as usize];
        order[pos as usize] = j;
        counts[l as usize] = pos + 1;
    }
    FileBuckets { starts, order }
}

pub(crate) fn digits(n: u64) -> u64 {
    let mut x: u64 = n;
    let mut d: u64 = 1;
    while x >= 10 {
        x = x / 10;
        d = d + 1;
    }
    d
}

pub(crate) const PAD_SP: [u8; 64] = [32u8; 64];

pub(crate) const PAD_EQ: [u8; 64] = [61u8; 64];

pub(crate) const PAD_DS: [u8; 64] = [45u8; 64];

pub(crate) fn push_rep(out: &mut Bytes, b: u8, n: u64) {
    let pad = if b == 32 {
        &PAD_SP[..]
    } else if b == 61 {
        &PAD_EQ[..]
    } else {
        &PAD_DS[..]
    };
    let mut rem: u64 = n;
    while rem >= 64 {
        rt::push_bytes(out, pad);
        rem = rem - 64;
    }
    if rem > 0 {
        rt::push_bytes(out, &pad[..rem as usize]);
    }
}

pub(crate) fn push_right_u64(out: &mut Bytes, x: u64, w: u64) {
    let d: u64 = digits(x);
    if w > d {
        push_rep(out, 32, w - d);
    }
    rt::bytes::bytes_::push_u64(out, x);
}

pub(crate) fn escaped_label_len(s: &str) -> u64 {
    let mut n: u64 = s.len() as u64;
    for i in 0..s.len() as u64 {
        let b: u8 = s.as_bytes()[i as usize];
        if b < 32 || b == 127 {
            n = n + 3;
        }
    }
    n
}

pub(crate) fn push_table_label(out: &mut Bytes, s: &str) -> u64 {
    let before: u64 = out.len() as u64;
    let mut dirty: bool = false;
    for i in 0..s.len() as u64 {
        let b: u8 = s.as_bytes()[i as usize];
        if b < 32 || b == 127 {
            dirty = true;
            break;
        }
    }
    if !dirty {
        rt::push_bytes(out, s.as_bytes());
        return s.len() as u64;
    }
    let hex: Str = Str::lit("0123456789abcdef");
    for i in 0..s.len() as u64 {
        let b: u8 = s.as_bytes()[i as usize];
        if b < 32 || b == 127 {
            rt::push_byte(out, 92);
            rt::push_byte(out, 120);
            rt::push_byte(out, hex.as_bytes()[(b >> 4u8) as u64 as usize]);
            rt::push_byte(out, hex.as_bytes()[(b & 15) as u64 as usize]);
        } else {
            rt::push_byte(out, b);
        }
    }
    out.len() as u64 - before
}

pub(crate) fn push_row(
    out: &mut Bytes,
    label: &str,
    c: Counts,
    kind: RowKind,
    gap: u64,
    ws: [u64; 7],
    any_ctrl: bool,
) {
    let is_file: bool = matches!(kind, RowKind::File);
    let vis_len: u64 = if is_file {
        rt::push_bytes(out, "  ".as_bytes());
        2 + (if any_ctrl {
            push_table_label(out, label)
        } else {
            rt::push_bytes(out, label.as_bytes());
            label.len() as u64
        })
    } else {
        rt::push_bytes(out, label.as_bytes());
        label.len() as u64
    };
    if ws[0] > vis_len {
        push_rep(out, 32, ws[0] - vis_len + gap);
    } else {
        push_rep(out, 32, gap);
    }
    if !is_file {
        push_right_u64(out, c.files, ws[1]);
    } else {
        push_rep(out, 32, ws[1]);
    }
    let vals: [u64; 5] = [c.lines, c.code, c.comments, c.blanks, c.bytes];
    for k in 0..5u64 {
        push_right_u64(out, vals[k as usize], ws[(k + 2) as usize] + gap);
    }
    rt::push_byte(out, 10);
}

/// Renders an aligned ASCII summary table (with optional `--files` and `TableStyle.Compact`).
pub fn render_table(
    rows: &Vec<LangRow>,
    files: &Vec<FileRow>,
    total: Counts,
    show_files: bool,
    style: TableStyle,
    out: &mut Bytes,
) {
    let mut ws: [u64; 7] = [
        8,
        digits(total.files).max(5),
        digits(total.lines).max(5),
        digits(total.code).max(4),
        digits(total.comments).max(8),
        digits(total.blanks).max(6),
        digits(total.bytes).max(5),
    ];
    for i in 0..rows.len() as u64 {
        ws[0] = ws[0].max(rows[i as usize].lang.name().len() as u64);
    }
    let mut any_ctrl: bool = false;
    if show_files {
        for i in 0..files.len() as u64 {
            let p = &files[i as usize].path;
            let el: u64 = escaped_label_len(p);
            if el != p.len() as u64 {
                any_ctrl = true;
            }
            ws[0] = ws[0].max(el + 2);
        }
    }
    let compact: bool = matches!(style, TableStyle::Compact);
    let gap: u64 = if compact { 1 } else { 2 };
    let mut rw: u64 = gap * 6;
    for k in 0..7u64 {
        rw = rw + ws[k as usize];
    }
    bytes_reserve(
        out,
        (rows.len() as u64 + (if show_files { files.len() as u64 } else { 0 }) + 6) * (rw + 1),
    );
    if !compact {
        push_rep(out, 61, rw);
        rt::push_byte(out, 10);
    }
    let hdrs: [Str; 6] = [
        Str::lit("Files"),
        Str::lit("Lines"),
        Str::lit("Code"),
        Str::lit("Comments"),
        Str::lit("Blanks"),
        Str::lit("Bytes"),
    ];
    rt::push_bytes(out, "Language".as_bytes());
    if ws[0] > 8 {
        push_rep(out, 32, ws[0] - 8);
    }
    for k in 0..6u64 {
        let h = &hdrs[k as usize];
        push_rep(out, 32, ws[(k + 1) as usize] - h.len() as u64 + gap);
        rt::push_bytes(out, h.as_bytes());
    }
    rt::push_byte(out, 10);
    if !compact {
        push_rep(out, 45, rw);
        rt::push_byte(out, 10);
    }
    if show_files {
        let b: FileBuckets = bucket_files(files);
        for i in 0..rows.len() as u64 {
            let r: LangRow = rows[i as usize];
            push_row(
                out,
                &r.lang.name(),
                r.counts,
                RowKind::Summary,
                gap,
                ws,
                false,
            );
            let lo: u64 = b.starts[r.lang.index() as usize];
            let hi: u64 = b.starts[(r.lang.index() + 1) as usize];
            for p in lo..hi {
                let idx: u64 = b.order[p as usize];
                push_row(
                    out,
                    &files[idx as usize].path,
                    files[idx as usize].counts,
                    RowKind::File,
                    gap,
                    ws,
                    any_ctrl,
                );
            }
        }
    } else {
        for i in 0..rows.len() as u64 {
            let r: LangRow = rows[i as usize];
            push_row(
                out,
                &r.lang.name(),
                r.counts,
                RowKind::Summary,
                gap,
                ws,
                false,
            );
        }
    }
    if !compact {
        push_rep(out, 61, rw);
        rt::push_byte(out, 10);
    }
    push_row(out, "Total", total, RowKind::Summary, gap, ws, false);
    if !compact {
        push_rep(out, 61, rw);
        rt::push_byte(out, 10);
    }
}

pub(crate) fn push_json_metrics(out: &mut Bytes, c: Counts) {
    rt::push_bytes(out, ",\"lines\":".as_bytes());
    rt::bytes::bytes_::push_u64(out, c.lines);
    rt::push_bytes(out, ",\"code\":".as_bytes());
    rt::bytes::bytes_::push_u64(out, c.code);
    rt::push_bytes(out, ",\"comments\":".as_bytes());
    rt::bytes::bytes_::push_u64(out, c.comments);
    rt::push_bytes(out, ",\"blanks\":".as_bytes());
    rt::bytes::bytes_::push_u64(out, c.blanks);
    rt::push_bytes(out, ",\"bytes\":".as_bytes());
    rt::bytes::bytes_::push_u64(out, c.bytes);
}

/// Renders compact deterministic JSON for agents and scripts.
pub fn render_json(
    rows: &Vec<LangRow>,
    files: Vec<FileRow>,
    total: Counts,
    show_files: bool,
    out: &mut Bytes,
) {
    let est: u64 = 128
        + rows.len() as u64 * 112
        + (if show_files {
            files.len() as u64 * 128
        } else {
            0
        });
    bytes_reserve(out, est);
    rt::push_bytes(out, "{\"total\":{\"files\":".as_bytes());
    rt::bytes::bytes_::push_u64(out, total.files);
    push_json_metrics(out, total);
    rt::push_bytes(out, "},\"languages\":[".as_bytes());
    let b: FileBuckets = if show_files {
        bucket_files(&files)
    } else {
        FileBuckets {
            starts: Vec::new(),
            order: Vec::new(),
        }
    };
    for i in 0..rows.len() as u64 {
        if i > 0 {
            rt::push_byte(out, 44);
        }
        let r: LangRow = rows[i as usize];
        rt::push_bytes(out, "{\"name\":".as_bytes());
        rt::json::push_str(out, &r.lang.name());
        rt::push_bytes(out, ",\"files\":".as_bytes());
        rt::bytes::bytes_::push_u64(out, r.counts.files);
        push_json_metrics(out, r.counts);
        if show_files {
            let (lo, hi): (u64, u64) = (
                b.starts[r.lang.index() as usize],
                b.starts[(r.lang.index() + 1) as usize],
            );
            if hi > lo {
                rt::push_bytes(out, ",\"reports\":[".as_bytes());
                for p in lo..hi {
                    if p > lo {
                        rt::push_byte(out, 44);
                    }
                    let idx: u64 = b.order[p as usize];
                    rt::push_bytes(out, "{\"path\":".as_bytes());
                    rt::json::push_str(out, &files[idx as usize].path);
                    push_json_metrics(out, files[idx as usize].counts);
                    rt::push_byte(out, 125);
                }
                rt::push_byte(out, 93);
            }
        }
        rt::push_byte(out, 125);
    }
    rt::push_bytes(out, "]}\n".as_bytes());
    let _ = files;
}
