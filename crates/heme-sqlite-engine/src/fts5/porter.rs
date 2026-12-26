use crate::*;

pub const FTS_PORTER_MAX_TOKEN: u64 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FtsTokenizer {
    pub porter: bool,
    /// `0` = keep diacritics, `1` = remove simple (default), `2` = remove all.
    pub remove_diacritics: u8,
}

pub const FTS_DIAC_RD0: [u64; 376] = [
    0x180000e0,
    0x182000e1,
    0x184000e2,
    0x186000e3,
    0x188000e4,
    0x18a000e5,
    0x18e000e7,
    0x190000e8,
    0x192000e9,
    0x194000ea,
    0x196000eb,
    0x198000ec,
    0x19a000ed,
    0x19c000ee,
    0x19e000ef,
    0x1a2000f1,
    0x1a4000f2,
    0x1a6000f3,
    0x1a8000f4,
    0x1aa000f5,
    0x1ac000f6,
    0x1b2000f9,
    0x1b4000fa,
    0x1b6000fb,
    0x1b8000fc,
    0x1ba000fd,
    0x1c0000e0,
    0x1c2000e1,
    0x1c4000e2,
    0x1c6000e3,
    0x1c8000e4,
    0x1ca000e5,
    0x1ce000e7,
    0x1d0000e8,
    0x1d2000e9,
    0x1d4000ea,
    0x1d6000eb,
    0x1d8000ec,
    0x1da000ed,
    0x1dc000ee,
    0x1de000ef,
    0x1e2000f1,
    0x1e4000f2,
    0x1e6000f3,
    0x1e8000f4,
    0x1ea000f5,
    0x1ec000f6,
    0x1f2000f9,
    0x1f4000fa,
    0x1f6000fb,
    0x1f8000fc,
    0x1fa000fd,
    0x1fe000ff,
    0x20000101,
    0x20200101,
    0x20400103,
    0x20600103,
    0x20800105,
    0x20a00105,
    0x20c00107,
    0x20e00107,
    0x21000109,
    0x21200109,
    0x2140010b,
    0x2160010b,
    0x2180010d,
    0x21a0010d,
    0x21c0010f,
    0x21e0010f,
    0x22400113,
    0x22600113,
    0x22800115,
    0x22a00115,
    0x22c00117,
    0x22e00117,
    0x23000119,
    0x23200119,
    0x2340011b,
    0x2360011b,
    0x2380011d,
    0x23a0011d,
    0x23c0011f,
    0x23e0011f,
    0x24000121,
    0x24200121,
    0x24400123,
    0x24600123,
    0x24800125,
    0x24a00125,
    0x25000129,
    0x25200129,
    0x2540012b,
    0x2560012b,
    0x2580012d,
    0x25a0012d,
    0x25c0012f,
    0x25e0012f,
    0x26000130,
    0x26800135,
    0x26a00135,
    0x26c00137,
    0x26e00137,
    0x2720013a,
    0x2740013a,
    0x2760013c,
    0x2780013c,
    0x27a0013e,
    0x27c0013e,
    0x28600144,
    0x28800144,
    0x28a00146,
    0x28c00146,
    0x28e00148,
    0x29000148,
    0x2980014d,
    0x29a0014d,
    0x29c0014f,
    0x29e0014f,
    0x2a000151,
    0x2a200151,
    0x2a800155,
    0x2aa00155,
    0x2ac00157,
    0x2ae00157,
    0x2b000159,
    0x2b200159,
    0x2b40015b,
    0x2b60015b,
    0x2b80015d,
    0x2ba0015d,
    0x2bc0015f,
    0x2be0015f,
    0x2c000161,
    0x2c200161,
    0x2c400163,
    0x2c600163,
    0x2c800165,
    0x2ca00165,
    0x2d000169,
    0x2d200169,
    0x2d40016b,
    0x2d60016b,
    0x2d80016d,
    0x2da0016d,
    0x2dc0016f,
    0x2de0016f,
    0x2e000171,
    0x2e200171,
    0x2e400173,
    0x2e600173,
    0x2e800175,
    0x2ea00175,
    0x2ec00177,
    0x2ee00177,
    0x2f0000ff,
    0x2f20017a,
    0x2f40017a,
    0x2f60017c,
    0x2f80017c,
    0x2fa0017e,
    0x2fc0017e,
    0x340001a1,
    0x342001a1,
    0x35e001b0,
    0x360001b0,
    0x39a001ce,
    0x39c001ce,
    0x39e001d0,
    0x3a0001d0,
    0x3a2001d2,
    0x3a4001d2,
    0x3a6001d4,
    0x3a8001d4,
    0x3cc001e7,
    0x3ce001e7,
    0x3d0001e9,
    0x3d2001e9,
    0x3d4001eb,
    0x3d6001eb,
    0x3e0001f0,
    0x3e8001f5,
    0x3ea001f5,
    0x3f0001f9,
    0x3f2001f9,
    0x40000201,
    0x40200201,
    0x40400203,
    0x40600203,
    0x40800205,
    0x40a00205,
    0x40c00207,
    0x40e00207,
    0x41000209,
    0x41200209,
    0x4140020b,
    0x4160020b,
    0x4180020d,
    0x41a0020d,
    0x41c0020f,
    0x41e0020f,
    0x42000211,
    0x42200211,
    0x42400213,
    0x42600213,
    0x42800215,
    0x42a00215,
    0x42c00217,
    0x42e00217,
    0x43000219,
    0x43200219,
    0x4340021b,
    0x4360021b,
    0x43c0021f,
    0x43e0021f,
    0x44c00227,
    0x44e00227,
    0x45000229,
    0x45200229,
    0x45c0022f,
    0x45e0022f,
    0x46400233,
    0x46600233,
    0x3c0001e01,
    0x3c0201e01,
    0x3c0401e03,
    0x3c0601e03,
    0x3c0801e05,
    0x3c0a01e05,
    0x3c0c01e07,
    0x3c0e01e07,
    0x3c1401e0b,
    0x3c1601e0b,
    0x3c1801e0d,
    0x3c1a01e0d,
    0x3c1c01e0f,
    0x3c1e01e0f,
    0x3c2001e11,
    0x3c2201e11,
    0x3c2401e13,
    0x3c2601e13,
    0x3c3001e19,
    0x3c3201e19,
    0x3c3401e1b,
    0x3c3601e1b,
    0x3c3c01e1f,
    0x3c3e01e1f,
    0x3c4001e21,
    0x3c4201e21,
    0x3c4401e23,
    0x3c4601e23,
    0x3c4801e25,
    0x3c4a01e25,
    0x3c4c01e27,
    0x3c4e01e27,
    0x3c5001e29,
    0x3c5201e29,
    0x3c5401e2b,
    0x3c5601e2b,
    0x3c5801e2d,
    0x3c5a01e2d,
    0x3c6001e31,
    0x3c6201e31,
    0x3c6401e33,
    0x3c6601e33,
    0x3c6801e35,
    0x3c6a01e35,
    0x3c6c01e37,
    0x3c6e01e37,
    0x3c7401e3b,
    0x3c7601e3b,
    0x3c7801e3d,
    0x3c7a01e3d,
    0x3c7c01e3f,
    0x3c7e01e3f,
    0x3c8001e41,
    0x3c8201e41,
    0x3c8401e43,
    0x3c8601e43,
    0x3c8801e45,
    0x3c8a01e45,
    0x3c8c01e47,
    0x3c8e01e47,
    0x3c9001e49,
    0x3c9201e49,
    0x3c9401e4b,
    0x3c9601e4b,
    0x3ca801e55,
    0x3caa01e55,
    0x3cac01e57,
    0x3cae01e57,
    0x3cb001e59,
    0x3cb201e59,
    0x3cb401e5b,
    0x3cb601e5b,
    0x3cbc01e5f,
    0x3cbe01e5f,
    0x3cc001e61,
    0x3cc201e61,
    0x3cc401e63,
    0x3cc601e63,
    0x3cd401e6b,
    0x3cd601e6b,
    0x3cd801e6d,
    0x3cda01e6d,
    0x3cdc01e6f,
    0x3cde01e6f,
    0x3ce001e71,
    0x3ce201e71,
    0x3ce401e73,
    0x3ce601e73,
    0x3ce801e75,
    0x3cea01e75,
    0x3cec01e77,
    0x3cee01e77,
    0x3cf801e7d,
    0x3cfa01e7d,
    0x3cfc01e7f,
    0x3cfe01e7f,
    0x3d0001e81,
    0x3d0201e81,
    0x3d0401e83,
    0x3d0601e83,
    0x3d0801e85,
    0x3d0a01e85,
    0x3d0c01e87,
    0x3d0e01e87,
    0x3d1001e89,
    0x3d1201e89,
    0x3d1401e8b,
    0x3d1601e8b,
    0x3d1801e8d,
    0x3d1a01e8d,
    0x3d1c01e8f,
    0x3d1e01e8f,
    0x3d2001e91,
    0x3d2201e91,
    0x3d2401e93,
    0x3d2601e93,
    0x3d2801e95,
    0x3d2a01e95,
    0x3d2c01e96,
    0x3d2e01e97,
    0x3d3001e98,
    0x3d3201e99,
    0x3d3601e61,
    0x3d4001ea1,
    0x3d4201ea1,
    0x3d4401ea3,
    0x3d4601ea3,
    0x3d7001eb9,
    0x3d7201eb9,
    0x3d7401ebb,
    0x3d7601ebb,
    0x3d7801ebd,
    0x3d7a01ebd,
    0x3d9001ec9,
    0x3d9201ec9,
    0x3d9401ecb,
    0x3d9601ecb,
    0x3d9801ecd,
    0x3d9a01ecd,
    0x3d9c01ecf,
    0x3d9e01ecf,
    0x3dc801ee5,
    0x3dca01ee5,
    0x3dcc01ee7,
    0x3dce01ee7,
    0x3de401ef3,
    0x3de601ef3,
    0x3de801ef5,
    0x3dea01ef5,
    0x3dec01ef7,
    0x3dee01ef7,
    0x3df001ef9,
    0x3df201ef9,
    0x4256000e5,
];

