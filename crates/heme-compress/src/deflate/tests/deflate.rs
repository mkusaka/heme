//! `pkg/deflate/deflate_tests.blood`.
use super::*;

pub(crate) const ONE_KEY6: u64 = hash_factor(6);

#[derive(Clone, Copy, Debug)]
pub(crate) enum Frame {
    Raw,
    Zlib,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum BlockEnd {
    More,
    Final,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TierKind {
    Small,
    Heap,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum EmitKind {
    K64,
    K1,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FastKind {
    W12,
    W11,
    W10,
    W9,
    W12Tail,
    W11Tail,
    W10Tail,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SlabMatcher {
    Pairs2_14,
    Pairs8_14,
    Pairs2_16,
    Pairs8_16,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum DeferExpect {
    TakeFirst,
    DeferSecond,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum DistOneCheck {
    Any,
    Required,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ScratchUse {
    Fresh,
    Shared,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PrefixInput {
    TruncatedScratch,
    FullOneShot,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ScanDir {
    Forward,
    Reverse,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FastDistCase {
    UnassignedCode,
    FusedDistOob,
    SplitDistOob,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum HuffDistKind {
    Uniform,
    Medium,
    LargePeak,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PayloadPattern {
    Mod3,
    HashPrefix(u64),
    RawHash,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TapeShape {
    Fill,
    Periodic,
    Prng,
    MixedPrng,
    Lz77,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LinksTier {
    pub(crate) n: u64,
    pub(crate) bits: u32,
    pub(crate) heads: u64,
    pub(crate) places: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FastSpec {
    pub(crate) kind: FastKind,
    pub(crate) min_tbl: u64,
    pub(crate) min_used: u64,
    pub(crate) min_dlen: u64,
    pub(crate) ok_dlen: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SlabGuard {
    pub(crate) dlen: u64,
    pub(crate) at: u64,
    pub(crate) stop: u64,
    pub(crate) off: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LazyCase {
    pub(crate) len1: u64,
    pub(crate) len2: u64,
    pub(crate) expect: DeferExpect,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ReservedSym {
    pub(crate) lead: u64,
    pub(crate) trail: u64,
    pub(crate) c0: u32,
    pub(crate) w0: u64,
    pub(crate) c1: u32,
    pub(crate) w1: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct BitBuf {
    pub(crate) bytes: Vec<u8>,
    pub(crate) acc: u64,
    pub(crate) nb: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct RawVector {
    pub(crate) label: &'static str,
    pub(crate) stream_hex: &'static str,
    pub(crate) want: &'static str,
}

#[derive(Clone, Debug)]
pub(crate) struct ErrVector {
    pub(crate) label: &'static str,
    pub(crate) frame: Frame,
    pub(crate) stream_hex: &'static str,
    pub(crate) max_out: u64,
    pub(crate) want: Error,
}

#[derive(Clone, Debug)]
pub(crate) struct PrefixCase {
    pub(crate) label: &'static str,
    pub(crate) frame: Frame,
    pub(crate) stream_hex: &'static str,
    pub(crate) max_out: u64,
    pub(crate) want: InflatePrefix,
    pub(crate) want_text: &'static str,
}

pub(crate) const DYN_1000_HEX: &str = "edcaa10d00300804c0555e31400740215e561314fac3feb27334e1f4e1b283530a4f0fd5309a17b24ab4fcd08cc7d5c83261f3e6cd3fe607";

pub(crate) const NARROW_WINDOW_ZLIB_HEX: &str = "081db3896bdcc21377ac8f65b143cef46b36bfef04afeb3097120a54dc3a35d1f9c03bddd0dfc93de5ff1e6cfbfa533d7ebd669dcef4fb212c9fadafb0257147289ecf509d73fa1d13fbffb32529abbfefaecd527db67fd1944edeec099fc28eb9bdfc909717c5ba727f61fd750f86c89522dee676471be64efe5de5f367c782e299721f2e3319f6b3f4579614b2acfbbca7f15ce4e2ef3ec7a74e51669b704d84ebab659077fe81105ba98d6b5a6b9298378bde5d36a77a8bedbac8a4b907cffc39e377437219a790c13ebf55d7b3aea4cde79f1e5825cf20f33c7966835ffd6731b793b555fbef15ae3698a5f42fc6d751c23ae1cd218d438b3b234f2637db27ce5c9db463c1fc63c77f9ffb14deeba09f9f34afcff9b3ec6999eb192a87220ead4d4a7c7e9e777dde1dfdd04dbf565e6dbe92dfa475e8dcfdead8bdaa8cdb1f5ad5ae505eefffe8cface2a3cf634d145bb7ed4c299ac77ff5e6cda857566eced718edef5c3839b7e350a3f3dcb0e3da97a76924ece994cb383ef3ffbfd99375b40f4cb7e37f19f5ff6b5c7644835df54af64dd7f9cbdc5b16b8bddfb220aeb947efebdaf45f2726097d343fb08e559adf28c76634660669cc00007128a0da";

pub(crate) const HELLO_STORED_HEX: &str = "010500faff68656c6c6f";

pub(crate) const HELLO_FIXED_HEX: &str = "cb48cdc9c90700";

pub(crate) const HELLO_ZLIB_STORED_HEX: &str = "7801010500faff68656c6c6f062c0215";

pub(crate) const HELLO_ZLIB_FIXED_HEX: &str = "789ccb48cdc9c90700062c0215";

pub(crate) const EMPTY_ZLIB_HEX: &str = "789c030000000001";

pub(crate) const FDICT_ZLIB_HEX: &str = "78bb00000001030000000001";

pub(crate) const RAW_VECTORS: [RawVector; 5] = [
    RawVector {
        label: "stored hello",
        stream_hex: HELLO_STORED_HEX,
        want: "hello",
    },
    RawVector {
        label: "fixed hello",
        stream_hex: HELLO_FIXED_HEX,
        want: "hello",
    },
    RawVector {
        label: "overlapping abc",
        stream_hex: "4b4c4a4e248400",
        want: "abcabcabcabcabcabcabcabcabcabcabcabc",
    },
    RawVector {
        label: "empty fixed",
        stream_hex: "0300",
        want: "",
    },
    RawVector {
        label: "empty dist AAA",
        stream_hex: "05e001040000000010000000000000000008000000000000000000000000000000000000000000000084",
        want: "AAA",
    },
];

pub(crate) const ERR_VECTORS: [ErrVector; 13] = [
    ErrVector {
        label: "match over cap",
        frame: Frame::Raw,
        stream_hex: "4b4c4a4e248400",
        max_out: 4,
        want: Error::OutputTooLarge,
    },
    ErrVector {
        label: "stored over cap",
        frame: Frame::Raw,
        stream_hex: HELLO_STORED_HEX,
        max_out: 4,
        want: Error::OutputTooLarge,
    },
    ErrVector {
        label: "stored cap zero",
        frame: Frame::Raw,
        stream_hex: HELLO_STORED_HEX,
        max_out: 0,
        want: Error::OutputTooLarge,
    },
    ErrVector {
        label: "bad stored nlen",
        frame: Frame::Raw,
        stream_hex: "010500000068656c6c6f",
        max_out: 20,
        want: Error::Malformed,
    },
    ErrVector {
        label: "reserved block type",
        frame: Frame::Raw,
        stream_hex: "0700",
        max_out: 20,
        want: Error::Malformed,
    },
    ErrVector {
        label: "incomplete dist tree",
        frame: Frame::Raw,
        stream_hex: "05c12108853010005038e38fc28ad1683b61c568340a2b46a35158b19dd128ac188d4661c568340a2b46a3ed8415cbffffff",
        max_out: 4_096,
        want: Error::Malformed,
    },
    ErrVector {
        label: "too many litlen",
        frame: Frame::Raw,
        stream_hex: "f5caa10d00300804c0555e31400740215e561314fac3feb27334e1f4e1b283530a4f0fd5309a17b24ab4fcd08cc7d5c83261f3e6cd3fe607",
        max_out: 1_000,
        want: Error::Malformed,
    },
    ErrVector {
        label: "too many dist",
        frame: Frame::Raw,
        stream_hex: "eddea10d00300804c0555e31400740215e561314fac3feb27334e1f4e1b283530a4f0fd5309a17b24ab4fcd08cc7d5c83261f3e6cd3fe607",
        max_out: 1_000,
        want: Error::Malformed,
    },
    ErrVector {
        label: "truncated empty fixed",
        frame: Frame::Raw,
        stream_hex: "03",
        max_out: 0,
        want: Error::Truncated,
    },
    ErrVector {
        label: "truncated stored body",
        frame: Frame::Raw,
        stream_hex: "010500faff68656c6c",
        max_out: 5,
        want: Error::Truncated,
    },
    ErrVector {
        label: "zlib bad checksum",
        frame: Frame::Zlib,
        stream_hex: "789ccb48cdc9c90700062c0214",
        max_out: 64,
        want: Error::ChecksumMismatch,
    },
    ErrVector {
        label: "zlib trailing byte",
        frame: Frame::Zlib,
        stream_hex: "789ccb48cdc9c90700062c021500",
        max_out: 64,
        want: Error::Malformed,
    },
    ErrVector {
        label: "zlib preset dict",
        frame: Frame::Zlib,
        stream_hex: "782000000001cb48cdc9c90700",
        max_out: 64,
        want: Error::UnsupportedDictionary,
    },
];

pub(crate) const ADLER_FF_VECTORS: [(u64, u32); 16] = [
    (0, 1),
    (15, 0x7797_0ef2),
    (16, 0x8788_0ff1),
    (17, 0x9878_10f0),
    (31, 0xee3e_1ee2),
    (32, 0x0e2e_1fe1),
    (33, 0x2f0e_20e0),
    (2_047, 0xe9f2_f76b),
    (2_048, 0xe26b_f86a),
    (2_049, 0xdbe3_f969),
    (4_095, 0x9070_efe3),
    (4_096, 0x8161_f0e2),
    (4_097, 0x7351_f1e1),
    (5_552, 0xf18f_9b8c),
    (8_192, 0xf4a3_e1d2),
    (8_193, 0xd783_e2d1),
];

pub(crate) const LINKS_TIERS: [LinksTier; 10] = [
    LinksTier {
        n: 1_025,
        bits: 12,
        heads: 4_096,
        places: 4_096,
    },
    LinksTier {
        n: 2_048,
        bits: 12,
        heads: 4_096,
        places: 4_096,
    },
    LinksTier {
        n: 2_049,
        bits: 14,
        heads: 16_384,
        places: 16_384,
    },
    LinksTier {
        n: 4_096,
        bits: 14,
        heads: 16_384,
        places: 16_384,
    },
    LinksTier {
        n: 4_097,
        bits: 15,
        heads: 32_768,
        places: 32_768,
    },
    LinksTier {
        n: 16_384,
        bits: 15,
        heads: 32_768,
        places: 32_768,
    },
    LinksTier {
        n: 16_385,
        bits: 16,
        heads: 65_536,
        places: 65_536,
    },
    LinksTier {
        n: 262_144,
        bits: 16,
        heads: 65_536,
        places: 65_536,
    },
    LinksTier {
        n: 262_145,
        bits: 17,
        heads: 131_072,
        places: 65_536,
    },
    LinksTier {
        n: 1_000_000,
        bits: 17,
        heads: 131_072,
        places: 65_536,
    },
];

pub(crate) const STORED_COUNTS: [(u64, u64); 6] = [
    (0, 1),
    (1, 1),
    (65_535, 1),
    (65_536, 2),
    (131_070, 2),
    (131_071, 3),
];

pub(crate) const PICK_MOST_CASES: [(u64, u64); 7] = [
    (0, 9),
    (499, 9),
    (500, 10),
    (1_499, 10),
    (1_500, 11),
    (3_999, 11),
    (4_000, 12),
];

pub(crate) const TINY_SAMPLES_HEX: [&str; 9] = [
    "", "61", "ff", "6869", "0a00", "feff", "616263", "90ff00", "ffffff",
];

pub(crate) const L3_MORE2_HEX: [(&str, u64); 3] = [
    ("c92400c92445cdcb", 4),
    ("5b6e00005b6ecf6763", 5),
    ("92490092498a9a97", 4),
];

pub(crate) const KRAFT_ERR_CASES: [(&str, Alphabet); 8] = [
    ("0000", Alphabet::Literals),
    ("0000", Alphabet::CodeLengths),
    ("01", Alphabet::CodeLengths),
    ("02", Alphabet::Distances),
    ("0102", Alphabet::Distances),
    ("0202", Alphabet::Distances),
    ("010101", Alphabet::Distances),
    ("10", Alphabet::Distances),
];

pub(crate) const DIST_TREE_32: [u8; 32] = [
    1, 2, 3, 4, 5, 6, 8, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11,
    11, 11, 11, 11, 11, 12, 12,
];

pub(crate) const DIST_TREE_30: [u8; 30] = [
    1, 2, 3, 4, 5, 6, 8, 10, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11,
    11, 11, 11, 11, 11,
];

pub(crate) const SKEW_16: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 15];

pub(crate) const RESERVED_SYMS: [ReservedSym; 6] = [
    ReservedSym {
        lead: 0,
        trail: 0,
        c0: 0xc6,
        w0: 8,
        c1: 0,
        w1: 0,
    },
    ReservedSym {
        lead: 80,
        trail: 400,
        c0: 0xc6,
        w0: 8,
        c1: 0,
        w1: 0,
    },
    ReservedSym {
        lead: 0,
        trail: 0,
        c0: 0xc7,
        w0: 8,
        c1: 0,
        w1: 0,
    },
    ReservedSym {
        lead: 80,
        trail: 400,
        c0: 0xc7,
        w0: 8,
        c1: 0,
        w1: 0,
    },
    ReservedSym {
        lead: 80,
        trail: 400,
        c0: 0xc5,
        w0: 8,
        c1: 30,
        w1: 5,
    },
    ReservedSym {
        lead: 80,
        trail: 400,
        c0: 0xc5,
        w0: 8,
        c1: 31,
        w1: 5,
    },
];

pub(crate) const FAST_SPECS: [FastSpec; 7] = [
    FastSpec {
        kind: FastKind::W12,
        min_tbl: 5_120,
        min_used: 130,
        min_dlen: 1_056,
        ok_dlen: 2_048,
    },
    FastSpec {
        kind: FastKind::W11,
        min_tbl: 2_560,
        min_used: 66,
        min_dlen: 1_056,
        ok_dlen: 2_048,
    },
    FastSpec {
        kind: FastKind::W10,
        min_tbl: 1_280,
        min_used: 66,
        min_dlen: 1_056,
        ok_dlen: 2_048,
    },
    FastSpec {
        kind: FastKind::W9,
        min_tbl: 640,
        min_used: 66,
        min_dlen: 1_056,
        ok_dlen: 2_048,
    },
    FastSpec {
        kind: FastKind::W12Tail,
        min_tbl: 5_120,
        min_used: 128,
        min_dlen: 104,
        ok_dlen: 256,
    },
    FastSpec {
        kind: FastKind::W11Tail,
        min_tbl: 2_560,
        min_used: 64,
        min_dlen: 104,
        ok_dlen: 256,
    },
    FastSpec {
        kind: FastKind::W10Tail,
        min_tbl: 1_280,
        min_used: 64,
        min_dlen: 104,
        ok_dlen: 256,
    },
];

pub(crate) const SLAB_2_14_GUARDS: [SlabGuard; 9] = [
    SlabGuard {
        dlen: 0,
        at: 0,
        stop: 0,
        off: 16_704,
    },
    SlabGuard {
        dlen: 16,
        at: 0,
        stop: 1,
        off: 16_704,
    },
    SlabGuard {
        dlen: 2_048,
        at: 32,
        stop: 32,
        off: 16_704,
    },
    SlabGuard {
        dlen: 2_048,
        at: 33,
        stop: 32,
        off: 16_704,
    },
    SlabGuard {
        dlen: 2_048,
        at: 1_900,
        stop: 2_032,
        off: 16_704,
    },
    SlabGuard {
        dlen: 2_048,
        at: 0,
        stop: 32,
        off: 16_703,
    },
    SlabGuard {
        dlen: 2_048,
        at: 0,
        stop: 32,
        off: 64_513,
    },
    SlabGuard {
        dlen: 2_048,
        at: 0,
        stop: 1_025,
        off: 16_704,
    },
    SlabGuard {
        dlen: 2_048,
        at: 0,
        stop: u64::MAX,
        off: 16_704,
    },
];

pub(crate) const SLAB_8_14_GUARDS: [SlabGuard; 7] = [
    SlabGuard {
        dlen: 0,
        at: 0,
        stop: 0,
        off: 16_704,
    },
    SlabGuard {
        dlen: 16,
        at: 0,
        stop: 1,
        off: 16_704,
    },
    SlabGuard {
        dlen: 2_048,
        at: 32,
        stop: 32,
        off: 16_704,
    },
    SlabGuard {
        dlen: 2_048,
        at: 1_900,
        stop: 2_032,
        off: 16_704,
    },
    SlabGuard {
        dlen: 2_048,
        at: 0,
        stop: 257,
        off: 16_704,
    },
    SlabGuard {
        dlen: 2_048,
        at: 0,
        stop: 32,
        off: 16_703,
    },
    SlabGuard {
        dlen: 2_048,
        at: 0,
        stop: 32,
        off: 65_281,
    },
];

pub(crate) const SLAB_2_16_GUARDS: [SlabGuard; 8] = [
    SlabGuard {
        dlen: 1_100,
        at: 32,
        stop: 32,
        off: 65_856,
    },
    SlabGuard {
        dlen: 1_100,
        at: 33,
        stop: 32,
        off: 65_856,
    },
    SlabGuard {
        dlen: 32,
        at: 0,
        stop: 1,
        off: 65_856,
    },
    SlabGuard {
        dlen: 33,
        at: 0,
        stop: 1,
        off: 65_856,
    },
    SlabGuard {
        dlen: 64,
        at: 0,
        stop: 32,
        off: 65_856,
    },
    SlabGuard {
        dlen: 1_100,
        at: 0,
        stop: 32,
        off: 65_855,
    },
    SlabGuard {
        dlen: 1_100,
        at: 0,
        stop: 32,
        off: 128_321,
    },
    SlabGuard {
        dlen: 1_100,
        at: 0,
        stop: 1_025,
        off: 65_856,
    },
];

pub(crate) const SLAB_8_16_GUARDS: [SlabGuard; 8] = [
    SlabGuard {
        dlen: 1_100,
        at: 16,
        stop: 16,
        off: 65_856,
    },
    SlabGuard {
        dlen: 1_100,
        at: 17,
        stop: 16,
        off: 65_856,
    },
    SlabGuard {
        dlen: 16,
        at: 0,
        stop: 1,
        off: 65_856,
    },
    SlabGuard {
        dlen: 17,
        at: 0,
        stop: 1,
        off: 65_856,
    },
    SlabGuard {
        dlen: 32,
        at: 0,
        stop: 16,
        off: 65_856,
    },
    SlabGuard {
        dlen: 1_100,
        at: 0,
        stop: 513,
        off: 65_856,
    },
    SlabGuard {
        dlen: 1_100,
        at: 0,
        stop: 16,
        off: 65_855,
    },
    SlabGuard {
        dlen: 1_100,
        at: 0,
        stop: 16,
        off: 128_833,
    },
];

pub(crate) const LAZY_16_CASES: [LazyCase; 4] = [
    LazyCase {
        len1: 5,
        len2: 40,
        expect: DeferExpect::DeferSecond,
    },
    LazyCase {
        len1: 23,
        len2: 40,
        expect: DeferExpect::DeferSecond,
    },
    LazyCase {
        len1: 24,
        len2: 40,
        expect: DeferExpect::TakeFirst,
    },
    LazyCase {
        len1: 5,
        len2: 5,
        expect: DeferExpect::TakeFirst,
    },
];

pub(crate) const PREFIX_CASES: [PrefixCase; 18] = [
    PrefixCase {
        label: "raw empty 0",
        frame: Frame::Raw,
        stream_hex: "0300",
        max_out: 0,
        want: InflatePrefix::Complete {
            written: 0,
            consumed: 2,
        },
        want_text: "",
    },
    PrefixCase {
        label: "raw empty 10",
        frame: Frame::Raw,
        stream_hex: "0300",
        max_out: 10,
        want: InflatePrefix::Complete {
            written: 0,
            consumed: 2,
        },
        want_text: "",
    },
    PrefixCase {
        label: "raw eof 0",
        frame: Frame::Raw,
        stream_hex: "",
        max_out: 0,
        want: InflatePrefix::NeedInput {
            written: 0,
            consumed: 0,
        },
        want_text: "",
    },
    PrefixCase {
        label: "raw 03",
        frame: Frame::Raw,
        stream_hex: "03",
        max_out: 0,
        want: InflatePrefix::NeedInput {
            written: 0,
            consumed: 1,
        },
        want_text: "",
    },
    PrefixCase {
        label: "raw hello cap 0",
        frame: Frame::Raw,
        stream_hex: HELLO_FIXED_HEX,
        max_out: 0,
        want: InflatePrefix::PrefixReached {
            written: 0,
            consumed: 1,
        },
        want_text: "",
    },
    PrefixCase {
        label: "zlib empty 0",
        frame: Frame::Zlib,
        stream_hex: EMPTY_ZLIB_HEX,
        max_out: 0,
        want: InflatePrefix::Complete {
            written: 0,
            consumed: 8,
        },
        want_text: "",
    },
    PrefixCase {
        label: "zlib empty 10",
        frame: Frame::Zlib,
        stream_hex: EMPTY_ZLIB_HEX,
        max_out: 10,
        want: InflatePrefix::Complete {
            written: 0,
            consumed: 8,
        },
        want_text: "",
    },
    PrefixCase {
        label: "zlib eof",
        frame: Frame::Zlib,
        stream_hex: "",
        max_out: 0,
        want: InflatePrefix::NeedInput {
            written: 0,
            consumed: 0,
        },
        want_text: "",
    },
    PrefixCase {
        label: "zlib 1 byte",
        frame: Frame::Zlib,
        stream_hex: "78",
        max_out: 10,
        want: InflatePrefix::NeedInput {
            written: 0,
            consumed: 0,
        },
        want_text: "",
    },
    PrefixCase {
        label: "zlib header only",
        frame: Frame::Zlib,
        stream_hex: "789c",
        max_out: 0,
        want: InflatePrefix::NeedInput {
            written: 0,
            consumed: 2,
        },
        want_text: "",
    },
    PrefixCase {
        label: "zlib hello cap 0",
        frame: Frame::Zlib,
        stream_hex: "789ccb48cdc9c90700",
        max_out: 0,
        want: InflatePrefix::PrefixReached {
            written: 0,
            consumed: 3,
        },
        want_text: "",
    },
    PrefixCase {
        label: "stored hdr cap 0",
        frame: Frame::Raw,
        stream_hex: "010500faff",
        max_out: 0,
        want: InflatePrefix::PrefixReached {
            written: 0,
            consumed: 5,
        },
        want_text: "",
    },
    PrefixCase {
        label: "stored hdr cap 5",
        frame: Frame::Raw,
        stream_hex: "010500faff",
        max_out: 5,
        want: InflatePrefix::NeedInput {
            written: 0,
            consumed: 5,
        },
        want_text: "",
    },
    PrefixCase {
        label: "stored partial 5",
        frame: Frame::Raw,
        stream_hex: "010500faff68656c",
        max_out: 5,
        want: InflatePrefix::NeedInput {
            written: 3,
            consumed: 8,
        },
        want_text: "hel",
    },
    PrefixCase {
        label: "stored partial 3",
        frame: Frame::Raw,
        stream_hex: "010500faff68656c",
        max_out: 3,
        want: InflatePrefix::PrefixReached {
            written: 3,
            consumed: 8,
        },
        want_text: "hel",
    },
    PrefixCase {
        label: "stored partial 2",
        frame: Frame::Raw,
        stream_hex: "010500faff68656c",
        max_out: 2,
        want: InflatePrefix::PrefixReached {
            written: 2,
            consumed: 7,
        },
        want_text: "he",
    },
    PrefixCase {
        label: "stored full 5",
        frame: Frame::Raw,
        stream_hex: HELLO_STORED_HEX,
        max_out: 5,
        want: InflatePrefix::Complete {
            written: 5,
            consumed: 10,
        },
        want_text: "hello",
    },
    PrefixCase {
        label: "two stored empty",
        frame: Frame::Raw,
        stream_hex: "000500faff68656c6c6f010000ffff",
        max_out: 5,
        want: InflatePrefix::Complete {
            written: 5,
            consumed: 15,
        },
        want_text: "hello",
    },
];

pub(crate) const CONST_DYN_RAW: [u8; 223] = [
    0x95, 0x91, 0x49, 0x92, 0x84, 0x20, 0x10, 0x45, 0xaf, 0xf2, 0xdd, 0x57, 0x18, 0x3d, 0x0f, 0xd1,
    0x8b, 0x3a, 0x0b, 0xc8, 0x20, 0x16, 0x8a, 0x02, 0x8a, 0x72, 0xfa, 0x4e, 0xb4, 0x22, 0xaa, 0x97,
    0xf6, 0x5b, 0x11, 0xfc, 0x24, 0x79, 0x09, 0xb1, 0x95, 0x98, 0x66, 0xd3, 0xdc, 0xc0, 0xbd, 0x4b,
    0x03, 0x94, 0x5b, 0xd1, 0xcd, 0xfd, 0x18, 0xe0, 0x16, 0xe9, 0x11, 0x29, 0xb6, 0x2c, 0x6f, 0x10,
    0x4e, 0xff, 0x60, 0x64, 0x54, 0xd7, 0x6f, 0xe0, 0x54, 0x94, 0x4c, 0x6c, 0xa1, 0xcc, 0x22, 0x29,
    0xca, 0x72, 0x80, 0x35, 0xd3, 0xec, 0x3c, 0x9d, 0xd5, 0xa1, 0x42, 0x18, 0x5b, 0x33, 0xac, 0x70,
    0x0a, 0xdc, 0x96, 0x33, 0xd3, 0xcc, 0x7c, 0xcc, 0x17, 0x4a, 0x85, 0x96, 0xa5, 0xc3, 0xe2, 0x52,
    0x8d, 0xd6, 0x25, 0x2c, 0x72, 0x35, 0x83, 0xb6, 0xdb, 0x5d, 0x42, 0x30, 0x15, 0x91, 0x25, 0xf7,
    0x2c, 0xec, 0x1a, 0x57, 0x3c, 0x3d, 0xbf, 0xbc, 0xbe, 0xbd, 0x7f, 0x7c, 0x7e, 0x7d, 0x3f, 0x56,
    0x60, 0x04, 0x38, 0x81, 0x86, 0x80, 0x20, 0x76, 0xd5, 0xd3, 0x93, 0xfc, 0xe9, 0x75, 0xc6, 0xb5,
    0x42, 0x62, 0xb6, 0x6c, 0x72, 0x26, 0x30, 0x6c, 0xfd, 0xd8, 0x5e, 0xa8, 0xbf, 0xbf, 0xdf, 0xd7,
    0x19, 0x1d, 0xca, 0x20, 0x35, 0xb4, 0x35, 0x1c, 0x9d, 0x6b, 0x6e, 0xa1, 0x44, 0xf9, 0x28, 0x45,
    0x74, 0x25, 0x85, 0x48, 0xcc, 0xab, 0x7a, 0x77, 0x3f, 0xe4, 0x0f, 0xfb, 0x43, 0x5f, 0x40, 0x16,
    0xa0, 0x0a, 0xd0, 0x85, 0xff, 0x4c, 0x54, 0xe1, 0xf1, 0x4c, 0x67, 0xbf, 0xa9, 0xfe, 0x05,
];

pub(crate) fn budget_inflate_scratch_raw(
    input: &[u8],
    options: Options,
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Result<u64, Error> {
    let _budget = AllocBudget::new(0);
    inflate_with_scratch_into(input, options, scratch, out)
}

pub(crate) fn budget_inflate_scratch_zlib(
    input: &[u8],
    options: Options,
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Result<u64, Error> {
    let _budget = AllocBudget::new(0);
    inflate_zlib_with_scratch_into(input, options, scratch, out)
}

pub(crate) fn budget_inflate_into(
    input: &[u8],
    options: Options,
    out: &mut Vec<u8>,
) -> Result<u64, Error> {
    let _budget = AllocBudget::new(0);
    inflate_into(input, options, out)
}

pub(crate) fn budget_inflate_zlib_into(
    input: &[u8],
    options: Options,
    out: &mut Vec<u8>,
) -> Result<u64, Error> {
    let _budget = AllocBudget::new(0);
    inflate_zlib_into(input, options, out)
}

pub(crate) fn budget_inflate_consumed_tiny(
    input: &[u8],
    options: Options,
    max_window: u64,
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Result<InflatedInto, Error> {
    let _budget = AllocBudget::new(0);
    inflate_consumed_with_scratch_into(input, options, max_window, scratch, out)
}

pub(crate) fn budget_inflate_consumed_tiny_oneshot(
    input: &[u8],
    options: Options,
    max_window: u64,
    out: &mut Vec<u8>,
) -> Result<InflatedInto, Error> {
    let _budget = AllocBudget::new(0);
    inflate_consumed_into(input, options, max_window, out)
}

pub(crate) fn budget_deflate_into(src: &[u8], out: &mut Vec<u8>) {
    let _budget = AllocBudget::new(0);
    deflate_into(src, out);
}

pub(crate) fn budget_deflate_heap_tiered(src: &[u8], out: &mut Vec<u8>) {
    let _budget = AllocBudget::new(4);
    deflate_into(src, out);
}

pub(crate) fn budget_deflate_scratch_raw(
    src: &[u8],
    level: u8,
    scratch: &mut CompressScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let _budget = AllocBudget::new(0);
    deflate_level_with_scratch_into(src, level, scratch, out)
}

pub(crate) fn budget_deflate_scratch_default(
    src: &[u8],
    scratch: &mut CompressScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let _budget = AllocBudget::new(0);
    deflate_with_scratch_into(src, scratch, out)
}

pub(crate) fn budget_deflate_scratch_zlib(
    src: &[u8],
    level: u8,
    scratch: &mut CompressScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let _budget = AllocBudget::new(0);
    deflate_zlib_level_with_scratch_into(src, level, scratch, out)
}

pub(crate) fn raw_outcome(bytes: &[u8], max_out: u64) -> Result<Vec<u8>, Error> {
    match 'try_1: {
        Ok(Ok(match inflate_raw(bytes, max_out) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(err) => Err(err),
    }
}

pub(crate) fn ok_probe(
    bytes: &[u8],
    max_out: u64,
    n: u64,
    b0: u8,
    bi: u64,
    bv: u8,
    blast: u8,
) -> bool {
    matches!(raw_outcome(bytes, max_out), Ok(g) if g.len() as u64 == n && g[0] == b0 && g[bi as usize] == bv && g[(n - 1) as usize] == blast)
}

pub(crate) fn const_decode_probe() -> bool {
    let (mut cs, mut cw) = (code_empty(), code_empty());
    let mut lens_wide: [u8; 40] = [0u8; 40];
    lens_wide[0] = 1;
    lens_wide[39] = 1;
    ok_probe(
        &[0xf3, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00],
        64,
        5,
        72,
        0,
        72,
        111,
    ) && ok_probe(
        &[0x01, 0x03, 0x00, 0xfc, 0xff, 0x41, 0x42, 0x43],
        64,
        3,
        65,
        0,
        65,
        67,
    ) && ok_probe(&CONST_DYN_RAW, 572, 508, 116, 4, 113, 46)
        && code_set_root(&[1, 2, 2], 10, true, &mut cs) == 1
        && cs.max_len == 2
        && code_set_root(&lens_wide, 10, false, &mut cw) == 1
        && cw.sorted[0] == 0
        && cw.sorted[1] == 39
}

pub(crate) static CONST_DECODE_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| const_decode_probe());

pub(crate) fn const_deflate_probe() -> u64 {
    let mut data: Vec<u8> = Vec::<u8>::with_capacity(64);
    for i in 0..64u64 {
        data.push((97 + (i % 5)) as u8);
    }
    let dv = &data[..];
    if extend_match(dv, 0, 5, 0, 59) != 59 {
        return 1;
    }
    if extend_match(dv, 0, 6, 0, 58) != 0 {
        return 2;
    }
    if extend_match(dv, 0, 5, 4, 59) != 59 {
        return 3;
    }
    if extend_match(dv, 0, 5, 0, 258) != 0 {
        return 4;
    }
    if extend_match(dv, 0, 60, 0, 4) != 4 {
        return 5;
    }
    if extend_match(dv, 0, 55, 0, 8) != 8 {
        return 6;
    }
    if extend_match(dv, 0, 64, 3, 5) != 3 {
        return 7;
    }
    0
}

pub(crate) static DEFLATE_EXTEND_CONST_PROBE: std::sync::LazyLock<u64> =
    std::sync::LazyLock::new(|| const_deflate_probe());

pub(crate) fn zero_step() -> Step {
    make_step(0, 0, 0, 0, 0)
}

pub(crate) fn vec_u8_filled(n: u64, b: u8) -> Vec<u8> {
    vec![b; n as usize]
}

pub(crate) fn code_is_whole(code: &Code) -> bool {
    code.used[15] == 32_768
}

pub(crate) fn new_block_plan() -> BlockPlan {
    BlockPlan {
        lit_lens: [0u8; 288],
        dist_lens: [0u8; 32],
        cl_lens: [0u8; 20],
        run_syms: [0u8; 320],
        run_extras: [0u8; 320],
        run_len: 0,
        hlit: 257,
        hdist: 1,
        hclen: 4,
    }
}

pub(crate) fn hex(s: &str) -> Vec<u8> {
    match rt::enc::hex_decode_vec(s) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "{}", rt::text(&[&"invalid hex fixture: ", &s]));
            Vec::new()
        }
    }
}

pub(crate) fn fill_alpha_64(buf: &mut Vec<u8>) {
    for i in 0..buf.len() as u64 {
        buf[i as usize] = (buf[i as usize] & 63) + 48;
    }
}

pub(crate) fn set_u8(dst: &mut [u8], pairs: &[(u64, u8)]) {
    for &(i, v) in pairs.iter() {
        dst[i as usize] = v;
    }
}

pub(crate) fn set_u32(dst: &mut [u32], pairs: &[(u64, u32)]) {
    for &(i, v) in pairs.iter() {
        dst[i as usize] = v;
    }
}

pub(crate) fn copy_into_u8(dst: &mut Vec<u8>, src: &[u8]) {
    dst.clear();
    dst.extend_from_slice(src);
}

pub(crate) fn plant_match(buf: &mut Vec<u8>, dst: u64, src: u64, len: u64) {
    for j in 0..len {
        buf[(dst + j) as usize] = buf[(src + j) as usize];
    }
    buf[(dst + len) as usize] = buf[(src + len) as usize] ^ 0xff;
}

pub(crate) fn prng_bytes(seed: u64, n: u64) -> Vec<u8> {
    let (mut out, mut x) = (Vec::<u8>::with_capacity(n as usize), seed);
    for _ in 0..n {
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        out.push((x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 56) as u8);
    }
    out
}

pub(crate) fn assert_bytes_eq(label: &str, got: &[u8], want: &[u8]) {
    assert!(
        got == want,
        "{}",
        rt::text(&[
            &label,
            &": len got=",
            &(got.len() as u64),
            &" want=",
            &(want.len() as u64)
        ])
    );
}

pub(crate) fn expect_err(label: &str, got: Option<Error>, want: Error) {
    rt::assert_text(
        &label,
        &(match got {
            Some(err) => rt::shown_text(&err),
            None => Str::lit("Ok"),
        }),
        &rt::shown_text(&want),
    );
}

pub(crate) fn raw_err(bytes: &[u8], max_out: u64) -> Option<Error> {
    match inflate_raw(bytes, max_out) {
        Ok(_) => None,
        Err(e) => Some(e),
    }
}

pub(crate) fn inflate_opts_err(frame: Frame, bytes: &[u8], opts: Options) -> Option<Error> {
    match frame {
        Frame::Raw => match inflate(bytes, opts) {
            Ok(_) => None,
            Err(e) => Some(e),
        },
        Frame::Zlib => match inflate_zlib(bytes, opts) {
            Ok(_) => None,
            Err(e) => Some(e),
        },
    }
}

pub(crate) fn cleared_scratch_err(
    frame: Frame,
    bytes: &[u8],
    opts: Options,
    sc: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Option<Error> {
    out.clear();
    scratch_err(frame, bytes, opts, sc, out)
}

pub(crate) fn scratch_err(
    frame: Frame,
    bytes: &[u8],
    opts: Options,
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Option<Error> {
    match frame {
        Frame::Raw => match inflate_with_scratch_into(bytes, opts, scratch, out) {
            Ok(_) => None,
            Err(e) => Some(e),
        },
        Frame::Zlib => match inflate_zlib_with_scratch_into(bytes, opts, scratch, out) {
            Ok(_) => None,
            Err(e) => Some(e),
        },
    }
}

pub(crate) fn into_err(
    frame: Frame,
    bytes: &[u8],
    opts: Options,
    out: &mut Vec<u8>,
) -> Option<Error> {
    match frame {
        Frame::Raw => match inflate_into(bytes, opts, out) {
            Ok(_) => None,
            Err(e) => Some(e),
        },
        Frame::Zlib => match inflate_zlib_into(bytes, opts, out) {
            Ok(_) => None,
            Err(e) => Some(e),
        },
    }
}

pub(crate) fn consumed_err(
    bytes: &[u8],
    opts: Options,
    max_window: u64,
    out: &mut Vec<u8>,
) -> Option<Error> {
    match inflate_consumed_into(bytes, opts, max_window, out) {
        Ok(_) => None,
        Err(e) => Some(e),
    }
}

pub(crate) fn consumed_scratch_err(
    bytes: &[u8],
    opts: Options,
    max_window: u64,
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Option<Error> {
    match inflate_consumed_with_scratch_into(bytes, opts, max_window, scratch, out) {
        Ok(_) => None,
        Err(e) => Some(e),
    }
}

pub(crate) fn zlib_consumed_scratch_err(
    bytes: &[u8],
    opts: Options,
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Option<Error> {
    match inflate_zlib_consumed_with_scratch_into(bytes, opts, scratch, out) {
        Ok(_) => None,
        Err(e) => Some(e),
    }
}

pub(crate) fn exact_err(bytes: &[u8], expected: u64, max_blocks: u64) -> Option<Error> {
    match inflate_into_exact(bytes, expected, max_blocks) {
        Ok(_) => None,
        Err(e) => Some(e),
    }
}

pub(crate) fn prefix_scratch_err(
    frame: Frame,
    bytes: &[u8],
    opts: Options,
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Option<Error> {
    match frame {
        Frame::Raw => match inflate_prefix_with_scratch_into(bytes, opts, WINDOW, scratch, out) {
            Ok(_) => None,
            Err(e) => Some(e),
        },
        Frame::Zlib => match inflate_zlib_prefix_with_scratch_into(bytes, opts, scratch, out) {
            Ok(_) => None,
            Err(e) => Some(e),
        },
    }
}

pub(crate) fn kraft_err(lengths: &[u8], alphabet: Alphabet) -> Option<Error> {
    match kraft_counts(lengths, alphabet) {
        Ok(_) => None,
        Err(e) => Some(e),
    }
}

pub(crate) fn decode_one_err(
    bits: &mut Bits,
    lit: &Code,
    dist: &Code,
    pos: &mut u64,
    dst: &mut [u8],
) -> Option<Error> {
    match decode_one_code(b"", bits, lit, dist, 10, 3, WINDOW, 4, pos, dst) {
        Ok(_) => None,
        Err(e) => Some(e),
    }
}

pub(crate) fn assert_raw_rt(packed: &[u8], want: &[u8]) -> Result<(), Error> {
    assert!(&inflate_raw(packed, want.len() as u64)? == want);
    Ok(())
}

pub(crate) fn deflate_check_max(src: &[u8], lv: u8, max_len: Option<u64>) -> Result<(), Error> {
    let c = deflate_level(src, lv);
    if let Some(lim) = max_len {
        assert!((c.len() as u64) <= lim);
    }
    assert_raw_exact(&c, src)
}

pub(crate) fn assert_raw_exact(packed: &[u8], want: &[u8]) -> Result<(), Error> {
    let mut dec: Vec<u8> = Vec::<u8>::with_capacity(want.len());
    assert!(
        inflate_consumed_into(
            packed,
            Options {
                max_out: want.len() as u64,
                max_blocks: DEFAULT_MAX_BLOCKS,
                size_hint: 0
            },
            WINDOW,
            &mut dec
        )? == (InflatedInto {
            written: want.len() as u64,
            consumed: packed.len() as u64
        })
    );
    assert!(&dec == want);
    Ok(())
}

pub(crate) fn check_scratch_eq(
    frame: Frame,
    data: &[u8],
    opts: Options,
    want: &[u8],
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    out.clear();
    let got = match frame {
        Frame::Raw => inflate_with_scratch_into(data, opts, scratch, out)?,
        Frame::Zlib => inflate_zlib_with_scratch_into(data, opts, scratch, out)?,
    };
    assert_eq!(got, want.len() as u64);
    assert!(out == want);
    Ok(())
}

pub(crate) fn check_consumed_eq(
    data: &[u8],
    opts: Options,
    want_c: u64,
    want: &[u8],
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    out.clear();
    assert!(
        inflate_consumed_with_scratch_into(data, opts, WINDOW, scratch, out)?
            == (InflatedInto {
                written: want.len() as u64,
                consumed: want_c
            })
    );
    assert!(out == want);
    Ok(())
}

pub(crate) fn check_prefix_eq(
    frame: Frame,
    data: &[u8],
    cap: u64,
    want: InflatePrefix,
    want_out: &[u8],
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    out.clear();
    let got = match frame {
        Frame::Raw => inflate_prefix_with_scratch_into(
            data,
            Options {
                max_out: cap,
                max_blocks: DEFAULT_MAX_BLOCKS,
                size_hint: 0,
            },
            WINDOW,
            scratch,
            out,
        )?,
        Frame::Zlib => inflate_zlib_prefix_with_scratch_into(
            data,
            Options {
                max_out: cap,
                max_blocks: DEFAULT_MAX_BLOCKS,
                size_hint: 0,
            },
            scratch,
            out,
        )?,
    };
    assert!(got == want);
    assert!(out == want_out);
    Ok(())
}

pub(crate) fn assert_level_parity(
    src: &[u8],
    lv: u8,
    scratch: &mut CompressScratch,
    got: &mut Vec<u8>,
    want: &mut Vec<u8>,
) -> Result<(), Error> {
    got.clear();
    want.clear();
    let written = deflate_level_with_scratch_into(src, lv, scratch, got);
    deflate_level_into(src, lv, want);
    assert_eq!(written, got.len() as u64);
    assert!(got == want);
    assert_raw_exact(got, src)
}

pub(crate) fn assert_zlib_parity(
    src: &[u8],
    lv: u8,
    scratch: &mut CompressScratch,
    got: &mut Vec<u8>,
    want: &mut Vec<u8>,
) -> Result<(), Error> {
    got.clear();
    want.clear();
    let _ = deflate_zlib_level_with_scratch_into(src, lv, scratch, got);
    let _ = deflate_zlib_level_into(src, lv, want);
    assert!(got == want);
    assert!(
        &inflate_zlib(
            got,
            Options {
                max_out: src.len() as u64,
                max_blocks: DEFAULT_MAX_BLOCKS,
                size_hint: 0
            }
        )? == src
    );
    Ok(())
}

pub(crate) fn check_budget_inflate(
    frame: Frame,
    data: &[u8],
    opts: Options,
    want: &[u8],
    sc: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    out.clear();
    let got = match frame {
        Frame::Raw => budget_inflate_scratch_raw(data, opts, sc, out)?,
        Frame::Zlib => budget_inflate_scratch_zlib(data, opts, sc, out)?,
    };
    assert_eq!(got, want.len() as u64);
    assert!(out == want);
    Ok(())
}

pub(crate) fn check_deflate_budget(
    src: &[u8],
    max_len: Option<u64>,
    out: &mut Vec<u8>,
    tier: TierKind,
) -> Result<(), Error> {
    out.clear();
    match tier {
        TierKind::Small => budget_deflate_into(src, out),
        TierKind::Heap => budget_deflate_heap_tiered(src, out),
    }
    if let Some(lim) = max_len {
        assert!((out.len() as u64) <= lim);
    }
    assert_raw_rt(out, src)
}

pub(crate) fn check_scratch_raw_rt(
    src: &[u8],
    lv: u8,
    sc: &mut CompressScratch,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    out.clear();
    let _ = deflate_level_with_scratch_into(src, lv, sc, out);
    assert_raw_exact(out, src)
}

pub(crate) fn assert_both_parity(
    src: &[u8],
    lv: u8,
    sc: &mut CompressScratch,
    rs: &mut Vec<u8>,
    ru: &mut Vec<u8>,
    zs: &mut Vec<u8>,
    zu: &mut Vec<u8>,
) -> Result<(), Error> {
    assert_level_parity(src, lv, sc, rs, ru)?;
    assert_zlib_parity(src, lv, sc, zs, zu)
}

pub(crate) fn huffman_lengths(freqs: &[u32], limit: u64) -> Vec<u8> {
    let mut lens = vec_u8_filled(freqs.len() as u64, 0);
    {
        let dst = &mut lens[..freqs.len()];
        huffman_lengths_into(freqs, limit, dst);
    }
    lens
}

pub(crate) fn canonical_codes(lens: &[u8]) -> Vec<u32> {
    let mut codes: Vec<u32> = vec![0; lens.len()];
    {
        let dst = &mut codes[..lens.len()];
        canonical_codes_into(lens, dst);
    }
    codes
}

pub(crate) fn fib_freqs(count: u64) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::with_capacity(count as usize);
    let (mut a, mut b): (u32, u32) = (1, 1);
    for i in 0..count {
        let v: u32 = if i < 2 { 1 } else { a + b };
        out.push(v);
        if i >= 2 {
            a = b;
            b = v;
        }
    }
    out
}

pub(crate) fn check_huff_8(f: &[u32], i0: u64, i1: u64) {
    let (mut l8, mut want) = ([0u8; 8], [0u8; 8]);
    want[i0 as usize] = 1;
    want[i1 as usize] = 1;
    huffman_lengths_fast(f, 15, &mut l8);
    assert!(&l8 == &want);
}

pub(crate) fn assert_kraft_exact(freqs: &[u32], lens: &[u8], limit: u64) {
    let mut kraft: u64 = 0;
    for s in 0..freqs.len() as u64 {
        if freqs[s as usize] > 0 {
            let l = lens[s as usize] as u64;
            assert!(l >= 1);
            assert!(l <= limit);
            kraft += 1u64 << (limit - l);
        }
    }
    assert_eq!(kraft, (1u64 << limit));
}

pub(crate) fn plan_dyn_bits_check(toks: &[u32], lf: &[u32], df: &[u32]) {
    let mut plan = new_block_plan();
    huffman_lengths_into(lf, 15, &mut plan.lit_lens);
    huffman_lengths_into(df, 15, &mut plan.dist_lens);
    plan_block_into(&mut plan, 286, 30);
    let pred = block_plan_bits(&plan, lf, df);
    let (mut w, mut out) = (BitWriter::new(), Vec::new());
    emit_dynamic_packed(&mut w, &mut out, true, toks, &plan, pred);
    assert_eq!(out.len() as u64 * 8 + w.nb, pred);
}

pub(crate) fn bits_new() -> BitBuf {
    BitBuf {
        bytes: Vec::new(),
        acc: 0,
        nb: 0,
    }
}

pub(crate) fn bits_fixed(cap: u64) -> BitBuf {
    let mut w = BitBuf {
        bytes: Vec::<u8>::with_capacity(cap as usize),
        acc: 0,
        nb: 0,
    };
    bits_push(&mut w, 0b011, 3);
    w
}

pub(crate) fn bits_fork(w: &BitBuf) -> BitBuf {
    BitBuf {
        bytes: rt::clone_vec(&w.bytes),
        acc: w.acc,
        nb: w.nb,
    }
}

pub(crate) fn bits_push(w: &mut BitBuf, val: u64, count: u64) {
    w.acc |= (val & ((1u64 << count) - 1)) << w.nb;
    w.nb += count;
    while w.nb >= 8 {
        w.bytes.push((w.acc & 0xff) as u8);
        w.acc >>= 8;
        w.nb -= 8;
    }
}

pub(crate) fn bits_push_seq(w: &mut BitBuf, items: &[(u64, u64)]) {
    for &(v, n) in items.iter() {
        bits_push(w, v, n);
    }
}

pub(crate) fn bits_into_bytes(w: BitBuf, pad: u64) -> Vec<u8> {
    let (nb, tail) = (w.nb, (w.acc & 0xff) as u8);
    let mut out = w.bytes;
    if nb > 0 {
        out.push(tail);
    }
    for _ in 0..pad {
        out.push(0);
    }
    out
}

pub(crate) fn bits_finish_fixed(w: BitBuf, pad: u64) -> Vec<u8> {
    let mut bw = w;
    bits_push(&mut bw, 0, 7);
    bits_into_bytes(bw, pad)
}

pub(crate) fn bits_push_fixed_lit(w: &mut BitBuf, b: u8) {
    let v = b as u64;
    if v <= 143 {
        bits_push(w, reverse_bits((48 + v) as u32, 8) as u64, 8);
    } else {
        bits_push(w, reverse_bits((400 + (v - 144)) as u32, 9) as u64, 9);
    }
}

pub(crate) fn bits_push_fixed_run(w: &mut BitBuf, ch: u8, n: u64) {
    for _ in 0..n {
        bits_push_fixed_lit(w, ch);
    }
}

pub(crate) fn bits_push_fixed_lits(w: &mut BitBuf, bytes: &[u8]) {
    for &b in bytes.iter() {
        bits_push_fixed_lit(w, b);
    }
}

pub(crate) fn bits_push_alpha_lits(
    w: &mut BitBuf,
    plain: &mut Vec<u8>,
    n: u64,
    base: u64,
    step: u64,
    off: u64,
    modulo: u64,
) {
    for i in 0..n {
        let ch = (base + ((i * step + off) % modulo)) as u8;
        bits_push_fixed_lit(w, ch);
        plain.push(ch);
    }
}

pub(crate) fn bits_push_fixed_match(w: &mut BitBuf, length: u64, distance: u64) {
    let li = length_index(length);
    let lsym = 257 + li;
    if lsym <= 279 {
        bits_push(w, reverse_bits((lsym - 256) as u32, 7) as u64, 7);
    } else {
        bits_push(w, reverse_bits((192 + (lsym - 280)) as u32, 8) as u64, 8);
    }
    if LENGTH_EXTRA[li as usize] > 0 {
        bits_push(
            w,
            length - LENGTH_BASE[li as usize] as u64,
            LENGTH_EXTRA[li as usize] as u64,
        );
    }
    let di = distance_index(distance);
    bits_push(w, reverse_bits(di as u32, 5) as u64, 5);
    if DIST_EXTRA[di as usize] > 0 {
        bits_push(
            w,
            distance - DIST_BASE[di as usize] as u64,
            DIST_EXTRA[di as usize] as u64,
        );
    }
}

pub(crate) fn fixed_lit_stream(plain: &[u8]) -> Vec<u8> {
    let mut w = bits_fixed(plain.len() as u64 + 16);
    bits_push_fixed_lits(&mut w, plain);
    bits_finish_fixed(w, 0)
}

pub(crate) fn push_repeat_bytes(want: &mut Vec<u8>, dist: u64, count: u64) {
    for _ in 0..count {
        let b = want[(want.len() as u64 - dist) as usize];
        want.push(b);
    }
}

pub(crate) fn bits_push_zeros_rle(w: &mut BitBuf, n: u64) {
    let mut rem = n;
    while rem > 0 {
        let chunk = rem.min(138);
        bits_push_seq(w, &[(0, 1), (chunk - 11, 7)]);
        rem -= chunk;
    }
}

pub(crate) fn bits_push_full_dyn_hdr(w: &mut BitBuf, hlit: u64, hdist: u64, end: BlockEnd) {
    bits_push_seq(
        w,
        &[
            (
                match end {
                    BlockEnd::Final => 0b101,
                    BlockEnd::More => 0b100,
                },
                3,
            ),
            (hlit - 257, 5),
            (hdist - 1, 5),
            (15, 4),
        ],
    );
    for i in 0..CL_ORDER.len() as u64 {
        bits_push(w, if CL_ORDER[i as usize] <= 12 { 4 } else { 5 }, 3);
    }
}

pub(crate) fn bits_push_cl(w: &mut BitBuf, sym: u64) {
    if sym <= 12 {
        bits_push(w, reverse_bits(sym as u32, 4) as u64, 4);
    } else {
        bits_push(w, reverse_bits((13 + sym) as u32, 5) as u64, 5);
    }
}

pub(crate) fn bits_push_dyn_lens(w: &mut BitBuf, lens: &[u8]) {
    for &l in lens.iter() {
        bits_push_cl(w, l as u64);
    }
}

pub(crate) fn dyn_block_stream(ll: &[u8], dl: &[u8], body: &[(u64, u64)]) -> Vec<u8> {
    let mut w = bits_new();
    bits_push_full_dyn_hdr(&mut w, ll.len() as u64, dl.len() as u64, BlockEnd::Final);
    bits_push_dyn_lens(&mut w, ll);
    bits_push_dyn_lens(&mut w, dl);
    bits_push_seq(&mut w, body);
    bits_into_bytes(w, 0)
}

pub(crate) fn canon_code_of(lens: &[u8], target: u64) -> (u64, u64) {
    let (mut counts, mut next) = ([0u32; 16], [0u32; 16]);
    for &l in lens.iter() {
        counts[l as u64 as usize] += 1;
    }
    let mut acc: u32 = 0;
    for b in 1..16u64 {
        next[b as usize] = acc;
        acc = (acc + counts[b as usize]) << 1;
    }
    for i in 0..lens.len() as u64 {
        let w = lens[i as usize] as u64;
        if w > 0 {
            let c = next[w as usize];
            next[w as usize] = c + 1;
            if i == target {
                return (reverse_bits(c, w) as u64, w);
            }
        }
    }
    (0, 0)
}

pub(crate) fn wrap_zlib(raw_body: &[u8], plain: &[u8], cinfo: u8) -> Vec<u8> {
    let (cmf, mut out): (u32, Vec<u8>) = (
        ((cinfo as u32 & 7) << 4) | 8,
        Vec::<u8>::with_capacity(raw_body.len() + 6),
    );
    let rem: u32 = (cmf * 256) % 31;
    out.extend_from_slice(&[cmf as u8, (if rem == 0 { 0 } else { 31 - rem }) as u8]);
    out.extend_from_slice(raw_body);
    let ck = adler32(plain);
    for &sh in [24u32, 16, 8, 0].iter() {
        out.push(((ck >> sh) & 0xff) as u8);
    }
    out
}

pub(crate) fn adler32_scalar_ref(adler: u32, bytes: &[u8]) -> u32 {
    let (mut a, mut b): (u32, u32) = ((adler & 0xffff) % 65_521, (adler >> 16) % 65_521);
    for &byte in bytes.iter() {
        a = (a + byte as u32) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

pub(crate) fn emit_fixed_tokens(toks: &[u32]) -> Vec<u8> {
    let (mut w, mut out) = (BitWriter::new(), Vec::new());
    put_bits(&mut w, &mut out, 0b011, 3);
    emit_tokens_packed(
        &mut w,
        &mut out,
        toks,
        &FIXED_SPELLING,
        0,
        7,
        toks.len() as u64 * 48 + 16,
    );
    flush_bits(&mut w, &mut out);
    out
}

pub(crate) fn hash_slot_bare(data: &[u8], at: u64, key: u64, shift: u64, mask: u64) -> (u64, u32) {
    let h = load_u64_le(data, at).wrapping_mul(key).wrapping_add(at);
    ((h >> shift) & mask, (h & 0xffff_ffff) as u32)
}

pub(crate) fn seed_hit_bare(
    table: &mut [u32],
    mask: u64,
    shift: u64,
    key: u64,
    data: &[u8],
    place: u64,
    dist: u64,
) {
    let (slot, tag) = hash_slot_bare(data, place, key, shift, mask);
    table[slot as usize] = tag.wrapping_sub(dist as u32);
}

pub(crate) fn bare_238_busy(data: &[u8], s6p: u64, s5p: u64) -> bool {
    let (s6, v6) = hash_slot_bare(data, 238, ONE_KEY6, 50, 16_383);
    let (s5, v5) = hash_slot_bare(data, 238, ONE_KEY5, 51, 8_191);
    s6 == s6p
        || s5 == s5p
        || v6.wrapping_sub(1) < WINDOW as u32
        || v5.wrapping_sub(1) < WINDOW as u32
}

pub(crate) fn bare_237_busy(data: &[u8], s6p: u64, s5p: u64, s6a: u64, s5a: u64) -> bool {
    let s6 = hash_slot_bare(data, 237, ONE_KEY6, 50, 16_383).0;
    let s5 = hash_slot_bare(data, 237, ONE_KEY5, 51, 8_191).0;
    s6 == s6p || s6 == s6a || s5 == s5p || s5 == s5a
}

pub(crate) fn hash_slot_16(data: &[u8], at: u64, key: u64) -> (u64, u32) {
    let h = load_u64_le(data, at).wrapping_mul(key);
    ((h >> 48) & 65_535, (h >> 16).wrapping_add(at) as u32)
}

pub(crate) fn seed_hit_16(table: &mut [u32], key: u64, data: &[u8], place: u64, dist: u64) {
    let (slot, val) = hash_slot_16(data, place, key);
    table[slot as usize] = val.wrapping_sub(dist as u32);
}

pub(crate) fn replay_tokens_min(
    data: &[u8],
    at_in: u64,
    at_out: u64,
    tokens: &[u32],
    min_len: u64,
) -> (u64, u64) {
    assert!(at_out <= data.len() as u64);
    let mut out: Vec<u8> = Vec::<u8>::with_capacity(at_out as usize);
    out.extend_from_slice(&data[..at_in as usize]);
    let (mut matches, mut dist1): (u64, u64) = (0, 0);
    for &tok in tokens.iter() {
        if (tok & TOK_PAIR) != 0 {
            let at = out.len() as u64;
            assert!(at + 2 <= at_out);
            assert_eq!(
                tok,
                pack_pair(data[at as usize] as u64, data[(at + 1) as usize] as u64)
            );
            out.extend_from_slice(&[data[at as usize], data[(at + 1) as usize]]);
        } else if (tok & 511) < 256 {
            let at = out.len() as u64;
            assert!(at < at_out);
            assert_eq!(tok, data[at as usize] as u32);
            out.push(data[at as usize]);
        } else {
            let (mlen, dist) = ((tok & 511) as u64 - 253, ((tok >> 9) & 0x7fff) as u64 + 1);
            assert!(mlen >= min_len);
            assert!(mlen <= MAX_MATCH);
            assert!(dist >= 1);
            assert!(dist <= out.len() as u64);
            assert_eq!((tok >> 24) as u64, back_dist_index(dist - 1) + 1);
            push_repeat_bytes(&mut out, dist, mlen);
            matches += 1;
            if dist == 1 {
                dist1 += 1;
            }
        }
    }
    assert_eq!(out.len() as u64, at_out);
    assert!(&(&out)[at_in as usize..at_out as usize] == &data[at_in as usize..at_out as usize]);
    (matches, dist1)
}

pub(crate) fn call_decode_fast(
    kind: FastKind,
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    used: &mut u64,
    dst: &mut [u8],
) -> u8 {
    match kind {
        FastKind::W12 => decode_fast_12(input, bits, totals, steps, used, dst),
        FastKind::W11 => decode_fast_11(input, bits, totals, steps, used, dst),
        FastKind::W10 => decode_fast_10(input, bits, totals, steps, used, dst),
        FastKind::W9 => decode_fast_9(input, bits, totals, steps, used, dst),
        FastKind::W12Tail => decode_fast_12_tail(input, bits, totals, steps, used, dst),
        FastKind::W11Tail => decode_fast_11_tail(input, bits, totals, steps, used, dst),
        FastKind::W10Tail => decode_fast_10_tail(input, bits, totals, steps, used, dst),
    }
}

pub(crate) fn assert_fast_guard(
    kind: FastKind,
    input: &[u8],
    count: u64,
    totals: &[u8],
    steps: &[Step],
    u0: u64,
    dlen: u64,
    dst: &mut Vec<u8>,
    canary: u8,
) {
    let (mut b, mut u) = (
        Bits {
            at: 0,
            buffer: 0x1000,
            count,
        },
        u0,
    );
    let rc = {
        let dm = &mut dst[..dlen as usize];
        call_decode_fast(kind, input, &mut b, totals, steps, &mut u, dm)
    };
    assert_eq!(rc, 0);
    assert_eq!(b.at, 0);
    assert_eq!(b.buffer, 0x1000);
    assert_eq!(b.count, count);
    assert_eq!(u, u0);
    for &byte in dst.iter() {
        assert_eq!(byte, canary);
    }
}

pub(crate) fn run_fast_body(
    input: &[u8],
    totals: &[u8],
    steps: &[Step],
    u0: u64,
    dlen: u64,
) -> (u8, u64, u64) {
    let (mut b, mut u, mut dst) = (
        Bits {
            at: 0,
            buffer: 0,
            count: 56,
        },
        u0,
        vec_u8_filled(dlen, 0),
    );
    let dm = &mut dst[..dlen as usize];
    let rc = decode_fast_body(input, &mut b, totals, steps, 511, 31, WINDOW, &mut u, dm);
    (rc, b.count, u)
}

pub(crate) fn call_fill_num(
    bits: u64,
    bases: &[u16],
    extras: &[u8],
    tot: &mut Vec<u8>,
    tn: u64,
    stp: &mut Vec<Step>,
    sn: u64,
) {
    let tm = &mut tot[..tn as usize];
    let sm = &mut stp[..sn as usize];
    fill_number_table(&FIXED_DIST_CODE, bits, 30, bases, extras, tm, sm);
}

pub(crate) fn call_fill_main(bits: u64, tot: &mut Vec<u8>, tn: u64, stp: &mut Vec<Step>, sn: u64) {
    let tm = &mut tot[..tn as usize];
    let sm = &mut stp[..sn as usize];
    fill_main_table(&FIXED_LIT_CODE, &FIXED_DIST_CODE, bits, WINDOW, tm, sm);
}

pub(crate) fn call_rehash_32k(
    data: &[u8],
    from: u64,
    at: u64,
    k3: u64,
    k5: u64,
    tab: &mut Vec<u32>,
    tn: u64,
    lng: &mut Vec<u32>,
    ln: u64,
) {
    let ts = &mut tab[..tn as usize];
    let ls = &mut lng[..ln as usize];
    two_rehash_32k(data, from, at, k3, k5, ts, ls);
}

pub(crate) fn call_rehash_slab_32k(
    data: &[u8],
    from: u64,
    at: u64,
    k4: u64,
    k7: u64,
    slab: &mut Vec<u32>,
    sn: u64,
) {
    let sm = &mut slab[..sn as usize];
    two_rehash_slab_32k(data, from, at, k4, k7, sm);
}

pub(crate) fn call_two_stretch(
    data: &[u8],
    at: u64,
    stop: u64,
    k4: u64,
    k7: u64,
    slab: &mut Vec<u32>,
    sn: u64,
    off: u64,
) -> (u64, u64) {
    let sm = &mut slab[..sn as usize];
    two_stretch_slab(data, at, stop, k4, k7, sm, off)
}

pub(crate) fn call_two_stretch_tail(
    data: &[u8],
    at: u64,
    stop: u64,
    k4: u64,
    k7: u64,
    size: u64,
    slab: &mut Vec<u32>,
    sn: u64,
    off: u64,
) -> (u64, u64) {
    let sm = &mut slab[..sn as usize];
    two_stretch_slab_tail(data, at, stop, k4, k7, size, sm, off, 0)
}

pub(crate) fn call_rehash_16(
    data: &[u8],
    from: u64,
    at: u64,
    key: u64,
    slab: &mut Vec<u32>,
    sn: u64,
) {
    let sm = &mut slab[..sn as usize];
    one_rehash_16_slab(data, from, at, key, sm);
}

pub(crate) fn call_run_both_4(
    win: &[u8],
    from: u64,
    len: u64,
    earlier: &[u16],
    pm: u64,
    leads: &[u32],
    tbl: &mut Vec<u64>,
    tn: u64,
) {
    let tm = &mut tbl[..tn as usize];
    plan_run_both_4(win, from, len, 8, 32, earlier, pm, leads, tm);
}

pub(crate) fn call_plan_lay_out(from: u64, len: u64, links: &[u16], slab: &mut Vec<u32>, off: u64) {
    let sm = &mut slab[..(off + 2 * LINK_PART) as usize];
    plan_lay_out(from, len, links, sm, off);
}

pub(crate) fn call_2_13(
    data: &[u8],
    at: u64,
    stop: u64,
    ent: &mut Vec<u32>,
    en: u64,
    tok: &mut Vec<u32>,
    tn: u64,
    off: u64,
    seen: &mut [u32; 320],
) -> (u64, u64) {
    let em = &mut ent[..en as usize];
    let tm = &mut tok[..tn as usize];
    one_by_pairs_2_13_k5(data, at, stop, em, tm, off, seen)
}

pub(crate) fn call_2_gen(
    data: &[u8],
    at: u64,
    stop: u64,
    key: u64,
    ent: &mut Vec<u32>,
    mask: u64,
    shift: u64,
    tok: &mut Vec<u32>,
    tn: u64,
    seen: &mut [u32; 320],
) -> (u64, u64) {
    let em = &mut ent[..(mask + 1) as usize];
    let tm = &mut tok[..tn as usize];
    one_by_pairs_2_gen(data, at, stop, key, em, mask, shift, tm, 0, seen)
}

pub(crate) fn call_links_add(
    slab: &mut Vec<u16>,
    n: u64,
    meta: &mut LinksMeta,
    data: &[u8],
    end: u64,
    key: u32,
) {
    let sm = &mut slab[..n as usize];
    links_add(sm, meta, data, 0, end, key);
}

pub(crate) fn call_emit_pairs(
    kind: EmitKind,
    toks: &[u32],
    cnt: u64,
    sp: &Spelling,
    dst: &mut Vec<u8>,
    dn: u64,
    off: u64,
    at: u64,
    acc: u64,
    nb: u64,
) -> (u64, u64, u64) {
    let dm = &mut dst[..dn as usize];
    match kind {
        EmitKind::K64 => emit_pairs_64k(toks, cnt, sp, dm, off, at, acc, nb),
        EmitKind::K1 => emit_pairs_1k(toks, cnt, sp, dm, off, at, acc, nb),
    }
}

pub(crate) fn call_slab_matcher(
    matcher: SlabMatcher,
    data: &[u8],
    at: u64,
    stop: u64,
    key: u64,
    slab: &mut Vec<u32>,
    sn: u64,
    off: u64,
) -> (u64, u64) {
    let sm = &mut slab[..sn as usize];
    match matcher {
        SlabMatcher::Pairs2_14 => one_by_pairs_2_14_slab(data, at, stop, key, sm, off),
        SlabMatcher::Pairs8_14 => one_by_pairs_8_14(data, at, stop, key, sm, off),
        SlabMatcher::Pairs2_16 => one_by_pairs_2_16_slab(data, at, stop, key, sm, off),
        SlabMatcher::Pairs8_16 => one_by_pairs_8_16(data, at, stop, key, sm, off),
    }
}

pub(crate) fn check_slab_guards(
    matcher: SlabMatcher,
    data: &[u8],
    key: u64,
    slab: &mut Vec<u32>,
    guards: &[SlabGuard],
) {
    let sn = slab.len() as u64;
    for &g in guards.iter() {
        assert!(
            call_slab_matcher(
                matcher,
                &data[..g.dlen as usize],
                g.at,
                g.stop,
                key,
                slab,
                sn,
                g.off
            ) == (g.at, g.off)
        );
    }
}

pub(crate) fn assert_slab_14_eq(
    slab: &[u32],
    entries: &[u32],
    off: u64,
    toks: &[u32],
    seen: &[u32],
) {
    for i in 0..toks.len() as u64 {
        assert_eq!(slab[(off + i) as usize], toks[i as usize]);
    }
    for i in 0..seen.len() as u64 {
        assert_eq!(slab[(16_384 + i) as usize], seen[i as usize]);
    }
    for i in 0..entries.len() as u64 {
        assert_eq!(slab[i as usize], entries[i as usize]);
    }
}

pub(crate) fn run_bare_seeded(
    matcher: SlabMatcher,
    pv: &[u8],
    at: u64,
    seeds: &[(u64, u64)],
    slab: &mut Vec<u32>,
) -> (u64, u64) {
    slab.fill(0);
    {
        let sm = &mut slab[..65_536];
        for &(p, d) in seeds.iter() {
            seed_hit_bare(sm, 16_383, 50, ONE_KEY6, pv, p, d);
        }
    }
    call_slab_matcher(matcher, pv, at, at + 1, ONE_KEY6, slab, 65_536, 16_704)
}

pub(crate) fn check_bare_triplet(
    data: &[u8],
    at: u64,
    seed_at: Option<u64>,
    dist: u64,
    mlen: u64,
    slab1: &mut Vec<u32>,
    slab8: &mut Vec<u32>,
    ent8: &mut Vec<u32>,
    tok1k: &mut Vec<u32>,
) {
    let empty: [(u64, u64); 0] = [];
    let (a1, o1) = match seed_at {
        Some(p) => run_bare_seeded(SlabMatcher::Pairs2_14, data, at, &[(p, dist)], slab1),
        None => run_bare_seeded(SlabMatcher::Pairs2_14, data, at, &empty, slab1),
    };
    let (a8, o8) = match seed_at {
        Some(p) => run_bare_seeded(SlabMatcher::Pairs8_14, data, at, &[(p, dist)], slab8),
        None => run_bare_seeded(SlabMatcher::Pairs8_14, data, at, &empty, slab8),
    };
    ent8.fill(0);
    let mut n5: [u32; 320] = [0u32; 320];
    if let Some(p) = seed_at {
        let em = &mut ent8[..];
        seed_hit_bare(em, 8_191, 51, ONE_KEY5, data, p, dist);
    }
    let (a5, c5) = call_2_13(data, at, at + 1, ent8, 8_192, tok1k, 1_024, 0, &mut n5);
    let (m1, d1) = replay_tokens_min(data, at, a1, &slab1[16_704..o1 as usize], 4);
    let (m5, m8) = (
        replay_tokens_min(data, at, a5, &tok1k[..c5 as usize], 4).0,
        replay_tokens_min(data, at, a8, &slab8[16_704..o8 as usize], 4).0,
    );
    if mlen < 4 {
        let wp = pack_pair(data[at as usize] as u64, data[(at + 1) as usize] as u64);
        assert_eq!(a1, at + 2);
        assert_eq!(o1, 16_705);
        assert_eq!(slab1[16_704], wp);
        assert_eq!(m1, 0);
        assert_eq!(a5, at + 2);
        assert_eq!(c5, 1);
        assert_eq!(tok1k[0], wp);
        assert_eq!(m5, 0);
        assert_eq!(a8, at + 8);
        assert_eq!(o8, 16_708);
        assert_eq!(slab8[16_704], wp);
        assert_eq!(m8, 0);
        for k in 257..286u64 {
            assert_eq!(slab1[(16_384 + k) as usize], 0);
            assert_eq!(n5[k as usize], 0);
            assert_eq!(slab8[(16_384 + k) as usize], 0);
        }
        for k in 0..30u64 {
            assert_eq!(slab1[(16_672 + k) as usize], 0);
            assert_eq!(n5[(SYM_DIST + k) as usize], 0);
            assert_eq!(slab8[(16_672 + k) as usize], 0);
        }
    } else {
        let match_at = match seed_at {
            Some(p) => p,
            None => at,
        };
        let (di, li, lead) = (
            back_dist_index(dist - 1),
            LEN_SYM[mlen as usize] as u64,
            match_at > at,
        );
        let (wm, want_a, want_c): (u32, u64, u64) = (
            pack_match(mlen, di, dist),
            (if lead { match_at } else { at }) + mlen,
            if lead { 2 } else { 1 },
        );
        assert_eq!(a1, want_a);
        assert_eq!(o1, 16_704 + want_c);
        assert_eq!(a5, want_a);
        assert_eq!(c5, want_c);
        assert_eq!(a8, want_a);
        assert_eq!(o8, 16_704 + want_c);
        assert_eq!(m1, 1);
        assert_eq!(m5, 1);
        assert_eq!(m8, 1);
        assert_eq!(slab1[(16_704 + want_c - 1) as usize], wm);
        assert_eq!(tok1k[(want_c - 1) as usize], wm);
        assert_eq!(slab8[(16_704 + want_c - 1) as usize], wm);
        assert_eq!(slab1[(16_641 + li) as usize], 1);
        assert_eq!(slab1[(16_672 + di) as usize], 1);
        assert_eq!(n5[(257 + li) as usize], 1);
        assert_eq!(n5[(SYM_DIST + di) as usize], 1);
        assert_eq!(slab8[(16_641 + li) as usize], 1);
        assert_eq!(slab8[(16_672 + di) as usize], 1);
        if dist == 1 {
            assert_eq!(d1, 1);
        }
        if lead {
            let lit = data[at as usize] as u32;
            assert_eq!(slab1[16_704], lit);
            assert_eq!(tok1k[0], lit);
            assert_eq!(slab8[16_704], lit);
            assert_eq!(slab1[(16_384 + lit as u64) as usize], 1);
            assert_eq!(n5[lit as u64 as usize], 1);
            assert_eq!(slab8[(16_384 + lit as u64) as usize], 1);
        }
    }
}

pub(crate) fn run_16_seeded(
    matcher: SlabMatcher,
    data: &[u8],
    at: u64,
    key: u64,
    seeds: &[(u64, u64)],
    slab: &mut Vec<u32>,
    min_len: u64,
) -> (u64, u64, u64) {
    slab.fill(0);
    {
        let sm = &mut slab[..131_072];
        for &(p, d) in seeds.iter() {
            seed_hit_16(sm, key, data, p, d);
        }
    }
    let (a, o) = call_slab_matcher(matcher, data, at, at + 1, key, slab, 131_072, 65_856);
    (
        a,
        o,
        replay_tokens_min(data, at, a, &slab[65_856..o as usize], min_len).0,
    )
}

pub(crate) fn check_16_token(
    matcher: SlabMatcher,
    seed: u64,
    n: u64,
    at: u64,
    dst: u64,
    src: u64,
    mlen: u64,
    seeds: &[(u64, u64)],
    key: u64,
    slab: &mut Vec<u32>,
    want: (u64, u64, u64),
) -> Vec<u8> {
    let mut buf = prng_bytes(seed, n);
    plant_match(&mut buf, dst, src, mlen);
    assert!(run_16_seeded(matcher, &buf, at, key, seeds, slab, 3) == want);
    buf
}

pub(crate) fn build_fixed_cinfo_stream(
    lead: u64,
    mlen: u64,
    dist: u64,
    tail: u64,
) -> (Vec<u8>, Vec<u8>) {
    let (mut w, mut plain) = (
        bits_fixed(0),
        Vec::<u8>::with_capacity((lead + mlen + tail) as usize),
    );
    bits_push_alpha_lits(&mut w, &mut plain, lead, 65, 1, 0, 26);
    bits_push_fixed_match(&mut w, mlen, dist);
    push_repeat_bytes(&mut plain, dist, mlen);
    bits_push_alpha_lits(&mut w, &mut plain, tail, 65, 1, 0, 26);
    (bits_finish_fixed(w, 0), plain)
}

pub(crate) fn build_steady_fixed_prefix() -> (BitBuf, Vec<u8>) {
    let (mut w, mut want) = (
        BitBuf {
            bytes: Vec::<u8>::with_capacity(8_000),
            acc: 0,
            nb: 0,
        },
        Vec::<u8>::with_capacity(160_000),
    );
    bits_push(&mut w, 0b010, 3);
    let seed256: Vec<u8> = (0..256u64)
        .map(|i| (33 + ((i * 37 + (i / 7) * 19) % 90)) as u8)
        .collect::<Vec<_>>();
    bits_push_fixed_lits(&mut w, &seed256);
    want.extend_from_slice(&seed256);
    for _ in 0..515u64 {
        bits_push_fixed_match(&mut w, 256, 256);
        push_repeat_bytes(&mut want, 256, 256);
    }
    bits_push(&mut w, 0, 7);
    (w, want)
}

pub(crate) fn inject_short_repeats(buf: &mut Vec<u8>, start: u64, run: u64, tail: u64) {
    let (dists, mut cur) = ([1, 2, 15, 16, 17, 31, 32, 33], start);
    for di in 0..dists.len() as u64 {
        let d = dists[di as usize];
        if cur + d + run + tail > buf.len() as u64 {
            break;
        }
        for k in 0..d {
            buf[(cur + k) as usize] = ((k * 17 + di * 11 + 3) & 255) as u8;
        }
        for k in 0..run {
            buf[(cur + d + k) as usize] = buf[(cur + k) as usize];
        }
        for k in 0..tail {
            buf[(cur + d + run + k) as usize] = (((k * 7 + di) & 15) + 65) as u8;
        }
        cur += d + run + tail;
    }
}

pub(crate) fn with_trailing(raw: &[u8], tail: u64) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::<u8>::with_capacity((raw.len() as u64 + tail) as usize);
    out.extend_from_slice(raw);
    for i in 0..tail {
        out.push(((i * 37 + 13) & 255) as u8);
    }
    out
}

pub(crate) fn make_tape_payload(tape: &mut Tape, max_len: u64) -> Vec<u8> {
    let shapes = [
        TapeShape::Fill,
        TapeShape::Periodic,
        TapeShape::Prng,
        TapeShape::MixedPrng,
        TapeShape::Lz77,
    ];
    let (shape, n) = (
        shapes[tape.pick(shapes.len() as u64) as usize],
        tape.pick(max_len + 1),
    );
    match shape {
        TapeShape::Fill => vec_u8_filled(n, tape.pick(256) as u8),
        TapeShape::Periodic => {
            let (period, alpha, off) = (1 + tape.pick(33), 2 + tape.pick(30), tape.pick(128));
            (0..n)
                .map(|i| ((off + (i % period)) % alpha) as u8)
                .collect::<Vec<_>>()
        }
        TapeShape::Prng => prng_bytes(1 + tape.uint_span(0, 0xffff_ffff), n),
        TapeShape::MixedPrng => {
            let mut rnd = prng_bytes(0x517c_0001 + tape.uint_span(0, 0xffff_ffff), n);
            for i in 0..n {
                if (i & 31) < 12 {
                    rnd[i as usize] = (65 + (i & 7)) as u8;
                }
            }
            rnd
        }
        TapeShape::Lz77 => {
            let mut out: Vec<u8> = Vec::<u8>::with_capacity(n as usize);
            while (out.len() as u64) < n {
                if !out.is_empty() && tape.bool() {
                    let cap = (out.len() as u64).min(WINDOW);
                    let dist = 1 + {
                        let draw_0__ = if tape.bool() { cap.min(64) } else { cap };
                        tape.pick(draw_0__)
                    };
                    {
                        let count = (3 + tape.pick(256)).min(n - out.len() as u64);
                        push_repeat_bytes(&mut out, dist, count)
                    };
                } else {
                    out.push(tape.pick(256) as u8);
                }
            }
            out
        }
    }
}

#[test]
fn raw_and_zlib_inflate_match_golden_vectors_reject_bad_framing_and_pass_const_eval_probes() {
    rt::testing::check(|| {
        assert!((*CONST_DECODE_OK));
        assert_eq!(adler32(b"hello"), 0x062c_0215);
        let packed = deflate(b"hello");
        assert!(&inflate_raw(&packed, 5)? == b"hello");
        assert_eq!(inflate_raw(&deflate(b""), 0)?.len() as u64, 0);
        assert_eq!(inflate_raw(&hex("4b4c4a4e248400"), 36)?.len() as u64, 36);
        expect_err("hello cap 4", raw_err(&packed, 4), Error::OutputTooLarge);
        for row in RAW_VECTORS.iter() {
            assert_bytes_eq(
                row.label,
                &inflate(&hex(row.stream_hex), Options::default())?,
                &row.want.as_bytes().to_vec(),
            );
        }
        let dyn_bytes = hex(DYN_1000_HEX);
        let dyn_want: Vec<u8> = (0..1_000u64)
            .map(|i| 32 + ((i * i * 17 + i * 31) % 90) as u8)
            .collect::<Vec<_>>();
        assert_bytes_eq(
            "dynamic 1000",
            &inflate(&dyn_bytes, Options::default())?,
            &dyn_want,
        );
        for cut in 0..dyn_bytes.len() as u64 {
            assert!(matches!(
                raw_err(&(&dyn_bytes)[..cut as usize], 1_000),
                Some(_)
            ));
        }
        assert!(&inflate_zlib(&hex(HELLO_ZLIB_FIXED_HEX), Options::default())? == b"hello");
        for row in ERR_VECTORS.iter() {
            expect_err(
                row.label,
                inflate_opts_err(
                    row.frame,
                    &hex(row.stream_hex),
                    Options {
                        max_out: row.max_out,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0,
                    },
                ),
                row.want,
            );
        }
        expect_err(
            "narrow zlib window",
            inflate_opts_err(
                Frame::Zlib,
                &hex(NARROW_WINDOW_ZLIB_HEX),
                Options::default(),
            ),
            Error::Malformed,
        );
        Ok(())
    });
}

#[test]
fn inflate_enforces_output_caps_clamps_size_hint_and_honors_exact_zlib_budgets() {
    rt::testing::check(|| {
        let (empty_raw, bomb, hw, z_hello) = (
            deflate(b""),
            deflate(&vec_u8_filled(1_048_576, 97)),
            deflate(b"hello world"),
            hex(HELLO_ZLIB_FIXED_HEX),
        );
        assert_eq!(inflate_raw(&empty_raw, 0)?.len() as u64, 0);
        assert!(bomb.len() as u64 * 64 < 1_048_576);
        assert_eq!(inflate_raw(&bomb, u64::MAX)?.len() as u64, 1_048_576);
        assert_eq!(
            inflate_zlib(
                &deflate_zlib(b""),
                Options {
                    max_out: 0,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                }
            )?
            .len() as u64,
            0
        );
        assert_eq!(
            inflate(
                &empty_raw,
                Options {
                    max_out: u64::MAX,
                    size_hint: u64::MAX,
                    max_blocks: DEFAULT_MAX_BLOCKS
                }
            )?
            .len() as u64,
            0
        );
        assert_eq!(inflate_raw(&empty_raw, u64::MAX)?.len() as u64, 0);
        assert_eq!(
            inflate_into_exact(&hex(EMPTY_ZLIB_HEX), 0, 1)?.len() as u64,
            0
        );
        expect_err(
            "one byte cap 0",
            raw_err(&deflate(b"x"), 0),
            Error::OutputTooLarge,
        );
        expect_err("bomb cap 0", raw_err(&bomb, 0), Error::OutputTooLarge);
        expect_err(
            "bomb cap -1",
            raw_err(&bomb, 1_048_575),
            Error::OutputTooLarge,
        );
        expect_err(
            "zlib hello cap 0",
            inflate_opts_err(
                Frame::Zlib,
                &deflate_zlib(b"hello"),
                Options {
                    max_out: 0,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0,
                },
            ),
            Error::OutputTooLarge,
        );
        expect_err(
            "hint past max_out",
            inflate_opts_err(
                Frame::Raw,
                &hw,
                Options {
                    max_out: 4,
                    size_hint: 1_000_000,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                },
            ),
            Error::OutputTooLarge,
        );
        for &hint in [1_000_000u64, 1].iter() {
            assert!(
                &inflate(
                    &hw,
                    Options {
                        max_out: 11,
                        size_hint: hint,
                        max_blocks: DEFAULT_MAX_BLOCKS
                    }
                )? == b"hello world"
            );
        }
        expect_err(
            "exact too long",
            exact_err(&z_hello, 6, 1),
            Error::Malformed,
        );
        expect_err(
            "exact block limit",
            exact_err(&z_hello, 5, 0),
            Error::BlockLimit,
        );
        for &period in [1u64, 2, 3, 7, 8, 15, 16, 17, 31, 32].iter() {
            let src: Vec<u8> = (0..293u64).map(|i| (i % period) as u8).collect::<Vec<_>>();
            let z = deflate_zlib(&src);
            assert!(&inflate_into_exact(&z, 293, 1)? == &src);
            expect_err(
                "period exact -1",
                exact_err(&z, 292, 1),
                Error::OutputTooLarge,
            );
        }
        Ok(())
    });
}

#[test]
fn consumed_inflate_preserves_prefixes_stops_at_member_boundaries_and_rolls_back_on_error() {
    rt::testing::check(|| {
        let (jr, mo) = (
            hex("0300cb48cdc9c90700010500faff68656c6c6f"),
            Options {
                max_out: 5,
                max_blocks: 1,
                size_hint: 0,
            },
        );
        let r_a = inflate_consumed(&jr, mo, WINDOW)?;
        let r_b = inflate_consumed(&(&jr)[2..jr.len()], mo, WINDOW)?;
        let r_c = inflate_consumed(&(&jr)[9..jr.len()], mo, WINDOW)?;
        assert_eq!(r_a.bytes.len() as u64, 0);
        assert_eq!(r_a.consumed, 2);
        assert!(&r_b.bytes == b"hello");
        assert_eq!(r_b.consumed, 7);
        assert!(&r_c.bytes == b"hello");
        assert_eq!(9 + r_c.consumed, jr.len() as u64);
        let prefix: [u8; 4] = [0xde, 0xad, 0xbe, 0xef];
        let payload: Vec<u8> = (0..8_192u64)
            .map(|i| ((i * 31 + (i / 17)) & 127) as u8)
            .collect::<Vec<_>>();
        let (raw_hello, raw_stored, raw_dyn, zref) = (
            deflate(b"hello"),
            hex(HELLO_STORED_HEX),
            deflate(&payload),
            deflate_zlib(&payload),
        );
        let (empty_z, stored_z, fixed_z, mut sc) = (
            deflate_zlib(b""),
            hex(HELLO_ZLIB_STORED_HEX),
            hex(HELLO_ZLIB_FIXED_HEX),
            InflateScratch::new(),
        );
        let (mut zbuf, mut out): (Vec<u8>, Vec<u8>) =
            (vec![0xde, 0xad, 0xbe, 0xef], vec![0xde, 0xad, 0xbe, 0xef]);
        assert_eq!(deflate_zlib_into(&payload, &mut zbuf), zref.len() as u64);
        assert!(&(&zbuf)[..prefix.len()] == &prefix);
        assert!(&(&zbuf)[4..zbuf.len()] == &zref);
        assert_eq!(
            inflate_into(
                &deflate(b""),
                Options {
                    max_out: 0,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                },
                &mut out
            )?,
            0
        );
        assert_eq!(
            inflate_zlib_into(
                &empty_z,
                Options {
                    max_out: 0,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                },
                &mut out
            )?,
            0
        );
        for (lbl, fr, d, cap) in [
            (Str::lit("raw 0"), Frame::Raw, &raw_hello[..], 0u64),
            (Str::lit("stored 0"), Frame::Raw, &raw_stored[..], 0),
            (Str::lit("zlib 0"), Frame::Zlib, &fixed_z[..], 0),
            (Str::lit("raw 4"), Frame::Raw, &raw_hello[..], 4),
        ]
        .iter()
        {
            expect_err(
                lbl,
                into_err(
                    *fr,
                    d,
                    Options {
                        max_out: *cap,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0,
                    },
                    &mut out,
                ),
                Error::OutputTooLarge,
            );
        }
        assert!(&out == &prefix);
        assert_eq!(
            inflate_into(
                &raw_hello,
                Options {
                    max_out: 5,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                },
                &mut out
            )?,
            5
        );
        assert_eq!(
            inflate_into(
                &raw_stored,
                Options {
                    max_out: 5,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                },
                &mut out
            )?,
            5
        );
        assert_eq!(
            inflate_into(
                &raw_dyn,
                Options {
                    max_out: payload.len() as u64,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                },
                &mut out
            )?,
            payload.len() as u64
        );
        assert!(&(&out)[..prefix.len()] == &prefix);
        assert!(&(&out)[4..9] == b"hello");
        assert!(&(&out)[9..14] == b"hello");
        assert!(&(&out)[14..out.len()] == &payload);
        out.truncate(prefix.len());
        for (lbl, fr, h, want) in [
            (
                Str::lit("back ref"),
                Frame::Raw,
                Str::lit("030200"),
                Error::Malformed,
            ),
            (
                Str::lit("mid corrupt"),
                Frame::Raw,
                Str::lit("000500faff68656c6c6f0700"),
                Error::Malformed,
            ),
            (
                Str::lit("bad adler"),
                Frame::Zlib,
                Str::lit("789ccb48cdc9c90700062c0214"),
                Error::ChecksumMismatch,
            ),
            (
                Str::lit("zlib trail"),
                Frame::Zlib,
                Str::lit("789ccb48cdc9c90700062c021500"),
                Error::Malformed,
            ),
        ]
        .iter()
        {
            expect_err(
                lbl,
                into_err(*fr, &hex(h), Options::default(), &mut out),
                *want,
            );
        }
        expect_err(
            "raw dyn trunc",
            into_err(
                Frame::Raw,
                &(&raw_dyn)[..raw_dyn.len() - 3],
                Options::default(),
                &mut out,
            ),
            Error::Truncated,
        );
        expect_err(
            "zlib trunc",
            into_err(
                Frame::Zlib,
                &(&zref)[..zref.len() - 2],
                Options::default(),
                &mut out,
            ),
            Error::Truncated,
        );
        assert!(&out == &prefix);
        assert_eq!(
            inflate_zlib_into(
                &zref,
                Options {
                    max_out: payload.len() as u64,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                },
                &mut out
            )?,
            payload.len() as u64
        );
        assert!(&(&out)[..prefix.len()] == &prefix);
        assert!(&(&out)[prefix.len()..out.len()] == &payload);
        let mut dyn_plain = prng_bytes(0x51a7_9b23, 4_096);
        for i in 0..dyn_plain.len() as u64 {
            if (i & 3) != 0 {
                dyn_plain[i as usize] = ((i % 29) + 65) as u8;
            }
        }
        let (dyn_z, mut fixed_pad) = (deflate_zlib(&dyn_plain), rt::clone_vec(&fixed_z));
        out.clear();
        assert!(
            inflate_zlib_consumed_into(&dyn_z, Options::default(), &mut out)?
                == (InflatedInto {
                    written: dyn_plain.len() as u64,
                    consumed: dyn_z.len() as u64
                })
        );
        assert!(&out == &dyn_plain);
        fixed_pad[8] = 0xfc;
        let junk: [u8; 7] = [0xff, 0x00, 0x13, 0x37, 0xca, 0xfe, 0x42];
        let mut joined: Vec<u8> = Vec::new();
        for &part in [
            &empty_z[..],
            &stored_z[..],
            &fixed_z[..],
            &dyn_z[..],
            &fixed_pad[..],
            &junk[..junk.len()],
        ]
        .iter()
        {
            joined.extend_from_slice(part);
        }
        let (jv, mut off) = (&joined[..], 0u64);
        out.clear();
        for &(w_exp, c_exp, sc_use) in [
            (0u64, empty_z.len() as u64, ScratchUse::Shared),
            (5, stored_z.len() as u64, ScratchUse::Shared),
            (5, fixed_z.len() as u64, ScratchUse::Fresh),
            (4_096, dyn_z.len() as u64, ScratchUse::Shared),
            (5, fixed_pad.len() as u64, ScratchUse::Shared),
        ]
        .iter()
        {
            let got = match sc_use {
                ScratchUse::Shared => inflate_zlib_consumed_with_scratch_into(
                    &jv[off as usize..jv.len()],
                    Options::default(),
                    &mut sc,
                    &mut out,
                )?,
                ScratchUse::Fresh => inflate_zlib_consumed_into(
                    &jv[off as usize..jv.len()],
                    Options::default(),
                    &mut out,
                )?,
            };
            assert!(
                got == (InflatedInto {
                    written: w_exp,
                    consumed: c_exp
                })
            );
            off += c_exp;
        }
        assert_eq!(off, jv.len() as u64 - junk.len() as u64);
        assert!(&(&out)[..10] == b"hellohello");
        assert!(&(&out)[10..4_106] == &dyn_plain);
        assert!(&(&out)[4_106..4_111] == b"hello");
        expect_err(
            "exact zlib trailing",
            cleared_scratch_err(Frame::Zlib, jv, Options::default(), &mut sc, &mut out),
            Error::Malformed,
        );
        let (mut pack, mut zlens): (Vec<u8>, Vec<u64>) = (Vec::new(), Vec::new());
        for n in 0..17u64 {
            let p: Vec<u8> = (0..n)
                .map(|k| (0x61 + ((n * 7 + k) % 26)) as u8)
                .collect::<Vec<_>>();
            let z = deflate_zlib(&p);
            zlens.push(z.len() as u64);
            pack.extend_from_slice(&z);
        }
        let mut po: u64 = 0;
        for n in 0..zlens.len() as u64 {
            out.clear();
            assert!(
                inflate_zlib_consumed_with_scratch_into(
                    &(&pack)[po as usize..pack.len()],
                    Options::default(),
                    &mut sc,
                    &mut out
                )? == (InflatedInto {
                    written: n,
                    consumed: zlens[n as usize]
                })
            );
            po += zlens[n as usize];
        }
        let sentinel: [u8; 3] = [0xaa, 0xbb, 0xcc];
        copy_into_u8(&mut out, &sentinel);
        for cut in 0..fixed_z.len() as u64 {
            expect_err(
                "fixed_z cut",
                zlib_consumed_scratch_err(
                    &(&fixed_z)[..cut as usize],
                    Options::default(),
                    &mut sc,
                    &mut out,
                ),
                Error::Truncated,
            );
        }
        for cut in 0..empty_z.len() as u64 {
            expect_err(
                "empty_z cut",
                zlib_consumed_scratch_err(
                    &(&empty_z)[..cut as usize],
                    Options::default(),
                    &mut sc,
                    &mut out,
                ),
                Error::Truncated,
            );
        }
        let (mut bad_adler, bad_hdr, fdict_z) =
            (rt::clone_vec(&fixed_z), hex("789d"), hex(FDICT_ZLIB_HEX));
        bad_adler[fixed_z.len() - 1] ^= 0x01;
        bad_adler.push(0x99);
        for (lbl, data, cap, want) in [
            (
                Str::lit("bad adler"),
                &bad_adler[..],
                64u64,
                Error::ChecksumMismatch,
            ),
            (Str::lit("bad hdr"), &bad_hdr[..], 64, Error::Malformed),
            (
                Str::lit("fdict"),
                &fdict_z[..],
                64,
                Error::UnsupportedDictionary,
            ),
            (Str::lit("cap 0"), &fixed_z[..], 0, Error::OutputTooLarge),
            (Str::lit("cap 4"), &fixed_z[..], 4, Error::OutputTooLarge),
        ]
        .iter()
        {
            expect_err(
                lbl,
                zlib_consumed_scratch_err(
                    data,
                    Options {
                        max_out: *cap,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0,
                    },
                    &mut sc,
                    &mut out,
                ),
                *want,
            );
        }
        assert_eq!(po, pack.len() as u64);
        assert!(&out == &sentinel);
        assert!(
            inflate_zlib_consumed_with_scratch_into(
                &empty_z,
                Options {
                    max_out: 0,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                },
                &mut sc,
                &mut out
            )? == (InflatedInto {
                written: 0,
                consumed: empty_z.len() as u64
            })
        );
        let (nw_raw, nw_plain) = build_fixed_cinfo_stream(300, 4, 280, 0);
        expect_err(
            "consumed cinfo 0",
            zlib_consumed_scratch_err(
                &wrap_zlib(&nw_raw, &nw_plain, 0),
                Options::default(),
                &mut sc,
                &mut out,
            ),
            Error::Malformed,
        );
        let nw_z1 = wrap_zlib(&nw_raw, &nw_plain, 1);
        assert!(&out == &sentinel);
        assert!(
            inflate_zlib_consumed_with_scratch_into(&nw_z1, Options::default(), &mut sc, &mut out)?
                == (InflatedInto {
                    written: nw_plain.len() as u64,
                    consumed: nw_z1.len() as u64
                })
        );
        assert!(&(&out)[..sentinel.len()] == &sentinel);
        assert!(&(&out)[sentinel.len()..out.len()] == &nw_plain);
        Ok(())
    });
}

#[test]
fn inflate_prefix_distinguishes_complete_prefix_reached_need_input_and_errors() {
    rt::testing::check(|| {
        let (mut sc, mut out) = (InflateScratch::new(), Vec::new());
        for row in PREFIX_CASES.iter() {
            let data = hex(row.stream_hex);
            out.clear();
            let got = match row.frame {
                Frame::Raw => inflate_prefix_with_scratch_into(
                    &data,
                    Options {
                        max_out: row.max_out,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0,
                    },
                    WINDOW,
                    &mut sc,
                    &mut out,
                )?,
                Frame::Zlib => inflate_zlib_prefix_with_scratch_into(
                    &data,
                    Options {
                        max_out: row.max_out,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0,
                    },
                    &mut sc,
                    &mut out,
                )?,
            };
            assert!(got == row.want, "{}", row.label);
            assert_bytes_eq(row.label, &out, &row.want_text.as_bytes().to_vec());
        }
        let (empty_z, hfix, mut big) = (
            deflate_zlib(b""),
            hex(HELLO_FIXED_HEX),
            prng_bytes(0x1122_3344, 70_000),
        );
        out.clear();
        assert!(
            inflate_prefix_into(
                b"",
                Options {
                    max_out: 0,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                },
                WINDOW,
                &mut out
            )? == (InflatePrefix::NeedInput {
                written: 0,
                consumed: 0
            })
        );
        assert_eq!(out.len() as u64, 0);
        assert!(
            inflate_zlib_prefix_into(
                &empty_z,
                Options {
                    max_out: 10,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                },
                &mut out
            )? == (InflatePrefix::Complete {
                written: 0,
                consumed: 8
            })
        );
        assert_eq!(out.len() as u64, 0);
        for &cut in [4u64, 5, 6, 7].iter() {
            check_prefix_eq(
                Frame::Zlib,
                &(&empty_z)[..cut as usize],
                0,
                InflatePrefix::NeedInput {
                    written: 0,
                    consumed: 4,
                },
                b"",
                &mut sc,
                &mut out,
            )?;
        }
        for (h, want_c) in [
            (Str::lit("000500faff68656c6c6f010100feff21"), 15u64),
            (Str::lit("000500faff68656c6c6f"), 10),
        ]
        .iter()
        {
            check_prefix_eq(
                Frame::Raw,
                &hex(h),
                5,
                InflatePrefix::PrefixReached {
                    written: 5,
                    consumed: *want_c,
                },
                b"hello",
                &mut sc,
                &mut out,
            )?;
        }
        out.clear();
        assert!(matches!(
            inflate_prefix_with_scratch_into(
                &hex("000500faff68656c6c6f0105"),
                Options {
                    max_out: 5,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                },
                WINDOW,
                &mut sc,
                &mut out
            )?,
            InflatePrefix::PrefixReached { written: 5, .. }
        ));
        assert!(&out == b"hello");
        expect_err(
            "prefix bad nlen",
            prefix_scratch_err(
                Frame::Raw,
                &hex("0105000000"),
                Options {
                    max_out: 0,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0,
                },
                &mut sc,
                &mut out,
            ),
            Error::Malformed,
        );
        let (mut fw, mut fix_plain) = (bits_new(), Vec::<u8>::with_capacity(128));
        bits_push(&mut fw, 3, 3);
        bits_push_fixed_lits(&mut fw, b"abcdefg");
        fix_plain.extend_from_slice(b"abcdefg");
        push_repeat_bytes(&mut fix_plain, 4, 50);
        bits_push_fixed_match(&mut fw, 50, 4);
        let cut_mid = fw.bytes.len() as u64 + 2;
        bits_push_fixed_lit(&mut fw, b'Z');
        fix_plain.push(b'Z');
        push_repeat_bytes(&mut fix_plain, 1, 40);
        bits_push_fixed_match(&mut fw, 40, 1);
        let fw_bytes = bits_finish_fixed(fw, 0);
        let mut fix_z = wrap_zlib(&fw_bytes, &fix_plain, 7);
        for &(lim, mode) in [
            (7u64, PrefixInput::TruncatedScratch),
            (8, PrefixInput::TruncatedScratch),
            (10, PrefixInput::TruncatedScratch),
            (23, PrefixInput::TruncatedScratch),
            (56, PrefixInput::TruncatedScratch),
            (57, PrefixInput::TruncatedScratch),
            (58, PrefixInput::FullOneShot),
            (59, PrefixInput::FullOneShot),
            (75, PrefixInput::FullOneShot),
            (fix_plain.len() as u64 - 1, PrefixInput::FullOneShot),
        ]
        .iter()
        {
            out.clear();
            let st = match mode {
                PrefixInput::TruncatedScratch => inflate_prefix_with_scratch_into(
                    &(&fw_bytes)[..cut_mid as usize],
                    Options {
                        max_out: lim,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0,
                    },
                    WINDOW,
                    &mut sc,
                    &mut out,
                )?,
                PrefixInput::FullOneShot => inflate_prefix_into(
                    &fw_bytes,
                    Options {
                        max_out: lim,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0,
                    },
                    WINDOW,
                    &mut out,
                )?,
            };
            match st {
                InflatePrefix::PrefixReached { written, .. } => {
                    assert_eq!(written, lim);
                    assert!(&out == &(&fix_plain)[..lim as usize]);
                }
                _ => {
                    assert!(false);
                }
            }
        }
        let mut bw = bits_fixed(0);
        bits_push_fixed_lit(&mut bw, b'a');
        bits_push_fixed_match(&mut bw, 20, 5);
        expect_err(
            "prefix bad dist",
            prefix_scratch_err(
                Frame::Raw,
                &bits_into_bytes(bw, 0),
                Options {
                    max_out: 3,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0,
                },
                &mut sc,
                &mut out,
            ),
            Error::Malformed,
        );
        let sent: [u8; 4] = [1, 2, 3, 4];
        check_prefix_eq(
            Frame::Raw,
            &fw_bytes,
            fix_plain.len() as u64,
            InflatePrefix::Complete {
                written: fix_plain.len() as u64,
                consumed: fw_bytes.len() as u64,
            },
            &fix_plain,
            &mut sc,
            &mut out,
        )?;
        check_prefix_eq(
            Frame::Zlib,
            &with_trailing(&fix_z, 5),
            fix_plain.len() as u64,
            InflatePrefix::Complete {
                written: fix_plain.len() as u64,
                consumed: fix_z.len() as u64,
            },
            &fix_plain,
            &mut sc,
            &mut out,
        )?;
        copy_into_u8(&mut out, &sent);
        assert!(
            inflate_zlib_prefix_with_scratch_into(
                &fix_z,
                Options {
                    max_out: fix_plain.len() as u64,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                },
                &mut sc,
                &mut out
            )? == (InflatePrefix::Complete {
                written: fix_plain.len() as u64,
                consumed: fix_z.len() as u64
            })
        );
        assert!(&(&out)[..sent.len()] == &sent);
        assert!(&(&out)[sent.len()..out.len()] == &fix_plain);
        for &drop in [1u64, 2, 3, 4].iter() {
            copy_into_u8(&mut out, &sent);
            assert!(
                inflate_zlib_prefix_with_scratch_into(
                    &(&fix_z)[..(fix_z.len() as u64 - drop) as usize],
                    Options {
                        max_out: fix_plain.len() as u64,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0
                    },
                    &mut sc,
                    &mut out
                )? == (InflatePrefix::NeedInput {
                    written: fix_plain.len() as u64,
                    consumed: fix_z.len() as u64 - 4
                })
            );
            assert!(&(&out)[..sent.len()] == &sent);
            assert!(&(&out)[sent.len()..out.len()] == &fix_plain);
        }
        let at_63__ = fix_z.len() - 1;
        fix_z[at_63__] ^= 0x80;
        copy_into_u8(&mut out, &sent);
        expect_err(
            "prefix bad adler",
            prefix_scratch_err(
                Frame::Zlib,
                &fix_z,
                Options {
                    max_out: fix_plain.len() as u64,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0,
                },
                &mut sc,
                &mut out,
            ),
            Error::ChecksumMismatch,
        );
        assert!(&out == &sent);
        out.clear();
        match inflate_zlib_prefix_with_scratch_into(
            &fix_z,
            Options {
                max_out: fix_plain.len() as u64 - 1,
                max_blocks: DEFAULT_MAX_BLOCKS,
                size_hint: 0,
            },
            &mut sc,
            &mut out,
        )? {
            InflatePrefix::PrefixReached { written, .. } => {
                assert_eq!(written, fix_plain.len() as u64 - 1);
            }
            _ => {
                assert!(false);
            }
        }
        assert!(&out == &(&fix_plain)[..fix_plain.len() - 1]);
        copy_into_u8(&mut out, &sent);
        for (lbl, h, mb, want) in [
            (
                Str::lit("reserved"),
                Str::lit("0700"),
                16u64,
                Error::Malformed,
            ),
            (
                Str::lit("blk limit"),
                Str::lit("0300"),
                0,
                Error::BlockLimit,
            ),
            (
                Str::lit("back ref"),
                Str::lit("030200"),
                16,
                Error::Malformed,
            ),
        ]
        .iter()
        {
            expect_err(
                lbl,
                prefix_scratch_err(
                    Frame::Raw,
                    &hex(h),
                    Options {
                        max_out: 16,
                        max_blocks: *mb,
                        size_hint: 0,
                    },
                    &mut sc,
                    &mut out,
                ),
                *want,
            );
        }
        assert!(&out == &sent);
        out.clear();
        assert!(matches!(
            inflate_prefix_with_scratch_into(
                &(&hfix)[..6],
                Options {
                    max_out: 5,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                },
                WINDOW,
                &mut sc,
                &mut out
            )?,
            InflatePrefix::PrefixReached { written: 5, .. }
        ));
        assert!(&out == b"hello");
        let dyn_plain: Vec<u8> = (0..2_156u64)
            .map(|i| {
                if i < 1_200 {
                    b'A'
                } else if i < 1_500 {
                    b'B'
                } else if i < 1_756 {
                    (i - 1_500) as u8
                } else {
                    (0x30 + ((i - 1_756) % 10)) as u8
                }
            })
            .collect::<Vec<_>>();
        let dyn_z = deflate_zlib(&dyn_plain);
        let dzv = &dyn_z[..];
        let (mut saw_need, mut saw_prefix) = (false, false);
        for cut in 0..=dzv.len() as u64 {
            out.clear();
            match inflate_zlib_prefix_with_scratch_into(
                &dzv[..cut as usize],
                Options {
                    max_out: 1_510,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0,
                },
                &mut sc,
                &mut out,
            )? {
                InflatePrefix::NeedInput { written, consumed } => {
                    assert!(written < 1_510);
                    assert!(consumed <= cut);
                    assert!(&out == &(&dyn_plain)[..written as usize]);
                    saw_need = true;
                }
                InflatePrefix::PrefixReached { written, consumed } => {
                    assert_eq!(written, 1_510);
                    assert!(consumed <= cut);
                    assert!(&out == &(&dyn_plain)[..1_510]);
                    saw_prefix = true;
                }
                InflatePrefix::Complete { .. } => {
                    assert!(false);
                }
            }
            if cut < dzv.len() as u64 {
                out.clear();
                match inflate_zlib_prefix_into(
                    &dzv[..cut as usize],
                    Options {
                        max_out: 2_156,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0,
                    },
                    &mut out,
                )? {
                    InflatePrefix::NeedInput { written, consumed } => {
                        assert!(written <= 2_156);
                        assert!(consumed <= cut);
                        assert!(&out == &(&dyn_plain)[..written as usize]);
                    }
                    InflatePrefix::PrefixReached { written, consumed } => {
                        assert_eq!(written, 2_156);
                        assert!(consumed <= cut);
                        assert!(&out == &dyn_plain);
                    }
                    InflatePrefix::Complete { .. } => {
                        assert!(false);
                    }
                }
            }
        }
        assert!(saw_need);
        assert!(saw_prefix);
        check_prefix_eq(
            Frame::Zlib,
            dzv,
            dyn_plain.len() as u64,
            InflatePrefix::Complete {
                written: dyn_plain.len() as u64,
                consumed: dzv.len() as u64,
            },
            &dyn_plain,
            &mut sc,
            &mut out,
        )?;
        for i in 0..big.len() as u64 {
            if (i & 7) < 5 {
                big[i as usize] = ((i % 19) + 97) as u8;
            }
        }
        let big_z = deflate_zlib(&big);
        check_prefix_eq(
            Frame::Zlib,
            &big_z,
            big.len() as u64,
            InflatePrefix::Complete {
                written: big.len() as u64,
                consumed: big_z.len() as u64,
            },
            &big,
            &mut sc,
            &mut out,
        )?;
        out.clear();
        let _ = inflate_zlib_prefix_with_scratch_into(
            &(&big_z)[..12],
            Options {
                max_out: 4_096,
                max_blocks: DEFAULT_MAX_BLOCKS,
                size_hint: 0,
            },
            &mut sc,
            &mut out,
        )?;
        expect_err(
            "prefix zlib reserved",
            prefix_scratch_err(
                Frame::Zlib,
                &hex("789c0700"),
                Options {
                    max_out: 16,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0,
                },
                &mut sc,
                &mut out,
            ),
            Error::Malformed,
        );
        check_scratch_eq(
            Frame::Zlib,
            &big_z,
            Options::default(),
            &big,
            &mut sc,
            &mut out,
        )?;
        Ok(())
    });
}

#[test]
fn adler_32_matches_golden_vectors_across_simd_boundaries_max_seeds_and_multi_block_flips() {
    rt::testing::check(|| {
        let (ff, mix_prng, mut plain) = (
            vec_u8_filled(65_536, 0xff),
            prng_bytes(0x2026_14a1, 11_072),
            prng_bytes(0xf0e1_d2c3_b4a5_9687, 70_000),
        );
        let fv = &ff[..];
        for &(n, want) in ADLER_FF_VECTORS.iter() {
            assert_eq!(adler32(&fv[..n as usize]), want);
        }
        let mix4k: Vec<u8> = (0..8_300u64)
            .map(|i| (i * 73 + 19) as u8)
            .collect::<Vec<_>>();
        let split_buf: Vec<u8> = (0..5_000u64)
            .map(|i| ((i * 97 + 13) & 0xff) as u8)
            .collect::<Vec<_>>();
        let (whole, mv) = (adler32(&split_buf), &mix4k[..]);
        assert_eq!(adler32(&(&mix4k)[..4_129]), 0x3fa1_087c);
        assert_eq!(adler32_from(1, b""), 1);
        assert_eq!(adler32_from(whole, b""), whole);
        assert_eq!(adler32_from(0xffff_ffff, b""), ((14u32 << 16) | 14));
        for &cut in [0u64, 1, 31, 32, 33, 2_047, 2_048, 2_049, 4_999, 5_000].iter() {
            assert_eq!(
                adler32_from(
                    adler32_from(1, &(&split_buf)[..cut as usize]),
                    &(&split_buf)[cut as usize..split_buf.len()]
                ),
                whole
            );
        }
        for &seed in [1u32, 0xffff_ffff, 0xfff0_fff0, 0x1234_5678].iter() {
            for &n in [
                0u64, 1, 63, 64, 65, 127, 128, 129, 191, 192, 193, 255, 256, 4_095, 4_096, 4_097,
                4_129, 5_503, 5_504, 5_505, 5_568, 8_191, 8_192, 8_193, 8_300, 11_008,
            ]
            .iter()
            {
                assert_eq!(
                    adler32_from(seed, &fv[..n as usize]),
                    adler32_scalar_ref(seed, &fv[..n as usize])
                );
                assert_eq!(
                    adler32_from(seed, &(&mix_prng)[..n as usize]),
                    adler32_scalar_ref(seed, &(&mix_prng)[..n as usize])
                );
                if n <= mix4k.len() as u64 {
                    assert_eq!(
                        adler32_from(seed, &(&mix4k)[..n as usize]),
                        adler32_scalar_ref(seed, &(&mix4k)[..n as usize])
                    );
                }
            }
        }
        assert_eq!(
            adler32_from(
                adler32_from(
                    adler32_from(adler32_from(1, &fv[..4_095]), &fv[4_095..8_192]),
                    &fv[8_192..12_289]
                ),
                &fv[12_289..fv.len()]
            ),
            adler32_scalar_ref(1, fv)
        );
        assert_eq!(
            adler32_from(0xfff0_fff0, fv),
            adler32_scalar_ref(0xfff0_fff0, fv)
        );
        assert_eq!(
            adler32_from(
                adler32_from(
                    adler32_from(
                        adler32_from(adler32_from(1, &mv[..63]), &mv[63..65]),
                        &mv[65..4_095]
                    ),
                    &mv[4_095..4_097]
                ),
                &mv[4_097..mv.len()]
            ),
            adler32(mv)
        );
        for i in 0..80_000u64 {
            plain.push(((i * 17 + (i >> 3)) & 31) as u8);
        }
        for _ in 0..70_000u64 {
            plain.push(0xff);
        }
        let (mut z_dyn, mut z_sto) = (deflate_zlib_level(&plain, 6), deflate_zlib_level(&plain, 0));
        let (mut sc, mut out, opts) = (
            InflateScratch::new(),
            Vec::<u8>::with_capacity(221_024),
            Options {
                max_out: 221_024,
                max_blocks: DEFAULT_MAX_BLOCKS,
                size_hint: 0,
            },
        );
        check_scratch_eq(Frame::Zlib, &z_dyn, opts, &plain, &mut sc, &mut out)?;
        check_scratch_eq(Frame::Zlib, &z_sto, opts, &plain, &mut sc, &mut out)?;
        copy_into_u8(&mut out, &[0x12, 0x34]);
        let at_73__ = z_dyn.len() - 2;
        z_dyn[at_73__] ^= 0x80;
        expect_err(
            "220k dyn bad adler",
            scratch_err(Frame::Zlib, &z_dyn, opts, &mut sc, &mut out),
            Error::ChecksumMismatch,
        );
        let at_74__ = z_dyn.len() - 2;
        z_dyn[at_74__] ^= 0x80;
        let at_75__ = z_sto.len() - 1;
        z_sto[at_75__] ^= 0x01;
        expect_err(
            "220k sto bad adler",
            scratch_err(Frame::Zlib, &z_sto, opts, &mut sc, &mut out),
            Error::ChecksumMismatch,
        );
        assert!(&out == &[0x12, 0x34]);
        assert_eq!(
            inflate_zlib_with_scratch_into(&z_dyn, opts, &mut sc, &mut out)?,
            plain.len() as u64
        );
        assert!(&(&out)[..2] == &[0x12, 0x34]);
        assert!(&(&out)[2..out.len()] == &plain);
        Ok(())
    });
}

#[test]
fn adler_32_incremental_split_model_matches_scalar_reference() {
    fn run(seed: u64) -> TestResult {
        let (mut tape, edge_lens, hi_seeds) = (
            Tape::fresh(seed),
            [0, 1, 15, 16, 17, 31, 32, 33, 63, 64],
            [1, 0xfff0_fff0, 0xffff_ffff, 0xfff1_0000],
        );
        for _ in 0..100u64 {
            let (init, n): (u32, u64) = (
                if tape.bool() {
                    hi_seeds[tape.pick(hi_seeds.len() as u64) as usize]
                } else {
                    tape.uint_span(0, 0xffff_ffff) as u32
                },
                if tape.bool() {
                    edge_lens[tape.pick(edge_lens.len() as u64) as usize]
                } else {
                    tape.pick(601)
                },
            );
            let buf = if tape.pick(5) == 0 {
                vec_u8_filled(n, 0xff)
            } else {
                prng_bytes(1 + tape.uint_span(0, 0xffff_ffff), n)
            };
            let bv = &buf[..];
            let (mut pos, mut running, parts) = (0u64, init, 1 + tape.pick(4));
            for p in 0..parts {
                let end = if p + 1 == parts {
                    n
                } else {
                    pos + tape.pick(n - pos + 1)
                };
                running = adler32_from(running, &bv[pos as usize..end as usize]);
                pos = end;
            }
            let ref_val = adler32_scalar_ref(init, bv);
            assert_eq!(adler32_from(init, bv), ref_val);
            assert_eq!(running, ref_val);
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn huffman_table_builders_validate_kraft_sums_compact_tails_and_code_find_boundaries() {
    rt::testing::check(|| {
        let (mut c, mut cmeta) = (code_empty(), compact_meta_empty());
        let (mut ctbl, mut csorted) = ([COMPACT_NONE; 256], [0u16; 288]);
        assert_eq!(code_set_root(&SKEW_16, 10, false, &mut c), 2);
        assert_eq!(
            compact_build_table(&SKEW_16, COMPACT_LIT_BITS, false, &mut cmeta, &mut ctbl),
            COMPACT_LIT_BITS
        );
        code_fill_tail(&SKEW_16, 10, &mut c);
        compact_fill_tail(&SKEW_16, COMPACT_LIT_BITS, &mut cmeta, &mut csorted);
        for symbol in 0..SKEW_16.len() as u64 {
            let (width, code) = (SKEW_16[symbol as usize] as u64, (1u64 << symbol) - 1);
            let want = width | (symbol << 8);
            for suffix in 0..(1u64 << (15 - width)) {
                let word = code | (suffix << width);
                assert_eq!(code_find(&c, word), want);
                if width <= COMPACT_LIT_BITS {
                    assert_eq!(ctbl[(word & 255) as usize] as u64, ((symbol << 4) | width));
                } else {
                    assert_eq!(ctbl[(word & 255) as usize], COMPACT_NONE);
                    assert_eq!(compact_find(&cmeta, &csorted, word), want);
                }
            }
        }
        let (empty_dist, mut single, mut c32, mut m32) = (
            code_empty(),
            code_empty(),
            code_empty(),
            compact_meta_empty(),
        );
        let (mut dst, mut pos) = ([0u8; 4], 0);
        let (mut bits, mut unused) = (
            Bits {
                at: 0,
                buffer: 0x3fff,
                count: 14,
            },
            Bits {
                at: 0,
                buffer: 1,
                count: 1,
            },
        );
        let (mut t32, mut s32, mut tiny_tbl) = ([COMPACT_NONE; 64], [0u16; 32], [COMPACT_NONE; 32]);
        assert_eq!(code_set_root(&[1], 10, true, &mut single), 1);
        assert_eq!(code_set_root(&DIST_TREE_32, 10, true, &mut c32), 2);
        assert_eq!(
            compact_build_table(&DIST_TREE_32, COMPACT_DIST_BITS, true, &mut m32, &mut t32),
            COMPACT_DIST_BITS
        );
        expect_err(
            "decode_one_code trunc",
            decode_one_err(&mut bits, &c, &empty_dist, &mut pos, &mut dst),
            Error::Truncated,
        );
        expect_err(
            "decode_one_code unused",
            decode_one_err(&mut unused, &single, &empty_dist, &mut pos, &mut dst),
            Error::Malformed,
        );
        code_fill_tail(&DIST_TREE_32, 10, &mut c32);
        compact_fill_tail(&DIST_TREE_32, COMPACT_DIST_BITS, &mut m32, &mut s32);
        let codes32 = canonical_codes(&DIST_TREE_32);
        for symbol in 0..DIST_TREE_32.len() as u64 {
            let (w, code) = (
                DIST_TREE_32[symbol as usize] as u64,
                codes32[symbol as usize] as u64,
            );
            let (want, hi) = (w | (symbol << 8), code | (((1u64 << (15 - w)) - 1) << w));
            assert_eq!(code_find(&c32, code), want);
            assert_eq!(code_find(&c32, hi), want);
            if w <= COMPACT_DIST_BITS {
                assert_eq!(t32[(code & 63) as usize] as u64, ((symbol << 4) | w));
                assert_eq!(t32[(hi & 63) as usize] as u64, ((symbol << 4) | w));
            } else {
                assert_eq!(t32[(code & 63) as usize], COMPACT_NONE);
                assert_eq!(t32[(hi & 63) as usize], COMPACT_NONE);
                assert_eq!(compact_find(&m32, &s32, code), want);
                assert_eq!(compact_find(&m32, &s32, hi), want);
            }
        }
        let (mut m_small, mut c30, mut empty_c, mut lc, mut dc) = (
            compact_meta_empty(),
            code_empty(),
            code_empty(),
            code_empty(),
            code_empty(),
        );
        let (_, u_d, ml_d) = kraft_counts(&DIST_TREE_32, Alphabet::CodeLengths)?;
        let (_, u_e, ml_e) = kraft_counts(&[0, 0, 0], Alphabet::Distances)?;
        let (k_l, u_l, ml_l) = kraft_counts(&[0, 1, 0], Alphabet::Literals)?;
        let (_, u_ld, ml_ld) = kraft_counts(&[1], Alphabet::Distances)?;
        assert_eq!(
            compact_build_table(
                &DIST_TREE_32,
                COMPACT_DIST_BITS,
                true,
                &mut m_small,
                &mut tiny_tbl
            ),
            0
        );
        assert_eq!(code_set_root(&DIST_TREE_30, 10, true, &mut c30), 2);
        assert_eq!(code_set_root(b"", 10, true, &mut empty_c), 1);
        assert_eq!(code_set_root(b"", 10, false, &mut empty_c), 0);
        assert_eq!(code_set_root(&[2, 2], 10, true, &mut empty_c), 0);
        assert_eq!(u_d, 32);
        assert_eq!(ml_d, 12);
        assert_eq!(u_e, 0);
        assert_eq!(ml_e, 0);
        assert_eq!(k_l[0], 0);
        assert_eq!(k_l[1], 1);
        assert_eq!(u_l, 1);
        assert_eq!(ml_l, 1);
        assert_eq!(u_ld, 1);
        assert_eq!(ml_ld, 1);
        for (lh, alpha) in KRAFT_ERR_CASES.iter() {
            expect_err(lh, kraft_err(&hex(lh), *alpha), Error::Malformed);
        }
        expect_err(
            "kraft 289",
            kraft_err(&[0u8; 289], Alphabet::Distances),
            Error::Malformed,
        );
        let flens = huffman_lengths(&fib_freqs(25), 15);
        let (fcodes, dcodes, sc_codes) = (
            canonical_codes(&flens),
            canonical_codes(&DIST_TREE_30),
            canonical_codes(&SKEW_16),
        );
        let (mut bt, mut bs) = ([0u8; 512], [zero_step(); 512]);
        assert!(code_set(&flens, &mut lc));
        assert!(code_is_whole(&lc));
        assert!(code_set(&DIST_TREE_30, &mut dc));
        assert!(code_is_whole(&dc));
        for s in 0..flens.len() as u64 {
            assert_eq!(
                code_find(&lc, fcodes[s as usize] as u64),
                (flens[s as usize] as u64 | (s << 8))
            );
        }
        fill_number_table(
            &dc,
            9,
            DIST_TREE_30.len() as u64,
            &DIST_BASE,
            &DIST_EXTRA,
            &mut bt,
            &mut bs,
        );
        for s in 0..DIST_TREE_30.len() as u64 {
            assert_eq!(
                code_find(&dc, dcodes[s as usize] as u64),
                (DIST_TREE_30[s as usize] as u64 | (s << 8))
            );
            assert_eq!(
                bt[(dcodes[s as usize] as u64 & 511) as usize] as u64,
                (if DIST_TREE_30[s as usize] <= 9 {
                    DIST_TREE_30[s as usize] as u64 + DIST_EXTRA[s as usize] as u64
                } else {
                    NUMBER_TAG
                })
            );
        }
        let (mut under_c, mut lone_c, mut sc, mut l7, mut uc) = (
            code_empty(),
            code_empty(),
            code_empty(),
            code_empty(),
            code_empty(),
        );
        let mut lone7: [u8; 10] = [0u8; 10];
        lone7[7] = 1;
        assert!(code_set(b"", &mut empty_c));
        assert!(code_is_empty(&empty_c));
        assert_eq!(code_find(&empty_c, 0), 0);
        assert!(!code_set(&[1, 1, 1], &mut empty_c));
        assert!(code_set(&[2, 2], &mut under_c));
        assert!(!code_is_whole(&under_c));
        assert!(!code_is_lone(&under_c));
        assert!(code_set(&[1], &mut lone_c));
        assert!(code_is_lone(&lone_c));
        assert!(!code_is_whole(&lone_c));
        assert_eq!(code_find(&lone_c, 0), 1);
        assert_eq!(code_find(&lone_c, 1), 0);
        assert!(code_set(&SKEW_16, &mut sc));
        assert!(code_is_whole(&sc));
        assert!(code_set(&lone7, &mut l7));
        assert!(code_is_lone(&l7));
        assert_eq!(l7.used[15], 16_384);
        assert_eq!(code_find(&l7, 0), (1 | (7u64 << 8)));
        assert_eq!(code_find(&l7, 1), 0);
        assert_eq!(code_find(&l7, 0x7fff), 0);
        assert!(code_set(&[2, 3, 10], &mut uc));
        assert!(!code_is_whole(&uc));
        assert!(code_find(&uc, reverse_bits(uc.used[15] - 1, 15) as u64) != 0);
        assert_eq!(code_find(&uc, reverse_bits(uc.used[15], 15) as u64), 0);
        for s in 0..SKEW_16.len() as u64 {
            assert_eq!(
                code_find(&sc, sc_codes[s as usize] as u64 | 0xffff_8000),
                (SKEW_16[s as usize] as u64 | (s << 8))
            );
        }
        Ok(())
    });
}

#[test]
fn huffman_length_limiting_repairs_kraft_overflow_and_matches_radix_and_fast_paths() {
    rt::testing::check(|| {
        let (mut empty_lens, empty_f) = ([9u8; 4], []);
        huffman_lengths_into(&empty_f, 15, &mut empty_lens);
        huffman_lengths_fast(&empty_f, 15, &mut empty_lens);
        assert!(&huffman_lengths(&[42], 15) == &[1]);
        let mut zk: u64 = 0;
        for &l in huffman_lengths(&[0u32; 5], 7).iter() {
            if l > 0 {
                zk += 1u64 << (7 - l as u64);
            }
        }
        assert_eq!(zk, 128);
        for &(lo, hi, lim) in [(18u64, 37u64, 15u64), (9, 20, 7)].iter() {
            for cnt in lo..hi {
                let f = fib_freqs(cnt);
                assert_kraft_exact(&f, &huffman_lengths(&f, lim), lim);
            }
        }
        let (mut leaves, mut internals, mut weight, mut parent) =
            ([0u16; 288], [0u16; 288], [0u64; 576], [0u16; 576]);
        let (fib24, fib18) = (fib_freqs(24), fib_freqs(18));
        let f286: Vec<u32> = (0..286u64)
            .map(|i| {
                if i < fib24.len() as u64 {
                    fib24[i as usize]
                } else if i == 256 {
                    1
                } else {
                    0
                }
            })
            .collect::<Vec<_>>();
        let (mut lf286, mut ls286) = ([0u8; 286], [0u8; 286]);
        huffman_lengths_fast(&f286, 15, &mut lf286);
        huffman_lengths_into(&f286, 15, &mut ls286);
        assert!(&lf286 == &ls286);
        assert_kraft_exact(&f286, &lf286, 15);
        check_huff_8(&[0u32; 8], 0, 1);
        check_huff_8(&[0, 0, 0, 0, 0, 42, 0, 0], 0, 5);
        check_huff_8(&[0, 0, 7, 0, 0, 0, 0, 999], 2, 7);
        for &kind in [
            HuffDistKind::Uniform,
            HuffDistKind::Medium,
            HuffDistKind::LargePeak,
        ]
        .iter()
        {
            let mut ft: Vec<u32> = (0..256u64)
                .map(|i| match kind {
                    HuffDistKind::Uniform => 10 + (i & 3) as u32,
                    HuffDistKind::Medium => ((i * 37) % 97 + 1) as u32 * 257,
                    HuffDistKind::LargePeak => ((i * 37) % 97 + 1) as u32 * 500,
                })
                .collect::<Vec<_>>();
            if matches!(kind, HuffDistKind::LargePeak) {
                let fm = &mut ft[..3];
                set_u32(fm, &[(0, 65_536), (1, 70_000), (2, 66_000)]);
            }
            let mut sum_f: u64 = 0;
            for &v in (&ft).iter() {
                sum_f += v as u64;
            }
            let (mut lf, mut lw) = ([0u8; 256], [0u8; 256]);
            huffman_lengths_fast(&ft, 15, &mut lf);
            huffman_lengths_with(
                &ft,
                15,
                &mut lw,
                &mut leaves,
                &mut internals,
                &mut weight,
                &mut parent,
            );
            assert!(sum_f < 0x007f_fff0);
            assert!(&lf == &lw);
        }
        let f_fib: Vec<u32> = (0..32u64)
            .map(|i| {
                if i < fib18.len() as u64 {
                    fib18[i as usize]
                } else {
                    0
                }
            })
            .collect::<Vec<_>>();
        let (mut lf_fib, mut lw_fib) = ([0u8; 32], [0u8; 32]);
        huffman_lengths_fast(&f_fib, 15, &mut lf_fib);
        huffman_lengths_with(
            &f_fib,
            15,
            &mut lw_fib,
            &mut leaves,
            &mut internals,
            &mut weight,
            &mut parent,
        );
        let mut seen_15 = false;
        for &l in lf_fib.iter() {
            if l == 15 {
                seen_15 = true;
            }
        }
        assert!(&lf_fib == &lw_fib);
        assert!(seen_15);
        assert_kraft_exact(&f_fib, &lf_fib, 15);
        let (mut big_f, mut f_iso) = ([0u32; 30], [0u32; 30]);
        set_u32(&mut big_f, &[(0, 0x007f_fff0), (1, 1)]);
        for i in 0..10u64 {
            f_iso[i as usize] = 0x0010_0000 + (i * 12_345) as u32;
        }
        let (mut l_big, mut l_iso, mut l_ref) = ([0u8; 30], [0u8; 30], [0u8; 30]);
        huffman_lengths_into(&big_f, 15, &mut l_big);
        huffman_lengths_into(&f_iso, 15, &mut l_iso);
        huffman_lengths_with(
            &f_iso,
            15,
            &mut l_ref,
            &mut leaves,
            &mut internals,
            &mut weight,
            &mut parent,
        );
        assert_eq!(l_big[0], 1);
        assert_eq!(l_big[1], 1);
        assert!(&l_iso == &l_ref);
        assert_kraft_exact(&f_iso, &l_iso, 15);
        let big1: [u32; 4] = [0x0040_0000, 0, 0, 0];
        let mut l_big1: [u8; 4] = [0u8; 4];
        huffman_lengths_into(&big1, 15, &mut l_big1);
        assert_eq!(l_big1[0], 1);
        assert_eq!(l_big1[1], 1);
        assert_eq!(l_big1[2], 0);
        assert_eq!(l_big1[3], 0);
        Ok(())
    });
}

#[test]
fn rfc_base_indices_block_costs_alignment_and_emit_tokens_packed_produce_exact_encodings() {
    rt::testing::check(|| {
        for len in 3..259u64 {
            let i = length_index(len);
            assert!(len >= LENGTH_BASE[i as usize] as u64);
            assert!(
                (i == LENGTH_BASE.len() as u64 - 1 || len < LENGTH_BASE[(i + 1) as usize] as u64)
            );
        }
        for dist in 1..=32_768u64 {
            let (i, back) = (distance_index(dist), dist - 1);
            let extra = 62 - (back | 2).leading_zeros() as u64;
            assert!(dist >= DIST_BASE[i as usize] as u64);
            assert!((i == DIST_BASE.len() as u64 - 1 || dist < DIST_BASE[(i + 1) as usize] as u64));
            assert_eq!(back_dist_index(back), (extra << 1) + (back >> (extra & 63)));
        }
        let (mut lf, mut df) = ([0u32; 286], [0u32; 30]);
        set_u32(
            &mut lf,
            &[
                (256, 1),
                (97, 1),
                (257, 1),
                (144, 1),
                (145, 1),
                (146, 1),
                (147, 1),
                (148, 1),
                (149, 1),
            ],
        );
        df[0] = 1;
        plan_dyn_bits_check(
            &[144, 145, 146, 147, 148, 149, 97, pack_match(3, 0, 1)],
            &lf,
            &df,
        );
        let (p5, p7) = (
            [0x80, 0x81, 0x82, 0x83, 0x84],
            [0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46],
        );
        for n in 0..8u64 {
            let tn: Vec<u32> = (0..n).map(|i| (144 + i) as u32).collect::<Vec<_>>();
            let (mut w, mut out, mut ws, mut os) =
                (BitWriter::new(), Vec::new(), BitWriter::new(), Vec::new());
            emit_fixed_packed(&mut w, &mut out, false, &tn, n * 9 + 16);
            assert_eq!(w.nb, (2 + n) % 8);
            emit_stored(&mut w, &mut out, &p5, 0, 5, true);
            flush_bits(&mut w, &mut out);
            let mut want: Vec<u8> = (0..n).map(|i| (144 + i) as u8).collect::<Vec<_>>();
            want.extend_from_slice(&p5);
            put_bits(&mut ws, &mut os, 1, n);
            let (est, before) = (stored_bits(ws, 7), os.len() as u64 * 8 + ws.nb);
            emit_stored(&mut ws, &mut os, &p7, 0, 7, true);
            assert!(&inflate(&out, Options::default())? == &want);
            assert_eq!(os.len() as u64 * 8 + ws.nb - before, est);
        }
        let mut all_toks: Vec<u32> = Vec::with_capacity(400);
        let (mut lf2, mut df2) = ([0u32; 286], [0u32; 30]);
        lf2[256] = 1;
        for l in 3..259u64 {
            all_toks.push(pack_match(l, 0, 1));
            lf2[(257 + length_index(l)) as usize] += 1;
        }
        df2[0] += 256;
        for di in 0..DIST_BASE.len() as u64 {
            let lo = DIST_BASE[di as usize] as u64;
            all_toks.push(pack_match(3, di, lo));
            all_toks.push(pack_match(
                258,
                di,
                lo + (1u64 << DIST_EXTRA[di as usize] as u64) - 1,
            ));
            df2[di as usize] += 2;
        }
        lf2[257] += 30;
        lf2[285] += 30;
        plan_dyn_bits_check(&all_toks, &lf2, &df2);
        let (mut wf, mut of) = (BitWriter::new(), Vec::new());
        let want_fix = fixed_bits(&lf2, &df2);
        emit_fixed_packed(&mut wf, &mut of, true, &all_toks, want_fix);
        assert_eq!(of.len() as u64 * 8 + wf.nb, want_fix);
        for count in 0..=33u64 {
            let (mut toks, mut plain): (Vec<u32>, Vec<u8>) =
                (Vec::new(), Vec::<u8>::with_capacity((count * 32) as usize));
            for k in 0..count {
                if k < 4 {
                    toks.push(pack_pair(65 + k * 2, 66 + k * 2));
                    plain.extend_from_slice(&[(65 + k * 2) as u8, (66 + k * 2) as u8]);
                } else if k % 3 == 0 {
                    let b = (0x80 + (k & 0x7f)) as u8;
                    toks.push(b as u32);
                    plain.push(b);
                } else {
                    let (dist, mlen) = (
                        1 + (k % plain.len() as u64),
                        if k % 5 == 0 { 20u64 } else { 4 + (k % 13) },
                    );
                    toks.push(pack_match(mlen, back_dist_index(dist - 1), dist));
                    push_repeat_bytes(&mut plain, dist, mlen);
                }
            }
            assert_raw_exact(&emit_fixed_tokens(&toks), &plain)?;
        }
        let (mut toks_max, mut plain_max): (Vec<u32>, Vec<u8>) =
            (Vec::new(), Vec::<u8>::with_capacity(33_026));
        for k in 0..129u64 {
            let (b0, b1) = (((k * 7 + 13) & 0xff) as u8, ((k * 11 + 29) & 0xff) as u8);
            toks_max.push(pack_pair(b0 as u64, b1 as u64));
            plain_max.extend_from_slice(&[b0, b1]);
        }
        toks_max.push(0);
        for _ in 0..126u64 {
            toks_max.push(pack_match(258, 0, 1));
        }
        toks_max.push(0);
        toks_max.push(pack_match(258, 29, WINDOW));
        plain_max.push(0);
        push_repeat_bytes(&mut plain_max, 1, 126 * 258 + 1);
        for k in 0..258u64 {
            plain_max.push(plain_max[k as usize]);
        }
        assert_eq!(plain_max.len() as u64, 33_026);
        assert_raw_exact(&emit_fixed_tokens(&toks_max), &plain_max)?;
        let (mut slc, mut sll, mut sdc, mut sdl) = ([0u32; 288], [0u8; 288], [0u32; 32], [0u8; 32]);
        set_u32(
            &mut slc,
            &[
                (256, 0),
                (65, reverse_bits(2, 2)),
                (284, reverse_bits(0x7ffe, 15)),
            ],
        );
        set_u8(&mut sll, &[(256, 1), (65, 2), (284, 15)]);
        set_u32(&mut sdc, &[(0, 0), (29, reverse_bits(0x7fff, 15))]);
        set_u8(&mut sdl, &[(0, 1), (29, 15)]);
        let (big_tok, mut w2, mut out2) =
            (pack_match(257, 29, WINDOW), BitWriter::new(), Vec::new());
        emit_tokens_packed(
            &mut w2,
            &mut out2,
            &[big_tok, big_tok, 65],
            &build_spelling(&slc, &sll, 286, &sdc, &sdl, 30),
            slc[256] as u64,
            1,
            160,
        );
        assert_eq!(out2.len() as u64 * 8 + w2.nb, 99);
        flush_bits(&mut w2, &mut out2);
        assert_eq!(
            (load_u64_le(&out2, 0) & ((1u64 << 48) - 1)),
            ((slc[284] as u64 | (30u64 << 15)) | ((sdc[29] as u64 | (8_191u64 << 15)) << 20))
        );
        for &pre in [0u64, 7, 8, 9].iter() {
            let (mut wp, mut op) = (BitWriter::new(), vec_u8_filled(pre, 0xaa));
            put_bits(&mut wp, &mut op, 0x55, 7);
            emit_tokens_packed(
                &mut wp,
                &mut op,
                &[65, 66, 67, pack_pair(68, 69)],
                &FIXED_SPELLING,
                0,
                7,
                208,
            );
            flush_bits(&mut wp, &mut op);
            assert!(op.len() as u64 > pre);
            for j in 0..pre {
                assert_eq!(op[j as usize], 0xaa);
            }
        }
        Ok(())
    });
}

#[test]
fn dynamic_huffman_inflate_decodes_max_len_1_and_8_15_and_rejects_malformed_headers() {
    rt::testing::check(|| {
        let (mut sc, mut got) = (InflateScratch::new(), Vec::<u8>::with_capacity(512));
        let mut ll1: [u8; 257] = [0u8; 257];
        ll1[256] = 1;
        let b1 = dyn_block_stream(&ll1, &[0], &[(0, 1)]);
        assert_eq!(inflate_raw(&b1, 16)?.len() as u64, 0);
        assert_eq!(
            inflate_raw(&dyn_block_stream(&ll1, &[1], &[(0, 1)]), 64)?.len() as u64,
            0
        );
        for k in 0..b1.len() as u64 {
            assert!(matches!(raw_err(&(&b1)[..k as usize], 64), Some(_)));
        }
        expect_err(
            "lone lit unused",
            raw_err(&dyn_block_stream(&ll1, &[0], &[(1, 1)]), 16),
            Error::Malformed,
        );
        for ml in 8..16u64 {
            let mut ll: [u8; 258] = [0u8; 258];
            for k in 0..(ml - 1) {
                ll[k as usize] = (k + 1) as u8;
            }
            set_u8(&mut ll, &[(ml - 1, ml as u8), (256, ml as u8)]);
            let mut w = bits_new();
            bits_push_full_dyn_hdr(&mut w, 258, 1, BlockEnd::Final);
            bits_push_dyn_lens(&mut w, &ll);
            bits_push_cl(&mut w, 0);
            let (c0, cw0) = canon_code_of(&ll, 0);
            for _ in 0..300u64 {
                bits_push(&mut w, c0, cw0);
            }
            bits_push_seq(
                &mut w,
                &[canon_code_of(&ll, ml - 1), canon_code_of(&ll, 256)],
            );
            let want: Vec<u8> = (0..301u64)
                .map(|i| if i < 300 { 0 } else { (ml - 1) as u8 })
                .collect::<Vec<_>>();
            check_scratch_eq(
                Frame::Raw,
                &bits_into_bytes(w, 0),
                Options {
                    max_out: 512,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0,
                },
                &want,
                &mut sc,
                &mut got,
            )?;
        }
        let (mut lld, mut wd) = ([0u8; 258], bits_new());
        set_u8(&mut lld, &[(65, 1), (257, 2), (256, 2)]);
        bits_push_full_dyn_hdr(&mut wd, 258, 16, BlockEnd::Final);
        bits_push_dyn_lens(&mut wd, &lld);
        bits_push_dyn_lens(&mut wd, &SKEW_16);
        let (ca, wa) = canon_code_of(&lld, 65);
        for _ in 0..200u64 {
            bits_push(&mut wd, ca, wa);
        }
        bits_push_seq(
            &mut wd,
            &[
                canon_code_of(&lld, 257),
                canon_code_of(&SKEW_16, 15),
                (0, 6),
                canon_code_of(&lld, 256),
            ],
        );
        let gd = inflate_raw(&bits_into_bytes(wd, 0), 256)?;
        assert_eq!(gd.len() as u64, 203);
        assert_eq!(gd[202], b'A');
        for &ones in [3u64, 1].iter() {
            let mut wp = bits_new();
            bits_push_seq(&mut wp, &[(0b101, 3), (0, 14)]);
            for i in 0..4u64 {
                bits_push(&mut wp, if i < ones { 1 } else { 0 }, 3);
            }
            expect_err(
                "bad precode",
                raw_err(&bits_into_bytes(wp, 0), 64),
                Error::Malformed,
            );
        }
        let (no_body, mut ll_bad) = ([], [0u8; 258]);
        set_u8(&mut ll_bad, &[(0, 1), (1, 1), (256, 1)]);
        expect_err(
            "over litlen",
            raw_err(&dyn_block_stream(&ll_bad[..257], &[0], &no_body), 64),
            Error::Malformed,
        );
        set_u8(&mut ll_bad, &[(0, 2), (1, 0), (256, 2)]);
        expect_err(
            "inc litlen",
            raw_err(&dyn_block_stream(&ll_bad[..257], &[0], &no_body), 64),
            Error::Malformed,
        );
        set_u8(&mut ll_bad, &[(0, 1), (257, 2)]);
        expect_err(
            "over dist",
            raw_err(&dyn_block_stream(&ll_bad, &[1, 1, 1], &no_body), 64),
            Error::Malformed,
        );
        expect_err(
            "inc dist",
            raw_err(&dyn_block_stream(&ll_bad, &[2], &no_body), 64),
            Error::Malformed,
        );
        expect_err(
            "empty dist used",
            raw_err(&dyn_block_stream(&ll_bad, &[0], &[(0, 1), (3, 2)]), 64),
            Error::Malformed,
        );
        for &r in RESERVED_SYMS.iter() {
            let mut bl = bits_fixed(0);
            bits_push_fixed_run(&mut bl, 65, r.lead);
            bits_push(&mut bl, reverse_bits(r.c0, r.w0) as u64, r.w0);
            if r.w1 > 0 {
                bits_push(&mut bl, reverse_bits(r.c1, r.w1) as u64, r.w1);
            }
            bits_push_fixed_run(&mut bl, 66, r.trail);
            expect_err(
                "reserved sym",
                inflate_opts_err(
                    Frame::Raw,
                    &if r.trail > 0 {
                        bits_finish_fixed(bl, 0)
                    } else {
                        bits_into_bytes(bl, 0)
                    }[..],
                    Options {
                        max_out: 2_048,
                        size_hint: 2_048,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                    },
                ),
                Error::Malformed,
            );
        }
        for &(hlit, hdist) in [(287u64, 1u64), (288, 1), (257, 31), (257, 32)].iter() {
            let mut bh = bits_new();
            bits_push_full_dyn_hdr(&mut bh, hlit, hdist, BlockEnd::Final);
            expect_err(
                "bad hdr count",
                raw_err(&bits_into_bytes(bh, 0), 64),
                Error::Malformed,
            );
        }
        for (lbl, sym, cnt, val, eb) in [
            (Str::lit("repeat 16 at 0"), 16u64, 1u64, 0u64, 2u64),
            (Str::lit("repeat 18 overflow"), 18, 2, 127, 7),
        ]
        .iter()
        {
            let mut rw = bits_new();
            bits_push_full_dyn_hdr(&mut rw, 257, 1, BlockEnd::Final);
            for _ in 0..*cnt {
                bits_push_cl(&mut rw, *sym);
                bits_push(&mut rw, *val, *eb);
            }
            expect_err(lbl, raw_err(&bits_into_bytes(rw, 0), 64), Error::Malformed);
        }
        let (mut mx, mut s18) = (bits_new(), bits_new());
        bits_push_full_dyn_hdr(&mut mx, 286, 30, BlockEnd::Final);
        for &(sym, val, eb) in [
            (3u64, 0u64, 0u64),
            (16, 0, 2),
            (17, 7, 3),
            (18, 127, 7),
            (18, 93, 7),
            (1, 0, 0),
            (18, 48, 7),
        ]
        .iter()
        {
            bits_push_cl(&mut mx, sym);
            if eb > 0 {
                bits_push(&mut mx, val, eb);
            }
        }
        bits_push(&mut mx, 0, 1);
        assert_eq!(inflate_raw(&bits_into_bytes(mx, 0), 64)?.len() as u64, 0);
        let (want18, mut l18) = ([0x90, 0x91, 0x92, 0x93, 0x94, 65, 65], [0u8; 258]);
        bits_push(&mut s18, 0b010, 3);
        for ch in 0x90u64..=0x94 {
            bits_push_fixed_lit(&mut s18, ch as u8);
        }
        bits_push(&mut s18, 0, 7);
        bits_push_full_dyn_hdr(&mut s18, 257, 1, BlockEnd::Final);
        set_u8(&mut l18, &[(65, 1), (256, 1)]);
        bits_push_dyn_lens(&mut s18, &l18);
        bits_push(&mut s18, 0b100, 3);
        let mut s18_b = bits_into_bytes(s18, 0);
        assert_eq!(s18_b.len() as u64, 146);
        assert!(&inflate_raw(&s18_b, 64)? == &want18);
        check_scratch_eq(
            Frame::Raw,
            &s18_b,
            Options::default(),
            &want18,
            &mut sc,
            &mut got,
        )?;
        s18_b[15] ^= 0x40;
        expect_err("18+1 bit 126 flip", raw_err(&s18_b, 64), Error::Malformed);
        s18_b[15] ^= 0x40;
        for k in 0..20u64 {
            assert!(matches!(raw_err(&(&s18_b)[..k as usize], 64), Some(_)));
        }
        Ok(())
    });
}

#[test]
fn fast_inflate_rejects_reserved_distance_codes_dist_pos_and_cinfo_violations() {
    rt::testing::check(|| {
        let (fopts, mut dst_w, mut dst_p) = (
            Options {
                max_out: 65_536,
                max_blocks: 16,
                size_hint: 65_536,
            },
            Vec::new(),
            vec![0x5a],
        );
        for &dsym in [30u32, 31].iter() {
            for &(lead, pad) in [(1u64, 0u64), (200, 4_200)].iter() {
                let mut w = bits_fixed(lead + pad + 16);
                bits_push_fixed_run(&mut w, b'A', lead);
                bits_push_seq(
                    &mut w,
                    &[
                        (reverse_bits(1, 7) as u64, 7),
                        (reverse_bits(dsym, 5) as u64, 5),
                    ],
                );
                if pad == 0 {
                    bits_push(&mut w, 0, 7);
                }
                dst_w.clear();
                expect_err(
                    "fixed dsym 30/31",
                    consumed_err(&bits_into_bytes(w, pad), fopts, WINDOW, &mut dst_w),
                    Error::Malformed,
                );
                assert_eq!(dst_w.len() as u64, 0);
            }
            let mut ss = BitBuf {
                bytes: Vec::<u8>::with_capacity(5_400),
                acc: 0,
                nb: 0,
            };
            bits_push(&mut ss, 0b010, 3);
            bits_push_fixed_run(&mut ss, b'A', 300);
            for _ in 0..515u64 {
                bits_push_fixed_match(&mut ss, 258, 1);
            }
            bits_push(&mut ss, 0, 7);
            assert_eq!(ss.bytes.len() as u64, 1_138);
            bits_push(&mut ss, 0b011, 3);
            bits_push_fixed_lits(&mut ss, b"AA");
            bits_push_seq(
                &mut ss,
                &[
                    (reverse_bits(0xc5, 8) as u64, 8),
                    (reverse_bits(dsym, 5) as u64, 5),
                ],
            );
            bits_push_fixed_run(&mut ss, b'B', 4_200);
            let ssb = bits_finish_fixed(ss, 0);
            assert_eq!(ssb.len() as u64, 5_343);
            expect_err(
                "steady dsym 30/31",
                inflate_opts_err(
                    Frame::Raw,
                    &ssb,
                    Options {
                        max_out: 150_000,
                        max_blocks: 4,
                        size_hint: 150_000,
                    },
                ),
                Error::Malformed,
            );
        }
        let mut oob = bits_fixed(0);
        bits_push_fixed_lits(&mut oob, b"AB");
        bits_push_fixed_match(&mut oob, 3, 3);
        expect_err(
            "dist > pos short",
            raw_err(&bits_finish_fixed(oob, 0), 64),
            Error::Malformed,
        );
        let mut big = prng_bytes(0x517c_c1b7_2722_0a95, 600);
        for i in 0..big.len() as u64 {
            big[i as usize] >>= 1;
        }
        for i in 0..480u64 {
            big.push(big[i as usize]);
        }
        let packed_big = deflate(&big);
        expect_err(
            "max_window 256",
            consumed_err(&packed_big, Options::default(), 256, &mut dst_w),
            Error::Malformed,
        );
        assert_eq!(dst_w.len() as u64, 0);
        assert_eq!(
            inflate_consumed_into(&packed_big, Options::default(), 1_024, &mut dst_w)?.written,
            big.len() as u64
        );
        assert!(&dst_w == &big);
        for (case_kind, lbl, hlit, hdist) in [
            (
                FastDistCase::UnassignedCode,
                Str::lit("most=12 unassigned dist"),
                258u64,
                1u64,
            ),
            (
                FastDistCase::FusedDistOob,
                Str::lit("most=12 fused dist oob"),
                258,
                17,
            ),
            (
                FastDistCase::SplitDistOob,
                Str::lit("most=12 split dist oob"),
                274,
                17,
            ),
        ]
        .iter()
        {
            let mut w = bits_new();
            bits_push_seq(
                &mut w,
                &[(0b101, 3), (*hlit - 257, 5), (*hdist - 1, 5), (14, 4)],
            );
            for i in 0..18u64 {
                bits_push(
                    &mut w,
                    if i == 2 {
                        1
                    } else if i == 15 || i == 17 {
                        2
                    } else {
                        0
                    },
                    3,
                );
            }
            match *case_kind {
                FastDistCase::UnassignedCode => {
                    bits_push(&mut w, 1, 2);
                    bits_push_zeros_rle(&mut w, 255);
                    bits_push_seq(&mut w, &[(3, 2), (3, 2), (1, 2)]);
                    for _ in 0..200u64 {
                        bits_push(&mut w, 0, 1);
                    }
                    bits_push(&mut w, 3, 2);
                    let mut wok = bits_fork(&w);
                    bits_push_seq(&mut wok, &[(0, 1), (1, 2)]);
                    assert_eq!(
                        inflate_raw(&bits_into_bytes(wok, 0), 256)?.len() as u64,
                        203
                    );
                    bits_push(&mut w, 1, 1);
                }
                FastDistCase::FusedDistOob => {
                    bits_push(&mut w, 1, 2);
                    bits_push_zeros_rle(&mut w, 255);
                    bits_push_seq(&mut w, &[(3, 2), (3, 2), (1, 2)]);
                    bits_push_zeros_rle(&mut w, 15);
                    bits_push(&mut w, 1, 2);
                    for _ in 0..200u64 {
                        bits_push(&mut w, 0, 1);
                    }
                    bits_push_seq(&mut w, &[(3, 2), (1, 1), (0, 7)]);
                }
                FastDistCase::SplitDistOob => {
                    bits_push_seq(&mut w, &[(3, 2), (3, 2)]);
                    bits_push_zeros_rle(&mut w, 254);
                    bits_push(&mut w, 3, 2);
                    bits_push_zeros_rle(&mut w, 16);
                    bits_push_seq(&mut w, &[(3, 2), (1, 2)]);
                    bits_push_zeros_rle(&mut w, 15);
                    bits_push(&mut w, 1, 2);
                    for _ in 0..200u64 {
                        bits_push(&mut w, 0, 2);
                    }
                    bits_push_seq(&mut w, &[(3, 2), (0, 3)]);
                    let mut wok = bits_fork(&w);
                    bits_push_seq(&mut wok, &[(0, 1), (1, 2)]);
                    assert_eq!(
                        inflate_raw(&bits_into_bytes(wok, 0), 256)?.len() as u64,
                        235
                    );
                    bits_push_seq(&mut w, &[(1, 1), (0, 7)]);
                }
            }
            let coded = bits_into_bytes(w, 4_200);
            assert!(coded.len() >= 4_200);
            expect_err(
                lbl,
                consumed_err(&coded, fopts, WINDOW, &mut dst_p),
                Error::Malformed,
            );
            assert_eq!(dst_p.len() as u64, 1);
            assert_eq!(dst_p[0], 0x5a);
        }
        let (fb, fplain) = build_fixed_cinfo_stream(350, 5, 300, 1_250);
        let copts = Options {
            max_out: fplain.len() as u64 + 1_200,
            max_blocks: 8,
            size_hint: fplain.len() as u64 + 1_200,
        };
        for &ci in [7u8, 1].iter() {
            assert!(&inflate_zlib(&wrap_zlib(&fb, &fplain, ci), copts)? == &fplain);
        }
        expect_err(
            "cinfo 0 dist 300",
            inflate_opts_err(Frame::Zlib, &wrap_zlib(&fb, &fplain, 0), copts),
            Error::Malformed,
        );
        let p150 = deflate_level(&prng_bytes(0x9999, 150_000), 6);
        assert_eq!(inflate_raw(&p150, 150_000)?.len() as u64, 150_000);
        expect_err("150k -1", raw_err(&p150, 149_999), Error::OutputTooLarge);
        expect_err(
            "150k max_blocks 1",
            inflate_opts_err(
                Frame::Raw,
                &p150,
                Options {
                    max_out: 200_000,
                    max_blocks: 1,
                    size_hint: 0,
                },
            ),
            Error::BlockLimit,
        );
        expect_err(
            "mid-stored trunc",
            raw_err(&[1, 5, 0, 0xfa, 0xff, 0x41, 0x42], 64),
            Error::Truncated,
        );
        let dsample = deflate_level(
            b"the quick brown fox jumps over the lazy dog 0123456789 the quick brown fox jumps!",
            6,
        );
        for k in 0..dsample.len() as u64 {
            assert!(matches!(raw_err(&(&dsample)[..k as usize], 256), Some(_)));
        }
        let (mut llw, mut dlw) = ([0u8; 258], [0u8; 20]);
        set_u8(&mut llw, &[(65, 1), (257, 2), (256, 9)]);
        for k in 0..7u64 {
            llw[(66 + k) as usize] = (3 + k) as u8;
        }
        set_u8(&mut dlw, &[(0, 1), (18, 1)]);
        let (ac, al) = canon_code_of(&llw, 65);
        let (mut sc, mut out) = (InflateScratch::new(), Vec::<u8>::with_capacity(4_096));
        for extra_a in 0..4u64 {
            let mut w = bits_new();
            bits_push_full_dyn_hdr(&mut w, 258, 20, BlockEnd::Final);
            bits_push_dyn_lens(&mut w, &llw);
            bits_push_dyn_lens(&mut w, &dlw);
            for _ in 0..(180 + extra_a) {
                bits_push(&mut w, ac, al);
            }
            bits_push_seq(
                &mut w,
                &[
                    canon_code_of(&llw, 257),
                    canon_code_of(&dlw, 18),
                    (0, 8),
                    canon_code_of(&llw, 256),
                ],
            );
            expect_err(
                "wide dyn d>pos",
                cleared_scratch_err(
                    Frame::Raw,
                    &bits_into_bytes(w, 400),
                    Options {
                        max_out: 4_096,
                        size_hint: 4_096,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                    },
                    &mut sc,
                    &mut out,
                ),
                Error::Malformed,
            );
            let mut sb = bits_fixed(4_900);
            bits_push_fixed_run(&mut sb, b'A', 299 + extra_a);
            bits_push_fixed_match(&mut sb, 4, 400);
            let sbb = bits_finish_fixed(sb, 4_500);
            for &hint in [4_096u64, 1_355, 1_356].iter() {
                expect_err(
                    "wide fix12 d>pos",
                    scratch_err(
                        Frame::Raw,
                        &sbb,
                        Options {
                            max_out: 4_096,
                            size_hint: hint,
                            max_blocks: DEFAULT_MAX_BLOCKS,
                        },
                        &mut sc,
                        &mut out,
                    ),
                    Error::Malformed,
                );
            }
            assert_eq!(out.len() as u64, 0);
        }
        let (mut cplain, mut cw) = (prng_bytes(0x2468_ace1_1357_9bdf, 4_096), bits_fixed(16_000));
        bits_push_fixed_lits(&mut cw, &cplain);
        while cplain.len() < 135_000 {
            push_repeat_bytes(&mut cplain, 512, 258);
            bits_push_fixed_match(&mut cw, 258, 512);
        }
        push_repeat_bytes(&mut cplain, 8_192, 16);
        bits_push_fixed_match(&mut cw, 16, 8_192);
        bits_push_alpha_lits(&mut cw, &mut cplain, 400, 0x41, 1, 0, 26);
        let cwb = bits_finish_fixed(cw, 0);
        let (z_w32, z_w4) = (wrap_zlib(&cwb, &cplain, 7), wrap_zlib(&cwb, &cplain, 4));
        let (wopts, mut wout) = (
            Options {
                max_out: cplain.len() as u64 + 1_024,
                max_blocks: DEFAULT_MAX_BLOCKS,
                size_hint: 0,
            },
            Vec::<u8>::with_capacity(cplain.len() + 1_024),
        );
        assert!(cwb.len() >= 4_000);
        check_scratch_eq(Frame::Zlib, &z_w32, wopts, &cplain, &mut sc, &mut wout)?;
        expect_err(
            "cinfo4 scratch",
            cleared_scratch_err(Frame::Zlib, &z_w4, wopts, &mut sc, &mut wout),
            Error::Malformed,
        );
        expect_err(
            "cinfo4 oneshot",
            inflate_opts_err(Frame::Zlib, &z_w4, wopts),
            Error::Malformed,
        );
        expect_err(
            "cinfo4 raw",
            consumed_scratch_err(&cwb, wopts, 4_096, &mut sc, &mut wout),
            Error::Malformed,
        );
        assert_eq!(wout.len() as u64, 0);
        check_scratch_eq(Frame::Zlib, &z_w32, wopts, &cplain, &mut sc, &mut wout)?;
        Ok(())
    });
}

#[test]
fn inflate_decodes_overlapping_matches_split_match_boundaries_and_step_away_lengths() {
    rt::testing::check(|| {
        for &dist in [1u64, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 31, 32, 33, 64, 128].iter() {
            for &run in [3u64, 7, 16, 31, 32, 33, 127, 258].iter() {
                let mut src: Vec<u8> = (0..(140 + dist))
                    .map(|i| ((i * 37 + 11) & 0xff) as u8)
                    .collect::<Vec<_>>();
                push_repeat_bytes(&mut src, dist, run);
                for i in 0..160u64 {
                    src.push(((i * 13 + 7) & 0xff) as u8);
                }
                assert_raw_rt(&deflate(&src), &src)?;
            }
        }
        for &n in [
            0u64, 1, 2, 3, 126, 127, 128, 129, 130, 131, 255, 256, 455, 456, 457, 458, 512, 1_024,
        ]
        .iter()
        {
            let src: Vec<u8> = (0..n)
                .map(|i| (0xff ^ ((i & 1) << 1)) as u8)
                .collect::<Vec<_>>();
            let packed = deflate(&src);
            assert_raw_rt(&packed, &src)?;
            if n > 0 {
                expect_err(
                    "step_away -1",
                    raw_err(&packed, n - 1),
                    Error::OutputTooLarge,
                );
            }
        }
        let (mut sc, seed, mut want, mut out) = (
            InflateScratch::new(),
            prng_bytes(0x9876_5432_10fe_dcba, 256),
            Vec::<u8>::with_capacity(514),
            Vec::<u8>::with_capacity(1_024),
        );
        for dist in 1..=64u64 {
            for &mlen in [3u64, 4, 7, 15, 16, 17, 31, 32, 33, 64, 258].iter() {
                copy_into_u8(&mut want, &seed);
                push_repeat_bytes(&mut want, dist, mlen);
                let mut w = bits_fixed(400);
                bits_push_fixed_lits(&mut w, &seed);
                bits_push_fixed_match(&mut w, mlen, dist);
                let wb = bits_finish_fixed(w, 0);
                check_scratch_eq(
                    Frame::Raw,
                    &wb,
                    Options {
                        max_out: want.len() as u64,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0,
                    },
                    &want,
                    &mut sc,
                    &mut out,
                )?;
                if dist <= 32 {
                    expect_err(
                        "overlap -1",
                        cleared_scratch_err(
                            Frame::Raw,
                            &wb,
                            Options {
                                max_out: want.len() as u64 - 1,
                                max_blocks: DEFAULT_MAX_BLOCKS,
                                size_hint: 0,
                            },
                            &mut sc,
                            &mut out,
                        ),
                        Error::OutputTooLarge,
                    );
                }
            }
        }
        let (mut sw, mut swant) = build_steady_fixed_prefix();
        assert_eq!(swant.len() as u64, 132_096);
        assert_eq!(sw.bytes.len() as u64, 1_802);
        bits_push(&mut sw, 0b011, 3);
        let mut tag: u64 = 1;
        for &d in [31u64, 32, 33, 63, 64, 65].iter() {
            for &l in [3u64, 31, 32, 33, 63, 64, 65, 257, 258].iter() {
                bits_push_alpha_lits(&mut sw, &mut swant, 70, 33, 13, tag * 29 + d + l, 90);
                tag += 1;
                bits_push_fixed_match(&mut sw, l, d);
                push_repeat_bytes(&mut swant, d, l);
            }
        }
        for _ in 0..16u64 {
            for &fd in [24_577u64, 28_123, 32_767, 32_768].iter() {
                bits_push_fixed_match(&mut sw, 4, fd);
                push_repeat_bytes(&mut swant, fd, 4);
            }
        }
        bits_push_alpha_lits(&mut sw, &mut swant, 1_200, 65, 1, 0, 26);
        let swb = bits_finish_fixed(sw, 0);
        assert_eq!(swant.len() as u64, 142_168);
        assert_eq!(swb.len() as u64, 7_107);
        let mut sout: Vec<u8> = Vec::<u8>::with_capacity(swant.len() + 2_048);
        check_scratch_eq(
            Frame::Raw,
            &swb,
            Options {
                max_out: swant.len() as u64 + 2_048,
                max_blocks: 4,
                size_hint: swant.len() as u64 + 2_048,
            },
            &swant,
            &mut sc,
            &mut sout,
        )?;
        let (mut bw, mut bwant) = build_steady_fixed_prefix();
        bits_push(&mut bw, 0b011, 3);
        for dist in 1..=64u64 {
            for &mlen in [3u64, 16, 31, 32, 33, 64, 129, 258].iter() {
                push_repeat_bytes(&mut bwant, dist, mlen);
                bits_push_fixed_match(&mut bw, mlen, dist);
            }
        }
        bits_push_alpha_lits(&mut bw, &mut bwant, 1_200, 0x20, 1, 0, 64);
        let bwb = bits_finish_fixed(bw, 0);
        assert!(bwb.len() >= 4_000);
        let bcap = bwant.len() as u64 + 1_024;
        check_scratch_eq(
            Frame::Raw,
            &bwb,
            Options {
                max_out: bcap,
                size_hint: bcap,
                max_blocks: DEFAULT_MAX_BLOCKS,
            },
            &bwant,
            &mut sc,
            &mut sout,
        )?;
        let mut big200 = prng_bytes(0xdead_beef_cafe_1234, 200_000);
        for k in 0..140_000u64 {
            big200[k as usize] = (big200[k as usize] & 15) + 65;
        }
        inject_short_repeats(&mut big200, 140_000, 300, 64);
        for &lv in [1u8, 6].iter() {
            assert!(
                &inflate(
                    &deflate_level(&big200, lv),
                    Options {
                        max_out: big200.len() as u64,
                        size_hint: big200.len() as u64,
                        max_blocks: DEFAULT_MAX_BLOCKS
                    }
                )? == &big200
            );
        }
        for &sz in [3_600u64, 12_000, 24_000].iter() {
            let mut p = prng_bytes(0x13c0_0000 + sz, sz);
            fill_alpha_64(&mut p);
            inject_short_repeats(&mut p, 1_500, 96, 0);
            assert!(
                &inflate(
                    &deflate_level(&p, 6),
                    Options {
                        max_out: sz,
                        size_hint: sz,
                        max_blocks: DEFAULT_MAX_BLOCKS
                    }
                )? == &p
            );
        }
        let mut single_d = vec_u8_filled(6_000, 0x5a);
        for i in 0..128u64 {
            single_d[i as usize] = i as u8;
        }
        assert!(
            &inflate(
                &deflate_level(&single_d, 6),
                Options {
                    max_out: 6_000,
                    size_hint: 6_000,
                    max_blocks: DEFAULT_MAX_BLOCKS
                }
            )? == &single_d
        );
        Ok(())
    });
}

#[test]
fn inflate_root_tiers_honor_tail_slack_boundaries_and_return_outputtoolarge_on_overflow() {
    rt::testing::check(|| {
        for &(n, want) in PICK_MOST_CASES.iter() {
            assert_eq!(pick_most(n), want);
        }
        let (mut sc, mut out) = (InflateScratch::new(), Vec::<u8>::with_capacity(65_536));
        let (mut coded_list, mut plain_list) = (Vec::new(), Vec::new());
        for &pat in [
            PayloadPattern::Mod3,
            PayloadPattern::HashPrefix(1_200),
            PayloadPattern::HashPrefix(3_600),
            PayloadPattern::RawHash,
        ]
        .iter()
        {
            let mut p: Vec<u8> = Vec::<u8>::with_capacity(4_096);
            for i in 0..4_096u64 {
                let h = ((i.wrapping_mul(2_654_435_761) >> 17)
                    ^ (i.wrapping_mul(1_013_904_223) >> 9))
                    & 255;
                let b = match pat {
                    PayloadPattern::RawHash => h,
                    PayloadPattern::Mod3 => 32 + ((i * 7 + (i / 29) * 13) % 3),
                    PayloadPattern::HashPrefix(lim) => {
                        if i < lim {
                            32 + (h & 63)
                        } else {
                            65
                        }
                    }
                };
                p.push(b as u8);
            }
            coded_list.push(deflate_level(&p, 6));
            plain_list.push(p);
        }
        assert!(coded_list[0].len() < 500);
        assert_eq!(((coded_list[0][0] >> 1) & 3), 2);
        assert!(coded_list[1].len() >= 500);
        assert!(coded_list[1].len() < 1_500);
        assert_eq!(((coded_list[1][0] >> 1) & 3), 2);
        assert!(coded_list[2].len() >= 1_500);
        assert!(coded_list[2].len() < 4_000);
        assert_eq!(((coded_list[2][0] >> 1) & 3), 2);
        assert!(coded_list[3].len() >= 4_000);
        let tight4k = Options {
            max_out: 4_096,
            max_blocks: 16,
            size_hint: 4_096,
        };
        for &dir in [ScanDir::Forward, ScanDir::Reverse].iter() {
            for idx in 0..coded_list.len() as u64 {
                let k = match dir {
                    ScanDir::Forward => idx,
                    ScanDir::Reverse => coded_list.len() as u64 - 1 - idx,
                };
                check_scratch_eq(
                    Frame::Raw,
                    &coded_list[k as usize],
                    Options::default(),
                    &plain_list[k as usize],
                    &mut sc,
                    &mut out,
                )?;
                check_scratch_eq(
                    Frame::Raw,
                    &coded_list[k as usize],
                    tight4k,
                    &plain_list[k as usize],
                    &mut sc,
                    &mut out,
                )?;
                out.clear();
                assert_eq!(
                    inflate_into(&coded_list[k as usize], Options::default(), &mut out)?,
                    4_096
                );
                assert!(&out == &plain_list[k as usize]);
            }
        }
        for &n in [1_200u64, 4_500, 12_000, 40_000].iter() {
            let (mut src, mut st) = (
                Vec::<u8>::with_capacity(n as usize),
                0x1234_5678_9abc_def0 ^ n,
            );
            for _ in 0..n {
                st ^= st << 13;
                st ^= st >> 7;
                st ^= st << 17;
                src.push(
                    (if (st & 31) < 16 {
                        0x61 + (st & 7)
                    } else {
                        0x20 + (st & 0x5f)
                    }) as u8,
                );
            }
            let c = deflate(&src);
            assert_raw_rt(&c, &src)?;
            if c.len() > 4 {
                expect_err(
                    "tier -1 cut",
                    raw_err(&(&c)[..c.len() - 1], n),
                    Error::Truncated,
                );
            }
        }
        let mut sw = bits_new();
        bits_push_seq(&mut sw, &[(0b101, 3), (0, 10), (14, 4)]);
        for i in 0..18u64 {
            bits_push(
                &mut sw,
                if i == 2 {
                    1
                } else if i == 3 || i == 17 {
                    2
                } else {
                    0
                },
                3,
            );
        }
        bits_push_seq(
            &mut sw,
            &[(0, 1), (127, 7), (0, 1), (107, 7), (3, 2), (1, 2)],
        );
        let mut sw_bad = bits_fork(&sw);
        bits_push(&mut sw, 0, 1);
        bits_push(&mut sw_bad, 1, 1);
        assert_eq!(inflate_raw(&bits_into_bytes(sw, 0), 0)?.len() as u64, 0);
        expect_err(
            "single-sym unused",
            raw_err(&bits_into_bytes(sw_bad, 0), 0),
            Error::Malformed,
        );
        for n in 0..=64u64 {
            let p = prng_bytes(0x1000 + n, n);
            check_scratch_eq(
                Frame::Raw,
                &deflate_level(&p, 6),
                Options {
                    max_out: n,
                    size_hint: n,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                },
                &p,
                &mut sc,
                &mut out,
            )?;
            copy_into_u8(&mut out, &[0xaa, 0x55]);
            assert_eq!(
                inflate_zlib_with_scratch_into(
                    &deflate_zlib_level(&p, 6),
                    Options {
                        max_out: n,
                        size_hint: n,
                        max_blocks: DEFAULT_MAX_BLOCKS
                    },
                    &mut sc,
                    &mut out
                )?,
                n
            );
            assert!(&(&out)[..2] == &[0xaa, 0x55]);
            assert!(&(&out)[2..out.len()] == &p);
        }
        for &n in [
            255u64, 256, 257, 258, 259, 260, 1_023, 1_024, 1_025, 4_095, 4_096, 4_097, 8_191,
            8_192, 8_193, 16_383, 16_384, 16_385, 32_767, 32_768, 32_769, 65_535, 65_536, 65_537,
        ]
        .iter()
        {
            let mut p = prng_bytes(0x2000 + n, n);
            if (n & 3) == 0 {
                fill_alpha_64(&mut p);
            }
            copy_into_u8(&mut out, &[0x33]);
            assert_eq!(
                inflate_with_scratch_into(
                    &deflate_level(&p, 6),
                    Options {
                        max_out: n,
                        size_hint: n,
                        max_blocks: DEFAULT_MAX_BLOCKS
                    },
                    &mut sc,
                    &mut out
                )?,
                n
            );
            assert_eq!(out[0], 0x33);
            assert!(&(&out)[1..out.len()] == &p);
            assert!(
                &inflate_zlib(
                    &deflate_zlib_level(&p, 6),
                    Options {
                        max_out: n,
                        size_hint: n,
                        max_blocks: DEFAULT_MAX_BLOCKS
                    }
                )? == &p
            );
        }
        for &irem in [7u64, 8, 9, 15, 16].iter() {
            for &orem in [327u64, 328, 329].iter() {
                let (mut fb, want) = build_fixed_cinfo_stream(128, 35, 40, orem);
                let (z4, exact) = (wrap_zlib(&fb, &want, 4), want.len() as u64);
                for _ in 0..irem {
                    fb.push(0xa5);
                }
                check_scratch_eq(
                    Frame::Raw,
                    &fb,
                    Options {
                        max_out: exact,
                        size_hint: exact,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                    },
                    &want,
                    &mut sc,
                    &mut out,
                )?;
                check_scratch_eq(
                    Frame::Zlib,
                    &z4,
                    Options {
                        max_out: exact,
                        size_hint: exact,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                    },
                    &want,
                    &mut sc,
                    &mut out,
                )?;
                expect_err(
                    "tail -1",
                    cleared_scratch_err(
                        Frame::Raw,
                        &fb,
                        Options {
                            max_out: exact - 1,
                            size_hint: exact,
                            max_blocks: DEFAULT_MAX_BLOCKS,
                        },
                        &mut sc,
                        &mut out,
                    ),
                    Error::OutputTooLarge,
                );
            }
        }
        let (mut padded, mut pfx) = (Vec::<u8>::with_capacity(256), Vec::<u8>::with_capacity(16));
        for n_tail in 6..=32u64 {
            let want: Vec<u8> = (0..(64 + n_tail))
                .map(|i| (65 + ((i + n_tail) % 26)) as u8)
                .collect::<Vec<_>>();
            let wb = fixed_lit_stream(&want);
            let sopts = Options {
                max_out: want.len() as u64 + 2_048,
                max_blocks: 4,
                size_hint: want.len() as u64 + 2_048,
            };
            for pad in 0..=8u64 {
                copy_into_u8(&mut padded, &wb);
                for _ in 0..pad {
                    padded.push(0xa5);
                }
                check_consumed_eq(&padded, sopts, wb.len() as u64, &want, &mut sc, &mut out)?;
            }
        }
        for n_tail in 0..=16u64 {
            let (mut w, mut want) = (bits_new(), Vec::<u8>::with_capacity(3_072));
            bits_push(&mut w, 0b011, 3);
            bits_push_alpha_lits(&mut w, &mut want, 64, 33, 7, n_tail, 90);
            for _ in 0..10u64 {
                bits_push_fixed_match(&mut w, 258, 64);
                push_repeat_bytes(&mut want, 64, 258);
            }
            bits_push_alpha_lits(&mut w, &mut want, n_tail, 65, 3, n_tail, 26);
            let wb = bits_finish_fixed(w, 0);
            check_consumed_eq(
                &wb,
                Options {
                    max_out: want.len() as u64 + 2_048,
                    size_hint: want.len() as u64 + 2_048,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                },
                wb.len() as u64,
                &want,
                &mut sc,
                &mut out,
            )?;
        }
        for &n in [
            63u64, 64, 65, 66, 67, 103, 104, 105, 127, 128, 129, 130, 131, 327, 328, 329, 383, 384,
            385, 1_055, 1_056, 1_057, 4_059, 4_060, 4_061, 4_095, 4_096,
        ]
        .iter()
        {
            let src: Vec<u8> = (0..n)
                .map(|i| {
                    (if (i & 31) < 12 {
                        (0x41 + ((i & 7) << 1)) | 1
                    } else {
                        (0x61 + ((i * 7) & 30)) | 1
                    }) as u8
                })
                .collect::<Vec<_>>();
            let c = deflate_level(&src, 6);
            check_scratch_eq(
                Frame::Raw,
                &c,
                Options {
                    max_out: n,
                    size_hint: n,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                },
                &src,
                &mut sc,
                &mut out,
            )?;
            assert_raw_rt(&c, &src)?;
            copy_into_u8(&mut pfx, &[0xab, 0xcd]);
            expect_err(
                "slack -1",
                scratch_err(
                    Frame::Raw,
                    &c,
                    Options {
                        max_out: n - 1,
                        size_hint: n - 1,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                    },
                    &mut sc,
                    &mut pfx,
                ),
                Error::OutputTooLarge,
            );
            assert!(&pfx == &[0xab, 0xcd]);
        }
        let (mut big_odd, mut dyn_base) = (
            prng_bytes(0x1234_5678_9abc_def0, 5_600),
            prng_bytes(0x9e37_79b9_7f4a_7c15, 1_800),
        );
        for i in 0..140u64 {
            big_odd[i as usize] |= 1;
            big_odd[(200 + i) as usize] = (0x81 + ((i & 15) << 1)) as u8;
        }
        for i in 0..(dyn_base.len() as u64 / 2) {
            dyn_base[(i * 2) as usize] = (0x41 + ((i & 15) << 1)) as u8;
        }
        let (big_c, dyn_c) = (deflate_level(&big_odd, 6), deflate_level(&dyn_base, 6));
        assert_eq!(((dyn_c[0] >> 1) & 3), 2);
        assert!(dyn_c.len() > 384);
        assert_eq!(((big_c[0] >> 1) & 3), 2);
        assert!(big_c.len() >= 4_000);
        for &span in [
            103u64, 104, 105, 165, 166, 327, 328, 329, 385, 1_055, 1_056, 1_057, 1_800, 4_096,
        ]
        .iter()
        {
            check_consumed_eq(
                &dyn_c,
                Options {
                    max_out: 4_096,
                    size_hint: span,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                },
                dyn_c.len() as u64,
                &dyn_base,
                &mut sc,
                &mut out,
            )?;
            check_consumed_eq(
                &big_c,
                Options {
                    max_out: 8_192,
                    size_hint: span,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                },
                big_c.len() as u64,
                &big_odd,
                &mut sc,
                &mut out,
            )?;
        }
        check_scratch_eq(
            Frame::Raw,
            &dyn_c,
            Options {
                max_out: 1_800,
                size_hint: 1_800,
                max_blocks: DEFAULT_MAX_BLOCKS,
            },
            &dyn_base,
            &mut sc,
            &mut out,
        )?;
        for &dist in [16u64, 32, 64].iter() {
            for &end_off in [63u64, 64, 65].iter() {
                let (mut sm, exp) = build_fixed_cinfo_stream(1_200 - end_off - 40, 40, dist, 0);
                let c_exp = sm.len() as u64;
                for _ in 0..4_100u64 {
                    sm.push(0);
                }
                for &cap_out in [1_200u64, 4_096].iter() {
                    check_consumed_eq(
                        &sm,
                        Options {
                            max_out: cap_out,
                            size_hint: 1_200,
                            max_blocks: DEFAULT_MAX_BLOCKS,
                        },
                        c_exp,
                        &exp,
                        &mut sc,
                        &mut out,
                    )?;
                }
            }
        }
        let bopts = Options {
            max_out: 4_096,
            size_hint: 4_096,
            max_blocks: DEFAULT_MAX_BLOCKS,
        };
        for &n in [4_096u64, 4_097, 5_151, 5_152, 8_192].iter() {
            let mut p = prng_bytes(0x13b0_0000 + n, n);
            fill_alpha_64(&mut p);
            let c = deflate_level(&p, 6);
            assert!(c.len() > 384);
            for &init_cap in [16_384u64, 3_000].iter() {
                if init_cap == 3_000 && n == 8_192 {
                    continue;
                }
                let mut bo: Vec<u8> = Vec::<u8>::with_capacity(init_cap as usize);
                bo.extend_from_slice(&[0xde, 0xad]);
                if n <= 4_096 {
                    assert_eq!(
                        inflate_with_scratch_into(&c, bopts, &mut sc, &mut bo)?,
                        4_096
                    );
                    assert_eq!(bo.len() as u64, 4_098);
                    assert!(&(&bo)[..2] == &[0xde, 0xad]);
                    assert!(&(&bo)[2..bo.len()] == &p);
                } else {
                    expect_err(
                        "bounded slack ool",
                        scratch_err(Frame::Raw, &c, bopts, &mut sc, &mut bo),
                        Error::OutputTooLarge,
                    );
                    assert!(&bo == &[0xde, 0xad]);
                }
            }
        }
        let mut p4k = prng_bytes(0x13b9_4096, 4_096);
        fill_alpha_64(&mut p4k);
        let c4k = deflate_level(&p4k, 6);
        check_consumed_eq(
            &with_trailing(&c4k, 64),
            bopts,
            c4k.len() as u64,
            &p4k,
            &mut sc,
            &mut out,
        )?;
        Ok(())
    });
}

#[test]
fn compact_tiny_inflate_preserves_the_384_byte_crossover_and_decodes_with_zero_allocations() {
    rt::testing::check(|| {
        assert_eq!(TINY_INFLATE_MAX, 384);
        let (mut sc, mut out, mut pfx, mut dyn_src) = (
            InflateScratch::new(),
            Vec::<u8>::with_capacity(1_024),
            Vec::<u8>::with_capacity(16),
            prng_bytes(0xfeed_face_cafe_0001, 1_600),
        );
        for &n in [380u64, 384, 385, 392, 512, 1_024, 1_025].iter() {
            let src = prng_bytes(0x55aa_0000 + n, n);
            for &lv in [1u8, 6].iter() {
                let r = deflate_level(&src, lv);
                assert_raw_rt(&r, &src)?;
                let mut z = wrap_zlib(&r, &src, 7);
                assert!(&inflate_zlib(&z, Options::default())? == &src);
                let at_181__ = z.len() - 1;
                z[at_181__] ^= 0x80;
                expect_err(
                    "tiny cross bad adler",
                    cleared_scratch_err(Frame::Zlib, &z, Options::default(), &mut sc, &mut out),
                    Error::ChecksumMismatch,
                );
            }
        }
        for i in 0..(dyn_src.len() as u64 / 2) {
            dyn_src[(i * 2) as usize] = (65 + (i % 13)) as u8;
        }
        let dyn_raw = deflate_level(&dyn_src, 6);
        assert_eq!(((dyn_raw[0] >> 1) & 3), 2);
        for cut in 0..(dyn_raw.len() as u64).min(128) {
            assert!(matches!(
                cleared_scratch_err(
                    Frame::Raw,
                    &(&dyn_raw)[..cut as usize],
                    Options {
                        max_out: 4_096,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0
                    },
                    &mut sc,
                    &mut out
                ),
                Some(Error::Truncated | Error::Malformed)
            ));
        }
        for back in 1..(dyn_raw.len() as u64).min(17u64) {
            assert!(matches!(
                cleared_scratch_err(
                    Frame::Raw,
                    &(&dyn_raw)[..(dyn_raw.len() as u64 - back) as usize],
                    Options {
                        max_out: 4_096,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0
                    },
                    &mut sc,
                    &mut out
                ),
                Some(Error::Truncated | Error::Malformed)
            ));
        }
        let tmpl: &[u8] = b"tree 4b825dc642cb6eb9a060e54bf8d69288fbee4904\nparent 02f1acc586a63b641a9afa5e8252375dc583535f\nauthor Alice <alice@example.org> 1766138400 -0800\ncommitter Alice <alice@example.org> 1766138400 -0800\n\ncompact inflate parity test payload with repeated words: tree parent author committer payload parity test\n";
        let p350: Vec<u8> = (0..350u64)
            .map(|i| {
                if i < tmpl.len() as u64 {
                    tmpl[i as usize]
                } else {
                    (65 + (i % 26)) as u8
                }
            })
            .collect::<Vec<_>>();
        let (raw_dyn, raw_fix, raw_sto) = (
            deflate_level(&p350, 6),
            fixed_lit_stream(&p350),
            deflate_level(&p350, 0),
        );
        let opts350 = Options {
            max_out: 350,
            size_hint: 350,
            max_blocks: DEFAULT_MAX_BLOCKS,
        };
        assert!(raw_dyn.len() < 350);
        assert_eq!(((raw_dyn[0] >> 1) & 3), 2);
        for &rv in [&raw_dyn[..], &raw_fix[..], &raw_sto[..]].iter() {
            let (mut cold, mut tiny_out, mut one_out) = (
                InflateScratch::new(),
                Vec::<u8>::with_capacity(1_024),
                Vec::<u8>::with_capacity(1_024),
            );
            let packed = with_trailing(rv, 16_384);
            assert!(
                budget_inflate_consumed_tiny(&packed, opts350, WINDOW, &mut cold, &mut tiny_out)?
                    == (InflatedInto {
                        written: p350.len() as u64,
                        consumed: rv.len() as u64
                    })
            );
            assert!(&tiny_out == &p350);
            assert!(
                budget_inflate_consumed_tiny_oneshot(&packed, opts350, WINDOW, &mut one_out)?
                    == (InflatedInto {
                        written: p350.len() as u64,
                        consumed: rv.len() as u64
                    })
            );
            assert!(&one_out == &p350);
            let mut z = wrap_zlib(rv, &p350, 7);
            assert!(&inflate_zlib(&z, Options::default())? == &p350);
            let at_186__ = z.len() - 1;
            z[at_186__] ^= 0x01;
            copy_into_u8(&mut pfx, &[0xde, 0xad]);
            expect_err(
                "tiny bad adler",
                scratch_err(Frame::Zlib, &z, Options::default(), &mut cold, &mut pfx),
                Error::ChecksumMismatch,
            );
            assert!(&pfx == &[0xde, 0xad]);
            expect_err(
                "tiny cap 349",
                consumed_scratch_err(
                    &packed,
                    Options {
                        max_out: 349,
                        size_hint: 349,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                    },
                    WINDOW,
                    &mut cold,
                    &mut pfx,
                ),
                Error::OutputTooLarge,
            );
            assert!(&pfx == &[0xde, 0xad]);
        }
        let (e_raw, o_raw, empty_b, one_b) = (
            deflate_level(b"", 6),
            deflate_level(b"Z", 6),
            &b""[..],
            &b"Z"[..],
        );
        for &(rv, opts, want) in [
            (
                &e_raw[..],
                Options {
                    max_out: 0,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0,
                },
                empty_b,
            ),
            (
                &o_raw[..],
                Options {
                    max_out: 1,
                    size_hint: 1,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                },
                one_b,
            ),
        ]
        .iter()
        {
            let (mut cold, mut tiny_out) = (InflateScratch::new(), Vec::<u8>::with_capacity(1_024));
            let packed = with_trailing(rv, 8_192);
            assert!(
                budget_inflate_consumed_tiny(&packed, opts, WINDOW, &mut cold, &mut tiny_out)?
                    == (InflatedInto {
                        written: want.len() as u64,
                        consumed: rv.len() as u64
                    })
            );
            assert!(&tiny_out == want);
        }
        let (mut ll, dl) = ([0u8; 258], [10, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
        for b in 1..15u64 {
            ll[(65 + b) as usize] = b as u8;
        }
        set_u8(&mut ll, &[(256, 15), (257, 15)]);
        let (mut mw, mut mwant) = (bits_new(), Vec::new());
        bits_push_full_dyn_hdr(&mut mw, 258, 11, BlockEnd::More);
        bits_push_dyn_lens(&mut mw, &ll);
        bits_push_dyn_lens(&mut mw, &dl);
        for b in 1..15u64 {
            let (c, l) = canon_code_of(&ll, 65 + b);
            bits_push(&mut mw, c, l);
            mwant.push((65 + b) as u8);
        }
        bits_push_seq(
            &mut mw,
            &[
                canon_code_of(&ll, 257),
                canon_code_of(&dl, 0),
                canon_code_of(&ll, 256),
                (0b010, 3),
            ],
        );
        push_repeat_bytes(&mut mwant, 1, 3);
        bits_push_fixed_lits(&mut mw, b"hi");
        bits_push_seq(&mut mw, &[(0, 7), (0b001, 3)]);
        mwant.extend_from_slice(b"hi!");
        let pad = (8 - (mw.nb & 7)) & 7;
        if pad > 0 {
            bits_push(&mut mw, 0, pad);
        }
        bits_push_seq(&mut mw, &[(1, 16), (0xfffe, 16), (33, 8)]);
        let mwb = bits_into_bytes(mw, 0);
        assert!(mwb.len() <= 256);
        check_scratch_eq(
            Frame::Raw,
            &mwb,
            Options::default(),
            &mwant,
            &mut sc,
            &mut out,
        )?;
        assert_raw_rt(&mwb, &mwant)?;
        for cut in 0..mwb.len() as u64 {
            assert!(matches!(
                raw_err(&(&mwb)[..cut as usize], mwant.len() as u64),
                Some(Error::Truncated | Error::Malformed)
            ));
        }
        let big40: Vec<u8> = (0..40_000u64).map(|i| (i % 13) as u8).collect::<Vec<_>>();
        let big_z = deflate_zlib_level(&big40, 6);
        assert!(big_z.len() <= 1_024);
        assert!(&inflate_zlib(&big_z, Options::default())? == &big40);
        check_scratch_eq(
            Frame::Zlib,
            &big_z,
            Options::default(),
            &big40,
            &mut sc,
            &mut out,
        )?;
        let (mut nw, mut rd) = (bits_fixed(0), bits_fixed(0));
        bits_push_fixed_lit(&mut nw, b'A');
        bits_push_fixed_match(&mut nw, 258, 1);
        bits_push_fixed_match(&mut nw, 3, 257);
        let nwb = bits_finish_fixed(nw, 0);
        out.clear();
        expect_err(
            "tiny max_window 256",
            consumed_scratch_err(&nwb, Options::default(), 256, &mut sc, &mut out),
            Error::Malformed,
        );
        assert_eq!(
            inflate_consumed_with_scratch_into(&nwb, Options::default(), 512, &mut sc, &mut out)?
                .written,
            262
        );
        bits_push_fixed_lit(&mut rd, b'A');
        bits_push_seq(
            &mut rd,
            &[
                (reverse_bits(1, 7) as u64, 7),
                (reverse_bits(30, 5) as u64, 5),
            ],
        );
        expect_err(
            "tiny dsym 30",
            raw_err(&bits_finish_fixed(rd, 0), 64),
            Error::Malformed,
        );
        Ok(())
    });
}

#[test]
fn inflatescratch_reuse_refreshes_cinfo_keeps_bounce_bounds_recovers_from_errors_and_allocates_zero()
 {
    rt::testing::check(|| {
        let (mut sc, mut out) = (InflateScratch::new(), Vec::<u8>::with_capacity(200_000));
        let (p_sm, mut p_big, fx_plain) = (
            prng_bytes(0x22, 300),
            prng_bytes(0x3333_4444, 20_000),
            prng_bytes(0x5555_6666, 4_200),
        );
        let p_med: Vec<u8> = (0..3_200u64)
            .map(|i| ((i * 13 + (i >> 5)) & 63) as u8)
            .collect::<Vec<_>>();
        let p_m9: Vec<u8> = (0..9_000u64)
            .map(|i| ((i * 29 + (i >> 3) + (i / 97)) & 127) as u8)
            .collect::<Vec<_>>();
        for i in 0..10_000u64 {
            p_big.push(((i * 7 + (i >> 4)) & 31) as u8);
        }
        let (c_sm, c_sm0, c_med, c_m9) = (
            deflate_level(&p_sm, 6),
            deflate_level(&p_sm, 0),
            deflate_level(&p_med, 6),
            deflate_level(&p_m9, 6),
        );
        let (c_big, mut z_big, c_hfix, empty_r) = (
            deflate_level(&p_big, 6),
            deflate_zlib_level(&p_big, 6),
            hex(HELLO_FIXED_HEX),
            deflate_level(b"", 6),
        );
        let (fx_raw, big_opts) = (
            fixed_lit_stream(&fx_plain),
            Options {
                max_out: 200_000,
                max_blocks: 1_000_000,
                size_hint: 200_000,
            },
        );
        let (empty_b, hello_b) = (&b""[..], &b"hello"[..]);
        assert!(fx_raw.len() >= 4_000);
        check_scratch_eq(Frame::Raw, &c_big, big_opts, &p_big, &mut sc, &mut out)?;
        check_scratch_eq(Frame::Raw, &fx_raw, big_opts, &fx_plain, &mut sc, &mut out)?;
        for _ in 0..2u64 {
            for &(cv, pv) in [
                (&empty_r[..], empty_b),
                (&c_sm[..], &p_sm[..]),
                (&c_med[..], &p_med[..]),
                (&c_m9[..], &p_m9[..]),
                (&c_big[..], &p_big[..]),
                (&c_sm0[..], &p_sm[..]),
                (&c_hfix[..], hello_b),
                (&fx_raw[..], &fx_plain[..]),
            ]
            .iter()
            {
                check_budget_inflate(Frame::Raw, cv, big_opts, pv, &mut sc, &mut out)?;
            }
            check_budget_inflate(Frame::Zlib, &z_big, big_opts, &p_big, &mut sc, &mut out)?;
        }
        sc.reset();
        check_budget_inflate(Frame::Raw, &fx_raw, big_opts, &fx_plain, &mut sc, &mut out)?;
        check_scratch_eq(
            Frame::Zlib,
            &wrap_zlib(&c_sm, &p_sm, 4),
            Options {
                max_out: 300,
                max_blocks: DEFAULT_MAX_BLOCKS,
                size_hint: 0,
            },
            &p_sm,
            &mut sc,
            &mut out,
        )?;
        copy_into_u8(&mut out, &[0xaa, 0xbb]);
        assert!(
            inflate_consumed_with_scratch_into(
                &with_trailing(&c_med, 3),
                Options::default(),
                WINDOW,
                &mut sc,
                &mut out
            )? == (InflatedInto {
                written: p_med.len() as u64,
                consumed: c_med.len() as u64
            })
        );
        assert!(&(&out)[..2] == &[0xaa, 0xbb]);
        assert!(&(&out)[2..out.len()] == &p_med);
        let pfx3: [u8; 3] = [0xde, 0xad, 0xbe];
        copy_into_u8(&mut out, &pfx3);
        let (b_cor, b_mal, b_fd) = (
            &[0x05, 0xff, 0xff, 0x00, 0x11, 0x22],
            &[0x07, 0x00],
            hex(FDICT_ZLIB_HEX),
        );
        for (lbl, fr, d, op, want) in [
            (
                Str::lit("corrupt"),
                Frame::Raw,
                &b_cor[..],
                Options {
                    max_out: 1_024,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0,
                },
                Error::Malformed,
            ),
            (
                Str::lit("mal"),
                Frame::Raw,
                &b_mal[..],
                Options::default(),
                Error::Malformed,
            ),
            (
                Str::lit("trunc"),
                Frame::Raw,
                &(&c_big)[..16],
                Options::default(),
                Error::Truncated,
            ),
            (
                Str::lit("ool"),
                Frame::Raw,
                &c_big[..],
                Options {
                    max_out: 32,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0,
                },
                Error::OutputTooLarge,
            ),
            (
                Str::lit("blk"),
                Frame::Raw,
                &c_big[..],
                Options {
                    max_blocks: 0,
                    max_out: DEFAULT_MAX_OUT,
                    size_hint: 0,
                },
                Error::BlockLimit,
            ),
            (
                Str::lit("dict"),
                Frame::Zlib,
                &b_fd[..],
                Options::default(),
                Error::UnsupportedDictionary,
            ),
        ]
        .iter()
        {
            expect_err(lbl, scratch_err(*fr, d, *op, &mut sc, &mut out), *want);
        }
        let at_195__ = z_big.len() - 1;
        z_big[at_195__] ^= 0x01;
        expect_err(
            "sc ck",
            scratch_err(Frame::Zlib, &z_big, Options::default(), &mut sc, &mut out),
            Error::ChecksumMismatch,
        );
        let at_196__ = z_big.len() - 1;
        z_big[at_196__] ^= 0x01;
        assert!(&out == &pfx3);
        assert_eq!(
            inflate_zlib_with_scratch_into(&z_big, Options::default(), &mut sc, &mut out)?,
            p_big.len() as u64
        );
        assert!(&(&out)[..pfx3.len()] == &pfx3);
        assert!(&(&out)[pfx3.len()..out.len()] == &p_big);
        let (fbig, fp) = build_fixed_cinfo_stream(2_000, 6, 1_500, 2_500);
        let (fok, fpo) = build_fixed_cinfo_stream(2_000, 6, 500, 2_500);
        let f6k = Options {
            max_out: 6_000,
            size_hint: 6_000,
            max_blocks: DEFAULT_MAX_BLOCKS,
        };
        assert!(fbig.len() >= 4_000);
        assert!(fok.len() >= 4_000);
        check_scratch_eq(
            Frame::Zlib,
            &wrap_zlib(&fbig, &fp, 7),
            f6k,
            &fp,
            &mut sc,
            &mut out,
        )?;
        expect_err(
            "cinfo 7->2 invalidate",
            cleared_scratch_err(
                Frame::Zlib,
                &wrap_zlib(&fbig, &fp, 2),
                f6k,
                &mut sc,
                &mut out,
            ),
            Error::Malformed,
        );
        check_scratch_eq(
            Frame::Zlib,
            &wrap_zlib(&fok, &fpo, 2),
            f6k,
            &fpo,
            &mut sc,
            &mut out,
        )?;
        let p8k: Vec<u8> = (0..8_192u64)
            .map(|i| ((i * 31 + (i / 17)) & 127) as u8)
            .collect::<Vec<_>>();
        let (zdyn8, zfix, zsto, mut zout): (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) = (
            deflate_zlib(&p8k),
            hex(HELLO_ZLIB_FIXED_HEX),
            hex(HELLO_ZLIB_STORED_HEX),
            Vec::new(),
        );
        assert_eq!(
            inflate_zlib_into(&zdyn8, Options::default(), &mut zout)?,
            p8k.len() as u64
        );
        for _ in 0..3u64 {
            for &(zv, pv) in [
                (&zdyn8[..], &p8k[..]),
                (&zfix[..], hello_b),
                (&zsto[..], hello_b),
            ]
            .iter()
            {
                zout.clear();
                assert_eq!(
                    budget_inflate_zlib_into(zv, Options::default(), &mut zout)?,
                    pv.len() as u64
                );
                assert!(&zout == pv);
            }
        }
        let raw_a = hex("730400");
        let (zlib_a, def_opts, mut sc_a, mut warm_a) = (
            wrap_zlib(&raw_a, b"A", 7),
            Options::default(),
            InflateScratch::new(),
            Vec::<u8>::with_capacity(64),
        );
        assert_eq!(
            inflate_with_scratch_into(&raw_a, def_opts, &mut sc_a, &mut warm_a)?,
            1
        );
        for &cap in [5_164u64, 4_097].iter() {
            let (mut o1, mut o2, mut o3, mut o4) = (
                Vec::<u8>::with_capacity(cap as usize),
                Vec::<u8>::with_capacity(cap as usize),
                Vec::<u8>::with_capacity(cap as usize),
                Vec::<u8>::with_capacity(cap as usize),
            );
            for _ in 0..2u64 {
                assert_eq!(
                    budget_inflate_scratch_raw(&raw_a, def_opts, &mut sc_a, &mut o1)?,
                    1
                );
                assert_eq!(budget_inflate_into(&raw_a, def_opts, &mut o2)?, 1);
                assert_eq!(
                    budget_inflate_scratch_zlib(&zlib_a, def_opts, &mut sc_a, &mut o3)?,
                    1
                );
                assert_eq!(budget_inflate_zlib_into(&zlib_a, def_opts, &mut o4)?, 1);
            }
            assert!(&o1 == b"AA");
            assert!(&o2 == b"AA");
            assert!(&o3 == b"AA");
            assert!(&o4 == b"AA");
        }
        let mut w38 = bits_fixed(0);
        bits_push_fixed_lit(&mut w38, 65);
        for _ in 0..22u64 {
            bits_push_fixed_match(&mut w38, 258, 1);
        }
        let (c38, want38x2, mut o38s, mut o38i) = (
            bits_finish_fixed(w38, 0),
            vec_u8_filled(11_354, 65),
            Vec::<u8>::with_capacity(14_000),
            Vec::<u8>::with_capacity(14_000),
        );
        assert_eq!(c38.len() as u64, 38);
        assert!(&inflate_raw(&c38, 8_192)? == &(&want38x2)[..5_677]);
        for _ in 0..2u64 {
            assert_eq!(
                budget_inflate_scratch_raw(&c38, def_opts, &mut sc_a, &mut o38s)?,
                5_677
            );
            assert_eq!(budget_inflate_into(&c38, def_opts, &mut o38i)?, 5_677);
        }
        assert!(&o38s == &want38x2);
        assert!(&o38i == &want38x2);
        for &full_cap in [0u64, 4_096, 5_164].iter() {
            let pfx_x = vec_u8_filled(full_cap, 0x58);
            let (mut f1, mut f2, mut f3, mut f4) = (
                vec_u8_filled(full_cap, 0x58),
                vec_u8_filled(full_cap, 0x58),
                vec_u8_filled(full_cap, 0x58),
                vec_u8_filled(full_cap, 0x58),
            );
            assert_eq!(
                inflate_with_scratch_into(&raw_a, def_opts, &mut sc_a, &mut f1)?,
                1
            );
            assert_eq!(inflate_into(&raw_a, def_opts, &mut f2)?, 1);
            assert_eq!(
                inflate_zlib_with_scratch_into(&zlib_a, def_opts, &mut sc_a, &mut f3)?,
                1
            );
            assert_eq!(inflate_zlib_into(&zlib_a, def_opts, &mut f4)?, 1);
            for &fv in [&f1[..], &f2[..], &f3[..], &f4[..]].iter() {
                assert_eq!(fv.len() as u64, full_cap + 1);
                assert!(&fv[..full_cap as usize] == &pfx_x);
                assert_eq!(fv[full_cap as usize], 65);
            }
        }
        let (mut small_out, b600, mut hinted_out) = (
            Vec::<u8>::with_capacity(400),
            vec_u8_filled(600, 66),
            Vec::<u8>::with_capacity(64),
        );
        assert_eq!(
            inflate_with_scratch_into(
                &deflate_level(&b600, 6),
                def_opts,
                &mut sc_a,
                &mut small_out
            )?,
            b600.len() as u64
        );
        assert!(&small_out == &b600);
        assert_eq!(
            budget_inflate_scratch_raw(
                &raw_a,
                Options {
                    max_out: 64,
                    max_blocks: 4,
                    size_hint: 16
                },
                &mut sc_a,
                &mut hinted_out
            )?,
            1
        );
        assert!(&hinted_out == b"A");
        assert!(&inflate_into_exact(&zlib_a, 1, 4)? == b"A");
        let (ps3, mut pd3) = (
            prng_bytes(0x13d1_3768, 3_768),
            prng_bytes(0x13d2_3768, 3_768),
        );
        fill_alpha_64(&mut pd3);
        let (cs3, cd3) = (deflate_level(&ps3, 0), deflate_level(&pd3, 6));
        assert!(cs3.len() > 384);
        assert_eq!(((cs3[0] >> 1) & 3), 0);
        assert!(cd3.len() > 384);
        assert_eq!(((cd3[0] >> 1) & 3), 2);
        let (mut sc_t, mut sc_b, mut warm4) = (
            InflateScratch::new(),
            InflateScratch::new(),
            Vec::<u8>::with_capacity(4_096),
        );
        let (ex3, cl3, ob4) = (
            Options {
                max_out: 3_768,
                size_hint: 3_768,
                max_blocks: DEFAULT_MAX_BLOCKS,
            },
            Options {
                max_out: 3_768,
                size_hint: 10_000,
                max_blocks: DEFAULT_MAX_BLOCKS,
            },
            Options {
                max_out: 4_096,
                size_hint: 4_096,
                max_blocks: DEFAULT_MAX_BLOCKS,
            },
        );
        check_scratch_eq(Frame::Raw, &cs3, ex3, &ps3, &mut sc_t, &mut warm4)?;
        check_scratch_eq(Frame::Raw, &cd3, ex3, &pd3, &mut sc_t, &mut warm4)?;
        for &(cv, pv, op) in [
            (&cs3[..], &ps3[..], ex3),
            (&cd3[..], &pd3[..], ex3),
            (&cs3[..], &ps3[..], cl3),
            (&cd3[..], &pd3[..], cl3),
        ]
        .iter()
        {
            let mut to: Vec<u8> = Vec::<u8>::with_capacity(4_096);
            assert_eq!(
                budget_inflate_scratch_raw(cv, op, &mut sc_t, &mut to)?,
                3_768
            );
            assert!(&to == pv);
        }
        let mut p4k = prng_bytes(0x2026_14b0, 4_096);
        fill_alpha_64(&mut p4k);
        let (c4k, mut z4k) = (deflate_level(&p4k, 6), deflate_zlib_level(&p4k, 6));
        assert!(c4k.len() > 400);
        assert_eq!(((c4k[0] >> 1) & 3), 2);
        check_scratch_eq(Frame::Raw, &c4k, ob4, &p4k, &mut sc_b, &mut warm4)?;
        for &n in [1_055u64, 1_056, 1_057, 4_095, 4_096, 4_097].iter() {
            let mut p = prng_bytes(0x2026_14c0 + n, n);
            fill_alpha_64(&mut p);
            let (op, mut or, mut oz) = (
                Options {
                    max_out: n,
                    size_hint: n,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                },
                Vec::<u8>::with_capacity((n + 2) as usize),
                Vec::<u8>::with_capacity(n as usize),
            );
            or.extend_from_slice(&[0xaa, 0xbb]);
            assert_eq!(
                budget_inflate_scratch_raw(&deflate_level(&p, 6), op, &mut sc_b, &mut or)?,
                n
            );
            assert_eq!(or.len() as u64, n + 2);
            assert!(&(&or)[..2] == &[0xaa, 0xbb]);
            assert!(&(&or)[2..or.len()] == &p);
            assert_eq!(
                budget_inflate_scratch_zlib(&deflate_zlib_level(&p, 6), op, &mut sc_b, &mut oz)?,
                n
            );
            assert!(&oz == &p);
        }
        let (mut p_sh, p_st4) = (prng_bytes(0x2026_14d0, 800), prng_bytes(0x2026_14d1, 4_096));
        fill_alpha_64(&mut p_sh);
        let (c_sh, c_st4, mut o_sh, mut o_st4, mut oe, mut o_after) = (
            deflate_level(&p_sh, 6),
            deflate_level(&p_st4, 0),
            Vec::<u8>::with_capacity(800),
            Vec::<u8>::with_capacity(4_096),
            Vec::<u8>::with_capacity(4_100),
            Vec::<u8>::with_capacity(4_096),
        );
        assert!(c_sh.len() > 384);
        assert_eq!(((c_sh[0] >> 1) & 3), 2);
        assert_eq!(
            budget_inflate_scratch_raw(&c_sh, ob4, &mut sc_b, &mut o_sh)?,
            800
        );
        assert_eq!(o_sh.len() as u64, 800);
        assert!(&o_sh == &p_sh);
        assert_eq!(((c_st4[0] >> 1) & 3), 0);
        assert_eq!(
            budget_inflate_scratch_raw(&c_st4, ob4, &mut sc_b, &mut o_st4)?,
            4_096
        );
        assert_eq!(o_st4.len() as u64, 4_096);
        assert!(&o_st4 == &p_st4);
        for &over_n in [4_097u64, 5_151, 5_152].iter() {
            let mut po = prng_bytes(0x2026_14e0 + over_n, over_n);
            fill_alpha_64(&mut po);
            copy_into_u8(&mut oe, &[0x11]);
            expect_err(
                "bounce ool",
                scratch_err(Frame::Raw, &deflate_level(&po, 6), ob4, &mut sc_b, &mut oe),
                Error::OutputTooLarge,
            );
            assert_eq!(oe.len() as u64, 1);
            assert_eq!(oe[0], 0x11);
        }
        copy_into_u8(&mut oe, &[0x22]);
        expect_err(
            "bounce trunc",
            scratch_err(Frame::Raw, &(&c4k)[..385], ob4, &mut sc_b, &mut oe),
            Error::Truncated,
        );
        assert_eq!(oe.len() as u64, 1);
        assert_eq!(oe[0], 0x22);
        let at_208__ = z4k.len() - 1;
        z4k[at_208__] ^= 0xff;
        copy_into_u8(&mut oe, &[0x33]);
        expect_err(
            "bounce ck",
            scratch_err(Frame::Zlib, &z4k, ob4, &mut sc_b, &mut oe),
            Error::ChecksumMismatch,
        );
        assert_eq!(oe.len() as u64, 1);
        assert_eq!(oe[0], 0x33);
        assert_eq!(
            budget_inflate_scratch_raw(&c4k, ob4, &mut sc_b, &mut o_after)?,
            4_096
        );
        assert!(&o_after == &p4k);
        Ok(())
    });
}

#[test]
fn decode_fast_enforces_direct_call_guards_and_huffman_table_doubling_boundaries() {
    rt::testing::check(|| {
        let lit_steps: [Step; 544] = [make_step(0x41, 64, 63, 1, 0); 544];
        let (z16, zt) = ([0u8; 16], [0u8; 544]);
        assert!(run_fast_body(&z16, &zt, &build_fixed_steps_9(), 68, 104) == (0, 56, 68));
        assert!(run_fast_body(&z16, &zt, &[zero_step(); 544], 68, 104) == (0, 56, 68));
        for &bad_t in [57u8, 127].iter() {
            let (rc, cnt, u) = run_fast_body(&z16, &[bad_t; 544], &lit_steps, 68, 104);
            assert_eq!(rc, 0);
            assert!(cnt <= 63);
            assert_eq!(u, 68);
        }
        let (rc1, c1, u1) = run_fast_body(&[0u8; 8], &[40u8; 544], &lit_steps, 64, 256);
        let (mut t56, mut td, mut sd) = ([1u8; 544], [128u8; 544], [make_step(0, 3, 0, 0, 0); 544]);
        t56[0] = 56;
        set_u8(&mut td, &[(0, 129), (512, 100)]);
        sd[512] = make_step(0, 1, 0, 0, 0);
        let (rc2, c2, u2) = run_fast_body(&[0, 0, 0, 0, 0, 0, 0, 1], &t56, &lit_steps, 64, 256);
        let (rc3, c3, u3) = run_fast_body(&z16, &td, &sd, 64, 256);
        td[512] = 5;
        sd[512] = zero_step();
        assert_eq!(rc1, 0);
        assert!(c1 <= 63);
        assert_eq!(u1, 66);
        assert_eq!(rc2, 0);
        assert!(c2 <= 63);
        assert!(u2 >= 65);
        assert_eq!(rc3, 0);
        assert!(c3 <= 63);
        assert_eq!(u3, 64);
        assert_eq!(run_fast_body(&z16, &td, &sd, 64, 256).0, 2);
        let (inp, short_in) = ([0u8; 32], [0u8; 7]);
        let (mut tot5120, stp5120, mut dst) = (
            vec_u8_filled(5_120, 128),
            vec![make_step(0x41, 64, 63, 1, 0); 5_120],
            vec_u8_filled(2_048, 0x5c),
        );
        tot5120[0] = 8;
        let (tv, sv) = (&tot5120[..], &stp5120[..]);
        for &sp in FAST_SPECS.iter() {
            let (mut b, mut u) = (
                Bits {
                    at: 0,
                    buffer: 0x1000,
                    count: 56,
                },
                sp.min_used,
            );
            let rc = {
                let dm = &mut dst[..sp.ok_dlen as usize];
                call_decode_fast(
                    sp.kind,
                    &inp,
                    &mut b,
                    &tv[..sp.min_tbl as usize],
                    &sv[..sp.min_tbl as usize],
                    &mut u,
                    dm,
                )
            };
            assert_eq!(rc, 0);
            assert_eq!(u, sp.min_used + 1);
            assert_eq!(dst[sp.min_used as usize], 0x41);
            assert_eq!(b.at, 1);
            assert_eq!(b.buffer, 0x10);
            assert_eq!(b.count, 56);
            dst[sp.min_used as usize] = 0x5c;
            for &(cnt, tn, sn, u0, dl) in [
                (56u64, sp.min_tbl - 1, sp.min_tbl, sp.min_used, sp.ok_dlen),
                (56, sp.min_tbl, sp.min_tbl - 1, sp.min_used, sp.ok_dlen),
                (56, sp.min_tbl, sp.min_tbl, sp.min_used - 1, sp.ok_dlen),
                (56, sp.min_tbl, sp.min_tbl, sp.min_used, sp.min_dlen - 1),
                (64, sp.min_tbl, sp.min_tbl, sp.min_used, sp.ok_dlen),
            ]
            .iter()
            {
                assert_fast_guard(
                    sp.kind,
                    &inp,
                    cnt,
                    &tv[..tn as usize],
                    &sv[..sn as usize],
                    u0,
                    dl,
                    &mut dst,
                    0x5c,
                );
            }
            assert_fast_guard(
                sp.kind,
                &short_in,
                56,
                &tv[..sp.min_tbl as usize],
                &sv[..sp.min_tbl as usize],
                sp.min_used,
                sp.ok_dlen,
                &mut dst,
                0x5c,
            );
        }
        for &idx in [0u64, 256, 512, 768].iter() {
            tot5120[idx as usize] = 8;
        }
        let (mut b_ok, mut u_ok) = (
            Bits {
                at: 0,
                buffer: 0x0100,
                count: 56,
            },
            130u64,
        );
        {
            let dm = &mut dst[..2_048];
            assert_eq!(
                decode_fast_10(
                    &inp,
                    &mut b_ok,
                    &(&tot5120)[..1_280],
                    &sv[..1_280],
                    &mut u_ok,
                    dm
                ),
                0
            );
        }
        assert_eq!(u_ok, 131);
        assert_eq!(dst[130], 0x41);
        assert_eq!(dst[2_047], 0x5c);
        let (sent_t, sent_s) = (0xa5, make_step(0x1234, 0x5678, 7, 3, 2));
        let (mut tot_buf, mut stp_buf) = (vec_u8_filled(4_097, sent_t), vec![sent_s; 4_097]);
        call_fill_num(
            5,
            &[0u16; 29],
            &DIST_EXTRA,
            &mut tot_buf,
            1_024,
            &mut stp_buf,
            1_024,
        );
        call_fill_num(
            5,
            &DIST_BASE,
            &[0u8; 29],
            &mut tot_buf,
            1_024,
            &mut stp_buf,
            1_024,
        );
        for &(b, tn, sn) in [
            (11u64, 1_024u64, 1_024u64),
            (10, 1_023, 1_024),
            (10, 1_024, 1_023),
        ]
        .iter()
        {
            call_fill_num(
                b,
                &DIST_BASE,
                &DIST_EXTRA,
                &mut tot_buf,
                tn,
                &mut stp_buf,
                sn,
            );
        }
        assert_eq!(tot_buf[0], sent_t);
        assert_eq!(tot_buf[1_023], sent_t);
        assert_eq!(tot_buf[1_024], sent_t);
        assert_eq!(stp_buf[0].low, 0x1234);
        assert_eq!(stp_buf[1_023].base, 0x5678);
        let (rev30, rev31) = (reverse_bits(30, 5) as u64, reverse_bits(31, 5) as u64);
        for bits in 0..11u64 {
            let n = 1u64 << bits;
            tot_buf[n as usize] = sent_t;
            stp_buf[n as usize] = sent_s;
            call_fill_num(
                bits,
                &DIST_BASE,
                &DIST_EXTRA,
                &mut tot_buf,
                n,
                &mut stp_buf,
                n,
            );
            assert_eq!(tot_buf[n as usize], sent_t);
            assert_eq!(stp_buf[n as usize].low, 0x1234);
            if bits < 5 {
                for k in 0..n {
                    assert_eq!(tot_buf[k as usize], NUMBER_TAG as u8);
                }
            } else {
                for k in 0..n {
                    assert_eq!(tot_buf[k as usize], tot_buf[(k & 31) as usize]);
                    assert_eq!(stp_buf[k as usize].base, stp_buf[(k & 31) as usize].base);
                    assert_eq!(stp_buf[k as usize].low, stp_buf[(k & 31) as usize].low);
                    assert_eq!(
                        stp_buf[k as usize].before,
                        stp_buf[(k & 31) as usize].before
                    );
                    assert_eq!(stp_buf[k as usize].count, stp_buf[(k & 31) as usize].count);
                    assert_eq!(stp_buf[k as usize].run, stp_buf[(k & 31) as usize].run);
                }
                assert_eq!(tot_buf[rev30 as usize], NUMBER_TAG as u8);
                assert_eq!(tot_buf[rev31 as usize], NUMBER_TAG as u8);
                assert_eq!(tot_buf[0], 5);
                assert_eq!(stp_buf[0].base, 1);
                assert_eq!(tot_buf[(n - 32) as usize], 5);
                assert_eq!(stp_buf[(n - 32) as usize].base, 1);
                if bits >= 6 {
                    assert_eq!(tot_buf[(n - 32 + rev30) as usize], NUMBER_TAG as u8);
                    assert_eq!(tot_buf[(n - 32 + rev31) as usize], NUMBER_TAG as u8);
                }
            }
        }
        tot_buf[0] = sent_t;
        tot_buf[4_095] = sent_t;
        stp_buf[0] = sent_s;
        stp_buf[4_095] = sent_s;
        for &(b, tn, sn) in [
            (13u64, 4_096u64, 4_096u64),
            (12, 4_095, 4_096),
            (12, 4_096, 4_095),
        ]
        .iter()
        {
            call_fill_main(b, &mut tot_buf, tn, &mut stp_buf, sn);
        }
        assert_eq!(tot_buf[0], sent_t);
        assert_eq!(tot_buf[4_095], sent_t);
        assert_eq!(stp_buf[0].low, 0x1234);
        assert_eq!(stp_buf[4_095].base, 0x5678);
        for bits in 0..13u64 {
            let n = 1u64 << bits;
            tot_buf[n as usize] = sent_t;
            stp_buf[n as usize] = sent_s;
            call_fill_main(bits, &mut tot_buf, n, &mut stp_buf, n);
            assert_eq!(tot_buf[n as usize], sent_t);
            assert_eq!(stp_buf[n as usize].low, 0x1234);
            if bits < 7 {
                for k in 0..n {
                    assert_eq!(tot_buf[k as usize], NUMBER_TAG as u8);
                }
            } else {
                for k in 0..(n >> 7) {
                    assert_eq!(tot_buf[(k << 7) as usize], NUMBER_TAG as u8);
                }
                if bits == 12 {
                    let slot = reverse_bits(1, 7) as u64 | ((reverse_bits(3, 5) as u64) << 7);
                    assert_eq!(tot_buf[slot as usize], 12);
                    assert_eq!(stp_buf[slot as usize].run, 3);
                    assert_eq!(stp_buf[slot as usize].base, 4);
                }
            }
        }
        Ok(())
    });
}

#[test]
fn exhaustive_raw_prefix_cuts_and_single_byte_flips_respect_max_out() {
    rt::testing::check(|| {
        let source: Vec<u8> = (0..5_000u64)
            .map(|i| (97 + (i * 7) % 13) as u8)
            .collect::<Vec<_>>();
        let mut packed = deflate(&source);
        assert_raw_rt(&packed, &source)?;
        for cut in 0..packed.len() as u64 {
            assert!(matches!(
                raw_err(&(&packed)[..cut as usize], 5_000),
                Some(_)
            ));
        }
        for at in 0..packed.len() as u64 {
            packed[at as usize] ^= 0x5a;
            if let Ok(bytes) = raw_outcome(&packed, 5_000) {
                assert!(bytes.len() <= 5_000);
            }
            packed[at as usize] ^= 0x5a;
        }
        Ok(())
    });
}

#[test]
fn raw_and_zlib_inflate_reject_prefix_cuts_and_respect_caps_under_byte_flips() {
    fn run(seed: u64) -> TestResult {
        let (mut tape, mut sc, mut out) = (
            Tape::fresh(seed),
            InflateScratch::new(),
            Vec::<u8>::with_capacity(2_048),
        );
        for _ in 0..80u64 {
            let (plain, lv) = (make_tape_payload(&mut tape, 1_024), tape.pick(10) as u8);
            let (mut raw, mut z) = (deflate_level(&plain, lv), deflate_zlib_level(&plain, lv));
            let (cut, at, mask) = (
                tape.pick(raw.len() as u64),
                tape.pick(raw.len() as u64),
                (1 + tape.pick(255)) as u8,
            );
            assert!(matches!(
                raw_err(&(&raw)[..cut as usize], plain.len() as u64),
                Some(_)
            ));
            raw[at as usize] ^= mask;
            if let Ok(got) = raw_outcome(&raw, plain.len() as u64) {
                assert!(got.len() <= plain.len());
            }
            let (zcut, zat, zmask) = (
                tape.pick(z.len() as u64),
                tape.pick(z.len() as u64),
                (1 + tape.pick(255)) as u8,
            );
            assert!(matches!(
                inflate_opts_err(
                    Frame::Zlib,
                    &(&z)[..zcut as usize],
                    Options {
                        max_out: plain.len() as u64,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0
                    }
                ),
                Some(_)
            ));
            z[zat as usize] ^= zmask;
            let _ = cleared_scratch_err(
                Frame::Zlib,
                &z,
                Options {
                    max_out: plain.len() as u64,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0,
                },
                &mut sc,
                &mut out,
            );
            assert!(out.len() <= plain.len());
            z[zat as usize] ^= zmask;
            check_scratch_eq(
                Frame::Zlib,
                &z,
                Options {
                    max_out: plain.len() as u64,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0,
                },
                &plain,
                &mut sc,
                &mut out,
            )?;
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn fixed_block_window_and_overlapping_match_model_matches_replay() {
    fn run(seed: u64) -> TestResult {
        let (mut tape, mut sc, mut out, edge_d) = (
            Tape::fresh(seed),
            InflateScratch::new(),
            Vec::<u8>::with_capacity(4_096),
            [1, 2, 3, 7, 8, 15, 16, 31, 32, 33],
        );
        for _ in 0..100u64 {
            let (mut w, mut want, ops, mut max_d) = (
                bits_fixed(0),
                Vec::<u8>::with_capacity(1_024),
                1 + tape.pick(24),
                0u64,
            );
            for _ in 0..ops {
                if !want.is_empty() && tape.bool() {
                    let cap = (want.len() as u64).min(WINDOW);
                    let (dist, mlen) = (
                        if tape.bool() {
                            edge_d[tape.pick(edge_d.len() as u64) as usize].min(cap)
                        } else {
                            1 + tape.pick(cap)
                        },
                        3 + tape.pick(256),
                    );
                    bits_push_fixed_match(&mut w, mlen, dist);
                    push_repeat_bytes(&mut want, dist, mlen);
                    if dist > max_d {
                        max_d = dist;
                    }
                } else {
                    let b = tape.pick(256) as u8;
                    bits_push_fixed_lit(&mut w, b);
                    want.push(b);
                }
            }
            let raw = bits_finish_fixed(w, 0);
            check_scratch_eq(
                Frame::Raw,
                &raw,
                Options {
                    max_out: want.len() as u64,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0,
                },
                &want,
                &mut sc,
                &mut out,
            )?;
            expect_err(
                "model cap -1",
                cleared_scratch_err(
                    Frame::Raw,
                    &raw,
                    Options {
                        max_out: want.len() as u64 - 1,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0,
                    },
                    &mut sc,
                    &mut out,
                ),
                Error::OutputTooLarge,
            );
            if max_d > 1 {
                out.clear();
                expect_err(
                    "model window -1",
                    consumed_scratch_err(
                        &raw,
                        Options {
                            max_out: want.len() as u64,
                            max_blocks: DEFAULT_MAX_BLOCKS,
                            size_hint: 0,
                        },
                        max_d - 1,
                        &mut sc,
                        &mut out,
                    ),
                    Error::Malformed,
                );
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn deflate_picks_expected_block_types_clamps_levels_splits_multi_block_output_and_appends() {
    rt::testing::check(|| {
        let mut prose: Vec<u8> = Vec::new();
        for _ in 0..40u64 {
            prose.extend_from_slice(b"compression is a shared codec, stored only when it wins\n");
        }
        assert!((deflate(&prose).len() as u64) < prose.len() as u64 / 2);
        let (mut rnd40, mut x) = (Vec::<u8>::with_capacity(40_000), 0x2545_f491u64);
        for _ in 0..40_000u64 {
            x = (x * 1_103_515_245 + 12_345) & 0x7fff_ffff;
            rnd40.push((x >> 19) as u8);
        }
        let inc = deflate(&rnd40);
        let rep200: Vec<u8> = (0..200_000u64)
            .map(|i| (97 + (i % 7)) as u8)
            .collect::<Vec<_>>();
        let bin70: Vec<u8> = (0..70_000u64)
            .map(|i| ((i * 2_654_435_761) >> 13) as u8)
            .collect::<Vec<_>>();
        let (fox, empty_b) = (&b"the quick brown fox jumps over the lazy dog. the quick brown fox jumps over the lazy dog."[..], &b""[..]);
        assert!(inc.len() < 40_104);
        assert!(&inflate(&inc, Options::default())? == &rnd40);
        for &src in [fox, &rep200[..], &bin70[..], empty_b].iter() {
            assert!(&inflate(&deflate(src), Options::default())? == src);
            assert!(&inflate_zlib(&deflate_zlib(src), Options::default())? == src);
        }
        let (mut p_sd, mut sd_out, mut lx): (Vec<u8>, Vec<u8>, u64) = (
            Vec::<u8>::with_capacity(40_000),
            vec![0xaa, 0xbb],
            0x1234_5678,
        );
        for &period in [1u64, 2, 3, 4, 7, 8, 15, 16, 17, 24, 31, 32].iter() {
            for i in 0..400u64 {
                p_sd.push((period * 17 + (i % period)) as u8);
            }
        }
        for _ in 0..34_000u64 {
            lx = lx.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            p_sd.push((lx >> 56) as u8);
        }
        deflate_into(&p_sd, &mut sd_out);
        assert_eq!(sd_out[0], 0xaa);
        assert_eq!(sd_out[1], 0xbb);
        assert_raw_rt(&(&sd_out)[2..sd_out.len()], &p_sd)?;
        let (t1, t2, t3, t4) = (&b"a"[..], &b"ab"[..], &b"abc"[..], &b"abcd"[..]);
        for &lv in [0u8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 255].iter() {
            let re = deflate_level(empty_b, lv);
            if lv == 0 {
                assert!(&re == &[0x01, 0x00, 0x00, 0xff, 0xff]);
            } else {
                assert!(&re == &[0x03, 0x00]);
            }
            let ze = deflate_zlib_level(empty_b, lv);
            assert_eq!(ze.len() as u64, re.len() as u64 + 6);
            assert_eq!(ze[0], 0x78);
            assert_eq!(((ze[0] as u64 * 256 + ze[1] as u64) % 31), 0);
            assert!(&(&ze)[ze.len() - 4..ze.len()] == &[0, 0, 0, 1]);
            assert_eq!(inflate_raw(&re, 0)?.len() as u64, 0);
            assert_eq!(
                inflate_zlib(
                    &ze,
                    Options {
                        max_out: 0,
                        max_blocks: DEFAULT_MAX_BLOCKS,
                        size_hint: 0
                    }
                )?
                .len() as u64,
                0
            );
            for &s in [t1, t2, t3, t4].iter() {
                assert_raw_rt(&deflate_level(s, lv), s)?;
                let z = deflate_zlib_level(s, lv);
                let l = z.len() as u64;
                assert_eq!(
                    (((z[(l - 4) as usize] as u32) << 24)
                        | ((z[(l - 3) as usize] as u32) << 16)
                        | ((z[(l - 2) as usize] as u32) << 8)
                        | z[(l - 1) as usize] as u32),
                    adler32(s)
                );
                assert!(
                    &inflate_zlib(
                        &z,
                        Options {
                            max_out: s.len() as u64,
                            max_blocks: DEFAULT_MAX_BLOCKS,
                            size_hint: 0
                        }
                    )? == s
                );
            }
        }
        for &n in [65_535u64, 65_536, 131_072, 140_000].iter() {
            let zeros = vec_u8_filled(n, 0);
            let z0 = deflate_level(&zeros, 0);
            assert_eq!(z0.len() as u64, n + stored_block_count(n) * 5);
            assert_raw_rt(&z0, &zeros)?;
            for &lv in [1u8, 3, 4, 6, 9].iter() {
                deflate_check_max(&zeros, lv, Some((n - 1) / 200))?;
            }
            let rnd = prng_bytes(0x9e37_79b9_7f4a_7c15 ^ n, n);
            for &lv in [0u8, 1, 3, 6, 9].iter() {
                deflate_check_max(&rnd, lv, Some(n + (n / 32_768 + 2) * 5))?;
            }
        }
        for &p in [1u64, 2, 3, 7, 61, 258, 32_768, 32_769].iter() {
            let buf: Vec<u8> = (0..(if p < 1_024 { 40_000 } else { p + 4_096 }))
                .map(|i| (((i % p).wrapping_mul(131) ^ ((i % p) >> 7) ^ 0x5a) & 0xff) as u8)
                .collect::<Vec<_>>();
            for &lv in [0u8, 1, 3, 4, 6, 9].iter() {
                assert_raw_rt(&deflate_level(&buf, lv), &buf)?;
            }
        }
        let (mut mix, line, pat) = (
            Vec::<u8>::with_capacity(110_000),
            *b"the quick brown fox jumps over the lazy dog! ",
            prng_bytes(0x7777_8888_9999_aaaa, 259),
        );
        for i in 0..24_576u64 {
            mix.push(line[(i % line.len() as u64) as usize]);
        }
        for i in 0..24_576u64 {
            mix.push(((i * 3 + (i >> 6)) & 7) as u8);
        }
        mix.extend_from_slice(&prng_bytes(0x1357_9bdf_2468_ace0, 24_576));
        for i in 0..24_576u64 {
            mix.push(if (i % 17) == 0 { 0x00 } else { 0xf7 });
        }
        for &mlen in [257u64, 258, 259].iter() {
            for _ in 0..3u64 {
                mix.extend_from_slice(&(&pat)[..mlen as usize]);
            }
        }
        for &lv in [1u8, 3, 4, 6, 9].iter() {
            assert_raw_rt(&deflate_level(&mix, lv), &mix)?;
        }
        assert!(&deflate_level(&mix, 255) == &deflate_level(&mix, 9));
        assert!(&deflate(&mix) == &deflate_level(&mix, 6));
        for &n in [5u64, 4_096, 32_784, 40_000].iter() {
            deflate_check_max(&vec_u8_filled(n, 0xf7), 6, None)?;
        }
        let app: Vec<u8> = (0..12_000u64)
            .map(|i| ((i * 19 + (i >> 4)) & 63) as u8)
            .collect::<Vec<_>>();
        for &lv in [0u8, 1, 3, 4, 6, 9, 255].iter() {
            let (mut rb, mut zb): (Vec<u8>, Vec<u8>) = (vec![0xde, 0xad, 0xbe], vec![0x01, 0x02]);
            deflate_level_into(&app, lv, &mut rb);
            let (rr, zw, zr) = (
                deflate_level(&app, lv),
                deflate_zlib_level_into(&app, lv, &mut zb),
                deflate_zlib_level(&app, lv),
            );
            assert!(&(&rb)[..3] == &[0xde, 0xad, 0xbe]);
            assert!(&(&rb)[3..rb.len()] == &rr);
            assert_eq!(zw, zr.len() as u64);
            assert!(&(&zb)[..2] == &[0x01, 0x02]);
            assert!(&(&zb)[2..zb.len()] == &zr);
        }
        for &dist in [
            1u64, 2, 3, 4, 7, 8, 9, 15, 16, 17, 31, 32, 33, 258, 1_024, 32_767, 32_768,
        ]
        .iter()
        {
            let mut src = prng_bytes(0x1020_3040_5060_7080 ^ dist, dist);
            push_repeat_bytes(&mut src, dist, 781);
            assert_raw_rt(&deflate(&src), &src)?;
        }
        let mut mb = vec_u8_filled(33_000, 0);
        mb.extend_from_slice(&prng_bytes(0xdead_beef_cafe_babe, 34_000));
        for i in 0..43_000u64 {
            mb.push((65 + ((i * 7 + (i / 13) * 3) % 26)) as u8);
        }
        assert!(&inflate_into_exact(&deflate_zlib(&mb), mb.len() as u64, 32)? == &mb);
        Ok(())
    });
}

#[test]
fn deflate_preserves_the_32_kib_window_boundary_across_u16_stale_link_wraparound() {
    rt::testing::check(|| {
        let (needle, filler, mut at_32k, mut at_32k1) = (
            prng_bytes(0x1111_2222_3333_4444, 200),
            prng_bytes(0x5555_6666_7777_8888, 40_000),
            Vec::<u8>::with_capacity(33_000),
            Vec::<u8>::with_capacity(33_000),
        );
        for &part in [&needle[..], &(&filler)[..32_568], &needle[..]].iter() {
            at_32k.extend_from_slice(part);
        }
        for &part in [&needle[..], &(&filler)[..32_569], &needle[..]].iter() {
            at_32k1.extend_from_slice(part);
        }
        for &lv in [1u8, 3, 4, 6, 9].iter() {
            let (p0, p1) = (deflate_level(&at_32k, lv), deflate_level(&at_32k1, lv));
            assert_raw_rt(&p0, &at_32k)?;
            assert_raw_rt(&p1, &at_32k1)?;
            if lv >= 6 {
                assert!(p0.len() as u64 + 100 < p1.len() as u64);
            }
        }
        let mut wrap = prng_bytes(0xdead_beef_cafe_babe, 140_000);
        for &off in [0u64, 65_536, 131_072].iter() {
            for k in 0..8u64 {
                wrap[(off + k) as usize] = (k + 1) as u8;
            }
            wrap[(off + 8) as usize] = (off >> 16) as u8;
        }
        for &lv in [1u8, 3, 4, 6, 9].iter() {
            assert_raw_rt(&deflate_level(&wrap, lv), &wrap)?;
        }
        for &d in [13u64, 4_096].iter() {
            let (base_n, n) = (65_536 + d, 67_584 + d);
            let mut buf = prng_bytes(0x71c3_9a05_1122_3344 ^ d, n);
            for k in 0..32u64 {
                let b = ((k.wrapping_mul(29) ^ 0xa7) & 0xff) as u8;
                buf[k as usize] = b;
                buf[(d + k) as usize] = b;
                buf[(65_536 + k) as usize] = b;
                buf[(base_n + k) as usize] = b;
            }
            for &lv in [0u8, 1, 2, 3, 6, 9].iter() {
                assert_raw_exact(&deflate_level(&buf, lv), &buf)?;
                assert!(
                    &inflate_zlib(
                        &deflate_zlib_level(&buf, lv),
                        Options {
                            max_out: n,
                            max_blocks: DEFAULT_MAX_BLOCKS,
                            size_hint: 0
                        }
                    )? == &buf
                );
            }
            let mut rbuf = prng_bytes(0x4433_2211_5566_7788 ^ d, n);
            for i in 0..32_768u64 {
                rbuf[i as usize] = 0;
            }
            for k in 0..32u64 {
                rbuf[(65_536 + k) as usize] = rbuf[(32_768 + k) as usize];
                rbuf[(base_n + k) as usize] = 0;
            }
            for &lv in [1u8, 6, 9].iter() {
                assert_raw_exact(&deflate_level(&rbuf, lv), &rbuf)?;
            }
        }
        Ok(())
    });
}

#[test]
fn deflate_into_stays_within_tier_budgets_and_matches_links_layout_and_stored_block_count() {
    rt::testing::check(|| {
        let mut warm: Vec<u8> = Vec::<u8>::with_capacity(16);
        for h in TINY_SAMPLES_HEX.iter().copied() {
            let sample = hex(h);
            warm.clear();
            budget_deflate_into(&sample, &mut warm);
            assert_eq!(warm.len() as u64, sample.len() as u64 + 2);
            assert!(&inflate(&warm, Options::default())? == &sample);
        }
        for &n in [
            4u64, 5, 16, 64, 255, 256, 257, 271, 512, 1_023, 1_024, 1_025, 4_095, 4_096, 4_097,
            8_192,
        ]
        .iter()
        {
            let rep = vec_u8_filled(n, 0x61);
            let mix: Vec<u8> = (0..n)
                .map(|i| ((i * 73 + (i >> 3) * 19) & 0xff) as u8)
                .collect::<Vec<_>>();
            let cr = deflate(&rep);
            if n >= 32 {
                assert!((cr.len() as u64) < n);
            }
            assert_raw_rt(&cr, &rep)?;
            assert_raw_rt(&deflate(&mix), &mix)?;
        }
        let (mut warm2k, mut warm70) = (
            Vec::<u8>::with_capacity(2_048),
            Vec::<u8>::with_capacity(70_000),
        );
        for &n in [4u64, 64, 256, 257, 1_024].iter() {
            let rep: Vec<u8> = (0..n)
                .map(|i| (32 + ((i * 5 + (i >> 4)) % 19)) as u8)
                .collect::<Vec<_>>();
            check_deflate_budget(&rep, None, &mut warm2k, TierKind::Small)?;
            check_deflate_budget(
                &prng_bytes(0x517c_c1b7_2722_0a95 ^ n, n),
                Some(n + 5),
                &mut warm2k,
                TierKind::Small,
            )?;
        }
        for &t in LINKS_TIERS.iter() {
            let (bits, heads, places) = links_layout(t.n);
            assert_eq!(bits, t.bits);
            assert_eq!(heads, t.heads);
            assert_eq!(places, t.places);
            assert_eq!((1u64 << bits as u64), heads);
            assert_eq!((places & (places - 1)), 0);
            assert!(places <= 65_536);
        }
        let (lm, tot) = links_meta_new(1_000_000, 0);
        assert_eq!(lm.head_off, 0);
        assert_eq!(lm.earlier_off, 131_072);
        assert_eq!(tot, 200_704);
        assert_eq!(tot * 2, 401_408);
        for &n in [
            1_024u64, 1_025, 4_096, 4_097, 8_192, 8_193, 16_384, 16_385, 32_768, 32_769, 65_536,
        ]
        .iter()
        {
            let rep: Vec<u8> = (0..n)
                .map(|i| (48 + ((i * 3 + (i >> 5)) % 17)) as u8)
                .collect::<Vec<_>>();
            let rnd = prng_bytes(0x9e37_79b9_7f4a_7c15 ^ n, n);
            let ts = n - 64;
            let mut mix: Vec<u8> = (0..ts)
                .map(|i| {
                    if (i & 255) < 48 {
                        (97 + (i % 11)) as u8
                    } else {
                        rnd[i as usize]
                    }
                })
                .collect::<Vec<_>>();
            for i in 0..32u64 {
                mix.push(mix[i as usize]);
            }
            for i in 0..32u64 {
                mix.push(mix[(ts / 2 + i) as usize]);
            }
            check_deflate_budget(&rep, Some(n - 1), &mut warm70, TierKind::Heap)?;
            check_deflate_budget(
                &rnd,
                Some(n + ((n + BLOCK - 1) / BLOCK) * 5),
                &mut warm70,
                TierKind::Heap,
            )?;
            check_deflate_budget(&mix, None, &mut warm70, TierKind::Heap)?;
        }
        for &(n, want) in STORED_COUNTS.iter() {
            assert_eq!(stored_block_count(n), want);
        }
        let mut sc = CompressScratch::new();
        for &(n, raw_cap) in [(65_535u64, 65_540u64), (65_536, 65_546), (131_070, 131_080)].iter() {
            let src = vec_u8_filled(n, 0x5a);
            let (owned, mut ro, mut zo) = (
                deflate_level(&src, 0),
                Vec::<u8>::with_capacity(raw_cap as usize),
                Vec::<u8>::with_capacity((raw_cap + 6) as usize),
            );
            assert_eq!(owned.len() as u64, raw_cap);
            assert_eq!(owned.capacity() as u64, raw_cap);
            assert_eq!(ro.capacity() as u64, raw_cap);
            assert_eq!(zo.capacity() as u64, raw_cap + 6);
            assert_eq!(
                budget_deflate_scratch_raw(&src, 0, &mut sc, &mut ro),
                raw_cap
            );
            assert_eq!(ro.capacity() as u64, raw_cap);
            assert_eq!(
                budget_deflate_scratch_zlib(&src, 0, &mut sc, &mut zo),
                raw_cap + 6
            );
            assert_eq!(zo.capacity() as u64, raw_cap + 6);
        }
        Ok(())
    });
}

#[test]
fn compressscratch_reuse_allocates_zero_isolates_heads_and_matches_standalone_parity() {
    rt::testing::check(|| {
        let (mut sc, mut out, mut want) = (
            CompressScratch::new(),
            Vec::<u8>::with_capacity(80_000),
            Vec::<u8>::with_capacity(80_000),
        );
        let (sm, mid, mut big) = (
            prng_bytes(0x1001, 512),
            prng_bytes(0x2002, 4_096),
            prng_bytes(0x3003, 65_536),
        );
        for i in 0..big.len() as u64 {
            if (i & 31) < 20 {
                big[i as usize] = ((i & 7) + 65) as u8;
            }
        }
        for lv in 0..10u8 {
            out.clear();
            let _ = deflate_level_with_scratch_into(&big, lv, &mut sc, &mut out);
        }
        for lv in 0..10u8 {
            for &src in [&sm[..], &mid[..], &big[..]].iter() {
                out.clear();
                assert_eq!(
                    budget_deflate_scratch_raw(src, lv, &mut sc, &mut out),
                    out.len() as u64
                );
                assert_raw_exact(&out, src)?;
            }
        }
        out.clear();
        assert_eq!(
            budget_deflate_scratch_default(&mid, &mut sc, &mut out),
            out.len() as u64
        );
        assert!(&out == &deflate(&mid));
        out.clear();
        assert_eq!(
            budget_deflate_scratch_zlib(&big, 6, &mut sc, &mut out),
            out.len() as u64
        );
        assert!(
            &inflate_zlib(
                &out,
                Options {
                    max_out: big.len() as u64,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                }
            )? == &big
        );
        sc.reset();
        out.clear();
        assert_eq!(
            budget_deflate_scratch_raw(&mid, 6, &mut sc, &mut out),
            out.len() as u64
        );
        assert!(&out == &deflate_level(&mid, 6));
        let (a, b_f7, b_z, b_d, mut e) = (
            prng_bytes(0xaaaa_1111, 4_096),
            vec_u8_filled(4_096, 0xf7),
            vec_u8_filled(4_096, 0),
            prng_bytes(0xdddd_4444, 65_536),
            prng_bytes(0xeeee_5555, 80_000),
        );
        for i in 65_536..65_600u64 {
            e[i as usize] = e[(i - 65_536) as usize];
        }
        for &lv in [1u8, 9, 2, 8, 3, 7, 4, 6, 5, 0, 1].iter() {
            if lv == 6 || lv == 9 {
                assert_level_parity(&a, lv, &mut sc, &mut out, &mut want)?;
            } else {
                check_scratch_raw_rt(&a, lv, &mut sc, &mut out)?;
            }
            for &src in [&b_f7[..], &b_z[..], &b_d[..], &e[..]].iter() {
                check_scratch_raw_rt(src, lv, &mut sc, &mut out)?;
            }
        }
        let (mut pref, mut zpref): (Vec<u8>, Vec<u8>) = (vec![0x11, 0x22, 0x33], vec![0x99]);
        assert_eq!(
            deflate_with_scratch_into(&a, &mut sc, &mut pref) + 3,
            pref.len() as u64
        );
        assert!(&(&pref)[..3] == &[0x11, 0x22, 0x33]);
        assert_raw_exact(&(&pref)[3..pref.len()], &a)?;
        assert_eq!(
            deflate_zlib_level_with_scratch_into(&a, 1, &mut sc, &mut zpref) + 1,
            zpref.len() as u64
        );
        assert_eq!(zpref[0], 0x99);
        assert!(
            &inflate_zlib(
                &(&zpref)[1..zpref.len()],
                Options {
                    max_out: a.len() as u64,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                    size_hint: 0
                }
            )? == &a
        );
        let p1: Vec<u8> = (0..4_096u64)
            .map(|i| ((i & 31) ^ 0x33) as u8)
            .collect::<Vec<_>>();
        let p2: Vec<u8> = (0..4_096u64)
            .map(|i| ((i & 31) ^ 0x33 ^ (if i >= 2_048 { 0x0f } else { 0 })) as u8)
            .collect::<Vec<_>>();
        let p16 = prng_bytes(0x0303_0303, 16_384);
        let _ = deflate_level_with_scratch_into(&p1, 9, &mut sc, &mut out);
        for _ in 0..2u64 {
            for &(src, lv) in [(&p2[..], 9u8), (&p16[..], 1), (&p1[..], 6), (&p2[..], 1)].iter() {
                assert_level_parity(src, lv, &mut sc, &mut out, &mut want)?;
            }
        }
        for &sz in [4_096u64, 2_048].iter() {
            out.clear();
            let _ = deflate_level_with_scratch_into(&(&p1)[..sz as usize], 6, &mut sc, &mut out);
            assert_eq!(sc.sc.copy_dirty_lo, PLAN_HERE);
            assert_eq!(sc.sc.copy_dirty_hi, PLAN_HERE + sz);
        }
        for i in 0..PLAN_HERE {
            assert_eq!(sc.sc.copy_u8[i as usize], 0xf7);
        }
        for i in (PLAN_HERE + 2_048)..PLAN_WINDOW {
            assert_eq!(sc.sc.copy_u8[i as usize], 0xf7);
        }
        let mut master = prng_bytes(0x55aa_33cc_0f0f_f0f0, 66_000);
        for i in 0..master.len() as u64 {
            if i >= 200 && i < 216 {
                master[i as usize] = 0x5a;
            } else if i >= 216 && i < 248 {
                master[i as usize] = (0x30 + (i & 3)) as u8;
            } else if i >= 248 && i < 280 {
                master[i as usize] = 0xa5;
            } else if i >= 4_060 && i < 4_120 {
                master[i as usize] = master[(i - 2_048) as usize];
            } else if i >= 32_750 && i < 32_800 {
                master[i as usize] = master[(i - 16_384) as usize];
            } else if i >= 65_200 && i < 65_458 {
                master[i as usize] = 0x42;
            } else if i >= 65_500 && i < 65_600 {
                master[i as usize] = master[(i - 32_768) as usize];
            } else if (i % 17) < 8 {
                master[i as usize] = ((i & 7) + 65) as u8;
            }
        }
        for n in 0..=4_096u64 {
            if n <= 64 {
                for &lv in [1u8, 3, 4, 6, 9].iter() {
                    assert_level_parity(
                        &(&master)[..n as usize],
                        lv,
                        &mut sc,
                        &mut out,
                        &mut want,
                    )?;
                }
            } else {
                check_scratch_raw_rt(&(&master)[..n as usize], 1, &mut sc, &mut out)?;
            }
        }
        for &n in [
            255u64, 256, 257, 258, 259, 260, 1_023, 1_024, 1_025, 2_047, 2_048, 2_049, 4_087,
            4_088, 4_095, 4_096, 4_097, 8_192, 16_383, 16_384, 16_385, 32_767, 32_768, 32_769,
            65_535, 65_536, 65_537,
        ]
        .iter()
        {
            for lv in 1..10u8 {
                assert_level_parity(&(&master)[..n as usize], lv, &mut sc, &mut out, &mut want)?;
            }
        }
        for &n in [
            0u64, 1, 3, 4, 255, 256, 257, 1_023, 1_024, 1_025, 2_047, 2_048, 2_049, 4_087, 4_088,
            4_095, 4_096, 8_192, 16_384, 32_768, 65_535, 65_536,
        ]
        .iter()
        {
            let src_v = prng_bytes(0x8877_6655 ^ n, n);
            out.clear();
            assert_eq!(
                deflate_with_scratch_into(&src_v, &mut sc, &mut out),
                out.len() as u64
            );
            assert_raw_exact(&out, &src_v)?;
            assert!(&out == &deflate_level(&src_v, 6));
        }
        let mut short_master = prng_bytes(0x9988_7766_5544_3322, 33_024);
        for i in 1_000..1_300u64 {
            short_master[i as usize] = short_master[(i - 128) as usize];
        }
        for i in 32_700..short_master.len() as u64 {
            short_master[i as usize] = short_master[(i - 258) as usize];
        }
        for &n in [
            32_765u64, 32_766, 32_767, 33_006, 33_007, 33_008, 33_009, 33_022, 33_023, 33_024,
        ]
        .iter()
        {
            for &lv in [1u8, 3, 4, 5, 6, 8, 9].iter() {
                assert_level_parity(
                    &(&short_master)[..n as usize],
                    lv,
                    &mut sc,
                    &mut out,
                    &mut want,
                )?;
            }
        }
        let (s48, s96, z40, ff40) = (
            prng_bytes(0x369c_258b, 48_000),
            prng_bytes(0x48c0_159d, 96_000),
            vec_u8_filled(40_000, 0),
            vec_u8_filled(40_000, 0xff),
        );
        let rle50: Vec<u8> = (0..50_000u64)
            .map(|k| if (k / 16) % 2 == 0 { 0x11 } else { 0xee })
            .collect::<Vec<_>>();
        let empty_b: &[u8] = b"";
        for &lv in [1u8, 2, 3, 6, 9].iter() {
            for &src in [&s48[..], &s96[..], &z40[..], &ff40[..], &rle50[..], empty_b].iter() {
                assert_level_parity(src, lv, &mut sc, &mut out, &mut want)?;
            }
        }
        let (p4, p40) = (
            prng_bytes(0x1111_2222_3333_4444, 4_096),
            prng_bytes(0x9999_aaaa_bbbb_cccc, 40_000),
        );
        for &lv in [1u8, 2].iter() {
            let mut sc2 = CompressScratch::new();
            for &src in [&p40[..], &p4[..], &p16[..]].iter() {
                assert_level_parity(src, lv, &mut sc2, &mut out, &mut want)?;
            }
            assert_zlib_parity(&p4, lv, &mut sc2, &mut out, &mut want)?;
            sc2.reset();
            assert_level_parity(&p16, lv, &mut sc2, &mut out, &mut want)?;
        }
        for &lv in [9u8, 8, 7, 6, 5, 4, 3, 2, 1, 6, 3, 9].iter() {
            assert_level_parity(&(&p40)[..36_000], lv, &mut sc, &mut out, &mut want)?;
        }
        Ok(())
    });
}

#[test]
fn l3_two_stretch_avoids_lookahead_regressions_enforces_slab_guards_and_shrinks_without_allocating()
{
    rt::testing::check(|| {
        let (mut sc, mut rs, mut ru, mut zs, mut zu) = (
            CompressScratch::new(),
            Vec::<u8>::with_capacity(128_000),
            Vec::<u8>::with_capacity(128_000),
            Vec::<u8>::with_capacity(40_000),
            Vec::<u8>::with_capacity(40_000),
        );
        let (ce_pfx, mut buf, data) = (
            hex("c900c92445cdcb"),
            vec_u8_filled(32_769, 0),
            prng_bytes(0x7711_2233_4455_6677, 256),
        );
        for k in 0..ce_pfx.len() as u64 {
            buf[k as usize] = ce_pfx[k as usize];
        }
        for &n in [16_385u64, buf.len() as u64].iter() {
            for lv in 1..10u8 {
                assert_both_parity(
                    &(&buf)[..n as usize],
                    lv,
                    &mut sc,
                    &mut rs,
                    &mut ru,
                    &mut zs,
                    &mut zu,
                )?;
            }
        }
        for idx in 1..65u64 {
            for k in 0..16u64 {
                buf[k as usize] = 0;
            }
            let pfx = prng_bytes(0x5eed_c900_0001 + idx * 0x9e37_79b9, 3 + (idx % 10));
            for k in 0..pfx.len() as u64 {
                buf[k as usize] = pfx[k as usize];
            }
            for lv in 1..10u8 {
                assert_both_parity(
                    &(&buf)[..(16_385 + idx) as usize],
                    lv,
                    &mut sc,
                    &mut rs,
                    &mut ru,
                    &mut zs,
                    &mut zu,
                )?;
            }
        }
        let (key4, key7, key3, key5) = (
            hash_factor(4),
            hash_factor(7),
            hash_factor(3),
            hash_factor(5),
        );
        let mut slab: Vec<u32> = vec![0; 131_073];
        for (phex, check_n) in L3_MORE2_HEX.iter() {
            let p = hex(phex);
            for &n in [16_385u64, 32_769].iter() {
                for k in 0..16u64 {
                    buf[k as usize] = if k < p.len() as u64 { p[k as usize] } else { 0 };
                }
                for k in 0..65_864u64 {
                    slab[k as usize] = 0;
                }
                let (ae, oe) = call_two_stretch(
                    &(&buf)[..n as usize],
                    0,
                    1_024,
                    key4,
                    key7,
                    &mut slab,
                    131_072,
                    65_856,
                );
                assert!(ae >= 1_024);
                assert!(oe - 65_856 >= 6);
                for k in 0..*check_n {
                    assert_eq!(slab[(65_856 + k) as usize], p[k as usize] as u32);
                }
                for &lv in [1u8, 3, 6, 9].iter() {
                    assert_both_parity(
                        &(&buf)[..n as usize],
                        lv,
                        &mut sc,
                        &mut rs,
                        &mut ru,
                        &mut zs,
                        &mut zu,
                    )?;
                }
            }
        }
        let (mut noisy, mut ni) = (prng_bytes(0x9a8b_7c6d_5e4f_3021, 131_072), 0u64);
        while ni + 3 < noisy.len() as u64 {
            let tag = ((ni / 7) & 3) as u8;
            noisy[ni as usize] = 0x41 + tag;
            noisy[(ni + 1) as usize] = 0x5a - tag;
            noisy[(ni + 2) as usize] = 0x30 + tag;
            ni += 7;
        }
        let c1 = deflate_level(&noisy, 1);
        assert_level_parity(&noisy, 3, &mut sc, &mut rs, &mut ru)?;
        assert!(rs.len() < c1.len());
        let dv = &data[..];
        let (tc, lc, canary): (u32, u32, u32) = (0x5a5a_a5a5, 0xa5a5_5a5a, 0x5c5c_c5c5);
        let (mut tab, mut lng, mut ref_t, mut ref_l) = (
            vec![tc; 32_769],
            vec![lc; 32_769],
            vec![tc; 32_768],
            vec![lc; 32_768],
        );
        let short7: &[u8] = &[0u8; 7];
        for &(tn, ln, src, fr, at) in [
            (32_767u64, 32_768u64, dv, 0u64, 64u64),
            (32_768, 32_767, dv, 0, 64),
            (32_768, 32_768, short7, 0, 1),
            (32_768, 32_768, dv, 32, 32),
            (32_768, 32_768, dv, 64, 32),
            (32_768, 32_768, dv, 0, 249),
        ]
        .iter()
        {
            call_rehash_32k(src, fr, at, key3, key5, &mut tab, tn, &mut lng, ln);
        }
        for k in 0..tab.len() as u64 {
            assert_eq!(tab[k as usize], tc);
            assert_eq!(lng[k as usize], lc);
        }
        call_rehash_32k(dv, 13, 248, key3, key5, &mut tab, 32_768, &mut lng, 32_768);
        {
            let rt = &mut ref_t[..];
            let rl = &mut ref_l[..];
            for fi in 13..248u64 {
                let _ = two_note(rt, 32_767, key3, dv, fi);
                let _ = two_note(rl, 32_767, key5, dv, fi);
            }
        }
        let mut mutated: u64 = 0;
        for k in 0..ref_t.len() as u64 {
            assert_eq!(tab[k as usize], ref_t[k as usize]);
            assert_eq!(lng[k as usize], ref_l[k as usize]);
            if tab[k as usize] != tc {
                mutated += 1;
            }
        }
        assert!(mutated > 100);
        assert_eq!(tab[32_768], tc);
        assert_eq!(lng[32_768], lc);
        slab.fill(canary);
        let (big2k, b32, b16, big64) = (
            prng_bytes(0x2026_15a2, 2_048),
            &[1u8; 32][..],
            &[7u8; 16][..],
            prng_bytes(0x2026_15c1, 65_536),
        );
        let big2k_v = &big2k[..];
        for &(sn, src, st, off) in [
            (131_071u64, dv, 16u64, 65_856u64),
            (131_072, b32, 1, 65_856),
            (131_072, big2k_v, 2_016, 65_856),
            (131_072, big2k_v, 16, 65_855),
            (131_072, big2k_v, 16, 130_041),
            (131_072, big2k_v, 1_025, 65_856),
        ]
        .iter()
        {
            assert!(call_two_stretch(src, 0, st, key4, key7, &mut slab, sn, off) == (0, off));
        }
        for &(sn, src, fr, at) in [
            (131_072u64, short7, 0u64, 1u64),
            (131_072, dv, 32, 32),
            (131_072, dv, 0, 249),
            (65_535, dv, 0, 32),
        ]
        .iter()
        {
            call_rehash_slab_32k(src, fr, at, key4, key7, &mut slab, sn);
        }
        assert_eq!(slab[0], canary);
        assert_eq!(slab[65_536], canary);
        assert_eq!(slab[131_072], canary);
        ref_t.fill(canary);
        ref_l.fill(canary);
        call_rehash_slab_32k(dv, 13, 248, key4, key7, &mut slab, 131_072);
        {
            let tn = ref_t.len() as u64;
            let ln = ref_l.len() as u64;
            call_rehash_32k(dv, 13, 248, key4, key7, &mut ref_t, tn, &mut ref_l, ln)
        };
        for k in 0..ref_t.len() as u64 {
            assert_eq!(slab[k as usize], ref_t[k as usize]);
            assert_eq!(slab[(32_768 + k) as usize], ref_l[k as usize]);
        }
        assert_eq!(slab[65_536], canary);
        assert_eq!(slab[131_072], canary);
        for &n in [16_384u64, 16_385, 16_417, 16_418, 62_464, 65_536, 98_304].iter() {
            let mut b = prng_bytes(0x2026_15b0 + n, n);
            for i in 128..(n - 8) {
                if (i & 63) == 0 {
                    for k in 0..3u64 {
                        b[(i + k) as usize] = b[(i - 64 + k) as usize];
                    }
                }
                if n >= 98_304 && i >= 40_000 && i < 80_000 {
                    b[i as usize] = b[(i - 19) as usize];
                }
            }
            assert_level_parity(&b, 3, &mut sc, &mut rs, &mut ru)?;
        }
        for &(src, st, sz, off) in [
            (dv, 16u64, 0u64, 320u64),
            (dv, 16, 300, 1_024),
            (b16, 1, 256, 832),
            (dv, 16, 256, 831),
        ]
        .iter()
        {
            assert!(
                call_two_stretch_tail(src, 0, st, key4, key7, sz, &mut slab, 16_384, off) == (0, 0)
            );
        }
        let (mut shrink_sc, mut shrink_out) =
            (CompressScratch::new(), Vec::<u8>::with_capacity(80_000));
        let _ = deflate_level_with_scratch_into(&big64, 3, &mut shrink_sc, &mut shrink_out);
        for &n in [1_025u64, 2_049, 4_096, 8_192, 16_384].iter() {
            shrink_out.clear();
            assert_eq!(
                budget_deflate_scratch_raw(
                    &(&big64)[..n as usize],
                    3,
                    &mut shrink_sc,
                    &mut shrink_out
                ),
                shrink_out.len() as u64
            );
            assert!(&shrink_out == &deflate_level(&(&big64)[..n as usize], 3));
            assert_raw_exact(&shrink_out, &(&big64)[..n as usize])?;
        }
        Ok(())
    });
}

#[test]
fn extend_match_variants_match_exact_15_bit_l1_window_run_lengths() {
    rt::testing::check(|| {
        assert_eq!((*DEFLATE_EXTEND_CONST_PROBE), 0);
        assert_eq!(const_deflate_probe(), 0);
        let data: Vec<u8> = (0..320u64)
            .map(|i| {
                (if (i % 7) < 4 {
                    65 + (i % 23)
                } else {
                    97 + ((i * 13) % 26)
                }) as u8
            })
            .collect::<Vec<_>>();
        let dv = &data[..];
        for &a in [0u64, 1, 7, 8, 15, 32, 63, 255, 263, 300, 319, 320].iter() {
            for &b in [0u64, 3, 8, 16, 64, 256, 264, 301, 312, 320].iter() {
                for &st in [0u64, 1, 7, 8, 16, 250, 300].iter() {
                    for &ml in [0u64, 1, 7, 8, 9, 16, 63, 258, 320, 400].iter() {
                        let want = if ml > dv.len() as u64 - a || ml > dv.len() as u64 - b {
                            st
                        } else {
                            let mut l = st;
                            while l < ml && dv[(a + l) as usize] == dv[(b + l) as usize] {
                                l += 1;
                            }
                            l
                        };
                        assert_eq!(extend_match(dv, a, b, st, ml), want);
                    }
                }
            }
        }
        let (umax, b16, b20) = (u64::MAX, [0x33; 16], [0x44; 20]);
        assert_eq!(extend_match(dv, 10, 10, 0, 258), 258);
        assert_eq!(extend_match(dv, 60, 60, 7, 261), 7);
        assert_eq!(extend_match_16(b"", 0, 0), 16);
        assert_eq!(extend_match_16(b"", umax, 0), 16);
        assert_eq!(extend_match_16(&b20, 4, 0), 16);
        assert_eq!(extend_match_16(&b20, 0, 4), 16);
        for &(p, f) in [(0u64, 0u64), (16, 0), (0, 16), (umax, 0), (0, umax)].iter() {
            assert_eq!(extend_match_16(&b16, p, f), 16);
        }
        let mut fast: Vec<u8> = (0..274u64)
            .map(|i| (((i & 15) * 29 + 7) & 255) as u8)
            .collect::<Vec<_>>();
        for &end_n in [274u64, 273].iter() {
            let cap = end_n - 16;
            assert_eq!(extend_match_16(&(&fast)[..end_n as usize], 16, 0), cap);
            for k in 16..cap {
                fast[(16 + k) as usize] ^= 0x81;
                assert_eq!(extend_match_16(&(&fast)[..end_n as usize], 16, 0), k);
                fast[(16 + k) as usize] ^= 0x81;
            }
        }
        let mut rle = vec_u8_filled(259, 0xa5);
        assert_eq!(extend_match_16(&rle, 1, 0), 258);
        for &k in [16u64, 47, 48, 208, 225, 226, 239, 240, 257].iter() {
            rle[(1 + k) as usize] ^= 0xff;
            assert_eq!(extend_match_16(&rle, 1, 0), k);
            rle[(1 + k) as usize] ^= 0xff;
        }
        let (mut rev, mut short40, hi96, mut buf40) = (
            vec_u8_filled(300, 0x71),
            vec_u8_filled(40, 0x19),
            prng_bytes(0x9e37_79b9_7f4a_7c15, 96_000),
            prng_bytes(0x55aa_1122_3344_5566, 40_000),
        );
        assert_eq!(extend_match_16(&rev, 0, 42), 258);
        assert_eq!(extend_match_16(&(&rev)[..299], 0, 42), 257);
        assert_eq!(extend_match_16(&short40, 10, 0), 30);
        rev[282] ^= 0x04;
        short40[39] ^= 0x02;
        assert_eq!(extend_match_16(&rev, 0, 42), 240);
        assert_eq!(extend_match_16(&short40, 10, 0), 29);
        for &(si, sz) in [
            (0u64, 32_767u64),
            (1, 32_768),
            (2, 32_769),
            (3, 32_800),
            (4, 32_801),
            (5, 32_802),
            (6, 65_536),
            (7, 140_000),
        ]
        .iter()
        {
            let mut src = prng_bytes(0x1200_0000_0000_0001 + si * 9_973, sz);
            if sz >= 32_800 {
                for k in 0..280u64 {
                    src[(1_000 + k) as usize] = ((k * 29 + 7) & 255) as u8;
                }
                for k in 0..(sz - 32_767).min(280u64) {
                    src[(32_767 + k) as usize] = src[k as usize];
                }
            }
            let op = Options {
                max_out: sz,
                size_hint: sz,
                max_blocks: DEFAULT_MAX_BLOCKS,
            };
            assert!(&inflate(&deflate_level(&src, 1), op)? == &src);
            assert!(&inflate_zlib(&deflate_zlib_level(&src, 1), op)? == &src);
        }
        assert!(
            &inflate(
                &deflate_level(&hi96, 1),
                Options {
                    max_out: hi96.len() as u64,
                    size_hint: hi96.len() as u64,
                    max_blocks: DEFAULT_MAX_BLOCKS
                }
            )? == &hi96
        );
        for k in 0..300u64 {
            buf40[(2_000 + k) as usize] = ((k * 43 + 19) & 255) as u8;
        }
        for k in 0..300u64 {
            buf40[(10_000 + k) as usize] = buf40[(2_000 + k) as usize];
        }
        let mut sl64: Vec<u32> = vec![0; 65_536];
        for &ml in [6u64, 31, 32, 33, 258].iter() {
            buf40[(10_000 + ml) as usize] ^= 0xff;
            if ml >= 32 {
                assert_eq!(extend_match_32(&buf40, 10_000, 2_000), ml);
            }
            sl64.fill(0);
            let (a1, o1) = {
                let sm = &mut sl64[..];
                let _ = one_by_pairs_2_15_slab(&buf40, 2_000, 2_002, ONE_KEY6, sm, 33_088);
                one_by_pairs_2_15_slab(&buf40, 10_000, 10_002, ONE_KEY6, sm, 33_088)
            };
            assert_eq!(a1, 10_000 + ml);
            assert_eq!(o1, 33_089);
            buf40[(10_000 + ml) as usize] ^= 0xff;
        }
        {
            let sm = &mut sl64[..];
            assert!(one_by_pairs_2_15_slab(&[7u8; 32], 0, 1, ONE_KEY6, sm, 33_088) == (0, 33_088));
        }
        let (half, mut raw64) = (
            prng_bytes(0x7712_3456, WINDOW),
            Vec::<u8>::with_capacity(65_536),
        );
        for _ in 0..2u64 {
            raw64.extend_from_slice(&half);
        }
        deflate_check_max(&raw64, 1, Some(39_999))?;
        Ok(())
    });
}

#[test]
fn planned_encoder_validates_links_add_tag_layout_plan_run_both_4_trim_and_stored_skips() {
    rt::testing::check(|| {
        let mut data = prng_bytes(0x0102_0304_0506_0708, 72_000);
        for &(cap_n, want_tot, span, key_n) in [
            (300_000u64, 200_704u64, 196_608u64, 3u32),
            (300_000, 200_704, 196_608, 4),
            (300_000, 200_704, 196_608, 5),
            (65_536, 135_168, 131_072, 5),
        ]
        .iter()
        {
            let (mut lm, ltot) = links_meta_new(cap_n, 0);
            let (mut sm, stot) = links_meta_new(cap_n, ltot);
            assert_eq!(ltot, want_tot);
            let mut slab: Vec<u16> = vec![0; (ltot + stot) as usize];
            {
                let n = slab.len() as u64;
                call_links_add(&mut slab, n, &mut lm, &data, 70_000, key_n)
            };
            {
                let n = slab.len() as u64;
                call_links_add(&mut slab, n, &mut sm, &data, 70_000, key_n)
            };
            for i in 0..span {
                assert_eq!(slab[i as usize], slab[(ltot + i) as usize]);
            }
        }
        for &(cap_n, key_n, shift, hsz, tot) in [
            (300_000u64, 6u32, 47u64, 131_072u64, 200_704u64),
            (65_536, 7, 48, 65_536, 135_168),
        ]
        .iter()
        {
            let (mut mr, got_tot) = links_meta_new(cap_n, 0);
            assert_eq!(got_tot, tot);
            let f = hash_factor(key_n);
            let (mut got_s, mut rh, mut re) = (
                vec![0; tot as usize],
                vec![0; hsz as usize],
                vec![0; 65_536],
            );
            {
                let n = got_s.len() as u64;
                call_links_add(&mut got_s, n, &mut mr, &data, 70_000, key_n)
            };
            for pos in 0..70_000u64 {
                let s = (load_u64_le(&data, pos).wrapping_mul(f) >> shift) & (hsz - 1);
                re[(pos & 65_535) as usize] = rh[s as usize];
                rh[s as usize] = (pos & 65_535) as u16;
            }
            for i in 0..rh.len() as u64 {
                assert_eq!(got_s[i as usize], rh[i as usize]);
            }
            for i in 0..re.len() as u64 {
                assert_eq!(got_s[(hsz + i) as usize], re[i as usize]);
            }
        }
        for i in 66_000..66_300u64 {
            data[i as usize] = data[(i - WINDOW) as usize];
        }
        let (mut sc, mut isc, mut z1, mut z2) = (
            CompressScratch::new(),
            InflateScratch::new(),
            Vec::<u8>::with_capacity(80_000),
            Vec::new(),
        );
        for &lv in [6u8, 9].iter() {
            assert_level_parity(&data, lv, &mut sc, &mut z1, &mut z2)?;
        }
        let (from, mut lslab) = (0x1_2345u64, vec![0; (4 * LINK_PART) as usize]);
        let links: Vec<u16> = (0..LINK_PART)
            .map(|i| {
                (((from & 0xffff) + i + 0xffff
                    - (if (i % 37) == 0 {
                        WINDOW + 11
                    } else {
                        (i * 97) % WINDOW
                    }))
                    & 0xffff) as u16
            })
            .collect::<Vec<_>>();
        call_plan_lay_out(from, LINK_PART, &links, &mut lslab, 0);
        call_plan_lay_out(from, 64, &links, &mut lslab, 2 * LINK_PART);
        for i in 0..LINK_PART {
            let wb = if (i % 37) == 0 { 0 } else { (i * 97) % WINDOW };
            let tag = (wb << 9) | ((distance_index(wb + 1) + 1) << 24);
            let wp = (PLAN_HERE - 9 + i - wb) as u32;
            assert_eq!(lslab[(LINK_PART + i) as usize] as u64, tag);
            assert_eq!(lslab[i as usize], wp);
            if i < 64 {
                assert_eq!(lslab[(3 * LINK_PART + i) as usize] as u64, tag);
                assert_eq!(lslab[(2 * LINK_PART + i) as usize], wp);
            }
        }
        let (mut steps, mut exp_toks, mut cur): (Vec<u64>, Vec<u32>, u64) =
            (vec![0; LINK_PART as usize], Vec::new(), 0);
        let (mut exp_seen, mut seen, mut eseen) = ([0u32; 320], [0u32; 320], [0u32; 320]);
        while cur < LINK_PART {
            if cur + 3 <= LINK_PART && (cur % 11) == 5 {
                let dist = 1 + (cur % 300);
                let di = distance_index(dist);
                let tok = pack_match(3, di, dist);
                steps[cur as usize] = tok as u64;
                exp_toks.push(tok);
                exp_seen[(257 + (LEN_SYM[3] as u64 & 31)) as usize] += 1;
                exp_seen[(SYM_DIST + di) as usize] += 1;
                cur += 3;
            } else {
                let b = 65 + (cur % 26);
                steps[cur as usize] = b;
                exp_toks.push(b as u32);
                exp_seen[b as usize] += 1;
                cur += 1;
            }
        }
        let pad_c: u32 = 0x1234_5678;
        let (mut ewant, mut dseen0) = ([0u32; 320], [0u32; 320]);
        seen[319] = pad_c;
        exp_seen[319] = pad_c;
        eseen[319] = pad_c;
        ewant[319] = pad_c;
        dseen0[319] = pad_c;
        let mut esteps: Vec<u64> = vec![0; LINK_PART as usize];
        for i in 0..LINK_PART {
            let b = 97 + (i % 26);
            esteps[i as usize] = b;
            ewant[b as usize] += 1;
        }
        let (dnat0, dncnt0, nat, ncnt) = {
            let sm = &mut lslab[..LINK_PART as usize];
            let (a0, c0) =
                plan_hurry_direct(PLAN_HERE, PLAN_HERE, PLAN_HERE, &steps, sm, 0, &mut dseen0);
            let (a1, c1) = plan_hurry_direct(
                PLAN_HERE,
                PLAN_HERE,
                PLAN_HERE + LINK_PART,
                &steps,
                sm,
                0,
                &mut seen,
            );
            (a0, c0, a1, c1)
        };
        assert_eq!(dnat0, PLAN_HERE);
        assert_eq!(dncnt0, 0);
        for i in 0..dseen0.len() as u64 - 1 {
            assert_eq!(dseen0[i as usize], 0);
        }
        assert_eq!(dseen0[319], pad_c);
        assert_eq!(nat, PLAN_HERE + LINK_PART);
        assert_eq!(ncnt, exp_toks.len() as u64);
        assert_eq!(seen[318], 0);
        assert_eq!(seen[319], pad_c);
        for i in 0..ncnt {
            assert_eq!(lslab[i as usize], exp_toks[i as usize]);
        }
        for i in 0..seen.len() as u64 {
            assert_eq!(seen[i as usize], exp_seen[i as usize]);
        }
        for i in 0..LINK_PART {
            lslab[i as usize] = 0;
        }
        let (enat, encnt) = {
            let sm = &mut lslab[..LINK_PART as usize];
            plan_hurry_edge(LINK_PART, 0, 0, LINK_PART, &esteps, sm, 0, &mut eseen)
        };
        assert_eq!(enat, LINK_PART);
        assert_eq!(encnt, LINK_PART);
        for i in 0..LINK_PART {
            assert_eq!(lslab[i as usize], esteps[i as usize] as u32);
        }
        for i in 0..eseen.len() as u64 {
            assert_eq!(eseen[i as usize], ewant[i as usize]);
        }
        assert_eq!(eseen[318], 0);
        assert_eq!(eseen[319], pad_c);
        esteps[0] = pack_match(3, 0, 1) as u64;
        let (bnat, bncnt) = {
            let sm = &mut lslab[..LINK_PART as usize];
            plan_hurry_edge(LINK_PART, 0, 0, LINK_PART, &esteps, sm, 0, &mut eseen)
        };
        assert_eq!(bnat, 0);
        assert_eq!(bncnt, 0);
        for i in 0..eseen.len() as u64 {
            assert_eq!(eseen[i as usize], ewant[i as usize]);
        }
        let canary: u64 = 0x1234_5678_9abc_def0;
        let (mut win, mut leads, mut tbl, rnd) = (
            vec_u8_filled(PLAN_WINDOW, 0x33),
            vec![0; (4 * LINK_PART) as usize],
            vec![canary; (PLAN_TABLE + 1) as usize],
            prng_bytes(0x9e37_79b9_7f4a_7c15, 1_024),
        );
        let earlier: Vec<u16> = (0..256u64)
            .map(|k| ((k + 255) & 255) as u16)
            .collect::<Vec<_>>();
        for &(wl, ln, ll, tl) in [
            (PLAN_WINDOW - 1, 16u64, 4 * LINK_PART, PLAN_TABLE),
            (PLAN_WINDOW, LINK_PART + 1, 4 * LINK_PART, PLAN_TABLE),
            (PLAN_WINDOW, 16, 4 * LINK_PART - 1, PLAN_TABLE),
            (PLAN_WINDOW, 16, 4 * LINK_PART, PLAN_TABLE - 1),
        ]
        .iter()
        {
            call_run_both_4(
                &(&win)[..wl as usize],
                0,
                ln,
                &earlier,
                255,
                &(&leads)[..ll as usize],
                &mut tbl,
                tl,
            );
        }
        assert_eq!(tbl[PLAN_COSTS as usize], canary);
        assert_eq!(tbl[PLAN_STEPS as usize], canary);
        assert_eq!(tbl[PLAN_TABLE as usize], canary);
        call_run_both_4(&win, 0, 0, &earlier, 255, &leads, &mut tbl, PLAN_TABLE);
        assert_eq!(tbl[PLAN_COSTS as usize], 0);
        assert_eq!(tbl[(PLAN_COSTS + 258) as usize], 0);
        assert_eq!(tbl[(PLAN_COSTS + 259) as usize], canary);
        assert_eq!(tbl[PLAN_STEPS as usize], canary);
        assert_eq!(tbl[PLAN_TABLE as usize], canary);
        for k in 0..rnd.len() as u64 {
            win[(PLAN_HERE - 256 + k) as usize] = rnd[k as usize];
        }
        for k in 64..128u64 {
            win[(PLAN_HERE + k) as usize] = win[(PLAN_HERE + k - 32) as usize];
        }
        for i in 0..512u64 {
            let back: u64 = if (i & 3) == 0 { 31 } else { 7 };
            leads[i as usize] = (PLAN_HERE + i - 9 - back) as u32;
            leads[(LINK_PART + i) as usize] = ((back << 9) | (1u64 << 24)) as u32;
            leads[(2 * LINK_PART + i) as usize] = (PLAN_HERE + i - 24) as u32;
            leads[(3 * LINK_PART + i) as usize] = ((15u64 << 9) | (1u64 << 24)) as u32;
        }
        for k in 0..256u64 {
            tbl[k as usize] = ((8 + (k & 7)) << 32) | k;
            tbl[(PLAN_CLASSES + k) as usize] = (5 + (k & 7)) << 32;
        }
        for k in 0..259u64 {
            tbl[(PLAN_COSTS + k) as usize] = canary;
        }
        tbl[(PLAN_LENGTHS - 2) as usize] = PLAN_NEVER;
        tbl[(PLAN_LENGTHS - 1) as usize] = PLAN_NEVER;
        for k in 0..520u64 {
            tbl[(PLAN_LENGTHS + k) as usize] = if k < 3 {
                PLAN_NEVER
            } else {
                ((6 + (k & 3)) << 32) | (253 + k.min(258))
            };
        }
        for k in 0..264u64 {
            tbl[(PLAN_DOWN + k) as usize] = (4u64 << 32) | 256;
        }
        let mut tbl_ref = rt::clone_vec(&tbl);
        for &pm in [255u64, 256].iter() {
            call_run_both_4(&win, 512, 512, &earlier, pm, &leads, &mut tbl, PLAN_TABLE);
            {
                let rm = &mut tbl_ref[..PLAN_TABLE as usize];
                plan_run_both(&win, 512, 512, 4, 8, 32, &earlier, pm, &leads, rm);
            }
            for i in 0..512u64 {
                assert_eq!(
                    tbl[(PLAN_COSTS + i) as usize],
                    tbl_ref[(PLAN_COSTS + i) as usize]
                );
                assert_eq!(
                    tbl[(PLAN_STEPS + i) as usize],
                    tbl_ref[(PLAN_STEPS + i) as usize]
                );
                assert!(tbl[(PLAN_STEPS + i) as usize] != canary);
            }
        }
        let (mut pwin, mut tw, mut twin, mut bwin) = (
            prng_bytes(0x2026_14f0, PLAN_WINDOW),
            prng_bytes(0x1122_3344_5566_7788, PLAN_WINDOW),
            prng_bytes(0x9999_1234_5678_abcd, PLAN_WINDOW),
            prng_bytes(0x4444_5555_6666_7777, PLAN_WINDOW),
        );
        for k in 0..64u64 {
            pwin[(PLAN_HERE + 100 + k) as usize] = (k & 15) as u8;
            pwin[(PLAN_HERE - 100 + k) as usize] = (k & 15) as u8;
        }
        assert_eq!(tbl[PLAN_TABLE as usize], canary);
        assert!(
            plan_longest(&pwin, 0, 100, 199, 8, 0, &[0u16; 64], 63)
                == plan_longest_cold(&pwin, 0, 100, 199, 8, 0, &[0u16; 64], 63)
        );
        let pat16: Vec<u8> = (0..16_384u64)
            .map(|i| {
                (if (i & 63) < 8 {
                    i & 3
                } else if (i & 127) == 64 {
                    200 + (i >> 7)
                } else {
                    32 + ((i * 5) & 31)
                }) as u8
            })
            .collect::<Vec<_>>();
        for &lv in [1u8, 6, 9].iter() {
            check_scratch_eq(
                Frame::Raw,
                &deflate_level(&pat16, lv),
                Options {
                    max_out: 16_384,
                    size_hint: 16_384,
                    max_blocks: DEFAULT_MAX_BLOCKS,
                },
                &pat16,
                &mut isc,
                &mut z1,
            )?;
        }
        let det: Vec<u8> = (0..9_000u64)
            .map(|i| {
                (if (i % 61) < 47 {
                    97 + ((i * 7 + i / 61) % 23)
                } else {
                    (i * 37) % 256
                }) as u8
            })
            .collect::<Vec<_>>();
        for &n in [1_025u64, 4_095, 4_096, 4_097, 8_193].iter() {
            for &lv in [6u8, 7, 8, 9].iter() {
                let a = deflate_level(&(&det)[..n as usize], lv);
                assert!(&a == &deflate_level(&(&det)[..n as usize], lv));
                assert!(
                    &inflate_zlib(
                        &deflate_zlib_level(&(&det)[..n as usize], lv),
                        Options::default()
                    )? == &(&det)[..n as usize]
                );
                assert_raw_rt(&a, &(&det)[..n as usize])?;
            }
        }
        let twv = &tw[..];
        assert!(plan_trim_periodic(twv, 1_000, 31, 258, 800) == (31, 258, 800));
        assert_eq!(plan_trim_periodic(twv, 1_000, 512, 258, 259).2, 259);
        assert_eq!(plan_trim_periodic(twv, LINK_PART, 512, 258, 800).2, 800);
        assert_eq!(plan_trim_periodic(twv, 500, 512, 258, 501).2, 501);
        assert_eq!(
            plan_trim_periodic(&twv[..(PLAN_WINDOW - 1) as usize], 1_000, 512, 258, 800).2,
            800
        );
        assert_eq!(plan_trim_periodic(twv, 2_000, 1_024, 258, 1_500).2, 1_500);
        for d in 1..9u64 {
            for j in 0..1_500u64 {
                tw[(PLAN_HERE + 500 + j) as usize] = ((j % d) * 29 + 7) as u8;
            }
            tw[(PLAN_HERE + 2_000) as usize] = 0xfe;
            assert_eq!(
                plan_trim_periodic(&tw, 2_000, 11_520, 258, 1_500).2,
                MAX_MATCH - 1
            );
        }
        for j in 0..200u64 {
            twin[(PLAN_HERE + 1_000 + j) as usize] = 0;
        }
        assert_eq!(plan_trim_periodic(&twin, 1_200, 11_520, 258, 800).2, 800);
        for j in 0..120u64 {
            twin[(PLAN_HERE + 880 + j) as usize] = 0;
        }
        assert_eq!(
            plan_trim_periodic(&twin, 1_200, 512, 258, 800).2,
            MAX_MATCH - 1
        );
        assert_eq!(plan_trim_periodic(&twin, 1_200, 32, 258, 800).2, 800);
        for j in 0..1_000u64 {
            twin[(PLAN_HERE + 1_000 + j) as usize] = if j < 980 {
                0x42
            } else {
                (0x80 + j - 980) as u8
            };
        }
        assert_eq!(
            plan_trim_periodic(&twin, 2_000, 7_680, 258, 1_000).2,
            20 + MAX_MATCH - 1
        );
        bwin[(PLAN_HERE - 1) as usize] = bwin[(PLAN_HERE - 201) as usize] ^ 0xff;
        for j in 0..16u64 {
            bwin[(PLAN_HERE + j - 200) as usize] = (j * 13 + 1) as u8;
            bwin[(PLAN_HERE + j) as usize] = (j * 13 + 1) as u8;
        }
        for &bi in [0u64, 3, 7, 8].iter() {
            assert_eq!(plan_longest(&bwin, 0, bi, 199, 8, 0, &[0u16; 64], 63).2, bi);
        }
        let mut ui = vec_u8_filled(20 * 11_521, 0);
        for r in 0..20u64 {
            ui[(r * 11_521) as usize] = 2;
        }
        assert!(
            (deflate_zlib_level(&ui, 6).len() as u64)
                <= deflate_zlib_level(&ui, 5).len() as u64 + 64
        );
        for &lv in [6u8, 7, 8, 9].iter() {
            assert_zlib_parity(&ui, lv, &mut sc, &mut z1, &mut z2)?;
        }
        let (mut rgba, mut sent, px) = (
            vec_u8_filled(20 * 7_681, 0),
            vec_u8_filled(20 * 7_681, 0xf7),
            [42, 128, 213, 255],
        );
        for r in 0..20u64 {
            sent[(r * 7_681) as usize] = 2;
            for x in 0..1_920u64 {
                for c in 0..px.len() as u64 {
                    rgba[(r * 7_681 + 1 + x * px.len() as u64 + c) as usize] = px[c as usize];
                }
            }
        }
        let rl6 = deflate_zlib_level(&rgba, 6);
        assert!((rl6.len() as u64) <= deflate_zlib_level(&rgba, 5).len() as u64 + 64);
        assert!(&inflate_zlib(&rl6, Options::default())? == &rgba);
        assert!(&inflate_zlib(&deflate_zlib_level(&sent, 6), Options::default())? == &sent);
        for &n in [65u64, 65_535, 65_536, 69_632, 69_640, 131_071, 262_144].iter() {
            let (p, opt_s) = (
                prng_bytes(0x13a5_0000 ^ n, n),
                n + ((n - 1) / 65_535 + 1) * 5,
            );
            let max_len: Option<u64> = if n > 65 { Some(opt_s + 15) } else { None };
            for &lv in [6u8, 9].iter() {
                deflate_check_max(&p, lv, max_len)?;
            }
        }
        let (mut mx, mut rr) = (
            prng_bytes(0x2026_1301, 120_000),
            prng_bytes(0x2026_1303, 131_072),
        );
        for i in 0..32_768u64 {
            mx.push((65 + ((i * 7 + (i >> 4)) & 15)) as u8);
        }
        mx.extend_from_slice(&prng_bytes(0x2026_1302, 80_000));
        for &lv in [6u8, 9].iter() {
            deflate_check_max(&mx, lv, Some(mx.len() as u64 - 10_001))?;
        }
        for i in 0..8_192u64 {
            rr.push(rr[(114_688 + i) as usize]);
        }
        rr.extend_from_slice(&prng_bytes(0x2026_1304, 65_536));
        let lo_r = prng_bytes(0x2026_1305, 65_536);
        let u16p: Vec<u8> = (0..(lo_r.len() as u64 * 2))
            .map(|i| {
                if (i & 1) == 0 {
                    lo_r[(i >> 1) as usize]
                } else {
                    0x42
                }
            })
            .collect::<Vec<_>>();
        deflate_check_max(&rr, 6, Some(rr.len() as u64 - 6_001))?;
        deflate_check_max(&u16p, 6, Some(u16p.len() as u64 - 40_001))?;
        for &blk_len in [4_097u64, 4_095].iter() {
            let (mut b, blk) = (
                prng_bytes(0x2026_13f0 ^ blk_len, 40_960),
                prng_bytes(0x2026_13e0 ^ blk_len, blk_len),
            );
            for _ in 0..6u64 {
                b.extend_from_slice(&blk);
            }
            deflate_check_max(&b, 6, Some(40_960 + (blk_len * 6 * 65) / 100 - 1))?;
        }
        Ok(())
    });
}

#[test]
fn t_13_bit_and_14_bit_slab_matchers_match_inline_histogram_and_emit_pairs_64k_references() {
    rt::testing::check(|| {
        let mut data = prng_bytes(0xdead_beef_cafe_0001, 2_048);
        for &(s, e, d) in [
            (128u64, 144u64, 64u64),
            (300, 308, 100),
            (500, 540, 200),
            (900, 905, 150),
        ]
        .iter()
        {
            for i in s..e {
                data[i as usize] = data[(i - d) as usize];
            }
        }
        let (stop, mut ent16, mut tok2, mut emitted) = (
            data.len() as u64 - ENC_TAIL,
            vec![0; 16_384],
            vec![0; 4_096],
            0u64,
        );
        let (mut seen, mut want) = ([0u32; 320], [0u32; 320]);
        let (at_end, cnt) = call_2_gen(
            &data, 0, stop, ONE_KEY6, &mut ent16, 16_383, 50, &mut tok2, 4_096, &mut seen,
        );
        for i in 0..cnt {
            let (lo, hi) = (
                (tok2[i as usize] & 511) as u64,
                ((tok2[i as usize] >> 23) & 511) as u64,
            );
            if lo < 256 {
                want[lo as usize] += 1;
            } else {
                want[(257 + (LEN_SYM[(lo - 253) as usize] as u64 & 31)) as usize] += 1;
            }
            emitted += if lo < 256 { 1 } else { lo - 253 };
            if hi >= 256 {
                want[(hi - 256) as usize] += 1;
                emitted += 1;
            } else if hi >= 2 {
                want[(SYM_DIST + (hi >> 1) - 1) as usize] += 1;
            }
        }
        assert!(at_end >= stop);
        assert!(at_end <= data.len() as u64);
        assert_eq!(emitted, at_end);
        for sym in 0..318u64 {
            assert_eq!(seen[sym as usize], want[sym as usize]);
        }
        let g32: u32 = 0xdead_beef;
        let (mut slab64, mut slab8, mut ent8, mut tok1k) = (
            vec![g32; 65_536],
            vec![0; 65_536],
            vec![g32; 8_192],
            vec![g32; 1_024],
        );
        assert!(
            call_slab_matcher(
                SlabMatcher::Pairs2_14,
                &data,
                0,
                32,
                ONE_KEY6,
                &mut slab64,
                65_535,
                16_704
            ) == (0, 16_704)
        );
        assert!(
            call_slab_matcher(
                SlabMatcher::Pairs8_14,
                &data,
                0,
                32,
                ONE_KEY6,
                &mut slab64,
                65_535,
                16_704
            ) == (0, 16_704)
        );
        check_slab_guards(
            SlabMatcher::Pairs2_14,
            &data,
            ONE_KEY6,
            &mut slab64,
            &SLAB_2_14_GUARDS,
        );
        check_slab_guards(
            SlabMatcher::Pairs8_14,
            &data,
            ONE_KEY6,
            &mut slab64,
            &SLAB_8_14_GUARDS,
        );
        for i in 0..slab64.len() as u64 {
            assert_eq!(slab64[i as usize], g32);
        }
        let mut seen_g: [u32; 320] = [g32; 320];
        assert!(
            call_2_13(
                &data,
                0,
                32,
                &mut ent8,
                8_191,
                &mut tok1k,
                1_024,
                0,
                &mut seen_g
            ) == (0, 0)
        );
        assert!(
            call_2_13(
                &data,
                0,
                32,
                &mut ent8,
                8_192,
                &mut tok1k,
                1_023,
                0,
                &mut seen_g
            ) == (0, 0)
        );
        for &(dl, a, st, o) in [
            (2_048u64, 32u64, 32u64, 0u64),
            (16, 0, 1, 0),
            (2_048, 1_900, 2_032, 0),
            (2_048, 0, 32, 1),
            (2_048, 0, 1_025, 0),
        ]
        .iter()
        {
            assert!(
                call_2_13(
                    &(&data)[..dl as usize],
                    a,
                    st,
                    &mut ent8,
                    8_192,
                    &mut tok1k,
                    1_024,
                    o,
                    &mut seen_g
                ) == (a, o)
            );
        }
        assert_eq!(ent8[0], g32);
        assert_eq!(ent8[8_191], g32);
        assert_eq!(tok1k[0], g32);
        assert_eq!(seen_g[0], g32);
        assert_eq!(seen_g[319], g32);
        let (mut mbuf, mut cursor) = (prng_bytes(0x0fed_cba9_8765_4321, 4_096), 384u64);
        for &(mlen, src) in [
            (3u64, 16u64),
            (4, 24),
            (15, 32),
            (16, 48),
            (17, 64),
            (31, 80),
            (32, 96),
            (258, 112),
        ]
        .iter()
        {
            plant_match(&mut mbuf, cursor, src, mlen);
            cursor += mlen + 17;
        }
        mbuf[895] = 0x55;
        for j in 0..64u64 {
            mbuf[(896 + j) as usize] = 0x7a;
        }
        mbuf[960] = 0x33;
        plant_match(&mut mbuf, 1_024, 0, 16);
        let mv = &(&mbuf)[..1_041];
        assert_eq!(cursor, 896);
        for &klen in [6u32, 7].iter() {
            let key = hash_factor(klen);
            ent16.fill(0);
            slab64.fill(0);
            let mut sg: [u32; 320] = [0u32; 320];
            let (ar, cr) = call_2_gen(
                mv, 0, 1_024, key, &mut ent16, 16_383, 50, &mut tok2, 2_048, &mut sg,
            );
            let (au, ou) = call_slab_matcher(
                SlabMatcher::Pairs2_14,
                mv,
                0,
                1_024,
                key,
                &mut slab64,
                65_536,
                16_704,
            );
            assert_eq!(au, ar);
            assert_eq!(ou - 16_704, cr);
            assert_slab_14_eq(&slab64, &ent16, 16_704, &(&tok2)[..cr as usize], &sg);
            let (mr, d1) = replay_tokens_min(mv, 0, ar, &(&tok2)[..cr as usize], 4);
            if klen == 6 {
                assert!(mr > 0);
                assert!(d1 > 0);
            }
        }
        ent16.fill(0);
        ent8.fill(0);
        let (mut sr5, mut sk5) = ([0u32; 320], [0u32; 320]);
        let (ar5, cr5) = call_2_gen(
            mv, 0, 1_024, ONE_KEY5, &mut ent16, 8_191, 51, &mut tok2, 2_048, &mut sr5,
        );
        let (ak5, ck5) = call_2_13(
            mv, 0, 1_024, &mut ent8, 8_192, &mut tok1k, 1_024, 0, &mut sk5,
        );
        assert_eq!(ak5, ar5);
        assert_eq!(ck5, cr5);
        for i in 0..cr5 {
            assert_eq!(tok1k[i as usize], tok2[i as usize]);
        }
        for i in 0..sk5.len() as u64 {
            assert_eq!(sk5[i as usize], sr5[i as usize]);
        }
        for i in 0..ent8.len() as u64 {
            assert_eq!(ent8[i as usize], ent16[i as usize]);
        }
        for &(s_at, s_stop, need_d1) in [
            (384u64, 640u64, DistOneCheck::Any),
            (880, 1_024, DistOneCheck::Required),
        ]
        .iter()
        {
            ent16.fill(0);
            slab64.fill(0);
            let mut s8: [u32; 320] = [0u32; 320];
            let (ar8, cr8) = {
                let er = &mut ent16[..];
                let tr = &mut tok2[..2_048];
                for p in 0..s_at {
                    let _ = one_note_hash(er, 16_383, 50, ONE_KEY6, mv, p);
                }
                one_by_pairs_8(mv, s_at, s_stop, ONE_KEY6, er, 16_383, 50, tr, 0, &mut s8)
            };
            let (as8, os8) = {
                let sm = &mut slab64[..];
                for p in 0..s_at {
                    let _ = one_note_hash(sm, 16_383, 50, ONE_KEY6, mv, p);
                }
                one_by_pairs_8_14(mv, s_at, s_stop, ONE_KEY6, sm, 16_704)
            };
            assert_eq!(as8, ar8);
            assert_eq!(os8 - 16_704, cr8);
            assert_slab_14_eq(&slab64, &ent16, 16_704, &(&tok2)[..cr8 as usize], &s8);
            let (m8, d1_8) = replay_tokens_min(mv, s_at, as8, &(&slab64)[16_704..os8 as usize], 4);
            assert!(m8 > 0);
            if matches!(need_d1, DistOneCheck::Required) {
                assert!(d1_8 > 0);
            }
        }
        for &mlen in [0u64, 1, 2, 3, 4, 15, 16, 17, 31, 32, 258].iter() {
            let mut pb = prng_bytes(0x1357_2468_ace0_bdf1 ^ mlen, 1_024);
            plant_match(&mut pb, 384, 64, mlen);
            while hash_slot_bare(&pb, 383, ONE_KEY6, 50, 16_383).0
                == hash_slot_bare(&pb, 384, ONE_KEY6, 50, 16_383).0
                || hash_slot_bare(&pb, 383, ONE_KEY5, 51, 8_191).0
                    == hash_slot_bare(&pb, 384, ONE_KEY5, 51, 8_191).0
            {
                pb[383] = pb[383].wrapping_add(1);
            }
            check_bare_triplet(
                &pb,
                384,
                Some(384),
                320,
                mlen,
                &mut slab64,
                &mut slab8,
                &mut ent8,
                &mut tok1k,
            );
        }
        let mut rbuf = prng_bytes(0x7a7a_0102_0304_0506, 256);
        for j in 0..64u64 {
            rbuf[(64 + j) as usize] = 0x7a;
        }
        rbuf[63] = 0x55;
        rbuf[128] = 0x33;
        check_bare_triplet(
            &rbuf,
            65,
            None,
            1,
            63,
            &mut slab64,
            &mut slab8,
            &mut ent8,
            &mut tok1k,
        );
        for &tlen in [3u64, 4, 15, 16, 17].iter() {
            let mut tb = prng_bytes(0x9988_7766_5544_3322 ^ tlen, 256);
            for j in 0..tlen {
                tb[(239 + j) as usize] = tb[(32 + j) as usize];
            }
            if tlen < 17 {
                tb[(239 + tlen) as usize] = tb[(32 + tlen) as usize] ^ 0xff;
            }
            let (s6p, s5p) = (
                hash_slot_bare(&tb, 239, ONE_KEY6, 50, 16_383).0,
                hash_slot_bare(&tb, 239, ONE_KEY5, 51, 8_191).0,
            );
            while bare_238_busy(&tb, s6p, s5p) {
                tb[238] = tb[238].wrapping_add(1);
            }
            let (s6a, s5a) = (
                hash_slot_bare(&tb, 238, ONE_KEY6, 50, 16_383).0,
                hash_slot_bare(&tb, 238, ONE_KEY5, 51, 8_191).0,
            );
            while bare_237_busy(&tb, s6p, s5p, s6a, s5a) {
                tb[237] = tb[237].wrapping_add(1);
            }
            check_bare_triplet(
                &tb,
                238,
                Some(239),
                207,
                tlen,
                &mut slab64,
                &mut slab8,
                &mut ent8,
                &mut tok1k,
            );
        }
        let (mut sc, mut cs, mut cu, mut wbuf) = (
            CompressScratch::new(),
            Vec::<u8>::with_capacity(128_000),
            Vec::<u8>::with_capacity(128_000),
            prng_bytes(0x9e37_79b9_7f4a_7c15, 34_000),
        );
        check_scratch_raw_rt(&mbuf, 1, &mut sc, &mut cs)?;
        let mut rmax = rt::clone_vec(&wbuf);
        plant_match(&mut wbuf, 33_000, 33_000 - WINDOW, 200);
        let (sp1, sp2) = (
            hash_slot_bare(&wbuf, 33_000, ONE_KEY6, 50, 16_383).0,
            hash_slot_bare(&wbuf, 33_001, ONE_KEY6, 50, 16_383).0,
        );
        while hash_slot_bare(&wbuf, 32_999, ONE_KEY6, 50, 16_383).0 == sp1
            || hash_slot_bare(&wbuf, 32_999, ONE_KEY6, 50, 16_383).0 == sp2
        {
            wbuf[32_999] = wbuf[32_999].wrapping_add(1);
        }
        assert!(sp1 != sp2);
        let (ws_exact, ws_over, ws_next) = (
            &[(33_000, WINDOW)],
            &[(33_000, WINDOW + 1), (33_001, 0)],
            &[(33_000, 0), (33_001, WINDOW)],
        );
        for &(wsv, wa, wo, wm) in [
            (&ws_exact[..], 33_200u64, 16_705u64, 1u64),
            (&ws_over[..], 33_002, 16_705, 0),
            (&ws_next[..], 33_200, 16_706, 1),
        ]
        .iter()
        {
            let (a, o) = run_bare_seeded(SlabMatcher::Pairs2_14, &wbuf, 33_000, wsv, &mut slab64);
            assert_eq!(a, wa);
            assert_eq!(o, wo);
            assert_eq!(
                replay_tokens_min(&wbuf, 33_000, a, &(&slab64)[16_704..o as usize], 4).0,
                wm
            );
        }
        for i in 0..300u64 {
            rmax[(32_998 + i) as usize] = 0x5c;
        }
        slab64.fill(0);
        let (da, dob) = call_slab_matcher(
            SlabMatcher::Pairs2_14,
            &rmax,
            33_000,
            33_001,
            ONE_KEY6,
            &mut slab64,
            65_536,
            16_704,
        );
        assert_eq!(da, 33_000 + MAX_MATCH);
        assert_eq!(dob, 16_705);
        assert!(
            replay_tokens_min(&rmax, 33_000, da, &(&slab64)[16_704..dob as usize], 4) == (1, 1)
        );
        let toks: Vec<u32> = (0..257u64)
            .map(|i| pack_pair((i * 13) & 255, (i * 29 + 7) & 255))
            .collect::<Vec<_>>();
        let (mut d64, mut d1, toks_big) = (
            vec_u8_filled(65_600, 0),
            vec_u8_filled(2_048, 0),
            vec![0; 16_386],
        );
        assert!(
            call_emit_pairs(
                EmitKind::K64,
                &toks,
                256,
                &FIXED_SPELLING,
                &mut d64,
                65_543,
                0,
                0,
                0,
                3
            ) == (0, 0, 3)
        );
        assert!(
            call_emit_pairs(
                EmitKind::K64,
                &toks,
                257,
                &FIXED_SPELLING,
                &mut d64,
                65_600,
                0,
                0,
                0,
                0
            ) == (0, 0, 0)
        );
        assert!(
            call_emit_pairs(
                EmitKind::K64,
                &toks,
                256,
                &FIXED_SPELLING,
                &mut d64,
                65_600,
                57,
                0,
                0,
                0
            ) == (0, 0, 0)
        );
        assert!(
            call_emit_pairs(
                EmitKind::K64,
                &toks,
                256,
                &FIXED_SPELLING,
                &mut d64,
                65_600,
                0,
                256,
                5,
                3
            ) == (256, 5, 3)
        );
        assert!(
            call_emit_pairs(
                EmitKind::K64,
                &toks_big,
                16_385,
                &FIXED_SPELLING,
                &mut d64,
                65_600,
                0,
                0,
                5,
                3
            ) == (0, 5, 3)
        );
        let (i64, a64, p64) = call_emit_pairs(
            EmitKind::K64,
            &toks,
            256,
            &FIXED_SPELLING,
            &mut d64,
            65_600,
            8,
            0,
            5,
            3,
        );
        let (i1, a1, p1) = call_emit_pairs(
            EmitKind::K1,
            &toks,
            256,
            &FIXED_SPELLING,
            &mut d1,
            2_048,
            8,
            0,
            5,
            3,
        );
        assert_eq!(i64, i1);
        assert_eq!(a64, a1);
        assert_eq!(p64, p1);
        assert!(&(&d64)[8..(8 + (p64 >> 8)) as usize] == &(&d1)[8..(8 + (p1 >> 8)) as usize]);
        let (mut wlc, mut wll, mut wdc, mut wdl) = ([0u32; 288], [0u8; 288], [0u32; 32], [0u8; 32]);
        wlc[284] = 0x5555;
        wll[284] = 15;
        wdc[29] = 0x2aaa;
        wdl[29] = 15;
        let (sp_w, wt) = (
            build_spelling(&wlc, &wll, 286, &wdc, &wdl, 30),
            pack_match(257, 29, WINDOW),
        );
        let (wi64, wa64, wp64) = call_emit_pairs(
            EmitKind::K64,
            &[wt, wt, 0],
            2,
            &sp_w,
            &mut d64,
            65_600,
            4,
            0,
            0x5a,
            7,
        );
        let (wi1, wa1, wp1) = call_emit_pairs(
            EmitKind::K1,
            &[wt, wt, 0],
            2,
            &sp_w,
            &mut d1,
            2_048,
            4,
            0,
            0x5a,
            7,
        );
        assert_eq!(wi64, 1);
        assert_eq!(wi64, wi1);
        assert_eq!(wa64, wa1);
        assert_eq!(wp64, wp1);
        assert!(&(&d64)[4..(4 + (wp64 >> 8)) as usize] == &(&d1)[4..(4 + (wp1 >> 8)) as usize]);
        for &(sd, lo, hi, stride) in [
            (0xdead_beef_cafe_babeu64, 40_000u64, 72_000u64, 17u64),
            (0x0123_4567_89ab_cdef, 36_000, 68_000, 19),
        ]
        .iter()
        {
            let mut b96 = prng_bytes(sd, 96_000);
            for i in lo..hi {
                b96[i as usize] = b96[(i - stride) as usize];
            }
            for &lv in [1u8, 3, 6, 9].iter() {
                assert_level_parity(&b96, lv, &mut sc, &mut cs, &mut cu)?;
            }
        }
        Ok(())
    });
}

#[test]
fn t_16_bit_slab_matchers_preserve_rehash_handoff_lazy_deferral_and_wide16_dispatch() {
    rt::testing::check(|| {
        let sent: u32 = 0xdead_beef;
        let (k6, k4) = (ONE_KEY6, hash_factor(4));
        let (mut slab, d, rdata, d34, d18) = (
            vec![sent; 131_072],
            prng_bytes(0x55aa_1234_9876_fedc, 1_100),
            prng_bytes(0x1616_0001, 64),
            prng_bytes(0xaaaa_1234, 34),
            prng_bytes(0xbbbb_1234, 18),
        );
        let (dv, rv, z7) = (&d[..], &rdata[..], &[0u8; 7][..]);
        for &(sn, src, fr, at) in [
            (65_535u64, dv, 0u64, 8u64),
            (65_536, z7, 0, 1),
            (65_536, &dv[..16], 0, 0),
            (65_536, &dv[..16], 1, 0),
            (65_536, &dv[..16], 0, 9),
        ]
        .iter()
        {
            call_rehash_16(src, fr, at, k6, &mut slab, sn);
        }
        assert!(
            call_slab_matcher(
                SlabMatcher::Pairs2_16,
                dv,
                0,
                32,
                k6,
                &mut slab,
                131_071,
                65_856
            ) == (0, 65_856)
        );
        assert!(
            call_slab_matcher(
                SlabMatcher::Pairs8_16,
                dv,
                0,
                16,
                k6,
                &mut slab,
                131_071,
                65_856
            ) == (0, 65_856)
        );
        check_slab_guards(SlabMatcher::Pairs2_16, dv, k6, &mut slab, &SLAB_2_16_GUARDS);
        check_slab_guards(SlabMatcher::Pairs8_16, dv, k6, &mut slab, &SLAB_8_16_GUARDS);
        for i in 0..slab.len() as u64 {
            assert_eq!(slab[i as usize], sent);
        }
        let mut rehash_want: Vec<u32> = vec![sent; 65_536];
        call_rehash_16(&rv[..15], 0, 8, k4, &mut slab, rehash_want.len() as u64);
        for i in 0..rehash_want.len() as u64 {
            assert_eq!(slab[i as usize], sent);
        }
        for &p in [0u64, 2, 4, 6].iter() {
            let (s, v) = hash_slot_16(rv, p, k4);
            rehash_want[s as usize] = v;
        }
        slab.fill(sent);
        call_rehash_16(&rv[..16], 0, 8, k4, &mut slab, rehash_want.len() as u64);
        for i in 0..rehash_want.len() as u64 {
            assert_eq!(slab[i as usize], rehash_want[i as usize]);
        }
        let (rs8, rv8) = hash_slot_16(rv, 8, k4);
        rehash_want[rs8 as usize] = rv8;
        slab.fill(sent);
        call_rehash_16(&rv[..17], 0, 9, k4, &mut slab, rehash_want.len() as u64);
        for i in 0..rehash_want.len() as u64 {
            assert_eq!(slab[i as usize], rehash_want[i as usize]);
        }
        for &(m, data_v, off, wa, wo) in [
            (SlabMatcher::Pairs2_16, &d34[..], 65_856u64, 2u64, 65_857u64),
            (SlabMatcher::Pairs2_16, &d34[..], 128_320, 2, 128_321),
            (SlabMatcher::Pairs8_16, &d18[..], 65_856, 8, 65_860),
            (SlabMatcher::Pairs8_16, &d18[..], 128_832, 8, 128_836),
        ]
        .iter()
        {
            slab.fill(0);
            {
                let sm = &mut slab[..131_072];
                seed_hit_16(sm, k6, data_v, 0, 0);
                seed_hit_16(sm, k6, data_v, 1, 0);
            }
            assert!(call_slab_matcher(m, data_v, 0, 1, k6, &mut slab, 131_072, off) == (wa, wo));
            assert_eq!(
                slab[off as usize],
                pack_pair(data_v[0] as u64, data_v[1] as u64)
            );
        }
        slab.fill(0);
        assert!(
            call_slab_matcher(
                SlabMatcher::Pairs2_16,
                &dv[..1_057],
                0,
                1_024,
                k6,
                &mut slab,
                131_072,
                65_856
            ) == (1_024, 66_368)
        );
        let _ = check_16_token(
            SlabMatcher::Pairs2_16,
            0x7712_3456,
            66_000,
            40_000,
            40_000,
            40_000 - WINDOW,
            200,
            &[(40_000, WINDOW)],
            k6,
            &mut slab,
            (40_200, 65_857, 1),
        );
        assert_eq!(
            slab[65_856],
            pack_match(200, back_dist_index(WINDOW - 1), WINDOW)
        );
        let _ = check_16_token(
            SlabMatcher::Pairs2_16,
            0x7712_3456,
            66_000,
            40_000,
            40_000,
            40_000 - WINDOW - 1,
            201,
            &[(40_000, WINDOW + 1), (40_001, WINDOW + 1)],
            k6,
            &mut slab,
            (40_002, 65_857, 0),
        );
        assert!(
            run_16_seeded(
                SlabMatcher::Pairs2_16,
                &prng_bytes(0x5151, 64),
                10,
                k6,
                &[(10, 48)],
                &mut slab,
                3
            ) == (12, 65_857, 0)
        );
        let _ = check_16_token(
            SlabMatcher::Pairs2_16,
            0x3b3b_0001,
            400,
            256,
            256,
            64,
            3,
            &[(256, 192), (257, 0)],
            k6,
            &mut slab,
            (259, 65_857, 1),
        );
        assert_eq!(slab[65_856], pack_match(3, back_dist_index(191), 192));
        let _ = check_16_token(
            SlabMatcher::Pairs2_16,
            0x3b3b_0002,
            400,
            256,
            256,
            64,
            2,
            &[(256, 192)],
            k6,
            &mut slab,
            (258, 65_857, 0),
        );
        let md = check_16_token(
            SlabMatcher::Pairs2_16,
            0x6161,
            400,
            256,
            257,
            217,
            24,
            &[(256, 0), (257, 40)],
            k6,
            &mut slab,
            (281, 65_858, 1),
        );
        assert_eq!(slab[65_856], md[256] as u32);
        assert_eq!(slab[65_857], pack_match(24, back_dist_index(39), 40));
        let mut rh = prng_bytes(0x7777, 240);
        plant_match(&mut rh, 100, 32, 40);
        slab.fill(sent);
        call_rehash_16(&rh, 0, 98, k4, &mut slab, 131_072);
        assert!(
            call_slab_matcher(
                SlabMatcher::Pairs2_16,
                &rh,
                100,
                101,
                k4,
                &mut slab,
                131_072,
                65_856
            ) == (140, 65_857)
        );
        assert_eq!(slab[65_856], pack_match(40, back_dist_index(67), 68));
        for &lc in LAZY_16_CASES.iter() {
            let mut lb = prng_bytes(0x1111, 400);
            plant_match(&mut lb, 257, 193, lc.len2);
            plant_match(&mut lb, 64, 256, lc.len1);
            let (la, lo, lm) = run_16_seeded(
                SlabMatcher::Pairs2_16,
                &lb,
                256,
                k6,
                &[(256, 192), (257, 64)],
                &mut slab,
                3,
            );
            assert_eq!(lm, 1);
            match lc.expect {
                DeferExpect::DeferSecond => {
                    assert_eq!(la, 297);
                    assert_eq!(lo, 65_858);
                    assert_eq!(slab[65_856], lb[256] as u32);
                    assert_eq!(slab[65_857], pack_match(40, back_dist_index(63), 64));
                }
                DeferExpect::TakeFirst => {
                    assert_eq!(la, 256 + lc.len1);
                    assert_eq!(lo, 65_857);
                    assert_eq!(slab[65_856], pack_match(lc.len1, back_dist_index(191), 192));
                }
            }
        }
        let mut l2b = prng_bytes(0x2222, 400);
        plant_match(&mut l2b, 258, 158, 40);
        plant_match(&mut l2b, 217, 257, 23);
        assert!(
            run_16_seeded(
                SlabMatcher::Pairs2_16,
                &l2b,
                256,
                k6,
                &[(256, 0), (257, 40), (258, 100)],
                &mut slab,
                3
            ) == (298, 65_858, 1)
        );
        assert_eq!(slab[65_856], pack_pair(l2b[256] as u64, l2b[257] as u64));
        assert_eq!(slab[65_857], pack_match(40, back_dist_index(99), 100));
        let d529 = prng_bytes(0x8888, 529);
        slab.fill(0);
        assert!(
            call_slab_matcher(
                SlabMatcher::Pairs8_16,
                &d529,
                0,
                512,
                k6,
                &mut slab,
                131_072,
                65_856
            ) == (512, 66_112)
        );
        assert_eq!(
            replay_tokens_min(&d529, 0, 512, &(&slab)[65_856..66_112], 3).0,
            0
        );
        let mut seen512: [u32; 256] = [0u32; 256];
        for i in 0..512u64 {
            seen512[d529[i as usize] as u64 as usize] += 1;
        }
        for b in 0..seen512.len() as u64 {
            assert_eq!(slab[(65_536 + b) as usize], seen512[b as usize]);
        }
        let _ = check_16_token(
            SlabMatcher::Pairs8_16,
            0x3333,
            400,
            128,
            128,
            80,
            20,
            &[(128, 48)],
            k6,
            &mut slab,
            (148, 65_857, 1),
        );
        let m1 = check_16_token(
            SlabMatcher::Pairs8_16,
            0x4444,
            400,
            128,
            129,
            73,
            20,
            &[(128, 0), (129, 56)],
            k6,
            &mut slab,
            (149, 65_858, 1),
        );
        assert_eq!(slab[65_856], m1[128] as u32);
        assert_eq!(slab[65_857], pack_match(20, back_dist_index(55), 56));
        let _ = check_16_token(
            SlabMatcher::Pairs8_16,
            0x5555,
            400,
            128,
            128,
            80,
            3,
            &[(128, 48)],
            k6,
            &mut slab,
            (136, 65_860, 0),
        );
        let _ = check_16_token(
            SlabMatcher::Pairs8_16,
            0x7712_3456,
            34_000,
            33_000,
            33_000,
            232,
            20,
            &[(33_000, WINDOW)],
            k6,
            &mut slab,
            (33_020, 65_857, 1),
        );
        let _ = check_16_token(
            SlabMatcher::Pairs8_16,
            0x7712_3456,
            34_000,
            33_000,
            33_000,
            231,
            21,
            &[(33_000, WINDOW + 1), (33_001, WINDOW + 1)],
            k6,
            &mut slab,
            (33_008, 65_860, 0),
        );
        for &klen in [3u32, 4].iter() {
            let _ = check_16_token(
                SlabMatcher::Pairs8_16,
                0x6666,
                400,
                128,
                128,
                80,
                20,
                &[(128, 48)],
                hash_factor(klen),
                &mut slab,
                (148, 65_857, 1),
            );
        }
        let (half, mut raw64, mut mix, mut unit) = (
            prng_bytes(0x1200_0000_0000_0011, WINDOW),
            Vec::<u8>::with_capacity(65_537),
            prng_bytes(0x1616_2026_0001, 98_304),
            0u64,
        );
        for _ in 0..2u64 {
            raw64.extend_from_slice(&half);
        }
        deflate_check_max(&raw64, 1, Some(39_999))?;
        raw64.push(half[0]);
        deflate_check_max(&raw64, 1, Some(39_999))?;
        while WINDOW + unit * 6 + 6 <= 65_536 {
            let (pos, w) = (WINDOW + unit * 6, unit & 255);
            let m6: [u8; 6] = [
                (unit >> 8) as u8,
                w as u8,
                ((w * 29 + 17) & 255) as u8,
                ((w * 53 + 97) & 255) as u8,
                ((w * 97 + 41) & 255) as u8,
                ((w * 131 + 23) & 255) as u8,
            ];
            for k in 0..m6.len() as u64 {
                mix[(pos + k) as usize] = m6[k as usize];
            }
            unit += 1;
        }
        for seg in 0..4u64 {
            for j in 0..4_096u64 {
                mix[(65_536 + seg * 8_192 + j) as usize] = (((j % 13) * 19 + 65) & 255) as u8;
            }
        }
        deflate_check_max(&mix, 1, Some(79_999))?;
        Ok(())
    });
}

#[test]
fn deflate_round_trips_deterministically_and_matches_scratch_and_zlib_parity() {
    fn run(seed: u64) -> TestResult {
        let (mut tape, mut sc, mut got, mut want) = (
            Tape::fresh(seed),
            CompressScratch::new(),
            Vec::<u8>::with_capacity(16_384),
            Vec::<u8>::with_capacity(16_384),
        );
        for _ in 0..80u64 {
            let (plain, lv) = (make_tape_payload(&mut tape, 8_192), tape.pick(10) as u8);
            assert_level_parity(&plain, lv, &mut sc, &mut got, &mut want)?;
            assert_zlib_parity(&plain, lv, &mut sc, &mut got, &mut want)?;
            if tape.pick(4) == 0 {
                let again = deflate_level(&plain, lv);
                assert!(&again == &deflate_level(&plain, lv));
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}
