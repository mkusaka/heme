#!/usr/bin/env python3
"""Synthetic typed syntax fixture for more native lowering rules, not producer evidence."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
native,rustc=map(lambda x:str(Path(x).resolve()),sys.argv[1:3])
source=r'''namespace demo;
@derive(Copy)
pub enum Mode { Unit, Payload { n: u32 } }
pub fn choose(m: Mode) -> u32 { match m { Mode.Unit => 5, Mode.Payload { n } => n } }
pub fn maybe(x: u32) -> Option<u32> { if x > 0 { .Some(x) } else { .None } }
pub fn fallback(x: Option<u32>) -> u32 { x ?? 7 }
pub fn cast(x: f32) -> u32 { x.to_u32() }
pub fn trim(x: str) -> str { std.text.trim(x) }
pub fn byte(x: str) -> u8 { x.byte(1u64) }
pub fn range_sum(n: u32) -> u32 { let total: u32 = 0; for i: u32 in 0..n { total = total + i }; total }
pub fn shifted(x: u32) -> u32 { x << 3u32 }
pub fn low(x: i32) -> i32 { if x == 0 { -2147483648i32 } else { -x } }
pub fn first(x: u32) -> u32 { (x, 8u32).0 }
pub fn none(x: u32) -> Option<u32> { Option.None }
pub fn unicode(x: u32) -> str { "中\u{1f642}" }
pub fn decimal(x: u32) -> f32 { 0.1 }
'''
D,E,T,P,R,C=[],[],[],[],[],[]
def span(text, pos=0):
    i=source.index(text,pos)
    return len(source[:i].encode()),len(source[:i+len(text)].encode())
def type_(name,text=None,children=None,pos=0):
    a,b=span(text or name,pos);i=len(T);T.append(dict(id=i,kind="path",start=a,end=b,name=name,children=children or []));return i
u32=type_("u32");mode=type_("Mode");option=type_("Option","Option<u32>",[u32])
f32=type_("f32");str_=type_("str");u8=type_("u8");u64=type_("u64","u64");i32=type_("i32")
def row(fn,a,b,ty,phase="typed",kind="expression_value",**kw):
    R.append(dict(file="fixture.blood",caller="demo."+fn,body="demo."+fn+"#cfg",start=a,end=b,
                  phase=phase,kind=kind,ty=ty,status="exact",**kw))
def expr(fn,kind,spelling,pos,semantic_ty="",**kw):
    a,b=span(spelling,pos);i=len(E);E.append(dict(id=i,kind=kind,start=a,end=b,**kw))
    if semantic_ty:row(fn,a,b,semantic_ty)
    return i
def pat(kind,text,pos,**kw):
    a,b=span(text,pos);i=len(P);P.append(dict(id=i,kind=kind,start=a,end=b,**kw));return i
def fn_(name,param,pt,rt,root):
    start=source.index("pub fn "+name);end=source.index("\n",start)
    a,b=span(param+":",start);i=len(D)
    start_byte=len(source[:start].encode());end_byte=len(source[:end].encode())
    D.append(dict(id=i,kind="fn",name=name,ns="demo",start=start_byte,end=end_byte,private_item=False,
                  root=root,ret=rt,params=[dict(name=param,ty=pt,mode="view",start=a,end=b)]))
    C.append(dict(caller="demo."+name,loans=[],drops=[]))

a,b=span("pub enum Mode { Unit, Payload { n: u32 } }")
D.append(dict(id=0,kind="enum",name="Mode",ns="demo",start=a,end=b,private_item=False,
              attrs=["derive"],derives=["Copy"],variants=[
                  dict(name="Unit",fields=[]),dict(name="Payload",fields=[dict(name="n",ty=u32)])]))
f="choose";base=source.index("match m")
m=expr(f,"path","m",base+6,"demo.Mode",name="m")
p1=pat("name","Mode.Unit",base,name="Mode.Unit")
p2a=pat("name","n",source.index("Mode.Payload",base)+len("Mode.Payload"),name="n")
p2=pat("variant","Mode.Payload { n }",base,name="Mode.Payload",braced=True,fields=[dict(name="n",pat=p2a)])
v1=expr(f,"lit","5",base,"u32",text="5");v2=expr(f,"path","n",source.index("=> n",base)+3,"u32",name="n")
whole=expr(f,"match","match m { Mode.Unit => 5, Mode.Payload { n } => n }",base,"u32",children=[m],
           arms=[dict(pat=p1,body=v1),dict(pat=p2,body=v2)])
fn_(f,"m",mode,u32,whole)
f="maybe";base=source.index("if x > 0")
x=expr(f,"path","x",base,"u32",name="x");z=expr(f,"lit","0",base,"u32",text="0")
cond=expr(f,"binary","x > 0",base,"bool",text=">",children=[x,z])
h=expr(f,"variant",".Some",base,name="Some")
v=expr(f,"path","x",source.index(".Some(x)",base)+len(".Some("),"u32",name="x")
yes=expr(f,"call",".Some(x)",base,"std.Option<u32>",children=[h,v],modes=["view"])
no=expr(f,"variant",".None",base,"std.Option<u32>",name="None")
whole=expr(f,"if","if x > 0 { .Some(x) } else { .None }",base,"std.Option<u32>",children=[cond,yes],tail=no)
fn_(f,"x",u32,option,whole)
f="fallback";base=source.index("x ?? 7")
x=expr(f,"path","x",base,"std.Option<u32>",name="x")
v=expr(f,"lit","7",base,"u32",text="7")
whole=expr(f,"default","x ?? 7",base,"u32",children=[x,v])
fn_(f,"x",option,u32,whole)
f="cast";base=source.index("x.to_u32()")
x=expr(f,"path","x",base,"f32",name="x")
whole=expr(f,"dotcall","x.to_u32()",base,"u32",name="to_u32",children=[x])
a,b=span("x.to_u32()",base);row(f,a,b,"u32",phase="checked",kind="intrinsic",intrinsic="cast")
fn_(f,"x",f32,u32,whole)
f="trim";base=source.index("std.text.trim(x)")
h=expr(f,"path","std.text.trim",base,name="std.text.trim")
x=expr(f,"path","x",base+len("std.text.trim("),"str",name="x")
whole=expr(f,"call","std.text.trim(x)",base,"str",children=[h,x],modes=["view"])
a,b=span("std.text.trim(x)",base);row(f,a,b,"str",phase="checked",kind="call",callee="std.text.trim")
fn_(f,"x",str_,str_,whole)
f="byte";base=source.index("x.byte(1u64)")
x=expr(f,"path","x",base,"str",name="x")
n=expr(f,"lit","1u64",base,"u64",text="1u64")
whole=expr(f,"dotcall","x.byte(1u64)",base,"u8",name="byte",children=[x,n],modes=["view"])
a,b=span("x.byte(1u64)",base);row(f,a,b,"u8",phase="checked",kind="intrinsic",intrinsic="str_byte")
fn_(f,"x",str_,u8,whole)
f="range_sum";base=source.index("let total: u32 = 0")
init=expr(f,"lit","0",base,"u32",text="0")
loop=source.index("for i: u32",base);p=pat("name","i",loop+4,name="i")
range_=source.index("0..n",loop)
zero=expr(f,"lit","0",range_,"u32",text="0")
end=expr(f,"path","n",range_+3,"u32",name="n")
asgn=source.index("total = total + i",loop)
lhs=expr(f,"path","total",asgn,"u32",name="total")
rhs=expr(f,"path","total",asgn+len("total = "),"u32",name="total")
item=expr(f,"path","i",asgn+len("total = total + "),"u32",name="i")
sum_=expr(f,"binary","total + i",asgn,"u32",text="+",children=[rhs,item])
body=expr(f,"assign","total = total + i",asgn,"()",children=[lhs,sum_])
for_=expr(f,"for","for i: u32 in 0..n { total = total + i }",loop,"()",children=[zero,body],tail=end,pat=p,ty=u32,modes=["view"])
ret=expr(f,"path","total",source.index("; total",loop)+2,"u32",name="total")
block=expr(f,"block","for i: u32 in 0..n { total = total + i }; total",loop,"u32",children=[for_],tail=ret)
whole=expr(f,"let","let total: u32 = 0; for i: u32 in 0..n { total = total + i }; total",base,"u32",name="total",ty=u32,children=[init,block])
fn_(f,"n",u32,u32,whole)
f="shifted";base=source.index("x << 3u32")
x=expr(f,"path","x",base,"u32",name="x")
count=expr(f,"lit","3u32",base,"u32",text="3u32")
whole=expr(f,"binary","x << 3u32",base,"u32",text="<<",children=[x,count])
fn_(f,"x",u32,u32,whole)
f="low";base=source.index("if x == 0")
x=expr(f,"path","x",base,"i32",name="x")
zero=expr(f,"lit","0",base,"i32",text="0")
cond=expr(f,"binary","x == 0",base,"bool",text="==",children=[x,zero])
minus=source.index("-2147483648i32",base)
magnitude=expr(f,"lit","2147483648i32",minus+1,"i32",text="2147483648i32")
yes=expr(f,"unary","-2147483648i32",minus,"i32",text="-",children=[magnitude])
other=source.index("-x",minus);v=expr(f,"path","x",other+1,"i32",name="x")
no=expr(f,"unary","-x",other,"i32",text="-",children=[v])
whole=expr(f,"if","if x == 0 { -2147483648i32 } else { -x }",base,"i32",children=[cond,yes],tail=no)
fn_(f,"x",i32,i32,whole)
f="first";base=source.index("(x, 8u32).0")
x=expr(f,"path","x",base,"u32",name="x")
v=expr(f,"lit","8u32",base,"u32",text="8u32")
tu=expr(f,"tuple","(x, 8u32)",base,"(u32, u32)",children=[x,v])
whole=expr(f,"field","(x, 8u32).0",base,"u32",name="0",children=[tu])
fn_(f,"x",u32,u32,whole)
f="none";base=source.index("Option.None")
whole=expr(f,"path","Option.None",base,"std.Option<u32>",name="Option.None")
fn_(f,"x",u32,option,whole)
f="unicode";base=source.index(r'"中\u{1f642}"')
text=r'"中\u{1f642}"'
whole=expr(f,"lit",text,base,"str",text=text)
a,b=span(text,base);row(f,a,b,"str",kind="text",literal_text="中🙂")
fn_(f,"x",u32,str_,whole)
f="decimal";base=source.index("0.1",source.index("pub fn decimal"))
whole=expr(f,"lit","0.1",base,"f32",text="0.1")
a,b=span("0.1",base);row(f,a,b,"f32",kind="literal",literal_bits=0x3dcccccd)
fn_(f,"x",u32,f32,whole)

with tempfile.TemporaryDirectory(prefix="heme-native-rules-") as tmp:
    p=Path(tmp);src=p/"fixture.blood";src.write_text(source);sha=hashlib.sha256(src.read_bytes()).hexdigest()
    sy=p/"syntax.json";fa=p/"facts.json";out=p/"out.rs"
    sy.write_text(json.dumps(dict(version=1,file="fixture.blood",source_sha256=sha,source_bytes=len(source.encode()),
                                  declarations=D,expressions=E,types=T,patterns=P)))
    fa.write_text(json.dumps(dict(version=1,schema=2,compiler_sha="c3b7430d145ebedb7248e0b92a86780d14c8c211",
                                  source_file="fixture.blood",source_sha256=sha,expressions=R,checked_bodies=C,calls=[])))
    proc=subprocess.run([native,str(src),str(sy),str(fa),str(out),"choose","maybe","fallback","cast","trim","byte","range_sum","shifted","low","first","none","unicode","decimal"],
                        capture_output=True,text=True)
    print(f"language lowering exit={proc.returncode} {proc.stderr.strip()}")
    assert proc.returncode==0
    generated=out.read_text()
    assert "f32::from_bits(1036831949u32)" in generated
    assert "中🙂" in generated
    harness=p/"probe.rs";harness.write_text(generated+'''
fn main(){
    assert_eq!(choose(Mode::Unit),5);
    assert_eq!(choose(Mode::Payload{n:4294967295}),u32::MAX);
    assert_eq!(maybe(0),None);
    assert_eq!(maybe(9),Some(9));
    assert_eq!(fallback(None),7);
    assert_eq!(fallback(Some(9)),9);
    assert_eq!(cast(f32::NAN),0);
    assert_eq!(cast(-1.0),0);
    assert_eq!(cast(2.75),2);
    assert_eq!(cast(f32::INFINITY),u32::MAX);
    assert_eq!(trim(" \\tfoo\\u{a0} \\n"),"foo\\u{a0}");
    assert_eq!(byte("é"),0xa9);
    assert_eq!(range_sum(0),0);
    assert_eq!(range_sum(1),0);
    assert_eq!(range_sum(5),10);
    assert_eq!(shifted(1),8);
    assert_eq!(shifted(0x80000000),0);
    assert_eq!(low(0),i32::MIN);
    assert_eq!(low(1),-1);
    assert_eq!(first(99),99);
    assert_eq!(none(0),None);
    assert_eq!(unicode(0),"中🙂");
    assert_eq!(decimal(0).to_bits(),0x3dcccccd);
}
''')
    subprocess.run([rustc,"--edition=2024","-O",str(harness),"-o",str(p/"probe")],check=True)
    subprocess.run([str(p/"probe")],check=True)
    doc=json.loads(fa.read_text())
    textrow=next(r for r in doc["expressions"] if r["kind"]=="text")
    doc["expressions"].append(dict(textrow,literal_text="different"))
    fa.write_text(json.dumps(doc))
    bad=p/"bad.rs";proc=subprocess.run([native,str(src),str(sy),str(fa),str(bad),"unicode"],capture_output=True,text=True)
    assert proc.returncode==1 and not bad.exists() and "conflicting decoded" in proc.stderr
    print("Language smoke: PASS (23 checks over enum, Option, casts, text, loops, shifts, tuple field and compiler literal data; generated Rust unchanged).")
