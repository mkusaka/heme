use lines
fn number(d:Bytes,mut p:i64,end:i64) -> i64 {
    var x=0
    let l=p
    while p<end && d[p]>=48 && d[p]<=57 {
        if p-l>=18 { return -1 }
        x=10*x+d[p]-48
        p+=1
    }
    if p==l { return -1 }
    x
}
pub fn hunk_header(d:Bytes,l:i64,r:i64,mut h:Vec[i64]) -> bool {
    if r-l<2 || d[l]!=64 || d[l+1]!=64 { return false }
    var p=l+2
    for k in 0..3 {
        if p>=r || d[p]!=32 { return false }
        while p<r && d[p]==32 { p+=1 }
        if k==2 { break }
        if p>=r || d[p]!=45-k*2 { return false }
        p+=1
        let start=number(d,mut p,r)
        var n=1
        if p<r && d[p]==44 { p+=1; n=number(d,mut p,r) }
        if start<0 || n<0 || (start==0 && n>0) { return false }
        h.push(start); h.push(n)
    }
    if p+2>r || d[p]!=64 || d[p+1]!=64 { return false }
    p+=2
    p==r || d[p]==32 || d[p]==9 || d[p]==10 || d[p]==13
}
fn file_header(d:Bytes,p:i64,r:i64,c:i64) -> bool {
    r-p>=4 && d[p]==c && d[p+1]==c && d[p+2]==c && (d[p+3]==32 || d[p+3]==9)
}
// 0 success, 1 mismatch, 2 malformed, 3 multi-file.
pub fn apply_unified(mut out:Bytes,base:Bytes,d:Bytes) -> i64 {
    let ps=lines.split_starts(d); let bs=lines.split_starts(base)
    var i=0; var bi=0; var phase=0; var applied=false; var ended=false
    while i+1<ps.len() {
        let p=ps[i]; let r=ps[i+1]; i+=1
        if r-p>=11 && d.slice_eq_str(p,11,"diff --git ") {
            if phase>0 { return 3 }; phase=1; continue
        }
        if file_header(d,p,r,45) { if phase==2 { return 3 }; phase=2; continue }
        if r-p<2 || d[p]!=64 || d[p+1]!=64 { continue }
        var h=Vec[i64].new()
        if !hunk_header(d,p,r,mut h) { return 2 }
        var target=h[0]; var left=h[1]; var right=h[3]
        if left>0 { target-=1 }
        if target<bi { return 2 }
        if target>=bs.len() { return 1 }
        if target>bi {
            if ended { return 2 }
            lines.append(mut out,base,bs[bi],bs[target]); bi=target; ended=lines.incomplete(out)
        }
        while i+1<ps.len() {
            let s=ps[i]; var e=ps[i+1]; var tag=d[s]
            let blank=tag==10
            if left==0 && right==0 {
                if blank || (file_header(d,s,e,45) && i+2<ps.len() && file_header(d,e,ps[i+2],43)) { break }
            }
            var text=s+1
            if blank { text=s; tag=32 }
            if tag!=32 && tag!=45 && tag!=43 { break }
            if e<=text || d[e-1]!=10 { return 2 }
            i+=1
            let no_nl=i+1<ps.len() && ps[i+1]-e>=2 && d[e]==92 && d[e+1]==32
            if no_nl { if blank { return 2 }; e-=1; i+=1 }
            if tag!=45 && (ended || right==0) { return 2 }
            if tag!=43 {
                if left==0 { return 2 }
                if bi+1>=bs.len() || bs[bi+1]-bs[bi]!=e-text || !base.slice_eq(bs[bi],e-text,d,text) { return 1 }
                left-=1; bi+=1
            }
            if tag!=45 { lines.append(mut out,d,text,e); right-=1; ended=no_nl }
        }
        if left!=0 || right!=0 { return 2 }
        phase=2; applied=true
    }
    if !applied || (ended && bi+1<bs.len()) { return 2 }
    lines.append(mut out,base,bs[bi],base.len())
    0
}
