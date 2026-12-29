use std.sys
use argv
use std.fs
use std.str
use lang
use workers
use report

fn stat_error(path: str) -> str with fs.Read {
    if str.len(path)>=1024 { return "File name too long" }
    for j in 1..str.len(path) {
        if str.byte_at(path,j)==47 && fs.is_file(str.slice(path,0,j)) { return "Not a directory" }
    }
    "No such file or directory"
}

pub fn execute(roots: StrVec,excludes: StrVec,opts: Vec[i64],mut out: Bytes) -> i64 with fs.Read {
    var valid = StrVec.new()
    var code = 0
    for i in 0..roots.len() {
        let root = roots.get(i)
        if fs.exists(root) { valid.push(root) } else {
            eprintln("hloc: "+argv.display_safe(root)+": "+stat_error(root))
            code = 2
        }
    }
    if valid.len()==0 && opts[7]==0 { return 2 }
    var rows: Vec[i64] = Vec.zeroed(280)
    var names = StrVec.new()
    for i in 0..39 { names.push(lang.name(i)) }
    names.push("Total")
    var errors = StrVec.new()
    for j in 0..valid.len() {
        let root = valid.get(j)
        if fs.is_dir(root) { workers.walk_root(root,roots.len()==1,opts,excludes,rows,names,errors) }
        else if fs.is_file(root) {
            let leaf = str.slice(root,str.rfind(root,"/")+1,str.len(root))
            let id = workers.pick_bytes(leaf,opts[4])
            if id>=0 { workers.count_root_file(root,root,id,opts[6]!=0,rows,names,errors) }
        }
    }
    errors.sort()
    for i in 0..errors.len() { eprintln("hloc: "+errors.get(i)); code = 2 }
    report.render(out,rows,names,opts)
    code
}
pub fn run() -> i64 with fs.Read + fs.Write {
    var words = StrVec.new()
    for i in 0..sys.argc() { words.push(sys.arg(i)) }
    var roots = StrVec.new()
    var excludes = StrVec.new()
    var opts: Vec[i64] = Vec.zeroed(9)
    let status = argv.parse_args_bytes(words,roots,excludes,opts)
    if status>=0 { return status }
    var out = Bytes.with_capacity(4096)
    let code = execute(roots,excludes,opts,out)
    if out.len()>0 && !fs.write_bytes("/dev/stdout",out) { return 2 }
    code
}
