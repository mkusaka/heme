//! `pkg/zstd/zstd_tests.blood`.
#[allow(unused_imports)]
use super::tests_zstd_decode_audit::*;
#[allow(unused_imports)]
use super::tests_zstd_dict::*;
use super::*;

/// External-judge adapter: zstd_judge <compress|decompress> <input> <output>.
/// It is built only for interoperability checks; the codec itself has no host capabilities.
pub fn main() -> u8 {
    {
        match 'try_1: {
            let mode = rt::sys::env::arg(0).unwrap_or_default();
            let input_path = rt::sys::env::arg(1).unwrap_or_default();
            let output_path = rt::sys::env::arg(2).unwrap_or_default();
            let bytes = match rt::sys::fs::read(&input_path) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(rt::OneOf2::B(e)),
            };
            let output = if mode == "compress" {
                compress(&bytes)
            } else {
                match decompress(&bytes, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                }
            };
            match rt::sys::fs::write(&output_path, &output) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(rt::OneOf2::B(e)),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::A(Error::BadMagic)) => {
                rt::sys::stdio::eprintln("BadMagic");
                1
            }
            Err(rt::OneOf2::A(Error::Corrupt)) => {
                rt::sys::stdio::eprintln("Corrupt");
                1
            }
            Err(rt::OneOf2::A(Error::OutputTooLarge)) => {
                rt::sys::stdio::eprintln("OutputTooLarge");
                1
            }
            Err(rt::OneOf2::A(Error::UnsupportedDict)) => {
                rt::sys::stdio::eprintln("UnsupportedDict");
                1
            }
            Err(rt::OneOf2::A(Error::DictMismatch)) => {
                rt::sys::stdio::eprintln("DictMismatch");
                1
            }
            Err(rt::OneOf2::A(Error::WindowTooLarge)) => {
                rt::sys::stdio::eprintln("WindowTooLarge");
                1
            }
            Err(rt::OneOf2::A(Error::ChecksumMismatch)) => {
                rt::sys::stdio::eprintln("ChecksumMismatch");
                1
            }
            Err(rt::OneOf2::A(Error::Truncated)) => {
                rt::sys::stdio::eprintln("Truncated");
                1
            }
            Err(rt::OneOf2::B(IoError { .. })) => {
                rt::sys::stdio::eprintln("IoError");
                2
            }
        }
    }
}

// Fixtures, budgets and helpers
pub(crate) const Z155_SEQ_HEX: &str = "28b52ffd04686500003068656c6c6f200100314a11a2ed1e0c";

pub(crate) const Z155_L3_HEX: &str = "28b52ffd642f02dd0400a2451319806b3a5a385028069d24d6c1b8b7dc52ca24fac6f2138d4a07475384f7ddbfeb4e4efb604a867e27960f42e8bc434b7bdd4753abd28429a10bd2460781264c017718152c4815128685a28843202020230928a80e0cf08802e210011e36405c23804704108700f061ffe09a7f1edbaf03ed7facd1788281fc9865b89908ff78922bc60813b78810e384895b1151c718084b3d502b9f70c239cdc0b0";

pub(crate) const CONST_DEC_FRAME: [u8; 31] = [
    0x28, 0xb5, 0x2f, 0xfd, 0x00, 0x58, 0xb5, 0x00, 0x00, 0x68, 0x61, 0x62, 0x63, 0x31, 0x32, 0x33,
    0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x30, 0x02, 0x00, 0x28, 0x9b, 0x14, 0x39, 0xb8, 0x21,
];

pub(crate) const BAD_MAGIC_HEX: &str = "00000000";

pub(crate) const DICT_FRAME_HEX: &str = "28b52ffd210100010000";

pub(crate) const WIN31_A_HEX: &str = "28b52ffd00a809000041";

pub(crate) const WIN41_A_HEX: &str = "28b52ffd00ff09000041";

pub(crate) const ZERO_OFF_HEX: &str = "28b52ffd00003d000000015400010003";

pub(crate) const XF_SEQ_HEX: &str =
    "28b52ffd00005500001861626301540302000628b52ffd00003d00001861626301fc06";

pub(crate) const XF_HUFF_HEX: &str = "28b52ffd00003d000022c0008010050028b52ffd00002d00002340000500";

pub(crate) const RLE_128K_HEX: &str = "28b52ffd005003001041";

pub(crate) const EMPTY_RAW_HEX: &str = "28b52ffd0000010000";

pub(crate) const PREDEF_LL_COUNTS: [i64; 36] = [
    4, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 2, 1, 1, 1, 1, 1,
    -1, -1, -1, -1,
];

pub(crate) const PREDEF_OF_COUNTS: [i64; 29] = [
    1, 1, 1, 1, 1, 1, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, -1, -1, -1, -1, -1,
];

pub(crate) const PREDEF_ML_COUNTS: [i64; 53] = [
    1, 4, 3, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, -1, -1, -1, -1, -1, -1, -1,
];

pub(crate) const PREFIX4: [u8; 4] = [0xde, 0xad, 0xbe, 0xef];

pub(crate) const SOURCE_LINE: &str = "fn add(a: u64, b: u64) -> u64 { a + b }\n";

#[derive(Clone, Debug)]
pub(crate) struct ErrShow {
    pub(crate) err: Error,
    pub(crate) name: &'static str,
}

pub(crate) const ERROR_NAMES: [ErrShow; 8] = [
    ErrShow {
        err: Error::BadMagic,
        name: "Error.BadMagic",
    },
    ErrShow {
        err: Error::Corrupt,
        name: "Error.Corrupt",
    },
    ErrShow {
        err: Error::OutputTooLarge,
        name: "Error.OutputTooLarge",
    },
    ErrShow {
        err: Error::UnsupportedDict,
        name: "Error.UnsupportedDict",
    },
    ErrShow {
        err: Error::DictMismatch,
        name: "Error.DictMismatch",
    },
    ErrShow {
        err: Error::WindowTooLarge,
        name: "Error.WindowTooLarge",
    },
    ErrShow {
        err: Error::ChecksumMismatch,
        name: "Error.ChecksumMismatch",
    },
    ErrShow {
        err: Error::Truncated,
        name: "Error.Truncated",
    },
];

#[derive(Clone, Debug)]
pub(crate) struct ErrVec {
    pub(crate) label: &'static str,
    pub(crate) wire_hex: &'static str,
    pub(crate) max_out: u64,
    pub(crate) want: Error,
}

pub(crate) const REJECT_VECTORS: [ErrVec; 16] = [
    ErrVec {
        label: "bad magic",
        wire_hex: BAD_MAGIC_HEX,
        max_out: 64,
        want: Error::BadMagic,
    },
    ErrVec {
        label: "short magic",
        wire_hex: "000000",
        max_out: 64,
        want: Error::Truncated,
    },
    ErrVec {
        label: "unsupported dict",
        wire_hex: DICT_FRAME_HEX,
        max_out: 64,
        want: Error::UnsupportedDict,
    },
    ErrVec {
        label: "reserved desc bit",
        wire_hex: "28b52ffd2800010000",
        max_out: 64,
        want: Error::Corrupt,
    },
    ErrVec {
        label: "reserved block type",
        wire_hex: "28b52ffd0000070000",
        max_out: 64,
        want: Error::Corrupt,
    },
    ErrVec {
        label: "reserved modes 1",
        wire_hex: "28b52ffd000025000000010101",
        max_out: 64,
        want: Error::Corrupt,
    },
    ErrVec {
        label: "reserved modes 2",
        wire_hex: "28b52ffd000025000000010201",
        max_out: 64,
        want: Error::Corrupt,
    },
    ErrVec {
        label: "reserved modes 3",
        wire_hex: "28b52ffd000025000000010301",
        max_out: 64,
        want: Error::Corrupt,
    },
    ErrVec {
        label: "skippable u32 max",
        wire_hex: "502a4d18ffffffff00",
        max_out: 64,
        want: Error::Truncated,
    },
    ErrVec {
        label: "window log 41",
        wire_hex: WIN41_A_HEX,
        max_out: DEFAULT_MAX_OUT,
        want: Error::Corrupt,
    },
    ErrVec {
        label: "seq trailing bit",
        wire_hex: "28b52ffd00005500001861626301540302000c",
        max_out: 1_024,
        want: Error::Corrupt,
    },
    ErrVec {
        label: "huff 4-stream sz 4",
        wire_hex: "28b52ffd000085000046000380100100010001000203020300",
        max_out: 1_024,
        want: Error::Corrupt,
    },
    ErrVec {
        label: "huff 4-stream sz 5",
        wire_hex: "28b52ffd000085000056000380100100010001000404040100",
        max_out: 1_024,
        want: Error::Corrupt,
    },
    ErrVec {
        label: "cross-frame seq reuse",
        wire_hex: XF_SEQ_HEX,
        max_out: 1_024,
        want: Error::Corrupt,
    },
    ErrVec {
        label: "cross-frame huff reuse",
        wire_hex: XF_HUFF_HEX,
        max_out: 1_024,
        want: Error::Corrupt,
    },
    ErrVec {
        label: "truncated checksum",
        wire_hex: "28b52ffd240001000099e9d8",
        max_out: 64,
        want: Error::Truncated,
    },
];

pub(crate) const MALFORMED_ENTROPY_HEX: [&str; 5] = [
    "00015424000001",
    "0001800f",
    "0001fc01",
    "00015400000000",
    "12c00080f00100",
];

pub(crate) const BAD_HUFF_HEX: [(&str, &str, Error); 7] = [
    ("huff empty", "", Error::Truncated),
    ("huff trunc direct", "80", Error::Truncated),
    ("huff weight 12", "80c0", Error::Corrupt),
    ("huff total 0", "8000", Error::Corrupt),
    ("huff weight 2", "8020", Error::Corrupt),
    ("huff non-pow2", "821300", Error::Corrupt),
    ("huff fse trunc", "01", Error::Truncated),
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct RepStep {
    pub(crate) ov: u64,
    pub(crate) ll: u64,
    pub(crate) out: u64,
    pub(crate) r0: u64,
    pub(crate) r1: u64,
    pub(crate) r2: u64,
}

pub(crate) const REP_STEPS: [RepStep; 8] = [
    RepStep {
        ov: 1,
        ll: 5,
        out: 10,
        r0: 10,
        r1: 20,
        r2: 30,
    },
    RepStep {
        ov: 2,
        ll: 5,
        out: 20,
        r0: 20,
        r1: 10,
        r2: 30,
    },
    RepStep {
        ov: 3,
        ll: 5,
        out: 30,
        r0: 30,
        r1: 20,
        r2: 10,
    },
    RepStep {
        ov: 1,
        ll: 0,
        out: 20,
        r0: 20,
        r1: 30,
        r2: 10,
    },
    RepStep {
        ov: 2,
        ll: 0,
        out: 10,
        r0: 10,
        r1: 20,
        r2: 30,
    },
    RepStep {
        ov: 3,
        ll: 0,
        out: 9,
        r0: 9,
        r1: 10,
        r2: 20,
    },
    RepStep {
        ov: 4,
        ll: 2,
        out: 1,
        r0: 1,
        r1: 9,
        r2: 10,
    },
    RepStep {
        ov: 3,
        ll: 0,
        out: 0,
        r0: 0,
        r1: 1,
        r2: 9,
    },
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct EachLast {
    pub(crate) each: u64,
    pub(crate) last_n: u64,
}

pub(crate) const HUFF4_SMALL: [EachLast; 10] = [
    EachLast { each: 8, last_n: 1 },
    EachLast {
        each: 16,
        last_n: 2,
    },
    EachLast {
        each: 24,
        last_n: 3,
    },
    EachLast {
        each: 40,
        last_n: 4,
    },
    EachLast {
        each: 64,
        last_n: 5,
    },
    EachLast {
        each: 120,
        last_n: 7,
    },
    EachLast {
        each: 127,
        last_n: 8,
    },
    EachLast {
        each: 128,
        last_n: 120,
    },
    EachLast {
        each: 136,
        last_n: 127,
    },
    EachLast {
        each: 200,
        last_n: 199,
    },
];

pub(crate) const HUFF4_PAD8: [EachLast; 10] = [
    EachLast {
        each: 120,
        last_n: 120,
    },
    EachLast {
        each: 121,
        last_n: 8,
    },
    EachLast {
        each: 122,
        last_n: 9,
    },
    EachLast {
        each: 123,
        last_n: 12,
    },
    EachLast {
        each: 124,
        last_n: 13,
    },
    EachLast {
        each: 125,
        last_n: 14,
    },
    EachLast {
        each: 127,
        last_n: 127,
    },
    EachLast {
        each: 128,
        last_n: 128,
    },
    EachLast {
        each: 136,
        last_n: 133,
    },
    EachLast {
        each: 200,
        last_n: 197,
    },
];

pub(crate) const HUFF4_U5: [EachLast; 10] = [
    EachLast {
        each: 300,
        last_n: 24,
    },
    EachLast {
        each: 350,
        last_n: 25,
    },
    EachLast {
        each: 351,
        last_n: 26,
    },
    EachLast {
        each: 352,
        last_n: 27,
    },
    EachLast {
        each: 353,
        last_n: 50,
    },
    EachLast {
        each: 400,
        last_n: 51,
    },
    EachLast {
        each: 401,
        last_n: 75,
    },
    EachLast {
        each: 512,
        last_n: 352,
    },
    EachLast {
        each: 600,
        last_n: 599,
    },
    EachLast {
        each: 700,
        last_n: 700,
    },
];

pub(crate) fn budget_zstd_decompress_scratch(
    input: &[u8],
    max_out: u64,
    scratch: &mut DecompressScratch,
    out: &mut Vec<u8>,
) -> Result<u64, Error> {
    let _budget = AllocBudget::new(0);
    decompress_with_scratch_into(input, max_out, scratch, out)
}

pub(crate) fn budget_zstd_compress_scratch(
    input: &[u8],
    scratch: &mut CompressScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let _budget = AllocBudget::new(0);
    compress_with_scratch_into(input, scratch, out)
}

pub(crate) fn budget_zstd_encoder_reset_encode(
    enc: &mut Encoder,
    input: &[u8],
    out: &mut Vec<u8>,
) -> Result<(), EncodeError> {
    let _budget = AllocBudget::new(0);
    enc.reset();
    enc.push(input, out);
    enc.finish_reuse(out)
}

pub(crate) fn const_zstd_decompress_probe() -> u64 {
    let mut frame: Vec<u8> = Vec::new();
    for &b in CONST_DEC_FRAME.iter() {
        frame.push(b);
    }
    let out: Vec<u8> = match decompress(&frame, 1_024) {
        Ok(v) => v,
        Err(Error::BadMagic) => return 10,
        Err(Error::Corrupt) => return 11,
        Err(Error::OutputTooLarge) => return 12,
        Err(Error::UnsupportedDict) => return 13,
        Err(Error::DictMismatch) => return 16,
        Err(Error::WindowTooLarge) => return 17,
        Err(Error::ChecksumMismatch) => return 14,
        Err(Error::Truncated) => return 15,
    };
    if out.len() != 190 {
        return 1;
    }
    if out[0] != b'a' || out[18] != b'0' || out[19] != b'a' || out[189] != b'0' {
        return 2;
    }
    0
}

pub(crate) static ZSTD_CONST_DECOMPRESS_PROBE: std::sync::LazyLock<u64> =
    std::sync::LazyLock::new(|| const_zstd_decompress_probe());

pub(crate) fn const_roundtrip_ok(src: &[u8]) -> bool {
    let wire: Vec<u8> = compress(src);
    let back: Vec<u8> = match decompress(&wire, src.len() as u64 + 64) {
        Ok(v) => v,
        Err(Error::Corrupt) => return false,
        Err(Error::BadMagic) => return false,
        Err(Error::Truncated) => return false,
        Err(Error::OutputTooLarge) => return false,
        Err(Error::UnsupportedDict) => return false,
        Err(Error::DictMismatch) => return false,
        Err(Error::WindowTooLarge) => return false,
        Err(Error::ChecksumMismatch) => return false,
    };
    if back.len() != src.len() {
        return false;
    }
    for i in 0..src.len() as u64 {
        if back[i as usize] != src[i as usize] {
            return false;
        }
    }
    true
}

pub(crate) fn const_zstd_compress_probe() -> u64 {
    let empty: &[u8] = &[];
    if !const_roundtrip_ok(empty) {
        return 1;
    }
    let short4: [u8; 4] = [0x41, 0x42, 0x43, 0x44];
    if !const_roundtrip_ok(&short4) {
        return 2;
    }
    let typ32: [u8; 32] = [
        50, 48, 50, 54, 45, 49, 50, 45, 49, 56, 84, 48, 48, 58, 48, 48, 58, 48, 48, 90, 32, 73, 78,
        70, 79, 32, 115, 118, 99, 61, 97, 112,
    ];
    if !const_roundtrip_ok(&typ32) {
        return 3;
    }
    let rle: Vec<u8> = vec![0x5a; 256];
    if !const_roundtrip_ok(&rle) {
        return 4;
    }
    let pat: [u8; 19] = [
        97, 98, 99, 97, 98, 99, 97, 98, 99, 49, 50, 51, 52, 53, 54, 55, 56, 57, 48,
    ];
    let mut rep: Vec<u8> = Vec::with_capacity(190);
    for _ in 0u64..10 {
        for &b in pat.iter() {
            rep.push(b);
        }
    }
    if !const_roundtrip_ok(&rep) {
        return 5;
    }
    0
}

pub(crate) static ZSTD_CONST_COMPRESS_PROBE: std::sync::LazyLock<u64> =
    std::sync::LazyLock::new(|| const_zstd_compress_probe());

pub(crate) fn hex(s: &str) -> Vec<u8> {
    match rt::enc::hex_decode_vec(s) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "{}", rt::text(&[&"invalid hex fixture: ", &s]));
            Vec::new()
        }
    }
}

pub(crate) fn expect_err(label: &str, got: Option<Error>, want: Error) {
    match got {
        Some(err) => {
            if err != want {
                rt::assert_text(&label, &rt::shown_text(&err), &rt::shown_text(&want));
            }
        }
        None => rt::assert_text(&label, &"Ok", &rt::shown_text(&want)),
    }
}

pub(crate) fn fse_read_err(
    src: &[u8],
    max_sym: u64,
    max_log: u64,
    out: &mut [i16; 64],
) -> Option<Error> {
    let mut at: u64 = 0;
    fse_read_counts_i16(src, &mut at, max_sym, max_log, out).err()
}

pub(crate) fn lits_err(src: &[u8], lbuf: &mut Vec<u8>) -> Option<Error> {
    let (mut tbl, mut at) = (fresh_huff(), 0u64);
    literals(src, &mut at, BLOCK_MAX, BLOCK_MAX, &mut tbl, lbuf).err()
}

pub(crate) fn assert_dec_eq(wire: &[u8], max_out: u64, want: &[u8]) -> Result<(), Error> {
    assert!(&decompress(wire, max_out)? == want);
    Ok(())
}

pub(crate) fn assert_scratch_eq(
    wire: &[u8],
    max_out: u64,
    want: &[u8],
    scratch: &mut DecompressScratch,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    out.clear();
    assert_eq!(
        decompress_with_scratch_into(wire, max_out, scratch, out)?,
        want.len() as u64
    );
    assert!(out == want);
    Ok(())
}

/// Decodes `wire` into `out` pre-filled with `pre`, asserting bounded appended length or exact rollback on error.
pub(crate) fn assert_scratch_no_corrupt(
    wire: &[u8],
    cap: u64,
    pre: &[u8],
    scratch: &mut DecompressScratch,
    out: &mut Vec<u8>,
) {
    copy_into_u8(pre, out);
    match decompress_with_scratch_into(wire, cap, scratch, out) {
        Ok(w) => {
            assert!(w <= cap);
            assert_eq!(out.len() as u64, pre.len() as u64 + w);
            assert!(&out[..pre.len()] == pre);
        }
        Err(_) => {
            assert!(out == pre);
        }
    }
}

pub(crate) fn assert_appended(got: &[u8], prefix: &[u8], body: &[u8]) {
    assert_eq!(got.len() as u64, prefix.len() as u64 + body.len() as u64);
    assert!(&got[..prefix.len()] == prefix);
    assert!(&got[prefix.len()..got.len()] == body);
}

pub(crate) fn assert_stream_eq(
    wire: &[u8],
    chunk: u64,
    opts: DecodeOptions,
    want: &[u8],
    want_frames: u64,
) -> Result<(), Error> {
    let (got, total, frames) = stream_decode_probe(wire, chunk, opts)?;
    assert!(&got == want);
    assert_eq!(total, want.len() as u64);
    assert_eq!(frames, want_frames);
    Ok(())
}

pub(crate) fn assert_roundtrip(input: &[u8]) -> Result<(), Error> {
    let encoded = compress(input);
    assert_dec_eq(&encoded, DEFAULT_MAX_OUT, input)
}

pub(crate) fn fresh_huff() -> Huff {
    Huff {
        log: 0,
        rows: Vec::new(),
        rows2: Vec::new(),
        has_rows2: false,
    }
}

pub(crate) fn fresh_fse_triple() -> FseTriple {
    FseTriple {
        ll: fse_table_new(),
        of: fse_table_new(),
        ml: fse_table_new(),
    }
}

pub(crate) fn predef_fse_triple() -> FseTriple {
    FseTriple {
        ll: PREDEF_ENC_LL,
        of: PREDEF_ENC_OF,
        ml: PREDEF_ENC_ML,
    }
}

pub(crate) fn expect_dec_errs(rows: &[(Str, &[u8], u64, Error)]) {
    for (label, wire, cap, want) in rows.iter() {
        expect_err(label, decompress(wire, *cap).err(), *want);
    }
}

pub(crate) fn expect_stream_errs(rows: &[(Str, &[u8], Error)]) {
    for (label, wire, want) in rows.iter() {
        expect_err(
            label,
            stream_err(
                wire,
                DecodeOptions {
                    max_out: DEFAULT_MAX_OUT,
                    max_window: 8_388_608,
                    reject_large_window: false,
                },
            ),
            *want,
        );
    }
}

pub(crate) fn set_entries<T: Copy>(dst: &mut [T], pairs: &[(u64, T)]) {
    for &(i, v) in pairs.iter() {
        dst[i as usize] = v;
    }
}

pub(crate) fn copy_into_u8(src: &[u8], dst: &mut Vec<u8>) {
    dst.clear();
    dst.extend_from_slice(src);
}

pub(crate) fn encode_one(input: &[u8], opts: EncodeOptions) -> Result<Vec<u8>, EncodeError> {
    let (mut enc, mut out) = (Encoder::with_options(opts), Vec::new());
    enc.push(input, &mut out);
    enc.finish(&mut out)?;
    Ok(out)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ErrWant {
    Any,
    Exactly(Error),
}

pub(crate) fn assert_scratch_pfx_err(
    label: &str,
    wire: &[u8],
    cap: u64,
    pre: &[u8],
    want: ErrWant,
    scratch: &mut DecompressScratch,
    out: &mut Vec<u8>,
) {
    copy_into_u8(pre, out);
    let got = decompress_with_scratch_into(wire, cap, scratch, out).err();
    match want {
        ErrWant::Exactly(w) => expect_err(label, got, w),
        ErrWant::Any => assert!(matches!(got, Some(_)), "{}", label),
    }
    assert!(out == pre);
}

pub(crate) fn concat(parts: &[&[u8]]) -> Vec<u8> {
    let mut total: u64 = 0;
    for &part in parts.iter() {
        total += part.len() as u64;
    }
    let mut out: Vec<u8> = Vec::<u8>::with_capacity(total as usize);
    for &part in parts.iter() {
        out.extend_from_slice(part);
    }
    out
}

pub(crate) fn push_block(out: &mut Vec<u8>, hdr: u64, body: &[u8]) {
    put(out, hdr, 3);
    out.extend_from_slice(body);
}

pub(crate) fn push_fuzz_lits(rng: &mut u64, n: u64, lits: &mut Vec<u8>, expected: &mut Vec<u8>) {
    for _ in 0..n {
        *rng = zstd_fuzz_step(*rng);
        let b = (*rng >> 56) as u8;
        lits.push(b);
        expected.push(b);
    }
}

pub(crate) fn zero_padded(base: &[u8], zeros: u64) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::<u8>::with_capacity((base.len() as u64 + zeros) as usize);
    out.extend_from_slice(base);
    for _ in 0..zeros {
        out.push(0);
    }
    out
}

pub(crate) fn flipped_last(src: &[u8], mask: u8) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::<u8>::with_capacity(src.len());
    out.extend_from_slice(src);
    let last = out.len() as u64 - 1;
    out[last as usize] ^= mask;
    out
}

pub(crate) fn zstd_fuzz_step(s: u64) -> u64 {
    s.wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407)
}

pub(crate) fn xs_next(s: u64) -> u64 {
    let x = s ^ (s << 13);
    let y = x ^ (x >> 7);
    y ^ (y << 17)
}

pub(crate) fn xorshift_bytes(n: u64, seed: u64) -> Vec<u8> {
    let (mut out, mut st) = (Vec::<u8>::with_capacity(n as usize), seed);
    for _ in 0..n {
        st = xs_next(st);
        out.push((st & 255) as u8);
    }
    out
}

pub(crate) fn noise_bytes(n: u64) -> Vec<u8> {
    let (mut out, mut state) = (Vec::<u8>::with_capacity(n as usize), 17u64);
    for _ in 0..n {
        state = (state * 48_271) % 2_147_483_647;
        out.push((state & 255) as u8);
    }
    out
}

pub(crate) fn repeat_unit(unit: &[u8], count: u64) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::<u8>::with_capacity((unit.len() as u64 * count) as usize);
    for _ in 0..count {
        out.extend_from_slice(unit);
    }
    out
}

pub(crate) fn text_lines(lines: u64) -> Vec<u8> {
    repeat_unit(SOURCE_LINE.as_bytes(), lines)
}

pub(crate) fn cycle_bytes(unit: &str, n: u64) -> Vec<u8> {
    let (mut out, ulen) = (Vec::<u8>::with_capacity(n as usize), unit.len() as u64);
    for i in 0..n {
        out.push(unit.as_bytes()[(i % ulen) as usize]);
    }
    out
}

pub(crate) fn push_repeat_bytes(out: &mut Vec<u8>, dist: u64, count: u64) {
    let base = out.len() as u64 - dist;
    for j in 0..count {
        out.push(out[(base + j) as usize]);
    }
}

pub(crate) fn skippable_frame_tag(tag: u64, body: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::<u8>::with_capacity(8 + body.len());
    put(&mut out, SKIPPABLE_MAGIC_MIN + (tag & 15), 4);
    put(&mut out, body.len() as u64, 4);
    out.extend_from_slice(body);
    out
}

/// Builds an `n`-byte block of 256 distinct 4-byte tokens interleaved pseudo-randomly so almost
/// every match past the 1 KiB seed has length 4 (exercising `seq_buf` growth past 4096).
pub(crate) fn dense_4byte_match_block(n: u64) -> Vec<u8> {
    let (mut out, mut st, mut chunk) = (
        Vec::<u8>::with_capacity(n as usize),
        0x9e37_79b9_7f4a_7c15u64,
        0u64,
    );
    while (out.len() as u64) < n {
        let idx: u64 = if chunk < 256 {
            chunk
        } else {
            st = xs_next(st);
            (st >> 24) & 255
        };
        let tok: [u8; 4] = [
            idx as u8,
            ((idx * 37 + 11) & 255) as u8,
            ((idx * 91 + 53) & 255) as u8,
            ((idx * 173 + 97) & 255) as u8,
        ];
        for &b in tok.iter() {
            if (out.len() as u64) < n {
                out.push(b);
            }
        }
        chunk += 1;
    }
    out
}

/// Builds a match of exactly `l` bytes after 96 deterministic bytes, broken by one flipped byte and a 40-byte tail.
pub(crate) fn match_of(l: u64) -> Vec<u8> {
    let (mut src, mut x) = (Vec::<u8>::with_capacity((137 + l) as usize), 1u64);
    for _ in 0u64..96 {
        x = (x * 48_271) % 2_147_483_647;
        src.push(((x >> 16) & 255) as u8);
    }
    for i in 0..l {
        src.push(src[i as usize]);
    }
    src.push(src[l as usize] ^ 0x5a);
    for i in 0u64..40 {
        src.push((70 + i) as u8);
    }
    src
}

/// Builds a 128 KiB-window frame (`wd = 0x38`) of raw blocks.
pub(crate) fn make_raw_blocks_frame(sizes: &[u64], mult: u64, add: u64) -> (Vec<u8>, Vec<u8>) {
    let mut total: u64 = 0;
    for &sz in sizes.iter() {
        total += sz;
    }
    let payload: Vec<u8> = (0..total)
        .map(|i| ((i * mult + add) & 255) as u8)
        .collect::<Vec<_>>();
    let mut wire: Vec<u8> = Vec::<u8>::with_capacity((total + 6 + sizes.len() as u64 * 3) as usize);
    put(&mut wire, FRAME_MAGIC, 4);
    wire.extend_from_slice(&[0x00, 0x38]);
    let (pv, mut at) = (&payload[..], 0u64);
    for bi in 0..sizes.len() as u64 {
        let sz = sizes[bi as usize];
        push_block(
            &mut wire,
            (sz << 3) | (if bi + 1 == sizes.len() as u64 { 1 } else { 0 }),
            &pv[at as usize..(at + sz) as usize],
        );
        at += sz;
    }
    (wire, payload)
}

/// Appends the trailing RFC 8878 reverse-bitstream sentinel `1` bit and flushes remaining bits.
pub(crate) fn fwd_finish_sentinel(dst: &mut Vec<u8>, fb: &mut FwdBits) {
    fwd_put(dst, fb, 1, 1);
    fwd_flush(dst, fb);
}

pub(crate) fn push_raw_lits_hdr(out: &mut Vec<u8>, lits_len: u64) {
    let (word, width) = lit_header(0, lits_len);
    put(out, word, width);
}

/// Appends an RFC 8878 sequence count (`1 <= count < 0x7f00`).
pub(crate) fn push_seq_count(out: &mut Vec<u8>, count: u64) {
    if count < 128 {
        out.push(count as u8);
    } else {
        out.extend_from_slice(&[(128 + (count >> 8)) as u8, (count & 255) as u8]);
    }
}

pub(crate) fn wrap_two_block_single(seed: &[u8], payload: &[u8], content_size: u64) -> Vec<u8> {
    let mut frame: Vec<u8> = vec![0x28, 0xb5, 0x2f, 0xfd, 0xa0];
    put(&mut frame, content_size, 4);
    push_block(&mut frame, (seed.len() as u64) << 3, seed);
    push_block(&mut frame, ((payload.len() as u64) << 3) | 5, payload);
    frame
}

/// Builds a compressed-block payload with raw `lits` and an RLE-mode sequence header (`0x54`).
pub(crate) fn build_rle_seq_payload(
    lits: &[u8],
    count: u64,
    lc: u64,
    oc: u64,
    mc: u64,
    stream: &[u8],
) -> Vec<u8> {
    let mut payload: Vec<u8> = Vec::<u8>::with_capacity(lits.len() + stream.len() + 10);
    push_raw_lits_hdr(&mut payload, lits.len() as u64);
    payload.extend_from_slice(lits);
    push_seq_count(&mut payload, count);
    payload.extend_from_slice(&[0x54, lc as u8, oc as u8, mc as u8]);
    payload.extend_from_slice(stream);
    payload
}

