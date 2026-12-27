"""Which system a program is built for, decided while it is translated.

Blood asks `std.os.target()` while a program runs; Rust compiles for one system. The branches of Windows and Wasm go
away, those of Linux and macOS both stay behind `cfg!`, and so does a last `else` for every other system. A condition is
only folded when it has the same value on Linux and macOS. What cannot be read is a message, never dropped.

`fold(item, warn, w)` rewrites the syntax tree of one item in place, once.

Nothing else of an item may change, and two things see to that. A truth value decides only when it comes from asking for
the system (`os=True`); a `true` or `false` of the program never does. And everything that goes is noted with its reason,
so that `fold` can count: what was there is what is left plus what was noted. If it is not, the translation stops.
"""
import collections,copy
from bparse import N
OSES=('Linux','MacOs')
NUM={'Linux':0,'MacOs':1,'Windows':2,'Wasm':3}
ASK={'linux':'Linux','macos':'MacOs','windows':'Windows','wasm':'Wasm'}
CMP={'==':lambda a,b:a==b,'!=':lambda a,b:a!=b,'<':lambda a,b:a<b,'<=':lambda a,b:a<=b,'>':lambda a,b:a>b,'>=':lambda a,b:a>=b}
def path(e):
    p=[]
    while e.k=='dot': p.append(e.name);e=e.e
    if e.k!='name': return ''
    return '.'.join([e.v]+p[::-1])
def bare(e):
    while e.k=='paren': e=e.e
    return e
def asks(e,f):
    e=bare(e);return e.k=='call' and not e.args and path(e.f)==f
def boolean(v,line): return N('bool',v='true' if v else 'false',line=line,os=True)
def isbool(e):
    e=bare(e);return {'true':True,'false':False}[e.v] if e.k=='bool' and getattr(e,'os',False) else None
def leaves(e,o=None):
    """What an expression says, counted: names, values, operators, and jumps. What this file has made does not count."""
    o=collections.Counter() if o is None else o
    if isinstance(e,N):
        if getattr(e,'os',False): return o if e.k in('bool','call','un') else leaves([v for k,v in e.__dict__.items() if isinstance(v,(N,list,tuple)) and k not in('com','trail','tail','ty','targs')],o)
        if e.k in('name','int','float','char','bool','bstr','rstr'): o[e.k,str(e.v)]+=1
        elif e.k=='str': o['str',repr([x for x in e.parts if x[0]=='s'])]+=1
        elif e.k=='dot': o['dot',e.name]+=1
        elif e.k in('bin','un','assign'): o[e.k,e.op]+=1
        elif e.k in('var','pvar','pbind'): o[e.k,str(getattr(e,'name',''))]+=1
        elif e.k in('call','index','q','return','fail','break','continue','let','for','while','loop','match','arm','is','defer','errdefer','closure','lit','assert','try','catch','coal','rng'): o[e.k]+=1
        for k,v in e.__dict__.items():
            if k not in('com','trail','tail','ty','targs') and isinstance(v,(N,list,tuple)): leaves(v,o)
    elif isinstance(e,(list,tuple)):
        for x in e: leaves(x,o)
    return o
def names(p):
    """The systems that a pattern of `std.os.target()` names, or None for one that names none."""
    if p.k in('por','palt'):
        o=[names(q) for q in getattr(p,'ps',getattr(p,'alts',[]))];return None if None in o or not o else set().union(*o)
    if p.k=='pvar' and not p.args and not p.fields and p.name[-1] in NUM: return {p.name[-1]}
    return None
def pure(e):
    e=bare(e)
    if e.k in('name','int','bool','str','char'): return True
    if e.k=='dot': return pure(e.e)
    if e.k in('bin',): return e.op not in('/','%') and pure(e.a) and pure(e.b)
    if e.k in('un','is'): return pure(e.e)
    if e.k=='index': return False
    return e.k=='call' and (path(e.f).startswith('std.os.') and path(e.f).split('.')[-1] in ('target','target_os',*ASK) or e.f.k=='dot' and e.f.name in('len','is_empty') and pure(e.f.e))
