//! `apps/bbat/detect.blood`.
use crate::*;

/// Ceiling on the bytes read per side (working-tree file and uncompressed indexed blob, including
/// packed delta bases and intermediates) for git change detection; a larger input is skipped whole
/// rather than half-diffed.
pub const GIT_DIFF_LIMIT: u64 = 4_194_304;

/// Bound the dense gutter independently of diff size: even a tiny hunk can name a distant line.
pub const GIT_LINE_LIMIT: u64 = 4_194_304;

/// Extensions are also language names. `extra_exts` are recognized but omitted by `-L`;
/// aliases like `python3` are names only. Interpreters are whole executable names.
#[derive(Debug)]
pub struct LangSpec {
pub lang: Lang,
pub name: &'static str,
pub extensions: &'static str,
pub extra_exts: &'static str,
pub aliases: &'static str,
pub fence_alias: &'static str,
pub files: &'static str,
pub variants: bool,
pub interpreters: &'static str,
}

pub const SHELL_NAMES: &str = "sh,bash,zsh,ksh,dash,fish";

/// Declaration order is the display order of `--list-languages`.
pub const LANGS: [LangSpec; 24] = [LangSpec { lang: Lang::Plaintext, name: "Plain Text", extensions: "txt,text,log", extra_exts: "plain,plaintext", files: "go.sum,cmakelists.txt", aliases: "", fence_alias: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Rust, name: "Rust", extensions: "rs", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Blood, name: "Blood", extensions: "blood,b2", files: "package.blood,workspace.blood", extra_exts: "", aliases: "", fence_alias: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::TypeScript, name: "TypeScript", extensions: "ts,tsx,mts,cts", interpreters: "ts-node,tsx", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false }, LangSpec { lang: Lang::JavaScript, name: "JavaScript", extensions: "js,jsx,mjs,cjs", interpreters: "node,nodejs,deno,bun", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false }, LangSpec { lang: Lang::Python, name: "Python", extensions: "py,pyi,pyw", aliases: "python3", interpreters: "python", extra_exts: "", fence_alias: "", files: "", variants: false }, LangSpec { lang: Lang::Go, name: "Go", extensions: "go", aliases: "golang", files: "go.mod", extra_exts: "", fence_alias: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::C, name: "C", extensions: "c,h", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Cpp, name: "C++", extensions: "cpp,c++,cxx,cc,hpp,hxx,hh", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Json, name: "JSON", extensions: "json,jsonc,jsonl,ndjson", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Yaml, name: "YAML", extensions: "yaml,yml", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Toml, name: "TOML", extensions: "toml", files: "cargo.lock", extra_exts: "", aliases: "", fence_alias: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Markdown, name: "Markdown", extensions: "md,markdown,mkd,mdx", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Shell, name: "Shell Script", extensions: SHELL_NAMES, aliases: "shell,bourne again shell (bash)", fence_alias: "console", files: ".bashrc,.zshrc,.profile,.bash_profile,.zprofile", interpreters: SHELL_NAMES, extra_exts: "", variants: false }, LangSpec { lang: Lang::Sql, name: "SQL", extensions: "sql,sqlite,postgres,psql,mysql", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Html, name: "HTML", extensions: "html,htm,xhtml,svelte,vue", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Xml, name: "XML", extensions: "xml,svg,plist,xsl,xsd,csproj", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Css, name: "CSS", extensions: "css,scss,sass,less", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Dockerfile, name: "Dockerfile", extensions: "dockerfile,docker,containerfile", files: "dockerfile,containerfile", variants: true, extra_exts: "", aliases: "", fence_alias: "", interpreters: "" }, LangSpec { lang: Lang::Diff, name: "Diff", extensions: "diff,patch,udiff", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Makefile, name: "Makefile", extensions: "makefile,make,mk,gnumakefile", files: "makefile,gnumakefile", extra_exts: "", aliases: "", fence_alias: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Zig, name: "Zig", extensions: "zig,zon", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Java, name: "Java", extensions: "java", extra_exts: "", aliases: "", fence_alias: "", files: "", variants: false, interpreters: "" }, LangSpec { lang: Lang::Ini, name: "INI", extensions: "ini,conf,cfg,config,properties,dotenv,env", files: ".gitignore,.gitattributes,.gitconfig,.editorconfig,.env", extra_exts: "", aliases: "", fence_alias: "", variants: false, interpreters: "" }];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LangLookup {
Extension,
Name,
Fence,
}

