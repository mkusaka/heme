use std.str
use decimal

fn digit(x: i64) -> bool { x >= 48 && x <= 57 }
fn sign(x: i64) -> bool { x == 45 || x == 43 }
pub fn numeric(b: Bytes,a: i64,z: i64) -> bool {
    var i = a
    if i < z && sign(b[i]) { i += 1 }
    let start = i
    while i < z && digit(b[i]) { i += 1 }
    var n = i-start
    if i < z && b[i] == 46 {
        i += 1
        while i < z && digit(b[i]) { i += 1; n += 1 }
    }
    if n == 0 { return false }
    if i < z && (b[i] == 101 || b[i] == 69) {
        i += 1
        if i < z && sign(b[i]) { i += 1 }
        if i == z { return false }
        while i < z && digit(b[i]) { i += 1 }
    }
    i == z && decimal.finite(str.parse_f64_or(b.slice_str(a,z-a),0.0))
}
pub fn integer(s: str) -> bool {
    var i = 0
    let n = str.len(s)
    if n == 0 { return false }
    if sign(str.byte_at(s,0)) { i += 1 }
    if i == n { return false }
    while i < n && str.byte_at(s,i) == 48 { i += 1 }
    let k = n-i
    if k > 19 { return false }
    for j in i..n { if !digit(str.byte_at(s,j)) { return false } }
    if k < 19 { return true }
    var bound = "9223372036854775807"
    if str.starts_with(s,"-") { bound = "9223372036854775808" }
    str.cmp(str.slice(s,i,n),bound) <= 0
}
pub fn cmp_num(s: str,t: str) -> i64 {
    let a = str.parse_f64_or(s,0.0)
    let b = str.parse_f64_or(t,0.0)
    if a < b { return -1 }
    if a > b { return 1 }
    if decimal.abs(a) < 9007199254740992.0 { return 0 }
    let ia = integer(s)
    let ib = integer(t)
    if !ia && !ib { return 0 }
    if a >= 9223372036854775808.0 && ia != ib { if ia { return -1 }; return 1 }
    var x = 0
    var y = 0
    if ia { x = str.parse_i64_or(s,0) } else { x = a as i64 }
    if ib { y = str.parse_i64_or(t,0) } else { y = b as i64 }
    if x < y { return -1 }
    if x > y { return 1 }
    0
}
pub fn field_matches_op(b: Bytes,a: i64,z: i64,op: str,w: Bytes,num: bool) -> bool {
    let n = w.len()
    if op == "==" || op == "!=" {
        let eq = z-a == n && b.slice_eq(a,n,w,0)
        return eq == (op == "==")
    }
    if op == "contains" {
        if n == 0 { return true }
        var i = a
        while i+n <= z {
            if b[i] == w[0] && b.slice_eq(i,n,w,0) { return true }
            i += 1
        }
        return false
    }
    var order = 0
    if num {
        if !numeric(b,a,z) { return false }
        order = cmp_num(b.slice_str(a,z-a),w.to_str())
    } else {
        var i = 0
        while i < n && i < z-a && b[a+i] == w[i] { i += 1 }
        if i == n || i == z-a { order = z-a-n } else { order = b[a+i]-w[i] }
    }
    (op == ">" && order > 0) || (op == "<" && order < 0) || (op == ">=" && order >= 0) || (op == "<=" && order <= 0)
}
// Moments slots: n, sum, compensation, min, max, anchor, mean offset,
// second moment and its power-of-two scale (the scale applies before squaring).
pub fn add_f64(mut m: Vec[f64],x: f64) {
    let old: f64 = m[0]
    let n = old+1.0
    m[0] = n
    if old == 0.0 { m[1] = x; m[3] = x; m[4] = x; m[5] = x; return }
    let low: f64 = m[3]
    let high: f64 = m[4]
    if x < low { m[3] = x }
    if x > high { m[4] = x }
    let sum: f64 = m[1]
    let t = sum+x
    let comp: f64 = m[2]
    if !decimal.finite(t) { m[2] = 0.0 } else if decimal.abs(sum) >= decimal.abs(x) { m[2] = comp+((sum-t)+x) } else { m[2] = comp+((x-t)+sum) }
    m[1] = t
    let anchor: f64 = m[5]
    let off: f64 = m[6]
    let dx = x-anchor
    var delta = dx-off
    if delta == 0.0 { return }
    var scale = 0
    if !decimal.finite(delta) {
        let ha = anchor*0.5+off*0.5
        delta = x*0.5-ha
        m[5] = 0.0; m[6] = (ha+delta/n)*2.0; scale = 1
    } else { m[6] = off+delta/n }
    let prev: f64 = m[7]
    let sf: f64 = m[8]
    let s = sf as i64
    if scale == 0 && s == 0 && decimal.abs(delta) >= 1.0e-135 && decimal.abs(delta) <= 1.0e135 {
        let updated: f64 = m[6]
        m[7] = prev+delta*(dx-updated); return
    }
    while decimal.abs(delta) >= 2.0 { delta = delta*0.5; scale += 1 }
    while decimal.abs(delta) < 1.0 { delta = delta*2.0; scale -= 1 }
    let term = delta*delta*(old/n)
    if prev == 0.0 || scale > s {
        m[7] = decimal.scale(prev,2*(s-scale))+term
        m[8] = scale as f64
    } else { m[7] = prev+decimal.scale(term,2*(scale-s)) }
}
pub fn render(m: Vec[f64]) -> str {
    let header = "count,sum,min,max,mean,stddev\n"
    let n: f64 = m[0]
    if n == 0.0 { return header+"0,0,,,,\n" }
    let sum: f64 = m[1]
    let comp: f64 = m[2]
    let low: f64 = m[3]
    let high: f64 = m[4]
    var mean = sum/n+comp/n
    if !decimal.finite(mean) { let base: f64 = m[5]; let off: f64 = m[6]; mean = base+off }
    var total = sum+comp
    if !decimal.finite(total) { total = mean*n }
    let m2: f64 = m[7]
    let scale: f64 = m[8]
    let dev = decimal.scale(decimal.sqrt(m2/n),scale as i64)
    header+str.from_i64(n as i64)+","+decimal.shortest(total)+","+decimal.shortest(low)+","+decimal.shortest(high)+","+decimal.shortest(mean)+","+decimal.shortest(dev)+"\n"
}
