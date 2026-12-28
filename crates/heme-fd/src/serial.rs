//! `apps/bfd/serial.blood`.
use crate::*;

/// One subdirectory still to visit, as a slice of the walk's shared `all_kid_bytes` buffer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SerKid {
pub off: u64,
pub len: u32,
}

/// One open directory on the depth-first stack: its raw descriptor, the display and full path
/// lengths to cut back to on the way out, the child leaves still to visit in `all_kid_bytes`, and the
/// ignore checkpoint its own ignore files extended.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SerFrame {
pub fd_raw: Option<i32>,
pub depth: u64,
pub disp_len: u64,
pub full_len: u64,
pub kid_start: u64,
pub kid_end: u64,
pub kid_at: u64,
pub bytes_start: u64,
pub mark: heme_walk::DirIgnoreMark,
pub scanned: bool,
}

/// The whole serial run's state: the flags, one reused listing/scratch set, the display and full
/// path of the directory being scanned, and the output sink.
#[derive(Debug)]
pub struct SerialWalk {
pub opts: Options,
pub pat: Pattern,
pub ext: ExtFilter,
pub excl: ExcludeFilter,
pub want_mask: u16,
pub mode: OutMode,
pub sink: Sink,
pub captured: Bytes,
pub epipe: bool,
pub stopped: bool,
pub io_err: Option<IoError>,
pub diags: Vec<ParDiag>,
pub root_ig: heme_walk::RootIgnore,
pub dig: heme_walk::DirIgnore,
/// What entries are printed in front of: `<shown root>/<rel>/`, ending with a separator.
pub disp: Bytes,
/// The open directory's path as the command line named it, for `openat` fallbacks and errors.
pub full: Bytes,
/// `disp`'s length up to the walked root: everything past it is the root-relative path.
pub sp_len: u64,
/// The cwd `-a` resolves against (`""` when absolute paths are not asked for).
pub cwd: Str,
/// Whether a relative result keeps the `./` fd prints (see `keeps_cwd_prefix`).
pub keep_cwd_pfx: bool,
/// The global gitignore, read once per run.
pub global_ignore: Option<Str>,
pub path_buf: Bytes,
pub match_buf: Bytes,
/// `-p`'s subject prefix for the current root, plus per-dir/entry buffer.
pub abs_prefix: Bytes,
pub abs_buf: Bytes,
pub empty_buf: Bytes,
pub dent: Bytes,
pub dent_eof: Bytes,
pub dir_spans: Vec<u64>,
pub names: Bytes,
pub items: Vec<heme_walk::RawDirItem>,
pub kept: Vec<heme_walk::RawDirItem>,
pub ig_scratch: heme_walk::EntryScratch,
pub st: CStat,
pub frames: Vec<SerFrame>,
pub all_kids: Vec<SerKid>,
pub all_kid_bytes: Bytes,
}

impl SerialWalk {
pub fn new(opts: &Options, pat: &Pattern, mode: OutMode, cwd: &str) -> SerialWalk {
let want_mask: u16 = build_want_mask(&opts.wants);
let ext: ExtFilter = ExtFilter::new(&opts.exts, &opts.raw_exts);
let excl: ExcludeFilter = excl_filter_new(&opts.excludes);
let global_ignore: Option<Str> = if reads_global_ignore(opts) {
heme_walk::resolve_global_ignore_env()
} else {
None
};
SerialWalk { opts: opts.clone(), pat: pat.clone(), ext, excl, want_mask, mode, sink: Sink::new(opts), captured: Bytes::new(), epipe: false, stopped: false, io_err: None, diags: Vec::new(), root_ig: heme_walk::RootIgnore::empty(), dig: heme_walk::DirIgnore::root(false), disp: Bytes::with_capacity(256), full: Bytes::with_capacity(256), sp_len: 0, cwd: rt::owned(&cwd), keep_cwd_pfx: false, global_ignore, path_buf: Bytes::new(), match_buf: Bytes::new(), abs_prefix: Bytes::new(), abs_buf: Bytes::new(), empty_buf: Bytes::new(), dent: Bytes::new(), dent_eof: Bytes::new(), dir_spans: Vec::new(), names: Bytes::new(), items: Vec::new(), kept: Vec::new(), ig_scratch: heme_walk::EntryScratch::new(), st: rt::sys::zero_stat(), frames: Vec::new(), all_kids: Vec::new(), all_kid_bytes: Bytes::new() }
}
}

impl SerialWalk {
pub(crate) fn write_chunk(&mut self, view: &[u8]) -> bool {
match self.mode {
OutMode::Capture => {
rt::push_bytes(&mut self.captured, view);
true
},
OutMode::Stdout => match 'try_1: {
let ok: bool = match rt::sys::stdio::write_out_or_broken_pipe(view) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
if !ok {
self.epipe = true;
}
Ok(ok)
} { Ok(v) => v, Err(IoError { kind, path }) => {
self.io_err = Some((IoError { kind, path }).with_path("<stdout>"));
false
}, },
}
}
}

impl SerialWalk {
/// Sends what the sink holds to stdout (or to the captured batch of `-x`/`-X`), `false` once a
/// closed stdout or a write error has stopped the run.
pub fn flush(&mut self) -> bool {
if !sink_has_pending(&self.sink) {
return matches!(self.io_err, None) && !self.epipe;
}
let mut keep: bool = true;
if !self.sink.buf.is_empty() {
let bv = std::mem::take(&mut self.sink.buf);
keep = self.write_chunk(&bv);
self.sink.buf = bv;
self.sink.buf.clear();
}
if keep && self.sink.stage_len > 0 {
let stage = std::mem::take(&mut self.sink.stage);
keep = self.write_chunk(&stage[..self.sink.stage_len as usize]);
self.sink.stage = stage;
}
self.sink.stage_len = 0;
if !keep {
self.stopped = true;
}
keep
}
}