pub const FTS_DIAC_RD2: [u64; 112] = [
    0x3aa00075,
    0x3ac00075,
    0x3ae00075,
    0x3b000075,
    0x3b200075,
    0x3b400075,
    0x3b600075,
    0x3b800075,
    0x3bc00061,
    0x3be00061,
    0x3d80006f,
    0x3da0006f,
    0x3f400061,
    0x3f600061,
    0x4540006f,
    0x4560006f,
    0x4580006f,
    0x45a0006f,
    0x4600006f,
    0x4620006f,
    0x3c1000063,
    0x3c1200063,
    0x3c2800065,
    0x3c2a00065,
    0x3c2c00065,
    0x3c2e00065,
    0x3c3800065,
    0x3c3a00065,
    0x3c5c00069,
    0x3c5e00069,
    0x3c700006c,
    0x3c720006c,
    0x3c980006f,
    0x3c9a0006f,
    0x3c9c0006f,
    0x3c9e0006f,
    0x3ca00006f,
    0x3ca20006f,
    0x3ca40006f,
    0x3ca60006f,
    0x3cb800072,
    0x3cba00072,
    0x3cc800073,
    0x3cca00073,
    0x3ccc00073,
    0x3cce00073,
    0x3cd000073,
    0x3cd200073,
    0x3cf000075,
    0x3cf200075,
    0x3cf400075,
    0x3cf600075,
    0x3d4800061,
    0x3d4a00061,
    0x3d4c00061,
    0x3d4e00061,
    0x3d5000061,
    0x3d5200061,
    0x3d5400061,
    0x3d5600061,
    0x3d5800061,
    0x3d5a00061,
    0x3d5c00061,
    0x3d5e00061,
    0x3d6000061,
    0x3d6200061,
    0x3d6400061,
    0x3d6600061,
    0x3d6800061,
    0x3d6a00061,
    0x3d6c00061,
    0x3d6e00061,
    0x3d7c00065,
    0x3d7e00065,
    0x3d8000065,
    0x3d8200065,
    0x3d8400065,
    0x3d8600065,
    0x3d8800065,
    0x3d8a00065,
    0x3d8c00065,
    0x3d8e00065,
    0x3da00006f,
    0x3da20006f,
    0x3da40006f,
    0x3da60006f,
    0x3da80006f,
    0x3daa0006f,
    0x3dac0006f,
    0x3dae0006f,
    0x3db00006f,
    0x3db20006f,
    0x3db40006f,
    0x3db60006f,
    0x3db80006f,
    0x3dba0006f,
    0x3dbc0006f,
    0x3dbe0006f,
    0x3dc00006f,
    0x3dc20006f,
    0x3dc40006f,
    0x3dc60006f,
    0x3dd000075,
    0x3dd200075,
    0x3dd400075,
    0x3dd600075,
    0x3dd800075,
    0x3dda00075,
    0x3ddc00075,
    0x3dde00075,
    0x3de000075,
    0x3de200075,
];

