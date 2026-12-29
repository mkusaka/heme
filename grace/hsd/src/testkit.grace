use std.str
use regex
use compile
use replace
use preview

pub fn run(pat: str, repl: str, data: Bytes, flags: str, limit: i64, count: i64) -> Bytes {
    var o: Vec[i64]=Vec.zeroed(9); o[2]=limit; o[6]=1
    for i in 0..str.len(flags) {
        let x=str.byte_at(flags,i)
        if x==70 { o[0]=1 } else if x==112 { o[1]=1 } else if x==105 { o[5]=1 } else if x==101 { o[6]=0 } else if x==115 { o[7]=1 } else if x==119 { o[8]=1 }
    }
    let p=Bytes.from_str(pat)
    let r=regex.compile(compile.build_pattern(p,o),"-")
    assert(r[3]==0)
    let tpl=compile.unescape_replacement(repl,o[0]!=0)
    var parts: Vec[i64]=Vec.new()
    if o[0]!=0 { parts.push(0); parts.push(tpl.len()) } else {
        let msg=compile.compile_cap_template(r,tpl,mut parts)
        assert(str.eq(msg,""))
    }
    var s: Vec[i64]=Vec.new(); var out=Bytes.new()
    let n=replace.replace_bytes_scratch(o,r,p,tpl,parts,data,mut out,mut s)
    if n<0 {
        assert(-1-n==count)
        regex.append(mut out,data,0,data.len())
    } else { assert(n==count) }
    if o[1]!=0 { var diff=Bytes.new(); preview.append_preview(mut diff,"f.txt",data,s,out); return diff }
    out
}
pub fn check(p: str, repl: str, data: str, flags: str, limit: i64, count: i64, expected: str) {
    let b=run(p,repl,Bytes.from_str(data),flags,limit,count)
    assert(str.eq(b.to_str(),expected))
}
