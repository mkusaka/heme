//! ncdu export/import, raw-byte name fidelity, and streaming listing tests for `bdu`.
use super::*;

fn read_ncdu_source(path: &str) -> Result<Vec<u8>, Failure> {
    read_ncdu_source_os(&path.into())
}
fn export_ncdu_to(tree: &Tree, timestamp: i64, path: &str) -> Result<(), sys::IoError> {
    export_ncdu_to_os(tree, timestamp, &path.into())
}

#[test]
fn ncdu_export_import_round_trips_quotes_backslashes_and_firmlink_exclude_label() {
    let mut t = Tree::new("/esc", "/esc", 7, 4096, 4096, 1700000000);
    let mut nb = Vec::new();
    let mut es: Vec<RawEntry> = Vec::new();
    es.push(mk_entry(
        &mut nb,
        "a\"b\\c.txt",
        EntryKind::File,
        4096,
        42,
        7,
        55,
        1,
    ));
    let mut frm = mk_entry(&mut nb, "DataFirm", EntryKind::Dir, 0, 0, 8, 99, 2);
    frm.exclude = ExcludeKind::Firmlink;
    es.push(frm);
    let _ = apply_span_dirs(&mut t, zero_own(7), &es, &nb, ROOT_ID);
    let mut buf = Vec::new();
    export_ncdu_mem(&t, 1700000000, &mut buf);
    assert!(
        bytes_str(&buf)
            .unwrap()
            .contains("\"excluded\":\"frmlink\"")
    );
    let imp = import_ncdu(&buf[..]).unwrap();
    assert_eq!(imp.name_of(imp.children[0]), "a\"b\\c.txt");
    assert!(matches!(
        imp.nodes[imp.children[1].raw as usize].flags.exclude(),
        ExcludeKind::Firmlink
    ));
    assert_eq!(imp.nodes[0].asize, 4138);
}

#[test]
fn streaming_export_ncdu_to_matches_in_memory_export_ncdu_byte_for_byte() {
    {
        let dir = fresh_dir("stream-exp").unwrap();
        let _later = Defer(|| remove_all(&dir));
        let mut t = Tree::new("/st", "/st", 3, 4096, 4096, 1700000000);
        let mut nb = Vec::new();
        let mut es: Vec<RawEntry> = Vec::new();
        for i in 0..1500 {
            es.push(mk_entry(
                &mut nb,
                &format!("entry_number_{i}_with_padding_name.blood"),
                EntryKind::File,
                4096,
                i * 17,
                3,
                i + 10,
                1,
            ));
        }
        let _ = apply_span_dirs(&mut t, zero_own(3), &es, &nb, ROOT_ID);
        let mut mem_out = Vec::new();
        export_ncdu_mem(&t, 1700000000, &mut mem_out);
        assert!(mem_out.len() > STDOUT_BUFFER_BYTES);
        let out_path = format!("{dir}/out.json");
        export_ncdu_to(&t, 1700000000, &out_path).unwrap();
        let file_out = std::fs::read(&out_path).unwrap();
        assert_eq!(file_out.len(), mem_out.len());
        for i in 0..mem_out.len() {
            assert_eq!(file_out[i], mem_out[i]);
        }
    };
}

