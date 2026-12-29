use std.str
use scan
fn name_end(s: str, i: i64) -> i64 {
    var j = i
    while scan.alpha(scan.at(s,j)) || scan.digit(scan.at(s,j)) || scan.at(s,j) == 45 { j += 1 }
    j
}
fn until(s: str, i: i64, t: str) -> i64 {
    let k = str.find_from(s,t,i)
    if k < 0 { return -1 }
    k+str.len(t)
}
fn raw_skip_ws(s: str, pos: i64) -> i64 {
    var i = pos
    while scan.space(scan.at(s,i)) { i += 1 }
    if scan.at(s,i) == 13 || scan.at(s,i) == 10 {
        if scan.starts(s,i,"\r\n") { i += 1 }
        i += 1
        while scan.space(scan.at(s,i)) { i += 1 }
    }
    i
}
pub fn inline_end(s: str, p: i64) -> i64 {
    if scan.at(s,p) != 60 { return -1 }
    if scan.starts(s,p,"<!--") { return until(s,p+2,"-->") }
    if scan.starts(s,p,"<?") { return until(s,p+2,"?>") }
    if scan.starts(s,p,"<![CDATA[") { return until(s,p+9,"]]>") }
    if scan.starts(s,p,"<!") && scan.alpha(scan.at(s,p+2)) { return until(s,p+3,">") }
    let closing = scan.at(s,p+1) == 47
    let start = if closing { p+2 } else { p+1 }
    if !scan.alpha(scan.at(s,start)) { return -1 }
    var i = name_end(s,start)
    while i < str.len(s) {
        let j = raw_skip_ws(s,i)
        if scan.at(s,j) == 62 { return j+1 }
        if closing { return -1 }
        if scan.starts(s,j,"/>") { return j+2 }
        if j == i || (!scan.alpha(scan.at(s,j)) && !scan.contains("_:",scan.at(s,j))) { return -1 }
        i = j+1
        while scan.alpha(scan.at(s,i)) || scan.digit(scan.at(s,i)) || scan.contains("_:.-",scan.at(s,i)) { i += 1 }
        let eq = raw_skip_ws(s,i)
        if scan.at(s,eq) != 61 { continue }
        i = raw_skip_ws(s,eq+1)
        let q = scan.at(s,i)
        if q == 34 || q == 39 {
            i = until(s,i+1,str.from_byte(q))
            if i < 0 { return -1 }
        } else {
            let a = i
            while i < str.len(s) && !scan.ws(scan.at(s,i)) && !scan.contains("\"'=<>`",scan.at(s,i)) { i += 1 }
            if i == a { return -1 }
        }
    }
    -1
}
fn first_line(s: str) -> str {
    for i in 0..str.len(s) {
        let c = str.byte_at(s,i)
        if c == 10 || c == 13 { return str.slice(s,0,i) }
    }
    s
}
pub fn block_start(line: str, interrupt: bool) -> i64 {
    if scan.at(line,0) != 60 { return 0 }
    let s = first_line(line)
    if str.starts_with(s,"<!--") { return 2 }
    if str.starts_with(s,"<?") { return 3 }
    if str.starts_with(s,"<![CDATA[") { return 5 }
    if str.starts_with(s,"<!") && scan.alpha(scan.at(s,2)) { return 4 }
    let a = if scan.at(s,1) == 47 { 2 } else { 1 }
    let j = name_end(s,a)
    if j == a { return 0 }
    let name = " "+str.to_lower(str.slice(s,a,j))+" "
    let c = scan.at(s,j)
    if c < 0 || c == 62 || scan.space(c) || scan.starts(s,j,"/>") {
        if a == 1 && str.contains(" pre script style textarea ",name) { if c == 47 { return 0 }; return 1 }
        if str.contains(" address article aside base basefont blockquote body caption center col colgroup dd details dialog dir div dl dt fieldset figcaption figure footer form frame frameset h1 h2 h3 h4 h5 h6 head header hr html iframe legend li link main menu menuitem nav noframes ol optgroup option p param search section summary table tbody td tfoot th thead title tr track ul ",name) { return 6 }
    }
    if !interrupt && inline_end(s,0) == str.len(scan.rtrim(s)) { return 6 }
    0
}
pub fn closes(line: str, typ: i64) -> bool {
    let s = first_line(line)
    if typ == 1 {
        let t = str.to_lower(s)
        return str.contains(t,"</script>") || str.contains(t,"</pre>") || str.contains(t,"</style>") || str.contains(t,"</textarea>")
    }
    if typ == 6 { return false }
    let tag = match typ { 2 => "-->", 3 => "?>", 4 => ">", _ => "]]>" }
    str.contains(s,tag)
}
pub fn trusted(s: str, f: i64) -> str {
    if f != 2 { return s }
    var o = Bytes.new()
    for i in 0..str.len(s) {
        if str.byte_at(s,i) == 60 {
            let a = if scan.at(s,i+1) == 47 { i+2 } else { i+1 }
            let j = name_end(s,a)
            if j > a && (j == str.len(s) || scan.ws(scan.at(s,j)) || scan.contains("/>",scan.at(s,j))) && str.contains(" title textarea style xmp iframe noembed noframes script plaintext "," "+str.to_lower(str.slice(s,a,j))+" ") { o.push_str("&lt;"); continue }
        }
        o.push(str.byte_at(s,i))
    }
    o.to_str()
}
