//! Which lines are code, comments and blanks.
use super::*;

#[test]
fn nested_block_comments_in_rust_swift_haskell_and_ocaml_zig_and_blood_have_none() {
    let src = "/* outer\n  /* inner\n     /* deep */\n     still inner\n  */\n  still outer\n\n*/\nlet x: i32 = 1\n";
    let cb = count_str("a.rs", src);
    assert!(cb.lines == 9 && cb.comments == 7 && cb.blanks == 1 && cb.code == 1);
    assert!(count_str("a.swift", src) == cb);
    // Zig and Blood only support `//` line comments; `/*` must not trap subsequent lines.
    let cz = count_str("a.zig", "\\\\/*\nconst x = 1;\n");
    assert!(cz.lines == 2 && cz.code == 2 && cz.comments == 0 && cz.blanks == 0);
    let cz_blk = count_str("b.zig", src);
    assert!(cz_blk.lines == 9 && cz_blk.code == 8 && cz_blk.comments == 0 && cz_blk.blanks == 1);
    let cbl = count_str("a.blood", "/* not a block\nlet x = 1\n// real\n");
    assert!(cbl.lines == 3 && cbl.code == 2 && cbl.comments == 1 && cbl.blanks == 0);
    let ch = count_str(
        "a.hs",
        "{- a\n{- b -}\nstill comment -}\nmain = pure ()\n-- line\n",
    );
    assert!(ch.lines == 5 && ch.comments == 4 && ch.code == 1 && ch.blanks == 0);
    let cm = count_str("a.ml", "(* a (* b *) c *)\nlet x = 1\n");
    assert!(cm.lines == 2 && cm.comments == 1 && cm.code == 1);
    let cc = count_str("a.c", "/* outer /* inner */\nint x = 1;\n");
    assert!(cc.lines == 2 && cc.comments == 1 && cc.code == 1);
    let csc = count_str("b.rs", "/*/\nstill comment\n*/\nlet y = 2\n");
    assert!(csc.comments == 3 && csc.code == 1);
}

#[test]
fn strings_escaped_quotes_escaped_backslashes_raw_strings_char_literals_and_lifetimes() {
    let src = "let u = \"https://example.com /* not block */\"\nlet e = \"quote \\\" // still str\"\nlet b = \"trail \\\\\" // trailing comment\n// real comment after escaped backslash\nlet r1 = r\"// raw string\"\nlet r2 = r##\"\n\"# // inside raw2\n\"##\nlet r3 = br#\"// byte raw\"#\nlet dq = '\"'; let sq = '\\''; let sl = '/'\nfn f<'a>(x: &'a str) -> &'a str { x } // trailing\n// final comment\n";
    let c = count_str("str.rs", src);
    assert!(c.lines == 12 && c.code == 10 && c.comments == 2 && c.blanks == 0);
    // Raw-string lookback does not cross a closed string or identifier suffix.
    let edge =
        "let a = \"r#\" \"\\\\\"\n// real comment 1\nlet b = /* r */\"\\\\\"\n// real comment 2\n";
    let ce = count_str("edge.rs", edge);
    assert!(ce.lines == 4 && ce.code == 2 && ce.comments == 2);
}

#[test]
fn mixed_code_with_trailing_or_inline_comments_blanks_empty_and_no_trailing_newline() {
    let src = "\n   \n\t \r\nlet a = 1 // trailing\n/* leading */ let b = 2\nlet c = 3 /* opens block\ninside block\n*/\n  /* pure block */  // plus line\nlet d = 4";
    let c = count_str("mix.rs", src);
    assert!(c.lines == 10 && c.blanks == 3 && c.code == 4 && c.comments == 3);
    let empty = count_str("empty.blood", "");
    assert!(empty.files == 1 && empty.lines == 0 && empty.bytes == 0);
    let one_nl = count_str("nl.blood", "\n");
    assert!(one_nl.lines == 1 && one_nl.blanks == 1);
}

#[test]
fn binary_files_containing_nul_byte_are_skipped() {
    let b = "let x = 1\n\0let y = 2\n";
    let got = count_bytes(b, spec_of("bin.blood"));
    assert!(got.is_none());
}

#[test]
fn python_go_html_lua_sql_shell_llvm_ir_nix_tex_json_and_markdown_rules() {
    let py = count_str(
        "a.py",
        "# header\nx = '# not comment'\ns = \"\"\"\n# inside triple\n\"\"\"\n# footer\n",
    );
    assert!(py.lines == 6 && py.comments == 2 && py.code == 4);
    let go = count_str(
        "a.go",
        "package main\nvar s = `raw\\\n// still raw`\n// real\n",
    );
    assert!(go.lines == 4 && go.code == 3 && go.comments == 1);
    let html = count_str(
        "a.html",
        "<!-- banner\nline 2 -->\n<div><!-- inline -->hi</div>\n<!-->still comment-->\n",
    );
    assert!(html.lines == 4 && html.comments == 3 && html.code == 1);
    let lua = count_str("a.lua", "-- line\n--[[ block\nend ]]\nlocal x = 1\n");
    assert!(lua.lines == 4 && lua.comments == 3 && lua.code == 1);
    let sql = count_str("a.sql", "-- q\nSELECT 'it''s -- not comment';\n/* blk */\n");
    assert!(sql.lines == 3 && sql.comments == 2 && sql.code == 1);
    let sh = count_str("a.sh", "#!/bin/sh\necho 'raw\\'\n# real comment\n");
    assert!(sh.lines == 3 && sh.comments == 2 && sh.code == 1);
    let ll = count_str("a.ll", "; ir comment\ndefine i32 @f() { ret i32 0 }\n");
    assert!(ll.comments == 1 && ll.code == 1);
    let nix = count_str("a.nix", "# hash\n/* blk */\n{ a = \"# str\"; }\n");
    assert!(nix.comments == 2 && nix.code == 1);
    let tex = count_str("a.tex", "% comment\n\\section{Hi}\n");
    assert!(tex.comments == 1 && tex.code == 1);
    let js = count_str("a.json", "{\n  \"url\": \"// not comment\"\n}\n");
    assert!(js.lines == 3 && js.code == 3 && js.comments == 0);
    let md = count_str("README.md", "# Title\n\nBody text with <!-- snippet\n");
    assert!(md.lines == 3 && md.code == 2 && md.blanks == 1 && md.comments == 0);
}

#[test]
fn nested_block_comments_deeper_than_65535_do_not_saturate_u16_depth() {
    let b = [
        "/*".repeat(65536),
        "\n".into(),
        "*/".repeat(65535),
        // Still one deep, and not zero, so this line must count as comment.
        "\nlet still_comment = 1\n".into(),
        "*/\nlet real_code = 2\n".into(),
    ]
    .concat();
    let c = count_bytes(b, spec_of("deep.rs")).unwrap();
    assert!(c.lines == 5 && c.comments == 4 && c.code == 1 && c.blanks == 0);
}

