//! `apps/bfd/par_walk.blood`.
use crate::*;

pub(crate) const PAR_DENT_CHUNK: u64 = 32_768;

pub(crate) const SCRATCH_RETAIN_CAP: u64 = 131_072;

/// Maximum directories scanned inline on thread 0 before waking sibling workers (unless the
/// breadth-first frontier already reached `PAR_FANOUT_THRESHOLD`). Small trees finish with zero
/// thread creation or futex traffic; larger trees reach full fanout within a few directories.
pub(crate) const PAR_INLINE_DIR_BUDGET: u64 = 64;

pub(crate) const PAR_FANOUT_THRESHOLD: u64 = 24;

#[derive(Debug)]
pub(crate) enum ParDiag {
ReadErr(Str),
DepthCap(Str),
/// `-L` found a symlinked directory that names one of its own ancestors: it is never printed
/// and never entered, and `--show-errors` says why, as `fd` does.
Loop(Str),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DevIno {
pub dev: u64,
pub ino: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum OutMode {
Stdout,
Capture,
}

#[derive(Debug)]
pub(crate) struct ParOut {
pub mode: OutMode,
pub captured: Bytes,
pub found: bool,
pub count: u64,
/// `--max-results`'s cap (`0` for none) and the tickets left under it. Every worker draws one
/// ticket per record at this one mutex, so `N` stays a global cap while the walk stays
/// parallel; a per-worker count would print up to `workers × N`.
pub limit: u64,
pub remaining: u64,
pub epipe: bool,
pub io_err: Option<IoError>,
}

#[derive(Debug)]
pub(crate) struct ParRunOutcome {
pub captured: Bytes,
pub diags: Vec<ParDiag>,
pub found: bool,
pub count: u64,
pub epipe: bool,
/// The effective worker count (`1` for the sorted single-worker DFS; above one the queue
/// fans out across threads). `--max-results` never lowers it.
pub workers: u64,
/// Ignore snapshots still owned when the run ended: `0` on a run that consumed every job.
pub dig_live: u64,
}

#[derive(Debug)]
pub(crate) struct ParRoot {
pub base_dir_sep: Bytes,
pub shown_prefix: Bytes,
/// `-p`'s subject prefix: this root resolved against the current directory once, with a
/// trailing separator. Empty when no `-p` search asked.
pub abs_prefix: Bytes,
pub root_ig: heme_walk::RootIgnore,
pub root_anc: Vec<DevIno>,
}

/// One worker's records before they reach the shared writer: a [[Sink]] holds the bytes and the
/// counts, and [[flush_par_buf]] publishes them.
#[derive(Debug)]
pub(crate) struct ParWorkerBuf {
pub sink: Sink,
pub diags: Vec<ParDiag>,
}

#[derive(Debug)]
pub(crate) struct ParWorkerScratch {
pub dent_buf: Bytes,
pub dent_eof: Bytes,
pub dir_spans: Vec<u64>,
pub names: Bytes,
pub items: Vec<heme_walk::RawDirItem>,
pub kept_items: Vec<heme_walk::RawDirItem>,
pub child_jobs: Vec<heme_walk::DirJob>,
pub dir_disp: Bytes,
/// `-p`'s absolute subject and the record it prints, both rebuilt in place per entry.
pub path_buf: Bytes,
pub disp_buf: Bytes,
pub match_buf: Bytes,
/// `-p`'s absolute subject for a root that is a single file (a walk's entries use the root's
/// prefix instead), rebuilt in place.
pub abs_buf: Bytes,
pub empty_buf: Bytes,
pub ig_scratch: heme_walk::EntryScratch,
pub cached_dig_id0: u64,
pub cached_dig0: heme_walk::DirIgnore,
pub cached_dig_id1: u64,
pub cached_dig1: heme_walk::DirIgnore,
pub cache_turn: bool,
pub st: CStat,
}

impl ParWorkerBuf {
pub(crate) fn new(opts: &Options) -> ParWorkerBuf {
ParWorkerBuf { sink: Sink::new_parallel(opts), diags: Vec::new() }
}
}

impl ParWorkerScratch {
pub(crate) fn new() -> ParWorkerScratch {
ParWorkerScratch { dent_buf: Bytes::new(), dent_eof: Bytes::new(), dir_spans: Vec::new(), names: Bytes::new(), items: Vec::new(), kept_items: Vec::new(), child_jobs: Vec::new(), dir_disp: Bytes::with_capacity(256), path_buf: Bytes::new(), disp_buf: Bytes::new(), match_buf: Bytes::new(), abs_buf: Bytes::new(), empty_buf: Bytes::new(), ig_scratch: heme_walk::EntryScratch::new(), cached_dig_id0: 0, cached_dig0: heme_walk::DirIgnore::root(false), cached_dig_id1: 0, cached_dig1: heme_walk::DirIgnore::root(false), cache_turn: false, st: rt::sys::zero_stat() }
}
}

#[inline]
pub(crate) fn shrink_par_scratch(ws: &mut ParWorkerScratch) {
if ws.dent_buf.capacity() as u64 > SCRATCH_RETAIN_CAP {
ws.dent_buf = Bytes::new();
}
if ws.names.capacity() as u64 > SCRATCH_RETAIN_CAP {
ws.names = Bytes::new();
}
if ws.match_buf.capacity() as u64 > SCRATCH_RETAIN_CAP {
ws.match_buf = Bytes::new();
}
if ws.disp_buf.capacity() as u64 > SCRATCH_RETAIN_CAP {
ws.disp_buf = Bytes::new();
}
if ws.abs_buf.capacity() as u64 > SCRATCH_RETAIN_CAP {
ws.abs_buf = Bytes::new();
}
if ws.dir_disp.capacity() as u64 > SCRATCH_RETAIN_CAP {
ws.dir_disp = Bytes::new();
}
if ws.path_buf.capacity() as u64 > SCRATCH_RETAIN_CAP {
ws.path_buf = Bytes::new();
}
if ws.items.len() > 4096 {
ws.items = Vec::new();
}
if ws.kept_items.len() > 4096 {
ws.kept_items = Vec::new();
}
if ws.dir_spans.len() > 4096 {
ws.dir_spans = Vec::new();
}
if ws.dent_eof.capacity() as u64 > SCRATCH_RETAIN_CAP {
ws.dent_eof = Bytes::new();
}
}

/// The auto worker count macOS stops at. APFS serializes metadata work, so a 16-core Mac spends
/// more time contending for the filesystem than it gains workers past this; Linux keeps every
/// core up to `walk.MAX_WORKERS`.
pub(crate) const DARWIN_AUTO_WORKERS_CAP: u64 = 8;

/// The cap a bare `-j 0` count stops at on this host: `DARWIN_AUTO_WORKERS_CAP` on macOS, the
/// walker's own `MAX_WORKERS` (which also bounds `RLIMIT_NOFILE` pinning) everywhere else.
pub(crate) fn auto_worker_cap() -> u64 {
if cfg!(target_os = "macos") {
DARWIN_AUTO_WORKERS_CAP
} else {
heme_walk::MAX_WORKERS
}
}

/// The worker count a bare `-j 0` asks for: every CPU, up to [[auto_worker_cap]]. An explicit
/// `-j N` never passes through here, so it is honored as written on every host.
pub(crate) fn auto_workers(cpus: u64) -> u64 {
let cap: u64 = auto_worker_cap();
if cpus < 1 {
1
} else if cpus > cap {
cap
} else {
cpus
}
}

/// The plan `-j` asks for: `0` is [[auto_workers]], an explicit `N` is `N` exactly (the walker
/// still bounds it by `MAX_WORKERS` and the descriptor budget, never by a host's auto cap).
pub(crate) fn resolve_par_plan(requested: u64) -> heme_walk::FdPlan {
if requested == 1 {
return heme_walk::FdPlan { workers: 1, pin_budget: 0 };
}
let req: u64 = if requested == 0 {
auto_workers(rt::os::cpu_count())
} else {
requested
};
heme_walk::compute_fd_plan(req)
}

pub(crate) fn report_par_diags(diags: &Vec<ParDiag>) {
for d in diags.iter() {
match d {
ParDiag::ReadErr(p) => rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &p, &" could not be read"])),
ParDiag::DepthCap(p) => rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &p, &": maximum search depth (", &heme_walk::MAX_DEPTH, &") exceeded"])),
ParDiag::Loop(p) => rt::sys::stdio::eprintln(&rt::text(&[&"hfd: File system loop found: ", &p, &" points to an ancestor"])),
}
}
}

pub(crate) fn drain_str_diags(errs: &mut Vec<Str>, diags: &mut Vec<ParDiag>) {
let mut rev: Vec<Str> = Vec::new();
while !errs.is_empty() {
match errs.pop().ok_or(NotFound {}) {
Ok(e) => rev.push(e),
Err(NotFound {  }) => break,
}
}
while !rev.is_empty() {
match rev.pop().ok_or(NotFound {}) {
Ok(e) => diags.push(ParDiag::ReadErr(e)),
Err(NotFound {  }) => break,
}
}
}

pub(crate) fn drain_diags(src: &mut Vec<ParDiag>, dst: &mut Vec<ParDiag>) {
let mut rev: Vec<ParDiag> = Vec::new();
while !src.is_empty() {
match src.pop().ok_or(NotFound {}) {
Ok(d) => rev.push(d),
Err(NotFound {  }) => break,
}
}
while !rev.is_empty() {
match rev.pop().ok_or(NotFound {}) {
Ok(d) => dst.push(d),
Err(NotFound {  }) => break,
}
}
}

/// Appends the flavor's trailing separator (`'/'` on POSIX, `'\\'` on Windows) unless `raw` is
/// empty, already ends with a separator, or is a bare Windows drive-relative prefix (`C:`).
pub(crate) fn ensure_trailing_slash_in(flavor: PathFlavor, raw: &[u8]) -> Bytes {
if raw.is_empty() || rt::path::is_sep_in(flavor, raw[raw.len() - 1]) || is_bare_win_drive_in(flavor, raw) {
return bytes_from_slice(raw);
}
let mut out: Bytes = Bytes::with_capacity(raw.len() + 1);
rt::push_bytes(&mut out, raw);
rt::push_byte(&mut out, sep_byte_in(flavor));
out
}

pub(crate) fn compute_shown_prefix_in(flavor: PathFlavor, raw_root: &[u8], cwd: &str, keep_cwd_pfx: bool) -> (Bytes, Bytes) {
let base_sep: Bytes = ensure_trailing_slash_in(flavor, raw_root);
let bv = &base_sep[..];
if !cwd.is_empty() {
let resolved: Bytes = resolve_abs_bytes_in(flavor, cwd, bv);
let abs_pfx: Bytes = ensure_trailing_slash_in(flavor, &resolved);
return (base_sep, abs_pfx);
}
if keep_cwd_pfx || !has_dotslash_in(flavor, bv) {
return (rt::clone_vec(&base_sep), base_sep);
}
let stripped: Bytes = bytes_from_slice(strip_cwd_display(bv));
(base_sep, stripped)
}

pub(crate) fn compute_shown_prefix(raw_root: &[u8], cwd: &str, keep_cwd_pfx: bool) -> (Bytes, Bytes) {
compute_shown_prefix_in(rt::path::host_flavor(), raw_root, cwd, keep_cwd_pfx)
}

