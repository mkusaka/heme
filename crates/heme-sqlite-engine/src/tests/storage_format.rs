use super::*;

// ---- unit: header, varint, serial types ----------------------------------
#[test]
fn a_512_byte_page_header_parses() -> TestResult {
    let mut page: Vec<u8> = Vec::new();
    let mut i: u64 = 0;
    while i < 512 {
        page.push(0);
        i += 1;
    }
    let m: &[u8] = &DB_MAGIC;
    let mut k: u64 = 0;
    while k < 16 {
        page[k as usize] = m[k as usize];
        k += 1;
    }
    page[16] = 0x02;
    page[17] = 0x00;
    page[18] = 1;
    page[19] = 1;
    page[21] = 64;
    page[22] = 32;
    page[23] = 32;
    page[59] = 1;
    let h = parse_header(&page)?;
    assert_eq!(h.page_size, 512);
    assert_eq!(h.text_encoding, 1);
    assert_eq!(usable_size(h), 512);
    Ok(())
}

#[test]
fn a_page_size_of_1_means_65536() -> TestResult {
    let mut page: Vec<u8> = Vec::new();
    let mut i: u64 = 0;
    while i < 70000 {
        page.push(0);
        i += 1;
    }
    let m: &[u8] = &DB_MAGIC;
    let mut k: u64 = 0;
    while k < 16 {
        page[k as usize] = m[k as usize];
        k += 1;
    }
    page[16] = 0x00;
    page[17] = 0x01;
    page[18] = 1;
    page[19] = 1;
    page[21] = 64;
    page[22] = 32;
    page[23] = 32;
    page[59] = 1;
    let h = parse_header(&page)?;
    assert_eq!(h.page_size, 65536);
    Ok(())
}

#[test]
fn rejects_a_file_that_is_not_sqlite() -> TestResult {
    let mut page = b"not a database at all".to_vec();
    while page.len() < 100 {
        page.push(0);
    }
    assert!(
        (match 'try_1: {
            let _ = match parse_header(&page) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::InvalidHeader),
        })
    );
    Ok(())
}

#[test]
fn varints_round_trip_the_format_s_boundaries() -> TestResult {
    let one = b"\x00".to_vec();
    let r1 = varint(&one, 0)?;
    assert_eq!(r1.0, 0);
    assert_eq!(r1.1, 1);
    let two = b"\x81\x00".to_vec();
    let r2 = varint(&two, 0)?;
    assert_eq!(r2.0, 128);
    assert_eq!(r2.1, 2);
    let three = b"\x81\x80\x00".to_vec();
    let r3 = varint(&three, 0)?;
    assert_eq!(r3.0, 16384);
    let nine = b"\xff\xff\xff\xff\xff\xff\xff\xff\xff".to_vec();
    let r9 = varint(&nine, 0)?;
    assert_eq!(r9.0, 0xffff_ffff_ffff_ffff);
    assert_eq!(r9.1, 9);
    Ok(())
}

#[test]
fn truncated_varints_stay_truncated_in_varint_and_corrupt_in_cell_varint() -> TestResult {
    let cont: &[u8] = b"\xff\xff\xff\xff\xff\xff\xff\xff";
    for k in 0..9u64 {
        assert!(matches!(
            varint(&cont[..k as usize], 0),
            Err(Error::Truncated)
        ));
        assert!(matches!(
            cell_varint(&cont[..k as usize], 0),
            Err(Error::Corrupt)
        ));
    }
    assert!(matches!(varint(b"\x01", 1), Err(Error::Truncated)));
    assert!(matches!(varint(b"\x01", u64::MAX), Err(Error::Truncated)));
    assert!(matches!(
        cell_varint(b"\x01", u64::MAX),
        Err(Error::Corrupt)
    ));
    Ok(())
}

#[test]
fn serial_types_size_and_classify() -> TestResult {
    assert_eq!(serial_len(0)?, 0);
    assert_eq!(serial_len(1)?, 1);
    assert_eq!(serial_len(4)?, 4);
    assert_eq!(serial_len(5)?, 6);
    assert_eq!(serial_len(6)?, 8);
    assert_eq!(serial_len(7)?, 8);
    assert_eq!(serial_len(8)?, 0);
    assert_eq!(serial_len(12)?, 0);
    assert_eq!(serial_len(14)?, 1);
    assert_eq!(serial_len(15)?, 1);
    assert_eq!(serial_len(23)?, 5);
    assert!(serial_is_int(3));
    assert!(!serial_is_int(7));
    assert!(serial_is_text(15));
    assert!(serial_is_blob(14));
    assert!(!serial_is_text(14));
    Ok(())
}

