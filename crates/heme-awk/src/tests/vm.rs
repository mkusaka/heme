//! `apps/bawk2/vm_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_array::*;
#[allow(unused_imports)]
use crate::tests_compound_assign::*;
#[allow(unused_imports)]
use crate::tests_eval_parity::*;
#[allow(unused_imports)]
use crate::tests_fmt::*;
#[allow(unused_imports)]
use crate::tests_inline_budget::*;
#[allow(unused_imports)]
use crate::tests_num::*;
#[allow(unused_imports)]
use crate::tests_opt::*;
#[allow(unused_imports)]
use crate::tests_parser::*;
#[allow(unused_imports)]
use crate::tests_pinv::*;
#[allow(unused_imports)]
use crate::tests_prefilter_arr_len::*;
#[allow(unused_imports)]
use crate::tests_record::*;
#[allow(unused_imports)]
use crate::tests_regex_ere::*;
#[allow(unused_imports)]
use crate::tests_spine::*;
#[allow(unused_imports)]
use crate::tests_streams::*;
#[allow(unused_imports)]
use crate::tests_value_parity::*;

pub(crate) fn vt_bytes(s: &str) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
if !s.is_empty() {
rt::push_bytes(&mut b, s.as_bytes());
}
b
}

pub(crate) fn vt_sip() -> SipKey {
rt::SipKey::from_bytes([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16])
}

pub(crate) fn count_str_id(sid: StrId, reach: &mut Vec<u32>) {
if !sid.is_dyn() {
return;
}
let idx = sid.index();
if idx < reach.len() as u64 && reach[idx as usize] < u32::MAX {
reach[idx as usize] += 1;
}
}

pub(crate) fn count_val(v: Val, reach: &mut Vec<u32>) {
if v.has_str_id() {
count_str_id(v.str_id(), reach);
}
}

pub(crate) fn count_array(arr: &AwkArray, reach: &mut Vec<u32>) {
if arr.str_id_pages.is_empty() {
return;
}
for i in 0..arr.entry_count {
let p = i >> ARR_PAGE_SHIFT;
let s = i & (ARR_PAGE_SIZE - 1);
let tag = arr.tag_pages[p as usize][s as usize];
if tag == ARR_TAG_STR || tag == ARR_TAG_STRNUM {
if p < arr.str_id_pages.len() as u64 && s < arr.str_id_pages[p as usize].len() as u64 {
count_str_id(arr.str_id_pages[p as usize][s as usize], reach);
}
}
}
}

/// Verifies `StrPool` reference-count balance across every live root in `vm`.
pub(crate) fn vm_verify_str_pool_balanced(vm: &Vm) -> Result<(), RuntimeError> {
let mut reach: Vec<u32> = vec![0; vm.str_pool.refs.len()];
for &v in vm.v_regs.iter() {
count_val(v, &mut reach);
}
for &v in vm.g_v.iter() {
count_val(v, &mut reach);
}
for &v in vm.local_vals.iter() {
count_val(v, &mut reach);
}
for &v in vm.rec.mod_fields.iter() {
count_val(v, &mut reach);
}
for &v in vm.split_rec.mod_fields.iter() {
count_val(v, &mut reach);
}
for &v in vm.tmp_rec.mod_fields.iter() {
count_val(v, &mut reach);
}
count_val(vm.filename, &mut reach);
if let Some(v) = vm.nr_ov {
count_val(v, &mut reach);
}
if let Some(v) = vm.fnr_ov {
count_val(v, &mut reach);
}
if let Some(v) = vm.nf_ov {
count_val(v, &mut reach);
}
if let Some(v) = vm.rstart_ov {
count_val(v, &mut reach);
}
if let Some(v) = vm.rlength_ov {
count_val(v, &mut reach);
}
if let Some(v) = vm.argc_ov {
count_val(v, &mut reach);
}
for &ov in vm.str_spec_ov.iter() {
if let Some(v) = ov {
count_val(v, &mut reach);
}
}
for a in vm.globals_arr.iter() {
count_array(a, &mut reach);
}
for a in vm.array_pool.arrays.iter() {
count_array(a, &mut reach);
}
count_array(&vm.argv_arr, &mut reach);
count_array(&vm.environ_arr, &mut reach);
count_array(&vm.environ_deleted, &mut reach);
assert_str_pool_balanced(&vm.str_pool, &reach, false)
}

/// Drops every live `StrId` held by `vm` so tests can confirm all dynamic pool
/// slots hit `refs == 0`.
pub(crate) fn vm_release_all_strings(vm: &mut Vm) {
vm_unwind_all(vm);
vm_clear_top_vregs(vm);
for item in vm.g_v.iter_mut() {
drop_slot(&mut vm.str_pool, item);
}
let old_fs = vm.rec.saved_fs;
vm.rec.reset(&mut vm.str_pool);
vm.rec.saved_fs = FsSnap::DefaultSpace;
vm_unpin_fs_snap(&mut vm.re_cache, old_fs);
vm.split_rec.reset(&mut vm.str_pool);
vm.tmp_rec.reset(&mut vm.str_pool);
drop_slot(&mut vm.str_pool, &mut vm.filename);
vm_drop_opt_val(&mut vm.str_pool, &mut vm.nr_ov);
vm_drop_opt_val(&mut vm.str_pool, &mut vm.fnr_ov);
vm_drop_opt_val(&mut vm.str_pool, &mut vm.nf_ov);
vm_drop_opt_val(&mut vm.str_pool, &mut vm.rstart_ov);
vm_drop_opt_val(&mut vm.str_pool, &mut vm.rlength_ov);
vm_drop_opt_val(&mut vm.str_pool, &mut vm.argc_ov);
for ov in vm.str_spec_ov.iter_mut() {
vm_drop_opt_val(&mut vm.str_pool, ov);
}
vm.ov_mask = 0;
for item in vm.globals_arr.iter_mut() {
item.clear(&mut vm.str_pool);
}
for array in vm.array_pool.arrays.iter_mut() {
array.clear(&mut vm.str_pool);
}
vm.argv_arr.clear(&mut vm.str_pool);
vm.environ_arr.clear(&mut vm.str_pool);
vm.environ_deleted.clear(&mut vm.str_pool);
}

/// Runs `src` against `stdin_data` via `Vm`, verifies `StrPool` balance both live and after
/// `vm_release_all_strings`, and returns `(exit_code, stdout, runtime_err_opt)`.
pub(crate) fn vt_run_balanced(src: &str, stdin_data: &str, posix_mode: bool, safe_mode: bool) -> (u8, Str, Option<Str>) {
vt_run_balanced_enc(src, stdin_data.as_bytes(), Encoding::Utf8, posix_mode, safe_mode)
}