#[test]
fn raw_strings_60_hashes_c_swift_raw_strings_lua_long_brackets_python_4_5_triple_quotes_and_shell_word_comments()
 {
    // Rust raw strings with 75 and 255 hashes and embedded quotes/fewer hashes.
    let hashes = |n: usize| "#".repeat(n);
    let h = hashes(75);
    let r75 = format!("let s = r{h}\" \"\n// NOT 1\n// NOT 2\n\"{h};\n// R1\n// R2\n// R3\n");
    let cr75 = count_bytes(r75, spec_of("a.rs")).unwrap();
    assert!(cr75.lines == 7 && cr75.code == 4 && cr75.comments == 3);
    let (h, fewer) = (hashes(255), hashes(254));
    let r255 =
        format!("let s = r{h}\" \"{fewer}\n// NOT 1\n// NOT 2\n\"{h};\n// R1\n// R2\n// R3\n");
    let cr255 = count_bytes(r255, spec_of("a.rs")).unwrap();
    assert!(cr255.lines == 7 && cr255.code == 4 && cr255.comments == 3);
    // C++ raw strings with custom delimiter and encoding prefixes; identifier suffix is not raw.
    let cpp1 = count_str(
        "a.cpp",
        "auto s = R\"tag()\"\"\n// NOT 1\n// NOT 2\n)tag\";\n// R1\n// R2\n// R3\n",
    );
    assert!(cpp1.code == 4 && cpp1.comments == 3);
    let cpp2 = count_str(
        "a.cpp",
        "auto s = u8R\"d(\"\n// NOT 1\n)d\";\n// R1\n// R2\n// R3\n",
    );
    assert!(cpp2.code == 3 && cpp2.comments == 3);
    let cpp3 = count_str("a.cpp", "auto s = fooR\"(\\\"\";\n// R1\n// R2\n// R3\n");
    assert!(cpp3.code == 1 && cpp3.comments == 3);
    // Swift extended raw single- and triple-quoted strings.
    let sw1 = count_str(
        "a.swift",
        "let s = #\"\"\n// NOT 1\n// NOT 2\n\"#\n// R1\n// R2\n// R3\n",
    );
    assert!(sw1.code == 4 && sw1.comments == 3);
    let sw2 = count_str(
        "a.swift",
        "let s = ##\"\"\"\n\"\"\"#\n// NOT 1\n\"\"\"##\n// R1\n// R2\n// R3\n",
    );
    assert!(sw2.code == 4 && sw2.comments == 3);
    // Lua long strings `[[...]]` / `[=[...]=]` and long comments `--[=[...]=]`.
    let lua1 = count_str(
        "a.lua",
        "local s = [=[\n]] -- NOT 1\n-- NOT 2\n]=]\n-- R1\n-- R2\n-- R3\n",
    );
    assert!(lua1.code == 4 && lua1.comments == 3);
    let lua2 = count_str(
        "a.lua",
        "--[=[\n]] still cmt\nstill cmt\n]=]\nlocal x = 1\nlocal y = 2\n",
    );
    assert!(lua2.code == 2 && lua2.comments == 4);
    // Python triple quotes ending with 4 or 5 quotes close cleanly; 6 quotes reopen adjacent string.
    let py4 = count_str("a.py", "x = \"\"\"a\"\"\"\"\n# R1\n# R2\n# R3\n");
    assert!(py4.code == 1 && py4.comments == 3);
    let py5 = count_str("a.py", "x = \"\"\"a\"\"\"\"\"\n# R1\n# R2\n# R3\n");
    assert!(py5.code == 1 && py5.comments == 3);
    let py6 = count_str("a.py", "x = \"\"\"a\"\"\"\"\"\"b\"\"\"\n# R1\n# R2\n# R3\n");
    assert!(py6.code == 1 && py6.comments == 3);
    let pys4 = count_str("a.py", "x = '''a''''\n# R1\n# R2\n# R3\n");
    assert!(pys4.code == 1 && pys4.comments == 3);
    // POSIX Shell `#` only starts a comment at word start (not in `$#`, `${#x}`, `foo#bar`, `16#ff`).
    let sh1 = count_str(
        "a.sh",
        "echo $# \"foo\n# NOT 1\n# NOT 2\n\"\n# R1\n# R2\n# R3\n",
    );
    assert!(sh1.code == 4 && sh1.comments == 3);
    let sh2 = count_str(
        "a.sh",
        "echo ${#x} \"foo\n# NOT 1\n# NOT 2\n\"\n# R1\n# R2\n# R3\n",
    );
    assert!(sh2.code == 4 && sh2.comments == 3);
    let sh3 = count_str(
        "a.sh",
        "echo foo#bar \"foo\n# NOT 1\n# NOT 2\n\"\n# R1\n# R2\n# R3\n",
    );
    assert!(sh3.code == 4 && sh3.comments == 3);
    let sh4 = count_str("a.sh", "echo hi;# cmt \"not str\n# R1\n# R2\n# R3\n");
    assert!(sh4.code == 1 && sh4.comments == 3);
    // Case-insensitive dockerfile/containerfile prefix detection.
    assert_eq!(detect(b"dockerfile.prod"), Some(index("Dockerfile")));
    assert_eq!(detect(b"containerfile.dev"), Some(index("Dockerfile")));
    assert_eq!(detect(b"dockerfile"), Some(index("Dockerfile")));
    assert_eq!(detect(b"containerfile"), Some(index("Dockerfile")));
}

