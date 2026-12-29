use std.str
use std.fs
use std.time
use std.cli
use stats
use std.collections.{Dict}
use spec
use argv
use raw
use regex
use walk
use pattern
use file
use decompress
use output

fn modified(paths: StrVec) -> StrVec with fs.Read {
    let n = paths.len()
    var times: Vec[i64] = Vec.with_capacity(n)
    var order: Vec[i64] = Vec.with_capacity(n)
    var tmp: Vec[i64] = Vec.zeroed(n)
    for j in 0..n { times.push(fs.mtime_sec(paths.get(j))); order.push(j) }
    var width = 1
    while width<n {
        var lo = 0
        while lo<n {
            var mid = lo+width; if mid>n { mid = n }
            var end = mid+width; if end>n { end = n }
            var a = lo; var b = mid
            for i in lo..end {
                if b==end || (a<mid && times[order[a]]<=times[order[b]]) { tmp[i] = order[a]; a += 1 }
                else { tmp[i] = order[b]; b += 1 }
            }
            lo = end
        }
        for i in 0..n { order[i] = tmp[i] }
        width *= 2
    }
    var sorted = StrVec.with_capacity(n)
    for j in 0..n { sorted.push(paths.get(order[j])) }
    sorted
}
fn run() -> i64 with fs.Read + fs.Write {
    let start = time.now_ns()
    var o = Dict.new(); var types = Dict.new()
    var pats = StrVec.new(); var roots = StrVec.new(); var filters = StrVec.new()
    spec.types(types)
    argv.parse_argv_bytes(o,pats,roots,filters,types)
    if pats.len()==0 && !o.contains("files") {
        if !o.contains("invert-match") { return 1 }
        o.set("empty-pattern-file","1")
    }
    let enc = file.parse_encoding_mode(o.get_or("encoding","auto"))
    var r: Vec[i64] = Vec.new()
    if !o.contains("files") { r = pattern.compile(o,pats) }
    if argv.number(o,"max-count",-1)==0 { return 1 }
    if cli.is_tty() {
        if !o.contains("no-heading") { o.set("heading","1") }
        if !o.contains("no-line-number") { o.set("line-number","1") }
        if o.get_or("color","auto")=="auto" && cli.color_enabled() { o.set("paint","1") }
    }
    if o.get("color")=="always" || o.get("color")=="ansi" { o.set("paint","1") }
    var paths = StrVec.new(); var explicit = Dict.new()
    var error = false
    var show = roots.len()>1 || o.contains("with-filename")
    for j in 0..roots.len() {
        let root = roots.get(j)
        if fs.is_dir(root) { show = true; walk.collect(root,o,filters,types,paths) }
        else { paths.push(root); explicit.set(root,"1") }
    }
    if show && !o.contains("no-filename") { o.set("show","1") }
    let sortPaths = o.get("sort")=="path" && explicit.keys().len()<paths.len()
    if sortPaths || o.get("sort")=="modified" { paths.sort() }
    if o.get("sort")=="modified" { paths = modified(paths) }
    var out = Bytes.with_capacity(65536)
    var found = false
    for j in 0..paths.len() {
        var i = j; if o.contains("sortr") && (sortPaths || o.get("sort")=="modified") { i = paths.len()-1-j }
        let path = paths.get(i)
        if (path!="-" || o.contains("files")) && !fs.exists(path) {
            if !o.contains("no-messages") { eprintln("hgrep: "+raw.display_safe(path)+": No such file or directory") }
            error = true; continue
        }
        if o.contains("files") {
            found = true
            if !o.contains("quiet") { output.path(out,o,path,"\n") }
        } else if path=="-" {
            let d = argv.stdin_bytes()
            if decompress.process(d,"<stdin>",false,o,r,enc,out,error) { found = true }
        } else {
            let d = fs.read_bytes(path)
            if decompress.process(d,path,!explicit.contains(path),o,r,enc,out,error) { found = true }
        }
        if regex.take_limit_error() {
            var label = path; if path=="-" { label = "<stdin>" }
            if !o.contains("no-messages") { eprintln("hgrep: "+label+": PCRE2: error matching: match limit exceeded") }
            error = true
        }
        if found && o.contains("quiet") && !o.contains("stats") && !o.contains("json") { return 0 }
    }
    if !o.contains("files") && (o.contains("stats") || o.contains("json")) { stats.summary(out,o.contains("json"),time.now_ns()-start,o.get("mode")!="",o.contains("paint")) }
    if out.len()>0 && !fs.write_bytes("/dev/stdout",out) { return 2 }
    if error { return 2 }
    if found { return 0 }
    1
}
fn main() -> i64 { run() }
