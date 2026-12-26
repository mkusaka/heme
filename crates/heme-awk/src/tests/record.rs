//! Port of `record_tests.blood`: reading records, splitting them into fields and
//! assigning to fields.
//!
//! Blood reads with a separator, a way to split and a regex cache in one call, and keeps
//! the state of a record in public fields. The helpers below give both the same shape here.
//! Its `crlf` mode, which drops the `\r` of `\r\n`, belongs to Windows; this program is
//! for Unix and has none.

use super::*;
use crate::input::{Reader, Source, is_literal};
use crate::scan::{line_masks, nth_field, nth_word};
use crate::tests::*;
use crate::{bstr, sys};

const ALL: usize = usize::MAX;

fn from_mem(data: impl AsRef<[u8]>) -> Reader {
    let mut r = Reader::new(Source::Closed);
    r.preload(data.as_ref());
    r
}

/// A reader of standard input that arrives in these pieces.
fn from_chunks<T: AsRef<[u8]>>(chunks: impl IntoIterator<Item = T>) -> Reader {
    let chunks = chunks.into_iter().map(|c| c.as_ref().to_vec()).collect();
    sys::with(|w| {
        *w = sys::World {
            stdin: chunks,
            ..Default::default()
        };
    });
    Reader::new(Source::Stdin)
}

fn cache() -> regex::Cache {
    regex::Cache::new(UTF8, false, 0)
}

fn record() -> Record {
    Record::new(UTF8, 0, None)
}

/// Reads a record into `rec`; false at the end, which leaves `rec` as it is.
fn next(
    r: &mut Reader,
    rec: &mut Record,
    rs: impl AsRef<[u8]>,
    split: &Split,
    cache: &mut regex::Cache,
    utf8: bool,
) -> Result<bool, Fail> {
    let Some(span) = r.next(rs.as_ref(), cache, utf8)? else {
        return Ok(false);
    };
    rec.set_borrowed(span, split);
    Ok(true)
}

/// The range of the next record between matches of a regex.
fn scan_rs(r: &mut Reader, rs: &str, cache: &mut regex::Cache) -> Option<(usize, usize)> {
    r.next(rs.as_bytes(), cache, UTF8).unwrap()
}

fn collect(r: &mut Reader, rs: &[u8]) -> Vec<Vec<u8>> {
    let mut cache = cache();
    let mut out = vec![];
    while let Some((lo, hi)) = r.next(rs, &mut cache, UTF8).unwrap() {
        out.push(r.data()[lo..hi].to_vec());
    }
    out
}

fn rt_collect_mem(data: impl AsRef<[u8]>, rs: impl AsRef<[u8]>) -> Vec<Vec<u8>> {
    collect(&mut from_mem(data), rs.as_ref())
}

fn rt_collect_chunked(data: impl AsRef<[u8]>, size: usize, rs: impl AsRef<[u8]>) -> Vec<Vec<u8>> {
    collect(&mut from_chunks(data.as_ref().chunks(size)), rs.as_ref())
}

fn field<'a>(rec: &'a Record, buf: &'a [u8], i: usize) -> &'a [u8] {
    let (lo, hi) = rec.fields[i];
    assert!(hi != ASSIGNED);
    &rec.raw(buf)[lo..hi]
}

/// Whether every field is known.
fn done(rec: &Record) -> bool {
    rec.rest.is_none()
}

/// Makes a record of the first line of `data`.
fn first(data: impl AsRef<[u8]>, rs: &str, split: &Split, utf8: bool) -> (Reader, Record) {
    let mut r = from_mem(data);
    let mut rec = Record::new(utf8, 0, None);
    assert!(next(&mut r, &mut rec, rs, split, &mut cache(), utf8).unwrap());
    (r, rec)
}

fn regex_split(pat: &str, paragraph: bool) -> Split {
    Split::new(pat.as_bytes(), paragraph, &mut cache()).unwrap()
}

/// Splits `s` further, up to `want` fields in all.
fn resume(
    split: &Split,
    s: &[u8],
    rest: &mut Option<usize>,
    want: usize,
    out: &mut Vec<(usize, usize)>,
) {
    if let Some(at) = *rest {
        *rest = split.run(s, at, want, UTF8, out);
    }
}

#[test]
fn single_byte_rs_newline_pipe_nul_missing_trailing_newline_embedded_nul_crlf() {
    // Empty input -> 0 records.
    assert!(rt_collect_mem("", "\n").is_empty());
    assert!(rt_collect_mem("", "|").is_empty());

    // Single and double newline.
    let n1 = rt_collect_mem("\n", "\n");
    assert!(n1.len() == 1 && n1[0].is_empty());
    let n2 = rt_collect_mem("\n\n", "\n");
    assert!(n2.len() == 2 && n2[0].is_empty() && n2[1].is_empty());

    // Missing trailing newline.
    let m1 = rt_collect_mem("alpha\nbeta\ngamma", "\n");
    assert!(m1.len() == 3);
    assert!(eq(&m1[0][..], "alpha"));
    assert!(eq(&m1[1][..], "beta"));
    assert!(eq(&m1[2][..], "gamma"));

    // Pipe delimiter preserves newlines.
    let p1 = rt_collect_mem("a\nb|c||d", "|");
    assert!(p1.len() == 4);
    assert!(eq(&p1[0][..], "a\nb"));
    assert!(eq(&p1[1][..], "c"));
    assert!(p1[2].is_empty());
    assert!(eq(&p1[3][..], "d"));

    // NUL delimiter and embedded NUL bytes inside newline-delimited record.
    let nul_rs = Vec::from([0u8]);
    let nul_data = Vec::from([b'a', 0u8, b'\n', b'b', 0u8]);
    let z1 = rt_collect_mem(&nul_data[..], &nul_rs[..]);
    assert!(z1.len() == 2);
    assert!(eq(&z1[0][..], "a"));
    assert!(eq(&z1[1][..], "\nb"));

    let emb_nul = Vec::from([b'x', 0u8, b'y', b'\n', b'z']);
    let z2 = rt_collect_mem(&emb_nul[..], "\n");
    assert!(z2.len() == 2);
    assert!(eq(&z2[0][..], [b'x', 0u8, b'y']));
    assert!(eq(&z2[1][..], "z"));

    // `\r` is an ordinary byte.
    let pos_cr = rt_collect_mem("a\r\nb\r\r\nc\r", "\n");
    assert!(pos_cr.len() == 3);
    assert!(eq(&pos_cr[0][..], "a\r"));
    assert!(eq(&pos_cr[1][..], "b\r\r"));
    assert!(eq(&pos_cr[2][..], "c\r"));
    let pipe = rt_collect_mem("a\r|b\r|", "|");
    assert!(pipe.len() == 2 && eq(&pipe[0][..], "a\r"));
}

