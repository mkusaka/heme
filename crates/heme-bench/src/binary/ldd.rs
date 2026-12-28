//! `apps/bbench/binary/ldd.blood`.
use crate::*;

/// Resolved `DT_NEEDED` shared-library set for one Linux ELF binary.
#[derive(Debug)]
pub struct LddResult {
pub paths: Vec<Str>,
pub unresolved: Vec<Str>,
pub truncated: bool,
}

pub(crate) fn find_ascii_sub(hay: &str, needle: &str) -> Option<u64> {
let hn: u64 = hay.len() as u64;
let nn: u64 = needle.len() as u64;
if nn == 0 {
return Some(0);
}
if nn > hn {
return None;
}
let limit: u64 = hn - nn;
let mut i: u64 = 0;
while i <= limit {
let ok: bool = 'find_2: { for k in 0..nn {
if hay.as_bytes()[(i + k) as usize] != needle.as_bytes()[k as usize] {
break 'find_2 false;
}
}
true
 };
if ok {
return Some(i);
}
i += 1;
}
None
}

#[derive(Debug)]
pub(crate) struct LddRel {
pub label: Str,
pub path: Str,
}

#[derive(Debug)]
pub(crate) struct ParsedLdd {
pub paths: Vec<Str>,
pub relative: Vec<LddRel>,
pub matched_names: Vec<Str>,
pub unresolved: Vec<Str>,
}

#[derive(Debug)]
pub struct LddEnv {
pub env: Option<Vec<Str>>,
pub library_path: Str,
pub preload: Str,
pub audit: Str,
pub has_loader_env: bool,
}

pub(crate) fn strip_ldd_addr(raw: &str) -> Str {
let t = raw.trim_ascii();
if t.len() >= 4 && t.ends_with(")") {
if t.starts_with("(0x") {
return Str::new();
}
if t.len() >= 6 {
let mut i: u64 = t.len() as u64 - 1;
while i > 0 {
if t.as_bytes()[i as usize] == b'(' && t.as_bytes()[(i - 1) as usize] == b' ' && t[(i + 1) as usize..t.len()].starts_with("0x") {
return Str::from(t[..(i - 1) as usize].trim_ascii());
}
i -= 1;
}
}
}
rt::owned(&t)
}

pub(crate) fn is_ignored_ldd_dep(name: &str) -> bool {
let base: Str = basename_of_for(name, 1);
base.starts_with("linux-vdso") || base.starts_with("linux-gate") || base.starts_with("ld-linux") || base.starts_with("ld-musl") || name == "statically linked"
}

pub(crate) fn parse_ldd_lines(text: &str) -> ParsedLdd {
let mut paths: Vec<Str> = Vec::new();
let mut relative: Vec<LddRel> = Vec::new();
let mut matched_names: Vec<Str> = Vec::new();
let mut unresolved: Vec<Str> = Vec::new();
for line in rt::text::split(text, "\n").iter() {
let t = line.trim_ascii();
if t.is_empty() || t == "statically linked" || t.starts_with("statically linked ") || t == "not a dynamic executable" {
continue;
}
if let Some(arrow) = find_ascii_sub(t, " => ") {
let lhs = t[..arrow as usize].trim_ascii();
let rhs: Str = strip_ldd_addr(&t[(arrow + 4) as usize..t.len()]);
if lhs.is_empty() || is_ignored_ldd_dep(lhs) {
continue;
}
if rhs.is_empty() {
push_unique_str(&mut unresolved, lhs);
continue;
}
if rhs.starts_with("/") {
if is_ignored_ldd_dep(&rhs) {
push_unique_str(&mut matched_names, lhs);
} else {
paths.push(rhs);
push_unique_str(&mut matched_names, lhs);
}
} else if rhs == "not found" || rhs.starts_with("not found ") {
push_unique_str(&mut unresolved, lhs);
} else if rhs.starts_with("./") || rhs.starts_with("../") || rhs.contains("/") {
if is_ignored_ldd_dep(&rhs) {
push_unique_str(&mut matched_names, lhs);
} else {
relative.push(LddRel { label: rt::owned(&lhs), path: rhs });
}
} else {
push_unique_str(&mut unresolved, lhs);
}
continue;
}
let p: Str = strip_ldd_addr(t);
let had_addr: bool = p.len() < t.len();
if p.is_empty() || is_ignored_ldd_dep(&p) {
continue;
}
if p.starts_with("/") {
push_unique_str(&mut matched_names, &p);
paths.push(p);
} else if p.starts_with("./") || p.starts_with("../") || (had_addr && p.contains("/")) {
relative.push(LddRel { label: p.clone(), path: p });
}
}
ParsedLdd { paths, relative, matched_names, unresolved }
}

