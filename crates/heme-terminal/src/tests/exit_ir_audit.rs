//! `pkg/terminal/exit_ir_audit_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bulk::*;
#[allow(unused_imports)]
use crate::tests_caps_encoder::*;
#[allow(unused_imports)]
use crate::tests_clip::*;
#[allow(unused_imports)]
use crate::tests_color_caps_parity::*;
#[allow(unused_imports)]
use crate::tests_decode::*;
#[allow(unused_imports)]
use crate::tests_diff::*;
#[allow(unused_imports)]
use crate::tests_encode_parity::*;
#[allow(unused_imports)]
use crate::tests_encode::*;
#[allow(unused_imports)]
use crate::tests_exit_signal_r7::*;
#[allow(unused_imports)]
use crate::tests_grid_draw::*;
#[allow(unused_imports)]
use crate::tests_grid::*;
#[allow(unused_imports)]
use crate::tests_ground::*;
#[allow(unused_imports)]
use crate::tests_host_modes::*;
#[allow(unused_imports)]
use crate::tests_host::*;
#[allow(unused_imports)]
use crate::tests_inline::*;
#[allow(unused_imports)]
use crate::tests_input_options::*;
#[allow(unused_imports)]
use crate::tests_input::*;
#[allow(unused_imports)]
use crate::tests_opentui_conformance::*;
#[allow(unused_imports)]
use crate::tests_palette::*;
#[allow(unused_imports)]
use crate::tests_r11::*;
#[allow(unused_imports)]
use crate::tests_r12::*;
#[allow(unused_imports)]
use crate::tests_r7::*;
#[allow(unused_imports)]
use crate::tests_resize_reuse::*;
#[allow(unused_imports)]
use crate::tests_sanitize::*;
#[allow(unused_imports)]
use crate::tests_screen_r7::*;
#[allow(unused_imports)]
use crate::tests_screen::*;
#[allow(unused_imports)]
use crate::tests_scroll::*;
#[allow(unused_imports)]
use crate::tests_split_scrollback::*;
#[allow(unused_imports)]
use crate::tests_subcell::*;
#[allow(unused_imports)]
use crate::tests_torture::*;
#[allow(unused_imports)]
use crate::tests_tty::*;
#[allow(unused_imports)]
use crate::tests_wake::*;
#[allow(unused_imports)]
use crate::tests_win_console::*;

pub(crate) fn eia_read_file(path: &str) -> Option<Str> {
rt::sys::fs::read_text(path).ok()
}

pub(crate) fn eia_has_forbidden_legacy(ir: &str) -> bool {
ir.contains("@blood_on_abnormal_exit(") || ir.contains("@blood_exit_step(") || ir.contains("@blood_finish_exit(") || ir.contains("@blood_clear_abnormal_exit(") || ir.contains("@blood_enter_raw(") || ir.contains("@blood_abort_enter(") || ir.contains("@blood_term_write_bounded(") || ir.contains("@blood_term_step_for(") || ir.contains("@blood_term_set_prop_for(") || ir.contains("@blood_term_finish_for(") || ir.contains("@blood_term_resume_err(") || ir.contains("@blood_term_resume_err_for(") || ir.contains("@blood_term_resume_err_for_wait(") || ir.contains("@blood_term_owns_out_fd(") || ir.contains("@blood_term_take_resumed(") || ir.contains("@blood_term_wait_watch_tty(") || ir.contains("@blood_term_write_owned_once(") || ir.contains("@blood_term_read_owned_once(") || ir.contains("@blood_term_replay_resume(")
}

pub(crate) fn eia_is_hidden_hook_def(line: &str, sym: &str) -> bool {
line.starts_with(&*rt::text(&[&"define hidden ccc void @", &sym, &"("])) || line.starts_with(&*rt::text(&[&"define hidden void @", &sym, &"("])) || line.starts_with(&*rt::text(&[&"define hidden dso_local ccc void @", &sym, &"("])) || line.starts_with(&*rt::text(&[&"define hidden dso_local void @", &sym, &"("]))
}

