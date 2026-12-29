use std.str
use value.{Store,node,add,push,number,string,first,kind,size,fail}
use query

fn event(mut a:Store,queue:i64,line:i64,path:i64,value:i64) {
 let row=node(mut a,5,""); push(mut a,row,path); if value>=0 { push(mut a,row,value) }; add(mut a,queue,line,row)
}
fn child(mut a:Store,p:i64,k:i64)->i64 {
 let path=node(mut a,5,""); var j=first(a,p)
 while j!=0 { let v=a.e[j+1]; push(mut a,path,v); j=a.e[j+2] }; push(mut a,path,k); path
}
pub fn tostream(mut a:Store,queue:i64,line:i64,path:i64,x:i64) {
 if size(a,x)==0 { event(mut a,queue,line,path,x); return }
 var j=first(a,x); var i=0; var p=path
 while j!=0 {
  var key=a.e[j]; if kind(a,x)==5 { key=number(mut a,i) }
  p=child(mut a,path,key); let v=a.e[j+1]; tostream(mut a,queue,line,p,v); j=a.e[j+2]; i+=1
 }; event(mut a,queue,line,p,-1)
}
fn position(line:i64,col:i64)->str { " at line "+str.from_i64(line)+", column "+str.from_i64(col) }
fn error(mut a:Store,queue:i64,line:i64,mode:i64,msg:str,path:i64) {
 if mode==2 {
  let row=node(mut a,5,""); let text=string(mut a,msg); push(mut a,row,text); push(mut a,row,path); add(mut a,queue,line,row)
 } else { let fault=node(mut a,18,msg); add(mut a,queue,line,fault) }
}
// Queue errors alongside input values so that `try input` can recover and
// continue reading the next token from the same source.
pub fn documents(mut a:Store,queue:i64,b:Bytes,mode:i64,seq:i64) {
 var cur=cursor(); var p=query.init(b)
 while cur.pos<b.len() { next_document(mut a,queue,b,mode,seq,mut cur,mut p) }
}
pub struct Cursor { pub offset:i64, pub pos:i64, pub line:i64, pub col:i64, pub abandoned:i64 }
pub fn cursor()->Cursor { Cursor{offset:0,pos:0,line:1,col:0,abandoned:1} }
pub fn next_document(mut a:Store,queue:i64,b:Bytes,mode:i64,seq:i64,mut cur:Cursor,mut p:query.Parser) {
 let root=node(mut a,5,""); p.depth=0; var pos=cur.pos; var line=cur.line; var col=cur.col
 p.i=pos; p.seq=seq; cur.pos=b.len()
 if pos==0 && cur.offset==0 && b.len()>0 && b[0]==239 {
  if b.len()==1 || (b.len()==2 && b[1]==187) { return }
  if b[1]!=187 || b[2]!=191 { var ln=0; if b.find_byte(10,0)>=0 { ln=1 }; error(mut a,queue,ln,mode,"Malformed BOM",root); return }
  p.i=3; pos=3
 }
 var abandoned=seq!=0 && cur.abandoned!=0
 while p.i<b.len() {
  if abandoned {
   let next=b.find_byte(30,p.i)
   if next<0 {
    while pos<b.len() { if b[pos]==10 { line+=1; col=0 } else { col+=1 }; pos+=1 }
    error(mut a,queue,line-1,mode,"Unfinished abandoned text at EOF"+position(line,col),root); break
   }; p.i=next; abandoned=false
  }
  if seq!=0 && b[p.i]==30 { p.i+=1; continue }
  query.skip(mut p); if p.i>=b.len() { break }
  if seq!=0 && b[p.i]==30 { continue }
  let start=p.i; let x=query.json(mut p,mut a)
  if p.i==start { p.i+=1 }
  var reason=a.err; a.err=""; var suffix=""; var skip=false
  if seq!=0 {
   let rs=b.find_byte(30,start)
   if rs>=0 && (p.i>rs || (p.i==rs && str.len(reason)>0 && b[rs-1]!=10)) {
    p.i=rs+1; reason="Truncated value"
    if mode!=0 && b[start]==34 { reason="Invalid numeric literal" }
    if b[start]==91 && rs>0 && b[rs-1]==10 && mode==0 { skip=true }
   } else if str.len(reason)>0 { suffix=" (need RS to resync)"; abandoned=true }
   else if mode==0 && kind(a,x)==3 && (p.i==b.len() || p.i==rs) {
    reason="Potentially truncated top-level numeric value"
    if p.i==b.len() { reason=reason+" at EOF" } else { p.i+=1 }
   }
  }
  while pos<p.i { if b[pos]==10 { line+=1; col=0 } else if b[pos]<128 || b[pos]>=192 { col+=1 }; pos+=1 }
  if skip { continue }
  if col>0 && start+2<b.len() && b[start]==239 && b[start+1]==187 && b[start+2]==191 && str.len(reason)>0 { col+=1 }
  // Blood's document_line counts the rest of the current 64 KiB read,
  // not a newline in the following read.
  let nl_after=b.find_byte(10,pos); var ln=line
  if col==0 || nl_after<0 || (cur.offset+nl_after)/65536!=(cur.offset+pos-1)/65536 { ln-=1 }
  if str.len(reason)>0 {
   var path=root
   if mode!=0 && kind(a,x)>=5 {
    let tail=a.n[x*4+2]
    if kind(a,x)==5 {
     var idx=size(a,x)
     if str.eq(reason,"Objects must consist of key:value pairs") { reason="Unmatched '}' in the middle of an array"; idx-=1 }
     else if tail!=0 && str.eq(reason,"Unfinished JSON term at EOF") {
      var j=first(a,x); var i=0
      while j!=tail { let k=number(mut a,i); let sub=child(mut a,root,k); tostream(mut a,queue,ln,sub,a.e[j+1]); j=a.e[j+2]; i+=1 }; idx=i
     }
     let k=number(mut a,idx); path=child(mut a,root,k)
    } else if tail!=0 { path=child(mut a,root,a.e[tail]) }
   }
   error(mut a,queue,ln,mode,reason+position(line,col)+suffix,path)
   if seq==0 {
    if p.i>=b.len() { break }
    if col>0 { let nl=b.find_byte(10,p.i); if nl<0 { break }; p.i=nl+1; pos=p.i; col=0 }
   }
  } else if mode!=0 { tostream(mut a,queue,ln,root,x) } else { add(mut a,queue,ln,x) }
  cur.pos=p.i; cur.line=line; cur.col=col; cur.abandoned=0
  if abandoned { cur.abandoned=1 }; return
 }
}
