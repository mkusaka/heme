use std.sys
use std.str
use std.fs
use argv
use cli
fn reason(path: str) -> str with fs.Read {
    if fs.is_dir(path) { return "Is a directory" }
    let parent = fs.path_parent(path)
    if fs.is_file(parent) { return "Not a directory" }
    if str.eq(path,"") || (!fs.exists(path) && (str.len(parent)==0 || !fs.exists(parent))) { return "No such file or directory" }
    "Permission denied"
}
pub fn io_read_inputs(files: StrVec, o: Vec[i64], mut cuts: Vec[i64]) -> Bytes with fs.Read {
    var d = Bytes.with_capacity(65536)
    var count = 0
    for i in 0..files.len() {
        let path = files.get(i)
        let start = d.len()
        if str.eq(path,"-") {
            while !sys.stdin_eof() {
                let s = sys.read_stdin_bytes(1)
                if !sys.stdin_eof() { d.push(str.byte_at(s,0)) }
            }
        } else {
            var label = "cannot read: "
            if o[3]!=0 { label = "open failed: " }
            if !fs.exists(path) {
                var why = "No such file or directory"
                if fs.is_file(fs.path_parent(path)) { why = "Not a directory" }
                cli.fault(label+argv.display_safe(path)+": "+why)
            }
            if fs.is_dir(path) { cli.fault("read failed") }
            var data = fs.read_bytes(path)
            if data.len()==0 && fs.file_size(path)>0 { cli.fault(label+argv.display_safe(path)+": Permission denied") }
            if files.len()==1 && o[6]==0 {
                if data.len()>0 && data[data.len()-1]!=o[2] { data.push(o[2]) }
                return data
            }
            d.reserve(data.len()+1)
            d.set_len(start+data.len())
            d.copy_from(start,data,0,data.len())
        }
        if d.len()>start && d[d.len()-1]!=o[2] { d.push(o[2]) }
        if o[6]!=0 {
            var p = start
            while p<d.len() { p = d.find_byte(o[2],p)+1; count += 1 }
            cuts.push(count)
        }
    }
    d
}
pub fn io_sink_finish(out: StrVec, data: Bytes) with fs.Read + fs.Write {
    if out.len()==0 {
        if data.len()>0 && !fs.write_bytes("/dev/stdout",data) { cli.fault("write failed") }
    } else {
        let path = out.get(0)
        if !fs.write_bytes(path,data) { cli.fault("open failed: "+argv.display_safe(path)+": "+reason(path)) }
    }
}
