"""args.py TOOL RUST_SRC [--mutate N] [-v]: the arguments of every call, source against source.

For each call in a function of Blood it finds the call of the same name in the Rust of that function, and asks for each place whether the names and
numbers of Blood's argument stand in the argument at the same place. This needs no IR, so no test has to reach the call. The numbers of what was
and what was not compared are always printed. `--mutate N` exchanges two arguments of N calls in turn and tells how many of them it notices."""
import sys,os,re,collections,random,io,contextlib
CONV=os.environ.get('CONV') or os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))));sys.argv[2:3]=[os.path.abspath(sys.argv[2])];sys.path[:0]=[CONV+'/tests/ir',CONV];sys.setrecursionlimit(20000)
os.chdir(CONV+'/tests/ir')
import check as ck,conds,b2r,gen
from bparse import N
TOK=conds.TOK
OPEN={'(':')','[':']','{':'}'}
STDW={'std','rt','self','Self','mut','move','as','u8','u16','u32','u64','usize','i8','i16','i32','i64','isize','f64','f32','bool','str','Some','None','Ok','Err','len','clone','Option','Result'}
def num(t):
    m=re.fullmatch(r'(0x[0-9a-fA-F_]+?|0b[01_]+?|\d[\d_]*?)_?(?:[ui](?:8|16|32|64|size)|f64|f32)?',t)
    try: return '#%d'%int(m[1].replace('_',''),0) if m else None
    except ValueError: return None
def lit(v):
    """The value of a character, as Rust may write it as a number."""
    e={'\\n':10,'\\t':9,'\\r':13,'\\0':0,'\\\\':92,"\\'":39,'\\"':34}
    if v in e: return '#%d'%e[v]
    m=re.fullmatch(r'\\x([0-9a-fA-F]{2})',v)
    if m: return '#%d'%int(m[1],16)
    return '#%d'%ord(v) if len(v)==1 else None
def bl(n,o):
    """What Blood's argument names."""
    if isinstance(n,N):
        k=n.k
        if k=='dot' and (b2r_dotted(n) or '').startswith('std.'):
            p=b2r_dotted(n).split('.')   # a full name: the modules in front say nothing
            o.update(p[-2:] if len(p)>2 and p[-2][:1].isupper() and p[-2] not in('Option','Result') else [] if p[-1] in('Option','Result') else p[-1:]);return o
        if k=='int': o.add('#%d'%int(n.v.replace('_',''),0))
        elif k=='char':
            q=lit(n.v)
            if q: o.add(q)
        elif k=='bool': o.add(str(n.v))
        elif k=='name': (None if n.v=='simd' else o.add(n.v))
        elif k=='str':
            for a,v in n.parts:
                if a=='s': o.update(w for w in re.findall(r'[A-Za-z_]\w{2,}',re.sub(r'\\.',' ',v)))
                else: bl(v,o)
            return o
        elif k in('var','pvar'): o.add(n.name if isinstance(n.name,str) else n.name[-1])
        elif k=='dot' and n.name and not re.fullmatch(r'[uif]\d+x\d+|m\d+x\d+',n.name): o.add(n.name)
        if k=='call' and n.f.k=='dot':
            # the names of functions of std have other forms in Rust
            if n.f.name in OWN: o.add(n.f.name)
            bl(n.f.e,o)
            for a in n.args: bl(a,o)
            return o
        for a,v in n.__dict__.items():
            if a not in('com','trail','tail','ty','targs','attrs','name','line','ret') and isinstance(v,(N,list,tuple)): bl(v,o)
    elif isinstance(n,(list,tuple)):
        for x in n: bl(x,o)
    return o
OWN=set();NS={};GONE=collections.Counter()
def bcalls(n,o):
    if isinstance(n,N):
        if n.k=='call' and n.f.k in('name','dot'):
            nm=n.f.v if n.f.k=='name' else n.f.name
            a=[x for x in n.args]
            o.append((nm,n,a))
        for a,v in n.__dict__.items():
            if a not in('com','trail','tail','ty','targs','attrs') and isinstance(v,(N,list,tuple)): bcalls(v,o)
    elif isinstance(n,(list,tuple)):
        for x in n: bcalls(x,o)
    return o