pub fn fts_diac_lookup(table: &[u64], cp: u32) -> Option<u32> {
    let key: u64 = (cp as u64) << 21u64;
    let mut lo: u64 = 0;
    let mut hi = table.len() as u64;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let entry = table[mid as usize] & 0xffff_ffff_ffe0_0000;
        if entry < key {
            lo = mid + 1;
        } else if entry > key {
            hi = mid;
        } else {
            return Some((table[mid as usize] & 0x1f_ffff) as u32);
        }
    }
    None
}

pub fn fts_fold_cp_mode(cp: u32, mode: u8) -> u32 {
    if cp < 0x80 {
        return if cp >= 65 && cp <= 90 { cp + 32 } else { cp };
    }
    if mode == 0 {
        if let Some(mapped) = fts_diac_lookup(&FTS_DIAC_RD0, cp) {
            return mapped;
        }
    } else if mode == 2
        && let Some(mapped) = fts_diac_lookup(&FTS_DIAC_RD2, cp)
    {
        return mapped;
    }
    fts_fold_cp(cp)
}

#[inline]
pub fn fts_porter_is_vowel(c: u8, y_is_vowel: bool) -> bool {
    c == b'a' || c == b'e' || c == b'i' || c == b'o' || c == b'u' || (y_is_vowel && c == b'y')
}

