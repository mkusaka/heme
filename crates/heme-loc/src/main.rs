//! `apps/blood-loc/main.blood`.
use crate::*;

/// The release triple: the one place this build's `X.Y.Z` is stated. `--help` and `--version`
/// derive from it.
pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

/// `--version`'s line and the name `cli.parse_versioned` is told, derived so the number above is
/// the only copy.
pub const VERSION: &str = concat!("hloc ", env!("CARGO_PKG_VERSION"));

/// The one-line help header, kept beside the `Cli` spec that renders every option row.
pub const ABOUT: &str = concat!(
    "hloc ",
    env!("CARGO_PKG_VERSION"),
    " — fast code line counter"
);

#[derive(Debug)]
pub enum Fault {
    Help,
    Version,
    Completion(Str),
    Usage(Str),
}

#[derive(Debug)]
pub struct Options {
    pub roots: Vec<OsPath>,
    pub excludes: Vec<heme_walk::Glob>,
    pub type_mask: u64,
    pub threads: u64,
    pub sort: SortKey,
    pub style: TableStyle,
    pub hidden: bool,
    pub no_ignore: bool,
    pub files: bool,
    pub json: bool,
}

#[derive(Debug)]
pub(crate) struct Cli {
    pub threads: u64,
    pub hidden: bool,
    pub no_ignore: bool,
    pub exclude: Vec<Str>,
    pub types: Vec<Str>,
    pub sort: Option<Str>,
    pub files: bool,
    pub json: bool,
    pub compact: bool,
    pub paths: Vec<heme_cli::RawOperand>,
}

/// The complete CLI spec, with its header and `--version` line.
pub fn command_spec() -> heme_cli::Spec {
    let mut spec: heme_cli::Spec = heme_cli::root(Str::lit("hloc"), Str::from(ABOUT));
    <Cli as heme_cli::Command>::spec(&mut spec, heme_cli::ROOT_CMD);
    heme_cli::with_version(spec, VERSION)
}

/// The single `--help` page, derived from `Cli` and `ABOUT`.
pub fn usage_text() -> Str {
    heme_cli::help(
        &command_spec(),
        heme_cli::ROOT_CMD,
        heme_cli::HelpLevel::Long,
    )
}

pub(crate) fn parse_sort(s: &str) -> Result<SortKey, Fault> {
    if s == "code" {
        Ok(SortKey::Code)
    } else if s == "files" {
        Ok(SortKey::Files)
    } else if s == "lines" {
        Ok(SortKey::Lines)
    } else if s == "comments" {
        Ok(SortKey::Comments)
    } else if s == "blanks" {
        Ok(SortKey::Blanks)
    } else if s == "bytes" {
        Ok(SortKey::Bytes)
    } else if s == "name" {
        Ok(SortKey::Name)
    } else {
        Err(Fault::Usage(rt::text(&[
            &"hloc: invalid --sort value '",
            &s,
            &"'; expected files, lines, code, comments, blanks, bytes, or name",
        ])))
    }
}

/// Parses raw OS-byte argv (without argv[0]) into validated `Options`, keeping non-UTF-8 paths exact.
pub fn parse_args_bytes(raw_args: &[Bytes]) -> Result<Options, Fault> {
    let c: Cli = match 'try_1: {
        let m: heme_cli::Matches = match heme_cli::matches_bytes(command_spec(), raw_args) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(
            match <Cli as heme_cli::Command>::decode(&m, heme_cli::ROOT_CMD) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            },
        )
    } {
        Ok(v) => v,
        Err(heme_cli::Usage { kind, message, .. }) => {
            return Err(match kind {
                heme_cli::UsageKind::Version => Fault::Version,
                heme_cli::UsageKind::Help(..) => Fault::Help,
                heme_cli::UsageKind::Completion(..) => Fault::Completion(message),
                heme_cli::UsageKind::Error(..) => Fault::Usage(message),
            });
        }
    };
    let Cli {
        threads,
        hidden,
        no_ignore,
        exclude,
        types,
        sort: sort_opt,
        files,
        json,
        compact,
        paths,
    } = c;
    let sort: SortKey = match &sort_opt {
        Some(value) => parse_sort(value)?,
        None => SortKey::Code,
    };
    let type_mask: u64 = build_type_mask(&types)?;
    let mut excludes: Vec<heme_walk::Glob> = Vec::new();
    for i in 0..exclude.len() as u64 {
        excludes.push(heme_walk::Glob::parse(&exclude[i as usize]));
    }
    let mut roots: Vec<OsPath> = Vec::with_capacity(paths.len());
    for op in paths {
        roots.push(op.path);
    }
    if roots.is_empty() {
        roots.push(rt::OsPath::from_str("."));
    }
    let style: TableStyle = if compact {
        TableStyle::Compact
    } else {
        TableStyle::Full
    };
    Ok(Options {
        threads,
        roots,
        excludes,
        type_mask,
        sort,
        style,
        hidden,
        no_ignore,
        files,
        json,
    })
}

