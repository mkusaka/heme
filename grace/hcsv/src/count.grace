// Plain LF shortcut after the first row. A line no longer than both
// limits cannot overflow either the field count or the raw field cap.
pub fn plain_lf(b: Bytes,start: i64,o: Vec[i64]) -> i64 {
    if b.find_byte(o[1],start) >= 0 || b.find_byte(13,start) >= 0 { return -1 }
    var limit = o[3]
    if limit > 65535 { limit = 65535 }
    var p = start
    var rows = 0
    while p < b.len() {
        var z = b.find_byte(10,p)
        if z < 0 { z = b.len() }
        if z-p > limit { return -1 }
        p = z+1; rows += 1
    }
    rows
}
