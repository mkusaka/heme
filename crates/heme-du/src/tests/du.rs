//! Shared helpers and core model, hardlink, format, extension, and unit tests for `bdu`.
use super::*;

pub(crate) fn scan_summary_str(
    root_path: &str,
    opts: ScanOpts,
    rep_opts: ReportOpts,
) -> Result<SummaryReport, i32> {
    let mut rb = Vec::with_capacity(root_path.len());
    rb.extend_from_slice(root_path.as_bytes());
    scan_summary_bytes(&rb[..], opts, rep_opts)
}

pub(crate) fn run_words(words: &[&str]) -> Result<u8, Failure> {
    run_with_raw_args(&raw_of(words))
}

pub(crate) fn join_host_path(base: &str, child: &str) -> String {
    path::join(base, child)
}

pub(crate) fn fresh_dir(tag: &str) -> Result<String, sys::IoError> {
    let p = join_host_path(&test_tmp_root(), &format!("bdu-test-{tag}"));
    remove_all(&p);
    make_dir_all(&p);
    Ok(p)
}

pub(crate) fn make_hardlink(old_path: &str, new_path: &str) -> Result<(), os::Errno> {
    Ok(std::fs::hard_link(old_path, new_path)?)
}

pub(crate) fn write_n(path: &str, n: usize) -> Result<(), sys::IoError> {
    write_text(path, vec![65; n]);
    Ok(())
}

pub(crate) fn run_ln(args: &[&str]) -> Result<(), sys::IoError> {
    run_cmd_ok("ln", args)
}

/// Runs `prog` and ignores its exit status: a best-effort cleanup (`chmod -R` over a directory a
/// previous failed run left at `000`) must not turn a missing path into a failure.
pub(crate) fn run_cmd_any(prog: &str, args: &[&str]) -> Result<(), sys::IoError> {
    run_cmd(prog, args);
    Ok(())
}

/// `fresh_dir`, but it can also clear a tree a previous failed run left with an unreadable
/// directory: a test that fails on an assertion traps without unwinding, so its own debris must
/// not make the next run fail before the test begins.
pub(crate) fn fresh_dir_hard(tag: &str) -> Result<String, sys::IoError> {
    let p = join_host_path(&test_tmp_root(), &format!("bdu-test-{tag}"));
    run_cmd_any("chmod", &["-R", "755", &p])?;
    remove_all(&p);
    make_dir_all(&p);
    Ok(p)
}

pub(crate) fn run_cmd_ok(prog: &str, args: &[&str]) -> Result<(), sys::IoError> {
    assert!(run_cmd(prog, args), "{prog} {args:?}");
    Ok(())
}

pub(crate) fn mk_entry(
    names: &mut Vec<u8>,
    name: &str,
    kind: EntryKind,
    dsize: usize,
    asize: usize,
    dev: usize,
    ino: usize,
    nlink: u32,
) -> RawEntry {
    let off = names.len() as u32;
    names.extend_from_slice(name.as_bytes());
    RawEntry {
        name_off: off,
        name_len: name.len() as u16,
        kind,
        exclude: ExcludeKind::None,
        dsize,
        asize,
        dev,
        ino,
        nlink,
        mtime: 1700000000,
        read_err: false,
        flags_extra: 0,
        child_ticket: 0,
        errno_code: 0,
    }
}

pub(crate) fn apply_span_dirs(
    t: &mut Tree,
    own: RawDirMeta,
    entries: &[RawEntry],
    names: &[u8],
    parent: NodeId,
) -> Vec<NodeId> {
    let mut ticket_nodes: Vec<NodeId> = Vec::new();
    let mut accum = vec![
        DirAccum {
            dsize: 0,
            asize: 0,
            items: 0
        };
        t.dirs.len()
    ];
    apply_span_deferred(
        t,
        own,
        entries,
        names,
        parent,
        false,
        &mut ticket_nodes,
        &mut accum,
    );
    t.rollup_bottom_up(&mut accum);
    let dm = t.dirs[t.nodes[parent.raw as usize].aux as usize];
    let cs = dm.child_start as usize;
    let mut out: Vec<NodeId> = Vec::new();
    for i in cs..(cs + dm.child_len as usize) {
        let cid = t.children[i];
        let cn = t.nodes[cid.raw as usize];
        if matches!(cn.flags.kind(), EntryKind::Dir)
            && t.dirs[cn.aux as usize].scan_state == SCAN_PENDING
        {
            out.push(cid);
        }
    }
    out
}

pub(crate) fn zero_own(dev: usize) -> RawDirMeta {
    RawDirMeta {
        own_dsize: 0,
        own_asize: 0,
        dev,
        mtime: 0,
        read_err: false,
        flags_extra: 0,
        has_own: false,
        errno_code: 0,
        ino: 0,
    }
}

pub(crate) fn unwrap_sum(res: Result<SummaryReport, i32>) -> SummaryReport {
    match res {
        Ok(r) => r,
        Err(_) => {
            unreachable!()
        }
    }
}

pub(crate) fn export_ncdu_mem(tree: &Tree, timestamp: i64, out: &mut Vec<u8>) {
    let mut cur = ExportCursor::start(tree, timestamp, out);
    let _ = fill_export_chunk(&mut cur, tree, out, 0);
}

pub(crate) fn bytes_str(b: &[u8]) -> Result<String, std::string::FromUtf8Error> {
    String::from_utf8(b.to_vec())
}

pub(crate) fn find_child(t: &Tree, parent: NodeId, want: &str) -> Option<NodeId> {
    let dm = t.dirs[t.nodes[parent.raw as usize].aux as usize];
    let cs = dm.child_start as usize;
    for i in cs..(cs + dm.child_len as usize) {
        let cid = t.children[i];
        if t.name_of(cid) == want {
            return Some(cid);
        }
    }
    None
}

#[test]
fn node_is_exactly_32_bytes() {
    assert_eq!(std::mem::size_of::<Node>(), 32);
}

#[test]
fn nameslab_preserves_valid_utf_8_and_sanitizes_invalid_bytes_to_u_fffd() {
    let mut slab = NameSlab::new();
    let mut bad = Vec::new();
    bad.push(97);
    bad.push(0xFF);
    bad.push(0xFE);
    bad.push(98);
    let (o1, l1) = slab.push_str("hello-世界.blood");
    let (o2, l2) = slab.push_bytes(&bad[..]);
    assert_eq!(slab.get(o1, l1), "hello-世界.blood");
    assert_eq!(slab.get(o2, l2), "a��b");
}

/// Blood's `trim` takes away the five spaces of ASCII. Rust's also takes these.
#[test]
fn sizes_with_other_spaces_around_them_are_refused() {
    for space in [
        "\u{a0}", "\u{3000}", "\u{1680}", "\u{85}", "\u{2028}", "\u{b}",
    ] {
        for text in [format!("{space}1K"), format!("1K{space}")] {
            assert!(parse_size(&text, false).is_err(), "{text:?}");
            assert!(parse_threshold(&text, false).is_err(), "{text:?}");
            assert_eq!(parse_block_size(&text), None, "{text:?}");
        }
    }
    let padded = " \t\r\n\u{c}1K \t\r\n\u{c}";
    assert_eq!(parse_size(padded, false).unwrap(), 1024);
    assert_eq!(parse_block_size(padded), Some(1024));
}

#[test]
fn parse_size_and_format_bytes_handle_binary_and_decimal_units() {
    assert_eq!(parse_size("0", false).unwrap(), 0);
    assert_eq!(parse_size("512", false).unwrap(), 512);
    assert_eq!(parse_size("10K", false).unwrap(), 10240);
    assert_eq!(parse_size("10M", false).unwrap(), 10485760);
    assert_eq!(parse_size("1.5MiB", false).unwrap(), 1572864);
    assert_eq!(parse_size("2GB", false).unwrap(), 2_000_000_000);
    assert!(parse_size("nope", false).is_err());
    assert_eq!(format_bytes_str(0, false), "0 B");
    assert_eq!(format_bytes_str(4096, false), "4.0 KiB");
    assert_eq!(format_bytes_str(1500, true), "1.5 KB");
}

