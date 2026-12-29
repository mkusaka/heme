use std.str

// Expand the binary significand exactly in base 10^9. A negative exponent
// contributes a factor of five per bit and a corresponding decimal shift.
pub fn expand(bits: i64, mut scale: i64) -> str {
    if bits == 0 { return "0" }
    var power = (bits >> 52) - 1075
    var mant = bits & 4503599627370495
    if power == -1075 { power += 1 } else { mant += 4503599627370496 }
    while power < 0 && (mant & 1) == 0 { mant = mant >> 1; power += 1 }
    var factor = 2
    if power < 0 { factor = 5; power = 0-power; scale = power }
    var v: Vec[i64] = Vec.with_capacity(90)
    while mant > 0 { v.push(mant%1000000000); mant = mant/1000000000 }
    while power > 0 {
        var m = 1
        while power > 0 && m < 200000000 { m = m*factor; power -= 1 }
        var carry = 0
        for i in 0..v.len() {
            let x = v[i]*m+carry
            v[i] = x%1000000000
            carry = x/1000000000
        }
        if carry > 0 { v.push(carry) }
    }
    var j = v.len()-1
    var s = StringBuilder.new()
    s.push_i64(v[j])
    while j > 0 {
        j -= 1
        let part = str.from_i64(v[j])
        s.push_str(str.repeat("0",9-str.len(part)))
        s.push_str(part)
    }
    s.finish()
}
fn render(num: i64, shift: i64) -> str {
    var m = num
    var e = shift
    while m%10 == 0 { m = m/10; e += 1 }
    let digits = str.from_i64(m)
    let n = str.len(digits)
    let k = n+e
    if k > 16 || k <= -4 {
        var s = StringBuilder.new()
        s.push_byte(str.byte_at(digits,0))
        if n > 1 { s.push_str("."+str.slice(digits,1,n)) }
        s.push_byte(101); s.push_i64(k-1)
        return s.finish()
    }
    if k <= 0 { return "0."+str.repeat("0",0-k)+digits }
    if k >= n { return digits+str.repeat("0",k-n)+".0" }
    str.slice(digits,0,k)+"."+str.slice(digits,k,n)
}
pub fn shortest(raw: str) -> str {
    let word = str.parse_f64_bits(raw)
    let bits = word & 9223372036854775807
    var sign = ""
    if word < 0 { sign = "-" }
    if bits == 0 { return sign+"0.0" }
    if bits >= 9218868437227405312 { return sign+"inf" }
    var scale = 0
    let d = expand(bits,mut scale)
    let n = str.len(d)
    var m = 0
    for i in 0..17 {
        m = m*10+str.byte_at(d,i)-48
        let shift = n-scale-i-1
        if i+1 == n { return sign+render(m,shift) }
        let next = str.byte_at(d,i+1)
        var up = 0
        if next > 53 || (next == 53 && (i+2 < n || m%2 == 1)) { up = 1 }
        let suffix = "e"+str.from_i64(shift)
        if str.parse_f64_bits(str.from_i64(m+up)+suffix) == bits { return sign+render(m+up,shift) }
        // The interval is asymmetric at powers of two.
        if (bits & 4503599627370495) == 0 && str.parse_f64_bits(str.from_i64(m+1-up)+suffix) == bits { return sign+render(m+1-up,shift) }
    }
    sign+render(m,n-scale-17)
}