pub(crate) fn vt_run_balanced_enc(src: &str, stdin_data: &[u8], enc: Encoding, posix_mode: bool, safe_mode: bool) -> (u8, Str, Option<Str>) {
{
let _layer_18 = rt::sys::MemFs::provide();
let _layer_19 = rt::sys::stdio::Capture::provide();
let _layer_20 = rt::sys::env::Test::provide();
let _layer_21 = rt::sys::clock::Fixed::provide();
let _layer_22 = rt::sys::process::Test::provide();

rt::sys::stdio::Capture::feed(stdin_data);
let ast: ProgramAst = match parse_program_safe(vt_bytes(src), posix_mode, enc, safe_mode) { Ok(v) => v, Err(ParseError { msg, .. }) => return (2, Str::new(), Some(msg)), };
let mut re_cache: RegexCache = RegexCache::new();
let prog: CompiledProg = match compile_and_optimize(ast, &mut re_cache, &CompileOpts { safe_mode, posix_mode, enc, cli_vars: Vec::new() }) { Ok(v) => v, Err(CompileError { msg, .. }) => return (2, Str::new(), Some(msg)), };
let mut vm: Vm = Vm::new(prog, re_cache, enc, posix_mode, safe_mode, vt_sip());
let res: Result<u8, RuntimeError> = match 'try_15: {
match vm.init_cli_args(b"bawk2", Vec::new()) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(Ok(match vm.run() { Ok(v) => v, Err(e) => break 'try_15 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
let bal_ok1 = match 'try_16: {
match vm_verify_str_pool_balanced(&vm) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
let iters_empty: bool = vm.iters.is_empty();
let frames_empty: bool = vm.frames.is_empty();
vm_release_all_strings(&mut vm);
let zeros: Vec<u32> = vec![0; vm.str_pool.refs.len()];
let bal_ok2: bool = match 'try_17: {
match assert_str_pool_balanced(&vm.str_pool, &zeros, false) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
vm.close();
let out_vec: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let out_str: Str = rt::text::from_utf8_lossy(&out_vec);
if !bal_ok1 {
return (99, out_str, Some(Str::lit("str_pool live balance mismatch")));
}
if !bal_ok2 {
return (99, out_str, Some(Str::lit("str_pool post-release balance mismatch")));
}
if !iters_empty {
return (99, out_str, Some(Str::lit("for-in iterators not unwound")));
}
if !frames_empty {
return (99, out_str, Some(Str::lit("call frames not unwound")));
}
match res {
Ok(c) => (c, out_str, None),
Err(RuntimeError { msg, .. }) => (2, out_str, Some(msg)),
}
}
}

pub(crate) fn vt_cli(args: &[Str], stdin_data: &str) -> (u8, Str, Str) {
{
let _layer_24 = rt::sys::MemFs::provide();
let _layer_25 = rt::sys::stdio::Capture::provide();
let _layer_26 = rt::sys::env::Test::provide();
let _layer_27 = rt::sys::clock::Fixed::provide();
let _layer_28 = rt::sys::process::Test::provide();
let _layer_29 = rt::sys::random::Fixed::provide();

rt::sys::stdio::Capture::feed(stdin_data.as_bytes());
let mut raw: Vec<Bytes> = Vec::new();
for i in 0..args.len() as u64 {
raw.push(vt_bytes(&args[i as usize]));
}
let code: u8 = exec_raw_args(b"bawk2", &raw);
let out_v: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let err_v: Vec<u8> = rt::sys::stdio::Capture::stderr_bytes();
let out_s: Str = rt::text::from_utf8_lossy(&out_v);
let err_s: Str = rt::text::from_utf8_lossy(&err_v);
(code, out_s, err_s)
}
}

/// Runs `source` in default UTF-8 mode and asserts exit 0, no error, and `expected` stdout.
pub(crate) fn assert_balanced_output(source: &str, input: &str, expected: &str) {
let (code, output, error) = vt_run_balanced(source, input, false, false);
assert_eq!(code, 0);
assert!(matches!(error, None));
assert_eq!(&*output, AsRef::<str>::as_ref(&expected));
}

/// Runs `source` with `encoding` and asserts exit 0, no error, and `expected` stdout.
pub(crate) fn assert_encoded_output(source: &str, input: &[u8], encoding: Encoding, expected: &str) {
let (code, output, error) = vt_run_balanced_enc(source, input, encoding, false, false);
assert_eq!(code, 0);
assert!(matches!(error, None));
assert_eq!(&*output, AsRef::<str>::as_ref(&expected));
}

/// Runs `source` in default UTF-8 mode and asserts exit 2 with the exact `expected` error.
pub(crate) fn assert_balanced_error(source: &str, input: &str, expected: &str) {
let (code, _, error) = vt_run_balanced(source, input, false, false);
assert_eq!(code, 2);
match error {
Some(message) => { assert_eq!(&*message, AsRef::<str>::as_ref(&expected)); },
None => { assert!(false); },
}
}

/// Runs `source` with `encoding` and asserts exit 2 with an error containing `needle`.
pub(crate) fn assert_encoded_error_contains(source: &str, input: &[u8], encoding: Encoding, needle: &str) {
let (code, _, error) = vt_run_balanced_enc(source, input, encoding, false, false);
assert_eq!(code, 2);
match error {
Some(message) => { assert!(message.contains(needle)); },
None => { assert!(false); },
}
}

/// Runs `vt_cli` and asserts exit 0, empty stderr, and `expected` stdout.
pub(crate) fn assert_command_output(arguments: &[Str], input: &str, expected: &str) {
let (code, output, error_output) = vt_cli(arguments, input);
assert_eq!(code, 0);
assert_eq!(&*error_output, "");
assert_eq!(&*output, AsRef::<str>::as_ref(&expected));
}

/// Writes `files` to a fresh `MemFs`, runs `bawk2`, and returns `(code, stdout, stderr)`.
pub(crate) fn run_command_with_files(files: &[(Str, Str)], arguments: &[Str]) -> Result<(u8, Str, Str), IoError> {
{
let _layer_32 = rt::sys::MemFs::provide();
let _layer_33 = rt::sys::stdio::Capture::provide();
let _layer_34 = rt::sys::env::Test::provide();
let _layer_35 = rt::sys::clock::Fixed::provide();
let _layer_36 = rt::sys::process::Test::provide();
let _layer_37 = rt::sys::random::Fixed::provide();

for (path, contents) in files.iter() {
rt::sys::fs::write(path, &contents.as_bytes().to_vec())?;
}
let mut raw = Vec::new();
for index in 0..arguments.len() as u64 {
raw.push(vt_bytes(&arguments[index as usize]));
}
let code = exec_raw_args(b"bawk2", &raw);
let output_bytes = rt::sys::stdio::Capture::stdout_bytes();
let error_bytes = rt::sys::stdio::Capture::stderr_bytes();
Ok((code, rt::text::from_utf8_lossy(&output_bytes), rt::text::from_utf8_lossy(&error_bytes)))
}
}

/// Writes `files` to a fresh `MemFs`, runs `bawk2`, and asserts exit 0, empty stderr, and stdout.
pub(crate) fn assert_command_files_output(files: &[(Str, Str)], arguments: &[Str], expected: &str) -> Result<(), IoError> {
let (code, output, error_output) = run_command_with_files(files, arguments)?;
assert_eq!(code, 0);
assert_eq!(&*error_output, "");
assert_eq!(&*output, AsRef::<str>::as_ref(&expected));
Ok(())
}

#[test]
fn vm_arithmetic_rhs_assignment_out_of_range_fields_and_0_0() {
rt::testing::check(|| {
assert_balanced_output("BEGIN { print 1 + 2 * 3, \"hi\" }", "", "7 hi\n");
assert_balanced_output("BEGIN { a == b = 1; print a, b }", "", " 1\n");
assert_balanced_output("{ print ($9 == 0), ($9 == \"\") }", "a b\n", "1 1\n");
assert_balanced_output("BEGIN { print 2 ^ 10, -0.0 + 0, 7 % 3, int(-2.9) }", "", "1024 0 1 -2\n");
Ok(())
});
}

#[test]
fn vm_int_preserves_signed_negative_zero() {
rt::testing::check(|| {
let mut src: Str = Str::lit("BEGIN { x = -0.5; y = int(x); a[y] = \"neg\"; a[0] = \"pos\"; ");
src.push_str("printf \"%g %g %g %g %g %.6f %.6f %d %d %s %s %d %d\\n\", ");
src.push_str("y, int(-0.0), int(0.0), int(0.5), int(-1.5), ");
src.push_str("atan2(y, -1), atan2(int(0.0), -1), (y == 0), !y, y \"\", a[y], (0 in a), (\"-0\" in a); ");
src.push_str("print y, int(-0.0), int(0.5), int(-1.5) }");
let want = "-0 -0 0 0 -1 -3.141593 3.141593 1 1 0 pos 1 0\n0 0 0 -1\n";
assert_balanced_output(&src, "", want);
let (c2, o2, e2) = vt_run_balanced(&src, "", true, false);
assert!(c2 == 0 && matches!(e2, None) && o2 == *want);
Ok(())
});
}

#[test]
fn vm_numloopplan_i64_fast_path_exact_0_0_overflow_deopt_and_f64_division_loop() {
rt::testing::check(|| {
assert_balanced_output("BEGIN { s = 0; for (i = 1; i <= 1000; i++) s += i * (-3); print s }", "", "-1501500\n");
// Deopt on 0 * (-3) -> -0.0
assert_balanced_output("BEGIN { s = 0; for (i = 0; i <= 10; i++) { x = i * (-3); if (i == 0) printf \"%.1f \", x; s += x } print s }", "", "-0.0 -165\n");
// Deopt on i53 overflow: IEEE-754 2^53 + 1 rounds to even (2^53), while + 2 advances cleanly.
assert_balanced_output("BEGIN { s = 9007199254740990; for (i = 1; i <= 4; i++) s += 1; printf \"%.0f\\n\", s }", "", "9007199254740992\n");
assert_balanced_output("BEGIN { s = 9007199254740990; for (i = 1; i <= 4; i++) s += 2; printf \"%.0f\\n\", s }", "", "9007199254740998\n");
// f64 mode loop with division
assert_balanced_output("BEGIN { s = 0; for (i = 1; i <= 4; i++) s += 1 / i; printf \"%.4f\\n\", s }", "", "2.0833\n");
Ok(())
});
}

#[test]
fn vm_fields_nf_mutations_regex_fs_range_rules_and_0_rebuild() {
rt::testing::check(|| {
assert_balanced_output("{ $2 = \"X\"; print $0 \"|\" NF }", "a   b   c\n", "a X c|3\n");
assert_balanced_output("{ NF = 2; print $0; NF = 4; $4 = \"z\"; print $0 }", "a b c d\n", "a b\na b  z\n");
assert_balanced_output("BEGIN { FS = \"[,;]+\"; OFS = \"-\" } { $2 = \"MID\"; print $0, NF }", "a,,b;c\n", "a-MID-c-3\n");
assert_balanced_output("/start/,/end/ { print NR \":\" $0 }", "0\nstart\n1\nend\n2\nstart end\n3\n", "2:start\n3:1\n4:end\n6:start end\n");
// Negative NF triggers RuntimeError with balanced pool
let (c5, _, e5) = vt_run_balanced("{ NF = -1 }", "a b\n", false, false);
assert!(c5 == 2 && matches!(e5, Some(_)));
Ok(())
});
}

#[test]
fn vm_begin_end_exit_next_nextfile_inside_functions_and_end_only_input_drain() {
rt::testing::check(|| {
let (c1, o1, _) = vt_run_balanced("BEGIN { print \"B\"; exit 7 } { print \"M\" } END { print \"E\", NF, \"[\" $0 \"]\" }", "hi\n", false, false);
assert!(c1 == 7 && o1 == "B\nE 0 []\n");
let (c2, o2, _) = vt_run_balanced("BEGIN { exit 4 } END { print \"E\"; exit; print \"NO\" }", "", false, false);
assert!(c2 == 4 && o2 == "E\n");
assert_balanced_output("END { print NR }", "a\nb\nc\n", "3\n");
assert_balanced_output("function skip(x) { if (x == 2) next } { skip(NR); print NR }", "a\nb\nc\n", "1\n3\n");
let (c5, _, e5) = vt_run_balanced("function f() { next } BEGIN { f() }", "", false, false);
assert!(c5 == 2 && matches!(e5, Some(_)));
Ok(())
});
}

#[test]
fn vm_functions_recursion_lazy_scalar_array_resolution_and_for_in_cleanup() {
rt::testing::check(|| {
assert_balanced_output("function fact(n) { return n <= 1 ? 1 : n * fact(n - 1) } BEGIN { print fact(10) }", "", "3628800\n");
// Uncommitted local array passed to callee + length(u) without committing kind
assert_balanced_output("function fill(a) { a[\"k\"] = 42 } function g(x) { fill(x); return x[\"k\"] } BEGIN { print length(u), g(); u[1] = 9; print length(u) }", "", "0 42\n1\n");
// An array created in a callee reaches the caller's untyped local, directly, through
// intermediate calls, through recursion, and afresh for each activation.
for (src, want) in [(Str::lit("function f(a) { a[1] = 1 } function g(  b) { f(b); return length(b) } BEGIN { print g() }"), Str::lit("1\n")), (Str::lit("function f(a) { a[1] = 1 } function h(a) { f(a) } function g(  b) { h(b); return (1 in b) b[1] } BEGIN { print g() }"), Str::lit("11\n")), (Str::lit("function f(a) { split(\"x y z\", a) } function g(  b) { f(b); return length(b) } BEGIN { print g() }"), Str::lit("3\n")), (Str::lit("function f(a, n) { if (n) f(a, n - 1); else a[1] = 1 } function g(  b) { f(b, 5); return length(b) } BEGIN { print g() }"), Str::lit("1\n")), (Str::lit("function f(a) { a[length(a)] = 1 } function g(  b) { f(b); f(b); return length(b) } BEGIN { print g(), g() }"), Str::lit("2 2\n"))].iter() {
assert_balanced_output(src, "", want);
}
// for-in with delete during iteration, break, and return
assert_balanced_output("function pick(a,   k) { for (k in a) return k } BEGIN { split(\"x y z\", a); delete a[2]; s = 0; for (k in a) { s++; delete a[k] } print s, length(a) }", "", "2 0\n");
// RuntimeError inside for-in inside recursion unwinds all iterators cleanly
let (c4, _, e4) = vt_run_balanced("function boom(a,   k) { for (k in a) { x = 1 / 0 } } BEGIN { a[1] = \"s\" \"t\"; a[2] = \"u\" \"v\"; boom(a) }", "", false, false);
assert!(c4 == 2 && matches!(e4, Some(_)));
Ok(())
});
}

#[test]
fn vm_builtins_string_concat_cow_split_sub_gsub_match_sprintf_and_utf_8() {
rt::testing::check(|| {
assert_balanced_output("BEGIN { s = \"\"; for (i = 0; i < 1000; i++) s = s \"a\"; t = s; s = s \"b\"; print length(t), length(s) }", "", "1000 1001\n");
assert_balanced_output("BEGIN { n = split(\"65,beta,\", a, \",\"); printf \"%d:%c:%s:[%s]\\n\", n, a[1], a[2], a[3] }", "", "3:A:beta:[]\n");
assert_balanced_output("BEGIN { s = \"foo bar foo\"; c = gsub(/foo/, \"[&]\", s); print c, s }", "", "2 [foo] bar [foo]\n");
assert_balanced_output("BEGIN { r = match(\"abc123def\", /[0-9]+/); print r, RSTART, RLENGTH, index(\"hello\", \"ll\"), substr(\"abcdef\", 0, 2), tolower(\"Hi\"), toupper(\"Hi\") }", "", "4 4 3 3 ab hi HI\n");
assert_balanced_output("BEGIN { srand(42); a = rand(); srand(42); b = rand(); print (a == b), (a >= 0 && a < 1) }", "", "1 1\n");
Ok(())
});
}

#[test]
fn vm_prefilter_chunk_skipping_preserves_nr_fnr_and_disables_on_rs_in_needle() {
rt::testing::check(|| {
assert_balanced_output("/needle/ { print NR, $0 }", "one\ntwo\nneedle here\nfour\nanother needle\nsix\n", "3 needle here\n5 another needle\n");
assert_balanced_output("/foo/ || /bar/", "a\nbar\nc\nfoo\nd\n", "bar\nfoo\n");
assert_balanced_output("BEGIN { RS = \":\" } /a:b/ { print NR }", "x:a:b:y", "");
Ok(())
});
}

#[test]
fn vm_cli_flags_f_v_e_argv_assignments_and_safe() {
rt::testing::check(|| {
assert_command_output(&[Str::lit("-F:"), Str::lit("-vx=10"), Str::lit("-v"), Str::lit("y=\\t"), Str::lit("BEGIN { print x, length(y) } { print $2 }")], "a:b:c\n", "10 1\nb\n");
assert_command_output(&[Str::lit("-e"), Str::lit("BEGIN { a = 3 }"), Str::lit("-e"), Str::lit("BEGIN { print a * 7 }")], "", "21\n");
let (c3, o3, _) = vt_cli(&[Str::lit("-safe"), Str::lit("BEGIN { print (int(system(\"id\"))) }")], "");
assert!(c3 == 2 && o3 == "");
assert_command_output(&[Str::lit("--"), Str::lit("BEGIN { print 99 }")], "", "99\n");
Ok(())
});
}

#[test]
fn vm_file_redirection_and_getline_via_memfs() {
rt::testing::check(|| {
assert_command_files_output(&[(Str::lit("/in.txt"), Str::lit("r1\nr2\n"))], &[Str::lit("BEGIN { print \"hi\" > \"/o.txt\"; print \"lo\" >> \"/o.txt\"; close(\"/o.txt\"); while ((getline line < \"/o.txt\") > 0) print \"G:\" line; close(\"/o.txt\") } { print FILENAME \":\" FNR \":\" $0 }"), Str::lit("x=5"), Str::lit("/in.txt")], "G:hi\nG:lo\n/in.txt:1:r1\n/in.txt:2:r2\n")?;
Ok(())
});
}

pub(crate) fn assert_numeric_files_output(arguments: &[Str], expected: &str) -> Result<(), IoError> {
assert_command_files_output(&[(Str::lit("01"), Str::lit("hello\n")), (Str::lit(" 02 "), Str::lit("world\n")), (Str::lit("2"), Str::lit("two\n"))], arguments, expected)
}

#[test]
fn vm_filename_preserves_numeric_string_status_from_argv() {
rt::testing::check(|| {
let body = r#"{ print FILENAME, (FILENAME == 1), (FILENAME == "01"), (FILENAME == "1"), (ARGV[1] == 1) } END { print FILENAME, (FILENAME == 1) }"#;
assert_numeric_files_output(&[rt::owned(&body), Str::lit("01")], "01 1 1 0 1\n01 1\n")?;
assert_numeric_files_output(&[Str::lit("--posix"), rt::owned(&body), Str::lit("01")], "01 1 1 0 1\n01 1\n")?;
let getline_program = r#"BEGIN { getline; print FILENAME, (FILENAME == 1), (FILENAME == "01"), (FILENAME == "1") }"#;
assert_numeric_files_output(&[Str::lit("--posix"), rt::owned(&getline_program), Str::lit("01")], "01 1 1 0\n")?;
let space_program = r#"{ print "[" FILENAME "]", (FILENAME == 2), (FILENAME == " 02 ") }"#;
assert_numeric_files_output(&[Str::lit("--posix"), rt::owned(&space_program), Str::lit(" 02 ")], "[ 02 ] 1 1\n")?;
// String-literal ARGV assignments stay plain Str, matching gawk, mawk, nawk, and busybox awk.
let literal_program = r#"BEGIN { ARGV[1] = "01"; ARGC = 2 } { print FILENAME, (FILENAME == 1), (FILENAME == "01"), (FILENAME == "1") }"#;
assert_numeric_files_output(&[rt::owned(&literal_program)], "01 0 1 0\n")?;
assert_numeric_files_output(&[Str::lit("--posix"), rt::owned(&literal_program)], "01 0 1 0\n")?;
let numeric_program = r"BEGIN { ARGV[1] = 2; ARGC = 2 } { print FILENAME, (FILENAME < 10), (ARGV[1] < 10) }";
assert_numeric_files_output(&[rt::owned(&numeric_program)], "2 1 1\n")?;
assert_numeric_files_output(&[Str::lit("--posix"), rt::owned(&numeric_program)], "2 1 1\n")?;
let copied_program = r#"BEGIN { ARGV[1] = x; ARGC = 2 } { print FILENAME, (FILENAME == 1), (FILENAME == "01"), (FILENAME == "1") }"#;
assert_numeric_files_output(&[Str::lit("--posix"), Str::lit("-v"), Str::lit("x=01"), rt::owned(&copied_program)], "01 1 1 0\n")?;
let assign_program = r#"BEGIN { FILENAME = "01"; print FILENAME, (FILENAME == 1), (FILENAME == "01") }"#;
assert_numeric_files_output(&[Str::lit("--posix"), rt::owned(&assign_program)], "01 0 1\n")?;
let redirect_program = r#"BEGIN { getline line < "01"; print "[" FILENAME "]", (FILENAME == 1), line }"#;
assert_numeric_files_output(&[Str::lit("--posix"), rt::owned(&redirect_program)], "[] 0 hello\n")?;
assert_command_output(&[Str::lit("--posix"), Str::from(r#"{ print FILENAME, (FILENAME == 0), (FILENAME == "-") }"#), Str::lit("-")], "s\n", "- 0 1\n");
Ok(())
});
}

#[test]
fn vm_recursion_cap_for_in_delete_all_modified_str_field_compare_and_fake_process_pipes() {
rt::testing::check(|| {
assert_balanced_error("function inf(n) { return inf(n + 1) } BEGIN { inf(0) }", "", "function call nesting too deep");
assert_balanced_output("function f(n) { return n == 0 ? 0 : 1 + f(n - 1) } BEGIN { print f(50000) }", "", "50000\n");
// Stack-base u32 guard rejects overflow before narrowing or allocating.
let u32_max: u64 = u32::MAX as u64;
for &(base, add, ok) in [(0u64, 0u64, true), (u32_max, 0, true), (u32_max - 65_536, 65_536, true), (u32_max - 65_535, 65_536, false), (u32_max, 1, false), (u32_max + 1, 0, false), (0, u32_max + 1, false), (u64::MAX, 1, false), (1, u64::MAX, false)].iter() {
let err: Option<Str> = match 'try_40: {
match vm_check_call_u32(base, add) { Ok(v) => v, Err(e) => break 'try_40 Err(e) };
Ok(None)
} { Ok(v) => v, Err(RuntimeError { msg, .. }) => Some(msg), };
if ok {
assert!(matches!(err, None));
} else {
assert!(matches!(err, Some(text_41) if text_41 == "function call nesting too deep"));
}
}
// delete whole array mid-iteration terminates cleanly via clear_epoch
assert_balanced_output("BEGIN { a[1]=1; a[2]=2; a[3]=3; c=0; for (k in a) { c++; delete a } print c, length(a) }", "", "1 0\n");
// Modified field assigned a pure string compares as string, not numeric
assert_balanced_output("{ $1 = \"10\"; print ($1 > 2), ($1 == 10) }", "10\n", "0 1\n");
// sub on $0, $2, array element, and special variable
assert_balanced_output("{ sub(/a/, \"A\"); sub(/b/, \"B\", $2); print $0 }", "ax by\n", "Ax By\n");
// Under Process.Test (no native spawn token), output pipe fails cleanly and input pipe yields -1.
let (c5, _, e5) = vt_run_balanced("BEGIN { print \"x\" | \"cat\" }", "", false, false);
assert!(c5 == 2 && matches!(e5, Some(_)));
assert_balanced_output("BEGIN { print (\"echo hi\" | getline x) }", "", "-1\n");
// getline EOF preserves $0, missing file yields -1
assert_balanced_output("BEGIN { r1 = (getline x < \"/no-such-file\"); print r1 } { r2 = getline; print r2, $0 }", "only\n", "-1\n0 only\n");
// nextfile across two MemFs files
assert_command_files_output(&[(Str::lit("/f1"), Str::lit("1a\n1b\n")), (Str::lit("/f2"), Str::lit("2a\n2b\n"))], &[Str::lit("function jump() { nextfile } { print $0; jump() }"), Str::lit("/f1"), Str::new(), Str::lit("/f2")], "1a\n2a\n")?;
Ok(())
});
}

#[test]
fn vm_semantic_fixes_f_v_order_nf_nf_pow_split_getline_overflow_errmsg() {
rt::testing::check(|| {
// 1. p1_10_fs_flag_order: -F and -v apply in command-line order
assert_command_output(&[Str::lit("-v"), Str::lit("FS=:"), Str::lit("-F,"), Str::lit("{ print NF }")], "a,b,c:d\n", "3\n");
assert_command_output(&[Str::lit("-F,"), Str::lit("-v"), Str::lit("FS=:"), Str::lit("{ print NF }")], "a,b,c:d\n", "2\n");
// 2. t.NF: assigning NF = NF still rebuilds $0 with OFS
assert_balanced_output("BEGIN { OFS = \"|\" } { NF = 2; print }", "a\tb\n", "a|b\n");
// 3. t.addops: exact integer powers via ^, **, ^=, **=
assert_balanced_output("BEGIN { n = 25; a = n ^ 2; b = n ** 2; m = n; m ^= 2; k = n; k **= 2; print (a == 625), (b == 625), (m == 625), (k == 625), 0 ^ 0, (-2) ^ 3 }", "", "1 1 1 1 1 -8\n");
// 4. T.gawk splitwht: regex / / splits single space, string " " collapses whitespace
assert_balanced_output("BEGIN { s = \"a   b\\t\\tc d\"; print split(s, a, \" \"), split(s, b, / /), split(\"a  b\", c, / /), split(\"a  b\", d, \" \") }", "", "4 5 3 2\n");
// Preserved across function inlining
assert_balanced_output("function sp(s, a) { return split(s, a, / /) } BEGIN { print sp(\"a  b\", x) }", "", "3\n");
// 5. T.getline: getline < "-" reads from stdin and close("-") returns 0 then -1
assert_balanced_output("BEGIN { while ((getline line < \"-\") > 0) print line; print close(\"-\"), close(\"-\") }", "r1\nr2\n", "r1\nr2\n0 -1\n");
assert_balanced_output("BEGIN { while (getline < \"-\") print; exit }", "x\ny\n", "x\ny\n");
// 6. T.overflow wording + -safe wording + %z weird printf conversion + duplicate argument
assert_encoded_error_contains("{ print $40000000000000 }", b"x\n", Encoding::Utf8, "out of range field");
let (cs, _, es) = vt_cli(&[Str::lit("-safe"), Str::lit("BEGIN { system(\"true\") }")], "");
assert!(cs == 2 && es.contains("is unsafe"));
assert_encoded_error_contains("BEGIN { printf(\"%z\", \"foo\") }", b"", Encoding::Utf8, "weird printf conversion");
assert_encoded_error_contains("function f(a, a) { return a }", b"", Encoding::Utf8, "duplicate argument");
assert_encoded_error_contains("BEGIN { nope(1) }", b"", Encoding::Utf8, "nope");
Ok(())
});
}

#[test]
fn vm_numloopplan_tier_down_0_0_preservation_mandelbrot_and_multi_loop() {
rt::testing::check(|| {
// Observable -0.0 from MulI preserved via in-place i64 -> f64 tier-down
assert_balanced_output("BEGIN { for (i = 0; i < 1; i++) s = i * (-3); printf \"%g\\n\", s }", "", "-0\n");
// -0.0 entry preserved: -0.0 + (-0.0) == -0.0
assert_balanced_output("BEGIN { s = -0.0; for (i = 0; i < 1; i++) s += i * (-3); printf \"%g\\n\", s }", "", "-0\n");
// Unobservable -0.0 stays exact (+0.0 + (-0.0) == +0.0) in i64 mode
assert_balanced_output("BEGIN { s = 0; for (i = 0; i < 10; i++) s += i * (-3); print s }", "", "-135\n");
// i53 overflow on AddI and MulI tiers down cleanly in place
assert_balanced_output("BEGIN { s = 9007199254740990; for (i = 0; i < 5; i++) s += 2; printf \"%.0f\\n\", s }", "", "9007199254741000\n");
assert_balanced_output("BEGIN { p = 1000000; for (i = 0; i < 4; i++) p = p * 10000; printf \"%.0f\\n\", p }", "", "10000000000000000000000\n");
// Mandelbrot-style && loop executes cleanly and matches expected iteration counts + qualifies for NumLoopPlan
let mandel: Str = Str::lit("BEGIN { sum = 0; for (k = 0; k < 4; k++) { cr = -0.5 + k * 0.6; ci = 0.0; zr = 0.0; zi = 0.0; it = 0; while (it < 50 && zr * zr + zi * zi <= 4.0) { t = zr * zr - zi * zi + cr; zi = 2.0 * zr * zi + ci; zr = t; it++ } sum += it } print sum }");
assert_balanced_output(&mandel, "", "105\n");
let ast_m: ProgramAst = parse_program_safe(vt_bytes(&mandel), false, Encoding::Utf8, false)?;
let mut rc_m: RegexCache = RegexCache::new();
let prog_m: CompiledProg = compile_and_optimize(ast_m, &mut rc_m, &CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Utf8, cli_vars: Vec::new() })?;
assert_eq!(prog_m.num_loops.len() as u64, 1);
// Multiple innermost numeric loops in one function are both extracted
let two_loops: Str = Str::lit("BEGIN { a = 0; for (i = 0; i < 10; i++) a += i; b = 0; for (j = 0; j < 10; j++) b += j * 2; print a, b }");
assert_balanced_output(&two_loops, "", "45 90\n");
let ast_t: ProgramAst = parse_program_safe(vt_bytes(&two_loops), false, Encoding::Utf8, false)?;
let mut rc_t: RegexCache = RegexCache::new();
let prog_t: CompiledProg = compile_and_optimize(ast_t, &mut rc_t, &CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Utf8, cli_vars: Vec::new() })?;
assert_eq!(prog_t.num_loops.len() as u64, 2);
Ok(())
});
}

#[test]
fn vm_split_reuse_equal_grow_shrink_alias_self_array_ops_and_end_multi_chunk() {
rt::testing::check(|| {
// split reuse across grow, equal, shrink, empty, alias preservation, self-split, and delete invalidation
assert_balanced_output("BEGIN { n1 = split(\"a,b\", arr, \",\"); keep = arr[1]; n2 = split(\"10,20,30,40\", arr, \",\"); n3 = split(\"x,y\", arr, \",\"); n4 = split(\"\", arr, \",\"); n5 = split(\"p:q,r\", arr, \",\"); n6 = split(arr[1], arr, \":\"); print n1, n2, n3, n4, n5, n6, keep, arr[1], arr[2], length(arr), (\"01\" in arr), (\"1\" in arr), (\"3\" in arr) }", "", "2 4 2 0 2 2 a p q 2 0 1 0\n");
// delete invalidates split_keys cleanly before next split
assert_balanced_output("BEGIN { split(\"u v w\", a); delete a[2]; print (\"2\" in a), length(a); split(\"1 2 3\", a); print (a[2] == 2), (a[2] == \"02\"), length(a) }", "", "0 2\n1 0 3\n");
// a[k]++ / a[k]-- match a[k] += 1 / -= 1, self-keyed string value a["5"] = "5"; a["5"]++, and a[k] = k; delete a[k]
assert_balanced_output("BEGIN { a[\"x\"]++; a[\"x\"]++; b[\"x\"] += 2; a[\"x\"]--; b[\"x\"] -= 1; k = \"5\"; k = k \"\"; a[k] = k; a[k]++; d[k] = k; delete d[k]; print a[\"x\"], b[\"x\"], a[k], length(d) }", "", "1 1 6 0\n");
// Verify a[k]++ emits Op.ArrAdd (not ArrLd + ArrSt)
let ast_inc: ProgramAst = parse_program_safe(vt_bytes("{ for (i = 1; i <= NF; i++) w[$i]++ }"), false, Encoding::Utf8, false)?;
let mut rc_inc: RegexCache = RegexCache::new();
let prog_inc: CompiledProg = compile_and_optimize(ast_inc, &mut rc_inc, &CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Utf8, cli_vars: Vec::new() })?;
let mut add_cnt: u64 = 0;
for pc in 0..prog_inc.code.len() as u64 {
if prog_inc.code[pc as usize].op == Op::ArrAdd.bytecode_tag() {
add_cnt += 1;
}
}
assert_eq!(add_cnt, 1);
// Multi-chunk (> 64 KiB) input with END { print $0, $1, NF } verifies deferred detach_rec0 on refill/EOF
let mut big: Bytes = Bytes::with_capacity(80_000);
for i in 0u64..4_000 {
rt::push_bytes(&mut big, "row_".as_bytes());
rt::bytes::bytes_::push_u64(&mut big, i);
rt::push_bytes(&mut big, " val_".as_bytes());
rt::bytes::bytes_::push_u64(&mut big, i * 3);
rt::push_byte(&mut big, b'\n');
}
let big_s: Str = rt::text::from_utf8_lossy(&big);
assert_balanced_output("{ s += 1 } END { print s, NF, $0 }", &big_s, "4000 2 row_3999 val_11997\n");
assert_balanced_output("{ s += $1 } END { print s }", "10\n20\n30\n", "60\n");
Ok(())
});
}

#[test]
fn vm_g_f_unboxing_uninit_empty_input_v_argv_exclusion_and_field_fusion() {
rt::testing::check(|| {
// Unboxed global counter/sum: empty input still prints blank line (g_f_init == 0).
let ast_s: ProgramAst = parse_program_safe(vt_bytes("{ s += $1 } END { print s }"), false, Encoding::Utf8, false)?;
let mut rc_s: RegexCache = RegexCache::new();
let prog_s: CompiledProg = compile_and_optimize(ast_s, &mut rc_s, &CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Utf8, cli_vars: Vec::new() })?;
assert!(prog_s.n_global_f >= 1);
let mut has_fld_num: bool = false;
for pc in 0..prog_s.code.len() as u64 {
if prog_s.code[pc as usize].op == Op::LdFldNum.bytecode_tag() {
has_fld_num = true;
}
}
assert!(has_fld_num);
assert_balanced_output("{ s += $1 } END { print s }", "", "\n");
assert_balanced_output("BEGIN { s = 0 } { s += $1 } END { print s }", "", "0\n");
// -v and ARGV mutation exclude globals from g_f unboxing safely.
assert_command_output(&[Str::lit("-v"), Str::lit("s=hello"), Str::lit("END { print s }")], "", "hello\n");
assert_command_output(&[Str::lit("-v"), Str::lit("s=42"), Str::lit("{ s += $1 } END { print s }")], "8\n", "50\n");
assert_command_output(&[Str::lit("BEGIN { ARGV[1] = \"s=99\"; ARGC = 2 } { s += 0 } END { print s }")], "", "99\n");
// CmpFieldNum fusion in both operand orders ($1 < 5 and 10 > $2).
let ast_c: ProgramAst = parse_program_safe(vt_bytes("{ if ($1 < 5 && 10 > $2) c += 1 } END { print c + 0 }"), false, Encoding::Utf8, false)?;
let mut rc_c: RegexCache = RegexCache::new();
let prog_c: CompiledProg = compile_and_optimize(ast_c, &mut rc_c, &CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Utf8, cli_vars: Vec::new() })?;
let mut cmp_cnt: u64 = 0;
for pc in 0..prog_c.code.len() as u64 {
if prog_c.code[pc as usize].op == Op::CmpFieldNum.bytecode_tag() {
cmp_cnt += 1;
}
}
assert!(cmp_cnt >= 2);
assert_balanced_output("{ if ($1 < 5 && 10 > $2) c += 1 } END { print c + 0 }", "3 8\n5 8\n4 12\n2 9\n", "2\n");
// Record-local promotion when unread outside main vs preserved when read in END.
assert_balanced_output("{ t = $1; u = $2; print u, t }", "alpha beta\ngamma delta\n", "beta alpha\ndelta gamma\n");
assert_balanced_output("{ t = $1 } END { print t }", "first\nlast\n", "last\n");
assert_balanced_output("{ s = 0; for (i = 1; i <= NF; i++) s += $i; print s }", "1 2 3 4\n", "10\n");
Ok(())
});
}

#[test]
fn vm_printf_recspan_c_strnum_dirty_0_sprintf_reuse_getline_sub_gsub_concat() {
rt::testing::check(|| {
// printf %c on RecSpan Strnum vs non-Strnum, canonical int, dirty $0, UTF-8 %5s.
assert_balanced_output("{ printf \"%c|%c|%05d|%.0d|%5s\\n\", $1, $2, $3, $4, $5 }", "65 65x 007 0 café\n", "A|6|00007|| café\n");
assert_balanced_output("{ $2 = \"Z\"; printf \"%s|%s\\n\", $1, $0 }", "a b c\n", "a|a Z c\n");
assert_balanced_output("{ r = sprintf(\"%s=%d\", $1, $2); print r }", "k 123\nm -0\n", "k=123\nm=0\n");
// getline var across > 64 KiB refill preserves $0 and $1 of triggering record & Strnum.
let mut big: Bytes = Bytes::with_capacity(80_000);
rt::push_bytes(&mut big, "HEAD_KEY HEAD_VAL\n".as_bytes());
for i in 0u64..4_000 {
rt::push_bytes(&mut big, "line_".as_bytes());
rt::bytes::bytes_::push_u64(&mut big, i);
rt::push_bytes(&mut big, "_payload_padding\n".as_bytes());
}
rt::push_bytes(&mut big, "007\n".as_bytes());
let big_s: Str = rt::text::from_utf8_lossy(&big);
assert_balanced_output("NR == 1 { k = 0; while ((getline x) > 0) { k++; last = x } print k, $1, $0, last, (last == 7) }", &big_s, "4001 HEAD_KEY HEAD_KEY HEAD_VAL 007 1\n");
// getline x < "-" reads stdin.
assert_balanced_output("BEGIN { while ((getline x < \"-\") > 0) n += x; print n }", "10\n20\n", "30\n");
// getline x < file + close(file) invalidates last_in_idx cache.
assert_command_files_output(&[(Str::lit("/gl_a.txt"), Str::lit("one\ntwo\n"))], &[Str::lit("BEGIN { getline a < \"/gl_a.txt\"; getline b < \"/gl_a.txt\"; close(\"/gl_a.txt\"); getline c < \"/gl_a.txt\"; print a, b, c }")], "one two one\n")?;
// sub/gsub: miss, hit on $0, refs==1 SipHash invalidation, refs==2 alias isolation.
assert_balanced_output("BEGIN { s = \"a\" \"xb\"; a[s] = 1; n = gsub(/x/, \"y\", s); print n, s, (s in a), (\"ayb\" in a); t = s; gsub(/y/, \"z\", s); print s, t }", "", "1 ayb 0 0\nazb ayb\n");
assert_balanced_output("{ n = gsub(/foo/, \"bar\"); print n, $0, NF }", "no hit here\nfoo and foo\n", "0 no hit here 3\n2 bar and bar 3\n");
// ConcatAppend single-owner fast path: SipHash invalidation + Strnum clearing + alias isolation.
assert_balanced_output("BEGIN { s = \"4\" \"2\"; a[s] = 1; s = s \"!\"; print s, (s in a); t = s; s = s \"?\"; print s, t }", "", "42! 0\n42!? 42!\n");
// CmpV zero-copy RecSpan vs Str (both orders) + modified field + regex ByteSet FS.
assert_balanced_output("BEGIN { FS = \"[,;]+\" } { print ($1 == \"ok\"), (\"ok\" == $1), ($0 == \"ok,no\"), ($2 == \"no\"); $2 = \"yes\"; print ($2 == \"yes\") }", "ok,no\nok;;no\n", "1 1 1 1\n1\n1 1 0 1\n1\n");
// Direct u8 opcode constants must match Op.bytecode_tag() exactly (OP_COUNT == 68).
assert_eq!(OP_COUNT, 68);
assert!(OP_NOP == Op::Nop.bytecode_tag() && OP_CONST_I == Op::ConstI.bytecode_tag() && OP_CONST_F == Op::ConstF.bytecode_tag());
assert!(OP_CONST_S == Op::ConstS.bytecode_tag() && OP_CONST_U == Op::ConstU.bytecode_tag() && OP_MOV_I == Op::MovI.bytecode_tag());
assert!(OP_MOV_F == Op::MovF.bytecode_tag() && OP_MOV_V == Op::MovV.bytecode_tag() && OP_I2F == Op::I2F.bytecode_tag() && OP_F2I == Op::F2I.bytecode_tag());
assert!(OP_V2I == Op::V2I.bytecode_tag() && OP_V2F == Op::V2F.bytecode_tag() && OP_I2V == Op::I2V.bytecode_tag());
assert!(OP_F2V == Op::F2V.bytecode_tag() && OP_TO_STR == Op::ToStr.bytecode_tag() && OP_PIN_V == Op::PinV.bytecode_tag());
assert!(OP_ADD_I == Op::AddI.bytecode_tag() && OP_SUB_I == Op::SubI.bytecode_tag() && OP_MUL_I == Op::MulI.bytecode_tag());
assert!(OP_DIV_MOD_F == Op::DivModF.bytecode_tag() && OP_ADD_F == Op::AddF.bytecode_tag() && OP_SUB_F == Op::SubF.bytecode_tag());
assert!(OP_MUL_F == Op::MulF.bytecode_tag() && OP_NEG_F == Op::NegF.bytecode_tag() && OP_POW_F == Op::PowF.bytecode_tag());
assert!(OP_CONCAT_APPEND == Op::ConcatAppend.bytecode_tag() && OP_CONCAT_TAKE == Op::ConcatTake.bytecode_tag());
assert!(OP_CMP_I == Op::CmpI.bytecode_tag() && OP_CMP_F == Op::CmpF.bytecode_tag() && OP_CMP_V == Op::CmpV.bytecode_tag());
assert!(OP_CMP_FIELD_NUM == Op::CmpFieldNum.bytecode_tag() && OP_JMP == Op::Jmp.bytecode_tag() && OP_JMP_TRUE == Op::JmpTrue.bytecode_tag());
assert!(OP_JMP_FALSE == Op::JmpFalse.bytecode_tag() && OP_ENTER_NUM_LOOP == Op::EnterNumLoop.bytecode_tag());
assert!(OP_CALL_FN == Op::CallFn.bytecode_tag() && OP_RET == Op::Ret.bytecode_tag() && OP_LD_G == Op::LdG.bytecode_tag());
assert!(OP_ST_G == Op::StG.bytecode_tag() && OP_LD_L == Op::LdL.bytecode_tag() && OP_ST_L == Op::StL.bytecode_tag());
assert!(OP_LD_SPEC == Op::LdSpec.bytecode_tag() && OP_ST_SPEC == Op::StSpec.bytecode_tag() && OP_LD_FLD_V == Op::LdFldV.bytecode_tag());
assert!(OP_LD_FLD_NUM == Op::LdFldNum.bytecode_tag() && OP_ST_FLD == Op::StFld.bytecode_tag() && OP_INC_FLD == Op::IncFld.bytecode_tag());
assert!(OP_NEXT_REC == Op::NextRec.bytecode_tag() && OP_NEXT_FILE == Op::NextFile.bytecode_tag() && OP_EXIT_PROG == Op::ExitProg.bytecode_tag());
assert!(OP_ARR_LD == Op::ArrLd.bytecode_tag() && OP_ARR_ST == Op::ArrSt.bytecode_tag() && OP_ARR_ADD == Op::ArrAdd.bytecode_tag());
assert!(OP_ARR_IN == Op::ArrIn.bytecode_tag() && OP_ARR_DEL == Op::ArrDel.bytecode_tag() && OP_ARR_DEL_ALL == Op::ArrDelAll.bytecode_tag());
assert!(OP_ARR_LEN == Op::ArrLen.bytecode_tag() && OP_FOR_IN_BEG == Op::ForInBeg.bytecode_tag() && OP_FOR_IN_NEXT == Op::ForInNext.bytecode_tag());
assert!(OP_FOR_IN_END == Op::ForInEnd.bytecode_tag() && OP_MATCH_CONST == Op::MatchConst.bytecode_tag() && OP_MATCH_DYN == Op::MatchDyn.bytecode_tag());
assert!(OP_SUB_OP == Op::SubOp.bytecode_tag() && OP_PRINT_REC == Op::PrintRec.bytecode_tag() && OP_PRINT_ARGS == Op::PrintArgs.bytecode_tag());
assert!(OP_PRINT_FMT == Op::PrintFmt.bytecode_tag() && OP_GETLINE == Op::Getline.bytecode_tag() && OP_CALL_BUILTIN == Op::CallBuiltin.bytecode_tag());
assert!(VM_SPEC_NF == SpecialVar::Nf.bytecode_tag() as u32 && VM_BUILTIN_LENGTH == BuiltinFn::Length.bytecode_tag() && VM_BUILTIN_SPLIT == BuiltinFn::Split.bytecode_tag());
assert!(VM_GL_INTO_VAR == GetlineMode::IntoVar.bytecode_tag() && VM_GL_INTO_VAR_FILE == GetlineMode::IntoVarFile.bytecode_tag());
Ok(())
});
}

#[test]
fn vm_p1_regressions_prefilter_record_local_sprintf_sub_numloop_cli_vars_end_forin_sub_convfmt() {
rt::testing::check(|| {
// Conjunction prefilters must evaluate remaining conjuncts.
assert_balanced_output("/foo/ && NR == 1 { print }", "foo1\nfoo2\nbar\nfoo3\n", "foo1\n");
assert_balanced_output("NR == 1 && /foo/ { print }", "foo1\nfoo2\n", "foo1\n");
assert_balanced_output("/foo/ && /bar|baz/ { print }", "foo\nfoo bar\nfoo qux\nbaz foo\n", "foo bar\nbaz foo\n");
assert_balanced_output("/bar|baz/ && /foo/ { print }", "bar\nbar foo\nbaz\nfoo baz\n", "bar foo\nfoo baz\n");
// promote_record_locals_func must block globals written by other functions or ARGV getline.
assert_balanced_output("function f(n) { if (n > 0) f(n - 1); t = 2 } { t = 1; f(0); print t }", "x\ny\n", "2\n2\n");
assert_command_files_output(&[(Str::lit("/p2_f1.txt"), Str::lit("a\n")), (Str::lit("/p2_f2.txt"), Str::lit("b\n"))], &[Str::lit("{ t = 1; getline; print t, $0 }"), Str::lit("/p2_f1.txt"), Str::lit("t=2"), Str::lit("/p2_f2.txt")], "2 b\n")?;
assert_command_files_output(&[(Str::lit("/p2_g1.txt"), Str::lit("a\n")), (Str::lit("/p2_g2.txt"), Str::lit("b\n"))], &[Str::lit("BEGIN { ARGV[2] = \"t=9\"; ARGV[3] = \"/p2_g2.txt\"; ARGC = 4 } { t = 1; getline v; print t, v }"), Str::lit("/p2_g1.txt")], "9 b\n")?;
// Step 8b must not drop StL when local is read by sub/gsub or ArrLen.
assert_balanced_output("function f(a, n,   s) { if (n > 0) return f(a, n - 1); s = sprintf(\"%s\", a); print s; return sub(/h/, \"H\", s) } BEGIN { print f(\"hello\", 0) }", "", "hello\n1\n");
// NumLoopPlan preserves string locals, Uninit on 0-iter & untaken branch, and bool &&/||.
assert_balanced_output("function f(a, n,   i, s) { if (n > 0) return f(a, n - 1); s = a; for (i = 0; i < 0; i++) s = 1; return s } BEGIN { print f(\"keep\", 0) }", "", "keep\n");
assert_balanced_output("BEGIN { n = 0; if (ARGC > 99) n = 1; for (i = 0; i < n; i++) x = 1; print \"<\" x \">\" }", "", "<>\n");
assert_balanced_output("BEGIN { n = 5; for (i = 0; i < n; i++) { if (i > 10) x = 1; if (i == 3) y = 7 } print \"<\" x \"> <\" y \">\" }", "", "<> <7>\n");
assert_balanced_output("BEGIN { a = 2; b = 3; for (i = 0; i < 1; i++) { z1 = (a && b); z2 = (a || b); z3 = (0 && b); z4 = (0 || 0) } print z1, z2, z3, z4 }", "", "1 1 0 0\n");
// -v x=foo survives 0-iteration loop assigning x = 1.
assert_command_output(&[Str::lit("-v"), Str::lit("x=foo"), Str::lit("BEGIN { n = 0; if (ARGC > 99) n = 1; for (i = 0; i < n; i++) x = 1; print x }")], "", "foo\n");
assert_command_output(&[Str::lit("BEGIN { n = 0; if (ARGC > 99) n = 1; getline x; for (i = 0; i < n; i++) x = 1; print x }")], "bar\n", "bar\n");
// END retains last record when reading fields via CmpFieldNum (const & dynamic).
assert_balanced_output("END { print ($1 == 42) }", "42\n", "1\n");
assert_balanced_output("END { k = 1; print ($k == 42) }", "42\n", "1\n");
// for (a in a) fails cleanly at compile time.
let (c7, _, e7) = vt_run_balanced("function f(a) { for (a in a) print 1 } BEGIN { x[1] = 1; f(x) }", "", false, false);
assert!(c7 == 2 && matches!(e7, Some(_)));
// sub slow path (numeric replacement) preserves CONVFMT when rebuilding dirty $0.
assert_balanced_output("BEGIN { $1 = 1.5; $2 = \"x\"; sub(/x/, 2); print \"<\" $0 \">\" }", "", "<1.5 2>\n");
assert_balanced_output("BEGIN { $1 = 1.5; $2 = \"x\"; sub(/z/, 2); print \"<\" $0 \">\" }", "", "<1.5 x>\n");
assert_balanced_output("BEGIN { $1 = 1.5; $2 = \"x\"; k = 0; sub(/x/, 2, $k); print \"<\" $0 \">\" }", "", "<1.5 2>\n");
Ok(())
});
}

#[test]
fn vm_r2_numloopplan_writeback_def_init_stickiness_and_uninit_copy_regressions() {
rt::testing::check(|| {
// Writeback preserved when loop can execute more than once (FN_MAIN, outer loop, user fn).
assert_balanced_output("{ for (i = 0; i < 1; i++) y = ++x; print y }", "a\nb\n", "1\n2\n");
assert_balanced_output("BEGIN { for (k = 0; k < 2; k++) { for (i = 0; i < 1; i++) { if (k == 0) x = 1; else if (x == 0) i = -1 }; print k } }", "", "0\n1\n");
let (cr1c, or1c, er1c) = vt_run_balanced("{ for (i = 0; i < 1; i++) { x = x + 1; d = 1 / (x - 2) }; print \"ok\" }", "a\nb\n", false, false);
assert!(cr1c == 2 && or1c == "ok\n" && matches!(er1c, Some(_)));
assert_balanced_output("function bump(n) { if (n > 0) return bump(n - 1); for (i = 0; i < 1; i++) { x = x + 1; y = x + 0 }; return y } BEGIN { print bump(0), bump(0) }", "", "1 2\n");
// def_init disqualified whenever any active function can store possibly-Uninit into g.
assert_balanced_output("BEGIN { x = 1; x = u; for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\" }", "", "<>\n");
assert_balanced_output("BEGIN { x = 1; if (ARGC > 0) x = u; for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\" }", "", "<>\n");
assert_balanced_output("BEGIN { x = 1 } { for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\"; x = u }", "a\nb\n", "<1>\n<>\n");
assert_balanced_output("function empty(n) { if (n > 0) return empty(n - 1); return } BEGIN { x = 1; x = (ARGC > 0 ? empty(0) : 1); for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\" }", "", "<>\n");
// StG copying possibly-Uninit vreg inside loop preserves Uninit instead of 0.
assert_balanced_output("BEGIN { for (i = 0; i < 1; i++) { if (i == 10) q = 7; z = q } print \"<\" z \">\" }", "", "<>\n");
assert_balanced_output("BEGIN { if (ARGC > 99) x = 1; y = 5; for (i = 0; i < 1; i++) y = x; print \"<\" y \">\" }", "", "<>\n");
Ok(())
});
}

#[test]
fn vm_r4_exit_lbl_bypass_monotonic_pass5_movv_and_live_in_out_loop_reg_regressions() {
rt::testing::check(|| {
// External jumps to exit_lbl do not execute stale exit writebacks.
assert_balanced_output("BEGIN { x = 7 } { if (NR == 2) do { t++; y = ++x } while (t < 1); print y }", "a\nb\n", "\n8\n");
assert_balanced_output("BEGIN { if (ARGC > 100) { x = 1; while (1) x = 2 } print \"<\" x \">\" }", "", "<>\n");
assert_balanced_output("BEGIN { x = 42; y = 7; if (ARGC > 100) while (1) x = 2; print x, y }", "", "42 7\n");
// Ternary with AWK_TY_ANY then-arm retains string/uninit type across pass5.
assert_balanced_output("BEGIN { x = (ARGC > 0 ? FS : 1); for (i = 0; i < 1; i++) r = !x; print r }", "", "0\n");
assert_balanced_output("BEGIN { a[1] = \"9\"; a[2] = \"10\"; x = (ARGC > 0 ? a[1] : 1); y = (ARGC > 0 ? a[2] : 1); for (i = 0; i < 1; i++) r = (x < y); print r }", "", "0\n");
assert_balanced_output("BEGIN { a[1] = \"abc\"; x = (ARGC ? a[1] : 1) } { for (i = 0; i < 1; i++) { y = x + 0; if (!x) x = 1 }; print y }", "a\nb\n", "0\n0\n");
assert_balanced_output("function none_v() { return } BEGIN { x = 1; x = (ARGC > 0 ? none_v() : 2); for (i = 0; i < 0; i++) x = 3; print \"<\" x \">\" }", "", "<>\n");
// Inlined scalar param live-in and live-out of loop are preserved.
assert_balanced_output("function f(a) { for (i = 0; i < 1; i++) { x = a + 1; a = 2 }; return x } BEGIN { if (ARGC) q = 7; print f(q) }", "", "8\n");
assert_balanced_output("function f(a) { for (i = 0; i < 1; i++) { x = a + 1; a = 2 }; return x } BEGIN { if (ARGC) q = 7; g = f(q) } { for (j = 0; j < 1; j++) { y = (g == 2); g++ }; print y }", "a\nb\n", "0\n0\n");
assert_balanced_output("function f(a) { for (i = 0; i < 1; i++) a = 2; return a } BEGIN { print f(7) }", "", "2\n");
assert_balanced_output("function f(a) { for (i = 0; i < 1; i++) a = a + 3; return a } BEGIN { print f(4) }", "", "7\n");
Ok(())
});
}

#[test]
fn vm_invariants_concat_aliasing_gsub_escapes_zero_len_getline_rs_eof_split_alias_array_rebuild_delete_cmpv_utf8() {
rt::testing::check(|| {
// 1. Concat aliasing, self-concat, Strnum clearing on fused ConcatAppend + StG, and empty LHS.
assert_balanced_output("BEGIN { s = \"\"; s = s \"ab\"; t = s; s = s \"cd\"; u = s s; print s, t, u }", "", "abcd ab abcdabcd\n");
assert_balanced_output("{ n = $1; was = (n == 1); n = n \"2\"; print was, n, (n == 12), (n == \"012\") }", "01\n", "1 012 0 1\n");
assert_balanced_output("{ x = $1; y = x; x = x \":\" $2; print x, y, $1 }", "01 2\n", "01:2 01 01\n");
// 2. gsub &, \\&, \\\\, \\\\&, and zero-length matches (default and POSIX).
assert_balanced_output("BEGIN { s = \"a1b2\"; n1 = gsub(/[0-9]/, \"[&]\", s); t = \"x\"; n2 = gsub(/x/, \"\\\\&\", t); u = \"ab\"; n3 = gsub(//, \"-\", u); v = \"aba\"; n4 = gsub(/a*/, \"X\", v); print n1, s, n2, t, n3, u, n4, v }", "", "2 a[1]b[2] 1 & 3 -a-b- 2 XbX\n");
assert_balanced_output("BEGIN { w = \"bb\"; n5 = gsub(/a*/, \"X\", w); print n5, w }", "", "3 XbXbX\n");
let (c2p, o2p, _) = vt_run_balanced("BEGIN { s = \"x\"; gsub(/x/, \"\\\\\\\\\", s); t = \"x\"; gsub(/x/, \"\\\\&\", t); print s, t }", "", true, false);
assert!(c2p == 0 && o2p == "\\ &\n");
// 3. getline EOF (including missing trailing newline), custom single-byte RS, alias preservation across last-use drop.
assert_balanced_output("BEGIN { RS = \";\"; saved = \"\"; while ((r = (getline line)) > 0) { if (saved == \"\") saved = line; out = out \"[\" line \"]\" } print r, saved, out }", "alpha;beta;gamma", "0 alpha [alpha][beta][gamma]\n");
assert_balanced_output("{ a = $0; r1 = (getline b); r2 = (getline c); print r1, r2, a, b, c }", "L1\nL2\n", "1 0 L1 L2 \n");
// Stale v_reg reuse vs live alias inside loop with getline < file.
assert_command_files_output(&[(Str::lit("/w3c_gl.txt"), Str::lit("first\nsecond\nthird"))], &[Str::lit("BEGIN { f = \"/w3c_gl.txt\"; while ((getline ln < f) > 0) { tot += length(ln); if (tot == 5) keep = ln } r = (getline ln < f); close(f); print tot, keep, r }")], "16 first 0\n")?;
// 4. split self-alias (`split(a[1], a, "/")`) and length-change reuse safety.
assert_balanced_output("BEGIN { n1 = split(\"p/q/r/s\", a, \"/\"); n2 = split(\"x/y/z\", a, \"/\"); a[1] = \"u/v/w\"; n3 = split(a[1], a, \"/\"); print n1, n2, n3, a[1], a[2], a[3] }", "", "4 3 3 u v w\n");
// 5. AwkArray rebuild_table + hash_lo_pages + for-in delete across >100 entries + field hash cache invalidation.
assert_balanced_output("BEGIN { for (i = 0; i < 150; i++) a[\"k\" i] = i; s = 0; for (k in a) { s += a[k]; delete a[k] } n = 0; for (k in a) n++; print s, n }", "", "11175 0\n");
assert_balanced_output("{ a[$1]++; $1 = \"mut\"; b[$1]++; print a[\"orig\"], b[\"mut\"], (\"mut\" in a) }", "orig\n", "1 1 0\n");
// 6. pass8d CmpV unboxing with uninit numeric globals.
assert_balanced_output("BEGIN { print (u == 0), (u == \"\"), (u < 1), (u == v); u = 5; v = 5; print (u == v), (u != 0), (u < 3) }", "", "1 1 1 1\n1 1 0\n");
// 7. PrefilterPlan + NR/FNR + Guard-equivalent + UTF-8 tolower/toupper/index.
assert_balanced_output("/alpha|beta/ { n++; last = NR } END { print n, last }", "zero\nalpha\nnope\nbeta\ntail\n", "2 4\n");
assert_balanced_output("{ s = tolower($0); t = toupper(\"cafe\"); print s, t, index(s, \"cafe\"), index(s, \"zzz\") }", "HELLO Cafe WORLD\n", "hello cafe world CAFE 7 0\n");
let mut tl = Bytes::new();
utf_tolower_into("HELLO Café WORLD".as_bytes(), Encoding::Utf8, &mut tl);
assert!(&tl == "hello café world".as_bytes());
let mut tu = Bytes::new();
utf_toupper_into("café".as_bytes(), Encoding::Utf8, &mut tu);
assert!(&tu == "CAFÉ".as_bytes());
assert_eq!(utf_index("hello café world".as_bytes(), "café".as_bytes(), Encoding::Utf8), 7);
assert_eq!(utf_index("hello café world".as_bytes(), b"zzz", Encoding::Utf8), 0);
Ok(())
});
}

#[test]
fn vm_sub_gsub_on_nr_and_fnr_under_active_prefilter_main_end_helper_memfs() {
rt::testing::check(|| {
assert_balanced_output("/hit/ { print sub(/^3$/, \"9\", NR) }", "a\nb\nhit\n", "1\n");
assert_balanced_output("/hit/ { print sub(/^3$/, \"9\", NR), NR }", "a\nb\nhit\n", "1 9\n");
assert_balanced_output("/match/ { print sub(/5/, \"5\", NR) }", "a\nb\nc\nd\nmatch\n", "1\n");
assert_balanced_output("/hit/ { print gsub(/^3$/, \"9\", FNR) }", "a\nb\nhit\n", "1\n");
assert_balanced_output("/hit/ { print gsub(/^3$/, \"9\", FNR), FNR }", "a\nb\nhit\n", "1 9\n");
assert_balanced_output("/match/ { } END { print sub(/^3$/, \"9\", NR) }", "match\na\nb\n", "1\n");
assert_balanced_output("/match/ { } END { print sub(/^3$/, \"9\", NR) }", "a\nb\nc\n", "1\n");
assert_balanced_output("/match/ { } END { print gsub(/^3$/, \"9\", FNR) }", "a\nb\nc\n", "1\n");
assert_balanced_output("function h(n) { if (n > 0) return h(n - 1); return sub(/^3$/, \"9\", NR) } /hit/ { print h(0) }", "a\nb\nhit\n", "1\n");
// Multi-file MemFs: FNR resets on file 2 and counts skipped leading lines.
assert_command_files_output(&[(Str::lit("/w3c_f1.txt"), Str::lit("x\ny\n")), (Str::lit("/w3c_f2.txt"), Str::lit("a\nhit\n"))], &[Str::lit("/hit/ { print gsub(/^2$/, \"9\", FNR) }"), Str::lit("/w3c_f1.txt"), Str::lit("/w3c_f2.txt")], "1\n")?;
Ok(())
});
}

#[test]
fn vm_subop_and_getline_direct_effect_regressions_nf_fs_nr_3_array_end() {
rt::testing::check(|| {
// sub on $3 under lazy field splitting rebuilds $0 cleanly.
assert_balanced_output("{ n = sub(/a/, \"b\", $3); print n, $0 }", "x y cat z\n", "1 x y cbt z\n");
// sub on NF in main truncates $0; sub on NF in END preserves last record under active prefilter.
assert_balanced_output("{ n = sub(/2/, \"1\", NF); print n, NF, $0 }", "alpha beta\n", "1 1 alpha\n");
assert_balanced_output("/hit/ { } END { print sub(/3/, \"9\", NF) }", "a b c\nd e f\n", "1\n");
assert_balanced_output("/hit/ { } END { n = sub(/3/, \"2\", NF); print n, NF, $0 }", "a b c\nd e f\n", "1 2 d e\n");
// sub on FS updates subsequent record splitting.
assert_balanced_output("NR == 1 { sub(/ /, \",\", FS) } NR == 2 { print $1, $2 }", "h\np,q\n", "p q\n");
// gsub on NR under prefilter.
assert_balanced_output("/hit/ { print gsub(/3/, \"9\", NR), NR }", "a\nb\nhit\n", "1 9\n");
// sub on missing array element vivifies the key even when count == 0.
assert_balanced_output("BEGIN { n = sub(/zzz/, \"x\", a[\"k\"]); print n, (\"k\" in a), \"<\" a[\"k\"] \">\" }", "", "0 1 <>\n");
// getline into $2, FS, NF, NR from MemFs file.
assert_command_files_output(&[(Str::lit("/eff_in.txt"), Str::lit("a b c\nx,y\n")), (Str::lit("/eff_f2.txt"), Str::lit("NEW\n"))], &[Str::lit("NR == 1 { getline $2 < \"/eff_f2.txt\"; print $0 }"), Str::lit("/eff_in.txt")], "a NEW c\n")?;
assert_command_files_output(&[(Str::lit("/eff_in.txt"), Str::lit("a b c\nx,y\n")), (Str::lit("/eff_f2.txt"), Str::lit("NEW\n"))], &[Str::lit("/hit/ { } END { getline $2 < \"/eff_f2.txt\"; print $0 }"), Str::lit("/eff_in.txt")], "x,y NEW\n")?;
assert_command_files_output(&[(Str::lit("/eff_in.txt"), Str::lit("a b c\nx,y\n")), (Str::lit("/eff_fs.txt"), Str::lit(",\n"))], &[Str::lit("NR == 1 { getline FS < \"/eff_fs.txt\" } NR == 2 { print $1, $2 }"), Str::lit("/eff_in.txt")], "x y\n")?;
assert_command_files_output(&[(Str::lit("/eff_in.txt"), Str::lit("a b c\nx,y\n")), (Str::lit("/eff_nf.txt"), Str::lit("2\n"))], &[Str::lit("NR == 1 { getline NF < \"/eff_nf.txt\"; print NF, $0 }"), Str::lit("/eff_in.txt")], "2 a b\n")?;
assert_command_files_output(&[(Str::lit("/eff_in.txt"), Str::lit("a b c\nx,y\n")), (Str::lit("/eff_nr.txt"), Str::lit("42\n"))], &[Str::lit("NR == 1 { getline NR < \"/eff_nr.txt\"; print NR }"), Str::lit("/eff_in.txt")], "42\n")?;
// Unredirected getline into NR/FNR advances counters and clears old overrides before target assignment.
assert_balanced_output("BEGIN { getline NR; print NR,FNR; getline FNR; print NR,FNR }", "23\n45\n", "23 1\n24 45\n");
Ok(())
});
}

pub(crate) fn vt_zigzag_unresolved_prog(c0_body: &str, f_body: &str, tail: &str) -> Str {
// Interleave 259 functions c0 -> c1 -> ... -> c258 so pass2_callgraph_and_kinds's
// 64-iteration fixpoint stops before c0 (scalar) and c258 (array) merge, leaving
// c0's `b` as an `UnresolvedArg` whose root (`f`'s `a`) stays uncommitted until runtime.
let m: u64 = 258;
let n: u64 = m + 1;
let mut order: Vec<u64> = vec![0; n as usize];
let mut lo: u64 = 0;
let mut hi: u64 = m;
for u in 0..n {
if (u & 1) == 0 {
order[lo as usize] = u;
lo += 1;
} else {
order[hi as usize] = u;
hi -= 1;
}
}
let mut buf: Bytes = Bytes::new();
for fi in 0..n {
let u: u64 = order[fi as usize];
rt::push_bytes(&mut buf, "function c".as_bytes());
rt::bytes::bytes_::push_u64(&mut buf, u);
rt::push_bytes(&mut buf, "(b){".as_bytes());
if u == 0 {
rt::push_bytes(&mut buf, c0_body.as_bytes());
} else if u == m {
rt::push_bytes(&mut buf, "b[1]=1".as_bytes());
} else {
rt::push_bytes(&mut buf, "c".as_bytes());
rt::bytes::bytes_::push_u64(&mut buf, u + 1);
rt::push_bytes(&mut buf, "(b)".as_bytes());
}
rt::push_bytes(&mut buf, "}\n".as_bytes());
}
rt::push_bytes(&mut buf, "function f(a){".as_bytes());
rt::push_bytes(&mut buf, f_body.as_bytes());
rt::push_bytes(&mut buf, "}\n".as_bytes());
rt::push_bytes(&mut buf, tail.as_bytes());
rt::text::from_utf8_lossy(&buf)
}

pub(crate) fn vt_zigzag_unresolved_awk(use_b: &str) -> Str {
vt_zigzag_unresolved_prog(&rt::text(&[&"c1(b);", &use_b]), "c0(a)", "BEGIN{f()}\n")
}

#[test]
fn vm_unresolvedarg_promoted_to_array_fails_in_scalar_context_and_field_sub_error_frees_strid() {
rt::testing::check(|| {
// Short 3-function chains are rejected statically by pass2_callgraph_and_kinds.
assert_balanced_error("function g(x){x[1]=1} function h(b){g(b); b=2} function f(a){h(a)} BEGIN{f()}", "", "variable or parameter used as both scalar and array across call");
assert_balanced_error("function g(x){x[1]=1} function h(b){g(b); return b+0} function f(a){h(a)} BEGIN{f()}", "", "variable or parameter used as both scalar and array across call");
// Past pass2's 64-iteration cap, the VM catches the promoted UnresolvedArg at runtime.
let want: Str = Str::lit("attempt to use array in a scalar context");
assert_balanced_error(&vt_zigzag_unresolved_awk("b=2"), "", &want);
assert_balanced_error(&vt_zigzag_unresolved_awk("return b+0"), "", &want);
assert_balanced_error(&vt_zigzag_unresolved_awk("sub(/a/, \"b\", b)"), "", &want);
assert_balanced_error(&vt_zigzag_unresolved_awk("sub(/a/, 1, b)"), "", &want);
assert_balanced_error(&vt_zigzag_unresolved_awk("getline b"), "hi\n", &want);
assert_balanced_error(&vt_zigzag_unresolved_awk("getline b"), "hi", &want);
assert_balanced_error(&vt_zigzag_unresolved_awk("getline b < \"-\""), "hi\n", &want);
// Uncommitted UnresolvedArg remains usable as a scalar.
assert_balanced_output("function h(b){b=2; return b+1} function f(a){return h(a) + (a == \"\" ? 10 : 0)} BEGIN{print f()}", "", "13\n");
// General-path sub on $0 failing in vm_set_field (invalid FS regex) releases nval cleanly.
assert_balanced_error("BEGIN{$0=\"x\"; FS=\"[a\"; sub(/x/, 1, $0)}", "", "unterminated bracket expression");
Ok(())
});
}

#[test]
fn vm_unconverged_scalar_before_array_fails_as_scalar_and_preserves_disjoint_snapshots() {
rt::testing::check(|| {
let want_scalar: Str = Str::lit("attempt to use scalar in an array context");
let want_array: Str = Str::lit("attempt to use array in a scalar context");
// Scalar committed before the call fails in c258 as scalar-in-array-context.
assert_balanced_error(&vt_zigzag_unresolved_prog("b=2; c1(b)", "c0(a)", "BEGIN{f()}\n"), "", &want_scalar);
assert_balanced_error(&vt_zigzag_unresolved_prog("t=b+0; c1(b); return t", "c0(a)", "BEGIN{f()}\n"), "", &want_scalar);
assert_balanced_error(&vt_zigzag_unresolved_prog("c1(b); print b", "a=1; c0(a)", "BEGIN{f()}\n"), "", &want_scalar);
assert_balanced_error(&vt_zigzag_unresolved_prog("c1(b, b=2)", "c0(a)", "BEGIN{f()}\n"), "", &want_scalar);
// Multi-arg call with pure trailing arg still avoids eager scalar snapshotting.
assert_balanced_error(&vt_zigzag_unresolved_prog("c1(b, 1); b=2", "c0(a)", "BEGIN{f()}\n"), "", &want_array);
// Unreached scalar branch after the call does not block runtime array promotion.
assert_balanced_output(&vt_zigzag_unresolved_prog("c1(b); if (0) b=2", "c0(a)", "BEGIN{f()}\n"), "", "");
// Disjoint scalar components still snapshot in evaluation order alongside an unconverged chain.
assert_balanced_output(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function p(x, y){return x \" \" y}\nfunction h(z){return p(z, z=2) \" \" z}\nBEGIN{x=1; print p(x, x=2), x, h(1)}\n"), "", "1 2 2 1 2 2\n");
Ok(())
});
}

#[test]
fn vm_unconverged_same_component_scalar_snapshots_preserve_evaluation_order() {
rt::testing::check(|| {
// Untaken c0(x) places global x and h.z (sharing p's formal) in c258's array component.
assert_balanced_output(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function p(x, y){return x \" \" y}\nfunction h(z){return p(z, z=2) \" \" z}\nBEGIN{x=1; if(NR) c0(x); print p(x, x=2), x, h(1)}\n"), "", "1 2 2 1 2 2\n");
assert_balanced_output(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function bump(){x=9; return 9}\nfunction p(x, y){return x \" \" y}\nBEGIN{x=4; if(NR) c0(x); print p(x, bump()), x}\n"), "", "4 9 9\n");
// Local directly passed to untaken c0(z): committed scalar, uninit, dynamic string, repeated, and looped.
assert_balanced_output(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function p(x, y){return x \" \" y}\nfunction h(z){if(NR) c0(z); return p(z, z=2) \" \" z}\nBEGIN{print h(1)}\n"), "", "1 2 2\n");
assert_balanced_output(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function p(x, y){return \"[\" x \"][\" y \"]\"}\nfunction h(z){if(NR) c0(z); return p(z, z=2) \" \" z}\nBEGIN{print h()}\n"), "", "[][2] 2\n");
assert_balanced_output(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function p(x, y){return \"[\" x \"][\" y \"]\"}\nfunction h(z, s){s=sprintf(\"%s\",\"hi\"); z=s; if(NR) c0(z); return p(z, z=z \"!\") \" \" z}\nBEGIN{print h()}\n"), "", "[hi][hi!] hi!\n");
assert_balanced_output(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function q(a, b, c){return a \" \" b \" \" c}\nfunction h(z){if(NR) c0(z); return q(z, z=2, z) \" \" z}\nBEGIN{print h(1)}\n"), "", "1 2 2 2\n");
assert_balanced_output(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function p(x, y){return \"[\" x \"][\" y \"]\"}\nfunction h(z, i, out){if(NR) c0(z); out=\"\"; for(i=0;i<2;i++){z=sprintf(\"v%d\",i); out=out p(z, z=z \"!\") \";\"} return out}\nBEGIN{print h()}\n"), "", "[v0][v0!];[v1][v1!];\n");
// Local promoted to array by a later argument still binds as array alias (not scalar snapshot).
assert_balanced_error(&vt_zigzag_unresolved_prog("c1(b); if(0) b=2", "c0(a)", "function mk(z){c0(z); return 9}\nfunction p(x, y){return x}\nfunction h(z){if(0) z=1; return p(z, mk(z))}\nBEGIN{print h()}\n"), "", "attempt to use array in a scalar context");
// Converged short chains still reject cross-call scalar/array conflicts at compile time.
assert_balanced_error("function c0(b){b[1]=1} function p(u, v){return u \" \" v} BEGIN{x=1; if(NR) c0(x); print p(x, x=2)}", "", "variable or parameter used as both scalar and array across call");
Ok(())
});
}

pub(crate) fn vt_cli_sandboxed(prog: &[u8], raw: &Vec<Bytes>, stdin_data: &str, secret_env: bool) -> (u8, Vec<u8>, Str) {
{
let _layer_49 = rt::sys::MemFs::provide();
let _layer_50 = rt::sys::stdio::Capture::provide();
let _layer_51 = rt::sys::env::Test::provide();
let _layer_52 = rt::sys::clock::Fixed::provide();
let _layer_53 = rt::sys::process::Test::provide();

let _ = rt::sys::fs::write("/prog.awk", &"{ print \"P:\" $0 }\n".as_bytes().to_vec());
let _ = rt::sys::fs::write("/evil.awk", &"BEGIN { system(\"echo no\") }\n".as_bytes().to_vec());
let _ = rt::sys::fs::write("/data.txt", &"ok\n".as_bytes().to_vec());
let _ = rt::sys::fs::write("/secret.txt", &"nope\n".as_bytes().to_vec());
if secret_env {
rt::sys::env::Test::set("SECRET", "1");
}
rt::sys::stdio::Capture::feed(stdin_data.as_bytes());
let code: u8 = exec_raw_args_sandboxed(prog, raw, vt_sip());
let out_v: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let err_v: Vec<u8> = rt::sys::stdio::Capture::stderr_bytes();
let err_s: Str = rt::text::from_utf8_lossy(&err_v);
(code, out_v, err_s)
}
}

#[test]
fn vm_exec_raw_args_sandboxed_enforces_safe_mode_and_preserves_raw_non_utf_8_args() {
rt::testing::check(|| {
let blocked: [Str; 8] = [Str::lit("BEGIN { system(\"echo no\") }"), Str::lit("BEGIN { print 1 | \"cat\" }"), Str::lit("BEGIN { printf \"%s\", \"x\" | \"cat\" }"), Str::lit("BEGIN { \"echo hi\" | getline x }"), Str::lit("BEGIN { print 1 > \"/out.txt\" }"), Str::lit("BEGIN { print 1 >> \"/out.txt\" }"), Str::lit("BEGIN { getline x < \"/data.txt\" }"), Str::lit("BEGIN { ARGV[1] = \"/secret.txt\"; ARGC = 2 } { print }")];
for i in 0..blocked.len() as u64 {
let (code, out_v, err_s) = vt_cli_sandboxed(b"awk", &vec![vt_bytes(&blocked[i as usize])], "", false);
assert_eq!(code, 2);
assert_eq!(out_v.len() as u64, 0);
assert!(err_s.contains("safe mode:"));
}
// ENVIRON stays empty in sandboxed mode even when the host env tape contains entries.
let (ce, out_e, err_e) = vt_cli_sandboxed(b"awk", &vec![vt_bytes("BEGIN { print (\"SECRET\" in ENVIRON) }")], "", true);
assert!(ce == 0 && err_e == "" && &out_e == b"0\n");
// `-f` still reads through the caller's `Fs`, while enforcing safe mode on its source;
// explicit `-safe` / `--sandbox` continues to reject `-f`.
let (cf_ok, out_f, err_f) = vt_cli_sandboxed(b"awk", &vec![vt_bytes("-f"), vt_bytes("/prog.awk"), vt_bytes("/data.txt")], "", false);
assert!(cf_ok == 0 && err_f == "" && &out_f == b"P:ok\n");
let (cf_evil, _, err_evil) = vt_cli_sandboxed(b"awk", &vec![vt_bytes("-f"), vt_bytes("/evil.awk"), vt_bytes("/data.txt")], "", false);
assert!(cf_evil == 2 && err_evil.contains("safe mode:"));
let (cf_safe, _, err_safe) = vt_cli_sandboxed(b"awk", &vec![vt_bytes("-safe"), vt_bytes("-f"), vt_bytes("/prog.awk"), vt_bytes("/data.txt")], "", false);
assert!(cf_safe == 2 && err_safe.contains("safe mode:"));
let (cf_sb, _, err_sb) = vt_cli_sandboxed(b"awk", &vec![vt_bytes("--sandbox"), vt_bytes("-f"), vt_bytes("/prog.awk"), vt_bytes("/data.txt")], "", false);
assert!(cf_sb == 2 && err_sb.contains("safe mode:"));
// Raw non-UTF-8 bytes in prog_name, -v value, and ARGV operands round-trip intact.
let raw_prog: [u8; 3] = [b'a', 0xff, b'k'];
let mut raw_v: Bytes = Bytes::new();
rt::push_bytes(&mut raw_v, "k=".as_bytes());
rt::push_byte(&mut raw_v, 0xfe);
rt::push_byte(&mut raw_v, 0x80);
let mut raw_arg: Bytes = Bytes::new();
rt::push_byte(&mut raw_arg, b'x');
rt::push_byte(&mut raw_arg, 0xff);
rt::push_byte(&mut raw_arg, b'y');
let (cr, out_r, err_r) = vt_cli_sandboxed(&raw_prog, &vec![vt_bytes("-v"), raw_v, vt_bytes("BEGIN { print ARGV[0], k, ARGV[1] }"), raw_arg], "", false);
assert!(cr == 0 && err_r == "");
let want_r: [u8; 11] = [b'a', 0xff, b'k', b' ', 0xfe, 0x80, b' ', b'x', 0xff, b'y', b'\n'];
assert!(&out_r == &want_r);
Ok(())
});
}

#[test]
fn vm_recspan_vs_recspan_compare_and_borrowed_concat() {
rt::testing::check(|| {
// Unmodified input fields carry Strnum provenance: 010 == 10 and 2 < 10 compare numerically.
assert_balanced_output("{ print ($1 == $2), ($1 < $2), ($1 > $2) }", "010 10\n2 10\n10 10\n", "1 0 0\n0 1 0\n1 0 0\n");
// String literals stay byte-compared, and Strnum field vs Str literal is a string compare.
assert_balanced_output("BEGIN { print (\"010\" == \"10\"), (\"2\" < \"10\") } { print ($1 == \"10\") }", "010\n", "0 0\n0\n");
// Borrowed RecSpan concat ($1 $2), self-concat ($1 $1), and original field bytes.
assert_balanced_output("{ print ($1 $2), ($1 $1), $0 }", "foo bar\n010 10\n", "foobar foofoo foo bar\n01010 010010 010 10\n");
// Mutated field: modified Str compares as Str against Strnum field and concatenates.
assert_balanced_output("{ $1 = \"10\"; print ($1 == $2), ($0 == \"10 010\"), ($1 $2) }", "x 010\n", "0 1 10010\n");
// Mutated field invalidates $0: rebuilt $0 compares as plain Str, RecSpan vs modified falls back.
assert_balanced_output("{ $2 = \"20\"; print ($0 == $0), ($0 == \"10 20\"), ($1 == $2), ($1 < $2), ($1 $2) }", "10 30\n", "1 1 0 1 1020\n");
// Past-NF $2 is uninitialized (not an empty string constant): $2 == $1 compares numerically.
assert_balanced_output("{ print ($2 == $1), ($2 == \"\") }", "0\n", "1 1\n");
// Rebuilt $0 after modifying $2 compares correctly against $1 (RecSpan-vs-RecSpan).
assert_balanced_output("BEGIN { OFS = \"\" } { $2 = \"\"; print ($0 == $1), ($0 == \"0\") }", "0 x\n", "11\n");
// Leading-space and length-changing rebuilds keep unmodified field slices accurate.
assert_balanced_output("{ $2 = \"c\"; print ($0 $1), ($1 == $0) }", "  a b\n", "a ca 0\n");
assert_balanced_output("BEGIN { OFS = \"--\" } { $1 = \"xxy\"; print $0, $2, ($0 $2), ($2 == \"b\") }", "a b\n", "xxy--b--b--xxy--bb--1\n");
Ok(())
});
}

#[test]
fn vm_reject_scalar_cli_and_between_file_assignments_to_array_names() {
rt::testing::check(|| {
// -v (separate and attached) fails on a global array name before BEGIN runs.
let (c1, o1, e1) = vt_cli(&[Str::lit("-v"), Str::lit("a=1"), Str::lit("BEGIN { a[1] = 2; print a[1] }")], "");
assert!(c1 == 2 && o1 == "" && e1.contains("can't assign to a; it's an array name"));
let (c1b, o1b, e1b) = vt_cli(&[Str::lit("-va=hello"), Str::lit("BEGIN { a[1] = 2; print a[1] }")], "");
assert!(c1b == 2 && o1b == "" && e1b.contains("can't assign to a; it's an array name"));
// Global array inferred through a callee parameter is also rejected.
let (c2, o2, e2) = vt_cli(&[Str::lit("-v"), Str::lit("a=1"), Str::lit("function f(x) { x[1] = 2 } BEGIN { f(a); print \"ok\" }")], "");
assert!(c2 == 2 && o2 == "" && e2.contains("can't assign to a; it's an array name"));
// Scalar control and uncommitted length() variable remain assignable via -v.
assert_command_output(&[Str::lit("-v"), Str::lit("s=7"), Str::lit("BEGIN { a[1] = 2; print s, a[1] }")], "", "7 2\n");
assert_command_output(&[Str::lit("-v"), Str::lit("u=abc"), Str::lit("BEGIN { print length(u) }")], "", "3\n");
// Between-file ARGV assignment to an array name stops before the second file and END.
let (code, output, error_output) = run_command_with_files(&[(Str::lit("/arr_f1.txt"), Str::lit("one\n")), (Str::lit("/arr_f2.txt"), Str::lit("two\n"))], &[Str::lit("BEGIN { a[1] = 2 } { print $0 } END { print a[1] }"), Str::lit("/arr_f1.txt"), Str::lit("a=hello"), Str::lit("/arr_f2.txt")])?;
assert_eq!(code, 2);
assert_eq!(&*output, "one\n");
assert!(error_output.contains("can't assign to a; it's an array name"));
// Between-file scalar control succeeds alongside an array.
assert_command_files_output(&[(Str::lit("/scl_f1.txt"), Str::lit("one\n")), (Str::lit("/scl_f2.txt"), Str::lit("two\n"))], &[Str::lit("-v"), Str::lit("s=first"), Str::lit("BEGIN { a[1] = 2 } { print s, $0 } END { print s, a[1] }"), Str::lit("/scl_f1.txt"), Str::lit("s=second"), Str::lit("/scl_f2.txt")], "first one\nsecond two\nsecond 2\n")?;
// CompiledProg preserves global_arr_slot, and rejected assign_named_var leaves g_v uninit and StrPool balanced.
let ast: ProgramAst = parse_program_safe(vt_bytes("BEGIN { a[1] = 2; s = 0 }"), false, Encoding::Utf8, false)?;
let mut rc: RegexCache = RegexCache::new();
let prog: CompiledProg = compile_and_optimize(ast, &mut rc, &CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Utf8, cli_vars: vec![Str::lit("a"), Str::lit("s")] })?;
assert_eq!(prog.global_arr_slot.len() as u64, prog.global_names.len() as u64);
assert_eq!(prog.n_global_arr, 1);
let mut saw_a: bool = false;
let mut saw_s: bool = false;
for gi in 0..prog.global_names.len() as u64 {
if prog.global_names[gi as usize] == "a" {
assert!(prog.global_arr_slot[gi as usize] != 0xffff_ffff);
saw_a = true;
}
if prog.global_names[gi as usize] == "s" {
assert_eq!(prog.global_arr_slot[gi as usize], 0xffff_ffff);
saw_s = true;
}
}
assert!(saw_a && saw_s);
{
let _layer_60 = rt::sys::MemFs::provide();
let _layer_61 = rt::sys::stdio::Capture::provide();
let _layer_62 = rt::sys::env::Test::provide();
let _layer_63 = rt::sys::clock::Fixed::provide();
let _layer_64 = rt::sys::process::Test::provide();

let mut vm: Vm = Vm::new(prog, rc, Encoding::Utf8, false, false, vt_sip());
let err_opt: Option<Str> = match 'try_56: {
match vm.assign_named_var(b"a", b"heap_value") { Ok(v) => v, Err(e) => break 'try_56 Err(e) };
Ok(None)
} { Ok(v) => v, Err(RuntimeError { msg, .. }) => Some(msg.clone()), };
let mut g_uninit: bool = false;
for gi in 0..vm.prog.global_names.len() as u64 {
if vm.prog.global_names[gi as usize] == "a" {
g_uninit = vm.g_v[gi as usize].is_uninit();
}
}
let bal_err1: Option<Str> = match 'try_58: {
match vm_verify_str_pool_balanced(&vm) { Ok(v) => v, Err(e) => break 'try_58 Err(e) };
Ok(None)
} { Ok(v) => v, Err(RuntimeError { msg, .. }) => Some(msg.clone()), };
vm_release_all_strings(&mut vm);
let zeros: Vec<u32> = vec![0; vm.str_pool.refs.len()];
let bal_err2: Option<Str> = match 'try_59: {
match assert_str_pool_balanced(&vm.str_pool, &zeros, false) { Ok(v) => v, Err(e) => break 'try_59 Err(e) };
Ok(None)
} { Ok(v) => v, Err(RuntimeError { msg, .. }) => Some(msg), };
vm.close();
match err_opt {
Some(m) => { assert_eq!(&*m, "can't assign to a; it's an array name"); },
None => { assert!(false); },
}
assert!(g_uninit);
assert!(matches!(bal_err1, None) && matches!(bal_err2, None));
Ok(())
}
});
}

