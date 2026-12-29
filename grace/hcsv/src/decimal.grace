use std.str

pub fn abs(x: f64) -> f64 { if x < 0.0 { return 0.0-x }; x }
pub fn finite(x: f64) -> bool { x-x == 0.0 }
pub fn scale(x: f64,e: i64) -> f64 {
    var v = x
    var k = e
    while k > 0 { v = v*2.0; k -= 1 }
    while k < 0 { v = v*0.5; k += 1 }
    v
}
// Newton iteration on [1,4); use the low part of the last square to
// choose between adjacent binary64 values when the iterate straddles a tie.
pub fn sqrt(v: f64) -> f64 {
    if v <= 0.0 || !finite(v) { return v }
    var x = v
    var e = 0
    while x >= 4.0 { x = x*0.25; e += 1 }
    while x < 1.0 { x = x*4.0; e -= 1 }
    var y = 1.5
    for i in 0..8 { y = 0.5*(y+x/y) }
    let t = 134217729.0*y
    let hi = t-(t-y)
    let lo = y-hi
    let sq = y*y
    let err = (sq-x)+(((hi*hi-sq)+2.0*hi*lo)+lo*lo)
    let step = 1.0/4503599627370496.0
    if err > step*y { y = y-step } else if err < 0.0-step*y { y = y+step }
    scale(y,e)
}
// Expand the exact binary significand in little-endian decimal digits.
fn expansion(v: f64,mut digits: Vec[i64]) -> i64 {
    var x = v
    var e = 0
    while x >= 9007199254740992.0 { x = x*0.5; e += 1 }
    while x < 4503599627370496.0 { x = x*2.0; e -= 1 }
    var m = x as i64
    while e < 0 && m%2 == 0 { m = m/2; e += 1 }
    while m > 0 { digits.push(m%10); m = m/10 }
    var factor = 2
    var adj = 0
    if e < 0 { factor = 5; adj = e; e = 0-e }
    for j in 0..e {
        var carry = 0
        for i in 0..digits.len() {
            let a = digits[i]*factor+carry
            digits[i] = a%10; carry = a/10
        }
        if carry != 0 { digits.push(carry) }
    }
    digits.len()-1+adj
}
fn render(m: i64,power: i64) -> str {
    let s = str.from_i64(m)
    var n = str.len(s)
    let e = power+n-1
    while n > 1 && str.byte_at(s,n-1) == 48 { n -= 1 }
    if e < -4 || e >= 16 {
        var mant = str.slice(s,0,1)
        if n > 1 { mant = mant+"."+str.slice(s,1,n) }
        return mant+"e"+str.from_i64(e)
    }
    if e < 0 { return "0."+str.repeat("0",0-e-1)+str.slice(s,0,n) }
    if e+1 >= n { return str.slice(s,0,n)+str.repeat("0",e+1-n)+".0" }
    str.slice(s,0,e+1)+"."+str.slice(s,e+1,n)
}
pub fn shortest(v: f64) -> str {
    if v == 0.0 { return "0.0" }
    if v < 0.0 { return "-"+shortest(0.0-v) }
    if !finite(v) { return "inf" }
    var digits: Vec[i64] = Vec.with_capacity(64)
    let e = expansion(v,digits)
    var prefix = 0
    var k = digits.len()
    while k > 0 {
        k -= 1
        prefix = prefix*10+digits[k]
        let p = e+1-digits.len()+k
        var round = false
        if k > 0 {
            round = digits[k-1] > 5
            if digits[k-1] == 5 {
                round = prefix%2 != 0
                for j in 0..k-1 { if digits[j] != 0 { round = true; break } }
            }
        }
        var m = prefix
        if round { m += 1 }
        let exponent = "e"+str.from_i64(p)
        if str.parse_f64_or(str.from_i64(m)+exponent,0.0) == v { return render(m,p) }
        if digits.len()-k >= 17 { return render(m,p) }
    }
    render(prefix,e+1-digits.len())
}
