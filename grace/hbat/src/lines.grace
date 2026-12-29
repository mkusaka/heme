use std.str
use utf
use cells
use chrome
use scan

pub fn append(mut out: Bytes,b: Bytes,start: i64,end: i64) {
    let n=end-start
    if n<=12 { for i in start..end { out.push(b[i]) }; return }
    let at=out.len()
    out.reserve(n); out.set_len(at+n); out.copy_from(at,b,start,n)
}
// A cell encodes its next byte position in the high bits, its width in the low bits.
fn cell(b: Bytes,i: i64,col: i64,c: Vec[i64]) -> i64 {
    let x=b[i]
    if x>=32 && x<127 { return (i+1)*2048+1 }
    if x==9 {
        let tab=if c[9]>0 { c[9] } else if c[4]==1 { 4 } else { 8 }
        return (i+1)*2048+tab-col%tab
    }
    if c[4]==0 && scan.control(b,i) { return scan.sequence_end(b,i)*2048 }
    if x<128 { return (i+1)*2048+1+c[4]*c[5] }
    let cp=utf.decode_utf8_unit(b,i,b.len())
    let w=cells.width(cp)
    (i+utf.width(cp))*2048+w
}
fn content(mut out: Bytes,b: Bytes,start: i64,end: i64,c: Vec[i64],mut col: i64) {
    let all=c[4]==1
    if !all && c[9]==0 { append(mut out,b,start,end); return }
    var i=start
    // Short literal tokens: count columns as we copy, without scanning twice.
    if !all && end-start<=16 {
        while i<end {
            let ch=b[i]
            if ch<32 || ch>=127 { break }
            out.push(ch); i+=1
        }
        col+=i-start
    }
    while i<end {
        let x=b[i]
        if x>32 && x<127 || (x==32 && !all) {
            let first=i
            i+=1
            while i<end && b[i]>=32 && b[i]<127 && (!all || b[i]!=32) { i+=1 }
            col+=i-first
            if i-first<=12 { for j in first..i { out.push(b[j]) } } else { append(mut out,b,first,i) }
            continue
        }
        let unit=cell(b,i,col,c)
        let w=unit%2048
        var next=unit/2048
        if next>end { next=end }
        if x==9 {
            if !all { for j in 0..w { out.push(32) } } else if w==1 { out.push_str("↹") } else { out.push_str("├"+str.repeat("─",w-2)+"┤") }
        } else if all && x==32 { out.push_str("·") } else if all && (x<32 || x==127) {
            if c[5]==1 { out.push(94); out.push(if x==127 { 63 } else { x+64 }) } else {
                out.push(226); out.push(144); out.push(if x==127 { 161 } else { 128+x })
            }
        } else { append(mut out,b,i,next) }
        col+=w; i=next
    }
}
fn hspace(b: Bytes,start: i64,end: i64) -> bool {
    for i in start..end { if b[i]!=32 && b[i]!=9 { return false } }
    true
}
fn sgr(mut out: Bytes,codes: Bytes,offsets: Vec[i64],i: i64) {
    let start=offsets[i]; let n=offsets[i+1]-start
    let dst=out.len()
    out.reserve(n); out.set_len(dst+n); out.copy_from(dst,codes,start,n)
}
// Fixed-width numbered gutter without change marks. Fill digits backwards.
fn numbered(mut out: Bytes,w: i64,grid: bool,codes: Bytes,offsets: Vec[i64],num: i64) {
    sgr(mut out,codes,offsets,42)
    let start=out.len()
    out.reserve(w); out.set_len(start+w)
    var i=start+w-1; out[i]=32
    var x=num
    while i>start {
        i-=1
        out[i]=if x==0 { 32 } else { 48+x%10 }
        x/=10
    }
    sgr(mut out,codes,offsets,47)
    if grid { sgr(mut out,codes,offsets,42); out.push_str("│\x1b[0m ") }
}
// Complete, unwrapped color line. lex_line closes the last span at n.
fn colored(mut out: Bytes,b: Bytes,codes: Bytes,offsets: Vec[i64],ids: Vec[i64],spans: Vec[i64],panel: bool) {
    var cur=-1; var p=0
    var dst=out.len()
    let size=b.len()+spans.len()*offsets[offsets.len()-1]
    out.reserve(size); out.set_len(dst+size)
    for i in 0..spans.len() {
        let span=spans[i]
        let kind=span & 31; let e=span>>5
        if kind!=cur {
            if cur>=0 && kind==0 && ids[cur]<128 && hspace(b,p,e) {
                // Carry a non-underlined style across whitespace.
            } else if cur>=0 && ids[cur]==ids[kind] {
                if kind==0 { cur=0 }
            } else if kind!=0 || cur>=0 {
                let idx=if kind==0 { 47 } else { kind }
                let off=offsets[idx]; let len=offsets[idx+1]-off
                out.copy_from(dst,codes,off,len); dst+=len
                cur=if kind==0 { -1 } else { kind }
            }
        }
        if e-p<=4 { for j in p..e { out[dst]=b[j]; dst+=1 } } else {
            out.copy_from(dst,b,p,e-p); dst+=e-p
        }
        p=e
    }
    out.set_len(dst)
    if cur>=0 || panel { out.push_str("\x1b[0m") }
}
pub fn render_line(mut out: Bytes,b: Bytes,n: i64,num: i64,nl: bool,c: Vec[i64],s: StrVec,codes: Bytes,offsets: Vec[i64],ids: Vec[i64],spans: Vec[i64],hl: bool) {
    var start=0; var cur=-1; var idx=0
    let color=c[6]==1
    if color && !hl && c[27]==0 && c[30]==0 && c[4]==0 && n==b.len() && n<=4294967295 && (n==0 || (spans.len()>0 && spans[spans.len()-1]>>5==n)) && (c[9]==0 || b.find_byte(9,0)<0) {
        if c[24]>0 {
            if c[31]<0 { numbered(mut out,c[24],c[25]!=0,codes,offsets,num) } else { chrome.prefix(mut out,c,s,num) }
        }
        colored(mut out,b,codes,offsets,ids,spans,c[24]>0)
        if nl || (c[7]==1 && c[3]!=0) { out.push(10) }
        return
    }
    let base=if c[9]==0 && c[4]==0 { c[24]+2*c[25] } else { 0 }
    let offset=if hl { 21 } else { 0 }
    while true {
        var end=start; var width=0
        if c[27]!=0 || hl {
            while end<n {
                let u=cell(b,end,width+base,c)
                let w=u%2048
                if c[27]!=0 && w>0 && width+w>c[26] && width>0 { break }
                width+=w; end=u/2048
            }
        } else { end=n }
        chrome.prefix(mut out,c,s,if start==0 { num } else { 0 })
        var col=0
        if color {
            if cur>=0 { sgr(mut out,codes,offsets,cur+offset) }
            var p=start
            while p<end {
                while idx<spans.len() && spans[idx]/32<=p { idx+=1 }
                var e=end; var kind=0
                if idx<spans.len() {
                    kind=spans[idx]%32
                    if spans[idx]/32<e { e=spans[idx]/32 }
                }
                if c[30]!=0 && c[4]==0 {
                    var q=p
                    while q<e {
                        if scan.control(b,q) { q=scan.sequence_end(b,q); if q>e { e=q } } else { q+=1 }
                    }
                }
                if hl {
                    if kind!=cur { sgr(mut out,codes,offsets,kind+21); cur=kind }
                } else if cur>=0 && kind==0 && c[4]==0 && ids[cur]<128 && hspace(b,p,e) {
                    // A non-underlined token may carry across horizontal space.
                } else if cur>=0 && ids[cur]==ids[kind] {
                    if kind==0 { cur=0 }
                } else if kind!=0 { sgr(mut out,codes,offsets,kind); cur=kind } else if cur>=0 { sgr(mut out,codes,offsets,47); cur=-1 }
                content(mut out,b,p,e,c,mut col); p=e
            }
        } else { content(mut out,b,start,end,c,mut col) }
        if end>=n {
            let pad=hl && width<c[26]
            if pad { out.push_str(s.get(46)); out.push_str(str.repeat(" ",c[26]-width)) }
            if color && (cur>=0 || c[24]>0 || pad) { sgr(mut out,codes,offsets,47) }
            if nl && c[4]==1 { if c[5]==1 { out.push_str("^J") } else { out.push_str("␊") } }
            if nl || (c[7]==1 && c[3]!=0) { out.push(10) }
            break
        }
        if cur>=0 { out.push_str(s.get(47)) }
        out.push(10); start=end
    }
}