#[test]
fn p1_1_p2_8_ncdu_import_o_n_linear_rollup_depth_cap_4096_strict_validation_excluded_subtrees_single_file_read_error_and_symlink_roundtrip()
 {
    // 1. Deep 2000-level nested ncdu imports accurately in linear time (no O(D^2) blowup).
    let d_ok: usize = 2000;
    let mut deep_ok = Vec::with_capacity(d_ok * 16 + 64);
    deep_ok.extend_from_slice(b"[1,0,{},");
    for _i in 0..d_ok {
        deep_ok.extend_from_slice(b"[{\"name\":\"d\",\"dsize\":4096},");
    }
    deep_ok.extend_from_slice(b"{\"name\":\"f\",\"asize\":7,\"dsize\":8192}");
    for _i in 0..d_ok {
        deep_ok.push(b']');
    }
    deep_ok.push(b']');
    let t0 = now_ns();
    let dt = import_ncdu(&deep_ok[..]).unwrap();
    assert!(((now_ns() - t0) / 1_000_000) < 1000);
    assert!(dt.dir_count == d_ok && dt.file_count == 1);
    assert!(dt.nodes[0].asize == 7 && dt.nodes[0].dsize == d_ok * 4096 + 8192);
    // 2. Nesting > 4096 fails cleanly with NcduError.
    let d_bad: usize = 4097;
    let mut deep_bad = Vec::with_capacity(d_bad * 14 + 64);
    deep_bad.extend_from_slice(b"[1,0,{},");
    for _i in 0..d_bad {
        deep_bad.extend_from_slice(b"[{\"name\":\"d\"},");
    }
    deep_bad.extend_from_slice(b"{\"name\":\"f\"}");
    for _i in 0..d_bad {
        deep_bad.push(b']');
    }
    deep_bad.push(b']');
    let cap_res = import_ncdu(&deep_bad[..]);
    match cap_res {
        Err(error) => {
            assert!(error.msg.contains("4096"));
        }
        Ok(_) => {
            unreachable!();
        }
    }
    // 3. Reject negative minor/asize/dsize/ino/nlink/dev, non-object metadata, empty/missing/NUL names.
    let bad_inputs: [String; 11] = [
        "[1,-1,{},[{\"name\":\"/\"}]]".to_string(),
        "[1,0,[],[{\"name\":\"/\"}]]".to_string(),
        "[1,0,{},[{\"name\":\"/\"},{\"name\":\"a\",\"asize\":-1}]]".to_string(),
        "[1,0,{},[{\"name\":\"/\"},{\"name\":\"a\",\"dsize\":-4096}]]".to_string(),
        "[1,0,{},[{\"name\":\"/\"},{\"name\":\"a\",\"ino\":-1}]]".to_string(),
        "[1,0,{},[{\"name\":\"/\"},{\"name\":\"a\",\"nlink\":-2}]]".to_string(),
        "[1,0,{},[{\"name\":\"/\"},{\"name\":\"a\",\"dev\":-3}]]".to_string(),
        "[1,0,{},[{\"name\":\"\"}]]".to_string(),
        "[1,0,{},[{}]]".to_string(),
        "[1,0,{},[{\"name\":\"/\"},{\"name\":\"\"}]]".to_string(),
        "[1,0,{},[{\"name\":\"/\"},{\"name\":\"a\\u0000b.txt\",\"asize\":1}]]".to_string(),
    ];
    for i in 0..11 {
        let mut b = Vec::new();
        b.extend_from_slice(bad_inputs[i].as_bytes());
        assert!(import_ncdu(&b[..]).is_err());
    }
    // 4. Negative mtime IS allowed.
    let mut neg_mt = Vec::new();
    neg_mt.extend_from_slice(b"[1,0,{},[{\"name\":\"/\",\"mtime\":-86400},{\"name\":\"old\",\"asize\":10,\"dsize\":4096,\"mtime\":-1}]]");
    let nmt = import_ncdu(&neg_mt[..]).unwrap();
    assert!(nmt.file_count == 1 && nmt.nodes[0].asize == 10);
    // 5. Children inside an "excluded" dir do NOT contribute to totals, counts, or top_files.
    let mut exb = Vec::new();
    exb.extend_from_slice(b"[1,0,{},[{\"name\":\"/\"},[{\"name\":\"ex\",\"excluded\":\"pattern\",\"asize\":500,\"dsize\":4096},{\"name\":\"secret\",\"asize\":99999,\"dsize\":99999},[{\"name\":\"sub\"},{\"name\":\"deep\",\"asize\":88888,\"dsize\":88888}]]]]");
    let ext = import_ncdu(&exb[..]).unwrap();
    assert!(ext.nodes[0].dsize == 0 && ext.nodes[0].asize == 0);
    assert!(ext.file_count == 0 && ext.dir_count == 1 && ext.excluded_count == 1);
    assert_eq!(
        collect_top_rows(&ext, ReportOpts::default(), RowFilter::All, None).len(),
        0
    );
    // 6. Single-file root with read_error:true sets error_count = 1.
    let mut sfr = Vec::new();
    sfr.extend_from_slice(
        b"[1,0,{},{\"name\":\"/locked.bin\",\"asize\":0,\"dsize\":0,\"read_error\":true}]",
    );
    let sft = import_ncdu(&sfr[..]).unwrap();
    assert!(sft.error_count == 1 && sft.file_count == 1 && sft.dir_count == 0);
    // 7. Symlink roundtrip via "symlink":true AND ncdu -e "mode" (0o120777 = 41471), while plain notreg stays Other.
    let mut syb = Vec::new();
    syb.extend_from_slice(b"[1,0,{},[{\"name\":\"/\"},{\"name\":\"l1\",\"asize\":5,\"notreg\":true,\"symlink\":true},{\"name\":\"l2\",\"asize\":6,\"notreg\":true,\"mode\":41471},{\"name\":\"fifo\",\"notreg\":true}]]");
    let syt = import_ncdu(&syb[..]).unwrap();
    assert!(syt.symlink_count == 2 && syt.file_count == 0);
    let mut reexp = Vec::new();
    export_ncdu_mem(&syt, 1700000000, &mut reexp);
    let syt2 = import_ncdu(&reexp[..]).unwrap();
    assert!(syt2.symlink_count == 2 && syt2.file_count == 0);
}

