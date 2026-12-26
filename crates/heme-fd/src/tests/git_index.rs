//! `pkg/git/index/index_tests.blood`: the index decoder and the search for a repository.

use super::support::*;
use super::tracked::trk_write;
use crate::git::index::{
    self, EXT_INTENT_TO_ADD, EXT_SKIP_WORKTREE, Entry, Error, FLAG_EXTENDED, FLAG_NAME_MASK,
    FLAG_STAGE_SHIFT, Hash, Index, Listed, MAX_INDEX_BYTES, MAX_PATH_SLAB_BYTES, MODE_DIR, Options,
    after_last_slash, check_path, is_safe,
};
use crate::git::{self, MAX_POINTER_BYTES, Refusal, is_real_dir_below, prefix_below};
use std::process::Output;

/// A regular file with the mode 0644.
const FILE: u32 = 0o100_644;

/// Blood's default options, which leave out the paths of a merge conflict.
fn default_options() -> Options {
    Options {
        only_merged: true,
        ..Options::all()
    }
}

fn index_header(count: u32, version: u32) -> Vec<u8> {
    [b"DIRC", &version.to_be_bytes()[..], &count.to_be_bytes()].concat()
}

/// The ten words of metadata and an object name of zeros.
fn stat_words(mtime_s: u32, mode: u32, size: u32, oid_len: usize) -> Vec<u8> {
    let words = [0, 0, mtime_s, 0, 0, 0, mode, 0, 0, size];
    let mut out: Vec<u8> = words.iter().flat_map(|word| word.to_be_bytes()).collect();
    out.resize(out.len() + oid_len, 0);
    out
}

fn flags_for(path_len: usize, stage: u16, extended: bool) -> u16 {
    let hint = (path_len as u16).min(FLAG_NAME_MASK);
    hint | stage << FLAG_STAGE_SHIFT | if extended { FLAG_EXTENDED } else { 0 }
}

/// An entry of version 2 or 3, padded to eight bytes. `extended` is the second word of flags.
fn plain_record(
    path: impl AsRef<[u8]>,
    oid_len: usize,
    [mtime_s, mode, size]: [u32; 3],
    flags: u16,
    extended: Option<u16>,
) -> Vec<u8> {
    let mut out = stat_words(mtime_s, mode, size, oid_len);
    out.extend(flags.to_be_bytes());
    out.extend(extended.into_iter().flat_map(u16::to_be_bytes));
    out.extend_from_slice(path.as_ref());
    out.resize(out.len() / 8 * 8 + 8, 0);
    out
}

fn record(
    path: impl AsRef<[u8]>,
    mtime_s: u32,
    mode: u32,
    size: u32,
    flags: u16,
    extended: u16,
    has_extended: bool,
) -> Vec<u8> {
    let extended = has_extended.then_some(extended);
    plain_record(path, 20, [mtime_s, mode, size], flags, extended)
}

fn record_sha256(path: &str, mtime_s: u32, mode: u32, size: u32, flags: u16) -> Vec<u8> {
    plain_record(path, 32, [mtime_s, mode, size], flags, None)
}

/// Git's number for the bytes that version 4 drops.
fn varint(mut value: usize) -> Vec<u8> {
    let mut out = vec![(value & 127) as u8];
    value >>= 7;
    while value > 0 {
        value -= 1;
        out.push(128 | (value & 127) as u8);
        value >>= 7;
    }
    out.reverse();
    out
}

/// An entry of version 4, with a second word of flags when `flags` announces one.
fn folded_record(
    strip: usize,
    suffix: impl AsRef<[u8]>,
    [mtime_s, mode, size]: [u32; 3],
    flags: u16,
    extended: u16,
) -> Vec<u8> {
    let mut out = stat_words(mtime_s, mode, size, 20);
    out.extend(flags.to_be_bytes());
    if flags & FLAG_EXTENDED != 0 {
        out.extend(extended.to_be_bytes());
    }
    out.extend(varint(strip));
    out.extend_from_slice(suffix.as_ref());
    out.push(0);
    out
}

fn record_v4(
    strip: usize,
    suffix: impl AsRef<[u8]>,
    mtime_s: u32,
    mode: u32,
    size: u32,
    flags: u16,
) -> Vec<u8> {
    folded_record(strip, suffix, [mtime_s, mode, size], flags, 0)
}

fn record_v4_ext(strip: usize, suffix: &str, flags: u16, extended: u16) -> Vec<u8> {
    folded_record(strip, suffix, [1, FILE, 1], flags, extended)
}

fn record_v4_mode_ext(strip: usize, suffix: &str, len: usize, mode: u32, extended: u16) -> Vec<u8> {
    folded_record(
        strip,
        suffix,
        [1, mode, 0],
        flags_for(len, 0, true),
        extended,
    )
}

/// A sparse directory of version 4.
fn record_v4_sparse(strip: usize, suffix: &str, len: usize) -> Vec<u8> {
    record_v4_mode_ext(strip, suffix, len, MODE_DIR, EXT_SKIP_WORKTREE)
}

/// Appends the checksum of what is there, `width` bytes long.
fn push_checksum(out: &mut Vec<u8>, width: usize) {
    let hash = if width == 32 {
        Hash::Sha256
    } else {
        Hash::Sha1
    };
    let digest = hash.digest(out);
    out.extend_from_slice(&digest);
}

fn signature(text: &str) -> u32 {
    u32::from_be_bytes(text.as_bytes().try_into().unwrap())
}

fn extension(signature: &str, body: &[u8]) -> Vec<u8> {
    [
        signature.as_bytes(),
        &(body.len() as u32).to_be_bytes(),
        body,
    ]
    .concat()
}

/// Changes one bit of the last byte.
fn break_checksum(out: &mut [u8]) {
    *out.last_mut().unwrap() ^= 1;
}

fn parse_with(bytes: &[u8], options: Options) -> Index {
    index::parse_with(bytes.to_vec(), options).unwrap()
}

fn parse(bytes: &[u8]) -> Index {
    parse_with(bytes, default_options())
}

fn parse_err(bytes: &[u8]) -> Option<Error> {
    index::parse_with(bytes.to_vec(), default_options()).err()
}

/// The error when only the layout of one hash is tried.
fn parse_err_sized(bytes: &[u8], object: Option<Hash>) -> Option<Error> {
    index::parse_with(
        bytes.to_vec(),
        Options {
            object,
            ..default_options()
        },
    )
    .err()
}

fn entry_at(ix: &Index, i: usize) -> Entry {
    ix.entries[i]
}

fn path_at(ix: &Index, i: usize) -> String {
    text(ix.path(&ix.entries[i]))
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn entry_has_flag(ix: &Index, want: &str, flag: u16) -> bool {
    let mut entries = ix.entries.iter();
    entries.any(|e| ix.path(e) == want.as_bytes() && e.extended & flag != 0)
}

fn stage_count(ix: &Index, want: &str) -> usize {
    let mine = ix.entries.iter().filter(|e| ix.path(e) == want.as_bytes());
    mine.count()
}

fn listed<'i>(ix: &'i Index, prefix: &str, options: Options) -> Vec<Listed<'i>> {
    ix.list(prefix.as_bytes(), options).collect()
}

/// The listed paths as `git ls-files -z` writes them.
fn listed_z(ix: &Index, prefix: &str, options: Options) -> Vec<u8> {
    let items = listed(ix, prefix, options);
    items
        .iter()
        .flat_map(|item| [item.path, b"\0"].concat())
        .collect()
}

fn v4_pair_err(first: &[u8], second: &[u8], with_sdir: bool, with_link: bool) -> Option<Error> {
    let mut buf = index_header(2, 4);
    buf.extend_from_slice(first);
    buf.extend_from_slice(second);
    if with_sdir {
        buf.extend(extension("sdir", b""));
    }
    if with_link {
        buf.extend(extension("link", b""));
    }
    push_checksum(&mut buf, 20);
    parse_err(&buf)
}

fn single_entry_err(version: u32, entry: &[u8], with_sdir: bool, with_link: bool) -> Option<Error> {
    let mut buf = index_header(1, version);
    buf.extend_from_slice(entry);
    if with_sdir {
        buf.extend(extension("sdir", b""));
    }
    if with_link {
        buf.extend(extension("link", b""));
    }
    push_checksum(&mut buf, 20);
    parse_err(&buf)
}

/// The error of an index whose only entry and checksum are both wrong.
fn single_entry_bad_csum_err(version: u32, entry: &[u8]) -> Option<Error> {
    let mut buf = index_header(1, version);
    buf.extend_from_slice(entry);
    buf.extend(extension("sdir", b""));
    push_checksum(&mut buf, 20);
    break_checksum(&mut buf);
    parse_err_sized(&buf, Some(Hash::Sha1))
}

fn make_v4_triple(first: &[u8], second: &[u8], third: &[u8]) -> Vec<u8> {
    let mut buf = [&index_header(3, 4)[..], first, second, third].concat();
    push_checksum(&mut buf, 20);
    buf
}

/// A repository with its paths as text.
#[derive(Debug)]
struct Repo {
    git_dir: String,
    common_dir: String,
    prefix: String,
}

impl From<git::Repo> for Repo {
    fn from(repo: git::Repo) -> Repo {
        Repo {
            git_dir: text(&repo.git_dir),
            common_dir: text(&repo.common_dir),
            prefix: text(&repo.prefix),
        }
    }
}

fn resolve(start: impl AsRef<[u8]>) -> Repo {
    git::resolve(start.as_ref()).unwrap().into()
}

fn open_with(start: impl AsRef<[u8]>, options: Options) -> (Repo, Index) {
    let (repo, index) = git::open_with(start.as_ref(), options).unwrap();
    (repo.into(), index)
}

fn read_with(git_dir: &str, options: Options) -> Index {
    git::read_index(git_dir.as_bytes(), options).unwrap()
}

fn is_bad_gitfile<T>(result: Result<T, Refusal>) -> bool {
    matches!(result, Err(Refusal::Git(Error::BadGitFile)))
}

fn resolve_is_bad_gitfile(start: &str) -> bool {
    is_bad_gitfile(git::resolve(start.as_bytes()))
}

fn open_is_bad_gitfile(start: &str) -> bool {
    is_bad_gitfile(git::open_with(start.as_bytes(), Options::all()))
}

/// The code of the call that failed.
fn io_code<T>(result: Result<T, Refusal>) -> Option<i32> {
    match result {
        Err(Refusal::Io(e)) => e.raw_os_error(),
        _ => None,
    }
}

fn read_io_kind(git_dir: &str, options: Options) -> Option<i32> {
    io_code(git::read_index(git_dir.as_bytes(), options))
}

fn resolve_io_kind(start: &str) -> Option<i32> {
    io_code(git::resolve(start.as_bytes()))
}

/// The tracked paths under `start`, relative to it.
fn tracked_under(start: impl AsRef<[u8]>, options: Options) -> Vec<String> {
    let (repo, index) = open_with(&start, options);
    let items = listed(&index, &repo.prefix, options);
    items.iter().map(|item| text(item.path)).collect()
}

/// The paths as `git ls-files` writes them.
fn joined(paths: Vec<String>) -> String {
    paths.iter().map(|path| format!("{path}\n")).collect()
}

fn joined_z(paths: Vec<String>) -> Vec<u8> {
    paths
        .iter()
        .flat_map(|path| format!("{path}\0").into_bytes())
        .collect()
}

/// Folds `..` without following links, for paths that have none.
fn normalize(path: &str) -> String {
    text(&heme_walk::normalize_raw_path(path.as_bytes()))
}

fn git_run(dir: impl AsRef<str>, args: Words) -> Output {
    let program = std::env::var_os("GIT").unwrap_or_else(|| "git".into());
    std::process::Command::new(program)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["-C", dir.as_ref()])
        .args(args.iter().map(|arg| std::str::from_utf8(arg).unwrap()))
        .output()
        .unwrap()
}

/// What git prints when it succeeds, which it must.
#[track_caller]
fn git_bytes(dir: impl AsRef<str>, args: Words) -> Vec<u8> {
    let out = git_run(dir, args);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "git failed: {err}");
    out.stdout
}

#[track_caller]
fn git_ok(dir: impl AsRef<str>, args: Words) -> String {
    text(&git_bytes(dir, args))
}

fn commit_all(dir: impl AsRef<str>, message: &str) {
    git_ok(&dir, words!["add", "-A"]);
    commit(dir, &["-qm", message]);
}

fn commit(dir: impl AsRef<str>, args: &[&str]) {
    let who = [
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.com",
        "commit",
    ];
    let args = [&who[..], args].concat();
    git_ok(
        dir,
        args.iter().map(|arg| arg.as_bytes().to_vec()).collect(),
    );
}

/// A repository with `files` files in four directories.
fn seed_repo(repo: &str, files: usize) {
    git_ok(&repo, words!["init", "-q"]);
    for i in 0..files {
        trk_write(
            &repo,
            format!("dir{}/file{i}.txt", i % 4),
            &format!("body {i}\n"),
        );
    }
    commit_all(&repo, "seed");
}

/// Compares the paths with `git ls-files -z` in the index version `version`, at the root and in
/// the directory `dir`.
#[track_caller]
fn check_index_z(repo: &str, version: u32) {
    let version_text = version.to_string();
    git_ok(
        &repo,
        words!["update-index", "--index-version", version_text],
    );
    for (start, prefix) in [(repo.to_string(), ""), (join(repo, "dir"), "dir/")] {
        let (found, index) = open_with(&start, Options::all());
        assert_eq!((index.version, &found.prefix[..]), (version, prefix));
        let want = git_bytes(&start, words!["ls-files", "-z"]);
        assert_eq!(listed_z(&index, prefix, Options::all()), want);
        assert_eq!(joined_z(tracked_under(&start, Options::all())), want);
    }
}

fn make_fifo(path: &str) -> bool {
    let path = std::ffi::CString::new(path).unwrap();
    // SAFETY: `path` is NUL-terminated and outlives the call.
    unsafe { libc::mkfifo(path.as_ptr(), 0o600) == 0 }
}