/// Joins a directory's own path and one child leaf into the path an error names.
pub(crate) fn join_child_display(full: &[u8], leaf: &[u8]) -> Str {
let flavor: PathFlavor = rt::path::host_flavor();
let need_sep: bool = !full.is_empty() && !rt::path::is_sep_in(flavor, full[full.len() - 1]);
let mut b: Bytes = Bytes::with_capacity((full.len() as u64 + (if need_sep {
1
} else {
0
}) + leaf.len() as u64) as usize);
rt::push_bytes(&mut b, full);
if need_sep {
rt::push_byte(&mut b, sep_byte_in(flavor));
}
rt::push_bytes(&mut b, leaf);
rt::text::from_utf8_lossy(&b)
}

impl SerialWalk {
/// One entry inside the open directory `dir`: the one filter, then the pattern, then the probes it
/// asked for, then the one emitter. Every cheap test (the kind, `-e`, the pattern) runs before the
/// first `fstatat`/`opendir`, so an entry that can never match is never probed. `-p` matches the
/// entry's absolute path (the printed record resolved against `cwd`) and the found span is mapped
/// back onto that record. `false` when no result printed it.
pub fn consider(&mut self, dir: &DirFd, disp: &[u8], leaf: &[u8], kind: FileKind, will_descend: bool, meta: heme_walk::BulkMeta) -> bool {
let gate: EntryGate = filter_entry(self.want_mask, kind, leaf, &self.opts);
if matches!(gate, EntryGate::Drop) {
return false;
}
let flavor: PathFlavor = rt::path::host_flavor();
let is_dir: bool = matches!(kind, FileKind::Dir);
// A stripped relative root's first entry beginning with a dash keeps its "./" so the printed
// path never reads as a flag, exactly as fd's stripped_path does.
let dash_guard: bool = disp.is_empty() && !leaf.is_empty() && leaf[0] == b'-';
let mut prefix = disp;
let mut body = leaf;
let mut span: Span = Span { lo: 0, hi: 0 };
if matches!(self.pat.reach, Reach::Path) && !self.pat.is_empty() {
self.path_buf.clear();
if dash_guard {
rt::push_bytes(&mut self.path_buf, "./".as_bytes());
}
rt::push_bytes(&mut self.path_buf, disp);
rt::push_bytes(&mut self.path_buf, leaf);
let full_body = &self.path_buf[..];
fill_abs_subject_in(flavor, &self.cwd, full_body, &mut self.abs_buf);
let subject = &self.abs_buf[..];
match pattern_span_in(flavor, &self.pat, subject, leaf, &mut self.match_buf) {
Some(sp) => {
prefix = b"";
body = full_body;
span = span_in_printed(sp, subject.len() as u64, full_body);
},
None => return false,
}
} else {
if !self.pat.is_empty() {
match pattern_span_in(flavor, &self.pat, leaf, leaf, &mut self.match_buf) {
Some(sp) => { span = sp; },
None => return false,
}
}
if dash_guard {
prefix = b"./";
}
}
if let EntryGate::Probe(needs) = gate {
match probe_entry_in_dir(dir, leaf, needs, kind, false, meta, &self.opts, &mut self.empty_buf) {
ProbeOutcome::Pass => {},
ProbeOutcome::Reject => return false,
ProbeOutcome::ReadErr => {
if !will_descend {
let p: Str = join_child_display(&self.full, leaf);
self.diags.push(ParDiag::ReadErr(p));
}
return false;
},
}
}
self.sink.record(prefix, body, span.lo, span.hi, is_dir);
true
}
}

impl SerialWalk {
/// Saves one child directory's NUL-terminated leaf on the flat DFS stack so it is visited after
/// every entry of the parent has printed and the parent's descriptor is still open to `openat` it.
#[inline]
pub fn push_kid(&mut self, top: u64, leaf: &[u8]) {
let off: u64 = self.all_kid_bytes.len() as u64;
bytes_reserve(&mut self.all_kid_bytes, leaf.len() as u64 + 1);
rt::push_bytes(&mut self.all_kid_bytes, leaf);
rt::push_byte(&mut self.all_kid_bytes, 0);
self.all_kids.push(SerKid { off, len: leaf.len() as u64 as u32 });
self.frames[top as usize].kid_end += 1;
}
}

impl SerialWalk {
/// Releases the descriptor of the shallowest open frame at or below `top` so one more child can
/// open; `false` when every frame already reads its children by full path.
pub fn evict_open_fd(&mut self, top: u64) -> bool {
let mut i: u64 = 0;
while i < top {
if let Some(raw) = self.frames[i as usize].fd_raw {
rt::DirFd::close_quiet(rt::DirFd::from_raw(raw));
self.frames[i as usize].fd_raw = None;
return true;
}
i = i + 1;
}
if let Some(raw) = self.frames[top as usize].fd_raw {
rt::DirFd::close_quiet(rt::DirFd::from_raw(raw));
self.frames[top as usize].fd_raw = None;
return true;
}
false
}
}

impl SerialWalk {
/// Closes every descriptor and rewinds the ignore stack through every mark an early stop (`-q`,
/// `-1`, `--max-results`, `EPIPE`, a write error) left on the stack, so the run exits in the same
/// state a complete walk would leave.
pub fn drain_frames(&mut self) {
while !self.frames.is_empty() {
let popped: SerFrame = match self.frames.pop().ok_or(NotFound {}) {
Ok(f) => f,
Err(NotFound {  }) => break,
};
if let Some(raw) = popped.fd_raw {
rt::DirFd::close_quiet(rt::DirFd::from_raw(raw));
}
heme_walk::DirIgnore::rollback(&mut self.dig, popped.mark);
}
self.all_kids.truncate(0);
self.all_kid_bytes.truncate(0);
self.disp.truncate(self.sp_len as usize);
self.full.truncate(0);
}
}

