use super::*;
use crate::compile::make_fixed;
use crate::needle::spare_max;
use crate::stream::{STREAM_CHUNK, stream_rem};
use std::os::unix::fs::MetadataExt;

#[test]
fn stream_meta_guards_text_anchors_and_enables_safe_global_multiline_streaming() {
    assert!(engine("(?m)^foo$", "BAR").can_stream());
    for find in ["(?m)^foo(?-m)bar$", r"foo\z", r"\Afoo", r"(?m)^foo(?!\n)"] {
        assert!(!engine(find, "BAR").can_stream(), "{find}");
    }
}

#[test]
fn streaming_large_in_place_file_replacement_preserves_prefix_miss_skips_rewrite_and_handles_multiline()
 {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("big.txt");
    let data = "alpha beta \n".repeat(25_000) + "TAIL_KEY=42\n";
    std::fs::write(&path, &data).unwrap();
    let inode = || std::fs::metadata(&path).unwrap().ino();
    let before = inode();
    let run = |words: &[&str], summary: &str| {
        let mut words = words.to_vec();
        words.insert(0, "--json");
        words.push(path.to_str().unwrap());
        let (code, out, err) = run_cap(&words, "");
        assert_eq!((code, &err[..]), (0, ""));
        assert!(out.contains(summary), "{out}");
    };
    let tail = || {
        let after = read(&path);
        assert_eq!(after.len(), data.len());
        after[after.len() - 12..].to_string()
    };

    run(&["-F", "NEVER_PRESENT", "X"], "\"files_changed\":0");
    assert_eq!(inode(), before);

    let one = "\"files_changed\":1,\"replacements\":1}";
    run(&["(TAIL_KEY)=([0-9]+)", "$2:$1"], one);
    assert_eq!(tail(), "42:TAIL_KEY\n");
    run(&["(?m)^42:", "99:"], one);
    assert_eq!(tail(), "99:TAIL_KEY\n");

    // Once the limit is reached the rest is copied as it is.
    run(&["-F", "-n", "2", "alpha", "ALPHA"], "\"replacements\":2");
    assert_eq!(tail(), "99:TAIL_KEY\n");
    let after = read(&path);
    assert_eq!(&after[..36], "ALPHA beta \nALPHA beta \nalpha beta \n");
}

/// Runs over standard input that arrives in reads of `max_read` bytes.
fn run_live_stdin(
    words: &[&str],
    data: impl AsRef<[u8]>,
    max_read: usize,
) -> (u8, Vec<u8>, String) {
    let mut t = Tape::new(data, max_read);
    let code = t.run(words);
    (code, t.stdout, t.stderr)
}

#[track_caller]
fn live(words: &[&str], data: impl AsRef<[u8]>, max_read: usize, want: impl AsRef<[u8]>) {
    let (code, out, err) = run_live_stdin(words, data, max_read);
    assert_eq!((code, &err[..]), (0, ""));
    assert_eq!(out, want.as_ref());
}

