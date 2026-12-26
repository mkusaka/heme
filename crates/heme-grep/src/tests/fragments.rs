//! `apps/bgrep/fragments_tests.blood`.
use super::*;

pub fn fragment_matches_data(plan: FragmentPlan, data: &[u8]) -> bool {
    let n = plan.count as usize;
    if plan.is_and {
        for i in 0..n {
            if (partition_bits32(data, plan.reqs[i].desc) & plan.reqs[i].bit) == 0 {
                return false;
            }
        }
        true
    } else {
        for i in 0..n {
            if (partition_bits32(data, plan.reqs[i].desc) & plan.reqs[i].bit) != 0 {
                return true;
            }
        }
        false
    }
}

pub fn test_plan(args: &[String]) -> Result<Option<FragmentPlan>, Failure> {
    let opts = parse_argv(args)?;
    Ok(fragment_plan_opts(
        &Engine::new(&opts)?,
        query_no_unicode(&opts),
    ))
}

#[test]
fn a_required_trigram_survives_every_byte_alignment_and_either_arm_of_a_choice() {
    let Some(plan) = test_plan(&["foo|bar".to_string()]).unwrap() else {
        unreachable!();
    };
    let mut data = Vec::new();
    for _i in 0..130 {
        data.push(b'x');
        let pos = data.len();
        data.extend_from_slice(b"foo");
        assert!(fragment_matches_data(plan, &data[..]));
        data.truncate(pos);
        data.extend_from_slice(b"bar");
        assert!(fragment_matches_data(plan, &data[..]));
        data.truncate(pos);
    }
    assert!(!fragment_matches_data(plan, b"nothing here"));
}

