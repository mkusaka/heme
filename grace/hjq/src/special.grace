use std.str
// Double-double arithmetic for cancellation in Blood's Bessel series. Each
// register is a pair (high part, residual); outputs may alias either input.
fn residual(x:f64,y:f64)->f64 {
 let a=x*134217729.0; let b=y*134217729.0; let h=a-(a-x); let k=b-(b-y)
 (((h*k-x*y)+(x-h)*k)+h*(y-k))+(x-h)*(y-k)
}
fn set(mut r:Vec[f64],d:i64,x:f64,e:f64) {
 let s=x+e; r[d]=s; r[d+1]=(x-s)+e
}
fn add(mut r:Vec[f64],d:i64,i:i64,j:i64) {
 let x=r[i]; let y=r[j]; let s=x+y; let t=s-x
 set(mut r,d,s,((x-(s-t))+(y-t))+(r[i+1]+r[j+1]))
}
fn mul(mut r:Vec[f64],d:i64,i:i64,j:i64) {
 let x=r[i]; let y=r[j]; set(mut r,d,x*y,residual(x,y)+(x*r[j+1]+y*r[i+1]))
}
fn div(mut r:Vec[f64],d:i64,i:i64,y:f64) {
 let x=r[i]; let q=x/y; set(mut r,d,q,((x-q*y)-residual(q,y)+r[i+1])/y)
}
// log by the odd-power series for 2*atanh((m-1)/(m+1)).
fn ln(mut r:Vec[f64],d:i64,x:f64) {
 var m=x; var n=0.0
 while m>1.4142135623730951 && n<1024.0 { m=m*0.5; n=n+1.0 }
 while m<0.7071067811865476 && n> -1075.0 { m=m*2.0; n=n-1.0 }
 set(mut r,24,m-1.0,0.0); div(mut r,24,24,m+1.0)
 let c=((m+1.0)-1.0)-m; set(mut r,24,r[24],r[25]+c*r[24]/(m+1.0))
 mul(mut r,26,24,24); set(mut r,28,0.0,0.0); set(mut r,30,2.0,0.0)
 var k=45; while k>0 { mul(mut r,28,28,26); div(mut r,32,30,k as f64); add(mut r,28,28,32); k-=2 }
 mul(mut r,28,28,24); set(mut r,32,0.6931471805599453,2.3190468138462996e-17); set(mut r,30,n,0.0); mul(mut r,30,30,32); add(mut r,d,30,28)
}
// Avoid cancellation in exp(x)-1 near zero; double using u*(u+2).
pub fn expm1(x:f64)->f64 {
 var z=x; var n=0
 while z>0.25 || z< -0.25 { z=z*0.5; n+=1 }
 var r:Vec[f64]=Vec.zeroed(8); set(mut r,0,z,0.0); set(mut r,2,z,0.0); set(mut r,4,z,0.0)
 for k in 2..24 { mul(mut r,2,2,0); div(mut r,2,2,k as f64); add(mut r,4,4,2) }
 set(mut r,6,2.0,0.0)
 for i in 0..n { add(mut r,2,4,6); mul(mut r,4,4,2) }; r[4]
}
// Separate the pole of Gamma(x) from its regular correction. The Taylor
// coefficients of log Gamma(1+x) are (-1)^n zeta(n)/n for n>=2.
pub fn gamma_small(x:f64)->f64 {
 var y=0.0; var n=22
 while n>=2 {
  let z=match n { 2=>1.6449340668482264,3=>1.2020569031595943,4=>1.0823232337111382,5=>1.03692775514337,6=>1.0173430619844492,7=>1.0083492773819228,8=>1.0040773561979444,9=>1.0020083928260822,10=>1.000994575127818,11=>1.0004941886041194,12=>1.000246086553308,13=>1.0001227133475785,14=>1.0000612481350587,_=>1.0+1.0/((1<<n) as f64) }
  y=z/(n as f64)-x*y; n-=1
 }
 1.0/x+expm1(x*(x*y-0.5772156649015329))/x
}
// exp(y*log(x)) with a compensated exponent. Reduce modulo ln(2) before
// rounding the product, not after multiplying a rounded base-2 logarithm.
pub fn positive_power(x:f64,y:f64)->f64 {
 var r:Vec[f64]=Vec.zeroed(34); ln(mut r,0,x); set(mut r,2,y,0.0); mul(mut r,0,0,2)
 exp_pair(mut r)
}
pub fn exponential(x:f64)->f64 {
 var r:Vec[f64]=Vec.zeroed(6); set(mut r,0,x,0.0); exp_pair(mut r)
}
fn exp_pair(mut r:Vec[f64])->f64 {
 if r[0]>710.0 { return 1.7976931348623157e308 }; if r[0]< -746.0 { return 0.0 }
 let e=(r[0]/0.6931471805599453) as i64
 set(mut r,2,0.6931471805599453,2.3190468138462996e-17); set(mut r,4,0.0-(e as f64),0.0)
 mul(mut r,2,2,4); add(mut r,0,0,2); set(mut r,2,1.0,0.0); set(mut r,4,1.0,0.0)
 for k in 1..27 { mul(mut r,2,2,0); div(mut r,2,2,k as f64); add(mut r,4,4,2) }
 var result=r[4]; var n=e
 while n>0 { result=result*2.0; n-=1 }; while n<0 { result=result*0.5; n+=1 }; result
}
pub fn log1p(x:f64)->f64 {
 let u=1.0+x; let t=u-1.0
 var r:Vec[f64]=Vec.zeroed(34); ln(mut r,0,u)
 let err=((1.0-(u-t))+(x-t))/u
 r[0]+(r[1]+err)
}
// The arcsine series converges quickly below 1/2. Above that use
// asin(x) = pi/2 - 2 asin(sqrt((1-x)/2)), with a corrected square root.
pub fn arc(x:f64,acos:bool,h:f64)->f64 {
 var r:Vec[f64]=Vec.zeroed(16); var v=x; if v<0.0 { v=0.0-v }
 let half=v>0.5
 if half {
  let square=(1.0-v)*0.5; var tail=0.0
  if h!=0.0 { tail=((square-h*h)-residual(h,h))/(2.0*h) }
  set(mut r,0,h,tail); set(mut r,2,square,0.0)
 } else { set(mut r,0,v,0.0); mul(mut r,2,0,0) }
 set(mut r,4,r[0],r[1])
 for i in 1..58 {
  let k=2*i; mul(mut r,0,0,2); set(mut r,6,((k-1)*(k-1)) as f64,0.0); mul(mut r,0,0,6)
  div(mut r,0,0,(k*(k+1)) as f64); add(mut r,4,4,0); if r[0]<1.0e-34 { break }
 }
 var bias=0.0; var scale=1.0
 if half { bias=1.0; scale= -2.0 }
 if x<0.0 { bias=0.0-bias; scale=0.0-scale }
 if acos { bias=1.0-bias; scale=0.0-scale }
 set(mut r,6,scale,0.0); mul(mut r,4,4,6)
 set(mut r,8,bias*1.5707963267948966,bias*6.123233995736766e-17); add(mut r,4,4,8); r[4]
}
pub fn log_base(x:f64,ten:bool)->f64 {
 var r:Vec[f64]=Vec.zeroed(34); ln(mut r,0,x)
 var d=0.6931471805599453; var lo=2.3190468138462996e-17
 if ten { d=2.302585092994046; lo= -2.1707562233822495e-16 }
 let q=r[0]/d; q+((r[0]-q*d)-residual(q,d)+r[1]-q*lo)/d
}
// atan on [0,1], with pi/4 and pi/2 reductions. Keep the residual of
// the reciprocal and the constant through the final subtraction.
pub fn atan(x:f64)->f64 {
 var r:Vec[f64]=Vec.zeroed(18); var u=x; if u<0.0 { u=0.0-u }
 let reciprocal=u>1.0
 if reciprocal { set(mut r,0,1.0,0.0); div(mut r,0,0,u) } else { set(mut r,0,u,0.0) }
 let shift=r[0]>0.4142135623730951
 if shift {
  set(mut r,2,-1.0,0.0); add(mut r,4,0,2); set(mut r,2,1.0,0.0); add(mut r,6,0,2)
  let q=r[4]/r[6]; set(mut r,0,q,((r[4]-q*r[6])-residual(q,r[6])+r[5]-q*r[7])/r[6])
 }
 mul(mut r,2,0,0); set(mut r,2,0.0-r[2],0.0-r[3]); set(mut r,4,1.0,0.0)
 var k=51; while k>0 { mul(mut r,8,8,2); div(mut r,6,4,k as f64); add(mut r,8,8,6); k-=2 }
 mul(mut r,8,8,0)
 if shift { set(mut r,2,0.7853981633974483,3.061616997868383e-17); add(mut r,8,8,2) }
 if reciprocal {
  set(mut r,2,1.5707963267948966,6.123233995736766e-17); set(mut r,8,0.0-r[8],0.0-r[9]); add(mut r,8,8,2)
 }
 if x<0.0 { return 0.0-r[8] }; r[8]
}
pub fn log(x:f64)->f64 { var r:Vec[f64]=Vec.zeroed(34); ln(mut r,0,x); r[0] }
// Stirling expansion after shifting to a range where the next term is
// below a double ulp. Keep the log and accumulated recurrence in pairs.
pub fn log_gamma(x:f64,shift:f64,reflect:bool)->f64 {
 var r:Vec[f64]=Vec.zeroed(34); var v=x
 while v<12.0 { ln(mut r,2,v); add(mut r,0,0,2); v=v+1.0 }
 ln(mut r,2,v); set(mut r,4,v-0.5,0.0); mul(mut r,2,2,4)
 set(mut r,4,0.0-v,0.0); add(mut r,2,2,4)
 set(mut r,4,0.9189385332046727,7.223936088184324e-17); add(mut r,2,2,4)
 let w=1.0/(v*v); let correction=(1.0/12.0-w*(1.0/360.0-w*(1.0/1260.0-w*(1.0/1680.0-w*(1.0/1188.0-w*(691.0/360360.0-w/156.0))))))/v
 set(mut r,4,correction,0.0); add(mut r,2,2,4); set(mut r,4,0.0-r[0],0.0-r[1]); add(mut r,2,2,4)
 if reflect { return (shift-r[3])-r[2] }; r[2]
}
// Payne-Hanek reduction for large finite arguments. Hex digits of 2/pi
// (Machin's formula, 1248 fractional bits). Multiplication by one nibble
// leaves room for carry even with a 53-bit significand and checked i64.
fn reduce_angle(mut r:Vec[f64],x:f64) {
 let digits="a2f9836e4e441529fc2757d1f534ddc0db6295993c439041fe5163abdebbc561b7246e3a424dd2e006492eea09d1921cfe1deb1cb129a73ee88235f52ebb4484e99c7026b45f7e413991d639835339f49c845f8bbdf9283b1ff897ffde05980fef2f118b5a0a6d1f6d367ecf27cb09b74f463f669e5fea2d7527bac7ebe5f17b3d0739f78a5292ea6bfb5fb11f8d5d0856033046fc7b6babf0cfbc20"
 var v=x; if v<0.0 { v=0.0-v }; var e=0
 while v>=2.0 && e<1024 { v=v*0.5; e+=1 }
 let m=(v*4503599627370496.0) as i64; var carry=0; var product=Bytes.with_capacity(328)
 var j=str.len(digits); while j>0 {
  j-=1; var c=str.byte_at(digits,j)-48; if c>9 { c-=39 }
  let t=m*c+carry; product.push(t&15); carry=t>>4
 }
 for i in 0..16 { product.push(carry&15); carry=carry>>4 }
 let point=1300-e; var f=1.0; for i in 0..110 { f=f*0.5 }
 for i in 0..112 {
  let bit=point-110+i
  if ((product[bit/4]>>(bit%4))&1)!=0 { set(mut r,12,f,0.0); add(mut r,10,10,12) }
  f=f*2.0
 }
 if x<0.0 { set(mut r,12,-1.5707963267948966,-6.123233995736766e-17) }
 else { set(mut r,12,1.5707963267948966,6.123233995736766e-17) }
 mul(mut r,10,10,12)
}
// Evaluate both series on a small argument, then use double-angle
// identities. Rounding sin and cos separately before division loses bits.
pub fn circular(x:f64,hyper:bool,ratio:bool,cosine:bool)->f64 {
 var r:Vec[f64]=Vec.zeroed(20); var sign=1.0; if !hyper { sign= -1.0 }
 var z=x; var tail=0.0
 if !hyper && (x>1.0e10 || x< -1.0e10) { reduce_angle(mut r,x); z=r[10]; tail=r[11] }
 var n=0; while z>0.5 || z< -0.5 { z=z*0.5; tail=tail*0.5; n+=1 }
 set(mut r,0,z,tail); set(mut r,2,1.0,0.0); set(mut r,4,z,tail); set(mut r,6,1.0,0.0)
 set(mut r,8,sign*z*z,sign*(residual(z,z)+2.0*z*tail))
 for i in 1..16 {
  let k=2*i; mul(mut r,0,0,8); div(mut r,0,0,(k*(k+1)) as f64); add(mut r,4,4,0)
  mul(mut r,2,2,8); div(mut r,2,2,(k*(k-1)) as f64); add(mut r,6,6,2)
 }
 for i in 0..n {
  mul(mut r,0,4,6); mul(mut r,2,4,4); mul(mut r,6,6,6)
  set(mut r,2,sign*r[2],sign*r[3]); add(mut r,6,6,2); add(mut r,4,0,0)
 }
 if ratio {
  let q=r[4]/r[6]; let error=(r[4]-q*r[6])-residual(q,r[6])+r[5]-q*r[7]
  return q+error/r[6]
 }
 if cosine { return r[6] }; r[4]
}
pub fn error_function(x:f64,complement:bool)->f64 {
 var r:Vec[f64]=Vec.zeroed(12); set(mut r,0,x,0.0); set(mut r,2,0.0-x*x,0.0-residual(x,x)); set(mut r,4,x,0.0)
 for i in 1..190 {
  mul(mut r,0,0,2); div(mut r,0,0,i as f64); div(mut r,6,0,(2*i+1) as f64); add(mut r,4,4,6)
  if r[0]> -1.0e-34 && r[0]<1.0e-34 { break }
 }
 set(mut r,8,1.1283791670955126,1.533545961316588e-17); mul(mut r,4,4,8)
 if !complement { return r[4] }
 set(mut r,8,1.0,0.0); set(mut r,6,0.0-r[4],0.0-r[5]); add(mut r,4,8,6); r[4]
}
// J0/J1 and Y0/Y1 share terms in powers of -(x/2)^2. The second
// solution needs harmonic numbers as well as the logarithmic part.
pub fn bessel(x:f64,one:bool,second:bool)->f64 {
 var r:Vec[f64]=Vec.zeroed(34); let h=x*0.5
 set(mut r,0,1.0,0.0); set(mut r,2,0.0-h*h,0.0-residual(h,h)); set(mut r,4,1.0,0.0)
 if one { set(mut r,0,h,0.0) }
 for i in 0..300 {
  add(mut r,6,6,0); let k=(i+1) as f64
  div(mut r,8,4,k); add(mut r,10,12,8)
  if one { add(mut r,14,12,10); div(mut r,14,14,2.0) } else { set(mut r,14,r[12],r[13]) }
  mul(mut r,14,14,0); add(mut r,16,16,14); set(mut r,12,r[10],r[11])
  mul(mut r,0,0,2); var denom=k*k; if one { denom=k*(k+1.0) }; div(mut r,0,0,denom)
  if r[0]> -1.0e-34 && r[0]<1.0e-34 { break }
 }
 if !second { return r[6] }
 ln(mut r,18,h); set(mut r,18,r[18]+0.5772156649015329,0.0); mul(mut r,18,18,6)
 if one {
  set(mut r,20,r[18]*0.6366197723675814,r[19]*0.6366197723675814)
  set(mut r,22,(0.0-2.0*r[16])/3.141592653589793,(0.0-2.0*r[17])/3.141592653589793)
  add(mut r,18,20,22); set(mut r,20,0.0-2.0/(3.141592653589793*x),0.0); add(mut r,18,18,20); return r[18]
 }
 set(mut r,16,0.0-r[16],0.0-r[17]); add(mut r,18,18,16); r[18]*0.6366197723675814
}
