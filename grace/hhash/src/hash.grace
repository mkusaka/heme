use blake3
use sha256
use std.str
use std.fs
use std.sys
use std.crypto
use std.io

// Algorithm 0 is implicit BLAKE3, 1 explicit BLAKE3, 2 SHA256.
pub fn alg_name(alg: i64) -> str { if alg == 2 { "SHA256" } else { "BLAKE3" } }
pub fn digest_bytes(alg: i64, data: Bytes) -> Bytes {
    if alg == 2 {
        if sys.env("HHASH_STD") == "1" { return crypto.sha256_raw(data) }
        return sha256.sha256(data)
    }
    blake3.blake3(data)
}
pub fn push_hex_32(d: Bytes) -> str {
    var out = Bytes.new()
    for i in 0..32 {
        out.push(str.byte_at("0123456789abcdef",d[i]>>4))
        out.push(str.byte_at("0123456789abcdef",d[i]&15))
    }
    out.to_str()
}
pub fn needs_escape_bytes(s: str) -> bool {
    for i in 0..str.len(s) {
        let b = str.byte_at(s,i)
        if b == 92 || b == 10 || b == 13 { return true }
    }
    false
}
pub fn push_escaped_bytes(s: str) -> str {
    var out = Bytes.new()
    for i in 0..str.len(s) {
        let b = str.byte_at(s,i)
        if b == 92 { out.push_str("\\\\") } else if b == 10 { out.push_str("\\n") }
        else if b == 13 { out.push_str("\\r") } else { out.push(b) }
    }
    out.to_str()
}
pub fn push_display_path_bytes(s: str) -> str {
    if needs_escape_bytes(s) { return "\\" + push_escaped_bytes(s) }
    s
}
pub fn report_io_err(path: str, reason: str) {
    io.flush()
    eprintln("hhash: " + push_display_path_bytes(path) + ": " + reason)
}
pub fn read_source(path: str, stdin: bool) -> Bytes with fs.Read {
    if !stdin { return fs.read_bytes(path) }
    // A zero-length string before EOF denotes a NUL byte for a one-byte read.
    var data = Bytes.new()
    while !sys.stdin_eof() {
        let s = sys.read_stdin_bytes(1)
        if !sys.stdin_eof() { data.push(str.byte_at(s,0)) }
    }
    data
}
pub fn read_error(path: str, stdin: bool, data: Bytes) -> str with fs.Read {
    if stdin || data.len() > 0 { return "" }
    if fs.is_dir(path) { return "Is a directory" }
    if !fs.exists(path) {
        // stat on the whole path loses ENOTDIR. Check each leading component.
        let n = str.len(path)
        if n >= 1024 { return "File name too long" }
        var start = 0
        var chars = 0
        for i in 0..n {
            let b = str.byte_at(path,i)
            if b == 47 {
                if i > start {
                    let prefix = str.slice(path,0,i)
                    if !fs.exists(prefix) { break }
                    if !fs.is_dir(prefix) { return "Not a directory" }
                }
                start = i+1
                chars = 0
            } else if (b & 192) != 128 {
                chars += 1
                if chars > 255 { return "File name too long" }
            }
        }
        return "No such file or directory"
    }
    if fs.file_size(path) > 0 { return "Permission denied" }
    ""
}
