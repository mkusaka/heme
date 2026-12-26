//! Fail-first regression tests: single-child directory folding must never leak into `-d N`,
//! `--flat`, `--json` or `--paths-only`, whose rows must stay GNU `du`-exact (every directory
//! keeps its own row and its own byte count; no dropped parent, no inflated child).
use super::*;

#[test]
fn single_child_dirs_keep_their_own_d_flat_json_paths_rows_gnu_du_parity() {
    {
        let root = fresh_dir("du-parity-only").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/only/child"));
        make_dir_all(&format!("{root}/sibling"));
        write_n(&format!("{root}/only/child/f"), 12288).unwrap();
        write_n(&format!("{root}/sibling/g"), 4096).unwrap();
        let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
        sc.scan_all(&mut t);
        let mut only_id = ROOT_ID;
        let mut sibling_id = ROOT_ID;
        for i in 0..t.children.len() {
            let id = t.children[i];
            if t.name_of(id) == "only" {
                only_id = id;
            } else if t.name_of(id) == "sibling" {
                sibling_id = id;
            }
        }
        assert!(only_id != ROOT_ID && sibling_id != ROOT_ID);
        let odm = t.dirs[t.nodes[only_id.raw as usize].aux as usize];
        let child_id = t.children[odm.child_start as usize];
        let only_sz = t.nodes[only_id.raw as usize].dsize;
        let child_sz = t.nodes[child_id.raw as usize].dsize;
        assert!(only_sz >= child_sz);
        // `-d 2`: both the parent and its only child keep their own rows and their own bytes.
        let mut ro = ReportOpts::default();
        ro.max_depth = Some(2);
        ro.top = Some(20);
        ro.scan_ms = 0;
        let dv = collect_top_rows_mode(&t, ro, RowFilter::Dirs, Some(20), true);
        assert_eq!(dv.len(), 3);
        let mut saw_only = false;
        let mut saw_child = false;
        for i in 0..dv.len() {
            let r = dv[i];
            if r.handle == EntryHandle::Entry(only_id.raw) {
                saw_only = true;
                assert_eq!(r.dsize, only_sz);
            }
            if r.handle == EntryHandle::Entry(child_id.raw) {
                saw_child = true;
                assert_eq!(r.dsize, child_sz);
            }
        }
        assert!(saw_only && saw_child);
        let mut rep = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
        rep.scan_ms = 0;
        let mut h1 = Vec::new();
        let mut h2 = Vec::new();
        render_human(&t, ro, &mut h1);
        render_human_summary(&rep, ro, &mut h2);
        let htxt = bytes_str(&h1).unwrap();
        assert_eq!(htxt, bytes_str(&h2).unwrap());
        assert!(
            htxt.contains(&format!("{root}/only/ ("))
                && htxt.contains(&format!("{root}/only/child/ ("))
        );
        // `--flat` is a flat listing too: parent and child both appear.
        let mut rf = ro;
        rf.flat = true;
        let mut f1 = Vec::new();
        let mut f2 = Vec::new();
        render_human(&t, rf, &mut f1);
        render_human_summary(&rep, rf, &mut f2);
        let ftxt = bytes_str(&f1).unwrap();
        assert!(ftxt == bytes_str(&f2).unwrap() && ftxt.contains("Top entries:"));
        assert!(
            ftxt.contains(&format!("{root}/only/ ("))
                && ftxt.contains(&format!("{root}/only/child/ ("))
        );
        // `--json` must carry both dirs with their own disk bytes.
        let mut j1 = Vec::new();
        let mut j2 = Vec::new();
        render_json(&t, ro, &mut j1);
        render_json_summary(&rep, ro, &mut j2);
        let jtxt = bytes_str(&j1).unwrap();
        assert_eq!(jtxt, bytes_str(&j2).unwrap());
        assert!(
            jtxt.contains(&format!("\"path\":\"{root}/only\""))
                && jtxt.contains(&format!("\"path\":\"{root}/only/child\""))
        );
        assert!(jtxt.contains(&format!("\"disk_bytes\":{child_sz}")));
        // `--paths-only` must list the parent path as well.
        let mut rp = ro;
        rp.paths_only = true;
        let mut rp_rep = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), rp));
        rp_rep.scan_ms = 0;
        let mut p1 = Vec::new();
        let mut p2 = Vec::new();
        render_paths(&t, rp, &mut p1);
        render_paths_summary(&rp_rep, rp, &mut p2);
        let ptxt = bytes_str(&p1).unwrap();
        assert_eq!(ptxt, bytes_str(&p2).unwrap());
        assert!(
            ptxt.contains(&format!("{root}/only\n"))
                && ptxt.contains(&format!("{root}/only/child\n"))
        );
        // The ranked interactive summary keeps folding the chain (deepest useful dir wins), and
        // the surviving row must describe exactly the path it prints: the child's own bytes/items.
        let mut rd = ReportOpts::default();
        rd.top = Some(20);
        rd.scan_ms = 0;
        let df = collect_top_rows(&t, rd, RowFilter::Dirs, Some(20));
        let mut folded_outer = false;
        let mut folded_child = false;
        for i in 0..df.len() {
            let r = df[i];
            if r.handle == EntryHandle::Entry(only_id.raw) {
                folded_outer = true;
            }
            if r.handle == EntryHandle::Entry(child_id.raw) {
                folded_child = r.dsize == child_sz && r.items == t.items_of(child_id);
            }
        }
        assert!(!folded_outer && folded_child);
    };
}

#[test]
fn long_single_child_chain_keeps_every_d_row_at_its_own_size_gnu_du_parity() {
    {
        let root = fresh_dir("du-parity-chain").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/a/b/c/d"));
        write_n(&format!("{root}/a/b/c/d/big.bin"), 102400).unwrap();
        let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
        sc.scan_all(&mut t);
        // root/a (1), root/a/b (2), root/a/b/c (3), root/a/b/c/d (4)
        let a_id = t.children[0];
        let adm = t.dirs[t.nodes[a_id.raw as usize].aux as usize];
        let b_id = t.children[adm.child_start as usize];
        let bdm = t.dirs[t.nodes[b_id.raw as usize].aux as usize];
        let c_id = t.children[bdm.child_start as usize];
        let mut ro = ReportOpts::default();
        ro.max_depth = Some(3);
        ro.top = Some(10);
        ro.scan_ms = 0;
        let dv = collect_top_rows_mode(&t, ro, RowFilter::Dirs, Some(10), true);
        assert_eq!(dv.len(), 3);
        let mut a_hit = false;
        let mut b_hit = false;
        let mut c_hit = false;
        for i in 0..dv.len() {
            let r = dv[i];
            if r.handle == EntryHandle::Entry(a_id.raw) {
                a_hit = true;
                assert_eq!(r.dsize, t.nodes[a_id.raw as usize].dsize);
            }
            if r.handle == EntryHandle::Entry(b_id.raw) {
                b_hit = true;
                assert_eq!(r.dsize, t.nodes[b_id.raw as usize].dsize);
            }
            if r.handle == EntryHandle::Entry(c_id.raw) {
                c_hit = true;
                assert_eq!(r.dsize, t.nodes[c_id.raw as usize].dsize);
            }
        }
        assert!(a_hit && b_hit && c_hit);
        let mut rep = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
        rep.scan_ms = 0;
        let mut j1 = Vec::new();
        let mut j2 = Vec::new();
        render_json(&t, ro, &mut j1);
        render_json_summary(&rep, ro, &mut j2);
        assert_eq!(bytes_str(&j1).unwrap(), bytes_str(&j2).unwrap());
        let jtxt = bytes_str(&j1).unwrap();
        assert!(
            jtxt.contains(&format!("\"path\":\"{root}/a\""))
                && jtxt.contains(&format!("\"path\":\"{root}/a/b\""))
                && jtxt.contains(&format!("\"path\":\"{root}/a/b/c\""))
        );
        // -d 1 stays valid: only `a`, and it keeps `a`'s own recursive total (never its parent's).
        let mut r1 = ReportOpts::default();
        r1.max_depth = Some(1);
        r1.top = Some(10);
        r1.scan_ms = 0;
        let d1 = collect_top_rows_mode(&t, r1, RowFilter::Dirs, Some(10), true);
        assert!(
            d1.len() == 1
                && d1[0].handle == EntryHandle::Entry(a_id.raw)
                && d1[0].dsize == t.nodes[a_id.raw as usize].dsize
        );
    };
}

#[test]
fn tree_keeps_every_level_it_reaches_and_honors_explicit_d_fail_first() {
    {
        let root = fresh_dir("bdu-tree-depth").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/l1/l2/l3/l4/l5"));
        write_n(&format!("{root}/l1/l2/l3/l4/l5/deep.bin"), 8192).unwrap();
        let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
        sc.scan_all(&mut t);
        let mut ro = ReportOpts::default();
        ro.tree_view = true;
        ro.scan_ms = 0;
        let mut full = Vec::new();
        render_human(&t, ro, &mut full);
        let ftxt = bytes_str(&full).unwrap();
        assert!(ftxt.contains("deep.bin"));
        assert!(ftxt.contains("]            l5/"));
        let mut rd = ro;
        rd.max_depth = Some(2);
        let mut cut = Vec::new();
        render_human(&t, rd, &mut cut);
        let ctxt = bytes_str(&cut).unwrap();
        assert!(ctxt.contains("l2/") && !ctxt.contains("l3/") && !ctxt.contains("deep.bin"));
    };
}

