use std.str
use std.enc
use std.time
use std.collections.{Dict}
use output
use regex
use utf

// Search totals are process-local; hgrep's driver is sequential.
static mut searches: i64 = 0
static mut successes: i64 = 0
static mut matched: i64 = 0
static mut matches: i64 = 0
static mut searched: i64 = 0
static mut printed: i64 = 0
static mut elapsed: i64 = 0
static mut start: i64 = 0
static mut mark: i64 = 0
static mut file_time: i64 = 0
static mut file_lines: i64 = 0
static mut file_count: i64 = 0
static mut file_size: i64 = 0

pub fn begin(pos: i64) { start = time.now_ns(); mark = pos }
pub fn account(lines: i64,count: i64,size: i64) {
    file_time = time.now_ns()-start; elapsed += file_time
    file_lines = lines; file_count = count; file_size = size
    searches += 1; if lines>0 { successes += 1 }
    matched += lines; matches += count; searched += size
}
fn num(n: i64) -> str { str.from_i64(n) }
fn seconds(n: i64) -> str {
    let us = (n+500)/1000
    let frac = num(1000000+us%1000000)
    num(us/1000000)+"."+str.slice(frac,1,7)
}
fn duration(n: i64,summary: bool) -> str {
    let s = num(n/1000000000); let ns = num(n%1000000000); let text = seconds(n)+"s"
    if summary { return "{\"human\":\""+text+"\",\"nanos\":"+ns+",\"secs\":"+s+"}" }
    "{\"secs\":"+s+",\"nanos\":"+ns+",\"human\":\""+text+"\"}"
}
pub fn json_data(mut out: Bytes,d: Bytes,a: i64,b: i64) {
    var i = a
    while i<b {
        let c = utf.decode_utf8_unit(d,i,b)
        if c>1114111 {
            var bytes = Bytes.new(); output.append(bytes,d,a,b)
            out.push_str("{\"bytes\":\""+enc.base64_encode_bytes(bytes)+"\"}"); return
        }
        i += utf.width(c)
    }
    out.push_str("{\"text\":\"")
    let hex = "0123456789abcdef"
    var last = a
    for j in a..b {
        let x = d[j]
        if x>=32 && x!=34 && x!=92 { continue }
        output.append(out,d,last,j); last = j+1
        if x==34 || x==92 { out.push(92); out.push(x) }
        else if x==9 { out.push_str("\\t") } else if x==10 { out.push_str("\\n") } else if x==13 { out.push_str("\\r") }
        else if x==8 { out.push_str("\\b") } else if x==12 { out.push_str("\\f") }
        else { out.push_str("\\u00"); out.push(str.byte_at(hex,x/16)); out.push(str.byte_at(hex,x%16)) }
    }
    output.append(out,d,last,b); out.push_str("\"}")
}
fn header(mut out: Bytes,kind: str,path: str) {
    out.push_str("{\"type\":\""+kind+"\",\"data\":{\"path\":")
    let label = Bytes.from_str(path); json_data(out,label,0,label.len())
}
pub fn json_begin(mut out: Bytes,label: str) { header(out,"begin",label); out.push_str("}}\n") }
pub fn json_end(mut out: Bytes,label: str,nul: i64) {
    let size = out.len()-mark; printed += size
    header(out,"end",label)
    var off = "null"; if nul>=0 { off = num(nul) }
    out.push_str(",\"binary_offset\":"+off+",\"stats\":{\"elapsed\":"+duration(file_time,false))
    out.push_str(",\"searches\":1,\"searches_with_match\":1,\"bytes_searched\":"+num(file_size)+",\"bytes_printed\":"+num(size))
    out.push_str(",\"matched_lines\":"+num(file_lines)+",\"matches\":"+num(file_count)+"}}}\n")
}
pub fn row(mut out: Bytes,o: Dict,label: str,d: Bytes,lo: i64,hi: i64,line: i64,hit: bool,spans: Vec[i64],a: i64,b: i64,r: Vec[i64]) {
    var kind = "context"; if hit { kind = "match" }
    header(out,kind,label); out.push_str(",\"lines\":")
    var end = hi
    if end<d.len() && o.contains("crlf") && d[end]==13 { end += 1 }
    if end<d.len() { end += 1 }
    json_data(out,d,lo,end)
    var ln = num(line); if o.contains("no-line-number") { ln = "null" }
    out.push_str(",\"line_number\":"+ln+",\"absolute_offset\":"+num(lo)+",\"submatches\":[")
    var i = a
    while i<b {
        let x = spans[i]; let y = spans[i+1]
        if i>a { out.push(44) }
        out.push_str("{\"match\":"); json_data(out,d,x,y)
        if o.contains("replace") {
            var stop = hi; if o.contains("multiline") { stop = end }
            var text = Bytes.new(); output.append(text,d,lo,stop)
            var cap = regex.captures(r,text,x-lo,text.len()); var repl = Bytes.new()
            // Replaying against a shortened JSON group can change a greedy
            // end assertion. $0 always denotes the recorded raw span.
            if o.contains("multiline") {
                if cap.len()==0 { cap.push(0); cap.push(0) }
                cap[0] = x-lo; cap[1] = y-lo
            }
            regex.expand_template_into(r,Bytes.from_str(o.get("replace")),text,cap,repl)
            out.push_str(",\"replacement\":"); json_data(out,repl,0,repl.len())
        }
        out.push_str(",\"start\":"+num(x-lo)+",\"end\":"+num(y-lo)+"}"); i += 2
    }
    out.push_str("]}}\n")
}
fn visible(d: Bytes) -> i64 {
    var n = d.len(); var i = 0
    while i<d.len() {
        let p = d.find_byte(27,i); if p<0 { break }
        i = p+1
        if i<d.len() && d[i]==91 {
            var j = i+1
            while j<d.len() && (d[j]==59 || (d[j]>=48 && d[j]<=57)) { j += 1 }
            if j<d.len() && d[j]==109 { n -= j+1-p; i = j+1 }
        }
    }
    n
}
pub fn summary(mut out: Bytes,json: bool,total: i64,summaryMode: bool,paint: bool) {
    if json {
        out.push_str("{\"data\":{\"elapsed_total\":"+duration(total,true)+",\"stats\":{\"bytes_printed\":"+num(printed)+",\"bytes_searched\":"+num(searched))
        out.push_str(",\"elapsed\":"+duration(elapsed,true)+",\"matched_lines\":"+num(matched)+",\"matches\":"+num(matches))
        out.push_str(",\"searches\":"+num(searches)+",\"searches_with_match\":"+num(successes)+"}},\"type\":\"summary\"}\n")
    } else {
        var size = out.len()
        if summaryMode { size = 0 } else if paint { size = visible(out) }
        out.push_str("\n"+num(matches)+" matches\n"+num(matched)+" matched lines\n"+num(successes)+" files contained matches\n")
        out.push_str(num(searches)+" files searched\n"+num(size)+" bytes printed\n"+num(searched)+" bytes searched\n")
        out.push_str(seconds(elapsed)+" seconds spent searching\n"+seconds(total)+" seconds total\n")
    }
}
