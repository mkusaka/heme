"""Several vector loads get one range check. Rust checks each load; Blood's compiler proves most of them away.

`windows`: loads that follow each other from one place of one slice. `let w0_: &[_; 128] = rt::window(d, at);`, then
`U8x32::load(w0_, 32)`. The window begins at the lowest place, worked out as the source does, also when that sum wraps; the
farther ones do not wrap when the lowest is inside of the slice. Only statements that write nothing and stop for no other
reason stand between the loads (`calm`), so the stop comes with everything done that was done before, and is of the same kind.

`starts`: a loop `while at <= lim` that reads a slice at `at + C + P` with two starts `P`. The starts are cut off in front of
the loop, both to the length of the shorter, and a round takes one array from each. A round that does not fit in there
takes it from the slice at `at + P`, as the source says, also when that sum wraps; so the same rounds read the same bytes,
and the same round stops. The cut in front never stops.

`both` does a file, and returns where it did something."""
import re
from share import close as closing
LOAD=re.compile(r'\b((?:rt::)?[UIFM]\d+x(\d+)::load)\(')
PLAIN=re.compile(r'^(?:let (?:mut )?(\w+)(?:: [^=]+?)?|(\w+)) = (.*);$')
# functions of the runtime that only compute with vectors
PURE=re.compile(r'(?:rt::)?(?:[UIFM]\d+x\d+::\w+|match\d+_any|diff_icase_vec32|acc_cont32|cont_mask\d+|count_cont_pair32|window|round)$')
AT=re.compile(r'^(?:(\d+)(?:u64|usize)?|([a-z_]\w*)(?:\.wrapping_add\((\d+)(?:u64)?\)| \+ (\d+)(?:u64)?)?(?:\.wrapping_add\(([a-z_]\w*)\))?(?: as usize)?)$')
def calm(l):
    """Whether a statement writes nothing outside of its own name and can only stop at a load."""
    r=l.split(' = ',1)[1]
    if any(not PURE.match(c) for c in re.findall(r'(?<![\w.:])((?:\w+::)*\w+)\(',r)) or '&mut' in r: return False
    r=TABLE.sub('(U',r);v=VECTOR.sub('',r)
    if any(m not in CALM and not m.startswith('wrapping_') for m in re.findall(r'\.(\w+)(?:::<[^>]*>)?\(',r)): return False
    return not re.search(r'\[| [/%] ',r) and ('::load(' in r or not re.search(r' [-+*] | << | >> ',v))
# a table of the program that is asked for the bytes of a load, and shifts of vectors, which cannot stop
TABLE=re.compile(r'\.(?:lookup|probe)\(U(?=8x\d+::load\()')
VECTOR=re.compile(r'\.swizzle\([^()]*\)')
CALM={'in_range','select_u8','intersect','combined','eq','ne','lt','le','gt','ge','bitmask','select','any','all','min','max','to_ascii_lower','to_ascii_upper','swizzle','shr','shl','count_ones','trailing_zeros','leading_zeros'}
def args(t,i):
    d=0;o=[];j=i
    for k in range(i,len(t)):
        c=t[k]
        if c in '([{': d+=1
        elif c in ')]}':
            if d==0: o.append(t[j:k].strip());return o,k
            d-=1
        elif c==',' and d==0: o.append(t[j:k].strip());j=k+1
    return None,None
def loads(l):
    for m in LOAD.finditer(l):
        a,e=args(l,m.end())
        if not a or len(a)!=2 or not re.fullmatch(r'&?[\w.]+',a[0]) or re.fullmatch(r'w\d+_|round\d__',a[0]): continue
        q=AT.match(a[1])
        if q and not(q[4] and q[5]): yield m.end(),e,a[0],(q[2],q[5],' + ' if q[4] else '.wrapping_add(' if q[3] else ''),int(q[1] or q[3] or q[4] or 0),int(m[2])
