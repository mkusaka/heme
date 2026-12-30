//! `apps/bjq/test_support_tests.blood`.
#[allow(unused_imports)]
use crate::tests_add_fold::*;
#[allow(unused_imports)]
use crate::tests_builtins::*;
#[allow(unused_imports)]
use crate::tests_cli::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_engine::*;
#[allow(unused_imports)]
use crate::tests_execution::*;
#[allow(unused_imports)]
use crate::tests_fast_array_whole::*;
#[allow(unused_imports)]
use crate::tests_language::*;
#[allow(unused_imports)]
use crate::tests_path::*;
#[allow(unused_imports)]
use crate::tests_path_generator::*;
#[allow(unused_imports)]
use crate::tests_perf_mode_b::*;
#[allow(unused_imports)]
use crate::tests_projection_owned_modules::*;
#[allow(unused_imports)]
use crate::tests_read_origin::*;
#[allow(unused_imports)]
use crate::tests_scalar_eval::*;
#[allow(unused_imports)]
use crate::tests_stdlib::*;
#[allow(unused_imports)]
use crate::tests_strptime::*;
use crate::*;

pub struct TestHost;
impl TestHost {
    pub fn provide() -> rt::service::Provided {
        QUERY_HOST.provide_fixed(&(&Self as &dyn QueryHost))
    }
}
impl QueryHost for TestHost {
    fn refill(
        &self,
        _source: &Input,
        _fd: &mut Option<i32>,
        _data: &mut Bytes,
    ) -> Result<bool, Fault> {
        Ok(true)
    }
    fn release(&self, _fd: &mut Option<i32>) {}
    fn diagnostic(&self, tape: &mut Vec<Str>, text: &str) {
        tape.push_grown(rt::owned(&text));
    }
    fn now_ns(&self) -> i64 {
        0
    }
    fn zone_offset(&self, _seconds: i64) -> Option<i64> {
        Some(0)
    }
    fn zone_name(&self, _offset: i64) -> Str {
        Str::lit("UTC")
    }
    fn no_color(&self) -> bool {
        true
    }
    fn environment(&self) -> Value {
        ObjAccum::new().into_value()
    }
    fn program_name(&self) -> Str {
        Str::lit("hjq")
    }
    fn origin(&self) -> Str {
        Str::lit(".")
    }
    fn directory(&self) -> Str {
        Str::lit(".")
    }
    fn home(&self) -> Str {
        Str::lit(".")
    }
    fn module_file(&self, _path: &OsPath) -> Option<ModuleFile> {
        None
    }
}

/// Runs `filter` over `input` and renders each value compactly, joined by newlines:
/// exactly the bytes a test compares against jq's.
pub fn run_filter(filter: &str, input: &str, compact: bool) -> Result<Str, Fault> {
    run_filter_deep(filter, input, compact, DEFAULT_STACK_BYTES)
}

/// `run_filter` with the recursion cap computed from `stack_bytes`: a deep test calls
/// [[ensure_stack]] first and threads its answer here.
pub fn run_filter_deep(
    filter: &str,
    input: &str,
    compact: bool,
    stack_bytes: u64,
) -> Result<Str, Fault> {
    let vars: Vec<Var> = Vec::new();
    let mut ast: Ast = parse_query_for_stack(rt::owned(&filter), vars, stack_bytes)?;
    let root: NodeId = ast.root;
    let value = decode_document(input.as_bytes(), MAX_DOCUMENT_DEPTH)?;
    let results: Vec<Value> = {
        let _layer_1 = TestHost::provide();

        eval(&mut ast, root, value)?
    };
    let mut out: Bytes = Bytes::with_capacity(128);
    let fmt: Format = Format {
        compact,
        sorted: false,
        zero: false,
        indent: 2,
        tab: false,
        ascii: false,
        color: false,
        seq: false,
    };
    for i in 0..results.len() as u64 {
        if i > 0 {
            rt::push_byte(&mut out, 10);
        }
        render(&results[i as usize].clone(), fmt, 0, &mut out);
    }
    Ok(bytes_to_str(&out).unwrap_or_default())
}

/// Whether `filter` raises any typed fault for `input`.
pub fn refuses(filter: &str, input: &str) -> bool {
    match 'try_3: {
        let _ = match run_filter(filter, input, true) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(Fault { .. }) => true,
    }
}

/// The fault kind `filter` raises for `input`, or `Usage` when it succeeds.
pub fn fault_kind(filter: &str, input: &str) -> FaultKind {
    fault_kind_deep(filter, input, DEFAULT_STACK_BYTES)
}