pub(crate) fn is_ldd_dep_accounted(nm: &str, paths: &[Str], matched_names: &[Str], unresolved: &[Str]) -> bool {
if is_ignored_ldd_dep(nm) {
return true;
}
for u in unresolved.iter() {
if u == nm {
return true;
}
}
for m in matched_names.iter() {
if m == nm {
return true;
}
}
let has_slash: bool = nm.contains("/");
for p in paths.iter() {
if p == nm {
return true;
}
if !has_slash && basename_of_for(p, 1) == *nm {
return true;
}
}
false
}

/// Marks any `needed_libs` entry missing from `res` (and not a virtual/loader entry) as unresolved.
pub fn reconcile_ldd_needed_with(res: &mut LddResult, matched_names: &[Str], needed_libs: &[Str]) {
for nm in needed_libs.iter() {
if !is_ldd_dep_accounted(nm, &res.paths, matched_names, &res.unresolved) {
push_unique_str(&mut res.unresolved, nm);
}
}
}

/// Parses `ldd` stdout without filesystem access; relative paths are recorded as unresolved so
/// strict callers fail closed unless resolved via [[resolve_ldd_output]].
pub(crate) fn parse_ldd_output(text: &str) -> LddResult {
let parsed: ParsedLdd = parse_ldd_lines(text);
let mut unresolved: Vec<Str> = parsed.unresolved;
for r in parsed.relative.iter() {
push_unique_str(&mut unresolved, &r.label);
}
LddResult { paths: parsed.paths, unresolved, truncated: false }
}

/// Parses `ldd` stdout, resolves relative dependency paths against `cwd` when present and regular,
/// and reconciles the result against `expected_libs` (`DT_NEEDED` and `LD_PRELOAD` entries).
pub fn resolve_ldd_output(text: &str, cwd: &Option<Str>, expected_libs: &[Str]) -> LddResult {
let parsed: ParsedLdd = parse_ldd_lines(text);
let mut paths: Vec<Str> = parsed.paths;
let mut matched_names: Vec<Str> = parsed.matched_names;
let mut unresolved: Vec<Str> = parsed.unresolved;
for r in parsed.relative.iter() {
let resolved: Option<Str> = if cwd.is_some() {
match try_canonicalize_path(&join_cwd_for(cwd, &r.path, 1)) {
Some(abs) => if is_regular_file(&abs) {
Some(abs)
} else {
None
},
None => None,
}
} else {
None
};
match &resolved {
Some(abs) => {
push_unique_str(&mut matched_names, &r.label);
paths.push(rt::owned(&abs));
},
None => push_unique_str(&mut unresolved, &r.label),
}
}
let mut res: LddResult = LddResult { paths, unresolved, truncated: false };
reconcile_ldd_needed_with(&mut res, &matched_names, expected_libs);
res
}

pub(crate) fn is_ld_loader_key(key: &str) -> bool {
key == "LD_LIBRARY_PATH" || key == "LD_PRELOAD" || key == "LD_AUDIT" || key == "LD_DYNAMIC_WEAK" || key == "LD_HWCAP_MASK" || key == "LD_ORIGIN_PATH" || key == "GLIBC_TUNABLES"
}

pub(crate) fn env_entry_key(entry: &str) -> Str {
let eq: u64 = rt::text::find_byte_in(entry, 0, entry.len() as u64, b'=');
if eq < entry.len() as u64 {
Str::from(&entry[..eq as usize])
} else {
Str::new()
}
}

pub(crate) fn env_value_of(envp: &[Str], name: &str) -> Option<Str> {
let mut found: Option<Str> = None;
for entry in envp.iter() {
let eq: u64 = rt::text::find_byte_in(entry, 0, entry.len() as u64, b'=');
if eq == name.len() as u64 && eq < entry.len() as u64 && &entry[..eq as usize] == name {
found = Some(Str::from(&entry[(eq + 1) as usize..entry.len()]));
}
}
found
}

pub(crate) fn split_loader_list(raw: &str, allow_space: bool) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
let mut start: u64 = 0;
let n: u64 = raw.len() as u64;
for i in 0..n {
let b: u8 = raw.as_bytes()[i as usize];
if b == b':' || (allow_space && (b == b' ' || b == b'\t')) {
if i > start {
push_unique_str(&mut out, &Str::from(&raw[start as usize..i as usize]));
}
start = i + 1;
}
}
if start < n {
push_unique_str(&mut out, &Str::from(&raw[start as usize..n as usize]));
}
out
}

