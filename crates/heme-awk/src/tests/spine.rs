//! `apps/bawk2/spine_tests.blood`.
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
use crate::tests_streams::*;
#[allow(unused_imports)]
use crate::tests_value_parity::*;
#[allow(unused_imports)]
use crate::tests_vm::*;

pub(crate) fn mk_bytes(s: &str) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
rt::push_bytes(&mut b, s.as_bytes());
b
}

pub(crate) fn mk_slice_bytes(xs: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(xs.len());
rt::push_bytes(&mut b, xs);
b
}

pub(crate) fn run_cli(args: &[Str]) -> (u8, Str) {
{
let _layer_2 = rt::sys::fs::Empty::provide();
let _layer_3 = rt::sys::stdio::Capture::provide();
let _layer_4 = rt::sys::env::Test::provide();
let _layer_5 = rt::sys::clock::Fixed::provide();
let _layer_6 = rt::sys::process::Test::provide();
let _layer_7 = rt::sys::random::Fixed::provide();

let mut raw: Vec<Bytes> = Vec::new();
for i in 0..args.len() as u64 {
raw.push(mk_bytes(&args[i as usize]));
}
let code: u8 = exec_raw_args(b"bawk2", &raw);
let out_vec: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let out_str: Str = rt::text::from_utf8_lossy(&out_vec);
(code, out_str)
}
}

/// Verifies reference-count balance across every dynamic slot in `p`.
/// Saturated slots (`refs == u32.MAX`) are immortal and permit `reachable >= 0`.
pub(crate) fn assert_str_pool_balanced(p: &StrPool, reachable: &[u32], allow_immortal: bool) -> Result<(), RuntimeError> {
if p.bufs.len() != p.refs.len() {
return Err(RuntimeError { msg: Str::lit("str pool bufs/refs length mismatch"), safe: false });
}
if p.hashes.len() != p.refs.len() {
return Err(RuntimeError { msg: Str::lit("str pool hashes/refs length mismatch"), safe: false });
}
if reachable.len() != p.refs.len() {
return Err(RuntimeError { msg: Str::lit("str pool reachable length mismatch"), safe: false });
}
let mut immortals: u64 = 0;
for i in 0..p.refs.len() as u64 {
let rc = p.refs[i as usize];
if rc == u32::MAX {
immortals += 1;
if !allow_immortal {
return Err(RuntimeError { msg: Str::lit("unexpected immortal string slot"), safe: false });
}
} else if rc != reachable[i as usize] {
return Err(RuntimeError { msg: Str::lit("str pool reference count mismatch"), safe: false });
}
}
if immortals != p.immortal_count {
return Err(RuntimeError { msg: Str::lit("str pool immortal_count mismatch"), safe: false });
}
for &raw in p.free_ids.iter() {
let fid = raw as u64;
if fid >= p.refs.len() as u64 || p.refs[fid as usize] != 0 {
return Err(RuntimeError { msg: Str::lit("str pool free_ids contains live slot"), safe: false });
}
}
Ok(())
}

#[test]
fn val_and_instr_layouts_and_op_u8_tag_round_trip() {
rt::testing::check(|| {
assert_eq!(std::mem::size_of::<Val>() as u64, 16);
assert_eq!(std::mem::align_of::<Val>() as u64, 8);
assert_eq!(std::mem::size_of::<Instr>() as u64, 8);
assert_eq!(OP_COUNT, 68);
let mut count: u32 = 0;
for raw in 0u64..256 {
let t: u8 = raw as u8;
match Op::from_u8_tag(t) {
Some(op) => {
assert_eq!(op.bytecode_tag(), t);
assert!(raw < 68);
count += 1;
},
None => {
assert!(raw >= 68);
},
}
}
assert_eq!(count, OP_COUNT);
assert_eq!(Op::Nop.bytecode_tag(), 0);
assert_eq!(Op::CallBuiltin.bytecode_tag(), 67);
assert_eq!(neg_f64(0.0).to_bits(), (1u64 << 63));
assert_eq!(neg_f64(neg_f64(0.0)).to_bits(), 0);
assert!(Val::num(-0.0).is_float());
assert!(Val::num(42.0).is_int() && Val::num(42.0).as_i64() == 42);
Ok(())
});
}