/// a v2 index decodes paths, stat fields, mode and flags
#[test]
fn a_v2_index_decodes_paths_stat_fields_mode_and_flags() {
    let mut buf = index_header(2, 2);
    buf.extend(record(
        "a.txt",
        1_700_000_000,
        FILE,
        3,
        flags_for(5, 0, false),
        0,
        false,
    ));
    buf.extend(record(
        "dir/b.txt",
        1_700_000_001,
        FILE,
        9,
        flags_for(9, 0, false),
        0,
        false,
    ));
    push_checksum(&mut buf, 20);
    let ix = parse(&buf);
    assert!(ix.version == 2);
    assert!(ix.declared == 2);
    assert!(ix.entries.len() == 2);
    let first = entry_at(&ix, 0);
    assert!(path_at(&ix, 0) == "a.txt");
    assert!(path_at(&ix, 1) == "dir/b.txt");
    assert!(first.mtime_s == 1_700_000_000);
    assert!(first.size == 3);
    assert!(first.mode == FILE);
    assert!(first.flags >> FLAG_STAGE_SHIFT & 3 == 0);
    assert!(ix.entries.get(2).is_none());
}

/// a v3 index keeps the extended flags word and its intent-to-add and skip-worktree bits
#[test]
fn a_v3_index_keeps_the_extended_flags_word_and_its_intent_to_add_and_skip_worktree_bits() {
    let mut buf = index_header(3, 3);
    buf.extend(record(
        "plain.txt",
        1,
        FILE,
        1,
        flags_for(9, 0, false),
        0,
        false,
    ));
    buf.extend(record(
        "new.txt",
        2,
        FILE,
        2,
        flags_for(7, 0, true),
        EXT_INTENT_TO_ADD,
        true,
    ));
    buf.extend(record(
        "skip.txt",
        3,
        FILE,
        3,
        flags_for(8, 0, true),
        EXT_SKIP_WORKTREE,
        true,
    ));
    push_checksum(&mut buf, 20);
    let ix = parse(&buf);
    assert!(ix.version == 3);
    assert!(entry_has_flag(&ix, "new.txt", EXT_INTENT_TO_ADD));
    assert!(entry_has_flag(&ix, "skip.txt", EXT_SKIP_WORKTREE));
    assert!(!entry_has_flag(&ix, "plain.txt", EXT_INTENT_TO_ADD));
    let without_ita = parse_with(
        &buf,
        Options {
            include_intent_to_add: false,
            ..default_options()
        },
    );
    assert!(without_ita.entries.len() == 2);
    let without_skip = parse_with(
        &buf,
        Options {
            include_skip_worktree: false,
            ..default_options()
        },
    );
    assert!(without_skip.entries.len() == 2);
}

/// a v4 index rebuilds prefix-compressed paths, including a two-byte strip varint
#[test]
fn a_v4_index_rebuilds_prefix_compressed_paths_including_a_two_byte_strip_varint() {
    let mut long_a = "n".repeat(200);
    long_a.push_str("/a.txt");
    let mut buf = index_header(3, 4);
    buf.extend(record_v4(
        0,
        &long_a,
        10,
        FILE,
        1,
        flags_for(long_a.len(), 0, false),
    ));
    buf.extend(record_v4(
        long_a.len(),
        "z",
        11,
        FILE,
        2,
        flags_for(1, 0, false),
    ));
    buf.extend(record_v4(0, "zz", 12, FILE, 3, flags_for(3, 0, false)));
    push_checksum(&mut buf, 20);
    let ix = parse(&buf);
    assert!(ix.version == 4);
    assert!(path_at(&ix, 0) == long_a);
    assert!(path_at(&ix, 1) == "z");
    assert!(path_at(&ix, 2) == "zzz");
    assert!(entry_at(&ix, 2).size == 3);
}

/// v2 and v4 paths preserve arbitrary bytes and long prefix compression
#[test]
fn v2_and_v4_paths_preserve_arbitrary_bytes_and_long_prefix_compression() {
    let mut first = vec![];
    let mut i = 0;
    while i < 90 {
        first.push((0x80 + i % 32) as u8);
        i += 1;
    }
    let mut buf = index_header(3, 4);
    buf.extend(record_v4(
        0,
        &first,
        1,
        FILE,
        1,
        flags_for(first.len(), 0, false),
    ));
    let keep = 50;
    let mut suffix = vec![];
    i = 0;
    while i < 40 {
        suffix.push((0xA0 + i % 24) as u8);
        i += 1;
    }
    let mut second = vec![];
    second.extend_from_slice(first[0..keep].as_ref());
    second.extend_from_slice(&suffix);
    buf.extend(record_v4(
        first.len() - keep,
        suffix,
        2,
        FILE,
        2,
        flags_for(second.len(), 0, false),
    ));
    let mut seg = vec![];
    i = 0;
    while i < 70 {
        seg.push((0xC0 + i % 30) as u8);
        i += 1;
    }
    let mut third = vec![];
    third.extend_from_slice(&seg);
    third.push(b'/');
    third.extend_from_slice(&seg);
    buf.extend(record_v4(
        second.len(),
        &third,
        3,
        FILE,
        3,
        flags_for(third.len(), 0, false),
    ));
    push_checksum(&mut buf, 20);
    let ix = parse(&buf);
    assert!(ix.version == 4);
    assert!(ix.path(&ix.entries[0]) == first);
    assert!(ix.path(&ix.entries[1]) == second);
    assert!(ix.path(&ix.entries[2]) == third);
    let mut v2buf = index_header(1, 2);
    v2buf.extend(record(
        &third,
        1,
        FILE,
        4,
        flags_for(third.len(), 0, false),
        0,
        false,
    ));
    push_checksum(&mut v2buf, 20);
    let v2 = parse(&v2buf);
    assert!(v2.version == 2);
    assert!(v2.path(&v2.entries[0]) == third);
}

