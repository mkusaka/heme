//! `apps/blood-loc/loc_tests.blood`.
use crate::*;

pub(crate) fn spec_of(name: &str) -> LangSpec {
    match detect_lang(name.as_bytes()) {
        Some(value) => value.spec(),
        None => {
            assert!(false);
            LangId::Markdown.spec()
        }
    }
}

pub(crate) fn lang(id: LangId) -> Option<LangId> {
    Some(id)
}

pub(crate) fn parse_args(words: &Vec<Str>) -> Result<Options, Fault> {
    let mut raw: Vec<Bytes> = Vec::with_capacity(words.len());
    for w in words.iter() {
        let mut b: Bytes = Bytes::with_capacity(w.len());
        rt::push_bytes(&mut b, w.as_bytes());
        raw.push(b);
    }
    parse_args_bytes(&raw)
}

pub(crate) fn count_str(name: &str, text: &str) -> Counts {
    let mut b: Bytes = Bytes::with_capacity(text.len());
    rt::push_bytes(&mut b, text.as_bytes());
    let got: Option<Counts> = count_bytes(&b, spec_of(name));
    match got {
        Some(value) => {
            assert_eq!(value.lines, value.code + value.comments + value.blanks);
            value
        }
        None => {
            assert!(false);
            Counts::zero()
        }
    }
}

pub(crate) fn fresh_dir(tag: &str) -> Result<Str, IoError> {
    let d: TempDir = rt::TempDir::with_prefix(&rt::text(&[&"loc_", &tag]))?;
    Ok(rt::TempDir::keep(d))
}

pub(crate) fn write_str(path: &str, text: &str) -> Result<(), IoError> {
    let mut b: Bytes = Bytes::with_capacity(text.len());
    rt::push_bytes(&mut b, text.as_bytes());
    let mut v: Vec<u8> = Vec::<u8>::with_capacity(b.len());
    v.extend_from_slice(&b);
    rt::sys::fs::write(path, &v)
}

pub(crate) fn json_u64(v: &Value, key: &str) -> Result<u64, rt::OneOf2<Bad, NotFound>> {
    match &mut v.get(key).map_err(rt::OneOf2::B)? {
        Value::Number(value) => {
            let value = rt::deep::take(value);
            Ok(rt::json::decode::<u64>(&value.text).map_err(rt::OneOf2::A)?)
        }
        _ => {
            assert!(false);
            Ok(0)
        }
    }
}

#[test]
fn nested_block_comments_in_rust_swift_haskell_and_ocaml_zig_and_blood_have_none() {
    rt::testing::check(|| {
        let src: Str = Str::lit(
            "/* outer\n  /* inner\n     /* deep */\n     still inner\n  */\n  still outer\n\n*/\nlet x: i32 = 1\n",
        );
        let cb: Counts = count_str("a.rs", &src);
        assert!(cb.lines == 9 && cb.comments == 7 && cb.blanks == 1 && cb.code == 1);
        assert!(count_str("a.swift", &src) == cb);
        // Zig and Blood only support `//` line comments; `/*` must not trap subsequent lines.
        let cz: Counts = count_str("a.zig", "\\\\/*\nconst x = 1;\n");
        assert!(cz.lines == 2 && cz.code == 2 && cz.comments == 0 && cz.blanks == 0);
        let cz_blk: Counts = count_str("b.zig", &src);
        assert!(
            cz_blk.lines == 9 && cz_blk.code == 8 && cz_blk.comments == 0 && cz_blk.blanks == 1
        );
        let cbl: Counts = count_str("a.blood", "/* not a block\nlet x = 1\n// real\n");
        assert!(cbl.lines == 3 && cbl.code == 2 && cbl.comments == 1 && cbl.blanks == 0);
        let ch: Counts = count_str(
            "a.hs",
            "{- a\n{- b -}\nstill comment -}\nmain = pure ()\n-- line\n",
        );
        assert!(ch.lines == 5 && ch.comments == 4 && ch.code == 1 && ch.blanks == 0);
        let cm: Counts = count_str("a.ml", "(* a (* b *) c *)\nlet x = 1\n");
        assert!(cm.lines == 2 && cm.comments == 1 && cm.code == 1);
        let cc: Counts = count_str("a.c", "/* outer /* inner */\nint x = 1;\n");
        assert!(cc.lines == 2 && cc.comments == 1 && cc.code == 1);
        let csc: Counts = count_str("b.rs", "/*/\nstill comment\n*/\nlet y = 2\n");
        assert!(csc.comments == 3 && csc.code == 1);
        Ok(())
    });
}

#[test]
fn strings_escaped_quotes_escaped_backslashes_raw_strings_char_literals_and_lifetimes() {
    rt::testing::check(|| {
        let src: Str = Str::lit(
            "let u = \"https://example.com /* not block */\"\nlet e = \"quote \\\" // still str\"\nlet b = \"trail \\\\\" // trailing comment\n// real comment after escaped backslash\nlet r1 = r\"// raw string\"\nlet r2 = r##\"\n\"# // inside raw2\n\"##\nlet r3 = br#\"// byte raw\"#\nlet dq = '\"'; let sq = '\\''; let sl = '/'\nfn f<'a>(x: &'a str) -> &'a str { x } // trailing\n// final comment\n",
        );
        let c: Counts = count_str("str.rs", &src);
        assert!(c.lines == 12 && c.code == 10 && c.comments == 2 && c.blanks == 0);
        // Raw-string lookback does not cross a closed string or identifier suffix.
        let edge: Str = Str::lit(
            "let a = \"r#\" \"\\\\\"\n// real comment 1\nlet b = /* r */\"\\\\\"\n// real comment 2\n",
        );
        let ce: Counts = count_str("edge.rs", &edge);
        assert!(ce.lines == 4 && ce.code == 2 && ce.comments == 2);
        Ok(())
    });
}

#[test]
fn mixed_code_with_trailing_or_inline_comments_blanks_empty_and_no_trailing_newline() {
    rt::testing::check(|| {
        let src: Str = Str::lit(
            "\n   \n\t \r\nlet a = 1 // trailing\n/* leading */ let b = 2\nlet c = 3 /* opens block\ninside block\n*/\n  /* pure block */  // plus line\nlet d = 4",
        );
        let c: Counts = count_str("mix.rs", &src);
        assert!(c.lines == 10 && c.blanks == 3 && c.code == 4 && c.comments == 3);
        let empty: Counts = count_str("empty.blood", "");
        assert!(empty.files == 1 && empty.lines == 0 && empty.bytes == 0);
        let one_nl: Counts = count_str("nl.blood", "\n");
        assert!(one_nl.lines == 1 && one_nl.blanks == 1);
        Ok(())
    });
}

#[test]
fn binary_files_containing_nul_byte_are_skipped() {
    rt::testing::check(|| {
        let mut b: Bytes = Bytes::new();
        rt::push_bytes(&mut b, "let x = 1\n".as_bytes());
        rt::push_byte(&mut b, 0);
        rt::push_bytes(&mut b, "let y = 2\n".as_bytes());
        let got: Option<Counts> = count_bytes(&b, spec_of("bin.blood"));
        assert!(matches!(got, None));
        Ok(())
    });
}

#[test]
fn python_go_html_lua_sql_shell_llvm_ir_nix_tex_json_and_markdown_rules() {
    rt::testing::check(|| {
        let py: Counts = count_str(
            "a.py",
            "# header\nx = '# not comment'\ns = \"\"\"\n# inside triple\n\"\"\"\n# footer\n",
        );
        assert!(py.lines == 6 && py.comments == 2 && py.code == 4);
        let go: Counts = count_str(
            "a.go",
            "package main\nvar s = `raw\\\n// still raw`\n// real\n",
        );
        assert!(go.lines == 4 && go.code == 3 && go.comments == 1);
        let html: Counts = count_str(
            "a.html",
            "<!-- banner\nline 2 -->\n<div><!-- inline -->hi</div>\n<!-->still comment-->\n",
        );
        assert!(html.lines == 4 && html.comments == 3 && html.code == 1);
        let lua: Counts = count_str("a.lua", "-- line\n--[[ block\nend ]]\nlocal x = 1\n");
        assert!(lua.lines == 4 && lua.comments == 3 && lua.code == 1);
        let sql: Counts = count_str("a.sql", "-- q\nSELECT 'it''s -- not comment';\n/* blk */\n");
        assert!(sql.lines == 3 && sql.comments == 2 && sql.code == 1);
        let sh: Counts = count_str("a.sh", "#!/bin/sh\necho 'raw\\'\n# real comment\n");
        assert!(sh.lines == 3 && sh.comments == 2 && sh.code == 1);
        let ll: Counts = count_str("a.ll", "; ir comment\ndefine i32 @f() { ret i32 0 }\n");
        assert!(ll.comments == 1 && ll.code == 1);
        let nix: Counts = count_str("a.nix", "# hash\n/* blk */\n{ a = \"# str\"; }\n");
        assert!(nix.comments == 2 && nix.code == 1);
        let tex: Counts = count_str("a.tex", "% comment\n\\section{Hi}\n");
        assert!(tex.comments == 1 && tex.code == 1);
        let js: Counts = count_str("a.json", "{\n  \"url\": \"// not comment\"\n}\n");
        assert!(js.lines == 3 && js.code == 3 && js.comments == 0);
        let md: Counts = count_str("README.md", "# Title\n\nBody text with <!-- snippet\n");
        assert!(md.lines == 3 && md.code == 2 && md.blanks == 1 && md.comments == 0);
        Ok(())
    });
}

#[test]
fn t_39_languages_resolve_including_exact_filenames_and_case_insensitive_extensions() {
    rt::testing::check(|| {
        assert!(LANG_COUNT >= 30 && LANG_COUNT < 64);
        assert!(detect_lang(b"main.BLOOD") == lang(LangId::Blood));
        assert!(detect_lang(b"Makefile") == detect_lang(b"GNUmakefile"));
        assert!(detect_lang(b"MAKEFILE") == lang(LangId::Makefile));
        assert!(detect_lang(b"Makefile") == detect_lang(b"rules.mk"));
        assert!(detect_lang(b"Dockerfile") == detect_lang(b"Dockerfile.prod"));
        assert!(detect_lang(b"DOCKERFILE") == lang(LangId::Dockerfile));
        assert!(detect_lang(b"CONTAINERFILE") == lang(LangId::Dockerfile));
        assert!(detect_lang(b"Gemfile") == detect_lang(b"app.rb"));
        assert!(detect_lang(b".zshrc") == detect_lang(b"run.sh"));
        assert!(matches!(detect_lang(b".rs"), None));
        assert!(matches!(detect_lang(b"unknown.xyz123"), None));
        Ok(())
    });
}

#[test]
fn langs_rows_follow_langid_order_and_every_listed_extension_resolves_to_its_row() {
    rt::testing::check(|| {
        assert_eq!(LangId::Tex.index() + 1, LANG_COUNT);
        for l in 0u64..LANG_COUNT {
            assert_eq!(LANGS[l as usize].id.index(), l);
            let exts = LANGS[l as usize].exts;
            let mut s: u64 = 0;
            for i in 0u64..(exts.len() as u64 + 1) {
                if i == exts.len() as u64 || exts.as_bytes()[i as usize] == 44 {
                    assert!(
                        detect_lang(rt::text(&[&"a.", &&exts[s as usize..i as usize]]).as_bytes())
                            == lang(LANGS[l as usize].id)
                    );
                    s = i + 1;
                }
            }
        }
        Ok(())
    });
}

#[test]
fn streaming_file_count_handles_256_kib_files_giant_single_line_and_trailing_binary_nul() {
    rt::testing::check(|| {
        {
            let _layer_6 = rt::sys::SystemEnv::provide();
            let _layer_7 = rt::sys::SystemFs::provide();

            let dir: Str = fresh_dir("stream")?;
            let end_4__ = 'defer_4: {
                let big: Str = rt::text(&[&dir, &"/big.blood"]);
                let mut chunk: Bytes = Bytes::with_capacity(300000);
                for _i in 0u64..10000 {
                    rt::push_bytes(&mut chunk, "let v: u64 = 1234567890 // c\n".as_bytes());
                }
                rt::push_bytes(&mut chunk, "// final comment line\n".as_bytes());
                let mut vec: Vec<u8> = Vec::<u8>::with_capacity(chunk.len());
                vec.extend_from_slice(&chunk);
                match rt::sys::fs::write(&big, &vec) {
                    Ok(v) => v,
                    Err(e) => break 'defer_4 Err(e.into()),
                };
                let mut rbuf: Bytes = Bytes::with_capacity(READ_CHUNK as usize);
                let got: Option<Counts> = match count_file(
                    &rt::OsPath::from_str(&big),
                    spec_of("big.blood"),
                    &mut rbuf,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_4 Err(e.into()),
                };
                match got {
                    Some(c) => {
                        assert!(
                            c.lines == 10001 && c.code == 10000 && c.comments == 1 && c.blanks == 0
                        );
                        assert_eq!(c.bytes, chunk.len() as u64);
                    }
                    None => {
                        assert!(false);
                    }
                }
                // Single >256 KiB line of '#' bytes must make forward progress without unbounded growth.
                let one_line: Str = rt::text(&[&dir, &"/wide.py"]);
                let hashes: Vec<u8> = vec![35; 270000];
                match rt::sys::fs::write(&one_line, &hashes) {
                    Ok(v) => v,
                    Err(e) => break 'defer_4 Err(e.into()),
                };
                match match count_file(
                    &rt::OsPath::from_str(&one_line),
                    spec_of("wide.py"),
                    &mut rbuf,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_4 Err(e.into()),
                } {
                    Some(wc) => {
                        assert!(wc.lines == 1 && wc.comments == 1 && wc.bytes == 270000);
                    }
                    None => {
                        assert!(false);
                    }
                }
                let late: Str = rt::text(&[&dir, &"/late_bin.blood"]);
                rt::push_byte(&mut chunk, 0);
                let mut vec2: Vec<u8> = Vec::<u8>::with_capacity(chunk.len());
                vec2.extend_from_slice(&chunk);
                match rt::sys::fs::write(&late, &vec2) {
                    Ok(v) => v,
                    Err(e) => break 'defer_4 Err(e.into()),
                };
                assert!(matches!(
                    (match count_file(
                        &rt::OsPath::from_str(&late),
                        spec_of("late_bin.blood"),
                        &mut rbuf
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_4 Err(e.into()),
                    }),
                    None
                ));
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_4__
        }
    });
}