#[test]
fn rs_empty_paragraph_mode_lf_crlf_chunked_boundaries_and_fs_promotion() {
    assert!(rt_collect_mem("", "").is_empty());
    assert!(rt_collect_mem("\n\n\n\n", "").is_empty());

    let para = rt_collect_mem("\n\na\nb\n\n\nc\nd\n\n", "");
    assert!(para.len() == 2);
    assert!(eq(&para[0][..], "a\nb"));
    assert!(eq(&para[1][..], "c\nd"));

    // Missing trailing newline and single trailing newline.
    let para2 = rt_collect_mem("only\nline", "");
    assert!(para2.len() == 1 && eq(&para2[0][..], "only\nline"));
    let para3 = rt_collect_mem("only\nline\n", "");
    assert!(para3.len() == 1 && eq(&para3[0][..], "only\nline"));

    // 1-byte and 2-byte chunked paragraph mode crossing \n|\n.
    for cs in 1..4 {
        let ch = rt_collect_chunked("\n\nfirst\n1\n\n\nsecond\n2\n", cs, "");
        assert!(ch.len() == 2);
        assert!(eq(&ch[0][..], "first\n1"));
        assert!(eq(&ch[1][..], "second\n2"));
    }

    // With an empty `RS` a newline separates fields too.
    let comma = Split::new(b",", true, &mut cache()).unwrap();
    assert!(matches!(comma, Split::ByteOrNewline(b',')));
    let (mut r, mut rec) = first("a,b\nc,d\n\ne,f", "", &comma, UTF8);
    rec.split_to(ALL, r.data());
    assert!(rec.fields.len() == 4);
    for (i, want) in ["a", "b", "c", "d"].iter().enumerate() {
        assert!(eq(field(&rec, r.data(), i), want));
    }
    let re = regex_split("[,;]+", true);
    assert!(next(&mut r, &mut rec, "", &re, &mut cache(), UTF8).unwrap());
    assert!(matches!(&rec.split, Split::Regex(re) if re.find_at(b"a\nb", 0) == Some(1..2)));
}

#[test]
fn streaming_literal_multi_char_rs_crosses_refill_and_compaction_boundaries() {
    // RS = "\r\n" split across the pieces of the input.
    let mut r = from_chunks(["abc\r", "\ndef\r", "\n\r", "\nghi"]);
    let mut rec = record();
    let mut cache = cache();
    let mut got = vec![];
    while next(&mut r, &mut rec, "\r\n", &Split::Blanks, &mut cache, UTF8).unwrap() {
        got.push(rec.raw(r.data()).to_vec());
    }
    assert!(got.len() == 4);
    assert!(eq(&got[0], "abc"));
    assert!(eq(&got[1], "def"));
    assert!(got[2].is_empty());
    assert!(eq(&got[3], "ghi"));
    // It was not taken for a regex.
    assert!(cache.len() == 0);

    // RS = "aaab", whose start overlaps itself, a byte at a time.
    let ov = rt_collect_chunked("baaaabaaabc", 1, "aaab");
    assert!(ov.len() == 3);
    assert!(eq(&ov[0], "ba"));
    assert!(ov[1].is_empty());
    assert!(eq(&ov[2], "c"));

    // A character of two bytes, a byte at a time.
    let uv = rt_collect_chunked("1§2§3", 1, "§");
    assert!(uv.len() == 3);
    assert!(eq(&uv[0], "1"));
    assert!(eq(&uv[1], "2"));
    assert!(eq(&uv[2], "3"));

    // A long input does not pile up in the buffer.
    let row = "x".repeat(100) + "\r\n";
    let total_rows = 1000;
    let pieces = (0..total_rows).flat_map(|_| [&row[..101], &row[101..]]);
    let mut r = from_chunks(pieces);
    let (mut count, mut max_buf) = (0, 0);
    while let Some((lo, hi)) = r.next(b"\r\n", &mut cache, UTF8).unwrap() {
        assert!(hi - lo == 100);
        max_buf = max_buf.max(r.data().len());
        count += 1;
    }
    assert!(count == total_rows);
    assert!(max_buf < 70_000);
}

