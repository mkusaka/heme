use std.str
use std.fs
use std.collections.{Dict}
use argv
use glob
use ignore

pub fn allowed(o: Dict,filters: StrVec,types: Dict,rel: str,leaf: str,dir: bool) -> i64 {
    var g = 0
    var t = 0
    var i = 0
    while i<filters.len() {
        let k = filters.get(i); let v = filters.get(i+1); i += 2
        if k=="type" || k=="type-not" {
            if dir { continue }
            if k=="type" && t==0 { t = -1 }
            let ps = str.split(types.get(v),", ")
            var positive = false; var veto = false
            for j in 0..ps.len() {
                let result = glob.verdict(ps.get(j),leaf,leaf,false,true)
                if result>0 { positive = true }
                if result<0 { veto = true; break }
            }
            if positive && !veto { t = 1; if k=="type-not" { t = -1 } }
        } else if k=="glob" || k=="iglob" || k=="glob-not" {
            var p = v
            if k=="glob-not" { if str.starts_with(v,"!") { p = str.strip_prefix(v,"!") } else { p = "!"+v } }
            if !str.starts_with(p,"!") && !dir && g==0 { g = -2 }
            var ver = 0
            if k=="iglob" || o.contains("glob-case-insensitive") { ver = glob.verdict(str.to_lower(p),str.to_lower(rel),str.to_lower(leaf),dir,true) }
            else { ver = glob.verdict(p,rel,leaf,dir,true) }
            if ver!=0 { g = ver }
        }
    }
    if g<0 || t<0 { return -1 }
    g
}
// Darwin's conventional external volume roots. Canonical names also
// expose crossings through symbolic links when --follow is enabled.
fn volume(path: str) -> str {
    if !str.starts_with(path,"/Volumes/") { return "/" }
    let i = str.find_from(path,"/",9)
    if i<0 { return path }; str.slice(path,0,i)
}
pub fn collect(root: str,o: Dict,filters: StrVec,types: Dict,mut names: StrVec) with fs.Read {
    var dirs = StrVec.new(); dirs.push("")
    var ancestor: Vec[i64] = Vec.new(); ancestor.push(-1)
    var canonical = StrVec.new(); canonical.push(fs.abs_path(root))
    var parents: Vec[i64] = Vec.new()
    var pats = StrVec.new(); var data: Vec[i64] = Vec.new(); var errors = StrVec.new()
    let base = canonical.get(0)
    let baseOffset = str.len(fs.path_join(base,"x"))-1
    var git = fs.exists(fs.path_join(root,".git")) || o.contains("no-require-git")
    var first = -1
    if !o.contains("no-ignore") && !o.contains("no-ignore-parent") {
        for j in 1..str.len(base) {
            if str.byte_at(base,j)!=47 { continue }
            let dir = str.slice(base,0,j)
            if fs.exists(fs.path_join(dir,".git")) { git = true }
            if git && !o.contains("no-ignore-vcs") {
                if !o.contains("no-ignore-exclude") { first = ignore.load(fs.path_join(dir,".git/info/exclude"),j+1,1,first,pats,data,errors) }
                first = ignore.load(fs.path_join(dir,".gitignore"),j+1,2,first,pats,data,errors)
            }
            if !o.contains("no-ignore-dot") { first = ignore.load(fs.path_join(dir,".ignore"),j+1,3,first,pats,data,errors) }
            first = ignore.load(fs.path_join(dir,".rgignore"),j+1,4,first,pats,data,errors)
        }
    }
    var i = 0
    while i<filters.len() {
        if filters.get(i)=="ignore-file" && !o.contains("no-ignore-files") {
            first = ignore.load(filters.get(i+1),baseOffset,5,first,pats,data,errors)
        }
        i += 2
    }
    parents.push(first)
    if git && !o.contains("no-ignore") && !o.contains("no-ignore-vcs") && !o.contains("no-ignore-global") {
        parents[0] = ignore.load(ignore.resolve_global_ignore_env(),baseOffset,0,parents[0],pats,data,errors)
    }
    let depth = argv.number(o,"max-depth",1024)
    let limit = argv.number(o,"size",-1)
    var levels: Vec[i64] = Vec.new(); levels.push(0)
    let hidden = o.contains("hidden"); let follow = o.contains("follow")
    let one = o.contains("one-file-system"); let fold = o.contains("ignore-file-case-insensitive")
    let implicit = o.contains("implicit")
    var j = 0
    while j<dirs.len() {
        let parent = dirs.get(j); let level = levels[j]; var head = parents[j]; j += 1
        if level>=depth { continue }
        let dir = fs.path_join(root,parent)
        var offset = baseOffset+str.len(parent); if parent!="" { offset += 1 }
        if !o.contains("no-ignore") {
            if git && !o.contains("no-ignore-vcs") {
                if !o.contains("no-ignore-exclude") { head = ignore.load(fs.path_join(dir,".git/info/exclude"),offset,1,head,pats,data,errors) }
                head = ignore.load(fs.path_join(dir,".gitignore"),offset,2,head,pats,data,errors)
            }
            if !o.contains("no-ignore-dot") { head = ignore.load(fs.path_join(dir,".ignore"),offset,3,head,pats,data,errors) }
            head = ignore.load(fs.path_join(dir,".rgignore"),offset,4,head,pats,data,errors)
        }
        let entries = fs.list_dir(dir)
        let canon = canonical.get(j-1)
        for k in 0..entries.len() {
            let leaf = entries.get(k)
            let rel = fs.path_join(parent,leaf)
            let path = fs.path_join(root,rel)
            let sub = fs.is_dir(path)
            let ver = allowed(o,filters,types,rel,leaf,sub)
            if ver<0 { continue }
            if ver==0 {
                if !hidden && str.starts_with(leaf,".") { continue }
                if head>=0 && ignore.entry_verdict(fs.path_join(base,rel),leaf,sub,head,pats,data,fold)>0 { continue }
            }
            let resolved = fs.abs_path(path)
            if !follow && resolved!=fs.path_join(canon,leaf) { continue }
            if one && volume(resolved)!=volume(base) { continue }
            if sub {
                var parentId = j-1
                while parentId>=0 && canonical.get(parentId)!=resolved { parentId = ancestor[parentId] }
                if parentId>=0 { continue }
                canonical.push(resolved); ancestor.push(j-1)
                dirs.push(rel); levels.push(level+1); parents.push(head)
            }
            else if fs.is_file(path) && (limit<0 || fs.file_size(path)<=limit) {
                if implicit { names.push(rel) } else { names.push(path) }
            }
        }
    }
}