def rust(t):
    ts=[m[0] for m in TOK.finditer(t) if not m[0].isspace() and not m[0].startswith(('//','/*'))]
    mate={};st=[]
    for i,x in enumerate(ts):
        if x in OPEN: st.append(i)
        elif x in(')',']','}') and st: j=st.pop();mate[j]=i;mate[i]=j
    return ts,mate
def rset(ts):
    o=set()
    for x in ts:
        q=num(x)
        if q: o.add(q)
        elif re.match(r"b'",x): q=lit(x[2:-1]);o.add(q) if q else None
        elif re.match(r"'(?:\\.[^']*|[^'\\])'$",x): q=lit(x[1:-1]);o.add(q) if q else None
        elif x[:1]=='"' or re.match(r'b?r?#*"',x): o.update(re.findall(r'[A-Za-z_]\w{2,}',re.sub(r'\\.',' ',x)))
        elif re.match(r'[A-Za-z_]\w*!?$',x): o.add(x);o.add(x.rstrip('_'))
    return o
def rcalls(t):
    """[(name, [tokens of each argument], had a receiver)]"""
    ts,mate=rust(t);o=[]
    for i,x in enumerate(ts):
        if not re.match(r'(?:r#)?[A-Za-z_]\w*$',x): continue
        j=i+1
        if ts[j:j+2]==['::','<']:
            d=0;j+=1
            while j<len(ts):
                d+=(ts[j]=='<')-(ts[j]=='>')-2*(ts[j]=='>>');j+=1
                if d<=0: break
        if j>=len(ts) or ts[j]!='(' or i and ts[i-1]=='fn' or j not in mate: continue
        a=[];cur=[];k=j+1;e=mate[j]
        while k<e:
            if ts[k] in OPEN and k in mate: cur+=ts[k:mate[k]+1];k=mate[k]+1;continue
            if ts[k]=='|' and not cur:   # a closure: its parameters have commas
                m=k+1
                while m<e and ts[m]!='|': m+=1
                cur+=ts[k:m+1];k=m+1;continue
            if ts[k]==',': a.append(cur);cur=[]
            else: cur.append(ts[k])
            k+=1
        if cur: a.append(cur)
        rec=None
        if i and ts[i-1]=='.':
            k=i-2
            while k>=0:
                if ts[k] in(')',']','}') and k in mate: k=mate[k]-1;continue
                if re.match(r'(?:r#)?[A-Za-z_]\w*!?$',ts[k]) or ts[k] in('.','?','::') or num(ts[k]) or ts[k][:1]=='"': k-=1;continue
                break
            rec=ts[k+1:i-1]
        o.append((x[2:] if x.startswith('r#') else x,a,rec,i,j))
    return o,ts,mate
def lets(ts,mate):
    """What a name that the converter made (`x__`) or a borrowed one stands for."""
    d=collections.defaultdict(set)
    for i,x in enumerate(ts):
        if x=='let':
            j=i+1
            if ts[j]=='mut': j+=1
            if not re.match(r'\w+$',ts[j]): continue
            k=j+1
            while k<len(ts) and ts[k] not in('=',';'): k=mate[k]+1 if ts[k] in OPEN and k in mate else k+1
            if k>=len(ts) or ts[k]!='=': continue
            m=k+1
            while m<len(ts) and ts[m]!=';': m=mate[m]+1 if ts[m] in OPEN and m in mate else m+1
            if ts[j].endswith('__'): d[ts[j]]|=rset(ts[k+1:m])
    return d
