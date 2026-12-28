//! Results must be the same bits on every platform. The tables hold what Blood's `bjq` prints; the
//! checksums cover many more arguments, for which this crate was compared with Blood on macOS.
#![allow(clippy::type_complexity)]
use heme_math::*;

#[rustfmt::skip]
const UNARY: &[(&str, fn(f64) -> f64, [(u64, u64); 6])] = &[
    ("ln", ln, [(0x3fd3333333333333, 0xbff34378fcbda721), (0x3ff000001ad7f29b, 0x3e7ad7f2847b6492), (0x4004000000000000, 0x3fed5240f0e0e078), (0x4023800000000000, 0x400237d7e90af0df), (0x40c81cd6c8b43958, 0x4022d79559791e31), (0x698f5aa543c31387, 0x407cd9d99fc601f5)]),
    ("log1p", log1p, [(0x3fd3333333333333, 0x3fd0ca937be1b9dc), (0x3ff000001ad7f29b, 0x3fe62e4319d22c7f), (0x4004000000000000, 0x3ff40b512eb53d60), (0x4023800000000000, 0x4002ffce9697cf19), (0x40c81cd6c8b43958, 0x4022d79ff745b2fd), (0x698f5aa543c31387, 0x407cd9d99fc601f5)]),
    ("log2", log2, [(0x3fd3333333333333, 0xbffbca9c6f53897b), (0x3ff000001ad7f29b, 0x3e835d0fea5fccb7), (0x4004000000000000, 0x3ff5269e12f346e3), (0x4023800000000000, 0x400a4880f561c0e7), (0x40c81cd6c8b43958, 0x402b2ef5b86e63d0), (0x698f5aa543c31387, 0x4084cfc3c038d78f)]),
    ("log10", log10, [(0x3fd3333333333333, 0xbfe0bb6c34d81502), (0x3ff000001ad7f29b, 0x3e6750e5ca0b1098), (0x4004000000000000, 0x3fd977d95ec10c02), (0x4023800000000000, 0x3fefa5ed0200959e), (0x40c81cd6c8b43958, 0x40105db618083a9e), (0x698f5aa543c31387, 0x40690f4493cb27eb)]),
    ("exp2", exp2, [(0xbfe6666666666666, 0x3fe3b2c47bff8329), (0x3e112e0be826d695, 0x3ff00000002fa1f9), (0x3fb999999999999a, 0x3ff125fbee250664), (0x3ffe666666666666, 0x400ddb680117ab12), (0xc01d333333333333, 0x3f79fdf8bcce533e), (0x403499999999999a, 0x4138406003b2ae63)]),
    ("expm1", expm1, [(0xbfe6666666666666, 0xbfe01bf92311555f), (0x3e112e0be826d695, 0x3e112e0be84bbb51), (0x3fb999999999999a, 0x3fbaec7b35a00d3a), (0x3ffe666666666666, 0x4016be5b1cd863f6), (0xc01d333333333333, 0xbfeffa774ae1b525), (0x403499999999999a, 0x41ca589a676cf7e5)]),
    ("sin", sin, [(0x3fe6666666666666, 0x3fe49d6e694619b8), (0xc00a666666666666, 0x3fc43102cab70c87), (0x402921fb54442d18, 0xbcc1a62633145c07), (0x412e848033333333, 0xbfd04d6d8e2aef7d), (0xc19d6f3455000000, 0xbfefcf2314a9a314), (0x4480f0cf064dd592, 0xbfeb453ab76bf397)]),
    ("cos", cos, [(0x3fe6666666666666, 0x3fe87996529f9d93), (0xc00a666666666666, 0xbfef996f2ca70bb6), (0x402921fb54442d18, 0x3ff0000000000000), (0x412e848033333333, 0x3feef1c5e8cbb69a), (0xc19d6f3455000000, 0xbfbbeb49c329ccda), (0x4480f0cf064dd592, 0x3fe0be2cef01c8f4)]),
    ("tan", tan, [(0x3fe6666666666666, 0x3feaf406c2fc78ae), (0xc00a666666666666, 0xbfc4728c74effcf3), (0x402921fb54442d18, 0xbcc1a62633145c07), (0x412e848033333333, 0xbfd0dbcaa6a1b77b), (0xc19d6f3455000000, 0x40223ab49fbb7af7), (0x4480f0cf064dd592, 0xbffa0f79c1b6b258)]),
    ("asin", asin, [(0xbfeffffde7210be9, 0xbff91c306b2c13ac), (0xbfe051eb851eb852, 0xbfe1203bda719c39), (0x3ee4f8b588e368f1, 0x3ee4f8b588e4e940), (0x3fd3333333333333, 0x3fd380159e14f6ff), (0x3fe6a0902de00d1b, 0x3fe921e737ac9cbd), (0x3fee666666666666, 0x3ff40d41159f3409)]),
    ("acos", acos, [(0xbfeffffde7210be9, 0x40091f15dfb82062), (0xbfe051eb851eb852, 0x4000d90ca0be7d9a), (0x3ee4f8b588e368f1, 0x3ff921f0d7e968a6), (0x3fd3333333333333, 0x3ff441f5ecbeef59), (0x3fe6a0902de00d1b, 0x3fe9220f70dbbd73), (0x3fee666666666666, 0x3fd452e8fa93e43c)]),
    ("atan", atan, [(0x3fe6666666666666, 0x3fe38b112d7bd4ad), (0xc00a666666666666, 0xbff46ccc069c173f), (0x402921fb54442d18, 0x3ff7dcb7c5c399ec), (0x412e848033333333, 0x3ff921fa47d4b4cf), (0xc19d6f3455000000, 0xbff921fb52178c63), (0x4480f0cf064dd592, 0x3ff921fb54442d18)]),
    ("sinh", sinh, [(0xbfe6666666666666, 0xbfe8465153d5bdbd), (0x3e112e0be826d695, 0x3e112e0be826d695), (0x3fb999999999999a, 0x3fb9a487337b59b3), (0x3ffe666666666666, 0x400a253298b81d36), (0xc01d333333333333, 0xc08721326f20d75e), (0x403499999999999a, 0x41ba589a67ecf7e5)]),
    ("cosh", cosh, [(0xbfe6666666666666, 0x3ff4152c1862342f), (0x3e112e0be826d695, 0x3ff0000000000000), (0x3fb999999999999a, 0x3ff0147f40224b38), (0x3ffe666666666666, 0x400b5783a0f8aab7), (0xc01d333333333333, 0x40872133d14e1ef1), (0x403499999999999a, 0x41ba589a67ecf7e5)]),
    ("tanh", tanh, [(0xbfe6666666666666, 0xbfe356fb17af2e91), (0x3e112e0be826d695, 0x3e112e0be826d695), (0x3fb999999999999a, 0x3fb983d7795f413a), (0x3ffe666666666666, 0x3fee997f4c3bcd48), (0xc01d333333333333, 0xbfeffffe15feccb4), (0x403499999999999a, 0x3ff0000000000000)]),
    ("erf", erf, [(0xbfe6666666666666, 0xbfe5b08c21171646), (0x3e112e0be826d695, 0x3e1362a9ffc610dd), (0x3fb999999999999a, 0x3fbcca5ea24fb334), (0x3ffe666666666666, 0x3fefc4f06f2b1c89), (0xc01d333333333333, 0xbff0000000000000), (0x403499999999999a, 0x3ff0000000000000)]),
    ("erfc", erfc, [(0xbfe6666666666666, 0x3ffad846108b8b23), (0x3e112e0be826d695, 0x3fefffffff64eab0), (0x3fb999999999999a, 0x3fec66b42bb6099a), (0x3ffe666666666666, 0x3f7d87c86a71bbb1), (0xc01d333333333333, 0x4000000000000000), (0x403499999999999a, 0x195804110dabac95)]),
    ("jq::libm_cbrt", jq::libm_cbrt, [(0x3fe6666666666666, 0x3fec69b5a72f1a9a), (0xc00a666666666666, 0xbff7d225c580a35f), (0x402921fb54442d18, 0x4002996264e0e3fd), (0x412e848033333333, 0x405900000dfb23a9), (0xc19d6f3455000000, 0xc07f1ef116b74b06), (0x4480f0cf064dd592, 0x41748bd9ae67b4b9)]),
    ("jq::elem_acosh", jq::elem_acosh, [(0x3ff000001ad7f29b, 0x3f3d4effc065cae5), (0x3ffb333333333333, 0x3ff1f8c10d010fe6), (0x400a666666666666, 0x3ffdcffe02484233), (0x4059200000000000, 0x4015368f12b1c523), (0x41cdcd6500000000, 0x40356a9a0b23d188), (0x54c249ad2594c37d, 0x406cf4a23b494965)]),
    ("jq::elem_asinh", jq::elem_asinh, [(0x3fe6666666666666, 0x3fe4e2a4fe9085dd), (0xc00a666666666666, 0xbffe8c62e894d851), (0x402921fb54442d18, 0x4009ce5672c85ff0), (0x412e848033333333, 0x402d046eccdaa21c), (0xc19d6f3455000000, 0xc0335315a3d0d85c), (0x4480f0cf064dd592, 0x4049accd6e153de5)]),
    ("jq::elem_atanh", jq::elem_atanh, [(0xbfeffffde7210be9, 0xc01d046eb8b86c1c), (0xbfe051eb851eb852, 0xbfe201e1dc7b4c9e), (0x3ee4f8b588e368f1, 0x3ee4f8b588e6698e), (0x3fd3333333333333, 0x3fd3cf2b50617c96), (0x3fe6a0902de00d1b, 0x3fec3419f04d56e7), (0x3fee666666666666, 0x3ffd4ef968880dd4)]),
    ("jq::elem_exp10", jq::elem_exp10, [(0xbfe6666666666666, 0x3fc98a13577c93c0), (0x3e112e0be826d695, 0x3ff00000009e3b81), (0x3fb999999999999a, 0x3ff4248ef8fc2604), (0x3ffe666666666666, 0x4053dbb36138c148), (0xc01d333333333333, 0x3e6ae843cfb8a8e0), (0x403499999999999a, 0x443594d8ca5b3122)]),
    ("jq::sp_lgamma", jq::sp_lgamma, [(0x3fe6666666666666, 0x3fd0b20c891cde73), (0xc00a666666666666, 0xbfea611f6cda29c6), (0x402921fb54442d18, 0x4032e643f73cda88), (0x412e848033333333, 0x416871923e6c1f84), (0xc19d6f3455000000, 0xc1e037c1bca0add3), (0x4480f0cf064dd592, 0x44da49c2d568d5d1)]),
    ("jq::sp_tgamma", jq::sp_tgamma, [(0xbfe6666666666666, 0xc011183cf1a167e7), (0x3e112e0be826d695, 0x41cdcd64ffb61dcc), (0x3fb999999999999a, 0x402306ea7b280d87), (0x3ffe666666666666, 0x3feec6c9234e7a92), (0xc01d333333333333, 0x3f3b6b623b4c8263), (0x403499999999999a, 0x43a440700ab53f5c)]),
    ("jq::sp_j0", jq::sp_j0, [(0x3fe6666666666666, 0x3fec32cc34b8cc59), (0xc00a666666666666, 0xbfd608f32ea31780), (0x402921fb54442d18, 0x3fc42933c5cb6506), (0x412e848033333333, 0x3f3a562d5b3617bb), (0xc19d6f3455000000, 0x3f078f4651fa97ad), (0x4480f0cf064dd592, 0xbd805393befd5bf2)]),
    ("jq::sp_j1", jq::sp_j1, [(0x3fe6666666666666, 0x3fd50e44279c0546), (0xc00a666666666666, 0xbfcc3eb334ff3cd8), (0x402921fb54442d18, 0xbfc3c7aa6f9443c7), (0x412e848033333333, 0xbf469633f89534da), (0xc19d6f3455000000, 0xbf0d5dc9bd6b559a), (0x4480f0cf064dd592, 0xbda11076e7b1cb00)]),
    ("jq::sp_y0", jq::sp_y0, [(0x3fd3333333333333, 0xbfe9d52f65f30ce2), (0x3ff000001ad7f29b, 0x3fb69803767a99bc), (0x4004000000000000, 0x3fdfe0628069e15e), (0x4023800000000000, 0x3fbdc6e8deebe204), (0x40c81cd6c8b43958, 0xbf7d69b725320830), (0x698f5aa543c31387, 0xaafa3e07fafd8267)]),
    ("jq::sp_y1", jq::sp_y1, [(0x3fd3333333333333, 0xc002584781bd58a6), (0x3ff000001ad7f29b, 0xbfe8ffb1d92884e3), (0x4004000000000000, 0x3fc2ad720f3af3aa), (0x4023800000000000, 0x3fcde5dc883c1275), (0x40c81cd6c8b43958, 0xbf0030502f35b2d4), (0x698f5aa543c31387, 0x2b18f218319f4c4d)]),
];

