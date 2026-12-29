use hash
use std.fs
use std.io
use std.str
const MAX_CHECK_LINE: i64 = 1048576
fn hex_value(b: i64) -> i64 {
    if b >= 48 && b <= 57 { return b-48 }
    let c = b | 32
    if c >= 97 && c <= 102 { return c-87 }
    255
}
fn hex_digest_at(line: Bytes, at: i64, mut want: Bytes) -> bool {
    for i in 0..32 {
        let hi = hex_value(line[at+i*2])
        let lo = hex_value(line[at+i*2+1])
        if (hi | lo) > 15 { return false }
        want.push((hi<<4) | lo)
    }
    true
}
fn unescape_into(line: Bytes, start: i64, stop: i64, escaped: bool, mut path: Bytes) -> bool {
    var i = start
    while i < stop {
        let b = line[i]
        i += 1
        if b == 0 { return false }
        if escaped && b == 92 {
            if i == stop { return false }
            let d = line[i]
            i += 1
            if d == 92 { path.push(92) } else if d == 110 { path.push(10) }
            else if d == 114 { path.push(13) } else { return false }
        } else { path.push(b) }
    }
    true
}
// Return -1 for malformed, 0 for GNU, or the algorithm in a BSD tag.
pub fn parse_line_bytes(line: Bytes, start: i64, stop: i64, mut want: Bytes, mut path: Bytes) -> i64 {
    var base = start
    while base < stop && (line[base] == 32 || line[base] == 9) { base += 1 }
    let escaped = base < stop && line[base] == 92
    if escaped { base += 1 }
    if stop-base < 67 { return -1 }
    if line[base+64] == 32 && (line[base+65] == 32 || line[base+65] == 42) && hex_value(line[base]) < 16 && hex_value(line[base+1]) < 16 {
        if !hex_digest_at(line,base,mut want) { return -1 }
        if !unescape_into(line,base+66,stop,escaped,mut path) { return -1 }
        return 0
    }
    if stop-base < 77 { return -1 }
    let prefix = line.slice_str(base,8)
    var alg = 1
    if str.eq(prefix,"SHA256 (") { alg = 2 } else if !str.eq(prefix,"BLAKE3 (") { return -1 }
    if !str.eq(line.slice_str(stop-68,4),") = ") { return -1 }
    if !hex_digest_at(line,stop-64,mut want) { return -1 }
    if !unescape_into(line,base+8,stop-68,escaped,mut path) { return -1 }
    alg
}
pub fn digests_equal(a: Bytes, b: Bytes) -> bool {
    var diff = 0
    for i in 0..32 { diff = diff | (a[i]^b[i]) }
    diff == 0
}
pub fn format_verdict_into(path: str, status: str) -> str {
    hash.push_display_path_bytes(path) + ": " + status
}
fn verify_raw_path(alg: i64, quiet: bool, path: str, want: Bytes) -> i64 with fs.Read {
    let stdin = str.eq(path,"-")
    if stdin { io.flush() }
    let data = hash.read_source(path,stdin)
    let reason = hash.read_error(path,stdin,data)
    if !str.eq(reason,"") {
        hash.report_io_err(path,reason)
        println(format_verdict_into(path,"FAILED open or read"))
        return 1
    }
    let got = hash.digest_bytes(alg,data)
    if !digests_equal(want,got) { println(format_verdict_into(path,"FAILED")); return 1 }
    if !quiet { println(format_verdict_into(path,"OK")) }
    0
}
fn process_check_line(opts: i64, list: str, stdin: bool, line: Bytes, start: i64, stop: i64, number: i64) -> i64 with fs.Read {
    var want = Bytes.new()
    var path = Bytes.new()
    var tag = -1
    if stop-start <= MAX_CHECK_LINE {
        let end = if line[stop-1] == 13 { stop-1 } else { stop }
        tag = parse_line_bytes(line,start,end,mut want,mut path)
    }
    let name = path.to_str()
    let alg = opts & 3
    let mismatch = tag > 0 && alg > 0 && tag != alg
    if tag < 0 || mismatch || (stdin && str.eq(name,"-")) {
        let msg = str.from_i64(number) + ": improperly formatted checksum line"
        if mismatch { hash.report_io_err(list,msg + " (expected " + hash.alg_name(alg) + ", got " + hash.alg_name(tag) + ")") }
        else { hash.report_io_err(list,msg) }
        return 1
    }
    verify_raw_path(if tag == 0 { alg } else { tag },(opts & 16) != 0,name,want)
}
pub fn check_one(opts: i64, list: str, stdin: bool) -> i64 with fs.Read {
    let data = hash.read_source(list,stdin)
    let reason = hash.read_error(list,stdin,data)
    if !str.eq(reason,"") { hash.report_io_err(list,reason); return 2 }
    check_stream(opts,list,stdin,data)
}
pub fn check_stream(opts: i64, list: str, stdin: bool, data: Bytes) -> i64 with fs.Read {
    var start = 0
    var number = 0
    var seen = false
    var rc = 0
    while start < data.len() {
        var stop = data.find_byte(10,start)
        if stop < 0 { stop = data.len() }
        number += 1
        if start < stop && data[start] != 35 && !(stop == start+1 && data[start] == 13) {
            seen = true
            if process_check_line(opts,list,stdin,data,start,stop,number) != 0 { rc = 1 }
        }
        start = stop+1
    }
    if !seen { hash.report_io_err(list,"no properly formatted checksum lines found"); return 1 }
    rc
}
