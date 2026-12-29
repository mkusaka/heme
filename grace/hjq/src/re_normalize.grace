use std.str
use value.{Store,fail,digit}
use regex

fn error(mut a:Store,why:str)->str { fail(mut a,"Regex failure: "+why); "" }
fn close(p:Bytes,start:i64)->i64 {
 var depth=1; var i=start; var cls=false
 while i<p.len() {
  let c=p[i]; if c==92 { i+=2; continue }
  if c==91 { cls=true } else if c==93 { cls=false } else if !cls {
   if c==40 { depth+=1 } else if c==41 { depth-=1; if depth==0 { return i } }
  }; i+=1
 }; -1
}
// Split an initial lookaround from the consuming pattern. The assertion has
// its own capture slots, which precede those of the main match.
pub fn assertion(mut a:Store,src:str,mut body:str,mut behind:bool,mut negative:bool)->str {
 let p=Bytes.from_str(src); if p.len()<3 || p[0]!=40 || p[1]!=63 { return src }
 var i=2; if p[i]==60 { i+=1; if i>=p.len() { return src } }
 if p[i]!=61 && p[i]!=33 { return src }
 behind=i==3; negative=p[i]==33; i+=1; let end=close(p,i)
 if end<0 { return error(mut a,"end pattern with unmatched parenthesis") }
 body=p.slice_str(i,end-i)
 if behind {
  if str.contains(body,"+") || str.contains(body,"*") || str.contains(body,",}") { return error(mut a,"lookbehind must have a bounded width of at most 256 scalars") }
  body="(?:"+body+")\\z"
 }
 p.slice_str(end+1,p.len()-end-1)
}
pub fn normalize(mut a:Store,src:str,mut refnum:i64)->str {
 let p=Bytes.from_str(src); var b=Bytes.new(); var i=0; var cls=false; var quoted=false; var groups=0; var names=StrVec.new()
 while i<p.len() {
  let c=p[i]; i+=1
  if quoted {
   if c==92 && i<p.len() && p[i]==69 { quoted=false; i+=1; continue }
   if Bytes.from_str(".[](){}*+?$^|\\").find_byte(c,0)>=0 { b.push(92) }; b.push(c); continue
  }
  if c==92 {
   if i==p.len() { return error(mut a,"end pattern at escape") }
   let e=p[i]; i+=1
   // An escaped literal NUL is punctuation, not a non-ASCII escape.
   if e==255 { b.push_str("\\x00"); continue }
   if e==81 { quoted=true; continue }
   if (e==120 || e==112 || e==80) && i<p.len() && p[i]==123 {
    let end=p.find_byte(125,i+1); if end>=0 { b.push_str(p.slice_str(i-2,end-i+3)); i=end+1; continue }
   }
   if e==82 { b.push_str("(?:\\r\\n|[\\n\\r\\x0b\\x0c\\x85\\x{2028}\\x{2029}])"); continue }
   if e==88 { b.push_str("(?s:.)\\p{M}*"); continue }
   if e==121 || e==75 { continue }; if e==71 { b.push_str("\\A"); continue }
   if e==78 { b.push_str("[^\\n]"); continue }; if e==79 { b.push_str("(?s:.)"); continue }
   if e==101 { b.push_str("\\x1b"); continue }
   if e==107 && i<p.len() && p[i]==60 {
    let end=p.find_byte(62,i+1); if end<0 { return error(mut a,"invalid backref number/name") }
    let name=p.slice_str(i+1,end-i-1); var idx=0
    for j in 0..names.len() { if str.eq(names.get(j),name) { idx=j+1 } }
    if idx==0 { return error(mut a,"undefined name <"+name+"> reference") }; refnum=idx; i=end+1; continue
   }
   if e>=49 && e<=57 && !cls {
    refnum=e-48; if refnum>groups { return error(mut a,"invalid backref number/name") }; continue
   }
   if Bytes.from_str("hijlmoquvCEFHIJLMTUV").find_byte(e,0)<0 { b.push(92) }; b.push(e); continue
  }
  if cls {
   if c==91 && i<p.len() && p[i]==58 {
    let end=p.find_byte(58,i+1)
    if end>i && end+1<p.len() && p[end+1]==93 {
     let name=p.slice_str(i+1,end-i-1)
     if str.eq(name,"alpha") { b.push_str("\\p{Alphabetic}"); i=end+2; continue }
     if str.eq(name,"digit") { b.push_str("\\p{Nd}"); i=end+2; continue }
    }
   }
   if c==93 { cls=false }; b.push(c); continue
  }
  if c==91 { cls=true; if i+1==p.len() && p[i]==93 { return error(mut a,"empty char-class") } }
  if c==40 {
   if i<p.len() && p[i]==63 {
    var end=i+1; while end<p.len() && Bytes.from_str("imsux-").find_byte(p[end],0)>=0 { end+=1 }
    if end==p.len() { return error(mut a,"end pattern in group") }
    if i+1<p.len() && p[i+1]==60 { let gt=p.find_byte(62,i+2); if gt>i+2 { names.push(p.slice_str(i+2,gt-i-2)); groups+=1 } }
   } else { groups+=1; names.push("") }
  }
  if c==123 {
   var end=i; while end<p.len() && digit(p[end]) { end+=1 }; let comma=end
   if end<p.len() && p[end]==44 { end+=1; while end<p.len() && digit(p[end]) { end+=1 } }
   if end>=p.len() || p[end]!=125 || end==i { b.push(92) } else {
    if i>=2 && p[i-2]==125 { return error(mut a,"a repetition bound has nothing before it to repeat") }
    if str.parse_i64_or(p.slice_str(i,comma-i),0)>4096 || (end>comma && str.parse_i64_or(p.slice_str(comma+1,end-comma-1),0)>4096) { return error(mut a,"a repetition is unrolled and may span at most 4096") }
    if i==comma { b.push_str("{0"); continue }
   }
  }; b.push(c)
 }; b.to_str()
}
fn boundary(t:Bytes,i:i64)->bool { i==0 || i>=t.len() || (t[i]&192)!=128 }
pub fn captures(r:Vec[i64],guard:Vec[i64],behind:bool,negative:bool,refnum:i64,t:Bytes,from:i64,final_lf:bool)->Vec[i64] {
 var pos=from; var empty:Vec[i64]=Vec.new()
 while pos<=t.len() {
  var cap=regex.captures(r,t,pos,t.len())
  if final_lf && t.len()>pos && t[t.len()-1]==10 {
   let alt=regex.captures(r,t,pos,t.len()-1); if alt.len()>=2 && (cap.len()<2 || alt[0]<cap[0]) { cap=alt }
  }
  if cap.len()<2 { return empty }; let lo=cap[0]; let hi=cap[1]; pos=lo+1
  if hi>lo && (!boundary(t,lo) || !boundary(t,hi)) { continue }
  if guard.len()>0 {
   var start=lo; var end=t.len(); if behind { end=lo; start=lo-1024; if start<0 { start=0 }; while !boundary(t,start) { start+=1 } }
   let probe=regex.captures(guard,t,start,end); let ok=probe.len()>=2 && (behind || probe[0]==lo)
   if ok==negative { continue }
   if probe.len()>2 {
    var joined:Vec[i64]=Vec.new(); joined.push(lo); joined.push(hi)
    for i in 2..probe.len() { joined.push(probe[i]) }; for i in 2..cap.len() { joined.push(cap[i]) }; cap=joined
   }
  }
  if refnum>0 {
   if refnum*2+1>=cap.len() { return empty }; let start=cap[refnum*2]; let len=cap[refnum*2+1]-start
   if start<0 || hi+len>t.len() || !str.eq(t.slice_str(start,len),t.slice_str(hi,len)) { continue }; cap[1]=hi+len
  }; return cap
 }; empty
}