#[rustfmt::skip]
const BINARY: &[(&str, fn(f64, f64) -> f64, [(u64, u64, u64); 6])] = &[
    ("pow", pow, [(0x3ff199999999999a, 0x400199999999999a, 0x3ff3bb8a6a77cb2d), (0x3fd3333333333333, 0xc012cccccccccccd, 0x4071ec482594d64e), (0xbffb333333333333, 0x4008000000000000, 0xc013a6e978d4fdf3), (0x4023fae147ae147b, 0x4058f9999999999a, 0x54aa4a2216a22a79), (0x3ee4f8b588e368f1, 0x3fbf7ced916872b0, 0x3fcf0f8415ed1649), (0x4005bf0a8b145769, 0xbfe0000000000000, 0x3fe368b2fc6f960a)]),
    ("atan2", atan2, [(0x3ff0000000000000, 0xc00599999999999a, 0x40064b8b698b6dec), (0xbfd3333333333333, 0x3feccccccccccccd, 0xbfd4978fa3269ee1), (0x3e112e0be826d695, 0xc008000000000000, 0x400921fb5438b910), (0xc01e000000000000, 0xbfc999999999999a, 0xbff98f2ebb0a13f7), (0x41124f8000000000, 0x3f50624dd2f1a9fc, 0x3ff921fb535f1c7a), (0x4000000000000000, 0x4008000000000000, 0x3fe2d0ead6066395)]),
    ("hypot", hypot, [(0x3ff199999999999a, 0x4002666666666666, 0x400465655f122ff6), (0x6974e718d7d7625a, 0x6959155103027606, 0x6975d2b5969a98da), (0x3fb999999999999a, 0xbfe6666666666666, 0x3fe6a09e667f3bcc), (0x01a56e1fc2f8f359, 0x01b56e1fc2f8f359, 0x01b7f5ac55394353), (0x4029000000000000, 0x3f50624dd2f1a9fc, 0x40290000015798ee), (0x400a666666666666, 0x400a666666666666, 0x4012aae9148f5e22)]),
    ("jq::elem_remainder", jq::elem_remainder, [(0x4015333333333333, 0x4000cccccccccccd, 0xbff0000000000002), (0xc01ecccccccccccd, 0x3fd3333333333333, 0x3fb9999999999978), (0x4376345785d8a000, 0x400d99999999999a, 0xbff003f3476cb6a8), (0x3fe0000000000000, 0xbfd3333333333333, 0xbfb9999999999998), (0x4022000000000000, 0x4000000000000000, 0x3ff0000000000000), (0x3ee4f8b588e368f1, 0x401c000000000000, 0x3ee4f8b588e368f1)]),
    ("jq::sp_jn", jq::sp_jn, [(0x0000000000000000, 0x3ff8000000000000, 0x3fe060e46ce9651b), (0x3ff0000000000000, 0x4004000000000000, 0x3fdfd063c84795ff), (0x4000000000000000, 0x4022333333333333, 0x3fc5294d1c1a050c), (0x4008000000000000, 0x3fe6666666666666, 0x3f7c62450da7c941), (0x4014000000000000, 0x403e4ccccccccccd, 0xbfc29f796db1c51e), (0x4028000000000000, 0x402199999999999a, 0x3f9727e4dc80b665)]),
    ("jq::sp_yn", jq::sp_yn, [(0x0000000000000000, 0x3ff8000000000000, 0x3fd87a0b0d068369), (0x3ff0000000000000, 0x4004000000000000, 0x3fc2ad720f3af3aa), (0x4000000000000000, 0x4022333333333333, 0xbfcaebd0b8eb709a), (0x4008000000000000, 0x3fe6666666666666, 0xc02fa392c2273c19), (0x4014000000000000, 0x403e4ccccccccccd, 0xbf877696655d8c12), (0x4028000000000000, 0x402199999999999a, 0xbffc4cd3cf7016bc)]),
];