#[test]
fn exact_stamp_union_hardlink_lca_across_sibling_dirs_and_delete() {
    let mut t = Tree::new("/r", "/r", 1, 0, 0, 0);
    let mut n0 = Vec::new();
    let mut e0: Vec<RawEntry> = Vec::new();
    e0.push(mk_entry(&mut n0, "a", EntryKind::Dir, 0, 0, 1, 10, 2));
    e0.push(mk_entry(&mut n0, "b", EntryKind::Dir, 0, 0, 1, 11, 2));
    let ds = apply_span_dirs(&mut t, zero_own(1), &e0, &n0, ROOT_ID);
    let dir_a = ds[0];
    let dir_b = ds[1];
    let mut na = Vec::new();
    let mut ea: Vec<RawEntry> = Vec::new();
    ea.push(mk_entry(
        &mut na,
        "h1",
        EntryKind::File,
        4096,
        1000,
        1,
        999,
        3,
    ));
    ea.push(mk_entry(
        &mut na,
        "h2",
        EntryKind::File,
        4096,
        1000,
        1,
        999,
        3,
    ));
    let _ = apply_span_dirs(&mut t, zero_own(1), &ea, &na, dir_a);
    let mut nb = Vec::new();
    let mut eb: Vec<RawEntry> = Vec::new();
    eb.push(mk_entry(
        &mut nb,
        "h3",
        EntryKind::File,
        4096,
        1000,
        1,
        999,
        3,
    ));
    let _ = apply_span_dirs(&mut t, zero_own(1), &eb, &nb, dir_b);
    t.finalize_hardlinks();
    // The inode's names live in two sibling directories, so the whole inode is charged to their
    // LCA (the root), never to whichever link was seen first.
    assert_eq!(t.nodes[dir_a.raw as usize].dsize, 0);
    assert_eq!(t.nodes[dir_b.raw as usize].dsize, 0);
    assert!(t.nodes[0].dsize == 4096 && t.nodes[0].asize == 1000);
    let h3 = t.children[t.dirs[t.nodes[dir_b.raw as usize].aux as usize].child_start as usize];
    t.tombstone_delete(h3);
    // Only `a`'s names remain, so the LCA descends to `a`; the root's total is unchanged.
    assert_eq!(t.nodes[dir_b.raw as usize].dsize, 0);
    assert_eq!(t.nodes[dir_a.raw as usize].dsize, 4096);
    assert_eq!(t.nodes[0].dsize, 4096);
}

#[test]
fn deterministic_sort_covers_size_apparent_name_count_asc_and_desc() {
    let mut t = Tree::new("/s", "/s", 0, 0, 0, 0);
    let mut nb = Vec::new();
    let mut es: Vec<RawEntry> = Vec::new();
    es.push(mk_entry(
        &mut nb,
        "zeta",
        EntryKind::File,
        4096,
        9000,
        0,
        1,
        1,
    ));
    es.push(mk_entry(
        &mut nb,
        "alpha",
        EntryKind::File,
        8192,
        100,
        0,
        2,
        1,
    ));
    let _ = apply_span_dirs(&mut t, zero_own(0), &es, &nb, ROOT_ID);
    let mut ids: Vec<NodeId> = vec![t.children[0], t.children[1]];
    t.sort_ids(&mut ids, SortKey::Size, SortOrder::Desc, false);
    assert_eq!(t.name_of(ids[0]), "alpha");
    t.sort_ids(&mut ids, SortKey::Apparent, SortOrder::Desc, false);
    assert_eq!(t.name_of(ids[0]), "zeta");
    t.sort_ids(&mut ids, SortKey::Name, SortOrder::Asc, false);
    assert_eq!(t.name_of(ids[0]), "alpha");
    t.sort_ids(&mut ids, SortKey::Name, SortOrder::Desc, false);
    assert_eq!(t.name_of(ids[0]), "zeta");
}

#[test]
fn by_ext_peels_trailing_numeric_version_segments_without_touching_alphanumeric_exts() {
    let mut sc = Vec::new();
    let cases: [(String, String); 12] = [
        ("libfoo.so.1".to_string(), ".so".to_string()),
        ("libfoo.so.1.2.3".to_string(), ".so".to_string()),
        ("ls.1".to_string(), "(no ext)".to_string()),
        ("foo.03".to_string(), "(no ext)".to_string()),
        ("bar.0".to_string(), "(no ext)".to_string()),
        ("clip.mp4".to_string(), ".mp4".to_string()),
        ("arch.7z".to_string(), ".7z".to_string()),
        ("db.sqlite3".to_string(), ".sqlite3".to_string()),
        ("a.tar.gz".to_string(), ".gz".to_string()),
        (".bashrc".to_string(), "(no ext)".to_string()),
        (".hidden.1".to_string(), "(no ext)".to_string()),
        ("Makefile".to_string(), "(no ext)".to_string()),
    ];
    for i in 0..12 {
        let (inp, want) = &cases[i];
        let mut b = Vec::new();
        b.extend_from_slice(inp.as_bytes());
        fill_ext_from_slice(&b[..], &mut sc);
        assert_eq!(bytes_to_str_lossy(&sc, 0, sc.len()), *want);
    }
}

#[test]
fn single_child_dir_chain_collapse_and_4_hardlink_by_ext_top_files_100_dedup_parity() {
    {
        let root = fresh_dir("chain-hl4").unwrap();
        let _later = Defer(|| remove_all(&root));
        // Single-child chain: iMovie.app -> Contents -> MacOS -> payload.bin (plus 3 hardlinks in MacOS & sibling)
        make_dir_all(&format!("{root}/iMovie.app/Contents/MacOS"));
        make_dir_all(&format!("{root}/links"));
        write_n(&format!("{root}/iMovie.app/Contents/MacOS/h0.bin"), 8192).unwrap();
        make_hardlink(
            &format!("{root}/iMovie.app/Contents/MacOS/h0.bin"),
            &format!("{root}/iMovie.app/Contents/MacOS/h1.bin"),
        )
        .unwrap();
        make_hardlink(
            &format!("{root}/iMovie.app/Contents/MacOS/h0.bin"),
            &format!("{root}/links/h2.bin"),
        )
        .unwrap();
        make_hardlink(
            &format!("{root}/iMovie.app/Contents/MacOS/h0.bin"),
            &format!("{root}/links/h3.bin"),
        )
        .unwrap();
        let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
        sc.scan_all(&mut t);
        // Full depth: iMovie.app/ and iMovie.app/Contents/ collapse into iMovie.app/Contents/MacOS/
        let mut ro = ReportOpts::default();
        ro.apparent = true;
        ro.by_ext = true;
        ro.top = Some(10);
        ro.scan_ms = 0;
        let mut rep = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
        rep.scan_ms = 0;
        // P1-5: 4 hardlinks to 8192-byte .bin -> 1 unique inode in --by-ext (8192 B, count=1, 100.0%) and 1 entry in top_files!
        assert!(rep.root_asize == 8192 && t.nodes[0].asize == 8192);
        assert!(rep.exts.len() == 1 && rep.exts[0].ext == ".bin");
        assert!(rep.exts[0].bytes == 8192 && rep.exts[0].count == 1);
        assert_eq!(rep.top_files.len(), 1);
        let mut h1 = Vec::new();
        let mut h2 = Vec::new();
        render_human(&t, ro, &mut h1);
        render_human_summary(&rep, ro, &mut h2);
        let htxt = bytes_str(&h1).unwrap();
        assert_eq!(htxt, bytes_str(&h2).unwrap());
        let collapsed_p = join_host_path(
            &join_host_path(&join_host_path(&root, "iMovie.app"), "Contents"),
            "MacOS",
        );
        let outer_p = join_host_path(&root, "iMovie.app");
        let mid_p = join_host_path(&outer_p, "Contents");
        assert!(htxt.contains(&format!("{collapsed_p}/ (")));
        assert!(!htxt.contains(&format!("{outer_p}/ (")));
        assert!(!htxt.contains(&format!("{mid_p}/ (")));
        assert!(htxt.contains("100.0%        1  .bin"));
        let mut j1 = Vec::new();
        let mut j2 = Vec::new();
        render_json(&t, ro, &mut j1);
        render_json_summary(&rep, ro, &mut j2);
        assert_eq!(bytes_str(&j1).unwrap(), bytes_str(&j2).unwrap());
        // At -d 1, child Contents is beyond max_depth=1, so iMovie.app/ MUST NOT collapse away!
        let mut ro_d1 = ro;
        ro_d1.max_depth = Some(1);
        let mut rep_d1 = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro_d1));
        rep_d1.scan_ms = 0;
        let mut hd1_t = Vec::new();
        let mut hd1_s = Vec::new();
        render_human(&t, ro_d1, &mut hd1_t);
        render_human_summary(&rep_d1, ro_d1, &mut hd1_s);
        let hd1_txt = bytes_str(&hd1_t).unwrap();
        assert_eq!(hd1_txt, bytes_str(&hd1_s).unwrap());
        assert!(hd1_txt.contains(&format!("{root}/iMovie.app/ (")));
    };
}

