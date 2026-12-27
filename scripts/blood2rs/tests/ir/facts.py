"""Facts about every function of a package: from Blood's LLVM IR (blood) and from rustc's MIR (rust).

A fact is counted in `ops`, `casts`, `cmps` and `calls` of an `F`. Widths are 8..64, usize counts as 64.
  ops   (add|sub|mul|neg|shl|shr|sar|div|sdiv|rem|srem, width, mode)  mode: trap, wrap, or - where there is none
  casts (from, to) as in ('u32','64'): a widening says whether the source is signed, a narrowing only the widths
  cmps  (u|s, width): < <= > >= only, not the checks of an index
  calls name -> count
  strict how many of the comparisons are < >, and how many <= >=
"""
import re,glob,collections,os
C=collections.Counter
class F:
    def __init__(s,name): s.name=name;s.ops=C();s.casts=C();s.cmps=C();s.calls=C();s.where='';s.trait=None;s.clo=None;s.refs=C();s.strict=C();s.imm=set();s.args=[];s.ends=[];s.at=None;s.np=0;s.br=C()
    def key(s): return s.ops,s.casts,s.cmps,s.calls
# ---- Blood
def bname(s): return re.sub(r'_[0-9a-f]{20,}$','',re.sub(r'\$[0-9a-f]{32}$','',s)).replace('blood$','',1)
OV=re.compile(r'@llvm\.([us])(add|sub|mul)\.with\.overflow\.i(\d+)\(i\d+ ([^,]+),')
AR=re.compile(r'%(?:r|rec_native)_\d+ = (add|sub|mul|shl|lshr|ashr|udiv|sdiv|urem|srem)((?: nuw| nsw| exact)*) i(\d+) ([^,]+),')
CM=re.compile(r'%r_\d+ = icmp ([us])[lg]([te]) i(\d+) ')
CA=re.compile(r'%r_\d+ = (zext|sext|trunc) i(\d+) %\S+ to i(\d+)')
CL=re.compile(r'(?:call|invoke|musttail call|tail call) [^@]*@"?(blood\$[^"(]+)')
def blood(d):
    """The facts of cap/NAME, from cap/NAME.pkl if the IR was read before."""
    import pickle
    p=os.path.dirname(os.path.abspath(__file__))+'/'+os.path.basename(d.rstrip('/'))+'.pkl'
    if not(os.path.exists(p) and (not os.path.isdir(d) or os.path.getmtime(p)>os.path.getmtime(d))): pickle.dump(read_ir(d),open(p,'wb'))
    out={}
    for k,v in pickle.load(open(p,'rb')).items():
        for f in v:
            c=C()
            for x,y in f.calls.items(): c[short(x)]+=y
            f.calls=c
        out.setdefault(short(k),[]).extend(v)
    return out
def short(n):
    """A symbol is cut at 64 characters, so the hash of the type arguments can be shorter than its 40 digits."""
    return re.sub(r'_[0-9a-f]{3,}$','',n) if len(n)==64 else n
INT=re.compile(r'\bi(\d+)(?: noundef)? (-?\d+)(?=[,)\s]|$)')
def split_args(a):
    o=[];d=0;x=''
    for c in a:
        d+=(c in'([{<')-(c in')]}>')
        if c==',' and d==0: o.append(x.strip());x=''
        else: x+=c
    return o+[x.strip()] if x.strip() else o
def parts(l):
    """`define`: for each parameter in the IR the number of the parameter in the source; None for what the compiler adds (`sret`)."""
    i=l.index('(',l.index('@',l.index('blood$')-3))+1;d=1;j=i   # attributes of the function may have parentheses, too
    while j<len(l) and d: d+=(l[j]=='(')-(l[j]==')');j+=1
    a=l[i:j-1];o=[]
    for x in split_args(a):
        z=re.match(r'%arg_(\d+)(?:_\w+)?$',x.split()[-1]) if x else None; o.append(int(z[1]) if z else None)
    return o
def whole(a,at):
    """The arguments of a call as the source has them: a slice is a pointer and a length in the IR. Known only when all its parts are the same parameter."""
    if at is None or len(a)!=len(at): return a
    n=max([x for x in at if x is not None],default=-1)+1;o=[]
    for i in range(n):
        v=[x for x,k in zip(a,at) if k==i]
        if not v: return a
        o.append(v[0] if len(v)==1 else v[0] if all(x is not None and x==v[0] and x[0]=='p' for x in v) else None)
    return o
