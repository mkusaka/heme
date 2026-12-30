//! `apps/bfd/out.blood`.
use crate::*;

#[derive(Debug)]
pub struct Sink {
pub buf: Bytes,
pub(crate) stage: Vec<u8>,
pub(crate) stage_len: u64,
pub(crate) sep: u8,
pub(crate) color: bool,
/// `--path-separator`'s replacement. `repl_on` distinguishes the flag being absent from
/// `--path-separator ''`, which removes separators rather than keeping the native ones.
pub(crate) repl: Bytes,
pub(crate) repl_on: bool,
/// `--format`'s parsed template; a formatted record prints no trailing directory separator and
/// no colour, exactly as fd's template path does.
pub(crate) fmt: Option<FmtTemplate>,
/// Whether every record is wrapped in an OSC 8 `file://` link, and the directory a printed
/// relative path is made absolute against to build it.
pub(crate) hyperlink: bool,
pub(crate) link_base: Bytes,
/// One record's whole printed path, built only when a template or link needs it.
pub(crate) scratch: Bytes,
/// Whether a directory record keeps `fd`'s trailing separator. `-x`/`-X` pass paths to a
/// command, and `fd` hands those over without it.
pub(crate) dir_slash: bool,
pub(crate) host_sep: u8,
pub(crate) plain: bool,
pub(crate) color_only: bool,
pub(crate) quiet: bool,
pub(crate) limit: u64,
/// Parallel sinks only: whether the walk's shared ticket counter (`--max-results`, `-q`) decides
/// what this worker may print. An uncapped worker formats straight into its own buffer and never
/// takes the shared writer's mutex per result.
pub(crate) shared: bool,
pub found: bool,
/// Records buffered since the last [[Sink.flush]].
pub count: u64,
/// Records this sink has emitted in all, so `--max-results` survives a flush.
pub total: u64,
pub stop: bool,
}

impl Sink {
pub fn new(opts: &Options) -> Sink {
let exec: bool = !opts.exec.is_empty();
// A command owns its results: `--format` and `--hyperlink` are skipped and `--path-separator`
// is deferred until after placeholder expansion, so capture always gets raw path bytes.
let fmt: Option<FmtTemplate> = match &opts.format {
Some(f) => if exec {
None
} else {
Some(FmtTemplate::parse(f))
},
None => None,
};
let repl_on: bool = !exec && matches!(opts.path_separator, Some(_));
let repl: Bytes = match &opts.path_separator {
Some(s) => if repl_on {
bytes_from_slice(s.as_bytes())
} else {
Bytes::new()
},
None => Bytes::new(),
};
let color: bool = matches!(opts.color, ColorMode::Always);
let hyperlink: bool = opts.hyperlink && !exec;
let has_fmt: bool = matches!(fmt, Some(_));
let plain: bool = !hyperlink && !has_fmt && !repl_on && !color && !opts.quiet && opts.max_results == 0;
let color_only: bool = !hyperlink && !has_fmt && !repl_on && color && !opts.quiet && opts.max_results == 0;
Sink {
buf: Bytes::with_capacity((if opts.quiet || plain || color_only || repl_on {
0
} else {
rt::io::STDOUT_BUFFER_BYTES
}) as usize),
stage: Vec::new(),
stage_len: 0,
// A captured exec walk separates paths with NUL, so a path holding a newline survives.
sep: if opts.print0 || exec {
0
} else {
b'\n'
},
color,
repl,
repl_on,
fmt,
hyperlink,
link_base: bytes_from_slice(opts.link_base.as_bytes()),
scratch: if has_fmt {
Bytes::with_capacity(256)
} else {
Bytes::new()
},
dir_slash: !exec && !has_fmt,
host_sep: sep_byte_in(rt::path::host_flavor()),
plain,
color_only,
quiet: opts.quiet,
limit: opts.max_results,
shared: false,
found: false,
count: 0,
total: 0,
stop: false
}
}
}

impl Sink {
/// The sink a parallel worker owns. `--max-results` is one shared ticket counter in
/// `ParOut.remaining` (see `ParWorkerBuf.emit`), so a worker's own count never stops the walk;
/// N workers each holding the full cap would print up to N × `--max-results`.
pub fn new_parallel(opts: &Options) -> Sink {
let mut s: Sink = Sink::new(opts);
s.limit = 0;
s.plain = !s.hyperlink && matches!(s.fmt, None) && !s.repl_on && !s.color && !s.quiet;
s.color_only = !s.hyperlink && matches!(s.fmt, None) && !s.repl_on && s.color && !s.quiet;
// `--max-results` and `-q` both stop the whole walk, so only those runs draw a ticket per
// record; every other worker owns its records outright.
s.shared = opts.max_results > 0 || opts.quiet;
s
}
}

/// Raw `[u8]` escape sequences so `SpareWriter.push_bytes` never materializes or drops a `str`.
pub(crate) const ANSI_MATCH_ON: &[u8] = b"\x1b[1;32m";

pub(crate) const ANSI_MATCH_OFF: &[u8] = b"\x1b[0m";

/// Keeps 33..64-byte path prefixes on `SpareWriter`'s inline `<= 32` copy path instead of
/// falling into `@cold spare_push_bytes_slow` on every emitted record.
#[inline(always)]
pub(crate) fn push_bytes_fast(w: &mut SpareWriter, src: &[u8]) {
let n: u64 = src.len() as u64;
if n <= 32 {
if n > 0 {
w.push_bytes(src);
}
} else if n <= 64 {
w.push_bytes(&src[..32]);
w.push_bytes(&src[32..n as usize]);
} else {
w.push_bytes(src);
}
}

#[inline(always)]
pub(crate) fn write_plain_spare(w: &mut SpareWriter, prefix: &[u8], body: &[u8], add_slash: bool, host_sep: u8, sep: u8) {
if !prefix.is_empty() {
push_bytes_fast(w, prefix);
}
if !body.is_empty() {
push_bytes_fast(w, body);
}
if !add_slash && sep == 10 {
w.push_bytes(b"\n");
} else if !add_slash && sep == 0 {
w.push_bytes(b"\0");
} else {
if add_slash {
w.push(host_sep);
}
w.push(sep);
}
}

#[inline(always)]
pub(crate) fn write_colored_spare(w: &mut SpareWriter, prefix: &[u8], body: &[u8], lo: u64, hi: u64, add_slash: bool, host_sep: u8, sep: u8) {
if !prefix.is_empty() {
push_bytes_fast(w, prefix);
}
let n: u64 = body.len() as u64;
if lo < n {
if lo > 0 {
push_bytes_fast(w, &body[..lo as usize]);
}
w.push_bytes(ANSI_MATCH_ON);
let end: u64 = if hi < n {
hi
} else {
n
};
if end > lo {
push_bytes_fast(w, &body[lo as usize..end as usize]);
}
w.push_bytes(ANSI_MATCH_OFF);
if end < n {
push_bytes_fast(w, &body[end as usize..n as usize]);
}
} else {
if n > 0 {
push_bytes_fast(w, body);
}
if hi >= n && hi > lo {
w.push_bytes(ANSI_MATCH_OFF);
}
}
if !add_slash && sep == 10 {
w.push_bytes(b"\n");
} else if !add_slash && sep == 0 {
w.push_bytes(b"\0");
} else {
if add_slash {
w.push(host_sep);
}
w.push(sep);
}
}

impl Sink {
#[inline(always)]
pub(crate) fn note_emitted(&mut self, n: u64) {
if n > 0 {
self.found = true;
self.count += n;
self.total += n;
}
}
}

/// Reserves and appends one unstyled `prefix`, `body`, optional directory separator, and delimiter.
#[inline]
pub(crate) fn push_plain(s: &mut Sink, prefix: &[u8], body: &[u8], dir: bool) {
let add_slash: bool = dir && s.dir_slash;
let need: u64 = prefix.len() as u64 + body.len() as u64 + (if add_slash {
2
} else {
1
});
let host_sep: u8 = s.host_sep;
let sep: u8 = s.sep;
let _ = write_spare(&mut s.buf, need, |w: &mut SpareWriter| write_plain_spare(w, prefix, body, add_slash, host_sep, sep));
}

