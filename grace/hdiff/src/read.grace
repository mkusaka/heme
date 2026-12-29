use std.fs
use std.str
use lines
use title
use align
use format
fn identical(mut out:Bytes,x:str,y:str,o:Vec[i64]) -> i64 {
    if o[115]>0 { out.push_str("Files "+x+" and "+y+" are identical\n") }
    0
}
fn differ(mut out:Bytes,x:str,y:str,o:Vec[i64]) -> i64 {
    if o[113]==0 { out.push_str("Binary files ") } else { out.push_str("Files ") }
    out.push_str(x+" and "+y+" differ\n")
    1
}
pub fn loaded(mut out:Bytes,mut a:Bytes,mut b:Bytes,px:str,py:str,names:StrVec,o:Vec[i64],child:bool) -> i64 with fs.Read {
    let x=title.name(names,0,px); let y=title.name(names,1,py)
    let bin=o[97]==0 && (lines.is_binary(a) || lines.is_binary(b))
    let brief=o[113]>0
    let ignores=o[3]+o[105]+o[66]+o[151]>0
    let script=o[101]+o[102]>0 && (!brief || ignores) && o[156]==0
    let warn=script && !bin && (lines.incomplete(a) || lines.incomplete(b))
    let same=a.len()==b.len() && a.slice_eq(0,a.len(),b,0)
    let columns=o[121]>0 && o[137]==0 && !brief && o[156]==0
    if same && !warn && (bin || (!columns && (brief || o[156]==0))) { return identical(mut out,x,y,o) }
    if bin || (brief && !ignores) { return differ(mut out,x,y,o) }
    if warn {
        if lines.incomplete(a) { eprintln("hdiff: "+x+": No newline at end of file\n") }
        if lines.incomplete(b) { eprintln("hdiff: "+y+": No newline at end of file\n") }
    }
    lines.prepare_text(mut a,o[151]>0,script); lines.prepare_text(mut b,o[151]>0,script)
    let s=lines.split_starts(a); let t=lines.split_starts(b)
    let e=align.compare(a,b,s,t,o)
    var add=0; var del=0; var p=0
    while p<e.len() {
        if e[p+4]==0 { add+=e[p+3]-e[p+2]; del+=e[p+1]-e[p] }
        p+=5
    }
    var status=0
    if add+del>0 { status=1 }
    if o[156]>0 && !brief {
        out.push_str(x+" -> "+y+": +"+str.from_i64(add)+" -"+str.from_i64(del)+" ("+str.from_i64(s.len()-1-del)+" unchanged)\n")
        return status
    }
    if status>0 && brief { differ(mut out,x,y,o) }
    else if status>0 || columns {
        title.preamble(mut out,px,py,names,o,child)
        format.output(mut out,a,b,s,t,e,o)
    }
    if warn { return 2 }
    if status==0 { return identical(mut out,x,y,o) }
    status
}
pub fn files_run(mut out:Bytes,x:str,y:str,names:StrVec,o:Vec[i64],child:bool) -> i64 with fs.Read {
    if x==y && o[156]+o[121]==0 { return identical(mut out,title.name(names,0,x),title.name(names,1,y),o) }
    var a=lines.read_operand(x); var b=lines.read_operand(y)
    if x=="-" && y=="-" { lines.append(mut b,a,0,a.len()) }
    var error=false
    if x!="-" && a.len()==0 && fs.file_size(x)>0 { eprintln("hdiff: "+x+": Permission denied"); error=true }
    if y!="-" && b.len()==0 && fs.file_size(y)>0 { eprintln("hdiff: "+y+": Permission denied"); error=true }
    if error { return 2 }
    loaded(mut out,mut a,mut b,x,y,names,o,child)
}