#[test]
fn regex_rs_classification_eof_buffering_leftmost_longest_anchors_and_cap() {
    assert!(is_literal(b"\r\n", UTF8));
    assert!(is_literal(b"\xc2\xa7", UTF8));
    assert!(!is_literal(b"\xa7\xa7", UTF8));
    assert!(is_literal(b"\xa7\xa7", SINGLE));
    assert!(!is_literal(b"[,;]+", UTF8));
    assert!(!is_literal(b"a.*z|b", UTF8));
    assert!(!is_literal(b"a\\.b", UTF8));

    // 1. A regex waits for the end of the input before it settles on a match.
    let mut cache = cache();
    let mut rec = record();
    let mut r = from_chunks(["abx", "z"]);
    assert!(next(&mut r, &mut rec, "a.*z|b", &Split::Blanks, &mut cache, UTF8).unwrap());
    assert!(r.eof);
    assert!(cache.len() == 1);
    assert!(rec.raw(r.data()).is_empty());
    assert!(!next(&mut r, &mut rec, "a.*z|b", &Split::Blanks, &mut cache, UTF8).unwrap());
    assert!(rt_collect_mem("a,b;c,,d", "[,;]+") == [b"a", b"b", b"c", b"d"]);

    // 2. Records between the longest matches.
    assert!(rt_collect_mem("a,b;c,,d;;", "[,;]+") == [b"a", b"b", b"c", b"d"]);
    let p2 = collect(&mut from_chunks(["abx", "z"]), b"a.*z|b");
    assert!(p2.len() == 1 && p2[0].is_empty());
    let mut r3 = from_mem("xabxz");
    assert!(scan_rs(&mut r3, "a.*z|b", &mut cache) == Some((0, 1)));
    assert!(scan_rs(&mut r3, "a.*z|b", &mut cache).is_none());

    // "^a" matches only at the start of the input.
    let mut r4 = from_mem("aabaa");
    assert!(scan_rs(&mut r4, "^a", &mut cache) == Some((0, 0)));
    assert!(scan_rs(&mut r4, "^a", &mut cache) == Some((1, 5)));

    // "a*" on "aba" passes over the empty match at 'b'.
    let pn = rt_collect_mem("aba", "a*");
    assert!(pn.len() == 2 && pn[0].is_empty() && eq(&pn[1], "b"));

    // 3. Input up to the limit is accepted, one byte more is not, and the record stays.
    let mut r_ok = from_mem("0123456789abcdef");
    r_ok.limit = 16;
    assert!(
        next(
            &mut r_ok,
            &mut rec,
            "[,;]+",
            &Split::Blanks,
            &mut cache,
            UTF8
        )
        .unwrap()
    );
    rec.detach(r_ok.data());
    let mut r_big = from_chunks(["0123456789", "abcdef!"]);
    r_big.limit = 16;
    assert!(
        next(
            &mut r_big,
            &mut rec,
            "[,;]+",
            &Split::Blanks,
            &mut cache,
            UTF8
        )
        .is_err()
    );
    assert!(eq(rec.raw(b""), "0123456789abcdef"));
}