#[test]
fn apostrophes_markup_raw_quotes_yaml_indicators_and_code_level_escapes_do_not_leak_across_lines() {
    // HTML & XML: apostrophes, unclosed quotes, and trailing backslash inside attributes.
    let h1 = count_str("a.html", "<p>Don't</p>\n<!-- c -->\n");
    assert!(h1.lines == 2 && h1.code == 1 && h1.comments == 1);
    let h2 = count_str("a.html", "<a title=\"x\\\">\n<!-- c -->\n");
    assert!(h2.lines == 2 && h2.code == 1 && h2.comments == 1);
    let h3 = count_str("a.html", "<a title='x\\'>\n<!-- c -->\n");
    assert!(h3.lines == 2 && h3.code == 1 && h3.comments == 1);
    let h4 = count_str(
        "a.html",
        "<!-- don't -->\n<a title=\"<!-- not a comment -->\">x</a>\n<!-- real -->\n",
    );
    assert!(h4.lines == 3 && h4.code == 1 && h4.comments == 2);
    let h5 = count_str("a.html", "<p>Don't <!-- multi\nline -->\n</p>\n");
    assert!(h5.lines == 3 && h5.code == 2 && h5.comments == 1);
    let x1 = count_str("a.xml", "<tag attr=\"x\\\">\n<!-- c -->\n");
    assert!(x1.lines == 2 && x1.code == 1 && x1.comments == 1);
    // YAML: plain-scalar apostrophes never open strings; quoted multiline scalars stay multiline.
    let y1 = count_str("a.yaml", "msg: don't\n# c\n");
    assert!(y1.lines == 2 && y1.code == 1 && y1.comments == 1);
    let y2 = count_str("a.yaml", "msg: \"multi\n# not comment\nline\"\n# c\n");
    assert!(y2.lines == 4 && y2.code == 3 && y2.comments == 1);
    let y3 = count_str("a.yml", "items: [\"a\n# no\", 'it''s']\n# c\n");
    assert!(y3.lines == 3 && y3.code == 2 && y3.comments == 1);
    // JSX & TSX: apostrophes in text never leak; JS single/double quotes and multiline templates still work.
    let j1 = count_str("a.jsx", "<p>Don't</p>\n// c\n");
    assert!(j1.lines == 2 && j1.code == 1 && j1.comments == 1);
    let j2 = count_str(
        "a.tsx",
        "<p>It's</p>\nconst s = 'x // not comment'\nconst t = `a\n// not comment\nb`\n// c\n",
    );
    assert!(j2.lines == 6 && j2.code == 5 && j2.comments == 1);
    // Makefile: apostrophe does not trap following comment lines.
    let m1 = count_str("Makefile", "MSG = don't\n# c\n");
    assert!(m1.lines == 2 && m1.code == 1 && m1.comments == 1);
    // Shell, Ruby, Nix: backslash outside quotes escapes quotes and comment leads.
    let s1 = count_str("a.sh", "echo it\\'s\n# c\n");
    assert!(s1.lines == 2 && s1.code == 1 && s1.comments == 1);
    let s2 = count_str("a.sh", "echo \"it's\"\n# c\n");
    assert!(s2.lines == 2 && s2.code == 1 && s2.comments == 1);
    let s3 = count_str("a.sh", "echo \"multi\n# not comment\nline\"\n# c\n");
    assert!(s3.lines == 4 && s3.code == 3 && s3.comments == 1);
    let s4 = count_str("a.sh", "echo \\\"hi\n# c\n");
    assert!(s4.lines == 2 && s4.code == 1 && s4.comments == 1);
    let r1 = count_str("a.rb", "puts \\#ok\nputs 'a'\n# c\n");
    assert!(r1.lines == 3 && r1.code == 2 && r1.comments == 1);
    let n1 = count_str("a.nix", "let x = \\\"; in x\n# c\n");
    assert!(n1.lines == 2 && n1.code == 1 && n1.comments == 1);
    // Chunk-boundary parity across 1..31 byte slices for all new rules.
    let fixtures = [
        ("a.html", "<p>Don't</p>\n<a title=\"x\\\">\n<!-- c -->\n"),
        ("a.xml", "<a title='x\\'>\n<!-- c -->\n"),
        ("a.yaml", "msg: don't\nval: \"a\n# no\"\n# c\n"),
        ("a.jsx", "<p>Don't</p>\nconst s = 'x // no'\n// c\n"),
        ("Makefile", "MSG = don't\n# c\n"),
        ("a.sh", "echo it\\'s\necho \\#ok \"a\"\n# c\n"),
        ("a.nix", "let x = \\\"; in x\n# c\n"),
    ];
    for (fn_name, body) in fixtures {
        let sp = spec_of(fn_name);
        let want = count_bytes(body, sp);
        for size in SIZES {
            assert_eq!(chunked(body, sp, size), want);
        }
    }
}

#[test]
fn jsx_tsx_single_quotes_open_after_keywords_without_breaking_apostrophes_across_chunks() {
    let kws = [
        ("function f(){return'/*';}\nlet x = 1;\n", 2, 2, 0),
        ("switch(x){case'/*':break}\nlet y = 1;\n", 2, 2, 0),
        ("function f(){throw'/*'}\nlet y = 1;\n", 2, 2, 0),
        ("const t = typeof'/*'\nlet y = 1;\n", 2, 2, 0),
        ("export default'/*'\nlet y = 1;\n", 2, 2, 0),
        ("import x from'/*'\nlet y = 1;\n", 2, 2, 0),
        ("import'/*'\nlet y = 1;\n", 2, 2, 0),
        ("const b = x instanceof'/*'\nlet y = 1;\n", 2, 2, 0),
        ("const s = x satisfies'/*'\nlet y = 1;\n", 2, 2, 0),
        ("const a = x in'/*' ? void'/*' : new'/*'\n// c\n", 2, 1, 1),
    ];
    let jsx_sp = spec_of("a.jsx");
    let tsx_sp = spec_of("a.tsx");
    for (src, wl, wc, wcm) in kws {
        let got = count_str("a.jsx", src);
        assert!(got.lines == wl && got.code == wc && got.comments == wcm);
        let want = count_bytes(src, tsx_sp);
        for size in SIZES {
            assert_eq!(chunked(src, jsx_sp, size), want);
            assert_eq!(chunked(src, tsx_sp, size), want);
        }
    }
    // Non-keyword identifiers and JSX apostrophes still do not open strings.
    let non_kws = [
        "<div>don't</div>\n// c\n",
        "<div>it's</div>\n// c\n",
        "<div>myreturn't</div>\n// c\n",
        "<div>$return't</div>\n// c\n",
        "<div>ainstanceof't</div>\n// c\n",
    ];
    for src in non_kws {
        let got = count_str("a.jsx", src);
        assert!(got.lines == 2 && got.code == 1 && got.comments == 1);
        let want = count_bytes(src, jsx_sp);
        for size in SIZES {
            assert_eq!(chunked(src, jsx_sp, size), want);
        }
    }
    // Non-keyword identifier ending in a keyword also must not swallow `/*` on the same line.
    let nk_blk = "<div>myreturn' /*\ncomment\n*/</div>\n";
    let c_nk = count_str("a.jsx", nk_blk);
    assert!(c_nk.lines == 3 && c_nk.code == 2 && c_nk.comments == 1);
    let want_nk = count_bytes(nk_blk, jsx_sp);
    for size in SIZES {
        assert_eq!(chunked(nk_blk, jsx_sp, size), want_nk);
    }
    // HTML does not apply JS keyword allowance.
    let html_kw = "<p>return' <!--\ncomment\n--></p>\n";
    let ch = count_str("a.html", html_kw);
    assert!(ch.lines == 3 && ch.code == 2 && ch.comments == 1);
}

#[test]
fn yaml_doubled_apostrophes_in_single_quoted_scalars_stay_open_across_lines_and_chunks() {
    let cases = [
        ("msg: 'it''s\n  # still text\n  continued'", 3, 3, 0),
        (
            "msg: 'it''s\n  # still text\n  continued'\n# real\n",
            4,
            3,
            1,
        ),
        ("msg: 'done'\n# real comment\n", 2, 1, 1),
        ("msg: 'a'# c\n# real\n", 2, 1, 1),
        ("msg: ''\n# real comment\n", 2, 1, 1),
        ("msg: ''''\n# real comment\n", 2, 1, 1),
        ("msg: '''\n# still inside\n'\n# c\n", 4, 3, 1),
        ("msg: 'a'''\n# c\n", 2, 1, 1),
    ];
    let sp = spec_of("a.yaml");
    for (src, wl, wc, wcm) in cases {
        let got = count_str("a.yaml", src);
        assert!(got.lines == wl && got.code == wc && got.comments == wcm);
        let want = count_bytes(src, sp);
        for size in SIZES {
            assert_eq!(chunked(src, sp, size), want);
        }
    }
    // NUL byte immediately after closing YAML quote still flags binary across 1-byte chunks.
    let bin = "msg: 'a'\0\n";
    assert!(count_bytes(bin, sp).is_none());
    assert!(chunked(bin, sp, 1).is_none());
}

