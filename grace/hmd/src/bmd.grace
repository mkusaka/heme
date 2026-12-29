use std.str
use std.sys
use std.fs
use argv
use complete
use utf
use stream

fn usage(msg: str) -> i64 {
    eprintln("error: "+msg+"\n\nUsage: hmd [OPTIONS] [FILE]\n\nFor more information, try '--help'.")
    2
}
fn help() -> i64 {
    println("Render Markdown and GFM for a terminal or a page.\n\nUsage: hmd [OPTIONS] [FILE]\n\nArguments:\n  [FILE]  Read FILE or stdin (omitted or -); -- - reads a file named -\n\nOptions:")
    complete.options()
    0
}
fn similar(a: str, b: str) -> bool {
    let n = str.len(a)
    let m = str.len(b)
    if a == "--no-"+str.slice(b,2,m) { return true }
    if n < m-1 || m < n-1 { return false }
    var k = 2
    while k < n && k < m && str.byte_at(a,k) == str.byte_at(b,k) { k += 1 }
    if n > m { return str.slice(a,k+1,n) == str.slice(b,k,m) }
    if m > n { return str.slice(a,k,n) == str.slice(b,k+1,m) }
    if str.slice(a,k+1,n) == str.slice(b,k+1,m) { return true }
    k+1 < n && str.byte_at(a,k) == str.byte_at(b,k+1) && str.byte_at(a,k+1) == str.byte_at(b,k) && str.slice(a,k+2,n) == str.slice(b,k+2,m)
}
fn unexpected(w: str, flag: bool) -> i64 {
    let msg = "unexpected argument '"+w+"' found"
    if !flag { return usage(msg) }
    if str.starts_with(w,"--") {
        for i in 0..8 {
            let opt = "--"+complete.long_name(i)
            if similar(w,opt) { return usage(msg+"\n\n  tip: a similar argument exists: '"+opt+"'") }
        }
    }
    usage(msg+"\n\n  tip: to pass '"+w+"' as a value, use '-- "+w+"'")
}
// Use two decimal limbs and saturate only after validating against u64::MAX.
fn positive_width(s: str) -> i64 {
    var hi = 0
    var lo = 0
    for i in 0..str.len(s) {
        let d = str.byte_at(s,i)-48
        if d < 0 || d > 9 { return 0 }
        lo = lo*10+d
        hi = hi*10+lo/1000000000
        lo = lo%1000000000
        if hi > 18446744073 || (hi == 18446744073 && lo > 709551615) { return 0 }
    }
    if hi > 9223372036 || (hi == 9223372036 && lo > 854775807) { return 9223372036854775807 }
    hi*1000000000+lo
}
fn render(b: Bytes, flavor: i64, web: bool, trust: bool, width: i64) -> i64 with fs.Write {
    var valid = true
    let out = stream.render(b,flavor,web,trust,width,mut valid)
    if out.len() > 0 && !fs.write_bytes("/dev/stdout",out) { eprintln("hmd: <stdout>: Input/output error"); return 2 }
    if !valid { eprintln("hmd: the input is not UTF-8"); return 2 }
    0
}
pub struct Args { pub flavor: i64, pub web: bool, pub trust: bool, pub width: i64, pub file: i64 }

