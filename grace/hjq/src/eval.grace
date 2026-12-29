use std.str
use value.{Store,node,add,push,put,lookup,kind,size,first,at,number,string,chars,type_name,fail}
use value.{bind,resolve,location,compare_text}
use format
use decimal
use math_time
use modules
use std.fs
use std.sys
use std.collections.{StrMap}
use query
use paths
use re_form
use builtins
use stream
use collections_dates
use signatures
fn yes(b:bool)->i64 { if b { return 2 }; 1 }
fn num(a:Store,x:i64)->f64 { let text=a.text.get(x); str.parse_f64_or(text,0.0) }
fn real(mut a:Store,x:f64)->i64 {
 if x==0.0 { let zero=node(mut a,3,"0"); a.depth[zero]= -1; return zero }
 if x> -9007199254740992.0 && x<9007199254740992.0 && ((x as i64) as f64)==x { return number(mut a,x as i64) }
 var b=StringBuilder.new(); decimal.append_real(x,mut b); let s=b.finish()
 if str.ends_with(s,".0") { let integer=str.slice(s,0,str.len(s)-2); return node(mut a,3,integer) }
 node(mut a,3,s)
}
fn extend(mut a:Store,x:i64,y:i64) {
 var j=first(a,y)
 while j!=0 {
  let k=a.e[j]; let v=a.e[j+1]
  if kind(a,x)==6 { put(mut a,x,k,v) } else if kind(a,x)==7 && kind(a,y)==7 { add(mut a,x,k,v) } else { push(mut a,x,v) }
  j=a.e[j+2]
 }
}
fn cmp(a:Store,x:i64,y:i64)->i64 {
 let t=kind(a,x); if t>=5 && x==y && a.depth[x]>512 { return 0 }; if t!=kind(a,y) { return t-kind(a,y) }
 if t<3 { return 0 }
 if t==3 && a.n[x*4+2]!=0 && a.n[y*4+2]!=0 { return a.n[x*4+2]-a.n[y*4+2] }
 if t==4 && a.text.spans[x]>=0 && a.text.spans[y]>=0 {
  let l=a.text.spans[x]; let r=a.text.spans[y]; let n=l&4294967295; let m=r&4294967295
  var i=0; while i<n && i<m {
   let diff=a.text.b[(l>>32)+i]-a.text.b[(r>>32)+i]; if diff!=0 { return diff }; i+=1
  }; return n-m
 }
 if t<5 {
  let left=a.text.get(x); let right=a.text.get(y)
  if t!=3 { return compare_text(left,right) }
  if str.eq(left,"null") { return -1 }; if str.eq(right,"null") { return 1 }
  if str.eq(left,right) { return 0 }
  let u=str.parse_f64_or(left,0.0); let v=str.parse_f64_or(right,0.0)
  if u<v { return -1 }; if u>v { return 1 }; return decimal.compare(left,right)
 }
 // Arrays and generator key sequences already have lexicographic edge
 // order. Only object comparisons need a temporary ordering of fields.
 if t==5 || t==7 {
  var i=first(a,x); var j=first(a,y)
  while i!=0 && j!=0 {
   let c=cmp(a,a.e[i+1],a.e[j+1]); if c!=0 { return c }
   i=a.e[i+2]; j=a.e[j+2]
  }; return size(a,x)-size(a,y)
 }
 let l=format.ordered(a,x,t==6); let r=format.ordered(a,y,t==6)
 for i in 0..l.len() {
  if i>=r.len() { return 1 }
  if t==6 { let k=cmp(a,a.e[l[i]],a.e[r[i]]); if k!=0 { return k } }
  let c=cmp(a,a.e[l[i]+1],a.e[r[i]+1]); if c!=0 { return c }
 }; l.len()-r.len()
}
fn contains(a:Store,x:i64,y:i64)->bool {
 if x==y { return true }; let t=kind(a,x); if t!=kind(a,y) { return false }
 if t==4 { return str.contains(a.text.get(x),a.text.get(y)) }; if t<4 { return cmp(a,x,y)==0 }
 var j=first(a,y)
 while j!=0 {
  let v=a.e[j+1]; var k=first(a,x)
  if t==6 { k=lookup(a,x,a.text.get(a.e[j])); if k==0 || !contains(a,a.e[k+1],v) { return false } }
  else { while k!=0 && !contains(a,a.e[k+1],v) { k=a.e[k+2] }; if k==0 { return false } }; j=a.e[j+2]
 }; true
}
fn desc(a:Store,x:i64)->str { format.desc(a,x) }
// jq reverse, combinations and bsearch only subscript nonempty values.
fn magnitude(mut a:Store,x:i64)->f64 {
 let t=kind(a,x)
 if t==1 || t==2 { fail(mut a,desc(a,x)+" has no length"); return 0.0 }
 if t==3 { let n=num(a,x); if n<0.0 { return 0.0-n }; return n }
 if t==4 { return chars(a.text.get(x)) as f64 }; size(a,x) as f64
}
fn check_indexable(mut a:Store,x:i64,reverse:bool) {
 if kind(a,x)==5 { return }
 let n=magnitude(mut a,x); if n==0.0 { return }
 var i=0.0; if reverse { i=n-1.0 }
 let k=real(mut a,i); paths.index(mut a,x,k)
}
fn mod_integer(x:f64)->i64 {
 if x>=9223372036854775808.0 { return 9223372036854775807 }
 if x<= -9223372036854775808.0 { return 0-9223372036854775807-1 }
 x as i64
}
fn binary(mut a:Store,op:str,x:i64,y:i64)->i64 {
 if x==y && kind(a,x)>=5 { if str.eq(op,"==") { return 2 }; if str.eq(op,"!=") { return 1 } }
 if str.eq(op,"==") { return yes(cmp(a,x,y)==0) }; if str.eq(op,"!=") { return yes(cmp(a,x,y)!=0) }
 if str.eq(op,"<") { return yes(cmp(a,x,y)<0) }; if str.eq(op,">") { return yes(cmp(a,x,y)>0) }
 if str.eq(op,"<=") { return yes(cmp(a,x,y)<=0) }; if str.eq(op,">=") { return yes(cmp(a,x,y)>=0) }
 if str.eq(op,"and") { return yes(x>1 && y>1) }; if str.eq(op,"or") { return yes(x>1 || y>1) }
 let t=kind(a,x); let u=kind(a,y)
 if str.eq(op,"+") {
  if x==0 { return y }; if y==0 { return x }
  if t==4 && u==4 { return string(mut a,a.text.get(x)+a.text.get(y)) }
  if t>=5 && t==u { let z=node(mut a,t,""); extend(mut a,z,x); extend(mut a,z,y); return z }
 }
 if str.eq(op,"*") && ((t==4 && u==3) || (t==3 && u==4)) {
  var s=x; var n=y; if t==3 { s=y; n=x }
  let count=num(a,n); let text=a.text.get(s)
  if count<0.0 || str.eq(a.text.get(n),"null") { return 0 }
  if str.len(text)==0 { return s }
  if count>=2147483648.0 || (count as i64)>2147483647/str.len(text) { fail(mut a,"Repeat string result too long"); return 0 }
  return string(mut a,str.repeat(text,count as i64))
 }
 if t==5 && u==5 && str.eq(op,"-") {
  let result=node(mut a,5,""); var i=first(a,x)
  while i!=0 {
   let item=a.e[i+1]; var j=first(a,y)
   while j!=0 && cmp(a,item,a.e[j+1])!=0 { j=a.e[j+2] }
   if j==0 { push(mut a,result,item) }; i=a.e[i+2]
  }; return result
 }
 if t==4 && u==4 && str.eq(op,"/") { return builtins.split(mut a,a.text.get(x),a.text.get(y)) }
 if t==6 && u==6 && str.eq(op,"*") {
  let obj=node(mut a,6,""); extend(mut a,obj,x); var j=first(a,y)
  while j!=0 {
   let k=a.e[j]; var v=a.e[j+1]; let old=lookup(a,x,a.text.get(k))
   if old!=0 && kind(a,a.e[old+1])==6 && kind(a,v)==6 { v=binary(mut a,"*",a.e[old+1],v) }
   put(mut a,obj,k,v); j=a.e[j+2]
  }; return obj
 }
 if t==3 && u==3 {
  let ix=a.n[x*4+2]; let iy=a.n[y*4+2]
  if ix>0 && iy>0 && ix+iy>2 && str.eq(op,"+") { return number(mut a,ix+iy-2) }
  let sx=a.text.get(x); let sy=a.text.get(y)
  if str.eq(sx,"null") || str.eq(sy,"null") { return node(mut a,3,"null") }
  let l=str.parse_f64_or(sx,0.0); let r=str.parse_f64_or(sy,0.0)
  if str.eq(op,"*") && (l==0.0 || r==0.0) && str.starts_with(sx,"-")!=str.starts_with(sy,"-") { return node(mut a,3,"-0") }
  if str.eq(op,"-") && l==0.0 && r==0.0 && str.starts_with(sx,"-") && !str.starts_with(sy,"-") { return node(mut a,3,"-0") }
  if str.eq(op,"+") && l==0.0 && r==0.0 && str.starts_with(sx,"-") && str.starts_with(sy,"-") { return node(mut a,3,"-0") }
  if str.eq(op,"+") { return real(mut a,l+r) }; if str.eq(op,"-") { return real(mut a,l-r) }; if str.eq(op,"*") { return real(mut a,l*r) }
  if str.eq(op,"/") {
   if r==0.0 { fail(mut a,desc(a,x)+" and "+desc(a,y)+" cannot be divided because the divisor is zero"); return 0 }
   return real(mut a,l/r)
  }
  let m=mod_integer(r); let n=mod_integer(l)
  if m==0 { fail(mut a,desc(a,x)+" and "+desc(a,y)+" cannot be divided (remainder) because the divisor is zero"); return 0 }
  if m== -1 { return number(mut a,0) }; return real(mut a,(n%m) as f64)
 }
 var action="added"
 if str.eq(op,"-") { action="subtracted" } else if str.eq(op,"*") { action="multiplied" } else if str.eq(op,"/") { action="divided" } else if str.eq(op,"%") { action="divided (remainder)" }
 fail(mut a,desc(a,x)+" and "+desc(a,y)+" cannot be "+action); 0
}
// A stream edge carries the chain of selections that produced it. Intermediate
// non-path values are legal when a subsequent filter discards them.
fn trace(mut a:Store,parent:i64,step:i64,v:i64)->i64 {
 let id=node(mut a,24,""); add(mut a,id,parent,step); add(mut a,id,v,0); id
}
fn selected(a:Store,id:i64)->i64 { a.e[first(a,id)+3] }
fn access(mut a:Store,out:i64,id:i64,x:i64,key:i64,y:i64) {
 if id==0 { push(mut a,out,y); return }
 if selected(a,id)!=x { fail(mut a,"Invalid path expression near attempt to access element "+format.dump(a,key)+" of "+format.dump(a,x)); return }
 let next=trace(mut a,id,key,y); add(mut a,out,next,y)
}
fn plain(mut a:Store,q:i64,x:i64)->i64 with fs.Read {
 let saved=a.trace; a.trace=0; let vals=run(mut a,q,x); a.trace=saved; vals
}
fn collect_paths(mut a:Store,q:i64,x:i64,base:i64,out:i64) with fs.Read {
 let saved=a.trace; a.trace=trace(mut a,0,0,x)
 let values=run(mut a,q,x); a.trace=saved
 var j=first(a,values)
 while j!=0 {
  var id=a.e[j]; let v=a.e[j+1]; j=a.e[j+2]
  if id==0 || selected(a,id)!=v { fail(mut a,"Invalid path expression with result "+format.dump(a,v)); return }
  var rev:Vec[i64]=Vec.new()
  while id!=0 { let k=first(a,id); id=a.e[k]; if id!=0 { rev.push(a.e[k+1]) } }
  let p=node(mut a,5,""); extend(mut a,p,base); while rev.len()>0 { let key=rev.pop(); push(mut a,p,key) }; push(mut a,out,p)
  if a.budget>0 && size(a,out)>=a.budget { break }
 }
}
fn remove_paths(mut a:Store,x:i64,seq:i64)->i64 {
 var ids:Vec[i64]=Vec.new(); var j=first(a,seq)
 while j!=0 {
  let p=a.e[j+1]; if kind(a,p)!=5 { fail(mut a,"Path must be specified as array, not "+type_name(a,p)); return 0 }; var i=ids.len(); ids.push(p)
  while i>0 && cmp(a,ids[i-1],p)<0 { ids[i]=ids[i-1]; i-=1 }; ids[i]=p; j=a.e[j+2]
 }
 var y=x
 for i in 0..ids.len() {
  let p=ids[i]; var covered=false; var k=i+1
  while k<ids.len() {
   var u=first(a,p); var v=first(a,ids[k]); while v!=0 && u!=0 && cmp(a,a.e[u+1],a.e[v+1])==0 { v=a.e[v+2]; u=a.e[u+2] }
   if v==0 { covered=true; break }; if u==first(a,p) { break }; k+=1
  }
  if !covered { y=paths.setpath(mut a,y,p,-1) }
 }; y
}
// Find a single tail assignment. Only a fresh reduce accumulator (not
// foreach, whose earlier states escape) may be extended in place.
fn tail_assignment(a:Store,q:i64)->i64 {
 var body=q
 if kind(a,q)==8 {
  let closure=resolve(a,a.text.get(q)+"/"+str.from_i64(size(a,q)))
  if closure<0 || kind(a,closure)!=20 { return 0 }
  let defn=at(a,closure,0); if kind(a,defn)!=19 { return 0 }
  for i in 0..size(a,q) { let arg=at(a,q,i); if kind(a,arg)>4 && !(kind(a,arg)==8 && str.starts_with(a.text.get(arg),"$")) { return 0 } }
  body=at(a,defn,-2)
 }
 if kind(a,body)==13 && size(a,body)==3 {
  let condition=at(a,body,0); if kind(a,condition)!=12 || !str.eq(a.text.get(condition),"==") { return 0 }
  for i in 0..2 { let v=at(a,condition,i); if kind(a,v)>4 && !(kind(a,v)==8 && str.starts_with(a.text.get(v),"$")) { return 0 } }
  body=at(a,body,2)
 }
 if kind(a,body)==12 && str.eq(a.text.get(body),"=") { return body }; 0
}
// A direct object field is one path. The same instruction can feed a
// read, deletion or an assignment without allocating a selection trace.
fn direct_field(a:Store,q:i64,x:i64)->bool {
 kind(a,x)==6 && q<a.code.len() && kind(a,q)==9 && a.code[q]==8 && a.code[at(a,q,0)]==1
}
fn update(mut a:Store,q:i64,x:i64,out:i64,op:str) with fs.Read {
 let rhs=at(a,q,1); let lhs=at(a,q,0)
 if x!=a.owned && direct_field(a,lhs,x) && kind(a,rhs)<=4 && !str.eq(op,"|=") {
  let key=at(a,lhs,1); var item=rhs
  if !str.eq(op,"=") {
   let old=field_value(mut a,lhs,x)
   if str.eq(op,"//=") { if old>1 { push(mut a,out,x); return } }
   else { let action=str.slice(op,0,1); item=binary(mut a,action,old,rhs) }
  }
  if str.len(a.err)==0 { let result=paths.replace(mut a,x,key,item); push(mut a,out,result) }; return
 }
 let seq=node(mut a,7,""); let base=node(mut a,5,"")
 var vals=0
 if !str.eq(op,"|=") { vals=plain(mut a,rhs,x); if size(a,vals)==0 || str.len(a.err)>0 { return } }
 if str.eq(op,"|=") && kind(a,lhs)==9 && size(a,lhs)==1 && str.eq(a.text.get(at(a,lhs,0)),".") && kind(a,x)>=5 {
  let result=node(mut a,kind(a,x),""); var edge=first(a,x)
  while edge!=0 && str.len(a.err)==0 {
   let old=a.budget; a.budget=1; let replacements=plain(mut a,rhs,a.e[edge+1]); a.budget=old
   if size(a,replacements)>0 { add(mut a,result,a.e[edge],at(a,replacements,0)) }; edge=a.e[edge+2]
  }
  if str.len(a.err)==0 { push(mut a,out,result) }; return
 }
 collect_paths(mut a,lhs,x,base,seq)
 if str.len(a.err)>0 { return }
 // Validate a single slice before running the update filter, including
 // when it yields no values (deletion via |= is still an update).
 if size(a,seq)==1 {
  let path=at(a,seq,0)
  if kind(a,at(a,path,-1))==6 {
   var parent=x; var edge=first(a,path)
   while edge!=0 && a.e[edge+2]!=0 { parent=paths.index(mut a,parent,a.e[edge+1]); edge=a.e[edge+2] }
   if kind(a,parent)==4 { fail(mut a,"Cannot update string slices"); return }
  }
 }
 if x==a.owned && q==a.tail_update && size(a,seq)==1 && size(a,vals)==1 {
  let path=at(a,seq,0); let key=at(a,path,0); let v=at(a,vals,0)
  if size(a,path)==1 && kind(a,key)==4 && kind(a,v)<5 {
   let name=a.text.get(key); let slot=a.slots.get_or(name,0)
   if slot==0 { let edge=a.e.len(); add(mut a,x,key,v); a.slots.insert(name,edge) } else { a.e[slot+1]=v }
   push(mut a,out,x); return
  }
 }
 if str.eq(op,"|=") {
  var y=x; var j=first(a,seq); let del=node(mut a,7,"")
  while j!=0 && str.len(a.err)==0 {
   let p=a.e[j+1]; let old=paths.getpath(mut a,y,p); let replacements=plain(mut a,rhs,old)
   if size(a,replacements)==0 { push(mut a,del,p) } else { y=paths.setpath(mut a,y,p,at(a,replacements,0)) }; j=a.e[j+2]
  }
  y=remove_paths(mut a,y,del); if str.len(a.err)==0 { push(mut a,out,y) }; return
 }
 var k=first(a,vals)
 while k!=0 && str.len(a.err)==0 {
  let v=a.e[k+1]; var j=first(a,seq); var y=x
  while j!=0 && str.len(a.err)==0 {
   let p=a.e[j+1]; var item=v
   if !str.eq(op,"=") {
    let old=paths.getpath(mut a,y,p)
    if str.eq(op,"//=") { if old>1 { j=a.e[j+2]; continue } } else { item=binary(mut a,str.slice(op,0,1),old,v) }
   }
   y=paths.setpath(mut a,y,p,item); j=a.e[j+2]
  }
  if str.len(a.err)==0 { push(mut a,out,y) }; k=a.e[k+2]
 }
}
fn walk(mut a:Store,out:i64,x:i64) {
 var stack:Vec[i64]=Vec.new(); push(mut a,out,x); var j=first(a,x)
 while j!=0 || stack.len()>0 {
  if j==0 { j=stack.pop(); continue }
  let v=a.e[j+1]; push(mut a,out,v); stack.push(a.e[j+2]); j=first(a,v)
 }
}
fn walk_filter(mut a:Store,x:i64,arg:i64,out:i64) with fs.Read {
 var frames:Vec[i64]=Vec.new(); var cur=x; var j=first(a,x)
 if j!=0 { cur=node(mut a,kind(a,x),"") }
 while str.len(a.err)==0 {
  if j!=0 {
   frames.push(cur); frames.push(j); cur=a.e[j+1]; j=first(a,cur)
   if j!=0 { cur=node(mut a,kind(a,cur),"") }; continue
  }
  let vals=run(mut a,arg,cur)
  if frames.len()==0 { extend(mut a,out,vals); return }
  j=frames.pop(); cur=frames.pop()
  if kind(a,cur)==5 { extend(mut a,cur,vals) } else if size(a,vals)>0 { let k=a.e[j]; let v=at(a,vals,0); add(mut a,cur,k,v) }
  j=a.e[j+2]
 }
}
fn sort_error(mut a:Store,x:i64,op:str,arg:i64,arity:i64) with fs.Read {
 if str.eq(op,"sort") { fail(mut a,desc(a,x)+" cannot be sorted, as it is not an array"); return }
 if kind(a,x)<5 && !str.eq(op,"min") && !str.eq(op,"max") { fail(mut a,"Cannot iterate over "+desc(a,x)); return }
 var keys=x
 if arity>0 || str.eq(op,"unique") {
  keys=node(mut a,5,""); var j=first(a,x); while j!=0 {
   let v=a.e[j+1]; let row=node(mut a,5,""); if arity>0 { let vals=run(mut a,arg,v); extend(mut a,row,vals) } else { push(mut a,row,v) }; push(mut a,keys,row); j=a.e[j+2]
  }
 }
 var action="sorted, as they are not both arrays"; if str.starts_with(op,"m") { action="iterated over" }
 fail(mut a,desc(a,x)+" and "+desc(a,keys)+" cannot be "+action)
}
// Stable merge of indices. A key may itself be a stream of zero or more
// values, so integer sorting of the node numbers would not preserve jq order.
fn order_keys(a:Store,keys:Vec[i64],mut ids:Vec[i64],mut work:Vec[i64],lo:i64,hi:i64) {
 if hi-lo<2 { return }
 let mid=(lo+hi)/2
 order_keys(a,keys,mut ids,mut work,lo,mid); order_keys(a,keys,mut ids,mut work,mid,hi)
 if cmp(a,keys[ids[mid-1]],keys[ids[mid]])<=0 { return }
 var i=lo; var j=mid
 for k in lo..hi {
  if j==hi || (i<mid && cmp(a,keys[ids[i]],keys[ids[j]])<=0) { work[k]=ids[i]; i+=1 }
  else { work[k]=ids[j]; j+=1 }
 }
 for k in lo..hi { ids[k]=work[k] }
}
fn sorted(mut a:Store,x:i64,key:i64,op:str)->i64 with fs.Read {
 let n=size(a,x); var values:Vec[i64]=Vec.with_capacity(n); var keys:Vec[i64]=Vec.with_capacity(n)
 var ids:Vec[i64]=Vec.with_capacity(n); var work:Vec[i64]=Vec.zeroed(n)
 var j=first(a,x)
 // Single-result instructions give the same lexicographic ordering as
 // singleton key streams; they need neither a stream nor a merge by type.
 let scalar=key>=0 && key<a.code.len() && ((kind(a,key)==9 && a.code[key]==8) || (kind(a,key)==8 && a.code[key]==1))
 var flags=true
 while j!=0 {
  let v=a.e[j+1]; var k=v
  if key>=0 {
   if scalar { k=field_value(mut a,key,v) } else { k=run(mut a,key,v) }
   if str.len(a.err)>0 { return 0 }
  }
  if k>2 { flags=false }
  ids.push(keys.len()); keys.push(k); values.push(v); j=a.e[j+2]
 }
 if flags {
  var pos=0
  for k in 0..3 { for i in 0..n { if keys[i]==k { ids[pos]=i; pos+=1 } } }
 } else { order_keys(a,keys,mut ids,mut work,0,n) }
 let z=node(mut a,5,""); var group=0
 let grouped=str.eq(op,"group_by"); let unique=str.starts_with(op,"unique")
 for i in 0..n {
  let row=ids[i]; let fresh=i==0 || (!grouped && !unique) || cmp(a,keys[ids[i-1]],keys[row])!=0
  if grouped {
   if fresh { group=node(mut a,5,""); push(mut a,z,group) }; push(mut a,group,values[row])
  } else if fresh { push(mut a,z,values[row]) }
 }; z
}
fn search(mut a:Store,op:str,x:i64,key:i64)->i64 {
 if str.eq(op,"bsearch") {
  check_indexable(mut a,x,false); if str.len(a.err)>0 { return 0 }
  var lo=0; var hi=size(a,x)
  while lo<hi { let m=(lo+hi)/2; let c=cmp(a,key,at(a,x,m)); if c==0 { return number(mut a,m) }; if c>0 { lo=m+1 } else { hi=m } }; return number(mut a,-1-lo)
 }
 if kind(a,x)!=5 && (kind(a,x)!=4 || kind(a,key)!=4) {
  var v=paths.index(mut a,x,key)
  if str.eq(op,"indices") || str.len(a.err)>0 { return v }
  if str.eq(op,"rindex") {
   let slice=node(mut a,6,""); let start=string(mut a,"start"); let end=string(mut a,"end"); let minus=number(mut a,-1)
   add(mut a,slice,start,minus); add(mut a,slice,end,0); v=paths.index(mut a,v,slice)
  }
  let zero=number(mut a,0); return paths.index(mut a,v,zero)
 }
 var found=node(mut a,5,"")
 if kind(a,x)==4 { found=builtins.string_indices(mut a,a.text.get(x),a.text.get(key)) } else {
  var j=first(a,x); var i=0
  while j!=0 {
   var ok=false
   if kind(a,key)==5 {
    var h=first(a,key); var k=j
    while k!=0 && h!=0 && cmp(a,a.e[h+1],a.e[k+1])==0 { h=a.e[h+2]; k=a.e[k+2] }; ok=h==0 && size(a,key)>0
   } else { ok=cmp(a,a.e[j+1],key)==0 }
   if ok { let v=number(mut a,i); push(mut a,found,v) }; i+=1; j=a.e[j+2]
  }
 }
 if str.eq(op,"index") { return at(a,found,0) }; if str.eq(op,"rindex") { return at(a,found,-1) }; found
}
// A computed pattern key may produce several environments. Keep a linked
// binding head per choice; extending one never changes any of its siblings.
fn bind_pattern(mut a:Store,pat:i64,x:i64,root:i64,mut envs:Vec[i64]) with fs.Read {
 let saved=a.env
 if kind(a,pat)==4 { bind(mut a,a.text.get(pat),x); envs.push(a.env); a.env=saved; return }
 var current:Vec[i64]=Vec.new(); current.push(saved); var j=first(a,pat)
 while j!=0 && str.len(a.err)==0 {
  var next:Vec[i64]=Vec.new()
  for i in 0..current.len() {
   a.env=current[i]; let keys=plain(mut a,a.e[j],root); var k=first(a,keys)
   let late=a.err; let thrown=a.thrown; a.err=""; a.thrown=0
   while k!=0 && str.len(a.err)==0 {
    let v=paths.index(mut a,x,a.e[k+1]); if str.len(a.err)==0 { bind_pattern(mut a,a.e[j+1],v,root,mut next) }; k=a.e[k+2]
   }
   if str.len(a.err)==0 { a.err=late; a.thrown=thrown }
  }
  current=next; j=a.e[j+2]
 }
 if j==0 { for i in 0..current.len() { envs.push(current[i]) } }; a.env=saved
}
fn apply_pattern(mut a:Store,q:i64,v:i64,x:i64,out:i64) with fs.Read {
 let saved=a.env; var edge=first(a,q); let body=at(a,q,-1)
 if a.forced!=0 && size(a,q)>2 {
  var scan=edge; while scan!=0 { if scan==a.forced { edge=scan; a.forced=0; break }; scan=a.e[scan+2] }
 }
 while a.e[edge+2]!=0 {
  let before=size(a,out)
  var envs:Vec[i64]=Vec.new(); bind_pattern(mut a,a.e[edge],v,x,mut envs)
  let late=a.err; let payload=a.thrown; a.err=""; a.thrown=0
  for i in 0..envs.len() {
   a.env=envs[i]; let vals=run(mut a,body,x); a.env=saved; extend(mut a,out,vals)
   if str.len(a.err)>0 || (a.budget>0 && size(a,out)>=a.budget) { break }
  }
  if str.len(a.err)==0 { a.err=late; a.thrown=payload }
  edge=a.e[edge+2]
  if str.len(a.err)==0 && a.e[edge+2]!=0 && size(a,out)>before { a.retry=edge }
  if str.len(a.err)==0 || a.e[edge+2]==0 || a.halt!=0 || a.breaking!=0 { break }
  a.err=""; a.thrown=0
 }
}
fn invoke(mut a:Store,defn:i64,q:i64,x:i64,out:i64,caller:i64,i:i64) with fs.Read {
 let n=size(a,q)
 if i==n { let result=run(mut a,at(a,defn,n),x); extend(mut a,out,result); return }
 let param=a.text.get(at(a,defn,i)); let argument=at(a,q,i); let saved=a.env
 if str.starts_with(param,"$") {
  a.env=caller; let vals=run(mut a,argument,x); a.env=saved; var j=first(a,vals)
  while j!=0 && str.len(a.err)==0 {
   let v=a.e[j+1]; bind(mut a,param,v); let b=node(mut a,20,""); add(mut a,b,caller,argument); bind(mut a,str.slice(param,1,str.len(param))+"/0",b)
   invoke(mut a,defn,q,x,out,caller,i+1); a.env=saved; j=a.e[j+2]
  }
 } else {
  let b=node(mut a,20,""); add(mut a,b,caller,argument); bind(mut a,param+"/0",b)
  invoke(mut a,defn,q,x,out,caller,i+1); a.env=saved
 }
}
// Iterate children or a generator, stopping once the result is determined.
fn quantify(mut a:Store,x:i64,q:i64,all:bool)->i64 with fs.Read {
 let n=size(a,q); var source=x
 if n==2 { source=run(mut a,at(a,q,0),x) } else if kind(a,x)<5 { fail(mut a,"Cannot iterate over "+desc(a,x)); return 0 }
 var j=first(a,source)
 while j!=0 {
  let v=a.e[j+1]; j=a.e[j+2]
  if n==0 { if (v>1)!=all { return yes(!all) } } else {
   let s=run(mut a,at(a,q,n-1),v); var i=first(a,s)
   while i!=0 { if (a.e[i+1]>1)!=all { return yes(!all) }; i=a.e[i+2] }
  }
 }; yes(all)
}
fn sql(mut a:Store,x:i64,q:i64,op:str,out:i64) with fs.Read {
 let n=size(a,q); let arg=at(a,q,0)
 if str.eq(op,"IN") {
  var left=node(mut a,7,""); if n==1 { push(mut a,left,x) } else { left=run(mut a,arg,x) }
  let right=run(mut a,at(a,q,n-1),x); var i=first(a,left)
  while i!=0 { var j=first(a,right); while j!=0 { if cmp(a,a.e[i+1],a.e[j+1])==0 { push(mut a,out,2); return }; j=a.e[j+2] }; i=a.e[i+2] }; push(mut a,out,1); return
 }
 let join=str.eq(op,"JOIN"); var source=x; var index=node(mut a,6,""); let result=node(mut a,5,""); var key_filter=arg
 if join {
  let tables=run(mut a,arg,x); index=at(a,tables,0); key_filter=at(a,q,1)
  if n>=3 { source=run(mut a,key_filter,x); key_filter=at(a,q,2) }
 } else if n==2 { source=run(mut a,arg,x); key_filter=at(a,q,1) }
 var i=first(a,source)
 while i!=0 && str.len(a.err)==0 {
  let row=a.e[i+1]; i=a.e[i+2]; let keys=run(mut a,key_filter,row); var j=first(a,keys)
  while j!=0 {
   var key=a.e[j+1]; j=a.e[j+2]
   if !join { if kind(a,key)!=4 { key=string(mut a,format.dump(a,key)) }; put(mut a,index,key,row) }
   else {
    let v=paths.index(mut a,index,key); if str.len(a.err)>0 { return }; let pair=node(mut a,5,""); push(mut a,pair,row); push(mut a,pair,v)
    if n==2 { push(mut a,result,pair) } else if n==3 { push(mut a,out,pair) } else { let vals=run(mut a,at(a,q,3),pair); extend(mut a,out,vals) }
   }
  }
 }
 if str.len(a.err)>0 { return }
 if !join { push(mut a,out,index) } else if n==2 { push(mut a,out,result) }
}
// Preorder traversal. Keep only one mutable path until a predicate matches.
fn list_paths(mut a:Store,x:i64,q:i64,leaves:bool,out:i64) with fs.Read {
 var parents:Vec[i64]=Vec.new(); var indices:Vec[i64]=Vec.new(); var keys:Vec[i64]=Vec.new()
 var j=first(a,x); var i=0; let pred=at(a,q,0)
 while j!=0 || parents.len()>0 {
  if j==0 { j=parents.pop(); i=indices.pop(); keys.pop(); continue }
  let v=a.e[j+1]; var k=a.e[j]; if k==0 { k=number(mut a,i) }; keys.push(k)
  var include=!leaves || kind(a,v)<5
  if size(a,q)>0 { let vals=run(mut a,pred,v); include=at(a,vals,0)>1 }
  if include {
   let path=node(mut a,5,""); for h in 0..keys.len() { push(mut a,path,keys[h]) }; push(mut a,out,path)
   if a.budget>0 && size(a,out)>=a.budget { return }
  }
  parents.push(a.e[j+2]); indices.push(i+1); j=first(a,v); i=0
 }
}
fn recurse(mut a:Store,q:i64,x:i64,out:i64) with fs.Read {
 if size(a,q)==0 { walk(mut a,out,x); return }
 var pending:Vec[i64]=Vec.new(); pending.push(a.trace); pending.push(x); let gen=at(a,q,0); let pred=at(a,q,1)
 while pending.len()>0 && str.len(a.err)==0 {
  let v=pending.pop(); a.trace=pending.pop()
  if size(a,q)==2 && size(a,out)>0 { let budget=a.budget; a.budget=1; let ok=plain(mut a,pred,v); a.budget=budget; if at(a,ok,0)<=1 { continue } } else if v==0 && size(a,out)>0 { continue }
  push(mut a,out,v); if a.budget>0 && size(a,out)>=a.budget { return }
  if size(a,out)>=1000000 { fail(mut a,"recurse ran too long"); return }
  let children=run(mut a,gen,v); var i=first(a,children); var edges:Vec[i64]=Vec.new()
  while i!=0 { edges.push(i); i=a.e[i+2] }
  while edges.len()>0 { let edge=edges.pop(); pending.push(a.e[edge]); pending.push(a.e[edge+1]) }
 }
}
fn bounded(mut a:Store,q:i64,x:i64,out:i64,op:str) with fs.Read {
 let counts=run(mut a,at(a,q,0),x); var j=first(a,counts); let outer=a.budget
 let skip=str.eq(op,"skip"); let nth=str.eq(op,"nth")
 while j!=0 && str.len(a.err)==0 {
  let key=a.e[j+1]; j=a.e[j+2]; let text=a.text.get(key); let f=num(a,key)
  if size(a,q)==1 { let v=paths.index(mut a,x,key); if str.len(a.err)==0 { access(mut a,out,a.trace,x,key,v) }; continue }
  let generator=at(a,q,1)
  if kind(a,key)>3 {
   a.budget=1; let probe=run(mut a,generator,x); a.budget=outer
   if size(a,probe)>0 { fail(mut a,desc(a,key)+" and number (1) cannot be subtracted") }; continue
  }
  var nonzero=false
  for i in 0..str.len(text) { let c=str.byte_at(text,i); if c==69 || c==101 { break }; if c>48 && c<=57 { nonzero=true } }
  if kind(a,key)<3 || str.eq(text,"null") || (nonzero && str.starts_with(text,"-")) {
   if nth { fail(mut a,"nth doesn't support negative indices") } else { fail(mut a,op+" doesn't support negative count") }; return
  }
  var n=9007199254740991
  if f<9007199254740991.0 { n=f as i64 }
  if !nth && !skip && (f>(n as f64) || (n==0 && nonzero)) { n+=1 }
  if skip { a.budget=0; if outer>0 && outer<100000000 { a.budget=outer+n } } else if nth { a.budget=n+1 } else { if n==0 { continue }; a.budget=n; if outer>0 && outer<n { a.budget=outer } }
  let values=run(mut a,generator,x); a.budget=outer; var k=first(a,values); var i=0
  while k!=0 {
   if (skip && i>=n) || (nth && i==n) || (!skip && !nth && i<n) { let v=a.e[k+1]; add(mut a,out,a.e[k],v); if outer>0 && size(a,out)>=outer { return } }
   k=a.e[k+2]; i+=1
  }
 }
}
fn diagnostic(mut a:Store,s:str,line:bool) {
 format.quote(mut a.diagnostics,s,0,true)
 if line { a.diagnostics.push(10) }
}
fn end_input(mut a:Store) {
 if a.closed!=0 { a.filename=""; a.line=0 }; a.closed=1
}
// Execute downstream code at the source position of each pulled item. A
// direct output stream retains its queue cursor for late formatting errors.
fn pull(mut a:Store,out:i64,continuation:i64) with fs.Read {
 if continuation==0 { a.depth[out]=a.input }
 while a.input!=0 {
  let j=a.input; a.input=a.e[j+2]; location(mut a,a.e[j]); let v=a.e[j+1]
  if kind(a,v)==18 { fail(mut a,a.text.get(v)); return }
  if continuation==0 { push(mut a,out,v) } else { let items=run(mut a,continuation,v); extend(mut a,out,items) }
  if str.len(a.err)>0 || a.halt!=0 || (a.budget>0 && size(a,out)>=a.budget) { return }
 }; end_input(mut a)
}
fn collection(mut a:Store,x:i64,arg:i64,op:str,out:i64) with fs.Read {
 if kind(a,x)<5 { fail(mut a,"Cannot iterate over "+desc(a,x)); return }
 let map=str.eq(op,"map"); let fold=str.eq(op,"add"); var z=0
 if !fold { z=node(mut a,5,"") }
 var j=first(a,x)
 if !map && !fold {
  var items:Vec[i64]=Vec.with_capacity(size(a,x))
  while j!=0 { items.push(a.e[j+1]); j=a.e[j+2] }
  while items.len()>0 { let item=items.pop(); push(mut a,z,item) }
 }
 while j!=0 && str.len(a.err)==0 {
  let v=a.e[j+1]
  if map {
   if a.trace==0 && arg<a.code.len() && kind(a,arg)==9 && a.code[arg]==8 { let y=field_value(mut a,arg,v); push(mut a,z,y) }
   else { let r=run(mut a,arg,v); extend(mut a,z,r) }
  } else { z=binary(mut a,"+",z,v) }; j=a.e[j+2]
 }
 if str.len(a.err)==0 { push(mut a,out,z) }
}
fn call(mut a:Store,q:i64,x:i64,out:i64,op:str) with fs.Read {
 let t=kind(a,x); let arg=at(a,q,0); let arity=size(a,q)
 var z=0
 if a.env!=0 && !str.starts_with(op,"$") {
  let prefix=op+"/"; let ar=str.from_i64(arity); let sig=prefix+ar; let closure=resolve(a,sig)
  if closure>=0 {
   if a.calls>=512 { fail(mut a,"recursion limit exceeded"); return }
   a.calls+=1; let caller=a.env; let j=first(a,closure); a.env=a.e[j]; let body=a.e[j+1]
   if kind(a,body)==19 { invoke(mut a,body,q,x,out,caller,0) } else { let s=run(mut a,body,x); extend(mut a,out,s) }
   a.calls-=1; a.env=caller; return
  }
 }
 let env_name="$"+"ENV"; let loc_name="$"+"__loc__"
 if str.eq(op,"env") || str.eq(op,env_name) {
  fail(mut a,"Grace cannot enumerate the process environment"); return
 } else if str.eq(op,"get_search_list") { z=resolve(a,"@libraries") }
 else if str.eq(op,"get_prog_origin") { z=string(mut a,sys.cwd()) }
 else if str.eq(op,"get_jq_origin") {
  let exe=sys.arg(0); var cut=str.len(exe); while cut>0 && str.byte_at(exe,cut-1)!=47 { cut-=1 }
  var dir="."; if cut>1 { dir=str.slice(exe,0,cut-1) } else if cut==1 { dir="/" }; z=string(mut a,dir)
 }
 else if str.eq(op,"format") {
  let names=plain(mut a,arg,x); var j=first(a,names)
  while j!=0 && str.len(a.err)==0 {
   let v=a.e[j+1]; j=a.e[j+2]
   if kind(a,v)!=4 { fail(mut a,desc(a,v)+" is not a valid format"); return }
   let name=a.text.get(v)
   if str.eq(name,"json") || str.eq(name,"text") {
    if str.eq(name,"text") && t==4 { z=x } else { z=string(mut a,format.dump(a,x)) }
   } else { z=format.encode(mut a,x,"@"+name) }
   if str.len(a.err)==0 { push(mut a,out,z) }
  }; return
 }
 else if str.eq(op,"modulemeta") {
  if t!=4 { fail(mut a,"modulemeta input module name must be a string"); return }
  let saved=a.env; z=modules.load(mut a,a.text.get(x),"","",false,false,0); a.env=saved
 } else if str.eq(op,"abs") && t!=3 {
  if t<3 { fail(mut a,desc(a,x)+" cannot be negated"); return }; z=x
 } else if arity==0 && math_time.unary(op) { z=math_time.apply(mut a,op,x,-1) }
 else if str.eq(op,"fma") && arity==3 {
  let last=plain(mut a,at(a,q,2),x); var h=first(a,last)
  while h!=0 && str.len(a.err)==0 {
   let rights=plain(mut a,at(a,q,1),x); var j=first(a,rights)
   while j!=0 && str.len(a.err)==0 {
    let lefts=plain(mut a,arg,x); var k=first(a,lefts)
    while k!=0 && str.len(a.err)==0 {
     let v=math_time.fused(mut a,a.e[k+1],a.e[j+1],a.e[h+1]); if str.len(a.err)==0 { push(mut a,out,v) }; k=a.e[k+2]
    }; j=a.e[j+2]
   }; h=a.e[h+2]
  }; return
 }
 else if arity==2 && math_time.binary(op) {
  let rights=plain(mut a,at(a,q,1),x); var j=first(a,rights)
  while j!=0 && str.len(a.err)==0 {
   let lefts=plain(mut a,arg,x); var k=first(a,lefts)
   while k!=0 && str.len(a.err)==0 {
    let v=math_time.apply(mut a,op,a.e[k+1],a.e[j+1]); if str.len(a.err)==0 { push(mut a,out,v) }; k=a.e[k+2]
    if a.budget>0 && size(a,out)>=a.budget { return }
   }; j=a.e[j+2]
  }; return
 } else if str.eq(op,"debug") || str.eq(op,"stderr") {
  if str.eq(op,"stderr") { if t==4 { diagnostic(mut a,a.text.get(x),false) } else { diagnostic(mut a,format.dump(a,x),false) } }
  else if arity==0 { diagnostic(mut a,"[\"DEBUG:\","+format.dump(a,x)+"]",true) } else {
   let vals=run(mut a,arg,x); var j=first(a,vals); while j!=0 { diagnostic(mut a,"[\"DEBUG:\","+format.dump(a,a.e[j+1])+"]",true); j=a.e[j+2] }
  }; z=x
 } else if str.eq(op,"halt") || str.eq(op,"halt_error") {
  var code=0
  if str.eq(op,"halt_error") {
   code=5
   if arity==1 {
    let vals=run(mut a,arg,x); if size(a,vals)==0 { return }; let v=at(a,vals,0)
    if kind(a,v)!=3 { fail(mut a,desc(a,x)+" halt_error/1: number required"); return }
    let n=num(a,v); code=0; if n> -2147483648.0 && n<2147483648.0 { code=(n as i64)%256 }
   }
   if t==4 { diagnostic(mut a,a.text.get(x),false) } else if t!=0 { diagnostic(mut a,format.dump(a,x),true) }
  }
  a.halt=1; a.status=code; a.err="halt"; return
 } else if str.eq(op,"builtins") {
  let names=signatures.names(); z=node(mut a,5,""); for i in 0..names.len() { let s=string(mut a,names.get(i)); push(mut a,z,s) }
 } else if str.eq(op,"any") || str.eq(op,"all") { z=quantify(mut a,x,q,str.eq(op,"all")) }
 else if str.eq(op,"IN") || str.eq(op,"INDEX") || str.eq(op,"JOIN") {
  if t<5 && ((str.eq(op,"INDEX") && arity==1) || (str.eq(op,"JOIN") && arity==2)) { fail(mut a,"Cannot iterate over "+desc(a,x)); return }
  sql(mut a,x,q,op,out); return }
 else if str.eq(op,"recurse") || str.eq(op,"recurse_down") { recurse(mut a,q,x,out); return }
 else if str.eq(op,"paths") || str.eq(op,"leaf_paths") { list_paths(mut a,x,q,str.eq(op,"leaf_paths"),out); return }
 else if str.eq(op,"trim") || str.eq(op,"ltrim") || str.eq(op,"rtrim") { z=builtins.trim(mut a,x,op) }
 else if str.eq(op,"toboolean") {
  if t==1 || t==2 { z=x } else if t==4 && str.eq(a.text.get(x),"true") { z=2 } else if t==4 && str.eq(a.text.get(x),"false") { z=1 } else { fail(mut a,desc(a,x)+" cannot be parsed as a boolean") }
 } else if str.eq(op,"map_values") {
  if t<5 { fail(mut a,"Cannot iterate over "+desc(a,x)); return }
  z=node(mut a,t,""); var j=first(a,x)
  while j!=0 && str.len(a.err)==0 {
   let old=a.budget; a.budget=1; let vals=run(mut a,arg,a.e[j+1]); a.budget=old
   if size(a,vals)>0 { let v=at(a,vals,0); add(mut a,z,a.e[j],v) }; j=a.e[j+2]
  }
 } else if str.eq(op,"walk") { walk_filter(mut a,x,arg,out); return }
 else if str.eq(op,"now") || str.eq(op,"localtime") || str.eq(op,"strflocaltime") || str.eq(op,"gmtime") || str.eq(op,"mktime") || str.eq(op,"strftime") || str.eq(op,"strptime") || str.eq(op,"fromdate") || str.eq(op,"fromdateiso8601") || str.eq(op,"todate") || str.eq(op,"todateiso8601") {
  if arity==0 { z=collections_dates.apply(mut a,x,op,"") } else {
   let vals=plain(mut a,arg,x); var j=first(a,vals)
   while j!=0 && str.len(a.err)==0 {
    let v=a.e[j+1]; j=a.e[j+2]
    if kind(a,v)!=4 { if str.eq(op,"strptime") { fail(mut a,"strptime/1 requires string inputs and arguments") } else { fail(mut a,op+"/1 requires a string format") }; return }
    z=collections_dates.apply(mut a,x,op,a.text.get(v)); if str.len(a.err)==0 { push(mut a,out,z) }
   }; return
  }
 } else if str.eq(op,"input") || str.eq(op,"inputs") {
  if str.eq(op,"inputs") { pull(mut a,out,0); return }
  if a.input==0 { end_input(mut a); fail(mut a,"break"); return }
  let j=a.input; a.input=a.e[j+2]; location(mut a,a.e[j]); let v=a.e[j+1]
  if kind(a,v)==18 { fail(mut a,a.text.get(v)); return }; push(mut a,out,v); return
 } else if str.eq(op,"fromstream") || str.eq(op,"truncate_stream") {
  var base=x; if str.eq(op,"truncate_stream") { base=0 }; let vals=plain(mut a,arg,base); var j=first(a,vals); var tree=0; var depth=0
  if str.eq(op,"truncate_stream") { if j==0 { return }; if t!=3 { fail(mut a,"number required"); return }; depth=num(a,x) as i64 }
  while j!=0 && str.len(a.err)==0 {
   let row=a.e[j+1]; j=a.e[j+2]; let path=at(a,row,0); let n=size(a,path)
   if str.eq(op,"fromstream") {
    if size(a,row)==2 { tree=paths.setpath(mut a,tree,path,at(a,row,1)) }
    if n==0 || (size(a,row)==1 && n==1) { push(mut a,out,tree); tree=0 }
   } else if n>depth {
    let item=node(mut a,5,""); let keys=node(mut a,5,""); var k=first(a,path); var pos=0
    while k!=0 { if pos>=depth { push(mut a,keys,a.e[k+1]) }; k=a.e[k+2]; pos+=1 }
    push(mut a,item,keys); if size(a,row)==2 { push(mut a,item,at(a,row,1)) }; push(mut a,out,item)
   }
  }; return
 } else if str.eq(op,"input_line_number") { z=number(mut a,a.line) }
 else if str.eq(op,"input_filename") { if str.len(a.filename)>0 { z=string(mut a,a.filename) } }
 else if str.eq(op,"tostream") {
  let path=node(mut a,5,"")
  if a.budget==1 {
   var v=x; while size(a,v)>0 { let j=first(a,v); var k=a.e[j]; if kind(a,v)==5 { k=number(mut a,0) }; push(mut a,path,k); v=a.e[j+1] }
   let row=node(mut a,5,""); push(mut a,row,path); push(mut a,row,v); push(mut a,out,row)
  } else { stream.tostream(mut a,out,0,path,x) }; return
 } else if str.eq(op,"nan") { z=node(mut a,3,"null") }
 else if str.eq(op,"infinite") { z=node(mut a,3,"1.7976931348623157e+308") }
 else if str.eq(op,"have_decnum") || str.eq(op,"have_literal_numbers") { z=2 }
 else if str.eq(op,"isnormal") || str.eq(op,"normals") || str.eq(op,"finites") {
  let n=num(a,x); let normal=t==3 && !str.ends_with(a.text.get(x),"e+308") && (n>=2.2250738585072014e-308 || n<= -2.2250738585072014e-308)
  if str.eq(op,"isnormal") { z=yes(normal) } else if normal || (str.eq(op,"finites") && t==3 && !str.ends_with(a.text.get(x),"e+308")) { z=x } else { return }
 }
 else if str.eq(op,"isnan") { z=yes(t==3 && str.eq(a.text.get(x),"null")) }
 else if str.eq(op,"isfinite") { z=yes(t==3 && !str.ends_with(a.text.get(x),"e+308")) }
 else if str.eq(op,"isinfinite") { z=yes(t==3 && str.ends_with(a.text.get(x),"e+308")) }
 else if str.eq(op,"scalars") || str.eq(op,"iterables") || str.eq(op,"values") || str.eq(op,"strings") || str.eq(op,"objects") || str.eq(op,"arrays") || str.eq(op,"booleans") || str.eq(op,"numbers") || str.eq(op,"nulls") {
  let plural=type_name(a,x)+"s"
  if (str.eq(op,"scalars") && t<5) || (str.eq(op,"iterables") && t>=5) || (str.eq(op,"values") && x!=0) || str.eq(op,plural) { push(mut a,out,x) }; return
 } else if str.eq(op,"to_entries") { z=builtins.to_entries(mut a,x) }
 else if str.eq(op,"from_entries") { z=builtins.from_entries(mut a,x) }
 else if str.eq(op,"with_entries") {
  let items=builtins.to_entries(mut a,x); let mapped=node(mut a,5,""); var j=first(a,items)
  while j!=0 { let vals=run(mut a,arg,a.e[j+1]); extend(mut a,mapped,vals); j=a.e[j+2] }; z=builtins.from_entries(mut a,mapped)
 } else if str.eq(op,"explode") {
  if t!=4 { fail(mut a,"explode input must be a string"); return }; z=builtins.explode(mut a,x)
 } else if str.eq(op,"implode") {
  if t!=5 { fail(mut a,"implode input must be an array"); return }
  var j=first(a,x); while j!=0 { let v=a.e[j+1]; if kind(a,v)!=3 { fail(mut a,desc(a,v)+" can't be imploded, unicode codepoint needs to be numeric"); return }; j=a.e[j+2] }; z=builtins.implode(mut a,x)
 }
 else if str.eq(op,"utf8bytelength") {
  if t!=4 { fail(mut a,desc(a,x)+" only strings have UTF-8 byte length"); return }; z=number(mut a,str.len(a.text.get(x)))
 }
 else if str.eq(op,"transpose") {
  if t<5 { fail(mut a,"Cannot iterate over "+desc(a,x)); return }
  var j=first(a,x); var invalid=0; var wide=false
  while j!=0 {
   let row=a.e[j+1]; j=a.e[j+2]
   if magnitude(mut a,row)>0.0 { wide=true }
   if kind(a,row)!=5 && invalid==0 { invalid=row }
  }
  if wide && invalid!=0 { fail(mut a,"Cannot index "+type_name(a,invalid)+" with number (0)"); return }; z=builtins.transpose(mut a,x)
 }
 else if str.eq(op,"flatten") {
  if t<5 { fail(mut a,"Cannot iterate over "+desc(a,x)); return }
  var depth=65536; if arity>0 { let deptharg=run(mut a,arg,x); depth=num(a,at(a,deptharg,0)) as i64 }
  if depth<0 { fail(mut a,"flatten depth must not be negative"); return }; z=builtins.flatten(mut a,x,depth)
 } else if str.eq(op,"combinations") {
  if arity==0 { check_indexable(mut a,x,false); if str.len(a.err)==0 { builtins.combinations(mut a,x,-1,out) }; return }
  let counts=run(mut a,arg,x); var j=first(a,counts)
  var count=0
  while j!=0 && str.len(a.err)==0 { let n=num(a,a.e[j+1]); if n>((65536-count) as f64) { fail(mut a,"combinations count exceeds 65536"); return }; if n>0.0 { count+=n as i64 }; j=a.e[j+2] }
  if str.len(a.err)==0 { builtins.combinations(mut a,x,count,out) }; return
 } else if str.eq(op,"until") || str.eq(op,"while") {
  let until=str.eq(op,"until"); var v=x; var count=0
  while str.len(a.err)==0 {
   if count>=1000000 { fail(mut a,op+" ran too long"); return }; count+=1
   let cond=run(mut a,arg,v); if size(a,cond)==0 { return }
   if size(a,cond)>1 && count>1000000/size(a,cond) { fail(mut a,op+" ran too long"); return }
   if (at(a,cond,0)>1)==until { if until { push(mut a,out,v) }; return }
   if !until { push(mut a,out,v); if a.budget>0 && size(a,out)>=a.budget { return } }
   let next=run(mut a,at(a,q,1),v); if size(a,next)==0 { return }; let y=at(a,next,0)
   if until && v==y { fail(mut a,"until ran too long"); return }; v=y; a.trace=a.e[first(a,next)]
  }; return
 } else if str.eq(op,"split") && arity==2 {
  let patterns=run(mut a,arg,x); let flags=run(mut a,at(a,q,1),x); z=node(mut a,5,"")
  re_form.matches(mut a,x,at(a,patterns,0),at(a,flags,0),"splits",z)
 } else if str.eq(op,"test") || str.eq(op,"match") || str.eq(op,"scan") || str.eq(op,"capture") || str.eq(op,"splits") || str.eq(op,"sub") || str.eq(op,"gsub") {
  let sub=str.eq(op,"sub") || str.eq(op,"gsub"); var fi=1; if sub { fi=2 }
  var flags=0; if arity>fi { let s=run(mut a,at(a,q,fi),x); flags=at(a,s,0) }
  let patterns=run(mut a,arg,x); var j=first(a,patterns)
  while j!=0 && str.len(a.err)==0 {
   let pat=a.e[j+1]; j=a.e[j+2]
   if !sub {
    var pattern=pat; var opts=flags
    if arity==1 && (str.eq(op,"match") || str.eq(op,"test") || str.eq(op,"capture")) {
     if kind(a,pat)==5 && size(a,pat)>0 { pattern=at(a,pat,0); opts=at(a,pat,1) }
     else if kind(a,pat)!=4 { fail(mut a,type_name(a,pat)+" not a string or array"); return }
    }
    re_form.matches(mut a,x,pattern,opts,op,out); continue
   }
   let parts=node(mut a,7,""); re_form.matches(mut a,x,pat,flags,op,parts)
   var k=first(a,parts); var prefixes=node(mut a,7,""); let empty=string(mut a,""); push(mut a,prefixes,empty)
   while k!=0 && str.len(a.err)==0 {
    let item=a.e[k+1]; k=a.e[k+2]; var repl=node(mut a,7,"")
    if kind(a,item)==4 { push(mut a,repl,item) } else { repl=plain(mut a,at(a,q,1),item) }
    let next=node(mut a,7,""); var u=first(a,prefixes)
    while u!=0 && str.len(a.err)==0 {
     var v=first(a,repl); while v!=0 && str.len(a.err)==0 {
      let text=binary(mut a,"+",a.e[u+1],a.e[v+1]); push(mut a,next,text); v=a.e[v+2]
     }; u=a.e[u+2]
    }; prefixes=next
   }
   if str.len(a.err)==0 { extend(mut a,out,prefixes) }
  }; return
 } else if str.eq(op,"pick") {
  let base=node(mut a,5,""); let seq=node(mut a,7,""); collect_paths(mut a,arg,x,base,seq); var j=first(a,seq)
  while j!=0 && str.len(a.err)==0 { let p=a.e[j+1]; let v=paths.getpath(mut a,x,p); z=paths.setpath(mut a,z,p,v); j=a.e[j+2] }
 } else if str.eq(op,"path") || str.eq(op,"del") {
  let base=node(mut a,5,""); let seq=node(mut a,7,""); collect_paths(mut a,arg,x,base,seq)
  if str.eq(op,"path") { extend(mut a,out,seq); return }; z=remove_paths(mut a,x,seq)
 } else if str.eq(op,"getpath") || str.eq(op,"setpath") || str.eq(op,"delpaths") {
  let seq=run(mut a,arg,x); var j=first(a,seq)
  while j!=0 && str.len(a.err)==0 {
   let path=a.e[j+1]; j=a.e[j+2]
   if str.eq(op,"setpath") {
    let vals=run(mut a,at(a,q,1),x); var k=first(a,vals)
    while k!=0 && str.len(a.err)==0 { let item=paths.setpath(mut a,x,path,a.e[k+1]); if str.len(a.err)==0 { push(mut a,out,item) }; k=a.e[k+2] }
   } else {
    if str.eq(op,"delpaths") && kind(a,path)!=5 { fail(mut a,"Paths must be specified as an array"); return }
    if str.eq(op,"getpath") && a.trace!=0 && selected(a,a.trace)==x && kind(a,path)==5 {
     var id=a.trace; var item=x; var edge=first(a,path)
     while edge!=0 { let key=a.e[edge+1]; item=paths.index(mut a,item,key); id=trace(mut a,id,key,item); edge=a.e[edge+2] }
     if str.len(a.err)==0 { add(mut a,out,id,item) }
    } else {
     if str.eq(op,"getpath") { z=paths.getpath(mut a,x,path) } else { z=remove_paths(mut a,x,path) }
     if str.len(a.err)==0 { push(mut a,out,z) }
    }
   }
  }; return
 } else if str.eq(op,loc_name) {
  z=node(mut a,6,""); let file=string(mut a,"file"); let top=string(mut a,"<top-level>"); let line=string(mut a,"line"); let one=number(mut a,1); add(mut a,z,file,top); add(mut a,z,line,one)
 } else if str.starts_with(op,"$") {
  z=resolve(a,op); if z<0 { fail(mut a,op+" is not defined"); return }
 } else if str.eq(op,"error") {
  var e=x; if arity>0 { let r=run(mut a,arg,x); if size(a,r)==0 { return }; e=at(a,r,0) }
  a.thrown=e+1; if kind(a,e)==4 && str.len(a.text.get(e))>0 { fail(mut a,a.text.get(e)) } else { fail(mut a,format.dump(a,e)) }; return
 } else if str.eq(op,"min") || str.eq(op,"max") || str.eq(op,"min_by") || str.eq(op,"max_by") {
  if t!=5 { sort_error(mut a,x,op,arg,arity); return }
  let maximum=str.starts_with(op,"max"); var j=first(a,x); var best= -1
  while j!=0 { let v=a.e[j+1]; var key=v; if arity>0 { key=run(mut a,arg,v) }; if best<0 || (cmp(a,key,best)>=0)==maximum { best=key; z=v }; j=a.e[j+2] }
 } else if str.eq(op,"first") || str.eq(op,"last") || str.eq(op,"isempty") {
  var s=x; if arity>0 { let old=a.budget; if !str.eq(op,"last") { a.budget=1 }; s=run(mut a,arg,x); a.budget=old }
  if str.len(a.err)>0 { return }
  if str.eq(op,"isempty") { z=yes(size(a,s)==0) } else if arity>0 {
   var j=first(a,s); if j==0 { return }; if str.eq(op,"last") { j=a.n[s*4+2] }; add(mut a,out,a.e[j],a.e[j+1]); return
  } else { var i=0; if str.eq(op,"last") { i= -1 }; let key=number(mut a,i); let v=paths.index(mut a,x,key); if str.len(a.err)==0 { access(mut a,out,a.trace,x,key,v) }; return }
 } else if str.eq(op,"repeat") && a.budget>0 {
  let n=a.budget; for i in 0..n { if i>=1000000 { fail(mut a,"repeat ran too long"); return }; let r=run(mut a,arg,x); extend(mut a,out,r); if str.len(a.err)>0 || size(a,out)>=n { break } }; return
 } else if str.eq(op,"limit") || str.eq(op,"skip") || str.eq(op,"nth") {
  bounded(mut a,q,x,out,op); return
 } else if str.eq(op,".") { z=x } else if str.eq(op,"..") { walk(mut a,out,x); return } else if str.eq(op,"empty") { return }
 else if str.eq(op,"type") { z=string(mut a,type_name(a,x)) }
 else if str.eq(op,"not") { z=yes(x<=1) }
 else if str.eq(op,"length") {
  if t==4 { z=number(mut a,chars(a.text.get(x))) } else if t==3 { z=x; let text=a.text.get(x); if str.starts_with(text,"-") { z=node(mut a,3,str.slice(text,1,str.len(text))) } } else if t==1 || t==2 { fail(mut a,desc(a,x)+" has no length"); return } else { z=number(mut a,size(a,x)) }
 } else if str.eq(op,"negate") {
  let r=run(mut a,arg,x); var j=first(a,r)
  while j!=0 {
   let v=a.e[j+1]; let id=a.e[j]; let s=a.text.get(v); j=a.e[j+2]
   if kind(a,v)!=3 { fail(mut a,desc(a,v)+" cannot be negated"); return }
   var y=v
   if str.starts_with(s,"-") { y=node(mut a,3,str.slice(s,1,str.len(s))) } else if !str.eq(s,"null") && (!str.starts_with(s,"0") || num(a,v)!=0.0 || a.depth[v]<0) { y=node(mut a,3,"-"+s) }
   add(mut a,out,id,y)
  }; return
 } else if str.eq(op,"try") {
  z=run(mut a,arg,x); extend(mut a,out,z)
  if str.len(a.err)>0 && a.halt==0 {
   var e=a.thrown-1; if e<0 { e=string(mut a,a.err) }; a.err=""; a.thrown=0; a.breaking=0
   if arity>1 { let rescue=run(mut a,at(a,q,1),e); extend(mut a,out,rescue) }
  }; return
 } else if str.eq(op,"select") {
  let budget=a.budget; a.budget=0; let r=run(mut a,arg,x); a.budget=budget; var j=first(a,r)
  while j!=0 { if a.e[j+1]>1 { push(mut a,out,x); if budget>0 && size(a,out)>=budget { defer_error(mut a); return } }; j=a.e[j+2] }; return
 } else if str.eq(op,"add") && arity==1 {
  let old=a.budget; a.budget=0; let vals=run(mut a,arg,x); a.budget=old; var j=first(a,vals)
  let saved=a.err; a.err=""
  while j!=0 && str.len(a.err)==0 { let v=a.e[j+1]; z=binary(mut a,"+",z,v); j=a.e[j+2] }
  if str.len(a.err)==0 { a.err=saved }
 } else if str.eq(op,"reverse") && t!=5 {
  check_indexable(mut a,x,true); z=node(mut a,5,"")
 } else if str.eq(op,"map") || str.eq(op,"add") || str.eq(op,"reverse") {
  collection(mut a,x,arg,op,out); return
 } else if str.eq(op,"sort") || str.eq(op,"unique") || str.eq(op,"sort_by") || str.eq(op,"unique_by") || str.eq(op,"group_by") {
  if t!=5 { sort_error(mut a,x,op,arg,arity); return }
  var key= -1; if arity>0 { key=arg }; z=sorted(mut a,x,key,op)
 } else if str.eq(op,"range") {
  var start=node(mut a,7,""); var end=arg
  if arity>1 { start=plain(mut a,arg,x); end=at(a,q,1) } else { let zero=number(mut a,0); push(mut a,start,zero) }
  var i=first(a,start)
  while i!=0 && str.len(a.err)==0 {
   let from=a.e[i+1]; i=a.e[i+2]; let ends=plain(mut a,end,x); var j=first(a,ends)
   while j!=0 {
    let stop=num(a,a.e[j+1]); j=a.e[j+2]; var steps=node(mut a,7,"")
    if arity==3 { steps=plain(mut a,at(a,q,2),x) } else { let one=number(mut a,1); push(mut a,steps,one) }
    var k=first(a,steps)
    while k!=0 {
     let step=num(a,a.e[k+1]); k=a.e[k+2]; var cur=num(a,from); var initial=true
     while (step>0.0 && cur<stop) || (step<0.0 && cur>stop) {
      if size(a,out)>=1000000 { fail(mut a,"range ran too long"); return }
      var y=from
      if !initial { if cur> -9007199254740992.0 && cur<9007199254740992.0 && ((cur as i64) as f64)==cur { y=number(mut a,cur as i64) } else { y=real(mut a,cur) } }
      push(mut a,out,y); if a.budget>0 && size(a,out)>=a.budget { return }; initial=false; cur=cur+step
     }
    }
   }
  }; return
 } else if str.eq(op,"keys") || str.eq(op,"keys_unsorted") {
  if t<5 { fail(mut a,desc(a,x)+" has no keys"); return }
  z=node(mut a,5,""); let ids=format.ordered(a,x,t==6 && str.eq(op,"keys"))
  for i in 0..ids.len() { var y=a.e[ids[i]]; if t==5 { y=number(mut a,i) }; push(mut a,z,y) }
 } else if str.eq(op,"tojson") || str.eq(op,"@json") || str.eq(op,"tostring") || str.eq(op,"@text") {
  if t==4 && (str.eq(op,"tostring") || str.eq(op,"@text")) { z=x } else { z=string(mut a,format.dump(a,x)) }
 } else if str.eq(op,"fromjson") || str.eq(op,"tonumber") {
  if str.eq(op,"fromjson") && t!=4 { fail(mut a,desc(a,x)+" only strings can be parsed"); return }
  let text=a.text.get(x); let b=Bytes.from_str(text); let n=b.len()
  var nul=b.find_byte(255,0)
  if nul>=0 && str.eq(op,"tonumber") { fail(mut a,desc(a,x)+" cannot be parsed as a number"); return }
  var visible=n; if nul>=0 { visible=nul }
  let s=b.slice_str(0,visible); var p=query.init(Bytes.from_str(text))
  while nul>=0 { p.b[nul]=0; nul=b.find_byte(255,nul+1) }
  query.skip(mut p)
  let leading=p.i
  if p.i==n && str.eq(op,"fromjson") { fail(mut a,"Expected JSON value (while parsing '"+s+"')"); return }
  z=query.json(mut p,mut a)
  if str.eq(op,"tonumber") { if t==3 { z=x } else if t!=4 || leading!=0 || p.i!=n || kind(a,z)!=3 || str.len(a.err)>0 { a.err=desc(a,x)+" cannot be parsed as a number" } }
  else if str.len(a.err)>0 { var line=1; var col=0; for i in 0..p.i { if b[i]==10 { line+=1; col=0 } else { col+=1 } }; a.err=a.err+" at line "+str.from_i64(line)+", column "+str.from_i64(col)+" (while parsing '"+s+"')" }
  else { query.skip(mut p); if p.i<n { fail(mut a,"Unexpected extra JSON values (while parsing '"+s+"')") } }
 } else if str.eq(op,"ascii_upcase") || str.eq(op,"ascii_downcase") {
  if t!=4 { fail(mut a,op+" input must be a string"); return }
  let text=a.text.get(x)
  if str.eq(op,"ascii_upcase") { let upper=str.to_upper(text); z=string(mut a,upper) }
  else { let lower=str.to_lower(text); z=string(mut a,lower) }
 }
 else if str.starts_with(op,"@") { z=format.encode(mut a,x,op) }
 else if arity==1 && (str.eq(op,"in") || str.eq(op,"contains") || str.eq(op,"inside") || str.eq(op,"split") || str.eq(op,"join") || str.eq(op,"startswith") || str.eq(op,"endswith") || str.eq(op,"ltrimstr") || str.eq(op,"rtrimstr") || str.eq(op,"trimstr") || str.eq(op,"index") || str.eq(op,"rindex") || str.eq(op,"indices") || str.eq(op,"bsearch") || str.eq(op,"has")) {
  let args=run(mut a,arg,x); var j=first(a,args)
  while j!=0 && str.len(a.err)==0 {
   let v=a.e[j+1]; j=a.e[j+2]; let s=a.text.get(x); let d=a.text.get(v)
   if (t!=4 || kind(a,v)!=4) && (str.eq(op,"split") || str.eq(op,"startswith") || str.eq(op,"endswith")) {
    if str.eq(op,"split") { fail(mut a,"split input and separator must be strings") } else { fail(mut a,op+"() requires string inputs") }; return
   }
   if str.eq(op,"split") { z=builtins.split(mut a,s,d) } else if str.eq(op,"join") {
    if t<5 { fail(mut a,"Cannot iterate over "+desc(a,x)); return }; z=builtins.join(mut a,x,v)
   }
   else if str.eq(op,"startswith") { z=yes(str.starts_with(s,d)) } else if str.eq(op,"endswith") { z=yes(str.ends_with(s,d)) }
   else if str.eq(op,"ltrimstr") || str.eq(op,"rtrimstr") || str.eq(op,"trimstr") { z=builtins.trimstr(mut a,x,v,op) }
   else if str.eq(op,"index") || str.eq(op,"rindex") || str.eq(op,"indices") || str.eq(op,"bsearch") { z=search(mut a,op,x,v) }
   else if str.eq(op,"contains") || str.eq(op,"inside") {
    var hay=x; var needle=v; if str.eq(op,"inside") { hay=v; needle=x }
    if !str.eq(type_name(a,hay),type_name(a,needle)) { fail(mut a,desc(a,hay)+" and "+desc(a,needle)+" cannot have their containment checked"); return }
    z=yes(contains(a,hay,needle))
   }
   else if str.eq(op,"has") || str.eq(op,"in") {
    var container=x; var key=v; if str.eq(op,"in") { container=v; key=x }
    let ty=kind(a,container)
    if ty==5 && kind(a,key)==3 { let idx=num(a,key) as i64; z=yes(idx>=0 && idx<size(a,container) && !str.eq(a.text.get(key),"null")) } else if ty==6 && kind(a,key)==4 { z=yes(lookup(a,container,a.text.get(key))!=0) } else if ty==0 { z=1 } else { fail(mut a,"Cannot check whether "+type_name(a,container)+" has a "+type_name(a,key)+" key") }
   }
   else { fail(mut a,op+"/1 is not defined"); return }
   if str.len(a.err)==0 { push(mut a,out,z) }
  }; return
 } else { fail(mut a,op+"/"+str.from_i64(arity)+" is not defined"); return }
 if str.len(a.err)==0 { push(mut a,out,z) }
}
fn branch(mut a:Store,q:i64,x:i64,j:i64,out:i64) with fs.Read {
 if j>=size(a,q) { push(mut a,out,x); return }
 let s=run(mut a,at(a,q,j),x)
 if j+1==size(a,q) { extend(mut a,out,s); return }
 var i=first(a,s)
 while i!=0 {
  if a.e[i+1]>1 { let vals=run(mut a,at(a,q,j+1),x); extend(mut a,out,vals) } else { branch(mut a,q,x,j+2,out) }; i=a.e[i+2]
 }
}
fn slice_value(mut a:Store,v:i64,lo:i64,hi:i64)->i64 {
 if v==0 { return 0 }
 let t=kind(a,v)
 if t!=4 && t!=5 {
  let obj=node(mut a,6,""); let start=string(mut a,"start"); let end=string(mut a,"end")
  add(mut a,obj,start,lo); add(mut a,obj,end,hi); return paths.index(mut a,v,obj)
 }
 if (lo!=0 && kind(a,lo)!=3) || (hi!=0 && kind(a,hi)!=3) { fail(mut a,"Array/string slice indices must be integers"); return 0 }
 var n=size(a,v); if t==4 { n=chars(a.text.get(v)) }
 var begin=num(a,lo) as i64; var end=n
 if hi!=0 { let f=num(a,hi); end=f as i64; if f>(end as f64) && end<9223372036854775807 { end+=1 } }; if begin<0 { begin+=n }; if end<0 { end+=n }
 var pos=0
 if t==4 {
  let s=a.text.get(v); var b=Bytes.new()
  for i in 0..str.len(s) { let c=str.byte_at(s,i); if c<128 || c>=192 { pos+=1 }; if pos>begin && pos<=end { b.push(c) } }
  return string(mut a,b.to_str())
 }
 let y=node(mut a,5,""); var k=first(a,v)
 while k!=0 && pos<end { if pos>=begin { let val=a.e[k+1]; push(mut a,y,val) }; k=a.e[k+2]; pos+=1 }; y
}
pub fn run(mut a:Store,q:i64,x:i64)->i64 with fs.Read {
 let saved=a.trace; let vals=evaluate(mut a,q,x); a.trace=saved
 if saved!=0 && size(a,vals)>0 {
  let t=kind(a,q); let op=a.text.get(q)
  if ((t==15 || t==16) && selected(a,saved)!=at(a,vals,0)) || (t==8 && ((str.eq(op,"negate") && kind(a,at(a,q,0))==9) || str.eq(op,"match"))) || (t==12 && str.ends_with(op,"=") && str.len(op)>1 && !str.eq(op,"==") && !str.eq(op,"!=") && !str.eq(op,"<=") && !str.eq(op,">=")) {
   var j=first(a,vals); while j!=0 { let id=trace(mut a,0,0,-1); a.e[j]=id; j=a.e[j+2] }
  }
 }; vals
}
// Do not return a fresh struct on every pipe and index. Grace allocates
// escaping records in a process-lifetime arena. Save exceptional state in
// a private node, reclaimed by the same mark as the interrupted stream.
fn defer_error(mut a:Store)->i64 {
 if str.len(a.err)==0 && a.halt==0 && a.breaking==0 && a.thrown==0 { return 0 }
 let saved=node(mut a,26,a.err); let i=4*saved
 a.n[i+1]=a.thrown; a.n[i+2]=a.breaking; a.n[i+3]=a.halt
 a.err=""; a.thrown=0; a.breaking=0; a.halt=0; saved
}
fn resume_error(mut a:Store,s:i64) {
 if s==0 || str.len(a.err)!=0 { return }
 let msg=a.text.get(s); if str.len(msg)==0 { return }
 a.err=msg; a.thrown=a.n[s*4+1]; a.breaking=a.n[s*4+2]; a.halt=a.n[s*4+3]
}
// The instruction index is the query node id. Operands live on the existing
// flat edge tape. Negative opcodes address runtime bindings by lexical depth.
fn lexical(mut a:Store,q:i64,mut scope:Vec[i64],depth:i64) {
 let t=kind(a,q); if t<8 || t==19 || depth>=256 { return }
 if t==8 {
  let name=a.text.get(q)
  if str.starts_with(name,"$") {
   var i=scope.len(); while i>0 {
    i-=1; let varname=a.text.get(scope[i]); if str.eq(varname,name) { a.code[q]=i-scope.len(); return }
   }
  }
 }
 var j=first(a,q); var i=0
 if t==14 && (size(a,q)!=2 || kind(a,a.e[j])!=4) { return }
 while j!=0 {
  let v=a.e[j+1]; var binding=0
  if t==14 && i==1 { binding=a.e[first(a,q)] }
  if (t==15 || t==16) && i>=2 { binding=q }
  if binding!=0 { scope.push(binding) }
  if t==11 { lexical(mut a,a.e[j],mut scope,depth+1) }
  lexical(mut a,v,mut scope,depth+1)
  if binding!=0 { scope.pop() }; j=a.e[j+2]; i+=1
 }
}
pub fn compile(mut a:Store,q:i64) {
 var dynamic=false
 for i in 0..a.text.len() { if kind(a,i)==19 { dynamic=true }; a.code.push(0) }
 for i in 0..a.text.len() {
  if kind(a,i)!=8 { continue }; let name=a.text.get(i)
  if str.eq(name,".") { a.code[i]=1 }
  else if !dynamic && size(a,i)==0 {
   if str.eq(name,"empty") { a.code[i]=2 }
   else if str.eq(name,"numbers") { a.code[i]=3 }
   else if str.eq(name,"input_line_number") { a.code[i]=4 }
   else if str.eq(name,"..") { a.code[i]=5 }
   else if str.eq(name,"add") { a.code[i]=6 }
   else if str.eq(name,"keys_unsorted") { a.code[i]=10 }
   else if str.eq(name,"inputs") { a.code[i]=13 }
  } else if !dynamic && size(a,i)==1 {
   if str.eq(name,"map") { a.code[i]=7 }
   else if str.eq(name,"del") { a.code[i]=11 }
   else if str.eq(name,"select") { a.code[i]=12 }
  }
 }
 var scope:Vec[i64]=Vec.new(); lexical(mut a,q,mut scope,0)
 // Keep constant key bytes outside the transient input store. Subscript
 // instructions follow their base, so scalarity propagates along chains.
 for i in 0..a.code.len() {
  if kind(a,i)!=9 || size(a,i)!=2 { continue }
  let base=at(a,i,0); let key=at(a,i,1); let op=a.text.get(i)
  if str.eq(op,"index") && kind(a,key)==4 && kind(a,base)>=8 && (a.code[base]==1 || a.code[base]==8) {
   let name=a.text.get(key); a.code[key]=(a.constants.len()<<32)|str.len(name); a.constants.push_str(name); a.code[i]=8
  }
 }
 for i in 0..a.code.len() {
  if kind(a,i)!=11 { continue }; var j=first(a,i); var single=true
  while j!=0 {
   let v=a.e[j+1]
   if kind(a,a.e[j])!=4 || (kind(a,v)>=8 && a.code[v]!=8 && a.code[v]!=1) { single=false; break }
   j=a.e[j+2]
  }; if single { a.code[i]=9 }
 }
}
fn field_value(mut a:Store,q:i64,x:i64)->i64 {
 if a.code[q]==1 { return x }
 let j=first(a,q); let base=a.e[j+1]; let key=a.e[a.e[j+2]+1]
 let obj=field_value(mut a,base,x); if obj==0 || str.len(a.err)>0 { return 0 }
 if kind(a,obj)!=6 { return paths.index(mut a,obj,key) }
 let slot=a.code[key]; let n=slot&4294967295; let start=slot>>32; var k=first(a,obj)
 while k!=0 {
  let other=a.text.spans[a.e[k]]; if other<0 { return paths.index(mut a,obj,key) }
  if n==(other&4294967295) {
   let pos=other>>32; var i=0
   while i<n && a.constants[start+i]==a.text.b[pos+i] { i+=1 }
   if i==n { return a.e[k+1] }
  }; k=a.e[k+2]
 }; 0
}
// Object consumers can demand just one key. Grace exposes getenv, not environ.
fn projected(mut a:Store,q:i64,x:i64,key:i64)->i64 with fs.Read {
 if kind(a,key)==4 && kind(a,q)==8 && size(a,q)==0 {
  let name=a.text.get(q)
  let env_name="$"+"ENV"
  if (str.eq(name,"env") || str.eq(name,env_name)) && resolve(a,name+"/0")<0 {
   let obj=node(mut a,6,""); let k=a.text.get(key)
   if sys.has_env(k) { let v=string(mut a,sys.env(k)); put(mut a,obj,key,v) }
   let out=node(mut a,7,""); push(mut a,out,obj); return out
  }
 }
 run(mut a,q,x)
}
fn evaluate(mut a:Store,q:i64,x:i64)->i64 with fs.Read {
 let out=node(mut a,7,"")
 if a.e.len()>12000000 { fail(mut a,"evaluation memory limit exceeded") }
 if str.len(a.err)>0 { return out }
 let t=kind(a,q)
 if t<8 { push(mut a,out,q); return out }
 if t==8 && q<a.code.len() {
  let ins=a.code[q]
  if ins<0 {
   var j=a.env; var level= -1; while level>ins { j=a.e[j+2]; level-=1 }
   let v=a.e[j+1]; push(mut a,out,v); return out
  }
  if ins==1 { push(mut a,out,x); return out }
  if ins==2 { return out }
  if ins==3 { if kind(a,x)==3 { push(mut a,out,x) }; return out }
  if ins==4 { let line=number(mut a,a.line); push(mut a,out,line); return out }
  if ins==5 { walk(mut a,out,x); return out }
  if ins==10 && kind(a,x)==6 { let arr=node(mut a,5,""); var j=first(a,x); while j!=0 { let key=a.e[j]; push(mut a,arr,key); j=a.e[j+2] }; push(mut a,out,arr); return out }
  if ins==6 || ins==7 { let name=a.text.get(q); collection(mut a,x,at(a,q,0),name,out); return out }
  if ins==11 && direct_field(a,at(a,q,0),x) {
   let key=at(a,at(a,q,0),1); let result=paths.replace(mut a,x,key,-1); push(mut a,out,result); return out
  }
  if ins==12 && a.trace==0 {
   let arg=at(a,q,0); let budget=a.budget; a.budget=0; let r=run(mut a,arg,x); a.budget=budget; var j=first(a,r)
   while j!=0 { if a.e[j+1]>1 { push(mut a,out,x); if budget>0 && size(a,out)>=budget { defer_error(mut a); return out } }; j=a.e[j+2] }; return out
  }
 }
 if a.trace==0 && q<a.code.len() {
  if t==9 && a.code[q]==8 { let v=field_value(mut a,q,x); if str.len(a.err)==0 { push(mut a,out,v) }; return out }
  if t==11 && a.code[q]==9 {
   let obj=node(mut a,6,""); var j=first(a,q)
   while j!=0 {
    let key=a.e[j]; var v=a.e[j+1]
    if kind(a,v)>=8 { v=field_value(mut a,v,x); if str.len(a.err)>0 { return out } }
    put(mut a,obj,key,v); j=a.e[j+2]
   }; push(mut a,out,obj); return out
  }
 }
 let op=a.text.get(q)
 if t==8 { call(mut a,q,x,out,op); return out }
 let l=at(a,q,0); let r=at(a,q,1)
 if t==12 && str.eq(op,"|") && r!=0 && l<a.code.len() && kind(a,l)==8 && a.code[l]==13 { pull(mut a,out,r); return out }
 if t==22 {
  let vals=run(mut a,l,x)
  if a.breaking==q { a.breaking=0; a.err=""; a.thrown=0 }; return vals
 }
 if t==23 {
  let tag=a.e[first(a,q)]
  let payload=node(mut a,6,""); let key=string(mut a,"__jq"); let id=number(mut a,0); put(mut a,payload,key,id)
  a.breaking=tag; a.thrown=payload+1; a.err="break"; return out
 }
 if t==19 {
  let saved=a.env; let n=size(a,q)-2; let closure=node(mut a,20,"")
  bind(mut a,op+"/"+str.from_i64(n),closure); add(mut a,closure,a.env,q)
  let s=run(mut a,at(a,q,n+1),x); a.env=saved; return s
 }
 if t==17 {
  var acc=node(mut a,7,""); let empty=string(mut a,""); push(mut a,acc,empty); var j=first(a,q)
  while j!=0 {
   let s=run(mut a,a.e[j+1],x); let next=node(mut a,7,""); var i=first(a,s)
   while i!=0 {
    let item=a.e[i+1]; var text=a.text.get(item); if kind(a,item)!=4 { text=format.dump(a,item) }
    var k=first(a,acc); while k!=0 { let v=string(mut a,a.text.get(a.e[k+1])+text); push(mut a,next,v); k=a.e[k+2] }; i=a.e[i+2]
   }; acc=next; j=a.e[j+2]
  }; return acc
 }
 if t==13 {
  branch(mut a,q,x,0,out); return out
 }
 if t>=14 && t<=16 {
  let saved=a.env; var j=0; var acc=x; var next=0; var end=0
  if t!=14 && kind(a,l)==8 && str.eq(a.text.get(l),"range") && size(a,l)==1 && kind(a,at(a,l,0))==3 {
   end=num(a,at(a,l,0)) as i64
  } else { let gen=run(mut a,l,x); j=first(a,gen) }
  let pending=defer_error(mut a)
  if t!=14 { let init=run(mut a,r,x); acc=at(a,init,0) }
  var owner=0
  if t==15 && a.owned==0 && kind(a,r)==11 && size(a,r)==0 && kind(a,acc)==6 {
   let target=tail_assignment(a,at(a,q,2)); if target!=0 { owner=acc; a.owned=acc; a.tail_update=target; a.slots=StrMap.new() }
  }
  while (j!=0 || next<end) && str.len(a.err)==0 {
   var v=0
   if j==0 { if next>=1000000 { fail(mut a,"range ran too long"); break }; v=number(mut a,next); next+=1 } else { v=a.e[j+1]; j=a.e[j+2] }
   if t==14 { apply_pattern(mut a,q,v,x,out) } else {
    bind(mut a,op,v)
    let upd=run(mut a,at(a,q,2),acc); acc=at(a,upd,-1)
    if owner!=0 && acc!=owner { a.owned=0; a.tail_update=0; owner=0 }
    if t==16 && size(a,upd)>0 && str.len(a.err)==0 { if size(a,q)>3 { let extract=run(mut a,at(a,q,3),acc); extend(mut a,out,extract) } else { push(mut a,out,acc) } }
   }
   a.env=saved
  }
  if owner!=0 { a.owned=0; a.tail_update=0 }
  resume_error(mut a,pending)
  if t==15 && str.len(a.err)==0 { push(mut a,out,acc) }; return out
 }
 if t==10 { let arr=node(mut a,5,""); if size(a,q)>0 { let old=a.budget; a.budget=0; let s=run(mut a,l,x); a.budget=old; extend(mut a,arr,s) }; if str.len(a.err)==0 { push(mut a,out,arr) }; return out }
 if t==11 {
  var acc=node(mut a,7,""); let obj=node(mut a,6,""); push(mut a,acc,obj); var j=first(a,q)
  while j!=0 && size(a,acc)>0 && str.len(a.err)==0 {
   let keys=run(mut a,a.e[j],x); if size(a,keys)==0 { return out }
   let vals=run(mut a,a.e[j+1],x); let next=node(mut a,7,""); var i=first(a,acc)
   while i!=0 {
    var k=first(a,keys)
    while k!=0 {
     let key=a.e[k+1]; var h=first(a,vals)
     while h!=0 {
      let item=node(mut a,6,""); extend(mut a,item,a.e[i+1]); put(mut a,item,key,a.e[h+1]); push(mut a,next,item); h=a.e[h+2]
     }; k=a.e[k+2]
    }; i=a.e[i+2]
   }; acc=next; j=a.e[j+2]
  }; return acc
 }
 if t==12 && a.trace==0 && l<a.code.len() && kind(a,l)==9 && a.code[l]==8 && kind(a,r)<=4 && (str.eq(op,"==") || str.eq(op,"!=") || str.eq(op,"<") || str.eq(op,">") || str.eq(op,"<=") || str.eq(op,">=")) {
  let left=field_value(mut a,l,x); if str.len(a.err)==0 { let result=binary(mut a,op,left,r); push(mut a,out,result) }; return out
 }
 if t==12 && (str.eq(op,"=") || str.eq(op,"|=") || str.eq(op,"//=") || str.eq(op,"+=") || str.eq(op,"-=") || str.eq(op,"*=") || str.eq(op,"/=") || str.eq(op,"%=")) { update(mut a,q,x,out,op); return out }
 if (t==9 && size(a,q)>1) || (t==12 && !str.eq(op,",") && !str.eq(op,"|") && !str.eq(op,"//") && !str.eq(op,"and") && !str.eq(op,"or")) {
  let budget=a.budget; if str.eq(op,"optional") { a.budget=0 }
  let right=plain(mut a,r,x); a.budget=budget; var j=first(a,right); let pending=defer_error(mut a)
  while j!=0 && str.len(a.err)==0 {
   let key=a.e[j+1]; var demand=0; if t==9 && size(a,q)==2 { demand=key }
   let lefts=projected(mut a,l,x,demand); var k=first(a,lefts)
   while k!=0 && str.len(a.err)==0 {
    let v=a.e[k+1]; let id=a.e[k]
    if t==9 && id!=0 && selected(a,id)!=v { fail(mut a,"Invalid path expression near attempt to access element "+format.dump(a,key)+" of "+format.dump(a,v)); return out }
    if t==12 {
     let y=binary(mut a,op,v,key); if str.len(a.err)==0 { push(mut a,out,y) }
    } else if size(a,q)==3 {
     let hi=plain(mut a,at(a,q,2),x); var h=first(a,hi)
     while h!=0 && str.len(a.err)==0 {
      let end=a.e[h+1]; let y=slice_value(mut a,v,key,end)
      if id==0 { if str.len(a.err)==0 { push(mut a,out,y) } } else {
       let obj=node(mut a,6,""); let start_key=string(mut a,"start"); let end_key=string(mut a,"end")
       add(mut a,obj,start_key,key); add(mut a,obj,end_key,end); access(mut a,out,id,v,obj,y)
      }; h=a.e[h+2]
     }
    } else {
     var y=0; if id==0 || v!=0 || key!=0 || str.eq(a.text.get(l),"optional") || str.eq(a.text.get(l),"try") { y=paths.index(mut a,v,key) }
     if str.len(a.err)==0 { access(mut a,out,id,v,key,y) } else if str.eq(op,"optional") { a.err="" }
    }; if a.budget>0 && size(a,out)>=a.budget { return out }; k=a.e[k+2]
   }; j=a.e[j+2]
  }; resume_error(mut a,pending); return out
 }
 let budget=a.budget
 let prior_retry=a.retry; let input_trace=a.trace; let input_pos=a.input
 var demand=0
 if str.eq(op,"|") {
  a.retry=0
  if kind(a,r)==8 {
   let consumer=a.text.get(r)
   if str.eq(consumer,"select") { let source=a.text.get(l); if !str.eq(source,"repeat") { a.budget=0 } }
   if str.eq(consumer,"has") && resolve(a,"has/1")<0 { demand=at(a,r,0) }
  }
 }
 let left=projected(mut a,l,x,demand); a.budget=budget
 let fallback=a.retry; if str.eq(op,"|") && fallback==0 { a.retry=prior_retry }
 if str.eq(op,",") { extend(mut a,out,left); if a.budget>0 && size(a,out)>=a.budget { return out }; let right=run(mut a,r,x); extend(mut a,out,right); return out }
 let pending=defer_error(mut a)
 var i=first(a,left)
 while i!=0 && str.len(a.err)==0 {
  let v=a.e[i+1]; a.trace=a.e[i]
  if t==9 {
   if a.trace!=0 && selected(a,a.trace)!=v { fail(mut a,"Invalid path expression near attempt to iterate through "+format.dump(a,v)) } else if kind(a,v)<5 { fail(mut a,"Cannot iterate over "+desc(a,v)) } else if a.trace==0 { extend(mut a,out,v) } else {
    var j=first(a,v); var pos=0
    while j!=0 && str.len(a.err)==0 {
     var key=a.e[j]; if kind(a,v)==5 { key=number(mut a,pos) }; access(mut a,out,a.trace,v,key,a.e[j+1]); j=a.e[j+2]; pos+=1
    }
   }
  } else if str.eq(op,"|") {
   let s=run(mut a,r,v); extend(mut a,out,s)
   // A destructuring alternative covers its downstream continuation too.
   if fallback!=0 && str.len(a.err)>0 && a.halt==0 && a.breaking==0 && a.forced==0 {
    defer_error(mut a); a.retry=prior_retry; a.forced=fallback; a.input=input_pos; a.trace=input_trace
    let retry=run(mut a,q,x); a.forced=0; extend(mut a,out,retry); return out
   }
   if a.budget>0 && size(a,out)>=a.budget { break }
  }
  else if str.eq(op,"//") { if v>1 { push(mut a,out,v) } }
  else if str.eq(op,"and") && v<=1 { push(mut a,out,1) }
  else if str.eq(op,"or") && v>1 { push(mut a,out,2) }
  else {
   let right=run(mut a,r,x); var j=first(a,right)
   while j!=0 { let y=binary(mut a,op,v,a.e[j+1]); if str.len(a.err)==0 { add(mut a,out,a.e[j],y) }; j=a.e[j+2] }
  }
  i=a.e[i+2]
 }
 if budget<=0 || size(a,out)<budget { resume_error(mut a,pending) }
 if str.eq(op,"//") && size(a,out)==0 { let s=run(mut a,r,x); extend(mut a,out,s) }
 out
}
