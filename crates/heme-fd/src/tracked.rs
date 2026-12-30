//! `apps/bfd/tracked.blood`.
use crate::*;

/// `S_IFLNK`: the index entry names a symlink rather than a regular file.
pub(crate) const TRACKED_MODE_LINK: u32 = 0xA000;

/// The bits of an index mode that name the kind of worktree entry (`S_IFMT`).
pub(crate) const TRACKED_MODE_KIND: u32 = 0xF000;

/// What one `--tracked` root did: the list ran to its end, stdout closed early (`EPIPE`), or the
/// root was refused and the reason already reported.
#[derive(Clone, Copy, Debug)]
pub(crate) enum TrackedRoot {
Done,
Closed,
Refused,
}

/// The worktree kind a tracked entry names, read from the mode the index recorded: a submodule
/// entry (`S_IFGITLINK`) is a directory, a symlink entry (`S_IFLNK`) a link, everything else a
/// file. Directories that hold no submodule never appear in the index at all.
pub(crate) fn tracked_kind(mode: u32) -> FileKind {
let bits: u32 = mode & TRACKED_MODE_KIND;
if bits == heme_git::gitindex::MODE_GITLINK {
FileKind::Dir
} else if bits == TRACKED_MODE_LINK {
FileKind::Symlink
} else {
FileKind::File
}
}

/// How many separators `rel` holds; a tracked path's depth is that plus one, the same depth the
/// walk gives an entry (the root itself is depth zero and never a result).
pub(crate) fn tracked_depth(rel: &[u8]) -> u64 {
let mut n: u64 = 0;
for i in 0..rel.len() as u64 {
if rel[i as usize] == b'/' {
n += 1;
}
}
n + 1
}

/// Whether any component of `rel` begins with `.`. `Walk.next_raw` never descends into a hidden
/// directory without `-H` and never yields a hidden entry, so a tracked list hides the same
/// paths (the root named on the command line is not one of them).
pub(crate) fn tracked_hidden(rel: &[u8]) -> bool {
let mut i: u64 = 0;
while i < rel.len() as u64 {
if rel[i as usize] == b'.' && (i == 0 || rel[(i - 1) as usize] == b'/') {
return true;
}
i += 1;
}
false
}

/// The one line stderr gets for an index this reader refused: what is wrong, in terms a user can
/// act on, never a silent short list.
pub(crate) fn tracked_refusal(e: heme_git::gitindex::Error) -> Str {
match e {
heme_git::gitindex::Error::NotARepo => Str::lit("not a git repository (no .git directory found above it)"),
heme_git::gitindex::Error::BadMagic => Str::lit("the git index is not a DIRC index"),
heme_git::gitindex::Error::UnsupportedVersion(version) => rt::text(&[&"the git index version ", &version, &" is not supported (2 through 4)"]).clone(),
heme_git::gitindex::Error::TooShort(at) => rt::text(&[&"the git index ends early (at byte ", &at, &")"]).clone(),
heme_git::gitindex::Error::Truncated(at) => rt::text(&[&"the git index is truncated (at byte ", &at, &")"]).clone(),
heme_git::gitindex::Error::BadEntry(at) => rt::text(&[&"the git index holds a malformed entry (at byte ", &at, &")"]).clone(),
heme_git::gitindex::Error::BadPath(at) => rt::text(&[&"the git index holds a malformed path (at byte ", &at, &")"]).clone(),
heme_git::gitindex::Error::BadExtension(at) => rt::text(&[&"the git index holds a malformed extension (at byte ", &at, &")"]).clone(),
heme_git::gitindex::Error::BadChecksum(at) => rt::text(&[&"the git index checksum does not match (at byte ", &at, &")"]).clone(),
heme_git::gitindex::Error::UnsupportedExtension(code) => rt::text(&[&"the git index needs a split or sparse-directory extension (signature ", &code, &")"]).clone(),
heme_git::gitindex::Error::BadGitFile => Str::lit("the .git file holds no usable git directory"),
}
}

/// The worktree path of `rel` under `base`: the root with its separator, then the index's own
/// path, whose separators are `/` and become the host's on Windows (so a printed path, a probe
/// and a `-p` pattern all read one shape).
pub(crate) fn tracked_join(out: &mut Bytes, base: &[u8], rel: &[u8], flavor: PathFlavor) {
out.clear();
rt::push_bytes(out, base);
if matches!(flavor, PathFlavor::Windows) {
for i in 0..rel.len() as u64 {
let b: u8 = rel[i as usize];
rt::push_byte(out, if b == b'/' {
sep_byte_in(flavor)
} else {
b
});
}
} else {
rt::push_bytes(out, rel);
}
}

