#!/usr/bin/env python3
"""Synthetic checked argument/ownership facts; the executable and Rust are real."""
from pathlib import Path
import copy
import hashlib
import json
import subprocess
import sys
import tempfile
native,rustc=map(lambda p:str(Path(p).resolve()),sys.argv[1:3])
source='''namespace bor;
pub struct Box { n: u32 }
pub fn read(b: Box) -> u32 { b.n }
pub fn change(mut b: Box, n: u32) { b.n = n }
pub fn forward(b: Box) -> u32 { read(b) }
pub fn update(mut b: Box, n: u32) { change(mut b, n) }
pub fn append(mut s: str, v: str) { std.text.push(mut s, v) }
pub fn combine(x: str, y: str) -> str { std.text.concat(x, y) }
pub fn take(move b: Box) -> Box { b }
pub fn move_call(move b: Box) -> Box { take(move b) }
'''
D,E,T,R,C=[],[],[],[],[]
def span(txt,pos=0):
    i=source.index(txt,pos);return i,i+len(txt)
def ty(name):
    a,b=span(name);i=len(T);T.append(dict(id=i,kind="path",start=a,end=b,name=name));return i
box=ty("Box");u32=ty("u32");str_=ty("str")
def row(fn,a,b,result,phase="typed",kind="expression_value",**data):
    R.append(dict(file="ownership.blood",caller="bor."+fn,body="bor."+fn+"#cfg",start=a,end=b,
                  phase=phase,kind=kind,ty=result,status="exact",**data))
def expr(fn,kind,spelling,pos,result="",**kw):
    a,b=span(spelling,pos);i=len(E);E.append(dict(id=i,kind=kind,start=a,end=b,**kw))
    if result:row(fn,a,b,result)
    return i
def decl(fn,params,ret,root):
    start=source.index("pub fn "+fn);end=source.index("\n",start);args=[]
    for name,t,mode in params:
        a,b=span(name+":",start)
        args.append(dict(name=name,ty=t,mode=mode,start=a,end=b))
    D.append(dict(id=len(D),kind="fn",name=fn,ns="bor",start=start,end=end,private_item=False,root=root,ret=ret,params=args))
    C.append(dict(caller="bor."+fn,loans=[],drops=[]))
def callee(fn,written,symbol,args,result,params,ret,base,modes,releases=None,intrinsic=None):
    h=expr(fn,"path",written,base,name=written)
    children=[h]
    for txt,t in args:
        p=source.index(txt,base+len(written)+1)
        children.append(expr(fn,"path",txt,p,t,name=txt))
    end=source.index(")",base)+1
    i=len(E);E.append(dict(id=i,kind="call",start=base,end=end,children=children,modes=modes))
    row(fn,base,end,result)
    factsargs=[dict(mode=m,release=(releases or [None]*len(modes))[i]) for i,m in enumerate(modes)]
    if intrinsic:row(fn,base,end,result,phase="checked",kind="intrinsic",intrinsic=intrinsic,args=factsargs)
    else:row(fn,base,end,result,phase="checked",kind="call",callee=symbol,args=factsargs)
    decl(fn,params,ret,i)
