//! `apps/bbench/suite/probe_isa.blood`.
use crate::*;

/// Expected binary identity revalidated immediately before each execution (outside the measured
/// timing bracket) when `--check-isa` or `--forbid-avx512` is active.
#[derive(Debug)]
pub(crate) struct IsaRecheck {
pub(crate) isa_mode: IsaMode,
pub(crate) target: BinaryTarget,
pub(crate) display_path: Str,
pub(crate) resolved_exec: Option<Str>,
pub(crate) inspect_path: Str,
}

/// Whether `note` marks an advisory binary already recorded as unverified (such as `> 256 MiB`,
/// script, unknown format/arch, or empty disassembly), excluding verified `"not x86-64"` targets
/// which remain eligible for pre-execution drift checks.
pub(crate) fn is_unverified_isa_note(note: &Option<Str>) -> bool {
match note {
Some(s) => s.starts_with("unverified:"),
None => false,
}
}

pub(crate) fn build_isa_recheck(isa_mode: IsaMode, bin_meta: &Option<BinaryMeta>, bin_target: &Option<BinaryTarget>, is_unix_direct: bool, exec_path: &str, inspect_path: &str) -> Option<IsaRecheck> {
if matches!(isa_mode, IsaMode::Off) {
return None;
}
let Some(tgt) = bin_target else {
return None;
};
let display_path: Str = match bin_meta {
Some(bm) => {
if is_unverified_isa_note(&bm.isa_note) {
return None;
}
bm.path.clone()
},
None => tgt.scan_path.clone(),
};
Some(IsaRecheck { isa_mode, target: BinaryTarget { scan_path: tgt.scan_path.clone(), ..*tgt }, display_path, resolved_exec: if is_unix_direct {
Some(rt::owned(&exec_path))
} else {
None
}, inspect_path: rt::owned(&inspect_path) })
}

pub(crate) fn mark_isa_unverified_before_exec(binaries: &mut Vec<Option<BinaryMeta>>, bin_targets: &mut Vec<Option<BinaryTarget>>, suite_notes: &mut Vec<Str>, idx: u64, reason: &str) {
if idx < binaries.len() as u64 {
if let Some(bm) = binaries[idx as usize].clone() {
binaries[idx as usize] = Some(BinaryMeta { zmm_insns: None, ymm_insns: None, disasm_lines: None, isa_note: Some(Str::lit("unverified: binary changed before execution")), ..bm });
}
}
if idx < bin_targets.len() as u64 {
bin_targets[idx as usize] = None;
}
suite_notes.push(rt::text(&[&reason, &" (unverified)"]));
}

pub(crate) fn check_checked_target(spec: &CommandSpec, cwd: &Option<Str>, envp: &Vec<Str>, path_env: &str, shell: &ShellMode, recheck: &Option<IsaRecheck>, drifted_note: &mut Option<Str>) -> Result<(), SuiteError> {
let Some(rc) = recheck else {
return Ok(());
};
if let Err(isa_err) = verify_checked_target(spec, cwd, rc) {
match rc.isa_mode {
IsaMode::ForbidAvx512 => {
if spec.prepare.is_some() {
let _ = run_cleanup(spec, cwd, envp, path_env, shell, false);
}
return Err(isa_err);
},
IsaMode::Check => {
*drifted_note = Some(isa_err.message());
},
IsaMode::Off => {},
}
}
Ok(())
}

