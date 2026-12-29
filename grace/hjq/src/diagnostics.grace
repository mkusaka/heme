use std.str
use std.io
fn report(src:str,offset:i64,msg:str,extra:bool) {
 var line=1; var start=0; let b=Bytes.from_str(src)
 for i in 0..offset { if b[i]==10 { line+=1; start=i+1 } }
 var end=b.find_byte(10,start); if end<0 { end=b.len() }
 let text=b.slice_str(start,end-start); let loc=" at <top-level>, line "+str.from_i64(line)+":\n"
 io.eprintln("jq: error: "+msg+loc+text+str.repeat(" ",offset-start))
 if extra { io.eprintln("jq: error: Possibly unterminated 'if' statement"+loc+text+"\njq: 2 compile errors") } else { io.eprintln("jq: 1 compile error") }
}
pub fn undefined(src:str,unknown:str) {
 let name=str.split(unknown,"/").get(0); var offset=str.find(src,name); if offset<0 { offset=0 }
 report(src,offset,unknown+" is not defined",false)
}
pub fn syntax(src:str,err:str,pos:i64) {
 let b=Bytes.from_str(src); var i=pos; var reason=err; let extra=str.eq(err,"expected end")
 if str.starts_with(err,"break:") { reason=str.slice(err,6,str.len(err)) }
 if str.starts_with(err,"$"+"*label-") || str.starts_with(err,"Cannot use ") { report(src,i,err,false); return }
 if str.contains(err,"uXXXX") {
  let start=str.find(src,"\\u")
  if start>=0 {
   var j=start+2; while j<b.len() && j<start+6 && b[j]!=34 && b[j]!=92 { j+=1 }
   if j-start<6 { reason="Invalid \\uXXXX escape" }
   report(src,start,reason+" at line 1, column "+str.from_i64(j-start+2)+" (while parsing '\""+b.slice_str(start,j-start)+"\"')",false); return
  }
 }
 if i<b.len() && b[i]>=128 { reason="unexpected INVALID_CHARACTER, expecting end of file" }
 else if str.eq(err,"unexpected ';'") { i=b.find_byte(59,0); if i<0 { i=0 } }
 else if i>=b.len() {
  if !str.starts_with(reason,"unexpected ") { reason="unexpected end of file" }
  if i>0 && b[i-1]==10 { i-=1; if i>0 && b[i-1]==13 { i-=1 } }
  if i>0 { i-=1 }
  if i<b.len() && b[i]>=97 && b[i]<=122 { while i>0 && b[i-1]>=97 && b[i-1]<=122 { i-=1 }; if i>0 && b[i-1]==36 { i-=1 } }
 }
 var msg="syntax error"; if str.starts_with(reason,"unexpected ") { msg=msg+", "+reason+" (Unix shell quoting issues?)" } else { i=0 }
 if str.starts_with(err,"break:") {
  var start=i; while start>0 && (start+5>b.len() || !str.eq(b.slice_str(start,5),"break")) { start-=1 }
  var line=1; var lo=0; for j in 0..start { if b[j]==10 { line+=1; lo=j+1 } }
  var end=b.find_byte(10,start); if end<0 { end=b.len() }
  let loc=" at <top-level>, line "+str.from_i64(line)+":\n"+b.slice_str(lo,end-lo)
  io.eprintln("jq: error: "+msg+loc+str.repeat(" ",i-lo)+"\njq: error: break requires a label to break to"+loc+str.repeat(" ",start-lo)+"\njq: 2 compile errors"); return
 }
 report(src,i,msg,extra)
}
