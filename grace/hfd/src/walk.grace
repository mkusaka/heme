use std.fs
use std.sys
use std.str
use std.collections.{Dict,StrMap}
use argv
use pattern
use size
use glob
use ignore
use format

pub fn repository(path: str) -> str with fs.Read {
    var p = path
    while p!="" {
        if fs.exists(fs.path_join(p,".git")) { return p }
        let parent = fs.path_parent(p)
        if parent==p { break }
        p = parent
    }
    ""
}
pub fn has_ext(leaf: str,ext: str) -> bool {
    str.len(leaf)>str.len(ext)+1 && str.ends_with(str.to_lower(leaf),"."+str.to_lower(ext))
}
fn filter_entry(o: Dict,leaf: str,path: str,k: str) -> bool with fs.Read {
    var w = o.get("wants")
    let executable = str.contains(w,"x")
    if executable { w = w+"f" }
    let empty = str.contains(w,"e")
    if w!="" && !str.contains(w,k) {
        if !empty || str.contains(w,"f") || str.contains(w,"d") || (k!="f" && k!="d") { return false }
    }
    let n = argv.count(o,"extension")
    var ok = n==0
    for i in 0..n { if has_ext(leaf,argv.item(o,"extension",i)) { ok = true; break } }
    if !ok { return false }
    if executable && sys.find_in_path(path)=="" { return false }
    if empty {
        if k=="d" { if !fs.is_dir(path) || fs.list_dir(path).len()>0 { return false } }
        else if k!="f" || fs.file_size(path)!=0 { return false }
    }
    if o.contains("size") {
        if k!="f" && !(k=="l" && fs.is_file(path)) { return false }
        let len = fs.file_size(path)
        for i in 0..argv.count(o,"size") { if !size.admits(argv.item(o,"size",i),len) { return false } }
    }
    if o.contains("since") || o.contains("until") {
        if !fs.exists(path) { return false }
        let mtime = fs.mtime_sec(path)
        if o.contains("since") && mtime<=argv.num(o,"since",0) { return false }
        if o.contains("until") && mtime>=argv.num(o,"until",0) { return false }
    }
    true
}
pub fn excluded(o: Dict,leaf: str,rel: str,dir: bool) -> bool {
    let n = argv.count(o,"exclude")
    for i in 0..n {
        let v = glob.verdict(argv.item(o,"exclude",n-i-1),rel,leaf,dir,true)
        if v!=0 { return v>0 }
    }
    false
}
pub fn consider(o: Dict,re: Vec[i64],leaf: str,abs: str,path: str,k: str,depth: i64,mut out: Bytes,mut found: i64) -> bool with fs.Read {
    if depth<argv.num(o,"min-depth",1) || !filter_entry(o,leaf,abs,k) { return false }
    var subject = leaf
    if argv.on(o,"full-path") { subject = abs }
    var span: Vec[i64] = Vec.zeroed(2)
    if !pattern.matches(o,subject,re,mut span) { return false }
    found += 1
    if o.contains("exec") {
        out.push_str(str.replace_all(path,"/",o.get_or("path-separator","/"))); out.push(0)
    } else if !argv.on(o,"quiet") {
        var display = path
        if str.starts_with(path,"-") && !argv.on(o,"keep") { display = "./"+path }
        format.record(o,display,abs,k=="d",subject,span,mut out)
    }
    true
}
pub fn stop(o: Dict,found: i64) -> bool {
    let cap = argv.num(o,"cap",0)
    found>0 && (argv.on(o,"quiet") || (cap>0 && found>=cap))
}
fn skip(o: Dict,path: str) -> bool with fs.Read {
    for i in 0..argv.count(o,"ignore-contain") {
        let name = argv.item(o,"ignore-contain",i)
        if name!="" && fs.exists(fs.path_join(path,name)) { return true }
    }
    false
}
fn join(p: str,leaf: str) -> str {
    if p=="" { return leaf }
    if str.ends_with(p,"/") { return p+leaf }
    p+"/"+leaf
}
// Plain leaf searches only need to distinguish traversable directories.
// Keep the general path for link/type filters, formatted output and actions.
fn plain(o: Dict) -> bool {
    !argv.on(o,"follow") && o.get("wants")=="" && !o.contains("extension") && !o.contains("since") && !o.contains("until") && argv.count(o,"size")<=1 && !o.contains("exclude") && !o.contains("ignore-contain") && !argv.on(o,"full-path") && !o.contains("exec") && !argv.on(o,"quiet") && !argv.on(o,"paint") && !o.contains("format") && o.get("hyperlink")!="always" && !o.contains("path-separator") && argv.num(o,"cap",0)==0
}
fn serial(o: Dict,re: Vec[i64],fast: bool,mut memo: StrMap,base: str,display: str,rel: str,depth: i64,prior: i64,mut pats: StrVec,mut data: Vec[i64],mut errors: StrVec,mut out: Bytes,mut found: i64,parents: str) with fs.Read {
    let max = argv.num(o,"max-depth",9223372036854775807)
    if depth>max { return }
    let canon = fs.abs_path(base)
    let chain = parents+canon+"\n"
    let head = ignore.extend_dir(o,base,str.len(join(base,"x"))-1,prior,mut pats,mut data,mut errors)
    let names = fs.list_dir(base)
    var kids = StrVec.new()
    let show = argv.on(o,"hidden")
    let keep = argv.on(o,"keep")
    let prune = argv.on(o,"prune")
    let emit = depth>=argv.num(o,"min-depth",1)
    var end = 10
    if argv.on(o,"print0") { end = 0 }
    var lower = 0; var upper = 9223372036854775807
    let sized = o.contains("size")
    if fast && sized {
        let spec = argv.item(o,"size",0)
        let bytes = size.parse_size(spec)
        if !str.starts_with(spec,"-") { lower = bytes }
        if !str.starts_with(spec,"+") { upper = bytes }
    }
    var span: Vec[i64] = Vec.zeroed(2)
    let prefix = join(display,"")
    let basePrefix = join(base,"")
    let follow = argv.on(o,"follow")
    let classify = o.get("wants")!="" || sized
    let exclusions = argv.count(o,"exclude")>0
    let limited = argv.on(o,"quiet") || argv.num(o,"cap",0)>0
    for i in 0..names.len() {
        let leaf = names.get(i)
        let hidden = !show && str.starts_with(leaf,".")
        if hidden && head<0 { continue }
        let abs = basePrefix+leaf
        if fast {
            let directory = fs.is_dir(abs) && fs.abs_path(abs)==join(canon,leaf)
            let rule = ignore.entry_verdict(abs,leaf,directory,head,pats,data)
            if rule>0 || (hidden && rule==0) { continue }
            var matched = false
            if emit {
                var cached = memo.get_or(leaf,-1)
                if cached<0 {
                    cached = 0
                    if pattern.matches(o,leaf,re,mut span) { cached = 1 }
                    if memo.len()<4096 { memo.insert(leaf,cached) }
                }
                matched = cached==1
                if matched && sized {
                    matched = !directory && fs.is_file(abs)
                    if matched { let n = fs.file_size(abs); matched = n>=lower && n<=upper }
                }
            }
            if matched {
                found += 1
                if !keep && (str.starts_with(prefix,"-") || (prefix=="" && str.starts_with(leaf,"-"))) { out.push_str("./") }
                out.push_str(prefix); out.push_str(leaf)
                if directory { out.push(47) }
                out.push(end)
            }
            if directory && depth<max && !(matched && prune) { kids.push(leaf) }
            continue
        }
        // Type-independent searches need realpath only for descent and loops.
        let targetDir = fs.is_dir(abs)
        var real = ""; var link = false
        if targetDir || classify {
            real = fs.abs_path(abs)
            link = real!=join(canon,leaf) || (!targetDir && !fs.exists(abs))
        }
        var k = "f"
        if link && (!follow || (!targetDir && !fs.exists(abs))) { k = "l" }
        else if targetDir { k = "d" }
        else if classify && !fs.is_file(abs) { k = "other" }
        let dir = k=="d"
        let verdict = ignore.entry_verdict(abs,leaf,dir,head,pats,data)
        if verdict>0 || (hidden && verdict==0) { continue }
        if exclusions && excluded(o,leaf,join(rel,leaf),dir) { continue }
        if dir && skip(o,abs) { continue }
        let path = prefix+leaf
        if dir && link && str.contains(chain,"\n"+real+"\n") {
            if argv.on(o,"show-errors") { eprintln("hfd: File system loop found: "+path+" points to an ancestor") }
            continue
        }
        if k=="other" {
            let wants = o.get("wants")
            if str.contains(wants,"s") || str.contains(wants,"b") || str.contains(wants,"p") || str.contains(wants,"c") {
                eprintln("hfd: cannot distinguish special file kinds: "+path); sys.exit(2)
            }
        }
        let hit = consider(o,re,leaf,abs,path,k,depth,mut out,mut found)
        if limited && stop(o,found) { return }
        if dir && depth<max && !(hit && prune) {
            kids.push(leaf)
        }
    }
    for i in 0..kids.len() {
        let leaf = kids.get(kids.len()-1-i)
        serial(o,re,fast,mut memo,join(base,leaf),join(display,leaf),join(rel,leaf),depth+1,head,mut pats,mut data,mut errors,mut out,mut found,chain)
        if stop(o,found) { return }
    }
}
pub fn root(o: Dict,re: Vec[i64],abs: str,display: str,mut out: Bytes,mut found: i64) with fs.Read {
    if skip(o,abs) { return }
    var pats = StrVec.new(); var data: Vec[i64] = Vec.new(); var errors = StrVec.new()
    let prior = ignore.root_ignore(o,abs,mut pats,mut data,mut errors)
    var memo = StrMap.new()
    serial(o,re,plain(o),mut memo,abs,display,"",1,prior,mut pats,mut data,mut errors,mut out,mut found,"\n")
    if argv.on(o,"show-errors") {
        var prefix = display
        if prefix=="" { prefix = "." }
        for i in 0..errors.len() { eprintln("hfd: "+str.replace_all(errors.get(i),abs+"/",prefix+"/")) }
    }
}
