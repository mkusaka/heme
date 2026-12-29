use std.str
use std.collections.{StrMap}
// Positive slots borrow a byte span in the active input batch, negative
// slots refer to owned text, and zero is empty. No allocation for a stream.
pub struct Text { pub b:Bytes, pub spans:Vec[i64], pub owned:StrVec }
impl Text {
 pub fn len(self)->i64 { self.spans.len() }
 // Grace only propagates ownership for a single expression ending in
 // get_str (llvm_codegen.fn_returns_owned_str). Both branches allocate.
 pub fn get(self,i:i64)->str { self.get_str(i) }
 pub fn get_str(self,i:i64)->str {
  let slot=self.spans[i]
  if slot<0 { return self.owned.get(-1-slot) }
  self.b.slice_str(slot>>32,slot&4294967295)
 }
}
// Node columns: kind, first edge, last edge, size. Edges hold key, value, next.
// Scalars 0..2 are interned null, false and true. Kind 7 is an output stream.
pub struct Store {
 pub code:Vec[i64], pub constants:Bytes, pub diagnostics:Bytes, pub test_key:StrVec, pub program:Vec[i64], pub transitions:Vec[i64],
 pub retry:i64, pub forced:i64, pub owned:i64, pub tail_update:i64, pub slots:StrMap,
 pub depth: Vec[i64], pub n: Vec[i64], pub e: Vec[i64], pub text: Text, pub err: str,
 pub compact: i64, pub indent: i64, pub ascii: i64, pub sorted: i64, pub env:i64, pub thrown:i64, pub budget:i64, pub input:i64, pub closed:i64, pub line:i64, pub filename:str, pub calls:i64, pub halt:i64, pub status:i64, pub breaking:i64, pub trace:i64
}
fn alloc(mut a:Store,k:i64,slot:i64)->i64 {
 let id=a.text.len()
 a.depth.push(0); a.text.spans.push(slot); a.n.push(k); a.n.push(0); a.n.push(0); a.n.push(0)
 id
}
pub fn span(mut a:Store,k:i64,start:i64,n:i64)->i64 {
 alloc(mut a,k,(start<<32)|n)
}
pub fn node(mut a:Store,k:i64,s:str)->i64 {
 var slot=0
 if str.len(s)!=0 { slot= -1-a.text.owned.len(); a.text.owned.push(s) }
 alloc(mut a,k,slot)
}
pub fn init()->Store {
 var n:Vec[i64]=Vec.new()
 var e:Vec[i64]=Vec.new()
 e.push(0)
 var depths:Vec[i64]=Vec.new()
 var code:Vec[i64]=Vec.new(); var table:Vec[i64]=Vec.new()
 var a=Store{code:Vec.new(),constants:Bytes.new(),diagnostics:Bytes.new(),test_key:StrVec.new(),program:code,transitions:table,retry:0,forced:0,owned:0,tail_update:0,slots:StrMap.new(),depth:depths,n:n,e:e,text:Text{b:Bytes.new(),spans:Vec.new(),owned:StrVec.new()},err:"",compact:0,indent:2,ascii:0,sorted:0,env:0,thrown:0,budget:0,input:0,closed:0,line:0,filename:"",calls:0,halt:0,status:0,breaking:0,trace:0}
 node(mut a,0,"null"); node(mut a,1,"false"); node(mut a,2,"true")
 a
}
pub fn bind(mut a:Store,name:str,v:i64) {
 let k=string(mut a,name)
 let j=a.e.len(); a.e.push(k); a.e.push(v); a.e.push(a.env); a.env=j
}
pub fn location(mut a:Store,key:i64) {
 if key>=0 { a.line=key; return }
 let info=0-key; a.filename=a.text.get(info); a.line=a.e[first(a,info)]
}
pub fn resolve(a:Store,name:str)->i64 {
 var j=a.env
 while j!=0 { let key=a.text.get(a.e[j]); if str.eq(key,name) { return a.e[j+1] }; j=a.e[j+2] }; -1
}
pub fn kind(a:Store,x:i64)->i64 { a.n[x*4] }
pub fn size(a:Store,x:i64)->i64 { a.n[x*4+3] }
pub fn first(a:Store,x:i64)->i64 { a.n[x*4+1] }
pub fn add(mut a:Store,x:i64,key:i64,v:i64) {
 if (kind(a,x)==5 || kind(a,x)==6) && a.depth[x]<=a.depth[v] {
  a.depth[x]=a.depth[v]+1
  if a.depth[x]>65536 { fail(mut a,"Path too deep"); return }
 }
 let j=a.e.len()
 let tail=a.n[x*4+2]
 if tail==0 { a.n[x*4+1]=j } else { a.e[tail+2]=j }
 a.n[x*4+2]=j; a.n[x*4+3]+=1
 a.e.push(key); a.e.push(v); a.e.push(0)
}
pub fn push(mut a:Store,x:i64,v:i64) {
 var key=0; if a.trace!=0 && kind(a,x)==7 { key=a.trace }; add(mut a,x,key,v)
}
pub fn lookup(a:Store,x:i64,s:str)->i64 {
 if a.owned!=0 && x==a.owned { return a.slots.get_or(s,0) }
 var j=first(a,x)
 let n=str.len(s)
 while j!=0 {
  let id=a.e[j]; let slot=a.text.spans[id]
  if slot<0 { let key=a.text.get(id); if str.eq(key,s) { return j } }
  else if n==(slot&4294967295) {
   let start=slot>>32; var i=0
   while i<n && a.text.b[start+i]==str.byte_at(s,i) { i+=1 }; if i==n { return j }
  }; j=a.e[j+2]
 }
 0
}
pub fn put(mut a:Store,x:i64,key:i64,v:i64) {
 let slot=a.text.spans[key]; var j=first(a,x)
 if slot>=0 && a.owned!=x {
  let n=slot&4294967295; let start=slot>>32
  while j!=0 {
   let other=a.text.spans[a.e[j]]
   if other<0 { let name=a.text.get(key); j=lookup(a,x,name); break }
   if n==(other&4294967295) {
    let base=other>>32; var i=0
    while i<n && a.text.b[start+i]==a.text.b[base+i] { i+=1 }; if i==n { break }
   }; j=a.e[j+2]
  }
 } else if j!=0 { let name=a.text.get(key); j=lookup(a,x,name) }
 if j==0 { add(mut a,x,key,v) } else { a.e[j+1]=v }
}
pub fn at(a:Store,x:i64,i:i64)->i64 {
 var p=i
 if p<0 { p+=size(a,x) }
 if p<0 || p>=size(a,x) { return 0 }
 var j=first(a,x)
 while p>0 { j=a.e[j+2]; p-=1 }
 a.e[j+1]
}
pub fn number(mut a:Store,i:i64)->i64 { let text=str.from_i64(i); node(mut a,3,text) }
pub fn string(mut a:Store,s:str)->i64 { node(mut a,4,s) }
pub fn type_name(a:Store,x:i64)->str {
 match kind(a,x) { 0=>"null",1=>"boolean",2=>"boolean",3=>"number",4=>"string",5=>"array",_=>"object" }
}
pub fn fail(mut a:Store,s:str) { if str.len(a.err)==0 { a.err=s } }
pub fn compare_text(x:str,y:str)->i64 {
 let n=str.len(x); let m=str.len(y)
 for i in 0..n {
  if i>=m { return 1 }
  var c=str.byte_at(x,i); var d=str.byte_at(y,i)
  if c==255 { c=0 }; if d==255 { d=0 }; if c!=d { return c-d }
 }; n-m
}
pub fn chars(s:str)->i64 {
 var n=0
 for i in 0..str.len(s) { let c=str.byte_at(s,i); if c<128 || c>=192 { n+=1 } }
 n
}
// FF cannot occur in valid UTF-8; use it for embedded NUL in StrVec.
pub fn scalar(mut b:Bytes,c:i64) {
 if c==0 { b.push(255) } else if c<128 { b.push(c) } else {
  if c<2048 { b.push(192+(c>>6)) } else {
   if c<65536 { b.push(224+(c>>12)) } else { b.push(240+(c>>18)); b.push(128+((c>>12)&63)) }
   b.push(128+((c>>6)&63))
  }
  b.push(128+(c&63))
 }
}
pub fn digit(c:i64)->bool { c>=48 && c<=57 }
pub fn decimal_text(s:str)->str {
 var minus=""
 var d=Bytes.new()
 var point=0
 var exp=0
 var i=0
 let n=str.len(s)
 if str.byte_at(s,0)==45 { minus="-"; i+=1 }
 var frac=false
 while i<n {
  let c=str.byte_at(s,i); i+=1
  if c==46 { frac=true } else if digit(c) { d.push(c); if frac { point+=1 } } else {
   exp=str.parse_i64_or(str.slice(s,i,n),0); break
  }
 }
 var j=0
 while j+1<d.len() && d[j]==48 { j+=1 }
 let m=d.len()-j
 if m==0 || exp>100000000 || exp< -100000000 { return str.slice(s,0,n) }
 let k=m+exp-point
 let digits=d.slice_str(j,m)
 if exp>point || k<= -6 {
  var t=d.slice_str(j,1)
  if m>1 { t=t+"."+d.slice_str(j+1,m-1) }
  if k>0 { return minus+t+"E+"+str.from_i64(k-1) }
  return minus+t+"E"+str.from_i64(k-1)
 }
 if k<=0 { return minus+"0."+str.repeat("0",0-k)+digits }
 if k==m { return minus+digits }
 minus+str.slice(digits,0,k)+"."+str.slice(digits,k,m)
}