#[test]
fn fragment_selection_uses_required_literals_inner_suffixes_folds_and_refuses_unsafe_nullable_arms()
{
    assert!(test_plan(&["foo[0-9]+".to_string()]).unwrap().is_some());
    assert!(
        test_plan(&["-F".to_string(), "a.b".to_string()])
            .unwrap()
            .is_some()
    );
    assert!(
        test_plan(&[
            "-F".to_string(),
            "-e".to_string(),
            "foo".to_string(),
            "-e".to_string(),
            "ba".to_string()
        ])
        .unwrap()
        .is_none()
    );
    assert!(test_plan(&["foo|b?".to_string()]).unwrap().is_none());
    assert!(test_plan(&["a.*b".to_string()]).unwrap().is_none());
    assert!(test_plan(&["[a-z]+".to_string()]).unwrap().is_none());
    // Inner required literals & folded patterns are soundly extracted:
    let Some(susp) = test_plan(&["[A-Z]+_SUSPEND".to_string()]).unwrap() else {
        unreachable!();
    };
    assert!(fragment_matches_data(susp, b"PM_SUSPEND_MEM"));
    assert!(!fragment_matches_data(susp, b"just ordinary c code"));
    let Some(crbug) =
        test_plan(&["(?i)\\bTODO\\((?:crbug\\.com/\\d+|[a-zA-Z][\\w.-]*)\\)".to_string()]).unwrap()
    else {
        unreachable!();
    };
    assert!(fragment_matches_data(crbug, b"// ToDo(crbug.com/12345)"));
    assert!(fragment_matches_data(crbug, b"// todo(alice)"));
    assert!(!fragment_matches_data(crbug, b"// nothing to do here"));
    let Some(alt3) = test_plan(&["ERROR|WARN|FATAL".to_string()]).unwrap() else {
        unreachable!();
    };
    assert!(fragment_matches_data(alt3, b"x ERROR y"));
    assert!(fragment_matches_data(alt3, b"x WARN y"));
    assert!(fragment_matches_data(alt3, b"x FATAL y"));
    assert!(!fragment_matches_data(alt3, b"all good info"));
    // Unicode fold orbits (`k`/`K`, `s`/`ſ`): safe suffix `elvin` / `tep` still matches Unicode twins!
    let Some(kelv) = test_plan(&["(?i)kelvin".to_string()]).unwrap() else {
        unreachable!();
    };
    assert!(fragment_matches_data(kelv, "Kelvin".as_bytes()));
    assert!(fragment_matches_data(kelv, b"KELVIN"));
    let Some(step) = test_plan(&["-i".to_string(), "ſtep".to_string()]).unwrap() else {
        unreachable!();
    };
    assert!(fragment_matches_data(step, "ſtep".as_bytes()));
    assert!(fragment_matches_data(step, b"STEP"));
    // Pure s/k folded short literals with no 3-byte safe run are refused.
    assert!(test_plan(&["(?i)sks".to_string()]).unwrap().is_none());
    assert!(
        test_plan(&["-i".to_string(), "ks".to_string()])
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_fragment_partition_records_other_windows_and_includes_the_final_trigram() {
    let Some(first) = test_plan(&["TODO".to_string()]).unwrap() else {
        unreachable!();
    };
    let Some(next) = test_plan(&["TOP".to_string()]).unwrap() else {
        unreachable!();
    };
    let bits = partition_bits32(b"xxTOOTOP", next.reqs[0].desc);
    assert!((bits & next.reqs[0].bit) != 0);
    assert!(!fragment_matches_data(first, b"xxTOOTOP"));
    assert_eq!(partition_bits32(b"TO", next.reqs[0].desc), 0);
}

#[test]
fn folded_trigram_partition_survives_every_byte_alignment_across_64_byte_simd_boundaries() {
    let Some(plan) =
        test_plan(&["(?i)\\bTODO\\((?:crbug\\.com/\\d+|[a-zA-Z][\\w.-]*)\\)".to_string()]).unwrap()
    else {
        unreachable!();
    };
    let mut data = Vec::new();
    for _i in 0..140 {
        data.push(b'z');
        let pos = data.len();
        data.extend_from_slice(b"tOdO(crbug.com/1)");
        assert!(fragment_matches_data(plan, &data[..]));
        data.truncate(pos);
    }
    assert!(!fragment_matches_data(
        plan,
        b"zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz"
    ));
}

#[test]
fn per_row_integrity_tag_catches_single_bit_corruption_in_every_byte_of_a_64_byte_row() {
    let mut row = Vec::with_capacity(ROW_V2);
    let bits: [u32; 8] = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];
    push_row_v2(
        &mut row,
        12345,
        999_000_000_123,
        999_000_000_456,
        4096,
        0x00FF,
        &bits,
    );
    assert_eq!(row.len(), ROW_V2);
    assert!(row_tag_ok(&row[..], 0));
    for byte_i in 0..ROW_V2 {
        let mut corrupted = Vec::with_capacity(ROW_V2);
        corrupted.extend_from_slice(&row[..]);
        let sl = &mut corrupted[byte_i..byte_i + 1];
        sl[0] ^= 1;
        assert!(!row_tag_ok(&corrupted[..], 0));
    }
}

#[test]
fn multi_slot_resolver_packs_4_benchmark_patterns_into_8_slots_with_zero_eviction_and_evicts_cleanly_on_9th()
 {
    let Some(p1) = test_plan(&["TODO".to_string()]).unwrap() else {
        unreachable!();
    };
    let Some(p2) =
        test_plan(&["(?i)\\bTODO\\((?:crbug\\.com/\\d+|[a-zA-Z][\\w.-]*)\\)".to_string()]).unwrap()
    else {
        unreachable!();
    };
    let Some(p3) = test_plan(&["[A-Z]+_SUSPEND".to_string()]).unwrap() else {
        unreachable!();
    };
    let Some(p4) = test_plan(&["ERROR|WARN|FATAL".to_string()]).unwrap() else {
        unreachable!();
    };
    let Some(p5) = test_plan(&["XYZ123".to_string()]).unwrap() else {
        unreachable!();
    };
    let mut c = FragmentCache {
        path: String::new(),
        root: DevIno { dev: 1, ino: 1 },
        plan: p1,
        before: 100,
        written: 0,
        header_before: 0,
        row_count: 0,
        table_len: 0,
        table_mask: 0,
        rows_off: 0,
        dir_section_off: 0,
        dir_snap_ok: false,
        dir_filter_sig: 0,
        dir_has_loaded: false,
        dir_count: 0,
        dir_table_len: 0,
        dir_table_mask: 0,
        dir_blob_off: 0,
        dir_blob_end: 0,
        active_slot_count: 0,
        active_descs: [0; 8],
        evicted_mask: 0,
        has_loaded: false,
    };
    resolve_plan_slots(&mut c);
    assert_eq!(c.evicted_mask, 0);
    c.plan = p2;
    resolve_plan_slots(&mut c);
    assert_eq!(c.evicted_mask, 0);
    c.plan = p3;
    resolve_plan_slots(&mut c);
    assert_eq!(c.evicted_mask, 0);
    c.plan = p4;
    resolve_plan_slots(&mut c);
    assert_eq!(c.evicted_mask, 0);
    assert_eq!(c.active_slot_count, 8);
    // A 9th distinct bigram evicts a non-pinned slot cleanly and records it in `evicted_mask`.
    c.plan = p5;
    resolve_plan_slots(&mut c);
    assert!(c.active_slot_count == 8 && c.evicted_mask != 0);
}

#[test]
fn fragmentaccum_matches_whole_file_partition_bits32_across_line_bounded_chunks() {
    let Some(p) = test_plan(&["[A-Z]+_SUSPEND".to_string()]).unwrap() else {
        unreachable!();
    };
    let mut c = FragmentCache {
        path: String::new(),
        root: DevIno { dev: 1, ino: 1 },
        plan: p,
        before: 100,
        written: 0,
        header_before: 0,
        row_count: 0,
        table_len: 0,
        table_mask: 0,
        rows_off: 0,
        dir_section_off: 0,
        dir_snap_ok: false,
        dir_filter_sig: 0,
        dir_has_loaded: false,
        dir_count: 0,
        dir_table_len: 0,
        dir_table_mask: 0,
        dir_blob_off: 0,
        dir_blob_end: 0,
        active_slot_count: 0,
        active_descs: [0; 8],
        evicted_mask: 0,
        has_loaded: false,
    };
    resolve_plan_slots(&mut c);
    let mut acc = FragmentAccum::begin(&c, b"", 0);
    acc.feed(&c, b"alpha line one\n");
    acc.feed(&c, b"PM_SUSPEND_MEM\n");
    acc.feed(&c, b"omega trailing\n");
    let whole = b"alpha line one\nPM_SUSPEND_MEM\nomega trailing\n";
    for i in 0..c.plan.count as usize {
        let s = c.plan.reqs[i].slot as usize;
        assert_eq!(acc.bits[s], partition_bits32(whole, c.plan.reqs[i].desc));
    }
}

#[test]
fn cache_switches_follow_command_line_order() {
    let off: Vec<String> = vec![
        "--cache".to_string(),
        "--no-cache".to_string(),
        "foo".to_string(),
    ];
    let on: Vec<String> = vec![
        "--no-cache".to_string(),
        "--cache".to_string(),
        "foo".to_string(),
    ];
    assert_eq!(parse_argv(&off[..]).unwrap().cache, Some(false));
    assert_eq!(parse_argv(&on[..]).unwrap().cache, Some(true));
}

#[test]
fn an_opted_in_walk_saves_mapped_file_and_directory_hits_and_rejects_stale_ones() {
    if os::target_os() >= 2 {
        return;
    }
    {
        let _layers = layers(&["Env.Test", "Tasks.Deterministic"]);
        let tmp = os::temp_dir("/tmp", "b2_hgrep_mapped").unwrap();
        let _later = Defer(|| {
            t_cleanup(&tmp);
        });
        sys::EnvTest::set("HGREP_CACHE_DIR", &format!("{tmp}/cache"));
        let root = format!("{tmp}/root");
        let sub = format!("{root}/sub");
        sys::Fs::make_dir_all(&sub).unwrap();
        let path = t_text(&sub, "a", "bar\n").unwrap();
        let mut opts = t_opts(&[
            "--cache".to_string(),
            "--no-ignore".to_string(),
            "foo".to_string(),
            root.clone(),
        ])
        .unwrap();
        let engine = Engine::new(&opts).unwrap();
        // Cross only the fixture's current second, plus one coarse filesystem clock tick.
        // Both the file and its directory must predate the real generation cutoff.
        let now = time::wall_ns() as usize;
        sys::Clock::sleep(time::nanos(
            1_000_000_000 - now % 1_000_000_000 + 10_000_000,
        ));
        let (cold, empty) = open_fragments(&opts, &engine);

        assert!(cold.is_some());
        assert_eq!(empty.len(), 0);
        opts.fragments = cold;
        let mut totals = Totals::default();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let result = par_search_dir_cached(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &opts,
            &engine,
            false,
            2,
            SinkMode::Buffer,
            empty.view_of(),
            &mut totals,
            &mut sink,
            &mut ctx,
        )
        .unwrap();
        assert!(!result.had_error && !result.matched);
        // Reopen with only the environment opt-in. A cold fallback cannot satisfy either hit.
        sys::EnvTest::set("HGREP_CACHE", "1");
        let env_opts =
            t_opts(&["--no-ignore".to_string(), "foo".to_string(), root.clone()]).unwrap();
        let (warm, mapped) = open_fragments(&env_opts, &engine);

        let Some(c) = &warm else {
            unreachable!();
        };
        assert!(c.has_loaded && c.row_count == 1);
        assert!(c.dir_has_loaded && c.dir_count == 1);
        let bytes = mapped.view_of();
        let dir = os::DirFd::open_dir(&sub).unwrap();

        let mut names = Vec::new();
        let mut subs: Vec<walker::RawDirItem> = Vec::new();
        let mut files: Vec<walker::RawDirItem> = Vec::new();
        assert!(probe_dir_snap(
            c,
            bytes,
            &dir,
            c.dir_filter_sig,
            &mut names,
            &mut subs,
            &mut files
        ));
        assert!(files.len() == 1 && subs.is_empty());
        let off = files[0].off as usize;
        let len = files[0].len as usize;
        assert!(names[off..off + len] == *b"a");
        assert!(matches!(
            probe_fragments(c, bytes, &dir, &names, off, len),
            FragmentProbe::Skip
        ));
        // An in-place same-length edit invalidates only the row; adding a name invalidates the listing.
        let fd = os::open(&path, os::O_RDWR, 0).unwrap();

        assert_eq!(fd.pwrite(b"foo", 0).unwrap(), 3);
        assert!(!matches!(
            probe_fragments(c, bytes, &dir, &names, off, len),
            FragmentProbe::Skip
        ));
        assert!(probe_dir_snap(
            c,
            bytes,
            &dir,
            c.dir_filter_sig,
            &mut names,
            &mut subs,
            &mut files
        ));
        let _ = t_text(&sub, "b", "foo\n").unwrap();
        assert!(!probe_dir_snap(
            c,
            bytes,
            &dir,
            c.dir_filter_sig,
            &mut names,
            &mut subs,
            &mut files
        ));
        sys::EnvTest::set("HGREP_NO_CACHE", "1");
        let (disabled, unused) = open_fragments(&opts, &engine);

        assert!(disabled.is_none() && unused.len() == 0);
    };
}

#[test]
fn dirsnap_filter_signature_stamps_parent_ignores_and_worktree_excludes_from_relative_roots() {
    {
        let _layers = layers(&["EmptyEnv"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_dsig").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let sub = path::join(&root, "sub");
        sys::Fs::make_dir_all(&sub).unwrap();
        sys::Fs::make_dir_all(&path::join(&root, ".git/info")).unwrap();
        sys::Fs::write(&path::join(&root, ".gitignore"), &text("a\n")).unwrap();
        let opts = argv_opts(&["foo".to_string()]).unwrap();
        // No file is inside the racy window, so every stamp is trusted.
        let never: usize = 0xFFFF_FFFF_FFFF_FFFF;
        // `sub` (as for `bgrep foo sub`) and `.` from inside it resolve to the absolute root.
        let (ok_rel, s_rel) = compute_dir_filter_sig_at(&opts, b"sub", root.as_bytes(), never);
        let (ok_dot, s_dot) = compute_dir_filter_sig_at(&opts, b".", sub.as_bytes(), never);
        let (ok_abs, s_abs) = compute_dir_filter_sig_at(&opts, sub.as_bytes(), b"", never);
        assert!(ok_rel && ok_dot && ok_abs && s_rel == s_abs && s_dot == s_abs);
        // Ignore-file glob case folding changes which paths a listing keeps, so it keys the signature.
        let ci = argv_opts(&[
            "--ignore-file-case-insensitive".to_string(),
            "foo".to_string(),
        ])
        .unwrap();
        let (ok_ci, s_ci) = compute_dir_filter_sig_at(&ci, sub.as_bytes(), b"", never);
        assert!(ok_ci && s_ci != s_abs);
        // A non-UTF-8 root never trusts DirSnap: it cannot be canonicalized like the walker's root.
        let raw_root: Vec<u8> = vec![47, 116, 109, 112, 47, 0xFF];
        let (ok_raw, _) = compute_dir_filter_sig_at(&opts, &raw_root[..], b"", never);
        assert!(!ok_raw);
        // A relative root with no absolute working directory never trusts DirSnap.
        let (ok_nocwd, _) = compute_dir_filter_sig_at(&opts, b"sub", b"", never);
        assert!(!ok_nocwd);
        // A parent `.gitignore` edit invalidates a relative root.
        sys::Fs::write(&path::join(&root, ".gitignore"), &text("a\nb\n")).unwrap();
        let (ok2, s2) = compute_dir_filter_sig_at(&opts, b"sub", root.as_bytes(), never);
        let (_, s2_dot) = compute_dir_filter_sig_at(&opts, b".", sub.as_bytes(), never);
        assert!(ok2 && s2 != s_rel && s2_dot == s2);
        // So does a parent `.git/info/exclude`, and a new `.git` boundary right at the root.
        sys::Fs::write(&path::join(&root, ".git/info/exclude"), &text("x\n")).unwrap();
        let (_, s3) = compute_dir_filter_sig_at(&opts, b".", sub.as_bytes(), never);
        assert!(s3 != s2);
        sys::Fs::make_dir_all(&path::join(&sub, ".git")).unwrap();
        let (_, s4) = compute_dir_filter_sig_at(&opts, b".", sub.as_bytes(), never);
        assert!(s4 != s3);
        // A linked worktree's `.git` pointer file leads to the shared `commondir` exclude.
        let main_git = path::join(&root, "main/.git");
        sys::Fs::make_dir_all(&path::join(&main_git, "info")).unwrap();
        sys::Fs::make_dir_all(&path::join(&main_git, "worktrees/wt")).unwrap();
        sys::Fs::write(
            &path::join(&main_git, "worktrees/wt/commondir"),
            &text("../..\n"),
        )
        .unwrap();
        let wt = path::join(&root, "wt");
        sys::Fs::make_dir_all(&wt).unwrap();
        sys::Fs::write(
            &path::join(&wt, ".git"),
            &text(&format!("gitdir: {main_git}/worktrees/wt\n")),
        )
        .unwrap();
        let (ok_w1, w1) = compute_dir_filter_sig_at(&opts, b".", wt.as_bytes(), never);
        sys::Fs::write(&path::join(&main_git, "info/exclude"), &text("secret\n")).unwrap();
        let (ok_w2, w2) = compute_dir_filter_sig_at(&opts, b".", wt.as_bytes(), never);
        assert!(ok_w1 && ok_w2 && w1 != w2);
        // `--no-ignore-parent` drops parent rules but keeps the ancestor `.git` boundary.
        let np = argv_opts(&["--no-ignore-parent".to_string(), "foo".to_string()]).unwrap();
        let (_, n1) = compute_dir_filter_sig_at(&np, b"sub", root.as_bytes(), never);
        sys::Fs::write(&path::join(&root, ".gitignore"), &text("a\nb\nc\n")).unwrap();
        let (_, n2) = compute_dir_filter_sig_at(&np, b"sub", root.as_bytes(), never);
        assert_eq!(n1, n2);
    };
}

#[test]
fn the_cache_directory_keeps_at_most_cache_max_files_generations_and_drops_pre_v2_files() {
    {
        let dir = os::temp_dir("/tmp", "b2_hgrep_prune").unwrap();
        let _later = Defer(|| {
            t_cleanup(&dir);
        });
        for i in 0..40 {
            sys::Fs::write(&format!("{dir}/fragments-1-{i}.v2.bin"), &text("x")).unwrap();
        }
        sys::Fs::write(&format!("{dir}/fragments-1-900.bin"), &text("old")).unwrap();
        sys::Fs::write(&format!("{dir}/unrelated.bin"), &text("keep")).unwrap();
        sys::Fs::make_dir_all(&format!("{dir}/fragments-dir.v2.bin")).unwrap();
        let keep = format!("{dir}/fragments-1-7.v2.bin");
        prune_cache_dir(&dir, &keep);
        let mut gens: usize = 0;
        for ent in &sys::Fs::list(&dir).unwrap() {
            if matches!(ent.kind, sys::FileKind::File) && ent.name.ends_with(".v2.bin") {
                gens += 1;
            }
        }
        assert_eq!(gens, CACHE_MAX_FILES);
        assert!(sys::Fs::exists(&keep).unwrap());
        assert!(!sys::Fs::exists(&format!("{dir}/fragments-1-900.bin")).unwrap());
        assert!(
            sys::Fs::exists(&format!("{dir}/unrelated.bin")).unwrap()
                && sys::Fs::exists(&format!("{dir}/fragments-dir.v2.bin")).unwrap()
        );
        // Under the cap, nothing is removed.
        prune_cache_dir(&dir, &keep);
        let mut again: usize = 0;
        for ent in &sys::Fs::list(&dir).unwrap() {
            if matches!(ent.kind, sys::FileKind::File) && ent.name.ends_with(".v2.bin") {
                again += 1;
            }
        }
        assert_eq!(again, CACHE_MAX_FILES);
    };
}

pub fn make_dir_snap_blob(
    ino: usize,
    mtime: usize,
    ctime: usize,
    dig_sig: usize,
    n_subs: u32,
    n_files: u32,
    payload: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(DIR_HEADER + 4 + DIR_REC_HDR + payload.len());
    for _i in 0..DIR_HEADER {
        out.push(0);
    }
    out.extend_from_slice(&1u32.to_le_bytes());
    let names_len = payload.len() as u32;
    let tag = compute_dir_tag(
        ino, mtime, ctime, dig_sig, n_subs, n_files, names_len, payload,
    );
    out.extend_from_slice(&ino.to_le_bytes());
    out.extend_from_slice(&mtime.to_le_bytes());
    out.extend_from_slice(&ctime.to_le_bytes());
    out.extend_from_slice(&dig_sig.to_le_bytes());
    out.extend_from_slice(&n_subs.to_le_bytes());
    out.extend_from_slice(&n_files.to_le_bytes());
    out.extend_from_slice(&names_len.to_le_bytes());
    out.extend_from_slice(&tag.to_le_bytes());
    out.extend_from_slice(payload);
    out
}

pub fn make_dir_snap_cache(
    dev: usize,
    ino: usize,
    cutoff: usize,
    blob_end: usize,
    plan: FragmentPlan,
    loaded: bool,
) -> FragmentCache {
    FragmentCache {
        path: String::new(),
        root: DevIno { dev, ino },
        plan,
        before: cutoff,
        written: cutoff,
        header_before: cutoff,
        row_count: 0,
        table_len: 0,
        table_mask: 0,
        rows_off: 0,
        dir_section_off: 0,
        dir_snap_ok: true,
        dir_filter_sig: 0,
        dir_has_loaded: loaded,
        dir_count: 1,
        dir_table_len: 1,
        dir_table_mask: 0,
        dir_blob_off: DIR_HEADER + 4,
        dir_blob_end: blob_end,
        active_slot_count: 0,
        active_descs: [0; 8],
        evicted_mask: 0,
        has_loaded: false,
    }
}

pub fn seed_stale_dir_items(
    subs: &mut Vec<walker::RawDirItem>,
    files: &mut Vec<walker::RawDirItem>,
) {
    subs.clear();
    files.clear();
    subs.push(walker::RawDirItem {
        off: 0,
        len: 1,
        kind: sys::FileKind::Dir,
        ino: 0,
        meta: walker::BulkMeta::default(),
    });
    files.push(walker::RawDirItem {
        off: 0,
        len: 1,
        kind: sys::FileKind::File,
        ino: 0,
        meta: walker::BulkMeta::default(),
    });
}

#[test]
fn probe_dir_snap_clears_pre_populated_subs_and_kept_files_on_every_false_return() {
    if !os::linux() && !os::macos() {
        return;
    }
    {
        let Some(plan) = test_plan(&["TODO".to_string()]).unwrap() else {
            unreachable!();
        };
        let tmp = os::temp_dir("/tmp", "b2_hgrep_snap_clr").unwrap();
        let _later = Defer(|| {
            t_cleanup(&tmp);
        });
        let dir = os::DirFd::open_dir(&tmp).unwrap();

        let st = dir.borrow().fstat().unwrap();
        let dev = sys::stat_dev(st);
        let ino = sys::stat_ino(st);
        let Some(mtime) = stamp(sys::stat_mtime(st)) else {
            unreachable!();
        };
        let Some(ctime) = stamp(sys::stat_ctime(st)) else {
            unreachable!();
        };
        let cutoff = (if mtime > ctime { mtime } else { ctime }) + 1;
        let sig: usize = 0x1234_5678;
        let mut names = Vec::new();
        let mut subs: Vec<walker::RawDirItem> = Vec::new();
        let mut files: Vec<walker::RawDirItem> = Vec::new();
        // Sanity check: a well-formed record succeeds and populates both vectors.
        let good = make_dir_snap_blob(ino, mtime, ctime, sig, 1, 1, b"sub\x00file\x00");
        let c_good = make_dir_snap_cache(dev, ino, cutoff, good.len(), plan, true);
        seed_stale_dir_items(&mut subs, &mut files);
        assert!(probe_dir_snap(
            &c_good,
            &good[..],
            &dir,
            sig,
            &mut names,
            &mut subs,
            &mut files
        ));
        assert!(subs.len() == 1 && files.len() == 1 && &names[..] == b"sub\x00file\x00");
        // Early miss: unloaded cache.
        let c_off = make_dir_snap_cache(dev, ino, cutoff, good.len(), plan, false);
        seed_stale_dir_items(&mut subs, &mut files);
        assert!(!probe_dir_snap(
            &c_off,
            &good[..],
            &dir,
            sig,
            &mut names,
            &mut subs,
            &mut files
        ));
        assert!(subs.is_empty() && files.is_empty());
        // Early miss: filter signature mismatch.
        seed_stale_dir_items(&mut subs, &mut files);
        assert!(!probe_dir_snap(
            &c_good,
            &good[..],
            &dir,
            sig + 1,
            &mut names,
            &mut subs,
            &mut files
        ));
        assert!(subs.is_empty() && files.is_empty());
        // Post-tag failure mid-subs loop after pushing the first valid subdirectory.
        let bad_sub = make_dir_snap_blob(ino, mtime, ctime, sig, 2, 1, b"ok\x00no_nul");
        let c_bs = make_dir_snap_cache(dev, ino, cutoff, bad_sub.len(), plan, true);
        seed_stale_dir_items(&mut subs, &mut files);
        assert!(!probe_dir_snap(
            &c_bs,
            &bad_sub[..],
            &dir,
            sig,
            &mut names,
            &mut subs,
            &mut files
        ));
        assert!(subs.is_empty() && files.is_empty());
        // Post-tag failure mid-files loop (empty NUL frame after one valid sub and one valid file).
        let bad_file = make_dir_snap_blob(ino, mtime, ctime, sig, 1, 2, b"ok\x00a\x00\x00");
        let c_bf = make_dir_snap_cache(dev, ino, cutoff, bad_file.len(), plan, true);
        seed_stale_dir_items(&mut subs, &mut files);
        assert!(!probe_dir_snap(
            &c_bf,
            &bad_file[..],
            &dir,
            sig,
            &mut names,
            &mut subs,
            &mut files
        ));
        assert!(subs.is_empty() && files.is_empty());
        // Post-tag failure: truncated before expected file entry.
        let trunc_file = make_dir_snap_blob(ino, mtime, ctime, sig, 1, 1, b"ok\x00");
        let c_tf = make_dir_snap_cache(dev, ino, cutoff, trunc_file.len(), plan, true);
        seed_stale_dir_items(&mut subs, &mut files);
        assert!(!probe_dir_snap(
            &c_tf,
            &trunc_file[..],
            &dir,
            sig,
            &mut names,
            &mut subs,
            &mut files
        ));
        assert!(subs.is_empty() && files.is_empty());
        // Post-tag failure: trailing bytes after all declared entries.
        let trailing = make_dir_snap_blob(ino, mtime, ctime, sig, 1, 1, b"ok\x00a\x00extra");
        let c_tr = make_dir_snap_cache(dev, ino, cutoff, trailing.len(), plan, true);
        seed_stale_dir_items(&mut subs, &mut files);
        assert!(!probe_dir_snap(
            &c_tr,
            &trailing[..],
            &dir,
            sig,
            &mut names,
            &mut subs,
            &mut files
        ));
        assert!(subs.is_empty() && files.is_empty());
    };
}