#[test]
fn vm_counted_for_reduction_bailouts_aliasing_and_64b_case_conversion() {
rt::testing::check(|| {
// >64B field under tolower/toupper alongside exact 64B field under Encoding.Single.
let mut f64_u: Bytes = Bytes::with_capacity(64);
for _ in 0..64u64 {
rt::push_byte(&mut f64_u, b'A');
}
let mut f65_u: Bytes = Bytes::with_capacity(65);
for _ in 0..65u64 {
rt::push_byte(&mut f65_u, b'B');
}
let mut line: Bytes = Bytes::new();
rt::push_bytes(&mut line, "Hi ".as_bytes());
rt::push_bytes(&mut line, &f64_u);
rt::push_byte(&mut line, b' ');
rt::push_bytes(&mut line, &f65_u);
rt::push_byte(&mut line, b' ');
rt::push_bytes(&mut line, &f65_u);
rt::push_bytes(&mut line, " hi\n".as_bytes());
assert_encoded_output("{ for (i = 1; i <= NF; i++) c[tolower($i)]++ } END { print length(c), c[\"hi\"], c[tolower($2)], c[tolower($3)], i }", &line, Encoding::Single, "3 2 1 2 6\n");
assert_encoded_output("{ for (i = 1; i <= NF; i++) c[toupper($i)]++ } END { print c[$3], c[$2], c[\"HI\"], length(c), i }", &line, Encoding::Single, "2 1 2 3 6\n");
// NaN start via sqrt(-1) and "+nan"+0, plus 0/0 division-by-zero, plus float start.
assert_encoded_output("{ for (i = sqrt(-1); i <= NF; i++) c[$i]++ } END { print length(c), (i != i) }", b"a b c\n", Encoding::Single, "0 1\n");
assert_encoded_output("{ for (i = \"+nan\" + 0; i <= NF; i++) c[$i]++ } END { print length(c), (i != i) }", b"a b c\n", Encoding::Single, "0 1\n");
assert_encoded_error_contains("{ for (i = 0/0; i <= NF; i++) c[$i]++ }", b"a b\n", Encoding::Single, "division by zero");
assert_encoded_output("{ for (i = 1.5; i <= NF; i++) c[$i]++ } END { print c[\"a\"], c[\"b\"], c[\"c\"], length(c), i }", b"a b c\n", Encoding::Single, "1 1  3 3.5\n");
// Non-string/float bailout mid-loop for kind 4 (c[a[i]]++) and kind 5 (c[i] += length(a[i])).
assert_encoded_output("BEGIN { n = split(\"x y z\", a); a[2] = 3.5; for (i = 1; i <= n; i++) c[a[i]]++; print c[\"x\"], c[\"3.5\"], c[\"z\"], length(c) }", b"", Encoding::Single, "1 1 1 3\n");
assert_encoded_output("BEGIN { n = split(\"a bb ccc\", a); split(\"10 20 30\", c); a[2] = 1.5; c[3] = 0.5; for (i = 1; i <= n; i++) c[i] += length(a[i]); print c[1], c[2], c[3] }", b"", Encoding::Single, "11 23 3.5\n");
// c == a aliasing for kind 4 and kind 5.
assert_encoded_output("BEGIN { n = split(\"x y z\", a); for (i = 1; i <= n; i++) a[a[i]]++; print a[\"x\"], a[\"y\"], a[\"z\"], a[1], length(a) }", b"", Encoding::Single, "1 1 1 x 6\n");
assert_encoded_output("BEGIN { n = split(\"1 22 333\", a); for (i = 1; i <= n; i++) a[i] += length(a[i]); print a[1], a[2], a[3] }", b"", Encoding::Single, "2 24 336\n");
// split_keys array with delete hole.
assert_encoded_output("BEGIN { n = split(\"aa bb cc\", a); delete a[2]; for (i = 1; i <= n; i++) c[a[i]]++; print c[\"aa\"], c[\"\"], c[\"cc\"], length(c), (\"2\" in a) }", b"", Encoding::Single, "1 1 1 3 1\n");
assert_encoded_output("BEGIN { n = split(\"aa bb cc\", a); split(\"1 2 3\", c); delete a[2]; for (i = 1; i <= n; i++) c[i] += length(a[i]); print c[1], c[2], c[3] }", b"", Encoding::Single, "3 2 5\n");
Ok(())
});
}