#[test]
fn json_by_ext_applies_min_bytes_like_the_human_breakdown_fail_first() {
    {
        let root = fresh_dir("bdu-json-ext-min").unwrap();
        let _later = Defer(|| remove_all(&root));
        write_n(&format!("{root}/big.bin"), 20000).unwrap();
        write_n(&format!("{root}/tiny.txt"), 10).unwrap();
        let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
        sc.scan_all(&mut t);
        let mut ro = ReportOpts::default();
        ro.by_ext = true;
        ro.apparent = true;
        ro.min_bytes = 1024;
        ro.scan_ms = 0;
        let mut j1 = Vec::new();
        render_json(&t, ro, &mut j1);
        let jtxt = bytes_str(&j1).unwrap();
        assert!(jtxt.contains("\".bin\"") && !jtxt.contains("\".txt\""));
        let mut rep = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
        rep.scan_ms = 0;
        let mut j2 = Vec::new();
        render_json_summary(&rep, ro, &mut j2);
        assert_eq!(bytes_str(&j1).unwrap(), bytes_str(&j2).unwrap());
        assert!(jtxt.contains("\"by_ext\":[{\"ext\":\".bin\""));
    };
}

#[test]
fn hardlink_finalize_keeps_the_displaced_first_owner_for_delete_hand_off_fail_first() {
    let mut t = Tree::new("/r", "/r", 1, 0, 0, 0);
    let mut nr = Vec::new();
    let mut er: Vec<RawEntry> = Vec::new();
    er.push(mk_entry(&mut nr, "zz", EntryKind::Dir, 0, 0, 1, 10, 2));
    er.push(mk_entry(&mut nr, "aa", EntryKind::Dir, 0, 0, 1, 11, 2));
    let ds = apply_span_dirs(&mut t, zero_own(1), &er, &nr, ROOT_ID);
    let dir_zz = ds[0];
    let dir_aa = ds[1];
    let mut nz = Vec::new();
    let mut ez: Vec<RawEntry> = Vec::new();
    ez.push(mk_entry(
        &mut nz,
        "y",
        EntryKind::File,
        4096,
        1000,
        1,
        500,
        2,
    ));
    let _ = apply_span_dirs(&mut t, zero_own(1), &ez, &nz, dir_zz);
    let mut na = Vec::new();
    let mut ea: Vec<RawEntry> = Vec::new();
    ea.push(mk_entry(
        &mut na,
        "x",
        EntryKind::File,
        4096,
        1000,
        1,
        500,
        2,
    ));
    let _ = apply_span_dirs(&mut t, zero_own(1), &ea, &na, dir_aa);
    let zy = match find_child(&t, dir_zz, "y") {
        Some(id) => id,
        None => {
            unreachable!()
        }
    };
    let ax = match find_child(&t, dir_aa, "x") {
        Some(id) => id,
        None => {
            unreachable!()
        }
    };
    t.finalize_hardlinks();
    assert!(t.items_of(dir_zz) == 1 && t.items_of(dir_aa) == 1);
    // zz is readdir-first, so its name is the credited file row; the shared bytes are charged to
    // the siblings' LCA (the root), leaving both directories with their own block only.
    assert_eq!(
        t.hl.recs[t.nodes[ax.raw as usize].aux as usize].first_node,
        zy
    );
    assert_eq!(t.nodes[zy.raw as usize].dsize, 4096);
    assert_eq!(t.nodes[ax.raw as usize].dsize, 0);
    assert_eq!(t.nodes[0].dsize, 4096);
    t.tombstone_delete(zy);
    // The surviving name takes the display credit and the charge moves to its own directory.
    assert_eq!(t.nodes[ax.raw as usize].dsize, 4096);
    assert_eq!(t.nodes[dir_aa.raw as usize].dsize, 4096);
    assert_eq!(t.nodes[0].dsize, 4096);
    assert!(t.items_of(dir_aa) == 1 && t.items_of(dir_zz) == 0);
}

#[test]
fn deleting_a_non_owner_hardlink_never_leaks_the_item_count_fail_first() {
    let mut t = Tree::new("/r", "/r", 1, 0, 0, 0);
    let mut nr = Vec::new();
    let mut er: Vec<RawEntry> = Vec::new();
    er.push(mk_entry(&mut nr, "zz", EntryKind::Dir, 0, 0, 1, 10, 2));
    er.push(mk_entry(&mut nr, "aa", EntryKind::Dir, 0, 0, 1, 11, 2));
    let ds = apply_span_dirs(&mut t, zero_own(1), &er, &nr, ROOT_ID);
    let dir_zz = ds[0];
    let mut nz = Vec::new();
    let mut ez: Vec<RawEntry> = Vec::new();
    ez.push(mk_entry(
        &mut nz,
        "y",
        EntryKind::File,
        4096,
        1000,
        1,
        500,
        2,
    ));
    let _ = apply_span_dirs(&mut t, zero_own(1), &ez, &nz, dir_zz);
    let mut na = Vec::new();
    let mut ea: Vec<RawEntry> = Vec::new();
    ea.push(mk_entry(
        &mut na,
        "x",
        EntryKind::File,
        4096,
        1000,
        1,
        500,
        2,
    ));
    let _ = apply_span_dirs(&mut t, zero_own(1), &ea, &na, ds[1]);
    let zy = match find_child(&t, dir_zz, "y") {
        Some(id) => id,
        None => {
            unreachable!()
        }
    };
    assert_eq!(t.items_of(dir_zz), 1);
    t.tombstone_delete(zy);
    assert_eq!(t.items_of(dir_zz), 0);
    assert_eq!(t.nodes[0].dsize, 4096);
}

#[test]
fn ncdu_export_writes_the_real_hardlink_size_on_every_name_and_f_round_trips_fail_first() {
    let mut t = Tree::new("/r", "/r", 1, 0, 0, 0);
    let mut nr = Vec::new();
    let mut er: Vec<RawEntry> = Vec::new();
    er.push(mk_entry(&mut nr, "zz", EntryKind::Dir, 0, 0, 1, 10, 2));
    er.push(mk_entry(&mut nr, "aa", EntryKind::Dir, 0, 0, 1, 11, 2));
    let ds = apply_span_dirs(&mut t, zero_own(1), &er, &nr, ROOT_ID);
    let mut nz = Vec::new();
    let mut ez: Vec<RawEntry> = Vec::new();
    ez.push(mk_entry(
        &mut nz,
        "y",
        EntryKind::File,
        4096,
        1000,
        1,
        500,
        2,
    ));
    let _ = apply_span_dirs(&mut t, zero_own(1), &ez, &nz, ds[0]);
    let mut na = Vec::new();
    let mut ea: Vec<RawEntry> = Vec::new();
    ea.push(mk_entry(
        &mut na,
        "x",
        EntryKind::File,
        4096,
        1000,
        1,
        500,
        2,
    ));
    let _ = apply_span_dirs(&mut t, zero_own(1), &ea, &na, ds[1]);
    t.finalize_hardlinks();
    let mut out = Vec::new();
    export_ncdu_mem(&t, 1700000000, &mut out);
    assert!(
        bytes_str(&out)
            .unwrap()
            .contains("\"name\":\"y\",\"asize\":1000,\"dsize\":4096")
    );
    let it = import_ncdu(&out[..]).unwrap();
    assert_eq!(it.du_bytes(false), 4096);
}

#[test]
fn multi_operand_l_scans_overlapping_roots_and_flat_walks_never_re_emit_a_paid_subtree_fail_first()
{
    {
        let root = fresh_dir("forest-overlap").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/sub/deep"));
        make_dir_all(&format!("{root}/a"));
        make_dir_all(&format!("{root}/b"));
        write_n(&format!("{root}/a/x"), 100000).unwrap();
        make_hardlink(&format!("{root}/a/x"), &format!("{root}/b/y")).unwrap();
        write_n(&format!("{root}/sub/deep/z"), 20000).unwrap();
        let sub = join_host_path(&root, "sub");
        let base = scan_forest(&raw_of(&[&root, &sub]), &ScanOpts::default()).unwrap();
        assert_eq!(base.trees.len(), 1);
        let mut lo = ScanOpts::default();
        lo.count_links = true;
        let lf = scan_forest(&raw_of(&[&root, &sub]), &lo).unwrap();
        assert_eq!(lf.trees.len(), 2);
        assert!(lf.trees[0].du_bytes(false) > base.trees[0].du_bytes(false));
        let rev = scan_forest(&raw_of(&[&sub, &root]), &ScanOpts::default()).unwrap();
        assert_eq!(rev.trees.len(), 2);
        let mut rp = ReportOpts::default();
        rp.paths_only = true;
        rp.top = Some(1000);
        let mut pb = Vec::new();
        render_forest_paths(&rev, rp, &mut pb);
        let ptxt = bytes_str(&pb).unwrap();
        let mut hits: usize = 0;
        let mut k: usize = 0;
        while k + 6 <= ptxt.len() {
            if ptxt.as_bytes()[k] == 100
                && ptxt.as_bytes()[k + 1] == 101
                && ptxt.as_bytes()[k + 2] == 101
                && ptxt.as_bytes()[k + 3] == 112
                && ptxt.as_bytes()[k + 4] == b'/'
                && ptxt.as_bytes()[k + 5] == b'z'
            {
                hits += 1;
            }
            k += 1;
        }
        assert_eq!(hits, 1);
    };
}

#[test]
fn file_operands_dedupe_across_roots_unless_l_fail_first() {
    {
        let root = fresh_dir("file-operands").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/a"));
        make_dir_all(&format!("{root}/b"));
        write_n(&format!("{root}/a/x"), 100000).unwrap();
        make_hardlink(&format!("{root}/a/x"), &format!("{root}/b/y")).unwrap();
        let x = join_host_path(&root, "a");
        let y = join_host_path(&root, "b");
        let fx = join_host_path(&x, "x");
        let fy = join_host_path(&y, "y");
        let f1 = scan_forest(&raw_of(&[&fx, &fx]), &ScanOpts::default()).unwrap();
        assert_eq!(f1.trees.len(), 1);
        let f2 = scan_forest(&raw_of(&[&fx, &fy]), &ScanOpts::default()).unwrap();
        assert_eq!(f2.trees.len(), 1);
        let mut ro = ReportOpts::default();
        ro.summarize = true;
        ro.total = true;
        let mut out = Vec::new();
        render_forest_du(&f2, ro, &mut out);
        assert!(bytes_str(&out).unwrap().contains("\ttotal\n"));
        let mut lo = ScanOpts::default();
        lo.count_links = true;
        let f3 = scan_forest(&raw_of(&[&fx, &fy]), &lo).unwrap();
        assert_eq!(f3.trees.len(), 2);
    };
}