#[test]
fn single_file_ncdu_export_is_a_v1_directory_array_and_round_trips_fail_first() {
    let mut src = Vec::new();
    src.extend_from_slice(
        b"[1,0,{},{\"name\":\"/tmp/bdu-solo/solo.bin\",\"asize\":5000,\"dsize\":4096}]",
    );
    let ft = import_ncdu(&src[..]).unwrap();
    assert!(!ft.is_dir(ROOT_ID));
    let mut buf = Vec::new();
    export_ncdu_mem(&ft, 1700000000, &mut buf);
    let txt = bytes_str(&buf).unwrap();
    assert!(txt.contains("},[{\"name\":\"/tmp/bdu-solo\"},{\"name\":\"solo.bin\""));
    assert!(txt.contains("\"asize\":5000") && txt.contains("\"dsize\":4096"));
    let imp = import_ncdu(&buf[..]).unwrap();
    assert!(imp.is_dir(ROOT_ID) && imp.dir_count == 1 && imp.file_count == 1);
    assert!(imp.nodes[0].asize == 5000 && imp.nodes[0].dsize == 4096);
    assert!(find_child(&imp, ROOT_ID, "solo.bin").is_some());
}

#[test]
fn issue_259_ncdu_import_reads_non_utf_8_names_as_bytes_json_stays_utf_8_paths_only_keeps_them_exact()
 {
    let mut b = Vec::with_capacity(160);
    b.extend_from_slice(b"[1,0,{},[{\"name\":\"r\"},{\"name\":\"bad");
    b.push(0xFF);
    b.extend_from_slice(b"name.txt\",\"asize\":10,\"dsize\":10},{\"name\":\"c");
    b.push(0x80);
    b.extend_from_slice(b"tl\",\"asize\":20,\"dsize\":20}]]");
    let t = import_ncdu(&b[..]).unwrap();
    assert!(t.file_count == 2 && t.dir_count == 1);
    let cid = t.children[0];
    // Raw bytes are kept in the name slab; the `str` rendering is lossy, never invalid.
    let no = t.nodes[cid.raw as usize].name_off.raw as usize;
    assert!(t.nodes[cid.raw as usize].name_len as usize > 4);
    assert_eq!(t.names.bytes[no + 3], 0xFF);
    assert!(
        t.name_of(cid).contains("bad") && std::str::from_utf8(t.name_of(cid).as_bytes()).is_ok()
    );
    // `--paths-only` writes the exact bytes the export named, with no trap: the replacement
    // characters a display layer uses would lose the name here.
    let mut ro = ReportOpts::default();
    ro.paths_only = true;
    ro.top = Some(10);
    let mut p = Vec::new();
    render_paths(&t, ro, &mut p);
    let praw = &p[..];
    let saw_ff = 'scan: {
        for i in 0..praw.len() {
            if praw[i] == 0xFF {
                break 'scan true;
            }
        }
        false
    };
    let saw_80 = 'scan2: {
        for i in 0..praw.len() {
            if praw[i] == 0x80 {
                break 'scan2 true;
            }
        }
        false
    };
    assert!(saw_ff && saw_80 && praw[praw.len() - 1] == 10);
    // `--json` is always valid UTF-8: a `0xFF` name renders as U+FFFD instead of emitting the
    // byte, and the document still parses as one JSON value.
    let mut j = Vec::new();
    render_json(&t, ReportOpts::default(), &mut j);
    assert!(std::str::from_utf8(&j[..]).is_ok());
    let jtxt = bytes_str(&j).unwrap();
    assert!(jtxt.contains("\"bad") && jtxt.contains("name.txt"));
    let mut jat: usize = 0;
    json::skip_value(&j[..], &mut jat).unwrap();
    assert!(jat == j.len() - 1 && j[j.len() - 1] == 10);
    let mut h = Vec::new();
    render_human(&t, ReportOpts::default(), &mut h);
    assert!(bytes_str(&h).unwrap().contains("bad"));
    // The root name is a `str` too: a non-UTF-8 root must not mint one. Display replaces the
    // byte, `--paths-only` still prints it, and `--json`'s `"root"` stays valid UTF-8.
    let mut rb = Vec::with_capacity(96);
    rb.extend_from_slice(b"[1,0,{},[{\"name\":\"r");
    rb.push(0xFF);
    rb.extend_from_slice(b"oot\"},{\"name\":\"a.txt\",\"asize\":1,\"dsize\":1}]]");
    let rt = import_ncdu(&rb[..]).unwrap();
    assert!(std::str::from_utf8(rt.root_path.as_bytes()).is_ok());
    assert!(!rt.root_raw.is_empty() && rt.root_raw[1] == 0xFF);
    let mut rj = Vec::new();
    render_json(&rt, ReportOpts::default(), &mut rj);
    assert!(std::str::from_utf8(&rj[..]).is_ok());
    let mut rjat: usize = 0;
    json::skip_value(&rj[..], &mut rjat).unwrap();
    assert!(rjat == rj.len() - 1 && rj[rj.len() - 1] == 10);
    let mut rp = Vec::new();
    let mut rro = ReportOpts::default();
    rro.paths_only = true;
    rro.top = Some(10);
    render_paths(&rt, rro, &mut rp);
    assert_eq!((&rp[..])[1], 0xFF);
}

