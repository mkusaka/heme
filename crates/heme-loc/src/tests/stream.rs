//! Files that are read and counted in pieces.
use super::*;
use crate::scan::count_fd;
use crate::sys;
use std::os::fd::AsRawFd;

const MARK: &str = "\u{feff}";

fn count_file(path: &str, spec: Spec, buf: &mut Buffer) -> Option<Counts> {
    let fd = sys::open(path.as_bytes(), 0).unwrap();
    count_fd(fd.as_raw_fd(), spec, buf, None).unwrap()
}

#[track_caller]
fn written(d: &Dir, name: &str, text: impl AsRef<[u8]>, buf: &mut Buffer) -> Option<Counts> {
    count_file(&d.write(name, text), spec_of(name), buf)
}

#[test]
fn streaming_file_count_handles_256_kib_files_giant_single_line_and_trailing_binary_nul() {
    let d = Dir::new();
    let mut buf = Buffer::with_capacity(READ_CHUNK);
    let mut text = "let v: u64 = 1234567890 // c\n".repeat(10_000) + "// final comment line\n";
    let c = written(&d, "big.blood", &text, &mut buf);
    assert_eq!(lines_of(c), Some([10_001, 10_000, 1, 0]));
    assert_eq!(c.unwrap().bytes, text.len() as u64);
    // One line of more than 256 KiB must make progress, and the buffer must not grow with it.
    let c = written(&d, "wide.py", "#".repeat(270_000), &mut buf);
    assert_eq!(lines_of(c), Some([1, 0, 1, 0]));
    assert_eq!(c.unwrap().bytes, 270_000);
    text.push('\0');
    assert_eq!(written(&d, "late_bin.blood", &text, &mut buf), None);
}

#[test]
fn leading_utf_8_bom_is_skipped_at_file_start_for_both_in_memory_and_streaming_counts() {
    let count = |file: &str, text: String| {
        let c = count_bytes(&text, spec_of(file)).unwrap();
        assert_eq!(c.bytes, text.len() as u64);
        lines_of(Some(c)).unwrap()
    };
    let text = format!("{MARK}// comment\nlet x = 1\n");
    assert_eq!(count("a.blood", text), [2, 1, 1, 0]);
    assert_eq!(
        count("a.rs", format!("{MARK}  /* block */\n\n")),
        [2, 0, 1, 1]
    );
    assert_eq!(count("a.blood", MARK.into()), [0, 0, 0, 0]);
    // On the second line it is code.
    let text = format!("// first\n{MARK}// second\n");
    assert_eq!(count("a.blood", text), [2, 1, 1, 0]);

    let d = Dir::new();
    let line = "// padded comment line to exceed 256 KiB cleanly\n";
    let text = format!("{MARK}{}", line.repeat(6000));
    let c = written(
        &d,
        "big_bom.rs",
        text,
        &mut Buffer::with_capacity(READ_CHUNK),
    );
    assert_eq!(lines_of(c), Some([6000, 0, 6000, 0]));
}

#[test]
fn streaming_giant_256_kib_single_line_comments_and_chunk_boundary_delimiters_match_count_bytes_exactly()
 {
    for (file, text) in [
        (
            "a.rs",
            "/* a /* b */ c */ let s = br##\" \"# // no\n\"##; let c = '\"';\nfoo_r\"\\\" // in\";\n// R1\n// R2\n",
        ),
        (
            "a.cpp",
            "auto a = u8R\"tag()\"\"\n// no\n)tag\"; auto b = fooR\"(\\\"\";\n// R1\n// R2\n",
        ),
        (
            "a.swift",
            "let a = #\"\" // no\n\"#; let b = ##\"\"\"\n\"\"\"#\n\"\"\"##\n// R1\n// R2\n",
        ),
        (
            "a.lua",
            "--[==[\n]=] cmt\n]==]\nlocal s = [=[-- no\n]=]\n-- R1\n-- R2\n",
        ),
        (
            "a.py",
            "x = \"\"\"a\"\"\"\"\ny = '''b'''''\nz = \"\"\"c\"\"\"\"\"\"d\"\"\"\n# R1\n# R2\n",
        ),
        (
            "a.sh",
            "echo $# ${#v} a#b \"s\n# no\n\";# cmt\n# R1\n# R2\n",
        ),
        ("a.html", "<!-- cmt\n-- still -->\n<div>hi</div>\n"),
        (
            "a.hs",
            "{- a {- b -} c -}\nmain = pure () -- trail\n-- R1\n",
        ),
    ] {
        let spec = spec_of(file);
        let want = count_bytes(text, spec);
        for size in SIZES {
            assert_eq!(chunked(text, spec, size), want, "{file} {size}");
        }
    }

    // Lines that are longer than one read, with something at its end.
    let d = Dir::new();
    let mut buf = Buffer::with_capacity(READ_CHUNK);
    let long = "A".repeat(300_000);
    let text = format!("// {long} /* fake \"str\nlet a = 1;\nlet b = 2;\n// R2\n");
    let c = written(&d, "sourcemap.js", text, &mut buf);
    assert_eq!(lines_of(c), Some([4, 2, 2, 0]));
    let text = format!("let x = 1; // {long} /* fake\nlet y = 2;\nlet z = 3;\n");
    let c = written(&d, "trail.rs", text, &mut buf);
    assert_eq!(lines_of(c), Some([3, 3, 0, 0]));
    let comment = "a".repeat(262_141);
    let text = format!("/*{comment}*/   \nlet a = 1;\nlet b = 2;\nlet c = 3;\n");
    let c = written(&d, "split_close.rs", text, &mut buf);
    assert_eq!(lines_of(c), Some([4, 3, 1, 0]));
}