pub(crate) fn make_bfd_root_job(raw_root: &[u8], root_idx: u64) -> heme_walk::DirJob {
let mut pc: Bytes = Bytes::with_capacity(raw_root.len() + 1);
rt::push_bytes(&mut pc, raw_root);
let end: u32 = pc.len() as u64 as u32;
rt::push_byte(&mut pc, 0);
heme_walk::DirJob { ticket: 0, parent_ticket: 0, entry_ord: 0, depth: 0, parent_pin: None, known_dev: root_idx, pre_own_dsize: 0, path_cstr: pc, leaf_off: end, rel_off: end, need_own_stat: false, follow_self: true, known_ino: 0, ancestors: Vec::new() }
}

pub(crate) fn format_raw_child_path(base_dir_sep: &[u8], dir_rel: &[u8], leaf: &[u8]) -> Str {
let extra: u64 = if !dir_rel.is_empty() {
dir_rel.len() as u64 + 1
} else {
0
};
let sep: u8 = sep_byte_in(rt::path::host_flavor());
let mut b: Bytes = Bytes::with_capacity((base_dir_sep.len() as u64 + extra + leaf.len() as u64) as usize);
rt::push_bytes(&mut b, base_dir_sep);
if !dir_rel.is_empty() {
rt::push_bytes(&mut b, dir_rel);
rt::push_byte(&mut b, sep);
}
rt::push_bytes(&mut b, leaf);
rt::text::from_utf8_lossy(&b)
}

#[inline]
pub(crate) fn fill_dir_disp(shown_prefix: &[u8], dir_rel: &[u8], dir_disp: &mut Bytes) {
dir_disp.clear();
rt::push_bytes(dir_disp, shown_prefix);
if !dir_rel.is_empty() {
rt::push_bytes(dir_disp, dir_rel);
rt::push_byte(dir_disp, sep_byte_in(rt::path::host_flavor()));
}
}

pub(crate) fn dir_self_dev_ino(dir: &DirFd) -> Option<DevIno> {
match 'try_6: {
let st: CStat = match dir.borrow().fstat() { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
Ok(Some(DevIno { dev: rt::sys::stat_dev(st), ino: rt::sys::stat_ino(st) }))
} { Ok(v) => v, Err(Errno { .. }) => None, }
}

pub(crate) fn child_target_dev_ino(dir: &DirFd, buf: &Bytes, off: u64, len: u64, st: &mut CStat) -> Option<DevIno> {
match 'try_7: {
match dir.fstatat_in(buf, off, len, st, 0) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(Some(DevIno { dev: rt::sys::stat_dev(*st), ino: rt::sys::stat_ino(*st) }))
} { Ok(v) => v, Err(Errno { .. }) => None, }
}

/// The `st_dev` of the directory open as `dir`, `--one-file-system`'s reference point.
pub(crate) fn dir_dev_of(dir: &DirFd) -> Option<u64> {
match dir_self_dev_ino(dir) {
Some(id) => Some(id.dev),
None => None,
}
}

/// Whether `--one-file-system` makes `names[off..off + len]` a mount boundary: a child directory
/// whose `st_dev` differs from the directory that would open it is never entered (the same skip
/// `bgrep` makes in `ade58e421`). `-L` stats the link's target, the directory the walk would
/// enter; a child that cannot be stated is not skipped here, so opening it reports the error.
pub(crate) fn child_crosses_mount(dir: &DirFd, names: &Bytes, off: u64, len: u64, follow: bool, parent_dev: u64) -> bool {
let flags: i32 = if follow {
0
} else {
rt::os::AT_SYMLINK_NOFOLLOW
};
let mut st: CStat = rt::sys::zero_stat();
match 'try_8: {
match dir.fstatat_in(names, off, len, &mut st, flags) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(rt::sys::stat_dev(st) != parent_dev)
} { Ok(v) => v, Err(Errno { .. }) => false, }
}

#[inline]
pub(crate) fn anc_contains(anc: &[DevIno], needle: DevIno) -> bool {
for &a in anc.iter() {
if a.dev == needle.dev && a.ino == needle.ino {
return true;
}
}
false
}

/// Whether a directory whose own identity is known may descend: an unknown identity (a failed
/// `fstatat`) and any strict ancestor are refused, so the check fails closed, never open.
pub(crate) fn anc_may_descend(known: bool, id: DevIno, strict: &[DevIno]) -> bool {
known && !anc_contains(strict, id)
}

/// Releases the ignore snapshots that queued jobs a cancel or early stop abandoned still hold, so
/// a run cut short by `--max-results` or `EPIPE` strands none of them for the rest of the walk.
pub(crate) fn release_job_vec_digs(dig_mx: &Mutex<heme_walk::DigBank>, jobs: &[heme_walk::DirJob]) {
let mut any: bool = false;
for j in jobs.iter() {
if j.pre_own_dsize != 0 {
any = true;
break;
}
}
if !any {
return;
}
rt::sure(dig_mx.with(|bank: &mut heme_walk::DigBank| -> Result<_, std::convert::Infallible> {
for j in jobs.iter() {
if j.pre_own_dsize != 0 {
heme_walk::bank_dec_one(bank, j.pre_own_dsize);
}
}
Ok(())
}));
}

#[inline]
pub(crate) fn ensure_cached_dig(dig_mx: &Mutex<heme_walk::DigBank>, dig_id: u64, ws: &mut ParWorkerScratch) -> bool {
if ws.cached_dig_id0 == dig_id {
return false;
}
if ws.cached_dig_id1 == dig_id {
return true;
}
let snap: heme_walk::DirIgnore = rt::sure(dig_mx.with(|bank: &mut heme_walk::DigBank| -> Result<_, std::convert::Infallible> { Ok(bank.snapshot(dig_id)) }));
if !ws.cache_turn {
ws.cached_dig0 = snap;
ws.cached_dig_id0 = dig_id;
ws.cache_turn = true;
false
} else {
ws.cached_dig1 = snap;
ws.cached_dig_id1 = dig_id;
ws.cache_turn = false;
true
}
}

pub(crate) fn check_and_extend_anc(anc_mx: &Mutex<Vec<Vec<DevIno>>>, root_anc: &[DevIno], anc_id: u32, cid: DevIno, want_child: bool) -> (bool, u32) {
if anc_id == 0 {
if anc_contains(root_anc, cid) {
return (true, 0);
}
if !want_child {
return (false, 0);
}
let id: u32 = rt::sure(anc_mx.with(|tbl: &mut Vec<Vec<DevIno>>| -> Result<_, std::convert::Infallible> {
let mut next: Vec<DevIno> = Vec::with_capacity(root_anc.len() + 1);
for &a in root_anc.iter() {
next.push(a);
}
next.push(cid);
tbl.push(next);
Ok(tbl.len() as u64 as u32)
}));
return (false, id);
}
let idx: u64 = anc_id as u64 - 1;
rt::sure(anc_mx.with(|tbl: &mut Vec<Vec<DevIno>>| -> Result<_, std::convert::Infallible> {
if anc_contains(&tbl[idx as usize], cid) {
return Ok((true, 0));
}
if !want_child {
return Ok((false, 0));
}
let mut next: Vec<DevIno> = Vec::with_capacity(tbl[idx as usize].len() + 1);
for &a in tbl[idx as usize].iter() {
next.push(a);
}
next.push(cid);
tbl.push(next);
Ok((false, tbl.len() as u64 as u32))
}))
}

/// The opened `dir`'s own `(dev, ino)` checked against its strict ancestors: a directory swapped
/// for a symlink to an ancestor between the pre-open `fstatat` and the `openat` is caught here,
/// because this reads the descriptor actually opened. Returns `.None` on a cycle (or a failed
/// `fstatat`, failing closed), else the ancestor-chain id naming this directory, reusing
/// `cur_anc_id` when its chain already ends in the opened identity.
pub(crate) fn opened_dir_ancestor(anc_mx: &Mutex<Vec<Vec<DevIno>>>, root_anc: &[DevIno], cur_anc_id: u32, parent_anc_id: u32, dir: &DirFd) -> Option<u32> {
let self_id: DevIno = match dir_self_dev_ino(dir) {
Some(id) => id,
None => return None,
};
let strict_ok: bool = if parent_anc_id == 0 {
anc_may_descend(true, self_id, root_anc)
} else {
rt::sure(anc_mx.with(|tbl: &mut Vec<Vec<DevIno>>| -> Result<_, std::convert::Infallible> { Ok(anc_may_descend(true, self_id, &tbl[(parent_anc_id as u64 - 1) as usize])) }))
};
if !strict_ok {
return None;
}
if cur_anc_id != 0 {
let reuse: bool = rt::sure(anc_mx.with(|tbl: &mut Vec<Vec<DevIno>>| -> Result<_, std::convert::Infallible> {
let chain = &tbl[(cur_anc_id as u64 - 1) as usize];
Ok(!chain.is_empty() && chain[chain.len() - 1].dev == self_id.dev && chain[chain.len() - 1].ino == self_id.ino)
}));
if reuse {
return Some(cur_anc_id);
}
}
let next_id: u32 = rt::sure(anc_mx.with(|tbl: &mut Vec<Vec<DevIno>>| -> Result<_, std::convert::Infallible> {
let mut next: Vec<DevIno> = if parent_anc_id == 0 {
Vec::with_capacity(root_anc.len() + 1)
} else {
Vec::with_capacity(tbl[(parent_anc_id as u64 - 1) as usize].len() + 1)
};
if parent_anc_id == 0 {
for &a in root_anc.iter() {
next.push(a);
}
} else {
for &a in tbl[(parent_anc_id as u64 - 1) as usize].iter() {
next.push(a);
}
}
next.push(self_id);
tbl.push(next);
Ok(tbl.len() as u64 as u32)
}));
Some(next_id)
}

pub(crate) fn empty_entry_in_dir(dir: &DirFd, leaf: &[u8], kind: FileKind, follow: bool, buf: &mut Bytes) -> Result<bool, Errno> {
if matches!(kind, FileKind::Dir) {
let sub: DirFd = if follow {
dir.open_dir_at_bytes(leaf)?
} else {
dir.open_dir_at_nofollow_bytes(leaf)?
};
let mut sub_scope = Scoped::new(sub, rt::DirFd::close_quiet);
let sub = &mut *sub_scope;
if (buf.len() as u64) < EMPTY_DIR_CHUNK {
*buf = vec![0; EMPTY_DIR_CHUNK as usize];
}
let mut cur: DirCursor = rt::DirCursor::new();
Ok(matches!(cur.next(sub, buf, EMPTY_DIR_CHUNK)?, None))
} else if matches!(kind, FileKind::File) {
let flags: i32 = if follow {
0
} else {
rt::os::AT_SYMLINK_NOFOLLOW
};
Ok(rt::sys::stat_meta(dir.fstatat_bytes(leaf, flags)?).len == 0)
} else {
Ok(false)
}
}

