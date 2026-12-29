use std.sys
use std.str
use std.cli
use spec

// Flags are indexed by short byte or spec.lookup. Slots 0..3 hold
// style, margin, width and whitespace mode. Names: switches, output, labels.
pub fn fail(s:str) {
    eprintln("hdiff: "+s)
    sys.exit(2)
}
fn bad(s:str) { fail(s+"\nhdiff: Try 'hdiff --help' for more information.") }
fn usage() { eprintln(spec.usage()); sys.exit(2) }
fn number(s:str,name:str) -> i64 {
    let n=str.len(s)
    var i=0
    while i<n {
        let c=str.byte_at(s,i)
        if c!=32 && (c<9 || c>13) { break }
        i+=1
    }
    let neg=i<n && str.byte_at(s,i)==45
    if i<n && (neg || str.byte_at(s,i)==43) { i+=1 }
    var x=0
    var ok=i<n || n==0
    while i<n {
        let d=str.byte_at(s,i)-48
        if d<0 || d>9 { ok=false; break }
        if x<2147483648 { x=x*10+d }
        i+=1
    }
    if !ok || (neg && x!=0) { bad("invalid "+name+" '"+s+"'") }
    x
}
fn remember(mut b:Bytes,s:str) {
    b.push(32)
    var q=str.len(s)==0
    var apos=false
    var dbl=true
    for i in 0..str.len(s) {
        let c=str.byte_at(s,i)
        if c==39 { apos=true; continue }
        if c==32 { q=true; continue }
        let special=str.contains("\t\n\r!\"$&()*;<=>?[\\^`|",str.slice(s,i,i+1)) || (i==0 && (c==35 || c==126)) || (str.len(s)==1 && (c==123 || c==125))
        if special { q=true }
        if special || c<32 || c>=127 || c==123 || c==125 || c==126 || c==35 { dbl=false }
    }
    if apos && dbl { b.push(34); b.push_str(s); b.push(34) }
    else if q || apos { b.push(39); b.push_str(str.replace_all(s,"'","'\\''")); b.push(39) }
    else { b.push_str(s) }
}
fn forced(s:str) -> bool { s!="" && s!="0" }
pub fn auto_color(tty:bool) -> bool {
    if sys.env("NO_COLOR")!="" { return false }
    if forced(sys.env("FORCE_COLOR")) || forced(sys.env("CLICOLOR_FORCE")) { return true }
    tty && sys.env("CLICOLOR")!="0" && sys.env("TERM")!="dumb"
}
pub fn parse_raw_words(words:StrVec,mut o:Vec[i64],mut names:StrVec,mut files:StrVec) {
    for i in 0..160 { o.push(0) }
    o[2]=130
    var labels=StrVec.new()
    var switches=Bytes.new()
    var dest=""
    var wide=""
    var old=-1
    var literal=false
    var i=0
    while i<words.len() {
        let w=words.get(i)
        i+=1
        let n=str.len(w)
        if literal || n<2 || str.byte_at(w,0)!=45 { files.push(w); continue }
        remember(mut switches,w)
        if w=="--" { literal=true; continue }
        let long=str.byte_at(w,1)==45
        var j=1
        while j<n {
            var key=str.slice(w,j,j+1)
            var k=str.byte_at(w,j)
            j+=1
            var eq=false
            if long {
                j=str.find(w,"=")
                if j<0 { j=n } else { eq=true }
                key=str.slice(w,0,j)
                if eq { j+=1 }
                k=spec.lookup(key)
                if key=="--completions" {
                    if !eq { bad("option '--completions' requires an argument") }
                    let shell=str.slice(w,j,n)
                    if shell!="bash" && shell!="fish" && shell!="zsh" { usage() }
                } else if eq && (key=="--help" || key=="--help-all" || key=="--version") {
                    bad("option '"+key+"' doesn't allow an argument")
                }
                if key=="--help" || key=="--help-all" || key=="--completions" { k=104 }
                if key=="--version" { k=86 }
                if key=="--unified-flag" || key=="--context-flag" || (k!=76 && k!=111 && !str.is_valid_utf8(w)) { usage() }
                if k==0 { bad("unrecognized option '"+w+"'") }
                if !eq && k==85 { k=117 }
                if !eq && k==67 { k=99 }
            } else {
                if k>=128 { usage() }
                if k>=48 && k<=57 {
                    let start=j-1
                    while j<n && str.byte_at(w,j)>=48 && str.byte_at(w,j)<=57 { j+=1 }
                    old=number(str.slice(w,start,j),"context length")
                    continue
                }
                if !str.contains("ucUCefnyWLqsrNadiwbZBtTohvV",key) { bad("invalid option -- '"+key+"'") }
            }
            if k==104 { print(spec.usage()); sys.exit(0) }
            if k==86 || k==118 { println("hdiff 0.1.0"); sys.exit(0) }
            if k==155 {
                var color="auto"
                if eq { color=str.slice(w,j,n) }
                if color!="never" && color!="always" && color!="auto" { bad("invalid color '"+color+"'") }
                if color=="always" || (color=="auto" && auto_color(cli.is_tty())) { o[k]=1 } else { o[k]=0 }
                break
            }
            o[k]=1
            if k==76 || k==111 || k==87 || k==85 || k==67 {
                var value=str.slice(w,j,n)
                if j==n && !eq {
                    if i==words.len() {
                        if long { bad("option '"+key+"' requires an argument") }
                        bad("option requires an argument -- '"+key+"'")
                    }
                    value=words.get(i); i+=1; remember(mut switches,value)
                }
                if k==76 { labels.push(value); if labels.len()>2 { fail("too many file label options") } }
                else if k==111 { dest=value }
                else if !str.is_valid_utf8(value) { usage() }
                else if k==87 {
                    o[2]=number(value,"width")
                    if o[2]==0 { bad("invalid width '"+value+"'") }
                    if o[2]>2147483647 { o[4]=1; wide=value }
                } else {
                    let x=number(value,"context length")
                    if x>o[1] { o[1]=x }
                }
                break
            }
            if eq { bad("option '"+key+"' doesn't allow an argument") }
        }
    }
    if o[85]+o[67]==0 && old>=0 { o[1]=old }
    else {
        if o[117]+o[99]>0 && o[1]<3 { o[1]=3 }
        if old>o[1] { o[1]=old }
    }
    if o[85]>0 { o[117]=1 }
    if o[67]>0 { o[99]=1 }
    var count=o[128]
    for p in 0..6 {
        let k=str.byte_at("ucyefn",p)
        if o[k]>0 { count+=1; o[0]=k }
    }
    if count>1 { bad("conflicting output style options") }
    if o[121]+o[4]==2 { bad("invalid width '"+wide+"'") }
    if o[156]>0 || o[117]+o[99]==0 { o[1]=0 }
    if o[90]>0 { o[3]=1 }
    if o[98]>0 { o[3]=2 }
    if o[119]>0 { o[3]=3 }
    if (o[156]>0 && o[157]+o[111]>0) || (o[157]==0 && o[158]+o[111]>0) { usage() }
    if files.len()==0 {
        if i==0 { bad("missing operand after 'hdiff'") }
        bad("missing operand after '"+words.get(i-1)+"'")
    }
    if files.len()==1 { bad("missing operand after '"+files.get(0)+"'") }
    if files.len()>2 { bad("extra operand '"+files.get(2)+"'") }
    names.push(switches.slice_str(0,switches.len())); names.push(dest)
    for p in 0..labels.len() { names.push(labels.get(p)) }
}
