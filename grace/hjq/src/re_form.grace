use std.str
use value.{Store,node,push,add,put,kind,size,at,string,number,chars,fail,type_name}
use format
use regex
use tagged
use re_normalize
fn field(mut a:Store,obj:i64,key:str,v:i64) { let k=string(mut a,key); add(mut a,obj,k,v) }
fn group_name(r:Vec[i64],idx:i64)->str {
 var n=r[9]
 while n!=0 {
  if r[n+2]==idx { var b=Bytes.new(); for j in 0..r[n+3] { b.push(r[n+6+j]) }; return b.to_str() }
  n=r[n+1]
 }; ""
}
fn span(mut a:Store,t:Bytes,lo:i64,hi:i64,s:i64)->i64 {
 let obj=node(mut a,6,""); var offset= -1; var length=0
 if lo>=0 { offset=chars(t.slice_str(0,lo)); length=chars(t.slice_str(lo,hi-lo)) }
 let start=number(mut a,offset); let len=number(mut a,length)
 field(mut a,obj,"offset",start)
 if lo<0 { field(mut a,obj,"string",s) }; field(mut a,obj,"length",len)
 if lo>=0 { field(mut a,obj,"string",s) }; obj
}
fn failure(code:i64,msg:str)->str {
 match code { 1=>"premature end of char-class",4=>"end pattern with unmatched parenthesis",8=>"undefined group option",13=>"invalid POSIX bracket type",18=>"end pattern with unmatched parenthesis",25=>"empty range in char class",27=>"unmatched close parenthesis",28=>"target of repeat operator is not specified",35=>"upper is smaller than lower in repeat range",_=>msg }
}
// For substitutions return alternating literal fragments and capture objects;
// the evaluator runs the replacement filter in the caller's lexical scope.
pub fn matches(mut a:Store,x:i64,pattern:i64,flags:i64,op:str,out:i64) {
 let pat=pattern; let f=flags
 let sub=str.eq(op,"sub") || str.eq(op,"gsub"); let split=str.eq(op,"splits"); let scan=str.eq(op,"scan")
 if f!=0 && kind(a,f)!=4 && (split || scan || str.eq(op,"gsub")) {
  let g="string (\"g\")"; let d=format.desc(a,f)
  if scan { fail(mut a,g+" and "+d+" cannot be added") } else { fail(mut a,d+" and "+g+" cannot be added") }; return
 }
 if kind(a,x)!=4 { fail(mut a,format.desc(a,x)+" cannot be matched, as it is not a string"); return }
 if kind(a,pat)!=4 { fail(mut a,format.desc(a,pat)+" is not a string"); return }
 if f!=0 && kind(a,f)!=4 { fail(mut a,format.desc(a,f)+" is not a string"); return }
 var global=split || scan || str.eq(op,"gsub"); var skip_empty=false; var options=""
 if f!=0 {
  let s=a.text.get(f)
  for i in 0..str.len(s) {
   let c=str.byte_at(s,i)
   if c==103 { global=true } else if c==110 { skip_empty=true } else if c==109 || c==112 { options=options+"s" }
   else if c==105 || c==120 || c==108 { options=options+str.slice(s,i,i+1) }
   else if c!=115 { fail(mut a,s+" is not a valid modifier string"); return }
  }
 }
 let subject=a.text.get(x); let t=Bytes.from_str(subject); var body=""; var behind=false; var negative=false; var refnum=0
 let source=a.text.get(pat); let predicate=str.eq(op,"test") && !skip_empty
 if predicate && a.test_key.len()==2 {
  let old=a.test_key.get(0); let opts=a.test_key.get(1)
  if str.eq(old,source) && str.eq(opts,options) {
   let ok=regex.test_cached(a.program,a.transitions,t); if ok { push(mut a,out,2) } else { push(mut a,out,1) }; return
  }
 }
 let tail=re_normalize.assertion(mut a,source,mut body,mut behind,mut negative)
 let form=re_normalize.normalize(mut a,tail,mut refnum); if str.len(a.err)>0 { return }
 var guard:Vec[i64]=Vec.new(); var offset=0
 if str.len(body)>0 { guard=regex.compile(Bytes.from_str(body),options); if guard[3]!=0 { fail(mut a,"Regex failure: "+failure(guard[3],regex.error(guard))); return }; offset=guard[2] }
 var normalized=form
 if str.contains(form,"(?-u") {
  normalized=str.replace_all(str.replace_all(str.replace_all(form,"\\w","[A-Za-z0-9_]"),"(?-u)",""),"(?-u:","(?:")
 }
 let final_lf=str.ends_with(normalized,"$"); let p=Bytes.from_str(normalized); var r=regex.compile(p,options)
 if r[3]!=0 { fail(mut a,"Regex failure: "+failure(r[3],regex.error(r))); return }
 // Keep only the last reusable predicate. Assertion guards, references,
 // and final-newline matching need jq's capture-aware wrapper below.
 if predicate && guard.len()==0 && refnum==0 && !final_lf && p.len()>0 && r[14]==0 && r[7]==0 && r[6]!=0 {
  a.test_key.clear(); a.test_key.push(source); a.test_key.push(options)
  a.program.clear(); for i in 0..r.len() { a.program.push(r[i]) }
  regex.boolean_table(r,mut a.transitions)
  let ok=regex.test_cached(r,a.transitions,t); if ok { push(mut a,out,2) } else { push(mut a,out,1) }; return
 }
 // Ordered tagged DFA: reuse transitions and capture banks across global hits.
 // Assertions external to the pattern and backreferences need jq's wrapper.
 regex.materialize(mut r,t.len())
 var width=2+2*r[2]; if split || str.eq(op,"test") { width=2 }
 let fast=p.len()>0 && r[6]!=0 && guard.len()==0 && refnum==0 && !final_lf && width<=62
 var guards:Vec[i64]=Vec.new(); var states:Vec[i64]=Vec.new(); var code:Vec[i64]=Vec.new()
 var buckets=0; var words=0
 if fast {
  words=r.len()-r[15]; buckets=512; if t.len()>1024 { buckets=4096 }
  for j in 0..words/6 { let pc=r[15]+6*j; if r[pc]==24 { guards.push(r[pc+1]) } }
  states.push(0); states.push(0); code.push(0)
 }
 var index:Vec[i64]=Vec.zeroed(buckets+256); var stamps:Vec[i64]=Vec.zeroed(words)
 var dest:Vec[i64]=Vec.new(); var rows:Vec[i64]=Vec.zeroed(2*width*words)
 var cap:Vec[i64]=Vec.new(); var pos=0; var last=0
 while pos<=t.len() {
  if fast { tagged.find(r,t,pos,width,r[10]!=0,guards,mut states,mut index,mut code,mut stamps,mut dest,mut rows,mut cap) }
  else if p.len()==0 && guard.len()==0 { cap.clear(); cap.push(pos); cap.push(pos) }
  else { cap=re_normalize.captures(r,guard,behind,negative,refnum,t,pos,final_lf) }
  if cap.len()<2 { break }
  var lo=cap[0]; var hi=cap[1]; pos=hi
  if lo==hi { pos+=1; while lo<t.len() && (t[lo]&192)==128 { lo+=1 }; hi=lo; if skip_empty { continue } }
  if str.eq(op,"test") { push(mut a,out,2); return }
  if split || sub { let piece=string(mut a,t.slice_str(last,lo-last)); push(mut a,out,piece); last=hi }
  if !split {
   let whole=string(mut a,t.slice_str(lo,hi-lo)); let groups=node(mut a,5,""); let named=node(mut a,6,"")
   var i=1
   while i*2+1<cap.len() {
    let start=cap[i*2]; let end=cap[i*2+1]; var s=0
    if start>=0 { s=string(mut a,t.slice_str(start,end-start)) }
    var name=""; if i<=offset { name=group_name(guard,i) } else { name=group_name(r,i-offset) }; var key=0
    if str.len(name)>0 { key=string(mut a,name); put(mut a,named,key,s) }
    if scan { push(mut a,groups,s) } else if str.eq(op,"match") {
     let g=span(mut a,t,start,end,s); field(mut a,g,"name",key); push(mut a,groups,g)
    }; i+=1
   }
   if str.eq(op,"match") { let obj=span(mut a,t,lo,hi,whole); field(mut a,obj,"captures",groups); push(mut a,out,obj) }
   else if scan { if size(a,groups)>0 { push(mut a,out,groups) } else { push(mut a,out,whole) } }
   else { push(mut a,out,named) }
  }
  if !global { break }
 }
 if str.eq(op,"test") { push(mut a,out,1) }
 if split || sub { let piece=string(mut a,t.slice_str(last,t.len()-last)); push(mut a,out,piece) }
}
