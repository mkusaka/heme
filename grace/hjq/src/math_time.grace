use std.str
use value.{Store,node,push,number,kind,type_name,fail}
use format
use decimal
use special

fn abs(x:f64)->f64 { if x<0.0 { return 0.0-x }; x }
fn ldexp(x:f64,n:i64)->f64 {
 var y=x; var e=n
 if y==0.0 { return y }
 while e>0 { y=y*2.0; e-=1; if abs(y)>1.7976931348623157e308 { break } }
 while e<0 && y!=0.0 { y=y*0.5; e+=1 }; y
}
fn frexp(x:f64,mut e:i64)->f64 {
 var y=abs(x); e=0
 if y==0.0 || y>1.7976931348623157e308 { return x }
 while y>=1.0 { y=y*0.5; e+=1 }
 while y<0.5 { y=y*2.0; e-=1 }
 if x<0.0 { return 0.0-y }; y
}
// Blood's libm_cbrt polynomial followed by a Halley step.
fn cbrt(x:f64)->f64 {
 if x==0.0 { return x }; var e=0; let m=frexp(abs(x),mut e)
 let p0=0.784932344976639262-0.145263899385486377*m
 let p1=0.0-1.83469277483613086+p0*m
 let p2=2.44693122563534430+p1*m
 let p3=0.0-2.11499494167371287+p2*m
 let p4=1.50819193781584896+p3*m
 let u=0.354895765043919860+p4*m; let cube=u*u*u
 var f=1.0; let r=e%3
 if r==1 || r== -1 { f=1.2599210498948731648 } else if r!=0 { f=1.5874010519681994748 }
 if r<0 { f=1.0/f }; if x<0.0 { f=0.0-f }
 ldexp(u*(cube+2.0*m)/(2.0*cube+m)*f,e/3)
}
fn root(x:f64)->f64 {
 if x==0.0 { return x }; var e=0; var m=frexp(x,mut e)
 if e%2!=0 { m=m*2.0; e-=1 }
 var y=1.0; for i in 0..8 { y=(y+m/y)*0.5 }
 let residual=(m-y*y)-product_error(y,y)
 ldexp(y+residual/(2.0*y),e/2)
}
fn log2(x:f64)->f64 {
 var e=0; var m=frexp(x,mut e)
 if m<0.7071067811865476 { m=m*2.0; e-=1 }
 let t=(m-1.0)/(m+1.0); var y=0.0; var k=35
 while k>0 { y=1.0/(k as f64)+y*t*t; k-=2 }
 (e as f64)+(2.0*t*y)/0.6931471805599453
}
fn exp2(x:f64)->f64 {
 if x< -1075.0 { return 0.0 }; if x>1024.0 { return 1.7976931348623157e308 }
 let n=x as i64; let t=(x-(n as f64))*0.6931471805599453; var k=22; var y=1.0
 while k>0 { y=1.0+t*y/(k as f64); k-=1 }; ldexp(y,n)
}
fn power(x:f64,y:f64)->f64 {
 if y==0.5 { return root(x) }
 // Repeated squaring compounds rounding for large integer powers too.
 if x>0.0 && abs(y)>2.0 && abs(y)<1.0e290 { return special.positive_power(x,y) }
 if abs(y)<2147483647.0 && ((y as i64) as f64)==y {
  var n=abs(y) as i64; var b=x; var v=1.0
  while n>0 { if n%2==1 { v=v*b }; b=b*b; n=n/2 }
  if y<0.0 && v!=0.0 { return 1.0/v }; return v
 }
 if x==0.0 { if y<0.0 { return 1.7976931348623157e308 }; return 0.0 }
 if x>0.0 && abs(y)<1.0e290 { return special.positive_power(x,y) }
 exp2(log2(abs(x))*y)
}
fn atan(x:f64)->f64 {
 if abs(x)>1.0e290 { if x<0.0 { return -1.5707963267948966 }; return 1.5707963267948966 }
 special.atan(x)
}
fn real(mut a:Store,x:f64)->i64 {
 var b=StringBuilder.new(); decimal.append_real(x,mut b); let s=b.finish()
 if str.ends_with(s,".0") { let integer=str.slice(s,0,str.len(s)-2); return node(mut a,3,integer) }; node(mut a,3,s)
}
fn product_error(x:f64,y:f64)->f64 {
 let a=x*134217729.0; let b=y*134217729.0; let h=a-(a-x); let k=b-(b-y)
 (((h*k-x*y)+(x-h)*k)+h*(y-k))+(x-h)*(y-k)
}
fn even(x:f64)->f64 {
 if abs(x)>=4503599627370496.0 { return x }
 let i=x as i64; let n=i as f64; let f=abs(x-n)
 if f>0.5 || (f==0.5 && i%2!=0) { if x<0.0 { return n-1.0 }; return n+1.0 }; n
}
fn trig(x:f64,cosine:bool)->f64 {
 let n=even(x/1.5707963267948966); let z=((x-n*1.5707963267948966)-product_error(n,1.5707963267948966))-n*6.123233995736766e-17
 var quadrant=(n as i64)%4; if cosine { quadrant+=1 }; quadrant=(quadrant+4)%4
 var k=22; if quadrant%2==0 { k=23 }; var y=1.0
 while k>1 { y=1.0-z*z*y/((k*(k-1)) as f64); k-=2 }
 if quadrant%2==0 { y=y*z }; if quadrant>=2 { y=0.0-y }; y
}
fn exponential(x:f64)->f64 {
 if abs(x)>710.0 { return exp2(x/0.6931471805599453) }
 let n=even(x/0.6931471805599453); let z=((x-n*0.6931471805599453)-product_error(n,0.6931471805599453))-n*2.3190468138462996e-17
 var k=20; var y=1.0; while k>0 { y=1.0+z*y/(k as f64); k-=1 }; ldexp(y,n as i64)
}
fn logarithm(x:f64)->f64 { special.log(x) }
// Split ln 2 into a high part with trailing zero bits and the low residual.
fn natural_log(x:f64)->f64 {
 var e=0; var m=frexp(x,mut e)
 if m<0.7071067811865476 { m=m*2.0; e-=1 }
 let n=e as f64; n*0.6931471803691238+(special.log(m)+n*1.9082149292705877e-10)
}
// Blood std/math/trig.blood: compensated four-part Cody-Waite reduction
// and the sin_kernel64 / cos_kernel64 minimax polynomials, in evaluation order.
fn circular(x:f64,cosine:bool)->f64 {
 if abs(x)>=67108864.0 { return special.circular(x,false,false,cosine) }
 var turns=0
 if abs(x)>=0.7853981633974482 {
  turns=(abs(x)*0.6366197723675814+0.5) as i64; if x<0.0 { turns=0-turns }
 }
 let n=turns as f64; let hi=x-n*1.570796325802803; let lo=(0.0-n)*9.920935739593517e-10
 let h=hi+lo; let v=h-hi; let e=(hi-(h-v))+(lo-v)
 if turns!=0 && abs(h)<3.0517578125e-5 { return special.circular(x,false,false,cosine) }
 let corr=(e-n*5.721188709663575e-18)-n*1.6446256936324258e-26
 let r=h+corr; let y=corr-(r-h); let z=r*r; let w=z*z
 var phase=(turns%4+4)%4; if cosine { phase=(phase+1)%4 }
 var result=0.0
 if phase%2==0 {
  let p= -2.5050747762850355e-8+z*1.5896230157221844e-10
  let q=(0.0-0.1666666666666663+z*0.008333333333322118)+w*((0.0-0.0001984126982958954+z*2.7557313621385676e-6)+w*p)
  result=r+((r*z)*q+(y-(0.5*z)*y))
 } else {
  let p=2.087570084197473e-9-z*1.1358536521387682e-11
  let s=(0.041666666666666595-z*0.0013888888888873056)+w*((2.4801587288851704e-5-z*2.755731417929674e-7)+w*p)
  let hz=0.5*z; let a=1.0-hz; let tail=(1.0-a)-hz
  result=a+((tail+w*s)-y*r)
 }
 if phase>=2 { return 0.0-result }; result
}
fn cylinder(n:i64,x:f64,second:bool)->f64 {
 if x<0.0 && n%2!=0 { return 0.0-cylinder(n,0.0-x,second) }
 let h=abs(x)
 if h>24.0 && n<=1 {
  let s=circular(h,false); let c=circular(h,true)
  var cosine=c+s; var sine=s-c
  // Reconstruct the smaller sum from cos(2x) to avoid cancellation.
  if h<8.988465674311579e307 {
   let twice=circular(h+h,true)
   if s*c<0.0 { cosine=(0.0-twice)/sine } else { sine=(0.0-twice)/cosine }
  }
  if n==1 { let old=cosine; cosine=sine; sine=0.0-old }
  let u=4.0*(n as f64)*(n as f64); var p=1.0; var q=0.0; var t=1.0
  for i in 1..17 {
   let odd=(2*i-1) as f64; t=t*(u-odd*odd)/((i as f64)*8.0*h)
   if i%2==0 { t=0.0-t; p=p+t } else { q=q+t }
  }
  if second { return 0.5641895835477563*(p*sine+q*cosine)/root(h) }; return 0.5641895835477563*(p*cosine-q*sine)/root(h)
 }
 if n==0 { return special.bessel(h,false,second) }
 if n==1 { return special.bessel(h,true,second) }
 var b=cylinder(1,h,second); var prev=cylinder(0,h,second)
 if !second && (n as f64)>h {
  var term=1.0; for i in 1..n+1 { term=term*h/(2.0*(i as f64)) }; var sum=term
  for k in 1..120 { term=term*(0.0-h*h*0.25)/((k*(k+n)) as f64); sum=sum+term }; return sum
 }
 for i in 1..n { let next=(2.0*(i as f64)/h)*b-prev; prev=b; b=next }; b
}
fn listed(op:str,list:str)->bool { let name=" "+op+" "; str.contains(list,name) }
fn basic(op:str)->bool { listed(op," abs fabs trunc floor ceil round sqrt cbrt log log2 log10 exp exp2 sin cos tan asin acos atan ") }
pub fn unary(op:str)->bool { basic(op) || listed(op," erf erfc j0 j1 y0 y1 lgamma_r tgamma exp10 significand frexp logb gamma lgamma modf rint nearbyint log1p expm1 sinh cosh tanh asinh acosh atanh ") }
pub fn binary(op:str)->bool { listed(op," jn yn pow hypot atan2 fmax fmin fmod ldexp scalbln scalb nexttoward nextafter fdim drem remainder copysign ") }
fn bad(mut a:Store,x:i64,op:str)->i64 {
 var s=type_name(a,x)+" ("+format.dump(a,x)+")"; if basic(op) { s=format.desc(a,x) }
 fail(mut a,s+" number required"); 0
}
pub fn fused(mut a:Store,left:i64,right:i64,third:i64)->i64 {
 if kind(a,left)!=3 { return bad(mut a,left,"fma") }; if kind(a,right)!=3 { return bad(mut a,right,"fma") }; if kind(a,third)!=3 { return bad(mut a,third,"fma") }
 let x=str.parse_f64_or(a.text.get(left),0.0); let y=str.parse_f64_or(a.text.get(right),0.0); let z=str.parse_f64_or(a.text.get(third),0.0)
 let p=x*y; let s=p+z; let q=s-p; let err=((p-(s-q))+(z-q))+product_error(x,y); real(mut a,s+err)
}
pub fn apply(mut a:Store,op:str,left:i64,right:i64)->i64 {
 if kind(a,left)!=3 { return bad(mut a,left,op) }; if right>=0 && kind(a,right)!=3 { return bad(mut a,right,op) }
 let x=str.parse_f64_or(a.text.get(left),0.0); var y=0.0; if right>=0 { y=str.parse_f64_or(a.text.get(right),0.0) }
 if str.eq(op,"abs") {
  let s=a.text.get(left); if x<0.0 { return node(mut a,3,str.slice(s,1,str.len(s))) }; return left
 }
 if x==0.0 && str.starts_with(a.text.get(left),"-") {
  if listed(op," floor ceil round trunc rint nearbyint sqrt cbrt sin tan asin atan sinh tanh asinh atanh erf expm1 log1p ") { return node(mut a,3,"-0") }
  if str.eq(op,"tgamma") { return node(mut a,3,"-1.7976931348623157e+308") }
 }
 if str.eq(op,"erf") || str.eq(op,"erfc") {
  let comp=str.eq(op,"erfc")
  if abs(x)>1.5 {
   let z=abs(x); var frac=0.0; var k=90
   while k>0 { frac=(k as f64)*0.5/(z+frac); k-=1 }
   let tail=exponential(0.0-z*z)*0.5641895835477563/(z+frac)
   if comp { if x<0.0 { return real(mut a,2.0-tail) }; return real(mut a,tail) }
   if x<0.0 { return real(mut a,tail-1.0) }; return real(mut a,1.0-tail)
  }
  return real(mut a,special.error_function(x,comp))
 }
 if str.contains(" j0 j1 jn y0 y1 yn "," "+op+" ") {
  var n=0; var v=x; let second=str.starts_with(op,"y")
  if right>=0 { if abs(x)>2147483647.0 { return node(mut a,3,"null") }; n=x as i64; v=y } else if str.ends_with(op,"1") { n=1 }
  if second && v<0.0 { return node(mut a,3,"null") }
  var sign=1.0; if n<0 { n=0-n; if n%2!=0 { sign= -1.0 } }
  if second && v==0.0 { return real(mut a,sign*(0.0-1.7976931348623157e308)) }
  if n>65536 { fail(mut a,"Bessel order out of range"); return 0 }; return real(mut a,sign*cylinder(n,v,second))
 }
 if str.eq(op,"tgamma") && x!=0.0 && abs(x)<=0.125 { return real(mut a,special.gamma_small(x)) }
 if str.eq(op,"lgamma_r") || str.eq(op,"tgamma") || ((str.eq(op,"gamma") || str.eq(op,"lgamma")) && x<0.0 && even(x)!=x) {
  var sign=1; var shift=0.0; var v=x
  if x<0.0 && x!=even(x) {
   if x< -64.0 { let sine=trig((x-2.0*even(x*0.5))*3.141592653589793,false); if sine<0.0 { sign= -1 }; shift=logarithm(3.141592653589793/abs(sine)); v=1.0-x }
   else { while v<0.0 { shift=shift-logarithm(abs(v)); sign=0-sign; v=v+1.0 } }
  }
  var l=0.0
  if v<=0.0 { l=1.7976931348623157e308 } else if v==0.5 { l=0.5723649429247001+shift } else {
   let arg=real(mut a,v); let result=apply(mut a,"lgamma",arg,-1); l=str.parse_f64_or(a.text.get(result),0.0)
   if x< -64.0 { l=special.log_gamma(v,shift,true) } else { l=l+shift }
  }
  if str.eq(op,"lgamma_r") { let pair=node(mut a,5,""); let m=real(mut a,l); let s=number(mut a,sign); push(mut a,pair,m); push(mut a,pair,s); return pair }
  if !str.eq(op,"tgamma") { return real(mut a,l) }
  if x<0.0 && x==even(x) { return node(mut a,3,"null") }
  if x>0.0 && x<=23.0 && x==even(x) { var f=1.0; for i in 2..(x as i64) { f=f*(i as f64) }; return real(mut a,f) }
  let magnitude=exponential(l)
  if magnitude==0.0 && sign<0 { return node(mut a,3,"-0") }
  return real(mut a,(sign as f64)*magnitude)
 }
 if str.eq(op,"sin") {
  return real(mut a,circular(x,false))
 }
 if str.eq(op,"cos") { return real(mut a,circular(x,true)) }
 if str.eq(op,"tan") { return real(mut a,special.circular(x,false,true,false)) }
 if abs(x)<700.0 && listed(op," sinh cosh tanh ") { return real(mut a,special.circular(x,true,str.eq(op,"tanh"),str.eq(op,"cosh"))) }
 if str.eq(op,"asin") || str.eq(op,"acos") {
  if abs(x)>1.0 { return node(mut a,3,"null") }
  return real(mut a,special.arc(x,str.eq(op,"acos"),root(0.5*(1.0-abs(x)))) )
 }
 if str.eq(op,"log1p") { if x< -1.0 { return node(mut a,3,"null") }; if x== -1.0 { return node(mut a,3,"-1.7976931348623157e+308") }; return real(mut a,special.log1p(x)) }
 if str.eq(op,"expm1") { if abs(x)<700.0 { return real(mut a,special.expm1(x)) }; return real(mut a,exponential(x)-1.0) }
 if abs(x)>710.4758600739439 && (str.eq(op,"sinh") || str.eq(op,"cosh")) {
  if x<0.0 && str.eq(op,"sinh") { return node(mut a,3,"-1.7976931348623157e+308") }; return node(mut a,3,"1.7976931348623157e+308")
 }
 if str.eq(op,"sinh") {
  let r=exponential(abs(x))-1.0; var z=0.5*(r+r/(r+1.0)); if x<0.0 { z=0.0-z }; return real(mut a,z)
 }
 if str.eq(op,"cosh") { return real(mut a,0.5*(exponential(x)+exponential(0.0-x))) }
 if str.eq(op,"tanh") { let r=exponential(0.0-2.0*abs(x)); var z=1.0-2.0*r/(1.0+r); if x<0.0 { z=0.0-z }; return real(mut a,z) }
 if str.eq(op,"asinh") {
  var z=0.0; if abs(x)>1e150 { z=logarithm(abs(x))+0.6931471805599453 } else if abs(x)>2.0 { z=natural_log(abs(x)+root(1.0+x*x)) } else { z=special.log1p(abs(x)+x*x/(1.0+root(1.0+x*x))) }
  if x<0.0 { z=0.0-z }; return real(mut a,z)
 }
 if str.eq(op,"acosh") { if x<1.0 { return node(mut a,3,"null") }; return real(mut a,logarithm(x+root(x*x-1.0))) }
 if str.eq(op,"atanh") { if abs(x)>1.0 { return node(mut a,3,"null") }; if abs(x)==1.0 { return real(mut a,x*1.7976931348623157e308) }; let u=abs(x); var z=0.5*special.log1p(2.0*u+2.0*u*u/(1.0-u)); if x<0.0 { z=0.0-z }; return real(mut a,z) }
 if str.eq(op,"modf") {
  var whole=x; if abs(x)<4503599627370496.0 { whole=(x as i64) as f64 }
  let pair=node(mut a,5,""); var fraction=real(mut a,x-whole); var integral=real(mut a,whole)
  if x<0.0 && x==whole { fraction=node(mut a,3,"-0") }; if x<0.0 && whole==0.0 { integral=node(mut a,3,"-0") }
  push(mut a,pair,fraction); push(mut a,pair,integral); return pair
 }
 if str.eq(op,"rint") || str.eq(op,"nearbyint") { if x<0.0 && x>= -0.5 { return node(mut a,3,"-0") }; return real(mut a,even(x)) }
 if str.eq(op,"fdim") { if x>y { return real(mut a,x-y) }; return number(mut a,0) }
 if str.eq(op,"copysign") { if str.starts_with(a.text.get(right),"-") { return real(mut a,0.0-abs(x)) }; return real(mut a,abs(x)) }
 if str.eq(op,"nextafter") || str.eq(op,"nexttoward") {
  if x==y { return real(mut a,y) }
  var e=0; let m=frexp(abs(x),mut e); var step=e-53
  if m==0.5 && ((x>0.0 && y<x) || (x<0.0 && y>x)) { step-=1 }
  if x==0.0 || step< -1074 { step= -1074 }; let delta=ldexp(1.0,step)
  if y>x { return real(mut a,x+delta) }; return real(mut a,x-delta)
 }
 if str.eq(op,"remainder") || str.eq(op,"drem") { if y==0.0 { return node(mut a,3,"null") }; let rem=x-even(x/y)*y; if rem==0.0 && x<0.0 { return node(mut a,3,"-0") }; return real(mut a,rem) }
 if str.eq(op,"fabs") { return real(mut a,abs(x)) }
 if str.eq(op,"sqrt") { if x<0.0 { return node(mut a,3,"null") }; return real(mut a,root(x)) }
 if str.eq(op,"cbrt") { return real(mut a,cbrt(x)) }
 if str.eq(op,"pow") {
  if x<0.0 && even(y)!=y { return node(mut a,3,"null") }; let z=power(x,y)
  if z==0.0 && x<0.0 && abs(y)<9007199254740992.0 && (y as i64)%2!=0 { return node(mut a,3,"-0") }; return real(mut a,z)
 }
 if str.eq(op,"hypot") {
  var e=0; var large=abs(x); var small=abs(y)
  if small>large { large=abs(y); small=abs(x) }; if small==0.0 { return real(mut a,large) }
  let u=frexp(large,mut e); let v=ldexp(small,0-e); let sum=u*u+v*v
  let low=((u*u-sum)+v*v)+product_error(u,u)+product_error(v,v)
  let h=root(sum); let err=(sum-h*h)-product_error(h,h)+low
  return real(mut a,ldexp(h+err/(2.0*h),e))
 }
 if str.eq(op,"fmax") { if x>y { return real(mut a,x) }; return real(mut a,y) }; if str.eq(op,"fmin") { if x<y { return real(mut a,x) }; return real(mut a,y) }
 if str.eq(op,"fmod") {
  if y==0.0 { return node(mut a,3,"null") }; var r=abs(x); var m=abs(y)
  while m<=r*0.5 && m<1.7976931348623157e308 { m=m*2.0 }
  while m>=abs(y) { if r>=m { r=r-m }; m=m*0.5 }
  if x<0.0 { if r==0.0 { return node(mut a,3,"-0") }; r=0.0-r }; return real(mut a,r)
 }
 if str.eq(op,"atan") { return real(mut a,atan(x)) }
 if str.eq(op,"atan2") {
  if x==0.0 && y==0.0 { return number(mut a,0) }
  var z=1.5707963267948966; if x<0.0 { z=0.0-z }; if y!=0.0 { z=atan(x/y) }
  if y<0.0 { if x<0.0 { z=z-3.141592653589793 } else { z=z+3.141592653589793 } }; return real(mut a,z)
 }
 if str.eq(op,"ldexp") || str.eq(op,"scalbln") || str.eq(op,"scalb") {
  if str.eq(op,"scalb") && y!=even(y) { return node(mut a,3,"null") }
  if !str.eq(op,"scalb") && abs(y)>=9223372036854775808.0 { return number(mut a,0) }
  return real(mut a,ldexp(x,y as i64))
 }
 if str.eq(op,"exp2") { return real(mut a,exp2(x)) }; if str.eq(op,"exp") { return real(mut a,special.exponential(x)) }
 if str.eq(op,"exp10") { return real(mut a,power(10.0,x)) }
 if str.eq(op,"gamma") || str.eq(op,"lgamma") {
  if x==1.0 || x==2.0 { return number(mut a,0) }
  if x<=0.0 && even(x)==x { return node(mut a,3,"1.7976931348623157e+308") }
  return real(mut a,special.log_gamma(x,0.0,false))
 }
 if str.eq(op,"log") || str.eq(op,"log2") || str.eq(op,"log10") {
  if x==0.0 { return node(mut a,3,"-1.7976931348623157e+308") }
  if x<0.0 { return node(mut a,3,"null") }
  if str.eq(op,"log") { return real(mut a,natural_log(x)) }; return real(mut a,special.log_base(x,str.eq(op,"log10")))
 }
 if str.eq(op,"frexp") || str.eq(op,"logb") || str.eq(op,"significand") {
  var e=0; let m=frexp(x,mut e)
  if str.eq(op,"logb") { if x==0.0 { return node(mut a,3,"-1.7976931348623157e+308") }; return number(mut a,e-1) }; if str.eq(op,"significand") { return real(mut a,2.0*m) }
  let result=node(mut a,5,""); let mant=real(mut a,m); let exponent=number(mut a,e); push(mut a,result,mant); push(mut a,result,exponent); return result
 }
 if abs(x)>=9007199254740992.0 { return real(mut a,x) }
 var i=x as i64
 if str.eq(op,"floor") && (i as f64)>x { i-=1 }; if str.eq(op,"ceil") && (i as f64)<x { i+=1 }
 if str.eq(op,"round") && abs(x-(i as f64))>=0.5 { if x<0.0 { i-=1 } else { i+=1 } }
 if i==0 && x<0.0 { return node(mut a,3,"-0") }; number(mut a,i)
}
