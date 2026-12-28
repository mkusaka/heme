//! `pkg/gitindex/index_tests.blood`.
use super::*;

// ---------------------------------------------------------------------------------------------
// Building index buffers
// ---------------------------------------------------------------------------------------------
/// Appends a big-endian 32-bit word.
pub(crate) fn push_be32(out: &mut Vec<u8>, v: u32) {
    out.push(((v >> 24) & 0xFF) as u8);
    out.push(((v >> 16) & 0xFF) as u8);
    out.push(((v >> 8) & 0xFF) as u8);
    out.push((v & 0xFF) as u8);
}

/// A `DIRC` header declaring `count` entries at `version`.
pub(crate) fn index_header(count: u32, version: u32) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.push(b'D');
    out.push(b'I');
    out.push(b'R');
    out.push(b'C');
    push_be32(&mut out, version);
    push_be32(&mut out, count);
    out
}

/// The ten stat words and a zeroed object name of `oid_len` bytes (`20` for SHA-1, `32` for
/// SHA-256) that every version starts with.
pub(crate) fn push_stat_words_oid(
    out: &mut Vec<u8>,
    mtime_s: u32,
    mode: u32,
    size: u32,
    oid_len: u64,
) {
    push_be32(out, 0);
    push_be32(out, 0);
    push_be32(out, mtime_s);
    push_be32(out, 0);
    push_be32(out, 0);
    push_be32(out, 0);
    push_be32(out, mode);
    push_be32(out, 0);
    push_be32(out, 0);
    push_be32(out, size);
    for _ in 0..oid_len {
        out.push(0);
    }
}

/// The ten stat words and the zeroed 20-byte SHA-1 object name.
pub(crate) fn push_stat_words(out: &mut Vec<u8>, mtime_s: u32, mode: u32, size: u32) {
    push_stat_words_oid(
        out,
        mtime_s,
        mode,
        size,
        crate::git::ObjectFormat::Sha1.checksum(),
    );
}

/// `flags` with the given name length, stage and extended bit.
pub(crate) fn flags_for(path_len: u64, stage: u8, extended: bool) -> u16 {
    let len_bits: u16 = if path_len >= NAME_SATURATED {
        FLAG_NAME_MASK
    } else {
        path_len as u16
    };
    let stage_bits: u16 = ((stage as u16) << FLAG_STAGE_SHIFT) & 0x3000;
    let ext_bit: u16 = if extended { FLAG_EXTENDED } else { 0 };
    len_bits | stage_bits | ext_bit
}

/// One v2/v3 record with arbitrary path bytes and an `oid_len`-byte zeroed object name,
/// padded to an eight-byte boundary measured from its own start.
pub(crate) fn record_oid_bytes(
    path: &[u8],
    oid_len: u64,
    mtime_s: u32,
    mode: u32,
    size: u32,
    flags: u16,
    extended: u16,
    has_extended: bool,
) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    push_stat_words_oid(&mut out, mtime_s, mode, size, oid_len);
    out.push((flags >> 8) as u8);
    out.push((flags & 0xFF) as u8);
    if has_extended {
        out.push((extended >> 8) as u8);
        out.push((extended & 0xFF) as u8);
    }
    out.extend_from_slice(path);
    out.push(0);
    while out.len() as u64 % 8 != 0 {
        out.push(0);
    }
    out
}

/// One v2/v3 record, padded to an eight-byte boundary measured from its own start.
pub(crate) fn record(
    path: &str,
    mtime_s: u32,
    mode: u32,
    size: u32,
    flags: u16,
    extended: u16,
    has_extended: bool,
) -> Vec<u8> {
    let path_bytes: Vec<u8> = path.as_bytes().to_vec();
    record_oid_bytes(
        &path_bytes,
        crate::git::ObjectFormat::Sha1.checksum(),
        mtime_s,
        mode,
        size,
        flags,
        extended,
        has_extended,
    )
}

/// One v2/v3 record in a SHA-256 repository: the same stat words, a 32-byte object name, the flags
/// word, the path and the eight-byte padding, so its header is 74 bytes rather than 62.
pub(crate) fn record_sha256(path: &str, mtime_s: u32, mode: u32, size: u32, flags: u16) -> Vec<u8> {
    let path_bytes: Vec<u8> = path.as_bytes().to_vec();
    record_oid_bytes(
        &path_bytes,
        crate::git::ObjectFormat::Sha256.checksum(),
        mtime_s,
        mode,
        size,
        flags,
        0,
        false,
    )
}

/// One v2/v3 record whose path is arbitrary bytes, not required to be valid UTF-8.
pub(crate) fn record_bytes(path: &[u8], mtime_s: u32, mode: u32, size: u32, flags: u16) -> Vec<u8> {
    record_oid_bytes(
        path,
        crate::git::ObjectFormat::Sha1.checksum(),
        mtime_s,
        mode,
        size,
        flags,
        0,
        false,
    )
}

/// Git's index-v4 varint, most-significant chunk first.
pub(crate) fn push_varint(out: &mut Vec<u8>, value: u64) {
    let mut chunks: Vec<u8> = Vec::new();
    let mut v: u64 = value;
    chunks.push((v & 127) as u8);
    v >>= 7;
    while v > 0 {
        v -= 1;
        chunks.push((128 | (v & 127)) as u8);
        v >>= 7;
    }
    let mut i: u64 = chunks.len() as u64;
    while i > 0 {
        i -= 1;
        out.push(chunks[i as usize]);
    }
}

/// One v4 record whose compressed suffix is arbitrary bytes, not required to be valid UTF-8.
pub(crate) fn record_v4_bytes(
    strip: u64,
    suffix: &[u8],
    mtime_s: u32,
    mode: u32,
    size: u32,
    flags: u16,
) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    push_stat_words(&mut out, mtime_s, mode, size);
    out.push((flags >> 8) as u8);
    out.push((flags & 0xFF) as u8);
    push_varint(&mut out, strip);
    out.extend_from_slice(suffix);
    out.push(0);
    out
}

/// One v4 record: the same header, then the prefix strip and the NUL-terminated suffix, no padding.
pub(crate) fn record_v4(
    strip: u64,
    suffix: &str,
    mtime_s: u32,
    mode: u32,
    size: u32,
    flags: u16,
) -> Vec<u8> {
    let suffix_bytes: Vec<u8> = suffix.as_bytes().to_vec();
    record_v4_bytes(strip, &suffix_bytes, mtime_s, mode, size, flags)
}

/// One v4 record with explicit flags and, when `FLAG_EXTENDED` is set, a second flags word.
pub(crate) fn record_v4_flags_ext(
    strip: u64,
    suffix: &str,
    mtime_s: u32,
    mode: u32,
    size: u32,
    flags: u16,
    extended: u16,
) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    push_stat_words(&mut out, mtime_s, mode, size);
    out.push((flags >> 8) as u8);
    out.push((flags & 0xFF) as u8);
    if (flags & FLAG_EXTENDED) != 0 {
        out.push((extended >> 8) as u8);
        out.push((extended & 0xFF) as u8);
    }
    push_varint(&mut out, strip);
    out.extend_from_slice(&suffix.as_bytes().to_vec());
    out.push(0);
    out
}

/// Appends the real trailing checksum over everything written so far.
pub(crate) fn push_checksum(out: &mut Vec<u8>, width: u64) {
    if width == 32 {
        let h: [u8; 32] = rt::crypto::sha256(out);
        out.extend_from_slice(&h);
    } else {
        let h: [u8; 20] = rt::crypto::sha1(out);
        out.extend_from_slice(&h);
    }
}

/// The 4-byte signature as the big-endian code [[Error.UnsupportedExtension]] reports.
pub(crate) fn signature(text: &str) -> u32 {
    ((text.as_bytes()[0] as u32) << 24)
        | ((text.as_bytes()[1] as u32) << 16)
        | ((text.as_bytes()[2] as u32) << 8)
        | text.as_bytes()[3] as u32
}

/// One optional extension block: signature, big-endian body length, body.
pub(crate) fn extension(sig: &str, body: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(sig.as_bytes());
    push_be32(&mut out, body.len() as u64 as u32);
    out.extend_from_slice(body);
    out
}