#[test]
fn fs_modes_defaultspace_simd_singlebyte_trailing_sep_paragraphbyte_emptychars_utf_8_lazy_split() {
    // Words are found only up to the field asked for.
    let (r1, mut rec) = first(
        "  one\ttwo\nthree   four five  |",
        "|",
        &Split::Blanks,
        UTF8,
    );
    let buf = r1.data();
    rec.split_to(0, buf);
    assert!(rec.fields.is_empty() && !done(&rec));
    rec.split_to(2, buf);
    assert!(rec.fields.len() == 2 && !done(&rec));
    assert!(eq(field(&rec, buf, 0), "one"));
    assert!(eq(field(&rec, buf, 1), "two"));
    rec.split_to(2, buf);
    assert!(rec.fields.len() == 2 && !done(&rec));
    rec.split_to(5, buf);
    assert!(rec.fields.len() == 5 && !done(&rec));
    assert!(eq(field(&rec, buf, 2), "three"));
    assert!(eq(field(&rec, buf, 3), "four"));
    assert!(eq(field(&rec, buf, 4), "five"));
    rec.split_to(6, buf);
    assert!(rec.fields.len() == 5 && done(&rec));

    // Nothing but blanks.
    let (r_ws, mut rec) = first("   \t\n  |", "|", &Split::Blanks, UTF8);
    rec.split_to(ALL, r_ws.data());
    assert!(rec.fields.is_empty() && done(&rec));

    // More than 192 bytes: a block of blanks, a word across blocks, stopping and resuming.
    let big =
        " ".repeat(70) + "tok1" + &"\t".repeat(50) + "crossboundarytoken tok3" + &" ".repeat(70);
    let (r_big, mut rec) = first(big, "\n", &Split::Blanks, UTF8);
    let buf = r_big.data();
    rec.split_to(1, buf);
    assert!(rec.fields.len() == 1 && !done(&rec));
    assert!(eq(field(&rec, buf, 0), "tok1"));
    rec.split_to(ALL, buf);
    assert!(rec.fields.len() == 3 && done(&rec));
    assert!(eq(field(&rec, buf, 1), "crossboundarytoken"));
    assert!(eq(field(&rec, buf, 2), "tok3"));

    // A separator at the end, stopping right after it.
    let comma = Split::Byte(b',');
    let (r_sb, mut rec) = first("a,b,", "\n", &comma, UTF8);
    rec.split_to(2, r_sb.data());
    assert!(rec.fields.len() == 2 && !done(&rec));
    rec.split_to(3, r_sb.data());
    assert!(rec.fields.len() == 3 && done(&rec));
    assert!(field(&rec, r_sb.data(), 2).is_empty());

    // The same at the end of a block.
    let (r_sb64, mut rec) = first("a".repeat(63) + ",", "\n", &comma, UTF8);
    rec.split_to(1, r_sb64.data());
    assert!(rec.fields.len() == 1 && !done(&rec));
    rec.split_to(2, r_sb64.data());
    assert!(rec.fields.len() == 2 && done(&rec));
    assert!(field(&rec, r_sb64.data(), 0).len() == 63);
    assert!(field(&rec, r_sb64.data(), 1).is_empty());

    // No separator in a long record.
    let (r_sbl, mut rec) = first("z".repeat(150), "\n", &comma, UTF8);
    rec.split_to(ALL, r_sbl.data());
    assert!(rec.fields.len() == 1 && field(&rec, r_sbl.data(), 0).len() == 150);

    // A lone comma has two empty fields; an empty record has none.
    let (r_c, mut rec) = first(",", "\n", &comma, UTF8);
    rec.split_to(ALL, r_c.data());
    assert!(rec.fields.len() == 2);
    let (r_e, mut rec) = first("\n", "\n", &comma, UTF8);
    rec.split_to(ALL, r_e.data());
    assert!(done(&rec) && rec.fields.is_empty());

    // A separator or a newline, with a newline at the end, in a record of its own.
    let mut pb = ("k".repeat(66) + ",m\nn\n").into_bytes();
    let mut rec = record();
    rec.set_owned(&mut pb, &Split::ByteOrNewline(b','), true);
    rec.split_to(3, b"");
    assert!(rec.fields.len() == 3 && !done(&rec));
    rec.split_to(4, b"");
    assert!(rec.fields.len() == 4 && done(&rec));
    assert!(rec.owned.len() == 71);
    assert!(eq(field(&rec, b"", 1), "m"));
    assert!(eq(field(&rec, b"", 2), "n"));
    assert!(field(&rec, b"", 3).is_empty());

    // Characters, as UTF-8 and as bytes.
    let (r_u8, mut rec) = first("café", "\n", &Split::Chars, UTF8);
    let buf = r_u8.data();
    rec.split_to(2, buf);
    assert!(rec.fields.len() == 2 && !done(&rec));
    rec.split_to(ALL, buf);
    assert!(rec.fields.len() == 4 && done(&rec));
    assert!(eq(field(&rec, buf, 0), "c"));
    assert!(eq(field(&rec, buf, 1), "a"));
    assert!(eq(field(&rec, buf, 2), "f"));
    assert!(eq(field(&rec, buf, 3), "é"));
    let (r_s1, mut rec) = first("café", "\n", &Split::Chars, SINGLE);
    rec.split_to(ALL, r_s1.data());
    assert!(rec.fields.len() == 5);
    let (r_bu, mut rec) = first(b"a\xff\xc3\xa9", "\n", &Split::Chars, UTF8);
    rec.split_to(ALL, r_bu.data());
    assert!(rec.fields.len() == 3);
    assert!(eq(field(&rec, r_bu.data(), 1), b"\xff"));

    // A regex, stopping and resuming. Short records are split at once, so this one is long.
    let re = regex_split("[,;]+", false);
    let text = "a,,b;c;".to_string() + &"x".repeat(300);
    let (mut fields, mut rest) = (vec![], Some(0));
    resume(&re, text.as_bytes(), &mut rest, 2, &mut fields);
    assert!(fields.len() == 2 && rest.is_some());
    resume(&re, text.as_bytes(), &mut rest, 3, &mut fields);
    assert!(fields.len() == 3 && rest.is_some());
    resume(&re, text.as_bytes(), &mut rest, 10, &mut fields);
    assert!(fields.len() == 4 && rest.is_none());
    assert!(fields == [(0, 1), (3, 4), (5, 6), (7, 307)]);
    fields.clear();
    re.all(b"a,,b;c;", UTF8, &mut fields);
    assert!(fields == [(0, 1), (3, 4), (5, 6), (7, 7)]);

    // With an empty `RS`, also at newlines; the longer match wins.
    regex_split("[\\n,]+", true).all(b"a\n,b\nc", UTF8, &mut fields);
    assert!(fields == [(0, 1), (3, 4), (5, 6)]);

    // One character of two bytes.
    regex_split("é", false).all("aébéc".as_bytes(), UTF8, &mut fields);
    assert!(fields == [(0, 1), (3, 4), (6, 7)]);
}

