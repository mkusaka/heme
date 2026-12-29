// One-shot vector portions of std/hash_tests and std/crypto/sha256_tests.
use hash
use std.str
fn check_hash(n: i64, want: str) {
    var b = Bytes.with_capacity(n)
    for i in 0..n { b.push(i%251) }
    assert(str.eq(hash.push_hex_32(hash.digest_bytes(1,b)),want))
}
fn sha_ramp(n: i64, want: str) {
    var b = Bytes.with_capacity(n)
    for i in 0..n { b.push((i*31+17)&255) }
    assert(str.eq(hash.push_hex_32(hash.digest_bytes(2,b)),want))
}
test "blake3 official vectors: empty through single chunk" {
    check_hash(0, "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262")
    check_hash(1, "2d3adedff11b61f14c886e35afa036736dcd87a74d27b5c1510225d0f592e213")
    check_hash(63, "e9bc37a594daad83be9470df7f7b3798297c3d834ce80ba85d6e207627b7db7b")
    check_hash(64, "4eed7141ea4a5cd4b788606bd23f46e212af9cacebacdc7d1f4c6dc7f2511b98")
    check_hash(65, "de1e5fa0be70df6d2be8fffd0e99ceaa8eb6e8c93a63f2d8d1c30ecb6b263dee")
    check_hash(1023, "10108970eeda3eb932baac1428c7a2163b0e924c9a9e25b35bba72b28f70bd11")
    check_hash(1024, "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7")
}
test "blake3 reference-vector differential: 0 B, 1 KB, 4 KB, 64 KB and 1 MB" {
    check_hash(0, "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262")
    check_hash(1024, "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7")
    check_hash(4096, "015094013f57a5277b59d8475c0501042c0b642e531b0a1c8f58d2163229e969")
    check_hash(65536, "68d647e619a930e7b1082f74f334b0c65a315725569bdc123f0ee11881717bfe")
    check_hash(1048576, "74cb441fd087764ca9c3694da742ebe30cbeb3060a17009ca81825c7a8d10343")
}
test "blake3 official vectors: multi-chunk boundaries through 102400 B" {
    check_hash(1025, "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444")
    check_hash(2048, "e776b6028c7cd22a4d0ba182a8bf62205d2ef576467e838ed6f2529b85fba24a")
    check_hash(3072, "b98cb0ff3623be03326b373de6b9095218513e64f1ee2edd2525c7ad1e5cffd2")
    check_hash(4096, "015094013f57a5277b59d8475c0501042c0b642e531b0a1c8f58d2163229e969")
    check_hash(4097, "9b4052b38f1c5fc8b1f9ff7ac7b27cd242487b3d890d15c96a1c25b8aa0fb995")
    check_hash(8191, "bae8dc916e8643c6cf024097237cde1cba35c05b5d84c02834cb6b886edb76d9")
    check_hash(8192, "aae792484c8efe4f19e2ca7d371d8c467ffb10748d8a5a1ae579948f718a2a63")
    check_hash(8193, "bab6c09cb8ce8cf459261398d2e7aef35700bf488116ceb94a36d0f5f1b7bc3b")
    check_hash(12288, "2333a43f70b71752a5b3c0cbae3f68a054de8f183c34b55ba883d92faa6c4199")
    check_hash(16383, "7529418ecb789a30254899f229522ccde05234d2019c5ec5072bc4685a57658d")
    check_hash(16384, "f875d6646de28985646f34ee13be9a576fd515f76b5b0a26bb324735041ddde4")
    check_hash(16385, "1dabe216be2578830263b049de1639f39f05a4da616b9b78c7a5e4e41662fd1f")
    check_hash(24576, "72e104689c59f7abcd1478461e3891a49b6372733cb70010e170e5d49a111e76")
    check_hash(24577, "c55871748aff66772182ab92572d802164b31aa75e44e8b9911dceeaa16646eb")
    check_hash(32768, "162183d1f9184474f5a5c9e6224e66720cdb6523f822e52d9b1efa30893f48f9")
    check_hash(65536, "68d647e619a930e7b1082f74f334b0c65a315725569bdc123f0ee11881717bfe")
    check_hash(102400, "bc3e3d41a1146b069abffad3c0d44860cf664390afce4d9661f7902e7943e085")
}
test "SHA-256 OpenSSL boundary vectors" {
    sha_ramp(0,"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
    sha_ramp(1,"4a64a107f0cb32536e5bce6c98c393db21cca7f4ea187ba8c4dca8b51d4ea80a")
    sha_ramp(55,"c096925d8ee622ec75c396b1712bcb599952e05c2cd1f3e33032514893edbc83")
    sha_ramp(56,"4e3bd718369bf855312b6fae0e874c697a5c910c0270ebab390f15872a7878a5")
    sha_ramp(63,"e5e8e5e7481532428a3d324d4163fe92fea5f52e85fbe33abfa5aa9235c5addf")
    sha_ramp(64,"f616afd08efb65e91c7fa856fff5e2b991980c5b3fbdffb81f1e4d9dbdb509d7")
    sha_ramp(65,"8ce44bf6e55d58f6f5fa326e9fa574cf8fd80adcaf299d4b2f93e9b7414a9821")
    sha_ramp(111,"303f75cd8117d19fa91cdee51f6284df7051f2845eb5e4164c860376f184a9c3")
    sha_ramp(112,"0c27e67ed1ff3acb4c1c895998320898c3ae0a00292619abd28fa7229a4b56d0")
    sha_ramp(127,"45cfe66b76289d753ceee6558f70d82af6b8c590265cacb2d4aa11f3b0396fb0")
    sha_ramp(128,"fdb50d75cc2ca56537d86f78e871f423691c3822ad1ac9653e84ab9781328f9f")
    sha_ramp(129,"7b69204869f4800e543ca75165bbe5b2d5dab3379c9b5f6caacfd36888958834")
    sha_ramp(1024,"56e147db975bb990f6551ba56b4a631a692419d75cc2c12c83c65203bdd9240c")
    sha_ramp(65536,"f8a38b49873588eea0fa55c178b2ad20a05eb7f3eccf55623323405fdec79fe9")
}
