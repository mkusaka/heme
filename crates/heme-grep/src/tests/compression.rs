//! Archive decoding, streaming, external tools and compressed search.
use super::*;

/// Encodes `body` as a pure-Blood gzip member and writes it to `root/name`.
pub fn archive_write_gz(root: &str, name: &str, body: &[u8]) -> Result<String, sys::IoError> {
    let p = t_host_join(root, name);
    sys::Fs::write(&p, &compress::gzip::compress(body))?;
    Ok(p.clone())
}

/// Encodes `body` as a pure-Blood zstd frame and writes it to `root/name`.
pub fn archive_write_zst(root: &str, name: &str, body: &[u8]) -> Result<String, sys::IoError> {
    let p = t_host_join(root, name);
    sys::Fs::write(&p, &compress::zstd::compress(body))?;
    Ok(p.clone())
}

/// Formats `"path":{"text":<json-escaped path>}` via `std.json.push_str`, matching `output.blood`.
pub fn archive_json_path(path: &str) -> String {
    let mut b = Vec::new();
    b.extend_from_slice("\"path\":{\"text\":".as_bytes());
    json::push_str_bytes(&mut b, path.as_bytes());
    b.extend_from_slice("}".as_bytes());
    from_utf8_lossy(&b[..])
}

/// Runs `tool flags -- src` with stdout captured into `out_path`; whether it succeeded.
pub fn compress_with(tool: &str, flags: &[String], src: &str, out_path: &str) -> bool {
    let mut cmd = sys::command(tool);
    for a in flags {
        sys::arg(&mut cmd, a);
    }
    sys::arg(&mut cmd, "--");
    sys::arg(&mut cmd, src);
    cmd.stdout = sys::Stream::File {
        path: out_path.to_string(),
        append: false,
    };
    cmd.stderr = sys::Stream::Null;
    match (|| -> Result<bool, sys::IoError> {
        let out = sys::Process::run_status(&cmd)?;
        match out.status {
            sys::Exit::Code { code } => {
                assert_eq!(code, 0);
                Ok(true)
            }
            _ => {
                unreachable!();
            }
        }
    })() {
        Ok(v) => v,
        Err(sys::IoError {
            kind: sys::IoKind::NotFound,
            ..
        }) => false,
        Err(sys::IoError { .. }) => {
            unreachable!();
        }
    }
}

/// Searches `paths` in order through one `Ctx`, as `main` does for explicit roots.
pub fn archive_zip_seq(paths: &[String], argv: &[String]) -> Result<(bool, String), Failure> {
    let opts = t_opts(argv)?;
    let e = Engine::new(&opts)?;
    let color = matches!(opts.color, sys::ColorMode::Always);
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(opts.before, opts.after);
    let mut matched = false;
    for i in 0..paths.len() {
        let hit = search_compressed_path(
            paths[i].as_bytes(),
            &opts,
            &e,
            color,
            file_shape(&opts),
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )?;
        if hit.matched {
            matched = true;
        }
    }
    Ok((matched, from_utf8_lossy(&sink[..])))
}

/// Counts NUL bytes, so a raw binary dump cannot pass for text.
pub fn count_nuls(s: &str) -> usize {
    let mut n: usize = 0;
    for i in 0..s.len() {
        if s.as_bytes()[i] == 0 {
            n += 1;
        }
    }
    n
}

/// Runs a `-z` directory search through the live parallel walker: `(matched, had_error, stdout)`.
pub fn search_archive_dir(root: &str, argv: &[String]) -> Result<(bool, bool, String), Failure> {
    let (res, out) = t_walk_result(root, argv)?;
    Ok((res.matched, res.had_error, out))
}

/// One `-z` walk at `workers`, with the totals it accumulated. Two runs of the same tree differ
/// only in `elapsed_ns`, which callers never compare: everything else is what the pool must keep
/// identical however many workers split the directory.
pub fn archive_dir_at(
    root: &str,
    argv: &[String],
    workers: usize,
) -> Result<(ParDirOutcome, Totals, String), Failure> {
    let opts = t_opts(argv)?;
    let e = Engine::new(&opts)?;
    let mut totals = Totals::default();
    let mut sink = Vec::with_capacity(4096);
    let mut ctx = Ctx::new(opts.before, opts.after);
    let excludes = walk_excludes(&opts.globs);
    let out = par_search_dir(
        root.as_bytes(),
        RootPrefix::Keep,
        None,
        &excludes[..],
        &opts,
        &e,
        false,
        workers,
        SinkMode::Buffer,
        &mut totals,
        &mut sink,
        &mut ctx,
    )?;
    Ok((out, totals, from_utf8_lossy(&sink[..])))
}

/// `out`'s lines sorted, so an unsorted (`-j > 1`) run's batch interleaving can be compared with
/// `-j 1`: the default `--sort=none` stream promises the same lines, never one arrival order.
pub fn archive_lines_eq(a: &str, b: &str) -> bool {
    let mut x = text::split(a, "\n");
    let mut y = text::split(b, "\n");
    x.sort();
    y.sort();
    if x.len() != y.len() {
        return false;
    }
    for i in 0..x.len() {
        if x[i] != y[i] {
            return false;
        }
    }
    true
}

/// Writes `body` twice: `name.gz` as a gzip member and `name.zst` as a zstd frame.
pub fn archive_write_both(root: &str, name: &str, body: &[u8]) -> Result<(), sys::IoError> {
    let _g = archive_write_gz(root, &format!("{name}.gz"), body)?;
    let _z = archive_write_zst(root, &format!("{name}.zst"), body)?;
    Ok(())
}

#[test]
fn z_and_search_zip_parse_in_every_spelling_and_no_search_zip_turns_it_back_off() {
    assert!(
        t_opts(&["-z".to_string(), "needle".to_string()])
            .unwrap()
            .search_zip
    );
    assert!(
        t_opts(&["--search-zip".to_string(), "needle".to_string()])
            .unwrap()
            .search_zip
    );
    assert!(!t_opts(&["needle".to_string()]).unwrap().search_zip);
    // Last flag wins, like every other bgrep boolean pair.
    assert!(
        !t_opts(&[
            "-z".to_string(),
            "--no-search-zip".to_string(),
            "needle".to_string()
        ])
        .unwrap()
        .search_zip
    );
    assert!(
        t_opts(&[
            "--no-search-zip".to_string(),
            "-z".to_string(),
            "needle".to_string()
        ])
        .unwrap()
        .search_zip
    );
    assert!(help_text().contains("--search-zip"));
    assert_eq!(VERSION_TEXT, format!("hgrep {VERSION_TRIPLE}"));
}

#[test]
fn z_decodes_gzip_and_zstd_into_the_plain_slice_search_explicit_roots() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let dir = test::TempDir::with_prefix("hgrep-zw-exp").unwrap();

        let root = dir.path();
        let body = "needle in gz\nsecond needle line\nplain\n"
            .as_bytes()
            .to_vec();
        let gz = archive_write_gz(&root, "a.txt.gz", &body[..]).unwrap();
        let zst = archive_write_zst(&root, "a.txt.zst", &body[..]).unwrap();
        let (hg, outg) = t_zip(&gz, &["-z".to_string(), "needle".to_string()]).unwrap();
        assert!(hg.matched && hg.matched_lines == 2);
        assert_eq!(
            outg,
            format!("{gz}:needle in gz\n{gz}:second needle line\n")
        );
        let (hz, outz) = t_zip(&zst, &["-z".to_string(), "needle".to_string()]).unwrap();
        assert!(hz.matched && hz.matched_lines == 2);
        assert_eq!(
            outz,
            format!("{zst}:needle in gz\n{zst}:second needle line\n")
        );
        // `-c` and `-l` and `--json` ride the same slice matcher, so they need no `-z` knowledge.
        let (hc, outc) = t_zip(
            &gz,
            &["-z".to_string(), "-c".to_string(), "needle".to_string()],
        )
        .unwrap();
        assert!(hc.matched && outc == format!("{gz}:2\n"));
        let (hl, outl) = t_zip(
            &gz,
            &["-z".to_string(), "-l".to_string(), "needle".to_string()],
        )
        .unwrap();
        assert!(hl.matched && outl == format!("{gz}\n"));
        let (hj, outj) = t_zip(
            &gz,
            &["-z".to_string(), "--json".to_string(), "needle".to_string()],
        )
        .unwrap();
        assert!(hj.matched && hj.matches == 2);
        assert!(outj.contains(&archive_json_path(&gz)));
        assert!(outj.contains("needle in gz"));
        assert!(outj.contains("\"type\":\"match\""));
    };
}