/// Reserves and appends one coloured `prefix`, `body`, optional directory separator, and delimiter.
#[inline]
pub(crate) fn push_colored(s: &mut Sink, prefix: &[u8], body: &[u8], lo: u64, hi: u64, dir: bool) {
let add_slash: bool = dir && s.dir_slash;
let need: u64 = prefix.len() as u64 + body.len() as u64 + (if add_slash {
13
} else {
12
});
let host_sep: u8 = s.host_sep;
let sep: u8 = s.sep;
let _ = write_spare(&mut s.buf, need, |w: &mut SpareWriter| write_colored_spare(w, prefix, body, lo, hi, add_slash, host_sep, sep));
}

impl Sink {
#[cold]
pub(crate) fn flush_stage_to_buf(&mut self) {
if self.stage_len > 0 {
rt::push_bytes(&mut self.buf, &self.stage[..self.stage_len as usize]);
self.stage_len = 0;
}
}
}

#[inline]
pub(crate) fn sink_has_pending(s: &Sink) -> bool {
!s.buf.is_empty() || s.stage_len > 0
}

impl Sink {
#[cold]
pub(crate) fn grow_stage(&mut self, want: u64) {
let mut nb: Vec<u8> = vec![0; want as usize];
if self.stage_len == 0 && !self.buf.is_empty() {
let bl: u64 = self.buf.len() as u64;
rt::bytes::buf_copy(&mut nb, 0, &self.buf, 0, bl);
self.stage_len = bl;
self.buf.clear();
} else if self.stage_len > 0 {
rt::bytes::buf_copy(&mut nb, 0, &self.stage[..self.stage_len as usize], 0, self.stage_len);
}
self.stage = nb;
}
}

impl Sink {
#[inline]
pub(crate) fn ensure_stage(&mut self, min_need: u64) {
let used: u64 = self.stage_len;
let extra: u64 = if used == 0 {
self.buf.len() as u64
} else {
0
};
let need_tot: u64 = extra + min_need;
let base: u64 = rt::io::STDOUT_BUFFER_BYTES;
let want: u64 = if need_tot > base || used > base - need_tot {
used + need_tot
} else {
base
};
if (self.stage.len() as u64) < want {
self.grow_stage(want);
} else if extra > 0 {
rt::bytes::buf_copy(&mut self.stage, 0, &self.buf, 0, extra);
self.stage_len = extra;
self.buf.clear();
}
}
}

/// Copies `src` into `dst[pos..pos + src.len]` using inline SIMD/word loads and stores (disjoint),
/// avoiding per-record `SpareWriter` COW checks and cross-module `spare_copy_short` calls.
#[inline(always)]
pub(crate) fn copy_short_dst(dst: &mut [u8], pos: u64, src: &[u8]) {
let n: u64 = src.len() as u64;
if n == 0 || pos > dst.len() as u64 || n > (dst.len() as u64).wrapping_sub(pos) {
return;
}
if n >= 32 {
if n <= 64 {
let a: U8x32 = U8x32::load(src, 0);
let b: U8x32 = U8x32::load(src, n.wrapping_sub(32) as usize);
a.store(dst, pos as usize);
b.store(dst, pos.wrapping_add(n).wrapping_sub(32) as usize);
} else {
let mut i: u64 = 0;
while i.wrapping_add(32) <= n {
U8x32::load(src, i as usize).store(dst, pos.wrapping_add(i) as usize);
i = i.wrapping_add(32);
}
if i < n {
let t: u64 = n.wrapping_sub(32);
U8x32::load(src, t as usize).store(dst, pos.wrapping_add(t) as usize);
}
}
} else if n >= 16 {
let a: U8x16 = U8x16::load(src, 0);
let b: U8x16 = U8x16::load(src, n.wrapping_sub(16) as usize);
a.store(dst, pos as usize);
b.store(dst, pos.wrapping_add(n).wrapping_sub(16) as usize);
} else if n >= 8 {
store_u64_le(dst, pos, load_u64_le(src, 0));
store_u64_le(dst, pos.wrapping_add(n).wrapping_sub(8), load_u64_le(src, n.wrapping_sub(8)));
} else if n >= 4 {
store_u32_le(dst, pos, load_u32_le(src, 0));
store_u32_le(dst, pos.wrapping_add(n).wrapping_sub(4), load_u32_le(src, n.wrapping_sub(4)));
} else {
dst[pos as usize] = src[0];
dst[pos.wrapping_add((n >> 1u64)) as usize] = src[(n >> 1u64) as usize];
dst[pos.wrapping_add(n).wrapping_sub(1) as usize] = src[n.wrapping_sub(1) as usize];
}
}

#[inline(always)]
pub(crate) fn put_tail_dst(dst: &mut [u8], pos: u64, add_slash: bool, host_sep: u8, sep: u8) -> u64 {
if add_slash {
dst[pos as usize] = host_sep;
dst[pos.wrapping_add(1) as usize] = sep;
pos.wrapping_add(2)
} else {
dst[pos as usize] = sep;
pos.wrapping_add(1)
}
}

#[inline(always)]
pub(crate) fn try_write_plain_dst(dst: &mut [u8], pos: &mut u64, cap: u64, disp_v: &[u8], disp_empty: bool, leaf: &[u8], is_dir: bool, dir_slash: bool, host_sep: u8, dash_sep: u8, sep: u8) -> u64 {
let dash: bool = disp_empty && !leaf.is_empty() && leaf[0] == b'-';
let plen: u64 = if dash {
2
} else {
disp_v.len() as u64
};
let add_slash: bool = is_dir && dir_slash;
let need: u64 = plen.wrapping_add(leaf.len() as u64).wrapping_add((if add_slash {
2
} else {
1
}));
if need > cap.wrapping_sub(*pos) {
return need;
}
if dash {
dst[*pos as usize] = b'.';
dst[(*pos).wrapping_add(1) as usize] = dash_sep;
} else if !disp_v.is_empty() {
copy_short_dst(dst, *pos, disp_v);
}
copy_short_dst(dst, (*pos).wrapping_add(plen), leaf);
*pos = put_tail_dst(dst, (*pos).wrapping_add(plen).wrapping_add(leaf.len() as u64), add_slash, host_sep, sep);
0
}

#[inline]
pub(crate) fn try_write_colored_dst(dst: &mut [u8], pos: &mut u64, cap: u64, disp_v: &[u8], disp_empty: bool, leaf: &[u8], lo: u64, hi: u64, is_dir: bool, dir_slash: bool, host_sep: u8, sep: u8) -> u64 {
if hi <= lo {
return try_write_plain_dst(dst, pos, cap, disp_v, disp_empty, leaf, is_dir, dir_slash, host_sep, b'/', sep);
}
let pfx: &[u8] = if disp_empty && !leaf.is_empty() && leaf[0] == b'-' {
&b"./"[..]
} else {
disp_v
};
let add_slash: bool = is_dir && dir_slash;
let need: u64 = (pfx.len() as u64).wrapping_add(leaf.len() as u64).wrapping_add((if add_slash {
13
} else {
12
}));
if need > cap.wrapping_sub(*pos) {
return need;
}
let mut p: u64 = *pos;
if !pfx.is_empty() {
copy_short_dst(dst, p, pfx);
p = p.wrapping_add(pfx.len() as u64);
}
let n: u64 = leaf.len() as u64;
if lo < n {
if lo > 0 {
copy_short_dst(dst, p, &leaf[..lo as usize]);
p = p.wrapping_add(lo);
}
copy_short_dst(dst, p, ANSI_MATCH_ON);
p = p.wrapping_add(7);
let end: u64 = if hi < n {
hi
} else {
n
};
if end > lo {
copy_short_dst(dst, p, &leaf[lo as usize..end as usize]);
p = p.wrapping_add(end.wrapping_sub(lo));
}
copy_short_dst(dst, p, ANSI_MATCH_OFF);
p = p.wrapping_add(4);
if end < n {
copy_short_dst(dst, p, &leaf[end as usize..n as usize]);
p = p.wrapping_add(n.wrapping_sub(end));
}
} else {
copy_short_dst(dst, p, leaf);
p = p.wrapping_add(n);
copy_short_dst(dst, p, ANSI_MATCH_OFF);
p = p.wrapping_add(4);
}
*pos = put_tail_dst(dst, p, add_slash, host_sep, sep);
0
}