#[test]
fn strpool_retain_release_cow_self_concat_move_slot_and_immortal_saturation() {
rt::testing::check(|| {
let mut pool: StrPool = StrPool::new();
let const_blob: Bytes = mk_bytes("a");
let spans: Vec<ByteSpan> = vec![ByteSpan { off: 0, len: 0 }, ByteSpan { off: 0, len: 1 }];
let c_a: StrId = StrId::from_const(1);
// Unique allocation + retain/release + free-list reuse.
let mut s: Val = materialize_bytes(&mut pool, b"hi", false)?;
assert!(s.is_str());
let s_id: StrId = s.str_id();
assert!(s_id.is_dyn() && pool.refs[s_id.index() as usize] == 1);
// Shared CoW: t = s; s = s "a" leaves t untouched and releases old s once.
let mut t: Val = copy_slot(&mut pool, s);
assert_eq!(pool.refs[s_id.index() as usize], 2);
let moved_s: Val = move_slot(&mut s);
assert!(s.is_uninit());
let forked_id: StrId = pool.concat_ids(&const_blob, &spans, None, None, moved_s.str_id(), c_a, true)?;
assert!(forked_id != s_id);
s = Val::str_val(forked_id);
assert_eq!(pool.refs[s_id.index() as usize], 1);
assert_eq!(pool.refs[forked_id.index() as usize], 1);
assert!(pool.dyn_slice(t.str_id()) == b"hi");
assert!(pool.dyn_slice(s.str_id()) == b"hia");
// Unique in-place concat reuses forked_id.
let moved_s2: Val = move_slot(&mut s);
let in_place_id: StrId = pool.concat_ids(&const_blob, &spans, None, None, moved_s2.str_id(), c_a, true)?;
assert!(in_place_id == forked_id);
s = Val::str_val(in_place_id);
assert!(pool.dyn_slice(s.str_id()) == b"hiaa");
// Self-concat: t = t t forks safely.
let moved_t: Val = move_slot(&mut t);
let tid: StrId = moved_t.str_id();
let doubled_id: StrId = pool.concat_ids(&const_blob, &spans, None, None, tid, tid, true)?;
t = Val::str_val(doubled_id);
assert!(pool.dyn_slice(t.str_id()) == b"hihi");
assert_eq!(pool.refs[tid.index() as usize], 0);
// Cross-slot dyn + dyn in-place concat (std.mem.replace path).
let moved_s3: Val = move_slot(&mut s);
let joined_id: StrId = pool.concat_ids(&const_blob, &spans, None, None, moved_s3.str_id(), t.str_id(), true)?;
assert!(joined_id == in_place_id);
s = Val::str_val(joined_id);
assert!(pool.dyn_slice(s.str_id()) == b"hiaahihi");
// Drop s and t and verify balance.
drop_slot(&mut pool, &mut s);
drop_slot(&mut pool, &mut t);
let zeros: Vec<u32> = vec![0; pool.refs.len()];
assert_str_pool_balanced(&pool, &zeros, false)?;
// Immortal saturation permits reachable == 0 when allow_immortal is true.
let imm: StrId = pool.alloc_bytes(b"forever")?;
let iidx: u64 = imm.index();
pool.refs[iidx as usize] = u32::MAX - 1;
pool.retain(imm);
assert_eq!(pool.refs[iidx as usize], u32::MAX);
assert_eq!(pool.immortal_count, 1);
pool.release(imm);
assert_eq!(pool.refs[iidx as usize], u32::MAX);
let reach0: Vec<u32> = vec![0; pool.refs.len()];
assert_str_pool_balanced(&pool, &reach0, true)?;
let strict_failed: bool = match 'try_11: {
match assert_str_pool_balanced(&pool, &reach0, false) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
assert!(strict_failed);
Ok(())
});
}

#[test]
fn utf_index_empty_utf_8_malformed_byte_and_linear_periodic_search() {
rt::testing::check(|| {
assert_eq!(utf_index(b"", b"", Encoding::Utf8), 1);
assert_eq!(utf_index(b"", b"", Encoding::Single), 1);
assert_eq!(utf_index(b"abc", b"", Encoding::Utf8), 1);
assert_eq!(utf_index(b"", b"a", Encoding::Utf8), 0);
// "café": 'c'(1) 'a'(2) 'f'(3) 'é'(4) in UTF-8; 5 bytes in Single.
let cafe: Bytes = mk_slice_bytes(&[b'c', b'a', b'f', 0xc3, 0xa9]);
let e_acute: Bytes = mk_slice_bytes(&[0xc3, 0xa9]);
assert_eq!(utf_char_len(&cafe, Encoding::Utf8), 4);
assert_eq!(utf_char_len(&cafe, Encoding::Single), 5);
assert_eq!(utf_index(&cafe, &e_acute, Encoding::Utf8), 4);
// Malformed byte 0xff is counted as one isolated character unit.
let bad: Bytes = mk_slice_bytes(&[b'a', 0xff, 0xc3, 0xa9, b'z']);
let ff: Bytes = mk_slice_bytes(&[0xff]);
let cont: Bytes = mk_slice_bytes(&[0xa9]);
assert_eq!(utf_char_len(&bad, Encoding::Utf8), 4);
assert_eq!(utf_index(&bad, &ff, Encoding::Utf8), 2);
assert_eq!(utf_index(&bad, &e_acute, Encoding::Utf8), 3);
assert_eq!(utf_index(&bad, b"z", Encoding::Utf8), 4);
// Continuation byte inside valid 'é' is NOT a character boundary in UTF-8 mode.
assert_eq!(utf_index(&bad, &cont, Encoding::Utf8), 0);
// Periodic adversarial haystack: "a" * 20000 + "b", needle: "a" * 10000 + "b".
let mut hay: Bytes = Bytes::with_capacity(20001);
for _ in 0u64..20000 {
rt::push_byte(&mut hay, b'a');
}
rt::push_byte(&mut hay, b'b');
let mut needle: Bytes = Bytes::with_capacity(10001);
for _ in 0u64..10000 {
rt::push_byte(&mut needle, b'a');
}
rt::push_byte(&mut needle, b'b');
let mut miss: Bytes = Bytes::with_capacity(10001);
for _ in 0u64..10000 {
rt::push_byte(&mut miss, b'a');
}
rt::push_byte(&mut miss, b'c');
assert_eq!(utf_index(&hay, &needle, Encoding::Single), 10001);
assert_eq!(utf_index(&hay, &miss, Encoding::Single), 0);
assert_eq!(utf_index(&hay, &needle, Encoding::Utf8), 10001);
Ok(())
});
}