#[test]
fn z_walks_a_directory_plain_files_pass_through_gzip_and_zstd_decode_l_and_json_agree() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let dir = test::TempDir::with_prefix("hgrep-zw-dir").unwrap();

        let root = dir.path();
        let plain = t_text(&root, "b_plain.txt", "needle plain\n").unwrap();
        let src = t_text(&root, "a_src.txt", "needle compressed\n").unwrap();
        let comp_body = "needle compressed\n".as_bytes().to_vec();
        let gz = archive_write_gz(&root, "c_gz.txt.gz", &comp_body[..]).unwrap();
        let zst = archive_write_zst(&root, "d_zst.txt.zst", &comp_body[..]).unwrap();
        let (matched, bad, out) = search_archive_dir(
            &root,
            &[
                "-z".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
        )
        .unwrap();
        assert!(matched && !bad);
        assert_eq!(
            out,
            format!(
                "{src}:needle compressed\n{plain}:needle plain\n{gz}:needle compressed\n{zst}:needle compressed\n"
            )
        );
        let (_m1, _b1, out_l) = search_archive_dir(
            &root,
            &[
                "-z".to_string(),
                "-l".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
        )
        .unwrap();
        assert_eq!(out_l, format!("{src}\n{plain}\n{gz}\n{zst}\n"));
        let (_m2, _b2, out_c) = search_archive_dir(
            &root,
            &[
                "-z".to_string(),
                "-c".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
        )
        .unwrap();
        assert_eq!(out_c, format!("{src}:1\n{plain}:1\n{gz}:1\n{zst}:1\n"));
        let (_m3, _b3, out_j) = search_archive_dir(
            &root,
            &[
                "-z".to_string(),
                "--json".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
        )
        .unwrap();
        assert!(out_j.contains(&archive_json_path(&gz)));
        assert!(out_j.contains("\"text\":\"needle compressed\\n\""));
        // And the same tree without `-z` sees only the plain file's text.
        let (_m4, _b4, out_off) = search_archive_dir(
            &root,
            &[
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
                "-g".to_string(),
                "*.txt".to_string(),
            ],
        )
        .unwrap();
        assert_eq!(
            out_off,
            format!("{src}:needle compressed\n{plain}:needle plain\n")
        );
    };
}

// Issue #11: a flat directory of archives was ONE 64-file work item, so the pool started one
// worker and `-j 1`, `-j 8` and `-j 16` all measured the same wall time. `-z` now splits a
// directory's files at `PAR_ZIP_BATCH_FILES`, and these tests hold every observable to the
// single-threaded answer.
#[test]
fn z_fans_a_flat_archive_tree_across_workers_with_identical_output_and_counts_issue_11() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let dir = test::TempDir::with_prefix("hgrep-zw-par").unwrap();

        let root = dir.path();
        // Eight names, each written as a gzip member and a zstd frame: 16 archives, two matching
        // lines each, in ONE flat directory.
        let mut k: usize = 0;
        while k < 8 {
            let body = format!("needle one {k}\nfiller {k}\nneedle two {k}\n")
                .as_bytes()
                .to_vec();
            archive_write_both(&root, &format!("w{k}"), &body[..]).unwrap();
            k += 1;
        }
        // The fan-out rule itself: `-z` splits at `PAR_ZIP_BATCH_FILES` for both walkers, so a
        // 16-archive directory is more work items than any test's worker count; a plain run keeps
        // its plain batch sizes and this test could not observe the difference.
        let zo = t_opts(&["-z".to_string(), "needle".to_string()]).unwrap();
        let po = t_opts(&["needle".to_string()]).unwrap();
        assert_eq!(walk_batch_files(&zo, PAR_BATCH_FILES), PAR_ZIP_BATCH_FILES);
        assert_eq!(walk_batch_files(&zo, SORT_BATCH_FILES), PAR_ZIP_BATCH_FILES);
        assert_eq!(walk_batch_files(&po, PAR_BATCH_FILES), PAR_BATCH_FILES);
        assert_eq!(walk_batch_files(&po, SORT_BATCH_FILES), SORT_BATCH_FILES);
        assert!(16 / PAR_ZIP_BATCH_FILES >= 8);
        // `--sort=path` is the deterministic order, so more workers must not move one byte.
        let (s1, st1, sout1) = archive_dir_at(
            &root,
            &[
                "-z".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
            1,
        )
        .unwrap();
        let (s8, st8, sout8) = archive_dir_at(
            &root,
            &[
                "-z".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
            8,
        )
        .unwrap();
        assert!(s1.matched && !s1.had_error && s8.matched && !s8.had_error);
        assert_eq!(sout8, sout1);
        assert!(st1.searches == 16 && st8.searches == 16);
        assert!(st1.matched_files == 16 && st8.matched_files == 16);
        assert!(st1.lines == 32 && st8.lines == 32);
        assert!(st1.bytes > 0 && st1.bytes == st8.bytes);
        assert_eq!(st1.matches, st8.matches);
        assert_eq!(st1.bytes_printed, st8.bytes_printed);
        // The default `--sort=none` stream promises the same lines, never one arrival order.
        let (u1, ut1, uout1) =
            archive_dir_at(&root, &["-z".to_string(), "needle".to_string()], 1).unwrap();
        let (u8, ut8, uout8) =
            archive_dir_at(&root, &["-z".to_string(), "needle".to_string()], 8).unwrap();
        assert!(u1.matched && !u1.had_error && u8.matched && !u8.had_error);
        assert!(archive_lines_eq(&uout1, &uout8));
        assert!(ut1.searches == ut8.searches && ut1.matched_files == ut8.matched_files);
        assert!(ut1.lines == ut8.lines && ut1.bytes == ut8.bytes && ut1.matches == ut8.matches);
        assert_eq!(ut1.bytes_printed, ut8.bytes_printed);
        // -l, -c, -m 1 and -q keep their own contract at either pool size.
        let (l1, _lt1, lout1) = archive_dir_at(
            &root,
            &[
                "-z".to_string(),
                "-l".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
            1,
        )
        .unwrap();
        let (l8, _lt8, lout8) = archive_dir_at(
            &root,
            &[
                "-z".to_string(),
                "-l".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
            8,
        )
        .unwrap();
        assert!(l1.matched && l8.matched && lout8 == lout1);
        assert_eq!(text::count(&lout1, "\n"), 16);
        let (c1, ct1, cout1) = archive_dir_at(
            &root,
            &[
                "-z".to_string(),
                "-c".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
            1,
        )
        .unwrap();
        let (c8, ct8, cout8) = archive_dir_at(
            &root,
            &[
                "-z".to_string(),
                "-c".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
            8,
        )
        .unwrap();
        assert!(c1.matched && c8.matched && cout8 == cout1);
        assert_eq!(text::count(&cout1, "\n"), 16);
        assert!(ct1.lines == 32 && ct8.lines == 32);
        let (_m1, mt1, mout1) = archive_dir_at(
            &root,
            &[
                "-z".to_string(),
                "-m".to_string(),
                "1".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
            1,
        )
        .unwrap();
        let (_m8, mt8, mout8) = archive_dir_at(
            &root,
            &[
                "-z".to_string(),
                "-m".to_string(),
                "1".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
            8,
        )
        .unwrap();
        assert!(mout8 == mout1 && mt1.lines == 16 && mt8.lines == 16);
        let (q1, _qt1, qout1) = archive_dir_at(
            &root,
            &[
                "-z".to_string(),
                "-q".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
            1,
        )
        .unwrap();
        let (q8, _qt8, qout8) = archive_dir_at(
            &root,
            &[
                "-z".to_string(),
                "-q".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
            8,
        )
        .unwrap();
        assert!(q1.matched && q8.matched && !q1.had_error && !q8.had_error);
        assert!(qout1.is_empty() && qout8.is_empty());
    };
}

#[test]
fn z_multi_file_worker_parity_keeps_the_walked_binary_nul_rule_issue_11() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let dir = test::TempDir::with_prefix("hgrep-zw-par-bin").unwrap();

        let root = dir.path();
        // A walked compressed file stops at its first decoded NUL: the line before it is searched,
        // the line after it never prints. A bigger pool must not change that verdict.
        let mut body = "needle before\n".as_bytes().to_vec();
        body.push(0);
        let tail = "needle after\nmore\n".as_bytes().to_vec();
        body.extend_from_slice(&tail[..]);
        archive_write_both(&root, "bin", &body[..]).unwrap();
        let plain = "needle text\n".as_bytes().to_vec();
        archive_write_both(&root, "txt", &plain[..]).unwrap();
        let (b1, bt1, bout1) = archive_dir_at(
            &root,
            &[
                "-z".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
            1,
        )
        .unwrap();
        let (b8, bt8, bout8) = archive_dir_at(
            &root,
            &[
                "-z".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
            8,
        )
        .unwrap();
        assert!(b1.matched && b8.matched && !b1.had_error && !b8.had_error);
        assert_eq!(bout8, bout1);
        assert!(bt1.searches == bt8.searches && bt1.matched_files == bt8.matched_files);
        assert!(bt1.lines == bt8.lines && bt1.bytes == bt8.bytes && bt1.matches == bt8.matches);
        assert!(bout1.contains("needle before"));
        assert!(!bout1.contains("needle after"));
        let (_u1, _ut1, uout1) =
            archive_dir_at(&root, &["-z".to_string(), "needle".to_string()], 1).unwrap();
        let (_u8, _ut8, uout8) =
            archive_dir_at(&root, &["-z".to_string(), "needle".to_string()], 8).unwrap();
        assert!(archive_lines_eq(&uout1, &uout8));
    };
}

#[test]
fn z_reports_a_corrupt_gzip_on_stderr_and_exits_2_and_a_walk_gets_a_clean_reason() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let dir = test::TempDir::with_prefix("hgrep-zw-bad").unwrap();

        let root = dir.path();
        let bad = t_text(&root, "bad.txt.gz", "this is not gzip data\n").unwrap();
        let zopts = t_opts(&["-z".to_string(), "needle".to_string()]).unwrap();
        let zeng = Engine::new(&zopts).unwrap();
        let mut zsink = Vec::new();
        let mut zctx = Ctx::new(0, 0);
        let code = match (|| -> Result<i32, SearchError> {
            let _h = search_compressed_path(
                bad.as_bytes(),
                &zopts,
                &zeng,
                false,
                Shape::Plain,
                &mut zsink,
                &mut zctx,
                SinkMode::Buffer,
            )?;
            Ok(-1)
        })() {
            Ok(v) => v,
            Err(SearchError::Errno(os::Errno { code })) => code,
            Err(SearchError::NotFound(NotFound)) => -2,
        };
        assert!(is_zip_err(code));
        assert_eq!(zip_err_message(code), "not a valid compressed file");
        assert_eq!(
            fmt_errno_msg(bad.as_bytes(), code),
            format!("hgrep: {bad}: not a valid compressed file")
        );
        // The CLI's own exit code: a decode refusal is `had_error`, never a silent miss.
        let res = run_with_args(
            &["-z".to_string(), "needle".to_string(), bad.clone()],
            &Vec::new(),
        )
        .unwrap();
        assert!(res.had_error && !res.matched);
        assert_eq!(
            exit_code_for(RunResult {
                matched: res.matched,
                had_error: res.had_error,
                quiet: false
            }),
            2
        );
        // A walk diagnoses the same file and still searches its siblings.
        let ok = t_text(&root, "ok.txt", "needle fine\n").unwrap();
        // A walk diagnoses the corrupt file and still searches its sibling; the refusal is what
        // reaches stderr (once) and forces exit 2.
        let (matched, had_error, out) = search_archive_dir(
            &root,
            &[
                "-z".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
        )
        .unwrap();
        assert!(matched && had_error);
        assert_eq!(out, format!("{ok}:needle fine\n"));
    };
}

#[test]
fn z_walks_and_reads_bzip2_files_through_the_tool_fallback() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let dir = test::TempDir::with_prefix("hgrep-zw-bz2").unwrap();

        let root = dir.path();
        let src = t_text(&root, "src.txt", "needle bz2\n").unwrap();
        let bz = t_host_join(&root, "a.txt.bz2");
        let made = compress_with("bzip2", &["-z".to_string(), "-c".to_string()], &src, &bz);
        if made {
            // Explicit: the tool runs in process-list order and the decoded bytes are searched.
            let (hit, out) = t_zip(&bz, &["-z".to_string(), "needle".to_string()]).unwrap();
            assert!(hit.matched && out == format!("{bz}:needle bz2\n"));
            // Walked: the worker provides the process layer for this call, so the tool runs and the
            // decoded bytes stream through the same search (this used to report a worker refusal).
            let (matched, had_error, out_w) = search_archive_dir(
                &root,
                &[
                    "-z".to_string(),
                    "--sort".to_string(),
                    "path".to_string(),
                    "needle".to_string(),
                ],
            )
            .unwrap();
            assert!(matched && !had_error);
            assert_eq!(out_w, format!("{bz}:needle bz2\n{src}:needle bz2\n"));
        }
    };
}

#[test]
fn z_starts_a_fresh_a_b_c_window_for_every_explicit_compressed_file() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let dir = test::TempDir::with_prefix("hgrep-zw-ctx").unwrap();

        let root = dir.path();
        let b1 = "m1 needle\nm2\nm3\n".as_bytes().to_vec();
        let b2 = "m4\nneedle late\nm6\n".as_bytes().to_vec();
        let g1 = archive_write_gz(&root, "a.txt.gz", &b1[..]).unwrap();
        let g2 = archive_write_gz(&root, "b.txt.gz", &b2[..]).unwrap();
        // Two explicit `.gz` roots through one `Ctx`: the second file's leading context line and
        // its `--` gap survive, which they do not when the first file's window leaks into it.
        let (m, out) = archive_zip_seq(
            &[g1.clone(), g2.clone()],
            &[
                "-z".to_string(),
                "-C".to_string(),
                "1".to_string(),
                "needle".to_string(),
            ],
        )
        .unwrap();
        assert!(m);
        assert_eq!(
            out,
            format!("{g1}:m1 needle\n{g1}-m2\n--\n{g2}-m4\n{g2}:needle late\n{g2}-m6\n")
        );
    };
}

#[test]
fn z_runs_the_real_nul_check_on_decoded_bytes_instead_of_dumping_them() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let dir = test::TempDir::with_prefix("hgrep-zw-bin").unwrap();

        let root = dir.path();
        // `BM\n` then a NUL then `xyz\n`: the explicit-binary fixture, gzipped.
        let head = "BM\n".as_bytes().to_vec();
        let tail = "xyz\n".as_bytes().to_vec();
        let mut body: Vec<u8> = Vec::new();
        body.extend_from_slice(&head[..]);
        body.push(0);
        body.extend_from_slice(&tail[..]);
        let gz = archive_write_gz(&root, "bin.txt.gz", &body[..]).unwrap();
        // The decoded bytes are binary, so the matcher takes ripgrep's explicit-binary path: the
        // notice (offset 3, right after `BM\n`) and no raw NUL byte in stdout.
        let (hb, outb) = t_zip(&gz, &["-z".to_string(), "BM".to_string()]).unwrap();
        assert!(hb.matched);
        assert!(outb.contains("binary file matches (found \"\\0\" byte around offset 3)"));
        assert_eq!(count_nuls(&outb), 0);
        assert!(!outb.contains("xyz"));
        // The same file without `-z` is the existing plain-file verdict; `-a` still prints raw text.
        let (ha, outa) =
            t_zip(&gz, &["-z".to_string(), "-a".to_string(), "BM".to_string()]).unwrap();
        assert!(ha.matched && outa.contains("BM"));
        // A pattern the decoded text never holds reports nothing at all, never NULs.
        let (hm, outm) = t_zip(&gz, &["-z".to_string(), "needle".to_string()]).unwrap();
        assert!(!hm.matched && outm.is_empty());
    };
}

#[test]
fn z_counts_and_records_every_match_after_a_nul_in_the_decoded_stream() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let dir = test::TempDir::with_prefix("hgrep-zw-nul-count").unwrap();

        let root = dir.path();
        // Eight NUL bytes then two matching lines, gzipped. The decoded bytes are binary, and every
        // match past the NUL must still count: the plain explicit-binary file of the same bytes
        // answers 2, so `-z` answers 2 too (the old single binary hit said 1).
        let src = path::join(&root, "zero.txt");
        let mut body = Vec::with_capacity(64);
        let mut z: usize = 0;
        while z < 8 {
            body.push(0);
            z += 1;
        }
        let two = "needle\nneedle\n".as_bytes().to_vec();
        body.extend_from_slice(&two[..]);
        sys::Fs::write(&src, &body).unwrap();
        let gz = path::join(&root, "zero.txt.gz");
        assert!(compress_with("gzip", &["-c".to_string()], &src, &gz));
        let (hc, outc) = t_zip(
            &gz,
            &["-z".to_string(), "-c".to_string(), "needle".to_string()],
        )
        .unwrap();
        assert!(hc.matched && hc.matched_lines == 2);
        assert_eq!(outc, format!("{gz}:2\n"));
        let (hcm, outcm) = t_zip(
            &gz,
            &[
                "-z".to_string(),
                "--count-matches".to_string(),
                "needle".to_string(),
            ],
        )
        .unwrap();
        assert!(hcm.matched && outcm == format!("{gz}:2\n"));
        let (hl, outl) = t_zip(
            &gz,
            &["-z".to_string(), "-l".to_string(), "needle".to_string()],
        )
        .unwrap();
        assert!(hl.matched && outl == format!("{gz}\n"));
        let (hj, outj) = t_zip(
            &gz,
            &["-z".to_string(), "--json".to_string(), "needle".to_string()],
        )
        .unwrap();
        assert!(hj.matched && hj.matched_lines == 2 && hj.matches == 2);
        assert!(outj.contains("\"binary_offset\":0"));
        assert!(outj.contains("\"type\":\"match\""));
        let (hd, outd) = t_zip(&gz, &["-z".to_string(), "needle".to_string()]).unwrap();
        assert!(hd.matched && count_nuls(&outd) == 0);
        assert!(outd.contains("binary file matches (found \"\\0\" byte around offset 0)"));
        // 199 needles: nothing is lost to the old single-hit shortcut.
        let many = path::join(&root, "many.txt");
        let mut big = Vec::with_capacity(4096);
        let mut i: usize = 0;
        while i < 8 {
            big.push(0);
            i += 1;
        }
        let line = "needle\n".as_bytes().to_vec();
        let mut j: usize = 0;
        while j < 199 {
            big.extend_from_slice(&line[..]);
            j += 1;
        }
        sys::Fs::write(&many, &big).unwrap();
        let mgz = path::join(&root, "many.txt.gz");
        assert!(compress_with("gzip", &["-c".to_string()], &many, &mgz));
        let (hm, outm) = t_zip(
            &mgz,
            &["-z".to_string(), "-c".to_string(), "needle".to_string()],
        )
        .unwrap();
        assert!(hm.matched && outm == format!("{mgz}:199\n"));
    };
}

/// Writes `body` verbatim and returns its path.
pub fn compressed_write(root: &str, name: &str, body: &str) -> Result<String, sys::IoError> {
    let p = path::join(root, name);
    sys::Fs::write(&p, body.as_bytes())?;
    Ok(p.clone())
}

/// Writes raw `bytes` and returns their path.
pub fn compressed_write_bytes(
    root: &str,
    name: &str,
    bytes: &[u8],
) -> Result<String, sys::IoError> {
    let p = path::join(root, name);
    sys::Fs::write(&p, bytes)?;
    Ok(p.clone())
}

/// A body of repeated `needle` lines at least `size` bytes long.
pub fn compressed_needle_body(size: usize) -> Vec<u8> {
    let line = "needle line with some padding text\n".to_string();
    let mut block = Vec::with_capacity(4096);
    while block.len() < 4096 {
        for i in 0..line.len() {
            block.push(line.as_bytes()[i]);
        }
    }
    let mut body = Vec::with_capacity(size);
    while body.len() < size {
        let room = size - body.len();
        if room >= block.len() {
            body.extend_from_slice(&block[..]);
        } else {
            body.extend_from_slice(&block[..room]);
        }
    }
    body
}

#[test]
fn v016_z_streams_a_large_gzip_and_a_zero_bomb_in_o_1_memory() {
    {
        let dir = test::TempDir::with_prefix("hgrep-z16-mem").unwrap();

        let root = dir.path();
        let big =
            compressed_write_bytes(&root, "big.txt", &compressed_needle_body(8_388_608)).unwrap();
        let big_gz = path::join(&root, "big.txt.gz");
        assert!(compress_with("gzip", &["-c".to_string()], &big, &big_gz));
        // The old path decoded the whole file into one Vec (>= the 8 MiB of output). Streaming
        // through 64 KiB chunks must stay far below that.
        let h0 = heap_bytes();
        let (hit, _out) = t_zip(
            &big_gz,
            &["-z".to_string(), "-c".to_string(), "needle".to_string()],
        )
        .unwrap();
        let h1 = heap_bytes();
        assert!(hit.matched);
        assert!(hit.matched_lines > 200_000);
        assert!((h1.saturating_sub(h0)) < 4_194_304);
        // A zero bomb decodes no line at all: binary detection stops at the first NUL in the first
        // chunk, so even a huge member costs one chunk of memory.
        let zeros = vec![0; 8_388_608];
        let bomb = compressed_write_bytes(&root, "bomb.bin", &zeros).unwrap();
        let bomb_gz = path::join(&root, "bomb.bin.gz");
        assert!(compress_with("gzip", &["-c".to_string()], &bomb, &bomb_gz));
        let b0 = heap_bytes();
        let (bhit, bout) = t_zip(&bomb_gz, &["-z".to_string(), "needle".to_string()]).unwrap();
        let b1 = heap_bytes();
        assert!(!bhit.matched && bout.is_empty());
        assert!((b1.saturating_sub(b0)) < 2_097_152);
    };
}

#[test]
fn v016_z_emits_matches_decoded_before_a_late_truncation_or_crc_failure_and_l_still_lists() {
    {
        let dir = test::TempDir::with_prefix("hgrep-z16-late").unwrap();

        let root = dir.path();
        let body = compressed_needle_body(262_144);
        let src = compressed_write_bytes(&root, "src.txt", &body).unwrap();
        let full = path::join(&root, "full.txt.gz");
        assert!(compress_with("gzip", &["-c".to_string()], &src, &full));
        let gz = sys::Fs::read(&full).unwrap();
        assert!(gz.len() > 8);
        // Drop the 4-byte ISIZE: every line decoded before it must still reach the sink.
        let mut cut = Vec::with_capacity(gz.len() - 4);
        cut.extend_from_slice(&gz[..gz.len() - 4]);
        let trunc = compressed_write_bytes(&root, "trunc.txt.gz", &cut).unwrap();
        let mut tsink = Vec::new();
        let mut tctx = Ctx::new(0, 0);
        let topts = t_opts(&["-z".to_string(), "needle".to_string()]).unwrap();
        let teng = Engine::new(&topts).unwrap();
        match (|| -> Result<(), SearchError> {
            let _h = search_compressed_path(
                trunc.as_bytes(),
                &topts,
                &teng,
                false,
                file_shape(&topts),
                &mut tsink,
                &mut tctx,
                SinkMode::Buffer,
            )?;
            Ok(())
        })() {
            Ok(v) => v,
            Err(SearchError::Errno(os::Errno { code })) => {
                assert!(is_zip_err(code));
            }
            Err(SearchError::NotFound(NotFound)) => {
                unreachable!();
            }
        }
        // The complete first line is real output, not an error: the old whole-file decode lost it.
        assert!(!tsink.is_empty());
        assert!(text::contains(
            &from_utf8_lossy(&tsink[..]),
            "needle line with some padding text\n"
        ));
        // `-l` still lists the path when the match came before the failure, and exits 2.
        let mut lsink = Vec::new();
        let mut lctx = Ctx::new(0, 0);
        let lopts = t_opts(&["-z".to_string(), "-l".to_string(), "needle".to_string()]).unwrap();
        let leng = Engine::new(&lopts).unwrap();
        let lpath = match (|| -> Result<String, SearchError> {
            let lh = search_compressed_path(
                trunc.as_bytes(),
                &lopts,
                &leng,
                false,
                file_shape(&lopts),
                &mut lsink,
                &mut lctx,
                SinkMode::Buffer,
            )?;
            assert!(lh.matched);
            Ok("ok".to_string())
        })() {
            Ok(v) => v,
            Err(SearchError::Errno(os::Errno { code })) => {
                if is_zip_err(code) {
                    "ok".to_string()
                } else {
                    "bad".to_string()
                }
            }
            Err(SearchError::NotFound(NotFound)) => "missing".to_string(),
        };
        assert_eq!(lpath, "ok");
        assert_eq!(from_utf8_lossy(&lsink[..]), format!("{trunc}\n"));
        // A flipped trailer byte (ISIZE) is the same contract for a checksum failure.
        let mut bad = Vec::with_capacity(gz.len());
        bad.extend_from_slice(&gz[..]);
        *bad.last_mut().unwrap() ^= 0xff;
        let badpath = compressed_write_bytes(&root, "badcrc.txt.gz", &bad).unwrap();
        let mut bsink = Vec::new();
        let mut bctx = Ctx::new(0, 0);
        let bopts = t_opts(&["-z".to_string(), "needle".to_string()]).unwrap();
        let beng = Engine::new(&bopts).unwrap();
        match (|| -> Result<(), SearchError> {
            let _h = search_compressed_path(
                badpath.as_bytes(),
                &bopts,
                &beng,
                false,
                file_shape(&bopts),
                &mut bsink,
                &mut bctx,
                SinkMode::Buffer,
            )?;
            Ok(())
        })() {
            Ok(v) => v,
            Err(SearchError::Errno(os::Errno { code })) => {
                assert!(is_zip_err(code));
            }
            Err(SearchError::NotFound(NotFound)) => {
                unreachable!();
            }
        }
        assert!(!bsink.is_empty());
        assert!(text::contains(
            &from_utf8_lossy(&bsink[..]),
            "needle line with some padding text\n"
        ));
    };
}

#[test]
fn v016_z_sniffs_magic_so_uppercase_and_extensionless_compressed_files_decode_in_a_walk() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let dir = test::TempDir::with_prefix("hgrep-z16-magic").unwrap();

        let root = dir.path();
        let src = compressed_write(&root, "src.txt", "needle magic\n").unwrap();
        let upper = path::join(&root, "B.GZ");
        let plain = path::join(&root, "noext");
        let xz = path::join(&root, "C.XZ");
        assert!(compress_with("gzip", &["-c".to_string()], &src, &upper));
        assert!(compress_with("gzip", &["-c".to_string()], &src, &plain));
        let have_xz = compress_with("xz", &["-c".to_string()], &src, &xz);
        // The explicit gate and the walked gate both read the leading bytes, not a lowercase name.
        assert!(zip_file_is_compressed(upper.as_bytes()));
        assert!(zip_file_is_compressed(plain.as_bytes()));
        let (matched, had_error, out) = search_archive_dir(
            &root,
            &[
                "-z".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "needle".to_string(),
            ],
        )
        .unwrap();
        assert!(matched && !had_error);
        assert!(out.contains(&format!("{upper}:needle magic\n")));
        assert!(out.contains(&format!("{plain}:needle magic\n")));
        if have_xz {
            assert!(zip_file_is_compressed(xz.as_bytes()));
            assert!(out.contains(&format!("{xz}:needle magic\n")));
        }
    };
}

