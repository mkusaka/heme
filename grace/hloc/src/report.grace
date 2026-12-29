use std.str
use lang
// Seven slots per row: six metrics, then language id. Rows 0..38 are
// language totals, 39 is the grand total, 40 onward hold file data.
pub fn record_counts(mut rows: Vec[i64],mut names: StrVec,id: i64,c: Vec[i64],path: str) {
    for j in 0..6 {
        rows[id*7+j] += c[j]
        rows[273+j] += c[j]
        if path!="" { rows.push(c[j]) }
    }
    if path!="" { rows.push(id); names.push(path) }
}
fn before(r: Vec[i64],names: StrVec,a: i64,b: i64,key: i64) -> bool {
    if key<6 && r[a*7+key]!=r[b*7+key] { return r[a*7+key]>r[b*7+key] }
    str.cmp(names.get(a),names.get(b))<=0
}
fn sort_rows(r: Vec[i64],names: StrVec,mut order: Vec[i64],key: i64) {
    let n = order.len()
    var tmp: Vec[i64] = Vec.zeroed(n)
    var step = 1
    while step<n {
        var lo = 0
        while lo<n {
            var hi = lo+2*step
            if hi>n { hi = n }
            var mid = lo+step
            if mid>n { mid = n }
            var a = lo; var b = mid
            for k in lo..hi {
                if b==hi || (a<mid && before(r,names,order[a],order[b],key)) { tmp[k] = order[a]; a += 1 }
                else { tmp[k] = order[b]; b += 1 }
            }
            lo = hi
        }
        for j in 0..n { order[j] = tmp[j] }
        step *= 2
    }
}
fn escape(s: str,json: bool) -> str {
    let hex = "0123456789abcdef"
    var out = Bytes.with_capacity(str.len(s)+8)
    for i in 0..str.len(s) {
        let b = str.byte_at(s,i)
        if json && (b==34 || b==92) { out.push(92); out.push(b) }
        else if json && b==10 { out.push_str("\\n") }
        else if json && b==13 { out.push_str("\\r") }
        else if json && b==9 { out.push_str("\\t") }
        else if json && b==8 { out.push_str("\\b") }
        else if json && b==12 { out.push_str("\\f") }
        else if b<32 || (!json && b==127) {
            if json { out.push_str("\\u00") } else { out.push_str("\\x") }
            out.push(str.byte_at(hex,b/16)); out.push(str.byte_at(hex,b%16))
        } else { out.push(b) }
    }
    out.to_str()
}
fn push_json_metrics(mut out: Bytes,r: Vec[i64],i: i64) {
    if i<40 { out.push_str("\"files\":"); out.push_str(str.from_i64(r[i*7])) }
    out.push_str(",\"lines\":"); out.push_str(str.from_i64(r[i*7+1]))
    out.push_str(",\"code\":"); out.push_str(str.from_i64(r[i*7+2]))
    out.push_str(",\"comments\":"); out.push_str(str.from_i64(r[i*7+3]))
    out.push_str(",\"blanks\":"); out.push_str(str.from_i64(r[i*7+4]))
    out.push_str(",\"bytes\":"); out.push_str(str.from_i64(r[i*7+5]))
}
fn render_json(mut out: Bytes,r: Vec[i64],names: StrVec,order: Vec[i64]) {
    out.push_str("{\"total\":{"); push_json_metrics(out,r,39); out.push_str("},\"languages\":[")
    var files = false
    for j in 0..order.len() {
        let i = order[j]
        if i<40 {
            if files { out.push(93) }
            if j>0 { out.push_str("},") }
            files = false
            out.push_str("{\"name\":\""); out.push_str(names.get(i)); out.push_str("\",")
            push_json_metrics(out,r,i)
        } else {
            if !files { out.push_str(",\"reports\":["); files = true } else { out.push(44) }
            out.push_str("{\"path\":\""); out.push_str(escape(names.get(i),true)); out.push(34)
            push_json_metrics(out,r,i); out.push(125)
        }
    }
    if files { out.push(93) }
    if order.len()>0 { out.push(125) }
    out.push_str("]}\n")
}
fn render_table(mut out: Bytes,r: Vec[i64],names: StrVec,order: Vec[i64],compact: bool) {
    let headers = str.split("Language Files Lines Code Comments Blanks Bytes"," ")
    var w: Vec[i64] = Vec.zeroed(7)
    var gap = 2
    if compact { gap = 1 }
    w[0] = 8
    var labels = StrVec.new()
    for j in 0..order.len() {
        let i = order[j]
        if i<40 { labels.push(names.get(i)) } else { labels.push("  "+escape(names.get(i),false)) }
        let n = str.len(labels.get(j))
        if n>w[0] { w[0] = n }
    }
    var width = w[0]
    for k in 1..7 {
        w[k] = str.len(headers.get(k))
        let digits = str.len(str.from_i64(r[272+k]))
        if digits>w[k] { w[k] = digits }
        w[k] += gap; width += w[k]
    }
    let rule = str.repeat("=",width)+"\n"
    if !compact { out.push_str(rule) }
    out.push_str(str.pad_right("Language",w[0]," "))
    for k in 1..7 { out.push_str(str.pad_left(headers.get(k),w[k]," ")) }
    out.push(10)
    if !compact { out.push_str(str.repeat("-",width)); out.push(10) }
    for j in 0..order.len()+1 {
        var i = 39
        if j==order.len() {
            if !compact { out.push_str(rule) }
            out.push_str(str.pad_right("Total",w[0]," "))
        } else { i = order[j]; out.push_str(str.pad_right(labels.get(j),w[0]," ")) }
        for k in 1..7 {
            if k==1 && i>=40 { out.push_str(str.repeat(" ",w[k])) }
            else { out.push_str(str.pad_left(str.from_i64(r[7*i+k-1]),w[k]," ")) }
        }
        out.push(10)
    }
    if !compact { out.push_str(rule) }
}
pub fn render(mut out: Bytes,r: Vec[i64],names: StrVec,opts: Vec[i64]) {
    var langs: Vec[i64] = Vec.new()
    var files: Vec[i64] = Vec.new()
    for i in 0..39 { if r[7*i]>0 { langs.push(i) } }
    for i in 40..names.len() { files.push(i) }
    sort_rows(r,names,langs,opts[5]); sort_rows(r,names,files,opts[5])
    var starts: Vec[i64] = Vec.zeroed(39)
    var order: Vec[i64] = Vec.zeroed(langs.len()+files.len())
    var p = 0
    for j in 0..langs.len() {
        let i = langs[j]
        order[p] = i; p += 1; starts[i] = p
        if opts[6]!=0 { p += r[7*i] }
    }
    for j in 0..files.len() {
        let i = files[j]
        let id = r[7*i+6]
        order[starts[id]] = i; starts[id] += 1
    }
    if opts[7]!=0 { render_json(out,r,names,order) } else { render_table(out,r,names,order,opts[8]!=0) }
}
