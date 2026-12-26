use super::*;

#[derive(Clone, Copy)]
struct Hunk {
    a_start: usize,
    a_count: usize,
    b_start: usize,
    b_count: usize,
}

fn preview_parse_hunk(line: &[u8]) -> Option<Hunk> {
    let line = std::str::from_utf8(line).ok()?;
    let (a, b) = line
        .strip_prefix("@@ -")?
        .strip_suffix(" @@\n")?
        .split_once(" +")?;
    let range = |s: &str| {
        let (start, count) = s.split_once(',')?;
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        (digits(start) && digits(count)).then_some(())?;
        Some((start.parse().ok()?, count.parse().ok()?))
    };
    let ((a_start, a_count), (b_start, b_count)) = (range(a)?, range(b)?);
    Some(Hunk {
        a_start,
        a_count,
        b_start,
        b_count,
    })
}

/// Applies a unified diff strictly. `None` when anything about it is off.
fn preview_apply_unified(base: &[u8], patch: &[u8]) -> Option<Vec<u8>> {
    const NO_NEWLINE: &[u8] = b"\\ No newline at end of file\n";
    let lines = |d| <[u8]>::split_inclusive(d, |b| *b == b'\n').collect::<Vec<_>>();
    let (base, patch) = (lines(base), lines(patch));
    let [first, second, hunks @ ..] = &patch[..] else {
        return None;
    };
    if !first.starts_with(b"--- ") || !second.starts_with(b"+++ ") || hunks.is_empty() {
        return None;
    }
    let (mut out, mut out_lines) = (vec![], 0);
    let (mut bi, mut at) = (0, 0);
    let mut previous_end = None;
    let mut ended = false;
    while at < hunks.len() {
        let h = preview_parse_hunk(hunks[at])?;
        if h.a_count > 0 && h.a_start == 0 || h.b_count > 0 && h.b_start == 0 {
            return None;
        }
        let target = h.a_start - usize::from(h.a_count > 0);
        if target < bi || target > base.len() || previous_end.is_some_and(|e| target <= e) {
            return None;
        }
        for l in &base[bi..target] {
            if ended {
                return None;
            }
            out.extend_from_slice(l);
            ended = !l.ends_with(b"\n");
            out_lines += 1;
        }
        bi = target;
        if h.b_start != out_lines + usize::from(h.b_count > 0) {
            return None;
        }
        at += 1;
        let (mut seen, mut made) = (0, 0);
        while let Some(line) = hunks.get(at)
            && let (tag @ (b' ' | b'-' | b'+'), mut body) = (line[0], &line[1..])
        {
            if !body.ends_with(b"\n") {
                return None;
            }
            at += 1;
            let unterminated = hunks.get(at) == Some(&NO_NEWLINE);
            if unterminated {
                body = &body[..body.len() - 1];
                at += 1;
            }
            if tag != b'+' {
                if seen == h.a_count || base.get(bi) != Some(&body) {
                    return None;
                }
                bi += 1;
                seen += 1;
            }
            if tag != b'-' {
                if ended || made == h.b_count {
                    return None;
                }
                out.extend_from_slice(body);
                made += 1;
                out_lines += 1;
                ended = unterminated;
            }
        }
        if (seen, made) != (h.a_count, h.b_count) {
            return None;
        }
        previous_end = Some(target + h.a_count);
    }
    if bi < base.len() && ended {
        return None;
    }
    out.extend(base[bi..].iter().copied().flatten());
    Some(out)
}

#[track_caller]
fn preview_emit_and_check(e: &Engine, input: &[u8], max: u64) -> Vec<u8> {
    let (out, count) = replace_bytes(e, input, max);
    let mut found = Found::default();
    e.preview(input, max, &mut Scratch::default(), &mut found);
    assert_eq!(found.spans.len() as u64, count);
    let mut diff = vec![];
    crate::preview::append_preview(
        &mut diff,
        b"f.txt",
        input,
        &found,
        e,
        &mut crate::preview::Parts::default(),
    );
    if count == 0 {
        assert!(diff.is_empty());
    } else {
        assert_eq!(preview_apply_unified(input, &diff), Some(out));
    }
    diff
}

#[track_caller]
fn check_case(find: &str, repl: &str, max: u64, input: &str) -> String {
    let diff = preview_emit_and_check(&engine(find, repl), input.as_bytes(), max);
    String::from_utf8(diff).unwrap()
}