/// Per-directory flags for [[write_slab_batch]].
#[derive(Clone, Copy, Debug)]
pub(crate) struct SlabBatchFlags {
pub(crate) drop_hidden: bool,
pub(crate) descend_ok: bool,
pub(crate) files_pre_filtered: bool,
}

/// Appends one contiguous batch of filtered slab entries into `sink.stage`, stopping when the
/// buffer runs dry (`need_big > 0`) so the caller can flush. Returns `(next_idx, need_big, saw_dir)`.
pub(crate) fn write_slab_batch(items_v: &[heme_walk::RawDirItem], names_v: &[u8], start_idx: u64, disp_v: &[u8], flags: SlabBatchFlags, kinds: u16, ext: &ExtFilter, pat: &Pattern, sink: &mut Sink, min_need: u64) -> (u64, u64, bool) {
let drop_hidden: bool = flags.drop_hidden;
let descend_ok: bool = flags.descend_ok;
let files_pre_filtered: bool = flags.files_pre_filtered;
let n_items: u64 = items_v.len() as u64;
sink.ensure_stage(min_need);
let cap: u64 = sink.stage.len() as u64;
let dst = &mut sink.stage[..cap as usize];
let mut pos: u64 = sink.stage_len;
let dir_slash: bool = sink.dir_slash;
let host_sep: u8 = sink.host_sep;
let sep: u8 = sink.sep;
let want_color: bool = sink.color_only;
let pat_empty: bool = pat.is_empty();
let ext_active: bool = ext.active;
let disp_empty: bool = disp_v.is_empty();
let mut idx: u64 = start_idx;
let mut added: u64 = 0;
let mut need_big: u64 = 0;
let mut saw_dir: bool = false;
while idx < n_items {
let it: heme_walk::RawDirItem = items_v[idx as usize];
let off: u64 = it.off as u64;
let len: u64 = it.len as u64;
if drop_hidden && (it.hidden || (len > 0 && names_v[off as usize] == b'.')) {
idx += 1;
continue;
}
let is_dir: bool = matches!(it.kind, FileKind::Dir);
if kinds == 0 || (kinds & kind_bit(it.kind)) != 0 {
let leaf = &names_v[off as usize..(off + len) as usize];
let pre_ok: bool = files_pre_filtered && matches!(it.kind, FileKind::File);
if !ext_active || pre_ok || ExtFilter::matches(ext, leaf) {
let (hit, lo, hi): (bool, u64, u64) = if pat_empty {
(true, 0, 0)
} else if !want_color {
(pre_ok || pat.matches_leaf(leaf), 0, 0)
} else {
match pat.span_leaf(leaf) {
Some(sp) => (true, sp.lo, sp.hi),
None => (false, 0, 0),
}
};
if hit {
let miss: u64 = if want_color {
try_write_colored_dst(dst, &mut pos, cap, disp_v, disp_empty, leaf, lo, hi, is_dir, dir_slash, host_sep, sep)
} else {
try_write_plain_dst(dst, &mut pos, cap, disp_v, disp_empty, leaf, is_dir, dir_slash, host_sep, b'/', sep)
};
if miss != 0 {
need_big = miss;
break;
}
added += 1;
}
}
}
if is_dir && descend_ok {
saw_dir = true;
}
idx += 1;
}
sink.stage_len = pos;
sink.note_emitted(added);
(idx, need_big, saw_dir)
}

/// Per-directory settings for [[write_linux_dent_batch]].
#[derive(Clone, Copy, Debug)]
pub(crate) struct DentBatchCfg {
pub(crate) show_hidden: bool,
pub(crate) descend_ok: bool,
pub(crate) emit_ok: bool,
pub(crate) has_ig: bool,
pub(crate) want_color: bool,
pub(crate) stat_flags: u8,
pub(crate) p_mode: u8,
pub(crate) p_folded: bool,
pub(crate) kinds: u16,
pub(crate) p_tail_off: u64,
}

/// Non-`Copy` metadata-filter thresholds for [[dent_stat_ok]] (`-S`, `--changed-*`, `-o`).
#[derive(Debug)]
pub(crate) struct DentStatCfg {
pub(crate) win: ChangedWindow,
pub(crate) size_min: u64,
pub(crate) size_max: u64,
pub(crate) owner: Option<OwnerFilter>,
}

/// Returns `Some((cfg, scfg))` when the Linux direct `linux_dirent64` streaming path applies.
#[inline]
pub(crate) fn try_linux_cfg(opts: &Options, want_mask: u16, pat: &Pattern, sink: &Sink, entry_depth: u64, emit_ok: bool, descend_ok: bool, allow_hoist: bool, abs_prefix: &[u8], dir_rel: &[u8], abs_buf: &mut Bytes) -> Option<(DentBatchCfg, DentStatCfg)> {
let want_color: bool = sink.color_only;
let repl_ok: bool = sink.repl_on && sink.repl.len() == 1 && !sink.hyperlink && matches!(sink.fmt, None) && !sink.quiet && sink.limit == 0 && !sink.color;
let has_empty: bool = (want_mask & WANT_EMPTY) != 0;
if !cfg!(target_os = "linux") || (!sink.plain && !want_color && !repl_ok) || sink.shared || opts.follow || opts.one_file_system || opts.prune || !opts.ignore_contain.is_empty() || entry_depth >= heme_walk::MAX_DEPTH || (want_mask & (WANT_EXEC | WANT_SPECIAL)) != 0 || (has_empty && ((want_mask & !WANT_EMPTY) != WANT_FILE || opts.show_errors)) || (want_color && matches!(pat.reach, Reach::Path)) {
return None;
}
let mut eff_emit: bool = emit_ok;
let mut eff_kinds: u16 = want_mask & !WANT_EMPTY;
let mut stat_flags: u8 = if has_empty {
8
} else {
0
};
if matches!(opts.changed_within, Some(_)) || matches!(opts.changed_before, Some(_)) {
stat_flags |= 1;
}
let mut size_min: u64 = 0;
let mut size_max: u64 = u64::MAX;
if !opts.sizes.is_empty() {
stat_flags |= 2;
eff_kinds = if eff_kinds == 0 {
WANT_FILE | WANT_LINK
} else {
eff_kinds & (WANT_FILE | WANT_LINK)
};
for i in 0u64..opts.sizes.len() as u64 {
let r: SizeRange = opts.sizes[i as usize];
if let Some(lo) = r.min && lo > size_min {
size_min = lo;
}
if let Some(hi) = r.max && hi < size_max {
size_max = hi;
}
}
if eff_kinds == 0 || size_min > size_max {
eff_emit = false;
}
}
if matches!(opts.owner, Some(_)) {
stat_flags |= 4;
}
let mut p_mode: u8 = if pat.is_empty() {
1
} else {
0
};
let mut p_folded: bool = false;
let mut p_tail_off: u64 = 0;
if matches!(pat.reach, Reach::Path) && eff_emit {
if !allow_hoist {
return None;
}
abs_buf.clear();
rt::push_bytes(abs_buf, abs_prefix);
if !dir_rel.is_empty() {
rt::push_bytes(abs_buf, dir_rel);
rt::push_byte(abs_buf, sep_byte_in(rt::path::host_flavor()));
}
let av = &*abs_buf;
match pattern_path_dir_mode(pat, av) {
PathDirMode::All => {
p_mode = 1;
},
PathDirMode::None => {
eff_emit = false;
p_mode = 1;
},
PathDirMode::Leaf => {
p_mode = 0;
},
PathDirMode::LeafPrefix { tail_off, folded } => {
p_mode = 2;
p_tail_off = tail_off;
p_folded = folded;
},
PathDirMode::Fallback => {
let (hm, hf, ho) = pattern_path_fallback_hint(pat, av);
if hm == 7 {
eff_emit = false;
p_mode = 1;
} else {
p_mode = hm;
p_folded = hf;
p_tail_off = ho;
}
},
}
}
Some((DentBatchCfg { show_hidden: opts.hidden, descend_ok, emit_ok: eff_emit, has_ig: false, want_color, stat_flags, p_mode, p_folded, kinds: eff_kinds, p_tail_off }, DentStatCfg { win: window_of(opts), size_min, size_max, owner: opts.owner }))
}

