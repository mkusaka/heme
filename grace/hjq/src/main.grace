use std.sys
use std.io
use std.fs
use std.str
use value.{Store,node,string,push,kind,first}
use value
use query
use eval
use format
use stream
use help
use signatures
use modules
use diagnostics
use argv.{usage,indent,bad_arg,strip_bom}
struct Options { pub unbuffered:i64, pub color:i64, pub seq:i64, pub mode:i64, pub raw:i64, pub sep:i64, pub slurp:i64, pub lines:i64, pub nullin:i64, pub status:i64, pub last:i64, pub output:Bytes }
// A generator feeds the sink inside its try frame, whereas a single
// result is handed to the sink only after leaving that frame (plan/flow).
fn multiple(a:Store,q:i64)->bool {
 let t=kind(a,q); let n=value.size(a,q); let op=a.text.get(q)
 if t<8 || t==10 || t==15 { return false }
 if t==9 && n==1 { return true }
 if t==16 || (t==12 && str.eq(op,",")) { return true }
 if t==8 {
  let name=" "+op+" "
  if str.contains(" .. inputs tostream fromstream truncate_stream repeat combinations recurse recurse_down paths leaf_paths path range match capture scan splits sub gsub while until limit skip ",name) { return true }
  if str.contains(" first last isempty any all IN add map map_values min_by max_by group_by sort_by unique_by debug error halt_error ",name) { return false }
 }
 var j=first(a,q); while j!=0 { if multiple(a,a.e[j+1]) { return true }; j=a.e[j+2] }; false
}
fn emit(mut o:Options,mut a:Store,q:i64,x:i64,loc:str)->i64 with fs.Read + fs.Write {
 let result=eval.run(mut a,q,x)
 if a.diagnostics.len()>0 {
  if a.diagnostics.find_byte(0,0)<0 { io.eprint(a.diagnostics.to_str()) } else { fs.write_bytes("/dev/stderr",a.diagnostics) }
  a.diagnostics.clear()
 }
 var j=first(a,result); var source=a.depth[result]
 while j!=0 {
  if source>0 { value.location(mut a,a.e[source]); source=a.e[source+2] }
  let v=a.e[j+1]; o.last=v
  if o.raw!=0 && a.ascii==0 && kind(a,v)==4 {
   let s=a.text.get(v)
   var has_nul=false
   if o.sep==0 { let bytes=Bytes.from_str(s); has_nul=bytes.find_byte(255,0)>=0 }
   if has_nul {
    a.err="Cannot dump a string containing NUL with --raw-output0 option"
    if kind(a,q)==8 && str.eq(a.text.get(q),"try") && multiple(a,value.at(a,q,0)) {
     let payload=string(mut a,a.err); a.err=""; a.thrown=0
     if value.size(a,q)==1 { return 0 }
     return emit(mut o,mut a,value.at(a,q,1),payload,loc)
    }; break
   }
   format.quote(mut o.output,s,0,true)
  } else { if o.seq!=0 && !(o.raw!=0 && kind(a,v)==4) { o.output.push(30) }; if o.color!=0 { format.colored(a,mut o.output,v,0,a.compact==0) } else { format.write(a,mut o.output,v,0,a.compact==0) } }
  if o.sep>=0 { o.output.push(o.sep) }; j=a.e[j+2]
  if o.unbuffered!=0 || o.output.len()>=65536 { flush_output(mut o) }
 }
 if a.halt!=0 { return 0 }
 if str.len(a.err)>0 {
  var place=loc; if str.len(a.filename)>0 { place=a.filename+":"+str.from_i64(a.line) }
  var why=": "+a.err
  if a.thrown>0 {
   let v=a.thrown-1
   if kind(a,v)!=4 { why=" (not a string): "+format.dump(a,v) } else {
    let b=Bytes.from_str(a.text.get(v)); var n=b.find_byte(255,0); if n<0 { n=b.len() }; why=": "+b.slice_str(0,n)
   }
  }
  let diagnostic=Bytes.from_str(why); let zero=diagnostic.find_byte(255,0)
  if zero>=0 { why=diagnostic.slice_str(0,zero) }
  eprintln("jq: error (at "+place+")"+why); return 5
 }; 0
}
// On Darwin opening /dev/stdout duplicates the descriptor. This also
// works with a redirected regular file (see bench/flushprobe.grace).
fn flush_output(mut o:Options) with fs.Write {
 if o.output.len()==0 { return }
 if o.output.find_byte(0,0)<0 { let text=o.output.to_str(); io.print(text); if o.unbuffered!=0 { io.flush() } }
 else { io.flush(); fs.write_bytes("/dev/stdout",o.output) }
 o.output.clear()
}
fn input(path:str)->Bytes with fs.Read {
 if !str.eq(path,"-") { return fs.read_bytes(path) }
 var b=Bytes.with_capacity(4096)
 while !sys.stdin_eof() { let s=sys.read_stdin_bytes(1); if !sys.stdin_eof() { b.push(str.byte_at(s,0)) } }; b
}
fn rawtext(b:Bytes,i:i64,n:i64)->str {
 format.rawtext(b,i,n)
}
// The query, command-line bindings and arguments precede the mark. No result
// or selection trace may refer back into the next document's scratch space.
fn rewind(mut a:Store,n:i64,e:i64,env:i64) {
 while a.text.len()>n { let slot=a.text.spans.pop(); if slot<0 { let discarded=a.text.owned.pop() }; a.depth.pop() }
 while a.n.len()>4*n { a.n.pop() }
 while a.e.len()>e { a.e.pop() }
 a.env=env; a.input=0; a.retry=0; a.forced=0; a.trace=0; a.breaking=0
 a.owned=0; a.tail_update=0; a.err=""; a.thrown=0
}
// Stop a stdin batch only after a complete top-level line. Preserve the
// original bytes (including NUL); the JSON parser still validates the text.
fn refill(mut b:Bytes,raw:bool,seq:bool,mut line:i64) with fs.Read {
 b.clear(); var depth=0; var quoted=false; var escape=false
 while !sys.stdin_eof() {
  let s=sys.read_stdin_bytes(1); if sys.stdin_eof() { break }
  let c=str.byte_at(s,0); b.push(c)
  if !raw {
   if seq && c==30 { depth=0; quoted=false; escape=false }
   else if escape { escape=false }
   else if quoted && c==92 { escape=true }
   else if c==34 { quoted= !quoted }
   else if !quoted {
    if c==91 || c==123 { depth+=1 }
    else if depth>0 && (c==93 || c==125) { depth-=1 }
   }
  }
  if c==10 { line+=1; if b.len()>=65536 && depth==0 && !quoted { break } }
 }
}
// Portable fallback for stock Grace, which only exposes whole-file reads.
// The native build links the same signature to a bounded line-block reader.
fn file_block(path:str,offset:i64,mut b:Bytes)->i64 with fs.Read {
 if offset==0 { let data=fs.read_bytes(path); for i in 0..data.len() { b.push(data[i]) } }; 1
}
fn file_batch(path:str,offset:i64,mut b:Bytes,raw:bool,seq:bool,mut line:i64)->bool with fs.Read {
 b.clear(); var depth=0; var quoted=false; var escape=false
 while true {
  let start=b.len()
  if file_block(path,offset+start,mut b)!=0 { return true }
  for i in start..b.len() {
   let c=b[i]; if c==10 { line+=1 }
   if raw { continue }
   if seq && c==30 { depth=0; quoted=false; escape=false }
   else if escape { escape=false }
   else if quoted && c==92 { escape=true }
   else if c==34 { quoted= !quoted }
   else if !quoted {
    if c==91 || c==123 { depth+=1 }
    else if depth>0 && (c==93 || c==125) { depth-=1 }
   }
  }
  if depth==0 && !quoted { return false }
 }; true
}
fn incremental(mut o:Options,mut a:Store,q:i64,files:StrVec)->i64 with fs.Read + fs.Write {
 let nodes=a.text.len(); let edges=a.e.len(); let env=a.env
 var rc=0; var failed=false; var pending=Bytes.new()
 for f in 0..files.len() {
  let path=files.get(f); a.filename=path
  if str.eq(path,"-") { a.filename="<stdin>" } else if !fs.exists(path) || fs.is_dir(path) {
   var why="No such file or directory"; if fs.is_dir(path) { why="Is a directory" }
   eprintln("jq: error: Could not open file "+path+": "+why); failed=true; continue
  }
  let streaming=str.eq(path,"-")
  var done=false
  var cur=stream.cursor(); var parser=query.init(Bytes.new()); var line=1
  parser.borrow=1
  while true {
   if cur.pos>=parser.b.len() {
    if done { break }
    cur.offset+=parser.b.len(); cur.pos=0; cur.line=line; cur.col=0
    if streaming { refill(mut parser.b,o.lines!=0,o.seq!=0,mut line); done=sys.stdin_eof() }
    else { done=file_batch(path,cur.offset,mut parser.b,o.lines!=0,o.seq!=0,mut line) }
    if parser.b.len()==0 { break }; a.text.b=parser.b
   }
   let queue=node(mut a,7,"")
   if o.lines!=0 {
    let end=parser.b.find_byte(10,cur.pos)
    if end<0 { format.raw_into(mut pending,parser.b,cur.pos,parser.b.len()-cur.pos); cur.pos=parser.b.len() }
    else {
     format.raw_into(mut pending,parser.b,cur.pos,end-cur.pos)
     let line_text=pending.to_str(); let v=string(mut a,line_text); pending.clear()
     value.add(mut a,queue,cur.line,v); cur.line+=1; cur.pos=end+1
    }
   } else { stream.next_document(mut a,queue,parser.b,o.mode,o.seq,mut cur,mut parser) }
   var j=first(a,queue)
   while j!=0 {
    a.line=a.e[j]; let v=a.e[j+1]; j=a.e[j+2]
    if kind(a,v)==18 {
     if o.seq!=0 { eprintln("jq: ignoring parse error: "+a.text.get(v)); continue }
     eprintln("jq: parse error: "+a.text.get(v)); if failed { return 2 }; return 5
    }
    rc=emit(mut o,mut a,q,v,"<unknown>")
    if failed { return 2 }; if a.halt!=0 { return rc }
    if rc!=0 { a.err=""; a.thrown=0; o.last= -1 }
   }
   // Nothing can reuse this arena once the last input has been consumed.
   if !failed && done && f+1==files.len() && pending.len()==0 && (cur.pos==parser.b.len() || (o.lines==0 && cur.pos+1==parser.b.len() && parser.b[cur.pos]==10)) { return rc }
   rewind(mut a,nodes,edges,env)
  }
 }
 if pending.len()>0 { let v=string(mut a,pending.to_str()); rc=emit(mut o,mut a,q,v,"<unknown>") }
 if failed { return 2 }; rc
}
fn process(mut o:Options,mut a:Store,q:i64,files:StrVec)->i64 with fs.Read + fs.Write {
 let arr=node(mut a,5,""); var raw=Bytes.new(); var rc=0; var file_error=false
 let queue=node(mut a,7,""); var reads=false
 for i in 0..a.text.len() { if kind(a,i)==8 && (str.eq(a.text.get(i),"input") || str.eq(a.text.get(i),"inputs")) { reads=true } }
 if o.nullin!=0 && !reads { return emit(mut o,mut a,q,0,"<unknown>") }
 if !reads && o.slurp==0 { return incremental(mut o,mut a,q,files) }
 var pending=""; var stop= -1; var raw_line=0
 for f in 0..files.len() {
  let path=files.get(f); var name=path
  if str.eq(path,"-") { name="<stdin>" } else if !fs.exists(path) { eprintln("jq: error: Could not open file "+path+": No such file or directory"); file_error=true; continue } else if fs.is_dir(path) { eprintln("jq: error: Could not open file "+path+": Is a directory"); file_error=true; continue }
  a.text.b=input(path); let b=a.text.b; var line=1; a.filename=name; let tail=a.n[queue*4+2]
  a.closed=0
  var prefix=0
  if o.lines==0 && b.len()>0 && b[0]==239 { prefix=1; if b.len()>1 && b[1]==187 { prefix=2; if b.len()>2 && b[2]==191 { prefix=3 } } }
  if o.slurp!=0 || (b.len()>prefix && b[b.len()-1]!=10) { a.closed=1 }
  if o.lines!=0 {
   if o.slurp!=0 {
    raw.push_str(rawtext(b,0,b.len())); var nl=b.find_byte(10,0)
    while nl>=0 { a.line+=1; nl=b.find_byte(10,nl+1) }; continue
   }
   var i=0
   while i<b.len() {
    var end=b.find_byte(10,i); if end<0 { pending=pending+rawtext(b,i,b.len()-i); raw_line=line-1; break }
    let x=string(mut a,pending+rawtext(b,i,end-i)); pending=""; value.add(mut a,queue,line,x); i=end+1; line+=1
   }
  } else if files.len()==1 {
   // The only source stays live until the slurp or input feed is exhausted.
   var cur=stream.cursor(); var parser=query.init(b); parser.borrow=1
   while cur.pos<parser.b.len() { stream.next_document(mut a,queue,parser.b,o.mode,o.seq,mut cur,mut parser) }
  } else { stream.documents(mut a,queue,b,o.mode,o.seq) }
  if file_error && stop<0 && a.n[queue*4+2]!=tail { stop=first(a,queue); if tail!=0 { stop=a.e[tail+2] } }
  if files.len()>1 || (reads && a.closed!=0 && o.slurp==0) {
   var j=first(a,queue); if tail!=0 { j=a.e[tail+2] }
   while j!=0 { let info=node(mut a,25,name); add_info(mut a,info,a.e[j]); a.e[j]=0-info; j=a.e[j+2] }
  }
 }
 if str.len(pending)>0 {
  let x=string(mut a,pending); let info=node(mut a,25,a.filename); add_info(mut a,info,raw_line); value.add(mut a,queue,0-info,x)
 }
 a.input=first(a,queue)
 if o.nullin!=0 && o.slurp==0 { rc=emit(mut o,mut a,q,0,"<unknown>"); if file_error { return 2 }; return rc }
 while a.input!=0 {
  let j=a.input; value.location(mut a,a.e[j]); let x=a.e[j+1]; a.input=a.e[j+2]
  if kind(a,x)==18 {
   // An explicit slurping input reports its parse fault through the
   // evaluator (so try can catch it), even in sequence mode.
   if o.nullin!=0 && o.slurp!=0 { a.input=j; a.e[j+2]=0; return emit(mut o,mut a,q,0,"<unknown>") }
   if o.seq!=0 { eprintln("jq: ignoring parse error: "+a.text.get(x)); continue }
   eprintln("jq: parse error: "+a.text.get(x)); if file_error { return 2 }; return 5
  }
  if o.slurp!=0 { push(mut a,arr,x) } else {
   rc=emit(mut o,mut a,q,x,"<unknown>")
   if a.halt!=0 || j==stop { break }; if rc!=0 { a.err=""; a.thrown=0; o.last= -1 }
  }
 }
 if o.slurp!=0 {
  var x=arr; if o.lines!=0 { x=string(mut a,raw.to_str()) }
  if o.nullin!=0 { let one=node(mut a,7,""); value.add(mut a,one,a.line,x); a.input=first(a,one); x=0 }
  rc=emit(mut o,mut a,q,x,"<unknown>")
 }; if file_error { return 2 }; rc
}
fn add_info(mut a:Store,info:i64,line:i64) { value.add(mut a,info,line,0) }
fn flags(s:str)->str {
 if str.eq(s,"--color-output") { return "-C" }
 if str.eq(s,"--compact-output") { return "-c" }; if str.eq(s,"--raw-output") { return "-r" }; if str.eq(s,"--join-output") { return "-j" }
 if str.eq(s,"--ascii-output") { return "-a" }; if str.eq(s,"--sort-keys") { return "-S" }; if str.eq(s,"--slurp") { return "-s" }
 if str.eq(s,"--raw-input") { return "-R" }; if str.eq(s,"--null-input") { return "-n" }; if str.eq(s,"--exit-status") { return "-e" }
 if str.eq(s,"--binary") { return "-b" }; if str.eq(s,"--unbuffered") { return "-u" }; if str.eq(s,"--monochrome-output") { return "-M" }; if str.eq(s,"--from-file") { return "-f" }; s
}
fn main()->i64 {
 var a=value.init(); var o=Options{unbuffered:0,color:0,seq:0,mode:0,raw:0,sep:10,slurp:0,lines:0,nullin:0,status:0,last: -1,output:Bytes.with_capacity(8192)}
 let args=node(mut a,6,""); let positional=node(mut a,5,""); let named=node(mut a,6,"")
 let kp=string(mut a,"positional"); let kn=string(mut a,"named"); value.put(mut a,args,kp,positional); value.put(mut a,args,kn,named)
 var mode=0
 for arg in 1..sys.argc() { let text=sys.arg(arg); if !str.is_valid_utf8(text) { return bad_arg(text,arg) } }
 let dirs=node(mut a,5,""); value.bind(mut a,"@libraries",dirs)
 var src="."; var files=StrVec.new(); var filter=false; var opts=true; var i=1
 while i<sys.argc() {
  var s=sys.arg(i); i+=1
  if opts && str.eq(s,"--") { opts=false; continue }
  if opts && str.starts_with(s,"-") && str.len(s)>1 && !value.digit(str.byte_at(s,1)) && str.byte_at(s,1)!=46 {
   if str.eq(s,"-h") || str.eq(s,"--help") { help.show(); return 0 }
   if str.eq(s,"--build-configuration") { println("hjq: Grace native"); return 0 }
   if str.eq(s,"--args") { mode=1; continue }; if str.eq(s,"--jsonargs") { mode=2; continue }
   var attached=false; var name=""
   if str.starts_with(s,"--arg=") || str.starts_with(s,"--argjson=") || str.starts_with(s,"--slurpfile=") || str.starts_with(s,"--rawfile=") {
    let eq=str.find(s,"="); name=str.slice(s,eq+1,str.len(s)); s=str.slice(s,0,eq); attached=true
   }
   if str.eq(s,"--arg") || str.eq(s,"--argjson") || str.eq(s,"--rawfile") || str.eq(s,"--slurpfile") {
    if !attached && i<sys.argc() { name=sys.arg(i); i+=1 }
    if i>=sys.argc() { return usage("flag '"+s+"' needs two values") }
    let text=sys.arg(i); i+=1; var v=0
    if value.lookup(a,named,name)!=0 { continue }
    if str.eq(s,"--arg") { v=string(mut a,text) } else if str.eq(s,"--argjson") {
     var parser=query.init(Bytes.from_str(strip_bom(text))); v=query.json(mut parser,mut a); query.skip(mut parser)
     if str.len(a.err)>0 || parser.i!=parser.b.len() { return usage("invalid JSON text passed to --argjson") }
    } else {
     let prefix="hjq: Bad JSON in "+s+" "+name+" "+text+": "
     if !fs.exists(text) { eprintln(prefix+"Could not open "+text+": No such file or directory"); return 2 }
     let data=fs.read_bytes(text)
     if str.eq(s,"--rawfile") { v=string(mut a,rawtext(data,0,data.len())) } else {
      let docs=node(mut a,7,""); stream.documents(mut a,docs,data,0,0); v=node(mut a,5,""); var j=first(a,docs)
      while j!=0 { let item=a.e[j+1]; if kind(a,item)==18 { eprintln(prefix+a.text.get(item)); return 2 }; push(mut a,v,item); j=a.e[j+2] }
     }
    }
    if value.lookup(a,named,name)==0 { let key=string(mut a,name); value.put(mut a,named,key,v); value.bind(mut a,"$"+name,v) }; continue
   }
   if str.eq(s,"--version") || str.eq(s,"-V") { println("hjq 0.1.2"); return 0 }
   if str.eq(s,"--unbuffered") { o.unbuffered=1; continue }
   if str.eq(s,"--seq") { o.seq=1; continue }
   if str.eq(s,"--stream") { o.mode=1; continue }; if str.eq(s,"--stream-errors") { o.mode=2; continue }
   if str.eq(s,"--raw-output0") { o.raw=1; o.sep=0; continue }
   if str.eq(s,"--tab") { a.indent= -1; continue }
   if str.eq(s,"--indent") || str.starts_with(s,"--indent=") {
    if str.eq(s,"--indent") { if i==sys.argc() { return usage("flag '--indent' needs a value") }; a.indent=indent(sys.arg(i)); i+=1 } else { a.indent=indent(str.slice(s,9,str.len(s))) }
    if a.indent>7 { return usage("--indent takes a number between -1 and 7") }; continue
   }
   if str.starts_with(s,"-L") || str.eq(s,"--library-path") {
    var dir=""; if str.starts_with(s,"-L") && str.len(s)>2 { dir=str.slice(s,2,str.len(s)) } else { if i>=sys.argc() { return usage("flag '"+s+"' needs a value") }; dir=sys.arg(i); i+=1 }
    let d=string(mut a,dir); push(mut a,dirs,d); continue
   }
   let f=flags(s)
   if str.starts_with(f,"--") {
    let eq=str.find(f,"=")
    if eq>=0 { let flag=str.slice(f,0,eq); if !str.eq(flag,flags(flag)) { return usage("flag '"+flag+"' takes no value (got '"+str.slice(f,eq+1,str.len(f))+"')") } }
    return usage("unknown flag '"+f+"'")
   }
   for j in 1..str.len(f) {
    let c=str.byte_at(f,j)
    if c==67 { o.color=1 } else if c==77 { o.color=0 } else if c==99 { a.compact=1 } else if c==114 { o.raw=1 } else if c==106 { o.raw=1; if o.sep!=0 { o.sep= -1 } } else if c==97 { a.ascii=1 } else if c==83 { a.sorted=1 } else if c==115 { o.slurp=1 } else if c==82 { o.lines=1 } else if c==110 { o.nullin=1 } else if c==101 { o.status=1 } else if c==102 {
     var file=str.slice(f,j+1,str.len(f)); if str.len(file)==0 { if i>=sys.argc() { return usage("flag '"+s+"' needs a value") }; file=sys.arg(i); i+=1 }
     if !fs.exists(file) { eprintln("hjq: Could not open "+file+": No such file or directory"); return 2 }
     src=strip_bom(fs.read_bytes(file).to_str()); if !str.is_valid_utf8(src) { eprintln("jq: error: the filter file is not UTF-8\njq: 1 compile error"); return 3 }; filter=true; break
    } else if c!=77 && c!=98 { return usage("unknown flag '-"+str.slice(f,j,j+1)+"'") }
   }
  } else if !filter { src=s; filter=true } else if mode==1 { let v=string(mut a,s); push(mut a,positional,v) } else if mode==2 {
   var parser=query.init(Bytes.from_str(strip_bom(s))); let v=query.json(mut parser,mut a); query.skip(mut parser); if str.len(a.err)>0 || parser.i!=parser.b.len() { return usage("invalid JSON text passed to --jsonargs") }; push(mut a,positional,v)
  } else { if !opts && str.eq(s,"-") { files.push("./-") } else { files.push(s) } }
 }
 if value.size(a,dirs)==0 {
  let home=string(mut a,"~/.jq"); let jq=string(mut a,"$"+"ORIGIN/../lib/jq"); let lib=string(mut a,"$"+"ORIGIN/../lib")
  push(mut a,dirs,home); push(mut a,dirs,jq); push(mut a,dirs,lib)
 }
 value.bind(mut a,"$"+"ARGS",args)
 if files.len()==0 { files.push("-") }
 var p=query.init(Bytes.from_str(src)); query.skip_query(mut p)
 if p.i==p.b.len() { eprintln("jq: error: Top-level program not given (try \".\")\njq: 1 compile error"); return 3 }
 let meta=node(mut a,6,""); let deps=node(mut a,5,""); modules.imports(mut a,mut p,meta,deps,0)
 if str.len(a.err)>0 { eprintln("jq: error: "+a.err+"\n\njq: 1 compile error"); return 3 }
 let q=query.expr(mut p,mut a,1); query.skip(mut p)
 if str.len(a.err)>0 || p.i!=p.b.len() {
  if str.len(a.err)==0 { a.err=query.trailing(p) }
  diagnostics.syntax(src,a.err,p.i); return 3
 }
 let unknown=signatures.unknown(a)
 if str.len(unknown)>0 {
  diagnostics.undefined(src,unknown); return 3
 }
 eval.compile(mut a,q)
 let rc=process(mut o,mut a,q,files)
 io.flush()
 if o.output.len()>0 { fs.write_bytes("/dev/stdout",o.output) }
 if a.halt!=0 { if a.status<0 { if o.status!=0 { return 0-a.status }; return 0 }; return a.status }
 if rc!=0 { return rc }; if o.status!=0 { if o.last<0 { return 4 }; if o.last<=1 { return 1 } }; 0
}
