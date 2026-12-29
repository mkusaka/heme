use render
use std.simd.{u8x16}
fn printable(d:Bytes,l:i64,n:i64) -> bool {
    var i=l
    while i+16<=l+n {
        let v=u8x16.load(d,i)
        if v.lt(u8x16.splat(32)).any() || v.gt(u8x16.splat(126)).any() { return false }
        i+=16
    }
    if i<l+n && n>=16 {
        let v=u8x16.load(d,l+n-16)
        return v.ge(u8x16.splat(32)).all() && v.le(u8x16.splat(126)).all()
    }
    while i<l+n { if d[i]<32 || d[i]>126 { return false }; i+=1 }
    true
}
fn pad(mut out:Bytes,x:i64,y:i64,tabs:bool) {
    var p=x
    if tabs { while p/8<y/8 { out.push(9); p+=8-p%8 } }
    while p<y { out.push(32); p+=1 }
}
fn column(mut out:Bytes,d:Bytes,l:i64,r:i64,origin:i64,width:i64,expand:bool) -> i64 {
    var x=0; var drawn=0
    for i in l..r {
        let c=d[i]
        if c==10 { break }
        if c==13 { out.push(c); pad(mut out,0,origin,!expand); x=0; drawn=0 }
        else if c==8 {
            if x>0 {
                x-=1
                if x<width {
                    if drawn>x { out.push(c) } else { pad(mut out,drawn,x,false) }
                    drawn=x
                }
            }
        } else if c==9 {
            let next=x+8-x%8
            if x==drawn {
                if expand { drawn=next; if drawn>width { drawn=width }; pad(mut out,x,drawn,false) }
                else if next<width { out.push(c); drawn=next }
            }
            x=next
        } else if c>=32 && c<=126 {
            if x<width { out.push(c); drawn=x+1 }
            x+=1
        } else if c==0 || c==11 || c==12 { if x<width { out.push(c) } }
        else if x<=width { out.push(c); drawn=x }
    }
    drawn
}
pub fn columns(mut out:Bytes,a:Bytes,b:Bytes,s:Vec[i64],t:Vec[i64],l:i64,r:i64,u:i64,v:i64,common:bool,o:Vec[i64]) {
    if common && o[137]>0 { return }
    var end=v
    if common && o[136]>0 { end=u }
    let expand=o[116]>0
    var step=8
    if expand { step=1 }
    var right=(o[2]+3+step)/(step*2)*step
    var w=0
    if right>3 && right<o[2] { w=right-3; if o[2]-right<w { w=o[2]-right } }
    if w==0 { right=o[2] }
    let mark=(right+w-1)/2
    var i=l; var j=u
    while i<r || j<end {
        let x0=s[i]; let y0=t[j]
        if i<r { i+=1 }; if j<end { j+=1 }
        let x1=s[i]; let y1=t[j]
        let an=x1>x0 && a[x1-1]==10
        let bn=y1>y0 && b[y1-1]==10
        // In an unnormalized common run both columns have identical bytes.
        let len=x1-x0-1
        if common && an && bn && o[3]==0 && o[105]==0 && o[66]==0 && !expand && len>0 && len<=w && right%8==0 && printable(a,x0,len) {
            let tabs=right/8-len/8
            let p=out.len(); let q=p+len+tabs
            out.reserve(2*len+tabs+1)
            out.set_len(q+len+1)
            out.copy_from(p,a,x0,len)
            for z in (p+len)..q { out[z]=9 }
            out.copy_from(q,b,y0,len+1)
            continue
        }
        var c=32
        if x0==x1 { c=62; if common { c=41 } }
        else if y0==y1 { c=60; if common { c=40 } }
        else if !common { c=124; if an!=bn { c=92; if an { c=47 } } }
        var ink=0
        if c==60 { ink=31*o[155] }; if c==62 { ink=32*o[155] }
        render.start_ink(mut out,ink)
        var x=column(mut out,a,x0,x1,0,w,expand)
        if c!=32 { pad(mut out,x,mark,!expand); out.push(c); x=mark+1 }
        if y1>y0 && b[y0]!=10 { pad(mut out,x,right,!expand); column(mut out,b,y0,y1,right,w,expand) }
        if an || bn { out.push(10) }
        render.end_ink(mut out,ink)
    }
}
