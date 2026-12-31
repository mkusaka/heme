#!/usr/bin/env python3
"""Actual pinned parser AST, synthetic checked rows, real optimized Rust.

Focused generic rule regression, not a real Matcher conversion claim.
The actual unchanged Matcher workspace uses separate real checked facts.
"""
import hashlib,json,re,subprocess,sys,tempfile
from pathlib import Path
native,rustc,parser,runtime=map(lambda p:Path(p).resolve(),sys.argv[1:5])
source=r"""namespace demo;
@derive(Eq, Copy)
pub enum K { A, B }
@derive(Copy)
pub struct R { pub kind: K = K.A, pub n: u64 = 7 }
pub fn defaulted() -> R { R {} }
pub fn update(r: R) -> R { R { n: 3, ..r } }
pub fn same(a: str, b: str) -> bool { a == b }
pub fn choose(o: Option<u64>, fallback: u64) -> u64 {
    if o is .Some(n) { n } else { fallback }
}
pub fn for_check(n: u64) -> bool {
    for i: u64 in 0..n { if i == 3 { break false } } else { true }
}
pub fn while_unit(n: u64) -> u64 {
    let i: u64 = 0;
    while i < n { if i == 3 { break () }; i = i + 1 };
    i
}
pub fn while_tail(n: u64) -> u64 {
    let i: u64 = 0;
    while i < n {
        let k = i;
        if k < n { i = i + 1 }
    };
    i
}
pub fn array_copy(n: i32) -> i32 {
    let a: [i32; 4] = [0; 4];
    for i: u64 in 0..4 { a[i] = n };
    a[2]
}
pub fn ord(a: u64, b: u64) -> u64 {
    std.num.max(std.num.min(a, b), std.num.clamp(a, 1, 5))
}
pub fn text_search(hay: str, needle: str) -> Option<u64> {
    std.text.find_sub_in(hay, 0, hay.len(), needle)
}
pub fn text_lower(s: str) -> str { std.text.lower(s) }
pub fn slash() -> u8 { '\\' }
"""
rlibs=list(runtime.rglob("libheme_rt-*.rlib"));assert len(rlibs)==1
args=["--extern","heme_rt="+str(rlibs[0])]
for p in sorted({str(p.parent) for p in runtime.rglob("*.rlib")}):args+=["-L","dependency="+p]
with tempfile.TemporaryDirectory(prefix="heme-native-matcher-rules-") as td:
    p=Path(td);src=p/"rules.blood";src.write_text(source);sy=p/"syntax.json";fa=p/"facts.json"
    raw=subprocess.check_output([str(parser),str(src),"rules.blood"])
    sy.write_bytes(raw);s=json.loads(raw);assert s['source_sha256']==hashlib.sha256(src.read_bytes()).hexdigest()
    decls={d["name"]:d for d in s["declarations"]}
    exprs=s["expressions"]
    assert not any(e["kind"]=="unsupported" for e in exprs)
    rows=[];references=[]
    def typed(e,who,t,kind="expression_value",**kw):
        rows.append(dict(file="rules.blood",caller=who,body=who+"#cfg",start=e["start"],end=e["end"],phase="typed",kind=kind,status="exact",ty=t,**kw))
    def call(e,who,symbol,types,result,intrinsic=None):
        typed(e,who,result)
        row=dict(file="rules.blood",caller=who,body=who+"#cfg",start=e["start"],end=e["end"],phase="checked",kind="intrinsic" if intrinsic else "call",status="exact",ty=result,args=[dict(ty=t,mode="view") for t in types],callee=symbol)
        if intrinsic:row["intrinsic"]=intrinsic
        rows.append(row)
    for e in exprs:
        owners=[name for name,d in decls.items() if d["kind"]=="fn" and d["start"]<=e["start"]<e["end"]<=d["end"]]
        if len(owners)!=1:continue
        name=owners[0];who="demo."+name
        if e["kind"]=="dotcall":
            n=e["name"]
            if name=="ord" and n in ("min","max"):
                # Model the pinned actual compiler min/max rewrite: no call
                # operation remains, but exact checked comparison and typed
                # source result plus the resolved Std slot anchor remain.
                typed(e,who,"u64")
                rows.append(dict(file="rules.blood",caller=who,body=who+"#cfg",start=e["start"],end=e["end"],phase="checked",kind="binary",status="exact",ty="bool",operator="Lt" if n=="min" else "Gt",args=[dict(ty="u64"),dict(ty="u64")]))
                symbol="std.num."+n
                anchor=dict(caller=who,name=symbol,kind="fn",provenance="typed_slot",slot=10 if n=="min" else 11,file="std/core.blood",start=2177 if n=="min" else 2812,end=2810 if n=="min" else 3408,status="item_anchor")
                if anchor not in references:references.append(anchor)
            elif name=="ord" and n=="clamp":
                call(e,who,"std.num.clamp",["u64"]*3,"u64")
            elif name=="text_search" and n=="len":call(e,who,"std.text.len",["str"],"u64","str_len")
            elif name=="text_search" and n=="find_sub_in":call(e,who,"std.text.find_sub_in",["str","u64","u64","str"],"std.Option<u64>")
            elif name=="text_lower" and n=="lower":call(e,who,"std.text.lower",["str"],"str")
        elif name=="while_unit" and e["kind"]=="while":
            for expr_id,value_id,ty in [(10,30,"()"),(11,29,"!"),(50,28,"!"),(51,26,"()")]:
                typed(e,who,ty,expr_id=expr_id,value_id=value_id,value_body=0)
            rows.append(dict(file="rules.blood",caller=who,body=who+"#cfg",start=e["start"],end=e["end"],phase="checked",kind="literal",status="exact",ty="()",expr_id=51))
            rows.append(dict(file="rules.blood",caller=who,body=who+"#cfg",start=e["start"],end=e["end"],phase="checked",kind="fill",status="non_value",expr_id=50))
        elif name=="while_tail" and e["kind"]=="if":
            # Exact compiler synthetic Block/Recur alias the same Never
            # value; the source no-else If and its unit arm have distinct
            # values at the same source span.
            for expr_id,value_id,ty in [(10,40,"!"),(11,38,"()"),(50,37,"()"),(51,40,"!")]:
                typed(e,who,ty,expr_id=expr_id,value_id=value_id,value_body=0)
            for kind,status,ty,expr_id in [("literal","exact","()",50),("fill","non_value",None,50),("read","exact","()",51)]:
                rows.append(dict(file="rules.blood",caller=who,body=who+"#cfg",start=e["start"],end=e["end"],phase="checked",kind=kind,status=status,ty=ty,expr_id=expr_id))
        elif name=="slash" and e["kind"]=="lit":
            typed(e,who,"u8","literal",literal_bits=92)
    checked=[dict(caller="demo."+d["name"],loans=[],drops=[]) for d in decls.values() if d["kind"]=="fn"]
    facts=dict(version=1,schema=2,compiler_sha="c3b7430d145ebedb7248e0b92a86780d14c8c211",source_file="rules.blood",source_sha256=s["source_sha256"],expressions=rows,calls=[],references=references,checked_bodies=checked)
    fa.write_text(json.dumps(facts));out=p/"out.rs"
    roots=["demo."+name for name in decls]
    proc=subprocess.run([str(native),str(src),str(sy),str(fa),str(out),*roots],capture_output=True,text=True)
    print("emit",proc.returncode,proc.stderr,flush=True);assert proc.returncode==0
    generated=out.read_bytes()
    probe=p/"probe.rs";probe.write_bytes(generated+b"""
#[cfg(test)]
#[global_allocator]
static SMOKE_COUNTER: ::heme_rt::testing::Counting = ::heme_rt::testing::Counting;
#[test]
fn generic_matcher_rules() {
    let d=defaulted();
    assert!(d.kind==K::A);assert_eq!(d.n,7);
    let changed=update(d);assert!(changed.kind==K::A);assert_eq!(changed.n,3);
    assert_eq!(choose(Some(11),9),11);assert_eq!(choose(None,9),9);
    assert!(for_check(3));assert!(!for_check(4));assert!(for_check(0));
    assert_eq!(while_unit(2),2);assert_eq!(while_unit(10),3);assert_eq!(while_tail(7),7);
    assert_eq!(ord(7,2),5);assert_eq!(slash(),92);assert_eq!(array_copy(12),12);
    assert_eq!(text_lower("\xc4\xb0\xce\xa3\xc3\x84BC"),"i\xcf\x83\xc3\xa4bc");
    let before=::heme_rt::testing::heap_allocs();
    let _budget=::heme_rt::testing::AllocBudget::new(0);
    assert!(same("\xc3\xa9","\xc3\xa9"));assert!(!same("A","a"));
    assert_eq!(text_search("\xc3\xa9x","x"),Some(2));
    assert_eq!(text_search("abc",""),Some(0));
    assert_eq!(text_search("abc","z"),None);
    assert_eq!(::heme_rt::testing::heap_allocs(),before);
}
""")
    assert probe.read_bytes().startswith(generated)
    subprocess.run([str(rustc),"--edition=2024","-O","--test",*args,str(probe),"-o",str(p/"test")],check=True)
    result=subprocess.run([str(p/"test")],check=True,text=True,capture_output=True)
    print(result.stdout,flush=True)
    for tag,change in [
        ("missing-folded-slot-anchor",lambda f:f.update(references=[a for a in f["references"] if a["name"]!="std.num.min"])),
        ("wrong-folded-comparison",lambda f:next(a for a in f["expressions"] if a.get("operator")=="Lt").update(operator="Gt")),
        ("wrong-std-anchor",lambda f:next(a for a in f["references"] if a["name"]=="std.num.min").update(end=2809)),
    ]:
        invalid=json.loads(json.dumps(facts));change(invalid);fa.write_text(json.dumps(invalid));dest=p/(tag+".rs")
        result=subprocess.run([str(native),str(src),str(sy),str(fa),str(dest),"demo.ord"],capture_output=True,text=True)
        print(tag,result.returncode,result.stderr,flush=True);assert result.returncode==1 and not dest.exists()
    for tag,change in [
        ("wrong-while-value",lambda f:next(a for a in f["expressions"] if a.get("expr_id")==11).update(ty="i64")),
        ("missing-while-break",lambda f:f.update(expressions=[a for a in f["expressions"] if a.get("kind")!="fill" or a.get("expr_id")!=50])),
        ("wrong-while-body",lambda f:next(a for a in f["expressions"] if a.get("expr_id")==11).update(value_body=1)),
    ]:
        invalid=json.loads(json.dumps(facts));change(invalid);fa.write_text(json.dumps(invalid));dest=p/(tag+".rs")
        result=subprocess.run([str(native),str(src),str(sy),str(fa),str(dest),"demo.while_unit"],capture_output=True,text=True)
        print(tag,result.returncode,result.stderr,flush=True);assert result.returncode==1 and not dest.exists()
    for tag,change in [
        ("wrong-while-tail-never-value",lambda f:next(a for a in f["expressions"] if a.get("caller")=="demo.while_tail" and a.get("kind")=="expression_value" and a.get("expr_id")==51).update(value_id=41)),
        ("missing-while-tail-read",lambda f:f.update(expressions=[a for a in f["expressions"] if not(a.get("caller")=="demo.while_tail" and a.get("kind")=="read")])),
    ]:
        invalid=json.loads(json.dumps(facts));change(invalid);fa.write_text(json.dumps(invalid));dest=p/(tag+".rs")
        result=subprocess.run([str(native),str(src),str(sy),str(fa),str(dest),"demo.while_tail"],capture_output=True,text=True)
        print(tag,result.returncode,result.stderr,flush=True);assert result.returncode==1 and not dest.exists()
    print("Actual pinned parser AST, synthetic checked rows: defaults/update/if-let/value-for/unit-break/integer-order/byte and pinned text semantics pass; borrowed comparisons and byte-search zero counted allocations; three exact folded-order and five while-lowering negative controls refused.")