#[test]
fn v016_z_tolerates_zero_padding_after_a_complete_gzip_member() {
    {
        let dir = test::TempDir::with_prefix("hgrep-z16-pad").unwrap();

        let root = dir.path();
        let src = compressed_write(&root, "pad.txt", "needle padded\n").unwrap();
        let gz = path::join(&root, "pad.txt.gz");
        assert!(compress_with("gzip", &["-c".to_string()], &src, &gz));
        let raw = sys::Fs::read(&gz).unwrap();
        let mut padded = Vec::with_capacity(raw.len() + 4);
        padded.extend_from_slice(&raw[..]);
        padded.push(0);
        padded.push(0);
        padded.push(0);
        let padpath = compressed_write_bytes(&root, "pad2.txt.gz", &padded).unwrap();
        let (hit, out) = t_zip(&padpath, &["-z".to_string(), "needle".to_string()]).unwrap();
        assert!(hit.matched && out == format!("{padpath}:needle padded\n"));
    };
}

#[test]
fn v016_z_applies_e_and_bom_transcoding_to_the_decoded_bytes() {
    {
        let dir = test::TempDir::with_prefix("hgrep-z16-enc").unwrap();

        let root = dir.path();
        let text = "needle utf16 line\n".to_string();
        let mut le = Vec::with_capacity(text.len() * 2 + 2);
        le.push(0xff);
        le.push(0xfe);
        for i in 0..text.len() {
            le.push(text.as_bytes()[i]);
            le.push(0);
        }
        let mut be = Vec::with_capacity(text.len() * 2 + 2);
        be.push(0xfe);
        be.push(0xff);
        for i in 0..text.len() {
            be.push(0);
            be.push(text.as_bytes()[i]);
        }
        let le_src = compressed_write_bytes(&root, "le.txt", &le).unwrap();
        let be_src = compressed_write_bytes(&root, "be.txt", &be).unwrap();
        let le_gz = path::join(&root, "le.txt.gz");
        let be_gz = path::join(&root, "be.txt.gz");
        assert!(compress_with("gzip", &["-c".to_string()], &le_src, &le_gz));
        assert!(compress_with("gzip", &["-c".to_string()], &be_src, &be_gz));
        let (hle, ole) = t_zip(
            &le_gz,
            &[
                "-z".to_string(),
                "-E".to_string(),
                "auto".to_string(),
                "needle".to_string(),
            ],
        )
        .unwrap();
        assert!(hle.matched && ole.contains("needle utf16 line"));
        let (hbe, obe) = t_zip(
            &be_gz,
            &[
                "-z".to_string(),
                "-E".to_string(),
                "auto".to_string(),
                "needle".to_string(),
            ],
        )
        .unwrap();
        assert!(hbe.matched && obe.contains("needle utf16 line"));
    };
}

