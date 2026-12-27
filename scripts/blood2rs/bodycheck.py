"""bodycheck.py BEFORE AFTER: every function that is left has the text it had before the pruning."""
import sys,os,re,collections
def flat(t): return re.sub(r',(?=[)\]}])','',re.sub(r'\s+','',t))
def fns(root):
    o=[]
    for r,_,fs in os.walk(root):
        for f in fs:
            if not f.endswith('.rs'): continue
            l=open(r+'/'+f).read().split('\n')
            for i,x in enumerate(l):
                m=re.match(r'(\s*)(?:pub(?:\([a-z]+\))? )?((?:const |unsafe |async |extern "C" )*fn (\w+).*)$',x)
                if not m: continue
                j=i
                while j<len(l) and not l[j].rstrip().endswith((';','}')) or j<len(l) and l[j].rstrip().endswith('}') and l[j][:len(m[1])+1]!=m[1]+'}' and j!=i: j+=1
                t=[m[2]]+l[i+1:j+1];t=[re.sub(r'\bheme_rt::','crate::',re.sub(r'pub(\([a-z]+\))? ','',y)).strip() for y in t if not re.match(r'\s*(#\[(allow|cfg_attr)|//)',y)];o.append((os.path.relpath(r+'/'+f,root),i+1,m[3],' '.join(t)))
    return o
B=collections.defaultdict(set);[B[n].add(flat(t)) for _,_,n,t in fns(sys.argv[1])]
A=fns(sys.argv[2]);bad=[(f,i,n) for f,i,n,t in A if flat(t) not in B[n]]
print(len(A),'functions left,',len(A)-len(bad),'as before,',len(bad),'not');[print('  ',*x) for x in bad[:60]]
if '-v' in sys.argv:
    import difflib
    T={(f,i,n):t for f,i,n,t in A}
    raw=collections.defaultdict(list);[raw[n].append(t) for _,_,n,t in fns(sys.argv[1])]
    for k in bad:
        t=T[k];o=max(raw[k[2]] or [''],key=lambda y:difflib.SequenceMatcher(None,y[:600],t[:600]).ratio());a,b=o.split(),t.split();print(k,[(' '.join(a[i1:i2])[:110],'->',' '.join(b[j1:j2])[:110]) for g,i1,i2,j1,j2 in difflib.SequenceMatcher(None,a,b,autojunk=False).get_opcodes() if g!='equal'][:3])