#[inline(always)]
pub(crate) fn dent_ig_keep(root_ig: &heme_walk::RootIgnore, cur_dig: &heme_walk::DirIgnore, dir_rel: &[u8], leaf: &[u8], is_dir: bool, is_dot: bool, show_hidden: bool, ig_scratch: &mut heme_walk::EntryScratch) -> bool {
ig_scratch.reset();
let v: Option<bool> = root_ig.entry_verdict(cur_dig, dir_rel, leaf, if is_dir {
heme_walk::EntryKind::Dir
} else {
heme_walk::EntryKind::File
}, ig_scratch);
(!is_dot || show_hidden || heme_walk::hidden_allowed(false, v)) && !matches!(v, Some(true))
}

#[inline(always)]
pub(crate) fn dent_stat_ok(dir: &DirFd, dent_buf: &Bytes, na: u64, nl: u64, is_link: bool, stat_flags: u8, scfg: &DentStatCfg, st: &mut CStat) -> bool {
let ok: bool = match 'try_4: {
match dir.fstatat_in(dent_buf, na, nl, st, rt::os::AT_SYMLINK_NOFOLLOW) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !ok {
return false;
}
if (stat_flags & 8) != 0 && stat_len(*st) != 0 {
return false;
}
if (stat_flags & 2) != 0 {
let sz: u64 = stat_len(*st);
if sz < scfg.size_min || sz > scfg.size_max {
return false;
}
}
if (stat_flags & 1) != 0 && !changed_ok(stat_mtime_ns(*st), scfg.win) {
return false;
}
if (stat_flags & 4) != 0 {
if let Some(of) = scfg.owner && !OwnerFilter::matches(of, *st) {
return false;
}
}
if is_link && (stat_flags & 2) != 0 {
return match 'try_5: {
match dir.fstatat_in(dent_buf, na, nl, st, 0) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(stat_is_file(*st))
} { Ok(v) => v, Err(Errno { .. }) => false, };
}
true
}

/// Lean fast loop for plain match-all Linux dirent streaming (`!ext && !excl && !stat && !color && disp.len > 0`).
pub(crate) fn write_linux_plain_fast(dir: &DirFd, dent_buf: &Bytes, dv: &[u8], start_at: u64, filled: u64, disp_v: &[u8], host_sep: u8, dir_rel: &[u8], cfg: DentBatchCfg, root_ig: &heme_walk::RootIgnore, cur_dig: &heme_walk::DirIgnore, ig_scratch: &mut heme_walk::EntryScratch, st: &mut CStat, sink: &mut Sink, dir_spans: &mut Vec<u64>) -> (u64, u64, bool, u64) {
let cap: u64 = sink.stage.len() as u64;
let dst = &mut sink.stage[..cap as usize];
let mut pos: u64 = sink.stage_len;
let dlen: u64 = disp_v.len() as u64;
let dir_slash: bool = sink.dir_slash;
let sep: u8 = sink.sep;
let show_hidden: bool = cfg.show_hidden;
let has_ig: bool = cfg.has_ig;
let descend_ok: bool = cfg.descend_ok;
let kinds: u16 = cfg.kinds;
let mut at: u64 = start_at;
let mut added: u64 = 0;
let mut need_big: u64 = 0;
let mut ok: bool = true;
while at < filled {
let rl: u64 = linux_reclen(dv, at, filled);
if rl == 0 {
ok = false;
break;
}
let dt: u8 = dv[at.wrapping_add(18) as usize];
let na: u64 = at.wrapping_add(19);
let re: u64 = at.wrapping_add(rl);
let is_dot: bool = dv[na as usize] == b'.';
if is_dot && (linux_is_dot(dv, na, re) || (!show_hidden && !has_ig)) {
at = re;
continue;
}
let mut is_dir: bool = dt == 4;
let mut kbit: u16 = if dt == 8 {
WANT_FILE
} else if is_dir {
WANT_DIR
} else if dt == 10 {
WANT_LINK
} else {
0
};
if !is_dir && dt != 0 && kinds != 0 && (kinds & kbit) == 0 {
at = re;
continue;
}
let ne: u64 = linux_cstr_end(dv, na, re);
if ne <= na || ne >= re {
ok = false;
break;
}
let nl: u64 = ne.wrapping_sub(na);
if dt == 0 {
let rk: FileKind = linux_dtype_kind(dir, dent_buf, na, nl, 0, st);
is_dir = matches!(rk, FileKind::Dir);
kbit = kind_bit(rk);
if !is_dir && kinds != 0 && (kinds & kbit) == 0 {
at = re;
continue;
}
}
let leaf = &dv[na as usize..ne as usize];
if has_ig && !dent_ig_keep(root_ig, cur_dig, dir_rel, leaf, is_dir, is_dot, show_hidden, ig_scratch) {
at = re;
continue;
}
if !is_dir || kinds == 0 || (kinds & WANT_DIR) != 0 {
let add_slash: bool = is_dir && dir_slash;
let need: u64 = dlen.wrapping_add(nl).wrapping_add((if add_slash {
2
} else {
1
}));
if need > cap.wrapping_sub(pos) {
need_big = need;
break;
}
copy_short_dst(dst, pos, disp_v);
copy_short_dst(dst, pos.wrapping_add(dlen), leaf);
pos = put_tail_dst(dst, pos.wrapping_add(dlen).wrapping_add(nl), add_slash, host_sep, sep);
added = added.wrapping_add(1);
}
if is_dir && descend_ok {
dir_spans.push((na << 32u64) | nl);
}
at = re;
}
sink.stage_len = pos;
(at, need_big, ok, added)
}

/// Evaluates `pat` when `p_mode` is 2..9 (full-path modes) or general fallback.
pub(crate) fn dent_match_path_mode(pat: &Pattern, p_mode: u8, p_folded: bool, p_tail_off: u64, leaf: &[u8], abs_dir_len: u64, abs_buf: &mut Bytes) -> bool {
if p_mode == 2 {
return matches_path_leaf_prefix(pat, leaf, p_tail_off, p_folded);
}
if p_mode == 4 || p_mode == 8 {
if let Compiled::Regex { re, pre } = &pat.compiled {
if p_mode == 8 && !matches_regex_pre_prefix(pre, leaf, p_tail_off, p_folded) {
return false;
}
abs_buf.truncate(abs_dir_len as usize);
rt::push_bytes(abs_buf, leaf);
return heme_regex::is_match_bytes(re, abs_buf);
}
}
if p_mode == 5 || p_mode == 6 || p_mode == 9 {
if let Compiled::Glob { pat: gp, folded } = &pat.compiled {
let tail = &gp[p_tail_off as usize..gp.len()];
if p_mode == 5 {
return heme_walk::glob_at_bytes(tail, leaf, if *folded {
heme_walk::CaseMode::Insensitive
} else {
heme_walk::CaseMode::Sensitive
});
}
let tv = tail.as_bytes();
let ok_s: bool = leaf.len() >= tv.len() && (if *folded {
eq_ignore_ascii_case_bytes(&leaf[leaf.len() - tv.len()..leaf.len()], tv)
} else {
rt::bytes::eq(&leaf[leaf.len() - tv.len()..leaf.len()], tv)
});
if p_mode == 9 || !ok_s {
return ok_s;
}
abs_buf.truncate(abs_dir_len as usize);
rt::push_bytes(abs_buf, leaf);
return heme_walk::glob_at_bytes(gp, abs_buf, if *folded {
heme_walk::CaseMode::Insensitive
} else {
heme_walk::CaseMode::Sensitive
});
}
}
abs_buf.truncate(abs_dir_len as usize);
rt::push_bytes(abs_buf, leaf);
pat.matches_leaf(abs_buf)
}

