#!/usr/bin/env python3
"""Same canonical file-private identities, synthetic evidence and actual Rust execution."""
import copy,hashlib,json,re,subprocess,sys,tempfile
from pathlib import Path
native,rustc=map(lambda x:str(Path(x).resolve()),sys.argv[1:3])
PIN="c3b7430d145ebedb7248e0b92a86780d14c8c211"
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def dump(p,v):p.write_text(json.dumps(v,sort_keys=True,separators=(",",":")))
def report(root,out,file,fun,op,num,include_helper=True):
    src="namespace demo\n"
    if include_helper:src+=f"priv fn helper(x: u32) -> u32 {{ x {op} {num} }}\n"
    src+=f"pub fn {fun}(x: u32) -> u32 {{ helper(x) }}\n"
    f=root/file;f.write_text(src)
    def span(text,start=0):
        a=src.index(text,start);return a,a+len(text)
    E=[];R=[];D=[]
    def expr(caller,kind,txt,start,res="",**fields):
        a,b=span(txt,start);i=len(E);E.append(dict(id=i,kind=kind,start=a,end=b,**fields))
        if res:R.append(dict(file=file,caller="demo."+caller,body="demo."+caller+"#cfg",start=a,end=b,phase="typed",kind="expression_value",status="exact",ty=res))
        return i
    def decl(name,private,rootid):
        a=src.index(("priv" if private else "pub")+" fn "+name);b=src.index("\n",a)
        x,y=span("x: u32",a)
        D.append(dict(id=len(D),kind="fn",name=name,ns="demo",canonical="demo."+name,start=a,end=b,private_item=private,root=rootid,ret=0,
                      # Deliberate bogus supplied origin must be overwritten by verified source.
                      origin_file="not-the-real-file.blood", params=[dict(name="x",ty=0,mode="view",start=x,end=y)]))
    a,b=span("u32");T=[dict(id=0,kind="path",name="u32",start=a,end=b)]
    if include_helper:
        pos=src.index(f"x {op} {num}")
        x=expr("helper","path","x",pos,"u32",name="x")
        n=expr("helper","lit",str(num),pos,"u32",text=str(num))
        rootid=expr("helper","binary",f"x {op} {num}",pos,"u32",text=op,children=[x,n])
        decl("helper",True,rootid)
    pos=src.index("helper(x)")
    callee=expr(fun,"path","helper",pos,name="helper")
    x=expr(fun,"path","x",pos+7,"u32",name="x")
    call=expr(fun,"call","helper(x)",pos,"u32",children=[callee,x],modes=["view"])
    a,b=span("helper(x)",pos)
    R.append(dict(file=file,caller="demo."+fun,body="demo."+fun+"#cfg",start=a,end=b,phase="checked",kind="call",status="exact",ty="u32",callee="demo.helper"))
    decl(fun,False,call)
    d=out/file;d.mkdir()
    sp=d/"syntax.json";fp=d/"facts.json";digest=sha(f)
    dump(sp,dict(version=1,file=file,source_sha256=digest,source_bytes=len(src),declarations=D,types=T,patterns=[],expressions=E))
    dump(fp,dict(version=1,schema=2,compiler_sha=PIN,source_file=file,source_sha256=digest,expressions=R,calls=[],checked_bodies=([dict(caller="demo.helper",loans=[],drops=[])] if include_helper else [])+[dict(caller="demo."+fun,loans=[],drops=[])]))
    return dict(source=str(f),relative=file,syntax=str(sp),facts=str(fp),syntax_sha256=sha(sp),facts_sha256=sha(fp))
