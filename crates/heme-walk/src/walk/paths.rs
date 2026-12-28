//! `pkg/walk/walk/paths.blood`.
use crate::*;

pub(crate) fn raw_bytes_from_str(s: &str) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
rt::push_bytes(&mut b, s.as_bytes());
b
}

pub(crate) fn raw_bytes_from_slice(s: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
rt::push_bytes(&mut b, s);
b
}

pub(crate) fn raw_bytes_from_slice_p1(s: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len() + 1);
rt::push_bytes(&mut b, s);
b
}

#[inline]
pub(crate) fn eq_ascii_ci_byte(a: u8, b: u8) -> bool {
let la: u8 = if a >= 65 && a <= 90 {
a + 32
} else {
a
};
let lb: u8 = if b >= 65 && b <= 90 {
b + 32
} else {
b
};
la == lb
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum WinRootKind {
None,
DriveAbs,
DriveRel,
UncShare,
Verbatim,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WinRoot {
pub(crate) kind: WinRootKind,
pub(crate) root_len: u64,
}

/// Scans `\\server\share` (or `//server/share`) starting at `start` (right after `\\` or `//` or
/// `\\?\UNC\`), returning the byte offset right after `share` (or `p.len` if incomplete).
pub(crate) fn win_unc_share_end(p: &[u8], start: u64, allow_fwd: bool) -> u64 {
let mut i: u64 = start;
let s_start: u64 = i;
while i < p.len() as u64 && p[i as usize] != 92 && !(allow_fwd && p[i as usize] == 47) {
i = i.wrapping_add(1);
}
if i == s_start || i >= p.len() as u64 {
return p.len() as u64;
}
i = i.wrapping_add(1);
let sh_start: u64 = i;
while i < p.len() as u64 && p[i as usize] != 92 && !(allow_fwd && p[i as usize] == 47) {
i = i.wrapping_add(1);
}
if i == sh_start {
return p.len() as u64;
}
i
}

/// Classifies a Windows path root prefix (`\\?\...`, `\\.\...`, `\\server\share`, `//server/share`,
/// `C:/...`, `C:\...`, `C:...`). Always returns `WinRootKind.None` under `std.path.PathFlavor.Posix`.
pub(crate) fn win_root_prefix(p: &[u8], flavor: PathFlavor) -> WinRoot {
if matches!(flavor, PathFlavor::Posix) {
return WinRoot { kind: WinRootKind::None, root_len: 0 };
}
if p.len() >= 4 && p[0] == 92 && p[1] == 92 && (p[2] == 63 || p[2] == 46) && p[3] == 92 {
if p.len() >= 8 && eq_ascii_ci_byte(p[4], 85) && eq_ascii_ci_byte(p[5], 78) && eq_ascii_ci_byte(p[6], 67) && p[7] == 92 {
let sh_end: u64 = win_unc_share_end(p, 8, false);
return WinRoot { kind: WinRootKind::Verbatim, root_len: sh_end };
}
if p.len() >= 7 && p[4].is_ascii_alphabetic() && p[5] == 58 && p[6] == 92 {
return WinRoot { kind: WinRootKind::Verbatim, root_len: 7 };
}
return WinRoot { kind: WinRootKind::Verbatim, root_len: 4 };
}
if p.len() >= 2 && rt::path::is_sep_in(PathFlavor::Windows, p[0]) && rt::path::is_sep_in(PathFlavor::Windows, p[1]) {
let sh_end: u64 = win_unc_share_end(p, 2, true);
return WinRoot { kind: WinRootKind::UncShare, root_len: sh_end };
}
if p.len() >= 2 && p[0].is_ascii_alphabetic() && p[1] == 58 {
if p.len() >= 3 && rt::path::is_sep_in(PathFlavor::Windows, p[2]) {
return WinRoot { kind: WinRootKind::DriveAbs, root_len: 3 };
}
return WinRoot { kind: WinRootKind::DriveRel, root_len: 2 };
}
WinRoot { kind: WinRootKind::None, root_len: 0 }
}

/// Separator byte for joining onto `dir` under `flavor`: POSIX always uses `/`; Windows uses
/// `/` when `dir` has `WinRootKind.None` and already contains `/` with zero `\\` (virtual
/// `MemFs`/`SimFs` `/...` roots and forward-slash relative roots), and `\\` for native Windows
/// roots (`C:\...`, `C:...`, `\\server\share`, `\\?\...`, `foo\bar`).
pub(crate) fn join_sep_for_bytes_in(dir: &[u8], flavor: PathFlavor) -> u8 {
match flavor {
PathFlavor::Posix => 47,
PathFlavor::Windows => {
let dr: WinRoot = win_root_prefix(dir, PathFlavor::Windows);
if matches!(dr.kind, WinRootKind::None) {
let mut has_fwd: bool = false;
let mut has_back: bool = false;
for i in 0u64..dir.len() as u64 {
if dir[i as usize] == 47 {
has_fwd = true;
} else if dir[i as usize] == 92 {
has_back = true;
break;
}
}
if has_fwd && !has_back {
return 47;
}
}
92
},
}
}

pub(crate) fn join_path_bytes_in(dir: &[u8], name: &[u8], flavor: PathFlavor) -> Bytes {
let nr: WinRoot = win_root_prefix(name, flavor);
if !name.is_empty() && (rt::path::is_sep_in(flavor, name[0]) || !matches!(nr.kind, WinRootKind::None)) {
return raw_bytes_from_slice(name);
}
if dir.is_empty() {
return raw_bytes_from_slice(name);
}
let sep: u8 = join_sep_for_bytes_in(dir, flavor);
let bare_drive: bool = matches!(flavor, PathFlavor::Windows) && dir.len() == 2 && dir[0].is_ascii_alphabetic() && dir[1] == 58;
let need_sep: bool = !bare_drive && !rt::path::is_sep_in(flavor, dir[dir.len() - 1]) && !name.is_empty();
let mut out: Bytes = Bytes::with_capacity((dir.len() as u64 + name.len() as u64 + (if need_sep {
1
} else {
0
})) as usize);
rt::push_bytes(&mut out, dir);
if need_sep {
rt::push_byte(&mut out, sep);
}
rt::push_bytes(&mut out, name);
out
}

/// Joins two raw OS path slices with a single separator when needed.
pub fn join_path_bytes(dir: &[u8], name: &[u8]) -> Bytes {
join_path_bytes_in(dir, name, rt::path::host_flavor())
}

#[inline]
pub(crate) fn join_prefixed_bytes(prefix: &[u8], name: &[u8]) -> Bytes {
if prefix.is_empty() {
return raw_bytes_from_slice(name);
}
let mut out: Bytes = Bytes::with_capacity(prefix.len() + name.len());
rt::push_bytes(&mut out, prefix);
rt::push_bytes(&mut out, name);
out
}

pub(crate) fn append_trailing_slash_bytes(out: &mut Bytes) {
let s = &*out;
let flavor: PathFlavor = rt::path::host_flavor();
if s.is_empty() || rt::path::is_sep_in(flavor, s[s.len() - 1]) {
return;
}
if matches!(flavor, PathFlavor::Windows) && s.len() == 2 && s[0].is_ascii_alphabetic() && s[1] == 58 {
return;
}
let sep: u8 = join_sep_for_bytes_in(s, flavor);
rt::push_byte(out, sep);
}

pub(crate) fn leaf_of_bytes_in(path: &[u8], flavor: PathFlavor) -> &[u8] {
let wr: WinRoot = win_root_prefix(path, flavor);
let floor: u64 = match wr.kind {
WinRootKind::DriveAbs | WinRootKind::DriveRel | WinRootKind::UncShare | WinRootKind::Verbatim => if wr.root_len > 0 {
wr.root_len
} else {
1
},
WinRootKind::None => 1,
};
let mut end: u64 = path.len() as u64;
while end > floor && rt::path::is_sep_in(flavor, path[(end - 1) as usize]) {
end = end - 1;
}
if !matches!(wr.kind, WinRootKind::None) && end <= wr.root_len {
return &path[..end as usize];
}
let mut i: u64 = end;
while i > wr.root_len {
i = i - 1;
if rt::path::is_sep_in(flavor, path[i as usize]) {
return if i + 1 < end {
&path[(i + 1) as usize..end as usize]
} else {
&path[..end as usize]
};
}
}
&path[wr.root_len as usize..end as usize]
}

/// Returns the final path component of raw OS path `path`, stripping trailing path separators.
pub fn leaf_of_bytes(path: &[u8]) -> &[u8] {
leaf_of_bytes_in(path, rt::path::host_flavor())
}

/// Formats arbitrary raw OS path bytes for diagnostics without altering any syscall operand.
pub(crate) fn lossy_path_bytes(raw: &[u8]) -> Str {
rt::text::from_utf8_lossy(raw)
}

pub(crate) fn raw_to_entry(e: RawEntry) -> Entry {
let RawEntry { path, rel, name, kind, depth } = e;
Entry { path: rt::bytes::bytes_::into_str_lossy(path), rel: rt::bytes::bytes_::into_str_lossy(rel), name: rt::bytes::bytes_::into_str_lossy(name), kind, depth }
}

/// Collapses duplicate separators, `.`, and `..` segments on raw OS path bytes under `flavor`.
/// On Windows, preserves drive prefixes (`C:/...`, `C:`), UNC share roots (`//server/share`),
/// and `\\?\` / `\\.\` verbatim paths (without rewriting `\` to `/`).
pub(crate) fn normalize_raw_path_in(raw: &[u8], flavor: PathFlavor) -> Bytes {
let wr: WinRoot = win_root_prefix(raw, flavor);
if matches!(wr.kind, WinRootKind::Verbatim) {
return raw_bytes_from_slice(raw);
}
let abs: bool = match wr.kind {
WinRootKind::DriveAbs | WinRootKind::UncShare => true,
WinRootKind::DriveRel => false,
WinRootKind::Verbatim => true,
WinRootKind::None => !raw.is_empty() && rt::path::is_sep_in(flavor, raw[0]),
};
let mut segs: Vec<(u64, u64)> = Vec::new();
let mut i: u64 = match wr.kind {
WinRootKind::None => 0,
_ => wr.root_len,
};
while i < raw.len() as u64 {
while i < raw.len() as u64 && rt::path::is_sep_in(flavor, raw[i as usize]) {
i = i.wrapping_add(1);
}
if i >= raw.len() as u64 {
break;
}
let st: u64 = i;
while i < raw.len() as u64 && !rt::path::is_sep_in(flavor, raw[i as usize]) {
i = i.wrapping_add(1);
}
let slen: u64 = i.wrapping_sub(st);
if slen == 1 && raw[st as usize] == 46 {
continue;
}
if slen == 2 && raw[st as usize] == 46 && raw[st.wrapping_add(1) as usize] == 46 {
if !segs.is_empty() {
let last: (u64, u64) = segs[(segs.len() as u64).wrapping_sub(1) as usize];
if !(last.1.wrapping_sub(last.0) == 2 && raw[last.0 as usize] == 46 && raw[last.0.wrapping_add(1) as usize] == 46) {
segs.truncate((segs.len() as u64).wrapping_sub(1) as usize);
continue;
}
}
if abs {
continue;
}
}
segs.push((st, i));
}
let mut out: Bytes = Bytes::with_capacity((raw.len() as u64).wrapping_add(2) as usize);
match wr.kind {
WinRootKind::DriveAbs => {
rt::push_bytes(&mut out, &raw[..2]);
rt::push_byte(&mut out, 47);
},
WinRootKind::DriveRel => {
rt::push_bytes(&mut out, &raw[..2]);
},
WinRootKind::UncShare => {
rt::push_byte(&mut out, 47);
rt::push_byte(&mut out, 47);
for p in 2u64..wr.root_len {
let b: u8 = raw[p as usize];
rt::push_byte(&mut out, if b == 92 {
47
} else {
b
});
}
if !segs.is_empty() {
rt::push_byte(&mut out, 47);
}
},
WinRootKind::Verbatim => {},
WinRootKind::None => if abs {
rt::push_byte(&mut out, 47);
},
}
for k in 0u64..segs.len() as u64 {
if k > 0 {
rt::push_byte(&mut out, 47);
}
rt::push_bytes(&mut out, &raw[segs[k as usize].0 as usize..segs[k as usize].1 as usize]);
}
if out.is_empty() {
rt::push_byte(&mut out, if abs {
47
} else {
46
});
}
out
}

pub(crate) fn normalize_raw_path(raw: &[u8]) -> Bytes {
normalize_raw_path_in(raw, rt::path::host_flavor())
}

/// Collects ancestor directories strictly above `canon` and bounded by the filesystem/share root
/// (`"/"` on Unix; `"C:/"`, `"\\server\share"`, `"//server/share"`, or `"\\?\C:\"` on Windows),
/// inner-to-outer, never emitting bare `"C:"` or `"\\server"`.
pub(crate) fn collect_ancestors_bytes_in(canon: &[u8], flavor: PathFlavor) -> Vec<RawAncestor> {
let mut out: Vec<RawAncestor> = Vec::new();
let wr: WinRoot = win_root_prefix(canon, flavor);
let floor: u64 = match wr.kind {
WinRootKind::DriveAbs | WinRootKind::UncShare | WinRootKind::Verbatim => if wr.root_len > 0 {
wr.root_len
} else {
1
},
WinRootKind::DriveRel | WinRootKind::None => 1,
};
let pend_stop: u64 = match wr.kind {
WinRootKind::DriveAbs => 2,
WinRootKind::UncShare | WinRootKind::Verbatim => if wr.root_len > 0 {
wr.root_len.wrapping_sub(1)
} else {
0
},
WinRootKind::DriveRel => 2,
WinRootKind::None => 0,
};
let mut end: u64 = canon.len() as u64;
while end > floor && rt::path::is_sep_in(flavor, canon[end.wrapping_sub(1) as usize]) {
end = end.wrapping_sub(1);
}
let mut prefix: Bytes = Bytes::new();
while end > floor {
let mut slash: u64 = end;
while slash > 0 && !rt::path::is_sep_in(flavor, canon[slash.wrapping_sub(1) as usize]) {
slash = slash.wrapping_sub(1);
}
if slash == 0 {
break;
}
let leaf = &canon[slash as usize..end as usize];
let mut pend: u64 = slash.wrapping_sub(1);
while pend > pend_stop && rt::path::is_sep_in(flavor, canon[pend.wrapping_sub(1) as usize]) {
pend = pend.wrapping_sub(1);
}
if pend <= pend_stop {
break;
}
let next_pfx: Bytes = if prefix.is_empty() {
raw_bytes_from_slice(leaf)
} else {
join_path_bytes_in(leaf, &prefix, PathFlavor::Posix)
};
out.push(RawAncestor { dir: raw_bytes_from_slice(&canon[..pend as usize]), prefix: rt::clone_vec(&next_pfx) });
prefix = next_pfx;
end = pend;
}
out
}

pub(crate) fn collect_ancestors_bytes(canon: &[u8]) -> Vec<RawAncestor> {
collect_ancestors_bytes_in(canon, rt::path::host_flavor())
}

/// Records `.git`, `.gitignore`, `.ignore`, or `.rgignore` from one leading-dot entry name.
#[inline]
pub(crate) fn record_dot_entry(leaf: &[u8], kind: FileKind, dm: &mut DirMeta) {
if leaf.len() == 4 && rt::bytes::eq(leaf, b".git") {
dm.local_git = Some(kind);
} else if leaf.len() == 10 && rt::bytes::eq(leaf, b".gitignore") {
dm.has_gitignore = true;
} else if leaf.len() == 7 && rt::bytes::eq(leaf, b".ignore") {
dm.has_ignore = true;
} else if leaf.len() == 9 && rt::bytes::eq(leaf, b".rgignore") {
dm.has_rgignore = true;
} else if leaf.len() == 9 && rt::bytes::eq(leaf, b".fdignore") {
dm.has_fdignore = true;
}
}

#[inline]
pub(crate) fn cmp_raw_item(slab: &[u8], a: RawDirItem, b: RawDirItem) -> Ordering {
let as_: u64 = a.off as u64;
let al: u64 = a.len as u64;
let bs: u64 = b.off as u64;
let bl: u64 = b.len as u64;
if al > 0 && bl > 0 {
let x0: u8 = slab[as_ as usize];
let y0: u8 = slab[bs as usize];
if x0 != y0 {
return if x0 < y0 {
Ordering::Less
} else {
Ordering::Greater
};
}
}
rt::bytes::cmp(&slab[as_ as usize..as_.wrapping_add(al) as usize], &slab[bs as usize..bs.wrapping_add(bl) as usize])
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SortKey {
pub(crate) prefix: u64,
pub(crate) idx: u32,
}

#[inline]
pub(crate) fn prefix_be8(slab: &[u8], off: u64, len: u64) -> u64 {
if len >= 8 {
return load_u64_be(slab, off);
}
let mut v: u64 = 0;
for i in 0u64..len {
v = (v << 8u64) | slab[off.wrapping_add(i) as usize] as u64;
}
v.wrapping_shl(8u64.wrapping_sub(len).wrapping_mul(8) as u32)
}

pub(crate) fn key_tail_lt(slab: &[u8], items: &[RawDirItem], a: SortKey, b: SortKey) -> bool {
let ia: RawDirItem = items[a.idx as u64 as usize];
let ib: RawDirItem = items[b.idx as u64 as usize];
let al: u64 = ia.len as u64;
let bl: u64 = ib.len as u64;
if al > 8 && bl > 8 {
let as_: u64 = ia.off as u64;
let bs: u64 = ib.off as u64;
let o: Ordering = rt::bytes::cmp(&slab[as_.wrapping_add(8) as usize..as_.wrapping_add(al) as usize], &slab[bs.wrapping_add(8) as usize..bs.wrapping_add(bl) as usize]);
if !matches!(o, Ordering::Equal) {
return matches!(o, Ordering::Less);
}
}
if al != bl {
al < bl
} else {
a.idx < b.idx
}
}

#[inline]
pub(crate) fn key_lt(slab: &[u8], items: &[RawDirItem], a: SortKey, b: SortKey) -> bool {
a.prefix < b.prefix || (a.prefix == b.prefix && key_tail_lt(slab, items, a, b))
}

#[inline]
pub(crate) fn swap_key(keys: &mut [SortKey], a: u64, b: u64) {
let t: SortKey = keys[a as usize];
keys[a as usize] = keys[b as usize];
keys[b as usize] = t;
}

pub(crate) fn qsort_keys(slab: &[u8], items: &[RawDirItem], keys: &mut [SortKey], lo_in: u64, hi_in: u64, depth_in: u64) -> bool {
let mut lo: u64 = lo_in;
let mut hi: u64 = hi_in;
let mut depth: u64 = depth_in;
while hi.wrapping_sub(lo) > 20 {
if depth == 0 {
return false;
}
depth = depth.wrapping_sub(1);
let mid: u64 = lo.wrapping_add((hi.wrapping_sub(lo) >> 1u64));
let last: u64 = hi.wrapping_sub(1);
if key_lt(slab, items, keys[mid as usize], keys[lo as usize]) {
swap_key(keys, lo, mid);
}
if key_lt(slab, items, keys[last as usize], keys[lo as usize]) {
swap_key(keys, lo, last);
}
if key_lt(slab, items, keys[last as usize], keys[mid as usize]) {
swap_key(keys, mid, last);
}
let pivot: SortKey = keys[mid as usize];
let mut i: u64 = lo;
let mut j: u64 = last;
loop {
while key_lt(slab, items, keys[i as usize], pivot) {
i = i.wrapping_add(1);
}
while key_lt(slab, items, pivot, keys[j as usize]) {
j = j.wrapping_sub(1);
}
if i >= j {
break;
}
swap_key(keys, i, j);
i = i.wrapping_add(1);
j = j.wrapping_sub(1);
}
let sp: u64 = j.wrapping_add(1);
if sp.wrapping_sub(lo) < hi.wrapping_sub(sp) {
if !qsort_keys(slab, items, keys, lo, sp, depth) {
return false;
}
lo = sp;
} else {
if !qsort_keys(slab, items, keys, sp, hi, depth) {
return false;
}
hi = sp;
}
}
for i in lo.wrapping_add(1)..hi {
let cur: SortKey = keys[i as usize];
let mut j: u64 = i;
while j > lo && key_lt(slab, items, cur, keys[j.wrapping_sub(1) as usize]) {
keys[j as usize] = keys[j.wrapping_sub(1) as usize];
j = j.wrapping_sub(1);
}
keys[j as usize] = cur;
}
true
}

pub(crate) fn sift_down_keys(slab: &[u8], items: &[RawDirItem], kv: &mut [SortKey], start: u64, end: u64) {
let mut root: u64 = start;
loop {
let ch: u64 = root.wrapping_mul(2).wrapping_add(1);
if ch >= end {
break;
}
let big: u64 = if ch.wrapping_add(1) < end && key_lt(slab, items, kv[ch as usize], kv[ch.wrapping_add(1) as usize]) {
ch.wrapping_add(1)
} else {
ch
};
if !key_lt(slab, items, kv[root as usize], kv[big as usize]) {
break;
}
swap_key(kv, root, big);
root = big;
}
}

/// Lexicographically sorts `items` by their name slice in `slab` without indirect closure calls.
pub(crate) fn sort_raw_items(slab: &[u8], items: &mut Vec<RawDirItem>) {
let n: u64 = items.len() as u64;
if n <= 16 {
let iv = &mut items[..n as usize];
for i in 1u64..n {
let cur: RawDirItem = iv[i as usize];
let mut j: u64 = i;
while j > 0 && matches!(cmp_raw_item(slab, cur, iv[j.wrapping_sub(1) as usize]), Ordering::Less) {
iv[j as usize] = iv[j.wrapping_sub(1) as usize];
j = j.wrapping_sub(1);
}
iv[j as usize] = cur;
}
return;
}
let mut keys: Vec<SortKey> = Vec::with_capacity(n as usize);
for i in 0u64..n {
let it: RawDirItem = items[i as usize];
keys.push(SortKey { prefix: prefix_be8(slab, it.off as u64, it.len as u64), idx: i as u32 });
}
let kv = &mut keys[..n as usize];
let iv_ro = &*items;
if !qsort_keys(slab, iv_ro, kv, 0, n, 128) {
let mut s: u64 = n >> 1u64;
while s > 0 {
s = s.wrapping_sub(1);
sift_down_keys(slab, iv_ro, kv, s, n);
}
let mut e: u64 = n;
while e > 1 {
e = e.wrapping_sub(1);
swap_key(kv, 0, e);
sift_down_keys(slab, iv_ro, kv, 0, e);
}
}
let mut out: Vec<RawDirItem> = Vec::with_capacity(n as usize);
for i in 0u64..n {
out.push(items[kv[i as usize].idx as u64 as usize]);
}
*items = out;
}
