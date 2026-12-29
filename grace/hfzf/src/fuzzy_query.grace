use fuzzy
const MISS: i64 = -1152921504606846976
fn space(c: i64) -> bool { c == 32 || (c >= 9 && c <= 13) }
// Each term occupies [group,kind,negative,fold,length,scalar...].
pub fn parse_query_groups(query: str, exact: bool, mode: i64) -> Vec[i64] {
    let b = Bytes.from_str(query)
    var q: Vec[i64] = Vec.new()
    var at = 0
    var group = 0
    var pending = false
    var bar = false
    while at < b.len() {
        if space(b[at]) { at += 1; continue }
        var raw = Bytes.new()
        while at < b.len() && !space(b[at]) {
            if b[at] == 92 && at+1 < b.len() && b[at+1] == 32 { at += 1 }
            raw.push(b[at]); at += 1
        }
        if raw.len() == 1 && raw[0] == 124 && group > 0 && !bar {
            pending = true; bar = true; continue
        }
        bar = false
        var l = 0
        var r = raw.len()
        if raw[0] == 33 { l = 1 }
        let neg = l
        let tail = r-l > 1 && raw[r-1] == 36
        if tail { r -= 1 }
        let head = l < r && raw[l] == 94
        let quote = l < r && raw[l] == 39
        let word = quote && r-l > 2 && raw[r-1] == 39
        if head || quote { l += 1 }
        if word { r -= 1 }
        if l >= r { continue }
        var kind = 0
        if word { kind = 5 } else if quote {
            if neg == 0 && !exact { kind = 1 }
        } else if head && tail { kind = 4 } else if head { kind = 2 } else if tail { kind = 3 } else if neg == 1 || exact { kind = 1 }
        if !pending { group += 1 }
        pending = false
        let bytes = r-l
        let t = q.len()
        q.push(group); q.push(kind); q.push(neg); q.push(1); q.push(0)
        while l < r {
            let c = fuzzy.decode_utf8_unit(raw,l,r)
            if mode == 2 || (mode == 0 && fuzzy.upper(c)) { q[t+3] = 0 }
            q.push(c)
            l += fuzzy.width(c)
        }
        let n = q.len()-t-5
        q[t+4] = n
        if bytes > 64 && (kind == 1 || kind == 5) {
            q[t+1] = kind+8
            let fold = q[t+3] == 1
            fuzzy.prepare_anchor_slot(q,t+5,n,fold)
        }
    }
    q
}
pub fn score_compiled(q: Vec[i64], b: Bytes, start: i64, end: i64, need: bool, mut marks: Bytes) -> i64 {
    if q.len() == 0 { return 0 }
    var h: Vec[i64] = Vec.with_capacity(end-start+1)
    var p = start
    while p < end {
        let c = fuzzy.decode_utf8_unit(b,p,end)
        h.push(((p-start) << 32) | c)
        p += fuzzy.width(c)
    }
    h.push((end-start) << 32)
    var empty = Bytes.new()
    var total = 0
    var t = 0
    while t < q.len() {
        let group = q[t]
        var win = false
        while t < q.len() && q[t] == group {
            let n = q[t+4]
            if !win {
                if q[t+2] == 1 {
                    win = fuzzy.term_score(q,t+5,n,h,q[t+1],q[t+3]==1,empty,true) == MISS
                } else {
                    let s = fuzzy.term_score(q,t+5,n,h,q[t+1],q[t+3]==1,marks,!need)
                    if s != MISS { win = true; total += s }
                }
            }
            let cached = q[t+1] >= 8
            t += 5+n
            if cached { t += n }
        }
        if !win { return MISS }
    }
    total
}
