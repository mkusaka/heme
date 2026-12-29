use std.fs
use std.str
use std.collections.{Dict}
use argv
use index
use walk

pub fn tracked_kind(mode: i64) -> str {
    if (mode&61440)==57344 { return "d" }
    if (mode&61440)==40960 { return "l" }
    "f"
}
pub fn tracked_hidden(rel: str) -> bool { str.starts_with(rel,".") || str.contains(rel,"/.") }
pub fn tracked_depth(rel: str) -> i64 {
    var n = 1
    for i in 0..str.len(rel) { if str.byte_at(rel,i)==47 { n += 1 } }
    n
}
fn excluded(o: Dict,rel: str,dir: bool) -> bool {
    var start = 0
    for j in 0..str.len(rel)+1 {
        if j==str.len(rel) || str.byte_at(rel,j)==47 {
            if walk.excluded(o,str.slice(rel,start,j),str.slice(rel,0,j),dir || j<str.len(rel)) { return true }
            start = j+1
        }
    }
    false
}
pub fn root(o: Dict,re: Vec[i64],repo: str,abs: str,display: str,mut out: Bytes,mut found: i64) -> str with fs.Read {
    if repo=="" { return "not a git repository (no .git directory found above it)" }
    var git = fs.path_join(repo,".git")
    if fs.is_file(git) {
        let line = str.trim(fs.read_text(git))
        if !str.starts_with(line,"gitdir:") { return "the .git file holds no usable git directory" }
        let p = str.trim(str.strip_prefix(line,"gitdir:"))
        git = fs.path_join(repo,p)
        if str.starts_with(p,"/") { git = p }
        if p=="" || !fs.is_dir(git) { return "the .git file holds no usable git directory" }
    }
    let path = fs.path_join(git,"index")
    if !fs.exists(path) { return "" }
    if fs.file_size(path)>268435456 { return "the git index is too large" }
    let b = fs.read_bytes(path)
    var paths = StrVec.new(); var modes: Vec[i64] = Vec.new()
    let why = index.parse(b,mut paths,mut modes)
    if why!="" { return why }
    var prefix = ""
    if repo!=abs { prefix = str.strip_prefix(abs,repo+"/")+"/" }
    for i in 0..paths.len() {
        if walk.stop(o,found) { break }
        let full = paths.get(i)
        if !str.starts_with(full,prefix) { continue }
        let rel = str.strip_prefix(full,prefix)
        let depth = tracked_depth(rel)
        if depth>argv.num(o,"max-depth",9223372036854775807) { continue }
        if !argv.on(o,"hidden") && tracked_hidden(rel) { continue }
        let kind = tracked_kind(modes[i])
        if excluded(o,rel,kind=="d") { continue }
        let leaf = str.slice(rel,str.rfind(rel,"/")+1,str.len(rel))
        var shown = rel
        if display!="" { shown = fs.path_join(display,rel) }
        walk.consider(o,re,leaf,fs.path_join(abs,rel),shown,kind,depth,mut out,mut found)
    }
    ""
}