#[test]
fn l_descends_inner_symlinked_dirs_once_skips_cycles_and_honors_l_fail_first() {
    {
        let root = fresh_dir("deref-inner").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/real"));
        write_n(&format!("{root}/real/f"), 30000).unwrap();
        let link = join_host_path(&root, "link");
        run_ln(&["-s", "real", &link]).unwrap();
        run_ln(&["-s", "..", &format!("{root}/real/up")]).unwrap();
        let mut so = ScanOpts::default();
        so.deref = true;
        let (mut dt, mut dsc) = scan_at(&root.clone(), so);
        dsc.scan_all(&mut dt);
        assert_eq!(dsc.root_errno, 0);
        assert!(dt.file_count == 1 && dt.dir_count == 2);
        let (mut rt, mut rsc) = scan_at(&join_host_path(&root, "real"), ScanOpts::default());
        rsc.scan_all(&mut rt);
        assert_eq!(
            dt.du_bytes(false),
            rt.du_bytes(false) + dt.dirs[0].own_dsize
        );
        let mut lo = ScanOpts::default();
        lo.deref = true;
        lo.count_links = true;
        let (mut lt, mut lsc) = scan_at(&root.clone(), lo);
        lsc.scan_all(&mut lt);
        assert_eq!(lsc.root_errno, 0);
        assert_eq!(lt.file_count, 2);
        assert_eq!(
            lt.du_bytes(false),
            rt.du_bytes(false) * 2 + lt.dirs[0].own_dsize
        );
        let mut uo = ScanOpts::default();
        uo.deref = true;
        uo.force_dt_unknown = true;
        let (mut ut, mut usc) = scan_at(&root.clone(), uo);
        usc.scan_all(&mut ut);
        assert_eq!(usc.root_errno, 0);
        assert!(ut.file_count == 1 && ut.du_bytes(false) == dt.du_bytes(false));
        let mut fo = ScanOpts::default();
        fo.deref = true;
        let fl = scan_forest(&raw_of(&[&link, &join_host_path(&root, "real")]), &fo).unwrap();
        assert_eq!(fl.trees.len(), 1);
    };
}

#[test]
fn sort_name_count_ranks_every_file_in_summary_and_tree_alike_fail_first() {
    {
        let root = fresh_dir("sort-all").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/sub"));
        for i in 0..30 {
            write_n(&format!("{root}/f{i}.bin"), (i + 1) * 1000).unwrap();
        }
        write_n(&format!("{root}/sub/zzz.bin"), 500).unwrap();
        let (mut t, mut sc) = scan_at(&root.clone(), ScanOpts::default());
        sc.scan_all(&mut t);
        let mut rn = ReportOpts::default();
        rn.top = Some(5);
        rn.scan_ms = 0;
        rn.sort = SortKey::Name;
        let mut rc = ReportOpts::default();
        rc.top = Some(5);
        rc.scan_ms = 0;
        rc.sort = SortKey::Count;
        let mut rep_n = unwrap_sum(scan_summary_str(&root.clone(), ScanOpts::default(), rn));
        rep_n.scan_ms = 0;
        let mut rep_c = unwrap_sum(scan_summary_str(&root.clone(), ScanOpts::default(), rc));
        rep_c.scan_ms = 0;
        let mut hn = Vec::new();
        render_human(&t, rn, &mut hn);
        let mut sn = Vec::new();
        render_human_summary(&rep_n, rn, &mut sn);
        let ntxt = bytes_str(&hn).unwrap();
        assert_eq!(ntxt, bytes_str(&sn).unwrap());
        assert!(ntxt.contains("/f0.bin"));
        let mut hc = Vec::new();
        render_human(&t, rc, &mut hc);
        let mut sc2 = Vec::new();
        render_human_summary(&rep_c, rc, &mut sc2);
        let ctxt = bytes_str(&hc).unwrap();
        assert_eq!(ctxt, bytes_str(&sc2).unwrap());
        assert!(ctxt.contains("/f0.bin"));
    };
}

#[test]
fn derefseen_grows_by_load_and_a_50_directory_l_scan_stays_small_fail_first() {
    {
        // Growth follows the load factor (inserted keys vs table capacity). The old
        // `(used.len() + 1) * 10 >= used.len() * 7` compared capacity with itself, so it doubled
        // on every insert: 20 keys left a 2^20-slot table instead of 64.
        let mut seen = DerefSeen::new();
        for i in 0..20 {
            assert!(!seen.take(7, i));
        }
        assert_eq!(seen.used.len(), 64);
        assert!(seen.take(7, 3));
        // 50 sibling directories: 51 takes plus the root grow the table once, never per take.
        let root = fresh_dir("deref-50").unwrap();
        let _later = Defer(|| remove_all(&root));
        for i in 0..50 {
            make_dir_all(&format!("{root}/d{i}"));
            write_n(&format!("{root}/d{i}/f"), 4096 * (i + 1)).unwrap();
        }
        let mut so = ScanOpts::default();
        so.deref = true;
        let (mut t, mut sc) = scan_at(&root.clone(), so);
        sc.scan_all(&mut t);
        assert_eq!(sc.root_errno, 0);
        assert!(t.dir_count == 51 && t.file_count == 50);
        assert_eq!(t.du_bytes(true), 50 * 4096 * 51 / 2);
    };
}

#[test]
fn one_scan_worker_rule_clamps_l_for_the_cli_plan_and_the_tui_plan_alike_fail_first() {
    let auto = ScanOpts::default();
    assert_eq!(scan_threads(&auto), 0);
    let mut many = ScanOpts::default();
    many.threads = 8;
    assert_eq!(scan_threads(&many), 8);
    // The TUI resolves its FdPlan through this same rule, so a deref session walks serially and
    // per-worker cycle/visited guards stay sound.
    let mut deref = ScanOpts::default();
    deref.threads = 8;
    deref.deref = true;
    assert_eq!(scan_threads(&deref), 1);
}

#[test]
fn l_dedups_file_symlink_targets_with_nlink_1_unless_l_fail_first() {
    {
        let root = fresh_dir("deref-file-links").unwrap();
        let _later = Defer(|| remove_all(&root));
        write_n(&format!("{root}/f"), 100000).unwrap();
        run_ln(&["-s", "f", &join_host_path(&root, "l1")]).unwrap();
        run_ln(&["-s", "f", &join_host_path(&root, "l2")]).unwrap();
        // Without -L the two symlinks are symlinks; the file itself is counted once.
        let (mut nt, mut nsc) = scan_at(&root.clone(), ScanOpts::default());
        nsc.scan_all(&mut nt);
        assert!(nt.file_count == 1 && nt.symlink_count == 2);
        let fnode = match find_child(&nt, ROOT_ID, "f") {
            Some(v) => v,
            None => {
                unreachable!()
            }
        };
        let fsz = nt.nodes[fnode.raw as usize].dsize;
        // -L follows all three names to one `nlink == 1` inode: file + symlink to it counts once.
        let mut so = ScanOpts::default();
        so.deref = true;
        let (mut dt, mut dsc) = scan_at(&root.clone(), so);
        dsc.scan_all(&mut dt);
        assert_eq!(dsc.root_errno, 0);
        assert_eq!(dt.file_count, 3);
        assert_eq!(dt.du_bytes(false), dt.dirs[0].own_dsize + fsz);
        // -l asks for every name, so the inode is counted three times.
        let mut lo = ScanOpts::default();
        lo.deref = true;
        lo.count_links = true;
        let (mut lt, mut lsc) = scan_at(&root.clone(), lo);
        lsc.scan_all(&mut lt);
        assert_eq!(lsc.root_errno, 0);
        assert_eq!(lt.du_bytes(false), lt.dirs[0].own_dsize + fsz * 3);
    };
}

#[test]
fn a_file_operand_and_a_directory_hardlink_share_one_seen_set_and_revoke_drops_counts_fail_first() {
    {
        let root = fresh_dir("forest-file-link").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/a"));
        make_dir_all(&format!("{root}/b"));
        write_n(&format!("{root}/a/x"), 100000).unwrap();
        make_hardlink(&format!("{root}/a/x"), &format!("{root}/b/y")).unwrap();
        let x = join_host_path(&join_host_path(&root, "a"), "x");
        let b = join_host_path(&root, "b");
        // `bdu a/x b`: the file operand names the inode, so `b/y` is a duplicate inside `b`.
        let fwd = scan_forest(&raw_of(&[&x, &b]), &ScanOpts::default()).unwrap();
        assert_eq!(fwd.trees.len(), 2);
        assert_eq!(fwd.trees[0].du_bytes(true), 100000);
        assert_eq!(fwd.trees[1].du_bytes(true), 0);
        assert_eq!(fwd.trees[1].file_count, 0);
        assert_eq!(fwd.trees[1].dirs[0].items, 0);
        // Reversed, the directory credits the inode and the file operand is skipped whole.
        let rev = scan_forest(&raw_of(&[&b, &x]), &ScanOpts::default()).unwrap();
        assert_eq!(rev.trees.len(), 1);
        assert_eq!(rev.trees[0].du_bytes(true), 100000);
        // -l counts every name again.
        let mut lo = ScanOpts::default();
        lo.count_links = true;
        let lf = scan_forest(&raw_of(&[&x, &b]), &lo).unwrap();
        assert_eq!(lf.trees.len(), 2);
        assert!(lf.trees[0].du_bytes(true) == 100000 && lf.trees[1].du_bytes(true) == 100000);
    };
}