#[test]
fn vm_counted_for_max_field_index_boundary() {
rt::testing::check(|| {
let mut commas: Vec<u8> = vec![b','; MAX_FIELD_INDEX as u64 as usize];
commas.push(b'\n');
let cv = &commas[..];
let at_lim = &cv[1..cv.len()];
assert_encoded_output("BEGIN { FS = \",\" } { for (i = 1; i <= NF; i++) c[$i]++ } END { print NF, c[\"\"], i }", at_lim, Encoding::Single, "1048576 1048576 1048577\n");
assert_encoded_error_contains("BEGIN { FS = \",\" } { for (i = 1; i <= NF; i++) c[$i]++ }", cv, Encoding::Single, "out of range field");
assert_encoded_error_contains("BEGIN { FS = \",\" } { for (i = 1; i <= NF; i++) c[tolower($i)]++ }", cv, Encoding::Single, "out of range field");
Ok(())
});
}

#[test]
fn vm_concattake_rhs_lhs_alias_self_concat_tolower_dyn_and_split_fill_reuse() {
rt::testing::check(|| {
// Live alias on LHS, live alias on RHS (bit 2u8), self-concat x = x x, and dyn + $0.
assert_encoded_output("{ x = \"A\" $1; y = x; x = x \"B\"; r = \"C\" $2; z = x r; w = tolower($1); u = z w; print x, y, r, z, w, u }", b"p q\n", Encoding::Single, "ApB Ap Cq ApBCq p ApBCqp\n");
assert_encoded_output("{ x = \"k\" $1; y = x; x = x x; s = \"z\" $2; s = s s; print x, y, s }", b"1 2\n", Encoding::Single, "k1k1 k1 z2z2\n");
// tolower(x) in-place on unique dyn vs aliased dyn, and x = tolower(x) y.
assert_encoded_output("{ x = \"AB\" $1; y = \"cd\" $2; x = tolower(x) y; a = \"XY\" $1; keep = a; a = tolower(a) \"!\"; print x, a, keep }", b"Z W\n", Encoding::Single, "abzcdW xyz! XYZ\n");
assert_encoded_output("{ p = tolower($1) \":\" toupper($2) \":\" substr($3, 1, 4); q = p; p = p \"|\" $0; print q, p }", b"Ab cd efghij\n", Encoding::Single, "ab:CD:efgh ab:CD:efgh|Ab cd efghij\n");
// vm_split_fill_same_count: grow, shrink (stale tail keys gone from `in` and `for-in`), empty, self-split.
assert_encoded_output("BEGIN { n1 = split(\"a,b\", a, \",\"); n2 = split(\"10,20,30,40,50\", a, \",\"); keep = a[4]; n3 = split(\"p,q\", a, \",\"); cnt = 0; sum = 0; for (k in a) { cnt++; sum += k }; print n1, n2, n3, keep, length(a), cnt, sum, (\"3\" in a), (\"4\" in a), (\"5\" in a) }", b"", Encoding::Single, "2 5 2 40 2 2 3 0 0 0\n");
assert_encoded_output("BEGIN { split(\"a,b,c\", a, \",\"); n0 = split(\"\", a, \",\"); l0 = length(a); h1 = (\"1\" in a); cnt = 0; for (k in a) cnt++; nr = split(\"x,y,z\", a, \",\"); print n0, l0, h1, cnt, nr, length(a), a[1], a[3] }", b"", Encoding::Single, "0 0 0 0 3 3 x z\n");
assert_encoded_output("BEGIN { split(\"m:n,o,p\", a, \",\"); n1 = split(a[1], a, \":\"); h3 = (\"3\" in a); c1 = 0; for (k in a) c1++; split(\"1:2:3:4,b\", a, \",\"); n2 = split(a[1], a, \":\"); print n1, h3, c1, a[1], a[2], a[4], (\"3\" in a), n2, length(a) }", b"", Encoding::Single, "2 0 2 1 2 4 1 4 4\n");
Ok(())
});
}

