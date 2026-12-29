// XZ streams with a single LZMA2 filter. The range reader stores input
// cursor, chunk end, range and code, followed by adaptive probabilities.
use gzip
fn bit(d: Bytes,mut m: Vec[i64],idx: i64) -> i64 {
    var bound = m[2]>>1
    if idx!=0 { bound = (m[2]>>11)*m[idx] }
    var b = 0
    if m[3]<bound {
        m[2] = bound
        if idx!=0 { m[idx] += (2048-m[idx])>>5 }
    } else {
        if idx==0 { m[2] = bound } else { m[2] -= bound }
        m[3] -= bound; b = 1
        if idx!=0 { m[idx] -= m[idx]>>5 }
    }
    if m[2]<16777216 {
        if m[0]>=m[1] { m[4] = 1; return 0 }
        let at = m[0]; let c = d[at]
        m[2] = m[2]<<8; m[3] = (m[3]<<8)+c; m[0] += 1
    }
    b
}
fn tree(d: Bytes,mut m: Vec[i64],base: i64,n: i64,rev: bool) -> i64 {
    var v = 1; var r = 0
    for i in 0..n {
        let b = bit(d,m,base+v); v = v*2+b; r += b<<i
    }
    if rev { return r }
    v-(1<<n)
}
fn length(d: Bytes,mut m: Vec[i64],base: i64,ps: i64) -> i64 {
    if bit(d,m,base)==0 { return 2+tree(d,m,base+2+8*ps,3,false) }
    if bit(d,m,base+1)==0 { return 10+tree(d,m,base+130+8*ps,3,false) }
    18+tree(d,m,base+258,8,false)
}
fn distance(d: Bytes,mut m: Vec[i64],len: i64) -> i64 {
    var group = len-2; if group>3 { group = 3 }
    let slot = tree(d,m,450+64*group,6,false)
    if slot<4 { return slot+1 }
    let n = slot/2-1; var v = 2+slot%2
    if slot<14 { v = v<<n; return 1+v+tree(d,m,710+v-slot-1,n,true) }
    for i in 4..n { v = v*2+bit(d,m,0) }
    1+(v<<4)+tree(d,m,840,4,true)
}
// m[5] is the LZMA state; m[6..10] hold the four recent distances.
fn chunk(d: Bytes,mut m: Vec[i64],mut out: Bytes,start: i64,end: i64,prop: i64) -> bool {
    let lc = prop%9; let lp = (prop/9)%5; let pb = prop/45
    let first = m[0]
    if prop>=225 || lp+lc>4 || m[1]-first<5 || d[first]!=0 { return false }
    m[2] = 4294967295; m[3] = 0; m[0] += 1
    for j in 0..4 { let at = m[0]; let c = d[at]; m[3] = m[3]*256+c; m[0] += 1 }
    while out.len()<end && m[4]==0 {
        let state = m[5]; let pos = out.len()-start; let ps = pos% (1<<pb); let idx = 16*state+ps
        if bit(d,m,10+idx)==0 {
            var prev = 0; if pos>0 { prev = out[out.len()-1] }
            let base = 1900+768*(((pos%(1<<lp))<<lc)+(prev>>(8-lc)))
            var v = 1
            if state>=7 {
                if m[6]>pos { return false }
                let back = m[6]; let other = out[out.len()-back]
                for j in 0..8 {
                    let b = (other>>(7-j))&1; let got = bit(d,m,base+256*(1+b)+v)
                    v = 2*v+got; if b!=got { break }
                }
            }
            while v<256 { v = 2*v+bit(d,m,base+v) }
            out.push(v-256)
            if state<4 { m[5] = 0 } else if state<10 { m[5] = state-3 } else { m[5] = state-6 }
            continue
        }
        var len = 0
        if bit(d,m,202+state)==0 {
            len = length(d,m,860,ps)
            m[9] = m[8]; m[8] = m[7]; m[7] = m[6]; m[6] = distance(d,m,len)
            m[5] = 7; if state>=7 { m[5] = 10 }
        } else {
            if bit(d,m,214+state)==0 {
                if bit(d,m,250+idx)==0 { len = 1 }
            } else {
                var k = 7
                if bit(d,m,226+state)!=0 { k = 8+bit(d,m,238+state) }
                let dist = m[k]; while k>6 { m[k] = m[k-1]; k -= 1 }; m[6] = dist
            }
            if len==0 { len = length(d,m,1380,ps); m[5] = 8 } else { m[5] = 9 }
            if state>=7 { m[5] = 11 }
        }
        if len+out.len()>end || m[6]>pos { return false }
        let back = m[6]
        for j in 0..len { let c = out[out.len()-back]; out.push(c) }
    }
    m[4]==0 && m[3]==0 && m[0]==m[1]
}
fn lzma2(d: Bytes,mut i: i64,mut out: Bytes) -> bool {
    var start = out.len(); var prop = -1; var reset = true
    var m: Vec[i64] = Vec.zeroed(1900+768*16)
    while i<d.len() {
        let ctrl = d[i]; i += 1
        if ctrl==0 { return true }
        if i+2>d.len() { return false }
        let size = 1+d[i]*256+d[i+1]; i += 2
        if ctrl==1 || ctrl>=224 { start = out.len(); prop = -1 }
        if ctrl<=2 {
            if i+size>d.len() || out.len()+size>67108864 { return false }
            for j in 0..size { out.push(d[i+j]) }
            i += size; reset = true; continue
        }
        if ctrl<128 || i+2>d.len() { return false }
        let end = out.len()+size+65536*(ctrl&31); let packed = 1+256*d[i]+d[i+1]; i += 2
        if ctrl>=192 { if i>=d.len() { return false }; prop = d[i]; i += 1 }
        if prop<0 || end>67108864 || i+packed>d.len() || (reset && ctrl<160) { return false }
        if ctrl>=160 {
            m[5] = 0; for j in 6..10 { m[j] = 1 }
            for j in 10..m.len() { m[j] = 1024 }
        }
        m[0] = i; m[1] = i+packed; reset = false
        if !chunk(d,m,out,start,end,prop) { return false }
        i += packed
    }
    false
}
fn crc64(data: Bytes,start: i64,d: Bytes,i: i64) -> bool {
    var hi = 4294967295; var lo = hi
    for j in start..data.len() {
        lo = lo^data[j]
        for k in 0..8 {
            let b = lo&1; lo = (lo>>1)+((hi&1)<<31); hi = hi>>1
            if b!=0 { hi = hi^0xc96c5795; lo = lo^0xd7870f42 }
        }
    }
    (lo^4294967295)==d.read_u32_le(i) && (hi^4294967295)==d.read_u32_le(i+4)
}
fn skip_size(d: Bytes,mut i: i64,end: i64) -> bool {
    for j in 0..9 { if i>=end { return false }; i += 1; if d[i-1]<128 { return true } }
    false
}
pub fn decode(d: Bytes,mut out: Bytes) -> bool {
    var i = 0
    while i<d.len() {
        if i+12>d.len() || d[i]!=253 || d.slice_str(i+1,4)!="7zXZ" || d[i+5]!=0 || d[i+6]!=0 { return false }
        let checksum =  d[i+7]
        if gzip.crc32(d,i+6,i+8)!=d.read_u32_le(i+8) { return false }
        i += 12; var blocks = 0
        while i<d.len() && d[i]!=0 {
            let end = i+4*d[i]; let start = out.len()
            if end+4>d.len() || (d[i+1]&63)!=0 || gzip.crc32(d,i,end)!=d.read_u32_le(end) { return false }
            let flags = d[i+1]; i += 2
            if (flags&64)!=0 && !skip_size(d,i,end) { return false }
            if (flags&128)!=0 && !skip_size(d,i,end) { return false }
            if i+3>end || d[i]!=33 || d[i+1]!=1 || d[i+2]>40 { return false }
            i = end+4
            if !lzma2(d,i,out) { return false }
            while i%4!=0 { if i>=d.len() || d[i]!=0 { return false }; i += 1 }
            if checksum==1 {
                if i+4>d.len() || gzip.crc32(out,start,out.len())!=d.read_u32_le(i) { return false }; i += 4
            } else if checksum==4 {
                if i+8>d.len() || !crc64(out,start,d,i) { return false }; i += 8
            } else if checksum!=0 { return false }
            blocks += 1
        }
        let index = i; i += 1
        if !skip_size(d,i,d.len()) { return false }
        for j in 0..(2*blocks) { if !skip_size(d,i,d.len()) { return false } }
        i = ((i+3)/4)*4
        if i+16>d.len() || gzip.crc32(d,index,i)!=d.read_u32_le(i) { return false }
        if gzip.crc32(d,i+8,i+14)!=d.read_u32_le(i+4) || d.read_u32_le(i+8)!=(i-index)/4 || d[i+13]!=checksum || d[i+14]!=89 || d[i+15]!=90 { return false }
        i += 16
        while i+4<=d.len() && d.read_u32_le(i)==0 { i += 4 }
    }
    true
}
