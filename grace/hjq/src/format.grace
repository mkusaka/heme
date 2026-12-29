use std.str
use std.enc
use value.{string,fail,type_name}
use value.{Store,kind,first,size,compare_text}
fn escape(mut b:Bytes,c:i64) {
 b.push_str("\\u")
 for j in 0..4 { b.push(str.byte_at("0123456789abcdef",(c>>(12-j*4))&15)) }
}
pub fn quote(mut b:Bytes,s:str,ascii:i64,raw:bool) {
 if !raw { b.push(34) }
 var i=0
 let n=str.len(s)
 while i<n {
  var c=str.byte_at(s,i); i+=1
  if c==255 { c=0 }
  if raw { b.push(c) } else if c==34 || c==92 { b.push(92); b.push(c) } else if c<32 || c==127 {
   let e=match c { 8=>98,9=>116,10=>110,12=>102,13=>114,_=>0 }
   if e!=0 { b.push(92); b.push(e) } else { escape(mut b,c) }
  } else if c>=128 && ascii!=0 {
   var m=1
   if c>=240 { m=3; c=c&7 } else if c>=224 { m=2; c=c&15 } else { c=c&31 }
   while m>0 && i<n { c=c*64+(str.byte_at(s,i)&63); i+=1; m-=1 }
   if c>=65536 { c-=65536; escape(mut b,55296+(c>>10)); c=56320+(c&1023) }
   escape(mut b,c)
  } else { b.push(c) }
 }
 if !raw { b.push(34) }
}
fn newline(a:Store,mut b:Bytes,d:i64) {
 b.push(10)
 if a.indent<0 { for i in 0..d { b.push(9) } } else { for i in 0..d*a.indent { b.push(32) } }
}
pub fn ordered(a:Store,x:i64,sort:bool)->Vec[i64] {
 var v:Vec[i64]=Vec.with_capacity(size(a,x))
 var j=first(a,x)
 while j!=0 {
  var i=v.len(); v.push(j)
  if sort {
   let s=a.text.get(a.e[j])
   while i>0 && compare_text(s,a.text.get(a.e[v[i-1]]))<0 { v[i]=v[i-1]; i-=1 }
   v[i]=j
  }; j=a.e[j+2]
 }
 v
}
fn ansi(mut b:Bytes,code:str) { b.push(27); b.push(91); b.push_str(code); b.push(109) }
pub fn colored(a:Store,mut b:Bytes,x:i64,d:i64,pretty:bool) {
 let t=kind(a,x)
 if t<5 || size(a,x)==0 || d>=256 {
  ansi(mut b,match t { 0=>"0;90",4=>"0;32",5=>"1;39",6=>"1;39",_=>"0;39" })
  write(a,mut b,x,d,pretty); ansi(mut b,"0"); return
 }
 ansi(mut b,"1;39"); var start=91; if t==6 { start=123 }; b.push(start)
 let ids=ordered(a,x,t==6 && a.sorted!=0)
 for i in 0..ids.len() {
  let j=ids[i]; if i>0 { b.push(44) }; if pretty { newline(a,mut b,d+1) }
  if t==6 {
   ansi(mut b,"0"); ansi(mut b,"1;34"); quote(mut b,a.text.get(a.e[j]),a.ascii,false); ansi(mut b,"0"); ansi(mut b,"1;39")
   b.push(58); if pretty { b.push(32) }; ansi(mut b,"0")
  }
  colored(a,mut b,a.e[j+1],d+1,pretty); ansi(mut b,"1;39")
 }
 if pretty { newline(a,mut b,d) }; ansi(mut b,"1;39"); b.push(start+2); ansi(mut b,"0")
}
pub fn write(a:Store,mut b:Bytes,x:i64,d:i64,pretty:bool) {
 render(a,mut b,x,d,pretty,a.ascii,a.sorted)
}
fn scalar_text(a:Store,mut b:Bytes,x:i64,ascii:i64,quoted:bool) {
 let span=a.text.spans[x]
 if span>=0 {
  if quoted { b.push(34) }
  let n=span&4294967295; let base=b.len()
  if n>0 { b.reserve(n); b.set_len(base+n); b.copy_from(base,a.text.b,span>>32,n) }
  if quoted { b.push(34) }; return
 }
 let s=a.text.owned.get(-1-span)
 if quoted { quote(mut b,s,ascii,false) } else { b.push_str(s) }
}
fn render(a:Store,mut b:Bytes,x:i64,d:i64,pretty:bool,ascii:i64,sorted:i64) {
 if a.depth[x]>256 { deep(a,mut b,x,d,pretty,ascii,sorted); return }
 let t=kind(a,x)
 if t<=4 { scalar_text(a,mut b,x,ascii,t==4); return }
 var start=91; if t==6 { start=123 }; b.push(start)
 if t==6 && sorted!=0 {
  let ids=ordered(a,x,true)
  for i in 0..ids.len() {
   let j=ids[i]; if i>0 { b.push(44) }; if pretty { newline(a,mut b,d+1) }
   scalar_text(a,mut b,a.e[j],ascii,true); b.push(58); if pretty { b.push(32) }
   render(a,mut b,a.e[j+1],d+1,pretty,ascii,sorted)
  }
 } else {
  var j=first(a,x)
  while j!=0 {
   if pretty { newline(a,mut b,d+1) }
   if t==6 { scalar_text(a,mut b,a.e[j],ascii,true); b.push(58); if pretty { b.push(32) } }
   render(a,mut b,a.e[j+1],d+1,pretty,ascii,sorted); j=a.e[j+2]; if j!=0 { b.push(44) }
  }
 }
 if pretty && size(a,x)>0 { newline(a,mut b,d) }; b.push(start+2)
}
// Explicit stack for constructed documents that exceed native recursion depth.
fn deep(a:Store,mut b:Bytes,x:i64,d:i64,pretty:bool,ascii:i64,sorted:i64) {
 var stack:Vec[i64]=Vec.new(); stack.push(x); var level=d
 while stack.len()>0 {
  let v=stack.pop()
  if v== -1 { b.push(44); continue }
  if v== -2 { if pretty { newline(a,mut b,level) }; continue }
  if v== -3 { b.push(58); if pretty { b.push(32) }; continue }
  if v<0 { level-=1; if pretty { newline(a,mut b,level) }; b.push(0-v); continue }
  if a.depth[v]<=256 { render(a,mut b,v,level,pretty,ascii,sorted); continue }
  let obj=kind(a,v)==6
  if obj { b.push(123); stack.push(-125) } else { b.push(91); stack.push(-93) }; level+=1
  let ids=ordered(a,v,obj && sorted!=0); var i=ids.len()
  while i>0 { i-=1; let j=ids[i]; stack.push(a.e[j+1]); if obj { stack.push(-3); stack.push(a.e[j]) }; stack.push(-2); if i>0 { stack.push(-1) } }
 }
}
pub fn dump(a:Store,x:i64)->str { var b=Bytes.new(); render(a,mut b,x,0,false,0,0); b.to_str() }
pub fn preview(a:Store,x:i64,limit:i64)->str {
 var s=dump(a,x)
 if str.len(s)>limit {
  var close=""; let t=kind(a,x)
  if t==4 { close="\"" } else if t==5 { close="]" } else if t==6 { close="}" }
  var n=limit-3-str.len(close)
  while n>0 && (str.byte_at(s,n)&192)==128 { n-=1 }
  s=str.slice(s,0,n)+"..."+close
 }
 s
}
pub fn desc(a:Store,x:i64)->str {
 type_name(a,x)+" ("+preview(a,x,14)+")"
}
fn cell(mut a:Store,x:i64,fmt:str,mut b:Bytes) {
 let t=kind(a,x); let shell=str.eq(fmt,"sh"); let csv=str.eq(fmt,"csv")
 if t>=5 {
  if shell { fail(mut a,desc(a,x)+" can not be escaped for shell") } else { fail(mut a,desc(a,x)+" is not valid in a csv row") }; return
 }
 if t==0 && !shell { return }
 if t!=4 { scalar_text(a,mut b,x,0,false); return }
 let s=a.text.get(x)
 if shell { b.push(39) } else if csv { b.push(34) }
 for i in 0..str.len(s) {
  let c=str.byte_at(s,i)
  if csv { if c==34 { b.push(34) }; b.push(c) }
  else if c==255 { b.push_str("\\0") }
  else if shell { if c==39 { b.push_str("'\\''") } else { b.push(c) } }
  else if c==92 { b.push_str("\\\\") } else if c==9 { b.push_str("\\t") }
  else if c==13 { b.push_str("\\r") } else if c==10 { b.push_str("\\n") } else { b.push(c) }
 }
 if shell { b.push(39) } else if csv { b.push(34) }
}
pub fn rawtext(b:Bytes,i:i64,n:i64)->str {
 var buf=Bytes.with_capacity(n); raw_into(mut buf,b,i,n); buf.to_str()
}
pub fn raw_into(mut buf:Bytes,b:Bytes,i:i64,n:i64) {
 var j=i
 while j<i+n {
  let c=b[j]; j+=1
  if c==0 { buf.push(255); continue }
  if c<128 { buf.push(c); continue }
  var m=1; var lo=128; var hi=191
  if c<194 || c>244 { buf.push_str("�"); continue }
  if c>=240 { m=3 } else if c>=224 { m=2 }
  if c==224 { lo=160 }; if c==237 { hi=159 }; if c==240 { lo=144 }; if c==244 { hi=143 }
  let start=j-1
  if j+m>i+n { buf.push_str("�"); break }
  let invalid=b[j]<lo || b[j]>hi
  while m>0 && b[j]>=128 && b[j]<=191 { j+=1; m-=1 }
  if m>0 || invalid { buf.push_str("�") } else { for k in start..j { buf.push(b[k]) } }
 }
}
pub fn encode(mut a:Store,x:i64,op:str)->i64 {
 let fmt=str.slice(op,1,str.len(op)); var b=Bytes.new()
 if str.eq(fmt,"csv") || str.eq(fmt,"tsv") || str.eq(fmt,"sh") {
  if kind(a,x)!=5 {
   if str.eq(fmt,"sh") { cell(mut a,x,fmt,mut b); let result=b.to_str(); return string(mut a,result) }
   fail(mut a,desc(a,x)+" cannot be "+fmt+"-formatted, only array"); return 0
  }
  var sep=44; if str.eq(fmt,"tsv") { sep=9 }; if str.eq(fmt,"sh") { sep=32 }
  var j=first(a,x)
  while j!=0 {
   if j!=first(a,x) { b.push(sep) }; let v=a.e[j+1]; cell(mut a,v,fmt,mut b); j=a.e[j+2]
  }; let result=b.to_str(); return string(mut a,result)
 }
 var s=a.text.get(x); if kind(a,x)!=4 { s=dump(a,x) }
 if str.eq(fmt,"html") {
  let text=str.replace_all(str.replace_all(str.replace_all(s,"&","&amp;"),"<","&lt;"),">","&gt;")
  return string(mut a,str.replace_all(str.replace_all(text,"'","&apos;"),"\"","&quot;"))
 }
 if str.eq(fmt,"base64d") {
  let input=string(mut a,s); let n=str.len(s); var m=0
  while m<n && str.byte_at(s,m)!=61 {
   let c=str.byte_at(s,m)
   if !((c>=65 && c<=90) || (c>=97 && c<=122) || (c>=48 && c<=57) || c==43 || c==47) { fail(mut a,desc(a,input)+" is not valid base64 data"); return 0 }; m+=1
  }
  if m%4==1 { fail(mut a,desc(a,input)+" trailing base64 byte found"); return 0 }
  let data=enc.base64_decode(str.slice(s,0,m)+str.repeat("=",(4-m%4)%4))
  return string(mut a,rawtext(data,0,data.len()))
 }
 let hex="0123456789ABCDEF"
 for i in 0..str.len(s) {
  var c=str.byte_at(s,i); if c==255 { c=0 }
  if str.eq(fmt,"base64") || (c>=65 && c<=90) || (c>=97 && c<=122) || (c>=48 && c<=57) || c==45 || c==46 || c==95 || c==126 { b.push(c) } else { b.push(37); b.push(str.byte_at(hex,c>>4)); b.push(str.byte_at(hex,c&15)) }
 }
 if str.eq(fmt,"base64") { return string(mut a,enc.base64_encode_bytes(b)) }
 if str.eq(fmt,"uri") { return string(mut a,b.to_str()) }
 fail(mut a,fmt+" is not a valid format"); 0
}
