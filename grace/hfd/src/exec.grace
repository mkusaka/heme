use std.fs
use std.str
use std.collections.{Dict}
use argv
use std.sys
use std.io
use template
use format

pub fn split_paths(blob: Bytes) -> StrVec {
    var paths = StrVec.new(); var i = 0
    while i<blob.len() {
        var end = blob.find_byte(0,i)
        if end<0 { end = blob.len() }
        if end>i { paths.push(blob.slice_str(i,end-i)) }
        i = end+1
    }
    paths
}
fn command(o: Dict,i: i64) -> StrVec {
    let key = argv.item(o,"commands",i)
    var words = StrVec.new()
    for j in 0..argv.count(o,key) { words.push(argv.item(o,key,j)) }
    words
}
pub fn argv_batch(words: StrVec,paths: StrVec,first: i64,last: i64) -> StrVec {
    var result = StrVec.new(); var has = false
    for i in 0..words.len() {
        let word = words.get(i)
        if template.tokens(word) {
            has = true
            for j in first..last { result.push(format.generate(word,paths.get(j),"/")) }
        } else { result.push(format.generate(word,"","/")) }
    }
    if !has { for j in first..last { result.push(paths.get(j)) } }
    result
}
pub fn batch_end_with(words: StrVec,paths: StrVec,start: i64,budget: i64,cap: i64) -> i64 {
    var used = 0; var fmt = "{}"
    for i in 0..words.len() {
        let w = words.get(i)
        if template.tokens(w) { fmt = w }
        used += str.len(format.generate(w,"","/"))+1
    }
    var end = start
    while end<paths.len() && end-start<cap {
        used += str.len(format.generate(fmt,paths.get(end),"/"))+1
        if end>start && used>budget { break }
        end += 1
    }
    end
}
// Keep inherited descriptors in the CLI: Grace's capture strings truncate at NUL.
// The in-memory test driver requests capture for its text assertions.
fn launch(args: StrVec,capture: bool,mut out: Bytes) -> i64 with fs.Read {
    var code = 0
    if capture {
        code = sys.exec_capture(args)
        out.push_str(sys.last_stdout())
        io.eprint(sys.last_stderr())
    } else { code = sys.exec_argv(args) }
    if code<0 { eprintln("hfd: could not start or wait for a command") }
    // execvp failure and a real exit 127 share the same return value.
    if code==127 {
        let name = args.get(0)
        if sys.find_in_path(name)=="" || fs.is_dir(name) {
            var why = "No such file or directory"
            if fs.exists(name) { why = "Permission denied" }
            eprintln("hfd: could not run '"+name+"': "+why)
        }
    }
    code
}
pub fn run_many(o: Dict,paths: StrVec,mut out: Bytes) -> i64 with fs.Read {
    execute(o,paths,true,mut out)
}
pub fn execute(o: Dict,paths: StrVec,capture: bool,mut out: Bytes) -> i64 with fs.Read {
    let n = argv.count(o,"commands")
    var status = 0
    if o.get("exec")=="batch" {
        var cap = argv.num(o,"batch-size",0); if cap==0 { cap = 4096 }
        for i in 0..n {
            let words = command(o,i)
            var start = 0
            while start<paths.len() {
                let end = batch_end_with(words,paths,start,128000,cap)
                let args = argv_batch(words,paths,start,end)
                if launch(args,capture,mut out)!=0 { status = 1 }
                start = end
            }
        }
    } else {
        for j in 0..paths.len() {
            for i in 0..n {
                let words = command(o,i)
                let args = argv_batch(words,paths,j,j+1)
                if launch(args,capture,mut out)!=0 { status = 1; break }
            }
        }
    }
    status
}
