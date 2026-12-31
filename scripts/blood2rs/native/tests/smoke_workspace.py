#!/usr/bin/env python3
"""Synthetic two-file wire test; production converter and optimized Rust are real."""
from pathlib import Path
import copy
import hashlib
import json
import subprocess
import sys
import tempfile

native, rustc = map(lambda p:str(Path(p).resolve()),sys.argv[1:3])
PIN = "c3b7430d145ebedb7248e0b92a86780d14c8c211"
def digest(b): return hashlib.sha256(b).hexdigest()
def dump(p,value): p.write_text(json.dumps(value,sort_keys=True,separators=(",",":")))
def workspace_hash(root):
    rows={p.relative_to(root).as_posix():digest(p.read_bytes()) for p in root.rglob("*")
          if p.is_file() and (p.suffix==".blood" or p.name=="package.lock")}
    return digest(json.dumps(rows,sort_keys=True,separators=(",",":"),ensure_ascii=True).encode())

class Report:
    def __init__(self, root, name, ns, src):
        self.root=root;self.name=name;self.ns=ns;self.src=src
        self.d=[];self.e=[];self.t=[];self.p=[];self.rows=[];self.checked=[]
        self.file=root/name;self.file.write_text(src)
    def span(self,txt,start=0):
        i=self.src.index(txt,start)
        return len(self.src[:i].encode()),len(self.src[:i+len(txt)].encode())
    def ty(self,name,pos=None,children=None):
        a,b=self.span(name) if pos is None else pos
        n=len(self.t);self.t.append(dict(id=n,kind="path",start=a,end=b,name=name,children=children or []));return n
    def expr(self,caller,kind,txt,pos,ty="",**kw):
        a,b=self.span(txt,pos)
        n=len(self.e);self.e.append(dict(id=n,kind=kind,start=a,end=b,**kw))
        if ty:self.row(caller,a,b,ty)
        return n
    def row(self,caller,a,b,ty,phase="typed",kind="expression_value",**kw):
        self.rows.append(dict(file=self.name,caller=f"{self.ns}.{caller}",body=f"{self.ns}.{caller}#cfg",
                              start=a,end=b,phase=phase,kind=kind,ty=ty,status="exact",**kw))
    def fn(self,name,argty,retty,expr,start,end,param=True):
        i=len(self.d);args=[]
        if param:
            a,b=self.span("x: u32",start)
            args=[dict(name="x",ty=argty,mode="view",start=a,end=b)]
        self.d.append(dict(id=i,kind="fn",name=name,ns=self.ns,start=start,end=end,
                           private_item=False,root=expr,ret=retty,params=args))
        self.checked.append(dict(caller=f"{self.ns}.{name}",loans=[],drops=[]))
    def write(self, reports):
        p=reports/self.name;p.mkdir()
        sp=p/"syntax.json";fp=p/"facts.json";h=digest(self.file.read_bytes())
        dump(sp,dict(version=1,file=self.name,source_sha256=h,source_bytes=len(self.src.encode()),
                     declarations=self.d,types=self.t,expressions=self.e,patterns=self.p))
        dump(fp,dict(version=1,schema=2,compiler_sha=PIN,source_file=self.name,source_sha256=h,
                     expressions=self.rows,checked_bodies=self.checked,calls=[]))
        return dict(relative=self.name,source=str(self.file),syntax=str(sp),facts=str(fp),
                    syntax_sha256=digest(sp.read_bytes()),facts_sha256=digest(fp.read_bytes()))

def scalar(report,name,op,k,body_pos,fn_start,fn_end,ty):
    x=report.expr(name,"path","x",body_pos,"u32",name="x")
    num=report.expr(name,"lit",str(k),body_pos,"u32",text=str(k))
    expression=report.expr(name,"binary",f"x {op} {k}",body_pos,"u32",text=op,children=[x,num])
    report.fn(name,ty,ty,expression,fn_start,fn_end)