#[test]
fn lexer_handles_funccallident_posix_func_regex_brackets_escapes_and_operators() {
rt::testing::check(|| {
let mut lx: Lexer = Lexer::new(mk_bytes("f(1) f (1) >= !~ func next nextfile \"\\101\\x42\""), false, Encoding::Utf8);
assert!(lx.next_token()?.kind == TokKind::FuncCallIdent);
assert!(lx.next_token()?.kind == TokKind::LParen);
assert!(lx.next_token()?.kind == TokKind::Number);
assert!(lx.next_token()?.kind == TokKind::RParen);
assert!(lx.next_token()?.kind == TokKind::Ident);
assert!(lx.next_token()?.kind == TokKind::LParen);
assert!(lx.next_token()?.kind == TokKind::Number);
assert!(lx.next_token()?.kind == TokKind::RParen);
assert!(lx.next_token()?.kind == TokKind::Ge);
assert!(lx.next_token()?.kind == TokKind::NotTilde);
assert!(lx.next_token()?.kind == TokKind::KwFunction);
assert!(lx.next_token()?.kind == TokKind::KwNext);
assert!(lx.next_token()?.kind == TokKind::KwNextfile);
let st: Token = lx.next_token()?;
assert!(st.kind == TokKind::String);
assert!(&st.raw == b"AB");
assert!(lx.next_token()?.kind == TokKind::Eof);
// Under --posix, `func` is a normal identifier, not KwFunction.
let mut plx: Lexer = Lexer::new(mk_bytes("func function"), true, Encoding::Single);
assert!(plx.next_token()?.kind == TokKind::Ident);
assert!(plx.next_token()?.kind == TokKind::KwFunction);
// Regex scanning allows unescaped `/` inside `[...]` and unescapes `\/`.
let mut rlx: Lexer = Lexer::new(mk_bytes("/[/]/ /a\\/b/ /[[:alpha:]\\/]x/"), true, Encoding::Utf8);
let s1: Token = rlx.next_token()?;
assert!(s1.kind == TokKind::Slash);
let b1: Bytes = rlx.scan_regex_from(s1.start, s1.line)?;
assert!(&b1 == b"[/]");
let s2: Token = rlx.next_token()?;
let b2: Bytes = rlx.scan_regex_from(s2.start, s2.line)?;
assert!(&b2 == b"a/b");
let s3: Token = rlx.next_token()?;
let b3: Bytes = rlx.scan_regex_from(s3.start, s3.line)?;
assert!(&b3 == b"[[:alpha:]/]x");
Ok(())
});
}

#[test]
fn wide_operand_binary_search_and_jump_target_codec() {
rt::testing::check(|| {
let mut prog: CompiledProg = CompiledProg::new();
prog.wide_operands.push(WideEntry { pc: 3, operand_slot: 0, val: 70_000 });
prog.wide_operands.push(WideEntry { pc: 3, operand_slot: 1, val: 80_000 });
prog.wide_operands.push(WideEntry { pc: 12, operand_slot: 2, val: 99_999 });
assert_eq!(prog.resolve_wide(3, 0, 42), 42);
assert_eq!(prog.resolve_wide(3, 0, WIDE_OPERAND), 70_000);
assert_eq!(prog.resolve_wide(3, 1, WIDE_OPERAND), 80_000);
assert_eq!(prog.resolve_wide(12, 2, WIDE_OPERAND), 99_999);
let (a, b) = encode_jump_target(-123456);
assert_eq!(decode_jump_target(a, b), -123456);
Ok(())
});
}

#[test]
fn end_to_end_exec_raw_args_smoke_tests() {
rt::testing::check(|| {
let (c1, o1) = run_cli(&[Str::lit("BEGIN { print 1 }")]);
assert!(c1 == 0 && o1 == "1\n");
let (c2, o2) = run_cli(&[Str::lit("BEGIN { print \"hi\" }")]);
assert!(c2 == 0 && o2 == "hi\n");
let (c3, o3) = run_cli(&[Str::lit("BEGIN { print 1, \"hi\" }")]);
assert!(c3 == 0 && o3 == "1 hi\n");
let (cv, ov) = run_cli(&[Str::lit("--version")]);
assert!(cv == 0 && ov == concat!("hawk ", env!("CARGO_PKG_VERSION"), "\n"));
Ok(())
});
}

pub struct BawkFailRandom;
impl BawkFailRandom {
pub fn provide() -> rt::service::Provided {
rt::sys::RANDOM.provide_fixed(&(&Self as &dyn rt::sys::Random))
}
}
impl rt::sys::Random for BawkFailRandom {
fn bytes(&self, _n: u64) -> Result<Vec<u8>, Errno> {
Err(Errno { code: 5 })
}
}