pub(crate) fn write_par_out(po: &mut ParOut, view: &[u8]) -> bool {
match po.mode {
OutMode::Capture => {
rt::push_bytes(&mut po.captured, view);
true
},
OutMode::Stdout => match 'try_16: {
let ok: bool = match rt::sys::stdio::write_out_or_broken_pipe(view) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
if !ok {
po.epipe = true;
}
Ok(ok)
} { Ok(v) => v, Err(IoError { kind, path }) => {
po.io_err = Some((IoError { kind, path }).with_path("<stdout>"));
false
}, },
}
}

/// Hands this worker's buffer to the shared writer, counting the records it held; `false` once the
/// writer saw `EPIPE` or a write error, which stops the run.
pub(crate) fn flush_par_buf(wb: &mut ParWorkerBuf, out_mx: &Mutex<ParOut>, stop: &Atomic<u32>) -> bool {
if !sink_has_pending(&wb.sink) && wb.sink.count == 0 {
return true;
}
let cnt: u64 = wb.sink.count;
wb.sink.count = 0;
let bview = &wb.sink.buf[..];
let sview: &[u8] = if wb.sink.stage_len > 0 {
&wb.sink.stage[..wb.sink.stage_len as usize]
} else {
&b""[..]
};
let keep_going: bool = rt::sure(out_mx.with(|po: &mut ParOut| -> Result<_, std::convert::Infallible> {
if cnt > 0 {
po.found = true;
po.count += cnt;
}
if po.epipe || matches!(po.io_err, Some(_)) {
return Ok(false);
}
let mut ok: bool = true;
if !bview.is_empty() {
ok = write_par_out(po, bview);
}
if ok && !sview.is_empty() {
ok = write_par_out(po, sview);
}
Ok(ok)
}));
wb.sink.buf.clear();
wb.sink.stage_len = 0;
if !keep_going {
stop.store(1, rt::sync::Ordering::Release);
}
keep_going
}

impl ParWorkerBuf {
/// Appends one formatted record for this worker and publishes it when quiet, the shared result cap
/// or a full buffer says so. An uncapped search (the common case) takes no lock per result at all:
/// the worker formats into its own 64 KiB buffer and the shared writer only sees it when the buffer
/// fills or the worker exits. A capped one reserves its ticket here, under the same mutex that owns
/// the writer, before the record is formatted: exactly `--max-results` records are ever produced,
/// whichever workers get there first, and the worker that draws the last ticket ends the walk.
#[inline]
pub fn emit(&mut self, prefix: &[u8], body: &[u8], lo: u64, hi: u64, dir: bool, out_mx: &Mutex<ParOut>, stop: &Atomic<u32>) {
// A quiet worker (or one already stopped) has nothing left to print, so it draws no ticket.
if self.sink.stop {
return;
}
if !self.sink.shared {
self.sink.record(prefix, body, lo, hi, dir);
if self.sink.due() {
let _ = flush_par_buf(self, out_mx, stop);
}
return;
}
let (took, last): (bool, bool) = rt::sure(out_mx.with(|po: &mut ParOut| -> Result<_, std::convert::Infallible> {
if po.limit == 0 {
return Ok((true, false));
}
if po.remaining == 0 {
return Ok((false, false));
}
po.remaining -= 1;
Ok((true, po.remaining == 0))
}));
if !took {
stop.store(1, rt::sync::Ordering::Release);
return;
}
self.sink.record(prefix, body, lo, hi, dir);
if last {
stop.store(1, rt::sync::Ordering::Release);
let _ = flush_par_buf(self, out_mx, stop);
return;
}
if self.sink.stop {
stop.store(1, rt::sync::Ordering::Release);
let _ = flush_par_buf(self, out_mx, stop);
return;
}
if self.sink.due() {
let _ = flush_par_buf(self, out_mx, stop);
}
}
}

pub(crate) fn consider_file_root(opts: &Options, pat: &Pattern, want_mask: u16, cwd: &str, keep_cwd_pfx: bool, raw_root: &[u8], kind: FileKind, match_buf: &mut Bytes, abs_buf: &mut Bytes, wb: &mut ParWorkerBuf, out_mx: &Mutex<ParOut>, stop: &Atomic<u32>) {
if !root_depth_ok(opts) {
return;
}
let leaf = heme_walk::leaf_of_bytes(raw_root);
let gate: EntryGate = filter_entry(want_mask, kind, leaf, opts);
if matches!(gate, EntryGate::Drop) {
return;
}
let flavor: PathFlavor = rt::path::host_flavor();
let is_dir: bool = matches!(kind, FileKind::Dir);
// The record's bytes and the text `-p` matches, decided before any probe.
let mut owned: Bytes = Bytes::new();
let mut body = raw_root;
if opts.absolute {
owned = resolve_abs_bytes_in(flavor, cwd, raw_root);
body = &owned;
} else if !(keep_cwd_pfx || !has_dotslash(raw_root)) {
body = strip_cwd_display(raw_root);
}
let mut span: Span = Span { lo: 0, hi: 0 };
if matches!(pat.reach, Reach::Path) && !pat.is_empty() {
fill_abs_subject_in(flavor, cwd, raw_root, abs_buf);
let subject = &*abs_buf;
match pattern_span_in(flavor, pat, subject, leaf, match_buf) {
Some(sp) => { span = span_in_printed(sp, subject.len() as u64, body); },
None => return,
}
} else {
match pattern_span_in(flavor, pat, body, leaf, match_buf) {
Some(sp) => { span = sp; },
None => return,
}
}
if let EntryGate::Probe(needs) = gate {
match probe_entry_path(raw_root, needs, kind, true, opts) {
ProbeOutcome::Pass => {},
ProbeOutcome::Reject => return,
ProbeOutcome::ReadErr => {
wb.diags.push(ParDiag::ReadErr(rt::text::from_utf8_lossy(raw_root)));
return;
},
}
}
ParWorkerBuf::emit(wb, b"", body, span.lo, span.hi, is_dir, out_mx, stop);
}

/// One entry inside an open directory: the one filter, then the pattern, then the probes it asked
/// for, then the one emitter. `-p` builds the absolute subject (`abs_prefix` + this entry's
/// relative path) in `path_buf` and the printed record in `disp_buf`; every other reach matches the
/// leaf, so no join is needed. `ws.dir_disp` already holds the printed directory. Returns whether
/// the entry passed every filter and the pattern, which is what `--prune` reads to decide whether a
/// matched directory may be entered (so a directory the pattern never selects is always entered).
pub(crate) fn consider_dir_entry(opts: &Options, pat: &Pattern, want_mask: u16, dir: &DirFd, base_dir_sep: &[u8], abs_prefix: &[u8], dir_rel: &[u8], leaf: &[u8], kind: FileKind, will_descend: bool, meta: heme_walk::BulkMeta, ws: &mut ParWorkerScratch, wb: &mut ParWorkerBuf, out_mx: &Mutex<ParOut>, stop: &Atomic<u32>) -> bool {
let gate: EntryGate = filter_entry(want_mask, kind, leaf, opts);
if matches!(gate, EntryGate::Drop) {
return false;
}
let flavor: PathFlavor = rt::path::host_flavor();
let is_dir: bool = matches!(kind, FileKind::Dir);
// A result at the top of a stripped relative root that begins with a dash keeps its "./" so
// the printed path never reads as a flag, exactly as fd's stripped_path does.
let dash_guard: bool = ws.dir_disp.is_empty() && !leaf.is_empty() && leaf[0] == b'-';
let mut prefix = &ws.dir_disp[..];
let mut body = leaf;
let mut span: Span = Span { lo: 0, hi: 0 };
if matches!(pat.reach, Reach::Path) && !pat.is_empty() {
// `fd -p` matches the absolute path: the root's prefix, resolved once at startup, plus this
// entry's relative path.
ws.path_buf.clear();
rt::push_bytes(&mut ws.path_buf, abs_prefix);
if !dir_rel.is_empty() {
rt::push_bytes(&mut ws.path_buf, dir_rel);
rt::push_byte(&mut ws.path_buf, sep_byte_in(flavor));
}
rt::push_bytes(&mut ws.path_buf, leaf);
ws.disp_buf.clear();
if dash_guard {
rt::push_bytes(&mut ws.disp_buf, "./".as_bytes());
}
rt::push_bytes(&mut ws.disp_buf, &ws.dir_disp);
rt::push_bytes(&mut ws.disp_buf, leaf);
match pattern_span_in(flavor, pat, &ws.path_buf, leaf, &mut ws.match_buf) {
Some(sp) => {
prefix = b"";
body = &ws.disp_buf;
// The subject and the record share their relative tail, so the span maps by that
// tail and a match inside the record's own root prefix stays visible.
span = span_in_printed(sp, ws.path_buf.len() as u64, body);
},
None => return false,
}
} else {
match pattern_span_in(flavor, pat, leaf, leaf, &mut ws.match_buf) {
Some(sp) => { span = sp; },
None => return false,
}
if dash_guard {
prefix = b"./";
}
}
if let EntryGate::Probe(needs) = gate {
match probe_entry_in_dir(dir, leaf, needs, kind, opts.follow, meta, opts, &mut ws.empty_buf) {
ProbeOutcome::Pass => {},
ProbeOutcome::Reject => return false,
ProbeOutcome::ReadErr => {
if !will_descend {
wb.diags.push(ParDiag::ReadErr(format_raw_child_path(base_dir_sep, dir_rel, leaf)));
}
return false;
},
}
}
ParWorkerBuf::emit(wb, prefix, body, span.lo, span.hi, is_dir, out_mx, stop);
true
}

pub(crate) fn filter_ignored_items(items: &[heme_walk::RawDirItem], names: &[u8], dir_rel: &[u8], excludes: &[heme_walk::Glob], excl: &ExcludeFilter, root_ig: &heme_walk::RootIgnore, cur_dig: &heme_walk::DirIgnore, show_hidden: bool, scratch: &mut heme_walk::EntryScratch, kept: &mut Vec<heme_walk::RawDirItem>) {
kept.clear();
let has_excl: bool = !excludes.is_empty();
let any_ig: bool = root_ig.has_any_rules() || cur_dig.has_rules();
for &it in items.iter() {
let off: u64 = it.off as u64;
let len: u64 = it.len as u64;
let leaf = &names[off as usize..(off + len) as usize];
let is_hidden: bool = (!leaf.is_empty() && leaf[0] == b'.') || it.hidden;
if is_hidden && !show_hidden && !any_ig {
continue;
}
let is_dir: bool = matches!(it.kind, FileKind::Dir);
if has_excl && dent_excl_matches(excl, excludes, dir_rel, leaf, is_dir, scratch) {
continue;
}
if any_ig {
scratch.reset();
let verdict: Option<bool> = root_ig.entry_verdict(cur_dig, dir_rel, leaf, if is_dir {
heme_walk::EntryKind::Dir
} else {
heme_walk::EntryKind::File
}, scratch);
if is_hidden && !show_hidden && !heme_walk::hidden_allowed(false, verdict) {
continue;
}
if matches!(verdict, Some(true)) {
continue;
}
}
kept.push(it);
}
}