class Fold:
    def __init__(s,warn,plain): s.warn=warn;s.known=[{}];s.plain=plain;s.gone=collections.Counter();s.told=set()
    def drop(s,e,why):
        """Notes that `e` goes. `why` is the condition that decides it, or a word for what is empty after that. Calls of `std.rt` never go."""
        if not isinstance(why,str) and not(about(why) or {n.v for n in nodes(why) if n.k=='name'}&s.told or any(getattr(n,'os',False) for n in nodes(why))): raise SystemExit(f'osfold: line {getattr(e,"line",0)}: something goes for a condition that does not ask for the system')
        leaves(e,s.gone)
    def on(s,oses,line,neg=False):
        """True on the systems `oses`."""
        have=[o in oses for o in OSES]
        if have[0]==have[1]: return boolean(have[0]!=neg,line)
        q=N('call',f=N('dot',e=N('dot',e=N('name',v='std',line=line),name='os',line=line),name='linux' if have[0] else 'macos',line=line),targs=[],args=[],line=line,os=True)
        return N('un',op='!',e=q,line=line,os=True) if neg else q
    def cond(s,e):
        """A condition with everything decided that can be."""
        k=e.k;ln=e.line
        if getattr(e,'os',False): return e
        if k=='paren':
            e.e=s.cond(e.e);return e.e if isbool(e.e) is not None or bare(e.e).k=='call' else e
        if k=='name' and s.find(e.v) is not None: s.drop(e,e);return boolean(s.find(e.v),ln)
        if k=='call' and not e.args:
            p=path(e.f)
            if p.startswith('std.os.') and p[7:] in ASK: s.drop(e,e);return s.on({ASK[p[7:]]},ln)
        if k=='is' and asks(e.e,'std.os.target'):
            n=names(e.pat)
            if n is None: s.warn('a system that is not known in a condition',ln);return e
            s.drop(e,e);return s.on(n,ln)
        if k=='bin' and e.op in CMP:
            a,b,op=e.a,e.b,e.op
            if asks(b,'std.os.target_os'): a,b,op=b,a,{'<':'>','>':'<','<=':'>=','>=':'<='}.get(op,op)
            if asks(a,'std.os.target_os'):
                if bare(b).k!='int': s.warn('a system that is not a number',ln);return e
                s.drop(e,e);v=int(bare(b).v,0);yes={o for o in OSES if CMP[op](NUM[o],v)}
                # `!=` stays a denial, so that other systems take the same side as before.
                return s.on({o for o in OSES if NUM[o]==v},ln,True) if op=='!=' else s.on(yes,ln)
        if k=='un' and e.op=='!':
            e.e=s.cond(e.e);v=isbool(e.e)
            if v is None: return e
            s.drop(e,e.e);return boolean(not v,ln)
        if k=='bin' and e.op in('&&','||'):
            e.a=s.cond(e.a);e.b=s.cond(e.b);stop=e.op=='||';a,b=isbool(e.a),isbool(e.b)
            op=N('bin',op=e.op,a=None,b=None,line=ln)  # the operator alone
            if a is not None:
                if a==stop: s.drop(e,e.a);return boolean(stop,ln)
                s.drop(op,e.a);return e.b
            if b is not None and b!=stop: s.drop(op,e.b);return e.a
            if b is not None:
                if pure(e.a): s.drop(e,e.b);return boolean(stop,ln)
                s.warn('a decided condition behind one that may do something',ln)
            return e
        return s.walk(e)
    def find(s,n):
        for d in reversed(s.known):
            if n in d: return d[n]
        return None
    def walk(s,e):
        """Rewrites below `e` and answers what stands in its place."""
        if isinstance(e,list): return s.each(e)
        if isinstance(e,tuple): return tuple(s.walk(x) if isinstance(x,(N,list,tuple)) else x for x in e)
        if not isinstance(e,N): return e
        k=e.k
        if k in('bin','un','is','paren') or k=='call' and not e.args and path(e.f)[7:] in ASK: 
            if k=='paren' or k=='is' or k=='call' or k=='un' and e.op=='!' or k=='bin' and (e.op in('&&','||') or e.op in CMP):
                if k=='bin' and e.op in CMP and not(asks(e.a,'std.os.target_os') or asks(e.b,'std.os.target_os')): e.a=s.walk(e.a);e.b=s.walk(e.b);return e
                if k=='is' and not asks(e.e,'std.os.target'): e.e=s.walk(e.e);return e
                return s.cond(e)
        if k=='if': return s.branch(e)
        if k=='match' and asks(e.e,'std.os.target'): return s.choice(e)
        if k=='block': return s.block(e)
        # Only functions of the C library are provided: nothing has to end, so the braces go.
        if k=='provide' and all(s.plain(n) for n,_ in e.lays) and len(e.b.stmts)==1 and e.b.stmts[0].k=='expr': s.drop(e.lays,'provide');return s.walk(e.b.stmts[0].e)
        for a,v in list(e.__dict__.items()):
            if a not in('k','line','t0','t1','com','trail','tail','ty','pat') and isinstance(v,(N,list,tuple)): setattr(e,a,s.walk(v))
        return e
    def each(s,l):
        o=[]
        for x in l: o.append(s.walk(x) if isinstance(x,(N,list,tuple)) else x)
        return o
    def branch(s,e):
        e.c=s.cond(e.c);v=isbool(e.c)
        if v is None:
            e.b=s.walk(e.b)
            if e.els is not None:
                q=s.walk(e.els)
                e.els=None if q.k=='tuple' and not q.es and getattr(q,'os',False) else q if q.k in('if','blk') else N('blk',b=N('block',stmts=[N('expr',e=q,line=e.line,com=[],trail=None,t0=0,t1=0)]),line=e.line)
            return e
        if v:
            if e.els is not None: s.drop(e.els,e.c)
            return N('blk',b=s.walk(e.b),line=e.line,os=True)
        s.drop(e.b,e.c)
        if e.els is not None: return s.walk(e.els)
        return N('tuple',es=[],line=e.line,os=True)
    def choice(s,e):
        """`match std.os.target()`: the arm of Wasm serves the systems that nobody named."""
        arms=[];rest=None
        for a in e.arms:
            n=names(a.pat)
            if n is None or a.guard is not None:
                if a.pat.k!='pwild': s.warn('an arm that names no system',e.line)
                arms.append(a);rest=a;continue
            if n<={'Windows'}: continue
            if 'Wasm' in n and rest is None: rest=a
            if n<={'Windows','Wasm'}: continue
            arms.append(a)
        if rest is None: s.warn('no arm for other systems',e.line);return e
        if rest not in arms or names(rest.pat) is not None: arms=[a for a in arms if a is not rest]+[N('arm',pat=N('pwild',line=e.line),guard=None,body=rest.body,**{x:getattr(rest,x,None) for x in('com','trail')},line=e.line)]
        for a in e.arms:
            if not any(a is x for x in arms):
                b=any(x.body is a.body for x in arms);s.drop([N('arm'),a.pat,a.guard]+([] if b else [a.body]),e.e)
        for a in arms:
            if getattr(a.pat,'k','')=='pwild' and not any(a is x for x in e.arms): a.os=True
        for a in arms: a.body=s.walk(a.body)
        e.arms=arms;return e
    def block(s,b):
        s.known.append({});o=[]
        for i,q in enumerate(b.stmts):
            if q.k=='let' and q.e is not None and q.pat.k=='pbind':
                sys_=about(q.e);q.e=s.walk(q.e);v=isbool(q.e) if sys_ else None
                if q.els is not None: q.els=s.walk(q.els)
                s.known[-1][q.pat.name]=None
                if v is not None and not assigned(b,q.pat.name): s.known[-1][q.pat.name]=v;s.told.add(q.pat.name)
                o.append(q);continue
            full=q.k=='expr' and q.e.k=='if' and q.e.els is None and len(q.e.b.stmts)>0
            q=s.walk(q)
            if full and q.e.k=='if' and q.e.els is None and not q.e.b.stmts and pure(q.e.c): s.drop(q,'empty now');continue
            if q.k=='expr' and q.e.k=='tuple' and not q.e.es and getattr(q.e,'os',False) and q is not b.stmts[-1]: continue
            o.append(q)
            if q.k=='expr' and q.e.k=='blk' and getattr(q.e,'os',False) and q.e.b.stmts and getattr(q.e.b.stmts[-1],'e',None) is not None and q.e.b.stmts[-1].k=='expr' and q.e.b.stmts[-1].e.k in('return','fail'): s.drop(b.stmts[i+1:],q.e);break  # the rest is for the other systems
        s.known.pop();b.stmts=o;return b
