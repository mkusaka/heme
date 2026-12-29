use std.fs
use std.str
use query
use stream
use value.{Store,node,string,kind,first,size,at,push,add,put,lookup,bind,resolve,fail}

fn member(mut a:Store,obj:i64,k:str,v:i64) { let key=string(mut a,k); put(mut a,obj,key,v) }
fn get(a:Store,obj:i64,k:str)->i64 { let j=lookup(a,obj,k); if j==0 { return 0 }; a.e[j+1] }
fn find(a:Store,name:str,search:str,data:bool)->str with fs.Read {
 let dirs=resolve(a,"@libraries"); let parts=str.split(name,"/"); let base=parts.get(parts.len()-1)
 var ext=".jq"; if data { ext=".json" }
 var j=first(a,dirs); var dir=search
 while str.len(dir)>0 || j!=0 {
  if str.len(dir)==0 { dir=a.text.get(a.e[j+1]); j=a.e[j+2] }
  let stem=dir+"/"+name; if fs.exists(stem+ext) { return stem+ext }
  let nested=stem+"/"+base+ext; if fs.exists(nested) { return nested }; dir=""
 }; ""
}
fn skip(mut p:query.Parser,c:i64)->bool {
 query.skip_query(mut p); if p.i>=p.b.len() || p.b[p.i]!=c { return false }; p.i+=1; true
}
pub fn imports(mut a:Store,mut p:query.Parser,meta:i64,deps:i64,depth:i64) with fs.Read {
 while str.len(a.err)==0 {
  query.skip_query(mut p)
  if query.keyword(mut p,"module") {
   let info=query.json(mut p,mut a); var j=first(a,info)
   while j!=0 { put(mut a,meta,a.e[j],a.e[j+1]); j=a.e[j+2] }
   if !skip(mut p,59) { fail(mut a,"expected ';'") }; continue
  }
  let include=query.keyword(mut p,"include"); if !include && !query.keyword(mut p,"import") { break }
  let path=query.json(mut p,mut a); if kind(a,path)!=4 { fail(mut a,"module name must be a string"); return }
  let name=a.text.get(path); var alias=""; var data=false
  if !include {
   if !query.keyword(mut p,"as") { fail(mut a,"expected as"); return }
   data=skip(mut p,36); alias=query.word(mut p)
  }
  var options=0; if !skip(mut p,59) { options=query.json(mut p,mut a); if !skip(mut p,59) { fail(mut a,"expected ';'"); return } }
  let dep=node(mut a,6,""); let label=string(mut a,alias); member(mut a,dep,"as",label); var flag=1; if data { flag=2 }
  member(mut a,dep,"is_data",flag); member(mut a,dep,"relpath",path); push(mut a,deps,dep)
  let search=get(a,options,"search"); var dir=""; if kind(a,search)==4 { dir=a.text.get(search) }
  load(mut a,name,alias,dir,data,get(a,options,"optional")==2,depth+1)
 }
}
pub fn load(mut a:Store,name:str,alias:str,search:str,data:bool,optional:bool,depth:i64)->i64 with fs.Read {
 if depth>64 { fail(mut a,"too many nested imports"); return 0 }
 if str.contains("/"+name+"/","/../") { fail(mut a,"Relative paths to modules may not traverse to parent directories ("+name+")"); return 0 }
 let path=find(a,name,search,data)
 if str.len(path)==0 { if !optional { fail(mut a,"module not found: "+name) }; return 0 }
 let bytes=fs.read_bytes(path)
 if data {
  let docs=node(mut a,7,""); stream.documents(mut a,docs,bytes,0,0); let arr=node(mut a,5,""); var j=first(a,docs)
  while j!=0 { let v=a.e[j+1]; if kind(a,v)==18 { fail(mut a,a.text.get(v)); return 0 }; push(mut a,arr,v); j=a.e[j+2] }
  bind(mut a,"$"+alias,arr); bind(mut a,"$"+alias+"::"+alias,arr); return arr
 }
 let meta=node(mut a,6,""); let deps=node(mut a,5,""); let defs=node(mut a,5,"")
 var p=query.init(Bytes.from_str(bytes.to_str()+"\n.")); let saved=a.env
 imports(mut a,mut p,meta,deps,depth); if str.len(a.err)>0 { return 0 }
 var q=query.expr(mut p,mut a,1); var closures:Vec[i64]=Vec.new()
 while kind(a,q)==19 && str.len(a.err)==0 {
  let arity=size(a,q)-2; let sig=a.text.get(q)+"/"+str.from_i64(arity); let item=string(mut a,sig); push(mut a,defs,item)
  let closure=node(mut a,20,""); bind(mut a,sig,closure); add(mut a,closure,a.env,q); closures.push(closure); q=at(a,q,-1)
 }
 a.env=saved; var prefix=""; if str.len(alias)>0 { prefix=alias+"::" }
 for i in 0..closures.len() { bind(mut a,prefix+a.text.get(at(a,defs,i)),closures[i]) }
 member(mut a,meta,"deps",deps); member(mut a,meta,"defs",defs); meta
}
