use std.str
use std.sys
use std.fs
use std.collections.{Dict}

fn fault(msg: str) { eprintln("hgrep: "+msg); sys.exit(2) }
pub fn config(mut words: StrVec,flags: Dict) with fs.Read {
    words.push(sys.arg(0))
    var skip = false; var value = false
    for i in 1..sys.argc() {
        if value { value = false; continue }
        let s = sys.arg(i)
        if s=="--" { break }
        if s=="--no-config" { skip = true; break }
        if str.starts_with(s,"--") { value = str.starts_with(flags.get(s),"=") }
        else if str.starts_with(s,"-") {
            for j in 1..str.len(s) {
                if str.starts_with(flags.get("-"+str.slice(s,j,j+1)),"=") { value = j+1==str.len(s); break }
            }
        }
    }
    var name = "HGREP_CONFIG_PATH"
    if sys.env(name)=="" { name = "BGREP_CONFIG_PATH" }
    if sys.env(name)=="" { name = "RIPGREP_CONFIG_PATH" }
    let path = sys.env(name)
    if !skip && path!="" {
        if !fs.exists(path) { eprintln("hgrep: failed to read the file specified in "+name+": "+path+": No such file or directory") }
        else {
            let lines = fs.read_lines(path)
            for j in 0..lines.len() {
                let line = str.trim(lines.get(j))
                if line!="" && !str.starts_with(line,"#") { words.push(line) }
            }
        }
    }
    for i in 1..sys.argc() { words.push(sys.arg(i)) }
}
pub fn validate_glob(p: str) {
    let msg = "error parsing glob '"+p+"': "
    var i = 0; var depth = 0
    let n = str.len(p)
    while i<n {
        let x = str.byte_at(p,i); i += 1
        if x==92 { if i==n { fault(msg+"dangling '\\'") }; i += 1 }
        else if x==123 { depth += 1 }
        else if x==125 { depth -= 1; if depth<0 { fault(msg+"unopened alternate group") } }
        else if x==91 {
            let a = i
            if i<n && (str.byte_at(p,i)==33 || str.byte_at(p,i)==94) { i += 1 }
            if i<n && str.byte_at(p,i)==93 { i += 1 }
            while i<n && str.byte_at(p,i)!=93 {
                if i>a && str.byte_at(p,i)==45 && i+1<n && str.byte_at(p,i+1)!=93 && str.byte_at(p,i-1)>str.byte_at(p,i+1) { fault(msg+"invalid character range") }
                i += 1
            }
            if i>=n { fault(msg+"unclosed character class") }
            i += 1
        }
    }
    if depth!=0 { fault(msg+"unclosed alternate group") }
}
fn nibble(x: i64) -> i64 {
    if x>=48 && x<=57 { return x-48 }
    let c = x|32
    if c>=97 && c<=102 { return c-87 }
    -1
}
pub fn unescape_field_sep(v: str) -> Bytes {
    var out = Bytes.new()
    var i = 0; let n = str.len(v)
    while i<n {
        let x = str.byte_at(v,i); i += 1
        if x!=92 || i==n { out.push(x); continue }
        let e = str.byte_at(v,i); i += 1
        if e==48 { out.push(0) } else if e==92 { out.push(92) }
        else if e==114 { out.push(13) } else if e==110 { out.push(10) } else if e==116 { out.push(9) }
        else if e==120 && i+1<n && nibble(str.byte_at(v,i))>=0 && nibble(str.byte_at(v,i+1))>=0 {
            out.push(nibble(str.byte_at(v,i))*16+nibble(str.byte_at(v,i+1))); i += 2
        } else { out.push(92); out.push(e) }
    }
    out
}
fn color_u8(s: str) -> i64 {
    if !str.starts_with(s,"0x") { return str.parse_i64_or(s,-1) }
    if str.len(s)>4 { return -1 }
    var n = 0
    for i in 2..str.len(s) { let x = nibble(str.byte_at(s,i)); if x<0 { return -1 }; n = n*16+x }
    n
}
fn color_code(s: str,bg: bool,raw: str) -> str {
    var base = 30; if bg { base = 40 }
    let colors = str.split("black red green yellow blue magenta cyan white"," ")
    for i in 0..8 { if colors.get(i)==s { return str.from_i64(base+i) } }
    let key = str.from_i64(base+8)
    let parts = str.split(s,",")
    if parts.len()==3 {
        var code = key+";2"
        for i in 0..3 {
            let x = color_u8(parts.get(i)); if x<0 || x>255 { fault("error parsing flag --colors: invalid RGB color in '"+raw+"'") }
            code += ";"+str.from_i64(x)
        }
        return code
    }
    let x = color_u8(s)
    if x<0 || x>255 { fault("error parsing flag --colors: unrecognized color name '"+s+"'") }
    key+";5;"+str.from_i64(x)
}
pub fn colors(mut o: Dict,v: str) {
    let parts = str.split(v,":")
    let msg = "error parsing flag --colors: "
    if parts.len()<2 { fault(msg+"unrecognized color spec '"+v+"'") }
    let role = parts.get(0); let attr = parts.get(1)
    if role!="match" && role!="line" && role!="path" && role!="column" && role!="highlight" { fault(msg+"unrecognized output type '"+role+"'") }
    if attr=="none" {
        o.remove(role+"bold"); o.remove(role+"underline"); o.remove(role+"italic"); o.remove(role+"fg"); o.remove(role+"bg"); return
    }
    if parts.len()!=3 { fault(msg+"unrecognized color spec '"+v+"'") }
    let arg = parts.get(2)
    if attr=="fg" || attr=="bg" { o.set(role+attr,color_code(arg,attr=="bg",v)) }
    else if attr=="style" {
        let style = str.strip_prefix(arg,"no")
        if style!="bold" && style!="italic" && style!="underline" && style!="intense" { fault(msg+"unrecognized style attribute '"+arg+"'") }
        if style==arg { o.set(role+style,"1") } else { o.remove(role+style) }
    } else { fault(msg+"unrecognized attribute '"+attr+"'") }
}
