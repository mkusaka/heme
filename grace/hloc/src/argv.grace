use std.str
use complete
use lang
use std.sys
fn hex(x: i64) -> str {
    let digits = "0123456789abcdef"
    let h = x/16
    let l = x%16
    str.slice(digits,h,h+1)+str.slice(digits,l,l+1)
}
pub fn display_safe(path: str) -> str {
    let b = Bytes.from_str(path)
    var out = StringBuilder.new()
    var p = 0
    while p < b.len() {
        let c = decode_utf8_unit(b,p,b.len())
        if c == 92 { out.push_str("\\\\") } else if c > 1114111 { out.push_str("\\x"+hex(b[p])) } else {
            for k in 0..width(c) { out.push_byte(b[p+k]) }
        }
        p += width(c)
    }
    out.finish()
}
fn invalid_at(b: Bytes) -> i64 {
    var p = 0
    while p < b.len() {
        let c = decode_utf8_unit(b,p,b.len())
        if c > 1114111 {
            let x = b[p]
            if x < 194 || x > 244 { return p }
            var j = p+1
            if j < b.len() {
                let y = b[j]
                if (x == 224 && y < 160) || (x == 237 && y >= 160) || (x == 240 && y < 144) || (x == 244 && y >= 144) { return j }
            }
            while j < b.len() && b[j] >= 128 && b[j] < 192 { j += 1 }
            return j
        }
        p += width(c)
    }
    -1
}
fn valid(words: StrVec, i: i64) -> bool {
    let b = Bytes.from_str(words.get(i))
    let k = invalid_at(b)
    if k < 0 { return true }
    var x = 0
    if k < b.len() { x = b[k] }
    let status = usage("argument "+str.from_i64(i)+" is not valid UTF-8 (byte "+str.from_i64(k)+": 0x"+hex(x)+")")
    false
}
pub fn decode_utf8_unit(b: Bytes, p: i64, end: i64) -> i64 {
    let a = b[p]
    if a < 128 { return a }
    let bad = 2147483648 + a
    if a < 194 || a > 244 { return bad }
    var n = 2
    if a >= 240 { n = 4 } else if a >= 224 { n = 3 }
    if p+n > end { return bad }
    var c = a & (127 >> n)
    for i in 1..n {
        let x = b[p+i]
        if x < 128 || x > 191 { return bad }
        c = c*64 + (x & 63)
    }
    if (n == 3 && c < 2048) || (n == 4 && c < 65536) || (c >= 55296 && c <= 57343) || c > 1114111 { return bad }
    c
}
pub fn width(c: i64) -> i64 {
    if c < 128 || c > 1114111 { return 1 }
    if c < 2048 { return 2 }
    if c < 65536 { return 3 }
    4
}