def values(cur,lines):
    """Which numbers a function writes down (`imm`), and what it hands to each call: a number, its own parameter, or None."""
    slot={};n=C();sw=False
    for l in lines:
        if re.match(r'  br i1 %r_',l): cur.br['if']+=1
        elif re.match(r'  br i1 (?!%ov|%oob|%sp|true|false)',l): cur.br['other']+=1
        elif l.startswith('  switch '): sw=True; cur.br['switch']+=1; cur.br['cases']+=len(re.findall(r'label',l))-1
        elif sw and re.match(r'    i\d+ -?\d+, label',l): cur.br['cases']+=1
        elif l.startswith('  ]'): sw=False
        m=re.match(r'  store \S+ (\S+), ptr (%slot_\d+)',l)
        if m: n[m[2]]+=1; slot[m[2]]=m[1]
    slot={k:v for k,v in slot.items() if n[k]==1 and re.match(r'%arg_\d+$',v)}; reg={}
    for l in lines:
        if not re.match(r'  %(rh|str|areg|slot)\w* = |  store ptr',l) and 'llvm.mem' not in l:
            m=re.match(r'  (%r_\d+) = load \S+ ptr (%slot_\d+)',l.replace(', ptr',' ptr'))
            if m and m[2] in slot: reg[m[1]]=slot[m[2]]
            for a in INT.finditer(l): cur.imm.add(int(a[2]))
            for a in re.findall(r'(?:icmp|add|sub|mul|and|or|xor|[us]div|[us]rem|shl|[al]shr)[^,]*, (-?\d+)',l): cur.imm.add(int(a))
            m=CL.search(l)
            if m:
                a=[]
                for x in split_args(l[m.end()+1:l.rindex(')')] if ')' in l else ''):
                    v=x.split()[-1] if x else ''; v=reg.get(v,v); z=re.match(r'%arg_(\d+)(?:_ptr|_len)?$',v)
                    a.append(('n',int(v)) if re.match(r'-?\d+$',v) else ('n',int(v=='true')) if v in('true','false') else ('p',int(z[1])) if z else None)
                cur.args.append((bname(m[1]),a)); cur.ends.append(m[1])
def read_ir(d):
    """{name: [F of each instance]}. The same instance can be in several files; it is taken once."""
    out=collections.defaultdict(dict)
    for f in sorted(glob.glob(d+'/*.ll')):
        cur=None;body=[]
        for l in open(f,errors='replace'):
            if l.startswith('define '):
                raw=re.search(r'@"?([^"(]+)',l)[1]; cur=None
                if raw.startswith('blood$') and raw not in out[bname(raw)]: cur=out[bname(raw)][raw]=F(bname(raw)); body=[]; cur.at=parts(l); cur.np=len(re.findall(r'%arg_\d+',l))
            elif cur is None: continue
            elif l[0]=='}': values(cur,body); cur=None
            else:
                body.append(l)
                m=OV.search(l)
                if m:
                    op='neg' if m[2]=='sub' and m[4]=='0' and m[1]=='s' else m[2]; cur.ops[op,int(m[3]),'trap']+=1; continue
                m=AR.search(l)
                if m:
                    op={'lshr':'shr','ashr':'sar','udiv':'div','urem':'rem'}.get(m[1],m[1]); mode='-' if op not in('add','sub','mul') else 'trap' if 'nuw' in m[2] or 'nsw' in m[2] else 'wrap'
                    if op=='sub' and m[4]=='0': op='neg'
                    cur.ops[op,int(m[3]),mode]+=1; continue
                m=CM.search(l)
                if m:
                    cur.cmps[m[1],int(m[3])]+=1; cur.strict['< >' if m[2]=='t' else '<= >=']+=1; continue
                m=CA.search(l)
                if m:
                    a,b=int(m[2]),int(m[3])
                    if a>1 and b>1: cur.casts[{'zext':'u','sext':'s','trunc':''}[m[1]]+str(a),str(b)]+=1
                    continue
                m=CL.search(l)
                if m: cur.calls[bname(m[1])]+=1
    at={raw:f.at for v in out.values() for raw,f in v.items()};byname={}
    for v in out.values():
        for raw,f in v.items(): byname.setdefault(f.name,f.at)
    for v in out.values():
        for f in v.values(): f.args=[(c,whole(a,at.get(raw.rstrip('"'),byname.get(c)))) for (c,a),raw in zip(f.args,f.ends)]
    return {k:list(v.values()) for k,v in out.items()}
# ---- Rust
IT={'usize':('u',64),'isize':('s',64),**{f'{a}{w}':('u' if a=='u' else 's',w) for a in 'ui' for w in(8,16,32,64,128)}}
def strip_gen(s):
    o='';d=0;i=0
    while i<len(s):
        c=s[i]
        if s.startswith('::<',i) and not s.startswith('::<impl',i): d+=1;i+=3;continue
        if d:
            if c=='<': d+=1
            elif c=='>' and s[i-1]!='-': d-=1
        else: o+=c
        i+=1
    return o
