"""replaced.py CONV RT: functions of std with a body in Blood that translated code does not take from there: by a rule, or because heme-rt has
them by hand. replaced.tsv says for each what stands in its place, why, and where that is checked; one that it does not name is an error."""
import sys,os,re,collections,io,contextlib,glob
CONV,RT=map(os.path.abspath,sys.argv[1:3]);sys.path.insert(0,CONV);os.chdir(CONV);sys.setrecursionlimit(20000)
import b2r,genrt
b2r.CONF=b2r.Conf('heme_rt',[],'\0',{},std=True)
with contextlib.redirect_stderr(io.StringIO()): w=b2r.World()
hand=genrt.hand(RT+'/src')
size={}
def lines(it):
    b=it.body
    return getattr(it,'t1',0)-getattr(it,'t0',0)
o=[]
rules={}
for n in list(b2r.STDFN)+list(b2r.STDNAME): rules.setdefault(n if n.startswith('std.') else 'std.'+n,'rule')
for t,n in b2r.METHOD:
    n=n.removeprefix('new:')
    for full in ([f'std.{t}.{n}',f'std.bytes.{t}.{n}',f'std.sys.{t}.{n}',f'std.os.{t}.{n}'] if t[:1].isupper() else [f'std.text.{n}'] if t=='str' else [f'std.slice.{n}',f'std.bytes.{n}'] if t=='slice' else [f'std.{t}.{n}']): 
        if full in w.fn: rules.setdefault(full,'method')
for full,it in w.fn.items():
    if it.body is None or str(getattr(it,'file','')).endswith('_tests.blood') or not str(getattr(it,'file','')).startswith('std/'): continue
    k=rules.get(full)
    p=full.split('.')
    if not k and ('::'.join(p[1:]) in hand or len(p)==3 and p[1]=='rt' and any(f+'::'+p[2] in hand for f in('ffi','mmap')) or len(p)==2 and any(h.endswith('::'+p[1]) and h.startswith(('intrinsics::','ffi::','mmap::')) for h in hand)): k='by hand'
    if k: o.append((full,k,lines(it),it.file))
for x in sorted(o,key=lambda x:(-x[2],x[0])): print(*x[:4],sep='\t')
print(len(o),collections.Counter(x[1] for x in o),file=sys.stderr)
rows=[l.rstrip('\n').split('\t') for l in open('replaced.tsv') if l.strip() and l[0]!='#'];hit=collections.Counter();bad=0
for x in o:
    r=next((r for r in rows if re.fullmatch(r[0],x[0].removeprefix('std.'))),None)
    if r: hit[r[0]]+=1
    else: bad+=1;print('not in replaced.tsv:',x[0],file=sys.stderr)
for r in rows:
    if len(r)!=5: bad+=1;print('not five columns:',r[0],file=sys.stderr)
    if not hit[r[0]]: bad+=1;print('replaces nothing:',r[0],file=sys.stderr)
    for q in re.split(', |; ',r[3]):
        if re.fullmatch('[a-z0-9_]+',q) and not os.path.exists(f'tests/run/src/{q}.blood'): bad+=1;print('no such case:',q,file=sys.stderr)
sys.exit(bad>0)