/// Whether `-E` shuts out the tracked path `rel`: every ancestor directory segment is offered to
/// the excludes first, then the entry itself, because that is the order a walk meets them (it
/// yields the directory, prunes it, and never reaches the files inside). `scratch` is reset
/// before each check, so an anchored pattern never reads a previous entry's joined path.
pub(crate) fn tracked_excluded(globs: &[heme_walk::Glob], rel: &[u8], leaf: &[u8], dir: bool, scratch: &mut heme_walk::EntryScratch) -> bool {
let parent_end: u64 = if leaf.len() < rel.len() {
rel.len() as u64 - leaf.len() as u64 - 1
} else {
0
};
let mut seg_start: u64 = 0;
let mut k: u64 = 0;
while k <= parent_end {
if k == parent_end {
if k > seg_start {
let anc_up: u64 = if seg_start == 0 {
0
} else {
seg_start - 1
};
scratch.reset();
if matches!(heme_walk::exclude_verdict_entry(globs, &rel[..anc_up as usize], &rel[seg_start as usize..k as usize], heme_walk::EntryKind::Dir, scratch), Some(true)) {
return true;
}
}
} else if rel[k as usize] == b'/' {
let anc_up: u64 = if seg_start == 0 {
0
} else {
seg_start - 1
};
scratch.reset();
if matches!(heme_walk::exclude_verdict_entry(globs, &rel[..anc_up as usize], &rel[seg_start as usize..k as usize], heme_walk::EntryKind::Dir, scratch), Some(true)) {
return true;
}
seg_start = k + 1;
}
k += 1;
}
scratch.reset();
matches!(heme_walk::exclude_verdict_entry(globs, &rel[..parent_end as usize], leaf, if dir {
heme_walk::EntryKind::Dir
} else {
heme_walk::EntryKind::File
}, scratch), Some(true))
}

/// Lists one root's tracked paths into `sink`: the index's own order (byte order, the order
/// `git ls-files` prints), every filter applied, `base` the root plus its separator so a probe
/// reads the worktree copy and a record prints the path the walk would print.
pub(crate) fn tracked_list(repo: &heme_git::git::Repo, ix: &heme_git::gitindex::Index, root: &str, sink: &mut Sink, pat: &Pattern, opts: &Options, cwd: &str, want_mask: u16, scratch: &mut Bytes, abs_buf: &mut Bytes, match_buf: &mut Bytes) -> Result<TrackedRoot, IoError> {
let listed: Vec<heme_git::gitindex::Listed> = ix.list(&repo.prefix, heme_git::gitindex::Options::all());
let slab = ix.path_slab();
let flavor: PathFlavor = rt::path::host_flavor();
let base: Bytes = ensure_trailing_slash_in(flavor, root.as_bytes());
let mut excl_scratch: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let capture: bool = !opts.exec.is_empty();
for &l in listed.iter() {
let rel = l.path_in(slab);
let depth: u64 = tracked_depth(rel);
if depth < opts.min_depth || !depth_le(depth, opts.max_depth) {
continue;
}
if !opts.hidden && tracked_hidden(rel) {
continue;
}
let leaf = heme_walk::leaf_of_bytes(rel);
let kind: FileKind = tracked_kind(l.mode());
let dir: bool = matches!(kind, FileKind::Dir);
if tracked_excluded(&opts.excludes, rel, leaf, dir, &mut excl_scratch) {
continue;
}
let gate: EntryGate = filter_entry(want_mask, kind, leaf, opts);
if matches!(gate, EntryGate::Drop) {
continue;
}
tracked_join(scratch, &base, rel, flavor);
let joined: &[u8] = scratch;
// The record's bytes and the span the pattern found, both decided before any worktree
// probe. `-a` is what prints an absolute path; `-p` only matches one, so its record keeps
// the prefix the command line named while the subject is the absolute path `fd` reads.
let mut owned: Bytes = Bytes::new();
let mut body = joined;
if opts.absolute {
owned = resolve_abs_bytes_in(flavor, cwd, joined);
body = &owned;
} else if matches!(opts.base, Some(_)) {
// `-C` prints every record relative to the base it searched from, exactly as the walk
// does: the root's own prefix becomes the base's remainder, and an explicit `.` keeps
// the `./` `fd -C d '' .` prints.
let root_raw: Bytes = bytes_from_slice(root.as_bytes());
let (_base_sep, shown): (Bytes, Bytes) = shown_prefix_for(opts, &root_raw, "", keeps_cwd_prefix(opts));
let mut printed: Bytes = Bytes::with_capacity(shown.len() + rel.len());
if shown.is_empty() && !rel.is_empty() && rel[0] == b'-' {
rt::push_bytes(&mut printed, "./".as_bytes());
}
rt::push_bytes(&mut printed, &shown);
rt::push_bytes(&mut printed, rel);
owned = printed;
body = &owned;
} else if !(keeps_cwd_prefix(opts) || !has_dotslash(joined, rt::path::host_flavor())) {
body = strip_cwd_display(joined);
}
let mut span: Span = Span { lo: 0, hi: 0 };
if matches!(pat.reach, Reach::Path) && !pat.is_empty() {
let mut subject = body;
if !opts.absolute {
fill_abs_subject_in(flavor, cwd, joined, abs_buf);
subject = abs_buf;
}
match pattern_span_in(flavor, pat, subject, leaf, match_buf) {
Some(sp) => { span = span_in_printed(sp, subject.len() as u64, body); },
None => continue,
}
} else {
match pattern_span_in(flavor, pat, body, leaf, match_buf) {
Some(sp) => { span = sp; },
None => continue,
}
}
if let EntryGate::Probe(needs) = gate {
if !matches!(probe_entry_path(joined, needs, kind, opts.follow, opts), ProbeOutcome::Pass) {
continue;
}
}
sink.record(b"", body, span.lo, span.hi, dir);
if sink.stop {
break;
}
if !capture && sink.due() && !sink.flush()? {
return Ok(TrackedRoot::Closed);
}
}
Ok(TrackedRoot::Done)
}