pub(crate) fn eia_line_has_forbidden_call(line: &str, check_traps: bool) -> bool {
if line.contains("@llvm.threadlocal.address") && !line.contains("@__errno_location") && !line.contains("@__error") {
return true;
}
if line.contains("@malloc(") || line.contains("@calloc(") || line.contains("@realloc(") || line.contains("@free(") || line.contains("@rt_alloc(") || line.contains("@rt_free(") || line.contains("@rt_alloc_host(") || line.contains("@rt_free_host(") {
return true;
}
if line.contains("@setjmp(") || line.contains("@_setjmp(") || line.contains("@sigsetjmp(") || line.contains("@__sigsetjmp(") {
return true;
}
if line.contains("@pthread_mutex_") || line.contains("@os_sync_wait_on_address") || line.contains("@os_sync_wake_by_address_") || line.contains("@__ulock_") || line.contains("@syscall(") || line.contains("@mmap(") || line.contains("@munmap(") || line.contains("@sched_yield(") {
return true;
}
if check_traps && (line.contains("@__blood_trap_") || line.contains("@__blood_rt_trap") || line.contains("@llvm.trap(")) {
return true;
}
false
}

pub(crate) fn eia_copy_ascii(s: &str, from: u64, to: u64) -> Str {
let mut out: Str = Str::with_capacity((if to > from {
to - from
} else {
0
}) as usize);
let mut i: u64 = from;
while i < to && i < s.len() as u64 {
let b: u8 = s.as_bytes()[i as usize];
if b < 128 {
rt::text::push_byte(&mut out, b);
}
i = i + 1;
}
out
}

pub(crate) fn eia_is_sym_stop(b: u8) -> bool {
b == 40 || b == 41 || b == 44 || b == 32 || b == 9 || b == 13 || b == 10
}

/// Reads an LLVM `@name(` or `@"name"(` identifier starting at `at` (which points at `@`).
/// Returns `Some((name, next_pos))` iff the identifier is immediately followed by `(`.
pub(crate) fn eia_read_called_sym(line: &str, at: u64) -> Option<(Str, u64)> {
let n: u64 = line.len() as u64;
if at + 1 >= n {
return None;
}
if line.as_bytes()[(at + 1) as usize] == 34 {
let mut j: u64 = at + 2;
while j < n && line.as_bytes()[j as usize] != 34 {
j = j + 1;
}
if j + 1 >= n || line.as_bytes()[(j + 1) as usize] != b'(' {
return None;
}
Some((eia_copy_ascii(line, at + 2, j), j + 2))
} else {
let mut j: u64 = at + 1;
while j < n && !eia_is_sym_stop(line.as_bytes()[j as usize]) {
j = j + 1;
}
if j == at + 1 || j >= n || line.as_bytes()[j as usize] != b'(' {
return None;
}
Some((eia_copy_ascii(line, at + 1, j), j + 1))
}
}

pub(crate) fn eia_extract_define_name(line: &str) -> Option<Str> {
let n: u64 = line.len() as u64;
let mut i: u64 = 0;
while i < n {
if line.as_bytes()[i as usize] == 64 {
match eia_read_called_sym(line, i) {
Some((name, _)) => {
return Some(name);
},
None => {},
}
}
i = i + 1;
}
None
}

pub(crate) fn eia_call_start(line: &str) -> Option<u64> {
match rt::text::find_sub_in(line, 0, line.len() as u64, "call ") {
Some(pos) => Some(pos + 5),
None => match rt::text::find_sub_in(line, 0, line.len() as u64, "invoke ") {
Some(pos) => Some(pos + 7),
None => None,
},
}
}

pub(crate) fn eia_collect_callees(line: &str, check_traps: bool, out: &mut Vec<Str>) {
let Some(start) = eia_call_start(line) else {
return;
};
let mut i: u64 = start;
let n: u64 = line.len() as u64;
while i < n {
if line.as_bytes()[i as usize] == 64 {
match eia_read_called_sym(line, i) {
Some((callee, next_i)) => {
if check_traps || !callee.starts_with("__blood_trap_") {
out.push(callee);
}
i = next_i;
continue;
},
None => {},
}
}
i = i + 1;
}
}

#[derive(Clone, Debug)]
pub(crate) struct EiaGraph {
pub(crate) ids: Map<Str, u64>,
pub(crate) bad: Vec<bool>,
pub(crate) callees: Vec<Vec<Str>>,
pub(crate) saw_sig: bool,
pub(crate) saw_cont: bool,
pub(crate) saw_sync: bool,
pub(crate) saw_async: bool,
}

