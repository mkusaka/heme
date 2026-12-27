"""gentest.py RT NAME FILE [--only TEXT].. [--drop NAME]..: translates the tests `std/FILE` into RT/src/tests/NAME.rs,
and writes the std names they use to RT/used/tests_NAME.txt. `--only` keeps the tests whose name has TEXT, and what those
call. `--drop` takes out what mentions a name that the expression matches, and says where."""
import sys,os,re
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
sys.setrecursionlimit(20000)
import b2r,genrt
from b2r import *
def main():
    a=sys.argv[1:];only=[];drop=[]
    while '--only' in a: i=a.index('--only');only.append(a[i+1]);del a[i:i+2]
    while '--drop' in a: i=a.index('--drop');drop.append(a[i+1]);del a[i:i+2]
    rt,name,file=a;b2r.CONF=Conf('heme_rt',[],'\0',{},std=True);w=World();path=b2r.ROOT+'std/'+file
    (f,(its,toks)),=b2r.cached('stdtest_'+file.replace('/','_'),[path],False);b2r.STDTOKS[f]=toks
    w.index(its,f,False)
    for it in its:it.file=f
    own={it.name.split('.')[-1]:it for it in its if it.k in('fn','const','struct','enum')}
    text=open(path).read().split('\n')
    rx=re.compile('|'.join(drop)) if drop else None
    def cut(it):
        """Takes out what mentions a name that `--drop` matches, or a local that such a statement binds."""
        if not drop or getattr(it,'body',None) is None or isinstance(it.body,str): return
        gone=set();said=[]
        hit=lambda n:any(isinstance(v,str) and (rx.search(v) or v in gone) for q in walk([n]) for v in((q.v,) if q.k=='name' else ()) + ((q.name,) if q.k in('dot','ctor','rec','pbind') else ())+((q.p[-1],) if hasattr(q,'p') and isinstance(q.p,list) else ())) or any(rx.search(repr(getattr(q,'ty',''))) for q in walk([n]))
        def scrub(e):
            """`a && b` and `a || b` keep the side without."""
            if isinstance(e,N) and e.k=='paren': e.e=scrub(e.e);return e if e.e is not None else None
            if isinstance(e,N) and e.k=='bin' and e.op in('&&','||') and hit(e):
                a,b=scrub(e.a),scrub(e.b)
                if a is None or b is None: return b if a is None else a
                e.a,e.b=a,b;return e
            return None if hit(e) else e
        def go(b):
            for q in list(b.stmts):
                if not hit(q): continue
                e=q if q.k in('for','while','assert') else getattr(q,'e',None);k=getattr(e,'k','')
                if k=='assert':
                    e.e=scrub(e.e)
                    if e.e is not None: continue
                elif k in('for','while') and not hit(getattr(e,'e',None) or e.c):
                    go(e.body)
                    if e.body.stmts: continue
                elif k=='if':
                    c=scrub(e.c)
                    if c is not None:
                        e.c=c;go(e.b)
                        if e.b.stmts: continue
                elif k=='bin':
                    q.e=scrub(e)
                    if q.e is not None: continue
                elif k=='provide':
                    go(e.b)
                    if e.b.stmts: continue
                if q.k=='let':
                    for p in walk([q.pat]):
                        if p.k=='pbind': gone.add(p.name)
                said.append(getattr(q,'line',None) or next((n.line for n in walk([q]) if getattr(n,'line',None)),None));b.stmts.remove(q)
        go(it.body)
        if said: print('cut from',it.name[:60],'at lines',said)
    keep=[it for it in its if it.k=='test' and (not only or any(o in it.name for o in only))];[cut(it) for it in its if it.k in('test','fn')]
    for it in list(keep):
        if not it.body.stmts: keep.remove(it);print('nothing left of',it.name)
    names=lambda it:{v for n in walk([it]) for v in(getattr(n,'v',None),getattr(n,'name',None)) if isinstance(v,str)}
    todo=list(keep);have=set()
    while todo:
        for n in names(todo.pop()):
            if n in own and n not in have: have.add(n);todo.append(own[n])
    if only or drop: items=[it for it in its if it in keep or getattr(it,'name','').split('.')[-1] in have and it.k!='test']
    else: items=[it for it in its if it.k!='test' or it in keep]
    for _ in range(2):
        w.used=set();out=[];msgs=[]
        for it in items:
            e=genrt.mk(w,{},it);e.msgs=[];e.ns=it.ns;e.tests=True;w.selfty=None
            try: out.append(e.fixmut(e.one(it)))
            except Exception as x:
                import traceback;traceback.print_exc();msgs.append(f'CRASH {it.k} {getattr(it,"name","")} {type(x).__name__} {x}')
            msgs+=e.msgs
    c='\n'.join(o for o in out if o);ns={it.ns for it in its if it.ns}
    for n in sorted(ns,key=len,reverse=True):
        p=w.rpath(n+'.zz')[:-2]
        for q in own: c=re.sub(r'\b'+re.escape(p)+rn(q)+r'\b',rn(q),c)
    used={u for u in w.used if not(u.split(' ')[-1].split('.')[-1] in own and (u.startswith('type ') or u.rsplit('.',1)[0] in ns))}
    os.makedirs(rt+'/src/tests',exist_ok=True)
    open(f'{rt}/src/tests/{name}.rs','w').write(f'//! Translated from `std/{file}`.\n#![allow(unused_imports)]\nuse crate::*;\nuse std::cmp::Ordering;\n\n'+c)
    if used: open(f'{rt}/used/tests_{name}.txt','w').write('\n'.join(sorted(used-{n+'.zz' for n in ns}))+'\n')
    print(len(keep),'tests,',len(items),'items,',len(msgs),'messages');[print('  ',m[:200]) for m in msgs]
if __name__=='__main__': main()