#[test]
fn real_dev_ino_nlink_1_fast_path_bypasses_hardlinktable_nlink_2_deduplicates() {
    {
        let root = fresh_dir("nlink-fast").unwrap();
        let _later = Defer(|| remove_all(&root));
        write_n(&format!("{root}/solo1.bin"), 4096).unwrap();
        write_n(&format!("{root}/solo2.bin"), 8192).unwrap();
        let (mut t1, mut sc1) = scan_at(&root, ScanOpts::default());
        sc1.scan_all(&mut t1);
        assert!(t1.devs[0] != 0 && sc1.root_dev == t1.devs[0]);
        assert!(t1.file_count == 2 && t1.error_count == 0);
        assert!(t1.hl.recs.is_empty() && t1.hl.buckets.is_empty());
        make_hardlink(
            &format!("{root}/solo1.bin"),
            &format!("{root}/solo1_link.bin"),
        )
        .unwrap();
        let (mut t2, mut sc2) = scan_at(&root, ScanOpts::default());
        sc2.scan_all(&mut t2);
        assert!(t2.file_count == 3 && t2.hl.recs.len() == 1);
        assert!(t2.hl.recs[0].nlink == 2 && t2.hl.recs[0].seen == 2);
        assert_eq!(
            t2.nodes[0].asize - t2.dirs[0].own_asize,
            t1.nodes[0].asize - t1.dirs[0].own_asize
        );
        assert_eq!(t2.nodes[0].dsize, t1.nodes[0].dsize);
        let mut td = Tree::new("/multi", "/multi", 10, 0, 0, 0);
        let mut nb = Vec::new();
        let mut es: Vec<RawEntry> = Vec::new();
        es.push(mk_entry(
            &mut nb,
            "dev_a",
            EntryKind::File,
            4096,
            1234,
            10,
            777,
            2,
        ));
        es.push(mk_entry(
            &mut nb,
            "dev_b",
            EntryKind::File,
            4096,
            1234,
            20,
            777,
            2,
        ));
        let _ = apply_span_dirs(&mut td, zero_own(10), &es, &nb, ROOT_ID);
        assert!(td.hl.recs.len() == 2 && td.nodes[0].dsize == 8192 && td.nodes[0].asize == 2468);
    };
}

/// Whether `delete_node_safe` removed the node: a refusal answers `Err` with its reason.
pub(crate) fn delete_ok(tree: &Tree, id: NodeId) -> bool {
    delete_node_safe(tree, id).is_ok()
}

#[test]
fn delete_node_safe_unlinks_symlinks_without_following_and_rejects_swapped_kinds_ancestors() {
    {
        let root = fresh_dir("del-safe").unwrap();
        let ext = fresh_dir("del-ext").unwrap();
        let _later = Defer(|| {
            remove_all(&root);
            remove_all(&ext);
        });
        write_n(&format!("{ext}/precious.bin"), 2048).unwrap();
        write_n(&format!("{ext}/victim.txt"), 512).unwrap();
        write_n(&format!("{root}/plain.txt"), 64).unwrap();
        write_n(&format!("{root}/swap_me"), 64).unwrap();
        make_dir_all(&format!("{root}/empty_dir"));
        make_dir_all(&format!("{root}/tree_dir/nested"));
        write_n(&format!("{root}/tree_dir/nested/x.bin"), 128).unwrap();
        run_ln(&["-s", &ext, &format!("{root}/tree_dir/inner_sym")]).unwrap();
        run_ln(&["-s", &ext, &format!("{root}/top_sym")]).unwrap();
        make_dir_all(&format!("{root}/anc"));
        write_n(&format!("{root}/anc/victim.txt"), 32).unwrap();
        let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
        sc.scan_all(&mut t);
        assert!(!delete_ok(&t, ROOT_ID));
        assert!(
            delete_ok(&t, find_child(&t, ROOT_ID, "plain.txt").unwrap_or(ROOT_ID))
                && !exists(&format!("{root}/plain.txt"))
        );
        assert!(
            delete_ok(&t, find_child(&t, ROOT_ID, "top_sym").unwrap_or(ROOT_ID))
                && !exists(&format!("{root}/top_sym"))
                && exists(&format!("{ext}/precious.bin"))
        );
        assert!(
            delete_ok(&t, find_child(&t, ROOT_ID, "empty_dir").unwrap_or(ROOT_ID))
                && !exists(&format!("{root}/empty_dir"))
        );
        assert!(
            delete_ok(&t, find_child(&t, ROOT_ID, "tree_dir").unwrap_or(ROOT_ID))
                && !exists(&format!("{root}/tree_dir"))
                && exists(&format!("{ext}/precious.bin"))
        );
        let swap_id = find_child(&t, ROOT_ID, "swap_me").unwrap_or(ROOT_ID);
        remove_all(&format!("{root}/swap_me"));
        make_dir_all(&format!("{root}/swap_me"));
        // The refusal names why, so the status bar can show it instead of a bare "delete failed".
        let swap_reason = match delete_node_safe(&t, swap_id) {
            Ok(_) => String::new(),
            Err(error) => error,
        };
        assert_eq!(swap_reason, "the entry changed on disk");
        assert!(exists(&format!("{root}/swap_me")));
        let anc_id = find_child(&t, ROOT_ID, "anc").unwrap_or(ROOT_ID);
        let vic_id = find_child(&t, anc_id, "victim.txt").unwrap_or(ROOT_ID);
        remove_all(&format!("{root}/anc"));
        run_ln(&["-s", &ext, &format!("{root}/anc")]).unwrap();
        assert!(!delete_ok(&t, vic_id) && exists(&format!("{ext}/victim.txt")));
    };
}

#[test]
fn dirmeta_preserves_u64_own_sizes_u32_max_and_hl_epoch_wraparound_keeps_exact_lca() {
    let huge: usize = 5_000_000_000;
    let mut t = Tree::new("/big", "/big", 1, huge, huge + 123, 0);
    t.hl_epoch = 0xFFFF_FFFF;
    let mut n0 = Vec::new();
    let mut e0: Vec<RawEntry> = Vec::new();
    e0.push(mk_entry(&mut n0, "x", EntryKind::Dir, huge, huge, 1, 10, 2));
    e0.push(mk_entry(&mut n0, "y", EntryKind::Dir, 0, 0, 1, 11, 2));
    let ds = apply_span_dirs(&mut t, zero_own(1), &e0, &n0, ROOT_ID);
    t.dirs[0].hl_stamp = 1;
    let mut nx = Vec::new();
    let mut ex: Vec<RawEntry> = Vec::new();
    ex.push(mk_entry(
        &mut nx,
        "h1",
        EntryKind::File,
        8192,
        100,
        1,
        500,
        3,
    ));
    ex.push(mk_entry(
        &mut nx,
        "h2",
        EntryKind::File,
        8192,
        100,
        1,
        500,
        3,
    ));
    let _ = apply_span_dirs(&mut t, zero_own(1), &ex, &nx, ds[0]);
    let mut ny = Vec::new();
    let mut ey: Vec<RawEntry> = Vec::new();
    ey.push(mk_entry(
        &mut ny,
        "h3",
        EntryKind::File,
        8192,
        100,
        1,
        500,
        3,
    ));
    let _ = apply_span_dirs(&mut t, zero_own(1), &ey, &ny, ds[1]);
    assert!(t.hl_epoch == 0xFFFF_FFFF && t.hl.recs[0].seen == 3);
    assert!(t.nodes[0].dsize == huge * 2 + 8192 && t.dirs[0].items == 5);
}

#[test]
fn collect_top_k_matches_unbounded_sort_bit_for_bit_across_equal_size_ties() {
    let mut t = Tree::new("/k", "/k", 1, 0, 0, 0);
    let mut nb = Vec::new();
    let mut es: Vec<RawEntry> = Vec::new();
    let names: [String; 8] = [
        "z.txt".to_string(),
        "b.txt".to_string(),
        "a.txt".to_string(),
        "m.txt".to_string(),
        "big2.bin".to_string(),
        "c.txt".to_string(),
        "big1.bin".to_string(),
        "d.txt".to_string(),
    ];
    let sizes: [usize; 8] = [4096, 4096, 4096, 4096, 8192, 4096, 8192, 1024];
    for i in 0..8 {
        es.push(mk_entry(
            &mut nb,
            &names[i],
            EntryKind::File,
            sizes[i],
            sizes[i],
            1,
            i + 1,
            1,
        ));
    }
    let _ = apply_span_dirs(&mut t, zero_own(1), &es, &nb, ROOT_ID);
    let ro = ReportOpts::default();
    let full = collect_top_rows(&t, ro, RowFilter::Files, None);
    let top4 = collect_top_rows(&t, ro, RowFilter::Files, Some(4));
    assert_eq!(top4.len(), 4);
    for i in 0..4 {
        assert_eq!(top4[i].handle, full[i].handle);
    }
}

