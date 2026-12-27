"""Parses every source of the tools and packages; prints the first error of each file."""
import signal,sys,glob,collections,os
sys.setrecursionlimit(20000)
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import bparse as E,paths
R=paths.PINNED
APPS='bsed bsort blood-sd bawk2 bjq bbat bmd bfd bdu bpm bwc bhash bdiff btoml bfzf blood-loc bcsv bbench bsqlite bgrep'.split()
PK='walk git terminal tui diff toml fuzzy csv ansi md html binfmt regex bsqlite'.split()
def files(d): return sorted(f for f in glob.glob(R+d+'/**/*.blood',recursive=True) if not f.endswith('package.blood'))
def _t(*a): raise E.SyntaxErr('TIMEOUT')
signal.signal(signal.SIGALRM,_t)
if __name__=='__main__':
    ds=sys.argv[1:] or ['apps/'+a for a in APPS]+['pkg/'+p for p in PK]
    tot=0;kinds=collections.Counter()
    for d in ds:
        for f in files(d):
            signal.alarm(20)
            try: E.parse_file(f)
            except Exception as x:
                tot+=1;m=str(x) if isinstance(x,E.SyntaxErr) else type(x).__name__+str(x)
                import re
                ln=re.search(r'line (\d+)',m);src=open(f).read().split('\n')[int(ln[1])-1].strip()[:110] if ln else ''
                kinds[re.sub(r'line \d+: |@\d+','',m)[:60]]+=1
                print(f[len(R):],m[:90],'|',src)
    print(tot);[print(n,k) for k,n in kinds.most_common(40)]
