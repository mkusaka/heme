use std.fs
use std.io
use std.str
use std.sys
use std.bits
use count
use count.width
use options
use templates

fn decimal(x: i64) -> str {
    if x >= 0 { return str.from_i64(x) }
    let half = (x >> 1) & 9223372036854775807
    str.from_i64(half/5) + str.from_i64((half%5)*2+(x & 1))
}
fn column_count(w: i64) -> i64 { bits.popcnt(w) }
// Nonnegative = regular, -1 = missing, -2 = nonregular.
fn probe_path(path: str) -> i64 with fs.Read {
    if fs.is_file(path) { return fs.file_size(path) }
    if fs.exists(path) { return -2 }
    -1
}
fn number_width(sizes: Vec[i64]) -> i64 {
    var total = 0
    var minimum = 1
    for size in sizes {
        if size >= 0 { total = width.sat_add(total,size) }
        if size == -2 { minimum = 7 }
    }
    width.larger(minimum,str.len(decimal(total)))
}
fn push_padded(mut out: StringBuilder, n: i64, pad: i64) {
    let text = decimal(n)
    for i in str.len(text)..pad { out.push_byte(32) }
    out.push_str(text)
}
fn push_wc_name(mut out: StringBuilder, name: str) {
    if !str.contains(name,"\n") { out.push_str(name); return }
    let n = str.len(name)
    var quoted = true
    out.push_byte(39)
    var i = 0
    while i < n {
        let b = str.byte_at(name,i)
        if b == 10 {
            if quoted { out.push_byte(39); quoted = false }
            out.push_str("$'")
            while i < n && str.byte_at(name,i) == 10 { out.push_str("\\n"); i += 1 }
            out.push_byte(39)
        } else if b == 39 {
            if quoted { out.push_byte(39) }
            out.push_str("\\''"); quoted = true; i += 1
        } else {
            if !quoted { out.push_byte(39); quoted = true }
            out.push_byte(b); i += 1
        }
    }
    if quoted { out.push_byte(39) }
}
fn push_row(mut out: StringBuilder, w: i64, c: Vec[i64], pad: i64, name: str) {
    let start = out.len()
    for i in 0..5 {
        if (w & (1 << i)) != 0 {
            if out.len() > start { out.push_byte(32) }
            push_padded(mut out,c[i],pad)
        }
    }
    if name != "" { out.push_byte(32); push_wc_name(mut out,name) }
    out.push_byte(10)
}
fn flush_out(mut out: StringBuilder) {
    if out.len() == 0 { return }
    io.print(out.finish()); io.flush(); out.clear()
}
fn missing_kind(path: str) -> str with fs.Read {
    let n = str.len(path)
    for i in 1..n {
        if str.byte_at(path,i) == 47 && fs.is_file(str.slice(path,0,i)) { return "Not a directory" }
    }
    "No such file or directory"
}
fn count_file_bytes(mut c: Vec[i64], path: str, w: i64, utf: bool) -> str with fs.Read {
    // The earlier snapshot sets padding only. Size can change between rows.
    let size = probe_path(path)
    if size == -1 { return missing_kind(path) }
    if fs.is_dir(path) { return "Is a directory" }
    if size >= 0 && count.stat_sized(w,utf) {
        c[3] = size
        if (w & 4) != 0 { c[2] = size }
        return ""
    }
    let data = fs.read_bytes(path)
    if data.len() == 0 && size > 0 { return "Permission denied" }
    count.scan(mut c,data,w)
    count.finish(mut c,w)
    ""
}
fn count_source_buf(mut c: Vec[i64], w: i64) -> str with fs.Read {
    if fs.is_dir("/dev/stdin") { return "Is a directory" }
    if !fs.exists("/dev/stdin") { return "Bad file descriptor" }
    // Darwin /dev/stdin duplicates the descriptor, preserving its offset.
    if fs.is_file("/dev/stdin") {
        let file = fs.read_bytes("/dev/stdin")
        count.scan(mut c,file,w); count.finish(mut c,w)
        return ""
    }
    // The runtime returns str. A one-byte read distinguishes NUL from EOF.
    var data = Bytes.new()
    while !sys.stdin_eof() {
        let s = sys.read_stdin_bytes(1)
        if !sys.stdin_eof() { data.push(str.byte_at(s,0)) }
    }
    count.scan(mut c,data,w)
    count.finish(mut c,w)
    ""
}
fn count_all(w: i64, paths: StrVec, stdin: Vec[i64]) -> i64 with fs.Read {
    let utf = count.encoding()
    let n = paths.len()
    var sizes: Vec[i64] = Vec.new()
    var pad = 1
    if n > 1 || column_count(w) > 1 {
        for i in 0..n {
            if stdin[i] != 0 { sizes.push(probe_path("/dev/stdin")) }
            else { sizes.push(probe_path(paths.get(i))) }
        }
        pad = number_width(sizes)
    }
    var total = count.new_counts(utf)
    var out = StringBuilder.new()
    var status = 0
    for i in 0..n {
        let path = paths.get(i)
        var c = count.new_counts(utf)
        var err = ""
        if stdin[i] != 0 || path == "/dev/stdin" || path == "/dev/fd/0" {
            flush_out(mut out)
            err = count_source_buf(mut c,w)
        } else { err = count_file_bytes(mut c,path,w,utf) }
        if err != "" {
            flush_out(mut out)
            status = 1
            if stdin[i] != 0 { eprintln("hwc: <stdin>: "+err) }
            else { eprintln("hwc: "+path+": "+err) }
        } else { count.add(mut total,c) }
        if err == "" || stdin[i] != 0 || err == "Is a directory" {
            push_row(mut out,w,c,pad,path)
            if i == 0 || out.len() >= 65536 { flush_out(mut out) }
        }
    }
    if n > 1 { push_row(mut out,w,total,pad,"total") }
    flush_out(mut out)
    status
}
fn exec_raw_words(args: StrVec) -> i64 with fs.Read {
    var paths = StrVec.new()
    var stdin: Vec[i64] = Vec.new()
    let w = options.parse_raw_words(args,mut paths,mut stdin)
    if w < 0 { eprintln("hwc: bad command line; try `hwc --help`"); return 1 }
    if w == 32 { io.print(templates.help_text()); return 0 }
    if w == 64 { println("hwc 0.1.0"); return 0 }
    if w >= 128 { io.print(options.complete(w)); return 0 }
    if paths.len() == 0 { paths.push(""); stdin.push(1) }
    count_all(w,paths,stdin)
}
// Blood bwc_tests #27-29 and #56 exercise the row builder without a mock fd.
fn render(w: i64, c: Vec[i64], pad: i64, name: str) -> str {
    var out = StringBuilder.new()
    push_row(mut out,w,c,pad,name)
    out.finish()
}
test "GNU print width from sizes" {
    var sizes: Vec[i64] = Vec.new()
    sizes.push(-1); assert(number_width(sizes) == 1)
    sizes.push(4); assert(number_width(sizes) == 1)
    sizes.push(-2); assert(number_width(sizes) == 7)
    sizes.push(12582912); assert(number_width(sizes) == 8)
    assert(column_count(11) == 3 && column_count(8) == 1)
}
test "single column and lone input widths" {
    var c = count.new_counts(true)
    count.scan(mut c,Bytes.from_str("hi\n"),11)
    assert(render(11,c,1,"") == "1 1 3\n")
    assert(render(11,c,7,"") == "      1       1       3\n")
    assert(render(8,c,1,"-") == "3 -\n")
    c[3] = 12345678
    assert(render(11,c,8,"f") == "       1        1 12345678 f\n")
    assert(decimal(-1) == "18446744073709551615")
}
test "quote filenames containing newlines" {
    var c = count.new_counts(true)
    c[3] = 1
    assert(render(8,c,1,"\n") == "1 ''$'\\n'\n")
    assert(render(8,c,1,"a\nb") == "1 'a'$'\\n''b'\n")
    assert(render(8,c,1,"a'\nb") == "1 'a'\\'''$'\\n''b'\n")
    assert(render(8,c,1,"\n'") == "1 ''$'\\n'\\'''\n")
    assert(render(8,c,1,"a\n\nb") == "1 'a'$'\\n\\n''b'\n")
    assert(render(8,c,1,"a'b") == "1 a'b\n")
    assert(render(8,c,1,"a\tb") == "1 a\tb\n")
    assert(render(8,c,1,"a\n'b") == "1 'a'$'\\n'\\''b'\n")
}
test "buffered rows widths and totals" {
    var out = StringBuilder.new()
    var total = count.new_counts(true)
    var c = count.new_counts(true)
    count.scan(mut c,Bytes.from_str("one\n"),11)
    count.add(mut total,c); push_row(mut out,11,c,2,"a")
    count.scan(mut c,Bytes.from_str("two\n"),11)
    count.add(mut total,c); push_row(mut out,11,c,2,"b")
    push_row(mut out,11,total,2,"total")
    assert(out.finish() == " 1  1  4 a\n 2  2  8 b\n 3  3 12 total\n")
}
test "41 current file size after pre-stat" {
    let path = "wc-size-"+str.from_i64(sys.pid())
    assert(!fs.exists(path))
    assert(fs.write_text(path,"0123456789"))
    let stale = probe_path(path)
    assert(stale == 10)
    var c = count.new_counts(false)
    assert(fs.write_text(path,"0123456789abcdefghijklmno"))
    assert(count_file_bytes(mut c,path,12,false) == "" && c[2] == 25 && c[3] == 25)
    assert(fs.write_text(path,"xyz"))
    assert(count_file_bytes(mut c,path,8,true) == "" && c[3] == 3)
    assert(fs.write_text(path,""))
    assert(count_file_bytes(mut c,path,8,true) == "" && c[3] == 0)
    assert(fs.remove(path))
}
test "47 regular file chars across 256 KiB boundary" {
    let path = "wc-chars-"+str.from_i64(sys.pid())
    assert(!fs.exists(path))
    assert(fs.write_text(path,str.repeat("a",262143)+"😀é\n"))
    var c = count.new_counts(true)
    assert(count_file_bytes(mut c,path,4,true) == "" && c[2] == 262146)
    assert(fs.remove(path))
}
fn main() -> i64 {
    var args = StrVec.new()
    for i in 1..sys.argc() { args.push(sys.arg(i)) }
    exec_raw_words(args)
}