pub(crate) fn eia_graph_new() -> EiaGraph {
EiaGraph { ids: rt::Map::<Str, u64>::new(), bad: Vec::new(), callees: Vec::new(), saw_sig: false, saw_cont: false, saw_sync: false, saw_async: false }
}

pub(crate) fn eia_ingest_ir(g: &mut EiaGraph, ir: &str, check_traps: bool) -> bool {
if eia_has_forbidden_legacy(ir) {
return false;
}
let mut cur_idx: Option<u64> = None;
for line in rt::text::lines(ir).iter() {
if matches!(cur_idx, None) {
if !line.starts_with("define ") {
continue;
}
if line.starts_with("define weak ") || line.starts_with("define weak_odr ") {
continue;
}
let Some(name) = eia_extract_define_name(line) else {
continue;
};
if name == "blood_term_on_signal" {
if !eia_is_hidden_hook_def(line, &name) {
return false;
}
g.saw_sig = true;
} else if name == "blood_term_on_sigcont" {
if !eia_is_hidden_hook_def(line, &name) {
return false;
}
g.saw_cont = true;
} else if name == "blood_restore_abnormal_exit" {
if !eia_is_hidden_hook_def(line, &name) {
return false;
}
g.saw_sync = true;
} else if name == "blood_restore_abnormal_exit_async" {
if !eia_is_hidden_hook_def(line, &name) {
return false;
}
g.saw_async = true;
}
let idx: u64 = g.bad.len() as u64;
g.ids.insert(name, idx);
g.bad.push(false);
g.callees.push(Vec::new());
cur_idx = Some(idx);
} else if line.starts_with("}") {
cur_idx = None;
} else {
let Some(idx) = cur_idx else {
continue;
};
if eia_line_has_forbidden_call(line, check_traps) {
g.bad[idx as usize] = true;
}
eia_collect_callees(line, check_traps, &mut g.callees[idx as usize]);
}
}
true
}

pub(crate) fn eia_graph_verify(g: &EiaGraph, check_traps: bool) -> bool {
if !(g.saw_sig && g.saw_cont && g.saw_sync && g.saw_async) {
return false;
}
let roots: [Str; 3] = [Str::lit("blood_term_on_signal"), Str::lit("blood_term_on_sigcont"), Str::lit("blood_restore_abnormal_exit_async")];
let mut visited: Set<Str> = rt::Set::<Str>::new();
let mut stack: Vec<Str> = Vec::new();
for r in 0u64..3 {
stack.push(roots[r as usize].clone());
}
while !stack.is_empty() {
let fn_name: Str = match stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => {
break;
}, };
if visited.contains(&fn_name.clone()) {
continue;
}
let _ = visited.insert(fn_name.clone());
if !check_traps && fn_name.starts_with("__blood_trap_") {
continue;
}
let Some(idx) = g.ids.get_cloned_str(&fn_name) else {
continue;
};
if g.bad[idx as usize] {
return false;
}
let n_cal: u64 = g.callees[idx as usize].len() as u64;
let mut c: u64 = 0;
while c < n_cal {
let cal: Str = g.callees[idx as usize][c as usize].clone();
if !visited.contains(&cal.clone()) {
stack.push(cal);
}
c = c + 1;
}
}
true
}

pub(crate) fn eia_check_ir_texts(texts: &[Str], check_traps: bool) -> bool {
if texts.is_empty() {
return false;
}
let mut g: EiaGraph = eia_graph_new();
let mut i: u64 = 0;
while i < texts.len() as u64 {
if !eia_ingest_ir(&mut g, &texts[i as usize], check_traps) {
return false;
}
i = i + 1;
}
eia_graph_verify(&g, check_traps)
}

