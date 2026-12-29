// MSB-first bzip2 bitstream. A negative cursor denotes premature EOF.
fn bits(d: Bytes,mut p: i64,n: i64) -> i64 {
    if p<0 || p+n>d.len()*8 { p = -1; return 0 }
    var v = 0
    for i in 0..n { v = v*2+((d[p/8]>>(7-p%8))&1); p += 1 }
    v
}
fn front(mut list: Vec[i64],k: i64) -> i64 {
    let v = list[k]; var j = k
    while j>0 { list[j] = list[j-1]; j -= 1 }
    list[0] = v; v
}
// Each selector chooses a canonical Huffman alphabet for 50 symbols.
fn unpack(d: Bytes,mut p: i64,limit: i64,mut col: Bytes) -> bool {
    let mask = bits(d,p,16)
    var chars: Vec[i64] = Vec.new()
    for a in 0..16 {
        if (mask&(32768>>a))!=0 {
            for b in 0..16 { if bits(d,p,1)!=0 { chars.push(16*a+b) } }
        }
    }
    let n = chars.len(); let groups = bits(d,p,3); let count = bits(d,p,15)
    if n==0 || groups<2 || groups>6 || count<1 || count>18002 { return false }
    var order: Vec[i64] = Vec.new(); var selectors: Vec[i64] = Vec.new()
    for j in 0..groups { order.push(j) }
    for j in 0..count {
        var k = 0
        while bits(d,p,1)!=0 { k += 1; if k>=groups { return false } }
        selectors.push(front(order,k)*280)
    }
    var tab: Vec[i64] = Vec.zeroed(groups*280)
    var lens: Vec[i64] = Vec.zeroed(n+2)
    for g in 0..groups {
        let base = 280*g; var w = bits(d,p,5)
        for j in 0..(n+2) {
            while bits(d,p,1)!=0 {
                if w<1 || w>20 { return false }
                w += 1-2*bits(d,p,1)
            }
            if w<1 || w>20 { return false }
            lens[j] = w; tab[base+w] += 1
        }
        var idx = base+21
        for width in 1..21 {
            for j in 0..(n+2) { if lens[j]==width { tab[idx] = j; idx += 1 } }
        }
    }
    var weight = 1
    for j in 0..(count*50) {
        let base = selectors[j/50]; var idx = base+21; var code = 0; var s = -1
        for w in 1..21 {
            code = 2*code+bits(d,p,1)
            if code<tab[base+w] { s = tab[idx+code]; break }
            code -= tab[base+w]; idx += tab[base+w]
        }
        if p<0 || s<0 { return false }
        if s==n+1 { return true }
        if s<2 {
            let run = (s+1)*weight
            if run+col.len()>limit { return false }
            for k in 0..run { col.push(chars[0]) }
            weight *= 2
        } else {
            if col.len()>=limit { return false }
            col.push(front(chars,s-1)); weight = 1
        }
    }
    false
}
// Invert the Burrows-Wheeler transform by stable counting sort, then RLE1.
fn restore(col: Bytes,row: i64,mut out: Bytes) -> i64 {
    if row>=col.len() { return -1 }
    var pos: Vec[i64] = Vec.zeroed(257); var next: Vec[i64] = Vec.zeroed(col.len())
    for i in 0..col.len() { let c = col[i]; pos[c+1] += 1 }
    for i in 1..257 { let prior = pos[i-1]; pos[i] += prior }
    for i in 0..col.len() { let c = col[i]; let a = pos[c]; next[a] = i; pos[c] += 1 }
    var at = row; var prev = -1; var run = 0; var crc = 4294967295
    for i in 0..col.len() {
        at = next[at]; var c = col[at]; var reps = 1
        if run==4 { reps = c; c = prev; run = 0; prev = -1 }
        else if c==prev { run += 1 } else { prev = c; run = 1 }
        if out.len()+reps>67108864 { return -1 }
        for j in 0..reps {
            out.push(c); crc = crc^(c<<24)
            for b in 0..8 {
                let top = crc>>31; crc = (crc<<1)&4294967295
                if top!=0 { crc = crc^0x04c11db7 }
            }
        }
    }
    crc^4294967295
}
pub fn decode(d: Bytes,mut out: Bytes) -> bool {
    var p = 0
    while p<d.len()*8 {
        if bits(d,p,24)!=0x425a68 { return false }
        let level = bits(d,p,8)-48
        if level<1 || level>9 { return false }
        var combined = 0
        while true {
            let magic = bits(d,p,48); let crc = bits(d,p,32)
            if p<0 { return false }
            if magic==0x177245385090 {
                if crc!=combined { return false }
                p = ((p+7)/8)*8; break
            }
            if magic!=0x314159265359 || bits(d,p,1)!=0 { return false }
            let row = bits(d,p,24); var col = Bytes.new()
            if !unpack(d,p,level*100000,col) || restore(col,row,out)!=crc { return false }
            combined = (((combined<<1)&4294967295)|(combined>>31))^crc
        }
    }
    true
}
