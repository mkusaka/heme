"""check.py NAME CAP MIR ROOT [SOURCE_DIR..] [-kREGEX] [-wPACKAGE..] : compares what the compilers made of a package, function by function.

NAME   package, as in `regex`; allow/NAME.txt holds the known differences with their reasons
CAP    directory of Blood's IR (capture.sh)      MIR  file of `rustc --emit=mir` without optimization
ROOT   directory that the paths in the MIR start from
COUNT is information; the other kinds have to be empty. Exit status 1 when something differs that is not in the list, or when an entry of the list no longer applies."""
import sys,re,os,collections
from facts import *
HERE=os.path.dirname(os.path.abspath(__file__))
def snake(s): return re.sub(r'(?<=[a-z0-9])(?=[A-Z])','_',s).lower()
KW={'type','match','ref','box','final','use','mod','impl','move','loop','where','as','in','macro','override','try','gen','yield'}
def keys(n):
    """The names a Blood function can have here: (type, name)."""
    p=n.split('.'); l=p[-1]; o=[]
    if len(p)>1 and p[-2][:1].isupper(): o+=[(p[-2],snake(l)),('',snake(p[-2])+'_'+snake(l)),('',snake(p[-2]+l))]
    else: o+=[('',snake(l))]
    o+=[('','_'.join(snake(x) for x in p[1:])),('','_'.join(snake(x) for x in p))]
    return o+[(a,b+'_') for a,b in o]+([(a,'r#'+b) for a,b in o] if l in KW else [])
def score(w,file):
    """how well a module path fits a source file"""
    a=[x.rstrip('_') for x in w.split('::')[:-1]]; b=re.sub(r'\.blood$','',file).split('/'); return sum(x in a for x in b)-0.01*len(a)
def pair(B,R,pkg,S):
    m={};un=[];amb=[]
    for n in B:
        if not n.startswith(pkg+'_'): continue
        q=n[len(pkg)+1:]; c=[f for k in keys(q) for f in R.get(k,())][:0]
        for k in keys(q):
            if k in R:
                c=sorted(R[k],key=lambda f:-score(f.where,S.get(q,'')))
                if len(c)==1 or score(c[0].where,S.get(q,''))>score(c[1].where,S.get(q,'')): m[n]=c[0]
                else: amb.append((n,[f.where for f in c]))
                break
        else: un.append(n)
    return m,un,amb
def loops(f):
    """Blood lowers `a..b` to a comparison and an addition; here they are inside the iterator.
    The addition cannot overflow, so it is neither checked nor wrapping: `loop`."""
    ops,cmps=C(f.ops),C(f.cmps)
    for c,n in f.calls.items():
        z=re.match(r'for \.\.(=?)([us])(\d+)$',c)
        if z: ops['add',int(z[3]),'loop']+=n; cmps[z[2],int(z[3])]+=n
        if c=='for slice': ops['add',64,'loop']+=n; cmps['u',64]+=n
    return ops,cmps
def rkey(c,R):
    """the function of the crate that a call in the MIR means, or None. The compiler writes as much of a path as makes it unique."""
    c=re.sub(r'^((?:[\w:]+::)?)<impl (?:[\w:]+::)?([A-Z]\w*)(?:<.*?>)?>',r'\1\2',c); z=re.match(r'<(.*?) as (.*?)>::(\w+)$',c)
    if z: p=[re.sub(r'<.*','',z[1].lstrip('&').replace('mut ','')).split('::')[-1],z[3]]
    else:
        if re.match(r'(std|core|alloc|heme_\w+|rt|memchr|compact_str)::',c): return None
        p=c.split('::')
    k=(p[-2],p[-1]) if len(p)>1 and p[-2][:1].isupper() else ('',p[-1])
    f=R.get(k)
    if not f: return None
    g=[x for x in f if x.where.split('::')[-len(p):]==p]
    return (g[0] if len(g)==1 else f[0] if len(f)==1 else F('::'.join(p)+' (one of %d)'%len(g or f)))