#[test]
fn parse_size_byte_block_sums_formatting_ratios_ncdu_nlink_framing_and_enospc_never_overflow_or_swallow_errors()
 {
    assert_eq!(
        parse_size("18446744073709551615", false).unwrap(),
        usize::MAX
    );
    assert!(parse_size("18446744073709551616", false).is_err());
    assert!(parse_size("16777216T", false).is_err());
    assert!(parse_size("18446744073709551615K", false).is_err());
    assert_eq!(blocks_to_disk_bytes(-1), 0);
    assert_eq!(blocks_to_disk_bytes(0x7FFF_FFFF_FFFF_FFFF), usize::MAX);
    assert_eq!(add_sat(usize::MAX - 5, 10), usize::MAX);
    assert_eq!(format_bytes_str(usize::MAX, false), "16777216.0 TiB");
    assert_eq!(format_bytes_str(usize::MAX, true), "18446744.1 TB");
    assert_eq!(scale_ratio(usize::MAX, usize::MAX, 10000, true), 10000);
    assert_eq!(scale_ratio(usize::MAX - 1, usize::MAX, 10000, true), 10000);
    assert_eq!(
        scale_ratio(20_000_000_000_000_000, 20_000_000_000_000_000, 10000, true),
        10000
    );
    let mut hb = Vec::new();
    hb.extend_from_slice(b"[1,0,{},[{\"name\":\"r\"},{\"name\":\"a.bin\",\"asize\":18446744073709551600,\"dsize\":18446744073709551600},{\"name\":\"b.bin\",\"asize\":100,\"dsize\":100}]]");
    let ht = import_ncdu(&hb[..]).unwrap();
    assert!(ht.nodes[0].asize == usize::MAX && ht.nodes[0].dsize == usize::MAX);
    let mut ro = ReportOpts::default();
    ro.by_ext = true;
    let mut out_h = Vec::new();
    let mut out_j = Vec::new();
    render_human(&ht, ro, &mut out_h);
    render_json(&ht, ro, &mut out_j);
    assert!(!out_h.is_empty() && !out_j.is_empty());
    let mut nb = Vec::new();
    nb.extend_from_slice(b"[1,0,{},[{\"name\":\"r\"},{\"name\":\"a\",\"asize\":100,\"dsize\":100,\"ino\":7,\"nlink\":4294967296},{\"name\":\"b\",\"asize\":100,\"dsize\":100,\"ino\":7,\"nlink\":4294967296}]]");
    let nt = import_ncdu(&nb[..]).unwrap();
    assert!(nt.nodes[0].dsize == 100 && nt.nodes[0].asize == 100);
    let mut trunc = Vec::new();
    trunc.extend_from_slice(b"[1,0,{},[{\"name\":\"r\"}]");
    let mut trail = Vec::new();
    trail.extend_from_slice(b"[1,0,{},[{\"name\":\"r\"}]] junk");
    {
        assert!(import_ncdu(&trunc[..]).is_err());
        assert!(import_ncdu(&trail[..]).is_err());
    }
    capture::with(|s| s.fail = Some(libc::EPIPE));
    let bp_res = write_stdout_bytes(b"ok");
    assert!(matches!(
        bp_res,
        Err(sys::IoError {
            kind: sys::IoKind::BrokenPipe,
            ..
        })
    ));
    capture::with(|s| s.fail = Some(libc::ENOSPC));
    let full_res = write_stdout_bytes(b"ok");
    assert!(full_res.is_err());
}

#[test]
fn t_15000_shared_hardlinks_across_50_dirs_deduplicate_in_o_1_amortized_lca() {
    let mut t = Tree::new("/hl15k", "/hl15k", 1, 0, 0, 0);
    let mut n0 = Vec::new();
    let mut e0 = Vec::with_capacity(50);
    for d in 0..50 {
        e0.push(mk_entry(
            &mut n0,
            &format!("d{d}"),
            EntryKind::Dir,
            0,
            0,
            1,
            100 + d,
            2,
        ));
    }
    let subdirs = apply_span_dirs(&mut t, zero_own(1), &e0, &n0, ROOT_ID);
    assert_eq!(subdirs.len(), 50);
    let t0_ns = now_ns();
    let mut ticket_nodes: Vec<NodeId> = Vec::new();
    let mut accum = vec![
        DirAccum {
            dsize: 0,
            asize: 0,
            items: 0
        };
        t.dirs.len()
    ];
    for d in 0..50 {
        let mut nd = Vec::with_capacity(2400);
        let mut ed = Vec::with_capacity(300);
        for k in 0..300 {
            ed.push(mk_entry(
                &mut nd,
                &format!("l{k}"),
                EntryKind::File,
                4096,
                2048,
                1,
                999999,
                15000,
            ));
        }
        apply_span_deferred(
            &mut t,
            zero_own(1),
            &ed[..],
            &nd[..],
            subdirs[d],
            true,
            &mut ticket_nodes,
            &mut accum,
        );
    }
    t.rollup_bottom_up(&mut accum);
    assert!(((now_ns() - t0_ns) / 1_000_000) < 200);
    assert!(t.file_count == 15000 && t.nodes[0].dsize == 4096 && t.nodes[0].asize == 2048);
}

#[test]
fn summaryreport_human_paths_json_match_tree_bit_for_bit_and_linux_exclude_kernfs_succeeds() {
    {
        let root = fresh_dir("parity-tightfd").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/alpha/nested"));
        make_dir_all(&format!("{root}/beta"));
        write_n(&format!("{root}/alpha/nested/big.rs"), 9000).unwrap();
        write_n(&format!("{root}/alpha/mid.txt"), 1500).unwrap();
        write_n(&format!("{root}/beta/other.rs"), 3000).unwrap();
        make_hardlink(
            &format!("{root}/alpha/nested/big.rs"),
            &format!("{root}/beta/big_link.rs"),
        )
        .unwrap();
        run_ln(&[
            "-s",
            &format!("{root}/alpha/mid.txt"),
            &format!("{root}/beta/mid_sym"),
        ])
        .unwrap();
        let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
        sc.scan_all(&mut t);
        let mut ro = ReportOpts::default();
        ro.top = Some(10);
        ro.by_ext = true;
        ro.apparent = true;
        ro.scan_ms = 0;
        let mut rep = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
        rep.scan_ms = 0;
        let mut h1 = Vec::new();
        let mut h2 = Vec::new();
        render_human(&t, ro, &mut h1);
        render_human_summary(&rep, ro, &mut h2);
        assert_eq!(bytes_str(&h1).unwrap(), bytes_str(&h2).unwrap());
        let mut p1 = Vec::new();
        let mut p2 = Vec::new();
        render_paths(&t, ro, &mut p1);
        render_paths_summary(&rep, ro, &mut p2);
        assert_eq!(bytes_str(&p1).unwrap(), bytes_str(&p2).unwrap());
        let mut j1 = Vec::new();
        let mut j2 = Vec::new();
        render_json(&t, ro, &mut j1);
        render_json_summary(&rep, ro, &mut j2);
        assert_eq!(bytes_str(&j1).unwrap(), bytes_str(&j2).unwrap());
        if cfg!(target_os = "linux") && exists("/proc/self") {
            let mut kopts = ScanOpts::default();
            kopts.exclude_kernfs = true;
            let krep = unwrap_sum(scan_summary_str("/proc", kopts, ReportOpts::default()));
            assert!(krep.excluded_count == 1 && krep.file_count == 0 && krep.root_dsize == 0);
        }
    };
}

/// Builds `d/f` plus `d/<names[i]>/link` hardlinks and a `d/ctl` empty control, scans it, and
/// returns the tree and the control directory's own disk block.
pub(crate) fn lca_scan(tag: &str, names: &[String]) -> Result<(Tree, usize), os::Errno> {
    let root = fresh_dir(tag).unwrap();
    let d = format!("{root}/d");
    make_dir_all(&format!("{d}/ctl"));
    for i in 0..names.len() {
        make_dir_all(&format!("{d}/{}", names[i]));
    }
    write_n(&format!("{d}/f"), 4096).unwrap();
    for i in 0..names.len() {
        make_hardlink(&format!("{d}/f"), &format!("{d}/{}/link", names[i]))?;
    }
    let (mut t, mut sc) = scan_at(&d.clone(), ScanOpts::default());
    sc.scan_all(&mut t);
    let ctl = match find_child(&t, ROOT_ID, "ctl") {
        Some(id) => id,
        None => ROOT_ID,
    };
    let block = t.nodes[ctl.raw as usize].dsize;
    remove_all(&root);
    Ok((t, block))
}

#[test]
fn p1_243_hardlink_bytes_are_charged_to_the_names_lca_so_every_sibling_keeps_its_own_block() {
    {
        // Both naming sets must yield the same four directory totals (the 4096-byte own block
        // each), never one directory holding the inode and its siblings holding zero.
        let a_names: Vec<String> = vec![
            "a1".to_string(),
            "a2".to_string(),
            "a3".to_string(),
            "a4".to_string(),
        ];
        let (ta, block_a) = lca_scan("hl-lca-a", &a_names.clone()).unwrap();
        for i in 0..a_names.len() {
            let id = match find_child(&ta, ROOT_ID, &a_names[i].clone()) {
                Some(v) => v,
                None => ROOT_ID,
            };
            assert!(id != ROOT_ID);
            assert_eq!(ta.nodes[id.raw as usize].dsize, block_a);
            assert_eq!(ta.nodes[id.raw as usize].asize, 0);
        }
        assert_eq!(ta.nodes[0].asize, 4096);
        let s_names: Vec<String> = vec![
            "s1".to_string(),
            "s2".to_string(),
            "s3".to_string(),
            "s4".to_string(),
        ];
        let (ts, block_s) = lca_scan("hl-lca-s", &s_names.clone()).unwrap();
        for i in 0..s_names.len() {
            let id = match find_child(&ts, ROOT_ID, &s_names[i].clone()) {
                Some(v) => v,
                None => ROOT_ID,
            };
            assert!(id != ROOT_ID);
            assert_eq!(ts.nodes[id.raw as usize].dsize, block_s);
            assert_eq!(ts.nodes[id.raw as usize].asize, 0);
        }
        assert_eq!(ts.nodes[0].asize, 4096);
    };
}

#[test]
fn dir_trail_sep_uses_backslash_on_windows_and_forward_slash_on_posix() {
    assert_eq!(dir_trail_sep(0), b'/');
    assert_eq!(dir_trail_sep(1), b'/');
    assert_eq!(dir_trail_sep(2), b'\\');
}