pub(crate) fn eia_check_repo_sources_at(pkg_path: &str) -> bool {
let Some(pkg_txt) = eia_read_file(pkg_path) else {
return false;
};
if pkg_txt.contains("exit.c") || pkg_txt.contains("c_sources") {
return false;
}
if !pkg_txt.contains("\"blood_term_wake\"") {
return false;
}
if pkg_txt.contains("blood_enter_raw") || pkg_txt.contains("blood_abort_enter") {
return false;
}
let dir_entries: Vec<DirEntry> = match rt::sys::fs::list("pkg/terminal") { Ok(v) => v, Err(IoError { .. }) => {
return false;
}, };
for ent in dir_entries.iter() {
if ent.name.ends_with(".c") || ent.name.ends_with(".h") {
return false;
}
}
let all_files: [Str; 5] = [Str::lit("std/rt/term_exit/abi.blood"), Str::lit("std/rt/term_exit/state.blood"), Str::lit("std/rt/term_exit/io.blood"), Str::lit("std/rt/term_exit/signal.blood"), Str::lit("std/rt/term_exit/api.blood")];
for i in 0u64..5 {
let Some(src) = eia_read_file(&all_files[i as usize]) else {
return false;
};
if src.contains("std.Unsafe") || src.contains(".copy()") || src.contains("current_tid(") || src.contains("host_cpu(") {
return false;
}
}
let Some(sig_src) = eia_read_file("std/rt/term_exit/signal.blood") else {
return false;
};
if !sig_src.contains("@c_fn(\"blood_term_on_signal\", signal_safe: true)") {
return false;
}
if !sig_src.contains("@c_fn(\"blood_term_on_sigcont\", signal_safe: true)") {
return false;
}
let Some(twx_src) = eia_read_file("std/rt/term_exit/win_exit.blood") else {
return false;
};
if !twx_src.contains("@c_fn(\"blood_restore_abnormal_exit\", signal_safe: true)") {
return false;
}
if !twx_src.contains("@c_fn(\"blood_restore_abnormal_exit_async\", signal_safe: true)") {
return false;
}
if twx_src.contains("@target(os: \"windows\")\n@c_fn(\"blood_restore_abnormal_exit") {
return false;
}
if twx_src.contains("@target(os = \"windows\")\n@c_fn(\"blood_restore_abnormal_exit") {
return false;
}
true
}

pub(crate) fn eia_check_ir_dir(dir: &str, check_traps: bool) -> bool {
if dir.is_empty() {
return false;
}
let entries: Vec<DirEntry> = match rt::sys::fs::list(dir) { Ok(v) => v, Err(IoError { .. }) => {
return false;
}, };
let mut g: EiaGraph = eia_graph_new();
let mut saw_ll: u64 = 0;
for ent in entries.iter() {
let name = &ent.name;
if !name.ends_with(".ll") {
continue;
}
saw_ll = saw_ll + 1;
let Some(ir) = eia_read_file(&rt::text(&[&dir, &"/", &name])) else {
return false;
};
if !eia_ingest_ir(&mut g, &ir, check_traps) {
return false;
}
}
saw_ll > 0 && eia_graph_verify(&g, check_traps)
}

#[test]
#[ignore = "reads the LLVM IR that the compiler of Blood writes for its own sources; there is none of this crate"]
fn exit_ir_audit_pkg_terminal_has_zero_c_files_and_std_rt_term_exit_keeps_signal_safe_hygiene() {
rt::testing::check(|| {
let ok: bool = {
let _layer_14 = rt::sys::SystemFs::provide();

eia_check_repo_sources_at("pkg/terminal/package.blood")
};
assert!(ok);
Ok(())
});
}

pub(crate) fn eia_check_one(a: &str, check_traps: bool) -> bool {
let mut g: EiaGraph = eia_graph_new();
if !eia_ingest_ir(&mut g, a, check_traps) {
return false;
}
eia_graph_verify(&g, check_traps)
}

pub(crate) fn eia_check_pair(a: &str, b: &str, check_traps: bool) -> bool {
let mut g: EiaGraph = eia_graph_new();
if !eia_ingest_ir(&mut g, a, check_traps) {
return false;
}
if !eia_ingest_ir(&mut g, b, check_traps) {
return false;
}
eia_graph_verify(&g, check_traps)
}