#[test]
fn sebastian_p0_f_refuses_a_nul_leading_byte_at_once_and_an_over_cap_input_before_reading_it() {
    {
        let root = fresh_dir("ncdu-guard").unwrap();
        let _later = Defer(|| remove_all(&root));
        // A NUL byte cannot start an export: it is refused at byte 0, not after a whole file (or an
        // endless /dev/zero) has been buffered.
        write_text(&format!("{root}/zero.ncdu"), vec![0; 8192]);
        let nul_at0 = match (|| -> Result<bool, Failure> {
            let _ = read_ncdu_source(&format!("{root}/zero.ncdu"))?;
            Ok(false)
        })() {
            Ok(v) => v,
            Err(Failure::Ncdu(NcduError { at, .. })) => at == 0,
            Err(_) => false,
        };
        assert!(nul_at0);
        // The same rule holds for stdin, and it does not drain it first: what an endless pipe
        // would keep offering stays unread.
        let nuls_big = vec![0; 65536];
        capture::feed(&nuls_big[..]);
        let stdin_at0 = match (|| -> Result<bool, Failure> {
            let _ = read_ncdu_source("-")?;
            Ok(false)
        })() {
            Ok(v) => v,
            Err(Failure::Ncdu(NcduError { at, .. })) => at == 0,
            Err(_) => false,
        };
        assert!(stdin_at0 && capture::stdin_left() > 0);
        // A source larger than the cap is refused from its size, before any of it is read.
        let huge = std::fs::File::create(format!("{root}/huge.ncdu")).unwrap();
        huge.set_len(NCDU_MAX_IMPORT_BYTES as u64 + 1).unwrap();
        let over_cap = match (|| -> Result<bool, Failure> {
            let _ = read_ncdu_source(&format!("{root}/huge.ncdu"))?;
            Ok(false)
        })() {
            Ok(v) => v,
            Err(Failure::Ncdu(NcduError { at, .. })) => at > NCDU_MAX_IMPORT_BYTES,
            Err(_) => false,
        };
        assert!(over_cap && NCDU_MAX_IMPORT_BYTES == 268_435_456);
        // A real export still imports: leading whitespace is fine, only a byte that cannot start
        // one is refused.
        write_text(
            &format!("{root}/ok.ncdu"),
            b" \n[1,0,{},[{\"name\":\"r\"},{\"name\":\"a.txt\",\"asize\":1,\"dsize\":1}]]",
        );
        let good = read_ncdu_source(&format!("{root}/ok.ncdu")).unwrap();
        let gt = import_ncdu(&good[..]).unwrap();
        assert_eq!(gt.file_count, 1);
    };
}

