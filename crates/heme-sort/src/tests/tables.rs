//! Upstream's contract tables, unchanged except for the program name.
use super::Kind::{self, Byte, Fold, Gen, Human, Month, Num, Version};
use crate::cli::{Check, Mode};
use std::cmp::Ordering::{self, Equal, Greater, Less};

pub const SHORT_MODE_CASES: [(&str, Mode); 6] = [
    ("-nr", Mode::Numeric),
    ("-g", Mode::General),
    ("-h", Mode::Human),
    ("-M", Mode::Month),
    ("-V", Mode::Version),
    ("-R", Mode::Random),
];

pub const SORT_WORD_CASES: [(&str, Mode); 6] = [
    ("--sort=numeric", Mode::Numeric),
    ("--sort=general-numeric", Mode::General),
    ("--sort=human-numeric", Mode::Human),
    ("--sort=month", Mode::Month),
    ("--sort=version", Mode::Version),
    ("--sort=random", Mode::Random),
];

pub const CHECK_MODE_CASES: [(&str, Check); 6] = [
    ("-c", Check::Diagnose),
    ("-C", Check::Quiet),
    ("--check", Check::Diagnose),
    ("--check=quiet", Check::Quiet),
    ("--check=silent", Check::Quiet),
    ("--check=diagnose-first", Check::Diagnose),
];

pub const BUF_SIZE_CASES: [(&str, u64); 5] = [
    ("1K", 1024),
    ("2M", 2_097_152),
    ("1G", 1_073_741_824),
    ("3", 3072),
    ("7b", 7),
];

pub const BUF_SIZE_ERRS: [(&str, &str); 3] = [
    ("1X", "invalid suffix in -S argument '1X'"),
    ("", "invalid -S argument ''"),
    ("12KB", "invalid suffix in -S argument '12KB'"),
];

pub const MAX_BATCH_CASES: [(u64, u64); 8] = [
    (0, 0),
    (6, 0),
    (7, 1),
    (8, 2),
    (10, 4),
    (21, 15),
    (22, 16),
    (1024, 1018),
];

pub const PARSE_ERRS_1: [(&str, &str); 23] = [
    ("--sort=bogus", "invalid argument 'bogus' for '--sort'"),
    ("--check=bogus", "invalid argument 'bogus' for '--check'"),
    ("--parallel=0", "number in parallel must be nonzero"),
    ("--parallel=x", "invalid --parallel argument 'x'"),
    (
        "--batch-size=1",
        "invalid --batch-size argument '1'\nhsort: minimum --batch-size argument is '2'",
    ),
    ("--batch-size=x", "invalid --batch-size argument 'x'"),
    (
        "--ver",
        "option '--ver' is ambiguous; possibilities: '--version-sort' '--version'",
    ),
    (
        "--i",
        "option '--i' is ambiguous; possibilities: '--ignore-leading-blanks' '--ignore-case' '--ignore-nonprinting'",
    ),
    (
        "-k0",
        "field number is zero: invalid field specification '0'",
    ),
    (
        "-k1.0",
        "character offset is zero: invalid field specification '1.0'",
    ),
    (
        "-k1x",
        "stray character in field spec: invalid field specification '1x'",
    ),
    (
        "-k1,",
        "invalid number after ',': invalid count at start of ''",
    ),
    (
        "-k1.",
        "invalid number after '.': invalid count at start of ''",
    ),
    (
        "-k1,0",
        "field number is zero: invalid field specification '1,0'",
    ),
    ("-k1,2ng", "options '-gn' are incompatible"),
    ("-k1,2Mg", "options '-gM' are incompatible"),
    ("-cC", "options '-cC' are incompatible"),
    ("-Y", "invalid option -- 'Y'"),
    ("--nope", "unrecognized option '--nope'"),
    ("--help=x", "option '--help' doesn't allow an argument"),
    ("-k", "option requires an argument -- 'k'"),
    ("-S", "option requires an argument -- 'S'"),
    ("--output", "option '--output' requires an argument"),
];

pub const PARSE_ERRS_2: [(&str, &str, &str); 7] = [
    ("-t", "", "empty tab"),
    ("-t", "ab", "multi-character tab 'ab'"),
    ("-t,", "-t;", "incompatible tabs"),
    ("-n", "-g", "options '-gn' are incompatible"),
    ("-M", "-V", "options '-MV' are incompatible"),
    ("-R", "-n", "options '-nR' are incompatible"),
    ("-M", "-d", "options '-dM' are incompatible"),
];