// After help the decoder still checks encoding, but skips usage errors.
fn show_help(words: StrVec, i: i64, has_file: bool) -> i64 {
    var literal = false
    var operand = has_file
    var j = i+1
    while j < words.len() {
        let w = words.get(j)
        if !literal && w == "--" { literal = true; j += 1; continue }
        if !literal && w == "--width" { j += 2; continue }
        if !literal && str.starts_with(w,"--width=") { j += 1; continue }
        if literal || w == "-" || !str.starts_with(w,"-") {
            if operand && !argv.valid(words,j) { return 2 }
            operand = true
        } else {
            if !argv.valid(words,j) { return 2 }
            var known = w == "--help-all" || w == "-V" || w == "-h"
            for k in 0..8 { if w == "--"+complete.long_name(k) { known = true } }
            if !known { operand = true }
        }
        j += 1
    }
    help()
}
// Return 1 to render, or the final exit status for a diagnostic or page.
pub fn parse_raw_words(words: StrVec, mut args: Args) -> i64 {
    var literal = false
    var version = false
    var file = 0
    var stdin = true
    var flavor = 0
    var mode = 0
    var trust = false
    var widths = StrVec.new()
    var i = 0
    while i+1 < words.len() {
        i += 1
        let w = words.get(i)
        let n = str.len(w)
        if literal || n < 2 || str.byte_at(w,0) != 45 {
            if file > 0 { if !argv.valid(words,i) { return 2 }; return unexpected(w,false) }
            file = i
            stdin = !literal && w == "-"
            continue
        }
        if w == "--" { literal = true; continue }
        if !str.starts_with(w,"--width=") && !argv.valid(words,i) { return 2 }
        if str.byte_at(w,1) != 45 {
            for k in 1..n {
                let c = str.byte_at(w,k)
                if c == 104 { return show_help(words,i,file > 0) }
                if c != 86 {
                    let b = Bytes.from_str(w)
                    return unexpected("-"+str.slice(w,k,k+utf.width(utf.decode_utf8_unit(b,k,n))),true)
                }
                version = true
            }
            continue
        }
        var eq = str.find(w,"=")
        if eq < 0 { eq = n }
        if eq == 2 { return unexpected(w,true) }
        let name = str.slice(w,0,eq)
        if name == "--completions" || name == "--width" {
            let opt = if name == "--width" { "--width <N>" } else { name }
            if eq == n && i+1 == words.len() { return usage("a value is required for '"+opt+"' but none was supplied") }
            if eq == n { i += 1 }
            let val = if eq == n { words.get(i) } else { str.slice(w,eq+1,n) }
            if name == "--width" { widths.push(val); continue }
            if eq == n && !argv.valid(words,i) { return 2 }
            if val != "bash" && val != "fish" && val != "zsh" { return usage("invalid value '"+val+"' for '--completions': expected bash, zsh or fish") }
            complete.script(val)
            return 0
        }
        if name == "--gfm" { flavor = 2 } else if name == "--commonmark" { flavor = 1 } else if name == "--ansi" { mode = 1 } else if name == "--html" { mode = 2 } else if name == "--unsafe-html" { trust = true } else if name == "--version" { version = true } else if name != "--help" && name != "--help-all" { return unexpected(name,true) }
        if eq < n { return usage("unexpected value '"+str.slice(w,eq+1,n)+"' for '"+name+"' found; no more were expected") }
        if name == "--help" || name == "--help-all" { return show_help(words,i,file > 0) }
    }
    if version { println("hmd 0.1.0"); return 0 }
    var width = 80
    for j in 0..widths.len() {
        let val = widths.get(j)
        width = positive_width(val)
        if width == 0 { return usage("invalid value '"+argv.display_safe(val)+"' for '--width <N>': expected a positive number") }
    }
    args.web = mode == 2 || (mode == 0 && flavor != 0)
    args.flavor = flavor
    args.width = width
    args.trust = trust
    args.file = if stdin { 0 } else { file }
    1
}
pub fn run() -> i64 with fs.Read + fs.Write {
    var words = StrVec.new()
    for j in 0..sys.argc() { words.push(sys.arg(j)) }
    var args = Args { flavor: 0, web: false, width: 80, file: 0, trust: false }
    let action = parse_raw_words(words,args)
    if action != 1 { return action }
    if args.file == 0 {
        var b = Bytes.with_capacity(65536)
        while !sys.stdin_eof() {
            let s = sys.read_stdin_bytes(1)
            if !sys.stdin_eof() { b.push(str.byte_at(s,0)) }
        }
        return render(b,args.flavor,args.web,args.trust,args.width)
    }
    let p = words.get(args.file)
    let shown = if p == "" { "''" } else { argv.display_safe(p) }
    if !fs.exists(p) {
        for j in 1..str.len(p) {
            if str.byte_at(p,j) == 47 && fs.is_file(str.slice(p,0,j)) { eprintln("hmd: "+shown+": Not a directory"); return 2 }
        }
        eprintln("hmd: "+shown+": No such file or directory")
        return 2
    }
    if fs.is_dir(p) { eprintln("hmd: "+shown+": Is a directory"); return 2 }
    let bytes = fs.read_bytes(p)
    if bytes.len() == 0 && fs.file_size(p) > 0 { eprintln("hmd: "+shown+": Permission denied"); return 2 }
    render(bytes,args.flavor,args.web,args.trust,args.width)
}
