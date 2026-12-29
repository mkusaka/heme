use std.str
use std.sys
use argv
use types

// Grace has no getrlimit binding. Use the deployment soft limit (ulimit -n).
const NOFILE: i64 = 1048576
pub fn cli_max_batch(limit: i64) -> i64 {
    if limit<=6 { return 0 }
    limit-6
}
pub fn cli_default_batch(limit: i64) -> i64 {
    if limit<2 { fault("--batch-size argument '2' too large\nhsort: maximum --batch-size argument with current rlimit is "+str.from_i64(limit)) }
    if limit<16 { return limit }
    16
}

// Options header: flags, separator, delimiter, check, stable, unique, merge,
// buffer size, batch size, parallelism. Then KeySpec tuples (F,C,F,C,flags).
pub fn fault(msg: str) {
    eprintln("hsort: "+msg)
    sys.exit(2)
}
fn option_error(msg: str) { fault(msg+"\nTry 'hsort --help' for more information.") }
fn check_utf8(v: str, i: i64, off: i64) {
    let b = Bytes.from_str(v)
    let p = argv.invalid_at(b)
    if p >= 0 {
        var x = 0
        if p < b.len() { x = b[p] }
        option_error("argument "+str.from_i64(i)+" is not valid UTF-8 (byte "+str.from_i64(off+p)+": 0x"+argv.hex(x)+")")
    }
}
fn bit(c: str, scope: i64) -> i64 {
    if str.eq(c,"b") { return scope }
    let i = str.find("dfghiMnRVr",c)
    if i < 0 { return 0 }
    1 << i
}
fn cli_bits_fault(f: i64) {
    let m = f & 108
    if m == 0 || ((m & (m-1)) == 0 && (f & 401) == 0) { return }
    var s = StringBuilder.new()
    for i in 0..9 {
        if (f & (1 << i)) != 0 && (i != 4 || (f & 1) == 0) { s.push_byte(str.byte_at("dfghiMnRV",i)) }
    }
    fault("options '-"+s.finish()+"' are incompatible")
}
fn cli_digits(s: str, mut at: i64, label: str) -> i64 {
    let start = at
    let size = str.len(s)
    while at < size {
        let c = str.byte_at(s,at)
        if c != 32 && (c < 9 || c > 13) { break }
        at += 1
    }
    if at < size && str.byte_at(s,at) == 43 { at += 1 }
    let first = at
    var n = 0
    while at < size {
        let x = str.byte_at(s,at)-48
        if x < 0 || x > 9 { break }
        if n <= (9223372036854775807-x)/10 { n = n*10+x } else { n = 9223372036854775807 }
        at += 1
    }
    if first == at {
        if str.eq(label,"") { return -1 }
        fault("invalid number "+label+": invalid count at start of '"+str.slice(s,start,size)+"'")
    }
    n
}
pub fn cli_parse_key(s: str, mut o: Vec[i64]) {
    let n = str.len(s)
    var at = 0
    var f = 0
    let err = ": invalid field specification '"+s+"'"
    for part in 0..2 {
        var label = "at field start"
        var scope = 1024
        if part == 1 {
            if at == n { o.push(0); o.push(0); break }
            at += 1
            label = "after ','"
            scope = 2048
        }
        let field = cli_digits(s,mut at,label)
        if field == 0 { fault("field number is zero"+err) }
        var col = 0
        if at < n && str.byte_at(s,at) == 46 {
            at += 1
            col = cli_digits(s,mut at,"after '.'")
            if col == 0 && part == 0 { fault("character offset is zero"+err) }
        }
        o.push(field)
        o.push(col)
        while at < n {
            if part == 0 && str.byte_at(s,at) == 44 { break }
            let b = bit(str.slice(s,at,at+1),scope)
            if b == 0 { fault("stray character in field spec"+err) }
            f = f | b
            at += 1
        }
    }
    cli_bits_fault(f)
    o.push(f)
}
pub fn cli_parse_size(v: str, flag: str) -> i64 {
    var at = 0
    var n = cli_digits(v,mut at,"")
    let what = flag+" argument '"+v+"'"
    let size = str.len(v)
    let buf = str.eq(flag,"-S")
    if n < 0 {
        if buf && at == 0 && size > 0 && str.contains("kKmMgGtTPEZYRQ",str.slice(v,0,1)) { n = 1 }
        else { fault("invalid "+what) }
    }
    if !buf && at == size { return n }
    let bad = "invalid suffix in "+what
    if !buf || at+1 < size { fault(bad) }
    var suffix = "K"
    if at < size { suffix = str.slice(v,at,size) }
    if str.eq(suffix,"b") {
        var first = 0
        while first<at && str.byte_at(v,first)<=48 { first += 1 }
        if at-first>20 || (at-first==20 && str.cmp(str.slice(v,first,at),"18446744073709551615")>0) { fault(bad) }
        return n
    }
    if str.eq(suffix,"%") {
        if n > 107374182399 { fault(what+" too large") }
        if n>53687091199 { return 9223372036854775807 }
        return (n*16777216/100)*1024+(n*16777216%100)*1024/100
    }
    if str.contains("kmgt",suffix) { suffix = str.to_upper(suffix) }
    let p = str.find("KMGTPEZYRQ",suffix)
    if p < 0 { fault(bad) }
    if n == 0 { return 0 }
    let shift = 10*(p+1)
    if shift > 60 || n > (9223372036854775807 >> (shift-1)) { fault(what+" too large") }
    if n > (9223372036854775807 >> shift) { return 9223372036854775807 }
    n << shift
}
fn cli_long_of(names: StrVec, name: str, tail: bool) -> i64 {
    var best = -1
    var hits = 0
    var msg = StringBuilder.new()
    for i in 0..names.len() {
        let full = names.get(i)
        if str.starts_with(full,name) {
            hits += 1
            best = i
            if str.eq(full,name) { hits = 1; break }
            msg.push_str(" '--"+full+"'")
        }
    }
    if hits == 1 && str.byte_at(types.codes(),best) != 63 { return best }
    if !tail {
        if hits > 1 { option_error("option '--"+name+"' is ambiguous; possibilities:"+msg.finish()) }
        option_error("unrecognized option '--"+name+"'")
    }
    -1
}
fn choice_error(msg: str) {
    eprintln("hsort: "+msg+"\nTry 'hsort --help' for more information.")
    sys.exit(1)
}
fn choice(v: str, is_check: bool) -> str {
    var why = "invalid"
    if str.len(v) == 0 { why = "ambiguous" }
    let prefix = why+" argument '"+v+"' for '--"
    if is_check {
        if str.len(v)>0 {
            if str.starts_with("quiet",v) || str.starts_with("silent",v) { return "C" }
            if str.starts_with("diagnose-first",v) { return "c" }
        }
        choice_error(prefix+"check'\nValid arguments are:\n  - 'quiet', 'silent'\n  - 'diagnose-first'")
    }
    let words = str.split("general-numeric human-numeric month numeric random version"," ")
    if str.len(v)>0 {
        for i in 0..6 { if str.starts_with(words.get(i),v) { return str.slice("ghMnRV",i,i+1) } }
    }
    choice_error(prefix+"sort'\nValid arguments are:\n  - 'general-numeric'\n  - 'human-numeric'\n  - 'month'\n  - 'numeric'\n  - 'random'\n  - 'version'")
    ""
}
fn apply(c: str, v: str, mut o: Vec[i64], mut out: StrVec) {
    let b = bit(c,3072)
    if b != 0 { o[0] = o[0] | b }
    else if str.eq(c,"c") || str.eq(c,"C") {
        var k = 1
        if str.eq(c,"C") { k = 2 }
        if o[3] != 0 && o[3] != k { fault("options '-cC' are incompatible") }
        o[3] = k
    } else if str.eq(c,"m") { o[6] = 1 }
    else if str.eq(c,"s") { o[4] = 1 }
    else if str.eq(c,"u") { o[5] = 1 }
    else if str.eq(c,"z") { o[2] = 0 }
    else if str.eq(c,"k") { cli_parse_key(v,o) }
    else if str.eq(c,"o") {
        if out.len()>0 && !str.eq(out.get(0),v) { fault("multiple output files specified") }
        out.push(v)
    } else if str.eq(c,"t") {
        if str.len(v)==0 { fault("empty tab") }
        var sep = str.byte_at(v,0)
        if str.eq(v,"\\0") { sep = 0 } else if str.len(v)>1 { fault("multi-character tab '"+v+"'") }
        if o[1]>=0 && o[1]!=sep { fault("incompatible tabs") }
        o[1] = sep
    } else if str.eq(c,"S") {
        let n = cli_parse_size(v,"-S")
        if n>o[7] { o[7] = n }
        if o[7]==0 { o[7] = 1 }
    } else if str.eq(c,"P") {
        o[9] = cli_parse_size(v,"--parallel")
        if o[9]==0 { fault("number in parallel must be nonzero") }
    } else if str.eq(c,"B") {
        let n = cli_parse_size(v,"--batch-size")
        if n<2 { fault("invalid --batch-size argument '"+v+"'\nhsort: minimum --batch-size argument is '2'") }
        let limit = cli_max_batch(NOFILE)
        if n>limit { fault("--batch-size argument '"+v+"' too large\nhsort: maximum --batch-size argument with current rlimit is "+str.from_i64(limit)) }
        o[8] = n
    }
}
pub fn cli_parse_raw_args(words: StrVec, mut o: Vec[i64], mut files: StrVec, mut out: StrVec) -> i64 {
    o[1] = -1
    o[2] = 10
    o[8] = cli_default_batch(cli_max_batch(NOFILE))
    let names = types.names()
    var literal = false
    var action = 0
    var strict = false
    var i = 1
    while i < words.len() {
        let w = words.get(i)
        if strict { check_utf8(w,i,0) }
        let n = str.len(w)
        i += 1
        if literal || n<2 || str.byte_at(w,0)!=45 { files.push(w); continue }
        if str.eq(w,"--") { literal = true; continue }
        let long = str.byte_at(w,1)==45
        var p = 1
        while p<n {
            var c = str.slice(w,p,p+1)
            var full = ""
            var attached = false
            p += 1
            if long {
                var end = str.find(w,"=")
                if end<0 { end = n }
                let name = str.slice(w,2,end)
                check_utf8(name,i-1,2)
                let slot = cli_long_of(names,name,true)
                attached = end<n
                p = end
                if attached { p += 1 }
                if slot<0 {
                    if attached { check_utf8(str.slice(w,p,n),i-1,p) }
                    let ignored = cli_long_of(names,name,action!=0)
                    strict = true
                    break
                }
                c = str.slice(types.codes(),slot,slot+1)
                full = "--"+names.get(slot)
            } else if !str.contains("bcCdfgikmMnhVRorsStTuz",c) {
                check_utf8(w,i-1,0)
                if action!=0 { strict = true; break }
                if str.byte_at(w,p-1)>=128 { c = str.slice(w,p-1,n) }
                option_error("invalid option -- '"+c+"'")
            }
            var v = ""
            if str.contains("kWoBStTP",c) || (attached && str.eq(c,"c")) {
                var off = p
                if attached || p<n { v = str.slice(w,p,n) }
                else if i<words.len() { v = words.get(i); i += 1; off = 0 }
                else if action==0 {
                    if long { option_error("option '"+full+"' requires an argument") }
                    option_error("option requires an argument -- '"+c+"'")
                }
                p = n
                if strict || (!str.contains("oT",c) && !(str.eq(c,"t") && str.len(v)==1)) { check_utf8(v,i-1,off) }
                if action==0 && (str.eq(c,"W") || str.eq(c,"c")) { c = choice(v,str.eq(c,"c")) }
            } else if attached {
                check_utf8(str.slice(w,p,n),i-1,p)
                if action==0 { option_error("option '"+full+"' doesn't allow an argument") }
                break
            }
            if action==0 {
                if str.eq(c,"H") { action = 1 } else if str.eq(c,"v") { action = 2 }
                else { apply(c,v,o,out) }
            }
        }
    }
    if action!=0 { return action }
    if o.len()==10 { cli_parse_key("1",o) }
    var k = 14
    while k<o.len() {
        if o[k]==0 { cli_bits_fault(o[0]); o[k] = o[0] }
        k += 5
    }
    if o[3]!=0 {
        var flag = "-c"
        if o[3]==2 { flag = "-C" }
        if files.len()>1 { fault("extra operand '"+argv.display_safe(files.get(1))+"' not allowed with "+flag) }
        if out.len()>0 { fault("options '"+flag+"o' are incompatible") }
    }
    if files.len()==0 { files.push("-") }
    0
}