#[test]
fn ncdu_import_fails_fast_on_dev_zero_without_unbounded_read() {
    if exists("/dev/zero") {
        let at0 = match (|| -> Result<usize, Failure> {
            let _ = run_words(&["-f", "/dev/zero", "--json"])?;
            Ok(999)
        })() {
            Ok(v) => v,
            Err(Failure::Ncdu(NcduError { at, .. })) => at,
            Err(Failure::Fault(Fault::Help)) => 998,
            Err(Failure::Fault(Fault::Version)) => 998,
            Err(Failure::Fault(Fault::UsageNamed { .. })) => 998,
            Err(Failure::BadSize(BadSize { .. })) => 998,
            Err(Failure::Io(sys::IoError { .. })) => 998,
        };
        assert_eq!(at0, 0);
    };
}

#[test]
fn paths_only_0_and_flat_include_hardlink_sibling_paths_in_tree_and_summary_without_breaking_total_bytes()
 {
    {
        let root = fresh_dir("hl-paths-flat").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/a"));
        make_dir_all(&format!("{root}/b"));
        write_n(&format!("{root}/a/x"), 8192).unwrap();
        make_hardlink(&format!("{root}/a/x"), &format!("{root}/b/y")).unwrap();
        let (mut t, mut sc) = scan_at(&root.clone(), ScanOpts::default());
        sc.scan_all(&mut t);
        t.finalize_hardlinks();
        let mut ro = ReportOpts::default();
        ro.top = Some(20);
        ro.apparent = true;
        ro.scan_ms = 0;
        let mut rep = unwrap_sum(scan_summary_str(&root.clone(), ScanOpts::default(), ro));
        rep.scan_ms = 0;
        assert!(t.nodes[0].asize == 8192 && rep.root_asize == 8192);
        assert!(t.file_count == 2 && rep.file_count == 2);
        let mut rp = ro;
        rp.paths_only = true;
        let mut pt = Vec::new();
        let mut ps = Vec::new();
        render_paths(&t, rp, &mut pt);
        render_paths_summary(&rep, rp, &mut ps);
        let ptxt = bytes_str(&pt).unwrap();
        assert_eq!(ptxt, bytes_str(&ps).unwrap());
        assert!(ptxt.contains("/a/x\n") && ptxt.contains("/b/y\n"));
        let mut rz = rp;
        rz.nul_delim = true;
        let mut zt = Vec::new();
        let mut zs = Vec::new();
        render_paths(&t, rz, &mut zt);
        render_paths_summary(&rep, rz, &mut zs);
        assert!(matches!(cmp_byte_slices(&zt[..], &zs[..]), Ordering::Equal));
        let mut rf = ro;
        rf.flat = true;
        let mut ft = Vec::new();
        let mut fs = Vec::new();
        render_human(&t, rf, &mut ft);
        render_human_summary(&rep, rf, &mut fs);
        let ftxt = bytes_str(&ft).unwrap();
        assert_eq!(ftxt, bytes_str(&fs).unwrap());
        assert!(ftxt.contains("/a/x\n") && ftxt.contains("/b/y\n"));
    };
}

#[test]
fn tree_by_ext_renders_extension_breakdown_and_e_z_strips_short_option_separator() {
    {
        let root = fresh_dir("tree-ext-eq").unwrap();
        let _later = Defer(|| remove_all(&root));
        write_n(&format!("{root}/=z"), 4096).unwrap();
        write_n(&format!("{root}/keep.txt"), 8192).unwrap();
        let parsed = parse_args(&["-E==z", &root]).unwrap();
        assert_eq!(parsed.scan.excludes.len(), 1);
        let (mut te, mut sce) = scan_at(&root.clone(), parsed.scan.clone_opts());
        sce.scan_all(&mut te);
        assert!(te.file_count == 1 && te.excluded_count == 1);
        // Past `--`, `-E==z` stays a literal positional operand.
        let lit = parse_args(&["--", "-E==z"]).unwrap();
        assert!(lit.path == "-E==z" && lit.scan.excludes.is_empty());
        let (mut t, mut sc) = scan_at(&root.clone(), ScanOpts::default());
        sc.scan_all(&mut t);
        let mut ro = ReportOpts::default();
        ro.tree_view = true;
        ro.by_ext = true;
        ro.apparent = true;
        ro.scan_ms = 0;
        let mut out = Vec::new();
        render_human(&t, ro, &mut out);
        let txt = bytes_str(&out).unwrap();
        assert!(txt.contains("keep.txt") && txt.contains("By extension:") && txt.contains(".txt"));
    };
}

#[test]
fn chmod_111_parent_stats_direct_file_cleanly_and_chmod_444_dir_emits_valid_json_with_exit_1() {
    {
        let root = fresh_dir("perm-111-444").unwrap();
        let d111 = format!("{root}/exec_only");
        let d444 = format!("{root}/read_only");
        let _later = Defer(|| {
            let _ = run_cmd_ok("chmod", &["755", &d111]);
            let _ = run_cmd_ok("chmod", &["755", &d444]);
            remove_all(&root);
        });
        make_dir_all(&d111.clone());
        make_dir_all(&d444.clone());
        write_n(&format!("{d111}/target.bin"), 4096).unwrap();
        write_n(&format!("{d444}/child.bin"), 4096).unwrap();
        run_cmd_ok("chmod", &["111", &d111]).unwrap();
        run_cmd_ok("chmod", &["444", &d444]).unwrap();
        let target = format!("{d111}/target.bin");
        let (mut tf, mut scf) = scan_at(&target.clone(), ScanOpts::default());
        scf.scan_all(&mut tf);
        assert!(scf.root_errno == 0 && tf.file_count == 1 && tf.nodes[0].asize == 4096);
        let rf_sum = unwrap_sum(scan_summary_str(
            &target.clone(),
            ScanOpts::default(),
            ReportOpts::default(),
        ));
        assert!(rf_sum.file_count == 1 && rf_sum.root_asize == 4096);
        let is_root_uid = exists(&format!("{d444}/child.bin"));
        if !is_root_uid {
            let r4_sum = unwrap_sum(scan_summary_str(
                &d444.clone(),
                ScanOpts::default(),
                ReportOpts::default(),
            ));
            assert!(r4_sum.error_count >= 1 && r4_sum.dir_count == 1);
            let mut jbuf = Vec::new();
            render_json_summary(&r4_sum, ReportOpts::default(), &mut jbuf);
            let jtxt = bytes_str(&jbuf).unwrap();
            assert!(jtxt.starts_with("{\"root\":") && jtxt.contains("\"error_count\":1"));
            let rc_json = run_words(&["--json", &d444]).unwrap();
            assert_eq!(rc_json, 1);
        }
    };
}

#[test]
fn parallel_j_8_equal_size_same_leaf_tie_ordering_matches_j_1_deterministically() {
    {
        let root = fresh_dir("par-tie-det").unwrap();
        let _later = Defer(|| remove_all(&root));
        for i in 0..8 {
            for j in 0..4 {
                make_dir_all(&format!("{root}/d{i}/s{j}"));
                write_n(&format!("{root}/d{i}/s{j}/same.dat"), 4096).unwrap();
            }
        }
        let mut o1 = ScanOpts::default();
        o1.threads = 1;
        let mut o8 = ScanOpts::default();
        o8.threads = 8;
        let mut ro = ReportOpts::default();
        ro.paths_only = true;
        ro.apparent = true;
        ro.scan_ms = 0;
        let (mut t1, mut sc1) = scan_at(&root.clone(), o1.clone_opts());
        sc1.scan_all(&mut t1);
        let mut p1 = Vec::new();
        render_paths(&t1, ro, &mut p1);
        let ref_txt = bytes_str(&p1).unwrap();
        let mut ro_top = ro;
        ro_top.top = Some(20);
        let mut s1 = unwrap_sum(scan_summary_str(&root.clone(), o1, ro_top));
        s1.scan_ms = 0;
        let mut ps1 = Vec::new();
        render_paths_summary(&s1, ro_top, &mut ps1);
        let ref_sum = bytes_str(&ps1).unwrap();
        for _r in 0..5 {
            let (mut t8, mut sc8) = scan_at(&root, o8.clone_opts());
            sc8.scan_all(&mut t8);
            let mut p8 = Vec::new();
            render_paths(&t8, ro, &mut p8);
            assert_eq!(bytes_str(&p8).unwrap(), ref_txt);
            let mut s8 = unwrap_sum(scan_summary_str(&root, o8.clone_opts(), ro_top));
            s8.scan_ms = 0;
            let mut ps8 = Vec::new();
            render_paths_summary(&s8, ro_top, &mut ps8);
            assert_eq!(bytes_str(&ps8).unwrap(), ref_sum);
        }
    };
}

#[test]
fn push_bytes_human_promotes_unit_on_rounding_carry_and_clamps_at_tib_tb() {
    assert_eq!(format_bytes_str(1_048_524, false), "1023.9 KiB");
    assert_eq!(format_bytes_str(1_048_525, false), "1.0 MiB");
    assert_eq!(format_bytes_str(1_048_575, false), "1.0 MiB");
    assert_eq!(format_bytes_str(1_073_741_823, false), "1.0 GiB");
    assert_eq!(format_bytes_str(1_099_511_627_775, false), "1.0 TiB");
    assert_eq!(format_bytes_str(1_125_899_906_842_623, false), "1024.0 TiB");
    assert_eq!(format_bytes_str(usize::MAX, false), "16777216.0 TiB");
    assert_eq!(format_bytes_str(999_949, true), "999.9 KB");
    assert_eq!(format_bytes_str(999_950, true), "1.0 MB");
    assert_eq!(format_bytes_str(999_999_999, true), "1.0 GB");
    assert_eq!(format_bytes_str(999_999_999_999, true), "1.0 TB");
    assert_eq!(format_bytes_str(999_999_999_999_999, true), "1000.0 TB");
    assert_eq!(format_bytes_str(usize::MAX, true), "18446744.1 TB");
}