pub const PARSE_ERRS_3: [(&str, &str, &str, &str); 4] = [
    ("-c", "a", "b", "extra operand 'b' not allowed with -c"),
    ("-C", "a", "b", "extra operand 'b' not allowed with -C"),
    ("-C", "-o", "f", "options '-Co' are incompatible"),
    ("-c", "-o", "f", "options '-co' are incompatible"),
];

pub const CMP_ORDER_CASES: [(Kind, &str, &str, Ordering); 82] = [
    (Byte, "abc", "abd", Less),
    (Byte, "ab", "abc", Less),
    (Byte, "abc", "abc", Equal),
    (Byte, "b", "a", Greater),
    (Byte, "aaaaaaaa", "aaaaaaab", Less),
    (Fold, "a", "A", Equal),
    (Fold, "aB", "Ab", Equal),
    (Fold, "abc", "ABD", Less),
    (Num, "9", "10", Less),
    (Num, "10", "9", Greater),
    (Num, "1.5", "1.6", Less),
    (Num, "1.50", "1.5", Equal),
    (Num, "100", "99", Greater),
    (Num, "0", "-0", Equal),
    (Num, "-0.0", "0.000", Equal),
    (Num, "abc", "0", Equal),
    (Num, "+5", "0", Equal),
    (Num, "-", ".", Equal),
    (Num, "abc", "1", Less),
    (Num, "-2", "-1", Less),
    (Num, "-1", "0", Less),
    (Num, "-2.5", "-2.4", Less),
    (Num, "-1", "1", Less),
    (Gen, "abc", "nan", Less),
    (Gen, "nan", "-inf", Less),
    (Gen, "-inf", "-1", Less),
    (Gen, "-1", "0", Less),
    (Gen, "0", "1", Less),
    (Gen, "1", "inf", Less),
    (Gen, "Infinity", "inf", Equal),
    (Gen, "0x10", "16", Equal),
    (Gen, "0x1p4", "16", Equal),
    (Gen, "0x10", "0x11", Less),
    (Gen, "1e3", "1000", Equal),
    (Gen, "1e3", "1001", Less),
    (Gen, "0x", "0", Equal),
    (Gen, "-0", "0", Equal),
    (Gen, "NAN", "nan", Equal),
    (Gen, "9007199254740993", "9007199254740992", Greater),
    (Gen, "18446744073709551616", "18446744073709551617", Equal),
    (Gen, "1.000000000000000000054", "1", Equal),
    (Gen, "1.000000000000000000055", "1", Greater),
    (Gen, "1e500", "2e400", Greater),
    (Gen, "1e-4000", "0", Greater),
    (Gen, "0x1p-16445", "0", Greater),
    (Gen, "0x1p-16446", "-0", Equal),
    (Gen, "0x1.0000000000000001p-16446", "0", Equal),
    (Gen, "0x1.00000000000000001p-16446", "0", Greater),
    (Gen, "0x1p16384", "inf", Equal),
    (Gen, "-nan", "NaN", Less),
    (Gen, "nan(23)", "+NAN", Equal),
    (Human, "0", "1K", Less),
    (Human, "999", "1K", Less),
    (Human, "1K", "1M", Less),
    (Human, "1M", "1G", Less),
    (Human, "-1K", "-999", Less),
    (Human, "-1M", "-1K", Less),
    (Human, "1K", "1.5K", Less),
    (Human, "2k", "2K", Equal),
    (Human, "2K", "10K", Less),
    (Human, "1.5M", "1M", Greater),
    (Version, ".", "..", Less),
    (Version, "..", "a", Less),
    (Version, ".a", "a", Less),
    (Version, ".", ".", Equal),
    (Version, "a", ".", Greater),
    (Version, "a~", "a", Less),
    (Version, "a~~", "a~", Less),
    (Version, "a~", "a0", Less),
    (Version, "1.9", "1.10", Less),
    (Version, "file-1.2", "file-1.10", Less),
    (Version, "a1", "a01", Equal),
    (Version, "x2y", "x10y", Less),
    (Version, "a.tar", "a.tar.gz", Less),
    (Version, "a", "a.tar", Less),
    (Version, "a.tar.gz", "b.tar.gz", Less),
    (Version, "app-1.0", "app-1.0.1", Less),
    (Month, "JAN", "FEB", Less),
    (Month, "DEC", "JAN", Greater),
    (Month, "zzz", "JAN", Less),
    (Month, "dec", "nov", Greater),
    (Month, "January", "JAN", Equal),
];

