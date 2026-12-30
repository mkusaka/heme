//! `apps/bgrep/test_helpers_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_alt_perf::*;
#[allow(unused_imports)]
use crate::tests_binary::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_compression::*;
#[allow(unused_imports)]
use crate::tests_count_simd::*;
#[allow(unused_imports)]
use crate::tests_fragments::*;
#[allow(unused_imports)]
use crate::tests_glob_not::*;
#[allow(unused_imports)]
use crate::tests_l1_bgrep_fast::*;
#[allow(unused_imports)]
use crate::tests_matching::*;
#[allow(unused_imports)]
use crate::tests_output::*;
#[allow(unused_imports)]
use crate::tests_parallel::*;
#[allow(unused_imports)]
use crate::tests_types::*;
#[allow(unused_imports)]
use crate::tests_walk::*;
#[allow(unused_imports)]
use crate::tests_expanded_parallel::*;

/// Test-only lossy view of the raw-byte path formatters: most fixtures are UTF-8, so
/// `path_lossy` returns exactly the text the assertions pinned before paths became bytes.
pub fn t_dp(path: &[u8], strip_dot: bool) -> Str {
let b: Bytes = display_path_bytes(path, strip_dot);
path_lossy(&b)
}

pub fn t_dp_for(path: &[u8], strip_dot: bool, target_os: u8) -> Str {
let b: Bytes = display_path_bytes_for(path, strip_dot, target_os);
path_lossy(&b)
}

pub fn t_msp(root: &[u8], prefix_mode: RootPrefix) -> Str {
let b: Bytes = make_shown_prefix_bytes(root, prefix_mode, rt::path::host_flavor());
path_lossy(&b)
}

pub fn t_msp_in(root: &[u8], prefix_mode: RootPrefix, flavor: PathFlavor) -> Str {
let b: Bytes = make_shown_prefix_bytes(root, prefix_mode, flavor);
path_lossy(&b)
}

pub fn t_fsl_in(shown_prefix: &[u8], parent_rel: &[u8], leaf: &[u8], need_path: bool, flavor: PathFlavor) -> Str {
let b: Bytes = format_shown_leaf(shown_prefix, parent_rel, leaf, need_path, flavor);
path_lossy(&b)
}

/// An empty temp root named `name`, replaced so a rerun never inherits a previous fixture.
pub fn t_fresh(name: &str) -> Result<Str, rt::OneOf2<Errno, IoError>> {
let root: Str = rt::os::temp_dir("/tmp", name).map_err(rt::OneOf2::A)?;
rt::sys::fs::remove_tree(&root).map_err(rt::OneOf2::B)?;
rt::sys::fs::make_dir_all(&root).map_err(rt::OneOf2::B)?;
Ok(root)
}

/// Writes `text` verbatim under `root` and returns the path.
pub fn t_text(root: &str, name: &str, text: &str) -> Result<Str, IoError> {
let p: Str = t_host_join(root, name);
let v: Vec<u8> = text.as_bytes().to_vec();
rt::sys::fs::write(&p, &v)?;
Ok(p.clone())
}

/// Writes `pre` bytes, then `nul_run` NUL bytes, then `post` bytes, and returns the path.
pub fn t_binary(root: &str, name: &str, pre: &str, nul_run: u64, post: &str) -> Result<Str, IoError> {
t_binary_records(root, name, pre, nul_run, post, 0)
}

/// Writes `n` NUL bytes under `root` and returns the path.
pub fn t_nuls(root: &str, name: &str, n: u64) -> Result<Str, IoError> {
t_binary(root, name, "", n, "")
}

/// Whether `out` is exactly `body` followed by `--null-data`'s NUL terminator.
pub fn t_record(out: &str, body: &str) -> bool {
out.len() as u64 == body.len() as u64 + 1 && out.starts_with(body) && out.as_bytes()[out.len() - 1] == 0
}

/// Parses `argv` exactly as `main` does (config expansion excluded), with `rg`'s pipe defaults.
pub fn t_opts(argv: &[Str]) -> Result<Options, Fault> {
let mut opts: Options = parse_argv(argv)?;
normalize_multiline(&mut opts);
apply_output_defaults(&mut opts, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
Ok(opts)
}

/// Whether `parse_argv` rejects `argv` with `Fault.Usage`.
pub fn t_parse_fails(argv: &[Str]) -> bool {
match 'try_1: {
let _o: Options = match parse_argv(argv) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help | Fault::Version | Fault::TypeList) => false, }
}

