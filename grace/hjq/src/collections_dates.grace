use std.str
use std.time
use value.{Store,kind,node,push,string,at,number,fail,type_name,digit}
use decimal
fn floor_div(x:i64,d:i64)->i64 { if x%d<0 { return x/d-1 }; x/d }
// Shift January and February to the end of the previous year, putting the
// intercalary day at the end of each four-year interval.
fn days_from_civil(year:i64,month:i64,day:i64)->i64 {
 let carry=floor_div(month-3,12); let m=month-3-carry*12; let y=year+carry
 let era=floor_div(y,400); let yr=y-400*era
 era*146097+yr*365+yr/4-yr/100+(153*m+2)/5+day-719469
}
fn civil_from_days(days:i64,mut f:Vec[i64]) {
 let z=days+719468; let era=floor_div(z,146097); let day=z-era*146097
 let y=(day-day/1460+day/36524-day/146096)/365
 let doy=day-(365*y+y/4-y/100); let m=(5*doy+2)/153
 f[2]=doy-(153*m+2)/5+1; f[1]=(m+2)%12; f[0]=y+400*era
 if m>=10 { f[0]+=1 }; f[6]=((days+4)%7+7)%7; f[7]=days-days_from_civil(f[0],1,1)
}
fn mktime(f:Vec[i64])->i64 { days_from_civil(f[0],f[1]+1,f[2])*86400+f[3]*3600+f[4]*60+f[5] }
fn gmtime(mut f:Vec[i64],n:i64) {
 let days=floor_div(n,86400); let sec=n-days*86400
 civil_from_days(days,mut f); f[3]=sec/3600; f[4]=sec/60%60; f[5]=sec%60
}
fn pad(n:i64,w:i64,c:str)->str { let s=str.from_i64(n); if str.len(s)>=w { return s }; str.repeat(c,w-str.len(s))+s }
fn fmt(f:Vec[i64],s:str,zone:str)->str {
 let days=str.split("Sunday Monday Tuesday Wednesday Thursday Friday Saturday"," ")
 let months=str.split("January February March April May June July August September October November December"," ")
 var b=Bytes.new(); var i=0
 while i<str.len(s) {
  var c=str.byte_at(s,i); i+=1
  if c!=37 || i==str.len(s) { b.push(c); continue }
  c=str.byte_at(s,i); i+=1
  if c==70 { b.push_str(fmt(f,"%Y-%m-%d",zone)) } else if c==84 { b.push_str(fmt(f,"%H:%M:%S",zone)) }
  else if c==99 { b.push_str(fmt(f,"%a %b %e %T %Y",zone)) }
  else if c==89 { b.push_str(pad(f[0],4,"0")) } else if c==109 { b.push_str(pad(f[1]+1,2,"0")) }
  else if c==100 { b.push_str(pad(f[2],2,"0")) } else if c==101 { b.push_str(pad(f[2],2," ")) }
  else if c==72 { b.push_str(pad(f[3],2,"0")) } else if c==77 { b.push_str(pad(f[4],2,"0")) }
  else if c==83 { b.push_str(pad(f[5],2,"0")) } else if c==106 { b.push_str(pad(f[7]+1,3,"0")) }
  else if c==65 || c==97 { let d=days.get(f[6]); if c==97 { b.push_str(str.slice(d,0,3)) } else { b.push_str(d) } }
  else if c==66 || c==98 { let m=months.get(f[1]); if c==98 { b.push_str(str.slice(m,0,3)) } else { b.push_str(m) } }
  else if c==112 { if f[3]<12 { b.push_str("AM") } else { b.push_str("PM") } }
  else if c==73 { b.push_str(pad((f[3]+11)%12+1,2,"0")) }
  else if c==85 { b.push_str(pad((f[7]+7-f[6])/7,2,"0")) }
  else if c==115 { b.push_str(str.from_i64(mktime(f))) } else if c==90 { b.push_str(zone) } else if c==122 { b.push_str("+0000") }
  else { b.push(c) }
 }; b.to_str()
}
fn parse(mut f:Vec[i64],s:str,pat:str,strict:bool)->bool {
 var i=0; var j=0; f[0]=1900; f[6]=8; f[7]=367
 while i<str.len(pat) {
  let c=str.byte_at(pat,i); i+=1
  if c!=37 { if j>=str.len(s) || str.byte_at(s,j)!=c { return false }; j+=1; continue }
  if i>=str.len(pat) { return false }; let token=str.byte_at(pat,i); i+=1
  let k=match token { 89=>0,109=>1,100=>2,72=>3,77=>4,83=>5,_=>6 }
  if k==6 { return false }; var n=2; if k==0 { n=4 }
  if !strict { var used=0; while used<n && j+used<str.len(s) && digit(str.byte_at(s,j+used)) { used+=1 }; n=used }
  if n==0 || j+n>str.len(s) { return false }
  var v=0; for h in j..j+n { let d=str.byte_at(s,h); if !digit(d) { return false }; v=v*10+d-48 }; j+=n
  if k==1 { if v==0 || v>12 { return false }; v-=1 }; f[k]=v
 }
 if f[2]>31 || f[3]>23 || f[4]>59 || f[5]>60 { return false }
 let days=days_from_civil(f[0],f[1]+1,f[2])
 if f[2]!=0 { civil_from_days(days,mut f) } else if str.contains(pat,"%Y") { f[6]=((days+4)%7+7)%7; f[7]=days-days_from_civil(f[0],1,1) }; j==str.len(s)
}
use std.fs
use zone
pub fn apply(mut a:Store,x:i64,op:str,pattern:str)->i64 with fs.Read {
 var label="UTC"; let local=str.eq(op,"localtime") || str.eq(op,"strflocaltime")
 if str.eq(op,"now") { return number(mut a,time.unix_sec()) }
 let t=kind(a,x); var f:Vec[i64]=Vec.zeroed(8); var frac=0.0
 let iso="%Y-%m-%dT%H:%M:%SZ"
 var noun="a "+type_name(a,x); if t==0 { noun="null" } else if t>=5 { noun="an "+type_name(a,x) }
 if str.starts_with(op,"fromdate") && t!=4 { fail(mut a,noun+" is not a date string"); return 0 }
 if str.starts_with(op,"todate") && t!=3 { fail(mut a,noun+" is not a number of seconds"); return 0 }
 if (str.eq(op,"gmtime") || str.eq(op,"localtime")) && t!=3 { fail(mut a,op+"() requires numeric inputs"); return 0 }
 if str.eq(op,"mktime") && t!=5 { fail(mut a,"mktime requires array inputs"); return 0 }
 if str.eq(op,"mktime") || ((str.eq(op,"strftime") || str.eq(op,"strflocaltime")) && t!=3) {
  var name=op; if !str.eq(op,"mktime") { name=op+"/1" }
  for i in 0..8 { if t!=5 || kind(a,at(a,x,i))!=3 { fail(mut a,name+" requires parsed datetime inputs"); return 0 } }
 }
 if str.starts_with(op,"fromdate") || str.eq(op,"strptime") {
  var pat=pattern; if str.starts_with(op,"fromdate") { pat=iso }
  if t!=4 { fail(mut a,"strptime/1 requires string inputs and arguments"); return 0 }
  let s=a.text.get(x); var what=""
  if str.eq(op,"strptime") { what=" format" }
  if !parse(mut f,s,pat,str.starts_with(op,"fromdate")) { fail(mut a,"date \""+s+"\" does not match"+what+" \""+pat+"\""); return 0 }
  if str.starts_with(op,"fromdate") { return number(mut a,mktime(f)) }
 } else {
  if t==5 {
   for i in 0..8 { let v=str.parse_f64_or(a.text.get(at(a,x,i)),0.0); if v>100000000.0 || v< -100000000.0 { fail(mut a,"time out of range"); return 0 }; f[i]=v as i64 }
   let n=mktime(f); if str.eq(op,"mktime") { return number(mut a,n) }; if local { zone.offset(n,mut label) }; gmtime(mut f,n)
  } else {
   if t!=3 { fail(mut a,op+"() requires numeric inputs"); return 0 }
   let v=str.parse_f64_or(a.text.get(x),0.0)
   if str.starts_with(op,"todate") && (v< -62135596800.0 || v>253402300799.0) { fail(mut a,"the date's seconds are out of range"); return 0 }
   if v< -72057594037927936.0 || v>72057594037927936.0 { fail(mut a,"error converting number of seconds since epoch to datetime"); return 0 }
   var n=v as i64; frac=v-(n as f64); if frac<0.0 && !str.starts_with(op,"todate") { frac=frac+1.0 }; if local { n+=zone.offset(n,mut label) }; gmtime(mut f,n)
   if f[0]-1900< -2147483648 || f[0]-1900>2147483647 { fail(mut a,"error converting number of seconds since epoch to datetime"); return 0 }
  }
  if str.starts_with(op,"todate") { return string(mut a,fmt(f,iso,"UTC")) }
  if str.eq(op,"strftime") || str.eq(op,"strflocaltime") { return string(mut a,fmt(f,pattern,label)) }
 }
 let arr=node(mut a,5,"")
 for i in 0..8 { var item=number(mut a,f[i]); if i==5 && frac!=0.0 { item=node(mut a,3,decimal.from_real((f[i] as f64)+frac)) }; push(mut a,arr,item) }; arr
}
