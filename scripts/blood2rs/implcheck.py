"""implcheck.py BEFORE AFTER: methods of an `impl Trait for Type` that are gone although the trait still has them: the default would run in their place without a word."""
import sys,os,re,collections
def scan(root):
    T=collections.defaultdict(dict);I=collections.defaultdict(set)
    for r,_,fs in os.walk(root):
        for f in fs:
            if not f.endswith('.rs'): continue
            l=open(r+'/'+f).read().split('\n');at=None
            for i,x in enumerate(l):
                m=re.match(r'(\s*)(?:pub(?:\([a-z]+\))? )?(?:unsafe )?trait (\w+)',x)
                if m and '{' in ' '.join(l[i:i+4]) and at is None: at=('t',m[2],len(m[1]));continue
                m=re.match(r'(\s*)(?:unsafe )?impl\b(?:<.*?>)? (?:\w+::)*(\w+)(<.*?>)? for (.*?)(?: where.*)?\s*\{$',x)
                if m and at is None: at=('i',(m[2],re.sub(r'\b(?:\w+::)+','',m[4]),os.path.relpath(r+'/'+f,root)),len(m[1]));I[at[1]]|=set();continue
                if at and re.match(r'\s{%d}\}'%at[2],x) and len(x)-len(x.lstrip())==at[2]: at=None;continue
                m=re.match(r'\s*(?:async |unsafe |const )*fn (\w+)',x)
                if m and at and len(x)-len(x.lstrip())==at[2]+4:
                    if at[0]=='i': I[at[1]].add(m[1])
                    else:
                        j=i
                        while not re.search(r'[;{]\s*$',l[j]): j+=1
                        T[at[1]][m[1]]=l[j].rstrip().endswith('{')
    return T,I
def lost(before,after):
    T0,I0=scan(before);T1,I1=scan(after)
    return [(k[2],k[0],k[1],m) for k,v in I0.items() if k in I1 for m in sorted(v-I1[k]) if m in T1.get(k[0],{})]
def body(l,tr,ty):
    """First and last line of the `impl` of `tr` for `ty`."""
    for i,x in enumerate(l):
        m=re.match(r'(\s*)(?:unsafe )?impl\b(?:<.*?>)? (?:\w+::)*(\w+)(<.*?>)? for (.*?)(?: where.*)?\s*\{$',x)
        if m and m[2]==tr and re.sub(r'\b(?:\w+::)+','',m[4])==ty: return i,next(j for j in range(i+1,len(l)) if l[j]==m[1]+'}')
def back(before,after,file,tr,ty,name):
    l=open(before+'/'+file).read().split('\n');a,b=body(l,tr,ty);i=next(i for i in range(a,b) if re.match(r'\s*(?:async |unsafe |const )*fn '+name+r'\b',l[i]));ind=re.match(r'\s*',l[i])[0]
    j=next(j for j in range(i,b+1) if l[j]==ind+'}');s=i
    while re.match(r'\s*(///|#\[)',l[s-1]): s-=1
    t=open(after+'/'+file).read().split('\n');c,d=body(t,tr,ty);t[d:d]=l[s:j+1];open(after+'/'+file,'w').write('\n'.join(t))
if __name__=='__main__':
    o=lost(*sys.argv[1:3]);[print('LOST',*x) for x in o];print(len(o),'methods lost');sys.exit(bool(o))
