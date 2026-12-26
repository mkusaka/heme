//! Shared fixtures, argument parsing and output capture for bgrep tests.
use super::*;

/// Test-only lossy view of the raw-byte path formatters: most fixtures are UTF-8, so
/// `path_lossy` returns exactly the text the assertions pinned before paths became bytes.
pub fn t_dp(path: &[u8], strip_dot: bool) -> String {
    let b = display_path_bytes(path, strip_dot);
    path_lossy(&b[..])
}

pub fn t_dp_for(path: &[u8], strip_dot: bool, target_os: u8) -> String {
    let b = display_path_bytes_for(path, strip_dot, target_os);
    path_lossy(&b[..])
}

pub fn t_msp(root: &[u8], prefix_mode: RootPrefix) -> String {
    let b = make_shown_prefix_bytes(root, prefix_mode);
    path_lossy(&b[..])
}

pub fn t_msp_in(root: &[u8], prefix_mode: RootPrefix, flavor: path::PathFlavor) -> String {
    let b = make_shown_prefix_bytes_in(root, prefix_mode, flavor);
    path_lossy(&b[..])
}

pub fn t_fsl_in(
    shown_prefix: &[u8],
    parent_rel: &[u8],
    leaf: &[u8],
    need_path: bool,
    flavor: path::PathFlavor,
) -> String {
    let b = format_shown_leaf_bytes_in(shown_prefix, parent_rel, leaf, need_path, flavor);
    path_lossy(&b[..])
}

/// An empty temp root named `name`, replaced so a rerun never inherits a previous fixture.
pub fn t_fresh(name: &str) -> Result<String, Failure> {
    let root = os::temp_dir("/tmp", name)?;
    sys::Fs::remove_tree(&root)?;
    sys::Fs::make_dir_all(&root)?;
    Ok(root)
}

/// Writes `text` verbatim under `root` and returns the path.
pub fn t_text(root: &str, name: &str, text: &str) -> Result<String, sys::IoError> {
    let p = t_host_join(root, name);
    let v = text.as_bytes().to_vec();
    sys::Fs::write(&p, &v)?;
    Ok(p.clone())
}

/// Writes `pre` bytes, then `nul_run` NUL bytes, then `post` bytes, and returns the path.
pub fn t_binary(
    root: &str,
    name: &str,
    pre: &str,
    nul_run: usize,
    post: &str,
) -> Result<String, sys::IoError> {
    t_binary_records(root, name, pre, nul_run, post, 0)
}

/// Writes `n` NUL bytes under `root` and returns the path.
pub fn t_nuls(root: &str, name: &str, n: usize) -> Result<String, sys::IoError> {
    t_binary(root, name, "", n, "")
}

/// Whether `out` is exactly `body` followed by `--null-data`'s NUL terminator.
pub fn t_record(out: &str, body: &str) -> bool {
    out.len() == body.len() + 1 && out.starts_with(body) && out.as_bytes()[out.len() - 1] == 0
}

