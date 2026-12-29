use std.str
use lines
pub fn start_ink(mut out:Bytes,code:i64) {
    if code!=0 { out.push(27); out.push_str("["+str.from_i64(code)+"m") }
}
pub fn end_ink(mut out:Bytes,code:i64) {
    if code!=0 { out.push(27); out.push_str("[0m") }
}
pub fn header(mut out:Bytes,s:str,ink:i64) {
    start_ink(mut out,ink); out.push_str(s); end_ink(mut out,ink); out.push(10)
}
fn lead(mut out:Bytes,p:str,tab:bool) {
    if p=="" { return }
    if tab {
        if p!=" " { out.push(str.byte_at(p,0)) }
        out.push(9)
    } else { out.push_str(p) }
}
pub fn rows(mut out:Bytes,d:Bytes,s:Vec[i64],l:i64,r:i64,p:str,color:i64,o:Vec[i64]) {
    let ink=color*o[155]
    if p=="" && o[116]==0 { lines.append(mut out,d,s[l],s[r]); return }
    for i in l..r {
        let lo=s[i]; var hi=s[i+1]
        let complete=d[hi-1]==10
        if complete { hi-=1 }
        start_ink(mut out,ink)
        if o[154]>0 && lo==hi && p!="" {
            let c=str.byte_at(p,0)
            if c!=32 { out.push(c) }
        } else { lead(mut out,p,o[84]>0) }
        if o[116]==0 { lines.append(mut out,d,lo,hi) }
        else {
            var col=0
            for j in lo..hi {
                let c=d[j]
                if c==9 {
                    let n=8-col%8
                    for k in 0..n { out.push(32) }
                    col+=n
                } else if c==13 {
                    out.push(c); col=0
                    if j+1<hi && str.len(p)>1 { lead(mut out,p,o[84]>0) }
                } else if c==8 { if col>0 { out.push(c); col-=1 } }
                else { out.push(c); if c>=32 && c<127 { col+=1 } }
            }
        }
        end_ink(mut out,ink)
        if complete { out.push(10) }
        else if p!="" { out.push_str("\n\\ No newline at end of file\n") }
    }
}
