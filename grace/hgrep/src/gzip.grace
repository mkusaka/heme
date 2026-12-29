// RFC 1951/1952. State: bit position and sticky error (1 truncated, 2 corrupt).
fn take_bits(d: Bytes,mut bits: Vec[i64],n: i64) -> i64 {
    let at = bits[0]
    if at+n>d.len()*8 { bits[1] = 1; return 0 }
    bits[0] = at+n
    if n==0 { return 0 }
    let j = at/8
    var word = d[j]
    if n+at%8>8 { word += d[j+1]<<8 }
    if n+at%8>16 { word += d[j+2]<<16 }
    (word>>(at%8))&((1<<n)-1)
}
// Count codes by width then lay symbols out in canonical order.
fn tree(lens: Vec[i64],start: i64,end: i64) -> Vec[i64] {
    var table: Vec[i64] = Vec.zeroed(16+end-start)
    for j in start..end { let w = lens[j]; if w>0 { table[w] += 1 } }
    var pos: Vec[i64] = Vec.zeroed(16)
    pos[1] = 16
    for j in 2..16 { pos[j] = pos[j-1]+table[j-1] }
    for j in start..end {
        let w = lens[j]
        if w>0 { table[pos[w]] = j-start; pos[w] += 1 }
    }
    table
}
fn symbol(d: Bytes,mut bits: Vec[i64],table: Vec[i64]) -> i64 {
    var idx = 16; var code = 0
    for w in 1..16 {
        code = 2*code+take_bits(d,bits,1)
        if code<table[w] { return table[idx+code] }
        code -= table[w]; idx += table[w]
    }
    if bits[1]==0 { bits[1] = 2 }
    0
}
fn order(i: i64) -> i64 {
    match i { 0=>16, 1=>17, 2=>18, 3=>0, 4=>8, 5=>7, 6=>9, 7=>6, 8=>10, 9=>5, 10=>11, 11=>4, 12=>12, 13=>3, 14=>13, 15=>2, 16=>14, 17=>1, _=>15 }
}
fn block(d: Bytes,mut bits: Vec[i64],mut out: Bytes,base: i64,kind: i64) {
    var lengths: Vec[i64] = Vec.new()
    var split = 288
    if kind==1 {
        for j in 0..288 {
            if j<144 { lengths.push(8) } else if j<256 { lengths.push(9) } else if j<280 { lengths.push(7) } else { lengths.push(8) }
        }
        for j in 0..32 { lengths.push(5) }
    } else {
        split = 257+take_bits(d,bits,5)
        let total = split+1+take_bits(d,bits,5)
        let n = 4+take_bits(d,bits,4)
        var cl: Vec[i64] = Vec.zeroed(19)
        for j in 0..n { cl[order(j)] = take_bits(d,bits,3) }
        let code = tree(cl,0,19)
        while lengths.len()<total && bits[1]==0 {
            let s = symbol(d,bits,code)
            if s<16 { lengths.push(s); continue }
            var repeat = 0; var value = 0
            if s==16 {
                if lengths.len()==0 { bits[1] = 2; return }
                value = lengths[lengths.len()-1]; repeat = 3+take_bits(d,bits,2)
            } else if s==17 { repeat = 3+take_bits(d,bits,3) }
            else { repeat = 11+take_bits(d,bits,7) }
            for j in 0..repeat { lengths.push(value) }
        }
        if bits[1]!=0 { return }
        if lengths.len()!=total || lengths[256]==0 { bits[1] = 2; return }
    }
    let lit = tree(lengths,0,split)
    let dist = tree(lengths,split,lengths.len())
    while bits[1]==0 {
        let s = symbol(d,bits,lit)
        if bits[1]!=0 || s==256 { return }
        if out.len()>=67108864 || s>285 { bits[1] = 2; return }
        if s<256 { out.push(s); continue }
        var length = s-254
        if s==285 { length = 258 }
        else if s>=265 {
            let e = (s-257)/4-1
            length = 3+((4+(s-257)%4)<<e)+take_bits(d,bits,e)
        }
        let x = symbol(d,bits,dist)
        var distance = x+1
        if x>=4 {
            let e = x/2-1
            distance = 1+((2+x%2)<<e)+take_bits(d,bits,e)
        }
        if bits[1]!=0 { return }
        if x>=30 || distance>out.len()-base { bits[1] = 2; return }
        for j in 0..length { let c = out[out.len()-distance]; out.push(c) }
    }
}
pub fn crc32(d: Bytes,start: i64,end: i64) -> i64 {
    var crc = 4294967295
    for i in start..end {
        crc = crc^d[i]
        for j in 0..8 { if (crc&1)!=0 { crc = (crc>>1)^3988292384 } else { crc = crc>>1 } }
    }
    crc^4294967295
}
pub fn decompress(d: Bytes,mut out: Bytes) -> str {
    var i = 0
    var bits: Vec[i64] = Vec.zeroed(2)
    let trunc = "truncated compressed file"
    let bad = "invalid compressed data"
    let checksum = "compressed file checksum mismatch"
    while i<d.len() {
        let head = i
        if i+1>=d.len() || d[i]!=31 || d[i+1]!=139 { return "not a valid compressed file" }
        if i+2<d.len() && d[i+2]!=8 { return bad }
        if i+10>d.len() { return trunc }
        let flags = d[i+3]; i += 10
        if (flags&224)!=0 { return bad }
        if (flags&4)!=0 {
            if i+2>d.len() { return trunc }
            i += 2+d[i]+256*d[i+1]
        }
        for j in 3..5 {
            if (flags&(1<<j))!=0 {
                if i>=d.len() { return trunc }
                i = d.find_byte(0,i)+1; if i==0 { return trunc }
            }
        }
        if (flags&2)!=0 {
            if i+2>d.len() { return trunc }
            if (crc32(d,head,i)&65535)!=d[i]+256*d[i+1] { return checksum }
            i += 2
        }
        let base = out.len(); bits[0] = i*8
        var last = 0
        while last==0 {
            last = take_bits(d,bits,1)
            let kind = take_bits(d,bits,2)
            if bits[1]!=0 { return trunc }
            if kind==3 { return bad }
            if kind==0 {
                bits[0] = ((bits[0]+7)/8)*8
                let len = take_bits(d,bits,16); let inv = take_bits(d,bits,16)
                if bits[1]!=0 { return trunc }
                if len+inv!=65535 { return bad }
                for j in 0..len {
                    let c = take_bits(d,bits,8)
                    if bits[1]!=0 { return trunc }
                    out.push(c)
                }
            } else { block(d,bits,out,base,kind) }
            if bits[1]==1 { return trunc }
            if bits[1]!=0 { return bad }
        }
        i = (bits[0]+7)/8
        if i+8>d.len() { return trunc }
        if d.read_u32_le(i)!=crc32(out,base,out.len()) || d.read_u32_le(i+4)!=out.len()-base { return checksum }
        i += 8
        while i<d.len() && d[i]==0 { i += 1 }
    }
    ""
}
