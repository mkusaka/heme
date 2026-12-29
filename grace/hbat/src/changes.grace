use std.fs
use std.sys
use std.str
use options

const LIMIT: i64 = 4194304

// Negative results distinguish malformed fields (-1) from u64 overflow (-2).
fn field(b: Bytes,mut at: i64) -> i64 {
    let start=at
    while at<b.len() && b[at]>=48 && b[at]<=57 { at+=1 }
    if start==at { return -1 }
    let n=options.number(b.slice_str(start,at-start))
    if n<0 { return -2 }
    n
}
fn count(b: Bytes,mut at: i64) -> i64 {
    if at==b.len() || b[at]!=44 { return 1 }
    at+=1
    field(b,mut at)
}
// One-based marks: 1 added, 2 modified, 3 removed below, 4 removed above.
fn apply_hunk(b: Bytes,from: i64,end: i64,mut marks: Vec[i64]) -> bool {
    var i=from
    let old=field(b,mut i)
    if old<0 { return old == -1 }
    let removed=count(b,mut i)
    if removed<0 { return removed == -1 }
    if i+2>end || b[i]!=32 || b[i+1]!=43 { return true }
    i+=2
    var line=field(b,mut i)
    if line<0 { return line == -1 }
    var n=count(b,mut i)
    if n<0 { return n == -1 }
    if i+3>end || b.slice_str(i,3)!=" @@" || (i+3<end && b[i+3]!=32) { return true }
    var kind=if removed==0 { 1 } else { 2 }
    if n==0 {
        if removed==0 { return line<=LIMIT }
        kind=3; n=1
        if line==0 { line=1; kind=4 }
    }
    if line==0 || line>LIMIT || n>LIMIT-line+1 { return false }
    let stop=line+n
    while marks.len()<stop { marks.push(0) }
    for j in line..stop { marks[j]=kind }
    true
}
pub fn parse_git_changes(diff: str,mut marks: Vec[i64]) {
    if str.len(diff)>LIMIT { return }
    let b=Bytes.from_str(diff)
    var at=0
    while at<b.len() {
        let nl=b.find_byte(10,at)
        var end=if nl<0 { b.len() } else { nl }
        if end>at && b[end-1]==13 { end-=1 }
        if end-at>=4 && b[at]==64 && b.slice_str(at,4)=="@@ -" {
            if !apply_hunk(b,at+4,end,mut marks) { marks.clear(); return }
        }
        if nl<0 { break }
        at=nl+1
    }
}
fn repository(dir: str) -> bool with fs.Read {
    var here=fs.abs_path(dir)
    for depth in 0..64 {
        if fs.exists(fs.path_join(here,".git")) { return true }
        let parent=fs.path_parent(here)
        if parent==here || parent=="" { break }
        here=parent
    }
    false
}
pub fn compute_git_changes(path: str,mut marks: Vec[i64]) with fs.Read {
    if !str.is_valid_utf8(path) { return }
    let leaf=str.rfind(path,"/")+1
    let dir=if leaf==0 { "." } else { str.slice(path,0,leaf) }
    if !repository(dir) { return }
    var cmd=str.split("git --literal-pathspecs diff --no-color --no-ext-diff -U0 --"," ")
    cmd.push(str.slice(path,leaf,str.len(path)))
    let cwd=sys.cwd()
    if !sys.chdir(dir) { return }
    let keys=str.split("GIT_GLOB_PATHSPECS GIT_NOGLOB_PATHSPECS GIT_ICASE_PATHSPECS"," ")
    var saved=StrVec.new()
    for i in 0..keys.len() {
        let key=keys.get(i)
        if sys.has_env(key) { saved.push(key); saved.push(sys.env(key)); sys.unset_env(key) }
    }
    let status=sys.exec_capture(cmd)
    for i in 0..(saved.len()/2) { sys.set_env(saved.get(2*i),saved.get(2*i+1)) }
    if !sys.chdir(cwd) { eprintln("[hbat error]: cannot restore working directory"); sys.exit(2) }
    if status==0 { parse_git_changes(sys.last_stdout(),mut marks) }
}
pub fn diff_ranges(marks: Vec[i64],context: i64,lines: i64,mut r: Vec[i64]) {
    for i in 1..marks.len() {
        if i>lines { break }
        if marks[i]==0 { continue }
        let lo=if i>context { i-context } else { 1 }
        let hi=if context>lines-i { lines } else { i+context }
        if r.len()>0 && lo<=r[r.len()-1]+1 { r[r.len()-1]=hi } else { r.push(lo); r.push(hi) }
    }
}