pub fn lookup_lang(key: &[u8], lookup: LangLookup) -> Option<Lang> {
if key.is_empty() {
return None;
}
for spec in LANGS.iter() {
if list_has_ci(spec.extensions, key) || list_has_ci(spec.extra_exts, key) {
return Some(spec.lang);
}
if lookup != LangLookup::Extension && (slice_eq_ci(key, 0, key.len() as u64, spec.name) || list_has_ci(spec.aliases, key)) {
return Some(spec.lang);
}
if lookup == LangLookup::Fence && slice_eq_ci(key, 0, key.len() as u64, spec.fence_alias) {
return Some(spec.lang);
}
}
None
}

pub fn parse_lang_name(name: &str) -> Result<Lang, Fault> {
Ok(match lookup_lang(name.trim_ascii().as_bytes(), LangLookup::Name) { Some(v) => v, None => return Err(Fault::UnknownLang(rt::owned(&name))) })
}

pub fn format_language_list() -> Str {
let mut out: Str = Str::with_capacity(1024);
for spec in LANGS.iter() {
out.push_str(spec.name);
out.push_str(":");
out.push_str(spec.extensions);
out.push_str("\n");
}
out
}

/// Detect the language from `path` alone (special filename or extension), without reading bytes.
pub(crate) fn detect_lang_by_name(path: &str) -> Option<Lang> {
let start: u64 = basename_start(path);
let base = &path[start as usize..path.len()];
let special: Option<Lang> = special_basename(base);
if matches!(special, Some(_)) {
return special;
}
let base_bytes = base.as_bytes();
let dot: u64 = rt::bytes::rfind_byte(base_bytes, b'.').unwrap_or_else(|| base.len() as u64);
if dot + 1 < base.len() as u64 {
return lookup_lang((&base[(dot + 1) as usize..base.len()]).as_bytes(), LangLookup::Extension);
}
None
}

/// Detect the language of `path` from its name, falling back to `first_line` (the file's first
/// line, empty for stdin) for shebangs and content heuristics.
pub fn detect_lang(path: &str, first_line: &[u8]) -> Lang {
if let Some(found) = detect_lang_by_name(path) {
return found;
}
if first_line.len() >= 2 && first_line[0] == b'#' && first_line[1] == b'!' {
return lang_from_shebang(first_line);
}
detect_first_line(first_line)
}

/// Offset just past the last `/` or `\` in `path`, i.e. the first byte of the leaf name.
pub(crate) fn basename_start(path: &str) -> u64 {
let n: u64 = path.len() as u64;
let mut i: u64 = 0;
let mut start: u64 = 0;
while i < n {
let b: u8 = path.as_bytes()[i as usize];
if b == b'/' || b == b'\\' {
start = i + 1;
}
i += 1;
}
start
}

/// Whole filenames win over extensions, including `Dockerfile.<variant>`.
pub fn special_basename(base: &str) -> Option<Lang> {
for spec in LANGS.iter() {
if spec.files.is_empty() {
continue;
}
let end: u64 = if spec.variants {
rt::text::find_byte_in(base, 0, base.len() as u64, b'.')
} else {
base.len() as u64
};
if list_has_ci(spec.files, (&base[..end as usize]).as_bytes()) {
return Some(spec.lang);
}
}
None
}

#[derive(Clone, Copy, Debug)]
pub enum ShebangState {
Exec,
EnvArg,
EnvFlagValue,
}

/// Strip only a complete suffix of decimal components, as in python3.12.
pub fn interpreter_stem_end(name: &[u8]) -> u64 {
let mut i = name.len() as u64;
while i > 0 {
if !is_digit(name[(i - 1) as usize]) {
return name.len() as u64;
}
while i > 0 && is_digit(name[(i - 1) as usize]) {
i -= 1;
}
if i == 0 || name[(i - 1) as usize] != b'.' {
return i;
}
i -= 1;
}
name.len() as u64
}