#[test]
fn p1_the_ncdu_export_states_this_build_s_version_triple_as_progver() {
    {
        let root = fresh_dir("ncdu-progver").unwrap();
        let _later = Defer(|| remove_all(&root));
        write_n(&format!("{root}/one.bin"), 4096).unwrap();
        capture::clear_stdout();
        assert_eq!(run_words(&["-o", "-", &root]).unwrap(), 0);
        let out = capture::stdout_text();
        // One source: the version the binary prints is the version the export states.
        assert!(out.contains(&format!("\"progver\":\"{VERSION_TRIPLE}\"")));
    };
}

pub(crate) fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    for i in 0..(hay.len() - needle.len() + 1) {
        let mut ok = true;
        for j in 0..needle.len() {
            if hay[i + j] != needle[j] {
                ok = false;
                break;
            }
        }
        if ok {
            return Some(i);
        }
    }
    None
}

pub(crate) fn count_bytes(hay: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() || needle.len() > hay.len() {
        return 0;
    }
    let mut n: usize = 0;
    for i in 0..(hay.len() - needle.len() + 1) {
        let mut ok = true;
        for j in 0..needle.len() {
            if hay[i + j] != needle[j] {
                ok = false;
                break;
            }
        }
        if ok {
            n += 1;
        }
    }
    n
}

#[test]
fn t_244_o_writes_a_name_s_raw_bytes_and_json_names_the_two_colliding_files_distinctly() {
    // The filesystem's `bad\xff\xfe` and the valid UTF-8 `bad\xef\xbf\xbd\xef\xbf\xbd` that a lossy
    // renderer turns the first name into: the exact pair the issue reports as indistinguishable.
    let mut t = Tree::new("/vv", "/vv", 1, 0, 0, 0);
    let mut nm = Vec::with_capacity(64);
    let mut bad = Vec::new();
    bad.extend_from_slice(b"bad");
    bad.push(0xFF);
    bad.push(0xFE);
    let mut fffd = Vec::new();
    fffd.extend_from_slice(b"bad");
    fffd.push(0xEF);
    fffd.push(0xBF);
    fffd.push(0xBD);
    fffd.push(0xEF);
    fffd.push(0xBF);
    fffd.push(0xBD);
    let mut es: Vec<RawEntry> = Vec::new();
    let o1 = nm.len() as u32;
    nm.extend_from_slice(&bad[..]);
    es.push(RawEntry {
        name_off: o1,
        name_len: bad.len() as u16,
        kind: EntryKind::File,
        exclude: ExcludeKind::None,
        dsize: 4096,
        asize: 100,
        dev: 1,
        ino: 1,
        nlink: 1,
        mtime: 0,
        read_err: false,
        flags_extra: 0,
        child_ticket: 0,
        errno_code: 0,
    });
    let o2 = nm.len() as u32;
    nm.extend_from_slice(&fffd[..]);
    es.push(RawEntry {
        name_off: o2,
        name_len: fffd.len() as u16,
        kind: EntryKind::File,
        exclude: ExcludeKind::None,
        dsize: 4096,
        asize: 200,
        dev: 1,
        ino: 2,
        nlink: 1,
        mtime: 0,
        read_err: false,
        flags_extra: 0,
        child_ticket: 0,
        errno_code: 0,
    });
    let _ = apply_span_dirs(&mut t, zero_own(1), &es, &nm, ROOT_ID);
    assert_eq!(t.file_count, 2);
    // `-o` (ncdu v1) writes the bytes the filesystem held, like `ncdu 2.9.2`: raw `0xff\xfe`,
    // never a U+FFFD rewrite, so the two names differ inside the export.
    let mut exp = Vec::with_capacity(256);
    export_ncdu_mem(&t, 0, &mut exp);
    assert!(find_bytes(&exp[..], &bad[..]).is_some());
    assert!(find_bytes(&exp[..], &fffd[..]).is_some());
    assert!(!std::str::from_utf8(&exp[..]).is_ok());
    // The export round-trips: re-importing and listing keeps the raw name.
    let back = import_ncdu(&exp[..]).unwrap();
    assert_eq!(back.file_count, 2);
    let mut p = Vec::new();
    let mut ro = ReportOpts::default();
    ro.top = Some(10);
    render_paths(&back, ro, &mut p);
    assert!(find_bytes(&p[..], &bad[..]).is_some());
    // `--json` stays one valid RFC 8259 document and carries the exact bytes beside the lossy
    // `"name"`, so a `jq` reader can tell the 100-byte file from the 200-byte one.
    let mut j = Vec::new();
    render_json(&t, ReportOpts::default(), &mut j);
    assert!(std::str::from_utf8(&j[..]).is_ok());
    let mut jat: usize = 0;
    json::skip_value(&j[..], &mut jat).unwrap();
    assert!(jat == j.len() - 1 && j[j.len() - 1] == 10);
    let js = bytes_str(&j).unwrap();
    assert!(js.contains("\"name_raw_hex\":\"626164fffe\""));
    assert!(js.contains("\"path_raw_hex\":\"2f76762f626164fffe\""));
    // Only the name RFC 8259 cannot carry gains a field (once in `top_files`, once in
    // `entries`); the valid U+FFFD name is already exact and carries none.
    assert_eq!(count_bytes(&j[..], b"\"name_raw_hex\""), 2);
    assert_eq!(count_bytes(&j[..], b"\"path_raw_hex\""), 2);
    assert!(!js.contains("\"name_raw_hex\":\"626164efbfbdefbfbd\""));
    assert_eq!(count_bytes(&j[..], b"\"root_raw_hex\""), 0);
}

