use std.str
use std.sys
use std.cli
use spec
use std.io
use complete
use detect
use theme
use argv

fn error(s: str) { eprintln("[hbat error]: "+s); sys.exit(2) }
fn usage(s: str) { error("error: "+s+"\n\nUsage: hbat [OPTIONS] [FILE]...\n") }
fn distance(a: str,b: str) -> i64 {
    let m=str.len(a); let n=str.len(b); let w=m+1
    var d: Vec[i64]=Vec.zeroed((n+1)*w)
    for j in 0..w { d[j]=j }
    for i in 1..(n+1) {
        d[i*w]=i
        for j in 1..w {
            let p=i*w+j
            var x=d[p-w-1]
            if str.byte_at(a,j-1)!=str.byte_at(b,i-1) { x+=1 }
            if d[p-w]+1<x { x=d[p-w]+1 }
            if d[p-1]+1<x { x=d[p-1]+1 }
            if i>1 && j>1 && str.byte_at(a,j-1)==str.byte_at(b,i-2) && str.byte_at(a,j-2)==str.byte_at(b,i-1) && x>d[p-2*w-2]+1 { x=d[p-2*w-2]+1 }
            d[p]=x
        }
    }
    d[n*w+m]
}
fn bad(s: str) {
    if str.starts_with(s,"--") && str.len(s)>4 && str.len(s)<=66 {
        let key=str.slice(s,2,str.len(s))
        var best=if str.len(key)<=6 { 3 } else { 4 }
        var hit=0
        for i in 1..28 {
            let x=distance(key,spec.name(i))
            if x<best { best=x; hit=i }
        }
        if hit!=0 { usage("unexpected argument '"+s+"' found\n\n  tip: a similar argument exists: '--"+spec.name(hit)+"'") }
    }
    usage("unexpected argument '"+s+"' found\n\n  tip: to pass '"+s+"' as a value, use '-- "+s+"'")
}
// Validate unsigned operands in two decimal limbs. Only after checking the
// range relation do we clamp positions to the largest addressable offset.
fn decimal(s: str,mut high: i64,mut low: i64) -> bool {
    let n=str.len(s)
    high=0; low=0
    for i in 0..n {
        let d=str.byte_at(s,i)-48
        if d<0 || d>9 { return false }
        if i<n-10 {
            high=high*10+d
            if high>1844674407 { return false }
        } else { low=low*10+d }
    }
    n>0 && (high<1844674407 || low<=3709551615)
}
fn offset(high: i64,low: i64) -> i64 {
    if high>922337203 || (high==922337203 && low>6854775807) { return 9223372036854775807 }
    high*10000000000+low
}
pub fn number(s: str) -> i64 {
    var h=0; var l=0
    if !decimal(s,mut h,mut l) { return -1 }
    offset(h,l)
}
fn tabs(s: str,label: str) -> i64 {
    let x=number(s)
    if x<0 { error(label+" expects a number, not "+s) }
    if x>1024 { error(label+" value "+s+" exceeds maximum (1024)") }
    x
}
pub fn parse_range_str(s: str,mut ranges: Vec[i64]) {
    if str.len(s)==0 { error("empty line range") }
    let i=str.find(s,":")
    var a=1
    var b=0
    if i<0 {
        a=number(s); b=a
        if a<0 { error("invalid line number "+s) }
        if a==0 { error("line numbers start at 1") }
    } else {
        var ah=0; var al=1
        if i>0 {
            if !decimal(str.slice(s,0,i),mut ah,mut al) { error("invalid line range "+s) }
            a=offset(ah,al)
            if a==0 { error("line numbers start at 1") }
        }
        if i+1<str.len(s) {
            var j=i+1
            if str.byte_at(s,j)==43 { j+=1 }
            let t=str.slice(s,j,str.len(s))
            var bh=0; var bl=0
            if !decimal(t,mut bh,mut bl) { error("invalid line range "+s) }
            if j>i+1 {
                bl+=al; bh+=ah+bl/10000000000; bl=bl%10000000000
                if bh>1844674407 || (bh==1844674407 && bl>3709551615) { error("line range "+s+" is out of bounds") }
            }
            b=offset(bh,bl)
            if b==0 { error("line numbers start at 1") }
            if bh<ah || (bh==ah && bl<al) { error("a line range ends before it starts") }
        }
    }
    ranges.push(a); ranges.push(b)
}
pub fn parse_style_str(s: str,old: i64) -> i64 {
    if str.len(s)==0 { error("empty --style value") }
    let parts=str.split(s,",")
    var reset=false
    var mask=old
    for i in 0..parts.len() {
        let p=parts.get(i)
        if p=="" { error("empty component in --style value "+s) }
        if p=="default" || p=="auto" { mask=79; reset=true; continue }
        if p=="full" { mask=95; reset=true; continue }
        if p=="plain" { mask=0; reset=true; continue }
        let neg=str.starts_with(p,"-")
        let edit=neg || str.starts_with(p,"+")
        if !edit && !reset { mask=0; reset=true }
        let k=if edit { str.slice(p,1,str.len(p)) } else { p }
        var bit=0
        if k=="numbers" { bit=1 } else if k=="changes" { bit=2 } else if k=="grid" { bit=4 } else if k=="header" || k=="header-filename" { bit=8 } else if k=="header-filesize" { bit=16 } else if k=="rule" { bit=32 } else if k=="snip" { bit=64 } else { error("unknown style component in "+s) }
        if neg { mask=mask & (127-bit) } else { mask=mask | bit }
    }
    mask
}
fn mode(s: str) -> i64 {
    if s=="always" || s=="character" || s=="caret" { return 1 }
    if s=="never" { return 2 }
    0
}
fn auto_color(tty: bool) -> bool {
    if sys.env("NO_COLOR")!="" { return false }
    let force=sys.env("FORCE_COLOR"); let cliForce=sys.env("CLICOLOR_FORCE")
    if (force!="" && force!="0") || (cliForce!="" && cliForce!="0") { return true }
    tty && sys.env("TERM")!="dumb" && sys.env("CLICOLOR")!="0"
}
// Slot numbers follow the declaration order in spec. Slot 0 is stdout TTY.
pub fn parse_cli_args(words: StrVec,mut c: Vec[i64],mut files: StrVec,mut names: StrVec,mut ranges: Vec[i64],mut hl: Vec[i64],mut page: StrVec) {
    var hits: Vec[i64]=Vec.new()
    var vals=StrVec.new()
    var action=0
    var literal=false
    var deferStyle=false
    var deferTabs=false
    var i=1
    while i<words.len() {
        let w=words.get(i); i+=1
        if !literal && w=="--" { literal=true; continue }
        if literal || w=="-" || !str.starts_with(w,"-") {
            if literal && w=="-" && c[28]==0 { c[28]=files.len()+1 }
            files.push(w); continue
        }
        if !argv.valid(w,i-1) { sys.exit(2) }
        if w=="--help-all" {
            io.eprint("[hbat error]: "); spec.help(true); io.eprintln(""); sys.exit(2)
        }
        if str.starts_with(w,"--help-all=") { usage("unexpected value '"+str.slice(w,11,str.len(w))+"' for '--help-all' found; no more were expected") }
        if w=="--completions" || str.starts_with(w,"--completions=") {
            if w=="--completions" && i>=words.len() { usage("a value is required for '--completions' but none was supplied") }
            let shell=if w=="--completions" { words.get(i) } else { str.slice(w,14,str.len(w)) }
            if shell!="bash" && shell!="zsh" && shell!="fish" { usage("invalid value '"+shell+"' for '--completions': expected bash, zsh or fish") }
            io.eprint("[hbat error]: "); complete.script(shell); io.eprintln(""); sys.exit(2)
        }
        let long=str.starts_with(w,"--")
        var j=1
        let n=str.len(w)
        while j<n {
            var key=str.slice(w,j,j+1); j+=1
            var attached=false
            if long {
                let eq=str.find(w,"=")
                if eq>=0 { key=str.slice(w,2,eq); attached=true; j=eq+1 } else { key=str.slice(w,2,n); j=n }
            }
            var id=0
            for k in 1..28 {
                if (long && spec.name(k)==key) || (!long && spec.short(k)==key) { id=k; break }
            }
            if id==0 {
                if long { if key=="" { bad(w) }; bad("--"+key) } else {
                    let start=j-1
                    while j<n && str.byte_at(w,j)>=128 && str.byte_at(w,j)<192 { j+=1 }
                    bad("-"+str.slice(w,start,j))
                }
            }
            let arg=spec.arg(id)
            let label="--"+spec.name(id)
            var v=""
            if arg!="" {
                let desc=label+" <"+arg+">"
                if attached || j<n { v=str.slice(w,j,n); j=n } else {
                    if i>=words.len() { usage("a value is required for '"+desc+"' but none was supplied") }
                    v=words.get(i); if !argv.valid(v,i) { sys.exit(2) }; i+=1
                }
            } else if attached { usage("unexpected value '"+str.slice(w,j,n)+"' for '"+label+"' found; no more were expected") }
            if id>=24 && action==0 { action=id }
            if id==9 { deferTabs=true }
            if id==1 || id==2 || (id==3 && !str.starts_with(v,"+") && !str.starts_with(v,"-")) { deferStyle=true }
            hits.push(id); vals.push(v)
        }
    }
    for id in 5..19 {
        let choices=spec.choices(id)
        if choices=="" { continue }
        for k in 0..hits.len() {
            if hits[k]!=id { continue }
            let v=vals.get(k)
            if str.contains(v,",") || !str.contains(", "+choices+", ",", "+v+", ") { usage("invalid value '"+v+"' for '--"+spec.name(id)+" <"+spec.arg(id)+">': expected one of: "+choices) }
        }
    }
    c[3]=79; c[23]=1; c[14]=-1; c[21]=2
    let tty=cli.is_tty()
    if tty { c[0]=1 }
    var base=str.parse_i64_or(sys.env("COLUMNS"),80)
    if tty { base=cli.term_width() }
    if base<=0 { base=80 }
    if base>131070 { base=131070 }
    c[12]=base
    var lang=sys.env("BAT_LANGUAGE")
    var th=sys.env("BAT_THEME")
    var pager="less --RAW-CONTROL-CHARS --quit-if-one-screen --no-init"
    if sys.has_env("PAGER") { pager=sys.env("PAGER") }
    if sys.has_env("BAT_PAGER") { pager=sys.env("BAT_PAGER") }
    if action==0 {
        if !deferStyle && sys.env("BAT_STYLE")!="" { c[3]=parse_style_str(sys.env("BAT_STYLE"),79) }
        if !deferTabs && sys.env("BAT_TABS")!="" { c[9]=tabs(sys.env("BAT_TABS"),"BAT_TABS") }
    }
    var paging=0
    for k in 0..hits.len() {
        let id=hits[k]; let v=vals.get(k)
        if id==1 { c[1]=1; c[2]=0; c[3]=1; c[18]=paging }
        if id==2 { c[1]=0; c[2]+=1; c[3]=0; if c[2]>=2 { c[18]=2 } }
        if id==3 { let m=parse_style_str(v,c[3]); if c[1]+c[2]==0 { c[3]=m } }
        if id==4 || id==20 || id==22 { c[id]=1 }
        if (id>=5 && id<=8) || id==10 { c[id]=mode(v) }
        if id==11 { c[10]=2 }
        if id==13 { names.push(v) }
        if id==14 { lang=v; c[14]=-2 }
        if id==15 { th=v; c[15]=-1 }
        if id==18 { paging=mode(v); c[18]=paging }
        if id==19 { pager=v }
    }
    let order=str.split("9,12,21,23,17,16",",")
    for q in 0..order.len() {
        let id=str.parse_i64_or(order.get(q),0)
        for k in 0..hits.len() {
            if hits[k]!=id { continue }
            let v=vals.get(k)
            if id==9 { c[9]=tabs(v,"--tabs") }
            if id==12 {
                if v=="" { error("--terminal-width needs a number") }
                let rel=str.starts_with(v,"+") || str.starts_with(v,"-")
                let x=if rel { number(str.slice(v,1,str.len(v))) } else { number(v) }
                if x<0 || x>65535 || (!rel && x==0) { error("invalid --terminal-width value "+v) }
                c[12]=x
                if rel { if str.starts_with(v,"-") { c[12]=base-x } else { c[12]=base+x } }
            }
            if id==21 || id==23 { c[id]=number(v); if c[id]<0 { error("--"+spec.name(id)+" expects a number, not "+v) } }
            if id==17 { parse_range_str(v,mut ranges) }
            if id==16 { parse_range_str(v,mut hl) }
        }
    }
    if action==24 { detect.listing() }
    if action==25 { theme.listing() }
    if action==26 { spec.help(false) }
    if action==27 { println("hbat 0.1.0") }
    if action!=0 { sys.exit(0) }
    if th!="" || c[15]<0 {
        c[15]=theme.lookup(str.trim(th),1)
        if c[15]<0 { eprintln("[hbat error]: unknown theme '"+th+"'"); sys.exit(1) }
    }
    if lang!="" || c[14]==-2 {
        c[14]=detect.lookup(str.trim(lang),1)
        if c[14]<0 { eprintln("[hbat error]: unknown language '"+lang+"'"); sys.exit(1) }
    }
    if c[12]<1 { c[12]=1 }
    if c[12]>65535 { c[12]=65535 }
    if c[6]==0 && auto_color(tty) { c[6]=1 }
    if c[7]==0 && c[2]==0 && (tty || c[1]==1) { c[7]=1 }
    if files.len()==0 { files.push("-") }
    if c[18]==1 || (tty && c[18]==0 && c[2]<2) { page.push(str.trim(pager)) }
}
