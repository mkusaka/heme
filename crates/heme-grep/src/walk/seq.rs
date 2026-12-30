//! `apps/bgrep/walk/seq.blood`.
use crate::*;

/// Bundled per-walk file-matching configuration (avoids positional `bool` flag parameters).
#[derive(Clone, Copy, Debug)]
pub struct WalkFileCfg {
pub color: bool,
pub shape: Shape,
pub early_64k: bool,
pub sink_mode: SinkMode,
pub expect_reg: bool,
pub trust_short: bool,
pub allow_mmap: bool,
}

/// Bundled sequential walk flags.
#[derive(Clone, Copy, Debug)]
pub struct SeqCfg {
pub in_repo: bool,
pub color: bool,
pub sort_entries: bool,
pub sink_mode: SinkMode,
}

/// Outcome of `search_walked_in_dir`: either finished (`Done`) or deferred `Load.Huge` fd.
#[derive(Debug)]
pub enum WalkFileStep {
Done(Result<FileHit, i32>),
Huge { fd: Fd, size: u64, key: Option<FragmentKey>, existing_pos: u64 },
}

pub(crate) fn stream_64k_in_dir(dir: &DirFd, names: &Bytes, off: u64, len: u64, shown: &[u8], opts: &Options, engine: &Engine, fcfg: WalkFileCfg, scratch: &mut Bytes, out: &mut Bytes, ctx: &mut Ctx) -> Result<FileHit, i32> {
match 'try_1: {
let fd: Fd = match dir.open_file_at_in(names, off, len) { Ok(v) => v, Err(e) => break 'try_1 Err(rt::OneOf2::A(e)) };
let end_2__: rt::Flow<_, _, _, std::convert::Infallible> = 'defer_2: {
rt::Flow::Value({
if scratch.capacity() as u64 > READ_BLOCK {
*scratch = Bytes::with_capacity(READ_BLOCK as usize);
} else {
scratch.clear();
}
let paint: Paint = make_paint(shown, opts, fcfg.color, fcfg.shape);
let mut known_sz: u64 = 0;
if fcfg.allow_mmap && fcfg.expect_reg && cfg!(target_os = "linux") && opts.walk_mmap && !opts.binary && !opts.null_data && !opts.multiline && matches!(opts.fragments, None) && is_count_only(opts) && (matches!(opts.encoding, Encoding::Auto) || matches!(opts.encoding, Encoding::None)) && (match 'try_3: {
let _ = match fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }) {
if (scratch.capacity() as u64) < READ_BLOCK {
*scratch = Bytes::with_capacity(READ_BLOCK as usize);
}
let got: u64 = match rt::bytes::bytes_::read_from_fd(scratch, fd, READ_BLOCK) { Ok(v) => v, Err(e) => break 'defer_2 rt::Flow::Fail(rt::OneOf2::A(e)) };
let has_bom: bool = matches!(opts.encoding, Encoding::Auto) && !matches!(detect_bom(scratch), BomKind::None);
let has_nul: bool = !opts.text && got > 0 && find_nul_range(scratch, 0, got) < got;
if has_bom || has_nul {
scratch.clear();
let _ = match fd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_2 rt::Flow::Fail(rt::OneOf2::A(e)) };
} else if got == READ_BLOCK {
let cut: u64 = last_line_end(scratch, 0);
let early_hit: bool = cut > 0 && (match count_part(&scratch[..cut as usize], opts, engine, file_limit(opts)) { Ok(v) => v, Err(e) => break 'defer_2 rt::Flow::Fail(rt::OneOf2::A(e)) }) > 0;
if !early_hit {
known_sz = rt::os::regular_file_size(fd);
if known_sz >= HUGE && known_sz <= WALK_MMAP_MAX {
if let Some(hit) = match try_search_walked_huge_mapped(shown, opts, engine, fd, known_sz, scratch, out, ctx, &paint, fcfg.shape, fcfg.sink_mode) { Ok(v) => v, Err(e) => break 'defer_2 rt::Flow::Fail(e) } {
break 'defer_2 rt::Flow::Return(Ok(hit));
}
}
}
}
}
let late_size: u64 = if late_nul_named(opts, PathOrigin::Walked) {
rt::os::regular_file_size(fd)
} else {
0
};
Ok(Ok(match huge_search_serial(shown, opts, engine, scratch, out, ctx, &paint, fcfg.shape, fd, late_size, PathOrigin::Walked, READ_BLOCK, fcfg.sink_mode) { Ok(v) => v, Err(e) => break 'defer_2 rt::Flow::Fail(e) }))
})
};
rt::os::close_quiet(fd);
match end_2__ {
rt::Flow::Value(v) => v,
rt::Flow::Return(v) => return v,
rt::Flow::Fail(e) => Err(e),
}
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), }
}

/// Shared walked-file reader/matcher opening `names[off..off + len]` (NUL-terminated) directly via
/// `dir.open_file_at_in`. Handles `early_64k`, `Binary`, `Whole`, and `HugeBom` in one place.
#[derive(Debug)]
pub(crate) enum WalkLoaded {
Whole,
Step(WalkFileStep),
}

pub(crate) fn load_walked_in_dir(dir: &DirFd, names: &Bytes, off: u64, len: u64, shown: &[u8], opts: &Options, engine: &Engine, fcfg: WalkFileCfg, frag_bytes: &[u8], scratch: &mut Bytes, out: &mut Bytes, ctx: &mut Ctx, log: &mut FragmentLog) -> WalkLoaded {
let mut learn: bool = false;
let mut existing_pos: u64 = 0;
if let Some(c) = &opts.fragments {
match probe_fragments(c, frag_bytes, dir, names, off, len) {
FragmentProbe::Skip => return WalkLoaded::Step(WalkFileStep::Done(Ok(no_hit()))),
FragmentProbe::Search => {},
FragmentProbe::Learn(ep) => {
learn = true;
existing_pos = ep;
},
}
}
let mut key: Option<FragmentKey> = None;
let loaded: Load = if learn {
let fd = match dir.open_file_at_in(names, off, len) { Ok(v) => v, Err(Errno { code }) => return WalkLoaded::Step(WalkFileStep::Done(Err(code))), };
let mut policy = read_policy(opts);
policy.expect_reg = fcfg.expect_reg;
if let Some(c) = &opts.fragments {
if let Ok(st) = fd.fstat() {
key = fragment_key(c, st);
}
if let Some(k) = key {
policy.known_size = Some(k.size as u64);
}
}
read_lean_fd64(fd, scratch, policy, WALKED_WHOLE_MAX)
} else {
let mut policy = read_policy(opts);
policy.expect_reg = fcfg.expect_reg;
lean_read_in_dir(dir, names, off, len, scratch, policy, fcfg.trust_short && fcfg.expect_reg)
};
match loaded {
Load::Failed(code) => WalkLoaded::Step(WalkFileStep::Done(Err(code))),
Load::Binary { at, stream, peek_len } => {
let can_stream: bool = stream || at >= READ_BLOCK;
// No complete line within an unstripped BOM_PEEK before the NUL: skip reopening.
if !can_stream && !opts.binary && !matches!(opts.mode, Mode::FilesWithoutMatch) && (at < peek_len || line_begin(scratch, peek_len) == 0) {
if let Some(k) = key {
if let Some(c) = &opts.fragments {
learn_fragment_row(c, frag_bytes, log, k, existing_pos, scratch, true);
}
}
return WalkLoaded::Step(WalkFileStep::Done(Ok(no_hit())));
}
let late_nul: bool = at >= READ_BLOCK && late_nul_named(opts, PathOrigin::Walked);
let r: Result<FileHit, i32> = if late_nul {
stream_64k_in_dir(dir, names, off, len, shown, opts, engine, fcfg, scratch, out, ctx)
} else if opts.binary {
let peek_prefix: bool = has_binary_peek_prefix(opts, at, peek_len, scratch);
if (can_stream || peek_prefix) && !binary_scans_full(opts) {
stream_64k_in_dir(dir, names, off, len, shown, opts, engine, fcfg, scratch, out, ctx)
} else {
match 'try_4: {
let fd2: Fd = match dir.open_file_at_in(names, off, len) { Ok(v) => v, Err(e) => break 'try_4 Err(rt::OneOf2::A(e)) };
let _fd2_guard = Scoped::new(fd2, rt::os::close_quiet);
Ok(Ok(match search_binary_fd(shown, opts, engine, fcfg.color, fcfg.shape, at, fd2, scratch, out, ctx, fcfg.sink_mode) { Ok(v) => v, Err(e) => break 'try_4 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), }
}
} else if matches!(opts.mode, Mode::List) && opts.invert {
Ok(no_hit())
} else if matches!(opts.mode, Mode::FilesWithoutMatch) {
Ok(skipped_binary_hit(opts))
} else if can_stream {
stream_64k_in_dir(dir, names, off, len, shown, opts, engine, fcfg, scratch, out, ctx)
} else if reports_walked_binary_prefix(opts, at, peek_len) {
match 'try_5: {
let fd2: Fd = match dir.open_file_at_in(names, off, len) { Ok(v) => v, Err(e) => break 'try_5 Err(rt::OneOf2::A(e)) };
let _fd2_guard = Scoped::new(fd2, rt::os::close_quiet);
Ok(Ok(match search_walked_binary_prefix_fd(shown, opts, engine, fcfg.color, fcfg.shape, at, peek_len, fd2, scratch, out, ctx, fcfg.sink_mode) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), }
} else {
Ok(no_hit())
};
WalkLoaded::Step(WalkFileStep::Done(r))
},
Load::Whole => {
if let Some(k) = key {
if let Some(c) = &opts.fragments {
learn_fragment_row(c, frag_bytes, log, k, existing_pos, scratch, false);
}
}
WalkLoaded::Whole
},
Load::Huge { fd: hfd, size } => WalkLoaded::Step(WalkFileStep::Huge { fd: hfd, size, key, existing_pos }),
Load::HugeBom { fd: bfd, size, tc } => {
let _bfd_guard = Scoped::new(bfd, rt::os::close_quiet);
let paint: Paint = make_paint(shown, opts, fcfg.color, fcfg.shape);
let r: Result<FileHit, i32> = match 'try_6: {
Ok(Ok(match search_huge_bom(shown, opts, engine, tc, bfd, size, PathOrigin::Walked, scratch, out, ctx, &paint, fcfg.shape, fcfg.sink_mode) { Ok(v) => v, Err(e) => break 'try_6 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), };
WalkLoaded::Step(WalkFileStep::Done(r))
},
}
}

pub(crate) fn finish_walked_huge(shown: &[u8], opts: &Options, engine: &Engine, fcfg: WalkFileCfg, frag_bytes: &[u8], hfd: Fd, size: u64, key: Option<FragmentKey>, existing_pos: u64, scratch: &mut Bytes, out: &mut Bytes, ctx: &mut Ctx, log: &mut FragmentLog) -> Result<FileHit, i32> {
let _hfd_guard = Scoped::new(hfd, rt::os::close_quiet);
let paint: Paint = make_paint(shown, opts, fcfg.color, fcfg.shape);
let mut acc: FragmentAccum = if matches!(key, Some(_)) {
if let Some(c) = &opts.fragments {
FragmentAccum::begin(c, frag_bytes, existing_pos)
} else {
FragmentAccum { active: false, valid: 0, need_mask: 0, bits: [0u32; 8] }
}
} else {
FragmentAccum { active: false, valid: 0, need_mask: 0, bits: [0u32; 8] }
};
match 'try_7: {
let mapped: Option<FileHit> = if fcfg.allow_mmap && matches!(key, None) {
match try_search_walked_huge_mapped(shown, opts, engine, hfd, size, scratch, out, ctx, &paint, fcfg.shape, fcfg.sink_mode) { Ok(v) => v, Err(e) => break 'try_7 Err(e) }
} else {
None
};
Ok(match mapped {
Some(hit) => Ok(hit),
None => Ok(match huge_search_serial_learn(shown, opts, engine, scratch, out, ctx, &paint, fcfg.shape, hfd, size, PathOrigin::Walked, CHUNK, fcfg.sink_mode, &mut acc, key, log) { Ok(v) => v, Err(e) => break 'try_7 Err(e) }),
})
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), }
}

pub fn search_walked_in_dir(dir: &DirFd, names: &Bytes, off: u64, len: u64, shown: &[u8], opts: &Options, engine: &Engine, fcfg: WalkFileCfg, frag_bytes: &[u8], scratch: &mut Bytes, out: &mut Bytes, ctx: &mut Ctx, log: &mut FragmentLog) -> WalkFileStep {
if matches!(fcfg.shape, Shape::Context) {
Ctx::begin_file(ctx);
}
// `-z`: a compressed file (by case-insensitive suffix, or by magic in its first bytes) decodes
// into the same streaming search every walker already shares. A tool-only format runs its tool
// through the process layer this worker provides for the call, so a walked `.bz2` decodes too.
if opts.search_zip {
let entry_name = &names[off as usize..(off + len) as usize];
if zip_dir_file_is_compressed(dir, names, off, len, entry_name) {
let r: Result<FileHit, i32> = match 'try_8: {
let fd: Fd = match dir.open_file_at_in(names, off, len) { Ok(v) => v, Err(e) => break 'try_8 Err(rt::OneOf2::A(e)) };
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
Ok(Ok(match search_compressed_in_dir(shown, entry_name, opts, engine, fcfg.color, fcfg.shape, fd, out, ctx, fcfg.sink_mode) { Ok(v) => v, Err(e) => break 'try_8 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), };
return WalkFileStep::Done(r);
}
}
// `--null-data` records end at NUL and may hold newlines, so a walked file streams record by
// record at every size: the serial loop holds an unterminated record in `carry` and hands each
// finished one to the record-aware scan, so a NUL run or a multi-gigabyte file never reads whole.
if opts.null_data {
let r: Result<FileHit, i32> = match 'try_9: {
let fd: Fd = match dir.open_file_at_in(names, off, len) { Ok(v) => v, Err(e) => break 'try_9 Err(rt::OneOf2::A(e)) };
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
// A record's NUL is a terminator, never a binary marker; `\r` means nothing across records.
let mut o: Options = copy_options(opts);
o.crlf = false;
o.text = true;
scratch.clear();
let paint: Paint = make_paint(shown, &o, fcfg.color, fcfg.shape);
Ok(Ok(match huge_search_serial(shown, &o, engine, scratch, out, ctx, &paint, fcfg.shape, fd, rt::os::regular_file_size(fd), PathOrigin::Walked, CHUNK, fcfg.sink_mode) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), };
return WalkFileStep::Done(r);
}
if fcfg.early_64k {
return WalkFileStep::Done(stream_64k_in_dir(dir, names, off, len, shown, opts, engine, fcfg, scratch, out, ctx));
}
match load_walked_in_dir(dir, names, off, len, shown, opts, engine, fcfg, frag_bytes, scratch, out, ctx, log) {
WalkLoaded::Step(step) => step,
WalkLoaded::Whole => {
let r: Result<FileHit, i32> = match 'try_10: {
Ok(if is_direct_human(opts, fcfg.color, fcfg.shape) {
let data = &*scratch;
let limit: Option<u64> = file_limit(opts);
let taken: Bytes = std::mem::take(out);
*out = Bytes::new();
let (hh, returned) = match scan_human_block(data, shown, 1, opts, engine, limit, taken) { Ok(v) => v, Err(e) => break 'try_10 Err(rt::OneOf2::A(e)) };
*out = returned;
let searched: u64 = if hh.matched_lines > 0 && reached_limit(hh.matched_lines, limit) {
hh.last_full_end
} else {
data.len() as u64
};
Ok(FileHit { matched: hh.matched_lines > 0, matched_lines: hh.matched_lines, matches: 0, searched, bytes_printed: 0, elapsed_ns: 0 })
} else {
let paint: Paint = make_paint(shown, opts, fcfg.color, fcfg.shape);
Ok(match search_slice_live(shown, opts, engine, fcfg.color, scratch, BinaryCheck::Checked, out, ctx, &paint, fcfg.shape, fcfg.sink_mode) { Ok(v) => v, Err(e) => break 'try_10 Err(e) })
})
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), };
WalkFileStep::Done(r)
},
}
}

/// Runs `search_walked_in_dir` and handles `Load.Huge` serially via `huge_search_serial`.
/// Zero-alloc direct walked-file searcher taking a reusable `shown_buf` so the common human-output
/// path moves `shown_buf` into `HumanSink` and returns it without copying the path per file.
pub fn search_walked_direct_reuse(dir: &DirFd, names: &Bytes, off: u64, len: u64, shown_buf: &mut Bytes, opts: &Options, engine: &Engine, fcfg: WalkFileCfg, frag_bytes: &[u8], scratch: &mut Bytes, out: &mut Bytes, ctx: &mut Ctx, log: &mut FragmentLog) -> Result<FileHit, i32> {
let step: WalkFileStep = if !opts.search_zip && !opts.null_data && !fcfg.early_64k && is_direct_human(opts, fcfg.color, fcfg.shape) {
match load_walked_in_dir(dir, names, off, len, shown_buf, opts, engine, fcfg, frag_bytes, scratch, out, ctx, log) {
WalkLoaded::Whole => {
let data = &*scratch;
let limit: Option<u64> = file_limit(opts);
let res: Result<FileHit, i32> = match 'try_11: {
let hh: HumanHit = match scan_human_block_reuse(data, shown_buf, 1, opts, engine, limit, out) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
let searched: u64 = if hh.matched_lines > 0 && reached_limit(hh.matched_lines, limit) {
hh.last_full_end
} else {
data.len() as u64
};
Ok(Ok(FileHit { matched: hh.matched_lines > 0, matched_lines: hh.matched_lines, matches: 0, searched, bytes_printed: 0, elapsed_ns: 0 }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
WalkFileStep::Done(res)
},
WalkLoaded::Step(step) => step,
}
} else {
search_walked_in_dir(dir, names, off, len, shown_buf, opts, engine, fcfg, frag_bytes, scratch, out, ctx, log)
};
match step {
WalkFileStep::Done(res) => res,
WalkFileStep::Huge { fd: hfd, size, key, existing_pos } => finish_walked_huge(shown_buf, opts, engine, fcfg, frag_bytes, hfd, size, key, existing_pos, scratch, out, ctx, log),
}
}

pub fn open_dir_cstr(path_cstr: &Bytes, follow_final: bool) -> Result<DirFd, Errno> {
let flen: u64 = if !path_cstr.is_empty() {
path_cstr.len() as u64 - 1
} else {
0
};
rt::DirFd::open_path_bytes(&path_cstr[..flen as usize], follow_final)
}

/// The `(dev, ino)` chain of `root_path`'s canonicalized self and every parent up to `/`.
/// The path stays raw bytes: a non-UTF-8 root walks its exact parent names, while a UTF-8 root
/// is canonicalized first so symlinked ancestors compare by target inode. A non-UTF-8 root that
/// is relative stops at its first component, so it continues from the cwd it is nested under and
/// walks that to `/`; otherwise a symlink inside a relative `pear\xff` could point above it.
/// This is the half of `rg`'s `-L` loop detection that lives *above* the search root: without it
/// `par/pear/up -> ..` (a symlink to `par`) is only caught one hop too late, after files outside
/// `par/pear` have already been searched and printed.
pub fn follow_ancestor_ids(root_path: &[u8]) -> Vec<FileId> {
let mut out: Vec<FileId> = Vec::new();
let flavor: PathFlavor = rt::path::host_flavor();
let mut cur: Bytes = path_bytes(root_path);
if rt::bytes::is_valid_utf8(root_path) {
let text: Str = path_lossy(root_path);
let canon: Str = match rt::sys::fs::resolve(&text) { Ok(v) => v, Err(IoError { .. }) => rt::path::normalize_in(flavor, &text), };
cur = path_bytes(canon.as_bytes());
}
let mut chained_cwd: bool = false;
let mut go: bool = true;
while go {
if let Some(id) = path_dev_ino_bytes(&cur) {
if !ancestors_contain(&out, id) {
out.push(id);
}
}
let up: Option<Bytes> = parent_path_bytes(&cur);
match up {
Some(p) => {
if p.is_empty() || rt::bytes::eq(&p, &cur) {
go = false;
} else {
cur = p;
}
},
None => {
// A relative root has no absolute parent of its own: whatever it is nested
// under is reached through the cwd, so chain there and keep walking to `/`.
let under: Option<Bytes> = if chained_cwd || path_is_abs_bytes(&cur) {
None
} else {
chained_cwd = true;
cwd_path_bytes()
};
match under {
Some(c) => {
if rt::bytes::eq(&c, &cur) {
go = false;
} else {
cur = c;
}
},
None => { go = false; },
}
},
}
}
out
}

/// The `-L` loop-detection seed for a walk root: the open root directory's own `(dev, ino)` plus
/// every canonical ancestor from [[follow_ancestor_ids]]. A symlinked directory whose target is
/// any of these is an ancestor loop and is reported instead of descended into.
pub fn follow_root_ancestors(root_dir: &DirFd, root_path: &[u8]) -> Vec<FileId> {
let root_id: Option<FileId> = match heme_walk::dir_file_id(root_dir) { Ok(v) => v, Err(Errno { .. }) => None, };
let mut out: Vec<FileId> = if let Some(id) = root_id {
vec![id]
} else {
Vec::new()
};
for &id in follow_ancestor_ids(root_path).iter() {
if !ancestors_contain(&out, id) {
out.push(id);
}
}
out
}

pub(crate) const SEQ_MAX_KEPT_DIRS: u64 = 16;

#[derive(Debug)]
pub(crate) struct SeqFrame {
pub(crate) depth: u64,
pub(crate) rel: Bytes,
pub(crate) path_cstr: Bytes,
pub(crate) names: Bytes,
pub(crate) spans: Vec<heme_walk::RawDirItem>,
pub(crate) next_i: u64,
pub(crate) ig: heme_walk::DirIgnore,
pub(crate) ancestors: Vec<FileId>,
pub(crate) trust_short: Option<bool>,
pub(crate) kept_fd: i32,
}

pub(crate) fn close_kept_seq_dirs(stack: &mut Vec<SeqFrame>, open_dirs: &mut u64) {
for item in stack.iter_mut() {
let raw: i32 = item.kept_fd;
if raw >= 0 {
item.kept_fd = -1;
rt::DirFd::close_quiet(rt::DirFd::from_raw(raw));
}
}
*open_dirs = 0;
}

pub(crate) fn open_seq_child_dir(dir: &DirFd, names: &Bytes, off: u64, len: u64, follow: bool) -> Result<DirFd, i32> {
match 'try_15: {
Ok(if follow {
Ok(match dir.open_dir_at_in(names, off, len) { Ok(v) => v, Err(e) => break 'try_15 Err(e) })
} else {
Ok(match dir.open_dir_at_nofollow_in(names, off, len) { Ok(v) => v, Err(e) => break 'try_15 Err(e) })
})
} { Ok(v) => v, Err(Errno { code }) => Err(code), }
}

pub(crate) fn open_seq_frame_dir(path_cstr: &Bytes, follow: bool) -> Result<DirFd, i32> {
match 'try_16: {
Ok(Ok(match open_dir_cstr(path_cstr, follow) { Ok(v) => v, Err(e) => break 'try_16 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), }
}

pub fn seq_search_dir_fd(root_path: &[u8], shown_prefix: &[u8], root_dir: DirFd, root_ig: &heme_walk::RootIgnore, root_dig: heme_walk::DirIgnore, root_errors: &[Str], root_names: Bytes, root_spans: Vec<heme_walk::RawDirItem>, excludes: &[heme_walk::Glob], opts: &Options, engine: &Engine, scfg: SeqCfg, frag_bytes: &[u8], totals: &mut Totals, sink: &mut Bytes, ctx: &mut Ctx) -> Result<ParDirOutcome, Errno> {
let mut matched: bool = false;
let mut had_error: bool = false;
for bad in root_errors.iter() {
had_error = true;
if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_walk_err(bad));
}
}
let shape: Shape = file_shape(opts);
let fcfg: WalkFileCfg = WalkFileCfg { color: scfg.color, shape, early_64k: is_early_stream(opts, shape), sink_mode: scfg.sink_mode, allow_mmap: opts.walk_mmap, expect_reg: false, trust_short: false };
let lcfg: ListCfg = ListCfg { has_excludes: !excludes.is_empty(), sort_entries: scfg.sort_entries };
let has_glob_or_exc: bool = !opts.globs.is_empty() || !excludes.is_empty();
let has_pos_glob: bool = !opts.globs.is_empty() && heme_walk::has_positive_glob(&opts.globs);
let no_entry_filters: bool = !has_glob_or_exc && !opts.types.has_inc && !opts.types.has_exc && opts.no_ignore && !root_ig.custom.has_any_rules();
let glob_prefix: Bytes = if has_glob_or_exc {
glob_prefix_bytes_for(shown_prefix)
} else {
Bytes::new()
};
let need_path: bool = !(opts.quiet && !opts.json);
let is_files_mode: bool = matches!(opts.mode, Mode::Files);
let plain_files: bool = is_files_mode && !scfg.color && matches!(opts.path_separator, None);
let files_term: u8 = if opts.null_sep {
0
} else {
NL
};
let mut shown_buf: Bytes = Bytes::new();
let mut dent_buf: Bytes = Bytes::new();
let mut ig_scratch: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let mut glob_scratch: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let mut log = FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false };
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let root_anc: Vec<FileId> = if opts.follow {
follow_root_ancestors(&root_dir, root_path)
} else {
Vec::new()
};
let mut stack: Vec<SeqFrame> = vec![SeqFrame { depth: 0, rel: Bytes::new(), path_cstr: make_cstr_bytes(root_path), names: root_names, spans: root_spans, next_i: 0, ig: root_dig, ancestors: root_anc, trust_short: None, kept_fd: -1 }];
let mut open_dirs: u64 = 0;
let end_18__ = 'defer_18: {
let rem_dir: Option<DirFd> = {
let mut cur_pre: Option<DirFd> = Some(root_dir);
loop {
let mut fr: SeqFrame = match stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break cur_pre, };
let kept_raw: i32 = fr.kept_fd;
fr.kept_fd = -1;
if kept_raw >= 0 {
open_dirs -= 1;
}
let dir_res: Result<DirFd, i32> = match cur_pre {
Some(d) => {
if kept_raw >= 0 {
rt::DirFd::close_quiet(rt::DirFd::from_raw(kept_raw));
}
Ok(d)
},
None => if kept_raw >= 0 {
Ok(rt::DirFd::from_raw(kept_raw))
} else {
match open_seq_frame_dir(&fr.path_cstr, fr.rel.is_empty() || opts.follow) {
Err(code) => if code == libc::EMFILE && open_dirs > 0 {
close_kept_seq_dirs(&mut stack, &mut open_dirs);
open_seq_frame_dir(&fr.path_cstr, fr.rel.is_empty() || opts.follow)
} else {
Err(code)
},
Ok(d) => Ok(d),
}
},
};
let dir: DirFd = match dir_res {
Ok(d) => d,
Err(code) => {
had_error = true;
if !opts.no_messages {
let disp = join_rel_bytes(root_path, &fr.rel, rt::path::host_flavor());
rt::sys::stdio::eprintln(&fmt_errno_msg(&disp, code));
}
{
cur_pre = None;
continue;
}
},
};
let glob_parent: Bytes = if has_glob_or_exc {
make_glob_parent_bytes(&glob_prefix, &fr.rel)
} else {
Bytes::new()
};
if need_path || (is_files_mode && !opts.quiet) {
format_shown_dir_into(&mut shown_buf, shown_prefix, &fr.rel);
} else {
shown_buf.clear();
}
let dir_shown_len: u64 = shown_buf.len() as u64;
let mut saved_parent_fd: i32 = -1;
let next_pre: Option<DirFd> = {
let end_20__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_20: {
rt::Flow::Value({
loop {
if fr.next_i >= fr.spans.len() as u64 {
break None;
}
let sp: heme_walk::RawDirItem = fr.spans[fr.next_i as usize];
fr.next_i += 1;
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
let is_dir: bool = matches!(sp.kind, FileKind::Dir);
let is_broken_sym: bool = opts.follow && matches!(sp.kind, FileKind::Symlink);
let keep: bool = if no_entry_filters {
opts.hidden || !(sp.hidden || (len > 0 && (&fr.names)[off as usize] == b'.'))
} else {
keep_dir_entry_with(opts, excludes, root_ig, &fr.ig, &glob_parent, &fr.rel, &(&fr.names)[off as usize..(off + len) as usize], sp, has_pos_glob, &mut ig_scratch, &mut glob_scratch)
};
if !keep {
continue;
}
if is_broken_sym {
had_error = true;
if !opts.no_messages {
let eshown: Bytes = format_shown_leaf(shown_prefix, &fr.rel, &(&fr.names)[off as usize..(off + len) as usize], true, rt::path::host_flavor());
let code: i32 = broken_symlink_errno(&dir, &fr.names, off, len);
rt::sys::stdio::eprintln(&fmt_errno_msg(&eshown, code));
}
continue;
}
if is_dir {
if !can_descend_depth(opts, fr.depth) {
continue;
}
if one_fs_crosses(opts, &dir, &fr.names, off, len) {
continue;
}
let lf = &(&fr.names)[off as usize..(off + len) as usize];
let (crel, ccstr) = (join_rel_bytes(&fr.rel, lf, rt::path::host_flavor()), heme_walk::join_path_cstr(&fr.path_cstr, lf));
let opened_c: Result<DirFd, i32> = match open_seq_child_dir(&dir, &fr.names, off, len, opts.follow) {
Err(code) => if code == libc::EMFILE && open_dirs > 0 {
close_kept_seq_dirs(&mut stack, &mut open_dirs);
open_seq_child_dir(&dir, &fr.names, off, len, opts.follow)
} else {
Err(code)
},
Ok(d) => Ok(d),
};
match opened_c {
Err(code) => {
had_error = true;
if !opts.no_messages {
let disp = join_rel_bytes(root_path, &crel, rt::path::host_flavor());
rt::sys::stdio::eprintln(&fmt_errno_msg(&disp, code));
}
},
Ok(cdir) => {
let mut canc: Vec<FileId> = Vec::new();
if opts.follow {
match follow_dir_check(&fr.ancestors, &cdir) {
Ok(cid) => {
canc = rt::clone_vec(&fr.ancestors);
canc.push(cid);
},
Err(reason) => {
rt::DirFd::close_quiet(cdir);
had_error = true;
if !opts.no_messages {
let disp = join_rel_bytes(root_path, &crel, rt::path::host_flavor());
rt::sys::stdio::eprintln(&fmt_follow_refusal(reason, &disp));
}
continue;
},
}
}
let mut cnames: Bytes = Bytes::new();
let mut cspans: Vec<heme_walk::RawDirItem> = Vec::new();
let dots_res: Result<heme_walk::DirMeta, i32> = match 'try_22: {
Ok(Ok(match bgrep_list_dir_raw(&cdir, opts, lcfg, &mut dent_buf, &mut cnames, &mut cspans) { Ok(v) => v, Err(e) => break 'try_22 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match dots_res {
Err(code) => {
rt::DirFd::close_quiet(cdir);
had_error = true;
if !opts.no_messages {
let disp = join_rel_bytes(root_path, &crel, rt::path::host_flavor());
rt::sys::stdio::eprintln(&fmt_errno_msg(&disp, code));
}
},
Ok(cdots) => {
let mut cig: heme_walk::DirIgnore = fr.ig.clone_state();
if !opts.no_ignore {
let may_open_ig: bool = matches!(cdots.local_git, Some(_)) || cdots.has_gitignore || cdots.has_ignore || cdots.has_rgignore;
if may_open_ig && open_dirs > 0 {
close_kept_seq_dirs(&mut stack, &mut open_dirs);
}
let mut werrs: Vec<Str> = Vec::new();
let cdisp: Bytes = join_rel_bytes(root_path, &crel, rt::path::host_flavor());
let _ = cig.extend_in_dir_options(&cdir, &cdisp, &crel, cdots, gitignore_policy(opts), ignore_opts(opts), &mut werrs);
resolve_walk_errors(&mut werrs);
for bad in werrs.iter() {
had_error = true;
if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_walk_err(bad));
}
}
}
let cdepth: u64 = fr.depth + 1;
if fr.next_i < fr.spans.len() as u64 {
if !opts.search_zip && open_dirs < SEQ_MAX_KEPT_DIRS {
saved_parent_fd = dir.raw_fd();
fr.kept_fd = saved_parent_fd;
open_dirs += 1;
}
stack.push(fr);
}
stack.push(SeqFrame { depth: cdepth, rel: crel, path_cstr: ccstr, names: cnames, spans: cspans, next_i: 0, ig: cig, ancestors: canc, trust_short: None, kept_fd: -1 });
break Some(cdir);
},
}
},
}
} else if file_exceeds_max_size(&dir, &fr.names, off, len, opts) {
continue;
} else if is_files_mode {
if !opts.quiet {
shown_buf.truncate(dir_shown_len as usize);
rt::push_bytes(&mut shown_buf, &(&fr.names)[off as usize..(off + len) as usize]);
if plain_files {
rt::push_byte(&mut shown_buf, files_term);
rt::push_bytes(sink, &shown_buf);
} else {
push_path(sink, &shown_buf, opts, scfg.color);
}
}
matched = true;
if opts.stop_on_match() {
close_kept_seq_dirs(&mut stack, &mut open_dirs);
stack.clear();
break None;
}
if should_flush(scfg.sink_mode, sink.len() as u64) {
match flush(sink) { Ok(v) => v, Err(e) => break 'defer_20 rt::Flow::Return(Err(e)) };
}
} else {
shown_buf.truncate(dir_shown_len as usize);
if need_path {
rt::push_bytes(&mut shown_buf, &(&fr.names)[off as usize..(off + len) as usize]);
}
let cur_ts: Option<bool> = fr.trust_short;
let trust_short: bool = match cur_ts {
Some(v) => v,
None => {
let v: bool = lean_trusts_short_eof(&dir, opts.follow);
fr.trust_short = Some(v);
v
},
};
let fcfg_file: WalkFileCfg = WalkFileCfg { expect_reg: matches!(sp.kind, FileKind::File), trust_short, ..fcfg };
let file_res: Result<FileHit, i32> = match search_walked_direct_reuse(&dir, &fr.names, off, len, &mut shown_buf, opts, engine, fcfg_file, frag_bytes, &mut scratch, sink, ctx, &mut log) {
Err(code) => if code == libc::EMFILE && open_dirs > 0 {
close_kept_seq_dirs(&mut stack, &mut open_dirs);
shown_buf.truncate(dir_shown_len as usize);
if need_path {
rt::push_bytes(&mut shown_buf, &(&fr.names)[off as usize..(off + len) as usize]);
}
search_walked_direct_reuse(&dir, &fr.names, off, len, &mut shown_buf, opts, engine, fcfg_file, frag_bytes, &mut scratch, sink, ctx, &mut log)
} else {
Err(code)
},
Ok(hit) => Ok(hit),
};
match file_res {
Err(code) => {
if code == libc::EPIPE {
break 'defer_20 rt::Flow::Return(Err(Errno { code }));
}
had_error = true;
if !opts.no_messages {
if need_path && !shown_buf.is_empty() {
rt::sys::stdio::eprintln(&fmt_errno_msg(&shown_buf, code));
} else {
let eshown: Bytes = format_shown_leaf(shown_prefix, &fr.rel, &(&fr.names)[off as usize..(off + len) as usize], true, rt::path::host_flavor());
rt::sys::stdio::eprintln(&fmt_errno_msg(&eshown, code));
}
}
},
Ok(hit) => {
if record_hit(totals, hit) {
matched = true;
if opts.stop_on_match() {
close_kept_seq_dirs(&mut stack, &mut open_dirs);
stack.clear();
break None;
}
}
},
}
shrink_scratch_if_large(&mut scratch);
if should_flush(scfg.sink_mode, sink.len() as u64) {
match flush(sink) { Ok(v) => v, Err(e) => break 'defer_20 rt::Flow::Return(Err(e)) };
}
}
}
})
};
if saved_parent_fd < 0 {
rt::DirFd::close_quiet(dir);
} else {
let _ = rt::DirFd::into_raw(dir);

}
match end_20__ {
rt::Flow::Value(v) => v,
rt::Flow::Return(v) => break 'defer_18 v,
}
};
{
cur_pre = next_pre;
continue;
};
}
};
match rem_dir {
Some(d) => rt::DirFd::close_quiet(d),
None => {},
}
if !matches!(scfg.sink_mode, SinkMode::Buffer) && !sink.is_empty() {
match flush(sink) { Ok(v) => v, Err(e) => break 'defer_18 Err(e) };
}
if let Some(c) = &opts.fragments {
save_fragments(c, frag_bytes, &log);
}
Ok(ParDirOutcome { matched, had_error, peak_buffered_bytes: 0 })
};
close_kept_seq_dirs(&mut stack, &mut open_dirs);
end_18__
}
