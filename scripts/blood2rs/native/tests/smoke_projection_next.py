#!/usr/bin/env python3
"""Backward-compatible synthetic next-projection fixture, not a tested producer patch."""
import copy,hashlib,json,subprocess,sys,tempfile
from pathlib import Path
native,rustc=map(lambda x:str(Path(x).resolve()),sys.argv[1:3])
source='''namespace demo;
/// Absolute companion name.
pub fn foreign.calc(x: u32) -> u32 { x + 1 }
/// Wrap on overflow.
@overflow(wrap)
pub fn step(x: u32) -> u32 { x + 1 }
pub fn double(n: u32) -> Vec<u32> { [i * 2 for i: u32 in 0..n if i > 0] }
pub fn repeat(x: u32) -> [u32; 3] { [x; 3] }
pub fn assertion(x: u32) -> u32 { assert x > 0; x }
'''
D,E,T,P,R,C,A=[],[],[],[],[],[],[]
def span(txt,pos=0):
    a=source.index(txt,pos);return a,a+len(txt)
a,b=span("u32");T.append(dict(id=0,kind="path",start=a,end=b,name="u32"));u32=0
a,b=span("Vec<u32>");T.append(dict(id=1,kind="path",start=a,end=b,name="Vec",children=[u32]));vec=1
a,b=span("[u32; 3]");T.append(dict(id=2,kind="array",start=a,end=b,children=[u32],size=3));arr=2
def row(caller,a,b,ty):
    R.append(dict(file="next.blood",caller=caller,body=caller+"#cfg",start=a,end=b,
                  phase="typed",kind="expression_value",ty=ty,status="exact"))
def expr(caller,kind,spelling,pos,result="",**kw):
    a,b=span(spelling,pos);i=len(E);E.append(dict(id=i,kind=kind,start=a,end=b,**kw))
    if result:row(caller,a,b,result)
    return i
def decl(name,canonical,param,ret,root,attrs=None,overflow_mode="unknown",docs=None):
    start=source.index("pub fn "+name);end=source.index("\n",start)
    a,b=span(param+":",start)
    declstart=source.index("@overflow(wrap)") if name=="step" else start
    D.append(dict(id=len(D),kind="fn",name=name,ns="demo",canonical=canonical,start=declstart,end=end,private_item=False,
                  attrs=attrs or [],overflow_mode=overflow_mode,doc_lines=docs or [],
                  root=root,ret=ret,params=[dict(name=param,ty=u32,mode="view",start=a,end=b)]))
    C.append(dict(caller=canonical,loans=[],drops=[]))
    A.append(dict(file="next.blood",caller=canonical,kind="fn",phase="checked",start=declstart,end=end))
def add(name,canonical,docs=None,wrap=False):
    base=source.index("x + 1",source.index("pub fn "+name))
    x=expr(canonical,"path","x",base,"u32",name="x")
    one=expr(canonical,"lit","1",base,"u32",text="1")
    whole=expr(canonical,"binary","x + 1",base,"u32",text="+",children=[x,one])
    decl(name,canonical,"x",u32,whole,attrs=["overflow"] if wrap else [],overflow_mode="wrap" if wrap else "trap",docs=docs)
