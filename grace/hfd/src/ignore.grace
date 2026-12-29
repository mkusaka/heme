use std.str
use std.fs
use std.sys
use glob
use std.collections.{Dict}
use argv

pub fn resolve_global_ignore_env() -> str with fs.Read {
    var home = sys.env("HOME")
    if home=="" { home = sys.env("USERPROFILE") }
    let cfg = fs.path_join(home,".gitconfig")
    if home!="" && fs.is_file(cfg) {
        let lines = fs.read_lines(cfg)
        var core = false
        var found = StrVec.new()
        for j in 0..lines.len() {
            let s = str.trim(lines.get(j))
            var start = 0
            if str.starts_with(s,"[") {
                start = str.find(s,"]")+1
                if start<2 { continue }
                core = str.to_lower(str.trim(str.slice(s,1,start-1)))=="core"
            }
            let eq = str.find(s,"=")
            if !core || eq<=start || str.to_lower(str.trim(str.slice(s,start,eq)))!="excludesfile" { continue }
            let v = str.trim(str.slice(s,eq+1,str.len(s)))
            var out = StringBuilder.new()
            var quoted = false
            var escaped = false
            for i in 0..str.len(v) {
                let b = str.byte_at(v,i)
                if escaped { out.push_byte(b); escaped = false }
                else if b==92 { escaped = true }
                else if b==34 { quoted = !quoted }
                else if !quoted && (b==35 || b==59) { break }
                else { out.push_byte(b) }
            }
            let path = str.trim(out.finish())
            if str.starts_with(path,"~/") { found.push(home+str.slice(path,1,str.len(path))) }
            else if path!="" { found.push(path) }
        }
        if found.len()>0 { return found.get(found.len()-1) }
    }
    let xdg = sys.env("XDG_CONFIG_HOME")
    if xdg!="" { return fs.path_join(xdg,"git/ignore") }
    if home!="" { return fs.path_join(home,".config/git/ignore") }
    ""
}
fn git_exclude(dir: str) -> str with fs.Read {
    let git = fs.path_join(dir,".git")
    if fs.is_dir(git) { return git+"/info/exclude" }
    if fs.is_file(git) {
        let s = str.trim(fs.read_text(git))
        if str.starts_with(s,"gitdir:") {
            let path = fs.path_join(dir,str.trim(str.slice(s,7,str.len(s))))
            if fs.is_file(path+"/commondir") { return fs.path_join(path,str.trim(fs.read_text(path+"/commondir")))+"/info/exclude" }
            return path+"/info/exclude"
        }
    }
    ""
}
// Persistent rule chains share ancestor entries. Each rule stores its prior
// index, source tier, prefix length and a compiled leaf test. Keep all
// anchored, escaped, negated and compound globs on the full matcher.
fn leaf_test(p: str) -> i64 {
    var suffix = 0
    if str.starts_with(p,"*") { suffix = 1 }
    for i in suffix..str.len(p) {
        if str.contains("/!*?[{\\",str.slice(p,i,i+1)) { return 0 }
    }
    1+suffix
}
// A literal final byte is necessary even for path globs. A trailing
// slash instead means directory-only. Escapes and alternation stay opaque.
fn gate(p: str) -> i64 {
    if str.ends_with(p,"/") { return -1 }
    if str.contains(p,"\\") || str.contains(p,"{") { return 0 }
    let x = str.byte_at(p,str.len(p)-1)
    if x==42 || x==63 || x==93 { return 0 }
    x
}
pub fn load(path: str,offset: i64,tier: i64,prior: i64,mut pats: StrVec,mut data: Vec[i64],mut errors: StrVec) -> i64 with fs.Read {
    if path=="" || !fs.is_file(path) { return prior }
    let d = fs.read_bytes(path)
    var head = prior
    var i = 0
    var bad = false
    if d.len()>=3 && d[0]==239 && d[1]==187 && d[2]==191 { i = 3 }
    while i<d.len() {
        var end = d.find_byte(10,i)
        if end<0 { end = d.len() }
        let lo = i; i = end+1
        if end>lo && d[end-1]==13 { end -= 1 }
        while end>lo && d[end-1]==32 {
            var k = end-1
            while k>lo && d[k-1]==92 { k -= 1 }
            if (end-1-k)%2!=0 { break }
            end -= 1
        }
        let p = d.slice_str(lo,end-lo)
        if !str.is_valid_utf8(p) { bad = true; continue }
        if p=="" || str.starts_with(p,"#") { continue }
        let mode = leaf_test(p)
        data.push(head); data.push(tier); data.push(offset); data.push(mode); data.push(gate(p))
        head = pats.len()
        if mode==2 { pats.push(str.slice(p,1,str.len(p))) } else { pats.push(p) }
    }
    if bad && tier>0 { errors.push(path+" could not be read") }
    head
}
fn repository_marker(dir: str,prior: i64,data: Vec[i64]) -> bool with fs.Read {
    var j = prior
    while j>=0 { if data[5*j+1]<0 { return true }; j = data[5*j] }
    fs.exists(fs.path_join(dir,".git"))
}
pub fn extend_dir(o: Dict,dir: str,offset: i64,prior: i64,mut pats: StrVec,mut data: Vec[i64],mut errors: StrVec) -> i64 with fs.Read {
    var head = prior
    if argv.on(o,"no-ignore") { return head }
    if argv.on(o,"ignore-vcs") && fs.exists(fs.path_join(dir,".git")) {
        data.push(head); data.push(-1); data.push(0); data.push(0); data.push(0); head = pats.len(); pats.push("")
        head = load(git_exclude(dir),offset,1,head,pats,data,errors)
    }
    if argv.on(o,"ignore-vcs") && (argv.on(o,"repo") || !argv.on(o,"require-git") || repository_marker(dir,prior,data)) { head = load(fs.path_join(dir,".gitignore"),offset,2,head,pats,data,errors) }
    head = load(fs.path_join(dir,".ignore"),offset,3,head,pats,data,errors)
    load(fs.path_join(dir,".fdignore"),offset,4,head,pats,data,errors)
}
pub fn root_ignore(o: Dict,canon: str,mut pats: StrVec,mut data: Vec[i64],mut errors: StrVec) -> i64 with fs.Read {
    var head = -1
    let off = str.len(fs.path_join(canon,"x"))-1
    let base = fs.path_join(fs.abs_path(o.get_or("base-directory",".")),"x")
    var anchor = off
    if str.starts_with(canon,str.slice(base,0,str.len(base)-1)) { anchor = str.len(base)-1 }
    for j in 0..argv.count(o,"ignore-file") { head = load(argv.item(o,"ignore-file",j),anchor,0,head,pats,data,errors) }
    if argv.on(o,"no-ignore") { return head }
    if argv.on(o,"ignore-vcs") { head = load(resolve_global_ignore_env(),off,0,head,pats,data,errors) }
    if !argv.on(o,"ignore-parent") { return head }
    for j in 0..str.len(canon) {
        if str.byte_at(canon,j)!=47 { continue }
        if j==0 { head = extend_dir(o,"/",1,head,pats,data,errors) }
        else { head = extend_dir(o,str.slice(canon,0,j),j+1,head,pats,data,errors) }
    }
    head
}
pub fn entry_verdict(full: str,leaf: str,dir: bool,head: i64,pats: StrVec,data: Vec[i64]) -> i64 {
    var j = head
    var rank = -1
    var result = 0
    var crossed = false
    let last = str.byte_at(leaf,str.len(leaf)-1)
    while j>=0 {
        let tier = data[5*j+1]
        if tier<0 { crossed = true }
        else if tier>rank && !(crossed && (tier==1 || tier==2)) {
            let guardByte = data[5*j+4]
            if (guardByte<0 && !dir) || (guardByte>0 && guardByte!=last) { j = data[5*j]; continue }
            let mode = data[5*j+3]
            let p = pats.get(j)
            var v = 0
            if mode==1 { if leaf==p { v = 1 } }
            else if mode==2 { if str.ends_with(leaf,p) { v = 1 } }
            else {
                let rel = str.slice(full,data[5*j+2],str.len(full))
                v = glob.verdict(p,rel,leaf,dir,true)
            }
            if v!=0 { rank = tier; result = v; if rank==4 { break } }
        }
        j = data[5*j]
    }
    result
}