/// Only the executable determines the language. For env, skip its options and assignments
/// before taking the command's basename; arguments to that command are never inspected.
pub fn lang_from_shebang(line: &[u8]) -> Lang {
let mut at = web_space_end(line, 2);
let mut state: ShebangState = ShebangState::Exec;
while at < line.len() as u64 {
let start = at;
let mut base = at;
while at < line.len() as u64 && !is_space(line[at as usize]) {
if line[at as usize] == b'/' {
base = at + 1;
}
at += 1;
}
let end = at;
while at < line.len() as u64 && is_space(line[at as usize]) {
at += 1;
}
match state {
ShebangState::Exec => if slice_eq_str(line, base, end, "env") {
state = ShebangState::EnvArg;
continue;
},
ShebangState::EnvFlagValue => {
state = ShebangState::EnvArg;
continue;
},
ShebangState::EnvArg => {
if line[start as usize] == b'-' {
if slice_eq_str(line, start, end, "-u") || slice_eq_str(line, start, end, "-C") || slice_eq_str(line, start, end, "-a") || slice_eq_str(line, start, end, "--unset") || slice_eq_str(line, start, end, "--chdir") || slice_eq_str(line, start, end, "--argv0") {
state = ShebangState::EnvFlagValue;
}
continue;
}
if rt::bytes::find_byte(line, start, end, b'=') < end {
continue;
}
},
}
let name = &line[base as usize..end as usize];
let stem = interpreter_stem_end(name);
for spec in LANGS.iter() {
if list_has_ci(spec.interpreters, name) || (stem < name.len() as u64 && list_has_ci(spec.interpreters, &name[..stem as usize])) {
return spec.lang;
}
}
return Lang::Plaintext;
}
Lang::Plaintext
}

/// Content heuristics for a nameless/no-extension input (stdin, pipes).
pub(crate) fn detect_first_line(line: &[u8]) -> Lang {
let at: u64 = web_space_end(line, 0);
if slice_starts_with(line, at, "<?xml") {
return Lang::Xml;
}
if bytes_starts_ci(line, at, "<!doctype html") || bytes_starts_ci(line, at, "<html") {
return Lang::Html;
}
if slice_starts_with(line, at, "diff --git ") {
return Lang::Diff;
}
if slice_starts_with(line, at, "Index: ") {
return Lang::Diff;
}
// The `+++ ` half of a file header sits on the next line, so only an unmistakable git/unified
// `--- ` prefix counts here: a bare `--- ` is also YAML's document marker.
if slice_starts_with(line, at, "--- a/") || slice_starts_with(line, at, "--- b/") || slice_starts_with(line, at, "--- /dev/null") || slice_starts_with(line, at, "--- @") {
return Lang::Diff;
}
if at < line.len() as u64 {
let b: u8 = line[at as usize];
if b == b'{' && json_object_head(line, at) {
return Lang::Json;
}
if b == b'[' && json_array_head(line, at) {
return Lang::Json;
}
}
Lang::Plaintext
}

/// `{` opening a JSON object: `{` alone, `{"`, `{}` or a brace followed by a newline.
pub(crate) fn json_object_head(line: &[u8], at: u64) -> bool {
let i: u64 = web_space_end(line, at + 1);
if i >= line.len() as u64 {
return true;
}
let b: u8 = line[i as usize];
b == b'"' || b == b'}' || b == b'\r' || b == b'\n'
}

/// `[` opening a JSON array: `[` alone, or an array whose first element can only be a JSON
/// value (so a TOML table header like `[dependencies]` stays plain).
pub(crate) fn json_array_head(line: &[u8], at: u64) -> bool {
let i: u64 = web_space_end(line, at + 1);
if i >= line.len() as u64 {
return true;
}
let b: u8 = line[i as usize];
if b == b'{' || b == b'[' || b == b'"' || b == b']' || b == b'-' || (b >= b'0' && b <= b'9') {
return true;
}
slice_starts_with(line, i, "true") || slice_starts_with(line, i, "false") || slice_starts_with(line, i, "null")
}

/// Case-insensitive ASCII prefix test of `line` at `at`, delegated so the comparison is the one
/// `std.bytes` already owns.
#[inline]
pub(crate) fn bytes_starts_ci(line: &[u8], at: u64, lit: &str) -> bool {
(at + lit.len() as u64) <= line.len() as u64 && rt::bytes::eq_ignore_ascii_case(line, at, at + lit.len() as u64, lit)
}

/// `true` when a chunk carries a UTF-16 byte-order mark, which `bat` treats as binary.
pub fn is_utf16_bom(chunk: &[u8]) -> bool {
if chunk.len() < 2 {
return false;
}
(chunk[0] == 0xFF && chunk[1] == 0xFE) || (chunk[0] == 0xFE && chunk[1] == 0xFF)
}

