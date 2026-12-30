//! `pkg/gzip/gzip_tests.blood`.
use super::*;

pub(crate) const EMPTY_GZ: [u8; 20] =
    *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00";

pub(crate) const HELLO_GZ: [u8; 32] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\xcb\x48\xcd\xc9\xc9\x57\x28\xcf\x2f\xca\x49\xe1\x02\x00\x2d\x3b\x08\xaf\x0c\x00\x00\x00";

pub(crate) const STORED_GZ: [u8; 379] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\x01\x64\x01\x9b\xfe\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e\x0f\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\x1d\x1e\x1f\x20\x21\x22\x23\x24\x25\x26\x27\x28\x29\x2a\x2b\x2c\x2d\x2e\x2f\x30\x31\x32\x33\x34\x35\x36\x37\x38\x39\x3a\x3b\x3c\x3d\x3e\x3f\x40\x41\x42\x43\x44\x45\x46\x47\x48\x49\x4a\x4b\x4c\x4d\x4e\x4f\x50\x51\x52\x53\x54\x55\x56\x57\x58\x59\x5a\x5b\x5c\x5d\x5e\x5f\x60\x61\x62\x63\x64\x65\x66\x67\x68\x69\x6a\x6b\x6c\x6d\x6e\x6f\x70\x71\x72\x73\x74\x75\x76\x77\x78\x79\x7a\x7b\x7c\x7d\x7e\x7f\x80\x81\x82\x83\x84\x85\x86\x87\x88\x89\x8a\x8b\x8c\x8d\x8e\x8f\x90\x91\x92\x93\x94\x95\x96\x97\x98\x99\x9a\x9b\x9c\x9d\x9e\x9f\xa0\xa1\xa2\xa3\xa4\xa5\xa6\xa7\xa8\xa9\xaa\xab\xac\xad\xae\xaf\xb0\xb1\xb2\xb3\xb4\xb5\xb6\xb7\xb8\xb9\xba\xbb\xbc\xbd\xbe\xbf\xc0\xc1\xc2\xc3\xc4\xc5\xc6\xc7\xc8\xc9\xca\xcb\xcc\xcd\xce\xcf\xd0\xd1\xd2\xd3\xd4\xd5\xd6\xd7\xd8\xd9\xda\xdb\xdc\xdd\xde\xdf\xe0\xe1\xe2\xe3\xe4\xe5\xe6\xe7\xe8\xe9\xea\xeb\xec\xed\xee\xef\xf0\xf1\xf2\xf3\xf4\xf5\xf6\xf7\xf8\xf9\xfa\xfb\xfc\xfd\xfe\xff\x73\x74\x6f\x72\x65\x64\x20\x62\x6c\x6f\x63\x6b\x20\x70\x61\x79\x6c\x6f\x61\x64\x73\x74\x6f\x72\x65\x64\x20\x62\x6c\x6f\x63\x6b\x20\x70\x61\x79\x6c\x6f\x61\x64\x73\x74\x6f\x72\x65\x64\x20\x62\x6c\x6f\x63\x6b\x20\x70\x61\x79\x6c\x6f\x61\x64\x73\x74\x6f\x72\x65\x64\x20\x62\x6c\x6f\x63\x6b\x20\x70\x61\x79\x6c\x6f\x61\x64\x73\x74\x6f\x72\x65\x64\x20\x62\x6c\x6f\x63\x6b\x20\x70\x61\x79\x6c\x6f\x61\x64\x53\x7d\xe8\xeb\x64\x01\x00\x00";

pub(crate) const FIXED_GZ: [u8; 25] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\x4b\x4c\x4a\x4e\x44\x45\x00\x04\xc0\x26\xdc\x12\x00\x00\x00";

pub(crate) const DYNAMIC_GZ: [u8; 103] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\xed\xca\xc9\x01\x82\x40\x10\x00\xb0\xbf\x55\x4c\x6b\x22\x87\x8a\x32\xb0\xec\x7a\x55\xaf\x7d\x98\x77\x52\xcf\x43\x6c\xed\x72\x9a\xa3\x2b\xf9\x5c\x62\xcc\x57\x5c\xdb\x7d\xdd\x23\x1f\x43\x89\xfa\xe3\xdb\xf1\xf3\x8e\x3e\xa7\x43\x75\x5d\xd7\x75\x5d\xd7\x75\x5d\xd7\x75\x5d\xd7\x75\x5d\xd7\x75\x5d\xd7\x75\x5d\xd7\x75\x5d\xd7\x75\xff\xee\x7e\x01\xde\x75\x7b\xf5\x60\x22\x00\x00";

pub(crate) const FLAGS_GZ: [u8; 69] = *b"\x1f\x8b\x08\x1e\x00\x00\x00\x00\x00\x03\x04\x00\x01\x02\x03\x04\x66\x6c\x61\x67\x2e\x74\x78\x74\x00\x62\x75\x69\x6c\x74\x20\x62\x79\x20\x68\x61\x6e\x64\x00\xe9\xdd\x4b\xcb\x49\x4c\x57\x28\x49\x2d\x2e\x51\x28\x48\xac\xcc\xc9\x4f\x4c\xe1\x02\x00\x32\x25\x66\x01\x12\x00\x00\x00";

pub(crate) const MULTI_GZ: [u8; 53] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\x4b\xcb\x2c\x2a\x2e\xe1\x02\x00\x2a\xb3\x4a\xc7\x06\x00\x00\x00\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\x2b\x4e\x4d\xce\xcf\x4b\xe1\x02\x00\x7e\xc0\x0f\x06\x07\x00\x00\x00";

pub(crate) const RLE_GZ: [u8; 1052] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\xed\xc1\x31\x01\x00\x00\x00\xc2\xa0\xac\xeb\x5f\xc2\x10\xbe\x40\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x7c\x06\x72\x56\xcd\xd7\x00\x00\x10\x00";

pub(crate) const BAD_MAGIC_GZ: [u8; 21] =
    *b"\x1f\x00\x08\x00\x00\x00\x00\x00\x00\x03\xab\x00\x00\x83\x16\xdc\x8c\x01\x00\x00\x00";

pub(crate) const RESERVED_GZ: [u8; 21] =
    *b"\x1f\x8b\x08\x20\x00\x00\x00\x00\x00\x03\xab\x00\x00\x83\x16\xdc\x8c\x01\x00\x00\x00";

pub(crate) const BAD_CRC_GZ: [u8; 32] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\xcb\x48\xcd\xc9\xc9\x57\x28\xcf\x2f\xca\x49\xe1\x02\x00\x2d\x3b\x08\x50\x0c\x00\x00\x00";

pub(crate) const TRUNC_GZ: [u8; 28] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\xcb\x48\xcd\xc9\xc9\x57\x28\xcf\x2f\xca\x49\xe1\x02\x00\x2d\x3b\x08\xaf";

pub(crate) const BAD_HCRC_GZ: [u8; 27] = *b"\x1f\x8b\x08\x02\x00\x00\x00\x00\x00\x03\x58\x77\xcb\x48\x2e\x4a\xe6\x02\x00\x38\xfe\x83\xbf\x05\x00\x00\x00";

/// Appends `n` bits of `value` (LSB first) to an in-progress byte, flushing whole bytes to
/// `out`. Returns the partial byte and its bit count so one stream is written across calls.
pub(crate) fn bits_put(out: &mut Vec<u8>, acc0: u64, nb0: u64, value: u64, n: u64) -> (u64, u64) {
    let mut acc: u64 = acc0;
    let mut nb: u64 = nb0;
    for k in 0..n {
        acc |= ((value >> k) & 1) << nb;
        nb += 1;
        if nb == 8 {
            out.push(acc as u8);
            acc = 0;
            nb = 0;
        }
    }
    (acc, nb)
}

/// Finishes the in-progress byte when the bit stream did not end on a byte boundary.
pub(crate) fn bits_flush(out: &mut Vec<u8>, acc: u64, nb: u64) {
    if nb > 0 {
        out.push(acc as u8);
    }
}

/// A gzip member whose whole body is one final fixed-Huffman block of `count` copies of `ch`.
/// Each copy costs its 8-bit code, so the compressed size is about the decoded size: a stream that
/// spans many 64 KiB reads while a small step consumes only a sliver of each read, which is exactly
/// the shape a streaming reader must keep staged input bounded against.
pub(crate) fn literal_gz(count: u64, ch: u8) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let head: [u8; 10] = [0x1f, 0x8b, 0x08, 0, 0, 0, 0, 0, 0, 0x03];
    out.extend_from_slice(&head);
    let mut acc: u64 = 0;
    let mut nb: u64 = 0;
    // BFINAL = 1, BTYPE = 01 (fixed Huffman) as three LSB-first bits.
    let pair = bits_put(&mut out, acc, nb, 1 | (1u64 << 1), 3);
    acc = pair.0;
    nb = pair.1;
    let code: u32 = 0x30 + ch as u32;
    let reversed: u64 = crate::deflate::reverse_bits(code, 8) as u64;
    let mut payload: Vec<u8> = Vec::new();
    for _i in 0..count {
        payload.push(ch);
    }
    let crc: u32 = rt::hash::crc32(&payload);
    for _i in 0..count {
        let next = bits_put(&mut out, acc, nb, reversed, 8);
        acc = next.0;
        nb = next.1;
    }
    // End of block is symbol 256: the seven-bit fixed code 0000000.
    let end = bits_put(&mut out, acc, nb, 0, 7);
    acc = end.0;
    nb = end.1;
    bits_flush(&mut out, acc, nb);
    let tail: [u8; 8] = [
        crc as u8,
        (crc >> 8) as u8,
        (crc >> 16) as u8,
        (crc >> 24) as u8,
        (count & 0xff) as u8,
        ((count >> 8) & 0xff) as u8,
        ((count >> 16) & 0xff) as u8,
        ((count >> 24) & 0xff) as u8,
    ];
    out.extend_from_slice(&tail);
    out
}

/// Decodes and compares against an ASCII payload.
pub(crate) fn expect_str(encoded: &[u8], expected: &str, max_out: u64) -> Result<(), Error> {
    let decoded = decompress(encoded, max_out)?;
    assert_eq!(decoded.len() as u64, expected.len() as u64);
    for i in 0..decoded.len() as u64 {
        assert_eq!(decoded[i as usize], expected.as_bytes()[i as usize]);
    }
    Ok(())
}

/// Decodes and compares against one repeated byte for count bytes.
pub(crate) fn expect_repeat(
    encoded: &[u8],
    byte: u8,
    count: u64,
    max_out: u64,
) -> Result<(), Error> {
    let decoded = decompress(encoded, max_out)?;
    assert_eq!(decoded.len() as u64, count);
    for i in 0..decoded.len() as u64 {
        assert_eq!(decoded[i as usize], byte);
    }
    Ok(())
}

#[test]
fn gzip_decodes_empty_fixed_stored_and_dynamic_members() {
    rt::testing::check(|| {
        assert_eq!(decompress(&EMPTY_GZ, DEFAULT_MAX_OUT)?.len() as u64, 0);
        expect_str(&FIXED_GZ, "abcabcabcabcabcabc", DEFAULT_MAX_OUT)?;
        expect_str(&HELLO_GZ, "hello world\n", DEFAULT_MAX_OUT)?;
        let mut expected: Vec<u8> = Vec::new();
        for i in 0u64..256 {
            expected.push(i as u8);
        }
        let tail: Str = Str::lit("stored block payload");
        for _k in 0u64..5 {
            for i in 0..tail.len() as u64 {
                expected.push(tail.as_bytes()[i as usize]);
            }
        }
        let decoded = decompress(&STORED_GZ, DEFAULT_MAX_OUT)?;
        assert_eq!(decoded.len() as u64, expected.len() as u64);
        for i in 0..decoded.len() as u64 {
            assert_eq!(decoded[i as usize], expected[i as usize]);
        }
        let line: Str = Str::lit("the quick brown fox jumps over the lazy dog\n");
        let mut dynamic: Vec<u8> = Vec::new();
        for _k in 0u64..200 {
            for i in 0..line.len() as u64 {
                dynamic.push(line.as_bytes()[i as usize]);
            }
        }
        let got = decompress(&DYNAMIC_GZ, DEFAULT_MAX_OUT)?;
        assert_eq!(got.len() as u64, 8800);
        assert_eq!(got.len() as u64, dynamic.len() as u64);
        for i in 0..got.len() as u64 {
            assert_eq!(got[i as usize], dynamic[i as usize]);
        }
        Ok(())
    });
}

