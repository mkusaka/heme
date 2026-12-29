// LZ4 frame blocks: literal bytes followed by overlapping dictionary copies.
fn extended(d: Bytes,mut i: i64,end: i64,n: i64) -> i64 {
    if n<15 { return n }
    var size = n
    while i<end {
        let b = d[i]; i += 1; size += b
        if b<255 { return size }
    }
    -1
}
fn block(d: Bytes,mut i: i64,end: i64,base: i64,mut out: Bytes) -> bool {
    while i<end {
        let token = d[i]; i += 1
        let n = extended(d,i,end,token>>4)
        if n<0 || n+i>end || out.len()+n>67108864 { return false }
        for j in 0..n { out.push(d[i+j]) }; i += n
        if i==end { return true }
        if i+2>end { return false }
        let back = d[i]+256*d[i+1]; i += 2
        let size = extended(d,i,end,token&15)+4
        if back==0 || back>out.len()-base || size<4 || size+out.len()>67108864 { return false }
        for j in 0..size { let c = out[out.len()-back]; out.push(c) }
    }
    true
}
pub fn frame(d: Bytes,mut out: Bytes) -> bool {
    var i = 0
    while i<d.len() {
        if i+7>d.len() || d.read_u32_le(i)!=0x184d2204 { return false }
        let flags = d[i+4]; let start = out.len(); i += 6
        if (flags&195)!=64 { return false }
        var expected = -1
        if (flags&8)!=0 {
            if i+8>d.len() || d.read_u32_le(i+4)!=0 { return false }
            expected = d.read_u32_le(i); i += 8
        }
        i += 1
        while true {
            if i+4>d.len() { return false }
            let word = d.read_u32_le(i); i += 4
            if word==0 { break }
            let n = word&2147483647
            if i+n>d.len() || n>4194304 { return false }
            var base = start; if (flags&32)!=0 { base = out.len() }
            let end = i+n
            if word>2147483647 {
                if out.len()+n>67108864 { return false }
                for j in i..end { out.push(d[j]) }; i = end
            } else if !block(d,i,end,base,out) { return false }
            if (flags&16)!=0 { i += 4 }
        }
        if expected>=0 && expected!=out.len()-start { return false }
        if (flags&4)!=0 { i += 4 }
        if i>d.len() { return false }
    }
    true
}
// UNIX compress: code widths change at byte-aligned groups of eight codes.
pub fn unix(d: Bytes,mut out: Bytes) -> bool {
    if d.len()<3 || d[0]!=31 || d[1]!=157 { return false }
    let maxbits = d[2]&31; let clear = (d[2]&128)!=0
    if maxbits<9 || maxbits>16 { return false }
    let cap = 1<<maxbits
    var prefix: Vec[i64] = Vec.zeroed(cap); var suffix: Vec[i64] = Vec.zeroed(cap)
    var stack: Vec[i64] = Vec.zeroed(cap)
    var first = 256; if clear { first = 257 }
    var next = first; var width = 9; var group = 24; var pos = group; var prev = -1; var head = 0
    while pos+width<=d.len()*8 {
        if next==(1<<width) && width<maxbits {
            pos = group+((pos-group+8*width-1)/(8*width))*8*width
            group = pos; width += 1
            if pos+width>d.len()*8 { break }
        }
        var code = 0
        for b in 0..width { code += ((d[pos/8]>>(pos%8))&1)<<b; pos += 1 }
        if clear && code==256 {
            pos = group+((pos-group+8*width-1)/(8*width))*8*width
            group = pos; width = 9; next = first; prev = -1; continue
        }
        if code>next || (prev<0 && code>=256) { return false }
        var k = code; var size = 0
        if k==next { stack[0] = head; size = 1; k = prev }
        while k>=256 {
            if k>=next || size>=cap { return false }
            stack[size] = suffix[k]; size += 1; k = prefix[k]
        }
        if out.len()+size+1>67108864 { return false }
        head = k; out.push(head)
        while size>0 { size -= 1; out.push(stack[size]) }
        if prev>=0 && next<cap { prefix[next] = prev; suffix[next] = head; next += 1 }
        prev = code
    }
    true
}