PLATFORM={'target_os','target','linux','macos','darwin','windows'}   # Blood takes out the branches of other systems, the MIR still has them
def diff(a,b): return {k:b.get(k,0)-a.get(k,0) for k in a.keys()|b.keys() if a.get(k,0)!=b.get(k,0)}
def judge(b,ops,casts,cmps,r,wrap,explicit):
    """The differences by kind.
    MODE   as many operations of a kind, but another number of them stops at an overflow
    EXTRA  a call of a function of the crate that Blood's package does not have
    WIDTH  an operation, comparison or conversion of a width or sign that Blood's function does not have at all. The
           other way round it is a COUNT, because Blood puts the code of library functions in place
    LIMIT  a <= or >= where Blood has < or >, or the reverse
    COUNT  another number of them (constant folding, helpers and hand edits also do this)"""
    bops=C()
    for k,n in b.ops.items(): bops[(k[0],k[1],'wrap') if wrap and k[2]=='trap' else k]+=n   # `nuw` in a wrapping function is a proof, not a check
    o=dict(MODE={},WIDTH={},LIMIT={},COUNT={}); tot=lambda x: C({}) if not x else sum((C({k[:2]:n}) for k,n in x.items()),C())
    a,c=tot(bops),tot(ops)
    for k in sorted(a.keys()|c.keys()):
        w=lambda x: x.get((*k,'wrap'),0)
        if a[k]==c[k]:
            if not w(ops)<=w(bops)<=w(ops)+ops.get((*k,'loop'),0) and not 0<w(ops)-w(bops)<=explicit: o['MODE'][k]=f'{w(bops)} of {a[k]} wrap in Blood, {w(ops)} here'
        else:
            o['COUNT' if a[k] or k[0] in('add','sub') and 64==k[1] else 'WIDTH'][k]=f'{a[k]} in Blood, {c[k]} here'
            if (w(bops)>0)!=(w(ops)>0) and not(w(bops)<=ops.get((*k,'loop'),0) and not w(ops)) and a[k] and c[k] and k[0] in('add','sub','mul'): o['MODE'][k]=f'{w(bops)} of {a[k]} wrap in Blood, {w(ops)} of {c[k]} here'
    soft=C(); ic=r.clo; cl=loops(ic) if ic else (C(),C())
    for k,x in tot(cl[0]).items():
        if c[k]<a[k]<=c[k]+x: o['COUNT'].pop(k,None); o['WIDTH'].pop(k,None)
    for k,x in cl[1].items(): soft[k]+=x
    csoft=ic.casts if ic else C()
    for x,n in r.calls.items():
        if x.endswith('is_empty'): soft['u',64]+=n
    for name,x,y in(('cast',b.casts,casts),('cmp',b.cmps,cmps)):
        for k in sorted(x.keys()|y.keys()):
            if x[k]==y[k] or name=='cmp' and y[k]<x[k]<=y[k]+soft[k] or name=='cast' and y[k]<x[k]<=y[k]+csoft[k]: continue
            o['COUNT' if x[k] else 'WIDTH'][(name,*k)]=f'{x[k]} in Blood, {y[k]} here'
    x,y=b.strict['<= >='],r.strict['<= >=']; e=(ic.strict['<= >='] if ic else 0)+sum(n for c,n in r.calls.items() if c.startswith('for ..='))
    # Blood has more of both where it put a function of std in place. So only: more of these without more of the others.
    lt=r.strict['< >']+sum(n for c,n in r.calls.items() if c.startswith('for '))+sum(n for c,n in r.calls.items() if c.endswith('is_empty'))
    if any(c=='Range::contains' for c in r.calls): pass   # `(2..=64).contains(&n)` for n < 2 || n > 64
    elif y>x or x>y+e and lt>=b.strict['< >']: o['LIMIT']['<= or >=']=f'{x} in Blood, {y} here; < or > {b.strict["< >"]} and {r.strict["< >"]}'
    return o
def same(v,k):
    """the IR writes 200u8 as -56"""
    return any(v==x or v-(1<<w)==x or v+(1<<w)==x for x in k for w in(8,16,32,64))
def matched(x,y):
    """whether each list of arguments in x can have a partner in y: what both know is equal"""
    fit=lambda a,b: all(p is None or q is None or p==q or p[0]==q[0]=='n' and same(p[1],[q[1]]) for p,q in zip(a,b)); by={}
    def go(i,seen):
        for j,b in enumerate(y):
            if j not in seen and fit(x[i],b):
                seen.add(j)
                if j not in by or go(by[j],seen): by[j]=i; return True
        return False
    return all(go(i,set()) for i in range(len(x)))