/// Searches one explicit file through the single-file entry point and returns `(hit, stdout)`.
pub fn t_search(path: &str, args: &[Str], origin: PathOrigin) -> Result<(FileHit, Str), rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let opts: Options = t_opts(args).map_err(rt::OneOf4::B)?;
let e: Engine = Engine::new(&opts).map_err(rt::OneOf4::D)?;
let color: bool = matches!(opts.color, ColorMode::Always);
let shape: Shape = file_shape(&opts);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
if matches!(shape, Shape::Context) {
Ctx::begin_file(&mut ctx);
}
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut sink: Bytes = Bytes::new();
let hit: FileHit = search_file(path.as_bytes(), &opts, &e, color, origin, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
Ok((hit, rt::text::from_utf8_lossy(&sink)))
}

/// Searches one compressed file through the decompressing entry point.
pub fn t_zip(path: &str, argv: &[Str]) -> Result<(FileHit, Str), rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let opts: Options = t_opts(argv).map_err(rt::OneOf4::B)?;
let e: Engine = Engine::new(&opts).map_err(rt::OneOf4::D)?;
let color: bool = matches!(opts.color, ColorMode::Always);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let hit: FileHit = search_compressed_path(path.as_bytes(), &opts, &e, color, file_shape(&opts), &mut sink, &mut ctx, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
Ok((hit, rt::text::from_utf8_lossy(&sink)))
}

pub fn t_cleanup(root: &str) {
let _ok: bool = match 'try_2: {
match rt::sys::fs::remove_tree(root) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };

}

pub struct EmptyEnv;
impl EmptyEnv {
pub fn provide() -> rt::service::Provided {
rt::sys::ENV.provide_fixed(&(&Self as &dyn rt::sys::Env))
}
}
impl rt::sys::Env for EmptyEnv {
fn var(&self, _name: &str) -> Option<Str> {
None
}
fn var_bytes(&self, _name: &str) -> Option<Bytes> {
None
}
fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
Vec::new()
}
fn arg(&self, _i: u64) -> Option<Str> {
None
}
fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
None
}
fn hostname(&self) -> Result<Str, IoError> {
Ok(Str::lit("test"))
}
}

/// Joins `base` and `'/'`-separated `rel` components with the host OS's path flavor (`'/'` on
/// POSIX, `'\\'` on Windows) so test expectations match walker output on every platform.
pub(crate) fn t_host_join(base: &str, rel: &str) -> Str {
let part: Str = t_host_path(rel);
rt::path::join_in(rt::path::host_flavor(), base, &part)
}

/// Converts a POSIX `'/'`-separated path fragment to the host OS's path separator.
pub(crate) fn t_host_path(posix_rel: &str) -> Str {
let sep: u8 = path_sep_for(rt::path::host_flavor());
if sep == b'/' {
return rt::owned(&posix_rel);
}
let mut out: Str = Str::with_capacity(posix_rel.len());
// Slice-run copy: only ASCII '/' becomes the host separator, so multi-byte UTF-8 scalars
// from a Unicode test path cross over whole and never reach `push_byte` (which refuses >= 128).
let mut run_start: u64 = 0;
for i in 0..posix_rel.len() as u64 {
if posix_rel.as_bytes()[i as usize] == b'/' {
if i > run_start {
out.push_str(&posix_rel[run_start as usize..i as usize]);
}
out.push_str(&rt::text::from_scalar(sep as u32));
run_start = i + 1;
}
}
if run_start < posix_rel.len() as u64 {
out.push_str(&posix_rel[run_start as usize..posix_rel.len()]);
}
out
}

/// Parses a test argument list via `parse_argv`.
pub fn argv_opts(argv: &[Str]) -> Result<Options, Fault> {
let mut opts: Options = parse_argv(argv)?;
normalize_multiline(&mut opts);
Ok(opts)
}

/// Whether `parse_argv` rejects `argv` with `Fault.Usage`.
pub fn parse_fails(argv: &Vec<Str>) -> bool {
t_parse_fails(argv)
}