#[test]
fn live_multi_chunk_stdin_streaming_matches_batch_replace_bytes_across_boundaries_engines_limits_invalid_utf8_and_errors()
 {
    // Matches split between tiny reads, with replacements of any length.
    let payload = "abcdef abcde abc ab a\nabc";
    for size in [1, 2, 3, 7, 64] {
        for repl in ["XYZ", "Q", "12345"] {
            let want = payload.replace("abc", repl);
            live(&["-F", "abc", repl], payload, size, want);
        }
    }

    let words = "foo fooé éfoo —foo— foobar foo";
    for size in [2, 3, 5, 9] {
        let blank = ["-F", "-f", "w", "foo", "   "];
        live(&blank, words, size, "    fooé éfoo —   — foobar    ");
        let same = ["-F", "-f", "w", "foo", "BAR"];
        live(&same, words, size, "BAR fooé éfoo —BAR— foobar BAR");
    }

    let head = "no_match_line_without_digits\n";
    let lines = format!("a=1 b=22\n{head}c=333 tag:ok; end\n");
    let pivot = "([a-z]+)=([0-9]+)";
    let want = format!("a=N b=N\n{head}c=N tag:ok; end\n");
    live(&["[0-9]+", "N"], &lines, 4, want);
    live(&["[a-z0-9]+", "W"], "ab1 CD\nef2", 3, "W CD\nW");
    let want = format!("a:1 b:22\n{head}c:333 tag:ok; end\n");
    live(&[pivot, "$1:$2"], &lines, 3, want);
    let want = format!("1=a 22=b\n{head}333=c tag:ok; end\n");
    live(&[pivot, "$2=$1"], &lines, 5, want);
    let want = format!("a=1 b=22\n{head}c=333 [ok] end\n");
    live(&["tag:([a-z]+);", "[$1]"], &lines, 4, want);

    // An empty match behind the last newline.
    let e = engine("(?m)^", ">");
    for sample in ["", "a", "a\n", "a\nb", "a\nb\n"] {
        let (want, count) = replace_bytes(&e, sample, 0);
        assert!(count > 0);
        live(&["(?m)^", ">"], sample, 1, want);
    }

    live(&["-F", "abc", "XYZ"], "", 4, "");
    live(&[pivot, "$1:$2"], "", 4, "");

    let limited = ["-F", "-n", "2", "abc", "Z"];
    live(&limited, "abc-abc-abc-abc-abc", 2, "Z-Z-abc-abc-abc");

    let summary = "{\"files_scanned\":1,\"files_changed\":1,\"replacements\":2}\n";
    live(&["--json", "-F", "abc", "Z"], "abc-abc", 2, summary);

    let raw = b"\xff\0abc\xfe\x80abc";
    live(&["-F", "abc", "X"], raw, 2, b"\xff\0X\xfe\x80X");

    let xs = "x".repeat(200);
    let failing = |write_at, error, read_at| Tape {
        fail_write_at: write_at,
        write_error: error,
        fail_read_at: read_at,
        ..Tape::new(&xs, 4)
    };
    // A closed pipe ends the run at once, quietly.
    let mut t = failing(2, libc::EPIPE, 0);
    assert_eq!(t.run(&["-F", "x", "y"]), 0);
    assert_eq!(
        (&t.stderr[..], t.read_calls, &t.stdout[..]),
        ("", 2, &b"yyyy"[..])
    );

    let mut t = failing(1, libc::ENOSPC, 0);
    assert_eq!(t.run(&["-F", "x", "y"]), 2);
    assert!(t.stderr.contains("stdout"));

    let mut t = failing(1, libc::ENOSPC, 0);
    assert_eq!(t.run(&["--completions", "bash"]), 2);
    assert!(t.stderr.contains("stdout"));

    let mut t = failing(1, libc::EPIPE, 0);
    assert_eq!(t.run(&["--completions", "bash"]), 0);
    assert_eq!(t.stderr, "");

    let mut t = failing(0, 0, 2);
    assert_eq!(t.run(&["-F", "x", "y"]), 2);
    assert!(t.stderr.contains("<stdin>"));

    // Matches across reads of 4096 bytes.
    let mut text = vec![b'.'; 9000];
    put_bytes_at(&mut text, 4094, "NEEDLE");
    put_bytes_at(&mut text, 8190, "NEEDLE");
    let mut want = vec![b'.'; 8992];
    put_bytes_at(&mut want, 4094, "OK");
    put_bytes_at(&mut want, 8186, "OK");
    live(&["-F", "NEEDLE", "OK"], text, 4096, want);
}

