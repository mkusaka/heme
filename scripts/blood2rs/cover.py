"""cover.py tests OUT | cover.py TOOL OUT: what the upstream tests of std, or a program, call. Methods count, because the translation
of a call tells which function it means. A name is one of std that is translated or written by hand; `rule X` is one that a rule
spells with Rust's own library."""
import sys,os,glob,json,collections,copy
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)));sys.setrecursionlimit(20000)
import b2r
RULES=set()
class Seen(dict):
    def __init__(s,d,tag): super().__init__(d);s.tag=tag
    def note(s,k,v):
        if v is not None: RULES.add('rule '+(k if isinstance(k,str) else '.'.join(k)))
        return v
    def __getitem__(s,k): return s.note(k,dict.__getitem__(s,k))
    def get(s,k,d=None): return s.note(k,dict.get(s,k,d))
def watch():
    import b2r_std
    for n in('STDFN','METHOD'):
        q=Seen(getattr(b2r_std,n),n);setattr(b2r_std,n,q);setattr(b2r,n,q)
def onefile(std,f,want):
    import genrt
    its=b2r.cached('std',[b2r.ROOT+'std/'+f],False)[0];b2r.STDTOKS[its[0]]=its[1][1];b2r.load=lambda: (std+[(its[0],its[1][0])],{},{})
    w=b2r.World();watch();res=[];fns={}
    for it in its[1][0]:
        if it.k not in('test','fn','impl','layer','const'): continue
        it.file=its[0];e=genrt.mk(w,{},it);e.msgs=[];e.ns=getattr(it,'ns','');e.tests=True;w.used=set();RULES.clear();err=''
        try: e.one(it)
        except BaseException as x: err=f'{type(x).__name__} {x}'[:200]
        u=sorted(w.used|RULES)
        if it.k=='test': res.append(dict(file=f,name=it.name,line=it.line,used=u,msgs=[str(m)[:200] for m in e.msgs],err=err))
        else: fns.setdefault(getattr(it,'name','') or 'impl',[]).extend(u)
    # what a test calls through the functions of its file
    short={}
    for n in fns: short.setdefault(n.split('.')[-1],n)
    for r in res:
        seen=set();q=list(r['used']);r['through']=[]
        while q:
            n=q.pop();k=n if n in fns else short.get(n.split('.')[-1]) if not n.startswith(('rule ','type ')) else None
            if k is None or k in seen: continue
            seen.add(k);r['through']+=fns[k];q+=fns[k]
        r['through']=sorted(set(r['through'])-set(r['used']))
    return res
def tests(out,*need):
    """`need`: only files that say one of these names."""
    b2r.CONF=b2r.Conf('heme_rt',[],'\0',{},std=True);std=b2r.load()[0];import re
    word=re.compile(r'\b('+'|'.join(sorted({n.split('.')[-1] for n in need}))+r')\b') if need else None;res=[];bad=[]
    fs=[os.path.relpath(f,b2r.ROOT+'std') for f in sorted(glob.glob(b2r.ROOT+'std/**/*_tests.blood',recursive=True))]
    if os.environ.get('FILES'): fs=os.environ['FILES'].split()
    for f in fs:
        if word and not word.search(open(b2r.ROOT+'std/'+f).read()): continue
        r,w=os.pipe();p=os.fork()
        if not p:
            os.close(r)
            try: a=onefile(std,f,need)
            except BaseException as x: a=f'{type(x).__name__} {x}'[:300]
            with os.fdopen(w,'w') as o: json.dump(a,o)
            os._exit(0)
        os.close(w);a=json.loads(os.fdopen(r).read() or '"nothing"');os.waitpid(p,0)
        if isinstance(a,str): bad.append((f,a));print('not read:',f,a[:150],flush=True)
        else: res+=a;print(f,len(a),flush=True)
        json.dump(dict(tests=res,bad=bad),open(out+'.part','w'))
    os.replace(out+'.part',out);print(len(res),'tests',sum(bool(r['err']) for r in res),'crashed',len(bad),'files not read')
def program(t,out):
    import gen
    b2r.CONF=gen.TOOLS[t];
    if hasattr(gen,'expand'): gen.expand(b2r.CONF)
    w=b2r.World();watch();r={}
    for part in('program','tests'):
        w.used=set();RULES.clear()
        for f in w.pkg:
            if f.endswith('_tests.blood')!=(part=='tests'): continue
            e=b2r.Emit(w,f);e.msgs=[];e.file_out()
        r[part]=sorted(w.used|RULES)
    json.dump(r,open(out,'w'));print(t,{k:len(v) for k,v in r.items()})
if __name__=='__main__':
    tests(*sys.argv[2:]) if sys.argv[1]=='tests' else program(*sys.argv[1:])