pub const UNIT_LUT_PINS: [(u8, u8, u8); 15] = [
    (b'k', 1, 1),
    (b'K', 1, 1),
    (b'm', 0, 2),
    (b'M', 2, 2),
    (b'G', 3, 3),
    (b'T', 4, 4),
    (b'P', 5, 5),
    (b'E', 6, 6),
    (b'Z', 7, 7),
    (b'Y', 8, 8),
    (b'R', 9, 9),
    (b'Q', 10, 10),
    (0, 0, 0),
    (0xff, 0, 0),
    (b'x', 0, 0),
];

pub const VER_CODE_PINS: [(u8, u8); 5] =
    [(b'0', 0), (b'9', 0), (b'~', 5), (b'.', 174), (0xff, 255)];

pub const NUM_EXACT_CASES: [&str; 12] = [
    "0",
    "-0",
    "0.0",
    "-0.0000",
    "0.000000",
    "1",
    "01",
    "1.0000",
    "-1.0000",
    "42",
    "99999999999999",
    "-99999999999999",
];

pub const NUM_ORDERED_CASES: [&str; 14] = [
    "-100000000000000",
    "-99999999999999.99991",
    "-99999999999999.9999",
    "-1.0001",
    "-1.00001",
    "-1.0000",
    "-0.00001",
    "0",
    "0.00001",
    "1.0000",
    "1.00001",
    "1.0001",
    "99999999999999.9999",
    "100000000000000",
];

pub const NUM_FAST_CASES: [&str; 25] = [
    "",
    "-",
    "0",
    "-0",
    "7",
    "-42",
    "00000000",
    "99999999",
    "-99999999",
    "12345678",
    "123456789",
    "-1234567890",
    "99999999999999",
    "-9999999999999",
    "123456789012345",
    "1234567/",
    "1234567:",
    "1234567.",
    "1234567 ",
    "1234567a",
    "/1234567",
    "1234:678",
    " 12345678",
    "+12345678",
    "12345678.5",
];

pub const GEN_DEC_CASES: [&str; 12] = [
    "0",
    "0.0000000000000000000",
    "9999999999999999999",
    "18446744073709551615",
    "18446744073709551616",
    "1.18973149535723176502e4932",
    "3.36210314311209350626e-4932",
    "1e5000",
    "1e-5000",
    "0.5",
    "2.71828182845904523536",
    "3.14159265358979323846e-100",
];

pub const HUMAN_KEY_INPUTS: [&str; 22] = [
    "-999999999999999999Q",
    "-10E",
    "-2.5G",
    "-1.50001G",
    "-1.5G",
    "-1024M",
    "-10K",
    "-1k",
    "-0.0001",
    "-0.0",
    "0",
    "0.0000",
    "abc",
    "",
    "-",
    "  +5",
    "0.00001",
    "1023",
    "1k",
    "1K",
    "1.5M",
    "999999999999999999Q",
];

pub const MONTH_TOP3_CASES: [(u32, u8); 16] = [
    (0x4a_41_4e, 1),
    (0x6a_61_6e, 1),
    (0x46_45_42, 2),
    (0x4d_41_52, 3),
    (0x41_50_52, 4),
    (0x4d_41_59, 5),
    (0x4a_55_4e, 6),
    (0x4a_55_4c, 7),
    (0x41_55_47, 8),
    (0x53_45_50, 9),
    (0x4f_43_54, 10),
    (0x4e_4f_56, 11),
    (0x44_45_43, 12),
    (0xca_41_4e, 0),
    (0x2a_41_4e, 0),
    (0, 0),
];

pub const VERSION_0_CASES: [&str; 13] = [
    "",
    ".",
    "..",
    "...",
    ".a",
    ".tar.gz",
    "a.tar.gz",
    "pkg-001.2.3~rc1.tar.gz",
    "pkg-1.0.0.whl",
    "pkg-123456789012345678901234567890123456789012345678901234567890",
    "a0",
    "a0~",
    "v1.2.3.alpha.4",
];

pub const VERSION_ANCHOR_CASES: [&str; 12] = [
    "pkg00-12.34.567.tar.gz",
    "pkg00-12.34.567.tar",
    "pkg00-12.34.567",
    "pkg00-00.2~rc1.deb",
    "pkg00-001.2",
    "a.tar.gz",
    "a.tar-1.2",
    "a.tar.1",
    "a.tar..gz",
    ".hidden-1.2",
    "pkg00-1",
    "a",
];

