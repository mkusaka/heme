use std.str
use std.simd.{u8x16}
use value
use value.{Store,node,add,push,put,string,fail,digit,scalar,decimal_text,kind,first}
pub struct Parser { pub b:Bytes, pub i:i64, pub depth:i64, pub borrow:i64, pub seq:i64 }
pub fn init(b:Bytes)->Parser { Parser{b:b,i:0,depth:0,borrow:0,seq:0} }
fn peek(p:Parser)->i64 { if p.i>=p.b.len() { return -1 }; p.b[p.i] }
fn eat(mut p:Parser,c:i64)->bool { if peek(p)!=c { return false }; p.i+=1; true }
pub fn skip(mut p:Parser) { while p.i<p.b.len() { let c=p.b[p.i]; if c!=32 && c!=9 && c!=13 && c!=10 { break }; p.i+=1 } }
fn hex4(mut p:Parser,mut a:Store)->i64 {
 var n=0
 for j in 0..4 {
  let c=peek(p)
  if digit(c) { n=n*16+c-48 } else if (c|32)>=97 && (c|32)<=102 { n=n*16+(c|32)-87 } else { if c==34 || c<0 { fail(mut a,"Invalid \\uXXXX escape") } else { fail(mut a,"Invalid characters in \\uXXXX escape") }; return 0 }
  p.i+=1
 }
 n
}
fn quoted(mut p:Parser,mut a:Store)->i64 { parse_string(mut p,mut a,false) }
fn parse_string(mut p:Parser,mut a:Store,interp:bool)->i64 {
 var parts=0
 p.i+=1
 if p.borrow!=0 && !interp && p.i<2147483648 {
  let start=p.i; var j=start
  while j+16<=p.b.len() {
   let block=u8x16.load(p.b,j)
   if block.eq(u8x16.splat(34)).any() || block.eq(u8x16.splat(92)).any() || block.lt(u8x16.splat(32)).any() || block.ge(u8x16.splat(127)).any() { break }; j+=16
  }
  while j<p.b.len() {
   let c=p.b[j]
   if c==34 { p.i=j+1; return value.span(mut a,4,start,j-start) }
   if c<32 || c==92 || c>=127 { break }; j+=1
  }
 }
 var b=Bytes.new()
 while p.i<p.b.len() {
  let c=p.b[p.i]; p.i+=1
  if c==34 {
   let text=b.to_str(); let tail=string(mut a,text); if parts==0 { return tail }
   push(mut a,parts,tail); return parts
  }
  if c==92 {
   let e=peek(p); if e<0 { break }; p.i+=1
   if e==40 && interp {
    if parts==0 { parts=node(mut a,17,"") }
    let literal=string(mut a,b.to_str()); push(mut a,parts,literal); b=Bytes.new()
    let sub=expr(mut p,mut a,1); push(mut a,parts,sub); expect(mut p,mut a,41)
   } else if e==117 {
    var u=hex4(mut p,mut a)
    if u>=55296 && u<56320 && eat(mut p,92) && eat(mut p,117) {
     let lo=hex4(mut p,mut a)
     if lo<56320 || lo>=57344 { a.err="Invalid \\uXXXX\\uXXXX surrogate pair escape"; u=65533 } else { u=65536+(u-55296)*1024+lo-56320 }
    }
    if u>=56320 && u<57344 { u=65533 }
    if u>=55296 && u<56320 { fail(mut a,"Invalid \\uXXXX\\uXXXX surrogate pair escape") }
    scalar(mut b,u)
   } else if e==34 || e==47 || e==92 { b.push(e) } else {
    let v=match e { 98=>8,102=>12,110=>10,114=>13,116=>9,_=>0 }
    if v==0 { fail(mut a,"Invalid escape") }; b.push(v)
   }
  } else if c>=128 {
   if c<194 || c>244 { b.push_str("�"); continue }
   var width=2; if c>=240 { width=4 } else if c>=224 { width=3 }
   let start=p.i-1
   while p.i-start<width && p.i<p.b.len() && (p.b[p.i]&192)==128 { p.i+=1 }
   let s=p.b.slice_str(start,p.i-start); if str.is_valid_utf8(s) { b.push_str(s) } else { b.push_str("�") }
  } else { if c<32 { fail(mut a,"Invalid string: control characters from U+0000 through U+001F must be escaped") }; b.push(c) }
 }
 a.err="Unfinished string at EOF"; 0
}
fn number_text(mut p:Parser,mut a:Store)->i64 {
 let start=p.i
 eat(mut p,45)
 let digits=p.i; while digit(peek(p)) { p.i+=1 }
 var canonical=p.i>digits && (p.i==digits+1 || p.b[digits]!=48)
 let integer_end=p.i
 if eat(mut p,46) {
  let frac=p.i; while digit(peek(p)) { p.i+=1 }
  if p.i==frac { canonical=false }
  if p.i-frac>=7 && p.b[digits]==48 {
   var first=frac; while first<frac+6 && p.b[first]==48 { first+=1 }
   if first==frac+6 { canonical=false }
  }
 }
 if eat(mut p,69) || eat(mut p,101) {
  canonical=false
  if !eat(mut p,45) { eat(mut p,43) }
  if !digit(peek(p)) { fail(mut a,"Invalid numeric literal") }
  while digit(peek(p)) { p.i+=1 }
 }
 if canonical {
  var id=0
  if p.borrow!=0 && start<2147483648 { id=value.span(mut a,3,start,p.i-start) }
  else { let token=p.b.slice_str(start,p.i-start); id=node(mut a,3,token) }
  // The unused scalar tail caches one plus a small unsigned value. Sums
  // of two such numbers are exact binary64, with no negative-zero case.
  if start==digits && integer_end==p.i && p.i-start<=15 {
   var v=0; for i in start..p.i { v=v*10+(p.b[i]-48) }; a.n[id*4+2]=v+1
  }
  return id
 }
 let raw=p.b.slice_str(start,p.i-start)
 let text=decimal_text(raw)
 node(mut a,3,text)
}
fn alpha(c:i64)->bool { c==95 || (c>=65 && c<=90) || (c>=97 && c<=122) }
pub fn word(mut p:Parser)->str {
 let start=p.i
 while alpha(peek(p)) || digit(peek(p)) { p.i+=1 }
 p.b.slice_str(start,p.i-start)
}
fn delimiter(c:i64,seq:i64)->bool {
 c<0 || c==32 || c==9 || c==10 || c==13 || c==34 || c==44 || c==58 || c==91 || c==93 || c==123 || c==125 || (seq!=0 && c==30)
}
fn literal(mut p:Parser,mut a:Store)->i64 {
 let start=p.i
 if p.borrow!=0 && start<p.b.len() {
  let c=p.b[start]
  if digit(c) || (c==45 && start+1<p.b.len() && digit(p.b[start+1])) {
   let num=number_text(mut p,mut a)
   if delimiter(peek(p),p.seq) && str.len(a.err)==0 { return num }
   p.i=start; a.err=""
  } else if start+4<=p.b.len() {
   p.i=start+4
   if c==110 && p.b[start+1]==117 && p.b[start+2]==108 && p.b[start+3]==108 && delimiter(peek(p),p.seq) { return 0 }
   if c==116 && p.b[start+1]==114 && p.b[start+2]==117 && p.b[start+3]==101 && delimiter(peek(p),p.seq) { return 2 }
   if c==102 && p.i<p.b.len() && p.b[start+1]==97 && p.b[start+2]==108 && p.b[start+3]==115 && p.b[start+4]==101 {
    p.i+=1; if delimiter(peek(p),p.seq) { return 1 }
   }; p.i=start
  }
 }
 while p.i<p.b.len() {
  let c=peek(p)
  if delimiter(c,p.seq) { break }
  p.i+=1
 }
 let raw=p.b.slice_str(start,p.i-start)
 if str.eq(raw,"null") { return 0 }; if str.eq(raw,"true") { return 2 }; if str.eq(raw,"false") { return 1 }
 let lower=str.to_lower(raw)
 if str.eq(lower,"nan") || str.eq(lower,"-nan") || str.eq(lower,"+nan") { return node(mut a,3,"null") }
 if str.eq(lower,"inf") || str.eq(lower,"infinity") || str.eq(lower,"+infinity") { return node(mut a,3,"1.7976931348623157e+308") }
 if str.eq(lower,"-inf") || str.eq(lower,"-infinity") { return node(mut a,3,"-1.7976931348623157e+308") }
 let ch=str.byte_at(raw,0)
 if digit(ch) || ch==43 || ch==45 || ch==46 {
  // Parse in the original byte buffer. The delimiter after the token
  // cannot continue a number; no owned Bytes escapes into a sub-parser.
  let end=p.i; p.i=start; eat(mut p,43)
  var k=p.i; if peek(p)==45 { k+=1 }
  if k<end && (digit(p.b[k]) || (p.b[k]==46 && k+1<end && digit(p.b[k+1]))) {
   // As for the literal keywords, a NUL ends the C string used for
   // conversion, but the lexer still consumes the entire token.
   let x=number_text(mut p,mut a)
   if p.i==start+str.len(raw) && str.len(a.err)==0 { p.i=end; return x }
  }; p.i=end
 }
 var suffix=" at EOF"; if p.i<p.b.len() { p.i+=1; suffix="" }
 if ch==116 || ch==102 || (ch==110 && !str.starts_with(raw,"na")) { fail(mut a,"Invalid literal"+suffix) } else { fail(mut a,"Invalid numeric literal"+suffix) }; 0
}
pub fn json(mut p:Parser,mut a:Store)->i64 {
 skip(mut p)
 let c=peek(p)
 if c<0 { fail(mut a,"Unfinished JSON term at EOF"); return 0 }
 if c==34 { return quoted(mut p,mut a) }
 if c==93 || c==125 || c==44 || c==58 {
  p.i+=1
  if c==93 { fail(mut a,"Unmatched ']'") } else if c==125 { fail(mut a,"Unmatched '}'") } else if c==44 { fail(mut a,"Expected value before ','") } else { fail(mut a,"Expected string key before ':'") }; return 0
 }
 if c==91 || c==123 {
  if p.depth>=10000 { p.i+=1; fail(mut a,"Exceeds depth limit for parsing"); return 0 }
  var weight=1; if c==123 { weight=2 }
  p.depth+=weight; p.i+=1; skip(mut p)
  var t=5
  if c==123 { t=6 }
  let x=node(mut a,t,"")
  if !eat(mut p,c+2) {
   while str.len(a.err)==0 {
    skip(mut p)
    if peek(p)<0 { fail(mut a,"Unfinished JSON term at EOF"); break }
    if eat(mut p,c+2) {
     if t==6 { fail(mut a,"Expected another key-value pair") } else { fail(mut a,"Expected another array element") }; break
    }
    var key=0
    if t==6 {
     if peek(p)!=34 { literal(mut p,mut a); eat(mut p,58); fail(mut a,"Object keys must be strings"); break }
     key=quoted(mut p,mut a); skip(mut p)
     if !eat(mut p,58) { if eat(mut p,125) { fail(mut a,"Objects must consist of key:value pairs") } else { fail(mut a,"Expected separator between values") }; break }
    }
    let v=json(mut p,mut a)
    if str.len(a.err)>0 { if t==6 { put(mut a,x,key,0) }; break }
    if t==6 { put(mut a,x,key,v) } else { push(mut a,x,v) }
    skip(mut p)
    if eat(mut p,c+2) { break }
    if peek(p)<0 { fail(mut a,"Unfinished JSON term at EOF"); break }
    if !eat(mut p,44) {
     if eat(mut p,125) { fail(mut a,"Objects must consist of key:value pairs") } else if eat(mut p,93) { fail(mut a,"Unmatched ']'") }
     else if eat(mut p,58) { fail(mut a,"':' not as part of an object") } else {
      if peek(p)==34 { quoted(mut p,mut a) } else { literal(mut p,mut a); if peek(p)>=0 { p.i+=1 } }
      fail(mut a,"Expected separator between values")
     }; break
    }
   }
  }
  p.depth-=weight; return x
 }
 literal(mut p,mut a)
}
pub fn skip_query(mut p:Parser) {
 skip(mut p)
 while eat(mut p,35) {
  while p.i<p.b.len() {
   let nl=p.b.find_byte(10,p.i); if nl<0 { p.i=p.b.len(); return }
   var end=nl; if end>p.i && p.b[end-1]==13 { end-=1 }
   var slashes=0; while end>p.i && p.b[end-1]==92 { end-=1; slashes+=1 }
   p.i=nl+1; if slashes%2==0 { break }
  }; skip(mut p)
 }
}
// Pratt parser. The expression arena shares scalar literal nodes with JSON.
fn prec(op:str)->i64 {
 if str.eq(op,"|") { return 1 }; if str.eq(op,",") { return 2 }
 if str.ends_with(op,"=") && !str.eq(op,"==") && !str.eq(op,"!=") && !str.eq(op,"<=") && !str.eq(op,">=") { return 3 }
 if str.eq(op,"//") { return 3 }; if str.eq(op,"or") { return 4 }; if str.eq(op,"and") { return 5 }
 if str.eq(op,"==") || str.eq(op,"!=") || str.eq(op,"<") || str.eq(op,">") || str.eq(op,"<=") || str.eq(op,">=") { return 6 }
 if str.eq(op,"+") || str.eq(op,"-") { return 7 }
 if str.eq(op,"*") || str.eq(op,"/") || str.eq(op,"%") { return 8 }
 0
}
// Blood query/diagnostics: report the lookahead token, not the whole suffix.
fn syntax_token(p:Parser,closing:bool)->str {
 let c=peek(p); let i=p.i; if c<0 { return "end of file" }
 var n= -1; if i+1<p.b.len() { n=p.b[i+1] }
 if digit(c) || (c==46 && digit(n)) { return "LITERAL" }
 if alpha(c) {
  var j=i+1; while j<p.b.len() && (alpha(p.b[j]) || digit(p.b[j])) { j+=1 }
  let s=p.b.slice_str(i,j-i)
  if str.contains(" if then elif else end try catch as def and or reduce foreach label break import include module "," "+s+" ") { return s }; return "IDENT"
 }
 if c==46 && alpha(n) { return "FIELD" }; if c==34 { return "QQSTRING_START" }
 if c==36 && alpha(n) { return "BINDING" }; if c==64 && (alpha(n) || digit(n)) { return "FORMAT" }
 if c==93 || c==125 || c==41 {
  var open=c-2; if c==41 { open=40 }; let found=p.b.find_byte(open,0)
  if closing || p.depth==0 || found<0 || found>=i { return "INVALID_CHARACTER" }
 }
 if c>=128 || c==64 || c==126 || c==92 { return "INVALID_CHARACTER" }
 if n==47 && i+2<p.b.len() && ((c==63 && p.b[i+2]==47) || (c==47 && p.b[i+2]==61)) { return p.b.slice_str(i,3) }
 if (n==61 && str.contains("=!<>|+-*/%",p.b.slice_str(i,1))) || (c==47 && n==47) { return p.b.slice_str(i,2) }
 "'"+p.b.slice_str(i,1)+"'"
}
pub fn trailing(p:Parser)->str { "unexpected "+syntax_token(p,false)+", expecting end of file" }
fn expect(mut p:Parser,mut a:Store,c:i64) {
 if str.len(a.err)>0 { return }
 skip(mut p); if !eat(mut p,c) {
  var suffix=""; if c==125 { suffix=", expecting '}'" } else if c==124 { suffix=", expecting '|'" }
  fail(mut a,"unexpected "+syntax_token(p,c==125 || c==41 || c==93)+suffix)
 }
}
fn field(mut p:Parser,mut a:Store,x:i64)->i64 {
 if peek(p)<0 { fail(mut a,"unexpected end of file, expecting FORMAT or QQSTRING_START or '['"); return x }
 let q=node(mut a,9,"index")
 push(mut a,q,x)
 var key=0
 if peek(p)==34 { key=parse_string(mut p,mut a,true) } else { key=string(mut a,word(mut p)) }
 push(mut a,q,key); q
}
pub fn keyword(mut p:Parser,w:str)->bool {
 skip(mut p); let start=p.i
 if str.eq(word(mut p),w) { return true }; p.i=start; false
}
fn variable(mut p:Parser,mut a:Store)->str {
 expect(mut p,mut a,36); "$"+word(mut p)
}
fn pattern(mut p:Parser,mut a:Store)->i64 {
 skip(mut p)
 if peek(p)==36 { return string(mut a,variable(mut p,mut a)) }
 let c=peek(p)
 if c!=91 && c!=123 { fail(mut a,"unexpected "+syntax_token(p,false)+", expecting BINDING or '[' or '{'"); return 0 }
 p.i+=1; let q=node(mut a,21,""); var index=0
 while str.len(a.err)==0 {
  skip(mut p); var key=0; var child=0
  if c==91 { key=node(mut a,3,str.from_i64(index)); index+=1; child=pattern(mut p,mut a) }
  else if peek(p)==36 { let name=variable(mut p,mut a); key=string(mut a,str.slice(name,1,str.len(name))); child=string(mut a,name) }
  else {
   if eat(mut p,40) { key=expr(mut p,mut a,1); expect(mut p,mut a,41) } else if peek(p)==34 { key=quoted(mut p,mut a) } else { key=string(mut a,word(mut p)) }
   expect(mut p,mut a,58); child=pattern(mut p,mut a)
  }
  add(mut a,q,key,child); skip(mut p); if !eat(mut p,44) { break }
 }
 expect(mut p,mut a,c+2); q
}
fn definition(mut p:Parser,mut a:Store)->i64 {
 skip(mut p); let name=word(mut p); let q=node(mut a,19,name); skip(mut p)
 if eat(mut p,40) {
  while str.len(a.err)==0 {
   skip(mut p); let i=p.i; eat(mut p,36); word(mut p)
   let param=string(mut a,p.b.slice_str(i,p.i-i)); push(mut a,q,param); skip(mut p); if !eat(mut p,59) { break }
  }; expect(mut p,mut a,41)
 }
 expect(mut p,mut a,58); let body=expr(mut p,mut a,1); push(mut a,q,body)
 expect(mut p,mut a,59); let next=expr(mut p,mut a,1); push(mut a,q,next); q
}
fn branch(mut p:Parser,mut a:Store)->i64 {
 let q=node(mut a,13,"if")
 while str.len(a.err)==0 {
  let cond=expr(mut p,mut a,1); push(mut a,q,cond)
  if !keyword(mut p,"then") { fail(mut a,"expected then"); break }
  let body=expr(mut p,mut a,1); push(mut a,q,body)
  if !keyword(mut p,"elif") { break }
 }
 if keyword(mut p,"else") { let alt=expr(mut p,mut a,1); push(mut a,q,alt) }
 if !keyword(mut p,"end") { fail(mut a,"expected end") }; q
}
fn primary(mut p:Parser,mut a:Store)->i64 {
 skip_query(mut p)
 let c=peek(p)
 if c==34 { return parse_string(mut p,mut a,true) }
 if digit(c) || (c==46 && p.i+1<p.b.len() && digit(p.b[p.i+1])) { return number_text(mut p,mut a) }
 if eat(mut p,46) {
  if eat(mut p,46) { return node(mut a,8,"..") }
  let x=node(mut a,8,".")
  if alpha(peek(p)) || peek(p)==34 { return field(mut p,mut a,x) }; return x
 }
 if eat(mut p,40) { let x=expr(mut p,mut a,1); expect(mut p,mut a,41); return x }
 if eat(mut p,91) {
  let x=node(mut a,10,""); skip(mut p)
  if !eat(mut p,93) { let child=expr(mut p,mut a,1); push(mut a,x,child); expect(mut p,mut a,93) }; return x
 }
 if eat(mut p,123) {
  let x=node(mut a,11,""); skip(mut p)
  if eat(mut p,125) { return x }
  while str.len(a.err)==0 {
   skip(mut p); var key=0; var shorthand=0
   if peek(p)==36 { let name=variable(mut p,mut a); key=string(mut a,str.slice(name,1,str.len(name))); shorthand=node(mut a,8,name) } else if eat(mut p,40) {
    let start=p.i-1; key=expr(mut p,mut a,1); expect(mut p,mut a,41)
    if kind(a,key)==3 { fail(mut a,"Cannot use number ("+a.text.get(key)+") as object key"); p.i=start; return x }
   } else if peek(p)==34 { key=parse_string(mut p,mut a,true) } else if alpha(peek(p)) { key=string(mut a,word(mut p)) } else { fail(mut a,"syntax error"); break }
   skip(mut p); var v=0
   if eat(mut p,58) {
    v=expr(mut p,mut a,3); skip(mut p)
    while eat(mut p,124) { let pipe=node(mut a,12,"|"); push(mut a,pipe,v); let rhs=expr(mut p,mut a,3); push(mut a,pipe,rhs); v=pipe; skip(mut p) }
   } else if shorthand!=0 { v=shorthand } else { v=node(mut a,9,"index"); let id=node(mut a,8,"."); push(mut a,v,id); push(mut a,v,key) }
   add(mut a,x,key,v); skip(mut p); if !eat(mut p,44) { break }
  }
  expect(mut p,mut a,125); return x
 }
 if eat(mut p,45) { let q=node(mut a,8,"negate"); let v=expr(mut p,mut a,9); push(mut a,q,v); return q }
 if c==64 && (p.i+1>=p.b.len() || (!alpha(p.b[p.i+1]) && !digit(p.b[p.i+1]))) {
  if p.i==0 { fail(mut a,trailing(p)) } else { fail(mut a,"unexpected "+syntax_token(p,false)) }; return 0
 }
 if alpha(c) || c==64 || c==36 {
  let i=p.i; p.i+=1; word(mut p)
  while p.i+1<p.b.len() && peek(p)==58 && p.b[p.i+1]==58 { p.i+=2; word(mut p) }
  let name=p.b.slice_str(i,p.i-i)
  if str.eq(name,"true") { return 2 }; if str.eq(name,"false") { return 1 }; if str.eq(name,"null") { return 0 }
  if str.eq(name,"def") { return definition(mut p,mut a) }
  if str.eq(name,"label") || str.eq(name,"break") {
   skip(mut p)
   if !eat(mut p,36) || !alpha(peek(p)) {
    var why="unexpected "+syntax_token(p,false)+", expecting BINDING"
    if str.eq(name,"break") { why="break:"+why }
    fail(mut a,why); return 0
   }
   let label=word(mut p); let tag="$"+label; let key="label:"+tag
   if str.eq(name,"break") {
    let target=value.resolve(a,key)
    if target<0 { p.i=i; fail(mut a,"$"+"*label-"+label+" is not defined"); return 0 }
    let br=node(mut a,23,tag); add(mut a,br,target,0); return br
   }
   let q=node(mut a,22,tag); expect(mut p,mut a,124)
   let outer=a.env; value.bind(mut a,key,q); let body=expr(mut p,mut a,1); a.env=outer
   push(mut a,q,body); return q
  }
  if str.eq(name,"if") { return branch(mut p,mut a) }
  if str.eq(name,"try") {
   let q=node(mut a,8,"try"); let body=expr(mut p,mut a,9); push(mut a,q,body)
   if keyword(mut p,"catch") { let rescue=expr(mut p,mut a,9); push(mut a,q,rescue) }; return q
  }
  if str.eq(name,"reduce") || str.eq(name,"foreach") {
   let gen=expr(mut p,mut a,3)
   if !keyword(mut p,"as") { fail(mut a,"expected as") }
   skip(mut p)
   if peek(p)<0 { fail(mut a,"unexpected end of file, expecting BINDING or '[' or '{'"); return 0 }
   let binding=variable(mut p,mut a); var t=15; if str.eq(name,"foreach") { t=16 }
   let q=node(mut a,t,binding); push(mut a,q,gen); expect(mut p,mut a,40)
   while str.len(a.err)==0 { let v=expr(mut p,mut a,1); push(mut a,q,v); skip(mut p); if !eat(mut p,59) { break } }
   expect(mut p,mut a,41); return q
  }
  let x=node(mut a,8,name); skip(mut p)
  if c==64 && peek(p)==34 {
   let s=parse_string(mut p,mut a,true)
   if kind(a,s)==17 {
    var j=first(a,s); var part=0
    while j!=0 {
     if part%2==1 { let pipe=node(mut a,12,"|"); push(mut a,pipe,a.e[j+1]); push(mut a,pipe,x); a.e[j+1]=pipe }
     j=a.e[j+2]; part+=1
    }
   }; return s
  }
  if eat(mut p,40) {
   while str.len(a.err)==0 { let arg=expr(mut p,mut a,1); push(mut a,x,arg); skip(mut p); if !eat(mut p,59) { break } }
   if str.len(a.err)==0 { skip(mut p); if !eat(mut p,41) { fail(mut a,"unexpected "+syntax_token(p,true)+", expecting ';' or ')'") } }
  }; return x
 }
 if p.i==0 { fail(mut a,trailing(p)) } else { fail(mut a,"unexpected "+syntax_token(p,false)) }; 0
}
pub fn expr(mut p:Parser,mut a:Store,minprec:i64)->i64 {
 if p.depth>=256 { fail(mut a,"query too deep"); return 0 }; p.depth+=1
 var x=primary(mut p,mut a)
 while str.len(a.err)==0 {
  skip_query(mut p); let i=p.i; let c=peek(p)
  if c<0 { break }
  if c==46 && i>=2 && p.b[i-1]==63 && p.b[i-2]==41 { fail(mut a,"unexpected FIELD, expecting end of file"); break }
  if eat(mut p,46) { if peek(p)!=91 { x=field(mut p,mut a,x) }; continue }
  if c==63 && p.i+2<p.b.len() && p.b[p.i+1]==47 && p.b[p.i+2]==47 { break }
  if eat(mut p,63) {
   if kind(a,x)==9 && a.n[x*4+3]==2 && i>0 && p.b[i-1]!=41 {
    let q=node(mut a,9,"optional"); var j=first(a,x); while j!=0 { let v=a.e[j+1]; push(mut a,q,v); j=a.e[j+2] }; x=q
   } else { let q=node(mut a,8,"try"); push(mut a,q,x); x=q }; continue
  }
  if eat(mut p,91) {
   skip(mut p); let q=node(mut a,9,"index"); push(mut a,q,x)
   if !eat(mut p,93) {
    var lo=0; if peek(p)!=58 { lo=expr(mut p,mut a,1) }; push(mut a,q,lo); skip(mut p)
    if eat(mut p,58) { skip(mut p); var hi=0; if peek(p)!=93 { hi=expr(mut p,mut a,1) }; push(mut a,q,hi) }
    expect(mut p,mut a,93)
   }; x=q; continue
  }
  if alpha(c) { word(mut p) } else { p.i+=1; if (c==47 && peek(p)==47) || (peek(p)==61 && (c==124 || c==47 || c==42 || c==43 || c==45 || c==37 || c==33 || c==61 || c==60 || c==62)) { p.i+=1 } }
  if c==47 && p.i==i+2 && peek(p)==61 { p.i+=1 }
  let op=p.b.slice_str(i,p.i-i)
  if str.eq(op,"as") && minprec<=2 {
   let pat=pattern(mut p,mut a); let q=node(mut a,14,""); add(mut a,q,pat,x); skip(mut p)
   while peek(p)==63 && str.len(a.err)==0 {
    if p.i+2>=p.b.len() || p.b[p.i+1]!=47 || p.b[p.i+2]!=47 { fail(mut a,"unexpected '?', expecting '|'"); break }
    p.i+=3; let next=pattern(mut p,mut a); add(mut a,q,next,x); skip(mut p)
   }
   expect(mut p,mut a,124); let body=expr(mut p,mut a,1); push(mut a,q,body); x=q; break
  }
  let level=prec(op)
  if level<minprec { p.i=i; break }
  let q=node(mut a,12,op); push(mut a,q,x)
  var next=level+1; if level==1 || (level==3 && str.eq(op,"//")) { next=level }
  let rhs=expr(mut p,mut a,next); push(mut a,q,rhs); x=q
 }
 p.depth-=1; x
}
