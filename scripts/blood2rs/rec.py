"""rec.py DIR..: types that contain themselves without a list or box between."""
import sys,os;sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)));sys.setrecursionlimit(20000)
import b2r
for d in sys.argv[1:]:
    T={}
    for f,x in b2r.cached('x',b2r.sources(d),d.startswith('std')):
        for it in x[0]:
            if it.k in('struct','enum'): T[it.name.split('.')[-1]]=(it,f)
    def direct(t):
        if not t: return
        if t[0]=='path':
            n=t[1].split('.')[-1]
            if n in('Vec','Map','Set','Box','Shared','Bytes','VecDeque','buf','SlotMap','BTreeMap'): return
            yield n
            for a in t[2]: yield from direct(a)
        elif t[0]=='tup':
            for a in t[1]: yield from direct(a)
        elif t[0]=='arr': yield from direct(t[1])
    G={n:{m for t in([x.ty for x in it.fields] if it.k=='struct' else [t for v in it.variants for _,t in v.fields]) for m in direct(t) if m in T} for n,(it,_) in T.items()}
    for n in G:
        seen=set();q=list(G[n])
        while q:
            m=q.pop()
            if m not in seen: seen.add(m);q+=G[m]
        if n in seen: print(d,n,T[n][1],[ (v.name,v.fields) for v in getattr(T[n][0],'variants',[]) if any(m in seen for _,t in v.fields for m in direct(t))][:4])
