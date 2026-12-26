use super::*;

pub fn w8_mix(h: u64, x: i64) -> u64 {
    (h ^ x as u64).wrapping_mul(0x100_0000_01b3)
}

pub fn w8_bind_push_u16(b: &mut Vec<u8>, v: u16) {
    b.push((v & 0xff) as u8);
    b.push(((v >> 8) & 0xff) as u8);
}

pub fn w8_bind_push_u32(b: &mut Vec<u8>, v: u32) {
    b.push((v & 0xff) as u8);
    b.push(((v >> 8) & 0xff) as u8);
    b.push(((v >> 16) & 0xff) as u8);
    b.push(((v >> 24) & 0xff) as u8);
}

pub fn w8_bind_push_u64(b: &mut Vec<u8>, v: u64) {
    w8_bind_push_u32(b, (v & 0xffff_ffff) as u32);
    w8_bind_push_u32(b, ((v >> 32) & 0xffff_ffff) as u32);
}

pub fn w8_bind_i64(b: &mut Vec<u8>, idx: u32, v: i64) {
    w8_bind_push_u16(b, idx as u16);
    b.push(ABI_INTEGER as u8);
    b.push(0);
    w8_bind_push_u32(b, 8);
    w8_bind_push_u64(b, v as u64);
}

pub fn w8_patch_real4k(path: &str) -> Result<u64, Error> {
    let page_size = 4096u64;
    let mut bytes = fs::read(path).map_err(|_| Error::Io)?;
    let pages = bytes.len() as u64 / page_size;
    let mut patched = 0u64;
    let mut pgno = 2u64;
    while pgno <= pages {
        let base = (pgno - 1) * page_size;
        if bytes[base as usize] == 0x0d {
            let count = be16(&bytes, base + 3)? as u64;
            let mut c = 0u64;
            while c < count {
                let ptr = be16(&bytes, base + 8 + c * 2)? as u64;
                let cell = base + ptr;
                let (plen, after_plen) = varint(&bytes, cell)?;
                let (rowid, payload) = varint(&bytes, after_plen)?;
                let pend = payload + plen;
                if pend > base + page_size || pend > bytes.len() as u64 {
                    return Err(Error::Corrupt);
                }
                let (hdr_len, first) = varint(&bytes, payload)?;
                let body_start = payload + hdr_len;
                if body_start > pend {
                    return Err(Error::Corrupt);
                }
                let mut at = first;
                let mut body_off = body_start;
                while at < body_start {
                    let (st, next) = varint(&bytes, at)?;
                    let w = serial_len(st)?;
                    if st == 7 {
                        if next != at + 1 || body_off + 8 > pend {
                            return Err(Error::Corrupt);
                        }
                        bytes[at as usize] = 6;
                        let v = rowid;
                        bytes[body_off as usize] = ((v >> 56u64) & 0xff) as u8;
                        bytes[(body_off + 1) as usize] = ((v >> 48u64) & 0xff) as u8;
                        bytes[(body_off + 2) as usize] = ((v >> 40u64) & 0xff) as u8;
                        bytes[(body_off + 3) as usize] = ((v >> 32u64) & 0xff) as u8;
                        bytes[(body_off + 4) as usize] = ((v >> 24u64) & 0xff) as u8;
                        bytes[(body_off + 5) as usize] = ((v >> 16u64) & 0xff) as u8;
                        bytes[(body_off + 6) as usize] = ((v >> 8u64) & 0xff) as u8;
                        bytes[(body_off + 7) as usize] = (v & 0xff) as u8;
                        patched += 1;
                    }
                    body_off += w;
                    at = next;
                }
                c += 1;
            }
        }
        pgno += 1;
    }
    fs::write(path, &bytes).map_err(|_| Error::Io)?;
    Ok(patched)
}

