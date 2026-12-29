use std.str
use std.collections.{Dict}
use argv
use glob
use regex

pub fn needs_regex(s: str) -> bool {
    for i in 0..str.len(s) { if str.contains("^$.*+?()[]{}|\\",str.slice(s,i,i+1)) { return true } }
    false
}
fn kind(o: Dict,s: str,extra: bool) -> str {
    if o.get("kind")!="" { return o.get("kind") }
    if extra || needs_regex(s) { return "regex" }
    "fixed-strings"
}
fn options(o: Dict) -> str { if argv.on(o,"fold") { return "ip" }; "p" }
pub fn prepare(mut o: Dict,mut re: Vec[i64]) -> i64 {
    let pat = o.get("pattern")
    if o.get("case")=="ignore-case" || (o.get("case")=="" && str.to_lower(pat)==pat) { o.set("fold","true") }
    if !argv.on(o,"full-path") && str.contains(pat,"/") { eprintln("hfd: the pattern holds a path separator, so it can only match a whole path; add -p/--full-path"); return 1 }
    for j in 0..argv.count(o,"and")+1 {
        var s = pat
        if j>0 { s = argv.item(o,"and",j-1) }
        let k = kind(o,s,j>0)
        if j==0 { o.set("engine",k) }
        if !str.is_valid_utf8(s) && (k=="glob" || k=="regex") { return argv.fail("a path, pattern, or ignore file is not UTF-8") }
        if k=="glob" {
            let why = glob.syntax(s)
            if why!="" { eprintln("hfd: error parsing glob '"+s+"': "+why); return 1 }
        }
        if k=="regex" {
            let r = regex.compile(Bytes.from_str(s),options(o))
            if r[3]!=0 { return argv.fail("regex: "+regex.error(r)+" (bytes "+str.from_i64(r[4])+".."+str.from_i64(r[5])+")") }
            if j==0 { for x in r { re.push(x) } }
        }
    }
    0
}
fn simple(k: str,p: str,t: str,mut span: Vec[i64]) -> bool {
    span[0] = 0; span[1] = str.len(t)
    if p=="" { span[1] = 0; return true }
    if k=="glob" { return glob.search(p,t) }
    if k=="exact" { return p==t }
    let i = str.find(t,p)
    span[0] = i; span[1] = i+str.len(p)
    i>=0
}
fn one(o: Dict,k: str,p: str,t: str,re: Vec[i64],mut span: Vec[i64]) -> bool {
    if k=="regex" && p!="" {
        let data = Bytes.from_str(t)
        if !argv.on(o,"paint") { return regex.is_match(re,data,0,data.len()) }
        let hit = regex.find(re,data,0,data.len())
        if hit.len()<2 { return false }
        span[0] = hit[0]; span[1] = hit[1]; return true
    }
    if argv.on(o,"fold") {
        if k!="glob" && p!="" && str.is_valid_utf8(p) {
            for i in 0..str.len(t) {
                if str.byte_at(t,i)>=128 { return regex.folded_literal(Bytes.from_str(p),Bytes.from_str(t),k=="exact",mut span) }
            }
        }
        return simple(k,str.to_lower(p),str.to_lower(t),mut span)
    }
    simple(k,p,t,mut span)
}
pub fn matches(o: Dict,t: str,re: Vec[i64],mut span: Vec[i64]) -> bool {
    for j in 0..argv.count(o,"and") {
        let p = argv.item(o,"and",j)
        let k = kind(o,p,true)
        if k=="regex" {
            let extra = regex.compile(Bytes.from_str(p),options(o))
            if !one(o,k,p,t,extra,mut span) { return false }
        } else if !one(o,k,p,t,re,mut span) { return false }
    }
    one(o,o.get("engine"),o.get("pattern"),t,re,mut span)
}