#[test]
fn exec_raw_args_fails_closed_with_exit_2_when_os_entropy_fails() {
rt::testing::check(|| {
{
let _layer_15 = rt::sys::fs::Empty::provide();
let _layer_16 = rt::sys::stdio::Capture::provide();
let _layer_17 = rt::sys::env::Test::provide();
let _layer_18 = rt::sys::clock::Fixed::provide();
let _layer_19 = rt::sys::process::Test::provide();
let _layer_20 = BawkFailRandom::provide();

let code: u8 = exec_raw_args(b"hawk", &vec![mk_bytes("BEGIN { print 1 }")]);
let out_vec: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let err_vec: Vec<u8> = rt::sys::stdio::Capture::stderr_bytes();
let err_str: Str = rt::text::from_utf8_lossy(&err_vec);
assert_eq!(code, 2);
assert_eq!(out_vec.len() as u64, 0);
assert!(err_str.contains("failed to read OS entropy"));
Ok(())
}
});
}

#[test]
fn utf_index_rejects_truncated_utf_8_lead_end_matches_in_probe_and_kmp_paths() {
rt::testing::check(|| {
let e_acute: Bytes = mk_slice_bytes(&[0xc3, 0xa9]);
let lead_c3: Bytes = mk_slice_bytes(&[0xc3]);
assert_eq!(utf_index(&e_acute, &lead_c3, Encoding::Utf8), 0);
let e_then_c3: Bytes = mk_slice_bytes(&[0xc3, 0xa9, 0xc3]);
assert_eq!(utf_index(&e_then_c3, &lead_c3, Encoding::Utf8), 2);
let euro: Bytes = mk_slice_bytes(&[0xe2, 0x82, 0xac]);
let euro_pre: Bytes = mk_slice_bytes(&[0xe2, 0x82]);
assert_eq!(utf_index(&euro, &euro_pre, Encoding::Utf8), 0);
let grin: Bytes = mk_slice_bytes(&[0xf0, 0x9f, 0x98, 0x80]);
let grin_pre: Bytes = mk_slice_bytes(&[0xf0, 0x9f, 0x98]);
assert_eq!(utf_index(&grin, &grin_pre, Encoding::Utf8), 0);
let trunc_hay: Bytes = mk_slice_bytes(&[0xf0, 0x9f, 0x98, b'a']);
assert_eq!(utf_index(&trunc_hay, &grin_pre, Encoding::Utf8), 1);
let e_plus_cont: Bytes = mk_slice_bytes(&[0xc3, 0xa9, 0xa9]);
assert_eq!(utf_index(&e_plus_cont, &e_acute, Encoding::Utf8), 1);
let overlong: Bytes = mk_slice_bytes(&[0xe0, 0x80, 0x80]);
let overlong_pre: Bytes = mk_slice_bytes(&[0xe0, 0x80]);
assert_eq!(utf_index(&overlong, &overlong_pre, Encoding::Utf8), 1);
// 6 copies of 'é' followed by lone 0xc3 forces utf_kmp_index after 4 failed probes.
let mut many_e: Bytes = Bytes::with_capacity(13);
for _ in 0u64..6 {
rt::push_byte(&mut many_e, 0xc3);
rt::push_byte(&mut many_e, 0xa9);
}
rt::push_byte(&mut many_e, 0xc3);
assert_eq!(utf_index(&many_e, &lead_c3, Encoding::Utf8), 7);
Ok(())
});
}

#[test]
fn pin_slot_uses_record_relative_offsets_before_and_after_detach_rec0() {
rt::testing::check(|| {
let mut pool: StrPool = StrPool::new();
let mut rec: RecordState = RecordState::new();
let reader_buf: Bytes = mk_bytes("xxxxhello world");
let const_blob: Bytes = Bytes::new();
let spans: Vec<ByteSpan> = vec![ByteSpan { off: 0, len: 0 }];
rec.is_owned = false;
rec.borrow_lo = 4;
rec.borrow_hi = 15;
rec.fields.push(FieldRef::span(0, 5));
rec.fields.push(FieldRef::span(6, 11));
// Borrowed record (borrow_lo = 4): $2 -> "world".
let mut s_borrowed: Val = Val::rec_span(2, rec.gen_);
let pinned1: bool = pin_slot(&mut pool, &mut rec, &reader_buf, &const_blob, &spans, b" ", b"%.6g", Encoding::Utf8, &mut s_borrowed)?;
assert!(pinned1 && s_borrowed.is_str());
assert!(pool.dyn_slice(s_borrowed.str_id()) == b"world");
// Detach clears borrow_lo/borrow_hi and keeps $2 -> "world".
rec.detach_rec0(&reader_buf);
assert!(rec.is_owned && rec.borrow_lo == 0 && rec.borrow_hi == 0);
let mut s_owned: Val = Val::rec_span(2, rec.gen_);
let pinned2: bool = pin_slot(&mut pool, &mut rec, &reader_buf, &const_blob, &spans, b" ", b"%.6g", Encoding::Utf8, &mut s_owned)?;
assert!(pinned2 && s_owned.is_str());
assert!(pool.dyn_slice(s_owned.str_id()) == b"world");
drop_slot(&mut pool, &mut s_borrowed);
drop_slot(&mut pool, &mut s_owned);
let zeros: Vec<u32> = vec![0; pool.refs.len()];
assert_str_pool_balanced(&pool, &zeros, false)?;
Ok(())
});
}

