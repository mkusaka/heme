use std.str
use std.simd.{u8x32}
use scan
use reference
use raw
use entity
use autolink
use flank
use render_html
use render_ansi

pub fn tick_end(s: str, i: i64, len: i64) -> i64 {
    var j = i+len
    while j < str.len(s) {
        j = str.find_from(s,"`",j)
        if j < 0 { return -1 }
        let k = scan.run(s,j,96)
        if k == len { return j+k }
        j += k
    }
    -1
}
fn span(s: str) -> str {
    let t = str.replace_all(s,"\n"," ")
    let n = str.len(t)
    if n >= 2 && scan.at(t,0) == 32 && scan.at(t,n-1) == 32 && scan.run(t,0,32) < n { return str.slice(t,1,n-1) }
    t
}
fn plain(s: str, f: i64, web: bool) -> str {
    if web { return scan.escape(s,f) }
    render_ansi.clean(s)
}
// Slot numbers: 4 code, 5 raw, 6 escape, 7 entity, 8 break, 9 hard break,
// 10/11 link/image, 12..14 angle links, 15..17 extended links.
fn parse(s: str, f: i64, refs: StrVec, inside: bool, mut tags: Vec[i64], mut ends: Vec[i64], mut aux: Vec[i64], mut dest: StrVec) {
    var brackets: Vec[i64] = Vec.new()
    var top = 0
    var last_link = -1
    let n = str.len(s)
    var next_gt = -1
    let multiline = str.contains(s,"\n")
    let bare = f == 2 && !inside && (str.contains(s,"@") || str.contains(s,"://") || str.contains(str.to_lower(s),"www."))
    var i = 0
    while i < n {
        let c = str.byte_at(s,i)
        if bare && top == 0 && (scan.alpha(c) || scan.digit(c) || scan.contains("._+-",c)) {
            var kind = 1
            let j = autolink.bare(s,i,mut kind)
            if j > i { tags[i] = 14+kind; ends[i] = j; i = j; continue }
        }
        if c == 92 && scan.punct(scan.at(s,i+1)) { tags[i] = 6; ends[i] = i+2 }
        if c == 38 && i+1 < n && str.byte_at(s,i+1) != 38 {
            let j = entity.end_at(s,i)
            if j > i { tags[i] = 7; ends[i] = j }
        }
        if c == 96 {
            let k = scan.run(s,i,96)
            let j = tick_end(s,i,k)
            if j < 0 { i += k; continue }
            tags[i] = 4; ends[i] = j; aux[i] = k
        }
        if c == 60 && next_gt < n && i+1 < n && str.byte_at(s,i+1) != 60 {
            if next_gt <= i {
                next_gt = str.find_from(s,">",i+1)
                if next_gt < 0 { next_gt = n }
            }
            let j = next_gt
            if j < n {
                let kind = autolink.angle(str.slice(s,i+1,j),f)
                if kind > 0 { tags[i] = 11+kind; ends[i] = j+1 } else {
                    let k = raw.inline_end(s,i)
                    if k > i { tags[i] = 5; ends[i] = k }
                }
            }
        }
        if c == 10 || (c == 92 && scan.at(s,i+1) == 10) {
            tags[i] = if c == 10 { 8 } else { 9 }
            ends[i] = if c == 10 { i+1 } else { i+2 }
        }
        if multiline && (c == 32 || c == 9 || c == 11 || c == 12) {
            var k = i+1
            while k < n {
                let ch = str.byte_at(s,k)
                if !scan.space(ch) && ch != 11 && ch != 12 { break }
                k += 1
            }
            if k < n && str.byte_at(s,k) == 10 {
                tags[i] = if k-i >= 2 && scan.at(s,k-1) == 32 && scan.at(s,k-2) == 32 { 9 } else { 8 }
                ends[i] = k+1
            } else { i = k; continue }
        }
        if c == 91 {
            aux[i] = last_link
            if top == brackets.len() { brackets.push(i) } else { brackets[top] = i }
            top += 1
        }
        if c == 93 && top > 0 {
            top -= 1
            let a = brackets[top]
            let image = scan.at(s,a-1) == 33 && !scan.escaped(s,a-1)
            if image || a > last_link {
                let slot = dest.len()
                let end = reference.resolve(s,a,i,refs,dest)
                if end > i {
                    let start = if image { a-1 } else { a }
                    if image && f == 0 { last_link = aux[a] }
                    tags[start] = if image { 11 } else { 10 }
                    ends[start] = end
                    aux[start] = i
                    aux[i] = slot
                    if !image { last_link = i }
                    i = end
                    continue
                }
            }
        }
        if ends[i] > i { i = ends[i] } else { i += 1 }
    }
    flank.delimiters(s,f,tags,ends)
}
fn style(k: i64, web: bool) -> str {
    if web { return match k { 1 => "<em>", -1 => "</em>", 2 => "<strong>", -2 => "</strong>", 3 => "<del>", _ => "</del>" } }
    match k { 1 => "\x1b[3m", -1 => "\x1b[23m", 2 => "\x1b[1m", -2 => "\x1b[22m", 3 => "\x1b[9m", _ => "\x1b[29m" }
}
fn ansi_link(text: str, url: str, image: bool, bold: bool, underline: bool) -> str {
    let dim_end = if bold { "\x1b[22m\x1b[1m" } else { "\x1b[22m" }
    if image { return "\x1b[2m[image: "+text+"]"+dim_end }
    if !autolink.safe_url(url) { return text }
    let u = render_ansi.clean(url)
    let label = if underline { text } else { "\x1b[4m"+text+"\x1b[24m" }
    if u == "" || str.starts_with(u,"#") || text == u { return label }
    label+" \x1b[2m"+u+dim_end
}
// Avoid three offset vectors for ordinary prose, especially long lines.
fn special(s: str, f: i64) -> bool {
    let n = str.len(s)
    var start = 0
    // Skip whole runs without inline punctuation. Keep the scalar test at
    // a newline for the whitespace-sensitive break rule and for GFM links.
    while f != 2 && start+32 <= n {
        let x = u8x32.load_str(s,start)
        if x.eq(u8x32.splat(38)).any() || x.eq(u8x32.splat(42)).any() || x.eq(u8x32.splat(60)).any() || x.eq(u8x32.splat(91)).any() || x.eq(u8x32.splat(92)).any() || x.eq(u8x32.splat(95)).any() || x.eq(u8x32.splat(96)).any() || x.eq(u8x32.splat(126)).any() { return true }
        let lf = x.eq(u8x32.splat(10)).first_set()
        if lf >= 0 {
            let k = start+lf
            if k == 0 || str.byte_at(s,k-1) <= 32 { return true }
            start = k+1
        } else { start += 32 }
    }
    for i in start..n {
        let c = str.byte_at(s,i)
        // Soft newlines are literal except in image labels. A whitespace
        // suffix still needs the break parser to trim or make a hard break.
        if c == 10 && (i == 0 || str.byte_at(s,i-1) <= 32) { return true }
        if c == 38 || c == 42 || c == 60 || c == 91 || c == 92 || c == 95 || c == 96 || c == 126 { return true }
        if f == 2 && (c == 64 || c == 58 || (c|32) == 119) { return true }
    }
    false
}
fn emit(s: str, f: i64, web: bool, trust: bool, refs: StrVec, bold: bool, underline: bool, alt: bool, depth: i64) -> str {
    let n = str.len(s)
    if depth > 256 || (!((!web || (alt && f != 0)) && str.contains(s,"\n")) && !special(s,f)) { return plain(s,f,web) }
    var tags: Vec[i64] = Vec.zeroed(n)
    var ends: Vec[i64] = Vec.zeroed(n)
    var aux: Vec[i64] = Vec.zeroed(n)
    var dest = StrVec.new()
    parse(s,f,refs,depth > 0,tags,ends,aux,dest)
    var out = Bytes.with_capacity(n)
    var counts: Vec[i64] = Vec.zeroed(4)
    if bold { counts[2] = 1 }
    var parents: Vec[i64] = Vec.new()
    parents.push(0)
    var top = 0
    var i = 0
    while i < n {
        let tag = tags[i]
        if tag == 0 {
            let start = i
            while i < n && tags[i] == 0 { i += 1 }
            if web { scan.escape_into(out,s,start,i,f) } else { out.push_str(render_ansi.clean(str.slice(s,start,i))) }
            continue
        }
        let j = ends[i]
        if tag <= 3 {
            let t = if tag < 0 { -tag } else { tag }
            if tag < 0 { top -= 1; counts[t] = counts[t]-1 }
            let show = if web { f != 2 || t != 2 || parents[top] != 2 } else { counts[t] == 0 }
            if !alt && show { out.push_str(style(tag,web)) }
            if tag > 0 {
                top += 1
                if top == parents.len() { parents.push(t) } else { parents[top] = t }
                counts[t] = counts[t]+1
            }
        } else if tag == 4 {
            let text = plain(span(str.slice(s,i+aux[i],j-aux[i])),f,web)
            if alt { out.push_str(text) } else if web { out.push_str("<code>"+text+"</code>") } else { out.push_str("\x1b[36m"+text+"\x1b[39m") }
        } else if tag == 5 {
            let t = str.slice(s,i,j)
            if alt { if web && f != 0 { out.push_str(scan.escape(t,f)) } } else if !web { out.push_str(render_ansi.clean(t)) } else if trust { out.push_str(raw.trusted(t,f)) } else { out.push_str(scan.escape(t,f)) }
        } else if tag == 6 { out.push_str(plain(str.slice(s,i+1,j),f,web)) } else if tag == 7 {
            let value = entity.lookup(str.slice(s,i+1,j-1))
            if !web && value != "" {
                var k = j
                while k < n && tags[k] == 0 { k += 1 }
                out.push_str(render_ansi.clean(value+str.slice(s,j,k)))
                i = k; continue
            }
            if value == "" { out.push_str(plain(str.slice(s,i,j),f,web)) } else { out.push_str(plain(value,f,web)) }
        } else if tag == 8 || tag == 9 {
            if web && alt && f != 0 { out.push(32) } else {
                if web && !alt && tag == 9 { if f == 0 { out.push_str("<br>") } else { out.push_str("<br />") } }
                out.push(10)
            }
        } else if tag == 10 || tag == 11 {
            let image = tag == 11
            let a = if image { i+2 } else { i+1 }
            let close = aux[i]
            let idx = aux[close]
            let url = dest.get(idx)
            let text = emit(str.slice(s,a,close),f,web,trust,refs,counts[2] > 0,underline || autolink.safe_url(url),alt || image,depth+1)
            if alt { out.push_str(text) } else if web { render_html.link(out,text,url,dest.get(idx+1),image,f,trust) } else { out.push_str(ansi_link(text,url,image,counts[2] > 0,underline)) }
        } else {
            let body = if tag < 15 { str.slice(s,i+1,j-1) } else { str.slice(s,i,j) }
            let t = if tag == 12 && str.contains(body,"&") { entity.unescape(str.replace_all(body,"\\","\\\\")) } else { body }
            let text = plain(t,f,web)
            if alt || depth > 0 { out.push_str(text) } else if web {
                let pre = if tag == 13 || tag == 16 { "mailto:" } else if tag == 17 { "http://" } else { "" }
                render_html.link(out,text,pre+t,"",false,f,trust)
            } else if underline { out.push_str(text) } else { out.push_str("\x1b[4m"+text+"\x1b[24m") }
        }
        i = j
    }
    out.to_str()
}
pub fn render(s: str, f: i64, web: bool, trust: bool, refs: StrVec, heading: i64) -> str {
    emit(s,f,web,trust,refs,!web && heading > 0,!web && heading > 0 && heading <= 2,false,0)
}