pub(crate) fn emit_and_queue_slab_items(opts: &Options, pat: &Pattern, ext: &ExtFilter, want_mask: u16, use_kept: bool, files_pre_filtered: bool, dir: &DirFd, job: &heme_walk::DirJob, rmeta: &ParRoot, dir_rel: &[u8], child_dig_id: u64, anc_mx: &Mutex<Vec<Vec<DevIno>>>, ws: &mut ParWorkerScratch, wb: &mut ParWorkerBuf, out_mx: &Mutex<ParOut>, stop: &Atomic<u32>) {
let entry_depth: u64 = job.depth as u64 + 1;
let descend_depth_ok: bool = depth_lt(entry_depth, opts.max_depth);
let emit_depth_ok: bool = entry_depth >= opts.min_depth && depth_le(entry_depth, opts.max_depth);
if !emit_depth_ok && !descend_depth_ok {
return;
}
let drop_hidden: bool = !use_kept && !opts.hidden;
let fast_leaf: bool = opts.ignore_contain.is_empty() && !opts.one_file_system && !opts.follow && !opts.prune && !wants_bulk_meta(want_mask, opts) && !matches!(pat.reach, Reach::Path) && entry_depth < heme_walk::MAX_DEPTH && !wb.sink.shared && (wb.sink.plain || wb.sink.color_only);
if fast_leaf {
if stop.load(rt::sync::Ordering::Relaxed) != 0 {
return;
}
let names_v = &ws.names[..];
let n_items: u64 = if use_kept {
ws.kept_items.len() as u64
} else {
ws.items.len() as u64
};
let job_ticket: u32 = job.ticket;
let job_dev: u64 = job.known_dev;
if !emit_depth_ok {
for i in 0u64..n_items {
let it: heme_walk::RawDirItem = if use_kept {
ws.kept_items[i as usize]
} else {
ws.items[i as usize]
};
if !matches!(it.kind, FileKind::Dir) {
continue;
}
let off: u64 = it.off as u64;
let len: u64 = it.len as u64;
if drop_hidden && (it.hidden || (len > 0 && names_v[off as usize] == b'.')) {
continue;
}
ws.child_jobs.push(heme_walk::DirJob::child(job, job_ticket, 0, &names_v[off as usize..(off + len) as usize], job_dev, child_dig_id, false));
}
return;
}
fill_dir_disp(&rmeta.shown_prefix, dir_rel, &mut ws.dir_disp);
let disp_v = &ws.dir_disp[..];
let mut idx: u64 = 0;
let mut need_big: u64 = 0;
while idx < n_items {
if (wb.sink.due() || need_big > 0) && sink_has_pending(&wb.sink) && !flush_par_buf(wb, out_mx, stop) {
break;
}
let batch_start: u64 = idx;
let bflags: SlabBatchFlags = SlabBatchFlags { drop_hidden, descend_ok: descend_depth_ok, files_pre_filtered };
let (next_idx, next_need, saw_dir) = if use_kept {
write_slab_batch(&ws.kept_items, names_v, idx, disp_v, bflags, want_mask, ext, pat, &mut wb.sink, need_big)
} else {
write_slab_batch(&ws.items, names_v, idx, disp_v, bflags, want_mask, ext, pat, &mut wb.sink, need_big)
};
if saw_dir {
for k in batch_start..next_idx {
let it: heme_walk::RawDirItem = if use_kept {
ws.kept_items[k as usize]
} else {
ws.items[k as usize]
};
if !matches!(it.kind, FileKind::Dir) {
continue;
}
let off: u64 = it.off as u64;
let len: u64 = it.len as u64;
if drop_hidden && (it.hidden || (len > 0 && names_v[off as usize] == b'.')) {
continue;
}
ws.child_jobs.push(heme_walk::DirJob::child(job, job_ticket, 0, &names_v[off as usize..(off + len) as usize], job_dev, child_dig_id, false));
}
}
idx = next_idx;
need_big = next_need;
}
if wb.sink.due() {
let _ = flush_par_buf(wb, out_mx, stop);
}
return;
}
fill_dir_disp(&rmeta.shown_prefix, dir_rel, &mut ws.dir_disp);
// `--one-file-system` compares every child directory with this one's own `st_dev`; without
// the flag nothing is stat'ed, so the ordinary walk stays `lstat`-free.
let parent_dev: Option<u64> = if opts.one_file_system {
dir_dev_of(dir)
} else {
None
};
let n_kept: u64 = if use_kept {
ws.kept_items.len() as u64
} else {
ws.items.len() as u64
};
let names = std::mem::take(&mut ws.names);
for i in 0..n_kept {
if stop.load(rt::sync::Ordering::Relaxed) != 0 {
break;
}
let it: heme_walk::RawDirItem = if use_kept {
ws.kept_items[i as usize]
} else {
ws.items[i as usize]
};
let off: u64 = it.off as u64;
let len: u64 = it.len as u64;
if drop_hidden && (it.hidden || (len > 0 && names[off as usize] == b'.')) {
continue;
}
let is_dir: bool = matches!(it.kind, FileKind::Dir);
if is_dir && !opts.ignore_contain.is_empty() {
let leaf_c = &names[off as usize..(off + len) as usize];
if child_contains(dir, leaf_c, &opts.ignore_contain) {
continue;
}
}
let mut child_anc_id: u32 = job.ticket;
if opts.follow && is_dir {
if let Some(cid) = child_target_dev_ino(dir, &names, off, len, &mut ws.st) {
let want_child_anc: bool = descend_depth_ok && entry_depth < heme_walk::MAX_DEPTH;
let (is_cyc, next_anc) = check_and_extend_anc(anc_mx, &rmeta.root_anc, job.ticket, cid, want_child_anc);
if is_cyc {
wb.diags.push(ParDiag::Loop(format_raw_child_path(&rmeta.base_dir_sep, dir_rel, &names[off as usize..(off + len) as usize])));
continue;
}
child_anc_id = next_anc;
}
}
let mut will_descend: bool = false;
if is_dir && descend_depth_ok {
let leaf_d = &names[off as usize..(off + len) as usize];
if entry_depth < heme_walk::MAX_DEPTH {
will_descend = true;
} else {
wb.diags.push(ParDiag::DepthCap(format_raw_child_path(&rmeta.base_dir_sep, dir_rel, leaf_d)));
}
}
let mut emitted: bool = false;
if emit_depth_ok {
let leaf_e = &names[off as usize..(off + len) as usize];
emitted = consider_dir_entry(opts, pat, want_mask, dir, &rmeta.base_dir_sep, &rmeta.abs_prefix, dir_rel, leaf_e, it.kind, will_descend, it.meta, ws, wb, out_mx, stop);
}
if will_descend && !(opts.prune && emitted) {
let crosses: bool = match parent_dev {
Some(pd) => child_crosses_mount(dir, &names, off, len, opts.follow, pd),
None => false,
};
if !crosses {
let leaf_j = &names[off as usize..(off + len) as usize];
ws.child_jobs.push(heme_walk::DirJob::child(job, child_anc_id, 0, leaf_j, job.known_dev, child_dig_id, false));
}
}
}
ws.names = names;
}

pub(crate) fn drain_linux_par_chunk(dir: &DirFd, filled: u64, job: &heme_walk::DirJob, dir_rel: &[u8], cfg: DentBatchCfg, scfg: &DentStatCfg, ext: &ExtFilter, excl: &ExcludeFilter, excludes: &[heme_walk::Glob], pat: &Pattern, root_ig: &heme_walk::RootIgnore, cur_dig: &heme_walk::DirIgnore, ws: &mut ParWorkerScratch, wb: &mut ParWorkerBuf, out_mx: &Mutex<ParOut>, stop: &Atomic<u32>) -> bool {
let mut at: u64 = 0;
let mut need_big: u64 = 0;
let mut ok: bool = true;
ws.dir_spans.clear();
let dent_v = &ws.dent_buf[..filled as usize];
let disp_v = &ws.dir_disp[..];
while at < filled {
if (wb.sink.due() || need_big > 0) && sink_has_pending(&wb.sink) && !flush_par_buf(wb, out_mx, stop) {
break;
}
let (next_at, next_need, batch_ok) = write_linux_dent_batch(dir, &ws.dent_buf, dent_v, at, filled, disp_v, dir_rel, cfg, scfg, ext, excl, excludes, pat, root_ig, cur_dig, &mut ws.abs_buf, &mut ws.ig_scratch, &mut ws.st, &mut wb.sink, &mut ws.dir_spans, need_big);
at = next_at;
need_big = next_need;
if !batch_ok {
ok = false;
break;
}
}
if ok && stop.load(rt::sync::Ordering::Relaxed) == 0 {
let jt: u32 = job.ticket;
let jd: u64 = job.known_dev;
for i in 0u64..ws.dir_spans.len() as u64 {
let sp: u64 = ws.dir_spans[i as usize];
let off: u64 = sp >> 32u64;
let len: u64 = sp & 0xffff_ffff;
ws.child_jobs.push(heme_walk::DirJob::child(job, jt, 0, &dent_v[off as usize..(off + len) as usize], jd, 0, false));
}
if wb.sink.due() {
let _ = flush_par_buf(wb, out_mx, stop);
}
}
ok
}

