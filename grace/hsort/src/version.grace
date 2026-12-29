use key
use compare

// First eight bytes of GNU filevercmp's prefix pass. Ties (including
// saturated digit lengths) must always go to the full comparator.
pub fn rdx_ver_code(c: i64) -> i64 {
    if key.digit(c) { return 0 }
    if c==126 { return 5 }
    if key.alpha(c) { return c }
    if c<127 { return 128+c }
    255
}
pub fn rdx_version_0(d: Bytes, a: i64, end: i64) -> i64 {
    if a==end { return 0 }
    let e = compare.cmp_file_prefixlen(d,a,end)
    var word = 0
    var pos = 0
    var i = a
    if d[i]==46 {
        if end==a+1 { return 1 << 56 }
        if end==a+2 && d[i+1]==46 { return 2 << 56 }
        word = 3
        pos = 1
        i += 1
    }
    while i<e && pos<8 {
        let code = rdx_ver_code(d[i])
        if code!=0 {
            word = (word << 8) | code
            pos += 1
            if code==255 && pos<8 { word = (word << 8) | d[i]; pos += 1 }
            i += 1
        } else {
            while i<e && d[i]==48 { i += 1 }
            let start = i
            while i<e && key.digit(d[i]) { i += 1 }
            let len = i-start
            pos += 1
            if len>=58 { word = (word << 8) | 64; break }
            word = (word << 8) | (6+len)
            var j = start
            while j<i && pos<8 {
                var pair = d[j]-48
                j += 1
                if j<i { pair = pair*10+d[j]-48; j += 1 }
                word = (word << 8) | pair
                pos += 1
            }
        }
    }
    while pos<8 { word = (word << 8) | 6; pos += 1 }
    word
}