def written(b,every,r,m,R,name,n):
    """CONST: numbers that this function has and Blood's has not. ARGS: a call that gets a number or a parameter of the
    function where Blood gives another. Only what both sides show counts; the rest is not compared."""
    if not getattr(b,'imm',None) and not getattr(b,'args',None): return {},{}
    k=set().union(*(x.imm for x in every)); mine=r.imm|(r.clo.imm if r.clo else set()); t=TEXT.get(n,'')
    con={str(v):'not in the IR of this function' for v in sorted(mine) if abs(v)>1 and not same(v,k)}
    arg={}; A=collections.defaultdict(list); B=collections.defaultdict(list)
    for c,a in b.args:
        if c in m and c.startswith(name+'_'): A[m[c].where].append(a)
    for c,a in r.args:
        q=rkey(c,R)
        if q and q.where: B[q.where].append(a)
    for w in A.keys()&B.keys():
        # What a layer in scope brings to a function stands behind its own arguments in the IR (such an instance has a hash in its name).
        k0=max((len(z) for z in B[w]),default=0)
        if len(A[w])==len(B[w]) and len({len(z) for z in B[w]})==1 and all(len(z)>=k0 for z in A[w]) and any(len(z)>k0 for z in A[w]): SEEN['of them without a layer at the end']+=len(B[w]); A[w]=[z[:k0] for z in A[w]]
        if len(A[w])==len(B[w]) and len({len(a) for a in A[w]+B[w]})==1:
            if not matched(A[w],B[w]): arg[w]=f'{A[w]} in Blood, {B[w]} here'
            SEEN['args']+=len(A[w])
        else: SEEN['args not comparable']+=len(B[w])
    return con,arg
SEEN=C()
import paths;SRC=paths.PINNED
TEXT={}; WRAP=set(); WITH=set()   # packages that are translated as well
def sources(dirs,tests=False):
    """the functions that the source defines, with the file of each: {full name: file}"""
    o={}
    for d in dirs:
        for f in sorted(glob.glob(SRC+d+'/**/*.blood',recursive=True)):
            if f.endswith('package.blood') or f.endswith('_tests.blood')!=tests: continue
            s=open(f).read(); ns=(re.search(r'^namespace ([\w.]+)',s,re.M) or ['',''])[1]
            zs=list(re.finditer(r'^(?:@[^\n]*?\)? )?(?:pub |priv )?fn (?:<[^>]*> )?((?:r#)?[\w.]+)',s,re.M))
            for z,e in zip(zs,[x.start() for x in zs[1:]]+[len(s)]):
                n=z[1].replace('r#',''); n=n if n.startswith(ns+'.') or ns.startswith('std') and n.startswith('std.') else ns+'.'+n; o[n]=os.path.relpath(f,SRC); TEXT[n]=s[z.start():e]
                if '@overflow(wrap)' in z[0] or re.search(r'@overflow\(wrap\)[^\n]*\n(?:(?:@|//)[^\n]*\n)*$',s[:z.start()][-3000:]): WRAP.add(n)
    return o
def deferred(n,c):
    """does the source of function n name c in a `defer`? Blood repeats such a call at every exit, here it stands once"""
    t=TEXT.get(n,''); l=c.split('.')[-1]; return any(re.search(r'\b'+l+r'\b',x) for x in re.findall(r'\b(?:err)?defer\b(?: *\{.*?\n    \}|[^\n]*)',t,re.S))