#[test]
fn eval_rel_vals_scratch_string_fast_paths_and_shared_empty_concat() {
rt::testing::check(|| {
let mut pool: StrPool = StrPool::new();
let const_blob: Bytes = mk_bytes("10");
let spans: Vec<ByteSpan> = vec![ByteSpan { off: 0, len: 0 }, ByteSpan { off: 0, len: 2 }];
let c10: Val = Val::str_val(StrId::from_const(1));
let mut d10: Val = materialize_bytes(&mut pool, b"10", false)?;
let mut d2: Val = materialize_bytes(&mut pool, b"2", false)?;
let mut sn10: Val = materialize_bytes(&mut pool, b"10", true)?;
let empty_s: Val = Val::str_val(STR_EMPTY);
let mut scratch = Bytes::new();
let consts = &const_blob[..];
let span_view = &spans[..];
// Same StrId, Str vs Str, Str vs Strnum, Str vs Uninit.
assert!(eval_rel_vals_scratch(RelOp::Eq, d10, d10, &pool, consts, span_view, b"%.6g", Encoding::Utf8, &mut scratch));
assert!(eval_rel_vals_scratch(RelOp::Eq, c10, d10, &pool, consts, span_view, b"%.6g", Encoding::Utf8, &mut scratch));
assert!(eval_rel_vals_scratch(RelOp::Lt, d10, d2, &pool, consts, span_view, b"%.6g", Encoding::Utf8, &mut scratch));
assert!(eval_rel_vals_scratch(RelOp::Eq, d10, sn10, &pool, consts, span_view, b"%.6g", Encoding::Utf8, &mut scratch));
assert!(eval_rel_vals_scratch(RelOp::Eq, empty_s, Val::uninit(), &pool, consts, span_view, b"%.6g", Encoding::Utf8, &mut scratch));
assert!(eval_rel_vals_scratch(RelOp::Gt, d10, Val::uninit(), &pool, consts, span_view, b"%.6g", Encoding::Utf8, &mut scratch));
// Str vs Int/Float (single-side formatting).
assert!(eval_rel_vals_scratch(RelOp::Lt, Val::int(10), d2, &pool, consts, span_view, b"%.6g", Encoding::Utf8, &mut scratch));
assert!(eval_rel_vals_scratch(RelOp::Gt, d2, Val::float(10.0), &pool, consts, span_view, b"%.6g", Encoding::Utf8, &mut scratch));
assert!(eval_rel_vals_scratch(RelOp::Eq, Val::int(10), c10, &pool, consts, span_view, b"%.6g", Encoding::Utf8, &mut scratch));
// Shared consume_lhs = true with rhs = "" returns same StrId with unchanged refcount.
let mut shared: Val = copy_slot(&mut pool, d10);
let orig_id: StrId = d10.str_id();
assert_eq!(pool.refs[orig_id.index() as usize], 2);
let moved: Val = move_slot(&mut d10);
let out_id: StrId = pool.concat_ids(&const_blob, &spans, None, None, moved.str_id(), STR_EMPTY, true)?;
assert!(out_id == orig_id);
assert_eq!(pool.refs[orig_id.index() as usize], 2);
d10 = Val::str_val(out_id);
drop_slot(&mut pool, &mut shared);
drop_slot(&mut pool, &mut d10);
drop_slot(&mut pool, &mut d2);
drop_slot(&mut pool, &mut sn10);
let zeros: Vec<u32> = vec![0; pool.refs.len()];
assert_str_pool_balanced(&pool, &zeros, false)?;
Ok(())
});
}

