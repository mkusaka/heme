use key
pub fn cmp_bytes_fast(d: Bytes, a: i64, e: i64, b: i64, h: i64) -> i64 {
    var n = e-a
    if h-b<n { n = h-b }
    var i = 0
    while i+8<=n && d.read_u64_le(a+i)==d.read_u64_le(b+i) { i += 8 }
    while i<n {
        let diff = d[a+i]-d[b+i]
        if diff!=0 { return diff }
        i += 1
    }
    (e-a)-(h-b)
}
fn cmp_ver_order(d: Bytes, i: i64, e: i64) -> i64 {
    if i>=e { return -1 }
    let c = d[i]
    if c==126 { return -2 }
    if key.digit(c) { return 0 }
    if key.alpha(c) { return c }
    c+256
}
fn cmp_verrevcmp(d: Bytes, a: i64, e: i64, b: i64, h: i64) -> i64 {
    var i = a
    var j = b
    while i<e || j<h {
        while (i<e && !key.digit(d[i])) || (j<h && !key.digit(d[j])) {
            let delta = cmp_ver_order(d,i,e)-cmp_ver_order(d,j,h)
            if delta!=0 { return delta }
            i += 1
            j += 1
        }
        while i<e && d[i]==48 { i += 1 }
        while j<h && d[j]==48 { j += 1 }
        var first = 0
        while i<e && j<h && key.digit(d[i]) && key.digit(d[j]) {
            if first==0 { first = d[i]-d[j] }
            i += 1
            j += 1
        }
        if i<e && key.digit(d[i]) { return 1 }
        if j<h && key.digit(d[j]) { return -1 }
        if first!=0 { return first }
    }
    0
}
pub fn cmp_file_prefixlen(d: Bytes, a: i64, e: i64) -> i64 {
    var p = a
    var i = a
    while i<e {
        i += 1
        p = i
        while i+1<e && d[i]==46 && (key.alpha(d[i+1]) || d[i+1]==126) {
            i += 2
            while i<e && (key.alpha(d[i]) || key.digit(d[i]) || d[i]==126) { i += 1 }
        }
    }
    p
}
fn category(d: Bytes, a: i64, e: i64) -> i64 {
    if a==e { return 0 }
    if d[a]!=46 { return 4 }
    if a+1==e { return 1 }
    if a+2==e && d[a+1]==46 { return 2 }
    3
}
pub fn cmp_version(d: Bytes, a: i64, e: i64, b: i64, h: i64) -> i64 {
    let cat = category(d,a,e)-category(d,b,h)
    if cat!=0 { return cat }
    let ap = cmp_file_prefixlen(d,a,e)
    let bp = cmp_file_prefixlen(d,b,h)
    let r = cmp_verrevcmp(d,a,ap,b,bp)
    if r!=0 || (ap==e && bp==h) { return r }
    cmp_verrevcmp(d,a,e,b,h)
}
// A row id is the index of its original byte span, followed by each
// prepared key span. No offset tie-break is needed in a stable scatter.
pub fn cmp_slices_full(d: Bytes, s: Vec[i64], o: Vec[i64], a: i64, b: i64) -> i64 {
    var k = 14
    var t = 2
    while k<o.len() {
        let f = o[k]
        var r = 0
        if (f & 384)==256 { r = cmp_version(d,s[a+t],s[a+t+1],s[b+t],s[b+t+1]) }
        else { r = cmp_bytes_fast(d,s[a+t],s[a+t+1],s[b+t],s[b+t+1]) }
        if r!=0 { if (f & 512)!=0 { return 0-r }; return r }
        t += 2
        k += 5
    }
    if o[4]!=0 || o[5]!=0 { return 0 }
    let last = cmp_bytes_fast(d,s[a],s[a+1],s[b],s[b+1])
    if (o[0] & 512)!=0 { return 0-last }
    last
}