/// an optional extension is skipped and the SHA-1 checksum is found
#[test]
fn an_optional_extension_is_skipped_and_the_sha_1_checksum_is_found() {
    let mut buf = index_header(1, 2);
    buf.extend(record(
        "a.txt",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    buf.extend(extension("TREE", b""));
    push_checksum(&mut buf, 20);
    let ix = parse(&buf);
    assert!(ix.object == Hash::Sha1);
    assert!(ix.entries.len() == 1);
}

/// a SHA-256 index has 32-byte object names and a 32-byte checksum
#[test]
fn a_sha_256_index_has_32_byte_object_names_and_a_32_byte_checksum() {
    let mut buf = index_header(2, 2);
    buf.extend(record_sha256("a.txt", 1, FILE, 1, flags_for(5, 0, false)));
    buf.extend(record_sha256(
        "dir/b.txt",
        2,
        FILE,
        2,
        flags_for(9, 0, false),
    ));
    buf.extend(extension("TREE", b""));
    push_checksum(&mut buf, 32);
    // `Auto` finds the wider layout on its own, from the bytes alone.
    let ix = parse(&buf);
    assert!(ix.object == Hash::Sha256);
    assert!(ix.declared == 2);
    assert!(ix.entries.len() == 2);
    assert!(path_at(&ix, 1) == "dir/b.txt");
    assert!(entry_at(&ix, 1).size == 2);
    let forced = parse_with(
        &buf,
        Options {
            object: Some(Hash::Sha256),
            ..default_options()
        },
    );
    assert!(forced.entries.len() == 2);
    // The same bytes read as SHA-1 disagree with the 74-byte record layout, so they are refused
    // rather than decoded into entries with 20-byte object names.
    assert!(parse_err_sized(&buf, Some(Hash::Sha1)).is_some());
    // A 20-byte checksum on a 32-byte-object-name buffer is not a SHA-1 index either.
    let mut short_trailer = index_header(2, 2);
    short_trailer.extend(record_sha256("a.txt", 1, FILE, 1, flags_for(5, 0, false)));
    short_trailer.extend(record_sha256(
        "dir/b.txt",
        2,
        FILE,
        2,
        flags_for(9, 0, false),
    ));
    short_trailer.extend(extension("TREE", b""));
    push_checksum(&mut short_trailer, 20);
    assert!(parse_err_sized(&short_trailer, Some(Hash::Sha1)).is_some());
    assert!(parse_err_sized(&short_trailer, Some(Hash::Sha256)).is_some());
}

/// every malformed buffer becomes a typed error and no input traps
#[test]
fn every_malformed_buffer_becomes_a_typed_error_and_no_input_traps() {
    assert!(parse_err(b"") == Some(Error::TooShort(0)));
    let short = index_header(0, 2);
    assert!(parse_err(&short) == Some(Error::TooShort(12)));
    let mut bad_magic = index_header(0, 2);
    bad_magic[0] = b'X';
    push_checksum(&mut bad_magic, 20);
    assert!(parse_err(&bad_magic) == Some(Error::BadMagic));
    let mut v1 = index_header(0, 1);
    push_checksum(&mut v1, 20);
    assert!(parse_err(&v1) == Some(Error::UnsupportedVersion(1)));
    let mut v99 = index_header(0, 99);
    push_checksum(&mut v99, 20);
    assert!(parse_err(&v99) == Some(Error::UnsupportedVersion(99)));
    let mut impossible = index_header(0xFFFF_FFFF, 2);
    push_checksum(&mut impossible, 20);
    assert!(parse_err(&impossible) == Some(Error::Truncated(12)));
    let mut good = index_header(1, 2);
    good.extend(record(
        "a.txt",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    push_checksum(&mut good, 20);
    assert!(parse_err(&good[0..good.len() - 10]) == Some(Error::Truncated(12)));
    let mut ext_in_v2 = index_header(1, 2);
    ext_in_v2.extend(record("a", 1, FILE, 1, flags_for(1, 0, true), 0, true));
    push_checksum(&mut ext_in_v2, 20);
    assert!(parse_err(&ext_in_v2) == Some(Error::BadEntry(12)));
    let mut hint = index_header(1, 2);
    hint.extend(record(
        "a.txt",
        1,
        FILE,
        1,
        flags_for(4, 0, false),
        0,
        false,
    ));
    push_checksum(&mut hint, 20);
    assert!(parse_err(&hint) == Some(Error::BadPath(12)));
    let mut empty_path = index_header(1, 2);
    empty_path.extend(record("", 1, FILE, 1, flags_for(0, 0, false), 0, false));
    push_checksum(&mut empty_path, 20);
    assert!(parse_err(&empty_path) == Some(Error::BadPath(12)));
    let mut long_path = index_header(1, 2);
    long_path.extend(record(
        "p".repeat(5000),
        1,
        FILE,
        1,
        flags_for(5000, 0, false),
        0,
        false,
    ));
    push_checksum(&mut long_path, 20);
    assert!(parse_err(&long_path) == Some(Error::BadPath(12)));
    let mut link = index_header(1, 2);
    link.extend(record(
        "a.txt",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    link.extend(extension("link", b""));
    push_checksum(&mut link, 20);
    assert!(parse_err(&link) == Some(Error::UnsupportedExtension(signature("link"))));
    let mut overrun = index_header(1, 2);
    overrun.extend(record(
        "a.txt",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    overrun.extend_from_slice(b"TREE");
    overrun.extend(1000_u32.to_be_bytes());
    push_checksum(&mut overrun, 20);
    assert!(parse_err(&overrun) == Some(Error::BadExtension(12 + 72)));
    let mut strip = index_header(1, 4);
    strip.extend(record_v4(5, "x", 1, FILE, 1, flags_for(1, 0, false)));
    push_checksum(&mut strip, 20);
    assert!(parse_err(&strip) == Some(Error::BadPath(74)));
    let mut cut_varint = index_header(1, 4);
    let mut header_only = vec![];
    header_only.extend(stat_words(1, FILE, 1, 20));
    header_only.push(0);
    header_only.push(0);
    cut_varint.extend_from_slice(&header_only);
    cut_varint.push(0x80);
    push_checksum(&mut cut_varint, 20);
    assert!(parse_err(&cut_varint) == Some(Error::BadPath(74)));
    // Version 4 refuses an empty reconstructed path and a name hint that disagrees with it, exactly
    // as versions 2 and 3 do.
    let mut v4_empty = index_header(1, 4);
    v4_empty.extend(record_v4(0, "", 1, FILE, 1, flags_for(0, 0, false)));
    push_checksum(&mut v4_empty, 20);
    assert!(parse_err(&v4_empty) == Some(Error::BadPath(12)));
    let mut v4_hint = index_header(1, 4);
    v4_hint.extend(record_v4(0, "a.txt", 1, FILE, 1, flags_for(4, 0, false)));
    push_checksum(&mut v4_hint, 20);
    assert!(parse_err(&v4_hint) == Some(Error::BadPath(12)));
    // A signature whose first byte is not an uppercase letter is no optional extension: it is
    // refused with its 4-byte code (NUL included), never skipped as an unknown block.
    let mut nul_ext = index_header(1, 2);
    nul_ext.extend(record(
        "a.txt",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    nul_ext.push(0);
    nul_ext.push(0);
    nul_ext.push(0);
    nul_ext.push(0);
    nul_ext.extend(0_u32.to_be_bytes());
    push_checksum(&mut nul_ext, 20);
    assert!(parse_err(&nul_ext) == Some(Error::UnsupportedExtension(0)));
    // An optional block ahead of a mandatory one does not end the scan: the mandatory one is found.
    let mut opt_then_link = index_header(1, 2);
    opt_then_link.extend(record(
        "a.txt",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    opt_then_link.extend(extension("TREE", b""));
    opt_then_link.extend(extension("sdir", b""));
    push_checksum(&mut opt_then_link, 20);
    assert!(parse_err(&opt_then_link) == Some(Error::UnsupportedExtension(signature("sdir"))));
    // A v3 sparse-directory entry (mode 040000, skip-worktree, trailing `/`) is deferred until
    // extension framing and checksum verification: `sdir` reports `UnsupportedExtension`, a bad
    // checksum reports `BadChecksum`, and any missing or mismatched extension reports `BadPath`.
    let mut sparse_with_sdir = index_header(2, 3);
    sparse_with_sdir.extend(record(
        "docs/",
        1,
        MODE_DIR,
        0,
        flags_for(5, 0, true),
        EXT_SKIP_WORKTREE,
        true,
    ));
    sparse_with_sdir.extend(record(
        "src/b.c",
        1,
        FILE,
        1,
        flags_for(7, 0, false),
        0,
        false,
    ));
    sparse_with_sdir.extend(extension("TREE", b""));
    sparse_with_sdir.extend(extension("sdir", b""));
    push_checksum(&mut sparse_with_sdir, 20);
    assert!(parse_err(&sparse_with_sdir) == Some(Error::UnsupportedExtension(signature("sdir"))));
    let sparse_last = sparse_with_sdir.len() - 1;
    sparse_with_sdir[sparse_last] ^= 1;
    assert!(parse_err(&sparse_with_sdir) == Some(Error::BadChecksum(sparse_last)));
    let mut sparse_no_sdir = index_header(1, 3);
    sparse_no_sdir.extend(record(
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
    let mut sparse_wrong_ext = index_header(1, 3);
    sparse_wrong_ext.extend(record(
        "docs/",
        1,
        MODE_DIR,
        0,
        flags_for(5, 0, true),
        EXT_SKIP_WORKTREE,
        true,
    ));
    sparse_wrong_ext.extend(extension("link", b""));
    push_checksum(&mut sparse_wrong_ext, 20);
    assert!(parse_err(&sparse_wrong_ext) == Some(Error::BadPath(12)));
    let mut sparse_no_skip = index_header(1, 3);
    sparse_no_skip.extend(record(
        "docs/",
        1,
        MODE_DIR,
        0,
        flags_for(5, 0, true),
        0,
        true,
    ));
    sparse_no_skip.extend(extension("sdir", b""));
    push_checksum(&mut sparse_no_skip, 20);
    assert!(parse_err(&sparse_no_skip) == Some(Error::BadPath(12)));
    let mut sparse_file_mode = index_header(1, 3);
    sparse_file_mode.extend(record(
        "docs/",
        1,
        FILE,
        0,
        flags_for(5, 0, true),
        EXT_SKIP_WORKTREE,
        true,
    ));
    sparse_file_mode.extend(extension("sdir", b""));
    push_checksum(&mut sparse_file_mode, 20);
    assert!(parse_err(&sparse_file_mode) == Some(Error::BadPath(12)));
    let mut sparse_dotdot = index_header(1, 3);
    sparse_dotdot.extend(record(
        "../",
        1,
        MODE_DIR,
        0,
        flags_for(3, 0, true),
        EXT_SKIP_WORKTREE,
        true,
    ));
    sparse_dotdot.extend(extension("sdir", b""));
    push_checksum(&mut sparse_dotdot, 20);
    assert!(parse_err(&sparse_dotdot) == Some(Error::BadPath(12)));
    let mut sparse_git = index_header(1, 3);
    sparse_git.extend(record(
        ".git/",
        1,
        MODE_DIR,
        0,
        flags_for(5, 0, true),
        EXT_SKIP_WORKTREE,
        true,
    ));
    sparse_git.extend(extension("sdir", b""));
    push_checksum(&mut sparse_git, 20);
    assert!(parse_err(&sparse_git) == Some(Error::BadPath(12)));
    let mut sparse_trunc = index_header(1, 3);
    sparse_trunc.extend(record(
        "docs/",
        1,
        MODE_DIR,
        0,
        flags_for(5, 0, true),
        EXT_SKIP_WORKTREE,
        true,
    ));
    sparse_trunc.extend_from_slice(b"sdir");
    sparse_trunc.extend(100_u32.to_be_bytes());
    push_checksum(&mut sparse_trunc, 20);
    assert!(parse_err(&sparse_trunc) == Some(Error::BadExtension(12 + 72)));
    // An empty split-index replacement name (with zero length hint) is likewise deferred until
    // extension framing and checksum verification, requiring `link` to report `UnsupportedExtension`.
    let mut split_with_link = index_header(2, 2);
    split_with_link.extend(record("", 1, FILE, 1, flags_for(0, 0, false), 0, false));
    split_with_link.extend(record(
        "a.txt",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    split_with_link.extend(extension("link", b""));
    push_checksum(&mut split_with_link, 20);
    assert!(parse_err(&split_with_link) == Some(Error::UnsupportedExtension(signature("link"))));
    let split_last = split_with_link.len() - 1;
    split_with_link[split_last] ^= 1;
    assert!(parse_err(&split_with_link) == Some(Error::BadChecksum(split_last)));
    let mut split_no_link = index_header(1, 2);
    split_no_link.extend(record("", 1, FILE, 1, flags_for(0, 0, false), 0, false));
    push_checksum(&mut split_no_link, 20);
    assert!(parse_err(&split_no_link) == Some(Error::BadPath(12)));
    let mut split_wrong_ext = index_header(1, 2);
    split_wrong_ext.extend(record("", 1, FILE, 1, flags_for(0, 0, false), 0, false));
    split_wrong_ext.extend(extension("sdir", b""));
    push_checksum(&mut split_wrong_ext, 20);
    assert!(parse_err(&split_wrong_ext) == Some(Error::BadPath(12)));
    let mut split_bad_hint = index_header(1, 2);
    split_bad_hint.extend(record("", 1, FILE, 1, flags_for(1, 0, false), 0, false));
    split_bad_hint.extend(extension("link", b""));
    push_checksum(&mut split_bad_hint, 20);
    assert!(parse_err(&split_bad_hint) == Some(Error::BadPath(12)));
    let mut split_v4_with_link = index_header(1, 4);
    split_v4_with_link.extend(record_v4(0, "", 1, FILE, 1, flags_for(0, 0, false)));
    split_v4_with_link.extend(extension("link", b""));
    push_checksum(&mut split_v4_with_link, 20);
    assert!(parse_err(&split_v4_with_link) == Some(Error::UnsupportedExtension(signature("link"))));
    // When both deferred kinds appear, only the one missing its extension fails `BadPath`, and both
    // extensions together surface the first refused signature.
    let mut both_missing_link = index_header(2, 3);
    both_missing_link.extend(record("", 1, FILE, 1, flags_for(0, 0, false), 0, false));
    both_missing_link.extend(record(
        "docs/",
        1,
        MODE_DIR,
        0,
        flags_for(5, 0, true),
        EXT_SKIP_WORKTREE,
        true,
    ));
    both_missing_link.extend(extension("sdir", b""));
    push_checksum(&mut both_missing_link, 20);
    assert!(parse_err(&both_missing_link) == Some(Error::BadPath(12)));
    let mut both_missing_sdir = index_header(2, 3);
    both_missing_sdir.extend(record("", 1, FILE, 1, flags_for(0, 0, false), 0, false));
    both_missing_sdir.extend(record(
        "docs/",
        1,
        MODE_DIR,
        0,
        flags_for(5, 0, true),
        EXT_SKIP_WORKTREE,
        true,
    ));
    both_missing_sdir.extend(extension("link", b""));
    push_checksum(&mut both_missing_sdir, 20);
    assert!(parse_err(&both_missing_sdir) == Some(Error::BadPath(12 + 64)));
    let mut both_exts = index_header(2, 3);
    both_exts.extend(record("", 1, FILE, 1, flags_for(0, 0, false), 0, false));
    both_exts.extend(record(
        "docs/",
        1,
        MODE_DIR,
        0,
        flags_for(5, 0, true),
        EXT_SKIP_WORKTREE,
        true,
    ));
    both_exts.extend(extension("sdir", b""));
    both_exts.extend(extension("link", b""));
    push_checksum(&mut both_exts, 20);
    assert!(parse_err(&both_exts) == Some(Error::UnsupportedExtension(signature("sdir"))));
    // The scan walks past a refused block too, so a truncated one after it is BadExtension: a wrong
    // checksum width is never reported as an unimplemented extension.
    let mut trunc_after = index_header(1, 2);
    trunc_after.extend(record(
        "a.txt",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    trunc_after.extend(extension("link", b""));
    trunc_after.extend_from_slice(b"TREE");
    trunc_after.extend(100_u32.to_be_bytes());
    push_checksum(&mut trunc_after, 20);
    assert!(parse_err(&trunc_after) == Some(Error::BadExtension(12 + 72)));
    // Every truncation of a valid buffer is a refusal, never a trap.
    let mut cut = 0;
    while cut < good.len() {
        assert!(parse_err(&good[0..cut]).is_some());
        cut += 1;
    }
    // Every single-byte corruption is a typed refusal, never a trap or silent pass.
    let mut at = 0;
    while at < good.len() {
        good[at] ^= 0x5A;
        assert!(parse_err(&good).is_some());
        good[at] ^= 0x5A;
        at += 1;
    }
}

/// index paths that could leave the worktree are refused
#[test]
fn index_paths_that_could_leave_the_worktree_are_refused() {
    for bad in [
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
    ] {
        let mut buf = index_header(1, 2);
        buf.extend(record(
            &bad,
            1,
            FILE,
            1,
            flags_for(bad.len(), 0, false),
            0,
            false,
        ));
        push_checksum(&mut buf, 20);
        assert!(parse_err(&buf) == Some(Error::BadPath(12)));
    }
    assert!(is_safe(b"dir/a.txt") && is_safe(b"...") && is_safe(b"a/b."));
    assert!(is_safe(b".gitignore") && is_safe(b".gitx") && is_safe(b".GIT"));
    assert!(!is_safe(b"..") && !is_safe(b"a\0b"));
}

/// a one-bit change to the trailing checksum is refused
#[test]
fn a_one_bit_change_to_the_trailing_checksum_is_refused() {
    let mut buf = index_header(1, 2);
    buf.extend(record(
        "a.txt",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    push_checksum(&mut buf, 20);
    let at = buf.len() - 1;
    break_checksum(&mut buf);
    assert_eq!(parse_err(&buf), Some(Error::BadChecksum(at)));
    // The payload is covered too: a changed word of metadata is not accepted.
    let mut body = index_header(1, 2);
    body.extend(record(
        "a.txt",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    push_checksum(&mut body, 20);
    body[12] ^= 1;
    assert!(matches!(parse_err(&body), Some(Error::BadChecksum(_))));
}

/// path helpers climb, join and compare through drive letters and both separators
#[test]
fn path_helpers_climb_join_and_compare_through_drive_letters_and_both_separators() {
    // The parts with Windows paths are left out: `hfd` has no Windows build. That the search climbs
    // to `/` and ends there is what the tests of repositories check.
    assert_eq!(prefix_below(b"/a", b"/a/b"), b"b/");
    assert_eq!(prefix_below(b"/a", b"/a"), b"");
    assert_eq!(normalize("/repo/.git/../wt"), "/repo/wt");
}

/// a v2 index lists exactly what git ls-files prints
#[test]
fn a_v2_index_lists_exactly_what_git_ls_files_prints() {
    let td = fresh("gi-v2");
    let repo = td.clone();
    seed_repo(&repo, 12);
    trk_write(&repo, "sp ace.txt", "s");
    trk_write(&repo, "dir/deep/nested.txt", "n");
    git_ok(&repo, words!["add", "-A"]);
    let opened = open_with(&repo, Options::all());
    assert!(opened.1.version == 2);
    let expected = git_ok(&repo, words!["ls-files"]);
    assert!(joined(tracked_under(&repo, Options::all())) == expected);
    assert!(expected.contains("dir/deep/nested.txt\n"));
    assert!(expected.contains("sp ace.txt\n"));
}

/// a v3 index matches git ls-files with an intent-to-add and a skip-worktree entry
#[test]
fn a_v3_index_matches_git_ls_files_with_an_intent_to_add_and_a_skip_worktree_entry() {
    let td = fresh("gi-v3");
    let repo = td.clone();
    seed_repo(&repo, 2);
    trk_write(&repo, "new.txt", "new");
    git_ok(&repo, words!["add", "-N", "new.txt"]);
    git_ok(
        &repo,
        words!["update-index", "--skip-worktree", "dir0/file0.txt"],
    );
    let opened = open_with(&repo, Options::all());
    assert!(opened.1.version == 3);
    assert!(entry_has_flag(&opened.1, "new.txt", EXT_INTENT_TO_ADD));
    assert!(entry_has_flag(
        &opened.1,
        "dir0/file0.txt",
        EXT_SKIP_WORKTREE
    ));
    let expected = git_ok(&repo, words!["ls-files"]);
    assert!(joined(tracked_under(&repo, Options::all())) == expected);
    let no_ita = tracked_under(
        &repo,
        Options {
            include_intent_to_add: false,
            ..default_options()
        },
    );
    assert!(joined(no_ita) == "dir0/file0.txt\ndir1/file1.txt\n");
    let no_skip = tracked_under(
        &repo,
        Options {
            include_skip_worktree: false,
            ..default_options()
        },
    );
    assert!(joined(no_skip) == "dir1/file1.txt\nnew.txt\n");
}

/// a v4 prefix-compressed index lists exactly what git ls-files prints
#[test]
fn a_v4_prefix_compressed_index_lists_exactly_what_git_ls_files_prints() {
    let td = fresh("gi-v4");
    let repo = td.clone();
    seed_repo(&repo, 40);
    git_ok(&repo, words!["update-index", "--index-version", "4"]);
    let opened = open_with(&repo, Options::all());
    assert!(opened.1.version == 4);
    let expected = git_ok(&repo, words!["ls-files"]);
    assert!(joined(tracked_under(&repo, Options::all())) == expected);
}

/// path edge cases match git ls-files -z in v2, v3 and v4, at the root and a subdirectory
#[test]
fn path_edge_cases_match_git_ls_files_z_in_v2_v3_and_v4_at_the_root_and_a_subdirectory() {
    let td = fresh("gi-z");
    let repo = td.clone();
    git_ok(&repo, words!["init", "-q"]);
    trk_write(&repo, "dir/a file.txt", "a");
    trk_write(&repo, "dir/-leading.txt", "d");
    trk_write(
        &repo,
        "dir/nested/deep/path/with/a/long leaf name that crosses find thresholds.txt",
        "l",
    );
    trk_write(&repo, "dir2/sibling.txt", "s");
    trk_write(&repo, "dir/tab\tname.txt", "t");
    trk_write(&repo, "dir/line\nbreak.txt", "n");
    trk_write(&repo, "dir/quote\"name.txt", "q");
    commit_all(&repo, "edge paths");
    check_index_z(&repo, 2);
    trk_write(&repo, "dir/intent.txt", "i");
    git_ok(&repo, words!["add", "-N", "dir/intent.txt"]);
    git_ok(
        &repo,
        words!["update-index", "--skip-worktree", "dir/a file.txt"],
    );
    check_index_z(&repo, 3);
    check_index_z(&repo, 4);
}

/// a linked worktree reads its own index and a subdirectory filters to its prefix
#[test]
fn a_linked_worktree_reads_its_own_index_and_a_subdirectory_filters_to_its_prefix() {
    let td = fresh("gi-wt");
    let root = join(&td, "repo");
    let wt = join(&td, "wt");
    fs::make_dir_all(&root);
    git_ok(&root, words!["init", "-q"]);
    trk_write(&root, "base.txt", "base");
    trk_write(&root, "sub/root-only.txt", "r");
    commit_all(&root, "base");
    git_ok(&root, words!["worktree", "add", "-q", &wt, "-b", "feat"]);
    trk_write(&wt, "only-in-wt.txt", "w");
    trk_write(&wt, "sub/inside.txt", "i");
    git_ok(&wt, words!["add", "-A"]);
    let repo = resolve(&wt);
    assert!(repo.prefix == "");
    assert!(repo.git_dir != repo.common_dir);
    assert!(repo.git_dir.contains("worktrees"));
    assert!(joined(tracked_under(&wt, Options::all())) == git_ok(&wt, words!["ls-files"]));
    let sub = join(&wt, "sub");
    let sub_repo = resolve(&sub);
    assert!(sub_repo.prefix == "sub/");
    assert!(joined(tracked_under(&sub, Options::all())) == git_ok(&sub, words!["ls-files"]));
    assert!(joined(tracked_under(&sub, Options::all())) == "inside.txt\nroot-only.txt\n");
    assert!(!joined(tracked_under(&sub, Options::all())).contains("only-in-wt.txt"));
}

/// an unmerged path keeps every stage under All and none under Stage0
#[test]
fn an_unmerged_path_keeps_every_stage_under_all_and_none_under_stage0() {
    let td = fresh("gi-conflict");
    let repo = td.clone();
    git_ok(&repo, words!["init", "-q"]);
    trk_write(&repo, "a.txt", "base");
    trk_write(&repo, "b.txt", "b");
    commit_all(&repo, "base");
    let base = git_ok(&repo, words!["rev-parse", "--abbrev-ref", "HEAD"])
        .trim()
        .to_string();
    git_ok(&repo, words!["checkout", "-q", "-b", "side"]);
    trk_write(&repo, "a.txt", "side");
    git_ok(
        &repo,
        words![
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-qam",
            "side"
        ],
    );
    git_ok(&repo, words!["checkout", "-q", &base]);
    trk_write(&repo, "a.txt", "main");
    git_ok(
        &repo,
        words![
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-qam",
            "main"
        ],
    );
    let merge = git_run(
        &repo,
        words![
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "merge",
            "side"
        ],
    );
    assert!(merge.status.code() == Some(1));
    let all = open_with(&repo, Options::all());
    assert!(stage_count(&all.1, "a.txt") == 3);
    assert!(joined(tracked_under(&repo, Options::all())) == git_ok(&repo, words!["ls-files"]));
    assert!(joined(tracked_under(&repo, default_options())) == "b.txt\n");
}

/// a repository that never staged anything lists no files
#[test]
fn a_repository_that_never_staged_anything_lists_no_files() {
    let td = fresh("gi-empty");
    let repo = td.clone();
    git_ok(&repo, words!["init", "-q"]);
    assert!(tracked_under(&repo, default_options()).len() == 0);
    assert!(open_with(&repo, default_options()).1.entries.is_empty());
}

/// a .git symlink to a directory resolves like a .git directory
#[test]
fn a_git_symlink_to_a_directory_resolves_like_a_git_directory() {
    let td = fresh("gi-symlink");
    let repo = join(&td, "repo");
    fs::make_dir_all(&repo);
    git_ok(&repo, words!["init", "-q"]);
    trk_write(&repo, "base.txt", "base");
    commit_all(&repo, "base");
    let meta = join(&td, "meta");
    std::fs::rename(join(&repo, ".git"), &meta).unwrap();
    assert!(mk_symlink_bfd(&meta, join(&repo, ".git")));
    let found = resolve(&repo);
    assert!(found.git_dir == join(&repo, ".git"));
    assert!(found.common_dir == found.git_dir);
    assert!(joined(tracked_under(&repo, Options::all())) == "base.txt\n");
}

/// a dangling .git symlink and one to a file are BadGitFile, never a leaked IoError
#[test]
fn a_dangling_git_symlink_and_one_to_a_file_are_badgitfile_never_a_leaked_ioerror() {
    let td = fresh("gi-badlink");
    let base = td.clone();
    let repo = join(&base, "repo");
    fs::make_dir_all(&repo);
    let dot_git = join(&repo, ".git");
    // A link whose target does not exist: `resolve` folds the missing name instead of
    // failing, so only the stat below can turn it into BadGitFile rather than NotFound.
    assert!(mk_symlink_bfd("missing-git-dir", &dot_git));
    assert!(resolve_is_bad_gitfile(&repo));
    // A link to a regular file, here a `gitdir:` pointer, is not a git directory either.
    fs::remove(&dot_git);
    let gitfile = join(&base, "gitfile");
    fs::write(&gitfile, "gitdir: /nowhere\n");
    assert!(mk_symlink_bfd(&gitfile, &dot_git));
    assert!(resolve_is_bad_gitfile(&repo));
}

/// a relative commondir behind a .git symlink anchors to the resolved target
#[test]
fn a_relative_commondir_behind_a_git_symlink_anchors_to_the_resolved_target() {
    let td = fresh("gi-commondir");
    let base = td.clone();
    let repo = join(&base, "repo");
    let meta = join(&base, "meta");
    let shared = join(&base, "shared");
    fs::make_dir_all(&repo);
    fs::make_dir_all(&meta);
    fs::make_dir_all(&shared);
    trk_write(&meta, "commondir", "../shared\n");
    assert!(mk_symlink_bfd(&meta, join(&repo, ".git")));
    let found = resolve(&repo);
    // A relative `commondir` is relative to the directory the link names, so anchoring it
    // to the link's own `.git` would answer `repo/shared` instead of `meta/../shared`.
    let real_meta = fs::resolve(&meta);
    assert!(found.common_dir == normalize(&join(&real_meta, "../shared")));
    assert!(found.common_dir != join(&repo, "shared"));
}

/// a SHA-256 repository lists exactly what git ls-files prints, in v2 and v4
#[test]
fn a_sha_256_repository_lists_exactly_what_git_ls_files_prints_in_v2_and_v4() {
    let td = fresh("gi-sha256");
    let repo = td.clone();
    // A git older than 2.29 has no SHA-256 repositories; skip only on an unsupported-format refusal.
    let init = git_run(&repo, words!["init", "-q", "--object-format=sha256"]);
    if init.status.code() == Some(0) {
        trk_write(&repo, "dir/a.txt", "a");
        trk_write(&repo, "b.txt", "b");
        commit_all(&repo, "seed");
        let opened = open_with(&repo, Options::all());
        assert!(opened.1.object == Hash::Sha256);
        assert!(opened.1.version == 2);
        assert!(joined(tracked_under(&repo, Options::all())) == git_ok(&repo, words!["ls-files"]));
        git_ok(&repo, words!["update-index", "--index-version", "4"]);
        let v4 = open_with(&repo, Options::all());
        assert!(v4.1.object == Hash::Sha256);
        assert!(v4.1.version == 4);
        assert!(joined(tracked_under(&repo, Options::all())) == git_ok(&repo, words!["ls-files"]));
    } else {
        let err = String::from_utf8_lossy(&init.stderr).to_lowercase();
        let unsupported = (err.contains("unknown option") && err.contains("object-format"))
            || err.contains("unknown hash algorithm")
            || err.contains("invalid object format")
            || err.contains("unsupported object format");
        assert!(unsupported);
    }
}

/// a directory with no repository above it fails NotARepo
#[test]
fn a_directory_with_no_repository_above_it_fails_notarepo() {
    let start = fresh("gi-norepo");
    let refused = git::resolve(start.as_bytes());
    assert!(matches!(refused, Err(Refusal::Git(Error::NotARepo))));
}

/// Darwin APFS case and NFC/NFD directory spellings match git ls-files
#[test]
fn darwin_apfs_case_and_nfc_nfd_directory_spellings_match_git_ls_files() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let td = fresh("gi-apfs");
    let repo = td.clone();
    git_ok(&repo, words!["init", "-q"]);
    // 1. Mixed-case directory opened in lowercase (`Folder` -> `folder`).
    trk_write(&repo, "Folder/leaf.txt", "case");
    // 2. NFC directory on disk (`Café`) opened in NFD (`Cafe\u0301`).
    trk_write(&repo, "Caf\u{e9}/leaf.txt", "nfc");
    // 3. Physically NFD directory on disk (`Re\u0301sume\u0301`), which macOS Git's default
    //    `core.precomposeUnicode = true` records as NFC (`Résumé`) in `.git/index`.
    trk_write(&repo, "Re\u{301}sume\u{301}/leaf.txt", "nfd");
    commit_all(&repo, "seed");

    let lower_dir = join(&repo, "folder");
    assert!(
        joined(tracked_under(&lower_dir, Options::all())) == git_ok(&lower_dir, words!["ls-files"])
    );
    assert!(joined(tracked_under(&lower_dir, Options::all())) == "leaf.txt\n");

    let nfd_of_nfc = join(&repo, "Cafe\u{301}");
    assert!(
        joined(tracked_under(&nfd_of_nfc, Options::all()))
            == git_ok(&nfd_of_nfc, words!["ls-files"])
    );
    assert!(joined(tracked_under(&nfd_of_nfc, Options::all())) == "leaf.txt\n");

    let nfd_on_disk = join(&repo, "Re\u{301}sume\u{301}");
    assert!(
        joined(tracked_under(&nfd_on_disk, Options::all()))
            == git_ok(&nfd_on_disk, words!["ls-files"])
    );
    assert!(joined(tracked_under(&nfd_on_disk, Options::all())) == "leaf.txt\n");

    let nfc_of_nfd = join(&repo, "R\u{e9}sum\u{e9}");
    assert!(
        joined(tracked_under(&nfc_of_nfd, Options::all()))
            == git_ok(&nfc_of_nfd, words!["ls-files"])
    );
    assert!(joined(tracked_under(&nfc_of_nfd, Options::all())) == "leaf.txt\n");

    // 4. Repository with `core.precomposeUnicode = false` (NFD stored in index), queried in NFC.
    let td2 = fresh("gi-apfs-nopre");
    let repo2 = td2.clone();
    git_ok(&repo2, words!["init", "-q"]);
    git_ok(&repo2, words!["config", "core.precomposeUnicode", "false"]);
    trk_write(&repo2, "Re\u{301}sume\u{301}/leaf.txt", "nfd-raw");
    commit_all(&repo2, "seed");
    let nfc_query2 = join(&repo2, "R\u{e9}sum\u{e9}");
    assert!(
        joined(tracked_under(&nfc_query2, Options::all()))
            == git_ok(&nfc_query2, words!["ls-files"])
    );
    assert!(joined(tracked_under(&nfc_query2, Options::all())) == "leaf.txt\n");
}

/// SHA-256 checksum and extension refusals surface under Auto and verify checksum before extensions
#[test]
fn sha_256_checksum_and_extension_refusals_surface_under_auto_and_verify_checksum_before_extensions()
 {
    // Valid SHA-256 indexes (1 entry and 0 entries) with a mandatory `link` extension surface
    // `UnsupportedExtension` instead of a bogus SHA-1 layout error.
    let mut s256_link = index_header(1, 2);
    s256_link.extend(record_sha256("a.txt", 1, FILE, 1, flags_for(5, 0, false)));
    s256_link.extend(extension("link", b""));
    push_checksum(&mut s256_link, 32);
    assert!(parse_err(&s256_link) == Some(Error::UnsupportedExtension(signature("link"))));

    let mut s256_empty_link = index_header(0, 2);
    s256_empty_link.extend(extension("sdir", b""));
    push_checksum(&mut s256_empty_link, 32);
    assert!(parse_err(&s256_empty_link) == Some(Error::UnsupportedExtension(signature("sdir"))));

    // Flipping the checksum of a mandatory-extension index reports `BadChecksum` before
    // `UnsupportedExtension` in both SHA-1 and SHA-256 (Auto and forced).
    let mut s1_link_bad = index_header(1, 2);
    s1_link_bad.extend(record(
        "a.txt",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    s1_link_bad.extend(extension("link", b""));
    push_checksum(&mut s1_link_bad, 20);
    let s1_last = s1_link_bad.len() - 1;
    s1_link_bad[s1_last] ^= 1;
    assert!(parse_err(&s1_link_bad) == Some(Error::BadChecksum(s1_last)));

    let mut s256_link_bad = s256_link.clone();
    let s256_last = s256_link_bad.len() - 1;
    s256_link_bad[s256_last] ^= 1;
    assert!(parse_err(&s256_link_bad) == Some(Error::BadChecksum(s256_last)));
    assert!(
        parse_err_sized(&s256_link_bad, Some(Hash::Sha256)) == Some(Error::BadChecksum(s256_last))
    );

    // SHA-256 checksum mismatch (1 entry and 0 entries, checksum flip and payload flip) under Auto.
    let mut s256_bad = index_header(1, 2);
    s256_bad.extend(record_sha256("a.txt", 1, FILE, 1, flags_for(5, 0, false)));
    push_checksum(&mut s256_bad, 32);
    let bad_at = s256_bad.len() - 1;
    s256_bad[bad_at] ^= 1;
    assert!(parse_err(&s256_bad) == Some(Error::BadChecksum(bad_at)));

    let mut s256_body = index_header(1, 2);
    s256_body.extend(record_sha256("a.txt", 1, FILE, 1, flags_for(5, 0, false)));
    push_checksum(&mut s256_body, 32);
    // Truncated checksum (31 bytes instead of 32) is refused.
    assert!(parse_err(&s256_body[0..s256_body.len() - 1]).is_some());
    s256_body[12] ^= 1;
    assert!(matches!(parse_err(&s256_body), Some(Error::BadChecksum(_))));

    let mut s256_empty_bad = index_header(0, 2);
    push_checksum(&mut s256_empty_bad, 32);
    let empty_last = s256_empty_bad.len() - 1;
    s256_empty_bad[empty_last] ^= 1;
    assert!(parse_err(&s256_empty_bad) == Some(Error::BadChecksum(empty_last)));

    // A 1-entry SHA-256 index with an overrun extension surfaces `BadExtension`.
    let mut s256_overrun = index_header(1, 2);
    s256_overrun.extend(record_sha256("a.txt", 1, FILE, 1, flags_for(5, 0, false)));
    s256_overrun.extend_from_slice(b"TREE");
    s256_overrun.extend(1000_u32.to_be_bytes());
    push_checksum(&mut s256_overrun, 32);
    assert!(parse_err(&s256_overrun) == Some(Error::BadExtension(12 + 80)));

    // A 44-byte 0-entry SHA-1 index with a malformed 12-byte extension and valid SHA-1 checksum
    // keeps `BadExtension` instead of being misreported as a SHA-256 `BadChecksum`.
    let mut s1_empty_bad_ext = index_header(0, 2);
    s1_empty_bad_ext.extend_from_slice(b"TREE");
    s1_empty_bad_ext.extend(1000_u32.to_be_bytes());
    s1_empty_bad_ext.extend_from_slice(b"ABCD");
    push_checksum(&mut s1_empty_bad_ext, 20);
    assert!(parse_err(&s1_empty_bad_ext) == Some(Error::BadExtension(12)));

    // Multiple optional uppercase extensions remain accepted in both layouts.
    let mut s256_opt = index_header(1, 2);
    s256_opt.extend(record_sha256("a.txt", 1, FILE, 1, flags_for(5, 0, false)));
    s256_opt.extend(extension("TREE", b""));
    s256_opt.extend(extension("REUC", b""));
    s256_opt.extend(extension("EOIE", b""));
    push_checksum(&mut s256_opt, 32);
    assert!(parse(&s256_opt).object == Hash::Sha256);
}

/// reserved extended flag bits are refused while valid v3 and v4 flags are accepted
#[test]
fn reserved_extended_flag_bits_are_refused_while_valid_v3_and_v4_flags_are_accepted() {
    for bad_ext in [
        0x8000,
        0x1000,
        0x0001,
        0x9FFFu16,
        EXT_SKIP_WORKTREE | 0x0001,
        EXT_INTENT_TO_ADD | 0x8000,
    ] {
        let mut v3 = index_header(1, 3);
        v3.extend(record(
            "a.txt",
            1,
            FILE,
            1,
            flags_for(5, 0, true),
            bad_ext,
            true,
        ));
        push_checksum(&mut v3, 20);
        assert!(parse_err(&v3) == Some(Error::BadEntry(12)));

        let mut v4 = index_header(1, 4);
        v4.extend(record_v4_ext(0, "a.txt", flags_for(5, 0, true), bad_ext));
        push_checksum(&mut v4, 20);
        assert!(parse_err(&v4) == Some(Error::BadEntry(12)));
    }

    // A SHA-256 v3 index with a reserved extended bit and valid checksum surfaces `BadEntry` under Auto.
    let mut s256_v3 = index_header(1, 3);
    s256_v3.extend(plain_record(
        "a.txt",
        32,
        [1, FILE, 1],
        flags_for(5, 0, true),
        Some(0x0001),
    ));
    push_checksum(&mut s256_v3, 32);
    assert!(parse_err(&s256_v3) == Some(Error::BadEntry(12)));

    for good_ext in [
        0,
        EXT_INTENT_TO_ADD,
        EXT_SKIP_WORKTREE,
        EXT_INTENT_TO_ADD | EXT_SKIP_WORKTREE,
    ] {
        let mut v3 = index_header(1, 3);
        v3.extend(record(
            "a.txt",
            1,
            FILE,
            1,
            flags_for(5, 0, true),
            good_ext,
            true,
        ));
        push_checksum(&mut v3, 20);
        assert!(entry_at(&parse(&v3), 0).extended == good_ext);

        let mut v4 = index_header(1, 4);
        v4.extend(record_v4_ext(0, "a.txt", flags_for(5, 0, true), good_ext));
        push_checksum(&mut v4, 20);
        assert!(entry_at(&parse(&v4), 0).extended == good_ext);
    }
}

/// path slab rejects reconstructed bytes beyond 256 MiB
#[test]
fn path_slab_rejects_reconstructed_bytes_beyond_256_mib() {
    let limit = MAX_PATH_SLAB_BYTES;
    assert_eq!(check_path(limit - 1, 1, flags_for(1, 0, false), 77), Ok(()));
    assert_eq!(
        check_path(limit - 1, 2, flags_for(2, 0, false), 88),
        Err(Error::BadPath(88))
    );
    assert_eq!(
        check_path(limit + 1, 0, flags_for(0, 0, false), 99),
        Err(Error::BadPath(99))
    );
}

/// saturated 0xFFF name-length hint rejects short paths and accepts 4095 and 4096 bytes
#[test]
fn saturated_0xfff_name_length_hint_rejects_short_paths_and_accepts_4095_and_4096_bytes() {
    let p_4094 = "a".repeat(4094);
    let p_4095 = "a".repeat(4095);
    let p_4096 = "a".repeat(4096);

    for short_p in ["a.txt", &p_4094] {
        let mut v2 = index_header(1, 2);
        v2.extend(record(&short_p, 1, FILE, 1, FLAG_NAME_MASK, 0, false));
        push_checksum(&mut v2, 20);
        assert!(parse_err(&v2) == Some(Error::BadPath(12)));

        let mut v3 = index_header(1, 3);
        v3.extend(record(
            &short_p,
            1,
            FILE,
            1,
            FLAG_NAME_MASK | FLAG_EXTENDED,
            0,
            true,
        ));
        push_checksum(&mut v3, 20);
        assert!(parse_err(&v3) == Some(Error::BadPath(12)));

        let mut v4 = index_header(1, 4);
        v4.extend(record_v4(0, &short_p, 1, FILE, 1, FLAG_NAME_MASK));
        push_checksum(&mut v4, 20);
        assert!(parse_err(&v4) == Some(Error::BadPath(12)));
    }

    let mut s256_short = index_header(1, 2);
    s256_short.extend(record_sha256("a.txt", 1, FILE, 1, FLAG_NAME_MASK));
    push_checksum(&mut s256_short, 32);
    assert!(parse_err(&s256_short) == Some(Error::BadPath(12)));

    // Non-saturated hint for a 4095-byte path is refused.
    let mut under_hint = index_header(1, 2);
    under_hint.extend(record(&p_4095, 1, FILE, 1, 4094, 0, false));
    push_checksum(&mut under_hint, 20);
    assert!(parse_err(&under_hint) == Some(Error::BadPath(12)));

    // Exact 4095 (NAME_SATURATED) and 4096 (MAX_PATH) are accepted with 0xFFF in v2 and v4.
    for long_p in [p_4095, p_4096] {
        let mut v2 = index_header(1, 2);
        v2.extend(record(&long_p, 1, FILE, 1, FLAG_NAME_MASK, 0, false));
        push_checksum(&mut v2, 20);
        let ix_v2 = parse(&v2);
        assert!(path_at(&ix_v2, 0) == long_p);

        let mut v4 = index_header(1, 4);
        v4.extend(record_v4(0, &long_p, 1, FILE, 1, FLAG_NAME_MASK));
        push_checksum(&mut v4, 20);
        let ix_v4 = parse(&v4);
        assert!(path_at(&ix_v4, 0) == long_p);
    }
}

/// a .git file validates its target as a directory, handles CRLF/spaces, and rejects bad pointers
#[test]
fn a_git_file_validates_its_target_as_a_directory_handles_crlf_spaces_and_rejects_bad_pointers() {
    let td = fresh("gi-gitfile");
    let base = td.clone();
    let repo = join(&base, "repo");
    let meta = join(&base, "meta");
    let plain = join(&base, "plain-file");
    let dot_git = join(&repo, ".git");
    fs::make_dir_all(&repo);
    fs::make_dir_all(&meta);
    fs::write(&plain, "gitdir: ../meta\n");
    let real_meta = fs::resolve(&meta);

    // Valid relative and absolute targets with LF, CRLF, CR, no newline, and double LF.
    for valid in [
        "gitdir: ../meta\n",
        "gitdir: ../meta\r\n",
        "gitdir: ../meta\r",
        "gitdir: ../meta",
        "gitdir: ../meta\n\n",
        &format!("gitdir: {meta}\n"),
        &format!("gitdir: {meta}\r\n"),
    ] {
        fs::write(&dot_git, valid);
        let found = resolve(&repo);
        assert!(found.git_dir == real_meta);
        assert!(open_with(&repo, Options::all()).1.entries.is_empty());
    }

    // Missing target, regular file target, and malformed/empty/multiline `gitdir:` lines fail
    // `BadGitFile` (never `Index.empty` or a leaked `IoError`).
    for bad in [
        "gitdir: ../missing\n",
        &format!("gitdir: {plain}\n"),
        "gitdir: ../plain-file\n",
        "",
        "gitdir:",
        "gitdir:\n",
        "gitdir: \n",
        "gitdir: \r\n",
        "gitdir:   \n",
        "gitdir:../meta\n",
        " gitdir: ../meta\n",
        "gitdir:\t../meta\n",
        "gitdir:  ../meta\n",
        "not-a-gitfile\n",
        "gitdir: ../meta\nextra\n",
    ] {
        fs::write(&dot_git, &bad);
        assert!(resolve_is_bad_gitfile(&repo));
        assert!(open_is_bad_gitfile(&repo));
    }

    // Embedded NUL is rejected rather than silently truncating at the NUL.
    let mut with_nul = b"gitdir: ../meta".to_vec();
    with_nul.push(0);
    with_nul.extend_from_slice(b"extra\n");
    fs::write(&dot_git, with_nul);
    assert!(resolve_is_bad_gitfile(&repo));
    assert!(open_is_bad_gitfile(&repo));

    // Trailing spaces are preserved when the directory actually ends in a space (POSIX),
    // and `commondir` handles CRLF while rejecting empty/NUL/multiline entries.
    // On POSIX a trailing space is not stripped (unlike Win32 CreateFileW).
    fs::write(&dot_git, "gitdir: ../meta \n");
    assert!(resolve_is_bad_gitfile(&repo));
    assert!(open_is_bad_gitfile(&repo));

    let space_meta = join(&base, "space ");
    fs::make_dir_all(&space_meta);
    fs::write(&dot_git, "gitdir: ../space \n");
    assert!(resolve(&repo).git_dir == fs::resolve(&space_meta));

    fs::make_dir_all(join(&base, "shared "));
    trk_write(&space_meta, "commondir", "../shared \r\n");
    let expected_cd = normalize(&join(fs::resolve(&space_meta), "../shared "));
    assert!(resolve(&repo).common_dir == expected_cd);

    let mut bad_cd_nul = b"../shared".to_vec();
    bad_cd_nul.push(0);
    bad_cd_nul.push(10);
    fs::write(join(&space_meta, "commondir"), bad_cd_nul);
    assert!(resolve_is_bad_gitfile(&repo));

    trk_write(&space_meta, "commondir", "\r\n");
    assert!(resolve_is_bad_gitfile(&repo));

    trk_write(&space_meta, "commondir", "../a\n../b\n");
    assert!(resolve_is_bad_gitfile(&repo));

    // `.git` file pointing through a symlink anchors relative `commondir` to the resolved
    // directory; dangling symlinks and symlink cycles fail `BadGitFile`.
    let nested = join(&base, "deep/wt");
    fs::make_dir_all(&nested);
    fs::make_dir_all(join(&base, "deep/common"));
    trk_write(&nested, "commondir", "../common\n");
    let wt_link = join(&base, "wt-link");
    assert!(mk_symlink_bfd(&nested, &wt_link));
    fs::write(&dot_git, "gitdir: ../wt-link\n");
    let sym_repo = resolve(&repo);
    let real_nested = fs::resolve(&nested);
    assert!(sym_repo.git_dir == real_nested);
    assert!(sym_repo.common_dir == normalize(&join(&real_nested, "../common")));

    let dangling = join(&base, "dangling");
    assert!(mk_symlink_bfd("no-such-dir", &dangling));
    fs::write(&dot_git, "gitdir: ../dangling\n");
    assert!(resolve_is_bad_gitfile(&repo));

    let lead_meta = join(&base, " lead");
    fs::make_dir_all(&lead_meta);
    fs::write(&dot_git, "gitdir: ../ lead\n");
    assert!(resolve(&repo).git_dir == fs::resolve(&lead_meta));

    // Symlink ahead of `..` is expanded before folding `..` (not collapsed lexically).
    let deep_common = join(&base, "deep/common");
    fs::make_dir_all(&deep_common);
    fs::write(&dot_git, "gitdir: ../wt-link/../common\n");
    assert!(resolve(&repo).git_dir == fs::resolve(&deep_common));

    // Missing or non-directory segments ahead of `..` must fail (including inside a
    // symlink target) instead of being folded away by `Fs.resolve`.
    let dangling_dotdot = join(&base, "alias");
    assert!(mk_symlink_bfd("missing/../meta", &dangling_dotdot));
    fs::write(&dot_git, "gitdir: ../alias\n");
    assert!(resolve_is_bad_gitfile(&repo));
    assert!(open_is_bad_gitfile(&repo));

    fs::write(&dot_git, "gitdir: ../missing/../meta\n");
    assert!(resolve_is_bad_gitfile(&repo));
    assert!(open_is_bad_gitfile(&repo));

    fs::write(&dot_git, "gitdir: ../plain-file/../meta\n");
    assert!(resolve_is_bad_gitfile(&repo));

    let cyc = join(&base, "loop");
    assert!(mk_symlink_bfd("loop", &cyc));
    fs::write(&dot_git, "gitdir: ../loop\n");
    assert!(resolve_is_bad_gitfile(&repo));
}

/// POSIX prefix preserves literal backslashes and Windows joins drive-root and verbatim paths
#[test]
fn posix_prefix_preserves_literal_backslashes_and_windows_joins_drive_root_and_verbatim_paths() {
    // The parts with Windows paths are left out: `hfd` has no Windows build.
    let prefix = prefix_below(b"/repo", b"/repo/a\\b");
    assert_eq!(prefix, b"a\\b/");
    let mut buf = index_header(1, 2);
    buf.extend(record(
        "a/b/file.txt",
        1,
        FILE,
        1,
        flags_for(12, 0, false),
        0,
        false,
    ));
    push_checksum(&mut buf, 20);
    let ix = parse(&buf);
    assert_eq!(ix.list(&prefix, Options::all()).count(), 0);
    let prefix = prefix_below(b"/repo", b"/repo/a/b");
    assert_eq!(ix.list(&prefix, Options::all()).count(), 1);
}

/// filtered-out v2 and v4 entries do not leak into paths and v4 keeps prefix reconstruction
#[test]
fn filtered_out_v2_and_v4_entries_do_not_leak_into_paths_and_v4_keeps_prefix_reconstruction() {
    let mut v4 = index_header(3, 4);
    // Entry 0 (stage 1, dropped): "dir/hidden-stage1.txt" (21 bytes).
    v4.extend(record_v4(
        0,
        "dir/hidden-stage1.txt",
        1,
        FILE,
        1,
        flags_for(21, 1, false),
    ));
    // Entry 1 (stage 0, kept): strips 17 bytes -> "dir/", appends "visible.txt" -> "dir/visible.txt" (15 bytes).
    v4.extend(record_v4(
        17,
        "visible.txt",
        2,
        FILE,
        2,
        flags_for(15, 0, false),
    ));
    // Entry 2 (intent-to-add, dropped): strips 11 bytes -> "dir/", appends "ita.txt" -> "dir/ita.txt" (11 bytes).
    v4.extend(record_v4_ext(
        11,
        "ita.txt",
        flags_for(11, 0, true),
        EXT_INTENT_TO_ADD,
    ));
    push_checksum(&mut v4, 20);
    let ix4 = parse_with(
        &v4,
        Options {
            include_intent_to_add: false,
            ..default_options()
        },
    );
    assert!(ix4.declared == 3);
    assert!(ix4.entries.len() == 1);
    assert!(path_at(&ix4, 0) == "dir/visible.txt");
    assert!(ix4.paths.len() == 15);

    let mut v2 = index_header(2, 2);
    v2.extend(record(
        "dropped-conflict.txt",
        1,
        FILE,
        1,
        flags_for(20, 2, false),
        0,
        false,
    ));
    v2.extend(record(
        "kept.txt",
        2,
        FILE,
        2,
        flags_for(8, 0, false),
        0,
        false,
    ));
    push_checksum(&mut v2, 20);
    let ix2 = parse_with(&v2, default_options());
    assert!(ix2.declared == 2);
    assert!(ix2.entries.len() == 1);
    assert!(path_at(&ix2, 0) == "kept.txt");
    // The paths of version 2 stay in the bytes of the file, so there is no other copy to leak into.
    assert_eq!(ix2.paths, v2);

    // Zero-entry index with an optional extension stores no path bytes.
    let mut empty_ext = index_header(0, 2);
    empty_ext.extend(extension("TREE", b"0123456789abcdef"));
    push_checksum(&mut empty_ext, 20);
    let ix0 = parse(&empty_ext);
    assert!(ix0.entries.is_empty());
    assert!(ix0.paths.len() == 0);
}

/// bounded reads reject writerless FIFOs and oversized index or pointer files without hanging
#[test]
fn bounded_reads_reject_writerless_fifos_and_oversized_index_or_pointer_files_without_hanging() {
    let td = fresh("gi-bound");
    let base = td.clone();

    // 1. Writerless FIFO at `.git`, direct `read_gitfile` (TOCTOU swap), `commondir`, and `index`.
    let r_fifo = join(&base, "r-fifo");
    fs::make_dir_all(&r_fifo);
    let dot_fifo = join(&r_fifo, ".git");
    assert!(make_fifo(&dot_fifo));
    assert!(resolve_is_bad_gitfile(&r_fifo));
    let direct = git::read_gitfile(r_fifo.as_bytes(), dot_fifo.as_bytes());
    assert!(is_bad_gitfile(direct));

    let r_dir = join(&base, "r-dir");
    let r_git = join(&r_dir, ".git");
    fs::make_dir_all(&r_git);
    // Missing index returns empty and preserves forced SHA-256 object format.
    let empty_s1 = read_with(&r_git, default_options());
    assert!(empty_s1.entries.is_empty() && (empty_s1.object == Hash::Sha1));
    let empty_s256 = read_with(
        &r_git,
        Options {
            object: Some(Hash::Sha256),
            ..default_options()
        },
    );
    assert!(empty_s256.entries.is_empty() && (empty_s256.object == Hash::Sha256));

    let idx_path = join(&r_git, "index");
    assert!(make_fifo(&idx_path));
    assert!(matches!(
        read_io_kind(&r_git, default_options()),
        Some(libc::EINVAL)
    ));
    fs::remove(&idx_path);

    let cd_path = join(&r_git, "commondir");
    assert!(make_fifo(&cd_path));
    assert!(resolve_is_bad_gitfile(&r_dir));
    fs::remove(&cd_path);

    // 2. Exact 64 KiB valid pointers succeed; 64 KiB + 1 fails `BadGitFile` (and sparse `index` fails `Invalid`).
    let r_big = join(&base, "r-big");
    let big_dot_git = join(&r_big, ".git");
    let shared = join(&base, "shared");
    fs::make_dir_all(&r_big);
    fs::make_dir_all(&shared);
    let real_r_git = fs::resolve(&r_git);
    let real_shared = fs::resolve(&shared);
    let ok_gitfile_prefix = "gitdir: ../r-dir/.git";
    let pad_gitfile = MAX_POINTER_BYTES as usize - ok_gitfile_prefix.len();
    let ok_gitfile = format!("{ok_gitfile_prefix}{}", "\n".repeat(pad_gitfile));
    fs::write(&big_dot_git, ok_gitfile);
    assert!(resolve(&r_big).git_dir == real_r_git);
    let over_gitfile = format!("{ok_gitfile_prefix}{}", "\n".repeat(pad_gitfile + 1));
    fs::write(&big_dot_git, over_gitfile);
    assert!(resolve_is_bad_gitfile(&r_big));

    let ok_cd_prefix = "../../shared";
    let pad_cd = MAX_POINTER_BYTES as usize - ok_cd_prefix.len();
    let ok_cd = format!("{ok_cd_prefix}{}", "\n".repeat(pad_cd));
    fs::write(&cd_path, ok_cd);
    assert!(resolve(&r_dir).common_dir == real_shared);
    let over_cd = format!("{ok_cd_prefix}{}", "\n".repeat(pad_cd + 1));
    fs::write(&cd_path, over_cd);
    assert!(resolve_is_bad_gitfile(&r_dir));
    fs::remove(&cd_path);

    let sparse = std::fs::File::create(&idx_path).unwrap();
    sparse.set_len(MAX_INDEX_BYTES + 1).unwrap();
    assert!(matches!(
        read_io_kind(&r_git, default_options()),
        Some(libc::EINVAL)
    ));
    fs::remove(&idx_path);

    // 3. `index` and `commondir` as directories propagate `IsDir` (never `Index.empty()` or absent).
    fs::make_dir_all(&idx_path);
    assert!(matches!(
        read_io_kind(&r_git, default_options()),
        Some(libc::EISDIR)
    ));
    fs::remove_tree(&idx_path);

    fs::make_dir_all(&cd_path);
    assert!(matches!(resolve_io_kind(&r_dir), Some(libc::EISDIR)));

    // 4. Unreadable subdirectory propagates `Denied` instead of climbing into an ancestor repo.
    // SAFETY: `geteuid` only returns a number.
    if unsafe { libc::geteuid() } != 0 {
        let locked = join(&r_dir, "locked");
        fs::make_dir_all(&locked);
        assert!(run_chmod_bfd("000", &locked));
        let denied_kind = resolve_io_kind(&locked);
        run_chmod_bfd("700", locked);
        assert!(matches!(denied_kind, Some(libc::EACCES)));
    }
}

/// resolve reads commondir on a .git directory, validates targets, and rejects symlinked align dirs
#[test]
fn resolve_reads_commondir_on_a_git_directory_validates_targets_and_rejects_symlinked_align_dirs() {
    let td = fresh("gi-dir-cd");
    let base = td.clone();
    let repo = join(&base, "repo");
    let dot_git = join(&repo, ".git");
    let deep_a = join(&base, "deep/a");
    let deep_shared = join(&base, "deep/shared");
    let plain = join(&base, "plain");
    let link_a = join(&base, "link-a");
    fs::make_dir_all(&dot_git);
    fs::make_dir_all(&deep_a);
    fs::make_dir_all(&deep_shared);
    fs::write(&plain, "x");
    assert!(mk_symlink_bfd(deep_a, &link_a));

    // Symlink ahead of `..` inside `commondir` expands before folding `..`.
    trk_write(&dot_git, "commondir", "../../link-a/../shared\n");
    let found = resolve(&repo);
    assert!(found.git_dir == join(fs::resolve(&repo), ".git"));
    assert!(found.common_dir == fs::resolve(&deep_shared));

    // Missing or non-directory `commondir` targets fail `BadGitFile`.
    trk_write(&dot_git, "commondir", "../../missing\n");
    assert!(resolve_is_bad_gitfile(&repo));
    trk_write(dot_git, "commondir", "../../plain\n");
    assert!(resolve_is_bad_gitfile(&repo));

    // `is_real_dir_below` accepts real directories and refuses symlink segments.
    let real_sub = join(&repo, "real/nested");
    fs::make_dir_all(&real_sub);
    assert!(mk_symlink_bfd("real", join(&repo, "alias")));
    assert!(is_real_dir_below(repo.as_bytes(), b"real"));
    assert!(is_real_dir_below(repo.as_bytes(), b"real/nested"));
    assert!(!is_real_dir_below(repo.as_bytes(), b"alias"));
    assert!(!is_real_dir_below(repo.as_bytes(), b"alias/nested"));
    assert!(!is_real_dir_below(repo.as_bytes(), b""));
    assert!(!is_real_dir_below(repo.as_bytes(), b"real/"));
    assert!(!is_real_dir_below(repo.as_bytes(), b"real//nested"));
    assert!(!is_real_dir_below(repo.as_bytes(), b"."));
    assert!(!is_real_dir_below(repo.as_bytes(), b".."));
    assert!(!is_real_dir_below(repo.as_bytes(), b"real/.."));
}

/// v4 prefix compression following a sparse directory validates boundary segments and trailing slashes
#[test]
fn v4_prefix_compression_following_a_sparse_directory_validates_boundary_segments_and_trailing_slashes()
 {
    let docs = record_v4_sparse(0, "docs/", 5);
    let after_docs = 12 + docs.len();
    let sdir = Some(Error::UnsupportedExtension(signature("sdir")));

    // Normal entries extending or trimming the trailing `/` of `docs/` stay deferred for `sdir`.
    let child = record_v4(0, "a.txt", 1, FILE, 1, flags_for(10, 0, false));
    assert!(v4_pair_err(&docs, &child, true, false) == sdir);
    assert!(v4_pair_err(&docs, &child, false, false) == Some(Error::BadPath(12)));

    let reslash = record_v4(1, "/a.txt", 1, FILE, 1, flags_for(10, 0, false));
    assert!(v4_pair_err(&docs, &reslash, true, false) == sdir);

    let trimmed_file = record_v4(1, "", 1, FILE, 1, flags_for(4, 0, false));
    assert!(v4_pair_err(&docs, &trimmed_file, true, false) == sdir);

    // Nested sparse dir and an identical sparse dir (`keep == p.len()`, clamped to `trimmed`).
    let nested_sparse = record_v4_sparse(0, "sub/", 9);
    assert!(v4_pair_err(&docs, &nested_sparse, true, false) == sdir);
    assert!(v4_pair_err(&docs, &nested_sparse, false, false) == Some(Error::BadPath(12)));

    let same_sparse = record_v4_sparse(0, "", 5);
    assert!(v4_pair_err(&docs, &same_sparse, true, false) == sdir);

    // Stripping a file's basename down to its parent directory (`keep == p.len()` with `strip > 0`).
    let deep_file = record_v4(0, "a/b/c", 1, FILE, 1, flags_for(5, 0, false));
    let parent_sparse = record_v4_sparse(1, "", 4);
    assert!(v4_pair_err(&deep_file, &parent_sparse, true, false) == sdir);
    assert!(
        v4_pair_err(&deep_file, &parent_sparse, false, false)
            == Some(Error::BadPath(12 + deep_file.len()))
    );

    // A normal entry inheriting `docs/` keeps its trailing `/` and is rejected immediately.
    let same_normal = record_v4(0, "", 1, FILE, 1, flags_for(5, 0, false));
    assert!(v4_pair_err(&docs, &same_normal, true, false) == Some(Error::BadPath(after_docs)));

    // Double slash, dot, and dot-dot segments after `docs/` are rejected immediately even with `sdir`.
    let double_slash_sparse = record_v4_sparse(0, "/", 6);
    assert!(
        v4_pair_err(&docs, &double_slash_sparse, true, false) == Some(Error::BadPath(after_docs))
    );

    let mut bad_csum = index_header(2, 4);
    bad_csum.extend_from_slice(&docs);
    bad_csum.extend_from_slice(&double_slash_sparse);
    bad_csum.extend(extension("sdir", b""));
    push_checksum(&mut bad_csum, 20);
    let last = bad_csum.len() - 1;
    bad_csum[last] ^= 1;
    assert!(parse_err_sized(&bad_csum, Some(Hash::Sha1)) == Some(Error::BadPath(after_docs)));

    let double_slash_file = record_v4(0, "/a", 1, FILE, 1, flags_for(7, 0, false));
    assert!(
        v4_pair_err(&docs, &double_slash_file, true, false) == Some(Error::BadPath(after_docs))
    );

    let dotdot_sparse = record_v4_sparse(0, "../", 8);
    assert!(v4_pair_err(&docs, &dotdot_sparse, true, false) == Some(Error::BadPath(after_docs)));

    let dot_sparse = record_v4_sparse(0, "./", 7);
    assert!(v4_pair_err(&docs, &dot_sparse, true, false) == Some(Error::BadPath(after_docs)));

    let dotdot_file = record_v4(0, "../a", 1, FILE, 1, flags_for(9, 0, false));
    assert!(v4_pair_err(&docs, &dotdot_file, true, false) == Some(Error::BadPath(after_docs)));

    // Stripping into `..` or `.` right before appending `/` is rejected immediately.
    let near_dotdot = record_v4(0, "a/..b", 1, FILE, 1, flags_for(5, 0, false));
    let slash_after_dotdot = record_v4_sparse(1, "/", 5);
    assert!(
        v4_pair_err(&near_dotdot, &slash_after_dotdot, true, false)
            == Some(Error::BadPath(12 + near_dotdot.len()))
    );

    let near_dot = record_v4(0, "a/.b", 1, FILE, 1, flags_for(4, 0, false));
    let slash_after_dot = record_v4_sparse(1, "/", 4);
    assert!(
        v4_pair_err(&near_dot, &slash_after_dot, true, false)
            == Some(Error::BadPath(12 + near_dot.len()))
    );

    // Stripping into exact `.git` right before appending `/` is rejected immediately (even with
    // `sdir` and before checksum verification), never deferred as a sparse directory.
    let near_git = record_v4(0, ".gitx", 1, FILE, 1, flags_for(5, 0, false));
    let after_git = 12 + near_git.len();
    let slash_after_git = record_v4_sparse(1, "/", 5);
    assert!(
        v4_pair_err(&near_git, &slash_after_git, true, false) == Some(Error::BadPath(after_git))
    );
    let mut git_bad_csum = index_header(2, 4);
    git_bad_csum.extend_from_slice(&near_git);
    git_bad_csum.extend_from_slice(&slash_after_git);
    git_bad_csum.extend(extension("sdir", b""));
    push_checksum(&mut git_bad_csum, 20);
    let git_last = git_bad_csum.len() - 1;
    git_bad_csum[git_last] ^= 1;
    assert!(parse_err_sized(&git_bad_csum, Some(Hash::Sha1)) == Some(Error::BadPath(after_git)));

    let nested_near_git = record_v4(0, "a/.gitx", 1, FILE, 1, flags_for(7, 0, false));
    let slash_after_nested_git = record_v4_sparse(1, "/", 7);
    assert!(
        v4_pair_err(&nested_near_git, &slash_after_nested_git, true, false)
            == Some(Error::BadPath(12 + nested_near_git.len()))
    );

    let trimmed_git_file = record_v4(1, "", 1, FILE, 1, flags_for(4, 0, false));
    assert!(
        v4_pair_err(&near_git, &trimmed_git_file, true, false) == Some(Error::BadPath(after_git))
    );

    // Stripping a one-letter sparse directory to `keep == 1` still rejects Windows drive prefixes.
    let drive_dir = record_v4_sparse(0, "C/", 2);
    let after_drive = 12 + drive_dir.len();
    let drive_file = record_v4(1, ":a", 1, FILE, 1, flags_for(3, 0, false));
    assert!(v4_pair_err(&drive_dir, &drive_file, true, false) == Some(Error::BadPath(after_drive)));
    let drive_sparse = record_v4_sparse(1, ":/", 3);
    assert!(
        v4_pair_err(&drive_dir, &drive_sparse, true, false) == Some(Error::BadPath(after_drive))
    );

    // An empty split-index replacement after a sparse directory requires both `sdir` and `link`.
    let split_empty = record_v4(5, "", 1, FILE, 1, flags_for(0, 0, false));
    assert!(v4_pair_err(&docs, &split_empty, true, false) == Some(Error::BadPath(after_docs)));
    assert!(v4_pair_err(&docs, &split_empty, true, true) == sdir);
}

/// directory-mode entries require trailing slash, skip-worktree and sdir
#[test]
fn directory_mode_entries_require_trailing_slash_skip_worktree_and_sdir() {
    let bad0 = Some(Error::BadPath(12));
    let sdir = Some(Error::UnsupportedExtension(signature("sdir")));
    let link = Some(Error::UnsupportedExtension(signature("link")));

    // v3 directory mode without a trailing slash is rejected immediately, with or without `sdir`.
    let v3_no_slash = record(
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
    let v3_no_skip_ext = record("docs", 1, MODE_DIR, 0, flags_for(4, 0, true), 0, true);
    let v3_no_skip_plain = record("docs", 1, MODE_DIR, 0, flags_for(4, 0, false), 0, false);
    let v3_slash_no_ext = record("docs/", 1, MODE_DIR, 0, flags_for(5, 0, false), 0, false);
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
    let v3_perm_no_slash = record(
        "docs",
        1,
        0o40_755,
        0,
        flags_for(4, 0, true),
        EXT_SKIP_WORKTREE,
        true,
    );
    let v3_perm_slash = record(
        "docs/",
        1,
        0o40_755,
        0,
        flags_for(5, 0, true),
        EXT_SKIP_WORKTREE,
        true,
    );
    assert!(single_entry_err(3, &v3_perm_no_slash, false, false) == bad0);
    assert!(single_entry_err(3, &v3_perm_no_slash, true, false) == bad0);
    assert!(single_entry_err(3, &v3_perm_slash, true, false) == bad0);

    // Root-only `/` with directory mode and skip-worktree is rejected immediately.
    let v3_root_slash = record(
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
    let v3_split_dir = record(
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
    let v3_valid_dir = record(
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

    let v4_valid_dir = record_v4_sparse(0, "docs/", 5);
    assert!(single_entry_err(4, &v4_valid_dir, true, false) == sdir);
    assert!(single_entry_err(4, &v4_valid_dir, false, false) == bad0);

    // v4 directory mode without trailing slash, without skip-worktree, or with extra permission bits.
    let v4_no_slash = record_v4_sparse(0, "docs", 4);
    assert!(single_entry_err(4, &v4_no_slash, false, false) == bad0);
    assert!(single_entry_err(4, &v4_no_slash, true, false) == bad0);
    assert!(single_entry_bad_csum_err(4, &v4_no_slash) == bad0);

    let v4_no_skip = record_v4_mode_ext(0, "docs", 4, MODE_DIR, 0);
    let v4_slash_no_skip = record_v4_mode_ext(0, "docs/", 5, MODE_DIR, 0);
    let v4_perm_no_slash = record_v4_mode_ext(0, "docs", 4, 0o40_755, EXT_SKIP_WORKTREE);
    assert!(single_entry_err(4, &v4_no_skip, false, false) == bad0);
    assert!(single_entry_err(4, &v4_no_skip, true, false) == bad0);
    assert!(single_entry_err(4, &v4_slash_no_skip, true, false) == bad0);
    assert!(single_entry_err(4, &v4_perm_no_slash, false, false) == bad0);

    // v4 prefix compression: stripping `docs/` down to `docs` under directory mode, or inheriting a
    // normal `docs` path under directory mode without adding `/`, fails immediately; an invalid
    // leading `MODE_DIR` `docs` fails at entry 0 before a derived child entry is read.
    let after_v4_dir = 12 + v4_valid_dir.len();
    let v4_trimmed_dir = record_v4_sparse(1, "", 4);
    assert!(
        v4_pair_err(&v4_valid_dir, &v4_trimmed_dir, true, false)
            == Some(Error::BadPath(after_v4_dir))
    );

    let v4_file_docs = record_v4(0, "docs", 1, FILE, 1, flags_for(4, 0, false));
    let after_v4_file = 12 + v4_file_docs.len();
    let v4_same_as_dir = record_v4_sparse(0, "", 4);
    assert!(
        v4_pair_err(&v4_file_docs, &v4_same_as_dir, false, false)
            == Some(Error::BadPath(after_v4_file))
    );
    assert!(
        v4_pair_err(&v4_file_docs, &v4_same_as_dir, true, false)
            == Some(Error::BadPath(after_v4_file))
    );

    let v4_add_slash_dir = record_v4_sparse(0, "/", 5);
    assert!(v4_pair_err(&v4_file_docs, &v4_add_slash_dir, true, false) == sdir);
    assert!(
        v4_pair_err(&v4_file_docs, &v4_add_slash_dir, false, false)
            == Some(Error::BadPath(after_v4_file))
    );

    let v4_child = record_v4(0, "/a.txt", 1, FILE, 1, flags_for(10, 0, false));
    assert!(v4_pair_err(&v4_no_slash, &v4_child, false, false) == bad0);
    assert!(v4_pair_err(&v4_no_slash, &v4_child, true, false) == bad0);
}

/// v4 fast-path dot-tail tracking preserves dot state across long segments and filters
#[test]
fn v4_fast_path_dot_tail_tracking_preserves_dot_state_across_long_segments_and_filters() {
    // `a/.gitignore` -> `a/.gitignore2` (len > 4 stays dot-leading!) -> `a/.git` / `a/..` / `a/.`.
    let r0 = record_v4(0, "a/.gitignore", 1, FILE, 1, flags_for(12, 0, false));
    let r1 = record_v4(0, "2", 2, FILE, 1, flags_for(13, 0, false));
    let off2 = 12 + r0.len() + r1.len();
    let r2_git = record_v4(7, "", 3, FILE, 1, flags_for(6, 0, false));
    let r2_dd = record_v4(10, ".", 3, FILE, 1, flags_for(4, 0, false));
    let r2_d = record_v4(10, "", 3, FILE, 1, flags_for(3, 0, false));
    assert!(parse_err(&make_v4_triple(&r0, &r1, &r2_git)) == Some(Error::BadPath(off2)));
    assert!(parse_err(&make_v4_triple(&r0, &r1, &r2_dd)) == Some(Error::BadPath(off2)));
    assert!(parse_err(&make_v4_triple(&r0, &r1, &r2_d)) == Some(Error::BadPath(off2)));

    // Valid sibling after `a/.gitignore2` and strip back into a dot-segment crossing `/`.
    let r2_ok = record_v4(7, "x", 3, FILE, 1, flags_for(7, 0, false));
    assert!(parse_err(&make_v4_triple(&r0, &r1, &r2_ok)).is_none());

    let d0 = record_v4(0, "a/.hidden/sub/f", 1, FILE, 1, flags_for(15, 0, false));
    let d1 = record_v4(11, "git", 2, FILE, 1, flags_for(7, 0, false));
    assert!(v4_pair_err(&d0, &d1, false, false).is_none());
    let d0_g = record_v4(0, "a/.gxxx/sub/f", 1, FILE, 1, flags_for(13, 0, false));
    let d1_git = record_v4(9, "it", 2, FILE, 1, flags_for(6, 0, false));
    assert!(v4_pair_err(&d0_g, &d1_git, false, false) == Some(Error::BadPath(12 + d0_g.len())));

    // Filtered-out dot-leading entry followed by kept invalid `a/.git` and valid sibling.
    let f0 = record_v4(0, "a/.gitignore", 1, FILE, 1, flags_for(12, 1, false));
    let f1 = record_v4(0, "2", 2, FILE, 1, flags_for(13, 2, false));
    let f_bad_off = 12 + f0.len() + f1.len();
    assert!(parse_err(&make_v4_triple(&f0, &f1, &r2_git)) == Some(Error::BadPath(f_bad_off)));
    let f_ok_buf = &make_v4_triple(&f0, &f1, &r2_ok);
    let ix = parse(f_ok_buf);
    assert_eq!((ix.entries.len(), ix.paths.len()), (1, 7));
}

/// v4 strip boundaries, empty indices, SIMD chunk edges, and embedded NUL hints
#[test]
fn v4_strip_boundaries_empty_indices_simd_chunk_edges_and_embedded_nul_hints() {
    // 0-entry SHA-1, SHA-256, and Auto across v2/v4.
    let mut e2_1 = index_header(0, 2);
    push_checksum(&mut e2_1, 20);
    let mut e4_2 = index_header(0, 4);
    push_checksum(&mut e4_2, 32);
    assert!(parse_err_sized(&e2_1, None).is_none());
    assert!(parse_err_sized(&e4_2, None).is_none());
    assert!(parse_err_sized(&e4_2, Some(Hash::Sha256)).is_none());

    // v4 strip == 0, strip == prev_len, empty suffix, and strip > prev_len.
    let s0 = record_v4(0, "a/bc", 1, FILE, 1, flags_for(4, 0, false));
    let s1_append = record_v4(0, "d", 2, FILE, 1, flags_for(5, 0, false));
    let s2_empty_suf = record_v4(2, "", 3, FILE, 1, flags_for(3, 0, false));
    assert!(parse_err(&make_v4_triple(&s0, &s1_append, &s2_empty_suf)).is_none());
    let s_full = record_v4(4, "z", 2, FILE, 1, flags_for(1, 0, false));
    assert!(v4_pair_err(&s0, &s_full, false, false).is_none());
    let s_ovr = record_v4(5, "z", 2, FILE, 1, flags_for(1, 0, false));
    assert!(v4_pair_err(&s0, &s_ovr, false, false) == Some(Error::BadPath(12 + s0.len() + 62)));
    let s_trail = record_v4(2, "", 2, FILE, 1, flags_for(2, 0, false));
    assert!(v4_pair_err(&s0, &s_trail, false, false) == Some(Error::BadPath(12 + s0.len())));

    // v4 keep == 1 Windows drive-letter boundary.
    let c0 = record_v4(0, "c/x", 1, FILE, 1, flags_for(3, 0, false));
    let c1 = record_v4(2, ":y", 2, FILE, 1, flags_for(3, 0, false));
    assert!(v4_pair_err(&c0, &c1, false, false) == Some(Error::BadPath(12 + c0.len())));

    // Embedded NUL inside hinted path length reports BadPath (not Truncated).
    let nul_p = b"ab\0cd";
    let rn = record(&nul_p, 1, FILE, 1, flags_for(5, 0, false), 0, false);
    assert!(single_entry_err(2, &rn, false, false) == Some(Error::BadPath(12)));

    // SIMD 16/32/64-byte chunk boundary paths (valid and invalid at exact seam).
    let mut p31 = vec![97; 31];
    p31.extend_from_slice("/x".as_bytes());
    assert!(
        single_entry_err(
            2,
            &record(&p31, 1, FILE, 1, flags_for(33, 0, false), 0, false),
            false,
            false
        )
        .is_none()
    );
    let mut p31_dot = vec![97; 31];
    p31_dot.extend_from_slice("/.".as_bytes());
    assert!(
        single_entry_err(
            2,
            &record(&p31_dot, 1, FILE, 1, flags_for(33, 0, false), 0, false),
            false,
            false
        ) == Some(Error::BadPath(12))
    );
    let mut p63 = vec![97; 63];
    p63.extend_from_slice("//b".as_bytes());
    assert!(
        single_entry_err(
            2,
            &record(&p63, 1, FILE, 1, flags_for(66, 0, false), 0, false),
            false,
            false
        ) == Some(Error::BadPath(12))
    );

    // Index.list across prefix-length dispatch buckets (0, 2, 4, 5, 13, 18 bytes) and filters.
    let mut lbuf = index_header(4, 3);
    lbuf.extend(record(
        "a/one",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    lbuf.extend(record(
        "pkg/git/index/x",
        1,
        FILE,
        1,
        flags_for(15, 1, false),
        0,
        false,
    ));
    lbuf.extend(record(
        "src/compiler/llvm/a",
        1,
        FILE,
        1,
        flags_for(19, 0, true),
        EXT_SKIP_WORKTREE,
        true,
    ));
    lbuf.extend(record(
        "src/compiler/opt/b",
        1,
        FILE,
        1,
        flags_for(18, 0, false),
        0,
        false,
    ));
    push_checksum(&mut lbuf, 20);
    let ix = parse_with(&lbuf, Options::all());
    let no_skip = Options {
        include_skip_worktree: false,
        ..default_options()
    };
    assert!(
        listed(&ix, "", Options::all()).len() == 4
            && listed(&ix, "", default_options()).len() == 3
            && listed(&ix, "a/", Options::all()).len() == 1
            && listed(&ix, "pkg/", Options::all()).len() == 1
            && listed(&ix, "nope/", Options::all()).len() == 0
            && listed(&ix, "src/compiler/", Options::all()).len() == 2
            && listed(&ix, "src/compiler/llvm/", Options::all()).len() == 1
            && listed(&ix, "src/compiler/", no_skip).len() == 1
    );
}

/// Index.list enforces slash boundary without trailing slash and exposes coupled fields read-only
#[test]
fn index_list_enforces_slash_boundary_without_trailing_slash_and_exposes_coupled_fields_read_only()
{
    let mut buf = index_header(10, 2);
    buf.extend(record(
        "0123456789abcdef/z",
        1,
        FILE,
        1,
        flags_for(18, 0, false),
        0,
        false,
    ));
    buf.extend(record(
        "0123456789abcdefg/w",
        1,
        FILE,
        1,
        flags_for(19, 0, false),
        0,
        false,
    ));
    buf.extend(record(
        "a/one",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    buf.extend(record(
        "ab/two",
        1,
        FILE,
        1,
        flags_for(6, 0, false),
        0,
        false,
    ));
    buf.extend(record(
        "abcdefg/x",
        1,
        FILE,
        1,
        flags_for(9, 0, false),
        0,
        false,
    ));
    buf.extend(record(
        "abcdefgh/y",
        1,
        FILE,
        1,
        flags_for(10, 0, false),
        0,
        false,
    ));
    buf.extend(record("src", 1, FILE, 1, flags_for(3, 0, false), 0, false));
    buf.extend(record(
        "src/a",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    buf.extend(record(
        "src/conflict",
        1,
        FILE,
        1,
        flags_for(12, 1, false),
        0,
        false,
    ));
    buf.extend(record(
        "src2/a",
        1,
        FILE,
        1,
        flags_for(6, 0, false),
        0,
        false,
    ));
    push_checksum(&mut buf, 20);
    let ix = parse_with(&buf, Options::all());
    let all = Options::all();
    let def = default_options();

    // Segment boundary across all prefix-length dispatch buckets (1->2, 3->4, 7->8, 16->17).
    assert!(listed_z(&ix, "a", all) == b"one\x00");
    assert!(listed_z(&ix, "src", def) == b"a\x00");
    assert!(listed_z(&ix, "src/", def) == b"a\x00");
    assert!(listed_z(&ix, "src", all) == b"a\x00conflict\x00");
    assert!(listed_z(&ix, "src/", all) == b"a\x00conflict\x00");
    assert!(listed_z(&ix, "abcdefg", all) == b"x\x00");
    assert!(listed_z(&ix, "0123456789abcdef", all) == b"z\x00");
    assert!(listed(&ix, "sr", all).len() == 0);
    assert!(listed(&ix, "/", all).len() == 0);
    assert!(listed(&ix, "src//", all).len() == 0);

    // Sealed coupled fields remain readable on Index, Entry, and Listed.
    assert!(ix.entries.len() == 10 && ix.paths.len() > 0);
    let items = listed(&ix, "src", def);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].entry.mode, FILE);
    assert_eq!(items[0].path, b"a");
    assert_eq!(ix.path(items[0].entry), b"src/a");
}

/// Index.list binary search matches linear scan on sorted, unsorted, duplicate, non-canonical v4, and 0xFF paths
#[test]
fn index_list_binary_search_matches_linear_scan_on_sorted_unsorted_duplicate_non_canonical_v4_and_0xff_paths()
 {
    // Sorted v2 with 32/64-byte path seams, duplicates, 0xFF bytes, and non-NUL padding.
    let p64 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let p65 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab";
    let p32 = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let p33 = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbc";
    let mut s2 = index_header(12, 2);
    s2.extend(record(p64, 1, FILE, 1, flags_for(64, 0, false), 0, false));
    s2.extend(record(p65, 1, FILE, 1, flags_for(65, 0, false), 0, false));
    s2.extend(record(p32, 1, FILE, 1, flags_for(32, 0, false), 0, false));
    s2.extend(record(p33, 1, FILE, 1, flags_for(33, 0, false), 0, false));
    s2.extend(record("src", 1, FILE, 1, flags_for(3, 0, false), 0, false));
    s2.extend(record(
        "src/a",
        1,
        FILE,
        1,
        flags_for(5, 1, false),
        0,
        false,
    ));
    s2.extend(record(
        "src/a",
        1,
        FILE,
        2,
        flags_for(5, 2, false),
        0,
        false,
    ));
    s2.extend(record(
        "src/b",
        1,
        FILE,
        3,
        flags_for(5, 0, false),
        0,
        false,
    ));
    s2.extend(record(
        "src0/x",
        1,
        FILE,
        1,
        flags_for(6, 0, false),
        0,
        false,
    ));
    s2.extend(record(
        "src-/x",
        1,
        FILE,
        1,
        flags_for(6, 0, false),
        0,
        false,
    ));
    s2.extend(record(
        b"src/\xFF",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    s2.extend(record(
        b"z/\xFF\xFE/leaf",
        1,
        FILE,
        1,
        flags_for(9, 0, false),
        0,
        false,
    ));
    // Note: "src0/x" precedes "src-/x" and "src/\xFF", so this buffer is intentionally unsorted!
    push_checksum(&mut s2, 20);
    let ix_u2 = parse_with(&s2, Options::all());
    assert!(!ix_u2.sorted);
    assert!(listed_z(&ix_u2, "src", Options::all()) == b"a\x00a\x00b\x00\xFF\x00");
    assert!(listed_z(&ix_u2, "src/", default_options()) == b"b\x00\xFF\x00");

    // Strictly sorted v2 including 64/65-byte seam, 32/33-byte seam, and 0xFF separator neighbor.
    let mut ok2 = index_header(11, 2);
    ok2.extend(record(p64, 1, FILE, 1, flags_for(64, 0, false), 0, false));
    ok2.extend(record(p65, 1, FILE, 1, flags_for(65, 0, false), 0, false));
    ok2.extend(record(p32, 1, FILE, 1, flags_for(32, 0, false), 0, false));
    ok2.extend(record(p33, 1, FILE, 1, flags_for(33, 0, false), 0, false));
    ok2.extend(record("src", 1, FILE, 1, flags_for(3, 0, false), 0, false));
    ok2.extend(record(
        "src-/x",
        1,
        FILE,
        1,
        flags_for(6, 0, false),
        0,
        false,
    ));
    ok2.extend(record(
        "src/a",
        1,
        FILE,
        1,
        flags_for(5, 1, false),
        0,
        false,
    ));
    ok2.extend(record(
        "src/a",
        1,
        FILE,
        2,
        flags_for(5, 2, false),
        0,
        false,
    ));
    ok2.extend(record(
        "src/b",
        1,
        FILE,
        3,
        flags_for(5, 0, false),
        0,
        false,
    ));
    ok2.extend(record(
        "src0/x",
        1,
        FILE,
        1,
        flags_for(6, 0, false),
        0,
        false,
    ));
    ok2.extend(record(
        b"z\xFF/leaf",
        1,
        FILE,
        1,
        flags_for(7, 0, false),
        0,
        false,
    ));
    push_checksum(&mut ok2, 20);
    let ix_s2 = parse_with(&ok2, Options::all());
    assert!(ix_s2.sorted);
    assert!(listed_z(&ix_s2, "src", Options::all()) == b"a\x00a\x00b\x00");
    assert!(listed_z(&ix_s2, "src/", default_options()) == b"b\x00");
    assert!(listed_z(&ix_s2, "src-", Options::all()) == b"x\x00");
    assert!(listed_z(&ix_s2, "src0", Options::all()) == b"x\x00");
    assert!(listed(&ix_s2, "sr", Options::all()).len() == 0);
    assert!(listed(&ix_s2, "z", Options::all()).len() == 0);
    assert!(listed(&ix_s2, "/", Options::all()).len() == 0);
    assert!(listed(&ix_s2, "src//", Options::all()).len() == 0);

    // Reversed 65->64 seam sets sorted = false.
    let mut rev2 = index_header(2, 2);
    rev2.extend(record(p65, 1, FILE, 1, flags_for(65, 0, false), 0, false));
    rev2.extend(record(p64, 1, FILE, 1, flags_for(64, 0, false), 0, false));
    push_checksum(&mut rev2, 20);
    assert!(!(parse_with(&rev2, Options::all())).sorted);

    // Non-canonical v4 strip (prev[keep] == bytes[after]) degrades conservatively to sorted = false.
    let mut nc4 = index_header(2, 4);
    nc4.extend(record_v4(0, "src/b", 1, FILE, 1, flags_for(5, 0, false)));
    nc4.extend(record_v4(3, "c/a", 1, FILE, 1, flags_for(5, 0, false)));
    push_checksum(&mut nc4, 20);
    let ix_nc4 = parse_with(&nc4, Options::all());
    assert!(!ix_nc4.sorted);
    assert!(listed_z(&ix_nc4, "src", Options::all()) == b"b\x00a\x00");
}

/// v2 SHA-256 64-byte padding truncation, EOF prev-path seam, and v4 long-keep slab copy
#[test]
fn v2_sha_256_64_byte_padding_truncation_eof_prev_path_seam_and_v4_long_keep_slab_copy() {
    // SHA-256 v2 entry with 64-byte path needs 74 + 64 + 6 = 144 bytes; truncating 3 pad bytes
    // before the 32-byte checksum must still fail Truncated at entry start (12), not BadExtension.
    let p64 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let mut bad = index_header(1, 2);
    bad.extend(stat_words(1, FILE, 1, 32));
    bad.push(0);
    bad.push(64);
    bad.extend_from_slice(p64.as_bytes());
    bad.push(0);
    bad.push(0);
    bad.push(0);
    push_checksum(&mut bad, 32);
    let bad_err = parse_err_sized(&bad, Some(Hash::Sha256));
    assert!(bad_err == Some(Error::Truncated(12)));

    // Last two short v2 entries where entry 0 runs slow ('.git' suffix-safe '.gitignore') and entry 1
    // starts within 64 bytes of EOF (guards prev_w slice in parse_v23_run_h).
    let mut eof2 = index_header(3, 2);
    eof2.extend(record(
        "a/one",
        1,
        FILE,
        1,
        flags_for(5, 0, false),
        0,
        false,
    ));
    eof2.extend(record(
        "b/.keep",
        1,
        FILE,
        1,
        flags_for(7, 0, false),
        0,
        false,
    ));
    eof2.extend(record("c/z", 1, FILE, 1, flags_for(3, 0, false), 0, false));
    push_checksum(&mut eof2, 20);
    let ix_eof = parse_with(&eof2, Options::all());
    assert!(ix_eof.entries.len() == 3 && ix_eof.sorted);

    // v4 keep > 64 bytes, 32-byte slash boundary, and filtered entry returning to slab fast path.
    let deep = "d1/d2/d3/d4/d5/d6/d7/d8/d9/d10/d11/d12/d13/d14/d15/d16/d17/d18/d19/d20/";
    let d_a = format!("{deep}{}", "alpha.blood");
    let mut v4 = index_header(3, 4);
    v4.extend(record_v4(
        0,
        &d_a,
        1,
        FILE,
        1,
        flags_for(d_a.len(), 0, false),
    ));
    v4.extend(record_v4(
        11,
        "beta.blood",
        1,
        FILE,
        2,
        flags_for(deep.len() + 10, 1, false),
    ));
    v4.extend(record_v4(
        10,
        "gamma.blood",
        1,
        FILE,
        3,
        flags_for(deep.len() + 11, 0, false),
    ));
    push_checksum(&mut v4, 20);
    let ix_v4 = parse_with(&v4, default_options());
    assert!(ix_v4.entries.len() == 2 && ix_v4.sorted);
    assert!(listed_z(&ix_v4, "d1/d2", default_options()) == b"d3/d4/d5/d6/d7/d8/d9/d10/d11/d12/d13/d14/d15/d16/d17/d18/d19/d20/alpha.blood\x00d3/d4/d5/d6/d7/d8/d9/d10/d11/d12/d13/d14/d15/d16/d17/d18/d19/d20/gamma.blood\x00");
}

/// last_slash_after_in and cmp_dir_prefix handle exact 32-byte and empty boundaries
#[test]
fn last_slash_after_in_and_cmp_dir_prefix_handle_exact_32_byte_and_empty_boundaries() {
    assert_eq!(after_last_slash(b""), 0);
    assert_eq!(after_last_slash(b"abc/"), 4);
    assert_eq!(after_last_slash(&[&b"/"[..], &[b'a'; 31]].concat()), 1);
    assert_eq!(after_last_slash(&[&b"x/"[..], &[b'a'; 32]].concat()), 2);
    assert_eq!(after_last_slash(&[b'a'; 32]), 0);
    let empty = Index::empty(Hash::Sha1);
    assert!(empty.sorted && listed(&empty, "src", Options::all()).is_empty());
}