#[test]
fn t_244_real_raw_byte_sibling_files_stay_distinct_in_o_and_json_posix() {
    {
        let base = fresh_dir("nonutf8-244-fs").unwrap();
        let mut n1 = Vec::new();
        n1.extend_from_slice(b"bad");
        n1.push(0xFF);
        n1.push(0xFE);
        let mut n2 = Vec::new();
        n2.extend_from_slice(b"bad");
        n2.push(0xEF);
        n2.push(0xBF);
        n2.push(0xBD);
        n2.push(0xEF);
        n2.push(0xBF);
        n2.push(0xBD);
        let _later = Defer(|| remove_all(&base));

        // A filesystem may refuse a byte that is not UTF-8 (macOS mounts vary); the synthetic test
        // above still covers the model, so a refusal skips instead of failing.
        let bdir = os::DirFd::open_dir_nofollow_bytes(base.as_bytes()).unwrap();

        let p1 = vec![65; 100];
        let p2 = vec![66; 200];
        let fd1 = match bdir.open_at_bytes(
            &n1[..],
            libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC,
            0o644,
        ) {
            Ok(v) => v,
            Err(os::Errno { code }) => {
                if code == os::EINVAL || code == 92 {
                    return;
                } else {
                    panic!("errno {code}");
                }
            }
        };

        sys::Fs::write_all(&fd1, &p1).unwrap();
        let fd2 = bdir
            .open_at_bytes(
                &n2[..],
                libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC,
                0o644,
            )
            .unwrap();

        sys::Fs::write_all(&fd2, &p2).unwrap();
        let (mut t, mut sc) = scan_at(&base, ScanOpts::default());
        sc.scan_all(&mut t);
        assert!(t.file_count == 2 && t.error_count == 0);
        let mut exp = Vec::with_capacity(512);
        export_ncdu_mem(&t, 0, &mut exp);
        assert!(find_bytes(&exp[..], &n1[..]).is_some());
        assert!(find_bytes(&exp[..], &n2[..]).is_some());
        let mut j = Vec::new();
        render_json(&t, ReportOpts::default(), &mut j);
        assert!(std::str::from_utf8(&j[..]).is_ok());
        let js = bytes_str(&j).unwrap();
        assert!(js.contains("\"name_raw_hex\":\"626164fffe\""));
        assert_eq!(count_bytes(&j[..], b"\"name_raw_hex\""), 2);
        // The streaming summary names the same entry the same way, byte for byte.
        let rep = unwrap_sum(scan_summary_bytes(
            base.as_bytes(),
            ScanOpts::default(),
            ReportOpts::default(),
        ));
        let mut sj = Vec::new();
        render_json_summary(&rep, ReportOpts::default(), &mut sj);
        assert_eq!(bytes_str(&sj).unwrap(), js);
    };
}