#[test]
fn detach_rec0_ensure_rec0_rebuild_savefs_reset_source_and_i_o_errors() {
    let live = bstr::live();
    let mut cache = cache();
    let mut rec = record();
    let mut r = from_mem("first\n10 20 30 40\n");
    assert!(next(&mut r, &mut rec, "\n", &Split::Blanks, &mut cache, UTF8).unwrap());
    let mut cur_fs = Split::Byte(b' ');
    assert!(next(&mut r, &mut rec, "\n", &cur_fs, &mut cache, UTF8).unwrap());
    // A record keeps the separator it was read with.
    cur_fs = Split::Byte(b',');
    assert!(matches!(rec.split, Split::Byte(b' ')) && matches!(cur_fs, Split::Byte(b',')));
    assert!(rec.borrowed == Some((6, 17)));
    rec.split_to(2, r.data());
    assert!(rec.fields.len() == 2 && !done(&rec));
    rec.detach(r.data());
    assert!(rec.borrowed.is_none());
    // The fields so far stay valid without the buffer, and so does the rest.
    assert!(eq(field(&rec, b"", 0), "10"));
    assert!(eq(field(&rec, b"", 1), "20"));

    // Assigning $2 rebuilds the record with the fields not split yet.
    assert!(rec.input);
    rec.set_field(2, Value::Num(99.0), b"");
    assert!(rec.dirty);
    rec.rebuild(b"", b"|", b"%.6g");
    assert!(!rec.dirty && !rec.input && done(&rec) && rec.borrowed.is_none());
    assert!(eq(&rec.owned, "10|99|30|40"));
    assert!(rec.fields == [(0, 2), (0, ASSIGNED), (6, 8), (9, 11)]);

    // Again, with text and another separator, and then without fields.
    rec.set_field(1, Value::str(b"hello"), b"");
    rec.rebuild(b"", b"::", b"%.6g");
    assert!(eq(&rec.owned, "hello::99::30::40"));
    assert!(eq(field(&rec, b"", 2), "30"));
    rec.set_nf(0, b"");
    rec.rebuild(b"", b",", b"%.6g");
    assert!(rec.owned.is_empty() && !rec.input);

    // A closed reader has no records.
    rec.set_owned(&mut b"stay".to_vec(), &Split::Blanks, true);
    let mut rc = Reader::new(Source::Closed);
    assert!(!next(&mut rc, &mut rec, "\n", &Split::Blanks, &mut cache, UTF8).unwrap());
    assert!(eq(rec.raw(b""), "stay"));
    r.reset(Source::Closed);
    assert!(r.data().is_empty());
    assert!(!next(&mut r, &mut rec, "\n", &Split::Blanks, &mut cache, UTF8).unwrap());
    assert!(eq(rec.raw(b""), "stay"));

    // A failed read is an error and leaves the record alone.
    sys::with(|w| {
        *w = sys::World {
            bad_read: Some(0),
            ..Default::default()
        };
    });
    r.reset(Source::Stdin);
    assert!(next(&mut r, &mut rec, "\n", &Split::Blanks, &mut cache, UTF8).is_err());
    assert!(eq(rec.raw(b""), "stay"));
    drop(rec);
    assert!(bstr::live() == live);
}

/// Blood copies a part of the record out of a slot that names it, and checks that the slot
/// is not of an earlier record. Here such a part is a borrowed `View`, which cannot outlive
/// its record, and copying it makes a `Value`.
#[test]
fn pin_slot_preserves_str_vs_strnum_offsets_rec_gen_check_and_balanced_strpool() {
    let live = bstr::live();
    let mut cache = cache();
    let mut rec = record();
    let pin = |rec: &mut Record, buf: &[u8], k: usize| {
        rec.prepare(k, buf, b" ", b"%.6g");
        match rec.view(k, buf) {
            View::Uninit => Value::Uninit,
            View::Num(x) => Value::Num(x),
            View::Str(s) => Value::str(s),
            View::Input(s) => Value::input(s),
        }
    };
    // The text, and the number if it counts as one.
    let show = |v: &Value| match v {
        Value::Str(s) => (lossy(s.as_bytes()), None),
        Value::Input(s) => (lossy(s.as_bytes()), View::from(v).is_numeric_looking()),
        _ => panic!("not text"),
    };
    let mut r = from_mem("00\n10 abc\n");
    assert!(next(&mut r, &mut rec, "\n", &Split::Blanks, &mut cache, UTF8).unwrap());

    // A number is not touched.
    assert!(matches!(View::from(&Value::Num(7.0)), View::Num(7.0)));

    // "00" from input is a number and keeps its spelling.
    let s0 = pin(&mut rec, r.data(), 0);
    assert!(show(&s0) == ("00".into(), Some(0.0)));

    // As assigned text it is not, but its field is.
    rec.set_owned(&mut b"00".to_vec(), &Split::Blanks, false);
    let s0_str = pin(&mut rec, b"", 0);
    assert!(show(&s0_str) == ("00".into(), None));
    let s1_sn = pin(&mut rec, b"", 1);
    assert!(show(&s1_sn) == ("00".into(), Some(0.0)));

    // The second record starts further on.
    assert!(next(&mut r, &mut rec, "\n", &Split::Blanks, &mut cache, UTF8).unwrap());
    let f1 = pin(&mut rec, r.data(), 1);
    let f2 = pin(&mut rec, r.data(), 2);
    let f9 = pin(&mut rec, r.data(), 9);
    assert!(rec.borrowed == Some((3, 9)));
    assert!(show(&f1) == ("10".into(), Some(10.0)));
    assert!(show(&f2) == ("abc".into(), None));
    assert!(matches!(f9, Value::Uninit));

    // An assigned field shares its string; the rebuilt record is plain text.
    let text = bstr::Str::new(b"mod");
    rec.set_field(2, Value::Str(text.clone()), r.data());
    let View::Str(s) = rec.view(2, r.data()) else {
        panic!("not text")
    };
    assert!(text.refs() == 2 && s.as_ptr() == text.as_bytes().as_ptr());
    let fm = pin(&mut rec, r.data(), 2);
    assert!(show(&fm) == ("mod".into(), None));
    let d0 = pin(&mut rec, r.data(), 0);
    assert!(!rec.dirty && !rec.input);
    assert!(show(&d0) == ("10 mod".into(), None));

    drop((s0, s0_str, s1_sn, f1, f2, f9, fm, d0, text, rec));
    assert!(bstr::live() == live);
}