/// `true` when the binary probe window of `chunk` holds a NUL byte (SIMD `find_byte`) or the chunk
/// starts with a UTF-16 BOM — exactly the test `bat 0.26.1` applies to a file head.
pub fn is_binary_chunk(chunk: &[u8]) -> bool {
if is_utf16_bom(chunk) {
return true;
}
let probe_len: u64 = if (chunk.len() as u64) < BINARY_PROBE_LEN {
chunk.len() as u64
} else {
BINARY_PROBE_LEN
};
rt::bytes::find_byte(chunk, 0, probe_len, 0) < probe_len
}

/// One resolved zero-context diff hunk span (1-based `new_start`, matching unified diff headers).
#[derive(Clone, Copy, Debug)]
pub struct HunkSpan {
pub old_count: u64,
pub new_start: u64,
pub new_count: u64,
}

pub(crate) const GIT_MODE_TYPE_MASK: u32 = 0xF000;

pub(crate) const GIT_MODE_REGULAR: u32 = 0x8000;

pub(crate) const GIT_FLAG_ASSUME_VALID: u16 = 0x8000;

/// `true` when `data` contains a `\r` byte not immediately followed by `\n`.
pub(crate) fn has_bare_cr(data: &[u8]) -> bool {
let n: u64 = data.len() as u64;
let mut at: u64 = 0;
while at < n {
let cr: u64 = rt::bytes::find_byte(data, at, n, b'\r');
if cr >= n {
return false;
}
if cr + 1 >= n || data[(cr + 1) as usize] != b'\n' {
return true;
}
at = cr + 2;
}
false
}

pub(crate) fn diff_gutter(old_bytes: &[u8], work_bytes: &[u8], is_new: bool) -> Vec<ChangeKind> {
if !is_new && rt::bytes::eq(old_bytes, work_bytes) {
return Vec::new();
}
if heme_diff_lib::is_binary(old_bytes) || heme_diff_lib::is_binary(work_bytes) {
return Vec::new();
}
let mut changes: Vec<ChangeKind> = Vec::new();
let edits = heme_diff_lib::diff_lines(old_bytes, work_bytes);
for h in heme_diff_lib::group_hunks(&edits, 0) {
let span: HunkSpan = HunkSpan { old_count: h.a_count, new_start: h.b_start, new_count: h.b_count };
if !apply_hunk_span(span, &mut changes) {
return Vec::new();
}
}
changes
}

