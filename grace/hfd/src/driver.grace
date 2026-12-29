use std.sys
use std.fs
use std.str
use std.collections.{Dict}
use argv
use pattern
use walk
use tracked
use exec
use owner
use changed
use std.cli

pub fn run_raw_words(words: StrVec,mut out: Bytes) -> i64 with fs.Read {
    search(words,true,mut out)
}
fn search(words: StrVec,capture: bool,mut out: Bytes) -> i64 with fs.Read {
    var o = Dict.new(); var roots = StrVec.new()
    let code = argv.parse(words,mut o,mut roots)
    if code<0 { return 0 }
    if code!=0 { return code }
    for j in 0..argv.count(o,"ignore-file") {
        let f = argv.item(o,"ignore-file",j)
        if fs.is_dir(f) { eprintln("hfd: "+f+": Is a directory") }
        if !fs.exists(f) { eprintln("hfd: "+f+": No such file or directory") }
    }
    if owner.owner_of(mut o)!=0 { return 2 }
    if argv.on(o,"one-file-system") && !argv.on(o,"tracked") { return argv.fail("--one-file-system requires unavailable device IDs") }
    if argv.on(o,"list-details") { return argv.fail("--list-details requires unavailable stat fields") }
    let base = o.get_or("base-directory",".")
    if !fs.is_dir(base) {
        var why = "No such file or directory"
        if fs.exists(base) { why = "not a directory" }
        eprintln("hfd: --base-directory '"+base+"': "+why); return 1
    }
    if !changed.resolve(mut o) { return 1 }
    let force = sys.env("FORCE_COLOR"); let clicolor = sys.env("CLICOLOR_FORCE")
    let auto = (force!="" && force!="0") || (clicolor!="" && clicolor!="0") || cli.is_tty()
    if o.get("color")=="always" || (o.get("color")!="never" && auto && sys.env("NO_COLOR")=="") { o.set("paint","true") }
    var re: Vec[i64] = Vec.new()
    let status = pattern.prepare(mut o,mut re)
    if status!=0 { return status }
    var found = 0; var good = 0
    for i in 0..roots.len() {
        let root = roots.get(i)
        var path = root
        if !str.starts_with(root,"/") && base!="." { path = fs.path_join(base,root) }
        if !fs.exists(path) { eprintln("hfd: "+root+": No such file or directory"); continue }
        if !fs.is_dir(path) {
            if argv.on(o,"tracked") { eprintln("hfd: "+root+": not a directory (--tracked lists the files under a directory)") }
            else { eprintln("hfd: "+root+": is not a directory") }
            continue
        }
        let abs = fs.abs_path(path)
        var display = root
        if root=="." && !argv.on(o,"keep") { display = "" }
        if argv.on(o,"absolute-path") { display = abs }
        let repo = walk.repository(abs)
        if repo!="" { o.set("repo","true") } else { o.set("repo","false") }
        if argv.on(o,"tracked") {
            let why = tracked.root(o,re,repo,abs,display,mut out,mut found)
            if why!="" { eprintln("hfd: "+root+": "+why); continue }
            good += 1; continue
        }
        good += 1
        if !walk.stop(o,found) { walk.root(o,re,abs,display,mut out,mut found) }
    }
    if o.contains("exec") && found>0 {
        let paths = exec.split_paths(out); out.set_len(0)
        let original = sys.cwd()
        if !sys.chdir(base) { return argv.fail("cannot enter base directory") }
        let result = exec.execute(o,paths,capture,mut out)
        if !sys.chdir(original) { return argv.fail("cannot restore working directory") }
        return result
    }
    if good==0 || (argv.on(o,"quiet") && found==0) { return 1 }
    0
}
pub fn run() -> i64 with fs.Read + fs.Write {
    var words = StrVec.new()
    for i in 1..sys.argc() { words.push(sys.arg(i)) }
    var out = Bytes.with_capacity(65536)
    let code = search(words,false,mut out)
    if out.len()>0 && !fs.write_bytes("/dev/stdout",out) { return 1 }
    code
}