/// `fault_kind` with the recursion cap computed from `stack_bytes`.
pub fn fault_kind_deep(filter: &str, input: &str, stack_bytes: u64) -> FaultKind {
    match 'try_4: {
        let _ = match run_filter_deep(filter, input, true, stack_bytes) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        Ok(FaultKind::Usage)
    } {
        Ok(v) => v,
        Err(Fault { kind, .. }) => kind,
    }
}

/// A stdio that swallows reads and refuses every write, for contexts that must not print.
pub struct NoWriteStdio;
impl NoWriteStdio {
    pub fn provide() -> rt::service::Provided {
        rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
    }
}
impl rt::sys::Stdio for NoWriteStdio {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        let _ = into.len() as u64;
        Ok(0)
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes.len() as u64;
        Err(rt::sys::io(IoKind::Invalid, "unexpected flush"))
    }
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes.len() as u64;
        Ok(())
    }
    fn eprintln(&self, s: &str) {
        let _ = s.len() as u64;
    }
    fn is_tty(&self, fd: i32) -> bool {
        let _ = fd;
        false
    }
}

/// A compact, unslurped context for the given filter, as `main` would build it.
pub fn make_test_ctx(filter: &str) -> Result<Ctx, Fault> {
    let vars: Vec<Var> = Vec::new();
    let ast: Ast = parse_query(rt::owned(&filter), vars)?;
    let fmt: Format = Format {
        compact: true,
        sorted: false,
        zero: false,
        indent: 2,
        tab: false,
        ascii: false,
        color: false,
        seq: false,
    };
    let style: EmitStyle = EmitStyle::Json;
    Ok(make_ctx(
        ast,
        RunOptions {
            fmt,
            style,
            slurp: false,
            unbuffered: false,
            depth_cap: MAX_DOCUMENT_DEPTH,
        },
    ))
}

/// Runs one command line over `stdin` with fresh in-memory stdio, answering its exit code,
/// stdout text and stderr text.
pub fn cli_text(
    stdin: &str,
    words: &[Str],
) -> Result<(u8, Str, Str), rt::OneOf2<Fault, Malformed>> {
    {
        let _layer_5 = rt::sys::stdio::Capture::provide();
        let _layer_6 = TestHost::provide();

        rt::sys::stdio::Capture::feed_text(stdin);
        let code: u8 = exec_words(words, DEFAULT_STACK_BYTES);
        Ok((
            code,
            rt::sys::stdio::Capture::stdout_text().map_err(rt::OneOf2::B)?,
            rt::sys::stdio::Capture::stderr_text().map_err(rt::OneOf2::B)?,
        ))
    }
}

/// Runs `filter` over raw document `doc`, taking the zero-DOM fast paths when they apply.
pub fn run_doc_bytes(
    filter: &str,
    doc: &[u8],
    fmt: Format,
    style: EmitStyle,
) -> Result<Str, Fault> {
    let vars: Vec<Var> = Vec::new();
    let ast: Ast = parse_query(rt::owned(&filter), vars)?;
    let mut ctx: Ctx = make_ctx(
        ast,
        RunOptions {
            fmt,
            style,
            slurp: false,
            unbuffered: false,
            depth_cap: MAX_DOCUMENT_DEPTH,
        },
    );
    {
        let _layer_7 = NoWriteStdio::provide();
        let _layer_8 = TestHost::provide();

        document(&mut ctx, doc, true)?;
    }
    Ok(bytes_to_str(&ctx.out).unwrap_or_default())
}

/// A fresh temp directory that the caller removes, named after `tag`.
pub fn fresh_dir(tag: &str) -> Result<Str, IoError> {
    let d: TempDir = rt::TempDir::with_prefix(&rt::text(&[&"bjq_", &tag]))?;
    Ok(rt::TempDir::keep(d))
}

pub(crate) fn raw_words(args: &[Str]) -> Vec<Bytes> {
    let mut raw: Vec<Bytes> = Vec::with_capacity(args.len());
    for arg in args.iter() {
        raw.push_grown(heme_cli::raw_arg(arg, &[]));
    }
    raw
}

pub(crate) fn parse_args_from(args: &[Str]) -> Result<Cli, Fault> {
    let raw = raw_words(args);
    parse_raw_args_from_depth(&raw, MAX_DOCUMENT_DEPTH)
}

pub(crate) fn exec_words(args: &[Str], stack_bytes: u64) -> u8 {
    let raw = raw_words(args);
    exec_raw_words(&raw, stack_bytes)
}