#[test]
fn v016_z_decodes_bzip2_and_xz_inside_a_directory_walk_and_on_stdin() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let dir = test::TempDir::with_prefix("hgrep-z16-tools").unwrap();

        let root = dir.path();
        let src = compressed_write(&root, "a_src.txt", "needle tool walk\n").unwrap();
        let bz = path::join(&root, "b.txt.bz2");
        let xx = path::join(&root, "c.txt.xz");
        let have_bz = compress_with("bzip2", &["-z".to_string(), "-c".to_string()], &src, &bz);
        let have_xz = compress_with("xz", &["-c".to_string()], &src, &xx);
        if have_bz || have_xz {
            let (matched, had_error, out) = search_archive_dir(
                &root,
                &[
                    "-z".to_string(),
                    "--sort".to_string(),
                    "path".to_string(),
                    "needle".to_string(),
                ],
            )
            .unwrap();
            assert!(matched && !had_error);
            assert!(out.contains(&format!("{src}:needle tool walk\n")));
            if have_bz {
                assert!(out.contains(&format!("{bz}:needle tool walk\n")));
            }
            if have_xz {
                assert!(out.contains(&format!("{xx}:needle tool walk\n")));
            }
        }
        // The stdin path wraps the same decoded stream: bytes already in memory, tool through a
        // private temporary file, searched exactly like a piped plain stream.
        if have_bz {
            let bytes = sys::Fs::read(&bz).unwrap();
            let mut sink = Vec::new();
            let mut ctx = Ctx::new(0, 0);
            let opts = t_opts(&["-z".to_string(), "needle".to_string()]).unwrap();
            let mut head = Vec::with_capacity(4);
            for i in 0..4 {
                head.push(bytes[i]);
            }
            let h = search_compressed_stdin(
                "<stdin>".as_bytes(),
                &opts,
                &Engine::new(&opts).unwrap(),
                false,
                file_shape(&opts),
                bytes,
                &head[..],
                &mut sink,
                &mut ctx,
                SinkMode::Buffer,
            )
            .unwrap();
            assert!(h.matched);
            assert!(text::contains(
                &from_utf8_lossy(&sink[..]),
                "needle tool walk\n"
            ));
        }
    };
}

#[test]
fn v016_z_null_data_and_u_feed_the_decoded_bytes_through_the_plain_record_multiline_paths() {
    {
        let dir = test::TempDir::with_prefix("hgrep-z16-record").unwrap();

        let root = dir.path();
        // NUL-separated records, one of which holds an inner newline: --null-data must match
        // record by record across the decoded chunks, exactly as it does for a plain file.
        let rec = "alpha\x00beta\nneedle here\x00gamma needle\x00"
            .as_bytes()
            .to_vec();
        let recpath = compressed_write_bytes(&root, "rec.bin", &rec).unwrap();
        let rec_gz = path::join(&root, "rec.bin.gz");
        assert!(compress_with(
            "gzip",
            &["-c".to_string()],
            &recpath,
            &rec_gz
        ));
        let (hr, or) = t_zip(
            &rec_gz,
            &[
                "-z".to_string(),
                "--null-data".to_string(),
                "needle".to_string(),
            ],
        )
        .unwrap();
        assert!(hr.matched && hr.matched_lines == 2);
        assert!(or.contains("beta\nneedle here"));
        assert!(or.contains("gamma needle"));
        // A multiline pattern spans a decoded newline under -U.
        let ml = compressed_write(&root, "ml.txt", "first\nsecond\nthird\n").unwrap();
        let ml_gz = path::join(&root, "ml.txt.gz");
        assert!(compress_with("gzip", &["-c".to_string()], &ml, &ml_gz));
        let (hm, om) = t_zip(
            &ml_gz,
            &[
                "-z".to_string(),
                "-U".to_string(),
                "first\nsecond".to_string(),
            ],
        )
        .unwrap();
        assert!(hm.matched);
        assert!(om.contains("first"));
        assert!(om.contains("second"));
    };
}

#[test]
fn v016_z_explicit_binary_scans_nuls_whole_for_c_json_and_hides_post_nul_lines_otherwise() {
    {
        let dir = test::TempDir::with_prefix("hgrep-z16-nul").unwrap();

        let root = dir.path();
        let body = "\x00\x00needle\n".as_bytes().to_vec();
        let src = compressed_write_bytes(&root, "nul.bin", &body).unwrap();
        let gz = path::join(&root, "nul.bin.gz");
        assert!(compress_with("gzip", &["-c".to_string()], &src, &gz));
        // Default human output: the notice only, never a post-NUL line, never a raw NUL.
        let (hd, od) = t_zip(&gz, &["-z".to_string(), "needle".to_string()]).unwrap();
        assert!(hd.matched);
        assert_eq!(count_nuls(&od), 0);
        assert!(!od.contains("needle\n"));
        assert!(od.contains("binary file matches (found \"\\0\" byte around offset 0)"));
        // -c counts the full decoded scan, not one synthetic binary hit.
        let (hc, oc) = t_zip(
            &gz,
            &["-z".to_string(), "-c".to_string(), "needle".to_string()],
        )
        .unwrap();
        assert!(hc.matched && hc.matched_lines == 1 && oc == format!("{gz}:1\n"));
        // --json reports the first NUL and the whole decoded length as bytes_searched (9 bytes).
        let (hj, oj) = t_zip(
            &gz,
            &["-z".to_string(), "--json".to_string(), "needle".to_string()],
        )
        .unwrap();
        assert!(hj.matched && hj.matches == 1);
        assert!(oj.contains("\"binary_offset\":0"));
        assert!(oj.contains("\"bytes_searched\":9"));
    };
}

/// Whole `needle` lines per copy of `ZL_BODY` (`compressed_needle_body` repeats 35-byte lines in
/// 118-line, 4130-byte blocks, so 254 blocks end on a line break).
pub const ZL_LINES: usize = 29_972;

pub const ZL_BODY: usize = 1_049_020;

/// Copies of the one-stream archive concatenated into one multi-stream file: 130 MiB decoded,
/// past `std.sys.MAX_CAPTURE_BYTES` (128 MiB), which every tool-only `-z` read used to hit.
pub const ZL_COPIES: usize = 130;

/// Writes `copies` back-to-back copies of the archive at `one` (xz and bzip2 both decode
/// concatenated streams as one) and returns the new path.
pub fn large_archive_concat(
    root: &str,
    name: &str,
    one: &str,
    copies: usize,
) -> Result<String, sys::IoError> {
    let unit = sys::Fs::read(one)?;
    let mut all = Vec::with_capacity(unit.len() * copies);
    for _i in 0..copies {
        all.extend_from_slice(&unit[..]);
    }
    compressed_write_bytes(root, name, &all)
}