#[test]
fn int2hdrcache_int1hdrcache_and_fast_page_int_short_handle_multi_shape_collisions_and_exact_slices()
-> TestResult {
    // hdr_cache_key masks only surviving header bytes and rejects zero-length or >8 headers.
    assert_eq!(hdr_cache_key(0x7766_5544_3322_1100), 0);
    assert_eq!(hdr_cache_key(0x7766_5544_3322_1109), 0);
    assert_eq!(hdr_cache_key(0x7766_5544_3322_1180), 0);
    assert_eq!(hdr_cache_key(0x7766_5544_3322_1101), 1);
    assert_eq!(hdr_cache_key(0x7766_5544_3322_1105), 0x44_3322_1105);
    assert_eq!(hdr_cache_key(0x7766_5544_3322_1108), 0x7766_5544_3322_1108);
    // fast_page_int_short exact-length slices (u == slice.len()).
    let mut b8 = vec![0; 8];
    b8[7] = 0x80;
    assert_eq!(fast_page_int_short(&b8, 8, 7, 1), -128);
    b8[7] = 0xff;
    assert_eq!(fast_page_int_short(&b8, 8, 7, 1), -1);
    b8[7] = 0x7f;
    assert_eq!(fast_page_int_short(&b8, 8, 7, 1), 127);
    b8[6] = 0x80;
    b8[7] = 0x00;
    assert_eq!(fast_page_int_short(&b8, 8, 6, 2), -32768);
    b8[6] = 0xff;
    b8[7] = 0xfe;
    assert_eq!(fast_page_int_short(&b8, 8, 6, 2), -2);
    b8[6] = 0x12;
    b8[7] = 0x34;
    assert_eq!(fast_page_int_short(&b8, 8, 6, 2), 4660);
    b8[5] = 0x80;
    b8[6] = 0x00;
    b8[7] = 0x00;
    assert_eq!(fast_page_int_short(&b8, 8, 5, 3), -8_388_608);
    b8[5] = 0xff;
    b8[6] = 0xff;
    b8[7] = 0xfd;
    assert_eq!(fast_page_int_short(&b8, 8, 5, 3), -3);
    b8[5] = 0x12;
    b8[6] = 0x34;
    b8[7] = 0x56;
    assert_eq!(fast_page_int_short(&b8, 8, 5, 3), 1_193_046);
    b8[0] = 0xff;
    b8[1] = 0xff;
    b8[2] = 0xff;
    b8[3] = 0x17;
    b8[4] = 0x2b;
    b8[5] = 0x5a;
    b8[6] = 0xf0;
    b8[7] = 0x00;
    assert_eq!(fast_page_int_short(&b8, 8, 0, 6), -1_000_000_000_000);
    b8[0] = 0x7f;
    b8[1] = 0xff;
    b8[2] = 0xff;
    b8[3] = 0xff;
    b8[4] = 0xff;
    b8[5] = 0xff;
    b8[6] = 0xff;
    b8[7] = 0xff;
    assert_eq!(fast_page_int_short(&b8, 8, 0, 6), i64::MAX);
    assert_eq!(fast_page_int_short(&b8, 8, 0, 0), 0);
    assert_eq!(fast_page_int_short(&b8, 8, 0, 7), 0);
    assert_eq!(fast_page_int_short(&b8, 8, 0, 8), 0);
    assert_eq!(fast_page_int_short(&b8, 8, 0, 9), 1);
    assert_eq!(fast_page_int_short(&b8, 8, 0, 10), 0);
    assert_eq!(fast_page_int_short(&b8, 8, 0, 12), 0);
    let mut b12 = vec![0x11; 12];
    b12[4] = 0xff;
    b12[5] = 0xff;
    b12[6] = 0xff;
    b12[7] = 0x17;
    b12[8] = 0x2b;
    b12[9] = 0x5a;
    b12[10] = 0xf0;
    b12[11] = 0x00;
    assert_eq!(fast_page_int_short(&b12, 12, 4, 6), -1_000_000_000_000);
    b12[6] = 0x01;
    b12[7] = 0x02;
    b12[8] = 0x03;
    b12[9] = 0x04;
    b12[10] = 0x05;
    b12[11] = 0x06;
    assert_eq!(fast_page_int_short(&b12, 12, 6, 5), 1_108_152_157_446);
    b12[8] = 0x80;
    b12[9] = 0x00;
    b12[10] = 0x00;
    b12[11] = 0x00;
    assert_eq!(fast_page_int_short(&b12, 12, 8, 4), -2_147_483_648);
    b12[8] = 0xff;
    b12[9] = 0xff;
    b12[10] = 0xff;
    b12[11] = 0xfc;
    assert_eq!(fast_page_int_short(&b12, 12, 8, 4), -4);
    b12[8] = 0x12;
    b12[9] = 0x34;
    b12[10] = 0x56;
    b12[11] = 0x78;
    assert_eq!(fast_page_int_short(&b12, 12, 8, 4), 305_419_896);
    let mut b13 = vec![0x22; 13];
    b13[5] = 0xff;
    b13[6] = 0xff;
    b13[7] = 0xff;
    b13[8] = 0x17;
    b13[9] = 0x2b;
    b13[10] = 0x5a;
    b13[11] = 0xf0;
    b13[12] = 0x00;
    assert_eq!(fast_page_int_short(&b13, 13, 5, 6), -1_000_000_000_000);
    b13[5] = 0x7f;
    b13[6] = 0xff;
    b13[7] = 0xff;
    b13[8] = 0xff;
    b13[9] = 0xff;
    b13[10] = 0xff;
    b13[11] = 0xff;
    b13[12] = 0xff;
    assert_eq!(fast_page_int_short(&b13, 13, 5, 6), i64::MAX);
    b13[7] = 0x80;
    b13[8] = 0x00;
    b13[9] = 0x00;
    b13[10] = 0x00;
    b13[11] = 0x00;
    b13[12] = 0x00;
    assert_eq!(fast_page_int_short(&b13, 13, 7, 5), -140_737_488_355_328);
    b13[9] = 0xff;
    b13[10] = 0xff;
    b13[11] = 0xff;
    b13[12] = 0xfc;
    assert_eq!(fast_page_int_short(&b13, 13, 9, 4), -4);
    // u < slice.len(): sentinel bytes at and after index u must not leak into values.
    let mut pad = vec![0xee; 32];
    let pu = 13u64;
    pad[12] = 0x80;
    assert_eq!(fast_page_int_short(&pad, pu, 12, 1), -128);
    pad[5] = 0xff;
    pad[6] = 0xff;
    pad[7] = 0xff;
    pad[8] = 0x17;
    pad[9] = 0x2b;
    pad[10] = 0x5a;
    pad[11] = 0xf0;
    pad[12] = 0x00;
    assert_eq!(fast_page_int_short(&pad, pu, 5, 6), -1_000_000_000_000);
    pad[7] = 0x80;
    pad[8] = 0x00;
    pad[9] = 0x00;
    pad[10] = 0x00;
    pad[11] = 0x00;
    pad[12] = 0x00;
    assert_eq!(fast_page_int_short(&pad, pu, 7, 5), -140_737_488_355_328);
    pad[9] = 0xff;
    pad[10] = 0xff;
    pad[11] = 0xff;
    pad[12] = 0xfc;
    assert_eq!(fast_page_int_short(&pad, pu, 9, 4), -4);
    // decode_local_int2 with one Int2HdrCache: five shapes on exact and padded slices.
    let mut hc = Int2HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    let shape_payloads: Vec<Vec<u8>> = vec![
        vec![5, 0, 1, 2, 4, 0x11, 0xff, 0xfe, 0x00, 0x12, 0xd6, 0x87],
        vec![
            5, 0, 1, 3, 4, 0x11, 0xff, 0xff, 0xfd, 0xff, 0x8b, 0x34, 0x4f,
        ],
        vec![5, 0, 8, 2, 4, 0x7f, 0xff, 0xff, 0xff, 0xff, 0x85],
        vec![5, 0, 9, 2, 4, 0x80, 0x00, 0x00, 0x00, 0x00, 0x2a],
        vec![5, 0, 9, 3, 4, 0x01, 0x00, 0x00, 0xff, 0xfe, 0x79, 0x61],
    ];
    let shape_v0: [i64; 5] = [-2, -3, 32767, -32768, 65536];
    let shape_v1: [i64; 5] = [1_234_567, -7_654_321, -123, 42, -99_999];
    let mut si = 0u64;
    for pl in shape_payloads.iter() {
        let total = pl.len() as u64;
        let mut buf = vec![0xee; (total + 16) as usize];
        for j in 0u64..total {
            buf[j as usize] = pl[j as usize];
        }
        let mut v0 = 111i64;
        let mut v1 = 222i64;
        assert!(decode_local_int2(
            &(&buf)[..total as usize],
            total,
            0,
            total,
            99,
            2,
            3,
            4,
            &mut hc,
            &mut v0,
            &mut v1
        ));
        assert!(v0 == shape_v0[si as usize] && v1 == shape_v1[si as usize]);
        v0 = 111;
        v1 = 222;
        assert!(decode_local_int2(
            &(&buf)[..total as usize],
            total,
            0,
            total,
            99,
            2,
            3,
            4,
            &mut hc,
            &mut v0,
            &mut v1
        ));
        assert!(v0 == shape_v0[si as usize] && v1 == shape_v1[si as usize]);
        v0 = 111;
        v1 = 222;
        assert!(decode_local_int2(
            &buf,
            total + 16,
            0,
            total,
            99,
            2,
            3,
            4,
            &mut hc,
            &mut v0,
            &mut v1
        ));
        assert!(v0 == shape_v0[si as usize] && v1 == shape_v1[si as usize]);
        v0 = 111;
        v1 = 222;
        assert!(decode_local_int2(
            &buf,
            total + 16,
            0,
            total,
            99,
            2,
            3,
            4,
            &mut hc,
            &mut v0,
            &mut v1
        ));
        assert!(v0 == shape_v0[si as usize] && v1 == shape_v1[si as usize]);
        si += 1;
    }
    // Multiple non-colliding shape keys coexist in the direct-mapped cache.
    let k0 = 0x0000_0004_0201_0005u64;
    let k1 = 0x0000_0004_0301_0005u64;
    assert!(hdr_cache_slot(k0) != hdr_cache_slot(k1));
    assert!(
        hc.keys[hdr_cache_slot(k0) as usize] == k0
            && (hc.meta[hdr_cache_slot(k0) as usize] & 0xff) == 12
    );
    assert!(
        hc.keys[hdr_cache_slot(k1) as usize] == k1
            && (hc.meta[hdr_cache_slot(k1) as usize] & 0xff) == 13
    );
    // Explicit same-slot collision eviction on A = [5,0,1,2,4] and B = [5,0,8,3,4].
    let ka = 0x0000_0004_0201_0005u64;
    let kb = 0x0000_0004_0308_0005u64;
    assert!(ka != kb && hdr_cache_slot(ka) == hdr_cache_slot(kb) && hdr_cache_slot(ka) < 8);
    let ab_payloads: Vec<Vec<u8>> = vec![
        vec![5, 0, 1, 2, 4, 0x11, 0xfe, 0xd4, 0xff, 0xfe, 0x1d, 0xc0],
        vec![5, 0, 8, 3, 4, 0x00, 0x01, 0xf4, 0x00, 0x0f, 0x12, 0x06],
        vec![5, 0, 1, 2, 4, 0x22, 0xff, 0xfe, 0x00, 0x0b, 0xde, 0x31],
        vec![5, 0, 8, 3, 4, 0xfe, 0xee, 0x90, 0xff, 0xff, 0xff, 0xd6],
    ];
    let ab_v0: [i64; 4] = [-300, 500, -2, -70_000];
    let ab_v1: [i64; 4] = [-123_456, 987_654, 777_777, -42];
    let mut ab = vec![0xee; 32];
    let ab_slot = hdr_cache_slot(ka);
    let ab_keys: [u64; 4] = [ka, kb, ka, kb];
    let mut ai = 0u64;
    for pl in ab_payloads.iter() {
        for j in 0u64..12 {
            ab[j as usize] = pl[j as usize];
        }
        let mut v0 = 777i64;
        let mut v1 = -888i64;
        assert!(decode_local_int2(
            &ab, 32, 0, 12, 7, 2, 3, 4, &mut hc, &mut v0, &mut v1
        ));
        assert!(v0 == ab_v0[ai as usize] && v1 == ab_v1[ai as usize]);
        assert_eq!(hc.keys[ab_slot as usize], ab_keys[ai as usize]);
        ai += 1;
    }
    // Corrupt total mismatch after warming A ([5,0,1,2,4], total 12) leaves outputs untouched.
    let mut warm = vec![0xee; 32];
    warm[0] = 5;
    warm[1] = 0;
    warm[2] = 1;
    warm[3] = 2;
    warm[4] = 4;
    warm[5] = 0x11;
    warm[6] = 0xff;
    warm[7] = 0xfe;
    warm[8] = 0x00;
    warm[9] = 0x12;
    warm[10] = 0xd6;
    warm[11] = 0x87;
    let mut v0w = 0i64;
    let mut v1w = 0i64;
    assert!(decode_local_int2(
        &warm, 32, 0, 12, 5, 2, 3, 4, &mut hc, &mut v0w, &mut v1w
    ));
    assert!(v0w == -2 && v1w == 1_234_567);
    let bad13 = &(&warm)[..13];
    v0w = 777;
    v1w = -888;
    assert!(!decode_local_int2(
        bad13, 13, 0, 13, 5, 2, 3, 4, &mut hc, &mut v0w, &mut v1w
    ));
    assert!(v0w == 777 && v1w == -888);
    v0w = 777;
    v1w = -888;
    assert!(!decode_local_int2(
        bad13, 13, 0, 11, 5, 2, 3, 4, &mut hc, &mut v0w, &mut v1w
    ));
    assert!(v0w == 777 && v1w == -888);
    // NULL (st=0) and REAL (st=7) after warming reject and leave outputs untouched.
    let mut rn = vec![0xee; 24];
    rn[0] = 5;
    rn[1] = 0;
    rn[2] = 1;
    rn[3] = 0;
    rn[4] = 4;
    rn[5] = 0x11;
    rn[6] = 0;
    rn[7] = 0;
    rn[8] = 0;
    rn[9] = 0;
    v0w = 777;
    v1w = -888;
    assert!(!decode_local_int2(
        &rn, 24, 0, 10, 5, 2, 3, 4, &mut hc, &mut v0w, &mut v1w
    ));
    assert!(v0w == 777 && v1w == -888);
    let mut rr = vec![0xee; 32];
    rr[0] = 5;
    rr[1] = 0;
    rr[2] = 1;
    rr[3] = 7;
    rr[4] = 4;
    v0w = 777;
    v1w = -888;
    assert!(!decode_local_int2(
        &rr, 32, 0, 18, 5, 2, 3, 4, &mut hc, &mut v0w, &mut v1w
    ));
    assert!(v0w == 777 && v1w == -888);
    let mut r0 = vec![0; 16];
    r0[0] = 0;
    v0w = 777;
    v1w = -888;
    assert!(!decode_local_int2(
        &r0, 16, 0, 1, 5, 2, 3, 4, &mut hc, &mut v0w, &mut v1w
    ));
    assert!(v0w == 777 && v1w == -888);
    // hdr_len=1 with both slots ROWID and no fields.
    let mut one = vec![0; 16];
    one[0] = 1;
    let mut hc_one = Int2HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    v0w = 0;
    v1w = 0;
    assert!(decode_local_int2(
        &one,
        16,
        0,
        1,
        -77,
        RANGE_ROWID,
        RANGE_ROWID,
        0,
        &mut hc_one,
        &mut v0w,
        &mut v1w
    ));
    assert!(v0w == -77 && v1w == -77);
    v0w = 0;
    v1w = 0;
    assert!(decode_local_int2(
        &one,
        16,
        0,
        1,
        -77,
        RANGE_ROWID,
        RANGE_ROWID,
        0,
        &mut hc_one,
        &mut v0w,
        &mut v1w
    ));
    assert!(v0w == -77 && v1w == -77);
    assert_eq!(hc_one.keys[hdr_cache_slot(1) as usize], 1);
    v0w = 0;
    v1w = 0;
    assert!(decode_local_int2(
        &(&one)[..1],
        1,
        0,
        1,
        -77,
        RANGE_ROWID,
        RANGE_ROWID,
        0,
        &mut hc_one,
        &mut v0w,
        &mut v1w
    ));
    assert!(v0w == -77 && v1w == -77);
    assert_eq!(hc_one.keys[hdr_cache_slot(1) as usize], 1);
    let mut hc_one_fresh = Int2HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    v0w = 0;
    v1w = 0;
    assert!(decode_local_int2(
        &(&one)[..1],
        1,
        0,
        1,
        -77,
        RANGE_ROWID,
        RANGE_ROWID,
        0,
        &mut hc_one_fresh,
        &mut v0w,
        &mut v1w
    ));
    assert!(v0w == -77 && v1w == -77);
    for si_k in 0u64..8 {
        assert_eq!(hc_one_fresh.keys[si_k as usize], 0);
    }
    // hdr_len=8 (cached) warmed and hit twice, including exact-length slice u=15.
    let mut r8 = vec![0xee; 32];
    r8[0] = 8;
    r8[1] = 0;
    r8[2] = 1;
    r8[3] = 2;
    r8[4] = 1;
    r8[5] = 1;
    r8[6] = 1;
    r8[7] = 1;
    r8[8] = 0x11;
    r8[9] = 0xfe;
    r8[10] = 0xfd;
    r8[11] = 0x7a;
    r8[12] = 0x22;
    r8[13] = 0x33;
    r8[14] = 0x44;
    v0w = 0;
    v1w = 0;
    assert!(decode_local_int2(
        &r8, 32, 0, 15, 5, 2, 3, 4, &mut hc, &mut v0w, &mut v1w
    ));
    assert!(v0w == -259 && v1w == 122);
    let kr8 = hdr_cache_key(load_u64_le(&r8, 0));
    assert!(kr8 != 0);
    assert!(
        hc.keys[hdr_cache_slot(kr8) as usize] == kr8
            && (hc.meta[hdr_cache_slot(kr8) as usize] & 0xff) == 15
    );
    v0w = 0;
    v1w = 0;
    assert!(decode_local_int2(
        &r8, 32, 0, 15, 5, 2, 3, 4, &mut hc, &mut v0w, &mut v1w
    ));
    assert!(v0w == -259 && v1w == 122);
    v0w = 0;
    v1w = 0;
    assert!(decode_local_int2(
        &(&r8)[..15],
        15,
        0,
        15,
        5,
        2,
        3,
        4,
        &mut hc,
        &mut v0w,
        &mut v1w
    ));
    assert!(v0w == -259 && v1w == 122);
    v0w = 0;
    v1w = 0;
    assert!(decode_local_int2(
        &(&r8)[..15],
        15,
        0,
        15,
        5,
        2,
        3,
        4,
        &mut hc,
        &mut v0w,
        &mut v1w
    ));
    assert!(v0w == -259 && v1w == 122);
    // hdr_len=9 uncached miss path, with exact decoded values.
    let mut r9 = vec![0xee; 40];
    r9[0] = 9;
    r9[1] = 0;
    r9[2] = 1;
    r9[3] = 2;
    r9[4] = 1;
    r9[5] = 1;
    r9[6] = 1;
    r9[7] = 1;
    r9[8] = 1;
    r9[9] = 0x11;
    r9[10] = 0x12;
    r9[11] = 0x34;
    r9[12] = 0xfb;
    r9[13] = 0x22;
    r9[14] = 0x33;
    r9[15] = 0x44;
    r9[16] = 0x55;
    let mut hc_r9 = Int2HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    v0w = 0;
    v1w = 0;
    assert!(decode_local_int2(
        &r9, 40, 0, 17, 5, 2, 3, 4, &mut hc_r9, &mut v0w, &mut v1w
    ));
    assert!(v0w == 4660 && v1w == -5);
    for si_k in 0u64..8 {
        assert!(hc_r9.keys[si_k as usize] == 0 && hc_r9.meta[si_k as usize] == 0);
    }
    // Very short exact slice total=5/u=5 takes the uncached miss path; padded warms and hits.
    let mut tiny = vec![0xee; 16];
    tiny[0] = 5;
    tiny[1] = 0;
    tiny[2] = 8;
    tiny[3] = 9;
    tiny[4] = 8;
    let mut hc_tiny5 = Int2HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    v0w = 0;
    v1w = 0;
    assert!(decode_local_int2(
        &(&tiny)[..5],
        5,
        0,
        5,
        5,
        2,
        3,
        4,
        &mut hc_tiny5,
        &mut v0w,
        &mut v1w
    ));
    assert!(v0w == 1 && v1w == 0);
    for si_k in 0u64..8 {
        assert_eq!(hc_tiny5.keys[si_k as usize], 0);
    }
    let ktiny = hdr_cache_key(load_u64_le(&tiny, 0));
    assert!(ktiny != 0);
    v0w = 0;
    v1w = 0;
    assert!(decode_local_int2(
        &tiny, 16, 0, 5, 5, 2, 3, 4, &mut hc, &mut v0w, &mut v1w
    ));
    assert!(v0w == 1 && v1w == 0);
    assert_eq!(hc.keys[hdr_cache_slot(ktiny) as usize], ktiny);
    v0w = 0;
    v1w = 0;
    assert!(decode_local_int2(
        &tiny, 16, 0, 5, 5, 2, 3, 4, &mut hc, &mut v0w, &mut v1w
    ));
    assert!(v0w == 1 && v1w == 0);
    assert_eq!(hc.keys[hdr_cache_slot(ktiny) as usize], ktiny);
    // Asymmetric RANGE_ROWID slots: exact-length (u == total) and padded (u = 32), warm + hit each.
    let mut asym = vec![0xee; 32];
    asym[0] = 5;
    asym[1] = 0;
    asym[2] = 1;
    asym[3] = 2;
    asym[4] = 4;
    asym[5] = 0x05;
    asym[6] = 0x01;
    asym[7] = 0x02;
    asym[8] = 0x11;
    asym[9] = 0x22;
    asym[10] = 0x33;
    asym[11] = 0x44;
    let asym_cases: [(u8, u8, i64, i64); 2] = [
        (RANGE_ROWID, 3, -77, 287_454_020),
        (2, RANGE_ROWID, 258, -77),
    ];
    for &(as0, as1, aw0, aw1) in asym_cases.iter() {
        for &apad in [false, true].iter() {
            let mut hca = Int2HdrCache {
                keys: [0; 8],
                meta: [0; 8],
            };
            for _pass in 0..2u64 {
                let mut v0 = 0i64;
                let mut v1 = 0i64;
                let aok = if apad {
                    decode_local_int2(
                        &asym, 32, 0, 12, -77, as0, as1, 4, &mut hca, &mut v0, &mut v1,
                    )
                } else {
                    decode_local_int2(
                        &(&asym)[..12],
                        12,
                        0,
                        12,
                        -77,
                        as0,
                        as1,
                        4,
                        &mut hca,
                        &mut v0,
                        &mut v1,
                    )
                };
                assert!(aok && v0 == aw0 && v1 == aw1);
            }
        }
    }
    // need=2 rejects on a fresh cache leaving outputs untouched and no slots written.
    let mut hcn = Int2HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    let mut v0t = 777i64;
    let mut v1t = -888i64;
    assert!(!decode_local_int2(
        &warm, 32, 0, 12, 5, 1, 2, 2, &mut hcn, &mut v0t, &mut v1t
    ));
    assert!(v0t == 777 && v1t == -888);
    for si_k in 0u64..8 {
        assert_eq!(hcn.keys[si_k as usize], 0);
    }
    // hct stays strictly on (s0=1, s1=2, need=3).
    let mut hct = Int2HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    v0t = 0;
    v1t = 0;
    assert!(decode_local_int2(
        &warm, 32, 0, 12, 5, 1, 2, 3, &mut hct, &mut v0t, &mut v1t
    ));
    assert!(v0t == 17 && v1t == -2);
    let s_ka = hdr_cache_slot(ka);
    assert!(hct.keys[s_ka as usize] == ka && (hct.meta[s_ka as usize] & 0xff) == 12);
    let m_ka = hct.meta[s_ka as usize];
    v0t = 0;
    v1t = 0;
    assert!(decode_local_int2(
        &warm, 32, 0, 13, 5, 1, 2, 3, &mut hct, &mut v0t, &mut v1t
    ));
    assert!(v0t == 17 && v1t == -2);
    assert!(hct.keys[s_ka as usize] == ka && hct.meta[s_ka as usize] == m_ka);
    v0t = 0;
    v1t = 0;
    assert!(decode_local_int2(
        &warm, 32, 0, 12, 5, 1, 2, 3, &mut hct, &mut v0t, &mut v1t
    ));
    assert!(v0t == 17 && v1t == -2);
    assert_eq!(hct.keys[s_ka as usize], ka);
    // Reserved tail serial type 10 is rejected by hdr_tail_matches and never cached.
    let mut res10 = vec![0xee; 32];
    res10[0] = 5;
    res10[1] = 0;
    res10[2] = 1;
    res10[3] = 2;
    res10[4] = 10;
    res10[5] = 0x11;
    res10[6] = 0xff;
    res10[7] = 0xfe;
    res10[8] = 0;
    res10[9] = 0;
    res10[10] = 0;
    res10[11] = 0;
    let kres = 0x0000_000a_0201_0005u64;
    assert_eq!(kres, hdr_cache_key(load_u64_le(&res10, 0)));
    let mut hc_res = Int2HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    v0t = 777;
    v1t = -888;
    assert!(decode_local_int2(
        &res10,
        32,
        0,
        12,
        5,
        1,
        2,
        3,
        &mut hc_res,
        &mut v0t,
        &mut v1t
    ));
    assert!(v0t == 17 && v1t == -2);
    for si_k in 0u64..8 {
        assert_eq!(hc_res.keys[si_k as usize], 0);
    }
    // Multi-byte tail serial type 0x80 is rejected the same way and never cached.
    let mut res80 = vec![0xee; 32];
    res80[0] = 5;
    res80[1] = 0;
    res80[2] = 1;
    res80[3] = 2;
    res80[4] = 0x80;
    res80[5] = 0x11;
    res80[6] = 0xff;
    res80[7] = 0xfe;
    res80[8] = 0;
    res80[9] = 0;
    res80[10] = 0;
    res80[11] = 0;
    assert_eq!(hdr_cache_key(load_u64_le(&res80, 0)), 0x0000_0080_0201_0005);
    let mut hc_res80 = Int2HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    v0t = 777;
    v1t = -888;
    assert!(decode_local_int2(
        &res80,
        32,
        0,
        12,
        5,
        1,
        2,
        3,
        &mut hc_res80,
        &mut v0t,
        &mut v1t
    ));
    assert!(v0t == 17 && v1t == -2);
    for si_k in 0u64..8 {
        assert_eq!(hc_res80.keys[si_k as usize], 0);
    }
    // sum_leaf_int_range synthetic page: 13 cells descending from u=256.
    let payloads: Vec<Vec<u8>> = vec![
        vec![5, 0, 1, 2, 4, 0x11, 0xff, 0xfe, 0x00, 0x01, 0x86, 0xa0],
        vec![5, 0, 8, 3, 4, 0x00, 0x01, 0x2c, 0x00, 0x07, 0xa1, 0x20],
        vec![5, 0, 1, 0, 4, 0x11, 0x00, 0x00, 0x00, 0x00],
        vec![
            8, 0, 1, 2, 1, 1, 1, 1, 0x11, 0xfe, 0xfd, 0x22, 0x33, 0x44, 0x55,
        ],
        vec![
            9, 0, 1, 2, 1, 1, 1, 1, 1, 0x11, 0x04, 0xd2, 0x22, 0x33, 0x44, 0x55, 0x66,
        ],
        vec![5, 0, 1, 8, 4, 0x11, 0x00, 0x00, 0x00, 0x00],
        vec![5, 0, 1, 9, 4, 0x11, 0x00, 0x00, 0x00, 0x00],
        vec![5, 0, 1, 2, 4, 0x12, 0x00, 0x6f, 0x00, 0x00, 0x00, 0x2a],
        vec![5, 0, 8, 3, 4, 0xff, 0xa9, 0x32, 0x00, 0x00, 0x00, 0x2a],
        vec![5, 0, 1, 2, 4, 0x13, 0x00, 0x07, 0xff, 0xff, 0xff, 0xff],
        vec![5, 0, 9, 2, 4, 0x02, 0x2b, 0x00, 0x00, 0x00, 0x2a],
        vec![5, 0, 9, 3, 4, 0xfe, 0xee, 0x90, 0x00, 0x00, 0x00, 0x2a],
        vec![5, 0, 8, 9, 8],
    ];
    let mut pg = vec![0; 256];
    let mut cursor = 256u64;
    let mut count = 0u64;
    for pl in payloads.iter() {
        let total = pl.len() as u64;
        let off = cursor - (2 + total);
        assert!(off >= 64);
        pg[off as usize] = total as u8;
        pg[(off + 1) as usize] = (count + 1) as u8;
        for j in 0u64..total {
            pg[(off + 2 + j) as usize] = pl[j as usize];
        }
        let ptr = count << 1;
        pg[ptr as usize] = (off >> 8) as u8;
        pg[(ptr + 1) as usize] = (off & 0xff) as u8;
        cursor = off;
        count += 1;
    }
    assert!(count == 13 && cursor >= 64);
    let mut hc1 = Int1HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    let mut acc = 0i64;
    let mut seen = 0u64;
    assert!(sum_leaf_int_range(
        &pg, 256, 0, 64, 0, 13, 2, 4, &mut hc1, &mut acc, &mut seen
    ));
    assert!(acc == -90_274 && seen == 12);
    acc = 0;
    seen = 0;
    assert!(sum_leaf_int_range(
        &pg, 256, 0, 64, 0, 13, 2, 4, &mut hc1, &mut acc, &mut seen
    ));
    assert!(acc == -90_274 && seen == 12);
    let k_s9 = 0x0000_0004_0209_0005u64;
    assert!(
        hc1.keys[hdr_cache_slot(ka) as usize] == ka
            && (hc1.meta[hdr_cache_slot(ka) as usize] & 0xff) == 12
    );
    assert!(
        hdr_cache_slot(k_s9) != hdr_cache_slot(ka)
            && hc1.keys[hdr_cache_slot(k_s9) as usize] == k_s9
    );
    // payloads[11] also hashes to slot 4, so isolate the null shape in a fresh cache.
    let mut hc_null = Int1HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    acc = 0;
    seen = 0;
    assert!(sum_leaf_int_range(
        &pg,
        256,
        0,
        64,
        2,
        3,
        2,
        4,
        &mut hc_null,
        &mut acc,
        &mut seen
    ));
    assert!(acc == 0 && seen == 0);
    for si_k in 0u64..8 {
        assert!(hc_null.keys[si_k as usize] == 0 && hc_null.meta[si_k as usize] == 0);
    }
    // Tiny 5-byte cell flush against u reuses the same hc and exercises rem < 8.
    let mut tp = vec![0; 64];
    tp[0] = 0;
    tp[1] = 57;
    tp[57] = 5;
    tp[58] = 9;
    tp[59] = 5;
    tp[60] = 0;
    tp[61] = 8;
    tp[62] = 9;
    tp[63] = 8;
    acc = 0;
    seen = 0;
    assert!(sum_leaf_int_range(
        &tp, 64, 0, 32, 0, 1, 2, 4, &mut hc1, &mut acc, &mut seen
    ));
    assert!(acc == 1 && seen == 1);
    // Corrupt total mismatch on a second call reusing the warmed hc returns false.
    let mut cp = vec![0; 64];
    cp[0] = 0;
    cp[1] = 49;
    cp[49] = 13;
    cp[50] = 3;
    cp[51] = 5;
    cp[52] = 0;
    cp[53] = 1;
    cp[54] = 2;
    cp[55] = 4;
    acc = 0;
    seen = 0;
    assert!(!sum_leaf_int_range(
        &cp, 64, 0, 32, 0, 1, 2, 4, &mut hc1, &mut acc, &mut seen
    ));
    assert!(acc == 0 && seen == 0);
    assert!(
        hc1.keys[hdr_cache_slot(ka) as usize] == ka
            && (hc1.meta[hdr_cache_slot(ka) as usize] & 0xff) == 12
    );
    // Signed overflow on a cached row holding 5: acc = MAX - 1 must return false.
    let mut opg = vec![0; 64];
    opg[0] = 0;
    opg[1] = 32;
    opg[32] = 12;
    opg[33] = 1;
    opg[34] = 5;
    opg[35] = 0;
    opg[36] = 1;
    opg[37] = 2;
    opg[38] = 4;
    opg[39] = 0x11;
    opg[40] = 0x00;
    opg[41] = 0x05;
    opg[42] = 0;
    opg[43] = 0;
    opg[44] = 0;
    opg[45] = 0;
    acc = 0;
    seen = 0;
    assert!(sum_leaf_int_range(
        &opg, 64, 0, 32, 0, 1, 2, 4, &mut hc1, &mut acc, &mut seen
    ));
    assert!(acc == 5 && seen == 1);
    assert_eq!(hc1.keys[hdr_cache_slot(ka) as usize], ka);
    acc = i64::MAX - 1;
    seen = 3;
    assert!(!sum_leaf_int_range(
        &opg, 64, 0, 32, 0, 1, 2, 4, &mut hc1, &mut acc, &mut seen
    ));
    assert!(acc == i64::MAX - 1 && seen == 3);
    // Fresh-cache miss overflow leaves acc/seen untouched and does not cache the shape.
    let mut hco = Int1HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    acc = i64::MAX - 1;
    seen = 7;
    assert!(!sum_leaf_int_range(
        &opg, 64, 0, 32, 0, 1, 2, 4, &mut hco, &mut acc, &mut seen
    ));
    assert!(acc == i64::MAX - 1 && seen == 7);
    assert!(
        hco.keys[hdr_cache_slot(ka) as usize] == 0 && hco.meta[hdr_cache_slot(ka) as usize] == 0
    );
    // Negative overflow on both fresh miss and warmed hit.
    let mut opg_neg = vec![0; 64];
    opg_neg[0] = 0;
    opg_neg[1] = 32;
    opg_neg[32] = 12;
    opg_neg[33] = 1;
    opg_neg[34] = 5;
    opg_neg[35] = 0;
    opg_neg[36] = 1;
    opg_neg[37] = 2;
    opg_neg[38] = 4;
    opg_neg[39] = 0x11;
    opg_neg[40] = 0xff;
    opg_neg[41] = 0xfe;
    opg_neg[42] = 0;
    opg_neg[43] = 0;
    opg_neg[44] = 0;
    opg_neg[45] = 0;
    let mut hcneg = Int1HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    acc = i64::MIN + 1;
    seen = 4;
    assert!(!sum_leaf_int_range(
        &opg_neg, 64, 0, 32, 0, 1, 2, 4, &mut hcneg, &mut acc, &mut seen
    ));
    assert!(acc == i64::MIN + 1 && seen == 4);
    assert!(
        hcneg.keys[hdr_cache_slot(ka) as usize] == 0
            && hcneg.meta[hdr_cache_slot(ka) as usize] == 0
    );
    acc = 0;
    seen = 0;
    assert!(sum_leaf_int_range(
        &opg_neg, 64, 0, 32, 0, 1, 2, 4, &mut hc1, &mut acc, &mut seen
    ));
    assert!(acc == -2 && seen == 1);
    assert_eq!(hc1.keys[hdr_cache_slot(ka) as usize], ka);
    acc = i64::MIN + 1;
    seen = 5;
    assert!(!sum_leaf_int_range(
        &opg_neg, 64, 0, 32, 0, 1, 2, 4, &mut hc1, &mut acc, &mut seen
    ));
    assert!(acc == i64::MIN + 1 && seen == 5);
    // RANGE_ROWID sums 1, 2, and 3-byte rowid varints accurately.
    let mut rp = vec![0; 128];
    rp[0] = 0;
    rp[1] = 121;
    rp[121] = 5;
    rp[122] = 5;
    rp[2] = 0;
    rp[3] = 113;
    rp[113] = 5;
    rp[114] = 0x82;
    rp[115] = 0x2c;
    rp[4] = 0;
    rp[5] = 106;
    rp[106] = 5;
    rp[107] = 127;
    rp[6] = 0;
    rp[7] = 97;
    rp[97] = 5;
    rp[98] = 0x81;
    rp[99] = 0x80;
    rp[100] = 0x00;
    let mut hcr = Int1HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    acc = 0;
    seen = 0;
    assert!(sum_leaf_int_range(
        &rp,
        128,
        0,
        32,
        0,
        4,
        RANGE_ROWID,
        0,
        &mut hcr,
        &mut acc,
        &mut seen
    ));
    assert!(acc == 16_816 && seen == 4);
    Ok(())
}