#[test]
fn exit_ir_audit_negative_fixtures_catch_missing_inputs_wrong_cc_direct_mmap_and_transitive_unsafe_callees() {
rt::testing::check(|| {
let fs_neg_ok: bool = {
let _layer_15 = rt::sys::SystemFs::provide();

!eia_check_repo_sources_at("pkg/terminal/__does_not_exist__.blood") && !eia_check_ir_dir("", true) && !eia_check_ir_dir("pkg/terminal/__no_such_ir_dir__", true) && !eia_check_ir_dir("pkg/terminal", true)
};
assert!(fs_neg_ok);
let valid_s0: Str = Str::lit("define hidden ccc void @blood_term_on_signal(i32 %s, i64 %i, i64 %u) {\n  call fastcc void @\"std.rt.te_helper\"()\n  ret void\n}\ndefine hidden void @blood_term_on_sigcont(i32 %s) {\n  ret void\n}\ndefine hidden ccc void @blood_restore_abnormal_exit() {\n  call ptr @malloc(i64 16)\n  ret void\n}\ndefine hidden void @blood_restore_abnormal_exit_async() {\n  ret void\n}\n");
let valid_s1: Str = Str::lit("define internal fastcc void @\"std.rt.te_helper\"() {\n  ret void\n}\n");
assert!(eia_check_pair(&valid_s0, &valid_s1, true));
// Direct @mmap inside root
let direct_mmap: Str = Str::lit("define hidden ccc void @blood_term_on_signal() {\n  %p = call ptr @mmap(ptr null, i64 4096)\n  ret void\n}\ndefine hidden void @blood_term_on_sigcont() {\n  ret void\n}\ndefine hidden void @blood_restore_abnormal_exit() {\n  ret void\n}\ndefine hidden void @blood_restore_abnormal_exit_async() {\n  ret void\n}\n");
assert!(!eia_check_one(&direct_mmap, true));
// Cross-shard transitive @malloc / @mmap / @os_sync_* / @syscall / @sched_yield / @sigsetjmp
assert!(!eia_check_pair(&valid_s0, "define internal fastcc void @\"std.rt.te_helper\"() {\n  %p = call ptr @malloc(i64 8)\n  ret void\n}\n", true));
assert!(!eia_check_pair(&valid_s0, "define internal fastcc void @\"std.rt.te_helper\"() {\n  %p = call ptr @mmap(ptr null, i64 4096)\n  ret void\n}\n", true));
let hdr = "define internal fastcc void @\"std.rt.te_helper\"() {\n";
let wait_call = "  %r = call i32 @os_sync_wait_on_address(ptr null, i64 0, i64 4, i32 0)\n";
let wait_to_call = "  %r = call i32 @os_sync_wait_on_address_with_timeout(ptr null)\n";
let wake_call = "  %r = call i32 @os_sync_wake_by_address_any(ptr null, i64 4, i32 0)\n";
let ulock_call = "  %r = call i32 @__ulock_wait(i32 1, ptr null, i64 0, i32 0)\n";
assert!(!eia_check_pair(&valid_s0, &rt::text(&[&hdr, &wait_call, &"  ret void\n}\n"]), true));
assert!(!eia_check_pair(&valid_s0, &rt::text(&[&hdr, &wait_to_call, &"  ret void\n}\n"]), true));
assert!(!eia_check_pair(&valid_s0, &rt::text(&[&hdr, &wake_call, &"  ret void\n}\n"]), true));
assert!(!eia_check_pair(&valid_s0, &rt::text(&[&hdr, &ulock_call, &"  ret void\n}\n"]), true));
assert!(!eia_check_pair(&valid_s0, "define internal fastcc void @\"std.rt.te_helper\"() {\n  %r = call i64 @syscall(i64 202)\n  ret void\n}\n", true));
assert!(!eia_check_pair(&valid_s0, "define internal fastcc void @\"std.rt.te_helper\"() {\n  %r = call i32 @sched_yield()\n  ret void\n}\n", true));
assert!(!eia_check_pair(&valid_s0, "define internal fastcc void @\"std.rt.te_helper\"() {\n  %r = call i32 @sigsetjmp(ptr null, i32 0)\n  ret void\n}\n", true));
assert!(!eia_check_pair(&valid_s0, "define internal fastcc void @\"std.rt.te_helper\"() {\n  %p = call ptr @llvm.threadlocal.address.p0(ptr @foo)\n  ret void\n}\n", true));
// Transitive traps caught when check_traps == true, skipped when false (raw pre-opt)
let trap_s1: Str = Str::lit("define internal fastcc void @\"std.rt.te_helper\"() {\n  call void @__blood_trap_bounds(i64 0, i64 0)\n  ret void\n}\n");
let llvm_trap_s1: Str = Str::lit("define internal fastcc void @\"std.rt.te_helper\"() {\n  call void @llvm.trap()\n  ret void\n}\n");
assert!(!eia_check_pair(&valid_s0, &trap_s1, true));
assert!(!eia_check_pair(&valid_s0, &llvm_trap_s1, true));
assert!(eia_check_pair(&valid_s0, &trap_s1, false));
// Wrong calling conventions or missing `hidden` or missing root
let bad_fastcc: Str = Str::lit("define hidden fastcc void @blood_term_on_signal() {\n  ret void\n}\ndefine hidden void @blood_term_on_sigcont() {\n  ret void\n}\ndefine hidden void @blood_restore_abnormal_exit() {\n  ret void\n}\ndefine hidden void @blood_restore_abnormal_exit_async() {\n  ret void\n}\n");
let bad_tailcc: Str = Str::lit("define hidden void @blood_term_on_signal() {\n  ret void\n}\ndefine hidden tailcc void @blood_term_on_sigcont() {\n  ret void\n}\ndefine hidden void @blood_restore_abnormal_exit() {\n  ret void\n}\ndefine hidden void @blood_restore_abnormal_exit_async() {\n  ret void\n}\n");
let bad_coldcc: Str = Str::lit("define hidden void @blood_term_on_signal() {\n  ret void\n}\ndefine hidden void @blood_term_on_sigcont() {\n  ret void\n}\ndefine hidden void @blood_restore_abnormal_exit() {\n  ret void\n}\ndefine hidden coldcc void @blood_restore_abnormal_exit_async() {\n  ret void\n}\n");
let bad_vis: Str = Str::lit("define void @blood_term_on_signal() {\n  ret void\n}\ndefine hidden void @blood_term_on_sigcont() {\n  ret void\n}\ndefine hidden void @blood_restore_abnormal_exit() {\n  ret void\n}\ndefine hidden void @blood_restore_abnormal_exit_async() {\n  ret void\n}\n");
let missing_root: Str = Str::lit("define hidden void @blood_term_on_signal() {\n  ret void\n}\ndefine hidden void @blood_term_on_sigcont() {\n  ret void\n}\n");
assert!(!eia_check_one(&bad_fastcc, true));
assert!(!eia_check_one(&bad_tailcc, true));
assert!(!eia_check_one(&bad_coldcc, true));
assert!(!eia_check_one(&bad_vis, true));
let weak_stub: Str = Str::lit("define weak void @blood_restore_abnormal_exit() {\n  ret void\n}\ndefine weak void @blood_restore_abnormal_exit_async() {\n  ret void\n}\n");
let weak_only: Str = Str::lit("define hidden void @blood_term_on_signal() {\n  ret void\n}\ndefine hidden void @blood_term_on_sigcont() {\n  ret void\n}\ndefine weak void @blood_restore_abnormal_exit() {\n  ret void\n}\ndefine weak void @blood_restore_abnormal_exit_async() {\n  ret void\n}\n");
assert!(eia_check_pair(&valid_s0, &weak_stub, true));
assert!(eia_check_pair(&weak_stub, &valid_s0, true));
assert!(!eia_check_one(&weak_only, true));
assert!(!eia_check_one(&missing_root, true));
assert!(!eia_check_ir_texts(&[], true));
Ok(())
});
}

