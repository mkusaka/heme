use std.str
use std.collections.{StrMap}
use scan
use entity
use autolink
pub fn url(s: str, f: i64) -> str {
    if f == 0 { return scan.escape(s,f) }
    let hex = "0123456789ABCDEF"
    var o = Bytes.new()
    for i in 0..str.len(s) {
        let c = str.byte_at(s,i)
        if c == 255 { o.push_str("%EF%BF%BD") } else if c == 38 { o.push_str("&amp;") } else if c == 39 { o.push_str("&#x27;") } else if c <= 32 || c >= 127 || scan.contains("\"<>[\\]^`{|}",c) {
            o.push(37); o.push(str.byte_at(hex,c/16)); o.push(str.byte_at(hex,c%16))
        } else { o.push(c) }
    }
    o.to_str()
}
pub fn link(mut out: Bytes, text: str, dest: str, title: str, image: bool, f: i64, trust: bool) {
    if !(trust && f != 0) && !autolink.safe_url(dest) { out.push_str(text); return }
    if image { out.push_str("<img src=\"") } else { out.push_str("<a href=\"") }
    out.push_str(url(dest,f)); out.push(34)
    if image { out.push_str(" alt=\""); out.push_str(text); out.push(34) }
    if title != "" {
        out.push_str(" title=\""); scan.escape_into(out,title,1,str.len(title),f); out.push(34)
    }
    if image && f != 0 { out.push_str(" /") }
    out.push(62)
    if !image { out.push_str(text); out.push_str("</a>") }
}
pub fn slug(s: str) -> str {
    var b = Bytes.new()
    var dash = false
    for i in 0..str.len(s) {
        let c = str.byte_at(s,i)
        if scan.alpha(c) || scan.digit(c) || c == 95 {
            if dash { b.push(45); dash = false }
            if scan.alpha(c) { b.push(c|32) } else { b.push(c) }
        } else if (scan.ws(c) || c == 45) && b.len() != 0 { dash = true }
    }
    b.to_str()
}
pub fn heading(mut out: Bytes, s: str, text: str, level: i64, f: i64, mut seen: StrMap) {
    out.push_str("<h"); out.push(48+level)
    if f == 0 { heading_id(out,slug(s),seen) }
    out.push(62); out.push_str(text); out.push_str("</h"); out.push(48+level); out.push_str(">\n")
}
fn heading_id(mut out: Bytes, key: str, mut seen: StrMap) {
    if key == "" { return }
    var k = seen.get_or(key,0)
    while k > 0 && seen.get_or(key+"-"+str.from_i64(k),0) > 0 { k += 1 }
    let id = if k == 0 { key } else { key+"-"+str.from_i64(k) }
    seen.insert(key,k+1)
    if k > 0 { seen.insert(id,1) }
    out.push_str(" id=\""); out.push_str(id); out.push(34)
}
pub fn code(text: str, info: str, f: i64) -> str {
    let t = scan.ltrim(entity.unescape(info))
    var i = 0
    while i < str.len(t) && !scan.ws(str.byte_at(t,i)) { i += 1 }
    let attr = if i == 0 { "" } else { " class=\"language-"+scan.escape(str.slice(t,0,i),f)+"\"" }
    let body = if f == 0 { str.strip_suffix(text,"\n") } else { text }
    "<pre><code"+attr+">"+scan.escape(body,f)+"</code></pre>\n"
}
