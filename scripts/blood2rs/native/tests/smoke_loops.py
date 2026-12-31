#!/usr/bin/env python3
"""Exercise Copy state-loop lowering with synthetic projection, never claim actual producer coverage."""
import copy,hashlib,json,subprocess,sys,tempfile
from pathlib import Path
native,rustc=map(lambda p:str(Path(p).resolve()),sys.argv[1:3])
source="""namespace example
pub fn swap(n: u32) -> u32 { loop (a: u32 = 1, b: u32 = 2, i: u32 = 0) { if i >= n { break a * 10 + b } else { continue(b, a, i + 1) } } }
pub fn tail(n: u32) -> u32 { loop (i: u32 = n) { if i == 0 { 7 } else { continue(i - 1) } } }
pub fn count(n: u32) -> u32 { let i: u32 = 0; loop { i = i + 1; if i >= n { break } }; i }
"""
if "--source" in sys.argv: Path(sys.argv[-1]).write_text(source);sys.exit()
E,D,T,R,C=[],[],[],[],[]
def span(text,pos):
    start=source.index(text,pos);return start,start+len(text)
a,b=span("u32",0);T.append(dict(id=0,kind="path",start=a,end=b,name="u32"))
def expr(kind,spelling,pos,result_ty="",**kw):
    a,b=span(spelling,pos);i=len(E);E.append(dict(id=i,kind=kind,start=a,end=b,**kw))
    if result_ty:R.append(dict(file="loops.blood",caller=who,body=who+"#cfg",phase="typed",kind="expression_value",status="exact",start=a,end=b,ty=result_ty))
    return i
def path(name,pos):return expr("path",name,pos,"u32",name=name)
def lit(value,pos):return expr("lit",str(value),pos,"u32",text=str(value))
def binary(text,pos,op,children,ty="u32"):return expr("binary",text,pos,ty,text=op,children=children)
def decl(name,root):
    start=source.index("pub fn "+name);end=source.index("\n",start)
    a,b=span("n:",start)
    D.append(dict(id=len(D),kind="fn",name=name,ns="example",canonical="example."+name,start=start,end=end,private_item=False,root=root,ret=0,params=[dict(name="n",ty=0,mode="view",start=a,end=b)]))
    C.append(dict(caller="example."+name,loans=[],drops=[]))
