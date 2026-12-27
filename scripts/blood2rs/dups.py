"""dups.py: rules of b2r_std.py that take the place of another one with the same name. The later one wins without a word.

Watches the tables while they are filled, so that names made in loops count as well. `K=K2=f` in one statement is one rule.
A rule that means to replace another says `# replaces` at the end of its line. Exit code 1 when one does not."""
import sys,os,types
H=os.path.dirname(os.path.abspath(__file__));sys.path.insert(0,H);sys.setrecursionlimit(20000)
src=open(H+'/b2r_std.py').read();L=src.split('\n');found=[]
class Table(dict):
    def __setitem__(s,k,v):
        f=sys._getframe(1)
        while f.f_code.co_name in('on','m','d','deco','<lambda>','reg') and f.f_back.f_code.co_filename==f.f_code.co_filename: f=f.f_back
        at=f.f_lineno
        if k in s.at and dict.get(s,k) is not v: found.append((s.name,k,s.at[k],at))
        s.at[k]=at;dict.__setitem__(s,k,v)
    def __init__(s,name,d=()): dict.__init__(s,d);s.name=name;s.at={k:0 for k in dict(d)}
    def update(s,*a,**k):
        for x,v in dict(*a,**k).items(): s[x]=v
a='STDCONST={};STDFN={};METHOD={};STDNAME={';assert src.count(a)==1
src=src.replace(a,"STDCONST=Table('STDCONST');STDFN=Table('STDFN');METHOD=Table('METHOD');STDNAME={")
m=types.ModuleType('b2r_std');m.__file__=H+'/b2r_std.py';m.Table=Table;sys.modules['b2r_std']=m;exec(compile(src,H+'/b2r_std.py','exec'),m.__dict__)
import b2r
n=0
for t,k,x,y in found:
    if '# replaces' in L[y-1]: continue
    n+=1;print(f'{t}[{k!r}]: line {x} is replaced by line {y}\n    {L[x-1].strip()[:150]}\n    {L[y-1].strip()[:150]}')
print(n,'replaced without saying so,',len(found)-n,'on purpose');sys.exit(bool(n))