pub(crate) fn run_timed_once(spec: &CommandSpec, exec_path: &str, round: u64, seq: u64, stdin_path: &str, stdout_mode: StdoutMode, cwd: &Option<Str>, envp: &Vec<Str>, path_env: &str, shell: &ShellMode, hw: &HwCounters, measure_hw: bool, recheck: &Option<IsaRecheck>, drifted_note: &mut Option<Str>) -> Result<TimedRun, SuiteError> {
if let Err(message) = run_prepare(spec, cwd, envp, path_env, shell) {
return Err(SuiteError::Process(message));
}
check_checked_target(spec, cwd, envp, path_env, shell, recheck, drifted_note)?;
let res: Result<TimedRun, SuiteError> = {
match unix_run_timed_once(spec, exec_path, round, seq, stdin_path, stdout_mode, cwd, envp, shell, hw, measure_hw) {
Ok(r) => Ok(r),
Err(message) => Err(SuiteError::Process(message)),
}
};
if let Err(message) = run_cleanup(spec, cwd, envp, path_env, shell, res.is_ok()) {
return Err(SuiteError::Process(message));
}
res
}

pub(crate) fn run_linux_rss_probe(spec: &CommandSpec, exec_path: &str, stdin_path: &str, cwd: &Option<Str>, envp: &Vec<Str>, path_env: &str, shell: &ShellMode, recheck: &Option<IsaRecheck>, drifted_note: &mut Option<Str>) -> Result<RssProbeResult, SuiteError> {
if let Err(message) = run_prepare(spec, cwd, envp, path_env, shell) {
return Err(SuiteError::Process(message));
}
check_checked_target(spec, cwd, envp, path_env, shell, recheck, drifted_note)?;
let res: RssProbeResult = linux_probe_peak_rss(exec_path, &spec.argv, envp, stdin_path, cwd);
if let Err(message) = run_cleanup(spec, cwd, envp, path_env, shell, matches!(res, RssProbeResult::Measured(..))) {
return Err(SuiteError::Process(message));
}
Ok(res)
}

pub(crate) fn fill_floored_rss(samples: &mut Vec<Sample>, measured_bytes: u64) {
for sample in samples.iter_mut() {
if sample.peak_rss_bytes == 0 {
sample.peak_rss_bytes = measured_bytes;
}
}
}

/// Runs `spec` once untimed, streaming stdout through `ParityHasher` (`verify_hash`: BLAKE3 default or SHA-256; O(1) 64 KiB buffer in
/// `VerifyOrder.Raw`, or line-sorted in `VerifyOrder.SortedLines`) and reaping exact exit status.
pub(crate) fn run_parity_capture(spec: &CommandSpec, exec_path: &str, verify_order: VerifyOrder, verify_hash: ParityHash, stdin_path: &str, cwd: &Option<Str>, envp: &Vec<Str>, path_env: &str, shell: &ShellMode, recheck: &Option<IsaRecheck>, drifted_note: &mut Option<Str>) -> Result<RawParityCapture, SuiteError> {
if let Err(message) = run_prepare(spec, cwd, envp, path_env, shell) {
return Err(SuiteError::Process(message));
}
check_checked_target(spec, cwd, envp, path_env, shell, recheck, drifted_note)?;
let res: Result<RawParityCapture, SuiteError> = {
match unix_run_parity_capture(spec, exec_path, verify_order, verify_hash, stdin_path, cwd, envp, shell) {
Ok(c) => Ok(c),
Err(message) => Err(SuiteError::Process(message)),
}
};
if let Err(message) = run_cleanup(spec, cwd, envp, path_env, shell, res.is_ok()) {
return Err(SuiteError::Process(message));
}
res
}

pub(crate) fn parity_blake3_field(hash: ParityHash, hex: &str) -> Str {
match hash {
ParityHash::Blake3 => rt::owned(&hex),
ParityHash::Sha256 => Str::new(),
}
}

