"""linecov.py OUT cases|TOOL..: which lines of the converter work, and which rules of std, for the cases of tests/run or for programs.
linecov.py report CASES PROGRAM..: what programs use and no case does. Each such line or rule needs a case."""
import sys,os,json,collections
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)));sys.setrecursionlimit(20000)
HERE=os.path.dirname(os.path.abspath(__file__));FILES=('b2r.py','b2r_std.py','share.py','osfold.py','fixes.py')
def record(out,what):
    import b2r,b2r_std,cover,paths
    if what=='cases':
        H=paths.HERE+'/tests/run';b2r.CONF=b2r.Conf('runcases',os.path.relpath(H+'/src',paths.PINNED),'runcases',{},skip=('main.blood',),shared={'TvRd.buf':'the case typed_views'})
    else:
        import gen;b2r.CONF=gen.TOOLS[what]
        if hasattr(gen,'expand'): gen.expand(b2r.CONF)
    std=b2r.load();b2r.load=lambda: std
    cover.watch();seen=collections.defaultdict(set);m=sys.monitoring;m.use_tool_id(3,'linecov')
    def line(code,n):
        f=os.path.basename(code.co_filename)
        if f in FILES: seen[f].add(n)
        return m.DISABLE
    m.register_callback(3,m.events.LINE,line);m.set_events(3,m.events.LINE)
    w=b2r.World();crash=0
    for f in w.pkg:
        e=b2r.Emit(w,f);e.msgs=[]
        try: e.file_out()
        except Exception as x: crash+=1;print('crash',f,type(x).__name__,str(x)[:100])
    m.set_events(3,0)
    json.dump(dict(lines={k:sorted(v) for k,v in seen.items()},rules=sorted(cover.RULES)),open(out,'w'));print(what,{k:len(v) for k,v in seen.items()},'rules',len(cover.RULES),'crashed',crash)
def report(cases,*progs):
    c=json.load(open(cases));L=collections.defaultdict(dict);R=collections.defaultdict(list)
    for p in progs:
        d=json.load(open(p));n=os.path.basename(p)[:-5]
        for f,ls in d['lines'].items():
            for x in set(ls)-set(c['lines'].get(f,[])): L[f].setdefault(x,[]).append(n)
        for r in set(d['rules'])-set(c['rules']): R[r].append(n)
    print('rules of std without a case:',len(R))
    for r,n in sorted(R.items(),key=lambda x:(-len(x[1]),x[0])): print('  ',r[5:],' ',' '.join(n))
    for f in L:
        src=open(os.path.join(HERE,f)).read().split('\n');print(f,'lines without a case:',len(L[f]))
        for x,n in sorted(L[f].items()): print(f'  {f}:{x} [{" ".join(n)}] {src[x-1].strip()[:170]}')
if __name__=='__main__':
    if sys.argv[1]=='report': report(*sys.argv[2:])
    else: record(*sys.argv[1:3])