pub(crate) fn mk_test_summary_sink(rep_opts: ReportOpts) -> SummarySink {
    SummarySink {
        rep_opts,
        top_limit: rep_opts.top.unwrap_or(20),
        count_links: false,
        deref: false,
        keep_all_files: false,
        dirs: Vec::new(),
        dir_names: NameSlab::new(),
        top_files: Vec::new(),
        file_names: NameSlab::new(),
        hl_hits: Vec::new(),
        hl_names: NameSlab::new(),
        ext_tab: ExtTable::new(),
        diags: Vec::new(),
        files: 0,
        symlinks: 0,
        dirs_count: 0,
        errors: 0,
        excluded: 0,
        file_rows: 0,
        cur_acc_d: 0,
        cur_acc_a: 0,
        cur_acc_items: 0,
        cur_direct_non_dirs: 0,
        top_rels: TopRelPaths::new(),
    }
}

#[test]
fn summarysink_on_entry_honors_explicit_cur_ord_over_zeroed_rawentry_name_off() {
    let mut ro = ReportOpts::default();
    ro.apparent = true;
    ro.by_ext = true;
    ro.top = Some(20);
    let own = zero_own(1);
    let root_job = root_job("/r", 1, 0);
    let sub0_job = root_job.child(1, 0, b"sub0", 1, 0, false);
    let sub1_job = root_job.child(2, 1, b"sub1", 1, 0, false);
    let hl_entry = RawEntry {
        name_off: 0,
        name_len: 0,
        kind: EntryKind::File,
        exclude: ExcludeKind::None,
        dsize: 4096,
        asize: 8192,
        dev: 7,
        ino: 42,
        nlink: 5,
        mtime: 0,
        read_err: false,
        flags_extra: 0,
        child_ticket: 0,
        errno_code: 0,
    };
    let mut sink = mk_test_summary_sink(ro);
    sink.begin_dir(&root_job, own);
    let _ = sink.on_entry(&root_job, 2, b"late.parent", true, hl_entry);
    let _ = sink.on_entry(&root_job, 0, b"first.zero", true, hl_entry);
    sink.end_dir(&root_job, 2, 1);
    sink.begin_dir(&sub1_job, own);
    let _ = sink.on_entry(&sub1_job, 1, b"second.b", true, hl_entry);
    let _ = sink.on_entry(&sub1_job, 0, b"early.child", true, hl_entry);
    sink.end_dir(&sub1_job, 0, 0);
    sink.begin_dir(&sub0_job, own);
    let _ = sink.on_entry(&sub0_job, 1, b"sub0.a", true, hl_entry);
    sink.end_dir(&sub0_job, 0, 0);
    assert_eq!(sink.hl_hits[0].entry_ord, 2);
    assert_eq!(sink.hl_hits[1].entry_ord, 0);
    assert_eq!(sink.hl_hits[2].entry_ord, 1);
    assert_eq!(sink.hl_hits[3].entry_ord, 0);
    assert_eq!(sink.hl_hits[4].entry_ord, 1);
    let mut names = NameSlab::new();
    let (s0o, s0l) = names.push_str("sub0");
    let (s1o, s1l) = names.push_str("sub1");
    let mut dirs: Vec<SumDir> = vec![
        SumDir {
            parent_ticket: 0,
            entry_ord: 0,
            depth: 0,
            hl_stamp: 0,
            only_child_ticket: 0,
            dsize: 0,
            asize: 0,
            items: 0,
            name_off: NameOff { raw: 0 },
            name_len: 0,
            present: true,
        },
        SumDir {
            parent_ticket: 0,
            entry_ord: 0,
            depth: 1,
            hl_stamp: 0,
            only_child_ticket: 0,
            dsize: 0,
            asize: 0,
            items: 0,
            name_off: s0o,
            name_len: s0l,
            present: true,
        },
        SumDir {
            parent_ticket: 0,
            entry_ord: 1,
            depth: 1,
            hl_stamp: 0,
            only_child_ticket: 0,
            dsize: 0,
            asize: 0,
            items: 0,
            name_off: s1o,
            name_len: s1l,
            present: true,
        },
    ];
    let outs: Vec<SummarySink> = vec![sink];
    let c_late = SumHlCanon {
        has_val: true,
        worker_idx: 0,
        hit_idx: 0,
        parent_ticket: 0,
        entry_ord: 2,
    };
    let c_first = SumHlCanon {
        has_val: true,
        worker_idx: 0,
        hit_idx: 1,
        parent_ticket: 0,
        entry_ord: 0,
    };
    let c_s1_1 = SumHlCanon {
        has_val: true,
        worker_idx: 0,
        hit_idx: 2,
        parent_ticket: 2,
        entry_ord: 1,
    };
    let c_s1_0 = SumHlCanon {
        has_val: true,
        worker_idx: 0,
        hit_idx: 3,
        parent_ticket: 2,
        entry_ord: 0,
    };
    let c_s0_1 = SumHlCanon {
        has_val: true,
        worker_idx: 0,
        hit_idx: 4,
        parent_ticket: 1,
        entry_ord: 1,
    };
    assert!(
        sum_hit_order_less(&dirs, &outs, c_first, c_s0_1)
            && !sum_hit_order_less(&dirs, &outs, c_s0_1, c_first)
    );
    assert!(
        sum_hit_order_less(&dirs, &outs, c_s0_1, c_s1_0)
            && !sum_hit_order_less(&dirs, &outs, c_s1_0, c_s0_1)
    );
    assert!(
        sum_hit_order_less(&dirs, &outs, c_s1_0, c_s1_1)
            && !sum_hit_order_less(&dirs, &outs, c_s1_1, c_s1_0)
    );
    assert!(
        sum_hit_order_less(&dirs, &outs, c_s1_1, c_late)
            && !sum_hit_order_less(&dirs, &outs, c_late, c_s1_1)
    );
    let mut sink2 = mk_test_summary_sink(ro);
    sink2.begin_dir(&root_job, own);
    let _ = sink2.on_entry(&root_job, 2, b"late.parent", true, hl_entry);
    sink2.end_dir(&root_job, 1, 2);
    sink2.begin_dir(&sub1_job, own);
    let _ = sink2.on_entry(&sub1_job, 0, b"early.child", true, hl_entry);
    sink2.end_dir(&sub1_job, 0, 0);
    let outs2: Vec<SummarySink> = vec![sink2];
    let mut top_files: Vec<SumTopFile> = Vec::new();
    let mut hl_dup_files: Vec<SumTopFile> = Vec::new();
    let mut file_names = NameSlab::new();
    let mut merged_exts = ExtTable::new();
    let mut file_rows: usize = 0;
    apply_summary_hardlinks(
        &mut dirs,
        &names,
        &outs2,
        ro,
        20,
        false,
        &mut top_files,
        &mut hl_dup_files,
        &mut file_names,
        &mut merged_exts,
        &mut file_rows,
    );
    assert_eq!(dirs[0].asize, 8192);
    assert!(top_files.len() == 1 && top_files[0].parent_ticket == 2 && top_files[0].entry_ord == 0);
    assert_eq!(
        file_names.get(top_files[0].name_off, top_files[0].name_len),
        "early.child"
    );
    let exts = finalize_ext_table(merged_exts);
    assert!(
        exts.len() == 1 && exts[0].ext == ".child" && exts[0].bytes == 8192 && exts[0].count == 1
    );
}

