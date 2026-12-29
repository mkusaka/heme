use std.fs
use std.str
use argv
use utf

pub fn run_index_file(paths: StrVec) with fs.Read {
    let path = paths.get(paths.len()-1)
    var out = path+".idx"
    if paths.len() == 2 { out = paths.get(0) }
    let display = utf.display_safe(out)
    if out == path || (fs.exists(out) && fs.abs_path(out) == fs.abs_path(path)) {
        argv.fault("index output '"+display+"' must not be the same file as input '"+utf.display_safe(path)+"'")
    }
    let slash = str.rfind(out,"/")
    if slash > 0 {
        let parent = str.slice(out,0,slash)
        if !fs.exists(parent) { argv.fault(display+": No such file or directory") }
        if !fs.is_dir(parent) { argv.fault(display+": Not a directory") }
    }
    if fs.is_dir(out) { argv.fault(display+": Is a directory") }
    argv.fault("index unavailable: Grace lacks inode and nanosecond file timestamps for the v4 sidecar")
}