pub(crate) fn compute_git_changes_inner(path: &str) -> Result<Vec<ChangeKind>, rt::OneOf2<GitReadError, IoError>> {
let flavor: PathFlavor = rt::path::host_flavor();
if path.is_empty() || rt::path::is_sep_in(flavor, path.as_bytes()[path.len() - 1]) {
return Ok(Vec::new());
}
let name: Str = match rt::path::file_name_in(flavor, path) { Ok(v) => v, Err(NotFound {  }) => return Ok(Vec::new()), };
let st: Stat = rt::sys::fs::lstat(path).map_err(rt::OneOf2::B)?;
if !matches!(st.kind, FileKind::File) || st.len > GIT_DIFF_LIMIT {
return Ok(Vec::new());
}
let parent: Str = match rt::path::parent_in(flavor, path) { Ok(v) => v, Err(NotFound {  }) => Str::lit("."), };
let check_dir: &str = if !parent.is_empty() {
&parent
} else {
"."
};
let (repo, ix) = heme_git::gitindex::open_with(check_dir, heme_git::gitindex::Options::with_oids())
.map_err(|e| match e {
rt::OneOf2::A(_) => rt::OneOf2::A(GitReadError::Index),
rt::OneOf2::B(io) => rt::OneOf2::B(io),
})?;
if repo.bare {
return Ok(Vec::new());
}
let rel: Str = if repo.prefix.len() == 0 {
name.clone()
} else {
rt::text(&[&repo.prefix, &name])
};
let Some(pos) = ix.find(rel.as_bytes()) else {
return Ok(Vec::new());
};
let Some(entry) = ix.entry(pos) else {
return Ok(Vec::new());
};
if !entry.stage0() || entry.skip_worktree() || (entry.flags & GIT_FLAG_ASSUME_VALID) != 0 {
return Ok(Vec::new());
}
if (entry.mode & GIT_MODE_TYPE_MASK) != GIT_MODE_REGULAR {
return Ok(Vec::new());
}
let index_mtime_s = rt::sys::fs::stat(&repo.index_path()).map_or(0, |s| s.modified.ns / 1_000_000_000);
let st_s = st.modified.ns / 1_000_000_000;
if !entry.intent_to_add() && st.modified.ns >= 0 && st.len == entry.size as u64
    && (st.mode as u32 & 0o100) == (entry.mode & 0o100)
    && st_s == entry.mtime_s as i64 && st_s < index_mtime_s
    && heme_git::gitindex::index_stat_matches(&ix, pos, st) {
return Ok(Vec::new());
}
let work = rt::sys::fs::read_regular_bounded_nofollow(path, GIT_DIFF_LIMIT).map_err(rt::OneOf2::B)?;
let old: Vec<u8> = if entry.intent_to_add() {
Vec::new()
} else {
let Some(oid) = ix.entry_oid(pos) else {
return Ok(Vec::new());
};
let data = git_blob::read(&repo, oid).map_err(rt::OneOf2::A)?;
if git_blob::is_lfs(&repo, &rel, &data) {
return Ok(Vec::new());
}
data
};
let old_bytes = &old[..];
let work_raw = &work[..];
let use_norm: bool = !entry.intent_to_add() && !is_binary_chunk(old_bytes) && !is_binary_chunk(work_raw) && rt::bytes::find_byte(old_bytes, 0, old_bytes.len() as u64, b'\r') == old_bytes.len() as u64 && heme_diff_lib::contains_crlf(work_raw) && !has_bare_cr(work_raw);
if use_norm {
let norm = heme_diff_lib::lf_view(work_raw);
return Ok(diff_gutter(old_bytes, &norm, false));
}
Ok(diff_gutter(old_bytes, work_raw, entry.intent_to_add()))
}

/// Diff the working-tree file at `path` against its staged index blob in process via `pkg/git`,
/// without requiring a `git` executable.
///
/// For non-binary, LF-only indexed text (no `\r` byte) whose working-tree copy contains `\r\n` and
/// no bare `\r`, CRLF is normalized to LF before diffing so CRLF checkouts (via repo/global config
/// or `.gitattributes`) show only real edits; a pure LF-to-CRLF-only conversion on such a file is
/// not marked, while files with bare CR or CRLF in the index are compared byte-for-byte.
///
/// A path outside a working-tree repository, a clean or untracked or non-regular entry, a Git LFS
/// entry, an unreadable or unsupported index/object, a binary blob, or a side exceeding
/// `GIT_DIFF_LIMIT` yields an empty list.
pub fn compute_git_changes(path: &str) -> Vec<ChangeKind> {
compute_git_changes_inner(path).unwrap_or_default()
}

/// Fold one resolved hunk span into the one-based gutter, rejecting out-of-bounds or overflowing
/// intervals before growing `changes`.
pub(crate) fn apply_hunk_span(h: HunkSpan, changes: &mut Vec<ChangeKind>) -> bool {
if h.new_count > 0 {
let kind: ChangeKind = if h.old_count == 0 {
ChangeKind::Added
} else {
ChangeKind::Modified
};
return mark_lines(changes, h.new_start, h.new_count, kind);
}
if h.old_count == 0 {
return h.new_start <= GIT_LINE_LIMIT;
}
if h.new_start == 0 {
return mark_lines(changes, 1, 1, ChangeKind::RemovedAbove);
}
mark_lines(changes, h.new_start, 1, ChangeKind::RemovedBelow)
}

/// Check the entire interval before computing its end or growing the one-based table.
pub(crate) fn mark_lines(changes: &mut Vec<ChangeKind>, start: u64, count: u64, kind: ChangeKind) -> bool {
if start == 0 || start > GIT_LINE_LIMIT || count == 0 {
return false;
}
if count > GIT_LINE_LIMIT - start + 1 {
return false;
}
let end = start + count;
if (changes.len() as u64) < end {
{ let spare__ = end - changes.len() as u64; buf_reserve(changes, spare__) };
}
while (changes.len() as u64) < end {
changes.push(ChangeKind::None);
}
for line in start..end {
changes[line as usize] = kind;
}
true
}