who="example.swap";base=source.index("loop (a:")
aa=lit(1,source.index("= 1",base)+2);bb=lit(2,source.index("= 2",base)+2);ii=lit(0,source.index("= 0",base)+2)
q=source.index("i >= n",base);compare=binary("i >= n",q,">=",[path("i",q),path("n",q+4)],"bool")
pos=source.index("a * 10 + b",q);mul=binary("a * 10",pos,"*",[path("a",pos),lit(10,pos)]);add=binary("a * 10 + b",pos,"+",[mul,path("b",pos+7)])
br=expr("break","break a * 10 + b",pos-6,"!",tail=add)
p=source.index("continue(b, a, i + 1)",pos);inc=source.index("i + 1",p);plus=binary("i + 1",inc,"+",[path("i",inc),lit(1,inc)])
recur=expr("continue","continue(b, a, i + 1)",p,"!",children=[path("b",p+9),path("a",p+12),plus])
iftext="if i >= n { break a * 10 + b } else { continue(b, a, i + 1) }"
cond=expr("if",iftext,q-3,"!",children=[compare,br],tail=recur)
looptext="loop (a: u32 = 1, b: u32 = 2, i: u32 = 0) { "+iftext+" }"
loop=expr("loop",looptext,base,"u32",children=[cond],inits=[dict(name="a",ty=0,value=aa),dict(name="b",ty=0,value=bb),dict(name="i",ty=0,value=ii)])
decl("swap",loop)
who="example.tail";base=source.index("loop (i:",source.index("pub fn tail"))
n=path("n",source.index("= n",base)+2);q=source.index("i == 0",base);compare=binary("i == 0",q,"==",[path("i",q),lit(0,q)],"bool")
value=lit(7,source.index("{ 7 }",q)+2)
p=source.index("continue(i - 1)",q);i=source.index("i - 1",p);delta=binary("i - 1",i,"-",[path("i",i),lit(1,i)])
recur=expr("continue","continue(i - 1)",p,"!",children=[delta])
iftext="if i == 0 { 7 } else { continue(i - 1) }"
cond=expr("if",iftext,q-3,"u32",children=[compare,value],tail=recur)
loop=expr("loop","loop (i: u32 = n) { "+iftext+" }",base,"u32",children=[cond],inits=[dict(name="i",ty=0,value=n)])
decl("tail",loop)
who="example.count";base=source.index("let i:",source.index("pub fn count"))
zero=lit(0,source.index("= 0",base)+2);start=source.index("i = i + 1",base);inc=source.index("i + 1",start+3);plus=binary("i + 1",inc,"+",[path("i",inc),lit(1,inc)])
assign=expr("assign","i = i + 1",start,"()",children=[path("i",start),plus])
q=source.index("i >= n",start);compare=binary("i >= n",q,">=",[path("i",q),path("n",q+4)],"bool")
br=expr("break","break",q,"!")
cond=expr("if","if i >= n { break }",q-3,"()",children=[compare,br])
blocktext="{ i = i + 1; if i >= n { break } }"
body=expr("block",blocktext,start-2,"()",children=[assign],tail=cond)
looptext="loop "+blocktext
loop=expr("loop",looptext,start-7,"()",children=[body])
ret=path("i",source.index("}; i }",start)+3)
scope=expr("block",looptext+"; i",start-7,"u32",children=[loop],tail=ret)
whole=expr("let","let i: u32 = 0; "+looptext+"; i",base,"u32",name="i",ty=0,children=[zero,scope])
decl("count",whole)
with tempfile.TemporaryDirectory(prefix="heme-native-loops-") as d:
    p=Path(d);src=p/"loops.blood";src.write_text(source);digest=hashlib.sha256(src.read_bytes()).hexdigest()
    sy=p/"syntax.json";fa=p/"facts.json"
    syntax=dict(version=1,file="loops.blood",source_sha256=digest,source_bytes=len(source),declarations=D,expressions=E,types=T,patterns=[])
    facts=dict(version=1,schema=2,compiler_sha="c3b7430d145ebedb7248e0b92a86780d14c8c211",source_file="loops.blood",source_sha256=digest,expressions=R,checked_bodies=C,calls=[])
    fa.write_text(json.dumps(facts))
    def run(tag,ss,roots,code):
        sy.write_text(json.dumps(ss));out=p/(tag+".rs")
        cmd=subprocess.run([native,str(src),str(sy),str(fa),str(out),*roots],text=True,capture_output=True)
        print(f"{tag}: {cmd.returncode} {cmd.stderr.strip()}")
        assert cmd.returncode==code
        if code:assert not out.exists()
        return out
    out=run("loops",syntax,["swap","tail","count"],0)
    harness=p/"probe.rs";harness.write_bytes(out.read_bytes()+b"""
fn main() {
    assert_eq!(swap(0), 12);
    assert_eq!(swap(1), 21);
    assert_eq!(swap(2), 12);
    assert_eq!(swap(17), 21);
    assert_eq!(tail(0), 7);
    assert_eq!(tail(5), 7);
    assert_eq!(count(0), 1);
    assert_eq!(count(3), 3);
}
""")
    subprocess.run([rustc,"--edition=2024","-O",str(harness),"-o",str(p/"probe")],check=True)
    subprocess.run([str(p/"probe")],check=True)
    bad=copy.deepcopy(syntax)
    next(x for x in bad["expressions"] if x["kind"]=="continue")["children"].pop()
    run("bad-arity",bad,["swap"],1)
    bad=copy.deepcopy(syntax);row=next(x for x in bad["expressions"] if x["kind"]=="loop")
    row["inits"][1]["name"]="a"
    run("duplicate-state",bad,["swap"],1)
    print("Loop smoke PASS: 8 differential-shape Rust observations, checked arity and duplicate-state rejection. Wire data synthetic.")