#[test]
fn strpool_cached_siphash_invalidates_on_in_place_concat_replace_bytes_and_release_reuse() {
rt::testing::check(|| {
let sip: SipKey = rt::SipKey::from_bytes([9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 11, 12, 13, 14, 15, 16]);
let tag: u64 = awk_hash_key(b"bawk2-sip", sip);
let mut pool: StrPool = StrPool::new();
let id: StrId = pool.alloc_bytes(b"alpha")?;
let h1: u64 = pool.hash_dyn(id, sip, tag);
assert!(h1 != 0 && h1 == awk_hash_key(b"alpha", sip));
assert_eq!(pool.hashes[id.index() as usize], h1);
// In-place concat clears cached hash.
let blob: Bytes = Bytes::new();
let spans: [ByteSpan; 1] = [ByteSpan { off: 0, len: 0 }];
let id2: StrId = pool.concat_ids(&blob, &spans, None, Some(b"_beta"), id, STR_EMPTY, true)?;
assert!(id2 == id);
assert_eq!(pool.hashes[id2.index() as usize], 0);
let h2: u64 = pool.hash_dyn(id2, sip, tag);
assert!(h2 == awk_hash_key(b"alpha_beta", sip) && h2 != h1);
// In-place replace_bytes (refs == 1) clears cached hash.
let id3: StrId = pool.replace_bytes(id2, b"gamma")?;
assert!(id3 == id2);
assert_eq!(pool.hashes[id3.index() as usize], 0);
let h3: u64 = pool.hash_dyn(id3, sip, tag);
assert!(h3 == awk_hash_key(b"gamma", sip) && h3 != h2);
// Release and reuse clears cached hash.
let saved_idx: u64 = id3.index();
pool.release(id3);
assert_eq!(pool.hashes[saved_idx as usize], 0);
let id4: StrId = pool.alloc_bytes(b"delta")?;
assert!(id4.index() == saved_idx && pool.hashes[saved_idx as usize] == 0);
let h4: u64 = pool.hash_dyn(id4, sip, tag);
assert_eq!(h4, awk_hash_key(b"delta", sip));
// Switching seed tag invalidates cache.
let sip2: SipKey = rt::SipKey::from_bytes([1u8; 16]);
let tag2: u64 = awk_hash_key(b"bawk2-sip", sip2);
let h4b: u64 = pool.hash_dyn(id4, sip2, tag2);
assert_eq!(h4b, awk_hash_key(b"delta", sip2));
pool.release(id4);
let zeros: Vec<u32> = vec![0; pool.refs.len()];
assert_str_pool_balanced(&pool, &zeros, false)?;
Ok(())
});
}

pub(crate) fn run_cli_in_fs(args: &[Str]) -> (u8, Str, Str) {
{
let _layer_23 = rt::sys::stdio::Capture::provide();
let _layer_24 = rt::sys::env::Test::provide();
let _layer_25 = rt::sys::clock::Fixed::provide();
let _layer_26 = rt::sys::process::Test::provide();
let _layer_27 = rt::sys::random::Fixed::provide();

let mut raw: Vec<Bytes> = Vec::new();
for i in 0..args.len() as u64 {
raw.push(mk_bytes(&args[i as usize]));
}
let code: u8 = exec_raw_args(b"bawk2", &raw);
let out_vec: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let err_vec: Vec<u8> = rt::sys::stdio::Capture::stderr_bytes();
let out_str: Str = rt::text::from_utf8_lossy(&out_vec);
let err_str: Str = rt::text::from_utf8_lossy(&err_vec);
(code, out_str, err_str)
}
}

