use std.sys
use std.fs
use std.str
use argv
use cli_text
use compile
use regex
use replace
use preview

fn unsafe_file_reason(path: str, view: bool) -> str with fs.Read {
    if !fs.exists(path) {
        for i in 1..str.len(path) {
            if str.byte_at(path,i)==47 && fs.is_file(str.slice(path,0,i)) { return "Not a directory" }
        }
        return "No such file or directory"
    }
    if !view {
        var i=str.len(path)
        while i>0 && str.byte_at(path,i-1)!=47 { i-=1 }
        let leaf=str.slice(path,i,str.len(path))
        if leaf!="" && leaf!="." && leaf!=".." {
            var dir="."
            if i>0 { dir=str.slice(path,0,i) }
            if fs.abs_path(path)!=fs.path_join(fs.abs_path(dir),leaf) { return "refusing to replace symlink" }
        }
    }
    if fs.is_dir(path) { return "is_dir" }
    if !view && !fs.is_file(path) { return "not a regular file" }
    ""
}
fn read_source(path: str,stdin: bool) -> Bytes with fs.Read {
    if !stdin { return fs.read_bytes(path) }
    var b=Bytes.with_capacity(65536)
    while !sys.stdin_eof() {
        let s=sys.read_stdin_bytes(1)
        if !sys.stdin_eof() { b.push(str.byte_at(s,0)) }
    }
    b
}
fn main() -> i64 {
    var o: Vec[i64]=Vec.zeroed(9); var args=StrVec.new(); var stdin: Vec[i64]=Vec.new()
    let task=argv.parse_raw(mut o,mut args,mut stdin)
    if task>=0 { return task }
    let p=Bytes.from_str(args.get(0)); let tpl=compile.unescape_replacement(args.get(1),o[0]!=0)
    var r=regex.compile(compile.build_pattern(p,o),"-")
    if r[3]!=0 { eprintln("hsd: invalid regex: "+regex.error(r)+compile.range(r[4],r[5])); return 2 }
    var parts: Vec[i64]=Vec.new()
    if o[0]!=0 { parts.push(0); parts.push(tpl.len()) } else {
        let msg=compile.compile_cap_template(r,tpl,mut parts)
        if msg!="" { eprintln("hsd: invalid replacement: "+msg); return 2 }
    }
    var st: Vec[i64]=Vec.zeroed(3); var output=Bytes.new(); var rc=0
    var out=Bytes.new(); var spans: Vec[i64]=Vec.new()
    for i in 0..stdin.len() {
        let path=args.get(i+2); let input=stdin[i]!=0
        var label=cli_text.display_safe(path)
        if input { label="<stdin>" } else {
            let why=unsafe_file_reason(path,o[1]!=0)
            if why!="" { eprintln("hsd: "+label+": "+why); rc=2; continue }
        }
        let t=read_source(path,input)
        // The stdin line-safe path strips the last complete line's LF before matching.
        var boundary = -1
        if input && o[1]==0 && r[24]!=0 {
            var pos=t.len()
            while pos>0 { pos-=1; if t[pos]==10 { boundary=pos; break } }
        }
        r[23]=boundary
        regex.materialize(mut r,t.len())
        if !input && fs.is_file(path) && fs.file_size(path)!=t.len() { eprintln("hsd: "+label+": Permission denied"); rc=2; continue }
        st[0]+=1
        out.clear(); out.reserve(t.len()); spans.clear()
        // Negative encoding: count matches but write the original buffer.
        var n=replace.replace_bytes_scratch(o,r,p,tpl,parts,t,mut out,mut spans)
        let original=n<0
        if original { n=0-n-1 }
        st[2]+=n
        if o[1]!=0 {
            preview.append_preview(mut output,label,t,spans,out)
            if o[3]==0 && output.len()>0 {
                fs.write_bytes("/dev/stdout",output); output.clear()
            }
        }
        else if input && o[3]==0 && original { regex.append(mut output,t,0,t.len()) }
        else if input { if o[3]==0 { regex.append(mut output,out,0,out.len()) } }
        else if n>0 {
            // Preserve the inode and mode, as in the toml port.
            var ok=false
            if original { ok=fs.write_bytes(path,t) && fs.file_size(path)==t.len() }
            else { ok=fs.write_bytes(path,out) && fs.file_size(path)==out.len() }
            if !ok { eprintln("hsd: "+label+": Permission denied"); rc=2; continue }
        }
        if n>0 { st[1]+=1 }
    }
    if o[3]!=0 { let json=preview.format_json(st,o[1]!=0,output); fs.write_bytes("/dev/stdout",json) }
    else if output.len()>0 { fs.write_bytes("/dev/stdout",output) }
    rc
}
