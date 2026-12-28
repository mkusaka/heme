//! `apps/bawk2/vm_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_array::*;
#[allow(unused_imports)]
use crate::tests_compound_assign::*;
#[allow(unused_imports)]
use crate::tests_fmt::*;
#[allow(unused_imports)]
use crate::tests_num::*;
#[allow(unused_imports)]
use crate::tests_opt::*;
#[allow(unused_imports)]
use crate::tests_parser::*;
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
let _layer_16 = rt::sys::MemFs::provide();
let _layer_17 = rt::sys::stdio::Capture::provide();
let _layer_18 = rt::sys::env::Test::provide();
let _layer_19 = rt::sys::clock::Fixed::provide();
let _layer_20 = rt::sys::process::Test::provide();

rt::sys::stdio::Capture::feed(stdin_data);
let ast: ProgramAst = match parse_program_safe(vt_bytes(src), posix_mode, enc, safe_mode) { Ok(v) => v, Err(ParseError { msg, .. }) => return (2, Str::new(), Some(msg)), };
let mut re_cache: RegexCache = RegexCache::new();
let prog: CompiledProg = match compile_and_optimize(ast, &mut re_cache, &CompileOpts { safe_mode, posix_mode, enc, cli_vars: Vec::new() }) { Ok(v) => v, Err(CompileError { msg, .. }) => return (2, Str::new(), Some(msg)), };
let mut vm: Vm = Vm::new(prog, re_cache, enc, posix_mode, safe_mode, vt_sip());
let res: Result<u8, RuntimeError> = match 'try_13: {
match vm.init_cli_args(b"bawk2", Vec::new()) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(Ok(match vm.run() { Ok(v) => v, Err(e) => break 'try_13 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
let bal_ok1 = match 'try_14: {
match vm_verify_str_pool_balanced(&vm) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
let iters_empty: bool = vm.iters.is_empty();
let frames_empty: bool = vm.frames.is_empty();
vm_release_all_strings(&mut vm);
let zeros: Vec<u32> = vec![0; vm.str_pool.refs.len()];
let bal_ok2: bool = match 'try_15: {
match assert_str_pool_balanced(&vm.str_pool, &zeros, false) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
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
let _layer_22 = rt::sys::MemFs::provide();
let _layer_23 = rt::sys::stdio::Capture::provide();
let _layer_24 = rt::sys::env::Test::provide();
let _layer_25 = rt::sys::clock::Fixed::provide();
let _layer_26 = rt::sys::process::Test::provide();
let _layer_27 = rt::sys::random::Fixed::provide();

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

#[test]
fn vm_arithmetic_rhs_assignment_out_of_range_fields_and_0_0() {
rt::testing::check(|| {
let (c1, o1, e1) = vt_run_balanced("BEGIN { print 1 + 2 * 3, \"hi\" }", "", false, false);
assert!(c1 == 0 && o1 == "7 hi\n" && matches!(e1, None));
let (c2, o2, _) = vt_run_balanced("BEGIN { a == b = 1; print a, b }", "", false, false);
assert!(c2 == 0 && o2 == " 1\n");
let (c3, o3, _) = vt_run_balanced("{ print ($9 == 0), ($9 == \"\") }", "a b\n", false, false);
assert!(c3 == 0 && o3 == "1 1\n");
let (c4, o4, _) = vt_run_balanced("BEGIN { print 2 ^ 10, -0.0 + 0, 7 % 3, int(-2.9) }", "", false, false);
assert!(c4 == 0 && o4 == "1024 0 1 -2\n");
Ok(())
});
}

#[test]
fn vm_numloopplan_i64_fast_path_exact_0_0_overflow_deopt_and_f64_division_loop() {
rt::testing::check(|| {
let (c1, o1, _) = vt_run_balanced("BEGIN { s = 0; for (i = 1; i <= 1000; i++) s += i * (-3); print s }", "", false, false);
assert!(c1 == 0 && o1 == "-1501500\n");
// Deopt on 0 * (-3) -> -0.0
let (c2, o2, _) = vt_run_balanced("BEGIN { s = 0; for (i = 0; i <= 10; i++) { x = i * (-3); if (i == 0) printf \"%.1f \", x; s += x } print s }", "", false, false);
assert!(c2 == 0 && o2 == "-0.0 -165\n");
// Deopt on i53 overflow: IEEE-754 2^53 + 1 rounds to even (2^53), while + 2 advances cleanly.
let (c3, o3, _) = vt_run_balanced("BEGIN { s = 9007199254740990; for (i = 1; i <= 4; i++) s += 1; printf \"%.0f\\n\", s }", "", false, false);
assert!(c3 == 0 && o3 == "9007199254740992\n");
let (c3b, o3b, _) = vt_run_balanced("BEGIN { s = 9007199254740990; for (i = 1; i <= 4; i++) s += 2; printf \"%.0f\\n\", s }", "", false, false);
assert!(c3b == 0 && o3b == "9007199254740998\n");
// f64 mode loop with division
let (c4, o4, _) = vt_run_balanced("BEGIN { s = 0; for (i = 1; i <= 4; i++) s += 1 / i; printf \"%.4f\\n\", s }", "", false, false);
assert!(c4 == 0 && o4 == "2.0833\n");
Ok(())
});
}

#[test]
fn vm_fields_nf_mutations_regex_fs_range_rules_and_0_rebuild() {
rt::testing::check(|| {
let (c1, o1, _) = vt_run_balanced("{ $2 = \"X\"; print $0 \"|\" NF }", "a   b   c\n", false, false);
assert!(c1 == 0 && o1 == "a X c|3\n");
let (c2, o2, _) = vt_run_balanced("{ NF = 2; print $0; NF = 4; $4 = \"z\"; print $0 }", "a b c d\n", false, false);
assert!(c2 == 0 && o2 == "a b\na b  z\n");
let (c3, o3, _) = vt_run_balanced("BEGIN { FS = \"[,;]+\"; OFS = \"-\" } { $2 = \"MID\"; print $0, NF }", "a,,b;c\n", false, false);
assert!(c3 == 0 && o3 == "a-MID-c-3\n");
let (c4, o4, _) = vt_run_balanced("/start/,/end/ { print NR \":\" $0 }", "0\nstart\n1\nend\n2\nstart end\n3\n", false, false);
assert!(c4 == 0 && o4 == "2:start\n3:1\n4:end\n6:start end\n");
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
let (c3, o3, _) = vt_run_balanced("END { print NR }", "a\nb\nc\n", false, false);
assert!(c3 == 0 && o3 == "3\n");
let (c4, o4, _) = vt_run_balanced("function skip(x) { if (x == 2) next } { skip(NR); print NR }", "a\nb\nc\n", false, false);
assert!(c4 == 0 && o4 == "1\n3\n");
let (c5, _, e5) = vt_run_balanced("function f() { next } BEGIN { f() }", "", false, false);
assert!(c5 == 2 && matches!(e5, Some(_)));
Ok(())
});
}

#[test]
fn vm_functions_recursion_lazy_scalar_array_resolution_and_for_in_cleanup() {
rt::testing::check(|| {
let (c1, o1, _) = vt_run_balanced("function fact(n) { return n <= 1 ? 1 : n * fact(n - 1) } BEGIN { print fact(10) }", "", false, false);
assert!(c1 == 0 && o1 == "3628800\n");
// Uncommitted local array passed to callee + length(u) without committing kind
let (c2, o2, _) = vt_run_balanced("function fill(a) { a[\"k\"] = 42 } function g(x) { fill(x); return x[\"k\"] } BEGIN { print length(u), g(); u[1] = 9; print length(u) }", "", false, false);
assert!(c2 == 0 && o2 == "0 42\n1\n");
// An array created in a callee reaches the caller's untyped local, directly, through
// intermediate calls, through recursion, and afresh for each activation.
for (src, want) in [(Str::lit("function f(a) { a[1] = 1 } function g(  b) { f(b); return length(b) } BEGIN { print g() }"), Str::lit("1\n")), (Str::lit("function f(a) { a[1] = 1 } function h(a) { f(a) } function g(  b) { h(b); return (1 in b) b[1] } BEGIN { print g() }"), Str::lit("11\n")), (Str::lit("function f(a) { split(\"x y z\", a) } function g(  b) { f(b); return length(b) } BEGIN { print g() }"), Str::lit("3\n")), (Str::lit("function f(a, n) { if (n) f(a, n - 1); else a[1] = 1 } function g(  b) { f(b, 5); return length(b) } BEGIN { print g() }"), Str::lit("1\n")), (Str::lit("function f(a) { a[length(a)] = 1 } function g(  b) { f(b); f(b); return length(b) } BEGIN { print g(), g() }"), Str::lit("2 2\n"))].iter() {
let (c, o, e) = vt_run_balanced(src, "", false, false);
assert!(c == 0 && o == *want && matches!(e, None));
}
// for-in with delete during iteration, break, and return
let (c3, o3, _) = vt_run_balanced("function pick(a,   k) { for (k in a) return k } BEGIN { split(\"x y z\", a); delete a[2]; s = 0; for (k in a) { s++; delete a[k] } print s, length(a) }", "", false, false);
assert!(c3 == 0 && o3 == "2 0\n");
// RuntimeError inside for-in inside recursion unwinds all iterators cleanly
let (c4, _, e4) = vt_run_balanced("function boom(a,   k) { for (k in a) { x = 1 / 0 } } BEGIN { a[1] = \"s\" \"t\"; a[2] = \"u\" \"v\"; boom(a) }", "", false, false);
assert!(c4 == 2 && matches!(e4, Some(_)));
Ok(())
});
}

#[test]
fn vm_builtins_string_concat_cow_split_sub_gsub_match_sprintf_and_utf_8() {
rt::testing::check(|| {
let (c1, o1, _) = vt_run_balanced("BEGIN { s = \"\"; for (i = 0; i < 1000; i++) s = s \"a\"; t = s; s = s \"b\"; print length(t), length(s) }", "", false, false);
assert!(c1 == 0 && o1 == "1000 1001\n");
let (c2, o2, _) = vt_run_balanced("BEGIN { n = split(\"65,beta,\", a, \",\"); printf \"%d:%c:%s:[%s]\\n\", n, a[1], a[2], a[3] }", "", false, false);
assert!(c2 == 0 && o2 == "3:A:beta:[]\n");
let (c3, o3, _) = vt_run_balanced("BEGIN { s = \"foo bar foo\"; c = gsub(/foo/, \"[&]\", s); print c, s }", "", false, false);
assert!(c3 == 0 && o3 == "2 [foo] bar [foo]\n");
let (c4, o4, _) = vt_run_balanced("BEGIN { r = match(\"abc123def\", /[0-9]+/); print r, RSTART, RLENGTH, index(\"hello\", \"ll\"), substr(\"abcdef\", 0, 2), tolower(\"Hi\"), toupper(\"Hi\") }", "", false, false);
assert!(c4 == 0 && o4 == "4 4 3 3 ab hi HI\n");
let (c5, o5, _) = vt_run_balanced("BEGIN { srand(42); a = rand(); srand(42); b = rand(); print (a == b), (a >= 0 && a < 1) }", "", false, false);
assert!(c5 == 0 && o5 == "1 1\n");
Ok(())
});
}

#[test]
fn vm_prefilter_chunk_skipping_preserves_nr_fnr_and_disables_on_rs_in_needle() {
rt::testing::check(|| {
let (c1, o1, _) = vt_run_balanced("/needle/ { print NR, $0 }", "one\ntwo\nneedle here\nfour\nanother needle\nsix\n", false, false);
assert!(c1 == 0 && o1 == "3 needle here\n5 another needle\n");
let (c2, o2, _) = vt_run_balanced("/foo/ || /bar/", "a\nbar\nc\nfoo\nd\n", false, false);
assert!(c2 == 0 && o2 == "bar\nfoo\n");
let (c3, o3, _) = vt_run_balanced("BEGIN { RS = \":\" } /a:b/ { print NR }", "x:a:b:y", false, false);
assert!(c3 == 0 && o3 == "");
Ok(())
});
}

#[test]
fn vm_cli_flags_f_v_e_argv_assignments_and_safe() {
rt::testing::check(|| {
let (c1, o1, _) = vt_cli(&[Str::lit("-F:"), Str::lit("-vx=10"), Str::lit("-v"), Str::lit("y=\\t"), Str::lit("BEGIN { print x, length(y) } { print $2 }")], "a:b:c\n");
assert!(c1 == 0 && o1 == "10 1\nb\n");
let (c2, o2, _) = vt_cli(&[Str::lit("-e"), Str::lit("BEGIN { a = 3 }"), Str::lit("-e"), Str::lit("BEGIN { print a * 7 }")], "");
assert!(c2 == 0 && o2 == "21\n");
let (c3, o3, _) = vt_cli(&[Str::lit("-safe"), Str::lit("BEGIN { print (int(system(\"id\"))) }")], "");
assert!(c3 == 2 && o3 == "");
let (c4, o4, _) = vt_cli(&[Str::lit("--"), Str::lit("BEGIN { print 99 }")], "");
assert!(c4 == 0 && o4 == "99\n");
Ok(())
});
}

#[test]
fn vm_file_redirection_and_getline_via_memfs() {
rt::testing::check(|| {
{
let _layer_29 = rt::sys::MemFs::provide();
let _layer_30 = rt::sys::stdio::Capture::provide();
let _layer_31 = rt::sys::env::Test::provide();
let _layer_32 = rt::sys::clock::Fixed::provide();
let _layer_33 = rt::sys::process::Test::provide();
let _layer_34 = rt::sys::random::Fixed::provide();

rt::sys::fs::write("/in.txt", &"r1\nr2\n".as_bytes().to_vec())?;
let raw: Vec<Bytes> = vec![vt_bytes("BEGIN { print \"hi\" > \"/o.txt\"; print \"lo\" >> \"/o.txt\"; close(\"/o.txt\"); while ((getline line < \"/o.txt\") > 0) print \"G:\" line; close(\"/o.txt\") } { print FILENAME \":\" FNR \":\" $0 }"), vt_bytes("x=5"), vt_bytes("/in.txt")];
let code: u8 = exec_raw_args(b"bawk2", &raw);
let out_v: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let out_s: Str = rt::text::from_utf8_lossy(&out_v);
assert_eq!(code, 0);
assert_eq!(&*out_s, "G:hi\nG:lo\n/in.txt:1:r1\n/in.txt:2:r2\n");
Ok(())
}
});
}

#[test]
fn vm_recursion_cap_for_in_delete_all_modified_str_field_compare_and_fake_process_pipes() {
rt::testing::check(|| {
let (c1, _, e1) = vt_run_balanced("function inf(n) { return inf(n + 1) } BEGIN { inf(0) }", "", false, false);
assert!(c1 == 2 && matches!(e1, Some(text_35) if text_35 == "function call nesting too deep"));
let (c1b, o1b, e1b) = vt_run_balanced("function f(n) { return n == 0 ? 0 : 1 + f(n - 1) } BEGIN { print f(50000) }", "", false, false);
assert!(c1b == 0 && o1b == "50000\n" && matches!(e1b, None));
// Stack-base u32 guard rejects overflow before narrowing or allocating.
let u32_max: u64 = u32::MAX as u64;
for &(base, add, ok) in [(0u64, 0u64, true), (u32_max, 0, true), (u32_max - 65_536, 65_536, true), (u32_max - 65_535, 65_536, false), (u32_max, 1, false), (u32_max + 1, 0, false), (0, u32_max + 1, false), (u64::MAX, 1, false), (1, u64::MAX, false)].iter() {
let err: Option<Str> = match 'try_37: {
match vm_check_call_u32(base, add) { Ok(v) => v, Err(e) => break 'try_37 Err(e) };
Ok(None)
} { Ok(v) => v, Err(RuntimeError { msg, .. }) => Some(msg), };
if ok {
assert!(matches!(err, None));
} else {
assert!(matches!(err, Some(text_38) if text_38 == "function call nesting too deep"));
}
}
// delete whole array mid-iteration terminates cleanly via clear_epoch
let (c2, o2, _) = vt_run_balanced("BEGIN { a[1]=1; a[2]=2; a[3]=3; c=0; for (k in a) { c++; delete a } print c, length(a) }", "", false, false);
assert!(c2 == 0 && o2 == "1 0\n");
// Modified field assigned a pure string compares as string, not numeric
let (c3, o3, _) = vt_run_balanced("{ $1 = \"10\"; print ($1 > 2), ($1 == 10) }", "10\n", false, false);
assert!(c3 == 0 && o3 == "0 1\n");
// sub on $0, $2, array element, and special variable
let (c4, o4, _) = vt_run_balanced("{ sub(/a/, \"A\"); sub(/b/, \"B\", $2); print $0 }", "ax by\n", false, false);
assert!(c4 == 0 && o4 == "Ax By\n");
// Under Process.Test (no native spawn token), output pipe fails cleanly and input pipe yields -1.
let (c5, _, e5) = vt_run_balanced("BEGIN { print \"x\" | \"cat\" }", "", false, false);
assert!(c5 == 2 && matches!(e5, Some(_)));
let (c6, o6, e6) = vt_run_balanced("BEGIN { print (\"echo hi\" | getline x) }", "", false, false);
assert!(c6 == 0 && matches!(e6, None) && o6 == "-1\n");
// getline EOF preserves $0, missing file yields -1
let (c7, o7, _) = vt_run_balanced("BEGIN { r1 = (getline x < \"/no-such-file\"); print r1 } { r2 = getline; print r2, $0 }", "only\n", false, false);
assert!(c7 == 0 && o7 == "-1\n0 only\n");
// nextfile across two MemFs files
{
let _layer_39 = rt::sys::MemFs::provide();
let _layer_40 = rt::sys::stdio::Capture::provide();
let _layer_41 = rt::sys::env::Test::provide();
let _layer_42 = rt::sys::clock::Fixed::provide();
let _layer_43 = rt::sys::process::Test::provide();
let _layer_44 = rt::sys::random::Fixed::provide();

rt::sys::fs::write("/f1", &"1a\n1b\n".as_bytes().to_vec())?;
rt::sys::fs::write("/f2", &"2a\n2b\n".as_bytes().to_vec())?;
let raw: Vec<Bytes> = vec![vt_bytes("function jump() { nextfile } { print $0; jump() }"), vt_bytes("/f1"), vt_bytes(""), vt_bytes("/f2")];
let code: u8 = exec_raw_args(b"bawk2", &raw);
let ov: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert!(code == 0 && rt::text::from_utf8_lossy(&ov) == "1a\n2a\n");
Ok(())
}
});
}

#[test]
fn vm_semantic_fixes_f_v_order_nf_nf_pow_split_getline_overflow_errmsg() {
rt::testing::check(|| {
// 1. p1_10_fs_flag_order: -F and -v apply in command-line order
let (c1, o1, _) = vt_cli(&[Str::lit("-v"), Str::lit("FS=:"), Str::lit("-F,"), Str::lit("{ print NF }")], "a,b,c:d\n");
assert!(c1 == 0 && o1 == "3\n");
let (c1b, o1b, _) = vt_cli(&[Str::lit("-F,"), Str::lit("-v"), Str::lit("FS=:"), Str::lit("{ print NF }")], "a,b,c:d\n");
assert!(c1b == 0 && o1b == "2\n");
// 2. t.NF: assigning NF = NF still rebuilds $0 with OFS
let (c2, o2, _) = vt_run_balanced("BEGIN { OFS = \"|\" } { NF = 2; print }", "a\tb\n", false, false);
assert!(c2 == 0 && o2 == "a|b\n");
// 3. t.addops: exact integer powers via ^, **, ^=, **=
let (c3, o3, _) = vt_run_balanced("BEGIN { n = 25; a = n ^ 2; b = n ** 2; m = n; m ^= 2; k = n; k **= 2; print (a == 625), (b == 625), (m == 625), (k == 625), 0 ^ 0, (-2) ^ 3 }", "", false, false);
assert!(c3 == 0 && o3 == "1 1 1 1 1 -8\n");
// 4. T.gawk splitwht: regex / / splits single space, string " " collapses whitespace
let (c4, o4, _) = vt_run_balanced("BEGIN { s = \"a   b\\t\\tc d\"; print split(s, a, \" \"), split(s, b, / /), split(\"a  b\", c, / /), split(\"a  b\", d, \" \") }", "", false, false);
assert!(c4 == 0 && o4 == "4 5 3 2\n");
// Preserved across function inlining
let (c4b, o4b, _) = vt_run_balanced("function sp(s, a) { return split(s, a, / /) } BEGIN { print sp(\"a  b\", x) }", "", false, false);
assert!(c4b == 0 && o4b == "3\n");
// 5. T.getline: getline < "-" reads from stdin and close("-") returns 0 then -1
let (c5, o5, _) = vt_run_balanced("BEGIN { while ((getline line < \"-\") > 0) print line; print close(\"-\"), close(\"-\") }", "r1\nr2\n", false, false);
assert!(c5 == 0 && o5 == "r1\nr2\n0 -1\n");
let (c5b, o5b, _) = vt_run_balanced("BEGIN { while (getline < \"-\") print; exit }", "x\ny\n", false, false);
assert!(c5b == 0 && o5b == "x\ny\n");
// 6. T.overflow wording + -safe wording + %z weird printf conversion + duplicate argument
let (c6, _, e6) = vt_run_balanced("{ print $40000000000000 }", "x\n", false, false);
assert_eq!(c6, 2);
match e6 {
Some(m) => { assert!(m.contains("out of range field")); },
None => { assert!(false); },
}
let (cs, _, es) = vt_cli(&[Str::lit("-safe"), Str::lit("BEGIN { system(\"true\") }")], "");
assert!(cs == 2 && es.contains("is unsafe"));
let (cz, _, ez) = vt_run_balanced("BEGIN { printf(\"%z\", \"foo\") }", "", false, false);
assert_eq!(cz, 2);
match ez {
Some(m) => { assert!(m.contains("weird printf conversion")); },
None => { assert!(false); },
}
let (cd, _, ed) = vt_run_balanced("function f(a, a) { return a }", "", false, false);
assert_eq!(cd, 2);
match ed {
Some(m) => { assert!(m.contains("duplicate argument")); },
None => { assert!(false); },
}
let (cu, _, eu) = vt_run_balanced("BEGIN { nope(1) }", "", false, false);
assert_eq!(cu, 2);
match eu {
Some(m) => { { assert!(m.contains("nope")); }; Ok(()) },
None => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn vm_numloopplan_tier_down_0_0_preservation_mandelbrot_and_multi_loop() {
rt::testing::check(|| {
// Observable -0.0 from MulI preserved via in-place i64 -> f64 tier-down
let (c1, o1, _) = vt_run_balanced("BEGIN { for (i = 0; i < 1; i++) s = i * (-3); printf \"%g\\n\", s }", "", false, false);
assert!(c1 == 0 && o1 == "-0\n");
// -0.0 entry preserved: -0.0 + (-0.0) == -0.0
let (c2, o2, _) = vt_run_balanced("BEGIN { s = -0.0; for (i = 0; i < 1; i++) s += i * (-3); printf \"%g\\n\", s }", "", false, false);
assert!(c2 == 0 && o2 == "-0\n");
// Unobservable -0.0 stays exact (+0.0 + (-0.0) == +0.0) in i64 mode
let (c3, o3, _) = vt_run_balanced("BEGIN { s = 0; for (i = 0; i < 10; i++) s += i * (-3); print s }", "", false, false);
assert!(c3 == 0 && o3 == "-135\n");
// i53 overflow on AddI and MulI tiers down cleanly in place
let (c4, o4, _) = vt_run_balanced("BEGIN { s = 9007199254740990; for (i = 0; i < 5; i++) s += 2; printf \"%.0f\\n\", s }", "", false, false);
assert!(c4 == 0 && o4 == "9007199254741000\n");
let (c5, o5, _) = vt_run_balanced("BEGIN { p = 1000000; for (i = 0; i < 4; i++) p = p * 10000; printf \"%.0f\\n\", p }", "", false, false);
assert!(c5 == 0 && o5 == "10000000000000000000000\n");
// Mandelbrot-style && loop executes cleanly and matches expected iteration counts + qualifies for NumLoopPlan
let mandel: Str = Str::lit("BEGIN { sum = 0; for (k = 0; k < 4; k++) { cr = -0.5 + k * 0.6; ci = 0.0; zr = 0.0; zi = 0.0; it = 0; while (it < 50 && zr * zr + zi * zi <= 4.0) { t = zr * zr - zi * zi + cr; zi = 2.0 * zr * zi + ci; zr = t; it++ } sum += it } print sum }");
let (cm, om, _) = vt_run_balanced(&mandel, "", false, false);
assert!(cm == 0 && om == "105\n");
let ast_m: ProgramAst = parse_program_safe(vt_bytes(&mandel), false, Encoding::Utf8, false)?;
let mut rc_m: RegexCache = RegexCache::new();
let prog_m: CompiledProg = compile_and_optimize(ast_m, &mut rc_m, &CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Utf8, cli_vars: Vec::new() })?;
assert_eq!(prog_m.num_loops.len() as u64, 1);
// Multiple innermost numeric loops in one function are both extracted
let two_loops: Str = Str::lit("BEGIN { a = 0; for (i = 0; i < 10; i++) a += i; b = 0; for (j = 0; j < 10; j++) b += j * 2; print a, b }");
let (ct, ot, _) = vt_run_balanced(&two_loops, "", false, false);
assert!(ct == 0 && ot == "45 90\n");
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
let (c1, o1, _) = vt_run_balanced("BEGIN { n1 = split(\"a,b\", arr, \",\"); keep = arr[1]; n2 = split(\"10,20,30,40\", arr, \",\"); n3 = split(\"x,y\", arr, \",\"); n4 = split(\"\", arr, \",\"); n5 = split(\"p:q,r\", arr, \",\"); n6 = split(arr[1], arr, \":\"); print n1, n2, n3, n4, n5, n6, keep, arr[1], arr[2], length(arr), (\"01\" in arr), (\"1\" in arr), (\"3\" in arr) }", "", false, false);
assert!(c1 == 0 && o1 == "2 4 2 0 2 2 a p q 2 0 1 0\n");
// delete invalidates split_keys cleanly before next split
let (c2, o2, _) = vt_run_balanced("BEGIN { split(\"u v w\", a); delete a[2]; print (\"2\" in a), length(a); split(\"1 2 3\", a); print (a[2] == 2), (a[2] == \"02\"), length(a) }", "", false, false);
assert!(c2 == 0 && o2 == "0 2\n1 0 3\n");
// a[k]++ / a[k]-- match a[k] += 1 / -= 1, self-keyed string value a["5"] = "5"; a["5"]++, and a[k] = k; delete a[k]
let (c3, o3, _) = vt_run_balanced("BEGIN { a[\"x\"]++; a[\"x\"]++; b[\"x\"] += 2; a[\"x\"]--; b[\"x\"] -= 1; k = \"5\"; k = k \"\"; a[k] = k; a[k]++; d[k] = k; delete d[k]; print a[\"x\"], b[\"x\"], a[k], length(d) }", "", false, false);
assert!(c3 == 0 && o3 == "1 1 6 0\n");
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
let (c4, o4, _) = vt_run_balanced("{ s += 1 } END { print s, NF, $0 }", &big_s, false, false);
assert!(c4 == 0 && o4 == "4000 2 row_3999 val_11997\n");
let (c5, o5, _) = vt_run_balanced("{ s += $1 } END { print s }", "10\n20\n30\n", false, false);
assert!(c5 == 0 && o5 == "60\n");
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
let (ce, oe, _) = vt_run_balanced("{ s += $1 } END { print s }", "", false, false);
assert!(ce == 0 && oe == "\n");
let (cb, ob, _) = vt_run_balanced("BEGIN { s = 0 } { s += $1 } END { print s }", "", false, false);
assert!(cb == 0 && ob == "0\n");
// -v and ARGV mutation exclude globals from g_f unboxing safely.
let (cv, ov, _) = vt_cli(&[Str::lit("-v"), Str::lit("s=hello"), Str::lit("END { print s }")], "");
assert!(cv == 0 && ov == "hello\n");
let (cv2, ov2, _) = vt_cli(&[Str::lit("-v"), Str::lit("s=42"), Str::lit("{ s += $1 } END { print s }")], "8\n");
assert!(cv2 == 0 && ov2 == "50\n");
let (ca, oa, _) = vt_cli(&[Str::lit("BEGIN { ARGV[1] = \"s=99\"; ARGC = 2 } { s += 0 } END { print s }")], "");
assert!(ca == 0 && oa == "99\n");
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
let (cc, oc, _) = vt_run_balanced("{ if ($1 < 5 && 10 > $2) c += 1 } END { print c + 0 }", "3 8\n5 8\n4 12\n2 9\n", false, false);
assert!(cc == 0 && oc == "2\n");
// Record-local promotion when unread outside main vs preserved when read in END.
let (cr1, or1, _) = vt_run_balanced("{ t = $1; u = $2; print u, t }", "alpha beta\ngamma delta\n", false, false);
assert!(cr1 == 0 && or1 == "beta alpha\ndelta gamma\n");
let (cr2, or2, _) = vt_run_balanced("{ t = $1 } END { print t }", "first\nlast\n", false, false);
assert!(cr2 == 0 && or2 == "last\n");
let (cr3, or3, _) = vt_run_balanced("{ s = 0; for (i = 1; i <= NF; i++) s += $i; print s }", "1 2 3 4\n", false, false);
assert!(cr3 == 0 && or3 == "10\n");
Ok(())
});
}

#[test]
fn vm_printf_recspan_c_strnum_dirty_0_sprintf_reuse_getline_sub_gsub_concat() {
rt::testing::check(|| {
// printf %c on RecSpan Strnum vs non-Strnum, canonical int, dirty $0, UTF-8 %5s.
let (cp, op, _) = vt_run_balanced("{ printf \"%c|%c|%05d|%.0d|%5s\\n\", $1, $2, $3, $4, $5 }", "65 65x 007 0 café\n", false, false);
assert!(cp == 0 && op == "A|6|00007|| café\n");
let (cd, od, _) = vt_run_balanced("{ $2 = \"Z\"; printf \"%s|%s\\n\", $1, $0 }", "a b c\n", false, false);
assert!(cd == 0 && od == "a|a Z c\n");
let (cs, os, _) = vt_run_balanced("{ r = sprintf(\"%s=%d\", $1, $2); print r }", "k 123\nm -0\n", false, false);
assert!(cs == 0 && os == "k=123\nm=0\n");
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
let (cg, og, _) = vt_run_balanced("NR == 1 { k = 0; while ((getline x) > 0) { k++; last = x } print k, $1, $0, last, (last == 7) }", &big_s, false, false);
assert!(cg == 0 && og == "4001 HEAD_KEY HEAD_KEY HEAD_VAL 007 1\n");
// getline x < "-" reads stdin.
let (cg2, og2, _) = vt_run_balanced("BEGIN { while ((getline x < \"-\") > 0) n += x; print n }", "10\n20\n", false, false);
assert!(cg2 == 0 && og2 == "30\n");
// getline x < file + close(file) invalidates last_in_idx cache.
{
let _layer_50 = rt::sys::MemFs::provide();
let _layer_51 = rt::sys::stdio::Capture::provide();
let _layer_52 = rt::sys::env::Test::provide();
let _layer_53 = rt::sys::clock::Fixed::provide();
let _layer_54 = rt::sys::process::Test::provide();
let _layer_55 = rt::sys::random::Fixed::provide();

rt::sys::fs::write("/gl_a.txt", &"one\ntwo\n".as_bytes().to_vec())?;
let raw: Vec<Bytes> = vec![vt_bytes("BEGIN { getline a < \"/gl_a.txt\"; getline b < \"/gl_a.txt\"; close(\"/gl_a.txt\"); getline c < \"/gl_a.txt\"; print a, b, c }")];
let rc_code: u8 = exec_raw_args(b"bawk2", &raw);
let out_v: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert!(rc_code == 0 && rt::text::from_utf8_lossy(&out_v) == "one two one\n");
}
// sub/gsub: miss, hit on $0, refs==1 SipHash invalidation, refs==2 alias isolation.
let (cu, ou, _) = vt_run_balanced("BEGIN { s = \"a\" \"xb\"; a[s] = 1; n = gsub(/x/, \"y\", s); print n, s, (s in a), (\"ayb\" in a); t = s; gsub(/y/, \"z\", s); print s, t }", "", false, false);
assert!(cu == 0 && ou == "1 ayb 0 0\nazb ayb\n");
let (cu2, ou2, _) = vt_run_balanced("{ n = gsub(/foo/, \"bar\"); print n, $0, NF }", "no hit here\nfoo and foo\n", false, false);
assert!(cu2 == 0 && ou2 == "0 no hit here 3\n2 bar and bar 3\n");
// ConcatAppend single-owner fast path: SipHash invalidation + Strnum clearing + alias isolation.
let (cc1, oc1, _) = vt_run_balanced("BEGIN { s = \"4\" \"2\"; a[s] = 1; s = s \"!\"; print s, (s in a); t = s; s = s \"?\"; print s, t }", "", false, false);
assert!(cc1 == 0 && oc1 == "42! 0\n42!? 42!\n");
// CmpV zero-copy RecSpan vs Str (both orders) + modified field + regex ByteSet FS.
let (cm, om, _) = vt_run_balanced("BEGIN { FS = \"[,;]+\" } { print ($1 == \"ok\"), (\"ok\" == $1), ($0 == \"ok,no\"), ($2 == \"no\"); $2 = \"yes\"; print ($2 == \"yes\") }", "ok,no\nok;;no\n", false, false);
assert!(cm == 0 && om == "1 1 1 1\n1\n1 1 0 1\n1\n");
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
let (c1a, o1a, _) = vt_run_balanced("/foo/ && NR == 1 { print }", "foo1\nfoo2\nbar\nfoo3\n", false, false);
assert!(c1a == 0 && o1a == "foo1\n");
let (c1b, o1b, _) = vt_run_balanced("NR == 1 && /foo/ { print }", "foo1\nfoo2\n", false, false);
assert!(c1b == 0 && o1b == "foo1\n");
let (c1c, o1c, _) = vt_run_balanced("/foo/ && /bar|baz/ { print }", "foo\nfoo bar\nfoo qux\nbaz foo\n", false, false);
assert!(c1c == 0 && o1c == "foo bar\nbaz foo\n");
let (c1d, o1d, _) = vt_run_balanced("/bar|baz/ && /foo/ { print }", "bar\nbar foo\nbaz\nfoo baz\n", false, false);
assert!(c1d == 0 && o1d == "bar foo\nfoo baz\n");
// promote_record_locals_func must block globals written by other functions or ARGV getline.
let (c2a, o2a, _) = vt_run_balanced("function f(n) { if (n > 0) f(n - 1); t = 2 } { t = 1; f(0); print t }", "x\ny\n", false, false);
assert!(c2a == 0 && o2a == "2\n2\n");
{
let _layer_56 = rt::sys::MemFs::provide();
let _layer_57 = rt::sys::stdio::Capture::provide();
let _layer_58 = rt::sys::env::Test::provide();
let _layer_59 = rt::sys::clock::Fixed::provide();
let _layer_60 = rt::sys::process::Test::provide();
let _layer_61 = rt::sys::random::Fixed::provide();

rt::sys::fs::write("/p2_f1.txt", &"a\n".as_bytes().to_vec())?;
rt::sys::fs::write("/p2_f2.txt", &"b\n".as_bytes().to_vec())?;
let raw: Vec<Bytes> = vec![vt_bytes("{ t = 1; getline; print t, $0 }"), vt_bytes("/p2_f1.txt"), vt_bytes("t=2"), vt_bytes("/p2_f2.txt")];
let rc2: u8 = exec_raw_args(b"bawk2", &raw);
let ov2: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert!(rc2 == 0 && rt::text::from_utf8_lossy(&ov2) == "2 b\n");
}
{
let _layer_62 = rt::sys::MemFs::provide();
let _layer_63 = rt::sys::stdio::Capture::provide();
let _layer_64 = rt::sys::env::Test::provide();
let _layer_65 = rt::sys::clock::Fixed::provide();
let _layer_66 = rt::sys::process::Test::provide();
let _layer_67 = rt::sys::random::Fixed::provide();

rt::sys::fs::write("/p2_g1.txt", &"a\n".as_bytes().to_vec())?;
rt::sys::fs::write("/p2_g2.txt", &"b\n".as_bytes().to_vec())?;
let raw: Vec<Bytes> = vec![vt_bytes("BEGIN { ARGV[2] = \"t=9\"; ARGV[3] = \"/p2_g2.txt\"; ARGC = 4 } { t = 1; getline v; print t, v }"), vt_bytes("/p2_g1.txt")];
let rc2b: u8 = exec_raw_args(b"bawk2", &raw);
let ov2b: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert!(rc2b == 0 && rt::text::from_utf8_lossy(&ov2b) == "9 b\n");
}
// Step 8b must not drop StL when local is read by sub/gsub or ArrLen.
let (c3a, o3a, _) = vt_run_balanced("function f(a, n,   s) { if (n > 0) return f(a, n - 1); s = sprintf(\"%s\", a); print s; return sub(/h/, \"H\", s) } BEGIN { print f(\"hello\", 0) }", "", false, false);
assert!(c3a == 0 && o3a == "hello\n1\n");
// NumLoopPlan preserves string locals, Uninit on 0-iter & untaken branch, and bool &&/||.
let (c4a, o4a, _) = vt_run_balanced("function f(a, n,   i, s) { if (n > 0) return f(a, n - 1); s = a; for (i = 0; i < 0; i++) s = 1; return s } BEGIN { print f(\"keep\", 0) }", "", false, false);
assert!(c4a == 0 && o4a == "keep\n");
let (c4b, o4b, _) = vt_run_balanced("BEGIN { n = 0; if (ARGC > 99) n = 1; for (i = 0; i < n; i++) x = 1; print \"<\" x \">\" }", "", false, false);
assert!(c4b == 0 && o4b == "<>\n");
let (c4c, o4c, _) = vt_run_balanced("BEGIN { n = 5; for (i = 0; i < n; i++) { if (i > 10) x = 1; if (i == 3) y = 7 } print \"<\" x \"> <\" y \">\" }", "", false, false);
assert!(c4c == 0 && o4c == "<> <7>\n");
let (c4d, o4d, _) = vt_run_balanced("BEGIN { a = 2; b = 3; for (i = 0; i < 1; i++) { z1 = (a && b); z2 = (a || b); z3 = (0 && b); z4 = (0 || 0) } print z1, z2, z3, z4 }", "", false, false);
assert!(c4d == 0 && o4d == "1 1 0 0\n");
// -v x=foo survives 0-iteration loop assigning x = 1.
let (c5a, o5a, _) = vt_cli(&[Str::lit("-v"), Str::lit("x=foo"), Str::lit("BEGIN { n = 0; if (ARGC > 99) n = 1; for (i = 0; i < n; i++) x = 1; print x }")], "");
assert!(c5a == 0 && o5a == "foo\n");
let (c5b, o5b, _) = vt_cli(&[Str::lit("BEGIN { n = 0; if (ARGC > 99) n = 1; getline x; for (i = 0; i < n; i++) x = 1; print x }")], "bar\n");
assert!(c5b == 0 && o5b == "bar\n");
// END retains last record when reading fields via CmpFieldNum (const & dynamic).
let (c6a, o6a, _) = vt_run_balanced("END { print ($1 == 42) }", "42\n", false, false);
assert!(c6a == 0 && o6a == "1\n");
let (c6b, o6b, _) = vt_run_balanced("END { k = 1; print ($k == 42) }", "42\n", false, false);
assert!(c6b == 0 && o6b == "1\n");
// for (a in a) fails cleanly at compile time.
let (c7, _, e7) = vt_run_balanced("function f(a) { for (a in a) print 1 } BEGIN { x[1] = 1; f(x) }", "", false, false);
assert!(c7 == 2 && matches!(e7, Some(_)));
// sub slow path (numeric replacement) preserves CONVFMT when rebuilding dirty $0.
let (c8a, o8a, _) = vt_run_balanced("BEGIN { $1 = 1.5; $2 = \"x\"; sub(/x/, 2); print \"<\" $0 \">\" }", "", false, false);
assert!(c8a == 0 && o8a == "<1.5 2>\n");
let (c8b, o8b, _) = vt_run_balanced("BEGIN { $1 = 1.5; $2 = \"x\"; sub(/z/, 2); print \"<\" $0 \">\" }", "", false, false);
assert!(c8b == 0 && o8b == "<1.5 x>\n");
let (c8c, o8c, _) = vt_run_balanced("BEGIN { $1 = 1.5; $2 = \"x\"; k = 0; sub(/x/, 2, $k); print \"<\" $0 \">\" }", "", false, false);
assert!(c8c == 0 && o8c == "<1.5 2>\n");
Ok(())
});
}

#[test]
fn vm_r2_numloopplan_writeback_def_init_stickiness_and_uninit_copy_regressions() {
rt::testing::check(|| {
// Writeback preserved when loop can execute more than once (FN_MAIN, outer loop, user fn).
let (cr1a, or1a, _) = vt_run_balanced("{ for (i = 0; i < 1; i++) y = ++x; print y }", "a\nb\n", false, false);
assert!(cr1a == 0 && or1a == "1\n2\n");
let (cr1b, or1b, _) = vt_run_balanced("BEGIN { for (k = 0; k < 2; k++) { for (i = 0; i < 1; i++) { if (k == 0) x = 1; else if (x == 0) i = -1 }; print k } }", "", false, false);
assert!(cr1b == 0 && or1b == "0\n1\n");
let (cr1c, or1c, er1c) = vt_run_balanced("{ for (i = 0; i < 1; i++) { x = x + 1; d = 1 / (x - 2) }; print \"ok\" }", "a\nb\n", false, false);
assert!(cr1c == 2 && or1c == "ok\n" && matches!(er1c, Some(_)));
let (cr1d, or1d, _) = vt_run_balanced("function bump(n) { if (n > 0) return bump(n - 1); for (i = 0; i < 1; i++) { x = x + 1; y = x + 0 }; return y } BEGIN { print bump(0), bump(0) }", "", false, false);
assert!(cr1d == 0 && or1d == "1 2\n");
// def_init disqualified whenever any active function can store possibly-Uninit into g.
let (cr2a, or2a, _) = vt_run_balanced("BEGIN { x = 1; x = u; for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\" }", "", false, false);
assert!(cr2a == 0 && or2a == "<>\n");
let (cr2b, or2b, _) = vt_run_balanced("BEGIN { x = 1; if (ARGC > 0) x = u; for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\" }", "", false, false);
assert!(cr2b == 0 && or2b == "<>\n");
let (cr2c, or2c, _) = vt_run_balanced("BEGIN { x = 1 } { for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\"; x = u }", "a\nb\n", false, false);
assert!(cr2c == 0 && or2c == "<1>\n<>\n");
let (cr2d, or2d, _) = vt_run_balanced("function empty(n) { if (n > 0) return empty(n - 1); return } BEGIN { x = 1; x = (ARGC > 0 ? empty(0) : 1); for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\" }", "", false, false);
assert!(cr2d == 0 && or2d == "<>\n");
// StG copying possibly-Uninit vreg inside loop preserves Uninit instead of 0.
let (cr3a, or3a, _) = vt_run_balanced("BEGIN { for (i = 0; i < 1; i++) { if (i == 10) q = 7; z = q } print \"<\" z \">\" }", "", false, false);
assert!(cr3a == 0 && or3a == "<>\n");
let (cr3b, or3b, _) = vt_run_balanced("BEGIN { if (ARGC > 99) x = 1; y = 5; for (i = 0; i < 1; i++) y = x; print \"<\" y \">\" }", "", false, false);
assert!(cr3b == 0 && or3b == "<>\n");
Ok(())
});
}

#[test]
fn vm_r4_exit_lbl_bypass_monotonic_pass5_movv_and_live_in_out_loop_reg_regressions() {
rt::testing::check(|| {
// External jumps to exit_lbl do not execute stale exit writebacks.
let (c1a, o1a, _) = vt_run_balanced("BEGIN { x = 7 } { if (NR == 2) do { t++; y = ++x } while (t < 1); print y }", "a\nb\n", false, false);
assert!(c1a == 0 && o1a == "\n8\n");
let (c1b, o1b, _) = vt_run_balanced("BEGIN { if (ARGC > 100) { x = 1; while (1) x = 2 } print \"<\" x \">\" }", "", false, false);
assert!(c1b == 0 && o1b == "<>\n");
let (c1c, o1c, _) = vt_run_balanced("BEGIN { x = 42; y = 7; if (ARGC > 100) while (1) x = 2; print x, y }", "", false, false);
assert!(c1c == 0 && o1c == "42 7\n");
// Ternary with AWK_TY_ANY then-arm retains string/uninit type across pass5.
let (c2a, o2a, _) = vt_run_balanced("BEGIN { x = (ARGC > 0 ? FS : 1); for (i = 0; i < 1; i++) r = !x; print r }", "", false, false);
assert!(c2a == 0 && o2a == "0\n");
let (c2b, o2b, _) = vt_run_balanced("BEGIN { a[1] = \"9\"; a[2] = \"10\"; x = (ARGC > 0 ? a[1] : 1); y = (ARGC > 0 ? a[2] : 1); for (i = 0; i < 1; i++) r = (x < y); print r }", "", false, false);
assert!(c2b == 0 && o2b == "0\n");
let (c2c, o2c, _) = vt_run_balanced("BEGIN { a[1] = \"abc\"; x = (ARGC ? a[1] : 1) } { for (i = 0; i < 1; i++) { y = x + 0; if (!x) x = 1 }; print y }", "a\nb\n", false, false);
assert!(c2c == 0 && o2c == "0\n0\n");
let (c2d, o2d, _) = vt_run_balanced("function none_v() { return } BEGIN { x = 1; x = (ARGC > 0 ? none_v() : 2); for (i = 0; i < 0; i++) x = 3; print \"<\" x \">\" }", "", false, false);
assert!(c2d == 0 && o2d == "<>\n");
// Inlined scalar param live-in and live-out of loop are preserved.
let (c3a, o3a, _) = vt_run_balanced("function f(a) { for (i = 0; i < 1; i++) { x = a + 1; a = 2 }; return x } BEGIN { if (ARGC) q = 7; print f(q) }", "", false, false);
assert!(c3a == 0 && o3a == "8\n");
let (c3b, o3b, _) = vt_run_balanced("function f(a) { for (i = 0; i < 1; i++) { x = a + 1; a = 2 }; return x } BEGIN { if (ARGC) q = 7; g = f(q) } { for (j = 0; j < 1; j++) { y = (g == 2); g++ }; print y }", "a\nb\n", false, false);
assert!(c3b == 0 && o3b == "0\n0\n");
let (c3c, o3c, _) = vt_run_balanced("function f(a) { for (i = 0; i < 1; i++) a = 2; return a } BEGIN { print f(7) }", "", false, false);
assert!(c3c == 0 && o3c == "2\n");
let (c3d, o3d, _) = vt_run_balanced("function f(a) { for (i = 0; i < 1; i++) a = a + 3; return a } BEGIN { print f(4) }", "", false, false);
assert!(c3d == 0 && o3d == "7\n");
Ok(())
});
}

#[test]
fn vm_invariants_concat_aliasing_gsub_escapes_zero_len_getline_rs_eof_split_alias_array_rebuild_delete_cmpv_utf8() {
rt::testing::check(|| {
// 1. Concat aliasing, self-concat, Strnum clearing on fused ConcatAppend + StG, and empty LHS.
let (c1, o1, _) = vt_run_balanced("BEGIN { s = \"\"; s = s \"ab\"; t = s; s = s \"cd\"; u = s s; print s, t, u }", "", false, false);
assert!(c1 == 0 && o1 == "abcd ab abcdabcd\n");
let (c1s, o1s, _) = vt_run_balanced("{ n = $1; was = (n == 1); n = n \"2\"; print was, n, (n == 12), (n == \"012\") }", "01\n", false, false);
assert!(c1s == 0 && o1s == "1 012 0 1\n");
let (c1b, o1b, _) = vt_run_balanced("{ x = $1; y = x; x = x \":\" $2; print x, y, $1 }", "01 2\n", false, false);
assert!(c1b == 0 && o1b == "01:2 01 01\n");
// 2. gsub &, \\&, \\\\, \\\\&, and zero-length matches (default and POSIX).
let (c2a, o2a, _) = vt_run_balanced("BEGIN { s = \"a1b2\"; n1 = gsub(/[0-9]/, \"[&]\", s); t = \"x\"; n2 = gsub(/x/, \"\\\\&\", t); u = \"ab\"; n3 = gsub(//, \"-\", u); v = \"aba\"; n4 = gsub(/a*/, \"X\", v); print n1, s, n2, t, n3, u, n4, v }", "", false, false);
assert!(c2a == 0 && o2a == "2 a[1]b[2] 1 & 3 -a-b- 2 XbX\n");
let (c2b, o2b, _) = vt_run_balanced("BEGIN { w = \"bb\"; n5 = gsub(/a*/, \"X\", w); print n5, w }", "", false, false);
assert!(c2b == 0 && o2b == "3 XbXbX\n");
let (c2p, o2p, _) = vt_run_balanced("BEGIN { s = \"x\"; gsub(/x/, \"\\\\\\\\\", s); t = \"x\"; gsub(/x/, \"\\\\&\", t); print s, t }", "", true, false);
assert!(c2p == 0 && o2p == "\\ &\n");
// 3. getline EOF (including missing trailing newline), custom single-byte RS, alias preservation across last-use drop.
let (c3, o3, _) = vt_run_balanced("BEGIN { RS = \";\"; saved = \"\"; while ((r = (getline line)) > 0) { if (saved == \"\") saved = line; out = out \"[\" line \"]\" } print r, saved, out }", "alpha;beta;gamma", false, false);
assert!(c3 == 0 && o3 == "0 alpha [alpha][beta][gamma]\n");
let (c3b, o3b, _) = vt_run_balanced("{ a = $0; r1 = (getline b); r2 = (getline c); print r1, r2, a, b, c }", "L1\nL2\n", false, false);
assert!(c3b == 0 && o3b == "1 0 L1 L2 \n");
// Stale v_reg reuse vs live alias inside loop with getline < file.
{
let _layer_68 = rt::sys::MemFs::provide();
let _layer_69 = rt::sys::stdio::Capture::provide();
let _layer_70 = rt::sys::env::Test::provide();
let _layer_71 = rt::sys::clock::Fixed::provide();
let _layer_72 = rt::sys::process::Test::provide();
let _layer_73 = rt::sys::random::Fixed::provide();

rt::sys::fs::write("/w3c_gl.txt", &"first\nsecond\nthird".as_bytes().to_vec())?;
let raw: Vec<Bytes> = vec![vt_bytes("BEGIN { f = \"/w3c_gl.txt\"; while ((getline ln < f) > 0) { tot += length(ln); if (tot == 5) keep = ln } r = (getline ln < f); close(f); print tot, keep, r }")];
let rc: u8 = exec_raw_args(b"bawk2", &raw);
let ov: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert!(rc == 0 && rt::text::from_utf8_lossy(&ov) == "16 first 0\n");
}
// 4. split self-alias (`split(a[1], a, "/")`) and length-change reuse safety.
let (c4, o4, _) = vt_run_balanced("BEGIN { n1 = split(\"p/q/r/s\", a, \"/\"); n2 = split(\"x/y/z\", a, \"/\"); a[1] = \"u/v/w\"; n3 = split(a[1], a, \"/\"); print n1, n2, n3, a[1], a[2], a[3] }", "", false, false);
assert!(c4 == 0 && o4 == "4 3 3 u v w\n");
// 5. AwkArray rebuild_table + hash_lo_pages + for-in delete across >100 entries + field hash cache invalidation.
let (c5, o5, _) = vt_run_balanced("BEGIN { for (i = 0; i < 150; i++) a[\"k\" i] = i; s = 0; for (k in a) { s += a[k]; delete a[k] } n = 0; for (k in a) n++; print s, n }", "", false, false);
assert!(c5 == 0 && o5 == "11175 0\n");
let (c5b, o5b, _) = vt_run_balanced("{ a[$1]++; $1 = \"mut\"; b[$1]++; print a[\"orig\"], b[\"mut\"], (\"mut\" in a) }", "orig\n", false, false);
assert!(c5b == 0 && o5b == "1 1 0\n");
// 6. pass8d CmpV unboxing with uninit numeric globals.
let (c6, o6, _) = vt_run_balanced("BEGIN { print (u == 0), (u == \"\"), (u < 1), (u == v); u = 5; v = 5; print (u == v), (u != 0), (u < 3) }", "", false, false);
assert!(c6 == 0 && o6 == "1 1 1 1\n1 1 0\n");
// 7. PrefilterPlan + NR/FNR + Guard-equivalent + UTF-8 tolower/toupper/index.
let (c7, o7, _) = vt_run_balanced("/alpha|beta/ { n++; last = NR } END { print n, last }", "zero\nalpha\nnope\nbeta\ntail\n", false, false);
assert!(c7 == 0 && o7 == "2 4\n");
let (c8, o8, _) = vt_run_balanced("{ s = tolower($0); t = toupper(\"cafe\"); print s, t, index(s, \"cafe\"), index(s, \"zzz\") }", "HELLO Cafe WORLD\n", false, false);
assert!(c8 == 0 && o8 == "hello cafe world CAFE 7 0\n");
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
let (c1, o1, _) = vt_run_balanced("/hit/ { print sub(/^3$/, \"9\", NR) }", "a\nb\nhit\n", false, false);
assert!(c1 == 0 && o1 == "1\n");
let (c1b, o1b, _) = vt_run_balanced("/hit/ { print sub(/^3$/, \"9\", NR), NR }", "a\nb\nhit\n", false, false);
assert!(c1b == 0 && o1b == "1 9\n");
let (c2, o2, _) = vt_run_balanced("/match/ { print sub(/5/, \"5\", NR) }", "a\nb\nc\nd\nmatch\n", false, false);
assert!(c2 == 0 && o2 == "1\n");
let (c3, o3, _) = vt_run_balanced("/hit/ { print gsub(/^3$/, \"9\", FNR) }", "a\nb\nhit\n", false, false);
assert!(c3 == 0 && o3 == "1\n");
let (c3b, o3b, _) = vt_run_balanced("/hit/ { print gsub(/^3$/, \"9\", FNR), FNR }", "a\nb\nhit\n", false, false);
assert!(c3b == 0 && o3b == "1 9\n");
let (c4, o4, _) = vt_run_balanced("/match/ { } END { print sub(/^3$/, \"9\", NR) }", "match\na\nb\n", false, false);
assert!(c4 == 0 && o4 == "1\n");
let (c5, o5, _) = vt_run_balanced("/match/ { } END { print sub(/^3$/, \"9\", NR) }", "a\nb\nc\n", false, false);
assert!(c5 == 0 && o5 == "1\n");
let (c6, o6, _) = vt_run_balanced("/match/ { } END { print gsub(/^3$/, \"9\", FNR) }", "a\nb\nc\n", false, false);
assert!(c6 == 0 && o6 == "1\n");
let (c7, o7, _) = vt_run_balanced("function h(n) { if (n > 0) return h(n - 1); return sub(/^3$/, \"9\", NR) } /hit/ { print h(0) }", "a\nb\nhit\n", false, false);
assert!(c7 == 0 && o7 == "1\n");
// Multi-file MemFs: FNR resets on file 2 and counts skipped leading lines.
{
let _layer_74 = rt::sys::MemFs::provide();
let _layer_75 = rt::sys::stdio::Capture::provide();
let _layer_76 = rt::sys::env::Test::provide();
let _layer_77 = rt::sys::clock::Fixed::provide();
let _layer_78 = rt::sys::process::Test::provide();
let _layer_79 = rt::sys::random::Fixed::provide();

rt::sys::fs::write("/w3c_f1.txt", &"x\ny\n".as_bytes().to_vec())?;
rt::sys::fs::write("/w3c_f2.txt", &"a\nhit\n".as_bytes().to_vec())?;
let raw: Vec<Bytes> = vec![vt_bytes("/hit/ { print gsub(/^2$/, \"9\", FNR) }"), vt_bytes("/w3c_f1.txt"), vt_bytes("/w3c_f2.txt")];
let rc: u8 = exec_raw_args(b"bawk2", &raw);
let ov: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert!(rc == 0 && rt::text::from_utf8_lossy(&ov) == "1\n");
Ok(())
}
});
}

#[test]
fn vm_subop_and_getline_direct_effect_regressions_nf_fs_nr_3_array_end() {
rt::testing::check(|| {
// sub on $3 under lazy field splitting rebuilds $0 cleanly.
let (c1, o1, _) = vt_run_balanced("{ n = sub(/a/, \"b\", $3); print n, $0 }", "x y cat z\n", false, false);
assert!(c1 == 0 && o1 == "1 x y cbt z\n");
// sub on NF in main truncates $0; sub on NF in END preserves last record under active prefilter.
let (c2, o2, _) = vt_run_balanced("{ n = sub(/2/, \"1\", NF); print n, NF, $0 }", "alpha beta\n", false, false);
assert!(c2 == 0 && o2 == "1 1 alpha\n");
let (c3, o3, _) = vt_run_balanced("/hit/ { } END { print sub(/3/, \"9\", NF) }", "a b c\nd e f\n", false, false);
assert!(c3 == 0 && o3 == "1\n");
let (c3b, o3b, _) = vt_run_balanced("/hit/ { } END { n = sub(/3/, \"2\", NF); print n, NF, $0 }", "a b c\nd e f\n", false, false);
assert!(c3b == 0 && o3b == "1 2 d e\n");
// sub on FS updates subsequent record splitting.
let (c4, o4, _) = vt_run_balanced("NR == 1 { sub(/ /, \",\", FS) } NR == 2 { print $1, $2 }", "h\np,q\n", false, false);
assert!(c4 == 0 && o4 == "p q\n");
// gsub on NR under prefilter.
let (c5, o5, _) = vt_run_balanced("/hit/ { print gsub(/3/, \"9\", NR), NR }", "a\nb\nhit\n", false, false);
assert!(c5 == 0 && o5 == "1 9\n");
// sub on missing array element vivifies the key even when count == 0.
let (c6, o6, _) = vt_run_balanced("BEGIN { n = sub(/zzz/, \"x\", a[\"k\"]); print n, (\"k\" in a), \"<\" a[\"k\"] \">\" }", "", false, false);
assert!(c6 == 0 && o6 == "0 1 <>\n");
// getline into $2, FS, NF, NR from MemFs file.
{
let _layer_80 = rt::sys::MemFs::provide();
let _layer_81 = rt::sys::stdio::Capture::provide();
let _layer_82 = rt::sys::env::Test::provide();
let _layer_83 = rt::sys::clock::Fixed::provide();
let _layer_84 = rt::sys::process::Test::provide();
let _layer_85 = rt::sys::random::Fixed::provide();

rt::sys::fs::write("/eff_in.txt", &"a b c\nx,y\n".as_bytes().to_vec())?;
rt::sys::fs::write("/eff_f2.txt", &"NEW\n".as_bytes().to_vec())?;
let r1: u8 = exec_raw_args(b"bawk2", &vec![vt_bytes("NR == 1 { getline $2 < \"/eff_f2.txt\"; print $0 }"), vt_bytes("/eff_in.txt")]);
let o1v: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert!(r1 == 0 && rt::text::from_utf8_lossy(&o1v) == "a NEW c\n");
}
{
let _layer_86 = rt::sys::MemFs::provide();
let _layer_87 = rt::sys::stdio::Capture::provide();
let _layer_88 = rt::sys::env::Test::provide();
let _layer_89 = rt::sys::clock::Fixed::provide();
let _layer_90 = rt::sys::process::Test::provide();
let _layer_91 = rt::sys::random::Fixed::provide();

rt::sys::fs::write("/eff_in.txt", &"a b c\nx,y\n".as_bytes().to_vec())?;
rt::sys::fs::write("/eff_f2.txt", &"NEW\n".as_bytes().to_vec())?;
let r1e: u8 = exec_raw_args(b"bawk2", &vec![vt_bytes("/hit/ { } END { getline $2 < \"/eff_f2.txt\"; print $0 }"), vt_bytes("/eff_in.txt")]);
let o1ev: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert!(r1e == 0 && rt::text::from_utf8_lossy(&o1ev) == "x,y NEW\n");
}
{
let _layer_92 = rt::sys::MemFs::provide();
let _layer_93 = rt::sys::stdio::Capture::provide();
let _layer_94 = rt::sys::env::Test::provide();
let _layer_95 = rt::sys::clock::Fixed::provide();
let _layer_96 = rt::sys::process::Test::provide();
let _layer_97 = rt::sys::random::Fixed::provide();

rt::sys::fs::write("/eff_in.txt", &"a b c\nx,y\n".as_bytes().to_vec())?;
rt::sys::fs::write("/eff_fs.txt", &",\n".as_bytes().to_vec())?;
let r2: u8 = exec_raw_args(b"bawk2", &vec![vt_bytes("NR == 1 { getline FS < \"/eff_fs.txt\" } NR == 2 { print $1, $2 }"), vt_bytes("/eff_in.txt")]);
let o2v: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert!(r2 == 0 && rt::text::from_utf8_lossy(&o2v) == "x y\n");
}
{
let _layer_98 = rt::sys::MemFs::provide();
let _layer_99 = rt::sys::stdio::Capture::provide();
let _layer_100 = rt::sys::env::Test::provide();
let _layer_101 = rt::sys::clock::Fixed::provide();
let _layer_102 = rt::sys::process::Test::provide();
let _layer_103 = rt::sys::random::Fixed::provide();

rt::sys::fs::write("/eff_in.txt", &"a b c\nx,y\n".as_bytes().to_vec())?;
rt::sys::fs::write("/eff_nf.txt", &"2\n".as_bytes().to_vec())?;
let r3: u8 = exec_raw_args(b"bawk2", &vec![vt_bytes("NR == 1 { getline NF < \"/eff_nf.txt\"; print NF, $0 }"), vt_bytes("/eff_in.txt")]);
let o3v: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert!(r3 == 0 && rt::text::from_utf8_lossy(&o3v) == "2 a b\n");
}
{
let _layer_104 = rt::sys::MemFs::provide();
let _layer_105 = rt::sys::stdio::Capture::provide();
let _layer_106 = rt::sys::env::Test::provide();
let _layer_107 = rt::sys::clock::Fixed::provide();
let _layer_108 = rt::sys::process::Test::provide();
let _layer_109 = rt::sys::random::Fixed::provide();

rt::sys::fs::write("/eff_in.txt", &"a b c\nx,y\n".as_bytes().to_vec())?;
rt::sys::fs::write("/eff_nr.txt", &"42\n".as_bytes().to_vec())?;
let r4: u8 = exec_raw_args(b"bawk2", &vec![vt_bytes("NR == 1 { getline NR < \"/eff_nr.txt\"; print NR }"), vt_bytes("/eff_in.txt")]);
let o4v: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert!(r4 == 0 && rt::text::from_utf8_lossy(&o4v) == "42\n");
}
// Unredirected getline into NR/FNR advances counters and clears old overrides before target assignment.
let (c7, o7, e7) = vt_run_balanced("BEGIN { getline NR; print NR,FNR; getline FNR; print NR,FNR }", "23\n45\n", false, false);
assert!(c7 == 0 && o7 == "23 1\n24 45\n" && matches!(e7, None));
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
let (cs1, _, es1) = vt_run_balanced("function g(x){x[1]=1} function h(b){g(b); b=2} function f(a){h(a)} BEGIN{f()}", "", false, false);
assert_eq!(cs1, 2);
match es1 {
Some(msg) => { assert_eq!(&*msg, "variable or parameter used as both scalar and array across call"); },
None => { assert!(false); },
}
let (cs2, _, es2) = vt_run_balanced("function g(x){x[1]=1} function h(b){g(b); return b+0} function f(a){h(a)} BEGIN{f()}", "", false, false);
assert_eq!(cs2, 2);
match es2 {
Some(msg) => { assert_eq!(&*msg, "variable or parameter used as both scalar and array across call"); },
None => { assert!(false); },
}
// Past pass2's 64-iteration cap, the VM catches the promoted UnresolvedArg at runtime.
let want: Str = Str::lit("attempt to use array in a scalar context");
let (c1, _, e1) = vt_run_balanced(&vt_zigzag_unresolved_awk("b=2"), "", false, false);
assert_eq!(c1, 2);
match e1 {
Some(msg) => { assert_eq!(&*msg, &*want); },
None => { assert!(false); },
}
let (c2, _, e2) = vt_run_balanced(&vt_zigzag_unresolved_awk("return b+0"), "", false, false);
assert_eq!(c2, 2);
match e2 {
Some(msg) => { assert_eq!(&*msg, &*want); },
None => { assert!(false); },
}
let (c3, _, e3) = vt_run_balanced(&vt_zigzag_unresolved_awk("sub(/a/, \"b\", b)"), "", false, false);
assert_eq!(c3, 2);
match e3 {
Some(msg) => { assert_eq!(&*msg, &*want); },
None => { assert!(false); },
}
let (c4, _, e4) = vt_run_balanced(&vt_zigzag_unresolved_awk("sub(/a/, 1, b)"), "", false, false);
assert_eq!(c4, 2);
match e4 {
Some(msg) => { assert_eq!(&*msg, &*want); },
None => { assert!(false); },
}
let (c5, _, e5) = vt_run_balanced(&vt_zigzag_unresolved_awk("getline b"), "hi\n", false, false);
assert_eq!(c5, 2);
match e5 {
Some(msg) => { assert_eq!(&*msg, &*want); },
None => { assert!(false); },
}
let (c6, _, e6) = vt_run_balanced(&vt_zigzag_unresolved_awk("getline b"), "hi", false, false);
assert_eq!(c6, 2);
match e6 {
Some(msg) => { assert_eq!(&*msg, &*want); },
None => { assert!(false); },
}
let (c6b, _, e6b) = vt_run_balanced(&vt_zigzag_unresolved_awk("getline b < \"-\""), "hi\n", false, false);
assert_eq!(c6b, 2);
match e6b {
Some(msg) => { assert_eq!(&*msg, &*want); },
None => { assert!(false); },
}
// Uncommitted UnresolvedArg remains usable as a scalar.
let (c7, o7, e7) = vt_run_balanced("function h(b){b=2; return b+1} function f(a){return h(a) + (a == \"\" ? 10 : 0)} BEGIN{print f()}", "", false, false);
assert!(c7 == 0 && o7 == "13\n" && matches!(e7, None));
// General-path sub on $0 failing in vm_set_field (invalid FS regex) releases nval cleanly.
let (c8, _, e8) = vt_run_balanced("BEGIN{$0=\"x\"; FS=\"[a\"; sub(/x/, 1, $0)}", "", false, false);
assert_eq!(c8, 2);
match e8 {
Some(msg) => { { assert_eq!(&*msg, "unterminated bracket expression"); }; Ok(()) },
None => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn vm_unconverged_scalar_before_array_fails_as_scalar_and_preserves_disjoint_snapshots() {
rt::testing::check(|| {
let want_scalar: Str = Str::lit("attempt to use scalar in an array context");
let want_array: Str = Str::lit("attempt to use array in a scalar context");
// Scalar committed before the call fails in c258 as scalar-in-array-context.
let (s1, _, es1) = vt_run_balanced(&vt_zigzag_unresolved_prog("b=2; c1(b)", "c0(a)", "BEGIN{f()}\n"), "", false, false);
assert_eq!(s1, 2);
match es1 {
Some(msg) => { assert_eq!(&*msg, &*want_scalar); },
None => { assert!(false); },
}
let (s2, _, es2) = vt_run_balanced(&vt_zigzag_unresolved_prog("t=b+0; c1(b); return t", "c0(a)", "BEGIN{f()}\n"), "", false, false);
assert_eq!(s2, 2);
match es2 {
Some(msg) => { assert_eq!(&*msg, &*want_scalar); },
None => { assert!(false); },
}
let (s3, _, es3) = vt_run_balanced(&vt_zigzag_unresolved_prog("c1(b); print b", "a=1; c0(a)", "BEGIN{f()}\n"), "", false, false);
assert_eq!(s3, 2);
match es3 {
Some(msg) => { assert_eq!(&*msg, &*want_scalar); },
None => { assert!(false); },
}
let (s4, _, es4) = vt_run_balanced(&vt_zigzag_unresolved_prog("c1(b, b=2)", "c0(a)", "BEGIN{f()}\n"), "", false, false);
assert_eq!(s4, 2);
match es4 {
Some(msg) => { assert_eq!(&*msg, &*want_scalar); },
None => { assert!(false); },
}
// Multi-arg call with pure trailing arg still avoids eager scalar snapshotting.
let (a1, _, ea1) = vt_run_balanced(&vt_zigzag_unresolved_prog("c1(b, 1); b=2", "c0(a)", "BEGIN{f()}\n"), "", false, false);
assert_eq!(a1, 2);
match ea1 {
Some(msg) => { assert_eq!(&*msg, &*want_array); },
None => { assert!(false); },
}
// Unreached scalar branch after the call does not block runtime array promotion.
let (d1, od1, ed1) = vt_run_balanced(&vt_zigzag_unresolved_prog("c1(b); if (0) b=2", "c0(a)", "BEGIN{f()}\n"), "", false, false);
assert!(d1 == 0 && od1 == "" && matches!(ed1, None));
// Disjoint scalar components still snapshot in evaluation order alongside an unconverged chain.
let (p1, op1, ep1) = vt_run_balanced(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function p(x, y){return x \" \" y}\nfunction h(z){return p(z, z=2) \" \" z}\nBEGIN{x=1; print p(x, x=2), x, h(1)}\n"), "", false, false);
assert!(p1 == 0 && op1 == "1 2 2 1 2 2\n" && matches!(ep1, None));
Ok(())
});
}

#[test]
fn vm_unconverged_same_component_scalar_snapshots_preserve_evaluation_order() {
rt::testing::check(|| {
// Untaken c0(x) places global x and h.z (sharing p's formal) in c258's array component.
let (g1, og1, eg1) = vt_run_balanced(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function p(x, y){return x \" \" y}\nfunction h(z){return p(z, z=2) \" \" z}\nBEGIN{x=1; if(NR) c0(x); print p(x, x=2), x, h(1)}\n"), "", false, false);
assert!(g1 == 0 && og1 == "1 2 2 1 2 2\n" && matches!(eg1, None));
let (g2, og2, eg2) = vt_run_balanced(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function bump(){x=9; return 9}\nfunction p(x, y){return x \" \" y}\nBEGIN{x=4; if(NR) c0(x); print p(x, bump()), x}\n"), "", false, false);
assert!(g2 == 0 && og2 == "4 9 9\n" && matches!(eg2, None));
// Local directly passed to untaken c0(z): committed scalar, uninit, dynamic string, repeated, and looped.
let (l1, ol1, el1) = vt_run_balanced(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function p(x, y){return x \" \" y}\nfunction h(z){if(NR) c0(z); return p(z, z=2) \" \" z}\nBEGIN{print h(1)}\n"), "", false, false);
assert!(l1 == 0 && ol1 == "1 2 2\n" && matches!(el1, None));
let (l2, ol2, el2) = vt_run_balanced(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function p(x, y){return \"[\" x \"][\" y \"]\"}\nfunction h(z){if(NR) c0(z); return p(z, z=2) \" \" z}\nBEGIN{print h()}\n"), "", false, false);
assert!(l2 == 0 && ol2 == "[][2] 2\n" && matches!(el2, None));
let (l3, ol3, el3) = vt_run_balanced(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function p(x, y){return \"[\" x \"][\" y \"]\"}\nfunction h(z, s){s=sprintf(\"%s\",\"hi\"); z=s; if(NR) c0(z); return p(z, z=z \"!\") \" \" z}\nBEGIN{print h()}\n"), "", false, false);
assert!(l3 == 0 && ol3 == "[hi][hi!] hi!\n" && matches!(el3, None));
let (l4, ol4, el4) = vt_run_balanced(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function q(a, b, c){return a \" \" b \" \" c}\nfunction h(z){if(NR) c0(z); return q(z, z=2, z) \" \" z}\nBEGIN{print h(1)}\n"), "", false, false);
assert!(l4 == 0 && ol4 == "1 2 2 2\n" && matches!(el4, None));
let (l5, ol5, el5) = vt_run_balanced(&vt_zigzag_unresolved_prog("c1(b); b=2", "c0(a)", "function p(x, y){return \"[\" x \"][\" y \"]\"}\nfunction h(z, i, out){if(NR) c0(z); out=\"\"; for(i=0;i<2;i++){z=sprintf(\"v%d\",i); out=out p(z, z=z \"!\") \";\"} return out}\nBEGIN{print h()}\n"), "", false, false);
assert!(l5 == 0 && ol5 == "[v0][v0!];[v1][v1!];\n" && matches!(el5, None));
// Local promoted to array by a later argument still binds as array alias (not scalar snapshot).
let (l6, _, el6) = vt_run_balanced(&vt_zigzag_unresolved_prog("c1(b); if(0) b=2", "c0(a)", "function mk(z){c0(z); return 9}\nfunction p(x, y){return x}\nfunction h(z){if(0) z=1; return p(z, mk(z))}\nBEGIN{print h()}\n"), "", false, false);
assert_eq!(l6, 2);
match el6 {
Some(msg) => { assert_eq!(&*msg, "attempt to use array in a scalar context"); },
None => { assert!(false); },
}
// Converged short chains still reject cross-call scalar/array conflicts at compile time.
let (cs, _, ecs) = vt_run_balanced("function c0(b){b[1]=1} function p(u, v){return u \" \" v} BEGIN{x=1; if(NR) c0(x); print p(x, x=2)}", "", false, false);
assert_eq!(cs, 2);
match ecs {
Some(msg) => { { assert_eq!(&*msg, "variable or parameter used as both scalar and array across call"); }; Ok(()) },
None => { { assert!(false); }; Ok(()) },
}
});
}

pub(crate) fn vt_cli_sandboxed(prog: &[u8], raw: &Vec<Bytes>, stdin_data: &str, secret_env: bool) -> (u8, Vec<u8>, Str) {
{
let _layer_112 = rt::sys::MemFs::provide();
let _layer_113 = rt::sys::stdio::Capture::provide();
let _layer_114 = rt::sys::env::Test::provide();
let _layer_115 = rt::sys::clock::Fixed::provide();
let _layer_116 = rt::sys::process::Test::provide();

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
let (c1, o1, _) = vt_run_balanced("{ print ($1 == $2), ($1 < $2), ($1 > $2) }", "010 10\n2 10\n10 10\n", false, false);
assert!(c1 == 0 && o1 == "1 0 0\n0 1 0\n1 0 0\n");
// String literals stay byte-compared, and Strnum field vs Str literal is a string compare.
let (c2, o2, _) = vt_run_balanced("BEGIN { print (\"010\" == \"10\"), (\"2\" < \"10\") } { print ($1 == \"10\") }", "010\n", false, false);
assert!(c2 == 0 && o2 == "0 0\n0\n");
// Borrowed RecSpan concat ($1 $2), self-concat ($1 $1), and original field bytes.
let (c3, o3, _) = vt_run_balanced("{ print ($1 $2), ($1 $1), $0 }", "foo bar\n010 10\n", false, false);
assert!(c3 == 0 && o3 == "foobar foofoo foo bar\n01010 010010 010 10\n");
// Mutated field: modified Str compares as Str against Strnum field and concatenates.
let (c4, o4, _) = vt_run_balanced("{ $1 = \"10\"; print ($1 == $2), ($0 == \"10 010\"), ($1 $2) }", "x 010\n", false, false);
assert!(c4 == 0 && o4 == "0 1 10010\n");
// Mutated field invalidates $0: rebuilt $0 compares as plain Str, RecSpan vs modified falls back.
let (c5, o5, _) = vt_run_balanced("{ $2 = \"20\"; print ($0 == $0), ($0 == \"10 20\"), ($1 == $2), ($1 < $2), ($1 $2) }", "10 30\n", false, false);
assert!(c5 == 0 && o5 == "1 1 0 1 1020\n");
// Past-NF $2 is uninitialized (not an empty string constant): $2 == $1 compares numerically.
let (c6, o6, _) = vt_run_balanced("{ print ($2 == $1), ($2 == \"\") }", "0\n", false, false);
assert!(c6 == 0 && o6 == "1 1\n");
// Rebuilt $0 after modifying $2 compares correctly against $1 (RecSpan-vs-RecSpan).
let (c7, o7, _) = vt_run_balanced("BEGIN { OFS = \"\" } { $2 = \"\"; print ($0 == $1), ($0 == \"0\") }", "0 x\n", false, false);
assert!(c7 == 0 && o7 == "11\n");
// Leading-space and length-changing rebuilds keep unmodified field slices accurate.
let (c8, o8, _) = vt_run_balanced("{ $2 = \"c\"; print ($0 $1), ($1 == $0) }", "  a b\n", false, false);
assert!(c8 == 0 && o8 == "a ca 0\n");
let (c9, o9, _) = vt_run_balanced("BEGIN { OFS = \"--\" } { $1 = \"xxy\"; print $0, $2, ($0 $2), ($2 == \"b\") }", "a b\n", false, false);
assert!(c9 == 0 && o9 == "xxy--b--b--xxy--bb--1\n");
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
let (cs1, os1, es1) = vt_cli(&[Str::lit("-v"), Str::lit("s=7"), Str::lit("BEGIN { a[1] = 2; print s, a[1] }")], "");
assert!(cs1 == 0 && os1 == "7 2\n" && es1 == "");
let (cu, ou, eu) = vt_cli(&[Str::lit("-v"), Str::lit("u=abc"), Str::lit("BEGIN { print length(u) }")], "");
assert!(cu == 0 && ou == "3\n" && eu == "");
// Between-file ARGV assignment to an array name stops before the second file and END.
{
let _layer_118 = rt::sys::MemFs::provide();
let _layer_119 = rt::sys::stdio::Capture::provide();
let _layer_120 = rt::sys::env::Test::provide();
let _layer_121 = rt::sys::clock::Fixed::provide();
let _layer_122 = rt::sys::process::Test::provide();
let _layer_123 = rt::sys::random::Fixed::provide();

rt::sys::fs::write("/arr_f1.txt", &"one\n".as_bytes().to_vec())?;
rt::sys::fs::write("/arr_f2.txt", &"two\n".as_bytes().to_vec())?;
let raw: Vec<Bytes> = vec![vt_bytes("BEGIN { a[1] = 2 } { print $0 } END { print a[1] }"), vt_bytes("/arr_f1.txt"), vt_bytes("a=hello"), vt_bytes("/arr_f2.txt")];
let code: u8 = exec_raw_args(b"bawk2", &raw);
let ov: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let ev: Vec<u8> = rt::sys::stdio::Capture::stderr_bytes();
let out_s: Str = rt::text::from_utf8_lossy(&ov);
let err_s: Str = rt::text::from_utf8_lossy(&ev);
assert_eq!(code, 2);
assert_eq!(&*out_s, "one\n");
assert!(err_s.contains("can't assign to a; it's an array name"));
}
// Between-file scalar control succeeds alongside an array.
{
let _layer_124 = rt::sys::MemFs::provide();
let _layer_125 = rt::sys::stdio::Capture::provide();
let _layer_126 = rt::sys::env::Test::provide();
let _layer_127 = rt::sys::clock::Fixed::provide();
let _layer_128 = rt::sys::process::Test::provide();
let _layer_129 = rt::sys::random::Fixed::provide();

rt::sys::fs::write("/scl_f1.txt", &"one\n".as_bytes().to_vec())?;
rt::sys::fs::write("/scl_f2.txt", &"two\n".as_bytes().to_vec())?;
let raw: Vec<Bytes> = vec![vt_bytes("-v"), vt_bytes("s=first"), vt_bytes("BEGIN { a[1] = 2 } { print s, $0 } END { print s, a[1] }"), vt_bytes("/scl_f1.txt"), vt_bytes("s=second"), vt_bytes("/scl_f2.txt")];
let code: u8 = exec_raw_args(b"bawk2", &raw);
let ov: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let ev: Vec<u8> = rt::sys::stdio::Capture::stderr_bytes();
let out_s: Str = rt::text::from_utf8_lossy(&ov);
let err_s: Str = rt::text::from_utf8_lossy(&ev);
assert_eq!(code, 0);
assert_eq!(&*out_s, "first one\nsecond two\nsecond 2\n");
assert_eq!(&*err_s, "");
}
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
let _layer_135 = rt::sys::MemFs::provide();
let _layer_136 = rt::sys::stdio::Capture::provide();
let _layer_137 = rt::sys::env::Test::provide();
let _layer_138 = rt::sys::clock::Fixed::provide();
let _layer_139 = rt::sys::process::Test::provide();

let mut vm: Vm = Vm::new(prog, rc, Encoding::Utf8, false, false, vt_sip());
let err_opt: Option<Str> = match 'try_131: {
match vm.assign_named_var(b"a", b"heap_value") { Ok(v) => v, Err(e) => break 'try_131 Err(e) };
Ok(None)
} { Ok(v) => v, Err(RuntimeError { msg, .. }) => Some(msg.clone()), };
let mut g_uninit: bool = false;
for gi in 0..vm.prog.global_names.len() as u64 {
if vm.prog.global_names[gi as usize] == "a" {
g_uninit = vm.g_v[gi as usize].is_uninit();
}
}
let bal_err1: Option<Str> = match 'try_133: {
match vm_verify_str_pool_balanced(&vm) { Ok(v) => v, Err(e) => break 'try_133 Err(e) };
Ok(None)
} { Ok(v) => v, Err(RuntimeError { msg, .. }) => Some(msg.clone()), };
vm_release_all_strings(&mut vm);
let zeros: Vec<u32> = vec![0; vm.str_pool.refs.len()];
let bal_err2: Option<Str> = match 'try_134: {
match assert_str_pool_balanced(&vm.str_pool, &zeros, false) { Ok(v) => v, Err(e) => break 'try_134 Err(e) };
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
let (cl, ol, el) = vt_run_balanced_enc("{ for (i = 1; i <= NF; i++) c[tolower($i)]++ } END { print length(c), c[\"hi\"], c[tolower($2)], c[tolower($3)], i }", &line, Encoding::Single, false, false);
assert!(cl == 0 && ol == "3 2 1 2 6\n" && matches!(el, None));
let (cu, ou, eu) = vt_run_balanced_enc("{ for (i = 1; i <= NF; i++) c[toupper($i)]++ } END { print c[$3], c[$2], c[\"HI\"], length(c), i }", &line, Encoding::Single, false, false);
assert!(cu == 0 && ou == "2 1 2 3 6\n" && matches!(eu, None));
// NaN start via sqrt(-1) and "+nan"+0, plus 0/0 division-by-zero, plus float start.
let (cn1, on1, en1) = vt_run_balanced_enc("{ for (i = sqrt(-1); i <= NF; i++) c[$i]++ } END { print length(c), (i != i) }", b"a b c\n", Encoding::Single, false, false);
assert!(cn1 == 0 && on1 == "0 1\n" && matches!(en1, None));
let (cn2, on2, en2) = vt_run_balanced_enc("{ for (i = \"+nan\" + 0; i <= NF; i++) c[$i]++ } END { print length(c), (i != i) }", b"a b c\n", Encoding::Single, false, false);
assert!(cn2 == 0 && on2 == "0 1\n" && matches!(en2, None));
let (cn3, _, en3) = vt_run_balanced_enc("{ for (i = 0/0; i <= NF; i++) c[$i]++ }", b"a b\n", Encoding::Single, false, false);
let cn3_ok: bool = match en3 {
Some(m) => m.contains("division by zero"),
None => false,
};
assert!(cn3 == 2 && cn3_ok);
let (cf, of, ef) = vt_run_balanced_enc("{ for (i = 1.5; i <= NF; i++) c[$i]++ } END { print c[\"a\"], c[\"b\"], c[\"c\"], length(c), i }", b"a b c\n", Encoding::Single, false, false);
assert!(cf == 0 && of == "1 1  3 3.5\n" && matches!(ef, None));
// Non-string/float bailout mid-loop for kind 4 (c[a[i]]++) and kind 5 (c[i] += length(a[i])).
let (cb1, ob1, eb1) = vt_run_balanced_enc("BEGIN { n = split(\"x y z\", a); a[2] = 3.5; for (i = 1; i <= n; i++) c[a[i]]++; print c[\"x\"], c[\"3.5\"], c[\"z\"], length(c) }", b"", Encoding::Single, false, false);
assert!(cb1 == 0 && ob1 == "1 1 1 3\n" && matches!(eb1, None));
let (cb2, ob2, eb2) = vt_run_balanced_enc("BEGIN { n = split(\"a bb ccc\", a); split(\"10 20 30\", c); a[2] = 1.5; c[3] = 0.5; for (i = 1; i <= n; i++) c[i] += length(a[i]); print c[1], c[2], c[3] }", b"", Encoding::Single, false, false);
assert!(cb2 == 0 && ob2 == "11 23 3.5\n" && matches!(eb2, None));
// c == a aliasing for kind 4 and kind 5.
let (ca1, oa1, ea1) = vt_run_balanced_enc("BEGIN { n = split(\"x y z\", a); for (i = 1; i <= n; i++) a[a[i]]++; print a[\"x\"], a[\"y\"], a[\"z\"], a[1], length(a) }", b"", Encoding::Single, false, false);
assert!(ca1 == 0 && oa1 == "1 1 1 x 6\n" && matches!(ea1, None));
let (ca2, oa2, ea2) = vt_run_balanced_enc("BEGIN { n = split(\"1 22 333\", a); for (i = 1; i <= n; i++) a[i] += length(a[i]); print a[1], a[2], a[3] }", b"", Encoding::Single, false, false);
assert!(ca2 == 0 && oa2 == "2 24 336\n" && matches!(ea2, None));
// split_keys array with delete hole.
let (ch1, oh1, eh1) = vt_run_balanced_enc("BEGIN { n = split(\"aa bb cc\", a); delete a[2]; for (i = 1; i <= n; i++) c[a[i]]++; print c[\"aa\"], c[\"\"], c[\"cc\"], length(c), (\"2\" in a) }", b"", Encoding::Single, false, false);
assert!(ch1 == 0 && oh1 == "1 1 1 3 1\n" && matches!(eh1, None));
let (ch2, oh2, eh2) = vt_run_balanced_enc("BEGIN { n = split(\"aa bb cc\", a); split(\"1 2 3\", c); delete a[2]; for (i = 1; i <= n; i++) c[i] += length(a[i]); print c[1], c[2], c[3] }", b"", Encoding::Single, false, false);
assert!(ch2 == 0 && oh2 == "3 2 5\n" && matches!(eh2, None));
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
let (c_ok, o_ok, e_ok) = vt_run_balanced_enc("BEGIN { FS = \",\" } { for (i = 1; i <= NF; i++) c[$i]++ } END { print NF, c[\"\"], i }", at_lim, Encoding::Single, false, false);
assert!(c_ok == 0 && o_ok == "1048576 1048576 1048577\n" && matches!(e_ok, None));
let (c_hi, _, e_hi) = vt_run_balanced_enc("BEGIN { FS = \",\" } { for (i = 1; i <= NF; i++) c[$i]++ }", cv, Encoding::Single, false, false);
let hi_ok: bool = match e_hi {
Some(m) => m.contains("out of range field"),
None => false,
};
assert!(c_hi == 2 && hi_ok);
let (c_lo, _, e_lo) = vt_run_balanced_enc("BEGIN { FS = \",\" } { for (i = 1; i <= NF; i++) c[tolower($i)]++ }", cv, Encoding::Single, false, false);
let lo_ok: bool = match e_lo {
Some(m) => m.contains("out of range field"),
None => false,
};
assert!(c_lo == 2 && lo_ok);
Ok(())
});
}

#[test]
fn vm_concattake_rhs_lhs_alias_self_concat_tolower_dyn_and_split_fill_reuse() {
rt::testing::check(|| {
// Live alias on LHS, live alias on RHS (bit 2u8), self-concat x = x x, and dyn + $0.
let (c1, o1, e1) = vt_run_balanced_enc("{ x = \"A\" $1; y = x; x = x \"B\"; r = \"C\" $2; z = x r; w = tolower($1); u = z w; print x, y, r, z, w, u }", b"p q\n", Encoding::Single, false, false);
assert!(c1 == 0 && o1 == "ApB Ap Cq ApBCq p ApBCqp\n" && matches!(e1, None));
let (c2, o2, e2) = vt_run_balanced_enc("{ x = \"k\" $1; y = x; x = x x; s = \"z\" $2; s = s s; print x, y, s }", b"1 2\n", Encoding::Single, false, false);
assert!(c2 == 0 && o2 == "k1k1 k1 z2z2\n" && matches!(e2, None));
// tolower(x) in-place on unique dyn vs aliased dyn, and x = tolower(x) y.
let (c3, o3, e3) = vt_run_balanced_enc("{ x = \"AB\" $1; y = \"cd\" $2; x = tolower(x) y; a = \"XY\" $1; keep = a; a = tolower(a) \"!\"; print x, a, keep }", b"Z W\n", Encoding::Single, false, false);
assert!(c3 == 0 && o3 == "abzcdW xyz! XYZ\n" && matches!(e3, None));
let (c4, o4, e4) = vt_run_balanced_enc("{ p = tolower($1) \":\" toupper($2) \":\" substr($3, 1, 4); q = p; p = p \"|\" $0; print q, p }", b"Ab cd efghij\n", Encoding::Single, false, false);
assert!(c4 == 0 && o4 == "ab:CD:efgh ab:CD:efgh|Ab cd efghij\n" && matches!(e4, None));
// vm_split_fill_same_count: grow, shrink (stale tail keys gone from `in` and `for-in`), empty, self-split.
let (cs, os, es) = vt_run_balanced_enc("BEGIN { n1 = split(\"a,b\", a, \",\"); n2 = split(\"10,20,30,40,50\", a, \",\"); keep = a[4]; n3 = split(\"p,q\", a, \",\"); cnt = 0; sum = 0; for (k in a) { cnt++; sum += k }; print n1, n2, n3, keep, length(a), cnt, sum, (\"3\" in a), (\"4\" in a), (\"5\" in a) }", b"", Encoding::Single, false, false);
assert!(cs == 0 && os == "2 5 2 40 2 2 3 0 0 0\n" && matches!(es, None));
let (ce, oe, ee) = vt_run_balanced_enc("BEGIN { split(\"a,b,c\", a, \",\"); n0 = split(\"\", a, \",\"); l0 = length(a); h1 = (\"1\" in a); cnt = 0; for (k in a) cnt++; nr = split(\"x,y,z\", a, \",\"); print n0, l0, h1, cnt, nr, length(a), a[1], a[3] }", b"", Encoding::Single, false, false);
assert!(ce == 0 && oe == "0 0 0 0 3 3 x z\n" && matches!(ee, None));
let (ca, oa, ea) = vt_run_balanced_enc("BEGIN { split(\"m:n,o,p\", a, \",\"); n1 = split(a[1], a, \":\"); h3 = (\"3\" in a); c1 = 0; for (k in a) c1++; split(\"1:2:3:4,b\", a, \",\"); n2 = split(a[1], a, \":\"); print n1, h3, c1, a[1], a[2], a[4], (\"3\" in a), n2, length(a) }", b"", Encoding::Single, false, false);
assert!(ca == 0 && oa == "2 0 2 1 2 4 1 4 4\n" && matches!(ea, None));
Ok(())
});
}

#[test]
fn vm_chunk_streaming_counted_for_field_sum_only_field_fusion_printf_canonical_fix_and_prefixset() {
rt::testing::check(|| {
// Chunk gsub single-byte (same/diff/no-match), ByteSet single-range & multi, sub per-line & trailing partial.
let (c1, o1, e1) = vt_run_balanced_enc("{gsub(/,/, \";\"); print}", b"a,b,c\nxyz\np,q", Encoding::Single, false, false);
assert!(c1 == 0 && o1 == "a;b;c\nxyz\np;q\n" && matches!(e1, None));
let (c2, o2, e2) = vt_run_balanced_enc("{gsub(/,/, \",\"); print}", b"a,b\nc", Encoding::Single, false, false);
assert!(c2 == 0 && o2 == "a,b\nc\n" && matches!(e2, None));
let (c3, o3, e3) = vt_run_balanced_enc("{gsub(/[0-9]+/, \"#\"); print}", b"x12y345\nno\n9", Encoding::Single, false, false);
assert!(c3 == 0 && o3 == "x#y#\nno\n#\n" && matches!(e3, None));
let (c4, o4, e4) = vt_run_balanced_enc("{gsub(/[aeiou]+/, \"*\"); print}", b"queue\nbcd\na", Encoding::Single, false, false);
assert!(c4 == 0 && o4 == "q*\nbcd\n*\n" && matches!(e4, None));
let (c5, o5, e5) = vt_run_balanced_enc("{sub(/aa/, \"XYZ\"); print}", b"aaaa\nno\naa", Encoding::Single, false, false);
assert!(c5 == 0 && o5 == "XYZaa\nno\nXYZ\n" && matches!(e5, None));
// Chunk print/case/sum_len/inc/inc_nonempty (including fractional init fallback, RS=":", RS="\n\n", FS=",").
let (c6, o6, e6) = vt_run_balanced_enc("{print tolower($0)}", b"AbC\n123\nXy", Encoding::Single, false, false);
assert!(c6 == 0 && o6 == "abc\n123\nxy\n" && matches!(e6, None));
let (c7, o7, e7) = vt_run_balanced_enc("BEGIN {s=1.5} {s += length($0)} END {print s, NR}", b"ab\ncde\nf", Encoding::Single, false, false);
assert!(c7 == 0 && o7 == "7.5 3\n" && matches!(e7, None));
let (c8, o8, e8) = vt_run_balanced_enc("BEGIN {RS=\":\"} {c++} END {print c, NR}", b"a:b::c:", Encoding::Single, false, false);
assert!(c8 == 0 && o8 == "4 4\n" && matches!(e8, None));
let (c9, o9, e9) = vt_run_balanced_enc("BEGIN {RS=\"\\n\\n\"} {c++} END {print c, NR}", b"a\n\nb\n\n\n\nc", Encoding::Single, false, false);
assert!(c9 == 0 && o9 == "4 4\n" && matches!(e9, None));
let (c10, o10, e10) = vt_run_balanced_enc("NF > 0 {c++} END {print c, NR}", b"\n   \t \na\n\nb c\n", Encoding::Single, false, false);
assert!(c10 == 0 && o10 == "2 5\n" && matches!(e10, None));
let (c11, o11, e11) = vt_run_balanced_enc("BEGIN {FS=\",\"} NF > 0 {c++} END {print c}", b"\n \na,b\n", Encoding::Single, false, false);
assert!(c11 == 0 && o11 == "2\n" && matches!(e11, None));
// Counted-for `s += $$i` (empty/negative/text/modified), only_k cmp/len/arr_add, NF SIMD count.
let (c12, o12, e12) = vt_run_balanced_enc("{for (i=1; i<=NF; i++) s += $i} END {print s}", b"1 2.5 -0.5 abc\n\n10\n", Encoding::Single, false, false);
assert!(c12 == 0 && o12 == "13\n" && matches!(e12, None));
let (c13, o13, e13) = vt_run_balanced_enc("{s += NF; print NR, NF} END {print s}", b"\na b c\n  x  \n", Encoding::Single, false, false);
assert!(c13 == 0 && o13 == "1 0\n2 3\n3 1\n4\n" && matches!(e13, None));
let (c14, o14, e14) = vt_run_balanced_enc("BEGIN {OFS=\",\"; ORS=\"\\r\\n\"} {print $1, $2}", b"a b\nc\n", Encoding::Single, false, false);
assert!(c14 == 0 && o14 == "a,b\r\nc,\r\n" && matches!(e14, None));
// printf 2-%s (including missing/modified) & canonical fixed-point (including non-canonical/neg/00.50).
let (c15, o15, e15) = vt_run_balanced_enc("{printf \"%s\\t%s\\n\", $1, $3}", b"a b c\nx\n", Encoding::Single, false, false);
assert!(c15 == 0 && o15 == "a\tc\nx\t\n" && matches!(e15, None));
let (c16, o16, e16) = vt_run_balanced_enc("{printf \"%8.2f|\", $1}", b"12.34\n0.00\n00.50\n-1.25\n1.239\n", Encoding::Single, false, false);
assert!(c16 == 0 && o16 == "   12.34|    0.00|    0.50|   -1.25|    1.24|" && matches!(e16, None));
// PrefixSet `^ab[0-9]` & ensure_rec0 reuse across borrowed records.
let (c17, o17, e17) = vt_run_balanced_enc("/^ab[0-9]/ {print}", b"ab0x\nab9\nabx\nxab0\nab\n", Encoding::Single, false, false);
assert!(c17 == 0 && o17 == "ab0x\nab9\n" && matches!(e17, None));
let (c18, o18, e18) = vt_run_balanced_enc("{$2 = $2 + 10; print}", b"a 1 b\nc 2 d\ne 3 f\n", Encoding::Single, false, false);
assert!(c18 == 0 && o18 == "a 11 b\nc 12 d\ne 13 f\n" && matches!(e18, None));
let (c19, o19, e19) = vt_run_balanced_enc("NF > 0 {c++} END {print \"[\" c \"]\"}", b"\n  \t\n\n", Encoding::Single, false, false);
assert!(c19 == 0 && o19 == "[]\n" && matches!(e19, None));
// Single-field numeric cmp, field length, ConstF+ArrAdd, fused substr/toupper, 64B+ SIMD & 32-hit prefilter transition.
let (c20, o20, e20) = vt_run_balanced_enc("$2 > 5 {c++} END {print c}", b"a 3\nb 6\nc 10\nd 5\n", Encoding::Single, false, false);
assert!(c20 == 0 && o20 == "2\n" && matches!(e20, None));
let (c21a, o21a, e21a) = vt_run_balanced_enc("{s += length($2)} END {print s}", b"x ab\ny cde\nx f\n", Encoding::Single, false, false);
assert!(c21a == 0 && o21a == "6\n" && matches!(e21a, None));
let (c21b, o21b, e21b) = vt_run_balanced_enc("{a[$1] += 2} END {print a[\"x\"], a[\"y\"]}", b"x ab\ny cde\nx f\n", Encoding::Single, false, false);
assert!(c21b == 0 && o21b == "4 2\n" && matches!(e21b, None));
let (c22, o22, e22) = vt_run_balanced_enc("{print substr($1, 2, 3)}", b"abcdef\nxy\n", Encoding::Single, false, false);
assert!(c22 == 0 && o22 == "bcd\ny\n" && matches!(e22, None));
let (c23, o23, e23) = vt_run_balanced_enc("{print toupper($2)}", b"1 ab\n2 Cd\n", Encoding::Single, false, false);
assert!(c23 == 0 && o23 == "AB\nCD\n" && matches!(e23, None));
let mut wide: Bytes = Bytes::with_capacity(200);
rt::push_bytes(&mut wide, "                                                                        ".as_bytes());
rt::push_bytes(&mut wide, "\nAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA,BBBB\n".as_bytes());
let (c24, o24, e24) = vt_run_balanced_enc("{gsub(/,/, \";\"); print}", &wide, Encoding::Single, false, false);
assert!(c24 == 0 && o24.len() == wide.len() && rt::bytes::find_byte(o24.as_bytes(), 0, o24.len() as u64, b';') == 145 && matches!(e24, None));
let (c25, o25, e25) = vt_run_balanced_enc("NF > 0 {c++} END {print c}", &wide, Encoding::Single, false, false);
assert!(c25 == 0 && o25 == "1\n" && matches!(e25, None));
let mut many: Bytes = Bytes::with_capacity(256);
for _ in 0u64..40 {
rt::push_bytes(&mut many, "ab1\n".as_bytes());
}
let (c26, o26, e26) = vt_run_balanced_enc("/ab/ {c++} END {print c}", &many, Encoding::Single, false, false);
assert!(c26 == 0 && o26 == "40\n" && matches!(e26, None));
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
let _layer_146 = rt::sys::MemFs::provide();
let _layer_147 = rt::sys::stdio::Capture::provide();
let _layer_148 = rt::sys::env::Test::provide();
let _layer_149 = rt::sys::clock::Fixed::provide();
let _layer_150 = rt::sys::process::Test::provide();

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
let _layer_155 = rt::sys::MemFs::provide();
let _layer_156 = rt::sys::stdio::Capture::provide();
let _layer_157 = rt::sys::env::Test::provide();
let _layer_158 = rt::sys::clock::Fixed::provide();
let _layer_159 = rt::sys::process::Test::provide();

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
let res: Result<u8, RuntimeError> = match 'try_151: {
Ok(Ok(match vm.run() { Ok(v) => v, Err(e) => break 'try_151 Err(e) }))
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
let bal_ok1 = match 'try_153: {
match vm_verify_str_pool_balanced(&vm) { Ok(v) => v, Err(e) => break 'try_153 Err(e) };
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
let iters_empty: bool = vm.iters.is_empty();
let frames_empty: bool = vm.frames.is_empty();
vm_release_all_strings(&mut vm);
let zeros: Vec<u32> = vec![0; vm.str_pool.refs.len()];
let bal_ok2: bool = match 'try_154: {
match assert_str_pool_balanced(&vm.str_pool, &zeros, false) { Ok(v) => v, Err(e) => break 'try_154 Err(e) };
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
{
let _layer_165 = rt::sys::MemFs::provide();
let _layer_166 = rt::sys::stdio::Capture::provide();
let _layer_167 = rt::sys::env::Test::provide();
let _layer_168 = rt::sys::clock::Fixed::provide();
let _layer_169 = rt::sys::process::Test::provide();
let _layer_170 = rt::sys::random::Fixed::provide();

rt::sys::write_text("/f1.txt", "a 10\nb 20\n")?;
rt::sys::write_text("/f2.txt", "c 30\nd 40\ne 50\n")?;
let rc1: u8 = exec_raw_args(b"bawk2", &vec![vt_bytes("{ s += $2 } END { print s, NR, FNR }"), vt_bytes("/f1.txt"), vt_bytes("/f2.txt")]);
assert_eq!(rc1, 0);
let o1: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert_eq!(&*rt::text::from_utf8_lossy(&o1), "150 5 3\n");
}
{
let _layer_171 = rt::sys::MemFs::provide();
let _layer_172 = rt::sys::stdio::Capture::provide();
let _layer_173 = rt::sys::env::Test::provide();
let _layer_174 = rt::sys::clock::Fixed::provide();
let _layer_175 = rt::sys::process::Test::provide();
let _layer_176 = rt::sys::random::Fixed::provide();

rt::sys::write_text("/c1.csv", "a,7\nb,8\n")?;
let rc2: u8 = exec_raw_args(b"bawk2", &vec![vt_bytes("-F,"), vt_bytes("{ s += $2 } END { print s }"), vt_bytes("/c1.csv")]);
assert_eq!(rc2, 0);
let o2: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert_eq!(&*rt::text::from_utf8_lossy(&o2), "15\n");
Ok(())
}
});
}

#[test]
fn vm_assigning_a_number_strnum_or_uninit_to_0_preserves_type_and_full_precision() {
rt::testing::check(|| {
// 1. Numeric comparisons on $0 after numeric assignment (not lexicographic string order).
let (c1, o1, _) = vt_run_balanced("{$0=$1*$2} $0>9{print}", "5 2\n", false, false);
assert!(c1 == 0 && o1 == "10\n");
let (c2, o2, _) = vt_run_balanced("{$0=$1*$2} $0<9{print}", "5 2\n", false, false);
assert!(c2 == 0 && o2 == "");
// 2. Numeric zero assigned to $0 is falsy, whereas explicit string "0" stays truthy.
let (c3, o3, _) = vt_run_balanced("{$0=$2+0; if ($0) print \"nonzero\"; else print \"zero\"}", "a 0\n", false, false);
assert!(c3 == 0 && o3 == "zero\n");
let (c3s, o3s, _) = vt_run_balanced("{$0=\"0\"; if ($0) print \"nonzero\"; else print \"zero\"}", "a 0\n", false, false);
assert!(c3s == 0 && o3s == "nonzero\n");
// 3. Strnum and uninitialized assignments preserve provenance.
let (c3n, o3n, _) = vt_run_balanced("{$0=$2; if ($0) print \"nonzero\"; else print \"zero\"}", "a 0\n", false, false);
assert!(c3n == 0 && o3n == "zero\n");
let (c3u, o3u, _) = vt_run_balanced("{$0=u; print ($0==0), ($0==\"\"), ($0 ? 1 : 0)}", "5 2\n", false, false);
assert!(c3u == 0 && o3u == "1 1 0\n");
let (c3e, o3e, _) = vt_run_balanced("{$0=\"\"; print ($0==0), ($0==\"\")}", "5 2\n", false, false);
assert!(c3e == 0 && o3e == "0 1\n");
// 4. Full f64 precision is preserved for $0 arithmetic and printf (not CONVFMT-rounded).
let (c4, o4, _) = vt_run_balanced("{$0=$1*$2; t+=$0} END{printf \"%.2f\\n\", t}", "1234567 1.5\n", false, false);
assert!(c4 == 0 && o4 == "1851850.50\n");
let (c4p, o4p, _) = vt_run_balanced("{$0=$1*$2; x=$0; printf \"%.2f %.2f %.2f\\n\", $0, x, $1}", "1234567 1.5\n", false, false);
assert!(c4p == 0 && o4p == "1851850.50 1851850.50 1851850.00\n");
// 5. OFMT/CONVFMT formatting, %c, self-assignment, ++$0, and string/numeric comparisons.
let (c5, o5, _) = vt_run_balanced("{OFMT=\"%.2f\"; $0=$1*$2; print $0; print}", "1234567 1.5\n", false, false);
assert!(c5 == 0 && o5 == "1851850.50\n1851850.50\n");
let (c6, o6, _) = vt_run_balanced("{$0=$1*$2; CONVFMT=\"%.1f\"; a[$0]=1; n=split($0, p, \".\"); print $0 \"\", length(), length($0), ($0==\"1851850.5\"), (\"1851850.5\" in a), index($0, \"0.5\"), n, p[1], p[2], ($0 ~ /0\\.5/), tolower($0), toupper($0)}", "1234567 1.5\n", false, false);
assert!(c6 == 0 && o6 == "1851850.5 9 9 1 1 7 2 1851850 5 1 1851850.5 1851850.5\n");
let (c6s, o6s, _) = vt_run_balanced("{$0=$1*$2; CONVFMT=\"%.1f\"; print sub(/0\\.5/, \"X\"), $0}", "1234567 1.5\n", false, false);
assert!(c6s == 0 && o6s == "1 185185X\n");
let (c6c, o6c, _) = vt_run_balanced("BEGIN{FS=\"3\"; CONVFMT=\"%.2f\"; $0=1/3; CONVFMT=\"%.8f\"; print NF}", "", false, false);
assert!(c6c == 0 && o6c == "3\n");
let (c7, o7, _) = vt_run_balanced("{$0=65; printf \"[%c]\\n\", $0}", "x\n", false, false);
assert!(c7 == 0 && o7 == "[A]\n");
let (c8, o8, _) = vt_run_balanced("{$0=9; ++$0; $0=$0; print ($0>9), ($0>\"9\"), ($0==\"10\"), ($0==$1)}", "x\n", false, false);
assert!(c8 == 0 && o8 == "1 0 1 1\n");
// 6. Field rebuild, NF write, and matching sub clear numeric provenance; non-matching sub keeps it.
let (c9, o9, _) = vt_run_balanced("{$0=$1*$2; $1=$1; print ($0>9)}", "5 2\n", false, false);
assert!(c9 == 0 && o9 == "0\n");
let (c10, o10, _) = vt_run_balanced("{$0=$1*$2; NF=NF; print ($0>9)}", "5 2\n", false, false);
assert!(c10 == 0 && o10 == "0\n");
let (c11, o11, _) = vt_run_balanced("{$0=$1*$2; sub(/9/,\"X\"); a=($0>9); sub(/0/,\"0\"); b=($0>9); print a, b}", "5 2\n", false, false);
assert!(c11 == 0 && o11 == "1 0\n");
let (c12, o12, _) = vt_run_balanced("{$0=10; getline; print ($0>9)}", "x\n2\n", false, false);
assert!(c12 == 0 && o12 == "0\n");
// 7. Reusing a global string slot (vm_stg_recspan_inplace) does not lose numeric type.
let (c13, o13, _) = vt_run_balanced("{x=\"abc\" \"def\"; $0=10; x=$0; print (x>9), (x==10)}", "5 2\n", false, false);
assert!(c13 == 0 && o13 == "1 1\n");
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
let (c, o, e) = vt_run_balanced(src, inp, false, false);
assert_eq!(c, 0);
assert_eq!(&*o, AsRef::<str>::as_ref(&want));
assert!(matches!(e, None));
}
// Real empty fields with explicit `-F` (single-byte and regex) stay plain `""` (not uninit),
// including on the `only_k` fallback, while fields past NF compare as uninit.
for (fs, src, inp, want) in [(Str::lit(","), Str::lit("BEGIN { x = 0 } { print ($2 == 0), ($2 == x), ($(1+1) == 0), ($2 == \"\"), ($4 == 0), ($4 == x) }"), Str::lit("a,,c\n"), Str::lit("0 0 0 1 1 1\n")), (Str::lit(","), Str::lit("{ print ($2 == 0) }"), Str::lit("a,,c\n"), Str::lit("0\n")), (Str::lit(","), Str::lit("{ print ($1 == 0) }"), Str::lit(",b\n"), Str::lit("0\n")), (Str::lit(","), Str::lit("{ print ($2 == 0) }"), Str::lit("a,\n"), Str::lit("0\n")), (Str::lit(","), Str::lit("{ print ($4 == 0) }"), Str::lit("a,,c\n"), Str::lit("1\n")), (Str::lit(","), Str::lit("{ print ($1 == 0) }"), Str::lit("\n"), Str::lit("1\n")), (Str::lit("[:,]"), Str::lit("{ print ($2 == 0) }"), Str::lit("a:,c\n"), Str::lit("0\n")), (Str::lit("[:,]"), Str::lit("{ print ($4 == 0) }"), Str::lit("a:,c\n"), Str::lit("1\n"))].iter() {
let (c, o, e) = vt_cli(&[Str::lit("-F"), rt::owned(&fs), rt::owned(&src)], inp);
assert_eq!(c, 0);
assert_eq!(&*o, AsRef::<str>::as_ref(&want));
assert_eq!(&*e, "");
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
let (c, o, e) = vt_run_balanced(src, inp, false, false);
assert_eq!(c, 0);
assert_eq!(&*o, AsRef::<str>::as_ref(&want));
assert!(matches!(e, None));
}
let s32: Str = Str::lit("abcdefghijklmnopqrstuvwxyz012345");
let s40: Str = Str::lit("0123456789abcdefghijklmnopqrstuvwxyzABCD");
assert_eq!(s32.len() as u64, 32);
assert_eq!(s40.len() as u64, 40);
let (c32, o32, e32) = vt_run_balanced(&rt::text(&[&"{ $2 = \"", &s32, &"\"; print $2 }"]), "x y z\n", false, false);
assert_eq!(c32, 0);
assert_eq!(&*o32, &*rt::text(&[&s32, &"\n"]));
assert!(matches!(e32, None));
let (c40, o40, e40) = vt_run_balanced(&rt::text(&[&"{ $2 = \"", &s40, &"\"; print $2 }"]), "x y z\n", false, false);
assert_eq!(c40, 0);
assert_eq!(&*o40, &*rt::text(&[&s40, &"\n"]));
assert!(matches!(e40, None));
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
let _layer_190 = rt::sys::MemFs::provide();
let _layer_191 = rt::sys::stdio::Capture::provide();
let _layer_192 = rt::sys::env::Test::provide();
let _layer_193 = rt::sys::clock::Fixed::provide();
let _layer_194 = rt::sys::process::Test::provide();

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
let res: Result<u8, RuntimeError> = match 'try_188: {
Ok(Ok(match vm.run() { Ok(v) => v, Err(e) => break 'try_188 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
let n_bufs = vm.str_pool.bufs.len() as u64;
let n_free = vm.str_pool.free_ids.len() as u64;
let bal_ok = match 'try_189: {
match vm_verify_str_pool_balanced(&vm) { Ok(v) => v, Err(e) => break 'try_189 Err(e) };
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
let (c1, o1, _) = vt_run_balanced("{ s = s $1 \"\\n\" } END { printf \"%s\", s }", "alpha\nbeta\ngamma\n", false, false);
assert!(c1 == 0 && o1 == "alpha\nbeta\ngamma\n");
// Alias preservation and strnum clearing on multi-operand append (split across rules so LdG reaches Pass 8).
let (c2, o2, _) = vt_run_balanced("{ s = $1; t = s } END { s = s \"\" \"\"; print (t == 1), (s == 1), s, t }", "01\n", false, false);
assert!(c2 == 0 && o2 == "1 0 01 01\n");
let (c3, o3, _) = vt_run_balanced("BEGIN { s = \"a\" \"b\"; t = s } END { s = s \"-\" \"c\"; print s, t }", "", false, false);
assert!(c3 == 0 && o3 == "ab-c ab\n");
// Self-append and self-assignment inside RHS (global).
let (c4, o4, _) = vt_run_balanced("BEGIN { s1 = \"x\" \"y\"; s2 = \"p\" \"q\"; s3 = \"m\" \"n\"; s4 = \"u\" \"v\"; s5 = \"h\" \"i\" } END { s1 = s1 s1; s2 = s2 \":\" s2; s3 = s3 (s3 = \"z\"); s4 = s4 \"-\" (s4 = \"w\"); s5 = s5 (t = s5) \"!\"; print s1, s2, s3, s4, s5, t }", "", false, false);
assert!(c4 == 0 && o4 == "xyxy pq:pq mnz uv-w hihi! hi\n");
let (c5, o5, _) = vt_run_balanced("BEGIN { s = \"a\" \"b\" } END { s = s (s = s \"c\") \"d\"; print s }", "", false, false);
assert!(c5 == 0 && o5 == "ababcd\n");
// Function calls (inlined and non-inlined) reading/mutating s or exiting to END.
let (c6, o6, _) = vt_run_balanced("function peek() { return \"[\" s1 \"]\" } function bump(k) { if (k < 0) return bump(k + 1); s = s \"!\"; return s } BEGIN { s1 = \"a\" \"b\"; s = \"c\" \"d\" } END { s1 = s1 \"-\" peek(); s = s \"-\" bump(0); print s1, s }", "", false, false);
assert!(c6 == 0 && o6 == "ab-[ab] cd-cd!\n");
let (c7, o7, _) = vt_run_balanced("function bail(k) { if (k < 0) return bail(k + 1); exit 0 } BEGIN { s = \"keep\" \"me\" } { s = s \"-\" bail(0) } END { print s }", "1\n", false, false);
assert!(c7 == 0 && o7 == "keepme\n");
// length(s), sub(..., s), and getline s inside RHS.
let (c8, o8, _) = vt_run_balanced("BEGIN { s1 = \"ab\" \"cd\"; s2 = \"ab\" \"ca\" } END { s1 = s1 \":\" length(s1); s2 = s2 \":\" sub(/a/, \"X\", s2); print s1, s2 }", "", false, false);
assert!(c8 == 0 && o8 == "abcd:4 abca:1\n");
let (c9, o9, _) = vt_run_balanced("BEGIN { s = \"old\" \"1\" } { s = s \":\" (getline s); print s }", "x\nnew\n", false, false);
assert!(c9 == 0 && o9 == "old1:1\n");
// CONVFMT interaction when LHS or RHS is numeric.
let (c10, o10, _) = vt_run_balanced("BEGIN { s = 1.25; t = 1.25; CONVFMT = \"%.1f\" } END { s = s \":\" 3.75; t = t \":\" (CONVFMT = \"%.3f\") \":\" 2.5; print s, t }", "", false, false);
assert!(c10 == 0 && o10 == "1.2:3.8 1.2:%.3f:2.500\n");
// Inlined and non-inlined local appends, including self-append and alias.
let (c11, o11, _) = vt_run_balanced("function join_in(n,  i, r) { for (i = 1; i <= n; i++) r = r a[i]; return r } function join_sep(arr, n, sep,  i, r) { r = arr[1]; for (i = 2; i <= n; i++) r = r sep arr[i]; return r } function join_rec(n, sep,  i, r) { if (n < 0) return join_rec(n + 1, sep); for (i = 1; i <= n; i++) r = r sep a[i]; return r } function self_in(x,  i, r, t) { r = x \"1\"; t = r; while (i < 1) { r = r \":\" r; i = 1 } return r \"/\" t } function self_rec(n, x,  i, r) { if (n < 0) return self_rec(n + 1, x); r = x \"1\"; for (i = 0; i < 1; i++) r = r \":\" length(r) \":\" r; return r } { a[NR] = $1 } END { print join_in(NR), join_sep(a, NR, \",\"), join_rec(NR, \"-\"), self_in(\"k\"), self_rec(0, \"k\") }", "10\n20\n30\n", false, false);
assert!(c11 == 0 && o11 == "102030 10,20,30 -10-20-30 k1:k1/k1 k1:2:k1\n");
// Trapping RHS after a moved load aborts cleanly, skips END, and keeps StrPool balanced.
let (c13, o13, e13) = vt_run_balanced("{ s = s \":\" (1 / $1) } END { print \"END:\", s }", "1\n0\n", false, false);
assert!(c13 == 2 && o13 == "" && matches!(e13, Some(_)));
Ok(())
});
}