/// Out-of-line general leaf matcher so `write_linux_dent_batch` stays small enough to inline hot helpers.
pub(crate) fn dent_pat_general(pat: &Pattern, leaf: &[u8], want_color: bool, lo: &mut u64, hi: &mut u64) -> bool {
if !want_color {
return pat.matches_leaf(leaf);
}
match pat.span_leaf(leaf) {
Some(sp) => {
*lo = sp.lo;
*hi = sp.hi;
true
},
None => false,
}
}

pub(crate) fn dent_regex_leaf(pat: &Pattern, leaf: &[u8], want_color: bool, lo: &mut u64, hi: &mut u64) -> bool {
if let Compiled::Regex { re, .. } = &pat.compiled {
if !want_color {
return heme_regex::is_match_bytes(re, leaf);
}
return match heme_regex::find_bytes(re, leaf) {
Some(sp) => {
*lo = sp.lo;
*hi = sp.hi;
true
},
None => false,
};
}
false
}

/// Streams a raw `linux_dirent64` chunk from `dent_buf[start_at..filled]` into `sink.stage`,
/// collecting kept child directories as packed `(off << 32) | len` spans.
pub(crate) fn write_linux_dent_batch(dir: &DirFd, dent_buf: &Bytes, dv: &[u8], start_at: u64, filled: u64, disp_v: &[u8], dir_rel: &[u8], cfg: DentBatchCfg, scfg: &DentStatCfg, ext: &ExtFilter, excl: &ExcludeFilter, excludes: &[heme_walk::Glob], pat: &Pattern, root_ig: &heme_walk::RootIgnore, cur_dig: &heme_walk::DirIgnore, abs_buf: &mut Bytes, ig_scratch: &mut heme_walk::EntryScratch, st: &mut CStat, sink: &mut Sink, dir_spans: &mut Vec<u64>, min_need: u64) -> (u64, u64, bool) {
let mut at: u64 = start_at;
let excl_on: bool = excl.mode != 0;
if !cfg.emit_ok {
if !cfg.descend_ok {
return (filled, 0, true);
}
while at < filled {
let rl: u64 = linux_reclen(dv, at, filled);
if rl == 0 {
return (at, 0, false);
}
let dt: u8 = dv[(at + 18) as usize];
let re: u64 = at + rl;
if dt != 4 && dt != 0 {
at = re;
continue;
}
let na: u64 = at + 19;
let is_dot: bool = dv[na as usize] == b'.';
if is_dot && (linux_is_dot(dv, na, re) || (!cfg.show_hidden && !cfg.has_ig)) {
at = re;
continue;
}
let ne: u64 = linux_cstr_end(dv, na, re);
if ne <= na || ne >= re {
return (at, 0, false);
}
let nl: u64 = ne - na;
let leaf = &dv[na as usize..ne as usize];
if dt == 0 && !matches!(linux_dtype_kind(dir, dent_buf, na, nl, 0, st), FileKind::Dir) {
at = re;
continue;
}
if !(excl_on && dent_excl_matches(excl, excludes, dir_rel, leaf, true, ig_scratch)) && (!cfg.has_ig || dent_ig_keep(root_ig, cur_dig, dir_rel, leaf, true, is_dot, cfg.show_hidden, ig_scratch)) {
dir_spans.push((na << 32u64) | nl);
}
at = re;
}
return (at, 0, true);
}
sink.ensure_stage(min_need);
let mut map_buf: Bytes = Bytes::new();
let mut eff_host_sep: u8 = sink.host_sep;
let mapped_disp: bool = sink.repl_on && sink.repl.len() == 1;
if mapped_disp {
eff_host_sep = sink.repl[0];
map_buf = std::mem::replace(&mut sink.scratch, Bytes::new());
map_buf.clear();
push_mapped(&mut map_buf, disp_v, true, &sink.repl);
}
let end_8__ = 'defer_8: {
let eff_disp = if mapped_disp {
&map_buf[..]
} else {
disp_v
};
if cfg.p_mode == 1 && !ext.active && !excl_on && cfg.stat_flags == 0 && !cfg.want_color && !eff_disp.is_empty() {
let (na, nb, bok, added) = write_linux_plain_fast(dir, dent_buf, dv, at, filled, eff_disp, eff_host_sep, dir_rel, cfg, root_ig, cur_dig, ig_scratch, st, sink, dir_spans);
sink.note_emitted(added);
break 'defer_8 (na, nb, bok);
}
// Hoist hot leaf matcher state once per chunk: 0=general, 1=pair, 2=glob_contains, 3=glob_suffix, 4=regex_pair.
let mut h_tag: u8 = 0;
let mut h_exact: bool = false;
let mut h_nv: &[u8] = b"";
let mut h_k1: u64 = 0;
let mut h_k2: u64 = 0;
let mut h_c1: u8 = 0;
let mut h_m1: u8 = 0;
let mut h_c2: u8 = 0;
let mut h_m2: u8 = 0;
let mut h_w0: u32 = 0;
let mut h_mw0: u32 = 0;
let mut h_w1: u32 = 0;
let mut h_mw1: u32 = 0;
let mut h_first: u8 = 0;
let mut h_upper: u8 = 0;
let mut h_alpha: bool = false;
if (cfg.p_mode == 0 || cfg.p_mode == 4) && pat.ands.is_empty() {
match &pat.compiled {
Compiled::Exact { needle, k1, k2, c1, c2, w0, w1 } => {
h_tag = 1;
h_exact = true;
h_nv = needle;
h_k1 = *k1;
h_k2 = *k2;
h_c1 = *c1;
h_c2 = *c2;
h_w0 = *w0;
h_w1 = *w1;
},
Compiled::Folded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 } => {
h_tag = 1;
h_nv = needle_lo;
h_k1 = *k1;
h_k2 = *k2;
h_c1 = *c1;
h_m1 = *m1;
h_c2 = *c2;
h_m2 = *m2;
h_first = *first;
h_upper = *upper;
h_alpha = *alpha;
h_w0 = *w0;
h_mw0 = *mw0;
h_w1 = *w1;
h_mw1 = *mw1;
},
Compiled::GlobContainsExact { needle, k1, k2, c1, c2, w0, w1 } => {
h_tag = 2;
h_exact = true;
h_nv = needle;
h_k1 = *k1;
h_k2 = *k2;
h_c1 = *c1;
h_c2 = *c2;
h_w0 = *w0;
h_w1 = *w1;
},
Compiled::GlobContainsFolded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 } => {
h_tag = 2;
h_nv = needle_lo;
h_k1 = *k1;
h_k2 = *k2;
h_c1 = *c1;
h_m1 = *m1;
h_c2 = *c2;
h_m2 = *m2;
h_first = *first;
h_upper = *upper;
h_alpha = *alpha;
h_w0 = *w0;
h_mw0 = *mw0;
h_w1 = *w1;
h_mw1 = *mw1;
},
Compiled::GlobSuffix { suffix, last, last_mask, folded } => {
h_tag = 3;
h_exact = !*folded;
h_nv = suffix;
h_c1 = *last;
h_m1 = *last_mask;
},
Compiled::Regex { pre, .. } => match pre {
RegexPre::Exact { needle, k1, k2, c1, c2, w0, w1 } => {
h_tag = 4;
h_exact = true;
h_nv = needle;
h_k1 = *k1;
h_k2 = *k2;
h_c1 = *c1;
h_c2 = *c2;
h_w0 = *w0;
h_w1 = *w1;
},
RegexPre::Folded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 } => {
h_tag = 4;
h_nv = needle_lo;
h_k1 = *k1;
h_k2 = *k2;
h_c1 = *c1;
h_m1 = *m1;
h_c2 = *c2;
h_m2 = *m2;
h_first = *first;
h_upper = *upper;
h_alpha = *alpha;
h_w0 = *w0;
h_mw0 = *mw0;
h_w1 = *w1;
h_mw1 = *mw1;
},
RegexPre::None => {},
},
_ => {},
}
} else if cfg.p_mode == 9 {
if let Compiled::Glob { pat: gp, folded } = &pat.compiled {
let tv = (&gp[cfg.p_tail_off as usize..gp.len()]).as_bytes();
if !*folded || !has_upper(tv) {
h_tag = 3;
h_exact = !*folded;
h_nv = tv;
h_c1 = tv[tv.len() - 1];
h_m1 = if *folded {
alpha_mask(h_c1)
} else {
0
};
}
}
}
let vc1: U8x16 = U8x16::splat(h_c1);
let vm1: U8x16 = U8x16::splat(h_m1);
let vc2: U8x16 = U8x16::splat(h_c2);
let vm2: U8x16 = U8x16::splat(h_m2);
let abs_dir_len: u64 = if cfg.p_mode >= 3 {
abs_buf.len() as u64
} else {
0
};
let cap: u64 = sink.stage.len() as u64;
let dst = &mut sink.stage[..cap as usize];
let mut pos: u64 = sink.stage_len;
let dir_slash: bool = sink.dir_slash;
let sep: u8 = sink.sep;
let disp_empty: bool = eff_disp.is_empty();
let ext_on: bool = ext.active;
let ext_fast: u8 = if !ext_on {
0
} else if ext.single_only && ext.single_len > 0 {
1
} else if !ext.single_only && !ext.many_any_hi {
2
} else {
3
};
let ext_last: u8 = ext.single_last;
let ext_lmask: u8 = ext.single_last_mask;
let ext_lo0: u64 = ext.many_lo0;
let ext_lo1: u64 = ext.many_lo1;
let mut added: u64 = 0;
let mut need_big: u64 = 0;
let mut ok: bool = true;
while at < filled {
let rl: u64 = linux_reclen(dv, at, filled);
if rl == 0 {
ok = false;
break;
}
let dt: u8 = dv[(at + 18) as usize];
let na: u64 = at + 19;
let re: u64 = at + rl;
let is_dot: bool = dv[na as usize] == b'.';
if is_dot && (linux_is_dot(dv, na, re) || (!cfg.show_hidden && !cfg.has_ig)) {
at = re;
continue;
}
let mut is_dir: bool = dt == 4;
let mut kbit: u16 = if dt == 8 {
WANT_FILE
} else if is_dir {
WANT_DIR
} else if dt == 10 {
WANT_LINK
} else {
0
};
if !is_dir && dt != 0 && cfg.kinds != 0 && (cfg.kinds & kbit) == 0 {
at = re;
continue;
}
let ne: u64 = linux_cstr_end(dv, na, re);
if ne <= na || ne >= re {
ok = false;
break;
}
let nl: u64 = ne - na;
if dt == 0 {
let rk: FileKind = linux_dtype_kind(dir, dent_buf, na, nl, 0, st);
is_dir = matches!(rk, FileKind::Dir);
kbit = kind_bit(rk);
if !is_dir && cfg.kinds != 0 && (cfg.kinds & kbit) == 0 {
at = re;
continue;
}
}
let leaf = &dv[na as usize..ne as usize];
if is_dir && ((excl_on && dent_excl_matches(excl, excludes, dir_rel, leaf, true, ig_scratch)) || (cfg.has_ig && !dent_ig_keep(root_ig, cur_dig, dir_rel, leaf, true, is_dot, cfg.show_hidden, ig_scratch))) {
at = re;
continue;
}
let ext_ok: bool = if ext_fast == 0 {
true
} else if ext_fast == 1 {
(dv[(ne - 1) as usize] | ext_lmask) == ext_last && ExtFilter::matches(ext, leaf)
} else if ext_fast == 2 {
let b0: u8 = dv[(ne - 1) as usize];
let lb: u8 = if b0 >= b'A' && b0 <= b'Z' {
b0 | 32
} else {
b0
};
(lb < 128 && (if lb < 64 {
((ext_lo0 >> lb as u64) & 1) != 0
} else {
((ext_lo1 >> (lb - 64) as u64) & 1) != 0
})) && ExtFilter::matches(ext, leaf)
} else {
ExtFilter::matches(ext, leaf)
};
if (!is_dir || cfg.kinds == 0 || (cfg.kinds & WANT_DIR) != 0) && ext_ok {
let mut matched: bool = true;
let mut lo: u64 = 0;
let mut hi: u64 = 0;
if h_tag == 1 || h_tag == 2 || h_tag == 4 {
let hit: u64 = find_pair_hoisted(leaf, h_nv, h_k1, h_k2, h_c1, h_m1, h_c2, h_m2, h_w0, h_mw0, h_w1, h_mw1, vc1, vm1, vc2, vm2, h_exact, h_first, h_upper, h_alpha);
if hit >= nl {
matched = false;
} else if h_tag == 1 {
if cfg.want_color {
lo = hit;
hi = hit + h_nv.len() as u64;
}
} else if h_tag == 2 {
if cfg.want_color {
hi = nl;
}
} else if cfg.p_mode == 4 {
matched = dent_match_path_mode(pat, 4, false, 0, leaf, abs_dir_len, abs_buf);
} else {
matched = dent_regex_leaf(pat, leaf, cfg.want_color, &mut lo, &mut hi);
}
} else if h_tag == 3 {
matched = match_glob_suffix(leaf, h_nv, h_c1, h_m1, !h_exact);
if matched && cfg.want_color {
hi = nl;
}
} else if cfg.p_mode == 0 {
matched = dent_pat_general(pat, leaf, cfg.want_color, &mut lo, &mut hi);
} else if cfg.p_mode != 1 {
matched = dent_match_path_mode(pat, cfg.p_mode, cfg.p_folded, cfg.p_tail_off, leaf, abs_dir_len, abs_buf);
}
if matched && !is_dir {
matched = !(excl_on && dent_excl_matches(excl, excludes, dir_rel, leaf, false, ig_scratch)) && (!cfg.has_ig || dent_ig_keep(root_ig, cur_dig, dir_rel, leaf, false, is_dot, cfg.show_hidden, ig_scratch));
}
if matched && cfg.stat_flags != 0 {
matched = dent_stat_ok(dir, dent_buf, na, nl, kbit == WANT_LINK, cfg.stat_flags, scfg, st);
}
if matched {
let miss: u64 = if cfg.want_color {
try_write_colored_dst(dst, &mut pos, cap, eff_disp, disp_empty, leaf, lo, hi, is_dir, dir_slash, eff_host_sep, sep)
} else {
try_write_plain_dst(dst, &mut pos, cap, eff_disp, disp_empty, leaf, is_dir, dir_slash, eff_host_sep, if mapped_disp {
eff_host_sep
} else {
b'/'
}, sep)
};
if miss != 0 {
need_big = miss;
break;
}
added += 1;
}
}
if is_dir && cfg.descend_ok {
dir_spans.push((na << 32u64) | nl);
}
at = re;
}
if cfg.p_mode >= 3 {
abs_buf.truncate(abs_dir_len as usize);
}
sink.stage_len = pos;
sink.note_emitted(added);
(at, need_big, ok)
};
if mapped_disp {
sink.scratch = map_buf;
}
end_8__
}

