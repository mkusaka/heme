use std.str
use std.fs
use std.sys

pub fn write(b: Bytes) -> i64 with fs.Write {
    if b.len()==0 || fs.write_bytes("/dev/stdout",b) { return 0 }
    eprintln("[hbat error]: cannot write the output"); 1
}

// Like Blood, split words, not shell syntax. Never interpolate pager text into code.
fn words(raw: str) -> StrVec {
    var args=StrVec.new()
    var start=0
    for i in 0..str.len(raw) {
        let x=str.byte_at(raw,i)
        if x==32 || (x>=9 && x<=13) {
            if i>start { args.push(str.slice(raw,start,i)) }
            start=i+1
        }
    }
    if start<str.len(raw) { args.push(str.slice(raw,start,str.len(raw))) }
    args
}

fn temp_file() -> str {
    var mk=StrVec.new()
    mk.push("/usr/bin/mktemp")
    mk.push(fs.path_join(sys.temp_dir(),"hbat.XXXXXXXXXX"))
    if sys.exec_capture(mk)!=0 { return "" }
    let path=sys.last_stdout()
    if !str.ends_with(path,"\n") { return "" }
    str.slice(path,0,str.len(path)-1)
}

pub fn sink_close(b: Bytes,page: StrVec) -> i64 with fs.Read + fs.Write {
    if b.len()==0 || page.len()==0 { return write(b) }
    let args=words(page.get(0))
    if args.len()==0 { return write(b) }
    let program=sys.find_in_path(args.get(0))
    if program=="" || !fs.is_file(program) { return write(b) }
    // Capture uses NUL-terminated strings and replaces stdout/stderr with pipes.
    // Use a private spool and a fixed redirection instead; exec inherits the tty.
    let path=temp_file()
    if path=="" || !fs.write_bytes(path,b) || fs.file_size(path)!=b.len() {
        if path!="" { fs.remove(path) }
        eprintln("[hbat error]: cannot buffer pager input"); return 2
    }
    var cmd=StrVec.new()
    cmd.push("/bin/sh"); cmd.push("-c")
    cmd.push("exec \"$@\" < \"$0\"")
    cmd.push(path); cmd.push(program)
    for i in 1..args.len() { cmd.push(args.get(i)) }
    let status=sys.exec_argv(cmd)
    fs.remove(path)
    if status<0 { return write(b) }
    if status==0 || status==141 { return 0 }
    1
}