#[test]
fn unary_functions_give_the_bits_of_blood() {
    for (name, f, rows) in UNARY {
        for &(x, want) in rows {
            let x = f64::from_bits(x);
            let got = f(x);
            assert_eq!(got.to_bits(), want, "{name}({x:?}) = {got:?}");
        }
    }
}

#[test]
fn binary_functions_give_the_bits_of_blood() {
    for (name, f, rows) in BINARY {
        for &(x, y, want) in rows {
            let (x, y) = (f64::from_bits(x), f64::from_bits(y));
            let got = f(x, y);
            assert_eq!(got.to_bits(), want, "{name}({x:?}, {y:?}) = {got:?}");
        }
    }
}

/// Arguments of every size: a third are any bits, the others are everyday numbers.
struct Args(u64);

impl Args {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        let unit = (z >> 12) as f64 / (1u64 << 52) as f64;
        match z % 3 {
            0 => f64::from_bits(z),
            1 => unit * 2.0 - 1.0,
            _ => unit * 60.0 - 30.0,
        }
    }
}

/// FNV-1a over the bits. Processors differ in the sign of a NaN, so all count as one.
fn add(sum: u64, x: f64) -> u64 {
    let bits = if x.is_nan() {
        f64::NAN.to_bits()
    } else {
        x.to_bits()
    };
    bits.to_le_bytes().iter().fold(sum, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

const START: u64 = 0xcbf2_9ce4_8422_2325;

#[test]
fn checksums_over_many_arguments_do_not_depend_on_the_platform() {
    let one: [(&str, fn(f64) -> f64); 2] = [("exp", exp), ("cbrt", cbrt)];
    let mut got = Vec::new();
    for (name, f) in UNARY.iter().map(|r| (r.0, r.1)).chain(one) {
        let mut args = Args(1);
        let sum = (0..4096).fold(START, |h, _| add(h, f(args.next())));
        got.push(format!("{name} {sum:016x}"));
    }
    for (name, f, _) in BINARY.iter().take(4) {
        let mut args = Args(2);
        let sum = (0..4096).fold(START, |h, _| add(h, f(args.next(), args.next())));
        got.push(format!("{name} {sum:016x}"));
    }
    assert_eq!(got.join("\n"), CHECKSUMS.trim());
}

const CHECKSUMS: &str = "
ln 2168279f2f737a66
log1p 2d663a85d694f668
log2 c9c2196dfd5b7a2c
log10 97c56216e8d3a8af
exp2 5e765859362f85f0
expm1 3701cb90b73c6900
sin 3d3f1b95cb1d9958
cos 6483899096cf8e8d
tan a03808ffedbb786f
asin 4fd82181a45e1c16
acos 8ecd94d9fc585d49
atan ce6ec1dfc0c2f65e
sinh 7392f403dcf228c8
cosh f8dd516e132110ee
tanh dbab8db5505e0bb5
erf 64cc58c347bd48cc
erfc 16a3768ae52828ad
jq::libm_cbrt 09b92b816669e173
jq::elem_acosh 67709aeeaa3265f4
jq::elem_asinh ad72c8359b486b3d
jq::elem_atanh 6cea401d23bfba8b
jq::elem_exp10 97014496ab86a041
jq::sp_lgamma 942bfff6dc43734d
jq::sp_tgamma 1d9307d190a5828e
jq::sp_j0 216362809cab2e5e
jq::sp_j1 10827d3c88aac7bc
jq::sp_y0 6023910566c15349
jq::sp_y1 f1f196c71861462b
exp d3b9ff77b96cf0ce
cbrt 354088b20209ae77
pow 12309489b386798a
atan2 7acf59c77f585476
hypot 28e16bf49489374b
jq::elem_remainder d77c493a94a5984b
";