def split_call(l):
    """`_3 = path(args) -> [..]` or `path(args) -> ..`: the path, without type arguments"""
    m=re.match(r'\s*(?:\S.*? = )?((?:<.*?>::|[\w:<{])\S.*)\(.*\) -> ',l)
    if not m: return None
    s=re.sub(r'^\s*\S+(?:\s*:\s*\S+)? = ','',l.strip()); d=0
    for i,c in enumerate(s):
        if c=='<': d+=1
        elif c=='>' and s[i-1] not in'-=': d-=1
        elif c=='(' and d==0: return s[:i]
    return None
def impl_of(loc,root,cache={}):
    """the type (and trait) of `<impl at FILE:LINE:COL: ..>`; None for a derive"""
    m=re.match(r'(.*?):(\d+):(\d+)',loc); p=os.path.join(root,m[1])
    if p not in cache: cache[p]=open(p).read().split('\n') if os.path.exists(p) else []
    L=cache[p]; n=int(m[2])-1
    if n>=len(L): return '?',None
    t=L[n][int(m[3])-1:]
    if not t.startswith(('impl','unsafe impl')): return None
    while '{' not in t and n+1<len(L): n+=1;t+=' '+L[n]
    t=re.sub(r'^(unsafe )?impl\s*','',t)
    if t.startswith('<'):
        d=0
        for i,c in enumerate(t):
            d+=(c=='<')-(c=='>' and t[i-1]!='-')
            if d==0: t=t[i+1:].strip();break
    t=t.split('{')[0].split(' where ')[0].strip(); tr=None
    if ' for ' in t: tr,t=t.split(' for ',1)
    return re.sub(r'<.*','',t.lstrip('&').strip()).split('::')[-1],tr and re.sub(r'<.*','',tr).strip().split('::')[-1]
def rust(mir,root='.'):
    """{(type or '', name): [F]}; the facts of closures are in `clo` of the function around them,
    because Blood compiles a closure into the instance of the function that takes it, or into its own"""
    out=collections.defaultdict(list); L=open(mir).read().split('\n'); i=0; constants(L)
    while i<len(L):
        l=L[i]
        if not l.startswith('fn '): i+=1;continue
        j=i
        while L[j]!='}': j+=1
        body=L[i:j+1]; i=j+1; h=body[0]; m=re.match(r'fn (.*?)\((?=_1|\))',h); path=m[1]; ty='';tr=None
        closure='{closure#' in path; path=re.sub(r'::\{closure#\d+\}.*','',path)
        k=re.search(r'<impl at (.*?)>',path)
        if k:
            z=impl_of(k[1],root)
            if z is None: continue
            ty,tr=z; path=path.replace(k[0],ty)
        name=path.split('::')[-1]
        if closure and out[ty,name]:
            f=out[ty,name][-1]; f.clo=f.clo or F(path); facts(f.clo,body)
        else: f=F(path); out[ty,name].append(f); f.where=path; f.trait=tr; facts(f,body)
    return out
CONSTS={}
def number(o):
    """the value of `const 5_u64`, `const true`, `const a::B`; None if it is no number or not known"""
    o=o.strip(); m=re.match(r"const (-?\d+)_[iu]\w+$",o)
    if m: return int(m[1])
    if o in('const true','const false'): return int(o=='const true')
    m=re.match(r"const (?:[\w]+::)*(\w+)$",o)
    return CONSTS.get(m[1]) if m else None
def constants(L):
    """the constants of the crate whose value is one number"""
    CONSTS.clear(); i=0; twice=set()
    while i<len(L):
        m=re.match(r'const (?:.*::)?(\w+): (?:[iu]\w+|bool) = \{',L[i])
        if m:
            j=i
            while L[j]!='}': j+=1
            z=[re.match(r'\s*_0 = (.*);$',x) for x in L[i:j]]; z=[number(x[1]) for x in z if x]
            if len(z)==1 and z[0] is not None:
                if CONSTS.get(m[1],z[0])!=z[0]: twice.add(m[1])
                CONSTS[m[1]]=z[0]
            i=j
        i+=1
    for x in twice: CONSTS.pop(x,None)
