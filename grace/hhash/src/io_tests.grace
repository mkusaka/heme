// Serial filesystem portions of apps/bhash/bhash_tests.blood.
use std.sys
use std.fs
use std.str
use command
use verify
use hash
const ABC: str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
fn fresh_dir(tag: str) -> str with fs.Read + fs.Write {
    let d = sys.cwd() + "/test-" + tag + "-" + str.from_i64(sys.pid())
    assert(!fs.exists(d))
    assert(fs.mkdir_all(d))
    assert(sys.chdir(d))
    assert(fs.write_text("abc","abc"))
    d
}
fn cleanup(d: str) with fs.Write {
    assert(sys.chdir(".."))
    assert(fs.remove_all(d))
}
fn exec_words(words: str) -> i64 with fs.Read {
    command.exec_raw_words(str.split(words," "))
}
fn check_text(opts: i64, text: str) -> i64 with fs.Read {
    verify.check_stream(opts,"-",true,Bytes.from_str(text))
}
test "exec_words statuses and precedence" {
    let d = fresh_dir("exec")
    assert(exec_words("--bogus") == 2)
    assert(exec_words("--sha256 abc") == 0)
    assert(exec_words("missing") == 2)
    assert(exec_words(".") == 2)
    assert(exec_words("abc missing") == 2)
    assert(fs.write_text("list",ABC + "  abc\n"))
    assert(exec_words("-c --sha256 list") == 0)
    assert(exec_words("-cq --sha256 list") == 0)
    assert(fs.write_text("bad",ABC + "  list\n"))
    assert(exec_words("-c --sha256 bad") == 1)
    assert(check_text(6,ABC + "  missing") == 1)
    assert(check_text(6,ABC + "  .") == 1)
    assert(check_text(6,"malformed") == 1)
    assert(check_text(6,"") == 1)
    assert(exec_words("-c missing") == 2)
    assert(exec_words("-c .") == 2)
    var bad = Bytes.new(); bad.push(255)
    assert(verify.check_stream(4,"-",true,bad) == 1)
    assert(exec_words("-c --sha256 bad missing") == 2)
    cleanup(d)
}
fn check_file(n: i64, alg: i64) with fs.Read + fs.Write {
    var b = Bytes.with_capacity(n)
    for i in 0..n { b.push(i%251) }
    let path = str.from_i64(n)
    assert(fs.write_bytes(path,b))
    let got = hash.digest_bytes(alg,hash.read_source(path,false))
    assert(verify.digests_equal(got,hash.digest_bytes(alg,b)))
}
test "successive empty, small and multi-block file digests" {
    let d = fresh_dir("sizes")
    check_file(0,2); check_file(300000,2); check_file(55,2)
    check_file(56,2); check_file(64,2); check_file(300000,1)
    assert(exec_words("--sha256 0 55 56 64 300000") == 0)
    cleanup(d)
}
test "comments, dash in stdin list, mixed and explicit tags, null device" {
    let d = fresh_dir("tags")
    let line = ABC + "  abc\n"
    assert(check_text(6,"# comment\n" + line) == 0)
    assert(check_text(6,"# comment\n") == 1)
    assert(check_text(6," # comment\n" + line) == 1)
    assert(check_text(6," \t" + line) == 0)
    let sha = "SHA256 (abc) = " + ABC + "\n"
    let b3 = "BLAKE3 (abc) = " + hash.push_hex_32(hash.digest_bytes(1,Bytes.from_str("abc"))) + "\n"
    assert(check_text(4,sha+b3) == 0)
    assert(check_text(6,sha) == 0 && check_text(5,b3) == 0)
    assert(check_text(6,b3) == 1 && check_text(6,sha+b3) == 1)
    assert(check_text(5,sha) == 1 && check_text(5,sha+b3) == 1)
    assert(check_text(6,ABC + "  -\n") == 1)
    assert(exec_words("--sha256 /dev/null") == 0)
    assert(exec_words("--sha256 -c /dev/null") == 1)
    cleanup(d)
}
test "non-UTF8 path bytes, split CRLF and oversized lines" {
    let d = fresh_dir("long")
    var b = Bytes.from_str(ABC + "  raw-")
    b.push(255)
    var want = Bytes.new(); var path = Bytes.new()
    assert(verify.parse_line_bytes(b,0,b.len(),mut want,mut path) == 0)
    assert(path.len() == 5 && path[4] == 255)
    let rec = ABC + "  abc\r\n"
    assert(check_text(6,str.repeat(" ",65535-69) + rec) == 0)
    let huge = str.repeat("x",1048577) + "\n" + rec
    assert(check_text(6,huge) == 1)
    assert(check_text(6,"#" + huge) == 0)
    cleanup(d)
}
test "unterminated final CR and CR-only line" {
    let d = fresh_dir("cr")
    let rec = ABC + "  abc"
    assert(check_text(6,rec + "\r") == 0)
    assert(check_text(6,rec + "\n\r") == 0)
    assert(check_text(6,"\r") == 1)
    cleanup(d)
}
test "literal dash in GNU and BSD records" {
    let d = fresh_dir("dash")
    assert(fs.write_text("-","abc"))
    assert(exec_words("--sha256 -- -") == 0)
    assert(exec_words("--tag --sha256 -- -") == 0)
    assert(check_text(6,ABC + "  ./-\n") == 0)
    assert(check_text(4,"SHA256 (./-) = " + ABC) == 0)
    cleanup(d)
}