/// `parse`'s failure as a value, so a test can compare it.
pub(crate) fn parse_err(bytes: &[u8]) -> Option<Error> {
    match 'try_5: {
        let _ = match parse(bytes) {
            Ok(v) => v,
            Err(e) => break 'try_5 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

/// The decoded path as text; the buffers these tests build hold ASCII.
pub(crate) fn path_text(ix: &Index, e: Entry) -> Result<Str, Malformed> {
    bytes_to_str(e.path(ix))
}

/// The entry at `i`; tests only ask for indices inside the list.
pub(crate) fn entry_at(ix: &Index, i: u64) -> Entry {
    match ix.entry(i) {
        Some(e) => e,
        None => {
            assert!(false);
            Entry {
                path_off: 0,
                path_len: 0,
                mode: 0,
                mtime_s: 0,
                size: 0,
                flags: 0,
                extended: 0,
                stage: 0,
            }
        }
    }
}

/// Whether the entry named `want` carries any bit in `flag`.
pub(crate) fn entry_has_flag(ix: &Index, want: &str, flag: u16) -> bool {
    let mut i: u64 = 0;
    while i < ix.len() {
        if let Some(e) = ix.entry(i) {
            if e.path(ix) == want.as_bytes() {
                return (e.extended & flag) != 0;
            }
        }
        i += 1;
    }
    false
}

/// How many stages the index holds for `want`.
pub(crate) fn stage_count(ix: &Index, want: &str) -> u64 {
    let mut n: u64 = 0;
    let mut i: u64 = 0;
    while i < ix.len() {
        if let Some(e) = ix.entry(i) {
            if e.path(ix) == want.as_bytes() {
                n += 1;
            }
        }
        i += 1;
    }
    n
}

/// Checks the three entry-summary booleans on a decoded index.
pub(crate) fn assert_summary(ix: &Index, conflicts: bool, ita: bool, gitlinks: bool) {
    assert!(ix.has_conflicts() == conflicts);
    assert!(ix.has_intent_to_add() == ita);
    assert!(ix.has_gitlinks() == gitlinks);
}

// ---------------------------------------------------------------------------------------------
// The decoder
// ---------------------------------------------------------------------------------------------
#[test]
fn a_v2_index_decodes_paths_stat_fields_mode_and_flags() {
    rt::testing::check(|| {
        let mut buf: Vec<u8> = index_header(2, 2);
        buf.extend_from_slice(&record(
            "a.txt",
            1_700_000_000,
            0x81A4,
            3,
            flags_for(5, 0, false),
            0,
            false,
        ));
        buf.extend_from_slice(&record(
            "dir/b.txt",
            1_700_000_001,
            0x81A4,
            9,
            flags_for(9, 0, false),
            0,
            false,
        ));
        push_checksum(&mut buf, 20);
        let ix: Index = parse(&buf)?;
        assert_eq!(ix.version, 2);
        assert_eq!(ix.declared, 2);
        assert_eq!(ix.len(), 2);
        let first: Entry = entry_at(&ix, 0);
        let second: Entry = entry_at(&ix, 1);
        assert_eq!(&*path_text(&ix, first)?, "a.txt");
        assert_eq!(&*path_text(&ix, second)?, "dir/b.txt");
        assert_eq!(first.mtime_s, 1_700_000_000);
        assert_eq!(first.size, 3);
        assert_eq!(first.mode, 0x81A4);
        assert!(first.stage0());
        assert!(matches!(ix.entry(2), None));
        Ok(())
    });
}

#[test]
fn a_v3_index_keeps_the_extended_flags_word_and_its_intent_to_add_and_skip_worktree_bits() {
    rt::testing::check(|| {
        let mut buf: Vec<u8> = index_header(3, 3);
        buf.extend_from_slice(&record(
            "plain.txt",
            1,
            0x81A4,
            1,
            flags_for(9, 0, false),
            0,
            false,
        ));
        buf.extend_from_slice(&record(
            "new.txt",
            2,
            0x81A4,
            2,
            flags_for(7, 0, true),
            EXT_INTENT_TO_ADD,
            true,
        ));
        buf.extend_from_slice(&record(
            "skip.txt",
            3,
            0x81A4,
            3,
            flags_for(8, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        ));
        push_checksum(&mut buf, 20);
        let ix: Index = parse(&buf)?;
        assert_eq!(ix.version, 3);
        assert!(entry_has_flag(&ix, "new.txt", EXT_INTENT_TO_ADD));
        assert!(entry_has_flag(&ix, "skip.txt", EXT_SKIP_WORKTREE));
        assert!(!entry_has_flag(&ix, "plain.txt", EXT_INTENT_TO_ADD));
        let without_ita: Index = parse_with(
            &buf,
            Options {
                include_intent_to_add: false,
                stages: StagePolicy::Stage0,
                include_skip_worktree: true,
                object: crate::git::ObjectFormat::Auto,
                include_oids: false,
            },
        )?;
        assert_eq!(without_ita.len(), 2);
        let without_skip: Index = parse_with(
            &buf,
            Options {
                include_skip_worktree: false,
                stages: StagePolicy::Stage0,
                include_intent_to_add: true,
                object: crate::git::ObjectFormat::Auto,
                include_oids: false,
            },
        )?;
        assert_eq!(without_skip.len(), 2);
        Ok(())
    });
}

#[test]
fn a_v4_index_rebuilds_prefix_compressed_paths_including_a_two_byte_strip_varint() {
    rt::testing::check(|| {
        let mut long_a: Str = rt::text::repeat("n", 200);
        long_a.push_str("/a.txt");
        let mut buf: Vec<u8> = index_header(3, 4);
        buf.extend_from_slice(&record_v4(
            0,
            &long_a.clone(),
            10,
            0x81A4,
            1,
            flags_for(long_a.len() as u64, 0, false),
        ));
        buf.extend_from_slice(&record_v4(
            long_a.len() as u64,
            "z",
            11,
            0x81A4,
            2,
            flags_for(1, 0, false),
        ));
        buf.extend_from_slice(&record_v4(0, "zz", 12, 0x81A4, 3, flags_for(3, 0, false)));
        push_checksum(&mut buf, 20);
        let ix: Index = parse(&buf)?;
        assert_eq!(ix.version, 4);
        assert_eq!(&*path_text(&ix, entry_at(&ix, 0))?, &*long_a);
        assert_eq!(&*path_text(&ix, entry_at(&ix, 1))?, "z");
        assert_eq!(&*path_text(&ix, entry_at(&ix, 2))?, "zzz");
        assert_eq!(entry_at(&ix, 2).size, 3);
        Ok(())
    });
}

#[test]
fn v2_and_v4_paths_preserve_arbitrary_bytes_and_long_prefix_compression() {
    rt::testing::check(|| {
        let mut first: Vec<u8> = Vec::new();
        let mut i: u64 = 0;
        while i < 90 {
            first.push((0x80 + i % 32) as u8);
            i += 1;
        }
        let mut buf: Vec<u8> = index_header(3, 4);
        buf.extend_from_slice(&record_v4_bytes(
            0,
            &first,
            1,
            0x81A4,
            1,
            flags_for(first.len() as u64, 0, false),
        ));
        let keep: u64 = 50;
        let mut suffix: Vec<u8> = Vec::new();
        i = 0;
        while i < 40 {
            suffix.push((0xA0 + i % 24) as u8);
            i += 1;
        }
        let mut second: Vec<u8> = Vec::new();
        second.extend_from_slice(&(&first)[..keep as usize]);
        second.extend_from_slice(&suffix);
        buf.extend_from_slice(&record_v4_bytes(
            first.len() as u64 - keep,
            &suffix,
            2,
            0x81A4,
            2,
            flags_for(second.len() as u64, 0, false),
        ));
        let mut seg: Vec<u8> = Vec::new();
        i = 0;
        while i < 70 {
            seg.push((0xC0 + i % 30) as u8);
            i += 1;
        }
        let mut third: Vec<u8> = Vec::new();
        third.extend_from_slice(&seg);
        third.push(b'/');
        third.extend_from_slice(&seg);
        buf.extend_from_slice(&record_v4_bytes(
            second.len() as u64,
            &third,
            3,
            0x81A4,
            3,
            flags_for(third.len() as u64, 0, false),
        ));
        push_checksum(&mut buf, 20);
        let ix: Index = parse(&buf)?;
        assert_eq!(ix.version, 4);
        assert!(entry_at(&ix, 0).path(&ix) == &first);
        assert!(entry_at(&ix, 1).path(&ix) == &second);
        assert!(entry_at(&ix, 2).path(&ix) == &third);
        let mut v2buf: Vec<u8> = index_header(1, 2);
        v2buf.extend_from_slice(&record_bytes(
            &third,
            1,
            0x81A4,
            4,
            flags_for(third.len() as u64, 0, false),
        ));
        push_checksum(&mut v2buf, 20);
        let v2: Index = parse(&v2buf)?;
        assert_eq!(v2.version, 2);
        assert!(entry_at(&v2, 0).path(&v2) == &third);
        Ok(())
    });
}

#[test]
fn an_optional_extension_is_skipped_and_the_sha_1_checksum_is_found() {
    rt::testing::check(|| {
        let mut buf: Vec<u8> = index_header(1, 2);
        buf.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        buf.extend_from_slice(&extension("TREE", b""));
        push_checksum(&mut buf, 20);
        let ix: Index = parse(&buf)?;
        assert!(matches!(ix.object, crate::git::ObjectFormat::Sha1));
        assert_eq!(ix.len(), 1);
        Ok(())
    });
}

#[test]
fn a_sha_256_index_has_32_byte_object_names_and_a_32_byte_checksum() {
    rt::testing::check(|| {
        let mut buf: Vec<u8> = index_header(2, 2);
        buf.extend_from_slice(&record_sha256(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
        ));
        buf.extend_from_slice(&record_sha256(
            "dir/b.txt",
            2,
            0x81A4,
            2,
            flags_for(9, 0, false),
        ));
        buf.extend_from_slice(&extension("TREE", b""));
        push_checksum(&mut buf, 32);
        // `Auto` finds the wider layout on its own, from the bytes alone.
        let ix: Index = parse(&buf)?;
        assert!(matches!(ix.object, crate::git::ObjectFormat::Sha256));
        assert_eq!(ix.declared, 2);
        assert_eq!(ix.len(), 2);
        assert_eq!(&*path_text(&ix, entry_at(&ix, 1))?, "dir/b.txt");
        assert_eq!(entry_at(&ix, 1).size, 2);
        let forced: Index = parse_with(
            &buf,
            Options {
                object: crate::git::ObjectFormat::Sha256,
                stages: StagePolicy::Stage0,
                include_intent_to_add: true,
                include_skip_worktree: true,
                include_oids: false,
            },
        )?;
        assert_eq!(forced.len(), 2);
        // The same bytes read as SHA-1 disagree with the 74-byte record layout, so they are refused
        // rather than decoded into entries with 20-byte object names.
        assert!(matches!(
            parse_err_sized(&buf, crate::git::ObjectFormat::Sha1),
            Some(_)
        ));
        // A 20-byte checksum on a 32-byte-object-name buffer is not a SHA-1 index either.
        let mut short_trailer: Vec<u8> = index_header(2, 2);
        short_trailer.extend_from_slice(&record_sha256(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
        ));
        short_trailer.extend_from_slice(&record_sha256(
            "dir/b.txt",
            2,
            0x81A4,
            2,
            flags_for(9, 0, false),
        ));
        short_trailer.extend_from_slice(&extension("TREE", b""));
        push_checksum(&mut short_trailer, 20);
        assert!(matches!(
            parse_err_sized(&short_trailer, crate::git::ObjectFormat::Sha1),
            Some(_)
        ));
        assert!(matches!(
            parse_err_sized(&short_trailer, crate::git::ObjectFormat::Sha256),
            Some(_)
        ));
        Ok(())
    });
}

#[test]
fn every_malformed_buffer_becomes_a_typed_error_and_no_input_traps() {
    rt::testing::check(|| {
        assert!(parse_err(b"") == Some(Error::TooShort(0)));
        let short: Vec<u8> = index_header(0, 2);
        assert!(parse_err(&short) == Some(Error::TooShort(12)));
        let mut bad_magic: Vec<u8> = index_header(0, 2);
        bad_magic[0] = b'X';
        push_checksum(&mut bad_magic, 20);
        assert!(parse_err(&bad_magic) == Some(Error::BadMagic));
        let mut v1: Vec<u8> = index_header(0, 1);
        push_checksum(&mut v1, 20);
        assert!(parse_err(&v1) == Some(Error::UnsupportedVersion(1)));
        let mut v99: Vec<u8> = index_header(0, 99);
        push_checksum(&mut v99, 20);
        assert!(parse_err(&v99) == Some(Error::UnsupportedVersion(99)));
        let mut impossible: Vec<u8> = index_header(0xFFFF_FFFF, 2);
        push_checksum(&mut impossible, 20);
        assert!(parse_err(&impossible) == Some(Error::Truncated(12)));
        let mut good: Vec<u8> = index_header(1, 2);
        good.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        push_checksum(&mut good, 20);
        assert!(parse_err(&(&good)[..good.len() - 10]) == Some(Error::Truncated(12)));
        let mut ext_in_v2: Vec<u8> = index_header(1, 2);
        ext_in_v2.extend_from_slice(&record("a", 1, 0x81A4, 1, flags_for(1, 0, true), 0, true));
        push_checksum(&mut ext_in_v2, 20);
        assert!(parse_err(&ext_in_v2) == Some(Error::BadEntry(12)));
        let mut hint: Vec<u8> = index_header(1, 2);
        hint.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(4, 0, false),
            0,
            false,
        ));
        push_checksum(&mut hint, 20);
        assert!(parse_err(&hint) == Some(Error::BadPath(12)));
        let mut empty_path: Vec<u8> = index_header(1, 2);
        empty_path.extend_from_slice(&record("", 1, 0x81A4, 1, flags_for(0, 0, false), 0, false));
        push_checksum(&mut empty_path, 20);
        assert!(parse_err(&empty_path) == Some(Error::BadPath(12)));
        let mut long_path: Vec<u8> = index_header(1, 2);
        long_path.extend_from_slice(&record(
            &rt::text::repeat("p", 5000),
            1,
            0x81A4,
            1,
            flags_for(5000, 0, false),
            0,
            false,
        ));
        push_checksum(&mut long_path, 20);
        assert!(parse_err(&long_path) == Some(Error::BadPath(12)));
        let mut link: Vec<u8> = index_header(1, 2);
        link.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        link.extend_from_slice(&extension("link", b""));
        push_checksum(&mut link, 20);
        assert!(parse_err(&link) == Some(Error::UnsupportedExtension(signature("link"))));
        let mut overrun: Vec<u8> = index_header(1, 2);
        overrun.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        overrun.extend_from_slice(b"TREE");
        push_be32(&mut overrun, 1000);
        push_checksum(&mut overrun, 20);
        assert!(parse_err(&overrun) == Some(Error::BadExtension(12 + 72)));
        let mut strip: Vec<u8> = index_header(1, 4);
        strip.extend_from_slice(&record_v4(5, "x", 1, 0x81A4, 1, flags_for(1, 0, false)));
        push_checksum(&mut strip, 20);
        assert!(parse_err(&strip) == Some(Error::BadPath(74)));
        let mut cut_varint: Vec<u8> = index_header(1, 4);
        let mut header_only: Vec<u8> = Vec::new();
        push_stat_words(&mut header_only, 1, 0x81A4, 1);
        header_only.push(0);
        header_only.push(0);
        cut_varint.extend_from_slice(&header_only);
        cut_varint.push(0x80);
        push_checksum(&mut cut_varint, 20);
        assert!(parse_err(&cut_varint) == Some(Error::BadPath(74)));
        // Version 4 refuses an empty reconstructed path and a name hint that disagrees with it, exactly
        // as versions 2 and 3 do.
        let mut v4_empty: Vec<u8> = index_header(1, 4);
        v4_empty.extend_from_slice(&record_v4(0, "", 1, 0x81A4, 1, flags_for(0, 0, false)));
        push_checksum(&mut v4_empty, 20);
        assert!(parse_err(&v4_empty) == Some(Error::BadPath(12)));
        let mut v4_hint: Vec<u8> = index_header(1, 4);
        v4_hint.extend_from_slice(&record_v4(0, "a.txt", 1, 0x81A4, 1, flags_for(4, 0, false)));
        push_checksum(&mut v4_hint, 20);
        assert!(parse_err(&v4_hint) == Some(Error::BadPath(12)));
        // A signature whose first byte is not an uppercase letter is no optional extension: it is
        // refused with its 4-byte code (NUL included), never skipped as an unknown block.
        let mut nul_ext: Vec<u8> = index_header(1, 2);
        nul_ext.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        nul_ext.push(0);
        nul_ext.push(0);
        nul_ext.push(0);
        nul_ext.push(0);
        push_be32(&mut nul_ext, 0);
        push_checksum(&mut nul_ext, 20);
        assert!(parse_err(&nul_ext) == Some(Error::UnsupportedExtension(0)));
        // An optional block ahead of a mandatory one does not end the scan: the mandatory one is found.
        let mut opt_then_link: Vec<u8> = index_header(1, 2);
        opt_then_link.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        opt_then_link.extend_from_slice(&extension("TREE", b""));
        opt_then_link.extend_from_slice(&extension("sdir", b""));
        push_checksum(&mut opt_then_link, 20);
        assert!(parse_err(&opt_then_link) == Some(Error::UnsupportedExtension(signature("sdir"))));
        // A v3 sparse-directory entry (mode 040000, skip-worktree, trailing `/`) is deferred until
        // extension framing and checksum verification: `sdir` reports `UnsupportedExtension`, a bad
        // checksum reports `BadChecksum`, and any missing or mismatched extension reports `BadPath`.
        let mut sparse_with_sdir: Vec<u8> = index_header(2, 3);
        sparse_with_sdir.extend_from_slice(&record(
            "docs/",
            1,
            MODE_DIR,
            0,
            flags_for(5, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        ));
        sparse_with_sdir.extend_from_slice(&record(
            "src/b.c",
            1,
            0x81A4,
            1,
            flags_for(7, 0, false),
            0,
            false,
        ));
        sparse_with_sdir.extend_from_slice(&extension("TREE", b""));
        sparse_with_sdir.extend_from_slice(&extension("sdir", b""));
        push_checksum(&mut sparse_with_sdir, 20);
        assert!(
            parse_err(&sparse_with_sdir) == Some(Error::UnsupportedExtension(signature("sdir")))
        );
        let sparse_last: u64 = sparse_with_sdir.len() as u64 - 1;
        sparse_with_sdir[sparse_last as usize] = sparse_with_sdir[sparse_last as usize] ^ 1;
        assert!(parse_err(&sparse_with_sdir) == Some(Error::BadChecksum(sparse_last)));
        let mut sparse_no_sdir: Vec<u8> = index_header(1, 3);
        sparse_no_sdir.extend_from_slice(&record(
            "docs/",
            1,
            MODE_DIR,
            0,
            flags_for(5, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        ));
        push_checksum(&mut sparse_no_sdir, 20);
        assert!(parse_err(&sparse_no_sdir) == Some(Error::BadPath(12)));
        let mut sparse_wrong_ext: Vec<u8> = index_header(1, 3);
        sparse_wrong_ext.extend_from_slice(&record(
            "docs/",
            1,
            MODE_DIR,
            0,
            flags_for(5, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        ));
        sparse_wrong_ext.extend_from_slice(&extension("link", b""));
        push_checksum(&mut sparse_wrong_ext, 20);
        assert!(parse_err(&sparse_wrong_ext) == Some(Error::BadPath(12)));
        let mut sparse_no_skip: Vec<u8> = index_header(1, 3);
        sparse_no_skip.extend_from_slice(&record(
            "docs/",
            1,
            MODE_DIR,
            0,
            flags_for(5, 0, true),
            0,
            true,
        ));
        sparse_no_skip.extend_from_slice(&extension("sdir", b""));
        push_checksum(&mut sparse_no_skip, 20);
        assert!(parse_err(&sparse_no_skip) == Some(Error::BadPath(12)));
        let mut sparse_file_mode: Vec<u8> = index_header(1, 3);
        sparse_file_mode.extend_from_slice(&record(
            "docs/",
            1,
            0x81A4,
            0,
            flags_for(5, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        ));
        sparse_file_mode.extend_from_slice(&extension("sdir", b""));
        push_checksum(&mut sparse_file_mode, 20);
        assert!(parse_err(&sparse_file_mode) == Some(Error::BadPath(12)));
        let mut sparse_dotdot: Vec<u8> = index_header(1, 3);
        sparse_dotdot.extend_from_slice(&record(
            "../",
            1,
            MODE_DIR,
            0,
            flags_for(3, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        ));
        sparse_dotdot.extend_from_slice(&extension("sdir", b""));
        push_checksum(&mut sparse_dotdot, 20);
        assert!(parse_err(&sparse_dotdot) == Some(Error::BadPath(12)));
        let mut sparse_git: Vec<u8> = index_header(1, 3);
        sparse_git.extend_from_slice(&record(
            ".git/",
            1,
            MODE_DIR,
            0,
            flags_for(5, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        ));
        sparse_git.extend_from_slice(&extension("sdir", b""));
        push_checksum(&mut sparse_git, 20);
        assert!(parse_err(&sparse_git) == Some(Error::BadPath(12)));
        let mut sparse_trunc: Vec<u8> = index_header(1, 3);
        sparse_trunc.extend_from_slice(&record(
            "docs/",
            1,
            MODE_DIR,
            0,
            flags_for(5, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        ));
        sparse_trunc.extend_from_slice(b"sdir");
        push_be32(&mut sparse_trunc, 100);
        push_checksum(&mut sparse_trunc, 20);
        assert!(parse_err(&sparse_trunc) == Some(Error::BadExtension(12 + 72)));
        // An empty split-index replacement name (with zero length hint) is likewise deferred until
        // extension framing and checksum verification, requiring `link` to report `UnsupportedExtension`.
        let mut split_with_link: Vec<u8> = index_header(2, 2);
        split_with_link.extend_from_slice(&record(
            "",
            1,
            0x81A4,
            1,
            flags_for(0, 0, false),
            0,
            false,
        ));
        split_with_link.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        split_with_link.extend_from_slice(&extension("link", b""));
        push_checksum(&mut split_with_link, 20);
        assert!(
            parse_err(&split_with_link) == Some(Error::UnsupportedExtension(signature("link")))
        );
        let split_last: u64 = split_with_link.len() as u64 - 1;
        split_with_link[split_last as usize] = split_with_link[split_last as usize] ^ 1;
        assert!(parse_err(&split_with_link) == Some(Error::BadChecksum(split_last)));
        let mut split_no_link: Vec<u8> = index_header(1, 2);
        split_no_link.extend_from_slice(&record(
            "",
            1,
            0x81A4,
            1,
            flags_for(0, 0, false),
            0,
            false,
        ));
        push_checksum(&mut split_no_link, 20);
        assert!(parse_err(&split_no_link) == Some(Error::BadPath(12)));
        let mut split_wrong_ext: Vec<u8> = index_header(1, 2);
        split_wrong_ext.extend_from_slice(&record(
            "",
            1,
            0x81A4,
            1,
            flags_for(0, 0, false),
            0,
            false,
        ));
        split_wrong_ext.extend_from_slice(&extension("sdir", b""));
        push_checksum(&mut split_wrong_ext, 20);
        assert!(parse_err(&split_wrong_ext) == Some(Error::BadPath(12)));
        let mut split_bad_hint: Vec<u8> = index_header(1, 2);
        split_bad_hint.extend_from_slice(&record(
            "",
            1,
            0x81A4,
            1,
            flags_for(1, 0, false),
            0,
            false,
        ));
        split_bad_hint.extend_from_slice(&extension("link", b""));
        push_checksum(&mut split_bad_hint, 20);
        assert!(parse_err(&split_bad_hint) == Some(Error::BadPath(12)));
        let mut split_v4_with_link: Vec<u8> = index_header(1, 4);
        split_v4_with_link.extend_from_slice(&record_v4(
            0,
            "",
            1,
            0x81A4,
            1,
            flags_for(0, 0, false),
        ));
        split_v4_with_link.extend_from_slice(&extension("link", b""));
        push_checksum(&mut split_v4_with_link, 20);
        assert!(
            parse_err(&split_v4_with_link) == Some(Error::UnsupportedExtension(signature("link")))
        );
        // When both deferred kinds appear, only the one missing its extension fails `BadPath`, and both
        // extensions together surface the first refused signature.
        let mut both_missing_link: Vec<u8> = index_header(2, 3);
        both_missing_link.extend_from_slice(&record(
            "",
            1,
            0x81A4,
            1,
            flags_for(0, 0, false),
            0,
            false,
        ));
        both_missing_link.extend_from_slice(&record(
            "docs/",
            1,
            MODE_DIR,
            0,
            flags_for(5, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        ));
        both_missing_link.extend_from_slice(&extension("sdir", b""));
        push_checksum(&mut both_missing_link, 20);
        assert!(parse_err(&both_missing_link) == Some(Error::BadPath(12)));
        let mut both_missing_sdir: Vec<u8> = index_header(2, 3);
        both_missing_sdir.extend_from_slice(&record(
            "",
            1,
            0x81A4,
            1,
            flags_for(0, 0, false),
            0,
            false,
        ));
        both_missing_sdir.extend_from_slice(&record(
            "docs/",
            1,
            MODE_DIR,
            0,
            flags_for(5, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        ));
        both_missing_sdir.extend_from_slice(&extension("link", b""));
        push_checksum(&mut both_missing_sdir, 20);
        assert!(parse_err(&both_missing_sdir) == Some(Error::BadPath(12 + 64)));
        let mut both_exts: Vec<u8> = index_header(2, 3);
        both_exts.extend_from_slice(&record("", 1, 0x81A4, 1, flags_for(0, 0, false), 0, false));
        both_exts.extend_from_slice(&record(
            "docs/",
            1,
            MODE_DIR,
            0,
            flags_for(5, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        ));
        both_exts.extend_from_slice(&extension("sdir", b""));
        both_exts.extend_from_slice(&extension("link", b""));
        push_checksum(&mut both_exts, 20);
        assert!(parse_err(&both_exts) == Some(Error::UnsupportedExtension(signature("sdir"))));
        // The scan walks past a refused block too, so a truncated one after it is BadExtension: a wrong
        // checksum width is never reported as an unimplemented extension.
        let mut trunc_after: Vec<u8> = index_header(1, 2);
        trunc_after.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        trunc_after.extend_from_slice(&extension("link", b""));
        trunc_after.extend_from_slice(b"TREE");
        push_be32(&mut trunc_after, 100);
        push_checksum(&mut trunc_after, 20);
        assert!(parse_err(&trunc_after) == Some(Error::BadExtension(12 + 72)));
        // Every truncation of a valid buffer is a refusal, never a trap.
        let mut cut: u64 = 0;
        while cut < good.len() as u64 {
            assert!(matches!(parse_err(&(&good)[..cut as usize]), Some(_)));
            cut += 1;
        }
        // Every single-byte corruption is a typed refusal, never a trap or silent pass.
        let mut at: u64 = 0;
        while at < good.len() as u64 {
            good[at as usize] = good[at as usize] ^ 0x5A;
            assert!(matches!(parse_err(&good), Some(_)));
            good[at as usize] = good[at as usize] ^ 0x5A;
            at += 1;
        }
        Ok(())
    });
}

#[test]
fn index_paths_that_could_leave_the_worktree_are_refused() {
    rt::testing::check(|| {
        for &bad in [
            "../escape",
            "../../../../etc/passwd",
            "a/../../etc/passwd",
            "/etc/passwd",
            "a//b",
            "a/./b",
            "a/..",
            "a/",
            "C:/Windows/win.ini",
            "a\\..\\b",
            ".git",
            "a/.git/config",
            "a/.git",
        ]
        .iter()
        {
            let mut buf: Vec<u8> = index_header(1, 2);
            buf.extend_from_slice(&record(
                &rt::owned(&bad),
                1,
                0x81A4,
                1,
                flags_for(bad.len() as u64, 0, false),
                0,
                false,
            ));
            push_checksum(&mut buf, 20);
            assert!(parse_err(&buf) == Some(Error::BadPath(12)));
        }
        assert!(path_safe(b"dir/a.txt") && path_safe(b"...") && path_safe(b"a/b."));
        assert!(path_safe(b".gitignore") && path_safe(b".gitx") && path_safe(b".GIT"));
        assert!(!path_safe(&[46, 46]) && !path_safe(&[97, 0, 98]));
        Ok(())
    });
}

#[test]
fn a_one_bit_change_to_the_trailing_checksum_is_refused() {
    rt::testing::check(|| {
        let mut buf: Vec<u8> = index_header(1, 2);
        buf.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        push_checksum(&mut buf, 20);
        let at: u64 = buf.len() as u64 - 1;
        buf[at as usize] = buf[at as usize] ^ 1;
        assert!(parse_err(&buf) == Some(Error::BadChecksum(at)));
        // The payload is covered too: a flipped stat word is not a silently accepted index.
        let mut body: Vec<u8> = index_header(1, 2);
        body.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        push_checksum(&mut body, 20);
        body[12] = body[12] ^ 1;
        let payload_refused: bool = match 'try_14: {
            let _ = match parse(&body) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Error::BadChecksum(..)) => true,
            Err(_) => {
                assert!(false);
                false
            }
        };
        assert!(payload_refused);
        Ok(())
    });
}

/// [[parse_with]] with only the hash layout forced, so a test can see the other layout's refusal.
pub(crate) fn parse_err_sized(bytes: &[u8], object: crate::git::ObjectFormat) -> Option<Error> {
    match 'try_15: {
        let _ = match parse_with(
            bytes,
            Options {
                object,
                stages: StagePolicy::Stage0,
                include_intent_to_add: true,
                include_skip_worktree: true,
                include_oids: false,
            },
        ) {
            Ok(v) => v,
            Err(e) => break 'try_15 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

// ---------------------------------------------------------------------------------------------
// Repository paths on both host flavors
// ---------------------------------------------------------------------------------------------
#[test]
fn path_helpers_climb_join_and_compare_through_drive_letters_and_both_separators() {
    rt::testing::check(|| {
        let win: PathFlavor = PathFlavor::Windows;
        assert!(rt::path::is_abs_in(win, "C:\\a\\b"));
        assert!(rt::path::is_abs_in(win, "C:/a/b"));
        assert!(rt::path::is_abs_in(win, "\\\\srv\\share\\a"));
        assert!(!rt::path::is_abs_in(win, "a\\b"));
        assert!(!rt::path::is_abs_in(win, "C:a"));
        assert!(matches!(parent_dir_in(win, "C:\\a\\b"), Some(up) if up == "C:\\a"));
        assert!(matches!(parent_dir_in(win, "C:\\a"), Some(root_drive) if root_drive == "C:\\"));
        assert!(matches!(parent_dir_in(win, "C:\\"), None));
        assert!(relative_path_is(win, "C:\\a", "C:\\a\\b", "b"));
        assert_eq!(&*prefix_below_in(win, "C:\\a", "C:\\a\\b"), "b/");
        assert_eq!(&*prefix_below_in(win, "C:\\a", "C:\\a"), "");
        assert_eq!(
            &*anchored_path_in(win, "C:\\repo\\.git", "..\\wt"),
            "C:\\repo\\wt"
        );
        let posix: PathFlavor = PathFlavor::Posix;
        assert!(matches!(parent_dir_in(posix, "/a/b"), Some(up) if up == "/a"));
        assert!(matches!(parent_dir_in(posix, "/"), None));
        assert_eq!(&*prefix_below_in(posix, "/a", "/a/b"), "b/");
        assert_eq!(&*anchored_path_in(posix, "/repo/.git", "../wt"), "/repo/wt");
        Ok(())
    });
}

/// [[std.path.relative_in]]'s answer for one pair, compared by a test without an `Option` compare.
pub(crate) fn relative_path_is(flavor: PathFlavor, base: &str, path: &str, want: &str) -> bool {
    rt::path::relative_in(flavor, base, path) == *want
}

// ---------------------------------------------------------------------------------------------
// Real repositories
// ---------------------------------------------------------------------------------------------
/// The `git` program: `GIT` when set, otherwise `git` from `PATH`.
pub(crate) fn git_program() -> Str {
    rt::sys::env::var("GIT").unwrap_or_else(|| Str::lit("git"))
}

/// The environment for `git`, without the settings of the user and the machine: a commit must not ask for the key of whoever runs the
/// tests, or run their hooks.
pub(crate) fn plain_git_env() -> Vec<Str> {
    let mut env: Vec<Str> = std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
        .filter(|(k, _)| !k.starts_with("GIT_"))
        .map(|(k, v)| rt::text(&[&k.as_str(), &"=", &v.as_str()]))
        .collect();
    for one in [
        "GIT_CONFIG_NOSYSTEM=1",
        "GIT_CONFIG_SYSTEM=/dev/null",
        "GIT_CONFIG_GLOBAL=/dev/null",
        "GIT_TERMINAL_PROMPT=0",
    ] {
        env.push(Str::lit(one));
    }
    env
}

/// Runs git in `dir`, answering its output whether it succeeded or not.
pub(crate) fn git_run(dir: &str, words: &Vec<Str>) -> Result<Output, IoError> {
    let mut cmd: Command = rt::sys::command(&git_program());
    cmd.env = Some(plain_git_env());
    rt::sys::arg(&mut cmd, "-C");
    rt::sys::arg(&mut cmd, dir);
    for w in words.iter() {
        rt::sys::arg(&mut cmd, w);
    }
    rt::sys::process::run_status(&cmd)
}

/// The exit code of an output's status, `None` for a signal or an unknown status.
pub(crate) fn exit_code(status: Exit) -> Option<u8> {
    match status {
        Exit::Code(code) => Some(code),
        Exit::Signal(..) => None,
        Exit::Unknown => None,
    }
}

/// Runs git and asserts a zero exit, printing stderr when it did not.
pub(crate) fn git_ok(dir: &str, words: &Vec<Str>) -> Result<Output, IoError> {
    let out: Output = git_run(dir, words)?;
    if exit_code(out.status) != Some(0) {
        rt::sys::stdio::eprintln(&rt::text(&[&"git failed: ", &out.stderr]));
    }
    assert!(exit_code(out.status) == Some(0));
    Ok(out)
}

/// Runs git and captures its stdout byte for byte, asserting a zero exit.
pub(crate) fn git_bytes_ok(dir: &str, words: &Vec<Str>) -> Result<BytesOutput, IoError> {
    let mut cmd: Command = rt::sys::command(&git_program());
    cmd.env = Some(plain_git_env());
    rt::sys::arg(&mut cmd, "-C");
    rt::sys::arg(&mut cmd, dir);
    for w in words.iter() {
        rt::sys::arg(&mut cmd, w);
    }
    let out: BytesOutput = rt::sys::run_bytes(&cmd, 0)?;
    assert!(exit_code(out.status) == Some(0));
    Ok(out)
}

/// The NUL-terminated listed paths, matching what `git ls-files -z` writes.
pub(crate) fn listed_z(ix: &Index, prefix: &str, opts: Options) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for &l in ix.list(prefix, opts).iter() {
        out.extend_from_slice(l.path(ix));
        out.push(0);
    }
    out
}

/// The NUL-terminated tracked paths, matching what `git ls-files -z` writes.
pub(crate) fn joined_z(paths: &Vec<Str>) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for p in paths.iter() {
        let bytes: Vec<u8> = p.as_bytes().to_vec();
        out.extend_from_slice(&bytes);
        out.push(0);
    }
    out
}

/// Requests index format `version` and checks both `listed_z` and `joined_z` against
/// `git ls-files -z` byte for byte at the repository root and its `dir` subdirectory.
pub(crate) fn check_index_z(
    repo: &str,
    version: u32,
) -> Result<(), rt::OneOf3<Error, IoError, Malformed>> {
    let _ = git_ok(
        &rt::owned(&repo),
        &vec![
            Str::lit("update-index"),
            Str::lit("--index-version"),
            rt::text(&[&version]),
        ],
    )
    .map_err(rt::OneOf3::B)?;
    let opened: (crate::git::Repo, Index) =
        open_with(&rt::owned(&repo), Options::all()).map_err(|e| match e {
            rt::OneOf2::A(e) => rt::OneOf3::A(e),
            rt::OneOf2::B(e) => rt::OneOf3::B(e),
        })?;
    assert_eq!(opened.1.version, version);
    let root_got: Vec<u8> = listed_z(&opened.1, &opened.0.prefix.clone(), Options::all());
    let root_want: BytesOutput = git_bytes_ok(
        &rt::owned(&repo),
        &vec![Str::lit("ls-files"), Str::lit("-z")],
    )
    .map_err(rt::OneOf3::B)?;
    assert!(&root_got == &root_want.stdout);
    let under_got: Vec<u8> = joined_z(&tracked_under(&rt::owned(&repo), Options::all())?);
    assert!(&under_got == &root_want.stdout);
    let sub: Str = rt::path::join(repo, "dir");
    let sub_opened: (crate::git::Repo, Index) =
        open_with(&sub.clone(), Options::all()).map_err(|e| match e {
            rt::OneOf2::A(e) => rt::OneOf3::A(e),
            rt::OneOf2::B(e) => rt::OneOf3::B(e),
        })?;
    assert_eq!(&*sub_opened.0.prefix, "dir/");
    let sub_got: Vec<u8> = listed_z(&sub_opened.1, &sub_opened.0.prefix.clone(), Options::all());
    let sub_want: BytesOutput =
        git_bytes_ok(&sub.clone(), &vec![Str::lit("ls-files"), Str::lit("-z")])
            .map_err(rt::OneOf3::B)?;
    assert!(&sub_got == &sub_want.stdout);
    let sub_under: Vec<u8> = joined_z(&tracked_under(&sub, Options::all())?);
    assert!(&sub_under == &sub_want.stdout);
    Ok(())
}

/// Writes `text` to `dir/rel`, creating the parent directories.
pub(crate) fn write_file_in(dir: &str, rel: &str, text: &str) -> Result<(), IoError> {
    let path: Str = rt::path::join(dir, rel);
    let parent: Str = rt::path::parent(&path.clone()).unwrap_or_else(|_| rt::owned(&dir));
    rt::sys::fs::make_dir_all(&parent)?;
    rt::sys::fs::write(&path, &text.as_bytes().to_vec())
}

/// Commits everything with a test identity, so no repository needs global config.
pub(crate) fn commit_all(dir: &str, message: &str) -> Result<(), IoError> {
    let _ = git_ok(dir, &vec![Str::lit("add"), Str::lit("-A")])?;
    let _ = git_ok(
        dir,
        &vec![
            Str::lit("-c"),
            Str::lit("user.name=Test"),
            Str::lit("-c"),
            Str::lit("user.email=test@example.com"),
            Str::lit("commit"),
            Str::lit("-qm"),
            rt::owned(&message),
        ],
    )?;
    Ok(())
}

/// The newline-separated paths of a list, matching what `git ls-files` writes.
pub(crate) fn joined(paths: &Vec<Str>) -> Str {
    let mut out: Str = Str::new();
    for p in paths.iter() {
        out.push_str(p);
        out.push_str("\n");
    }
    out
}

/// A fresh repository with `files` staged files spread over four directories.
pub(crate) fn seed_repo(repo: &str, files: u64) -> Result<(), IoError> {
    let _ = git_ok(repo, &vec![Str::lit("init"), Str::lit("-q")])?;
    let mut i: u64 = 0;
    while i < files {
        let rel: Str = rt::text(&[&"dir", &(i % 4), &"/file", &i, &".txt"]);
        write_file_in(repo, &rel, &rt::text(&[&"body ", &i, &"\n"]))?;
        i += 1;
    }
    commit_all(repo, "seed")
}

#[test]
fn a_v2_index_lists_exactly_what_git_ls_files_prints() {
    rt::testing::check(|| {
        let _layer_22 = rt::sys::SystemFs::provide();
        let _layer_23 = rt::sys::SystemProcess::provide();
        let _layer_24 = rt::sys::SystemEnv::provide();
        let _layer_25 = rt::sys::SystemStdio::provide();

        let td: TempDir = rt::TempDir::with_prefix("gi-v2")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let repo: Str = rt::TempDir::path(td);
        seed_repo(&repo, 12)?;
        write_file_in(&repo, "sp ace.txt", "s")?;
        write_file_in(&repo, "dir/deep/nested.txt", "n")?;
        let _ = git_ok(&repo, &vec![Str::lit("add"), Str::lit("-A")])?;
        let opened: (crate::git::Repo, Index) = open_with(&repo, Options::all())?;
        assert_eq!(opened.1.version, 2);
        let expected = &git_ok(&repo, &vec![Str::lit("ls-files")])?.stdout;
        assert_eq!(
            &*joined(&tracked_under(&repo, Options::all())?),
            AsRef::<str>::as_ref(&expected)
        );
        assert!(rt::text::contains(expected, "dir/deep/nested.txt\n"));
        assert!(rt::text::contains(expected, "sp ace.txt\n"));
        Ok(())
    });
}

#[test]
fn a_v3_index_matches_git_ls_files_with_an_intent_to_add_and_a_skip_worktree_entry() {
    rt::testing::check(|| {
        let _layer_26 = rt::sys::SystemFs::provide();
        let _layer_27 = rt::sys::SystemProcess::provide();
        let _layer_28 = rt::sys::SystemEnv::provide();
        let _layer_29 = rt::sys::SystemStdio::provide();

        let td: TempDir = rt::TempDir::with_prefix("gi-v3")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let repo: Str = rt::TempDir::path(td);
        seed_repo(&repo, 2)?;
        write_file_in(&repo, "new.txt", "new")?;
        let _ = git_ok(
            &repo,
            &vec![Str::lit("add"), Str::lit("-N"), Str::lit("new.txt")],
        )?;
        let _ = git_ok(
            &repo,
            &vec![
                Str::lit("update-index"),
                Str::lit("--skip-worktree"),
                Str::lit("dir0/file0.txt"),
            ],
        )?;
        let opened: (crate::git::Repo, Index) = open_with(&repo, Options::all())?;
        assert_eq!(opened.1.version, 3);
        assert!(entry_has_flag(&opened.1, "new.txt", EXT_INTENT_TO_ADD));
        assert!(entry_has_flag(
            &opened.1,
            "dir0/file0.txt",
            EXT_SKIP_WORKTREE
        ));
        let expected = &git_ok(&repo, &vec![Str::lit("ls-files")])?.stdout;
        assert_eq!(
            &*joined(&tracked_under(&repo, Options::all())?),
            AsRef::<str>::as_ref(&expected)
        );
        let no_ita: Vec<Str> = tracked_under(
            &repo,
            Options {
                include_intent_to_add: false,
                stages: StagePolicy::Stage0,
                include_skip_worktree: true,
                object: crate::git::ObjectFormat::Auto,
                include_oids: false,
            },
        )?;
        assert_eq!(&*joined(&no_ita), "dir0/file0.txt\ndir1/file1.txt\n");
        let no_skip: Vec<Str> = tracked_under(
            &repo,
            Options {
                include_skip_worktree: false,
                stages: StagePolicy::Stage0,
                include_intent_to_add: true,
                object: crate::git::ObjectFormat::Auto,
                include_oids: false,
            },
        )?;
        assert_eq!(&*joined(&no_skip), "dir1/file1.txt\nnew.txt\n");
        Ok(())
    });
}

#[test]
fn a_v4_prefix_compressed_index_lists_exactly_what_git_ls_files_prints() {
    rt::testing::check(|| {
        let _layer_30 = rt::sys::SystemFs::provide();
        let _layer_31 = rt::sys::SystemProcess::provide();
        let _layer_32 = rt::sys::SystemEnv::provide();
        let _layer_33 = rt::sys::SystemStdio::provide();

        let td: TempDir = rt::TempDir::with_prefix("gi-v4")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let repo: Str = rt::TempDir::path(td);
        seed_repo(&repo, 40)?;
        let _ = git_ok(
            &repo,
            &vec![
                Str::lit("update-index"),
                Str::lit("--index-version"),
                Str::lit("4"),
            ],
        )?;
        let opened: (crate::git::Repo, Index) = open_with(&repo, Options::all())?;
        assert_eq!(opened.1.version, 4);
        let expected = &git_ok(&repo, &vec![Str::lit("ls-files")])?.stdout;
        assert_eq!(
            &*joined(&tracked_under(&repo, Options::all())?),
            AsRef::<str>::as_ref(&expected)
        );
        Ok(())
    });
}

#[test]
fn path_edge_cases_match_git_ls_files_z_in_v2_v3_and_v4_at_the_root_and_a_subdirectory() {
    rt::testing::check(|| {
        let _layer_34 = rt::sys::SystemFs::provide();
        let _layer_35 = rt::sys::SystemProcess::provide();
        let _layer_36 = rt::sys::SystemEnv::provide();
        let _layer_37 = rt::sys::SystemStdio::provide();

        let td: TempDir = rt::TempDir::with_prefix("gi-z")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let repo: Str = rt::TempDir::path(td);
        let _ = git_ok(&repo, &vec![Str::lit("init"), Str::lit("-q")])?;
        write_file_in(&repo, "dir/a file.txt", "a")?;
        write_file_in(&repo, "dir/-leading.txt", "d")?;
        write_file_in(
            &repo,
            "dir/nested/deep/path/with/a/long leaf name that crosses find thresholds.txt",
            "l",
        )?;
        write_file_in(&repo, "dir2/sibling.txt", "s")?;
        {
            write_file_in(&repo, "dir/tab\tname.txt", "t")?;
            write_file_in(&repo, "dir/line\nbreak.txt", "n")?;
            write_file_in(&repo, "dir/quote\"name.txt", "q")?;
        }
        commit_all(&repo.clone(), "edge paths")?;
        check_index_z(&repo.clone(), 2)?;
        write_file_in(&repo.clone(), "dir/intent.txt", "i")?;
        let _ = git_ok(
            &repo.clone(),
            &vec![Str::lit("add"), Str::lit("-N"), Str::lit("dir/intent.txt")],
        )?;
        let _ = git_ok(
            &repo.clone(),
            &vec![
                Str::lit("update-index"),
                Str::lit("--skip-worktree"),
                Str::lit("dir/a file.txt"),
            ],
        )?;
        check_index_z(&repo.clone(), 3)?;
        check_index_z(&repo, 4)?;
        Ok(())
    });
}

#[test]
fn a_linked_worktree_reads_its_own_index_and_a_subdirectory_filters_to_its_prefix() {
    rt::testing::check(|| {
        let _layer_38 = rt::sys::SystemFs::provide();
        let _layer_39 = rt::sys::SystemProcess::provide();
        let _layer_40 = rt::sys::SystemEnv::provide();
        let _layer_41 = rt::sys::SystemStdio::provide();

        let td: TempDir = rt::TempDir::with_prefix("gi-wt")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let root: Str = rt::TempDir::join(td, "repo")?;
        let wt: Str = rt::TempDir::join(td, "wt")?;
        rt::sys::fs::make_dir_all(&root.clone())?;
        let _ = git_ok(&root.clone(), &vec![Str::lit("init"), Str::lit("-q")])?;
        write_file_in(&root.clone(), "base.txt", "base")?;
        write_file_in(&root.clone(), "sub/root-only.txt", "r")?;
        commit_all(&root.clone(), "base")?;
        let _ = git_ok(
            &root.clone(),
            &vec![
                Str::lit("worktree"),
                Str::lit("add"),
                Str::lit("-q"),
                wt.clone(),
                Str::lit("-b"),
                Str::lit("feat"),
            ],
        )?;
        write_file_in(&wt.clone(), "only-in-wt.txt", "w")?;
        write_file_in(&wt.clone(), "sub/inside.txt", "i")?;
        let _ = git_ok(&wt.clone(), &vec![Str::lit("add"), Str::lit("-A")])?;
        let repo: crate::git::Repo = resolve(&wt.clone())?;
        assert_eq!(&*repo.prefix, "");
        assert!(repo.git_dir != repo.common_dir);
        assert!(rt::text::contains(&repo.git_dir, "worktrees"));
        assert_eq!(
            &*joined(&tracked_under(&wt.clone(), Options::all())?),
            &*git_ok(&wt.clone(), &vec![Str::lit("ls-files")])?.stdout
        );
        let sub: Str = rt::path::join(&wt.clone(), "sub");
        let sub_repo: crate::git::Repo = resolve(&sub.clone())?;
        assert_eq!(&*sub_repo.prefix, "sub/");
        assert_eq!(
            &*joined(&tracked_under(&sub.clone(), Options::all())?),
            &*git_ok(&sub.clone(), &vec![Str::lit("ls-files")])?.stdout
        );
        assert_eq!(
            &*joined(&tracked_under(&sub, Options::all())?),
            "inside.txt\nroot-only.txt\n"
        );
        assert!(!rt::text::contains(
            &joined(&tracked_under(&sub.clone(), Options::all())?),
            "only-in-wt.txt"
        ));
        Ok(())
    });
}

#[test]
fn an_unmerged_path_keeps_every_stage_under_all_and_none_under_stage0() {
    rt::testing::check(|| {
        let _layer_42 = rt::sys::SystemFs::provide();
        let _layer_43 = rt::sys::SystemProcess::provide();
        let _layer_44 = rt::sys::SystemEnv::provide();
        let _layer_45 = rt::sys::SystemStdio::provide();

        let td: TempDir = rt::TempDir::with_prefix("gi-conflict")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let repo: Str = rt::TempDir::path(td);
        let _ = git_ok(&repo, &vec![Str::lit("init"), Str::lit("-q")])?;
        write_file_in(&repo, "a.txt", "base")?;
        write_file_in(&repo, "b.txt", "b")?;
        commit_all(&repo, "base")?;
        let head = git_ok(
            &repo,
            &vec![
                Str::lit("rev-parse"),
                Str::lit("--abbrev-ref"),
                Str::lit("HEAD"),
            ],
        )?;
        let base = head.stdout.trim_ascii();
        let _ = git_ok(
            &repo,
            &vec![
                Str::lit("checkout"),
                Str::lit("-q"),
                Str::lit("-b"),
                Str::lit("side"),
            ],
        )?;
        write_file_in(&repo, "a.txt", "side")?;
        let _ = git_ok(
            &repo,
            &vec![
                Str::lit("-c"),
                Str::lit("user.name=Test"),
                Str::lit("-c"),
                Str::lit("user.email=test@example.com"),
                Str::lit("commit"),
                Str::lit("-qam"),
                Str::lit("side"),
            ],
        )?;
        let _ = git_ok(
            &repo,
            &vec![Str::lit("checkout"), Str::lit("-q"), rt::owned(&base)],
        )?;
        write_file_in(&repo, "a.txt", "main")?;
        let _ = git_ok(
            &repo,
            &vec![
                Str::lit("-c"),
                Str::lit("user.name=Test"),
                Str::lit("-c"),
                Str::lit("user.email=test@example.com"),
                Str::lit("commit"),
                Str::lit("-qam"),
                Str::lit("main"),
            ],
        )?;
        let merge: Output = git_run(
            &repo,
            &vec![
                Str::lit("-c"),
                Str::lit("user.name=Test"),
                Str::lit("-c"),
                Str::lit("user.email=test@example.com"),
                Str::lit("merge"),
                Str::lit("side"),
            ],
        )?;
        assert!(exit_code(merge.status) == Some(1));
        let all: (crate::git::Repo, Index) = open_with(&repo, Options::all())?;
        assert_eq!(stage_count(&all.1, "a.txt"), 3);
        assert_eq!(
            &*joined(&tracked_under(&repo, Options::all())?),
            &*git_ok(&repo, &vec![Str::lit("ls-files")])?.stdout
        );
        assert_eq!(
            &*joined(&tracked_under(&repo, Options::default())?),
            "b.txt\n"
        );
        Ok(())
    });
}

#[test]
fn a_repository_that_never_staged_anything_lists_no_files() {
    rt::testing::check(|| {
        let _layer_46 = rt::sys::SystemFs::provide();
        let _layer_47 = rt::sys::SystemProcess::provide();
        let _layer_48 = rt::sys::SystemEnv::provide();
        let _layer_49 = rt::sys::SystemStdio::provide();

        let td: TempDir = rt::TempDir::with_prefix("gi-empty")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let repo: Str = rt::TempDir::path(td);
        let _ = git_ok(&repo, &vec![Str::lit("init"), Str::lit("-q")])?;
        assert_eq!(tracked_under(&repo, Options::default())?.len() as u64, 0);
        assert!(open_with(&repo, Options::default())?.1.is_empty());
        Ok(())
    });
}

/// Creates `link` as a symbolic link to `target` with the host's `ln`, answering whether it
/// succeeded. The tests skip where `ln` is absent (Windows).
pub(crate) fn make_symlink(target: &str, link: &str) -> Result<bool, IoError> {
    let mut cmd: Command = rt::sys::command("ln");
    rt::sys::arg(&mut cmd, "-s");
    rt::sys::arg(&mut cmd, target);
    rt::sys::arg(&mut cmd, link);
    let out: Output = rt::sys::process::run_status(&cmd)?;
    Ok(exit_code(out.status) == Some(0))
}

#[test]
fn a_git_symlink_to_a_directory_resolves_like_a_git_directory() {
    rt::testing::check(|| {
        {
            let _layer_50 = rt::sys::SystemFs::provide();
            let _layer_51 = rt::sys::SystemProcess::provide();
            let _layer_52 = rt::sys::SystemEnv::provide();
            let _layer_53 = rt::sys::SystemStdio::provide();

            // No ln on Windows; assert the skip itself so the test never passes silently.
            {
                assert!(true);
                let td: TempDir = rt::TempDir::with_prefix("gi-symlink")?;
                let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
                let td = &mut *td_scope;
                let repo: Str = rt::path::join(&rt::TempDir::path(td), "repo");
                rt::sys::fs::make_dir_all(&repo.clone())?;
                let _ = git_ok(&repo.clone(), &vec![Str::lit("init"), Str::lit("-q")])?;
                write_file_in(&repo.clone(), "base.txt", "base")?;
                commit_all(&repo.clone(), "base")?;
                let meta: Str = rt::path::join(&rt::TempDir::path(td), "meta");
                rt::sys::fs::rename(&rt::path::join(&repo.clone(), ".git"), &meta.clone())?;
                assert!(make_symlink(&meta, &rt::path::join(&repo.clone(), ".git"))?);
                let found: crate::git::Repo = resolve(&repo.clone())?;
                assert_eq!(&*found.git_dir, &*rt::path::join(&repo.clone(), ".git"));
                assert_eq!(&*found.common_dir, &*found.git_dir);
                assert_eq!(
                    &*joined(&tracked_under(&repo, Options::all())?),
                    "base.txt\n"
                );
                Ok(())
            }
        }
    });
}

/// Whether resolving `start` fails with `Error.BadGitFile`; any other failure, including a leaked
/// `std.sys.IoError`, answers `false`.
pub(crate) fn resolve_is_bad_gitfile(start: &str) -> bool {
    match 'try_54: {
        let _ = match resolve(start) {
            Ok(v) => v,
            Err(e) => break 'try_54 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(Error::BadGitFile)) => true,
        Err(rt::OneOf2::A(Error::NotARepo)) => false,
        Err(rt::OneOf2::A(Error::TooShort(..))) => false,
        Err(rt::OneOf2::A(Error::BadMagic)) => false,
        Err(rt::OneOf2::A(Error::UnsupportedVersion(..))) => false,
        Err(rt::OneOf2::A(Error::Truncated(..))) => false,
        Err(rt::OneOf2::A(Error::BadEntry(..))) => false,
        Err(rt::OneOf2::A(Error::BadPath(..))) => false,
        Err(rt::OneOf2::A(Error::BadExtension(..))) => false,
        Err(rt::OneOf2::A(Error::BadChecksum(..))) => false,
        Err(rt::OneOf2::A(Error::UnsupportedExtension(..))) => false,
        Err(rt::OneOf2::B(IoError { .. })) => false,
    }
}

#[test]
fn a_dangling_git_symlink_and_one_to_a_file_are_badgitfile_never_a_leaked_ioerror() {
    rt::testing::check(|| {
        {
            let _layer_55 = rt::sys::SystemFs::provide();
            let _layer_56 = rt::sys::SystemProcess::provide();
            let _layer_57 = rt::sys::SystemEnv::provide();
            let _layer_58 = rt::sys::SystemStdio::provide();

            // No ln on Windows; assert the skip itself so the test never passes silently.
            {
                assert!(true);
                let td: TempDir = rt::TempDir::with_prefix("gi-badlink")?;
                let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
                let td = &mut *td_scope;
                let base: Str = rt::TempDir::path(td);
                let repo: Str = rt::path::join(&base.clone(), "repo");
                rt::sys::fs::make_dir_all(&repo.clone())?;
                let dot_git: Str = rt::path::join(&repo.clone(), ".git");
                // A link whose target does not exist: `resolve` folds the missing name instead of
                // failing, so only the stat below can turn it into BadGitFile rather than NotFound.
                assert!(make_symlink("missing-git-dir", &dot_git.clone())?);
                assert!(resolve_is_bad_gitfile(&repo.clone()));
                // A link to a regular file, here a `gitdir:` pointer, is not a git directory either.
                rt::sys::fs::remove(&dot_git.clone())?;
                let gitfile: Str = rt::path::join(&base.clone(), "gitfile");
                rt::sys::fs::write(&gitfile.clone(), &"gitdir: /nowhere\n".as_bytes().to_vec())?;
                assert!(make_symlink(&gitfile, &dot_git.clone())?);
                assert!(resolve_is_bad_gitfile(&repo.clone()));
                Ok(())
            }
        }
    });
}

#[test]
fn a_relative_commondir_behind_a_git_symlink_anchors_to_the_resolved_target() {
    rt::testing::check(|| {
        {
            let _layer_59 = rt::sys::SystemFs::provide();
            let _layer_60 = rt::sys::SystemProcess::provide();
            let _layer_61 = rt::sys::SystemEnv::provide();
            let _layer_62 = rt::sys::SystemStdio::provide();

            // No ln on Windows; assert the skip itself so the test never passes silently.
            {
                assert!(true);
                let td: TempDir = rt::TempDir::with_prefix("gi-commondir")?;
                let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
                let td = &mut *td_scope;
                let base: Str = rt::TempDir::path(td);
                let repo: Str = rt::path::join(&base.clone(), "repo");
                let meta: Str = rt::path::join(&base.clone(), "meta");
                let shared: Str = rt::path::join(&base.clone(), "shared");
                rt::sys::fs::make_dir_all(&repo.clone())?;
                rt::sys::fs::make_dir_all(&meta.clone())?;
                rt::sys::fs::make_dir_all(&shared)?;
                write_file_in(&meta.clone(), "commondir", "../shared\n")?;
                assert!(make_symlink(
                    &meta.clone(),
                    &rt::path::join(&repo.clone(), ".git")
                )?);
                let found: crate::git::Repo = resolve(&repo.clone())?;
                // A relative `commondir` is relative to the directory the link names, so anchoring it
                // to the link's own `.git` would answer `repo/shared` instead of `meta/../shared`.
                let real_meta: Str = rt::sys::fs::resolve(&meta.clone())?;
                assert_eq!(
                    &*found.common_dir,
                    &*rt::path::normalize(&rt::path::join(&real_meta, "../shared"))
                );
                assert!(found.common_dir != rt::path::join(&repo.clone(), "shared"));
                Ok(())
            }
        }
    });
}

#[test]
fn a_sha_256_repository_lists_exactly_what_git_ls_files_prints_in_v2_and_v4() {
    rt::testing::check(|| {
        {
            let _layer_63 = rt::sys::SystemFs::provide();
            let _layer_64 = rt::sys::SystemProcess::provide();
            let _layer_65 = rt::sys::SystemEnv::provide();
            let _layer_66 = rt::sys::SystemStdio::provide();

            let td: TempDir = rt::TempDir::with_prefix("gi-sha256")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let repo: Str = rt::TempDir::path(td);
            // A git older than 2.29 has no SHA-256 repositories; skip only on an unsupported-format refusal.
            let init: Output = git_run(
                &repo,
                &vec![
                    Str::lit("init"),
                    Str::lit("-q"),
                    Str::lit("--object-format=sha256"),
                ],
            )?;
            if exit_code(init.status) == Some(0) {
                write_file_in(&repo, "dir/a.txt", "a")?;
                write_file_in(&repo, "b.txt", "b")?;
                commit_all(&repo, "seed")?;
                let opened: (crate::git::Repo, Index) = open_with(&repo, Options::all())?;
                assert!(matches!(opened.1.object, crate::git::ObjectFormat::Sha256));
                assert_eq!(opened.1.version, 2);
                assert_eq!(
                    &*joined(&tracked_under(&repo, Options::all())?),
                    &*git_ok(&repo, &vec![Str::lit("ls-files")])?.stdout
                );
                let _ = git_ok(
                    &repo,
                    &vec![
                        Str::lit("update-index"),
                        Str::lit("--index-version"),
                        Str::lit("4"),
                    ],
                )?;
                let v4: (crate::git::Repo, Index) = open_with(&repo, Options::all())?;
                assert!(matches!(v4.1.object, crate::git::ObjectFormat::Sha256));
                assert_eq!(v4.1.version, 4);
                assert_eq!(
                    &*joined(&tracked_under(&repo, Options::all())?),
                    &*git_ok(&repo, &vec![Str::lit("ls-files")])?.stdout
                );
                Ok(())
            } else {
                let err: Str = rt::text::ascii_lower_str(&init.stderr);
                let unsupported: bool = (rt::text::contains(&err, "unknown option")
                    && rt::text::contains(&err, "object-format"))
                    || rt::text::contains(&err, "unknown hash algorithm")
                    || rt::text::contains(&err, "invalid object format")
                    || rt::text::contains(&err, "unsupported object format");
                if !unsupported {
                    rt::sys::stdio::eprintln(&rt::text(&[&"git failed: ", &init.stderr]));
                }
                assert!(unsupported);
                Ok(())
            }
        }
    });
}

#[test]
fn a_directory_with_no_repository_above_it_fails_notarepo() {
    rt::testing::check(|| {
        let _layer_68 = rt::sys::SystemFs::provide();
        let _layer_69 = rt::sys::SystemProcess::provide();
        let _layer_70 = rt::sys::SystemEnv::provide();
        let _layer_71 = rt::sys::SystemStdio::provide();

        let td: TempDir = rt::TempDir::with_prefix("gi-norepo")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let start: Str = rt::TempDir::path(td);
        let not_repo: bool = match 'try_67: {
            let _ = match resolve(&start) {
                Ok(v) => v,
                Err(e) => break 'try_67 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::A(Error::NotARepo)) => true,
            Err(rt::OneOf2::A(Error::TooShort(..))) => false,
            Err(rt::OneOf2::A(Error::BadMagic)) => false,
            Err(rt::OneOf2::A(Error::UnsupportedVersion(..))) => false,
            Err(rt::OneOf2::A(Error::Truncated(..))) => false,
            Err(rt::OneOf2::A(Error::BadEntry(..))) => false,
            Err(rt::OneOf2::A(Error::BadPath(..))) => false,
            Err(rt::OneOf2::A(Error::BadExtension(..))) => false,
            Err(rt::OneOf2::A(Error::BadChecksum(..))) => false,
            Err(rt::OneOf2::A(Error::UnsupportedExtension(..))) => false,
            Err(rt::OneOf2::A(Error::BadGitFile)) => false,
            Err(rt::OneOf2::B(IoError { .. })) => false,
        };
        assert!(not_repo);
        Ok(())
    });
}

#[test]
fn darwin_apfs_case_and_nfc_nfd_directory_spellings_match_git_ls_files() {
    rt::testing::check(|| {
        if !cfg!(target_os = "macos") {
            return Ok(());
        }
        {
            let _layer_72 = rt::sys::SystemFs::provide();
            let _layer_73 = rt::sys::SystemProcess::provide();
            let _layer_74 = rt::sys::SystemEnv::provide();
            let _layer_75 = rt::sys::SystemStdio::provide();

            let td: TempDir = rt::TempDir::with_prefix("gi-apfs")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let repo: Str = rt::TempDir::path(td);
            let _ = git_ok(&repo, &vec![Str::lit("init"), Str::lit("-q")])?;
            // 1. Mixed-case directory opened in lowercase (`Folder` -> `folder`).
            write_file_in(&repo, "Folder/leaf.txt", "case")?;
            // 2. NFC directory on disk (`Café`) opened in NFD (`Cafe\u0301`).
            write_file_in(&repo, "Caf\u{e9}/leaf.txt", "nfc")?;
            // 3. Physically NFD directory on disk (`Re\u0301sume\u0301`), which macOS Git's default
            //    `core.precomposeUnicode = true` records as NFC (`Résumé`) in `.git/index`.
            write_file_in(&repo, "Re\u{301}sume\u{301}/leaf.txt", "nfd")?;
            commit_all(&repo, "seed")?;
            let lower_dir: Str = rt::path::join(&repo, "folder");
            assert_eq!(
                &*joined(&tracked_under(&lower_dir, Options::all())?),
                &*git_ok(&lower_dir, &vec![Str::lit("ls-files")])?.stdout
            );
            assert_eq!(
                &*joined(&tracked_under(&lower_dir, Options::all())?),
                "leaf.txt\n"
            );
            let nfd_of_nfc: Str = rt::path::join(&repo, "Cafe\u{301}");
            assert_eq!(
                &*joined(&tracked_under(&nfd_of_nfc, Options::all())?),
                &*git_ok(&nfd_of_nfc, &vec![Str::lit("ls-files")])?.stdout
            );
            assert_eq!(
                &*joined(&tracked_under(&nfd_of_nfc, Options::all())?),
                "leaf.txt\n"
            );
            let nfd_on_disk: Str = rt::path::join(&repo, "Re\u{301}sume\u{301}");
            assert_eq!(
                &*joined(&tracked_under(&nfd_on_disk, Options::all())?),
                &*git_ok(&nfd_on_disk, &vec![Str::lit("ls-files")])?.stdout
            );
            assert_eq!(
                &*joined(&tracked_under(&nfd_on_disk, Options::all())?),
                "leaf.txt\n"
            );
            let nfc_of_nfd: Str = rt::path::join(&repo, "R\u{e9}sum\u{e9}");
            assert_eq!(
                &*joined(&tracked_under(&nfc_of_nfd, Options::all())?),
                &*git_ok(&nfc_of_nfd, &vec![Str::lit("ls-files")])?.stdout
            );
            assert_eq!(
                &*joined(&tracked_under(&nfc_of_nfd, Options::all())?),
                "leaf.txt\n"
            );
            // 4. Repository with `core.precomposeUnicode = false` (NFD stored in index), queried in NFC.
            let td2: TempDir = rt::TempDir::with_prefix("gi-apfs-nopre")?;
            let mut td2_scope = Scoped::new(td2, rt::TempDir::close_quiet);
            let td2 = &mut *td2_scope;
            let repo2: Str = rt::TempDir::path(td2);
            let _ = git_ok(&repo2, &vec![Str::lit("init"), Str::lit("-q")])?;
            let _ = git_ok(
                &repo2,
                &vec![
                    Str::lit("config"),
                    Str::lit("core.precomposeUnicode"),
                    Str::lit("false"),
                ],
            )?;
            write_file_in(&repo2, "Re\u{301}sume\u{301}/leaf.txt", "nfd-raw")?;
            commit_all(&repo2, "seed")?;
            let nfc_query2: Str = rt::path::join(&repo2, "R\u{e9}sum\u{e9}");
            assert_eq!(
                &*joined(&tracked_under(&nfc_query2, Options::all())?),
                &*git_ok(&nfc_query2, &vec![Str::lit("ls-files")])?.stdout
            );
            assert_eq!(
                &*joined(&tracked_under(&nfc_query2, Options::all())?),
                "leaf.txt\n"
            );
            Ok(())
        }
    });
}

/// One v4 record carrying an extended 16-bit flags word.
pub(crate) fn record_v4_ext(strip: u64, suffix: &str, flags: u16, extended: u16) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    push_stat_words(&mut out, 1, 0x81A4, 1);
    out.push((flags >> 8) as u8);
    out.push((flags & 0xFF) as u8);
    out.push((extended >> 8) as u8);
    out.push((extended & 0xFF) as u8);
    push_varint(&mut out, strip);
    out.extend_from_slice(&suffix.as_bytes().to_vec());
    out.push(0);
    out
}

/// One v2/v3 SHA-256 record with optional extended flags.
pub(crate) fn record_sha256_ext(
    path: &str,
    flags: u16,
    extended: u16,
    has_extended: bool,
) -> Vec<u8> {
    let path_bytes: Vec<u8> = path.as_bytes().to_vec();
    record_oid_bytes(
        &path_bytes,
        crate::git::ObjectFormat::Sha256.checksum(),
        1,
        0x81A4,
        1,
        flags,
        extended,
        has_extended,
    )
}

/// Whether opening `start` fails with `Error.BadGitFile` rather than succeeding (e.g. `Index.empty`)
/// or leaking another error.
pub(crate) fn open_is_bad_gitfile(start: &str) -> bool {
    match 'try_76: {
        let _ = match open_with(start, Options::all()) {
            Ok(v) => v,
            Err(e) => break 'try_76 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(Error::BadGitFile)) => true,
        Err(rt::OneOf2::A(Error::NotARepo)) => false,
        Err(rt::OneOf2::A(Error::TooShort(..))) => false,
        Err(rt::OneOf2::A(Error::BadMagic)) => false,
        Err(rt::OneOf2::A(Error::UnsupportedVersion(..))) => false,
        Err(rt::OneOf2::A(Error::Truncated(..))) => false,
        Err(rt::OneOf2::A(Error::BadEntry(..))) => false,
        Err(rt::OneOf2::A(Error::BadPath(..))) => false,
        Err(rt::OneOf2::A(Error::BadExtension(..))) => false,
        Err(rt::OneOf2::A(Error::BadChecksum(..))) => false,
        Err(rt::OneOf2::A(Error::UnsupportedExtension(..))) => false,
        Err(rt::OneOf2::B(IoError { .. })) => false,
    }
}

#[test]
fn sha_256_checksum_and_extension_refusals_surface_under_auto_and_verify_checksum_before_extensions()
 {
    rt::testing::check(|| {
        // Valid SHA-256 indexes (1 entry and 0 entries) with a mandatory `link` extension surface
        // `UnsupportedExtension` instead of a bogus SHA-1 layout error.
        let mut s256_link: Vec<u8> = index_header(1, 2);
        s256_link.extend_from_slice(&record_sha256(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
        ));
        s256_link.extend_from_slice(&extension("link", b""));
        push_checksum(&mut s256_link, 32);
        assert!(parse_err(&s256_link) == Some(Error::UnsupportedExtension(signature("link"))));
        let mut s256_empty_link: Vec<u8> = index_header(0, 2);
        s256_empty_link.extend_from_slice(&extension("sdir", b""));
        push_checksum(&mut s256_empty_link, 32);
        assert!(
            parse_err(&s256_empty_link) == Some(Error::UnsupportedExtension(signature("sdir")))
        );
        // Flipping the checksum of a mandatory-extension index reports `BadChecksum` before
        // `UnsupportedExtension` in both SHA-1 and SHA-256 (Auto and forced).
        let mut s1_link_bad: Vec<u8> = index_header(1, 2);
        s1_link_bad.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        s1_link_bad.extend_from_slice(&extension("link", b""));
        push_checksum(&mut s1_link_bad, 20);
        let s1_last: u64 = s1_link_bad.len() as u64 - 1;
        s1_link_bad[s1_last as usize] = s1_link_bad[s1_last as usize] ^ 1;
        assert!(parse_err(&s1_link_bad) == Some(Error::BadChecksum(s1_last)));
        let mut s256_link_bad: Vec<u8> = rt::clone_vec(&s256_link);
        let s256_last: u64 = s256_link_bad.len() as u64 - 1;
        s256_link_bad[s256_last as usize] = s256_link_bad[s256_last as usize] ^ 1;
        assert!(parse_err(&s256_link_bad) == Some(Error::BadChecksum(s256_last)));
        assert!(
            parse_err_sized(&s256_link_bad, crate::git::ObjectFormat::Sha256)
                == Some(Error::BadChecksum(s256_last))
        );
        // SHA-256 checksum mismatch (1 entry and 0 entries, checksum flip and payload flip) under Auto.
        let mut s256_bad: Vec<u8> = index_header(1, 2);
        s256_bad.extend_from_slice(&record_sha256(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
        ));
        push_checksum(&mut s256_bad, 32);
        let bad_at: u64 = s256_bad.len() as u64 - 1;
        s256_bad[bad_at as usize] = s256_bad[bad_at as usize] ^ 1;
        assert!(parse_err(&s256_bad) == Some(Error::BadChecksum(bad_at)));
        let mut s256_body: Vec<u8> = index_header(1, 2);
        s256_body.extend_from_slice(&record_sha256(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
        ));
        push_checksum(&mut s256_body, 32);
        // Truncated checksum (31 bytes instead of 32) is refused.
        assert!(matches!(
            parse_err(&(&s256_body)[..s256_body.len() - 1]),
            Some(_)
        ));
        s256_body[12] = s256_body[12] ^ 1;
        assert!(matches!(
            parse_err(&s256_body),
            Some(Error::BadChecksum(..))
        ));
        let mut s256_empty_bad: Vec<u8> = index_header(0, 2);
        push_checksum(&mut s256_empty_bad, 32);
        let empty_last: u64 = s256_empty_bad.len() as u64 - 1;
        s256_empty_bad[empty_last as usize] = s256_empty_bad[empty_last as usize] ^ 1;
        assert!(parse_err(&s256_empty_bad) == Some(Error::BadChecksum(empty_last)));
        // A 1-entry SHA-256 index with an overrun extension surfaces `BadExtension`.
        let mut s256_overrun: Vec<u8> = index_header(1, 2);
        s256_overrun.extend_from_slice(&record_sha256(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
        ));
        s256_overrun.extend_from_slice(b"TREE");
        push_be32(&mut s256_overrun, 1000);
        push_checksum(&mut s256_overrun, 32);
        assert!(parse_err(&s256_overrun) == Some(Error::BadExtension(12 + 80)));
        // A 44-byte 0-entry SHA-1 index with a malformed 12-byte extension and valid SHA-1 checksum
        // keeps `BadExtension` instead of being misreported as a SHA-256 `BadChecksum`.
        let mut s1_empty_bad_ext: Vec<u8> = index_header(0, 2);
        s1_empty_bad_ext.extend_from_slice(b"TREE");
        push_be32(&mut s1_empty_bad_ext, 1000);
        s1_empty_bad_ext.extend_from_slice(b"ABCD");
        push_checksum(&mut s1_empty_bad_ext, 20);
        assert!(parse_err(&s1_empty_bad_ext) == Some(Error::BadExtension(12)));
        // Multiple optional uppercase extensions remain accepted in both layouts.
        let mut s256_opt: Vec<u8> = index_header(1, 2);
        s256_opt.extend_from_slice(&record_sha256(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
        ));
        s256_opt.extend_from_slice(&extension("TREE", b""));
        s256_opt.extend_from_slice(&extension("REUC", b""));
        s256_opt.extend_from_slice(&extension("EOIE", b""));
        push_checksum(&mut s256_opt, 32);
        assert!(matches!(
            parse(&s256_opt)?.object,
            crate::git::ObjectFormat::Sha256
        ));
        Ok(())
    });
}

#[test]
fn reserved_extended_flag_bits_are_refused_while_valid_v3_and_v4_flags_are_accepted() {
    rt::testing::check(|| {
        for &bad_ext in [
            0x8000u16,
            0x1000u16,
            0x0001u16,
            0x9FFFu16,
            EXT_SKIP_WORKTREE | 0x0001,
            EXT_INTENT_TO_ADD | 0x8000,
        ]
        .iter()
        {
            let mut v3: Vec<u8> = index_header(1, 3);
            v3.extend_from_slice(&record(
                "a.txt",
                1,
                0x81A4,
                1,
                flags_for(5, 0, true),
                bad_ext,
                true,
            ));
            push_checksum(&mut v3, 20);
            assert!(parse_err(&v3) == Some(Error::BadEntry(12)));
            let mut v4: Vec<u8> = index_header(1, 4);
            v4.extend_from_slice(&record_v4_ext(0, "a.txt", flags_for(5, 0, true), bad_ext));
            push_checksum(&mut v4, 20);
            assert!(parse_err(&v4) == Some(Error::BadEntry(12)));
        }
        // A SHA-256 v3 index with a reserved extended bit and valid checksum surfaces `BadEntry` under Auto.
        let mut s256_v3: Vec<u8> = index_header(1, 3);
        s256_v3.extend_from_slice(&record_sha256_ext(
            "a.txt",
            flags_for(5, 0, true),
            0x0001,
            true,
        ));
        push_checksum(&mut s256_v3, 32);
        assert!(parse_err(&s256_v3) == Some(Error::BadEntry(12)));
        for &good_ext in [
            0u16,
            EXT_INTENT_TO_ADD,
            EXT_SKIP_WORKTREE,
            EXT_INTENT_TO_ADD | EXT_SKIP_WORKTREE,
        ]
        .iter()
        {
            let mut v3: Vec<u8> = index_header(1, 3);
            v3.extend_from_slice(&record(
                "a.txt",
                1,
                0x81A4,
                1,
                flags_for(5, 0, true),
                good_ext,
                true,
            ));
            push_checksum(&mut v3, 20);
            assert_eq!(entry_at(&parse(&v3)?, 0).extended, good_ext);
            let mut v4: Vec<u8> = index_header(1, 4);
            v4.extend_from_slice(&record_v4_ext(0, "a.txt", flags_for(5, 0, true), good_ext));
            push_checksum(&mut v4, 20);
            assert_eq!(entry_at(&parse(&v4)?, 0).extended, good_ext);
        }
        Ok(())
    });
}

#[test]
fn path_slab_rejects_reconstructed_bytes_beyond_256_mib() {
    rt::testing::check(|| {
        check_path(MAX_PATH_SLAB_BYTES - 1, 1, flags_for(1, 0, false), 77)?;
        let over: Option<Error> = match 'try_79: {
            match check_path(MAX_PATH_SLAB_BYTES - 1, 2, flags_for(2, 0, false), 88) {
                Ok(v) => v,
                Err(e) => break 'try_79 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e),
        };
        assert!(over == Some(Error::BadPath(88)));
        let past: Option<Error> = match 'try_80: {
            match check_path(MAX_PATH_SLAB_BYTES + 1, 0, flags_for(0, 0, false), 99) {
                Ok(v) => v,
                Err(e) => break 'try_80 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e),
        };
        assert!(past == Some(Error::BadPath(99)));
        Ok(())
    });
}

#[test]
fn saturated_0xfff_name_length_hint_rejects_short_paths_and_accepts_4095_and_4096_bytes() {
    rt::testing::check(|| {
        let p_4094: Str = rt::text::repeat("a", 4094);
        let p_4095: Str = rt::text::repeat("a", 4095);
        let p_4096: Str = rt::text::repeat("a", 4096);
        for short_p in [Str::lit("a.txt"), p_4094.clone()].iter() {
            let mut v2: Vec<u8> = index_header(1, 2);
            v2.extend_from_slice(&record(short_p, 1, 0x81A4, 1, FLAG_NAME_MASK, 0, false));
            push_checksum(&mut v2, 20);
            assert!(parse_err(&v2) == Some(Error::BadPath(12)));
            let mut v3: Vec<u8> = index_header(1, 3);
            v3.extend_from_slice(&record(
                short_p,
                1,
                0x81A4,
                1,
                FLAG_NAME_MASK | FLAG_EXTENDED,
                0,
                true,
            ));
            push_checksum(&mut v3, 20);
            assert!(parse_err(&v3) == Some(Error::BadPath(12)));
            let mut v4: Vec<u8> = index_header(1, 4);
            v4.extend_from_slice(&record_v4(0, short_p, 1, 0x81A4, 1, FLAG_NAME_MASK));
            push_checksum(&mut v4, 20);
            assert!(parse_err(&v4) == Some(Error::BadPath(12)));
        }
        let mut s256_short: Vec<u8> = index_header(1, 2);
        s256_short.extend_from_slice(&record_sha256("a.txt", 1, 0x81A4, 1, FLAG_NAME_MASK));
        push_checksum(&mut s256_short, 32);
        assert!(parse_err(&s256_short) == Some(Error::BadPath(12)));
        // Non-saturated hint for a 4095-byte path is refused.
        let mut under_hint: Vec<u8> = index_header(1, 2);
        under_hint.extend_from_slice(&record(&p_4095.clone(), 1, 0x81A4, 1, 4094, 0, false));
        push_checksum(&mut under_hint, 20);
        assert!(parse_err(&under_hint) == Some(Error::BadPath(12)));
        // Exact 4095 (NAME_SATURATED) and 4096 (MAX_PATH) are accepted with 0xFFF in v2 and v4.
        for long_p in [p_4095, p_4096].iter() {
            let mut v2: Vec<u8> = index_header(1, 2);
            v2.extend_from_slice(&record(long_p, 1, 0x81A4, 1, FLAG_NAME_MASK, 0, false));
            push_checksum(&mut v2, 20);
            let ix_v2: Index = parse(&v2)?;
            assert_eq!(
                &*path_text(&ix_v2, entry_at(&ix_v2, 0))?,
                AsRef::<str>::as_ref(&long_p)
            );
            let mut v4: Vec<u8> = index_header(1, 4);
            v4.extend_from_slice(&record_v4(0, long_p, 1, 0x81A4, 1, FLAG_NAME_MASK));
            push_checksum(&mut v4, 20);
            let ix_v4: Index = parse(&v4)?;
            assert_eq!(
                &*path_text(&ix_v4, entry_at(&ix_v4, 0))?,
                AsRef::<str>::as_ref(&long_p)
            );
        }
        Ok(())
    });
}

#[test]
fn a_git_file_validates_its_target_as_a_directory_handles_crlf_spaces_and_rejects_bad_pointers() {
    rt::testing::check(|| {
        {
            let _layer_85 = rt::sys::SystemFs::provide();
            let _layer_86 = rt::sys::SystemProcess::provide();
            let _layer_87 = rt::sys::SystemEnv::provide();
            let _layer_88 = rt::sys::SystemStdio::provide();

            let td: TempDir = rt::TempDir::with_prefix("gi-gitfile")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let base: Str = rt::TempDir::path(td);
            let repo: Str = rt::path::join(&base.clone(), "repo");
            let meta: Str = rt::path::join(&base.clone(), "meta");
            let plain: Str = rt::path::join(&base.clone(), "plain-file");
            let dot_git: Str = rt::path::join(&repo.clone(), ".git");
            rt::sys::fs::make_dir_all(&repo.clone())?;
            rt::sys::fs::make_dir_all(&meta.clone())?;
            rt::sys::fs::write(&plain.clone(), &"gitdir: ../meta\n".as_bytes().to_vec())?;
            let real_meta: Str = rt::sys::fs::resolve(&meta.clone())?;
            // Valid relative and absolute targets with LF, CRLF, CR, no newline, and double LF.
            for valid in [
                Str::lit("gitdir: ../meta\n"),
                Str::lit("gitdir: ../meta\r\n"),
                Str::lit("gitdir: ../meta\r"),
                Str::lit("gitdir: ../meta"),
                Str::lit("gitdir: ../meta\n\n"),
                rt::text(&[&"gitdir: ", &meta, &"\n"]),
                rt::text(&[&"gitdir: ", &meta, &"\r\n"]),
            ]
            .iter()
            {
                rt::sys::fs::write(&dot_git, &valid.as_bytes().to_vec())?;
                let found: crate::git::Repo = resolve(&repo)?;
                assert_eq!(&*found.git_dir, &*real_meta);
                assert!(open_with(&repo, Options::all())?.1.is_empty());
            }
            // Missing target, regular file target, and malformed/empty/multiline `gitdir:` lines fail
            // `BadGitFile` (never `Index.empty` or a leaked `IoError`).
            for bad in [
                Str::lit("gitdir: ../missing\n"),
                rt::text(&[&"gitdir: ", &plain, &"\n"]),
                Str::lit("gitdir: ../plain-file\n"),
                Str::new(),
                Str::lit("gitdir:"),
                Str::lit("gitdir:\n"),
                Str::lit("gitdir: \n"),
                Str::lit("gitdir: \r\n"),
                Str::lit("gitdir:   \n"),
                Str::lit("gitdir:../meta\n"),
                Str::lit(" gitdir: ../meta\n"),
                Str::lit("gitdir:\t../meta\n"),
                Str::lit("gitdir:  ../meta\n"),
                Str::lit("not-a-gitfile\n"),
                Str::lit("gitdir: ../meta\nextra\n"),
            ]
            .iter()
            {
                rt::sys::fs::write(&dot_git, &bad.as_bytes().to_vec())?;
                assert!(resolve_is_bad_gitfile(&repo));
                assert!(open_is_bad_gitfile(&repo));
            }
            // Embedded NUL is rejected rather than silently truncating at the NUL.
            let mut with_nul: Vec<u8> = "gitdir: ../meta".as_bytes().to_vec();
            with_nul.push(0);
            with_nul.extend_from_slice(b"extra\n");
            rt::sys::fs::write(&dot_git.clone(), &with_nul)?;
            assert!(resolve_is_bad_gitfile(&repo.clone()));
            assert!(open_is_bad_gitfile(&repo.clone()));
            // Trailing spaces are preserved when the directory actually ends in a space (POSIX),
            // and `commondir` handles CRLF while rejecting empty/NUL/multiline entries.
            {
                // On POSIX a trailing space is not stripped (unlike Win32 CreateFileW).
                rt::sys::fs::write(&dot_git, &"gitdir: ../meta \n".as_bytes().to_vec())?;
                assert!(resolve_is_bad_gitfile(&repo));
                assert!(open_is_bad_gitfile(&repo));
                let space_meta: Str = rt::path::join(&base.clone(), "space ");
                rt::sys::fs::make_dir_all(&space_meta.clone())?;
                rt::sys::fs::write(&dot_git.clone(), &"gitdir: ../space \n".as_bytes().to_vec())?;
                assert_eq!(
                    &*resolve(&repo.clone())?.git_dir,
                    &*rt::sys::fs::resolve(&space_meta.clone())?
                );
                rt::sys::fs::make_dir_all(&rt::path::join(&base.clone(), "shared "))?;
                write_file_in(&space_meta.clone(), "commondir", "../shared \r\n")?;
                let expected_cd: Str = rt::path::normalize(&rt::path::join(
                    &rt::sys::fs::resolve(&space_meta.clone())?,
                    "../shared ",
                ));
                assert_eq!(&*resolve(&repo.clone())?.common_dir, &*expected_cd);
                let mut bad_cd_nul: Vec<u8> = "../shared".as_bytes().to_vec();
                bad_cd_nul.push(0);
                bad_cd_nul.push(10);
                rt::sys::fs::write(
                    &rt::path::join(&space_meta.clone(), "commondir"),
                    &bad_cd_nul,
                )?;
                assert!(resolve_is_bad_gitfile(&repo.clone()));
                write_file_in(&space_meta.clone(), "commondir", "\r\n")?;
                assert!(resolve_is_bad_gitfile(&repo.clone()));
                write_file_in(&space_meta, "commondir", "../a\n../b\n")?;
                assert!(resolve_is_bad_gitfile(&repo.clone()));
                // `.git` file pointing through a symlink anchors relative `commondir` to the resolved
                // directory; dangling symlinks and symlink cycles fail `BadGitFile`.
                let nested: Str = rt::path::join(&base.clone(), "deep/wt");
                rt::sys::fs::make_dir_all(&nested.clone())?;
                rt::sys::fs::make_dir_all(&rt::path::join(&base.clone(), "deep/common"))?;
                write_file_in(&nested.clone(), "commondir", "../common\n")?;
                let wt_link: Str = rt::path::join(&base.clone(), "wt-link");
                assert!(make_symlink(&nested.clone(), &wt_link)?);
                rt::sys::fs::write(
                    &dot_git.clone(),
                    &"gitdir: ../wt-link\n".as_bytes().to_vec(),
                )?;
                let sym_repo: crate::git::Repo = resolve(&repo.clone())?;
                let real_nested: Str = rt::sys::fs::resolve(&nested)?;
                assert_eq!(&*sym_repo.git_dir, &*real_nested);
                assert_eq!(
                    &*sym_repo.common_dir,
                    &*rt::path::normalize(&rt::path::join(&real_nested, "../common"))
                );
                let dangling: Str = rt::path::join(&base.clone(), "dangling");
                assert!(make_symlink("no-such-dir", &dangling)?);
                rt::sys::fs::write(
                    &dot_git.clone(),
                    &"gitdir: ../dangling\n".as_bytes().to_vec(),
                )?;
                assert!(resolve_is_bad_gitfile(&repo.clone()));
                let lead_meta: Str = rt::path::join(&base.clone(), " lead");
                rt::sys::fs::make_dir_all(&lead_meta.clone())?;
                rt::sys::fs::write(&dot_git.clone(), &"gitdir: ../ lead\n".as_bytes().to_vec())?;
                assert_eq!(
                    &*resolve(&repo.clone())?.git_dir,
                    &*rt::sys::fs::resolve(&lead_meta)?
                );
                // Symlink ahead of `..` is expanded before folding `..` (not collapsed lexically).
                let deep_common: Str = rt::path::join(&base.clone(), "deep/common");
                rt::sys::fs::make_dir_all(&deep_common.clone())?;
                rt::sys::fs::write(
                    &dot_git.clone(),
                    &"gitdir: ../wt-link/../common\n".as_bytes().to_vec(),
                )?;
                assert_eq!(
                    &*resolve(&repo.clone())?.git_dir,
                    &*rt::sys::fs::resolve(&deep_common)?
                );
                // Missing or non-directory segments ahead of `..` must fail (including inside a
                // symlink target) instead of being folded away by `Fs.resolve`.
                let dangling_dotdot: Str = rt::path::join(&base.clone(), "alias");
                assert!(make_symlink("missing/../meta", &dangling_dotdot)?);
                rt::sys::fs::write(&dot_git, &"gitdir: ../alias\n".as_bytes().to_vec())?;
                assert!(resolve_is_bad_gitfile(&repo));
                assert!(open_is_bad_gitfile(&repo));
                rt::sys::fs::write(
                    &dot_git,
                    &"gitdir: ../missing/../meta\n".as_bytes().to_vec(),
                )?;
                assert!(resolve_is_bad_gitfile(&repo));
                assert!(open_is_bad_gitfile(&repo));
                rt::sys::fs::write(
                    &dot_git,
                    &"gitdir: ../plain-file/../meta\n".as_bytes().to_vec(),
                )?;
                assert!(resolve_is_bad_gitfile(&repo));
                let cyc: Str = rt::path::join(&base, "loop");
                assert!(make_symlink("loop", &cyc)?);
                rt::sys::fs::write(&dot_git, &"gitdir: ../loop\n".as_bytes().to_vec())?;
                assert!(resolve_is_bad_gitfile(&repo));
                Ok(())
            }
        }
    });
}

#[test]
fn resolve_works_on_virtual_memfs_without_bypassing_to_host_paths() {
    rt::testing::check(|| {
        let _layer_89 = rt::sys::MemFs::provide();

        {
            rt::sys::fs::make_dir_all("/tmp/.git")?;
            let found: crate::git::Repo = resolve("/tmp")?;
            assert_eq!(&*found.root, "/tmp");
            assert_eq!(&*found.git_dir, "/tmp/.git");
            rt::sys::fs::make_dir_all("/mem-meta")?;
            rt::sys::fs::make_dir_all("/mem-wt")?;
            rt::sys::fs::write("/mem-file", &"not a dir".as_bytes().to_vec())?;
            rt::sys::fs::write("/mem-wt/.git", &"gitdir: ../mem-meta\n".as_bytes().to_vec())?;
            assert_eq!(&*resolve("/mem-wt")?.git_dir, "/mem-meta");
            rt::sys::fs::write("/mem-wt/.git", &"gitdir: ../absent\n".as_bytes().to_vec())?;
            assert!(resolve_is_bad_gitfile("/mem-wt"));
            assert!(open_is_bad_gitfile("/mem-wt"));
            rt::sys::fs::write("/mem-wt/.git", &"gitdir: ../mem-file\n".as_bytes().to_vec())?;
            assert!(resolve_is_bad_gitfile("/mem-wt"));
            assert!(open_is_bad_gitfile("/mem-wt"));
            Ok(())
        }
    });
}

/// Creates a FIFO at `path` with the host's `mkfifo` (POSIX only).
pub(crate) fn make_fifo(path: &str) -> Result<bool, IoError> {
    let mut cmd: Command = rt::sys::command("mkfifo");
    rt::sys::arg(&mut cmd, path);
    let out: Output = rt::sys::process::run_status(&cmd)?;
    Ok(exit_code(out.status) == Some(0))
}

/// Runs `chmod <mode> <path>` on POSIX, answering whether it succeeded.
pub(crate) fn run_chmod(mode: &str, path: &str) -> Result<bool, IoError> {
    let mut cmd: Command = rt::sys::command("chmod");
    rt::sys::arg(&mut cmd, mode);
    rt::sys::arg(&mut cmd, path);
    let out: Output = rt::sys::process::run_status(&cmd)?;
    Ok(exit_code(out.status) == Some(0))
}

/// Whether the current POSIX process runs as root (uid 0), where `chmod 000` still permits `stat`.
pub(crate) fn is_root_user() -> Result<bool, IoError> {
    let mut cmd: Command = rt::sys::command("id");
    rt::sys::arg(&mut cmd, "-u");
    let out: Output = rt::sys::process::run_status(&cmd)?;
    Ok(exit_code(out.status) == Some(0) && out.stdout.trim_ascii() == "0")
}

/// Returns the `IoKind` produced by `read_with(git_dir, opts)`, or `None` if it succeeded or failed
/// with a `gitindex.Error`.
pub(crate) fn read_io_kind(git_dir: &str, opts: Options) -> Option<IoKind> {
    match 'try_90: {
        let _ = match read_with(git_dir, opts) {
            Ok(v) => v,
            Err(e) => break 'try_90 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::B(IoError { kind, .. })) => Some(kind),
        Err(rt::OneOf2::A(Error::NotARepo)) => None,
        Err(rt::OneOf2::A(Error::TooShort(..))) => None,
        Err(rt::OneOf2::A(Error::BadMagic)) => None,
        Err(rt::OneOf2::A(Error::UnsupportedVersion(..))) => None,
        Err(rt::OneOf2::A(Error::Truncated(..))) => None,
        Err(rt::OneOf2::A(Error::BadEntry(..))) => None,
        Err(rt::OneOf2::A(Error::BadPath(..))) => None,
        Err(rt::OneOf2::A(Error::BadExtension(..))) => None,
        Err(rt::OneOf2::A(Error::BadChecksum(..))) => None,
        Err(rt::OneOf2::A(Error::UnsupportedExtension(..))) => None,
        Err(rt::OneOf2::A(Error::BadGitFile)) => None,
    }
}

/// Returns the `IoKind` produced by `resolve(start)`, or `None` if it succeeded or failed with a
/// `gitindex.Error`.
pub(crate) fn resolve_io_kind(start: &str) -> Option<IoKind> {
    match 'try_91: {
        let _ = match resolve(start) {
            Ok(v) => v,
            Err(e) => break 'try_91 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::B(IoError { kind, .. })) => Some(kind),
        Err(rt::OneOf2::A(Error::NotARepo)) => None,
        Err(rt::OneOf2::A(Error::TooShort(..))) => None,
        Err(rt::OneOf2::A(Error::BadMagic)) => None,
        Err(rt::OneOf2::A(Error::UnsupportedVersion(..))) => None,
        Err(rt::OneOf2::A(Error::Truncated(..))) => None,
        Err(rt::OneOf2::A(Error::BadEntry(..))) => None,
        Err(rt::OneOf2::A(Error::BadPath(..))) => None,
        Err(rt::OneOf2::A(Error::BadExtension(..))) => None,
        Err(rt::OneOf2::A(Error::BadChecksum(..))) => None,
        Err(rt::OneOf2::A(Error::UnsupportedExtension(..))) => None,
        Err(rt::OneOf2::A(Error::BadGitFile)) => None,
    }
}

#[test]
fn posix_prefix_preserves_literal_backslashes_and_windows_joins_drive_root_and_verbatim_paths() {
    rt::testing::check(|| {
        let posix: PathFlavor = PathFlavor::Posix;
        let win: PathFlavor = PathFlavor::Windows;
        let posix_pref: Str = prefix_below_in(posix, "/repo", "/repo/a\\b");
        assert_eq!(&*posix_pref, "a\\b/");
        let mut buf: Vec<u8> = index_header(1, 2);
        buf.extend_from_slice(&record(
            "a/b/file.txt",
            1,
            0x81A4,
            1,
            flags_for(12, 0, false),
            0,
            false,
        ));
        push_checksum(&mut buf, 20);
        let ix: Index = parse(&buf)?;
        assert_eq!(ix.list(&posix_pref, Options::all()).len() as u64, 0);
        assert_eq!(
            ix.list(
                &prefix_below_in(posix, "/repo", "/repo/a/b"),
                Options::all()
            )
            .len() as u64,
            1
        );
        assert_eq!(&*prefix_below_in(win, "C:\\repo", "C:\\repo\\a\\b"), "a/b/");
        assert_eq!(
            &*prefix_below_in(win, "C:\\repo", "C:\\repo\\a\\b\\c"),
            "a/b/c/"
        );
        assert_eq!(&*join_anchored_in(win, "C:\\", ".git"), "C:\\.git");
        assert_eq!(&*join_anchored_in(win, "C:\\", "index"), "C:\\index");
        assert_eq!(
            &*join_anchored_in(win, "\\\\?\\C:\\", ".git"),
            "\\\\?\\C:\\.git"
        );
        assert_eq!(
            &*join_anchored_in(win, "\\\\?\\C:\\repo", ".git"),
            "\\\\?\\C:\\repo\\.git"
        );
        assert_eq!(
            &*join_anchored_in(win, "\\\\?\\C:\\repo\\.git", "commondir"),
            "\\\\?\\C:\\repo\\.git\\commondir"
        );
        Ok(())
    });
}

#[test]
fn filtered_out_v2_and_v4_entries_do_not_leak_into_paths_and_v4_keeps_prefix_reconstruction() {
    rt::testing::check(|| {
        let mut v4: Vec<u8> = index_header(3, 4);
        // Entry 0 (stage 1, dropped): "dir/hidden-stage1.txt" (21 bytes).
        v4.extend_from_slice(&record_v4(
            0,
            "dir/hidden-stage1.txt",
            1,
            0x81A4,
            1,
            flags_for(21, 1, false),
        ));
        // Entry 1 (stage 0, kept): strips 17 bytes -> "dir/", appends "visible.txt" -> "dir/visible.txt" (15 bytes).
        v4.extend_from_slice(&record_v4(
            17,
            "visible.txt",
            2,
            0x81A4,
            2,
            flags_for(15, 0, false),
        ));
        // Entry 2 (intent-to-add, dropped): strips 11 bytes -> "dir/", appends "ita.txt" -> "dir/ita.txt" (11 bytes).
        v4.extend_from_slice(&record_v4_ext(
            11,
            "ita.txt",
            flags_for(11, 0, true),
            EXT_INTENT_TO_ADD,
        ));
        push_checksum(&mut v4, 20);
        let ix4: Index = parse_with(
            &v4,
            Options {
                stages: StagePolicy::Stage0,
                include_intent_to_add: false,
                include_skip_worktree: true,
                object: crate::git::ObjectFormat::Auto,
                include_oids: false,
            },
        )?;
        assert_eq!(ix4.declared, 3);
        assert_eq!(ix4.len(), 1);
        assert_eq!(&*path_text(&ix4, entry_at(&ix4, 0))?, "dir/visible.txt");
        assert_eq!(ix4.paths.len() as u64, 15);
        let mut v2: Vec<u8> = index_header(2, 2);
        v2.extend_from_slice(&record(
            "dropped-conflict.txt",
            1,
            0x81A4,
            1,
            flags_for(20, 2, false),
            0,
            false,
        ));
        v2.extend_from_slice(&record(
            "kept.txt",
            2,
            0x81A4,
            2,
            flags_for(8, 0, false),
            0,
            false,
        ));
        push_checksum(&mut v2, 20);
        let ix2: Index = parse_with(&v2, Options::default())?;
        assert_eq!(ix2.declared, 2);
        assert_eq!(ix2.len(), 1);
        assert_eq!(&*path_text(&ix2, entry_at(&ix2, 0))?, "kept.txt");
        assert_eq!(ix2.paths.len() as u64, 8);
        // Zero-entry index with an optional extension stores no path bytes.
        let mut empty_ext: Vec<u8> = index_header(0, 2);
        empty_ext.extend_from_slice(&extension("TREE", b"0123456789abcdef"));
        push_checksum(&mut empty_ext, 20);
        let ix0: Index = parse(&empty_ext)?;
        assert!(ix0.is_empty());
        assert_eq!(ix0.paths.len() as u64, 0);
        Ok(())
    });
}

#[test]
fn bounded_reads_reject_writerless_fifos_and_oversized_index_or_pointer_files_without_hanging() {
    rt::testing::check(|| {
        if !(cfg!(target_os = "linux") || cfg!(target_os = "macos")) {
            return Ok(());
        }
        {
            let _layer_93 = rt::sys::SystemFs::provide();
            let _layer_94 = rt::sys::SystemProcess::provide();
            let _layer_95 = rt::sys::SystemEnv::provide();
            let _layer_96 = rt::sys::SystemStdio::provide();

            let td: TempDir = rt::TempDir::with_prefix("gi-bound")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let base: Str = rt::TempDir::path(td);
            // 1. Writerless FIFO at `.git`, direct `read_gitfile` (TOCTOU swap), `commondir`, and `index`.
            let r_fifo: Str = rt::path::join(&base.clone(), "r-fifo");
            rt::sys::fs::make_dir_all(&r_fifo.clone())?;
            let dot_fifo: Str = rt::path::join(&r_fifo.clone(), ".git");
            assert!(make_fifo(&dot_fifo.clone())?);
            assert!(resolve_is_bad_gitfile(&r_fifo.clone()));
            let direct_bad: bool = match 'try_92: {
                let _ = match read_gitfile(&r_fifo.clone(), &dot_fifo.clone()) {
                    Ok(v) => v,
                    Err(e) => break 'try_92 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::A(Error::BadGitFile)) => true,
                Err(e) => return Err(e.into()),
            };
            assert!(direct_bad);
            let r_dir: Str = rt::path::join(&base.clone(), "r-dir");
            let r_git: Str = rt::path::join(&r_dir.clone(), ".git");
            rt::sys::fs::make_dir_all(&r_git.clone())?;
            // Missing index returns empty and preserves forced SHA-256 object format.
            let empty_s1: Index = read_with(&r_git.clone(), Options::default())?;
            assert!(
                empty_s1.is_empty() && matches!(empty_s1.object, crate::git::ObjectFormat::Sha1)
            );
            let empty_s256: Index = read_with(
                &r_git.clone(),
                Options {
                    object: crate::git::ObjectFormat::Sha256,
                    stages: StagePolicy::Stage0,
                    include_intent_to_add: true,
                    include_skip_worktree: true,
                    include_oids: false,
                },
            )?;
            assert!(
                empty_s256.is_empty()
                    && matches!(empty_s256.object, crate::git::ObjectFormat::Sha256)
            );
            let idx_path: Str = rt::path::join(&r_git.clone(), "index");
            assert!(make_fifo(&idx_path.clone())?);
            assert!(matches!(
                read_io_kind(&r_git.clone(), Options::default()),
                Some(IoKind::Invalid)
            ));
            rt::sys::fs::remove(&idx_path.clone())?;
            let cd_path: Str = rt::path::join(&r_git.clone(), "commondir");
            assert!(make_fifo(&cd_path.clone())?);
            assert!(resolve_is_bad_gitfile(&r_dir.clone()));
            rt::sys::fs::remove(&cd_path.clone())?;
            // 2. Exact 64 KiB valid pointers succeed; 64 KiB + 1 fails `BadGitFile` (and sparse `index` fails `Invalid`).
            let r_big: Str = rt::path::join(&base.clone(), "r-big");
            let big_dot_git: Str = rt::path::join(&r_big.clone(), ".git");
            let shared: Str = rt::path::join(&base.clone(), "shared");
            rt::sys::fs::make_dir_all(&r_big.clone())?;
            rt::sys::fs::make_dir_all(&shared.clone())?;
            let real_r_git: Str = rt::sys::fs::resolve(&r_git.clone())?;
            let real_shared: Str = rt::sys::fs::resolve(&shared)?;
            let ok_gitfile_prefix: Str = Str::lit("gitdir: ../r-dir/.git");
            let pad_gitfile: u64 = MAX_POINTER_BYTES - ok_gitfile_prefix.len() as u64;
            let ok_gitfile: Str = rt::str_concat(
                &ok_gitfile_prefix.clone(),
                &rt::text::repeat("\n", pad_gitfile),
            );
            rt::sys::fs::write(&big_dot_git.clone(), &ok_gitfile.as_bytes().to_vec())?;
            assert_eq!(&*resolve(&r_big.clone())?.git_dir, &*real_r_git);
            let over_gitfile: Str =
                rt::str_concat(&ok_gitfile_prefix, &rt::text::repeat("\n", pad_gitfile + 1));
            rt::sys::fs::write(&big_dot_git, &over_gitfile.as_bytes().to_vec())?;
            assert!(resolve_is_bad_gitfile(&r_big));
            let ok_cd_prefix: Str = Str::lit("../../shared");
            let pad_cd: u64 = MAX_POINTER_BYTES - ok_cd_prefix.len() as u64;
            let ok_cd: Str = rt::str_concat(&ok_cd_prefix.clone(), &rt::text::repeat("\n", pad_cd));
            rt::sys::fs::write(&cd_path.clone(), &ok_cd.as_bytes().to_vec())?;
            assert_eq!(&*resolve(&r_dir.clone())?.common_dir, &*real_shared);
            let over_cd: Str = rt::str_concat(&ok_cd_prefix, &rt::text::repeat("\n", pad_cd + 1));
            rt::sys::fs::write(&cd_path.clone(), &over_cd.as_bytes().to_vec())?;
            assert!(resolve_is_bad_gitfile(&r_dir.clone()));
            rt::sys::fs::remove(&cd_path.clone())?;
            {
                let fd: Fd = rt::sys::fs::open(&idx_path.clone(), OpenHow::ReadWriteCreate)?;
                let _fd_guard = Scoped::new(fd, rt::sys::fs::close_quiet);
                rt::sys::fs::truncate(fd, MAX_INDEX_BYTES + 1)?;
            }
            assert!(matches!(
                read_io_kind(&r_git.clone(), Options::default()),
                Some(IoKind::Invalid)
            ));
            rt::sys::fs::remove(&idx_path.clone())?;
            // 3. `index` and `commondir` as directories propagate `IsDir` (never `Index.empty()` or absent).
            rt::sys::fs::make_dir_all(&idx_path.clone())?;
            assert!(matches!(
                read_io_kind(&r_git.clone(), Options::default()),
                Some(IoKind::IsDir)
            ));
            rt::sys::fs::remove_tree(&idx_path)?;
            rt::sys::fs::make_dir_all(&cd_path.clone())?;
            assert!(matches!(
                resolve_io_kind(&r_dir.clone()),
                Some(IoKind::IsDir)
            ));
            rt::sys::fs::remove_tree(&cd_path)?;
            // 4. Unreadable subdirectory propagates `Denied` instead of climbing into an ancestor repo.
            if !is_root_user()? {
                let locked: Str = rt::path::join(&r_dir.clone(), "locked");
                rt::sys::fs::make_dir_all(&locked.clone())?;
                assert!(run_chmod("000", &locked.clone())?);
                let denied_kind: Option<IoKind> = resolve_io_kind(&locked.clone());
                let _ = run_chmod("700", &locked)?;
                assert!(matches!(denied_kind, Some(IoKind::Denied)));
            };
            Ok(())
        }
    });
}

#[test]
fn resolve_reads_commondir_on_a_git_directory_validates_targets_and_rejects_symlinked_align_dirs() {
    rt::testing::check(|| {
        if !(cfg!(target_os = "linux") || cfg!(target_os = "macos")) {
            return Ok(());
        }
        {
            let _layer_97 = rt::sys::SystemFs::provide();
            let _layer_98 = rt::sys::SystemProcess::provide();
            let _layer_99 = rt::sys::SystemEnv::provide();
            let _layer_100 = rt::sys::SystemStdio::provide();

            let td: TempDir = rt::TempDir::with_prefix("gi-dir-cd")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let base: Str = rt::TempDir::path(td);
            let repo: Str = rt::path::join(&base.clone(), "repo");
            let dot_git: Str = rt::path::join(&repo.clone(), ".git");
            let deep_a: Str = rt::path::join(&base.clone(), "deep/a");
            let deep_shared: Str = rt::path::join(&base.clone(), "deep/shared");
            let plain: Str = rt::path::join(&base.clone(), "plain");
            let link_a: Str = rt::path::join(&base.clone(), "link-a");
            rt::sys::fs::make_dir_all(&dot_git.clone())?;
            rt::sys::fs::make_dir_all(&deep_a.clone())?;
            rt::sys::fs::make_dir_all(&deep_shared.clone())?;
            rt::sys::fs::write(&plain, &"x".as_bytes().to_vec())?;
            assert!(make_symlink(&deep_a, &link_a)?);
            // Symlink ahead of `..` inside `commondir` expands before folding `..`.
            write_file_in(&dot_git.clone(), "commondir", "../../link-a/../shared\n")?;
            let found: crate::git::Repo = resolve(&repo.clone())?;
            assert_eq!(
                &*found.git_dir,
                &*rt::path::join(&rt::sys::fs::resolve(&repo.clone())?, ".git")
            );
            assert_eq!(&*found.common_dir, &*rt::sys::fs::resolve(&deep_shared)?);
            // Missing or non-directory `commondir` targets fail `BadGitFile`.
            write_file_in(&dot_git.clone(), "commondir", "../../missing\n")?;
            assert!(resolve_is_bad_gitfile(&repo.clone()));
            write_file_in(&dot_git, "commondir", "../../plain\n")?;
            assert!(resolve_is_bad_gitfile(&repo.clone()));
            // `is_real_dir_below` accepts real directories and refuses symlink segments.
            let real_sub: Str = rt::path::join(&repo.clone(), "real/nested");
            rt::sys::fs::make_dir_all(&real_sub)?;
            assert!(make_symlink(
                "real",
                &rt::path::join(&repo.clone(), "alias")
            )?);
            assert!(is_real_dir_below(&repo.clone(), "real"));
            assert!(is_real_dir_below(&repo.clone(), "real/nested"));
            assert!(!is_real_dir_below(&repo.clone(), "alias"));
            assert!(!is_real_dir_below(&repo.clone(), "alias/nested"));
            assert!(!is_real_dir_below(&repo.clone(), ""));
            assert!(!is_real_dir_below(&repo.clone(), "real/"));
            assert!(!is_real_dir_below(&repo.clone(), "real//nested"));
            assert!(!is_real_dir_below(&repo.clone(), "."));
            assert!(!is_real_dir_below(&repo.clone(), ".."));
            assert!(!is_real_dir_below(&repo, "real/.."));
            Ok(())
        }
    });
}

#[test]
fn resolve_propagates_stat_i_o_errors_instead_of_climbing_into_an_ancestor_repo() {
    rt::testing::check(|| {
        if !(cfg!(target_os = "linux") || cfg!(target_os = "macos")) {
            return Ok(());
        }
        {
            let _layer_102 = rt::sim::SimDisk::provide();

            {
                let _layer_101 = rt::sys::SimFs::provide();

                rt::sys::fs::make_dir_all("/outer/.git")?;
                rt::sys::fs::make_dir_all("/outer/inner")?;
                // The two `make_dir_all` calls consume meta ops 1 and 2. On macOS, `darwin_canonical_dir`
                // first calls `Fs.open("/outer/inner", ReadNonBlock)` (meta op 3), so `stat("/outer/inner/.git")`
                // runs at op 4 on macOS and op 3 on Linux.
                let fault_at: u64 = if cfg!(target_os = "macos") { 4 } else { 3 };
                rt::sim::disk::faults(SimFsFaults {
                    eio_at: 0,
                    space: 0,
                    meta_eio_at: fault_at,
                    eintr_mask: 0,
                    read_eio_at: 0,
                    short_write_at: 0,
                    drop_dirty_on_sync_eio: false,
                    ordered_volatile: false,
                    subsector_tear: false,
                });
                let got: Option<IoKind> = resolve_io_kind("/outer/inner");
                assert!(matches!(got, Some(IoKind::Other(code)) if code == libc::EIO));
                Ok(())
            }
        }
    });
}

/// One v4 record carrying an explicit `mode` and extended 16-bit flags word.
pub(crate) fn record_v4_mode_ext(
    strip: u64,
    suffix: &str,
    path_len: u64,
    mode: u32,
    extended: u16,
) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let flags: u16 = flags_for(path_len, 0, true);
    push_stat_words(&mut out, 1, mode, 0);
    out.push((flags >> 8) as u8);
    out.push((flags & 0xFF) as u8);
    out.push((extended >> 8) as u8);
    out.push((extended & 0xFF) as u8);
    push_varint(&mut out, strip);
    out.extend_from_slice(&suffix.as_bytes().to_vec());
    out.push(0);
    out
}

/// One v4 sparse-directory record (`MODE_DIR` + `EXT_SKIP_WORKTREE`).
pub(crate) fn record_v4_sparse(strip: u64, suffix: &str, path_len: u64) -> Vec<u8> {
    record_v4_mode_ext(strip, suffix, path_len, MODE_DIR, EXT_SKIP_WORKTREE)
}

/// Builds a two-entry v4 index with optional `sdir` and `link` extensions and a valid SHA-1
/// checksum, returning the parse outcome.
pub(crate) fn v4_pair_err(
    first: &[u8],
    second: &[u8],
    with_sdir: bool,
    with_link: bool,
) -> Option<Error> {
    let mut buf: Vec<u8> = index_header(2, 4);
    buf.extend_from_slice(first);
    buf.extend_from_slice(second);
    if with_sdir {
        buf.extend_from_slice(&extension("sdir", b""));
    }
    if with_link {
        buf.extend_from_slice(&extension("link", b""));
    }
    push_checksum(&mut buf, 20);
    parse_err(&buf)
}

#[test]
fn v4_prefix_compression_following_a_sparse_directory_validates_boundary_segments_and_trailing_slashes()
 {
    rt::testing::check(|| {
        let docs: Vec<u8> = record_v4_sparse(0, "docs/", 5);
        let after_docs: u64 = 12 + docs.len() as u64;
        let sdir: Option<Error> = Some(Error::UnsupportedExtension(signature("sdir")));
        // Normal entries extending or trimming the trailing `/` of `docs/` stay deferred for `sdir`.
        let child: Vec<u8> = record_v4(0, "a.txt", 1, 0x81A4, 1, flags_for(10, 0, false));
        assert!(v4_pair_err(&docs, &child, true, false) == sdir);
        assert!(v4_pair_err(&docs, &child, false, false) == Some(Error::BadPath(12)));
        let reslash: Vec<u8> = record_v4(1, "/a.txt", 1, 0x81A4, 1, flags_for(10, 0, false));
        assert!(v4_pair_err(&docs, &reslash, true, false) == sdir);
        let trimmed_file: Vec<u8> = record_v4(1, "", 1, 0x81A4, 1, flags_for(4, 0, false));
        assert!(v4_pair_err(&docs, &trimmed_file, true, false) == sdir);
        // Nested sparse dir and an identical sparse dir (`keep == p.len()`, clamped to `trimmed`).
        let nested_sparse: Vec<u8> = record_v4_sparse(0, "sub/", 9);
        assert!(v4_pair_err(&docs, &nested_sparse, true, false) == sdir);
        assert!(v4_pair_err(&docs, &nested_sparse, false, false) == Some(Error::BadPath(12)));
        let same_sparse: Vec<u8> = record_v4_sparse(0, "", 5);
        assert!(v4_pair_err(&docs, &same_sparse, true, false) == sdir);
        // Stripping a file's basename down to its parent directory (`keep == p.len()` with `strip > 0`).
        let deep_file: Vec<u8> = record_v4(0, "a/b/c", 1, 0x81A4, 1, flags_for(5, 0, false));
        let parent_sparse: Vec<u8> = record_v4_sparse(1, "", 4);
        assert!(v4_pair_err(&deep_file, &parent_sparse, true, false) == sdir);
        assert!(
            v4_pair_err(&deep_file, &parent_sparse, false, false)
                == Some(Error::BadPath(12 + deep_file.len() as u64))
        );
        // A normal entry inheriting `docs/` keeps its trailing `/` and is rejected immediately.
        let same_normal: Vec<u8> = record_v4(0, "", 1, 0x81A4, 1, flags_for(5, 0, false));
        assert!(v4_pair_err(&docs, &same_normal, true, false) == Some(Error::BadPath(after_docs)));
        // Double slash, dot, and dot-dot segments after `docs/` are rejected immediately even with `sdir`.
        let double_slash_sparse: Vec<u8> = record_v4_sparse(0, "/", 6);
        assert!(
            v4_pair_err(&docs, &double_slash_sparse, true, false)
                == Some(Error::BadPath(after_docs))
        );
        let mut bad_csum: Vec<u8> = index_header(2, 4);
        bad_csum.extend_from_slice(&docs);
        bad_csum.extend_from_slice(&double_slash_sparse);
        bad_csum.extend_from_slice(&extension("sdir", b""));
        push_checksum(&mut bad_csum, 20);
        let last: u64 = bad_csum.len() as u64 - 1;
        bad_csum[last as usize] = bad_csum[last as usize] ^ 1;
        assert!(
            parse_err_sized(&bad_csum, crate::git::ObjectFormat::Sha1)
                == Some(Error::BadPath(after_docs))
        );
        let double_slash_file: Vec<u8> = record_v4(0, "/a", 1, 0x81A4, 1, flags_for(7, 0, false));
        assert!(
            v4_pair_err(&docs, &double_slash_file, true, false) == Some(Error::BadPath(after_docs))
        );
        let dotdot_sparse: Vec<u8> = record_v4_sparse(0, "../", 8);
        assert!(
            v4_pair_err(&docs, &dotdot_sparse, true, false) == Some(Error::BadPath(after_docs))
        );
        let dot_sparse: Vec<u8> = record_v4_sparse(0, "./", 7);
        assert!(v4_pair_err(&docs, &dot_sparse, true, false) == Some(Error::BadPath(after_docs)));
        let dotdot_file: Vec<u8> = record_v4(0, "../a", 1, 0x81A4, 1, flags_for(9, 0, false));
        assert!(v4_pair_err(&docs, &dotdot_file, true, false) == Some(Error::BadPath(after_docs)));
        // Stripping into `..` or `.` right before appending `/` is rejected immediately.
        let near_dotdot: Vec<u8> = record_v4(0, "a/..b", 1, 0x81A4, 1, flags_for(5, 0, false));
        let slash_after_dotdot: Vec<u8> = record_v4_sparse(1, "/", 5);
        assert!(
            v4_pair_err(&near_dotdot, &slash_after_dotdot, true, false)
                == Some(Error::BadPath(12 + near_dotdot.len() as u64))
        );
        let near_dot: Vec<u8> = record_v4(0, "a/.b", 1, 0x81A4, 1, flags_for(4, 0, false));
        let slash_after_dot: Vec<u8> = record_v4_sparse(1, "/", 4);
        assert!(
            v4_pair_err(&near_dot, &slash_after_dot, true, false)
                == Some(Error::BadPath(12 + near_dot.len() as u64))
        );
        // Stripping into exact `.git` right before appending `/` is rejected immediately (even with
        // `sdir` and before checksum verification), never deferred as a sparse directory.
        let near_git: Vec<u8> = record_v4(0, ".gitx", 1, 0x81A4, 1, flags_for(5, 0, false));
        let after_git: u64 = 12 + near_git.len() as u64;
        let slash_after_git: Vec<u8> = record_v4_sparse(1, "/", 5);
        assert!(
            v4_pair_err(&near_git, &slash_after_git, true, false)
                == Some(Error::BadPath(after_git))
        );
        let mut git_bad_csum: Vec<u8> = index_header(2, 4);
        git_bad_csum.extend_from_slice(&near_git);
        git_bad_csum.extend_from_slice(&slash_after_git);
        git_bad_csum.extend_from_slice(&extension("sdir", b""));
        push_checksum(&mut git_bad_csum, 20);
        let git_last: u64 = git_bad_csum.len() as u64 - 1;
        git_bad_csum[git_last as usize] = git_bad_csum[git_last as usize] ^ 1;
        assert!(
            parse_err_sized(&git_bad_csum, crate::git::ObjectFormat::Sha1)
                == Some(Error::BadPath(after_git))
        );
        let nested_near_git: Vec<u8> =
            record_v4(0, "a/.gitx", 1, 0x81A4, 1, flags_for(7, 0, false));
        let slash_after_nested_git: Vec<u8> = record_v4_sparse(1, "/", 7);
        assert!(
            v4_pair_err(&nested_near_git, &slash_after_nested_git, true, false)
                == Some(Error::BadPath(12 + nested_near_git.len() as u64))
        );
        let trimmed_git_file: Vec<u8> = record_v4(1, "", 1, 0x81A4, 1, flags_for(4, 0, false));
        assert!(
            v4_pair_err(&near_git, &trimmed_git_file, true, false)
                == Some(Error::BadPath(after_git))
        );
        // Stripping a one-letter sparse directory to `keep == 1` still rejects Windows drive prefixes.
        let drive_dir: Vec<u8> = record_v4_sparse(0, "C/", 2);
        let after_drive: u64 = 12 + drive_dir.len() as u64;
        let drive_file: Vec<u8> = record_v4(1, ":a", 1, 0x81A4, 1, flags_for(3, 0, false));
        assert!(
            v4_pair_err(&drive_dir, &drive_file, true, false) == Some(Error::BadPath(after_drive))
        );
        let drive_sparse: Vec<u8> = record_v4_sparse(1, ":/", 3);
        assert!(
            v4_pair_err(&drive_dir, &drive_sparse, true, false)
                == Some(Error::BadPath(after_drive))
        );
        // An empty split-index replacement after a sparse directory requires both `sdir` and `link`.
        let split_empty: Vec<u8> = record_v4(5, "", 1, 0x81A4, 1, flags_for(0, 0, false));
        assert!(v4_pair_err(&docs, &split_empty, true, false) == Some(Error::BadPath(after_docs)));
        assert!(v4_pair_err(&docs, &split_empty, true, true) == sdir);
        Ok(())
    });
}

/// Builds a single-entry SHA-1 index at `version` with optional `sdir` and `link` extensions and a
/// valid checksum, returning the parse outcome.
pub(crate) fn single_entry_err(
    version: u32,
    rec: &[u8],
    with_sdir: bool,
    with_link: bool,
) -> Option<Error> {
    let mut buf: Vec<u8> = index_header(1, version);
    buf.extend_from_slice(rec);
    if with_sdir {
        buf.extend_from_slice(&extension("sdir", b""));
    }
    if with_link {
        buf.extend_from_slice(&extension("link", b""));
    }
    push_checksum(&mut buf, 20);
    parse_err(&buf)
}

/// Builds a single-entry SHA-1 index with `sdir` and a flipped trailing checksum byte, checking
/// with forced SHA-1 that an invalid entry fails before checksum verification.
pub(crate) fn single_entry_bad_csum_err(version: u32, rec: &[u8]) -> Option<Error> {
    let mut buf: Vec<u8> = index_header(1, version);
    buf.extend_from_slice(rec);
    buf.extend_from_slice(&extension("sdir", b""));
    push_checksum(&mut buf, 20);
    let last: u64 = buf.len() as u64 - 1;
    buf[last as usize] = buf[last as usize] ^ 1;
    parse_err_sized(&buf, crate::git::ObjectFormat::Sha1)
}

#[test]
fn directory_mode_entries_require_trailing_slash_skip_worktree_and_sdir() {
    rt::testing::check(|| {
        let bad0: Option<Error> = Some(Error::BadPath(12));
        let sdir: Option<Error> = Some(Error::UnsupportedExtension(signature("sdir")));
        let link: Option<Error> = Some(Error::UnsupportedExtension(signature("link")));
        // v3 directory mode without a trailing slash is rejected immediately, with or without `sdir`.
        let v3_no_slash: Vec<u8> = record(
            "docs",
            1,
            MODE_DIR,
            0,
            flags_for(4, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        );
        assert!(single_entry_err(3, &v3_no_slash, false, false) == bad0);
        assert!(single_entry_err(3, &v3_no_slash, true, false) == bad0);
        assert!(single_entry_bad_csum_err(3, &v3_no_slash) == bad0);
        // v3 directory mode without skip-worktree is rejected whether or not the path ends in `/`.
        let v3_no_skip_ext: Vec<u8> =
            record("docs", 1, MODE_DIR, 0, flags_for(4, 0, true), 0, true);
        let v3_no_skip_plain: Vec<u8> =
            record("docs", 1, MODE_DIR, 0, flags_for(4, 0, false), 0, false);
        let v3_slash_no_ext: Vec<u8> =
            record("docs/", 1, MODE_DIR, 0, flags_for(5, 0, false), 0, false);
        assert!(single_entry_err(3, &v3_no_skip_ext, false, false) == bad0);
        assert!(single_entry_err(3, &v3_no_skip_ext, true, false) == bad0);
        assert!(single_entry_err(3, &v3_no_skip_plain, false, false) == bad0);
        assert!(single_entry_err(3, &v3_no_skip_plain, true, false) == bad0);
        assert!(single_entry_err(3, &v3_slash_no_ext, false, false) == bad0);
        assert!(single_entry_err(3, &v3_slash_no_ext, true, false) == bad0);
        // v2 cannot carry extended flags, so directory mode fails regardless of trailing slash or `sdir`.
        assert!(single_entry_err(2, &v3_no_skip_plain, false, false) == bad0);
        assert!(single_entry_err(2, &v3_no_skip_plain, true, false) == bad0);
        assert!(single_entry_err(2, &v3_slash_no_ext, true, false) == bad0);
        // Non-canonical `S_IFDIR` modes (e.g. `040755`) are never accepted as ordinary files or `SparseDir`.
        let v3_perm_no_slash: Vec<u8> = record(
            "docs",
            1,
            0x41ED,
            0,
            flags_for(4, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        );
        let v3_perm_slash: Vec<u8> = record(
            "docs/",
            1,
            0x41ED,
            0,
            flags_for(5, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        );
        assert!(single_entry_err(3, &v3_perm_no_slash, false, false) == bad0);
        assert!(single_entry_err(3, &v3_perm_no_slash, true, false) == bad0);
        assert!(single_entry_err(3, &v3_perm_slash, true, false) == bad0);
        // Root-only `/` with directory mode and skip-worktree is rejected immediately.
        let v3_root_slash: Vec<u8> = record(
            "/",
            1,
            MODE_DIR,
            0,
            flags_for(1, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        );
        assert!(single_entry_err(3, &v3_root_slash, true, false) == bad0);
        // Empty-name split-index replacement with `MODE_DIR` stays deferred for `link` and fails without it.
        let v3_split_dir: Vec<u8> = record(
            "",
            1,
            MODE_DIR,
            0,
            flags_for(0, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        );
        assert!(single_entry_err(3, &v3_split_dir, false, true) == link);
        assert!(single_entry_err(3, &v3_split_dir, true, false) == bad0);
        assert!(single_entry_err(3, &v3_split_dir, false, false) == bad0);
        // Valid v3 and v4 sparse-directory entries still defer until `sdir` is checked.
        let v3_valid_dir: Vec<u8> = record(
            "docs/",
            1,
            MODE_DIR,
            0,
            flags_for(5, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        );
        assert!(single_entry_err(3, &v3_valid_dir, true, false) == sdir);
        assert!(single_entry_err(3, &v3_valid_dir, false, false) == bad0);
        let v4_valid_dir: Vec<u8> = record_v4_sparse(0, "docs/", 5);
        assert!(single_entry_err(4, &v4_valid_dir, true, false) == sdir);
        assert!(single_entry_err(4, &v4_valid_dir, false, false) == bad0);
        // v4 directory mode without trailing slash, without skip-worktree, or with extra permission bits.
        let v4_no_slash: Vec<u8> = record_v4_sparse(0, "docs", 4);
        assert!(single_entry_err(4, &v4_no_slash, false, false) == bad0);
        assert!(single_entry_err(4, &v4_no_slash, true, false) == bad0);
        assert!(single_entry_bad_csum_err(4, &v4_no_slash) == bad0);
        let v4_no_skip: Vec<u8> = record_v4_mode_ext(0, "docs", 4, MODE_DIR, 0);
        let v4_slash_no_skip: Vec<u8> = record_v4_mode_ext(0, "docs/", 5, MODE_DIR, 0);
        let v4_perm_no_slash: Vec<u8> = record_v4_mode_ext(0, "docs", 4, 0x41ED, EXT_SKIP_WORKTREE);
        assert!(single_entry_err(4, &v4_no_skip, false, false) == bad0);
        assert!(single_entry_err(4, &v4_no_skip, true, false) == bad0);
        assert!(single_entry_err(4, &v4_slash_no_skip, true, false) == bad0);
        assert!(single_entry_err(4, &v4_perm_no_slash, false, false) == bad0);
        // v4 prefix compression: stripping `docs/` down to `docs` under directory mode, or inheriting a
        // normal `docs` path under directory mode without adding `/`, fails immediately; an invalid
        // leading `MODE_DIR` `docs` fails at entry 0 before a derived child entry is read.
        let after_v4_dir: u64 = 12 + v4_valid_dir.len() as u64;
        let v4_trimmed_dir: Vec<u8> = record_v4_sparse(1, "", 4);
        assert!(
            v4_pair_err(&v4_valid_dir, &v4_trimmed_dir, true, false)
                == Some(Error::BadPath(after_v4_dir))
        );
        let v4_file_docs: Vec<u8> = record_v4(0, "docs", 1, 0x81A4, 1, flags_for(4, 0, false));
        let after_v4_file: u64 = 12 + v4_file_docs.len() as u64;
        let v4_same_as_dir: Vec<u8> = record_v4_sparse(0, "", 4);
        assert!(
            v4_pair_err(&v4_file_docs, &v4_same_as_dir, false, false)
                == Some(Error::BadPath(after_v4_file))
        );
        assert!(
            v4_pair_err(&v4_file_docs, &v4_same_as_dir, true, false)
                == Some(Error::BadPath(after_v4_file))
        );
        let v4_add_slash_dir: Vec<u8> = record_v4_sparse(0, "/", 5);
        assert!(v4_pair_err(&v4_file_docs, &v4_add_slash_dir, true, false) == sdir);
        assert!(
            v4_pair_err(&v4_file_docs, &v4_add_slash_dir, false, false)
                == Some(Error::BadPath(after_v4_file))
        );
        let v4_child: Vec<u8> = record_v4(0, "/a.txt", 1, 0x81A4, 1, flags_for(10, 0, false));
        assert!(v4_pair_err(&v4_no_slash, &v4_child, false, false) == bad0);
        assert!(v4_pair_err(&v4_no_slash, &v4_child, true, false) == bad0);
        Ok(())
    });
}

pub(crate) fn repeat_byte_str(ch: u8, n: u64) -> Vec<u8> {
    vec![ch; n as usize]
}

pub(crate) fn make_v4_triple(r0: &[u8], r1: &[u8], r2: &[u8]) -> Vec<u8> {
    let mut buf: Vec<u8> = index_header(3, 4);
    buf.extend_from_slice(r0);
    buf.extend_from_slice(r1);
    buf.extend_from_slice(r2);
    push_checksum(&mut buf, crate::git::ObjectFormat::Sha1.checksum());
    buf
}

#[test]
fn v4_fast_path_dot_tail_tracking_preserves_dot_state_across_long_segments_and_filters() {
    rt::testing::check(|| {
        // `a/.gitignore` -> `a/.gitignore2` (len > 4 stays dot-leading!) -> `a/.git` / `a/..` / `a/.`.
        let r0: Vec<u8> = record_v4(0, "a/.gitignore", 1, 0x81A4, 1, flags_for(12, 0, false));
        let r1: Vec<u8> = record_v4(0, "2", 2, 0x81A4, 1, flags_for(13, 0, false));
        let off2: u64 = 12 + r0.len() as u64 + r1.len() as u64;
        let r2_git: Vec<u8> = record_v4(7, "", 3, 0x81A4, 1, flags_for(6, 0, false));
        let r2_dd: Vec<u8> = record_v4(10, ".", 3, 0x81A4, 1, flags_for(4, 0, false));
        let r2_d: Vec<u8> = record_v4(10, "", 3, 0x81A4, 1, flags_for(3, 0, false));
        assert!(parse_err(&make_v4_triple(&r0, &r1, &r2_git)) == Some(Error::BadPath(off2)));
        assert!(parse_err(&make_v4_triple(&r0, &r1, &r2_dd)) == Some(Error::BadPath(off2)));
        assert!(parse_err(&make_v4_triple(&r0, &r1, &r2_d)) == Some(Error::BadPath(off2)));
        // Valid sibling after `a/.gitignore2` and strip back into a dot-segment crossing `/`.
        let r2_ok: Vec<u8> = record_v4(7, "x", 3, 0x81A4, 1, flags_for(7, 0, false));
        assert!(matches!(parse_err(&make_v4_triple(&r0, &r1, &r2_ok)), None));
        let d0: Vec<u8> = record_v4(0, "a/.hidden/sub/f", 1, 0x81A4, 1, flags_for(15, 0, false));
        let d1: Vec<u8> = record_v4(11, "git", 2, 0x81A4, 1, flags_for(7, 0, false));
        assert!(matches!(v4_pair_err(&d0, &d1, false, false), None));
        let d0_g: Vec<u8> = record_v4(0, "a/.gxxx/sub/f", 1, 0x81A4, 1, flags_for(13, 0, false));
        let d1_git: Vec<u8> = record_v4(9, "it", 2, 0x81A4, 1, flags_for(6, 0, false));
        assert!(
            v4_pair_err(&d0_g, &d1_git, false, false)
                == Some(Error::BadPath(12 + d0_g.len() as u64))
        );
        // Filtered-out dot-leading entry followed by kept invalid `a/.git` and valid sibling.
        let f0: Vec<u8> = record_v4(0, "a/.gitignore", 1, 0x81A4, 1, flags_for(12, 1, false));
        let f1: Vec<u8> = record_v4(0, "2", 2, 0x81A4, 1, flags_for(13, 2, false));
        let f_bad_off: u64 = 12 + f0.len() as u64 + f1.len() as u64;
        assert!(parse_err(&make_v4_triple(&f0, &f1, &r2_git)) == Some(Error::BadPath(f_bad_off)));
        let f_ok_buf: Vec<u8> = make_v4_triple(&f0, &f1, &r2_ok);
        let f_res: Result<(u64, u64), Error> = match 'try_103: {
            let f_ix: Index = match parse(&f_ok_buf) {
                Ok(v) => v,
                Err(e) => break 'try_103 Err(e),
            };
            Ok(Ok((f_ix.len(), f_ix.paths.len() as u64)))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        assert!(f_res == Ok((1, 7)));
        Ok(())
    });
}

#[test]
fn v4_strip_boundaries_empty_indices_simd_chunk_edges_and_embedded_nul_hints() {
    rt::testing::check(|| {
        // 0-entry SHA-1, SHA-256, and Auto across v2/v4.
        let mut e2_1: Vec<u8> = index_header(0, 2);
        push_checksum(&mut e2_1, 20);
        let mut e4_2: Vec<u8> = index_header(0, 4);
        push_checksum(&mut e4_2, 32);
        assert!(matches!(
            parse_err_sized(&e2_1, crate::git::ObjectFormat::Auto),
            None
        ));
        assert!(matches!(
            parse_err_sized(&e4_2, crate::git::ObjectFormat::Auto),
            None
        ));
        assert!(matches!(
            parse_err_sized(&e4_2, crate::git::ObjectFormat::Sha256),
            None
        ));
        // v4 strip == 0, strip == prev_len, empty suffix, and strip > prev_len.
        let s0: Vec<u8> = record_v4(0, "a/bc", 1, 0x81A4, 1, flags_for(4, 0, false));
        let s1_append: Vec<u8> = record_v4(0, "d", 2, 0x81A4, 1, flags_for(5, 0, false));
        let s2_empty_suf: Vec<u8> = record_v4(2, "", 3, 0x81A4, 1, flags_for(3, 0, false));
        assert!(matches!(
            parse_err(&make_v4_triple(&s0, &s1_append, &s2_empty_suf)),
            None
        ));
        let s_full: Vec<u8> = record_v4(4, "z", 2, 0x81A4, 1, flags_for(1, 0, false));
        assert!(matches!(v4_pair_err(&s0, &s_full, false, false), None));
        let s_ovr: Vec<u8> = record_v4(5, "z", 2, 0x81A4, 1, flags_for(1, 0, false));
        assert!(
            v4_pair_err(&s0, &s_ovr, false, false)
                == Some(Error::BadPath(12 + s0.len() as u64 + 62))
        );
        let s_trail: Vec<u8> = record_v4(2, "", 2, 0x81A4, 1, flags_for(2, 0, false));
        assert!(
            v4_pair_err(&s0, &s_trail, false, false) == Some(Error::BadPath(12 + s0.len() as u64))
        );
        // v4 keep == 1 Windows drive-letter boundary.
        let c0: Vec<u8> = record_v4(0, "c/x", 1, 0x81A4, 1, flags_for(3, 0, false));
        let c1: Vec<u8> = record_v4(2, ":y", 2, 0x81A4, 1, flags_for(3, 0, false));
        assert!(v4_pair_err(&c0, &c1, false, false) == Some(Error::BadPath(12 + c0.len() as u64)));
        // Embedded NUL inside hinted path length reports BadPath (not Truncated).
        let nul_p: [u8; 5] = [97, 98, 0, 99, 100];
        let rn: Vec<u8> = record_bytes(&nul_p, 1, 0x81A4, 1, flags_for(5, 0, false));
        assert!(single_entry_err(2, &rn, false, false) == Some(Error::BadPath(12)));
        // SIMD 16/32/64-byte chunk boundary paths (valid and invalid at exact seam).
        let mut p31: Vec<u8> = repeat_byte_str(97, 31);
        p31.extend_from_slice(b"/x");
        assert!(matches!(
            single_entry_err(
                2,
                &record_bytes(&p31, 1, 0x81A4, 1, flags_for(33, 0, false)),
                false,
                false
            ),
            None
        ));
        let mut p31_dot: Vec<u8> = repeat_byte_str(97, 31);
        p31_dot.extend_from_slice(b"/.");
        assert!(
            single_entry_err(
                2,
                &record_bytes(&p31_dot, 1, 0x81A4, 1, flags_for(33, 0, false)),
                false,
                false
            ) == Some(Error::BadPath(12))
        );
        let mut p63: Vec<u8> = repeat_byte_str(97, 63);
        p63.extend_from_slice(b"//b");
        assert!(
            single_entry_err(
                2,
                &record_bytes(&p63, 1, 0x81A4, 1, flags_for(66, 0, false)),
                false,
                false
            ) == Some(Error::BadPath(12))
        );
        // Index.list across prefix-length dispatch buckets (0, 2, 4, 5, 13, 18 bytes) and filters.
        let mut lbuf: Vec<u8> = index_header(4, 3);
        lbuf.extend_from_slice(&record(
            "a/one",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        lbuf.extend_from_slice(&record(
            "pkg/git/index/x",
            1,
            0x81A4,
            1,
            flags_for(15, 1, false),
            0,
            false,
        ));
        lbuf.extend_from_slice(&record(
            "src/compiler/llvm/a",
            1,
            0x81A4,
            1,
            flags_for(19, 0, true),
            EXT_SKIP_WORKTREE,
            true,
        ));
        lbuf.extend_from_slice(&record(
            "src/compiler/opt/b",
            1,
            0x81A4,
            1,
            flags_for(18, 0, false),
            0,
            false,
        ));
        push_checksum(&mut lbuf, 20);
        let l_res: Result<u64, Error> = match 'try_104: {
            let ix: Index = match parse_with(&lbuf, Options::all()) {
                Ok(v) => v,
                Err(e) => break 'try_104 Err(e),
            };
            let no_skip: Options = Options {
                stages: StagePolicy::Stage0,
                include_skip_worktree: false,
                include_intent_to_add: true,
                object: crate::git::ObjectFormat::Auto,
                include_oids: false,
            };
            let ok: bool = ix.list("", Options::all()).len() == 4
                && ix.list("", Options::default()).len() == 3
                && ix.list("a/", Options::all()).len() == 1
                && ix.list("pkg/", Options::all()).len() == 1
                && ix.list("nope/", Options::all()).is_empty()
                && ix.list("src/compiler/", Options::all()).len() == 2
                && ix.list("src/compiler/llvm/", Options::all()).len() == 1
                && ix.list("src/compiler/", no_skip).len() == 1;
            Ok(Ok(if ok { 1 } else { 0 }))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        assert!(l_res == Ok(1));
        Ok(())
    });
}

#[test]
fn index_list_enforces_slash_boundary_without_trailing_slash_and_exposes_coupled_fields_read_only()
{
    rt::testing::check(|| {
        let mut buf: Vec<u8> = index_header(10, 2);
        buf.extend_from_slice(&record(
            "0123456789abcdef/z",
            1,
            0x81A4,
            1,
            flags_for(18, 0, false),
            0,
            false,
        ));
        buf.extend_from_slice(&record(
            "0123456789abcdefg/w",
            1,
            0x81A4,
            1,
            flags_for(19, 0, false),
            0,
            false,
        ));
        buf.extend_from_slice(&record(
            "a/one",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        buf.extend_from_slice(&record(
            "ab/two",
            1,
            0x81A4,
            1,
            flags_for(6, 0, false),
            0,
            false,
        ));
        buf.extend_from_slice(&record(
            "abcdefg/x",
            1,
            0x81A4,
            1,
            flags_for(9, 0, false),
            0,
            false,
        ));
        buf.extend_from_slice(&record(
            "abcdefgh/y",
            1,
            0x81A4,
            1,
            flags_for(10, 0, false),
            0,
            false,
        ));
        buf.extend_from_slice(&record(
            "src",
            1,
            0x81A4,
            1,
            flags_for(3, 0, false),
            0,
            false,
        ));
        buf.extend_from_slice(&record(
            "src/a",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        buf.extend_from_slice(&record(
            "src/conflict",
            1,
            0x81A4,
            1,
            flags_for(12, 1, false),
            0,
            false,
        ));
        buf.extend_from_slice(&record(
            "src2/a",
            1,
            0x81A4,
            1,
            flags_for(6, 0, false),
            0,
            false,
        ));
        push_checksum(&mut buf, 20);
        let ix: Index = parse_with(&buf, Options::all())?;
        let all: Options = Options::all();
        let def: Options = Options::default();
        // Segment boundary across all prefix-length dispatch buckets (1->2, 3->4, 7->8, 16->17).
        assert!(&listed_z(&ix, "a", all) == b"one\x00");
        assert!(&listed_z(&ix, "src", def) == b"a\x00");
        assert!(&listed_z(&ix, "src/", def) == b"a\x00");
        assert!(&listed_z(&ix, "src", all) == b"a\x00conflict\x00");
        assert!(&listed_z(&ix, "src/", all) == b"a\x00conflict\x00");
        assert!(&listed_z(&ix, "abcdefg", all) == b"x\x00");
        assert!(&listed_z(&ix, "0123456789abcdef", all) == b"z\x00");
        assert_eq!(ix.list("sr", all).len() as u64, 0);
        assert_eq!(ix.list("/", all).len() as u64, 0);
        assert_eq!(ix.list("src//", all).len() as u64, 0);
        // Sealed coupled fields remain readable on Index, Entry, and Listed.
        assert!(ix.entries.len() == 10 && !ix.paths.is_empty());
        let listed: Vec<Listed> = ix.list("src", def);
        assert_eq!(listed.len() as u64, 1);
        let item: Listed = listed[0];
        assert!(item.entry.mode == 0x81A4 && item.entry.path_len == 5);
        assert!(item.off == item.entry.path_off + 4 && item.len == 1);
        assert!(item.path(&ix) == b"a");
        assert!(item.entry.path(&ix) == b"src/a");
        Ok(())
    });
}

#[test]
fn index_list_binary_search_matches_linear_scan_on_sorted_unsorted_duplicate_non_canonical_v4_and_0xff_paths()
 {
    rt::testing::check(|| {
        // Sorted v2 with 32/64-byte path seams, duplicates, 0xFF bytes, and non-NUL padding.
        let p64: Str = Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        let p65: Str =
            Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab");
        let p32: Str = Str::lit("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        let p33: Str = Str::lit("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbc");
        let mut s2: Vec<u8> = index_header(12, 2);
        s2.extend_from_slice(&record(
            &p64,
            1,
            0x81A4,
            1,
            flags_for(64, 0, false),
            0,
            false,
        ));
        s2.extend_from_slice(&record(
            &p65,
            1,
            0x81A4,
            1,
            flags_for(65, 0, false),
            0,
            false,
        ));
        s2.extend_from_slice(&record(
            &p32,
            1,
            0x81A4,
            1,
            flags_for(32, 0, false),
            0,
            false,
        ));
        s2.extend_from_slice(&record(
            &p33,
            1,
            0x81A4,
            1,
            flags_for(33, 0, false),
            0,
            false,
        ));
        s2.extend_from_slice(&record(
            "src",
            1,
            0x81A4,
            1,
            flags_for(3, 0, false),
            0,
            false,
        ));
        s2.extend_from_slice(&record(
            "src/a",
            1,
            0x81A4,
            1,
            flags_for(5, 1, false),
            0,
            false,
        ));
        s2.extend_from_slice(&record(
            "src/a",
            1,
            0x81A4,
            2,
            flags_for(5, 2, false),
            0,
            false,
        ));
        s2.extend_from_slice(&record(
            "src/b",
            1,
            0x81A4,
            3,
            flags_for(5, 0, false),
            0,
            false,
        ));
        s2.extend_from_slice(&record(
            "src0/x",
            1,
            0x81A4,
            1,
            flags_for(6, 0, false),
            0,
            false,
        ));
        s2.extend_from_slice(&record(
            "src-/x",
            1,
            0x81A4,
            1,
            flags_for(6, 0, false),
            0,
            false,
        ));
        s2.extend_from_slice(&record_oid_bytes(
            b"src/\xFF",
            20,
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        s2.extend_from_slice(&record_oid_bytes(
            b"z/\xFF\xFE/leaf",
            20,
            1,
            0x81A4,
            1,
            flags_for(9, 0, false),
            0,
            false,
        ));
        // Note: "src0/x" precedes "src-/x" and "src/\xFF", so this buffer is intentionally unsorted!
        push_checksum(&mut s2, 20);
        let ix_u2: Index = parse_with(&s2, Options::all())?;
        assert!(!ix_u2.sorted);
        assert!(&listed_z(&ix_u2, "src", Options::all()) == b"a\x00a\x00b\x00\xFF\x00");
        assert!(&listed_z(&ix_u2, "src/", Options::default()) == b"b\x00\xFF\x00");
        // Strictly sorted v2 including 64/65-byte seam, 32/33-byte seam, and 0xFF separator neighbor.
        let mut ok2: Vec<u8> = index_header(11, 2);
        ok2.extend_from_slice(&record(
            &p64,
            1,
            0x81A4,
            1,
            flags_for(64, 0, false),
            0,
            false,
        ));
        ok2.extend_from_slice(&record(
            &p65,
            1,
            0x81A4,
            1,
            flags_for(65, 0, false),
            0,
            false,
        ));
        ok2.extend_from_slice(&record(
            &p32,
            1,
            0x81A4,
            1,
            flags_for(32, 0, false),
            0,
            false,
        ));
        ok2.extend_from_slice(&record(
            &p33,
            1,
            0x81A4,
            1,
            flags_for(33, 0, false),
            0,
            false,
        ));
        ok2.extend_from_slice(&record(
            "src",
            1,
            0x81A4,
            1,
            flags_for(3, 0, false),
            0,
            false,
        ));
        ok2.extend_from_slice(&record(
            "src-/x",
            1,
            0x81A4,
            1,
            flags_for(6, 0, false),
            0,
            false,
        ));
        ok2.extend_from_slice(&record(
            "src/a",
            1,
            0x81A4,
            1,
            flags_for(5, 1, false),
            0,
            false,
        ));
        ok2.extend_from_slice(&record(
            "src/a",
            1,
            0x81A4,
            2,
            flags_for(5, 2, false),
            0,
            false,
        ));
        ok2.extend_from_slice(&record(
            "src/b",
            1,
            0x81A4,
            3,
            flags_for(5, 0, false),
            0,
            false,
        ));
        ok2.extend_from_slice(&record(
            "src0/x",
            1,
            0x81A4,
            1,
            flags_for(6, 0, false),
            0,
            false,
        ));
        ok2.extend_from_slice(&record_oid_bytes(
            b"z\xFF/leaf",
            20,
            1,
            0x81A4,
            1,
            flags_for(7, 0, false),
            0,
            false,
        ));
        push_checksum(&mut ok2, 20);
        let ix_s2: Index = parse_with(&ok2, Options::all())?;
        assert!(ix_s2.sorted);
        assert!(&listed_z(&ix_s2, "src", Options::all()) == b"a\x00a\x00b\x00");
        assert!(&listed_z(&ix_s2, "src/", Options::default()) == b"b\x00");
        assert!(&listed_z(&ix_s2, "src-", Options::all()) == b"x\x00");
        assert!(&listed_z(&ix_s2, "src0", Options::all()) == b"x\x00");
        assert_eq!(ix_s2.list("sr", Options::all()).len() as u64, 0);
        assert_eq!(ix_s2.list("z", Options::all()).len() as u64, 0);
        assert_eq!(ix_s2.list("/", Options::all()).len() as u64, 0);
        assert_eq!(ix_s2.list("src//", Options::all()).len() as u64, 0);
        // Reversed 65->64 seam sets sorted = false.
        let mut rev2: Vec<u8> = index_header(2, 2);
        rev2.extend_from_slice(&record(
            &p65,
            1,
            0x81A4,
            1,
            flags_for(65, 0, false),
            0,
            false,
        ));
        rev2.extend_from_slice(&record(
            &p64,
            1,
            0x81A4,
            1,
            flags_for(64, 0, false),
            0,
            false,
        ));
        push_checksum(&mut rev2, 20);
        assert!(!parse_with(&rev2, Options::all())?.sorted);
        // Non-canonical v4 strip (prev[keep] == bytes[after]) degrades conservatively to sorted = false.
        let mut nc4: Vec<u8> = index_header(2, 4);
        nc4.extend_from_slice(&record_v4(0, "src/b", 1, 0x81A4, 1, flags_for(5, 0, false)));
        nc4.extend_from_slice(&record_v4(3, "c/a", 1, 0x81A4, 1, flags_for(5, 0, false)));
        push_checksum(&mut nc4, 20);
        let ix_nc4: Index = parse_with(&nc4, Options::all())?;
        assert!(!ix_nc4.sorted);
        assert!(&listed_z(&ix_nc4, "src", Options::all()) == b"b\x00a\x00");
        Ok(())
    });
}

#[test]
fn v2_sha_256_64_byte_padding_truncation_eof_prev_path_seam_and_v4_long_keep_slab_copy() {
    rt::testing::check(|| {
        // SHA-256 v2 entry with 64-byte path needs 74 + 64 + 6 = 144 bytes; truncating 3 pad bytes
        // before the 32-byte checksum must still fail Truncated at entry start (12), not BadExtension.
        let p64: Str = Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        let mut bad: Vec<u8> = index_header(1, 2);
        push_stat_words_oid(&mut bad, 1, 0x81A4, 1, 32);
        bad.push(0);
        bad.push(64);
        bad.extend_from_slice(p64.as_bytes());
        bad.push(0);
        bad.push(0);
        bad.push(0);
        push_checksum(&mut bad, 32);
        let bad_err: Option<Error> = match 'try_105: {
            let _ = match parse_with(
                &bad,
                Options {
                    object: crate::git::ObjectFormat::Sha256,
                    stages: StagePolicy::Stage0,
                    include_intent_to_add: true,
                    include_skip_worktree: true,
                    include_oids: false,
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_105 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e),
        };
        assert!(bad_err == Some(Error::Truncated(12)));
        // Last two short v2 entries where entry 0 runs slow ('.git' suffix-safe '.gitignore') and entry 1
        // starts within 64 bytes of EOF (guards prev_w slice in parse_v23_run_h).
        let mut eof2: Vec<u8> = index_header(3, 2);
        eof2.extend_from_slice(&record(
            "a/one",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        eof2.extend_from_slice(&record(
            "b/.keep",
            1,
            0x81A4,
            1,
            flags_for(7, 0, false),
            0,
            false,
        ));
        eof2.extend_from_slice(&record(
            "c/z",
            1,
            0x81A4,
            1,
            flags_for(3, 0, false),
            0,
            false,
        ));
        push_checksum(&mut eof2, 20);
        let ix_eof: Index = parse_with(&eof2, Options::all())?;
        assert!(ix_eof.len() == 3 && ix_eof.sorted);
        // v4 keep > 64 bytes, 32-byte slash boundary, and filtered entry returning to slab fast path.
        let deep: Str =
            Str::lit("d1/d2/d3/d4/d5/d6/d7/d8/d9/d10/d11/d12/d13/d14/d15/d16/d17/d18/d19/d20/");
        let d_a: Str = rt::str_concat(&deep, "alpha.blood");
        let mut v4: Vec<u8> = index_header(3, 4);
        v4.extend_from_slice(&record_v4(
            0,
            &d_a,
            1,
            0x81A4,
            1,
            flags_for(d_a.len() as u64, 0, false),
        ));
        v4.extend_from_slice(&record_v4(
            11,
            "beta.blood",
            1,
            0x81A4,
            2,
            flags_for(deep.len() as u64 + 10, 1, false),
        ));
        v4.extend_from_slice(&record_v4(
            10,
            "gamma.blood",
            1,
            0x81A4,
            3,
            flags_for(deep.len() as u64 + 11, 0, false),
        ));
        push_checksum(&mut v4, 20);
        let ix_v4: Index = parse_with(&v4, Options::default())?;
        assert!(ix_v4.len() == 2 && ix_v4.sorted);
        assert!(&listed_z(&ix_v4, "d1/d2", Options::default()) == b"d3/d4/d5/d6/d7/d8/d9/d10/d11/d12/d13/d14/d15/d16/d17/d18/d19/d20/alpha.blood\x00d3/d4/d5/d6/d7/d8/d9/d10/d11/d12/d13/d14/d15/d16/d17/d18/d19/d20/gamma.blood\x00");
        Ok(())
    });
}

#[test]
fn last_slash_after_in_and_cmp_dir_prefix_handle_exact_32_byte_and_empty_boundaries() {
    rt::testing::check(|| {
        assert_eq!(last_slash_after_in(b"", 0, 0), 0);
        assert_eq!(last_slash_after_in(b"abc/", 0, 4), 4);
        assert_eq!(
            last_slash_after_in(b"/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", 0, 32),
            1
        );
        assert_eq!(
            last_slash_after_in(b"x/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", 0, 34),
            2
        );
        assert_eq!(
            last_slash_after_in(b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", 0, 32),
            0
        );
        let empty: Index = Index::empty();
        assert!(empty.sorted && empty.list("src", Options::all()).is_empty());
        Ok(())
    });
}

#[test]
fn include_oids_extracts_sha_1_and_sha_256_entry_oids_mtime_ns_find_and_has_dir_prefix() {
    rt::testing::check(|| {
        // Build a v2 SHA-1 buffer with explicit non-zero OID and mtime_ns
        let raw_oid: [u8; 20] = [
            0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66,
            0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC,
        ];
        let mut rec: Vec<u8> = Vec::new();
        push_be32(&mut rec, 0); // ctime_s
        push_be32(&mut rec, 0); // ctime_ns
        push_be32(&mut rec, 1700000001); // mtime_s
        push_be32(&mut rec, 123456789); // mtime_ns
        push_be32(&mut rec, 0); // dev
        push_be32(&mut rec, 0); // ino
        push_be32(&mut rec, 0x81A4); // mode 100644
        push_be32(&mut rec, 0); // uid
        push_be32(&mut rec, 0); // gid
        push_be32(&mut rec, 42); // size
        for &b in raw_oid.iter() {
            rec.push(b);
        }
        let flags: u16 = flags_for(9, 0, false);
        rec.push((flags >> 8u16) as u8);
        rec.push((flags & 0xFF) as u8);
        rec.extend_from_slice(b"src/a.txt");
        rec.push(0);
        while rec.len() as u64 % 8 != 0 {
            rec.push(0);
        }
        let mut buf: Vec<u8> = index_header(1, 2);
        buf.extend_from_slice(&rec);
        let sum: [u8; 20] = rt::crypto::sha1(&buf);
        for &b in sum.iter() {
            buf.push(b);
        }
        // Default parse skips OID slab
        let ix_light: Index = parse(&buf)?;
        assert_eq!(ix_light.len(), 1);
        assert!(matches!(ix_light.entry_oid(0), None));
        assert!(matches!(ix_light.entry_mtime_ns(0), None));
        // With OIDs captures exact OID and mtime_ns
        let ix: Index = parse_with(&buf, Options::with_oids())?;
        assert_eq!(ix.len(), 1);
        let Some(oid) = ix.entry_oid(0) else {
            assert!(false);
            return Ok(());
        };
        assert!(oid == crate::git::Oid::from_sha1(raw_oid));
        assert!(ix.entry_mtime_ns(0) == Some(123456789));
        assert!(ix.find(b"src/a.txt") == Some(0));
        assert!(matches!(ix.find(b"src/b.txt"), None));
        assert!(ix.has_dir_prefix(b"src"));
        assert!(!ix.has_dir_prefix(b"sr"));
        assert!(!ix.has_dir_prefix(b"other"));
        // Build a v2 SHA-256 buffer with explicit non-zero 32-byte OID and mtime_ns
        let raw_oid32: [u8; 32] = [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF, 0x10, 0x32, 0x54, 0x76, 0x98, 0xBA,
            0xDC, 0xFE, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66,
            0x77, 0x88, 0x99, 0x00,
        ];
        let mut rec256: Vec<u8> = Vec::new();
        push_be32(&mut rec256, 0); // ctime_s
        push_be32(&mut rec256, 0); // ctime_ns
        push_be32(&mut rec256, 1700000002); // mtime_s
        push_be32(&mut rec256, 987654321); // mtime_ns
        push_be32(&mut rec256, 0); // dev
        push_be32(&mut rec256, 0); // ino
        push_be32(&mut rec256, 0x81A4); // mode 100644
        push_be32(&mut rec256, 0); // uid
        push_be32(&mut rec256, 0); // gid
        push_be32(&mut rec256, 77); // size
        for &b in raw_oid32.iter() {
            rec256.push(b);
        }
        let flags256: u16 = flags_for(13, 0, false);
        rec256.push((flags256 >> 8u16) as u8);
        rec256.push((flags256 & 0xFF) as u8);
        rec256.extend_from_slice(b"src/sub/c.txt");
        rec256.push(0);
        while rec256.len() as u64 % 8 != 0 {
            rec256.push(0);
        }
        let mut buf256: Vec<u8> = index_header(1, 2);
        buf256.extend_from_slice(&rec256);
        let sum256: [u8; 32] = rt::crypto::sha256(&buf256);
        for &b in sum256.iter() {
            buf256.push(b);
        }
        // SHA-256 default parse skips the OID and mtime slabs
        let ix256_light: Index = parse_with(
            &buf256,
            Options {
                object: crate::git::ObjectFormat::Sha256,
                stages: StagePolicy::Stage0,
                include_intent_to_add: true,
                include_skip_worktree: true,
                include_oids: false,
            },
        )?;
        assert_eq!(ix256_light.len(), 1);
        assert!(ix256_light.object == crate::git::ObjectFormat::Sha256);
        assert!(matches!(ix256_light.entry_oid(0), None));
        assert!(matches!(ix256_light.entry_mtime_ns(0), None));
        // SHA-256 with OIDs captures the exact 32-byte OID and mtime_ns
        let ix256: Index = parse_with(
            &buf256,
            Options {
                object: crate::git::ObjectFormat::Sha256,
                include_oids: true,
                stages: StagePolicy::Stage0,
                include_intent_to_add: true,
                include_skip_worktree: true,
            },
        )?;
        assert_eq!(ix256.len(), 1);
        let Some(oid256) = ix256.entry_oid(0) else {
            assert!(false);
            return Ok(());
        };
        assert!(oid256 == crate::git::Oid::from_sha256(raw_oid32));
        assert!(ix256.entry_mtime_ns(0) == Some(987654321));
        assert!(ix256.find(b"src/sub/c.txt") == Some(0));
        assert!(matches!(ix256.find(b"src/a.txt"), None));
        assert!(ix256.has_dir_prefix(b"src/sub"));
        assert!(ix256.has_dir_prefix(b"src"));
        assert!(!ix256.has_dir_prefix(b"src/su"));
        assert!(!ix256.has_dir_prefix(b"other"));
        Ok(())
    });
}

#[test]
fn tree_cache_tree_extension_parses_valid_and_invalidated_nodes_when_include_oids_is_true_ignores_malformed_tree_safely()
 {
    rt::testing::check(|| {
        // Build a v2 SHA-1 index with 2 entries: a/x.txt and b/y.txt
        let raw_oid_a: [u8; 20] = [0x11; 20];
        let raw_oid_b: [u8; 20] = [0x22; 20];
        let root_tree: [u8; 20] = [0xAA; 20];
        let sub_a_tree: [u8; 20] = [0xBB; 20];
        let sub_b_tree: [u8; 20] = [0xCC; 20];
        let mut buf: Vec<u8> = index_header(2, 2);
        buf.extend_from_slice(&record(
            "a/x.txt",
            10,
            0x81A4,
            1,
            flags_for(7, 0, false),
            0,
            false,
        ));
        buf.extend_from_slice(&record(
            "b/y.txt",
            10,
            0x81A4,
            1,
            flags_for(7, 0, false),
            0,
            false,
        ));
        // Valid TREE extension: root "" (2 entries, 2 subtrees, root_tree), "a" (1, 0, sub_a_tree), "b" (-1 invalidated, 0)
        let mut tree_ext: Vec<u8> = Vec::new();
        tree_ext.push(0);
        tree_ext.extend_from_slice(b"2 2\n");
        for &b in root_tree.iter() {
            tree_ext.push(b);
        }
        tree_ext.extend_from_slice(b"a");
        tree_ext.push(0);
        tree_ext.extend_from_slice(b"1 0\n");
        for &b in sub_a_tree.iter() {
            tree_ext.push(b);
        }
        tree_ext.extend_from_slice(b"b");
        tree_ext.push(0);
        tree_ext.extend_from_slice(b"-1 0\n");
        let mut full: Vec<u8> = Vec::new();
        full.extend_from_slice(&buf);
        full.extend_from_slice(b"TREE");
        push_be32(&mut full, tree_ext.len() as u64 as u32);
        full.extend_from_slice(&tree_ext);
        let sum: [u8; 20] = rt::crypto::sha1(&full);
        for &b in sum.iter() {
            full.push(b);
        }
        // Default (include_oids=false) skips cache_tree completely
        let ix_light: Index = parse(&full)?;
        assert!(matches!(ix_light.cache_tree().root(), None));
        // With include_oids=true, valid root and subdir "a" resolve; invalidated "b" returns None
        let ix: Index = parse_with(&full, Options::with_oids())?;
        let ct: CacheTree = ix.cache_tree();
        assert!(ct.root() == Some((2, crate::git::Oid::from_sha1(root_tree))));
        assert!(ct.find(b"a") == Some((1, crate::git::Oid::from_sha1(sub_a_tree))));
        assert!(matches!(ct.find(b"b"), None));
        assert!(matches!(ct.find(b"missing"), None));
        // Truncated/malformed optional TREE extension must NOT fail index parsing; falls back to empty cache_tree
        let mut bad_full: Vec<u8> = Vec::new();
        bad_full.extend_from_slice(&buf);
        bad_full.extend_from_slice(b"TREE");
        push_be32(&mut bad_full, 5);
        bad_full.extend_from_slice(b"\0");
        bad_full.extend_from_slice(b"2 2\n"); // missing 20-byte OID
        let sum2: [u8; 20] = rt::crypto::sha1(&bad_full);
        for &b in sum2.iter() {
            bad_full.push(b);
        }
        let ix_bad: Index = parse_with(&bad_full, Options::with_oids())?;
        assert_eq!(ix_bad.len(), 2);
        assert!(matches!(ix_bad.cache_tree().root(), None));
        let _ = raw_oid_a;
        let _ = raw_oid_b;
        let _ = sub_b_tree;
        Ok(())
    });
}

#[test]
fn cache_tree_rejects_oversized_paths_cumulative_byte_bombs_and_duplicate_siblings() {
    rt::testing::check(|| {
        // 1. Single segment one byte past MAX_PATH -> rejected.
        let mut ext1: Vec<u8> = Vec::new();
        ext1.push(0);
        ext1.extend_from_slice(b"-1 1\n");
        for _ in 0u64..4097 {
            ext1.push(b'a');
        }
        ext1.push(0);
        ext1.extend_from_slice(b"-1 0\n");
        assert_eq!(
            parse_cache_tree(&ext1, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        // 2. parent (2048) + "/" + child (2047) == MAX_PATH is accepted.
        let mut ext2: Vec<u8> = Vec::new();
        ext2.push(0);
        ext2.extend_from_slice(b"-1 1\n");
        for _ in 0u64..2048 {
            ext2.push(b'a');
        }
        ext2.push(0);
        ext2.extend_from_slice(b"-1 1\n");
        for _ in 0u64..2047 {
            ext2.push(b'b');
        }
        ext2.push(0);
        ext2.extend_from_slice(b"-1 0\n");
        let ct2: Vec<CacheTreeEntry> = parse_cache_tree(&ext2, crate::git::ObjectFormat::Sha1);
        assert_eq!(ct2.len() as u64, 3);
        assert_eq!(ct2[2].path.len() as u64, 4096);
        // 3. parent (2048) + "/" + child (2048) == MAX_PATH + 1 is rejected.
        let mut ext3: Vec<u8> = Vec::new();
        ext3.push(0);
        ext3.extend_from_slice(b"-1 1\n");
        for _ in 0u64..2048 {
            ext3.push(b'a');
        }
        ext3.push(0);
        ext3.extend_from_slice(b"-1 1\n");
        for _ in 0u64..2048 {
            ext3.push(b'b');
        }
        ext3.push(0);
        ext3.extend_from_slice(b"-1 0\n");
        assert_eq!(
            parse_cache_tree(&ext3, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        // 4. Invalid UTF-8 bytes are rejected directly before decoding.
        let mut ext4: Vec<u8> = Vec::new();
        ext4.push(0);
        ext4.extend_from_slice(b"-1 1\n");
        for _ in 0u64..2000 {
            ext4.push(0x80);
        }
        ext4.push(0);
        ext4.extend_from_slice(b"-1 0\n");
        assert_eq!(
            parse_cache_tree(&ext4, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        // 5. Many children share a long parent: expansion exceeds the cumulative byte budget.
        let mut ext5: Vec<u8> = Vec::new();
        ext5.push(0);
        ext5.extend_from_slice(b"-1 1\n");
        for _ in 0u64..2000 {
            ext5.push(b'a');
        }
        ext5.push(0);
        ext5.extend_from_slice(b"-1 200\n");
        for i in 0u64..200 {
            ext5.push(b'c');
            ext5.push(b'0' + (i / 100) as u8);
            ext5.push(b'0' + ((i / 10) % 10) as u8);
            ext5.push(b'0' + (i % 10) as u8);
            ext5.push(0);
            ext5.extend_from_slice(b"-1 0\n");
        }
        assert_eq!(
            parse_cache_tree(&ext5, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        // 6a. Exact duplicate siblings are rejected.
        let mut ext6a: Vec<u8> = Vec::new();
        ext6a.push(0);
        ext6a.extend_from_slice(b"-1 2\n");
        ext6a.push(b'a');
        ext6a.push(0);
        ext6a.extend_from_slice(b"-1 0\n");
        ext6a.push(b'a');
        ext6a.push(0);
        ext6a.extend_from_slice(b"-1 0\n");
        assert_eq!(
            parse_cache_tree(&ext6a, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        // 6b. Invalid UTF-8 siblings are rejected before decoding.
        let mut ext6b: Vec<u8> = Vec::new();
        ext6b.push(0);
        ext6b.extend_from_slice(b"-1 2\n");
        ext6b.push(b'a');
        ext6b.push(0x80);
        ext6b.push(0);
        ext6b.extend_from_slice(b"-1 0\n");
        ext6b.push(b'a');
        ext6b.push(0x81);
        ext6b.push(0);
        ext6b.extend_from_slice(b"-1 0\n");
        assert_eq!(
            parse_cache_tree(&ext6b, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        // 6c. Out-of-order duplicate siblings are caught after sorting.
        let mut ext6c: Vec<u8> = Vec::new();
        ext6c.push(0);
        ext6c.extend_from_slice(b"-1 3\n");
        ext6c.push(b'b');
        ext6c.push(0);
        ext6c.extend_from_slice(b"-1 0\n");
        ext6c.push(b'a');
        ext6c.push(0);
        ext6c.extend_from_slice(b"-1 0\n");
        ext6c.push(b'a');
        ext6c.push(0);
        ext6c.extend_from_slice(b"-1 0\n");
        assert_eq!(
            parse_cache_tree(&ext6c, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        // 7. Valid unsorted siblings still sort and are accepted.
        let mut ext7: Vec<u8> = Vec::new();
        ext7.push(0);
        ext7.extend_from_slice(b"-1 2\n");
        ext7.push(b'b');
        ext7.push(0);
        ext7.extend_from_slice(b"-1 0\n");
        ext7.push(b'a');
        ext7.push(0);
        ext7.extend_from_slice(b"-1 0\n");
        let ct7: Vec<CacheTreeEntry> = parse_cache_tree(&ext7, crate::git::ObjectFormat::Sha1);
        assert_eq!(ct7.len() as u64, 3);
        assert!(matches!(ct7[1].path.as_str().cmp("a"), Ordering::Equal));
        assert!(matches!(ct7[2].path.as_str().cmp("b"), Ordering::Equal));
        Ok(())
    });
}

#[test]
fn summary_flags_populate_without_include_oids_across_v2_v3_and_v4() {
    rt::testing::check(|| {
        // Plain v2 index: only regular stage-0 files carry no summary flags.
        let mut plain: Vec<u8> = index_header(2, 2);
        plain.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        plain.extend_from_slice(&record(
            "b.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        push_checksum(&mut plain, 20);
        assert_summary(&parse(&plain)?, false, false, false);
        assert_summary(
            &parse_with(&plain, Options::with_oids())?,
            false,
            false,
            false,
        );
        // v3 index with a regular file, all three conflict stages, an intent-to-add entry, and a gitlink.
        let mut v3: Vec<u8> = index_header(6, 3);
        v3.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        v3.extend_from_slice(&record(
            "b.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 1, false),
            0,
            false,
        ));
        v3.extend_from_slice(&record(
            "b.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 2, false),
            0,
            false,
        ));
        v3.extend_from_slice(&record(
            "b.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 3, false),
            0,
            false,
        ));
        v3.extend_from_slice(&record(
            "c.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, true),
            EXT_INTENT_TO_ADD,
            true,
        ));
        v3.extend_from_slice(&record(
            "d.git",
            1,
            MODE_GITLINK,
            0,
            flags_for(5, 0, false),
            0,
            false,
        ));
        push_checksum(&mut v3, 20);
        // Stage0 drops the conflict stages but still reports ITA and gitlinks.
        assert_summary(&parse(&v3)?, false, true, true);
        assert_summary(&parse_with(&v3, Options::default())?, false, true, true);
        assert_summary(&parse_with(&v3, Options::with_oids())?, false, true, true);
        assert_summary(
            &parse_with(
                &v3,
                Options {
                    include_intent_to_add: false,
                    stages: StagePolicy::Stage0,
                    include_skip_worktree: true,
                    object: crate::git::ObjectFormat::Auto,
                    include_oids: false,
                },
            )?,
            false,
            false,
            true,
        );
        // All keeps the conflict stages, so conflicts is true.
        assert_summary(&parse_with(&v3, Options::all())?, true, true, true);
        assert_summary(
            &parse_with(&v3, Options::all_with_oids())?,
            true,
            true,
            true,
        );
        // v2 index with a conflict stage and a gitlink.
        let mut v2: Vec<u8> = index_header(3, 2);
        v2.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        v2.extend_from_slice(&record(
            "b.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 2, false),
            0,
            false,
        ));
        v2.extend_from_slice(&record(
            "c.git",
            1,
            MODE_GITLINK,
            0,
            flags_for(5, 0, false),
            0,
            false,
        ));
        push_checksum(&mut v2, 20);
        assert_summary(&parse(&v2)?, false, false, true);
        assert_summary(&parse_with(&v2, Options::with_oids())?, false, false, true);
        assert_summary(&parse_with(&v2, Options::all())?, true, false, true);
        assert_summary(
            &parse_with(&v2, Options::all_with_oids())?,
            true,
            false,
            true,
        );
        // v4 prefix-compressed index with a regular file, a stage-2 conflict, an ITA entry, and a gitlink.
        let mut v4: Vec<u8> = index_header(4, 4);
        v4.extend_from_slice(&record_v4(
            0,
            "dir/a.txt",
            1,
            0x81A4,
            1,
            flags_for(9, 0, false),
        ));
        v4.extend_from_slice(&record_v4(5, "b.txt", 1, 0x81A4, 1, flags_for(9, 2, false)));
        v4.extend_from_slice(&record_v4_flags_ext(
            5,
            "c.txt",
            1,
            0x81A4,
            1,
            flags_for(9, 0, true),
            EXT_INTENT_TO_ADD,
        ));
        v4.extend_from_slice(&record_v4_flags_ext(
            5,
            "d.git",
            1,
            MODE_GITLINK,
            0,
            flags_for(9, 0, false),
            0,
        ));
        push_checksum(&mut v4, 20);
        let ix4_stage0: Index = parse(&v4)?;
        assert_eq!(ix4_stage0.len(), 3);
        assert_summary(&ix4_stage0, false, true, true);
        assert_summary(&parse_with(&v4, Options::with_oids())?, false, true, true);
        let ix4_all: Index = parse_with(&v4, Options::all())?;
        assert_eq!(ix4_all.len(), 4);
        assert_summary(&ix4_all, true, true, true);
        assert_summary(
            &parse_with(&v4, Options::all_with_oids())?,
            true,
            true,
            true,
        );
        // Many plain v2 entries plus a gitlink exercise the SIMD fast path parse_v23_run_h.
        let mut many: Vec<u8> = index_header(12, 2);
        for i in 0u64..11 {
            let name: Str = rt::text(&[&"f", &i, &".txt"]);
            many.extend_from_slice(&record(
                &name,
                1,
                0x81A4,
                1,
                flags_for(name.len() as u64, 0, false),
                0,
                false,
            ));
        }
        many.extend_from_slice(&record(
            "z.git",
            1,
            MODE_GITLINK,
            0,
            flags_for(5, 0, false),
            0,
            false,
        ));
        push_checksum(&mut many, 20);
        let ix_many: Index = parse(&many)?;
        assert_eq!(ix_many.len(), 12);
        assert_summary(&ix_many, false, false, true);
        assert_summary(
            &parse_with(&many, Options::with_oids())?,
            false,
            false,
            true,
        );
        Ok(())
    });
}

#[test]
fn cache_tree_rejects_dot_segments_and_invalid_utf_8_while_keeping_valid_utf_8() {
    rt::testing::check(|| {
        // Single short invalid UTF-8 segment.
        let mut bad_short: Vec<u8> = Vec::new();
        bad_short.push(0);
        bad_short.extend_from_slice(b"-1 1\n");
        bad_short.extend_from_slice(b"a\x80");
        bad_short.push(0);
        bad_short.extend_from_slice(b"-1 0\n");
        assert_eq!(
            parse_cache_tree(&bad_short, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        // Overlong UTF-8 and truncated multi-byte sequence.
        let mut overlong: Vec<u8> = Vec::new();
        overlong.push(0);
        overlong.extend_from_slice(b"-1 1\n");
        overlong.extend_from_slice(b"\xC0\xAF");
        overlong.push(0);
        overlong.extend_from_slice(b"-1 0\n");
        assert_eq!(
            parse_cache_tree(&overlong, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        let mut truncated: Vec<u8> = Vec::new();
        truncated.push(0);
        truncated.extend_from_slice(b"-1 1\n");
        truncated.extend_from_slice(b"\xC3");
        truncated.push(0);
        truncated.extend_from_slice(b"-1 0\n");
        assert_eq!(
            parse_cache_tree(&truncated, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        // Invalid UTF-8 sibling cannot collide with a literal U+FFFD name.
        let mut collide: Vec<u8> = Vec::new();
        collide.push(0);
        collide.extend_from_slice(b"-1 2\n");
        collide.extend_from_slice(b"a\x80");
        collide.push(0);
        collide.extend_from_slice(b"-1 0\n");
        collide.extend_from_slice("a\u{FFFD}".as_bytes());
        collide.push(0);
        collide.extend_from_slice(b"-1 0\n");
        assert_eq!(
            parse_cache_tree(&collide, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        // "." at depth 1 and depth 2.
        let mut dot1: Vec<u8> = Vec::new();
        dot1.push(0);
        dot1.extend_from_slice(b"-1 1\n");
        dot1.extend_from_slice(b".");
        dot1.push(0);
        dot1.extend_from_slice(b"-1 0\n");
        assert_eq!(
            parse_cache_tree(&dot1, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        let mut dot2: Vec<u8> = Vec::new();
        dot2.push(0);
        dot2.extend_from_slice(b"-1 1\n");
        dot2.extend_from_slice(b"a");
        dot2.push(0);
        dot2.extend_from_slice(b"-1 1\n");
        dot2.extend_from_slice(b".");
        dot2.push(0);
        dot2.extend_from_slice(b"-1 0\n");
        assert_eq!(
            parse_cache_tree(&dot2, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        // ".." at depth 1 and depth 2.
        let mut dotdot1: Vec<u8> = Vec::new();
        dotdot1.push(0);
        dotdot1.extend_from_slice(b"-1 1\n");
        dotdot1.extend_from_slice(b"..");
        dotdot1.push(0);
        dotdot1.extend_from_slice(b"-1 0\n");
        assert_eq!(
            parse_cache_tree(&dotdot1, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        let mut dotdot2: Vec<u8> = Vec::new();
        dotdot2.push(0);
        dotdot2.extend_from_slice(b"-1 1\n");
        dotdot2.extend_from_slice(b"a");
        dotdot2.push(0);
        dotdot2.extend_from_slice(b"-1 1\n");
        dotdot2.extend_from_slice(b"..");
        dotdot2.push(0);
        dotdot2.extend_from_slice(b"-1 0\n");
        assert_eq!(
            parse_cache_tree(&dotdot2, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        // ".." on an invalidated or valid node is rejected too.
        let valid_oid: [u8; 20] = [0x33; 20];
        let mut dotdot_valid: Vec<u8> = Vec::new();
        dotdot_valid.push(0);
        dotdot_valid.extend_from_slice(b"1 1\n");
        for &b in valid_oid.iter() {
            dotdot_valid.push(b);
        }
        dotdot_valid.extend_from_slice(b"..");
        dotdot_valid.push(0);
        dotdot_valid.extend_from_slice(b"1 0\n");
        for &b in valid_oid.iter() {
            dotdot_valid.push(b);
        }
        assert_eq!(
            parse_cache_tree(&dotdot_valid, crate::git::ObjectFormat::Sha1).len() as u64,
            0
        );
        // Valid dot-bearing names and multi-byte UTF-8 survive with exact paths.
        let ok_oid: [u8; 20] = [0x44; 20];
        let mut valid: Vec<u8> = Vec::new();
        valid.push(0);
        valid.extend_from_slice(b"-1 4\n");
        valid.extend_from_slice(b".hidden");
        valid.push(0);
        valid.extend_from_slice(b"1 0\n");
        for &b in ok_oid.iter() {
            valid.push(b);
        }
        valid.extend_from_slice(b"..a");
        valid.push(0);
        valid.extend_from_slice(b"1 0\n");
        for &b in ok_oid.iter() {
            valid.push(b);
        }
        valid.extend_from_slice(b"a.");
        valid.push(0);
        valid.extend_from_slice(b"1 0\n");
        for &b in ok_oid.iter() {
            valid.push(b);
        }
        valid.extend_from_slice(b"caf\xC3\xA9");
        valid.push(0);
        valid.extend_from_slice(b"1 0\n");
        for &b in ok_oid.iter() {
            valid.push(b);
        }
        let entries: Vec<CacheTreeEntry> = parse_cache_tree(&valid, crate::git::ObjectFormat::Sha1);
        assert_eq!(entries.len() as u64, 5);
        assert!(matches!(entries[0].path.as_str().cmp(""), Ordering::Equal));
        assert!(matches!(
            entries[1].path.as_str().cmp("..a"),
            Ordering::Equal
        ));
        assert!(matches!(
            entries[2].path.as_str().cmp(".hidden"),
            Ordering::Equal
        ));
        assert!(matches!(
            entries[3].path.as_str().cmp("a."),
            Ordering::Equal
        ));
        assert!(matches!(
            entries[4].path.as_str().cmp("caf\u{e9}"),
            Ordering::Equal
        ));
        let ct: CacheTree = CacheTree { nodes: entries };
        let want_oid: crate::git::Oid = crate::git::Oid::from_sha1(ok_oid);
        assert!(ct.find(b"..a") == Some((1, want_oid)));
        assert!(ct.find(b".hidden") == Some((1, want_oid)));
        assert!(ct.find(b"a.") == Some((1, want_oid)));
        assert!(ct.find(b"caf\xC3\xA9") == Some((1, want_oid)));
        // Index.cache_tree falls back to empty without failing parse when TREE carries a bad segment.
        let mut base_ix: Vec<u8> = index_header(1, 2);
        base_ix.extend_from_slice(&record(
            "a.txt",
            1,
            0x81A4,
            1,
            flags_for(5, 0, false),
            0,
            false,
        ));
        let mut bad_tree_dot: Vec<u8> = Vec::new();
        bad_tree_dot.push(0);
        bad_tree_dot.extend_from_slice(b"1 1\n");
        for &b in ok_oid.iter() {
            bad_tree_dot.push(b);
        }
        bad_tree_dot.extend_from_slice(b"..");
        bad_tree_dot.push(0);
        bad_tree_dot.extend_from_slice(b"1 0\n");
        for &b in ok_oid.iter() {
            bad_tree_dot.push(b);
        }
        let mut full_dot: Vec<u8> = Vec::new();
        full_dot.extend_from_slice(&base_ix);
        full_dot.extend_from_slice(&extension("TREE", &bad_tree_dot));
        push_checksum(&mut full_dot, 20);
        let ix_dot: Index = parse_with(&full_dot, Options::with_oids())?;
        assert_eq!(ix_dot.len(), 1);
        let ct_dot: CacheTree = ix_dot.cache_tree();
        assert!(matches!(ct_dot.root(), None));
        assert!(matches!(ct_dot.find(b".."), None));
        let mut bad_tree_utf8: Vec<u8> = Vec::new();
        bad_tree_utf8.push(0);
        bad_tree_utf8.extend_from_slice(b"1 1\n");
        for &b in ok_oid.iter() {
            bad_tree_utf8.push(b);
        }
        bad_tree_utf8.extend_from_slice(b"a\x80");
        bad_tree_utf8.push(0);
        bad_tree_utf8.extend_from_slice(b"1 0\n");
        for &b in ok_oid.iter() {
            bad_tree_utf8.push(b);
        }
        let mut full_utf8: Vec<u8> = Vec::new();
        full_utf8.extend_from_slice(&base_ix);
        full_utf8.extend_from_slice(&extension("TREE", &bad_tree_utf8));
        push_checksum(&mut full_utf8, 20);
        let ix_utf8: Index = parse_with(&full_utf8, Options::with_oids())?;
        assert_eq!(ix_utf8.len(), 1);
        let ct_utf8: CacheTree = ix_utf8.cache_tree();
        assert!(matches!(ct_utf8.root(), None));
        assert!(matches!(ct_utf8.find(b"a\x80"), None));
        Ok(())
    });
}