#[test]
fn linux_multi_slice_stat_farm_credits_earlier_child_dir_hardlink_over_later_parent_link() {
    if !cfg!(target_os = "linux") {
        return;
    }
    {
        let plan = heme_walk::compute_fd_plan_reserved(4, CLI_FD_RESERVE);
        if plan.workers < 2 {
            return;
        }
        let root = fresh_dir("farm-ord-hl").unwrap();
        let _later = Defer(|| remove_all(&root));
        // Size padding from FARM_SLICE_BYTES / FARM_BYTES (~144 B per linux_dirent64) and
        // interleave 32 `d_*` / `c_*.parent` pairs across the directory so creation-order, LIFO,
        // and hashed filesystems all place a `d_*` at `ord >= 1` before a `c_*.parent` in slice
        // `>= 1` within the first chunk.
        let pad = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx".to_string();
        let empty: Vec<u8> = Vec::new();
        let target_bytes = FARM_SLICE_BYTES * 2 + 8192;
        let chunk_cap: usize = if FARM_BYTES > 4096 {
            FARM_BYTES - 4096
        } else {
            FARM_BYTES
        };
        let budget: usize = if target_bytes < chunk_cap {
            target_bytes
        } else {
            chunk_cap
        };
        let stride_raw = (budget / 144) / 32;
        let stride: usize = if stride_raw > 0 { stride_raw } else { 1 };
        write_text(&format!("{root}/lead_{pad}"), &empty);
        for k in 0..32 {
            make_dir_all(&format!("{root}/d_{k}"));
            write_text(&format!("{root}/c_{k}.parent"), &empty);
            for j in 0..stride {
                let idx = k * stride + j;
                write_text(&format!("{root}/p_{idx}_{pad}"), &empty);
            }
        }
        let mut buf = Vec::new();
        let mut cur = os::DirCursor::new();
        let got_chunk = {
            let dir = os::DirFd::open_dir_bytes(root.as_bytes()).unwrap();

            cur.read_chunk(&dir, &mut buf, FARM_BYTES).unwrap()
        };
        assert!(got_chunk);
        let filled = cur.chunk_bytes();
        let mut bounds: Vec<usize> = Vec::new();
        assert!(farm_slices(&buf, filled, plan.workers, &mut bounds));
        if bounds.len() <= 2 {
            return;
        }
        let mut sub_name = String::new();
        let mut sub_ord: u32 = 0;
        let mut par_name = String::new();
        let mut par_ord: u32 = 0;
        let mut rc = os::DirCursor::over(filled, 0);
        let mut ord: u32 = 0;
        while let Some(rd) = rc.next_in_chunk(&buf).unwrap() {
            // The name follows 19 bytes of a Linux record.
            let rec_off = rd.name_off - 19;
            let name = bytes_to_str_lossy(&buf, rd.name_off, rd.name_off + rd.name_len);
            if sub_name.is_empty() && ord >= 1 && name.starts_with("d_") {
                sub_name = name;
                sub_ord = ord;
            } else if rec_off >= bounds[1] && name.starts_with("c_") && name.ends_with(".parent") {
                par_name = name;
                par_ord = ord;
            }
            ord += 1;
        }
        if sub_name.is_empty() || par_name.is_empty() || sub_ord < 1 || sub_ord >= par_ord {
            return;
        }
        let par_path = format!("{root}/{par_name}");
        let child_path = format!("{root}/{sub_name}/inner.child");
        // Write in place rather than via `write_n` / `Fs.write`, which atomically renames a temp
        // file and can move `par_name`'s `getdents64` position (e.g. to `ord = 0` on `tmpfs`).
        {
            let fd = os::Fd(
                std::fs::OpenOptions::new()
                    .write(true)
                    .open(&par_path)
                    .unwrap(),
            );

            let payload = vec![65; 8192];
            sys::Fs::write_all(&fd, &payload[..]).unwrap();
        }
        make_hardlink(&par_path, &child_path).unwrap();
        let mut o1 = ScanOpts::default();
        o1.threads = 1;
        let mut o4 = ScanOpts::default();
        o4.threads = 4;
        let mut ro = ReportOpts::default();
        ro.apparent = true;
        ro.by_ext = true;
        ro.top = Some(20);
        ro.scan_ms = 0;
        let mut s1 = unwrap_sum(scan_summary_str(&root, o1.clone_opts(), ro));
        s1.scan_ms = 0;
        let mut b_s1 = Vec::new();
        render_json_summary(&s1, ro, &mut b_s1);
        let js1 = bytes_str(&b_s1).unwrap();
        let (mut t1, mut sc1) = scan_at(&root, o1);
        sc1.scan_all(&mut t1);
        let mut b_t1 = Vec::new();
        render_json(&t1, ro, &mut b_t1);
        let jt1 = bytes_str(&b_t1).unwrap();
        assert!(s1.root_asize == 8192 && t1.nodes[0].asize == 8192);
        assert_eq!(js1, jt1);
        let mut s4 = unwrap_sum(scan_summary_str(&root, o4.clone_opts(), ro));
        s4.scan_ms = 0;
        let mut b_s4 = Vec::new();
        render_json_summary(&s4, ro, &mut b_s4);
        let js4 = bytes_str(&b_s4).unwrap();
        let (mut t4, mut sc4) = scan_at(&root, o4);
        sc4.scan_all(&mut t4);
        let mut b_t4 = Vec::new();
        render_json(&t4, ro, &mut b_t4);
        let jt4 = bytes_str(&b_t4).unwrap();
        assert!(s4.root_asize == 8192 && t4.nodes[0].asize == 8192);
        assert!(js4 == js1 && jt4 == js1);
        assert!(js4.contains(&format!("\"top_files\":[{{\"path\":\"{child_path}\"")));
        assert!(js4.contains("{\"ext\":\".child\",\"bytes\":8192,\"count\":1}"));
        assert!(js4.contains("{\"ext\":\".parent\",\"bytes\":0,\"count\":31}"));
    };
}