/// Builds the environment passed to `ldd` by keeping non-loader parent variables while applying
/// the child's effective loader variables (`LD_AUDIT` is stripped from `ldd` because glibc `ldd`
/// omits audit modules, and returned separately so callers mark it unresolved).
pub fn build_ldd_env(inherited: &[Str], child_env: Option<&[Str]>) -> LddEnv {
let eff = match child_env {
Some(ce) => ce,
None => inherited,
};
let library_path: Str = env_value_of(eff, "LD_LIBRARY_PATH").unwrap_or_default();
let preload: Str = env_value_of(eff, "LD_PRELOAD").unwrap_or_default();
let audit: Str = env_value_of(eff, "LD_AUDIT").unwrap_or_default();
let has_loader_env: bool = 'find_14: { for entry in eff.iter() {
let key: Str = env_entry_key(entry);
if is_ld_loader_key(&key) && !env_value_of(eff, &key).unwrap_or_default().is_empty() {
break 'find_14 true;
}
}
false
 };
if matches!(child_env, None) && audit.is_empty() {
return LddEnv { env: None, library_path, preload, audit, has_loader_env };
}
let mut out: Vec<Str> = Vec::with_capacity(inherited.len() + 4);
for entry in inherited.iter() {
if !is_ld_loader_key(&env_entry_key(entry)) {
out.push(rt::owned(&entry));
}
}
for entry in eff.iter() {
let key: Str = env_entry_key(entry);
if !is_ld_loader_key(&key) || key == "LD_AUDIT" {
continue;
}
let prefix: Str = rt::text(&[&key, &"="]);
let replaced: bool = 'find_18: { for item in out.iter_mut() {
if item.starts_with(&*prefix) {
*item = rt::owned(&entry);
break 'find_18 true;
}
}
false
 };
if !replaced {
out.push(rt::owned(&entry));
}
}
LddEnv { env: Some(out), library_path, preload, audit, has_loader_env }
}

pub(crate) fn run_stdout_bounded(words: &[Str], cwd: &Option<Str>, env: &Option<Vec<Str>>, max_bytes: u64) -> Result<(i32, Str), Str> {
if words.is_empty() {
return Err(Str::lit("empty command"));
}
let mut cmd: Command = rt::sys::command(&words[0]);
for i in 1..words.len() as u64 {
rt::sys::arg(&mut cmd, &words[i as usize]);
}
if let Some(d) = cwd && !d.is_empty() {
rt::sys::in_dir(&mut cmd, d);
}
cmd.env = env.clone();
cmd.stdout = Stream::Capture;
cmd.stderr = Stream::Null;
let out: BytesOutput = match rt::sys::run_bytes(&cmd, max_bytes) { Ok(v) => v, Err(IoError { kind, .. }) => return Err(rt::text(&[&kind])), };
if out.truncated {
return Err(rt::text(&[&"output exceeded ", &max_bytes, &" B limit"]));
}
Ok((exit_to_code(out.status), rt::text::from_utf8_lossy(&out.stdout)))
}

pub(crate) fn dedup_dep_paths(raw: &Vec<Str>, unresolved: &Vec<Str>) -> LddResult {
let mut uniq: Vec<Str> = Vec::new();
let mut truncated: bool = false;
for p in raw.iter() {
let canon: Str = canonicalize_existing_path(p);
let seen: bool = 'find_22: { for u in uniq.iter() {
if *u == canon {
break 'find_22 true;
}
}
false
 };
if seen {
continue;
}
if uniq.len() as u64 >= MAX_ISA_DEPS {
truncated = true;
break;
}
uniq.push(canon);
}
LddResult { paths: uniq, unresolved: rt::clone_vec(unresolved), truncated }
}

pub(crate) fn resolve_soname_in_std_dirs(soname: &str) -> Option<Str> {
if soname.starts_with("/") {
return if is_regular_file(soname) {
Some(rt::owned(&soname))
} else {
None
};
}
let dirs: [Str; 6] = [Str::lit("/lib/x86_64-linux-gnu"), Str::lit("/usr/lib/x86_64-linux-gnu"), Str::lit("/lib64"), Str::lit("/usr/lib64"), Str::lit("/lib"), Str::lit("/usr/lib")];
for d in dirs.iter() {
let cand: Str = rt::text(&[&d, &"/", &soname]);
if is_regular_file(&cand) {
return Some(cand);
}
}
None
}

pub(crate) fn parse_readelf_needed(text: &str) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
for line in rt::text::split(text, "\n").iter() {
if matches!(find_ascii_sub(line, "(NEEDED)"), None) {
continue;
}
let open: u64 = rt::text::find_byte_in(line, 0, line.len() as u64, b'[');
if open < line.len() as u64 {
let close: u64 = rt::text::find_byte_in(line, open + 1, line.len() as u64, b']');
if close > open + 1 && close < line.len() as u64 {
push_unique_str(&mut out, line[(open + 1) as usize..close as usize].trim_ascii());
}
}
}
out
}

