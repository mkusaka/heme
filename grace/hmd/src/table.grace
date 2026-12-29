use std.str
use scan
use inline
use render_ansi
pub fn split_row(s: str) -> StrVec {
    let row = scan.trim(s)
    var cells = StrVec.new()
    let n = str.len(row)
    var i = 0
    if scan.at(row,0) == 124 { i = 1 }
    var start = i
    while i < n {
        let c = str.byte_at(row,i)
        if c == 96 && !scan.escaped(row,i) {
            let k = scan.run(row,i,96)
            let end = inline.tick_end(row,i,k)
            if end > i { i = end; continue }
            i += k; continue
        }
        if c == 124 && !scan.escaped(row,i) { cells.push(scan.trim(str.slice(row,start,i))); start = i+1 }
        i += 1
    }
    if start < n || cells.len() == 0 { cells.push(scan.trim(scan.tail(row,start))) }
    cells
}
fn align(t: str) -> i64 {
    let left = str.starts_with(t,":")
    let right = str.ends_with(t,":")
    let core = str.strip_prefix(str.strip_suffix(t,":"),":")
    if core == "" || scan.run(core,0,45) != str.len(core) { return -1 }
    if left && right { return 2 }
    if left { return 1 }
    if right { return 3 }
    0
}
pub fn has_pipe(s: str) -> bool {
    if !str.contains(s,"|") { return false }
    let t = scan.trim(s)
    if str.starts_with(t,"|") || (str.ends_with(t,"|") && !scan.escaped(t,str.len(t)-1)) { return true }
    split_row(t).len() > 1
}
pub fn starts(lines: StrVec, i: i64, f: i64) -> bool {
    if f == 1 || i+1 >= lines.len() || !str.contains(lines.get(i),"|") { return false }
    let sep = lines.get(i+1)
    if !str.contains(sep,"-") || !has_pipe(lines.get(i)) { return false }
    let cols = split_row(sep)
    if cols.len() != split_row(lines.get(i)).len() { return false }
    for k in 0..cols.len() { if align(cols.get(k)) < 0 { return false } }
    true
}
fn shrink(mut widths: Vec[i64], limit: i64) {
    var lo = 3
    var hi = 3
    for w in widths { if w > hi { hi = w } }
    while lo < hi {
        let mid = (lo+hi+1)/2
        var sum = 0
        for w in widths { if w > mid { sum += mid } else { sum += w } }
        if sum <= limit { lo = mid } else { hi = mid-1 }
    }
    var rem = limit
    for w in widths { if w > lo { rem -= lo } else { rem -= w } }
    for i in 0..widths.len() {
        if widths[i] > lo { widths[i] = lo; if rem > 0 { widths[i] = lo+1; rem -= 1 } }
    }
}
pub fn render(lines: StrVec, start: i64, end: i64, f: i64, web: bool, trust: bool, refs: StrVec, width: i64) -> str {
    let cols = split_row(lines.get(start+1))
    let n = cols.len()
    var widths: Vec[i64] = Vec.zeroed(n)
    var cells = StrVec.new()
    var counts: Vec[i64] = Vec.new()
    var padded = 0
    var through = 0
    for r in start..end {
        through += str.len(lines.get(r))+1
        if r == start+1 { continue }
        let row = split_row(lines.get(r))
        // Bound the expansion of sparse rows by bytes consumed, as in row_width.
        var cols_used = n
        if row.len() < n {
            let missing = n-row.len()
            if padded+missing > 1024+through/8 { cols_used = row.len() } else { padded += missing }
        }
        counts.push(cols_used)
        for k in 0..cols_used {
            let t = if k < row.len() { str.replace_all(row.get(k),"\\|","|") } else { "" }
            let outer = if r == start { 3 } else { 0 }
            let styled = inline.render(t,f,web,trust,refs,outer)
            let cell = if web { styled } else { str.replace_all(str.replace_all(styled,"\t"," "),"\n"," ") }
            cells.push(cell)
            if !web {
                let w = render_ansi.width(cell)
                if w > widths[k] { widths[k] = w }
            }
        }
    }
    var out = Bytes.new()
    if web { out.push_str("<table>\n<thead>\n") } else { shrink(widths,width-3*(n-1)) }
    let rows = end-start-1
    var cell_index = 0
    for r in 0..rows {
        if web { if r == 1 { out.push_str("<tbody>\n") }; out.push_str("<tr>\n") }
        for k in 0..counts[r] {
            let a = align(cols.get(k))
            let cell = cells.get(cell_index)
            cell_index += 1
            if web {
                let tag = if r == 0 { "th" } else { "td" }
                out.push_str("<"+tag)
                if a > 0 {
                    let name = match a { 1 => "left", 2 => "center", _ => "right" }
                    if f == 2 { out.push_str(" align=\""+name+"\"") } else { out.push_str(" style=\"text-align: "+name+"\"") }
                }
                out.push_str(">"+cell+"</"+tag+">\n")
            } else {
                if k > 0 { out.push_str(" │ ") }
                if r == 0 { out.push_str("\x1b[1m") }
                let t = render_ansi.fit(cell,widths[k])
                let pad = widths[k]-render_ansi.width(t)
                let left = if a == 2 { pad/2 } else if a == 3 { pad } else { 0 }
                out.push_str(str.repeat(" ",left)+t+str.repeat(" ",pad-left))
                if r == 0 { out.push_str("\x1b[22m") }
            }
        }
        if web { out.push_str("</tr>\n"); if r == 0 { out.push_str("</thead>\n") } } else {
            out.push(10)
            if r == 0 {
                for k in 0..n { if k > 0 { out.push_str("─┼─") }; out.push_str(str.repeat("─",widths[k])) }
                out.push(10)
            }
        }
    }
    if web { if rows > 1 { out.push_str("</tbody>\n") }; out.push_str("</table>\n") }
    out.to_str()
}