pub(crate) fn body_outcome(body: &[u8], max_out: u64) -> Result<Vec<u8>, crate::deflate::Error> {
    match 'try_13: {
        Ok(Ok(match crate::deflate::inflate_raw(body, max_out) {
            Ok(v) => v,
            Err(e) => break 'try_13 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(err) => Err(err),
    }
}

#[test]
fn gzip_member_bodies_are_raw_deflate_streams_the_shared_inflater_decodes() {
    rt::testing::check(|| {
        // A gzip member minus its 10-byte header and 8-byte trailer is exactly a raw deflate stream,
        // and `decompress` decodes it with the same `deflate` engine, so the vectors here
        // hold that engine to the answers they prove for gzip.
        let hello = &HELLO_GZ[10..HELLO_GZ.len() - 8];
        let got = crate::deflate::inflate_raw(hello, DEFAULT_MAX_OUT)?;
        assert_eq!(got.len() as u64, 12);
        assert_eq!(&*rt::text::from_utf8_lossy(&got), "hello world\n");
        let empty = &EMPTY_GZ[10..EMPTY_GZ.len() - 8];
        assert_eq!(
            crate::deflate::inflate_raw(empty, DEFAULT_MAX_OUT)?.len() as u64,
            0
        );
        let fixed = &FIXED_GZ[10..FIXED_GZ.len() - 8];
        assert_eq!(
            crate::deflate::inflate_raw(fixed, DEFAULT_MAX_OUT)?.len() as u64,
            18
        );
        let dynamic = &DYNAMIC_GZ[10..DYNAMIC_GZ.len() - 8];
        assert_eq!(
            crate::deflate::inflate_raw(dynamic, DEFAULT_MAX_OUT)?.len() as u64,
            8800
        );
        let rle = &RLE_GZ[10..RLE_GZ.len() - 8];
        assert_eq!(
            crate::deflate::inflate_raw(rle, u64::MAX)?.len() as u64,
            1_048_576
        );
        // No trailer names this stream's size, so `max_out` is the only bound there is.
        assert!(matches!(
            body_outcome(rle, 1_000),
            Err(crate::deflate::Error::OutputTooLarge)
        ));
        assert!(matches!(
            body_outcome(&hello[..4], DEFAULT_MAX_OUT),
            Err(crate::deflate::Error::Truncated)
        ));
        assert!(matches!(
            body_outcome(&hello[..0], DEFAULT_MAX_OUT),
            Err(crate::deflate::Error::Truncated)
        ));
        Ok(())
    });
}

#[test]
fn gzip_max_out_zero_is_a_hard_zero_byte_cap_in_the_one_shot_and_streaming_decoders() {
    rt::testing::check(|| {
        // 0 is a real bound, not a sentinel: an uncapped caller passes std.u64.MAX. A stream that
        // decodes to nothing is fine under it; one that emits even a single byte must be refused.
        assert_eq!(decompress(&EMPTY_GZ, 0)?.len() as u64, 0);
        assert!(
            (match 'try_14: {
                match decompress(&HELLO_GZ, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_15: {
                match decompress(&RLE_GZ, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_16: {
                match decompress(&STORED_GZ, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(matches!(
            body_outcome(&EMPTY_GZ[10..EMPTY_GZ.len() - 8], 0),
            Ok(_)
        ));
        assert!(matches!(
            body_outcome(&HELLO_GZ[10..HELLO_GZ.len() - 8], 0),
            Err(crate::deflate::Error::OutputTooLarge)
        ));
        let mut empty_dec = Decoder::with_options(Options { max_out: 0 });
        let mut none: Vec<u8> = Vec::new();
        let _ = empty_dec.push_bounded(&EMPTY_GZ, 0, &mut none)?;
        assert_eq!(empty_dec.finish(&mut none)?, 0);
        let mut capped = Decoder::with_options(Options { max_out: 0 });
        let mut out: Vec<u8> = Vec::new();
        let refused: bool = match 'try_17: {
            let _ = match capped.push_bounded(&HELLO_GZ, 0, &mut out) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            let _ = match capped.finish(&mut out) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Error::OutputTooLarge) => true,
            Err(e) => return Err(e.into()),
        };
        assert!(refused);
        assert_eq!(out.len() as u64, 0);
        let mut open = Decoder::with_options(Options { max_out: u64::MAX });
        let mut all: Vec<u8> = Vec::new();
        let _ = open.push_bounded(&RLE_GZ, 0, &mut all)?;
        assert_eq!(open.finish(&mut all)?, 1_048_576);
        Ok(())
    });
}

#[test]
fn gzip_refuses_a_corrupt_body_a_cut_trailer_and_a_bad_isize_at_every_member() {
    rt::testing::check(|| {
        let mut both: Vec<u8> = Vec::new();
        both.extend_from_slice(&HELLO_GZ);
        both.extend_from_slice(&DYNAMIC_GZ);
        assert_eq!(decompress(&both, 8_812)?.len() as u64, 8_812);
        assert!(
            (match 'try_18: {
                match decompress(&both, 8_811) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        // Every cut inside the second member is refused; none returns the first member alone.
        for cut in (HELLO_GZ.len() as u64 + 1)..both.len() as u64 {
            assert!(
                (match 'try_20: {
                    match decompress(&(&both)[..cut as usize], DEFAULT_MAX_OUT) {
                        Ok(v) => v,
                        Err(e) => break 'try_20 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(Error::Truncated) => true,
                    Err(Error::Corrupt) => true,
                    Err(e) => return Err(e.into()),
                })
            );
        }
        // A reserved block type inside the body is the member's Corrupt.
        let mut reserved: Vec<u8> = Vec::new();
        reserved.extend_from_slice(&HELLO_GZ);
        reserved[10] = 0x07;
        assert!(
            (match 'try_21: {
                match decompress(&reserved, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Corrupt) => true,
                Err(e) => return Err(e.into()),
            })
        );
        // ISIZE is checked per member, not just for the stream.
        let mut wrong_size: Vec<u8> = Vec::new();
        wrong_size.extend_from_slice(&HELLO_GZ);
        wrong_size[HELLO_GZ.len() - 4] = 13;
        wrong_size.extend_from_slice(&FIXED_GZ);
        assert!(
            (match 'try_22: {
                match decompress(&wrong_size, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::ChecksumMismatch) => true,
                Err(e) => return Err(e.into()),
            })
        );
        // A round trip through the shared encoder and decoder survives a large dynamic payload.
        let mut big: Vec<u8> = Vec::new();
        for i in 0..300_000u64 {
            big.push(((i * i) >> 7) as u8);
        }
        let packed = compress(&big);
        assert!(&decompress(&packed, big.len() as u64)? == &big);
        assert!(
            (match 'try_24: {
                match decompress(&packed, big.len() as u64 - 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_24 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        Ok(())
    });
}

#[test]
fn gzip_parses_fextra_fname_fcomment_and_fhcrc_headers() {
    rt::testing::check(|| {
        expect_str(&FLAGS_GZ, "flag test payload\n", DEFAULT_MAX_OUT)?;
        assert_eq!(decompress(&FLAGS_GZ, 18)?.len() as u64, 18);
        Ok(())
    });
}

#[test]
fn gzip_decodes_concatenated_members_as_one_stream() {
    rt::testing::check(|| {
        expect_str(&MULTI_GZ, "first\nsecond\n", DEFAULT_MAX_OUT)?;
        let mut dec = Decoder::new();
        let mut out: Vec<u8> = Vec::new();
        let pair = dec.push_bounded(&MULTI_GZ, 0, &mut out)?;
        assert_eq!(pair.0, MULTI_GZ.len() as u64);
        assert_eq!(dec.finish(&mut out)?, 13);
        assert_eq!(dec.members(), 2);
        assert_eq!(out.len() as u64, 13);
        Ok(())
    });
}

#[test]
fn gzip_expands_a_one_mib_rle_member_whose_body_is_tiny() {
    rt::testing::check(|| {
        assert!(RLE_GZ.len() < 2048);
        expect_repeat(&RLE_GZ, b'a', 1_048_576, DEFAULT_MAX_OUT)?;
        expect_repeat(&RLE_GZ, b'a', 1_048_576, u64::MAX)?;
        expect_repeat(&RLE_GZ, b'a', 1_048_576, 1_048_576)?;
        Ok(())
    });
}

#[test]
fn gzip_refuses_a_bad_magic_reserved_flags_corrupt_checksums_and_truncation() {
    rt::testing::check(|| {
        assert!(
            (match 'try_25: {
                match decompress(&BAD_MAGIC_GZ, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::BadMagic) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_26: {
                match decompress(&RESERVED_GZ, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_26 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Corrupt) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_27: {
                match decompress(&BAD_CRC_GZ, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_27 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::ChecksumMismatch) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_28: {
                match decompress(&BAD_HCRC_GZ, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::ChecksumMismatch) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_29: {
                match decompress(&TRUNC_GZ, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_29 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Truncated) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_30: {
                match decompress(&EMPTY_GZ[..0], DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_30 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Truncated) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_31: {
                match decompress(&EMPTY_GZ[..1], DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Truncated) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_32: {
                match decompress(&DYNAMIC_GZ[..60], DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Truncated) => true,
                Err(e) => return Err(e.into()),
            })
        );
        Ok(())
    });
}

#[test]
fn gzip_refuses_a_zip_bomb_past_max_out() {
    rt::testing::check(|| {
        assert!(
            (match 'try_33: {
                match decompress(&RLE_GZ, 1_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_33 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_34: {
                match decompress(&RLE_GZ, 1_048_575) {
                    Ok(v) => v,
                    Err(e) => break 'try_34 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        Ok(())
    });
}

#[test]
fn gzip_tolerates_zero_padding_after_a_complete_member_like_gzip_and_rg_z() {
    rt::testing::check(|| {
        // A tar-padded `.gz` ends its member and then keeps zero bytes. RFC 1952 does not name that
        // padding, but `gzip -t` and `rg -z` accept it silently, so the decoder must too.
        let mut padded: Vec<u8> = Vec::new();
        padded.extend_from_slice(&HELLO_GZ);
        padded.push(0);
        padded.push(0);
        padded.push(0);
        expect_str(&padded, "hello world\n", DEFAULT_MAX_OUT)?;
        // Streaming, one byte per push, ends on the same clean member count.
        let mut dec = Decoder::new();
        let mut out: Vec<u8> = Vec::new();
        let view = &padded[..];
        for i in 0..view.len() as u64 {
            let (_, made) = dec.push_bounded(&view[i as usize..(i + 1) as usize], 3, &mut out)?;
            assert!(made <= 3);
        }
        loop {
            let (_, made) = dec.push_bounded(&view[..0], 3, &mut out)?;
            if made == 0 {
                break;
            }
        }
        assert_eq!(dec.finish(&mut out)?, 12);
        assert_eq!(dec.members(), 1);
        assert!(dec.is_finished());
        // Padding only counts after a member: a stream that opens with zeros is still not gzip.
        let leading: Vec<u8> = vec![0, 0, 0];
        let mut lead: Vec<u8> = Vec::new();
        lead.extend_from_slice(&leading);
        lead.extend_from_slice(&HELLO_GZ);
        assert!(
            (match 'try_37: {
                match decompress(&lead, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_37 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::BadMagic) => true,
                Err(e) => return Err(e.into()),
            })
        );
        // A second real member still follows padding, so concatenation keeps working.
        let mut joined: Vec<u8> = Vec::new();
        joined.extend_from_slice(&HELLO_GZ);
        joined.push(0);
        joined.extend_from_slice(&HELLO_GZ);
        assert_eq!(decompress(&joined, DEFAULT_MAX_OUT)?.len() as u64, 24);
        Ok(())
    });
}

#[test]
fn gzip_streaming_decoder_accepts_single_byte_chunks_and_tiny_steps() {
    rt::testing::check(|| {
        let mut dec = Decoder::new();
        let mut out: Vec<u8> = Vec::new();
        let mut at: u64 = 0;
        while at < DYNAMIC_GZ.len() as u64 {
            let (used, made) =
                dec.push_bounded(&DYNAMIC_GZ[at as usize..(at + 1) as usize], 7, &mut out)?;
            at += used;
            assert!(made <= 7);
        }
        loop {
            let (_, made) = dec.push_bounded(&DYNAMIC_GZ[..0], 7, &mut out)?;
            if made == 0 {
                break;
            }
        }
        let total = dec.finish(&mut out)?;
        assert_eq!(total, 8_800);
        assert_eq!(out.len() as u64, 8_800);
        assert_eq!(dec.members(), 1);
        Ok(())
    });
}

#[test]
fn gzip_streaming_decoder_splits_a_multi_member_stream_at_every_chunk_size() {
    rt::testing::check(|| {
        for width in 1u64..=17 {
            let mut dec = Decoder::new();
            let mut out: Vec<u8> = Vec::new();
            let mut at: u64 = 0;
            while at < MULTI_GZ.len() as u64 {
                let end: u64 = if at + width < MULTI_GZ.len() as u64 {
                    at + width
                } else {
                    MULTI_GZ.len() as u64
                };
                let (used, made) =
                    dec.push_bounded(&MULTI_GZ[at as usize..end as usize], 5, &mut out)?;
                at += used;
                assert!(made <= 5);
            }
            loop {
                let (_, made) = dec.push_bounded(&MULTI_GZ[..0], 5, &mut out)?;
                if made == 0 {
                    break;
                }
            }
            let total = dec.finish(&mut out)?;
            assert_eq!(total, 13);
            assert_eq!(out.len() as u64, 13);
            assert_eq!(out[0], b'f');
            assert_eq!(out[12], b'\n');
            assert_eq!(dec.members(), 2);
        }
        Ok(())
    });
}

#[test]
fn gzip_streaming_flushes_fixed_huffman_sync_flush_chunks_immediately() {
    rt::testing::check(|| {
        let z1: [u8; 27] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x13\x4a\x49\x2c\x49\xb4\x52\xc8\xcf\x4b\xe5\xe2\x02\x00\x00\x00\xff\xff";
        let z2: [u8; 14] = *b"\x4a\x01\x33\x4b\xca\xf3\xb9\xb8\x00\x00\x00\x00\xff\xff";
        let zf: [u8; 10] = *b"\x03\x00\xa2\x0d\x4a\x3f\x16\x00\x00\x00";
        let mut dec = Decoder::new();
        let mut out: Vec<u8> = Vec::new();
        let (u1, m1) = dec.push_bounded(&z1, 0, &mut out)?;
        assert_eq!(u1, z1.len() as u64);
        assert_eq!(m1, 11);
        assert_eq!(dec.staged_input(), 0);
        assert!(&out == b"data: one\n\n");
        let (_, m2) = dec.push_bounded(&z2, 0, &mut out)?;
        assert_eq!(m2, 11);
        assert_eq!(dec.staged_input(), 0);
        assert!(&out == b"data: one\n\ndata: two\n\n");
        let (_, mf) = dec.push_bounded(&zf, 0, &mut out)?;
        assert_eq!(mf, 0);
        assert_eq!(dec.finish(&mut out)?, 22);
        assert!(dec.is_finished());
        assert_eq!(dec.members(), 1);
        let mut one = Decoder::new();
        let mut one_out: Vec<u8> = Vec::new();
        for i in 0..z1.len() as u64 {
            let _ = one.push_bounded(&z1[i as usize..(i + 1) as usize], 0, &mut one_out)?;
        }
        assert!(&one_out == b"data: one\n\n");
        assert_eq!(one.staged_input(), 0);
        for i in 0..z2.len() as u64 {
            let _ = one.push_bounded(&z2[i as usize..(i + 1) as usize], 0, &mut one_out)?;
        }
        assert!(&one_out == b"data: one\n\ndata: two\n\n");
        assert_eq!(one.staged_input(), 0);
        for i in 0..zf.len() as u64 {
            let _ = one.push_bounded(&zf[i as usize..(i + 1) as usize], 0, &mut one_out)?;
        }
        assert_eq!(one.finish(&mut one_out)?, 22);
        assert!(one.is_finished());
        assert_eq!(one.members(), 1);
        Ok(())
    });
}

#[test]
fn gzip_streaming_flushes_dynamic_huffman_sync_flush_chunks_immediately() {
    rt::testing::check(|| {
        let chunk1: [u8; 28] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\x04\xc0\x81\x08\x00\x00\x00\x00\x20\xd6\xfd\x25\x0e\x02\x00\x00\xff\xff";
        let chunk2: [u8; 10] = *b"\x03\x00\x45\xe5\x98\xad\x04\x00\x00\x00";
        let mut dec = Decoder::new();
        let mut out: Vec<u8> = Vec::new();
        let (used, made) = dec.push_bounded(&chunk1, 0, &mut out)?;
        assert_eq!(used, chunk1.len() as u64);
        assert_eq!(made, 4);
        assert_eq!(dec.staged_input(), 0);
        assert!(&out == b"aaaa");
        let (_, made2) = dec.push_bounded(&chunk2, 0, &mut out)?;
        assert_eq!(made2, 0);
        assert_eq!(dec.finish(&mut out)?, 4);
        assert!(dec.is_finished());
        let mut byte_dec = Decoder::new();
        let mut byte_out: Vec<u8> = Vec::new();
        for i in 0..chunk1.len() as u64 {
            let _ =
                byte_dec.push_bounded(&chunk1[i as usize..(i + 1) as usize], 0, &mut byte_out)?;
        }
        assert!(&byte_out == b"aaaa");
        assert_eq!(byte_dec.staged_input(), 0);
        for i in 0..chunk2.len() as u64 {
            let _ =
                byte_dec.push_bounded(&chunk2[i as usize..(i + 1) as usize], 0, &mut byte_out)?;
        }
        assert_eq!(byte_dec.finish(&mut byte_out)?, 4);
        assert!(byte_dec.is_finished());
        for cut in 1..chunk1.len() as u64 {
            let mut split_dec = Decoder::new();
            let mut split_out: Vec<u8> = Vec::new();
            let _ = split_dec.push_bounded(&chunk1[..cut as usize], 0, &mut split_out)?;
            let _ =
                split_dec.push_bounded(&chunk1[cut as usize..chunk1.len()], 0, &mut split_out)?;
            assert!(&split_out == b"aaaa");
            let _ = split_dec.push_bounded(&chunk2, 0, &mut split_out)?;
            assert_eq!(split_dec.finish(&mut split_out)?, 4);
            assert!(split_dec.is_finished());
        }
        let mut cut_dec = Decoder::new();
        let mut cut_out: Vec<u8> = Vec::new();
        let _ = cut_dec.push_bounded(&chunk1[..18], 0, &mut cut_out)?;
        assert_eq!(
            finish_bounded_err_code(&mut cut_dec, 0, &mut cut_out),
            gzip_err_code(Error::Truncated)
        );
        let reserved: [u8; 11] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\x07";
        let mut bad_dec = Decoder::new();
        let mut bad_out: Vec<u8> = Vec::new();
        assert_eq!(
            push_err_code(&mut bad_dec, &reserved, 0, &mut bad_out),
            gzip_err_code(Error::Corrupt)
        );
        assert_eq!(bad_out.len() as u64, 0);
        let unaligned: [u8; 32] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\x02\x08\x20\x00\x01\x70\x20\x02\x00\x00\x00\x00\x88\x75\x7f\x89\x83\x00\x00\x00\xff\xff";
        let mut unaligned_dec = Decoder::new();
        let mut unaligned_out: Vec<u8> = Vec::new();
        for i in 0..unaligned.len() as u64 {
            let _ = unaligned_dec.push_bounded(
                &unaligned[i as usize..(i + 1) as usize],
                0,
                &mut unaligned_out,
            )?;
        }
        assert!(&unaligned_out == b"aaaa");
        assert_eq!(unaligned_dec.staged_input(), 0);
        let (_, unaligned_end) = unaligned_dec.push_bounded(&chunk2, 0, &mut unaligned_out)?;
        assert_eq!(unaligned_end, 0);
        assert_eq!(unaligned_dec.finish(&mut unaligned_out)?, 4);
        assert!(unaligned_dec.is_finished());
        let mut unaligned_cut = Decoder::new();
        let mut unaligned_cut_out: Vec<u8> = Vec::new();
        let _ = unaligned_cut.push_bounded(&unaligned[..14], 0, &mut unaligned_cut_out)?;
        assert_eq!(
            finish_bounded_err_code(&mut unaligned_cut, 0, &mut unaligned_cut_out),
            gzip_err_code(Error::Truncated)
        );
        Ok(())
    });
}

#[test]
fn gzip_streams_a_real_file_descriptor_into_bounded_chunks() {
    rt::testing::check(|| {
        let _layer_52 = rt::sys::SystemFs::provide();
        let _layer_53 = rt::sys::SystemEnv::provide();

        let dir = rt::TempDir::with_prefix("gzip")?;
        let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
        let dir = &mut *dir_scope;
        let base: Str = rt::TempDir::path(dir);
        let path: Str = rt::path::join(&base, "rle.gz");
        let mut encoded: Vec<u8> = Vec::new();
        encoded.extend_from_slice(&RLE_GZ);
        rt::sys::fs::write(&path.clone(), &encoded)?;
        let fd = rt::os::open(&path, 0, 0)?;
        let end_50__ = 'defer_50: {
            let borrowed = fd;
            let mut reader = Reader::open(borrowed);
            let mut out: Vec<u8> = Vec::new();
            let mut total: u64 = 0;
            loop {
                out.clear();
                match match reader.next(&mut out, READ_CHUNK) {
                    Ok(v) => v,
                    Err(e) => break 'defer_50 Err(e.into()),
                } {
                    Some(n) => {
                        assert!(n > 0 && n <= READ_CHUNK);
                        total += n;
                    }
                    None => break,
                }
            }
            assert_eq!(total, 1_048_576);
            assert_eq!(reader.bytes_out(), 1_048_576);
            assert!(total > 0);
            Ok(())
        };
        rt::os::close_quiet(fd);
        end_50__
    });
}

#[test]
fn gzip_decompress_fd_streams_a_descriptor_and_honors_its_cap() {
    rt::testing::check(|| {
        let _layer_57 = rt::sys::SystemFs::provide();
        let _layer_58 = rt::sys::SystemEnv::provide();

        let dir = rt::TempDir::with_prefix("gzip-fd")?;
        let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
        let dir = &mut *dir_scope;
        let base: Str = rt::TempDir::path(dir);
        let path: Str = rt::path::join(&base, "hello.gz");
        let mut encoded: Vec<u8> = Vec::new();
        encoded.extend_from_slice(&HELLO_GZ);
        rt::sys::fs::write(&path.clone(), &encoded)?;
        let fd = rt::os::open(&path, 0, 0)?;
        let end_54__ = 'defer_54: {
            let borrowed = fd;
            let total = match decompress_fd(borrowed, u64::MAX, |_chunk| true) {
                Ok(v) => v,
                Err(e) => break 'defer_54 Err(e.into()),
            };
            assert_eq!(total, 12);
            let fd2 = match rt::os::open(&path.clone(), 0, 0) {
                Ok(v) => v,
                Err(e) => break 'defer_54 Err(e.into()),
            };
            let end_55__ = {
                let capped = fd2;
                let cap_code: u64 = match 'try_56: {
                    let _ = match decompress_fd(capped, 8, |_chunk| true) {
                        Ok(v) => v,
                        Err(e) => break 'try_56 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(rt::OneOf2::B(Error::BadMagic)) => 1,
                    Err(rt::OneOf2::B(Error::Corrupt)) => 2,
                    Err(rt::OneOf2::B(Error::Truncated)) => 3,
                    Err(rt::OneOf2::B(Error::ChecksumMismatch)) => 4,
                    Err(rt::OneOf2::B(Error::OutputTooLarge)) => 5,
                    Err(rt::OneOf2::A(Errno { .. })) => 9,
                };
                assert!(total > 0);
                assert_eq!(cap_code, 5);
                Ok(())
            };
            rt::os::close_quiet(fd2);
            end_55__
        };
        rt::os::close_quiet(fd);
        end_54__
    });
}

#[test]
fn gzip_reader_yields_every_byte_of_a_small_multi_member_stream_under_a_tiny_step_cap() {
    rt::testing::check(|| {
        let _layer_62 = rt::sys::SystemFs::provide();
        let _layer_63 = rt::sys::SystemEnv::provide();

        let dir = rt::TempDir::with_prefix("gzip-tiny")?;
        let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
        let dir = &mut *dir_scope;
        let base: Str = rt::TempDir::path(dir);
        let path: Str = rt::path::join(&base, "tiny.gz");
        let mut encoded: Vec<u8> = Vec::new();
        encoded.extend_from_slice(&HELLO_GZ);
        encoded.extend_from_slice(&MULTI_GZ);
        rt::sys::fs::write(&path.clone(), &encoded)?;
        let fd = rt::os::open(&path, 0, 0)?;
        let end_59__ = 'defer_59: {
            let mut reader = Reader::open(fd);
            let want: Str = Str::lit("hello world\nfirst\nsecond\n");
            let mut got: Vec<u8> = Vec::new();
            let mut steps: u64 = 0;
            loop {
                let mut chunk: Vec<u8> = Vec::new();
                match match reader.next(&mut chunk, 8) {
                    Ok(v) => v,
                    Err(e) => break 'defer_59 Err(e.into()),
                } {
                    Some(n) => {
                        assert!(n > 0 && n <= 8);
                        got.extend_from_slice(&chunk);
                        steps += 1;
                    }
                    None => break,
                }
            }
            assert!(steps > 0);
            assert_eq!(got.len() as u64, want.len() as u64);
            for i in 0..got.len() as u64 {
                assert_eq!(got[i as usize], want.as_bytes()[i as usize]);
            }
            assert!(reader.dec.is_finished());
            Ok(())
        };
        rt::os::close_quiet(fd);
        end_59__
    });
}

#[test]
fn gzip_reader_keeps_its_staged_input_bounded_on_a_stream_that_spans_many_reads() {
    rt::testing::check(|| {
        let _layer_66 = rt::sys::SystemFs::provide();
        let _layer_67 = rt::sys::SystemEnv::provide();

        let dir = rt::TempDir::with_prefix("gzip-staged")?;
        let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
        let dir = &mut *dir_scope;
        let base: Str = rt::TempDir::path(dir);
        let path: Str = rt::path::join(&base, "literal.gz");
        let encoded: Vec<u8> = literal_gz(262_144, 97);
        assert!(encoded.len() as u64 > 3 * READ_CHUNK);
        rt::sys::fs::write(&path.clone(), &encoded)?;
        let fd = rt::os::open(&path, 0, 0)?;
        let end_64__ = 'defer_64: {
            let mut reader = Reader::open(fd);
            let mut total: u64 = 0;
            let mut peak: u64 = 0;
            loop {
                let mut chunk: Vec<u8> = Vec::new();
                match match reader.next(&mut chunk, 4_096) {
                    Ok(v) => v,
                    Err(e) => break 'defer_64 Err(e.into()),
                } {
                    Some(n) => {
                        assert!(n > 0 && n <= 4_096);
                        total += n;
                        let staged: u64 = reader.dec.staged_input();
                        if staged > peak {
                            peak = staged;
                        }
                    }
                    None => break,
                }
            }
            assert_eq!(total, 262_144);
            assert!(peak <= 2 * READ_CHUNK);
            Ok(())
        };
        rt::os::close_quiet(fd);
        end_64__
    });
}

#[test]
fn gzip_refuses_a_member_that_back_references_the_previous_member_s_window() {
    rt::testing::check(|| {
        // Member 1 decodes "hello world\n". Member 2's only output is one length-3, distance-1 match,
        // which could only reach member 1's last byte: no member may read another member's history.
        let mut stream: Vec<u8> = Vec::new();
        stream.extend_from_slice(&HELLO_GZ);
        let header: [u8; 10] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03";
        stream.extend_from_slice(&header);
        let body: [u8; 3] = [0x03, 0x02, 0x00];
        stream.extend_from_slice(&body);
        let trailer: [u8; 8] = [0, 0, 0, 0, 3, 0, 0, 0];
        stream.extend_from_slice(&trailer);
        let code: u64 = match 'try_68: {
            let _ = match decompress(&stream, DEFAULT_MAX_OUT) {
                Ok(v) => v,
                Err(e) => break 'try_68 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Error::Corrupt) => 1,
            Err(Error::BadMagic) => 2,
            Err(Error::Truncated) => 3,
            Err(Error::ChecksumMismatch) => 4,
            Err(Error::OutputTooLarge) => 5,
        };
        assert_eq!(code, 1);
        Ok(())
    });
}

#[test]
fn gzip_resolves_a_member_s_back_references_inside_that_member_only() {
    rt::testing::check(|| {
        let mut both: Vec<u8> = Vec::new();
        both.extend_from_slice(&HELLO_GZ);
        both.extend_from_slice(&FIXED_GZ);
        let want: Str = Str::lit("hello world\nabcabcabcabcabcabc");
        let got = decompress(&both, DEFAULT_MAX_OUT)?;
        assert_eq!(got.len() as u64, want.len() as u64);
        for i in 0..got.len() as u64 {
            assert_eq!(got[i as usize], want.as_bytes()[i as usize]);
        }
        let mut dec = Decoder::new();
        let mut out: Vec<u8> = Vec::new();
        let _ = dec.push_bounded(&both, 0, &mut out)?;
        let _total = dec.finish(&mut out)?;
        assert_eq!(dec.members(), 2);
        assert!(dec.is_finished());
        Ok(())
    });
}

#[test]
fn gzip_pure_blood_throughput_stays_far_above_a_megabyte_per_second() {
    rt::testing::check(|| {
        let start = now_ns();
        let mut total: u64 = 0;
        for _round in 0u64..8 {
            let decoded = decompress(&RLE_GZ, u64::MAX)?;
            total += decoded.len() as u64;
        }
        let elapsed = now_ns() - start;
        assert_eq!(total, 8_388_608);
        assert!(elapsed > 0);
        assert!(elapsed < 8_000_000_000);
        Ok(())
    });
}

#[test]
fn gzip_one_shot_and_streaming_decoders_agree_on_every_vector() {
    rt::testing::check(|| {
        // The one-shot path decodes each member with deflate while the streaming machine
        // stages a 32 KiB window; both must answer the same bytes, the same member count and the same bytes
        // decoded for every shape of block and header the tests carry.
        let mut vectors: Vec<Vec<u8>> = Vec::new();
        for hold in 0u64..7 {
            let mut one: Vec<u8> = Vec::new();
            if hold == 0 {
                one.extend_from_slice(&HELLO_GZ);
            }
            if hold == 1 {
                one.extend_from_slice(&STORED_GZ);
            }
            if hold == 2 {
                one.extend_from_slice(&FIXED_GZ);
            }
            if hold == 3 {
                one.extend_from_slice(&DYNAMIC_GZ);
            }
            if hold == 4 {
                one.extend_from_slice(&FLAGS_GZ);
            }
            if hold == 5 {
                one.extend_from_slice(&MULTI_GZ);
            }
            if hold == 6 {
                one.extend_from_slice(&RLE_GZ);
            }
            vectors.push(one);
        }
        let mut padded: Vec<u8> = Vec::new();
        padded.extend_from_slice(&HELLO_GZ);
        padded.push(0);
        padded.extend_from_slice(&FIXED_GZ);
        vectors.push(padded);
        for vi in 0..vectors.len() as u64 {
            let encoded: Vec<u8> = rt::clone_vec(&vectors[vi as usize]);
            let one_shot: Vec<u8> = decompress(&encoded, u64::MAX)?;
            let mut dec = Decoder::new();
            let mut streamed: Vec<u8> = Vec::new();
            let _ = dec.push_bounded(&encoded, 0, &mut streamed)?;
            let total: u64 = dec.finish(&mut streamed)?;
            assert_eq!(total, one_shot.len() as u64);
            assert_eq!(streamed.len() as u64, one_shot.len() as u64);
            for i in 0..one_shot.len() as u64 {
                assert_eq!(streamed[i as usize], one_shot[i as usize]);
            }
            assert!(dec.members() > 0);
            assert!(dec.is_finished());
        }
        Ok(())
    });
}

#[test]
fn gzip_sizes_its_output_from_the_trailer_without_trusting_a_crafted_isize() {
    rt::testing::check(|| {
        // A trailer may declare any ISIZE. The one-shot path reads it as a size hint, so a crafted
        // 4 GiB claim on a 32-byte member must not become an allocation; the mismatch is still
        // refused as a checksum failure, exactly like the streaming machine's.
        let mut bomb: Vec<u8> = Vec::new();
        bomb.extend_from_slice(&HELLO_GZ);
        let tail: u64 = bomb.len() as u64 - 4;
        bomb[tail as usize] = 0xff;
        bomb[(tail + 1) as usize] = 0xff;
        bomb[(tail + 2) as usize] = 0xff;
        bomb[(tail + 3) as usize] = 0xff;
        let h0: u64 = rt::perf::heap_bytes();
        assert!(
            (match 'try_74: {
                match decompress(&bomb, u64::MAX) {
                    Ok(v) => v,
                    Err(e) => break 'try_74 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::ChecksumMismatch) => true,
                Err(e) => return Err(e.into()),
            })
        );
        let h1: u64 = rt::perf::heap_bytes();
        assert!((if h1 >= h0 { h1 - h0 } else { 0 }) < 1_048_576);
        // The same claim under a cap smaller than the member's real output is refused while decoding.
        assert!(
            (match 'try_75: {
                match decompress(&bomb, 8) {
                    Ok(v) => v,
                    Err(e) => break 'try_75 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        Ok(())
    });
}

#[test]
fn gzip_compress_round_trips_empty_text_binary_nul_multi_block_64_kib_concatenated_members_and_rejects_corrupt_crc()
 {
    rt::testing::check(|| {
        // 1. 0-byte input emits one empty BFINAL=1 fixed block (0x03 0x00) + header/trailer.
        let empty_in: Vec<u8> = Vec::new();
        let empty_gz: Vec<u8> = compress(&empty_in);
        assert_eq!(empty_gz.len() as u64, 20);
        assert!(
            empty_gz[0] == 0x1f
                && empty_gz[1] == 0x8b
                && empty_gz[2] == 0x08
                && empty_gz[9] == 0x03
        );
        assert!(empty_gz[10] == 0x03 && empty_gz[11] == 0x00);
        let empty_dec: Vec<u8> = decompress(&empty_gz, DEFAULT_MAX_OUT)?;
        assert_eq!(empty_dec.len() as u64, 0);
        // 2. Small text payload.
        let small: Vec<u8> = "hello gzip stored block\nsecond line\n".as_bytes().to_vec();
        let small_gz: Vec<u8> = compress(&small);
        let small_dec: Vec<u8> = decompress(&small_gz, DEFAULT_MAX_OUT)?;
        assert_eq!(small_dec.len() as u64, small.len() as u64);
        for i in 0..small.len() as u64 {
            assert_eq!(small_dec[i as usize], small[i as usize]);
        }
        // 3. Binary payload containing NULs and every byte value 0..255.
        let mut bin: Vec<u8> = Vec::<u8>::with_capacity(512);
        for i in 0u64..512 {
            bin.push((i & 0xff) as u8);
        }
        bin[0] = 0;
        bin[7] = 0;
        bin[511] = 0;
        let bin_gz: Vec<u8> = compress(&bin);
        let bin_dec: Vec<u8> = decompress(&bin_gz, DEFAULT_MAX_OUT)?;
        assert_eq!(bin_dec.len() as u64, bin.len() as u64);
        for i in 0..bin.len() as u64 {
            assert_eq!(bin_dec[i as usize], bin[i as usize]);
        }
        // 4. Multi-block (> 64 KiB, spanning several 32 KiB encoder blocks).
        let big_len: u64 = 140_000;
        let mut big: Vec<u8> = Vec::<u8>::with_capacity(big_len as usize);
        for i in 0..big_len {
            big.push(((i * 31 + 17) & 0xff) as u8);
        }
        let big_gz: Vec<u8> = compress(&big);
        // A real encoder must shrink a periodic payload rather than storing it.
        assert!((big_gz.len() as u64) < big_len / 8 + 64);
        let big_dec: Vec<u8> = decompress(&big_gz, DEFAULT_MAX_OUT)?;
        assert_eq!(big_dec.len() as u64, big_len);
        for i in 0..big_len {
            assert_eq!(big_dec[i as usize], big[i as usize]);
        }
        // 5. Concatenated 2-member gzip stream.
        let part1: Vec<u8> = "member-one:".as_bytes().to_vec();
        let part2: Vec<u8> = "member-two\n".as_bytes().to_vec();
        let m1: Vec<u8> = compress(&part1);
        let m2: Vec<u8> = compress(&part2);
        let mut concat: Vec<u8> = Vec::<u8>::with_capacity(m1.len() + m2.len());
        concat.extend_from_slice(&m1);
        concat.extend_from_slice(&m2);
        let concat_dec: Vec<u8> = decompress(&concat, DEFAULT_MAX_OUT)?;
        let want: Str = Str::lit("member-one:member-two\n");
        assert_eq!(concat_dec.len() as u64, want.len() as u64);
        for i in 0..want.len() as u64 {
            assert_eq!(concat_dec[i as usize], want.as_bytes()[i as usize]);
        }
        // 6. Corrupt CRC trailer byte is rejected with Error.ChecksumMismatch.
        let mut bad_crc: Vec<u8> = small_gz;
        let crc_idx: u64 = bad_crc.len() as u64 - 8;
        bad_crc[crc_idx as usize] = bad_crc[crc_idx as usize] ^ 0x01;
        let crc_err: u64 = match 'try_82: {
            let _ = match decompress(&bad_crc, DEFAULT_MAX_OUT) {
                Ok(v) => v,
                Err(e) => break 'try_82 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Error::ChecksumMismatch) => 1,
            Err(Error::BadMagic) => 2,
            Err(Error::Corrupt) => 3,
            Err(Error::Truncated) => 4,
            Err(Error::OutputTooLarge) => 5,
        };
        assert_eq!(crc_err, 1);
        Ok(())
    });
}

/// Canonical Huffman codes for `lens`, bit-reversed for `bits_put`'s LSB-first stream.
pub(crate) fn canonical_codes(lens: &[u8]) -> Vec<u32> {
    let mut counts: [u32; 16] = [0u32; 16];
    for i in 0..lens.len() as u64 {
        let l: u64 = lens[i as usize] as u64;
        if l > 0 {
            counts[l as usize] = counts[l as usize] + 1;
        }
    }
    let mut next: [u32; 16] = [0u32; 16];
    let mut code: u32 = 0;
    for bits in 1u64..16 {
        code = (code + counts[(bits - 1) as usize]) << 1;
        next[bits as usize] = code;
    }
    let mut codes: Vec<u32> = Vec::new();
    for i in 0..lens.len() as u64 {
        let l: u64 = lens[i as usize] as u64;
        if l == 0 {
            codes.push(0);
        } else {
            let c: u32 = next[l as usize];
            next[l as usize] = c + 1;
            codes.push(crate::deflate::reverse_bits(c, l));
        }
    }
    codes
}

/// Emits one Huffman symbol. A zero length writes nothing, which is how a crafted stream reaches
/// the unassigned code a single-symbol table leaves free.
pub(crate) fn put_huff(
    out: &mut Vec<u8>,
    acc0: u64,
    nb0: u64,
    codes: &[u32],
    lens: &[u8],
    symbol: u64,
) -> (u64, u64) {
    let l: u64 = lens[symbol as usize] as u64;
    if l == 0 {
        return (acc0, nb0);
    }
    bits_put(out, acc0, nb0, codes[symbol as usize] as u64, l)
}

/// Writes BFINAL=1/BTYPE=10, HLIT, HDIST, a two-symbol code-length alphabet (0 => 1 bit,
/// 1 and 2 => 2 bits) and both code-length lists. Leaves the body's first bit for the caller.
pub(crate) fn dynamic_prefix(out: &mut Vec<u8>, lit_lens: &[u8], dist_lens: &[u8]) -> (u64, u64) {
    let mut cl_lens: [u8; 19] = [0u8; 19];
    cl_lens[0] = 1;
    cl_lens[1] = 2;
    cl_lens[2] = 2;
    let mut acc: u64 = 0;
    let mut nb: u64 = 0;
    let a = bits_put(out, acc, nb, 1 | (2u64 << 1u64), 3);
    acc = a.0;
    nb = a.1;
    let b = bits_put(out, acc, nb, lit_lens.len() as u64 - 257, 5);
    acc = b.0;
    nb = b.1;
    let c = bits_put(out, acc, nb, dist_lens.len() as u64 - 1, 5);
    acc = c.0;
    nb = c.1;
    // 18 code-length entries: the last nonzero one is symbol 1 at order index 17.
    let d = bits_put(out, acc, nb, 14, 4);
    acc = d.0;
    nb = d.1;
    for i in 0..18u64 {
        let e = bits_put(
            out,
            acc,
            nb,
            cl_lens[crate::deflate::CL_ORDER[i as usize] as u64 as usize] as u64,
            3,
        );
        acc = e.0;
        nb = e.1;
    }
    let cl_codes: Vec<u32> = canonical_codes(&cl_lens);
    for i in 0..lit_lens.len() as u64 {
        let e = put_huff(
            out,
            acc,
            nb,
            &cl_codes,
            &cl_lens,
            lit_lens[i as usize] as u64,
        );
        acc = e.0;
        nb = e.1;
    }
    for i in 0..dist_lens.len() as u64 {
        let e = put_huff(
            out,
            acc,
            nb,
            &cl_codes,
            &cl_lens,
            dist_lens[i as usize] as u64,
        );
        acc = e.0;
        nb = e.1;
    }
    (acc, nb)
}

#[test]
fn gzip_refuses_an_unassigned_literal_code_instead_of_looping_forever() {
    rt::testing::check(|| {
        // A single-symbol lit table (only end-of-block) leaves the code `1` unassigned. Reading it
        // must refuse the stream, not return symbol 0 with zero bits consumed and loop forever.
        let mut lit_lens: Vec<u8> = Vec::<u8>::with_capacity(257);
        for _i in 0u64..257 {
            lit_lens.push(0);
        }
        lit_lens[256] = 1;
        let dist_lens: Vec<u8> = vec![0];
        let mut stream: Vec<u8> = Vec::new();
        stream.extend_from_slice(b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03");
        let head = dynamic_prefix(&mut stream, &lit_lens, &dist_lens);
        // The one assigned code is 0; bit 1 selects the unassigned one.
        let body = bits_put(&mut stream, head.0, head.1, 1, 1);
        bits_flush(&mut stream, body.0, body.1);
        // Enough trailing bytes that the decoder reads the code from a full bit buffer.
        for _i in 0u64..40 {
            stream.push(0xff);
        }
        for _i in 0u64..8 {
            stream.push(0);
        }
        assert!(
            (match 'try_92: {
                match decompress(&stream, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_92 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Corrupt) => true,
                Err(e) => return Err(e.into()),
            })
        );
        Ok(())
    });
}

#[test]
fn gzip_refuses_an_unassigned_distance_code_instead_of_decoding_distance_one() {
    rt::testing::check(|| {
        // Lit has literals, end-of-block and one length symbol; dist is a single-symbol table whose
        // only code is 0. Sending distance bit 1 used to yield symbol 0 with zero bits consumed, which
        // silently became distance 1 and decoded a valid-looking member.
        let mut lit_lens: Vec<u8> = Vec::<u8>::with_capacity(258);
        for _i in 0u64..258 {
            lit_lens.push(0);
        }
        lit_lens[0] = 1;
        lit_lens[256] = 2;
        lit_lens[257] = 2;
        let dist_lens: Vec<u8> = vec![1];
        let mut stream: Vec<u8> = Vec::new();
        stream.extend_from_slice(b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03");
        let head = dynamic_prefix(&mut stream, &lit_lens, &dist_lens);
        let mut acc: u64 = head.0;
        let mut nb: u64 = head.1;
        let lit_codes: Vec<u32> = canonical_codes(&lit_lens);
        // Literal 0, so the silent distance 1 repeats a known byte.
        let s0 = put_huff(&mut stream, acc, nb, &lit_codes, &lit_lens, 0);
        acc = s0.0;
        nb = s0.1;
        // Length symbol 257: a length-3 match.
        let s1 = put_huff(&mut stream, acc, nb, &lit_codes, &lit_lens, 257);
        acc = s1.0;
        nb = s1.1;
        // Distance table's assigned code is 0; bit 1 is unassigned.
        let s2 = bits_put(&mut stream, acc, nb, 1, 1);
        acc = s2.0;
        nb = s2.1;
        // The refused bit is also the first bit of end-of-block's 10 code: a decoder that consumes
        // zero bits for the distance then reads this 1 and the single 0 below as symbol 256 and
        // finishes a valid four-byte member.
        let s3 = bits_put(&mut stream, acc, nb, 0, 1);
        acc = s3.0;
        nb = s3.1;
        bits_flush(&mut stream, acc, nb);
        let payload: Vec<u8> = vec![0, 0, 0, 0];
        let crc: u32 = rt::hash::crc32(&payload);
        stream.push(crc as u8);
        stream.push((crc >> 8u32) as u8);
        stream.push((crc >> 16u32) as u8);
        stream.push((crc >> 24u32) as u8);
        stream.push(4);
        stream.push(0);
        stream.push(0);
        stream.push(0);
        // Trailing zero padding (accepted after a member) gives the decoder a full word of lookahead;
        // it is never decoded because end-of-block ends the block first.
        for _i in 0u64..40 {
            stream.push(0);
        }
        assert!(
            (match 'try_95: {
                match decompress(&stream, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_95 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Corrupt) => true,
                Err(e) => return Err(e.into()),
            })
        );
        Ok(())
    });
}

#[test]
fn gzip_bounds_a_member_after_a_live_regrow_overshoots_max_out() {
    rt::testing::check(|| {
        // The trailing member is empty, so its ISIZE sizes the output at zero and the 600 KiB literal
        // member must grow the buffer live. Growth by doubling must never let the member finish past
        // the 400 KiB cap.
        let big: Vec<u8> = literal_gz(600_000, 97);
        let mut stream: Vec<u8> = Vec::new();
        stream.extend_from_slice(&big);
        stream.extend_from_slice(&EMPTY_GZ);
        assert!(
            (match 'try_96: {
                match decompress(&stream, 400_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_96 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        // A single high-ratio member whose own trailer already clamps the hint still refuses.
        assert!(
            (match 'try_97: {
                match decompress(&RLE_GZ, 600_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_97 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        Ok(())
    });
}

#[test]
fn gzip_one_byte_remainder_gives_the_stream_s_badmagic_and_truncated_answers() {
    rt::testing::check(|| {
        // After a complete member a single byte that is not the magic's first byte must be BadMagic,
        // exactly as the streaming machine answers; a lone 0x1f is still a truncation.
        let mut bad: Vec<u8> = Vec::new();
        bad.extend_from_slice(&HELLO_GZ);
        bad.push(0x2a);
        assert!(
            (match 'try_98: {
                match decompress(&bad, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::BadMagic) => true,
                Err(e) => return Err(e.into()),
            })
        );
        let lone: Vec<u8> = vec![0x2a];
        assert!(
            (match 'try_99: {
                match decompress(&lone, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_99 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::BadMagic) => true,
                Err(e) => return Err(e.into()),
            })
        );
        let magic: Vec<u8> = vec![0x1f];
        assert!(
            (match 'try_100: {
                match decompress(&magic, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_100 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Truncated) => true,
                Err(e) => return Err(e.into()),
            })
        );
        Ok(())
    });
}

pub(crate) fn budget_gzip_decompress_into(input: &[u8], out: &mut Vec<u8>) -> Result<u64, Error> {
    let _budget = AllocBudget::new(0);
    decompress_into(input, DEFAULT_MAX_OUT, out)
}

#[test]
fn gzip_decompress_into_appends_bounds_and_preserves_prefix_on_error() {
    rt::testing::check(|| {
        let prefix: [u8; 4] = [0xde, 0xad, 0xbe, 0xef];
        let mut out: Vec<u8> = vec![0xde, 0xad, 0xbe, 0xef];
        // max_out == 0 admits only EMPTY_GZ and keeps prefix on rejection.
        assert_eq!(decompress_into(&EMPTY_GZ, 0, &mut out)?, 0);
        assert!(out.len() == 4 && &out == &prefix);
        assert!(
            (match 'try_101: {
                let _ = match decompress_into(&HELLO_GZ, 0, &mut out) {
                    Ok(v) => v,
                    Err(e) => break 'try_101 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_102: {
                let _ = match decompress_into(&STORED_GZ, 0, &mut out) {
                    Ok(v) => v,
                    Err(e) => break 'try_102 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(out.len() == 4 && &out == &prefix);
        // max_out bounds only newly appended bytes, including across concatenated members.
        assert!(
            (match 'try_103: {
                let _ = match decompress_into(&HELLO_GZ, 11, &mut out) {
                    Ok(v) => v,
                    Err(e) => break 'try_103 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert_eq!(out.len() as u64, 4);
        assert_eq!(decompress_into(&HELLO_GZ, 12, &mut out)?, 12);
        assert_eq!(decompress_into(&MULTI_GZ, 13, &mut out)?, 13);
        assert_eq!(out.len() as u64, 4 + 12 + 13);
        assert!(&(&out)[..4] == &prefix);
        assert!(&(&out)[4..16] == b"hello world\n");
        assert!(&(&out)[16..29] == b"first\nsecond\n");
        // Single-member and multi-member failures restore the exact prefix.
        out.truncate(4);
        assert!(
            (match 'try_104: {
                let _ = match decompress_into(&BAD_MAGIC_GZ, DEFAULT_MAX_OUT, &mut out) {
                    Ok(v) => v,
                    Err(e) => break 'try_104 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::BadMagic) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_105: {
                let _ = match decompress_into(&RESERVED_GZ, DEFAULT_MAX_OUT, &mut out) {
                    Ok(v) => v,
                    Err(e) => break 'try_105 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Corrupt) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_106: {
                let _ = match decompress_into(&BAD_CRC_GZ, DEFAULT_MAX_OUT, &mut out) {
                    Ok(v) => v,
                    Err(e) => break 'try_106 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::ChecksumMismatch) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_107: {
                let _ = match decompress_into(&TRUNC_GZ, DEFAULT_MAX_OUT, &mut out) {
                    Ok(v) => v,
                    Err(e) => break 'try_107 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Truncated) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_108: {
                let _ = match decompress_into(&BAD_HCRC_GZ, DEFAULT_MAX_OUT, &mut out) {
                    Ok(v) => v,
                    Err(e) => break 'try_108 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::ChecksumMismatch) => true,
                Err(e) => return Err(e.into()),
            })
        );
        let mut bad_second: Vec<u8> = Vec::new();
        bad_second.extend_from_slice(&HELLO_GZ);
        bad_second.extend_from_slice(&BAD_CRC_GZ);
        assert!(
            (match 'try_109: {
                let _ = match decompress_into(&bad_second, DEFAULT_MAX_OUT, &mut out) {
                    Ok(v) => v,
                    Err(e) => break 'try_109 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::ChecksumMismatch) => true,
                Err(e) => return Err(e.into()),
            })
        );
        let mut trunc_second: Vec<u8> = Vec::new();
        trunc_second.extend_from_slice(&HELLO_GZ);
        trunc_second.extend_from_slice(&TRUNC_GZ);
        assert!(
            (match 'try_110: {
                let _ = match decompress_into(&trunc_second, DEFAULT_MAX_OUT, &mut out) {
                    Ok(v) => v,
                    Err(e) => break 'try_110 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Truncated) => true,
                Err(e) => return Err(e.into()),
            })
        );
        let mut over_second: Vec<u8> = Vec::new();
        over_second.extend_from_slice(&HELLO_GZ);
        over_second.extend_from_slice(&HELLO_GZ);
        assert!(
            (match 'try_111: {
                let _ = match decompress_into(&over_second, 23, &mut out) {
                    Ok(v) => v,
                    Err(e) => break 'try_111 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        // Backward match at position 0 cannot reach into prior bytes in out.
        let back_ref: [u8; 21] = [
            0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x03, 0x02, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];
        assert!(
            (match 'try_112: {
                let _ = match decompress_into(&back_ref, DEFAULT_MAX_OUT, &mut out) {
                    Ok(v) => v,
                    Err(e) => break 'try_112 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Corrupt) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(out.len() == 4 && &out == &prefix);
        // Round-trip matches decompress and trailing zero padding is accepted.
        let mut padded: Vec<u8> = Vec::new();
        padded.extend_from_slice(&HELLO_GZ);
        padded.extend_from_slice(&[0u8; 8]);
        assert_eq!(decompress_into(&padded, 12, &mut out)?, 12);
        assert!(out.len() == 16 && &(&out)[..4] == &prefix && &(&out)[4..16] == b"hello world\n");
        out.clear();
        let dyn_ref = decompress(&DYNAMIC_GZ, DEFAULT_MAX_OUT)?;
        assert_eq!(
            decompress_into(&DYNAMIC_GZ, DEFAULT_MAX_OUT, &mut out)?,
            dyn_ref.len() as u64
        );
        assert!(&out == &dyn_ref);
        Ok(())
    });
}

#[test]
fn gzip_decompress_into_makes_zero_heap_allocations_on_warm_output() {
    rt::testing::check(|| {
        let mut out: Vec<u8> = Vec::new();
        let dyn_len: u64 = decompress_into(&DYNAMIC_GZ, DEFAULT_MAX_OUT, &mut out)?;
        let stored_ref = decompress(&STORED_GZ, DEFAULT_MAX_OUT)?;
        for _round in 0..3u64 {
            out.clear();
            assert_eq!(budget_gzip_decompress_into(&DYNAMIC_GZ, &mut out)?, dyn_len);
            out.clear();
            assert_eq!(
                budget_gzip_decompress_into(&STORED_GZ, &mut out)?,
                stored_ref.len() as u64
            );
            assert!(&out == &stored_ref);
            out.clear();
            assert_eq!(budget_gzip_decompress_into(&HELLO_GZ, &mut out)?, 12);
            assert!(&out == b"hello world\n");
            out.clear();
            assert_eq!(budget_gzip_decompress_into(&MULTI_GZ, &mut out)?, 13);
            assert!(&out == b"first\nsecond\n");
        }
        Ok(())
    });
}

pub(crate) fn gzip_err_code(e: Error) -> u64 {
    match e {
        Error::BadMagic => 1,
        Error::Corrupt => 2,
        Error::Truncated => 3,
        Error::ChecksumMismatch => 4,
        Error::OutputTooLarge => 5,
    }
}

pub(crate) fn append_gzip_header(out: &mut Vec<u8>) {
    let head: [u8; 10] = [0x1f, 0x8b, 0x08, 0, 0, 0, 0, 0, 0, 0x03];
    out.extend_from_slice(&head);
}

pub(crate) fn append_gzip_trailer(out: &mut Vec<u8>, crc: u32, len: u64) {
    let mut tail: [u8; 8] = [0u8; 8];
    store_u32_le(&mut tail, 0, crc);
    store_u32_le(&mut tail, 4, (len & 0xffff_ffff) as u32);
    out.extend_from_slice(&tail);
}

pub(crate) fn append_stored_block(out: &mut Vec<u8>, data: &[u8], is_final: bool) {
    out.push(if is_final { 0x01 } else { 0x00 });
    let lo: u8 = (data.len() as u64 & 0xff) as u8;
    let hi: u8 = ((data.len() as u64 >> 8u64) & 0xff) as u8;
    out.push(lo);
    out.push(hi);
    out.push(lo ^ 0xff);
    out.push(hi ^ 0xff);
    out.extend_from_slice(data);
}

pub(crate) fn stored_blocks_gz(payload: &[u8], block_size: u64) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::<u8>::with_capacity(
        (payload.len() as u64 + (payload.len() as u64 / block_size + 1) * 5 + 18) as usize,
    );
    append_gzip_header(&mut out);
    if payload.is_empty() {
        append_stored_block(&mut out, payload, true);
    } else {
        let mut pos: u64 = 0;
        while pos < payload.len() as u64 {
            let n: u64 = block_size.min(payload.len() as u64 - pos);
            append_stored_block(
                &mut out,
                &payload[pos as usize..(pos + n) as usize],
                pos + n == payload.len() as u64,
            );
            pos += n;
        }
    }
    append_gzip_trailer(&mut out, rt::hash::crc32(payload), payload.len() as u64);
    out
}

pub(crate) fn emit_fixed_a_block(
    out: &mut Vec<u8>,
    acc0: u64,
    nb0: u64,
    is_final: bool,
    count: u64,
) -> (u64, u64) {
    let header_bits: u64 = (if is_final { 1 } else { 0 }) | (1u64 << 1u64);
    let p = bits_put(out, acc0, nb0, header_bits, 3);
    let mut acc: u64 = p.0;
    let mut nb: u64 = p.1;
    let lit_a: u64 = crate::deflate::reverse_bits(0x30 + 0x61, 8) as u64;
    let len_258: u64 = crate::deflate::reverse_bits(0xc5, 8) as u64;
    if count > 0 {
        let first = bits_put(out, acc, nb, lit_a, 8);
        acc = first.0;
        nb = first.1;
        let mut rem: u64 = count - 1;
        while rem >= 258 {
            let m = bits_put(out, acc, nb, len_258, 8);
            let d = bits_put(out, m.0, m.1, 0, 5);
            acc = d.0;
            nb = d.1;
            rem -= 258;
        }
        while rem > 0 {
            let l = bits_put(out, acc, nb, lit_a, 8);
            acc = l.0;
            nb = l.1;
            rem -= 1;
        }
    }
    bits_put(out, acc, nb, 0, 7)
}

pub(crate) fn make_pattern(len: u64, seed: u64) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::<u8>::with_capacity(len as usize);
    for i in 0..len {
        out.push(((i * 131 + (i >> 8u64) * 17 + seed) & 0xff) as u8);
    }
    out
}

pub(crate) fn verify_stored_window_bound(
    wire: &[u8],
    want: &[u8],
    in_chunk: u64,
    step_out: u64,
) -> Result<(), Error> {
    let mut dec = Decoder::new();
    let mut out: Vec<u8> = Vec::<u8>::with_capacity(want.len());
    let mut at: u64 = 0;
    while at < wire.len() as u64 {
        let end: u64 = (at + in_chunk).min(wire.len() as u64);
        let cap: u64 = if at == 0 && step_out > 0 { 1 } else { step_out };
        let (used, made) = dec.push_bounded(&wire[at as usize..end as usize], cap, &mut out)?;
        assert_eq!(used, end - at);
        if cap > 0 {
            assert!(made <= cap);
        }
        assert!((dec.win.len() as u64) <= WINDOW + EMIT_HIGH);
        assert!(pending(&dec) <= EMIT_HIGH);
        at += used;
    }
    loop {
        let (used, made) = dec.push_bounded(&wire[..0], step_out, &mut out)?;
        assert_eq!(used, 0);
        if step_out > 0 {
            assert!(made <= step_out);
        }
        assert!((dec.win.len() as u64) <= WINDOW + EMIT_HIGH);
        assert!(pending(&dec) <= EMIT_HIGH);
        if made == 0 {
            break;
        }
    }
    loop {
        let fin: u64 = dec.finish_bounded(step_out, &mut out)?;
        if step_out > 0 {
            assert!(fin <= step_out);
        }
        assert!((dec.win.len() as u64) <= WINDOW + EMIT_HIGH);
        assert!(pending(&dec) <= EMIT_HIGH);
        if fin == 0 {
            break;
        }
    }
    assert!(dec.is_finished());
    assert_eq!(dec.members(), 1);
    assert_eq!(dec.bytes_out(), want.len() as u64);
    assert_eq!(out.len() as u64, want.len() as u64);
    assert!(&out == want);
    Ok(())
}

#[test]
fn gzip_stored_blocks_stay_bounded_by_window_plus_emit_high_across_multi_block_streams() {
    rt::testing::check(|| {
        let payload: Vec<u8> = make_pattern(262_144, 7);
        // 8 consecutive 32 KiB stored blocks (256 KiB): single-call, small-chunk, and unbounded steps.
        let gz_32k: Vec<u8> = stored_blocks_gz(&payload, 32_768);
        verify_stored_window_bound(&gz_32k, &payload, gz_32k.len() as u64, 4_096)?;
        verify_stored_window_bound(&gz_32k, &payload, gz_32k.len() as u64, 0)?;
        verify_stored_window_bound(&gz_32k, &payload, 1_000, 4_096)?;
        // 256 consecutive 1 KiB stored blocks (256 KiB).
        let gz_1k: Vec<u8> = stored_blocks_gz(&payload, 1_024);
        verify_stored_window_bound(&gz_1k, &payload, gz_1k.len() as u64, 8_192)?;
        verify_stored_window_bound(&gz_1k, &payload, gz_1k.len() as u64, EMIT_HIGH)?;
        // Non-byte-aligned compressed prefix followed by max-size (65,535-byte) stored blocks.
        let s1: Vec<u8> = make_pattern(65_535, 29);
        let s2: Vec<u8> = make_pattern(65_535, 83);
        let mut want_one: Vec<u8> = Vec::<u8>::with_capacity(1 + 65_535);
        want_one.push(0x61);
        want_one.extend_from_slice(&s1);
        let mut unaligned_one: Vec<u8> = Vec::<u8>::with_capacity(65_560);
        append_gzip_header(&mut unaligned_one);
        // 3-bit header + 8-bit literal + 7-bit EOB = 18 bits (not byte-aligned).
        let p1 = emit_fixed_a_block(&mut unaligned_one, 0, 0, false, 1);
        assert_eq!(p1.1, 2);
        let h1 = bits_put(&mut unaligned_one, p1.0, p1.1, 1, 3);
        bits_flush(&mut unaligned_one, h1.0, h1.1);
        unaligned_one.push(0xff);
        unaligned_one.push(0xff);
        unaligned_one.push(0x00);
        unaligned_one.push(0x00);
        unaligned_one.extend_from_slice(&s1);
        append_gzip_trailer(
            &mut unaligned_one,
            rt::hash::crc32(&want_one),
            want_one.len() as u64,
        );
        verify_stored_window_bound(&unaligned_one, &want_one, unaligned_one.len() as u64, 5_000)?;
        let ref_one: Vec<u8> = decompress(&unaligned_one, DEFAULT_MAX_OUT)?;
        assert!(&ref_one == &want_one);
        let mut want_two: Vec<u8> = Vec::<u8>::with_capacity((1 + 65_535 * 2) as usize);
        want_two.push(0x61);
        want_two.extend_from_slice(&s1);
        want_two.extend_from_slice(&s2);
        let mut unaligned_two: Vec<u8> = Vec::<u8>::with_capacity(131_120);
        append_gzip_header(&mut unaligned_two);
        let p2 = emit_fixed_a_block(&mut unaligned_two, 0, 0, false, 1);
        let h2 = bits_put(&mut unaligned_two, p2.0, p2.1, 0, 3);
        bits_flush(&mut unaligned_two, h2.0, h2.1);
        unaligned_two.push(0xff);
        unaligned_two.push(0xff);
        unaligned_two.push(0x00);
        unaligned_two.push(0x00);
        unaligned_two.extend_from_slice(&s1);
        append_stored_block(&mut unaligned_two, &s2, true);
        append_gzip_trailer(
            &mut unaligned_two,
            rt::hash::crc32(&want_two),
            want_two.len() as u64,
        );
        verify_stored_window_bound(&unaligned_two, &want_two, unaligned_two.len() as u64, 4_096)?;
        Ok(())
    });
}

#[test]
fn gzip_stored_block_after_compressed_block_at_emit_high_minus_3_stops_at_emit_high() {
    rt::testing::check(|| {
        // End-to-end: compressed block leaves exactly EMIT_HIGH - 3 bytes pending, followed by a
        // stored block of 3 bytes (exact fill) and another stored block of 1,000 bytes.
        let prefix_len: u64 = EMIT_HIGH - 3;
        let mid: [u8; 3] = [0x42, 0x43, 0x44];
        let tail: Vec<u8> = make_pattern(1_000, 51);
        let mut want: Vec<u8> = Vec::<u8>::with_capacity((prefix_len + 3 + 1_000) as usize);
        for _i in 0..prefix_len {
            want.push(0x61);
        }
        want.extend_from_slice(&mid);
        want.extend_from_slice(&tail);
        let mut wire: Vec<u8> = Vec::<u8>::with_capacity(2_048);
        append_gzip_header(&mut wire);
        let p = emit_fixed_a_block(&mut wire, 0, 0, false, prefix_len);
        let sh = bits_put(&mut wire, p.0, p.1, 0, 3);
        bits_flush(&mut wire, sh.0, sh.1);
        wire.push(3);
        wire.push(0);
        wire.push(0xfc);
        wire.push(0xff);
        wire.extend_from_slice(&mid);
        append_stored_block(&mut wire, &tail, true);
        append_gzip_trailer(&mut wire, rt::hash::crc32(&want), want.len() as u64);
        let ref_wire: Vec<u8> = decompress(&wire, DEFAULT_MAX_OUT)?;
        assert!(&ref_wire == &want);
        let mut dec = Decoder::new();
        let mut out: Vec<u8> = Vec::<u8>::with_capacity(want.len());
        let (used, made) = dec.push_bounded(&wire, 1, &mut out)?;
        assert_eq!(used, wire.len() as u64);
        assert_eq!(made, 1);
        assert_eq!(dec.win.len() as u64, EMIT_HIGH);
        assert_eq!(pending(&dec), EMIT_HIGH - 1);
        let _ = dec.finish(&mut out)?;
        assert!(dec.is_finished());
        assert!(&out == &want);
        // Also check a single stored block crossing EMIT_HIGH - 3 -> EMIT_HIGH mid-block.
        let mut single_want: Vec<u8> = Vec::<u8>::with_capacity((prefix_len + 1_000) as usize);
        for _i in 0..prefix_len {
            single_want.push(0x61);
        }
        single_want.extend_from_slice(&tail);
        let mut single_wire: Vec<u8> = Vec::<u8>::with_capacity(2_048);
        append_gzip_header(&mut single_wire);
        let sp = emit_fixed_a_block(&mut single_wire, 0, 0, false, prefix_len);
        let ssh = bits_put(&mut single_wire, sp.0, sp.1, 1, 3);
        bits_flush(&mut single_wire, ssh.0, ssh.1);
        let tlo: u8 = (tail.len() as u64 & 0xff) as u8;
        let thi: u8 = ((tail.len() as u64 >> 8u64) & 0xff) as u8;
        single_wire.push(tlo);
        single_wire.push(thi);
        single_wire.push(tlo ^ 0xff);
        single_wire.push(thi ^ 0xff);
        single_wire.extend_from_slice(&tail);
        append_gzip_trailer(
            &mut single_wire,
            rt::hash::crc32(&single_want),
            single_want.len() as u64,
        );
        let mut sdec = Decoder::new();
        let mut sout: Vec<u8> = Vec::<u8>::with_capacity(single_want.len());
        let (su, sm) = sdec.push_bounded(&single_wire, 1, &mut sout)?;
        assert!(su == single_wire.len() as u64 && sm == 1);
        assert!(sdec.win.len() as u64 == EMIT_HIGH && pending(&sdec) == EMIT_HIGH - 1);
        let _ = sdec.finish(&mut sout)?;
        assert!(sdec.is_finished() && &sout == &single_want);
        // Direct boundary check for bits.count = 16, 24, and 32 with pending == EMIT_HIGH - 3.
        for buf_bytes in 2u64..=4 {
            let mut d = Decoder::new();
            buf_reserve(&mut d.win, EMIT_HIGH);
            for _i in 0..prefix_len {
                d.win.push(0x61);
            }
            d.total = prefix_len;
            d.member_out = prefix_len;
            for i in 0..32u64 {
                d.feed.push(i as u8);
            }
            let mut acc: u64 = 0;
            for k in 0..buf_bytes {
                acc |= k << (k * 8);
            }
            d.bits = crate::deflate::Bits {
                at: buf_bytes,
                buffer: acc,
                count: buf_bytes * 8,
            };
            d.phase = Phase::StoredData;
            d.stored_rem = 32;
            d.last_block = false;
            let needed: bool = run(&mut d, false)?;
            assert!(!needed);
            assert_eq!(pending(&d), EMIT_HIGH);
            assert_eq!(d.win.len() as u64, EMIT_HIGH);
            assert_eq!(d.stored_rem, 29);
            assert_eq!(d.win[prefix_len as usize], 0);
            assert_eq!(d.win[(prefix_len + 1) as usize], 1);
            assert_eq!(d.win[(prefix_len + 2) as usize], 2);
            if buf_bytes == 4 {
                assert_eq!(d.bits.count, 8);
            } else {
                assert_eq!(d.bits.count, 0);
            }
            let mut drained: Vec<u8> = Vec::new();
            assert_eq!(drain(&mut d, EMIT_HIGH, &mut drained), EMIT_HIGH);
            assert!(run(&mut d, false)?);
            assert_eq!(d.stored_rem, 0);
            let mut rest: Vec<u8> = Vec::new();
            assert_eq!(drain(&mut d, 64, &mut rest), 29);
            for j in 0..29u64 {
                assert_eq!(rest[j as usize], (j + 3) as u8);
            }
        }
        // Entry to StoredData when pending already exceeds EMIT_HIGH returns false without underflow.
        let mut over = Decoder::new();
        buf_reserve(&mut over.win, EMIT_HIGH + 10);
        for _i in 0..(EMIT_HIGH + 10) {
            over.win.push(0x61);
        }
        over.feed.push(0x55);
        over.phase = Phase::StoredData;
        over.stored_rem = 1;
        assert!(!run(&mut over, false)?);
        assert_eq!(pending(&over), EMIT_HIGH + 10);
        assert_eq!(over.stored_rem, 1);
        Ok(())
    });
}

pub(crate) fn push_err_code(dec: &mut Decoder, chunk: &[u8], step: u64, out: &mut Vec<u8>) -> u64 {
    match 'try_129: {
        let _ = match dec.push_bounded(chunk, step, out) {
            Ok(v) => v,
            Err(e) => break 'try_129 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(e) => gzip_err_code(e),
    }
}

pub(crate) fn finish_bounded_err_code(dec: &mut Decoder, step: u64, out: &mut Vec<u8>) -> u64 {
    match 'try_130: {
        let _ = match dec.finish_bounded(step, out) {
            Ok(v) => v,
            Err(e) => break 'try_130 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(e) => gzip_err_code(e),
    }
}

pub(crate) fn assert_drains_then_err(
    wire: &[u8],
    want_prefix: &[u8],
    chunk_in: u64,
    step_out: u64,
    want_err: u64,
) {
    let mut dec = Decoder::new();
    let mut out: Vec<u8> = Vec::new();
    let mut got_err: u64 = 0;
    let mut at: u64 = 0;
    while at < wire.len() as u64 && got_err == 0 {
        let end: u64 = (at + chunk_in).min(wire.len() as u64);
        let before: u64 = out.len() as u64;
        let code: u64 = match 'try_132: {
            let (used, made) =
                match dec.push_bounded(&wire[at as usize..end as usize], step_out, &mut out) {
                    Ok(v) => v,
                    Err(e) => break 'try_132 Err(e),
                };
            assert_eq!(used, end - at);
            assert!(made <= step_out);
            assert_eq!(out.len() as u64, before + made);
            at += used;
            Ok(0)
        } {
            Ok(v) => v,
            Err(e) => gzip_err_code(e),
        };
        if code != 0 {
            got_err = code;
        }
    }
    while got_err == 0 {
        let before: u64 = out.len() as u64;
        let outcome: i64 = match 'try_134: {
            let (used, made) = match dec.push_bounded(&wire[..0], step_out, &mut out) {
                Ok(v) => v,
                Err(e) => break 'try_134 Err(e),
            };
            assert_eq!(used, 0);
            assert!(made <= step_out);
            assert_eq!(out.len() as u64, before + made);
            Ok(made as i64)
        } {
            Ok(v) => v,
            Err(e) => -(gzip_err_code(e) as i64),
        };
        if outcome < 0 {
            got_err = (-outcome) as u64;
            break;
        }
        if outcome == 0 {
            break;
        }
    }
    while got_err == 0 {
        let before: u64 = out.len() as u64;
        let outcome: i64 = match 'try_136: {
            let fin: u64 = match dec.finish_bounded(step_out, &mut out) {
                Ok(v) => v,
                Err(e) => break 'try_136 Err(e),
            };
            assert!(fin <= step_out);
            assert_eq!(out.len() as u64, before + fin);
            Ok(fin as i64)
        } {
            Ok(v) => v,
            Err(e) => -(gzip_err_code(e) as i64),
        };
        if outcome < 0 {
            got_err = (-outcome) as u64;
            break;
        }
        if outcome == 0 {
            break;
        }
    }
    assert_eq!(got_err, want_err);
    assert!(!dec.is_finished());
    assert_eq!(out.len() as u64, want_prefix.len() as u64);
    assert!(&out == want_prefix);
    // Once rejected, subsequent calls repeat the error and never resume decoding.
    assert_eq!(
        push_err_code(&mut dec, &wire[..0], step_out, &mut out),
        want_err
    );
    assert_eq!(
        push_err_code(&mut dec, &HELLO_GZ, step_out, &mut out),
        want_err
    );
    assert_eq!(
        finish_bounded_err_code(&mut dec, step_out, &mut out),
        want_err
    );
    assert_eq!(out.len() as u64, want_prefix.len() as u64);
}

#[test]
fn gzip_streaming_drains_all_pending_bytes_before_surfacing_corrupt_crc_or_isize() {
    rt::testing::check(|| {
        let hello: Vec<u8> = "hello world\n".as_bytes().to_vec();
        let mut bad_isize: Vec<u8> = Vec::new();
        bad_isize.extend_from_slice(&HELLO_GZ);
        let at_137__ = bad_isize.len() - 4;
        bad_isize[at_137__] = bad_isize[bad_isize.len() - 4] ^ 0x01;
        let crc_code: u64 = gzip_err_code(Error::ChecksumMismatch);
        assert_drains_then_err(&BAD_CRC_GZ, &hello, 5, 5, crc_code);
        assert_drains_then_err(&BAD_CRC_GZ, &hello, BAD_CRC_GZ.len() as u64, 5, crc_code);
        assert_drains_then_err(&bad_isize, &hello, 5, 5, crc_code);
        assert_drains_then_err(&bad_isize, &hello, bad_isize.len() as u64, 5, crc_code);
        // Member whose trailer fails inside push_bounded itself.
        let big: Vec<u8> = make_pattern(1_024, 13);
        let mut big_bad_crc: Vec<u8> = stored_blocks_gz(&big, 1_024);
        let at_138__ = big_bad_crc.len() - 8;
        big_bad_crc[at_138__] = big_bad_crc[big_bad_crc.len() - 8] ^ 0x80;
        let mut big_bad_isize: Vec<u8> = stored_blocks_gz(&big, 1_024);
        let at_139__ = big_bad_isize.len() - 4;
        big_bad_isize[at_139__] = big_bad_isize[big_bad_isize.len() - 4] ^ 0x04;
        assert_drains_then_err(&big_bad_crc, &big, big_bad_crc.len() as u64, 5, crc_code);
        assert_drains_then_err(
            &big_bad_isize,
            &big,
            big_bad_isize.len() as u64,
            5,
            crc_code,
        );
        // Feeding valid bytes while draining a stored error preserves input-consumption without decoding them.
        let mut dec = Decoder::new();
        let mut out: Vec<u8> = Vec::new();
        let (u0, m0) = dec.push_bounded(&big_bad_crc, 5, &mut out)?;
        assert!(u0 == big_bad_crc.len() as u64 && m0 == 5);
        let (u1, m1) = dec.push_bounded(&HELLO_GZ, 5, &mut out)?;
        assert!(u1 == HELLO_GZ.len() as u64 && m1 == 5);
        // Unbounded finish still delivers every remaining byte before returning ChecksumMismatch.
        let fin_code: u64 = match 'try_140: {
            let _ = match dec.finish(&mut out) {
                Ok(v) => v,
                Err(e) => break 'try_140 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(e) => gzip_err_code(e),
        };
        assert_eq!(fin_code, crc_code);
        assert_eq!(out.len() as u64, big.len() as u64);
        assert!(&out == &big);
        // Reader also drains every valid byte before surfacing ChecksumMismatch.
        {
            let _layer_144 = rt::sys::SystemFs::provide();
            let _layer_145 = rt::sys::SystemEnv::provide();

            let dir = rt::TempDir::with_prefix("gzip-crc")?;
            let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
            let dir = &mut *dir_scope;
            let path: Str = rt::path::join(&rt::TempDir::path(dir), "bad.gz");
            let mut bytes: Vec<u8> = Vec::new();
            bytes.extend_from_slice(&BAD_CRC_GZ);
            rt::sys::fs::write(&path.clone(), &bytes)?;
            let fd = rt::os::open(&path, 0, 0)?;
            let end_141__ = {
                let mut reader = Reader::open(fd);
                let mut got: Vec<u8> = Vec::new();
                let rcode: u64 = match 'try_142: {
                    loop {
                        match match reader.next(&mut got, 5) {
                            Ok(v) => v,
                            Err(e) => break 'try_142 Err(e),
                        } {
                            Some(n) => {
                                assert!(n > 0 && n <= 5);
                            }
                            None => break,
                        }
                    }
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(rt::OneOf2::A(Errno { .. })) => 99,
                    Err(rt::OneOf2::B(e)) => gzip_err_code(e),
                };
                assert_eq!(rcode, crc_code);
                assert!(&got == &hello);
                Ok(())
            };
            rt::os::close_quiet(fd);
            end_141__
        }
    });
}

#[test]
fn gzip_multi_member_late_errors_outputtoolarge_and_truncated_drain_pending_bytes_first() {
    rt::testing::check(|| {
        let crc_code: u64 = gzip_err_code(Error::ChecksumMismatch);
        let trunc_code: u64 = gzip_err_code(Error::Truncated);
        let large_code: u64 = gzip_err_code(Error::OutputTooLarge);
        let hello: Vec<u8> = "hello world\n".as_bytes().to_vec();
        // Member 1 bad CRC + Member 2 valid: deliver member 1, stop before member 2.
        let mut bad_first: Vec<u8> = Vec::new();
        bad_first.extend_from_slice(&BAD_CRC_GZ);
        bad_first.extend_from_slice(&HELLO_GZ);
        assert_drains_then_err(&bad_first, &hello, 5, 5, crc_code);
        // Member 1 valid + Member 2 bad CRC (and bad ISIZE): deliver both prefixes, then fail.
        let both_want: Vec<u8> = "hello world\nhello world\n".as_bytes().to_vec();
        let mut bad_second_crc: Vec<u8> = Vec::new();
        bad_second_crc.extend_from_slice(&HELLO_GZ);
        bad_second_crc.extend_from_slice(&BAD_CRC_GZ);
        assert_drains_then_err(&bad_second_crc, &both_want, 5, 5, crc_code);
        let mut bad_second_isize: Vec<u8> = Vec::new();
        bad_second_isize.extend_from_slice(&HELLO_GZ);
        bad_second_isize.extend_from_slice(&HELLO_GZ);
        let at_146__ = bad_second_isize.len() - 4;
        bad_second_isize[at_146__] = bad_second_isize[bad_second_isize.len() - 4] ^ 0x02;
        assert_drains_then_err(&bad_second_isize, &both_want, 5, 5, crc_code);
        // OutputTooLarge: never emit past max_out, drain decoded bytes within max_out, then fail.
        let two_blocks_raw: Vec<u8> = make_pattern(2_000, 41);
        let two_blocks_gz: Vec<u8> = stored_blocks_gz(&two_blocks_raw, 1_000);
        let mut cap_dec = Decoder::with_options(Options { max_out: 1_000 });
        let mut cap_out: Vec<u8> = Vec::new();
        let mut cap_err: u64 = 0;
        let (cu, cm) = cap_dec.push_bounded(&two_blocks_gz, 100, &mut cap_out)?;
        assert!(cu == two_blocks_gz.len() as u64 && cm == 100);
        while cap_err == 0 {
            let step_res: i64 = match 'try_148: {
                let (_, made) =
                    match cap_dec.push_bounded(&(&two_blocks_gz)[..0], 100, &mut cap_out) {
                        Ok(v) => v,
                        Err(e) => break 'try_148 Err(e),
                    };
                Ok(made as i64)
            } {
                Ok(v) => v,
                Err(e) => -(gzip_err_code(e) as i64),
            };
            if step_res < 0 {
                cap_err = (-step_res) as u64;
                break;
            }
            if step_res == 0 {
                break;
            }
        }
        assert_eq!(cap_err, large_code);
        assert_eq!(cap_out.len() as u64, 1_000);
        assert!(&cap_out == &(&two_blocks_raw)[..1_000]);
        assert_eq!(
            push_err_code(&mut cap_dec, &HELLO_GZ, 100, &mut cap_out),
            large_code
        );
        assert_eq!(
            finish_bounded_err_code(&mut cap_dec, 100, &mut cap_out),
            large_code
        );
        // Exact max_out match succeeds cleanly.
        let exact_raw: Vec<u8> = make_pattern(1_000, 61);
        let exact_gz: Vec<u8> = stored_blocks_gz(&exact_raw, 1_000);
        let mut exact_dec = Decoder::with_options(Options { max_out: 1_000 });
        let mut exact_out: Vec<u8> = Vec::new();
        let _ = exact_dec.push_bounded(&exact_gz, 100, &mut exact_out)?;
        assert_eq!(exact_dec.finish(&mut exact_out)?, 1_000);
        assert!(&exact_out == &exact_raw);
        // Truncated: drain all decoded bytes before surfacing Truncated on bounded finish.
        assert_drains_then_err(&TRUNC_GZ, &hello, 5, 5, trunc_code);
        let mut big_trunc: Vec<u8> = stored_blocks_gz(&exact_raw, 1_000);
        big_trunc.truncate(big_trunc.len() - 3);
        assert_drains_then_err(
            &big_trunc,
            &exact_raw,
            big_trunc.len() as u64,
            100,
            trunc_code,
        );
        let mut empty_dec = Decoder::new();
        let mut empty_out: Vec<u8> = Vec::new();
        assert_eq!(
            finish_bounded_err_code(&mut empty_dec, 5, &mut empty_out),
            trunc_code
        );
        assert_eq!(empty_out.len() as u64, 0);
        Ok(())
    });
}

pub(crate) fn stream_decode_chunks(wire: &[u8], chunk: u64) -> Result<Vec<u8>, Error> {
    match 'try_149: {
        let mut dec = Decoder::new();
        let mut out: Vec<u8> = Vec::new();
        let mut pos: u64 = 0;
        while pos < wire.len() as u64 {
            let end: u64 = if pos + chunk < wire.len() as u64 {
                pos + chunk
            } else {
                wire.len() as u64
            };
            let _ = match dec.push_bounded(&wire[pos as usize..end as usize], 1_024, &mut out) {
                Ok(v) => v,
                Err(e) => break 'try_149 Err(e),
            };
            pos = end;
        }
        let _ = match dec.finish(&mut out) {
            Ok(v) => v,
            Err(e) => break 'try_149 Err(e),
        };
        Ok(Ok(out))
    } {
        Ok(v) => v,
        Err(e) => Err(e),
    }
}

pub(crate) fn assert_both_corrupt(wire: &[u8]) {
    let one_shot: Result<Vec<u8>, Error> = match 'try_151: {
        Ok(Ok(match decompress(wire, DEFAULT_MAX_OUT) {
            Ok(v) => v,
            Err(e) => break 'try_151 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(e) => Err(e),
    };
    assert!(matches!(one_shot, Err(Error::Corrupt)));
    assert!(matches!(stream_decode_chunks(wire, 3), Err(Error::Corrupt)));
}

pub(crate) fn gzip_with_cl4(cl: [u8; 4]) -> Vec<u8> {
    let mut wire: Vec<u8> = Vec::new();
    append_gzip_header(&mut wire);
    let mut st = bits_put(&mut wire, 0, 0, 1 | (2u64 << 1u64), 3);
    st = bits_put(&mut wire, st.0, st.1, 0, 5);
    st = bits_put(&mut wire, st.0, st.1, 0, 5);
    st = bits_put(&mut wire, st.0, st.1, 0, 4);
    for &v in cl.iter() {
        st = bits_put(&mut wire, st.0, st.1, v as u64, 3);
    }
    bits_flush(&mut wire, st.0, st.1);
    for _ in 0u64..16 {
        wire.push(0);
    }
    wire
}

pub(crate) fn gzip_with_dyn(lit_lens: &[u8], dist_lens: &[u8], first_bit: u64) -> Vec<u8> {
    let mut wire: Vec<u8> = Vec::new();
    append_gzip_header(&mut wire);
    let head = dynamic_prefix(&mut wire, lit_lens, dist_lens);
    let body = bits_put(&mut wire, head.0, head.1, first_bit, 1);
    bits_flush(&mut wire, body.0, body.1);
    append_gzip_trailer(&mut wire, 0, 0);
    wire
}

pub(crate) fn assert_cl4_corrupt(cl: [u8; 4]) {
    let wire = gzip_with_cl4(cl);
    assert_both_corrupt(&wire);
}

pub(crate) fn assert_dyn_corrupt(lit_lens: &[u8], dist_lens: &[u8], first_bit: u64) {
    let wire = gzip_with_dyn(lit_lens, dist_lens, first_bit);
    assert_both_corrupt(&wire);
}

#[test]
fn streaming_gzip_and_one_shot_decompress_share_kraft_validation() {
    rt::testing::check(|| {
        // Code-length alphabet: empty, lone 1-bit, incomplete, and oversubscribed are all corrupt.
        assert_cl4_corrupt([0, 0, 0, 0]);
        assert_cl4_corrupt([1, 0, 0, 0]);
        assert_cl4_corrupt([2, 2, 0, 0]);
        assert_cl4_corrupt([1, 1, 1, 0]);
        // Literal/length alphabet: oversubscribed, incomplete, and lone 2-bit are all corrupt.
        let dist_empty: [u8; 1] = [0];
        let mut lit_over: Vec<u8> = vec![0; 257];
        lit_over[0] = 1;
        lit_over[1] = 1;
        lit_over[256] = 1;
        assert_dyn_corrupt(&lit_over, &dist_empty, 0);
        let mut lit_under: Vec<u8> = vec![0; 257];
        lit_under[0] = 2;
        lit_under[256] = 2;
        assert_dyn_corrupt(&lit_under, &dist_empty, 0);
        let mut lit_lone2: Vec<u8> = vec![0; 257];
        lit_lone2[256] = 2;
        assert_dyn_corrupt(&lit_lone2, &dist_empty, 0);
        // Distance alphabet: incomplete and oversubscribed are corrupt.
        let mut lit_lone1: Vec<u8> = vec![0; 257];
        lit_lone1[256] = 1;
        assert_dyn_corrupt(&lit_lone1, &[2, 2], 0);
        assert_dyn_corrupt(&lit_lone1, &[1, 1, 1], 0);
        // Valid lone 1-bit EOB with empty distance alphabet decodes empty; unassigned bit 1 fails.
        let ok_wire = gzip_with_dyn(&lit_lone1, &dist_empty, 0);
        assert_eq!(decompress(&ok_wire, DEFAULT_MAX_OUT)?.len() as u64, 0);
        let streamed = stream_decode_chunks(&ok_wire, 3);
        assert!(matches!(&streamed, Ok(v) if v.is_empty()));
        assert_dyn_corrupt(&lit_lone1, &dist_empty, 1);
        Ok(())
    });
}

#[test]
fn gzip_wave1_fast_inflate_direct_stored_multi_member_scratch_and_boundary_parity() {
    rt::testing::check(|| {
        // 1. Distance matrix: 1..32768 spanning copy_repeat_wild (1..31) and 64B unrolled (32..32768).
        let periods: [u64; 14] = [1, 2, 3, 5, 7, 13, 15, 16, 17, 31, 32, 33, 63, 64];
        let mut dist_plain: Vec<u8> = Vec::<u8>::with_capacity(100_000);
        for pi in 0u64..14 {
            let per: u64 = periods[pi as usize];
            for j in 0u64..2_048 {
                dist_plain.push((((j % per) * 19 + pi * 13 + 3) & 0xff) as u8);
            }
        }
        let far_seed: Vec<u8> = make_pattern(32_768, 101);
        dist_plain.extend_from_slice(&far_seed);
        dist_plain.extend_from_slice(&(&far_seed)[..2_048]);
        let dist_gz: Vec<u8> = compress(&dist_plain);
        assert!(&decompress(&dist_gz, dist_plain.len() as u64)? == &dist_plain);
        assert!(
            (match 'try_156: {
                match decompress(&dist_gz, dist_plain.len() as u64 - 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_156 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        let chunks: [u64; 6] = [1, 3, 7, 64, 4_096, 16_384];
        for ci in 0u64..6 {
            let mut dec = Decoder::new();
            let mut out: Vec<u8> = Vec::<u8>::with_capacity(dist_plain.len());
            let mut at: u64 = 0;
            let step: u64 = chunks[ci as usize];
            while at < dist_gz.len() as u64 {
                let end: u64 = (at + step).min(dist_gz.len() as u64);
                let (u, _) =
                    dec.push_bounded(&(&dist_gz)[at as usize..end as usize], 0, &mut out)?;
                at += u;
            }
            assert_eq!(dec.finish(&mut out)?, dist_plain.len() as u64);
            assert!(&out == &dist_plain);
        }
        // 2. Direct stored path across WINDOW (32 KiB), EMIT_HIGH (64 KiB), and WINDOW + EMIT_HIGH,
        // plus deferred compact and #2474 late error draining mid-chunk.
        let st_plain: Vec<u8> = make_pattern(180_000, 42);
        let st_gz: Vec<u8> = stored_blocks_gz(&st_plain, 65_535);
        for ci in 0u64..6 {
            let mut dec = Decoder::new();
            let mut out: Vec<u8> = Vec::<u8>::with_capacity(st_plain.len());
            let mut at: u64 = 0;
            let ch: u64 = chunks[ci as usize];
            while at < st_gz.len() as u64 {
                let end: u64 = (at + ch).min(st_gz.len() as u64);
                let (u, _) = dec.push_bounded(&(&st_gz)[at as usize..end as usize], 0, &mut out)?;
                assert!((dec.win.len() as u64) <= WINDOW + EMIT_HIGH);
                at += u;
            }
            assert_eq!(dec.finish(&mut out)?, st_plain.len() as u64);
            assert!(&out == &st_plain);
        }
        let last_i: u64 = st_gz.len() as u64 - 6;
        let mut bad_st: Vec<u8> = Vec::<u8>::with_capacity(st_gz.len());
        bad_st.extend_from_slice(&(&st_gz)[..last_i as usize]);
        bad_st.push(st_gz[last_i as usize] ^ 0x55);
        bad_st.extend_from_slice(&(&st_gz)[(last_i + 1) as usize..st_gz.len()]);
        assert_drains_then_err(
            &bad_st,
            &st_plain,
            50_000,
            65_536,
            gzip_err_code(Error::ChecksumMismatch),
        );
        assert_drains_then_err(
            &bad_st,
            &st_plain,
            50_000,
            4_096,
            gzip_err_code(Error::ChecksumMismatch),
        );
        // stored_direct hitting max_out mid-chunk drains exactly max_out before OutputTooLarge.
        let mut cap_dec = Decoder::with_options(Options { max_out: 70_000 });
        let mut cap_out: Vec<u8> = Vec::new();
        let mut cap_at: u64 = 0;
        let mut cap_hit: u64 = 0;
        while cap_at < st_gz.len() as u64 && cap_hit == 0 {
            let end: u64 = (cap_at + 50_000).min(st_gz.len() as u64);
            let c: u64 = push_err_code(
                &mut cap_dec,
                &(&st_gz)[cap_at as usize..end as usize],
                0,
                &mut cap_out,
            );
            if c != 0 {
                cap_hit = c;
            } else {
                cap_at = end;
            }
        }
        if cap_hit == 0 {
            cap_hit = finish_bounded_err_code(&mut cap_dec, 0, &mut cap_out);
        }
        assert_eq!(cap_hit, gzip_err_code(Error::OutputTooLarge));
        assert!(cap_out.len() <= 70_000 && &cap_out == &(&st_plain)[..cap_out.len()]);
        // 3. Fast-loop max_out headroom boundary (around 266 bytes) + compress small/boundary sizes.
        let sizes: [u64; 12] = [0, 1, 3, 4, 256, 265, 266, 267, 512, 1_024, 1_025, 4_096];
        for si in 0u64..12 {
            let n: u64 = sizes[si as usize];
            let p: Vec<u8> = make_pattern(n, 200 + si);
            let gz: Vec<u8> = compress(&p);
            assert!(&decompress(&gz, n)? == &p);
            if n > 0 {
                assert!(
                    (match 'try_163: {
                        match decompress(&gz, n - 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_163 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(Error::OutputTooLarge) => true,
                        Err(e) => return Err(e.into()),
                    })
                );
                let mut dec = Decoder::with_options(Options { max_out: n });
                let mut out: Vec<u8> = Vec::new();
                let _ = dec.push_bounded(&gz, 0, &mut out)?;
                assert!(dec.finish(&mut out)? == n && &out == &p);
                let mut dec_lo = Decoder::with_options(Options { max_out: n - 1 });
                let mut out_lo: Vec<u8> = Vec::new();
                let got_lo: u64 = match 'try_164: {
                    let _ = match dec_lo.push_bounded(&gz, 0, &mut out_lo) {
                        Ok(v) => v,
                        Err(e) => break 'try_164 Err(e),
                    };
                    let _ = match dec_lo.finish(&mut out_lo) {
                        Ok(v) => v,
                        Err(e) => break 'try_164 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(e) => gzip_err_code(e),
                };
                assert!(
                    got_lo == gzip_err_code(Error::OutputTooLarge)
                        && (out_lo.len() as u64) <= n - 1
                        && &out_lo == &(&p)[..out_lo.len()]
                );
            }
        }
        // 4. Multi-member likely_multi (> 4 KiB) with scratch reuse, headers, zero padding, and errors.
        let mut mm_wire: Vec<u8> = Vec::new();
        let mut mm_want: Vec<u8> = Vec::new();
        for mi in 0u64..120 {
            let part: Vec<u8> = make_pattern(128, mi + 1);
            mm_want.extend_from_slice(&part);
            let bgz: Vec<u8> = compress(&part);
            if mi % 3 == 0 {
                let mut h: Vec<u8> = vec![0x1f, 0x8b, 0x08, 0x1e, 0, 0, 0, 0, 0, 0x03, 24, 0];
                for i in 0u64..24 {
                    h.push(((i * 7 + mi) & 0xff) as u8);
                }
                for i in 0u64..16 {
                    h.push((65 + ((i + mi) % 26)) as u8);
                }
                h.push(0);
                for i in 0u64..20 {
                    h.push((97 + ((i + mi) % 26)) as u8);
                }
                h.push(0);
                let hc: u32 = rt::hash::crc32(&h);
                h.push((hc & 0xff) as u8);
                h.push(((hc >> 8u32) & 0xff) as u8);
                mm_wire.extend_from_slice(&h);
                mm_wire.extend_from_slice(&(&bgz)[10..bgz.len()]);
            } else if mi % 3 == 1 {
                mm_wire.extend_from_slice(&[0x1f, 0x8b, 0x08, 0x0c, 0, 0, 0, 0, 0, 0x03, 8, 0]);
                for i in 0u64..8 {
                    mm_wire.push(i as u8);
                }
                mm_wire.extend_from_slice(b"item.dat\x00");
                mm_wire.extend_from_slice(&(&bgz)[10..bgz.len()]);
            } else {
                mm_wire.extend_from_slice(&bgz);
            }
            if mi % 10 == 0 {
                mm_wire.push(0);
                mm_wire.push(0);
            }
        }
        assert!(mm_wire.len() > 4_096);
        let mut pref_out: Vec<u8> = vec![0x99, 0x88, 0x77];
        assert_eq!(
            decompress_into(&mm_wire, mm_want.len() as u64, &mut pref_out)?,
            mm_want.len() as u64
        );
        assert!(&(&pref_out)[3..pref_out.len()] == &mm_want);
        pref_out.truncate(3);
        assert!(
            (match 'try_170: {
                match decompress_into(&mm_wire, mm_want.len() as u64 - 1, &mut pref_out) {
                    Ok(v) => v,
                    Err(e) => break 'try_170 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(pref_out.len() == 3 && pref_out[0] == 0x99 && pref_out[2] == 0x77);
        let mchunks: [u64; 5] = [1, 3, 7, 64, 256];
        for ci in 0u64..5 {
            match stream_decode_chunks(&mm_wire, mchunks[ci as usize]) {
                Ok(v) => {
                    assert!(&v == &mm_want);
                }
                Err(_) => {
                    assert!(false);
                }
            }
        }
        // 5. Long header (> 1 KiB FNAME/FCOMMENT/FEXTRA), bad FHCRC, and byte-by-byte truncation parity.
        let tiny: Vec<u8> = make_pattern(37, 77);
        let tiny_gz: Vec<u8> = compress(&tiny);
        let mut long_hdr: Vec<u8> = vec![0x1f, 0x8b, 0x08, 0x1e, 0, 0, 0, 0, 0, 0x03, 0x00, 0x08];
        for i in 0u64..2_048 {
            long_hdr.push((i & 0xff) as u8);
        }
        for _i in 0u64..1_500 {
            long_hdr.push(b'F');
        }
        long_hdr.push(0);
        for _i in 0u64..1_200 {
            long_hdr.push(b'C');
        }
        long_hdr.push(0);
        let lhc: u32 = rt::hash::crc32(&long_hdr);
        long_hdr.push((lhc & 0xff) as u8);
        long_hdr.push(((lhc >> 8u32) & 0xff) as u8);
        long_hdr.extend_from_slice(&(&tiny_gz)[10..tiny_gz.len()]);
        assert!(&decompress(&long_hdr, 37)? == &tiny);
        match stream_decode_chunks(&long_hdr, 311) {
            Ok(v) => {
                assert!(&v == &tiny);
            }
            Err(_) => {
                assert!(false);
            }
        }
        let mut small_hdr: Vec<u8> = vec![
            0x1f, 0x8b, 0x08, 0x1e, 0, 0, 0, 0, 0, 0x03, 4, 0, 1, 2, 3, 4,
        ];
        small_hdr.extend_from_slice(b"a.txt\x00note\x00");
        let shc: u32 = rt::hash::crc32(&small_hdr);
        small_hdr.push((shc & 0xff) as u8);
        small_hdr.push(((shc >> 8u32) & 0xff) as u8);
        small_hdr.extend_from_slice(&(&tiny_gz)[10..tiny_gz.len()]);
        let mut bad_hdr: Vec<u8> = Vec::<u8>::with_capacity(small_hdr.len());
        bad_hdr.extend_from_slice(&(&small_hdr)[..27]);
        bad_hdr.push(small_hdr[27] ^ 0x01);
        bad_hdr.extend_from_slice(&(&small_hdr)[28..small_hdr.len()]);
        assert!(
            (match 'try_175: {
                match decompress(&bad_hdr, 37) {
                    Ok(v) => v,
                    Err(e) => break 'try_175 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::ChecksumMismatch) => true,
                Err(e) => return Err(e.into()),
            })
        );
        for ci in 0u64..4 {
            match stream_decode_chunks(&bad_hdr, mchunks[ci as usize]) {
                Err(Error::ChecksumMismatch) => {}
                _ => {
                    assert!(false);
                }
            }
        }
        // Truncate header-rich member at every byte: one-shot and streaming (1B & full) must yield Truncated.
        for cut in 0u64..small_hdr.len() as u64 {
            let sl = &(&small_hdr)[..cut as usize];
            let r_one: u64 = match 'try_178: {
                let _ = match decompress(sl, 1_024) {
                    Ok(v) => v,
                    Err(e) => break 'try_178 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(e) => gzip_err_code(e),
            };
            assert_eq!(r_one, gzip_err_code(Error::Truncated));
            match stream_decode_chunks(sl, 1) {
                Err(Error::Truncated) => {}
                _ => {
                    assert!(false);
                }
            }
            match stream_decode_chunks(sl, small_hdr.len() as u64) {
                Err(Error::Truncated) => {}
                _ => {
                    assert!(false);
                }
            }
        }
        Ok(())
    });
}

#[test]
fn gzip_wave2_fixed_const_multi_member_fast_paths_and_stored_ring_parity() {
    rt::testing::check(|| {
        // 1. Multi-member stored/fixed streams (> 4 KiB wire) exercise decompress_multi_rest,
        //    flg == 0 vs flg != 0 + FHCRC (including 32..63 B headers), trailer errors, and 0-padding
        //    (fixed-first try_fixed_first_stack and reserved codes are covered explicitly below).
        let mut mm_wire: Vec<u8> = Vec::new();
        let mut mm_want: Vec<u8> = Vec::new();
        for mi in 0u64..80 {
            let body_len: u64 = 40 + (mi % 90);
            let mut raw: Vec<u8> = make_pattern(body_len, mi * 7 + 3);
            // Append a short RLE run to cover inline dist == 1 && length <= 32.
            for _r in 0u64..(4 + (mi % 16)) {
                raw.push(0x2e);
            }
            mm_want.extend_from_slice(&raw);
            let m_gz: Vec<u8> = if mi % 5 == 0 {
                // Single-block stored member (tag == 1).
                stored_blocks_gz(&raw, 65_535)
            } else if mi % 7 == 0 {
                // Header-rich member with ~50-byte header (hits 32..63 B FHCRC seam).
                let plain: Vec<u8> = compress(&raw);
                let mut h: Vec<u8> = vec![0x1f, 0x8b, 0x08, 0x1e, 0, 0, 0, 0, 0, 0x03, 8, 0];
                h.extend_from_slice(b"EX012345");
                h.extend_from_slice(b"rec_file_name.txt\x00");
                h.extend_from_slice(b"header comment\x00");
                let hc: u32 = rt::hash::crc32(&h);
                h.push((hc & 0xff) as u8);
                h.push(((hc >> 8u32) & 0xff) as u8);
                h.extend_from_slice(&(&plain)[10..plain.len()]);
                h
            } else {
                compress(&raw)
            };
            mm_wire.extend_from_slice(&m_gz);
            if mi % 11 == 0 {
                mm_wire.push(0);
                mm_wire.push(0);
                mm_wire.push(0);
            }
        }
        assert!(mm_wire.len() > 4_096);
        let mut pref: Vec<u8> = vec![0xaa, 0xbb];
        assert_eq!(
            decompress_into(&mm_wire, mm_want.len() as u64, &mut pref)?,
            mm_want.len() as u64
        );
        assert!(&(&pref)[2..pref.len()] == &mm_want);
        // Exact tight max_out - 1 refuses and preserves prefix.
        pref.truncate(2);
        assert!(
            (match 'try_181: {
                match decompress_into(&mm_wire, mm_want.len() as u64 - 1, &mut pref) {
                    Ok(v) => v,
                    Err(e) => break 'try_181 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(pref.len() == 2 && pref[0] == 0xaa && pref[1] == 0xbb);
        // Tight max_out < 1_408 refuses and stays bounded.
        assert!(
            (match 'try_182: {
                match decompress_into(&mm_wire, 512, &mut pref) {
                    Ok(v) => v,
                    Err(e) => break 'try_182 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert_eq!(pref.len() as u64, 2);
        // Trailing zero-only padding after last member succeeds; trailing non-zero yields BadMagic / Truncated.
        let mut zp: Vec<u8> = Vec::<u8>::with_capacity(mm_wire.len() + 4);
        zp.extend_from_slice(&mm_wire);
        zp.push(0);
        zp.push(0);
        zp.push(0);
        zp.push(0);
        assert!(&decompress(&zp, mm_want.len() as u64)? == &mm_want);
        let mut bad_tail: Vec<u8> = Vec::<u8>::with_capacity(mm_wire.len() + 1);
        bad_tail.extend_from_slice(&mm_wire);
        bad_tail.push(0x42);
        assert!(
            (match 'try_183: {
                let _ = match decompress(&bad_tail, mm_want.len() as u64) {
                    Ok(v) => v,
                    Err(e) => break 'try_183 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::BadMagic) => true,
                Err(e) => return Err(e.into()),
            })
        );
        let mut trunc_tail: Vec<u8> = Vec::<u8>::with_capacity(mm_wire.len() + 1);
        trunc_tail.extend_from_slice(&mm_wire);
        trunc_tail.push(0x1f);
        assert!(
            (match 'try_184: {
                let _ = match decompress(&trunc_tail, mm_want.len() as u64) {
                    Ok(v) => v,
                    Err(e) => break 'try_184 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Truncated) => true,
                Err(e) => return Err(e.into()),
            })
        );
        // Corrupt trailer CRC and ISIZE on the last fixed member.
        let mut bad_crc: Vec<u8> = Vec::<u8>::with_capacity(mm_wire.len());
        bad_crc.extend_from_slice(&(&mm_wire)[..mm_wire.len() - 6]);
        bad_crc.push(mm_wire[mm_wire.len() - 6] ^ 0x01);
        bad_crc.extend_from_slice(&(&mm_wire)[mm_wire.len() - 5..mm_wire.len()]);
        assert!(
            (match 'try_185: {
                let _ = match decompress(&bad_crc, mm_want.len() as u64) {
                    Ok(v) => v,
                    Err(e) => break 'try_185 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::ChecksumMismatch) => true,
                Err(e) => return Err(e.into()),
            })
        );
        let mut bad_isize: Vec<u8> = Vec::<u8>::with_capacity(mm_wire.len());
        bad_isize.extend_from_slice(&(&mm_wire)[..mm_wire.len() - 1]);
        bad_isize.push(mm_wire[mm_wire.len() - 1] ^ 0x01);
        assert!(
            (match 'try_186: {
                let _ = match decompress(&bad_isize, mm_want.len() as u64) {
                    Ok(v) => v,
                    Err(e) => break 'try_186 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::ChecksumMismatch) => true,
                Err(e) => return Err(e.into()),
            })
        );
        // 2. Stored-block streaming ring wrap + split stored block headers across all 1..=4 seams
        //    (unbounded .StoredLen and max_step_out-staged 5-byte bridge), followed by a compressed
        //    block whose back-reference crosses the ring wrap point.
        let big_stored: Vec<u8> = make_pattern(150_000, 53);
        let bs_gz: Vec<u8> = stored_blocks_gz(&big_stored, 20_000);
        // Fixed chunk sizes wrapping the 32 KiB ring (explicit header splits 1..=4 follow below).
        let cszs: [u64; 6] = [16_384, 20_001, 20_002, 20_003, 20_004, 10_000];
        for ci in 0u64..6 {
            let mut dec = Decoder::new();
            let mut out: Vec<u8> = Vec::new();
            let mut off: u64 = 0;
            let step: u64 = cszs[ci as usize];
            while off < bs_gz.len() as u64 {
                let take: u64 = step.min(bs_gz.len() as u64 - off);
                let (_, _) =
                    dec.push_bounded(&(&bs_gz)[off as usize..(off + take) as usize], 0, &mut out)?;
                assert!((dec.win.len() as u64) <= WINDOW + EMIT_HIGH);
                off += take;
            }
            let _ = dec.finish(&mut out)?;
            assert!(&out == &big_stored);
        }
        // Single-member stored fast path (tag == 1) exact and bad-CRC parity.
        let st_raw: Vec<u8> = make_pattern(2_000, 91);
        let st_gz: Vec<u8> = stored_blocks_gz(&st_raw, 65_535);
        assert!(&decompress(&st_gz, 2_000)? == &st_raw);
        assert!(
            (match 'try_189: {
                let _ = match decompress(&st_gz, 1_999) {
                    Ok(v) => v,
                    Err(e) => break 'try_189 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        let mut st_bad: Vec<u8> = Vec::<u8>::with_capacity(st_gz.len());
        st_bad.extend_from_slice(&(&st_gz)[..st_gz.len() - 7]);
        st_bad.push(st_gz[st_gz.len() - 7] ^ 0x80);
        st_bad.extend_from_slice(&(&st_gz)[st_gz.len() - 6..st_gz.len()]);
        assert!(
            (match 'try_190: {
                let _ = match decompress(&st_bad, 2_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_190 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::ChecksumMismatch) => true,
                Err(e) => return Err(e.into()),
            })
        );
        // Stored ring -> compressed block transition (linearize_win): wrap 40 KiB stored, then fixed back-ref.
        let ring_raw: Vec<u8> = make_pattern(40_000, 17);
        let mut mixed: Vec<u8> = Vec::new();
        append_gzip_header(&mut mixed);
        mixed.push(0x00); // non-last stored, 40_000 bytes
        mixed.push((40_000u64 & 0xff) as u8);
        mixed.push((40_000u64 >> 8u64) as u8);
        let nl: u64 = 40_000 ^ 0xffff;
        mixed.push((nl & 0xff) as u8);
        mixed.push((nl >> 8u64) as u8);
        mixed.extend_from_slice(&ring_raw);
        // Final fixed block: match(len=10, dist=16385) crossing the ring wrap, then match(len=10, dist=32768), then EOB.
        let mut bp = bits_put(&mut mixed, 0, 0, 3, 3); // BFINAL=1, BTYPE=01 (fixed)
        let len10: u64 = crate::deflate::reverse_bits(8, 7) as u64; // sym 264 -> len 10, 0 extra
        let d28: u64 = crate::deflate::reverse_bits(28, 5) as u64; // DIST_BASE[28]=16385, 13 extra
        let d29: u64 = crate::deflate::reverse_bits(29, 5) as u64; // DIST_BASE[29]=24577, 13 extra
        bp = bits_put(&mut mixed, bp.0, bp.1, len10, 7);
        bp = bits_put(&mut mixed, bp.0, bp.1, d28, 5);
        bp = bits_put(&mut mixed, bp.0, bp.1, 0, 13);
        bp = bits_put(&mut mixed, bp.0, bp.1, len10, 7);
        bp = bits_put(&mut mixed, bp.0, bp.1, d29, 5);
        bp = bits_put(&mut mixed, bp.0, bp.1, 8_191, 13);
        bp = bits_put(&mut mixed, bp.0, bp.1, 0, 7); // EOB (sym 256)
        bits_flush(&mut mixed, bp.0, bp.1);
        let mut mixed_want: Vec<u8> = Vec::<u8>::with_capacity(40_020);
        mixed_want.extend_from_slice(&ring_raw);
        for _k in 0u64..10 {
            mixed_want.push(mixed_want[mixed_want.len() - 16_385]);
        }
        for _k in 0u64..10 {
            mixed_want.push(mixed_want[mixed_want.len() - 32_768]);
        }
        let mc: u32 = rt::hash::crc32(&mixed_want);
        mixed.push((mc & 0xff) as u8);
        mixed.push(((mc >> 8u32) & 0xff) as u8);
        mixed.push(((mc >> 16u32) & 0xff) as u8);
        mixed.push(((mc >> 24u32) & 0xff) as u8);
        let ml: u64 = mixed_want.len() as u64;
        mixed.push((ml & 0xff) as u8);
        mixed.push(((ml >> 8u64) & 0xff) as u8);
        mixed.push(((ml >> 16u64) & 0xff) as u8);
        mixed.push(((ml >> 24u64) & 0xff) as u8);
        let mut dec_m = Decoder::new();
        let mut out_m: Vec<u8> = Vec::new();
        let mut mo: u64 = 0;
        while mo < mixed.len() as u64 {
            let tk: u64 = (mixed.len() as u64 - mo).min(16_384);
            let (_, _) =
                dec_m.push_bounded(&(&mixed)[mo as usize..(mo + tk) as usize], 0, &mut out_m)?;
            mo += tk;
        }
        let _ = dec_m.finish(&mut out_m)?;
        assert!(&out_m == &mixed_want);
        assert!(&decompress(&mixed, mixed_want.len() as u64)? == &mixed_want);
        // Corrupt stored NLEN split across two pushes must fail Corrupt.
        let bad_st: Vec<u8> = vec![
            0x1f, 0x8b, 0x08, 0x00, 0, 0, 0, 0, 0, 0x03, 0x00, 0x01, 0x00, 0xfe, 0xff, 0x41, 0x01,
            0x04, 0x00, 0x00, 0x00, 1, 2, 3, 4,
        ];
        let mut dec_bs = Decoder::new();
        let mut out_bs: Vec<u8> = Vec::new();
        let (_, _) = dec_bs.push_bounded(&(&bad_st)[..18], 0, &mut out_bs)?;
        assert!(&out_bs == b"A");
        assert_eq!(
            push_err_code(&mut dec_bs, &(&bad_st)[18..bad_st.len()], 0, &mut out_bs),
            gzip_err_code(Error::Corrupt)
        );
        // max_step_out-staged 5-byte stored-header bridge falls through on corrupt NLEN.
        let mut dec_bs_bridge = Decoder::new();
        let mut out_bs_bridge: Vec<u8> = Vec::new();
        let (_, _) = dec_bs_bridge.push_bounded(&(&bad_st)[..18], 1, &mut out_bs_bridge)?;
        assert_eq!(dec_bs_bridge.staged_input(), 2);
        assert!(&out_bs_bridge == b"A");
        assert_eq!(
            push_err_code(
                &mut dec_bs_bridge,
                &(&bad_st)[18..bad_st.len()],
                0,
                &mut out_bs_bridge
            ),
            gzip_err_code(Error::Corrupt)
        );
        // Corrupt 49-byte FHCRC header inside multi-member stream fails ChecksumMismatch.
        let mut bh: Vec<u8> = vec![0x1f, 0x8b, 0x08, 0x1e, 0, 0, 0, 0, 0, 0x03, 8, 0];
        bh.extend_from_slice(b"EX012345rec_file_name.txt\x00header comment\x00");
        assert!(bh.len() >= 32 && bh.len() < 64);
        let bhc: u32 = rt::hash::crc32(&bh) ^ 0x00ff;
        bh.push((bhc & 0xff) as u8);
        bh.push(((bhc >> 8u32) & 0xff) as u8);
        bh.extend_from_slice(&HELLO_GZ[10..HELLO_GZ.len()]);
        assert!(
            (match 'try_194: {
                let _ = match decompress(&bh, 64) {
                    Ok(v) => v,
                    Err(e) => break 'try_194 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::ChecksumMismatch) => true,
                Err(e) => return Err(e.into()),
            })
        );
        // Stored-header splits across the block-1 header (20_015..20_020): unbounded .StoredLen and
        // the max_step_out-staged 5-byte stored-header bridge.
        let splits: [u64; 4] = [20_016, 20_017, 20_018, 20_019];
        for si in 0u64..4 {
            let cut: u64 = splits[si as usize];
            let mut dec_sp = Decoder::new();
            let mut out_sp: Vec<u8> = Vec::new();
            let (u0, _) = dec_sp.push_bounded(&(&bs_gz)[..cut as usize], 0, &mut out_sp)?;
            assert_eq!(u0, cut);
            assert_eq!(dec_sp.staged_input(), 0);
            let (u1, _) =
                dec_sp.push_bounded(&(&bs_gz)[cut as usize..bs_gz.len()], 0, &mut out_sp)?;
            assert_eq!(u1, bs_gz.len() as u64 - cut);
            let _ = dec_sp.finish(&mut out_sp)?;
            assert!(&out_sp == &big_stored);
            let mut dec_br = Decoder::new();
            let mut out_br: Vec<u8> = Vec::new();
            let (u0_b, m0_b) =
                dec_br.push_bounded(&(&bs_gz)[..cut as usize], 20_000, &mut out_br)?;
            assert_eq!(u0_b, cut);
            assert_eq!(m0_b, 20_000);
            assert_eq!(dec_br.staged_input(), cut - 20_015);
            let (u1_b, _) =
                dec_br.push_bounded(&(&bs_gz)[cut as usize..bs_gz.len()], 0, &mut out_br)?;
            assert_eq!(u1_b, bs_gz.len() as u64 - cut);
            let _ = dec_br.finish(&mut out_br)?;
            assert!(&out_br == &big_stored);
        }
        // 3. Empty-chunk push must keep draining pending output after staged input is exhausted.
        let ep_raw: Vec<u8> = make_pattern(1_000, 131);
        let ep_gz: Vec<u8> = stored_blocks_gz(&ep_raw, 65_535);
        let mut ep_dec = Decoder::new();
        let mut ep_out: Vec<u8> = Vec::new();
        let (ep_in0, ep_m0) = ep_dec.push_bounded(&ep_gz, 100, &mut ep_out)?;
        assert!(ep_in0 == ep_gz.len() as u64 && ep_m0 == 100);
        let mut ep_deliveries: u64 = 1;
        for _k in 0u64..9 {
            let (ei, em) = ep_dec.push_bounded(b"", 100, &mut ep_out)?;
            assert!(ei == 0 && em == 100);
            if ep_deliveries == 1 {
                assert_eq!(ep_dec.staged_input(), 0);
            }
            ep_deliveries += 1;
        }
        assert_eq!(ep_deliveries, 10);
        let (ep_in_end, ep_m_end) = ep_dec.push_bounded(b"", 100, &mut ep_out)?;
        assert!(ep_in_end == 0 && ep_m_end == 0);
        assert!(ep_dec.finish_bounded(0, &mut ep_out)? == 0 && ep_dec.is_finished());
        assert!(&ep_out == &ep_raw);
        // Unlimited empty drain (max_step_out = 0) delivers all 800 remaining pending bytes at once.
        let mut ep_dec2 = Decoder::new();
        let mut ep_out2: Vec<u8> = Vec::new();
        let (ei20, em20) = ep_dec2.push_bounded(&ep_gz, 100, &mut ep_out2)?;
        assert!(ei20 == ep_gz.len() as u64 && em20 == 100);
        let (ei21, em21) = ep_dec2.push_bounded(b"", 100, &mut ep_out2)?;
        assert!(ei21 == 0 && em21 == 100 && ep_dec2.staged_input() == 0);
        let (ei22, em22) = ep_dec2.push_bounded(b"", 0, &mut ep_out2)?;
        assert!(ei22 == 0 && em22 == 800);
        assert!(ep_dec2.finish_bounded(0, &mut ep_out2)? == 0 && ep_dec2.is_finished());
        assert!(&ep_out2 == &ep_raw);
        // Pending bytes drain completely on empty pushes before surfacing ChecksumMismatch (#2474).
        let mut ep_bad: Vec<u8> = Vec::new();
        ep_bad.extend_from_slice(&ep_gz);
        let at_197__ = ep_bad.len() - 8;
        ep_bad[at_197__] = ep_bad[ep_bad.len() - 8] ^ 0x01;
        let mut ep_dec3 = Decoder::new();
        let mut ep_out3: Vec<u8> = Vec::new();
        let (ei30, em30) = ep_dec3.push_bounded(&ep_bad, 100, &mut ep_out3)?;
        assert!(ei30 == ep_bad.len() as u64 && em30 == 100);
        for _k in 0u64..9 {
            let (ei, em) = ep_dec3.push_bounded(b"", 100, &mut ep_out3)?;
            assert!(ei == 0 && em == 100);
        }
        assert!(
            (match 'try_199: {
                let _ = match ep_dec3.push_bounded(b"", 100, &mut ep_out3) {
                    Ok(v) => v,
                    Err(e) => break 'try_199 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::ChecksumMismatch) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(&ep_out3 == &ep_raw);
        // 4. Fixed-first multi-member stream (> 4 KiB wire, hint0 <= 1_024) exercises try_fixed_first_stack.
        let mut fm_wire: Vec<u8> = Vec::new();
        let mut fm_want: Vec<u8> = Vec::new();
        for fi in 0u64..60 {
            let ch: u8 = (0x30 + (fi % 40)) as u8;
            let fg: Vec<u8> = literal_gz(64, ch);
            fm_wire.extend_from_slice(&fg);
            for _j in 0u64..64 {
                fm_want.push(ch);
            }
        }
        assert!(fm_wire.len() > 4_160 && (fm_wire[10] & 7) == 3);
        assert!(&decompress(&fm_wire, fm_want.len() as u64)? == &fm_want);
        assert!(
            (match 'try_202: {
                let _ = match decompress(&fm_wire, 1_408) {
                    Ok(v) => v,
                    Err(e) => break 'try_202 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(
            (match 'try_203: {
                let _ = match decompress(&fm_wire, 1_409) {
                    Ok(v) => v,
                    Err(e) => break 'try_203 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        // 5. Exact max_out == 1_408 precedence: 1_409 'A' literals + sym 257 (len 3) + reserved dist 30,
        //    zero-padded past 4_110 B so likely_multi == true and hint0 == 0.
        let lit_cap_a: u64 = crate::deflate::reverse_bits(48 + 0x41, 8) as u64;
        let sym_257: u64 = crate::deflate::reverse_bits(1, 7) as u64;
        let dist_30: u64 = crate::deflate::reverse_bits(30, 5) as u64;
        let dist_31: u64 = crate::deflate::reverse_bits(31, 5) as u64;
        let mut prec_gz: Vec<u8> = Vec::new();
        append_gzip_header(&mut prec_gz);
        let mut pbp = bits_put(&mut prec_gz, 0, 0, 3, 3);
        for _i in 0u64..1_409 {
            pbp = bits_put(&mut prec_gz, pbp.0, pbp.1, lit_cap_a, 8);
        }
        pbp = bits_put(&mut prec_gz, pbp.0, pbp.1, sym_257, 7);
        pbp = bits_put(&mut prec_gz, pbp.0, pbp.1, dist_30, 5);
        pbp = bits_put(&mut prec_gz, pbp.0, pbp.1, 0, 7);
        bits_flush(&mut prec_gz, pbp.0, pbp.1);
        while prec_gz.len() < 4_200 {
            prec_gz.push(0);
        }
        assert!(prec_gz.len() > 4_110 && (prec_gz[10] & 7) == 3);
        let mut prec_out: Vec<u8> = vec![0x55];
        assert!(
            (match 'try_206: {
                let _ = match decompress_into(&prec_gz, 1_408, &mut prec_out) {
                    Ok(v) => v,
                    Err(e) => break 'try_206 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(prec_out.len() == 1 && prec_out[0] == 0x55);
        assert!(
            (match 'try_207: {
                let _ = match decompress_into(&prec_gz, 2_000, &mut prec_out) {
                    Ok(v) => v,
                    Err(e) => break 'try_207 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Corrupt) => true,
                Err(e) => return Err(e.into()),
            })
        );
        assert!(prec_out.len() == 1 && prec_out[0] == 0x55);
        // 6. Reserved fixed-Huffman literal (286, 287) and distance (30, 31) codes fail Corrupt on both
        //    tiny (slow walker / deflate) and > 4 KiB zero-padded (try_fixed_first_stack) inputs.
        let res_lits: [u64; 2] = [
            crate::deflate::reverse_bits(198, 8) as u64,
            crate::deflate::reverse_bits(199, 8) as u64,
        ];
        for ri in 0u64..4 {
            let mut rv: Vec<u8> = Vec::new();
            append_gzip_header(&mut rv);
            let mut rbp = bits_put(&mut rv, 0, 0, 3, 3);
            if ri < 2 {
                rbp = bits_put(&mut rv, rbp.0, rbp.1, res_lits[ri as usize], 8);
            } else {
                rbp = bits_put(&mut rv, rbp.0, rbp.1, lit_cap_a, 8);
                rbp = bits_put(&mut rv, rbp.0, rbp.1, sym_257, 7);
                rbp = bits_put(
                    &mut rv,
                    rbp.0,
                    rbp.1,
                    if ri == 2 { dist_30 } else { dist_31 },
                    5,
                );
            }
            rbp = bits_put(&mut rv, rbp.0, rbp.1, 0, 7);
            bits_flush(&mut rv, rbp.0, rbp.1);
            for _z in 0u64..8 {
                rv.push(0);
            }
            assert!(
                (match 'try_210: {
                    let _ = match decompress(&rv, 64) {
                        Ok(v) => v,
                        Err(e) => break 'try_210 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(Error::Corrupt) => true,
                    Err(e) => return Err(e.into()),
                })
            );
            let mut rdec = Decoder::new();
            let mut rout: Vec<u8> = Vec::new();
            assert!(
                (match 'try_211: {
                    let _ = match rdec.push_bounded(&rv, 0, &mut rout) {
                        Ok(v) => v,
                        Err(e) => break 'try_211 Err(e),
                    };
                    let _ = match rdec.finish(&mut rout) {
                        Ok(v) => v,
                        Err(e) => break 'try_211 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(Error::Corrupt) => true,
                    Err(e) => return Err(e.into()),
                })
            );
            while rv.len() < 4_200 {
                rv.push(0);
            }
            assert!(
                (match 'try_213: {
                    let _ = match decompress(&rv, 4_096) {
                        Ok(v) => v,
                        Err(e) => break 'try_213 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(Error::Corrupt) => true,
                    Err(e) => return Err(e.into()),
                })
            );
        }
        // 7. Zip-bomb inflated multi-member fixed stream with huge claimed ISIZE is clamped cleanly.
        let bomb_want: [u8; 64] = [0x5a; 64];
        let bomb_m: Vec<u8> = compress(&bomb_want);
        let mut bomb: Vec<u8> = Vec::<u8>::with_capacity(5_000);
        for _i in 0u64..400 {
            bomb.extend_from_slice(&bomb_m);
        }
        // Corrupt final ISIZE to 0xffff_ffff and request max_out = 400 * 64 -> must refuse ChecksumMismatch without OOM.
        let blen: u64 = bomb.len() as u64;
        bomb.truncate((blen - 4) as usize);
        bomb.push(0xff);
        bomb.push(0xff);
        bomb.push(0xff);
        bomb.push(0xff);
        assert!(
            (match 'try_215: {
                let _ = match decompress(&bomb, 25_600) {
                    Ok(v) => v,
                    Err(e) => break 'try_215 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::ChecksumMismatch) => true,
                Err(e) => return Err(e.into()),
            })
        );
        // Tight max_out on first member of zip-bomb stream.
        assert!(
            (match 'try_216: {
                let _ = match decompress(&bomb, 32) {
                    Ok(v) => v,
                    Err(e) => break 'try_216 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::OutputTooLarge) => true,
                Err(e) => return Err(e.into()),
            })
        );
        Ok(())
    });
}

pub(crate) fn budget_gzip_compress_into(input: &[u8], out: &mut Vec<u8>) -> u64 {
    let _budget = AllocBudget::new(0);
    compress_into(input, out)
}

pub(crate) fn budget_gzip_compress_level_into(input: &[u8], level: u8, out: &mut Vec<u8>) -> u64 {
    let _budget = AllocBudget::new(0);
    compress_level_into(input, level, out)
}

pub(crate) fn budget_gzip_compress_with_scratch_into(
    input: &[u8],
    scratch: &mut crate::deflate::CompressScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let _budget = AllocBudget::new(0);
    compress_with_scratch_into(input, scratch, out)
}

pub(crate) fn budget_gzip_compress_level_with_scratch_into(
    input: &[u8],
    level: u8,
    scratch: &mut crate::deflate::CompressScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let _budget = AllocBudget::new(0);
    compress_level_with_scratch_into(input, level, scratch, out)
}

pub(crate) fn make_incompressible_bytes(seed: u64, len: u64) -> Vec<u8> {
    let mut s: u64 = if seed == 0 {
        0x9e37_79b9_7f4a_7c15
    } else {
        seed
    };
    let mut v: Vec<u8> = Vec::<u8>::with_capacity(len as usize);
    for _i in 0u64..len {
        s ^= s << 13u64;
        s ^= s >> 7u64;
        s ^= s << 17u64;
        v.push(((s >> 24u64) & 0xff) as u8);
    }
    v
}

pub(crate) fn make_compressible_bytes(len: u64) -> Vec<u8> {
    let pattern: &[u8] = b"the quick brown fox jumps over the lazy dog; 0123456789 ";
    let plen: u64 = pattern.len() as u64;
    let mut v: Vec<u8> = Vec::<u8>::with_capacity(len as usize);
    for i in 0u64..len {
        v.push(pattern[(i % plen) as usize]);
    }
    v
}

pub(crate) fn check_gzip_scratch_parity(
    input: &[u8],
    level: u8,
    scratch: &mut crate::deflate::CompressScratch,
    got: &mut Vec<u8>,
) -> Result<(), Error> {
    let mut want: Vec<u8> = Vec::new();
    let want_n: u64 = compress_level_into(input, level, &mut want);
    assert_eq!(want_n, want.len() as u64);
    got.clear();
    let got_n: u64 = compress_level_with_scratch_into(input, level, scratch, got);
    assert_eq!(got_n, want_n);
    assert_eq!(got.len() as u64, want_n);
    assert!(got == &want);
    let dec: Vec<u8> = decompress(got, input.len() as u64)?;
    assert!(&dec == input);
    Ok(())
}

pub(crate) fn check_gzip_default_scratch_parity(
    input: &[u8],
    scratch: &mut crate::deflate::CompressScratch,
    got: &mut Vec<u8>,
) -> Result<(), Error> {
    let mut want: Vec<u8> = Vec::new();
    let want_n: u64 = compress_into(input, &mut want);
    assert_eq!(want_n, want.len() as u64);
    got.clear();
    let got_n: u64 = compress_with_scratch_into(input, scratch, got);
    assert_eq!(got_n, want_n);
    assert_eq!(got.len() as u64, want_n);
    assert!(got == &want);
    let dec: Vec<u8> = decompress(got, input.len() as u64)?;
    assert!(&dec == input);
    Ok(())
}

pub(crate) fn make_compress_test_bytes(len: u64, stride: u64) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::<u8>::with_capacity(len as usize);
    for i in 0u64..len {
        v.push(((i * stride + (i >> 4u64)) & 0xff) as u8);
    }
    v
}

pub(crate) fn expected_gzip_xfl(level: u8) -> u8 {
    if level >= 9 {
        2
    } else if level == 1 {
        4
    } else {
        0
    }
}

pub(crate) fn check_gzip_level_case(input: &[u8], level: u8) -> Result<(), Error> {
    let want_head: [u8; 10] = [
        0x1f,
        0x8b,
        0x08,
        0,
        0,
        0,
        0,
        0,
        expected_gzip_xfl(level),
        0x03,
    ];
    let gz: Vec<u8> = compress_level(input, level);
    let raw: Vec<u8> = crate::deflate::deflate_level(input, level);
    assert_eq!(gz.len() as u64, 10 + raw.len() as u64 + 8);
    assert!(&(&gz)[..10] == &want_head);
    assert!(&(&gz)[10..gz.len() - 8] == &raw);
    let want_isize: u32 = (input.len() as u64 & 0xffff_ffff) as u32;
    assert_eq!(load_u32_le(&gz, gz.len() as u64 - 4), want_isize);
    let mut into: Vec<u8> = Vec::new();
    let written: u64 = compress_level_into(input, level, &mut into);
    assert_eq!(written, gz.len() as u64);
    assert!(&into == &gz);
    let dec: Vec<u8> = decompress(&gz, input.len() as u64)?;
    assert!(&dec == input);
    Ok(())
}

pub(crate) fn check_gzip_xfl_sample(sample: &[u8], lv: u8, xfl: u8) -> Result<(), Error> {
    let want_head: [u8; 10] = [0x1f, 0x8b, 0x08, 0, 0, 0, 0, 0, xfl, 0x03];
    let gz: Vec<u8> = compress_level(sample, lv);
    assert_eq!(gz[8], xfl);
    assert!(&(&gz)[..10] == &want_head);
    let mut into: Vec<u8> = vec![0xaa, 0xbb];
    let written: u64 = compress_level_into(sample, lv, &mut into);
    assert_eq!(written, gz.len() as u64);
    assert_eq!(into[2 + 8], xfl);
    assert!(&(&into)[2..12] == &want_head);
    // Round-trip through both one-shot and streaming decoders.
    let one: Vec<u8> = decompress(&gz, sample.len() as u64)?;
    assert!(&one == sample);
    let streamed: Vec<u8> = stream_decode_chunks(&gz, 7)?;
    assert!(&streamed == sample);
    Ok(())
}

#[test]
fn gzip_compress_level_and_compress_level_into_set_rfc_1952_xfl_across_all_levels() {
    rt::testing::check(|| {
        let levels: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 255];
        let want_xfls: [u8; 12] = [0, 4, 0, 0, 0, 0, 0, 0, 0, 2, 2, 2];
        let med: Vec<u8> = make_compress_test_bytes(4_096, 19);
        for i in 0u64..12 {
            let lv: u8 = levels[i as usize];
            let xfl: u8 = want_xfls[i as usize];
            check_gzip_xfl_sample(b"", lv, xfl)?;
            check_gzip_xfl_sample(b"hello", lv, xfl)?;
            check_gzip_xfl_sample(&med, lv, xfl)?;
        }
        // Default compress / compress_into use level 6 (XFL = 0).
        let def_gz: Vec<u8> = compress(b"hello");
        assert_eq!(def_gz[8], 0);
        let mut def_into: Vec<u8> = Vec::new();
        let _ = compress_into(b"hello", &mut def_into);
        assert_eq!(def_into[8], 0);
        Ok(())
    });
}

#[test]
fn gzip_compress_level_and_compress_level_into_cover_empty_levels_0_9_clamping_and_round_trip() {
    rt::testing::check(|| {
        let levels: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 255];
        // Empty input across all levels (stored = 23 bytes, fixed = 20 bytes).
        for &lv in levels.iter() {
            check_gzip_level_case(b"", lv)?;
            let empty_gz: Vec<u8> = compress_level(b"", lv);
            if lv == 0 {
                assert_eq!(empty_gz.len() as u64, 23);
                assert!(&(&empty_gz)[10..15] == &[0x01, 0, 0, 0xff, 0xff]);
            } else {
                assert_eq!(empty_gz.len() as u64, 20);
                assert!(&(&empty_gz)[10..12] == &[0x03, 0]);
            }
            assert!(&(&empty_gz)[empty_gz.len() - 8..empty_gz.len()] == &[0u8; 8]);
        }
        // Tiny and small inputs spanning the stack-only deflate tiers.
        let s35: Vec<u8> = make_compress_test_bytes(35, 13);
        let s256: Vec<u8> = make_compress_test_bytes(256, 17);
        let s1024: Vec<u8> = make_compress_test_bytes(1_024, 19);
        for &lv in levels.iter() {
            check_gzip_level_case(b"a", lv)?;
            check_gzip_level_case(b"abc", lv)?;
            check_gzip_level_case(b"abcd", lv)?;
            check_gzip_level_case(&s35, lv)?;
            check_gzip_level_case(&s256, lv)?;
            check_gzip_level_case(&s1024, lv)?;
        }
        // Medium compressible payload across all levels, plus default (6) and clamping (>9 -> 9).
        let mut med: Vec<u8> = Vec::<u8>::with_capacity(12_000);
        for i in 0u64..12_000 {
            med.push(((i * 19 + (i >> 4u64)) & 63) as u8);
        }
        for &lv in levels.iter() {
            check_gzip_level_case(&med, lv)?;
        }
        let gz_def: Vec<u8> = compress(&med);
        let gz_0: Vec<u8> = compress_level(&med, 0);
        let gz_1: Vec<u8> = compress_level(&med, 1);
        let gz_6: Vec<u8> = compress_level(&med, 6);
        let gz_9: Vec<u8> = compress_level(&med, 9);
        let gz_10: Vec<u8> = compress_level(&med, 10);
        let gz_255: Vec<u8> = compress_level(&med, 255);
        assert!(&gz_def == &gz_6);
        assert!(&gz_10 == &gz_9);
        assert!(&gz_255 == &gz_9);
        assert!(gz_1.len() < gz_0.len());
        assert!(gz_6.len() < gz_0.len());
        // Exact 65,535-byte stored boundary and multi-block 70,000-byte stored member.
        let b65535: Vec<u8> = make_compress_test_bytes(65_535, 29);
        let gz_65535: Vec<u8> = compress_level(&b65535, 0);
        assert_eq!(gz_65535.len() as u64, 65_558);
        assert!(&decompress(&gz_65535, 65_535)? == &b65535);
        let b70k: Vec<u8> = make_compress_test_bytes(70_000, 31);
        let gz_70k: Vec<u8> = compress_level(&b70k, 0);
        assert_eq!(gz_70k.len() as u64, 70_028);
        assert_eq!(load_u32_le(&gz_70k, gz_70k.len() as u64 - 4), 70_000);
        assert!(&decompress(&gz_70k, 70_000)? == &b70k);
        Ok(())
    });
}

#[test]
fn gzip_compress_into_and_compress_level_into_append_and_preserve_prefix() {
    rt::testing::check(|| {
        let prefix: [u8; 4] = [0xde, 0xad, 0xbe, 0xef];
        let payload: Vec<u8> = make_compress_test_bytes(4_096, 17);
        for &lv in [0u8, 1u8, 3u8, 6u8, 9u8, 255u8].iter() {
            let mut out: Vec<u8> = vec![0xde, 0xad, 0xbe, 0xef];
            let written: u64 = compress_level_into(&payload, lv, &mut out);
            let ref_gz: Vec<u8> = compress_level(&payload, lv);
            assert_eq!(written, ref_gz.len() as u64);
            assert_eq!(out.len() as u64, 4 + written);
            assert!(&(&out)[..4] == &prefix);
            assert!(&(&out)[4..out.len()] == &ref_gz);
        }
        let mut def_out: Vec<u8> = vec![0xde, 0xad, 0xbe, 0xef];
        let def_n: u64 = compress_into(&payload, &mut def_out);
        let def_ref: Vec<u8> = compress(&payload);
        assert_eq!(def_n, def_ref.len() as u64);
        assert_eq!(def_out.len() as u64, 4 + def_n);
        assert!(&(&def_out)[..4] == &prefix);
        assert!(&(&def_out)[4..def_out.len()] == &def_ref);
        // Appending two members into the same buffer forms a concatenated gzip stream.
        let mut concat: Vec<u8> = vec![0x01, 0x02];
        let n1: u64 = compress_into(b"first-member:", &mut concat);
        let n2: u64 = compress_level_into(b"second-member", 0, &mut concat);
        assert_eq!(concat.len() as u64, 2 + n1 + n2);
        assert!(concat[0] == 0x01 && concat[1] == 0x02);
        let dec: Vec<u8> = decompress(&(&concat)[2..concat.len()], 64)?;
        assert!(&dec == b"first-member:second-member");
        Ok(())
    });
}

#[test]
fn gzip_compress_into_makes_zero_extra_allocations_when_out_has_capacity() {
    rt::testing::check(|| {
        // Exact minimal capacities for empty and worst-case 3-byte inputs.
        let mut e_def: Vec<u8> = Vec::<u8>::with_capacity(20);
        let e_def_cap: u64 = e_def.capacity() as u64;
        assert_eq!(budget_gzip_compress_into(b"", &mut e_def), 20);
        assert_eq!(e_def.capacity() as u64, e_def_cap);
        let mut e_sto: Vec<u8> = Vec::<u8>::with_capacity(23);
        let e_sto_cap: u64 = e_sto.capacity() as u64;
        assert_eq!(budget_gzip_compress_level_into(b"", 0, &mut e_sto), 23);
        assert_eq!(e_sto.capacity() as u64, e_sto_cap);
        let t3_in: [u8; 3] = [0xff, 0xfe, 0xfd];
        let mut t3: Vec<u8> = Vec::<u8>::with_capacity(23);
        let t3_cap: u64 = t3.capacity() as u64;
        assert_eq!(budget_gzip_compress_into(&t3_in, &mut t3), 23);
        assert_eq!(t3.capacity() as u64, t3_cap);
        // Exact minimal capacities at 65,535-byte stored-block multiples (and the +1 boundary).
        // All three exceed BUF_CACHE_CLASS_MAX (4,104), so with_capacity_u8 is unrounded.
        let sto_ns: [u64; 3] = [65_535, 65_536, 131_070];
        let sto_caps: [u64; 3] = [65_558, 65_564, 131_098];
        for i in 0u64..3 {
            let src: Vec<u8> = make_compress_test_bytes(sto_ns[i as usize], 29);
            let exact: u64 = sto_caps[i as usize];
            let mut dst: Vec<u8> = Vec::<u8>::with_capacity(exact as usize);
            assert_eq!(dst.capacity() as u64, exact);
            assert_eq!(budget_gzip_compress_level_into(&src, 0, &mut dst), exact);
            assert_eq!(dst.capacity() as u64, exact);
        }
        // Warm buffer reuse across stored (any size) and stack-only deflate tiers (<= 1,024 bytes).
        let s4: [u8; 4] = [0x61, 0x62, 0x63, 0x64];
        let s35: Vec<u8> = make_compress_test_bytes(35, 13);
        let s256: Vec<u8> = make_compress_test_bytes(256, 17);
        let s1024: Vec<u8> = make_compress_test_bytes(1_024, 19);
        let b65535: Vec<u8> = make_compress_test_bytes(65_535, 29);
        let b70k: Vec<u8> = make_compress_test_bytes(70_000, 31);
        let mut out: Vec<u8> = Vec::new();
        let _ = compress_level_into(&b70k, 0, &mut out);
        let warm_cap: u64 = out.capacity() as u64;
        for _round in 0u64..2 {
            out.clear();
            assert_eq!(budget_gzip_compress_level_into(b"", 0, &mut out), 23);
            out.clear();
            assert_eq!(budget_gzip_compress_level_into(&s256, 0, &mut out), 279);
            out.clear();
            assert_eq!(
                budget_gzip_compress_level_into(&b65535, 0, &mut out),
                65_558
            );
            out.clear();
            assert_eq!(budget_gzip_compress_level_into(&b70k, 0, &mut out), 70_028);
            for &lv in [1u8, 6u8, 9u8, 255u8].iter() {
                out.clear();
                assert_eq!(budget_gzip_compress_level_into(b"", lv, &mut out), 20);
                out.clear();
                let _ = budget_gzip_compress_level_into(b"a", lv, &mut out);
                out.clear();
                let _ = budget_gzip_compress_level_into(&s4, lv, &mut out);
                out.clear();
                let _ = budget_gzip_compress_level_into(&s35, lv, &mut out);
                out.clear();
                let _ = budget_gzip_compress_level_into(&s256, lv, &mut out);
                out.clear();
                let _ = budget_gzip_compress_level_into(&s1024, lv, &mut out);
            }
            // Prefix append on warm buffer also performs zero heap allocations.
            out.clear();
            out.extend_from_slice(&[0xde, 0xad, 0xbe, 0xef]);
            let n: u64 = budget_gzip_compress_into(&s256, &mut out);
            assert_eq!(out.len() as u64, 4 + n);
            assert!(out[0] == 0xde && out[3] == 0xef);
        }
        assert_eq!(out.capacity() as u64, warm_cap);
        // Medium input (> 1,024 bytes): pre-sized out does not reallocate across any level.
        let med: Vec<u8> = make_compress_test_bytes(12_000, 19);
        let mut big_out: Vec<u8> = Vec::<u8>::with_capacity(16_384);
        let big_cap: u64 = big_out.capacity() as u64;
        for &lv in [0u8, 1u8, 6u8, 9u8, 255u8].iter() {
            big_out.clear();
            let n: u64 = compress_level_into(&med, lv, &mut big_out);
            assert_eq!(big_out.len() as u64, n);
            assert_eq!(big_out.capacity() as u64, big_cap);
        }
        big_out.clear();
        let dn: u64 = compress_into(&med, &mut big_out);
        assert_eq!(big_out.len() as u64, dn);
        assert_eq!(big_out.capacity() as u64, big_cap);
        Ok(())
    });
}

#[test]
fn gzip_compress_with_scratch_into_and_compress_level_with_scratch_into_match_one_shot_across_levels_and_reuse()
 {
    rt::testing::check(|| {
        let levels: [u8; 7] = [0, 1, 3, 5, 6, 9, 12];
        let small_100: Vec<u8> = make_compress_test_bytes(100, 17);
        let med_2k: Vec<u8> = make_compress_test_bytes(2_048, 19);
        let comp: Vec<u8> = make_compressible_bytes(4_096);
        let incomp: Vec<u8> = make_incompressible_bytes(0x5eed_cafe_1234_5678, 4_096);
        // Sanity-check that compressible and incompressible fixtures behave as named.
        assert!((compress_level(&comp, 6).len() as u64) < comp.len() as u64 / 2);
        assert!(compress_level(&incomp, 6).len() >= incomp.len());
        let mut scratch: crate::deflate::CompressScratch = crate::deflate::CompressScratch::new();
        let mut got: Vec<u8> = Vec::new();
        // Reuse one scratch across empty, tiny (1..=4 B), small, medium, compressible, and
        // incompressible inputs, plus ascending and clamped levels.
        for &lv in levels.iter() {
            check_gzip_scratch_parity(b"", lv, &mut scratch, &mut got)?;
            check_gzip_scratch_parity(b"a", lv, &mut scratch, &mut got)?;
            check_gzip_scratch_parity(b"ab", lv, &mut scratch, &mut got)?;
            check_gzip_scratch_parity(b"abc", lv, &mut scratch, &mut got)?;
            check_gzip_scratch_parity(b"abcd", lv, &mut scratch, &mut got)?;
            check_gzip_scratch_parity(&small_100, lv, &mut scratch, &mut got)?;
            check_gzip_scratch_parity(&med_2k, lv, &mut scratch, &mut got)?;
            check_gzip_scratch_parity(&comp, lv, &mut scratch, &mut got)?;
            check_gzip_scratch_parity(&incomp, lv, &mut scratch, &mut got)?;
        }
        // Mixed-level transitions across all strategy families without scratch contamination.
        for &lv in [9u8, 5u8, 1u8, 12u8, 3u8, 0u8, 6u8].iter() {
            check_gzip_scratch_parity(&incomp, lv, &mut scratch, &mut got)?;
            check_gzip_scratch_parity(&comp, lv, &mut scratch, &mut got)?;
            check_gzip_scratch_parity(&med_2k, lv, &mut scratch, &mut got)?;
        }
        // Default-level compress_with_scratch_into matches compress_into byte-for-byte.
        check_gzip_default_scratch_parity(b"", &mut scratch, &mut got)?;
        check_gzip_default_scratch_parity(b"a", &mut scratch, &mut got)?;
        check_gzip_default_scratch_parity(b"BCD", &mut scratch, &mut got)?;
        check_gzip_default_scratch_parity(b"abcd", &mut scratch, &mut got)?;
        check_gzip_default_scratch_parity(&small_100, &mut scratch, &mut got)?;
        check_gzip_default_scratch_parity(&med_2k, &mut scratch, &mut got)?;
        check_gzip_default_scratch_parity(&comp, &mut scratch, &mut got)?;
        check_gzip_default_scratch_parity(&incomp, &mut scratch, &mut got)?;
        // Appending onto a non-empty out preserves the prefix and returns exact bytes written.
        let prefix: [u8; 4] = [0xde, 0xad, 0xbe, 0xef];
        for &lv in levels.iter() {
            let mut prefixed: Vec<u8> = vec![0xde, 0xad, 0xbe, 0xef];
            let mut want: Vec<u8> = Vec::new();
            let want_n: u64 = compress_level_into(&comp, lv, &mut want);
            let written: u64 =
                compress_level_with_scratch_into(&comp, lv, &mut scratch, &mut prefixed);
            assert_eq!(written, want_n);
            assert_eq!(prefixed.len() as u64, 4 + written);
            assert!(&(&prefixed)[..4] == &prefix);
            assert!(&(&prefixed)[4..prefixed.len()] == &want);
        }
        let mut def_prefixed: Vec<u8> = vec![0x11, 0x22, 0x33];
        let mut def_want: Vec<u8> = Vec::new();
        let def_want_n: u64 = compress_into(&med_2k, &mut def_want);
        let def_written: u64 = compress_with_scratch_into(&med_2k, &mut scratch, &mut def_prefixed);
        assert_eq!(def_written, def_want_n);
        assert_eq!(def_prefixed.len() as u64, 3 + def_written);
        assert!(&(&def_prefixed)[..3] == &[0x11, 0x22, 0x33]);
        assert!(&(&def_prefixed)[3..def_prefixed.len()] == &def_want);
        Ok(())
    });
}

#[test]
fn gzip_compress_with_scratch_into_makes_zero_heap_allocations_when_warmed() {
    rt::testing::check(|| {
        let levels: [u8; 7] = [0, 1, 3, 5, 6, 9, 12];
        let small: Vec<u8> = make_compress_test_bytes(100, 13);
        let comp: Vec<u8> = make_compressible_bytes(8_192);
        let incomp: Vec<u8> = make_incompressible_bytes(0x1234_5678_9abc_def0, 8_192);
        let mut scratch: crate::deflate::CompressScratch = crate::deflate::CompressScratch::new();
        // Pre-size with ample spare headroom for the 10-byte header, stored/packed body,
        // emit_tokens_packed's +24-byte tail, and the 8-byte (CRC32, ISIZE) trailer.
        let mut out: Vec<u8> = Vec::<u8>::with_capacity(16_384);
        // Warm scratch tables and output capacity across every tested level and shape.
        for &lv in levels.iter() {
            out.clear();
            let _ = compress_level_with_scratch_into(&comp, lv, &mut scratch, &mut out);
            out.clear();
            let _ = compress_level_with_scratch_into(&incomp, lv, &mut scratch, &mut out);
        }
        let warm_cap: u64 = out.capacity() as u64;
        for &lv in levels.iter() {
            out.clear();
            let we: u64 =
                budget_gzip_compress_level_with_scratch_into(b"", lv, &mut scratch, &mut out);
            assert_eq!(we, out.len() as u64);
            out.clear();
            let ws: u64 =
                budget_gzip_compress_level_with_scratch_into(&small, lv, &mut scratch, &mut out);
            assert_eq!(ws, out.len() as u64);
            out.clear();
            let wc: u64 =
                budget_gzip_compress_level_with_scratch_into(&comp, lv, &mut scratch, &mut out);
            assert_eq!(wc, out.len() as u64);
            out.clear();
            let wi: u64 =
                budget_gzip_compress_level_with_scratch_into(&incomp, lv, &mut scratch, &mut out);
            assert_eq!(wi, out.len() as u64);
        }
        // Default-level helper with a non-empty prefix also allocates nothing when warmed.
        let prefix: [u8; 4] = [0xde, 0xad, 0xbe, 0xef];
        out.clear();
        out.extend_from_slice(&prefix);
        let wd: u64 = budget_gzip_compress_with_scratch_into(&comp, &mut scratch, &mut out);
        assert_eq!(out.len() as u64, 4 + wd);
        assert!(&(&out)[..4] == &prefix);
        let dec: Vec<u8> = decompress(&(&out)[4..out.len()], comp.len() as u64)?;
        assert!(&dec == &comp);
        // Resetting scratch retains backing storage and stays allocation-free.
        crate::deflate::CompressScratch::reset(&mut scratch);
        out.clear();
        let wr: u64 = budget_gzip_compress_with_scratch_into(&incomp, &mut scratch, &mut out);
        assert_eq!(wr, out.len() as u64);
        assert_eq!(out.capacity() as u64, warm_cap);
        let reset_dec: Vec<u8> = decompress(&out, incomp.len() as u64)?;
        assert!(&reset_dec == &incomp);
        Ok(())
    });
}

#[test]
fn gzip_streaming_fast_loop_carries_root_lookups_and_isolates_member_history() {
    rt::testing::check(|| {
        // Mix varied literal runs (1..4+), incompressible bytes, and repeated spans so dynamic
        // blocks exercise next-entry carry across literal runs and matches.
        let mut raw = Vec::<u8>::with_capacity(20_480);
        let noise = make_incompressible_bytes(0x7391_cafe_babe_0001, 512);
        let comp = make_compressible_bytes(4_096);
        for i in 0u64..4 {
            raw.extend_from_slice(&comp);
            let off = (i * 17) & 255;
            raw.extend_from_slice(&(&noise)[off as usize..(off + 1 + i) as usize]);
            raw.extend_from_slice(b"alpha-beta-gamma-delta-epsilon-zeta-");
            raw.extend_from_slice(&(&noise)[..64]);
        }
        let gz = compress_level(&raw, 6);
        let mut one = Vec::<u8>::with_capacity(raw.len());
        assert_eq!(
            decompress_into(&gz, DEFAULT_MAX_OUT, &mut one)?,
            raw.len() as u64
        );
        assert!(&one == &raw);
        let chunks = [1u64, 7u64, 8u64, 9u64, 15u64, 64u64, 4_096u64, 65_536u64];
        for &ch in chunks.iter() {
            let Ok(got) = stream_decode_chunks(&gz, ch) else {
                assert!(false);
                return Ok(());
            };
            assert!(&got == &one);
        }
        // Multi-member stream: fixed member followed by dynamic member and fixed member, with
        // step_out = 1 so member 2 enters step_compressed_fast with member 1 still pending in win.
        let mut mm =
            Vec::<u8>::with_capacity((HELLO_GZ.len() as u64 * 2 + gz.len() as u64) as usize);
        mm.extend_from_slice(&HELLO_GZ);
        mm.extend_from_slice(&gz);
        mm.extend_from_slice(&HELLO_GZ);
        let mut want_mm = Vec::<u8>::with_capacity(24 + raw.len());
        want_mm.extend_from_slice(b"hello world\n");
        want_mm.extend_from_slice(&raw);
        want_mm.extend_from_slice(b"hello world\n");
        let mut dec = Decoder::new();
        let mut got_mm = Vec::<u8>::with_capacity(want_mm.len());
        let (used, made) = dec.push_bounded(&mm, 1, &mut got_mm)?;
        assert!(used == mm.len() as u64 && made == 1);
        let _ = dec.finish(&mut got_mm)?;
        assert!(dec.is_finished() && dec.members() == 3);
        assert!(&got_mm == &want_mm);
        // One-shot multi-member fixed-Huffman fast path with a non-empty output prefix (pos0 > 0).
        let mut ff = Vec::<u8>::with_capacity((HELLO_GZ.len() as u64 * 3) as usize);
        ff.extend_from_slice(&HELLO_GZ);
        ff.extend_from_slice(&HELLO_GZ);
        ff.extend_from_slice(&HELLO_GZ);
        let mut pref = Vec::<u8>::with_capacity(48);
        pref.extend_from_slice(b"pfx:");
        assert_eq!(decompress_into(&ff, DEFAULT_MAX_OUT, &mut pref)?, 36);
        assert!(&pref == b"pfx:hello world\nhello world\nhello world\n");
        // Corrupt member 2 back-reference (len 3, dist 1) must not read member 1's pending window.
        let bad_ref = [
            0x1fu8, 0x8bu8, 0x08u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x03u8, 0x03u8,
            0x02u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8,
        ];
        let mut cross = Vec::<u8>::with_capacity(HELLO_GZ.len() + bad_ref.len() + 8);
        cross.extend_from_slice(&HELLO_GZ);
        cross.extend_from_slice(&bad_ref);
        cross.extend_from_slice(&[0u8; 8]);
        assert_drains_then_err(
            &cross,
            b"hello world\n",
            cross.len() as u64,
            1,
            gzip_err_code(Error::Corrupt),
        );
        assert!(
            (match 'try_237: {
                let _ = match decompress(&cross, DEFAULT_MAX_OUT) {
                    Ok(v) => v,
                    Err(e) => break 'try_237 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error::Corrupt) => true,
                Err(e) => return Err(e.into()),
            })
        );
        // Corrupt CRC-32 trailer on the final member still drains valid bytes then reports mismatch.
        let mut bad_crc = Vec::<u8>::with_capacity(mm.len());
        bad_crc.extend_from_slice(&mm);
        let crc_idx = bad_crc.len() as u64 - 8;
        bad_crc[crc_idx as usize] = bad_crc[crc_idx as usize] ^ 0x80;
        assert_drains_then_err(
            &bad_crc,
            &want_mm,
            4_096,
            4_096,
            gzip_err_code(Error::ChecksumMismatch),
        );
        Ok(())
    });
}