pub(crate) fn read_elf_needed_libs(safe_path: &str, path_env: &str, os_tag: u8) -> Result<Vec<Str>, Str> {
let Some(re_path) = resolve_executable_on_path_for("readelf", path_env, os_tag) else {
return Err(Str::lit("ldd and readelf unavailable"));
};
let (code, out) = match run_stdout_bounded(&[re_path, Str::lit("-d"), Str::lit("--"), rt::owned(&safe_path)], &None, &None, MAX_LDD_OUTPUT_BYTES) {
Ok(pair) => pair,
Err(e) => return Err(rt::text(&[&"readelf failed: ", &e])),
};
if code != 0 {
return Err(rt::text(&[&"readelf exited with ", &fmt_exit_code(code)]));
}
Ok(parse_readelf_needed(&out))
}

/// Resolves shared-library dependencies of a Linux ELF64 binary via `ldd` under the effective
/// child working directory and loader environment, falling back to `needed_libs` / `readelf -d`
/// probed against standard x86-64 library directories only when no loader env override is active.
pub fn resolve_elf_deps(scan_path: &str, needed_libs: &[Str], path_env: &str, child_cwd: &Option<Str>, child_env: &Option<Vec<Str>>) -> Result<LddResult, Str> {
let os_tag: u8 = target_os() as u8;
let abs_scan: Str = canonicalize_existing_path(scan_path);
let safe_path: Str = safe_objdump_input_path(&abs_scan);
let inherited: Vec<Str> = rt::sys::inherited_env();
let child_env_view: Option<&[Str]> = match child_env {
Some(v) => Some(v),
None => None,
};
let ldd_env: LddEnv = build_ldd_env(&inherited, child_env_view);
let has_loader_env: bool = ldd_env.has_loader_env;
let mut sonames: Vec<Str> = Vec::new();
for nm in needed_libs.iter() {
push_unique_str(&mut sonames, nm);
}
let mut ldd_err: Option<Str> = None;
if let Some(ldd_path) = resolve_executable_on_path_for("ldd", path_env, os_tag) {
match run_stdout_bounded(&[ldd_path, Str::lit("--"), safe_path.clone()], child_cwd, &ldd_env.env, MAX_LDD_OUTPUT_BYTES) {
Ok((0, out)) => {
if sonames.is_empty() {
sonames = match read_elf_needed_libs(&safe_path, path_env, os_tag) {
Ok(re_libs) => rt::clone_vec(&re_libs),
Err(e) => return Err(e.clone()),
};
}
let mut expected: Vec<Str> = rt::clone_vec(&sonames);
for pre in split_loader_list(&ldd_env.preload, true).iter() {
push_unique_str(&mut expected, pre);
}
let rel_base: Option<Str> = match child_cwd {
Some(d) => Some(rt::owned(&d)),
None => try_canonicalize_path("."),
};
let parsed: LddResult = resolve_ldd_output(&out, &rel_base, &expected);
let mut unresolved: Vec<Str> = parsed.unresolved;
for aud in split_loader_list(&ldd_env.audit, false).iter() {
push_unique_str(&mut unresolved, &rt::text(&[&"LD_AUDIT:", &aud]));
}
return Ok(dedup_dep_paths(&parsed.paths, &unresolved));
},
Ok((code, _)) => {
ldd_err = Some(rt::text(&[&"exited with ", &fmt_exit_code(code)]));
},
Err(msg) => {
ldd_err = Some(msg.clone());
},
}
}
if has_loader_env {
return Err(Str::lit("ldd unavailable or failed with active loader environment (LD_LIBRARY_PATH/LD_PRELOAD/LD_AUDIT/LD_DYNAMIC_WEAK/LD_HWCAP_MASK/LD_ORIGIN_PATH/GLIBC_TUNABLES)"));
}
if matches!(child_cwd, Some(_)) && let Some(msg) = &ldd_err {
return Err(rt::text(&[&"ldd failed under working directory: ", &msg]));
}
if sonames.is_empty() {
sonames = match read_elf_needed_libs(&safe_path, path_env, os_tag) {
Ok(v) => rt::clone_vec(&v),
Err(e) => return Err(e.clone()),
};
}
let mut raw: Vec<Str> = Vec::new();
let mut unresolved: Vec<Str> = Vec::new();
for nm in sonames.iter() {
if is_ignored_ldd_dep(nm) {
continue;
}
match resolve_soname_in_std_dirs(nm) {
Some(p) => raw.push(p),
None => push_unique_str(&mut unresolved, nm),
}
}
Ok(dedup_dep_paths(&raw, &unresolved))
}
