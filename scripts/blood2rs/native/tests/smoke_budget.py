#!/usr/bin/env python3
"""Synthetic projection receipts, actual generated Rust allocation instrumentation.

This fixture distinguishes a working test allocator/guard from a silently
dropped attribute. The real checked Spring sources are a separate test.
"""
import copy,hashlib,json,re,subprocess,sys,tempfile
from pathlib import Path
native,rustc,runtime=map(lambda p:Path(p).resolve(),sys.argv[1:4])
source="namespace demo\n"
decls=[];types=[];exprs=[];rows=[];checked=[]
def add_type(text,a,b,children=()):
    ident=len(types);types.append(dict(id=ident,kind="path",name=text,start=a,end=b,children=list(children)));return ident
def add_expr(kind,a,b,caller,ty=None,**fields):
    ident=len(exprs);exprs.append(dict(id=ident,kind=kind,start=a,end=b,**fields))
    if ty is not None:rows.append(dict(file="budget.blood",caller=caller,body=caller+"#cfg",start=a,end=b,phase="typed",kind="expression_value",status="exact",ty=ty))
    return ident
for name,limit,ret,body in [("cheap",0,"u64","7"),("one_allocation",1,"Vec<u64>","[1u64, 2u64, 3u64]"),("too_many",0,"Vec<u64>","[1u64, 2u64, 3u64]")]:
    start=len(source);caller="demo."+name
    header=f"@budget(max_heap_allocs: {limit})\npub fn {name}() -> {ret} "
    line=header+"{ "+body+" }\n";source+=line
    off=start+header.index(str(limit),header.index(":")+1)
    budget_arg=add_expr("lit",off,off+len(str(limit)),caller,text=str(limit))
    ret_at=start+header.index(ret)
    if ret=="u64":tid=add_type(ret,ret_at,ret_at+3)
    else:
        inner=add_type("u64",ret_at+4,ret_at+7)
        tid=add_type("Vec",ret_at,ret_at+len(ret),[inner])
    brace=start+len(header);at=brace+2;end=at+len(body)
    if ret=="u64":value=add_expr("lit",at,end,caller,"u64",text=body)
    else:
        vals=[]
        for m in re.finditer(r"\d+u64",body):
            vals.append(add_expr("lit",at+m.start(),at+m.end(),caller,"u64",text=m.group()))
        value=add_expr("list",at,end,caller,"std.Vec<u64>",children=vals)
    block=add_expr("block",brace,end+2,caller,ret,tail=value)
    decls.append(dict(id=len(decls),kind="fn",name=name,ns="demo",canonical=caller,start=start,end=end+2,private_item=False,root=block,ret=tid,attrs=["budget"],budget_args=[dict(key="max_heap_allocs",value=budget_arg)],params=[]))
    checked.append(dict(caller=caller,loans=[],drops=[]))
digest=hashlib.sha256(source.encode()).hexdigest()
syntax=dict(version=1,file="budget.blood",source_sha256=digest,source_bytes=len(source),declarations=decls,expressions=exprs,patterns=[],types=types)
facts=dict(version=1,schema=2,compiler_sha="c3b7430d145ebedb7248e0b92a86780d14c8c211",source_file="budget.blood",source_sha256=digest,expressions=rows,calls=[],checked_bodies=checked)
rlibs=list(runtime.rglob("libheme_rt-*.rlib"));assert len(rlibs)==1,rlibs
depdirs=sorted({str(p.parent) for p in runtime.rglob("*.rlib")})
args=["--extern","heme_rt="+str(rlibs[0])]
for p in depdirs:args+=["-L","dependency="+p]
with tempfile.TemporaryDirectory(prefix="heme-native-budget-") as td:
    p=Path(td);src=p/"budget.blood";src.write_text(source);syn=p/"syntax.json";fa=p/"facts.json";fa.write_text(json.dumps(facts))
    def emit(tag,doc,expected):
        syn.write_text(json.dumps(doc));dest=p/(tag+".rs")
        proc=subprocess.run([str(native),str(src),str(syn),str(fa),str(dest),"demo.cheap","demo.one_allocation","demo.too_many"],text=True,capture_output=True)
        print(tag,proc.returncode,proc.stderr.strip(),flush=True)
        assert proc.returncode==expected
        if expected:assert not dest.exists()
        return dest
    out=emit("guards",syntax,0);generated=out.read_bytes()
    assert generated.count(b"#[global_allocator]")==1
    assert generated.count(b"::heme_rt::testing::AllocBudget::new(0u64)")==2
    assert generated.count(b"::heme_rt::testing::AllocBudget::new(1u64)")==1
    # Production mode strips the test-only allocator and guards, here even
    # compiling without an external runtime demonstrates that separation.
    subprocess.run([str(rustc),"--edition=2024","-O","--crate-type=lib",str(out),"-o",str(p/"production.rlib")],check=True)
    probe=p/"probe.rs"
    probe.write_bytes(generated+b"""
#[test]
fn positive_budget_control() {
    let before=::heme_rt::testing::heap_allocs();
    assert_eq!(cheap(),7);
    assert_eq!(::heme_rt::testing::heap_allocs(),before);
    let a=std::hint::black_box(one_allocation());
    assert_eq!(a.len(),3);
    assert_eq!(::heme_rt::testing::heap_allocs()-before,1);
}
#[test]
fn negative_budget_control() {
    let a=std::hint::black_box(too_many());
    assert_eq!(a.len(),3);
}
""")
    assert probe.read_bytes().startswith(generated)
    subprocess.run([str(rustc),"--edition=2024","-O","--test",*args,str(probe),"-o",str(p/"tests")],check=True)
    okay=subprocess.run([str(p/"tests"),"--exact","positive_budget_control","--test-threads=1"],text=True,capture_output=True)
    print(okay.stdout,okay.stderr,flush=True);assert okay.returncode==0 and "1 passed" in okay.stdout
    violation=subprocess.run([str(p/"tests"),"--exact","negative_budget_control","--test-threads=1"],text=True,capture_output=True)
    print(violation.stdout,violation.stderr,flush=True)
    assert violation.returncode!=0 and "1 allocations, at most 0 allowed" in violation.stdout+violation.stderr
    for label,mutate in [
        ("old-unprojected-budget",lambda d:d["declarations"][0].update(budget_args=[])),
        ("wrong-budget-key",lambda d:d["declarations"][0]["budget_args"][0].update(key="max_steps")),
        ("duplicate-budget-attribute",lambda d:d["declarations"][0]["attrs"].append("budget")),
        ("wrong-header-node",lambda d:d["declarations"][0]["budget_args"][0].update(value=d["declarations"][0]["root"])),
        ("unsupported-runtime-key",lambda d:d["declarations"][0]["budget_args"].append(dict(key="runtime",value=0))),
    ]:
        invalid=copy.deepcopy(syntax);mutate(invalid);emit(label,invalid,1)
    invalid=copy.deepcopy(syntax);invalid["declarations"][0]["budget_args"][0]["value"]=2**64-1
    emit("per-file-budget-id-out-of-arena",invalid,2)
    invalid=copy.deepcopy(syntax);invalid["declarations"][0]["budget_args"][0]["value"]=invalid["declarations"][1]["budget_args"][0]["value"]
    emit("per-file-budget-id-other-decl",invalid,2)
    print("Allocation control: production compiles without guard; actual optimized Rust positive alloc=0/1 passes, zero-limit violating alloc=1 fails, seven malformed/unknown projection refusals. Synthetic wire only.")