#[test]
fn step_stream_chunk_and_stream_rem_guard_empty_needles_empty_buffers_short_tails_and_exhausted_limits()
 {
    assert_eq!(stream_rem(0, 0), 0);
    assert_eq!(stream_rem(5, 2), 3);
    assert_eq!(stream_rem(5, 5), 0);
    assert_eq!(stream_rem(5, 9), 0);

    let empty = make_fixed(b"", b"X", false);
    let four = make_fixed(b"abcd", b"WXYZ", false);
    let mut work = Scratch::default();
    let mut run = |e: &Engine, input: &str, eof| {
        let (r, _) = step(e, &mut buf(input), eof, 0, &mut work);
        (r.count, r.consumed)
    };
    assert_eq!(run(&empty, "hi", false), (0, 0));
    assert_eq!(run(&empty, "hi", true), (0, 2));
    assert_eq!(run(&four, "", true), (0, 0));
    assert_eq!(run(&four, "abc", false), (0, 0));

    // The size of the output cannot overflow.
    assert_eq!(spare_max(usize::MAX, usize::MAX, 0, 1, 2), None);
}

#[track_caller]
fn check_live_stdin_parity(find: &str, repl: &str, data: &[u8], max_read: usize, reads: u64) {
    let (want, count) = replace_bytes(&engine(find, repl), data, 0);
    let mut t = Tape::new(data, max_read);
    assert_eq!(t.run(&[find, repl]), 0);
    assert_eq!((&t.stderr[..], t.read_calls), ("", reads));
    assert!(t.stdout == if count == 0 { data } else { &want });
}

#[test]
fn multi_chunk_newline_free_stdin_streaming_grows_read_buffer_and_matches_batch_output() {
    // One line of 257 bytes in reads of 17: 16 with data and one for the end.
    let mut small = vec![b'x'; 257];
    put_bytes_at(&mut small, 0, "k=1 ");
    put_bytes_at(&mut small, 63, " 42 tag:ab; ");
    put_bytes_at(&mut small, 128, "m=99 ");
    put_bytes_at(&mut small, 240, " tag:z; end=7");
    for (find, repl) in [
        ("[0-9]+", "N"),
        ("[a-z0-9]+", "W"),
        ("([a-z]+)=([0-9]+)", "$2:$1"),
        ("tag:([a-z]+);", "[$1]"),
        ("(?:)tag:[a-z]+;", "T"),
    ] {
        check_live_stdin_parity(find, repl, &small, 17, 17);
    }

    // Lines as long as the buffer and longer, which has to grow.
    let (size, exact, over) = (65536, STREAM_CHUNK, STREAM_CHUNK + 8192);
    check_live_stdin_parity("[0-9]+", "NUM", &vec![b'a'; exact], size, 5);
    check_live_stdin_parity("[0-9]+", "NUM", &vec![b'a'; over], size, 6);
    check_live_stdin_parity("(?:)zzz+[0-9]+", "Z", &vec![b'a'; over], size, 6);

    let mut hits = vec![b'.'; exact];
    put_bytes_at(&mut hits, 0, "12");
    put_bytes_at(&mut hits, 131_070, "3456");
    put_bytes_at(&mut hits, exact - 3, "789");
    check_live_stdin_parity("[0-9]+", "NUM", &hits, size, 5);

    let mut hits = vec![b'.'; over];
    put_bytes_at(&mut hits, 0, "tag:first;");
    put_bytes_at(&mut hits, 65532, "tag:mid;");
    put_bytes_at(&mut hits, STREAM_CHUNK - 4, "tag:edge;");
    put_bytes_at(&mut hits, over - 9, "tag:last;");
    check_live_stdin_parity("tag:([a-z]+);", "[$1]", &hits, size, 6);
    check_live_stdin_parity("(?:)tag:[a-z]+;", "X", &hits, size, 6);
}

#[test]
fn stdin_keeps_the_word_after_a_stray_byte_with_whole_word_flags() {
    for (letters, input) in [("w", b"  foo\x80foo "), ("wi", b"  FoO\x80foo ")] {
        let mut t = Tape::new(input, 10);
        assert_eq!(t.run(&["-F", "-f", letters, "foo", "bar"]), 0);
        assert_eq!((&t.stderr[..], t.read_calls), ("", 2));
        assert_eq!(t.stdout, b"  bar\x80foo ");
    }
}
