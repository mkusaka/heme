use command
use hash
use verify
use std.str
use std.fs

const ABC: str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
fn hex_digest(alg: i64, b: Bytes) -> str { hash.push_hex_32(hash.digest_bytes(alg,b)) }
fn pattern(n: i64) -> Bytes {
    var b = Bytes.with_capacity(n)
    for i in 0..n { b.push(i%251) }
    b
}
fn parse_words(s: str) -> i64 {
    var files = StrVec.new()
    var streams: Vec[i64] = Vec.new()
    command.parse_raw_words(str.split(s," "),mut files,mut streams)
}
test "sha256 NIST vectors and two-block padding" {
    assert(str.eq(hex_digest(2,Bytes.new()),"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"))
    assert(str.eq(hex_digest(2,Bytes.from_str("abc")),ABC))
    assert(str.eq(hex_digest(2,Bytes.from_str("abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")),"248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"))
}
test "blake3 one-shot and chunk vectors" {
    assert(str.eq(hex_digest(1,Bytes.new()),"af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"))
    assert(str.eq(hex_digest(1,Bytes.from_str("abc")),"6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"))
    assert(str.eq(hex_digest(1,pattern(1024)),"42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7"))
}
test "parse_words algorithm order and faults" {
    assert(parse_words("--sha256 --blake3 -a sha256 -cq --tag -- -f") == 30)
    assert(parse_words("--algorithm=sha256 --blake3") == 1)
    assert(parse_words("-a md5 --blake3") == -3)
    assert(parse_words("-h") == -1)
    assert(parse_words("--help") == -1)
    assert(parse_words("-V") == -2)
    assert(parse_words("--version") == -2)
    assert(parse_words("-V -a md5") == -2)
    assert(parse_words("--version --bogus") == -2)
    assert(parse_words("-V --bogus") == -2)
    assert(parse_words("-V -a") == -2)
    assert(parse_words("-V -h") == -2)
    assert(parse_words("-h -V") == -1)
    assert(parse_words("-cV") == -2)
    assert(parse_words("-V -V") == -2)
    assert(parse_words("-a -V") == -3)
    assert(parse_words("--bogus --version") == -3)
    var files = StrVec.new()
    var streams: Vec[i64] = Vec.new()
    let opts = command.parse_raw_words(str.split("-ca sha256 - -- - -h -V"," "),mut files,mut streams)
    assert(opts == 6 && files.len() == 4 && streams[0] == 1 && streams[1] == 0)
    assert(str.eq(files.get(1),"-") && str.eq(files.get(2),"-h") && str.eq(files.get(3),"-V"))
    var invalid = Bytes.new()
    invalid.push(255)
    assert(parse_words("--" + invalid.to_str()) == -3)
    let raw = "bad_" + invalid.to_str()
    assert(command.parse_raw_words(str.split(raw," "),mut files,mut streams) == 0)
    assert(str.eq(files.get(4),raw))
}
fn path_of(s: str) -> str {
    let b = Bytes.from_str(s)
    var want = Bytes.new()
    var path = Bytes.new()
    if verify.parse_line_bytes(b,0,b.len(),mut want,mut path) < 0 { return "<none>" }
    path.to_str()
}
fn tag_alg_of(s: str) -> i64 {
    let b = Bytes.from_str(s)
    var want = Bytes.new()
    var path = Bytes.new()
    let tag = verify.parse_line_bytes(b,0,b.len(),mut want,mut path)
    if tag >= 0 { assert(str.eq(hash.push_hex_32(want),ABC)) }
    tag
}
test "GNU uppercase, leading whitespace and binary flag" {
    let line = str.to_upper(ABC) + "  abc"
    assert(tag_alg_of(line) == 0 && str.eq(path_of(line),"abc"))
    assert(str.eq(path_of(" \t" + ABC + "  spaced star"),"spaced star"))
    assert(str.eq(path_of(ABC + " *binary"),"binary"))
}
test "short, nonhex, bad separators and empty paths" {
    assert(tag_alg_of("") == -1)
    assert(tag_alg_of(str.slice(ABC,0,63) + "  abc") == -1)
    assert(tag_alg_of("zz" + str.slice(ABC,2,64) + "  abc") == -1)
    assert(tag_alg_of(ABC + " abc") == -1)
    assert(tag_alg_of(ABC + "  ") == -1)
}
test "digest matches only its own record" {
    let d = hash.digest_bytes(2,Bytes.from_str("abc"))
    assert(verify.digests_equal(d,d))
    assert(!verify.digests_equal(Bytes.zeroed(32),d))
}
test "BSD tag names and paths" {
    assert(str.eq(path_of("BLAKE3 (abc) = " + ABC),"abc"))
    assert(str.eq(path_of("SHA256 (dir/a b) = " + ABC),"dir/a b"))
    assert(tag_alg_of("BLAKE3 (abc) = " + ABC) == 1)
    assert(tag_alg_of("SHA256 (abc) = " + ABC) == 2)
    assert(tag_alg_of(ABC + "  abc") == 0)
    assert(str.eq(path_of(ABC + "  -"),"-"))
    assert(tag_alg_of("BLAKE3 (abc) = deadbeef") == -1)
    assert(tag_alg_of("MD5 (abc) = " + ABC) == -1)
    assert(tag_alg_of("BLAKE3 () = " + ABC) == -1)
}
test "escaped names read back as their bytes" {
    let mark = "\\" + ABC + "  "
    assert(str.eq(path_of(mark + "a\\\\b"),"a\\b"))
    assert(str.eq(path_of(mark + "a\\nb"),"a\nb"))
    assert(str.eq(path_of("\\BLAKE3 (a\\nb) = " + ABC),"a\nb"))
    assert(str.eq(path_of(mark + "plain"),"plain"))
}
test "GNU escape marker" {
    assert(!hash.needs_escape_bytes("plain"))
    assert(!hash.needs_escape_bytes("a-b_c.d"))
    assert(hash.needs_escape_bytes("a\\b") && hash.needs_escape_bytes("a\nb"))
    assert(str.eq(hash.push_escaped_bytes("a\\b"),"a\\\\b"))
    assert(str.eq(hash.push_escaped_bytes("a\nb"),"a\\nb"))
}
test "carriage return escaping and round trip" {
    assert(hash.needs_escape_bytes("end\r") && hash.needs_escape_bytes("mid\rcr"))
    assert(str.eq(hash.push_escaped_bytes("end\r"),"end\\r"))
    assert(str.eq(hash.push_escaped_bytes("mid\rcr"),"mid\\rcr"))
    assert(str.eq(hash.push_escaped_bytes("both\r\n"),"both\\r\\n"))
    assert(str.eq(hash.push_escaped_bytes("a\\rb"),"a\\\\rb"))
    assert(str.eq(path_of("\\" + ABC + "  a\\\\rb"),"a\\rb"))
    assert(str.eq(path_of("\\" + ABC + "  end\\r"),"end\r"))
    assert(str.eq(path_of("\\SHA256 (end\\r) = " + ABC),"end\r"))
}
test "verdict escaping blocks verdict injection" {
    assert(str.eq(verify.format_verdict_into("plain","OK"),"plain: OK"))
    assert(str.eq(verify.format_verdict_into("a\\b","FAILED open or read"),"\\a\\\\b: FAILED open or read"))
    assert(str.eq(verify.format_verdict_into("evil\nfake: OK","FAILED"),"\\evil\\nfake: OK: FAILED"))
    assert(str.eq(verify.format_verdict_into("end\r","OK"),"\\end\\r: OK"))
}
test "bad escapes, embedded NUL and directory rejection" {
    assert(tag_alg_of("\\" + ABC + "  a\\xb") == -1)
    assert(tag_alg_of("\\" + ABC + "  trail\\") == -1)
    var line = Bytes.from_str(ABC + "  x")
    line.push(0); line.push(121)
    var path = Bytes.new(); var want = Bytes.new()
    assert(verify.parse_line_bytes(line,0,line.len(),mut want,mut path) == -1)
    assert(str.eq(hash.read_error(".",false,Bytes.new()),"Is a directory"))
    assert(str.eq(hash.read_error("/dev/null",false,Bytes.new()),""))
}
test "Windows backslash paths" {
    let name = "dir\\sub\\file.txt"
    let record = "\\" + ABC + "  " + hash.push_escaped_bytes(name)
    assert(str.eq(record,"\\" + ABC + "  dir\\\\sub\\\\file.txt"))
    assert(str.eq(path_of(record),name))
}