impl SerialWalk {
/// The root-relative directory path a frame's entries are matched against: what `disp` gained over
/// the walked root's own prefix, without the trailing separator.
#[inline]
pub fn dir_rel(disp: &[u8], sp_len: u64) -> &[u8] {
if disp.len() as u64 > sp_len {
&disp[sp_len as usize..disp.len() - 1]
} else {
&b""[..]
}
}
}

impl SerialWalk {
pub(crate) fn drain_linux_chunk(&mut self, dir: &DirFd, top: u64, filled: u64, disp: &[u8], cfg: DentBatchCfg, scfg: &DentStatCfg) -> bool {
let mut at: u64 = 0;
let mut need_big: u64 = 0;
let mut ok: bool = true;
let dent = std::mem::take(&mut self.dent);
self.dir_spans.clear();
while at < filled {
if self.stopped || self.sink.stop {
break;
}
if (self.sink.due() || need_big > 0) && sink_has_pending(&self.sink) && !self.flush() {
break;
}
let dent_v = &dent[..filled as usize];
let dir_rel = SerialWalk::dir_rel(disp, self.sp_len);
let (next_at, next_need, batch_ok) = write_linux_dent_batch(dir, &dent, dent_v, at, filled, disp, dir_rel, cfg, scfg, &self.ext, &self.excl, &self.opts.excludes, &self.pat, &self.root_ig, &self.dig, &mut self.abs_buf, &mut self.ig_scratch, &mut self.st, &mut self.sink, &mut self.dir_spans, need_big);
at = next_at;
need_big = next_need;
if !batch_ok {
ok = false;
break;
}
}
if ok && !self.stopped && !self.sink.stop {
let dent_v = &dent[..];
for i in 0u64..self.dir_spans.len() as u64 {
let sp: u64 = self.dir_spans[i as usize];
let off: u64 = sp >> 32u64;
let len: u64 = sp & 0xffff_ffff;
self.push_kid(top, &dent_v[off as usize..(off + len) as usize]);
}
if self.sink.due() {
let _ = self.flush();
}
}
self.dent = dent;
ok
}
}

impl SerialWalk {
/// Scans the open directory `dir` whose frame is `top`, streaming straight from the kernel's dirent
/// chunks because `-I`/`-u` leave nothing to read before the entries may print.
pub fn stream_dir(&mut self, dir: &DirFd, top: u64, disp_buf: &[u8]) {
let depth: u64 = self.frames[top as usize].depth;
let disp_len: u64 = self.frames[top as usize].disp_len;
let disp = &disp_buf[..disp_len as usize];
let dir_rel = SerialWalk::dir_rel(disp, self.sp_len);
let entry_depth: u64 = depth + 1;
let descend_ok: bool = depth_lt(entry_depth, self.opts.max_depth);
let emit_ok: bool = entry_depth >= self.opts.min_depth && depth_le(entry_depth, self.opts.max_depth);
let has_excl: bool = !self.opts.excludes.is_empty();
let show_hidden: bool = self.opts.hidden;
let fast_leaf: bool = !has_excl && self.opts.ignore_contain.is_empty() && !self.opts.one_file_system && !self.opts.prune && !wants_bulk_meta(self.want_mask, &self.opts) && !matches!(self.pat.reach, Reach::Path) && (self.sink.plain || self.sink.color_only) && entry_depth < heme_walk::MAX_DEPTH;
let lcfg_opt: Option<(DentBatchCfg, DentStatCfg)> = { let want_mask = self.want_mask; let allow_hoist = matches!(self.opts.base, None); try_linux_cfg(&self.opts, want_mask, &self.pat, &self.sink, entry_depth, emit_ok, descend_ok, allow_hoist, &self.abs_prefix, dir_rel, &mut self.abs_buf) };
let parent_dev: Option<u64> = if matches!(lcfg_opt, None) && self.opts.one_file_system {
dir_dev_of(dir)
} else {
None
};
let mut dent = if lcfg_opt.is_none() { std::mem::take(&mut self.dent) } else { Bytes::new() };
let list_ok: bool = match 'try_6: {
let mut cur: DirCursor = rt::DirCursor::new();
if let Some((cfg, scfg)) = &lcfg_opt {
let chunk_sz: u64 = if depth == 0 {
131_072
} else {
PAR_DENT_CHUNK
};
while match cur.read_chunk(dir, &mut self.dent, chunk_sz) { Ok(v) => v, Err(e) => break 'try_6 Err(e) } {
if !self.drain_linux_chunk(dir, top, cur.chunk_bytes(), disp, *cfg, scfg) {
break 'try_6 Err(Errno { code: libc::EINVAL });
}
if self.stopped || self.sink.stop {
break;
}
}
} else if fast_leaf {
while match cur.read_chunk(dir, &mut dent, PAR_DENT_CHUNK) { Ok(v) => v, Err(e) => break 'try_6 Err(e) } {
let dent_v = &dent[..];
let mut pend: (bool, u64, u64, u16) = (false, 0, 0, 0);
let mut need_big: u64 = 0;
let mut done: bool = false;
self.dir_spans.clear();
while !done {
if (self.sink.due() || need_big > 0) && sink_has_pending(&self.sink) && !self.flush() {
break;
}
let (d, nb, ok) = { let kinds = self.want_mask; write_cursor_dent_batch(dir, &mut cur, &dent, dent_v, disp, show_hidden, emit_ok, descend_ok, kinds, &self.ext, &self.pat, &mut self.st, &mut self.sink, &mut self.dir_spans, &mut pend, need_big) };
done = d;
need_big = nb;
if !ok {
break 'try_6 Err(Errno { code: libc::EINVAL });
}
}
for i in 0u64..self.dir_spans.len() as u64 {
let sp: u64 = self.dir_spans[i as usize];
let off: u64 = sp >> 32u64;
self.push_kid(top, &dent_v[off as usize..(off + (sp & 0xffff_ffff)) as usize]);
}
if self.sink.due() && !self.flush() {
break;
}
if self.stopped || self.sink.stop {
break;
}
}
} else {
while match cur.read_chunk(dir, &mut dent, PAR_DENT_CHUNK) { Ok(v) => v, Err(e) => break 'try_6 Err(e) } {
let dent_v = &dent[..];
while let Some(ent) = match cur.next_in_chunk(&dent) { Ok(v) => v, Err(e) => break 'try_6 Err(e) } {
if self.stopped || self.sink.stop {
break;
}
if self.sink.due() && !self.flush() {
break;
}
if !show_hidden && (ent.hidden || dent_v[ent.name_off as usize] == b'.') {
continue;
}
let kind: FileKind = heme_walk::resolve_dirent_kind(dir, &dent, ent, &mut self.st);
let is_dir: bool = matches!(kind, FileKind::Dir);
let leaf = &dent_v[ent.name_off as usize..(ent.name_off + ent.name_len) as usize];
if is_dir && !self.opts.ignore_contain.is_empty() {
if child_contains(dir, leaf, &self.opts.ignore_contain) {
continue;
}
}
if has_excl {
self.ig_scratch.reset();
if matches!(heme_walk::exclude_verdict_entry(&self.opts.excludes, dir_rel, leaf, if is_dir {
heme_walk::EntryKind::Dir
} else {
heme_walk::EntryKind::File
}, &mut self.ig_scratch), Some(true)) {
continue;
}
}
let mut will_descend: bool = false;
if is_dir && descend_ok {
if entry_depth < heme_walk::MAX_DEPTH {
will_descend = true;
} else {
let p: Str = join_child_display(&self.full, leaf);
self.diags.push(ParDiag::DepthCap(p));
}
}
let mut emitted: bool = false;
if emit_ok {
emitted = self.consider(dir, disp, leaf, kind, will_descend, heme_walk::BulkMeta::none());
}
if will_descend && !(self.opts.prune && emitted) {
let crosses: bool = match parent_dev {
Some(pd) => child_crosses_mount(dir, &dent, ent.name_off, ent.name_len, false, pd),
None => false,
};
if !crosses {
self.push_kid(top, leaf);
}
}
}
if self.stopped || self.sink.stop {
break;
}
}
}
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if lcfg_opt.is_none() {
self.dent = dent;
}
if !list_ok {
self.all_kids.truncate(self.frames[top as usize].kid_start as usize);
self.all_kid_bytes.truncate(self.frames[top as usize].bytes_start as usize);
self.frames[top as usize].kid_end = self.frames[top as usize].kid_start;
let p: Str = rt::text::from_utf8_lossy(&self.full);
self.diags.push(ParDiag::ReadErr(p));
}
}
}