#[test]
fn the_local_payload_split_matches_the_spec() -> TestResult {
    assert_eq!(local_payload_size(PayloadKind::Table, 100, 512), 100);
    assert_eq!(local_payload_size(PayloadKind::Table, 477, 512), 477);
    // X = 477, M = ((512-12)*32/255)-23 = 39, K = 39 + (500-39)%508 = 500 -> above X so M
    assert_eq!(local_payload_size(PayloadKind::Table, 500, 512), 39);
    Ok(())
}

#[test]
fn record_headers_decode_column_offsets() -> TestResult {
    // header: 3 serial types (int8, int24, null) -> header length 4, body at 4
    let payload = b"\x04\x01\x03\x00\x2a\x68\x69\x6a".to_vec();
    let mut types: Vec<u64> = Vec::new();
    let mut offs: Vec<u64> = Vec::new();
    let body: u64 = record_scan(&payload, 3, &mut types, &mut offs)?;
    assert_eq!(body, 4);
    assert_eq!(types.len() as u64, 3);
    assert_eq!(types[1], 3);
    assert_eq!(offs[0], 4);
    assert_eq!(offs[1], 5);
    assert_eq!(offs[2], 8);
    Ok(())
}

#[test]
fn serial_values_decode_with_sign_extension() -> TestResult {
    let payload = b"\xff\xfe".to_vec();
    let v = val_from_serial(&payload, 2, 0)?;
    match v {
        Val::Int(n) => {
            assert_eq!(n, -2);
        }
        _ => {
            assert!(false);
        }
    }
    let f = b"\x3f\xf0\x00\x00\x00\x00\x00\x00".to_vec();
    let rv = val_from_serial(&f, 7, 0)?;
    match rv {
        Val::Real(x) => {
            {
                assert!(x == 1.0);
            };
            Ok(())
        }
        _ => {
            {
                assert!(false);
            };
            Ok(())
        }
    }
}

pub fn fmt_one(x: f64) -> String {
    let mut out = Bytes::with_capacity(32);
    fmt_real(x, &mut out);
    bytes_to_str(&out).unwrap_or_default()
}

#[test]
fn reals_print_exactly_like_the_sqlite3_shell() -> TestResult {
    let cases: [[u8; 24]; 0] = [];
    let _ = cases;
    assert_eq!(&*fmt_one(0.0), "0.0");
    assert_eq!(&*fmt_one(-0.0), "0.0");
    assert_eq!(&*fmt_one(1.0), "1.0");
    assert_eq!(&*fmt_one(1.5), "1.5");
    assert_eq!(&*fmt_one(-2.25), "-2.25");
    assert_eq!(&*fmt_one(0.1), "0.1");
    assert_eq!(&*fmt_one(0.1 + 0.2), "0.30000000000000004");
    assert_eq!(&*fmt_one(1.0 / 3.0), "0.33333333333333332");
    assert_eq!(&*fmt_one(1e300), "1.0e+300");
    assert_eq!(&*fmt_one(1e-5), "1.0e-05");
    assert_eq!(&*fmt_one(1e15), "1000000000000000.0");
    assert_eq!(&*fmt_one(1e16), "10000000000000000.0");
    assert_eq!(&*fmt_one(1234567890123456.0), "1234567890123456.0");
    assert_eq!(&*fmt_one(0.0001), "0.0001");
    assert_eq!(&*fmt_one(3.14159265358979), "3.14159265358979");
    assert_eq!(&*fmt_one(1e-300), "1.0e-300");
    assert_eq!(&*fmt_one(f64::from_bits(1)), "4.9406564584124654e-324");
    assert_eq!(&*fmt_one(1.23456789012341), "1.2345678901234101");
    assert_eq!(&*fmt_one(2.5e-10), "2.5e-10");
    assert_eq!(&*fmt_one(1.7976931348623157e308), "1.7976931348623157e+308");
    assert_eq!(&*fmt_one(123456789.123456789), "123456789.12345679");
    assert_eq!(&*fmt_one(100.0), "100.0");
    assert_eq!(&*fmt_one(1e7), "10000000.0");
    assert_eq!(&*fmt_one(1234.5678), "1234.5678");
    assert_eq!(&*fmt_one(-0.5), "-0.5");
    assert_eq!(&*fmt_one(2.0 / 3.0), "0.66666666666666663");
    assert_eq!(&*fmt_one(1e14), "100000000000000.0");
    assert_eq!(&*fmt_one(1e-4), "0.0001");
    Ok(())
}