#[test]
fn file_fd_source_chunked_crlf_sentinel_anchor_after_compaction_nullable_regex_and_ensure_rec0_variants()
 {
    let live = bstr::live();
    let mut cache = cache();
    // 1. A file.
    {
        let fs = MemFs::new();
        fs.write("/sample.txt", "row1\nrow2\nrow3");
        let mut r = Reader::new(Source::Closed);
        r.reset(Source::File(sys::open(b"/sample.txt").unwrap()));
        let mut rec = record();
        let mut rows = vec![];
        while next(&mut r, &mut rec, "\n", &Split::Blanks, &mut cache, UTF8).unwrap() {
            rows.push(rec.raw(r.data()).to_vec());
        }
        assert!(rows == [b"row1", b"row2", b"row3"]);
        rec.detach(r.data());
        assert!(!next(&mut r, &mut rec, "\n", &Split::Blanks, &mut cache, UTF8).unwrap());
        assert!(eq(rec.raw(b""), "row3"));
    }

    // 2. Records ending between the pieces of the input.
    let ch = rt_collect_chunked("a\r\nb\r\nc", 2, "\r\n");
    assert!(ch == [b"a", b"b", b"c"]);

    // 3. A consumed byte stays in front, so "^a" does not match later in the input.
    let pad = "p".repeat(40_000) + "\n";
    let mut r = from_chunks([&pad[..], "after"]);
    assert!(r.next(b"\n", &mut cache, UTF8).unwrap().is_some());
    assert!(r.pos > 0);
    let (lo, hi) = scan_rs(&mut r, "^a", &mut cache).unwrap();
    assert!(eq(&r.data()[lo..hi], "after"));

    let mut r2 = from_mem("xabxy");
    assert!(scan_rs(&mut r2, "a.*z|b", &mut cache) == Some((0, 2)));
    assert!(scan_rs(&mut r2, "a.*z|b", &mut cache) == Some((3, 5)));
    let mut r3 = from_mem("abc");
    assert!(scan_rs(&mut r3, "x*", &mut cache) == Some((0, 3)));

    // 4. A regex that can be empty, with newlines.
    let mut af = vec![];
    regex_split("a*", true).all(b"b\nc", UTF8, &mut af);
    assert!(af == [(0, 1), (2, 3)]);

    // 5. Rebuilding.
    let mut rec = record();
    let comma = Split::Byte(b',');
    let mut r = from_mem("skip\na,b,\n00\n\n");
    assert!(next(&mut r, &mut rec, "\n", &Split::Blanks, &mut cache, UTF8).unwrap());
    assert!(next(&mut r, &mut rec, "\n", &comma, &mut cache, UTF8).unwrap());
    // Without a change nothing happens.
    rec.rebuild(r.data(), b"-", b"%.6g");
    assert!(rec.borrowed.is_some() && rec.input);
    // Only one field is known when it changes.
    rec.split_to(1, r.data());
    rec.set_field(1, Value::str(b"K"), r.data());
    assert!(rec.fields.len() == 1);
    rec.rebuild(r.data(), b"-", b"%.6g");
    assert!(eq(&rec.owned, "K-b-"));
    assert!(rec.fields.len() == 3 && !rec.input && rec.borrowed.is_none());
    // A number that is no integer, and nothing at all.
    rec.set_field(2, Value::Num(1.5), r.data());
    rec.set_field(3, Value::Uninit, r.data());
    rec.rebuild(r.data(), b"|", b"%.6g");
    assert!(eq(&rec.owned, "K|1.5|"));

    // "00" is plain text once rebuilt.
    assert!(next(&mut r, &mut rec, "\n", &Split::Blanks, &mut cache, UTF8).unwrap());
    rec.set_nf(1, r.data());
    rec.prepare(0, r.data(), b" ", b"%.6g");
    assert!(matches!(rec.view(0, r.data()), View::Str(b"00")));

    // An empty record is empty text.
    assert!(next(&mut r, &mut rec, "\n", &Split::Blanks, &mut cache, UTF8).unwrap());
    let v = rec.view(0, r.data());
    assert!(matches!(v, View::Input(b"")) && v.is_numeric_looking().is_none());
    drop(rec);
    assert!(bstr::live() == live);
}

#[test]
fn record_fieldref_is_16_bytes_and_round_trips_span_modified_byteset_find_all_fs() {
    assert!(size_of::<(usize, usize)>() == 16);
    let mut rec = record();
    rec.set_owned(&mut b"x y".to_vec(), &Split::Blanks, true);
    rec.set_field(2, Value::Num(7.0), b"");
    assert!(rec.fields == [(0, 1), (0, ASSIGNED)]);
    assert!(matches!(rec.view(2, b""), View::Num(7.0)));

    // A set of bytes that repeats.
    let f_bs = regex_split("[,; \t]+", false);
    let (r1, mut rec) = first("a,  b;\tc\n", "\n", &f_bs, UTF8);
    rec.split_to(16, r1.data());
    assert!(rec.fields.len() == 3);
    assert!(eq(field(&rec, r1.data(), 0), "a"));
    assert!(eq(field(&rec, r1.data(), 1), "b"));
    assert!(eq(field(&rec, r1.data(), 2), "c"));

    // One byte of a set, with an empty field at the end.
    let mut single = regex::Cache::new(SINGLE, false, 0);
    let f_alt = Split::new(b"[:|/]", false, &mut single).unwrap();
    let (r2, mut rec) = first("x:y|z/\n", "\n", &f_alt, SINGLE);
    rec.split_to(16, r2.data());
    assert!(rec.fields.len() == 4);
    assert!(field(&rec, r2.data(), 3).is_empty());

    // A regex for the general matcher.
    let f_fa = regex_split("[:=]{2}", false);
    let (r3, mut rec) = first("one==two::three==\n", "\n", &f_fa, UTF8);
    rec.split_to(16, r3.data());
    assert!(rec.fields.len() == 4);
    assert!(eq(field(&rec, r3.data(), 0), "one"));
    assert!(eq(field(&rec, r3.data(), 1), "two"));
    assert!(eq(field(&rec, r3.data(), 2), "three"));
    assert!(field(&rec, r3.data(), 3).is_empty());

    // Asking for two fields and then for all.
    let (r4, mut rec) = first("p,q,r,s\n", "\n", &f_bs, UTF8);
    rec.split_to(2, r4.data());
    assert!(rec.fields.len() >= 2 && eq(field(&rec, r4.data(), 1), "q"));
    rec.split_to(16, r4.data());
    assert!(rec.fields.len() == 4 && eq(field(&rec, r4.data(), 3), "s"));
}