#[test]
fn shell_escaped_backslashes_before_quotes_open_strings_across_chunks() {
    let sh_sp = spec_of("a.sh");
    let cases = [
        ("echo \\\\'a\n# no\n'\n# c\n", 4, 3, 1),
        ("echo \\\\\"a\n# no\n\"\n# c\n", 4, 3, 1),
    ];
    for (src, wl, wc, wcm) in cases {
        let got = count_str("a.sh", src);
        assert!(got.lines == wl && got.code == wc && got.comments == wcm);
        let want = count_bytes(src, sh_sp);
        for size in SIZES {
            assert_eq!(chunked(src, sh_sp, size), want);
        }
    }
}

#[test]
fn html_and_xml_restrict_quotes_to_tags_and_preserve_multiline_attributes_across_chunks() {
    let cases = [
        (
            "a.html",
            "<div title=\"line 1\n<!-- still attr -->\nline 3\">x</div>\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        (
            "a.html",
            "<div title=\"a\n<!-- unclosed in attr\nb\">\n<p>code</p>\n",
            4,
            4,
            0,
        ),
        (
            "a.html",
            "<div title='a\n<!-- still attr -->\nb'></div>\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        (
            "a.html",
            "<div\n  title=\n  \"a\n<!-- still attr -->\nb\"\n>\n<!-- real -->\n",
            7,
            6,
            1,
        ),
        (
            "a.svg",
            "<svg><text data-tip=\"a\n<!-- no -->\nb\">hi</text></svg>\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        (
            "a.html",
            "<a title=\"a > b\" data-x=\"<!-- not comment\nstill attr\n-->\">x</a>\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        (
            "a.html",
            "<a title='a > b' data-x='<!-- not comment\nstill attr\n-->'>x</a>\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        ("a.html", "<p>don't</p>\n<!-- c -->\n", 2, 1, 1),
        ("a.html", "<p>'Twas <!-- multi\nline -->\n</p>\n", 3, 2, 1),
        (
            "a.html",
            "<p>He said 'hi <!-- multi\nline -->\n</p>\n",
            3,
            2,
            1,
        ),
        (
            "a.html",
            "<p>Say \"hi <!-- multi\nline -->\n</p>\n",
            3,
            2,
            1,
        ),
        (
            "a.html",
            "<p>a < b and 'hi <!-- multi\nline -->\n</p>\n",
            3,
            2,
            1,
        ),
        ("a.html", "<div data-x=don't>x</div>\n<!-- c -->\n", 2, 1, 1),
        (
            "a.html",
            "<!DOCTYPE html PUBLIC \"-//W3C//DTD HTML 4.01//EN\">\n<!-- c -->\n",
            2,
            1,
            1,
        ),
        (
            "a.xml",
            "<?xml version=\"1.0\" encoding='UTF-8'?>\n<!-- c -->\n",
            2,
            1,
            1,
        ),
        (
            "a.xml",
            "<![CDATA[ \"unclosed 'unclosed ]]>\n<!-- c -->\n",
            2,
            1,
            1,
        ),
    ];
    for (fn_name, src, wl, wc, wcm) in cases {
        let got = count_str(fn_name, src);
        assert!(got.lines == wl && got.code == wc && got.comments == wcm);
        let sp = spec_of(fn_name);
        let want = count_bytes(src, sp);
        for size in SIZES {
            assert_eq!(chunked(src, sp, size), want);
        }
    }
}

#[test]
fn yaml_quotes_only_open_at_node_start_and_comments_require_whitespace_across_chunks() {
    let cases = [
        ("msg: don't\n# c\n", 2, 1, 1),
        ("msg: it's fine\n# c\n", 2, 1, 1),
        ("msg: in the '90s\n# c\n", 2, 1, 1),
        ("msg: say \"hi\n# c\n", 2, 1, 1),
        ("msg: Rock 'n roll\n# c\n", 2, 1, 1),
        ("msg: hello, 'world\n# c\n", 2, 1, 1),
        ("msg: foo - 'bar\n# c\n", 2, 1, 1),
        ("msg: what? 'no\n# c\n", 2, 1, 1),
        ("msg: foo:'bar\n# c\n", 2, 1, 1),
        ("msg: foo [ 'bar\n# c\n", 2, 1, 1),
        ("msg: !tag don't\n# c\n", 2, 1, 1),
        ("msg: don't # inline\n# c\n", 2, 1, 1),
        ("msg: |\n  echo 'hi\n# c\n", 3, 2, 1),
        ("msg: 'line 1\nline 2'\n# c\n", 3, 2, 1),
        ("msg: \"a \\\"b\\\"\n# no\nc\"\n# c\n", 4, 3, 1),
        ("items:\n  - 'a\n  # no'\n  - \"b\"\n# c\n", 5, 4, 1),
        ("{\"a\":'b\n# no'}\n# c\n", 3, 2, 1),
        (
            "items: [\n  # inside flow\n  'a\n  # no\n  b'\n]\n# c\n",
            7,
            5,
            2,
        ),
        ("msg: !!str 'a\n# no'\n# c\n", 3, 2, 1),
        ("msg: &ref \"a\n# no\"\n# c\n", 3, 2, 1),
        ("items: [a#b, 'c\n# no']\n# c\n", 3, 2, 1),
        ("  ? 'key\n  # no'\n  : 'val'\n# c\n", 4, 3, 1),
    ];
    let sp = spec_of("a.yaml");
    for (src, wl, wc, wcm) in cases {
        let got = count_str("a.yaml", src);
        assert!(got.lines == wl && got.code == wc && got.comments == wcm);
        let want = count_bytes(src, sp);
        for size in SIZES {
            assert_eq!(chunked(src, sp, size), want);
        }
    }
}

#[test]
fn html_script_and_style_raw_text_and_doctype_deferral_stay_consistent_across_chunks() {
    let cases = [
        (
            "a.html",
            "<script>\nconst marker = \"<!--\";\n</script>\n<p>ok</p>\n",
            4,
            4,
            0,
        ),
        (
            "a.html",
            "<script>\nconst a = \"<!--\";\nconst b = '<!--';\n</script>\n<!-- real -->\n",
            5,
            4,
            1,
        ),
        (
            "a.html",
            "<script>const s = \"<!--\";</script><!--\nstill comment\n-->\n",
            3,
            1,
            2,
        ),
        (
            "a.html",
            "<script data-x=\">\">\nconst s = \"<!--\";\n</script>\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        (
            "a.html",
            "<script data-x='>'>\nconst s = '<!--';\n</script>\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        (
            "a.html",
            "<SCRIPT>\n<!-- not a comment\n</sCrIpT>\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        (
            "a.html",
            "<script\ntype=\"module\">\nconst s = \"<!--\";\n</script\n>\n<!-- real -->\n",
            6,
            5,
            1,
        ),
        (
            "a.html",
            "<script>\nconst a = \"</style>\";\nconst b = \"</scripture>\";\nconst c = \"<!--\";\n</script>\n<!-- real -->\n",
            6,
            5,
            1,
        ),
        (
            "a.html",
            "<script>\nconst s = \"<!--\";\n</script/>\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        (
            "a.html",
            "<scripture>\n<!-- real -->\n</scripture>\n",
            3,
            2,
            1,
        ),
        (
            "a.html",
            "<stylesheet>\n<!-- real -->\n</stylesheet>\n",
            3,
            2,
            1,
        ),
        ("a.html", "<script src=\"x\"/>\n<!-- real -->\n", 2, 1, 1),
        ("a.html", "<script src=\"x\" />\n<!-- real -->\n", 2, 1, 1),
        ("a.html", "<script/>\n<!-- real -->\n", 2, 1, 1),
        (
            "a.html",
            "<script\n  src=\"x\"\n/>\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        (
            "a.html",
            "<script data-x=\"/>\">\nconst s = \"<!--\";\n</script>\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        (
            "a.html",
            "<script data-x=\"/\">\nconst s = \"<!--\";\n</script>\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        ("a.html", "<script data-x=\">\"/>\n<!-- real -->\n", 2, 1, 1),
        (
            "a.html",
            "<style>\n.a { content: \"<!--\"; }\n.b { content: '<!--'; }\n</style>\n<!-- real -->\n",
            5,
            4,
            1,
        ),
        (
            "a.html",
            "<STYLE media=\"screen\">\n<!-- not -->\n</STYLE >\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        ("a.html", "<style/>\n<!-- real -->\n", 2, 1, 1),
        (
            "a.html",
            "<style>\n.a { content: \"</script>\"; }\n<!-- not -->\n</style>\n<!-- real -->\n",
            5,
            4,
            1,
        ),
        ("a.html", "<script>const s = \"<!--\";</script>", 1, 1, 0),
        (
            "a.html",
            "<style>a{content:\"<!--\";}</style><!--\nc\n-->\n",
            3,
            1,
            2,
        ),
        (
            "a.html",
            "<script>\n\nconst s = \"<!--\";\n</script>\n",
            4,
            3,
            0,
        ),
        (
            "a.svg",
            "<svg><script>\nconst s = \"<!--\";\n</script></svg>\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        (
            "a.html",
            "<!DOCTYPE html\n  \"<!--\nstill doctype\n\">\n<!-- real -->\n",
            5,
            4,
            1,
        ),
    ];
    for (fn_name, src, wl, wc, wcm) in cases {
        let got = count_str(fn_name, src);
        assert!(got.lines == wl && got.code == wc && got.comments == wcm);
        let sp = spec_of(fn_name);
        let want = count_bytes(src, sp);
        for size in SIZES {
            assert_eq!(chunked(src, sp, size), want);
        }
    }
    // `<!` deferral also holds when `F_MARKUP` is paired with a non-HTML block style.
    let alt = markup_with_slashes();
    let dt = "<!DOCTYPE html\n  \"x\n/* not comment\n\">\n/* real */\n";
    let want_dt = count_bytes(dt, alt);
    assert_eq!(lines_of(want_dt), Some([5, 4, 1, 0]));
    for size in SIZES {
        assert_eq!(chunked(dt, alt, size), want_dt);
    }
}

#[test]
fn yaml_column_zero_document_markers_and_flow_edge_cases_stay_consistent_across_chunks() {
    let cases = [
        ("--- 'a\n  # content\n  b'\n# real\n", 4, 3, 1),
        ("--- \"a\n  # content\n  b\"\n# real\n", 4, 3, 1),
        ("--- ['a\n# no']\n# real\n", 3, 2, 1),
        ("---\n'a\n# no'\n", 3, 3, 0),
        ("---\r\n'a\n# no'\n# real\n", 4, 3, 1),
        ("---\t'a\n# no'\n# real\n", 3, 2, 1),
        ("---- 'not marker\n# real\n", 2, 1, 1),
        ("---foo 'not marker\n# real\n", 2, 1, 1),
        ("  --- 'indented\n# real\n", 2, 1, 1),
        ("a: --- 'midline\n# real\n", 2, 1, 1),
        ("-- 'two dashes\n# real\n", 2, 1, 1),
        ("- 'col0 seq\n# no'\n# real\n", 3, 2, 1),
        ("---'no space\n# real\n", 2, 1, 1),
        ("---['no space\n# real']\n", 2, 1, 1),
        ("--- !str 'a\n# no'\n# real\n", 3, 2, 1),
        ("--- # cmt\n'a\n# no'\n# real\n", 4, 3, 1),
        ("---#notcmt 'a\n# real\n", 2, 1, 1),
        ("---: 'val\n# no'\n# real\n", 3, 2, 1),
        ("a: 1\n--- 'second doc\n# no'\n# real\n", 4, 3, 1),
        ("   \n--- 'after blank\n# no'\n# real\n", 4, 2, 1),
        ("msg: &a'b 'v\n# no'\n# real\n", 3, 2, 1),
        ("msg: &my-anchor 'v\n# no'\n# real\n", 3, 2, 1),
        ("{'a':'b\n# no'}\n# real\n", 3, 2, 1),
        ("msg: ]]] 'a\n# c\n", 2, 1, 1),
        ("msg: }}} 'a\n# c\n", 2, 1, 1),
    ];
    let sp = spec_of("a.yaml");
    for (src, wl, wc, wcm) in cases {
        let got = count_str("a.yaml", src);
        assert!(got.lines == wl && got.code == wc && got.comments == wcm);
        let want = count_bytes(src, sp);
        for size in SIZES {
            assert_eq!(chunked(src, sp, size), want);
        }
    }
}

#[test]
fn js_and_ts_regex_literals_escapes_and_character_classes_stay_consistent_across_chunks() {
    let js_sp = spec_of("a.js");
    let ts_sp = spec_of("a.ts");
    let jsx_sp = spec_of("a.jsx");
    let tsx_sp = spec_of("a.tsx");
    // Exact regression: `/*` inside a character class must not open a block comment.
    let reg = "const re = /[/*]/;\nlet x = 1;\n";
    let r_js = count_str("a.js", reg);
    assert!(r_js.lines == 2 && r_js.code == 2 && r_js.comments == 0);
    let r_ts = count_str("a.ts", reg);
    assert!(r_ts.lines == 2 && r_ts.code == 2 && r_ts.comments == 0);
    let want_reg = count_bytes(reg, js_sp);
    for size in SIZES {
        assert_eq!(chunked(reg, js_sp, size), want_reg);
        assert_eq!(chunked(reg, ts_sp, size), want_reg);
        assert_eq!(chunked(reg, jsx_sp, size), want_reg);
        assert_eq!(chunked(reg, tsx_sp, size), want_reg);
    }
    // Regex bodies, escapes, character classes, expression-start contexts, and division.
    let cases = [
        ("const re = /a\\/\\*b/;\nlet x = 1;\n", 2, 2, 0),
        ("const re = /a\\\\/; /*\ncomment\n*/\nlet x = 1;\n", 4, 2, 2),
        ("const re = /[\\]/*]/;\nlet x = 1;\n", 2, 2, 0),
        ("const re = /[\\\\]/; /*\ncomment\n*/\n", 3, 1, 2),
        ("const re = /[[]/; /*\ncomment\n*/\n", 3, 1, 2),
        ("const re = /[\"'`/*]/;\n// c\n", 2, 1, 1),
        ("const re = /[\"/*]/;\n// c\n", 2, 1, 1),
        ("const re = /['/*]/;\n// c\n", 2, 1, 1),
        ("const re = /[`/*]/;\n// c\n", 2, 1, 1),
        ("const re = /\"`'/;\n// c\n", 2, 1, 1),
        ("const re = /[/*]//* \ncomment\n*/;\n", 3, 2, 1),
        ("const re = /[/*]/// trailing\nlet x = 1;\n", 2, 2, 0),
        ("return /[/*]/;\nlet x = 1;\n", 2, 2, 0),
        ("return/[/*]/;\nlet x = 1;\n", 2, 2, 0),
        ("return /* c */ /[/*]/;\nlet x = 1;\n", 2, 2, 0),
        ("export default /[/*]/;\nlet x = 1;\n", 2, 2, 0),
        ("const f = () => /[/*]/;\nlet x = 1;\n", 2, 2, 0),
        ("/[/*]/.test(s);\nlet x = 1;\n", 2, 2, 0),
        ("const re =\n  /[/*]/;\nlet x = 1;\n", 3, 3, 0),
        ("if (!/[/*]/.test(s)) {\n  let x = 1;\n}\n", 3, 3, 0),
        ("const b = x instanceof /[/*]/;\nlet x = 1;\n", 2, 2, 0),
        ("const x = a+++/[/*]/;\nlet y = 1;\n", 2, 2, 0),
        ("const x = a / /[/*]/;\nlet y = 1;\n", 2, 2, 0),
        ("const re = /unterminated /*\nlet x = 1;\n// c\n", 3, 2, 1),
        ("const re = /unterminated \\\n// c\n", 2, 1, 1),
        ("const re = /[unterminated \\\n// c\n", 2, 1, 1),
        ("const x = /*/;\nlet y = 1;\n", 2, 1, 1),
        ("const x = a / b / c;\n", 1, 1, 0),
        ("const x = a / b /*\ncomment\n*/ / c;\n", 3, 2, 1),
        ("const x = (a + b) / c /*\ncomment\n*/;\n", 3, 2, 1),
        ("const x = a++ / b /*\ncomment\n*/;\n", 3, 2, 1),
        ("const x = a-- / b /*\ncomment\n*/;\n", 3, 2, 1),
        ("const x = a! / b /*\ncomment\n*/;\n", 3, 2, 1),
        ("const x = obj.return / b /*\ncomment\n*/;\n", 3, 2, 1),
        ("const x = obj.\nreturn / b /*\ncomment\n*/;\n", 4, 3, 1),
        ("const x = ret/*c*/urn / b /*\ncomment\n*/;\n", 3, 2, 1),
        ("const x = ainstanceof / 2 /*\ncomment\n*/\n", 3, 1, 2),
        ("const x = /a/g / b /*\ncomment\n*/;\n", 3, 2, 1),
        // Object literals and fn/class expressions divide; blocks allow regex.
        ("const x = {} / 2; /*\ncomment\n*/\n", 3, 1, 2),
        ("const x = { a: 1 } / 2; /*\ncomment\n*/\n", 3, 1, 2),
        ("export default {} / 2; /*\ncomment\n*/\n", 3, 1, 2),
        ("const f = function() {} / 2; /*\ncomment\n*/\n", 3, 1, 2),
        ("const f = function of() {} / 2; /*\ncomment\n*/\n", 3, 1, 2),
        (
            "const f = async function() {} / 2; /*\ncomment\n*/\n",
            3,
            1,
            2,
        ),
        (
            "const C = class extends getBase(1) {} / 2; /*\ncomment\n*/\n",
            3,
            1,
            2,
        ),
        ("{ a(); } /[/*]/.test(s);\nlet x = 1;\n", 2, 2, 0),
        ("if (a) {} /[/*]/.test(s);\nlet x = 1;\n", 2, 2, 0),
        (
            "function f(a = {}) {} /[/*]/.test(s);\nlet x = 1;\n",
            2,
            2,
            0,
        ),
        (
            "export default function() {} /[/*]/.test(s);\nlet x = 1;\n",
            2,
            2,
            0,
        ),
        (
            "const x = 1 // c\nfunction f() {} /[/*]/.test(s);\nlet y = 1;\n",
            3,
            3,
            0,
        ),
        ("try {} catch (e) {} /[/*]/.test(s);\nlet x = 1;\n", 2, 2, 0),
        (
            "switch (x) { case a ? b : c: {} /[/*]/.test(s); }\nlet y = 1;\n",
            2,
            2,
            0,
        ),
        (
            "switch (x) { case'a':{} /[/*]/.test(s); }\nlet y = 1;\n",
            2,
            2,
            0,
        ),
        ("label: { a(); } /[/*]/.test(s);\nlet x = 1;\n", 2, 2, 0),
        // `of` only opens a regex in a for-of header after its LHS binding.
        (
            "const of = 10; const x = of / 2; /*\ncomment\n*/\n",
            3,
            1,
            2,
        ),
        ("const of = 10; const x = of/2; /*\ncomment\n*/\n", 3, 1, 2),
        ("const x = obj.of / 2; /*\ncomment\n*/\n", 3, 1, 2),
        ("for (const x of /[/*]/) {}\nlet y = 1;\n", 2, 2, 0),
        ("for (const x of/[/*]/) {}\nlet y = 1;\n", 2, 2, 0),
        (
            "for (let { a = of / 2 } of /[/*]/) {}\nlet y = 1;\n",
            2,
            2,
            0,
        ),
        ("for (const of of /[/*]/) {}\nlet y = 1;\n", 2, 2, 0),
        ("for (const x of of / 2) {} /*\ncomment\n*/\n", 3, 1, 2),
        ("for (let i = of / 2; false;) {} /*\ncomment\n*/\n", 3, 1, 2),
        ("for (of / 2; false;) {} /*\ncomment\n*/\n", 3, 1, 2),
        ("for (let / 2; false;) {} /*\ncomment\n*/\n", 3, 1, 2),
        (
            "async function g() { for await (const x of /[/*]/) {} }\nlet y = 1;\n",
            2,
            2,
            0,
        ),
        // Control-header parens allow regex; grouping/call parens divide.
        ("if (ready) /[/*]/.test(s);\nlet x = 1;\n", 2, 2, 0),
        ("if (ready)/[/*]/.test(s);\nlet x = 1;\n", 2, 2, 0),
        ("if ((a + b) / 2) /[/*]/.test(s);\nlet x = 1;\n", 2, 2, 0),
        ("while (ready) /[/*]/.test(s);\nlet x = 1;\n", 2, 2, 0),
        (
            "for (let i = 0; i < 1; i++) /[/*]/.test(s);\nlet x = 1;\n",
            2,
            2,
            0,
        ),
        ("with (obj) /[/*]/.test(s);\nlet x = 1;\n", 2, 2, 0),
        ("do {} while (a) /[/*]/.test(s);\nlet x = 1;\n", 2, 2, 0),
        ("const x = foo(a) / 2; /*\ncomment\n*/\n", 3, 1, 2),
        ("const x = obj.if(a) / 2; /*\ncomment\n*/\n", 3, 1, 2),
        (
            "const x = Promise.resolve().catch(f) / 2; /*\ncomment\n*/\n",
            3,
            1,
            2,
        ),
    ];
    for (src, wl, wc, wcm) in cases {
        let got_js = count_str("a.js", src);
        assert!(got_js.lines == wl && got_js.code == wc && got_js.comments == wcm);
        let want = count_bytes(src, js_sp);
        for size in SIZES {
            assert_eq!(chunked(src, js_sp, size), want);
            assert_eq!(chunked(src, ts_sp, size), want);
        }
    }
    // JSX/TSX closing and self-closing slashes apply only inside tag context.
    let jsx_cases = [
        ("<div>hi</div> /*\ncomment\n*/\n", 3, 1, 2),
        ("<Tag a={1} /> /*\ncomment\n*/\n", 3, 1, 2),
        ("<>hi</> /*\ncomment\n*/\n", 3, 1, 2),
        ("const re = />[/*]/;\nlet x = 1;\n", 2, 2, 0),
        (
            "const el = <Tag a={1} />;\nconst re = />[/*]/;\nlet x = 1;\n",
            3,
            3,
            0,
        ),
        ("const el = <Tag a={/>[/*]/} />;\nlet x = 1;\n", 2, 2, 0),
        ("const el = <Tag a={x > 1} /> /*\ncomment\n*/\n", 3, 1, 2),
        ("const el = <Tag a=\">\" /> /*\ncomment\n*/\n", 3, 1, 2),
        (
            "const el = <Tag a={<Inner />} /> /*\ncomment\n*/\n",
            3,
            1,
            2,
        ),
        ("const x = a << b ? />[/*]/ : 0;\nlet y = 1;\n", 2, 2, 0),
        (
            "const el = <div>text <Tag a={1} /></div> /*\ncomment\n*/\n",
            3,
            1,
            2,
        ),
        ("const x = a</>[/*]/;\nlet y = 1;\n", 2, 2, 0),
    ];
    for (src, wl, wc, wcm) in jsx_cases {
        let got_jsx = count_str("a.jsx", src);
        assert!(got_jsx.lines == wl && got_jsx.code == wc && got_jsx.comments == wcm);
        let got_tsx = count_str("a.tsx", src);
        assert!(got_tsx.lines == wl && got_tsx.code == wc && got_tsx.comments == wcm);
        let want = count_bytes(src, jsx_sp);
        for size in SIZES {
            assert_eq!(chunked(src, jsx_sp, size), want);
            assert_eq!(chunked(src, tsx_sp, size), want);
        }
    }
    let tsx_cases = [
        ("const re = />[/*]/;\nlet x = 1;\n", 2, 2, 0),
        ("const el = <Tag<T> a={1} /> /*\ncomment\n*/\n", 3, 1, 2),
        (
            "const el = <Tag<() => void> a={1} /> /*\ncomment\n*/\n",
            3,
            1,
            2,
        ),
        ("const f = <T,>(x: T) => />[/*]/;\nlet y = 1;\n", 2, 2, 0),
        (
            "const f = <T extends \"a\" | \"b\">(x: T) => a<b\nconst re = />[/*]/;\nlet y = 1;\n",
            3,
            3,
            0,
        ),
        (
            "type F = <T>(x: T) => T;\nif (ready) />[/*]/.test(s);\nlet y = 1;\n",
            3,
            3,
            0,
        ),
    ];
    for (src, wl, wc, wcm) in tsx_cases {
        let got = count_str("a.tsx", src);
        assert!(got.lines == wl && got.code == wc && got.comments == wcm);
        let want = count_bytes(src, tsx_sp);
        for size in SIZES {
            assert_eq!(chunked(src, tsx_sp, size), want);
        }
    }
    // Non-JS languages keep normal `/*` scanning.
    let c_got = count_str("a.c", "int x = /[/*]/;\nint y = 1;\n");
    assert!(c_got.lines == 2 && c_got.code == 1 && c_got.comments == 1);
    // NUL bytes inside regex bodies, character classes, and escapes still mark the file binary.
    let nuls = [
        "const r = /a",
        "const r = /[a",
        "const r = /a\\",
        "const r = /[a\\",
    ];
    for start in nuls {
        let bin = format!("{start}\0]/;\n");
        assert!(count_bytes(&bin, js_sp).is_none());
        assert!(chunked(bin, js_sp, 1).is_none());
    }
}

#[test]
fn r2_markup_trailing_whitespace_lf_and_yaml_prop_flow_delimiters() {
    assert_eq!(
        lines_of(count_bytes(b"   ", spec("HTML"))),
        Some([1, 0, 0, 1])
    );
    assert_eq!(
        lines_of(count_bytes(b"   \r", spec("XML"))),
        Some([1, 0, 0, 1])
    );
    assert_eq!(
        lines_of(count_bytes(b"<p>ok</p>\n  ", spec("HTML"))),
        Some([2, 1, 0, 1])
    );
    assert_eq!(
        lines_of(count_bytes(b"<script>\n   ", spec("HTML"))),
        Some([2, 1, 0, 1])
    );
    assert_eq!(
        lines_of(count_bytes(b"<div\n", spec("HTML"))),
        Some([1, 1, 0, 0])
    );
    assert_eq!(
        lines_of(count_bytes(b"<div\n  ", spec("HTML"))),
        Some([2, 1, 0, 1])
    );
    assert_eq!(
        lines_of(count_bytes(b"<div\n  a", spec("HTML"))),
        Some([2, 2, 0, 0])
    );
    assert_eq!(
        lines_of(count_bytes(b"[&a,'x\n# not a comment\n']\n", spec("YAML"))),
        Some([3, 3, 0, 0])
    );
    assert_eq!(
        lines_of(count_bytes(
            b"[&a]\nfoo: bar,'x\n# real comment\n'\n",
            spec("YAML")
        )),
        Some([4, 3, 1, 0])
    );
    assert_eq!(
        lines_of(count_bytes(b"[!t['x\n# not a comment\n']]\n", spec("YAML"))),
        Some([3, 3, 0, 0])
    );
}

#[test]
fn w2_simd_token_lut_risky_js_slash_yaml_html_64b_spans_inline_blocks_escapes_and_raw_strings() {
    assert_eq!(
        lines_of(count_bytes(
            b"const s = `a\n// not cmt\n`                                                \n",
            spec("Go")
        )),
        Some([3, 3, 0, 0])
    );
    let bg = "x\0y                                                                \n";
    assert!(count_bytes(bg, spec("Go")).is_none());
    assert_eq!(lines_of(count_bytes(b"const s = \"caf\xc3\xa9\"; // c\n// c2\n                                                                \n", spec("Go"))), Some([3, 1, 1, 1]));
    assert_eq!(
        lines_of(count_bytes(b"/**//\"\n// c\n", spec("JavaScript"))),
        Some([2, 1, 1, 0])
    );
    assert_eq!(
        lines_of(count_bytes(b"/*\n*//\"\n// c\n", spec("JavaScript"))),
        Some([3, 1, 2, 0])
    );
    assert_eq!(lines_of(count_bytes(b"const a = x / y; // c\n// c2\n                                                                ", spec("JavaScript"))), Some([3, 1, 1, 1]));
    assert_eq!(lines_of(count_bytes(b"const x = <a/>; const y = 'hi'; // it's\n// c\n                                                                ", spec("JSX"))), Some([3, 1, 1, 1]));
    assert_eq!(lines_of(count_bytes(b"  # c1 # c2\nk: v # inline\na#b: 1\n  \n  # c3\n                                                                \n", spec("YAML"))), Some([6, 2, 2, 2]));
    assert_eq!(lines_of(count_bytes(b"                                                                \n  # don't\nk: \"a\n# not cmt\n\"\n                                                                \n", spec("YAML"))), Some([6, 3, 1, 2]));
    let by = "k: 1\n          \0                                                                \n";
    assert!(count_bytes(by, spec("YAML")).is_none());
    assert_eq!(lines_of(count_bytes(b"k: caf\xc3\xa9\n  # h\xc3\xa9\n                                                                \n", spec("YAML"))), Some([3, 1, 1, 1]));
    assert_eq!(lines_of(count_bytes(b"<!-- c -->\n<div>a</div>\n<p x=\"1\">b</p>\n<!---->\n  \n                                                                \n", spec("HTML"))), Some([6, 2, 2, 2]));
    assert_eq!(lines_of(count_bytes(b"<div a=\"x\n<!-- not cmt -->\n\">y</div>\n                                                                \n", spec("HTML"))), Some([4, 3, 0, 1]));
    assert_eq!(lines_of(count_bytes(b"  <script>x\n<!-- not cmt -->\n</script>\n                                                                \n", spec("HTML"))), Some([4, 3, 0, 1]));
    assert_eq!(lines_of(count_bytes(b"<p>caf\xc3\xa9</p>\n<!-- h\xc3\xa9 -->\n                                                                \n", spec("HTML"))), Some([3, 1, 1, 1]));
    assert_eq!(lines_of(count_bytes(b"/* a /* b */ c */\n/* d */\nlet c = '\\n';\nlet r = r#\"a\"b\"#;\n                                                                \n", spec("Rust"))), Some([5, 2, 2, 1]));
    let br =
        "let s = r#\"a\"\0\"#;\n                                                                \n";
    assert!(count_bytes(br, spec("Rust")).is_none());
    let br2 = "let s = r#\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\0\"#;\n";
    assert!(count_bytes(br2, spec("Rust")).is_none());
    assert_eq!(
        lines_of(count_bytes(
            b"let x = \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\\\"//not\n// c\n",
            spec("C")
        )),
        Some([2, 2, 0, 0])
    );
    assert_eq!(lines_of(count_bytes(b"/* x */ int a = 1; /* y */\n/* z */\n// c\n                                                                \n", spec("C"))), Some([4, 1, 2, 1]));
    // R2 regressions: Swift raw triple-quoted string, markup post-LF/cross-chunk quotes, JS inline block trailing ws.
    assert_eq!(lines_of(count_bytes(b"let s = #\"\"\"\n\"\"\"\n// inside raw string\n\"\"\"#\n// real\n                                                                \n", spec("Swift"))), Some([6, 4, 1, 1]));
    assert_eq!(lines_of(count_bytes(b"let s = #\"\"\"\n\"\"\"\n// inside raw string\n\"\"\"#\n                                                                \n", spec("Swift"))), Some([5, 4, 0, 1]));
    assert_eq!(lines_of(count_bytes(b"const char* s = R\"\"\"(\n// inside cpp raw\n)\"\"\";\n                                                                \n", spec("C++"))), Some([4, 3, 0, 1]));
    assert_eq!(
        lines_of(count_bytes(
            b"<div a=\n\"x>\n<!-- c -->\n\"                                                \n",
            spec("HTML")
        )),
        Some([4, 4, 0, 0])
    );
    assert_eq!(lines_of(count_bytes(b"<div aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n\"x>\n<!-- c -->\n\"\n                                                                \n", spec("HTML"))), Some([5, 4, 0, 1]));
    let mut sh = State::new();
    let mut ch = Counts::default();
    assert_eq!(
        scan(
            b"<div aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            spec("HTML"),
            &mut sh,
            &mut ch,
            true
        ),
        Some(64)
    );
    assert_eq!(
        scan(
            b"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n",
            spec("HTML"),
            &mut sh,
            &mut ch,
            true
        ),
        Some(64)
    );
    assert_eq!(
        scan(
            b"\"x>\n<!-- c -->\n\"",
            spec("HTML"),
            &mut sh,
            &mut ch,
            false
        ),
        Some(16)
    );
    assert!(ch.lines == 4 && ch.code == 4 && ch.comments == 0 && ch.blanks == 0);
    assert_eq!(
        lines_of(count_bytes(
            b"const r = /a/; \"\"\n/*\n   ",
            spec("JavaScript")
        )),
        Some([3, 1, 1, 1])
    );
    assert_eq!(
        lines_of(count_bytes(
            b"const r = /a/; \"\"\n/*\n",
            spec("JavaScript")
        )),
        Some([2, 1, 1, 0])
    );
    let mut sj = State::new();
    let mut cj = Counts::default();
    assert_eq!(
        scan(b"/*\n   ", spec("JavaScript"), &mut sj, &mut cj, true),
        Some(6)
    );
    assert_eq!(
        lines_of(finish(&Buffer::default(), spec("JavaScript"), &mut sj, cj)),
        Some([2, 0, 1, 1])
    );
}