def run(name,cap,mir,root,*dirs):
    B,R=blood(cap),rust(mir,root)
    if name=='std':   # its names have no package in front
        full=lambda n: 'std_'+n if n.startswith('std.') else n
        B={full(n):v for n,v in B.items()}
        for v in B.values():
            for f in v: f.calls=C({full(c):x for c,x in f.calls.items()})
    R=dict(R); R={k:[f for f in v if not f.where.startswith('rt::')] for k,v in R.items()}; R={k:v for k,v in R.items() if v}; S=sources(dirs or ['pkg/'+name]); B={n:v for n,v in B.items() if not n.startswith(name+'_') or n[len(name)+1:] in S}
    m,un,amb=pair(B,R,name,S); known={k for n in S for k in keys(n)}; paired={id(f) for f in m.values()}|{id(f) for k in known for f in R.get(k,())}; res=[]
    std=standins(name,root)
    fwd=[n for n,r in m.items() if any(c!=n and m.get(c) is r for b in B[n] for c in b.calls)]
    gone={n.split('.')[-1] for n in S}-{n.split('.')[-1] for n in B}; absent={f.where:f.where.split('::')[-1].rstrip('_') for v in R.values() for f in v if id(f) in paired and f.where.split('::')[-1].rstrip('_') in gone}
    ext={c.split('_',1)[0]+': '+snake(c.split('.')[-1]) for c in B if c.split('_',1)[0] in WITH and not c.startswith(name+'_')}
    for n,r in sorted(m.items()):
        words=set(re.findall(r'\w+',TEXT.get(n[len(name)+1:],'')))
        if n in fwd: continue
        best=None
        for b in B[n]:
            ops,cmps=loops(r); own=C(); inner=C(); seen=C()
            if r.clo:
                for c,x in r.clo.calls.items():
                    q=rkey(c,R)
                    if q and (id(q) in paired or not q.where): inner[q.where or q.name]+=x
            for c,x in r.calls.items():
                q=rkey(c,R)
                if q and (id(q) in paired or not q.where): own[q.where or q.name]+=x
            for y in (r,r.clo):   # what a function does that Blood put in place of the call, because it takes a closure
                for c,x in (y.calls.items() if y else ()):
                    q=rkey(c,R)
                    if q and q.where in absent:
                        for c2,x2 in list(q.calls.items())+(list(q.clo.calls.items()) if q.clo else []):
                            q2=rkey(c2,R)
                            if q2: inner[q2.where or q2.name]+=x*x2
            bc=C(); late=set(); given={q.where for y in(r,r.clo) if y for c in y.refs for q in [rkey(c,R)] if q}   # functions handed over, as to the guard of a `defer`
            for c,x in b.calls.items():
                if c in B and c.startswith(name+'_'): t=m[c].where if c in m else c; bc[t]+=x; late|={t} if deferred(n[len(name)+1:],c) else set()
            # functions of other translated packages: by their last name
            for c,x in b.calls.items():
                if c.split('_',1)[0] in WITH and not c.startswith(name+'_'): bc[c.split('_',1)[0]+': '+snake(c.split('.')[-1])]+=x
            for y in (r,r.clo):
                for c,x in (y.calls.items() if y else ()):
                    t=re.sub(r'<impl [^>]*>','T',c); z=re.match(r'heme_(\w+)::(?:.*::)?(\w+)$',t)
                    if z and f'{z[1]}: {z[2].rstrip("_")}' in ext: own[z[1]+': '+z[2].rstrip('_')]+=x
                    elif not z and not rkey(c,R): seen[t.split('::')[-1].rstrip('_')]+=x   # the path may be cut short
            for k in bc:
                if ': ' in k and own[k]<bc[k]: own[k]=min(bc[k],own[k]+seen[k.split(': ')[1]])
            d=judge(b,ops,r.casts,cmps,r,n[len(name)+1:] in WRAP,len(re.findall(r'\bwrapping_',TEXT.get(n[len(name)+1:],'')))); d['CALLS']={x:f'{bc[x]} in Blood, {own[x]} here' for x in sorted(diff(bc,own)) if not(x in given and bc[x]>own[x]) and not(bc[x]<own[x] and words&PLATFORM) and not(x not in bc and x in absent and absent[x] in words) and not(own[x]<=bc[x]<=own[x]+inner[x]) and not(x in late and bc[x]>=own[x]+inner[x]>=1)}; w=1000*len(d['CALLS'])+100*len(d['MODE'])+10*len(d['WIDTH'])+10*len(d['LIMIT'])+len(d['COUNT'])
            if best is None or w<best[0]: best=(w,d)
        best[1]['CONST'],best[1]['ARGS']=written(B[n][0],B[n],r,m,R,name,n[len(name)+1:])
        # Functions that Blood does not have, and arithmetic that answers an overflow where Blood stops or wraps.
        ex=C(); ck=C()
        for y in (r,r.clo):
            for c,x in (y.calls.items() if y else ()):
                q=rkey(c,R); z=re.search(r'\b(checked|saturating|overflowing)_(add|sub|mul)$',c)
                if q and q.where and id(q) not in paired and not q.trait and q.where.split('::')[-1] not in std: ex[q.where]+=x
                if z and not q: ck[z[0]]+=x
        best[1]['EXTRA']={c:f'{x} calls of a function that Blood does not have' for c,x in sorted(ex.items())}
        for c,x in ck.items():
            k=len(re.findall(r'\b'+c+r'\b',TEXT.get(n[len(name)+1:],'')))
            if x>k: best[1]['MODE'][c]=f'{k} in the source of Blood, {x} here'
        res.append((n,r,r,best[1]))
    return B,R,m,un,amb,res