/// Parses `argv` exactly as `main` does (config expansion excluded), with `rg`'s pipe defaults.
pub fn t_opts(argv: &[String]) -> Result<Options, Fault> {
    let mut opts = parse_argv(argv)?;
    normalize_multiline(&mut opts);
    apply_output_defaults(
        &mut opts,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    Ok(opts)
}

/// Whether `parse_argv` rejects `argv` with `Fault.Usage`.
pub fn t_parse_fails(argv: &[String]) -> bool {
    match (|| -> Result<bool, Fault> {
        let _o = parse_argv(argv)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help | Fault::Version | Fault::TypeList) => false,
    }
}

/// Searches one explicit file through the single-file entry point and returns `(hit, stdout)`.
pub fn t_search(
    path: &str,
    args: &[String],
    origin: PathOrigin,
) -> Result<(FileHit, String), Failure> {
    let opts = t_opts(args)?;
    let e = Engine::new(&opts)?;
    let color = matches!(opts.color, sys::ColorMode::Always);
    let shape = file_shape(&opts);
    let mut ctx = Ctx::new(opts.before, opts.after);
    if matches!(shape, Shape::Context) {
        ctx.begin_file();
    }
    let mut scratch = Vec::with_capacity(READ_BLOCK);
    let mut sink = Vec::new();
    let hit = search_file(
        path.as_bytes(),
        &opts,
        &e,
        color,
        origin,
        &mut scratch,
        &mut sink,
        &mut ctx,
        SinkMode::Buffer,
    )?;
    Ok((hit, from_utf8_lossy(&sink[..])))
}

/// Searches one compressed file through the decompressing entry point.
pub fn t_zip(path: &str, argv: &[String]) -> Result<(FileHit, String), Failure> {
    let opts = t_opts(argv)?;
    let e = Engine::new(&opts)?;
    let color = matches!(opts.color, sys::ColorMode::Always);
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(opts.before, opts.after);
    let hit = search_compressed_path(
        path.as_bytes(),
        &opts,
        &e,
        color,
        file_shape(&opts),
        &mut sink,
        &mut ctx,
        SinkMode::Buffer,
    )?;
    Ok((hit, from_utf8_lossy(&sink[..])))
}

pub fn t_cleanup(root: &str) {
    let _ok = (|| -> Result<bool, sys::IoError> {
        sys::Fs::remove_tree(root)?;
        Ok(true)
    })()
    .unwrap_or(false);
}

/// Joins `base` and `'/'`-separated `rel` components with the host OS's path flavor (`'/'` on
/// POSIX, `'\\'` on Windows) so test expectations match walker output on every platform.
pub fn t_host_join(base: &str, rel: &str) -> String {
    let part = t_host_path(rel);
    path::join_in(path::host_flavor(), base, &part)
}

/// Converts a POSIX `'/'`-separated path fragment to the host OS's path separator.
pub fn t_host_path(posix_rel: &str) -> String {
    let sep = path_sep_for(path::host_flavor());
    if sep == b'/' {
        return posix_rel.to_string();
    }
    let mut out = String::with_capacity(posix_rel.len());
    // Slice-run copy: only ASCII '/' becomes the host separator, so multi-byte UTF-8 scalars
    // from a Unicode test path cross over whole and never reach `push_byte` (which refuses >= 128).
    let mut run_start: usize = 0;
    for i in 0..posix_rel.len() {
        if posix_rel.as_bytes()[i] == b'/' {
            if i > run_start {
                out.push_str(&posix_rel[run_start..i]);
            }
            out.push_str(&from_scalar(sep as u32));
            run_start = i + 1;
        }
    }
    if run_start < posix_rel.len() {
        out.push_str(&posix_rel[run_start..]);
    }
    out
}

/// Parses a test argument list via `parse_argv`.
pub fn argv_opts(argv: &[String]) -> Result<Options, Fault> {
    let mut opts = parse_argv(argv)?;
    normalize_multiline(&mut opts);
    Ok(opts)
}

/// Whether `parse_argv` rejects `argv` with `Fault.Usage`.
pub fn parse_fails(argv: &[String]) -> bool {
    t_parse_fails(argv)
}

/// Runs a directory search through the live parallel walker and returns `(matched, stdout)`.
pub fn t_walk_hits(root: &str, args: &[String]) -> Result<(bool, String), Failure> {
    let (res, out) = t_walk_result(root, args)?;
    Ok((res.matched, out))
}

/// Runs one `par_search_dir` at `workers` and returns `(matched, had_error, stdout)`.
pub fn t_parallel_walk(
    root: &str,
    opts: &Options,
    workers: usize,
) -> Result<(bool, bool, String), Failure> {
    let e = Engine::new(opts)?;
    let mut totals = Totals {
        searches: 0,
        matched_files: 0,
        bytes: 0,
        lines: 0,
        matches: 0,
        ..Totals::default()
    };
    let mut sink = Vec::with_capacity(4096);
    let mut ctx = Ctx::new(opts.before, opts.after);
    let excludes = walk_excludes(&opts.globs);
    let out = par_search_dir(
        root.as_bytes(),
        RootPrefix::Keep,
        None,
        &excludes[..],
        opts,
        &e,
        false,
        workers,
        SinkMode::Buffer,
        &mut totals,
        &mut sink,
        &mut ctx,
    )?;
    Ok((out.matched, out.had_error, to_str(&sink)?))
}

/// Creates file link `link` pointing at `target` (`ln -s` on POSIX, `mklink` on Windows; returns
/// `false` cleanly on unprivileged Windows without Developer Mode).
pub fn t_link_file(target: &str, link: &str) -> Result<bool, sys::IoError> {
    test::try_make_file_link(link, target)
}

pub fn traversal_bytes(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

/// Creates the FIFO `path` through `mkfifo` (a test's only way to build a real pipe).
pub fn t_mkfifo(path: &str) -> bool {
    let mut cmd = sys::command("mkfifo");
    sys::arg(&mut cmd, path);
    match (|| -> Result<bool, Failure> {
        let _o = sys::Process::run(&cmd)?;
        Ok(true)
    })() {
        Ok(v) => v,
        Err(Failure::Io(sys::IoError { .. })) => false,
        Err(e) => panic!("{e:?}"),
    }
}

/// Runs a directory search through the live parallel walker and returns `(outcome, stdout)`.
pub fn t_walk_result(root: &str, args: &[String]) -> Result<(ParDirOutcome, String), Failure> {
    let opts = t_opts(args)?;
    let mut totals = Totals::default();
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(0, 0);
    let res = par_search_dir(
        root.as_bytes(),
        RootPrefix::Keep,
        None,
        &[],
        &opts,
        &Engine::new(&opts)?,
        false,
        2,
        SinkMode::Buffer,
        &mut totals,
        &mut sink,
        &mut ctx,
    )?;
    Ok((res, from_utf8_lossy(&sink[..])))
}

/// Writes `head`, then `nuls` NUL bytes, then `tail`, then `tail_nuls` NUL bytes.
pub fn t_binary_records(
    root: &str,
    name: &str,
    head: &str,
    nuls: usize,
    tail: &str,
    tail_nuls: usize,
) -> Result<String, sys::IoError> {
    let p = t_host_join(root, name);
    let mut v = head.as_bytes().to_vec();
    for _i in 0..nuls {
        v.push(0);
    }
    let tb = tail.as_bytes().to_vec();
    v.extend_from_slice(&tb[..]);
    for _i in 0..tail_nuls {
        v.push(0);
    }
    sys::Fs::write(&p, &v)?;
    Ok(p.clone())
}

/// Whether UTF-8 `argv` passes `--no-config` as an actual flag (before `--` and not as a value).
pub fn argv_has_no_config(argv: &[String]) -> bool {
    let raw = roots_from_text(argv);
    argv_has_no_config_bytes(&raw[..])
}

/// Formats `--type-list` after applying any `--type-add` / `--type-clear` flags in UTF-8 `argv`.
pub fn format_type_list_for_argv(argv: &[String]) -> String {
    let raw = roots_from_text(argv);
    format_type_list_for_argv_bytes(&raw[..])
}

/// Parses a slice of UTF-8 CLI arguments (excluding `argv[0]`).
pub fn parse_argv(argv: &[String]) -> Result<Options, Fault> {
    let raw = roots_from_text(argv);
    parse_argv_bytes(&raw[..])
}