def windows(text,stat=None):
    L=text.split('\n');n=0;new={};edits={}
    live={}
    def close(k):
        nonlocal n
        g=live.pop(k)
        if len({x[3] for x in g})<2: return
        w=f'w{n}_';n+=1;low=min(x[3] for x in g);size=max(x[3]+x[4] for x in g)-low;s,(b,p),how=k;first=g[0][0]
        at=(b+((f' + {low}' if how==' + ' else f'.wrapping_add({low})') if low else '')+(f'.wrapping_add({p})' if p else '')) if b else str(low)
        new.setdefault(first,[]).append(f'let {w}: &[_; {size}] = rt::window({s}, {at});')
        for li,a,e,o,_ in g: edits.setdefault(li,[]).append((a,e,f'{w}, {o-low}'))
        if stat is not None: stat.append((first+1,f'{len(g)} loads of {s} at {at}'))
    for i,l in enumerate(L):
        m=PLAIN.match(l)
        if not m or re.search(r'[{}?]|&&|\|\||\breturn\b|\|\w+\|',l) or not calm(l):
            for k in list(live): close(k)
            continue
        for a,e,s,(b,p,how),o,w in loads(l):
            # `at` alone goes with either kind of sum; the two kinds stop differently, so they do not go together
            k=next((k for k in live if k[0]==s and k[1]==(b,p) and (not how or not k[2] or how==k[2])),None)
            if k is None: k=(s,(b,p),how);live[k]=[]
            elif how and not k[2]: live[(s,(b,p),how)]=live.pop(k)
            live[k if k in live else (s,(b,p),how)].append((i,a,e,o,w))
        v=m[1] or m[2]
        for k in list(live):
            if v in k[1] or re.search(r'\b'+v+r'\b',k[0]) or re.search(r'&mut '+re.escape(k[0].lstrip('&'))+r'\b',l): close(k)
    o=[]
    for i,l in enumerate(L):
        for a,e,t in sorted(edits.get(i,[]),reverse=True): l=l[:a]+t+l[e:]
        o+=new.get(i,[])+[l]
    return '\n'.join(o)
START=re.compile(r'\b(U8x(\d+))::load\((\w+), (\w+)((?:\.wrapping_add\(\d+\))?)\.wrapping_add\((\*?[a-z_]\w*)\) as usize\)')
def starts(c,stat=None,line=0):
    at=0
    while m:=re.compile(r'(?m)^while (\w+) <= \w+ \{\n').search(c,at):
        at=m.end();v=m[1];e=closing(c,m.end()-2);b=c[m.end():e]
        # the statements in front that only name values
        n=0
        for l in b.splitlines(True):
            if re.match(r'let (?:mut )?\w+(?:: [\w<>]+)? = .*;\n$',l): n+=len(l)
            elif re.match(r'\s*//',l): n+=len(l)
            else: break
        h=b[:n];L=[x for x in START.finditer(h) if x[4]==v]
        if not L: continue
        ps=list(dict.fromkeys(x[6] for x in L));ds={x[3] for x in L}
        off=lambda x: int(re.search(r'\d+',x[5])[0]) if x[5] else 0
        use={p:{(off(x),int(x[2])) for x in L if x[6]==p} for p in ps}
        if len(ps)!=2 or len(ds)!=1 or use[ps[0]]!=use[ps[1]] or len(use[ps[0]])<2 or min(use[ps[0]])[0] or '::load(' in START.sub('',h): continue
        if any(re.search(rf'(?<![\w.]){q.lstrip("*")}\b(?: [-+*/|&^]?= |\.\w+_assign)',b) for q in ps) or re.search(rf'\b(?:let (?:mut )?)?(?:{v}|{"|".join(q.lstrip("*") for q in ps)})\b(?:: \w+)? = ',h): continue
        if not re.search(rf'\b{next(iter(ds))}: &(?:\'\w+ )?\[u8\]',c): continue
        w=max(o+k for o,k in use[ps[0]]);d=next(iter(ds))
        h2=START.sub(lambda x: f'{x[1]}::load(round{ps.index(x[6])}__, {off(x)})' if x[4]==v else x[0],h)
        pre=f'let (from0__, from1__) = rt::starts(d__, {ps[0]}, {ps[1]});\n'.replace('d__',d,1)
        r=''.join(f'let round{k}__: &[u8; {w}] = rt::round(from{k}__, {v}, {d}, {ps[k]});\n' for k in(0,1))
        if stat is not None: stat.append((line+c.count('\n',0,m.start())+1,f'{len(L)} loads of {d} at {v} from {ps[0]} and {ps[1]}'))
        c=c[:m.start()]+pre+m[0]+r+h2+b[n:]+c[e:];at=m.start()+len(pre)+len(m[0])
    return c
def both(c):
    """The text of a file with both rules, and [(line, what)] for each place."""
    st=[];o=[];n=0
    for q in re.split(r'(?m)^(?=(?:pub(?:\([a-z]+\))? )?fn )',c):
        o.append(starts(q,st,n) if '::load(' in q else q);n+=q.count('\n')
    return windows(''.join(o),st),st