#[test]
fn preview_extends_changed_block_on_joined_lines_and_matches_batch_replacement_for_deleted_and_replaced_newlines()
 {
    // A marker for a missing newline in the middle of the file is no valid patch.
    let bad = "--- f.txt\n+++ f.txt\n@@ -1,2 +1,2 @@\n-a\n+a\n\\ No newline at end of file\n b\n";
    assert_eq!(preview_apply_unified(b"a\nb\n", bad.as_bytes()), None);

    // Deleting the first newline joins the lines.
    let literal = |find, repl, input: &str| {
        let e = engine_with(find, repl, true, Flags::default());
        String::from_utf8(preview_emit_and_check(&e, input.as_bytes(), 1)).unwrap()
    };
    assert_eq!(
        literal("\n", "", "a\nb\n"),
        "--- f.txt\n+++ f.txt\n@@ -1,2 +1,1 @@\n-a\n-b\n+ab\n"
    );
    // Deleting a whole line keeps the next one as context.
    assert_eq!(
        literal("a\n", "", "a\nb\n"),
        "--- f.txt\n+++ f.txt\n@@ -1,2 +1,1 @@\n-a\n b\n"
    );

    for fixed in [true, false] {
        let find = if fixed { "\n" } else { r"\n" };
        for repl in [
            "", "-", " ", "\r", "\r\n", "\n", "\n\n", "X\nY", "X\n", "\nY",
        ] {
            let e = engine_with(find, repl, fixed, Flags::default());
            for max in [0, 1, 2] {
                for sample in [
                    "a\nb\n",
                    "a\nb",
                    "a\nb\nc\n",
                    "a\n\nb\n",
                    "\nb\n",
                    "\n",
                    "\n\n",
                    "a\n",
                    "a\nb\nc\nd\n",
                ] {
                    assert!(!preview_emit_and_check(&e, sample.as_bytes(), max).is_empty());
                }
            }
        }
    }

    // Joins through deleted lines, matches over lines, groups, and empty matches.
    for max in [0, 1, 2] {
        assert!(!check_case(r"\n|a\n", "", max, "x\na\nb\n").is_empty());
    }
    assert!(!check_case(r"(a)\n|(b)\n", "$1", 0, "a\nb\nc\n").is_empty());
    let dot_all = engine_with("(.)(.)", "$1", false, flags("s"));
    assert!(!preview_emit_and_check(&dot_all, b"a\nb\nc\nd\n", 0).is_empty());
    assert!(!check_case(r"a\nb\n", "A\nB", 0, "a\nb\nc\n").is_empty());
    assert!(!check_case(r"\n\n", " ", 0, "a\n\n\nb\n").is_empty());
    assert!(!check_case(r"\nb", "", 0, "a\nb\nc\n").is_empty());
    assert!(!check_case(r"\n|$", "X", 0, "a\nb\n").is_empty());
    assert!(!check_case(r"a\n|c\n", "X", 0, "a\nb\nc\nd\n").is_empty());

    // A block that grew over a joined line keeps its context, and hunks merge as before.
    assert_eq!(
        check_case(r"1\n|7", "1,", 0, "1\n2\n3\n4\n5\n6\n7\n"),
        "--- f.txt\n+++ f.txt\n@@ -1,7 +1,6 @@\n-1\n-2\n+1,2\n 3\n 4\n 5\n 6\n-7\n+1,\n"
    );
    assert_eq!(
        check_case(r"1\n|8", "1,", 0, "1\n2\n3\n4\n5\n6\n7\n8\n"),
        "--- f.txt\n+++ f.txt\n@@ -1,4 +1,3 @@\n-1\n-2\n+1,2\n 3\n 4\n@@ -6,3 +5,3 @@\n 6\n 7\n-8\n+1,\n"
    );
    assert!(!check_case(r"1\n|9\n", "X", 0, "1\n2\n3\n4\n5\n6\n7\n8\n9\n").is_empty());

    // Ill-formed bytes stay as they are.
    for repl in ["", "-", "\r\n"] {
        let e = engine_with("\n", repl, true, Flags::default());
        for max in [0, 1, 2] {
            assert!(!preview_emit_and_check(&e, b"\xff\n\xfe\n\x80\n", max).is_empty());
        }
    }
}