def nodes(e):
    if isinstance(e,N):
        yield e
        for v in e.__dict__.values():
            if isinstance(v,(N,list,tuple)): yield from nodes(v)
    elif isinstance(e,(list,tuple)):
        for x in e: yield from nodes(x)
def root(e):
    while e.k in('paren','dot','index','mode'): e=e.e
    return e.v if e.k=='name' else None
def assigned(b,n):
    """Whether anything changes the local `n`: an assignment, or lending it as `mut`."""
    for q in nodes(b):
        if q.k=='assign' and root(q.l)==n: return True
        if q.k in('mode','arg') and getattr(q,'m',getattr(q,'mode',None))=='mut' and root(q.e)==n: return True
        if q.k=='for' and getattr(q,'mode',None)=='mut' and root(q.e)==n: return True
        if q.k=='call' and q.f.k=='dot' and root(q.f.e)==n and q.f.name not in('to_u64','to_u8','to_u32','clone'): return True
    return False
def about(e):
    """Whether `e` asks which system this is. Only such a value is decided here; `let x = false` is the program's own."""
    return any(q.k=='call' and (path(q.f) in('std.os.target','std.os.target_os') or path(q.f).startswith('std.os.') and path(q.f)[7:] in ASK) for q in nodes(e))
def concerns(it):
    """Whether an item asks for the system, or provides something. No other item is touched."""
    return any(q.k=='call' and (path(q.f) in('std.os.target','std.os.target_os') or path(q.f).startswith('std.os.') and path(q.f)[7:] in ASK) or q.k=='provide' for q in nodes([getattr(it,x,None) for x in('val','body','fns','lets')]))
def fold(it,warn,plain):
    if getattr(it,'folded',False): return
    it.folded=True;f=Fold(warn,plain)
    if not concerns(it): return
    parts=lambda: [getattr(q,x,None) for q in ([it] if it.k in('fn','const','test') else getattr(it,'fns',[])) for x in('val','body')]+[c for _,_,c in getattr(it,'lets',None) or []]
    before=leaves(parts())
    for q in ([it] if it.k in('fn','const','test') else getattr(it,'fns',[])):
        if q.k=='const': q.val=f.walk(q.val)
        elif getattr(q,'body',None) is not None: q.body=f.walk(q.body)
    if it.k=='layer': it.lets=[(a,b,f.walk(c)) for a,b,c in it.lets]
    left=leaves(parts());left.update(f.gone)
    lost=before-left;new=left-before
    if lost or new: raise SystemExit(f'osfold: {getattr(it,"name",it.k)}: the item lost {dict(list(lost.items())[:6])} and gained {dict(list(new.items())[:6])}')