/// Pure comparison of candidate parity capture against baseline capture using `hash`.
pub(crate) fn judge_candidate_parity_with(base: RawParityCapture, cand: RawParityCapture, order: VerifyOrder, hash: ParityHash) -> ParityRecord {
let sorted: bool = matches!(order, VerifyOrder::SortedLines);
let cand_hex: Str = rt::enc::hex_32(cand.digest);
let base_hex: Str = rt::enc::hex_32(base.digest);
let algo_name: Str = parity_hash_name(hash);
let exit_ok: bool = cand.exit_code == base.exit_code;
let bytes_ok: bool = cand.stdout_bytes == base.stdout_bytes;
let hash_ok: bool = cand_hex == base_hex;
if exit_ok && bytes_ok && hash_ok {
return ParityRecord { checked: true, status: Str::lit("PASS"), matches_baseline: true, exit_code: cand.exit_code, stdout_bytes: cand.stdout_bytes, stdout_blake3: parity_blake3_field(hash, &cand_hex), sorted, reason: Str::new(), parity_hash: Some(algo_name), digest: Some(cand_hex) };
}
let mut reasons: Vec<Str> = Vec::new();
if !exit_ok {
reasons.push(rt::text(&[&"exit ", &fmt_exit_code(cand.exit_code), &" != baseline ", &fmt_exit_code(base.exit_code)]));
}
if !bytes_ok {
reasons.push(rt::text(&[&"stdout ", &cand.stdout_bytes, &" B != baseline ", &base.stdout_bytes, &" B"]));
} else if !hash_ok {
let shown_cand: Str = match hash {
ParityHash::Sha256 => cand_hex.clone(),
ParityHash::Blake3 => if cand_hex.len() >= 16 {
Str::from(&cand_hex[..16])
} else {
cand_hex.clone()
},
};
let shown_base: Str = match hash {
ParityHash::Sha256 => base_hex.clone(),
ParityHash::Blake3 => if base_hex.len() >= 16 {
Str::from(&base_hex[..16])
} else {
base_hex.clone()
},
};
reasons.push(rt::text(&[&"stdout ", &parity_hash_label(hash), &" ", &shown_cand, &" != baseline ", &shown_base]));
}
ParityRecord { checked: true, status: Str::lit("DIFFER"), matches_baseline: false, exit_code: cand.exit_code, stdout_bytes: cand.stdout_bytes, stdout_blake3: parity_blake3_field(hash, &cand_hex), sorted, reason: rt::text::join(&reasons, "; "), parity_hash: Some(algo_name), digest: Some(cand_hex) }
}

pub(crate) fn validate_paths_up_front(opts: &BenchOptions) -> Result<(), Str> {
if let Some(dir) = &opts.cwd {
let ok: bool = match 'try_2: {
let st: Stat = match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(dir)) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(matches!(st.kind, FileKind::Dir))
} { Ok(v) => v, Err(IoError { .. }) => false, };
if !ok {
return Err(rt::text(&[&"--cwd '", &dir, &"': directory does not exist or is not accessible"]));
}
}
if let Some(sf) = &opts.stdin_file {
let ok: Result<bool, Str> = match 'try_3: {
let st: Stat = match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(sf)) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(if matches!(st.kind, FileKind::Dir) {
Err(rt::text(&[&"--stdin '", &sf, &"': path is a directory"]))
} else {
Ok(true)
})
} { Ok(v) => v, Err(IoError { kind, .. }) => Err(rt::text(&[&"--stdin '", &sf, &"': ", &kind])), };
if let Err(msg) = &ok {
return Err(rt::owned(&msg));
}
}
Ok(())
}

pub(crate) fn choose_random_seed(opts: &BenchOptions) -> Option<u64> {
if !matches!(opts.order, Order::Random) {
return opts.seed;
}
Some(opts.seed.unwrap_or(DEFAULT_RANDOM_SEED))
}

#[derive(Debug)]
pub(crate) struct IsaCacheEntry {
pub(crate) target: BinaryTarget,
pub(crate) counts: IsaCounts,
}

pub(crate) fn isa_path_error<T>(path: &str, detail: &str) -> Result<T, SuiteError> {
Err(SuiteError::IsaScanFailed(rt::text(&[&"--check-isa: '", &path, &"' ", &detail])))
}

pub(crate) fn stat_isa_target(display_path: &str, scan_path: &str, when: &str) -> Result<Stat, SuiteError> {
match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(scan_path)) {
Ok(st) => Ok(st),
Err(_) => isa_path_error(display_path, &rt::text(&[&"could not be stat'd ", &when])),
}
}

