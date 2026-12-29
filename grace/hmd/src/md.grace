use std.str
use std.collections.{StrMap}
use scan
use block
use table
use raw
use inline
use render_html
use render_ansi
use reference

fn ansi_heading(text: str, level: i64) -> str {
    if level <= 2 { return "\x1b[1m\x1b[4m"+text+"\x1b[0m\n" }
    "\x1b[1m"+text+"\x1b[0m\n"
}
// Eight words per event: kind, past subtree, rows [lo,hi), list head,
// loose, ordinal, task. Containers use their delimiter as kind. Leaves:
// 0 paragraph, 1..6 heading, 7 rule, 8 code, 9 raw, 10 table.
fn event(mut ev: Vec[i64], kind: i64, lo: i64, hi: i64) -> i64 {
    let at = ev.len()
    ev.push(kind); ev.push(at+8); ev.push(lo); ev.push(hi)
    ev.push(at); ev.push(0); ev.push(0); ev.push(0)
    at
}
fn finish_para(mut ev: Vec[i64], rows: StrVec, start: i64, end: i64, level: i64, parent: i64, f: i64, mut refs: StrVec) -> bool {
    var first = start
    if first < end && scan.at(rows.get(first),0) == 91 {
        var lines = StrVec.new()
        for i in first..end { lines.push(rows.get(i)) }
        while first < end && scan.at(rows.get(first),0) == 91 {
            let used = reference.definition(lines,first-start,refs,true)
            if used == 0 { break }
            first += used
        }
    }
    if first == end { return false }
    if level == 0 && parent >= 0 && ev[parent] != 62 && parent+8 == ev.len() {
        var body = rows.get(first)
        if first+1 == end { body = scan.rtrim(body) }
        ev[parent+7] = block.task(body,f)
    }
    event(ev,level,first,end)
    true
}
fn literal(s: str, at: i64, col: i64, spare: i64, margin: i64) -> str {
    var i = at
    var x = col
    var left = spare
    block.advance(s,mut i,mut x,mut left,margin)
    str.repeat(" ",left)+scan.tail(s,i)
}
fn scan_lines(s: Bytes, f: i64, mut ev: Vec[i64], mut rows: StrVec, mut refs: StrVec) {
    var offset = 0
    var path: Vec[i64] = Vec.new()
    var depth = 0
    var separated = false
    // Leaf state: idle, paragraph, indented, fence, raw, table.
    var state = 0
    var start = 0
    var mark = 0
    var run = 0
    var margin = 0
    var typ = 0
    while offset <= s.len() {
        let eof = offset == s.len()
        let begin = offset
        let lf = s.find_byte(10,begin)
        let end = if lf < 0 { s.len() } else { lf }
        offset = if lf < 0 && !eof { end } else { end+1 }
        let n = if end > begin && s[end-1] == 13 { end-begin-1 } else { end-begin }
        if n == 0 && depth == 0 && state == 0 { continue }
        let line = if n == 0 { "" } else { s.slice_str(begin,n) }
        var pos = 0
        var col = 0
        var spare = 0
        var matched = 0
        while !eof && matched < depth {
            let id = path[matched]
            var p = pos
            var x = col
            var left = spare
            if ev[id] == 62 {
                block.advance(line,mut p,mut x,mut left,3)
                if left > 0 || scan.at(line,p) != 62 { break }
                p += 1; x += 1
                block.advance(line,mut p,mut x,mut left,1)
            } else {
                let need = ev[id+2]
                let got = block.advance(line,mut p,mut x,mut left,need)
                if p < n && (got < need || (separated && id+8 == ev.len() && state == 0 && scan.trim(line) != "")) { break }
            }
            pos = p; col = x; spare = left
            matched += 1
        }
        let full = matched == depth
        var at = pos
        var x = col
        var left = spare
        var ind = block.advance(line,mut at,mut x,mut left,n*4+4)
        var t = if at == 0 { line } else { scan.tail(line,at) }
        let blank = at == n
        if full && !eof {
            if state == 3 {
                if ind <= 3 && scan.run(t,0,mark) >= run && scan.run(t,0,mark) == str.len(scan.rtrim(t)) { state = 0 } else {
                    rows.push(literal(line,pos,col,spare,margin)); ev[ev.len()-5] = rows.len()
                }
                continue
            }
            if state == 4 && !(blank && typ == 6) {
                rows.push(literal(line,pos,col,spare,0)); ev[ev.len()-5] = rows.len()
                if raw.closes(t,typ) { state = 0 }
                continue
            }
            if state == 2 && (blank || ind >= 4) {
                rows.push(literal(line,pos,col,spare,4))
                if !blank { ev[ev.len()-5] = rows.len() }
                separated = blank
                continue
            }
        }
        let parent = if depth > 0 { path[depth-1] } else { -1 }
        if state == 1 && !blank {
            if full && ind < 4 {
                let last = rows.len()-1
                if f != 1 && (f == 2 || start == last) && str.contains(rows.get(last),"|") && scan.contains("|-:",scan.at(t,0)) {
                    var pair = StrVec.new()
                    pair.push(rows.get(last)); pair.push(t)
                    if table.starts(pair,0,f) {
                        if last > start { finish_para(ev,rows,start,last,0,parent,f,refs) }
                        rows.push(t); event(ev,10,last,rows.len()); state = 5; continue
                    }
                }
                let level = block.setext(t)
                if level > 0 {
                    state = 0
                    if !finish_para(ev,rows,start,rows.len(),level,parent,f,refs) {
                        if level == 2 && scan.run(t,0,45) >= 3 { event(ev,7,0,0) } else {
                            start = rows.len(); rows.push(t); state = 1
                        }
                    }
                    continue
                }
            }
            if ind >= 4 || !block.interrupts(t,!full) { rows.push(t); continue }
        }
        if state == 5 && full && !blank && ind < 4 && !block.interrupts(t,true) && raw.block_start(t,false) == 0 && (f == 2 || table.has_pipe(t)) {
            rows.push(t); ev[ev.len()-5] = rows.len(); continue
        }
        if state == 1 { finish_para(ev,rows,start,rows.len(),0,parent,f,refs) }
        state = 0
        var peer = -1
        if !full && !blank && ind < 4 {
            let m = block.marker(t)
            if m > 0 && scan.at(t,m-1) == ev[path[matched]] && !block.thematic(t) { peer = path[matched] }
        }
        while depth > matched {
            depth -= 1
            let id = path[depth]
            ev[id+1] = ev.len()
            if ev[id] == 62 { separated = false }
        }
        if blank {
            separated = depth > 0 && ev[path[depth-1]] != 62
            continue
        }
        if separated {
            let owner = if peer >= 0 { peer } else if depth > 0 { path[depth-1] } else { -1 }
            if owner >= 0 && ev[owner] != 62 { ev[ev[owner+4]+5] = 1 }
        }
        separated = false
        while at < n {
            let c = scan.at(t,0)
            if ind >= 4 {
                rows.push(""); rows.push(literal(line,pos,col,spare,4))
                event(ev,8,rows.len()-2,rows.len()); state = 2; break
            }
            run = block.fence(t)
            if run > 0 {
                mark = c; margin = ind
                rows.push(scan.trim(scan.tail(t,run)))
                event(ev,8,rows.len()-1,rows.len()); state = 3; break
            }
            let level = block.atx(t)
            if level > 0 {
                rows.push(block.atx_body(t,level)); event(ev,level,rows.len()-1,rows.len()); break
            }
            if block.thematic(t) { event(ev,7,0,0); break }
            let m = block.marker(t)
            if c == 62 || m > 0 {
                var id = 0
                spare = 0
                if c == 62 {
                    id = event(ev,62,0,0)
                    pos = at+1; col = x+1
                    block.advance(line,mut pos,mut col,mut spare,1)
                } else {
                    pos = at+m; col = x+m
                    let pad = block.padding(t,m,col)
                    id = event(ev,scan.at(t,m-1),ind+m+pad,0)
                    if peer >= 0 { ev[id+4] = ev[peer+4]; ev[id+6] = ev[peer+6]+1 } else if m > 1 { ev[id+6] = str.parse_i64_or(str.slice(t,0,m-1),1) }
                    block.advance(line,mut pos,mut col,mut spare,pad)
                }
                peer = -1
                if depth == path.len() { path.push(id) } else { path[depth] = id }
                depth += 1
                at = pos; x = col; left = spare
                ind = block.advance(line,mut at,mut x,mut left,n*4+4)
                t = scan.tail(line,at)
                continue
            }
            typ = raw.block_start(t,false)
            if typ > 0 {
                rows.push(literal(line,pos,col,spare,0)); event(ev,9,rows.len()-1,rows.len())
                if !raw.closes(t,typ) { state = 4 }
                break
            }
            start = rows.len(); rows.push(t); state = 1; break
        }
    }
}
fn join_rows(rows: StrVec, lo: i64, hi: i64) -> str {
    if lo+1 == hi { return rows.get(lo) }
    var parts = StrVec.new()
    for j in lo..hi { parts.push(rows.get(j)) }
    parts.join("\n")
}
fn render_range(ev: Vec[i64], rows: StrVec, begin: i64, end: i64, f: i64, web: bool, trust: bool, width: i64, refs: StrVec, mut seen: StrMap, depth: i64, in_list: bool, tight: bool, task: bool) -> str {
    var out = Bytes.new()
    render_into(out,ev,rows,begin,end,f,web,trust,width,refs,seen,depth,in_list,tight,task)
    out.to_str()
}
fn render_into(mut out: Bytes, ev: Vec[i64], rows: StrVec, begin: i64, end: i64, f: i64, web: bool, trust: bool, width: i64, refs: StrVec, mut seen: StrMap, depth: i64, in_list: bool, tight: bool, task: bool) {
    var i = begin
    var prev_para = false
    while i < end {
        let kind = ev[i]
        let next = ev[i+1]
        let lo = ev[i+2]
        let hi = ev[i+3]
        let head = ev[i+4]
        if i > begin && ((!web && !in_list && head == i) || (web && prev_para && tight)) { out.push(10) }
        prev_para = kind == 0
        if kind <= 6 {
            var text = join_rows(rows,lo,hi)
            if kind <= 2 {
                var tail = str.len(text)
                while tail > 0 && scan.ws(scan.at(text,tail-1)) { tail -= 1 }
                if tail < str.len(text) { text = str.slice(text,0,tail) }
            }
            if task && i == begin { text = scan.tail(text,4) }
            let t = inline.render(text,f,web,trust,refs,kind)
            if !web {
                let rendered = render_ansi.wrap(t,width)
                if kind > 0 { out.push_str(ansi_heading(rendered,kind)) } else {
                    out.push_str(rendered)
                    // A list prefix suppresses the empty final line, even
                    // when control filtering emptied only the last line.
                    if !in_list || (rendered != "" && !str.ends_with(rendered,"\n")) { out.push(10) }
                }
            } else if kind > 0 { render_html.heading(out,text,t,kind,f,seen) } else {
                if !tight { out.push_str("<p>") }
                out.push_str(t)
                if !tight { out.push_str("</p>\n") }
            }
        } else if kind == 7 {
            if web { if f == 0 { out.push_str("<hr>\n") } else { out.push_str("<hr />\n") } } else {
                let w = if width < 60 { width } else { 60 }
                out.push_str("\x1b[2m"+str.repeat("─",w)+"\x1b[22m\n")
            }
        } else if kind == 8 {
            let code = if hi == lo+1 { "" } else { join_rows(rows,lo+1,hi)+"\n" }
            if web { out.push_str(render_html.code(code,rows.get(lo),f)) } else { out.push_str(render_ansi.code(code,depth > 0)) }
        } else if kind == 9 {
            let text = join_rows(rows,lo,hi)
            if !web { out.push_str(render_ansi.code(text+"\n",depth > 0)) } else if trust { out.push_str(raw.trusted(text,f)+"\n") } else { out.push_str("<p>"+scan.escape(text,f)+"</p>\n") }
        } else if kind == 10 {
            out.push_str(table.render(rows,lo,hi,f,web,trust,refs,width))
        } else if depth >= 32 && kind != 41 && kind != 46 && i+8 < next && ev[i+8] > 10 && ev[i+9] == next && head == i && (next == end || ev[next+4] != i) {
            // Collapse deep single-child paths; ANSI has no prefix beyond 32.
            var j = i
            var item = in_list
            while j+8 < next && ev[j+8] > 10 && ev[j+9] == next && ev[j] != 41 && ev[j] != 46 {
                if ev[j] != 62 { item = true }
                if web {
                    if ev[j] == 62 { out.push_str("<blockquote>\n") } else { out.push_str("<ul>\n<li>"); if f != 0 { out.push(10) } }
                }
                j += 8
            }
            out.push_str(render_range(ev,rows,j,next,f,web,trust,width,refs,seen,depth+1,item,false,false))
            while web && j > i {
                j -= 8
                if ev[j] == 62 { out.push_str("</blockquote>\n") } else { out.push_str("</li>\n</ul>\n") }
            }
        } else if web {
            // HTML needs no wrapping or prefix pass over a completed subtree.
            if kind == 62 {
                out.push_str("<blockquote>\n")
                render_into(out,ev,rows,i+8,next,f,true,trust,width,refs,seen,depth+1,in_list,false,false)
                out.push_str("</blockquote>\n")
            } else {
                let ordered = kind == 41 || kind == 46
                let number = ev[i+6]
                let loose = ev[head+5] != 0
                if head == i {
                    if !ordered { out.push_str("<ul>\n") } else if number == 1 { out.push_str("<ol>\n") } else { out.push_str("<ol start=\""+str.from_i64(number)+"\">\n") }
                }
                out.push_str("<li>")
                if f != 0 && i+8 < next && (ev[i+8] != 0 || loose) { out.push(10) }
                out.push_str(block.task_label(ev[i+7],f,true))
                render_into(out,ev,rows,i+8,next,f,true,trust,width,refs,seen,depth+1,true,!loose,ev[i+7] > 0)
                out.push_str("</li>\n")
                if next == end || ev[next+4] != head { if ordered { out.push_str("</ol>\n") } else { out.push_str("</ul>\n") } }
            }
        } else if kind == 62 {
            let body = render_range(ev,rows,i+8,next,f,web,trust,render_ansi.nested(width,4),refs,seen,depth+1,in_list,false,false)
            if depth >= 32 { out.push_str(body) } else {
                let bar = "\x1b[2m│ \x1b[22m"
                let rendered = render_ansi.prefix(body,bar,bar)
                if in_list && str.starts_with(body,"\n") && str.len(body) > 1 { out.push_str(bar+rendered) } else { out.push_str(render_ansi.merge_bars(rendered)) }
            }
        } else {
            let ordered = kind == 41 || kind == 46
            let number = ev[i+6]
            let loose = ev[head+5] != 0
            let label = block.task_label(ev[i+7],f,web)
            let marker = if ordered { "\x1b[2m"+str.from_i64(number)+".\x1b[22m " } else { "\x1b[2m• \x1b[22m" }
            let step = render_ansi.width(marker+label)
            let text = render_range(ev,rows,i+8,next,f,web,trust,render_ansi.nested(width,step),refs,seen,depth+1,true,!loose,ev[i+7] > 0)
            if depth >= 32 { out.push_str(text) } else if text == "" { out.push_str(marker+label+"\n") } else {
                out.push_str(render_ansi.prefix(text,marker+label,str.repeat(" ",step)))
            }
        }
        i = next
    }
}
pub fn renderer(s: str, flavor: i64, web: bool, trust: bool, width: i64) -> Bytes {
    render_bytes(Bytes.from_str(s),flavor,web,trust,width)
}
pub fn render_bytes(s: Bytes, flavor: i64, web: bool, trust: bool, width: i64) -> Bytes {
    var refs = StrVec.new()
    var seen = StrMap.new()
    var rows = StrVec.new()
    var ev: Vec[i64] = Vec.new()
    scan_lines(s,flavor,ev,rows,refs)
    var result = Bytes.with_capacity(s.len())
    render_into(result,ev,rows,0,ev.len(),flavor,web,trust,width,refs,seen,0,false,false,false)
    if web && result.find_byte(255,0) >= 0 { return Bytes.from_str(str.replace_all(result.to_str(),str.from_byte(255),"�")) }
    result
}
// A pending paragraph or unresolved reference cannot be emitted before EOF.
pub fn committed(s: str) -> str {
    var i = 0
    var end = 0
    var fence = 0
    var mark = 0
    while i < str.len(s) {
        let j = str.find_from(s,"\n",i)
        if j < 0 { break }
        let t = scan.trim(str.slice(s,i,j))
        if fence > 0 {
            if scan.run(t,0,mark) >= fence && scan.run(t,0,mark) == str.len(t) { fence = 0; end = j+1 }
        } else if block.fence(t) > 0 { fence = block.fence(t); mark = scan.at(t,0) } else if str.contains(t,"[") { break } else if t == "" || block.atx(t) > 0 || block.thematic(t) { end = j+1 }
        i = j+1
    }
    str.slice(s,0,end)
}