pub fn fts_porter_gobble_vc(buf: [u8; 64], off: u64, n: u64, prev_cons: bool) -> u64 {
    let mut cons = prev_cons;
    let mut i: u64 = 0;
    while i < n {
        cons = !fts_porter_is_vowel(buf[(off + i) as usize], cons);
        if !cons {
            break;
        }
        i += 1;
    }
    i += 1;
    while i < n {
        cons = !fts_porter_is_vowel(buf[(off + i) as usize], cons);
        if cons {
            return i + 1;
        }
        i += 1;
    }
    0
}

#[inline]
pub fn fts_porter_m_gt0(buf: [u8; 64], n: u64) -> bool {
    fts_porter_gobble_vc(buf, 0, n, false) != 0
}

#[inline]
pub fn fts_porter_m_gt1(buf: [u8; 64], n: u64) -> bool {
    let k = fts_porter_gobble_vc(buf, 0, n, false);
    k != 0 && fts_porter_gobble_vc(buf, k, n - k, true) != 0
}

#[inline]
pub fn fts_porter_m_eq1(buf: [u8; 64], n: u64) -> bool {
    let k = fts_porter_gobble_vc(buf, 0, n, false);
    k != 0 && fts_porter_gobble_vc(buf, k, n - k, true) == 0
}

pub fn fts_porter_ostar(buf: [u8; 64], n: u64) -> bool {
    if n == 0 {
        return false;
    }
    let last = buf[(n - 1) as usize];
    if last == b'w' || last == b'x' || last == b'y' {
        return false;
    }
    let mut mask: u32 = 0;
    let mut cons = false;
    let mut i: u64 = 0;
    while i < n {
        cons = !fts_porter_is_vowel(buf[i as usize], cons);
        let bit: u32 = if cons { 1 } else { 0 };
        mask = ((mask << 1u32) + bit) & 7;
        i += 1;
    }
    mask == 5
}

