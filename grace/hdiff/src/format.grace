use std.str
use render
use side
fn num(x:i64) -> str { str.from_i64(x) }
pub fn range_text(l:i64,r:i64,sep:str) -> str {
    if l==r { return num(l) }
    if r==l+1 { return num(r) }
    num(l+1)+sep+num(r)
}
fn count(l:i64,r:i64) -> str {
    if l==r { return num(l)+",0" }
    if r==l+1 { return num(r) }
    num(l+1)+","+num(r-l)
}
fn single(mut out:Bytes,a:Bytes,b:Bytes,s:Vec[i64],t:Vec[i64],l:i64,r:i64,u:i64,v:i64,o:Vec[i64]) {
    var cmd="c"
    if l==r { cmd="a" } else if u==v { cmd="d" }
    if o[0]==0 {
        render.header(mut out,range_text(l,r,",")+cmd+range_text(u,v,","),36*o[155])
        render.rows(mut out,a,s,l,r,"< ",31,o)
        if cmd=="c" { out.push_str("---\n") }
        render.rows(mut out,b,t,u,v,"> ",32,o)
    } else if o[110]>0 {
        if l<r { out.push_str("d"+num(l+1)+" "+num(r-l)+"\n") }
        if u<v { out.push_str("a"+num(r)+" "+num(v-u)+"\n"); render.rows(mut out,b,t,u,v,"",0,o) }
    } else {
        var first=u
        if o[101]>0 {
            out.push_str(range_text(l,r,",")+cmd+"\n")
            for i in u..v {
                let p=t[i]
                if t[i+1]==p+2 && b[p]==46 && b[p+1]==10 {
                    render.rows(mut out,b,t,first,i,"",0,o)
                    out.push_str("..\n.\ns/.//\n"); first=i+1
                    if first==v { return }
                    out.push_str("a\n")
                }
            }
        } else { out.push_str(cmd+range_text(l,r," ")+"\n") }
        if first<v { render.rows(mut out,b,t,first,v,"",0,o); out.push_str(".\n") }
    }
}
fn context_side(mut out:Bytes,d:Bytes,s:Vec[i64],e:Vec[i64],from:i64,to:i64,start:i64,end:i64,k:i64,o:Vec[i64]) {
    var sign="- "; var ink=31
    if k==0 { render.header(mut out,"*** "+range_text(start,end,",")+" ****",36*o[155]) }
    else { render.header(mut out,"--- "+range_text(start,end,",")+" ----",36*o[155]); sign="+ "; ink=32 }
    var p=from
    while p<to && e[p+k]==e[p+k+1] { p+=5 }
    if p==to { return }
    p=from
    var i=start
    while p<to {
        render.rows(mut out,d,s,i,e[p+k],"  ",ink,o)
        var prefix=sign
        if e[p+2-k]!=e[p+3-k] { prefix="! " }
        i=e[p+k+1]
        render.rows(mut out,d,s,e[p+k],i,prefix,ink,o)
        p+=5
    }
    render.rows(mut out,d,s,i,end,"  ",ink,o)
}
fn hunks(mut out:Bytes,a:Bytes,b:Bytes,s:Vec[i64],t:Vec[i64],e:Vec[i64],o:Vec[i64]) {
    var p=0
    let margin=o[1]
    while p<e.len() {
        let from=p
        var visible=e[p+4]==0
        var lead=e[p]
        if p>0 { lead-=e[p-4] }
        if lead>margin { lead=margin }
        let l=e[p]-lead; let u=e[p+2]-lead
        p+=5
        while p<e.len() {
            let gap=e[p]-e[p-4]
            if gap>2*margin || (gap>=margin && e[p+4]>0) { break }
            if e[p+4]==0 { visible=true }
            p+=5
        }
        if !visible { continue }
        var end=s.len()-1
        if p<e.len() { end=e[p] }
        var trail=end-e[p-4]
        if trail>margin { trail=margin }
        let r=e[p-4]+trail; let v=e[p-2]+trail
        if o[99]>0 {
            out.push_str("***************\n")
            context_side(mut out,a,s,e,from,p,l,r,0,o)
            context_side(mut out,b,t,e,from,p,u,v,2,o)
        } else {
            render.header(mut out,"@@ -"+count(l,r)+" +"+count(u,v)+" @@",36*o[155])
            var k=from; var i=l
            while k<p {
                render.rows(mut out,a,s,i,e[k]," ",0,o)
                render.rows(mut out,a,s,e[k],e[k+1],"-",31,o)
                render.rows(mut out,b,t,e[k+2],e[k+3],"+",32,o)
                i=e[k+1]; k+=5
            }
            render.rows(mut out,a,s,i,r," ",0,o)
        }
    }
}
pub fn output(mut out:Bytes,a:Bytes,b:Bytes,s:Vec[i64],t:Vec[i64],e:Vec[i64],o:Vec[i64]) {
    if o[117]+o[99]>0 { hunks(mut out,a,b,s,t,e,o); return }
    var i=0; var j=0
    for z in 0..(e.len()/5) {
        var p=z*5
        if o[101]>0 { p=e.len()-5-p }
        if e[p+4]>0 { continue }
        let l=e[p]; let r=e[p+1]; let u=e[p+2]; let v=e[p+3]
        if o[121]>0 {
            side.columns(mut out,a,b,s,t,i,l,j,u,true,o)
            side.columns(mut out,a,b,s,t,l,r,u,v,false,o)
            i=r; j=v
        } else { single(mut out,a,b,s,t,l,r,u,v,o) }
    }
    if o[121]>0 { side.columns(mut out,a,b,s,t,i,s.len()-1,j,t.len()-1,true,o) }
}