pub(crate) fn list_slab_filtered(dir: &DirFd, lcfg: heme_walk::RawListConfig, drop_files: bool, ext: &ExtFilter, can_pre_pat: bool, pat: &Pattern, dent: &mut Bytes, names: &mut Bytes, items: &mut Vec<heme_walk::RawDirItem>) -> Result<heme_walk::DirMeta, i32> {
match 'try_13: {
Ok(Ok(match heme_walk::list_dir_raw(dir, lcfg, |leaf| {
if drop_files {
return false;
}
if ext.active && !ExtFilter::matches(ext, leaf) {
return false;
}
if can_pre_pat && !pat.matches_leaf(leaf) {
return false;
}
true
}, dent, names, items) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), }
}

impl SerialWalk {
pub(crate) fn apply_dir_ignore(&mut self, depth: u64, dir: &DirFd, full_len: u64, dir_rel: &[u8], dm: heme_walk::DirMeta) {
if depth == 0 {
let mut ig_errs: Vec<Str> = Vec::new();
let rig: heme_walk::RootIgnore = root_ignore_for(&self.opts, &self.full[..full_len as usize], &self.cwd, dir, dm, &self.global_ignore, &mut ig_errs);
drain_str_diags(&mut ig_errs, &mut self.diags);
self.dig = heme_walk::DirIgnore::root(rig.in_repo);
self.root_ig = rig;
} else if !self.opts.no_ignore && (matches!(dm.local_git, Some(_)) || dm.has_gitignore || dm.has_ignore || dm.has_fdignore) {
let mut ig_errs: Vec<Str> = Vec::new();
let _ = { let display_dir = &self.full[..full_len as usize]; let policy = ignore_policy(&self.opts); heme_walk::extend_dir_ignore_with_tool(&mut self.dig, dir, display_dir, dir_rel, dm, policy, heme_walk::ToolIgnore::FdIgnore, &mut ig_errs) };
drain_str_diags(&mut ig_errs, &mut self.diags);
}
}
}