#[inline]
pub fn fts_porter_m_gt1_st(buf: [u8; 64], n: u64) -> bool {
    n > 0
        && (buf[(n - 1) as usize] == b's' || buf[(n - 1) as usize] == b't')
        && fts_porter_m_gt1(buf, n)
}

pub fn fts_porter_vowel(buf: [u8; 64], n: u64) -> bool {
    let mut i: u64 = 0;
    while i < n {
        if fts_porter_is_vowel(buf[i as usize], i > 0) {
            return true;
        }
        i += 1;
    }
    false
}

#[inline]
pub fn fts_porter_ends(buf: [u8; 64], n: u64, suf: &[u8]) -> bool {
    if n <= suf.len() as u64 {
        return false;
    }
    let base = n - suf.len() as u64;
    let mut i: u64 = 0;
    while i < suf.len() as u64 {
        if buf[(base + i) as usize] != suf[i as usize] {
            return false;
        }
        i += 1;
    }
    true
}

#[inline]
pub fn fts_porter_set(buf: &mut [u8; 64], stem: u64, rep: &[u8]) -> u64 {
    let mut i: u64 = 0;
    while i < rep.len() as u64 {
        buf[(stem + i) as usize] = rep[i as usize];
        i += 1;
    }
    stem + rep.len() as u64
}

pub fn fts_porter_step1a(buf: [u8; 64], n: u64) -> u64 {
    if n >= 2 && buf[(n - 1) as usize] == b's' {
        if buf[(n - 2) as usize] == b'e' {
            if (n > 4 && buf[(n - 4) as usize] == b's' && buf[(n - 3) as usize] == b's')
                || (n > 3 && buf[(n - 3) as usize] == b'i')
            {
                return n - 2;
            }
            return n - 1;
        } else if buf[(n - 2) as usize] != b's' {
            return n - 1;
        }
    }
    n
}

pub fn fts_porter_step1b(buf: &mut [u8; 64], n: &mut u64) -> bool {
    if *n < 2 {
        return false;
    }
    if buf[(*n - 2) as usize] == b'e' {
        if fts_porter_ends(*buf, *n, b"eed") {
            if fts_porter_m_gt0(*buf, *n - 3) {
                *n = fts_porter_set(buf, *n - 3, b"ee");
            }
        } else if fts_porter_ends(*buf, *n, b"ed") && fts_porter_vowel(*buf, *n - 2) {
            *n -= 2;
            return true;
        }
    } else if buf[(*n - 2) as usize] == b'n'
        && fts_porter_ends(*buf, *n, b"ing")
        && fts_porter_vowel(*buf, *n - 3)
    {
        *n -= 3;
        return true;
    }
    false
}

pub fn fts_porter_step1b2(buf: &mut [u8; 64], n: &mut u64) -> bool {
    if *n < 2 {
        return false;
    }
    match buf[(*n - 2) as usize] {
        b'a' => {
            if fts_porter_ends(*buf, *n, b"at") {
                *n = fts_porter_set(buf, *n - 2, b"ate");
                return true;
            }
        }
        b'b' => {
            if fts_porter_ends(*buf, *n, b"bl") {
                *n = fts_porter_set(buf, *n - 2, b"ble");
                return true;
            }
        }
        b'i' => {
            if fts_porter_ends(*buf, *n, b"iz") {
                *n = fts_porter_set(buf, *n - 2, b"ize");
                return true;
            }
        }
        _ => {}
    }
    false
}

pub fn fts_porter_rule_gt0(buf: &mut [u8; 64], n: &mut u64, suf: &[u8], rep: &[u8]) -> bool {
    if !fts_porter_ends(*buf, *n, suf) {
        return false;
    }
    let stem = *n - suf.len() as u64;
    if fts_porter_m_gt0(*buf, stem) {
        *n = fts_porter_set(buf, stem, rep);
    }
    true
}

