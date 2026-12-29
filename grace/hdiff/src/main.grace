use std.fs
use std.sys
use options
use directory
use patch
use lines
fn apply_run(mut out:Bytes,x:str,y:str,names:StrVec,o:Vec[i64]) -> i64 with fs.Read + fs.Write {
    if x=="-" && y=="-" { options.fail("cannot read both patch and base from standard input") }
    if x!="-" && (!fs.exists(x) || fs.is_dir(x)) { return directory.input_error(x) }
    let d=lines.read_operand(x)
    if y!="-" && (!fs.exists(y) || fs.is_dir(y)) { return directory.input_error(y) }
    let base=lines.read_operand(y)
    let c=patch.apply_unified(mut out,base,d)
    if c==1 { eprintln("hdiff: patch does not apply to "+y); return 1 }
    if c==2 { options.fail(x+" is not a readable unified patch") }
    if c==3 { options.fail(x+" names more than one file; apply one at a time") }
    if o[158]==0 && o[111]>0 {
        let path=names.get(1)
        if path=="" { options.fail("'': No such file or directory") }
        if !fs.write_bytes(path,out) { return directory.input_error(path) }
    }
    0
}
fn main() -> i64 {
    var o=Vec[i64].new(); var names=StrVec.new(); var files=StrVec.new()
    var words=StrVec.new()
    for i in 1..sys.argc() { words.push(sys.arg(i)) }
    options.parse_raw_words(words,mut o,mut names,mut files)
    let x=files.get(0); let y=files.get(1)
    var out=Bytes.with_capacity(65536)
    var status=0
    if o[157]>0 {
        status=apply_run(mut out,x,y,names,o)
        if status!=0 || o[158]+o[111]>0 { return status }
    } else {
        if o[143]>0 { options.fail("--no-dereference requires symbolic link metadata unavailable in Grace") }
        status=directory.diff_run(mut out,x,y,names,o)
    }
    if out.len()>0 && !fs.write_bytes("/dev/stdout",out) { options.fail("standard output: I/O error") }
    status
}