/// Shared `DirCursor` streaming batch for non-Linux hosts and fallback paths.
pub(crate) fn write_cursor_dent_batch(dir: &DirFd, cur: &mut DirCursor, dent_buf: &Bytes, dent_v: &[u8], disp_v: &[u8], show_hidden: bool, emit_ok: bool, descend_ok: bool, kinds: u16, ext: &ExtFilter, pat: &Pattern, st: &mut CStat, sink: &mut Sink, dir_spans: &mut Vec<u64>, pend: &mut (bool, u64, u64, u16), min_need: u64) -> (bool, u64, bool) {
sink.ensure_stage(min_need);
let cap: u64 = sink.stage.len() as u64;
let dst = &mut sink.stage[..cap as usize];
let mut pos: u64 = sink.stage_len;
let dir_slash: bool = sink.dir_slash;
let host_sep: u8 = sink.host_sep;
let sep: u8 = sink.sep;
let want_color: bool = sink.color_only;
let pat_empty: bool = pat.is_empty();
let ext_on: bool = ext.active;
let disp_empty: bool = disp_v.is_empty();
let mut added: u64 = 0;
let mut need_big: u64 = 0;
let mut done: bool = false;
let mut ok: bool = true;
loop {
let mut noff: u64 = 0;
let mut nlen: u64 = 0;
let mut kbit: u16 = 0;
if pend.0 {
pend.0 = false;
noff = pend.1;
nlen = pend.2;
kbit = pend.3;
} else {
let next: Option<RawDirent> = match cur.next_in_chunk(dent_buf) { Ok(v) => v, Err(Errno { .. }) => {
ok = false;
break;
}, };
let Some(ent) = next else {
done = true;
break;
};
if !show_hidden && (ent.hidden || dent_v[ent.name_off as usize] == b'.') {
continue;
}
noff = ent.name_off;
nlen = ent.name_len;
let dt: u8 = ent.dtype;
kbit = if dt == 8 {
WANT_FILE
} else if dt == 4 {
WANT_DIR
} else if dt == 10 {
WANT_LINK
} else if dt == 0 {
kind_bit(heme_walk::resolve_dirent_kind(dir, dent_buf, ent, st))
} else {
0
};
}
let is_dir: bool = kbit == WANT_DIR;
if emit_ok && (kinds == 0 || (kinds & kbit) != 0) {
let leaf = &dent_v[noff as usize..(noff + nlen) as usize];
if !ext_on || ExtFilter::matches(ext, leaf) {
let (did_emit, miss): (bool, u64) = if pat_empty {
(true, try_write_plain_dst(dst, &mut pos, cap, disp_v, disp_empty, leaf, is_dir, dir_slash, host_sep, b'/', sep))
} else if !want_color {
if pat.matches_leaf(leaf) {
(true, try_write_plain_dst(dst, &mut pos, cap, disp_v, disp_empty, leaf, is_dir, dir_slash, host_sep, b'/', sep))
} else {
(false, 0)
}
} else {
match pat.span_leaf(leaf) {
Some(sp) => (true, try_write_colored_dst(dst, &mut pos, cap, disp_v, disp_empty, leaf, sp.lo, sp.hi, is_dir, dir_slash, host_sep, sep)),
None => (false, 0),
}
};
if miss != 0 {
*pend = (true, noff, nlen, kbit);
need_big = miss;
break;
}
if did_emit {
added += 1;
}
}
}
if is_dir && descend_ok {
dir_spans.push((noff << 32u64) | nlen);
}
}
sink.stage_len = pos;
sink.note_emitted(added);
(done, need_big, ok)
}

