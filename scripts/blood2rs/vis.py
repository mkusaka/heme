"""vis.py HEME_RT/src: what Blood marks `priv` in std is `pub(crate)` in made/. Its own checker keeps such names from programs, and some of them take an
address as a number, which only std may do."""
import sys,os,re,collections
KEEP={l.strip().split('.')[-1] for u in sys.argv[2:] if os.path.exists(u) for l in open(u)}
S=os.path.abspath(sys.argv[1])+'/made/';sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)));import paths;P=paths.PINNED
snake=lambda s:re.sub(r'(?<=[a-z0-9])(?=[A-Z])','_',s).lower()
FN={};FIELD={}
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from b2r import EXPANDED
def where(f): return f'{EXPANDED}/std/{f[13:]}' if f.startswith('std/expanded/') else P+f
def look(f):
    if f in FN: return
    s=open(where(f)).read();FN[f]=collections.defaultdict(set);FIELD[f]={}
    for m in re.finditer(r'(?m)^(?:@[^\n]*?\)? )?(pub |priv )?(?:const )?fn (?:<[^>\n]*> )?([\w.]+)',s):
        p=m[2].split('.');FN[f][p[-1]].add((p[-2] if len(p)>1 else '',(m[1] or '').strip()))
    for m in re.finditer(r'(?m)^(?:@[^\n]*?\)? )?(pub |priv )?(?:linear |type )?(?:const|struct|enum|type|union)?\s*(?:struct |const )?([\w.]+)(?:<[^{\n]*>)?[^{\n]*\{\n((?:(?!\n\}).)*)\n\}',s,re.S):
        d=set(re.findall(r'(?m)^    priv (\w+):',m[3]))
        if d: FIELD[f].setdefault(m[2].split('.')[-1],set()).update(d)
n=collections.Counter();odd=[];kept=set()
for r,_,fs in os.walk(S):
    for f in sorted(fs):
        if not f.endswith('.rs'): continue
        l=open(r+'/'+f).read().split('\n');src=None;own='';st=None
        for i,x in enumerate(l):
            m=re.match(r'\s*// (std/\S+\.blood)$',x)
            if m: src=m[1];look(src)
            m=re.match(r'impl(?:<.*?>)? (?:(?:\w+::)*(\w+))(?:<.*>)? \{',x)
            if m: own=m[1]
            elif x=='}': own='';st=None
            m=re.match(r'pub struct (\w+)',x)
            if m: st=m[1]
            if src is None: continue
            m=re.match(r'(\s*)pub ((?:const |unsafe )*fn (?:r#)?(\w+))',x)
            if m:
                c=[(o,v) for k in FN[src] if snake(k)==m[3].rstrip('_') or k==m[3] for o,v in FN[src][k]]
                if own: c=[z for z in c if z[0]==own] or c
                v={z[1] for z in c}
                if v=={'priv'} and any(k in KEEP for k in FN[src] if snake(k)==m[3].rstrip('_') or k==m[3]): kept.add(m[3])
                elif v=={'priv'}: l[i]=f'{m[1]}pub(crate) {m[2]}'+x[m.end():];n['functions']+=1
                elif 'priv' in v: odd.append((f,i+1,m[3],sorted(c)))
                elif not c: n['functions without a source line']+=1
                continue
            m=re.match(r'(\s+)pub (\w+): ',x)
            if m and st and m[2].rstrip('_') in FIELD[src].get(st,()): l[i]=f'{m[1]}pub(crate) {m[2]}: '+x[m.end():];n['fields']+=1
        open(r+'/'+f,'w').write('\n'.join(l))
print('private in Blood, and a program names them:',*sorted(kept)) if kept else None
print(dict(n),'not clear:',len(odd));[print('  ',*z) for z in odd[:30]]