#[test]
fn vm_chunk_streaming_counted_for_field_sum_only_field_fusion_printf_canonical_fix_and_prefixset() {
rt::testing::check(|| {
// Chunk gsub single-byte (same/diff/no-match), ByteSet single-range & multi, sub per-line & trailing partial.
assert_encoded_output("{gsub(/,/, \";\"); print}", b"a,b,c\nxyz\np,q", Encoding::Single, "a;b;c\nxyz\np;q\n");
assert_encoded_output("{gsub(/,/, \",\"); print}", b"a,b\nc", Encoding::Single, "a,b\nc\n");
assert_encoded_output("{gsub(/[0-9]+/, \"#\"); print}", b"x12y345\nno\n9", Encoding::Single, "x#y#\nno\n#\n");
assert_encoded_output("{gsub(/[aeiou]+/, \"*\"); print}", b"queue\nbcd\na", Encoding::Single, "q*\nbcd\n*\n");
assert_encoded_output("{sub(/aa/, \"XYZ\"); print}", b"aaaa\nno\naa", Encoding::Single, "XYZaa\nno\nXYZ\n");
// Chunk print/case/sum_len/inc/inc_nonempty (including fractional init fallback, RS=":", RS="\n\n", FS=",").
assert_encoded_output("{print tolower($0)}", b"AbC\n123\nXy", Encoding::Single, "abc\n123\nxy\n");
assert_encoded_output("BEGIN {s=1.5} {s += length($0)} END {print s, NR}", b"ab\ncde\nf", Encoding::Single, "7.5 3\n");
assert_encoded_output("BEGIN {RS=\":\"} {c++} END {print c, NR}", b"a:b::c:", Encoding::Single, "4 4\n");
assert_encoded_output("BEGIN {RS=\"\\n\\n\"} {c++} END {print c, NR}", b"a\n\nb\n\n\n\nc", Encoding::Single, "4 4\n");
assert_encoded_output("NF > 0 {c++} END {print c, NR}", b"\n   \t \na\n\nb c\n", Encoding::Single, "2 5\n");
assert_encoded_output("BEGIN {FS=\",\"} NF > 0 {c++} END {print c}", b"\n \na,b\n", Encoding::Single, "2\n");
// Counted-for `s += $$i` (empty/negative/text/modified), only_k cmp/len/arr_add, NF SIMD count.
assert_encoded_output("{for (i=1; i<=NF; i++) s += $i} END {print s}", b"1 2.5 -0.5 abc\n\n10\n", Encoding::Single, "13\n");
assert_encoded_output("{s += NF; print NR, NF} END {print s}", b"\na b c\n  x  \n", Encoding::Single, "1 0\n2 3\n3 1\n4\n");
assert_encoded_output("BEGIN {OFS=\",\"; ORS=\"\\r\\n\"} {print $1, $2}", b"a b\nc\n", Encoding::Single, "a,b\r\nc,\r\n");
// printf 2-%s (including missing/modified) & canonical fixed-point (including non-canonical/neg/00.50).
assert_encoded_output("{printf \"%s\\t%s\\n\", $1, $3}", b"a b c\nx\n", Encoding::Single, "a\tc\nx\t\n");
assert_encoded_output("{printf \"%8.2f|\", $1}", b"12.34\n0.00\n00.50\n-1.25\n1.239\n", Encoding::Single, "   12.34|    0.00|    0.50|   -1.25|    1.24|");
// PrefixSet `^ab[0-9]` & ensure_rec0 reuse across borrowed records.
assert_encoded_output("/^ab[0-9]/ {print}", b"ab0x\nab9\nabx\nxab0\nab\n", Encoding::Single, "ab0x\nab9\n");
assert_encoded_output("{$2 = $2 + 10; print}", b"a 1 b\nc 2 d\ne 3 f\n", Encoding::Single, "a 11 b\nc 12 d\ne 13 f\n");
assert_encoded_output("NF > 0 {c++} END {print \"[\" c \"]\"}", b"\n  \t\n\n", Encoding::Single, "[]\n");
// Single-field numeric cmp, field length, ConstF+ArrAdd, fused substr/toupper, 64B+ SIMD & 32-hit prefilter transition.
assert_encoded_output("$2 > 5 {c++} END {print c}", b"a 3\nb 6\nc 10\nd 5\n", Encoding::Single, "2\n");
assert_encoded_output("{s += length($2)} END {print s}", b"x ab\ny cde\nx f\n", Encoding::Single, "6\n");
assert_encoded_output("{a[$1] += 2} END {print a[\"x\"], a[\"y\"]}", b"x ab\ny cde\nx f\n", Encoding::Single, "4 2\n");
assert_encoded_output("{print substr($1, 2, 3)}", b"abcdef\nxy\n", Encoding::Single, "bcd\ny\n");
assert_encoded_output("{print toupper($2)}", b"1 ab\n2 Cd\n", Encoding::Single, "AB\nCD\n");
let mut wide: Bytes = Bytes::with_capacity(200);
rt::push_bytes(&mut wide, "                                                                        ".as_bytes());
rt::push_bytes(&mut wide, "\nAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA,BBBB\n".as_bytes());
let (c24, o24, e24) = vt_run_balanced_enc("{gsub(/,/, \";\"); print}", &wide, Encoding::Single, false, false);
assert!(c24 == 0 && o24.len() == wide.len() && rt::bytes::find_byte(o24.as_bytes(), 0, o24.len() as u64, b';') == 145 && matches!(e24, None));
assert_encoded_output("NF > 0 {c++} END {print c}", &wide, Encoding::Single, "1\n");
let mut many: Bytes = Bytes::with_capacity(256);
for _ in 0u64..40 {
rt::push_bytes(&mut many, "ab1\n".as_bytes());
}
assert_encoded_output("/ab/ {c++} END {print c}", &many, Encoding::Single, "40\n");
// find_bytes_from_pair equal-offset (m=2,3) and overlapping 5..16-byte needles on <256 and >=256 haystacks.
let mut h32: Bytes = Bytes::with_capacity(32);
for _ in 0u64..32 {
rt::push_byte(&mut h32, b'a');
}
let h32s = &h32[..];
assert!(matches!(find_bytes_from_pair(h32s, 0, b"aa", 0, 0, b'a', b'a'), Some(0)));
assert!(matches!(find_bytes_from_pair(h32s, 0, b"ab", 0, 0, b'a', b'a'), None));
assert!(matches!(find_bytes_from_pair(h32s, 0, b"aaa", 0, 0, b'a', b'a'), Some(0)));
assert!(matches!(find_bytes_from_pair(h32s, 0, b"aab", 0, 0, b'a', b'a'), None));
assert!(matches!(find_bytes_from_pair(h32s, 0, b"aaaaa", 0, 1, b'a', b'a'), Some(0)));
assert!(matches!(find_bytes_from_pair(h32s, 0, b"aaaab", 0, 1, b'a', b'a'), None));
assert!(matches!(find_bytes_from_pair(h32s, 0, b"aaaaaaaaa", 0, 1, b'a', b'a'), Some(0)));
assert!(matches!(find_bytes_from_pair(h32s, 0, b"aaaaaaaab", 0, 1, b'a', b'a'), None));
let mut h260: Bytes = Bytes::with_capacity(272);
for _ in 0u64..260 {
rt::push_byte(&mut h260, b'a');
}
rt::push_bytes(&mut h260, "bcdefghijk".as_bytes());
let h260s = &h260[..];
assert!(matches!(find_bytes_from_pair(h260s, 0, b"aa", 0, 0, b'a', b'a'), Some(0)));
assert!(matches!(find_bytes_from_pair(h260s, 0, b"ab", 0, 0, b'a', b'a'), Some(259)));
assert!(matches!(find_bytes_from_pair(h260s, 0, b"aaa", 0, 0, b'a', b'a'), Some(0)));
assert!(matches!(find_bytes_from_pair(h260s, 0, b"abcde", 0, 4, b'a', b'e'), Some(259)));
assert!(matches!(find_bytes_from_pair(h260s, 0, b"abcdefghijk", 0, 10, b'a', b'k'), Some(259)));
assert!(matches!(find_bytes_from_pair(h260s, 0, b"abcdefghijz", 0, 1, b'a', b'b'), None));
Ok(())
});
}

pub(crate) fn vt_gsub_prog(pat: &str, repl_len: u64, fill: u8) -> Bytes {
let mut b: Bytes = Bytes::with_capacity((pat.len() as u64 + repl_len + 24) as usize);
rt::push_bytes(&mut b, "{gsub(/".as_bytes());
rt::push_bytes(&mut b, pat.as_bytes());
rt::push_bytes(&mut b, "/, \"".as_bytes());
let cur: u64 = b.len() as u64;
b.resize((cur + repl_len) as usize, fill);
rt::push_bytes(&mut b, "\"); print}".as_bytes());
b
}

pub(crate) fn vt_all_eq(xs: &[u8], want: u8) -> bool {
for i in 0u64..xs.len() as u64 {
if xs[i as usize] != want {
return false;
}
}
true
}

pub(crate) fn vt_check_chunk_cap(pat: &str, repl_len: u64, want_mode: u8, want_cap: u64) {
let src_b: Bytes = vt_gsub_prog(pat, repl_len, b'X');
let ast: ProgramAst = match parse_program_safe(src_b, false, Encoding::Single, false) { Ok(v) => v, Err(ParseError { .. }) => {
assert!(false);
return;
}, };
let mut re_cache: RegexCache = RegexCache::new();
let prog: CompiledProg = match compile_and_optimize(ast, &mut re_cache, &CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Single, cli_vars: Vec::new() }) { Ok(v) => v, Err(CompileError { .. }) => {
assert!(false);
return;
}, };
let (cm_mode, got_cap): (u8, u64) = {
let _layer_71 = rt::sys::MemFs::provide();
let _layer_72 = rt::sys::stdio::Capture::provide();
let _layer_73 = rt::sys::env::Test::provide();
let _layer_74 = rt::sys::clock::Fixed::provide();
let _layer_75 = rt::sys::process::Test::provide();

let mut vm: Vm = Vm::new(prog, re_cache, Encoding::Single, false, false, vt_sip());
let (cm_arg, cm_sid, mode): (u32, u32, u8) = match vm.prog.main_rule {
Some(mr) => vm_detect_chunk_mode(&vm, &vm.prog.code, mr.entry_pc, mr.end_pc),
None => (0, 0, 0),
};
let cap: u64 = vm_chunk_max_bytes(&vm, cm_arg, cm_sid, mode);
vm_release_all_strings(&mut vm);
vm.close();
(mode, cap)
};
assert!(cm_mode == want_mode && got_cap == want_cap);
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MemChunkCaps {
pub(crate) scratch: u64,
pub(crate) max_live: u64,
pub(crate) max_any: u64,
}