#[test]
fn count_fd_grows_undersized_buffers_and_streams_256_kib_bom_crlf_block_comment_and_utf_8_boundaries()
 {
    let d = Dir::new();
    let rust = spec_of("a.rs");
    // The file and what its content gives in memory. The bytes around the end of the first read
    // are those that the test is about.
    let file = |name: &str, text: &str, around: [u8; 2]| {
        assert_eq!(text.as_bytes()[READ_CHUNK - 1..][..2], around);
        let want = count_bytes(text, rust);
        assert_eq!(want.unwrap().bytes, text.len() as u64);
        (d.write(name, text), want)
    };

    // A line end of two bytes in two reads.
    let mut text = format!("{MARK}// bom header\r\n\r\n");
    text += &"let x = 1 // note\n".repeat(14_560);
    text += &format!("let pad = \"{}\"\r\n", "a".repeat(31));
    assert_eq!(text.len(), READ_CHUNK + 1);
    text += "// after crlf\r\n   \t\r\n/* open\n\n   close */\n";
    text += &"let y = 2\n".repeat(4000);
    assert!(text.len() > 300_000);
    let (path, want) = file("bom_crlf.blood", &text, *b"\r\n");
    let mut buf = Buffer::default();
    assert_eq!(buf.capacity(), 0);
    assert_eq!(count_file(&path, rust, &mut buf), want);
    assert!(buf.capacity() >= READ_CHUNK);
    buf = Buffer::with_capacity(READ_CHUNK);
    assert_eq!(count_file(&path, rust, &mut buf), want);
    assert_eq!(lines_of(want), Some([18_568, 18_561, 4, 3]));

    // The end of a comment in two reads, and a buffer that is too small and not empty.
    let comment = "a".repeat(262_138);
    let text = format!("{MARK}/*{comment}*/\nlet after = 1\n// tail\n");
    let (path, want) = file("bom_blk.blood", &text, *b"*/");
    let mut tiny = Buffer::with_capacity(16);
    tiny.push(b"stale");
    assert!(tiny.capacity() < READ_CHUNK);
    assert_eq!(count_file(&path, rust, &mut tiny), want);
    assert!(tiny.capacity() >= READ_CHUNK);
    buf = Buffer::with_capacity(READ_CHUNK);
    assert_eq!(count_file(&path, rust, &mut buf), want);
    assert_eq!(lines_of(want), Some([3, 1, 2, 0]));

    // What a full buffer held before does not matter.
    let text = format!("/*{}*/\n// mid\n\nlet ok = 1\n", "a".repeat(262_141));
    let (path, want) = file("raw_blk.blood", &text, *b"*/");
    buf = Buffer::with_capacity(READ_CHUNK);
    buf.push(b"// leftover\n");
    assert_eq!(count_file(&path, rust, &mut buf), want);
    assert_eq!(lines_of(want), Some([4, 1, 2, 1]));
    // Nor does it in one that has grown.
    assert!(buf.capacity() > READ_CHUNK);
    buf.push(b"// stale oversized\n");
    assert_eq!(count_file(&path, rust, &mut buf), want);

    // A character of four bytes in two reads.
    let mut text = format!("{MARK}let s = \"{}🔥\"\n// 中\n", "a".repeat(262_130));
    let (path, want) = file("bom_utf8.blood", &text, [0x9f, 0x94]);
    buf = Buffer::with_capacity(READ_CHUNK);
    assert_eq!(count_file(&path, rust, &mut buf), want);
    assert_eq!(lines_of(want), Some([2, 1, 1, 0]));

    // Small files, and a NUL at the end of a large one.
    for (text, lines) in [
        (String::new(), [0, 0, 0, 0]),
        (MARK.into(), [0, 0, 0, 0]),
        (format!("{MARK}// c\nx\n"), [2, 1, 1, 0]),
    ] {
        let c = count_file(&d.write("small.blood", &text), rust, &mut buf).unwrap();
        assert_eq!((c.files, c.bytes), (1, text.len() as u64));
        assert_eq!(lines_of(Some(c)), Some(lines));
    }
    text.push('\0');
    buf = Buffer::with_capacity(READ_CHUNK);
    let nul = count_file(&d.write("late_nul.blood", text), rust, &mut buf);
    assert_eq!(nul, None);

    // A descriptor that cannot be read.
    let only_writes = std::fs::File::create(d.at("small.blood")).unwrap();
    let failed = count_fd(only_writes.as_raw_fd(), rust, &mut buf, None);
    assert_eq!(failed, Err(libc::EBADF));
}

