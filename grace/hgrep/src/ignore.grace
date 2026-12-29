use std.str
use std.fs
use std.sys
use glob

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
// index, source tier and prefix length within the canonical full path.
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
        data.push(head); data.push(tier); data.push(offset)
        head = pats.len(); pats.push(p)
    }
    if bad && tier>0 { errors.push(path+": could not be read") }
    head
}
pub fn extend_dir(dir: str,offset: i64,prior: i64,mut pats: StrVec,mut data: Vec[i64],mut errors: StrVec) -> i64 with fs.Read {
    var head = prior
    if fs.exists(fs.path_join(dir,".git")) {
        data.push(head); data.push(-1); data.push(0); head = pats.len(); pats.push("")
        head = load(git_exclude(dir),offset,1,head,pats,data,errors)
    }
    head = load(fs.path_join(dir,".gitignore"),offset,2,head,pats,data,errors)
    head = load(fs.path_join(dir,".ignore"),offset,3,head,pats,data,errors)
    load(fs.path_join(dir,".rgignore"),offset,4,head,pats,data,errors)
}
pub fn root_ignore(canon: str,mut pats: StrVec,mut data: Vec[i64],mut errors: StrVec) -> i64 with fs.Read {
    var head = load(resolve_global_ignore_env(),str.len(fs.path_join(canon,"x"))-1,0,-1,pats,data,errors)
    for j in 0..str.len(canon) {
        if str.byte_at(canon,j)!=47 { continue }
        if j==0 { head = extend_dir("/",1,head,pats,data,errors) }
        else { head = extend_dir(str.slice(canon,0,j),j+1,head,pats,data,errors) }
    }
    head
}
pub fn entry_verdict(full: str,leaf: str,dir: bool,head: i64,pats: StrVec,data: Vec[i64],fold: bool) -> i64 {
    var j = head
    var rank = -1
    var result = 0
    var crossed = false
    while j>=0 {
        let tier = data[3*j+1]
        if tier<0 { crossed = true }
        else if tier>rank && !(crossed && (tier==1 || tier==2)) {
            let p = pats.get(j)
            let rel = str.slice(full,data[3*j+2],str.len(full))
            var v = 0
            if fold { v = glob.verdict(str.to_lower(p),str.to_lower(rel),str.to_lower(leaf),dir,true) }
            else { v = glob.verdict(p,rel,leaf,dir,true) }
            if v!=0 { rank = tier; result = v; if rank==5 { break } }
        }
        j = data[3*j]
    }
    result
}