def values_rs(f,body):
    idx=set(re.findall(r'assert\((?:move|copy) (_\d+), "(?:index out of bounds|attempt to shift)','\n'.join(body)))
    n=C(); src={}; h=body[0]; f.np=len(re.findall(r'(?<![\w.])_\d+: ',h.split(' -> ')[0]))
    for l in body[1:]:
        m=re.match(r'\s*(_\d+) = (.*);$',l)
        if m: n[m[1]]+=1; src[m[1]]=m[2]
    par={'_%d'%(i+1) for i in range(f.np)}
    def desc(o,k=0):
        o=o.strip(); v=number(o)
        if v is not None: return ('n',v)
        m=re.match(r'(?:copy|move|&(?:mut )?) ?\(?\*?(_\d+)\)?$',o)
        if not m or k>4: return None
        if m[1] in par and n[m[1]]==0: return ('p',int(m[1][1:])-1)
        return desc(src[m[1]],k+1) if n[m[1]]==1 else None
    for l in body[1:]:
        l=l.strip()
        if l.startswith(('assert(','let ','debug ')) or 'SizedTypeProperties' in l or re.match(r'_\d+ = Lt\(const \S+, const',l) or l.split(' = ')[0] in idx: continue
        for a in re.findall(r'const (?:-?\d+_[iu]\w+|(?:\w+::)*[A-Z]\w*)',l):
            v=number(a)
            if v is not None: f.imm.add(v)
        m=re.match(r'switchInt\((?:move|copy) (_\d+)\)',l)
        if not(m and src.get(m[1],'').startswith('discriminant(')):
            for a in re.findall(r'(-?\d+): bb\d+',l): f.imm.add(int(a))
        if ' -> ' in l:
            c=split_call(l)
            if c:
                at=l.index(c)+len(c); a=l[at+1:l.rindex(') -> ')]
                f.args.append((c,[desc(x) for x in split_args(a)]))