#[test]
fn tie_run_arena_cap_fallback_matches_batched_ordering_across_byte_edges_and_deep_ncdu_imports() {
    let mut t = Tree::new("/r", "r", 1, 0, 0, 0);
    let mut all_ids: Vec<NodeId> = Vec::new();
    let f_flags = pack_flags(EntryKind::File, ExcludeKind::None, 0);
    let d_flags = pack_flags(EntryKind::Dir, ExcludeKind::None, 0);
    // Helper arrays: each (parent, name_bytes, dsize, asize, items, track) inserts a dir node,
    // and each (parent, name, dsize, asize) inserts a tracked file node.
    let dir_specs: Vec<(NodeId, Vec<u8>, usize, usize, usize, bool)> = vec![
        (ROOT_ID, vec![97], 8192, 8192, 3, true),
        (ROOT_ID, vec![98], 8192, 8192, 3, true),
        (ROOT_ID, vec![97, 97], 0, 0, 1, false),
        (ROOT_ID, vec![97, 98], 0, 0, 1, false),
        (ROOT_ID, vec![97, 0], 0, 0, 1, false),
        (ROOT_ID, vec![97, 0, 0], 0, 0, 1, false),
        (ROOT_ID, vec![97, 98, 99, 100, 101, 102], 0, 0, 1, false),
        (
            ROOT_ID,
            vec![97, 98, 99, 100, 101, 102, 103],
            0,
            0,
            1,
            false,
        ),
        (
            ROOT_ID,
            vec![97, 98, 99, 100, 101, 102, 103, 104],
            0,
            0,
            1,
            false,
        ),
        (
            ROOT_ID,
            vec![97, 98, 99, 100, 101, 102, 103, 104, 105],
            0,
            0,
            1,
            false,
        ),
        (
            ROOT_ID,
            vec![97, 98, 99, 100, 101, 102, 103, 104, 0],
            0,
            0,
            1,
            false,
        ),
        (ROOT_ID, vec![127], 0, 0, 1, false),
        (ROOT_ID, vec![128], 0, 0, 1, false),
        (ROOT_ID, vec![255], 0, 0, 1, false),
        (
            ROOT_ID,
            vec![97, 98, 99, 100, 101, 102, 103, 104, 127],
            0,
            0,
            1,
            false,
        ),
        (
            ROOT_ID,
            vec![97, 98, 99, 100, 101, 102, 103, 104, 128],
            0,
            0,
            1,
            false,
        ),
        (
            ROOT_ID,
            vec![97, 98, 99, 100, 101, 102, 103, 104, 255],
            0,
            0,
            1,
            false,
        ),
        (ROOT_ID, vec![112], 0, 0, 1, false),
        (ROOT_ID, vec![100, 117, 112], 0, 0, 2, false),
    ];
    let mut dirs_out: Vec<NodeId> = Vec::new();
    for i in 0..dir_specs.len() {
        let (no, nl) = t.names.push_bytes(&dir_specs[i].1[..]);
        let id = NodeId {
            raw: t.nodes.len() as u32,
        };
        let di = t.dirs.len() as u32;
        t.nodes.push(Node {
            dsize: dir_specs[i].2,
            asize: dir_specs[i].3,
            parent: dir_specs[i].0,
            aux: di,
            name_off: no,
            name_len: nl,
            flags: d_flags,
        });
        t.dirs.push(DirMeta {
            node: id,
            child_start: 0,
            child_len: 0,
            hl_stamp: 0,
            items: dir_specs[i].4,
            mtime: 0,
            own_dsize: dir_specs[i].2,
            own_asize: dir_specs[i].3,
            dev_idx: 0,
            scan_state: SCAN_DONE,
            ino: 0,
        });
        if dir_specs[i].5 {
            all_ids.push(id);
        }
        dirs_out.push(id);
    }
    let da = dirs_out[0];
    let db = dirs_out[1];
    let sub_specs: Vec<(NodeId, String, usize, bool)> = vec![
        (da, "a".to_string(), 0, false),
        (da, "b".to_string(), 0, false),
        (dirs_out[4], "a".to_string(), 0, false),
        (dirs_out[6], "a".to_string(), 0, false),
        (dirs_out[8], "0".to_string(), 0, false),
        (dirs_out[8], "a".to_string(), 0, false),
        (dirs_out[8], "b".to_string(), 0, false),
        (dirs_out[17], "x".to_string(), 4096, true),
    ];
    let mut sub_ids: Vec<NodeId> = Vec::new();
    for i in 0..sub_specs.len() {
        let (no, nl) = t.names.push_str(&sub_specs[i].1);
        let id = NodeId {
            raw: t.nodes.len() as u32,
        };
        let di = t.dirs.len() as u32;
        t.nodes.push(Node {
            dsize: sub_specs[i].2,
            asize: sub_specs[i].2,
            parent: sub_specs[i].0,
            aux: di,
            name_off: no,
            name_len: nl,
            flags: d_flags,
        });
        t.dirs.push(DirMeta {
            node: id,
            child_start: 0,
            child_len: 0,
            hl_stamp: 0,
            items: 1,
            mtime: 0,
            own_dsize: sub_specs[i].2,
            own_asize: sub_specs[i].2,
            dev_idx: 0,
            scan_state: SCAN_DONE,
            ino: 0,
        });
        if sub_specs[i].3 {
            all_ids.push(id);
        }
        sub_ids.push(id);
    }
    let mut deep = ROOT_ID;
    for _i in 0..70 {
        let (no, nl) = t.names.push_str("d");
        let id = NodeId {
            raw: t.nodes.len() as u32,
        };
        let di = t.dirs.len() as u32;
        t.nodes.push(Node {
            dsize: 0,
            asize: 0,
            parent: deep,
            aux: di,
            name_off: no,
            name_len: nl,
            flags: d_flags,
        });
        t.dirs.push(DirMeta {
            node: id,
            child_start: 0,
            child_len: 0,
            hl_stamp: 0,
            items: 2,
            mtime: 0,
            own_dsize: 0,
            own_asize: 0,
            dev_idx: 0,
            scan_state: SCAN_DONE,
            ino: 0,
        });
        deep = id;
    }
    let tail_names: [String; 6] = [
        "z1".to_string(),
        "z0".to_string(),
        "d3".to_string(),
        "d1".to_string(),
        "d2".to_string(),
        "d0".to_string(),
    ];
    let mut tail_ids: Vec<NodeId> = Vec::new();
    for i in 0..6 {
        let par = if i < 2 { deep } else { ROOT_ID };
        let (no, nl) = t.names.push_str(&tail_names[i]);
        let id = NodeId {
            raw: t.nodes.len() as u32,
        };
        let di = t.dirs.len() as u32;
        t.nodes.push(Node {
            dsize: 0,
            asize: 0,
            parent: par,
            aux: di,
            name_off: no,
            name_len: nl,
            flags: d_flags,
        });
        t.dirs.push(DirMeta {
            node: id,
            child_start: 0,
            child_len: 0,
            hl_stamp: 0,
            items: 1,
            mtime: 0,
            own_dsize: 0,
            own_asize: 0,
            dev_idx: 0,
            scan_state: SCAN_DONE,
            ino: 0,
        });
        tail_ids.push(id);
    }
    // Equal-size, equal-basename "x" files (including duplicate "dup/x" for NodeId.raw tie-break),
    // followed by run == 2 ("y"), run == 1 ("z"), and >8-byte basename run == 4 ("longname_1234").
    let mut file_specs: Vec<(NodeId, String, usize, usize)> = vec![
        (ROOT_ID, "x".to_string(), 4096, 4096),
        (dirs_out[18], "x".to_string(), 4096, 4096),
        (tail_ids[0], "x".to_string(), 4096, 4096),
        (tail_ids[1], "x".to_string(), 4096, 4096),
        (db, "y".to_string(), 4096, 2048),
        (da, "y".to_string(), 4096, 2048),
        (da, "z".to_string(), 4096, 1024),
        (tail_ids[2], "longname_1234".to_string(), 1024, 1024),
        (tail_ids[3], "longname_1234".to_string(), 1024, 1024),
        (tail_ids[4], "longname_1234".to_string(), 1024, 1024),
        (tail_ids[5], "longname_1234".to_string(), 1024, 1024),
    ];
    for i in 0..dirs_out.len() {
        file_specs.push((dirs_out[i], "x".to_string(), 4096, 4096));
    }
    for i in 0..sub_ids.len() {
        file_specs.push((sub_ids[i], "x".to_string(), 4096, 4096));
    }
    for i in 0..file_specs.len() {
        let (no, nl) = t.names.push_str(&file_specs[i].1);
        let id = NodeId {
            raw: t.nodes.len() as u32,
        };
        t.nodes.push(Node {
            dsize: file_specs[i].2,
            asize: file_specs[i].3,
            parent: file_specs[i].0,
            aux: 0,
            name_off: no,
            name_len: nl,
            flags: f_flags,
        });
        all_ids.push(id);
    }
    let m = all_ids.len();
    let mut scrambled = Vec::with_capacity(m);
    let mut idx = m;
    while idx > 0 {
        idx -= 1;
        scrambled.push(all_ids[idx]);
    }
    let caps: [usize; 7] = [0, 1, 8, 16, 64, 256, TIE_ARENA_CAP];
    let modes: [(bool, SortKey); 3] = [
        (false, SortKey::Size),
        (true, SortKey::Size),
        (false, SortKey::Count),
    ];
    let mut pa = Vec::new();
    let mut pb = Vec::new();
    for mi in 0..3 {
        let (app, sk) = modes[mi];
        let mut expected = scrambled.clone();
        sort_path_ids_ordered_capped(&t, &mut expected, app, sk, usize::MAX);
        for i in 1..m {
            let a = expected[i - 1];
            let b = expected[i];
            let pri_a: usize = if matches!(sk, SortKey::Count) {
                t.items_of(a)
            } else {
                t.bytes_of(a, app)
            };
            let pri_b: usize = if matches!(sk, SortKey::Count) {
                t.items_of(b)
            } else {
                t.bytes_of(b, app)
            };
            let mut ord = pri_b.cmp(&pri_a);
            if matches!(ord, Ordering::Equal) {
                let na = t.nodes[a.raw as usize];
                let nb = t.nodes[b.raw as usize];
                ord = t
                    .names
                    .cmp_at(na.name_off, na.name_len, nb.name_off, nb.name_len);
            }
            if matches!(ord, Ordering::Equal) {
                pa.clear();
                pb.clear();
                t.push_path_into(a, &mut pa);
                t.push_path_into(b, &mut pb);
                ord = cmp_byte_slices(&pa[..], &pb[..]);
            }
            if matches!(ord, Ordering::Equal) {
                ord = a.raw.cmp(&b.raw);
            }
            assert!(matches!(ord, Ordering::Less));
        }
        for ci in 0..7 {
            let mut got = scrambled.clone();
            sort_path_ids_ordered_capped(&t, &mut got, app, sk, caps[ci]);
            assert_eq!(got.len(), m);
            for i in 0..m {
                assert_eq!(got[i], expected[i]);
            }
        }
    }
    // Deep ncdu import whose single "x" tie run (~4.4 MiB) exceeds TIE_ARENA_CAP (4 MiB).
    let mut seg = Vec::with_capacity(220);
    for _i in 0..220 {
        seg.push(b'a');
    }
    let seg_s = bytes_str(&seg).unwrap();
    let depth: usize = 100;
    let count: usize = 200;
    let mut json = Vec::with_capacity(depth * 240 + count * 64 + 256);
    json.extend_from_slice(b"[1,0,{},[{\"name\":\"/\"},");
    for _i in 0..depth {
        json.extend_from_slice(b"[{\"name\":\"");
        json.extend_from_slice(seg_s.as_bytes());
        json.extend_from_slice(b"\"},");
    }
    for i in 0..count {
        if i > 0 {
            json.push(b',');
        }
        let k = (i * 73) % count;
        let d0 = (48 + (k / 100)) as u8;
        let d1 = (48 + ((k / 10) % 10)) as u8;
        let d2 = (48 + (k % 10)) as u8;
        json.extend_from_slice(b"[{\"name\":\"c");
        json.push(d0);
        json.push(d1);
        json.push(d2);
        json.extend_from_slice(b"\"},{\"name\":\"x\",\"asize\":4096,\"dsize\":4096}]");
    }
    for _i in 0..depth {
        json.push(b']');
    }
    json.extend_from_slice(b"]]");
    let dt = import_ncdu(&json[..]).unwrap();
    let mut ro1 = ReportOpts::default();
    ro1.paths_only = true;
    ro1.nul_delim = true;
    ro1.top = Some(1);
    let top1 = collect_path_ids(&dt, ro1, ro1.top);
    assert!(top1.len() == 1 && dt.name_of(top1[0]) == seg_s);
    let mut ro_tie = ReportOpts::default();
    ro_tie.paths_only = true;
    ro_tie.min_bytes = 4096;
    ro_tie.max_bytes = Some(4096);
    let got_tie = collect_path_ids(&dt, ro_tie, None);
    assert_eq!(got_tie.len(), count * 2);
    let mut label = Vec::with_capacity(4);
    for i in 0..count {
        label.clear();
        label.push(b'c');
        label.push((48 + (i / 100)) as u8);
        label.push((48 + ((i / 10) % 10)) as u8);
        label.push((48 + (i % 10)) as u8);
        let want = bytes_str(&label).unwrap();
        assert_eq!(dt.name_of(got_tie[i]), want);
        assert_eq!(
            dt.name_of(dt.nodes[got_tie[count + i].raw as usize].parent),
            want
        );
    }
}

