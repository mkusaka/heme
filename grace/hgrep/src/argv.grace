use std.str
use std.sys
use std.fs
use std.collections.{Dict}
use spec
use raw
use cli

pub fn fault(msg: str) { eprintln("hgrep: "+msg); sys.exit(2) }
pub fn number(o: Dict,k: str,defaultValue: i64) -> i64 { str.parse_i64_or(o.get(k),defaultValue) }
fn among(name: str,list: str) -> bool { str.contains(" "+list+" "," "+name+" ") }
pub fn stdin_bytes() -> Bytes {
    var data = Bytes.with_capacity(4096)
    while !sys.stdin_eof() {
        let s = sys.read_stdin_bytes(1)
        if !sys.stdin_eof() { data.push(str.byte_at(s,0)) }
    }
    data
}
fn patterns(path: str,mut pats: StrVec) with fs.Read {
    var t = ""
    if path=="-" { t = sys.read_stdin_all() } else {
        if !fs.exists(path) { fault(raw.display_safe(path)+": No such file or directory") }
        t = fs.read_text(path)
    }
    if !str.is_valid_utf8(t) { fault(path+": found invalid UTF-8 in pattern") }
    let lines = str.lines(t)
    for i in 0..lines.len() { pats.push(lines.get(i)) }
}
fn apply_flag(mut o: Dict,k: str,v: str,key: str,mut pats: StrVec,mut filters: StrVec,mut types: Dict) with fs.Read {
    if k=="help" || k=="version" {
        println("hgrep 0.1.0")
        if k=="help" { println(spec.help()) }
        sys.exit(0)
    }
    if among(k,"threads after-context before-context context max-count max-depth maxdepth max-columns") {
        if str.len(v)>20 || (str.len(v)==20 && str.cmp(v,"18446744073709551615")>0) { fault("invalid number '"+v+"' for '"+key+"': number too large") }
        if str.parse_i64_or(v,-1)<0 { fault("invalid number '"+v+"' for '"+key+"'") }
    }
    if k=="color" && !among(v,"never always auto ansi") { fault("invalid color '"+v+"' (expected never, always, auto, or ansi)") }
    if k=="engine" && !among(v,"auto default pcre2") { fault("error parsing flag --engine: unrecognized regex engine '"+v+"'") }
    if k=="sort" || k=="sortr" {
        if !among(v,"none path accessed created modified") { fault("invalid sort '"+v+"' (expected none, path, modified, accessed, or created)") }
        o.remove("sortr"); o.set("sort",v)
    }
    if k=="sort-files" { o.set("sort","path"); o.remove("sortr") }
    if k=="no-sort-files" { o.remove("sort"); o.remove("sortr") }
    if k=="regexp" { pats.push(v) }
    if k=="file" {
        let slot = number(o,"sources",0)
        o.set("source"+str.from_i64(slot),v); o.set("sources",str.from_i64(slot+1))
    }
    if k=="maxdepth" { o.set("max-depth",v) }
    if k=="colors" { cli.colors(o,v) }
    if k=="completions" {
        if !among(v,"bash zsh fish") { fault("invalid value '"+v+"' for '--completions': expected bash, zsh or fish") }
        println("hgrep 0.1.0"); println(spec.help()); sys.exit(0)
    }
    if k=="hyperlink-format" && !among(v,"none default kitty vscode vscode-insiders grep+ file") && !str.starts_with(v,"file://") { fault("invalid hyperlink format '"+v+"' (expected none or default)") }
    if k=="path-separator" {
        let sep = cli.unescape_field_sep(v)
        if sep.len()>1 { fault("error parsing flag --path-separator: A path separator must be exactly one byte, but the given separator is "+str.from_i64(sep.len())+" bytes: "+v) }
        if sep.len()==1 && sep[0]>=128 { fault("error parsing flag --path-separator: a separator byte at or above \\x80 is not valid UTF-8") }
    }
    if k=="max-filesize" {
        if v=="" { fault("error parsing flag --max-filesize: invalid empty size") }
        var size = v
        var scale = 1
        if str.len(v)>0 {
            let last = str.to_upper(str.slice(v,str.len(v)-1,str.len(v)))
            if last=="K" { scale = 1024 } else if last=="M" { scale = 1048576 } else if last=="G" { scale = 1073741824 }
            if scale>1 { size = str.slice(v,0,str.len(v)-1) }
        }
        let n = str.parse_i64_or(size,-1)
        if n<0 { fault("error parsing flag --max-filesize: invalid size '"+v+"'") }
        if n>9223372036854775807/scale { fault("error parsing flag --max-filesize: size '"+v+"' too large") }
        o.set("size",str.from_i64(n*scale))
    }
    if k=="type-clear" { types.remove(v) }
    if k=="type-add" {
        let a = str.find(v,":")
        if a<=0 { fault("invalid definition '"+v+"' (format is type:glob, e.g., html:*.html)") }
        let name = str.slice(v,0,a)
        var val = str.slice(v,a+1,str.len(v))
        if str.starts_with(val,"include:") {
            let refs = str.split(str.strip_prefix(val,"include:"),",")
            var defs = StrVec.new()
            for j in 0..refs.len() {
                let refname = refs.get(j)
                if !types.contains(refname) { fault("unrecognized file type: "+refname) }
                defs.push(types.get(refname))
            }
            val = defs.join(", ")
        }
        if types.contains(name) { val = types.get(name)+", "+val }
        types.set(name,val)
    }
    if among(k,"glob glob-not iglob") { cli.validate_glob(v); if v=="" || v=="/" { return } }
    if among(k,"glob glob-not iglob type type-not ignore-file") { filters.push(k); filters.push(v) }
    if k=="unrestricted" {
        let level = number(o,"level",0)+1
        o.set("level",str.from_i64(level)); o.set("no-ignore","1")
        if level>=2 { o.set("hidden","1") }
        if level>=3 { o.set("binary","1") }
    }
    if k=="pretty" { o.set("color","always"); o.set("line-number","1"); o.set("heading","1") }
    if k=="passthru" { o.remove("context"); o.remove("before-context"); o.remove("after-context") }
    if among(k,"context before-context after-context") { o.remove("passthru") }
    if k=="pretty" { o.remove("no-heading"); o.remove("no-line-number") }
    if k=="pcre2" { o.set("engine","pcre2") }
    if k=="no-pcre2" { o.set("engine","default") }
    if k=="auto-hybrid-regex" { o.set("engine","auto") }
    if k=="no-pcre2-unicode" { o.set("no-unicode","1") }
    if k=="pcre2-unicode" || k=="unicode" { o.remove("no-unicode") }
    if k=="with-filename" { o.remove("no-filename") }
    if k=="no-filename" { o.remove("with-filename") }
    if k=="text" { o.remove("binary") }
    if k=="binary" { o.remove("text") }
    if k=="word-regexp" { o.remove("line-regexp") }
    if k=="line-regexp" { o.remove("word-regexp") }
    if k=="crlf" { o.remove("null-data") }
    if k=="null-data" { o.remove("crlf") }
    if among(k,"ignore-case smart-case case-sensitive") { o.set("case",k) }
    if k=="files" { o.remove("json"); o.remove("mode") }
    if k=="json" { o.remove("files"); o.remove("mode") }
    if among(k,"files-with-matches files-without-match count count-matches") { o.remove("json"); o.remove("files"); o.set("mode",k) }
    if str.starts_with(k,"no-") { o.remove(str.strip_prefix(k,"no-")) } else { o.remove("no-"+k) }
    o.set(k,v)
}
pub fn parse_argv_bytes(mut o: Dict,mut pats: StrVec,mut roots: StrVec,mut filters: StrVec,mut types: Dict) with fs.Read {
    var words = StrVec.new()
    var flags = Dict.new(); spec.flags(flags)
    cli.config(words,flags)
    parse_words(words,o,pats,roots,filters,types)
}
pub fn parse_words(words: StrVec,mut o: Dict,mut pats: StrVec,mut roots: StrVec,mut filters: StrVec,mut types: Dict) with fs.Read {
    var flags = Dict.new(); spec.flags(flags)
    flags.set("--completions","=completions")
    o.set("matchbold","1"); o.set("matchfg","31"); o.set("linefg","32"); o.set("pathfg","35")
    var i = 1
    var positional = false
    var pos = StrVec.new()
    while i<words.len() {
        let arg = words.get(i); i += 1
        if positional || arg=="-" || !str.starts_with(arg,"-") { pos.push(arg); continue }
        if arg=="--" { positional = true; continue }
        let long = str.starts_with(arg,"--")
        var j = 1
        let n = str.len(arg)
        while j<n {
            var key = ""
            if long {
                j = str.find(arg,"="); if j<0 { j = n }
                key = str.slice(arg,0,j)
            } else { key = "-"+str.slice(arg,j,j+1); j += 1 }
            if !str.is_valid_utf8(key) && !raw.valid(words,i-1) { sys.exit(2) }
            let desc = flags.get(key)
            if desc=="" { fault("unrecognized flag '"+key+"'") }
            let k = str.strip_prefix(desc,"=")
            var v = "1"
            if desc!=k {
                if j<n {
                    if str.byte_at(arg,j)==61 { j += 1 }
                    v = str.slice(arg,j,n); j = n
                } else {
                    if i>=words.len() { fault("flag '"+key+"' requires a value") }
                    v = words.get(i); i += 1
                }
            } else if long && j<n { fault("unexpected value '"+str.slice(arg,j+1,n)+"' for '"+key+"' found; no more were expected") }
            if !str.is_valid_utf8(v) && !among(k,"regexp file ignore-file") {
                if k=="replace" { fault("error parsing flag -r: replacement value is not valid UTF-8") }
                if !raw.valid(words,i-1) { sys.exit(2) }
            }
            apply_flag(o,k,v,key,pats,filters,types)
        }
    }
    if o.contains("type-list") {
        var names = types.keys(); names.sort()
        for a in 0..names.len() { let name = names.get(a); println(name+": "+types.get(name)) }
        sys.exit(0)
    }
    var j = 0
    while j<filters.len() {
        let k = filters.get(j); let v = filters.get(j+1); j += 2
        if k=="type" || k=="type-not" {
            if v=="all" && !types.contains(v) {
                let names = types.keys(); var defs = StrVec.new()
                for x in 0..names.len() { defs.push(types.get(names.get(x))) }
                types.set(v,defs.join(", "))
            }
            if !types.contains(v) { fault("unrecognized file type: "+v) }
        }
        if k=="ignore-file" && (o.contains("files") || pos.len()>1 || pats.len()>0 && pos.len()>0) && !o.contains("no-ignore-files") && !fs.exists(v) { eprintln("hgrep: "+v+": No such file or directory") }
    }
    if o.contains("json") { o.remove("files") }
    if o.contains("vimgrep") {
        o.remove("heading")
        if !o.contains("no-filename") { o.set("with-filename","1") }
        if !o.contains("no-column") { o.set("column","1") }
    }
    if (o.contains("column") || o.contains("vimgrep")) && !o.contains("no-line-number") { o.set("line-number","1") }
    if o.get("sort")=="accessed" || o.get("sort")=="created" { fault("sorting by "+o.get("sort")+" time is unavailable") }
    for source in 0..number(o,"sources",0) { patterns(o.get("source"+str.from_i64(source)),pats) }
    var start = 0
    if !o.contains("files") && !o.contains("file") && pats.len()==0 {
        if pos.len()==0 { eprintln("usage: hgrep [OPTIONS] PATTERN [PATH ...]"); sys.exit(2) }
        pats.push(pos.get(0)); start = 1
    }
    for a in start..pos.len() { roots.push(pos.get(a)) }
    if roots.len()==0 { if o.contains("files") { roots.push("."); o.set("implicit","1") } else { roots.push("-") } }
}
