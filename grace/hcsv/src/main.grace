use std.str
use std.sys
use std.fs
use argv
use help
use stream
use utf
use index

fn main() -> i64 {
    var words = StrVec.new()
    for i in 0..sys.argc() { words.push(sys.arg(i)) }
    var o = argv.defaults()
    var pos = StrVec.new()
    var paths = StrVec.new()
    let action = argv.parse_raw(words,o,pos,paths)
    if action == 1 { help.usage(); return 0 }
    if action == 2 { println("hcsv 0.1.0"); return 0 }
    var out = Bytes.with_capacity(65536)
    if o[8] == 1 {
        let path = paths.get(paths.len()-1)
        var display = utf.display_safe(path)
        if path == "" { display = "<stdout>" }
        if !fs.exists(path) { argv.fault(display+": No such file or directory") }
        if pos.get(0) == "index" && !fs.is_file(path) { argv.fault("'index' requires a regular file: "+display) }
        if fs.is_dir(path) { argv.fault(display+": Is a directory") }
        var data = fs.read_bytes(path)
        if data.len() == 0 && fs.file_size(path) > 0 { argv.fault(display+": Permission denied") }
        stream.run_stream(data,o,pos,out)
        if pos.get(0) == "index" { index.run_index_file(paths) }
    } else {
        var data = Bytes.with_capacity(8192)
        while !sys.stdin_eof() {
            let s = sys.read_stdin_bytes(1)
            if !sys.stdin_eof() { data.push(str.byte_at(s,0)) }
        }
        stream.run_stream(data,o,pos,out)
    }
    if out.len() > 0 && !fs.write_bytes("/dev/stdout",out) { return 2 }
    0
}