#[test]
fn one_unaligned_sqlite_wal_header_checksums_in_either_word_order() -> TestResult {
    // First 24 bytes and checksum of a SQLite 3.55.0 WAL. The other
    // input reverses each 32-bit word, not each pair of words.
    let native: [u8; 25] = [
        0xaa, 0x37, 0x7f, 0x06, 0x82, 0x00, 0x2d, 0xe2, 0x18, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x44, 0xc9, 0xfa, 0xf1, 0x7e, 0x09, 0x7a, 0xad,
    ];
    let other: [u8; 25] = [
        0xaa, 0x82, 0x06, 0x7f, 0x37, 0x18, 0xe2, 0x2d, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0xf1, 0xfa, 0xc9, 0x44, 0xad, 0x7a, 0x09, 0x7e,
    ];
    let (x, y) = wal_cksum(&native[1..25], 0, 0, false);
    assert!(x == 0xc6e1cc57 && y == 0x2c43ad7a);
    let (a, b) = wal_cksum(&other[1..25], 0, 0, true);
    assert!(a == x && b == y);
    Ok(())
}

pub fn dlc_same_val(a: Val, b: Val) -> bool {
    match a {
        Val::Null => matches!(b, Val::Null),
        Val::Int(x) => match b {
            Val::Int(y) => x == y,
            _ => false,
        },
        Val::Real(x) => match b {
            Val::Real(y) => x.to_bits() == y.to_bits(),
            _ => false,
        },
        Val::Text { off: ao, len: al } => match b {
            Val::Text { off: bo, len: bl } => ao == bo && al == bl,
            _ => false,
        },
        Val::Blob { off: ao, len: al } => match b {
            Val::Blob { off: bo, len: bl } => ao == bo && al == bl,
            _ => false,
        },
        _ => false,
    }
}

pub fn dlc_ref_decode(
    payload: &[u8],
    column: u64,
    affinity: Affinity,
    fallback: Val,
) -> Result<Val, Error> {
    let mut c = SerialCursor::open(payload, payload.len() as u64)?;
    let hdr = &payload[..c.len as usize];
    let mut i = 0u64;
    let mut value = fallback;
    while c.at < c.len && i <= column {
        let off = c.body;
        let (serial, _) = c.field(hdr)?;
        if i == column {
            value = val_from_serial(payload, serial, off)?;
        }
        i += 1;
    }
    c.finish()?;
    Ok(real_affinity(value, affinity))
}

pub fn dlc_parity(payload: &[u8], column: u64, affinity: Affinity, fallback: Val) {
    match dlc_ref_decode(payload, column, affinity, fallback) {
        Ok(rv) => match decode_local_col(payload, column, affinity, fallback) {
            Ok(gv) => {
                assert!(dlc_same_val(rv, gv));
            }
            Err(_) => {
                assert!(false);
            }
        },
        Err(re) => match decode_local_col(payload, column, affinity, fallback) {
            Err(ge) => {
                assert!(re == ge);
            }
            Ok(_) => {
                assert!(false);
            }
        },
    }
}

pub fn dlc_push_be(out: &mut Vec<u8>, x: u64, n: u64) {
    let mut i = 0u64;
    while i < n {
        let sh = (n - 1 - i) * 8;
        out.push(((x >> sh) & 0xff) as u8);
        i += 1;
    }
}

pub fn dlc_record1(s: u8, body: &[u8]) -> Vec<u8> {
    let mut r: Vec<u8> = Vec::new();
    r.push(2);
    r.push(s);
    for i in 0..body.len() as u64 {
        r.push(body[i as usize]);
    }
    r
}

pub fn dlc_check_serial(s: u8, body: &[u8]) {
    let p = dlc_record1(s, body);
    dlc_parity(&p, 0, Affinity::Integer, Val::Null);
    dlc_parity(&p, 0, Affinity::Real, Val::Null);
    dlc_parity(&p, 0, Affinity::None, Val::Null);
    assert!(matches!(
        decode_local_col_fast(&p, 0, Affinity::Integer),
        Some(_)
    ));
    assert!(matches!(
        decode_local_col_fast(&p, 0, Affinity::Real),
        Some(_)
    ));
}