def near(ts,mate):
    """[(place, name, what it was made from)] of every `let`, `if let`, `match` arm and closure-free binding, to look through a name."""
    o=[]
    for i,x in enumerate(ts):
        if x!='let': continue
        k=i+1
        while k<len(ts) and ts[k] not in('=',';'): k=mate[k]+1 if ts[k] in OPEN and k in mate else k+1
        if k>=len(ts) or ts[k]!='=': continue
        m=k+1
        while m<len(ts) and ts[m]!=';' and not(ts[m]=='{' and ts[i-1] in('if','while','&&')): m=mate[m]+1 if ts[m] in OPEN and m in mate else m+1
        v=rset(ts[k+1:m]);names=[t for t in ts[i+1:k] if re.match(r'[a-z_]\w*$',t)]
        for t in names[:4]: o.append((i,t,v|({'let-else'} if 0 else set())))
    return o
def through(h,at,NE):
    o=set(h)
    for t in list(h):
        c=[z for z in NE if z[1]==t and z[0]<at]
        if c: o|=c[-1][2]
    return o
SAME={'wrapping_add':('+','+='),'wrapping_sub':('-','-='),'wrapping_mul':('*','*=')}
def operator(nm,want,ts):
    """A wrapping operation of SIMD vectors is an operator in Rust."""
    if nm not in SAME or len(want)!=2: return False
    for i,x in enumerate(ts):
        if x in SAME[nm]:
            l=rset(ts[max(0,i-24):i]);g=rset(ts[i+1:i+25])
            if all(v in l for v in want[0] if v not in STDW) and all(v in g for v in want[1] if v not in STDW): return True
    return False
def unwindow(t):
    """`let w2_: &[_; 64] = rt::window(xs, at.wrapping_add(64));` and `load(w2_, 32)` as `load(xs, at.wrapping_add(96))`: the two numbers as their sum."""
    W={}
    def let(m):
        W[m[1]]=(m[2],m[3]);return ''
    o=[]
    for l in t.split('\n'):
        m=re.match(r'\s*let (w\d+_?): &(?:mut )?\[_; \d+\] = rt::window(?:_mut)?\((?:&mut |&)?([^,]+), (.*)\);\s*$',l)
        if m: W[m[1]]=(m[2],m[3]);continue
        def use(q):
            if q[2] not in W: return q[0]
            x,e=W[q[2]];k=int(q[3]);c=re.findall(r'(?<![\w.])(\d+)(?:u64)?(?![\w])',e)
            if len(c)==1 and k: e=re.sub(r'(?<![\w.])'+c[0]+r'(?:u64)?(?![\w])',str(int(c[0])+k),e)
            elif k: e+=f'.wrapping_add({k})'
            return f'{q[1]}({x}, {e}'
        o.append(re.sub(r'\b(load|store|load_\w+|store_\w+)\((w\d+_?), (\d+)(?= ?[,)])',use,l))
    return '\n'.join(o)
def positions(n,isty):
    """What a call has to put in order: its arguments, and the receiver."""
    return len(n.args)+(n.f.k=='dot' and not isty)
def index(n,ts,mate,ALL,NE,q):
    """`x.get(i)`, `x.slice(a, b)` and so on are `x[..]` in Rust."""
    rn=b2r.rn;ok=lambda want,H:all(v in STDW or v in H or b2r.snake(v) in H or rn(v) in H or v not in ALL and not v.startswith('#') for v in want)
    base=bl(n.f.e,set());A=[bl(z.e if z.k=='arg' else z,set()) for z in n.args]
    for i,x in enumerate(ts):
        if x!='[' or i not in mate or not i: continue
        k=i-1
        while k>=0 and i-k<60:
            if ts[k] in(')',']') and k in mate: k=mate[k]-1;continue
            if re.match(r'(?:r#)?[A-Za-z_]\w*!?$',ts[k]) or ts[k] in('.','?','::'): k-=1;continue
            break
        H=through(rset(ts[k+1:i]),i,NE);I=ts[i+1:mate[i]]
        if not ok(base,H): continue
        if n.f.name in('get','byte','get_ref','get_mut'): f=len(A)==1 and ok(A[0],through(rset(I),i,NE))
        elif n.f.name=='set': e=mate[i]+1;f=len(A)==2 and ok(A[0],through(rset(I),i,NE)) and e<len(ts) and ts[e] in('=','+=','-=','|=','&=','^=','*=','<<=','>>=') and ok(A[1]-A[0]-base,through(rset(ts[e+1:e+90]),i,NE))
        else:
            if '..' not in I or len(A)!=2: continue
            d=I.index('..');lo,hi=rset(I[:d]),rset(I[d+1:]);lo|={'#0'} if not I[:d] else set();hi|={'len'}|base if not I[d+1:] else set()
            f=ok(A[0],through(lo,i,NE)) and ok(A[1],through(hi,i,NE))
        if f: return True
    return False