with tempfile.TemporaryDirectory(prefix="heme-native-workspace-") as tmp:
    base=Path(tmp);root=base/"stage";root.mkdir();reports=base/"reports";reports.mkdir()
    (root/"package.blood").write_text('Package { name: "synthetic" }\n')
    (root/"package.lock").write_text("pinned\n")
    a=Report(root,"a.blood","alpha","namespace alpha;\npub fn calc(x: u32) -> u32 { x + 1 }\n")
    t=a.ty("u32");scalar(a,"calc","+",1,a.src.index("x + 1"),a.src.index("pub"),len(a.src)-1,t)
    b=Report(root,"b.blood","beta","namespace beta;\npub fn calc(x: u32) -> u32 { x * 2 }\npub fn total(x: u32) -> u32 { alpha.calc(x) + beta.calc(x) }\n")
    t=b.ty("u32");total_start=b.src.index("pub fn total")
    scalar(b,"calc","*",2,b.src.index("x * 2"),b.src.index("pub"),total_start-1,t)
    body=b.src.index("alpha.calc(x)")
    x1=b.expr("total","path","x",body+len("alpha.calc("),"u32",name="x")
    h1=b.expr("total","path","alpha.calc",body,name="alpha.calc")
    c1=b.expr("total","call","alpha.calc(x)",body,"u32",children=[h1,x1],modes=["view"])
    aa,bb=b.span("alpha.calc(x)",body);b.row("total",aa,bb,"u32",phase="checked",kind="call",callee="alpha.calc")
    second=b.src.index("beta.calc(x)",body)
    x2=b.expr("total","path","x",second+len("beta.calc("),"u32",name="x")
    h2=b.expr("total","path","beta.calc",second,name="beta.calc")
    c2=b.expr("total","call","beta.calc(x)",second,"u32",children=[h2,x2],modes=["view"])
    aa,bb=b.span("beta.calc(x)",second);b.row("total",aa,bb,"u32",phase="checked",kind="call",callee="beta.calc")
    expr=b.expr("total","binary","alpha.calc(x) + beta.calc(x)",body,"u32",text="+",children=[c1,c2])
    b.fn("total",t,t,expr,total_start,len(b.src)-1)
    # Deliberately reverse source-file order; merge must rebase expression IDs and spans.
    manifest=dict(version=1,workspace_root=str(root),workspace_sha256=workspace_hash(root),
                  exporter_sha256="1"*64,files=[b.write(reports),a.write(reports)])
    mf=base/"manifest.json"
    def run(label, doc, expected=0, target="beta.total"):
        dump(mf,doc);out=base/(label+".rs")
        proc=subprocess.run([native,"--manifest",str(mf),str(out),target],capture_output=True,text=True)
        print(f"{label}: exit={proc.returncode} {proc.stderr.strip()}")
        assert proc.returncode==expected,(proc.returncode,proc.stderr)
        if expected:assert not out.exists()
        return out
    out=run("valid-workspace",manifest)
    generated=out.read_text()
    assert "b2r_" in generated and "alpha__calc" in generated and "beta__calc" in generated
    harness=base/"harness.rs";harness.write_text(generated+'''
fn main(){
    assert_eq!(total(0),1);
    assert_eq!(total(5),16);
    assert_eq!(total(1000),3001);
}
''')
    subprocess.run([rustc,"--edition=2024","-O",str(harness),"-o",str(base/"harness")],check=True)
    subprocess.run([str(base/"harness")],check=True)
    split=copy.deepcopy(manifest)
    split["semantic_exporter_sha256"]="1"*64
    split["syntax_exporter_sha256"]="2"*64
    assert run("split-reader",split).read_bytes()==out.read_bytes()
    report=base/"split-audit.json";dump(mf,split)
    proc=subprocess.run([native,"--audit",str(mf),str(report),"beta.total"],capture_output=True,text=True)
    assert proc.returncode==0
    observed=json.loads(report.read_text())
    assert observed["semantic_exporter_sha256"]=="1"*64 and observed["syntax_exporter_sha256"]=="2"*64
    bad=copy.deepcopy(split);bad["semantic_exporter_sha256"]="3"*64
    run("split-semantic-mismatch",bad,2)
    bad=copy.deepcopy(split);bad["syntax_exporter_sha256"]="unverified"
    run("split-syntax-bad-digest",bad,2)
    run("ambiguous-short-root",manifest,1,target="calc")
    extra=root/"added.blood";extra.write_text("namespace added;")
    run("added-dependency",manifest,2);extra.unlink()
    # target is a valid source-directory name, not an automatic build-artifact exclusion.
    nested=root/"src"/"target";nested.mkdir(parents=True)
    extra=nested/"added.blood";extra.write_text("namespace added;")
    run("added-target-dir-source",manifest,2);extra.unlink()
    lock=root/"package.lock";lock.write_text("modified\n")
    run("changed-lock",manifest,2);lock.write_text("pinned\n")
    fp=Path(manifest["files"][0]["facts"]);raw=fp.read_bytes()
    fp.write_bytes(raw+b" ")
    run("report-tamper",manifest,2);fp.write_bytes(raw)
    corrupt=json.loads(raw);corrupt["expressions"][0]["body"]="other.calc#cfg"
    dump(fp,corrupt)
    modified=copy.deepcopy(manifest);modified["files"][0]["facts_sha256"]=digest(fp.read_bytes())
    run("body-mismatch",modified,2);fp.write_bytes(raw)
    corrupt=json.loads(raw)
    r=copy.deepcopy(next(r for r in corrupt["expressions"] if r["phase"]=="checked"))
    r["callee"]="beta.calc" if r["callee"]=="alpha.calc" else "alpha.calc"
    corrupt["expressions"].append(r)
    dump(fp,corrupt);modified=copy.deepcopy(manifest)
    modified["files"][0]["facts_sha256"]=digest(fp.read_bytes())
    run("conflicting-checked-call",modified,1);fp.write_bytes(raw)
    corrupt=json.loads(raw)
    # Suffix matching would admit this different canonical caller.
    for row in corrupt["checked_bodies"]:row["caller"]="different."+row["caller"]
    dump(fp,corrupt);modified=copy.deepcopy(manifest)
    modified["files"][0]["facts_sha256"]=digest(fp.read_bytes())
    run("caller-mismatch",modified,1);fp.write_bytes(raw)
    dup=copy.deepcopy(manifest);dup["files"].append(dup["files"][0])
    run("duplicate-file",dup,2)
    dump(mf,manifest)
    for target,expected in (("beta.total",0),("calc",1)):
        report=base/(target+".json")
        proc=subprocess.run([native,"--audit",str(mf),str(report),target],capture_output=True,text=True)
        assert proc.returncode==expected and report.exists(),proc.stderr
        data=json.loads(report.read_text())
        assert data["rust_verified"] is False and data["all_declarations"]==3 and data["source_files"]==2
        if expected:assert not data["emission_ok"] and data["diagnostics"]
        else:assert data["emission_ok"] and len(data["emitted"])==3 and not data["diagnostics"]
    whole=base/"all.json"
    proc=subprocess.run([native,"--audit",str(mf),str(whole)],capture_output=True,text=True)
    assert proc.returncode==0
    data=json.loads(whole.read_text());assert len(data["requested_roots"])==3 and len(data["selected"])==3
    print("Audit: PASS (selected/all roots and error reports, never marked Rust verified)")
    print("Workspace smoke: PASS (synthetic schema, actual native binary, unedited optimized Rust).")
