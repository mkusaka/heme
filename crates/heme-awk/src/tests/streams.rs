//! `apps/bawk2/streams_tests.blood`.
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
use crate::tests_value_parity::*;
#[allow(unused_imports)]
use crate::tests_vm::*;

pub(crate) fn stt_bytes(s: &str) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
if !s.is_empty() {
rt::push_bytes(&mut b, s.as_bytes());
}
b
}

#[test]
fn streams_outbuf_borrowed_coalescing_and_flush_pending_borrow() {
rt::testing::check(|| {
{
let _layer_2 = rt::sys::stdio::Capture::provide();
let _layer_3 = rt::sys::MemFs::provide();
let _layer_4 = rt::sys::process::Test::provide();
let _layer_5 = rt::sys::env::Test::provide();

let mut st: StreamTable = StreamTable::new(false, false);
let ok: bool = match 'try_1: {
let rbuf: Bytes = stt_bytes("alpha\nbeta\ngamma\ndelta\n");
let rv = &rbuf[..];
match st.queue_borrowed_stdout(1, 7, 0, 6, rv) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
match st.queue_borrowed_stdout(1, 7, 6, 5, rv) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
assert_eq!(st.stdout.pending_len, 11);
assert_eq!(st.stdout.buf.len() as u64, 0);
// Non-adjacent slice flushes previous run into buf.
match st.queue_borrowed_stdout(1, 7, 17, 6, rv) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
assert_eq!(st.stdout.buf.len() as u64, 11);
assert_eq!(st.stdout.pending_len, 6);
match st.flush_all(rv) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
st.close_all();
assert!(ok);
let out: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert_eq!(&*rt::text::from_utf8_lossy(&out), "alpha\nbeta\ndelta\n");
Ok(())
}
});
}