def facts(f,body):
    values_rs(f,body)
    f.branches=True
    T={}
    for a,b in re.findall(r'(_\d+): (.*?)(?=, _\d+: |\) -> |\)$)',body[0]): T[a]=b
    for l in body[1:]:
        m=re.match(r'\s*let (?:mut )?(_\d+): (.*);$',l)
        if m: T[m[1]]=m[2]
    def ty(o):
        o=re.sub(r'^(copy|move) ','',o.strip())
        if o.startswith('const '):
            m=re.search(r'_([iu](?:8|16|32|64|128|size))$',o); return m[1] if m else None
        if o in T: return T[o]
        m=re.search(r': ([iu](?:8|16|32|64|128|size))\)$',o)
        if m: return m[1]
        m=re.match(r'\(\*(_\d+)\)$',o)
        if m and m[1] in T: return re.sub(r"^&('\w+ )?(mut )?",'',T[m[1]])
        m=re.match(r'\(?\*?(_\d+)\)?\[.*\]$',o)
        if m and m[1] in T:
            z=re.search(r'\[([iu](?:8|16|32|64|128|size))(;|\])',T[m[1]]); return z[1] if z else None
        return None
    idx=set(re.findall(r'assert\((?:move|copy) (_\d+), "index out of bounds','\n'.join(body)))|set(re.findall(r'assert\((?:move|copy) (_\d+), "attempt to shift','\n'.join(body)))
    amount={}; bits=set()   # `x as u32` for a shift, and `leading_zeros() as u64`: Rust needs the conversion, Blood does not have it
    for l in body[1:]:
        l=l.strip()
        if l[:1]=='(' and ' = ' in l: l='_999999 = '+l.split(' = ',1)[1]   # straight into a field: `(_4.1: u8) = move _5 as u8 (IntToInt);`
        m=re.match(r'switchInt\((.*)\) -> \[(.*)\];',l)
        if m:
            o=re.sub(r'^(copy|move) ','',m[1]); b=T.get(o)=='bool' or o.endswith(': bool)') or re.match(r'\(\*(_\d+)\)$',o) and T.get(o[2:-1],'').endswith('bool')
            f.br['if' if b else 'switch']+=1; f.br['cases']+=0 if b else m[2].count(': bb')-1
            continue
        m=re.match(r'(\S+) = (Add|Sub|Mul)WithOverflow\((.*), (.*)\);',l)
        if m:
            t=re.match(r'\((\w+), bool\)',T.get(m[1],'')); 
            if t: f.ops['neg' if m[2]=='Sub' and m[3].startswith('const 0_i') else m[2].lower(),IT[t[1]][1],'trap']+=1
            continue
        if 'SizedTypeProperties' in l: continue   # the alignment check of vec![..]
        m=re.match(r'(\S+) = (Shl|Shr|Div|Rem|Neg|Add|Sub|Mul|Lt|Le|Gt|Ge)\((.*)\);',l)
        if m:
            a=m[3]; d=0;cut=len(a)
            for i,c in enumerate(a):
                d+=(c in'([')-(c in')]')
                if c==',' and d==0: cut=i;break
            t=ty(a[:cut]) or ty(a[cut+1:]) ; op=m[2].lower(); z=re.sub(r'^ *(copy|move) ','',a[cut+1:])
            if op in('shl','shr') and z in amount: f.casts[amount[z]]-=1; f.casts+=C()
            if t not in IT:
                if t is None and op in('lt','le','gt','ge') : f.cmps['?',0]+=1
                continue
            s,w=IT[t]
            if op in('lt','le','gt','ge'):
                if m[1] not in idx: f.cmps[s,w]+=1; f.strict['< >' if op[1]=='t' else '<= >=']+=1
            elif op=='neg': f.ops['neg',w,'trap']+=1
            elif op in('add','sub','mul'): f.ops[op,w,'wrap']+=1
            else: f.ops[{'shr':'sar','div':'sdiv','rem':'srem'}.get(op,op) if s=='s' else op,w,'-']+=1
            continue
        if re.match(r'_\d+ = discriminant\(',l): bits.add(l.split(' = ')[0]); continue
        m=re.match(r'\S+ = (.*) as (\w+) \(IntToInt\);',l)
        if m:
            a,b=ty(m[1]),m[2]
            if m[1].startswith('const ') or re.sub(r'^(copy|move) ','',m[1]) in bits: continue
            if a in IT and b in IT:
                (s,w),(_,x)=IT[a],IT[b]
                if w<x: f.casts[s+str(w),str(x)]+=1; amount[l.split(' = ')[0]]=(s+str(w),str(x))
                elif w>x: f.casts[str(w),str(x)]+=1; amount[l.split(' = ')[0]]=(str(w),str(x))
            continue
        if ' -> ' not in l or l.startswith(('assert(','goto','drop(','switchInt')): continue
        c=split_call(l)
        if c is None: continue
        for z in re.findall(r'(?:[(,] ?)(?:const )?([a-z_][\w:]*(?:<[^()]*?>::\w+)?|[A-Z]\w*(?:::<.*?>)?::\w+)(?=[,)])',l[len(l.split(' = ')[0]):]):
            if not re.match(r'(copy|move|const|_\d+)$',z): f.refs[strip_gen(z)]+=1
        if re.search(r'(leading|trailing)_(zeros|ones)$|count_(ones|zeros)$|swap_bytes$',c) and 'swap' not in c: bits.add(l.split(' = ')[0])
        if re.search(r'(wrapping|unchecked|overflowing|checked)_sh[lr]$',c):
            z=re.search(r', (?:copy|move) (_\d+)\) -> ',l)
            if z and z[1] in amount: f.casts[amount[z[1]]]-=1; f.casts+=C()
        m=re.search(r'<impl ([iu]\w+)>::(wrapping|unchecked)_(add|sub|mul|neg|shl|shr)$',c) or re.search(r'()(wrapping|unchecked)_(add|sub|mul|neg|shl|shr)$',c)
        if m:
            t=m[1] if m[1] in IT else ty(re.search(r'\((.*)\) -> ',l)[1].split(', ')[0]); s,w=IT.get(t,('u',0)); op=m[3]
            if op=='sub' and re.search(r'\(const 0_i',l): op='neg'
            f.ops[('sar' if s=='s' else 'shr') if op=='shr' else op,w,'-' if op in('shl','shr') else 'wrap']+=1; continue
        m=re.search(r'<(?:std::ops::)?Range(Inclusive)?<(\w+)> as (?:Iterator|DoubleEndedIterator)>::next',c)
        if m and m[2] in IT: s,w=IT[m[2]]; f.calls['for '+('..=' if m[1] else '..')+f'{s}{w}']+=1; continue
        z=re.search(r'Range(?:Inclusive)?(?:::)?<(\w+)>>?::contains',c)
        if z and z[1] in IT: f.cmps[IT[z[1]]]+=2; f.calls['Range::contains']+=1; continue
        z=strip_gen(c)
        if re.search(r'slice::Iter(Mut)?<.*> as Iterator>::next$',c): z='for slice'
        f.calls[z]+=1
if __name__=='__main__':
    import sys
    g=blood(sys.argv[2]) if sys.argv[1]=='blood' else rust(sys.argv[2],*(sys.argv[4:5]))
    for k,v in g.items():
        n=k if isinstance(k,str) else '::'.join(k)
        if re.search(sys.argv[3],n):
            for f in v: print(n,f.where); [print('   ',x,dict(y)) for x,y in zip(('ops','casts','cmps','calls'),f.key())]