impl Sink {
/// Fast path for uncapped, uncoloured, unformatted records without separator rewriting or links.
#[inline]
pub fn record_plain(&mut self, prefix: &[u8], body: &[u8], dir: bool) {
if self.stage_len > 0 {
self.flush_stage_to_buf();
}
self.found = true;
self.count += 1;
self.total += 1;
push_plain(self, prefix, body, dir);
}
}

impl Sink {
/// The one record formatter, shared by the serial sink and every parallel worker: appends `prefix`
/// then `body`, a trailing separator for a directory (as `fd` prints them) and the delimiter,
/// colouring `body[lo..hi]` when asked, and stops the walk when quiet or the cap is reached.
#[inline]
pub fn record(&mut self, prefix: &[u8], body: &[u8], lo: u64, hi: u64, dir: bool) {
if self.plain {
self.record_plain(prefix, body, dir);
return;
}
if self.stop {
return;
}
if self.stage_len > 0 {
self.flush_stage_to_buf();
}
self.found = true;
self.count += 1;
self.total += 1;
if self.quiet {
self.stop = true;
return;
}
let want_color: bool = self.color && hi > lo;
if !self.hyperlink && matches!(self.fmt, None) && !self.repl_on {
if !want_color {
push_plain(self, prefix, body, dir);
} else {
push_colored(self, prefix, body, lo, hi, dir);
}
if self.limit > 0 && self.total >= self.limit {
self.stop = true;
}
return;
}
if self.hyperlink {
push_hyperlink_start(&mut self.buf, &self.link_base, prefix, body);
}
match &self.fmt {
Some(t) => {
// The template reads the printed path as one value, so it is joined once into the
// sink's own scratch; no earlier record's bytes survive there.
self.scratch.clear();
rt::push_bytes(&mut self.scratch, prefix);
rt::push_bytes(&mut self.scratch, body);
{ let sep_on = self.repl_on; FmtTemplate::generate(t, &self.scratch, sep_on, &self.repl, &mut self.buf) };
},
None => {
{ let repl_on = self.repl_on; push_mapped(&mut self.buf, prefix, repl_on, &self.repl) };
{ let repl_on = self.repl_on; push_mapped_colored(&mut self.buf, body, repl_on, &self.repl, lo, hi, want_color) };
},
}
if dir && self.dir_slash {
if self.repl_on {
rt::push_bytes(&mut self.buf, &self.repl);
} else {
rt::push_byte(&mut self.buf, self.host_sep);
}
}
if self.hyperlink {
rt::push_bytes(&mut self.buf, "\x1b]8;;\x1b\\".as_bytes());
}
rt::push_byte(&mut self.buf, self.sep);
if self.limit > 0 && self.total >= self.limit {
self.stop = true;
}
}
}

/// Whether `b` is a path separator under the host's flavour.
#[inline]
pub(crate) fn is_path_sep(b: u8) -> bool {
rt::path::is_sep_in(rt::path::host_flavor(), b)
}

/// Appends `src` with every path separator rewritten to `repl` (a no-op when `repl` is empty).
#[inline]
pub(crate) fn push_mapped(dst: &mut Bytes, src: &[u8], repl_on: bool, repl: &[u8]) {
if !repl_on {
rt::push_bytes(dst, src);
return;
}
if !matches!(rt::path::host_flavor(), PathFlavor::Windows) {
let n: u64 = src.len() as u64;
let mut i: u64 = 0;
while i < n {
let hit: u64 = rt::bytes::find_byte(src, i, n, b'/');
if hit > i {
rt::push_bytes(dst, &src[i as usize..hit as usize]);
}
if hit >= n {
break;
}
rt::push_bytes(dst, repl);
i = hit + 1;
}
return;
}
for i in 0..src.len() as u64 {
let b: u8 = src[i as usize];
if is_path_sep(b) {
rt::push_bytes(dst, repl);
} else {
rt::push_byte(dst, b);
}
}
}