#[test]
fn cli_program_spans_report_local_eof_lines_for_single_and_multi_part_e_f_inputs() {
rt::testing::check(|| {
{
let _layer_28 = rt::sys::MemFs::provide();

rt::sys::fs::write("/begin_no_nl.awk", &"BEGIN".as_bytes().to_vec())?;
rt::sys::fs::write("/begin_nl.awk", &"BEGIN\n".as_bytes().to_vec())?;
rt::sys::fs::write("/ok_no_nl.awk", &"BEGIN { print 1 }".as_bytes().to_vec())?;
rt::sys::fs::write("/ok_nl.awk", &"BEGIN { print 1 }\n# note\n".as_bytes().to_vec())?;
rt::sys::fs::write("/end_no_nl.awk", &"END".as_bytes().to_vec())?;
rt::sys::fs::write("/end_nl.awk", &"END\n".as_bytes().to_vec())?;
rt::sys::fs::write("/end_two.awk", &"END {\n  @".as_bytes().to_vec())?;
// Single -f with and without trailing newline matches single -e.
let (c1, _, e1) = run_cli_in_fs(&[Str::lit("-f"), Str::lit("/begin_no_nl.awk")]);
assert!(c1 == 2 && e1 == "hawk: syntax error at source line 1 source file /begin_no_nl.awk: expected '{' after BEGIN\n");
let (c2, _, e2) = run_cli_in_fs(&[Str::lit("-f"), Str::lit("/begin_nl.awk")]);
assert!(c2 == 2 && e2 == "hawk: syntax error at source line 2 source file /begin_nl.awk: expected '{' after BEGIN\n");
let (c3, _, e3) = run_cli_in_fs(&[Str::lit("-e"), Str::lit("BEGIN")]);
assert!(c3 == 2 && e3 == "hawk: syntax error at source line 1: expected '{' after BEGIN\n");
let (c4, _, e4) = run_cli_in_fs(&[Str::lit("-e"), Str::lit("BEGIN\n")]);
assert!(c4 == 2 && e4 == "hawk: syntax error at source line 2: expected '{' after BEGIN\n");
// Multi-part -f/-f across trailing-newline combinations.
let (c5, _, e5) = run_cli_in_fs(&[Str::lit("-f"), Str::lit("/ok_no_nl.awk"), Str::lit("-f"), Str::lit("/end_no_nl.awk")]);
assert!(c5 == 2 && e5 == "hawk: syntax error at source line 1 source file /end_no_nl.awk: expected '{' after END\n");
let (c6, _, e6) = run_cli_in_fs(&[Str::lit("-f"), Str::lit("/ok_nl.awk"), Str::lit("-f"), Str::lit("/end_no_nl.awk")]);
assert!(c6 == 2 && e6 == "hawk: syntax error at source line 1 source file /end_no_nl.awk: expected '{' after END\n");
let (c7, _, e7) = run_cli_in_fs(&[Str::lit("-f"), Str::lit("/ok_no_nl.awk"), Str::lit("-f"), Str::lit("/end_nl.awk")]);
assert!(c7 == 2 && e7 == "hawk: syntax error at source line 2 source file /end_nl.awk: expected '{' after END\n");
let (c8, _, e8) = run_cli_in_fs(&[Str::lit("-f"), Str::lit("/ok_nl.awk"), Str::lit("-f"), Str::lit("/end_nl.awk")]);
assert!(c8 == 2 && e8 == "hawk: syntax error at source line 2 source file /end_nl.awk: expected '{' after END\n");
let (c9, _, e9) = run_cli_in_fs(&[Str::lit("-f"), Str::lit("/ok_nl.awk"), Str::lit("-f"), Str::lit("/end_two.awk")]);
assert!(c9 == 2 && e9.contains("at source line 2 source file /end_two.awk"));
// Multi-part -e/-e and mixed -f/-e keep separators and file-local EOF lines.
let (c10, _, e10) = run_cli_in_fs(&[Str::lit("-e"), Str::lit("BEGIN { print 1 }"), Str::lit("-e"), Str::lit("END")]);
assert!(c10 == 2 && e10 == "hawk: syntax error at source line 1 source file <command-line>: expected '{' after END\n");
let (c11, _, e11) = run_cli_in_fs(&[Str::lit("-e"), Str::lit("BEGIN { print 1 }\n"), Str::lit("-e"), Str::lit("END\n")]);
assert!(c11 == 2 && e11 == "hawk: syntax error at source line 2 source file <command-line>: expected '{' after END\n");
let (c12, _, e12) = run_cli_in_fs(&[Str::lit("-f"), Str::lit("/ok_nl.awk"), Str::lit("-e"), Str::lit("END")]);
assert!(c12 == 2 && e12 == "hawk: syntax error at source line 1 source file <command-line>: expected '{' after END\n");
let (c13, _, e13) = run_cli_in_fs(&[Str::lit("-e"), Str::lit("BEGIN { print 1 } # c"), Str::lit("-f"), Str::lit("/end_no_nl.awk")]);
assert!(c13 == 2 && e13 == "hawk: syntax error at source line 1 source file /end_no_nl.awk: expected '{' after END\n");
let (c14, o14, e14) = run_cli_in_fs(&[Str::lit("-e"), Str::lit("BEGIN { print 1 } # c"), Str::lit("-e"), Str::lit("END { print 2 }")]);
assert!(c14 == 0 && o14 == "1\n2\n" && e14 == "");
}
// Fallback past last span end reports a line relative to the last span without underflow.
let spans: Vec<CliProgSpan> = vec![CliProgSpan { name: Str::lit("a.awk"), start_line: 1, end_line: 4 }, CliProgSpan { name: Str::lit("b.awk"), start_line: 4, end_line: 6 }];
assert_eq!(&*cli_format_line_loc(&spans, 6), "at source line 3 source file b.awk");
let spans2: Vec<CliProgSpan> = vec![CliProgSpan { name: Str::lit("a.awk"), start_line: 2, end_line: 4 }, CliProgSpan { name: Str::lit("b.awk"), start_line: 4, end_line: 6 }];
assert_eq!(&*cli_format_line_loc(&spans2, 1), "at source line 1 source file b.awk");
Ok(())
});
}

#[test]
fn val_and_specialvar_inline_tag_constants_match_bytecodetag() {
rt::testing::check(|| {
assert_eq!(Val::uninit().tag, ValTag::Uninit.bytecode_tag());
assert_eq!(Val::int(1).tag, ValTag::Int.bytecode_tag());
assert_eq!(Val::float(1.5).tag, ValTag::Float.bytecode_tag());
assert_eq!(Val::str_val(STR_EMPTY).tag, ValTag::Str.bytecode_tag());
assert_eq!(Val::strnum(STR_EMPTY, 0.0).tag, ValTag::Strnum.bytecode_tag());
assert_eq!(Val::rec_span(0, 0).tag, ValTag::RecSpan.bytecode_tag());
assert_eq!(SpecialVar::Nf.bytecode_tag(), 0);
assert_eq!(SpecialVar::Nr.bytecode_tag(), 1);
assert_eq!(SpecialVar::Fnr.bytecode_tag(), 2);
Ok(())
});
}