impl SerialWalk {
/// Scans the open directory `dir` whose frame is `top` through the one listing pass: the directory
/// is read once into a reused slab, its own ignore files extend the inherited stack, and only then
/// are entries filtered and printed.
pub fn slab_dir(&mut self, dir: &DirFd, top: u64, disp_buf: &[u8]) {
let depth: u64 = self.frames[top as usize].depth;
let disp_len: u64 = self.frames[top as usize].disp_len;
let full_len: u64 = self.frames[top as usize].full_len;
let entry_depth: u64 = depth + 1;
let descend_ok: bool = depth_lt(entry_depth, self.opts.max_depth);
let emit_ok: bool = entry_depth >= self.opts.min_depth && depth_le(entry_depth, self.opts.max_depth);
let drop_files: bool = !emit_ok || (self.want_mask != 0 && (self.want_mask & (WANT_FILE | WANT_EXEC | WANT_EMPTY)) == 0);
let can_pre_pat: bool = !self.pat.is_empty() && !matches!(self.pat.reach, Reach::Path) && !self.sink.color_only;
let files_pre_filtered: bool = drop_files || self.ext.active || can_pre_pat;
let lcfg: heme_walk::RawListConfig = heme_walk::RawListConfig { scan_ignore_dots: true, sort_entries: false, files_and_dirs_only: false, drop_hidden: false, drop_hidden_dirs: false, nul_terminate: self.opts.one_file_system, filter_files: files_pre_filtered, follow: false, want_meta: wants_bulk_meta(self.want_mask, &self.opts) };
let mut dm: heme_walk::DirMeta = heme_walk::DirMeta { local_git: None, has_gitignore: false, has_ignore: false, has_rgignore: false, has_fdignore: false };
let mut loaded_slab: bool = false;
let dr0 = SerialWalk::dir_rel(&disp_buf[..disp_len as usize], self.sp_len);
if let Some((cfg, scfg)) = { let want_mask = self.want_mask; let allow_hoist = matches!(self.opts.base, None); try_linux_cfg(&self.opts, want_mask, &self.pat, &self.sink, entry_depth, emit_ok, descend_ok, allow_hoist, &self.abs_prefix, dr0, &mut self.abs_buf) } {
let first_sz: u64 = if depth == 0 {
131_072
} else {
PAR_DENT_CHUNK
};
let (rok, status, filled1) = { let scan_dots = !self.opts.no_ignore; linux_read_dir_or_slab(dir, first_sz, scan_dots, drop_files || !cfg.emit_ok, &self.ext, can_pre_pat, &self.pat, &mut self.dent, &mut self.dent_eof, &mut dm, &mut self.st, &mut self.names, &mut self.items) };
if !rok {
self.diags.push(ParDiag::ReadErr(rt::text::from_utf8_lossy(&self.full[..full_len as usize])));
return;
}
if status == 0 {
if depth == 0 && self.opts.show_errors {
self.apply_dir_ignore(depth, dir, full_len, dr0, dm);
}
return;
}
if status == 1 || status == 2 {
self.apply_dir_ignore(depth, dir, full_len, dr0, dm);
let has_dir: bool = status == 2;
let mut cfg_ig: DentBatchCfg = cfg;
if !has_dir {
cfg_ig.descend_ok = false;
}
if (!cfg_ig.emit_ok && !has_dir) || (!has_dir && cfg_ig.kinds == WANT_DIR) {
return;
}
cfg_ig.has_ig = self.root_ig.has_any_rules() || self.dig.has_rules();
if !self.drain_linux_chunk(dir, top, filled1, &disp_buf[..disp_len as usize], cfg_ig, &scfg) {
self.diags.push(ParDiag::ReadErr(rt::text::from_utf8_lossy(&self.full[..full_len as usize])));
}
return;
}
loaded_slab = true;
}
if !loaded_slab {
let dm_res: Result<heme_walk::DirMeta, i32> = list_slab_filtered(dir, lcfg, drop_files, &self.ext, can_pre_pat, &self.pat, &mut self.dent, &mut self.names, &mut self.items);
dm = match dm_res {
Ok(d) => d,
Err(_) => {
let p: Str = rt::text::from_utf8_lossy(&self.full[..full_len as usize]);
self.diags.push(ParDiag::ReadErr(p));
return;
},
};
}
self.apply_dir_ignore(depth, dir, full_len, dr0, dm);
if !emit_ok && !descend_ok {
return;
}
let use_kept: bool = !self.opts.excludes.is_empty() || self.root_ig.has_any_rules() || self.dig.has_rules();
if use_kept {
let disp = &disp_buf[..disp_len as usize];
let dir_rel = SerialWalk::dir_rel(disp, self.sp_len);
{ let show_hidden = self.opts.hidden; filter_ignored_items(&self.items, &self.names, dir_rel, &self.opts.excludes, &self.excl, &self.root_ig, &self.dig, show_hidden, &mut self.ig_scratch, &mut self.kept) };
}
let drop_hidden: bool = !use_kept && !self.opts.hidden;
let fast_leaf: bool = self.opts.ignore_contain.is_empty() && !self.opts.one_file_system && !self.opts.prune && !wants_bulk_meta(self.want_mask, &self.opts) && !matches!(self.pat.reach, Reach::Path) && entry_depth < heme_walk::MAX_DEPTH && (self.sink.plain || self.sink.color_only);
if fast_leaf {
let names = std::mem::take(&mut self.names);
let names_v = &names;
let n_items: u64 = if use_kept {
self.kept.len() as u64
} else {
self.items.len() as u64
};
if !emit_ok {
for i in 0u64..n_items {
let it: heme_walk::RawDirItem = if use_kept {
self.kept[i as usize]
} else {
self.items[i as usize]
};
if !matches!(it.kind, FileKind::Dir) {
continue;
}
let off: u64 = it.off as u64;
let len: u64 = it.len as u64;
if drop_hidden && (it.hidden || (len > 0 && names_v[off as usize] == b'.')) {
continue;
}
self.push_kid(top, &names_v[off as usize..(off + len) as usize]);
}
self.names = names;
return;
}
let disp_v = &disp_buf[..disp_len as usize];
let mut idx: u64 = 0;
let mut need_big: u64 = 0;
while idx < n_items {
if self.stopped || self.sink.stop {
break;
}
if (self.sink.due() || need_big > 0) && sink_has_pending(&self.sink) && !self.flush() {
break;
}
let batch_start: u64 = idx;
let bflags: SlabBatchFlags = SlabBatchFlags { drop_hidden, descend_ok, files_pre_filtered };
let (next_idx, next_need, saw_dir) = if use_kept {
{ let kinds = self.want_mask; write_slab_batch(&self.kept, names_v, idx, disp_v, bflags, kinds, &self.ext, &self.pat, &mut self.sink, need_big) }
} else {
{ let kinds = self.want_mask; write_slab_batch(&self.items, names_v, idx, disp_v, bflags, kinds, &self.ext, &self.pat, &mut self.sink, need_big) }
};
if saw_dir {
for k in batch_start..next_idx {
let it: heme_walk::RawDirItem = if use_kept {
self.kept[k as usize]
} else {
self.items[k as usize]
};
if !matches!(it.kind, FileKind::Dir) {
continue;
}
let off: u64 = it.off as u64;
let len: u64 = it.len as u64;
if drop_hidden && (it.hidden || (len > 0 && names_v[off as usize] == b'.')) {
continue;
}
self.push_kid(top, &names_v[off as usize..(off + len) as usize]);
}
}
idx = next_idx;
need_big = next_need;
}
if !self.stopped && !self.sink.stop && self.sink.due() {
let _ = self.flush();
}
self.names = names;
return;
}
let parent_dev: Option<u64> = if self.opts.one_file_system {
dir_dev_of(dir)
} else {
None
};
let n_kept: u64 = if use_kept {
self.kept.len() as u64
} else {
self.items.len() as u64
};
let names = std::mem::take(&mut self.names);
for i in 0..n_kept {
if self.stopped || self.sink.stop {
break;
}
if self.sink.due() && !self.flush() {
break;
}
let it: heme_walk::RawDirItem = if use_kept {
self.kept[i as usize]
} else {
self.items[i as usize]
};
let off: u64 = it.off as u64;
let len: u64 = it.len as u64;
if drop_hidden && (it.hidden || (len > 0 && names[off as usize] == b'.')) {
continue;
}
let is_dir: bool = matches!(it.kind, FileKind::Dir);
if is_dir && !self.opts.ignore_contain.is_empty() {
let leaf_c = &names[off as usize..(off + len) as usize];
if child_contains(dir, leaf_c, &self.opts.ignore_contain) {
continue;
}
}
let mut will_descend: bool = false;
if is_dir && descend_ok {
if entry_depth < heme_walk::MAX_DEPTH {
will_descend = true;
} else {
let leaf_d = &names[off as usize..(off + len) as usize];
let p: Str = join_child_display(&self.full[..full_len as usize], leaf_d);
self.diags.push(ParDiag::DepthCap(p));
}
}
let mut emitted: bool = false;
if emit_ok {
let disp = &disp_buf[..disp_len as usize];
let leaf_e = &names[off as usize..(off + len) as usize];
emitted = self.consider(dir, disp, leaf_e, it.kind, will_descend, it.meta);
}
if will_descend && !(self.opts.prune && emitted) {
let crosses: bool = match parent_dev {
Some(pd) => child_crosses_mount(dir, &names, off, len, false, pd),
None => false,
};
if !crosses {
let leaf_j = &names[off as usize..(off + len) as usize];
self.push_kid(top, leaf_j);
}
}
}
self.names = names;
}
}

