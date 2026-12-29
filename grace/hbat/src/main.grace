use std.sys
use std.fs
use std.str
use options
use argv
use colors
use render
use io_pager
use changes

fn stdin_bytes() -> Bytes {
    var b=Bytes.with_capacity(8192)
    while !sys.stdin_eof() {
        let s=sys.read_stdin_bytes(1)
        if !sys.stdin_eof() { b.push(str.byte_at(s,0)) }
    }
    b
}
fn load(path: str,stdin: bool) -> Bytes with fs.Read {
    if stdin { return stdin_bytes() }
    fs.read_bytes(path)
}
fn main() -> i64 {
    var c: Vec[i64]=Vec.zeroed(32)
    var files=StrVec.new()
    var names=StrVec.new()
    var ranges: Vec[i64]=Vec.new()
    var hl: Vec[i64]=Vec.new()
    var page=StrVec.new()
    var words=StrVec.new()
    for i in 0..sys.argc() { words.push(sys.arg(i)) }
    options.parse_cli_args(words,mut c,mut files,mut names,mut ranges,mut hl,mut page)
    var sgr=StrVec.new()
    var ids: Vec[i64]=Vec.new()
    colors.bake_theme_sgr(c,mut sgr,mut ids)
    // Slot 32: buffered (0), direct chunks (1), write failure (-1).
    c.push(if files.len()==1 && page.len()==0 { 1 } else { 0 })
    var status=0
    var out=Bytes.with_capacity(65536)
    for i in 0..files.len() {
        let path=files.get(i)
        let stdin=path=="-" && (c[28]==0 || i+1<c[28])
        let label=argv.display_safe(path)
        if !stdin && !fs.exists(path) { eprintln("[hbat error]: '"+label+"': No such file or directory"); status=1; continue }
        if !stdin && fs.is_dir(path) { eprintln("[hbat error]: '"+label+"' is a directory"); status=1; continue }
        let name=if i<names.len() { names.get(i) } else if stdin { "STDIN" } else { label }
        let b=load(path,stdin)
        if !stdin && b.len()==0 && fs.file_size(path)>0 {
            eprintln("[hbat error]: '"+label+"': Permission denied"); status=1; continue
        }
        if files.len()==1 && render.can_passthrough(c,ranges,hl) { return io_pager.sink_close(b,page) }
        let before=out.len()
        var marks: Vec[i64]=Vec.new()
        if !stdin && (c[20]==1 || (c[7]==1 && (c[3] & 2)!=0)) {
            changes.compute_git_changes(path,mut marks)
        }
        render.render_bytes(mut out,b,name,stdin,mut c,ranges,hl,sgr,ids,marks)
        if c[32]<0 { return 1 }
        if out.len()>before { c[29]+=1 }
    }
    let result=io_pager.sink_close(out,page)
    if result!=0 { return result }
    status
}