/// Fast zero-slab streaming `DirCursor` pass used when `opts.no_ignore` (`-I` / `-u`) and
/// `!sort_entries`: streams directly from kernel `dent_buf` into `wb.out` and `ws.child_jobs`.
pub(crate) fn scan_open_dir_fast_no_ignore(opts: &Options, pat: &Pattern, ext: &ExtFilter, excl: &ExcludeFilter, want_mask: u16, dir: &DirFd, job: &heme_walk::DirJob, rmeta: &ParRoot, anc_mx: &Mutex<Vec<Vec<DevIno>>>, ws: &mut ParWorkerScratch, wb: &mut ParWorkerBuf, out_mx: &Mutex<ParOut>, stop: &Atomic<u32>) {
ws.child_jobs.clear();
let flen: u64 = job.full_len();
let ro: u64 = job.rel_off as u64;
let dir_rel: &[u8] = if flen > ro {
&job.path_cstr[ro as usize..flen as usize]
} else {
&b""[..]
};
let entry_depth: u64 = job.depth as u64 + 1;
let descend_depth_ok: bool = depth_lt(entry_depth, opts.max_depth);
let emit_depth_ok: bool = entry_depth >= opts.min_depth && depth_le(entry_depth, opts.max_depth);
let has_excl: bool = !opts.excludes.is_empty();
let lcfg_opt: Option<(DentBatchCfg, DentStatCfg)> = try_linux_cfg(opts, want_mask, pat, &wb.sink, entry_depth, emit_depth_ok, descend_depth_ok, true, &rmeta.abs_prefix, dir_rel, &mut ws.abs_buf);
if matches!(lcfg_opt, None) || (match &lcfg_opt {
Some((c, _)) => c.emit_ok,
None => false,
}) {
fill_dir_disp(&rmeta.shown_prefix, dir_rel, &mut ws.dir_disp);
}
let fast_leaf: bool = !has_excl && opts.ignore_contain.is_empty() && !opts.one_file_system && !opts.follow && !opts.prune && !wants_bulk_meta(want_mask, opts) && !matches!(pat.reach, Reach::Path) && (wb.sink.plain || wb.sink.color_only) && !wb.sink.shared && entry_depth < heme_walk::MAX_DEPTH;
let parent_dev: Option<u64> = if matches!(lcfg_opt, None) && opts.one_file_system {
dir_dev_of(dir)
} else {
None
};
let show_hidden: bool = opts.hidden;
let mut cur: DirCursor = rt::DirCursor::new();
let mut dent = if lcfg_opt.is_none() { std::mem::take(&mut ws.dent_buf) } else { Bytes::new() };
let list_ok: bool = match 'try_24: {
if let Some((cfg, scfg)) = &lcfg_opt {
let empty_dig: heme_walk::DirIgnore = heme_walk::DirIgnore::root(false);
let excl_v = &opts.excludes[..];
while match cur.read_chunk(dir, &mut ws.dent_buf, PAR_DENT_CHUNK) { Ok(v) => v, Err(e) => break 'try_24 Err(e) } {
if stop.load(rt::sync::Ordering::Relaxed) != 0 {
break;
}
if !drain_linux_par_chunk(dir, cur.chunk_bytes(), job, dir_rel, *cfg, scfg, ext, excl, excl_v, pat, &rmeta.root_ig, &empty_dig, ws, wb, out_mx, stop) {
break 'try_24 Err(Errno { code: libc::EINVAL });
}
if stop.load(rt::sync::Ordering::Relaxed) != 0 {
break;
}
}
} else if fast_leaf {
let disp_v = &ws.dir_disp[..];
while match cur.read_chunk(dir, &mut dent, PAR_DENT_CHUNK) { Ok(v) => v, Err(e) => break 'try_24 Err(e) } {
if stop.load(rt::sync::Ordering::Relaxed) != 0 {
break;
}
let dent_v = &dent[..];
let mut pend: (bool, u64, u64, u16) = (false, 0, 0, 0);
let mut need_big: u64 = 0;
let mut done: bool = false;
ws.dir_spans.clear();
while !done {
if (wb.sink.due() || need_big > 0) && sink_has_pending(&wb.sink) && !flush_par_buf(wb, out_mx, stop) {
break;
}
let (d, nb, ok) = write_cursor_dent_batch(dir, &mut cur, &dent, dent_v, disp_v, show_hidden, emit_depth_ok, descend_depth_ok, want_mask, ext, pat, &mut ws.st, &mut wb.sink, &mut ws.dir_spans, &mut pend, need_big);
done = d;
need_big = nb;
if !ok {
break 'try_24 Err(Errno { code: libc::EINVAL });
}
}
for i in 0u64..ws.dir_spans.len() as u64 {
let sp: u64 = ws.dir_spans[i as usize];
let off: u64 = sp >> 32u64;
ws.child_jobs.push(heme_walk::DirJob::child(job, job.ticket, 0, &dent_v[off as usize..(off + (sp & 0xffff_ffff)) as usize], job.known_dev, 0, false));
}
if wb.sink.due() && !flush_par_buf(wb, out_mx, stop) {
break;
}
if stop.load(rt::sync::Ordering::Relaxed) != 0 {
break;
}
}
} else {
let shared_stop: bool = wb.sink.shared;
while match cur.read_chunk(dir, &mut dent, PAR_DENT_CHUNK) { Ok(v) => v, Err(e) => break 'try_24 Err(e) } {
let dent_v = &dent[..];
while let Some(ent) = match cur.next_in_chunk(&dent) { Ok(v) => v, Err(e) => break 'try_24 Err(e) } {
if shared_stop && stop.load(rt::sync::Ordering::Relaxed) != 0 {
break;
}
if !show_hidden && (ent.hidden || dent_v[ent.name_off as usize] == b'.') {
continue;
}
let mut kind: FileKind = heme_walk::resolve_dirent_kind(dir, &dent, ent, &mut ws.st);
if opts.follow && matches!(kind, FileKind::Symlink) {
let ok_f: bool = match 'try_31: {
match dir.fstatat_in(&dent, ent.name_off, ent.name_len, &mut ws.st, 0) { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if ok_f {
kind = rt::sys::stat_meta(ws.st).kind;
}
}
let is_dir: bool = matches!(kind, FileKind::Dir);
let leaf = &dent_v[ent.name_off as usize..(ent.name_off + ent.name_len) as usize];
if is_dir && !opts.ignore_contain.is_empty() {
if child_contains(dir, leaf, &opts.ignore_contain) {
continue;
}
}
if has_excl {
ws.ig_scratch.reset();
if matches!(heme_walk::exclude_verdict_entry(&opts.excludes, dir_rel, leaf, if is_dir {
heme_walk::EntryKind::Dir
} else {
heme_walk::EntryKind::File
}, &mut ws.ig_scratch), Some(true)) {
continue;
}
}
let mut child_anc_id: u32 = job.ticket;
if opts.follow && is_dir {
if let Some(cid) = child_target_dev_ino(dir, &dent, ent.name_off, ent.name_len, &mut ws.st) {
let want_child_anc: bool = descend_depth_ok && entry_depth < heme_walk::MAX_DEPTH;
let (is_cyc, next_anc) = check_and_extend_anc(anc_mx, &rmeta.root_anc, job.ticket, cid, want_child_anc);
if is_cyc {
wb.diags.push(ParDiag::Loop(format_raw_child_path(&rmeta.base_dir_sep, dir_rel, leaf)));
continue;
}
child_anc_id = next_anc;
}
}
let mut will_descend: bool = false;
if is_dir && descend_depth_ok {
if entry_depth < heme_walk::MAX_DEPTH {
will_descend = true;
} else {
wb.diags.push(ParDiag::DepthCap(format_raw_child_path(&rmeta.base_dir_sep, dir_rel, leaf)));
}
}
let mut emitted: bool = false;
if emit_depth_ok {
emitted = consider_dir_entry(opts, pat, want_mask, dir, &rmeta.base_dir_sep, &rmeta.abs_prefix, dir_rel, leaf, kind, will_descend, heme_walk::BulkMeta::none(), ws, wb, out_mx, stop);
}
if will_descend && !(opts.prune && emitted) {
let crosses: bool = match parent_dev {
Some(pd) => child_crosses_mount(dir, &dent, ent.name_off, ent.name_len, opts.follow, pd),
None => false,
};
if !crosses {
ws.child_jobs.push(heme_walk::DirJob::child(job, child_anc_id, 0, leaf, job.known_dev, 0, false));
}
}
}
if stop.load(rt::sync::Ordering::Relaxed) != 0 {
break;
}
}
}
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if lcfg_opt.is_none() {
ws.dent_buf = dent;
}
if !list_ok {
ws.child_jobs.clear();
wb.diags.push(ParDiag::ReadErr(rt::text::from_utf8_lossy(&job.path_cstr[..flen as usize])));
}
shrink_par_scratch(ws);
}

pub(crate) fn extend_par_dig(opts: &Options, dir: &DirFd, disp_dir: &[u8], dir_rel: &[u8], dm: heme_walk::DirMeta, in_repo: bool, dig_id: u64, dig_mx: &Mutex<heme_walk::DigBank>, ws: &mut ParWorkerScratch, wb: &mut ParWorkerBuf) -> (heme_walk::DirIgnore, bool) {
let mut local_dig: heme_walk::DirIgnore = if dig_id == 0 {
heme_walk::DirIgnore::root(in_repo)
} else if ensure_cached_dig(dig_mx, dig_id, ws) {
ws.cached_dig1.clone_state()
} else {
ws.cached_dig0.clone_state()
};
let mut ig_errs: Vec<Str> = Vec::new();
let changed: bool = heme_walk::extend_dir_ignore_with_tool(&mut local_dig, dir, disp_dir, dir_rel, dm, ignore_policy(opts), heme_walk::ToolIgnore::FdIgnore, &mut ig_errs);
drain_str_diags(&mut ig_errs, &mut wb.diags);
(local_dig, changed)
}

/// Scans open non-root directory `dir` (`job.depth >= 1`) with full ignore-stack or sorted support.
pub(crate) fn scan_open_subdir(opts: &Options, pat: &Pattern, ext: &ExtFilter, excl: &ExcludeFilter, want_mask: u16, sort_entries: bool, dir: &DirFd, job: &mut heme_walk::DirJob, rmeta: &ParRoot, dig_mx: &Mutex<heme_walk::DigBank>, anc_mx: &Mutex<Vec<Vec<DevIno>>>, ws: &mut ParWorkerScratch, wb: &mut ParWorkerBuf, out_mx: &Mutex<ParOut>, stop: &Atomic<u32>) {
if opts.follow {
match opened_dir_ancestor(anc_mx, &rmeta.root_anc, job.ticket, job.parent_ticket, dir) {
Some(id) => {
job.ticket = id;
},
None => {
heme_walk::release_dig(dig_mx, job.pre_own_dsize);
ws.child_jobs.clear();
return;
},
}
}
// A custom ignore file can drop a rule per directory, so it keeps the full slab scan below
// even under `-I`; only a run with no custom rules may take the no-ignore fast path.
if opts.no_ignore && !sort_entries && opts.custom_ignores.is_empty() {
scan_open_dir_fast_no_ignore(opts, pat, ext, excl, want_mask, dir, job, rmeta, anc_mx, ws, wb, out_mx, stop);
return;
}
ws.child_jobs.clear();
let flen: u64 = job.full_len();
let ro: u64 = job.rel_off as u64;
let disp_dir = &job.path_cstr[..flen as usize];
let dir_rel: &[u8] = if flen > ro {
&job.path_cstr[ro as usize..flen as usize]
} else {
&b""[..]
};
let entry_depth: u64 = job.depth as u64 + 1;
let emit_depth_ok: bool = entry_depth >= opts.min_depth && depth_le(entry_depth, opts.max_depth);
let drop_files: bool = !emit_depth_ok || (want_mask != 0 && (want_mask & (WANT_FILE | WANT_EXEC | WANT_EMPTY)) == 0);
let can_pre_pat: bool = !pat.is_empty() && !matches!(pat.reach, Reach::Path) && !wb.sink.color_only;
let files_pre_filtered: bool = drop_files || ext.active || can_pre_pat;
let lcfg: heme_walk::RawListConfig = heme_walk::RawListConfig {
scan_ignore_dots: !opts.no_ignore,
sort_entries,
// A custom `--ignore-file` can whitelist a dot-entry with `!`, so hidden entries are
// dropped here only when no custom rule could re-include them.
drop_hidden: opts.no_ignore && !opts.hidden && opts.custom_ignores.is_empty(),
nul_terminate: opts.follow || opts.one_file_system,
filter_files: files_pre_filtered,
follow: opts.follow,
want_meta: wants_bulk_meta(want_mask, opts),
files_and_dirs_only: false,
drop_hidden_dirs: false
};
let dig_id: u64 = job.pre_own_dsize;
let mut dm: heme_walk::DirMeta = heme_walk::DirMeta { local_git: None, has_gitignore: false, has_ignore: false, has_rgignore: false, has_fdignore: false };
let mut single_filled: u64 = 0;
let mut loaded_mode: u8 = 0;
let mut l_cfg: DentBatchCfg = DentBatchCfg { show_hidden: opts.hidden, descend_ok: false, emit_ok: false, has_ig: false, want_color: false, stat_flags: 0, p_mode: 0, p_folded: false, kinds: want_mask, p_tail_off: 0 };
let mut l_scfg: DentStatCfg = DentStatCfg { win: window_of(opts), size_min: 0, size_max: u64::MAX, owner: opts.owner };
if !sort_entries {
if let Some((cfg, scfg)) = try_linux_cfg(opts, want_mask, pat, &wb.sink, entry_depth, emit_depth_ok, depth_lt(entry_depth, opts.max_depth), true, &rmeta.abs_prefix, dir_rel, &mut ws.abs_buf) {
let (rok, status, filled1) = linux_read_dir_or_slab(dir, PAR_DENT_CHUNK, !opts.no_ignore, drop_files || !cfg.emit_ok, ext, can_pre_pat, pat, &mut ws.dent_buf, &mut ws.dent_eof, &mut dm, &mut ws.st, &mut ws.names, &mut ws.items);
if !rok {
heme_walk::release_dig(dig_mx, dig_id);
wb.diags.push(ParDiag::ReadErr(rt::text::from_utf8_lossy(disp_dir)));
shrink_par_scratch(ws);
return;
}
if status == 0 {
heme_walk::release_dig(dig_mx, dig_id);
return;
}
loaded_mode = status;
single_filled = filled1;
l_cfg = cfg;
l_scfg = scfg;
}
}
if loaded_mode == 0 {
let dm_res: Result<heme_walk::DirMeta, i32> = match 'try_32: {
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
}, &mut ws.dent_buf, &mut ws.names, &mut ws.items) { Ok(v) => v, Err(e) => break 'try_32 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
dm = match dm_res {
Ok(d) => d,
Err(_) => {
heme_walk::release_dig(dig_mx, dig_id);
wb.diags.push(ParDiag::ReadErr(rt::text::from_utf8_lossy(disp_dir)));
shrink_par_scratch(ws);
return;
},
};
}
let mut new_dig_opt: Option<heme_walk::DirIgnore> = None;
if loaded_mode == 1 || loaded_mode == 2 {
let root_has: bool = rmeta.root_ig.has_any_rules();
let has_dir: bool = loaded_mode == 2;
if !has_dir {
l_cfg.descend_ok = false;
}
let excl_v = &opts.excludes[..];
let mut ok: bool = true;
let active: bool = (l_cfg.emit_ok || has_dir) && (has_dir || l_cfg.kinds != WANT_DIR);
if active && l_cfg.emit_ok {
fill_dir_disp(&rmeta.shown_prefix, dir_rel, &mut ws.dir_disp);
}
if !opts.no_ignore && (matches!(dm.local_git, Some(_)) || dm.has_gitignore || dm.has_ignore || dm.has_fdignore) {
let (local_dig, changed) = extend_par_dig(opts, dir, disp_dir, dir_rel, dm, rmeta.root_ig.in_repo, dig_id, dig_mx, ws, wb);
if active {
l_cfg.has_ig = root_has || local_dig.has_rules();
ok = drain_linux_par_chunk(dir, single_filled, job, dir_rel, l_cfg, &l_scfg, ext, excl, excl_v, pat, &rmeta.root_ig, &local_dig, ws, wb, out_mx, stop);
}
if changed {
new_dig_opt = Some(local_dig);
}
} else if active {
if opts.no_ignore || dig_id == 0 {
l_cfg.has_ig = root_has;
ok = drain_linux_par_chunk(dir, single_filled, job, dir_rel, l_cfg, &l_scfg, ext, excl, excl_v, pat, &rmeta.root_ig, &heme_walk::DirIgnore::root(!opts.no_ignore && rmeta.root_ig.in_repo), ws, wb, out_mx, stop);
} else {
let second = ensure_cached_dig(dig_mx, dig_id, ws);
let slot = if second { &mut ws.cached_dig1 } else { &mut ws.cached_dig0 };
let cur_dig: heme_walk::DirIgnore = std::mem::replace(slot, heme_walk::DirIgnore::root(false));
l_cfg.has_ig = root_has || cur_dig.has_rules();
ok = drain_linux_par_chunk(dir, single_filled, job, dir_rel, l_cfg, &l_scfg, ext, excl, excl_v, pat, &rmeta.root_ig, &cur_dig, ws, wb, out_mx, stop);
*(if second { &mut ws.cached_dig1 } else { &mut ws.cached_dig0 }) = cur_dig;
}
}
if !ok {
ws.child_jobs.clear();
wb.diags.push(ParDiag::ReadErr(rt::text::from_utf8_lossy(disp_dir)));
}
} else {
let base_rules: bool = !opts.excludes.is_empty() || rmeta.root_ig.has_any_rules();
let mut use_kept: bool = false;
if opts.no_ignore {
if base_rules {
use_kept = true;
filter_ignored_items(&ws.items, &ws.names, dir_rel, &opts.excludes, excl, &rmeta.root_ig, &heme_walk::DirIgnore::root(false), opts.hidden, &mut ws.ig_scratch, &mut ws.kept_items);
}
} else {
let has_local_ig: bool = matches!(dm.local_git, Some(_)) || dm.has_gitignore || dm.has_ignore || dm.has_fdignore;
if has_local_ig {
let (local_dig, changed) = extend_par_dig(opts, dir, disp_dir, dir_rel, dm, rmeta.root_ig.in_repo, dig_id, dig_mx, ws, wb);
if base_rules || local_dig.has_rules() {
use_kept = true;
filter_ignored_items(&ws.items, &ws.names, dir_rel, &opts.excludes, excl, &rmeta.root_ig, &local_dig, opts.hidden, &mut ws.ig_scratch, &mut ws.kept_items);
}
if changed {
new_dig_opt = Some(local_dig);
}
} else if dig_id == 0 {
if base_rules {
use_kept = true;
filter_ignored_items(&ws.items, &ws.names, dir_rel, &opts.excludes, excl, &rmeta.root_ig, &heme_walk::DirIgnore::root(rmeta.root_ig.in_repo), opts.hidden, &mut ws.ig_scratch, &mut ws.kept_items);
}
} else if ensure_cached_dig(dig_mx, dig_id, ws) {
if base_rules || ws.cached_dig1.has_rules() {
use_kept = true;
filter_ignored_items(&ws.items, &ws.names, dir_rel, &opts.excludes, excl, &rmeta.root_ig, &ws.cached_dig1, opts.hidden, &mut ws.ig_scratch, &mut ws.kept_items);
}
} else if base_rules || ws.cached_dig0.has_rules() {
use_kept = true;
filter_ignored_items(&ws.items, &ws.names, dir_rel, &opts.excludes, excl, &rmeta.root_ig, &ws.cached_dig0, opts.hidden, &mut ws.ig_scratch, &mut ws.kept_items);
}
}
emit_and_queue_slab_items(opts, pat, ext, want_mask, use_kept, files_pre_filtered, dir, job, rmeta, dir_rel, 0, anc_mx, ws, wb, out_mx, stop);
}
let n_children: u64 = ws.child_jobs.len() as u64;
let child_dig_id: u64 = match new_dig_opt {
Some(nd) => {
if n_children > 0 {
heme_walk::publish_and_release_dig(dig_mx, nd, n_children, dig_id)
} else {
heme_walk::release_dig(dig_mx, dig_id);
0
}
},
None => {
if dig_id != 0 {
if n_children == 0 {
heme_walk::release_dig(dig_mx, dig_id);
} else if n_children > 1 {
heme_walk::retain_dig(dig_mx, dig_id, n_children - 1);
}
}
dig_id
},
};
if child_dig_id != 0 {
for ci in 0..n_children {
ws.child_jobs[ci as usize].pre_own_dsize = child_dig_id;
}
}
shrink_par_scratch(ws);
}

