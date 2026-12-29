use std.io
use std.str
use hash
use std.fs
use verify

const HELP: str = "usage: hhash [OPTION]... [FILE]...\nPrint or check BLAKE3 (default) or SHA-256 checksums.\n  -a, --algorithm NAME   blake3 (default) or sha256\n      --blake3           same as -a blake3\n      --sha256           same as -a sha256\n  -c, --check            verify the checksums listed in the FILEs (standard input when none)\n      --tag              BSD-style output: ALG (FILE) = HEX\n  -q, --quiet            print only failed checks when checking\n  -h, --help             show this help\n  -V, --version          show the version\nWith no FILE, or when FILE is -, read standard input (use -- - for a literal -).\n"
fn alg_of(s: str) -> i64 {
    if str.eq(s,"sha256") { return 2 }
    if str.eq(s,"blake3") { return 1 }
    0
}
// Low two bits: algorithm; check=4, tag=8, quiet=16. Negative results are faults.
pub fn parse_raw_words(words: StrVec, mut files: StrVec, mut streams: Vec[i64]) -> i64 {
    var literal = false
    var bad = false
    var alg = 0
    var flags = 0
    var i = 0
    while i < words.len() {
        let w = words.get(i)
        i += 1
        let n = str.len(w)
        if literal || n < 2 || !str.starts_with(w,"-") {
            files.push(w)
            streams.push(if !literal && str.eq(w,"-") { 1 } else { 0 })
            continue
        }
        if str.eq(w,"--") { literal = true; continue }
        if !str.is_valid_utf8(w) { return -3 }
        if str.eq(w,"--help") || str.eq(w,"--completions=bash") || str.eq(w,"--completions=zsh") || str.eq(w,"--completions=fish") { return -1 }
        if str.eq(w,"--version") { return -2 }
        if str.eq(w,"--check") { flags = flags | 4; continue }
        if str.eq(w,"--tag") { flags = flags | 8; continue }
        if str.eq(w,"--quiet") { flags = flags | 16; continue }
        if str.eq(w,"--sha256") { alg = 2; continue }
        if str.eq(w,"--blake3") { alg = 1; continue }
        var at = 0
        if str.eq(w,"--algorithm") { at = n }
        else if str.starts_with(w,"--algorithm=") {
            at = 12
            if n == at { return -3 }
        } else {
            var action = 0
            for j in 1..n {
                let b = str.byte_at(w,j)
                if b == 104 || b == 86 {
                    if action == 0 { action = if b == 104 { -1 } else { -2 } }
                    continue
                }
                if b == 97 { at = j+1; break }
                if b == 99 { flags = flags | 4 } else if b == 113 { flags = flags | 16 } else { return -3 }
            }
            if action != 0 { return action }
        }
        if at > 0 {
            if at == n {
                if i == words.len() { return -3 }
                alg = alg_of(words.get(i)); i += 1
            } else { alg = alg_of(str.slice(w,at,n)) }
            if alg == 0 { bad = true }
        }
    }
    if bad { return -3 }
    if files.len() == 0 { files.push("-"); streams.push(1) }
    flags | alg
}
fn emit(alg: i64, tag: bool, name: str, d: Bytes) {
    let hex = hash.push_hex_32(d)
    if hash.needs_escape_bytes(name) { io.print("\\") }
    let path = hash.push_escaped_bytes(name)
    if tag { println(hash.alg_name(alg) + " (" + path + ") = " + hex) }
    else { println(hex + "  " + path) }
}
fn hash_one_seq(opts: i64, path: str, stdin: bool) -> i64 with fs.Read {
    let data = hash.read_source(path,stdin)
    let reason = hash.read_error(path,stdin,data)
    let label = if !stdin && str.eq(path,"-") { "./-" } else { path }
    if !str.eq(reason,"") { hash.report_io_err(label,reason); return 2 }
    let d = hash.digest_bytes(opts & 3,data)
    emit(opts & 3,(opts & 8) != 0,label,d)
    0
}
pub fn exec_raw_words(words: StrVec) -> i64 with fs.Read {
    var files = StrVec.new()
    var streams: Vec[i64] = Vec.new()
    let opts = parse_raw_words(words,mut files,mut streams)
    if opts == -1 { io.print(HELP); return 0 }
    if opts == -2 { println("hhash 0.1.0"); return 0 }
    if opts < 0 { eprintln("hhash: bad command line; try `hhash --help`"); return 2 }
    var code = 0
    for i in 0..files.len() {
        let path = files.get(i)
        let stdin = streams[i] == 1
        let rc = if (opts & 4) != 0 { verify.check_one(opts,path,stdin) } else { hash_one_seq(opts,path,stdin) }
        if rc > code { code = rc }
    }
    code
}