pub(crate) fn chain_tree(depth: usize) -> (Tree, NodeId) {
    let mut t = Tree::new("/r", "r", 1, 0, 0, 0);
    let mut cur = ROOT_ID;
    for i in 0..depth {
        let (off, len) = t.names.push_str(&format!("d{i}"));
        let id = NodeId {
            raw: t.nodes.len() as u32,
        };
        t.nodes.push(Node {
            dsize: 0,
            asize: 0,
            parent: cur,
            aux: 0,
            name_off: off,
            name_len: len,
            flags: pack_flags(EntryKind::Dir, ExcludeKind::None, 0),
        });
        cur = id;
    }
    (t, cur)
}

#[test]
fn push_path_into_crosses_the_64_entry_stack_boundary() {
    let depths: &[usize] = &[0, 1, 63, 64, 65, 130];
    for i in 0..depths.len() {
        let n = depths[i];
        let (t, leaf) = chain_tree(n);
        let mut out = Vec::new();
        t.push_path_into(leaf, &mut out);
        let mut want = Vec::new();
        want.extend_from_slice(b"/r");
        for j in 0..n {
            push_path_sep_if_needed(&mut want);
            want.extend_from_slice(format!("d{j}").as_bytes());
        }
        assert_eq!(&out[..], &want[..]);
        assert_eq!(t.path_of(leaf).len(), want.len());
    }
}

#[test]
fn unified_utf_8_sanitizer_handles_valid_utf_8_nul_c0_c1_controls_invalid_bytes_and_truncation() {
    let valid = b"hi-\xe4\xb8\x96\xe7\x95\x8c";
    let mut o_raw = Vec::new();
    assert_eq!(
        push_sanitized_utf8(valid, usize::MAX, &mut o_raw),
        valid.len()
    );
    assert!(&o_raw[..] == valid);
    let mut o_hum = Vec::new();
    push_human_sanitized(valid, usize::MAX, &mut o_hum);
    assert!(&o_hum[..] == valid);
    // NUL, C0 controls, DEL, and C1 controls stay verbatim for raw UTF-8, escape for human output.
    let ctrl: &[u8] = &[
        0x00, 0x0a, 0x0d, 0x09, 0x1b, 0x7f, 0xc2, 0x80, 0xc2, 0x9f, 0xc2, 0xa0,
    ];
    o_raw.clear();
    assert_eq!(
        push_sanitized_utf8(ctrl, usize::MAX, &mut o_raw),
        ctrl.len()
    );
    assert!(&o_raw[..] == ctrl);
    o_hum.clear();
    push_human_sanitized(ctrl, usize::MAX, &mut o_hum);
    assert!(&o_hum[..] == b"\\x00\\n\\r\\t\\x1b\\x7f\\x80\\x9f\xc2\xa0");
    // Invalid UTF-8 bytes become U+FFFD in both paths; C1-prefix followed by ASCII is invalid, not C1.
    let bad: &[u8] = &[0xff, 0x80, 0xc2, b' ', 0x00];
    o_raw.clear();
    assert_eq!(push_sanitized_utf8(bad, usize::MAX, &mut o_raw), 11);
    assert!(&o_raw[..] == b"\xef\xbf\xbd\xef\xbf\xbd\xef\xbf\xbd \x00");
    o_hum.clear();
    push_human_sanitized(bad, usize::MAX, &mut o_hum);
    assert!(&o_hum[..] == b"\xef\xbf\xbd\xef\xbf\xbd\xef\xbf\xbd \\x00");
    // Truncation never emits a partial UTF-8 scalar, U+FFFD, or control escape.
    o_raw.clear();
    assert!(push_sanitized_utf8(b"a\xe4\xb8\x96", 3, &mut o_raw) == 1 && &o_raw[..] == b"a");
    o_raw.clear();
    assert!(push_sanitized_utf8(b"a\xff", 3, &mut o_raw) == 1 && &o_raw[..] == b"a");
    o_hum.clear();
    push_human_sanitized(b"a\x1b", 4, &mut o_hum);
    assert!(&o_hum[..] == b"a");
    o_hum.clear();
    push_human_sanitized(b"a\n", 3, &mut o_hum);
    assert!(&o_hum[..] == b"a\\n");
}

#[test]
fn unified_unit_parser_covers_parse_size_and_parse_block_size_suffixes_case_spaces_and_overflow() {
    // Exabyte bare and prefixed forms in parse_block_size match parse_size (si=false).
    assert_eq!(parse_block_size("E"), Some(1_152_921_504_606_846_976));
    assert_eq!(parse_block_size("1EiB"), Some(1_152_921_504_606_846_976));
    assert_eq!(parse_block_size("1EB"), Some(1_000_000_000_000_000_000));
    assert_eq!(parse_block_size("1eib"), Some(1_152_921_504_606_846_976));
    assert_eq!(parse_block_size("2kIb"), Some(2048));
    assert_eq!(parse_block_size("3gB"), Some(3_000_000_000));
    assert_eq!(parse_block_size("1t"), Some(1_099_511_627_776));
    assert_eq!(parse_block_size("16E"), None);
    assert_eq!(parse_block_size("19EB"), None);
    assert_eq!(parse_block_size("1 K"), None);
    // parse_size shares the suffix table, honors si, allows space before unit, and rejects invalid/overflow.
    assert_eq!(parse_size("2 kIb", false).unwrap(), 2048);
    assert_eq!(parse_size("2 k", true).unwrap(), 2000);
    assert_eq!(parse_size("1T", true).unwrap(), 1_000_000_000_000);
    assert_eq!(parse_size("1TiB", true).unwrap(), 1_099_511_627_776);
    assert_eq!(parse_size("4b", true).unwrap(), 4);
    assert!(parse_size("1Z", false).is_err());
    assert!(parse_size("1KiX", false).is_err());
    assert_eq!(
        parse_size("15.999999E", false).unwrap(),
        18_446_742_920_788_047_009
    );
    assert!(parse_size("16E", false).is_err());
    assert!(parse_size("19EB", true).is_err());
    assert!(parse_size("18446744073709551615K", false).is_err());
}

#[test]
fn entryhandle_separates_rootfile_from_entry_indices_without_sentinel_collisions() {
    assert!(EntryHandle::Entry(0xFFFF_FFFF) != EntryHandle::RootFile);
    assert!(EntryHandle::Entry(0) != EntryHandle::Entry(1));
    assert!(matches!(
        EntryHandle::Entry(0xFFFF_FFFF).cmp(&EntryHandle::RootFile),
        Ordering::Less
    ));
    assert!(matches!(
        EntryHandle::RootFile.cmp(&EntryHandle::Entry(0)),
        Ordering::Greater
    ));
    assert!(matches!(
        EntryHandle::RootFile.cmp(&EntryHandle::RootFile),
        Ordering::Equal
    ));
    {
        let dir = fresh_dir("entry-handle-root").unwrap();
        let _later = Defer(|| remove_all(&dir));
        let fp = format!("{dir}/solo.bin");
        write_n(&fp, 128).unwrap();
        let sub = format!("{dir}/sub");
        make_dir_all(&sub);
        write_n(&format!("{sub}/inner.bin"), 64).unwrap();
        let mut ro = ReportOpts::default();
        ro.apparent = true;
        let f_rep = unwrap_sum(scan_summary_str(&fp, ScanOpts::default(), ro));
        let (f_dirs, f_files) = f_rep.top_dirs_and_files(ro, Some(10), true, false);
        assert!(f_dirs.is_empty() && f_files.len() == 1);
        assert_eq!(f_files[0].handle, EntryHandle::RootFile);
        let mut p_out = Vec::new();
        let mut n_out = Vec::new();
        f_rep.push_row_path(f_files[0], &mut p_out);
        f_rep.push_row_name_raw(f_files[0], &mut n_out);
        assert!(bytes_str(&p_out).unwrap() == fp && bytes_str(&n_out).unwrap() == fp);
        let d_rep = unwrap_sum(scan_summary_str(&dir, ScanOpts::default(), ro));
        let (d_dirs, d_files) = d_rep.top_dirs_and_files(ro, Some(10), true, false);
        assert!(d_dirs.len() == 1 && matches!(d_dirs[0].handle, EntryHandle::Entry(_)));
        assert!(d_files.len() == 2 && matches!(d_files[0].handle, EntryHandle::Entry(_)));
    };
}

