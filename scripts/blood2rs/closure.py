"""closure.py TOOL..: the std functions a tool reaches, through bodies, and their size."""
import sys,os,collections,glob
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
sys.setrecursionlimit(20000)
import b2r
from b2r import *
def main():
    b2r.CONF=Conf('x','apps/bsed','bsed',{'regex':'x'})
    fs=sources('std',False)
    full=cached('full',fs,True) if False else []
    from multiprocessing import Pool
    c=os.path.join(HERE,'cache');jobs=[(f,False,os.path.join(c,'full_'+os.path.relpath(f,ROOT).replace('/','+')+'.pkl'),max(os.path.getmtime(f),os.path.getmtime(os.path.join(HERE,'bparse.py')))) for f in fs]
    with Pool(b2r.JOBS) as p: p.map(b2r._parse1,jobs,chunksize=2)
    F={};L={};K={};bad=[];SV={}
    for a in jobs:
        v=pickle.load(open(a[2],'rb'))
        if isinstance(v,str): bad.append((os.path.relpath(a[0],ROOT),v));continue
        its,toks=v
        for it in its:
            n=getattr(it,'name','')
            q=n if n.startswith('std.') else (it.ns+'.'+n)
            if it.k=='fn': F.setdefault(q,(it,a[0],toks))
            elif it.k in('struct','enum','const'): K.setdefault(q,(it,a[0]))
            elif it.k=='layer': L[q]=(it,a[0])
            elif it.k=='service': SV[q]=(it,a[0])
    print('std files not parsed',len(bad));[print('  ',*b) for b in bad]
    print('services',len(SV));[print('  ',q,os.path.relpath(f,ROOT),len(it.fns),'extern' if it.ext else '') for q,(it,f) in sorted(SV.items())]
    print('layers',len(L));[print('  ',q,'->',it.svc,os.path.relpath(f,ROOT)) for q,(it,f) in sorted(L.items())]
    pickle.dump((F,L,K,SV),open(os.path.join(c,'index.pkl'),'wb'))
if __name__=='__main__': main()
