//! `apps/bbat/detect.blood`.
use crate::*;

/// Ceiling on the bytes captured from `git diff`; a larger reply is dropped whole rather than
/// half-parsed, so a gutter never shows a hunk list the diff did not have.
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

/// One parsed `@@ -old[,count] +new[,count] @@` header.
#[derive(Clone, Copy, Debug)]
pub struct HunkSpan {
pub old_count: u64,
pub new_start: u64,
pub new_count: u64,
}

/// Walk parent directories of `start_dir` looking for `.git`, avoiding spawning `git` on files
/// outside any repository.
pub(crate) fn dir_in_git_repo(start_dir: &str) -> bool {
let mut cur: Str = match rt::sys::fs::resolve(start_dir) { Ok(v) => v, Err(IoError { .. }) => return false, };
let mut steps: u64 = 0;
while steps < 64 {
let probe: Str = rt::path::join(&cur, ".git");
let found: bool = match rt::sys::fs::exists(&probe) { Ok(v) => v, Err(IoError { .. }) => false, };
if found {
return true;
}
let parent: Str = match rt::path::parent(&cur) { Ok(v) => v, Err(NotFound {  }) => return false, };
if parent == cur {
return false;
}
cur = parent;
steps += 1;
}
false
}

/// Git global pathspec variables incompatible with `--literal-pathspecs`.
pub const GIT_CONFLICT_PATHSPEC_VARS: [&str; 3] = ["GIT_GLOB_PATHSPECS", "GIT_NOGLOB_PATHSPECS", "GIT_ICASE_PATHSPECS"];

pub fn is_git_conflict_pathspec_key(key: &str, is_win: bool) -> bool {
for name in GIT_CONFLICT_PATHSPEC_VARS.iter().copied() {
let matched: bool = if is_win {
key.eq_ignore_ascii_case(name)
} else {
key == name
};
if matched {
return true;
}
}
false
}

pub fn has_git_conflict_pathspec_env() -> bool {
for name in GIT_CONFLICT_PATHSPEC_VARS.iter().copied() {
if matches!(rt::sys::env::var_bytes(name), Some(_)) {
return true;
}
}
false
}

/// Drop conflicting `GIT_*_PATHSPECS` entries from `envp`, returning `None` when none were present
/// so the child retains default inherited-environment handling.
pub fn git_diff_child_env(envp: &Vec<Str>, is_win: bool) -> Option<Vec<Str>> {
let mut out: Vec<Str> = Vec::with_capacity(envp.len());
let mut stripped: bool = false;
for entry in envp.iter() {
let eq: u64 = rt::text::find_byte_in(entry, 0, entry.len() as u64, b'=');
if eq == 0 || eq >= entry.len() as u64 {
continue;
}
if is_git_conflict_pathspec_key(&entry[..eq as usize], is_win) {
stripped = true;
continue;
}
out.push(rt::owned(&entry));
}
if stripped {
Some(out)
} else {
None
}
}

