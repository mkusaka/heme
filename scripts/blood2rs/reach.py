"""reach.py HEME_RT/src: safe public functions through which a number of the caller becomes an address.

Sinks: a parameter of a function that stands in an `unsafe` block or in with_exposed_provenance (raw/, ffi.rs, term_exit/), and from there every parameter
that is handed on into a sink. Printed: the ones that `pub fn` shows, by module."""
import sys,os,re,collections
S=os.path.abspath(sys.argv[1]);sys.argv=['x','hsed','.'];os.environ.setdefault('CONV',os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)));import args
F=[]
for r,_,fs in os.walk(S):
    for f in fs:
        p=os.path.join(r,f);rel=os.path.relpath(p,S)
        if not f.endswith('.rs') or 'test' in rel: continue
        t=re.sub(r'//[^\n]*','',open(p).read())
        for m in re.finditer(r'(?m)^( *)(pub(?:\([a-z ]+\))? )?((?:const |unsafe |extern "C" )*)fn (\w+)(<[^(]*>)?\(',t):
            i=m.end();d=1;j=i
            while d and j<len(t): d+=(t[j]=='(')-(t[j]==')');j+=1
            par=t[i:j-1];k=t.find('{',j);e=t.find(';',j)
            if k<0 or 0<e<k: continue
            d=0;z=k
            while z<len(t):
                d+=(t[z]=='{')-(t[z]=='}');z+=1
                if not d: break
            ps=[];cur='';dd=0
            for ch in par+',':
                dd+=(ch in '(<[')-(ch in ')>]')
                if ch==',' and dd<=0: ps.append(cur.strip());cur=''
                else: cur+=ch
            ps=[x for x in ps if x];F.append(dict(file=rel,vis=(m[2] or '').strip(),mod=m[3],name=m[4],ps=[(re.sub(r'^(mut |&mut |&)','',x.split(':')[0]).strip().split()[-1] if ':' in x else 'self',x.split(':',1)[1].strip() if ':' in x else 'Self') for x in ps],body=t[k:z],line=t[:m.start()].count('\n')+1))
NUM=re.compile(r'^(u64|usize|i64|ForkPtr|CFn.*|MutPtr|Ptr<.*|\*(const|mut) .*|EnvKeyPtr|RawPtr.*)$')
STRUCTS={'ForkPtr','MutPtr','EnvKeyPtr'}
sink=collections.defaultdict(set)   # name -> indices
low=[f for f in F if re.match(r'(raw/|ffi\.rs|term_exit/|fd_read|held)',f['file'])]
for f in low:
    for m in re.finditer(r'with_exposed_provenance(?:_mut)?(?:::<[^>]*>)?\(',f['body']):
        w=f['body'][m.end():m.end()+80]
        for i,(n,t) in enumerate(f['ps']):
            if NUM.match(t) and re.search(r'\b'+n+r'\b',w.split(')')[0]+')'): sink[f['name']].add(i)
    for b in re.finditer(r'unsafe \{',f['body']):
        w=f['body'][b.end():b.end()+400]
        for i,(n,t) in enumerate(f['ps']):
            if NUM.match(t) and re.search(r'\b'+n+r'(\.addr|\.0)?\s*(as \*|as usize as \*|as _\b|as libc::sighandler_t)|transmute[^;]*\b'+n+r'\b',w): sink[f['name']].add(i)
ADDR={'signal':1,'execve':(0,1,2),'chdir':0,'addchdir':0,'call_proc_pid_rusage':0,'dlsym':0,'sigtimedwait':1,'key_create':1,'getenv_raw':0}
for f in low:
    if f['file'].startswith('raw/') and f['name'] in ADDR:
        a=ADDR[f['name']];sink[f['name']]|={x for x in ((a,) if isinstance(a,int) else a) if x<len(f['ps']) and NUM.match(f['ps'][x][1])}
def calls(f):
    if 'calls' not in f: f['calls']=args.rcalls(f['body'])[0]
    return f['calls']
seen={(n,i) for n,v in sink.items() for i in v};why={}
while True:
    new=0
    for f in F:
        for c in calls(f):
            if c[0] not in sink: continue
            A=([c[2]] if c[2] is not None and len(c[1])+1>max(sink[c[0]]) and False else [])+c[1]
            for i in list(sink[c[0]]):
                if i>=len(A): continue
                for j,(n,t) in enumerate(f['ps']):
                    if (f['name'],j) in seen or n=='self' or not n: continue
                    if n in A[i] and (NUM.match(t) or re.match(r'^&?(mut )?[A-Z]\w*$',t) and '.' in A[i]): sink[f['name']].add(j);seen.add((f['name'],j));why[(f['name'],j)]=c[0];new+=1
    if not new: break
o=[(f['file'],f['line'],f['name'],[f['ps'][j] for j in sink[f['name']] if j<len(f['ps'])],why.get((f['name'],min(sink[f['name']])),'')) for f in F if f['name'] in sink and f['vis']=='pub' and 'unsafe' not in f['mod']]
print(len(o),'public safe functions with a number that becomes an address');[print(*x) for x in sorted(o)]