with tempfile.TemporaryDirectory(prefix="heme-file-private-") as td:
    p=Path(td);root=p/"src";root.mkdir();out=p/"reports";out.mkdir()
    a=report(root,out,"a.blood","first","+",1)
    b=report(root,out,"b.blood","second","*",2)
    hashes={f.relative_to(root).as_posix():sha(f) for f in root.glob("*.blood")}
    manifest=dict(version=1,workspace_root=str(root),workspace_sha256=hashlib.sha256(json.dumps(hashes,sort_keys=True,separators=(",",":")).encode()).hexdigest(),
                  exporter_sha256="1"*64,files=[a,b])
    m=p/"manifest.json"
    def run(label,doc,roots,rc):
        dump(m,doc);f=p/(label+".rs")
        proc=subprocess.run([native,"--manifest",str(m),str(f),*roots],capture_output=True,text=True)
        print(label,proc.returncode,proc.stderr.strip())
        assert proc.returncode==rc
        if rc:assert not f.exists()
        return f
    generated=run("both",manifest,["demo.first","demo.second"],0)
    harness=p/"probe.rs"
    harness.write_bytes(generated.read_bytes()+b"\nfn main(){assert_eq!(first(10),11);assert_eq!(second(10),20);}\n")
    subprocess.run([rustc,"--edition=2024","-O",str(harness),"-o",str(p/"probe")],check=True)
    subprocess.run([str(p/"probe")],check=True)
    rootfile=run("one",manifest,["a.blood::demo.helper"],0)
    names=re.findall(r"fn (\w+)\(",rootfile.read_text())
    assert len(names)==1
    run("ambiguous-private",manifest,["demo.helper"],1)
    fp=Path(b["facts"]);old=fp.read_bytes();changed=json.loads(old)
    changed["checked_bodies"]=[x for x in changed["checked_bodies"] if x["caller"]!="demo.helper"]
    dump(fp,changed);bad=copy.deepcopy(manifest);bad["files"][1]["facts_sha256"]=sha(fp)
    run("other-file-body-does-not-authorize",bad,["demo.second"],1)
    fp.write_bytes(old)
    # No same-file private declaration in the projection. Even a checked
    # display label cannot authorize using the sole other-file private.
    ap=Path(a["syntax"]);original_surface=ap.read_bytes()
    fpa=Path(a["facts"]);original_facts=fpa.read_bytes()
    missing_surface=json.loads(original_surface)
    missing_surface["declarations"]=missing_surface["declarations"][1:]
    missing_surface["declarations"][0]["id"]=0
    dump(ap,missing_surface)
    missing_facts=json.loads(original_facts)
    missing_facts["checked_bodies"]=[x for x in missing_facts["checked_bodies"] if x["caller"]!="demo.helper"]
    dump(fpa,missing_facts)
    bad=copy.deepcopy(manifest);bad["files"][0]["syntax_sha256"]=sha(ap);bad["files"][0]["facts_sha256"]=sha(fpa)
    run("no-cross-file-private-fallback",bad,["demo.first"],1)
    ap.write_bytes(original_surface);fpa.write_bytes(original_facts)
    dump(m,manifest);audit=p/"audit.json"
    proc=subprocess.run([native,"--audit",str(m),str(audit)],capture_output=True,text=True)
    assert proc.returncode==0,proc.stderr
    result=json.loads(audit.read_text())
    assert set(result["selected"])=={"demo.first","demo.second","a.blood::demo.helper","b.blood::demo.helper"}
    # An invalid duplicate public canonical key must be refused, not arbitrarily selected.
    bad=copy.deepcopy(manifest)
    for row in bad["files"]:
        sp=Path(row["syntax"]);doc=json.loads(sp.read_text())
        doc["declarations"][0]["private_item"]=False;dump(sp,doc);row["syntax_sha256"]=sha(sp)
    run("duplicate-public",bad,["demo.first"],1)
    # Actual Blood permits checked unqualified sibling private references in
    # the same package. The converter only trusts a checked slot plus the exact
    # compiler item anchor, not a unique other-file display label.
    root2=p/"src2";root2.mkdir();out2=p/"reports2";out2.mkdir()
    provider=report(root2,out2,"owner.blood","second","*",2)
    consumer=report(root2,out2,"consumer.blood","third","*",2,include_helper=False)
    hashes2={f.relative_to(root2).as_posix():sha(f) for f in root2.glob("*.blood")}
    sibling=dict(version=1,workspace_root=str(root2),workspace_sha256=hashlib.sha256(json.dumps(hashes2,sort_keys=True,separators=(",",":")).encode()).hexdigest(),exporter_sha256="1"*64,files=[provider,consumer])
    run("sibling-missing-checked-anchor",sibling,["demo.third"],1)
    caller_facts=Path(consumer["facts"]);doc=json.loads(caller_facts.read_text())
    for row in doc["expressions"]:
        if row["caller"]=="demo.third" and row["phase"]=="checked" and row["kind"]=="call":
            row["callee_kind"]="slot";row["slot"]=0
    target_decl=json.loads(Path(provider["syntax"]).read_text())["declarations"][0]
    anchor=dict(caller="demo.third",name="demo.helper",kind="fn",provenance="typed_slot",slot=0,file="owner.blood",start=target_decl["start"],end=target_decl["end"],status="item_anchor")
    doc["references"]=[anchor]
    dump(caller_facts,doc);sibling["files"][1]["facts_sha256"]=sha(caller_facts)
    out=run("sibling-exact-checked-anchor",sibling,["demo.third"],0)
    probe=p/"sibling-probe.rs";probe.write_bytes(out.read_bytes()+b"\nfn main(){assert_eq!(third(10),20);}\n")
    subprocess.run([rustc,"--edition=2024","-O",str(probe),"-o",str(p/"sibling-probe")],check=True)
    subprocess.run([str(p/"sibling-probe")],check=True)
    wrong=copy.deepcopy(doc);wrong["references"][0]["end"]-=1
    dump(caller_facts,wrong);sibling["files"][1]["facts_sha256"]=sha(caller_facts)
    run("sibling-target-span-mismatch",sibling,["demo.third"],1)
    wrong=copy.deepcopy(doc);wrong["references"].append(dict(anchor,file="elsewhere.blood"))
    dump(caller_facts,wrong);sibling["files"][1]["facts_sha256"]=sha(caller_facts)
    run("sibling-conflicting-target-anchors",sibling,["demo.third"],1)
    print("Private file smoke: PASS, exact checked sibling anchor, distinct same-file bodies, explicit roots and ambiguity/public/body/anchor rejection; actual Rust execution with synthetic wire.")