pub(crate) fn check_resolved_path(path: &str, actual: &str, expected: &str) -> Result<(), SuiteError> {
if actual != expected {
return isa_path_error(path, &rt::text(&[&"resolved to '", &actual, &"' before execution (expected '", &expected, &"')"]));
}
Ok(())
}

pub(crate) fn note_or_fail_isa(mode: IsaMode, notes: &mut Vec<Str>, forbid_msg: &str, note_msg: &str) -> Result<(), SuiteError> {
if matches!(mode, IsaMode::ForbidAvx512) {
return Err(SuiteError::IsaScanFailed(rt::text(&[&"--forbid-avx512: ", &forbid_msg])));
}
notes.push(rt::text(&[&"--check-isa: ", &note_msg]));
Ok(())
}

pub(crate) fn is_known_native_binary(bm: &BinaryMeta) -> bool {
let known_fmt: bool = bm.format == "ELF64" || bm.format == "Mach-O 64" || bm.format == "PE32+";
known_fmt && bm.arch != "unknown" && bm.arch != "noarch" && !bm.arch.is_empty()
}

pub(crate) fn verify_target_identity(display_path: &str, tgt: &BinaryTarget, when: &str) -> Result<(), SuiteError> {
let st: Stat = stat_isa_target(display_path, &tgt.scan_path, when)?;
if !stat_matches_binary_target(st, tgt) {
return isa_path_error(display_path, &rt::text(&[&"changed ", &when]));
}
Ok(())
}

pub(crate) fn verify_scan_target(display_path: &str, tgt: &BinaryTarget, phase: &str) -> Result<(), SuiteError> {
if tgt.file_len > MAX_BIN_INSPECT_BYTES {
return isa_path_error(display_path, &rt::text(&[&"exceeds 256 MiB inspection limit ", &phase, &" disassembly"]));
}
verify_target_identity(display_path, tgt, &rt::text(&[&phase, &" disassembly"]))
}

/// Revalidates that a previously scanned target still resolves to the same canonical path (for
/// direct execution including `--cwd`, symlinks, and bare-name `PATH`, shell commands, and `--bin`),
/// does not resolve to a disallowed shell/wrapper target when invoked via `--shell` without `--bin`,
/// and still matches its captured stat identity before execution.
pub(crate) fn verify_checked_target(spec: &CommandSpec, cwd: &Option<Str>, rc: &IsaRecheck) -> Result<(), SuiteError> {
if matches!(spec.bin_override, None) && let Some(orig_exec) = &rc.resolved_exec && !spec.argv.is_empty() {
let fresh: Str = match resolve_unix_exec_path(&spec.argv[0], &rc.inspect_path) {
Ok(p) => p,
Err(e) => return isa_path_error(&rc.display_path, &rt::text(&[&"failed resolution before execution: ", &e])),
};
check_resolved_path(&rc.display_path, &fresh, orig_exec)?;
}
let is_shell_cmd: bool = matches!(spec.bin_override, None) && matches!(rc.resolved_exec, None) && is_shell_invoked_spec(spec);
match resolve_command_binary(spec, &rc.resolved_exec, cwd, &rc.inspect_path) {
Ok(Some((_, cur_scan_path))) => {
if is_shell_cmd && is_disallowed_shell_target(&cur_scan_path) {
return isa_path_error(&rc.display_path, &rt::text(&[&"resolved to disallowed shell target '", &cur_scan_path, &"' before execution"]));
}
check_resolved_path(&rc.display_path, &cur_scan_path, &rc.target.scan_path)?;
},
Ok(None) => return isa_path_error(&rc.display_path, "could not be resolved before execution"),
Err(e) => return isa_path_error(&rc.display_path, &rt::text(&[&"failed resolution before execution: ", &e])),
}
verify_target_identity(&rc.display_path, &rc.target, "before execution")
}