def allowed(name):
    """allow/NAME.txt: `function | KIND | what | reason`, with * as in file names. Lines with # are comments.
    `file | MISSING | * | reason` is for functions of Blood that were left out, `dir | STD | * | reason` for code in the
    crate that stands in for Blood's std."""
    p=f'{HERE}/allow/{name}.txt'; o=[]
    for l in open(p) if os.path.exists(p) else ():
        if l.strip() and l[0]!='#':
            x=[y.strip() for y in l.split('|',3)]
            if len(x)<4 or not x[3]: sys.exit(f'{p}: no reason in: {l}')
            o.append(x+[0])
    return o
def standins(name,root):
    """names of the functions in the directories that the list calls hand-written stand-ins for std: `dir | STD | * | reason`"""
    o=set()
    for e in allowed(name):
        if e[1]=='STD':
            p=os.path.join(root,e[0])
            for d,_,fs in ([(os.path.dirname(p),[],[os.path.basename(p)])] if os.path.isfile(p) else os.walk(p)):
                for f in fs:
                    if f.endswith('.rs'): o|=set(re.findall(r'\bfn (\w+)',open(os.path.join(d,f)).read()))
    return o
def drop(name,res):
    """takes out what the list allows; returns the entries that no longer apply"""
    from fnmatch import fnmatchcase as fm
    al=allowed(name)
    for n,k,r,d in res:
        for a,x in d.items():
            for y in list(x):
                t=y if isinstance(y,str) else ' '.join(map(str,y))
                for e in al:
                    if fm(n.split('_',1)[-1],e[0]) and fm(a,e[1]) and fm(t,e[2]): e[4]+=1; x.pop(y); break
    return al
if __name__=='__main__':
    pat=[a[2:] for a in sys.argv if a.startswith('-k')]; WITH.update(a[2:] for a in sys.argv if a.startswith('-w')); a=[a for a in sys.argv[1:] if a[:2] not in('-k','-w')]; B,R,m,un,amb,res=run(*a)
    from fnmatch import fnmatchcase
    al=drop(a[0],res); S=sources(a[4:] or ['pkg/'+a[0]])
    for e in al:
        if e[1]=='STD': e[4]=1
        if e[1]=='MISSING': k=len(un); un=[n for n in un if not fnmatchcase(S[n[len(a[0])+1:]],e[0])]; e[4]=k-len(un)
    known={k for n in S for k in keys(n)}; new=sorted({f.where for k,v in R.items() if k not in known for f in v if not f.trait and 'tests::' not in f.where and re.match(r'[a-z]',k[1]) and '{' not in f.where})
    no=[n for n in S if a[0]+'_'+n not in B]
    print(len(m),'paired,',len(un),'without a partner,',len(amb),'ambiguous')
    for k in('CALLS','EXTRA','MODE','WIDTH','LIMIT','CONST','ARGS','COUNT'): print(f'{k:6} differs in {sum(bool(d[k]) for *_,d in res):5} of {len(res)}')
    print('no difference',sum(not any(d.values()) for *_,d in res))
    print('arguments compared in',SEEN['args'],'calls, not comparable in',SEEN['args not comparable'])
    if pat:
        for n,k,r,d in res:
            if any(d.values()) and re.search(pat[0],n):
                print(n,'  ',r.where)
                for a,x in d.items():
                    for y,z in x.items(): print('   ',a,y if isinstance(y,str) else ' '.join(map(str,y)),':',z)
    print(len(no),'functions of the source are not in the IR, so nothing here speaks for them',no if pat else '')
    print(len(new),'functions here have no counterpart',new if pat else '')
    print('no partner:',un[:30]); print('ambiguous:',amb[:8])
    for e in al: print('allowed',e[4],'|',' | '.join(e[:4])) if e[4] else print('NO LONGER NEEDED',' | '.join(e[:4]))
    sys.exit(any(d[k] for *_,d in res for k in('CALLS','EXTRA','MODE','WIDTH','LIMIT','CONST','ARGS')) or any(not e[4] for e in al) or bool(un or amb))