impl SerialWalk {
/// Walks one opened root: seeds its frame, then runs the depth-first loop until every queued
/// directory below it is done.
pub fn walk_root(&mut self, root_dir: DirFd, raw_root: &[u8]) {
// `-a` is what prints an absolute record; `-p` only matches one, so its search keeps the
// prefix the walk itself carries.
let print_cwd: Str = if self.opts.absolute {
self.cwd.clone()
} else {
Str::new()
};
let (base_sep, shown_prefix): (Bytes, Bytes) = shown_prefix_for(&self.opts, raw_root, &print_cwd, self.keep_cwd_pfx);
let _ = base_sep;
self.disp.clear();
rt::push_bytes(&mut self.disp, &shown_prefix);
self.sp_len = shown_prefix.len() as u64;
self.full.clear();
rt::push_bytes(&mut self.full, raw_root);
if matches!(self.pat.reach, Reach::Path) && matches!(self.opts.base, None) {
let spv = &shown_prefix[..];
let mut ap: Bytes = Bytes::with_capacity(spv.len() + self.cwd.len() + 2);
fill_abs_subject_in(rt::path::host_flavor(), &self.cwd, spv, &mut ap);
self.abs_prefix = ensure_trailing_slash_in(rt::path::host_flavor(), &ap);
}
if self.opts.no_ignore {
self.root_ig = heme_walk::RootIgnore::empty();
self.dig = heme_walk::DirIgnore::root(false);
}
let k0: u64 = self.all_kids.len() as u64;
let b0: u64 = self.all_kid_bytes.len() as u64;
let root_frame: SerFrame = SerFrame { fd_raw: None, depth: 0, disp_len: self.disp.len() as u64, full_len: self.full.len() as u64, kid_start: k0, kid_end: k0, kid_at: k0, bytes_start: b0, mark: heme_walk::DirIgnore::checkpoint(&self.dig), scanned: false };
self.frames.push(root_frame);
self.frames[0].fd_raw = Some(rt::DirFd::into_raw(root_dir));
self.frames[0].mark = heme_walk::DirIgnore::checkpoint(&self.dig);
while !self.frames.is_empty() {
if self.stopped || self.sink.stop {
self.drain_frames();
break;
}
let top: u64 = self.frames.len() as u64 - 1;
if !self.frames[top as usize].scanned {
self.frames[top as usize].scanned = true;
if let Some(raw) = self.frames[top as usize].fd_raw {
let dir: DirFd = rt::DirFd::from_raw(raw);
{
let disp = std::mem::take(&mut self.disp);
if self.opts.no_ignore && self.opts.custom_ignores.is_empty() {
self.stream_dir(&dir, top, &disp);
} else {
self.slab_dir(&dir, top, &disp);
}
self.disp = disp;
}
let _ = rt::DirFd::into_raw(dir);
}
continue;
}
if self.frames[top as usize].kid_at < self.frames[top as usize].kid_end {
let kid: SerKid = self.all_kids[self.frames[top as usize].kid_at as usize];
self.frames[top as usize].kid_at += 1;
let koff: u64 = kid.off;
let klen: u64 = kid.len as u64;
let parent_depth: u64 = self.frames[top as usize].depth;
let need_full_sep: bool = !self.full.is_empty() && !rt::path::is_sep_in(rt::path::host_flavor(), self.full[self.full.len() - 1]);
let mut child_raw: Option<i32> = None;
let tries: u64 = self.frames.len() as u64 + 2;
let mut n: u64 = 0;
// The parent's own descriptor (or `.None` after `EMFILE` evicted it) decides whether
// this child opens by `openat` or by its recorded full path.
while matches!(child_raw, None) && n < tries {
n = n + 1;
if let Some(parent_raw) = self.frames[top as usize].fd_raw {
let opened: Result<DirFd, i32> = {
let pdir: DirFd = rt::DirFd::from_raw(parent_raw);
let r: Result<DirFd, i32> = match 'try_21: {
Ok(Ok(match pdir.open_dir_at_nofollow_in(&self.all_kid_bytes, koff, klen) { Ok(v) => v, Err(e) => break 'try_21 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let _ = rt::DirFd::into_raw(pdir);
r
};
match opened {
Ok(cd) => { child_raw = Some(rt::DirFd::into_raw(cd)); },
Err(code) => {
if code != libc::EMFILE && code != libc::ENFILE {
break;
}
// A full descriptor table is walkable: release an open frame, then retry.
if !self.evict_open_fd(top) {
break;
}
},
}
continue;
}
let by_path: Result<DirFd, i32> = {
let lv = &self.all_kid_bytes[koff as usize..(koff + klen) as usize];
self.path_buf.clear();
if need_full_sep {
rt::push_bytes(&mut self.path_buf, &self.full);
rt::push_byte(&mut self.path_buf, sep_byte_in(rt::path::host_flavor()));
} else {
rt::push_bytes(&mut self.path_buf, &self.full);
}
rt::push_bytes(&mut self.path_buf, lv);
match 'try_22: {
Ok(Ok(match open_walk_dir_bytes(&self.path_buf, &self.cwd, false) { Ok(v) => v, Err(e) => break 'try_22 Err(e) }))
} { Ok(v) => v, Err(Errno { code: c2 }) => Err(c2), }
};
match by_path {
Ok(cd) => { child_raw = Some(rt::DirFd::into_raw(cd)); },
Err(code) => {
if code != libc::EMFILE && code != libc::ENFILE {
break;
}
if !self.evict_open_fd(top) {
break;
}
},
}
}
if matches!(child_raw, None) {
let p: Str = join_child_display(&self.full, &self.all_kid_bytes[koff as usize..(koff + klen) as usize]);
self.diags.push(ParDiag::ReadErr(p));
continue;
}
let sep: u8 = sep_byte_in(rt::path::host_flavor());
let lv_ok = &self.all_kid_bytes[koff as usize..(koff + klen) as usize];
rt::push_bytes(&mut self.disp, lv_ok);
rt::push_byte(&mut self.disp, sep);
if need_full_sep {
rt::push_byte(&mut self.full, sep);
}
rt::push_bytes(&mut self.full, lv_ok);
let ck: u64 = self.all_kids.len() as u64;
let cb: u64 = self.all_kid_bytes.len() as u64;
self.frames.push(SerFrame { fd_raw: child_raw, depth: parent_depth + 1, disp_len: self.disp.len() as u64, full_len: self.full.len() as u64, kid_start: ck, kid_end: ck, kid_at: ck, bytes_start: cb, mark: heme_walk::DirIgnore::checkpoint(&self.dig), scanned: false });
continue;
}
let popped: SerFrame = match self.frames.pop().ok_or(NotFound {}) {
Ok(f) => f,
Err(NotFound {  }) => break,
};
self.all_kids.truncate(popped.kid_start as usize);
self.all_kid_bytes.truncate(popped.bytes_start as usize);
if let Some(raw) = popped.fd_raw {
rt::DirFd::close_quiet(rt::DirFd::from_raw(raw));
}
heme_walk::DirIgnore::rollback(&mut self.dig, popped.mark);
if !self.frames.is_empty() {
let ptop: u64 = self.frames.len() as u64 - 1;
self.disp.truncate(self.frames[ptop as usize].disp_len as usize);
self.full.truncate(self.frames[ptop as usize].full_len as usize);
}
}
let _ = self.flush();
}
}

impl SerialWalk {
/// One explicit root: a directory is walked, a file (or link) root is considered on its own.
pub fn walk_root_path(&mut self, raw_root: &[u8]) {
let st_res: Option<Stat> = stat_walk_root_bytes(raw_root, &self.cwd).ok();
match st_res {
None => {
let p: Str = rt::text::from_utf8_lossy(raw_root);
self.diags.push(ParDiag::ReadErr(p));
},
Some(st) => {
if matches!(st.kind, FileKind::Dir) {
if !(self.opts.max_depth == Some(0)) {
let dir_res: Result<DirFd, i32> = match 'try_23: {
Ok(Ok(match open_walk_dir_bytes(raw_root, &self.cwd, true) { Ok(v) => v, Err(e) => break 'try_23 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match dir_res {
Ok(d) => {
// `--ignore-contain`: a root holding the named entry is not searched.
if !self.opts.ignore_contain.is_empty() && dir_contains(&d, &self.opts.ignore_contain) {
rt::DirFd::close_quiet(d);
} else {
self.walk_root(d, raw_root);
}
},
Err(_) => {
let p: Str = rt::text::from_utf8_lossy(raw_root);
self.diags.push(ParDiag::ReadErr(p));
},
}
}
} else if !matches!(st.kind, FileKind::Other) {
self.consider_file_root(raw_root, st.kind);
}
},
}
}
}

impl SerialWalk {
/// A root named on the command line that is a file or link, printed when the filters accept it.
pub fn consider_file_root(&mut self, raw_root: &[u8], kind: FileKind) {
if !root_depth_ok(&self.opts) {
return;
}
let leaf = heme_walk::leaf_of_bytes(raw_root);
let gate: EntryGate = filter_entry(self.want_mask, kind, leaf, &self.opts);
if matches!(gate, EntryGate::Drop) {
return;
}
let flavor: PathFlavor = rt::path::host_flavor();
let is_dir: bool = matches!(kind, FileKind::Dir);
// `-a` prints an absolute record; `-p` only matches one, so its record keeps the prefix the
// command line named.
let mut body = raw_root;
self.path_buf.clear();
if self.opts.absolute {
fill_abs_bytes_in(flavor, &self.cwd, raw_root, &mut self.path_buf);
} else if !(self.keep_cwd_pfx || !has_dotslash(raw_root)) {
rt::push_bytes(&mut self.path_buf, strip_cwd_display(raw_root));
} else {
rt::push_bytes(&mut self.path_buf, raw_root);
}
body = &self.path_buf;
let mut span: Span = Span { lo: 0, hi: 0 };
if matches!(self.pat.reach, Reach::Path) && !self.pat.is_empty() {
fill_abs_subject_in(flavor, &self.cwd, raw_root, &mut self.abs_buf);
let subject = &self.abs_buf[..];
match pattern_span_in(flavor, &self.pat, subject, leaf, &mut self.match_buf) {
Some(sp) => { span = span_in_printed(sp, subject.len() as u64, body); },
None => return,
}
} else {
match pattern_span_in(flavor, &self.pat, body, leaf, &mut self.match_buf) {
Some(sp) => { span = sp; },
None => return,
}
}
if let EntryGate::Probe(needs) = gate {
match probe_entry_path(raw_root, needs, kind, true, &self.opts) {
ProbeOutcome::Pass => {},
ProbeOutcome::Reject => return,
ProbeOutcome::ReadErr => {
let p: Str = rt::text::from_utf8_lossy(raw_root);
self.diags.push(ParDiag::ReadErr(p));
return;
},
}
}
self.sink.record(b"", body, span.lo, span.hi, is_dir);
}
}

pub(crate) fn close_raw_fds(fds: &mut Vec<i32>) {
for i in 0..fds.len() as u64 {
let fd: i32 = fds[i as usize];
if fd >= 0 {
fds[i as usize] = -1;
rt::DirFd::close_quiet(rt::DirFd::from_raw(fd));
}
}
}

pub(crate) fn serial_search_run_fds(opts: &Options, pat: &Pattern, mode: OutMode, pre_fds: &mut Vec<i32>) -> Result<ParRunOutcome, IoError> {
let end_25__ = 'defer_25: {
// `-a` prints, `-p` matches an absolute path, and Windows needs `cwd` to resolve relative
// paths past `MAX_PATH`; one resolution of `.` serves all three.
let cwd_own__;
let cwd: &str = if opts.absolute || matches!(opts.reach, Reach::Path) {
cwd_own__ = match rt::sys::fs::resolve(".") { Ok(v) => v, Err(e) => break 'defer_25 Err(e) };
&*cwd_own__
} else {
""
};
let mut w: SerialWalk = SerialWalk::new(opts, pat, mode, cwd);
w.keep_cwd_pfx = keeps_cwd_prefix(opts);
let mut raw_roots: Vec<Bytes> = Vec::new();
if !opts.raw_roots.is_empty() {
for r in opts.raw_roots.iter() {
raw_roots.push(rt::clone_vec(r));
}
} else {
for s in opts.roots.iter() {
raw_roots.push(bytes_from_slice(s.as_bytes()));
}
}
for i in 0..raw_roots.len() as u64 {
if w.stopped || w.sink.stop {
break;
}
let rv = &raw_roots[i as usize];
let pfd: i32 = if i < pre_fds.len() as u64 {
pre_fds[i as usize]
} else {
-1
};
if pfd >= 0 {
pre_fds[i as usize] = -1;
let d: DirFd = rt::DirFd::from_raw(pfd);
if w.opts.max_depth == Some(0) || (!w.opts.ignore_contain.is_empty() && dir_contains(&d, &w.opts.ignore_contain)) {
rt::DirFd::close_quiet(d);
} else {
w.walk_root(d, rv);
}
} else {
w.walk_root_path(rv);
}
}
let _ = w.flush();
if let Some(err) = &w.io_err {
break 'defer_25 Err(err.clone());
}
Ok(ParRunOutcome { captured: w.captured, diags: w.diags, found: w.sink.found, count: w.sink.total, epipe: w.epipe, workers: 1, dig_live: 0 })
};
close_raw_fds(pre_fds);
end_25__
}

pub(crate) fn serial_search_run(opts: &Options, pat: &Pattern, mode: OutMode) -> Result<ParRunOutcome, IoError> {
let mut empty: Vec<i32> = Vec::new();
serial_search_run_fds(opts, pat, mode, &mut empty)
}

pub(crate) fn serial_search_capture(opts: &Options, pat: &Pattern) -> Result<ParRunOutcome, IoError> {
serial_search_run(opts, pat, OutMode::Capture)
}