#[test]
fn utf_ascii_case_inplace_covers_lengths_0_66_ascii_boundaries_and_high_bytes() {
rt::testing::check(|| {
let mut checked: u64 = 0;
let seed: [u8; 16] = [0x00, 0x3f, b'@', b'A', b'M', b'Z', b'[', b'`', b'a', b'm', b'z', b'{', 0x7f, 0x80, 0xc3, 0xff];
for n in 0..=66u64 {
let mut src: Bytes = Bytes::with_capacity(n as usize);
for i in 0..n {
rt::push_byte(&mut src, seed[((i + n) % 16) as usize]);
}
let mut lo_buf: Bytes = mk_slice_bytes(&src);
if n > 0 {
let ds = &mut lo_buf[..n as usize];
utf_ascii_case_inplace(ds, false);
}
let mut hi_buf: Bytes = mk_slice_bytes(&src);
if n > 0 {
let ds = &mut hi_buf[..n as usize];
utf_ascii_case_inplace(ds, true);
}
let s = &src[..];
let lv = &lo_buf[..];
let hv = &hi_buf[..];
for i in 0..n {
let c: u8 = s[i as usize];
let exp_lo: u8 = if c >= b'A' && c <= b'Z' {
c + 32
} else {
c
};
let exp_hi: u8 = if c >= b'a' && c <= b'z' {
c - 32
} else {
c
};
assert_eq!(lv[i as usize], exp_lo);
assert_eq!(hv[i as usize], exp_hi);
checked += 1;
}
}
assert_eq!(checked, 67 * 33);
// Verify utf_tolower_into / utf_toupper_into under Encoding.Single on all 256 byte values.
let mut all: Bytes = Bytes::with_capacity(256);
for b in 0..256u64 {
rt::push_byte(&mut all, b as u8);
}
let mut out_lo: Bytes = Bytes::new();
let mut out_hi: Bytes = Bytes::new();
utf_tolower_into(&all, Encoding::Single, &mut out_lo);
utf_toupper_into(&all, Encoding::Single, &mut out_hi);
assert!(out_lo.len() == 256 && out_hi.len() == 256);
let olv = &out_lo[..];
let ohv = &out_hi[..];
let mut all_ok: bool = true;
for b in 0..256u64 {
let c: u8 = b as u8;
let el: u8 = if c >= b'A' && c <= b'Z' {
c + 32
} else {
c
};
let eh: u8 = if c >= b'a' && c <= b'z' {
c - 32
} else {
c
};
if olv[b as usize] != el || ohv[b as usize] != eh {
all_ok = false;
}
}
assert!(all_ok);
// Explicit empty-slice call is a no-op.
let mut empty_b: Bytes = Bytes::new();
let empty_s = &mut empty_b[..0];
utf_ascii_case_inplace(empty_s, false);
utf_ascii_case_inplace(empty_s, true);
assert_eq!(empty_b.len() as u64, 0);
Ok(())
});
}

#[test]
fn utf_index_encoding_single_short_2_and_3_byte_needles() {
rt::testing::check(|| {
// Shorter haystack than needle
assert_eq!(utf_index(b"", b"ab", Encoding::Single), 0);
assert_eq!(utf_index(b"a", b"ab", Encoding::Single), 0);
assert_eq!(utf_index(b"", b"abc", Encoding::Single), 0);
assert_eq!(utf_index(b"ab", b"abc", Encoding::Single), 0);
// Exact, start, middle, and end-of-haystack matches
assert_eq!(utf_index(b"xy", b"xy", Encoding::Single), 1);
assert_eq!(utf_index(b"xyz", b"xy", Encoding::Single), 1);
assert_eq!(utf_index(b"xyz", b"yz", Encoding::Single), 2);
assert_eq!(utf_index(b"abxy", b"xy", Encoding::Single), 3);
assert_eq!(utf_index(b"xyz", b"xyz", Encoding::Single), 1);
assert_eq!(utf_index(b"abcxyz", b"xyz", Encoding::Single), 4);
assert_eq!(utf_index(b"axbyczxyz", b"xyz", Encoding::Single), 7);
// Near-misses at end of haystack
assert_eq!(utf_index(b"abx", b"xy", Encoding::Single), 0);
assert_eq!(utf_index(b"abxy", b"xyz", Encoding::Single), 0);
assert_eq!(utf_index(b"abx", b"xyz", Encoding::Single), 0);
assert_eq!(utf_index(b"xxxxx", b"xy", Encoding::Single), 0);
assert_eq!(utf_index(b"xxxxx", b"xxy", Encoding::Single), 0);
assert_eq!(utf_index(b"xxxxy", b"xxy", Encoding::Single), 3);
// Repeated prefixes
assert_eq!(utf_index(b"aaab", b"aab", Encoding::Single), 2);
assert_eq!(utf_index(b"aaaab", b"aab", Encoding::Single), 3);
assert_eq!(utf_index(b"baaa", b"aa", Encoding::Single), 2);
assert_eq!(utf_index(b"baaaa", b"aaa", Encoding::Single), 2);
assert_eq!(utf_index(b"aababa", b"aba", Encoding::Single), 2);
// NUL and high bytes under Encoding.Single
let raw_h: Bytes = mk_slice_bytes(&[0xff, 0x00, 0x00, 0x01, 0x80, 0xfe]);
let n2: Bytes = mk_slice_bytes(&[0x80, 0xfe]);
let n3: Bytes = mk_slice_bytes(&[0x00, 0x01, 0x80]);
let nm: Bytes = mk_slice_bytes(&[0x80, 0xff]);
assert_eq!(utf_index(&raw_h, &n2, Encoding::Single), 5);
assert_eq!(utf_index(&raw_h, &n3, Encoding::Single), 3);
assert_eq!(utf_index(&raw_h, &nm, Encoding::Single), 0);
Ok(())
});
}