#[test]
fn t_247_listing_views_stream_exactly_the_bytes_they_buffer_across_several_scan_batches() {
    {
        let root = fresh_dir("listing-stream").unwrap();
        let _later = Defer(|| remove_all(&root));
        // More directories than one scan step dispatches, so the tree is assembled from several
        // bounded batches: the counters must still describe the whole tree.
        for d in 0..200 {
            make_dir_all(&format!("{root}/d{d}"));
            for f in 0..3 {
                write_n(&format!("{root}/d{d}/f{f}"), 1000 + (d * 3 + f)).unwrap();
            }
        }
        let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
        sc.scan_all(&mut t);
        assert!(t.dir_count == 201 && t.file_count == 600);
        assert_eq!(t.nodes.len(), 801);
        let mut rp = ReportOpts::default();
        rp.paths_only = true;
        let mut buffered = Vec::new();
        render_paths(&t, rp, &mut buffered);
        capture::clear_stdout();
        assert_eq!(run_words(&["--paths-only", &root]).unwrap(), 0);
        let streamed = capture::stdout_bytes();
        assert_eq!(streamed.len(), buffered.len());
        for i in 0..streamed.len() {
            assert_eq!(streamed[i], buffered[i]);
        }
        // --tree streams too: its one header line aside, the bytes match the buffered renderer.
        let mut ro = ReportOpts::default();
        ro.tree_view = true;
        ro.scan_ms = 0;
        let mut tree_buf = Vec::new();
        render_human(&t, ro, &mut tree_buf);
        capture::clear_stdout();
        assert_eq!(run_words(&["--tree", &root]).unwrap(), 0);
        let tree_out = capture::stdout_bytes();
        let buf_nl = first_newline(&tree_buf[..]);
        let out_nl = first_newline(&tree_out[..]);
        assert!(out_nl < tree_out.len() && buf_nl < tree_buf.len());
        assert_eq!(tree_out.len() - (out_nl + 1), tree_buf.len() - (buf_nl + 1));
        for i in 0..(tree_buf.len() - (buf_nl + 1)) {
            assert_eq!(tree_out[out_nl + 1 + i], tree_buf[buf_nl + 1 + i]);
        }
    };
}

