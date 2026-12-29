use std.str
use std.sys
use complete
use cli_text
use regex

fn usage(m: str) -> i64 {
    eprintln("hsd: "+m+" (try `hsd --help`)"); 2
}
fn error(m: str) -> i64 {
    usage("error: "+m+"\n\nUsage: hsd [OPTIONS] <FIND> <REPL> [FILES]...\n\nFor more information, try '--help'.\n")
}
fn valid(w: str, i: i64) -> bool {
    let b = Bytes.from_str(w)
    let k = cli_text.invalid_at(b)
    if k < 0 { return true }
    var x = 0
    if k < b.len() { x = b[k] }
    error("argument "+str.from_i64(i)+" is not valid UTF-8 (byte "+str.from_i64(k)+": 0x"+cli_text.hex(x)+")")
    false
}
fn unexpected(w: str) -> i64 {
    let m = "unexpected argument '"+w+"' found\n\n  tip: "
    if str.starts_with(w,"--") && str.len(w)>4 {
        let k = str.slice(w,2,str.len(w))
        var best = 3; if str.len(k)>6 { best = 4 }
        var idx = -1
        for j in 0..8 {
            let d = cli_text.distance(k,complete.long_name(j))
            if d < best { best = d; idx = j }
        }
        if idx >= 0 { return error(m+"a similar argument exists: '--"+complete.long_name(idx)+"'") }
    }
    error(m+"to pass '"+w+"' as a value, use '-- "+w+"'")
}
fn number(s: str) -> i64 {
    var i = 0; let n = str.len(s)
    if str.starts_with(s,"+") { i = 1 }
    if i == n { return -1 }
    while i < n && str.byte_at(s,i)==48 { i += 1 }
    var v = 0
    for j in i..n {
        let x = str.byte_at(s,j)-48
        if x < 0 || x > 9 { return -1 }
        if v < 100000000000000000 { v = v*10+x }
    }
    if n-i>20 || (n-i==20 && str.cmp(str.slice(s,i,n),"18446744073709551615")>0) { return -2 }
    v
}
// Options: fixed, preview, limit, json, stdin, ignore-case, multiline, dot-all, word.
pub fn parse_raw(mut o: Vec[i64], mut args: StrVec, mut stdin: Vec[i64]) -> i64 {
    var flags = Bytes.new(); o[6] = 1
    var numbers = StrVec.new(); var task = 0
    var literal = false; var i = 1
    while i < sys.argc() {
        let w = sys.arg(i); let n = str.len(w); i += 1
        if !literal && w == "--" { literal = true; continue }
        if literal || n < 2 || str.byte_at(w,0)!=45 {
            if args.len()<2 && !valid(w,i-1) { return 2 }
            if args.len()>=2 { if !literal && w=="-" { stdin.push(1) } else { stdin.push(0) } }
            args.push(w); continue
        }
        if !valid(w,i-1) { return 2 }
        if task!=0 { continue }
        let long = str.byte_at(w,1)==45
        var k = 1
        while k < n {
            var id = -1
            if long {
                while k<n && str.byte_at(w,k)!=61 { k += 1 }
                let key = str.slice(w,2,k)
                for j in 0..8 { if complete.long_name(j)==key { id = j } }
                if key=="help-all" { id = 6 }
                if key=="completions" { id = 8 }
                if key=="" { return unexpected(w) }
                if id<0 { if task!=0 { break }; return unexpected("--"+key) }
                if k<n && id!=2 && id!=3 && id!=8 { return error("unexpected value '"+str.slice(w,k+1,n)+"' for '--"+key+"' found; no more were expected") }
            } else {
                let data=Bytes.from_str(w); let end=k+regex.width(regex.scalar(data,k,n))
                let key = str.slice(w,k,end); k=end
                for j in 0..8 { if complete.short_name(j)==key { id = j } }
                if id<0 { return unexpected("-"+key) }
            }
            if id==6 || id==7 { if task==0 { task=id }; continue }
            if id==0 || id==1 || id==4 { o[id] = 1; continue }
            if id==5 { o[3] = 1; continue }
            let name = match id { 2 => "--max-replacements <MAX_REPLACEMENTS>", 3 => "--flags <FLAGS>", _ => "--completions" }
            var values = StrVec.new()
            if k<n { if long { k += 1 }; values.push(str.slice(w,k,n)); k = n }
            else {
                if i>=sys.argc() { return error("a value is required for '"+name+"' but none was supplied") }
                if !valid(sys.arg(i),i) { return 2 }
                values.push(sys.arg(i)); i += 1
            }
            let v = values.get(0)
            let bad = "invalid value '"+v+"' for '"+name+"': expected "
            if id==8 {
                if v!="bash" && v!="zsh" && v!="fish" { return error(bad+"bash, zsh or fish") }
                complete.script(v); return 0
            }
            if id==3 { flags.push_str(v) } else { numbers.push(v) }
        }
    }
    if task==6 { cli_text.help(); return 0 }
    if task==7 { println("hsd 0.1.0"); return 0 }
    if args.len()<2 {
        var msg = "the following required arguments were not provided:"
        if args.len()==0 { msg = msg+"\n  <FIND>" }
        return error(msg+"\n  <REPL>")
    }
    for j in 0..numbers.len() {
        let v=numbers.get(j); let x=number(v)
        let bad="invalid value '"+v+"' for '--max-replacements <MAX_REPLACEMENTS>': expected a number"
        if x == -1 { return error(bad) }
        if x == -2 { return error(bad+" at most 18446744073709551615") }
        o[2]=x
    }
    for j in 0..flags.len() {
        let c = flags[j]
        if c==105 { o[5]=1 } else if c==99 { o[5]=0 } else if c==109 { o[6]=1 } else if c==101 { o[6]=0 } else if c==115 { o[7]=1 } else if c==119 { o[8]=1 } else {
            let end = j+regex.width(regex.scalar(flags,j,flags.len()))
            eprintln("hsd: unknown flag '"+str.slice(flags.to_str(),j,end)+"' (supported: c, e, i, m, s, w)"); return 2
        }
    }
    if stdin.len()==0 { args.push("-"); stdin.push(1) }
    if o[4]!=0 && (stdin.len()!=1 || stdin[0]==0) { return usage("--stdin cannot be combined with file paths") }
    -1
}