#[test]
fn tree_intern_dev_widens_past_65536_devices_without_sentinel_or_collision() {
    assert_eq!(std::mem::size_of::<DirMeta>(), 64);
    let mut t = Tree::new("/", "/", 0, 0, 0, 0);
    assert_eq!(t.intern_dev(0), 0);
    // Intern 65536 more distinct devices (indices 1..=65536), exercising the 16-entry linear-to-map
    // promotion, the 65536th device (index 65535), and the 65537th device (index 65536).
    for d in 1..65537 {
        let dev = d * 0x10001;
        let idx = t.intern_dev(dev);
        assert_eq!(idx, d as u32);
    }
    assert_eq!(t.devs.len(), 65537);
    assert_eq!(t.devs[65535], 65535 * 0x10001);
    assert_eq!(t.devs[65536], 65536 * 0x10001);
    // Re-interning existing devices across both sides of the map promotion and u16 boundary returns
    // their original indices without appending.
    for d in &[0, 1, 15, 16, 17, 65534, 65535, 65536] {
        assert_eq!(t.intern_dev(*d * 0x10001), *d as u32);
    }
    assert_eq!(t.devs.len(), 65537);
    // Distinct device indices above 65535 stay isolated in HardlinkTable for the same inode.
    let h0 = t.hl.get_or_insert(0, 42, 2, 4096, 100);
    let h1 = t.hl.get_or_insert(65535, 42, 2, 4096, 100);
    let h2 = t.hl.get_or_insert(65536, 42, 2, 4096, 100);
    assert!(h0 != h1 && h1 != h2 && h0 != h2);
}

#[test]
fn grow_ext_slots_keeps_hash_bytes_fnv_lookup_parity_across_multiple_resizes() {
    let mut tab = ExtTable::new();
    let mut name = Vec::new();
    // 200 distinct extensions cross the 64 -> 128 -> 256 -> 512 slot resize thresholds at 70% load.
    for pass in 0..2 {
        for i in 0..200 {
            name.clear();
            name.extend_from_slice(b"file.ext");
            push_u64(&mut name, i);
            name.extend_from_slice(b"x");
            record_ext_bytes(&mut tab, &name[..], (i + 1) * 10 + pass);
        }
    }
    let stats = finalize_ext_table(tab);
    assert_eq!(stats.len(), 200);
    let mut total_bytes: usize = 0;
    for i in 0..200 {
        assert_eq!(stats[i].count, 2);
        total_bytes += stats[i].bytes;
    }
    // Sum over i=0..199 of (2 * (i + 1) * 10 + 1) = 20 * 20100 + 200 = 402200.
    assert_eq!(total_bytes, 402200);
}

pub(crate) fn bdu_push_test_dir(
    t: &mut Tree,
    parent: NodeId,
    dev_idx: u32,
    ino: usize,
    dsize: usize,
) -> NodeId {
    let nid = NodeId {
        raw: t.nodes.len() as u32,
    };
    let didx = t.dirs.len() as u32;
    t.nodes.push(Node {
        dsize,
        asize: dsize,
        parent,
        aux: didx,
        name_off: NameOff { raw: 0 },
        name_len: 0,
        flags: pack_flags(EntryKind::Dir, ExcludeKind::None, 0),
    });
    t.dirs.push(DirMeta {
        node: nid,
        child_start: 0,
        child_len: 0,
        hl_stamp: 0,
        items: 0,
        mtime: 0,
        own_dsize: dsize,
        own_asize: dsize,
        dev_idx,
        scan_state: 0,
        ino,
    });
    t.dir_count += 1;
    let mut cur = parent;
    loop {
        let ci = cur.raw as usize;
        t.nodes[ci].dsize += dsize;
        t.nodes[ci].asize += dsize;
        t.dirs[t.nodes[ci].aux as usize].items += 1;
        if cur == ROOT_ID {
            break;
        }
        cur = t.nodes[ci].parent;
    }
    nid
}

pub(crate) fn bdu_push_test_hl(
    t: &mut Tree,
    parent: NodeId,
    dev_idx: u32,
    ino: usize,
    size: usize,
    seen: u32,
) -> NodeId {
    let nid = NodeId {
        raw: t.nodes.len() as u32,
    };
    let ri = t.hl.recs.len() as u32;
    t.nodes.push(Node {
        dsize: size,
        asize: size,
        parent,
        aux: ri,
        name_off: NameOff { raw: 0 },
        name_len: 0,
        flags: pack_flags(EntryKind::File, ExcludeKind::None, FLAG_HARDLINK),
    });
    t.hl.recs.push(HardlinkRec {
        ino,
        dev_idx,
        nlink: 2,
        seen,
        first_node: nid,
        extra_head: LINK_END,
        dsize: size,
        asize: size,
        charged_dir: parent,
        charged: true,
    });
    t.file_count += 1;
    let pi = parent.raw as usize;
    t.nodes[pi].dsize += size;
    t.nodes[pi].asize += size;
    t.dirs[t.nodes[pi].aux as usize].items += 1;
    nid
}

#[test]
fn dedupe_against_roots_handles_empty_singleton_intra_tree_duplicates_and_disjoint_tail_merge() {
    let mut seen: Vec<HlKey> = Vec::new();
    // Empty tree records: no-op.
    let mut t0 = Tree::new("/a", "a", 1, 0, 0, 0);
    t0.dedupe_against_roots(&mut seen);
    assert_eq!(seen.len(), 0);
    // Singleton (pn == 1) and seen == 0 skipped record.
    let mut t1 = Tree::new("/b", "b", 1, 0, 0, 0);
    let _skip = bdu_push_test_hl(&mut t1, ROOT_ID, 0, 999, 100, 0);
    let f1 = bdu_push_test_hl(&mut t1, ROOT_ID, 0, 10, 50, 1);
    t1.dedupe_against_roots(&mut seen);
    assert!(seen.len() == 1 && seen[0].ino == 10 && !t1.is_deleted(f1));
    // Intra-tree duplicate (dev, ino): smallest rec_idx (f2a) survives, later (f2b) is revoked.
    // Also uses disjoint-tail append since all new keys > 10.
    let mut t2 = Tree::new("/c", "c", 1, 0, 0, 0);
    let f2a = bdu_push_test_hl(&mut t2, ROOT_ID, 0, 20, 40, 1);
    let f2b = bdu_push_test_hl(&mut t2, ROOT_ID, 0, 20, 40, 1);
    let f2c = bdu_push_test_hl(&mut t2, ROOT_ID, 0, 30, 60, 1);
    t2.dedupe_against_roots(&mut seen);
    assert!(!t2.is_deleted(f2a) && t2.is_deleted(f2b) && !t2.is_deleted(f2c));
    assert!(seen.len() == 3 && seen[0].ino == 10 && seen[1].ino == 20 && seen[2].ino == 30);
    // External duplicate revoked while fresh interleaved key merges sorted without duplicates.
    let mut t3 = Tree::new("/d", "d", 1, 0, 0, 0);
    let f3_dup = bdu_push_test_hl(&mut t3, ROOT_ID, 0, 20, 40, 1);
    let f3_new_a = bdu_push_test_hl(&mut t3, ROOT_ID, 0, 25, 25, 1);
    let f3_new_b = bdu_push_test_hl(&mut t3, ROOT_ID, 0, 15, 25, 1);
    t3.dedupe_against_roots(&mut seen);
    assert!(t3.is_deleted(f3_dup) && !t3.is_deleted(f3_new_a) && !t3.is_deleted(f3_new_b));
    assert!(seen.len() == 5 && seen[1].ino == 15 && seen[2].ino == 20 && seen[3].ino == 25);
}

#[test]
fn revoke_seen_dirs_handles_unsorted_slices_over_16_duplicates_and_parent_with_zero_ino_sentinel() {
    let mut t = Tree::new("/r", "r", 1, 0, 0, 0);
    // Parent dir with ino == 0 and out-of-range sentinel dev_idx; must not index t.devs.
    let p_zero = bdu_push_test_dir(&mut t, ROOT_ID, 999_999, 0, 16);
    let child_hit = bdu_push_test_dir(&mut t, p_zero, 0, 42, 32);
    let child_miss = bdu_push_test_dir(&mut t, p_zero, 0, 43, 32);
    // Unsorted seen list with > 16 entries and duplicate (1, 42).
    let mut seen: Vec<HlKey> = Vec::new();
    for k in 0..20 {
        seen.push(HlKey {
            dev: 1,
            ino: 100 - k * 2,
        });
    }
    seen.push(HlKey { dev: 1, ino: 42 });
    seen.push(HlKey { dev: 1, ino: 42 });
    let before_p = t.nodes[p_zero.raw as usize].dsize;
    let before_r = t.nodes[0].dsize;
    t.revoke_seen_dirs(&seen);
    assert!(!t.is_deleted(p_zero) && t.is_deleted(child_hit) && !t.is_deleted(child_miss));
    assert_eq!(t.nodes[p_zero.raw as usize].dsize, before_p - 32);
    assert_eq!(t.nodes[0].dsize, before_r - 32);
    // merge_dir_identities keeps seen sorted and deduplicated.
    let mut merged: Vec<HlKey> = Vec::new();
    t.merge_dir_identities(&mut merged);
    assert!(seen_hl_is_sorted(&merged[..]) && merged.len() == 2);
}