#[test]
fn step_stream_buf_keeps_carry_bounded_after_short_html_prefixes_and_long_lines() {
    let html = spec_of("a.html");
    let zero = Counts::default();
    let one = |bytes: usize| Counts {
        files: 1,
        bytes: bytes as u64,
        ..zero
    };
    for text in ["<svg>\n", "<scrip\n", "<script>\n</scrip\n"] {
        let mut buf = Buffer::default();
        buf.push(text.as_bytes());
        assert!(step(&mut buf, html, &mut State::new(), &mut { zero }));
        assert_eq!(buf.len(), 0);
    }

    // What waits for more: `<!` without its third byte, but neither `<p` nor `<!` and a line end.
    let alt = markup_with_slashes();
    let (mut st, mut c) = (State::new(), zero);
    for (text, used) in [("<!", 0), ("<!\n", 3), ("<p", 2)] {
        assert_eq!(scan(text, alt, &mut st, &mut c, true), Some(used));
    }
    // And the names of tags without the byte after them.
    let (mut st, mut c) = (State::new(), zero);
    for (text, used) in [
        ("<style", 0),
        ("<style>", 7),
        ("</style", 0),
        ("</style>", 8),
        ("<script", 0),
        ("<script>", 8),
        ("</script", 0),
        ("</script>", 9),
    ] {
        assert_eq!(scan(text, html, &mut st, &mut c, true), Some(used));
    }

    // If something at the end of a line waits, the bytes behind that line are there already.
    let mut buf = Buffer::default();
    buf.push(b"'\naaaaaaaaaaaaa");
    let rust = spec_of("a.rs");
    assert!(step(&mut buf, rust, &mut State::new(), &mut one(15)));
    assert_eq!(buf.len(), 0);

    // A long line after a short start is used up as it comes.
    let slab = [b'a'; 100_000];
    for (start, lines) in [
        ("<svg>\n", 2),
        ("<scrip\n", 2),
        ("<script>\n</scrip\n", 3),
        ("<\n", 2),
        ("  <\n", 2),
    ] {
        let mut buf = Buffer::with_capacity(READ_CHUNK);
        let (mut st, mut c) = (State::new(), one(start.len() + 400_000));
        buf.push(start.as_bytes());
        let mut drained = false;
        for _ in 0..4 {
            buf.push(&slab);
            assert!(step(&mut buf, html, &mut st, &mut c));
            assert!(buf.len() < READ_CHUNK);
            drained |= buf.len() <= 64;
        }
        assert!(drained);
        let want = count_bytes([start.as_bytes(), &slab.repeat(4)].concat(), html);
        let got = finish(&buf, html, &mut st, c);
        assert_eq!(got, want);
        assert_eq!(lines_of(got), Some([lines, lines, 0, 0]));
    }

    // A comment that starts in two parts behind such a line end.
    let mut buf = Buffer::default();
    let (mut st, mut c) = (State::new(), one(14));
    buf.push(b"<\n<!");
    assert!(step(&mut buf, html, &mut st, &mut c));
    assert_eq!(buf.len(), 2);
    buf.push(b"-- c -->\n\n");
    assert!(step(&mut buf, html, &mut st, &mut c));
    assert_eq!(buf.len(), 0);
    let want = count_bytes("<\n<!-- c -->\n\n", html);
    assert_eq!(finish(&buf, html, &mut st, c), want);

    for (text, lines, code, comments) in [
        ("<script>\nconst s = \"<!--\";\n</script", 3, 3, 0),
        ("<style>\n.a { content: \"<!--\"; }\n</style", 3, 3, 0),
        ("<script-foo>\n<!-- real -->\n</script-foo>\n", 3, 2, 1),
        (
            "<script data-a=1/2>\nconst s = \"<!--\";\n</script>\n<!-- real -->\n",
            4,
            3,
            1,
        ),
        ("<svg>\n<!-- real -->\n</svg>\n", 3, 2, 1),
        ("<span>\n<!-- real -->\n</span>\n", 3, 2, 1),
        ("<strong>\n<!-- real -->\n</strong>\n", 3, 2, 1),
        ("<s\n>\n<!-- real -->\n</s>\n", 4, 3, 1),
        (
            "<script>\n</div>\n</span>\n</p>\n<!-- not -->\n</script>\n<!-- real -->\n",
            7,
            6,
            1,
        ),
        ("<style>a{}</style>", 1, 1, 0),
    ] {
        let want = count_str("a.html", text);
        assert_eq!(
            (want.lines, want.code, want.comments),
            (lines, code, comments)
        );
        for size in SIZES {
            assert_eq!(chunked(text, html, size), Some(want));
        }
    }
}