#[test]
fn t_244_non_utf_8_directory_and_single_file_roots_keep_their_bytes_in_o_and_json() {
    {
        let base = fresh_dir("nonutf8-roots-244").unwrap();
        // A directory root `r_<0x80><0xFF>` holding `f_<0xFE>.txt` and a plain file: both roots go
        // by bytes, because a `str` cleanup cannot name either.
        let mut dir_leaf = Vec::new();
        dir_leaf.extend_from_slice(b"r_");
        dir_leaf.push(0x80);
        dir_leaf.push(0xFF);
        let mut file_leaf = Vec::new();
        file_leaf.extend_from_slice(b"f_");
        file_leaf.push(0xFE);
        file_leaf.extend_from_slice(b".txt");
        let _later = Defer(|| {
            let _ = remove_raw_leaf(&base, &dir_leaf[..]);
            remove_all(&base);
        });
        let bdir = os::DirFd::open_dir_nofollow_bytes(base.as_bytes()).unwrap();

        let made = match (|| -> Result<bool, os::Errno> {
            bdir.mkdir_at_bytes(&dir_leaf[..], 493)?;
            Ok(true)
        })() {
            Ok(v) => v,
            Err(os::Errno { code }) => {
                if (os::target_os() == 1 && code == 92)
                    || (os::target_os() == 2 && code == os::EINVAL)
                {
                    false
                } else {
                    panic!("errno {code}");
                }
            }
        };
        if made {
            let rd = bdir.open_dir_at_nofollow_bytes(&dir_leaf[..]).unwrap();

            let payload = vec![65; 123];
            let ffd = rd
                .open_at_bytes(
                    &file_leaf[..],
                    libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC,
                    0o644,
                )
                .unwrap();

            sys::Fs::write_all(&ffd, &payload).unwrap();
            let inner = rd
                .open_at_bytes(
                    b"inside.bin",
                    libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC,
                    0o644,
                )
                .unwrap();

            let small = vec![66; 77];
            sys::Fs::write_all(&inner, &small).unwrap();
        }
        // A filesystem may refuse a byte that is not UTF-8 (macOS mounts vary); the synthetic
        // raw-byte test above still covers the model, so a refusal skips instead of failing.
        if !made {
            return;
        }
        let sep = b'/';
        let mut raw_dir_root = Vec::with_capacity(base.len() + dir_leaf.len() + 2);
        raw_dir_root.extend_from_slice(base.as_bytes());
        raw_dir_root.push(sep);
        raw_dir_root.extend_from_slice(&dir_leaf[..]);
        let mut raw_file_root = Vec::with_capacity(raw_dir_root.len() + file_leaf.len() + 2);
        raw_file_root.extend_from_slice(&raw_dir_root[..]);
        raw_file_root.push(sep);
        raw_file_root.extend_from_slice(&file_leaf[..]);
        // Directory root: `-o` names the root with its own bytes, and `--json` carries the same
        // bytes in `root_raw_hex`.
        let (mut dt, mut dsc) = Scanner::start_bytes(&raw_dir_root[..], ScanOpts::default());
        assert_eq!(dsc.root_errno, 0);
        dsc.scan_all(&mut dt);
        assert!(dt.file_count == 2 && dt.dir_count == 1);
        let mut dexp = Vec::with_capacity(512);
        export_ncdu_mem(&dt, 0, &mut dexp);
        assert!(find_bytes(&dexp[..], &dir_leaf[..]).is_some());
        let mut dj = Vec::new();
        render_json(&dt, ReportOpts::default(), &mut dj);
        assert!(std::str::from_utf8(&dj[..]).is_ok());
        assert_eq!(count_bytes(&dj[..], b"\"root_raw_hex\""), 1);
        let mut dhx = Vec::new();
        push_hex_quoted(&mut dhx, &raw_dir_root[..]);
        assert!(find_bytes(&dj[..], &dhx[..]).is_some());
        let dback = import_ncdu(&dexp[..]).unwrap();
        let mut ro = ReportOpts::default();
        ro.paths_only = true;
        ro.top = Some(10);
        let mut dp = Vec::new();
        render_paths(&dback, ro, &mut dp);
        assert!(find_bytes(&dp[..], &dir_leaf[..]).is_some());
        // Single-file root: `ExportCursor.start` splits the raw root bytes into the wrapper
        // directory and the leaf, so both keep their exact bytes.
        let (mut ft, mut fsc) = Scanner::start_bytes(&raw_file_root[..], ScanOpts::default());
        assert_eq!(fsc.root_errno, 0);
        fsc.scan_all(&mut ft);
        assert!(!ft.is_dir(ROOT_ID) && ft.file_count == 1);
        let mut fexp = Vec::with_capacity(512);
        export_ncdu_mem(&ft, 0, &mut fexp);
        assert!(find_bytes(&fexp[..], &file_leaf[..]).is_some());
        assert!(find_bytes(&fexp[..], &dir_leaf[..]).is_some());
        let fback = import_ncdu(&fexp[..]).unwrap();
        assert_eq!(fback.file_count, 1);
        // `--json` names the single-file root by bytes in both `"root_raw_hex"` and the row's
        // `"name_raw_hex"`: the old lossy root omitted the latter and broke SummaryReport parity.
        let mut fj = Vec::new();
        render_json(&ft, ReportOpts::default(), &mut fj);
        assert!(std::str::from_utf8(&fj[..]).is_ok());
        assert_eq!(count_bytes(&fj[..], b"\"root_raw_hex\""), 1);
        assert_eq!(count_bytes(&fj[..], b"\"name_raw_hex\""), 2);
        let mut fhx = Vec::new();
        push_hex_quoted(&mut fhx, &raw_file_root[..]);
        assert!(find_bytes(&fj[..], &fhx[..]).is_some());
        let frep = unwrap_sum(scan_summary_bytes(
            &raw_file_root[..],
            ScanOpts::default(),
            ReportOpts::default(),
        ));
        let mut fsj = Vec::new();
        render_json_summary(&frep, ReportOpts::default(), &mut fsj);
        assert_eq!(bytes_str(&fsj).unwrap(), bytes_str(&fj).unwrap());
    };
}