fn rt_ref_nth_ws(rec: &[u8], k: usize) -> (usize, usize) {
    let is_ws = |b: u8| b" \t\n".contains(&b);
    let (mut i, mut seen, n) = (0, 0, rec.len());
    while i < n {
        while i < n && is_ws(rec[i]) {
            i += 1;
        }
        if i >= n {
            break;
        }
        let lo = i;
        while i < n && !is_ws(rec[i]) {
            i += 1;
        }
        seen += 1;
        if seen == k {
            return (lo, i);
        }
    }
    (0, 0)
}

#[test]
fn find_nth_field_ws_and_find_bytes_from_pair_simd_boundaries() {
    for len in [0, 1, 15, 16, 17, 31, 32, 33, 42, 63, 64, 65, 128] {
        for pat in 0..5 {
            let byte = |i: usize| match pat {
                0 => b" \t"[i % 2],
                1 => b'a' + (i % 26) as u8,
                2 if i.is_multiple_of(7) => b' ',
                2 if i.is_multiple_of(11) => b'\t',
                2 => b'x',
                3 if i < 2 || i + 2 >= len => b' ',
                3 if i.is_multiple_of(5) => b'\t',
                3 => b'9',
                _ if [15, 16, 31, 32, 63, 64].contains(&i) => b'z',
                _ if i.is_multiple_of(9) => b' ',
                _ => b'k',
            };
            let s: Vec<u8> = (0..len).map(byte).collect();
            // Fields are counted from 1; nothing asks for the 0th.
            for k in 1..20 {
                assert!(nth_word(&s, k) == rt_ref_nth_ws(&s, k));
            }
            if let Some(block) = s.first_chunk::<64>() {
                let (nl_m, ws_m) = line_masks(block);
                assert!(nl_m == 0);
                for (bit, b) in block.iter().enumerate() {
                    assert!((ws_m >> bit & 1 != 0) == b" \t\n".contains(b));
                }
            }
        }
    }
    // The search for two bytes at once, on texts of all kinds of lengths.
    let hay = "/api/users".repeat(32).into_bytes();
    for nd in [
        "",
        "u",
        "us",
        "api",
        "user",
        "/api/users",
        "users/api/users",
        "missing_needle",
        "aa",
    ] {
        let p1 = nd.len().saturating_sub(1);
        let b0 = nd.bytes().next().unwrap_or(0);
        let b1 = nd.bytes().last().unwrap_or(0);
        for len in [0, 1, 15, 16, 31, 32, 63, 64, 65, 255, 256, 320] {
            let sub = &hay[..len];
            let want = memchr::memmem::find(sub, nd.as_bytes());
            assert!(find_bytes_from_pair(sub, 0, nd, 0, p1, b0, b1) == want);
            if nd.len() >= 2 {
                assert!(find_bytes_from_pair(sub, 0, nd, 0, 0, b0, b0) == want);
            }
        }
    }
    // Newlines and blanks at the edges of a block that starts anywhere.
    let mut nl_buf = [b'x'; 72];
    for (at, b) in [
        (5, b'\n'),
        (36, b'\n'),
        (37, b'\n'),
        (68, b'\n'),
        (6, b' '),
        (38, b' '),
        (7, b'\t'),
        (67, b'\t'),
    ] {
        nl_buf[at] = b;
    }
    let (nl_m5, ws_m5) = line_masks(nl_buf[5..].first_chunk().unwrap());
    let want_nl = 1 | 1 << 31 | 1 << 32 | 1 << 63;
    assert!(nl_m5 == want_nl);
    assert!(ws_m5 == want_nl | 1 << 1 | 1 << 2 | 1 << 33 | 1 << 62);

    // Starting later, at the end and beyond it.
    for fr in [1usize, 4, 15, 31, 64, 127, 255, 309, 319, 320, 321, 1000] {
        let want_u = (fr <= 315).then(|| (fr + 4) / 10 * 10 + 5);
        let want_us = (fr <= 310).then(|| fr.div_ceil(10) * 10);
        assert!(find_bytes_from_pair(&hay, fr, "users", 0, 4, b'u', b's') == want_u);
        assert!(find_bytes_from_pair(&hay, fr, "/api/users", 0, 9, b'/', b's') == want_us);
        let want = (fr <= hay.len()).then_some(fr);
        assert!(find_bytes_from_pair(&hay, fr, "", 0, 0, 0, 0) == want);
    }
    let ten = &hay[..10];
    assert!(find_bytes_from_pair(ten, 1, "u", 0, 0, b'u', b'u') == Some(5));
    for from in [6, 10, 11] {
        assert!(find_bytes_from_pair(ten, from, "u", 0, 0, b'u', b'u').is_none());
    }
}