pub fn dlc_check_int(s: u8, x: i64, n: u64) {
    let mut body: Vec<u8> = Vec::new();
    dlc_push_be(&mut body, x as u64, n);
    dlc_check_serial(s, &body);
}

#[test]
fn decode_local_col_fast_path_matches_serialcursor_across_all_1_byte_serials_widths_affinities_and_errors()
-> TestResult {
    // Integer serials 1..=6 at signed extremes, plus the 0/1 constants 8/9.
    dlc_check_int(1, 0, 1);
    dlc_check_int(1, 127, 1);
    dlc_check_int(1, -128, 1);
    dlc_check_int(2, -32768, 2);
    dlc_check_int(2, 32767, 2);
    dlc_check_int(3, -8388608, 3);
    dlc_check_int(3, 8388607, 3);
    dlc_check_int(4, -2147483648, 4);
    dlc_check_int(4, 2147483647, 4);
    dlc_check_int(5, -140737488355328, 6);
    dlc_check_int(5, 140737488355327, 6);
    dlc_check_int(6, -9223372036854775807 - 1, 8);
    dlc_check_int(6, 9223372036854775807, 8);
    dlc_check_serial(0, b"");
    dlc_check_serial(8, b"");
    dlc_check_serial(9, b"");
    // REAL serial 7: finite, -0.0, and a NaN bit pattern that decodes to NULL.
    let mut r35: Vec<u8> = Vec::new();
    dlc_push_be(&mut r35, 0x400c_0000_0000_0000, 8);
    dlc_check_serial(7, &r35);
    let mut rnz: Vec<u8> = Vec::new();
    dlc_push_be(&mut rnz, 0x8000_0000_0000_0000, 8);
    dlc_check_serial(7, &rnz);
    let mut rnan: Vec<u8> = Vec::new();
    dlc_push_be(&mut rnan, 0x7ff8_0000_0000_0001, 8);
    dlc_check_serial(7, &rnan);
    let nan_payload = dlc_record1(7, &rnan);
    assert!(matches!(
        decode_local_col(&nan_payload, 0, Affinity::Integer, Val::Int(5))?,
        Val::Null
    ));
    assert!(matches!(
        decode_local_col(&nan_payload, 0, Affinity::Real, Val::Int(5))?,
        Val::Null
    ));
    // BLOB/TEXT serials 12/13 empty, 14/15 short, 126/127 widest 1-byte serial.
    for &s in [12u8, 13u8].iter() {
        dlc_check_serial(s, b"");
    }
    let b1: [u8; 1] = [0xab];
    let t1: [u8; 1] = [0x61];
    dlc_check_serial(14, &b1);
    dlc_check_serial(15, &t1);
    let mut w57: Vec<u8> = Vec::new();
    let mut k = 0u64;
    while k < 57 {
        w57.push((0x40 + k) as u8);
        k += 1;
    }
    dlc_check_serial(126, &w57);
    dlc_check_serial(127, &w57);
    let blob126 = dlc_record1(126, &w57);
    assert!(matches!(
        decode_local_col(&blob126, 0, Affinity::Integer, Val::Null)?,
        Val::Blob { len: 57, .. }
    ));
    let text127 = dlc_record1(127, &w57);
    assert!(matches!(
        decode_local_col(&text127, 0, Affinity::Real, Val::Null)?,
        Val::Text { len: 57, .. }
    ));
    // REAL affinity turns every integer serial (including 0/1 constants) into REAL.
    let int8_payload = dlc_record1(1, b"\xff");
    assert!(
        matches!(decode_local_col(&int8_payload, 0, Affinity::Real, Val::Null)?, Val::Real(v) if v == -1.0)
    );
    let const1_payload = dlc_record1(9, b"");
    assert!(
        matches!(decode_local_col(&const1_payload, 0, Affinity::Real, Val::Null)?, Val::Real(v) if v == 1.0)
    );
    // Header lengths 2..=12 (single-byte header length, both <=8 and >8): every
    // column including the missing trailing column past the header.
    let serials: [u8; 11] = [1, 8, 15, 0, 4, 9, 14, 2, 12, 6, 7];
    for hi in 0..11u64 {
        let hlen = 2 + hi;
        let ncols = hlen - 1;
        let mut p: Vec<u8> = Vec::new();
        p.push(hlen as u8);
        let mut body: Vec<u8> = Vec::new();
        let mut j = 0u64;
        while j < ncols {
            let s = serials[j as usize];
            p.push(s);
            if s == 1 || s == 2 || s == 4 {
                dlc_push_be(&mut body, 0x11223344, s as u64);
            } else if s == 6 {
                dlc_push_be(&mut body, 0x1122334455667788, 8);
            } else if s == 7 {
                dlc_push_be(&mut body, 0x400c000000000000, 8);
            } else if s == 14 || s == 15 {
                body.push(0x5a);
            }
            j += 1;
        }
        for i in 0..body.len() as u64 {
            p.push(body[i as usize]);
        }
        let mut col = 0u64;
        while col <= ncols {
            dlc_parity(&p, col, Affinity::Integer, Val::Int(77));
            dlc_parity(&p, col, Affinity::Real, Val::Int(77));
            if col < ncols {
                assert!(matches!(
                    decode_local_col_fast(&p, col, Affinity::Integer),
                    Some(_)
                ));
            } else {
                assert!(matches!(
                    decode_local_col_fast(&p, col, Affinity::Integer),
                    None
                ));
            }
            col += 1;
        }
    }
    // Missing trailing columns fall back to the default with REAL affinity applied.
    let mut single: Vec<u8> = Vec::new();
    single.push(2);
    single.push(9);
    dlc_parity(&single, 1, Affinity::Real, Val::Int(42));
    assert!(
        matches!(decode_local_col(&single, 1, Affinity::Real, Val::Int(42))?, Val::Real(v) if v == 42.0)
    );
    assert!(
        matches!(decode_local_col(&single, 1, Affinity::Integer, Val::Int(42))?, Val::Int(v) if v == 42)
    );
    assert!(
        matches!(decode_local_col(&single, 7, Affinity::Integer, Val::Int(-5))?, Val::Int(v) if v == -5)
    );
    assert!(matches!(
        decode_local_col_fast(&single, 1, Affinity::Real),
        None
    ));
    let mut one_hdr: Vec<u8> = Vec::new();
    one_hdr.push(1);
    dlc_parity(&one_hdr, 0, Affinity::Real, Val::Int(9));
    assert!(
        matches!(decode_local_col(&one_hdr, 0, Affinity::Real, Val::Int(9))?, Val::Real(v) if v == 9.0)
    );
    assert!(matches!(
        decode_local_col_fast(&one_hdr, 0, Affinity::Integer),
        None
    ));
    // Reserved serials 10/11 fail Unsupported at or before the target.
    for &reserved in [10u8, 11u8].iter() {
        let mut p: Vec<u8> = Vec::new();
        p.push(2);
        p.push(reserved);
        dlc_parity(&p, 0, Affinity::Integer, Val::Null);
        assert!(matches!(
            decode_local_col(&p, 0, Affinity::Integer, Val::Null),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            decode_local_col_fast(&p, 0, Affinity::Integer),
            None
        ));
        let mut q: Vec<u8> = Vec::new();
        q.push(3);
        q.push(reserved);
        q.push(8);
        dlc_parity(&q, 1, Affinity::Integer, Val::Null);
        assert!(matches!(
            decode_local_col(&q, 1, Affinity::Integer, Val::Null),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            decode_local_col_fast(&q, 1, Affinity::Integer),
            None
        ));
    }
    // hlen == 0 is Corrupt; truncated payload and trailing garbage on the last
    // column are Corrupt; a truncated serial varint stays Truncated.
    let mut zero: Vec<u8> = Vec::new();
    zero.push(0);
    dlc_parity(&zero, 0, Affinity::Integer, Val::Null);
    assert!(matches!(
        decode_local_col(&zero, 0, Affinity::Integer, Val::Null),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        decode_local_col_fast(&zero, 0, Affinity::Integer),
        None
    ));
    let mut trunc1: Vec<u8> = Vec::new();
    trunc1.push(2);
    trunc1.push(1);
    dlc_parity(&trunc1, 0, Affinity::Integer, Val::Null);
    assert!(matches!(
        decode_local_col(&trunc1, 0, Affinity::Integer, Val::Null),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        decode_local_col_fast(&trunc1, 0, Affinity::Integer),
        None
    ));
    let mut trailing: Vec<u8> = Vec::new();
    trailing.push(2);
    trailing.push(9);
    trailing.push(0);
    dlc_parity(&trailing, 0, Affinity::Integer, Val::Null);
    assert!(matches!(
        decode_local_col(&trailing, 0, Affinity::Integer, Val::Null),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        decode_local_col_fast(&trailing, 0, Affinity::Integer),
        None
    ));
    let mut trailing2: Vec<u8> = Vec::new();
    trailing2.push(2);
    trailing2.push(1);
    trailing2.push(5);
    trailing2.push(6);
    dlc_parity(&trailing2, 0, Affinity::Integer, Val::Null);
    assert!(matches!(
        decode_local_col(&trailing2, 0, Affinity::Integer, Val::Null),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        decode_local_col_fast(&trailing2, 0, Affinity::Integer),
        None
    ));
    let mut big_hdr: Vec<u8> = Vec::new();
    big_hdr.push(4);
    big_hdr.push(8);
    dlc_parity(&big_hdr, 0, Affinity::Integer, Val::Null);
    assert!(matches!(
        decode_local_col(&big_hdr, 0, Affinity::Integer, Val::Null),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        decode_local_col_fast(&big_hdr, 0, Affinity::Integer),
        None
    ));
    let mut trunc_varint: Vec<u8> = Vec::new();
    trunc_varint.push(2);
    trunc_varint.push(0x80);
    dlc_parity(&trunc_varint, 0, Affinity::Integer, Val::Null);
    assert!(matches!(
        decode_local_col(&trunc_varint, 0, Affinity::Integer, Val::Null),
        Err(Error::Truncated)
    ));
    assert!(matches!(
        decode_local_col_fast(&trunc_varint, 0, Affinity::Integer),
        None
    ));
    // Multi-byte serial varint (>=128) falls back to SerialCursor.
    let mut v2: Vec<u8> = Vec::new();
    v2.push(3);
    v2.push(0x81);
    v2.push(0x00);
    let mut n = 0u64;
    while n < 58 {
        v2.push(0x33);
        n += 1;
    }
    dlc_parity(&v2, 0, Affinity::Integer, Val::Null);
    assert!(matches!(
        decode_local_col(&v2, 0, Affinity::Integer, Val::Null)?,
        Val::Blob { off: 3, len: 58 }
    ));
    assert!(matches!(
        decode_local_col_fast(&v2, 0, Affinity::Integer),
        None
    ));
    // Two-byte header length (>=128) falls back to SerialCursor.
    let mut h2: Vec<u8> = Vec::new();
    h2.push(0x81);
    h2.push(0x02);
    let mut m = 0u64;
    while m < 128 {
        h2.push(8);
        m += 1;
    }
    dlc_parity(&h2, 0, Affinity::Integer, Val::Null);
    assert!(
        matches!(decode_local_col(&h2, 0, Affinity::Integer, Val::Null)?, Val::Int(v0) if v0 == 0)
    );
    dlc_parity(&h2, 127, Affinity::Integer, Val::Null);
    assert!(
        matches!(decode_local_col(&h2, 127, Affinity::Real, Val::Null)?, Val::Real(vr) if vr == 0.0)
    );
    assert!(matches!(
        decode_local_col_fast(&h2, 0, Affinity::Integer),
        None
    ));
    // A non-last column does not inspect later header serials or trailing body bytes.
    let mut unread: Vec<u8> = Vec::new();
    unread.push(3);
    unread.push(8);
    unread.push(10);
    unread.push(0x99);
    dlc_parity(&unread, 0, Affinity::Integer, Val::Null);
    assert!(
        matches!(decode_local_col(&unread, 0, Affinity::Integer, Val::Null)?, Val::Int(v1) if v1 == 0)
    );
    assert!(matches!(
        decode_local_col_fast(&unread, 0, Affinity::Integer),
        Some(_)
    ));
    let mut unread2: Vec<u8> = Vec::new();
    unread2.push(4);
    unread2.push(8);
    unread2.push(9);
    unread2.push(9);
    unread2.push(0xaa);
    dlc_parity(&unread2, 1, Affinity::Integer, Val::Null);
    assert!(
        matches!(decode_local_col(&unread2, 1, Affinity::Integer, Val::Null)?, Val::Int(v2v) if v2v == 1)
    );
    assert!(matches!(
        decode_local_col_fast(&unread2, 1, Affinity::Integer),
        Some(_)
    ));
    Ok(())
}