pub(crate) fn open_active_dir(active: heme_walk::ActiveDirJob, pins: &DirPinPool, cwd: &str, follow: bool) -> (heme_walk::DirJob, Result<DirFd, i32>) {
let heme_walk::ActiveDirJob { job: job_in, parent_dir } = active;
let mut job: heme_walk::DirJob = job_in;
match parent_dir {
Some(pdir) => {
let loff: u64 = job.leaf_off as u64;
let nlen: u64 = job.leaf_len();
let res: Result<DirFd, i32> = match 'try_34: {
Ok(if follow {
Ok(match pdir.open_dir_at_in(&job.path_cstr, loff, nlen) { Ok(v) => v, Err(e) => break 'try_34 Err(e) })
} else {
Ok(match pdir.open_dir_at_nofollow_in(&job.path_cstr, loff, nlen) { Ok(v) => v, Err(e) => break 'try_34 Err(e) })
})
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
rt::DirFd::close_quiet(pdir);
match res {
Ok(dir) => {
heme_walk::detach_job_pin(&mut job, pins);
return (job, Ok(dir));
},
Err(code) => if code != libc::EMFILE {
heme_walk::detach_job_pin(&mut job, pins);
return (job, Err(code));
},
}
},
None => {},
}
if !follow {
if let Some(pin) = job.parent_pin {
job.parent_pin = None;
let loff: u64 = job.leaf_off as u64;
let nlen: u64 = job.leaf_len();
let res: Result<DirFd, i32> = match 'try_35: {
Ok(Ok(match pins.open_dir_at_nofollow_in(pin, &job.path_cstr, loff, nlen) { Ok(v) => v, Err(e) => break 'try_35 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
pins.release(pin);
match res {
Ok(dir) => return (job, Ok(dir)),
Err(code) => if code != libc::EMFILE {
return (job, Err(code));
},
}
}
} else {
heme_walk::detach_job_pin(&mut job, pins);
}
let flen: u64 = job.full_len();
let res: Result<DirFd, i32> = match 'try_36: {
Ok(Ok(match open_cstr_dir_fast(&job.path_cstr, flen, cwd, job.follow_self || follow) { Ok(v) => v, Err(e) => break 'try_36 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
(job, res)
}

/// Opens a NUL-terminated `DirJob.path_cstr` directly via `openat(AT_FDCWD, ...)` on POSIX when
/// safely below `PATH_MAX`, skipping `openat_slice_raw`'s 256-byte stack copy.
#[inline]
pub(crate) fn open_cstr_dir_fast(path_cstr: &Bytes, flen: u64, cwd: &str, follow: bool) -> Result<DirFd, Errno> {
let os: Os = target_os();
if !matches!(os, Os::Windows) && flen > 0 && flen < (if matches!(os, Os::Linux) {
3500
} else {
900
}) {
let at: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let end_37__: rt::Flow<std::convert::Infallible, _, std::convert::Infallible, std::convert::Infallible> = 'defer_37: {
if follow {
break 'defer_37 rt::Flow::Return(at.open_dir_at_in(path_cstr, 0, flen));
}
break 'defer_37 rt::Flow::Return(at.open_dir_at_nofollow_in(path_cstr, 0, flen));
};
let _ = rt::DirFd::into_raw(at);
match end_37__ {
rt::Flow::Return(v) => return v,
}
}
open_walk_dir_bytes(&path_cstr[..flen as usize], cwd, follow)
}

pub(crate) fn run_par_worker(opts: &Options, pat: &Pattern, ext: &ExtFilter, excl: &ExcludeFilter, want_mask: u16, pin_budget: u32, cwd: &str, roots: &[ParRoot], sh: &(Channel<heme_walk::DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, heme_walk::StealConfig), dig_mx: &Mutex<heme_walk::DigBank>, anc_mx: &Mutex<Vec<Vec<DevIno>>>, out_mx: &Mutex<ParOut>, stop: &Atomic<u32>, ws_in: ParWorkerScratch, wb_in: ParWorkerBuf) -> Vec<ParDiag> {
let eff_pin_budget: u32 = if opts.follow {
0
} else {
pin_budget
};
let mut w: heme_walk::StealWorker = heme_walk::StealWorker::new(eff_pin_budget);
let mut ws: ParWorkerScratch = ws_in;
let mut wb: ParWorkerBuf = wb_in;
let final_active: Option<heme_walk::ActiveDirJob> = {
let mut cur_active: Option<heme_walk::ActiveDirJob> = None;
loop {
if stop.load(rt::sync::Ordering::Relaxed) != 0 {
sh.0.close();
break cur_active;
}
let next_opt: Option<heme_walk::ActiveDirJob> = w.next_job(sh, cur_active, || {});
let active: heme_walk::ActiveDirJob = match next_opt {
Some(a) => a,
None => break None,
};
if stop.load(rt::sync::Ordering::Relaxed) != 0 {
sh.0.close();
break Some(active);
}
let (mut job, open_res) = open_active_dir(active, &w.pins, cwd, opts.follow);
match open_res {
Err(_) => {
heme_walk::release_dig(dig_mx, job.pre_own_dsize);
let flen: u64 = job.full_len();
wb.diags.push(ParDiag::ReadErr(rt::text::from_utf8_lossy(&job.path_cstr[..flen as usize])));
if heme_walk::StealWorker::finish_failed_dir(sh) {
break None;
}
{
cur_active = None;
continue;
};
},
Ok(dir) => {
let rmeta = &roots[job.known_dev as usize];
scan_open_subdir(opts, pat, ext, excl, want_mask, false, &dir, &mut job, rmeta, dig_mx, anc_mx, &mut ws, &mut wb, out_mx, stop);
if stop.load(rt::sync::Ordering::Relaxed) != 0 {
release_job_vec_digs(dig_mx, &ws.child_jobs);
ws.child_jobs.clear();
rt::DirFd::close_quiet(dir);
sh.0.close();
break None;
}
let (done, next_act) = w.dispatch_children(sh, job.depth, dir, &mut ws.child_jobs);
if done {
break next_act;
}
{
cur_active = next_act;
continue;
};
},
}
}
};
let _ = flush_par_buf(&mut wb, out_mx, stop);
// Whatever this worker did not open is dropped here: its own stack and active job may still hold
// ignore snapshots, so release them before the bank is torn down.
let leftover: Vec<heme_walk::DirJob> = heme_walk::StealWorker::close(w, final_active);
release_job_vec_digs(dig_mx, &leftover);
wb.diags
}

pub(crate) fn append_jobs_in_order(src: &mut Vec<heme_walk::DirJob>, dst: &mut Vec<heme_walk::DirJob>) {
let mut rev: Vec<heme_walk::DirJob> = Vec::new();
while !src.is_empty() {
match src.pop().ok_or(NotFound {}) {
Ok(cj) => rev.push(cj),
Err(NotFound {  }) => break,
}
}
while !rev.is_empty() {
match rev.pop().ok_or(NotFound {}) {
Ok(cj) => dst.push(cj),
Err(NotFound {  }) => break,
}
}
}

pub(crate) fn prepare_and_scan_root_dir(opts: &Options, pat: &Pattern, ext: &ExtFilter, excl: &ExcludeFilter, want_mask: u16, sort_entries: bool, cwd: &str, keep_cwd_pfx: bool, global_ignore: &Option<Str>, raw_root: &[u8], root_idx: u64, pre_fd: i32, anc_mx: &Mutex<Vec<Vec<DevIno>>>, par_roots: &mut Vec<ParRoot>, seeds: &mut Vec<heme_walk::DirJob>, ws: &mut ParWorkerScratch, wb: &mut ParWorkerBuf, out_mx: &Mutex<ParOut>, stop: &Atomic<u32>) {
let dir_res: Result<DirFd, i32> = if pre_fd >= 0 {
Ok(rt::DirFd::from_raw(pre_fd))
} else {
match 'try_41: {
Ok(Ok(match open_walk_dir_bytes(raw_root, cwd, true) { Ok(v) => v, Err(e) => break 'try_41 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), }
};
let root_dir: DirFd = match dir_res {
Ok(d) => d,
Err(_) => {
wb.diags.push(ParDiag::ReadErr(rt::text::from_utf8_lossy(raw_root)));
return;
},
};
let mut root_dir_scope = Scoped::new(root_dir, rt::DirFd::close_quiet);
let root_dir = &mut *root_dir_scope;
// `--ignore-contain`: a root holding the named entry is not searched at all, as fd's own
// directory filter refuses it before the root entry is emitted.
if !opts.ignore_contain.is_empty() && dir_contains(root_dir, &opts.ignore_contain) {
return;
}
// `-a` is what prints an absolute record; `-p` only matches one, so its search keeps the
// prefix the walk itself carries.
let print_cwd: &str = if opts.absolute {
cwd
} else {
""
};
let (base_dir_sep, shown_prefix) = shown_prefix_for(opts, raw_root, print_cwd, keep_cwd_pfx);
// `-p`'s subject prefix, resolved once for this root: the root against the current directory,
// then a separator, so every entry's subject is that prefix plus its relative path.
let abs_prefix: Bytes = if matches!(pat.reach, Reach::Path) {
let mut pre: Bytes = Bytes::with_capacity(raw_root.len() + cwd.len() + 2);
fill_abs_subject_in(rt::path::host_flavor(), cwd, raw_root, &mut pre);
ensure_trailing_slash_in(rt::path::host_flavor(), &pre)
} else {
Bytes::new()
};
let root_anc: Vec<DevIno> = if opts.follow {
match dir_self_dev_ino(root_dir) {
Some(id) => vec![id],
None => Vec::new(),
}
} else {
Vec::new()
};
let rjob: heme_walk::DirJob = make_bfd_root_job(raw_root, root_idx);
if opts.no_ignore && !sort_entries && opts.custom_ignores.is_empty() {
let rmeta_fast: ParRoot = ParRoot { base_dir_sep, shown_prefix, abs_prefix, root_ig: heme_walk::RootIgnore::empty(), root_anc };
scan_open_dir_fast_no_ignore(opts, pat, ext, excl, want_mask, root_dir, &rjob, &rmeta_fast, anc_mx, ws, wb, out_mx, stop);
par_roots.push(rmeta_fast);
append_jobs_in_order(&mut ws.child_jobs, seeds);
return;
}
let lcfg: heme_walk::RawListConfig = heme_walk::RawListConfig {
scan_ignore_dots: !opts.no_ignore,
sort_entries,
// A custom `--ignore-file` can whitelist a dot-entry with `!`, so hidden entries are
// dropped here only when no custom rule could re-include them.
drop_hidden: opts.no_ignore && !opts.hidden && opts.custom_ignores.is_empty(),
nul_terminate: opts.follow || opts.one_file_system,
follow: opts.follow,
want_meta: wants_bulk_meta(want_mask, opts),
files_and_dirs_only: false,
drop_hidden_dirs: false,
filter_files: false
};
let dm_res: Result<heme_walk::DirMeta, i32> = match 'try_42: {
Ok(Ok(match heme_walk::list_dir_raw(root_dir, lcfg, |_leaf| true, &mut ws.dent_buf, &mut ws.names, &mut ws.items) { Ok(v) => v, Err(e) => break 'try_42 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let dm: heme_walk::DirMeta = match dm_res {
Ok(d) => d,
Err(_) => {
wb.diags.push(ParDiag::ReadErr(rt::text::from_utf8_lossy(raw_root)));
return;
},
};
let root_ig: heme_walk::RootIgnore = if opts.no_ignore && opts.custom_ignores.is_empty() {
heme_walk::RootIgnore::empty()
} else {
let mut ig_errs: Vec<Str> = Vec::new();
let rig: heme_walk::RootIgnore = root_ignore_for(opts, raw_root, cwd, root_dir, dm, global_ignore, &mut ig_errs);
drain_str_diags(&mut ig_errs, &mut wb.diags);
rig
};
let rmeta: ParRoot = ParRoot { base_dir_sep, shown_prefix, abs_prefix, root_ig, root_anc };
let use_kept: bool = !opts.excludes.is_empty() || rmeta.root_ig.has_any_rules();
if use_kept {
let init_dig: heme_walk::DirIgnore = heme_walk::DirIgnore::root(rmeta.root_ig.in_repo);
filter_ignored_items(&ws.items, &ws.names, b"", &opts.excludes, excl, &rmeta.root_ig, &init_dig, opts.hidden, &mut ws.ig_scratch, &mut ws.kept_items);
}
ws.child_jobs.clear();
emit_and_queue_slab_items(opts, pat, ext, want_mask, use_kept, false, root_dir, &rjob, &rmeta, b"", 0, anc_mx, ws, wb, out_mx, stop);
par_roots.push(rmeta);
append_jobs_in_order(&mut ws.child_jobs, seeds);
shrink_par_scratch(ws);
}

/// Opens a queued job's directory. Queue jobs come from a scan, never from a stealing worker, so
/// they carry no parent pin: this is [[open_active_dir]]'s fallback with no pool to borrow.
pub(crate) fn open_job_dir(job: &heme_walk::DirJob, cwd: &str, follow: bool) -> Result<DirFd, i32> {
let flen: u64 = job.full_len();
match 'try_43: {
Ok(Ok(match open_cstr_dir_fast(&job.path_cstr, flen, cwd, job.follow_self || follow) { Ok(v) => v, Err(e) => break 'try_43 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), }
}

/// Opens one queued directory, scans it through the one scan/emit core, and pushes its child jobs
/// onto `dst`, deepest first (the scan's first child ends up on top, so `dst.pop()` visits `a -> z`);
/// a failed open is reported into `wb`. This is the one traversal step behind the depth-first queue
/// and the wrapper peel, so neither repeats open/scan/close.
pub(crate) fn open_and_scan(opts: &Options, pat: &Pattern, ext: &ExtFilter, excl: &ExcludeFilter, want_mask: u16, sort_entries: bool, cwd: &str, next_job: heme_walk::DirJob, par_roots: &[ParRoot], dig_mx: &Mutex<heme_walk::DigBank>, anc_mx: &Mutex<Vec<Vec<DevIno>>>, ws: &mut ParWorkerScratch, wb: &mut ParWorkerBuf, out_mx: &Mutex<ParOut>, stop: &Atomic<u32>, dst: &mut Vec<heme_walk::DirJob>) {
let open_res: Result<DirFd, i32> = open_job_dir(&next_job, cwd, opts.follow);
let mut job: heme_walk::DirJob = next_job;
match open_res {
Err(_) => {
heme_walk::release_dig(dig_mx, job.pre_own_dsize);
let flen: u64 = job.full_len();
wb.diags.push(ParDiag::ReadErr(rt::text::from_utf8_lossy(&job.path_cstr[..flen as usize])));
},
Ok(dir) => {
let rmeta = &par_roots[job.known_dev as usize];
scan_open_subdir(opts, pat, ext, excl, want_mask, sort_entries, &dir, &mut job, rmeta, dig_mx, anc_mx, ws, wb, out_mx, stop);
rt::DirFd::close_quiet(dir);
while !ws.child_jobs.is_empty() {
match ws.child_jobs.pop().ok_or(NotFound {}) {
Ok(cj) => dst.push(cj),
Err(NotFound {  }) => break,
}
}
},
}
}

pub(crate) fn par_search_run_fds(opts: &Options, pat: &Pattern, plan: heme_walk::FdPlan, mode: OutMode, pre_fds: &mut Vec<i32>) -> Result<ParRunOutcome, IoError> {
let end_45__ = 'defer_45: {
// `-a` prints, `-p` matches an absolute path, and Windows needs `cwd` to resolve relative
// paths past `MAX_PATH`; one resolution of `.` serves all three.
let cwd_own__;
let cwd: &str = if opts.absolute || matches!(opts.reach, Reach::Path) {
cwd_own__ = match rt::sys::fs::resolve(".") { Ok(v) => v, Err(e) => break 'defer_45 Err(e) };
&*cwd_own__
} else {
""
};
let want_mask: u16 = build_want_mask(&opts.wants);
let ext: ExtFilter = ExtFilter::new(&opts.exts, &opts.raw_exts);
let excl: ExcludeFilter = excl_filter_new(&opts.excludes);
let keep_cwd_pfx: bool = keeps_cwd_prefix(opts);
let global_ignore: Option<Str> = if reads_global_ignore(opts) {
heme_walk::resolve_global_ignore_env()
} else {
None
};
// `--max-results` no longer serializes the walk: the cap is one shared ticket counter in
// `ParOut`, so `-j 8 --max-results N` stays parallel while `-j 1` keeps its sorted order.
let eff_workers: u64 = if plan.workers <= 1 {
1
} else {
plan.workers
};
let sort_entries: bool = eff_workers == 1;
let out_mx: Mutex<ParOut> = rt::Mutex::new(ParOut { mode, captured: Bytes::new(), found: false, count: 0, limit: opts.max_results, remaining: opts.max_results, epipe: false, io_err: None });
let dig_mx: Mutex<heme_walk::DigBank> = rt::Mutex::new(heme_walk::DigBank::new());
let anc_mx: Mutex<Vec<Vec<DevIno>>> = rt::Mutex::new(Vec::new());
let stop: Atomic<u32> = rt::Atomic::<u32>::new(0);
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
let mut par_roots: Vec<ParRoot> = Vec::new();
let mut seeds: Vec<heme_walk::DirJob> = Vec::new();
let mut ws0: ParWorkerScratch = ParWorkerScratch::new();
let mut wb0: ParWorkerBuf = ParWorkerBuf::new(opts);
for ri in 0..raw_roots.len() as u64 {
if stop.load(rt::sync::Ordering::Relaxed) != 0 {
break;
}
let rv = &raw_roots[ri as usize];
let pfd: i32 = if ri < pre_fds.len() as u64 {
pre_fds[ri as usize]
} else {
-1
};
if pfd >= 0 {
pre_fds[ri as usize] = -1;
if opts.max_depth == Some(0) {
rt::DirFd::close_quiet(rt::DirFd::from_raw(pfd));
} else {
let r_idx: u64 = par_roots.len() as u64;
prepare_and_scan_root_dir(opts, pat, &ext, &excl, want_mask, sort_entries, cwd, keep_cwd_pfx, &global_ignore, rv, r_idx, pfd, &anc_mx, &mut par_roots, &mut seeds, &mut ws0, &mut wb0, &out_mx, &stop);
}
continue;
}
let st_res: Result<Stat, bool> = match 'try_49: {
Ok(Ok(match stat_walk_root_bytes(rv, cwd) { Ok(v) => v, Err(e) => break 'try_49 Err(e) }))
} { Ok(v) => v, Err(IoError { .. }) => Err(false), };
match st_res {
Err(_) => wb0.diags.push(ParDiag::ReadErr(rt::text::from_utf8_lossy(rv))),
Ok(st) => {
if matches!(st.kind, FileKind::Dir) {
if !(opts.max_depth == Some(0)) {
let r_idx: u64 = par_roots.len() as u64;
prepare_and_scan_root_dir(opts, pat, &ext, &excl, want_mask, sort_entries, cwd, keep_cwd_pfx, &global_ignore, rv, r_idx, -1, &anc_mx, &mut par_roots, &mut seeds, &mut ws0, &mut wb0, &out_mx, &stop);
}
} else if !matches!(st.kind, FileKind::Other) {
consider_file_root(opts, pat, want_mask, cwd, keep_cwd_pfx, rv, st.kind, &mut ws0.match_buf, &mut ws0.abs_buf, &mut wb0, &out_mx, &stop);
}
},
}
}
let roots_view = &par_roots[..];
let mut final_diags: Vec<ParDiag> = Vec::new();
if eff_workers == 1 {
let mut dfs_stack: Vec<heme_walk::DirJob> = Vec::new();
while !seeds.is_empty() {
match seeds.pop().ok_or(NotFound {}) {
Ok(sj) => dfs_stack.push(sj),
Err(NotFound {  }) => break,
}
}
while !dfs_stack.is_empty() && stop.load(rt::sync::Ordering::Relaxed) == 0 {
let next_job: heme_walk::DirJob = match dfs_stack.pop().ok_or(NotFound {}) {
Ok(j) => j,
Err(NotFound {  }) => break,
};
open_and_scan(opts, pat, &ext, &excl, want_mask, sort_entries, cwd, next_job, roots_view, &dig_mx, &anc_mx, &mut ws0, &mut wb0, &out_mx, &stop, &mut dfs_stack);
}
// An early stop leaves the rest of the depth-first stack queued; each job owns one count on
// the snapshot its parent published, so release them before the pool goes.
release_job_vec_digs(&dig_mx, &dfs_stack);
dfs_stack.clear();
let _ = flush_par_buf(&mut wb0, &out_mx, &stop);
drain_diags(&mut wb0.diags, &mut final_diags);
} else {
// Bounded breadth-first probe on Thread 0 before waking sibling workers: single-child
// wrapper chains peel unconditionally, and small trees finish without spawning threads or
// hitting futexes while larger trees expand a balanced frontier and immediately fan out.
if !opts.follow && !seeds.is_empty() && (seeds.len() as u64) < PAR_FANOUT_THRESHOLD && stop.load(rt::sync::Ordering::Relaxed) == 0 {
let mut q_front: Vec<heme_walk::DirJob> = seeds;
let mut q_back: Vec<heme_walk::DirJob> = Vec::new();
let mut probed: u64 = 0;
while stop.load(rt::sync::Ordering::Relaxed) == 0 {
let rem_n: u64 = q_front.len() as u64 + q_back.len() as u64;
if rem_n == 0 {
break;
}
if rem_n > 1 && (probed >= PAR_INLINE_DIR_BUDGET || rem_n >= PAR_FANOUT_THRESHOLD) {
break;
}
if q_front.is_empty() {
q_front = q_back;
q_back = Vec::new();
}
let next_job: heme_walk::DirJob = match q_front.pop().ok_or(NotFound {}) {
Ok(j) => j,
Err(NotFound {  }) => break,
};
open_and_scan(opts, pat, &ext, &excl, want_mask, false, cwd, next_job, roots_view, &dig_mx, &anc_mx, &mut ws0, &mut wb0, &out_mx, &stop, &mut q_back);
if rem_n > 1 {
probed += 1;
}
}
// Append remaining shallower q_front entries onto q_back in O(q_front.len()) so
// StealShared.new (which pops from the back) hands shallow subtrees to workers first
// without reallocating or copying a wide q_back frontier.
while !q_front.is_empty() {
match q_front.pop().ok_or(NotFound {}) {
Ok(fj) => q_back.push(fj),
Err(NotFound {  }) => break,
}
}
seeds = q_back;
}
if !seeds.is_empty() && stop.load(rt::sync::Ordering::Relaxed) == 0 {
drain_diags(&mut wb0.diags, &mut final_diags);
let sh = heme_walk::StealShared::new(&mut seeds, 0, eff_workers, 0);
rt::tasks::scope(|scope_54__| {
let rest_t: rt::tasks::Task<'_, Result<Vec<Vec<ParDiag>>, std::convert::Infallible>> = {
let anc_mx = &anc_mx;
let dig_mx = &dig_mx;
let excl = &excl;
let ext = &ext;
let out_mx = &out_mx;
let sh = &sh;
let stop = &stop;
scope_54__.fork(move || -> Result<_, std::convert::Infallible> { Ok(rt::tasks::run_workers::<Vec<ParDiag>>(eff_workers - 1, |_k| run_par_worker(opts, pat, ext, excl, want_mask, plan.pin_budget, cwd, roots_view, sh, dig_mx, anc_mx, out_mx, stop, ParWorkerScratch::new(), ParWorkerBuf::new(opts)))) })
};
let mut d0: Vec<ParDiag> = run_par_worker(opts, pat, &ext, &excl, want_mask, plan.pin_budget, cwd, roots_view, &sh, &dig_mx, &anc_mx, &out_mx, &stop, ws0, wb0);
drain_diags(&mut d0, &mut final_diags);
for wd_in in rt::sure(rest_t.join()) {
let mut wd: Vec<ParDiag> = wd_in;
drain_diags(&mut wd, &mut final_diags);
}
});
let (_final_tk, rem) = heme_walk::StealShared::finish(sh);
release_job_vec_digs(&dig_mx, &rem);
} else {
// The probe stopped on a cancel with seeds still queued (or finished empty); either way
// nothing may outlive the bank.
release_job_vec_digs(&dig_mx, &seeds);
seeds.clear();
let _ = flush_par_buf(&mut wb0, &out_mx, &stop);
drain_diags(&mut wb0.diags, &mut final_diags);
}
}
let _ = rt::Atomic::<u32>::into_inner(stop);
let dig_bank: heme_walk::DigBank = rt::Mutex::into_inner(dig_mx);
// Snapshots still owned when the run ends: `0` after a complete walk and after a cancel, since
// every abandoned queue is released above; a nonzero value is a leak.
let dig_live: u64 = heme_walk::DigBank::live_slots(&dig_bank);
let _anc_tbl: Vec<Vec<DevIno>> = rt::Mutex::into_inner(anc_mx);
let final_out: ParOut = rt::Mutex::into_inner(out_mx);
if let Some(err) = &final_out.io_err {
break 'defer_45 Err(err.clone());
}
Ok(ParRunOutcome { captured: final_out.captured, diags: final_diags, found: final_out.found, count: final_out.count, epipe: final_out.epipe, workers: eff_workers, dig_live })
};
close_raw_fds(pre_fds);
end_45__
}

pub(crate) fn par_search_run(opts: &Options, pat: &Pattern, plan: heme_walk::FdPlan, mode: OutMode) -> Result<ParRunOutcome, IoError> {
let mut empty: Vec<i32> = Vec::new();
par_search_run_fds(opts, pat, plan, mode, &mut empty)
}

pub(crate) fn par_search_capture(opts: &Options, pat: &Pattern, plan: heme_walk::FdPlan) -> Result<ParRunOutcome, IoError> {
par_search_run(opts, pat, plan, OutMode::Capture)
}