/// Runs streaming disassembly ISA inspection on every resolved binary once outside the timed
/// loop. Under `--forbid-avx512`, fails closed on unresolved binaries, scripts, oversized files
/// (`> 256 MiB`), unrecognized formats/architectures, and empty disassembly (`disasm_lines == 0`),
/// while skipping known non-x86-64 native binaries with `isa_note: "not x86-64"`. Under advisory
/// `--check-isa`, records explicit unverified/skipped notes in `isa_note` and the returned
/// `Vec<str>` without stamping verified zero counts.
pub(crate) fn scan_cached_isa(display_path: &str, tgt: &BinaryTarget, tool_path: &str, tool_kind: ObjdumpKind, cache: &mut Vec<IsaCacheEntry>) -> Result<IsaCounts, SuiteError> {
for entry in cache.iter() {
if binary_targets_equal(&entry.target, tgt) {
return Ok(entry.counts);
}
}
match scan_binary_isa(tool_path, tool_kind, &tgt.scan_path) {
Ok(c) => {
verify_scan_target(display_path, tgt, "during")?;
cache.push(IsaCacheEntry { target: BinaryTarget { scan_path: tgt.scan_path.clone(), ..*tgt }, counts: c });
Ok(c)
},
Err(message) => Err(SuiteError::IsaScanFailed(message)),
}
}

pub(crate) fn scan_elf_dep_isa(bm: &BinaryMeta, tgt: &BinaryTarget, isa_mode: IsaMode, tool_path: &str, tool_kind: ObjdumpKind, path_env: &str, child_cwd: &Option<Str>, child_env: &Option<Vec<Str>>, cache: &mut Vec<IsaCacheEntry>, notes: &mut Vec<Str>) -> Result<(Option<u64>, Vec<Str>), SuiteError> {
let skip: Str = Str::lit("(pass --no-isa-deps to skip)");
let tool_name: Str = objdump_kind_name(tool_kind);
let mut findings: Vec<Str> = Vec::new();
let deps: LddResult = match resolve_elf_deps(&tgt.scan_path, &bm.needed_libs, path_env, child_cwd, child_env) {
Ok(d) => d,
Err(reason) => {
note_or_fail_isa(isa_mode, notes, &rt::text(&[&"failed resolving DT_NEEDED libraries for '", &bm.path, &"': ", &reason, &" ", &skip]), &rt::text(&[&"'", &bm.path, &"' skipped DT_NEEDED scan (", &reason, &"; unverified)"]))?;
return Ok((None, findings));
},
};
let mut scanned: u64 = 0;
for dep_path in deps.paths.iter() {
let base: Str = basename_of(dep_path);
let st = match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(dep_path)) {
Ok(s) if matches!(s.kind, FileKind::File) => s,
_ => {
findings.push(rt::text(&[&base, &": unverified (unreadable)"]));
note_or_fail_isa(isa_mode, notes, &rt::text(&[&"cannot stat DT_NEEDED library '", &dep_path, &"' for '", &bm.path, &"'"]), &rt::text(&[&"'", &bm.path, &"' dependency '", &base, &"' unreadable (unverified)"]))?;
continue;
},
};
if st.len > MAX_BIN_INSPECT_BYTES {
findings.push(rt::text(&[&base, &": unverified (> 256 MiB)"]));
note_or_fail_isa(isa_mode, notes, &rt::text(&[&"DT_NEEDED library '", &base, &"' for '", &bm.path, &"' exceeds 256 MiB limit ", &skip]), &rt::text(&[&"'", &bm.path, &"' dependency '", &base, &"' exceeds 256 MiB limit (unverified)"]))?;
continue;
}
let dep_tgt: BinaryTarget = binary_target_from_stat(dep_path, st);
let dep_counts: IsaCounts = scan_cached_isa(&base, &dep_tgt, tool_path, tool_kind, cache)?;
scanned += 1;
if dep_counts.disasm_lines == 0 {
let why: Str = Str::lit("produced no disassembled instructions");
findings.push(rt::text(&[&base, &": unverified (no instructions disassembled)"]));
note_or_fail_isa(isa_mode, notes, &rt::text(&[&"DT_NEEDED library '", &base, &"' for '", &bm.path, &"' ", &why]), &rt::text(&[&"'", &bm.path, &"' dependency '", &base, &"' ", &why, &" (unverified)"]))?;
continue;
}
if dep_counts.zmm_insns > 0 {
findings.push(rt::text(&[&base, &": ", &dep_counts.zmm_insns, &" %zmm (may include IFUNC/CPUID runtime dispatch)"]));
if matches!(isa_mode, IsaMode::ForbidAvx512) {
return Err(SuiteError::IsaForbidden(rt::text(&[&"--forbid-avx512: '", &bm.path, &"' dependency '", &base, &"' contains ", &dep_counts.zmm_insns, &" %zmm instruction(s) (scanned with ", &tool_name, &"; may include IFUNC/CPUID runtime dispatch; pass --no-isa-deps to skip)"])));
}
notes.push(rt::text(&[&"--check-isa: '", &bm.path, &"' dependency '", &base, &"' contains ", &dep_counts.zmm_insns, &" %zmm instruction(s) (may include IFUNC/CPUID runtime dispatch)"]));
}
}
for miss in deps.unresolved.iter() {
findings.push(rt::text(&[&miss, &": unverified (not found)"]));
note_or_fail_isa(isa_mode, notes, &rt::text(&[&"unresolved DT_NEEDED library '", &miss, &"' for '", &bm.path, &"' ", &skip]), &rt::text(&[&"'", &bm.path, &"' dependency '", &miss, &"' not found (unverified)"]))?;
}
if deps.truncated {
findings.push(rt::text(&[&"truncated at ", &MAX_ISA_DEPS, &" unique DT_NEEDED libraries"]));
note_or_fail_isa(isa_mode, notes, &rt::text(&[&"'", &bm.path, &"' exceeds ", &MAX_ISA_DEPS, &" unique DT_NEEDED libraries ", &skip]), &rt::text(&[&"'", &bm.path, &"' DT_NEEDED scan truncated at ", &MAX_ISA_DEPS, &" libraries (unverified)"]))?;
}
Ok((Some(scanned), findings))
}

