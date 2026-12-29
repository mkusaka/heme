use std.sys
use std.time
use std.str
use std.fs
use core
use doc
use edit
use fmt
use json
use path
use argv
use cli
use cli.{Options}
fn io_error(file: str, reason: str) -> i64 {
    eprintln("htoml: "+argv.display_safe(file)+": "+reason)
    2
}
fn check_path(file: str, output: bool) -> i64 with fs.Read {
    if output && (file == "." || file == ".." || str.ends_with(file,"/.") || str.ends_with(file,"/..")) { return io_error(file,"Invalid argument") }
    if fs.is_dir(file) { return io_error(file,"Is a directory") }
    if fs.exists(file) { return 0 }
    let slash = str.rfind(file,"/")
    if slash > 0 {
        let parent = str.slice(file,0,slash)
        if fs.is_file(parent) { return io_error(file,"Not a directory") }
        if !fs.exists(parent) { return io_error(file,"No such file or directory") }
    }
    if !output || file == "" || str.ends_with(file,"/") { return io_error(file,"No such file or directory") }
    0
}
fn publish(file: str, out: Bytes) -> i64 with fs.Read + fs.Write {
    if check_path(file,true) != 0 { return 2 }
    let tmp = fs.path_join(fs.path_parent(file),".htoml-"+str.from_i64(sys.pid())+"-"+str.from_i64(time.now_ns()))
    if fs.exists(tmp) { return io_error(file,"File exists") }
    if !fs.write_bytes(tmp,out) { return io_error(file,"Permission denied") }
    if fs.file_size(tmp) != out.len() || !fs.rename(tmp,file) { fs.remove(tmp); return io_error(file,"Permission denied") }
    0
}
fn run(mut p: core.Parser, o: Options, b: Bytes, label: str, file: str) -> i64 with fs.Read + fs.Write {
    core.reset(mut p,b)
    if o.check == 1 || o.cmd == 1 || o.ops.len() > 0 { p.spans_only = 1 }
    doc.parse(mut p)
    if p.err >= 0 {
        eprintln(core.diagnostic(p,label))
        if o.tagged == 1 && o.get.len() == 0 && o.check == 0 { return 1 }
        return 2
    }
    var out = Bytes.with_capacity(b.len()+16)
    if o.ops.len() > 0 {
        let status = edit.edit_bytes(p,o,label,mut out)
        if status != 0 { return status }
    } else if o.cmd == 1 {
        fmt.format(p,o.indent,o.sort == 1,mut out)
        if o.check == 1 {
            if out.len() == b.len() && b.slice_eq(0,b.len(),out,0) { return 0 }
            eprintln("htoml: "+label+": needs formatting")
            return 1
        }
    } else {
        if o.check == 1 { return 0 }
        var id = 0
        if o.get.len() > 0 {
            let query = o.get.get(o.get.len()-1)
            id = path.select(p,query)
            if id < 0 { eprintln("htoml: no value at `"+query+"`"); return 1 }
        }
        json.encode_json_into(p,id,o.tagged == 1,mut out)
        out.push(10)
    }
    if o.place == 1 {
        if out.len() == b.len() && b.slice_eq(0,b.len(),out,0) { return 0 }
        // Resolve symlinks instead of replacing the link. Check for changed
        // content before publication, though this is not an fd identity check.
        let target = fs.abs_path(file)
        let again = fs.read_bytes(target)
        if again.len() != b.len() || !b.slice_eq(0,b.len(),again,0) { return io_error(file,"Invalid argument") }
        // Keep the original inode and mode. A replacement created with the
        // process umask could expose private TOML files. Unlike -o, this is
        // not an atomic rename: Grace has no permission-copying API.
        if !fs.write_bytes(target,out) || fs.file_size(target) != out.len() { return io_error(file,"Write error") }
        return 0
    }
    if o.dest.len() > 0 { return publish(o.dest.get(o.dest.len()-1),out) }
    if !fs.write_bytes("/dev/stdout",out) { return io_error("<stdout>","Write error") }
    0
}
fn main() -> i64 {
    var o = cli.init()
    let status = cli.parse(mut o)
    if status < 0 { return 0 }
    if status > 0 { return status }
    var parser = core.init(Bytes.new(),o.old == 1)
    var result = 0
    for i in o.first..o.files.len() {
        let file = o.files.get(i)
        var code = 0
        if cli.stdin_at(o,i) {
            var b = Bytes.new()
            while !sys.stdin_eof() {
                let s = sys.read_stdin_bytes(1)
                if !sys.stdin_eof() { b.push(str.byte_at(s,0)) }
            }
            code = run(mut parser,o,b,"<stdin>",file)
        } else {
            code = check_path(file,false)
            if code == 0 && o.place == 1 && !fs.is_file(file) { code = io_error(file,"Invalid argument") }
            if code == 0 {
                let data = fs.read_bytes(file)
                if data.len() == 0 && fs.file_size(file) > 0 { code = io_error(file,"Permission denied") }
                else { code = run(mut parser,o,data,argv.display_safe(file),file) }
            }
        }
        if code > result { result = code }
        if code == 2 && (o.check == 0 || o.cmd == 1) { break }
    }
    result
}