pub const COPY_REV_LENS: [usize; 17] =
    [0, 1, 2, 3, 4, 7, 8, 15, 16, 31, 32, 33, 63, 64, 65, 96, 130];

pub const FOLD_EDGE_LENS: [usize; 12] = [0, 1, 2, 7, 8, 15, 16, 17, 31, 32, 33, 40];

pub const RADIX_1FLAG_CASES: [(&str, &str, &str); 8] = [
    ("-r", "b\na\nc\n", "c\nb\na\n"),
    ("-f", "B\na\nA\nb\n", "A\na\nB\nb\n"),
    ("-n", "10\n9\n100\n-2\n", "-2\n9\n10\n100\n"),
    ("-n", "5abc\n5\n4\n", "4\n5\n5abc\n"),
    (
        "-n",
        "1000000000000000000000000000000\n999999999999999999999999999999\n",
        "999999999999999999999999999999\n1000000000000000000000000000000\n",
    ),
    ("-k1,1", "b 2\nb 1\na 9\n", "a 9\nb 1\nb 2\n"),
    ("-k1,1r", "b 1\na 2\nc 3\n", "c 3\nb 1\na 2\n"),
    ("-k1,1", "b 1\na 1\nb 0\n", "a 1\nb 0\nb 1\n"),
];

pub const EXEC_1FLAG_CASES: [(&str, &str, &str); 10] = [
    ("--version", "", "hsort 0.1.1\n"),
    ("-c", "a\nb\nc\n", ""),
    ("-u", "b\na\na\n", "a\nb\n"),
    ("-z", "b\0a\0c\0", "a\0b\0c\0"),
    ("-k1,1", "b 1\na 1\nb 0\n", "a 1\nb 0\nb 1\n"),
    ("--sort=num", "11\n2", "2\n11\n"),
    (
        "-V",
        "1.10\na.tar.gz\n1.9\n..\na~\n.\na.tar\na\n",
        ".\n..\n1.9\n1.10\na~\na\na.tar\na.tar.gz\n",
    ),
    (
        "-nu",
        "20.00009b\n20.00001x\n20.00001y\n-1.00001\n-1.00009",
        "-1.00009\n-1.00001\n20.00001x\n20.00009b\n",
    ),
    (
        "-gu",
        "9007199254740993\n9007199254740992\n1e500\n2e400\n1e-500\n0\n",
        "0\n1e-500\n9007199254740992\n9007199254740993\n2e400\n1e500\n",
    ),
    (
        "-Vu",
        "a0\na\na01\na1\na0~\na~\na.x\na.tar.gz\n..\n.\n..a\n",
        ".\n..\n..a\na~\na0~\na0\na.tar.gz\na.x\na01\n",
    ),
];

pub const SEP_XOR_CASES: [(&str, u8, u8, u64); 5] = [
    (";:x\na;;:y\n", b'\n', b':', 0x3b00_0000_0000_0000),
    ("! x\n", b'\n', b' ', 0x2100_0000_0000_0000),
    ("}|x\n", b'\n', b'|', 0x7d00_0000_0000_0000),
    ("\u{8}\tx\n", b'\n', b'\t', 0x0800_0000_0000_0000),
    ("\u{b}\nx\0", 0, b'\n', 0x0b00_0000_0000_0000),
];

pub const ALL_MODES: [Mode; 7] = [
    Mode::Byte,
    Mode::Numeric,
    Mode::General,
    Mode::Human,
    Mode::Month,
    Mode::Version,
    Mode::Random,
];

pub const SEED_MONTHS: [&str; 14] = [
    "JAN", "feb", "Mar", "APR", "may", "JUN", "jul", "AUG", "sep", "OCT", "nov", "DEC", "January",
    "zzz",
];

pub const SEED_UNITS: [&str; 10] = ["", "k", "K", "m", "M", "G", "T", "P", "E", "Q"];

pub const SEED_GEN_TOKENS: [&str; 14] = [
    "0", "-0", "abc", "nan", "-nan", "NAN", "inf", "-inf", "Infinity", "0x10", "0x1p4", "0x",
    "1e3", "1.5e-2",
];

pub const SEED_VER_SUFFIXES: [&str; 6] = ["", ".tar", ".tar.gz", "~rc1", "~", ".1"];