add("foreign.calc","foreign.calc",docs=["/// Absolute companion name."])
add("step","demo.step",docs=["/// Wrap on overflow."],wrap=True)
f="demo.double";base=source.index("[i * 2")
item_base=base+1;x=expr(f,"path","i",item_base,"u32",name="i");two=expr(f,"lit","2",item_base,"u32",text="2")
item=expr(f,"binary","i * 2",item_base,"u32",text="*",children=[x,two])
p=source.index("i: u32",base);P.append(dict(id=0,kind="name",start=p,end=p+1,name="i"))
src=source.index("0..n",base);zero=expr(f,"lit","0",src,"u32",text="0")
end=expr(f,"path","n",src+3,"u32",name="n")
pred=source.index("i > 0",base);left=expr(f,"path","i",pred,"u32",name="i");right=expr(f,"lit","0",pred,"u32",text="0")
cond=expr(f,"binary","i > 0",pred,"bool",text=">",children=[left,right])
whole=expr(f,"comprehension","[i * 2 for i: u32 in 0..n if i > 0]",base,"std.Vec<u32>",children=[zero,item],tail=end,extra=cond,pat=0,ty=u32,modes=["view"])
decl("double",f,"n",vec,whole)
f="demo.repeat";base=source.index("[x; 3]")
x=expr(f,"path","x",base,"u32",name="x")
whole=expr(f,"repeat","[x; 3]",base,"[u32; 3]",children=[x],text="3")
decl("repeat",f,"x",arr,whole)
f="demo.assertion";base=source.index("assert x > 0")
x=expr(f,"path","x",base+len("assert "),"u32",name="x")
zero=expr(f,"lit","0",base,"u32",text="0")
condition=expr(f,"binary","x > 0",base,"bool",text=">",children=[x,zero])
st=expr(f,"assert","assert x > 0",base,"()",children=[condition])
ret=expr(f,"path","x",source.index("; x",base)+2,"u32",name="x")
whole=expr(f,"block","assert x > 0; x",base,"u32",children=[st],tail=ret)
decl("assertion",f,"x",u32,whole)

if "--source" in sys.argv:
    Path(sys.argv[-1]).write_text(source);sys.exit(0)
with tempfile.TemporaryDirectory(prefix="heme-next-projection-") as tmp:
    p=Path(tmp);src=p/"next.blood";src.write_text(source);sha=hashlib.sha256(src.read_bytes()).hexdigest()
    sy=p/"syntax.json";fa=p/"facts.json"
    syntax=dict(version=1,file="next.blood",source_sha256=sha,source_bytes=len(source),declarations=D,expressions=E,types=T,patterns=P)
    facts=dict(version=1,schema=2,compiler_sha="c3b7430d145ebedb7248e0b92a86780d14c8c211",source_file="next.blood",
               source_sha256=sha,expressions=R,checked_bodies=C,declarations=A,calls=[])
    def run(label,ss,ff,roots,expected):
        sy.write_text(json.dumps(ss));fa.write_text(json.dumps(ff));out=p/(label+".rs")
        proc=subprocess.run([native,str(src),str(sy),str(fa),str(out),*roots],capture_output=True,text=True)
        print(f"{label}: exit={proc.returncode} {proc.stderr.strip()}")
        assert proc.returncode==expected
        if expected:assert not out.exists()
        return out
    out=run("next-projection",syntax,facts,["foreign.calc","step","double","repeat","assertion"],0)
    generated=out.read_text()
    assert "/// Absolute companion name." in generated and "/// Wrap on overflow." in generated
    harness=p/"probe.rs";harness.write_text(generated+'''
fn main(){
    assert_eq!(foreign__calc(1),2);
    assert_eq!(step(u32::MAX),0);
    assert_eq!(double(0),Vec::<u32>::new());
    assert_eq!(double(4),vec![2,4,6]);
    assert_eq!(repeat(5),[5,5,5]);
    assert_eq!(assertion(2),2);
    assert!(std::panic::catch_unwind(||assertion(0)).is_err());
}
''')
    subprocess.run([rustc,"--edition=2024","-O",str(harness),"-o",str(p/"probe")],check=True)
    subprocess.run([str(p/"probe")],check=True,capture_output=True)
    old=copy.deepcopy(syntax);old["declarations"][0].pop("canonical")
    run("old-exact-anchor",old,facts,["foreign.calc"],0)
    bad=copy.deepcopy(facts);bad["declarations"]=[]
    run("old-missing-anchor",old,bad,["foreign.calc"],1)
    old=copy.deepcopy(syntax);old["declarations"][1].pop("overflow_mode")
    run("old-unknown-overflow-mode",old,facts,["step"],1)
    print("Next projection smoke: PASS (7 Rust checks and 3 old-wire/overflow cases; compiler adapter extension not selfbuilt).")
