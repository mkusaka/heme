use std.str
pub fn usage(reason:str)->i64 {
 eprintln("hjq: "+reason+"\nUse hjq --help for help with command-line options,\nor see the jq manpage, or online docs  at https://jqlang.github.io/jq")
 2
}
pub fn indent(s:str)->i64 {
 var n=0; var i=0; var sign=1
 if str.len(s)==0 { return 8 }
 if str.byte_at(s,0)==45 { sign= -1; i=1 } else if str.byte_at(s,0)==43 { i=1 }
 if i==str.len(s) { return 8 }
 while i<str.len(s) {
  let c=str.byte_at(s,i); if c<48 || c>57 { return 8 }; n=n*10+c-48
  if n>7 || (sign<0 && n>1) { return 8 }; i+=1
 }; sign*n
}
pub fn bad_arg(s:str,arg:i64)->i64 {
 var i=0; let n=str.len(s)
 while i<n {
  let c=str.byte_at(s,i); if c<128 { i+=1; continue }
  var w=2; if c>=240 { w=4 } else if c>=224 { w=3 }
  if i+w>n || !str.is_valid_utf8(str.slice(s,i,i+w)) {
   let digits="0123456789abcdef"
   let hex=str.slice(digits,c/16,c/16+1)+str.slice(digits,c%16,c%16+1)
   return usage("argument "+str.from_i64(arg)+" is not valid UTF-8 (byte "+str.from_i64(i)+": 0x"+hex+")")
  }; i+=w
 }; 0
}
pub fn strip_bom(s:str)->str {
 if str.starts_with(s,"﻿") { return str.slice(s,3,str.len(s)) }; s
}