pub fn fts_porter_rule_gt1(n: &mut u64, buf: [u8; 64], suf: &[u8]) -> bool {
    if !fts_porter_ends(buf, *n, suf) {
        return false;
    }
    if fts_porter_m_gt1(buf, *n - suf.len() as u64) {
        *n -= suf.len() as u64;
    }
    true
}

pub fn fts_porter_step2(buf: &mut [u8; 64], n: &mut u64) {
    if *n < 2 {
        return;
    }
    match buf[(*n - 2) as usize] {
        b'a' => {
            if !fts_porter_rule_gt0(buf, n, b"ational", b"ate") {
                let _ = fts_porter_rule_gt0(buf, n, b"tional", b"tion");
            }
        }
        b'c' => {
            if !fts_porter_rule_gt0(buf, n, b"enci", b"ence") {
                let _ = fts_porter_rule_gt0(buf, n, b"anci", b"ance");
            }
        }
        b'e' => {
            let _ = fts_porter_rule_gt0(buf, n, b"izer", b"ize");
        }
        b'g' => {
            let _ = fts_porter_rule_gt0(buf, n, b"logi", b"log");
        }
        b'l' => {
            if fts_porter_rule_gt0(buf, n, b"bli", b"ble") {
                return;
            }
            if fts_porter_rule_gt0(buf, n, b"alli", b"al") {
                return;
            }
            if fts_porter_rule_gt0(buf, n, b"entli", b"ent") {
                return;
            }
            if fts_porter_rule_gt0(buf, n, b"eli", b"e") {
                return;
            }
            let _ = fts_porter_rule_gt0(buf, n, b"ousli", b"ous");
        }
        b'o' => {
            if fts_porter_rule_gt0(buf, n, b"ization", b"ize") {
                return;
            }
            if fts_porter_rule_gt0(buf, n, b"ation", b"ate") {
                return;
            }
            let _ = fts_porter_rule_gt0(buf, n, b"ator", b"ate");
        }
        b's' => {
            if fts_porter_rule_gt0(buf, n, b"alism", b"al") {
                return;
            }
            if fts_porter_rule_gt0(buf, n, b"iveness", b"ive") {
                return;
            }
            if fts_porter_rule_gt0(buf, n, b"fulness", b"ful") {
                return;
            }
            let _ = fts_porter_rule_gt0(buf, n, b"ousness", b"ous");
        }
        b't' => {
            if fts_porter_rule_gt0(buf, n, b"aliti", b"al") {
                return;
            }
            if fts_porter_rule_gt0(buf, n, b"iviti", b"ive") {
                return;
            }
            let _ = fts_porter_rule_gt0(buf, n, b"biliti", b"ble");
        }
        _ => {}
    }
}

pub fn fts_porter_step3(buf: &mut [u8; 64], n: &mut u64) {
    if *n < 2 {
        return;
    }
    match buf[(*n - 2) as usize] {
        b'a' => {
            let _ = fts_porter_rule_gt0(buf, n, b"ical", b"ic");
        }
        b's' => {
            let _ = fts_porter_rule_gt0(buf, n, b"ness", b"");
        }
        b't' => {
            if !fts_porter_rule_gt0(buf, n, b"icate", b"ic") {
                let _ = fts_porter_rule_gt0(buf, n, b"iciti", b"ic");
            }
        }
        b'u' => {
            let _ = fts_porter_rule_gt0(buf, n, b"ful", b"");
        }
        b'v' => {
            let _ = fts_porter_rule_gt0(buf, n, b"ative", b"");
        }
        b'z' => {
            let _ = fts_porter_rule_gt0(buf, n, b"alize", b"al");
        }
        _ => {}
    }
}