pub(crate) fn build_type_mask(types: &Vec<Str>) -> Result<u64, Fault> {
    assert!(LANG_COUNT < 64);
    if types.is_empty() {
        return Ok((1u64 << LANG_COUNT) - 1);
    }
    let mut mask: u64 = 0;
    for t in 0..types.len() as u64 {
        let s = &types[t as usize];
        let mut start: u64 = 0;
        for i in 0..(s.len() as u64 + 1) {
            if i == s.len() as u64 || s.as_bytes()[i as usize] == 44 {
                let mut lo: u64 = start;
                let mut hi: u64 = i;
                while lo < hi
                    && (s.as_bytes()[lo as usize] == b' ' || s.as_bytes()[lo as usize] == b'\t')
                {
                    lo = lo + 1;
                }
                while hi > lo
                    && (s.as_bytes()[(hi - 1) as usize] == b' '
                        || s.as_bytes()[(hi - 1) as usize] == b'\t')
                {
                    hi = hi - 1;
                }
                if lo >= hi {
                    return Err(Fault::Usage(Str::lit(
                        "hloc: empty language type in -t/--type",
                    )));
                }
                let mut matched: bool = false;
                for l in 0..LANG_COUNT {
                    if lang_matches_type(&LANGS[l as usize], s, lo, hi) {
                        mask = mask | (1u64 << l);
                        matched = true;
                    }
                }
                if !matched {
                    let tok = &s[lo as usize..hi as usize];
                    return Err(Fault::Usage(rt::text(&[
                        &"hloc: unknown language type '",
                        &tok,
                        &"'; try `hloc --help`",
                    ])));
                }
                start = i + 1;
            }
        }
    }
    Ok(mask)
}

/// Runs a complete count and appends rendered output to `out`; returns exit code (`0` or `2`).
pub fn execute(opts: &Options, out: &mut Bytes) -> u8 {
    let mut valid_roots: Vec<(u64, FileKind)> = Vec::new();
    let mut had_error: bool = false;
    for ri in 0..opts.roots.len() as u64 {
        let root = &opts.roots[ri as usize];
        let k_opt: Option<FileKind> = match 'try_10: {
            Ok(Some(
                (match rt::sys::fs::stat_follow_os(root) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                })
                .kind,
            ))
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => {
                rt::sys::stdio::eprintln(&rt::text(&[
                    &"hloc: ",
                    &display_path_bytes(root.view_of()),
                    &": ",
                    &kind,
                ]));
                None
            }
        };
        if let Some(fk) = k_opt {
            valid_roots.push((ri, fk));
        } else {
            had_error = true;
        }
    }
    if valid_roots.is_empty() && !opts.json {
        return 2;
    }
    let sel = Selection {
        mask: opts.type_mask,
        hidden: opts.hidden,
        files: opts.files,
        relative: opts.files && opts.roots.len() == 1,
    };
    let workers = heme_walk::compute_fd_plan(opts.threads).workers;
    let global_ig: Option<Str> = if opts.no_ignore {
        None
    } else {
        heme_walk::resolve_global_ignore_env()
    };
    let mut result: Results = Results::empty();
    let mut fbuf: Bytes = Bytes::new();
    for &entry in valid_roots.iter() {
        let (ri, fk) = entry;
        let root = &opts.roots[ri as usize];
        if matches!(fk, FileKind::Dir) {
            walk_root(
                root,
                0,
                sel,
                opts.no_ignore,
                &opts.excludes,
                &global_ig,
                workers,
                &mut result,
            );
        } else if matches!(fk, FileKind::File) {
            let name = if let Some(n) = root.file_name() {
                n
            } else {
                root.view_of()
            };
            if let Some(id) = sel.pick_bytes(name) {
                count_root_file(root, id, sel.files, &mut fbuf, &mut result);
            }
        }
    }
    sort_diagnostics(&mut result.diagnostics);
    let Results {
        totals,
        rows: mut file_rows,
        diagnostics,
    } = result;
    for d in diagnostics.iter() {
        rt::sys::stdio::eprintln(&rt::text(&[&"hloc: ", &d.message]));
        had_error = true;
    }
    let mut rows: Vec<LangRow> = Vec::new();
    let mut grand: Counts = Counts::zero();
    for l in 0..LANG_COUNT {
        if totals[l as usize].files > 0 {
            grand.add(totals[l as usize]);
            rows.push(LangRow {
                lang: LANGS[l as usize].id,
                counts: totals[l as usize],
            });
        }
    }
    sort_langs(&mut rows, opts.sort);
    if opts.files {
        sort_files(&mut file_rows, opts.sort);
    }
    if opts.json {
        render_json(&rows, file_rows, grand, opts.files, out);
    } else {
        render_table(&rows, &file_rows, grand, opts.files, opts.style, out);
    }
    if had_error { 2 } else { 0 }
}

pub(crate) fn write_quiet_epipe(bytes: &[u8]) -> u8 {
    match 'try_14: {
        let _ = match rt::sys::stdio::write_out_or_broken_pipe(bytes) {
            Ok(v) => v,
            Err(e) => break 'try_14 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(IoError { kind, .. }) => {
            rt::sys::stdio::eprintln(&rt::text(&[&"hloc: stdout: ", &kind]));
            2
        }
    }
}

pub fn main() -> u8 {
    {
        rt::sys::process::ignore_sigpipe();
        let raw_args: Vec<Bytes> = rt::os::args_bytes();
        match 'try_15: {
            let opts: Options = match parse_args_bytes(&raw_args) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            let mut out: Bytes = Bytes::with_capacity(4096);
            let code: u8 = execute(&opts, &mut out);
            let wcode: u8 = if !out.is_empty() {
                write_quiet_epipe(&out)
            } else {
                0
            };
            Ok(if wcode != 0 { wcode } else { code })
        } {
            Ok(v) => v,
            Err(Fault::Help) => write_quiet_epipe(usage_text().as_bytes()),
            Err(Fault::Version) => write_quiet_epipe(rt::text(&[&VERSION, &"\n"]).as_bytes()),
            Err(Fault::Completion(script)) => write_quiet_epipe(script.as_bytes()),
            Err(Fault::Usage(message)) => {
                rt::sys::stdio::eprintln(&rt::text::trim_end(&message));
                2
            }
        }
    }
}