/// Lists one root's tracked paths, reporting why the root was refused: no repository above it, an
/// unreadable or malformed index, or a root that is not a directory (the index names files, so a
/// PATH is the directory to list them under).
pub(crate) fn tracked_root(root: &str, sink: &mut Sink, pat: &Pattern, opts: &Options, cwd: &str, want_mask: u16) -> Result<TrackedRoot, IoError> {
// `walk.root_stat` follows a symlinked directory root, so a PATH like macOS `/tmp/repo`
// reads the same metadata the walk does instead of being refused as a non-directory.
let st: Stat = match heme_walk::root_stat(&rt::owned(&root)) { Ok(v) => v, Err(IoError { kind, .. }) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &root, &": ", &kind]));
return Ok(TrackedRoot::Refused);
}, };
if !matches!(st.kind, FileKind::Dir) {
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &root, &": not a directory (--tracked lists the files under a directory)"]));
return Ok(TrackedRoot::Refused);
}
let opened: (heme_git::git::Repo, heme_git::gitindex::Index) = match heme_git::gitindex::open_with(&rt::owned(&root), heme_git::gitindex::Options::all()) { Ok(v) => v, Err(rt::OneOf2::B(IoError { kind, .. })) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &root, &": ", &kind]));
return Ok(TrackedRoot::Refused);
}, Err(rt::OneOf2::A(e)) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &root, &": ", &tracked_refusal(e)]));
return Ok(TrackedRoot::Refused);
}, };
let mut scratch: Bytes = Bytes::with_capacity(256);
let mut abs_buf: Bytes = Bytes::with_capacity(256);
let mut match_buf: Bytes = Bytes::new();
tracked_list(&opened.0, &opened.1, root, sink, pat, opts, cwd, want_mask, &mut scratch, &mut abs_buf, &mut match_buf)
}

/// The `--tracked` search: every root's repository index, filtered and printed exactly as the
/// walk's records are. Nothing is walked, so `-j`, `-L`, `--prune` and `--one-file-system` have
/// nothing to act on; `-x`/`-X` get the same NUL-separated capture a walk hands them.
pub(crate) fn run_tracked(opts: Options, pat: &Pattern) -> Result<u8, IoError> {
let only_when_found: bool = opts.quiet;
let want_mask: u16 = build_want_mask(&opts.wants);
// `-a` prints and `-p` matches an absolute path; one resolution of `.` serves both.
let cwd_own__;
let cwd: &str = if opts.absolute || matches!(opts.reach, Reach::Path) {
cwd_own__ = rt::sys::fs::resolve(".")?;
&*cwd_own__
} else {
""
};
let mut sink: Sink = Sink::new(&opts);
// A PATH is read losslessly: `opts.raw_roots` holds its bytes, and a root that does not
// decode is refused rather than searched as the lossy string it would become.
let mut roots: Vec<Str> = Vec::with_capacity(opts.roots.len());
if !opts.raw_roots.is_empty() {
for rr in opts.raw_roots.iter() {
let rv = rr;
match try_decode_utf8(rv) {
Some(root) => roots.push(root),
None => rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &rt::text::from_utf8_lossy(rv), &": not valid UTF-8 (--tracked reads a directory path as text)"])),
}
}
} else {
for root in opts.roots.iter() {
roots.push(rt::owned(&root));
}
}
let mut searched: bool = false;
let mut closed: bool = false;
for root in roots.iter() {
match tracked_root(&rt::owned(&root), &mut sink, pat, &opts, cwd, want_mask)? {
TrackedRoot::Done => { searched = true; },
TrackedRoot::Closed => {
searched = true;
closed = true;
break;
},
TrackedRoot::Refused => {},
}
}
if !searched {
return Ok(1);
}
if !opts.exec.is_empty() {
return Ok(Exec::run_many(&opts.exec, &sink.buf, opts.threads, &opts.base, opts.batch_size, &opts.path_separator));
}
if closed {
return Ok(0);
}
if !sink.flush()? {
return Ok(0);
}
if sink.found || !only_when_found {
Ok(0)
} else {
Ok(1)
}
}