#[test]
fn zlarge_z_streams_a_tool_archive_past_the_capture_ceiling_on_every_path_in_bounded_memory() {
    if os::target_os() == 2 {
        return;
    }
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let dir = test::TempDir::with_prefix("hgrep-zlarge").unwrap();

        let root = dir.path();
        let src =
            compressed_write_bytes(&root, "unit.txt", &compressed_needle_body(ZL_BODY)).unwrap();
        let one = path::join(&root, "unit.xz");
        if compress_with("xz", &["-c".to_string(), "-1".to_string()], &src, &one) {
            let sub = path::join(&root, "walk");
            sys::Fs::create_dir(&sub).unwrap();
            let big = large_archive_concat(&sub, "big.log.xz", &one, ZL_COPIES).unwrap();
            let want = ZL_LINES * ZL_COPIES;
            // Explicit root: the old capture stopped at 128 MiB with `OutputTooLarge`; the pipe
            // never holds more than one 64 KiB step of decoded output.
            let h0 = heap_bytes();
            let (hit, out) = t_zip(
                &big,
                &["-z".to_string(), "-c".to_string(), "needle".to_string()],
            )
            .unwrap();
            let h1 = heap_bytes();
            assert!(hit.matched && hit.matched_lines == want);
            assert_eq!(out, format!("{big}:{want}\n"));
            assert!((h1.saturating_sub(h0)) < 4_194_304);
            // Walk worker: the same archive found by the parallel walker.
            let (matched, had_error, wout) = search_archive_dir(
                &sub,
                &["-z".to_string(), "-c".to_string(), "needle".to_string()],
            )
            .unwrap();
            assert!(matched && !had_error);
            assert_eq!(wout, format!("{big}:{want}\n"));
            // Stdin: the archive bytes are in memory and the tool reads a private temporary file.
            let bytes = sys::Fs::read(&big).unwrap();
            let mut head = Vec::with_capacity(8);
            head.extend_from_slice(&bytes[..8]);
            let mut sink = Vec::new();
            let mut ctx = Ctx::new(0, 0);
            let opts = t_opts(&["-z".to_string(), "-c".to_string(), "needle".to_string()]).unwrap();
            let sh = search_compressed_stdin(
                "<stdin>".as_bytes(),
                &opts,
                &Engine::new(&opts).unwrap(),
                false,
                file_shape(&opts),
                bytes,
                &head[..],
                &mut sink,
                &mut ctx,
                SinkMode::Buffer,
            )
            .unwrap();
            assert_eq!(sh.matched_lines, want);
        }
    };
}

/// Concatenates four copies of the archive at `unit`, cuts the file inside the third stream, and
/// searches the cut: `(error code, decoded lines reported)`.
pub fn large_archive_cut_search(
    root: &str,
    unit: &str,
    name: &str,
    cutname: &str,
) -> Result<(i32, usize), Failure> {
    let whole = large_archive_concat(root, name, unit, 4)?;
    let all = sys::Fs::read(&whole)?;
    let keep = all.len() * 5 / 8;
    let mut cut = Vec::with_capacity(keep);
    cut.extend_from_slice(&all[..keep]);
    let cutpath = compressed_write_bytes(root, cutname, &cut)?;
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(0, 0);
    let opts = t_opts(&["-z".to_string(), "needle".to_string()])?;
    let code = match (|| -> Result<i32, Failure> {
        let _h = search_compressed_path(
            cutpath.as_bytes(),
            &opts,
            &Engine::new(&opts)?,
            false,
            file_shape(&opts),
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )?;
        Ok(0)
    })() {
        Ok(v) => v,
        Err(Failure::Errno(os::Errno { code })) => code,
        Err(Failure::NotFound(NotFound)) => -1,
        Err(Failure::Refused(heme_regex::Refused { .. })) => -1,
        Err(e) => panic!("{e:?}"),
    };
    Ok((code, text::count(&from_utf8_lossy(&sink[..]), "\n")))
}

#[test]
fn zlarge_z_reports_the_prefix_of_a_truncated_tool_archive_and_refuses_it_as_a_tool_failure() {
    if os::target_os() == 2 {
        return;
    }
    {
        let dir = test::TempDir::with_prefix("hgrep-zlarge-cut").unwrap();

        let root = dir.path();
        let src =
            compressed_write_bytes(&root, "unit.txt", &compressed_needle_body(ZL_BODY)).unwrap();
        // A truncated archive is the tool's failure, never a size cap, and the lines it did decode
        // before the cut (two whole copies at least) are real output: the old capture discarded
        // them with the exit status.
        let one = path::join(&root, "unit.xz");
        if compress_with("xz", &["-c".to_string(), "-1".to_string()], &src, &one) {
            let (code, lines) = large_archive_cut_search(&root, &one, "many.xz", "cut.xz").unwrap();
            assert_eq!(code, zip_err_code(DecompressError::ToolFailed));
            assert!((2 * ZL_LINES..4 * ZL_LINES).contains(&lines));
        }
        let one_bz = path::join(&root, "unit.bz2");
        if compress_with(
            "bzip2",
            &["-z".to_string(), "-c".to_string()],
            &src,
            &one_bz,
        ) {
            let (code, lines) =
                large_archive_cut_search(&root, &one_bz, "many.bz2", "cut.bz2").unwrap();
            assert_eq!(code, zip_err_code(DecompressError::ToolFailed));
            assert!((2 * ZL_LINES..4 * ZL_LINES).contains(&lines));
        }
    };
}

#[test]
fn zlarge_a_tool_stream_stopped_early_is_killed_and_reaped() {
    if os::target_os() == 2 {
        return;
    }
    {
        let dir = test::TempDir::with_prefix("hgrep-zlarge-stop").unwrap();

        let root = dir.path();
        let src =
            compressed_write_bytes(&root, "unit.txt", &compressed_needle_body(ZL_BODY)).unwrap();
        let one = path::join(&root, "unit.xz");
        if compress_with("xz", &["-c".to_string(), "-1".to_string()], &src, &one) {
            let big = large_archive_concat(&root, "stop.xz", &one, 16).unwrap();
            let fd = os::open(&big, 0, 0).unwrap();

            let mut head = "".as_bytes().to_vec();
            head.extend_from_slice(&XZ_MAGIC);
            let mut s = stream_from_fd(fd.borrow(), &head[..], &big.clone(), 0).unwrap();
            let mut out: Vec<u8> = Vec::new();
            let first: Option<usize> = stream_next(&mut s, &mut out, STREAM_CHUNK).unwrap();
            assert!(first.is_some());
            let pid = s.tool.pid;
            assert!(pid > 0);
            zip_stream_close(&mut s);
            assert!(s.tool.pid == 0 && s.tool.pipe == -1);
            // Reaped, not a zombie: signal 0 to the old pid finds no process.
            let gone = { sys::ProcSys::kill(pid, 0) != 0 };
            assert!(gone);
            // Closing twice is harmless.
            zip_stream_close(&mut s);
        }
    };
}

/// `n` bytes of deterministic SplitMix64 hex text in 64-byte lines, every 97th a `needle` line.
pub fn large_archive_noise(n: usize) -> Vec<u8> {
    let hex = "0123456789abcdef".to_string();
    let mut out = Vec::with_capacity(n);
    let mut rng = Rng::seeded(0x9e3779b97f4a7c15);
    let mut line: usize = 0;
    let tag = "needle ".as_bytes().to_vec();
    while out.len() + 64 <= n {
        line += 1;
        if line.is_multiple_of(97) {
            out.extend_from_slice(&tag[..]);
            for _i in 0..56 {
                out.push(0x2e);
            }
        } else {
            let mut word: usize = 0;
            for i in 0..63 {
                let shift = (i & 15) * 4;
                if shift == 0 {
                    word = rng.next();
                }
                out.push(hex.as_bytes()[(word >> shift) & 15]);
            }
        }
        out.push(0x0a);
    }
    out
}

#[test]
fn zlarge_z_decodes_a_zstd_long_archive_whose_matches_reach_past_8_mib() {
    {
        let dir = test::TempDir::with_prefix("hgrep-zlarge-long").unwrap();

        let root = dir.path();
        // 12 MiB of incompressible text written twice: the only way to shrink the second copy is a
        // 12 MiB back-reference, which std's default 8 MiB window refuses as corrupt.
        let unit = large_archive_noise(12_582_912);
        let per = text::count(&from_utf8_lossy(&unit[..]), "needle");
        let mut twice = Vec::with_capacity(unit.len() * 2);
        twice.extend_from_slice(&unit[..]);
        twice.extend_from_slice(&unit[..]);
        let src = compressed_write_bytes(&root, "twice.txt", &twice).unwrap();
        let zst = path::join(&root, "twice.txt.zst");
        if compress_with(
            "zstd",
            &[
                "-q".to_string(),
                "-1".to_string(),
                "--long=27".to_string(),
                "-c".to_string(),
            ],
            &src,
            &zst,
        ) {
            let packed = sys::Fs::read(&zst).unwrap();
            // The tool did find the long match (otherwise this test proves nothing).
            assert!(packed.len() < unit.len() * 3 / 2);
            let (hit, out) = t_zip(
                &zst,
                &["-z".to_string(), "-c".to_string(), "needle".to_string()],
            )
            .unwrap();
            assert_eq!(hit.matched_lines, 2 * per);
            assert_eq!(out, format!("{zst}:{}\n", 2 * per));
        }
    };
}

/// `fcntl`'s plain duplicate-at-or-above command (`F_DUPFD`, `0` on Linux and Darwin): with
/// descriptor `0` free, duplicating at or above `0` lands exactly there.
pub const ZL_F_DUPFD: i32 = 0;

/// Decodes `archive` with `kind`'s tool while the archive is open on descriptor `0`, the way a
/// parent run with stdin closed (`<&-`) hands bgrep its first opened file, then puts the runner's
/// own descriptor `0` back: the decoded text, or the refusal's name (`"raced"` if another thread
/// took the free slot first).
pub fn large_archive_decode_on_stdin(
    kind: Compression,
    archive: &str,
) -> Result<String, os::Errno> {
    if os::target_os() == 2 {
        return Ok("required".to_string());
    }
    let saved = os::Libc::fcntl(0, F_DUPFD_CLOEXEC, 3).unwrap_or(-1);
    let fd = os::open(archive, 0, 0)?;

    if saved >= 0 {
        sys::close_raw(0);
    }
    let low = os::Libc::fcntl(fd.borrow().raw_fd(), ZL_F_DUPFD, 0)?;
    let text = if low != 0 {
        "raced".to_string()
    } else {
        match (|| -> Result<String, StreamError> {
            let child = { spawn_tool(kind, 0)? };
            let mut s = tool_stream(kind, child, 0);
            let mut out: Vec<u8> = Vec::new();
            let _n = stream_read_all(&mut s, &mut out)?;
            Ok(from_utf8_lossy(&out[..]))
        })() {
            Ok(v) => v,
            Err(StreamError::Decompress(DecompressError::ToolMissing)) => "missing".to_string(),
            Err(StreamError::Decompress(DecompressError::ToolFailed)) => "failed".to_string(),
            Err(StreamError::Decompress(DecompressError::ToolRequired)) => "required".to_string(),
            Err(StreamError::Decompress(DecompressError::BadMagic)) => "bad".to_string(),
            Err(StreamError::Decompress(DecompressError::Corrupt)) => "corrupt".to_string(),
            Err(StreamError::Decompress(DecompressError::ChecksumMismatch)) => {
                "checksum".to_string()
            }
            Err(StreamError::Decompress(DecompressError::Truncated)) => "truncated".to_string(),
            Err(StreamError::Decompress(DecompressError::OutputTooLarge)) => "large".to_string(),
            Err(StreamError::Errno(os::Errno { .. })) => "errno".to_string(),
        }
    };
    sys::close_raw(low);
    if saved >= 0 {
        let _back = os::Libc::fcntl(saved, ZL_F_DUPFD, 0)?;
        sys::close_raw(saved);
    }
    Ok(text)
}