fn scalar_fields(src: &[u8], seps: &[u8]) -> Vec<(usize, usize)> {
    if src.is_empty() {
        return vec![];
    }
    let (mut out, mut cur) = (vec![], 0);
    for (i, b) in src.iter().enumerate() {
        if seps.contains(b) {
            out.push((cur, i));
            cur = i + 1;
        }
    }
    out.push((cur, src.len()));
    out
}

/// Splits `data` at once and then field by field.
fn check_split(data: &[u8], split: &Split, want: &[(usize, usize)], detach: bool, sparse: bool) {
    let mut rec = Record::new(SINGLE, 0, None);
    rec.set_borrowed((0, data.len()), split);
    if detach {
        rec.detach(data);
        assert!(rec.borrowed.is_none());
    }
    rec.split_to(ALL, if detach { b"" } else { data });
    assert!(done(&rec));
    assert!(rec.fields == want);

    let kmax = want.len() + 1;
    rec.set_borrowed((0, data.len()), split);
    for k in 1..=kmax {
        if sparse && ![1, 2, 31, 32, 33, 63, 64, 65].contains(&k) && k + 2 < kmax {
            continue;
        }
        rec.split_to(k, data);
        assert!(rec.fields == want[..k.min(want.len())]);
        assert!(done(&rec) == (k >= want.len()));
    }
}

#[test]
fn single_byte_and_paragraph_splits_match_scalar_fields_across_simd_boundaries() {
    for n in [
        0, 1, 15, 31, 32, 33, 47, 63, 64, 65, 95, 96, 97, 127, 128, 129, 160,
    ] {
        for layout in 0..7 {
            let tail_sep = if n >= 64 {
                63
            } else if n >= 32 {
                31
            } else {
                0
            };
            let edges = [0, 30, 31, 32, 33, 62, 63, 64, 65, 95, 96];
            let boundary = |i: usize| {
                edges.contains(&i)
                    || i + 1 == n
                    || i + 2 == n
                    || (n >= 33 && (i + 32 == n || i + 33 == n))
            };
            let is_sep = |i: usize| match layout {
                0 => false,
                1 => true,
                2 => boundary(i),
                3 => i % 7 <= 1,
                4 => i + 1 == n,
                5 => n > 10 && i == 10,
                _ => i == tail_sep,
            };
            let data: Vec<u8> = (0..n)
                .map(|i| if is_sep(i) { b',' } else { b'a' })
                .collect();
            let want = scalar_fields(&data, b",");
            check_split(
                &data,
                &Split::Byte(b','),
                &want,
                false,
                layout == 1 && n > 65,
            );

            for k in 1..=want.len() + 8 {
                // An empty record has no fields; its caller does not get here.
                if n > 0 {
                    assert!(nth_field(&data, b',', k) == want.get(k - 1).copied());
                }
            }
        }
    }

    for n in [0, 1, 31, 32, 63, 64, 65, 96, 128, 129] {
        for layout in 0..3 {
            let byte = |i: usize| match layout {
                0 if [0, 62, 64].contains(&i) => b',',
                0 if [31, 63].contains(&i) || i + 1 == n => b'\n',
                1 if n > 10 && i == 10 => b',',
                2 if i + 1 == n => b'\n',
                _ => b'a',
            };
            let data: Vec<u8> = (0..n).map(byte).collect();
            let want = scalar_fields(&data, b",\n");
            let detach = layout == 0 && (n == 64 || n == 65);
            check_split(&data, &Split::ByteOrNewline(b','), &want, detach, false);
        }
    }
}

/// Blood's functions for `\r\n` are for Windows. Choosing between a match of `FS` and a
/// newline is left to the regex here, which has the newline as an alternative.
fn exercise_record_zero_alloc(interior: &mut Reader, zero: &mut Reader, cache: &mut regex::Cache) {
    assert!(is_literal(b"plain123_-", UTF8));
    assert!(is_literal(b"", UTF8));
    assert!(!is_literal(b"a.b", UTF8));
    for b in b"^$.*+?()[]{}|\\" {
        assert!(!is_literal(&[*b], UTF8));
    }

    let mut split = |fs: &[u8]| Split::new(fs, true, cache).unwrap();
    assert!(matches!(split(b","), Split::ByteOrNewline(b',')));
    assert!(matches!(split(b"\n"), Split::Byte(b'\n')));
    assert!(matches!(split(b" "), Split::Blanks));

    interior.compact();
    zero.compact();
}

#[test]
fn bawk2_record_entry_points_perform_zero_heap_allocations() {
    let mut interior = from_mem("HEADrest");
    interior.pos = 5;
    let mut zero = from_mem("keep");
    let mut cache = cache();
    without_heap(|| exercise_record_zero_alloc(&mut interior, &mut zero, &mut cache));
    // One consumed byte stays in front of what is left.
    assert!(interior.pos == 1);
    assert!(eq(interior.data(), "rest"));
    assert!(zero.pos == 0);
    assert!(eq(zero.data(), "keep"));

    // A newline before, after and within a match of `FS`.
    let mut fields = vec![];
    for (pat, text, want) in [
        ("[;]+", "ab;;c\nd", [(0, 2), (4, 5), (6, 7)]),
        ("[;]+", "ab\nc;;d", [(0, 2), (3, 4), (6, 7)]),
        ("[\n;]+", "ab\n;c;d", [(0, 2), (4, 5), (6, 7)]),
        ("x*", "ab\nc\nd", [(0, 2), (3, 4), (5, 6)]),
    ] {
        regex_split(pat, true).all(text.as_bytes(), UTF8, &mut fields);
        assert!(fields == want);
    }
}