/// Run `git --literal-pathspecs diff --no-color --no-ext-diff -U0` in the file's own directory,
/// stripping inherited `GIT_{GLOB,NOGLOB,ICASE}_PATHSPECS` variables so Git does not abort on
/// incompatible global pathspec settings. A missing `git`, a path outside a repository, or an
/// unreadable index all yield an empty list.
pub fn compute_git_changes(path: &str) -> Vec<ChangeKind> {
let leaf: u64 = basename_start(path);
let check_dir_own__;
let check_dir: &str = if leaf > 0 {
check_dir_own__ = Str::from(&path[..leaf as usize]);
&*check_dir_own__
} else {
"."
};
if !dir_in_git_repo(check_dir) {
return Vec::new();
}
let name: Str = Str::from(&path[leaf as usize..path.len()]);
let mut cmd: Command = rt::sys::command("git");
cmd.stderr = Stream::Null;
if has_git_conflict_pathspec_env() {
let inherited: Vec<Str> = rt::sys::inherited_env();
cmd.env = git_diff_child_env(&inherited, false);
}
if leaf > 0 {
let dir: Str = Str::from(&path[..leaf as usize]);
rt::sys::in_dir(&mut cmd, &dir);
}
rt::sys::arg(&mut cmd, "--literal-pathspecs");
rt::sys::arg(&mut cmd, "diff");
rt::sys::arg(&mut cmd, "--no-color");
rt::sys::arg(&mut cmd, "--no-ext-diff");
rt::sys::arg(&mut cmd, "-U0");
rt::sys::arg(&mut cmd, "--");
rt::sys::arg(&mut cmd, &name);
let out: BytesOutput = match rt::sys::run_bytes(&cmd, GIT_DIFF_LIMIT) { Ok(v) => v, Err(IoError { .. }) => return Vec::new(), };
if out.truncated || !matches!(out.status, Exit::Code(0)) {
return Vec::new();
}
parse_git_changes(&out.stdout)
}

/// Build a one-based gutter from unified-diff headers. Drop the whole diff if a hunk won't fit.
pub fn parse_git_changes(diff: &[u8]) -> Vec<ChangeKind> {
let mut changes: Vec<ChangeKind> = Vec::new();
let n: u64 = diff.len() as u64;
let mut at: u64 = 0;
while at < n {
let eol: u64 = rt::bytes::find_byte(diff, at, n, b'\n');
if eol - at >= 3 && diff[at as usize] == b'@' && diff[(at + 1) as usize] == b'@' && diff[(at + 2) as usize] == b' ' {
let end = if diff[(eol - 1) as usize] == b'\r' {
eol - 1
} else {
eol
};
if !apply_hunk(&diff[(at + 3) as usize..end as usize], &mut changes) {
return Vec::new();
}
}
at = if eol < n {
eol + 1
} else {
n
};
}
changes
}

/// Fold a hunk into the gutter. Ignore malformed headers, but reject the diff on overflow.
pub(crate) fn apply_hunk(header: &[u8], changes: &mut Vec<ChangeKind>) -> bool {
let h: HunkSpan = match parse_hunk_span(header) { Ok(v) => v, Err(rt::OneOf2::A(Malformed { .. })) => return true, Err(rt::OneOf2::B(Overflow {  })) => return false, };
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

/// After `@@ `, require `-old[,count] +new[,count] @@` before any optional context.
pub(crate) fn parse_hunk_span(d: &[u8]) -> Result<HunkSpan, rt::OneOf2<Malformed, Overflow>> {
let n = d.len() as u64;
if n == 0 || d[0] != b'-' {
return Err(rt::OneOf2::A(Malformed { at: 0 }));
}
let mut at: u64 = 1;
let _ = rt::bytes::parse_u64(d, 10, &mut at)?;
let mut old_count: u64 = 1;
if at < n && d[at as usize] == b',' {
at += 1;
old_count = rt::bytes::parse_u64(d, 10, &mut at)?;
}
if at + 1 >= n || d[at as usize] != b' ' || d[(at + 1) as usize] != b'+' {
return Err(rt::OneOf2::A(Malformed { at }));
}
at += 2;
let new_start = rt::bytes::parse_u64(d, 10, &mut at)?;
let mut new_count: u64 = 1;
if at < n && d[at as usize] == b',' {
at += 1;
new_count = rt::bytes::parse_u64(d, 10, &mut at)?;
}
if n - at < 3 || d[at as usize] != b' ' || d[(at + 1) as usize] != b'@' || d[(at + 2) as usize] != b'@' {
return Err(rt::OneOf2::A(Malformed { at }));
}
if at + 3 < n && d[(at + 3) as usize] != b' ' {
return Err(rt::OneOf2::A(Malformed { at: at + 3 }));
}
Ok(HunkSpan { old_count, new_start, new_count })
}