pub fn fts_porter_step4(buf: [u8; 64], n: &mut u64) {
    if *n < 2 {
        return;
    }
    match buf[(*n - 2) as usize] {
        b'a' => {
            let _ = fts_porter_rule_gt1(n, buf, b"al");
        }
        b'c' => {
            if !fts_porter_rule_gt1(n, buf, b"ance") {
                let _ = fts_porter_rule_gt1(n, buf, b"ence");
            }
        }
        b'e' => {
            let _ = fts_porter_rule_gt1(n, buf, b"er");
        }
        b'i' => {
            let _ = fts_porter_rule_gt1(n, buf, b"ic");
        }
        b'l' => {
            if !fts_porter_rule_gt1(n, buf, b"able") {
                let _ = fts_porter_rule_gt1(n, buf, b"ible");
            }
        }
        b'n' => {
            if fts_porter_rule_gt1(n, buf, b"ant") {
                return;
            }
            if fts_porter_rule_gt1(n, buf, b"ement") {
                return;
            }
            if fts_porter_rule_gt1(n, buf, b"ment") {
                return;
            }
            let _ = fts_porter_rule_gt1(n, buf, b"ent");
        }
        b'o' => {
            if fts_porter_ends(buf, *n, b"ion") {
                if fts_porter_m_gt1_st(buf, *n - 3) {
                    *n -= 3;
                }
            } else {
                let _ = fts_porter_rule_gt1(n, buf, b"ou");
            }
        }
        b's' => {
            let _ = fts_porter_rule_gt1(n, buf, b"ism");
        }
        b't' => {
            if !fts_porter_rule_gt1(n, buf, b"ate") {
                let _ = fts_porter_rule_gt1(n, buf, b"iti");
            }
        }
        b'u' => {
            let _ = fts_porter_rule_gt1(n, buf, b"ous");
        }
        b'v' => {
            let _ = fts_porter_rule_gt1(n, buf, b"ive");
        }
        b'z' => {
            let _ = fts_porter_rule_gt1(n, buf, b"ize");
        }
        _ => {}
    }
}

/// Stem a prefixed FTS5 token (`tok[0] == FTS_TERM_PREFIX`) in place using
/// SQLite's exact FTS5 Porter algorithm (tokens outside `3..=64` bytes pass through).
pub fn fts_porter_stem(tok: &mut Vec<u8>) {
    if tok.len() <= 3 || tok.len() as u64 - 1 > FTS_PORTER_MAX_TOKEN {
        return;
    }
    let mut n = tok.len() as u64 - 1;
    let mut buf = [0; 64];
    let mut i: u64 = 0;
    while i < n {
        buf[i as usize] = tok[(i + 1) as usize];
        i += 1;
    }
    n = fts_porter_step1a(buf, n);
    if fts_porter_step1b(&mut buf, &mut n) && !fts_porter_step1b2(&mut buf, &mut n) && n >= 2 {
        let c = buf[(n - 1) as usize];
        if !fts_porter_is_vowel(c, false)
            && c != b'l'
            && c != b's'
            && c != b'z'
            && c == buf[(n - 2) as usize]
        {
            n -= 1;
        } else if fts_porter_m_eq1(buf, n) && fts_porter_ostar(buf, n) {
            buf[n as usize] = b'e';
            n += 1;
        }
    }
    if n >= 1 && buf[(n - 1) as usize] == b'y' && fts_porter_vowel(buf, n - 1) {
        buf[(n - 1) as usize] = b'i';
    }
    fts_porter_step2(&mut buf, &mut n);
    fts_porter_step3(&mut buf, &mut n);
    fts_porter_step4(buf, &mut n);
    if n >= 1
        && buf[(n - 1) as usize] == b'e'
        && (fts_porter_m_gt1(buf, n - 1)
            || (fts_porter_m_eq1(buf, n - 1) && !fts_porter_ostar(buf, n - 1)))
    {
        n -= 1;
    }
    if n > 1
        && buf[(n - 1) as usize] == b'l'
        && buf[(n - 2) as usize] == b'l'
        && fts_porter_m_gt1(buf, n - 1)
    {
        n -= 1;
    }
    tok.truncate((1 + n) as usize);
    let mut j: u64 = 0;
    while j < n {
        tok[(j + 1) as usize] = buf[j as usize];
        j += 1;
    }
}