#[test]
fn zlarge_a_tool_archive_opened_on_a_closed_stdio_descriptor_still_reaches_the_tool() {
    if os::target_os() == 2 {
        return;
    }
    {
        let dir = test::TempDir::with_prefix("hgrep-zlarge-fd0").unwrap();

        let root = dir.path();
        let want = "alpha\nneedle on fd zero\nomega\n".to_string();
        let src = compressed_write(&root, "low.txt", &want).unwrap();
        // The stdio actions used to open /dev/null over descriptor 0 before duplicating the
        // archive from it: xz and bzip2 then refused, and lz4 decoded nothing and exited 0, a
        // silent miss. Each tool here must decode the exact text.
        let xz = path::join(&root, "low.txt.xz");
        if compress_with("xz", &["-c".to_string()], &src, &xz) {
            let got = large_archive_decode_on_stdin(Compression::Xz, &xz).unwrap();
            assert!(got == want || got == "raced");
        }
        let bz = path::join(&root, "low.txt.bz2");
        if compress_with("bzip2", &["-z".to_string(), "-c".to_string()], &src, &bz) {
            let got = large_archive_decode_on_stdin(Compression::Bzip2, &bz).unwrap();
            assert!(got == want || got == "raced");
        }
        let lz = path::join(&root, "low.txt.lz4");
        if compress_with("lz4", &["-q".to_string(), "-c".to_string()], &src, &lz) {
            let got = large_archive_decode_on_stdin(Compression::Lz4, &lz).unwrap();
            assert!(got == want || got == "raced");
        }
    };
}

#[test]
fn zlarge_z_decodes_a_z_archive_through_uncompress_on_stdin() {
    if os::target_os() == 2 {
        return;
    }
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let dir = test::TempDir::with_prefix("hgrep-zlarge-dotz").unwrap();

        let root = dir.path();
        let src = compressed_write(&root, "s.txt", "alpha\nneedle dot z\nomega\n").unwrap();
        let sub = path::join(&root, "walk");
        sys::Fs::create_dir(&sub).unwrap();
        let zp = path::join(&sub, "s.txt.Z");
        // BSD uncompress appends `.Z` to any path operand (`/dev/fd/3.Z`), so the archive must
        // arrive as stdin. Skipped where no `compress` exists to make the fixture.
        if compress_with("compress", &["-c".to_string()], &src, &zp) {
            let (hit, out) = t_zip(&zp, &["-z".to_string(), "needle".to_string()]).unwrap();
            assert!(hit.matched && out == format!("{zp}:needle dot z\n"));
            let (matched, had_error, wout) =
                search_archive_dir(&sub, &["-z".to_string(), "needle".to_string()]).unwrap();
            assert!(matched && !had_error && wout == format!("{zp}:needle dot z\n"));
        }
    };
}

pub const BIG_LEN: usize = 1_320_000;

pub static ZSTD_HELLO: [u8; 24] = *b"(\xb5/\xfd\x04XY\x00\x00hello zstd\nlW\xf9Q";

pub static ZSTD_MULTI: [u8; 65] = *b"(\xb5/\xfd\x04XY\x00\x00hello zstd\nlW\xf9QP*M\x18\x07\x00\x00\x00skip me(\xb5/\xfd\x04Xi\x00\x00second frame\n\x9e9s\xab";

pub static ZSTD_CORRUPT: [u8; 24] = *b"(\xb5/\xfd\x04XY\x00\x00hel\x93o zstd\nlW\xf9Q";

pub static ZSTD_TRUNC: [u8; 20] = *b"(\xb5/\xfd\x04XY\x00\x00hello zstd\n";

pub static GZIP_HELLO: [u8; 31] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\xcbH\xcd\xc9\xc9WH\xaf\xca,\xe0\x02\x009|cV\x0b\x00\x00\x00";

pub static GZIP_MULTI: [u8; 59] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03K\xcb,*.QH\xaf\xe2\x02\x00\x8b\xa5h$\t\x00\x00\x00\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03+NM\xce\xcfKQH\xaf\xe2\x02\x00\x0c\xbcyM\n\x00\x00\x00";

pub static GZIP_CORRUPT: [u8; 31] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\xcbH\xcd\xc9\xc9WH\xaf\xca,\xe0\x02\x009|c\xa9\x0b\x00\x00\x00";

pub static BZIP2_HELLO: [u8; 55] = *b"BZh91AY&SY\xabk\xa1\xf1\x00\x00\x02\xd9\x80\x00\x10@\x00\x10\x00\x12d\xc0\x10 \x001\x00\xd3M\x04\x00\x1e\xa3\xefNQ\xa2\x07\x8b\xb9\"\x9c(HU\xb5\xd0\xf8\x80";

pub static XZ_HELLO: [u8; 76] = *b"\xfd7zXZ\x00\x00\x04\xe6\xd6\xb4F\x04\xc0\r\t!\x01\x16\x00\x00\x00\x00\x00\x00\x00\x00\x00_O3\xe4\x01\x00\x08hello xz\n\x00\x00\x00\x00\xc1I:\xfacR\x14Z\x00\x01)\td\x92\x1c\x1d\x1f\xb6\xf3}\x01\x00\x00\x00\x00\x04YZ";

pub static LZ4_TEST_HEADER: [u8; 16] =
    *b"\x04\"M\x18\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00";

pub static ZSTD_BIG: [u8; 175] = *b"(\xb5/\xfd\x04X\\\x01\x00\x14\x02bgrep decompresses this log line\n\x01\x00\xe1\xfe'\xb9z\x02L\x00\x00\x08i\x01\x00\xfc\xff9\x10\x02L\x00\x00\x08o\x01\x00\xfc\xff9\x10\x02L\x00\x00\x08i\x01\x00\xfc\xff9\x10\x02L\x00\x00\x08s\x01\x00\xfc\xff9\x10\x02L\x00\x00\x08e\x01\x00\xfc\xff9\x10\x02L\x00\x00\x08o\x01\x00\xfc\xff9\x10\x02L\x00\x00\x08 \x01\x00\xfc\xff9\x10\x02L\x00\x00\x08g\x01\x00\xfc\xff9\x10\x02L\x00\x00\x08n\x01\x00\xfc\xff9\x10\x02E\x00\x00\x08g\x01\x00<\x84\x07B\xc1:/Z";

