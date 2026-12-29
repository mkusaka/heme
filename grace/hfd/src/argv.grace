use std.str
use std.sys
use std.io
use std.collections.{Dict}
use cli
use template
use size
use glob

pub fn fail(msg: str) -> i64 { eprintln("hfd: "+msg); 2 }
fn bad() -> i64 { fail("bad command line; try `hfd -h`") }
fn conflict(a: str,b: str) -> i64 { fail("the argument '--"+a+"' cannot be used with '--"+b+"'") }
pub fn on(o: Dict,k: str) -> bool { o.get(k)=="true" }
pub fn num(o: Dict,k: str,d: i64) -> i64 { str.parse_i64_or(o.get(k),d) }
pub fn count(o: Dict,k: str) -> i64 { num(o,k+"#",0) }
pub fn item(o: Dict,k: str,i: i64) -> str { o.get(k+str.from_i64(i)) }
fn add(mut o: Dict,k: str,v: str) {
    let n = count(o,k)
    o.set(k+str.from_i64(n),v); o.set(k+"#",str.from_i64(n+1))
}
pub fn ext_of(s: str) -> str {
    var i = 0
    while i<str.len(s) && str.byte_at(s,i)==46 { i += 1 }
    str.to_lower(str.slice(s,i,str.len(s)))
}
pub fn want_of(s: str) -> str {
    if s=="f" || s=="file" { return "f" }
    if s=="d" || s=="directory" || s=="dir" { return "d" }
    if s=="l" || s=="symlink" { return "l" }
    if s=="x" || s=="executable" { return "x" }
    if s=="e" || s=="empty" { return "e" }
    if s=="s" || s=="socket" { return "s" }
    if s=="p" || s=="pipe" { return "p" }
    if s=="b" || s=="block-device" { return "b" }
    if s=="c" || s=="char-device" { return "c" }
    ""
}
fn apply(mut o: Dict,k: str,v: str,t: str) -> i64 {
    let yes = v=="true"
    let err = "invalid value '"+v+"' for '--"+k
    if t=="" && !yes && v!="false" { return cli.usage(err+"': expected true or false") }
    if str.contains(t,"u64") && cli.number(v)!=0 {
        var label = "depth"
        if k=="threads" { label = "num" }
        if k=="max-results" { label = "count" }
        if k=="batch-size" { label = "size" }
        var suffix = ""
        if cli.number(v)==2 { suffix = " at most 18446744073709551615" }
        return cli.usage(err+" <"+label+">': expected a number"+suffix)
    }
    if k=="size" && size.parse_size(v)<0 { return fail(err+"'") }
    if k=="color" || k=="hyperlink" || k=="strip-cwd-prefix" {
        if v!="auto" && v!="never" && v!="always" {
            if k=="strip-cwd-prefix" { return bad() }
            if k=="color" { return cli.usage(err+" <COLOR>': expected one of: never, always, auto") }
            return cli.usage(err+" <HYPERLINK>': expected one of: auto, always, never")
        }
    }
    if k=="type" {
        let w = want_of(v)
        if w=="" { return fail(err+"'") }
        o.set("wants",o.get("wants")+w)
    }
    if k=="exclude" {
        let why = glob.syntax(v)
        if why!="" { return fail("error parsing glob '"+v+"': "+why) }
    }
    if k=="extension" { add(mut o,k,ext_of(v)) }
    else if t=="Vec<str>" || k=="size" { add(mut o,k,v) }
    if k=="unrestricted" { o.set("hidden",v); o.set("no-ignore",v) }
    if k=="no-hidden" && yes { o.set("hidden","false") }
    if k=="relative-path" && yes { o.set("absolute-path","false") }
    if k=="no-follow" || k=="no-ignore-vcs" || k=="no-ignore-parent" || k=="no-require-git" {
        let pos = str.strip_prefix(k,"no-")
        if yes { o.set(pos,"false") } else { o.set(pos,"true") }
    }
    if k=="glob" || k=="fixed-strings" || k=="exact" || k=="regex" {
        if yes { o.set("kind",k) } else if o.get("kind")==k { o.set("kind","") }
    }
    if k=="ignore-case" || k=="case-sensitive" {
        if yes { o.set("case",k) } else if o.get("case")==k { o.set("case","") }
    }
    if k=="one-result" && yes { o.set("cap","1"); o.set("capped","false") }
    if k=="max-results" { o.set("cap",v); o.set("capped","true") }
    o.set(k,v)
    0
}
fn missing(k: str,word: str) -> i64 {
    var label = word
    if k=="extension" { label = "--extension <ext>" }
    if k=="exclude" { label = "--exclude <glob>" }
    if k=="size" { label = "--size <size>" }
    if k=="format" { label = "--format <fmt>" }
    fail("a value is required for '"+label+"' but none was supplied")
}
fn flag(s: str) -> bool { str.len(s)>1 && str.starts_with(s,"-") }
pub fn parse(words: StrVec,mut o: Dict,mut roots: StrVec) -> i64 {
    var names = Dict.new(); var values = Dict.new(); var longs = StrVec.new()
    cli.spec(mut names,mut values,mut longs)
    names.set("--strip-cwd-prefix","strip-cwd-prefix"); values.set("strip-cwd-prefix","when")
    o.set("ignore-parent","true"); o.set("ignore-vcs","true"); o.set("require-git","true")
    var after = false
    var i = 0
    while i<words.len() {
        let w = words.get(i); i += 1
        if !after && w=="--" { after = true; continue }
        if after || !flag(w) {
            if !o.contains("pattern") { o.set("pattern",w) } else { roots.push(w) }
            continue
        }
        let long = str.starts_with(w,"--")
        let n = str.len(w)
        var j = 1; var task = 0
        while j<n {
            let first = j; j += 1
            while j<n && (str.byte_at(w,j)&192)==128 { j += 1 }
            var key = "-"+str.slice(w,first,j)
            var inline = false
            if long {
                let eq = str.find(w,"=")
                key = w; j = n
                if eq>=0 { key = str.slice(w,0,eq); j = eq+1; inline = true }
            }
            if key=="--" { return cli.unknown(w,longs) }
            if key=="--completions" {
                var shell = str.slice(w,j,n)
                if !inline { if i==words.len() { return missing(key,key) }; shell = words.get(i) }
                if shell!="bash" && shell!="fish" && shell!="zsh" { return cli.usage("invalid value '"+shell+"' for '--completions': expected bash, zsh or fish") }
                task = 1; break
            }
            if key=="-h" || key=="--help" || key=="--help-all" || key=="-V" || key=="--version" {
                if inline { return cli.usage("unexpected value '"+str.slice(w,j,n)+"' for '"+key+"' found; no more were expected") }
                if task==0 { task = 1; if key=="-V" || key=="--version" { task = 2 } }
                continue
            }
            if key=="--one-result" { return bad() }
            if key=="-x" || key=="-X" || key=="--exec" || key=="--exec-batch" {
                var mode = "each"
                if key=="-X" || key=="--exec-batch" { mode = "batch" }
                if o.contains("exec") && o.get("exec")!=mode { return bad() }
                o.set("exec",mode)
                if j==n && !inline && (i==words.len() || words.get(i)==";") { return bad() }
                var command = StrVec.new()
                if inline || j<n { command.push(str.slice(w,j,n)) }
                while i<words.len() { let arg = words.get(i); i += 1; if arg==";" { break }; command.push(arg) }
                let label = "cmd:"+str.from_i64(count(o,"commands"))+":"
                add(mut o,"commands",label)
                var seen = false
                for a in 0..command.len() {
                    let arg = command.get(a)
                    if template.tokens(arg) {
                        if mode=="batch" && (a==0 || seen) { return bad() }
                        seen = true
                    }
                    add(mut o,label,arg)
                }
                break
            }
            if !names.contains(key) { return cli.unknown(key,longs) }
            let k = names.get(key); let t = values.get(k)
            var v = "true"
            if inline || (!long && t!="" && j<n) {
                v = str.slice(w,j,n); j = n
                if k=="size" && !long && size.parse_size(v)<0 { return bad() }
            } else if k=="hyperlink" { v = "auto" }
            else if k=="strip-cwd-prefix" { v = "always" }
            else if t!="" {
                if i==words.len() { return missing(k,w) }
                v = words.get(i)
                if k!="size" && k!="format" && flag(v) { return missing(k,w) }
                i += 1
            }
            if k!="extension" && !str.is_valid_utf8(v) { return fail("a path, pattern, or ignore file is not UTF-8") }
            let status = apply(mut o,k,v,t)
            if status!=0 { return status }
        }
        if task==1 { io.print(cli.help()); return -1 }
        if task==2 { println("hfd 0.1.0"); return -1 }
    }
    if o.get("case")=="" {
        if on(o,"case-sensitive") { o.set("case","case-sensitive") } else if on(o,"ignore-case") { o.set("case","ignore-case") }
    }
    if o.get("kind")=="" {
        if on(o,"glob") { o.set("kind","glob") } else if on(o,"fixed-strings") { o.set("kind","fixed-strings") }
    }
    if o.contains("exact-depth") {
        if on(o,"prune") { return conflict("prune","exact-depth") }
        if o.contains("min-depth") || o.contains("max-depth") { return bad() }
        o.set("min-depth",o.get("exact-depth")); o.set("max-depth",o.get("exact-depth"))
    }
    if on(o,"exact") && (on(o,"glob") || on(o,"fixed-strings")) { return fail("the argument '--exact' cannot be used with '--glob' or '--fixed-strings'") }
    if on(o,"list-details") && o.contains("format") { return conflict("format","list-details") }
    if on(o,"has-results") { o.set("quiet","true") }
    if on(o,"quiet") && on(o,"capped") { return conflict("quiet","max-results") }
    if on(o,"prune") && o.contains("size") { return conflict("prune","size") }
    if on(o,"list-details") {
        if o.contains("exec") { return conflict("list-details","exec") }
        o.set("exec","batch")
    }
    if o.contains("exec") && (on(o,"quiet") || num(o,"cap",0)>0) { return fail("the argument '--exec' cannot be used with '--quiet' or '--max-results'") }
    if o.contains("batch-size") && o.get("exec")!="batch" { return fail("the argument '--batch-size' requires '--exec-batch'") }
    if o.contains("search-path") && roots.len()>0 { return fail("the argument '--search-path' cannot be used with '[PATH]...'") }
    for j in 0..count(o,"search-path") { roots.push(item(o,"search-path",j)) }
    if roots.len()>0 && o.contains("strip-cwd-prefix") { return fail("the argument '--strip-cwd-prefix' cannot be used with explicit paths") }
    if roots.len()>0 || on(o,"print0") || o.contains("exec") { o.set("keep","true") }
    if roots.len()==0 { roots.push(".") }
    if o.get("strip-cwd-prefix")=="never" { o.set("keep","true") }
    if o.get("strip-cwd-prefix")=="always" { o.set("keep","false") }
    0
}