#[test]
fn exit_ir_audit_posix_query_helpers_return_clean_baseline_values() {
rt::testing::check(|| {
let ok = {
rt::os::term_exit_resume_err() == 0 && rt::os::term_exit_take_resumed() == 0 && rt::os::term_exit_owns_out_fd(9999) == 0 && rt::os::term_exit_finish_for(9999, 0) == 0 && rt::os::term_exit_resume_err_for(9999) == 0 && rt::os::term_exit_resume_err_for_wait(9999, -1) == 0 && rt::os::term_exit_wait_watch_tty(9999, -1, -1, -1) == 1 && rt::os::term_exit_replay_resume() == libc::EINVAL
};
assert!(ok);
Ok(())
});
}

#[test]
fn exit_ir_audit_opt_in_emitted_llvm_ir_directory_satisfies_transitive_async_signal_contract() {
rt::testing::check(|| {
let ok = {
{
let _layer_16 = rt::sys::SystemEnv::provide();
let _layer_17 = rt::sys::SystemFs::provide();

match rt::sys::env::var("BLOOD_TERM_EXIT_IR_DIR") {
Some(dir) => {
let check_traps = rt::sys::env::var("BLOOD_TERM_EXIT_IR_OPT") == Some(Str::lit("1"));
eia_check_ir_dir(&dir, check_traps)
},
None => true,
}
}
};
assert!(ok);
Ok(())
});
}