pub static GZIP_BIG: [u8; 3904] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\xed\xca\xc1\r\x80 \x10\x00\xb0\xbfS\xdcl\xe8EIP\x08\xb8\x7f\\\xc1\x01\xdaw\xcb9s\xc4\x91{\xbf\xc7\xcc\xb5r\xc5{\xd5\x15\xad\x9f\xd1\xea\x93[\x11\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\x10\x04A\xf8\x17>W{\x81\x86@$\x14\x00";

pub fn vec_of(v: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(v);
    out
}

pub fn text_of(v: &[u8]) -> String {
    from_utf8_lossy(v)
}

pub fn fault_code(e: DecompressError) -> usize {
    match e {
        DecompressError::BadMagic => 1,
        DecompressError::Corrupt => 2,
        DecompressError::ChecksumMismatch => 3,
        DecompressError::Truncated => 4,
        DecompressError::OutputTooLarge => 5,
        DecompressError::ToolMissing => 6,
        DecompressError::ToolFailed => 7,
        DecompressError::ToolRequired => 8,
    }
}

#[test]
fn bgrep_detects_every_compression_by_magic_and_by_suffix() {
    assert!(matches!(
        detect_compression(&GZIP_HELLO, b"x"),
        Compression::Gzip
    ));
    assert!(name_is_compressed(b"archive.Z") && !name_is_compressed(b"plain.z"));
    assert!(matches!(
        detect_compression(b"plain", b"plain.z"),
        Compression::None
    ));
    assert!(matches!(
        detect_compression(b"plain", b"archive.Z"),
        Compression::Compress
    ));
    assert!(matches!(
        detect_compression(&ZSTD_HELLO, b"x"),
        Compression::Zstd
    ));
    assert!(matches!(
        detect_compression(&ZSTD_MULTI, b"x"),
        Compression::Zstd
    ));
    let skippable: [u8; 8] = [0x50, 0x2a, 0x4d, 0x18, 0x00, 0x00, 0x00, 0x00];
    assert!(matches!(
        detect_compression(&skippable, b"x"),
        Compression::Zstd
    ));
    assert!(matches!(
        detect_compression(&BZIP2_HELLO, b"x"),
        Compression::Bzip2
    ));
    assert!(matches!(
        detect_compression(&XZ_HELLO, b"x"),
        Compression::Xz
    ));
    assert!(matches!(
        detect_compression(&LZ4_TEST_HEADER, b"x"),
        Compression::Lz4
    ));
    assert!(matches!(
        detect_compression(b"\x1f\x9d", b"x"),
        Compression::Compress
    ));
    assert!(matches!(
        detect_compression(b"plain text", b"notes.txt"),
        Compression::None
    ));
    assert!(matches!(
        detect_compression(&GZIP_HELLO[..0], b"a.gz"),
        Compression::Gzip
    ));
    assert!(matches!(
        detect_compression(&GZIP_HELLO[..0], b"a.zst"),
        Compression::Zstd
    ));
    assert!(matches!(
        detect_compression(&GZIP_HELLO[..0], b"a.zstd"),
        Compression::Zstd
    ));
    assert!(matches!(
        detect_compression(&GZIP_HELLO[..0], b"a.bz2"),
        Compression::Bzip2
    ));
    assert!(matches!(
        detect_compression(&GZIP_HELLO[..0], b"a.xz"),
        Compression::Xz
    ));
    assert!(matches!(
        detect_compression(&GZIP_HELLO[..0], b"a.lz4"),
        Compression::Lz4
    ));
    assert!(matches!(
        detect_compression(&GZIP_HELLO[..0], b"a.Z"),
        Compression::Compress
    ));
}

#[test]
fn bgrep_decompresses_gzip_and_zstd_in_process() {
    {
        let got = decompress_bytes(vec_of(&GZIP_HELLO), &GZIP_HELLO, "a.gz", 0).unwrap();
        assert_eq!(text_of(&got), "hello gzip\n");
        let got2 = decompress_bytes(vec_of(&ZSTD_HELLO), &ZSTD_HELLO, "a.zst", 0).unwrap();
        assert_eq!(text_of(&got2), "hello zstd\n");
    };
}

#[test]
fn bgrep_decodes_concatenated_gzip_members_and_zstd_frames_with_a_skippable_frame() {
    {
        let got = decompress_bytes(vec_of(&GZIP_MULTI), &GZIP_MULTI, "a.gz", 0).unwrap();
        assert_eq!(text_of(&got), "first gz\nsecond gz\n");
        let got2 = decompress_bytes(vec_of(&ZSTD_MULTI), &ZSTD_MULTI, "a.zst", 0).unwrap();
        assert_eq!(text_of(&got2), "hello zstd\nsecond frame\n");
    };
}

#[test]
fn bgrep_decompresses_a_large_gzip_and_zstd_payload_with_bounded_staging() {
    {
        let gz = decompress_bytes(vec_of(&GZIP_BIG), &GZIP_BIG, "big.gz", 0).unwrap();
        assert_eq!(gz.len(), BIG_LEN);
        let zs = decompress_bytes(vec_of(&ZSTD_BIG), &ZSTD_BIG, "big.zst", 0).unwrap();
        assert_eq!(zs.len(), BIG_LEN);
        for i in 0..64 {
            assert_eq!(gz[i], zs[i]);
        }
        assert_eq!(gz[0], b'b');
        assert_eq!(gz[BIG_LEN - 1], b'\n');
    };
}

#[test]
fn bgrep_passes_plain_bytes_through() {
    {
        let plain = b"plain text line\n".to_vec();
        let got = decompress_bytes(plain, b"plain text line\n", "notes.txt", 0).unwrap();
        assert_eq!(text_of(&got), "plain text line\n");
    };
}

/// Decodes an in-memory buffer and reports `(output, fault code)`, folding the unrelated errno
/// arm into 9 so one code compares in every refusal case.
pub fn decode_code(bytes: Vec<u8>, head: &[u8], path: &str, max_out: usize) -> (Vec<u8>, usize) {
    let mut out: Vec<u8> = Vec::new();
    let code = match (|| -> Result<usize, DecompressError> {
        let got = decompress_bytes(bytes, head, path, max_out)?;
        out.extend_from_slice(&got[..]);
        Ok(0)
    })() {
        Ok(v) => v,
        Err(e) => fault_code(e),
    };
    (out, code)
}

#[test]
fn bgrep_refuses_corrupt_truncated_and_oversized_compressed_input() {
    {
        let (_, c1) = decode_code(vec_of(&GZIP_CORRUPT), &GZIP_CORRUPT, "bad.gz", 0);
        assert_eq!(c1, 3);
        let (_, c2) = decode_code(vec_of(&ZSTD_CORRUPT), &ZSTD_CORRUPT, "bad.zst", 0);
        assert!(c2 == 2 || c2 == 3);
        let (_, c3) = decode_code(vec_of(&GZIP_HELLO[..14]), &GZIP_HELLO[..14], "cut.gz", 0);
        assert_eq!(c3, 4);
        let (_, c4) = decode_code(vec_of(&ZSTD_TRUNC), &ZSTD_TRUNC, "cut.zst", 0);
        assert_eq!(c4, 4);
        let (_, c5) = decode_code(vec_of(&GZIP_BIG), &GZIP_BIG, "bomb.gz", 1_000);
        assert_eq!(c5, 5);
    };
}

#[test]
fn bgrep_refuses_tool_only_formats_held_in_memory() {
    {
        let (_, code) = decode_code(vec_of(&BZIP2_HELLO), &BZIP2_HELLO, "a.bz2", 0);
        assert_eq!(code, 8);
    };
}

#[test]
fn bgrep_streams_gzip_from_a_descriptor_in_bounded_chunks() {
    {
        let dir = test::TempDir::with_prefix("hgrep-zgz").unwrap();

        let base = dir.path();
        let path = path::join(&base, "big.gz");
        sys::Fs::write(&path, &vec_of(&GZIP_BIG)).unwrap();
        let fd = os::open(&path, 0, 0).unwrap();

        let borrowed = fd.borrow();
        let mut s = stream_from_fd(borrowed, &GZIP_BIG, &path, 0).unwrap();
        let mut out: Vec<u8> = Vec::new();
        let mut total: usize = 0;
        loop {
            out.clear();
            match stream_next(&mut s, &mut out, 4_096).unwrap() {
                Some(n) => {
                    assert!(n > 0 && n <= 4_096);
                    total += n;
                }
                None => {
                    break;
                }
            }
        }
        assert_eq!(total, BIG_LEN);
    };
}

#[test]
fn bgrep_streams_zstd_from_a_descriptor_in_bounded_chunks() {
    {
        let dir = test::TempDir::with_prefix("hgrep-zzs").unwrap();

        let base = dir.path();
        let path = path::join(&base, "big.zst");
        sys::Fs::write(&path, &vec_of(&ZSTD_BIG)).unwrap();
        let fd = os::open(&path, 0, 0).unwrap();

        let borrowed = fd.borrow();
        let mut s = stream_from_fd(borrowed, &ZSTD_BIG, &path, 0).unwrap();
        let mut out: Vec<u8> = Vec::new();
        let mut total: usize = 0;
        loop {
            out.clear();
            match stream_next(&mut s, &mut out, 65_536).unwrap() {
                Some(n) => {
                    total += n;
                }
                None => {
                    break;
                }
            }
        }
        assert_eq!(total, BIG_LEN);
    };
}

#[test]
fn bgrep_streams_a_plain_file_through_unchanged() {
    {
        let dir = test::TempDir::with_prefix("hgrep-plain").unwrap();

        let base = dir.path();
        let path = path::join(&base, "notes.txt");
        let plain = b"plain text line\n".to_vec();
        sys::Fs::write(&path, &plain).unwrap();
        let fd = os::open(&path, 0, 0).unwrap();

        let borrowed = fd.borrow();
        let mut s = stream_from_fd(borrowed, b"plain text line\n", &path, 0).unwrap();
        let mut out: Vec<u8> = Vec::new();
        let _total = stream_read_all(&mut s, &mut out).unwrap();
        assert_eq!(text_of(&out), "plain text line\n");
    };
}

/// A fallback kind's tool outcome as text: the decoded payload, or "missing"/"failed".
pub fn tool_text(fixture: &[u8], head: &[u8], path: &str) -> Result<String, ToolError> {
    let bytes = vec_of(fixture);
    sys::Fs::write(path, &bytes)?;
    let fd = os::open(path, 0, 0)?;

    let mut s = stream_from_fd(fd.borrow(), head, path, 0)?;
    let mut out: Vec<u8> = Vec::new();
    let result = match (|| -> Result<String, StreamError> {
        let _total = stream_read_all(&mut s, &mut out)?;
        Ok(text_of(&out))
    })() {
        Ok(v) => v,
        Err(StreamError::Decompress(DecompressError::ToolMissing)) => "missing".to_string(),
        Err(StreamError::Decompress(DecompressError::ToolFailed)) => "failed".to_string(),
        Err(StreamError::Decompress(DecompressError::ToolRequired)) => "required".to_string(),
        Err(StreamError::Decompress(DecompressError::BadMagic)) => "bad".to_string(),
        Err(StreamError::Decompress(DecompressError::Corrupt)) => "corrupt".to_string(),
        Err(StreamError::Decompress(DecompressError::ChecksumMismatch)) => "checksum".to_string(),
        Err(StreamError::Decompress(DecompressError::Truncated)) => "truncated".to_string(),
        Err(StreamError::Decompress(DecompressError::OutputTooLarge)) => "large".to_string(),
        Err(StreamError::Errno(os::Errno { .. })) => "errno".to_string(),
    };
    Ok(result)
}

#[test]
fn bgrep_runs_bzip2_and_xz_fallbacks_when_their_tools_exist() {
    {
        let dir = test::TempDir::with_prefix("hgrep-tools").unwrap();

        let base = dir.path();
        let bz_path = path::join(&base, "a.bz2");
        let bz_text = match tool_text(&BZIP2_HELLO, &BZIP2_HELLO, &bz_path) {
            Ok(v) => v,
            Err(ToolError::Decompress(DecompressError::ToolMissing)) => "missing".to_string(),
            Err(ToolError::Decompress(DecompressError::ToolFailed)) => "failed".to_string(),
            Err(ToolError::Decompress(DecompressError::ToolRequired)) => "required".to_string(),
            Err(ToolError::Decompress(DecompressError::BadMagic)) => "bad".to_string(),
            Err(ToolError::Decompress(DecompressError::Corrupt)) => "corrupt".to_string(),
            Err(ToolError::Decompress(DecompressError::ChecksumMismatch)) => "checksum".to_string(),
            Err(ToolError::Decompress(DecompressError::Truncated)) => "truncated".to_string(),
            Err(ToolError::Decompress(DecompressError::OutputTooLarge)) => "large".to_string(),
            Err(ToolError::Io(sys::IoError { .. })) => "io".to_string(),
            Err(ToolError::Errno(os::Errno { .. })) => "errno".to_string(),
        };
        assert!(bz_text == "hello bzip2\n" || bz_text == "missing");
        let xz_path = path::join(&base, "a.xz");
        let xz_text = match tool_text(&XZ_HELLO, &XZ_HELLO, &xz_path) {
            Ok(v) => v,
            Err(ToolError::Decompress(DecompressError::ToolMissing)) => "missing".to_string(),
            Err(ToolError::Decompress(DecompressError::ToolFailed)) => "failed".to_string(),
            Err(ToolError::Decompress(DecompressError::ToolRequired)) => "required".to_string(),
            Err(ToolError::Decompress(DecompressError::BadMagic)) => "bad".to_string(),
            Err(ToolError::Decompress(DecompressError::Corrupt)) => "corrupt".to_string(),
            Err(ToolError::Decompress(DecompressError::ChecksumMismatch)) => "checksum".to_string(),
            Err(ToolError::Decompress(DecompressError::Truncated)) => "truncated".to_string(),
            Err(ToolError::Decompress(DecompressError::OutputTooLarge)) => "large".to_string(),
            Err(ToolError::Io(sys::IoError { .. })) => "io".to_string(),
            Err(ToolError::Errno(os::Errno { .. })) => "errno".to_string(),
        };
        assert!(xz_text == "hello xz\n" || xz_text == "missing");
        let lz_path = path::join(&base, "a.lz4");
        let lz_text = match tool_text(&LZ4_TEST_HEADER, &LZ4_TEST_HEADER, &lz_path) {
            Ok(v) => v,
            Err(ToolError::Decompress(DecompressError::ToolMissing)) => "missing".to_string(),
            Err(ToolError::Decompress(DecompressError::ToolFailed)) => "failed".to_string(),
            Err(ToolError::Decompress(DecompressError::ToolRequired)) => "required".to_string(),
            Err(ToolError::Decompress(DecompressError::BadMagic)) => "bad".to_string(),
            Err(ToolError::Decompress(DecompressError::Corrupt)) => "corrupt".to_string(),
            Err(ToolError::Decompress(DecompressError::ChecksumMismatch)) => "checksum".to_string(),
            Err(ToolError::Decompress(DecompressError::Truncated)) => "truncated".to_string(),
            Err(ToolError::Decompress(DecompressError::OutputTooLarge)) => "large".to_string(),
            Err(ToolError::Io(sys::IoError { .. })) => "io".to_string(),
            Err(ToolError::Errno(os::Errno { .. })) => "errno".to_string(),
        };
        assert!(lz_text == "missing" || lz_text == "failed" || lz_text == "io");
    };
}

/// Appends `n` bits of `value` (LSB first) to an in-progress byte, flushing whole bytes.
pub fn bits_put(
    out: &mut Vec<u8>,
    acc0: usize,
    nb0: usize,
    value: usize,
    n: usize,
) -> (usize, usize) {
    let mut acc = acc0;
    let mut nb = nb0;
    for k in 0..n {
        acc |= ((value >> k) & 1) << nb;
        nb += 1;
        if nb == 8 {
            out.push(acc as u8);
            acc = 0;
            nb = 0;
        }
    }
    (acc, nb)
}

/// A gzip member whose body is one final fixed-Huffman block of `count` copies of 'a'. Each copy
/// costs its eight-bit code, so compressed bytes are about as many as decoded ones: the stream
/// spans many 64 KiB reads while a 4 KiB step consumes only a sliver of one read.
pub fn literal_gz(count: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let head: [u8; 10] = [0x1f, 0x8b, 0x08, 0, 0, 0, 0, 0, 0, 0x03];
    out.extend_from_slice(&head);
    let mut acc: usize = 0;
    let mut nb: usize = 0;
    let pair = bits_put(&mut out, acc, nb, 1 | (1 << 1), 3);
    acc = pair.0;
    nb = pair.1;
    // 'a' is symbol 97, whose fixed code is 0x30 + 97 = 0x91; LSB-first that is 0x89.
    let reversed: usize = 0x89;
    let mut payload: Vec<u8> = Vec::new();
    for _i in 0..count {
        payload.push(97);
    }
    let crc = hash::crc32(&payload[..]);
    for _i in 0..count {
        let next = bits_put(&mut out, acc, nb, reversed, 8);
        acc = next.0;
        nb = next.1;
    }
    let end = bits_put(&mut out, acc, nb, 0, 7);
    acc = end.0;
    nb = end.1;
    if nb > 0 {
        out.push(acc as u8);
    }
    let tail: [u8; 8] = [
        crc as u8,
        (crc >> 8) as u8,
        (crc >> 16) as u8,
        (crc >> 24) as u8,
        (count & 0xff) as u8,
        ((count >> 8) & 0xff) as u8,
        ((count >> 16) & 0xff) as u8,
        ((count >> 24) & 0xff) as u8,
    ];
    out.extend_from_slice(&tail);
    out
}

#[test]
fn bgrep_streams_small_gzip_members_under_a_tiny_step_cap_without_losing_a_byte() {
    {
        let dir = test::TempDir::with_prefix("hgrep-tiny").unwrap();

        let base = dir.path();
        let path = path::join(&base, "tiny.gz");
        let mut encoded: Vec<u8> = Vec::new();
        encoded.extend_from_slice(&GZIP_HELLO);
        encoded.extend_from_slice(&GZIP_MULTI);
        sys::Fs::write(&path, &encoded).unwrap();
        let fd = os::open(&path, 0, 0).unwrap();

        let mut s = stream_from_fd(fd.borrow(), &GZIP_HELLO, &path, 0).unwrap();
        let want = "hello gzip\nfirst gz\nsecond gz\n".to_string();
        let mut got: Vec<u8> = Vec::new();
        let mut steps: usize = 0;
        loop {
            let mut chunk: Vec<u8> = Vec::new();
            match stream_next(&mut s, &mut chunk, 8).unwrap() {
                Some(n) => {
                    assert!(n > 0 && n <= 8);
                    got.extend_from_slice(&chunk[..]);
                    steps += 1;
                }
                None => {
                    break;
                }
            }
        }
        assert!(steps > 0);
        assert_eq!(got.len(), want.len());
        for i in 0..got.len() {
            assert_eq!(got[i], want.as_bytes()[i]);
        }
    };
}

#[test]
fn bgrep_keeps_the_gzip_decoder_s_staged_input_bounded_across_many_reads() {
    {
        let dir = test::TempDir::with_prefix("hgrep-staged").unwrap();

        let base = dir.path();
        let path = path::join(&base, "literal.gz");
        let encoded = literal_gz(262_144);
        assert!(encoded.len() > 3 * STREAM_CHUNK);
        sys::Fs::write(&path, &encoded).unwrap();
        let fd = os::open(&path, 0, 0).unwrap();

        let mut s = stream_from_fd(fd.borrow(), &GZIP_HELLO, &path, 0).unwrap();
        let mut total: usize = 0;
        let mut peak: usize = 0;
        loop {
            let mut chunk: Vec<u8> = Vec::new();
            match stream_next(&mut s, &mut chunk, 4_096).unwrap() {
                Some(n) => {
                    assert!(n > 0 && n <= 4_096);
                    total += n;
                    let staged = s.gz.staged_input();
                    if staged > peak {
                        peak = staged;
                    }
                }
                None => {
                    break;
                }
            }
        }
        assert_eq!(total, 262_144);
        assert!(peak <= 2 * STREAM_CHUNK);
    };
}

/// Compresses `raw` to `out_path` with bzip2 (`-z -c` to stdout), answering whether the tool ran.
pub fn bzip2_into(raw: &str, out_path: &str) -> bool {
    compress_with(
        "bzip2",
        &["-z".to_string(), "-c".to_string()],
        raw,
        out_path,
    )
}

#[test]
fn bgrep_fallback_tools_keep_non_utf_8_bytes_byte_exact_cap_output_and_take_a_path_with() {
    {
        let dir = test::TempDir::with_prefix("hgrep-bytes").unwrap();

        let base = dir.path();
        let raw_path = path::join(&base, "raw.bin");
        let payload: [u8; 4] = [0xff, 0xfe, 0x00, 0x80];
        let mut raw: Vec<u8> = Vec::new();
        raw.extend_from_slice(&payload);
        sys::Fs::write(&raw_path, &raw).unwrap();
        let bz_path = path::join(&base, "raw.bin.bz2");
        let dash_name = "-f.bz2".to_string();
        let dash_path = path::join(&base, &dash_name);
        let have = bzip2_into(&raw_path, &bz_path);
        let have_dash = bzip2_into(&raw_path, &dash_path);
        if have {
            // Exact bytes: a lossy UTF-8 decode would turn each of these into U+FFFD.
            let fd = os::open(&bz_path, 0, 0).unwrap();

            let mut s = stream_from_fd(fd.borrow(), &BZIP2_HELLO, &bz_path.clone(), 0).unwrap();
            let mut out: Vec<u8> = Vec::new();
            let _total = stream_read_all(&mut s, &mut out).unwrap();
            assert_eq!(out.len(), 4);
            for i in 0..4 {
                assert_eq!(out[i], payload[i]);
            }
            let fd_cap = os::open(&bz_path, 0, 0).unwrap();

            let capped = match (|| -> Result<usize, StreamError> {
                let mut s2 = stream_from_fd(fd_cap.borrow(), &BZIP2_HELLO, &bz_path.clone(), 2)?;
                let mut out2: Vec<u8> = Vec::new();
                let _ = stream_read_all(&mut s2, &mut out2)?;
                Ok(0)
            })() {
                Ok(v) => v,
                Err(StreamError::Decompress(DecompressError::OutputTooLarge)) => 5,
                Err(e) => panic!("{e:?}"),
            };
            assert_eq!(capped, 5);
        }
        if have_dash {
            // The tool runs from the file's directory with the bare name "-f.bz2": without `--` as
            // the end of options, bzip2 would read that name as flags.
            let mut cmd = tool_command(Compression::Bzip2, &dash_name);
            sys::in_dir(&mut cmd, &base);
            cmd.stderr = sys::Stream::Null;
            let output = sys::run_bytes(&cmd, 0).unwrap();
            assert_eq!(output.stdout.len(), 4);
            for i in 0..4 {
                assert_eq!(output.stdout[i], payload[i]);
            }
        }
    };
}

#[test]
fn bgrep_pure_blood_gzip_and_zstd_throughput_stays_far_above_a_megabyte_per_second() {
    {
        let start = perf::now_ns();
        let mut total: usize = 0;
        for _round in 0..8 {
            let gz = decompress_bytes(vec_of(&GZIP_BIG), &GZIP_BIG, "big.gz", 0).unwrap();
            total += gz.len();
            let zs = decompress_bytes(vec_of(&ZSTD_BIG), &ZSTD_BIG, "big.zst", 0).unwrap();
            total += zs.len();
        }
        let elapsed = perf::now_ns() - start;
        assert_eq!(total, BIG_LEN * 16);
        assert!(elapsed > 0);
        assert!(elapsed < 8_000_000_000);
    };
}

#[test]
fn z_with_null_data_and_u_caps_decompressed_output_at_zip_whole_max_bytes_with_outputtoolarge() {
    {
        let dir = test::TempDir::with_prefix("hgrep-zipcap").unwrap();

        let root = dir.path();
        // A tiny multi-frame zstd bomb (~6 KiB) that expands to 130 MiB (> the 128 MiB cap).
        let zeros = vec![0; 1_048_576];
        let frame = compress::zstd::compress(&zeros[..]);
        let mut bomb = Vec::with_capacity(frame.len() * 130);
        for _i in 0..130 {
            bomb.extend_from_slice(&frame[..]);
        }
        let zst = t_host_join(&root, "bomb.zst");
        sys::Fs::write(&zst, &bomb).unwrap();
        let want_code = zip_err_code(DecompressError::OutputTooLarge);
        for flag in &["--null-data".to_string(), "-U".to_string()] {
            let opts =
                t_opts(&["-z".to_string(), flag.to_string(), "zz\\nqq".to_string()]).unwrap();
            let eng = Engine::new(&opts).unwrap();
            let mut sink = Vec::new();
            let mut ctx = Ctx::new(0, 0);
            let code = match (|| -> Result<i32, SearchError> {
                let _ = search_compressed_path(
                    zst.as_bytes(),
                    &opts,
                    &eng,
                    false,
                    file_shape(&opts),
                    &mut sink,
                    &mut ctx,
                    SinkMode::Buffer,
                )?;
                Ok(0)
            })() {
                Ok(v) => v,
                Err(SearchError::Errno(os::Errno { code })) => code,
                Err(SearchError::NotFound(NotFound)) => -2,
            };
            assert_eq!(code, want_code);
            assert_eq!(
                zip_err_message(code),
                "decompressed output exceeds the size cap"
            );
        }
    };
}

#[test]
fn walked_z_q_uses_the_directory_entry_name_for_compression_suffix_detection() {
    {
        let td = test::TempDir::with_prefix("b2_hgrep_zq_bad").unwrap();

        let root = td.path();
        let bad = t_host_join(&root, "bad.gz");
        sys::Fs::write(
            &bad,
            "needle in plain text pretending to be gz\n".as_bytes(),
        )
        .unwrap();
        let opts = t_opts(&[
            "-z".to_string(),
            "-q".to_string(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        let eng = Engine::new(&opts).unwrap();
        let mut out = Vec::new();
        let dir = os::DirFd::open_dir(&root).unwrap();

        let mut names = Vec::new();
        names.extend_from_slice("bad.gz".as_bytes());
        names.push(0);
        let fcfg = WalkFileCfg {
            color: false,
            shape: file_shape(&opts),
            early_64k: false,
            sink_mode: SinkMode::Buffer,
            expect_reg: false,
            trust_short: false,
            allow_mmap: false,
        };
        let mut scratch = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let mut log = FragmentLog::default();
        // Under -z -q, shown is empty b"", yet bad.gz must still be recognized as .gz and fail decode
        // rather than falling through as plain text and returning a false-positive match.
        match search_walked_in_dir(
            &dir,
            &names,
            0,
            6,
            b"",
            &opts,
            &eng,
            fcfg,
            b"",
            &mut scratch,
            &mut out,
            &mut ctx,
            &mut log,
        ) {
            WalkFileStep::Done { res } => match &res {
                Err(code) => {
                    assert!(*code != 0);
                }
                Ok(_) => {
                    unreachable!();
                }
            },
            WalkFileStep::Huge { fd: hfd, .. } => {
                os::close_quiet(hfd);
                unreachable!();
            }
        }
    };
}

#[test]
fn w33dec_detect_compression_distinguishes_lz4_and_zstd_after_skippable_frames() {
    let skip_lz4: [u8; 12] = [
        0x50, 0x2a, 0x4d, 0x18, 0x00, 0x00, 0x00, 0x00, 0x04, 0x22, 0x4d, 0x18,
    ];
    assert!(matches!(
        detect_compression(&skip_lz4, b"x"),
        Compression::Lz4
    ));
    let skip2_lz4: [u8; 22] = [
        0x51, 0x2a, 0x4d, 0x18, 0x02, 0x00, 0x00, 0x00, 0xaa, 0xbb, 0x5f, 0x2a, 0x4d, 0x18, 0x00,
        0x00, 0x00, 0x00, 0x04, 0x22, 0x4d, 0x18,
    ];
    assert!(matches!(
        detect_compression(&skip2_lz4, b"x.zst"),
        Compression::Lz4
    ));
    let skip_zstd: [u8; 12] = [
        0x50, 0x2a, 0x4d, 0x18, 0x00, 0x00, 0x00, 0x00, 0x28, 0xb5, 0x2f, 0xfd,
    ];
    assert!(matches!(
        detect_compression(&skip_zstd, b"x.lz4"),
        Compression::Zstd
    ));
    let skip_long: [u8; 12] = [
        0x50, 0x2a, 0x4d, 0x18, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00,
    ];
    assert!(matches!(
        detect_compression(&skip_long, b"data.lz4"),
        Compression::Lz4
    ));
    assert!(matches!(
        detect_compression(&skip_long, b"data.LZ4"),
        Compression::Lz4
    ));
    assert!(matches!(
        detect_compression(&skip_long, b"data.bin"),
        Compression::Zstd
    ));
    let skip_only: [u8; 8] = [0x50, 0x2a, 0x4d, 0x18, 0x00, 0x00, 0x00, 0x00];
    assert!(matches!(
        detect_compression(&skip_only, b"x"),
        Compression::Zstd
    ));
}