#[test]
fn streams_file_trunc_append_fflush_close_and_slot_reuse() {
rt::testing::check(|| {
{
let _layer_7 = rt::sys::stdio::Capture::provide();
let _layer_8 = rt::sys::MemFs::provide();
let _layer_9 = rt::sys::process::Test::provide();
let _layer_10 = rt::sys::env::Test::provide();

let mut st: StreamTable = StreamTable::new(false, false);
let ok: bool = match 'try_6: {
match st.write_redir(RedirKind::Trunc, b"/out.txt", b"line1\n") { Ok(v) => v, Err(e) => break 'try_6 Err(rt::OneOf2::B(e)) };
match st.write_redir(RedirKind::Trunc, b"/out.txt", b"line2\n") { Ok(v) => v, Err(e) => break 'try_6 Err(rt::OneOf2::B(e)) };
assert_eq!(st.fflush_named(true, b"/out.txt", b""), 0);
assert_eq!(st.fflush_named(true, b"/missing.txt", b""), -1);
let data1: Vec<u8> = match rt::sys::fs::read("/out.txt") { Ok(v) => v, Err(e) => break 'try_6 Err(rt::OneOf2::A(e)) };
assert_eq!(&*rt::text::from_utf8_lossy(&data1), "line1\nline2\n");
assert_eq!(st.close_named(b"/out.txt"), 0);
assert_eq!(st.close_named(b"/out.txt"), -1);
assert_eq!(st.free_out_files.len() as u64, 1);
// Reopen with Append reuses the vacant slot.
match st.write_redir(RedirKind::Append, b"/out.txt", b"line3\n") { Ok(v) => v, Err(e) => break 'try_6 Err(rt::OneOf2::B(e)) };
assert_eq!(st.free_out_files.len() as u64, 0);
assert_eq!(st.out_files.len() as u64, 1);
assert_eq!(st.fflush_named(false, b"", b""), 0);
let data2: Vec<u8> = match rt::sys::fs::read("/out.txt") { Ok(v) => v, Err(e) => break 'try_6 Err(rt::OneOf2::A(e)) };
assert_eq!(&*rt::text::from_utf8_lossy(&data2), "line1\nline2\nline3\n");
Ok(true)
} { Ok(v) => v, Err(rt::OneOf2::B(RuntimeError { .. })) => false, Err(rt::OneOf2::A(IoError { .. })) => false, };
st.close_all();
assert!(ok);
Ok(())
}
});
}

#[test]
fn streams_safe_mode_process_test_refusal_empty_command_dev_stdout_and_raw_dev_stderr() {
rt::testing::check(|| {
{
let _layer_22 = rt::sys::stdio::Capture::provide();
let _layer_23 = rt::sys::MemFs::provide();
let _layer_24 = rt::sys::process::Test::provide();
let _layer_25 = rt::sys::env::Test::provide();

let mut st_safe: StreamTable = StreamTable::new(true, false);
let r1: bool = match 'try_11: {
match st_safe.write_redir(RedirKind::Trunc, b"/x", b"a") { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { safe, .. }) => safe, };
let r2: bool = match 'try_12: {
match st_safe.write_redir(RedirKind::Append, b"/x", b"a") { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { safe, .. }) => safe, };
let r3: bool = match 'try_13: {
match st_safe.write_redir(RedirKind::Pipe, b"cat", b"a") { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { safe, .. }) => safe, };
let r4: bool = match 'try_14: {
let _ = match st_safe.ensure_in_file(b"/x") { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { safe, .. }) => safe, };
let r5: bool = match 'try_15: {
let _ = match st_safe.ensure_in_pipe(b"cat", b"") { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { safe, .. }) => safe, };
let r6: bool = match 'try_16: {
let _ = match st_safe.run_system(b"id", b"") { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { safe, .. }) => safe, };
st_safe.close_all();
assert!(r1 && r2 && r3 && r4 && r5 && r6);
let mut st: StreamTable = StreamTable::new(false, false);
let ok: bool = match 'try_17: {
let empty_file: bool = match 'try_18: {
match st.write_redir(RedirKind::Trunc, b"", b"a") { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
let empty_opipe: bool = match 'try_19: {
match st.write_redir(RedirKind::Pipe, b"", b"a") { Ok(v) => v, Err(e) => break 'try_19 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
let empty_ipipe: bool = match 'try_20: {
let _ = match st.ensure_in_pipe(b"", b"") { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
assert!(empty_file && empty_opipe && empty_ipipe);
let denied_opipe: bool = match 'try_21: {
match st.write_redir(RedirKind::Pipe, b"cat", b"a") { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { safe, .. }) => !safe, };
assert!(denied_opipe);
assert_eq!(st.out_pipes.len() as u64, 0);
assert!(matches!(match st.ensure_in_pipe(b"echo hi", b"") { Ok(v) => v, Err(e) => break 'try_17 Err(e) }, None));
assert_eq!(match st.run_system(b"true", b"") { Ok(v) => v, Err(e) => break 'try_17 Err(e) }, -1);
assert_eq!(match st.run_system(b"", b"") { Ok(v) => v, Err(e) => break 'try_17 Err(e) }, 0);
match st.write_redir(RedirKind::Trunc, b"/dev/stdout", b"hello\n") { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
let mut raw_err: Bytes = Bytes::with_capacity(4);
rt::push_byte(&mut raw_err, 0xff);
rt::push_byte(&mut raw_err, 0x00);
rt::push_byte(&mut raw_err, 0x80);
rt::push_byte(&mut raw_err, b'A');
match st.write_redir(RedirKind::Trunc, b"/dev/stderr", &raw_err) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
match st.flush_all(b"") { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
st.close_all();
assert!(ok);
let out: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert_eq!(&*rt::text::from_utf8_lossy(&out), "hello\n");
let err: Vec<u8> = rt::sys::stdio::Capture::stderr_bytes();
assert!(err.len() == 4 && err[0] == 0xff && err[1] == 0x00 && err[2] == 0x80 && err[3] == b'A');
Ok(())
}
});
}

#[test]
fn streams_ensure_in_file_flushes_matching_open_output_file_and_returns_none_on_missing() {
rt::testing::check(|| {
{
let _layer_27 = rt::sys::stdio::Capture::provide();
let _layer_28 = rt::sys::MemFs::provide();
let _layer_29 = rt::sys::process::Test::provide();
let _layer_30 = rt::sys::env::Test::provide();

let mut st: StreamTable = StreamTable::new(false, false);
let ok: bool = match 'try_26: {
assert!(matches!(match st.ensure_in_file(b"/nope.txt") { Ok(v) => v, Err(e) => break 'try_26 Err(e) }, None));
match st.write_redir(RedirKind::Trunc, b"/rw.txt", b"first\nsecond\n") { Ok(v) => v, Err(e) => break 'try_26 Err(e) };
Ok(match match st.ensure_in_file(b"/rw.txt") { Ok(v) => v, Err(e) => break 'try_26 Err(e) } {
None => false,
Some(idx) => {
let mut rec: RecordState = RecordState::new();
let mut pool: StrPool = StrPool::new();
let mut rc: RegexCache = RegexCache::new();
let got: bool = match st.in_streams[idx as usize].reader.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut rc, Encoding::Utf8) { Ok(v) => v, Err(e) => break 'try_26 Err(e) };
rec.detach_rec0(&*st.in_streams[idx as usize].reader.buf);
let m: bool = got && &*rec.owned_rec == b"first";
let c1: i32 = st.close_named(b"/rw.txt");
let c2: i32 = st.close_named(b"/rw.txt");
let c3: i32 = st.close_named(b"/rw.txt");
m && c1 == 0 && c2 == 0 && c3 == -1
},
})
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
st.close_all();
assert!(ok);
Ok(())
}
});
}

#[test]
fn streams_output_pipe_write_fflush_close_wait_status_slot_reuse_stdout_flush_and_close_all() {
rt::testing::check(|| {
{
let _layer_35 = rt::sys::stdio::Capture::provide();
let _layer_36 = rt::sys::SystemFs::provide();
let _layer_37 = rt::sys::SystemEnv::provide();
let _layer_38 = rt::sys::SystemProcess::provide();

let (pid, nonce): (i32, u64) = rt::sys::fs::temp_seed("bawk2-st-out");
let tmp: Str = match rt::sys::env::var("TMPDIR") {
Some(v) => if !v.is_empty() {
v
} else {
Str::lit("/tmp")
},
None => Str::lit("/tmp"),
};
let n2: u64 = nonce + 1;
let p1: Str = rt::text(&[&tmp, &"/bawk2-pipe1-", &pid, &"-", &nonce]);
let p2: Str = rt::text(&[&tmp, &"/bawk2-pipe2-", &pid, &"-", &n2]);
let cmd1: Str = rt::text(&[&"cat > '", &p1, &"'"]);
let cmd2: Str = rt::text(&[&"cat > '", &p2, &"'"]);
let mut st: StreamTable = StreamTable::new(false, false);
let ok: bool = match 'try_31: {
// Embedded NUL in command is rejected without allocating a pipe slot.
let mut nul_cmd: Bytes = stt_bytes("echo ");
rt::push_byte(&mut nul_cmd, 0);
rt::push_bytes(&mut nul_cmd, "x".as_bytes());
let nul_err: bool = match 'try_32: {
match st.write_redir(RedirKind::Pipe, &nul_cmd, b"a") { Ok(v) => v, Err(e) => break 'try_32 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { safe, .. }) => !safe, };
assert!(nul_err && st.out_pipes.is_empty());
// Buffered stdout must be flushed before spawning a new output pipe.
match st.write_stdout_bytes(b"head\n", b"") { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
assert_eq!(st.stdout.buf.len() as u64, 5);
match st.write_redir(RedirKind::Pipe, cmd1.as_bytes(), b"alpha\n") { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
assert!(st.stdout.buf.is_empty());
match st.write_redir(RedirKind::Pipe, cmd1.as_bytes(), b"beta\n") { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
assert_eq!(st.fflush_named(true, cmd1.as_bytes(), b""), 0);
assert!(st.out_pipes[0].buf.is_empty());
assert_eq!(st.fflush_named(false, b"", b""), 0);
assert_eq!(st.close_named(cmd1.as_bytes()), 0);
assert_eq!(st.close_named(cmd1.as_bytes()), -1);
assert_eq!(st.free_out_pipes.len() as u64, 1);
// Exit status propagation and vacant slot reuse.
match st.write_redir(RedirKind::Pipe, b"cat >/dev/null; exit 7", b"ignored\n") { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
assert!(st.free_out_pipes.is_empty() && st.out_pipes.len() == 1);
assert_eq!(st.close_named(b"cat >/dev/null; exit 7"), 7);
// Unclosed output pipe is flushed and reaped by close_all().
match st.write_redir(RedirKind::Pipe, cmd2.as_bytes(), b"tail\n") { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
st.close_all();
let out_bytes: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let d1: Result<Vec<u8>, IoError> = match 'try_33: {
Ok(Ok(match rt::sys::fs::read(&p1) { Ok(v) => v, Err(e) => break 'try_33 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
let d2: Result<Vec<u8>, IoError> = match 'try_34: {
Ok(Ok(match rt::sys::fs::read(&p2) { Ok(v) => v, Err(e) => break 'try_34 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
let _ = rt::sys::fs::remove(&p1);
let _ = rt::sys::fs::remove(&p2);
assert!(ok);
assert_eq!(&*rt::text::from_utf8_lossy(&out_bytes), "head\n");
match d1 {
Ok(v) => { assert_eq!(&*rt::text::from_utf8_lossy(&v), "alpha\nbeta\n"); },
Err(_) => { assert!(false); },
}
match d2 {
Ok(v) => { { assert_eq!(&*rt::text::from_utf8_lossy(&v), "tail\n"); }; Ok(()) },
Err(_) => { { assert!(false); }; Ok(()) },
}
}
});
}

#[test]
fn streams_input_pipe_streaming_raw_bytes_exit_code_sigpipe_hygiene_broken_pipe_and_system() {
rt::testing::check(|| {
{
let _layer_42 = rt::sys::stdio::Capture::provide();
let _layer_43 = rt::sys::SystemFs::provide();
let _layer_44 = rt::sys::SystemEnv::provide();
let _layer_45 = rt::sys::SystemProcess::provide();

let mut st: StreamTable = StreamTable::new(false, false);
let ok: bool = match 'try_39: {
// 1. Multi-record input pipe, fflush refusal on read pipe, EOF, and exit status.
let c_in: Str = Str::lit("printf 'one\\ntwo\\n'; exit 5");
let idx: u64 = match match st.ensure_in_pipe(c_in.as_bytes(), b"") { Ok(v) => v, Err(e) => break 'try_39 Err(e) } {
Some(i) => i,
None => break 'try_39 Err(RuntimeError { msg: Str::lit("failed to open input pipe"), safe: false }),
};
let mut rec: RecordState = RecordState::new();
let mut pool: StrPool = StrPool::new();
let mut rc: RegexCache = RegexCache::new();
assert!((match st.in_streams[idx as usize].reader.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut rc, Encoding::Single) { Ok(v) => v, Err(e) => break 'try_39 Err(e) }));
rec.detach_rec0(&*st.in_streams[idx as usize].reader.buf);
assert!(&*rec.owned_rec == b"one");
assert_eq!(st.fflush_named(true, c_in.as_bytes(), b""), -1);
assert!((match st.in_streams[idx as usize].reader.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut rc, Encoding::Single) { Ok(v) => v, Err(e) => break 'try_39 Err(e) }));
rec.detach_rec0(&*st.in_streams[idx as usize].reader.buf);
assert!(&*rec.owned_rec == b"two");
assert!(!(match st.in_streams[idx as usize].reader.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut rc, Encoding::Single) { Ok(v) => v, Err(e) => break 'try_39 Err(e) }));
assert_eq!(st.close_named(c_in.as_bytes()), 5);
assert_eq!(st.close_named(c_in.as_bytes()), -1);
// 2. Raw non-UTF-8 bytes preserved without lossy replacement.
let c_raw: Str = Str::lit("printf '\\377\\200\\n'");
match match st.ensure_in_pipe(c_raw.as_bytes(), b"") { Ok(v) => v, Err(e) => break 'try_39 Err(e) } {
None => { assert!(false); },
Some(ri) => {
assert!((match st.in_streams[ri as usize].reader.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut rc, Encoding::Single) { Ok(v) => v, Err(e) => break 'try_39 Err(e) }));
rec.detach_rec0(&*st.in_streams[ri as usize].reader.buf);
let rv = &rec.owned_rec[..];
assert!(rv.len() == 2 && rv[0] == 0xff && rv[1] == 0x80);
assert_eq!(st.close_named(c_raw.as_bytes()), 0);
},
}
// 3. Embedded NUL in input pipe command fails cleanly with .None.
let mut nul_cmd: Bytes = stt_bytes("echo ");
rt::push_byte(&mut nul_cmd, 0);
rt::push_bytes(&mut nul_cmd, "y".as_bytes());
assert!(matches!(match st.ensure_in_pipe(&nul_cmd, b"") { Ok(v) => v, Err(e) => break 'try_39 Err(e) }, None));
// 4. Broken output pipe (> pipe buffer to `exit 0`) does not kill the process,
//    and close_named returns the child's exit code.
let mut chunk: Bytes = Bytes::with_capacity(4096);
for _ in 0u64..4096 {
rt::push_byte(&mut chunk, b'x');
}
let cv = &chunk[..];
for _ in 0u64..128 {
match st.write_redir(RedirKind::Pipe, b"exit 0", cv) { Ok(v) => v, Err(e) => break 'try_39 Err(e) };
}
let _ = st.fflush_named(true, b"exit 0", b"");
assert_eq!(st.close_named(b"exit 0"), 0);
// 5. After installing our scoped SIGPIPE ignore guard, `yes | getline` must reset
//    SIGPIPE in the child so close("yes") terminates cleanly instead of hanging.
match match st.ensure_in_pipe(b"yes", b"") { Ok(v) => v, Err(e) => break 'try_39 Err(e) } {
None => { assert!(false); },
Some(yi) => {
assert!((match st.in_streams[yi as usize].reader.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut rc, Encoding::Single) { Ok(v) => v, Err(e) => break 'try_39 Err(e) }));
rec.detach_rec0(&*st.in_streams[yi as usize].reader.buf);
assert!(&*rec.owned_rec == b"y");
let yrc: i32 = st.close_named(b"yes");
assert!(yrc != -1);
},
}
// 6. run_system returns child exit status via run_raw_inherit.
assert_eq!(match st.run_system(b"exit 3", b"") { Ok(v) => v, Err(e) => break 'try_39 Err(e) }, 3);
assert_eq!(match st.run_system(b"", b"") { Ok(v) => v, Err(e) => break 'try_39 Err(e) }, 0);
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
st.close_all();
assert!(ok);
Ok(())
}
});
}

#[test]
fn streams_non_regular_output_fd_stays_open_past_limit_and_epipe_hit_skips_pipe_spawn() {
rt::testing::check(|| {
{
let _layer_49 = rt::sys::stdio::Capture::provide();
let _layer_50 = rt::sys::SystemFs::provide();
let _layer_51 = rt::sys::SystemEnv::provide();
let _layer_52 = rt::sys::SystemProcess::provide();

let (pid, nonce): (i32, u64) = rt::sys::fs::temp_seed("bawk2-st-evict");
let tmp: Str = match rt::sys::env::var("TMPDIR") {
Some(v) => if !v.is_empty() {
v
} else {
Str::lit("/tmp")
},
None => Str::lit("/tmp"),
};
let mut st: StreamTable = StreamTable::new(false, false);
let mut paths: Vec<Str> = Vec::new();
let ok: bool = match 'try_46: {
match st.write_redir(RedirKind::Trunc, b"/dev/null", b"hi\n") { Ok(v) => v, Err(e) => break 'try_46 Err(e) };
assert_eq!(st.open_out_fd_count, 0);
assert!(matches!(st.out_files[0].fd, Some(_)));
for i in 0u64..129 {
let p: Str = rt::text(&[&tmp, &"/bawk2-reg-", &pid, &"-", &nonce, &"-", &i]);
paths.push(p.clone());
match st.write_redir(RedirKind::Trunc, p.as_bytes(), b"v\n") { Ok(v) => v, Err(e) => break 'try_46 Err(e) };
}
assert_eq!(st.open_out_fd_count, 128);
assert!(matches!(st.out_files[0].fd, Some(_)));
assert_eq!(st.close_named(b"/dev/null"), 0);
assert_eq!(st.open_out_fd_count, 128);
assert!(matches!(st.out_files[0].fd, None));
st.stdout.epipe_hit = true;
match st.write_redir(RedirKind::Pipe, b"exit 1", b"hi\n") { Ok(v) => v, Err(e) => break 'try_46 Err(e) };
assert_eq!(st.out_pipes.len() as u64, 0);
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
st.close_all();
for i in 0..paths.len() as u64 {
let _ = rt::sys::fs::remove(&paths[i as usize]);
}
assert!(ok);
Ok(())
}
});
}

pub trait StWriteFaultCtrl: Send + Sync {
fn arm(&self, count: u64) {
rt::service::undefined("StWriteFaultCtrl.arm")
}
fn take_fail(&self) -> bool {
rt::service::undefined("StWriteFaultCtrl.take_fail")
}
}
pub static ST_WRITE_FAULT_CTRL: rt::service::Service<dyn StWriteFaultCtrl> = rt::service::Service::new();
pub mod st_write_fault_ctrl {
use super::*;
pub fn arm(count: u64) {
match ST_WRITE_FAULT_CTRL.active() {
Some(layer) => layer.arm(count),
None => ST_WRITE_FAULT_CTRL.required("StWriteFaultCtrl").arm(count),
}
}
pub fn take_fail() -> bool {
match ST_WRITE_FAULT_CTRL.active() {
Some(layer) => layer.take_fail(),
None => ST_WRITE_FAULT_CTRL.required("StWriteFaultCtrl").take_fail(),
}
}
}

pub struct StWriteFaultCtrlMem {
rem: std::sync::Arc<rt::sync::Mutex<u64>>,
}
impl StWriteFaultCtrlMem {
pub fn provide() -> rt::service::Provided {
let rem = std::sync::Arc::new(rt::sync::Mutex::new(0));
let layer = std::sync::Arc::new(Self { rem });
ST_WRITE_FAULT_CTRL.provide(layer)
}
}
impl StWriteFaultCtrl for StWriteFaultCtrlMem {
fn arm(&self, count: u64) {
(|n: &mut u64| -> ()  {
*n = count;
})(&mut *self.rem.lock());
}
fn take_fail(&self) -> bool {
(|n: &mut u64| if *n > 0 {
*n -= 1;
true
} else {
false
})(&mut *self.rem.lock())
}
}

pub struct StWriteFaultFs;
impl StWriteFaultFs {
pub fn provide() -> rt::service::Provided {
rt::sys::FS.provide_fixed(&(&Self as &dyn rt::sys::Fs))
}
}
impl rt::sys::Fs for StWriteFaultFs {
fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
rt::sys::fs::read(path)
}
fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into(path, into)
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
rt::sys::fs::read_text(path)
}
fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write(path, bytes)
}
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
rt::sys::fs::list(dir)
}
fn stat(&self, path: &str) -> Result<Stat, IoError> {
rt::sys::fs::stat(path)
}
fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
rt::sys::fs::stat_fd(fd)
}
fn remove(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove(path)
}
fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
rt::sys::fs::rename(from, to)
}
fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode(path, mode)
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::read_link(path)
}
fn resolve(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::resolve(path)
}
fn exists(&self, path: &str) -> Result<bool, IoError> {
rt::sys::fs::exists(path)
}
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::make_dir_all(path)
}
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove_tree(path)
}
fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
rt::sys::fs::open(path, how)
}
fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_some(fd, into)
}
fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
if st_write_fault_ctrl::take_fail() {
return Err(rt::sys::io_of(libc::EIO, "<write>"));
}
rt::sys::fs::write_all(fd, bytes)
}
fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
rt::sys::fs::sync(fd, how)
}
fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
rt::sys::fs::lock(fd, how)
}
fn size(&self, fd: Fd) -> Result<u64, IoError> {
rt::sys::fs::size(fd)
}
fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_at(fd, at, len, into)
}
fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
rt::sys::fs::write_at(fd, at, bytes)
}
fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
rt::sys::fs::truncate(fd, len)
}
fn temp_seed(&self, leaf: &str) -> (i32, u64) {
rt::sys::fs::temp_seed(leaf)
}
fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
rt::sys::fs::copy_file_with(from, to, opts)
}
fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
None
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
rt::sys::fs::close(fd)
}
fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
rt::sys::fs::open_mode_os(path, how, mode)
}
fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into_os(path, into)
}
fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write_os(path, bytes)
}
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_os(path)
}
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_follow_os(path)
}
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
rt::sys::fs::exists_os(path)
}
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
rt::sys::fs::remove_os(path)
}
fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::rename_os(from, to)
}
fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::link_os(from, to)
}
fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode_os(path, mode)
}
fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
rt::sys::fs::sync_dir_os(dir)
}
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_os(path)
}
fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_fd(fd)
}
fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
rt::sys::fs::mmap_shm_ro_fd(fd)
}
}

#[test]
fn streams_ensure_in_file_fails_when_flushing_matching_output_file_fails() {
rt::testing::check(|| {
{
let _layer_56 = rt::sys::stdio::Capture::provide();
let _layer_57 = rt::sys::MemFs::provide();
let _layer_58 = rt::sys::process::Test::provide();
let _layer_59 = rt::sys::env::Test::provide();
let _layer_60 = StWriteFaultCtrlMem::provide();

{
let _layer_55 = StWriteFaultFs::provide();

let mut st: StreamTable = StreamTable::new(false, false);
let setup_ok: bool = match 'try_53: {
match st.write_redir(RedirKind::Trunc, b"/rw_err.txt", b"buffered\n") { Ok(v) => v, Err(e) => break 'try_53 Err(e) };
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
st_write_fault_ctrl::arm(1);
let err_msg: Str = match 'try_54: {
let _ = match st.ensure_in_file(b"/rw_err.txt") { Ok(v) => v, Err(e) => break 'try_54 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(RuntimeError { msg, .. }) => msg, };
let in_len: u64 = st.in_streams.len() as u64;
let buf_empty: bool = st.out_files.len() == 1 && st.out_files[0].buf.is_empty();
let io_err: bool = st.stdout.io_err_hit;
st.close_all();
assert!(setup_ok && err_msg == "error writing file /rw_err.txt");
assert!(in_len == 0 && buf_empty && io_err);
Ok(())
}
}
});
}

#[test]
fn streams_recycle_flush_failure_propagates_to_write_redir_flush_all_and_fflush_named() {
rt::testing::check(|| {
// 1. Opening the 129th regular output file reports the failed flush of the evicted victim.
{
let _layer_65 = rt::sys::stdio::Capture::provide();
let _layer_66 = rt::sys::MemFs::provide();
let _layer_67 = rt::sys::process::Test::provide();
let _layer_68 = rt::sys::env::Test::provide();
let _layer_69 = StWriteFaultCtrlMem::provide();

{
let _layer_64 = StWriteFaultFs::provide();

let mut st: StreamTable = StreamTable::new(false, false);
let setup_ok: bool = match 'try_61: {
for i in 0u64..128 {
let p: Str = rt::text(&[&"/r", &i]);
match st.write_redir(RedirKind::Trunc, p.as_bytes(), b"v\n") { Ok(v) => v, Err(e) => break 'try_61 Err(e) };
}
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
st_write_fault_ctrl::arm(1);
let err_msg: Str = match 'try_63: {
match st.write_redir(RedirKind::Trunc, b"/r128", b"new\n") { Ok(v) => v, Err(e) => break 'try_63 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(RuntimeError { msg, .. }) => msg, };
let victim_evicted: bool = st.out_files.len() == 128 && matches!(st.out_files[0].fd, None);
let open_cnt: u64 = st.open_out_fd_count;
let io_err: bool = st.stdout.io_err_hit;
st.close_all();
let r128_exists: bool = match rt::sys::fs::exists("/r128") { Ok(v) => v, Err(IoError { .. }) => true, };
assert!(setup_ok && err_msg == "error writing file /r0");
assert!(victim_evicted && open_cnt == 127 && io_err && !r128_exists);
}
}
// 2. Reopening an evicted file during flush_all reports the recycled victim's flush failure.
{
let _layer_75 = rt::sys::stdio::Capture::provide();
let _layer_76 = rt::sys::MemFs::provide();
let _layer_77 = rt::sys::process::Test::provide();
let _layer_78 = rt::sys::env::Test::provide();
let _layer_79 = StWriteFaultCtrlMem::provide();

{
let _layer_74 = StWriteFaultFs::provide();

let mut st: StreamTable = StreamTable::new(false, false);
let setup_ok: bool = match 'try_70: {
for i in 0u64..129 {
let p: Str = rt::text(&[&"/f", &i]);
match st.write_redir(RedirKind::Trunc, p.as_bytes(), b"v\n") { Ok(v) => v, Err(e) => break 'try_70 Err(e) };
}
match st.write_redir(RedirKind::Trunc, b"/f0", b"tail\n") { Ok(v) => v, Err(e) => break 'try_70 Err(e) };
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
st_write_fault_ctrl::arm(1);
let err_msg: Str = match 'try_72: {
match st.flush_all(b"") { Ok(v) => v, Err(e) => break 'try_72 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(RuntimeError { msg, .. }) => msg, };
let slots_ok: bool = st.out_files.len() == 129 && matches!(st.out_files[0].fd, Some(_)) && matches!(st.out_files[1].fd, None);
let open_cnt: u64 = st.open_out_fd_count;
let io_err: bool = st.stdout.io_err_hit;
st.close_all();
let f0_res: Result<Vec<u8>, IoError> = match 'try_73: {
Ok(Ok(match rt::sys::fs::read("/f0") { Ok(v) => v, Err(e) => break 'try_73 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
let f0_ok: bool = match f0_res {
Ok(v) => rt::text::from_utf8_lossy(&v) == "v\ntail\n",
Err(_) => false,
};
assert!(setup_ok && err_msg == "error writing file /f1");
assert!(slots_ok && open_cnt == 128 && io_err && f0_ok);
}
}
// 3. Reopening an evicted file during fflush_named returns -1 when the recycled victim fails.
{
let _layer_84 = rt::sys::stdio::Capture::provide();
let _layer_85 = rt::sys::MemFs::provide();
let _layer_86 = rt::sys::process::Test::provide();
let _layer_87 = rt::sys::env::Test::provide();
let _layer_88 = StWriteFaultCtrlMem::provide();

{
let _layer_83 = StWriteFaultFs::provide();

let mut st: StreamTable = StreamTable::new(false, false);
let setup_ok: bool = match 'try_80: {
for i in 0u64..129 {
let p: Str = rt::text(&[&"/g", &i]);
match st.write_redir(RedirKind::Trunc, p.as_bytes(), b"v\n") { Ok(v) => v, Err(e) => break 'try_80 Err(e) };
}
match st.write_redir(RedirKind::Trunc, b"/g0", b"more\n") { Ok(v) => v, Err(e) => break 'try_80 Err(e) };
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, };
st_write_fault_ctrl::arm(1);
let rc: i32 = st.fflush_named(true, b"/g0", b"");
let victim_evicted: bool = st.out_files.len() == 129 && matches!(st.out_files[1].fd, None);
let io_err: bool = st.stdout.io_err_hit;
st.close_all();
let g0_res: Result<Vec<u8>, IoError> = match 'try_82: {
Ok(Ok(match rt::sys::fs::read("/g0") { Ok(v) => v, Err(e) => break 'try_82 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
let g0_ok: bool = match g0_res {
Ok(v) => rt::text::from_utf8_lossy(&v) == "v\nmore\n",
Err(_) => false,
};
assert!(setup_ok && rc == -1 && victim_evicted && io_err && g0_ok);
Ok(())
}
}
});
}

pub(crate) fn exercise_streams_zero_alloc(table: &StreamTable, target: &[u8]) -> Option<u64> {
let _budget = AllocBudget::new(0);
table.find_cached_in_file(target)
}

#[test]
fn bawk2_streams_entry_points_perform_zero_heap_allocations() {
rt::testing::check(|| {
{
let _layer_89 = rt::sys::fs::Empty::provide();
let _layer_90 = rt::sys::process::Test::provide();

let mut table = StreamTable::new(false, false);
let first_entry = InStreamEntry { active: true, key: stt_bytes("/first.txt"), is_pipe: false, reader: InputReader::from_mem(1, stt_bytes("one\n")) };
let second_entry = InStreamEntry { active: true, key: stt_bytes("/second.txt"), is_pipe: false, reader: InputReader::from_mem(2, stt_bytes("two\n")) };
table.in_streams.push(first_entry);
table.in_streams.push(second_entry);
assert_eq!(table.in_streams.len() as u64, 2);
table.last_in_idx = 1;
assert!(exercise_streams_zero_alloc(&table, b"/second.txt") == Some(1));
assert!(matches!(exercise_streams_zero_alloc(&table, b"/first.txt"), None));
table.in_streams[1].active = false;
assert!(matches!(exercise_streams_zero_alloc(&table, b"/second.txt"), None));
table.in_streams[1].active = true;
table.in_streams[1].is_pipe = true;
assert!(matches!(exercise_streams_zero_alloc(&table, b"/second.txt"), None));
table.in_streams[1].is_pipe = false;
table.last_in_idx = 2;
assert!(matches!(exercise_streams_zero_alloc(&table, b"/second.txt"), None));
table.close_all();
Ok(())
}
});
}