/// Resolves one RFC 8878 §3.1.1.5 offset value independently of production `resolve_offset_branchless`.
pub(crate) fn step_repeat_offset(
    ov: u64,
    ll: u64,
    r0: &mut u64,
    r1: &mut u64,
    r2: &mut u64,
) -> u64 {
    if ov >= 4 {
        let d = ov - 3;
        *r2 = *r1;
        *r1 = *r0;
        *r0 = d;
        return d;
    }
    if ll > 0 {
        if ov == 1 {
            return *r0;
        }
        let d = if ov == 2 { *r1 } else { *r2 };
        if ov == 3 {
            *r2 = *r1;
        }
        *r1 = *r0;
        *r0 = d;
        return d;
    }
    let d = if ov == 1 {
        *r1
    } else if ov == 2 {
        *r2
    } else {
        *r0 - 1
    };
    if ov >= 2 {
        *r2 = *r1;
    }
    *r1 = *r0;
    *r0 = d;
    d
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FcsMode {
    Omit,
    Emit,
}

pub(crate) fn make_rle_seq_frame(
    seed: &[u8],
    distance: u64,
    ml: u64,
    tail_lit: &[u8],
    fcs: FcsMode,
) -> Vec<u8> {
    let (total, lc, ov, mc) = (
        seed.len() as u64 + ml + tail_lit.len() as u64,
        ll_code(seed.len() as u64),
        distance + 3,
        ml_code(ml),
    );
    let (oc, mut sbytes, mut fb) = (log2(ov), Vec::new(), FwdBits { bits: 0, used: 0 });
    fwd_put(
        &mut sbytes,
        &mut fb,
        seed.len() as u64 - LL_BASE[lc as usize],
        LL_BITS[lc as usize],
    );
    fwd_put(
        &mut sbytes,
        &mut fb,
        ml - ML_BASE[mc as usize],
        ML_BITS[mc as usize],
    );
    fwd_put(&mut sbytes, &mut fb, ov - (1u64 << oc), oc);
    fwd_finish_sentinel(&mut sbytes, &mut fb);
    let lits = concat(&[seed, tail_lit]);
    let payload = build_rle_seq_payload(&lits, 1, lc, oc, mc, &sbytes);
    let mut frame: Vec<u8> = Vec::<u8>::with_capacity(payload.len() + 14);
    put(&mut frame, FRAME_MAGIC, 4);
    if matches!(fcs, FcsMode::Emit) {
        if (payload.len() as u64) <= total {
            frame.push(0xa0);
        } else {
            frame.extend_from_slice(&[0x80, 0x10]);
        }
        put(&mut frame, total, 4);
    } else {
        frame.extend_from_slice(&[0x00, 0x10]);
    }
    push_block(&mut frame, ((payload.len() as u64) << 3) | 5, &payload);
    frame
}

/// Builds a two-block single-segment frame (raw `seed` + RLE-mode compressed block) with fixed `(ll, ml, oc)`
/// and per-sequence offsets.
pub(crate) fn make_multi_rle_seq_frame(
    seed: &[u8],
    ll: u64,
    ml: u64,
    oc: u64,
    off_vals: &[u64],
    tail_lit: &[u8],
) -> (Vec<u8>, Vec<u8>, u64) {
    let count = off_vals.len() as u64;
    let (mut expected, mut lits): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
    expected.extend_from_slice(seed);
    let (mut r0, mut r1, mut r2, mut rng): (u64, u64, u64, u64) =
        (1, 4, 8, 0x55aa_1357_9bdf_2468 ^ (oc << 16) ^ count);
    for &ov in off_vals.iter() {
        push_fuzz_lits(&mut rng, ll, &mut lits, &mut expected);
        push_repeat_bytes(
            &mut expected,
            step_repeat_offset(ov, ll, &mut r0, &mut r1, &mut r2),
            ml,
        );
    }
    lits.extend_from_slice(tail_lit);
    expected.extend_from_slice(tail_lit);
    let (lc, mc, mut sbytes, mut fb, mut idx) = (
        ll_code(ll),
        ml_code(ml),
        Vec::new(),
        FwdBits { bits: 0, used: 0 },
        count,
    );
    while idx > 0 {
        idx -= 1;
        fwd_put(
            &mut sbytes,
            &mut fb,
            ll - LL_BASE[lc as usize],
            LL_BITS[lc as usize],
        );
        fwd_put(
            &mut sbytes,
            &mut fb,
            ml - ML_BASE[mc as usize],
            ML_BITS[mc as usize],
        );
        fwd_put(
            &mut sbytes,
            &mut fb,
            off_vals[idx as usize] - (1u64 << oc),
            oc,
        );
    }
    fwd_finish_sentinel(&mut sbytes, &mut fb);
    let (slen, payload) = (
        sbytes.len() as u64,
        build_rle_seq_payload(&lits, count, lc, oc, mc, &sbytes),
    );
    (
        wrap_two_block_single(seed, &payload, expected.len() as u64),
        expected,
        slen,
    )
}

/// Builds a two-block frame with window `1024 << win_exp`, a window-sized raw seed block, and a final
/// RLE-mode compressed block using fixed `(ll, ml, oc, ov)`.
pub(crate) fn make_window_rle_frame(
    win_exp: u64,
    count: u64,
    ll: u64,
    ml: u64,
    oc: u64,
    ov: u64,
    tail_lit: &[u8],
) -> (Vec<u8>, Vec<u8>) {
    let (win, mut rng): (u64, u64) = (1_024u64 << win_exp, 0x1234_5678_9abc_def0);
    let mut seed: Vec<u8> = Vec::<u8>::with_capacity(win as usize);
    for _ in 0..win {
        rng = zstd_fuzz_step(rng);
        seed.push((rng >> 56) as u8);
    }
    let (mut expected, mut lits, sv) = (Vec::new(), Vec::new(), &seed[..]);
    expected.extend_from_slice(sv);
    for _ in 0..count {
        push_fuzz_lits(&mut rng, ll, &mut lits, &mut expected);
        if ov >= 4 && ov - 3 <= expected.len() as u64 {
            push_repeat_bytes(&mut expected, ov - 3, ml);
        }
    }
    lits.extend_from_slice(tail_lit);
    expected.extend_from_slice(tail_lit);
    let (lc, mc, mut sbytes, mut fb) = (
        ll_code(ll),
        ml_code(ml),
        Vec::new(),
        FwdBits { bits: 0, used: 0 },
    );
    for _ in 0..count {
        fwd_put(
            &mut sbytes,
            &mut fb,
            ll - LL_BASE[lc as usize],
            LL_BITS[lc as usize],
        );
        fwd_put(
            &mut sbytes,
            &mut fb,
            ml - ML_BASE[mc as usize],
            ML_BITS[mc as usize],
        );
        fwd_put(&mut sbytes, &mut fb, ov - (1u64 << oc), oc);
    }
    fwd_finish_sentinel(&mut sbytes, &mut fb);
    let payload = build_rle_seq_payload(&lits, count, lc, oc, mc, &sbytes);
    let mut frame: Vec<u8> = vec![0x28, 0xb5, 0x2f, 0xfd, 0x00, (win_exp << 3) as u8];
    push_block(&mut frame, win << 3, sv);
    push_block(&mut frame, ((payload.len() as u64) << 3) | 5, &payload);
    (frame, expected)
}

/// Builds a two-block single-segment frame with raw `seed` and an intentionally invalid RLE-mode
/// compressed block writing `count` copies of `extra_val` (`oc` bits).
pub(crate) fn make_raw_rle_bad_frame(
    seed: &[u8],
    lits: &[u8],
    count: u64,
    ll: u64,
    oc: u64,
    ml: u64,
    extra_val: u64,
    content_size: u64,
) -> Vec<u8> {
    let (mut sbytes, mut fb) = (Vec::new(), FwdBits { bits: 0, used: 0 });
    for _ in 0..count {
        fwd_put(&mut sbytes, &mut fb, extra_val, oc);
    }
    fwd_finish_sentinel(&mut sbytes, &mut fb);
    let payload = build_rle_seq_payload(lits, count, ll_code(ll), oc, ml_code(ml), &sbytes);
    wrap_two_block_single(seed, &payload, content_size)
}

/// Builds a checksummed multi-block RLE frame with optional 4-byte content size.
pub(crate) fn make_rle_frame(blocks: u64, tail_len: u64, byte: u8, fcs: FcsMode) -> Vec<u8> {
    let (total, mut wire) = (
        blocks * BLOCK_MAX + tail_len,
        Vec::<u8>::with_capacity(((blocks + 1) * 4 + 20) as usize),
    );
    put(&mut wire, FRAME_MAGIC, 4);
    wire.extend_from_slice(&[
        ((match fcs {
            FcsMode::Emit => 0x80u64,
            FcsMode::Omit => 0,
        }) | 4) as u8,
        0x38,
    ]);
    if matches!(fcs, FcsMode::Emit) {
        put(&mut wire, total, 4);
    }
    let has_tail = tail_len > 0 || blocks == 0;
    for i in 0..blocks {
        let last: u64 = if !has_tail && i + 1 == blocks { 1 } else { 0 };
        put(&mut wire, last | 2 | (BLOCK_MAX << 3), 3);
        wire.push(byte);
    }
    if has_tail {
        put(&mut wire, 3 | (tail_len << 3), 3);
        wire.push(byte);
    }
    let (mut xh, chunk) = (rt::Xxh64::new(0), vec![byte; BLOCK_MAX as usize]);
    for _ in 0..blocks {
        xh.update(&chunk);
    }
    if tail_len > 0 {
        xh.update(&(&chunk)[..tail_len as usize]);
    }
    put(&mut wire, xh.finish() & 0xffff_ffff, 4);
    wire
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FrameSeg {
    Single,
    Stream128k,
}

pub(crate) fn make_seq_frame(
    lits: &[u8],
    seq_count: u64,
    seq_section: &[u8],
    total: u64,
    seg: FrameSeg,
) -> Vec<u8> {
    let mut payload: Vec<u8> = Vec::<u8>::with_capacity(lits.len() + seq_section.len() + 6);
    push_raw_lits_hdr(&mut payload, lits.len() as u64);
    payload.extend_from_slice(lits);
    push_seq_count(&mut payload, seq_count);
    payload.extend_from_slice(seq_section);
    let mut frame: Vec<u8> = Vec::<u8>::with_capacity(payload.len() + 14);
    put(&mut frame, FRAME_MAGIC, 4);
    match seg {
        FrameSeg::Single => frame.push(0xa0),
        FrameSeg::Stream128k => frame.extend_from_slice(&[0x80, 0x38]),
    }
    put(&mut frame, total, 4);
    push_block(&mut frame, ((payload.len() as u64) << 3) | 5, &payload);
    frame
}

/// Builds a 4-stream direct-weight Huffman frame (symbols 97 and 98, depth 1).
pub(crate) fn make_4stream_frame(
    reg_size: u64,
    comp_sz: u64,
    stream_len: u64,
    body: &[u8],
) -> Vec<u8> {
    let mut frame: Vec<u8> = vec![0x28, 0xb5, 0x2f, 0xfd, 0, 0];
    put(&mut frame, ((3 + comp_sz + 1) << 3) | 5, 3);
    put(&mut frame, 6 | (reg_size << 4) | (comp_sz << 14), 3);
    frame.push(225);
    for _ in 0u64..48 {
        frame.push(0);
    }
    frame.push(1);
    for _ in 0u64..3 {
        put(&mut frame, stream_len, 2);
    }
    frame.extend_from_slice(body);
    frame.push(0);
    frame
}

pub(crate) fn stream_encode(
    input: &[u8],
    chunk: u64,
    opts: EncodeOptions,
) -> Result<Vec<u8>, EncodeError> {
    let (mut enc, mut out, mut at) = (Encoder::with_options(opts), Vec::new(), 0);
    while at < input.len() as u64 {
        enc.push(&input[..0], &mut out);
        let stop = (at + chunk).min(input.len() as u64);
        enc.push(&input[at as usize..stop as usize], &mut out);
        at = stop;
    }
    enc.finish(&mut out)?;
    Ok(out)
}

pub(crate) fn stream_decode_probe(
    wire: &[u8],
    chunk: u64,
    opts: DecodeOptions,
) -> Result<(Vec<u8>, u64, u64), Error> {
    let (mut dec, mut out, mut at) = (Decoder::with_options(opts), Vec::new(), 0);
    while at < wire.len() as u64 {
        dec.push(&wire[..0], &mut out)?;
        let stop = (at + chunk).min(wire.len() as u64);
        dec.push(&wire[at as usize..stop as usize], &mut out)?;
        at = stop;
    }
    let frames = dec.frames();
    let total = dec.finish(&mut out)?;
    Ok((out, total, frames))
}

pub(crate) fn stream_err(wire: &[u8], opts: DecodeOptions) -> Option<Error> {
    match 'try_37: {
        let (mut dec, mut out) = (Decoder::with_options(opts), Vec::new());
        for at in 0..wire.len() as u64 {
            match dec.push(&wire[at as usize..(at + 1) as usize], &mut out) {
                Ok(v) => v,
                Err(e) => break 'try_37 Err(e),
            };
        }
        let _ = match dec.finish(&mut out) {
            Ok(v) => v,
            Err(e) => break 'try_37 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err),
    }
}

pub(crate) fn bounded_err(wire: &[u8], max_step_out: u64, opts: DecodeOptions) -> Option<Error> {
    match 'try_39: {
        let (mut dec, mut out, mut at) = (Decoder::with_options(opts), Vec::new(), 0);
        loop {
            let chunk = if at < wire.len() as u64 {
                &wire[at as usize..wire.len()]
            } else {
                &wire[..0]
            };
            let (used, made) = match dec.push_bounded(chunk, max_step_out, &mut out) {
                Ok(v) => v,
                Err(e) => break 'try_39 Err(e),
            };
            at += used;
            out.truncate(0);
            if at >= wire.len() as u64 && made == 0 {
                break;
            }
        }
        let _ = match dec.finish(&mut out) {
            Ok(v) => v,
            Err(e) => break 'try_39 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err),
    }
}

/// Pushes `wire` into `dec` in `chunk`-byte steps, feeding each drained slice to `sink`, and returns `(produced, max_live)`.
pub(crate) fn drain_push_hashed(
    dec: &mut Decoder,
    wire: &[u8],
    chunk: u64,
    out: &mut Vec<u8>,
    sink: &mut Xxh64,
) -> Result<(u64, u64), Error> {
    let (mut at, mut produced, mut peak): (u64, u64, u64) = (0, 0, 0);
    while at < wire.len() as u64 {
        let stop = (at + chunk).min(wire.len() as u64);
        dec.push(&wire[at as usize..stop as usize], out)?;
        at = stop;
        sink.update(out);
        produced += out.len() as u64;
        peak = peak.max(out.len() as u64);
        out.truncate(0);
    }
    Ok((produced, peak))
}

pub(crate) fn assert_stream_interop(input: &[u8]) -> Result<(), rt::OneOf2<EncodeError, Error>> {
    let streamed: Vec<u8> = stream_encode(
        input,
        4_099,
        EncodeOptions {
            window_log: 17,
            checksum: true,
            content_size: None,
        },
    )
    .map_err(rt::OneOf2::A)?;
    assert_dec_eq(&streamed, DEFAULT_MAX_OUT, input).map_err(rt::OneOf2::B)?;
    let one_shot = compress(input);
    assert_stream_eq(
        &one_shot,
        7,
        DecodeOptions {
            max_out: DEFAULT_MAX_OUT,
            max_window: 8_388_608,
            reject_large_window: false,
        },
        input,
        1,
    )
    .map_err(rt::OneOf2::B)?;
    assert_stream_eq(
        &streamed,
        13,
        DecodeOptions {
            max_out: DEFAULT_MAX_OUT,
            max_window: 8_388_608,
            reject_large_window: false,
        },
        input,
        1,
    )
    .map_err(rt::OneOf2::B)?;
    Ok(())
}

pub(crate) fn push_flushed(enc: &mut Encoder, part: &[u8], wire: &mut Vec<u8>) {
    enc.push(part, wire);
    enc.flush(wire);
}

pub(crate) fn push_all_flushed(enc: &mut Encoder, plain: &[u8], step_sz: u64, wire: &mut Vec<u8>) {
    let mut at: u64 = 0;
    while at < plain.len() as u64 {
        let step = step_sz.min(plain.len() as u64 - at);
        push_flushed(enc, &plain[at as usize..(at + step) as usize], wire);
        at += step;
    }
}

/// Drains `wire` via production `Decoder.push_bounded` and asserts exact output, frame count, and step cap, returning `(peak, steps)`.
pub(crate) fn assert_push_bounded(
    wire: &[u8],
    in_chunk: u64,
    step_cap: u64,
    opts: DecodeOptions,
    want: &[u8],
    want_frames: u64,
    scratch: &mut Vec<u8>,
) -> Result<(u64, u64), Error> {
    let (mut dec, mut got) = (
        Decoder::with_options(opts),
        Vec::<u8>::with_capacity(want.len()),
    );
    let (mut at, mut peak, mut steps): (u64, u64, u64) = (0, 0, 0);
    loop {
        let stop = (at + in_chunk).min(wire.len() as u64);
        let (used, made) = dec.push_bounded(
            if at < wire.len() as u64 {
                &wire[at as usize..stop as usize]
            } else {
                &wire[..0]
            },
            step_cap,
            scratch,
        )?;
        at += used;
        steps += 1;
        assert!((scratch.len() as u64) <= step_cap);
        assert_eq!(made, scratch.len() as u64);
        peak = peak.max(scratch.len() as u64);
        got.extend_from_slice(scratch);
        scratch.truncate(0);
        assert!((used > 0 || made > 0 || at >= wire.len() as u64));
        if at >= wire.len() as u64 && made == 0 {
            break;
        }
    }
    assert!(&got == want);
    assert_eq!(dec.bytes_out(), want.len() as u64);
    assert_eq!(dec.frames(), want_frames);
    assert_eq!(dec.finish(scratch)?, want.len() as u64);
    assert_eq!(scratch.len() as u64, 0);
    Ok((peak, steps))
}

pub(crate) fn drain_bounded_into(
    dec: &mut Decoder,
    wire: &[u8],
    chunk: u64,
    step: u64,
    win_cap: Option<u64>,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    let mut at: u64 = 0;
    while at < wire.len() as u64 {
        let stop = (at + chunk).min(wire.len() as u64);
        let (c, _) = dec.push_bounded(&wire[at as usize..stop as usize], step, out)?;
        at += c;
        if let Some(cap) = win_cap {
            assert!((dec.win.len() as u64) <= cap);
        }
    }
    loop {
        let (_, m) = dec.push_bounded(&wire[..0], step, out)?;
        if m == 0 {
            break;
        }
    }
    Ok(())
}

pub(crate) fn take_pending_len(d: &mut Decoder, max_len: u64) -> Result<u64, Error> {
    Ok(d.take_pending(max_len)?.len() as u64)
}

pub(crate) fn assert_lin_ok(wire: &[u8], want_win: u64, want: &[u8]) -> Result<(), Error> {
    let (mut d, mut o) = (
        Decoder::with_options(DecodeOptions {
            max_out: want.len() as u64,
            max_window: 512,
            reject_large_window: false,
        }),
        Vec::new(),
    );
    d.push(wire, &mut o)?;
    assert_eq!(d.win.len() as u64, want_win);
    assert_eq!(d.finish_reuse(&mut o)?, want.len() as u64);
    assert!(&o == want);
    Ok(())
}

pub(crate) fn assert_take_pending(
    d: &mut Decoder,
    max_len: u64,
    expected: &[u8],
) -> Result<(), Error> {
    assert!(d.take_pending(max_len)? == expected);
    Ok(())
}

pub(crate) fn assert_no_pending(d: &mut Decoder, probe: u64) -> Result<(), Error> {
    assert_eq!(take_pending_len(d, 0)?, 0);
    assert_eq!(take_pending_len(d, probe)?, 0);
    Ok(())
}

/// Checks that production `huff_lengths_scratch` yields a legal Kraft-exact table within `max_bits`.
pub(crate) fn assert_huff_kraft(hist: [u64; 256], lens: &mut [u8; 256], max_bits: u64) {
    let (mut pw, mut pkgs): (Vec<u64>, Vec<u16>) = (Vec::new(), Vec::new());
    assert!(huff_lengths_scratch(
        hist, lens, max_bits, &mut pw, &mut pkgs
    ));
    let mut kraft: u64 = 0;
    for s in 0u64..256 {
        let l = lens[s as usize] as u64;
        if hist[s as usize] > 0 {
            assert!(l >= 1);
            assert!(l <= max_bits);
            kraft += 1u64 << ((max_bits - l) & 63);
        } else {
            assert_eq!(l, 0);
        }
    }
    assert_eq!(kraft, (1u64 << (max_bits & 63)));
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum LitExpect {
    Any,
    HuffSmaller,
}

pub(crate) fn emit_lit_section(src: &[u8], sec: &mut Vec<u8>, sbuf: &mut Vec<u8>) -> bool {
    let (mut pw, mut pkgs): (Vec<u64>, Vec<u16>) = (Vec::new(), Vec::new());
    let (empty_u8, empty_u32) = (&[], &[]);
    let (mut nl, mut nc) = ([0u8; 256], [0u32; 256]);
    emit_literal_section_fast(
        sec,
        src,
        src.len() as u64,
        sbuf,
        &mut pw,
        &mut pkgs,
        false,
        empty_u8,
        empty_u32,
        &mut nl,
        &mut nc,
    )
}

pub(crate) fn assert_lit_section_roundtrip(
    src: &[u8],
    expect: LitExpect,
    table: &mut Huff,
    lits: &mut Vec<u8>,
) -> Result<(), Error> {
    let mut sec: Vec<u8> = Vec::new();
    let wrote = emit_lit_section(src, &mut sec, lits);
    let n = sec.len() as u64;
    assert!(n > 0);
    if matches!(expect, LitExpect::HuffSmaller) {
        assert!(wrote);
        assert!(n < src.len() as u64);
    }
    let padded = zero_padded(&sec, 8);
    let (pv, mut at) = (&padded[..], 0u64);
    let span = literals(pv, &mut at, 1_048_576, 1_048_576, table, lits)?;
    assert_eq!(at, n);
    assert_eq!(span.len, src.len() as u64);
    let got = if span.is_raw {
        &pv[span.start as usize..(span.start + span.len) as usize]
    } else {
        &lits[span.start as usize..(span.start + span.len) as usize]
    };
    assert!(got == src);
    Ok(())
}

/// Encodes a reverse bitstream of `sym_count` 1-bit symbols terminated by a sentinel `1`.
pub(crate) fn encode_huff1_stream(src: &[u8], start: u64, sym_count: u64) -> Vec<u8> {
    let (mut out, mut fb, mut i) = (Vec::new(), FwdBits { bits: 0, used: 0 }, sym_count);
    while i > 0 {
        i -= 1;
        fwd_put(
            &mut out,
            &mut fb,
            if src[(start + i) as usize] == 0 { 0 } else { 1 },
            1,
        );
    }
    fwd_finish_sentinel(&mut out, &mut fb);
    out
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Huff4Mode {
    Single,
    Both,
}

pub(crate) fn assert_huff4_cases(
    cases: &[EachLast],
    log: u64,
    hr: &[u16],
    hr2: &[u32],
    mode: Huff4Mode,
) -> Result<(), Error> {
    for ci in 0..cases.len() as u64 {
        let (each, last_n) = (cases[ci as usize].each, cases[ci as usize].last_n);
        let total = each * 3 + last_n;
        let plain: Vec<u8> = (0..total).map(|i| ((i + ci) & 1) as u8).collect::<Vec<_>>();
        let pv = &plain[..];
        let (b1, b2) = (
            encode_huff1_stream(pv, 0, each),
            encode_huff1_stream(pv, each, each),
        );
        let (b3, b4) = (
            encode_huff1_stream(pv, each * 2, each),
            encode_huff1_stream(pv, each * 3, last_n),
        );
        let (packed, mut out1) = (
            concat(&[&b1[..], &b2[..], &b3[..], &b4[..]]),
            vec![0x5a; total as usize],
        );
        huff_4stream(
            &packed,
            b1.len() as u64,
            b2.len() as u64,
            b3.len() as u64,
            each,
            last_n,
            log,
            hr,
            &mut out1[..total as usize],
        )?;
        assert!(&out1 == pv);
        if matches!(mode, Huff4Mode::Both) {
            let mut out2: Vec<u8> = vec![0xa5; total as usize];
            huff_4stream_2sym(
                &packed,
                b1.len() as u64,
                b2.len() as u64,
                b3.len() as u64,
                each,
                last_n,
                log,
                hr,
                hr2,
                &mut out2[..total as usize],
            )?;
            assert!(&out2 == pv);
        }
    }
    Ok(())
}

pub(crate) fn assert_multi_rle(
    seed: &[u8],
    ll: u64,
    ml: u64,
    oc: u64,
    offs: &[u64],
    tail: &[u8],
    min_slen: u64,
    scratch: &mut DecompressScratch,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    let (frame, exp, slen) = make_multi_rle_seq_frame(seed, ll, ml, oc, offs, tail);
    assert!(slen >= min_slen);
    assert_decode_both_caps(&frame, &exp, scratch, out)
}

/// Decodes `frame` with `max_out` fixed to `expected.len()`, trying initial `Vec` reservations of
/// `expected.len() + 128` and `expected.len()` on a reused `DecompressScratch`, asserting exact equality.
pub(crate) fn assert_decode_both_caps(
    frame: &[u8],
    expected: &[u8],
    scratch: &mut DecompressScratch,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    let want = expected.len() as u64;
    for &cap in [want + 128, want].iter() {
        *out = Vec::<u8>::with_capacity(cap as usize);
        assert_eq!(
            decompress_with_scratch_into(frame, want, scratch, out)?,
            want
        );
        assert!(out == expected);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SeqStream {
    Ll,
    Of,
    Ml,
}

pub(crate) fn assert_fse_desc_rt(
    counts: [i64; 64],
    clen: u64,
    acc: u64,
    max_log: u64,
    dst: &mut Vec<u8>,
) -> Result<(), Error> {
    dst.clear();
    fse_write_desc(counts, clen, acc, dst);
    let (mut back, mut at) = ([0i16; 64], 0);
    let (gacc, glen) = fse_read_counts_i16(dst, &mut at, 63, max_log, &mut back)?;
    assert_eq!(gacc, acc);
    assert_eq!(glen, clen);
    for s in 0..clen {
        assert_eq!(back[s as usize] as i64, counts[s as usize]);
    }
    Ok(())
}

pub(crate) fn assert_fse_steps(
    t: &FseTable,
    clen: u64,
    state_nb: [u8; 512],
    state_base: [u16; 512],
    scratch_len: u64,
) {
    let mut wb: Vec<u8> = Vec::new();
    zstd_grow_u8(&mut wb, 0, scratch_len);
    let wd = &mut wb[..scratch_len as usize];
    for s in 0..clen {
        if t.count[s as usize] > 0 {
            for j in 0..t.size {
                let mut bit = BitAcc {
                    bits: 0,
                    used: 0,
                    pos: 0,
                };
                let st_raw = fse_step(t, s, j + t.size, wd, &mut bit);
                assert!(st_raw != FSE_NONE);
                let st = st_raw - t.size;
                assert!(j >= state_base[st as usize] as u64);
                assert!(
                    (j - state_base[st as usize] as u64) < (1u64 << state_nb[st as usize] as u64)
                );
            }
        }
    }
}

/// Verifies precomputed predefined FSE decode and encode tables against RFC 8878 counts.
pub(crate) fn assert_predef_pair(stream: SeqStream, raw: &[i64], acc: u64) -> Result<(), Error> {
    let kind: u64 = match stream {
        SeqStream::Ll => 0,
        SeqStream::Of => 1,
        SeqStream::Ml => 2,
    };
    let (size, mut t) = (1u64 << acc, fse_table_new());
    assert!(fse_table_predef(kind, &mut t));
    assert_eq!(t.log, acc);
    assert_eq!(t.size, size);
    let (mut counts, mut syms, mut next) = ([0i64; 64], [0u8; 512], [0u64; 64]);
    for s in 0..raw.len() as u64 {
        counts[s as usize] = raw[s as usize];
    }
    let (mut state_nb, mut state_base) = ([0u8; 512], [0u16; 512]);
    fse_spread(counts, raw.len() as u64, acc, 6, &mut syms, &mut next)?;
    for i in 0..size {
        let sym = syms[i as usize] as u64;
        let n = next[sym as usize];
        next[sym as usize] = n + 1;
        let bits = acc - log2(n);
        let base = (n << bits) - size;
        let got: u64 = match stream {
            SeqStream::Ll => PREDEF_LL[i as usize],
            SeqStream::Of => PREDEF_OF[i as usize],
            SeqStream::Ml => PREDEF_ML[i as usize],
        };
        assert_eq!(got, pack_seq_entry(kind, sym, bits, base));
        assert_eq!(
            t.occ
                [((t.first[sym as usize] as u64 + n - t.count[sym as usize] as u64) & 511) as usize]
                as u64,
            i + size
        );
        state_nb[i as usize] = bits as u8;
        state_base[i as usize] = base as u16;
    }
    for s in 0..raw.len() as u64 {
        assert_eq!(
            t.count[s as usize] as u64,
            (if counts[s as usize] == -1 {
                1
            } else {
                counts[s as usize] as u64
            })
        );
    }
    assert_fse_steps(&t, raw.len() as u64, state_nb, state_base, 64);
    Ok(())
}

pub(crate) fn pack_seqs_copy(raw: &[SeqCode]) -> Vec<SeqCode> {
    let mut packed: Vec<SeqCode> = Vec::with_capacity(raw.len());
    for &s in raw.iter() {
        packed.push(pack_seq_extra(s.a as u64, s.b as u64, s.c as u64));
    }
    packed
}

pub(crate) fn encode_seqs_predef(raw: &[SeqCode], dst: &mut Vec<u8>) -> bool {
    let (packed, mut ft) = (pack_seqs_copy(raw), predef_fse_triple());
    dst.push(0);
    fse_emit_sequences_quad(&packed, packed.len() as u64, &mut ft, dst)
}

pub(crate) fn encode_seqs_custom(raw: &[SeqCode], dst: &mut Vec<u8>) -> Result<bool, Error> {
    let packed = pack_seqs_copy(raw);
    let (mut llh, mut ofh, mut mlh) = ([0u64; 64], [0u64; 64], [0u64; 64]);
    for &s in (&packed).iter() {
        let c = s.c as u64;
        llh[(c & 63) as usize] += 1;
        ofh[((c >> 8) & 31) as usize] += 1;
        mlh[((c >> 16) & 63) as usize] += 1;
    }
    let (mut llc, mut ofc, mut mlc) = ([0i64; 64], [0i64; 64], [0i64; 64]);
    let (lll, lln) = fse_normalize(llh, 35, 9, &mut llc);
    let (ofl, ofn) = fse_normalize(ofh, 31, 8, &mut ofc);
    let (mll, mln) = fse_normalize(mlh, 52, 9, &mut mlc);
    if lll == 0 || ofl == 0 || mll == 0 {
        return Ok(false);
    }
    let mut ft = fresh_fse_triple();
    if !fse_table_custom(llc, lln, lll, &mut ft.ll)? {
        return Ok(false);
    }
    if !fse_table_custom(ofc, ofn, ofl, &mut ft.of)? {
        return Ok(false);
    }
    if !fse_table_custom(mlc, mln, mll, &mut ft.ml)? {
        return Ok(false);
    }
    dst.push(((2u64 << 6) | (2u64 << 4) | (2u64 << 2)) as u8);
    fse_write_desc(llc, lln, lll, dst);
    fse_write_desc(ofc, ofn, ofl, dst);
    fse_write_desc(mlc, mln, mll, dst);
    Ok(fse_emit_sequences_quad(
        &packed,
        packed.len() as u64,
        &mut ft,
        dst,
    ))
}

/// Decodes an RFC 8878 reverse sequence bitstream and asserts every `(ll, ml, ov)` against `want` with zero trailing bits.
pub(crate) fn assert_seq_stream(
    stream: &[u8],
    tables: &[u64],
    ll_log: u64,
    of_log: u64,
    ml_log: u64,
    want: &[SeqCode],
) -> Result<(), Error> {
    let mut br = rev_init(stream)?;
    let (mut ls, mut os, mut ms) = (
        rev_read_checked(stream, &mut br, ll_log)?,
        rev_read_checked(stream, &mut br, of_log)?,
        rev_read_checked(stream, &mut br, ml_log)?,
    );
    for i in 0..want.len() as u64 {
        let (le, oe, me) = (
            tables[(ls & 511) as usize],
            tables[(SEQ_OF_OFF + (os & 255)) as usize],
            tables[(SEQ_ML_OFF + (ms & 511)) as usize],
        );
        let o_eb = (oe >> 32) & 31;
        let ov = (oe & 0xffff_ffff)
            + (if o_eb >= 2 { 3 } else { 0 })
            + rev_read_checked(stream, &mut br, o_eb)?;
        let ml = (me & 0xffff_ffff) + rev_read_checked(stream, &mut br, (me >> 32) & 31)?;
        let ll = (le & 0xffff_ffff) + rev_read_checked(stream, &mut br, (le >> 32) & 31)?;
        let w = want[i as usize];
        assert_eq!(ll, w.a as u64);
        assert_eq!(ml, w.b as u64);
        assert_eq!(ov, w.c as u64);
        if i + 1 < want.len() as u64 {
            ls = ((le >> 48) & 511) + rev_read_checked(stream, &mut br, (le >> 40) & 15)?;
            ms = ((me >> 48) & 511) + rev_read_checked(stream, &mut br, (me >> 40) & 15)?;
            os = ((oe >> 48) & 255) + rev_read_checked(stream, &mut br, (oe >> 40) & 15)?;
        }
    }
    assert_eq!(br.ptr, 0);
    assert_eq!(br.bc, 64);
    Ok(())
}

/// Parses a single-byte-count (`want.len() < 128`) sequence section via production `sequence_table` and checks `assert_seq_stream`.
pub(crate) fn assert_seq_section(section: &[u8], want: &[SeqCode]) -> Result<(), Error> {
    assert!(section.len() >= 2);
    assert_eq!(section[0] as u64, want.len() as u64);
    let mb = section[1] as u64;
    assert_eq!((mb & 3), 0);
    let (mut at, mut ll_m, mut of_m, mut ml_m) =
        (2u64, seq_meta_new(), seq_meta_new(), seq_meta_new());
    let mut rows: Vec<u64> = Vec::new();
    sequence_table(section, &mut at, mb >> 6, 0, &mut ll_m, &mut rows)?;
    sequence_table(section, &mut at, (mb >> 4) & 3, 1, &mut of_m, &mut rows)?;
    sequence_table(section, &mut at, (mb >> 2) & 3, 2, &mut ml_m, &mut rows)?;
    assert_seq_stream(
        &section[at as usize..section.len()],
        &rows[..SEQ_TABLES_LEN as usize],
        ll_m.log,
        of_m.log,
        ml_m.log,
        want,
    )
}

pub(crate) fn load_predef_seq_tables() -> Result<(Vec<u64>, u64, u64, u64), Error> {
    let (mut rows, mut at) = (Vec::new(), 0u64);
    let (mut ll_m, mut of_m, mut ml_m) = (seq_meta_new(), seq_meta_new(), seq_meta_new());
    sequence_table(b"", &mut at, 0, 0, &mut ll_m, &mut rows)?;
    sequence_table(b"", &mut at, 0, 1, &mut of_m, &mut rows)?;
    sequence_table(b"", &mut at, 0, 2, &mut ml_m, &mut rows)?;
    Ok((rows, ll_m.log, of_m.log, ml_m.log))
}

/// Runs production `find_sequences_nodict_fast` at `hash_log = 15` and returns `(lits_len, r0, r1, r2, seqs...)`.
pub(crate) fn seq_trace(
    input: &[u8],
    start: u64,
    heads: &mut Vec<u32>,
    phase: &mut HeadsPhase,
    chain: &mut Vec<u32>,
) -> Vec<u64> {
    let (mut lits, mut seq_buf) = (vec![0; input.len()], Vec::new());
    let (mut r0, mut r1, mut r2): (u64, u64, u64) = (1, 4, 8);
    let (lits_len, count) = find_sequences_nodict_fast(
        input,
        heads,
        15,
        phase,
        chain,
        &mut lits,
        &mut seq_buf,
        &mut r0,
        &mut r1,
        &mut r2,
        start,
        262_144,
        0,
    );
    let mut out: Vec<u64> = vec![lits_len, r0, r1, r2];
    for &s in (&seq_buf[..count as usize]).iter() {
        out.push(s.a as u64);
        out.push(s.b as u64);
        out.push(s.c as u64);
    }
    out
}

pub(crate) fn fresh_trace(input: &[u8], start: u64) -> Vec<u64> {
    let (mut heads, mut chain, mut phase) = (
        vec![0; HASH_SIZE as usize],
        vec![0; HASH_SIZE as usize],
        HeadsPhase::Zeroed,
    );
    seq_trace(input, start, &mut heads, &mut phase, &mut chain)
}

pub(crate) fn assert_nodict_16_matches_fast(
    input: &[u8],
    start: u64,
    window: u64,
    origin: u64,
    r0_in: u64,
    r1_in: u64,
    r2_in: u64,
    phase_in: HeadsPhase,
    h16: &mut Vec<u32>,
    w16: &mut Vec<u32>,
    l16: &mut Vec<u8>,
    s16: &mut Vec<SeqCode>,
    hf: &mut Vec<u32>,
    wf: &mut Vec<u32>,
    lf: &mut Vec<u8>,
    sf: &mut Vec<SeqCode>,
) {
    let (mut p16, mut pf) = (phase_in, phase_in);
    let (mut a0, mut a1, mut a2) = (r0_in, r1_in, r2_in);
    let (mut b0, mut b1, mut b2) = (r0_in, r1_in, r2_in);
    let (ll16, sc16) = find_sequences_nodict_16(
        input, h16, &mut p16, w16, l16, s16, &mut a0, &mut a1, &mut a2, start, window, origin,
    );
    let (llf, scf) = find_sequences_nodict_fast(
        input, hf, 16, &mut pf, wf, lf, sf, &mut b0, &mut b1, &mut b2, start, window, origin,
    );
    assert_eq!(ll16, llf);
    assert_eq!(sc16, scf);
    assert_eq!(a0, b0);
    assert_eq!(a1, b1);
    assert_eq!(a2, b2);
    assert_eq!(s16.len() as u64, sc16);
    assert_eq!(sf.len() as u64, scf);
    assert!(&l16[..ll16 as usize] == &lf[..llf as usize]);
    for i in 0..sc16 {
        let (x, y) = (s16[i as usize], sf[i as usize]);
        assert_eq!(x.a, y.a);
        assert_eq!(x.b, y.b);
        assert_eq!(x.c, y.c);
        assert_eq!(x.pad, y.pad);
    }
    for i in 0u64..65_536 {
        assert_eq!(h16[i as usize], hf[i as usize]);
        assert_eq!(w16[i as usize], wf[i as usize]);
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PayloadShape {
    Fill,
    Periodic,
    Prng,
    Mixed,
    Lz77,
}

/// Generates a random payload up to `max_len` bytes from `tape` across five structural shapes.
pub(crate) fn make_tape_payload(tape: &mut Tape, max_len: u64) -> Vec<u8> {
    let shapes = [
        PayloadShape::Fill,
        PayloadShape::Periodic,
        PayloadShape::Prng,
        PayloadShape::Mixed,
        PayloadShape::Lz77,
    ];
    let n = tape.pick(max_len + 1);
    match shapes[tape.pick(shapes.len() as u64) as usize] {
        PayloadShape::Fill => vec![tape.pick(256) as u8; n as usize],
        PayloadShape::Periodic => {
            let (period, alpha, off) = (1 + tape.pick(33), 2 + tape.pick(30), tape.pick(128));
            (0..n)
                .map(|i| ((off + (i % period)) % alpha) as u8)
                .collect::<Vec<_>>()
        }
        PayloadShape::Prng => xorshift_bytes(n, 1 + tape.uint_span(0, 0xffff_ffff)),
        PayloadShape::Mixed => {
            let mut out = xorshift_bytes(n, 0x517c_0001 + tape.uint_span(0, 0xffff_ffff));
            for i in 0..n {
                if (i & 31) < 12 {
                    out[i as usize] = (65 + (i & 7)) as u8;
                }
            }
            out
        }
        PayloadShape::Lz77 => {
            let mut out: Vec<u8> = Vec::<u8>::with_capacity(n as usize);
            while (out.len() as u64) < n {
                if !out.is_empty() && tape.bool() {
                    let cap = (out.len() as u64).min(4_096);
                    let span = if tape.bool() { cap.min(64) } else { cap };
                    {
                        let dist = 1 + tape.pick(span);
                        let count = (3 + tape.pick(128)).min(n - out.len() as u64);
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

#[derive(Clone, Copy, Debug)]
pub(crate) enum LitEntropy {
    High,
    Skewed,
}

pub(crate) fn make_entropy_bytes(n: u64, seed: u64, kind: LitEntropy) -> Vec<u8> {
    let (mut out, mut st) = (Vec::<u8>::with_capacity(n as usize), seed);
    for _ in 0..n {
        st = xs_next(st);
        let r = (st >> 16) & 31;
        out.push(
            (match kind {
                LitEntropy::Skewed => {
                    if r < 18 {
                        97
                    } else if r < 26 {
                        98
                    } else if r < 30 {
                        99
                    } else {
                        100 + (r & 1)
                    }
                }
                LitEntropy::High => {
                    if (st & 15) == 0 {
                        128 + ((st >> 4) & 63)
                    } else {
                        (st >> 8) & 127
                    }
                }
            }) as u8,
        );
    }
    out
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FseHistKind {
    Linear,
    Skewed,
    Mod3,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SeqModeKind {
    Predef,
    Custom,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum StreamPart {
    Frame,
    Skip,
}

// Deterministic tests
#[test]
fn zstd_matches_published_xxh64_vectors_zstd_1_5_5_fixtures_error_names_and_const_eval_probes() {
    rt::testing::check(|| {
        let xxh_vecs: [(Str, u64); 3] = [
            (Str::new(), 0xef46db3751d8e999),
            (Str::lit("a"), 0xd24ec4f1a98c6e5b),
            (Str::lit("abc"), 0x44bc2cf5ad770999),
        ];
        for (s, want) in xxh_vecs.iter() {
            assert_eq!(rt::hash::xxh64(s.as_bytes(), 0), *want);
        }
        assert_eq!((*ZSTD_CONST_DECOMPRESS_PROBE), 0);
        assert_eq!(const_zstd_decompress_probe(), 0);
        let cf: Vec<u8> = CONST_DEC_FRAME.iter().map(|&b| b).collect::<Vec<_>>();
        let (da, db) = (decompress(&cf, 1_024)?, decompress(&cf, 1_024)?);
        let pat = *b"abcabcabc1234567890";
        assert_eq!(da.len() as u64, 190);
        assert!(&db == &da);
        for i in 0..da.len() as u64 {
            assert_eq!(da[i as usize], pat[(i % pat.len() as u64) as usize]);
        }
        assert_eq!((*ZSTD_CONST_COMPRESS_PROBE), 0);
        assert_eq!(const_zstd_compress_probe(), 0);
        let sample = text_lines(32);
        let (ca, cb) = (compress(&sample), compress(&sample));
        assert!(&ca == &cb);
        assert_dec_eq(&ca, sample.len() as u64, &sample)?;
        assert_dec_eq(&hex(Z155_SEQ_HEX), DEFAULT_MAX_OUT, b"hello hello hello")?;
        let (l3_fix, mut expected) = (hex(Z155_L3_HEX), Bytes::with_capacity(832));
        for i in 0u64..16 {
            rt::push_bytes(&mut expected, "fn step_".as_bytes());
            rt::bytes::bytes_::push_u64(&mut expected, i);
            rt::push_bytes(
                &mut expected,
                "(a: u64, b: u64) -> u64 { (a ^ b) + ".as_bytes(),
            );
            rt::bytes::bytes_::push_u64(&mut expected, i * 17 + 3);
            rt::push_bytes(&mut expected, " }\n".as_bytes());
        }
        let l3_got = decompress(&l3_fix, DEFAULT_MAX_OUT)?;
        assert_eq!(l3_got.len() as u64, 815);
        assert!(&l3_got == &expected);
        expect_err(
            "l3 cap -1",
            decompress(&l3_fix, 814).err(),
            Error::OutputTooLarge,
        );
        for row in ERROR_NAMES.iter() {
            assert_eq!(&*rt::shown_text(&row.err), &*row.name);
        }
        assert!(Error::Corrupt == Error::Corrupt);
        assert!(Error::Corrupt != Error::Truncated);
        Ok(())
    });
}

#[test]
fn zstd_round_trips_tiny_rle_match_length_multi_block_and_incompressible_inputs_within_size_bounds()
{
    rt::testing::check(|| {
        for &s in ["", "x", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "the quick brown fox jumps over the lazy dog; the quick brown fox jumps over the lazy dog; the quick brown fox jumps over the lazy dog"].iter() {
assert_roundtrip(s.as_bytes())?;
}
        for &sz in [0u64, 1, 2, 3, 7, 8, 64, 4_096, 131_072, 131_073].iter() {
            let same: Vec<u8> = vec![0x5a; sz as usize];
            let dec = decompress(&compress(&same), DEFAULT_MAX_OUT)?;
            assert_eq!(dec.len() as u64, sz);
            if sz > 0 {
                assert_eq!(dec[0], 0x5a);
                assert_eq!(dec[(sz - 1) as usize], 0x5a);
            }
        }
        let tiny: [u8; 7] = [1, 2, 3, 4, 5, 6, 7];
        for sz in 0..=tiny.len() as u64 {
            assert_roundtrip(&tiny[..sz as usize])?;
        }
        for &n in [2u64, 3, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256].iter() {
            let mut run: Vec<u8> = vec![0x7f; n as usize];
            assert_roundtrip(&run)?;
            run[(n - 1) as usize] = 0x7e;
            assert_roundtrip(&run)?;
        }
        for &n in [
            0u64, 1, 2, 3, 4, 7, 8, 15, 16, 17, 31, 32, 33, 63, 64, 65, 96, 129,
        ]
        .iter()
        {
            let buf: Vec<u8> = (0..n)
                .map(|i| ((i * 53 + 7) & 255) as u8)
                .collect::<Vec<_>>();
            assert_roundtrip(&buf)?;
        }
        for &n in [254u64, 255, 256, 257, 287, 288, 289, 511, 512, 513, 1_025].iter() {
            let buf: Vec<u8> = (0..n)
                .map(|i| ((i * 73 + 19) & 255) as u8)
                .collect::<Vec<_>>();
            assert_roundtrip(&buf)?;
        }
        for l in 0u64..257 {
            assert_roundtrip(&match_of(l))?;
        }
        let mut bytes = noise_bytes(300_000);
        assert_roundtrip(&bytes)?;
        for i in 0..bytes.len() as u64 {
            bytes[i as usize] = (i % 73) as u8;
        }
        assert_roundtrip(&bytes)?;
        let source = text_lines(1_000);
        assert!((compress(&source).len() as u64) < source.len() as u64 / 4);
        assert_roundtrip(&source)?;
        let mixed_line = "fn check_node(id: u64, tag: u32) -> u64 { (id ^ tag.to_u64()) + 17 }\n";
        let mut mixed = cycle_bytes(mixed_line, 140_000);
        mixed.extend_from_slice(&vec![65; 131_072]);
        mixed.extend_from_slice(&repeat_unit(mixed_line.as_bytes(), 400));
        assert!((compress(&mixed).len() as u64) < mixed.len() as u64 / 20);
        assert_roundtrip(&mixed)?;
        let noise192 = xorshift_bytes(196_608, 0x9e37_79b9_7f4a_7c15);
        let enc_n = compress(&noise192);
        assert!((enc_n.len() as u64) <= noise192.len() as u64 + 32);
        assert_dec_eq(&enc_n, DEFAULT_MAX_OUT, &noise192)?;
        let rnd64 = xorshift_bytes(65_536, 0xf00d_cafe_beef_1234);
        let z_rnd = compress(&rnd64);
        assert_eq!(
            ((z_rnd[inspect_frame_header(&z_rnd)?.header_len as usize] >> 1) & 3),
            0
        );
        assert_dec_eq(&z_rnd, DEFAULT_MAX_OUT, &rnd64)?;
        let per: Vec<u8> = (0u64..393_216)
            .map(|i| (((i % 4_096) * 31 + 7) & 255) as u8)
            .collect::<Vec<_>>();
        let enc_p = compress(&per);
        assert!(enc_p.len() < 4_200);
        assert_dec_eq(&enc_p, DEFAULT_MAX_OUT, &per)?;
        let mut ov_src: Vec<u8> = Vec::<u8>::with_capacity((300 * 1_024) as usize);
        for i in 0u64..64 {
            ov_src.push((33 + i * 7) as u8);
        }
        let ov_dists: [u64; 4] = [1, 7, 33, 64];
        while (ov_src.len() as u64) < 300 * 1_024 {
            ov_src.push(
                ov_src[(ov_src.len() as u64
                    - ov_dists[((ov_src.len() as u64 / 4_096) % ov_dists.len() as u64) as usize])
                    as usize],
            );
        }
        assert!((compress(&ov_src).len() as u64) < ov_src.len() as u64 / 8);
        assert_roundtrip(&ov_src)?;
        let big48: Vec<u8> = (0u64..49_152)
            .map(|i| {
                (if (i % 19) < 11 {
                    97 + ((i * 3) % 13)
                } else {
                    48 + (i % 10)
                }) as u8
            })
            .collect::<Vec<_>>();
        let z_big = encode_one(
            &big48,
            EncodeOptions {
                window_log: 12,
                checksum: true,
                content_size: Some(big48.len() as u64),
            },
        )?;
        assert_dec_eq(&z_big, DEFAULT_MAX_OUT, &big48)?;
        Ok(())
    });
}

#[test]
fn zstd_framing_helpers_validate_magic_header_lengths_descriptors_window_limits_blocks_and_scan_frame()
 {
    rt::testing::check(|| {
        assert_eq!(SKIPPABLE_MAGIC_MIN, 0x184d_2a50);
        assert_eq!(SKIPPABLE_MAGIC_MAX, 0x184d_2a5f);
        assert!(!is_skippable_magic(0x184d_2a4f));
        for m in 0x184d_2a50u64..=0x184d_2a5f {
            assert!(is_skippable_magic(m));
            let mut sk: Vec<u8> = Vec::new();
            put(&mut sk, m, 4);
            put(&mut sk, 0, 4);
            assert_eq!(decompress(&sk, 0)?.len() as u64, 0);
        }
        assert!(!is_skippable_magic(0x184d_2a60));
        assert!(!is_skippable_magic(FRAME_MAGIC));
        assert!(!is_skippable_magic(0));
        let skip = concat(&[&hex("502a4d1803000000010203"), &compress(b"ok")]);
        assert_dec_eq(&skip, 2, b"ok")?;
        expect_err(
            "truncated block header",
            decompress(&hex("28b52ffd0000"), 64).err(),
            Error::Truncated,
        );
        expect_err(
            "rle cap 4",
            decompress(&hex("28b52ffd000043000041"), 4).err(),
            Error::OutputTooLarge,
        );
        for &zhex in [
            "28b52ffd2100010900005a",
            "28b52ffd220000010900005a",
            "28b52ffd2300000000010900005a",
        ]
        .iter()
        {
            let f = hex(zhex);
            assert_stream_eq(
                &f,
                1,
                DecodeOptions {
                    max_out: DEFAULT_MAX_OUT,
                    max_window: 8_388_608,
                    reject_large_window: false,
                },
                &decompress(&f, 64)?,
                1,
            )?;
            assert_dec_eq(&f, 64, &[0x5a])?;
        }
        expect_err(
            "nonzero dict id",
            stream_err(
                &hex("28b52ffd2107010900005a"),
                DecodeOptions {
                    max_out: DEFAULT_MAX_OUT,
                    max_window: 8_388_608,
                    reject_large_window: false,
                },
            ),
            Error::UnsupportedDict,
        );
        assert_dec_eq(&hex("28b52ffd005019000068690a"), 64, b"hi\n")?;
        let mut big_raw = hex("28b52ffd0050");
        put(&mut big_raw, (100u64 << 3) | 1, 3);
        for _ in 0u64..100 {
            big_raw.push(97);
        }
        expect_err(
            "stream hi raw over cap",
            decompress(&big_raw, 64).err(),
            Error::OutputTooLarge,
        );
        for df in 0u64..4 {
            let db: u64 = if df == 3 { 4 } else { df };
            for sf in 0u64..4 {
                for sg in 0u64..2 {
                    let single = sg == 1;
                    let (wb, sb): (u64, u64) = (
                        if single { 0 } else { 1 },
                        if sf == 0 {
                            if single { 1 } else { 0 }
                        } else {
                            1u64 << sf
                        },
                    );
                    let desc = ((sf << 6) | (sg << 5) | df) as u8;
                    assert_eq!(frame_header_len(desc)?, 1 + wb + db + sb);
                    expect_err(
                        "reserved desc",
                        frame_header_len(desc | 8).err(),
                        Error::Corrupt,
                    );
                }
            }
        }
        let dict_ids: [u32; 7] = [0, 1, 255, 256, 65_535, 65_536, 0x1234_5678];
        let sizes: [Option<u64>; 9] = [
            None,
            Some(0),
            Some(255),
            Some(256),
            Some(65_791),
            Some(65_792),
            Some(0xffff_ffff),
            Some(0x1_0000_0000),
            Some(u64::MAX),
        ];
        let mut hdr: Vec<u8> = Vec::<u8>::with_capacity(18);
        for &did in dict_ids.iter() {
            for &sz in sizes.iter() {
                for &allow_single in [false, true].iter() {
                    for &ck in [false, true].iter() {
                        hdr.clear();
                        write_frame_header(
                            EncodeOptions {
                                window_log: 17,
                                checksum: ck,
                                content_size: sz,
                            },
                            did,
                            allow_single,
                            &mut hdr,
                        );
                        let want_single = match sz {
                            Some(n) => allow_single && n <= 131_072,
                            None => false,
                        };
                        let want_win: u64 = match sz {
                            Some(n) => {
                                if want_single {
                                    n
                                } else {
                                    131_072
                                }
                            }
                            None => 131_072,
                        };
                        let (fi, fd) = (
                            inspect_frame_header(&hdr)?,
                            parse_frame_descriptor(&(&hdr)[4..hdr.len()])?,
                        );
                        assert!(
                            fi == (FrameHeaderInfo {
                                dict_id: did,
                                has_checksum: ck,
                                single_segment: want_single,
                                window: want_win,
                                content_size: sz,
                                header_len: hdr.len() as u64
                            })
                        );
                        assert!(
                            fd == (FrameHeaderInfo {
                                dict_id: did,
                                has_checksum: ck,
                                single_segment: want_single,
                                window: want_win,
                                content_size: sz,
                                header_len: hdr.len() as u64 - 4
                            })
                        );
                        assert_eq!(frame_header_len(hdr[4])?, fd.header_len);
                    }
                }
            }
        }
        let width_cases: [(u64, bool, u64, u8); 6] = [
            (255, true, 6, 0),
            (256, true, 7, 1),
            (65_791, true, 8, 1),
            (65_792, true, 10, 2),
            (12, false, 10, 2),
            (1_000, false, 10, 2),
        ];
        for &(n, allow_s, want_len, want_sf) in width_cases.iter() {
            hdr.clear();
            write_frame_header(
                EncodeOptions {
                    window_log: 12,
                    checksum: false,
                    content_size: Some(n),
                },
                0,
                allow_s,
                &mut hdr,
            );
            assert_eq!(hdr.len() as u64, want_len);
            assert_eq!((hdr[4] >> 6), want_sf);
            if n == 256 {
                assert_eq!(hdr[5], 0);
                assert_eq!(hdr[6], 0);
            }
            if n == 65_791 {
                assert_eq!(hdr[6], 0xff);
                assert_eq!(hdr[7], 0xff);
            }
            if !allow_s {
                assert_eq!((hdr[4] & 32), 0);
            }
        }
        hdr.clear();
        write_frame_header(
            EncodeOptions {
                window_log: 27,
                checksum: false,
                content_size: None,
            },
            0,
            true,
            &mut hdr,
        );
        assert_eq!(inspect_frame_header(&hdr)?.window, 134_217_728);
        assert_dec_eq(&hex("28b52ffd00a809000078"), 64, b"x")?;
        assert_eq!(
            inspect_frame_header(&hex(WIN31_A_HEX))?.window,
            MAX_DECODE_WINDOW
        );
        let wd_cases: [(u8, u64); 4] = [
            (0xa8, MAX_DECODE_WINDOW),
            (0xa9, 2_415_919_104),
            (0xaf, 4_026_531_840),
            (0x0b, 2_816),
        ];
        for &(wd, want_w) in wd_cases.iter() {
            assert_eq!(parse_frame_descriptor(&[0x00, wd])?.window, want_w);
        }
        expect_err(
            "desc log 32",
            parse_frame_descriptor(&[0x00, 0xb0]).err(),
            Error::Corrupt,
        );
        expect_err(
            "desc reserved",
            parse_frame_descriptor(&[0x08, 0x00]).err(),
            Error::Corrupt,
        );
        let (w41, w32) = (hex(WIN41_A_HEX), hex("28b52ffd00b009000041"));
        expect_stream_errs(&[
            (Str::lit("stream log 41"), &w41[..], Error::Corrupt),
            (Str::lit("stream log 32"), &w32[..], Error::Corrupt),
        ]);
        expect_err("oneshot log 41", decompress(&w41, 64).err(), Error::Corrupt);
        let uncapped = DecodeOptions {
            max_out: 64,
            max_window: u64::MAX,
            reject_large_window: false,
        };
        for &wd in [0xa9u8, 0xaf].iter() {
            let bad: [u8; 10] = [0x28, 0xb5, 0x2f, 0xfd, 0x00, wd, 0x09, 0x00, 0x00, 0x41];
            expect_err("win31 mant dec", decompress(&bad, 64).err(), Error::Corrupt);
            expect_err(
                "win31 mant inspect",
                inspect_frame_header(&bad).err(),
                Error::Corrupt,
            );
            expect_err(
                "win31 mant stream",
                stream_err(&bad, uncapped),
                Error::Corrupt,
            );
        }
        hdr.clear();
        write_frame_header(
            EncodeOptions {
                window_log: 12,
                checksum: true,
                content_size: Some(u64::MAX),
            },
            0x1234_5678,
            false,
            &mut hdr,
        );
        assert_eq!(hdr.len() as u64, 18);
        for cut in 0..hdr.len() as u64 {
            expect_err(
                "inspect trunc",
                inspect_frame_header(&(&hdr)[..cut as usize]).err(),
                Error::Truncated,
            );
        }
        for cut in 0..(hdr.len() as u64 - 4) {
            expect_err(
                "desc trunc",
                parse_frame_descriptor(&(&hdr)[4..(4 + cut) as usize]).err(),
                Error::Truncated,
            );
        }
        expect_err(
            "block short",
            parse_block_header(&[0x01, 0x00], BLOCK_MAX).err(),
            Error::Truncated,
        );
        let b_raw: [u8; 3] = [((5u64 << 3) | 1) as u8, 0, 0];
        let bh_raw = parse_block_header(&b_raw, 5)?;
        assert!(bh_raw.last);
        assert!(matches!(bh_raw.kind, BlockKind::Raw));
        assert_eq!(bh_raw.size, 5);
        assert_eq!(bh_raw.wire_len(), 5);
        let bh_rle = parse_block_header(
            &[((100u64 << 3) | 2) as u8, ((100u64 << 3) >> 8) as u8, 0],
            100,
        )?;
        assert!(!bh_rle.last);
        assert!(matches!(bh_rle.kind, BlockKind::Rle));
        assert_eq!(bh_rle.size, 100);
        assert_eq!(bh_rle.wire_len(), 1);
        expect_err(
            "block reserved",
            parse_block_header(&[0x06, 0, 0], BLOCK_MAX).err(),
            Error::Corrupt,
        );
        expect_err(
            "block over limit",
            parse_block_header(&b_raw, 4).err(),
            Error::Corrupt,
        );
        let f1 = compress(b"alpha beta gamma delta");
        let (sinfo, slen) = scan_frame(&f1)?;
        assert_eq!(slen, f1.len() as u64);
        assert!(sinfo.has_checksum);
        assert_eq!(sinfo.dict_id, 0);
        assert_eq!(scan_frame(&concat(&[&f1[..], &f1[..]]))?.1, f1.len() as u64);
        for cut in 0..f1.len() as u64 {
            expect_err(
                "scan trunc",
                scan_frame(&(&f1)[..cut as usize]).err(),
                Error::Truncated,
            );
        }
        expect_err(
            "scan skip",
            scan_frame(&[0x5f, 0x2a, 0x4d, 0x18, 0, 0, 0, 0]).err(),
            Error::BadMagic,
        );
        expect_err(
            "scan trunc raw",
            scan_frame(&hex("28b52ffd000081000041")).err(),
            Error::Truncated,
        );
        let mb = hex("28b52ffd0200341222000041010000");
        let (mb_info, mb_len) = scan_frame(&mb)?;
        assert_eq!(mb_len, mb.len() as u64);
        assert_eq!(mb_info.dict_id, 0x1234);
        assert!(!mb_info.has_checksum);
        Ok(())
    });
}

#[test]
fn zstd_one_shot_encoding_writes_compact_headers_up_to_4_mib_and_clamps_back_references_to_the_4_mib_window()
 {
    rt::testing::check(|| {
        let (win_max, want_wd, max_n) = (
            1u64 << ONESHOT_WINDOW_LOG,
            ((ONESHOT_WINDOW_LOG - MIN_WINDOW_LOG) << 3) as u8,
            9_437_184u64,
        );
        let mut buf: Vec<u8> = vec![7; max_n as usize];
        set_entries(&mut buf[..max_n as usize], &[(1, 8), (4_194_304, 9)]);
        let (mut scratch, mut into_buf) = (CompressScratch::new(), Vec::new());
        for &n in [
            0u64, 1, 7, 8, 255, 256, 65_791, 65_792, 4_194_304, 4_194_305, max_n,
        ]
        .iter()
        {
            let slice = &(&buf)[..n as usize];
            let packed = compress_with_scratch(slice, &mut scratch);
            let (info, flen) = scan_frame(&packed)?;
            let want_single = n <= win_max;
            let want_win: u64 = if want_single { n } else { win_max };
            assert_eq!(flen, packed.len() as u64);
            assert!(
                info == (FrameHeaderInfo {
                    dict_id: 0,
                    has_checksum: true,
                    single_segment: want_single,
                    window: want_win,
                    content_size: Some(n),
                    header_len: if n < 256 {
                        6
                    } else if n < 65_792 {
                        7
                    } else if want_single {
                        9
                    } else {
                        10
                    }
                })
            );
            assert_eq!(
                packed[4],
                (if n < 256 {
                    0x24
                } else if n < 65_792 {
                    0x64
                } else if want_single {
                    0xa4
                } else {
                    0x84
                })
            );
            if !want_single {
                assert_eq!(packed[5], want_wd);
            }
            assert_dec_eq(&packed, n, slice)?;
            if n == 0 || n == 256 || n == 4_194_305 {
                assert!(&compress(slice) == &packed);
                into_buf.clear();
                assert_eq!(compress_into(slice, &mut into_buf), packed.len() as u64);
                assert!(&into_buf == &packed);
                into_buf.clear();
                assert_eq!(
                    compress_with_scratch_into(slice, &mut scratch, &mut into_buf),
                    packed.len() as u64
                );
                assert!(&into_buf == &packed);
            }
            if n == 1 || n == 256 || n == 4_194_305 {
                expect_err(
                    "oneshot cap -1",
                    decompress(&packed, n - 1).err(),
                    Error::OutputTooLarge,
                );
                let (_, total, frames) = stream_decode_probe(
                    &packed,
                    65_536,
                    DecodeOptions::strict_window(n, want_win),
                )?;
                assert_eq!(total, n);
                assert_eq!(frames, 1);
                expect_err(
                    "oneshot win -1",
                    stream_decode_probe(
                        &packed,
                        65_536,
                        DecodeOptions::strict_window(n, want_win - 1),
                    )
                    .err(),
                    Error::WindowTooLarge,
                );
            }
            if n == max_n {
                assert_stream_eq(
                    &packed,
                    65_536,
                    DecodeOptions::strict_window(n, 8_388_608),
                    slice,
                    1,
                )?;
                expect_err(
                    "9m win -1",
                    stream_decode_probe(
                        &packed,
                        65_536,
                        DecodeOptions::strict_window(n, win_max - 1),
                    )
                    .err(),
                    Error::WindowTooLarge,
                );
                expect_err(
                    "9m bad ck",
                    decompress(&flipped_last(&packed, 0x80), n).err(),
                    Error::ChecksumMismatch,
                );
            }
        }
        let mut hdr: Vec<u8> = Vec::<u8>::with_capacity(16);
        let hdr_cases: [(u64, u64, u8); 2] = [(0xffff_ffff, 10, 0x84), (0x1_0000_0000, 14, 0xc4)];
        for &(csz, wlen, wfhd) in hdr_cases.iter() {
            hdr.clear();
            write_frame_header(
                EncodeOptions {
                    window_log: ONESHOT_WINDOW_LOG,
                    checksum: true,
                    content_size: Some(csz),
                },
                0,
                true,
                &mut hdr,
            );
            let hi = inspect_frame_header(&hdr)?;
            assert_eq!(hdr[4], wfhd);
            assert_eq!(hdr[5], want_wd);
            assert!(
                hi == (FrameHeaderInfo {
                    dict_id: 0,
                    has_checksum: true,
                    single_segment: false,
                    window: win_max,
                    content_size: Some(csz),
                    header_len: wlen
                })
            );
        }
        let (needle_len, mut data) = (4_096u64, vec![0; max_n as usize]);
        let (na, nb, nc) = (
            xorshift_bytes(needle_len, 0x1111_2222_3333_4444),
            xorshift_bytes(needle_len, 0x5555_6666_7777_8888),
            xorshift_bytes(needle_len, 0x9999_aaaa_bbbb_cccc),
        );
        for i in 0..needle_len {
            data[i as usize] = na[i as usize];
            data[(win_max + i) as usize] = na[i as usize];
            data[(BLOCK_MAX + i) as usize] = nb[i as usize];
            data[(win_max + BLOCK_MAX + 1 + i) as usize] = nb[i as usize];
            data[(2 * BLOCK_MAX + i) as usize] = nc[i as usize];
            data[(max_n - needle_len + i) as usize] = nc[i as usize];
        }
        let packed_l = compress(&data);
        let (linfo, lflen) = scan_frame(&packed_l)?;
        assert_eq!(lflen, packed_l.len() as u64);
        assert!(!linfo.single_segment);
        assert_eq!(linfo.window, win_max);
        assert!(linfo.has_checksum);
        let (mut at, mut blk_idx) = (linfo.header_len, 0u64);
        let (mut b32, mut b33, mut b71): (u64, u64, u64) = (0, 0, 0);
        loop {
            let bh = parse_block_header(&(&packed_l)[at as usize..packed_l.len()], BLOCK_MAX)?;
            let wlen = bh.wire_len();
            if blk_idx == 32 || blk_idx == 33 || blk_idx == 71 {
                assert!(matches!(bh.kind, BlockKind::Compressed));
                if blk_idx == 32 {
                    b32 = wlen;
                } else if blk_idx == 33 {
                    b33 = wlen;
                } else {
                    b71 = wlen;
                }
            }
            at += 3 + wlen;
            blk_idx += 1;
            if bh.last {
                break;
            }
        }
        assert_eq!(blk_idx, 72);
        assert!(b32 < 1_024);
        assert!(b33 > needle_len);
        assert!(b71 > needle_len);
        assert_dec_eq(&packed_l, max_n, &data)?;
        assert_stream_eq(
            &packed_l,
            131_072,
            DecodeOptions::strict_window(max_n, win_max),
            &data,
            1,
        )?;
        expect_err(
            "clamp win -1",
            stream_decode_probe(
                &packed_l,
                131_072,
                DecodeOptions::strict_window(max_n, win_max - 1),
            )
            .err(),
            Error::WindowTooLarge,
        );
        Ok(())
    });
}

#[test]
fn zstd_accepts_two_byte_zero_and_one_sequence_counts_and_rejects_reserved_bits_bad_entropy_and_cross_frame_reuse()
 {
    rt::testing::check(|| {
        for row in REJECT_VECTORS.iter() {
            expect_err(
                row.label,
                decompress(&hex(row.wire_hex), row.max_out).err(),
                row.want,
            );
        }
        for phex in MALFORMED_ENTROPY_HEX.iter().copied() {
            let (payload, mut frame) = (hex(phex), hex("28b52ffd0000"));
            push_block(&mut frame, ((payload.len() as u64) << 3) | 5, &payload);
            expect_err(
                "bad entropy",
                decompress(&frame, 1_024).err(),
                Error::Corrupt,
            );
        }
        for &mm in [0xc0u8, 0x30, 0x0c].iter() {
            expect_err(
                "repeat first block",
                decompress(
                    &[0x28, 0xb5, 0x2f, 0xfd, 0, 0, 0x25, 0, 0, 0, 1, mm, 0x01],
                    64,
                )
                .err(),
                Error::Corrupt,
            );
        }
        assert_eq!(
            decompress(
                &hex("28b52ffd000085000066000380100100010001000506070100"),
                1_024
            )?
            .len() as u64,
            6
        );
        // Two-byte zero sequence count preserves sequence tables across blocks for Repeat_Mode (#2399).
        let rep_2399 =
            hex("28b52ffd000054000018616263015403020006240000082180003d00001861626301fc06");
        assert_dec_eq(&rep_2399, 1_024, b"abcabc!abcabc")?;
        assert_stream_eq(
            &rep_2399,
            1,
            DecodeOptions {
                max_out: DEFAULT_MAX_OUT,
                max_window: 8_388_608,
                reject_large_window: false,
            },
            b"abcabc!abcabc",
            1,
        )?;
        let rle_lit = decompress(&hex("28b52ffd00004500001961015403000001"), 1_024)?;
        assert_eq!(rle_lit.len() as u64, 6);
        for &b in rle_lit.iter() {
            assert_eq!(b, 97);
        }
        let (zero2, one2) = (
            zd_single_compressed_frame(b"\x18abc\x80\x00"),
            zd_single_compressed_frame(b"\x18abc\x80\x01\x54\x03\x02\x00\x06"),
        );
        assert_dec_eq(&zero2, 3, b"abc")?;
        assert_stream_eq(
            &zero2,
            1,
            DecodeOptions {
                max_out: DEFAULT_MAX_OUT,
                max_window: 8_388_608,
                reject_large_window: false,
            },
            b"abc",
            1,
        )?;
        assert_dec_eq(&one2, 6, b"abcabc")?;
        assert_stream_eq(
            &one2,
            1,
            DecodeOptions {
                max_out: DEFAULT_MAX_OUT,
                max_window: 8_388_608,
                reject_large_window: false,
            },
            b"abcabc",
            1,
        )?;
        let (short2, extra2) = (
            zd_single_compressed_frame(b"\x18abc\x80"),
            zd_single_compressed_frame(b"\x18abc\x80\x00\x00"),
        );
        expect_err(
            "2b seq short",
            decompress(&short2, 3).err(),
            Error::Truncated,
        );
        expect_err(
            "2b seq short stream",
            stream_err(
                &short2,
                DecodeOptions {
                    max_out: DEFAULT_MAX_OUT,
                    max_window: 8_388_608,
                    reject_large_window: false,
                },
            ),
            Error::Truncated,
        );
        expect_err("2b seq extra", decompress(&extra2, 3).err(), Error::Corrupt);
        expect_err(
            "2b seq extra stream",
            stream_err(
                &extra2,
                DecodeOptions {
                    max_out: DEFAULT_MAX_OUT,
                    max_window: 8_388_608,
                    reject_large_window: false,
                },
            ),
            Error::Corrupt,
        );
        assert_dec_eq(
            &hex(
                "28b52ffd0000500000303132333435363738393c0000000154000000013c0000000154000100033d000000015400010002",
            ),
            1_024,
            b"0123456789678678888",
        )?;
        let (zero_off, mut past_win) = (hex(ZERO_OFF_HEX), hex("28b52ffd0000"));
        put(&mut past_win, 1_024u64 << 3, 3);
        for _ in 0u64..1_024 {
            past_win.push(65);
        }
        let (mut sbytes, mut fb) = (Vec::new(), FwdBits { bits: 0, used: 0 });
        fwd_put(&mut sbytes, &mut fb, 4, 10);
        fwd_finish_sentinel(&mut sbytes, &mut fb);
        let blk = build_rle_seq_payload(b"", 1, 0, 10, 0, &sbytes);
        push_block(&mut past_win, ((blk.len() as u64) << 3) | 5, &blk);
        let (p_start, p_frame) = (
            make_rle_seq_frame(b"abc", 4, 3, b"", FcsMode::Omit),
            concat(&[
                &compress(b"abcdef"),
                &make_rle_seq_frame(b"x", 2, 3, b"", FcsMode::Omit),
            ]),
        );
        expect_dec_errs(&[
            (Str::lit("zero off"), &zero_off[..], 1_024, Error::Corrupt),
            (Str::lit("past start"), &p_start[..], 1_024, Error::Corrupt),
            (Str::lit("past frame"), &p_frame[..], 1_024, Error::Corrupt),
            (Str::lit("past win"), &past_win[..], 4_096, Error::Corrupt),
        ]);
        let ck_bad: Vec<u8> = flipped_last(
            &stream_encode(
                b"checksum me",
                3,
                EncodeOptions {
                    window_log: 17,
                    checksum: true,
                    content_size: None,
                },
            )?,
            1,
        );
        let (xfs, xfh, jzh) = (
            hex(XF_SEQ_HEX),
            hex(XF_HUFF_HEX),
            concat(&[&compress(b"abc"), &zero_off[..]]),
        );
        let (bmg, dfr) = (hex(BAD_MAGIC_HEX), hex(DICT_FRAME_HEX));
        expect_stream_errs(&[
            (Str::lit("stream xf seq"), &xfs[..], Error::Corrupt),
            (Str::lit("stream xf huff"), &xfh[..], Error::Corrupt),
            (Str::lit("stream zero hist"), &zero_off[..], Error::Corrupt),
            (Str::lit("stream joined zh"), &jzh[..], Error::Corrupt),
            (
                Str::lit("stream bad ck"),
                &ck_bad[..],
                Error::ChecksumMismatch,
            ),
            (Str::lit("stream bad magic"), &bmg[..], Error::BadMagic),
            (Str::lit("stream dict"), &dfr[..], Error::UnsupportedDict),
        ]);
        let mut encoded = compress(b"abcdefg");
        for n in 0..encoded.len() as u64 {
            expect_err(
                "prefix trunc",
                decompress(&(&encoded)[..n as usize], 64).err(),
                Error::Truncated,
            );
        }
        let at_105__ = (inspect_frame_header(&encoded)?.header_len + 3) as usize;
        encoded[at_105__] ^= 1;
        expect_err(
            "payload flip ck",
            decompress(&encoded, 64).err(),
            Error::ChecksumMismatch,
        );
        Ok(())
    });
}

#[test]
fn zstd_enforces_max_out_as_a_hard_bound_from_zero_through_frames_above_default_max_out() {
    rt::testing::check(|| {
        let (empty_frame, one_raw, one_rle) = (
            compress(b""),
            hex("28b52ffd200109000041"),
            hex("28b52ffd00000b000041"),
        );
        assert_eq!(decompress(&empty_frame, 0)?.len() as u64, 0);
        assert_eq!(decompress(&hex("502a4d1800000000"), 0)?.len() as u64, 0);
        expect_err(
            "one raw cap 0",
            decompress(&one_raw, 0).err(),
            Error::OutputTooLarge,
        );
        expect_err(
            "one rle cap 0",
            decompress(&one_rle, 0).err(),
            Error::OutputTooLarge,
        );
        assert_eq!(decompress(&one_raw, 1)?.len() as u64, 1);
        assert_eq!(decompress(&one_rle, 1)?.len() as u64, 1);
        let (mut quiet, mut none) = (
            Decoder::with_options(DecodeOptions {
                max_out: 0,
                max_window: 8_388_608,
                reject_large_window: false,
            }),
            Vec::new(),
        );
        quiet.push(&empty_frame, &mut none)?;
        assert_eq!(quiet.finish(&mut none)?, 0);
        assert_eq!(none.len() as u64, 0);
        let (mut capped, mut cap_out) = (
            Decoder::with_options(DecodeOptions {
                max_out: 0,
                max_window: 8_388_608,
                reject_large_window: false,
            }),
            Vec::new(),
        );
        expect_err(
            "stream cap 0",
            capped.push(&compress(b"hello zstd\n"), &mut cap_out).err(),
            Error::OutputTooLarge,
        );
        assert_eq!(cap_out.len() as u64, 0);
        let frame = compress(b"hello hello hello");
        let joined = concat(&[&frame[..], &frame[..]]);
        assert_eq!(decompress(&joined, 34)?.len() as u64, 34);
        expect_err(
            "concat cap 33",
            decompress(&joined, 33).err(),
            Error::OutputTooLarge,
        );
        expect_err(
            "frame bad ck",
            decompress(&flipped_last(&frame, 1), 64).err(),
            Error::ChecksumMismatch,
        );
        let rle_1600 = hex("28b52ffd00000219004103190041");
        expect_err(
            "rle 1600 cap 1024",
            decompress(&rle_1600, 1_024).err(),
            Error::OutputTooLarge,
        );
        assert_eq!(decompress(&rle_1600, 1_600)?.len() as u64, 1_600);
        let fox = repeat_unit(b"the quick brown fox jumps over the lazy dog\n", 400);
        assert_eq!(fox.len() as u64, 17_600);
        let fox_frame = compress(&fox);
        expect_err(
            "fox cap 0",
            decompress(&fox_frame, 0).err(),
            Error::OutputTooLarge,
        );
        let (fox_exact, fox_def) = (
            decompress(&fox_frame, fox.len() as u64)?,
            decompress(&fox_frame, DEFAULT_MAX_OUT)?,
        );
        assert!(&fox_exact == &fox);
        assert!(&fox_def == &fox_exact);
        expect_err(
            "fox cap -1",
            decompress(&fox_frame, fox.len() as u64 - 1).err(),
            Error::OutputTooLarge,
        );
        assert_stream_eq(
            &fox_frame,
            4_099,
            DecodeOptions {
                max_out: u64::MAX,
                max_window: 8_388_608,
                reject_large_window: false,
            },
            &fox,
            1,
        )?;
        assert!(matches!(
            stream_decode_probe(
                &fox_frame,
                4_099,
                DecodeOptions {
                    max_out: 0,
                    max_window: 8_388_608,
                    reject_large_window: false
                }
            )
            .err(),
            Some(_)
        ));
        let raw_1m: Vec<u8> = vec![65; 1_048_576];
        let bomb = compress(&raw_1m);
        assert!(bomb.len() < 8_192);
        assert!(bomb.len() as u64 * 128 < raw_1m.len() as u64);
        let h0 = rt::perf::heap_bytes();
        let e_bomb = decompress(&bomb, 0).err();
        assert!(rt::perf::heap_bytes().saturating_sub(h0) <= 1_048_576);
        expect_err("1m bomb cap 0", e_bomb, Error::OutputTooLarge);
        assert_eq!(
            decompress(&bomb, raw_1m.len() as u64)?.len() as u64,
            raw_1m.len() as u64
        );
        expect_err(
            "1m bomb cap -1",
            decompress(&bomb, raw_1m.len() as u64 - 1).err(),
            Error::OutputTooLarge,
        );
        let (trunc_1tb, empty_1tb, stream_1tb) = (
            hex("28b52ffde00000000000010000"),
            hex("28b52ffde00000000000010000010000"),
            hex("28b52ffdc0000000000000010000010000"),
        );
        let hdr_p1 = hex("28b52ffde00100000400000000");
        expect_dec_errs(&[
            (
                Str::lit("1tb trunc def"),
                &trunc_1tb[..],
                DEFAULT_MAX_OUT,
                Error::OutputTooLarge,
            ),
            (
                Str::lit("1tb trunc max"),
                &trunc_1tb[..],
                u64::MAX,
                Error::Truncated,
            ),
            (
                Str::lit("1tb empty def"),
                &empty_1tb[..],
                DEFAULT_MAX_OUT,
                Error::OutputTooLarge,
            ),
            (
                Str::lit("1tb empty max"),
                &empty_1tb[..],
                u64::MAX,
                Error::Corrupt,
            ),
            (
                Str::lit("1tb stream max"),
                &stream_1tb[..],
                u64::MAX,
                Error::Corrupt,
            ),
            (
                Str::lit("def+1 cap def"),
                &hdr_p1[..],
                DEFAULT_MAX_OUT,
                Error::OutputTooLarge,
            ),
            (
                Str::lit("def+1 cap +1"),
                &hdr_p1[..],
                DEFAULT_MAX_OUT + 1,
                Error::Truncated,
            ),
            (
                Str::lit("def+1 cap max"),
                &hdr_p1[..],
                u64::MAX,
                Error::Truncated,
            ),
        ]);
        assert_dec_eq(&hex("28b52ffd00881100006f6b"), DEFAULT_MAX_OUT, b"ok")?;
        let mut big = concat(&[
            &hex("28b52ffd0080"),
            &repeat_unit(&[0x02, 0x00, 0x10, 0x5a], 512),
        ]);
        big.extend_from_slice(&[0x0b, 0x00, 0x00, 0x21]);
        expect_err(
            "64m+1 cap def",
            decompress(&big, DEFAULT_MAX_OUT).err(),
            Error::OutputTooLarge,
        );
        let dec_big = decompress(&big, DEFAULT_MAX_OUT + 1)?;
        assert_eq!(dec_big.len() as u64, DEFAULT_MAX_OUT + 1);
        assert_eq!(dec_big[0], 0x5a);
        assert_eq!(dec_big[DEFAULT_MAX_OUT as usize], 0x21);
        Ok(())
    });
}

#[test]
fn zstd_rejects_unreachable_content_sizes_and_literal_bombs_without_eager_heap_allocation() {
    rt::testing::check(|| {
        let bomb16 = hex("28b52ffde00000000100000000010000");
        let bomb528 = zero_padded(&bomb16, 512);
        let (bomb_rle1, bomb_mtrunc) = (
            hex("28b52ffde000000001000000000b000041"),
            hex("28b52ffde0000000010000000008000041"),
        );
        let (concat_bomb, rle_lit_bomb, ck_bomb) = (
            concat(&[&compress(b"z"), &bomb16[..]]),
            hex("28b52ffd00002d00000d00204100"),
            hex("28b52ffde40000000100000000010000"),
        );
        let h0 = rt::perf::heap_bytes();
        let (e0, e1, e2, e3) = (
            decompress(&bomb16, DEFAULT_MAX_OUT).err(),
            decompress(&bomb528, DEFAULT_MAX_OUT).err(),
            decompress(&bomb_rle1, DEFAULT_MAX_OUT).err(),
            decompress(&bomb_mtrunc, DEFAULT_MAX_OUT).err(),
        );
        let (e4, e5, e6, e7) = (
            decompress(&concat_bomb, DEFAULT_MAX_OUT).err(),
            decompress(&rle_lit_bomb, DEFAULT_MAX_OUT).err(),
            decompress(&rle_lit_bomb, 64).err(),
            decompress(&ck_bomb, DEFAULT_MAX_OUT).err(),
        );
        assert!(rt::perf::heap_bytes().saturating_sub(h0) < 4_096);
        let b_errs: [(Str, Option<Error>, Error); 8] = [
            (Str::lit("bomb16"), e0, Error::Corrupt),
            (Str::lit("bomb528"), e1, Error::Corrupt),
            (Str::lit("bomb_rle1"), e2, Error::Corrupt),
            (Str::lit("bomb_mtrunc"), e3, Error::Truncated),
            (Str::lit("concat_bomb"), e4, Error::Corrupt),
            (Str::lit("rle_lit def"), e5, Error::Corrupt),
            (Str::lit("rle_lit 64"), e6, Error::Corrupt),
            (Str::lit("ck_bomb"), e7, Error::Corrupt),
        ];
        for (lbl, got, want) in b_errs.iter() {
            expect_err(lbl, *got, *want);
        }
        let pfx16 = hex("28b52ffde00000000100000000");
        let mb_res = zero_padded(
            &concat(&[&pfx16[..], &[0x02, 0x00, 0x10, 0x41, 0x06, 0x00, 0x00]]),
            509,
        );
        let mb_empty = zero_padded(&concat(&[&pfx16[..], &[0x02, 0x00, 0x10, 0x41]]), 512);
        let mb_skip = zero_padded(
            &hex("28b52ffde00000000100000000000000010000502a4d18f8010000"),
            504,
        );
        let (comp_2b, h4_bomb, fcs_max) = (
            hex("28b52ffde000000200000000001500000000"),
            hex("28b52ffd00384d00000e00e0000080100100"),
            hex("28b52ffde0ffffffffffffffff010000"),
        );
        let m_cases: [(Str, &[u8], u64, Error); 5] = [
            (Str::lit("mb_res"), &mb_res[..], 262_144, Error::Corrupt),
            (
                Str::lit("mb_empty"),
                &mb_empty[..],
                262_144,
                Error::Truncated,
            ),
            (Str::lit("mb_skip"), &mb_skip[..], 0, Error::Corrupt),
            (Str::lit("comp_2b"), &comp_2b[..], 0, Error::Corrupt),
            (Str::lit("h4_bomb"), &h4_bomb[..], 8_192, Error::Truncated),
        ];
        for (lbl, wire_b, max_b, want) in m_cases.iter() {
            let ab = rt::perf::heap_bytes();
            let eb = decompress(wire_b, DEFAULT_MAX_OUT).err();
            assert!(rt::perf::heap_bytes().saturating_sub(ab) <= *max_b);
            expect_err(lbl, eb, *want);
        }
        expect_dec_errs(&[
            (
                Str::lit("fcs_max 0"),
                &fcs_max[..],
                0,
                Error::OutputTooLarge,
            ),
            (
                Str::lit("fcs_max def"),
                &fcs_max[..],
                DEFAULT_MAX_OUT,
                Error::OutputTooLarge,
            ),
            (
                Str::lit("fcs_max u64max"),
                &fcs_max[..],
                u64::MAX,
                Error::Corrupt,
            ),
        ]);
        let mut raw = text_lines(28_000);
        for k in 0u64..123 {
            raw.push((k * 17 + 5) as u8);
        }
        let wire = compress(&raw);
        let s0 = rt::perf::heap_bytes();
        let dec = decompress(&wire, DEFAULT_MAX_OUT)?;
        let s1 = rt::perf::heap_bytes();
        assert!(&dec == &raw);
        assert!(s1.saturating_sub(s0) <= raw.len() as u64 + 524_288);
        expect_err(
            "lie fcs",
            decompress(&hex("28b52ffd80386400000043060041"), DEFAULT_MAX_OUT).err(),
            Error::Corrupt,
        );
        let rle64 = make_rle_frame(512, 0, 0x00, FcsMode::Emit);
        let mut junk: Vec<u8> = vec![0xff; rle64.len() + 4_194_304];
        for i in 0..rle64.len() as u64 {
            junk[i as usize] = rle64[i as usize];
        }
        assert_eq!(
            frame_prealloc_cap(&junk, 10, 67_108_864, BLOCK_MAX, true),
            SAFE_PREALLOC_CAP
        );
        Ok(())
    });
}

#[test]
fn zstd_validates_multi_block_xxh64_checksums_copy_match_overlap_and_fill_buf_fast() {
    rt::testing::check(|| {
        let mut empty_mb = hex("28b52ffd843800000000000000000000010000");
        put(&mut empty_mb, rt::hash::xxh64(b"", 0) & 0xffff_ffff, 4);
        assert_eq!(decompress(&empty_mb, DEFAULT_MAX_OUT)?.len() as u64, 0);
        expect_err(
            "empty_mb bad ck",
            decompress(&flipped_last(&empty_mb, 0x80), DEFAULT_MAX_OUT).err(),
            Error::ChecksumMismatch,
        );
        let (tl, nb) = (text_lines(4_096), noise_bytes(37_123));
        let mut mixed = concat(&[&tl[..], &nb[..]]);
        mixed.extend_from_slice(&(&tl)[..19_001]);
        let mwire = compress(&mixed);
        let (mut sdec, mut sout) = (Decoder::new(), Vec::new());
        sdec.push(&mwire, &mut sout)?;
        assert_eq!(sdec.finish(&mut sout)?, mixed.len() as u64);
        assert!(&sout == &mixed);
        assert_dec_eq(&mwire, DEFAULT_MAX_OUT, &mixed)?;
        let sizes: [u64; 10] = [1, 7, 15, 31, 32, 33, 127, 255, 256, 257];
        let (mut full, mut uframe): (Vec<u8>, Vec<u8>) =
            (Vec::new(), vec![0x28, 0xb5, 0x2f, 0xfd, 0x04, 0x28]);
        for si in 0..sizes.len() as u64 {
            let sz = sizes[si as usize];
            put(
                &mut uframe,
                (sz << 3) | (if si + 1 == sizes.len() as u64 { 1 } else { 0 }),
                3,
            );
            for _ in 0..sz {
                let b = (((full.len() as u64 * 131 + 17) ^ (si * 29)) & 255) as u8;
                full.push(b);
                uframe.push(b);
            }
        }
        put(&mut uframe, rt::hash::xxh64(&full, 0) & 0xffff_ffff, 4);
        let udec = decompress(&concat(&[&uframe[..], &uframe[..]]), DEFAULT_MAX_OUT)?;
        assert_appended(&udec, &full, &full);
        expect_err(
            "unaligned bad ck",
            decompress(&flipped_last(&uframe, 1), DEFAULT_MAX_OUT).err(),
            Error::ChecksumMismatch,
        );
        for &period in [2u64, 3, 5, 7, 8, 257, 9_000, 17_249].iter() {
            let (total, mut out_b) = (70_000u64, vec![0; 70_000]);
            for k in 0..period {
                out_b[k as usize] = (((k * 97 + 13) ^ (k >> 4)) & 255) as u8;
            }
            copy_match_overlap(&mut out_b, period, period, total - period);
            let ov = &out_b[..total as usize];
            for k in 0..total {
                let j = k % period;
                assert_eq!(ov[k as usize], (((j * 97 + 13) ^ (j >> 4)) & 255) as u8);
            }
        }
        let mut rb: Vec<u8> = vec![0; 65_537];
        fill_buf_fast(&mut rb, 0, 65_537, 0xa5);
        let rv = &rb[..65_537];
        for &k in [0u64, 16_383, 16_384, 65_536].iter() {
            assert_eq!(rv[k as usize], 0xa5);
        }
        Ok(())
    });
}

#[test]
fn zstd_decodes_direct_1_stream_and_4_stream_huffman_frames_and_rejects_malformed_weight_headers() {
    rt::testing::check(|| {
        let mut one = hex("28b52ffd0000");
        put(&mut one, (56u64 << 3) | 4, 3);
        put(&mut one, 2 | (12u64 << 4) | (52u64 << 14), 3);
        one.push(225);
        for _ in 0u64..48 {
            one.push(0);
        }
        one.extend_from_slice(&[1, 0x55, 0x15, 0]);
        put(&mut one, (6u64 << 3) | 5, 3);
        push_block(&mut one, 3 | (12u64 << 4) | (2u64 << 14), &[0x55, 0x15, 0]);
        let dec_one = decompress(&one, 1_024)?;
        assert_eq!(dec_one.len() as u64, 24);
        for i in 0..dec_one.len() as u64 {
            assert_eq!(dec_one[i as usize], (97 + (i % 2)) as u8);
        }
        let dec_four = decompress(&make_4stream_frame(12, 60, 1, &[10, 10, 10, 10]), 1_024)?;
        assert_eq!(dec_four.len() as u64, 12);
        for i in 0..dec_four.len() as u64 {
            assert_eq!(dec_four[i as usize], (if i % 3 == 1 { 98 } else { 97 }));
        }
        let (pats, mut big_body) = ([0x55, 0xaa, 0x33, 0xcc], Vec::<u8>::with_capacity(48));
        for &pat in pats.iter() {
            for _ in 0u64..11 {
                big_body.push(pat);
            }
            big_body.push(0x80 | (pat & 0x7f));
        }
        let four_big = make_4stream_frame(380, 104, 12, &big_body);
        let dec_big = decompress(&four_big, 1_024)?;
        assert_eq!(dec_big.len() as u64, 380);
        for s in 0..pats.len() as u64 {
            let pat = pats[s as usize] as u64;
            for j in 0u64..95 {
                assert_eq!(
                    dec_big[(s * 95 + j) as usize],
                    (97 + ((pat >> (7 - ((j + 1) & 7))) & 1)) as u8
                );
            }
        }
        assert!(matches!(
            decompress(&(&four_big)[..four_big.len() - 5], 1_024).err(),
            Some(Error::Truncated | Error::Corrupt)
        ));
        let mut h4_s6 = hex("28b52ffd000085000066000380100100010001000404040100");
        assert_eq!(decompress(&h4_s6, 64)?.len() as u64, 6);
        h4_s6[23] = 0x03;
        expect_err(
            "h4_s6 trailing bits",
            decompress(&h4_s6, 64).err(),
            Error::Corrupt,
        );
        assert_eq!(
            decompress(
                &hex("28b52ffd000085000096000380100100010001000808080100"),
                64
            )?
            .len() as u64,
            9
        );
        let mut mh = fresh_huff();
        for &hdr in [0u8, 1, 2, 5, 12].iter() {
            let hu = hdr as u64;
            let mut payload: Vec<u8> = Vec::new();
            put(&mut payload, 2 | (16u64 << 4) | ((hu + 3) << 14), 3);
            payload.push(hdr);
            for j in 0..(hu + 2) {
                payload.push(((j * 37) ^ 0x55) as u8);
            }
            let mut ha: u64 = 3;
            assert!(matches!(
                huff_read(&payload, &mut ha, 0, &mut mh).err(),
                Some(Error::Corrupt | Error::Truncated)
            ));
            payload.push(0);
            let bad = zd_single_compressed_frame(&payload);
            assert!(matches!(
                decompress(&bad, 4_096).err(),
                Some(Error::Corrupt | Error::Truncated)
            ));
        }
        Ok(())
    });
}

#[test]
fn zstd_predefined_fse_tables_packed_sequence_entries_length_luts_and_repeat_offset_updates_match_rfc_8878()
 {
    rt::testing::check(|| {
        assert_predef_pair(SeqStream::Ll, &PREDEF_LL_COUNTS, 6)?;
        assert_predef_pair(SeqStream::Of, &PREDEF_OF_COUNTS, 5)?;
        assert_predef_pair(SeqStream::Ml, &PREDEF_ML_COUNTS, 6)?;
        for s in 0u64..36 {
            let e = LL_PACK[s as usize];
            assert_eq!(e, pack_seq_entry(0, s, 0, 0));
            assert!(((e as i64) < 0) == (s >= 16));
        }
        for s in 0u64..32 {
            let e = OF_PACK[s as usize];
            assert_eq!(e, pack_seq_entry(1, s, 0, 0));
            assert!(((e as i64) < 0) == (s <= 1));
            assert_eq!(
                (e & 0xffff_ffff),
                (if s >= 2 { (1u64 << s) - 3 } else { 1u64 << s })
            );
        }
        for s in 0u64..53 {
            let e = ML_PACK[s as usize];
            assert_eq!(e, pack_seq_entry(2, s, 0, 0));
            assert!(((e as i64) < 0) == (s >= 30));
        }
        for len in 0..LL_CODE_LUT.len() as u64 {
            let code = LL_CODE_LUT[len as usize] as u64;
            assert!(LL_BASE[code as usize] <= len);
            assert!(len < LL_BASE[(code + 1) as usize]);
        }
        for len in 0u64..3 {
            assert_eq!(ML_CODE_LUT[len as usize], 0);
        }
        for len in 3..ML_CODE_LUT.len() as u64 {
            let code = ML_CODE_LUT[len as usize] as u64;
            assert!(ML_BASE[code as usize] <= len);
            assert!(len < ML_BASE[(code + 1) as usize]);
        }
        for &len in [
            0u64, 15, 16, 17, 23, 24, 31, 32, 47, 48, 63, 64, 127, 128, 4_095, 4_096, 65_535,
            65_536, 131_068,
        ]
        .iter()
        {
            let c = ll_code(len);
            assert!(LL_BASE[c as usize] <= len);
            assert!(len - LL_BASE[c as usize] < (1u64 << LL_BITS[c as usize]));
        }
        for &len in [
            3u64, 34, 35, 36, 42, 43, 50, 51, 98, 99, 130, 131, 258, 259, 4_099, 65_538, 65_539,
            131_072,
        ]
        .iter()
        {
            let c = ml_code(len);
            assert!(ML_BASE[c as usize] <= len);
            assert!(len - ML_BASE[c as usize] < (1u64 << ML_BITS[c as usize]));
        }
        let (mut r0, mut r1, mut r2): (u64, u64, u64) = (10, 20, 30);
        for &step in REP_STEPS.iter() {
            assert_eq!(
                resolve_offset_branchless(step.ov, step.ll, &mut r0, &mut r1, &mut r2),
                step.out
            );
            assert_eq!(r0, step.r0);
            assert_eq!(r1, step.r1);
            assert_eq!(r2, step.r2);
        }
        Ok(())
    });
}

#[test]
fn zstd_fse_normalization_descriptions_custom_tables_and_stream_selection_preserve_low_counts_and_beat_baselines()
 {
    rt::testing::check(|| {
        for &kind in [FseHistKind::Linear, FseHistKind::Skewed, FseHistKind::Mod3].iter() {
            let mut hist: [u64; 64] = [0u64; 64];
            match kind {
                FseHistKind::Linear => {
                    for s in 0u64..32 {
                        hist[s as usize] = 1 + s * 7;
                    }
                }
                FseHistKind::Skewed => {
                    set_entries(&mut hist, &[(0, 5_000), (9, 900), (40, 7), (63, 1)])
                }
                FseHistKind::Mod3 => {
                    for s in 0u64..40 {
                        hist[s as usize] = if s % 3 == 0 { 1 } else { 200 - s };
                    }
                }
            }
            let mut counts: [i64; 64] = [0i64; 64];
            let (acc, clen) = fse_normalize(hist, 63, 9, &mut counts);
            assert!(acc >= 5);
            assert!(acc <= 9);
            let mut dst: Vec<u8> = Vec::new();
            assert_fse_desc_rt(counts, clen, acc, 9, &mut dst)?;
        }
        let (mut low, mut dst_low) = ([0i64; 64], Vec::new());
        set_entries(&mut low, &[(0, -1), (1, 31)]);
        assert_fse_desc_rt(low, 2, 5, 9, &mut dst_low)?;
        let mut bad_counts: [i16; 64] = [0i16; 64];
        expect_err(
            "fse acc > max",
            fse_read_err(&[0x0f, 0x00], 11, 6, &mut bad_counts),
            Error::Corrupt,
        );
        expect_err(
            "fse trunc",
            fse_read_err(&[0x00], 35, 9, &mut bad_counts),
            Error::Truncated,
        );
        for &distinct in [2u64, 3, 5, 9, 33].iter() {
            let (mut hist, mut counts) = ([0u64; 64], [0i64; 64]);
            for s in 0..distinct {
                hist[s as usize] = 1_000 / (s + 1) + 1;
            }
            let (acc, clen) = fse_normalize(hist, distinct - 1, 9, &mut counts);
            assert!(acc >= 5);
            assert!(acc <= 9);
            let mut t = fse_table_new();
            assert!(fse_table_custom(counts, clen, acc, &mut t)?);
            assert_eq!(t.size, (1u64 << acc));
            let (mut syms, mut next, mut state_nb, mut state_base) =
                ([0u8; 512], [0u64; 64], [0u8; 512], [0u16; 512]);
            fse_spread(counts, clen, acc, 9, &mut syms, &mut next)?;
            for i in 0..t.size {
                let sym = syms[i as usize] as u64;
                let n = next[sym as usize];
                next[sym as usize] = n + 1;
                let bits = acc - log2(n);
                state_nb[i as usize] = bits as u8;
                state_base[i as usize] = ((n << bits) - t.size) as u16;
            }
            let mut total: u64 = 0;
            for s in 0..clen {
                total += t.count[s as usize] as u64;
            }
            assert_eq!(total, t.size);
            assert_fse_steps(&t, clen, state_nb, state_base, 256);
        }
        let (mut tmp, mut ft) = (Vec::new(), fresh_fse_triple());
        let (e64, e16) = (&[], &[]);
        let rle_raw: Vec<SeqCode> = (0u64..160)
            .map(|_| SeqCode {
                a: 4,
                b: 8,
                c: 16,
                pad: 0,
            })
            .collect::<Vec<_>>();
        let mut rle_seqs: Vec<SeqCode> = rle_raw.iter().map(|&s| s).collect::<Vec<_>>();
        let rle_n = rle_raw.len() as u64;
        let (mut rle_out, mut pre_out): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
        let rle_m = emit_sequences_quad(
            &mut rle_out,
            &mut rle_seqs[..rle_n as usize],
            rle_n,
            0,
            [0u64; 3],
            [0u64; 3],
            e64,
            e16,
            e16,
            &mut ft,
            &mut tmp,
        )?;
        assert_eq!((rle_m & 3), 1);
        assert_eq!(((rle_m >> 4) & 3), 1);
        assert_eq!(((rle_m >> 8) & 3), 1);
        assert!(encode_seqs_predef(&rle_raw, &mut pre_out));
        assert!(rle_out.len() > 2);
        assert!(rle_out.len() as u64 - 2 < pre_out.len() as u64);
        let (mut pre_ll, mut pre_of, mut pre_ml): (Vec<u64>, Vec<u64>, Vec<u64>) =
            (Vec::new(), Vec::new(), Vec::new());
        for s in 0u64..36 {
            for _ in 0..PREDEF_ENC_LL.count[s as usize] as u64 {
                pre_ll.push(s);
            }
        }
        for s in 0u64..29 {
            for _ in 0..PREDEF_ENC_OF.count[s as usize] as u64 {
                pre_of.push(s);
            }
        }
        for s in 0u64..53 {
            for _ in 0..PREDEF_ENC_ML.count[s as usize] as u64 {
                pre_ml.push(s);
            }
        }
        let (mut pd_seqs, mut pd_raw) = (Vec::with_capacity(128), Vec::with_capacity(128));
        for i in 0u64..128 {
            let sc = SeqCode {
                a: LL_BASE[pre_ll[(i % pre_ll.len() as u64) as usize] as usize] as u32,
                b: ML_BASE[pre_ml[(i % pre_ml.len() as u64) as usize] as usize] as u32,
                c: (1u64 << pre_of[(i % pre_of.len() as u64) as usize]) as u32,
                pad: 0,
            };
            pd_seqs.push(sc);
            pd_raw.push(sc);
        }
        let (mut sel_out, mut cust_out, mut ref_pre): (Vec<u8>, Vec<u8>, Vec<u8>) =
            (Vec::new(), Vec::new(), Vec::new());
        let sel_m = emit_sequences_quad(
            &mut sel_out,
            &mut pd_seqs[..128],
            128,
            0,
            [0u64; 3],
            [0u64; 3],
            e64,
            e16,
            e16,
            &mut ft,
            &mut tmp,
        )?;
        assert_eq!((sel_m & 3), 0);
        assert_eq!(((sel_m >> 4) & 3), 0);
        assert_eq!(((sel_m >> 8) & 3), 0);
        assert!(encode_seqs_custom(&pd_raw, &mut cust_out)?);
        assert!(encode_seqs_predef(&pd_raw, &mut ref_pre));
        assert_eq!(sel_out.len() as u64, ref_pre.len() as u64 + 2);
        assert!(sel_out.len() as u64 - 2 < cust_out.len() as u64);
        let (mut c_bal, mut c_skew) = ([0i64; 64], [0i64; 64]);
        set_entries(&mut c_bal, &[(0, 16), (1, 16)]);
        set_entries(&mut c_skew, &[(0, 31), (1, 1)]);
        let (mut d_bal, mut d_skew): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
        fse_write_desc(c_bal, 2, 5, &mut d_bal);
        fse_write_desc(c_skew, 2, 5, &mut d_skew);
        assert_eq!(d_bal.len() as u64, 2);
        assert_eq!(d_skew.len() as u64, 2);
        assert!(fse_min_desc_bytes(5, 2) <= 2);
        let (mut prev_t, mut out_t, mut sc) =
            (fse_table_new(), fse_table_new(), comp_scratch_new());
        assert!(fse_table_custom(c_skew, 2, 5, &mut prev_t)?);
        fse_save_prev(0, &mut prev_t, &mut sc);
        let (pd, po, pc) = (
            &sc.prev_fse_delta[..192],
            &sc.prev_fse_occ[..1_728],
            &sc.prev_fse_cost[..192],
        );
        let (mut h10, mut h15, mut hrep) = ([0u64; 64], [0u64; 64], [0u64; 64]);
        set_entries(&mut h10, &[(0, 10), (1, 10)]);
        set_entries(&mut h15, &[(0, 1), (1, 14)]);
        set_entries(&mut hrep, &[(0, 31), (1, 1)]);
        let (mut dst10, mut dst15, mut dst_rep): (Vec<u8>, Vec<u8>, Vec<u8>) =
            (Vec::new(), Vec::new(), Vec::new());
        let (m10, ok10) = fse_select_stream(
            0,
            h10,
            20,
            true,
            sc.prev_fse_log[0],
            sc.prev_fse_size[0],
            pd,
            po,
            pc,
            &mut out_t,
            &mut tmp,
            &mut dst10,
        )?;
        assert!(ok10);
        assert_eq!(m10, 2);
        assert_eq!(dst10.len() as u64, 2);
        assert_eq!(out_t.log, 5);
        assert_eq!(out_t.count[0], 16);
        assert_eq!(out_t.count[1], 16);
        let (m15, ok15) = fse_select_stream(
            0,
            h15,
            15,
            true,
            sc.prev_fse_log[0],
            sc.prev_fse_size[0],
            pd,
            po,
            pc,
            &mut out_t,
            &mut tmp,
            &mut dst15,
        )?;
        assert!(ok15);
        assert_eq!(m15, 2);
        assert!(dst15.len() as u64 >= fse_min_desc_bytes(5, 2));
        let (mrep, okrep) = fse_select_stream(
            0,
            hrep,
            32,
            true,
            sc.prev_fse_log[0],
            sc.prev_fse_size[0],
            pd,
            po,
            pc,
            &mut out_t,
            &mut tmp,
            &mut dst_rep,
        )?;
        assert!(okrep);
        assert_eq!(mrep, 3);
        assert_eq!(dst_rep.len() as u64, 0);
        let (mut trim_h, mut trim_c) = ([0u64; 64], [0i64; 64]);
        trim_h[0] = 10_000;
        for s in 1u64..21 {
            trim_h[s as usize] = 1;
        }
        let (tacc, tclen) = fse_normalize_ex(trim_h, 20, 5, true, &mut trim_c);
        assert_eq!(tacc, 5);
        assert_eq!(tclen, 21);
        let (mut sum, mut saw_neg) = (0u64, false);
        for s in 0..tclen {
            let cv = trim_c[s as usize];
            assert!(cv >= -1);
            if cv == -1 {
                saw_neg = true;
                sum += 1;
            } else {
                sum += cv as u64;
            }
        }
        assert!(saw_neg);
        assert_eq!(sum, 32);
        let (mut zhist, mut zc) = ([0u64; 64], [0i64; 64]);
        assert_eq!(fse_normalize_ex(zhist, 0, 5, true, &mut zc).0, 0);
        zhist[3] = 42;
        assert_eq!(fse_normalize_ex(zhist, 3, 5, true, &mut zc).0, 0);
        Ok(())
    });
}

#[test]
fn zstd_emit_sequences_quad_handles_4_way_histogram_tails_60_bit_and_63_bit_extras_prefixes_and_log2_q12_any()
 {
    rt::testing::check(|| {
        let (mut tmp, mut ft) = (Vec::new(), fresh_fse_triple());
        let (e64, e16) = (&[], &[]);
        let (predef_rows, pl_log, po_log, pm_log) = load_predef_seq_tables()?;
        for cnt in 1u64..10 {
            let (mut q, mut r) = (
                Vec::with_capacity(cnt as usize),
                Vec::with_capacity(cnt as usize),
            );
            for i in 0..cnt {
                let sc = SeqCode {
                    a: (if (i & 1) == 0 { 0 } else { 19 + i }) as u32,
                    b: (if i % 3 == 0 { 4 } else { 40 + i * 7 }) as u32,
                    c: (1 + i * 13) as u32,
                    pad: 0,
                };
                q.push(sc);
                r.push(sc);
            }
            let (mut qout, mut rout): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
            let qm = emit_sequences_quad(
                &mut qout,
                &mut q[..cnt as usize],
                cnt,
                0,
                [0u64; 3],
                [0u64; 3],
                e64,
                e16,
                e16,
                &mut ft,
                &mut tmp,
            )?;
            assert!(qm != 0);
            assert_seq_section(&qout, &r)?;
            assert!(encode_seqs_predef(&r, &mut rout));
            if (qm & 0xfff) == 0 {
                assert_eq!(qout.len() as u64, rout.len() as u64 + 1);
                assert!(&(&qout)[1..qout.len()] == &rout);
            }
        }
        let (mut raw_wide, mut pk_wide) = (Vec::new(), Vec::new());
        for k in 0u64..16 {
            let (ll, ml, ov) = (
                if (k & 1) == 0 { 65_536 + k * 997 } else { k },
                if (k & 2) == 0 {
                    65_539 + k * 1_301
                } else {
                    3 + k
                },
                (1u64 << (13 + (k % 16))) + k * 7_919,
            );
            raw_wide.push(SeqCode {
                a: ll as u32,
                b: ml as u32,
                c: ov as u32,
                pad: 0,
            });
            pk_wide.push(pack_seq_extra(ll, ml, ov));
        }
        for pad_ov in 1u64..9 {
            let r2: Vec<SeqCode> = vec![
                SeqCode {
                    a: 131_069,
                    b: 131_072,
                    c: ((1u64 << 28) + 0x05a5_5a5a) as u32,
                    pad: 0,
                },
                SeqCode {
                    a: 1,
                    b: 4,
                    c: ((1u64 << pad_ov) - 1) as u32,
                    pad: 0,
                },
            ];
            let p2 = pack_seqs_copy(&r2);
            assert_eq!((p2[0].c as u64 >> 24), 60);
            let (mut b2, mut pft2) = (Vec::new(), predef_fse_triple());
            assert!(fse_emit_sequences_quad(&p2, 2, &mut pft2, &mut b2));
            assert_seq_stream(
                &b2,
                &predef_rows[..SEQ_TABLES_LEN as usize],
                pl_log,
                po_log,
                pm_log,
                &r2,
            )?;
        }
        let (mut wb_out, mut pftw) = (Vec::new(), predef_fse_triple());
        assert!(fse_emit_sequences_quad(
            &pk_wide,
            pk_wide.len() as u64,
            &mut pftw,
            &mut wb_out
        ));
        assert_seq_stream(
            &wb_out,
            &predef_rows[..SEQ_TABLES_LEN as usize],
            pl_log,
            po_log,
            pm_log,
            &raw_wide,
        )?;
        let (mut cof_counts, mut cof_i16) = ([0i64; 64], [0i16; 64]);
        for k in 0u64..8 {
            cof_counts[k as usize] = 2;
            cof_i16[k as usize] = 2;
        }
        cof_counts[31] = 16;
        cof_i16[31] = 16;
        let (mut cof, mut cof_rows, mut p_at) = (fse_table_new(), Vec::new(), 0u64);
        assert!(fse_table_custom(cof_counts, 32, 5, &mut cof)?);
        let (mut c_ll_m, mut c_of_m, mut c_ml_m) = (seq_meta_new(), seq_meta_new(), seq_meta_new());
        sequence_table(b"", &mut p_at, 0, 0, &mut c_ll_m, &mut cof_rows)?;
        seq_table_from_i16(1, cof_i16, 32, 5, &mut cof_rows, &mut c_of_m)?;
        sequence_table(b"", &mut p_at, 0, 2, &mut c_ml_m, &mut cof_rows)?;
        let (p63_all, p63_pat) = (
            pack_seq_extra(131_071, 131_074, 0xffff_ffff),
            pack_seq_extra(65_536 + 0xa55a, 65_539 + 0x5aa5, 0xe965_a3c7),
        );
        assert_eq!((p63_all.c as u64 >> 24), 63);
        assert_eq!(p63_all.a, 0xffff_ffff);
        assert_eq!(p63_all.b, 0x7fff_ffff);
        assert_eq!((p63_pat.c as u64 >> 24), 63);
        assert_eq!((p63_pat.b as u64 >> 28), 6);
        let mut pft63 = FseTriple {
            ll: PREDEF_ENC_LL,
            of: cof,
            ml: PREDEF_ENC_ML,
        };
        for pad_oc in 0u64..8 {
            let r63: Vec<SeqCode> = vec![
                SeqCode {
                    a: 131_071,
                    b: 131_074,
                    c: 0xffff_ffff,
                    pad: 0,
                },
                SeqCode {
                    a: 65_536 + 0xa55a,
                    b: 65_539 + 0x5aa5,
                    c: 0xe965_a3c7,
                    pad: 0,
                },
                SeqCode {
                    a: 1,
                    b: 4,
                    c: ((1u64 << (pad_oc + 1)) - 1) as u32,
                    pad: 0,
                },
            ];
            let mut got63: Vec<u8> = Vec::new();
            assert!(fse_emit_sequences_quad(
                &pack_seqs_copy(&r63),
                3,
                &mut pft63,
                &mut got63
            ));
            assert_seq_stream(
                &got63,
                &cof_rows[..SEQ_TABLES_LEN as usize],
                c_ll_m.log,
                c_of_m.log,
                c_ml_m.log,
                &r63,
            )?;
        }
        let wide_r: Vec<SeqCode> = vec![
            SeqCode {
                a: 65_536,
                b: 65_539,
                c: 4_194_304,
                pad: 0,
            },
            SeqCode {
                a: 131_071,
                b: 131_074,
                c: 0xffff_ffff,
                pad: 0,
            },
            SeqCode {
                a: 1,
                b: 4,
                c: 3,
                pad: 0,
            },
            SeqCode {
                a: 65_536 + 0x1234,
                b: 65_539 + 0xedcb,
                c: 0xf123_4567,
                pad: 0,
            },
        ];
        let mut wide_q: Vec<SeqCode> = wide_r.iter().map(|&s| s).collect::<Vec<_>>();
        let mut wout: Vec<u8> = Vec::new();
        let wm = emit_sequences_quad(
            &mut wout,
            &mut wide_q[..4],
            4,
            0,
            [0u64; 3],
            [0u64; 3],
            e64,
            e16,
            e16,
            &mut ft,
            &mut tmp,
        )?;
        assert!((wm & (1u64 << 12)) != 0);
        assert_eq!(((wm >> 4) & 3), 2);
        assert_seq_section(&wout, &wide_r)?;
        let combo = text_lines(4_000);
        for off in 0u64..8 {
            let sub = &(&combo)[off as usize..(combo.len() as u64 - off) as usize];
            assert_dec_eq(&compress(sub), sub.len() as u64, sub)?;
        }
        assert_eq!(log2_q12_any(1), 0);
        assert_eq!(log2_q12_any(512), (9u64 << 12));
        let q513 = log2_q12_any(513);
        assert!(q513 >= (9u64 << 12));
        assert!(q513 <= (9u64 << 12) + 26);
        assert_eq!(log2_q12_any(131_072), (17u64 << 12));
        assert!(log2_q12_any(u64::MAX) >= (63u64 << 12));
        let (pre, seqs) = (
            [0xaa, 0xbb, 0xcc],
            [pack_seq_extra(4, 8, 16), pack_seq_extra(5, 9, 32)],
        );
        for &bad_cnt in [0u64, 3, u64::MAX].iter() {
            let (mut dst, mut pft) = (vec![0xaa, 0xbb, 0xcc], predef_fse_triple());
            assert!(!fse_emit_sequences_quad(&seqs, bad_cnt, &mut pft, &mut dst));
            assert!(&dst == &pre);
        }
        let s_unit = pack_seq_extra(0, 3, 1);
        let (mut d_roll, mut ft_roll) = (vec![0xaa, 0xbb, 0xcc], predef_fse_triple());
        ft_roll.of.delta[0] = (ft_roll.of.delta[0] & 0xffff_ffff_0000_0000) | (1_024u64 << 16);
        assert!(!fse_emit_sequences_quad(
            &[s_unit, s_unit],
            2,
            &mut ft_roll,
            &mut d_roll
        ));
        assert!(&d_roll == &pre);
        let (mut got, mut fresh, mut ft_a, mut ft_b) = (
            vec![0xaa, 0xbb, 0xcc],
            Vec::new(),
            predef_fse_triple(),
            predef_fse_triple(),
        );
        assert!(fse_emit_sequences_quad(&seqs, 2, &mut ft_a, &mut got));
        assert!(fse_emit_sequences_quad(&seqs, 2, &mut ft_b, &mut fresh));
        assert!(!fresh.is_empty());
        assert_appended(&got, &pre, &fresh);
        Ok(())
    });
}

#[test]
fn zstd_huffman_builder_enforces_kraft_bounds_and_encodes_round_tripping_1_stream_4_stream_and_fse_literal_sections()
 {
    rt::testing::check(|| {
        let (mut two, mut zipf_h, flat, mut mix_h) =
            ([0u64; 256], [0u64; 256], [7u64; 256], [0u64; 256]);
        set_entries(&mut two, &[(97, 10), (98, 20)]);
        for i in 0u64..26 {
            zipf_h[(97 + i) as usize] = 1_000 / (i + 1);
        }
        set_entries(&mut mix_h, &[(65, 4_096), (66, 2_048)]);
        for s in 0u64..30 {
            mix_h[(67 + s) as usize] = 1 + (s & 3);
        }
        let mut lens: [u8; 256] = [0u8; 256];
        assert_huff_kraft(two, &mut lens, 2);
        assert_huff_kraft(zipf_h, &mut lens, 11);
        assert_huff_kraft(flat, &mut lens, 11);
        for &len_v in lens.iter() {
            assert_eq!(len_v, 8);
        }
        assert_huff_kraft(mix_h, &mut lens, 11);
        assert!(lens[65] <= 2);
        let (mut fib_h, mut fa, mut fb) = ([0u64; 256], 1, 1);
        for i in 0u64..20 {
            fib_h[i as usize] = fa;
            let fc = fa + fb;
            fa = fb;
            fb = fc;
        }
        assert_huff_kraft(fib_h, &mut lens, 11);
        let (mut wb, mut lbuf): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
        for &n in [17u64, 100, 500, 1_023, 1_024, 1_025, 4_096, 70_000, 131_072].iter() {
            let (mut src, mut state) = (Vec::<u8>::with_capacity((n + 1) as usize), 12_345u64);
            for _ in 0..n {
                state = (state * 48_271) % 2_147_483_647;
                let bk = (state >> 8) % 100;
                src.push(if bk < 40 {
                    32
                } else if bk < 70 {
                    101
                } else if bk < 90 {
                    116
                } else {
                    ((state >> 20) & 255) as u8
                });
            }
            let mut tbl = fresh_huff();
            assert_lit_section_roundtrip(
                &src,
                if n >= 500 {
                    LitExpect::HuffSmaller
                } else {
                    LitExpect::Any
                },
                &mut tbl,
                &mut lbuf,
            )?;
        }
        let odd_sizes: [u64; 5] = [31, 1_023, 1_025, 4_097, 16_385];
        for si in 0..odd_sizes.len() as u64 {
            let (mut src, mut st) = (
                Vec::<u8>::with_capacity(odd_sizes[si as usize] as usize),
                98_765 + si,
            );
            for _ in 0..odd_sizes[si as usize] {
                st = (st * 48_271) % 2_147_483_647;
                let r = st % 128;
                src.push(if r < 64 {
                    65
                } else if r < 96 {
                    66
                } else {
                    (67 + (st % 30)) as u8
                });
            }
            let mut tbl = fresh_huff();
            assert_lit_section_roundtrip(&src, LitExpect::Any, &mut tbl, &mut lbuf)?;
        }
        let mut checked: u64 = 0;
        for &n in [
            1_024u64, 1_027, 1_028, 1_031, 1_032, 1_033, 1_041, 4_100, 4_103, 4_109, 16_388,
            16_391, 16_397,
        ]
        .iter()
        {
            let seed: u64 = 0x9e37_79b9_7f4a_7c15 ^ (n * 131);
            for &kind in [LitEntropy::High, LitEntropy::Skewed].iter() {
                let src_vec = make_entropy_bytes(n, seed, kind);
                let (src, mut sec) = (&src_vec[..], Vec::new());
                assert!(emit_lit_section(src, &mut sec, &mut wb));
                let slen = sec.len() as u64;
                assert!(slen > 0);
                sec.push(0);
                let (mut tbl, mut at) = (fresh_huff(), 0u64);
                let span = literals(&sec, &mut at, BLOCK_MAX, BLOCK_MAX, &mut tbl, &mut lbuf)?;
                assert!(!span.is_raw);
                assert_eq!(span.len, src.len() as u64);
                assert_eq!(at, slen);
                assert!(&lbuf[span.start as usize..(span.start + span.len) as usize] == src);
                match kind {
                    LitEntropy::Skewed => {
                        if n >= 16_384 {
                            assert!(tbl.has_rows2);
                            assert!(tbl.rows2.len() >= 4_096);
                        } else {
                            assert!(!tbl.has_rows2);
                        }
                    }
                    LitEntropy::High => {
                        if n >= 4_096 {
                            assert!(!tbl.has_rows2);
                        }
                    }
                }
                expect_err(
                    "lit trunc",
                    lits_err(&(&sec)[..(slen - 1) as usize], &mut lbuf),
                    Error::Truncated,
                );
                sec[(slen - 1) as usize] = 0;
                expect_err("lit sent", lits_err(&sec, &mut lbuf), Error::Corrupt);
                checked += 1;
            }
        }
        assert_eq!(checked, 26);
        let (mut target_lens, mut sbuf, mut desc) = ([8u8; 256], Vec::new(), Vec::new());
        set_entries(&mut target_lens, &[(253, 0), (254, 7)]);
        assert!(huff_write_desc(target_lens, 255, 8, &mut desc, &mut sbuf));
        assert!(desc.len() >= 5);
        assert!(desc.len() < 16);
        let mut lits: Vec<u8> = Vec::<u8>::with_capacity(51_040);
        for s in 0u64..256 {
            let freq: u64 = if s == 253 {
                0
            } else if s == 252 {
                160
            } else if s == 254 {
                280
            } else {
                200
            };
            for _ in 0..freq {
                lits.push(s as u8);
            }
        }
        assert_eq!(lits.len() as u64, 51_040);
        let (mut prev_lens, mut prev_codes, mut new_lens, mut new_codes) =
            ([8u8; 256], [0u32; 256], [0u8; 256], [0u32; 256]);
        set_entries(&mut prev_lens, &[(252, 7), (253, 0)]);
        assert!(huff_codes_packed(prev_lens, 8, &mut prev_codes));
        let (mut pw, mut pkgs, mut blk): (Vec<u64>, Vec<u16>, Vec<u8>) =
            (Vec::new(), Vec::new(), Vec::new());
        assert!(emit_literal_section_fast(
            &mut blk,
            &lits,
            lits.len() as u64,
            &mut sbuf,
            &mut pw,
            &mut pkgs,
            true,
            &prev_lens,
            &prev_codes,
            &mut new_lens,
            &mut new_codes
        ));
        assert_eq!((blk[0] & 3), 2);
        assert_eq!(new_lens[254], 7);
        assert_eq!(new_lens[253], 0);
        assert_eq!(new_lens[252], 8);
        assert_eq!(new_lens[255], 8);
        assert!((blk.len() as u64) < lits.len() as u64 + 3);
        assert!(blk[5] < 128);
        Ok(())
    });
}

#[test]
fn zstd_huffman_decoders_verify_1_stream_4_stream_2_symbol_rows2_sentinel_guards_and_corrupt_tables()
 {
    rt::testing::check(|| {
        let (mut tbl, hdr2, mut at) = (fresh_huff(), [128, 0x10], 0);
        huff_read(&hdr2, &mut at, 0, &mut tbl)?;
        assert_eq!(at, 2);
        assert_eq!(tbl.log, 1);
        assert!(!tbl.has_rows2);
        huff_ensure_rows2(&mut tbl);
        assert!(tbl.has_rows2);
        assert_eq!(tbl.rows2.len() as u64, 4_096);
        let (hr, hr2) = (&tbl.rows[..2_048], &tbl.rows2[..4_096]);
        assert_huff4_cases(&HUFF4_SMALL, tbl.log, hr, hr2, Huff4Mode::Single)?;
        assert_huff4_cases(&HUFF4_PAD8, tbl.log, hr, hr2, Huff4Mode::Single)?;
        assert_huff4_cases(&HUFF4_U5, tbl.log, hr, hr2, Huff4Mode::Both)?;
        let exact120: Vec<u8> = (0u64..480).map(|i| ((i + 3) & 1) as u8).collect::<Vec<_>>();
        let ev = &exact120[..];
        let (s1, s2, s3, s4) = (
            encode_huff1_stream(ev, 0, 120),
            encode_huff1_stream(ev, 120, 120),
            encode_huff1_stream(ev, 240, 120),
            encode_huff1_stream(ev, 360, 120),
        );
        assert_eq!(s1.len() as u64, 16);
        assert_eq!(s1[15], 1);
        let (mut p120, mut o120) = (concat(&[&s1[..], &s2[..], &s3[..], &s4[..]]), vec![0; 480]);
        huff_4stream(&p120, 16, 16, 16, 120, 120, tbl.log, hr, &mut o120[..480])?;
        assert!(&o120 == ev);
        p120[63] = 0;
        expect_err(
            "p120 s4 sentinel",
            huff_4stream(&p120, 16, 16, 16, 120, 120, tbl.log, hr, &mut o120[..480]).err(),
            Error::Corrupt,
        );
        let (mut p4, mut o4): (Vec<u8>, Vec<u8>) = (vec![0; 64], vec![0; 480]);
        for &sp in [15u64, 31, 47, 63].iter() {
            p4[sp as usize] = 0x01;
        }
        huff_4stream(&p4, 16, 16, 16, 120, 120, tbl.log, hr, &mut o4[..480])?;
        for &sp in [15u64, 31, 47, 63].iter() {
            p4[sp as usize] = 0;
            expect_err(
                "h4 sentinel",
                huff_4stream(&p4, 16, 16, 16, 120, 120, tbl.log, hr, &mut o4[..480]).err(),
                Error::Corrupt,
            );
            p4[sp as usize] = 0x01;
        }
        let h4_bad: [(Str, u64, u64, u64, u64); 4] = [
            (Str::lit("h4 wrap s3"), u64::MAX - 31, 120, tbl.log, 2_048),
            (Str::lit("h4 log 12"), 16, 120, 12, 2_048),
            (Str::lit("h4 short rows"), 16, 120, 1, 2_047),
            (Str::lit("h4 bad last_n"), 16, 119, 1, 2_048),
        ];
        for (lbl, s3, ln, lg, rl) in h4_bad.iter() {
            expect_err(
                lbl,
                huff_4stream(
                    &p4,
                    16,
                    16,
                    *s3,
                    120,
                    *ln,
                    *lg,
                    &tbl.rows[..*rl as usize],
                    &mut o4[..480],
                )
                .err(),
                Error::Corrupt,
            );
        }
        for &r2_len in [2_048u64, 4_095].iter() {
            expect_err(
                "h4_2sym short rows2",
                huff_4stream_2sym(
                    &p4,
                    16,
                    16,
                    16,
                    120,
                    120,
                    1,
                    hr,
                    &tbl.rows2[..r2_len as usize],
                    &mut o4[..480],
                )
                .err(),
                Error::Corrupt,
            );
        }
        let (lits_a, lits_b): (Vec<u8>, Vec<u8>) = (
            (0u64..16_384)
                .map(|i| if (i & 3) == 0 { 66 } else { 65 })
                .collect::<Vec<_>>(),
            (0u64..16_384)
                .map(|i| {
                    if i % 3 == 0 {
                        90
                    } else if i % 3 == 1 {
                        89
                    } else {
                        88
                    }
                })
                .collect::<Vec<_>>(),
        );
        let (mut scratch_h, mut lbuf) = (fresh_huff(), Vec::new());
        assert_lit_section_roundtrip(&lits_a, LitExpect::Any, &mut scratch_h, &mut lbuf)?;
        assert!(scratch_h.has_rows2);
        let (mut zipf, mut st) = (Vec::<u8>::with_capacity(16_384), 54_321u64);
        for _ in 0u64..16_384 {
            st = (st * 48_271) % 2_147_483_647;
            let bk = (st >> 8) % 100;
            zipf.push(if bk < 45 {
                65
            } else if bk < 75 {
                66
            } else if bk < 90 {
                67
            } else {
                ((st >> 16) % 250) as u8
            });
        }
        assert_lit_section_roundtrip(&zipf, LitExpect::Any, &mut scratch_h, &mut lbuf)?;
        assert_lit_section_roundtrip(&lits_b, LitExpect::Any, &mut scratch_h, &mut lbuf)?;
        assert!(scratch_h.has_rows2);
        let mut at2: u64 = 0;
        huff_read(&hdr2, &mut at2, 0, &mut scratch_h)?;
        assert!(!scratch_h.has_rows2);
        let one_sz: [u64; 8] = [1, 2, 3, 4, 5, 7, 8, 17];
        for oi in 0..one_sz.len() as u64 {
            let n = one_sz[oi as usize];
            let p: Vec<u8> = (0..n).map(|i| ((i + oi) & 1) as u8).collect::<Vec<_>>();
            let (bs, mut ob) = (encode_huff1_stream(&p, 0, n), vec![0; n as usize]);
            huff_tail(
                &bs,
                n,
                0,
                rev_init(&bs)?,
                scratch_h.log,
                &scratch_h.rows[..2_048],
                &mut ob[..n as usize],
                0,
            )?;
            assert!(&ob == &p);
        }
        for (label, wire_hex, want) in BAD_HUFF_HEX.iter() {
            let mut ha = 0u64;
            expect_err(
                label,
                huff_read(&hex(wire_hex), &mut ha, 0, &mut scratch_h).err(),
                *want,
            );
        }
        let mut mid = xorshift_bytes(8_192, 0x1234_5678_9abc_def1);
        for i in 0..mid.len() as u64 {
            mid[i as usize] &= 31;
        }
        let (mut mtbl0, mut mlbuf) = (fresh_huff(), Vec::new());
        assert_lit_section_roundtrip(&mid, LitExpect::Any, &mut mtbl0, &mut mlbuf)?;
        assert!(!mtbl0.has_rows2);
        let (mut hi20, mut hs) = (Vec::<u8>::with_capacity(20_480), 0xfeed_beef_1234_5678u64);
        for _ in 0u64..20_480 {
            hs = xs_next(hs);
            hi20.push(((hs >> 16) & 63) as u8);
        }
        let mut htbl = fresh_huff();
        assert_lit_section_roundtrip(&hi20, LitExpect::Any, &mut htbl, &mut lbuf)?;
        assert!(!htbl.has_rows2);
        let (mut deep, mut deep3) = (
            Vec::<u8>::with_capacity(20_480),
            Vec::<u8>::with_capacity(20_480),
        );
        for i in 0u64..20_480 {
            let m = i & 2_047;
            let tail_sym: u8 = if m < 1_920 {
                7
            } else if m < 1_984 {
                8
            } else if m < 2_016 {
                9
            } else if m < 2_032 {
                10
            } else if m < 2_040 {
                11
            } else if m < 2_044 {
                12
            } else if m < 2_046 {
                13
            } else if m < 2_047 {
                14
            } else {
                15
            };
            deep3.push(if m < 1_792 { (m >> 8) as u8 } else { tail_sym });
            deep.push(if m < 1_024 {
                0
            } else if m < 1_536 {
                1
            } else if m < 1_792 {
                2
            } else {
                tail_sym - 4
            });
        }
        let (mut dtbl, mut mtbl) = (fresh_huff(), fresh_huff());
        assert_lit_section_roundtrip(&deep, LitExpect::Any, &mut dtbl, &mut lbuf)?;
        assert_lit_section_roundtrip(&deep3, LitExpect::Any, &mut mtbl, &mut lbuf)?;
        for &(lg, hr2_ok, r2n) in [
            (dtbl.log, dtbl.has_rows2, dtbl.rows2.len() as u64),
            (mtbl.log, mtbl.has_rows2, mtbl.rows2.len() as u64),
        ]
        .iter()
        {
            assert_eq!(lg, 11);
            assert!(hr2_ok);
            assert_eq!(r2n, 4_096);
        }
        let (mhr1, mhr2, mut seen_min, mut seen_l10) =
            (&mtbl.rows[..2_048], &mtbl.rows2[..4_096], 12u64, false);
        for k in 0u64..2_048 {
            let l1 = mhr1[k as usize] as u64 & 15;
            if l1 < seen_min {
                seen_min = l1;
            }
            if l1 == 10 || l1 == 11 {
                if l1 == 10 {
                    seen_l10 = true;
                }
                let (r2_0, r2_1) = (
                    mhr2[(k << 1) as usize] as u64,
                    mhr2[((k << 1) | 1) as usize] as u64,
                );
                assert_eq!((r2_0 & 15), l1);
                assert_eq!(((r2_0 >> 8) & 255), 8);
                assert_eq!((r2_1 & 15), l1);
                assert_eq!(((r2_1 >> 8) & 255), 8);
            }
        }
        assert_eq!(seen_min, 3);
        assert!(seen_l10);
        let (mut srows, mut smeta, mut scounts) = (Vec::new(), seq_meta_new(), [0i16; 64]);
        scounts[0] = 16;
        scounts[1] = 16;
        seq_table_from_i16(0, scounts, 2, 5, &mut srows, &mut smeta)?;
        assert_eq!(srows.len() as u64, SEQ_TABLES_LEN);
        assert_eq!(smeta.log, 5);
        Ok(())
    });
}

#[test]
fn zstd_decodes_overlapping_short_offsets_and_fused_sequence_hot_slow_and_tail_boundaries() {
    rt::testing::check(|| {
        let tail_mark: [u8; 5] = [0xde, 0xad, 0xbe, 0xef, 0x55];
        for &d in [1u64, 2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 33].iter() {
            let seed: Vec<u8> = (0..d)
                .map(|k| ((k * 37 + 11) & 255) as u8)
                .collect::<Vec<_>>();
            for &ml in [3u64, 4, 7, 8, 9, 15, 16, 17, 31, 32, 33, 64, 65, 300].iter() {
                let f1 = make_rle_seq_frame(&seed, d, ml, b"", FcsMode::Emit);
                let out1 = decompress(&f1, DEFAULT_MAX_OUT)?;
                assert_eq!(out1.len() as u64, d + ml);
                for i in 0..out1.len() as u64 {
                    assert_eq!(out1[i as usize], seed[(i % d) as usize]);
                }
                let f2 = make_rle_seq_frame(&seed, d, ml, &tail_mark, FcsMode::Omit);
                let out2 = decompress(&f2, DEFAULT_MAX_OUT)?;
                assert_eq!(out2.len() as u64, d + ml + 5);
                for i in 0..(d + ml) {
                    assert_eq!(out2[i as usize], seed[(i % d) as usize]);
                }
                assert!(&(&out2)[(d + ml) as usize..out2.len()] == &tail_mark);
            }
        }
        let mut p: Vec<u8> = Vec::<u8>::with_capacity(16_384);
        for b in 0u64..64 {
            p.push(((b * 37 + 13) & 255) as u8);
        }
        let (lit_lens, match_lens) = ([0, 1, 15, 16, 32, 65], [3, 16, 32, 33, 34, 35, 64, 96]);
        let mut rng: u64 = 0x1234_5678_9abc_def0;
        for round in 0u64..16 {
            for li in 0..lit_lens.len() as u64 {
                for _ in 0..lit_lens[li as usize] {
                    rng = zstd_fuzz_step(rng);
                    p.push((rng >> 56) as u8);
                }
                let ml = match_lens[((round + li) & 7) as usize];
                let dist: u64 = if (li & 1) == 0 { 48 + round * 7 } else { 32 };
                if p.len() as u64 >= dist {
                    push_repeat_bytes(&mut p, dist, ml);
                }
            }
            for &d in [1u64, 15, 16, 31, 32].iter() {
                for _ in 0..d {
                    rng = zstd_fuzz_step(rng);
                    p.push((rng >> 56) as u8);
                }
                let base = p.len() as u64 - d;
                for j in 0u64..40 {
                    p.push(p[(base + (j % d)) as usize]);
                }
            }
        }
        let full = &p[..];
        for &n in [
            full.len() as u64,
            full.len() as u64 - 1,
            full.len() as u64 - 31,
            full.len() as u64 - 32,
            full.len() as u64 - 95,
            full.len() as u64 - 96,
            full.len() as u64 - 97,
        ]
        .iter()
        {
            let sub = &full[..n as usize];
            let comp = compress(sub);
            assert_dec_eq(&comp, n + 64, sub)?;
        }
        let (mut raw8, dists8) = (Vec::<u8>::with_capacity(40_000), [8, 9, 12, 15, 16, 23, 31]);
        for blk in 0u64..80 {
            let d = dists8[(blk % dists8.len() as u64) as usize];
            for k in 0..d {
                raw8.push((((blk * 37 + k * 13) & 63) + 33) as u8);
            }
            push_repeat_bytes(&mut raw8, d, 18 + (blk % 17));
            for k in 0..((blk * 5) % 15) {
                raw8.push((((blk * 19 + k * 7) & 63) + 48) as u8);
            }
        }
        let z8 = compress(&raw8);
        assert_dec_eq(&z8, raw8.len() as u64 + 1_024, &raw8)?;
        let mut raw15: Vec<u8> = Vec::<u8>::with_capacity(96_000);
        let (mls15, lls15) = ([4, 15, 16, 17, 32, 33, 55, 110], [0, 3, 15, 16, 29, 53]);
        for step in 0u64..120 {
            let d = (step % 15) + 1;
            for k in 0..d {
                raw15.push((((step * 41 + k * 17) % 94) + 33) as u8);
            }
            push_repeat_bytes(&mut raw15, d, mls15[(step & 7) as usize]);
            for k in 0..lls15[(step % lls15.len() as u64) as usize] {
                raw15.push((((step * 23 + k * 11) % 90) + 36) as u8);
            }
        }
        let z15 = compress(&raw15);
        assert_dec_eq(&z15, raw15.len() as u64 + 64, &raw15)?;
        let (mut dec, mut streamed) = (Decoder::new(), Vec::new());
        let _ = dec.drain_with(&z15, 0, |bytes| streamed.extend_from_slice(bytes))?;
        assert_eq!(
            dec.finish_with(|bytes| streamed.extend_from_slice(bytes))?,
            raw15.len() as u64
        );
        assert!(&streamed == &raw15);
        Ok(())
    });
}

#[test]
fn zstd_nowrap_decoder_handles_slack_edges_offsets_1_through_32_window_boundaries_and_rebased_frames()
 {
    rt::testing::check(|| {
        let (mut scratch, mut out) = (DecompressScratch::new(), Vec::new());
        for &n in [0u64, 1, 7, 8, 15, 16, 17, 31, 32, 63, 64, 127, 128, 129].iter() {
            let raw = noise_bytes(n);
            let wire = compress(&raw);
            assert_dec_eq(&wire, DEFAULT_MAX_OUT, &raw)?;
            assert_scratch_eq(&wire, DEFAULT_MAX_OUT, &raw, &mut scratch, &mut out)?;
        }
        for &d in [
            1u64, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 31, 32, 33,
        ]
        .iter()
        {
            let unit = noise_bytes(d);
            for &ml in [3u64, 16, 17, 32, 48].iter() {
                let frame = make_rle_seq_frame(&unit, d, ml, b"tail", FcsMode::Emit);
                let got = decompress(&frame, DEFAULT_MAX_OUT)?;
                assert_eq!(got.len() as u64, d + ml + 4);
                for k in 0..ml {
                    assert_eq!(got[(d + k) as usize], got[k as usize]);
                }
            }
            let rep_raw = repeat_unit(&unit, 512);
            let rep_wire = compress(&rep_raw);
            assert_scratch_eq(&rep_wire, DEFAULT_MAX_OUT, &rep_raw, &mut scratch, &mut out)?;
        }
        assert_roundtrip(&cycle_bytes("Z", 131_072))?;
        let base_text = text_lines(4_096);
        for &n in [131_071u64, 131_072, 131_073].iter() {
            let slice = &(&base_text)[..n as usize];
            let w = compress(slice);
            assert_scratch_eq(&w, DEFAULT_MAX_OUT, slice, &mut scratch, &mut out)?;
        }
        let (tiny, large) = (noise_bytes(13), text_lines(640));
        let (w_tiny, w_large) = (compress(&tiny), compress(&large));
        let cat = concat(&[&w_tiny[..], &w_large[..], &w_tiny[..]]);
        let expected = concat(&[&tiny[..], &large[..], &tiny[..]]);
        assert_dec_eq(&cat, DEFAULT_MAX_OUT, &expected)?;
        let win_raw = text_lines(1_024);
        let win_wire: Vec<u8> = stream_encode(
            &win_raw,
            8_192,
            EncodeOptions {
                window_log: 12,
                checksum: false,
                content_size: None,
            },
        )?;
        assert_dec_eq(&win_wire, DEFAULT_MAX_OUT, &win_raw)?;
        let (mut t, mut step): (u64, u64) = (1, 1);
        while t < w_large.len() as u64 {
            out.clear();
            assert!(matches!(
                decompress_with_scratch_into(
                    &(&w_large)[..t as usize],
                    DEFAULT_MAX_OUT,
                    &mut scratch,
                    &mut out
                )
                .err(),
                Some(Error::Truncated | Error::Corrupt | Error::ChecksumMismatch | Error::BadMagic)
            ));
            t += step;
            step = if t > 32 && w_large.len() as u64 - t > 64 {
                37
            } else {
                1
            };
        }
        expect_err(
            "nowrap off > match_pos",
            decompress(
                &make_rle_seq_frame(b"abcd", 9, 16, b"xy", FcsMode::Emit),
                DEFAULT_MAX_OUT,
            )
            .err(),
            Error::Corrupt,
        );
        assert_scratch_eq(&w_large, DEFAULT_MAX_OUT, &large, &mut scratch, &mut out)?;
        let (seed96, tail64) = (
            xorshift_bytes(96, 0x0f0e_0d0c_0b0a_0908),
            xorshift_bytes(64, 0xa1b2_c3d4_e5f6_0718),
        );
        for dist in 1u64..33 {
            let ov = dist + 3;
            let oc = log2(ov);
            for &ml in [3u64, 16, 32, 33, 64, 96].iter() {
                let bps = oc + ML_BITS[ml_code(ml) as usize];
                let count = ((280 + bps - 1) / bps).max(20u64);
                let offs: Vec<u64> = vec![ov; count as usize];
                assert_multi_rle(
                    &seed96,
                    4,
                    ml,
                    oc,
                    &offs,
                    &tail64,
                    32,
                    &mut scratch,
                    &mut out,
                )?;
            }
        }
        let wt = xorshift_bytes(64, 0x3344_5566_7788_99aa);
        let (ok_f, ok_e) = make_window_rle_frame(0, 40, 2, 12, 10, 1_027, &wt);
        assert_decode_both_caps(&ok_f, &ok_e, &mut scratch, &mut out)?;
        let (ok_lf, ok_le) = make_window_rle_frame(2, 30, 36, 48, 12, 4_099, &wt);
        assert_decode_both_caps(&ok_lf, &ok_le, &mut scratch, &mut out)?;
        let (bad_win, _) = make_window_rle_frame(0, 40, 2, 12, 10, 1_028, &wt);
        out = Vec::<u8>::with_capacity(4_096);
        expect_err(
            "past_window 1025",
            decompress_with_scratch_into(&bad_win, 65_536, &mut scratch, &mut out).err(),
            Error::Corrupt,
        );
        let bad_in = make_raw_rle_bad_frame(
            &xorshift_bytes(64, 0x7777_8888_9999_aaaa),
            &xorshift_bytes(256, 0x1111_2222),
            40,
            4,
            6,
            8,
            8,
            4_096,
        );
        out = Vec::<u8>::with_capacity(4_096);
        expect_err(
            "nowrap_in off > dist",
            decompress_with_scratch_into(&bad_in, 65_536, &mut scratch, &mut out).err(),
            Error::Corrupt,
        );
        Ok(())
    });
}

#[test]
fn zstd_multi_sequence_nowrap_path_matches_replay_across_rle_predefined_custom_fse_and_repeat_offsets()
 {
    rt::testing::check(|| {
        let (mut scratch, mut out) = (DecompressScratch::new(), Vec::new());
        let seed = noise_bytes(64);
        let rle_far: Vec<u64> = (0u64..80).map(|i| 35 + ((i * 7) % 29)).collect::<Vec<_>>();
        let (rf_frame, rf_exp, rf_slen) =
            make_multi_rle_seq_frame(&seed, 4, 16, 5, &rle_far, b"rle-far");
        assert!(rf_slen >= 40);
        assert_dec_eq(&rf_frame, DEFAULT_MAX_OUT, &rf_exp)?;
        let rle_near: Vec<u64> = (0u64..100).map(|i| 8 + ((i * 3) & 7)).collect::<Vec<_>>();
        let (rn_frame, rn_exp, rn_slen) =
            make_multi_rle_seq_frame(&seed, 4, 20, 3, &rle_near, b"near!");
        assert!(rn_slen >= 36);
        assert_dec_eq(&rn_frame, DEFAULT_MAX_OUT, &rn_exp)?;
        let rle_rep: Vec<u64> = (0u64..260)
            .map(|i| if (i & 1) == 0 { 2 } else { 3 })
            .collect::<Vec<_>>();
        let (rr_frame, rr_exp, rr_slen) =
            make_multi_rle_seq_frame(&seed, 4, 12, 1, &rle_rep, b"rep");
        assert!(rr_slen >= 32);
        assert_eq!(
            decompress_with_scratch_into(&rr_frame, DEFAULT_MAX_OUT, &mut scratch, &mut out)?,
            rr_exp.len() as u64
        );
        assert!(&out == &rr_exp);
        let (mut expected, mut lits): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
        let mut seqs: Vec<SeqCode> = Vec::new();
        let (mut r0, mut r1, mut r2, mut rng): (u64, u64, u64, u64) =
            (1, 4, 8, 0x1357_2468_ace0_bdf1);
        push_fuzz_lits(&mut rng, 48, &mut lits, &mut expected);
        let d0 = step_repeat_offset(39, 48, &mut r0, &mut r1, &mut r2);
        push_repeat_bytes(&mut expected, d0, 12);
        seqs.push(SeqCode {
            a: 48,
            b: 12,
            c: 39,
            pad: 0,
        });
        for i in 1u64..96 {
            let kind = i % 8;
            let ll: u64 = if kind == 5 || kind == 6 {
                0
            } else if kind == 2 {
                18
            } else {
                1 + ((i * 5) % 11)
            };
            let ml: u64 = if kind == 2 {
                40
            } else if kind == 3 {
                33
            } else if kind == 7 {
                68
            } else {
                4 + ((i * 3) % 24)
            };
            push_fuzz_lits(&mut rng, ll, &mut lits, &mut expected);
            let max_d = expected.len() as u64;
            let ov: u64 = if kind == 4 {
                1 + ((i / 8) % 3)
            } else if kind == 5 {
                1 + ((i / 8) & 1)
            } else if kind == 6 {
                if r0 > 1 { 3 } else { 35 }
            } else if kind == 3 {
                4 + ((i * 7) % 31)
            } else {
                let span: u64 = if max_d > 256 { 200 } else { max_d - 32 };
                35 + (i * 29) % span
            };
            let dist = step_repeat_offset(ov, ll, &mut r0, &mut r1, &mut r2);
            push_repeat_bytes(&mut expected, dist, ml);
            seqs.push(SeqCode {
                a: ll as u32,
                b: ml as u32,
                c: ov as u32,
                pad: 0,
            });
        }
        lits.extend_from_slice(b"trailing-tail");
        expected.extend_from_slice(b"trailing-tail");
        for &mode in [SeqModeKind::Predef, SeqModeKind::Custom].iter() {
            let mut sec: Vec<u8> = Vec::new();
            let ok = match mode {
                SeqModeKind::Custom => encode_seqs_custom(&seqs, &mut sec)?,
                SeqModeKind::Predef => encode_seqs_predef(&seqs, &mut sec),
            };
            assert!(ok);
            let want_mode: u8 = match mode {
                SeqModeKind::Custom => 0xa8,
                SeqModeKind::Predef => 0x00,
            };
            assert_eq!(sec[0], want_mode);
            assert!(sec.len() >= 48);
            let (sv, mut at) = (&sec[..], 1u64);
            let (mut ll_m, mut of_m, mut ml_m) = (seq_meta_new(), seq_meta_new(), seq_meta_new());
            let (mut rows, mb) = (Vec::new(), sec[0] as u64);
            sequence_table(sv, &mut at, mb >> 6, 0, &mut ll_m, &mut rows)?;
            sequence_table(sv, &mut at, (mb >> 4) & 3, 1, &mut of_m, &mut rows)?;
            sequence_table(sv, &mut at, (mb >> 2) & 3, 2, &mut ml_m, &mut rows)?;
            let stream = &sv[at as usize..sv.len()];
            assert!(stream.len() >= 32);
            let mut br = rev_init(stream)?;
            let ls0 = rev_read_checked(stream, &mut br, ll_m.log)?;
            let os0 = rev_read_checked(stream, &mut br, of_m.log)?;
            let ms0 = rev_read_checked(stream, &mut br, ml_m.log)?;
            assert!(br.ptr >= 24);
            let lit_pad = zero_padded(&lits, 32);
            let ctx = SeqCtx {
                block_start: 0,
                block_limit: expected.len() as u64,
                frame_start: 0,
                window: expected.len() as u64,
                wrap_end: expected.len() as u64,
                lit_len: lits.len() as u64,
                limit: expected.len() as u64,
                alloc_cap: expected.len() as u64,
                dict: b"",
                dict_len: 0,
                frame_before: 0,
            };
            let mut st = FastRunState {
                i: 0,
                ls: ls0,
                os: os0,
                ms: ms0,
                ptr: br.ptr,
                bc: br.bc,
                cursor: 0,
                pos: 0,
                r0: 1,
                r1: 4,
                r2: 8,
            };
            let mut obuf: Vec<u8> = vec![0; expected.len() + 128];
            run_seqs_fast(
                stream,
                &lit_pad,
                &rows[..rows.len()],
                seqs.len() as u64,
                ctx,
                false,
                &mut st,
                &mut obuf,
            )?;
            assert!(st.i > 0);
            assert!(st.i < seqs.len() as u64);
            let frame = make_seq_frame(
                &lits,
                seqs.len() as u64,
                sv,
                expected.len() as u64,
                FrameSeg::Single,
            );
            assert_dec_eq(&frame, DEFAULT_MAX_OUT, &expected)?;
            assert_scratch_eq(&frame, DEFAULT_MAX_OUT, &expected, &mut scratch, &mut out)?;
        }
        let (seed128, tail64) = (
            xorshift_bytes(128, 0xdead_beef_cafe_babe),
            xorshift_bytes(64, 0x0102_0304_0506_0708),
        );
        let rep_pos: Vec<u64> = (0u64..280)
            .map(|i| if (i & 1) == 0 { 2 } else { 3 })
            .collect::<Vec<_>>();
        assert_multi_rle(
            &seed128,
            3,
            7,
            1,
            &rep_pos,
            &tail64,
            32,
            &mut scratch,
            &mut out,
        )?;
        let rep_zero: Vec<u64> = (0u64..280)
            .map(|i| if i % 3 == 0 { 2 } else { 3 })
            .collect::<Vec<_>>();
        assert_multi_rle(
            &seed128,
            0,
            12,
            1,
            &rep_zero,
            &tail64,
            32,
            &mut scratch,
            &mut out,
        )?;
        let rep_one: Vec<u64> = vec![1; 72];
        for &ll in [0u64, 5].iter() {
            assert_multi_rle(
                &seed128,
                ll,
                67,
                0,
                &rep_one,
                &tail64,
                32,
                &mut scratch,
                &mut out,
            )?;
        }
        let bad_rep = make_raw_rle_bad_frame(&seed128, &tail64, 280, 0, 1, 8, 1, 4_096);
        out = Vec::<u8>::with_capacity(4_096);
        expect_err(
            "ll=0 ov=3 r0=1",
            decompress_with_scratch_into(&bad_rep, 65_536, &mut scratch, &mut out).err(),
            Error::Corrupt,
        );
        let offs32: Vec<u64> = vec![35; 52];
        for ll in 0u64..65 {
            assert_multi_rle(
                &seed128,
                ll,
                10,
                5,
                &offs32,
                &tail64,
                32,
                &mut scratch,
                &mut out,
            )?;
        }
        for &ll in [65u64, 80, 130].iter() {
            assert_multi_rle(
                &seed128,
                ll,
                40,
                5,
                &offs32,
                &tail64,
                32,
                &mut scratch,
                &mut out,
            )?;
        }
        let tails: [u64; 10] = [0, 1, 15, 16, 46, 47, 48, 64, 127, 128];
        for ti in 0..tails.len() as u64 {
            let tl = xorshift_bytes(tails[ti as usize], 0x9999 + ti);
            let (ft, et, _) = make_multi_rle_seq_frame(&seed128, 24, 36, 5, &offs32, &tl);
            assert_decode_both_caps(&ft, &et, &mut scratch, &mut out)?;
        }
        Ok(())
    });
}

#[test]
fn zstd_cold_copy_helpers_and_nowrap_entry_guards_hold_across_16_byte_tails_and_boundary_calls() {
    rt::testing::check(|| {
        let (mut scratch, mut out) = (DecompressScratch::new(), Vec::new());
        let (seed, tail) = (
            xorshift_bytes(512, 0xfeed_face_cafe_babe),
            xorshift_bytes(128, 0x0102_0304_0506_0708),
        );
        for &dist in [
            1u64, 2, 3, 4, 5, 7, 8, 15, 16, 31, 32, 63, 64, 127, 128, 256,
        ]
        .iter()
        {
            let (ov, oc) = (dist + 3, log2(dist + 3));
            for &ml in [31u64, 32, 33, 63, 64, 65, 95, 96, 97, 127, 128, 259].iter() {
                let bps = oc + ML_BITS[ml_code(ml) as usize];
                let count = ((280 + bps - 1) / bps).max(12u64);
                let offs: Vec<u64> = vec![ov; count as usize];
                assert_multi_rle(&seed, 4, ml, oc, &offs, &tail, 32, &mut scratch, &mut out)?;
            }
        }
        let offs_l: Vec<u64> = vec![67; 48];
        for &ll in [0u64, 15, 16, 17, 31, 32, 33, 63, 64, 65, 129, 200].iter() {
            assert_multi_rle(&seed, ll, 65, 6, &offs_l, &tail, 32, &mut scratch, &mut out)?;
        }
        let (pw_f, pw_e) = make_window_rle_frame(3, 24, 96, 193, 12, 4_099, &tail);
        assert_decode_both_caps(&pw_f, &pw_e, &mut scratch, &mut out)?;
        let rep_specs: [(u64, u64); 2] = [(40, 280), (67, 96)];
        for &(rml, rcnt) in rep_specs.iter() {
            let (ro1, ro2): (Vec<u64>, Vec<u64>) = (vec![1; rcnt as usize], vec![2; rcnt as usize]);
            for &llv in [0u64, 5].iter() {
                assert_multi_rle(&seed, llv, rml, 0, &ro1, &tail, 32, &mut scratch, &mut out)?;
                assert_multi_rle(&seed, llv, rml, 1, &ro2, &tail, 32, &mut scratch, &mut out)?;
            }
        }
        let ro3_pos: Vec<u64> = vec![3; 280];
        assert_multi_rle(&seed, 5, 40, 1, &ro3_pos, &tail, 32, &mut scratch, &mut out)?;
        let ro3_mix: Vec<u64> = (0u64..280)
            .map(|k| if k == 0 || k > 7 { 2 } else { 3 })
            .collect::<Vec<_>>();
        let (mut rf3m, re3m, sl3m) = make_multi_rle_seq_frame(&seed, 0, 40, 1, &ro3_mix, &tail);
        assert_eq!(sl3m, 71);
        assert_decode_both_caps(&rf3m, &re3m, &mut scratch, &mut out)?;
        let at_219__ = rf3m.len() - 2;
        rf3m[at_219__] ^= 0x80;
        out.truncate(0);
        expect_err(
            "flip k=0 ov=3",
            decompress_with_scratch_into(&rf3m, DEFAULT_MAX_OUT, &mut scratch, &mut out).err(),
            Error::Corrupt,
        );
        let (pw_bad, _) = make_window_rle_frame(3, 24, 96, 193, 13, 8_196, &tail);
        out.truncate(0);
        expect_err(
            "pw long dist > win",
            decompress_with_scratch_into(&pw_bad, DEFAULT_MAX_OUT, &mut scratch, &mut out).err(),
            Error::Corrupt,
        );
        let mut tiny_buf: Vec<u8> = (0u64..64).map(|i| i as u8).collect::<Vec<_>>();
        let (p4, o4): (Vec<u8>, Vec<u8>) = (vec![0; 64], vec![0; 480]);
        copy_match_cold(&mut tiny_buf[..64], 32, 16, 16, 8);
        copy_match_cold(&mut tiny_buf[..64], 16, 16, 0, 8);
        copy_lits_cold(&(&p4)[..32], 0, 16, &mut tiny_buf[32..64], 0);
        let mut big_dst: Vec<u8> = (0u64..256).map(|i| (i & 255) as u8).collect::<Vec<_>>();
        copy_match_cold(&mut big_dst[..256], 128, 128, 1, 8);
        copy_match_cold(&mut big_dst[..256], 128, 64, 0, 8);
        copy_match_cold(&mut big_dst[..256], 128, 64, 64, 0);
        copy_match_cold(&mut big_dst[..256], 128, 64, 64, u64::MAX);
        copy_match_cold(&mut big_dst[..256], 128, 64, 16, 8);
        assert_eq!(big_dst[128], 128);
        let dummy_tbl: Vec<u64> = vec![0; 1_280];
        let (dsv, dlv, dtv) = (&p4[..], &o4[..], &dummy_tbl[..]);
        let mut st_done = FastRunState {
            i: 5,
            ls: 0,
            os: 0,
            ms: 0,
            ptr: 40,
            bc: 0,
            cursor: 0,
            pos: 100,
            r0: 1,
            r1: 4,
            r2: 8,
        };
        assert!(run_seqs_nowrap_in(
            dsv,
            dlv,
            dtv,
            5,
            128,
            &mut st_done,
            &mut big_dst[..256]
        ));
        assert_eq!(st_done.i, 5);
        assert_eq!(st_done.pos, 100);
        let mut st_pw = FastRunState {
            i: 0,
            ls: 0,
            os: 0,
            ms: 0,
            ptr: 40,
            bc: 0,
            cursor: 0,
            pos: 64,
            r0: 1,
            r1: 4,
            r2: 8,
        };
        run_seqs_nowrap_past(dsv, dlv, dtv, 4, 128, 128, &mut st_pw, &mut big_dst[..256]);
        assert_eq!(st_pw.i, 0);
        assert_eq!(st_pw.pos, 64);
        assert!(st_pw.bc != SEQ_CORRUPT_BC);
        let mut st_ptr = FastRunState {
            i: 0,
            ls: 0,
            os: 0,
            ms: 0,
            ptr: 60,
            bc: 0,
            cursor: 0,
            pos: 128,
            r0: 1,
            r1: 4,
            r2: 8,
        };
        run_seqs_nowrap_past(dsv, dlv, dtv, 4, 128, 64, &mut st_ptr, &mut big_dst[..256]);
        assert_eq!(st_ptr.i, 0);
        assert!(st_ptr.bc != SEQ_CORRUPT_BC);
        let mut st_cur = FastRunState {
            i: 0,
            ls: 0,
            os: 0,
            ms: 0,
            ptr: 40,
            bc: 0,
            cursor: 440,
            pos: 64,
            r0: 1,
            r1: 4,
            r2: 8,
        };
        assert!(run_seqs_nowrap_in(
            dsv,
            dlv,
            dtv,
            4,
            128,
            &mut st_cur,
            &mut big_dst[..256]
        ));
        assert_eq!(st_cur.i, 0);
        let mut st_pos = FastRunState {
            i: 0,
            ls: 0,
            os: 0,
            ms: 0,
            ptr: 40,
            bc: 0,
            cursor: 0,
            pos: 129,
            r0: 1,
            r1: 4,
            r2: 8,
        };
        assert!(run_seqs_nowrap_in(
            dsv,
            dlv,
            dtv,
            4,
            128,
            &mut st_pos,
            &mut big_dst[..256]
        ));
        assert_eq!(st_pos.i, 0);
        let msg = text_lines(60);
        let cf = compress(&msg);
        out.truncate(0);
        expect_err(
            "cold bad ck",
            decompress_with_scratch_into(
                &flipped_last(&cf, 0x80),
                DEFAULT_MAX_OUT,
                &mut scratch,
                &mut out,
            )
            .err(),
            Error::ChecksumMismatch,
        );
        assert_decode_both_caps(&cf, &msg, &mut scratch, &mut out)?;
        let mut b1: Vec<u8> = (0u64..128)
            .map(|i| {
                if i < 39 {
                    0x11
                } else if i == 39 {
                    0x7a
                } else {
                    0xcc
                }
            })
            .collect::<Vec<_>>();
        copy_match_cold(&mut b1[..128], 40, 39, 1, 65);
        for i in 40u64..105 {
            assert_eq!(b1[i as usize], 0x7a);
        }
        assert_eq!(b1[38], 0x11);
        let tail_specs: [(u64, u64, u64, u64, u64, u64, u8); 3] = [
            (128, 40, 8, 32, 7, 3, 0xdd),
            (256, 168, 104, 64, 13, 5, 0xee),
            (384, 296, 168, 128, 17, 9, 0xff),
        ];
        for &(dlen, mpos, s0, dist, mult, add, fill) in tail_specs.iter() {
            let mut buf: Vec<u8> = (0..dlen)
                .map(|i| {
                    if i < mpos {
                        ((i * mult + add) & 255) as u8
                    } else {
                        fill
                    }
                })
                .collect::<Vec<_>>();
            copy_match_cold(&mut buf[..dlen as usize], mpos, s0, dist, 65);
            for i in 0u64..65 {
                assert_eq!(
                    buf[(mpos + i) as usize],
                    ((s0 + (i & (dist - 1))) * mult + add) as u8
                );
            }
        }
        Ok(())
    });
}

#[test]
fn zstd_decompress_into_and_decompress_with_scratch_into_append_isolate_errors_and_preserve_prefixes()
 {
    rt::testing::check(|| {
        let (a40, b2k) = (text_lines(40), noise_bytes(2_048));
        let (mut wa40, wb2k) = (compress(&a40), compress(&b2k));
        let mut out: Vec<u8> = Vec::<u8>::with_capacity(
            ((a40.len() as u64).max(b2k.len() as u64) + OUT_SLACK) as usize,
        );
        for _ in 0u64..4 {
            out.clear();
            assert_eq!(
                decompress_into(&wa40, DEFAULT_MAX_OUT, &mut out)?,
                a40.len() as u64
            );
            assert!(&out == &a40);
            out.clear();
            assert_eq!(
                decompress_into(&wb2k, DEFAULT_MAX_OUT, &mut out)?,
                b2k.len() as u64
            );
            assert!(&out == &b2k);
        }
        copy_into_u8(&PREFIX4, &mut out);
        assert_eq!(
            decompress_into(&wa40, DEFAULT_MAX_OUT, &mut out)?,
            a40.len() as u64
        );
        assert_appended(&out, &PREFIX4, &a40);
        let (repeat_only, keep) = (hex("28b52ffd000010000061621d00000001fc"), out.len() as u64);
        expect_err(
            "into corrupt",
            decompress_into(&repeat_only, DEFAULT_MAX_OUT, &mut out).err(),
            Error::Corrupt,
        );
        assert_eq!(out.len() as u64, keep);
        assert_appended(&out, &PREFIX4, &a40);
        let a = text_lines(160);
        let (wa, wempty, mut scratch) = (compress(&a), compress(b""), DecompressScratch::new());
        let mut sout: Vec<u8> = Vec::new();
        sout.extend_from_slice(&PREFIX4);
        assert_eq!(
            decompress_with_scratch_into(&wempty, 0, &mut scratch, &mut sout)?,
            0
        );
        assert!(&sout == &PREFIX4);
        expect_err(
            "sc cap 0",
            decompress_with_scratch_into(&wa, 0, &mut scratch, &mut sout).err(),
            Error::OutputTooLarge,
        );
        expect_err(
            "sc cap -1",
            decompress_with_scratch_into(&wa, a.len() as u64 - 1, &mut scratch, &mut sout).err(),
            Error::OutputTooLarge,
        );
        assert!(&sout == &PREFIX4);
        assert_eq!(
            decompress_with_scratch_into(&wa, a.len() as u64, &mut scratch, &mut sout)?,
            a.len() as u64
        );
        assert_appended(&sout, &PREFIX4, &a);
        sout.truncate(4);
        let bad_ck = flipped_last(&wa, 0x55);
        expect_err(
            "sc bad ck",
            decompress_with_scratch_into(&bad_ck, DEFAULT_MAX_OUT, &mut scratch, &mut sout).err(),
            Error::ChecksumMismatch,
        );
        assert!(&sout == &PREFIX4);
        expect_err(
            "sc trunc",
            decompress_with_scratch_into(
                &(&wa)[..wa.len() - 5],
                DEFAULT_MAX_OUT,
                &mut scratch,
                &mut sout,
            )
            .err(),
            Error::Truncated,
        );
        expect_err(
            "sc repeat only",
            decompress_with_scratch_into(&repeat_only, DEFAULT_MAX_OUT, &mut scratch, &mut sout)
                .err(),
            Error::Corrupt,
        );
        let concat_bad = concat(&[&wb2k[..], &bad_ck[..]]);
        expect_err(
            "sc concat bad",
            decompress_with_scratch_into(&concat_bad, DEFAULT_MAX_OUT, &mut scratch, &mut sout)
                .err(),
            Error::ChecksumMismatch,
        );
        assert!(&sout == &PREFIX4);
        assert_eq!(
            decompress_with_scratch_into(&wb2k, b2k.len() as u64, &mut scratch, &mut sout)?,
            b2k.len() as u64
        );
        assert!(&(&sout)[..4] == &PREFIX4);
        assert!(&(&sout)[4..sout.len()] == &b2k);
        assert_scratch_eq(&wa, DEFAULT_MAX_OUT, &a, &mut scratch, &mut sout)?;
        let (p_text, p_noise, p_rep) = (
            text_lines(400),
            noise_bytes(6_000),
            repeat_unit(b"abcdefgh12345678", 512),
        );
        let (c_text, c_noise, c_rep) = (compress(&p_text), compress(&p_noise), compress(&p_rep));
        let (dict, p_dict) = (Dict::raw_content(&text_lines(64)), text_lines(120));
        assert!(
            &decompress_with_dict(&compress_with_dict(&p_dict, &dict), &dict, u64::MAX)? == &p_dict
        );
        let fmt_dict = Dict::parse(&ZD_FMT_DICT)?;
        let c_fmt = compress_with_dict(&p_dict, &fmt_dict);
        assert!(&decompress_with_dict(&c_fmt, &fmt_dict, u64::MAX)? == &p_dict);
        assert_decode_both_caps(&c_text, &p_text, &mut scratch, &mut sout)?;
        assert_scratch_pfx_err(
            "sc bad magic",
            &[0, 1, 2, 3],
            1_024,
            b"",
            ErrWant::Exactly(Error::BadMagic),
            &mut scratch,
            &mut sout,
        );
        assert_scratch_pfx_err(
            "sc cap 8",
            &c_text,
            8,
            b"",
            ErrWant::Exactly(Error::OutputTooLarge),
            &mut scratch,
            &mut sout,
        );
        assert_decode_both_caps(&c_noise, &p_noise, &mut scratch, &mut sout)?;
        assert_scratch_pfx_err(
            "sc rep ck",
            &flipped_last(&c_rep, 0x80),
            u64::MAX,
            b"",
            ErrWant::Exactly(Error::ChecksumMismatch),
            &mut scratch,
            &mut sout,
        );
        assert_scratch_pfx_err(
            "sc fmt dict no dict",
            &c_fmt,
            u64::MAX,
            b"",
            ErrWant::Exactly(Error::UnsupportedDict),
            &mut scratch,
            &mut sout,
        );
        assert_decode_both_caps(&c_rep, &p_rep, &mut scratch, &mut sout)?;
        assert_decode_both_caps(&c_text, &p_text, &mut scratch, &mut sout)?;
        let wa_len = wa40.len() as u64;
        for cut in 1..wa_len {
            sout.truncate(0);
            assert!(matches!(
                decompress_with_scratch_into(
                    &(&wa40)[..cut as usize],
                    u64::MAX,
                    &mut scratch,
                    &mut sout
                )
                .err(),
                Some(_)
            ));
        }
        let fstep: u64 = if wa_len > 128 { wa_len / 128 } else { 1 };
        let mut fi: u64 = 0;
        while fi < wa_len {
            wa40[fi as usize] ^= 0x04;
            assert_scratch_no_corrupt(&wa40, 1_048_576, b"", &mut scratch, &mut sout);
            wa40[fi as usize] ^= 0x04;
            fi += fstep;
        }
        assert_decode_both_caps(&wa40, &a40, &mut scratch, &mut sout)?;
        Ok(())
    });
}

#[test]
fn zstd_warm_decompressscratch_allocates_zero_heap_bytes_on_small_and_over_16_mib_frames() {
    rt::testing::check(|| {
        let (a, b) = (text_lines(160), noise_bytes(2_048));
        let (wa, wb) = (compress(&a), compress(&b));
        let (mut sc_small, mut out_small) = (DecompressScratch::new(), Vec::new());
        assert_eq!(
            decompress_with_scratch_into(&wa, DEFAULT_MAX_OUT, &mut sc_small, &mut out_small)?,
            a.len() as u64
        );
        for _ in 0u64..3 {
            out_small.clear();
            assert_eq!(
                budget_zstd_decompress_scratch(
                    &wa,
                    DEFAULT_MAX_OUT,
                    &mut sc_small,
                    &mut out_small
                )?,
                a.len() as u64
            );
            assert!(&out_small == &a);
            out_small.clear();
            assert_eq!(
                budget_zstd_decompress_scratch(
                    &wb,
                    DEFAULT_MAX_OUT,
                    &mut sc_small,
                    &mut out_small
                )?,
                b.len() as u64
            );
            assert!(&out_small == &b);
        }
        let (f18_sized, f18_nosize) = (
            make_rle_frame(144, 17, 0x5a, FcsMode::Emit),
            make_rle_frame(144, 17, 0xa5, FcsMode::Omit),
        );
        let f10 = make_rle_frame(80, 0, 0x33, FcsMode::Emit);
        let f20_concat = concat(&[&f10[..], &f10[..]]);
        let (want18, want20, room): (u64, u64, u64) =
            (144 * BLOCK_MAX + 17, 160 * BLOCK_MAX, 24 * 1_048_576);
        let (mut sc_big, mut out_big) = (
            DecompressScratch::new(),
            Vec::<u8>::with_capacity(room as usize),
        );
        let small = compress(&text_lines(128));
        let _ = decompress_with_scratch_into(&small, DEFAULT_MAX_OUT, &mut sc_big, &mut out_big)?;
        for _ in 0u64..2 {
            out_big.truncate(0);
            assert_eq!(
                budget_zstd_decompress_scratch(
                    &f18_sized,
                    DEFAULT_MAX_OUT,
                    &mut sc_big,
                    &mut out_big
                )?,
                want18
            );
            assert_eq!(out_big.len() as u64, want18);
            assert_eq!(out_big[0], 0x5a);
            assert_eq!(out_big[(want18 - 1) as usize], 0x5a);
            out_big.truncate(0);
            assert_eq!(
                budget_zstd_decompress_scratch(&f18_nosize, room, &mut sc_big, &mut out_big)?,
                want18
            );
            assert_eq!(out_big.len() as u64, want18);
            assert_eq!(out_big[0], 0xa5);
            assert_eq!(out_big[(want18 - 1) as usize], 0xa5);
            out_big.truncate(0);
            assert_eq!(
                budget_zstd_decompress_scratch(&f20_concat, room, &mut sc_big, &mut out_big)?,
                want20
            );
            assert_eq!(out_big.len() as u64, want20);
            assert_eq!(out_big[0], 0x33);
            assert_eq!(out_big[(want20 - 1) as usize], 0x33);
        }
        out_big.truncate(0);
        out_big.push(0x7f);
        expect_err(
            "18m cap -1",
            decompress_with_scratch_into(&f18_sized, want18 - 1, &mut sc_big, &mut out_big).err(),
            Error::OutputTooLarge,
        );
        assert_eq!(out_big.len() as u64, 1);
        assert_eq!(out_big[0], 0x7f);
        expect_err(
            "18m bad ck",
            decompress_with_scratch_into(
                &flipped_last(&f18_sized, 0x01),
                DEFAULT_MAX_OUT,
                &mut sc_big,
                &mut out_big,
            )
            .err(),
            Error::ChecksumMismatch,
        );
        assert_eq!(out_big.len() as u64, 1);
        assert_eq!(out_big[0], 0x7f);
        Ok(())
    });
}

#[test]
fn zstd_compressscratch_matches_fresh_compression_and_reuses_scratch_and_encoder_with_zero_heap_allocations()
 {
    rt::testing::check(|| {
        let (mut sc, mut dsc, mut out, mut dec) = (
            CompressScratch::new(),
            DecompressScratch::new(),
            Vec::new(),
            Vec::new(),
        );
        let (empty, rle): (Vec<u8>, Vec<u8>) = (Vec::new(), vec![0x3c; 8_192]);
        let small: Vec<u8> = (0u64..3_000)
            .map(|i| ((i * 7) % 19 + 65) as u8)
            .collect::<Vec<_>>();
        let large: Vec<u8> = (0u64..160_000)
            .map(|i| {
                (if (i % 64) < 12 {
                    97 + ((i / 64 + i) % 26)
                } else {
                    48 + (i % 10)
                }) as u8
            })
            .collect::<Vec<_>>();
        let (incomp, mut dict_like) = (xorshift_bytes(40_000, 0x1234_5678_9abc_def0), Vec::new());
        for i in 0u64..400 {
            dict_like.extend_from_slice(
                b"{\"key\":\"value\",\"items\":[1,2,3,4],\"flag\":true,\"name\":\"alpha\"}\n",
            );
            dict_like.push((48 + (i % 10)) as u8);
        }
        let (cases, mut checked) = (vec![empty, small, large, dict_like, rle, incomp], 0);
        for _ in 0u64..2 {
            for case_buf in cases.iter() {
                let inp = case_buf;
                let (fresh, mut fresh_into) = (compress(inp), Vec::new());
                assert_eq!(compress_into(inp, &mut fresh_into), fresh.len() as u64);
                assert!(&fresh == &fresh_into);
                let ws = compress_with_scratch(inp, &mut sc);
                assert!(&fresh == &ws);
                copy_into_u8(&[0xaa, 0xbb], &mut out);
                assert_eq!(
                    compress_with_scratch_into(inp, &mut sc, &mut out),
                    fresh.len() as u64
                );
                assert_appended(&out, &[0xaa, 0xbb], &fresh);
                dec.clear();
                assert_eq!(
                    decompress_with_scratch_into(&ws, DEFAULT_MAX_OUT, &mut dsc, &mut dec)?,
                    inp.len() as u64
                );
                assert!(inp == &dec);
                checked += 1;
            }
        }
        assert_eq!(checked, 12);
        let (payload, rnd) = (
            text_lines(4_096),
            xorshift_bytes(BLOCK_MAX, 0xa409_3822_299f_31d0),
        );
        let (mut sc_b, mut out_cs) = (
            CompressScratch::new(),
            Vec::<u8>::with_capacity(payload.len() + 256),
        );
        assert!(compress_with_scratch_into(&payload, &mut sc_b, &mut out_cs) > 0);
        for _ in 0u64..3 {
            out_cs.clear();
            assert!(budget_zstd_compress_scratch(&payload, &mut sc_b, &mut out_cs) > 0);
            assert_dec_eq(&out_cs, DEFAULT_MAX_OUT, &payload)?;
            out_cs.clear();
            assert!(budget_zstd_compress_scratch(&rnd, &mut sc_b, &mut out_cs) > 0);
            assert_dec_eq(&out_cs, DEFAULT_MAX_OUT, &rnd)?;
        }
        let opts = EncodeOptions {
            window_log: 17,
            checksum: true,
            content_size: Some(payload.len() as u64),
        };
        let hb0 = rt::perf::heap_bytes();
        let mut enc = Encoder::with_options(opts);
        let hb1 = rt::perf::heap_bytes();
        assert!(hb1.saturating_sub(hb0) < 1_190_000);
        assert_eq!(enc.sc.seq_buf.len() as u64, 0);
        let mut out_enc: Vec<u8> = Vec::<u8>::with_capacity(payload.len() + 256);
        enc.push(&payload, &mut out_enc);
        enc.finish_reuse(&mut out_enc)?;
        assert_dec_eq(&out_enc, DEFAULT_MAX_OUT, &payload)?;
        out_enc.clear();
        budget_zstd_encoder_reset_encode(&mut enc, &payload, &mut out_enc)?;
        assert_dec_eq(&out_enc, DEFAULT_MAX_OUT, &payload)?;
        Ok(())
    });
}

#[test]
fn zstd_streaming_encoder_and_decoder_agree_across_entry_points_chunk_sizes_options_flush_and_skippable_frames()
 {
    rt::testing::check(|| {
        let (rle70, text400, noise20, big300) = (
            vec![0x61; 70_000],
            text_lines(400),
            noise_bytes(20_000),
            noise_bytes(300_000),
        );
        for &sample in [
            &rle70[..],
            &b""[..],
            &b"x"[..],
            &text400[..],
            &noise20[..],
            &big300[..],
        ]
        .iter()
        {
            assert_stream_interop(sample)?;
        }
        let mut mix = text_lines(200);
        mix.extend_from_slice(&noise_bytes(12_000));
        let mv = &mix[..];
        let enc_chunks: [u64; 5] = [1, 7, 31, 4_099, 131_072];
        let enc_ref: Vec<u8> = stream_encode(
            mv,
            enc_chunks[0],
            EncodeOptions {
                window_log: 17,
                checksum: true,
                content_size: None,
            },
        )?;
        for ci in 1..enc_chunks.len() as u64 {
            assert!(
                &stream_encode(
                    mv,
                    enc_chunks[ci as usize],
                    EncodeOptions {
                        window_log: 17,
                        checksum: true,
                        content_size: None
                    }
                )? == &enc_ref
            );
        }
        let (mut enc, mut wire, mut at) = (Encoder::new(), Vec::new(), 0);
        while at < mv.len() as u64 {
            let stop = (at + 31).min(mv.len() as u64);
            enc.push(&mv[at as usize..stop as usize], &mut wire);
            at = stop;
        }
        let accepted = enc.bytes_in();
        enc.finish(&mut wire)?;
        assert_eq!(accepted, mv.len() as u64);
        assert!(&wire == &enc_ref);
        let in9 = noise_bytes(9_000);
        let w9: Vec<u8> = stream_encode(
            &in9,
            1_000,
            EncodeOptions {
                window_log: 17,
                checksum: true,
                content_size: None,
            },
        )?;
        for &sz in [1u64, 3, 17, 513].iter() {
            assert_stream_eq(
                &w9,
                sz,
                DecodeOptions {
                    max_out: DEFAULT_MAX_OUT,
                    max_window: 8_388_608,
                    reject_large_window: false,
                },
                &in9,
                1,
            )?;
        }
        let per384 = repeat_unit(&noise_bytes(1_024), 384);
        assert_eq!(per384.len() as u64, 393_216);
        let pw: Vec<u8> = stream_encode(
            &per384,
            131_072,
            EncodeOptions {
                window_log: 17,
                checksum: true,
                content_size: None,
            },
        )?;
        assert!(pw.len() < 8_000);
        assert_stream_eq(
            &pw,
            4_099,
            DecodeOptions {
                max_out: DEFAULT_MAX_OUT,
                max_window: 8_388_608,
                reject_large_window: false,
            },
            &per384,
            1,
        )?;
        let blk0 = noise_bytes(131_072);
        let hist512 = repeat_unit(&blk0, 4);
        let hw = stream_encode(&hist512, 32_768, EncodeOptions::standard())?;
        assert!(hw.len() < 160_000);
        assert_stream_eq(
            &hw,
            4_099,
            DecodeOptions {
                max_out: DEFAULT_MAX_OUT,
                max_window: 8_388_608,
                reject_large_window: false,
            },
            &hist512,
            1,
        )?;
        let text600 = text_lines(600);
        let tv = &text600[..];
        let small = stream_encode(tv, 997, EncodeOptions::small())?;
        assert_eq!(small[4], 4);
        assert_eq!(small[5], 16);
        assert_stream_eq(
            &small,
            31,
            DecodeOptions {
                max_out: DEFAULT_MAX_OUT,
                max_window: 8_388_608,
                reject_large_window: false,
            },
            tv,
            1,
        )?;
        let plain: Vec<u8> = stream_encode(
            tv,
            512,
            EncodeOptions {
                window_log: 17,
                checksum: false,
                content_size: None,
            },
        )?;
        assert_eq!(plain[4], 0);
        assert_eq!(plain[5], 56);
        assert_stream_eq(
            &plain,
            17,
            DecodeOptions {
                max_out: DEFAULT_MAX_OUT,
                max_window: 8_388_608,
                reject_large_window: false,
            },
            tv,
            1,
        )?;
        let text300 = text_lines(300);
        let (fv, first) = (&text300[..], 4_096u64);
        let (mut fenc, mut fwire, mut fdec, mut fgot) =
            (Encoder::new(), Vec::new(), Decoder::new(), Vec::new());
        fenc.push(&fv[..first as usize], &mut fwire);
        fenc.flush(&mut fwire);
        fdec.push(&fwire, &mut fgot)?;
        assert_eq!(fgot.len() as u64, first);
        assert_eq!(fdec.bytes_out(), first);
        assert_eq!(fdec.frames(), 0);
        assert!(&fgot == &fv[..first as usize]);
        let mut ftail: Vec<u8> = Vec::new();
        fenc.push(&fv[first as usize..fv.len()], &mut ftail);
        fenc.finish(&mut ftail)?;
        fdec.push(&ftail, &mut fgot)?;
        let fframes = fdec.frames();
        let ftotal = fdec.finish(&mut fgot)?;
        assert_eq!(fgot.len() as u64, fv.len() as u64);
        assert!(&fgot == fv);
        assert_eq!(fframes, 1);
        assert_eq!(ftotal, fv.len() as u64);
        let (fa, s0, fb, s1) = (
            compress(b"alpha alpha alpha"),
            skippable_frame_tag(3, b""),
            compress(b"beta beta"),
            skippable_frame_tag(3, &[9, 8, 7, 6]),
        );
        let stream = concat(&[&fa[..], &s0[..], &fb[..], &s1[..], &compress(b"gamma")]);
        let want_cat = *b"alpha alpha alphabeta betagamma";
        assert_stream_eq(
            &stream,
            1,
            DecodeOptions {
                max_out: DEFAULT_MAX_OUT,
                max_window: 8_388_608,
                reject_large_window: false,
            },
            &want_cat,
            3,
        )?;
        let skip_only = concat(&[
            &skippable_frame_tag(3, b""),
            &skippable_frame_tag(3, &[1, 2, 3]),
        ]);
        assert_stream_eq(
            &skip_only,
            1,
            DecodeOptions {
                max_out: DEFAULT_MAX_OUT,
                max_window: 8_388_608,
                reject_large_window: false,
            },
            b"",
            0,
        )?;
        assert!(matches!(
            stream_err(
                &skip_only,
                DecodeOptions {
                    max_out: DEFAULT_MAX_OUT,
                    max_window: 8_388_608,
                    reject_large_window: false
                }
            ),
            None
        ));
        let hf_wire: Vec<u8> = stream_encode(
            b"hello hello hello hello",
            8,
            EncodeOptions {
                window_log: 17,
                checksum: true,
                content_size: None,
            },
        )?;
        for n in 0..hf_wire.len() as u64 {
            expect_err(
                "stream frame trunc",
                stream_err(
                    &(&hf_wire)[..n as usize],
                    DecodeOptions {
                        max_out: DEFAULT_MAX_OUT,
                        max_window: 8_388_608,
                        reject_large_window: false,
                    },
                ),
                Error::Truncated,
            );
        }
        assert!(matches!(
            stream_err(
                &hf_wire,
                DecodeOptions {
                    max_out: DEFAULT_MAX_OUT,
                    max_window: 8_388_608,
                    reject_large_window: false
                }
            ),
            None
        ));
        let sk = skippable_frame_tag(3, &[7, 8, 9]);
        for n in 0..sk.len() as u64 {
            expect_err(
                "stream skip trunc",
                stream_err(
                    &(&sk)[..n as usize],
                    DecodeOptions {
                        max_out: DEFAULT_MAX_OUT,
                        max_window: 8_388_608,
                        reject_large_window: false,
                    },
                ),
                Error::Truncated,
            );
        }
        assert!(matches!(
            stream_err(
                &sk,
                DecodeOptions {
                    max_out: DEFAULT_MAX_OUT,
                    max_window: 8_388_608,
                    reject_large_window: false
                }
            ),
            None
        ));
        let sized_w: Vec<u8> = stream_encode(
            b"hello zstd\n",
            4,
            EncodeOptions {
                content_size: Some(11),
                window_log: 17,
                checksum: true,
            },
        )?;
        assert_dec_eq(&sized_w, 11, b"hello zstd\n")?;
        let unsized_w: Vec<u8> = stream_encode(
            b"hello zstd\n",
            3,
            EncodeOptions {
                content_size: None,
                window_log: 17,
                checksum: true,
            },
        )?;
        assert_dec_eq(&unsized_w, u64::MAX, b"hello zstd\n")?;
        let (mut bad_enc, mut bad_out) = (
            Encoder::with_options(EncodeOptions {
                content_size: Some(10),
                window_log: 17,
                checksum: true,
            }),
            Vec::new(),
        );
        bad_enc.push(b"12345", &mut bad_out);
        assert!(matches!(
            bad_enc.finish(&mut bad_out).err(),
            Some(EncodeError::ContentSizeMismatch)
        ));
        let ok_out: Vec<u8> = encode_one(
            b"12345",
            EncodeOptions {
                content_size: Some(5),
                window_log: 17,
                checksum: true,
            },
        )?;
        assert_dec_eq(&ok_out, 5, b"12345")?;
        Ok(())
    });
}

#[test]
fn zstd_streaming_endpoints_enforce_window_and_output_limits_reuse_across_reset_and_recover_from_errors()
 {
    rt::testing::check(|| {
        let win31 = hex(WIN31_A_HEX);
        let h0 = rt::perf::heap_bytes();
        let (w31d, w31t, w31f) = stream_decode_probe(
            &win31,
            1,
            DecodeOptions {
                max_out: 64,
                max_window: 4_096,
                reject_large_window: false,
            },
        )?;
        assert!(rt::perf::heap_bytes().saturating_sub(h0) < 65_536);
        assert!(&w31d == b"A");
        assert_eq!(w31t, 1);
        assert_eq!(w31f, 1);
        let per128 = repeat_unit(&noise_bytes(8_192), 16);
        let per_w: Vec<u8> = stream_encode(
            &per128,
            131_072,
            EncodeOptions {
                window_log: 17,
                checksum: false,
                content_size: None,
            },
        )?;
        assert!((per_w.len() as u64) < per128.len() as u64 / 4);
        expect_err(
            "past max_window",
            stream_err(
                &per_w,
                DecodeOptions {
                    max_out: 1_048_576,
                    max_window: 4_096,
                    reject_large_window: false,
                },
            ),
            Error::Corrupt,
        );
        assert_stream_eq(
            &per_w,
            4_099,
            DecodeOptions {
                max_out: DEFAULT_MAX_OUT,
                max_window: 8_388_608,
                reject_large_window: false,
            },
            &per128,
            1,
        )?;
        let n1k_w: Vec<u8> = stream_encode(
            &noise_bytes(1_000),
            997,
            EncodeOptions {
                window_log: 17,
                checksum: true,
                content_size: None,
            },
        )?;
        expect_err(
            "stream 999",
            stream_err(
                &n1k_w,
                DecodeOptions {
                    max_out: 999,
                    max_window: 8_388_608,
                    reject_large_window: false,
                },
            ),
            Error::OutputTooLarge,
        );
        assert!(matches!(
            stream_err(
                &n1k_w,
                DecodeOptions {
                    max_out: 1_000,
                    max_window: 8_388_608,
                    reject_large_window: false
                }
            ),
            None
        ));
        let pair = concat(&[&compress(b"abc"), &compress(b"def")]);
        expect_err(
            "pair 5",
            stream_err(
                &pair,
                DecodeOptions {
                    max_out: 5,
                    max_window: 8_388_608,
                    reject_large_window: false,
                },
            ),
            Error::OutputTooLarge,
        );
        assert!(matches!(
            stream_err(
                &pair,
                DecodeOptions {
                    max_out: 6,
                    max_window: 8_388_608,
                    reject_large_window: false
                }
            ),
            None
        ));
        let rle_bomb = hex(RLE_128K_HEX);
        expect_err(
            "rle 128k cap 1024",
            stream_err(
                &rle_bomb,
                DecodeOptions {
                    max_out: 1_024,
                    max_window: 8_388_608,
                    reject_large_window: false,
                },
            ),
            Error::OutputTooLarge,
        );
        let (bo, bt, bf) = stream_decode_probe(
            &rle_bomb,
            1,
            DecodeOptions {
                max_out: DEFAULT_MAX_OUT,
                max_window: 8_388_608,
                reject_large_window: false,
            },
        )?;
        assert_eq!(bo.len() as u64, 131_072);
        assert_eq!(bt, 131_072);
        assert_eq!(bf, 1);
        assert_eq!(bo[0], 0x41);
        assert_eq!(bo[131_071], 0x41);
        let raw_over = hex("28b52ffd200a40000041414141414141414000004242424242424242");
        let (mut d_ro, mut o_ro) = (Decoder::new(), Vec::new());
        expect_err(
            "non-last raw over fcs",
            d_ro.push(&raw_over, &mut o_ro).err(),
            Error::Corrupt,
        );
        assert_eq!(o_ro.len() as u64, 8);
        expect_err(
            "non-last rle over fcs",
            stream_err(
                &hex("28b52ffd200a400000414141414141414142000042"),
                DecodeOptions {
                    max_out: DEFAULT_MAX_OUT,
                    max_window: 8_388_608,
                    reject_large_window: false,
                },
            ),
            Error::Corrupt,
        );
        let mut p1025: Vec<u8> = Vec::<u8>::with_capacity(1_025);
        for i in 0u64..64 {
            p1025.push((65 + (i % 8)) as u8);
        }
        p1025.extend_from_slice(&noise_bytes(961));
        let mut f1025: Vec<u8> = stream_encode(
            &p1025,
            1_025,
            EncodeOptions {
                window_log: 12,
                checksum: false,
                content_size: None,
            },
        )?;
        assert!(f1025.len() < 1_025);
        f1025[5] = 0x00;
        expect_err(
            "blk > limit at rem 1024",
            stream_err(
                &f1025,
                DecodeOptions {
                    max_out: 1_024,
                    max_window: 1_024,
                    reject_large_window: false,
                },
            ),
            Error::Corrupt,
        );
        expect_err(
            "blk > limit at rem 4096",
            stream_err(
                &f1025,
                DecodeOptions {
                    max_out: 4_096,
                    max_window: 1_024,
                    reject_large_window: false,
                },
            ),
            Error::Corrupt,
        );
        let valid_1024: Vec<u8> = stream_encode(
            &(&p1025)[..1_024],
            1_024,
            EncodeOptions {
                window_log: 10,
                checksum: false,
                content_size: None,
            },
        )?;
        assert!(matches!(
            stream_err(
                &valid_1024,
                DecodeOptions {
                    max_out: 1_024,
                    max_window: 1_024,
                    reject_large_window: false
                }
            ),
            None
        ));
        expect_err(
            "valid 1024 cap 1023",
            stream_err(
                &valid_1024,
                DecodeOptions {
                    max_out: 1_023,
                    max_window: 1_024,
                    reject_large_window: false,
                },
            ),
            Error::OutputTooLarge,
        );
        let (pa, pb): (Vec<u8>, Vec<u8>) = (
            (0u64..20_000)
                .map(|i| (65 + ((i * 5 + i / 97) % 26)) as u8)
                .collect::<Vec<_>>(),
            (0u64..140_000)
                .map(|i| (97 + ((i * 3 + (i >> 7)) % 16)) as u8)
                .collect::<Vec<_>>(),
        );
        let eopts = EncodeOptions {
            window_log: 16,
            checksum: true,
            content_size: None,
        };
        let (mut e_reuse, f1_ref, mut f1_got) = (
            Encoder::with_options(eopts),
            encode_one(&pa, eopts)?,
            Vec::new(),
        );
        e_reuse.push(&(&pa)[..4_096], &mut f1_got);
        e_reuse.push(&(&pa)[4_096..pa.len()], &mut f1_got);
        e_reuse.finish_reuse(&mut f1_got)?;
        assert!(&f1_ref == &f1_got);
        e_reuse.reset();
        let (f2_ref, mut f2_got) = (encode_one(&pb, eopts)?, Vec::new());
        e_reuse.push(&pb, &mut f2_got);
        e_reuse.finish_reuse(&mut f2_got)?;
        assert!(&f2_ref == &f2_got);
        let (mut e_sz, mut tmp) = (
            Encoder::with_options(EncodeOptions {
                window_log: 14,
                checksum: true,
                content_size: Some(10),
            }),
            Vec::new(),
        );
        e_sz.push(b"hello", &mut tmp);
        assert!(matches!(
            e_sz.finish_reuse(&mut tmp).err(),
            Some(EncodeError::ContentSizeMismatch)
        ));
        e_sz.reset();
        tmp.clear();
        e_sz.push(b"0123456789", &mut tmp);
        e_sz.finish_reuse(&mut tmp)?;
        assert_dec_eq(&tmp, DEFAULT_MAX_OUT, b"0123456789")?;
        let (raw1, raw2): (Vec<u8>, Vec<u8>) = (
            (0u64..12_000)
                .map(|i| (32 + ((i * 11) % 90)) as u8)
                .collect::<Vec<_>>(),
            (0u64..18_000)
                .map(|i| (48 + ((i + i / 31) % 40)) as u8)
                .collect::<Vec<_>>(),
        );
        let (z1, z2) = (compress(&raw1), compress(&raw2));
        let (mut dec, mut out1) = (Decoder::new(), Vec::new());
        dec.push(&z1, &mut out1)?;
        assert_eq!(dec.finish_reuse(&mut out1)?, raw1.len() as u64);
        assert!(&out1 == &raw1);
        dec.reset();
        let mut bad_out: Vec<u8> = Vec::new();
        dec.push(&(&z1)[..z1.len() - 2], &mut bad_out)?;
        expect_err(
            "dec finish trunc",
            dec.finish_reuse(&mut bad_out).err(),
            Error::Truncated,
        );
        dec.reset();
        let (mut out2, mut pos): (Vec<u8>, u64) = (Vec::new(), 0);
        while pos < z2.len() as u64 {
            let stop = (pos + 137).min(z2.len() as u64);
            let _ = dec.drain_with(&(&z2)[pos as usize..stop as usize], u64::MAX, |bytes| {
                out2.extend_from_slice(bytes)
            })?;
            pos = stop;
        }
        assert_eq!(
            dec.finish_with_reuse(|bytes| out2.extend_from_slice(bytes))?,
            raw2.len() as u64
        );
        assert!(&out2 == &raw2);
        let (mut dec_m, mut out3) = (Decoder::new(), Vec::new());
        dec_m.push(&z2, &mut out3)?;
        assert_eq!(
            dec_m.finish_with(|bytes| out3.extend_from_slice(bytes))?,
            raw2.len() as u64
        );
        assert!(&out3 == &raw2);
        let cf_vec = hex("28b52ffd00004500000001030000000000");
        let (cf, empty_f, valid_f) = (
            &cf_vec[..],
            hex(EMPTY_RAW_HEX),
            hex("28b52ffd00004500003061626364653000"),
        );
        let (mut fresh, mut out_f) = (Decoder::new(), Vec::new());
        expect_err(
            "direct fresh",
            fresh.push(cf, &mut out_f).err(),
            Error::Corrupt,
        );
        assert_eq!(fresh.have, 0);
        assert_eq!(fresh.body.len() as u64, 0);
        assert_eq!(out_f.len() as u64, 0);
        expect_err(
            "direct fresh retry",
            fresh.push(&cf[9..17], &mut out_f).err(),
            Error::Corrupt,
        );
        assert_eq!(fresh.have, 0);
        assert_eq!(out_f.len() as u64, 0);
        fresh.push(b"", &mut out_f)?;
        assert_eq!(out_f.len() as u64, 0);
        expect_err(
            "direct fresh fin",
            fresh.finish_reuse(&mut out_f).err(),
            Error::Truncated,
        );
        assert_eq!(out_f.len() as u64, 0);
        let (mut reused, mut out_ok, mut out_empty, mut out_stale) =
            (Decoder::new(), Vec::new(), Vec::new(), Vec::new());
        reused.push(&(&valid_f)[..12], &mut out_ok)?;
        reused.push(&(&valid_f)[12..17], &mut out_ok)?;
        assert_eq!(reused.finish_reuse(&mut out_ok)?, 6);
        assert!(&out_ok == b"abcde0");
        assert!(reused.body.len() >= 8);
        reused.reset();
        reused.push(&empty_f, &mut out_empty)?;
        assert_eq!(reused.have, 0);
        assert_eq!(reused.finish_reuse(&mut out_empty)?, 0);
        assert_eq!(out_empty.len() as u64, 0);
        reused.reset();
        expect_err(
            "direct stale",
            reused.push(cf, &mut out_stale).err(),
            Error::Corrupt,
        );
        assert_eq!(reused.have, 0);
        reused.push(&[0x78], &mut out_stale)?;
        assert_eq!(reused.have, 1);
        assert_eq!(out_stale.len() as u64, 0);
        expect_err(
            "direct stale fin",
            reused.finish_reuse(&mut out_stale).err(),
            Error::Truncated,
        );
        assert_eq!(out_stale.len() as u64, 0);
        reused.reset();
        reused.push(&empty_f, &mut out_empty)?;
        assert_eq!(reused.finish_reuse(&mut out_empty)?, 0);
        reused.reset();
        let mut out_rec: Vec<u8> = Vec::new();
        reused.push(&compress(b"recovered-ok"), &mut out_rec)?;
        assert_eq!(reused.finish_reuse(&mut out_rec)?, 12);
        assert!(&out_rec == b"recovered-ok");
        let (mut chunked, mut out_ch) = (Decoder::new(), Vec::new());
        chunked.push(&cf[..11], &mut out_ch)?;
        assert_eq!(chunked.have, 2);
        expect_err(
            "buf corrupt",
            chunked.push(&cf[11..17], &mut out_ch).err(),
            Error::Corrupt,
        );
        assert_eq!(chunked.have, 8);
        assert!(chunked.body.len() >= 8);
        expect_err(
            "buf retry",
            chunked.push(&[0x78], &mut out_ch).err(),
            Error::Corrupt,
        );
        assert_eq!(out_ch.len() as u64, 0);
        expect_err(
            "buf fin",
            chunked.finish_reuse(&mut out_ch).err(),
            Error::Truncated,
        );
        assert_eq!(out_ch.len() as u64, 0);
        Ok(())
    });
}

#[test]
fn zstd_push_bounded_drain_with_pending_and_take_pending_respect_step_caps_and_stay_empty_after_errors()
 {
    rt::testing::check(|| {
        let payload: Vec<u8> = vec![0; 8_388_608];
        let wire = compress(&payload);
        assert!(wire.len() < 1_024);
        let mut out: Vec<u8> = Vec::new();
        let (peak, steps) = assert_push_bounded(
            &wire,
            wire.len() as u64,
            65_536,
            DecodeOptions {
                max_out: u64::MAX,
                max_window: 8_388_608,
                reject_large_window: false,
            },
            &payload,
            1,
            &mut out,
        )?;
        assert!(steps >= 128);
        assert_eq!(peak, 65_536);
        let (m0, m1, m2, m3) = (
            noise_bytes(70_000),
            vec![0x41; 200_000],
            text_lines(4_000),
            noise_bytes(40_000),
        );
        let mix = concat(&[&m0[..], &m1[..], &m2[..], &m3[..]]);
        let mw: Vec<u8> = stream_encode(
            &mix,
            9_973,
            EncodeOptions {
                window_log: 17,
                checksum: true,
                content_size: None,
            },
        )?;
        assert!(mw.len() < mix.len());
        let (mpeak, _) = assert_push_bounded(
            &mw,
            777,
            4_096,
            DecodeOptions {
                max_out: u64::MAX,
                max_window: 8_388_608,
                reject_large_window: false,
            },
            &mix,
            1,
            &mut out,
        )?;
        assert_eq!(mpeak, 4_096);
        let rle_bomb = hex(RLE_128K_HEX);
        expect_err(
            "bounded cap 1024",
            bounded_err(
                &rle_bomb,
                4_096,
                DecodeOptions {
                    max_out: 1_024,
                    max_window: 8_388_608,
                    reject_large_window: false,
                },
            ),
            Error::OutputTooLarge,
        );
        assert!(matches!(
            bounded_err(
                &rle_bomb,
                65_536,
                DecodeOptions {
                    max_out: 131_072,
                    max_window: 8_388_608,
                    reject_large_window: false
                }
            ),
            None
        ));
        let (mut exact, mut ebuf) = (
            Decoder::with_options(DecodeOptions {
                max_out: 131_072,
                max_window: 8_388_608,
                reject_large_window: false,
            }),
            Vec::new(),
        );
        let (u1, m1) = exact.push_bounded(&rle_bomb, 65_536, &mut ebuf)?;
        assert_eq!(u1, rle_bomb.len() as u64);
        assert_eq!(m1, 65_536);
        assert_eq!(ebuf.len() as u64, 65_536);
        let (u2, m2) = exact.push_bounded(b"", 65_536, &mut ebuf)?;
        assert_eq!(u2, 0);
        assert_eq!(m2, 65_536);
        assert_eq!(ebuf.len() as u64, 131_072);
        assert_eq!(exact.frames(), 1);
        assert_eq!(exact.finish(&mut ebuf)?, 131_072);
        assert_eq!(ebuf.len() as u64, 131_072);
        let t3k = text_lines(3_000);
        let tw: Vec<u8> = stream_encode(
            &t3k,
            1_024,
            EncodeOptions {
                checksum: false,
                window_log: 17,
                content_size: None,
            },
        )?;
        let (mut d_cut, mut o_cut) = (
            Decoder::with_options(DecodeOptions {
                max_out: u64::MAX,
                max_window: 8_388_608,
                reject_large_window: false,
            }),
            Vec::new(),
        );
        let (cu, cm) = d_cut.push_bounded(&tw, 1, &mut o_cut)?;
        assert_eq!(cu, tw.len() as u64);
        assert_eq!(cm, 1);
        assert_eq!(o_cut.len() as u64, 1);
        assert_eq!(d_cut.finish(&mut o_cut)?, t3k.len() as u64);
        assert_eq!(o_cut.len() as u64, t3k.len() as u64);
        assert!(&o_cut == &t3k);
        let ew = compress(b"");
        let (mut d_ew, mut o_ew) = (
            Decoder::with_options(DecodeOptions {
                max_out: u64::MAX,
                max_window: 8_388_608,
                reject_large_window: false,
            }),
            Vec::new(),
        );
        let (eu, em) = d_ew.push_bounded(&ew, 1, &mut o_ew)?;
        assert_eq!(eu, ew.len() as u64);
        assert_eq!(em, 0);
        assert_eq!(o_ew.len() as u64, 0);
        assert_eq!(d_ew.frames(), 1);
        assert_eq!(d_ew.finish(&mut o_ew)?, 0);
        assert_eq!(o_ew.len() as u64, 0);
        let raw320: Vec<u8> = (0u64..320_000)
            .map(|i| {
                (if (i & 31) < 20 {
                    (i & 15) + 65
                } else {
                    ((i * 131) >> 4) & 255
                }) as u8
            })
            .collect::<Vec<_>>();
        let z320 = compress(&raw320);
        let zv = &z320[..];
        let (mut d1, mut out1, mut at1) = (Decoder::new(), Vec::new(), 0);
        while at1 < zv.len() as u64 {
            let end1 = (zv.len() as u64).min(at1 + 4_096);
            let (sub, mut sat) = (&zv[at1 as usize..end1 as usize], 0u64);
            loop {
                let before = out1.len() as u64;
                let (c, p) = d1.drain_with(&sub[sat as usize..sub.len()], 7_777, |bytes| {
                    out1.extend_from_slice(bytes)
                })?;
                assert!(p <= 7_777);
                assert_eq!(out1.len() as u64 - before, p);
                sat += c;
                if sat >= sub.len() as u64 && p == 0 {
                    break;
                }
            }
            at1 = end1;
        }
        assert_eq!(
            d1.finish_with(|bytes| out1.extend_from_slice(bytes))?,
            raw320.len() as u64
        );
        assert!(&out1 == &raw320);
        let (mut d2, mut out2, mut at2) = (Decoder::new(), Vec::new(), 0);
        loop {
            let pend_len: u64 = {
                let s = d2.pending(9_999);
                if !s.is_empty() {
                    out2.extend_from_slice(s);
                }
                s.len() as u64
            };
            assert!(pend_len <= 9_999);
            if pend_len > 0 {
                assert_eq!(d2.consume_pending(pend_len)?, pend_len);
            } else if at2 < zv.len() as u64 {
                at2 += d2.step(&zv[at2 as usize..(zv.len() as u64).min(at2 + 8_192) as usize])?;
            } else {
                break;
            }
        }
        assert_eq!(
            d2.finish_with(|bytes| out2.extend_from_slice(bytes))?,
            raw320.len() as u64
        );
        assert!(&out2 == &raw320);
        let plain = *b"abcdefghij";
        let pw = compress(&plain);
        let pv = &pw[..];
        let (mut d_part, mut sc_out) = (Decoder::new(), Vec::new());
        assert_no_pending(&mut d_part, 4)?;
        let at_p = d_part.step(pv)?;
        assert!(at_p < pv.len() as u64);
        assert_take_pending(&mut d_part, 3, b"abc")?;
        assert_eq!(d_part.bytes_out(), 3);
        assert_take_pending(&mut d_part, 0, b"defghij")?;
        assert_eq!(d_part.bytes_out(), 10);
        assert_no_pending(&mut d_part, 16)?;
        assert_eq!(
            at_p + d_part.step(&pv[at_p as usize..pv.len()])?,
            pv.len() as u64
        );
        assert_eq!(d_part.finish_reuse(&mut sc_out)?, 10);
        assert_eq!(sc_out.len() as u64, 0);
        let mut d_ex = Decoder::new();
        for &take_cap in [10u64, 110, 0].iter() {
            d_ex.reset();
            let at_e = d_ex.step(pv)?;
            assert_take_pending(&mut d_ex, take_cap, &plain)?;
            assert_eq!(take_pending_len(&mut d_ex, 1)?, 0);
            assert_eq!(
                at_e + d_ex.step(&pv[at_e as usize..pv.len()])?,
                pv.len() as u64
            );
            assert_eq!(d_ex.finish_reuse(&mut sc_out)?, 10);
        }
        let (bck, mut d_ck) = (flipped_last(pv, 0x01), Decoder::new());
        let at_ck = d_ck.step(&bck)?;
        assert_take_pending(&mut d_ck, 0, &plain)?;
        expect_err(
            "tp bad ck",
            d_ck.step(&(&bck)[at_ck as usize..bck.len()]).err(),
            Error::ChecksumMismatch,
        );
        assert_no_pending(&mut d_ck, 8)?;
        let (mut d_tr, tr_len) = (Decoder::new(), pv.len() as u64 - 2);
        let at_tr = d_tr.step(&pv[..tr_len as usize])?;
        assert_take_pending(&mut d_tr, 0, &plain)?;
        assert_eq!(
            at_tr + d_tr.step(&pv[at_tr as usize..tr_len as usize])?,
            tr_len
        );
        expect_err(
            "tp trunc",
            d_tr.finish_reuse(&mut sc_out).err(),
            Error::Truncated,
        );
        assert_no_pending(&mut d_tr, 8)?;
        let (short_f, mut d_sh) = (hex("28b52ffd2005190000616263"), Decoder::new());
        assert_eq!(d_sh.step(&short_f)?, short_f.len() as u64);
        assert_take_pending(&mut d_sh, 2, b"ab")?;
        expect_err(
            "tp short fcs",
            take_pending_len(&mut d_sh, 4).err(),
            Error::Corrupt,
        );
        assert_eq!(take_pending_len(&mut d_sh, 0)?, 0);
        Ok(())
    });
}

#[test]
fn zstd_streaming_keeps_drained_buffers_bounded_across_1_mib_65_mib_and_amortized_window_compaction()
 {
    rt::testing::check(|| {
        let (mut payload, line) = (
            Vec::<u8>::with_capacity(1_048_576),
            Str::lit("let value = compute(alpha, beta); // stream block\n"),
        );
        for round in 0u64..8 {
            let mut state = 17 + round * 7_919;
            for i in 0u64..131_072 {
                if (i % 128) < 96 {
                    payload.push(line.as_bytes()[(i % line.len() as u64) as usize]);
                } else {
                    state = (state * 48_271) % 2_147_483_647;
                    payload.push((state & 255) as u8);
                }
            }
        }
        let (mut enc, mut dec) = (Encoder::new(), Decoder::new());
        let (mut enc_buf, mut dec_buf) = (
            Vec::<u8>::with_capacity(8_192),
            Vec::<u8>::with_capacity(8_192),
        );
        let (mut sink, mut source) = (rt::Xxh64::new(0), rt::Xxh64::new(0));
        let (mut accepted, mut produced, mut max_enc, mut max_dec): (u64, u64, u64, u64) =
            (0, 0, 0, 0);
        for round in 0u64..8 {
            let part = &(&payload)[(round * 131_072) as usize..((round + 1) * 131_072) as usize];
            enc.push(part, &mut enc_buf);
            accepted = enc.bytes_in();
            source.update(part);
            max_enc = max_enc.max(enc_buf.len() as u64);
            let (p_r, pk_r) =
                drain_push_hashed(&mut dec, &enc_buf, 4_096, &mut dec_buf, &mut sink)?;
            produced += p_r;
            max_dec = max_dec.max(pk_r);
            enc_buf.truncate(0);
        }
        enc.finish(&mut enc_buf)?;
        max_enc = max_enc.max(enc_buf.len() as u64);
        let (p_t, pk_t) = drain_push_hashed(&mut dec, &enc_buf, 4_096, &mut dec_buf, &mut sink)?;
        produced += p_t;
        max_dec = max_dec.max(pk_t);
        let frames = dec.frames();
        assert_eq!(dec.finish(&mut dec_buf)?, 1_048_576);
        assert_eq!(accepted, 1_048_576);
        assert_eq!(produced, 1_048_576);
        assert_eq!(frames, 1);
        assert_eq!(sink.finish(), source.finish());
        assert!(max_enc > 0);
        assert!(max_enc <= 131_088);
        assert!(max_dec > 0);
        assert!(max_dec <= 131_072);
        assert_eq!(dec_buf.len() as u64, 0);
        let mut enc65 = Encoder::with_options(EncodeOptions {
            window_log: 17,
            checksum: true,
            content_size: None,
        });
        let (mut zst65, blk_a): (Vec<u8>, Vec<u8>) = (Vec::new(), vec![0x41; 131_072]);
        for _ in 0u64..520 {
            enc65.push(&blk_a, &mut zst65);
        }
        enc65.finish(&mut zst65)?;
        let target65: u64 = 520 * 131_072;
        assert!(target65 > DEFAULT_MAX_OUT);
        assert!(zst65.len() < 8_192);
        let def_err: Option<Error> = match 'try_248: {
            let (mut d0, mut sc0, mut pos0) = (Decoder::new(), Vec::new(), 0);
            while pos0 < zst65.len() as u64 {
                let stop = (pos0 + 64).min(zst65.len() as u64);
                match d0.push(&(&zst65)[pos0 as usize..stop as usize], &mut sc0) {
                    Ok(v) => v,
                    Err(e) => break 'try_248 Err(e),
                };
                sc0.truncate(0);
                pos0 = stop;
            }
            let _ = match d0.finish(&mut sc0) {
                Ok(v) => v,
                Err(e) => break 'try_248 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(err),
        };
        expect_err("65m default cap", def_err, Error::OutputTooLarge);
        let mut dec65 = Decoder::with_options(DecodeOptions {
            max_out: u64::MAX,
            max_window: 131_072,
            reject_large_window: false,
        });
        let (mut out65, mut max_live, mut count65, mut pos65): (Vec<u8>, u64, u64, u64) =
            (Vec::new(), 0, 0, 0);
        while pos65 < zst65.len() as u64 {
            let stop = (pos65 + 4).min(zst65.len() as u64);
            dec65.push(&(&zst65)[pos65 as usize..stop as usize], &mut out65)?;
            max_live = max_live.max(out65.len() as u64);
            count65 += out65.len() as u64;
            out65.truncate(0);
            pos65 = stop;
        }
        assert_eq!(dec65.finish(&mut out65)?, target65);
        assert_eq!(count65, target65);
        assert!(max_live <= 262_144);
        let rle8_hdr = concat(&[
            &hex("28b52ffd0050"),
            &repeat_unit(&[0x02, 0x00, 0x10, 0x41], 8),
        ]);
        let mut w_tiny = rt::clone_vec(&rle8_hdr);
        for i in 0u64..4_096 {
            let tag = (i & 255) as u8;
            w_tiny.extend_from_slice(&[
                if i == 4_095 { 0x21 } else { 0x20 },
                0x00,
                0x00,
                tag,
                0x55,
                0xaa,
                tag ^ 0xff,
            ]);
        }
        let mut dt = Decoder::with_options(DecodeOptions {
            max_out: 2_097_152,
            max_window: 1_048_576,
            reject_large_window: false,
        });
        let (mut ot, mut ht) = (Vec::new(), rt::Xxh64::new(0));
        let (seen_t, _) = drain_push_hashed(&mut dt, &w_tiny, 256, &mut ot, &mut ht)?;
        let slides_before = dt.window_slides();
        let exp_t: u64 = 1_048_576 + 4_096 * 4;
        assert_eq!(dt.finish(&mut ot)?, exp_t);
        assert_eq!(seen_t, exp_t);
        assert_eq!(slides_before, 0);
        let (mut rh, rle4k) = (rt::Xxh64::new(0), vec![0x41; 4_096]);
        for _ in 0u64..256 {
            rh.update(&rle4k);
        }
        for i in 0u64..4_096 {
            let tag = (i & 255) as u8;
            rh.update(&[tag, 0x55, 0xaa, tag ^ 0xff]);
        }
        assert_eq!(ht.finish(), rh.finish());
        let mut w_mid = rle8_hdr;
        let raw256: Vec<u8> = vec![0x5a; 256];
        for i in 0u64..8_192 {
            w_mid.extend_from_slice(&[if i == 8_191 { 0x01 } else { 0x00 }, 0x08, 0x00]);
            w_mid.extend_from_slice(&raw256);
        }
        let mut dm = Decoder::with_options(DecodeOptions {
            max_out: 4_194_304,
            max_window: 1_048_576,
            reject_large_window: false,
        });
        let (mut om, mut pm): (Vec<u8>, u64) = (Vec::new(), 0);
        while pm < w_mid.len() as u64 {
            let stop = (pm + 1_024).min(w_mid.len() as u64);
            dm.push(&(&w_mid)[pm as usize..stop as usize], &mut om)?;
            om.truncate(0);
            pm = stop;
        }
        let slides2 = dm.window_slides();
        assert_eq!(dm.finish(&mut om)?, 3_145_728);
        assert!(slides2 >= 1);
        assert!(slides2 <= 2);
        Ok(())
    });
}

#[test]
fn zstd_streaming_ring_and_linear_window_paths_honor_exact_caps_slides_and_grow_target_saturation()
{
    rt::testing::check(|| {
        let (mut raw, mut st): (Vec<u8>, u64) = (Vec::<u8>::with_capacity(950_000), 0x9e37_79b9);
        for i in 0u64..16_384 {
            st = (st * 48_271 + 1) % 2_147_483_647;
            raw.push(if (i & 7) < 5 {
                (97 + (st % 6)) as u8
            } else {
                (32 + (st % 60)) as u8
            });
        }
        while raw.len() < 900_000 {
            st = (st * 48_271 + 7) % 2_147_483_647;
            push_repeat_bytes(&mut raw, 1_024 + (st % 3_000), 19 + ((st >> 8) % 110));
            for _ in 0..(4 + ((st >> 16) % 24)) {
                st = (st * 48_271 + 3) % 2_147_483_647;
                raw.push((97 + (st % 12)) as u8);
            }
        }
        let ws = encode_one(&raw, EncodeOptions::small())?;
        let (mut ds, mut os) = (
            Decoder::with_options(DecodeOptions {
                max_out: 2_097_152,
                max_window: 4_096,
                reject_large_window: false,
            }),
            Vec::<u8>::with_capacity(raw.len()),
        );
        drain_bounded_into(&mut ds, &ws, 4_096, 32_768, None, &mut os)?;
        assert!(ds.window_slides() >= 2);
        assert!((ds.win.len() as u64) <= 2 * 4_096 + 131_072);
        assert_eq!(ds.finish(&mut os)?, raw.len() as u64);
        assert!(&os == &raw);
        let wm = encode_one(&raw, EncodeOptions::standard())?;
        let (mut dm, mut om) = (
            Decoder::with_options(DecodeOptions {
                max_out: 2_097_152,
                max_window: 131_072,
                reject_large_window: false,
            }),
            Vec::<u8>::with_capacity(raw.len()),
        );
        drain_bounded_into(&mut dm, &wm, 16_384, 131_072, None, &mut om)?;
        assert!(dm.window_slides() >= 1);
        assert!((dm.win.len() as u64) <= 2 * 131_072 + 131_072 + OUT_SLACK);
        assert_eq!(dm.finish(&mut om)?, raw.len() as u64);
        assert!(&om == &raw);
        let (w_cap, p_cap) = make_raw_blocks_frame(&[40_000, 42_000, 100_000], 13, 7);
        let (mut dc, mut oc) = (
            Decoder::with_options(DecodeOptions {
                max_out: u64::MAX,
                max_window: 4_096,
                reject_large_window: false,
            }),
            Vec::new(),
        );
        drain_bounded_into(&mut dc, &w_cap, 16_384, 32_768, None, &mut oc)?;
        assert_eq!(dc.eff_window, 4_096);
        assert_eq!(dc.block_limit, 131_072);
        assert!(dc.window_slides() >= 1);
        assert_eq!(dc.win.len() as u64, 4_096 + 131_072 + OUT_SLACK);
        assert_eq!(dc.finish(&mut oc)?, p_cap.len() as u64);
        assert!(&oc == &p_cap);
        let (w_goal, p_goal) = make_raw_blocks_frame(&[120_000, 40_000, 100_000], 29, 3);
        let (mut dg, mut og) = (
            Decoder::with_options(DecodeOptions {
                max_out: u64::MAX,
                max_window: 131_072,
                reject_large_window: false,
            }),
            Vec::new(),
        );
        drain_bounded_into(&mut dg, &w_goal, 16_384, 32_768, Some(393_344), &mut og)?;
        assert_eq!(dg.eff_window, 131_072);
        assert_eq!(dg.block_limit, 131_072);
        assert!(dg.win.len() <= 393_344);
        assert_eq!(dg.finish(&mut og)?, p_goal.len() as u64);
        assert!(&og == &p_goal);
        let zero_cases: [(Str, u64); 4] = [
            (Str::from(EMPTY_RAW_HEX), 512),
            (Str::from(EMPTY_RAW_HEX), 0),
            (Str::lit("28b52ffd00001500000000"), 512),
            (Str::lit("28b52ffd800000000000010000"), 512),
        ];
        for (fh, mw) in zero_cases.iter() {
            let (mut dz, mut oz) = (
                Decoder::with_options(DecodeOptions {
                    max_out: 0,
                    max_window: *mw,
                    reject_large_window: false,
                }),
                Vec::new(),
            );
            dz.push(&hex(fh), &mut oz)?;
            assert_eq!(dz.win.len() as u64, 0);
            assert_eq!(dz.finish_reuse(&mut oz)?, 0);
            assert_eq!(oz.len() as u64, 0);
        }
        let (hi_comp, hi_raw) = (
            hex("28b52ffd000025000010686900"),
            hex("28b52ffd00001100006869"),
        );
        for &fh in [&hi_comp[..], &hi_raw[..]].iter() {
            let (mut dz, mut oz) = (
                Decoder::with_options(DecodeOptions {
                    max_out: 0,
                    max_window: 512,
                    reject_large_window: false,
                }),
                Vec::new(),
            );
            expect_err(
                "lin hi cap 0",
                dz.push(fh, &mut oz).err(),
                Error::OutputTooLarge,
            );
            assert_eq!(dz.win.len() as u64, 0);
            assert_eq!(oz.len() as u64, 0);
        }
        let (mut dp, mut op) = (
            Decoder::with_options(DecodeOptions {
                max_out: 2,
                max_window: 512,
                reject_large_window: false,
            }),
            Vec::new(),
        );
        dp.push(&hi_raw, &mut op)?;
        expect_err(
            "lin 2nd frame cap",
            dp.push(&hi_comp, &mut op).err(),
            Error::OutputTooLarge,
        );
        assert_eq!(dp.win.len() as u64, 0);
        assert_eq!(dp.pending(0).len() as u64, 0);
        assert_eq!(dp.pending(1).len() as u64, 0);
        assert!(&op == b"hi");
        dp.reset();
        let mut opr: Vec<u8> = Vec::new();
        dp.push(&hi_comp, &mut opr)?;
        assert_eq!(dp.finish_reuse(&mut opr)?, 2);
        assert!(&opr == b"hi");
        let small10 = hex("28b52ffd000051000030313233343536373839");
        assert_lin_ok(&small10, 20, b"0123456789")?;
        let (mut dsms, mut osms) = (
            Decoder::with_options(DecodeOptions {
                max_out: 9,
                max_window: 512,
                reject_large_window: false,
            }),
            Vec::new(),
        );
        expect_err(
            "lin 10 cap 9",
            dsms.push(&small10, &mut osms).err(),
            Error::OutputTooLarge,
        );
        assert_eq!(osms.len() as u64, 0);
        let med_p: Vec<u8> = (0u64..200)
            .map(|i| ((i * 7 + 3) & 255) as u8)
            .collect::<Vec<_>>();
        assert_lin_ok(
            &concat(&[&hex("28b52ffd0000410600"), &med_p[..]]),
            328,
            &med_p,
        )?;
        let imax = i64::MAX as u64;
        let grow_cases: [(u64, u64, u64); 7] = [
            (0, 0, 0),
            (10, 10, 20),
            (OUT_SLACK, OUT_SLACK, OUT_SLACK * 2),
            (200, 200, 328),
            (imax - OUT_SLACK, u64::MAX, imax),
            (imax, imax, imax),
            (u64::MAX, u64::MAX, u64::MAX),
        ];
        for &(w, lim, want) in grow_cases.iter() {
            assert_eq!(grow_target(w, lim), want);
        }
        Ok(())
    });
}

#[test]
fn zstd_lz77_head_tables_clear_dirty_state_track_rolling_origins_and_respect_window_log_boundaries()
{
    rt::testing::check(|| {
        for &n in [0u64, 1, 16, 64, 512].iter() {
            let text = cycle_bytes("abcde", n);
            assert_roundtrip(&text)?;
            assert_roundtrip(&noise_bytes(n))?;
            let once = compress(&text);
            let again = compress(&text);
            assert!(&once == &again);
        }
        let rep = cycle_bytes("abcde", 512);
        assert!(fresh_trace(&rep, 0).len() > 4);
        assert!(compress(&rep).len() < 64);
        let lines20 = text_lines(20);
        assert!((compress(&lines20).len() as u64) < lines20.len() as u64 / 4);
        let (a, b, mut mixed) = (
            text_lines(400),
            cycle_bytes("zyxwvutsrq-0123456789-", 9_000),
            noise_bytes(3_000),
        );
        mixed.extend_from_slice(&cycle_bytes("lmnop", 2_000));
        mixed.extend_from_slice(&(&a)[..4_000]);
        let (want_a, want_b, want_m, want_mh) = (
            fresh_trace(&a, 0),
            fresh_trace(&b, 0),
            fresh_trace(&mixed, 0),
            fresh_trace(&mixed, 2_500),
        );
        assert!(want_a.len() > 4);
        assert!(want_b.len() > 4);
        let (mut heads, mut chain): (Vec<u32>, Vec<u32>) =
            (vec![0; HASH_SIZE as usize], vec![0; HASH_SIZE as usize]);
        let mut phase: HeadsPhase = HeadsPhase::Zeroed;
        assert!(&seq_trace(&a, 0, &mut heads, &mut phase, &mut chain) == &want_a);
        assert!(matches!(phase, HeadsPhase::Warm));
        let dirty_cases: [(&[u8], u64, &[u64]); 4] = [
            (&b[..], 0, &want_b[..]),
            (&mixed[..], 0, &want_m[..]),
            (&mixed[..], 2_500, &want_mh[..]),
            (&a[..], 0, &want_a[..]),
        ];
        for &(src, start, want) in dirty_cases.iter() {
            phase = HeadsPhase::Dirty;
            assert!(&seq_trace(src, start, &mut heads, &mut phase, &mut chain) == want);
        }
        for i in 0..HASH_SIZE {
            heads[i as usize] = ((i % 97) + 1) as u32;
        }
        let mut poisoned: HeadsPhase = HeadsPhase::Dirty;
        assert!(&seq_trace(&b, 0, &mut heads, &mut poisoned, &mut chain) == &want_b);
        heads.fill(0x5555_1234);
        chain.fill(0x7777_4321);
        let (mut dphase, eight) = (
            HeadsPhase::Dirty,
            [0x17, 0xa3, 0x5c, 0x91, 0x42, 0x8e, 0x0b, 0xd4],
        );
        let _ = seq_trace(&eight, 0, &mut heads, &mut dphase, &mut chain);
        let word = load_u64_le(&eight, 0);
        let (want_ks, want_fps) = hash4_tagged(word as u32, 64 - 15, HASH_SIZE - 1);
        let (want_kw, want_fpw) = hash8_tagged(word, 64 - 15, HASH_SIZE - 1);
        let (mut nz_s, mut nz_w): (u64, u64) = (0, 0);
        for i in 0..HASH_SIZE {
            if i == want_ks {
                assert_eq!(heads[i as usize], (want_fps | 1));
                nz_s += 1;
            } else {
                assert_eq!(heads[i as usize], 0);
            }
            if i == want_kw {
                assert_eq!(chain[i as usize], (want_fpw | 1));
                nz_w += 1;
            } else {
                assert_eq!(chain[i as usize], 0);
            }
        }
        assert_eq!(nz_s, 1);
        assert_eq!(nz_w, 1);
        let mut fresh: HeadsPhase = HeadsPhase::Zeroed;
        let tiny_tr = seq_trace(&cycle_bytes("ab", 7), 0, &mut heads, &mut fresh, &mut chain);
        assert_eq!(tiny_tr.len() as u64, 4);
        assert_eq!(tiny_tr[0], 0);
        assert!(matches!(fresh, HeadsPhase::Zeroed));
        let (wl, win): (u64, u64) = (10, 1_024);
        let mut enc = Encoder::with_options(EncodeOptions {
            window_log: wl,
            checksum: true,
            content_size: None,
        });
        for &delta in [0u64, 1, 2].iter() {
            let (gap, needle) = (win - 1 + delta, cycle_bytes("K9pQ-7xR_3mZ!", 48));
            let (filler, mut plain) = (
                noise_bytes(gap + 64),
                Vec::<u8>::with_capacity((gap + 128) as usize),
            );
            plain.extend_from_slice(&needle);
            plain.extend_from_slice(&(&filler)[..(gap - needle.len() as u64) as usize]);
            plain.extend_from_slice(&needle);
            let mut wire: Vec<u8> = Vec::new();
            push_all_flushed(&mut enc, &plain, 193, &mut wire);
            let full_wire = encode_one(
                &plain,
                EncodeOptions {
                    window_log: wl,
                    checksum: true,
                    content_size: Some(plain.len() as u64),
                },
            )?;
            assert_stream_eq(
                &full_wire,
                73,
                DecodeOptions {
                    max_out: plain.len() as u64 + 64,
                    max_window: win,
                    reject_large_window: false,
                },
                &plain,
                1,
            )?;
            let (mut fenc, mut fwire) = (
                Encoder::with_options(EncodeOptions {
                    window_log: wl,
                    checksum: true,
                    content_size: None,
                }),
                Vec::new(),
            );
            push_all_flushed(&mut fenc, &plain, 193, &mut fwire);
            assert!(&wire == &fwire);
            fenc.finish(&mut fwire)?;
            assert_stream_eq(
                &fwire,
                59,
                DecodeOptions {
                    max_out: plain.len() as u64 + 64,
                    max_window: win,
                    reject_large_window: false,
                },
                &plain,
                1,
            )?;
            enc.reset();
        }
        let (mut last_wire, tail) = (Vec::new(), text_lines(30));
        enc.push(&tail, &mut last_wire);
        enc.finish(&mut last_wire)?;
        assert_stream_eq(
            &last_wire,
            61,
            DecodeOptions {
                max_out: tail.len() as u64 + 64,
                max_window: win,
                reject_large_window: false,
            },
            &tail,
            1,
        )?;
        let (mut rh, mut rw, mut rl): (Vec<u32>, Vec<u32>, Vec<u8>) = (
            vec![0; HASH_SIZE as usize],
            vec![0; HASH_SIZE as usize],
            vec![0; 4_096],
        );
        let mut rseq: Vec<SeqCode> = Vec::new();
        let (mut rph, mut r0, mut r1, mut r2) = (HeadsPhase::Zeroed, 1, 4, 8);
        let rdata = text_lines(80);
        let _ = find_sequences_nodict_fast(
            &(&rdata)[..1_024],
            &mut rh,
            15,
            &mut rph,
            &mut rw,
            &mut rl,
            &mut rseq,
            &mut r0,
            &mut r1,
            &mut r2,
            0,
            1_024,
            0,
        );
        assert!(matches!(rph, HeadsPhase::Warm));
        let (_, c2) = find_sequences_nodict_fast(
            &(&rdata)[512..1_536],
            &mut rh,
            15,
            &mut rph,
            &mut rw,
            &mut rl,
            &mut rseq,
            &mut r0,
            &mut r1,
            &mut r2,
            512,
            1_024,
            512,
        );
        assert!(matches!(rph, HeadsPhase::Warm));
        assert!(c2 > 0);
        rph = HeadsPhase::Dirty;
        let (_, c3) = find_sequences_nodict_fast(
            &(&rdata)[1_024..2_048],
            &mut rh,
            15,
            &mut rph,
            &mut rw,
            &mut rl,
            &mut rseq,
            &mut r0,
            &mut r1,
            &mut r2,
            0,
            1_024,
            0,
        );
        assert!(matches!(rph, HeadsPhase::Warm));
        assert!(c3 > 0);
        let (mut all, mut fenc2, mut fwire2) = (Vec::new(), Encoder::new(), Vec::new());
        let fa = text_lines(300);
        let (fn5, fc20, fc64) = (
            noise_bytes(5_000),
            cycle_bytes("qrstuvwxyz0123", 20_000),
            cycle_bytes("abcde", 64),
        );
        for &part in [&fa[..], &fn5[..], &fc20[..], &fc64[..], &(&fa)[..16]].iter() {
            push_flushed(&mut fenc2, part, &mut fwire2);
            all.extend_from_slice(part);
        }
        fenc2.finish(&mut fwire2)?;
        assert_dec_eq(&fwire2, DEFAULT_MAX_OUT, &all)?;
        assert!((fwire2.len() as u64) < all.len() as u64 / 2);
        let mut big = cycle_bytes("first block payload; ", 131_072);
        big.extend_from_slice(&cycle_bytes("SECOND-BLOCK/other#text|", 131_072));
        big.extend_from_slice(&noise_bytes(512));
        assert!((compress(&big).len() as u64) < big.len() as u64 / 20);
        assert_roundtrip(&big)?;
        Ok(())
    });
}

#[test]
fn zstd_nodict_matchers_validate_guards_without_allocating_match_the_generic_fast_path_and_grow_seq_buf_lazily()
 {
    rt::testing::check(|| {
        let (mut eu32, mut eu8): (Vec<u32>, Vec<u8>) = (Vec::new(), Vec::new());
        let (mut h16, mut w16, mut lits): (Vec<u32>, Vec<u32>, Vec<u8>) = (
            vec![0; 65_536],
            vec![0; 65_536],
            vec![0; BLOCK_MAX as usize],
        );
        let (rnd, mut seq_buf) = (xorshift_bytes(BLOCK_MAX, 0x243f_6a88_85a3_08d3), Vec::new());
        let (mut phase, mut r0, mut r1, mut r2) = (HeadsPhase::Zeroed, 1, 4, 8);
        let (a0, b0) = (heap_allocs(), rt::perf::heap_bytes());
        assert_eq!(
            find_sequences_nodict_16(
                &rnd,
                &mut eu32,
                &mut phase,
                &mut w16,
                &mut lits,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(
            find_sequences_nodict_16(
                &rnd,
                &mut h16,
                &mut phase,
                &mut eu32,
                &mut lits,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(
            find_sequences_nodict_16(
                &rnd,
                &mut h16,
                &mut phase,
                &mut w16,
                &mut eu8,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(
            find_sequences_nodict_16(
                &rnd,
                &mut h16,
                &mut phase,
                &mut w16,
                &mut lits,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                BLOCK_MAX,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(
            find_sequences_nodict_16(
                &(&rnd)[..7],
                &mut h16,
                &mut phase,
                &mut w16,
                &mut lits,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(
            find_sequences_nodict_fast(
                &rnd,
                &mut eu32,
                15,
                &mut phase,
                &mut w16,
                &mut lits,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(
            find_sequences_nodict_fast(
                &rnd,
                &mut h16,
                15,
                &mut phase,
                &mut w16,
                &mut eu8,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(
            find_sequences_nodict_fast(
                &rnd,
                &mut h16,
                9,
                &mut phase,
                &mut w16,
                &mut lits,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(
            find_sequences_nodict_fast(
                &rnd,
                &mut h16,
                21,
                &mut phase,
                &mut w16,
                &mut lits,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(heap_allocs(), a0);
        assert_eq!(rt::perf::heap_bytes(), b0);
        let (a1, b1) = (heap_allocs(), rt::perf::heap_bytes());
        assert_eq!(
            find_sequences_nodict_16(
                &(&rnd)[..15],
                &mut h16,
                &mut phase,
                &mut w16,
                &mut lits,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(
            find_sequences_nodict_16(
                &(&rnd)[..16],
                &mut h16,
                &mut phase,
                &mut w16,
                &mut lits,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                12,
                BLOCK_MAX,
                16
            )
            .1,
            0
        );
        assert_eq!(
            find_sequences_nodict_16(
                &(&rnd)[..16_384],
                &mut h16,
                &mut phase,
                &mut w16,
                &mut lits,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                32
            )
            .1,
            0
        );
        assert_eq!(
            find_sequences_nodict_16(
                &rnd,
                &mut h16,
                &mut phase,
                &mut w16,
                &mut lits,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                20_000
            )
            .1,
            0
        );
        phase = HeadsPhase::Dirty;
        assert_eq!(
            find_sequences_nodict_fast(
                &rnd,
                &mut h16,
                15,
                &mut phase,
                &mut w16,
                &mut lits,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(seq_buf.len() as u64, 0);
        assert_eq!(heap_allocs(), a1);
        assert_eq!(rt::perf::heap_bytes(), b1);
        let (modest, mut modest_seq) = (text_lines(3_277), Vec::new());
        phase = HeadsPhase::Dirty;
        let b2 = rt::perf::heap_bytes();
        let (_, mcount) = find_sequences_nodict_16(
            &(&modest)[..BLOCK_MAX as usize],
            &mut h16,
            &mut phase,
            &mut w16,
            &mut lits,
            &mut modest_seq,
            &mut r0,
            &mut r1,
            &mut r2,
            0,
            BLOCK_MAX,
            0,
        );
        let b3 = rt::perf::heap_bytes();
        assert!(mcount > 0);
        assert!(mcount <= SEQ_BUF_INIT_CAP);
        assert_eq!(modest_seq.len() as u64, mcount);
        assert!(b3.saturating_sub(b2) <= SEQ_BUF_INIT_CAP * 16 + 64);
        let mut out = Vec::<u8>::with_capacity((BLOCK_MAX * 2 + 256) as usize);
        let bc0 = rt::perf::heap_bytes();
        let _ = compress_into(&rnd, &mut out);
        assert!(rt::perf::heap_bytes().saturating_sub(bc0) < 900_000);
        assert_dec_eq(&out, DEFAULT_MAX_OUT, &rnd)?;
        let rnd256 = xorshift_bytes(BLOCK_MAX * 2 + 77, 0x1319_8a2e_0370_7344);
        out.clear();
        let _ = compress_into(&rnd256, &mut out);
        assert_dec_eq(&out, DEFAULT_MAX_OUT, &rnd256)?;
        let dense = dense_4byte_match_block(BLOCK_MAX);
        phase = HeadsPhase::Dirty;
        let (_, c16) = find_sequences_nodict_16(
            &dense,
            &mut h16,
            &mut phase,
            &mut w16,
            &mut lits,
            &mut seq_buf,
            &mut r0,
            &mut r1,
            &mut r2,
            0,
            BLOCK_MAX,
            0,
        );
        assert!(c16 > 16_384);
        assert!(c16 <= BLOCK_MAX / 4);
        assert_eq!(seq_buf.len() as u64, c16);
        phase = HeadsPhase::Dirty;
        let da0 = heap_allocs();
        let (_, c16_w) = find_sequences_nodict_16(
            &dense,
            &mut h16,
            &mut phase,
            &mut w16,
            &mut lits,
            &mut seq_buf,
            &mut r0,
            &mut r1,
            &mut r2,
            0,
            BLOCK_MAX,
            0,
        );
        assert_eq!(c16_w, c16);
        assert_eq!(heap_allocs(), da0);
        let mut seq_fast: Vec<SeqCode> = Vec::new();
        phase = HeadsPhase::Dirty;
        let (_, c15) = find_sequences_nodict_fast(
            &dense,
            &mut h16,
            15,
            &mut phase,
            &mut w16,
            &mut lits,
            &mut seq_fast,
            &mut r0,
            &mut r1,
            &mut r2,
            0,
            BLOCK_MAX,
            0,
        );
        assert!(c15 > 16_384);
        assert!(c15 <= BLOCK_MAX / 4);
        assert_eq!(seq_fast.len() as u64, c15);
        assert_eq!(
            find_sequences_nodict_16(
                &dense,
                &mut h16,
                &mut phase,
                &mut w16,
                &mut eu8,
                &mut seq_buf,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(seq_buf.len() as u64, 0);
        assert_roundtrip(&dense)?;
        assert_roundtrip(&dense_4byte_match_block(BLOCK_MAX + 32_768))?;
        let cap: u64 = 40_960;
        let (mut hf, mut wf, mut lf): (Vec<u32>, Vec<u32>, Vec<u8>) =
            (vec![0; 65_536], vec![0; 65_536], vec![0; cap as usize]);
        let (mut s16, mut sf, mut l16) = (Vec::new(), Vec::new(), vec![0; cap as usize]);
        let (txt, rnd_p, dense_p) = (
            text_lines(1_500),
            xorshift_bytes(cap, 0x517c_c1b7_2722_0a95),
            dense_4byte_match_block(cap),
        );
        let (mut mix, mut pos) = (rt::clone_vec(&rnd_p), 128u64);
        while pos + 20 <= cap {
            for j in 0u64..12 {
                mix[(pos + j) as usize] = txt[((pos + j) % 257) as usize];
            }
            pos += 128;
        }
        let t_slice = &(&txt)[..cap as usize];
        for &win in [0u64, 32, 1_024, 4_096, 16_384].iter() {
            assert_nodict_16_matches_fast(
                t_slice,
                0,
                win,
                0,
                1,
                4,
                8,
                HeadsPhase::Dirty,
                &mut h16,
                &mut w16,
                &mut l16,
                &mut s16,
                &mut hf,
                &mut wf,
                &mut lf,
                &mut sf,
            );
            assert_nodict_16_matches_fast(
                &mix,
                0,
                win,
                4_096,
                0,
                win,
                win + 1,
                HeadsPhase::Dirty,
                &mut h16,
                &mut w16,
                &mut l16,
                &mut s16,
                &mut hf,
                &mut wf,
                &mut lf,
                &mut sf,
            );
            assert_nodict_16_matches_fast(
                &dense_p,
                0,
                win,
                8_192,
                win,
                win + 1,
                4,
                HeadsPhase::Dirty,
                &mut h16,
                &mut w16,
                &mut l16,
                &mut s16,
                &mut hf,
                &mut wf,
                &mut lf,
                &mut sf,
            );
        }
        assert_nodict_16_matches_fast(
            t_slice,
            0,
            4_096,
            0,
            1,
            4,
            8,
            HeadsPhase::Dirty,
            &mut h16,
            &mut w16,
            &mut l16,
            &mut s16,
            &mut hf,
            &mut wf,
            &mut lf,
            &mut sf,
        );
        assert_nodict_16_matches_fast(
            t_slice,
            16_384,
            4_096,
            0,
            16,
            32,
            64,
            HeadsPhase::Warm,
            &mut h16,
            &mut w16,
            &mut l16,
            &mut s16,
            &mut hf,
            &mut wf,
            &mut lf,
            &mut sf,
        );
        assert_nodict_16_matches_fast(
            &rnd_p,
            0,
            2_048,
            123,
            7,
            19,
            53,
            HeadsPhase::Dirty,
            &mut h16,
            &mut w16,
            &mut l16,
            &mut s16,
            &mut hf,
            &mut wf,
            &mut lf,
            &mut sf,
        );
        assert_nodict_16_matches_fast(
            &(&rnd_p)[..16_392],
            0,
            65_536,
            0,
            3,
            5,
            9,
            HeadsPhase::Dirty,
            &mut h16,
            &mut w16,
            &mut l16,
            &mut s16,
            &mut hf,
            &mut wf,
            &mut lf,
            &mut sf,
        );
        let rep7 = cycle_bytes("ABCDEFG", 64);
        for len in 8u64..41 {
            assert_nodict_16_matches_fast(
                &(&rep7)[..len as usize],
                0,
                1_024,
                0,
                7,
                1,
                14,
                HeadsPhase::Dirty,
                &mut h16,
                &mut w16,
                &mut l16,
                &mut s16,
                &mut hf,
                &mut wf,
                &mut lf,
                &mut sf,
            );
            assert_nodict_16_matches_fast(
                &t_slice[..len as usize],
                0,
                16,
                0,
                1,
                4,
                8,
                HeadsPhase::Dirty,
                &mut h16,
                &mut w16,
                &mut l16,
                &mut s16,
                &mut hf,
                &mut wf,
                &mut lf,
                &mut sf,
            );
        }
        let big256 = text_lines(8_000);
        let bs256 = &(&big256)[..262_144];
        let o16 = encode_one(
            bs256,
            EncodeOptions {
                window_log: 16,
                checksum: true,
                content_size: Some(bs256.len() as u64),
            },
        )?;
        assert_dec_eq(&o16, DEFAULT_MAX_OUT, bs256)?;
        let (mut h17, mut l17): (Vec<u32>, Vec<u8>) = (vec![0; DUAL_17_LEN as usize], vec![0; 64]);
        let (mut s17, mut p17) = (Vec::new(), HeadsPhase::Zeroed);
        assert_eq!(
            find_sequences_nodict_17(
                b"12345678",
                &mut h17,
                &mut p17,
                &mut l17,
                &mut s17,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(
            find_sequences_nodict_17(
                b"123456789",
                &mut eu32,
                &mut p17,
                &mut l17,
                &mut s17,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(
            find_sequences_nodict_17(
                b"123456789",
                &mut h17,
                &mut p17,
                &mut eu8,
                &mut s17,
                &mut r0,
                &mut r1,
                &mut r2,
                0,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        assert_eq!(
            find_sequences_nodict_17(
                b"123456789",
                &mut h17,
                &mut p17,
                &mut l17,
                &mut s17,
                &mut r0,
                &mut r1,
                &mut r2,
                9,
                BLOCK_MAX,
                0
            )
            .1,
            0
        );
        let pat17 = *b"alpha-beta-gamma-delta-0123456789-alpha-beta-gamma-delta!";
        let big17: Vec<u8> = (0u64..200_000)
            .map(|i| {
                if (i & 255) == 0 {
                    ((i >> 8) & 255) as u8
                } else {
                    pat17[(i % pat17.len() as u64) as usize]
                }
            })
            .collect::<Vec<_>>();
        let enc17 = compress(&big17);
        assert!(enc17.len() < 10_000);
        assert_dec_eq(&enc17, 200_000, &big17)?;
        let (mut se18, mut sout18) = (
            Encoder::with_options(EncodeOptions {
                window_log: 18,
                checksum: true,
                content_size: None,
            }),
            Vec::new(),
        );
        for _ in 0u64..3 {
            se18.push(&big17, &mut sout18);
        }
        se18.finish_reuse(&mut sout18)?;
        let sdec18 = decompress(&sout18, 600_000)?;
        assert_eq!(sdec18.len() as u64, 600_000);
        for k in 0u64..3 {
            assert!(&(&sdec18)[(k * 200_000) as usize..((k + 1) * 200_000) as usize] == &big17);
        }
        let mut sc17 = CompressScratch::new();
        let c1 = compress_with_scratch(&big17, &mut sc17);
        let c2_s = compress_with_scratch(b"tiny payload for scratch shrink", &mut sc17);
        let c3_b = compress_with_scratch(&big17, &mut sc17);
        assert_dec_eq(&c1, 200_000, &big17)?;
        assert_dec_eq(&c2_s, 64, b"tiny payload for scratch shrink")?;
        assert_dec_eq(&c3_b, 200_000, &big17)?;
        let rnd160 = xorshift_bytes(160_000, 0x9e37_79b9_7f4a_7c15);
        assert_dec_eq(&compress_with_scratch(&rnd160, &mut sc17), 160_000, &rnd160)?;
        let mut se23 = Encoder::with_options(EncodeOptions {
            window_log: 23,
            checksum: true,
            content_size: None,
        });
        assert!(se23.win.len() as u64 + 1 < ORIGIN_MAX_TAG);
        let mut o23: Vec<u8> = Vec::new();
        se23.push(&big17, &mut o23);
        se23.finish_reuse(&mut o23)?;
        assert_dec_eq(&o23, 200_000, &big17)?;
        Ok(())
    });
}

// Seeded differential and invariant models
#[test]
fn zstd_round_trips_deterministically_across_one_shot_scratch_and_streaming_entry_points() {
    fn run(seed: u64) -> TestResult {
        let mut tape = Tape::fresh(seed);
        let (mut csc, mut dsc) = (CompressScratch::new(), DecompressScratch::new());
        let (mut wire_buf, mut into_buf, mut out_buf) = (
            Vec::<u8>::with_capacity(10_240),
            Vec::<u8>::with_capacity(10_240),
            Vec::<u8>::with_capacity(10_240),
        );
        let caps: [u64; 4] = [32, 256, 2_048, 8_192];
        for _ in 0u64..60 {
            let plain = {
                let max_len = caps[tape.pick(caps.len() as u64) as usize];
                make_tape_payload(&mut tape, max_len)
            };
            let pv = &plain[..];
            let wire = compress(pv);
            let pre: [u8; 2] = [tape.pick(256) as u8, tape.pick(256) as u8];
            copy_into_u8(&pre, &mut wire_buf);
            assert_eq!(
                compress_with_scratch_into(pv, &mut csc, &mut wire_buf),
                wire.len() as u64
            );
            assert_appended(&wire_buf, &pre, &wire);
            if tape.pick(4) == 0 {
                into_buf.clear();
                assert_eq!(compress_into(pv, &mut into_buf), wire.len() as u64);
                assert!(&into_buf == &wire);
            }
            assert_dec_eq(&wire, pv.len() as u64, pv)?;
            copy_into_u8(&pre, &mut out_buf);
            assert_eq!(
                decompress_with_scratch_into(&wire, pv.len() as u64, &mut dsc, &mut out_buf)?,
                pv.len() as u64
            );
            assert_appended(&out_buf, &pre, pv);
            if !pv.is_empty() {
                expect_err(
                    "seed cap",
                    decompress(&wire, tape.pick(pv.len() as u64)).err(),
                    Error::OutputTooLarge,
                );
            }
            let opts = EncodeOptions {
                window_log: 10 + tape.pick(8),
                checksum: tape.bool(),
                content_size: if tape.bool() {
                    Some(pv.len() as u64)
                } else {
                    None
                },
            };
            let (c1, c2) = (1 + tape.pick(512), 1 + tape.pick(512));
            let (sw1, sw2) = (stream_encode(pv, c1, opts)?, stream_encode(pv, c2, opts)?);
            assert!(&sw1 == &sw2);
            assert_dec_eq(&sw1, pv.len() as u64, pv)?;
            assert_stream_eq(
                &sw1,
                1 + tape.pick(256),
                DecodeOptions {
                    max_out: pv.len() as u64,
                    max_window: 8_388_608,
                    reject_large_window: false,
                },
                pv,
                1,
            )?;
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn zstd_rejects_truncated_prefixes_trailing_bytes_and_tight_caps_and_bounds_mutated_or_malformed_frames()
 {
    fn run(seed: u64) -> TestResult {
        let mut tape = Tape::fresh(seed);
        let (mut dsc, mut out, mut mut_f, mut mal) = (
            DecompressScratch::new(),
            Vec::<u8>::with_capacity(4_096),
            Vec::<u8>::with_capacity(4_096),
            Vec::<u8>::with_capacity(256),
        );
        for _ in 0u64..200 {
            let plain = make_tape_payload(&mut tape, 2_048);
            let pv = &plain[..];
            let mut wire: Vec<u8> = if tape.bool() {
                compress(pv)
            } else {
                encode_one(
                    pv,
                    EncodeOptions {
                        checksum: false,
                        window_log: 17,
                        content_size: None,
                    },
                )?
            };
            let pre: [u8; 3] = [
                tape.pick(256) as u8,
                tape.pick(256) as u8,
                tape.pick(256) as u8,
            ];
            let cut = tape.pick(wire.len() as u64);
            assert_scratch_pfx_err(
                "seed trunc",
                &(&wire)[..cut as usize],
                pv.len() as u64 + 64,
                &pre,
                ErrWant::Any,
                &mut dsc,
                &mut out,
            );
            assert!(matches!(
                stream_err(
                    &(&wire)[..cut as usize],
                    DecodeOptions {
                        max_out: DEFAULT_MAX_OUT,
                        max_window: 8_388_608,
                        reject_large_window: false
                    }
                ),
                Some(_)
            ));
            assert!(matches!(
                bounded_err(
                    &(&wire)[..cut as usize],
                    1 + tape.pick(64),
                    DecodeOptions {
                        max_out: DEFAULT_MAX_OUT,
                        max_window: 8_388_608,
                        reject_large_window: false
                    }
                ),
                Some(_)
            ));
            if !pv.is_empty() {
                assert_scratch_pfx_err(
                    "seed sc cap",
                    &wire,
                    tape.pick(pv.len() as u64),
                    &pre,
                    ErrWant::Exactly(Error::OutputTooLarge),
                    &mut dsc,
                    &mut out,
                );
            }
            let at = tape.pick(wire.len() as u64);
            let mask = (1 + tape.pick(255)) as u8;
            wire[at as usize] ^= mask;
            let flip_cap = pv.len() as u64 + 256;
            assert_scratch_no_corrupt(&wire, flip_cap, &pre, &mut dsc, &mut out);
            wire[at as usize] ^= mask;
            assert_scratch_eq(&wire, pv.len() as u64, pv, &mut dsc, &mut out)?;
            copy_into_u8(&wire, &mut mut_f);
            let flips = 1 + tape.pick(4);
            for _ in 0..flips {
                let at_277__ = (4 + tape.pick(mut_f.len() as u64 - 4)) as usize;
                mut_f[at_277__] ^= (1 + tape.pick(255)) as u8;
            }
            let mf_cap: u64 = if tape.pick(8) == 0 {
                0
            } else {
                pv.len() as u64 + 2_048
            };
            assert_scratch_no_corrupt(&mut_f, mf_cap, &pre, &mut dsc, &mut out);
            let extra_len = 1 + tape.pick(8);
            let first_raw = tape.pick(256) as u8;
            let first_bad: u8 = if first_raw == 0x28 || (first_raw >= 0x50 && first_raw <= 0x5f) {
                0xff
            } else {
                first_raw
            };
            wire.push(first_bad);
            for _ in 1..extra_len {
                wire.push(tape.pick(256) as u8);
            }
            assert_scratch_pfx_err(
                "seed tail",
                &wire,
                flip_cap,
                &pre,
                ErrWant::Any,
                &mut dsc,
                &mut out,
            );
            mal.clear();
            put(&mut mal, FRAME_MAGIC, 4);
            let bsz = tape.pick(129);
            mal.push(0);
            mal.push(0);
            put(&mut mal, (bsz << 3) | 5, 3);
            for _ in 0..bsz {
                mal.push(tape.pick(256) as u8);
            }
            let mcap: u64 = if tape.pick(8) == 0 { 0 } else { 1_024 };
            assert_scratch_no_corrupt(&mal, mcap, &pre, &mut dsc, &mut out);
            mal.clear();
            put(&mut mal, FRAME_MAGIC, 4);
            let suffix_len = 4 + tape.pick(48);
            for _ in 0..suffix_len {
                mal.push(tape.pick(256) as u8);
            }
            let rcap: u64 = if tape.pick(8) == 0 { 0 } else { 2_048 };
            assert_scratch_no_corrupt(&mal, rcap, &pre, &mut dsc, &mut out);
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn zstd_decodes_concatenated_and_skippable_frames_identically_across_streaming_chunk_sizes() {
    fn run(seed: u64) -> TestResult {
        let mut tape = Tape::fresh(seed);
        let kinds = [StreamPart::Frame, StreamPart::Skip];
        let (mut stream, mut expected, mut got, mut step_buf) = (
            Vec::<u8>::with_capacity(8_192),
            Vec::<u8>::with_capacity(8_192),
            Vec::<u8>::with_capacity(8_192),
            Vec::<u8>::with_capacity(512),
        );
        for _ in 0u64..50 {
            stream.clear();
            expected.clear();
            let mut want_frames: u64 = 0;
            let parts = 1 + tape.pick(4);
            for _ in 0..parts {
                match kinds[tape.pick(kinds.len() as u64) as usize] {
                    StreamPart::Frame => {
                        let body = make_tape_payload(&mut tape, 1_536);
                        let opts = EncodeOptions {
                            window_log: 10 + tape.pick(6),
                            checksum: tape.bool(),
                            content_size: None,
                        };
                        let f = if tape.bool() {
                            compress(&body)
                        } else {
                            stream_encode(&body, 1 + tape.pick(128), opts)?
                        };
                        stream.extend_from_slice(&f);
                        expected.extend_from_slice(&body);
                        want_frames += 1;
                    }
                    StreamPart::Skip => {
                        let body =
                            xorshift_bytes(tape.pick(65), 1 + tape.uint_span(0, 0xffff_ffff));
                        let sk = skippable_frame_tag(tape.pick(16), &body);
                        stream.extend_from_slice(&sk);
                    }
                }
            }
            let (sv, ev) = (&stream[..], &expected[..]);
            assert_dec_eq(sv, ev.len() as u64, ev)?;
            let (mut dec, mut at) = (
                Decoder::with_options(DecodeOptions {
                    max_out: ev.len() as u64,
                    max_window: 8_388_608,
                    reject_large_window: false,
                }),
                0u64,
            );
            got.clear();
            while at < sv.len() as u64 {
                if tape.pick(3) == 0 {
                    dec.push(b"", &mut got)?;
                }
                let stop = (at + 1 + tape.pick(32)).min(sv.len() as u64);
                dec.push(&sv[at as usize..stop as usize], &mut got)?;
                at = stop;
            }
            assert_eq!(dec.finish(&mut got)?, ev.len() as u64);
            assert!(&got == ev);
            let (mut bdec, mut bat) = (
                Decoder::with_options(DecodeOptions {
                    max_out: ev.len() as u64,
                    max_window: 8_388_608,
                    reject_large_window: false,
                }),
                0u64,
            );
            got.clear();
            let step_cap = 1 + tape.pick(257);
            loop {
                let chunk = if bat < sv.len() as u64 {
                    &sv[bat as usize..(bat + 1 + tape.pick(64)).min(sv.len() as u64) as usize]
                } else {
                    &sv[..0]
                };
                let (used, made) = bdec.push_bounded(chunk, step_cap, &mut step_buf)?;
                assert!(made <= step_cap);
                assert_eq!(step_buf.len() as u64, made);
                got.extend_from_slice(&step_buf);
                step_buf.truncate(0);
                bat += used;
                if bat >= sv.len() as u64 && made == 0 {
                    break;
                }
            }
            assert_eq!(bdec.frames(), want_frames);
            assert_eq!(bdec.finish(&mut got)?, ev.len() as u64);
            assert!(&got == ev);
            if !ev.is_empty() {
                expect_err(
                    "seed cat cap",
                    stream_err(
                        sv,
                        DecodeOptions {
                            max_out: ev.len() as u64 - 1,
                            max_window: 8_388_608,
                            reject_large_window: false,
                        },
                    ),
                    Error::OutputTooLarge,
                );
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn zstd_fse_and_huffman_literal_sections_round_trip_random_histograms_and_payloads() {
    fn run(seed: u64) -> TestResult {
        let mut tape = Tape::fresh(seed);
        let (mut lbuf, mut htbl) = (Vec::new(), fresh_huff());
        let (mut desc, mut src): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::<u8>::with_capacity(2_560));
        for _ in 0u64..50 {
            let distinct = 2 + tape.pick(31);
            let max_log = 5 + tape.pick(5);
            let mut hist: [u64; 64] = [0u64; 64];
            for s in 0..distinct {
                hist[s as usize] = if tape.pick(5) == 0 {
                    1
                } else {
                    1 + tape.pick(500)
                };
            }
            let mut counts: [i64; 64] = [0i64; 64];
            let (acc, clen) = fse_normalize(hist, distinct - 1, max_log, &mut counts);
            assert!(acc >= 5);
            assert!(acc <= max_log);
            assert_eq!(clen, distinct);
            assert_fse_desc_rt(counts, clen, acc, max_log, &mut desc)?;
            let mut t = fse_table_new();
            assert!(fse_table_custom(counts, clen, acc, &mut t)?);
            let mut sum: u64 = 0;
            for s in 0..clen {
                sum += t.count[s as usize] as u64;
            }
            assert_eq!(sum, (1u64 << acc));
            let alpha = 2 + tape.pick(20);
            let n = 1 + tape.pick(2_500);
            let base_sym = tape.pick(256 - alpha);
            src.clear();
            let mut hhist: [u64; 256] = [0u64; 256];
            for _ in 0..n {
                let pick = if tape.bool() {
                    tape.pick(alpha.min(3))
                } else {
                    tape.pick(alpha)
                };
                let sym = (base_sym + pick) as u8;
                src.push(sym);
                hhist[sym as u64 as usize] += 1;
            }
            let mut active: u64 = 0;
            for &h in hhist.iter() {
                if h > 0 {
                    active += 1;
                }
            }
            if active >= 2 {
                let mut lens: [u8; 256] = [0u8; 256];
                assert_huff_kraft(hhist, &mut lens, 11);
            }
            assert_lit_section_roundtrip(&src, LitExpect::Any, &mut htbl, &mut lbuf)?;
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn zstd_sequence_encoding_and_find_sequences_nodict_16_match_reference_decode_and_generic_fast_path()
 {
    fn run(seed: u64) -> TestResult {
        let mut tape = Tape::fresh(seed);
        let mut ft = fresh_fse_triple();
        let (e64, e16) = (&[], &[]);
        let (predef_rows, pl_log, po_log, pm_log) = load_predef_seq_tables()?;
        let (mut tmp, mut qout, mut pout): (Vec<u8>, Vec<u8>, Vec<u8>) =
            (Vec::new(), Vec::new(), Vec::new());
        let (mut h16, mut w16, mut hf, mut wf) = (
            vec![0; 65_536],
            vec![0; 65_536],
            vec![0; 65_536],
            vec![0; 65_536],
        );
        let (mut l16, mut lf): (Vec<u8>, Vec<u8>) = (vec![0; 2_048], vec![0; 2_048]);
        let (mut s16, mut sf) = (Vec::new(), Vec::new());
        for _ in 0u64..40 {
            let count = 1 + tape.pick(64);
            let (mut raw, mut work) = (
                Vec::with_capacity(count as usize),
                Vec::with_capacity(count as usize),
            );
            for _ in 0..count {
                let sc = SeqCode {
                    a: tape.pick(1_025) as u32,
                    b: (3 + tape.pick(1_022)) as u32,
                    c: (1 + tape.pick(65_535)) as u32,
                    pad: 0,
                };
                raw.push(sc);
                work.push(sc);
            }
            qout.clear();
            let qm = emit_sequences_quad(
                &mut qout,
                &mut work[..count as usize],
                count,
                0,
                [0u64; 3],
                [0u64; 3],
                e64,
                e16,
                e16,
                &mut ft,
                &mut tmp,
            )?;
            assert!(qm != 0);
            assert_seq_section(&qout, &raw)?;
            pout.clear();
            assert!(encode_seqs_predef(&raw, &mut pout));
            assert_seq_stream(
                &(&pout)[1..pout.len()],
                &predef_rows[..SEQ_TABLES_LEN as usize],
                pl_log,
                po_log,
                pm_log,
                &raw,
            )?;
            let seed_n = 8 + tape.pick(57);
            let (mut exp, mut lits): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
            let mut rseqs: Vec<SeqCode> = Vec::new();
            let (mut r0, mut r1, mut r2): (u64, u64, u64) = (1, 4, 8);
            let scnt = 1 + tape.pick(24);
            for i in 0..scnt {
                let ll: u64 = if i == 0 {
                    seed_n
                } else if tape.pick(4) == 0 {
                    0
                } else {
                    1 + tape.pick(24)
                };
                let ml = 3 + tape.pick(46);
                for _ in 0..ll {
                    let b = tape.pick(256) as u8;
                    lits.push(b);
                    exp.push(b);
                }
                let ov: u64 = if tape.pick(3) == 0 {
                    let code = 1 + tape.pick(3);
                    if ll == 0 && code == 3 && r0 <= 1 {
                        4 + tape.pick(exp.len() as u64)
                    } else {
                        code
                    }
                } else {
                    4 + tape.pick(exp.len() as u64)
                };
                let dist = step_repeat_offset(ov, ll, &mut r0, &mut r1, &mut r2);
                push_repeat_bytes(&mut exp, dist, ml);
                rseqs.push(SeqCode {
                    a: ll as u32,
                    b: ml as u32,
                    c: ov as u32,
                    pad: 0,
                });
            }
            pout.clear();
            assert!(encode_seqs_predef(&rseqs, &mut pout));
            let frame = make_seq_frame(&lits, scnt, &pout, exp.len() as u64, FrameSeg::Stream128k);
            assert_dec_eq(&frame, exp.len() as u64, &exp)?;
            let plain = make_tape_payload(&mut tape, 2_048);
            let win = tape.pick(4_097);
            let orig = tape.pick(4_097);
            assert_nodict_16_matches_fast(
                &plain,
                0,
                win,
                orig,
                1 + tape.pick(16),
                1 + tape.pick(32),
                1 + tape.pick(64),
                HeadsPhase::Dirty,
                &mut h16,
                &mut w16,
                &mut l16,
                &mut s16,
                &mut hf,
                &mut wf,
                &mut lf,
                &mut sf,
            );
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}
