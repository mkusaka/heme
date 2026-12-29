use std.fs
use std.str
use argv
use lang
use scan
use report
use ignore
use glob

pub fn pick_bytes(leaf: str,mask: i64) -> i64 {
    let id = lang.detect_lang(leaf)
    if id<0 || (mask&(1<<id))==0 { return -1 }
    id
}
pub fn count_root_file(path: str,label: str,id: i64,files: bool,mut rows: Vec[i64],mut names: StrVec,mut errors: StrVec) with fs.Read {
    let d = fs.read_bytes(path)
    if d.len()==0 && fs.file_size(path)>0 { errors.push(argv.display_safe(path)+": Permission denied"); return }
    var c: Vec[i64] = Vec.zeroed(6)
    if scan.count_bytes(d,id,c) {
        if files { report.record_counts(rows,names,id,c,argv.display_safe(label)) }
        else { report.record_counts(rows,names,id,c,"") }
    }
}
fn excluded(excludes: StrVec,rel: str,leaf: str,dir: bool) -> i64 {
    var j = excludes.len()
    while j>0 {
        j -= 1
        let v = glob.verdict(excludes.get(j),rel,leaf,dir,true)
        if v!=0 { return v }
    }
    0
}
// Compare each child's resolved path against its resolved parent plus the
// original directory entry. Roots themselves are deliberately followed.
pub fn walk_root(root: str,relative: bool,opts: Vec[i64],excludes: StrVec,mut rows: Vec[i64],mut names: StrVec,mut errors: StrVec) with fs.Read {
    let base = fs.abs_path(root)
    var pats = StrVec.new()
    var data: Vec[i64] = Vec.new()
    var dirs = StrVec.new()
    var parents: Vec[i64] = Vec.new()
    var prior = -1
    if opts[2]==0 { prior = ignore.root_ignore(base,pats,data,errors) }
    dirs.push(""); parents.push(prior)
    var j = 0
    while j<dirs.len() {
        let parent = dirs.get(j)
        let dir = fs.path_join(root,parent)
        let canon = fs.path_join(base,parent)
        var head = parents[j]; j += 1
        if opts[2]==0 { head = ignore.extend_dir(dir,str.len(fs.path_join(canon,"x"))-1,head,pats,data,errors) }
        let entries = fs.list_dir(dir)
        for k in 0..entries.len() {
            let leaf = entries.get(k)
            let path = fs.path_join(dir,leaf)
            let sub = fs.is_dir(path)
            let id = pick_bytes(leaf,opts[4])
            if !sub && (id<0 || !fs.is_file(path)) { continue }
            let rel = fs.path_join(parent,leaf)
            let full = fs.path_join(canon,leaf)
            let ex = excluded(excludes,rel,leaf,sub)
            if ex>0 { continue }
            var ver = 0
            if ex==0 || leaf==".git" { ver = ignore.entry_verdict(full,leaf,sub,head,pats,data) }
            if leaf==".git" && ver!=-1 { continue }
            if ver>0 || (str.starts_with(leaf,".") && opts[1]==0 && ex==0 && ver==0) { continue }
            if fs.abs_path(path)!=full { continue }
            if sub { dirs.push(rel); parents.push(head) }
            else if relative { count_root_file(path,rel,id,opts[6]!=0,rows,names,errors) }
            else { count_root_file(path,path,id,opts[6]!=0,rows,names,errors) }
        }
    }
}