def full(n,file):
    if file not in NS: NS[file]=(re.search(r'^namespace ([\w.]+)',open(ck.SRC+file).read(),re.M) or ['',''])[1]
    ns=NS[file]
    return n if n.startswith('std.') or not ns else ns+'.'+n
def main():
    a=sys.argv[1:];tool,src=a[0],a[1];mut=int(a[a.index('--mutate')+1]) if '--mutate' in a else 0;verbose='-v' in a
    STD=tool=='std';b2r.CONF=b2r.Conf('heme_rt',[],'\0',{},std=True) if STD else gen.TOOLS[tool]
    with contextlib.redirect_stderr(io.StringIO()): w=b2r.World()
    R=conds.rust_text(src)
    if STD: w.pkg={f:(its,) for f,its in w.std};made={l.strip() for l in open(src+'/names.txt')};R={k:[z for z in v if not os.path.basename(z[0]).startswith('tests')] for k,v in R.items()};R={k:v for k,v in R.items() if v}
    fns={}
    for f in w.pkg:
        if f.endswith('_tests.blood'): continue
        for it in w.pkg[f][0]:
            for q in [it] if it.k=='fn' else getattr(it,'fns',[]) or []:
                if q.k=='fn' and q.body is not None and (not STD or full(q.name,f) in made): fns.setdefault((it.k,q.name,f,getattr(it,'name','') if it.k!='fn' else ''),q)
    OWN.update(q.name.split('.')[-1] for q in fns.values());rn=b2r.rn
    PAR=collections.defaultdict(set)
    for q in fns.values(): PAR[q.name.split('.')[-1]].add(tuple(p.name for p in q.params))
    MODS={p for f in w.pkg for p in f[:-6].split('/')}
    tot=collections.Counter();bad=[];sites=[]
    def compare(q,text,file,note):
        text=unwindow(text)
        rc,ts,mate=rcalls(text);L=lets(ts,mate);ALL=rset(ts);NE=near(ts,mate);by=collections.defaultdict(list)
        for c in rc: by[c[0]].append(c)
        out=[];cnt=collections.Counter()
        bc=collections.defaultdict(list)
        BOUND={p.name for p in q.params}|{v for i,t,v_ in NE for v in (t,)}
        for nm,n,args in bcalls(q.body,[]): bc[nm].append((n,args))
        for nm,xs in bc.items():
            ys=by.get(rn(nm),[]) or by.get(nm,[]);cnt['calls']+=len(xs)
            if nm in ('get','byte','get_ref','get_mut','set','slice','slice_mut','view_range'):   # those that are an index in Rust
                rest=[]
                for n,args in xs:
                    if n.f.k=='dot' and (not ys or len(xs)>len(ys)) and index(n,ts,mate,ALL,NE,q): cnt['agree']+=1;cnt['by an index']+=1
                    else: rest.append((n,args))
                xs=rest
                if not xs: continue
            if not ys:
                for n,_ in xs: cnt['not compared, with two or more arguments' if positions(n,False)>1 else 'not compared, with one argument or none']+=1;positions(n,False)>1 and out.append(('UNCOMPARED',nm,n.line))
                cnt['another form in Rust' if nm not in OWN else 'own function without a call of its name']+=len(xs);cnt['form '+nm]+=len(xs) if nm not in OWN else 0;continue
            left=list(ys);order=[(n,args,False) for n,args in xs]
            # first the calls that agree in everything, then the others
            while order:
                n,args,last=order.pop(0)
                A=[(getattr(z,'name',None),bl(z.e if z.k=='arg' else z,set())) for z in args]
                ps=[p for p in PAR.get(nm,())]
                if any(z for z,_ in A) and len(ps)==1:   # named arguments stand where the function has them
                    o={z:s for z,s in A if z};pos=[s for z,s in A if not z];A=[]
                    for i,p in enumerate(ps[0]): A.append((None,o[p] if p in o else pos.pop(0) if pos else None))
                    A=[(z,s) for z,s in A]
                base=n.f.e if n.f.k=='dot' else None
                isty=base is not None and (base.k=='name' and (base.v[:1].isupper() or base.v in('std',b2r.CONF.ns) or base.v in w.ext or base.v in MODS and base.v not in BOUND) or base.k=='dot' and re.match(r'std\b|(?:\w+\.)*[A-Z]\w*$',b2r_dotted(base) or '') or base.k=='dot' and (b2r_dotted(base) or '-').split('.')[0] in {*w.ext,b2r.CONF.ns} and all(v in MODS for v in b2r_dotted(base).split('.')[1:]))
                want=[s for _,s in A] if base is None or isty else [bl(base,set())]+[s for _,s in A]
                best=None
                for y in left:
                    have=([y[2]] if y[2] is not None else [])+y[1]
                    hs=[rset(z)|set().union(*[L[v] for v in z if v in L] or [set()]) for z in have]
                    miss=[];told=0;ren=set()
                    if len(hs)==len(want):
                        for i,(s,h) in enumerate(zip(want,hs)):
                            if s is None: continue
                            s={rn(v).rstrip('_') if not v.startswith('#') else v for v in s if v not in STDW}
                            if not s: continue
                            gone={v for v in s if not v.startswith('#') and v not in ALL and v+'_' not in ALL and b2r.snake(v) not in ALL};s-=gone
                            if '#0' in s and '#0' not in h and any('..' in v for v in have[i]): s.discard('#0')
                            if gone: ren.update(gone)
                            if not s: continue
                            told+=1;lack={v for v in s if v not in h and v+'_' not in h and b2r.snake(v) not in h}
                            if lack: miss.append((i,sorted(lack)[:4],sorted(h)[:8]))
                    r=(len(hs)!=len(want),len(miss),miss,told,len(want),len(hs),y,ren)
                    if best is None or r[:2]<best[:2]: best=r
                    if r[:2]==(False,0): break
                if not last and best is not None and (best[0] or best[1]): order.append((n,args,True));continue
                if best is None: cnt['not compared, with two or more arguments' if positions(n,isty)>1 else 'not compared, with one argument or none']+=1;cnt['more calls than in Rust']+=1;out.append(('FEWER',nm,n.line));continue
                if best[0] or best[1]:
                    ok=None
                    y=best[6];have=([y[2]] if y[2] is not None else [])+y[1]
                    for y in left:
                        have=([y[2]] if y[2] is not None else [])+y[1]
                        W=set()   # a window: `w0 = &xs[at..at + 64]`, and then `load(w0, 32)` for `load(xs, at + 32)`
                        for h in have:
                            if len([z for z in h if re.match(r'\w',z)])==1 and re.fullmatch(r'w\d+_?',next(z for z in h if re.match(r'\w',z))): W|={v for v in through(rset(h),y[3],NE) if not v.startswith('#')}
                        if len(have)==len(want) and all(all(b2r.snake(v) in H or v in H or rn(v) in H or v in STDW or v not in ALL and not v.startswith('#') for v in s or ()) for s,H in ((s,through(rset(h),y[3],NE)|({'#0'} if any('..' in v for v in h) else set())|W) for s,h in zip(want,have))): ok='a window' if W else 'a name between';break
                    else:
                        if nm=='len' and any(want[0] and all(v in rset(c[2] or [])|set(STDW) for v in want[0]) for c in by.get('is_empty',[])): ok='is_empty'
                        elif operator(nm,want,ts): ok='an operator'
                    if ok:
                        if ok in('a name between','a window'): left.remove(y)
                        cnt['agree']+=1;cnt['by '+ok]+=1;continue
                left.remove(best[6])
                if best[0]: cnt['another number of arguments']+=1;out.append(('NUMBER',nm,n.line,best[4],best[5]))
                elif best[1]: cnt['differ']+=1;out.append(('DIFFERS',nm,n.line,best[2]))
                else:
                    cnt['agree']+=1;cnt['arguments with a name that is nowhere in the Rust function']+=bool(best[7]);GONE.update(best[7]);cnt['arguments with names']+=best[3];cnt['arguments without']+=best[4]-best[3]
                    if note is not None: note.append((q,file,best[6],best[4]))
        return cnt,out
    pairs=[]
    for (k,n,f,own),q in fns.items():
        key=n if k=='fn' else n
        z=next((R[x] for x in ck.keys(n) if x in R),None) or next((v for (ty,nm),v in R.items() if nm==rn(n.split('.')[-1])),None)
        if not z: tot['functions not found']+=1;bad.append((f,n,('NO FUNCTION',)));continue
        nm=b2r.rn(n.split('.')[-1]);fl=f[:-6].replace('/','/')
        z=sorted(z,key=lambda v:(os.path.relpath(v[0],src)[:-3]!=fl,));pairs.append((q,z,f,n))
    for q,z,f,n in pairs:
        best=None
        for file,text in z[:12]:
            note=[];c,o=compare(q,text,file,note)
            r=(len(o),c,o,note,text)
            if best is None or r[0]<best[0]: best=r
            if not r[0]: break
        tot['functions']+=1;tot.update(best[1]);bad+=[(f,n,x) for x in best[2]];sites+=[(s,best[4],n) for s in best[3]]
    print(tot['functions'],'functions,',tot['functions not found'],'not found')
    print(tot['calls'],'calls in Blood:',tot['agree'],'agree in every argument,',tot['differ'],'differ,',tot['another number of arguments'],'with another number of arguments,',tot['more calls than in Rust'],'more than in Rust,',tot['own function without a call of its name'],'of own functions without a call,',tot['another form in Rust'],'of functions of std with another form in Rust')
    print('not compared, with one argument or none:',tot['not compared, with one argument or none'],'; with two or more:',tot['not compared, with two or more arguments'])
    print('other forms:',', '.join(f'{k[5:]} {v}' for k,v in sorted(tot.items(),key=lambda x:-x[1]) if k.startswith('form ')))
    print('in those that agree:',tot['arguments with names'],'arguments have names or numbers to compare,',tot['arguments without'],'have none')
    print('of those that agree:',*[f'{v} {k},' for k,v in tot.items() if k.startswith('by ')])
    print('agreeing calls with a name that is nowhere in the Rust function:',tot['arguments with a name that is nowhere in the Rust function'],dict(GONE.most_common(25)))
    if mut:
        random.seed(1);seen=tried=0;esc=[]
        c=[s for s in sites if s[0][3]>=2 and s[0][2][2] is None and len(s[0][2][1])>=2];random.shuffle(c)
        for (q,file,y,_),text,n in c[:mut]:
            i,j=random.sample(range(len(y[1])),2)
            if y[1][i]==y[1][j]: continue
            ts,mate=rust(unwindow(text));A=[list(z) for z in y[1]];A[i],A[j]=A[j],A[i]
            flat=[];[flat.extend(z+[',']) for z in A];ts2=ts[:y[4]+1]+flat[:-1]+ts[mate[y[4]]:]
            tried+=1;_,o=compare(q,' '.join(ts2),file,None)
            if o: seen+=1
            else: esc.append((n,y[0],' '.join(y[1][i])[:40],' '.join(y[1][j])[:40]))
        print(f'{tried} exchanged pairs, {seen} noticed');[print('  not noticed',*e) for e in esc[:12]]
    kinds=collections.Counter(x[0] for _,_,x in bad);print(dict(kinds))
    for f,n,x in bad:
        if True: print(f'{f} {n}',*x)
    return 0
def b2r_dotted(e):
    p=[]
    while e.k=='dot': p.insert(0,e.name);e=e.e
    return '.'.join([e.v]+p) if e.k=='name' else None
if __name__=='__main__': sys.exit(main())
