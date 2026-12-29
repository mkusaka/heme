use std.bits

// Extended precision, as in Blood's gen_ratio path. Positive big integers
// are little-endian base 2^30; products and carries fit checked i64.
fn mul_add(mut a: Vec[i64], m: i64, d: i64) {
    var carry = d
    for i in 0..a.len() {
        let x = a[i]*m+carry
        a[i] = x & 1073741823
        carry = x >> 30
    }
    if carry!=0 { a.push(carry) }
}
fn width(a: Vec[i64]) -> i64 { (a.len()-1)*30+64-bits.clz(a[a.len()-1]) }
fn shift(mut a: Vec[i64], n: i64) {
    let k = n/30
    let size = a.len()
    for i in 0..k { a.push(0) }
    if k>0 {
        var j = size
        while j>0 { j -= 1; a[j+k] = a[j] }
        for i in 0..k { a[i] = 0 }
    }
    mul_add(a,1 << (n%30),0)
}
fn compare(a: Vec[i64], b: Vec[i64]) -> i64 {
    var i = a.len()
    while i>0 {
        i -= 1
        if i>=b.len() { if a[i]!=0 { return 1 } }
        else if a[i]!=b[i] { return a[i]-b[i] }
    }
    if a.len()<b.len() { return -1 }
    0
}
fn subtract(mut a: Vec[i64], b: Vec[i64]) {
    var carry = 0
    for i in 0..a.len() {
        var x = a[i]+carry
        if i<b.len() { x -= b[i] }
        a[i] = x & 1073741823
        carry = x >> 30
    }
}
fn gen_key(mut dst: Bytes, neg: bool, field: i64, sig: i64) {
    if sig==0 { dst.push(4); return }
    var mask = 0
    if neg { dst.push(3); mask = -1 } else { dst.push(5) }
    dst.push((field >> 8) ^ mask)
    dst.push(field ^ mask)
    dst.push_u64_be(sig ^ mask)
}
fn gen_ratio(mut dst: Bytes, neg: bool, mut a: Vec[i64], mut b: Vec[i64], exp: i64, sticky: bool, hex: bool) {
    var k = width(a)-width(b)
    if k<0 { shift(a,0-k) } else { shift(b,k) }
    if compare(a,b)<0 { mul_add(a,2,0); k -= 1 }
    var power = k+exp
    if power>16383 { gen_key(dst,neg,32767,1 << 63); return }
    if power < -16446 { dst.push(4); return }
    var count = 64
    if power < -16382 { count = power+16446 }
    var sig = 0
    for j in 0..count {
        sig = sig << 1
        if compare(a,b)>=0 { subtract(a,b); sig = sig | 1 }
        mul_add(a,2,0)
    }
    var rem = compare(a,b)
    // gen_hex replaces the old guard bit on shifting into subnormals.
    // A residual consisting solely of that bit is still a halfway tie.
    if hex && count<64 && rem>0 && !sticky {
        subtract(a,b)
        shift(a,64-count)
        if compare(a,b)==0 { rem = 0 }
    }
    if rem>0 || (rem==0 && (sticky || (sig & 1)!=0)) {
        if sig == -1 { sig = 1 << 63; power += 1 }
        else if sig==9223372036854775807 { sig = 1 << 63 }
        else { sig += 1 }
    }
    var field = power+16383
    if field<1 { field = 0; if sig<0 { field = 1 } }
    gen_key(dst,neg,field,sig)
}
fn gen_exponent(d: Bytes, start: i64, end: i64, c: i64) -> i64 {
    if start>=end || (d[start] | 32)!=c { return 0 }
    var i = start+1
    var sign = 1
    if i<end && d[i]==45 { sign = -1; i += 1 } else if i<end && d[i]==43 { i += 1 }
    var n = 0
    while i<end && d[i]>=48 && d[i]<=57 && n<100000000000 { n = n*10+d[i]-48; i += 1 }
    n*sign
}
pub fn cmp_general_key(mut d: Bytes, lo: i64, end: i64) {
    var i = lo
    while i<end && (d[i]==32 || (d[i]>=9 && d[i]<=13)) { i += 1 }
    let neg = i<end && d[i]==45
    if neg || (i<end && d[i]==43) { i += 1 }
    if i+2<end {
        let head = ((d[i] | 32)<<16) | ((d[i+1] | 32)<<8) | (d[i+2] | 32)
        if head==0x696e66 { gen_key(d,neg,32767,1 << 63); return }
        if head==0x6e616e { if neg { d.push(1) } else { d.push(2) }; return }
    }
    let hex = i+1<end && d[i]==48 && (d[i+1] | 32)==120
    var base = 10
    var letter = 101
    if hex { i += 2; base = 16; letter = 112 }
    var a: Vec[i64] = Vec.new()
    var b: Vec[i64] = Vec.new()
    b.push(1)
    var dot = false
    var frac = 0
    var seen = false
    var significant = 0
    var sticky = false
    var skipped = 0
    while i<end {
        let c = d[i]
        if c==46 && !dot { dot = true; i += 1; continue }
        var x = c-48
        if x<0 || x>9 {
            if !hex || (c | 32)<97 || (c | 32)>102 { break }
            x = (c | 32)-87
        }
        seen = true
        if dot { frac += 1 }
        if x!=0 || significant>0 {
            significant += 1
            if significant>16600 || (hex && significant>18) { skipped += 1; sticky = sticky || x!=0 }
            else { mul_add(a,base,x) }
        }
        i += 1
    }
    if !seen && !hex { d.push(0); return }
    if significant==0 { d.push(4); return }
    let e = gen_exponent(d,i,end,letter)
    if hex { gen_ratio(d,neg,a,b,e+4*(skipped-frac),sticky,true); return }
    let order = e-frac+significant-1
    if order>4932 { gen_key(d,neg,32767,1 << 63); return }
    if order < -4951 { d.push(4); return }
    let scale = e-frac+skipped
    var p = scale
    if p<0 { p = 0-p }
    while p>0 {
        var factor = 5
        if p>=12 { factor = 244140625; p -= 11 }
        if scale<0 { mul_add(b,factor,0) } else { mul_add(a,factor,0) }
        p -= 1
    }
    gen_ratio(d,neg,a,b,scale,sticky,false)
}
