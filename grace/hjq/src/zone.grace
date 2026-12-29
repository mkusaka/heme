use std.fs
use std.sys
use std.str
// TZif integers are signed big-endian. Read the wide transition table when present.
fn signed(b:Bytes,pos:i64,n:i64)->i64 {
 var v=0; if b[pos]>=128 { v= -1 }
 for i in 0..n { v=(v<<8)|b[pos+i] }; v
}
pub fn offset(epoch:i64,mut label:str)->i64 with fs.Read {
 let tz=sys.env("TZ"); var path="/etc/localtime"
 if str.len(tz)>0 { if str.contains(tz,"..") || str.starts_with(tz,"/") { return 0 }; path="/usr/share/zoneinfo/"+tz }
 if !fs.exists(path) || fs.is_dir(path) { return 0 }
 let b=fs.read_bytes(path); if b.len()<44 || !str.eq(b.slice_str(0,4),"TZif") { return 0 }
 var base=0; var width=4
 if b[4]>=50 {
  base=44+signed(b,20,4)+signed(b,24,4)+8*signed(b,28,4)+5*signed(b,32,4)+6*signed(b,36,4)+signed(b,40,4); width=8
  if base<44 || base+44>b.len() { return 0 }
 }
 let count=signed(b,base+32,4); let kinds=signed(b,base+36,4); let times=base+44
 let ids=times+width*count; let types=ids+count; let names=types+6*kinds
 if count<0 || kinds<=0 || names>=b.len() { return 0 }
 var current=0; var standard=0
 for i in 0..count {
  if signed(b,times+i*width,width)>epoch { break }
  let idx=b[ids+i]; if idx>=kinds { return 0 }; current=idx
  if b[types+6*idx+4]==0 { standard=idx }
 }
 let pos=names+b[types+6*standard+5]; if pos<b.len() { let end=b.find_byte(0,pos); if end>pos { label=b.slice_str(pos,end-pos) } }
 signed(b,types+current*6,4)
}
