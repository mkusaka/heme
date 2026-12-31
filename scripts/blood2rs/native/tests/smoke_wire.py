#!/usr/bin/env python3
"""Protocol smoke only: fabricated structural JSON never substitutes for real compiler tests."""
import copy
import hashlib
import json
import pathlib
import subprocess
import sys
import tempfile

native, rustc = (str(pathlib.Path(x).resolve()) for x in sys.argv[1:3])

# A tiny explicit fixture covers the emitter wire alone. These facts are artificial,
# not evidence of a successful Blood check; smoke_real.sh is a separate requirement.
src = 'namespace sample;\npub fn sum(a: u32, b: u32) -> u32 { a + b }\n'
digest = hashlib.sha256(src.encode()).hexdigest()
a, b = src.index('a + b'), src.index('a + b') + 4
typ = src.index('u32')
types = [dict(id=0, kind="path", start=typ, end=typ+3, name="u32")]
es = [
    dict(id=0, kind="path", start=a, end=a+1, name="a"),
    dict(id=1, kind="path", start=b, end=b+1, name="b"),
    dict(id=2, kind="binary", start=a, end=b+1, text="+", children=[0,1]),
]
decl = dict(id=0, kind="fn", name="sum", ns="sample", start=src.index("pub"), end=len(src)-1,
            private_item=False, root=2, ret=0,
            params=[dict(name="a",ty=0,mode="view",start=src.index("a:"),end=src.index("a:")+6),
                    dict(name="b",ty=0,mode="view",start=src.index("b:"),end=src.index("b:")+6)])
syntax = dict(version=1,file="sample.blood",source_sha256=digest,source_bytes=len(src),
              declarations=[decl],expressions=es,types=types,patterns=[])
facts = dict(version=1,schema=2,compiler_sha="c3b7430d145ebedb7248e0b92a86780d14c8c211",
             source_file="sample.blood",source_sha256=digest,
             calls=[], checked_bodies=[{"caller":"sample.sum","loans":[],"drops":[]}],
             expressions=[dict(file="sample.blood",caller="sample.sum",start=e["start"],end=e["end"],
                               phase="typed",body="sample.sum#cfg",kind="expression_value",ty="u32",status="exact") for e in es])
with tempfile.TemporaryDirectory(prefix="heme-native-wire-") as d:
    d = pathlib.Path(d)
    source, surface, semantic = (d / x for x in ("sample.blood","syntax.json","facts.json"))
    source.write_text(src)
    def run(label, s, f, root="sum", expected=0, out=None):
        surface.write_text(json.dumps(s))
        semantic.write_text(json.dumps(f))
        out = out or d / (label + ".rs")
        p = subprocess.run([native,str(source),str(surface),str(semantic),str(out),root],
                           capture_output=True,text=True)
        print(f"{label}: exit={p.returncode} {p.stderr.strip()}")
        assert p.returncode == expected, (p.returncode,p.stderr)
        if expected:
            assert not out.exists() or label=="existing"
        return out
    out = run("positive",syntax,facts)
    assert ".checked_add(" in out.read_text()
    # Test the actual generated Rust, not a separately hand-written model.
    harness = d / "probe.rs"
    harness.write_text(out.read_text()+'''
fn main() {
    assert_eq!(sum(0,0),0);
    assert_eq!(sum(100,23),123);
    assert_eq!(sum(u32::MAX-1,1),u32::MAX);
    assert!(std::panic::catch_unwind(||sum(u32::MAX,1)).is_err());
}
''')
    subprocess.run([rustc,"--edition=2024","-O",str(harness),"-o",str(d/"probe")],check=True)
    subprocess.run([str(d/"probe")],check=True,capture_output=True)
    before = out.read_bytes()
    run("existing",syntax,facts,expected=2,out=out)
    assert out.read_bytes()==before
    corrupt = copy.deepcopy(facts)
    corrupt["source_sha256"] = "0"*64
    run("wrong-hash",syntax,corrupt,expected=2)
    corrupt = copy.deepcopy(facts); corrupt["compiler_sha"]="0"*40
    run("wrong-compiler",syntax,corrupt,expected=2)
    corrupt = copy.deepcopy(facts); corrupt["source_file"]="other.blood"
    run("wrong-file",syntax,corrupt,expected=2)
    corrupt = copy.deepcopy(facts); corrupt["expressions"][0]["end"]=len(src)+1
    run("wrong-span",syntax,corrupt,expected=2)
    corrupt = copy.deepcopy(facts); corrupt["checked_bodies"]=[]
    run("unchecked",syntax,corrupt,expected=2)
    corrupt = copy.deepcopy(syntax); corrupt["expressions"][2]["kind"]="unsupported"
    run("unsupported",corrupt,facts,expected=1)
    corrupt = copy.deepcopy(syntax); corrupt["expressions"][2]["id"]=1
    run("bad-arena-id",corrupt,facts,expected=2)
    corrupt = copy.deepcopy(facts);row=copy.deepcopy(corrupt["expressions"][2]);row["ty"]="u64"
    corrupt["expressions"].append(row)
    run("conflicting-typed-source-value",syntax,corrupt,expected=1)
    run("unknown-root",syntax,facts,root="not_a_function",expected=1)
    utf=src+"// café\n";source.write_text(utf)
    us=copy.deepcopy(syntax);uf=copy.deepcopy(facts)
    for doc in (us,uf):doc["source_sha256"]=hashlib.sha256(utf.encode()).hexdigest()
    us["source_bytes"]=len(utf.encode())
    mid=utf.encode().index("é".encode())+1
    uf["expressions"][0]["start"]=mid;uf["expressions"][0]["end"]=mid+1
    run("non-boundary-fact-span",us,uf,expected=2)
    print("Protocol smoke: PASS (synthetic schema, actual native binary and generated optimized Rust).")
