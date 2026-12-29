use std.str
use value.{Store,node,add,push,kind,first,size,at,lookup,type_name,fail}
use format
use value.{number,chars,string}
fn invalid(mut a:Store,x:i64,k:i64) {
 fail(mut a,"Cannot index "+type_name(a,x)+" with "+type_name(a,k)+" ("+format.preview(a,k,29)+")")
}
fn bound(mut a:Store,key:i64,s:str,n:i64,default_val:i64)->i64 {
 let j=lookup(a,key,s); if j==0 || a.e[j+1]==0 { return default_val }
 let v=a.e[j+1]; if kind(a,v)!=3 { fail(mut a,"Array/string slice indices must be integers"); return default_val }
 var pos=str.parse_f64_or(a.text.get(v),0.0) as i64
 if pos<0 { pos+=n }; if pos<0 { return 0 }; if pos>n { return n }; pos
}
fn slice(mut a:Store,x:i64,key:i64,repl:i64)->i64 {
 if lookup(a,key,"start")==0 || lookup(a,key,"end")==0 { fail(mut a,"Array/string slice indices must be integers"); return 0 }
 var n=size(a,x); if kind(a,x)==4 { n=chars(a.text.get(x)) }
 let lo=bound(mut a,key,"start",n,0); let hi=bound(mut a,key,"end",n,n)
 if kind(a,x)==4 {
  if repl!= -2 { fail(mut a,"Cannot update string slices"); return 0 }
  let s=a.text.get(x); var b=Bytes.new(); var pos=0
  for i in 0..str.len(s) { let c=str.byte_at(s,i); if c<128 || c>=192 { pos+=1 }; if pos>lo && pos<=hi { b.push(c) } }
  return string(mut a,b.to_str())
 }
 let arr=node(mut a,5,""); var i=0; var j=first(a,x)
 if repl>=0 && kind(a,repl)!=5 { fail(mut a,"A slice of an array can only be assigned another array"); return 0 }
 while i<=n {
  if i==lo && repl>=0 { var k=first(a,repl); while k!=0 { let y=a.e[k+1]; push(mut a,arr,y); k=a.e[k+2] } }
  if j==0 { break }
  if (repl== -2)==(i>=lo && i<hi) { let v=a.e[j+1]; push(mut a,arr,v) }; j=a.e[j+2]; i+=1
 }; arr
}
pub fn index(mut a:Store,x:i64,key:i64)->i64 {
 let t=kind(a,x); let u=kind(a,key)
 if x==0 && (u==3 || u==4 || u==6) { return 0 }
 if u==6 && (t==4 || t==5) { return slice(mut a,x,key,-2) }
 if u==5 && t==5 {
  let matches=node(mut a,5,""); var j=first(a,x); var pos=0
  while j!=0 && size(a,key)>0 && pos+size(a,key)<=size(a,x) {
   var k=first(a,key); var i=j
   while k!=0 && str.eq(format.dump(a,a.e[k+1]),format.dump(a,a.e[i+1])) { k=a.e[k+2]; i=a.e[i+2] }
   if k==0 { let index=number(mut a,pos); push(mut a,matches,index) }; j=a.e[j+2]; pos+=1
  }; return matches
 }
 if t==6 && u==4 { let name=a.text.get(key); let j=lookup(a,x,name); if j==0 { return 0 }; return a.e[j+1] }
 if t==5 && u==3 { if str.eq(a.text.get(key),"null") { return 0 }; return at(a,x,str.parse_f64_or(a.text.get(key),0.0) as i64) }
 invalid(mut a,x,key); 0
}
pub fn getpath(mut a:Store,x:i64,path:i64)->i64 {
 if kind(a,path)!=5 { fail(mut a,"Path must be specified as an array"); return 0 }
 var y=x; var j=first(a,path)
 while j!=0 && y!=0 && str.len(a.err)==0 { y=index(mut a,y,a.e[j+1]); j=a.e[j+2] }; y
}
// Rebuild just the ancestors of a changed value; unchanged subtrees remain shared.
pub fn replace(mut a:Store,x:i64,key:i64,v:i64)->i64 {
 if x==0 && v<0 { return x }
 if kind(a,key)==6 { return slice(mut a,x,key,v) }
 if kind(a,key)==4 {
  let name=a.text.get(key); let found=lookup(a,x,name); let obj=node(mut a,6,""); var j=first(a,x)
  while j!=0 {
   let k=a.e[j]; let old=a.e[j+1]
   if j!=found { add(mut a,obj,k,old) } else if v>=0 { add(mut a,obj,k,v) }; j=a.e[j+2]
  }
  if found==0 && v>=0 { add(mut a,obj,key,v) }; return obj
 }
 var pos=str.parse_f64_or(a.text.get(key),0.0) as i64
 if pos<0 { pos+=size(a,x) }
 if pos<0 { if v>=0 { fail(mut a,"Out of bounds negative array index") }; return x }
 if pos>536870911 { fail(mut a,"Array index too large"); return x }
 let arr=node(mut a,5,""); var j=first(a,x); var i=0
 while j!=0 {
  let old=a.e[j+1]
  if i!=pos { push(mut a,arr,old) } else if v>=0 { push(mut a,arr,v) }
  j=a.e[j+2]; i+=1
 }
 if i<=pos && v>=0 { while i<pos { push(mut a,arr,0); i+=1 }; push(mut a,arr,v) }; arr
}
pub fn setpath(mut a:Store,x:i64,path:i64,v:i64)->i64 {
 if kind(a,path)!=5 { fail(mut a,"Path must be specified as an array"); return 0 }
 if size(a,path)>65536 { fail(mut a,"Path too deep"); return 0 }
 var stack:Vec[i64]=Vec.with_capacity(size(a,path)*2)
 var j=first(a,path); var y=x
 while j!=0 && str.len(a.err)==0 {
  let key=a.e[j+1]; stack.push(y); stack.push(key); j=a.e[j+2]
  if v<0 && j==0 && y!=0 {
   let t=kind(a,y); let u=kind(a,key)
   if t<5 { fail(mut a,"Cannot delete fields from "+type_name(a,y)); return x }
   if t==5 && u!=3 && u!=6 { fail(mut a,"Cannot delete "+type_name(a,key)+" element of array"); return x }
   if t==6 && u!=4 { fail(mut a,"Cannot delete "+type_name(a,key)+" field of object"); return x }
  }
  y=index(mut a,y,key)
  if v<0 && y==0 && j!=0 { return x }
 }
 var result=v
 while stack.len()>0 && str.len(a.err)==0 { let key=stack.pop(); let parent=stack.pop(); result=replace(mut a,parent,key,result) }
 if result<0 { return 0 }; result
}