a,b=span("pub struct Box { n: u32 }")
D.append(dict(id=0,kind="struct",name="Box",ns="bor",start=a,end=b,private_item=False,fields=[dict(name="n",ty=u32)]))
f="read";base=source.index("b.n")
x=expr(f,"path","b",base,"bor.Box",name="b")
field=expr(f,"field","b.n",base,"u32",name="n",children=[x])
decl(f,[("b",box,"view")],u32,field)
f="change";base=source.index("b.n = n")
x=expr(f,"path","b",base,"bor.Box",name="b")
field=expr(f,"field","b.n",base,"u32",name="n",children=[x])
v=expr(f,"path","n",base+len("b.n = "),"u32",name="n")
whole=expr(f,"assign","b.n = n",base,"()",children=[field,v])
decl(f,[("b",box,"mut"),("n",u32,"view")],None,whole)
callee("forward","read","bor.read",[("b","bor.Box")],"u32",[("b",box,"view")],u32,source.index("read(b)"),["view"],["read"])
callee("update","change","bor.change",[("b","bor.Box"),("n","u32")],"()",[("b",box,"mut"),("n",u32,"view")],None,source.index("change(mut b, n)"),["mut","view"],["read","copy"])
callee("append","std.text.push","",[("s","str"),("v","str")],"()",[("s",str_,"mut"),("v",str_,"view")],None,source.index("std.text.push(mut s, v)"),["mut","view"],["read","read"],intrinsic="str_push")
callee("combine","std.text.concat","",[("x","str"),("y","str")],"str",[("x",str_,"view"),("y",str_,"view")],str_,source.index("std.text.concat(x, y)"),["view","view"],["read","read"],intrinsic="str_concat")
f="take";base=source.index("{ b }",source.index("pub fn take"))+2
x=expr(f,"path","b",base,"bor.Box",name="b")
decl(f,[("b",box,"move")],box,x)
callee("move_call","take","bor.take",[("b","bor.Box")],"bor.Box",[("b",box,"move")],box,source.index("take(move b)"),["move"],["take"])
with tempfile.TemporaryDirectory(prefix="heme-native-ownership-") as tmp:
    p=Path(tmp);src=p/"ownership.blood";src.write_text(source);sha=hashlib.sha256(src.read_bytes()).hexdigest()
    sy=p/"syntax.json";fa=p/"facts.json";out=p/"out.rs"
    syntax=dict(version=1,file="ownership.blood",source_sha256=sha,source_bytes=len(source.encode()),
                declarations=D,expressions=E,types=T,patterns=[])
    facts=dict(version=1,schema=2,compiler_sha="c3b7430d145ebedb7248e0b92a86780d14c8c211",
               source_file="ownership.blood",source_sha256=sha,expressions=R,checked_bodies=C,calls=[])
    def run(label,sydata,fadata,roots,expected):
        sy.write_text(json.dumps(sydata));fa.write_text(json.dumps(fadata));dst=p/(label+".rs")
        proc=subprocess.run([native,str(src),str(sy),str(fa),str(dst),*roots],capture_output=True,text=True)
        print(f"{label}: exit={proc.returncode} {proc.stderr.strip()}")
        assert proc.returncode==expected
        if expected:assert not dst.exists()
        return dst
    out=run("borrows",syntax,facts,["read","change","forward","update","append","combine","take","move_call"],0)
    generated=out.read_text()
    assert "b: &Box" in generated and "b: &mut Box" in generated and "s: &mut String" in generated
    harness=p/"probe.rs";harness.write_text(generated+'''
fn main(){
    let mut b=Box{n:5};
    assert_eq!(read(&b),5);
    assert_eq!(forward(&b),5);
    update(&mut b,9);
    assert_eq!(b.n,9);
    let mut s=String::from("a");
    append(&mut s,"é");
    assert_eq!(s,"aé");
    assert_eq!(combine("é","b"),"éb");
    let owned=move_call(b);
    assert_eq!(owned.n,9);
}
''')
    subprocess.run([rustc,"--edition=2024","-O",str(harness),"-o",str(p/"probe")],check=True)
    subprocess.run([str(p/"probe")],check=True)
    bad=copy.deepcopy(facts);next(r for r in bad["expressions"] if r["caller"]=="bor.forward" and r["phase"]=="checked").pop("args")
    run("missing-binder",syntax,bad,["forward"],1)
    bad=copy.deepcopy(facts);next(r for r in bad["expressions"] if r["caller"]=="bor.append" and r["phase"]=="checked")["args"][0]["mode"]="view"
    run("wrong-mutation-binder",syntax,bad,["append"],1)
    bad=copy.deepcopy(facts);next(r for r in bad["expressions"] if r["caller"]=="bor.move_call" and r["phase"]=="checked")["args"][0]["release"]="read"
    run("borrowed-move-release",syntax,bad,["move_call"],1)
    # Altered syntax intentionally violates the trusted typed source: ensure
    # the native ownership gate refuses it even though the source hash matches.
    bad=copy.deepcopy(syntax)
    d=next(x for x in bad["declarations"] if x["name"]=="read");d["ret"]=box;d["root"]=E[0]["id"]
    run("borrowed-owned-escape",bad,facts,["read"],1)
    print("Ownership smoke: PASS (six positive observations, four fail-closed cases; synthetic checked rows, actual unedited Rust).")