/// [[push_mapped]] for the record's own body, opening and closing the match's colour exactly at
/// `lo`/`hi` in the body's offsets; the rewrite is per byte, so those offsets still line up.
#[inline]
pub(crate) fn push_mapped_colored(dst: &mut Bytes, body: &[u8], repl_on: bool, repl: &[u8], lo: u64, hi: u64, color: bool) {
if !repl_on {
if !color {
rt::push_bytes(dst, body);
return;
}
let n: u64 = body.len() as u64;
if lo < n {
if lo > 0 {
rt::push_bytes(dst, &body[..lo as usize]);
}
rt::push_bytes(dst, "\x1b[1;32m".as_bytes());
let end: u64 = if hi < n {
hi
} else {
n
};
if end > lo {
rt::push_bytes(dst, &body[lo as usize..end as usize]);
}
rt::push_bytes(dst, "\x1b[0m".as_bytes());
if end < n {
rt::push_bytes(dst, &body[end as usize..n as usize]);
}
} else {
rt::push_bytes(dst, body);
if hi >= n && hi > lo {
rt::push_bytes(dst, "\x1b[0m".as_bytes());
}
}
return;
}
if !color {
push_mapped(dst, body, true, repl);
return;
}
for i in 0..body.len() as u64 {
if i == lo {
rt::push_bytes(dst, "\x1b[1;32m".as_bytes());
}
if i == hi {
rt::push_bytes(dst, "\x1b[0m".as_bytes());
}
let b: u8 = body[i as usize];
if is_path_sep(b) {
rt::push_bytes(dst, repl);
} else {
rt::push_byte(dst, b);
}
}
if hi >= body.len() as u64 && hi > lo {
rt::push_bytes(dst, "\x1b[0m".as_bytes());
}
}

/// One byte's spelling in a file URL: the URL-unreserved set plus '/' and ':', everything else
/// percent-encoded exactly as fd's PathUrl does (a byte >= 128 included). `win` is the target
/// family, pinned by tests so both spellings are read on every host.
pub(crate) fn push_url_byte_in(dst: &mut Bytes, b: u8, win: bool) {
let hex: Str = Str::lit("0123456789ABCDEF");
if (b >= b'0' && b <= b'9') || (b >= b'A' && b <= b'Z') || (b >= b'a' && b <= b'z') || b == b'/' || b == b':' || b == b'-' || b == b'.' || b == b'_' || b == b'~' {
rt::push_byte(dst, b);
} else if b == b'\\' && win {
rt::push_byte(dst, 47);
} else {
rt::push_byte(dst, b'%');
rt::push_byte(dst, hex.as_bytes()[((b >> 4) & 15) as u64 as usize]);
rt::push_byte(dst, hex.as_bytes()[(b & 15) as u64 as usize]);
}
}

/// Bytes to skip past a leading './' (a backslash on Windows) in a printed path, else 0.
pub(crate) fn dotslash_skip_in(b: &[u8], win: bool) -> u64 {
let sep: bool = if win {
b.len() >= 2 && (b[1] == 92 || b[1] == 47)
} else {
b.len() >= 2 && b[1] == 47
};
if sep && b[0] == b'.' {
2
} else {
0
}
}

/// Opens the OSC 8 link for one record: 'file://' plus the entry's absolute path, with a leading
/// './' dropped from both the printed prefix and the body (it names the current directory, not a
/// path segment). A Windows drive path needs one more slash than an empty host leaves, so
/// 'C:\a' becomes 'file:///C:/a'.
pub(crate) fn push_hyperlink_start(dst: &mut Bytes, base: &[u8], prefix: &[u8], body: &[u8]) {
push_hyperlink_start_in(dst, base, prefix, body, false);
}

pub(crate) fn push_hyperlink_start_in(dst: &mut Bytes, base: &[u8], prefix: &[u8], body: &[u8], win: bool) {
rt::push_bytes(dst, "\x1b]8;;file://".as_bytes());
let plo: u64 = dotslash_skip_in(prefix, win);
let blo: u64 = dotslash_skip_in(body, win);
let pfx = &prefix[plo as usize..prefix.len()];
let bdy = &body[blo as usize..body.len()];
let lead = if !pfx.is_empty() {
pfx
} else {
bdy
};
let rooted: bool = if lead.is_empty() {
false
} else if win {
// A drive-letter or UNC prefix (C:\..., \\server\share) is already absolute.
rt::path::parse_win_prefix(lead).has_root
} else {
lead[0] == 47
};
let first = if rooted {
lead
} else {
base
};
if win && !first.is_empty() && first[0] != 92 && first[0] != 47 {
rt::push_byte(dst, 47);
}
if !rooted && !base.is_empty() {
for i in 0..base.len() as u64 {
push_url_byte_in(dst, base[i as usize], win);
}
let last: u8 = base[base.len() - 1];
if !(if win {
last == 92 || last == 47
} else {
last == 47
}) {
rt::push_byte(dst, 47);
}
}
for i in 0..pfx.len() as u64 {
push_url_byte_in(dst, pfx[i as usize], win);
}
for i in 0..bdy.len() as u64 {
push_url_byte_in(dst, bdy[i as usize], win);
}
rt::push_bytes(dst, "\x1b\\".as_bytes());
}

/// The one span decision, shared by the serial walker and the parallel workers: the offsets a
/// pattern highlights in `body` (the entry's leaf, or the whole printed path under `-p`), or `None`
/// when the pattern does not select the entry. No pattern selects it whole (`0..0`).
/// Under `PathFlavor.Windows` and `-p`, any `\\` in `body` is mapped 1-to-1 to `/` in `scratch`
/// before matching so `/` patterns match native Windows paths while byte offsets map identically
/// back onto un-normalized `body` (even after multibyte UTF-8), without falling back to raw `body`.
#[inline]
pub(crate) fn pattern_span_in(flavor: PathFlavor, pat: &Pattern, body: &[u8], leaf: &[u8], scratch: &mut Bytes) -> Option<Span> {
if pat.is_empty() {
return Some(Span { lo: 0, hi: 0 });
}
let on_path: bool = matches!(pat.reach, Reach::Path);
// Under `PathFlavor.Windows` and `-p`, a `\` in `body` is folded 1-to-1 to `/` so a `/` pattern
// matches a native Windows path while every byte offset still maps back onto `body`.
let fold_seps: bool = on_path && matches!(flavor, PathFlavor::Windows) && rt::bytes::find_byte(body, 0, body.len() as u64, b'\\') < body.len() as u64;
if fold_seps {
scratch.clear();
for i in 0..body.len() as u64 {
let b: u8 = body[i as usize];
rt::push_byte(scratch, if b == b'\\' {
b'/'
} else {
b
});
}
}
// One subject for the primary pattern and every `--and` pattern: the leaf, or the whole path.
let subject = if !on_path {
leaf
} else if fold_seps {
&scratch[..]
} else {
body
};
if !pat.extra_match(subject) {
return None;
}
if !on_path {
let off: u64 = if body.len() >= leaf.len() {
body.len() as u64 - leaf.len() as u64
} else {
0
};
match pat.span_one_bytes(leaf) {
Some(sp) => return Some(Span { lo: off + sp.lo, hi: off + sp.hi }),
None => return None,
}
}
pat.span_one_bytes(subject)
}

impl Sink {
#[inline]
pub fn due(&self) -> bool {
self.buf.len() as u64 + self.stage_len >= rt::io::STDOUT_BUFFER_BYTES
}
}

impl Sink {
/// Sends what the buffer holds and empties it, returning `false` on `EPIPE`.
pub fn flush(&mut self) -> Result<bool, IoError> {
let mut ok: bool = true;
if !self.buf.is_empty() {
ok = match rt::sys::stdio::write_out_or_broken_pipe(&self.buf) { Ok(v) => v, Err(IoError { kind, path }) => return Err((IoError { kind, path }).with_path("<stdout>")), };
self.buf.clear();
}
if ok && self.stage_len > 0 {
ok = match rt::sys::stdio::write_out_or_broken_pipe(&self.stage[..self.stage_len as usize]) { Ok(v) => v, Err(IoError { kind, path }) => return Err((IoError { kind, path }).with_path("<stdout>")), };
}
self.stage_len = 0;
Ok(ok)
}
}