pub(crate) fn run_mem_chunk_caps(prog_src: &[u8], input: &[u8]) -> (u8, Vec<u8>, MemChunkCaps, Option<Str>) {
{
let _layer_80 = rt::sys::MemFs::provide();
let _layer_81 = rt::sys::stdio::Capture::provide();
let _layer_82 = rt::sys::env::Test::provide();
let _layer_83 = rt::sys::clock::Fixed::provide();
let _layer_84 = rt::sys::process::Test::provide();

let mut src_b: Bytes = Bytes::with_capacity(prog_src.len());
if !prog_src.is_empty() {
rt::push_bytes(&mut src_b, prog_src);
}
let ast: ProgramAst = match parse_program_safe(src_b, false, Encoding::Single, false) { Ok(v) => v, Err(ParseError { msg, .. }) => return (2, Vec::new(), MemChunkCaps { scratch: 0, max_live: 0, max_any: 0 }, Some(msg)), };
let mut re_cache: RegexCache = RegexCache::new();
let prog: CompiledProg = match compile_and_optimize(ast, &mut re_cache, &CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Single, cli_vars: Vec::new() }) { Ok(v) => v, Err(CompileError { msg, .. }) => return (2, Vec::new(), MemChunkCaps { scratch: 0, max_live: 0, max_any: 0 }, Some(msg)), };
let mut vm: Vm = Vm::new(prog, re_cache, Encoding::Single, false, false, vt_sip());
vm.reader.reset_source(ReaderSource::Mem);
if !input.is_empty() {
rt::push_bytes(rt::own_mut(&mut vm.reader.buf), input);
}
let res: Result<u8, RuntimeError> = match 'try_76: {
Ok(Ok(match vm.run() { Ok(v) => v, Err(e) => break 'try_76 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
let scap = vm.scratch_d.capacity() as u64;
let mut max_live: u64 = 0;
let mut max_any: u64 = 0;
for i in 0..vm.str_pool.bufs.len() as u64 {
let c: u64 = vm.str_pool.bufs[i as usize].bytes.capacity() as u64;
if c > max_any {
max_any = c;
}
if vm.str_pool.refs[i as usize] > 0 && c > max_live {
max_live = c;
}
}
let caps: MemChunkCaps = MemChunkCaps { scratch: scap, max_live, max_any };
let bal_ok1 = match 'try_78: {
match vm_verify_str_pool_balanced(&vm) { Ok(v) => v, Err(e) => break 'try_78 Err(e) };
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
let iters_empty: bool = vm.iters.is_empty();
let frames_empty: bool = vm.frames.is_empty();
vm_release_all_strings(&mut vm);
let zeros: Vec<u32> = vec![0; vm.str_pool.refs.len()];
let bal_ok2: bool = match 'try_79: {
match assert_str_pool_balanced(&vm.str_pool, &zeros, false) { Ok(v) => v, Err(e) => break 'try_79 Err(e) };
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
vm.close();
let out_vec: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
if !bal_ok1 {
return (99, out_vec, caps, Some(Str::lit("str_pool live balance mismatch")));
}
if !bal_ok2 {
return (99, out_vec, caps, Some(Str::lit("str_pool post-release balance mismatch")));
}
if !iters_empty {
return (99, out_vec, caps, Some(Str::lit("for-in iterators not unwound")));
}
if !frames_empty {
return (99, out_vec, caps, Some(Str::lit("call frames not unwound")));
}
match res {
Ok(c) => (c, out_vec, caps, None),
Err(RuntimeError { msg, .. }) => (2, out_vec, caps, Some(msg)),
}
}
}

pub(crate) fn vt_run_mem_chunk(prog_src: &[u8], input: &[u8]) -> (u8, Vec<u8>, u64, Option<Str>) {
let (c, out, caps, err) = run_mem_chunk_caps(prog_src, input);
(c, out, caps.scratch, err)
}

#[test]
fn vm_chunk_gsub_bounds_scratch_allocation_and_caps_expanding_chunks_to_max_str_bytes() {
rt::testing::check(|| {
// Chunk size cap enforces (MAX_STR_BYTES / rlen) * m using compiled literal length.
vt_check_chunk_cap("Z", 4_096, 1, 262_144);
vt_check_chunk_cap("\\.", 4_096, 1, 262_144);
vt_check_chunk_cap("ZZ", 4_096, 1, 524_288);
vt_check_chunk_cap("ZZZZ", 4_096, 1, 1_048_576);
vt_check_chunk_cap("ZZZZZ", 4_096, 1, 1_048_576);
vt_check_chunk_cap("ZZZZ", 4, 1, 1_048_576);
vt_check_chunk_cap("ZZZZ", 2, 1, 1_048_576);
vt_check_chunk_cap("[0-9]+", 16, 3, 131_072);
// 1. Sparse 64 KiB expanding literal (m=1, rlen=4096) enters chunk mode and stays bounded.
let p_z: Bytes = vt_gsub_prog("Z", 4_096, b'X');
let p_z_s = &p_z[..];
let mut in1: Bytes = Bytes::new();
in1.resize(65_536, b'a');
{
let sm = &mut in1[..65_536];
sm[0] = b'h';
sm[1] = b'\n';
sm[102] = b'Z';
sm[65_535] = b'\n';
}
let (c1, o1, cap1, e1) = vt_run_mem_chunk(p_z_s, &in1);
assert!(c1 == 0 && matches!(e1, None) && cap1 <= 65_536 + 262_144);
let o1_s = &o1[..];
assert_eq!(o1_s.len() as u64, 69_631);
assert!(&o1_s[..2] == b"h\n");
assert!(vt_all_eq(&o1_s[2..102], b'a'));
assert!(vt_all_eq(&o1_s[102..4_198], b'X'));
assert!(vt_all_eq(&o1_s[4_198..69_630], b'a'));
assert_eq!(o1_s[69_630], b'\n');
// 2. Sparse 1 MiB expanding literal (m=4, rlen=4096, max_c=1 MiB) streams in chunk mode.
let p_z4: Bytes = vt_gsub_prog("ZZZZ", 4_096, b'X');
let mut in2: Bytes = Bytes::new();
in2.resize(1_048_578, b'a');
{
let sm = &mut in2[..1_048_578];
sm[0] = b'h';
sm[1] = b'\n';
sm[102] = b'Z';
sm[103] = b'Z';
sm[104] = b'Z';
sm[105] = b'Z';
sm[1_048_577] = b'\n';
}
let (c2, o2, cap2, e2) = vt_run_mem_chunk(&p_z4, &in2);
assert!(c2 == 0 && matches!(e2, None) && cap2 <= 1_048_576 + 262_144);
let o2_s = &o2[..];
assert_eq!(o2_s.len() as u64, 1_052_670);
assert!(&o2_s[..2] == b"h\n");
assert!(vt_all_eq(&o2_s[2..102], b'a'));
assert!(vt_all_eq(&o2_s[102..4_198], b'X'));
assert!(vt_all_eq(&o2_s[4_198..1_052_669], b'a'));
assert_eq!(o2_s[1_052_669], b'\n');
// 3. Buffered span exceeding max_c (300,000 > 262,144) falls through to per-record path cleanly.
let mut in3: Bytes = Bytes::new();
in3.resize(300_002, b'a');
{
let sm = &mut in3[..300_002];
sm[0] = b'h';
sm[1] = b'\n';
sm[12] = b'Z';
sm[150_001] = b'\n';
sm[150_012] = b'Z';
sm[300_001] = b'\n';
}
let (c3, o3, cap3, e3) = vt_run_mem_chunk(p_z_s, &in3);
assert!(c3 == 0 && matches!(e3, None) && cap3 <= 150_000 + 262_144);
let o3_s = &o3[..];
assert_eq!(o3_s.len() as u64, 308_192);
assert!(&o3_s[..2] == b"h\n");
assert!(vt_all_eq(&o3_s[2..12], b'a'));
assert!(vt_all_eq(&o3_s[12..4_108], b'X'));
assert!(vt_all_eq(&o3_s[4_108..154_096], b'a'));
assert_eq!(o3_s[154_096], b'\n');
assert!(vt_all_eq(&o3_s[154_097..154_107], b'a'));
assert!(vt_all_eq(&o3_s[154_107..158_203], b'X'));
assert!(vt_all_eq(&o3_s[158_203..308_191], b'a'));
assert_eq!(o3_s[308_191], b'\n');
// 4. ByteSet chunk mode (cm_mode=3, 128 KiB, rlen=16) streams sparse matches with bounded cap.
let p_bs: Bytes = vt_gsub_prog("[0-9]+", 16, b'X');
let mut in4: Bytes = Bytes::new();
in4.resize(131_072, b'b');
{
let sm = &mut in4[..131_072];
sm[0] = b'h';
sm[1] = b'\n';
sm[102] = b'1';
sm[103] = b'2';
sm[104] = b'3';
sm[131_070] = b'9';
sm[131_071] = b'\n';
}
let (c4, o4, cap4, e4) = vt_run_mem_chunk(&p_bs, &in4);
assert!(c4 == 0 && matches!(e4, None) && cap4 <= 131_072 + 262_144);
let o4_s = &o4[..];
assert_eq!(o4_s.len() as u64, 131_100);
assert!(&o4_s[..2] == b"h\n");
assert!(vt_all_eq(&o4_s[2..102], b'b'));
assert!(vt_all_eq(&o4_s[102..118], b'X'));
assert!(vt_all_eq(&o4_s[118..131_083], b'b'));
assert!(vt_all_eq(&o4_s[131_083..131_099], b'X'));
assert_eq!(o4_s[131_099], b'\n');
Ok(())
});
}

pub(crate) fn vt_mem_str(prog: &str, input: &str) -> Str {
let (c, out, _, err) = vt_run_mem_chunk(prog.as_bytes(), input.as_bytes());
assert!(c == 0 && matches!(err, None));
rt::text::from_utf8_lossy(&out)
}

#[test]
fn field_stream_and_prefilter_count_fast_paths_edge_cases() {
rt::testing::check(|| {
// 1. Exact sum, empty file, missing trailing newline, negatives, floats, prefix, >2^53, -0.0, OFMT.
assert_eq!(&*vt_mem_str("{ s += $6 } END { print s }", ""), "\n");
assert_eq!(&*vt_mem_str("{ s += $6 } END { print (s == \"\") }", ""), "1\n");
assert_eq!(&*vt_mem_str("{ s += $2 } END { print s }", "a 10\nb 20\nc 30"), "60\n");
assert_eq!(&*vt_mem_str("{ s += $1 } END { print s }", "12abc\n-5\n2.5\n0500\n\nxyz\n"), "509.5\n");
assert_eq!(&*vt_mem_str("{ s += $1 } END { printf \"%.2f\\n\", s }", "1.25\n2.5\n"), "3.75\n");
assert_eq!(&*vt_mem_str("BEGIN { OFMT = \"%.1f\" } { s += $1 } END { print s }", "1.25\n2.25\n"), "3.5\n");
assert_eq!(&*vt_mem_str("BEGIN { s = -0.0 } { s += $1 } END { print s + 0 }", "-0\n0\n"), "0\n");
assert_eq!(&*vt_mem_str("BEGIN { s = -0.0 } { s += $1 } END { print sprintf(\"%.1f\", s) }", "-0\n-0\n-0\n"), "-0.0\n");
assert_eq!(&*vt_mem_str("BEGIN { s = -0.0 } { s += $1 } END { print sprintf(\"%.1f\", s) }", "-0\n0\n0\n"), "0.0\n");
assert_eq!(&*vt_mem_str("BEGIN { s = 9007199254740990 } { s += $1 } END { printf \"%.0f\\n\", s }", "1\n1\n1\n1\n10\n"), "9007199254741002\n");
assert_eq!(&*vt_mem_str("{ s += $1 } END { print s }", "  \t 7 \t\n\t8\n"), "15\n");
// 2. Line lengths crossing 16/32/63/64/65/128 bytes.
let lens: &[u64] = &[0, 1, 15, 16, 17, 31, 32, 33, 42, 63, 64, 65, 128];
let mut lines_b: Bytes = Bytes::new();
for i in 0..lens.len() as u64 {
let l: u64 = lens[i as usize];
if l >= 3 {
for _ in 0..(l - 2) {
rt::push_byte(&mut lines_b, b'a');
}
rt::push_bytes(&mut lines_b, " 3".as_bytes());
} else if l == 1 {
rt::push_byte(&mut lines_b, b'x');
}
rt::push_byte(&mut lines_b, b'\n');
}
let lines_s: Str = rt::text::from_utf8_lossy(&lines_b);
assert_eq!(&*vt_mem_str("{ s += $2 } END { print s, NR }", &lines_s), "33 13\n");
// 3. Comparisons: strnum vs string, leading zeros, missing field, all 6 relops, zero hits.
let cmp_in: Str = Str::lit("0500\n500\n0000000000000000500\nabc\n\n-5\n500.0\n0\n");
assert_eq!(&*vt_mem_str("$1 == 500 { c++ } END { print c }", &cmp_in), "4\n");
assert_eq!(&*vt_mem_str("$1 != 500 { c++ } END { print c }", &cmp_in), "4\n");
assert_eq!(&*vt_mem_str("$1 < 500 { c++ } END { print c }", &cmp_in), "3\n");
assert_eq!(&*vt_mem_str("$1 <= 500 { c++ } END { print c }", &cmp_in), "7\n");
assert_eq!(&*vt_mem_str("$1 > 500 { c++ } END { print c }", &cmp_in), "1\n");
assert_eq!(&*vt_mem_str("$1 >= 500 { c++ } END { print c }", &cmp_in), "5\n");
assert_eq!(&*vt_mem_str("BEGIN { c = 9007199254740992 } $1 == 1 { c++ } END { printf \"%.0f\\n\", c }", "1\n1\n"), "9007199254740992\n");
assert_eq!(&*vt_mem_str("$1 == 0 { c++ } END { print c }", &cmp_in), "2\n");
assert_eq!(&*vt_mem_str("$1 == 99999 { c++ } END { print (c == \"\") }", &cmp_in), "1\n");
assert_eq!(&*vt_mem_str("$5 == 0 { c++ } END { print c }", "a b\nc d\n"), "2\n");
assert_eq!(&*vt_mem_str("$5 == 1 { c++ } END { print (c == \"\") }", "a b\nc d\n"), "1\n");
assert_eq!(&*vt_mem_str("$5 > -1 { c++ } END { print c }", "a b\nc d\n"), "2\n");
// 4. Print 2/3, filter+print, OFS/ORS, out-of-order, dup, >32B field, $0, missing fields.
assert_eq!(&*vt_mem_str("{ print $2, $3 }", "a b c\nd e\nf\n\n"), "b c\ne \n \n \n");
assert_eq!(&*vt_mem_str("{ print $3, $1 }", "a b c\n"), "c a\n");
assert_eq!(&*vt_mem_str("{ print $2, $2 }", "a b c\n"), "b b\n");
assert_eq!(&*vt_mem_str("BEGIN { OFS = \"\\t\" } { print $2, $3 }", "a b c\n"), "b\tc\n");
assert_eq!(&*vt_mem_str("BEGIN { OFS = \"\\t\" } { print $2, $3 }", "a b c\nd e f\ng h\n"), "b\tc\ne\tf\nh\t\n");
assert_eq!(&*vt_mem_str("BEGIN { OFS = \", \"; ORS = \";\" } { print $1, $2 }", "a b\nc d\n"), "a, b;c, d;");
assert_eq!(&*vt_mem_str("$2 > 10 { print $1, $3, $2 }", "x 5 y\np 20 q\nr 10 s\nt 15\n"), "p q 20\nt  15\n");
let long35: Str = Str::lit("abcdefghijklmnopqrstuvwxyz012345678");
let mut lp: Str = long35.clone();
lp.push_str(" ");
lp.push_str(&long35);
lp.push_str(" ");
lp.push_str(&long35);
lp.push_str("\n");
let mut exp2: Str = long35.clone();
exp2.push_str(" ");
exp2.push_str(&long35);
exp2.push_str("\n");
let mut exp3: Str = long35.clone();
exp3.push_str(" ");
exp3.push_str(&long35);
exp3.push_str(" ");
exp3.push_str(&long35);
exp3.push_str("\n");
assert_eq!(&*vt_mem_str("{ print $1, $2 }", &lp), &*exp2);
assert_eq!(&*vt_mem_str("{ print $1, $2, $3 }", &lp), &*exp3);
let mut lp3: Str = lp.clone();
lp3.push_str(&lp);
lp3.push_str(&lp);
let mut exp2_3: Str = exp2.clone();
exp2_3.push_str(&exp2);
exp2_3.push_str(&exp2);
let mut exp3_3: Str = exp3.clone();
exp3_3.push_str(&exp3);
exp3_3.push_str(&exp3);
assert_eq!(&*vt_mem_str("{ print $1, $2 }", &lp3), &*exp2_3);
assert_eq!(&*vt_mem_str("{ print $1, $2, $3 }", &lp3), &*exp3_3);
assert_eq!(&*vt_mem_str("{ print $0, $1 }", "hi there\n"), "hi there hi\n");
// 5. Group-by add field & const, split_keys transition, tombstones, >256 keys, missing key/val.
assert_eq!(&*vt_mem_str("{ a[$1] += $2 } END { print length(a), a[\"x\"], a[\"y\"], a[\"\"] }", "x 10\ny 2.5\nx -3\n\nz\n"), "4 7 2.5 0\n");
assert_eq!(&*vt_mem_str("BEGIN { a[\"1\"] = 0; a[\"w\"] = 9; delete a[\"w\"] } { a[$1] += $2 } END { print length(a), a[\"1\"], a[\"2\"] }", "1 4\n2 5\n1 6\n"), "2 10 5\n");
let mut hi_b: Bytes = Bytes::new();
for i in 0u64..300 {
let mut ks: Str = Str::lit("k");
rt::Piece::put(&i, &mut ks);
rt::push_bytes(&mut hi_b, ks.as_bytes());
rt::push_bytes(&mut hi_b, " 2\n".as_bytes());
rt::push_bytes(&mut hi_b, ks.as_bytes());
rt::push_bytes(&mut hi_b, " 3\n".as_bytes());
}
let hi_s: Str = rt::text::from_utf8_lossy(&hi_b);
assert_eq!(&*vt_mem_str("{ a[$1] += $2 } END { print length(a), a[\"k0\"], a[\"k299\"] }", &hi_s), "300 5 5\n");
assert_eq!(&*vt_mem_str("{ c[$1]++ } END { print length(c), c[\"k10\"] }", &hi_s), "300 2\n");
assert_eq!(&*vt_mem_str("BEGIN { a[\"x\"] = \"10\"; a[\"y\"] = \"2.5\" } { a[$1] += $2 } END { print length(a), a[\"x\"], a[\"y\"] }", "x 1\nx 4\ny 1.5\ny 2\n"), "2 15 6\n");
let mut col_b: Bytes = Bytes::new();
for _ in 0u64..3 {
for i in 0u64..100 {
let mut ks: Str = Str::lit("k");
rt::Piece::put(&i, &mut ks);
rt::push_bytes(&mut col_b, ks.as_bytes());
rt::push_bytes(&mut col_b, " 2\n".as_bytes());
}
}
let col_s: Str = rt::text::from_utf8_lossy(&col_b);
assert_eq!(&*vt_mem_str("{ a[$1] += $2 } END { print length(a), a[\"k0\"], a[\"k63\"], a[\"k64\"], a[\"k99\"] }", &col_s), "100 6 6 6 6\n");
assert_eq!(&*vt_mem_str("{ c[$1]++ } END { print length(c), c[\"k0\"], c[\"k64\"], c[\"k99\"] }", &col_s), "100 3 3 3\n");
// 6. Prefilter-count fast path (/lit/ { c++ }): duplicate hits on same line, EOF w/o NL, NR/NF.
assert_eq!(&*vt_mem_str("/orders/ { c++ } END { print c }", "orders orders\nno\norders"), "2\n");
assert_eq!(&*vt_mem_str("/orders/ { c++ } END { print (c == \"\"), NR }", "a\nb\nc"), "1 3\n");
assert_eq!(&*vt_mem_str("/orders/ { c++ } END { print c, NR, NF }", "x orders y\na b\n"), "1 2 2\n");
assert_eq!(&*vt_mem_str("BEGIN { c = -2 } /orders/ { c++ } END { print c, NR }", "orders\nno\norders\norders\n"), "1 4\n");
assert_eq!(&*vt_mem_str("BEGIN { c = 0.5 } /orders/ { c++ } END { print c, NR }", "orders\nno\norders\n"), "2.5 3\n");
assert_eq!(&*vt_mem_str("BEGIN { c = 9007199254740991 } /orders/ { c++ } END { printf \"%.0f %d\\n\", c, NR }", "no\norders\nno\norders\n"), "9007199254740992 4\n");
// 7. Non-default FS/RS, END reading NF/$0, sub/exit/getline disabling fast path.
assert_eq!(&*vt_mem_str("BEGIN { FS = \",\" } { s += $2 } END { print s }", "a,10\nb,20\n"), "30\n");
assert_eq!(&*vt_mem_str("BEGIN { RS = \"\" } { s += $3 } END { print s, NR }", "1 2\n3\n\n4 5\n6\n"), "9 2\n");
assert_eq!(&*vt_mem_str("{ s += $1 } END { print s, NF, $0 }", "10 20\n30 40 50\n"), "40 3 30 40 50\n");
assert_eq!(&*vt_mem_str("{ sub(/1/, \"9\", $1); s += $1 } END { print s }", "1\n2\n"), "11\n");
assert_eq!(&*vt_mem_str("{ s += $1; if (NR == 2) exit } END { print s }", "10\n20\n30\n"), "30\n");
assert_eq!(&*vt_mem_str("{ getline x; s += $1 } END { print s }", "1\n2\n3\n4\n"), "4\n");
// 8. Multiple files + -F, + NR/FNR via MemFs and exec_raw_args.
assert_command_files_output(&[(Str::lit("/f1.txt"), Str::lit("a 10\nb 20\n")), (Str::lit("/f2.txt"), Str::lit("c 30\nd 40\ne 50\n"))], &[Str::lit("{ s += $2 } END { print s, NR, FNR }"), Str::lit("/f1.txt"), Str::lit("/f2.txt")], "150 5 3\n")?;
assert_command_files_output(&[(Str::lit("/c1.csv"), Str::lit("a,7\nb,8\n"))], &[Str::lit("-F,"), Str::lit("{ s += $2 } END { print s }"), Str::lit("/c1.csv")], "15\n")?;
Ok(())
});
}

#[test]
fn vm_assigning_a_number_strnum_or_uninit_to_0_preserves_type_and_full_precision() {
rt::testing::check(|| {
// 1. Numeric comparisons on $0 after numeric assignment (not lexicographic string order).
assert_balanced_output("{$0=$1*$2} $0>9{print}", "5 2\n", "10\n");
assert_balanced_output("{$0=$1*$2} $0<9{print}", "5 2\n", "");
// 2. Numeric zero assigned to $0 is falsy, whereas explicit string "0" stays truthy.
assert_balanced_output("{$0=$2+0; if ($0) print \"nonzero\"; else print \"zero\"}", "a 0\n", "zero\n");
assert_balanced_output("{$0=\"0\"; if ($0) print \"nonzero\"; else print \"zero\"}", "a 0\n", "nonzero\n");
// 3. Strnum and uninitialized assignments preserve provenance.
assert_balanced_output("{$0=$2; if ($0) print \"nonzero\"; else print \"zero\"}", "a 0\n", "zero\n");
assert_balanced_output("{$0=u; print ($0==0), ($0==\"\"), ($0 ? 1 : 0)}", "5 2\n", "1 1 0\n");
assert_balanced_output("{$0=\"\"; print ($0==0), ($0==\"\")}", "5 2\n", "0 1\n");
// 4. Full f64 precision is preserved for $0 arithmetic and printf (not CONVFMT-rounded).
assert_balanced_output("{$0=$1*$2; t+=$0} END{printf \"%.2f\\n\", t}", "1234567 1.5\n", "1851850.50\n");
assert_balanced_output("{$0=$1*$2; x=$0; printf \"%.2f %.2f %.2f\\n\", $0, x, $1}", "1234567 1.5\n", "1851850.50 1851850.50 1851850.00\n");
// 5. OFMT/CONVFMT formatting, %c, self-assignment, ++$0, and string/numeric comparisons.
assert_balanced_output("{OFMT=\"%.2f\"; $0=$1*$2; print $0; print}", "1234567 1.5\n", "1851850.50\n1851850.50\n");
assert_balanced_output("{$0=$1*$2; CONVFMT=\"%.1f\"; a[$0]=1; n=split($0, p, \".\"); print $0 \"\", length(), length($0), ($0==\"1851850.5\"), (\"1851850.5\" in a), index($0, \"0.5\"), n, p[1], p[2], ($0 ~ /0\\.5/), tolower($0), toupper($0)}", "1234567 1.5\n", "1851850.5 9 9 1 1 7 2 1851850 5 1 1851850.5 1851850.5\n");
assert_balanced_output("{$0=$1*$2; CONVFMT=\"%.1f\"; print sub(/0\\.5/, \"X\"), $0}", "1234567 1.5\n", "1 185185X\n");
assert_balanced_output("BEGIN{FS=\"3\"; CONVFMT=\"%.2f\"; $0=1/3; CONVFMT=\"%.8f\"; print NF}", "", "3\n");
assert_balanced_output("{$0=65; printf \"[%c]\\n\", $0}", "x\n", "[A]\n");
assert_balanced_output("{$0=9; ++$0; $0=$0; print ($0>9), ($0>\"9\"), ($0==\"10\"), ($0==$1)}", "x\n", "1 0 1 1\n");
// 6. Field rebuild, NF write, and matching sub clear numeric provenance; non-matching sub keeps it.
assert_balanced_output("{$0=$1*$2; $1=$1; print ($0>9)}", "5 2\n", "0\n");
assert_balanced_output("{$0=$1*$2; NF=NF; print ($0>9)}", "5 2\n", "0\n");
assert_balanced_output("{$0=$1*$2; sub(/9/,\"X\"); a=($0>9); sub(/0/,\"0\"); b=($0>9); print a, b}", "5 2\n", "1 0\n");
assert_balanced_output("{$0=10; getline; print ($0>9)}", "x\n2\n", "0\n");
// 7. Reusing a global string slot (vm_stg_recspan_inplace) does not lose numeric type.
assert_balanced_output("{x=\"abc\" \"def\"; $0=10; x=$0; print (x>9), (x==10)}", "5 2\n", "1 1\n");
Ok(())
});
}

#[test]
fn vm_adjacent_prefix_increments_and_decrements_concatenate() {
rt::testing::check(|| {
for (src, want) in [(Str::lit("BEGIN { b = 1; c = 8; print ++b ++c, b, c }"), Str::lit("29 2 9\n")), (Str::lit("BEGIN { b = 1; c = 8; print --b --c, b, c }"), Str::lit("07 0 7\n")), (Str::lit("BEGIN { b = 1; c = 8; print ++b --c, b++ ++c, b, c }"), Str::lit("27 28 3 8\n")), (Str::lit("BEGIN { a[1] = 1; c = 8; print ++a[1] ++c, a[1], c }"), Str::lit("29 2 9\n")), (Str::lit("BEGIN { $0 = \"3 4 5\"; i = 1; print ++$1 ++i, $++i++, $0 }"), Str::lit("42 5 4 4 6\n")), (Str::lit("BEGIN { b = 2; print ++b^2, -++b --b }"), Str::lit("9 -43\n"))].iter() {
let (c, o, e) = vt_run_balanced(src, "", true, false);
assert!(c == 0 && o == *want && matches!(e, None));
}
Ok(())
});
}

#[test]
fn vm_nonexistent_field_comparisons_match_uninit_across_fast_and_slow_paths() {
rt::testing::check(|| {
let pad64 = "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz";
// Issue #2969: static-field fast path, numeric variable, dynamic index, NF, and string literals.
// All 6 relational operators in both operand orders, matching a numeric variable.
// Single-field `only_k` fast path on short, empty, and whitespace-only lines.
// `$0` is an existing empty record on a blank line and in BEGIN; past-NF fields are uninit.
// Past-NF vs strnum field, and scalar copy of a nonexistent field.
// Assigned empty string vs unset vs assigned uninit vs shrinking NF.
// Same field before and after high-precision numeric assignment.
// Guarded constant array increment uses CmpFieldNum (not field-streamed: kind 4 requires !p.has_cmp).
// Field-stream fast paths on missing fields: record 1 clears fs_dirty via vm_exec_rule,
// record 2 is a short missing-$3 row with >= 64 bytes left (fs_scan_line fast = true),
// and trailing missing-$3 rows cover fast = false (>= 64-byte line and < 64 bytes left).
for (src, inp, want) in [(Str::lit("BEGIN { x = 0 } { print ($2 == 0), ($2 == x), ($(1+1) == 0), (NF > $1), ($2 == $1), ($2 == \"\"), ($2 == \"0\") }"), Str::lit("\n"), Str::lit("1 1 1 0 1 1 0\n")), (Str::lit("BEGIN { y = 0; k = 3 } { print ($3 == 0), ($(1+2) == 0), ($3 == y), ($k == 0), ($3 == 0.0), ($3 == -0.0), ($3 == 1-1) }"), Str::lit("a b\n"), Str::lit("1 1 1 1 1 1 1\n")), (Str::lit("{ print ($2 == 0), ($2 != 0), ($2 < 0), ($2 <= 0), ($2 > 0), ($2 >= 0) }"), Str::lit("\n"), Str::lit("1 0 0 1 0 1\n")), (Str::lit("BEGIN { x = 0 } { print ($2 == x), ($2 != x), ($2 < x), ($2 <= x), ($2 > x), ($2 >= x) }"), Str::lit("\n"), Str::lit("1 0 0 1 0 1\n")), (Str::lit("{ print ($2 == 1), ($2 != 1), ($2 < 1), ($2 <= 1), ($2 > 1), ($2 >= 1) }"), Str::lit("\n"), Str::lit("0 1 1 1 0 0\n")), (Str::lit("{ print ($2 == -1), ($2 != -1), ($2 < -1), ($2 <= -1), ($2 > -1), ($2 >= -1) }"), Str::lit("\n"), Str::lit("0 1 0 0 1 1\n")), (Str::lit("{ print (0 == $2), (0 != $2), (0 < $2), (0 <= $2), (0 > $2), (0 >= $2), (-1 < $2), (1 > $2) }"), Str::lit("\n"), Str::lit("1 0 0 1 0 1 1 1\n")), (Str::lit("{ print ($2 == 0) }"), Str::lit("a\n\n   \na 0\na x\n"), Str::lit("1\n1\n1\n1\n0\n")), (Str::lit("{ print ($2 > -1) }"), Str::lit("a\n\n   \na -2\n"), Str::lit("1\n1\n1\n0\n")), (Str::lit("{ print ($2 < 0) }"), Str::lit("a\n\n   \na -1\n"), Str::lit("0\n0\n0\n1\n")), (Str::lit("BEGIN { x = 0 } { print ($0 == 0), ($0 == x), ($0 == \"\"), ($0 == \"0\"), ($1 == 0), ($1 == x) }"), Str::lit("\n"), Str::lit("0 0 1 0 1 1\n")), (Str::lit("BEGIN { x = 0; print ($0 == 0), ($0 == \"\"), ($1 == 0), ($1 == x), ($2 == 0) }"), Str::new(), Str::lit("0 1 1 1 1\n")), (Str::lit("{ x = $2; print ($2 == $1), ($1 == $2), ($2 == 0), (x == 0), (x == \"\"), (x == \"0\") }"), Str::lit("0\n"), Str::lit("1 1 1 1 1 0\n")), (Str::lit("BEGIN { x = 0 } { $2 = \"\"; print ($2 == 0), ($2 == x), ($2 == \"\"), ($2 == \"0\"), ($3 == 0), ($3 == x) }"), Str::lit("a b\n"), Str::lit("0 0 1 0 1 1\n")), (Str::lit("BEGIN { x = 0 } { $2 = u; print ($2 == 0), ($2 == x), ($2 == \"\"), ($2 == \"0\") }"), Str::lit("a b\n"), Str::lit("1 1 1 0\n")), (Str::lit("BEGIN { x = 0 } { NF = 1; print ($2 == 0), ($2 == x), ($2 == \"\"), ($3 == 0) }"), Str::lit("a 0 c\n"), Str::lit("1 1 1 1\n")), (Str::lit("BEGIN { z = 0; limit = 1000000 } { a = ($2 == 0); b = ($2 == z); $2 = 999999.70; print a, b, ($2 < 1000000), ($2 < limit) }"), Str::lit("a\n"), Str::lit("1 1 1 1\n")), (Str::lit("$3 > -1 { a[$1] += 1 } END { print a[\"p\"] + 0, a[\"q\"] + 0 }"), Str::lit("p\nq x -5\np x 0\n"), Str::lit("2 0\n")), (Str::lit("$3 == 0 { s += $1 } END { print s }"), rt::text(&[&"1 x 0\n2 x\n3 x 0\n4 x 1\n5 ", &pad64, &"\n8 x\n"]), Str::lit("19\n")), (Str::lit("$3 == 0 { c++ } END { print c }"), rt::text(&[&"w x 0\na b\nc d 1 ", &pad64, &"\ne f 0\ng h\n"]), Str::lit("4\n")), (Str::lit("$3 == 0 { print $1, $2 }"), rt::text(&[&"w x 0\na b\nc d 1 ", &pad64, &"\ne f 0\ng h\n"]), Str::lit("w x\na b\ne f\ng h\n")), (Str::lit("$3 == 0 { print $1, $2, $3 }"), rt::text(&[&"w x 0\na b\nc d 1 ", &pad64, &"\ne f 0\ng h\n"]), Str::lit("w x 0\na b \ne f 0\ng h \n")), (Str::lit("$3 > -1 { a[$1] += $2 } END { print a[\"p\"] + 0, a[\"q\"] + 0 }"), rt::text(&[&"p 1 0\np 7\nq 4 -5 ", &pad64, &"\np 2 0\np 5\n"]), Str::lit("15 0\n"))].iter() {
assert_balanced_output(src, inp, want);
}
// Real empty fields with explicit `-F` (single-byte and regex) stay plain `""` (not uninit),
// including on the `only_k` fallback, while fields past NF compare as uninit.
for (fs, src, inp, want) in [(Str::lit(","), Str::lit("BEGIN { x = 0 } { print ($2 == 0), ($2 == x), ($(1+1) == 0), ($2 == \"\"), ($4 == 0), ($4 == x) }"), Str::lit("a,,c\n"), Str::lit("0 0 0 1 1 1\n")), (Str::lit(","), Str::lit("{ print ($2 == 0) }"), Str::lit("a,,c\n"), Str::lit("0\n")), (Str::lit(","), Str::lit("{ print ($1 == 0) }"), Str::lit(",b\n"), Str::lit("0\n")), (Str::lit(","), Str::lit("{ print ($2 == 0) }"), Str::lit("a,\n"), Str::lit("0\n")), (Str::lit(","), Str::lit("{ print ($4 == 0) }"), Str::lit("a,,c\n"), Str::lit("1\n")), (Str::lit(","), Str::lit("{ print ($1 == 0) }"), Str::lit("\n"), Str::lit("1\n")), (Str::lit("[:,]"), Str::lit("{ print ($2 == 0) }"), Str::lit("a:,c\n"), Str::lit("0\n")), (Str::lit("[:,]"), Str::lit("{ print ($4 == 0) }"), Str::lit("a:,c\n"), Str::lit("1\n"))].iter() {
assert_command_output(&[Str::lit("-F"), rt::owned(&fs), rt::owned(&src)], inp, want);
}
Ok(())
});
}

pub(crate) fn run_mem_pool_caps(prog_src: &[u8], input: &[u8]) -> (u8, Str, MemChunkCaps, Option<Str>) {
let (c, out, caps, err) = run_mem_chunk_caps(prog_src, input);
let out_str: Str = rt::text::from_utf8_lossy(&out);
(c, out_str, caps, err)
}

#[test]
fn constant_field_sub_gsub_and_modified_field_print_preserve_semantics_and_bound_buffers() {
rt::testing::check(|| {
for (src, inp, want) in [(Str::lit("BEGIN { FS = \",\"; OFS = \":\" } { n = gsub(/z/, \"Q\", $2); print n, $0, NF }"), Str::lit("a,b,c\n"), Str::lit("0:a,b,c:3\n")), (Str::lit("{ n = gsub(/9/, \"8\", $1); print n, ($1 == 42) }"), Str::lit("042\n"), Str::lit("0 1\n")), (Str::lit("{ n = gsub(/z/, \"Q\", $6); print n, NF, $0 }"), Str::lit("a b c\n"), Str::lit("0 3 a b c\n")), (Str::lit("{ n = sub(/foo/, \"qux\", $2); print n, $0 }"), Str::lit("a foo b\n"), Str::lit("1 a qux b\n")), (Str::lit("{ n = gsub(/foo/, \"qux\", $2); print n, $0 }"), Str::lit("x foo_foo_foo y\n"), Str::lit("3 x qux_qux_qux y\n")), (Str::lit("{ n = sub(/oooo/, \"o\", $2); print n, $2 }"), Str::lit("a zoooo b\n"), Str::lit("1 zo\n")), (Str::lit("{ n = gsub(/a/, \"bb\", $2); print n, $0 }"), Str::lit("x aaa y\n"), Str::lit("3 x bbbbbb y\n")), (Str::lit("{ n = gsub(/a/, \"\", $2); print n, \"[\" $2 \"]\", $0 }"), Str::lit("p qaqa r\n"), Str::lit("2 [qq] p qq r\n")), (Str::lit("{ n = gsub(/foo/, u, $2); print n, \"[\" $2 \"]\" }"), Str::lit("a foobar b\n"), Str::lit("1 [bar]\n")), (Str::lit("{ n = gsub(/foo/, \"[&]\", $2); print n, $2 }"), Str::lit("a foofoo b\n"), Str::lit("2 [foo][foo]\n")), (Str::lit("{ n = gsub(/foo/, \"\\\\&\", $2); print n, $2 }"), Str::lit("a foofoo b\n"), Str::lit("2 &&\n")), (Str::lit("{ r = \"q\" $1; n = gsub(/foo/, r, $2); print n, $2 }"), Str::lit("ux foo b\n"), Str::lit("1 qux\n")), (Str::lit("{ r = sprintf(\"%c%c\", 92, 92); n = gsub(/foo/, r, $2); print n, length($2) }"), Str::lit("a foo b\n"), Str::lit("1 2\n")), (Str::lit("{ n = gsub(/x/, \"\", $2); print n, \"[\" $2 \"]\", $0 }"), Str::lit("a x b\nm miss z\nq xx r\ne x f\n"), Str::lit("1 [] a  b\n0 [miss] m miss z\n2 [] q  r\n1 [] e  f\n")), (Str::lit("{ n = gsub(/x/, \"longer\", $2); print n, $2 }"), Str::lit("a x b\nc miss d\ne xx f\ng x h\n"), Str::lit("1 longer\n0 miss\n2 longerlonger\n1 longer\n")), (Str::lit("{ gsub(/a/, \"A\", $2); gsub(/A/, \"AA\", $2); print $2 }"), Str::lit("p aaa q\n"), Str::lit("AAAAAA\n")), (Str::lit("{ gsub(/a/, \"A\", $2); n = gsub(/A/, \"\", $2); print n, \"[\" $2 \"]\" }"), Str::lit("p aaa q\n"), Str::lit("3 []\n")), (Str::lit("{ $2 = $1 \"z\"; x = $2; gsub(/a/, \"A\", $2); print x, $2 }"), Str::lit("ma b\n"), Str::lit("maz mAz\n")), (Str::lit("{ n = gsub(/foo/, $2, $2); print n, $2 }"), Str::lit("a foo_1 b\n"), Str::lit("1 foo_1_1\n")), (Str::lit("{ $2 = \"foo_1\"; n = gsub(/foo/, $2, $2); print n, $2 }"), Str::lit("a b c\n"), Str::lit("1 foo_1_1\n")), (Str::lit("{ $2 = $1 \"_1\"; n = gsub(/foo/, $2, $2); print n, $2 }"), Str::lit("foo b c\n"), Str::lit("1 foo_1_1\n")), (Str::lit("BEGIN { CONVFMT = \"%.2f\" } { $2 = 1.5; gsub(/0/, \"9\", $2); print $2 }"), Str::lit("a b c\n"), Str::lit("1.59\n")), (Str::lit("{ $2 = $1; n = gsub(/0/, \"0\", $2); print n, ($2 == 42), $2; $2 = $1; m = gsub(/9/, \"8\", $2); print m, ($2 == 42), $2 }"), Str::lit("042 x\n"), Str::lit("1 0 042\n0 1 042\n")), (Str::lit("{ $2 = u; n = gsub(/^$/, \"X\", $2); print n, $2; $2 = u; m = gsub(/z/, \"X\", $2); print m, \"[\" $2 \"]\" }"), Str::lit("a b c\n"), Str::lit("1 X\n0 []\n")), (Str::lit("BEGIN { FS = \",\"; OFS = \"|\" } { n = gsub(/^$/, \"X\", $5); printf \"%d %d [%s]\\n\", n, NF, $0 }"), Str::lit("a,b\n"), Str::lit("1 5 [a|b|||X]\n")), (Str::lit("BEGIN { FS = \"[:,]\"; OFS = \"|\" } { n = gsub(/b/, \"B\", $2); printf \"%d %s [%s]\\n\", n, $4, $0 }"), Str::lit("a:b,c:d\n"), Str::lit("1 d [a|B|c|d]\n")), (Str::lit("{ print $2, gsub(/foo/, \"qux\", $2), $2 }"), Str::lit("a foo_1 b\n"), Str::lit("foo_1 1 qux_1\n")), (Str::lit("{ print $0, gsub(/foo/, \"qux\", $2), $0 }"), Str::lit("a foo_1 b\n"), Str::lit("a foo_1 b 1 a qux_1 b\n")), (Str::lit("{ print; gsub(/foo/, \"qux\", $2); print $2 }"), Str::lit("x foo y\np fooq r\n"), Str::lit("x foo y\nqux\np fooq r\nquxq\n")), (Str::lit("BEGIN { OFS = \":\" } { NF = 2; gsub(/foo/, \"qux\", $1); printf \"%d %s\\n\", NF, $0 }"), Str::lit("foo bar baz\n"), Str::lit("2 qux:bar\n")), (Str::lit("BEGIN { OFS = \":\" } { NF = \"02\"; before = NF; gsub(/foo/, \"qux\", $1); printf \"%s %s %s\\n\", before, NF, $0 }"), Str::lit("foo bar baz\n"), Str::lit("02 2 qux:bar\n")), (Str::lit("BEGIN { $0 = 123; n = gsub(/2/, \"9\", $1); print n, $1, $0 }"), Str::new(), Str::lit("1 193 193\n")), (Str::lit("{ $2 = \"abc\"; print $2 }"), Str::lit("x y z\n"), Str::lit("abc\n")), (Str::lit("{ $2 = \"\"; print $2 }"), Str::lit("x y z\n"), Str::lit("\n")), (Str::lit("BEGIN { OFMT = \"%.3f\" } { $2 = 1.5; print $2 }"), Str::lit("x y z\n"), Str::lit("1.500\n")), (Str::lit("BEGIN { ORS = \"!\\n\" } { $2 = \"abc\"; print $2 }"), Str::lit("x y z\n"), Str::lit("abc!\n")), (Str::lit("{ $2 = $1; print $2 }"), Str::lit("007 x\n"), Str::lit("007\n"))].iter() {
assert_balanced_output(src, inp, want);
}
let s32: Str = Str::lit("abcdefghijklmnopqrstuvwxyz012345");
let s40: Str = Str::lit("0123456789abcdefghijklmnopqrstuvwxyzABCD");
assert_eq!(s32.len() as u64, 32);
assert_eq!(s40.len() as u64, 40);
assert_balanced_output(&rt::text(&[&"{ $2 = \"", &s32, &"\"; print $2 }"]), "x y z\n", &rt::text(&[&s32, &"\n"]));
assert_balanced_output(&rt::text(&[&"{ $2 = \"", &s40, &"\"; print $2 }"]), "x y z\n", &rt::text(&[&s40, &"\n"]));
let mut big: Bytes = Bytes::new();
big.resize(70_000, b'a');
let mut inp_a: Bytes = Bytes::new();
for _ in 0u64..3 {
rt::push_bytes(&mut inp_a, "x ".as_bytes());
rt::push_bytes(&mut inp_a, &big);
rt::push_bytes(&mut inp_a, " y\n".as_bytes());
}
let prog_a: Bytes = vt_bytes("{ sub(/a/, \"b\", $2); print length($2) }");
let (ca, oa, capsa, ea) = run_mem_pool_caps(&prog_a, &inp_a);
assert_eq!(ca, 0);
assert!(matches!(ea, None));
assert!(capsa.scratch <= STR_POOL_MAX_REUSE_CAP);
assert_eq!(&*oa, "70000\n70000\n70000\n");
let mut inp_b: Bytes = Bytes::new();
rt::push_bytes(&mut inp_b, "x ".as_bytes());
rt::push_bytes(&mut inp_b, &big);
rt::push_bytes(&mut inp_b, " y\n".as_bytes());
let prog_b: Bytes = vt_bytes("{ sub(/a/, \"b\", $2); n = sub(/.+/, \"Z\", $2); print n, $2 }");
let (cb, ob, capsb, eb) = run_mem_pool_caps(&prog_b, &inp_b);
assert_eq!(cb, 0);
assert!(matches!(eb, None));
assert!(capsb.scratch <= STR_POOL_MAX_REUSE_CAP);
assert!(capsb.max_live <= STR_POOL_MIN_CAP);
assert!(capsb.max_any <= STR_POOL_MAX_REUSE_CAP);
assert_eq!(&*ob, "1 Z\n");
let prog_c: Bytes = vt_bytes("{ sub(/a/, \"b\", $2); sub(/.+/, \"\", $2); print \"[\" $2 \"]\" }");
let (cc, oc, capsc, ec) = run_mem_pool_caps(&prog_c, &inp_b);
assert_eq!(cc, 0);
assert!(matches!(ec, None));
assert!(capsc.scratch <= STR_POOL_MAX_REUSE_CAP);
assert!(capsc.max_live <= STR_POOL_MIN_CAP);
assert!(capsc.max_any <= STR_POOL_MAX_REUSE_CAP);
assert_eq!(&*oc, "[]\n");
let shrink_sizes: &[u64] = &[60_000, STR_POOL_MAX_REUSE_CAP, 70_000];
for &sz in shrink_sizes.iter() {
let mut sz_buf: Bytes = Bytes::new();
sz_buf.resize(sz as usize, b'a');
let mut inp_s1: Bytes = Bytes::new();
for _ in 0u64..2 {
rt::push_bytes(&mut inp_s1, "x ".as_bytes());
rt::push_bytes(&mut inp_s1, &sz_buf);
rt::push_bytes(&mut inp_s1, " y\n".as_bytes());
}
let prog_s1: Bytes = vt_bytes("{ sub(/a/, \"b\", $2); sub(/.+/, \"Z\", $2); keep[NR] = $2 } END { print length(keep), keep[1], keep[2] }");
let (cs1, os1, caps1, es1) = run_mem_pool_caps(&prog_s1, &inp_s1);
assert_eq!(cs1, 0);
assert!(matches!(es1, None));
assert_eq!(&*os1, "2 Z Z\n");
assert!(caps1.scratch <= STR_POOL_MAX_REUSE_CAP);
assert!(caps1.max_live <= STR_POOL_MIN_CAP);
assert!(caps1.max_any <= STR_POOL_MAX_REUSE_CAP);
let mut krow: Bytes = Bytes::new();
rt::push_bytes(&mut krow, "x k:".as_bytes());
krow.resize((sz + 2) as usize, b'a');
rt::push_bytes(&mut krow, " y\n".as_bytes());
let mut inp_s2: Bytes = Bytes::new();
for _ in 0u64..3 {
rt::push_bytes(&mut inp_s2, &krow);
}
let prog_s2: Bytes = vt_bytes("{ t = $1 \"x\"; sub(/:.*/, \"\", $2); keep[NR] = $2 } END { print length(keep), keep[1], keep[2], keep[3], t }");
let (cs2, os2, caps2, es2) = run_mem_pool_caps(&prog_s2, &inp_s2);
assert_eq!(cs2, 0);
assert!(matches!(es2, None));
assert_eq!(&*os2, "3 k k k xx\n");
assert!(caps2.scratch <= STR_POOL_MAX_REUSE_CAP);
assert!(caps2.max_live <= STR_POOL_MIN_CAP);
assert!(caps2.max_any <= STR_POOL_MAX_REUSE_CAP);
}
let mut big_b: Bytes = Bytes::new();
big_b.resize(130_000, b'b');
let mut inp_s3: Bytes = Bytes::new();
for _ in 0u64..2 {
rt::push_bytes(&mut inp_s3, "x ".as_bytes());
rt::push_bytes(&mut inp_s3, &big);
rt::push_bytes(&mut inp_s3, ":".as_bytes());
rt::push_bytes(&mut inp_s3, &big_b);
rt::push_bytes(&mut inp_s3, " y\n".as_bytes());
}
let prog_s3: Bytes = vt_bytes("{ t = $1 \"x\"; sub(/:.*/, \"\", $2); keep[NR] = $2 } END { print length(keep[1]), length(keep[2]), t }");
let (cs3, os3, caps3, es3) = run_mem_pool_caps(&prog_s3, &inp_s3);
assert_eq!(cs3, 0);
assert!(matches!(es3, None));
assert_eq!(&*os3, "70000 70000 xx\n");
assert!(caps3.scratch <= STR_POOL_MAX_REUSE_CAP);
assert!(caps3.max_live < 150_000);
assert!(caps3.max_any < 150_000);
let prog_s4: Bytes = vt_bytes("{ sub(/a/, \"c\", $2); sub(/:.*/, \"\", $2); keep[NR] = $2 } END { print length(keep[1]), length(keep[2]) }");
let (cs4, os4, caps4, es4) = run_mem_pool_caps(&prog_s4, &inp_s3);
assert_eq!(cs4, 0);
assert!(matches!(es4, None));
assert_eq!(&*os4, "70000 70000\n");
assert!(caps4.scratch <= STR_POOL_MAX_REUSE_CAP);
assert!(caps4.max_live < 150_000);
assert!(caps4.max_any < 150_000);
Ok(())
});
}

#[test]
fn strpool_try_alloc_swap_rejects_oversized_buffers_and_preserves_empty_buffers() {
rt::testing::check(|| {
let mut pool: StrPool = StrPool::new();
let mut b: Bytes = Bytes::with_capacity(STR_POOL_MIN_CAP as usize);
rt::push_bytes(&mut b, "hello".as_bytes());
assert!(matches!(pool.try_alloc_swap(&mut b), None));
assert_eq!(b.len() as u64, 5);
let seed: StrId = pool.alloc_bytes(b"seed")?;
pool.release(seed);
assert_eq!(pool.free_ids.len() as u64, 1);
let mut empty_big: Bytes = Bytes::with_capacity(70_000);
let orig_cap: u64 = empty_big.capacity() as u64;
let Some(eid) = pool.try_alloc_swap(&mut empty_big) else {
assert!(false);
return Ok(());
};
assert!(eid == STR_EMPTY);
assert_eq!(empty_big.capacity() as u64, orig_cap);
assert_eq!(pool.free_ids.len() as u64, 1);
let rejected: &[(u64, u64)] = &[(128, 64), (60_000, 1), (STR_POOL_MAX_REUSE_CAP, 1), (70_000, 1), (70_000, 60_000), (200_000, 70_000)];
for &(cap, len) in rejected.iter() {
let mut rb: Bytes = Bytes::with_capacity(cap as usize);
rb.resize(len as usize, b'z');
assert!(matches!(pool.try_alloc_swap(&mut rb), None));
assert_eq!(rb.len() as u64, len);
assert_eq!(pool.free_ids.len() as u64, 1);
}
let mut small: Bytes = Bytes::with_capacity(STR_POOL_MIN_CAP as usize);
rt::push_byte(&mut small, b'q');
let Some(sid1) = pool.try_alloc_swap(&mut small) else {
assert!(false);
return Ok(());
};
assert_eq!(pool.free_ids.len() as u64, 0);
assert_eq!(small.len() as u64, 0);
assert!((small.capacity() as u64) <= STR_POOL_MAX_REUSE_CAP);
assert!(pool.dyn_slice(sid1) == b"q");
pool.release(sid1);
let mut full: Bytes = Bytes::with_capacity(60_000);
full.resize(60_000, b'm');
let Some(sid2) = pool.try_alloc_swap(&mut full) else {
assert!(false);
return Ok(());
};
assert_eq!(pool.free_ids.len() as u64, 0);
assert_eq!(full.len() as u64, 0);
assert_eq!(pool.dyn_slice(sid2).len() as u64, 60_000);
pool.release(sid2);
let zeros: Vec<u32> = vec![0; pool.refs.len()];
assert_str_pool_balanced(&pool, &zeros, false)?;
Ok(())
});
}

pub(crate) fn assert_single_concat_buf(src: &str, want_out: &str, want_begin_calls: u64) -> Result<(), rt::OneOf2<CompileError, ParseError>> {
{
let _layer_103 = rt::sys::MemFs::provide();
let _layer_104 = rt::sys::stdio::Capture::provide();
let _layer_105 = rt::sys::env::Test::provide();
let _layer_106 = rt::sys::clock::Fixed::provide();
let _layer_107 = rt::sys::process::Test::provide();

let ast = parse_program_safe(vt_bytes(src), false, Encoding::Single, false).map_err(rt::OneOf2::B)?;
let mut re_cache = RegexCache::new();
let prog = compile_and_optimize(ast, &mut re_cache, &CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Single, cli_vars: Vec::new() }).map_err(rt::OneOf2::A)?;
let mut begin_calls = 0u64;
if let Some(br) = prog.begin_rule {
for pc in br.entry_pc as u64..br.end_pc as u64 {
if prog.code[pc as usize].op == Op::CallFn.bytecode_tag() {
begin_calls += 1;
}
}
}
assert_eq!(begin_calls, want_begin_calls);
let mut vm = Vm::new(prog, re_cache, Encoding::Single, false, false, vt_sip());
vm.reader.reset_source(ReaderSource::Mem);
let res: Result<u8, RuntimeError> = match 'try_101: {
Ok(Ok(match vm.run() { Ok(v) => v, Err(e) => break 'try_101 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
let n_bufs = vm.str_pool.bufs.len() as u64;
let n_free = vm.str_pool.free_ids.len() as u64;
let bal_ok = match 'try_102: {
match vm_verify_str_pool_balanced(&vm) { Ok(v) => v, Err(e) => break 'try_102 Err(e) };
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
vm_release_all_strings(&mut vm);
vm.close();
let out = rt::sys::stdio::Capture::stdout_bytes();
assert!(matches!(res, Ok(0)));
assert!(bal_ok);
assert_eq!(&*rt::text::from_utf8_lossy(&out), AsRef::<str>::as_ref(&want_out));
assert_eq!(n_bufs, 1);
assert_eq!(n_free, 0);
Ok(())
}
}

#[test]
fn vm_multi_operand_concat_append_ownership_aliasing_and_side_effects() {
rt::testing::check(|| {
// Both global and non-inlined local multi-operand appends grow one StrPool buffer in place.
assert_single_concat_buf("BEGIN { for (i = 1; i <= 20; i++) s = s \"ab\" \"cd\"; print length(s) }", "80\n", 0)?;
assert_single_concat_buf("function build(n,  i, r) { if (n < 0) return build(n + 1); for (i = 1; i <= n; i++) r = r \"ab\" \"cd\"; return r } BEGIN { s = build(20) } END { print length(s) }", "80\n", 1)?;
assert_balanced_output("{ s = s $1 \"\\n\" } END { printf \"%s\", s }", "alpha\nbeta\ngamma\n", "alpha\nbeta\ngamma\n");
// Alias preservation and strnum clearing on multi-operand append (split across rules so LdG reaches Pass 8).
assert_balanced_output("{ s = $1; t = s } END { s = s \"\" \"\"; print (t == 1), (s == 1), s, t }", "01\n", "1 0 01 01\n");
assert_balanced_output("BEGIN { s = \"a\" \"b\"; t = s } END { s = s \"-\" \"c\"; print s, t }", "", "ab-c ab\n");
// Self-append and self-assignment inside RHS (global).
assert_balanced_output("BEGIN { s1 = \"x\" \"y\"; s2 = \"p\" \"q\"; s3 = \"m\" \"n\"; s4 = \"u\" \"v\"; s5 = \"h\" \"i\" } END { s1 = s1 s1; s2 = s2 \":\" s2; s3 = s3 (s3 = \"z\"); s4 = s4 \"-\" (s4 = \"w\"); s5 = s5 (t = s5) \"!\"; print s1, s2, s3, s4, s5, t }", "", "xyxy pq:pq mnz uv-w hihi! hi\n");
assert_balanced_output("BEGIN { s = \"a\" \"b\" } END { s = s (s = s \"c\") \"d\"; print s }", "", "ababcd\n");
// Function calls (inlined and non-inlined) reading/mutating s or exiting to END.
assert_balanced_output("function peek() { return \"[\" s1 \"]\" } function bump(k) { if (k < 0) return bump(k + 1); s = s \"!\"; return s } BEGIN { s1 = \"a\" \"b\"; s = \"c\" \"d\" } END { s1 = s1 \"-\" peek(); s = s \"-\" bump(0); print s1, s }", "", "ab-[ab] cd-cd!\n");
assert_balanced_output("function bail(k) { if (k < 0) return bail(k + 1); exit 0 } BEGIN { s = \"keep\" \"me\" } { s = s \"-\" bail(0) } END { print s }", "1\n", "keepme\n");
// length(s), sub(..., s), and getline s inside RHS.
assert_balanced_output("BEGIN { s1 = \"ab\" \"cd\"; s2 = \"ab\" \"ca\" } END { s1 = s1 \":\" length(s1); s2 = s2 \":\" sub(/a/, \"X\", s2); print s1, s2 }", "", "abcd:4 abca:1\n");
assert_balanced_output("BEGIN { s = \"old\" \"1\" } { s = s \":\" (getline s); print s }", "x\nnew\n", "old1:1\n");
// CONVFMT interaction when LHS or RHS is numeric.
assert_balanced_output("BEGIN { s = 1.25; t = 1.25; CONVFMT = \"%.1f\" } END { s = s \":\" 3.75; t = t \":\" (CONVFMT = \"%.3f\") \":\" 2.5; print s, t }", "", "1.2:3.8 1.2:%.3f:2.500\n");
// Inlined and non-inlined local appends, including self-append and alias.
assert_balanced_output("function join_in(n,  i, r) { for (i = 1; i <= n; i++) r = r a[i]; return r } function join_sep(arr, n, sep,  i, r) { r = arr[1]; for (i = 2; i <= n; i++) r = r sep arr[i]; return r } function join_rec(n, sep,  i, r) { if (n < 0) return join_rec(n + 1, sep); for (i = 1; i <= n; i++) r = r sep a[i]; return r } function self_in(x,  i, r, t) { r = x \"1\"; t = r; while (i < 1) { r = r \":\" r; i = 1 } return r \"/\" t } function self_rec(n, x,  i, r) { if (n < 0) return self_rec(n + 1, x); r = x \"1\"; for (i = 0; i < 1; i++) r = r \":\" length(r) \":\" r; return r } { a[NR] = $1 } END { print join_in(NR), join_sep(a, NR, \",\"), join_rec(NR, \"-\"), self_in(\"k\"), self_rec(0, \"k\") }", "10\n20\n30\n", "102030 10,20,30 -10-20-30 k1:k1/k1 k1:2:k1\n");
// Trapping RHS after a moved load aborts cleanly, skips END, and keeps StrPool balanced.
let (c13, o13, e13) = vt_run_balanced("{ s = s \":\" (1 / $1) } END { print \"END:\", s }", "1\n0\n", false, false);
assert!(c13 == 2 && o13 == "" && matches!(e13, Some(_)));
Ok(())
});
}

#[test]
fn vm_single_byte_fs_field_stream_empty_vs_missing_fields_and_fs_switch() {
rt::testing::check(|| {
assert!(matches!(vm_field_sep(FsSnap::DefaultSpace), Some(FieldSep::DefaultSpace)));
assert!(matches!(vm_field_sep(FsSnap::SingleByte(b'\t')), Some(FieldSep::Byte(b'\t'))));
assert!(matches!(vm_field_sep(FsSnap::SingleByte(b',')), Some(FieldSep::Byte(b','))));
assert!(matches!(vm_field_sep(FsSnap::SingleByte(0)), Some(FieldSep::Byte(0))));
assert!(matches!(vm_field_sep(FsSnap::SingleByte(b' ')), None));
assert!(matches!(vm_field_sep(FsSnap::SingleByte(b'\n')), None));
assert!(matches!(vm_field_sep(FsSnap::SingleByte(0x80)), None));
assert!(matches!(vm_field_sep(FsSnap::EmptyChars), None));
assert!(matches!(vm_field_sep(FsSnap::ParagraphByte(b',')), None));
// 62 'a' bytes + ',' puts the trailing separator at index 62 and '\n' at index 63 (nl_off == 63).
let pad62 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
let pad70 = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
// Row 1 clears fs_dirty; following rows hit both fast (<64B, >=64B left) and slow paths.
// $2 == 0 matches numeric 0 and missing $2 (k > NF, incl. empty line), NOT present empty "".
let csv = rt::text(&[&"x,1\n,5\n5,\n1,,3\n,\n\n9,0\n8, 0 \n7,00\n6,abc\nonly\n", &pad62, &",\n", &pad70, &",\n", &pad70, &"\ntail,\nend\n"]);
assert_command_output(&[Str::lit("-F"), Str::lit(","), Str::lit("$2 == 0 { c++ } END { print c, NR, FNR }")], &csv, "7 16 16\n");
// $1 == 0 matches only the empty line (NF == 0), never leading-empty ",5" or ",".
assert_command_output(&[Str::lit("-F"), Str::lit(","), Str::lit("$1 == 0 { c++ } END { print c }")], &csv, "1\n");
// Sum, guarded sum, group-add, group-count, print 2/3 with TSV, strnums, and no trailing newline.
let tsv = rt::text(&[&"k\t1\t0\nk\t 2 \t0\nm\t003\t\n\t4\t\nm\t\t5\nk\t1.5\t0\n", &pad70, &"\t10\t0\nm\t6\t0"]);
assert_command_output(&[Str::lit("-F"), Str::lit("\t"), Str::lit("{ s += $2 } END { print s, NR }")], &tsv, "27.5 8\n");
assert_command_output(&[Str::lit("-F"), Str::lit("\t"), Str::lit("$3 == 0 { s += $2 } END { print s }")], &tsv, "20.5\n");
assert_command_output(&[Str::lit("-F"), Str::lit("\t"), Str::lit("{ a[$1] += $2 } END { print a[\"k\"], a[\"m\"], a[\"\"] }")], &tsv, "4.5 9 4\n");
assert_command_output(&[Str::lit("-F"), Str::lit("\t"), Str::lit("{ a[$1]++ } END { print a[\"k\"], a[\"m\"], a[\"\"] }")], &tsv, "3 3 1\n");
let p_in = rt::text(&[&"a,b,c\n,y,\n,,\n\n", &pad62, &",\nx,z\n"]);
assert_command_output(&[Str::lit("-F"), Str::lit(","), Str::lit("{ print $1, $2 }")], &p_in, &rt::text(&[&"a b\n y\n \n \n", &pad62, &" \nx z\n"]));
assert_command_output(&[Str::lit("-F"), Str::lit(","), Str::lit("{ print $1, $2, $3 }")], &p_in, &rt::text(&[&"a b c\n y \n  \n  \n", &pad62, &"  \nx z \n"]));
// Switching FS between files via ARGV re-evaluates vm.fs_snap and keeps NR/FNR exact.
assert_command_files_output(&[(Str::lit("/a.csv"), rt::text(&[&"1,10\n2,20\n3,30\n", &pad70, &",40\n"])), (Str::lit("/b.tsv"), rt::text(&[&"1\t5\n2\t6\n", &pad70, &"\t7\n"])), (Str::lit("/c.txt"), Str::lit("1   8\n2   9\n"))], &[Str::lit("{ s += $2 } END { print s, NR, FNR }"), Str::lit("FS=,"), Str::lit("/a.csv"), Str::lit("FS=\t"), Str::lit("/b.tsv"), Str::lit("FS= "), Str::lit("/c.txt")], "135 9 2\n")?;
Ok(())
});
}

#[test]
fn vm_utf_8_ascii_chunk_and_peephole_fast_paths_preserve_multibyte_and_invalid_bytes() {
rt::testing::check(|| {
// Build > 64 KiB input with ASCII chunks, 2/3/4-byte UTF-8 straddling 4 KiB and 64 KiB offsets,
// a byte-growing fold (U+023A -> U+2C65), and isolated invalid UTF-8 bytes.
let mut inp = Bytes::with_capacity(66_000);
let mut want_lo = Bytes::with_capacity(66_000);
let mut want_len: u64 = 0;
while inp.len() as u64 + 16 < 4_090 {
rt::push_bytes(&mut inp, "AbCdEfGhIjKlMnO\n".as_bytes());
rt::push_bytes(&mut want_lo, "abcdefghijklmno\n".as_bytes());
want_len += 15;
}
// Pad so 2-byte U+00C9 (0xc3 0x89) crosses offset 4096.
while inp.len() < 4_095 {
rt::push_byte(&mut inp, b'X');
rt::push_byte(&mut want_lo, b'x');
want_len += 1;
}
rt::push_bytes(&mut inp, &[0xc3, 0x89, 0xc8, 0xba, 0xff, 0xc3, b'\n']);
rt::push_bytes(&mut want_lo, &[0xc3, 0xa9, 0xe2, 0xb1, 0xa5, 0xff, 0xc3, b'\n']);
want_len += 4;
while inp.len() as u64 + 16 < 65_530 {
rt::push_bytes(&mut inp, "ZyXwVuTsRqPoNmL\n".as_bytes());
rt::push_bytes(&mut want_lo, "zyxwvutsrqponml\n".as_bytes());
want_len += 15;
}
// Pad so 4-byte U+1F600 crosses offset 65536.
while inp.len() < 65_534 {
rt::push_byte(&mut inp, b'Q');
rt::push_byte(&mut want_lo, b'q');
want_len += 1;
}
rt::push_bytes(&mut inp, &[0xf0, 0x9f, 0x98, 0x80, b'Z', b'\n']);
rt::push_bytes(&mut want_lo, &[0xf0, 0x9f, 0x98, 0x80, b'z', b'\n']);
want_len += 2;
rt::push_bytes(&mut inp, "TAIL\n".as_bytes());
rt::push_bytes(&mut want_lo, "tail\n".as_bytes());
want_len += 4;
// Check raw stdout bytes for tolower under unset locale (Encoding.Utf8).
let (rc_lo, out_lo) = {
let _layer_112 = rt::sys::MemFs::provide();
let _layer_113 = rt::sys::stdio::Capture::provide();
let _layer_114 = rt::sys::env::Test::provide();
let _layer_115 = rt::sys::clock::Fixed::provide();
let _layer_116 = rt::sys::process::Test::provide();
let _layer_117 = rt::sys::random::Fixed::provide();

rt::sys::stdio::Capture::feed(&inp);
let rc = exec_raw_args(b"bawk2", &vec![vt_bytes("{ print tolower($0) }")]);
(rc, rt::sys::stdio::Capture::stdout_bytes())
};
assert!(rc_lo == 0 && &out_lo == &want_lo);
assert_encoded_output("{ s += length($0) } END { print s }", &inp, Encoding::Utf8, &rt::text(&[&want_len, &"\n"]));
// Non-integer accumulator fallback and toupper with non-newline ASCII RS/ORS.
assert_encoded_output("BEGIN { s = 0.5 } { s += length($0) } END { print s }", "ab\ncd\n\u{00e9}f\n".as_bytes(), Encoding::Utf8, "6.5\n");
assert_encoded_output("BEGIN { RS = \"|\"; ORS = \"|\" } { print toupper($0) }", "ab|cd|\u{00e9}x|yz|".as_bytes(), Encoding::Utf8, "AB|CD|\u{00c9}X|YZ|");
// Peepholes under Encoding.Utf8: counted-for tolower with mid-line multibyte, substr+length, index, length($2), dyn case.
assert_balanced_output("{ for (i = 1; i <= NF; i++) a[tolower($i)]++ } END { print a[\"hi\"], a[\"\u{00e9}\"], a[\"ok\"] }", "HI \u{00c9} OK\nhi \u{00e9} ok\n", "2 2 2\n");
assert_balanced_output("{ s += length(substr($0, 2, 3)) } END { print s }", "abcdef\na\u{00e9}\u{00e9}b\nxy\n", "7\n");
assert_balanced_output("{ p = index($0, \"b\"); print p }", "ab\n\u{00e9}b\nzz\n", "2\n2\n0\n");
assert_balanced_output("{ s += length($2) } END { print s }", "x abc\ny \u{00e9}z\nz\n", "5\n");
assert_balanced_output("BEGIN { s = \"Ab\" \"Cd\"; s = tolower(s); u = \"\u{00c9}\" \"Z\"; u = tolower(u); print s, u }", "", "abcd \u{00e9}z\n");
Ok(())
});
}

#[test]
fn vm_dynamic_regex_zero_copy_match_and_1_slot_regexcache() {
rt::testing::check(|| {
let mut cache = RegexCache::new();
assert!(matches!(cache.last_idx, None));
let h1 = cache.get_or_compile(b"foo", Encoding::Utf8, false, false)?;
assert!(cache.last_idx == Some(h1.id));
let h2 = cache.get_or_compile(b"foo", Encoding::Single, false, false)?;
assert!(h2 != h1 && cache.last_idx == Some(h2.id));
let h3 = cache.get_or_compile(b"foo", Encoding::Utf8, true, false)?;
let h4 = cache.get_or_compile(b"foo", Encoding::Utf8, false, true)?;
assert!(h3 != h1 && h4 != h1 && cache.last_idx == Some(h4.id));
assert!(cache.get_or_compile(b"foo", Encoding::Utf8, false, false)? == h1);
assert!(cache.last_idx == Some(h1.id));
assert!(cache.get_or_compile(b"foo", Encoding::Utf8, false, false)? == h1);
assert_balanced_output("BEGIN { p = \"ER\"; p = p \"R\" } { r1 = ($0 ~ p); r2 = ($0 !~ p); r3 = ($0 ~ u); r4 = ($0 ~ \"\"); if (NR == 2) p = tolower(p); if (NR == 3) p = \"^z\"; print r1, r2, r3, r4 }", "aERRb\nERR\nerr\nz9\n", "1 0 1 1\n1 0 1 1\n1 0 1 1\n1 0 1 1\n");
// Strnum pattern keeps raw bytes ("01"), numeric pattern honors CONVFMT, field pattern and dirty $0 work.
assert_balanced_output("{ p = $1; print (\"1\" ~ p), (\"01\" ~ p), ($2 ~ $1); $1 = \"hi\"; print ($0 ~ \"^hi \") } END { CONVFMT = \"%.2f\"; n = 1.5; print (\"1.50\" ~ n), (\"1.5\" ~ n) }", "01 x01y\n", "0 1 1\n1\n1 0\n");
let (c3, _, e3) = vt_run_balanced("BEGIN { p = \"[\" } { print ($0 ~ p) }", "a\n", false, false);
assert!(c3 == 2 && matches!(e3, Some(_)));
Ok(())
});
}

pub(crate) fn vt_main_only_k(src: &str, enc: Encoding) -> u32 {
let ast: ProgramAst = match parse_program_safe(vt_bytes(src), false, enc, false) { Ok(v) => v, Err(ParseError { .. }) => {
assert!(false);
return u32::MAX;
}, };
let mut re_cache: RegexCache = RegexCache::new();
let prog: CompiledProg = match compile_and_optimize(ast, &mut re_cache, &CompileOpts { safe_mode: false, posix_mode: false, enc, cli_vars: Vec::new() }) { Ok(v) => v, Err(CompileError { .. }) => {
assert!(false);
return u32::MAX;
}, };
match prog.main_rule {
Some(mr) => {
let (_, only_k) = vm_analyze_main_fields(&prog.code, mr.entry_pc as u64, mr.end_pc as u64);
only_k
},
None => {
assert!(false);
u32::MAX
},
}
}

#[test]
fn vm_backward_jumps_disable_uncached_only_k_field_lookup() {
rt::testing::check(|| {
// Straight-line and forward-only branches keep the direct single-field lookup.
assert_eq!(vt_main_only_k("{ s += length($2) } END { print s }", Encoding::Utf8), 2);
assert_eq!(vt_main_only_k("{ if (NR > 0) s += length($2) } END { print s }", Encoding::Utf8), 2);
// Any backward jump disables only_k so lazy splitting caches $2 once per record.
assert_eq!(vt_main_only_k("{ n = length($0); while (n > 0) { s += length($2); n-- } } END { print s }", Encoding::Utf8), 0);
assert_eq!(vt_main_only_k("{ n = length($0); while (n > 0) { s += length($2); n-- } } END { print s }", Encoding::Single), 0);
assert_eq!(vt_main_only_k("{ n = 2; do { s += length($2); n-- } while (n > 0) } END { print s }", Encoding::Utf8), 0);
assert_eq!(vt_main_only_k("{ for (i = 0; i < 3; i++) s += length($2) } END { print s }", Encoding::Utf8), 0);
assert_eq!(vt_main_only_k("{ for (k in a) s += length($2) } END { print s }", Encoding::Utf8), 0);
// Verify a batched UTF-8 loop over a long record splits and caches $2 in rec.fields.
let mut inp = Bytes::with_capacity(2_100);
rt::push_bytes(&mut inp, "a,x\n".as_bytes());
for _ in 0u64..2_048 {
rt::push_byte(&mut inp, b'a');
}
rt::push_bytes(&mut inp, ",x\n".as_bytes());
let src = "BEGIN { FS = \",\" } { n = length($0); while (n > 0) { s += length($2); n-- } } END { print s, length($0) }";
let (rc, out, cached_fields) = {
let _layer_120 = rt::sys::MemFs::provide();
let _layer_121 = rt::sys::stdio::Capture::provide();
let _layer_122 = rt::sys::env::Test::provide();
let _layer_123 = rt::sys::clock::Fixed::provide();
let _layer_124 = rt::sys::process::Test::provide();

rt::sys::stdio::Capture::feed(&inp);
let ast = parse_program_safe(vt_bytes(src), false, Encoding::Utf8, false)?;
let mut re_cache = RegexCache::new();
let prog = compile_and_optimize(ast, &mut re_cache, &CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Utf8, cli_vars: Vec::new() })?;
let mut vm = Vm::new(prog, re_cache, Encoding::Utf8, false, false, vt_sip());
let res: Result<u8, RuntimeError> = match 'try_119: {
match vm.init_cli_args(b"bawk2", Vec::new()) { Ok(v) => v, Err(e) => break 'try_119 Err(e) };
let code = match vm.run() { Ok(v) => v, Err(e) => break 'try_119 Err(e) };
match vm_verify_str_pool_balanced(&vm) { Ok(v) => v, Err(e) => break 'try_119 Err(e) };
Ok(Ok(code))
} { Ok(v) => v, Err(e) => Err(e), };
let nf_cached = vm.rec.fields.len() as u64;
vm_release_all_strings(&mut vm);
vm.close();
(res?, rt::text::from_utf8_lossy(&rt::sys::stdio::Capture::stdout_bytes()), nf_cached)
};
assert!(rc == 0 && out == "2053 2050\n" && cached_fields == 2);
// Multibyte $2 inside the same loop preserves UTF-8 character length.
assert_encoded_output("BEGIN { FS = \",\" } { n = 3; while (n > 0) { s += length($2); n-- } } END { print s }", "aaa,\u{00e9}x\nbbb,\u{00e9}\u{00e9}z\n".as_bytes(), Encoding::Utf8, "15\n");
Ok(())
});
}

#[test]
fn vm_filename_is_when_reading_stdin_without_a_file_operand() {
rt::testing::check(|| {
let cases = [(Str::lit("BEGIN { print \"[\" FILENAME \"]\" }"), Str::lit("hi\n"), Str::lit("[]\n")), (Str::lit("{ print FILENAME }"), Str::lit("hi\n"), Str::lit("-\n")), (Str::lit("END { print FILENAME }"), Str::lit("hi\n"), Str::lit("-\n")), (Str::lit("END { print FILENAME }"), Str::new(), Str::lit("-\n")), (Str::lit("BEGIN { getline; print FILENAME }"), Str::lit("hi\n"), Str::lit("-\n")), (Str::lit("BEGIN { getline; print FILENAME }"), Str::new(), Str::lit("-\n")), (Str::lit("BEGIN { FILENAME = \"old\" } { print FILENAME }"), Str::lit("hi\n"), Str::lit("-\n"))];
for (prog, inp, want) in cases.iter() {
for &posix in [false, true].iter() {
let (rc, out, err) = vt_run_balanced(prog, inp, posix, false);
assert!(rc == 0 && matches!(err, None) && out == *want);
}
}
assert_command_output(&[Str::lit("{ print FILENAME, x }"), Str::lit("x=1")], "hi\n", "- 1\n");
assert_command_output(&[Str::lit("{ print FILENAME }"), Str::lit("-")], "hi\n", "-\n");
assert_command_output(&[Str::lit("END { print FILENAME }"), Str::lit("-")], "", "-\n");
Ok(())
});
}

#[test]
fn vm_fs_preserves_numeric_strnum_and_uninit_tags_while_splitting_on_stringified_fs() {
rt::testing::check(|| {
let prog = r#"BEGIN {
        FS = 0; print (FS ? 1 : 0), (FS == 0), (FS == "0"), "[" (FS "") "]"
        FS = 0.0; print (FS ? 1 : 0)
        FS = -0.0; print (FS ? 1 : 0)
        FS = "0"; print (FS ? 1 : 0)
        FS = 0; FS = "0"; print (FS ? 1 : 0)
        FS = 0; FS = ""; print (FS ? 1 : 0)
        FS = 1; print (FS ? 1 : 0)
        FS = 0.5; CONVFMT = "%.2f"; print (FS ? 1 : 0), "[" FS "]", "[" (FS "") "]"
        FS = u; print (FS ? 1 : 0), (FS + 0 == 0), (FS == 0), (FS == ""), "[" FS "]"
    }"#;
let want = "0 1 1 [0]\n0\n0\n1\n1\n0\n1\n1 [0.50] [0.50]\n0 1 1 1 []\n";
for &posix in [false, true].iter() {
let (rc, out, err) = vt_run_balanced(prog, "", posix, false);
assert!(rc == 0 && matches!(err, None) && out == *want);
}
let split_cases = [(Str::from(r"BEGIN { FS = 0 } { print NF, $1, $2, (FS ? 1 : 0) }"), Str::lit("a0b\n"), Str::lit("2 a b 0\n")), (Str::from(r"BEGIN { FS = 1 } { print NF, $1, $2, (FS ? 1 : 0) }"), Str::lit("a1b\n"), Str::lit("2 a b 1\n")), (Str::from(r#"BEGIN { FS = 0.5; CONVFMT = "%.2f" } { print NF, $1, $2, "[" FS "]" }"#), Str::lit("a0.5b\n"), Str::lit("2 a b [0.50]\n")), (Str::from(r#"{ FS = $1; print (FS ? 1 : 0), (FS == 0), (FS == "0") }"#), Str::lit("0\n"), Str::lit("0 1 1\n"))];
for (sp, inp, sw) in split_cases.iter() {
assert_balanced_output(sp, inp, sw);
}
assert_command_output(&[Str::lit("-v"), Str::lit("FS=0"), Str::lit("BEGIN { print (FS ? 1 : 0), (FS == 0) }")], "", "0 1\n");
assert_command_output(&[Str::lit("-F"), Str::lit("0"), Str::lit("BEGIN { print (FS ? 1 : 0), (FS == 0) }")], "", "1 1\n");
assert_command_output(&[Str::lit("-v"), Str::lit("FS=0"), Str::lit("-F"), Str::lit("0"), Str::lit("BEGIN { print (FS ? 1 : 0) }")], "", "1\n");
assert_command_output(&[Str::lit("-F"), Str::lit("0"), Str::lit("-v"), Str::lit("FS=0"), Str::lit("BEGIN { print (FS ? 1 : 0) }")], "", "0\n");
Ok(())
});
}

#[test]
fn vm_all_8_string_specials_preserve_non_string_tags_and_runtime_bytes() {
rt::testing::check(|| {
let names = ["FS", "RS", "OFS", "ORS", "OFMT", "CONVFMT", "SUBSEP", "FILENAME"];
for &name in names.iter() {
let p1 = rt::text(&[&"BEGIN { ", &name, &" = 0; a = (", &name, &" ? 1 : 0); b = (", &name, &" == 0);"]);
let p2 = rt::text(&[&name, &" = \"0\"; c = (", &name, &" ? 1 : 0); printf \"%d %d %d\\n\", a, b, c }"]);
let (rc, out, err) = vt_run_balanced(&rt::text(&[&p1, &" ", &p2]), "", false, false);
assert!(rc == 0 && matches!(err, None) && out == "0 1 1\n");
}
let cases = [(Str::from(r#"BEGIN {
                SUBSEP = 0.5; CONVFMT = "%.2f"; a[1, 2] = 1
                for (k in a) print k; print (SUBSEP ? 1 : 0), "[" (SUBSEP "") "]"
            }"#), Str::new(), Str::lit("10.52\n1 [0.50]\n")), (Str::from(r"BEGIN { SUBSEP = 0; a[1, 2] = 1; for (k in a) print k; print (SUBSEP ? 1 : 0) }"), Str::new(), Str::lit("102\n0\n")), (Str::from(r#"BEGIN {
                CONVFMT = "\x0034"; SUBSEP = 0.5
                printf "%d %d %d\n", (SUBSEP == 0.5), (SUBSEP == 0.25), (SUBSEP ? 1 : 0)
            }"#), Str::new(), Str::lit("1 0 1\n")), (Str::from(r"BEGIN { OFMT = 0; print (OFMT ? 1 : 0), 1.5 }"), Str::new(), Str::lit("0 0\n")), (Str::from(r#"BEGIN { CONVFMT = 0; print (CONVFMT ? 1 : 0), 1.5 "" }"#), Str::new(), Str::lit("0 0\n")), (Str::from(r#"BEGIN { CONVFMT = 0.5; print (CONVFMT ? 1 : 0), 1.5 "" }"#), Str::new(), Str::lit("1 0.5\n")), (Str::from(r#"BEGIN { RS = 0 } { printf "[%s]", $0 }"#), Str::lit("a0b"), Str::lit("[a][b]")), (Str::from(r#"BEGIN { OFS = 0; print "a", "b" }"#), Str::new(), Str::lit("a0b\n")), (Str::from(r#"BEGIN { ORS = 0; print "a"; print "b" }"#), Str::new(), Str::lit("a0b0")), (Str::from(r#"BEGIN { FILENAME = 0; printf "%d %s\n", (FILENAME ? 1 : 0), FILENAME }"#), Str::new(), Str::lit("0 0\n"))];
for (prog, inp, want) in cases.iter() {
for &posix in [false, true].iter() {
let (rc, out, err) = vt_run_balanced(prog, inp, posix, false);
assert!(rc == 0 && matches!(err, None) && out == *want);
}
}
Ok(())
});
}

#[test]
fn vm_cached_borrowed_utf_8_record_length_invalidates_on_mutation_getline_and_next_record() {
rt::testing::check(|| {
let mut src: Str = Str::lit("NR == 1 { s = \"\"; for (i = 1; i <= length($0); i++) s = s substr($0, i, 1) \":\"; ");
src.push_str("f = \"\"; for (i = 1; i <= length($1); i++) f = f substr($1, i, 1) \":\"; ");
src.push_str("print length, length($0), length(substr($0, 2, 3)), s, f; ");
src.push_str("$1 = \"\u{00e9}\u{4e2d}\"; print substr($1, 2, 1), substr($2, 2, 1), substr($0, 2, 1), length($0); ");
src.push_str("$0 = \"\u{03a9}z\"; print length, substr($0, 2, 1) }\n");
src.push_str("NR == 2 { s = \"\"; for (i = 1; i <= length($0); i++) s = s substr($0, i, 1) \":\"; ");
src.push_str("print length($0), substr($1, 2, 1), s }\n");
src.push_str("NR == 3 { a = length($0); r = getline; print a, r, substr($0, 3, 1), substr($1, 3, 1), length($0) }\n");
src.push_str("NR == 5 { a = length($0); r = (getline x); print a, r, x, length($0), substr($0, 3, 1) }\n");
src.push_str("NR == 7 { print substr($0, 2, 1), length($0) }\n");
let inp = "abc de\na\u{00e9}\u{4e2d} b\nhello\nx\u{00e9}yz\npqr\nnxt\na\u{00e9}\n";
let mut want: Str = Str::lit("6 6 3 a:b:c: :d:e: a:b:c:\n");
want.push_str("\u{4e2d} e \u{4e2d} 5\n2 z\n");
want.push_str("5 \u{00e9} a:\u{00e9}:\u{4e2d}: :b:\n");
want.push_str("5 1 y y 4\n3 1 nxt 3 r\n\u{00e9} 2\n");
let (rc, out, error) = vt_run_balanced_enc(&src, inp.as_bytes(), Encoding::Utf8, false, false);
assert!(rc == 0 && matches!(error, None) && out == want);
Ok(())
});
}