#[test]
fn real_walk_respects_gitignore_rgignore_no_ignore_hidden_e_t_json_decode_and_missing_path_exit_2()
{
    rt::testing::check(|| {
        {
            let _layer_11 = rt::sys::SystemFs::provide();
            let _layer_12 = rt::sys::SystemEnv::provide();
            let _layer_13 = rt::sys::SystemStdio::provide();

            let dir: Str = fresh_dir("walk")?;
            let end_8__ = 'defer_8: {
                match write_str(&rt::text(&[&dir, &"/.gitignore"]), "ignored/\n*.gen.rs\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                match write_str(&rt::text(&[&dir, &"/.rgignore"]), "rg_skip.go\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                match write_str(&rt::text(&[&dir, &"/app.blood"]), "// hi\nlet x = 1\n\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                match write_str(&rt::text(&[&dir, &"/lib.rs"]), "fn a() {}\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                match write_str(
                    &rt::text(&[&dir, &"/skip.gen.rs"]),
                    "fn b() {}\nfn c() {}\n",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                match write_str(&rt::text(&[&dir, &"/rg_skip.go"]), "package p\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                match write_str(&rt::text(&[&dir, &"/.hidden.py"]), "# hidden\nx = 1\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&dir, &"/ignored"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                match write_str(&rt::text(&[&dir, &"/ignored/dead.py"]), "x = 1\ny = 2\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                let mut bin: Vec<u8> = Vec::new();
                bin.push(97);
                bin.push(0);
                bin.push(10);
                match rt::sys::fs::write(&rt::text(&[&dir, &"/bin.blood"]), &bin) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                let o1: Options =
                    match parse_args(&vec![Str::lit("--json"), Str::lit("--files"), dir.clone()]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 Err(e.into()),
                    };
                let mut out1: Bytes = Bytes::new();
                assert_eq!(execute(&o1, &mut out1), 0);
                let v1: Value = match rt::json::decode::<Value>(
                    &(match bytes_to_str(&out1) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 Err(e.into()),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                let tot: Value = match v1.get("total") {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                let tf: u64 = match json_u64(&tot, "files") {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                let tl: u64 = match json_u64(&tot, "lines") {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                let tc: u64 = match json_u64(&tot, "code") {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                let tcm: u64 = match json_u64(&tot, "comments") {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                let tb: u64 = match json_u64(&tot, "blanks") {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                assert!(tf == 2 && tl == 4 && tc == 2 && tcm == 1 && tb == 1);
                assert_eq!(tl, tc + tcm + tb);
                match &mut (match v1.get("languages") {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                }) {
                    Value::List(items) => {
                        let items = rt::deep::take(items);
                        assert_eq!(items.len() as u64, 2);
                        let mut sum_l: u64 = 0;
                        for i in 0u64..items.len() as u64 {
                            let l: u64 = match json_u64(&items[i as usize], "lines") {
                                Ok(v) => v,
                                Err(e) => break 'defer_8 Err(e.into()),
                            };
                            let c: u64 = match json_u64(&items[i as usize], "code") {
                                Ok(v) => v,
                                Err(e) => break 'defer_8 Err(e.into()),
                            };
                            let cm: u64 = match json_u64(&items[i as usize], "comments") {
                                Ok(v) => v,
                                Err(e) => break 'defer_8 Err(e.into()),
                            };
                            let bl: u64 = match json_u64(&items[i as usize], "blanks") {
                                Ok(v) => v,
                                Err(e) => break 'defer_8 Err(e.into()),
                            };
                            assert_eq!(l, c + cm + bl);
                            sum_l = sum_l + l;
                            match &mut (match items[i as usize].get("reports") {
                                Ok(v) => v,
                                Err(e) => break 'defer_8 Err(e.into()),
                            }) {
                                Value::List(reps) => {
                                    let reps = rt::deep::take(reps);
                                    let mut rl: u64 = 0;
                                    for j in 0u64..reps.len() as u64 {
                                        rl = rl
                                            + (match json_u64(&reps[j as usize], "lines") {
                                                Ok(v) => v,
                                                Err(e) => break 'defer_8 Err(e.into()),
                                            });
                                    }
                                    assert_eq!(rl, l);
                                }
                                _ => {
                                    assert!(false);
                                }
                            }
                        }
                        assert_eq!(sum_l, tl);
                    }
                    _ => {
                        assert!(false);
                    }
                }
                let o2: Options = match parse_args(&vec![
                    Str::lit("--json"),
                    Str::lit("--no-ignore"),
                    dir.clone(),
                ]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                let mut out2: Bytes = Bytes::new();
                assert_eq!(execute(&o2, &mut out2), 0);
                let v2: Value = match rt::json::decode::<Value>(
                    &(match bytes_to_str(&out2) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 Err(e.into()),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                assert_eq!(
                    match json_u64(
                        &(match v2.get("total") {
                            Ok(v) => v,
                            Err(e) => break 'defer_8 Err(e.into()),
                        }),
                        "files"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 Err(e.into()),
                    },
                    5
                );
                assert_eq!(
                    match json_u64(
                        &(match v2.get("total") {
                            Ok(v) => v,
                            Err(e) => break 'defer_8 Err(e.into()),
                        }),
                        "lines"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 Err(e.into()),
                    },
                    9
                );
                let o3: Options = match parse_args(&vec![
                    Str::lit("--json"),
                    Str::lit("--hidden"),
                    Str::lit("-t"),
                    Str::lit("py"),
                    dir.clone(),
                ]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                let mut out3: Bytes = Bytes::new();
                assert_eq!(execute(&o3, &mut out3), 0);
                let v3: Value = match rt::json::decode::<Value>(
                    &(match bytes_to_str(&out3) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 Err(e.into()),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                assert_eq!(
                    match json_u64(
                        &(match v3.get("total") {
                            Ok(v) => v,
                            Err(e) => break 'defer_8 Err(e.into()),
                        }),
                        "files"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 Err(e.into()),
                    },
                    1
                );
                let o4: Options = match parse_args(&vec![
                    Str::lit("--json"),
                    Str::lit("-e"),
                    Str::lit("*.rs"),
                    dir.clone(),
                ]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                let mut out4: Bytes = Bytes::new();
                assert_eq!(execute(&o4, &mut out4), 0);
                let v4: Value = match rt::json::decode::<Value>(
                    &(match bytes_to_str(&out4) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 Err(e.into()),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                assert_eq!(
                    match json_u64(
                        &(match v4.get("total") {
                            Ok(v) => v,
                            Err(e) => break 'defer_8 Err(e.into()),
                        }),
                        "files"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 Err(e.into()),
                    },
                    1
                );
                let o5: Options = match parse_args(&vec![
                    Str::lit("--compact"),
                    Str::lit("--sort"),
                    Str::lit("name"),
                    dir.clone(),
                ]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                let mut out5: Bytes = Bytes::new();
                assert_eq!(execute(&o5, &mut out5), 0);
                let tbl: Str = match bytes_to_str(&out5) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                assert!(
                    tbl.contains("Blood")
                        && tbl.contains("Rust")
                        && tbl.contains("Total")
                        && !tbl.contains("===")
                );
                let o6: Options = match parse_args(&vec![
                    Str::lit("--json"),
                    Str::lit("-t"),
                    Str::lit("blood,rs"),
                    Str::lit("--sort"),
                    Str::lit("lines"),
                    dir.clone(),
                ]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                let mut out6: Bytes = Bytes::new();
                assert_eq!(execute(&o6, &mut out6), 0);
                let v6: Value = match rt::json::decode::<Value>(
                    &(match bytes_to_str(&out6) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 Err(e.into()),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                assert_eq!(
                    match json_u64(
                        &(match v6.get("total") {
                            Ok(v) => v,
                            Err(e) => break 'defer_8 Err(e.into()),
                        }),
                        "files"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 Err(e.into()),
                    },
                    2
                );
                // Single-file root argument works directly.
                let o7: Options =
                    match parse_args(&vec![Str::lit("--json"), rt::text(&[&dir, &"/app.blood"])]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 Err(e.into()),
                    };
                let mut out7: Bytes = Bytes::new();
                assert_eq!(execute(&o7, &mut out7), 0);
                let v7: Value = match rt::json::decode::<Value>(
                    &(match bytes_to_str(&out7) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 Err(e.into()),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                assert!(
                    (match json_u64(
                        &(match v7.get("total") {
                            Ok(v) => v,
                            Err(e) => break 'defer_8 Err(e.into()),
                        }),
                        "files"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 Err(e.into()),
                    }) == 1
                        && (match json_u64(
                            &(match v7.get("total") {
                                Ok(v) => v,
                                Err(e) => break 'defer_8 Err(e.into()),
                            }),
                            "lines"
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_8 Err(e.into()),
                        }) == 3
                );
                let o_miss: Options = match parse_args(&vec![rt::text(&[&dir, &"/does-not-exist"])])
                {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e.into()),
                };
                let mut out_m: Bytes = Bytes::new();
                assert_eq!(execute(&o_miss, &mut out_m), 2);
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_8__
        }
    });
}

#[test]
fn cli_help_version_all_sort_keys_and_invalid_flags() {
    rt::testing::check(|| {
        assert!(matches!(
            parse_args(&vec![Str::lit("-h")]),
            Err(Fault::Help)
        ));
        assert!(matches!(
            parse_args(&vec![Str::lit("--help")]),
            Err(Fault::Help)
        ));
        assert!(matches!(
            parse_args(&vec![Str::lit("-V")]),
            Err(Fault::Version)
        ));
        assert!(matches!(
            parse_args(&vec![Str::lit("--version")]),
            Err(Fault::Version)
        ));
        assert!(matches!(
            parse_args(&vec![Str::lit("-V"), Str::lit("--no-such-flag")]),
            Err(Fault::Version)
        ));
        let lit: Options = parse_args(&vec![Str::lit("--"), Str::lit("-V")])?;
        assert!(lit.roots.len() == 1 && lit.roots[0].eq_bytes(b"-V"));
        assert_eq!(
            {
                let _layer_14 = rt::sys::stdio::BrokenPipe::provide();

                write_quiet_epipe(b"ok")
            },
            0
        );
        assert_eq!(
            {
                let _layer_15 = rt::sys::stdio::Full::provide();

                write_quiet_epipe(b"ok")
            },
            2
        );
        let keys: [Str; 7] = [
            Str::lit("files"),
            Str::lit("lines"),
            Str::lit("code"),
            Str::lit("comments"),
            Str::lit("blanks"),
            Str::lit("bytes"),
            Str::lit("name"),
        ];
        for i in 0u64..7 {
            let _ = parse_args(&vec![Str::lit("--sort"), keys[i as usize].clone()])?;
        }
        assert!(
            (match parse_args(&vec![Str::lit("--sort"), Str::lit("bogus")]) {
                Err(Fault::Usage(message)) => message.contains("bogus"),
                _ => false,
            })
        );
        assert!(
            (match parse_args(&vec![Str::lit("--no-such-flag")]) {
                Err(Fault::Usage(message)) => message.contains("--no-such-flag"),
                _ => false,
            })
        );
        let help: Str = usage_text();
        assert!(help.starts_with(concat!(
            "hloc ",
            env!("CARGO_PKG_VERSION"),
            " — fast code line counter\n\n"
        )));
        assert!(help.contains("Usage: hloc [OPTIONS] [PATH]..."));
        assert!(help.contains("-j, --threads <N>") && help.contains("-t, --type <LANG>"));
        assert!(
            help.contains("--no-ignore")
                && help.contains("Print help")
                && help.contains("Print version")
        );
        Ok(())
    });
}

#[test]
fn langid_names_come_from_langs_and_unknown_extensions_resolve_to_none() {
    rt::testing::check(|| {
        for l in 0u64..LANG_COUNT {
            assert_eq!(&*LANGS[l as usize].id.name(), &*LANGS[l as usize].name);
        }
        assert!(matches!(detect_lang(b"README"), None));
        assert!(matches!(detect_lang(b"archive.xyz123"), None));
        assert!(matches!(detect_lang(b"a.not-a-real-ext"), None));
        Ok(())
    });
}

#[test]
fn json_report_pins_compact_field_order_language_grouping_and_omitted_empty_reports() {
    rt::testing::check(|| {
        let _layer_19 = rt::sys::SystemFs::provide();
        let _layer_20 = rt::sys::SystemEnv::provide();
        let _layer_21 = rt::sys::SystemStdio::provide();

        let dir: Str = fresh_dir("json_out")?;
        let end_18__ = 'defer_18: {
            match write_str(&rt::text(&[&dir, &"/a.rs"]), "fn a() {}\n") {
                Ok(v) => v,
                Err(e) => break 'defer_18 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/b.py"]), "# c\nx = 1\n") {
                Ok(v) => v,
                Err(e) => break 'defer_18 Err(e.into()),
            };
            let with_files: Options = match parse_args(&vec![
                Str::lit("--json"),
                Str::lit("--files"),
                Str::lit("--sort"),
                Str::lit("code"),
                dir.clone(),
            ]) {
                Ok(v) => v,
                Err(e) => break 'defer_18 Err(e.into()),
            };
            let mut out_files: Bytes = Bytes::new();
            assert_eq!(execute(&with_files, &mut out_files), 0);
            assert_eq!(
                &*(match bytes_to_str(&out_files) {
                    Ok(v) => v,
                    Err(e) => break 'defer_18 Err(e.into()),
                }),
                "{\"total\":{\"files\":2,\"lines\":3,\"code\":2,\"comments\":1,\"blanks\":0,\"bytes\":20},\"languages\":[{\"name\":\"Python\",\"files\":1,\"lines\":2,\"code\":1,\"comments\":1,\"blanks\":0,\"bytes\":10,\"reports\":[{\"path\":\"b.py\",\"lines\":2,\"code\":1,\"comments\":1,\"blanks\":0,\"bytes\":10}]},{\"name\":\"Rust\",\"files\":1,\"lines\":1,\"code\":1,\"comments\":0,\"blanks\":0,\"bytes\":10,\"reports\":[{\"path\":\"a.rs\",\"lines\":1,\"code\":1,\"comments\":0,\"blanks\":0,\"bytes\":10}]}]}\n"
            );
            let plain: Options = match parse_args(&vec![
                Str::lit("--json"),
                Str::lit("--sort"),
                Str::lit("name"),
                dir.clone(),
            ]) {
                Ok(v) => v,
                Err(e) => break 'defer_18 Err(e.into()),
            };
            let mut out_plain: Bytes = Bytes::new();
            assert_eq!(execute(&plain, &mut out_plain), 0);
            assert_eq!(
                &*(match bytes_to_str(&out_plain) {
                    Ok(v) => v,
                    Err(e) => break 'defer_18 Err(e.into()),
                }),
                "{\"total\":{\"files\":2,\"lines\":3,\"code\":2,\"comments\":1,\"blanks\":0,\"bytes\":20},\"languages\":[{\"name\":\"Python\",\"files\":1,\"lines\":2,\"code\":1,\"comments\":1,\"blanks\":0,\"bytes\":10},{\"name\":\"Rust\",\"files\":1,\"lines\":1,\"code\":1,\"comments\":0,\"blanks\":0,\"bytes\":10}]}\n"
            );
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&dir);
        end_18__
    });
}

#[test]
fn non_utf_8_file_and_directory_roots_are_counted_through_raw_argv_and_ospath_walking() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_23 = rt::sys::SystemFs::provide();
            let _layer_24 = rt::sys::SystemEnv::provide();
            let _layer_25 = rt::sys::SystemStdio::provide();

            let dir: Str = fresh_dir("raw_path")?;
            let base: OsPath = rt::OsPath::from_str(&dir.clone());
            let raw_dir: OsPath = base.clone().join(&[0x80, b'd', b'i', b'r']);
            let in_raw_dir: OsPath = raw_dir.clone().join(b"a.rs");
            let raw_file: OsPath = base.join(&[0x81, b'.', b'r', b's']);
            let end_22__ = 'defer_22: {
                match rt::sys::fs::create_dir_mode_os(&raw_dir.clone(), 493) {
                    Ok(v) => v,
                    Err(e) => break 'defer_22 Err(e.into()),
                };
                match rt::sys::fs::write_os(&in_raw_dir.clone(), &"fn a() {}\n".as_bytes().to_vec())
                {
                    Ok(v) => v,
                    Err(e) => break 'defer_22 Err(e.into()),
                };
                match rt::sys::fs::write_os(&raw_file.clone(), &"fn b() {}\n".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_22 Err(e.into()),
                };
                let mut json_flag: Bytes = Bytes::new();
                rt::push_bytes(&mut json_flag, "--json".as_bytes());
                let mut dir_arg: Bytes = Bytes::new();
                rt::push_bytes(&mut dir_arg, raw_dir.view_of());
                let mut file_arg: Bytes = Bytes::new();
                rt::push_bytes(&mut file_arg, raw_file.view_of());
                let raw_args: Vec<Bytes> = vec![json_flag, dir_arg, file_arg];
                let o: Options = match parse_args_bytes(&raw_args) {
                    Ok(v) => v,
                    Err(e) => break 'defer_22 Err(e.into()),
                };
                let mut out: Bytes = Bytes::new();
                assert_eq!(execute(&o, &mut out), 0);
                let v: Value = match rt::json::decode::<Value>(
                    &(match bytes_to_str(&out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_22 Err(e.into()),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_22 Err(e.into()),
                };
                assert_eq!(
                    match json_u64(
                        &(match v.get("total") {
                            Ok(v) => v,
                            Err(e) => break 'defer_22 Err(e.into()),
                        }),
                        "files"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_22 Err(e.into()),
                    },
                    2
                );
                assert_eq!(
                    match json_u64(
                        &(match v.get("total") {
                            Ok(v) => v,
                            Err(e) => break 'defer_22 Err(e.into()),
                        }),
                        "lines"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_22 Err(e.into()),
                    },
                    2
                );
                Ok(())
            };
            {
                let _ = rt::sys::fs::remove_os(&in_raw_dir);
                let _ = rt::sys::fs::remove_os(&raw_file);
                let _ = rt::sys::fs::remove_os(&raw_dir);
                let _ = rt::sys::fs::remove_tree(&dir);
            }
            end_22__
        }
    });
}

#[test]
fn packed_ext_lookup_covers_every_extension_case_insensitive_filenames_and_inline_nul_in_comments_strings()
 {
    rt::testing::check(|| {
        let cases: [(Str, LangId); 45] = [
            (Str::lit("a.blood"), LangId::Blood),
            (Str::lit("a.BLOOD"), LangId::Blood),
            (Str::lit("a.rs"), LangId::Rust),
            (Str::lit("a.mts"), LangId::TypeScript),
            (Str::lit("a.cts"), LangId::TypeScript),
            (Str::lit("a.tsx"), LangId::Tsx),
            (Str::lit("a.mjs"), LangId::JavaScript),
            (Str::lit("a.cjs"), LangId::JavaScript),
            (Str::lit("a.jsx"), LangId::Jsx),
            (Str::lit("a.c"), LangId::C),
            (Str::lit("a.h"), LangId::CHeader),
            (Str::lit("a.cpp"), LangId::Cpp),
            (Str::lit("a.hxx"), LangId::Cpp),
            (Str::lit("a.mm"), LangId::ObjectiveC),
            (Str::lit("a.go"), LangId::Go),
            (Str::lit("a.pyi"), LangId::Python),
            (Str::lit("a.zon"), LangId::Zig),
            (Str::lit("a.swift"), LangId::Swift),
            (Str::lit("a.java"), LangId::Java),
            (Str::lit("a.kts"), LangId::Kotlin),
            (Str::lit("a.scala"), LangId::Scala),
            (Str::lit("a.sbt"), LangId::Scala),
            (Str::lit("a.gemspec"), LangId::Ruby),
            (Str::lit("Rakefile"), LangId::Ruby),
            (Str::lit("a.fish"), LangId::Shell),
            (Str::lit(".bash_profile"), LangId::Shell),
            (Str::lit("a.lua"), LangId::Lua),
            (Str::lit("a.sql"), LangId::Sql),
            (Str::lit("a.xhtml"), LangId::Html),
            (Str::lit("a.plist"), LangId::Xml),
            (Str::lit("a.css"), LangId::Css),
            (Str::lit("a.less"), LangId::Scss),
            (Str::lit("a.json"), LangId::Json),
            (Str::lit("a.yml"), LangId::Yaml),
            (Str::lit("a.toml"), LangId::Toml),
            (Str::lit("a.markdown"), LangId::Markdown),
            (Str::lit("a.mdx"), LangId::Markdown),
            (Str::lit("a.mak"), LangId::Makefile),
            (Str::lit("a.DOCKERFILE"), LangId::Dockerfile),
            (Str::lit("Containerfile.dev"), LangId::Dockerfile),
            (Str::lit("Dockerfile.rs"), LangId::Rust),
            (Str::lit("a.lhs"), LangId::Haskell),
            (Str::lit("a.mli"), LangId::OCaml),
            (Str::lit("a.graphql"), LangId::GraphQl),
            (Str::lit("a.cls"), LangId::Tex),
        ];
        for i in 0u64..45 {
            let (nm, want) = &cases[i as usize];
            assert!(detect_lang(nm.as_bytes()) == lang(*want));
        }
        assert!(matches!(detect_lang(b""), None));
        assert!(matches!(detect_lang(b"foo."), None));
        assert!(detect_lang(b"Dockerfile.") == lang(LangId::Dockerfile));
        assert!(detect_lang(&[0xff, 46, 114, 115]) == lang(LangId::Rust));
        // Every NUL position (in line comment, block comment, string, leading space) returns None.
        let mut b1: Bytes = Bytes::new();
        rt::push_bytes(&mut b1, "// comment ".as_bytes());
        rt::push_byte(&mut b1, 0);
        rt::push_bytes(&mut b1, "\nlet x = 1\n".as_bytes());
        assert!(matches!(count_bytes(&b1, spec_of("a.blood")), None));
        let mut b2: Bytes = Bytes::new();
        rt::push_bytes(&mut b2, "/* block ".as_bytes());
        rt::push_byte(&mut b2, 0);
        rt::push_bytes(&mut b2, " */\n".as_bytes());
        assert!(matches!(count_bytes(&b2, spec_of("a.rs")), None));
        let mut b3: Bytes = Bytes::new();
        rt::push_bytes(&mut b3, "let s = \"hi".as_bytes());
        rt::push_byte(&mut b3, 0);
        rt::push_bytes(&mut b3, "\"\n".as_bytes());
        assert!(matches!(count_bytes(&b3, spec_of("a.blood")), None));
        let mut b4: Bytes = Bytes::new();
        rt::push_bytes(&mut b4, "        ".as_bytes());
        rt::push_byte(&mut b4, 0);
        rt::push_bytes(&mut b4, "\n".as_bytes());
        assert!(matches!(count_bytes(&b4, spec_of("a.blood")), None));
        // Deep space indent (SWAR 8-byte skip) + trailing whitespace-only line without newline.
        let deep: Counts = count_str(
            "deep.blood",
            "                // 16-space comment\n        let x = 1\n          ",
        );
        assert!(deep.lines == 3 && deep.comments == 1 && deep.code == 1 && deep.blanks == 1);
        Ok(())
    });
}

#[test]
fn walk_failures_preserve_readable_files_malformed_ignore_and_direct_traversal_depth_limit() {
    rt::testing::check(|| {
        {
            let _layer_28 = rt::sys::SystemFs::provide();
            let _layer_29 = rt::sys::SystemEnv::provide();
            let _layer_30 = rt::sys::SystemStdio::provide();

            let dir: Str = fresh_dir("walk_err")?;
            let end_27__ = 'defer_27: {
                match write_str(&rt::text(&[&dir, &"/ok.rs"]), "fn main() {}\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_27 Err(e.into()),
                };
                // A non-UTF-8 .gitignore is unreadable, which triggers w.errors on the default walk; readable
                // ok.rs is still counted (a *directory* named .gitignore is walked quietly, like ripgrep).
                let mut bad_gi: Vec<u8> = "*.none\n".as_bytes().to_vec();
                bad_gi.push(0xff);
                match rt::sys::fs::write(&rt::text(&[&dir, &"/.gitignore"]), &bad_gi) {
                    Ok(v) => v,
                    Err(e) => break 'defer_27 Err(e.into()),
                };
                let mut out1: Bytes = Bytes::new();
                let o1: Options = match parse_args(&vec![Str::lit("--json"), dir.clone()]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_27 Err(e.into()),
                };
                assert_eq!(execute(&o1, &mut out1), 2);
                let v1: Value = match rt::json::decode::<Value>(
                    &(match bytes_to_str(&out1) {
                        Ok(v) => v,
                        Err(e) => break 'defer_27 Err(e.into()),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_27 Err(e.into()),
                };
                assert_eq!(
                    match json_u64(
                        &(match v1.get("total") {
                            Ok(v) => v,
                            Err(e) => break 'defer_27 Err(e.into()),
                        }),
                        "files"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_27 Err(e.into()),
                    },
                    1
                );
                // Start one step below the real depth limit. Constructing MAX_DEPTH
                // directories on disk would hit PATH_MAX before the walker's guard.
                match rt::sys::fs::make_dir_all(&rt::text(&[&dir, &"/child"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_27 Err(e.into()),
                };
                let sel = Selection {
                    mask: match build_type_mask(&Vec::new()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_27 Err(e.into()),
                    },
                    hidden: false,
                    files: false,
                    relative: false,
                };
                let mut result = Results::empty();
                walk_root(
                    &rt::OsPath::from_str(&dir.clone()),
                    heme_walk::MAX_DEPTH - 1,
                    sel,
                    true,
                    &[],
                    &None,
                    1,
                    &mut result,
                );
                sort_diagnostics(&mut result.diagnostics);
                assert_eq!(result.diagnostics.len() as u64, 1);
                assert_eq!(
                    &*result.diagnostics[0].message,
                    &*rt::text(&[&dir, &"/child: could not be read"])
                );
                assert_eq!(result.totals[LangId::Rust.index() as usize].files, 1);
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_27__
        }
    });
}

#[test]
fn leading_utf_8_bom_is_skipped_at_file_start_for_both_in_memory_and_streaming_counts() {
    rt::testing::check(|| {
        let mut b1: Bytes = Bytes::new();
        rt::push_bytes(&mut b1, &[0xef, 0xbb, 0xbf]);
        rt::push_bytes(&mut b1, "// comment\nlet x = 1\n".as_bytes());
        let c1: Counts = count_bytes(&b1, spec_of("a.blood")).unwrap_or_else(|| Counts::zero());
        assert!(
            c1.lines == 2
                && c1.comments == 1
                && c1.code == 1
                && c1.blanks == 0
                && c1.bytes == b1.len() as u64
        );
        let mut b_blk: Bytes = Bytes::new();
        rt::push_bytes(&mut b_blk, &[0xef, 0xbb, 0xbf]);
        rt::push_bytes(&mut b_blk, "  /* block */\n\n".as_bytes());
        let cb: Counts = count_bytes(&b_blk, spec_of("a.rs")).unwrap_or_else(|| Counts::zero());
        assert!(cb.lines == 2 && cb.comments == 1 && cb.blanks == 1 && cb.code == 0);
        let mut b_only: Bytes = Bytes::new();
        rt::push_bytes(&mut b_only, &[0xef, 0xbb, 0xbf]);
        let co: Counts = count_bytes(&b_only, spec_of("a.blood")).unwrap_or_else(|| Counts::zero());
        assert!(
            co.lines == 0 && co.code == 0 && co.comments == 0 && co.blanks == 0 && co.bytes == 3
        );
        // BOM on line 2 is not skipped (counts as code).
        let mut b_mid: Bytes = Bytes::new();
        rt::push_bytes(&mut b_mid, "// first\n".as_bytes());
        rt::push_bytes(&mut b_mid, &[0xef, 0xbb, 0xbf]);
        rt::push_bytes(&mut b_mid, "// second\n".as_bytes());
        let cm: Counts = count_bytes(&b_mid, spec_of("a.blood")).unwrap_or_else(|| Counts::zero());
        assert!(cm.comments == 1 && cm.code == 1);
        // Streaming file (> 256 KiB) starting with UTF-8 BOM + comment line.
        {
            let _layer_34 = rt::sys::SystemEnv::provide();
            let _layer_35 = rt::sys::SystemFs::provide();

            let dir: Str = fresh_dir("bom_stream")?;
            let end_31__ = 'defer_31: {
                let p: Str = rt::text(&[&dir, &"/big_bom.rs"]);
                let mut big: Vec<u8> = vec![0xef, 0xbb, 0xbf];
                let line: &[u8] = b"// padded comment line to exceed 256 KiB cleanly\n";
                for _i in 0u64..6000 {
                    for k in 0u64..line.len() as u64 {
                        big.push(line[k as usize]);
                    }
                }
                match rt::sys::fs::write(&p, &big) {
                    Ok(v) => v,
                    Err(e) => break 'defer_31 Err(e.into()),
                };
                let mut rbuf: Bytes = Bytes::with_capacity(READ_CHUNK as usize);
                let cs: Counts = (match count_file(
                    &rt::OsPath::from_str(&p),
                    spec_of("big_bom.rs"),
                    &mut rbuf,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_31 Err(e.into()),
                })
                .unwrap_or_else(|| Counts::zero());
                assert!(cs.lines == 6000 && cs.comments == 6000 && cs.code == 0);
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_31__
        }
    });
}

#[test]
fn nested_block_comments_deeper_than_65535_do_not_saturate_u16_depth() {
    rt::testing::check(|| {
        let mut b: Bytes = Bytes::with_capacity(262200);
        for _i in 0u64..65536 {
            rt::push_bytes(&mut b, "/*".as_bytes());
        }
        rt::push_byte(&mut b, 10);
        for _i in 0u64..65535 {
            rt::push_bytes(&mut b, "*/".as_bytes());
        }
        rt::push_byte(&mut b, 10);
        // Still at depth 1 (not 0!), so this line must count as comment, not code.
        rt::push_bytes(&mut b, "let still_comment = 1\n".as_bytes());
        rt::push_bytes(&mut b, "*/\nlet real_code = 2\n".as_bytes());
        let c: Counts = count_bytes(&b, spec_of("deep.rs")).unwrap_or_else(|| Counts::zero());
        assert!(c.lines == 5 && c.comments == 4 && c.code == 1 && c.blanks == 0);
        Ok(())
    });
}

#[test]
fn raw_strings_60_hashes_c_swift_raw_strings_lua_long_brackets_python_4_5_triple_quotes_and_shell_word_comments()
 {
    rt::testing::check(|| {
        // Rust raw strings with 75 and 255 hashes and embedded quotes/fewer hashes.
        let mut r75: Bytes = Bytes::new();
        rt::push_bytes(&mut r75, "let s = r".as_bytes());
        for _i in 0u64..75 {
            rt::push_byte(&mut r75, 35);
        }
        rt::push_bytes(&mut r75, "\" \"\n// NOT 1\n// NOT 2\n\"".as_bytes());
        for _i in 0u64..75 {
            rt::push_byte(&mut r75, 35);
        }
        rt::push_bytes(&mut r75, ";\n// R1\n// R2\n// R3\n".as_bytes());
        let cr75: Counts = count_bytes(&r75, spec_of("a.rs")).unwrap_or_else(|| Counts::zero());
        assert!(cr75.lines == 7 && cr75.code == 4 && cr75.comments == 3);
        let mut r255: Bytes = Bytes::new();
        rt::push_bytes(&mut r255, "let s = r".as_bytes());
        for _i in 0u64..255 {
            rt::push_byte(&mut r255, 35);
        }
        rt::push_bytes(&mut r255, "\" \"".as_bytes());
        for _i in 0u64..254 {
            rt::push_byte(&mut r255, 35);
        }
        rt::push_bytes(&mut r255, "\n// NOT 1\n// NOT 2\n\"".as_bytes());
        for _i in 0u64..255 {
            rt::push_byte(&mut r255, 35);
        }
        rt::push_bytes(&mut r255, ";\n// R1\n// R2\n// R3\n".as_bytes());
        let cr255: Counts = count_bytes(&r255, spec_of("a.rs")).unwrap_or_else(|| Counts::zero());
        assert!(cr255.lines == 7 && cr255.code == 4 && cr255.comments == 3);
        // C++ raw strings with custom delimiter and encoding prefixes; identifier suffix is not raw.
        let cpp1: Counts = count_str(
            "a.cpp",
            "auto s = R\"tag()\"\"\n// NOT 1\n// NOT 2\n)tag\";\n// R1\n// R2\n// R3\n",
        );
        assert!(cpp1.code == 4 && cpp1.comments == 3);
        let cpp2: Counts = count_str(
            "a.cpp",
            "auto s = u8R\"d(\"\n// NOT 1\n)d\";\n// R1\n// R2\n// R3\n",
        );
        assert!(cpp2.code == 3 && cpp2.comments == 3);
        let cpp3: Counts = count_str("a.cpp", "auto s = fooR\"(\\\"\";\n// R1\n// R2\n// R3\n");
        assert!(cpp3.code == 1 && cpp3.comments == 3);
        // Swift extended raw single- and triple-quoted strings.
        let sw1: Counts = count_str(
            "a.swift",
            "let s = #\"\"\n// NOT 1\n// NOT 2\n\"#\n// R1\n// R2\n// R3\n",
        );
        assert!(sw1.code == 4 && sw1.comments == 3);
        let sw2: Counts = count_str(
            "a.swift",
            "let s = ##\"\"\"\n\"\"\"#\n// NOT 1\n\"\"\"##\n// R1\n// R2\n// R3\n",
        );
        assert!(sw2.code == 4 && sw2.comments == 3);
        // Lua long strings `[[...]]` / `[=[...]=]` and long comments `--[=[...]=]`.
        let lua1: Counts = count_str(
            "a.lua",
            "local s = [=[\n]] -- NOT 1\n-- NOT 2\n]=]\n-- R1\n-- R2\n-- R3\n",
        );
        assert!(lua1.code == 4 && lua1.comments == 3);
        let lua2: Counts = count_str(
            "a.lua",
            "--[=[\n]] still cmt\nstill cmt\n]=]\nlocal x = 1\nlocal y = 2\n",
        );
        assert!(lua2.code == 2 && lua2.comments == 4);
        // Python triple quotes ending with 4 or 5 quotes close cleanly; 6 quotes reopen adjacent string.
        let py4: Counts = count_str("a.py", "x = \"\"\"a\"\"\"\"\n# R1\n# R2\n# R3\n");
        assert!(py4.code == 1 && py4.comments == 3);
        let py5: Counts = count_str("a.py", "x = \"\"\"a\"\"\"\"\"\n# R1\n# R2\n# R3\n");
        assert!(py5.code == 1 && py5.comments == 3);
        let py6: Counts = count_str("a.py", "x = \"\"\"a\"\"\"\"\"\"b\"\"\"\n# R1\n# R2\n# R3\n");
        assert!(py6.code == 1 && py6.comments == 3);
        let pys4: Counts = count_str("a.py", "x = '''a''''\n# R1\n# R2\n# R3\n");
        assert!(pys4.code == 1 && pys4.comments == 3);
        // POSIX Shell `#` only starts a comment at word start (not in `$#`, `${#x}`, `foo#bar`, `16#ff`).
        let sh1: Counts = count_str(
            "a.sh",
            "echo $# \"foo\n# NOT 1\n# NOT 2\n\"\n# R1\n# R2\n# R3\n",
        );
        assert!(sh1.code == 4 && sh1.comments == 3);
        let sh2: Counts = count_str(
            "a.sh",
            "echo ${#x} \"foo\n# NOT 1\n# NOT 2\n\"\n# R1\n# R2\n# R3\n",
        );
        assert!(sh2.code == 4 && sh2.comments == 3);
        let sh3: Counts = count_str(
            "a.sh",
            "echo foo#bar \"foo\n# NOT 1\n# NOT 2\n\"\n# R1\n# R2\n# R3\n",
        );
        assert!(sh3.code == 4 && sh3.comments == 3);
        let sh4: Counts = count_str("a.sh", "echo hi;# cmt \"not str\n# R1\n# R2\n# R3\n");
        assert!(sh4.code == 1 && sh4.comments == 3);
        // Case-insensitive dockerfile/containerfile prefix detection.
        assert!(detect_lang(b"dockerfile.prod") == lang(LangId::Dockerfile));
        assert!(detect_lang(b"containerfile.dev") == lang(LangId::Dockerfile));
        assert!(detect_lang(b"dockerfile") == lang(LangId::Dockerfile));
        assert!(detect_lang(b"containerfile") == lang(LangId::Dockerfile));
        Ok(())
    });
}

/// Counts an in-memory slice split into arbitrary `chunk_size` partial slices (for differential testing).
pub(crate) fn count_bytes_chunked(d: &[u8], spec: LangSpec, chunk_size: u64) -> Option<Counts> {
    let step: u64 = if chunk_size == 0 { 1 } else { chunk_size };
    let mut c: Counts = Counts {
        files: 1,
        lines: 0,
        blanks: 0,
        comments: 0,
        code: 0,
        bytes: d.len() as u64,
    };
    let mut pos: u64 = bom_len(d);
    if pos >= d.len() as u64 {
        return Some(c);
    }
    let mut st: ScanState = scan_state_init();
    let mut win_end: u64 = pos;
    while win_end < d.len() as u64 {
        let next: u64 = if d.len() as u64 - win_end > step {
            win_end + step
        } else {
            d.len() as u64
        };
        win_end = next;
        let mode: ChunkEnd = if win_end < d.len() as u64 {
            ChunkEnd::Partial
        } else {
            ChunkEnd::Eof
        };
        match scan_chunk(
            &d[pos as usize..win_end as usize],
            0,
            win_end - pos,
            spec,
            &mut st,
            &mut c,
            mode,
        ) {
            Some(value) => {
                pos = pos + value;
            }
            None => return None,
        }
    }
    if pos < d.len() as u64 || !matches!(st.line, LineKind::Start) {
        if matches!(
            scan_chunk(
                &d[pos as usize..d.len()],
                0,
                d.len() as u64 - pos,
                spec,
                &mut st,
                &mut c,
                ChunkEnd::Eof
            ),
            None
        ) {
            return None;
        }
    }
    Some(c)
}

#[test]
fn streaming_giant_256_kib_single_line_comments_and_chunk_boundary_delimiters_match_count_bytes_exactly()
 {
    rt::testing::check(|| {
        // Arbitrary tiny chunk sizes (1, 2, 3, 5, 7, 13, 31) must match full-file count_bytes across languages.
        let fixtures: [(Str, Str); 8] = [
            (
                Str::lit("a.rs"),
                Str::lit(
                    "/* a /* b */ c */ let s = br##\" \"# // no\n\"##; let c = '\"';\nfoo_r\"\\\" // in\";\n// R1\n// R2\n",
                ),
            ),
            (
                Str::lit("a.cpp"),
                Str::lit(
                    "auto a = u8R\"tag()\"\"\n// no\n)tag\"; auto b = fooR\"(\\\"\";\n// R1\n// R2\n",
                ),
            ),
            (
                Str::lit("a.swift"),
                Str::lit(
                    "let a = #\"\" // no\n\"#; let b = ##\"\"\"\n\"\"\"#\n\"\"\"##\n// R1\n// R2\n",
                ),
            ),
            (
                Str::lit("a.lua"),
                Str::lit("--[==[\n]=] cmt\n]==]\nlocal s = [=[-- no\n]=]\n-- R1\n-- R2\n"),
            ),
            (
                Str::lit("a.py"),
                Str::lit(
                    "x = \"\"\"a\"\"\"\"\ny = '''b'''''\nz = \"\"\"c\"\"\"\"\"\"d\"\"\"\n# R1\n# R2\n",
                ),
            ),
            (
                Str::lit("a.sh"),
                Str::lit("echo $# ${#v} a#b \"s\n# no\n\";# cmt\n# R1\n# R2\n"),
            ),
            (
                Str::lit("a.html"),
                Str::lit("<!-- cmt\n-- still -->\n<div>hi</div>\n"),
            ),
            (
                Str::lit("a.hs"),
                Str::lit("{- a {- b -} c -}\nmain = pure () -- trail\n-- R1\n"),
            ),
        ];
        let sizes: [u64; 7] = [1, 2, 3, 5, 7, 13, 31];
        for fi in 0u64..8 {
            let (fn_name, body) = &fixtures[fi as usize];
            let sp: LangSpec = spec_of(fn_name);
            let want: Option<Counts> = count_bytes(body.as_bytes(), sp);
            for si in 0u64..7 {
                assert!(count_bytes_chunked(body.as_bytes(), sp, sizes[si as usize]) == want);
            }
        }
        // Real >256 KiB file streaming: line comment with fake `/*` and trailing `//` comment across 256 KiB.
        {
            let _layer_50 = rt::sys::SystemEnv::provide();
            let _layer_51 = rt::sys::SystemFs::provide();

            let dir: Str = fresh_dir("giant_cmt")?;
            let end_46__ = 'defer_46: {
                let mut rbuf: Bytes = Bytes::with_capacity(READ_CHUNK as usize);
                let p1: Str = rt::text(&[&dir, &"/sourcemap.js"]);
                let mut v1: Vec<u8> = Vec::<u8>::with_capacity(300100);
                v1.extend_from_slice(b"// ");
                for _i in 0u64..300000 {
                    v1.push(65);
                }
                v1.extend_from_slice(b" /* fake \"str\nlet a = 1;\nlet b = 2;\n// R2\n");
                match rt::sys::fs::write(&p1, &v1) {
                    Ok(v) => v,
                    Err(e) => break 'defer_46 Err(e.into()),
                };
                let c1: Counts = (match count_file(
                    &rt::OsPath::from_str(&p1),
                    spec_of("sourcemap.js"),
                    &mut rbuf,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_46 Err(e.into()),
                })
                .unwrap_or_else(|| Counts::zero());
                assert!(c1.lines == 4 && c1.code == 2 && c1.comments == 2);
                let p2: Str = rt::text(&[&dir, &"/trail.rs"]);
                let mut v2: Vec<u8> = Vec::<u8>::with_capacity(300100);
                v2.extend_from_slice(b"let x = 1; // ");
                for _i in 0u64..300000 {
                    v2.push(65);
                }
                v2.extend_from_slice(b" /* fake\nlet y = 2;\nlet z = 3;\n");
                match rt::sys::fs::write(&p2, &v2) {
                    Ok(v) => v,
                    Err(e) => break 'defer_46 Err(e.into()),
                };
                let c2: Counts =
                    (match count_file(&rt::OsPath::from_str(&p2), spec_of("trail.rs"), &mut rbuf) {
                        Ok(v) => v,
                        Err(e) => break 'defer_46 Err(e.into()),
                    })
                    .unwrap_or_else(|| Counts::zero());
                assert!(c2.lines == 3 && c2.code == 3 && c2.comments == 0);
                let p3: Str = rt::text(&[&dir, &"/split_close.rs"]);
                let mut v3: Vec<u8> = Vec::<u8>::with_capacity(263000);
                v3.extend_from_slice(b"/*");
                for _i in 0u64..262141 {
                    v3.push(97);
                }
                v3.extend_from_slice(b"*/   \nlet a = 1;\nlet b = 2;\nlet c = 3;\n");
                match rt::sys::fs::write(&p3, &v3) {
                    Ok(v) => v,
                    Err(e) => break 'defer_46 Err(e.into()),
                };
                let c3: Counts = (match count_file(
                    &rt::OsPath::from_str(&p3),
                    spec_of("split_close.rs"),
                    &mut rbuf,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_46 Err(e.into()),
                })
                .unwrap_or_else(|| Counts::zero());
                assert!(c3.lines == 4 && c3.code == 3 && c3.comments == 1);
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_46__
        }
    });
}

#[test]
fn repeated_sort_uses_last_wins_and_multi_root_keeps_counting_valid_roots_when_one_is_missing() {
    rt::testing::check(|| {
        let o_sort: Options = parse_args(&vec![
            Str::lit("--sort"),
            Str::lit("code"),
            Str::lit("--sort"),
            Str::lit("lines"),
            Str::lit("."),
        ])?;
        assert!(o_sort.sort == SortKey::Lines);
        {
            let _layer_53 = rt::sys::SystemFs::provide();
            let _layer_54 = rt::sys::SystemEnv::provide();
            let _layer_55 = rt::sys::SystemStdio::provide();

            let dir: Str = fresh_dir("multi_miss")?;
            let end_52__ = 'defer_52: {
                match write_str(&rt::text(&[&dir, &"/ok.rs"]), "fn main() {}\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_52 Err(e.into()),
                };
                let o_mix: Options = match parse_args(&vec![
                    Str::lit("--json"),
                    rt::text(&[&dir, &"/missing"]),
                    dir.clone(),
                ]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_52 Err(e.into()),
                };
                let mut out_mix: Bytes = Bytes::new();
                assert_eq!(execute(&o_mix, &mut out_mix), 2);
                let v_mix: Value = match rt::json::decode::<Value>(
                    &(match bytes_to_str(&out_mix) {
                        Ok(v) => v,
                        Err(e) => break 'defer_52 Err(e.into()),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_52 Err(e.into()),
                };
                assert_eq!(
                    match json_u64(
                        &(match v_mix.get("total") {
                            Ok(v) => v,
                            Err(e) => break 'defer_52 Err(e.into()),
                        }),
                        "files"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_52 Err(e.into()),
                    },
                    1
                );
                let o_only: Options =
                    match parse_args(&vec![Str::lit("--json"), rt::text(&[&dir, &"/missing"])]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_52 Err(e.into()),
                    };
                let mut out_only: Bytes = Bytes::new();
                assert_eq!(execute(&o_only, &mut out_only), 2);
                let v_only: Value = match rt::json::decode::<Value>(
                    &(match bytes_to_str(&out_only) {
                        Ok(v) => v,
                        Err(e) => break 'defer_52 Err(e.into()),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_52 Err(e.into()),
                };
                assert_eq!(
                    match json_u64(
                        &(match v_only.get("total") {
                            Ok(v) => v,
                            Err(e) => break 'defer_52 Err(e.into()),
                        }),
                        "files"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_52 Err(e.into()),
                    },
                    0
                );
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_52__
        }
    });
}

#[test]
fn execute_honors_userprofile_global_gitignore_via_walk_resolve_global_ignore_env_when_home_is_unset()
 {
    rt::testing::check(|| {
        let _layer_58 = rt::sys::SystemEnv::provide();
        let _layer_59 = rt::sys::SystemFs::provide();
        let _layer_60 = rt::sys::stdio::Null::provide();

        let dir: Str = fresh_dir("userprofile_ig")?;
        let end_56__ = 'defer_56: {
            let prof: Str = rt::path::join(&dir, "profile");
            let work: Str = rt::path::join(&dir, "work");
            match rt::sys::fs::make_dir_all(&rt::path::join(&prof, ".config/git")) {
                Ok(v) => v,
                Err(e) => break 'defer_56 Err(e.into()),
            };
            match rt::sys::fs::make_dir_all(&rt::path::join(&work, ".git")) {
                Ok(v) => v,
                Err(e) => break 'defer_56 Err(e.into()),
            };
            match write_str(&rt::path::join(&prof, ".config/git/ignore"), "*.skip.rs\n") {
                Ok(v) => v,
                Err(e) => break 'defer_56 Err(e.into()),
            };
            match write_str(&rt::path::join(&work, "keep.rs"), "fn keep() {}\n") {
                Ok(v) => v,
                Err(e) => break 'defer_56 Err(e.into()),
            };
            match write_str(&rt::path::join(&work, "drop.skip.rs"), "fn drop() {}\n") {
                Ok(v) => v,
                Err(e) => break 'defer_56 Err(e.into()),
            };
            {
                let _layer_57 = rt::sys::env::Test::provide();

                rt::sys::env::Test::set("USERPROFILE", &prof);
                let mut out: Bytes = Bytes::new();
                let o: Options = match parse_args(&vec![Str::lit("--json"), work.clone()]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_56 Err(e.into()),
                };
                assert_eq!(execute(&o, &mut out), 0);
                let v: Value = match rt::json::decode::<Value>(
                    &(match bytes_to_str(&out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_56 Err(e.into()),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_56 Err(e.into()),
                };
                assert_eq!(
                    match json_u64(
                        &(match v.get("total") {
                            Ok(v) => v,
                            Err(e) => break 'defer_56 Err(e.into()),
                        }),
                        "files"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_56 Err(e.into()),
                    },
                    1
                );
                Ok(())
            }
        };
        let _ = rt::sys::fs::remove_tree(&dir);
        end_56__
    });
}

#[test]
fn thread_budget_parses_auto_last_wins_and_malformed_counts() {
    rt::testing::check(|| {
        assert_eq!(parse_args(&Vec::new())?.threads, 0);
        assert_eq!(parse_args(&vec![Str::lit("-j1")])?.threads, 1);
        assert_eq!(
            parse_args(&vec![
                Str::lit("--threads=4"),
                Str::lit("-j"),
                Str::lit("2")
            ])?
            .threads,
            2
        );
        assert!(
            (match parse_args(&vec![Str::lit("-j")]) {
                Err(Fault::Usage(message)) => !message.is_empty(),
                _ => false,
            })
        );
        assert!(
            (match parse_args(&vec![Str::lit("--threads"), Str::lit("many")]) {
                Err(Fault::Usage(message)) => message.contains("many"),
                _ => false,
            })
        );
        Ok(())
    });
}

#[test]
fn parallel_subtrees_inherit_ignore_rules_and_produce_the_serial_file_report() {
    rt::testing::check(|| {
        let _layer_65 = rt::sys::SystemFs::provide();
        let _layer_66 = rt::sys::SystemEnv::provide();
        let _layer_67 = rt::sys::SystemStdio::provide();

        let dir = fresh_dir("parallel")?;
        let end_61__ = 'defer_61: {
            match write_str(&rt::text(&[&dir, &"/.gitignore"]), "src/*/generated.rs\n") {
                Ok(v) => v,
                Err(e) => break 'defer_61 Err(e.into()),
            };
            for i in 0..12u64 {
                let sub = rt::text(&[&dir, &"/src/d", &i]);
                match rt::sys::fs::make_dir_all(&sub) {
                    Ok(v) => v,
                    Err(e) => break 'defer_61 Err(e.into()),
                };
                match write_str(&rt::text(&[&sub, &"/.ignore"]), "*.go\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_61 Err(e.into()),
                };
                match write_str(&rt::text(&[&sub, &"/generated.rs"]), "// generated\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_61 Err(e.into()),
                };
                match write_str(&rt::text(&[&sub, &"/skipped.go"]), "package skipped\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_61 Err(e.into()),
                };
                for j in 0..4u64 {
                    match write_str(
                        &rt::text(&[&sub, &"/", &j, &".rs"]),
                        "// hi\nfn main() {}\n",
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_61 Err(e.into()),
                    };
                }
            }
            let modes: Vec<Vec<Str>> = vec![
                vec![
                    Str::lit("--json"),
                    Str::lit("--files"),
                    Str::lit("--sort"),
                    Str::lit("lines"),
                    dir.clone(),
                ],
                vec![
                    Str::lit("--no-ignore"),
                    Str::lit("--files"),
                    Str::lit("--sort"),
                    Str::lit("lines"),
                    dir.clone(),
                ],
            ];
            for args in modes.iter() {
                let mut serial = match parse_args(args) {
                    Ok(v) => v,
                    Err(e) => break 'defer_61 Err(e.into()),
                };
                serial.threads = 1;
                let mut parallel = match parse_args(args) {
                    Ok(v) => v,
                    Err(e) => break 'defer_61 Err(e.into()),
                };
                parallel.threads = 4;
                let mut a = Bytes::new();
                let mut b = Bytes::new();
                assert_eq!(execute(&serial, &mut a), 0);
                assert_eq!(execute(&parallel, &mut b), 0);
                assert!(&a == &b);
                if serial.json {
                    let doc = match rt::json::decode::<Value>(
                        &(match bytes_to_str(&a) {
                            Ok(v) => v,
                            Err(e) => break 'defer_61 Err(e.into()),
                        }),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_61 Err(e.into()),
                    };
                    assert_eq!(
                        match json_u64(
                            &(match doc.get("total") {
                                Ok(v) => v,
                                Err(e) => break 'defer_61 Err(e.into()),
                            }),
                            "files"
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_61 Err(e.into()),
                        },
                        48
                    );
                }
            }
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&dir);
        end_61__
    });
}

#[test]
fn execute_skips_fifo_and_dev_zero_gitignore_without_hanging_or_oom_while_counting_sibling_files() {
    rt::testing::check(|| {
        let _layer_69 = rt::sys::SystemFs::provide();
        let _layer_70 = rt::sys::SystemEnv::provide();
        let _layer_71 = rt::sys::SystemProcess::provide();
        let _layer_72 = rt::sys::stdio::Null::provide();

        let dir: Str = fresh_dir("hostile_ig")?;
        let end_68__ = 'defer_68: {
            let fifo_dir: Str = rt::path::join(&dir, "fifo");
            match rt::sys::fs::make_dir_all(&fifo_dir.clone()) {
                Ok(v) => v,
                Err(e) => break 'defer_68 Err(e.into()),
            };
            match write_str(&rt::path::join(&fifo_dir, "d.c"), "int d;\n") {
                Ok(v) => v,
                Err(e) => break 'defer_68 Err(e.into()),
            };
            let mut mk = rt::sys::command("mkfifo");
            rt::sys::arg(&mut mk, &rt::path::join(&fifo_dir, ".gitignore"));
            let _ = match rt::sys::process::run(&mk) {
                Ok(v) => v,
                Err(e) => break 'defer_68 Err(e.into()),
            };
            let mut out_f: Bytes = Bytes::new();
            let of: Options = match parse_args(&vec![Str::lit("--json"), fifo_dir]) {
                Ok(v) => v,
                Err(e) => break 'defer_68 Err(e.into()),
            };
            assert_eq!(execute(&of, &mut out_f), 0);
            let vf: Value = match rt::json::decode::<Value>(
                &(match bytes_to_str(&out_f) {
                    Ok(v) => v,
                    Err(e) => break 'defer_68 Err(e.into()),
                }),
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_68 Err(e.into()),
            };
            assert_eq!(
                match json_u64(
                    &(match vf.get("total") {
                        Ok(v) => v,
                        Err(e) => break 'defer_68 Err(e.into()),
                    }),
                    "files"
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_68 Err(e.into()),
                },
                1
            );
            let zero_dir: Str = rt::path::join(&dir, "zero");
            match rt::sys::fs::make_dir_all(&zero_dir.clone()) {
                Ok(v) => v,
                Err(e) => break 'defer_68 Err(e.into()),
            };
            match write_str(&rt::path::join(&zero_dir, "e.c"), "int e;\n") {
                Ok(v) => v,
                Err(e) => break 'defer_68 Err(e.into()),
            };
            let mut ln = rt::sys::command("ln");
            rt::sys::arg(&mut ln, "-s");
            rt::sys::arg(&mut ln, "/dev/zero");
            rt::sys::arg(&mut ln, &rt::path::join(&zero_dir, ".gitignore"));
            let _ = match rt::sys::process::run(&ln) {
                Ok(v) => v,
                Err(e) => break 'defer_68 Err(e.into()),
            };
            let mut out_z: Bytes = Bytes::new();
            let oz: Options = match parse_args(&vec![Str::lit("--json"), zero_dir]) {
                Ok(v) => v,
                Err(e) => break 'defer_68 Err(e.into()),
            };
            assert_eq!(execute(&oz, &mut out_z), 0);
            let vz: Value = match rt::json::decode::<Value>(
                &(match bytes_to_str(&out_z) {
                    Ok(v) => v,
                    Err(e) => break 'defer_68 Err(e.into()),
                }),
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_68 Err(e.into()),
            };
            assert_eq!(
                match json_u64(
                    &(match vz.get("total") {
                        Ok(v) => v,
                        Err(e) => break 'defer_68 Err(e.into()),
                    }),
                    "files"
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_68 Err(e.into()),
                },
                1
            );
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&dir);
        end_68__
    });
}

pub(crate) fn write_bytes(path: &str, data: &[u8]) -> Result<(), IoError> {
    let mut owned: Vec<u8> = Vec::<u8>::with_capacity(data.len());
    owned.extend_from_slice(data);
    rt::sys::fs::write(path, &owned)
}

pub(crate) fn push_repeat(dst: &mut Bytes, byte: u8, count: u64) {
    for _i in 0..count {
        rt::push_byte(dst, byte);
    }
}

pub(crate) fn run_chmod(mode: &str, path: &str) -> bool {
    let mut cmd: Command = rt::sys::command("chmod");
    rt::sys::arg(&mut cmd, mode);
    rt::sys::arg(&mut cmd, path);
    match 'try_74: {
        let out: Output = match rt::sys::process::run_status(&cmd) {
            Ok(v) => v,
            Err(e) => break 'try_74 Err(e),
        };
        Ok(matches!(out.status, Exit::Code(0)))
    } {
        Ok(v) => v,
        Err(IoError { .. }) => false,
    }
}

pub(crate) fn json_report_paths(doc: &Value) -> Result<Vec<Str>, NotFound> {
    let mut out: Vec<Str> = Vec::new();
    match &mut doc.get("languages")? {
        Value::List(items) => {
            let items = rt::deep::take(items);
            for i in 0..items.len() as u64 {
                match &mut items[i as usize].get("reports")? {
                    Value::List(reps) => {
                        let reps = rt::deep::take(reps);
                        for j in 0..reps.len() as u64 {
                            match &mut reps[j as usize].get("path")? {
                                Value::Str(value) => {
                                    let value = rt::deep::take(value);
                                    out.push(value.clone())
                                }
                                _ => {
                                    assert!(false);
                                }
                            }
                        }
                    }
                    _ => {
                        assert!(false);
                    }
                }
            }
        }
        _ => {
            assert!(false);
        }
    }
    Ok(out)
}

pub(crate) fn has_path(paths: &Vec<Str>, target: &str) -> bool {
    for i in 0..paths.len() as u64 {
        if paths[i as usize] == *target {
            return true;
        }
    }
    false
}

pub(crate) fn count_fd_file(
    path: &str,
    spec: LangSpec,
    rbuf: &mut Bytes,
) -> Result<Option<Counts>, Errno> {
    let fd: Fd = rt::os::open(path, rt::os::O_RDONLY, 0)?;
    let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
    count_fd(fd, spec, rbuf)
}

pub(crate) fn test_walk_cfg(dir: &str, no_ignore: bool) -> Result<(Bytes, WalkCfg), Fault> {
    let root_cstr: Bytes = make_root_cstr(&rt::OsPath::from_str(dir));
    let rel_off: u32 = (heme_walk::join_path_cstr(&root_cstr, b"x").len() as u64 - 2) as u32;
    let sel: Selection = Selection {
        mask: build_type_mask(&Vec::new())?,
        hidden: false,
        files: true,
        relative: true,
    };
    let lcfg: heme_walk::RawListConfig = heme_walk::RawListConfig {
        scan_ignore_dots: !no_ignore,
        sort_entries: false,
        files_and_dirs_only: true,
        drop_hidden: no_ignore,
        nul_terminate: true,
        drop_hidden_dirs: false,
        filter_files: false,
        follow: false,
        want_meta: false,
    };
    let cfg: WalkCfg = WalkCfg {
        sel,
        no_ignore,
        rel_off,
        lcfg,
        iopts: heme_walk::IgnoreOptions {
            report_non_utf8: true,
            no_ignore_dot: false,
            no_ignore_global: false,
            no_ignore_exclude: false,
            no_ignore_files: false,
            ignore_file_case_insensitive: false,
            no_ignore_parent: false,
        },
    };
    Ok((root_cstr, cfg))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReadFaultKind {
    Denied,
    Eio,
}

pub(crate) fn fault_io_kind(k: ReadFaultKind) -> IoKind {
    match k {
        ReadFaultKind::Denied => IoKind::Denied,
        ReadFaultKind::Eio => IoKind::Other(libc::EIO),
    }
}

#[derive(Debug)]
pub(crate) struct ReadFaultState {
    pub fail_open: bool,
    pub fail_on_read: u64,
    pub kind: ReadFaultKind,
    pub chunks: Vec<Vec<u8>>,
    pub opens: u64,
    pub closes: u64,
    pub reads: u64,
}

pub trait FaultFsCtrl: Send + Sync {
    fn arm(&self, fail_open: bool, fail_on_read: u64, kind: ReadFaultKind, chunks: Vec<Vec<u8>>) {
        rt::service::undefined("FaultFsCtrl.arm")
    }
    fn should_fail_open(&self) -> Option<ReadFaultKind> {
        rt::service::undefined("FaultFsCtrl.should_fail_open")
    }
    fn next_read(&self) -> Result<Vec<u8>, ReadFaultKind> {
        rt::service::undefined("FaultFsCtrl.next_read")
    }
    fn note_open(&self) {
        rt::service::undefined("FaultFsCtrl.note_open")
    }
    fn note_close(&self) {
        rt::service::undefined("FaultFsCtrl.note_close")
    }
    fn counts(&self) -> (u64, u64, u64) {
        rt::service::undefined("FaultFsCtrl.counts")
    }
}
pub static FAULT_FS_CTRL: rt::service::Service<dyn FaultFsCtrl> = rt::service::Service::new();
pub mod fault_fs_ctrl {
    use super::*;
    pub fn arm(fail_open: bool, fail_on_read: u64, kind: ReadFaultKind, chunks: Vec<Vec<u8>>) {
        match FAULT_FS_CTRL.active() {
            Some(layer) => layer.arm(fail_open, fail_on_read, kind, chunks),
            None => {
                FAULT_FS_CTRL
                    .required("FaultFsCtrl")
                    .arm(fail_open, fail_on_read, kind, chunks)
            }
        }
    }
    pub fn should_fail_open() -> Option<ReadFaultKind> {
        match FAULT_FS_CTRL.active() {
            Some(layer) => layer.should_fail_open(),
            None => FAULT_FS_CTRL.required("FaultFsCtrl").should_fail_open(),
        }
    }
    pub fn next_read() -> Result<Vec<u8>, ReadFaultKind> {
        match FAULT_FS_CTRL.active() {
            Some(layer) => layer.next_read(),
            None => FAULT_FS_CTRL.required("FaultFsCtrl").next_read(),
        }
    }
    pub fn note_open() {
        match FAULT_FS_CTRL.active() {
            Some(layer) => layer.note_open(),
            None => FAULT_FS_CTRL.required("FaultFsCtrl").note_open(),
        }
    }
    pub fn note_close() {
        match FAULT_FS_CTRL.active() {
            Some(layer) => layer.note_close(),
            None => FAULT_FS_CTRL.required("FaultFsCtrl").note_close(),
        }
    }
    pub fn counts() -> (u64, u64, u64) {
        match FAULT_FS_CTRL.active() {
            Some(layer) => layer.counts(),
            None => FAULT_FS_CTRL.required("FaultFsCtrl").counts(),
        }
    }
}

pub struct FaultFsCtrlMem {
    state: std::sync::Arc<rt::sync::Mutex<ReadFaultState>>,
}
impl FaultFsCtrlMem {
    pub fn provide() -> rt::service::Provided {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(ReadFaultState {
            fail_open: false,
            fail_on_read: 0,
            kind: ReadFaultKind::Denied,
            chunks: Vec::new(),
            opens: 0,
            closes: 0,
            reads: 0,
        }));
        let layer = std::sync::Arc::new(Self { state });
        FAULT_FS_CTRL.provide(layer)
    }
}
impl FaultFsCtrl for FaultFsCtrlMem {
    fn arm(&self, fail_open: bool, fail_on_read: u64, kind: ReadFaultKind, chunks: Vec<Vec<u8>>) {
        let mut box_chunks: Vec<Vec<Vec<u8>>> = vec![chunks];
        (|s: &mut ReadFaultState| -> () {
            s.fail_open = fail_open;
            s.fail_on_read = fail_on_read;
            s.kind = kind;
            s.chunks = match box_chunks.pop().ok_or(NotFound {}) {
                Ok(v) => v,
                Err(NotFound {}) => Vec::new(),
            };
            s.opens = 0;
            s.closes = 0;
            s.reads = 0;
        })(&mut *self.state.lock());
    }
    fn should_fail_open(&self) -> Option<ReadFaultKind> {
        (|s: &mut ReadFaultState| if s.fail_open { Some(s.kind) } else { None })(
            &mut *self.state.lock(),
        )
    }
    fn next_read(&self) -> Result<Vec<u8>, ReadFaultKind> {
        (|s: &mut ReadFaultState| -> Result<Vec<u8>, ReadFaultKind> {
            s.reads += 1;
            if s.fail_on_read != 0 && s.reads == s.fail_on_read {
                Err(s.kind)
            } else {
                let idx: u64 = s.reads - 1;
                if idx < s.chunks.len() as u64 {
                    Ok(rt::clone_vec(&s.chunks[idx as usize]))
                } else {
                    Ok(Vec::new())
                }
            }
        })(&mut *self.state.lock())
    }
    fn note_open(&self) {
        (|s: &mut ReadFaultState| -> () {
            s.opens += 1;
        })(&mut *self.state.lock());
    }
    fn note_close(&self) {
        (|s: &mut ReadFaultState| -> () {
            s.closes += 1;
        })(&mut *self.state.lock());
    }
    fn counts(&self) -> (u64, u64, u64) {
        (|s: &mut ReadFaultState| (s.opens, s.closes, s.reads))(&mut *self.state.lock())
    }
}

pub struct FaultFs;
impl FaultFs {
    pub fn provide() -> rt::service::Provided {
        rt::sys::FS.provide_fixed(&(&Self as &dyn rt::sys::Fs))
    }
}
impl rt::sys::Fs for FaultFs {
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
    fn read_some(&self, _fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        match fault_fs_ctrl::next_read() {
            Ok(chunk) => {
                let n: u64 = chunk.len() as u64;
                if n > 0 {
                    rt::push_bytes(into, &chunk);
                }
                Ok(n)
            }
            Err(k) => Err(rt::sys::io(fault_io_kind(k), "")),
        }
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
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
        fault_fs_ctrl::note_close();
        rt::sys::fs::close(fd)
    }
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        if let Some(k) = fault_fs_ctrl::should_fail_open() {
            return Err(rt::sys::io(fault_io_kind(k), &path.display_safe()));
        }
        let fd: Fd = rt::sys::fs::open_mode_os(path, how, mode)?;
        fault_fs_ctrl::note_open();
        Ok(fd)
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
fn nested_ignore_dirs_publish_and_resolve_digbank_across_child_subtrees_without_leaking_to_siblings_or_parent()
 {
    rt::testing::check(|| {
        let _layer_79 = rt::sys::SystemFs::provide();
        let _layer_80 = rt::sys::SystemEnv::provide();
        let _layer_81 = rt::sys::stdio::Capture::provide();

        let dir: Str = fresh_dir("digbank")?;
        let end_78__ = 'defer_78: {
            match rt::sys::fs::make_dir_all(&rt::text(&[&dir, &"/a/sub/deep"])) {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match rt::sys::fs::make_dir_all(&rt::text(&[&dir, &"/a/other/c1"])) {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match rt::sys::fs::make_dir_all(&rt::text(&[&dir, &"/a/other/c2"])) {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match rt::sys::fs::make_dir_all(&rt::text(&[&dir, &"/sibling/nested"])) {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/root.go"]), "package root\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/a/.gitignore"]), "*.go\n!keep.go\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/a/top.go"]), "package top\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/a/keep.go"]), "package keep\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/a/sub/.ignore"]), "*.py\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/a/sub/child.go"]), "package child\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/a/sub/keep.go"]), "package keep\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/a/sub/child.rs"]), "fn child() {}\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/a/sub/deep/leaf.go"]), "package leaf\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/a/sub/deep/drop.py"]), "x = 1\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/a/sub/deep/leaf.rs"]), "fn leaf() {}\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/a/other/skip.go"]), "package skip\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/a/other/stay.py"]), "y = 2\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/a/other/c1/drop1.go"]), "package d1\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/a/other/c2/drop2.go"]), "package d2\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/sibling/sib.go"]), "package sib\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(&rt::text(&[&dir, &"/sibling/sib.py"]), "z = 3\n") {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            match write_str(
                &rt::text(&[&dir, &"/sibling/nested/nest.go"]),
                "package nest\n",
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            let serial: Options = match parse_args(&vec![
                Str::lit("--json"),
                Str::lit("--files"),
                Str::lit("--sort"),
                Str::lit("name"),
                Str::lit("-j"),
                Str::lit("1"),
                dir.clone(),
            ]) {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            let parallel: Options = match parse_args(&vec![
                Str::lit("--json"),
                Str::lit("--files"),
                Str::lit("--sort"),
                Str::lit("name"),
                Str::lit("-j"),
                Str::lit("4"),
                dir.clone(),
            ]) {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            let mut out_s: Bytes = Bytes::new();
            let mut out_p: Bytes = Bytes::new();
            assert_eq!(execute(&serial, &mut out_s), 0);
            assert_eq!(execute(&parallel, &mut out_p), 0);
            assert!(&out_s == &out_p);
            assert_eq!(
                &*(match rt::sys::stdio::Capture::stderr_text() {
                    Ok(v) => v,
                    Err(e) => break 'defer_78 Err(e.into()),
                }),
                ""
            );
            let doc: Value = match rt::json::decode::<Value>(
                &(match bytes_to_str(&out_p) {
                    Ok(v) => v,
                    Err(e) => break 'defer_78 Err(e.into()),
                }),
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            assert_eq!(
                match json_u64(
                    &(match doc.get("total") {
                        Ok(v) => v,
                        Err(e) => break 'defer_78 Err(e.into()),
                    }),
                    "files"
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_78 Err(e.into()),
                },
                9
            );
            let paths: Vec<Str> = match json_report_paths(&doc) {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            assert_eq!(paths.len() as u64, 9);
            assert!(has_path(&paths, "root.go"));
            assert!(has_path(&paths, "a/keep.go"));
            assert!(has_path(&paths, "a/sub/keep.go"));
            assert!(has_path(&paths, "a/sub/child.rs"));
            assert!(has_path(&paths, "a/sub/deep/leaf.rs"));
            assert!(has_path(&paths, "a/other/stay.py"));
            assert!(has_path(&paths, "sibling/sib.go"));
            assert!(has_path(&paths, "sibling/sib.py"));
            assert!(has_path(&paths, "sibling/nested/nest.go"));
            assert!(!has_path(&paths, "a/top.go"));
            assert!(!has_path(&paths, "a/sub/child.go"));
            assert!(!has_path(&paths, "a/sub/deep/leaf.go"));
            assert!(!has_path(&paths, "a/sub/deep/drop.py"));
            assert!(!has_path(&paths, "a/other/skip.go"));
            let no_ig: Options = match parse_args(&vec![
                Str::lit("--json"),
                Str::lit("--no-ignore"),
                Str::lit("-j"),
                Str::lit("4"),
                dir.clone(),
            ]) {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            let mut out_n: Bytes = Bytes::new();
            assert_eq!(execute(&no_ig, &mut out_n), 0);
            let doc_n: Value = match rt::json::decode::<Value>(
                &(match bytes_to_str(&out_n) {
                    Ok(v) => v,
                    Err(e) => break 'defer_78 Err(e.into()),
                }),
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_78 Err(e.into()),
            };
            assert_eq!(
                match json_u64(
                    &(match doc_n.get("total") {
                        Ok(v) => v,
                        Err(e) => break 'defer_78 Err(e.into()),
                    }),
                    "files"
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_78 Err(e.into()),
                },
                16
            );
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&dir);
        end_78__
    });
}

#[test]
fn count_fd_grows_undersized_buffers_and_streams_256_kib_bom_crlf_block_comment_and_utf_8_boundaries()
 {
    rt::testing::check(|| {
        {
            let _layer_85 = rt::sys::SystemEnv::provide();
            let _layer_86 = rt::sys::SystemFs::provide();

            let dir: Str = fresh_dir("count_fd")?;
            let end_82__ = 'defer_82: {
                let sp: LangSpec = spec_of("a.rs");
                // 1. >300 KiB file with leading UTF-8 BOM, CRLF split across 256 KiB, comments, blanks, and code.
                let p_crlf: Str = rt::text(&[&dir, &"/bom_crlf.blood"]);
                let mut d_crlf: Bytes = Bytes::with_capacity(310000);
                rt::push_bytes(&mut d_crlf, &[0xef, 0xbb, 0xbf]);
                rt::push_bytes(&mut d_crlf, "// bom header\r\n\r\n".as_bytes());
                for _i in 0..14560u64 {
                    rt::push_bytes(&mut d_crlf, "let x = 1 // note\n".as_bytes());
                }
                rt::push_bytes(&mut d_crlf, "let pad = \"".as_bytes());
                push_repeat(&mut d_crlf, 97, 31);
                rt::push_bytes(&mut d_crlf, "\"\r\n".as_bytes());
                assert_eq!(d_crlf.len() as u64, READ_CHUNK + 1);
                assert_eq!(d_crlf[(READ_CHUNK - 1) as usize], 13);
                assert_eq!(d_crlf[READ_CHUNK as usize], 10);
                rt::push_bytes(
                    &mut d_crlf,
                    "// after crlf\r\n   \t\r\n/* open\n\n   close */\n".as_bytes(),
                );
                for _i in 0..4000u64 {
                    rt::push_bytes(&mut d_crlf, "let y = 2\n".as_bytes());
                }
                assert!(d_crlf.len() > 300000);
                match write_bytes(&p_crlf, &d_crlf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                let mut b_zero: Bytes = Bytes::new();
                assert_eq!(b_zero.capacity() as u64, 0);
                let got_zero: Option<Counts> = match count_fd_file(&p_crlf, sp, &mut b_zero) {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                assert!(b_zero.capacity() as u64 >= READ_CHUNK);
                let mut rbuf: Bytes = Bytes::with_capacity(READ_CHUNK as usize);
                assert_eq!(rbuf.capacity() as u64, READ_CHUNK);
                let got_crlf: Option<Counts> = match count_fd_file(&p_crlf, sp, &mut rbuf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                assert!(got_zero == got_crlf);
                assert!(got_crlf == count_bytes(&d_crlf, sp));
                match got_crlf {
                    Some(c) => {
                        assert!(
                            c.files == 1
                                && c.lines == 18568
                                && c.code == 18561
                                && c.comments == 4
                                && c.blanks == 3
                                && c.bytes == d_crlf.len() as u64
                        );
                    }
                    None => {
                        assert!(false);
                    }
                }
                // 2. Undersized non-empty buffer (cap < READ_CHUNK) and exact READ_CHUNK buffer with BOM and `*/` split across 256 KiB.
                let p_blk_bom: Str = rt::text(&[&dir, &"/bom_blk.blood"]);
                let mut d_blk_bom: Bytes = Bytes::with_capacity(262300);
                rt::push_bytes(&mut d_blk_bom, &[0xef, 0xbb, 0xbf]);
                rt::push_bytes(&mut d_blk_bom, "/*".as_bytes());
                push_repeat(&mut d_blk_bom, 97, 262138);
                rt::push_bytes(&mut d_blk_bom, "*/\nlet after = 1\n// tail\n".as_bytes());
                assert_eq!(d_blk_bom[(READ_CHUNK - 1) as usize], 42);
                assert_eq!(d_blk_bom[READ_CHUNK as usize], 47);
                match write_bytes(&p_blk_bom, &d_blk_bom) {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                let mut tiny: Bytes = Bytes::with_capacity(16);
                rt::push_bytes(&mut tiny, "stale".as_bytes());
                assert!((tiny.capacity() as u64) < READ_CHUNK);
                let got_tiny: Option<Counts> = match count_fd_file(&p_blk_bom, sp, &mut tiny) {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                assert!(tiny.capacity() as u64 >= READ_CHUNK);
                rbuf = Bytes::with_capacity(READ_CHUNK as usize);
                assert_eq!(rbuf.capacity() as u64, READ_CHUNK);
                let got_bb: Option<Counts> = match count_fd_file(&p_blk_bom, sp, &mut rbuf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                assert!(got_tiny == got_bb);
                assert!(got_bb == count_bytes(&d_blk_bom, sp));
                match got_bb {
                    Some(c) => {
                        assert!(
                            c.lines == 3
                                && c.comments == 2
                                && c.code == 1
                                && c.blanks == 0
                                && c.bytes == d_blk_bom.len() as u64
                        );
                    }
                    None => {
                        assert!(false);
                    }
                }
                // 3. Exact 256 KiB buffer clears stale data and defers `*/` across the first partial chunk.
                let p_blk: Str = rt::text(&[&dir, &"/raw_blk.blood"]);
                let mut d_blk: Bytes = Bytes::with_capacity(262300);
                rt::push_bytes(&mut d_blk, "/*".as_bytes());
                push_repeat(&mut d_blk, 97, 262141);
                rt::push_bytes(&mut d_blk, "*/\n// mid\n\nlet ok = 1\n".as_bytes());
                assert_eq!(d_blk[(READ_CHUNK - 1) as usize], 42);
                assert_eq!(d_blk[READ_CHUNK as usize], 47);
                match write_bytes(&p_blk, &d_blk) {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                rbuf = Bytes::with_capacity(READ_CHUNK as usize);
                rt::push_bytes(&mut rbuf, "// leftover\n".as_bytes());
                assert_eq!(rbuf.capacity() as u64, READ_CHUNK);
                let got_b: Option<Counts> = match count_fd_file(&p_blk, sp, &mut rbuf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                assert!(got_b == count_bytes(&d_blk, sp));
                match got_b {
                    Some(c) => {
                        assert!(
                            c.lines == 4
                                && c.comments == 2
                                && c.blanks == 1
                                && c.code == 1
                                && c.bytes == d_blk.len() as u64
                        );
                    }
                    None => {
                        assert!(false);
                    }
                }
                // Reusing a grown (>256 KiB) buffer also clears stale bytes cleanly.
                assert!(rbuf.capacity() as u64 > READ_CHUNK);
                rt::push_bytes(&mut rbuf, "// stale oversized\n".as_bytes());
                assert!(
                    (match count_fd_file(&p_blk, sp, &mut rbuf) {
                        Ok(v) => v,
                        Err(e) => break 'defer_82 Err(e.into()),
                    }) == got_b
                );
                // 4. BOM + 4-byte UTF-8 sequence split 2+2 across the 256 KiB chunk boundary.
                let p_utf8: Str = rt::text(&[&dir, &"/bom_utf8.blood"]);
                let mut d_utf8: Bytes = Bytes::with_capacity(262300);
                rt::push_bytes(&mut d_utf8, &[0xef, 0xbb, 0xbf]);
                rt::push_bytes(&mut d_utf8, "let s = \"".as_bytes());
                push_repeat(&mut d_utf8, 97, 262130);
                rt::push_bytes(&mut d_utf8, &[0xf0, 0x9f, 0x94, 0xa5]);
                rt::push_bytes(&mut d_utf8, "\"\n// ".as_bytes());
                rt::push_bytes(&mut d_utf8, &[0xe4, 0xb8, 0xad]);
                rt::push_byte(&mut d_utf8, 10);
                assert_eq!(d_utf8[(READ_CHUNK - 1) as usize], 0x9f);
                assert_eq!(d_utf8[READ_CHUNK as usize], 0x94);
                match write_bytes(&p_utf8, &d_utf8) {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                rbuf = Bytes::with_capacity(READ_CHUNK as usize);
                assert_eq!(rbuf.capacity() as u64, READ_CHUNK);
                let got_u: Option<Counts> = match count_fd_file(&p_utf8, sp, &mut rbuf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                assert!(got_u == count_bytes(&d_utf8, sp));
                match got_u {
                    Some(c) => {
                        assert!(
                            c.lines == 2
                                && c.code == 1
                                && c.comments == 1
                                && c.blanks == 0
                                && c.bytes == d_utf8.len() as u64
                        );
                    }
                    None => {
                        assert!(false);
                    }
                }
                // 5. Empty, BOM-only, small BOM fast path, and >256 KiB trailing-NUL binary detection.
                let p_empty: Str = rt::text(&[&dir, &"/empty.blood"]);
                let p_bom: Str = rt::text(&[&dir, &"/bom_only.blood"]);
                let p_small: Str = rt::text(&[&dir, &"/small_bom.blood"]);
                let p_nul: Str = rt::text(&[&dir, &"/late_nul.blood"]);
                match write_bytes(&p_empty, b"") {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                match write_bytes(&p_bom, &[0xef, 0xbb, 0xbf]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                match write_bytes(&p_small, &[0xef, 0xbb, 0xbf, 47, 47, 32, 99, 10, 120, 10]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                rt::push_byte(&mut d_utf8, 0);
                match write_bytes(&p_nul, &d_utf8) {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                assert!(
                    (match count_fd_file(&p_empty, sp, &mut rbuf) {
                        Ok(v) => v,
                        Err(e) => break 'defer_82 Err(e.into()),
                    }) == (Some(Counts {
                        files: 1,
                        lines: 0,
                        blanks: 0,
                        comments: 0,
                        code: 0,
                        bytes: 0
                    }))
                );
                assert!(
                    (match count_fd_file(&p_bom, sp, &mut rbuf) {
                        Ok(v) => v,
                        Err(e) => break 'defer_82 Err(e.into()),
                    }) == (Some(Counts {
                        files: 1,
                        lines: 0,
                        blanks: 0,
                        comments: 0,
                        code: 0,
                        bytes: 3
                    }))
                );
                assert!(
                    (match count_fd_file(&p_small, sp, &mut rbuf) {
                        Ok(v) => v,
                        Err(e) => break 'defer_82 Err(e.into()),
                    }) == (Some(Counts {
                        files: 1,
                        lines: 2,
                        blanks: 0,
                        comments: 1,
                        code: 1,
                        bytes: 10
                    }))
                );
                rbuf = Bytes::with_capacity(READ_CHUNK as usize);
                assert_eq!(rbuf.capacity() as u64, READ_CHUNK);
                assert!(matches!(
                    match count_fd_file(&p_nul, sp, &mut rbuf) {
                        Ok(v) => v,
                        Err(e) => break 'defer_82 Err(e.into()),
                    },
                    None
                ));
                // 6. Unreadable descriptor errors propagate cleanly as Errno.
                let wfd: Fd = match rt::os::open(&p_empty, rt::os::O_WRONLY, 0) {
                    Ok(v) => v,
                    Err(e) => break 'defer_82 Err(e.into()),
                };
                let _wfd_guard = Scoped::new(wfd, rt::os::close_quiet);
                let wres: Result<Option<Counts>, Errno> = count_fd(wfd, sp, &mut rbuf);
                assert!(matches!(wres, Err(Errno { code }) if ({
                code == libc::EBADF
                })));
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_82__
        }
    });
}

#[test]
fn walk_skips_in_tree_source_directory_dangling_and_cyclic_symlinks_while_root_symlinks_follow_and_loops_fail_exit_2()
 {
    rt::testing::check(|| {
        {
            let _layer_89 = rt::sys::SystemFs::provide();
            let _layer_90 = rt::sys::SystemEnv::provide();
            let _layer_91 = rt::sys::stdio::Capture::provide();

            let dir: Str = fresh_dir("symlinks")?;
            let end_87__ = 'defer_87: {
                match rt::sys::fs::make_dir_all(&rt::text(&[&dir, &"/outside"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&dir, &"/outside_dir"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&dir, &"/tree/sub"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match write_str(&rt::text(&[&dir, &"/outside/ext.rs"]), "fn ext() {}\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match write_str(
                    &rt::text(&[&dir, &"/outside_dir/deep.rs"]),
                    "fn deep() {}\n",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match write_str(&rt::text(&[&dir, &"/tree/real.rs"]), "fn real() {}\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match write_str(&rt::text(&[&dir, &"/tree/sub/in.rs"]), "fn inside() {}\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/tree/real.rs"]),
                    &rt::text(&[&dir, &"/tree/link_in.rs"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/outside/ext.rs"]),
                    &rt::text(&[&dir, &"/tree/link_out.rs"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/outside_dir"]),
                    &rt::text(&[&dir, &"/tree/link_dir"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/tree/missing.rs"]),
                    &rt::text(&[&dir, &"/tree/dangling.rs"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/outside/ext.rs"]),
                    &rt::text(&[&dir, &"/tree/.hidden_link.rs"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/tree/self_loop"]),
                    &rt::text(&[&dir, &"/tree/self_loop"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/tree"]),
                    &rt::text(&[&dir, &"/tree/sub/back"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/tree/cyc_b"]),
                    &rt::text(&[&dir, &"/tree/cyc_a"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/tree/cyc_a"]),
                    &rt::text(&[&dir, &"/tree/cyc_b"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/tree/.git"]),
                    &rt::text(&[&dir, &"/tree/.git"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                let tree_modes: [Vec<Str>; 2] = [
                    vec![
                        Str::lit("--json"),
                        Str::lit("--files"),
                        Str::lit("-j"),
                        Str::lit("1"),
                        rt::text(&[&dir, &"/tree"]),
                    ],
                    vec![
                        Str::lit("--json"),
                        Str::lit("--files"),
                        Str::lit("--no-ignore"),
                        Str::lit("--hidden"),
                        Str::lit("-j"),
                        Str::lit("4"),
                        rt::text(&[&dir, &"/tree"]),
                    ],
                ];
                let mut out: Bytes = Bytes::new();
                for mi in 0..2u64 {
                    out.clear();
                    rt::sys::stdio::Capture::clear_stderr();
                    let opts: Options = match parse_args(&tree_modes[mi as usize]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_87 Err(e.into()),
                    };
                    assert_eq!(execute(&opts, &mut out), 0);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        }),
                        ""
                    );
                    let doc: Value = match rt::json::decode::<Value>(
                        &(match bytes_to_str(&out) {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        }),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_87 Err(e.into()),
                    };
                    assert_eq!(
                        match json_u64(
                            &(match doc.get("total") {
                                Ok(v) => v,
                                Err(e) => break 'defer_87 Err(e.into()),
                            }),
                            "files"
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        },
                        2
                    );
                    let paths: Vec<Str> = match json_report_paths(&doc) {
                        Ok(v) => v,
                        Err(e) => break 'defer_87 Err(e.into()),
                    };
                    assert!(has_path(&paths, "real.rs") && has_path(&paths, "sub/in.rs"));
                }
                // Explicit symlink roots follow their target; cyclic and dangling roots exit 2 with diagnostics.
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/outside/ext.rs"]),
                    &rt::text(&[&dir, &"/root_file.rs"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/tree"]),
                    &rt::text(&[&dir, &"/root_dir"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/root_loop"]),
                    &rt::text(&[&dir, &"/root_loop"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/no_target.rs"]),
                    &rt::text(&[&dir, &"/root_dead.rs"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_87 Err(e.into()),
                };
                out.clear();
                rt::sys::stdio::Capture::clear_stderr();
                assert_eq!(
                    execute(
                        &(match parse_args(&vec![
                            Str::lit("--json"),
                            rt::text(&[&dir, &"/root_file.rs"])
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        }),
                        &mut out
                    ),
                    0
                );
                assert_eq!(
                    &*(match rt::sys::stdio::Capture::stderr_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_87 Err(e.into()),
                    }),
                    ""
                );
                assert_eq!(
                    match json_u64(
                        &(match (match rt::json::decode::<Value>(
                            &(match bytes_to_str(&out) {
                                Ok(v) => v,
                                Err(e) => break 'defer_87 Err(e.into()),
                            })
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        })
                        .get("total")
                        {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        }),
                        "files"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_87 Err(e.into()),
                    },
                    1
                );
                out.clear();
                rt::sys::stdio::Capture::clear_stderr();
                assert_eq!(
                    execute(
                        &(match parse_args(&vec![
                            Str::lit("--json"),
                            rt::text(&[&dir, &"/root_dir"])
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        }),
                        &mut out
                    ),
                    0
                );
                assert_eq!(
                    &*(match rt::sys::stdio::Capture::stderr_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_87 Err(e.into()),
                    }),
                    ""
                );
                assert_eq!(
                    match json_u64(
                        &(match (match rt::json::decode::<Value>(
                            &(match bytes_to_str(&out) {
                                Ok(v) => v,
                                Err(e) => break 'defer_87 Err(e.into()),
                            })
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        })
                        .get("total")
                        {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        }),
                        "files"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_87 Err(e.into()),
                    },
                    2
                );
                out.clear();
                rt::sys::stdio::Capture::clear_stderr();
                assert_eq!(
                    execute(
                        &(match parse_args(&vec![
                            Str::lit("--json"),
                            rt::text(&[&dir, &"/root_loop"])
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        }),
                        &mut out
                    ),
                    2
                );
                assert!(
                    (match rt::sys::stdio::Capture::stderr_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_87 Err(e.into()),
                    })
                    .contains("root_loop")
                );
                assert_eq!(
                    match json_u64(
                        &(match (match rt::json::decode::<Value>(
                            &(match bytes_to_str(&out) {
                                Ok(v) => v,
                                Err(e) => break 'defer_87 Err(e.into()),
                            })
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        })
                        .get("total")
                        {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        }),
                        "files"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_87 Err(e.into()),
                    },
                    0
                );
                out.clear();
                rt::sys::stdio::Capture::clear_stderr();
                assert_eq!(
                    execute(
                        &(match parse_args(&vec![
                            Str::lit("--json"),
                            rt::text(&[&dir, &"/root_dead.rs"])
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        }),
                        &mut out
                    ),
                    2
                );
                assert!(
                    (match rt::sys::stdio::Capture::stderr_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_87 Err(e.into()),
                    })
                    .contains("root_dead.rs")
                );
                assert_eq!(
                    match json_u64(
                        &(match (match rt::json::decode::<Value>(
                            &(match bytes_to_str(&out) {
                                Ok(v) => v,
                                Err(e) => break 'defer_87 Err(e.into()),
                            })
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        })
                        .get("total")
                        {
                            Ok(v) => v,
                            Err(e) => break 'defer_87 Err(e.into()),
                        }),
                        "files"
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_87 Err(e.into()),
                    },
                    0
                );
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_87__
        }
    });
}

#[test]
fn count_root_file_keeps_path_and_closes_fd_on_open_first_read_second_read_and_mid_stream_fs_errors()
 {
    rt::testing::check(|| {
        {
            let _layer_96 = rt::sys::MemFs::provide();

            rt::sys::fs::write("/f.rs", &Vec::new())?;
            {
                let _layer_92 = FaultFsCtrlMem::provide();
                let _layer_93 = FaultFs::provide();
                let _layer_94 = rt::sys::env::Test::provide();
                let _layer_95 = rt::sys::stdio::Capture::provide();

                let p: OsPath = rt::OsPath::from_str("/f.rs");
                let mut rbuf: Bytes = Bytes::new();
                // Open failure (PermissionDenied).
                fault_fs_ctrl::arm(true, 0, ReadFaultKind::Denied, Vec::new());
                let mut r1: Results = Results::empty();
                count_root_file(&p, LangId::Rust, true, &mut rbuf, &mut r1);
                assert!(
                    r1.diagnostics.len() == 1
                        && r1.diagnostics[0].message == "/f.rs: Permission denied"
                );
                assert!(r1.totals[LangId::Rust.index() as usize].files == 0 && r1.rows.is_empty());
                assert!(fault_fs_ctrl::counts() == (0, 0, 0));
                // First-read failure with empty IoError.path (matching SystemFs.read_some).
                fault_fs_ctrl::arm(false, 1, ReadFaultKind::Eio, Vec::new());
                let mut r2: Results = Results::empty();
                count_root_file(&p, LangId::Rust, true, &mut rbuf, &mut r2);
                assert!(
                    r2.diagnostics.len() == 1
                        && r2.diagnostics[0].message == "/f.rs: Input/output error"
                );
                assert!(r2.totals[LangId::Rust.index() as usize].files == 0 && r2.rows.is_empty());
                assert!(fault_fs_ctrl::counts() == (1, 1, 1));
                // Second-read failure after a partial first chunk.
                fault_fs_ctrl::arm(
                    false,
                    2,
                    ReadFaultKind::Denied,
                    vec!["fn a() {}\n".as_bytes().to_vec()],
                );
                let mut r3: Results = Results::empty();
                count_root_file(&p, LangId::Rust, true, &mut rbuf, &mut r3);
                assert!(
                    r3.diagnostics.len() == 1
                        && r3.diagnostics[0].message == "/f.rs: Permission denied"
                );
                assert!(r3.totals[LangId::Rust.index() as usize].files == 0 && r3.rows.is_empty());
                assert!(fault_fs_ctrl::counts() == (1, 1, 2));
                // Mid-stream loop failure after a 1-byte-at-a-time UTF-8 BOM.
                fault_fs_ctrl::arm(
                    false,
                    4,
                    ReadFaultKind::Eio,
                    vec![vec![0xef], vec![0xbb], vec![0xbf, 47, 47, 32, 99, 10]],
                );
                let mut r4: Results = Results::empty();
                count_root_file(&p, LangId::Rust, true, &mut rbuf, &mut r4);
                assert!(
                    r4.diagnostics.len() == 1
                        && r4.diagnostics[0].message == "/f.rs: Input/output error"
                );
                assert!(r4.totals[LangId::Rust.index() as usize].files == 0 && r4.rows.is_empty());
                assert!(fault_fs_ctrl::counts() == (1, 1, 4));
                // Split BOM completes cleanly when no error fires.
                fault_fs_ctrl::arm(
                    false,
                    0,
                    ReadFaultKind::Eio,
                    vec![
                        vec![0xef],
                        vec![0xbb],
                        vec![0xbf],
                        "// c\nfn ok() {}\n".as_bytes().to_vec(),
                    ],
                );
                let mut r5: Results = Results::empty();
                count_root_file(&p, LangId::Rust, true, &mut rbuf, &mut r5);
                assert_eq!(r5.diagnostics.len() as u64, 0);
                assert!(
                    r5.totals[LangId::Rust.index() as usize]
                        == (Counts {
                            files: 1,
                            lines: 2,
                            blanks: 0,
                            comments: 1,
                            code: 1,
                            bytes: 19
                        })
                );
                assert!(r5.rows.len() == 1 && r5.rows[0].path == "/f.rs");
                assert!(fault_fs_ctrl::counts() == (1, 1, 5));
                // End-to-end execute emits the diagnostic with the path and returns exit 2.
                fault_fs_ctrl::arm(false, 1, ReadFaultKind::Eio, Vec::new());
                rt::sys::stdio::Capture::clear_stderr();
                let mut out: Bytes = Bytes::new();
                assert_eq!(
                    execute(
                        &parse_args(&vec![
                            Str::lit("--json"),
                            Str::lit("--no-ignore"),
                            Str::lit("/f.rs")
                        ])?,
                        &mut out
                    ),
                    2
                );
                assert!(
                    rt::sys::stdio::Capture::stderr_text()?
                        .contains("hloc: /f.rs: Input/output error")
                );
                assert_eq!(
                    json_u64(
                        &rt::json::decode::<Value>(&bytes_to_str(&out)?)?.get("total")?,
                        "files"
                    )?,
                    0
                );
                assert!(fault_fs_ctrl::counts() == (1, 1, 1));
                Ok(())
            }
        }
    });
}

#[test]
fn count_kept_open_list_and_digbank_release_handle_errors_cleanly_without_dropping_siblings_or_leaking()
 {
    rt::testing::check(|| {
        {
            let _layer_101 = rt::sys::SystemFs::provide();
            let _layer_102 = rt::sys::SystemEnv::provide();
            let _layer_103 = rt::sys::SystemProcess::provide();
            let _layer_104 = rt::sys::stdio::Capture::provide();

            let dir: Str = fresh_dir("io_errs")?;
            let end_97__ = 'defer_97: {
                match rt::sys::fs::make_dir_all(&rt::text(&[&dir, &"/as_dir.rs"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&dir, &"/sub/keep"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                match write_str(&rt::text(&[&dir, &"/ok.rs"]), "fn ok() {}\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                match write_str(&rt::text(&[&dir, &"/sub/.gitignore"]), "*.go\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                match write_str(&rt::text(&[&dir, &"/sub/plain.txt"]), "hi\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                match write_str(&rt::text(&[&dir, &"/sub/keep/a.rs"]), "fn a() {}\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                match write_str(&rt::text(&[&dir, &"/sub/keep/skip.go"]), "package skip\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&dir, &"/sub/keep"]),
                    &rt::text(&[&dir, &"/sub/dir_link"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                let (root_cstr, cfg) = match test_walk_cfg(&dir.clone(), false) {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                let root_dir: DirFd = match rt::DirFd::open_dir(&dir.clone()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                let mut root_dir_scope = Scoped::new(root_dir, rt::DirFd::close_quiet);
                let root_dir = &mut *root_dir_scope;
                // count_kept: ENOENT on open and EISDIR on read_from_fd both record diagnostics and keep ok.rs.
                let mut names: Bytes = Bytes::new();
                let off0: u32 = names.len() as u64 as u32;
                rt::push_bytes(&mut names, "missing.rs".as_bytes());
                rt::push_byte(&mut names, 0);
                let off1: u32 = names.len() as u64 as u32;
                rt::push_bytes(&mut names, "as_dir.rs".as_bytes());
                rt::push_byte(&mut names, 0);
                let off2: u32 = names.len() as u64 as u32;
                rt::push_bytes(&mut names, "ok.rs".as_bytes());
                rt::push_byte(&mut names, 0);
                let rs_idx: u8 = LangId::Rust.index() as u8;
                let kept: [KeptFile; 3] = [
                    KeptFile {
                        off: off0,
                        len: 10,
                        idx: rs_idx,
                    },
                    KeptFile {
                        off: off1,
                        len: 9,
                        idx: rs_idx,
                    },
                    KeptFile {
                        off: off2,
                        len: 5,
                        idx: rs_idx,
                    },
                ];
                let mut rbuf: Bytes = Bytes::new();
                let mut kres: Results = Results::empty();
                count_kept(
                    cfg,
                    root_dir,
                    &root_cstr,
                    &names,
                    &kept[..],
                    &mut rbuf,
                    &mut kres,
                );
                assert_eq!(kres.totals[LangId::Rust.index() as usize].files, 1);
                assert!(kres.rows.len() == 1 && kres.rows[0].path == "ok.rs");
                assert_eq!(kres.diagnostics.len() as u64, 2);
                assert_eq!(
                    &*kres.diagnostics[0].message,
                    &*rt::text(&[&dir, &"/missing.rs: No such file or directory"])
                );
                assert_eq!(
                    &*kres.diagnostics[1].message,
                    &*rt::text(&[&dir, &"/as_dir.rs: Is a directory"])
                );
                // open_list: missing dir, regular file, and dir symlink return Errno; valid dir returns Ok.
                let mut wbuf: WorkerBuf = WorkerBuf {
                    dent: Bytes::new(),
                    names: Bytes::new(),
                    items: Vec::new(),
                    read_buf: Bytes::new(),
                    ig_scratch: heme_walk::EntryScratch::new(),
                    subs: Vec::new(),
                    kept: Vec::new(),
                };
                let r_miss = open_list(
                    root_dir,
                    &heme_walk::join_path_cstr(&root_cstr, b"no_such"),
                    cfg,
                    &mut wbuf,
                );
                assert!(
                    (match r_miss {
                        Err(code) => code == libc::ENOENT,
                        Ok((d, _)) => {
                            rt::DirFd::close_quiet(d);
                            false
                        }
                    })
                );
                let r_file = open_list(
                    root_dir,
                    &heme_walk::join_path_cstr(&root_cstr, b"sub/plain.txt"),
                    cfg,
                    &mut wbuf,
                );
                assert!(
                    (match r_file {
                        Err(code) => code == libc::ENOTDIR,
                        Ok((d, _)) => {
                            rt::DirFd::close_quiet(d);
                            false
                        }
                    })
                );
                let r_sym = open_list(
                    root_dir,
                    &heme_walk::join_path_cstr(&root_cstr, b"sub/dir_link"),
                    cfg,
                    &mut wbuf,
                );
                assert!(
                    (match r_sym {
                        Err(code) => code == libc::ELOOP || code == libc::ENOTDIR,
                        Ok((d, _)) => {
                            rt::DirFd::close_quiet(d);
                            false
                        }
                    })
                );
                let r_ok = open_list(
                    root_dir,
                    &heme_walk::join_path_cstr(&root_cstr, b"sub/keep"),
                    cfg,
                    &mut wbuf,
                );
                assert!(
                    (match r_ok {
                        Ok((d, _)) => {
                            rt::DirFd::close_quiet(d);
                            true
                        }
                        Err(_) => false,
                    })
                );
                // run_worker releases DigBank handles on failed open_list and resolves them on valid siblings.
                let pool: Pool = Pool {
                    ch: rt::Channel::<RawDirJob>::unbounded(),
                    live: rt::Atomic::<u64>::new(2),
                    dig_mx: rt::Mutex::new(heme_walk::DigBank::new()),
                };
                let dig_id: u64 =
                    heme_walk::publish_dig(&pool.dig_mx, heme_walk::DirIgnore::root(true), 2);
                assert!(dig_id != 0);
                let _ = pool.ch.send(RawDirJob {
                    path_cstr: heme_walk::join_path_cstr(&root_cstr, b"sub/gone"),
                    depth: 2,
                    dig_id,
                });
                let _ = pool.ch.send(RawDirJob {
                    path_cstr: heme_walk::join_path_cstr(&root_cstr, b"sub/keep"),
                    depth: 2,
                    dig_id,
                });
                let wres: Results = run_worker(
                    cfg,
                    root_dir,
                    &heme_walk::RootIgnore::empty(),
                    &[],
                    &pool,
                    wbuf,
                );
                assert_eq!(wres.diagnostics.len() as u64, 1);
                assert_eq!(
                    &*wres.diagnostics[0].message,
                    &*rt::text(&[&dir, &"/sub/gone: No such file or directory"])
                );
                assert_eq!(wres.totals[LangId::Rust.index() as usize].files, 1);
                let Pool {
                    ch: c2,
                    live: l2,
                    dig_mx: d2,
                } = pool;
                let _ = rt::Channel::<RawDirJob>::into_vec(c2);
                let _ = rt::Atomic::<u64>::into_inner(l2);
                let bank: heme_walk::DigBank = rt::Mutex::<heme_walk::DigBank>::into_inner(d2);
                assert_eq!(bank.live_slots(), 0);
                // Real chmod 000 dir and file during execute (non-root only) preserve readable files and exit 2.
                let locked_dir: Str = rt::text(&[&dir, &"/sub/locked_dir"]);
                let locked_file: Str = rt::text(&[&dir, &"/sub/locked.rs"]);
                match rt::sys::fs::make_dir_all(&locked_dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                match write_str(&rt::text(&[&locked_dir, &"/secret.rs"]), "fn secret() {}\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                match write_str(&locked_file, "fn locked() {}\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                let end_98__ = {
                    assert!(run_chmod("000", &locked_dir));
                    let end_99__ = 'defer_99: {
                        assert!(run_chmod("000", &locked_file));
                        let can_open: bool = match 'try_100: {
                            let fd: Fd = match rt::os::open(&locked_file, rt::os::O_RDONLY, 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_100 Err(e),
                            };
                            rt::os::close_quiet(fd);
                            Ok(true)
                        } {
                            Ok(v) => v,
                            Err(Errno { .. }) => false,
                        };
                        if !can_open {
                            let mut out: Bytes = Bytes::new();
                            rt::sys::stdio::Capture::clear_stderr();
                            assert_eq!(
                                execute(
                                    &(match parse_args(&vec![
                                        Str::lit("--json"),
                                        Str::lit("-j"),
                                        Str::lit("2"),
                                        dir.clone()
                                    ]) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_99 Err(e.into()),
                                    }),
                                    &mut out
                                ),
                                2
                            );
                            let err: Str = match rt::sys::stdio::Capture::stderr_text() {
                                Ok(v) => v,
                                Err(e) => break 'defer_99 Err(e.into()),
                            };
                            assert!(
                                err.contains(&*rt::text(&[&locked_file, &": Permission denied"]))
                            );
                            assert!(
                                err.contains(&*rt::text(&[&locked_dir, &": Permission denied"]))
                            );
                            assert_eq!(
                                match json_u64(
                                    &(match (match rt::json::decode::<Value>(
                                        &(match bytes_to_str(&out) {
                                            Ok(v) => v,
                                            Err(e) => break 'defer_99 Err(e.into()),
                                        })
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_99 Err(e.into()),
                                    })
                                    .get("total")
                                    {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_99 Err(e.into()),
                                    }),
                                    "files"
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_99 Err(e.into()),
                                },
                                2
                            );
                        };
                        Ok(())
                    };
                    let _ = run_chmod("644", &locked_file);
                    end_99__
                };
                let _ = run_chmod("755", &locked_dir);
                end_98__
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_97__
        }
    });
}

#[test]
fn apostrophes_markup_raw_quotes_yaml_indicators_and_code_level_escapes_do_not_leak_across_lines() {
    rt::testing::check(|| {
        // HTML & XML: apostrophes, unclosed quotes, and trailing backslash inside attributes.
        let h1: Counts = count_str("a.html", "<p>Don't</p>\n<!-- c -->\n");
        assert!(h1.lines == 2 && h1.code == 1 && h1.comments == 1);
        let h2: Counts = count_str("a.html", "<a title=\"x\\\">\n<!-- c -->\n");
        assert!(h2.lines == 2 && h2.code == 1 && h2.comments == 1);
        let h3: Counts = count_str("a.html", "<a title='x\\'>\n<!-- c -->\n");
        assert!(h3.lines == 2 && h3.code == 1 && h3.comments == 1);
        let h4: Counts = count_str(
            "a.html",
            "<!-- don't -->\n<a title=\"<!-- not a comment -->\">x</a>\n<!-- real -->\n",
        );
        assert!(h4.lines == 3 && h4.code == 1 && h4.comments == 2);
        let h5: Counts = count_str("a.html", "<p>Don't <!-- multi\nline -->\n</p>\n");
        assert!(h5.lines == 3 && h5.code == 2 && h5.comments == 1);
        let x1: Counts = count_str("a.xml", "<tag attr=\"x\\\">\n<!-- c -->\n");
        assert!(x1.lines == 2 && x1.code == 1 && x1.comments == 1);
        // YAML: plain-scalar apostrophes never open strings; quoted multiline scalars stay multiline.
        let y1: Counts = count_str("a.yaml", "msg: don't\n# c\n");
        assert!(y1.lines == 2 && y1.code == 1 && y1.comments == 1);
        let y2: Counts = count_str("a.yaml", "msg: \"multi\n# not comment\nline\"\n# c\n");
        assert!(y2.lines == 4 && y2.code == 3 && y2.comments == 1);
        let y3: Counts = count_str("a.yml", "items: [\"a\n# no\", 'it''s']\n# c\n");
        assert!(y3.lines == 3 && y3.code == 2 && y3.comments == 1);
        // JSX & TSX: apostrophes in text never leak; JS single/double quotes and multiline templates still work.
        let j1: Counts = count_str("a.jsx", "<p>Don't</p>\n// c\n");
        assert!(j1.lines == 2 && j1.code == 1 && j1.comments == 1);
        let j2: Counts = count_str(
            "a.tsx",
            "<p>It's</p>\nconst s = 'x // not comment'\nconst t = `a\n// not comment\nb`\n// c\n",
        );
        assert!(j2.lines == 6 && j2.code == 5 && j2.comments == 1);
        // Makefile: apostrophe does not trap following comment lines.
        let m1: Counts = count_str("Makefile", "MSG = don't\n# c\n");
        assert!(m1.lines == 2 && m1.code == 1 && m1.comments == 1);
        // Shell, Ruby, Nix: backslash outside quotes escapes quotes and comment leads.
        let s1: Counts = count_str("a.sh", "echo it\\'s\n# c\n");
        assert!(s1.lines == 2 && s1.code == 1 && s1.comments == 1);
        let s2: Counts = count_str("a.sh", "echo \"it's\"\n# c\n");
        assert!(s2.lines == 2 && s2.code == 1 && s2.comments == 1);
        let s3: Counts = count_str("a.sh", "echo \"multi\n# not comment\nline\"\n# c\n");
        assert!(s3.lines == 4 && s3.code == 3 && s3.comments == 1);
        let s4: Counts = count_str("a.sh", "echo \\\"hi\n# c\n");
        assert!(s4.lines == 2 && s4.code == 1 && s4.comments == 1);
        let r1: Counts = count_str("a.rb", "puts \\#ok\nputs 'a'\n# c\n");
        assert!(r1.lines == 3 && r1.code == 2 && r1.comments == 1);
        let n1: Counts = count_str("a.nix", "let x = \\\"; in x\n# c\n");
        assert!(n1.lines == 2 && n1.code == 1 && n1.comments == 1);
        // Chunk-boundary parity across 1..31 byte slices for all new rules.
        let fixtures: [(Str, Str); 7] = [
            (
                Str::lit("a.html"),
                Str::lit("<p>Don't</p>\n<a title=\"x\\\">\n<!-- c -->\n"),
            ),
            (Str::lit("a.xml"), Str::lit("<a title='x\\'>\n<!-- c -->\n")),
            (
                Str::lit("a.yaml"),
                Str::lit("msg: don't\nval: \"a\n# no\"\n# c\n"),
            ),
            (
                Str::lit("a.jsx"),
                Str::lit("<p>Don't</p>\nconst s = 'x // no'\n// c\n"),
            ),
            (Str::lit("Makefile"), Str::lit("MSG = don't\n# c\n")),
            (
                Str::lit("a.sh"),
                Str::lit("echo it\\'s\necho \\#ok \"a\"\n# c\n"),
            ),
            (Str::lit("a.nix"), Str::lit("let x = \\\"; in x\n# c\n")),
        ];
        let sizes: [u64; 7] = [1, 2, 3, 5, 7, 13, 31];
        for fi in 0u64..7 {
            let (fn_name, body) = &fixtures[fi as usize];
            let sp: LangSpec = spec_of(fn_name);
            let want: Option<Counts> = count_bytes(body.as_bytes(), sp);
            for si in 0u64..7 {
                assert!(count_bytes_chunked(body.as_bytes(), sp, sizes[si as usize]) == want);
            }
        }
        Ok(())
    });
}

#[test]
fn cli_completions_emits_script_and_t_validates_unknown_or_empty_tokens() {
    rt::testing::check(|| {
        let help: Str = usage_text();
        assert!(
            (match parse_args(&vec![Str::lit("--completions"), Str::lit("bash")]) {
                Err(Fault::Completion(script)) => script.contains("hloc") && script != help,
                _ => false,
            })
        );
        assert!(
            (match parse_args(&vec![Str::lit("--completions"), Str::lit("bogus")]) {
                Err(Fault::Usage(message)) => message.contains("bogus"),
                _ => false,
            })
        );
        // Valid trimmed lists and containerfile alias.
        let o_ok: Options = parse_args(&vec![
            Str::lit("-t"),
            Str::lit("rust, py"),
            Str::lit("-t"),
            Str::lit("containerfile"),
        ])?;
        let rs_bit: u64 = 1u64 << LangId::Rust.index();
        let py_bit: u64 = 1u64 << LangId::Python.index();
        let df_bit: u64 = 1u64 << LangId::Dockerfile.index();
        assert_eq!(o_ok.type_mask, (rs_bit | py_bit | df_bit));
        // Unknown and empty tokens fail with Usage naming the bad token.
        assert!(
            (match parse_args(&vec![Str::lit("-t"), Str::lit("rustt")]) {
                Err(Fault::Usage(message)) => message.contains("rustt"),
                _ => false,
            })
        );
        assert!(
            (match parse_args(&vec![Str::lit("-t"), Str::lit("rust, rustt")]) {
                Err(Fault::Usage(message)) => message.contains("rustt"),
                _ => false,
            })
        );
        let empties: Vec<Str> = vec![
            Str::new(),
            Str::lit("   "),
            Str::lit("rust,"),
            Str::lit(",rust"),
        ];
        for e in empties.iter() {
            let msg: Str = match 'try_108: {
                let _ = match parse_args(&vec![Str::lit("-t"), rt::owned(&e)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_108 Err(e),
                };
                assert!(false);
                Ok(Str::new())
            } {
                Ok(v) => v,
                Err(Fault::Usage(message)) => message,
                Err(_) => {
                    assert!(false);
                    Str::lit("unexpected fault")
                }
            };
            assert!(msg.contains("empty"));
        }
        assert!(
            (match parse_args(&vec![Str::lit("-t"), Str::lit(".")]) {
                Err(Fault::Usage(message)) => message.contains("."),
                _ => false,
            })
        );
        Ok(())
    });
}

#[test]
fn non_utf_8_sibling_paths_stay_distinct_and_table_output_escapes_control_bytes() {
    rt::testing::check(|| {
        // Platform-independent display_path_bytes and table control-byte escaping.
        let p80: Str = display_path_bytes(&[0x80, b'.', b'r', b's']);
        let p81: Str = display_path_bytes(&[0x81, b'.', b'r', b's']);
        assert!(p80 != p81 && p80 == "\\x80.rs" && p81 == "\\x81.rs");
        let c: Counts = Counts {
            files: 1,
            lines: 1,
            blanks: 0,
            comments: 0,
            code: 1,
            bytes: 2,
        };
        let lrows: Vec<LangRow> = vec![LangRow {
            lang: LangId::Rust,
            counts: c,
        }];
        let frows: Vec<FileRow> = vec![FileRow {
            path: Str::lit("a\x1bb\nc.rs"),
            lang: LangId::Rust,
            counts: c,
        }];
        let mut tbl_buf: Bytes = Bytes::new();
        render_table(&lrows, &frows, c, true, TableStyle::Compact, &mut tbl_buf);
        let tbl: Str = bytes_to_str(&tbl_buf)?;
        assert!(tbl.contains("  a\\x1bb\\x0ac.rs") && !tbl.contains("\x1b"));
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_110 = rt::sys::SystemFs::provide();
            let _layer_111 = rt::sys::SystemEnv::provide();
            let _layer_112 = rt::sys::SystemStdio::provide();

            let dir: Str = fresh_dir("raw_sibs")?;
            let base: OsPath = rt::OsPath::from_str(&dir.clone());
            let f80: OsPath = base.clone().join(&[0x80, b'.', b'r', b's']);
            let f81: OsPath = base.join(&[0x81, b'.', b'r', b's']);
            let end_109__ = 'defer_109: {
                match rt::sys::fs::write_os(&f80.clone(), &"fn a() {}\n".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_109 Err(e.into()),
                };
                match rt::sys::fs::write_os(&f81.clone(), &"fn b() {}\n".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_109 Err(e.into()),
                };
                let mut out1: Bytes = Bytes::new();
                let mut out4: Bytes = Bytes::new();
                assert_eq!(
                    execute(
                        &(match parse_args(&vec![
                            Str::lit("--json"),
                            Str::lit("--files"),
                            Str::lit("-j"),
                            Str::lit("1"),
                            dir.clone()
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_109 Err(e.into()),
                        }),
                        &mut out1
                    ),
                    0
                );
                assert_eq!(
                    execute(
                        &(match parse_args(&vec![
                            Str::lit("--json"),
                            Str::lit("--files"),
                            Str::lit("-j"),
                            Str::lit("4"),
                            dir.clone()
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_109 Err(e.into()),
                        }),
                        &mut out4
                    ),
                    0
                );
                assert!(&out1 == &out4);
                let doc: Value = match rt::json::decode::<Value>(
                    &(match bytes_to_str(&out1) {
                        Ok(v) => v,
                        Err(e) => break 'defer_109 Err(e.into()),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_109 Err(e.into()),
                };
                let paths: Vec<Str> = match json_report_paths(&doc) {
                    Ok(v) => v,
                    Err(e) => break 'defer_109 Err(e.into()),
                };
                assert!(paths.len() == 2 && paths[0] == "\\x80.rs" && paths[1] == "\\x81.rs");
                Ok(())
            };
            {
                let _ = rt::sys::fs::remove_os(&f80);
                let _ = rt::sys::fs::remove_os(&f81);
                let _ = rt::sys::fs::remove_tree(&dir);
            }
            end_109__
        }
    });
}

#[test]
fn count_kept_rejects_replaced_symlinks_and_skips_fifos_without_blocking() {
    rt::testing::check(|| {
        let _layer_114 = rt::sys::SystemFs::provide();
        let _layer_115 = rt::sys::SystemEnv::provide();
        let _layer_116 = rt::sys::SystemProcess::provide();

        let dir: Str = fresh_dir("kept_toctou")?;
        let end_113__ = 'defer_113: {
            match write_str(&rt::text(&[&dir, &"/target.rs"]), "fn t() {}\n") {
                Ok(v) => v,
                Err(e) => break 'defer_113 Err(e.into()),
            };
            match rt::sys::fs::symlink(
                &rt::text(&[&dir, &"/target.rs"]),
                &rt::text(&[&dir, &"/sym.rs"]),
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_113 Err(e.into()),
            };
            let mut mk = rt::sys::command("mkfifo");
            rt::sys::arg(&mut mk, &rt::text(&[&dir, &"/pipe.rs"]));
            let _ = match rt::sys::process::run(&mk) {
                Ok(v) => v,
                Err(e) => break 'defer_113 Err(e.into()),
            };
            let (root_cstr, cfg) = match test_walk_cfg(&dir.clone(), true) {
                Ok(v) => v,
                Err(e) => break 'defer_113 Err(e.into()),
            };
            let root_dir: DirFd = match rt::DirFd::open_dir(&dir) {
                Ok(v) => v,
                Err(e) => break 'defer_113 Err(e.into()),
            };
            let mut root_dir_scope = Scoped::new(root_dir, rt::DirFd::close_quiet);
            let root_dir = &mut *root_dir_scope;
            let mut names: Bytes = Bytes::new();
            let o0: u32 = names.len() as u64 as u32;
            rt::push_bytes(&mut names, "sym.rs".as_bytes());
            rt::push_byte(&mut names, 0);
            let o1: u32 = names.len() as u64 as u32;
            rt::push_bytes(&mut names, "pipe.rs".as_bytes());
            rt::push_byte(&mut names, 0);
            let o2: u32 = names.len() as u64 as u32;
            rt::push_bytes(&mut names, "target.rs".as_bytes());
            rt::push_byte(&mut names, 0);
            let rs_idx: u8 = LangId::Rust.index() as u8;
            let kept: [KeptFile; 3] = [
                KeptFile {
                    off: o0,
                    len: 6,
                    idx: rs_idx,
                },
                KeptFile {
                    off: o1,
                    len: 7,
                    idx: rs_idx,
                },
                KeptFile {
                    off: o2,
                    len: 9,
                    idx: rs_idx,
                },
            ];
            let mut rbuf: Bytes = Bytes::new();
            let mut res: Results = Results::empty();
            count_kept(
                cfg,
                root_dir,
                &root_cstr,
                &names,
                &kept[..],
                &mut rbuf,
                &mut res,
            );
            assert_eq!(res.totals[LangId::Rust.index() as usize].files, 1);
            assert!(res.rows.len() == 1 && res.rows[0].path == "target.rs");
            assert!(res.diagnostics.len() == 1 && res.diagnostics[0].message.contains("sym.rs"));
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&dir);
        end_113__
    });
}

#[test]
fn jsx_tsx_single_quotes_open_after_keywords_without_breaking_apostrophes_across_chunks() {
    rt::testing::check(|| {
        let kws: [(Str, u64, u64, u64); 10] = [
            (Str::lit("function f(){return'/*';}\nlet x = 1;\n"), 2, 2, 0),
            (Str::lit("switch(x){case'/*':break}\nlet y = 1;\n"), 2, 2, 0),
            (Str::lit("function f(){throw'/*'}\nlet y = 1;\n"), 2, 2, 0),
            (Str::lit("const t = typeof'/*'\nlet y = 1;\n"), 2, 2, 0),
            (Str::lit("export default'/*'\nlet y = 1;\n"), 2, 2, 0),
            (Str::lit("import x from'/*'\nlet y = 1;\n"), 2, 2, 0),
            (Str::lit("import'/*'\nlet y = 1;\n"), 2, 2, 0),
            (
                Str::lit("const b = x instanceof'/*'\nlet y = 1;\n"),
                2,
                2,
                0,
            ),
            (Str::lit("const s = x satisfies'/*'\nlet y = 1;\n"), 2, 2, 0),
            (
                Str::lit("const a = x in'/*' ? void'/*' : new'/*'\n// c\n"),
                2,
                1,
                1,
            ),
        ];
        let sizes: [u64; 8] = [1, 2, 3, 4, 5, 7, 13, 31];
        let jsx_sp: LangSpec = spec_of("a.jsx");
        let tsx_sp: LangSpec = spec_of("a.tsx");
        for ki in 0u64..10 {
            let (src, wl, wc, wcm) = &kws[ki as usize];
            let got: Counts = count_str("a.jsx", src);
            assert!(got.lines == *wl && got.code == *wc && got.comments == *wcm);
            let want: Option<Counts> = count_bytes(src.as_bytes(), tsx_sp);
            for si in 0u64..8 {
                assert!(count_bytes_chunked(src.as_bytes(), jsx_sp, sizes[si as usize]) == want);
                assert!(count_bytes_chunked(src.as_bytes(), tsx_sp, sizes[si as usize]) == want);
            }
        }
        // Non-keyword identifiers and JSX apostrophes still do not open strings.
        let non_kws: [Str; 5] = [
            Str::lit("<div>don't</div>\n// c\n"),
            Str::lit("<div>it's</div>\n// c\n"),
            Str::lit("<div>myreturn't</div>\n// c\n"),
            Str::lit("<div>$return't</div>\n// c\n"),
            Str::lit("<div>ainstanceof't</div>\n// c\n"),
        ];
        for ni in 0u64..5 {
            let src = &non_kws[ni as usize];
            let got: Counts = count_str("a.jsx", src);
            assert!(got.lines == 2 && got.code == 1 && got.comments == 1);
            let want: Option<Counts> = count_bytes(src.as_bytes(), jsx_sp);
            for si in 0u64..8 {
                assert!(count_bytes_chunked(src.as_bytes(), jsx_sp, sizes[si as usize]) == want);
            }
        }
        // Non-keyword identifier ending in a keyword also must not swallow `/*` on the same line.
        let nk_blk: Str = Str::lit("<div>myreturn' /*\ncomment\n*/</div>\n");
        let c_nk: Counts = count_str("a.jsx", &nk_blk);
        assert!(c_nk.lines == 3 && c_nk.code == 2 && c_nk.comments == 1);
        let want_nk: Option<Counts> = count_bytes(nk_blk.as_bytes(), jsx_sp);
        for si in 0u64..8 {
            assert!(count_bytes_chunked(nk_blk.as_bytes(), jsx_sp, sizes[si as usize]) == want_nk);
        }
        // HTML does not apply JS keyword allowance.
        let html_kw: Str = Str::lit("<p>return' <!--\ncomment\n--></p>\n");
        let ch: Counts = count_str("a.html", &html_kw);
        assert!(ch.lines == 3 && ch.code == 2 && ch.comments == 1);
        Ok(())
    });
}

#[test]
fn yaml_doubled_apostrophes_in_single_quoted_scalars_stay_open_across_lines_and_chunks() {
    rt::testing::check(|| {
        let cases: [(Str, u64, u64, u64); 8] = [
            (
                Str::lit("msg: 'it''s\n  # still text\n  continued'"),
                3,
                3,
                0,
            ),
            (
                Str::lit("msg: 'it''s\n  # still text\n  continued'\n# real\n"),
                4,
                3,
                1,
            ),
            (Str::lit("msg: 'done'\n# real comment\n"), 2, 1, 1),
            (Str::lit("msg: 'a'# c\n# real\n"), 2, 1, 1),
            (Str::lit("msg: ''\n# real comment\n"), 2, 1, 1),
            (Str::lit("msg: ''''\n# real comment\n"), 2, 1, 1),
            (Str::lit("msg: '''\n# still inside\n'\n# c\n"), 4, 3, 1),
            (Str::lit("msg: 'a'''\n# c\n"), 2, 1, 1),
        ];
        let sp: LangSpec = spec_of("a.yaml");
        let sizes: [u64; 7] = [1, 2, 3, 5, 7, 13, 31];
        for ci in 0u64..8 {
            let (src, wl, wc, wcm) = &cases[ci as usize];
            let got: Counts = count_str("a.yaml", src);
            assert!(got.lines == *wl && got.code == *wc && got.comments == *wcm);
            let want: Option<Counts> = count_bytes(src.as_bytes(), sp);
            for si in 0u64..7 {
                assert!(count_bytes_chunked(src.as_bytes(), sp, sizes[si as usize]) == want);
            }
        }
        // NUL byte immediately after closing YAML quote still flags binary across 1-byte chunks.
        let mut bin: Bytes = Bytes::new();
        rt::push_bytes(&mut bin, "msg: 'a'".as_bytes());
        rt::push_byte(&mut bin, 0);
        rt::push_byte(&mut bin, 10);
        assert!(matches!(count_bytes(&bin, sp), None));
        assert!(matches!(count_bytes_chunked(&bin, sp, 1), None));
        Ok(())
    });
}

#[test]
fn shell_escaped_backslashes_before_quotes_open_strings_across_chunks() {
    rt::testing::check(|| {
        let sh_sp: LangSpec = spec_of("a.sh");
        let cases: [(Str, u64, u64, u64); 2] = [
            (Str::lit("echo \\\\'a\n# no\n'\n# c\n"), 4, 3, 1),
            (Str::lit("echo \\\\\"a\n# no\n\"\n# c\n"), 4, 3, 1),
        ];
        let sizes: [u64; 7] = [1, 2, 3, 5, 7, 13, 31];
        for ci in 0u64..2 {
            let (src, wl, wc, wcm) = &cases[ci as usize];
            let got: Counts = count_str("a.sh", src);
            assert!(got.lines == *wl && got.code == *wc && got.comments == *wcm);
            let want: Option<Counts> = count_bytes(src.as_bytes(), sh_sp);
            for si in 0u64..7 {
                assert!(count_bytes_chunked(src.as_bytes(), sh_sp, sizes[si as usize]) == want);
            }
        }
        Ok(())
    });
}

#[test]
fn posix_path_display_is_injective_across_raw_bytes_literal_backslashes_and_escapes() {
    rt::testing::check(|| {
        let raw80: Str = display_path_bytes_posix(&[0x80, b'.', b'r', b's']);
        let raw81: Str = display_path_bytes_posix(&[0x81, b'.', b'r', b's']);
        let lit80: Str = display_path_bytes_posix(b"\\x80.rs");
        let lit2: Str = display_path_bytes_posix(b"\\\\x80.rs");
        let mix: Str = display_path_bytes_posix(&[92, 0x80, b'.', b'r', b's']);
        assert_eq!(&*raw80, "\\x80.rs");
        assert_eq!(&*raw81, "\\x81.rs");
        assert_eq!(&*lit80, "\\\\x80.rs");
        assert_eq!(&*lit2, "\\\\\\\\x80.rs");
        assert_eq!(&*mix, "\\\\\\x80.rs");
        let all: [Str; 5] = [raw80, raw81, lit80, lit2, mix];
        for i in 0u64..5 {
            for j in (i + 1)..5 {
                assert!(all[i as usize] != all[j as usize]);
            }
        }
        assert_eq!(&*display_path_bytes_posix(b"src/main.rs"), "src/main.rs");
        assert_eq!(
            &*display_path_bytes_posix(b"caf\xc3\xa9\\x.rs"),
            "café\\\\x.rs"
        );
        // sort_files order is independent of initial insertion order.
        let c: Counts = Counts {
            files: 1,
            lines: 1,
            blanks: 0,
            comments: 0,
            code: 1,
            bytes: 10,
        };
        let mut fwd: Vec<FileRow> = Vec::new();
        let mut rev: Vec<FileRow> = Vec::new();
        for i in 0u64..5 {
            fwd.push(FileRow {
                path: all[i as usize].clone(),
                lang: LangId::Rust,
                counts: c,
            });
            rev.push(FileRow {
                path: all[(4 - i) as usize].clone(),
                lang: LangId::Rust,
                counts: c,
            });
        }
        sort_files(&mut fwd, SortKey::Code);
        sort_files(&mut rev, SortKey::Code);
        for i in 0u64..5 {
            assert_eq!(&*fwd[i as usize].path, &*rev[i as usize].path);
        }
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_131 = rt::sys::SystemFs::provide();
            let _layer_132 = rt::sys::SystemEnv::provide();
            let _layer_133 = rt::sys::SystemStdio::provide();

            let dir: Str = fresh_dir("posix_inj")?;
            let base: OsPath = rt::OsPath::from_str(&dir.clone());
            let f_raw80: OsPath = base.clone().join(&[0x80, b'.', b'r', b's']);
            let f_raw81: OsPath = base.clone().join(&[0x81, b'.', b'r', b's']);
            let f_lit80: OsPath = base.clone().join(b"\\x80.rs");
            let f_lit2: OsPath = base.join(b"\\\\x80.rs");
            let end_130__ = 'defer_130: {
                match rt::sys::fs::write_os(&f_raw80.clone(), &"fn a() {}\n".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_130 Err(e.into()),
                };
                match rt::sys::fs::write_os(&f_raw81.clone(), &"fn b() {}\n".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_130 Err(e.into()),
                };
                match rt::sys::fs::write_os(&f_lit80.clone(), &"fn c() {}\n".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_130 Err(e.into()),
                };
                match rt::sys::fs::write_os(&f_lit2.clone(), &"fn d() {}\n".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_130 Err(e.into()),
                };
                let mut out1: Bytes = Bytes::new();
                let mut out4: Bytes = Bytes::new();
                assert_eq!(
                    execute(
                        &(match parse_args(&vec![
                            Str::lit("--json"),
                            Str::lit("--files"),
                            Str::lit("-j"),
                            Str::lit("1"),
                            dir.clone()
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_130 Err(e.into()),
                        }),
                        &mut out1
                    ),
                    0
                );
                assert_eq!(
                    execute(
                        &(match parse_args(&vec![
                            Str::lit("--json"),
                            Str::lit("--files"),
                            Str::lit("-j"),
                            Str::lit("4"),
                            dir.clone()
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_130 Err(e.into()),
                        }),
                        &mut out4
                    ),
                    0
                );
                assert!(&out1 == &out4);
                let paths: Vec<Str> = match json_report_paths(
                    &(match rt::json::decode::<Value>(
                        &(match bytes_to_str(&out1) {
                            Ok(v) => v,
                            Err(e) => break 'defer_130 Err(e.into()),
                        }),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_130 Err(e.into()),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_130 Err(e.into()),
                };
                assert_eq!(paths.len() as u64, 4);
                assert_eq!(&*paths[0], "\\\\\\\\x80.rs");
                assert_eq!(&*paths[1], "\\\\x80.rs");
                assert_eq!(&*paths[2], "\\x80.rs");
                assert_eq!(&*paths[3], "\\x81.rs");
                Ok(())
            };
            {
                let _ = rt::sys::fs::remove_os(&f_raw80);
                let _ = rt::sys::fs::remove_os(&f_raw81);
                let _ = rt::sys::fs::remove_os(&f_lit80);
                let _ = rt::sys::fs::remove_os(&f_lit2);
                let _ = rt::sys::fs::remove_tree(&dir);
            }
            end_130__
        }
    });
}

#[test]
fn html_and_xml_restrict_quotes_to_tags_and_preserve_multiline_attributes_across_chunks() {
    rt::testing::check(|| {
        let cases: [(Str, Str, u64, u64, u64); 16] = [
            (
                Str::lit("a.html"),
                Str::lit(
                    "<div title=\"line 1\n<!-- still attr -->\nline 3\">x</div>\n<!-- real -->\n",
                ),
                4,
                3,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<div title=\"a\n<!-- unclosed in attr\nb\">\n<p>code</p>\n"),
                4,
                4,
                0,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<div title='a\n<!-- still attr -->\nb'></div>\n<!-- real -->\n"),
                4,
                3,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<div\n  title=\n  \"a\n<!-- still attr -->\nb\"\n>\n<!-- real -->\n"),
                7,
                6,
                1,
            ),
            (
                Str::lit("a.svg"),
                Str::lit(
                    "<svg><text data-tip=\"a\n<!-- no -->\nb\">hi</text></svg>\n<!-- real -->\n",
                ),
                4,
                3,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit(
                    "<a title=\"a > b\" data-x=\"<!-- not comment\nstill attr\n-->\">x</a>\n<!-- real -->\n",
                ),
                4,
                3,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit(
                    "<a title='a > b' data-x='<!-- not comment\nstill attr\n-->'>x</a>\n<!-- real -->\n",
                ),
                4,
                3,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<p>don't</p>\n<!-- c -->\n"),
                2,
                1,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<p>'Twas <!-- multi\nline -->\n</p>\n"),
                3,
                2,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<p>He said 'hi <!-- multi\nline -->\n</p>\n"),
                3,
                2,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<p>Say \"hi <!-- multi\nline -->\n</p>\n"),
                3,
                2,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<p>a < b and 'hi <!-- multi\nline -->\n</p>\n"),
                3,
                2,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<div data-x=don't>x</div>\n<!-- c -->\n"),
                2,
                1,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<!DOCTYPE html PUBLIC \"-//W3C//DTD HTML 4.01//EN\">\n<!-- c -->\n"),
                2,
                1,
                1,
            ),
            (
                Str::lit("a.xml"),
                Str::lit("<?xml version=\"1.0\" encoding='UTF-8'?>\n<!-- c -->\n"),
                2,
                1,
                1,
            ),
            (
                Str::lit("a.xml"),
                Str::lit("<![CDATA[ \"unclosed 'unclosed ]]>\n<!-- c -->\n"),
                2,
                1,
                1,
            ),
        ];
        let sizes: [u64; 8] = [1, 2, 3, 4, 5, 7, 13, 31];
        for ci in 0u64..16 {
            let (fn_name, src, wl, wc, wcm) = &cases[ci as usize];
            let got: Counts = count_str(fn_name, src);
            assert!(got.lines == *wl && got.code == *wc && got.comments == *wcm);
            let sp: LangSpec = spec_of(fn_name);
            let want: Option<Counts> = count_bytes(src.as_bytes(), sp);
            for si in 0u64..8 {
                assert!(count_bytes_chunked(src.as_bytes(), sp, sizes[si as usize]) == want);
            }
        }
        Ok(())
    });
}

#[test]
fn yaml_quotes_only_open_at_node_start_and_comments_require_whitespace_across_chunks() {
    rt::testing::check(|| {
        let cases: [(Str, u64, u64, u64); 22] = [
            (Str::lit("msg: don't\n# c\n"), 2, 1, 1),
            (Str::lit("msg: it's fine\n# c\n"), 2, 1, 1),
            (Str::lit("msg: in the '90s\n# c\n"), 2, 1, 1),
            (Str::lit("msg: say \"hi\n# c\n"), 2, 1, 1),
            (Str::lit("msg: Rock 'n roll\n# c\n"), 2, 1, 1),
            (Str::lit("msg: hello, 'world\n# c\n"), 2, 1, 1),
            (Str::lit("msg: foo - 'bar\n# c\n"), 2, 1, 1),
            (Str::lit("msg: what? 'no\n# c\n"), 2, 1, 1),
            (Str::lit("msg: foo:'bar\n# c\n"), 2, 1, 1),
            (Str::lit("msg: foo [ 'bar\n# c\n"), 2, 1, 1),
            (Str::lit("msg: !tag don't\n# c\n"), 2, 1, 1),
            (Str::lit("msg: don't # inline\n# c\n"), 2, 1, 1),
            (Str::lit("msg: |\n  echo 'hi\n# c\n"), 3, 2, 1),
            (Str::lit("msg: 'line 1\nline 2'\n# c\n"), 3, 2, 1),
            (Str::lit("msg: \"a \\\"b\\\"\n# no\nc\"\n# c\n"), 4, 3, 1),
            (
                Str::lit("items:\n  - 'a\n  # no'\n  - \"b\"\n# c\n"),
                5,
                4,
                1,
            ),
            (Str::lit("{\"a\":'b\n# no'}\n# c\n"), 3, 2, 1),
            (
                Str::lit("items: [\n  # inside flow\n  'a\n  # no\n  b'\n]\n# c\n"),
                7,
                5,
                2,
            ),
            (Str::lit("msg: !!str 'a\n# no'\n# c\n"), 3, 2, 1),
            (Str::lit("msg: &ref \"a\n# no\"\n# c\n"), 3, 2, 1),
            (Str::lit("items: [a#b, 'c\n# no']\n# c\n"), 3, 2, 1),
            (Str::lit("  ? 'key\n  # no'\n  : 'val'\n# c\n"), 4, 3, 1),
        ];
        let sp: LangSpec = spec_of("a.yaml");
        let sizes: [u64; 7] = [1, 2, 3, 5, 7, 13, 31];
        for ci in 0u64..22 {
            let (src, wl, wc, wcm) = &cases[ci as usize];
            let got: Counts = count_str("a.yaml", src);
            assert!(got.lines == *wl && got.code == *wc && got.comments == *wcm);
            let want: Option<Counts> = count_bytes(src.as_bytes(), sp);
            for si in 0u64..7 {
                assert!(count_bytes_chunked(src.as_bytes(), sp, sizes[si as usize]) == want);
            }
        }
        Ok(())
    });
}

#[test]
fn html_script_and_style_raw_text_and_doctype_deferral_stay_consistent_across_chunks() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<Cursor>() as u64, 64);
        let cases: [(Str, Str, u64, u64, u64); 27] = [
            (
                Str::lit("a.html"),
                Str::lit("<script>\nconst marker = \"<!--\";\n</script>\n<p>ok</p>\n"),
                4,
                4,
                0,
            ),
            (
                Str::lit("a.html"),
                Str::lit(
                    "<script>\nconst a = \"<!--\";\nconst b = '<!--';\n</script>\n<!-- real -->\n",
                ),
                5,
                4,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<script>const s = \"<!--\";</script><!--\nstill comment\n-->\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<script data-x=\">\">\nconst s = \"<!--\";\n</script>\n<!-- real -->\n"),
                4,
                3,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<script data-x='>'>\nconst s = '<!--';\n</script>\n<!-- real -->\n"),
                4,
                3,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<SCRIPT>\n<!-- not a comment\n</sCrIpT>\n<!-- real -->\n"),
                4,
                3,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit(
                    "<script\ntype=\"module\">\nconst s = \"<!--\";\n</script\n>\n<!-- real -->\n",
                ),
                6,
                5,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit(
                    "<script>\nconst a = \"</style>\";\nconst b = \"</scripture>\";\nconst c = \"<!--\";\n</script>\n<!-- real -->\n",
                ),
                6,
                5,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<script>\nconst s = \"<!--\";\n</script/>\n<!-- real -->\n"),
                4,
                3,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<scripture>\n<!-- real -->\n</scripture>\n"),
                3,
                2,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<stylesheet>\n<!-- real -->\n</stylesheet>\n"),
                3,
                2,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<script src=\"x\"/>\n<!-- real -->\n"),
                2,
                1,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<script src=\"x\" />\n<!-- real -->\n"),
                2,
                1,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<script/>\n<!-- real -->\n"),
                2,
                1,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<script\n  src=\"x\"\n/>\n<!-- real -->\n"),
                4,
                3,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<script data-x=\"/>\">\nconst s = \"<!--\";\n</script>\n<!-- real -->\n"),
                4,
                3,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<script data-x=\"/\">\nconst s = \"<!--\";\n</script>\n<!-- real -->\n"),
                4,
                3,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<script data-x=\">\"/>\n<!-- real -->\n"),
                2,
                1,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit(
                    "<style>\n.a { content: \"<!--\"; }\n.b { content: '<!--'; }\n</style>\n<!-- real -->\n",
                ),
                5,
                4,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<STYLE media=\"screen\">\n<!-- not -->\n</STYLE >\n<!-- real -->\n"),
                4,
                3,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<style/>\n<!-- real -->\n"),
                2,
                1,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit(
                    "<style>\n.a { content: \"</script>\"; }\n<!-- not -->\n</style>\n<!-- real -->\n",
                ),
                5,
                4,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<script>const s = \"<!--\";</script>"),
                1,
                1,
                0,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<style>a{content:\"<!--\";}</style><!--\nc\n-->\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<script>\n\nconst s = \"<!--\";\n</script>\n"),
                4,
                3,
                0,
            ),
            (
                Str::lit("a.svg"),
                Str::lit("<svg><script>\nconst s = \"<!--\";\n</script></svg>\n<!-- real -->\n"),
                4,
                3,
                1,
            ),
            (
                Str::lit("a.html"),
                Str::lit("<!DOCTYPE html\n  \"<!--\nstill doctype\n\">\n<!-- real -->\n"),
                5,
                4,
                1,
            ),
        ];
        let sizes: [u64; 8] = [1, 2, 3, 4, 5, 7, 13, 31];
        for ci in 0u64..27 {
            let (fn_name, src, wl, wc, wcm) = &cases[ci as usize];
            let got: Counts = count_str(fn_name, src);
            assert!(got.lines == *wl && got.code == *wc && got.comments == *wcm);
            let sp: LangSpec = spec_of(fn_name);
            let want: Option<Counts> = count_bytes(src.as_bytes(), sp);
            for si in 0u64..8 {
                assert!(count_bytes_chunked(src.as_bytes(), sp, sizes[si as usize]) == want);
            }
        }
        // `<!` deferral also holds when `F_MARKUP` is paired with a non-HTML block style.
        let alt: LangSpec = LangSpec {
            line: LineStyle::None,
            block: BlockStyle::SlashStar,
            flags: F_DQ | F_SQ | F_DQ_RAW | F_SQ_RAW | F_MARKUP,
        };
        let dt: Str = Str::lit("<!DOCTYPE html\n  \"x\n/* not comment\n\">\n/* real */\n");
        let want_dt: Option<Counts> = count_bytes(dt.as_bytes(), alt);
        match want_dt {
            Some(value) => {
                assert!(value.lines == 5 && value.code == 4 && value.comments == 1);
            }
            None => {
                assert!(false);
            }
        }
        for si in 0u64..8 {
            assert!(count_bytes_chunked(dt.as_bytes(), alt, sizes[si as usize]) == want_dt);
        }
        Ok(())
    });
}

#[test]
fn yaml_column_zero_document_markers_and_flow_edge_cases_stay_consistent_across_chunks() {
    rt::testing::check(|| {
        let cases: [(Str, u64, u64, u64); 25] = [
            (Str::lit("--- 'a\n  # content\n  b'\n# real\n"), 4, 3, 1),
            (Str::lit("--- \"a\n  # content\n  b\"\n# real\n"), 4, 3, 1),
            (Str::lit("--- ['a\n# no']\n# real\n"), 3, 2, 1),
            (Str::lit("---\n'a\n# no'\n"), 3, 3, 0),
            (Str::lit("---\r\n'a\n# no'\n# real\n"), 4, 3, 1),
            (Str::lit("---\t'a\n# no'\n# real\n"), 3, 2, 1),
            (Str::lit("---- 'not marker\n# real\n"), 2, 1, 1),
            (Str::lit("---foo 'not marker\n# real\n"), 2, 1, 1),
            (Str::lit("  --- 'indented\n# real\n"), 2, 1, 1),
            (Str::lit("a: --- 'midline\n# real\n"), 2, 1, 1),
            (Str::lit("-- 'two dashes\n# real\n"), 2, 1, 1),
            (Str::lit("- 'col0 seq\n# no'\n# real\n"), 3, 2, 1),
            (Str::lit("---'no space\n# real\n"), 2, 1, 1),
            (Str::lit("---['no space\n# real']\n"), 2, 1, 1),
            (Str::lit("--- !str 'a\n# no'\n# real\n"), 3, 2, 1),
            (Str::lit("--- # cmt\n'a\n# no'\n# real\n"), 4, 3, 1),
            (Str::lit("---#notcmt 'a\n# real\n"), 2, 1, 1),
            (Str::lit("---: 'val\n# no'\n# real\n"), 3, 2, 1),
            (Str::lit("a: 1\n--- 'second doc\n# no'\n# real\n"), 4, 3, 1),
            (Str::lit("   \n--- 'after blank\n# no'\n# real\n"), 4, 2, 1),
            (Str::lit("msg: &a'b 'v\n# no'\n# real\n"), 3, 2, 1),
            (Str::lit("msg: &my-anchor 'v\n# no'\n# real\n"), 3, 2, 1),
            (Str::lit("{'a':'b\n# no'}\n# real\n"), 3, 2, 1),
            (Str::lit("msg: ]]] 'a\n# c\n"), 2, 1, 1),
            (Str::lit("msg: }}} 'a\n# c\n"), 2, 1, 1),
        ];
        let sp: LangSpec = spec_of("a.yaml");
        let sizes: [u64; 8] = [1, 2, 3, 4, 5, 7, 13, 31];
        for ci in 0u64..25 {
            let (src, wl, wc, wcm) = &cases[ci as usize];
            let got: Counts = count_str("a.yaml", src);
            assert!(got.lines == *wl && got.code == *wc && got.comments == *wcm);
            let want: Option<Counts> = count_bytes(src.as_bytes(), sp);
            for si in 0u64..8 {
                assert!(count_bytes_chunked(src.as_bytes(), sp, sizes[si as usize]) == want);
            }
        }
        Ok(())
    });
}

#[test]
fn step_stream_buf_keeps_carry_bounded_after_short_html_prefixes_and_long_lines() {
    rt::testing::check(|| {
        let sp: LangSpec = spec_of("a.html");
        let immediate: [Str; 3] = [
            Str::lit("<svg>\n"),
            Str::lit("<scrip\n"),
            Str::lit("<script>\n</scrip\n"),
        ];
        for i in 0u64..3 {
            let mut buf: Bytes = Bytes::new();
            let mut st: ScanState = scan_state_init();
            let mut c: Counts = Counts::zero();
            rt::push_bytes(&mut buf, immediate[i as usize].as_bytes());
            assert!(step_stream_buf(&mut buf, sp, &mut st, &mut c));
            assert_eq!(buf.len() as u64, 0);
        }
        // `<!` defers only while lacking its 3rd byte; `<p` and `<!\n` do not defer.
        let alt: LangSpec = LangSpec {
            line: LineStyle::None,
            block: BlockStyle::SlashStar,
            flags: F_DQ | F_SQ | F_DQ_RAW | F_SQ_RAW | F_MARKUP,
        };
        let mut st_alt: ScanState = scan_state_init();
        let mut c_alt: Counts = Counts::zero();
        assert!(
            scan_chunk(b"<!", 0, 2, alt, &mut st_alt, &mut c_alt, ChunkEnd::Partial) == Some(0)
        );
        assert!(
            scan_chunk(
                b"<!\n",
                0,
                3,
                alt,
                &mut st_alt,
                &mut c_alt,
                ChunkEnd::Partial
            ) == Some(3)
        );
        assert!(
            scan_chunk(b"<p", 0, 2, alt, &mut st_alt, &mut c_alt, ChunkEnd::Partial) == Some(2)
        );
        // Exact minimal lookahead lengths: `<style>` (7), `</style>` (8), `<script>` (8), `</script>` (9).
        let mut st_len: ScanState = scan_state_init();
        let mut c_len: Counts = Counts::zero();
        assert!(
            scan_chunk(
                b"<style",
                0,
                6,
                sp,
                &mut st_len,
                &mut c_len,
                ChunkEnd::Partial
            ) == Some(0)
        );
        assert!(
            scan_chunk(
                b"<style>",
                0,
                7,
                sp,
                &mut st_len,
                &mut c_len,
                ChunkEnd::Partial
            ) == Some(7)
        );
        assert!(
            scan_chunk(
                b"</style",
                0,
                7,
                sp,
                &mut st_len,
                &mut c_len,
                ChunkEnd::Partial
            ) == Some(0)
        );
        assert!(
            scan_chunk(
                b"</style>",
                0,
                8,
                sp,
                &mut st_len,
                &mut c_len,
                ChunkEnd::Partial
            ) == Some(8)
        );
        assert!(
            scan_chunk(
                b"<script",
                0,
                7,
                sp,
                &mut st_len,
                &mut c_len,
                ChunkEnd::Partial
            ) == Some(0)
        );
        assert!(
            scan_chunk(
                b"<script>",
                0,
                8,
                sp,
                &mut st_len,
                &mut c_len,
                ChunkEnd::Partial
            ) == Some(8)
        );
        assert!(
            scan_chunk(
                b"</script",
                0,
                8,
                sp,
                &mut st_len,
                &mut c_len,
                ChunkEnd::Partial
            ) == Some(0)
        );
        assert!(
            scan_chunk(
                b"</script>",
                0,
                9,
                sp,
                &mut st_len,
                &mut c_len,
                ChunkEnd::Partial
            ) == Some(9)
        );
        // `step_stream_buf` falls through past the last LF when lookahead stalls with trailing bytes present.
        let rs_sp: LangSpec = spec_of("a.rs");
        let mut rs_buf: Bytes = Bytes::new();
        let mut rs_st: ScanState = scan_state_init();
        let mut rs_c: Counts = Counts {
            files: 1,
            lines: 0,
            blanks: 0,
            comments: 0,
            code: 0,
            bytes: 15,
        };
        rt::push_bytes(&mut rs_buf, "'\naaaaaaaaaaaaa".as_bytes());
        assert!(step_stream_buf(&mut rs_buf, rs_sp, &mut rs_st, &mut rs_c));
        assert_eq!(rs_buf.len() as u64, 0);
        // Short prefixes followed by 400_000 `'a'` bytes (no second LF) never grow past `READ_CHUNK` and drain to 0.
        let mut slab: Bytes = Bytes::with_capacity(100000);
        let block64: Str =
            Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        for _j in 0u64..1562 {
            rt::push_bytes(&mut slab, block64.as_bytes());
        }
        rt::push_bytes(&mut slab, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".as_bytes());
        assert_eq!(slab.len() as u64, 100000);
        let prefixes: [(Str, u64); 5] = [
            (Str::lit("<svg>\n"), 2),
            (Str::lit("<scrip\n"), 2),
            (Str::lit("<script>\n</scrip\n"), 3),
            (Str::lit("<\n"), 2),
            (Str::lit("  <\n"), 2),
        ];
        for pi in 0u64..5 {
            let (pfx, want_lines) = &prefixes[pi as usize];
            let total_bytes: u64 = pfx.len() as u64 + 400000;
            let mut buf: Bytes = Bytes::with_capacity(READ_CHUNK as usize);
            let mut st: ScanState = scan_state_init();
            let mut c: Counts = Counts {
                files: 1,
                lines: 0,
                blanks: 0,
                comments: 0,
                code: 0,
                bytes: total_bytes,
            };
            rt::push_bytes(&mut buf, pfx.as_bytes());
            let mut drained: bool = false;
            for _ci in 0u64..4 {
                rt::push_bytes(&mut buf, &slab);
                assert!(step_stream_buf(&mut buf, sp, &mut st, &mut c));
                assert!((buf.len() as u64) < READ_CHUNK);
                if buf.len() <= 64 {
                    drained = true;
                }
            }
            assert!(drained);
            let mut full: Bytes = Bytes::with_capacity(total_bytes as usize);
            rt::push_bytes(&mut full, pfx.as_bytes());
            for _k in 0u64..4 {
                rt::push_bytes(&mut full, &slab);
            }
            let want: Option<Counts> = count_bytes(&full, sp);
            let got: Option<Counts> = finish_stream_buf(&buf, sp, &mut st, &mut c);
            assert!(got == want);
            match got {
                Some(value) => {
                    assert!(
                        value.lines == *want_lines
                            && value.code == *want_lines
                            && value.comments == 0
                    );
                }
                None => {
                    assert!(false);
                }
            }
        }
        // `<\n` followed by a split `<!--` preserves comment state when falling through past the LF.
        let mut cbuf: Bytes = Bytes::new();
        let mut cst: ScanState = scan_state_init();
        let mut cc: Counts = Counts {
            files: 1,
            lines: 0,
            blanks: 0,
            comments: 0,
            code: 0,
            bytes: 14,
        };
        rt::push_bytes(&mut cbuf, "<\n<!".as_bytes());
        assert!(step_stream_buf(&mut cbuf, sp, &mut cst, &mut cc));
        assert_eq!(cbuf.len() as u64, 2);
        rt::push_bytes(&mut cbuf, "-- c -->\n\n".as_bytes());
        assert!(step_stream_buf(&mut cbuf, sp, &mut cst, &mut cc));
        assert_eq!(cbuf.len() as u64, 0);
        assert!(
            finish_stream_buf(&cbuf, sp, &mut cst, &mut cc)
                == count_bytes(b"<\n<!-- c -->\n\n", sp)
        );
        // Extra prefix-ruling and EOF-truncation cases across chunk sizes.
        let edge: [(Str, u64, u64, u64); 10] = [
            (Str::lit("<script>\nconst s = \"<!--\";\n</script"), 3, 3, 0),
            (
                Str::lit("<style>\n.a { content: \"<!--\"; }\n</style"),
                3,
                3,
                0,
            ),
            (
                Str::lit("<script-foo>\n<!-- real -->\n</script-foo>\n"),
                3,
                2,
                1,
            ),
            (
                Str::lit("<script data-a=1/2>\nconst s = \"<!--\";\n</script>\n<!-- real -->\n"),
                4,
                3,
                1,
            ),
            (Str::lit("<svg>\n<!-- real -->\n</svg>\n"), 3, 2, 1),
            (Str::lit("<span>\n<!-- real -->\n</span>\n"), 3, 2, 1),
            (Str::lit("<strong>\n<!-- real -->\n</strong>\n"), 3, 2, 1),
            (Str::lit("<s\n>\n<!-- real -->\n</s>\n"), 4, 3, 1),
            (
                Str::lit(
                    "<script>\n</div>\n</span>\n</p>\n<!-- not -->\n</script>\n<!-- real -->\n",
                ),
                7,
                6,
                1,
            ),
            (Str::lit("<style>a{}</style>"), 1, 1, 0),
        ];
        let sizes: [u64; 8] = [1, 2, 3, 4, 5, 7, 13, 31];
        for ei in 0u64..10 {
            let (src, wl, wc, wcm) = &edge[ei as usize];
            let got: Counts = count_str("a.html", src);
            assert!(got.lines == *wl && got.code == *wc && got.comments == *wcm);
            let want: Option<Counts> = count_bytes(src.as_bytes(), sp);
            for si in 0u64..8 {
                assert!(count_bytes_chunked(src.as_bytes(), sp, sizes[si as usize]) == want);
            }
        }
        Ok(())
    });
}

#[test]
fn js_and_ts_regex_literals_escapes_and_character_classes_stay_consistent_across_chunks() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<Cursor>() as u64, 64);
        assert!((std::mem::size_of::<ScanState>() as u64) <= 64);
        let sizes: [u64; 8] = [1, 2, 3, 4, 5, 7, 13, 31];
        let js_sp: LangSpec = spec_of("a.js");
        let ts_sp: LangSpec = spec_of("a.ts");
        let jsx_sp: LangSpec = spec_of("a.jsx");
        let tsx_sp: LangSpec = spec_of("a.tsx");
        // Exact regression: `/*` inside a character class must not open a block comment.
        let reg: Str = Str::lit("const re = /[/*]/;\nlet x = 1;\n");
        let r_js: Counts = count_str("a.js", &reg);
        assert!(r_js.lines == 2 && r_js.code == 2 && r_js.comments == 0);
        let r_ts: Counts = count_str("a.ts", &reg);
        assert!(r_ts.lines == 2 && r_ts.code == 2 && r_ts.comments == 0);
        let want_reg: Option<Counts> = count_bytes(reg.as_bytes(), js_sp);
        for si in 0u64..8 {
            assert!(count_bytes_chunked(reg.as_bytes(), js_sp, sizes[si as usize]) == want_reg);
            assert!(count_bytes_chunked(reg.as_bytes(), ts_sp, sizes[si as usize]) == want_reg);
            assert!(count_bytes_chunked(reg.as_bytes(), jsx_sp, sizes[si as usize]) == want_reg);
            assert!(count_bytes_chunked(reg.as_bytes(), tsx_sp, sizes[si as usize]) == want_reg);
        }
        // Regex bodies, escapes, character classes, expression-start contexts, and division.
        // Object literals and fn/class expressions divide; blocks allow regex.
        // `of` only opens a regex in a for-of header after its LHS binding.
        // Control-header parens allow regex; grouping/call parens divide.
        let cases: [(Str, u64, u64, u64); 76] = [
            (Str::lit("const re = /a\\/\\*b/;\nlet x = 1;\n"), 2, 2, 0),
            (
                Str::lit("const re = /a\\\\/; /*\ncomment\n*/\nlet x = 1;\n"),
                4,
                2,
                2,
            ),
            (Str::lit("const re = /[\\]/*]/;\nlet x = 1;\n"), 2, 2, 0),
            (Str::lit("const re = /[\\\\]/; /*\ncomment\n*/\n"), 3, 1, 2),
            (Str::lit("const re = /[[]/; /*\ncomment\n*/\n"), 3, 1, 2),
            (Str::lit("const re = /[\"'`/*]/;\n// c\n"), 2, 1, 1),
            (Str::lit("const re = /[\"/*]/;\n// c\n"), 2, 1, 1),
            (Str::lit("const re = /['/*]/;\n// c\n"), 2, 1, 1),
            (Str::lit("const re = /[`/*]/;\n// c\n"), 2, 1, 1),
            (Str::lit("const re = /\"`'/;\n// c\n"), 2, 1, 1),
            (Str::lit("const re = /[/*]//* \ncomment\n*/;\n"), 3, 2, 1),
            (
                Str::lit("const re = /[/*]/// trailing\nlet x = 1;\n"),
                2,
                2,
                0,
            ),
            (Str::lit("return /[/*]/;\nlet x = 1;\n"), 2, 2, 0),
            (Str::lit("return/[/*]/;\nlet x = 1;\n"), 2, 2, 0),
            (Str::lit("return /* c */ /[/*]/;\nlet x = 1;\n"), 2, 2, 0),
            (Str::lit("export default /[/*]/;\nlet x = 1;\n"), 2, 2, 0),
            (Str::lit("const f = () => /[/*]/;\nlet x = 1;\n"), 2, 2, 0),
            (Str::lit("/[/*]/.test(s);\nlet x = 1;\n"), 2, 2, 0),
            (Str::lit("const re =\n  /[/*]/;\nlet x = 1;\n"), 3, 3, 0),
            (
                Str::lit("if (!/[/*]/.test(s)) {\n  let x = 1;\n}\n"),
                3,
                3,
                0,
            ),
            (
                Str::lit("const b = x instanceof /[/*]/;\nlet x = 1;\n"),
                2,
                2,
                0,
            ),
            (Str::lit("const x = a+++/[/*]/;\nlet y = 1;\n"), 2, 2, 0),
            (Str::lit("const x = a / /[/*]/;\nlet y = 1;\n"), 2, 2, 0),
            (
                Str::lit("const re = /unterminated /*\nlet x = 1;\n// c\n"),
                3,
                2,
                1,
            ),
            (Str::lit("const re = /unterminated \\\n// c\n"), 2, 1, 1),
            (Str::lit("const re = /[unterminated \\\n// c\n"), 2, 1, 1),
            (Str::lit("const x = /*/;\nlet y = 1;\n"), 2, 1, 1),
            (Str::lit("const x = a / b / c;\n"), 1, 1, 0),
            (Str::lit("const x = a / b /*\ncomment\n*/ / c;\n"), 3, 2, 1),
            (
                Str::lit("const x = (a + b) / c /*\ncomment\n*/;\n"),
                3,
                2,
                1,
            ),
            (Str::lit("const x = a++ / b /*\ncomment\n*/;\n"), 3, 2, 1),
            (Str::lit("const x = a-- / b /*\ncomment\n*/;\n"), 3, 2, 1),
            (Str::lit("const x = a! / b /*\ncomment\n*/;\n"), 3, 2, 1),
            (
                Str::lit("const x = obj.return / b /*\ncomment\n*/;\n"),
                3,
                2,
                1,
            ),
            (
                Str::lit("const x = obj.\nreturn / b /*\ncomment\n*/;\n"),
                4,
                3,
                1,
            ),
            (
                Str::lit("const x = ret/*c*/urn / b /*\ncomment\n*/;\n"),
                3,
                2,
                1,
            ),
            (
                Str::lit("const x = ainstanceof / 2 /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (Str::lit("const x = /a/g / b /*\ncomment\n*/;\n"), 3, 2, 1),
            (Str::lit("const x = {} / 2; /*\ncomment\n*/\n"), 3, 1, 2),
            (
                Str::lit("const x = { a: 1 } / 2; /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("export default {} / 2; /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("const f = function() {} / 2; /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("const f = function of() {} / 2; /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("const f = async function() {} / 2; /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("const C = class extends getBase(1) {} / 2; /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (Str::lit("{ a(); } /[/*]/.test(s);\nlet x = 1;\n"), 2, 2, 0),
            (Str::lit("if (a) {} /[/*]/.test(s);\nlet x = 1;\n"), 2, 2, 0),
            (
                Str::lit("function f(a = {}) {} /[/*]/.test(s);\nlet x = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("export default function() {} /[/*]/.test(s);\nlet x = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("const x = 1 // c\nfunction f() {} /[/*]/.test(s);\nlet y = 1;\n"),
                3,
                3,
                0,
            ),
            (
                Str::lit("try {} catch (e) {} /[/*]/.test(s);\nlet x = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("switch (x) { case a ? b : c: {} /[/*]/.test(s); }\nlet y = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("switch (x) { case'a':{} /[/*]/.test(s); }\nlet y = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("label: { a(); } /[/*]/.test(s);\nlet x = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("const of = 10; const x = of / 2; /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("const of = 10; const x = of/2; /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (Str::lit("const x = obj.of / 2; /*\ncomment\n*/\n"), 3, 1, 2),
            (
                Str::lit("for (const x of /[/*]/) {}\nlet y = 1;\n"),
                2,
                2,
                0,
            ),
            (Str::lit("for (const x of/[/*]/) {}\nlet y = 1;\n"), 2, 2, 0),
            (
                Str::lit("for (let { a = of / 2 } of /[/*]/) {}\nlet y = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("for (const of of /[/*]/) {}\nlet y = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("for (const x of of / 2) {} /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("for (let i = of / 2; false;) {} /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("for (of / 2; false;) {} /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("for (let / 2; false;) {} /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("async function g() { for await (const x of /[/*]/) {} }\nlet y = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("if (ready) /[/*]/.test(s);\nlet x = 1;\n"),
                2,
                2,
                0,
            ),
            (Str::lit("if (ready)/[/*]/.test(s);\nlet x = 1;\n"), 2, 2, 0),
            (
                Str::lit("if ((a + b) / 2) /[/*]/.test(s);\nlet x = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("while (ready) /[/*]/.test(s);\nlet x = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("for (let i = 0; i < 1; i++) /[/*]/.test(s);\nlet x = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("with (obj) /[/*]/.test(s);\nlet x = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("do {} while (a) /[/*]/.test(s);\nlet x = 1;\n"),
                2,
                2,
                0,
            ),
            (Str::lit("const x = foo(a) / 2; /*\ncomment\n*/\n"), 3, 1, 2),
            (
                Str::lit("const x = obj.if(a) / 2; /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("const x = Promise.resolve().catch(f) / 2; /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
        ];
        for ci in 0u64..76 {
            let (src, wl, wc, wcm) = &cases[ci as usize];
            let got_js: Counts = count_str("a.js", src);
            assert!(got_js.lines == *wl && got_js.code == *wc && got_js.comments == *wcm);
            let want: Option<Counts> = count_bytes(src.as_bytes(), js_sp);
            for si in 0u64..8 {
                assert!(count_bytes_chunked(src.as_bytes(), js_sp, sizes[si as usize]) == want);
                assert!(count_bytes_chunked(src.as_bytes(), ts_sp, sizes[si as usize]) == want);
            }
        }
        // JSX/TSX closing and self-closing slashes apply only inside tag context.
        let jsx_cases: [(Str, u64, u64, u64); 12] = [
            (Str::lit("<div>hi</div> /*\ncomment\n*/\n"), 3, 1, 2),
            (Str::lit("<Tag a={1} /> /*\ncomment\n*/\n"), 3, 1, 2),
            (Str::lit("<>hi</> /*\ncomment\n*/\n"), 3, 1, 2),
            (Str::lit("const re = />[/*]/;\nlet x = 1;\n"), 2, 2, 0),
            (
                Str::lit("const el = <Tag a={1} />;\nconst re = />[/*]/;\nlet x = 1;\n"),
                3,
                3,
                0,
            ),
            (
                Str::lit("const el = <Tag a={/>[/*]/} />;\nlet x = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("const el = <Tag a={x > 1} /> /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("const el = <Tag a=\">\" /> /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("const el = <Tag a={<Inner />} /> /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("const x = a << b ? />[/*]/ : 0;\nlet y = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit("const el = <div>text <Tag a={1} /></div> /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (Str::lit("const x = a</>[/*]/;\nlet y = 1;\n"), 2, 2, 0),
        ];
        for ji in 0u64..12 {
            let (src, wl, wc, wcm) = &jsx_cases[ji as usize];
            let got_jsx: Counts = count_str("a.jsx", src);
            assert!(got_jsx.lines == *wl && got_jsx.code == *wc && got_jsx.comments == *wcm);
            let got_tsx: Counts = count_str("a.tsx", src);
            assert!(got_tsx.lines == *wl && got_tsx.code == *wc && got_tsx.comments == *wcm);
            let want: Option<Counts> = count_bytes(src.as_bytes(), jsx_sp);
            for si in 0u64..8 {
                assert!(count_bytes_chunked(src.as_bytes(), jsx_sp, sizes[si as usize]) == want);
                assert!(count_bytes_chunked(src.as_bytes(), tsx_sp, sizes[si as usize]) == want);
            }
        }
        let tsx_cases: [(Str, u64, u64, u64); 6] = [
            (Str::lit("const re = />[/*]/;\nlet x = 1;\n"), 2, 2, 0),
            (
                Str::lit("const el = <Tag<T> a={1} /> /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("const el = <Tag<() => void> a={1} /> /*\ncomment\n*/\n"),
                3,
                1,
                2,
            ),
            (
                Str::lit("const f = <T,>(x: T) => />[/*]/;\nlet y = 1;\n"),
                2,
                2,
                0,
            ),
            (
                Str::lit(
                    "const f = <T extends \"a\" | \"b\">(x: T) => a<b\nconst re = />[/*]/;\nlet y = 1;\n",
                ),
                3,
                3,
                0,
            ),
            (
                Str::lit("type F = <T>(x: T) => T;\nif (ready) />[/*]/.test(s);\nlet y = 1;\n"),
                3,
                3,
                0,
            ),
        ];
        for ti in 0u64..6 {
            let (src, wl, wc, wcm) = &tsx_cases[ti as usize];
            let got: Counts = count_str("a.tsx", src);
            assert!(got.lines == *wl && got.code == *wc && got.comments == *wcm);
            let want: Option<Counts> = count_bytes(src.as_bytes(), tsx_sp);
            for si in 0u64..8 {
                assert!(count_bytes_chunked(src.as_bytes(), tsx_sp, sizes[si as usize]) == want);
            }
        }
        // Non-JS languages keep normal `/*` scanning.
        let c_got: Counts = count_str("a.c", "int x = /[/*]/;\nint y = 1;\n");
        assert!(c_got.lines == 2 && c_got.code == 1 && c_got.comments == 1);
        // NUL bytes inside regex bodies, character classes, and escapes still mark the file binary.
        let nuls: [Str; 4] = [
            Str::lit("const r = /a"),
            Str::lit("const r = /[a"),
            Str::lit("const r = /a\\"),
            Str::lit("const r = /[a\\"),
        ];
        for ni in 0u64..4 {
            let mut bin: Bytes = Bytes::new();
            rt::push_bytes(&mut bin, nuls[ni as usize].as_bytes());
            rt::push_byte(&mut bin, 0);
            rt::push_bytes(&mut bin, "]/;\n".as_bytes());
            assert!(matches!(count_bytes(&bin, js_sp), None));
            assert!(matches!(count_bytes_chunked(&bin, js_sp, 1), None));
        }
        Ok(())
    });
}

#[test]
fn r2_markup_trailing_whitespace_lf_and_yaml_prop_flow_delimiters() {
    rt::testing::check(|| {
        assert!(matches!(
            count_bytes(b"   ", LangId::Html.spec()),
            Some(Counts {
                lines: 1,
                code: 0,
                comments: 0,
                blanks: 1,
                ..
            })
        ));
        assert!(matches!(
            count_bytes(b"   \r", LangId::Xml.spec()),
            Some(Counts {
                lines: 1,
                code: 0,
                comments: 0,
                blanks: 1,
                ..
            })
        ));
        assert!(matches!(
            count_bytes(b"<p>ok</p>\n  ", LangId::Html.spec()),
            Some(Counts {
                lines: 2,
                code: 1,
                comments: 0,
                blanks: 1,
                ..
            })
        ));
        assert!(matches!(
            count_bytes(b"<script>\n   ", LangId::Html.spec()),
            Some(Counts {
                lines: 2,
                code: 1,
                comments: 0,
                blanks: 1,
                ..
            })
        ));
        assert!(matches!(
            count_bytes(b"<div\n", LangId::Html.spec()),
            Some(Counts {
                lines: 1,
                code: 1,
                comments: 0,
                blanks: 0,
                ..
            })
        ));
        assert!(matches!(
            count_bytes(b"<div\n  ", LangId::Html.spec()),
            Some(Counts {
                lines: 2,
                code: 1,
                comments: 0,
                blanks: 1,
                ..
            })
        ));
        assert!(matches!(
            count_bytes(b"<div\n  a", LangId::Html.spec()),
            Some(Counts {
                lines: 2,
                code: 2,
                comments: 0,
                blanks: 0,
                ..
            })
        ));
        assert!(matches!(
            count_bytes(b"[&a,'x\n# not a comment\n']\n", LangId::Yaml.spec()),
            Some(Counts {
                lines: 3,
                code: 3,
                comments: 0,
                blanks: 0,
                ..
            })
        ));
        assert!(matches!(
            count_bytes(
                b"[&a]\nfoo: bar,'x\n# real comment\n'\n",
                LangId::Yaml.spec()
            ),
            Some(Counts {
                lines: 4,
                code: 3,
                comments: 1,
                blanks: 0,
                ..
            })
        ));
        assert!(matches!(
            count_bytes(b"[!t['x\n# not a comment\n']]\n", LangId::Yaml.spec()),
            Some(Counts {
                lines: 3,
                code: 3,
                comments: 0,
                blanks: 0,
                ..
            })
        ));
        Ok(())
    });
}

#[test]
fn w2_simd_token_lut_risky_js_slash_yaml_html_64b_spans_inline_blocks_escapes_and_raw_strings() {
    rt::testing::check(|| {
        assert!(matches!(
            count_bytes(
                b"const s = `a\n// not cmt\n`                                                \n",
                LangId::Go.spec()
            ),
            Some(Counts {
                lines: 3,
                code: 3,
                comments: 0,
                blanks: 0,
                ..
            })
        ));
        let mut bg: Bytes = Bytes::new();
        rt::push_bytes(&mut bg, "x".as_bytes());
        rt::push_byte(&mut bg, 0);
        rt::push_bytes(
            &mut bg,
            "y                                                                \n".as_bytes(),
        );
        assert!(matches!(count_bytes(&bg, LangId::Go.spec()), None));
        assert!(matches!(count_bytes(b"const s = \"caf\xc3\xa9\"; // c\n// c2\n                                                                \n", LangId::Go.spec()), Some(Counts { lines: 3, code: 1, comments: 1, blanks: 1, .. })));
        assert!(matches!(
            count_bytes(b"/**//\"\n// c\n", LangId::JavaScript.spec()),
            Some(Counts {
                lines: 2,
                code: 1,
                comments: 1,
                blanks: 0,
                ..
            })
        ));
        assert!(matches!(
            count_bytes(b"/*\n*//\"\n// c\n", LangId::JavaScript.spec()),
            Some(Counts {
                lines: 3,
                code: 1,
                comments: 2,
                blanks: 0,
                ..
            })
        ));
        assert!(matches!(count_bytes(b"const a = x / y; // c\n// c2\n                                                                ", LangId::JavaScript.spec()), Some(Counts { lines: 3, code: 1, comments: 1, blanks: 1, .. })));
        assert!(matches!(count_bytes(b"const x = <a/>; const y = 'hi'; // it's\n// c\n                                                                ", LangId::Jsx.spec()), Some(Counts { lines: 3, code: 1, comments: 1, blanks: 1, .. })));
        assert!(matches!(count_bytes(b"  # c1 # c2\nk: v # inline\na#b: 1\n  \n  # c3\n                                                                \n", LangId::Yaml.spec()), Some(Counts { lines: 6, code: 2, comments: 2, blanks: 2, .. })));
        assert!(matches!(count_bytes(b"                                                                \n  # don't\nk: \"a\n# not cmt\n\"\n                                                                \n", LangId::Yaml.spec()), Some(Counts { lines: 6, code: 3, comments: 1, blanks: 2, .. })));
        let mut by: Bytes = Bytes::new();
        rt::push_bytes(&mut by, "k: 1\n          ".as_bytes());
        rt::push_byte(&mut by, 0);
        rt::push_bytes(
            &mut by,
            "                                                                \n".as_bytes(),
        );
        assert!(matches!(count_bytes(&by, LangId::Yaml.spec()), None));
        assert!(matches!(count_bytes(b"k: caf\xc3\xa9\n  # h\xc3\xa9\n                                                                \n", LangId::Yaml.spec()), Some(Counts { lines: 3, code: 1, comments: 1, blanks: 1, .. })));
        assert!(matches!(count_bytes(b"<!-- c -->\n<div>a</div>\n<p x=\"1\">b</p>\n<!---->\n  \n                                                                \n", LangId::Html.spec()), Some(Counts { lines: 6, code: 2, comments: 2, blanks: 2, .. })));
        assert!(matches!(count_bytes(b"<div a=\"x\n<!-- not cmt -->\n\">y</div>\n                                                                \n", LangId::Html.spec()), Some(Counts { lines: 4, code: 3, comments: 0, blanks: 1, .. })));
        assert!(matches!(count_bytes(b"  <script>x\n<!-- not cmt -->\n</script>\n                                                                \n", LangId::Html.spec()), Some(Counts { lines: 4, code: 3, comments: 0, blanks: 1, .. })));
        assert!(matches!(count_bytes(b"<p>caf\xc3\xa9</p>\n<!-- h\xc3\xa9 -->\n                                                                \n", LangId::Html.spec()), Some(Counts { lines: 3, code: 1, comments: 1, blanks: 1, .. })));
        assert!(matches!(count_bytes(b"/* a /* b */ c */\n/* d */\nlet c = '\\n';\nlet r = r#\"a\"b\"#;\n                                                                \n", LangId::Rust.spec()), Some(Counts { lines: 5, code: 2, comments: 2, blanks: 1, .. })));
        let mut br: Bytes = Bytes::new();
        rt::push_bytes(&mut br, "let s = r#\"a\"".as_bytes());
        rt::push_byte(&mut br, 0);
        rt::push_bytes(
            &mut br,
            "\"#;\n                                                                \n".as_bytes(),
        );
        assert!(matches!(count_bytes(&br, LangId::Rust.spec()), None));
        let mut br2: Bytes = Bytes::new();
        rt::push_bytes(
            &mut br2,
            "let s = r#\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".as_bytes(),
        );
        rt::push_byte(&mut br2, 0);
        rt::push_bytes(&mut br2, "\"#;\n".as_bytes());
        assert!(matches!(count_bytes(&br2, LangId::Rust.spec()), None));
        assert!(matches!(count_bytes(b"let x = \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\\\"//not\n// c\n", LangId::C.spec()), Some(Counts { lines: 2, code: 2, comments: 0, blanks: 0, .. })));
        assert!(matches!(count_bytes(b"/* x */ int a = 1; /* y */\n/* z */\n// c\n                                                                \n", LangId::C.spec()), Some(Counts { lines: 4, code: 1, comments: 2, blanks: 1, .. })));
        // R2 regressions: Swift raw triple-quoted string, markup post-LF/cross-chunk quotes, JS inline block trailing ws.
        assert!(matches!(count_bytes(b"let s = #\"\"\"\n\"\"\"\n// inside raw string\n\"\"\"#\n// real\n                                                                \n", LangId::Swift.spec()), Some(Counts { lines: 6, code: 4, comments: 1, blanks: 1, .. })));
        assert!(matches!(count_bytes(b"let s = #\"\"\"\n\"\"\"\n// inside raw string\n\"\"\"#\n                                                                \n", LangId::Swift.spec()), Some(Counts { lines: 5, code: 4, comments: 0, blanks: 1, .. })));
        assert!(matches!(count_bytes(b"const char* s = R\"\"\"(\n// inside cpp raw\n)\"\"\";\n                                                                \n", LangId::Cpp.spec()), Some(Counts { lines: 4, code: 3, comments: 0, blanks: 1, .. })));
        assert!(matches!(
            count_bytes(
                b"<div a=\n\"x>\n<!-- c -->\n\"                                                \n",
                LangId::Html.spec()
            ),
            Some(Counts {
                lines: 4,
                code: 4,
                comments: 0,
                blanks: 0,
                ..
            })
        ));
        assert!(matches!(count_bytes(b"<div aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n\"x>\n<!-- c -->\n\"\n                                                                \n", LangId::Html.spec()), Some(Counts { lines: 5, code: 4, comments: 0, blanks: 1, .. })));
        let mut sh: ScanState = scan_state_init();
        let mut ch: Counts = Counts::zero();
        assert!(
            scan_chunk(
                b"<div aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                0,
                64,
                LangId::Html.spec(),
                &mut sh,
                &mut ch,
                ChunkEnd::Partial
            ) == Some(64)
        );
        assert!(
            scan_chunk(
                b"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n",
                0,
                64,
                LangId::Html.spec(),
                &mut sh,
                &mut ch,
                ChunkEnd::Partial
            ) == Some(64)
        );
        assert!(
            scan_chunk(
                b"\"x>\n<!-- c -->\n\"",
                0,
                16,
                LangId::Html.spec(),
                &mut sh,
                &mut ch,
                ChunkEnd::Eof
            ) == Some(16)
        );
        assert!(ch.lines == 4 && ch.code == 4 && ch.comments == 0 && ch.blanks == 0);
        assert!(matches!(
            count_bytes(b"const r = /a/; \"\"\n/*\n   ", LangId::JavaScript.spec()),
            Some(Counts {
                lines: 3,
                code: 1,
                comments: 1,
                blanks: 1,
                ..
            })
        ));
        assert!(matches!(
            count_bytes(b"const r = /a/; \"\"\n/*\n", LangId::JavaScript.spec()),
            Some(Counts {
                lines: 2,
                code: 1,
                comments: 1,
                blanks: 0,
                ..
            })
        ));
        let mut sj: ScanState = scan_state_init();
        let mut cj: Counts = Counts::zero();
        let jb: Bytes = Bytes::new();
        assert!(
            scan_chunk(
                b"/*\n   ",
                0,
                6,
                LangId::JavaScript.spec(),
                &mut sj,
                &mut cj,
                ChunkEnd::Partial
            ) == Some(6)
        );
        assert!(matches!(
            finish_stream_buf(&jb, LangId::JavaScript.spec(), &mut sj, &mut cj),
            Some(Counts {
                lines: 2,
                code: 0,
                comments: 1,
                blanks: 1,
                ..
            })
        ));
        Ok(())
    });
}
