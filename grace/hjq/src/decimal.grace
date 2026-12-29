use std.str

// Expand the binary significand exactly in base 10^9. A negative exponent
// contributes a factor of five per bit and a corresponding decimal shift.
fn digits(s:str,mut d:Bytes)->i64 {
 var pos=0; var dot=false; var i=0; let n=str.len(s)
 while i<n {
  let c=str.byte_at(s,i); i+=1
  if c==45 { continue }
  if c==46 { dot=true; continue }
  if c==69 || c==101 { let e=str.parse_i64_or(str.slice(s,i,n),0); if e<1000000000 && e> -1000000000 { pos+=e }; break }
  if !dot { pos+=1 }
  if c==48 && d.len()==0 { pos-=1 } else { d.push(c) }
 }; pos
}
// Break ties between distinct written decimals that round to the same double.
pub fn compare(x:str,y:str)->i64 {
 if str.eq(x,y) { return 0 }
 var l=Bytes.new(); var r=Bytes.new(); let lp=digits(x,mut l); let rp=digits(y,mut r)
 var ls=1; var rs=1
 if str.byte_at(x,0)==45 { ls= -1 }; if str.byte_at(y,0)==45 { rs= -1 }
 if l.len()==0 { ls=0 }; if r.len()==0 { rs=0 }
 if ls!=rs { return ls-rs }; if ls==0 { return 0 }; if lp!=rp { return ls*(lp-rp) }
 var i=0
 while i<l.len() || i<r.len() {
  var a=48; var b=48; if i<l.len() { a=l[i] }; if i<r.len() { b=r[i] }; if a!=b { return ls*(a-b) }; i+=1
 }; 0
}
fn expand(bits: i64, mut scale: i64, mut s:StringBuilder) {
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
    s.push_i64(v[j])
    while j > 0 {
        j -= 1
        let part = str.from_i64(v[j])
        let pad=str.repeat("0",9-str.len(part)); s.push_str(pad)
        s.push_str(part)
    }
}
fn render(num: i64, shift: i64,mut s:StringBuilder) {
    var m = num
    var e = shift
    while m%10 == 0 { m = m/10; e += 1 }
    let digits = str.from_i64(m)
    let n = str.len(digits)
    let k = n+e
    // jq's dtoa layout allows fifteen padding zeros after the significand.
    if k > n+15 || k <= -4 {
        s.push_byte(str.byte_at(digits,0))
        if n > 1 { let suffix=str.slice(digits,1,n); s.push_byte(46); s.push_str(suffix) }
        s.push_byte(101); if k>0 { s.push_byte(43) } else if k> -9 { s.push_str("-0"); s.push_i64(1-k); return }; s.push_i64(k-1)
        return
    }
    if k <= 0 { let pad=str.repeat("0",0-k); s.push_str("0."); s.push_str(pad); s.push_str(digits); return }
    if k >= n { let pad=str.repeat("0",k-n); s.push_str(digits); s.push_str(pad); s.push_str(".0"); return }
    let left=str.slice(digits,0,k); let right=str.slice(digits,k,n)
    s.push_str(left); s.push_byte(46); s.push_str(right)
}
pub fn shortest(raw: str) -> str {
    var s=StringBuilder.new(); shortest_bits(str.parse_f64_bits(raw),mut s); s.finish()
}
// The runtime formatter caps precision at 15; recover the significand exactly
// by scaling with powers of two before requesting the shortest decimal.
pub fn from_real(x:f64)->str { var s=StringBuilder.new(); append_real(x,mut s); s.finish() }
// Let the caller own both builders. Grace doesn't infer a drop for a str
// returned by a nontrivial function with multiple exits.
pub fn append_real(x:f64,mut s:StringBuilder) {
    if x!=x { s.push_str("null"); return }
    var sign=0
    var y=x
    if y<0.0 { sign=1<<63; y=0.0-y }
    if y==0.0 { s.push_byte(48); return }
    if y<9007199254740992.0 && ((y as i64) as f64)==y { s.push_i64(x as i64); return }
    var e=1023
    while y>=2.0 && e<2047 { y=y*0.5; e+=1 }
    if e>=2047 { shortest_bits(sign|9218868437227405311,mut s); return }
    while y<1.0 && e>1 { y=y*2.0; e-=1 }
    let m=(y*4503599627370496.0) as i64
    shortest_bits(sign|(((e-1)<<52)+m),mut s)
}
fn shortest_bits(word:i64,mut s:StringBuilder) {
    let bits = word & 9223372036854775807
    if word < 0 { s.push_byte(45) }
    if bits == 0 { s.push_str("0.0"); return }
    if bits >= 9218868437227405312 { s.push_str("inf"); return }
    var scale = 0
    var digits=StringBuilder.new(); expand(bits,mut scale,mut digits)
    let d=digits.finish()
    let n = str.len(d)
    var m = 0
    for i in 0..17 {
        m = m*10+str.byte_at(d,i)-48
        let shift = n-scale-i-1
        if i+1 == n { render(m,shift,mut s); return }
        let next = str.byte_at(d,i+1)
        var up = 0
        if next > 53 || (next == 53 && (i+2 < n || m%2 == 1)) { up = 1 }
        let suffix = "e"+str.from_i64(shift)
        let candidate=str.from_i64(m+up)+suffix
        if str.parse_f64_bits(candidate) == bits { render(m+up,shift,mut s); return }
        // The interval is asymmetric at powers of two.
        if (bits & 4503599627370495) == 0 {
            let alternate=str.from_i64(m+1-up)+suffix
            if str.parse_f64_bits(alternate) == bits { render(m+1-up,shift,mut s); return }
        }
    }
    render(m,n-scale-17,mut s)
}
