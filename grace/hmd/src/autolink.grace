use std.str
use scan
pub fn safe_url(s: str) -> bool {
    var b = Bytes.new()
    for i in 0..str.len(s) {
        let c = str.byte_at(s,i)
        if c == 58 {
            let t = b.to_str()
            return t == "http" || t == "https" || t == "mailto"
        }
        if c < 32 || c == 127 || c == 255 || (c == 32 && b.len() == 0) { continue }
        if !scan.alpha(c) && (b.len() == 0 || (!scan.digit(c) && !scan.contains("+-.",c))) { return true }
        b.push(c|32)
    }
    true
}
fn alnum(c: i64) -> bool { scan.alpha(c) || scan.digit(c) }
pub fn angle(s: str, f: i64) -> i64 {
    let n = str.len(s)
    let colon = str.find(s,":")
    if colon >= 2 && colon <= 32 && scan.alpha(scan.at(s,0)) {
        if f == 0 && (n == 7 || n == 8) {
            let lower = str.to_lower(s)
            if lower == "https://" || lower == "http://" || lower == "mailto:" { return 0 }
        }
        for i in 0..n {
            let c = str.byte_at(s,i)
            if c <= 32 || c == 60 || c == 127 || (i < colon && !alnum(c) && !scan.contains("+.-",c)) { return 0 }
        }
        return 1
    }
    let k = str.find(s,"@")
    if k <= 0 || k+1 >= n { return 0 }
    for i in 0..k {
        let c = str.byte_at(s,i)
        if !alnum(c) && !scan.contains(".!#$%&'*+/=?^_`{|}~-",c) { return 0 }
    }
    var start = k+1
    for i in k+1..n {
        let c = str.byte_at(s,i)
        if c == 46 {
            if i == start || !alnum(scan.at(s,i-1)) { return 0 }
            start = i+1
        } else if i-start >= 63 || (!alnum(c) && (c != 45 || i == start)) { return 0 }
    }
    if alnum(scan.at(s,n-1)) { 2 } else { 0 }
}
fn local(c: i64) -> bool { alnum(c) || scan.contains("._+-",c) }
fn host(c: i64) -> bool { alnum(c) || c >= 128 || c == 45 || c == 95 }
pub fn bare(s: str, i: i64, mut kind: i64) -> i64 {
    let n = str.len(s)
    let prev = scan.at(s,i-1)
    let boundary = i == 0 || prev == 11 || scan.ws(prev) || scan.contains("*_~(",prev)
    var j = i
    if boundary || prev == 34 || prev == 39 {
        let t = str.to_lower(str.slice(s,i,i+8))
        if str.starts_with(t,"www.") && boundary { kind = 3 } else if t == "https://" { j += 8 } else if str.starts_with(t,"http://") { j += 7 } else if str.starts_with(t,"ftp://") { j += 6 }
    }
    if j > i || kind == 3 {
        var segment = j
        var under = n
        var previous = false
        var dots = 0
        while j < n {
            let c = str.byte_at(s,j)
            if c == 46 {
                if j == segment || !host(scan.at(s,j+1)) { break }
                previous = under < j
                under = n
                dots += 1
                segment = j+1
            } else if !host(c) { break } else if c == 95 && under == n { under = j }
            j += 1
        }
        while j > segment && scan.at(s,j-1) == 95 { j -= 1 }
        if j == segment || (dots == 0 && kind == 3) || previous || under < j { return -1 }
        let head_end = j
        var balance = 0
        while j < n && !scan.ws(scan.at(s,j)) && scan.at(s,j) != 11 && scan.at(s,j) != 60 {
            if scan.at(s,j) == 40 { balance += 1 }
            if scan.at(s,j) == 41 { balance -= 1 }
            j += 1
        }
        while j > head_end {
            let c = scan.at(s,j-1)
            if c == 41 && balance < 0 { balance += 1 } else if c == 59 {
                var k = j-2
                while k >= head_end && alnum(scan.at(s,k)) { k -= 1 }
                if k >= head_end && k < j-2 && scan.at(s,k) == 38 { j = k; continue }
                break
            } else if !scan.contains("?!.,:*_~'\"",c) { break }
            j -= 1
        }
        return j
    }
    if alnum(prev) { return -1 }
    let xmpp = scan.starts(s,i,"xmpp:")
    if xmpp { j += 5 } else if scan.starts(s,i,"mailto:") { j += 7 } else {
        if local(prev) { return -1 }
        kind = 2
    }
    let start = j
    while local(scan.at(s,j)) { j += 1 }
    if j == start || scan.at(s,j) != 64 { return -1 }
    j += 1
    var segment = j
    var dot = -1
    while j < n {
        let c = str.byte_at(s,j)
        if c == 46 {
            let next = scan.at(s,j+1)
            if j == segment || (!alnum(next) && next != 45 && next != 95) { break }
            dot = j; segment = j+1
        } else if !alnum(c) && c != 45 && c != 95 { break }
        j += 1
    }
    if dot < 0 || j == segment || !alnum(scan.at(s,j-1)) { return -1 }
    if xmpp && scan.at(s,j) == 47 {
        j += 1
        while alnum(scan.at(s,j)) || scan.at(s,j) == 64 || (scan.at(s,j) == 46 && alnum(scan.at(s,j+1))) { j += 1 }
    }
    j
}
