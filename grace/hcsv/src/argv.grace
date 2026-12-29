use std.sys
use std.str
use std.math
use utf

pub fn fault(msg: str) {
    eprintln("hcsv: "+msg)
    sys.exit(2)
}
fn usage_error(msg: str) {
    fault("error: "+msg+"\n\nUsage: hcsv [OPTIONS]\n\nFor more information, try '--help'.\n")
}
fn validate(w: str, i: i64) {
    let b = Bytes.from_str(w)
    let k = utf.invalid_at(b,0,b.len())
    if k < 0 { return }
    var x = 0
    if k < b.len() { x = b[k] }
    fault("argument "+str.from_i64(i)+" is not valid UTF-8 (byte "+str.from_i64(k)+": 0x"+utf.hex(x)+")")
}
// Reject overflow beyond u64; for byte offsets all values above i64::MAX
// compare larger than any in-memory input.
pub fn unsigned(w: str) -> i64 {
    let n = str.len(w)
    var i = 0
    if str.starts_with(w,"+") { i = 1 }
    if i == n { return -1 }
    var v = 0
    var big = false
    var start = i
    while i < n {
        let d = str.byte_at(w,i)-48
        if d < 0 || d > 9 { return -1 }
        if v == 0 && d == 0 { start += 1 }
        if v > 922337203685477580 || (v == 922337203685477580 && d > 7) { big = true }
        if !big { v = v*10+d }
        i += 1
    }
    if n-start > 20 || (n-start == 20 && str.cmp(str.slice(w,start,n),"18446744073709551615") > 0) { return -2 }
    if big { return 9223372036854775807 }
    v
}
fn dialect_byte(w: str, name: str) -> i64 {
    if w == "tab" || w == "\\t" { return 9 }
    if str.len(w) != 1 || w == "\r" || w == "\n" { fault(name+" must be one byte other than CR or LF (or \\t / tab), got '"+w+"'") }
    str.byte_at(w,0)
}
fn distance(a: str,b: str) -> i64 {
    let m = str.len(a)
    let n = str.len(b)
    if math.abs(n-m) > 3 { return 4 }
    var v: Vec[i64] = Vec.new()
    var prev: Vec[i64] = Vec.zeroed(n+1)
    for j in 0..n+1 { v.push(j) }
    for i in 0..m {
        var d = i
        var saved = 0
        v[0] = i+1
        for j in 0..n {
            var x = d
            if str.byte_at(a,i) != str.byte_at(b,j) { x += 1 }
            if i > 0 && j > 0 && str.byte_at(a,i) == str.byte_at(b,j-1) && str.byte_at(a,i-1) == str.byte_at(b,j) { x = math.min(x,prev[j-1]+1) }
            if j > 0 { prev[j-1] = saved }
            saved = d
            d = v[j+1]
            v[j+1] = math.min(x,1+math.min(v[j],d))
        }
    }
    v[n]
}
fn unknown(key: str,names: StrVec) {
    var tip = ""
    var best = 3
    if str.len(key) <= 4 { best = 1 } else if str.len(key) > 8 { best = 4 }
    if str.starts_with(key,"--") {
        for i in 0..15 {
            let k = names.get(i)
            let d = distance(key,k)
            if d < best { tip = "\n\n  tip: a similar argument exists: '"+k+"'"; best = d }
        }
    }
    usage_error("unexpected argument '"+key+"' found"+tip)
}
pub fn file_slot(c: str) -> i64 {
    if c == "filter" { return 4 }
    if c == "stats" || c == "select" { return 2 }
    if c == "slice" || c == "to-tsv" || c == "to-json" || c == "dump" || c == "headers" || c == "count" || c == "index" { return 1 }
    0
}
fn literal(w: str) -> bool {
    let x = str.byte_at(w,1)
    w == "-h" || w == "-d" || x == 46 || (x >= 48 && x <= 57)
}
// Numeric option slots: delim, quote, comment, cap, jobs, start, len,
// stride, output-present, tsv, no-headers, strict, bom, keep-bom, version.
pub fn parse_raw(words: StrVec, mut o: Vec[i64], mut pos: StrVec, mut paths: StrVec) -> i64 {
    let names = str.split("--delimiter --quote --comment --max-field-bytes --jobs --start --len --stride --output --tsv --no-headers --strict --bom --keep-bom --version --help --help-all --completions"," ")
    let meta = str.split("CHAR CHAR CHAR N N N M N PATH"," ")
    var seen: Vec[i64] = Vec.zeroed(18)
    var nums: Vec[i64] = Vec.new()
    var values = StrVec.new()
    var after = false
    var boundary = 9223372036854775807
    var help = false
    var i = 1
    while i < words.len() {
        let w = words.get(i)
        let n = str.len(w)
        let ano = i
        i += 1
        if after || n < 2 || !str.starts_with(w,"-") || (pos.len() == 3 && pos.get(0) == "filter" && literal(w)) {
            pos.push(w); nums.push(ano); continue
        }
        if w == "--" { after = true; boundary = pos.len(); continue }
        if !str.starts_with(w,"--output=") && !str.starts_with(w,"-o") { validate(w,ano) }
        let long = str.starts_with(w,"--")
        var j = 1
        while j < n {
            var key = ""
            var inline = false
            if long {
                j = str.find(w,"=")
                if j < 0 { j = n }
                key = str.slice(w,0,j)
                if j < n { j += 1; inline = true }
            } else {
                let start = j
                j += 1
                while j < n && str.byte_at(w,j) >= 128 && str.byte_at(w,j) < 192 { j += 1 }
                key = "-"+str.slice(w,start,j)
                if key == "-h" && n > 2 {
                    // Validate the rest of the cluster before handling help.
                    while j < n {
                        let next = str.slice(w,j,j+1)
                        if next == "d" || next == "o" || next == "q" { break }
                        if next != "h" && next != "V" { unknown("-"+next,names) }
                        j += 1
                    }
                    return 1
                }
                if key == "-d" { key = "--delimiter" } else if key == "-q" { key = "--quote" } else if key == "-o" { key = "--output" } else if key == "-h" { key = "--help" } else if key == "-V" { key = "--version" }
            }
            var k = 0
            while k < names.len() && names.get(k) != key { k += 1 }
            if k == names.len() { unknown(key,names); return 2 }
            if k < 9 || k == 17 {
                var label = key
                if k < 9 { label = key+" <"+meta.get(k)+">" }
                var value = ""
                if inline || j < n { value = str.slice(w,j,n); j = n } else {
                    if i == words.len() { usage_error("a value is required for '"+label+"' but none was supplied") }
                    value = words.get(i)
                    if k != 8 { validate(value,i) }
                    i += 1
                }
                if k >= 5 && k <= 7 && str.starts_with(value,"-") { fault("invalid value '"+value+"' for '"+key+"': must be a non-negative integer") }
                if seen[k] > 0 { usage_error("the argument '"+label+"' cannot be used multiple times") }
                if k >= 3 && k <= 7 {
                    let v = unsigned(value)
                    if v < 0 {
                        var tail = ""
                        if v == -2 { tail = " at most 18446744073709551615" }
                        usage_error("invalid value '"+value+"' for '"+label+"': expected a number"+tail)
                    }
                    o[k] = v
                }
                if k == 17 {
                    if value != "bash" && value != "zsh" && value != "fish" { usage_error("invalid value '"+value+"' for '--completions': expected bash, zsh or fish") }
                    help = true
                }
                values.push(value); seen[k] = values.len()
            } else {
                if inline { usage_error("unexpected value '"+str.slice(w,j,n)+"' for '"+key+"' found; no more were expected") }
                if k >= 15 { help = true } else { o[k] = 1 }
                seen[k] = 1
            }
        }
    }
    var cmd = ""
    if pos.len() > 0 { cmd = pos.get(0) }
    let slot = file_slot(cmd)
    for t in 0..pos.len() { if t == 0 || t != slot { validate(pos.get(t),nums[t]) } }
    if seen[1] > 0 { o[1] = dialect_byte(values.get(seen[1]-1),"quote") }
    if o[9] == 1 && seen[0] > 0 { fault("choose either --delimiter or --tsv") }
    if o[9] == 1 { o[0] = 9 }
    if seen[0] > 0 { o[0] = dialect_byte(values.get(seen[0]-1),"delimiter") }
    if o[0] == o[1] { fault("delimiter and quote must differ") }
    if seen[2] > 0 { o[2] = dialect_byte(values.get(seen[2]-1),"comment") }
    if o[2] == o[0] || o[2] == o[1] { fault("comment must differ from quote and delimiter") }
    if o[4] < 1 || o[4] > 32 { fault("--jobs must be in 1..32") }
    if o[12]+o[13] == 2 { fault("choose either --bom or --keep-bom") }
    if o[7] < 1 || o[7] > 1000000 { fault("--stride must be in 1..1000000") }
    if seen[8] > 0 {
        let out = values.get(seen[8]-1)
        if out == "" { fault("invalid empty --output path") }
        paths.push(out)
    }
    if help { return 1 }
    if o[14] != 0 { if words.len() != 2 { fault("use --version on its own") }; return 2 }
    if pos.len() == 0 { fault("missing command (try 'hcsv --help')") }
    if slot == 0 { fault("unknown command '"+cmd+"' (try 'hcsv --help')") }
    if cmd == "headers" && o[10] == 1 { fault("'headers' cannot be used with --no-headers") }
    if pos.len() < slot {
        if cmd == "stats" { fault("'stats' requires COL (e.g. hcsv stats amount [FILE])") }
        if cmd == "select" { fault("'select' requires a column list (e.g. hcsv select 1,3 [FILE])") }
        fault("'filter' requires COL OP VAL (e.g. hcsv filter col '==' val [FILE])")
    }
    if pos.len() > slot+1 { fault("unexpected argument '"+pos.get(slot+1)+"' for '"+cmd+"'") }
    if seen[5]+seen[6] > 0 && cmd != "slice" { fault("'--start' and '--len' only apply to 'slice'") }
    if seen[7]+seen[8] > 0 && cmd != "index" { fault("'--output' and '--stride' only apply to 'index'") }
    if cmd == "filter" {
        let op = pos.get(2)
        if op != "==" && op != "!=" && op != "contains" && op != "<" && op != ">" && op != "<=" && op != ">=" { fault("unknown operator '"+op+"' (expected ==, !=, contains, >, <, >=, or <=)") }
    }
    if pos.len() > slot && (pos.get(slot) != "-" || slot >= boundary) { paths.push(pos.get(slot)); o[8] = 1 }
    if cmd == "index" && o[8] == 0 { fault("'index' requires a regular input file (cannot index stdin)") }
    if o[4] > 1 && (o[8] == 0 || (cmd != "count" && cmd != "stats" && cmd != "index") || o[2] >= 0) { fault("parallel jobs require count, stats or index on a file without --comment") }
    0
}
pub fn defaults() -> Vec[i64] {
    var o: Vec[i64] = Vec.zeroed(20)
    o[0] = 44; o[1] = 34; o[2] = -1; o[3] = 16777216; o[4] = 1
    o[6] = 9223372036854775807; o[7] = 256
    o
}
