"""Folds every item of Blood's sources, then breaks the folding on purpose: the count of what goes has to stop each of these."""
import glob,os,sys,copy,collections
sys.path.insert(0,os.path.dirname(os.path.dirname(os.path.abspath(__file__))));sys.setrecursionlimit(20000)
import b2r,osfold,paths
P=paths.PINNED
def items():
    for f in sorted(glob.glob(P+'std/**/*.blood',recursive=True)+glob.glob(P+'apps/**/*.blood',recursive=True)+glob.glob(P+'pkg/**/*.blood',recursive=True)):
        try: its=b2r.cached('x',[f])[0][1][0]
        except BaseException: continue
        for it in its:
            if it.k in('fn','const','test','layer','impl'): yield f[len(P):],it
def run(its,what):
    n=stopped=touched=0;ex=[]
    for f,it in its:
        if not osfold.concerns(it): continue
        n+=1;it=copy.deepcopy(it);it.folded=False;a=osfold.leaves([getattr(it,x,None) for x in('body','val','fns','lets')])
        try: osfold.fold(it,lambda *m:None,lambda n:n.startswith(('std.os.','std.sys.')) and n.endswith('Sys'))
        except SystemExit as x: stopped+=1;ex.append((f,str(x)[:190]));continue
        touched+=a!=osfold.leaves([getattr(it,x,None) for x in('body','val','fns','lets')])
    print(f'{what}: {n} items ask for the system, {touched} changed, {stopped} stopped');return stopped,ex
def main():
    its=list(items());print(len(its),'items')
    bad,ex=run(its,'as it is');[print('  ',*e) for e in ex[:12]]
    old=osfold.isbool,osfold.Fold.drop,osfold.assigned
    # 1. a `false` of the program decides, as in the first version
    osfold.isbool=lambda e:(lambda e:{'true':True,'false':False}[e.v] if e.k=='bool' else None)(osfold.bare(e))
    a,ex=run(its,'a literal decides');[print('  ',*e) for e in ex[:2]];osfold.isbool=old[0]
    # 2. something goes without a note
    osfold.Fold.drop=lambda s,e,why: None if isinstance(why,str) else old[1](s,e,why)
    b,_=run(its,'calls to the scheduler go without a note');osfold.Fold.drop=old[1]
    def half(s,e):
        q=s.cond0(e)
        if q.k=='bin' and q.op in('&&','||'): return q.a  # loses one side
        return q
    osfold.Fold.cond0=osfold.Fold.cond;osfold.Fold.cond=half
    c,ex=run(its,'one side of && and || is lost');[print('  ',*e) for e in ex[:2]];osfold.Fold.cond=osfold.Fold.cond0
    assert bad==0,'the folding stops on real sources';assert a and b and c,'a broken folding was not noticed';print('ok')
if __name__=='__main__': main()
