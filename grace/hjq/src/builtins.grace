use std.str
use value.{Store,kind,first,size,at,add,node,push,put,lookup,string,number,chars,scalar,fail,type_name}
use format
fn desc(a:Store,x:i64)->str { format.desc(a,x) }
pub fn to_entries(mut a:Store,x:i64)->i64 {
 let result=node(mut a,5,""); let key=string(mut a,"key"); let val=string(mut a,"value")
 if kind(a,x)<5 { fail(mut a,desc(a,x)+" has no keys"); return 0 }
 var j=first(a,x); var pos=0
 while j!=0 {
  var k=a.e[j]; let v=a.e[j+1]; let obj=node(mut a,6,"")
  if kind(a,x)==5 { k=number(mut a,pos) }
  add(mut a,obj,key,k); add(mut a,obj,val,v); push(mut a,result,obj); pos+=1; j=a.e[j+2]
 }; result
}
pub fn from_entries(mut a:Store,x:i64)->i64 {
 if kind(a,x)<5 { fail(mut a,"Cannot iterate over "+desc(a,x)); return 0 }
 let obj=node(mut a,6,""); var j=first(a,x)
 while j!=0 {
  let item=a.e[j+1]
  if item!=0 && kind(a,item)!=6 { fail(mut a,"Cannot index "+type_name(a,item)+" with string (\"key\")"); return 0 }
  var k=lookup(a,item,"key")
  if k==0 || a.e[k+1]<=1 { k=lookup(a,item,"Key") }; if k==0 || a.e[k+1]<=1 { k=lookup(a,item,"name") }; if k==0 || a.e[k+1]<=1 { k=lookup(a,item,"Name") }
  var key=0; if k!=0 { key=a.e[k+1] }
  if kind(a,key)!=4 { fail(mut a,"Cannot use "+desc(a,key)+" as object key"); return 0 }
  var p=lookup(a,item,"value"); if p==0 { p=lookup(a,item,"Value") }
  var v=0; if p!=0 { v=a.e[p+1] }; put(mut a,obj,key,v); j=a.e[j+2]
 }; obj
}
pub fn flatten(mut a:Store,x:i64,limit:i64)->i64 {
 let result=node(mut a,5,""); var stack:Vec[i64]=Vec.new(); var j=first(a,x)
 while j!=0 || stack.len()>0 {
  if j==0 { j=stack.pop(); continue }
  let v=a.e[j+1]; j=a.e[j+2]
  if kind(a,v)==5 && stack.len()<limit { stack.push(j); j=first(a,v) } else { push(mut a,result,v) }
 }; result
}
pub fn transpose(mut a:Store,x:i64)->i64 {
 let arr=node(mut a,5,""); var rows:Vec[i64]=Vec.new(); var j=first(a,x)
 while j!=0 { rows.push(first(a,a.e[j+1])); j=a.e[j+2] }
 while true {
  let row=node(mut a,5,""); var more=false
  for i in 0..rows.len() {
   let k=rows[i]; var v=0; if k!=0 { more=true; v=a.e[k+1]; rows[i]=a.e[k+2] }; push(mut a,row,v)
  }
  if !more { break }; push(mut a,arr,row)
 }; arr
}
pub fn combinations(mut a:Store,x:i64,n:i64,out:i64) {
 if n>65536 { fail(mut a,"combinations count exceeds 65536"); return }
 var start:Vec[i64]=Vec.new(); var cur:Vec[i64]=Vec.new()
 var j=first(a,x)
 if n<0 {
  while j!=0 {
   let pool=a.e[j+1]
   if kind(a,pool)<5 { fail(mut a,"Cannot iterate over "+desc(a,pool)); return }
   if size(a,pool)==0 { return }
   start.push(first(a,pool)); j=a.e[j+2]
  }
 } else {
  if n>0 && kind(a,x)<5 { fail(mut a,"Cannot iterate over "+desc(a,x)); return }
  for i in 0..n { start.push(j) }
 }
 for i in 0..start.len() { if start[i]==0 { return }; cur.push(start[i]) }
 while true {
  let arr=node(mut a,5,""); for i in 0..cur.len() { let v=a.e[cur[i]+1]; push(mut a,arr,v) }; push(mut a,out,arr)
  if a.budget>0 && size(a,out)>=a.budget { return }
  var i=cur.len()
  while i>0 { i-=1; cur[i]=a.e[cur[i]+2]; if cur[i]!=0 { break }; cur[i]=start[i]; if i==0 { return } }
  if cur.len()==0 { return }
 }
}
pub fn explode(mut a:Store,x:i64)->i64 {
 let arr=node(mut a,5,""); let s=a.text.get(x); let n=str.len(s); var i=0
 while i<n {
  var c=str.byte_at(s,i); i+=1; var m=0
  if c==255 { c=0 } else if c>=240 { m=3; c=c&7 } else if c>=224 { m=2; c=c&15 } else if c>=192 { m=1; c=c&31 }
  while i<n && m>0 { c=c*64+(str.byte_at(s,i)&63); i+=1; m-=1 }
  let v=number(mut a,c); push(mut a,arr,v)
 }; arr
}
pub fn implode(mut a:Store,x:i64)->i64 {
 var b=Bytes.new(); var j=first(a,x)
 while j!=0 {
  let v=a.e[j+1]; var c=str.parse_f64_or(a.text.get(v),-1.0) as i64
  if c<0 || c>1114111 || (c>=55296 && c<=57343) { c=65533 }; scalar(mut b,c); j=a.e[j+2]
 }; string(mut a,b.to_str())
}
pub fn join(mut a:Store,x:i64,sep:i64)->i64 {
 var b=Bytes.new(); var j=first(a,x)
 while j!=0 {
  let v=a.e[j+1]
  if j!=first(a,x) && sep!=0 {
   if kind(a,sep)!=4 { let prefix=string(mut a,b.to_str()); fail(mut a,desc(a,prefix)+" and "+desc(a,sep)+" cannot be added"); return 0 }
   b.push_str(a.text.get(sep))
  }
  if kind(a,v)>=5 { let prefix=string(mut a,b.to_str()); fail(mut a,desc(a,prefix)+" and "+desc(a,v)+" cannot be added"); return 0 }
  if v!=0 { b.push_str(a.text.get(v)) }; j=a.e[j+2]
 }; string(mut a,b.to_str())
}
pub fn split(mut a:Store,s:str,d:str)->i64 {
 let result=node(mut a,5,""); let n=str.len(s); let m=str.len(d); var i=0
 if n==0 { return result }
 while i<=n {
  var end=n
  if m==0 {
   if i==n { break }; end=i+1
   while end<n && (str.byte_at(s,end)&192)==128 { end+=1 }
  } else { end=str.find_from(s,d,i); if end<0 { end=n } }
  let v=string(mut a,str.slice(s,i,end)); push(mut a,result,v); i=end+m
 }; result
}
fn whitespace(c:i64)->bool {
 (c>=9 && c<=13) || c==32 || c==133 || c==160 || c==5760 || (c>=8192 && c<=8202) || c==8232 || c==8233 || c==8239 || c==8287 || c==12288
}
pub fn trim(mut a:Store,x:i64,op:str)->i64 {
 if kind(a,x)!=4 { fail(mut a,"trim input must be a string"); return 0 }
 let s=a.text.get(x); let n=str.len(s); var i=0; var start=n; var end=0
 while i<n {
  let pos=i; var c=str.byte_at(s,i); i+=1
  if c>=192 && c!=255 {
   if c>=240 { c=c&7 } else if c>=224 { c=c&15 } else { c=c&31 }
   while i<n && (str.byte_at(s,i)&192)==128 { c=c*64+(str.byte_at(s,i)&63); i+=1 }
  }
  if !whitespace(c) { if start==n { start=pos }; end=i }
 }
 if str.eq(op,"rtrim") { start=0 }; if str.eq(op,"ltrim") { end=n }
 if end<=start { return string(mut a,"") }; string(mut a,str.slice(s,start,end))
}
pub fn trimstr(mut a:Store,x:i64,v:i64,op:str)->i64 {
 if kind(a,x)!=4 || kind(a,v)!=4 {
  if str.eq(op,"rtrimstr") { fail(mut a,"endswith() requires string inputs") } else { fail(mut a,"startswith() requires string inputs") }; return 0
 }
 let s=a.text.get(x); let d=a.text.get(v); var start=0; var end=str.len(s)
 if !str.eq(op,"rtrimstr") && str.starts_with(s,d) { start=str.len(d) }
 if !str.eq(op,"ltrimstr") && end-start>=str.len(d) && str.ends_with(s,d) { end-=str.len(d) }
 string(mut a,str.slice(s,start,end))
}
pub fn string_indices(mut a:Store,s:str,d:str)->i64 {
 let arr=node(mut a,5,""); var i=0
 if str.len(d)>0 {
  while i<str.len(s) {
   let j=str.find_from(s,d,i); if j<0 { break }; let v=number(mut a,chars(str.slice(s,0,j))); push(mut a,arr,v); i=j+1
  }
 }; arr
}