pub(crate) fn apply_isa_scan(binaries: &mut Vec<Option<BinaryMeta>>, targets: &[Option<BinaryTarget>], isa_mode: IsaMode, isa_deps: bool, path_env: &str, child_cwd: &Option<Str>, child_env: &Option<Vec<Str>>) -> Result<Vec<Str>, SuiteError> {
let mut notes: Vec<Str> = Vec::new();
if matches!(isa_mode, IsaMode::Off) {
return Ok(notes);
}
let mut need_tool: bool = false;
for i in 0..binaries.len() as u64 {
let Some(bm) = binaries[i as usize].clone() else {
note_or_fail_isa(isa_mode, &mut notes, &rt::text(&[&"command #", &(i + 1), &" has no resolved binary to scan (pass --bin <PATH>)"]), &rt::text(&[&"command #", &(i + 1), &" skipped (unresolved binary; unverified)"]))?;
continue;
};
if bm.format == "script" {
note_or_fail_isa(isa_mode, &mut notes, &rt::text(&[&"cannot verify script '", &bm.path, &"' (pass --bin <PATH> for its native binary)"]), &rt::text(&[&"skipped script '", &bm.path, &"' (unverified)"]))?;
binaries[i as usize] = Some(BinaryMeta { isa_note: Some(Str::lit("unverified: script")), ..bm });
continue;
}
let skip_reason: Option<(Str, Str)> = if bm.format == "large-file" {
Some((Str::lit("exceeds 256 MiB inspection limit"), Str::lit("> 256 MiB")))
} else if !is_known_native_binary(&bm) {
Some((rt::text(&[&"unrecognized format '", &bm.format, &"', arch '", &bm.arch, &"'"]), Str::lit("unknown format/arch")))
} else {
None
};
if let Some((why, tag)) = &skip_reason {
note_or_fail_isa(isa_mode, &mut notes, &rt::text(&[&"cannot verify '", &bm.path, &"' (", &why, &")"]), &rt::text(&[&"skipped '", &bm.path, &"' (", &why, &"; unverified)"]))?;
binaries[i as usize] = Some(BinaryMeta { isa_note: Some(rt::text(&[&"unverified: ", &tag])), ..bm });
continue;
}
if bm.arch == "x86_64" {
need_tool = true;
}
}
let (tool_path, tool_kind) = if need_tool {
match find_objdump_tool(path_env) {
Some(pair) => pair,
None => return Err(SuiteError::IsaScanFailed(Str::lit("--check-isa: neither llvm-objdump nor objdump was found on PATH"))),
}
} else {
(Str::new(), ObjdumpKind::Objdump)
};
let tool_name: Str = objdump_kind_name(tool_kind);
let mut cache: Vec<IsaCacheEntry> = Vec::new();
for i in 0..binaries.len() as u64 {
let Some(bm) = binaries[i as usize].clone() else {
continue;
};
if !is_known_native_binary(&bm) {
continue;
}
if bm.arch != "x86_64" {
binaries[i as usize] = Some(BinaryMeta { isa_note: Some(Str::lit("not x86-64")), ..bm });
continue;
}
let tgt: BinaryTarget = if i < targets.len() as u64 && let Some(t) = &targets[i as usize] {
BinaryTarget { scan_path: t.scan_path.clone(), ..*t }
} else {
let resolved: Str = canonicalize_existing_path(&bm.path);
let st_init: Stat = stat_isa_target(&bm.path, &resolved, "before disassembly")?;
binary_target_from_stat(&resolved, st_init)
};
verify_scan_target(&bm.path, &tgt, "before")?;
let counts: IsaCounts = scan_cached_isa(&bm.path, &tgt, &tool_path, tool_kind, &mut cache)?;
if counts.disasm_lines == 0 {
note_or_fail_isa(isa_mode, &mut notes, &rt::text(&[&"'", &bm.path, &"' produced no disassembled instructions (scanned with ", &tool_name, &")"]), &rt::text(&[&"'", &bm.path, &"' produced no disassembled instructions via ", &tool_name, &" (unverified)"]))?;
binaries[i as usize] = Some(BinaryMeta { isa_tool: Some(objdump_kind_name(tool_kind)), isa_note: Some(Str::lit("unverified: no instructions disassembled")), ..bm });
continue;
}
if matches!(isa_mode, IsaMode::ForbidAvx512) && counts.zmm_insns > 0 {
return Err(SuiteError::IsaForbidden(rt::text(&[&"--forbid-avx512: '", &bm.path, &"' contains ", &counts.zmm_insns, &" %zmm instruction(s) (scanned with ", &tool_name, &")"])));
}
let scan_deps: bool = isa_deps && cfg!(target_os = "linux") && bm.format == "ELF64" && bm.arch == "x86_64" && (bm.linkage == "dynamic" || !bm.needed_libs.is_empty());
let (dep_scanned, dep_findings) = if scan_deps {
scan_elf_dep_isa(&bm, &tgt, isa_mode, &tool_path, tool_kind, path_env, child_cwd, child_env, &mut cache, &mut notes)?
} else {
(None, Vec::new())
};
binaries[i as usize] = Some(BinaryMeta { isa_tool: Some(objdump_kind_name(tool_kind)), zmm_insns: Some(counts.zmm_insns), ymm_insns: Some(counts.ymm_insns), disasm_lines: Some(counts.disasm_lines), dep_isa_scanned: dep_scanned, dep_isa_findings: dep_findings, ..bm });
}
Ok(notes)
}