#[test]
fn revoke_external_duplicate_hides_extra_hardlinks_and_updates_counts_without_double_subtracting() {
    // Scan `sub2` before `sub1` so `finalize_hardlinks` promotes `sub1/f0` (leaving it inside
    // `extra_head`) and charges the shared inode once at `ROOT_ID` (LCA).
    let mut t = Tree::new("/r", "r", 1, 0, 0, 0);
    let mut rnb = Vec::new();
    let sub_ids = apply_span_dirs(
        &mut t,
        zero_own(1),
        &[
            mk_entry(&mut rnb, "sub1", EntryKind::Dir, 0, 0, 1, 2, 2),
            mk_entry(&mut rnb, "sub2", EntryKind::Dir, 0, 0, 1, 3, 2),
        ],
        &rnb,
        ROOT_ID,
    );
    let sub1 = sub_ids[0];
    let sub2 = sub_ids[1];
    let mut nb2 = Vec::new();
    let _ = apply_span_dirs(
        &mut t,
        zero_own(1),
        &[
            mk_entry(&mut nb2, "f1.bin", EntryKind::File, 4096, 4096, 1, 77, 3),
            mk_entry(&mut nb2, "f2.bin", EntryKind::File, 4096, 4096, 1, 77, 3),
        ],
        &nb2,
        sub2,
    );
    let mut nb1 = Vec::new();
    let _ = apply_span_dirs(
        &mut t,
        zero_own(1),
        &[
            mk_entry(&mut nb1, "f0.bin", EntryKind::File, 4096, 4096, 1, 77, 3),
            mk_entry(&mut nb1, "keep.bin", EntryKind::File, 500, 500, 1, 78, 1),
        ],
        &nb1,
        sub1,
    );
    let f1 = NodeId { raw: 3 };
    let f2 = NodeId { raw: 4 };
    let f0 = NodeId { raw: 5 };
    let keep = NodeId { raw: 6 };
    t.finalize_hardlinks();
    assert!(t.hl.recs[0].first_node == f0 && t.file_count == 4 && t.nodes[0].dsize == 4596);
    let mut seen: Vec<HlKey> = vec![HlKey { dev: 1, ino: 77 }];
    t.dedupe_against_roots(&mut seen);
    assert!(t.is_deleted(f0) && t.is_deleted(f1) && t.is_deleted(f2) && !t.is_deleted(keep));
    assert!(
        t.nodes[f0.raw as usize].dsize == 0
            && t.nodes[f1.raw as usize].dsize == 0
            && t.nodes[f2.raw as usize].dsize == 0
    );
    assert!(t.file_count == 1 && t.nodes[0].dsize == 500 && t.nodes[0].asize == 500);
    assert_eq!(t.dirs[0].items, 3);
    assert_eq!(t.dirs[t.nodes[sub1.raw as usize].aux as usize].items, 1);
    assert_eq!(t.dirs[t.nodes[sub2.raw as usize].aux as usize].items, 0);
    // Calling again is a no-op once every link is already deleted.
    t.revoke_external_duplicate(0);
    assert!(t.file_count == 1 && t.nodes[0].dsize == 500 && t.dirs[0].items == 3);
    // Already-deleted extra link and a cyclic `extra_head` chain must terminate without undercount.
    let mut tc = Tree::new("/c", "c", 1, 0, 0, 0);
    let owner = bdu_push_test_hl(&mut tc, ROOT_ID, 0, 90, 1000, 3);
    let keep_c = bdu_push_test_hl(&mut tc, ROOT_ID, 0, 91, 200, 1);
    let dead_extra = NodeId {
        raw: tc.nodes.len() as u32,
    };
    tc.nodes.push(Node {
        dsize: 0,
        asize: 0,
        parent: ROOT_ID,
        aux: 0,
        name_off: NameOff { raw: 0 },
        name_len: 0,
        flags: pack_flags(
            EntryKind::File,
            ExcludeKind::None,
            FLAG_HARDLINK | FLAG_DELETED,
        ),
    });
    let live_extra = NodeId {
        raw: tc.nodes.len() as u32,
    };
    tc.nodes.push(Node {
        dsize: 1000,
        asize: 1000,
        parent: ROOT_ID,
        aux: 0,
        name_off: NameOff { raw: 0 },
        name_len: 0,
        flags: pack_flags(EntryKind::File, ExcludeKind::None, FLAG_HARDLINK),
    });
    tc.file_count += 1;
    tc.dirs[0].items += 1;
    tc.hl.links.push(HlLink {
        node: dead_extra,
        next: 2,
    });
    tc.hl.links.push(HlLink {
        node: live_extra,
        next: 1,
    });
    tc.hl.recs[0].extra_head = 1;
    tc.revoke_external_duplicate(0);
    assert!(
        tc.is_deleted(owner)
            && tc.is_deleted(dead_extra)
            && tc.is_deleted(live_extra)
            && !tc.is_deleted(keep_c)
    );
    assert!(
        tc.file_count == 1
            && tc.dirs[0].items == 1
            && tc.nodes[0].dsize == 200
            && tc.nodes[live_extra.raw as usize].dsize == 0
    );
}

#[test]
fn by_ext_handles_single_file_roots_including_dotted_parent_directories_in_tree_and_summaryreport()
{
    {
        let root = fresh_dir("single-file-byext").unwrap();
        let _later = Defer(|| remove_all(&root));
        let dotted = join_host_path(&root, "dir.v1");
        make_dir_all(&dotted);
        let solo = join_host_path(&dotted, "solo.BIN");
        let readme = join_host_path(&dotted, "README");
        let hidden = join_host_path(&dotted, ".hidden");
        write_n(&solo, 1234).unwrap();
        write_n(&readme, 456).unwrap();
        write_n(&hidden, 78).unwrap();
        let mut ro = ReportOpts::default();
        ro.by_ext = true;
        ro.apparent = true;
        ro.scan_ms = 0;
        let cases: Vec<(String, String, usize)> = vec![
            (solo.clone(), ".bin".to_string(), 1234),
            (readme.clone(), "(no ext)".to_string(), 456),
            (hidden.clone(), "(no ext)".to_string(), 78),
        ];
        for i in 0..cases.len() {
            let (fp, want_ext, want_sz) = &cases[i];
            let (mut st, mut ssc) = scan_at(fp, ScanOpts::default());
            ssc.scan_all(&mut st);
            let mut srep = unwrap_sum(scan_summary_str(fp, ScanOpts::default(), ro));
            srep.scan_ms = 0;
            let te = st.by_ext(ro);
            let se = srep.by_ext(ro);
            assert!(
                te.len() == 1
                    && te[0].ext == *want_ext
                    && te[0].bytes == *want_sz
                    && te[0].count == 1
            );
            assert!(
                se.len() == 1
                    && se[0].ext == *want_ext
                    && se[0].bytes == *want_sz
                    && se[0].count == 1
            );
            let mut ht = Vec::new();
            let mut hs = Vec::new();
            render_human(&st, ro, &mut ht);
            render_human_summary(&srep, ro, &mut hs);
            assert!(
                bytes_str(&ht).unwrap() == bytes_str(&hs).unwrap()
                    && bytes_str(&ht).unwrap().contains(want_ext)
            );
            let mut jt = Vec::new();
            let mut js = Vec::new();
            render_json(&st, ro, &mut jt);
            render_json_summary(&srep, ro, &mut js);
            assert!(
                bytes_str(&jt).unwrap() == bytes_str(&js).unwrap()
                    && bytes_str(&jt).unwrap().contains(&format!(
                        "\"ext\":\"{want_ext}\",\"bytes\":{want_sz},\"count\":1"
                    ))
            );
        }
        // Disabled `by_ext` keeps summary `exts` empty, and a directory root skips `ROOT_ID` itself.
        let mut ro_off = ReportOpts::default();
        ro_off.apparent = true;
        let srep_off = unwrap_sum(scan_summary_str(&solo, ScanOpts::default(), ro_off));
        assert_eq!(srep_off.exts.len(), 0);
        let (mut dt, mut dsc) = scan_at(&dotted, ScanOpts::default());
        dsc.scan_all(&mut dt);
        let de = dt.by_ext(ro);
        assert!(
            de.len() == 2
                && de[0].ext == ".bin"
                && de[0].bytes == 1234
                && de[1].ext == "(no ext)"
                && de[1].bytes == 534
                && de[1].count == 2
        );
    };
}