/// Runs a directory search through the live parallel walker and returns `(matched, stdout)`.
pub(crate) fn t_walk_hits(root: &str, args: &[Str]) -> Result<(bool, Str), rt::OneOf3<Errno, Fault, heme_regex::Refused>> {
let (res, out) = t_walk_result(root, args)?;
Ok((res.matched, out))
}

/// Runs one `par_search_dir` at `workers` and returns `(matched, had_error, stdout)`.
pub(crate) fn t_parallel_walk(root: &str, opts: &Options, workers: u64) -> Result<(bool, bool, Str), rt::OneOf3<Errno, Malformed, heme_regex::Refused>> {
let e: Engine = Engine::new(opts).map_err(rt::OneOf3::C)?;
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::with_capacity(4096);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let excludes: Vec<heme_walk::Glob> = walk_excludes(&opts.globs);
let out: ParDirOutcome = par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &excludes, opts, &e, false, workers, SinkMode::Buffer, &mut totals, &mut sink, &mut ctx).map_err(rt::OneOf3::A)?;
Ok((out.matched, out.had_error, bytes_to_str(&sink).map_err(rt::OneOf3::B)?))
}

/// Creates file link `link` pointing at `target` (`ln -s` on POSIX, `mklink` on Windows; returns
/// `false` cleanly on unprivileged Windows without Developer Mode).
pub(crate) fn t_link_file(target: &str, link: &str) -> Result<bool, IoError> {
rt::test::try_make_file_link(link, target)
}

pub(crate) fn traversal_bytes(s: &str) -> Vec<u8> {
s.as_bytes().to_vec()
}

/// Creates the FIFO `path` through `mkfifo` (a test's only way to build a real pipe).
pub(crate) fn t_mkfifo(path: &str) -> bool {
let mut cmd: Command = rt::sys::command("mkfifo");
rt::sys::arg(&mut cmd, path);
match 'try_4: {
let _o: Output = match rt::sys::process::run(&cmd) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(true)
} { Ok(v) => v, Err(rt::OneOf2::A(IoError { .. })) => false, Err(rt::OneOf2::B(Nonzero { .. })) => false, }
}

/// Runs a directory search through the live parallel walker and returns `(outcome, stdout)`.
pub(crate) fn t_walk_result(root: &str, args: &[Str]) -> Result<(ParDirOutcome, Str), rt::OneOf3<Errno, Fault, heme_regex::Refused>> {
let opts: Options = t_opts(args).map_err(rt::OneOf3::B)?;
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let res: ParDirOutcome = par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &[], &opts, &Engine::new(&opts).map_err(rt::OneOf3::C)?, false, 2, SinkMode::Buffer, &mut totals, &mut sink, &mut ctx).map_err(rt::OneOf3::A)?;
Ok((res, rt::text::from_utf8_lossy(&sink)))
}

/// Writes `head`, then `nuls` NUL bytes, then `tail`, then `tail_nuls` NUL bytes.
pub(crate) fn t_binary_records(root: &str, name: &str, head: &str, nuls: u64, tail: &str, tail_nuls: u64) -> Result<Str, IoError> {
let p: Str = t_host_join(root, name);
let mut v: Vec<u8> = head.as_bytes().to_vec();
for _i in 0..nuls {
v.push(0);
}
let tb: Vec<u8> = tail.as_bytes().to_vec();
v.extend_from_slice(&tb);
for _i in 0..tail_nuls {
v.push(0);
}
rt::sys::fs::write(&p, &v)?;
Ok(p.clone())
}

/// Whether UTF-8 `argv` passes `--no-config` as an actual flag (before `--` and not as a value).
pub fn argv_has_no_config(argv: &[Str]) -> bool {
let raw: Vec<Bytes> = roots_from_text(argv);
argv_has_no_config_bytes(&raw)
}

/// Formats `--type-list` after applying any `--type-add` / `--type-clear` flags in UTF-8 `argv`.
pub fn format_type_list_for_argv(argv: &[Str]) -> Str {
let raw: Vec<Bytes> = roots_from_text(argv);
format_type_list_for_argv_bytes(&raw)
}

/// Parses a slice of UTF-8 CLI arguments (excluding `argv[0]`).
pub fn parse_argv(argv: &[Str]) -> Result<Options, Fault> {
let raw: Vec<Bytes> = roots_from_text(argv);
parse_argv_bytes(&raw)
}
