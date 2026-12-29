use std.str
use std.fs
use std.collections.{Dict}
use argv
use driver

pub fn options(s: str) -> Dict {
    var o = Dict.new(); var roots = StrVec.new()
    assert(argv.parse(str.split(s," "),mut o,mut roots)==0)
    o.set("root",roots.get(0)); o
}
pub fn status(s: str) -> i64 {
    var o = Dict.new(); var roots = StrVec.new()
    argv.parse(str.split(s," "),mut o,mut roots)
}
pub fn raw(folder: str,args: str,code: i64,mut out: Bytes) with fs.Read {
    var words = StrVec.new(); words.push("-C"); words.push("cache/fd-tests/"+folder)
    if args!="" {
        let parts = str.split(args," ")
        for i in 0..parts.len() {
            let arg = parts.get(i)
            if arg=="''" { words.push("") } else { words.push(arg) }
        }
    }
    let rc = driver.run_raw_words(words,mut out)
    if rc!=code { eprintln("status $rc: $args") }; assert(rc==code)
}
pub fn run(folder: str,args: str) -> str with fs.Read {
    var out = Bytes.new(); raw(folder,args,0,mut out); out.to_str()
}
pub fn count(folder: str,args: str) -> i64 with fs.Read {
    var out = Bytes.new(); raw(folder,args,0,mut out); out.count_byte(10)
}
pub fn rejected(folder: str,args: str,code: i64) with fs.Read {
    var out = Bytes.new(); raw(folder,args,code,mut out); assert(out.len()==0)
}
