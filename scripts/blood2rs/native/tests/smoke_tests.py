#!/usr/bin/env python3
"""Synthetic test-item wire: exact free-form test title, actual Rust test harness."""
import copy,hashlib,json,subprocess,sys,tempfile
from pathlib import Path
native,rustc=map(lambda p:str(Path(p).resolve()),sys.argv[1:3])
source='''namespace demo
test "assertions with spaces!" { assert true }
'''
name="assertions with spaces!";who="demo."+name
a=source.index("true");b=a+4;c=source.index("assert ");d=b
st=source.index('test "');en=source.index("}",d)+1
exprs=[dict(id=0,kind="lit",text="true",start=a,end=b),
       dict(id=1,kind="assert",children=[0],start=c,end=d)]
decl=dict(id=0,kind="test",name=name,ns="demo",canonical=who,start=st,end=en,private_item=False,root=1,params=[])
digest=hashlib.sha256(source.encode()).hexdigest()
syntax=dict(version=1,file="test.blood",source_sha256=digest,source_bytes=len(source),declarations=[decl],expressions=exprs,patterns=[],types=[])
facts=dict(version=1,schema=2,compiler_sha="c3b7430d145ebedb7248e0b92a86780d14c8c211",source_file="test.blood",source_sha256=digest,
           expressions=[dict(file="test.blood",caller=who,body=who+"#cfg",start=a,end=b,phase="typed",kind="expression_value",status="exact",ty="bool"),
                        dict(file="test.blood",caller=who,body=who+"#cfg",start=c,end=d,phase="typed",kind="expression_value",status="exact",ty="()")],calls=[],
           checked_bodies=[dict(caller=who,loans=[],drops=[])])
if "--source" in sys.argv: Path(sys.argv[-1]).write_text(source);sys.exit()
with tempfile.TemporaryDirectory(prefix="heme-native-tests-") as td:
    p=Path(td);src=p/"test.blood";src.write_text(source);sy=p/"syntax.json";fa=p/"facts.json"
    def run(tag,s,f,expected):
        sy.write_text(json.dumps(s));fa.write_text(json.dumps(f));out=p/(tag+".rs")
        proc=subprocess.run([native,str(src),str(sy),str(fa),str(out),who],text=True,capture_output=True)
        print(tag,proc.returncode,proc.stderr.strip())
        assert proc.returncode==expected
        if expected:assert not out.exists()
        return out
    out=run("test-harness",syntax,facts,0)
    assert '#[test]' in out.read_text() and '#[doc = "demo.assertions with spaces!"]' in out.read_text()
    subprocess.run([rustc,"--edition=2024","-O","--test",str(out),"-o",str(p/"tests")],check=True)
    proc=subprocess.run([str(p/"tests")],check=True,text=True,capture_output=True)
    assert "1 passed; 0 failed" in proc.stdout
    print(proc.stdout.strip())
    bad=copy.deepcopy(syntax);bad["declarations"][0]["has_contracts"]=True
    run("property-refused",bad,facts,1)
    bad=copy.deepcopy(facts);bad["checked_bodies"]=[]
    run("unchecked-refused",syntax,bad,2)
    print("Test item wire smoke passed: one actual generated Rust test and two fail-closed cases; synthetic projection only.")
