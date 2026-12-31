#!/usr/bin/env python3
"""Exact standard-call coverage: synthetic checked symbols and real generated Rust."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
native,rustc=map(lambda x:str(Path(x).resolve()),sys.argv[1:3])
# (function, [(param,type)], return, checked canonical name or intrinsic)
spec=[
 ("wrap",[("x","u32"),("y","u32")],"u32","wrapping_add",True),
 ("sat",[("x","i32"),("y","i32")],"i32","std.i32.saturating_sub",False),
 ("rot",[("x","u64"),("n","u64")],"u64","rotate_left",True),
 ("count",[("x","u64")],"u64","popcount",True),
 ("leading",[("x","u16")],"u16","leading_zeros",True),
 ("absolute",[("x","i32")],"i32","std.i32.abs",False),
 ("rounder",[("x","f32")],"f32","std.f32.round",False),
 ("sign",[("x","f32"),("y","f32")],"f32","std.f32.copysign",False),
 ("fused",[("a","f32"),("b","f32"),("c","f32")],"f32","std.f32.fma",False),
 ("scalar",[("x","u32")],"str","str_from_char",True),
 ("ieq",[("x","str"),("y","str")],"bool","std.text.eq_ignore_ascii_case",False),
 ("space",[("x","u8")],"bool","std.text.is_ascii_space",False),
]
source="namespace stdprobe;\n"
rows=[]
for fn,params,ret,symbol,intr in spec:
    if intr:
        bloodname="std.text.from_scalar" if symbol=="str_from_char" else f"std.{params[0][1]}.{symbol}"
    else:bloodname=symbol
    call=f"{bloodname}("+", ".join(p[0] for p in params)+")"
    line=f"pub fn {fn}("+", ".join(f"{n}: {t}" for n,t in params)+f") -> {ret} {{ {call} }}\n"
    rows.append((fn,params,ret,symbol,intr,bloodname,call,len(source),line));source+=line
D,E,T,R,C=[],[],[],[],[]
types={}
for fn,params,ret,symbol,intr,bloodname,call,start,line in rows:
    for _,t in params+[("",ret)]:
        if t not in types:
            at=source.index(t,start);types[t]=len(T);T.append(dict(id=len(T),kind="path",start=at,end=at+len(t),name=t))
    p=[]
    for name,t in params:
        a=source.index(name+":",start);p.append(dict(name=name,ty=types[t],mode="view",start=a,end=a+len(name)+2+len(t)))
    a=source.index(call,start);b=a+len(call)
    # The pinned Surface parser uses DotCall with a namespace/type qualifier
    # for qualified calls, not a direct Call node. The checked arity excludes it.
    prefix,member=bloodname.rsplit(".",1)
    head=len(E);E.append(dict(id=head,kind="path",start=a,end=a+len(prefix),name=prefix))
    children=[head];pos=a+len(bloodname)+1
    def fact(a,b,ty,phase,kind,**kw):
        R.append(dict(file="stdlib.blood",caller="stdprobe."+fn,body="stdprobe."+fn+"#cfg",
                      start=a,end=b,phase=phase,kind=kind,ty=ty,status="exact",**kw))
    for name,t in params:
        at=source.index(name,pos);idx=len(E);E.append(dict(id=idx,kind="path",start=at,end=at+len(name),name=name))
        fact(at,at+len(name),t,"typed","expression_value");children.append(idx);pos=at+len(name)
    root=len(E);E.append(dict(id=root,kind="dotcall",name=member,start=a,end=b,children=children,modes=["view"]*len(params)))
    fact(a,b,ret,"typed","expression_value")
    actual_args=[dict(ty=t,mode="view",release="copy") for _,t in params]
    if intr:fact(a,b,ret,"checked","intrinsic",intrinsic=symbol,args=actual_args)
    else:fact(a,b,ret,"checked","call",callee=symbol,args=actual_args)
    D.append(dict(id=len(D),kind="fn",name=fn,ns="stdprobe",start=start,end=start+len(line)-1,
                  private_item=False,root=root,ret=types[ret],params=p))
    C.append(dict(caller="stdprobe."+fn,loans=[],drops=[]))
if "--source" in sys.argv:
    Path(sys.argv[-1]).write_text(source)
    sys.exit(0)
with tempfile.TemporaryDirectory(prefix="heme-native-stdlib-") as tmp:
    p=Path(tmp);src=p/"stdlib.blood";src.write_text(source);sha=hashlib.sha256(src.read_bytes()).hexdigest()
    sy=p/"syntax.json";fa=p/"facts.json";out=p/"out.rs"
    sy.write_text(json.dumps(dict(version=1,file="stdlib.blood",source_sha256=sha,source_bytes=len(source),declarations=D,
                                  expressions=E,types=T,patterns=[])))
    fa.write_text(json.dumps(dict(version=1,schema=2,compiler_sha="c3b7430d145ebedb7248e0b92a86780d14c8c211",
                                  source_file="stdlib.blood",source_sha256=sha,expressions=R,checked_bodies=C,calls=[])))
    proc=subprocess.run([native,str(src),str(sy),str(fa),str(out),*[r[0] for r in rows]],capture_output=True,text=True)
    print(f"stdlib lowering exit={proc.returncode} {proc.stderr.strip()}");assert proc.returncode==0
    harness=p/"probe.rs";harness.write_text(out.read_text()+'''
fn main(){
    assert_eq!(wrap(u32::MAX,1),0);
    assert_eq!(sat(i32::MIN,1),i32::MIN);
    assert_eq!(rot(1,(1u64<<32)+1),2);
    assert_eq!(count(u64::MAX),64);
    assert_eq!(leading(0),16);
    assert_eq!(absolute(-3),3);
    assert!(std::panic::catch_unwind(||absolute(i32::MIN)).is_err());
    assert_eq!(rounder(0.49999997),0.0);
    assert_eq!(rounder(-0.5),-1.0);
    assert_eq!(rounder(-0.25).to_bits(),(-0.0_f32).to_bits());
    assert_eq!(sign(0.0,-1.0).to_bits(),(-0.0_f32).to_bits());
    assert_eq!(sign(f32::from_bits(0x7fc01234),-1.0).to_bits(),0xffc01234);
    assert_eq!(fused(1.0000001,1.0000001,-1.0000002).to_bits(),1.0000001_f32.mul_add(1.0000001,-1.0000002).to_bits());
    assert_eq!(scalar(0x1f642),"🙂");
    assert_eq!(scalar(0xd800),"�");
    assert_eq!(scalar(0x110000),"�");
    assert!(ieq("ABC","abc"));
    assert!(!ieq("é","É"));
    assert!(space(12));
    assert!(!space(11));
}
''')
    subprocess.run([rustc,"--edition=2024","-O",str(harness),"-o",str(p/"probe")],check=True)
    subprocess.run([str(p/"probe")],check=True,capture_output=True)
    print("Stdlib smoke: PASS (12 exact checked adapters, 20 Rust observations; synthetic checked rows).")