#[test]
fn by_ext_with_max_bytes_and_top_skips_oversized_leading_extensions_in_human_and_json() {
    let mut t = Tree::new("/ext", "ext", 1, 0, 0, 0);
    let mut nb = Vec::new();
    let _ = apply_span_dirs(
        &mut t,
        zero_own(1),
        &[
            mk_entry(&mut nb, "a.huge", EntryKind::File, 10000, 10000, 1, 1, 1),
            mk_entry(&mut nb, "b.mid1", EntryKind::File, 5000, 5000, 1, 2, 1),
            mk_entry(&mut nb, "c.mid2", EntryKind::File, 4000, 4000, 1, 3, 1),
            mk_entry(&mut nb, "d.small", EntryKind::File, 3000, 3000, 1, 4, 1),
            mk_entry(&mut nb, "e.tiny", EntryKind::File, 100, 100, 1, 5, 1),
        ],
        &nb,
        ROOT_ID,
    );
    let mut ro = ReportOpts::default();
    ro.by_ext = true;
    ro.apparent = true;
    ro.max_bytes = Some(6000);
    ro.top = Some(2);
    let mut hb = Vec::new();
    render_human(&t, ro, &mut hb);
    let htxt = bytes_str(&hb).unwrap();
    assert!(
        htxt.contains(".mid1")
            && htxt.contains(".mid2")
            && !htxt.contains(".huge")
            && !htxt.contains(".small")
            && !htxt.contains(".tiny")
    );
    let mut jb = Vec::new();
    render_json(&t, ro, &mut jb);
    assert!(bytes_str(&jb).unwrap().contains("\"by_ext\":[{\"ext\":\".mid1\",\"bytes\":5000,\"count\":1},{\"ext\":\".mid2\",\"bytes\":4000,\"count\":1}]"));
    // `min_bytes` + `max_bytes` with larger `--top` emits only the matching window.
    ro.min_bytes = 200;
    ro.top = Some(5);
    let mut jb2 = Vec::new();
    render_json(&t, ro, &mut jb2);
    assert!(bytes_str(&jb2).unwrap().contains("\"by_ext\":[{\"ext\":\".mid1\",\"bytes\":5000,\"count\":1},{\"ext\":\".mid2\",\"bytes\":4000,\"count\":1},{\"ext\":\".small\",\"bytes\":3000,\"count\":1}]"));
    // Unlimited JSON (`--tree` with no `--top`) returns all entries within `max_bytes`.
    let mut rot = ReportOpts::default();
    rot.by_ext = true;
    rot.apparent = true;
    rot.tree_view = true;
    rot.max_bytes = Some(6000);
    let mut jbt = Vec::new();
    render_json(&t, rot, &mut jbt);
    let jttxt = bytes_str(&jbt).unwrap();
    assert!(
        !jttxt.contains("\".huge\"") && jttxt.contains("\".mid1\"") && jttxt.contains("\".tiny\"")
    );
    // `--top 0` suppresses all extension rows in both renderers.
    ro.top = Some(0);
    let mut hb0 = Vec::new();
    render_human(&t, ro, &mut hb0);
    assert!(!bytes_str(&hb0).unwrap().contains("By extension:"));
    let mut jb0 = Vec::new();
    render_json(&t, ro, &mut jb0);
    assert!(bytes_str(&jb0).unwrap().contains("\"by_ext\":[]"));
}

pub(crate) fn mk_excl_entry(
    names: &mut Vec<u8>,
    name: &str,
    kind: EntryKind,
    exclude: ExcludeKind,
    dsize: usize,
    asize: usize,
) -> RawEntry {
    let mut e = mk_entry(names, name, kind, dsize, asize, 1, 0, 1);
    e.exclude = exclude;
    e
}

#[test]
fn tombstone_delete_and_revoke_seen_dirs_skip_live_counters_and_items_for_excluded_entries() {
    let mut t = Tree::new("/r", "r", 1, 0, 0, 0);
    let mut rnb = Vec::new();
    let pending = apply_span_dirs(
        &mut t,
        zero_own(1),
        &[
            mk_entry(&mut rnb, "keep.txt", EntryKind::File, 4096, 100, 1, 10, 1),
            mk_entry(&mut rnb, "keep.lnk", EntryKind::Symlink, 0, 4, 1, 11, 1),
            mk_entry(&mut rnb, "keep_dir", EntryKind::Dir, 4096, 64, 1, 12, 2),
            mk_excl_entry(
                &mut rnb,
                "ex.txt",
                EntryKind::File,
                ExcludeKind::Pattern,
                8192,
                500,
            ),
            mk_excl_entry(
                &mut rnb,
                "ex.lnk",
                EntryKind::Symlink,
                ExcludeKind::Pattern,
                0,
                9,
            ),
            mk_excl_entry(
                &mut rnb,
                "ex_dir",
                EntryKind::Dir,
                ExcludeKind::CacheTag,
                4096,
                64,
            ),
            mk_entry(&mut rnb, "sub", EntryKind::Dir, 4096, 64, 1, 13, 2),
        ],
        &rnb,
        ROOT_ID,
    );
    let keep_dir = pending[0];
    let sub = pending[1];
    let rcs = t.dirs[0].child_start as usize;
    let ex_file = t.children[rcs + 3];
    let ex_link = t.children[rcs + 4];
    let ex_dir = t.children[rcs + 5];
    let _ = apply_span_dirs(&mut t, zero_own(1), &Vec::new(), &Vec::new(), keep_dir);
    let mut snb = Vec::new();
    let _ = apply_span_dirs(
        &mut t,
        zero_own(1),
        &[
            mk_entry(&mut snb, "live.bin", EntryKind::File, 4096, 200, 1, 20, 1),
            mk_excl_entry(
                &mut snb,
                "skip.bin",
                EntryKind::File,
                ExcludeKind::Pattern,
                4096,
                200,
            ),
            mk_excl_entry(
                &mut snb,
                "skip_dir",
                EntryKind::Dir,
                ExcludeKind::Pattern,
                4096,
                64,
            ),
        ],
        &snb,
        sub,
    );
    // Root + keep_dir + sub = 3 dirs; keep.txt + live.bin = 2 files; keep.lnk = 1 symlink;
    // items = 5 live entries (keep.txt, keep.lnk, keep_dir, sub, live.bin); 5 excluded.
    assert!(t.file_count == 2 && t.symlink_count == 1 && t.dir_count == 3);
    assert!(t.excluded_count == 5 && t.dirs[0].items == 5);
    let d0 = t.nodes[0].dsize;
    let a0 = t.nodes[0].asize;
    // Deleting excluded leaf entries (and re-deleting) leaves live totals and items untouched.
    t.tombstone_delete(ex_file);
    t.tombstone_delete(ex_file);
    assert!(t.is_deleted(ex_file) && t.excluded_count == 4);
    assert!(t.file_count == 2 && t.symlink_count == 1 && t.dir_count == 3);
    assert!(t.dirs[0].items == 5 && t.nodes[0].dsize == d0 && t.nodes[0].asize == a0);
    t.tombstone_delete(ex_link);
    assert!(t.is_deleted(ex_link) && t.excluded_count == 3);
    assert!(t.symlink_count == 1 && t.dirs[0].items == 5);
    // Deleting an excluded directory leaves dir_count and ancestor items untouched.
    t.tombstone_delete(ex_dir);
    assert!(t.is_deleted(ex_dir) && t.excluded_count == 2);
    assert!(t.dir_count == 3 && t.dirs[0].items == 5 && t.nodes[0].dsize == d0);
    // Deleting a live directory containing excluded children subtracts only live nodes from live counters.
    t.tombstone_delete(sub);
    assert!(t.is_deleted(sub) && t.excluded_count == 0);
    assert!(t.file_count == 1 && t.symlink_count == 1 && t.dir_count == 2);
    assert_eq!(t.dirs[0].items, 3);
    assert!(t.nodes[0].dsize == d0 - 8192 && t.nodes[0].asize == a0 - 264);
    // revoke_seen_dirs uses live_subtree_nodes + tombstone_subtree: excluded descendants must not undercount.
    let mut t2 = Tree::new("/r2", "r2", 1, 0, 0, 0);
    let mut nb2 = Vec::new();
    let p2 = apply_span_dirs(
        &mut t2,
        zero_own(1),
        &[
            mk_entry(&mut nb2, "keep.txt", EntryKind::File, 4096, 123, 1, 30, 1),
            mk_entry(&mut nb2, "dup", EntryKind::Dir, 4096, 64, 1, 77, 2),
        ],
        &nb2,
        ROOT_ID,
    );
    let dup = p2[0];
    let mut dnb = Vec::new();
    let _ = apply_span_dirs(
        &mut t2,
        zero_own(1),
        &[
            mk_entry(&mut dnb, "f.bin", EntryKind::File, 4096, 50, 1, 31, 1),
            mk_entry(&mut dnb, "l.bin", EntryKind::Symlink, 0, 5, 1, 32, 1),
            mk_excl_entry(
                &mut dnb,
                "ef.bin",
                EntryKind::File,
                ExcludeKind::Pattern,
                4096,
                99,
            ),
            mk_excl_entry(
                &mut dnb,
                "el.bin",
                EntryKind::Symlink,
                ExcludeKind::Pattern,
                0,
                9,
            ),
            mk_excl_entry(
                &mut dnb,
                "ed",
                EntryKind::Dir,
                ExcludeKind::CacheTag,
                4096,
                64,
            ),
        ],
        &dnb,
        dup,
    );
    assert!(t2.file_count == 2 && t2.symlink_count == 1 && t2.dir_count == 2);
    assert!(t2.excluded_count == 3 && t2.dirs[0].items == 4);
    let seen: Vec<HlKey> = vec![HlKey { dev: 1, ino: 77 }];
    t2.revoke_seen_dirs(&seen);
    assert!(t2.is_deleted(dup) && t2.excluded_count == 0);
    assert!(t2.file_count == 1 && t2.symlink_count == 0 && t2.dir_count == 1);
    assert!(t2.dirs[0].items == 1 && t2.nodes[0].dsize == 4096 && t2.nodes[0].asize == 123);
    let dcs = t2.dirs[t2.nodes[dup.raw as usize].aux as usize].child_start as usize;
    for i in 0..5 {
        assert!(t2.is_deleted(t2.children[dcs + i]));
    }
}