#[test]
fn scan_index_leaf_int_eq_matches_compact_integer_keys_and_stops_for_fallback_on_other_cells()
-> TestResult {
    let mut page = vec![0; 512];
    // Compact PAGE_LEAF_INDEX cells: [len, 3, t0, t1, key..., rowid...].
    // Valid pointer at offset 4 (inside the 8-byte page header) to isolate the first >= 8 check.
    page[4] = 0;
    page[5] = 128;
    // Slot 0 at 128: (key=7, rowid=10)
    page[8] = 0;
    page[9] = 128;
    page[128] = 5;
    page[129] = 3;
    page[130] = 1;
    page[131] = 1;
    page[132] = 7;
    page[133] = 10;
    // Slot 1 at 144: (key=7, rowid=20)
    page[10] = 0;
    page[11] = 144;
    page[144] = 5;
    page[145] = 3;
    page[146] = 1;
    page[147] = 1;
    page[148] = 7;
    page[149] = 20;
    // Slot 2 at 506..512 (tail of page, exercises fast_page_int_short): (key=7, rowid=30)
    page[12] = 1;
    page[13] = 250;
    page[506] = 5;
    page[507] = 3;
    page[508] = 1;
    page[509] = 1;
    page[510] = 7;
    page[511] = 30;
    // Slot 3 at 160: (key=8, rowid=40)
    page[14] = 0;
    page[15] = 160;
    page[160] = 5;
    page[161] = 3;
    page[162] = 1;
    page[163] = 1;
    page[164] = 8;
    page[165] = 40;
    let h = PageLayout {
        kind: PAGE_LEAF_INDEX,
        first: 8,
        count: 4,
        content: 128,
    };
    let mut rids = [0i64; 4];
    let mut ats = [0i64; 4];
    let (m, next_at, done) = scan_index_leaf_int_eq(&page, h, 0, 7, 0, 100, 4, &mut rids, &mut ats);
    assert_eq!(m, 3);
    assert_eq!(next_at, 3);
    assert!(done);
    assert!(rids[0] == 10 && rids[1] == 20 && rids[2] == 30);
    assert!(ats[0] == 1 && ats[1] == 2 && ats[2] == 3);
    let (mf, nf, df) = scan_index_leaf_int_eq(&page, h, 0, 7, 15, 25, 4, &mut rids, &mut ats);
    assert_eq!(mf, 1);
    assert_eq!(nf, 3);
    assert!(df);
    assert_eq!(rids[0], 20);
    assert_eq!(ats[0], 2);
    let (mc, nc, dc) = scan_index_leaf_int_eq(&page, h, 0, 7, 0, 100, 2, &mut rids, &mut ats);
    assert_eq!(mc, 2);
    assert_eq!(nc, 2);
    assert!(!dc);
    let h3 = PageLayout {
        kind: PAGE_LEAF_INDEX,
        first: 8,
        count: 3,
        content: 128,
    };
    let (me, ne, de) = scan_index_leaf_int_eq(&page, h3, 0, 7, 0, 100, 3, &mut rids, &mut ats);
    assert_eq!(me, 3);
    assert_eq!(ne, 3);
    assert!(de);
    let (ok2, k2, r2) = read_arity1_int_cell(&page, h, 2);
    assert!(ok2);
    assert_eq!(k2, 7);
    assert_eq!(r2, 30);
    assert!(!read_arity1_int_cell(&page, h, 4).0);
    let hbad = PageLayout {
        kind: PAGE_LEAF_INDEX,
        first: 4,
        count: 1,
        content: 128,
    };
    assert!(!read_arity1_int_cell(&page, hbad, 0).0);
    // Serial 8 (0) and 9 (1) constant integers, followed by REAL (7), NULL (0), or TEXT (15).
    let bad: [(u8, u8); 3] = [(7, 12), (0, 4), (15, 5)];
    let hb = PageLayout {
        kind: PAGE_LEAF_INDEX,
        first: 8,
        count: 2,
        content: 128,
    };
    for &(st, total) in bad.iter() {
        let mut bp = vec![0; 512];
        // Slot 0: (key=0 [serial 8], rowid=1 [serial 9])
        bp[8] = 0;
        bp[9] = 128;
        bp[128] = 3;
        bp[129] = 3;
        bp[130] = 8;
        bp[131] = 9;
        // Slot 1: non-integer key serial type
        bp[10] = 0;
        bp[11] = 160;
        bp[160] = total;
        bp[161] = 3;
        bp[162] = st;
        bp[163] = 1;
        let (mb, nb, db) = scan_index_leaf_int_eq(&bp, hb, 0, 0, 0, 100, 4, &mut rids, &mut ats);
        assert_eq!(mb, 1);
        assert_eq!(nb, 1);
        assert!(!db);
        assert_eq!(rids[0], 1);
        assert_eq!(ats[0], 1);
    }
    Ok(())
}