fn usage(msg: str) -> i64 {
    eprintln("error: "+msg+"\n\nUsage: hloc [OPTIONS] [PATH]...\n\nFor more information, try '--help'.")
    2
}
fn distance(a: str,b: str) -> i64 {
    let n = str.len(a)
    let w = str.len(b)+1
    var d: Vec[i64] = Vec.zeroed((n+1)*w)
    for j in 0..w { d[j] = j }
    for i in 1..n+1 {
        d[i*w] = i
        for j in 1..w {
            let p = i*w+j
            var x = d[p-w-1]
            if str.byte_at(a,i-1) != str.byte_at(b,j-1) { x += 1 }
            if d[p-w]+1 < x { x = d[p-w]+1 }
            if d[p-1]+1 < x { x = d[p-1]+1 }
            if i>1 && j>1 && str.byte_at(a,i-1)==str.byte_at(b,j-2) && str.byte_at(a,i-2)==str.byte_at(b,j-1) && d[p-2*w-2]+1 < x { x = d[p-2*w-2]+1 }
            d[p] = x
        }
    }
    d[(n+1)*w-1]
}
fn unknown(flag: str) -> i64 {
    let s = str.strip_prefix(flag,"--")
    let n = str.len(s)
    var best = 3
    if n > 6 { best = 4 }
    var tip = "to pass '"+flag+"' as a value, use '-- "+flag+"'"
    if n>2 && n<=12 {
        for j in 0..11 {
            let candidate = complete.long_name(j)
            let d = distance(s,candidate)
            if d < best { best = d; tip = "a similar argument exists: '--"+candidate+"'" }
        }
    }
    usage("unexpected argument '"+flag+"' found\n\n  tip: "+tip)
}
pub fn number(v: str) -> i64 {
    var start = 0
    if str.starts_with(v,"+") { start = 1 }
    let n = str.len(v)
    if n == start { return 1 }
    while start<n && str.byte_at(v,start)==48 { start += 1 }
    for i in start..n { let b = str.byte_at(v,i); if b<48 || b>57 { return 1 } }
    if n-start>20 || (n-start==20 && str.cmp(str.slice(v,start,n),"18446744073709551615")>0) { return 2 }
    0
}
pub fn parse_sort(s: str) -> i64 {
    let keys = str.split("files lines code comments blanks bytes name"," ")
    for j in 0..7 { if keys.get(j)==s { return j } }
    -1
}
pub fn build_type_mask(types: StrVec) -> i64 {
    if types.len()==0 { return (1<<39)-1 }
    var mask = 0
    for j in 0..types.len() {
        let s = types.get(j)
        let n = str.len(s)
        var lo = 0
        for i in 0..n+1 {
            if i==n || str.byte_at(s,i)==44 {
                var hi = i
                while lo<hi && (str.byte_at(s,lo)==32 || str.byte_at(s,lo)==9) { lo += 1 }
                while hi>lo && (str.byte_at(s,hi-1)==32 || str.byte_at(s,hi-1)==9) { hi -= 1 }
                if hi==lo { eprintln("hloc: empty language type in -t/--type"); return 0 }
                let t = str.slice(s,lo,hi)
                let id = lang.type_id(t)
                if id<0 { eprintln("hloc: unknown language type '"+t+"'; try `hloc --help`"); return 0 }
                mask = mask | (1<<id)
                lo = i+1
            }
        }
    }
    mask
}
// Option slots follow command declaration order. 0 = finished, -1 = execute.
pub fn parse_args_bytes(words: StrVec, mut roots: StrVec, mut excludes: StrVec, mut opts: Vec[i64]) -> i64 {
    var types = StrVec.new()
    var sorts = StrVec.new()
    sorts.push("code")
    var literal = false
    var task = 0
    var threads = StrVec.new()
    var i = 1
    while i<words.len() {
        let w = words.get(i)
        let n = str.len(w)
        i += 1
        if task!=0 && !valid(words,i-1) { return 2 }
        if task!=0 { continue }
        if literal || n<2 || !str.starts_with(w,"-") { roots.push(w); continue }
        if w=="--" { literal = true; continue }
        if !valid(words,i-1) { return 2 }
        let long = str.starts_with(w,"--")
        var k = 1
        while k<n {
            let start = k
            if long { while k<n && str.byte_at(w,k)!=61 { k += 1 } } else { k += 1 }
            let flag = "-"+str.slice(w,start,k)
            var id = -1
            for j in 0..11 {
                if (long && flag=="--"+complete.long_name(j)) || (!long && flag=="-"+complete.short_name(j)) { id = j; break }
            }
            if flag=="--help-all" { id = 9 }
            if flag=="--completions" { id = 11 }
            if id<0 { return unknown(flag) }
            let label = complete.label(id)
            if label=="" && id!=11 {
                if long && k<n { return usage("unexpected value '"+str.slice(w,k+1,n)+"' for '"+flag+"' found; no more were expected") }
                if id>=9 { if task==0 { task = id }; continue }
                opts[id] = 1
                continue
            }
            var values = StrVec.new()
            var title = "--completions"
            if id!=11 { title = "--"+complete.long_name(id)+" <"+label+">" }
            if k<n {
                if long { k += 1 }
                values.push(str.slice(w,k,n))
            } else {
                if i>=words.len() { return usage("a value is required for '"+title+"' but none was supplied") }
                if !valid(words,i) { return 2 }
                values.push(words.get(i)); i += 1
            }
            let v = values.get(0)
            if id==11 {
                if v!="bash" && v!="fish" && v!="zsh" { return usage("invalid value '"+v+"' for '--completions': expected bash, zsh or fish") }
                complete.script(v); return 0
            }
            if id==0 { threads.push(v) } else if id==3 { excludes.push(v) } else if id==4 { types.push(v) } else { sorts.push(v) }
            break
        }
    }
    if task==9 {
        println("hloc 0.1.0 — fast code line counter\n\nUsage: hloc [OPTIONS] [PATH]...\n\nArguments:\n  [PATH]...  paths to count (default: .)\n\nOptions:")
        complete.options(); return 0
    }
    if task==10 { println("hloc 0.1.0"); return 0 }
    for j in 0..threads.len() {
        let v = threads.get(j)
        let err = number(v)
        let msg = "invalid value '"+v+"' for '--threads <N>': expected a number"
        if err==1 { return usage(msg) }
        if err==2 { return usage(msg+" at most 18446744073709551615") }
        opts[0] = str.parse_i64_or(v,32)
    }
    let key = sorts.get(sorts.len()-1)
    opts[5] = parse_sort(key)
    if opts[5]<0 { eprintln("hloc: invalid --sort value '"+key+"'; expected files, lines, code, comments, blanks, bytes, or name"); return 2 }
    opts[4] = build_type_mask(types)
    if opts[4]==0 { return 2 }
    if roots.len()==0 { roots.push(".") }
    -1
}