#[test]
fn b75_h_p_s_inodes_and_time_match_gnu_du_semantics() {
    capture::with(|s| s.zone = Some(0));
    {
        let root = fresh_dir_hard("b75-du").unwrap();
        let _later = Defer(|| remove_all(&root));
        let real = join_host_path(&root, "real");
        let sub = join_host_path(&real, "sub");
        let sub2 = join_host_path(&real, "sub2");
        let other = join_host_path(&root, "other");
        make_dir_all(&sub);
        make_dir_all(&sub2);
        make_dir_all(&other);
        let fa = join_host_path(&real, "a.txt");
        let fb = join_host_path(&sub, "b.txt");
        let fb_hl = join_host_path(&sub2, "b_hard.txt");
        let fc = join_host_path(&other, "c.txt");
        write_n(&fa, 5).unwrap();
        write_n(&fb, 10).unwrap();
        run_cmd_ok("ln", &[&fb, &fb_hl]).unwrap();
        write_n(&fc, 9).unwrap();
        let inner_link = join_host_path(&real, "inner_link");
        let file_link = join_host_path(&root, "file_link");
        let root_link = join_host_path(&root, "root_link");
        let fa_link = join_host_path(&root, "fa_link");
        run_cmd_ok("ln", &["-s", &other, &inner_link]).unwrap();
        run_cmd_ok("ln", &["-s", &fc, &file_link]).unwrap();
        run_cmd_ok("ln", &["-s", &real, &root_link]).unwrap();
        run_cmd_ok("ln", &["-s", &fa, &fa_link]).unwrap();
        // Pin deterministic mtimes: b.txt (2025-07-04 08:09 UTC), a.txt (2024-03-15 10:20 UTC),
        // inner_link (2023-06-01 01:02 UTC), sub (2023-01-02 03:04 UTC), sub2/real (2022-05-06 07:08 UTC).
        run_cmd_ok("touch", &["-d", "2024-03-15T10:20:30Z", &fa]).unwrap();
        run_cmd_ok("touch", &["-d", "2025-07-04T08:09:00Z", &fb]).unwrap();
        run_cmd_ok("touch", &["-h", "-d", "2023-06-01T01:02:00Z", &inner_link]).unwrap();
        run_cmd_ok("touch", &["-d", "2023-01-02T03:04:05Z", &sub]).unwrap();
        run_cmd_ok("touch", &["-d", "2022-05-06T07:08:09Z", &sub2]).unwrap();
        run_cmd_ok("touch", &["-d", "2022-05-06T07:08:09Z", &real]).unwrap();
        // `-H` follows command-line file symlink and dir symlink, but NOT inner `inner_link -> other`.
        capture::clear_stdout();
        assert_eq!(run_words(&["-Hb", &file_link]).unwrap(), 0);
        assert_eq!(capture::stdout_text(), format!("9\t{file_link}\n"));
        capture::clear_stdout();
        assert_eq!(run_words(&["-Lb", "-P", &file_link]).unwrap(), 0);
        let p_out = capture::stdout_text();
        assert!(!p_out.starts_with("9\t"));
        capture::clear_stdout();
        assert_eq!(run_words(&["-Hsb", &root_link]).unwrap(), 0);
        let h_dir_out = capture::stdout_text();
        capture::clear_stdout();
        assert_eq!(run_words(&["-sb", &real]).unwrap(), 0);
        let real_out = capture::stdout_text();
        let h_tab = find_byte(h_dir_out.as_bytes(), 0, h_dir_out.len(), 9);
        let r_tab = find_byte(real_out.as_bytes(), 0, real_out.len(), 9);
        let h_sz = if h_tab < h_dir_out.len() {
            h_dir_out[..h_tab].to_string()
        } else {
            String::new()
        };
        let r_sz = if r_tab < real_out.len() {
            real_out[..r_tab].to_string()
        } else {
            String::new()
        };
        assert!(h_sz == r_sz && h_sz != "0");
        // Multi-operand `-H` dedups both `link real` and `real link`, plus `real fa_link`.
        capture::clear_stdout();
        assert_eq!(run_words(&["-Hsb", &root_link, &real]).unwrap(), 0);
        let hl1 = capture::stdout_text();
        assert!(hl1.contains(&root_link) && !hl1.contains(&real));
        capture::clear_stdout();
        assert_eq!(run_words(&["-Hsb", &real, &root_link]).unwrap(), 0);
        let hl2 = capture::stdout_text();
        assert!(hl2.contains(&real) && !hl2.contains(&root_link));
        capture::clear_stdout();
        assert_eq!(run_words(&["-Hsb", &real, &fa_link]).unwrap(), 0);
        let hl3 = capture::stdout_text();
        assert!(hl3.contains(&real) && !hl3.contains(&fa_link));
        // With `-l`, both operands remain counted.
        capture::clear_stdout();
        assert_eq!(run_words(&["-Hlsb", &real, &root_link]).unwrap(), 0);
        let hl4 = capture::stdout_text();
        assert!(hl4.contains(&real) && hl4.contains(&root_link));
        // `-S`: `real` counts only `a.txt` (5) + `inner_link` target-path length, excluding `sub` and `sub2` (10).
        // `total` under `-S -s -c` still reports the full subtree total (`real` + `sub` + `sub2`).
        capture::clear_stdout();
        assert_eq!(run_words(&["-Sbsc", &real]).unwrap(), 0);
        let s_out = capture::stdout_text();
        let expected_real_sep = 5 + other.len();
        assert_eq!(
            s_out,
            format!("{expected_real_sep}\t{real}\n{r_sz}\ttotal\n")
        );
        // `--inodes`: real + a.txt + inner_link + sub + sub2 + (one of b.txt / b_hard.txt) = 6; `-l` = 7.
        capture::clear_stdout();
        assert_eq!(run_words(&["--inodes", "-s", &real]).unwrap(), 0);
        assert_eq!(capture::stdout_text(), format!("6\t{real}\n"));
        capture::clear_stdout();
        assert_eq!(run_words(&["--inodes", "-s", "-l", &real]).unwrap(), 0);
        assert_eq!(capture::stdout_text(), format!("7\t{real}\n"));
        // `--inodes -S -s`: real + a.txt + inner_link = 3; `-c` total is still 6.
        capture::clear_stdout();
        assert_eq!(
            run_words(&["--inodes", "-S", "-s", "-c", &real]).unwrap(),
            0
        );
        assert_eq!(capture::stdout_text(), format!("3\t{real}\n6\ttotal\n"));
        // `--inodes` prints raw counts even with `-k`/`-B10` and honors `-h` / `-t`.
        capture::clear_stdout();
        assert_eq!(run_words(&["--inodes", "-s", "-B10", &real]).unwrap(), 0);
        assert_eq!(capture::stdout_text(), format!("6\t{real}\n"));
        capture::clear_stdout();
        assert_eq!(run_words(&["--inodes", "-s", "-h", &real]).unwrap(), 0);
        assert_eq!(capture::stdout_text(), format!("6\t{real}\n"));
        capture::clear_stdout();
        assert_eq!(run_words(&["--inodes", "-s", "-t", "7", &real]).unwrap(), 0);
        assert_eq!(capture::stdout_text(), "");
        // `--inodes` on single file root.
        capture::clear_stdout();
        assert_eq!(run_words(&["--inodes", &fa]).unwrap(), 0);
        assert_eq!(capture::stdout_text(), format!("1\t{fa}\n"));
        // `--time`: full subtree max mtime is `b.txt` (hardlinked! `2025-07-04 08:09`).
        // With `-S -s -c`, `real` drops back to `a.txt` (`2024-03-15 10:20`), while `total` stays `2025-07-04 08:09`.
        capture::clear_stdout();
        assert_eq!(run_words(&["--time", "-s", "-b", &real]).unwrap(), 0);
        assert_eq!(
            capture::stdout_text(),
            format!("{r_sz}\t2025-07-04 08:09\t{real}\n")
        );
        capture::clear_stdout();
        assert_eq!(
            run_words(&["--time", "-S", "-s", "-c", "-b", &real]).unwrap(),
            0
        );
        assert_eq!(
            capture::stdout_text(),
            format!(
                "{expected_real_sep}\t2024-03-15 10:20\t{real}\n{r_sz}\t2025-07-04 08:09\ttotal\n"
            )
        );
        // `--time` on single file root and combined with `--inodes`.
        capture::clear_stdout();
        assert_eq!(run_words(&["--inodes", "--time", &fa]).unwrap(), 0);
        assert_eq!(
            capture::stdout_text(),
            format!("1\t2024-03-15 10:20\t{fa}\n")
        );
        // Non-UTC local timezone via `Clock.zone_offset` (-05:00): `2024-03-15 10:20 UTC` -> `2024-03-15 05:20`.
        {
            capture::with(|s| s.zone = Some(-18_000));
            let mut tb = Vec::new();
            push_du_time(&mut tb, 1710498030);
            assert_eq!(bytes_str(&tb).unwrap(), "2024-03-15 05:20");
        };
        capture::with(|s| s.zone = Some(0));
        // `-H d d/link` and `-H d d/flink`: scanning `d` records only the symlink's own inode, so
        // passing the symlink as a later operand must follow it to the external target.
        let inner_flink = join_host_path(&real, "inner_flink");
        let inner_broken = join_host_path(&real, "inner_broken");
        run_cmd_ok("ln", &["-s", &fc, &inner_flink]).unwrap();
        run_cmd_ok(
            "ln",
            &[
                "-s",
                &join_host_path(&root, "does-not-exist"),
                &inner_broken,
            ],
        )
        .unwrap();
        capture::clear_stdout();
        assert_eq!(run_words(&["-Hsb", &real, &inner_link]).unwrap(), 0);
        let hd_link = capture::stdout_text();
        assert!(
            hd_link.contains(&format!("\t{real}\n"))
                && hd_link.contains(&format!("9\t{inner_link}\n"))
        );
        capture::clear_stdout();
        assert_eq!(run_words(&["-Hsb", &real, &inner_flink]).unwrap(), 0);
        let hd_flink = capture::stdout_text();
        assert!(
            hd_flink.contains(&format!("\t{real}\n"))
                && hd_flink.contains(&format!("9\t{inner_flink}\n"))
        );
        // `-H d d/broken`: broken symlink's own inode was recorded inside `d`, so it must still
        // emit an error diagnostic and exit 1 instead of being silently skipped.
        capture::clear_stdout();
        capture::clear_stderr();
        assert_eq!(run_words(&["-Hsb", &real, &inner_broken]).unwrap(), 1);
        assert!(capture::stderr_text().contains(&inner_broken));
        // `-H file_link real` dedups `fc` against `other` when reversed too, and `-H olink outside`
        // keeps the first operand.
        capture::clear_stdout();
        assert_eq!(run_words(&["-Hsb", &file_link, &fc]).unwrap(), 0);
        assert_eq!(capture::stdout_text(), format!("9\t{file_link}\n"));
        capture::clear_stdout();
        assert_eq!(run_words(&["-Hsb", &fc, &file_link]).unwrap(), 0);
        assert_eq!(capture::stdout_text(), format!("9\t{fc}\n"));
        // Trailing slash on a file (or symlink to file) under `-H` / `-L` preserves ENOTDIR.
        let trail_file = format!("{fc}/");
        let trail_link = format!("{file_link}/");
        assert_eq!(
            (match run_words(&["-Hs", &trail_file]) {
                Ok(v) => v,
                Err(Failure::Io(sys::IoError { .. })) => 1,
                Err(_) => 2,
            }),
            1
        );
        assert_eq!(
            (match run_words(&["-Hs", &trail_link]) {
                Ok(v) => v,
                Err(Failure::Io(sys::IoError { .. })) => 1,
                Err(_) => 2,
            }),
            1
        );
        assert_eq!(
            (match run_words(&["-Ls", &trail_link]) {
                Ok(v) => v,
                Err(Failure::Io(sys::IoError { .. })) => 1,
                Err(_) => 2,
            }),
            1
        );
    };
}

#[test]
fn b75_push_du_time_handles_i64_min_and_i64_max_without_overflow() {
    capture::with(|s| s.zone = Some(0));
    {
        let mut lo = Vec::new();
        push_du_time(&mut lo, i64::MIN);
        let lo_s = bytes_str(&lo).unwrap();
        // `i64::rem_floor(i64.MIN, 86400) == 30592` -> `08:29:52`.
        assert!(lo_s.starts_with("-") && lo_s.ends_with(" 08:29"));
        let mut hi = Vec::new();
        push_du_time(&mut hi, i64::MAX);
        let hi_s = bytes_str(&hi).unwrap();
        // `i64::rem_floor(i64.MAX, 86400) == 55807` -> `15:30:07`.
        assert!(hi_s.ends_with(" 15:30"));
    };
}
