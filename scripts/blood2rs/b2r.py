"""Blood to Rust translator: resolves types locally and emits Rust."""
import share
import sys,os,re,glob,pickle,copy,collections,osfold,kept,window,texts
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from bparse import *
sys.setrecursionlimit(20000)
import paths
ROOT=paths.PINNED
HERE=os.path.dirname(os.path.abspath(__file__))
def safety(c):
    """The reason of an `unsafe` stands above the statement, or else on the line in front of it: where clippy looks and rustfmt keeps it. A byte of 0 before a digit is written so that it is not taken for an octal number."""
    c=re.sub(r'(?<!\\)((?:\\\\)*)\\0(?=[0-7])',r'\1\\x00',c)
    P=re.compile(r'[ ]*/\* (SAFETY: [^*\n]*?) \*/ unsafe\b');o=[]
    for l in c.split('\n'):
        if '/* SAFETY: ' in l:
            head=l.lstrip()
            if re.match(r'(?:let|if|match|return|break|while|\w[\w.]*(?:::\w+)*[(.=! ])',head) and ' => ' not in l.split('/* SAFETY')[0]:
                for w in dict.fromkeys(m[1] for m in P.finditer(l)): o.append('// '+w)
                l=re.sub(r'/\* SAFETY: [^*\n]*? \*/ (?=unsafe\b)','',l)
            else: l=P.sub(r'\n// \1\nunsafe',l)
        o.append(l)
    return '\n'.join(o)
class Conf:
    """What is translated: `src` directories of one namespace, and packages that other crates hold."""
    def __init__(s,name,src,ns,ext=(),skip=(),rt='heme_rt',std=False,rename=None,shared=None,outline=None,grown=False,expand=None,leaves=None,inline=None,hidden=None,raw={},zeroed=True):
        s.zeroed=zeroed  # lists of zeroes come from `rt::zeroed`, which is `unsafe`; without it every item is written
        s.raw=raw  # `extern service` of the program -> the module that has its functions, by hand
        s.grown=grown  # lists grow as in Blood (`rt::PushGrown`); for programs that keep many of them
        # Functions that Blood's compiler puts in place and Rust's does not, and constant tables whose content the optimizer must
        # not use: it makes a comparison of `TABLE[x] != 0`, and reads the table after that all the same.
        s.inline=re.compile(inline) if inline else None;s.hidden=re.compile(r'(?<![\w:&])()&('+hidden+r')\b(?!\s*[\[.])') if hidden else None
        s.leaves=dict(leaves or {})  # {(function, function that it gives a block that fails): why that may run to its end}
        # names of functions (a pattern) that Blood's compiler leaves as calls and LLVM would put into their only caller
        s.outline=re.compile(outline) if outline else None
        s.expand=re.compile(expand) if expand else None  # `@inline` of Blood that Rust leaves as a call
        s.shared=dict(shared or {});s.sharedseen=set()  # {'Type.field': why it has to be shared}: share.py
        # what the program calls itself in its messages
        a=os.path.basename(src) if isinstance(src,str) else '';s.rename=rename if rename is not None else {a:name} if isinstance(src,str) and src.startswith('apps/') else {}
        s.name=name;s.src=src if isinstance(src,list) else [src];s.ns=ns;s.ext=dict(ext);s.skip=tuple(skip);s.rt=rt;s.std=std
CONF=None
WINDOWS=[]  # where `window.py` gave several loads one range check: (file, line, what)
STDTOKS={}
# Packages outside of pkg/, without the files of them that only run in the compiler
MACROS=tuple('internal/%s.blood'%x for x in('decode','derive','derive_value','emit','plan','internal_tests'))
EXTDIR={'cli':('std/cli',False,MACROS)}
# What `blood show --expanded` prints for the derives of a program (derive.py)
EXPANDED=os.environ.get('B2R_EXPANDED') or paths.WORK+'/expanded'
INTS={'u8','u16','u32','u64','i8','i16','i32','i64'}
WID={'u8':8,'u16':16,'u32':32,'u64':64,'i8':8,'i16':16,'i32':32,'i64':64}
PRIM=INTS|{'bool','f64','f32'}
KW={'type','match','ref','box','final','priv','pub','use','mod','impl','trait','fn','where','as','dyn','static','const','unsafe','extern','crate','super','self','loop','while','for','in','if','else','return','break','continue','move','mut','let','enum','struct','async','await','yield','virtual','abstract','become','do','macro','override','typeof','unsized','try','gen'}
UNIT=('tup',[])
def P(n,*a): return ('path',n,list(a))
class Hold(tuple):
    """The type of a view that a choice gives, where some of its ways make a value: that one is kept in `own`."""
class BufT(tuple):
    """The type of a `buf`: a Vec in Rust, but `slice` of a Vec copies and `slice` of a buf borrows."""
U64=P('u64');BOOL=P('bool');STR=P('str');U8=P('u8');NEVER=('never',)
BYTES=P('Bytes')
def rn(n):
    if n=='self': return 'self_'
    return n+'_' if n in KW else n
def snake(s):
    s=re.sub(r'[^A-Za-z0-9]+','_',s).strip('_').lower()
    return ('t_'+s if s[:1].isdigit() else s)[:120].rstrip('_')

JOBS=int(os.environ.get('B2R_JOBS','2'))
def _parse1(a):
    f,sig,p,*rest=a
    strict=bool(rest and rest[0])
    if os.path.exists(p): return None
    import signal
    def late(*_): raise SyntaxErr('time limit')
    signal.signal(signal.SIGALRM,late);signal.alarm(120);sys.setrecursionlimit(20000)
    try: r=parse_file(f,sig,strict=strict)
    except Exception as x: r=str(x)[:120] or type(x).__name__
    signal.alarm(0)
    if r=='time limit': print('parsing took too long:',f,file=sys.stderr)
    t=f'{p}.{os.getpid()}'
    with open(t,'wb') as o: pickle.dump(r,o)
    os.replace(t,p)
def digest(f):
    import hashlib
    with open(f,'rb') as source: return hashlib.sha1(source.read()).hexdigest()[:12]
def own_break(pre,b):
    """Whether the text `b` of a loop with the label in `pre` has a `break` of that loop. Without one, what stands behind a `loop` cannot be reached."""
    at=[];last=0;own=re.search(r"('\w+): $",pre)
    for m in re.finditer(r'//[^\n]*|"(?:[^"\\]|\\.)*"|b?\'(?:[^\'\\]|\\.)\'|[{};]|\bbreak\b(?: (\'\w+))?',b):
        t=m[0]
        if t=='{': at.append(bool(re.search(r"(?:^|[\s:])(?:loop|while|for)\b(?!<)",b[last:m.start()])));last=m.end()
        elif t=='}': at.pop();last=m.end()
        elif t==';': last=m.end()
        elif t.startswith('break') and (m[1]==own[1] if m[1] and own else not m[1] and not any(at)): return True
    return False
def cached(key,files,sig=False,strict=False):
    """The syntax trees of `files`. Every copy of the converter shares them: a tree is named after the contents of
    the parser and of the source. `B2R_CACHE` moves the directory, `B2R_JOBS` sets the number of workers."""
    from multiprocessing import Pool
    c=os.path.join(paths.CACHE,digest(os.path.join(HERE,'bparse.py')));os.makedirs(c,exist_ok=True)
    jobs=[(f,sig,os.path.join(c,('strict_' if strict else '')+('sig_' if sig else '')+os.path.relpath(f,ROOT).replace('/','+')+'.'+digest(f)),strict) for f in files]
    old=[a for a in jobs if not os.path.exists(a[2])]
    if len(old)>4 and JOBS>1:
        with Pool(JOBS) as p: p.map(_parse1,old,chunksize=1)
    else: [_parse1(a) for a in old]
    r=[]
    for f,_,p,_ in jobs:
        with open(p,'rb') as cache: v=pickle.load(cache)
        n=os.path.relpath(f,ROOT)
        if isinstance(v,str):
            if strict: raise SyntaxErr(f'{n}: {v}')
            if not sig and not(n.startswith(('std/','pkg/verify/')) and 'quote' in open(f).read()): raise SyntaxErr(f'{n}: {v}')
            print('file without signatures:' if not n.startswith('std/') else 'std file without signatures:',n,v,file=sys.stderr);continue
        r.append((n,v))
    return r
def sources(d,tests=True,skip=()):
    fs=sorted(glob.glob(ROOT+d+'/**/*.blood',recursive=True))
    return [f for f in fs if not f.endswith('package.blood') and (tests or not f.endswith('_tests.blood')) and not os.path.relpath(f,ROOT+d).startswith(tuple(skip) or '\0')]
def load():
    std=[(f,x[0]) for f,x in cached('std',sources('std',False),not CONF.std)]
    if CONF.std: STDTOKS.update({f:x[1] for f,x in cached('std',sources('std',False),False)})
    x=os.path.join(EXPANDED,'std');fs=[f for f in sorted(glob.glob(x+'/**/*.blood',recursive=True)) if os.path.relpath(f,x).split('/')[0]!='cli']
    for f,v in cached('exp_std',fs,not CONF.std):
        n='std/expanded/'+os.path.relpath(os.path.join(ROOT,f),x);std.append((n,v[0]))
        if CONF.std: STDTOKS[n]=v[1]
    pkg={}
    if CONF.std: return std,{},{}
    strict=os.environ.get('B2R_STRICT_SOURCE')=='1'
    for d in CONF.src:
        for f,x in cached(d.replace('/','_'),sources(d,True,CONF.skip),strict=strict): pkg[os.path.relpath(f,d)]=x
    for d in CONF.src:
        x=os.path.join(EXPANDED,d)
        if os.path.isdir(x):
            fs=sorted(glob.glob(x+'/**/*.blood',recursive=True))
            for f,v in cached('exp_'+d.replace('/','_'),fs,strict=strict): pkg['expanded/'+os.path.relpath(os.path.join(ROOT,f),x)]=v
    ext={n:cached('ext_'+n,sources(*EXTDIR.get(n,('pkg/'+n,False))),strict=strict) for n in CONF.ext}
    return std,pkg,ext
def qual(t,ns,names):
    """The types of package `ns` get its name in front, so that they differ from the program's own."""
    if isinstance(t,tuple) and len(t)==3 and t[0]=='path':
        n=t[1]
        if n in names: n=ns+'.'+n
        elif n.startswith(ns+'.'): n=ns+'.'+n.split('.')[-1]
        return ('path',n,[qual(a,ns,names) for a in t[2]])
    if isinstance(t,tuple): return tuple(qual(a,ns,names) for a in t)
    if isinstance(t,list): return [qual(a,ns,names) for a in t]
    return t

def qualdef(e,ns,names):
    """`Kind.A` in a default of package `ns` as `ns.Kind.A`"""
    if isinstance(e,list): return [qualdef(x,ns,names) for x in e]
    if isinstance(e,tuple): return tuple(qualdef(x,ns,names) for x in e)
    if not isinstance(e,N): return e
    if e.k=='name' and e.v in names: return N('dot',e=N('name',v=ns,line=e.line),name=e.v,line=e.line)
    q=N(e.k);q.__dict__.update({k:v if k in('k','com','trail','line','ty') else qualdef(v,ns,names) for k,v in e.__dict__.items()});return q
def localize(it,ns,names):
    """In the item `it` of namespace `ns`, each of `names` gets the namespace in front."""
    def go(v):
        if isinstance(v,N):
            if v.k=='name' and v.v in names:
                e=N('name',v=ns.split('.')[0],line=v.line)
                for p in ns.split('.')[1:]: e=N('dot',e=e,name=p,line=v.line)
                return N('dot',e=e,name=v.v,line=v.line)
            for k,x in list(v.__dict__.items()):
                if k not in('k','com','trail','line','ns','name') or k=='name' and isinstance(x,(N,list)): v.__dict__[k]=go(x)
            return v
        if isinstance(v,list):
            if v and all(isinstance(x,str) for x in v): return ns.split('.')+v if v[0] in names else v
            v[:]=[go(x) for x in v];return v
        if isinstance(v,tuple) and v and v[0]=='path' and len(v)==3 and isinstance(v[1],str): return type(v)(('path',ns+'.'+v[1] if v[1] in names else v[1],[go(a) for a in v[2]]))
        if isinstance(v,tuple): return type(v)(go(x) for x in v) if type(v) is tuple else v
        return v
    go(it)
def package_prefix(parts):
    # Blood package namespaces may themselves contain dots. Match the
    # longest declared package, not just its first namespace component
    # (plugin.host must not be mistaken for the plugin dependency).
    names=(CONF.ns,*CONF.ext)
    hits=[n for n in names if list(parts[:len(n.split('.'))])==n.split('.')]
    return max(hits,key=lambda n:len(n.split('.'))) if hits else None
def own_path(parts): return package_prefix(parts)==CONF.ns
def external_package(parts):
    n=package_prefix(parts)
    return n if n in CONF.ext else None
def ROOTNS(): return {'std','bind',*(n.split('.')[0] for n in (CONF.ns,*CONF.ext))}
# names of heme-rt that rules use without a path
RTNAMES='Str Tape buf_reserve bytes_reserve NotFound Malformed Overflow bytes_to_str copy_bytes copy_into copy_within insert_at load_u16_be load_u16_le load_u32_be load_u32_le load_u64_be load_u64_le mul_hi remove_at set_at store_u16_be store_u16_le store_u32_be store_u32_le store_u64_be store_u64_le swap_remove_at Bytes Os target_os now_ns Scoped AllocBudget AnyError TestResult heap_allocs I16x16 I16x8 U16x16 I32x8 I8x16 I8x32 M16x16 M16x8 M32x4 M32x8 M8x16 M8x32 M8x64 U32x4 U32x8 U8x16 U8x32 U8x64 write_spare DenseId'.split()
OWNTYPES={'Ordering','Vec','Bytes','Option','Result','VecDeque'}
# Functions of the compiler that programs declare for themselves, and what heme-rt calls them.
INTRINSICS={'buf_grow_u8':'grow_u8'}
def sliced(b,a,z,m='&'):
    """`&b[a..z]`. When a bound changes `b` itself, it is worked out before `b` is lent."""
    root=re.match(r'[(&*]*(\w+)',b)
    if root and any(re.search(r'&mut '+root[1]+r'\b',q) for q in(a,z)): return f'{{ let from__ = {a or "0"}; let to__ = {z}; {m}{b}[from__..to__] }}' if z else f'{{ let from__ = {a}; {m}{b}[from__..] }}'
    return f'{m}{b}[{a}..{z}]'
def dotted(e):
    p=[]
    while e.k=='dot': p.insert(0,e.name);e=e.e
    return '.'.join([e.v]+p) if e.k=='name' else ''
def modname(n): return re.sub(r'(?<=[a-z0-9])(?=[A-Z])','_',n).lower()
def lname(n): return ''.join(n.split('.'))
def svckey(n): return re.sub(r'(?<=[a-z0-9])(?=[A-Z])','_',n).upper()
# Stands for the version of the package in a text, until `with_version` writes the file.
VERSION_MARK='\ue0f0'
def versioned(pkg):
    """A program tells the version of its package, not that of the release of Blood. Finds the constants that hold the number,
    alone or behind the name of the program, and marks it there and wherever a text has the name and that number. Returns the numbers."""
    names=list(CONF.rename.values())
    if not names: return []
    head='(?<![\\w/.-])(?:'+'|'.join(re.escape(n) for n in names)+') ';got=[]
    for f in pkg:
        for it in pkg[f][0]:
            if it.k!='const' or 'VERSION' not in it.name or it.val is None or it.val.k!='str' or any(k!='s' for k,_ in it.val.parts): continue
            v=''.join(p for _,p in it.val.parts);m=re.fullmatch(f'({head})?(\\d+\\.\\d+\\.\\d+)(\\\\n)?',v)
            if m: it.val.parts=[('s',(m[1] or '')+VERSION_MARK+(m[3] or ''))];got.append(m[2])
    # `VERSION == "0.1.3"`: in a comparison with such a constant the number alone is meant
    known={it.name.split('.')[-1] for f in pkg for it in pkg[f][0] if it.k=='const' and it.val is not None and it.val.k=='str' and any(VERSION_MARK in p for k,p in it.val.parts if k=='s')}
    for f in pkg:
        for n in walk(pkg[f][0]):
            if n.k=='bin' and n.op in('==','!='):
                for a,b in((n.a,n.b),(n.b,n.a)):
                    if a.k in('name','dot') and (a.v if a.k=='name' else a.name) in known and b.k=='str' and len(b.parts)==1 and b.parts[0][1] in got: b.parts=[('s',VERSION_MARK)]
    for v in set(got):
        q=re.compile(f'((?:(?<=\\\\[nrt])|(?<![\\w/.-]))(?:{"|".join(re.escape(n) for n in names)}) ){re.escape(v)}(?![\\w.-]*\\d)')
        for f in pkg:
            for n in walk(pkg[f][0]):
                if n.k=='str': n.parts=[(k,q.sub(lambda m:m[1]+VERSION_MARK,p) if k=='s' else p) for k,p in n.parts]
                elif n.k in('bstr','rstr') and isinstance(n.v,str) and q.search(n.v): raise SystemExit(f'{f}: the version in a text of bytes')
    return got
def with_version(c):
    """Turns each text with the mark into `concat!`, which stands wherever a literal does, or into `env!` when it is all of the text."""
    while VERSION_MARK in c:
        at=c.index(VERSION_MARK);edge=lambda i:c[i]=='"' and (len(c[:i])-len(c[:i].rstrip('\\')))%2==0
        i=next(k for k in range(at,-1,-1) if edge(k));j=next(k for k in range(at,len(c)) if edge(k))
        e='env!("CARGO_PKG_VERSION")';ps=c[i+1:j].split(VERSION_MARK);l=[]
        for n,p in enumerate(ps):
            if n: l.append(e)
            if p: l.append(f'"{p}"')
        c=c[:i]+(l[0] if len(l)==1 else f'concat!({", ".join(l)})')+c[j+1:]
    return c
def once(f,name):
    """Whether a function calls its callback `name` at one place that runs at most once, and does nothing else with it. The caller may then
    give up what the callback holds."""
    if f.body is None or sum(1 for m in walk([f.body]) if m.k=='name' and m.v==name)!=1: return False
    def at(n,ok):
        if isinstance(n,N):
            if n.k=='call' and n.f.k=='name' and n.f.v==name: return ok
            return any(at(v,ok and n.k not in('closure','for','while','loop')) for k,v in n.__dict__.items() if k not in('com','tail','trail','ty','targs'))
        return isinstance(n,(list,tuple)) and any(at(x,ok) for x in n)
    return at(f.body,True)
def _escapes(n):
    """whether a failure leaves this code: a `?` or `fail` outside of `try` and of closures"""
    if isinstance(n,N):
        if n.k in('q','fail'): return True
        if n.k in('closure','try','catch'): return n.k=='catch' and any(_escapes(a) for a in getattr(n,'arms',None) or [])
        return any(_escapes(v) for k,v in n.__dict__.items() if k not in('com','tail','trail','ty','targs'))
    return isinstance(n,(list,tuple)) and any(_escapes(x) for x in n)
def namespace_collision_needed(pkg):
    """Detect source collisions that the legacy flat index cannot preserve.

    The bounded canonical bridge runs only for a collision requiring it.
    Keep existing test-helper namespace dispatch and ordinary Heme generation
    unchanged; private bindings in different production files must not be
    silently merged even when their canonical path is the same.
    """
    groups=collections.defaultdict(list)
    for file,(items,_) in pkg.items():
        for it in items:
            if it.k not in ('struct','enum','alias','const','fn'):continue
            parts=it.name.split('.')
            if it.k=='fn' and len(parts)>1 and parts[-2][:1].isupper():continue
            short=parts[-1]
            # Types/aliases have one spelling even across test namespaces;
            # old test-only free functions are dispatched by World.enter.
            production=not file.endswith('_tests.blood')
            space='value' if it.k in ('fn','const') else 'type'
            full=it.name if it.name.startswith(it.ns+'.') else '.'.join(x for x in (it.ns,it.name) if x)
            private_file=file if getattr(it,'vis','')=='priv' else ''
            groups[(space,rn(short))].append((full,private_file,production))
    for (space,_),rows in groups.items():
        if space=='value':rows=[r for r in rows if r[2]]
        if len({r[:2] for r in rows})>1:return True
    return False


def lower_strict_namespace(pkg,conf,root):
    """Apply the bounded, checked-source namespace bridge, before indexing."""
    from pathlib import Path
    from namespace_lower import SourceInput,lower_package,LoweringError
    if conf.ext or conf.shared:
        raise LoweringError('cross-package/shared namespace rename requires checked dependency alias propagation')
    if any(f.startswith('expanded/') for f in pkg):
        raise LoweringError('namespace rename of compiler-expanded source is not available')
    data=[];files={}
    for file,(items,_) in pkg.items():
        found=[(Path(src)/file).as_posix() for src in conf.src if (Path(root)/src/file).is_file()]
        if len(found)!=1:raise LoweringError('ambiguous original byte source: '+file)
        rel=found[0]
        files[rel]=file
        data.append(SourceInput(rel,(Path(root)/rel).read_bytes(),items,conf.ns))
    lowered=lower_package(data,preserve_show_names=True)
    if not lowered.aliases:raise LoweringError('source collision has no reviewed alias allocation')
    if set(lowered.aliases.values()) & (set(RTNAMES)|PRIM|KW):
        raise LoweringError('namespace alias conflicts with reserved runtime identifier')
    for path,items in lowered.items.items():
        file=files[path]
        pkg[file]=(list(items),pkg[file][1])
    return lowered,files


class World:
    def through(s):
        """A callback without `fails` in its type may still fail, and then the failure passes through the function that calls it. Such a
        function gets the error as a parameter, and the calls on the way a `?`. All other calls of it stay as they are."""
        ix=collections.defaultdict(list);s.passes=set();E=('path','E9',[])
        # A crate that uses the package has to know its signatures: they are kept beside the converter.
        import json
        if os.environ.get('B2R_STRICT_SOURCE')=='1':
            # External target staging must never update tracked generator
            # metadata. A shared staged file keeps package-graph callback
            # discoveries local to this new exact-input workspace.
            made=os.environ.get('B2R_MADE')
            at=os.path.join(made,'callback-passes.json') if made else None
        else:
            at=os.path.join(os.path.dirname(os.path.abspath(__file__)),'passes.json')
        kept={}
        if at and os.path.exists(at):
            with open(at,encoding='utf-8') as file:
                kept=json.load(file)
        for fs in s.ext.values():
            for _,v in fs:
                for i in v[0]:
                    ps=kept.get(f'{i.ns}|{i.name}') if i.k=='fn' else None
                    if ps:
                        for p in i.params:
                            if p.name in ps: p.ty=tuple(p.ty[:3])+(E,)
                        i.fails=i.fails or [E]
        its=[i for v in s.pkg.values() for i in v[0] if i.k in('fn','test') and getattr(i,'body',None) is not None]
        for i in its:
            if i.k=='fn' and i.name.split('.')[-1] in {g for _,g in CONF.leaves}: continue  # `Conf.leaves` says how its callback ends
            if i.k=='fn' and any(p.ty and p.ty[0]=='fn' and not p.ty[3] for p in i.params): ix[i.name.split('.')[-1]].append(i)
        if not ix: return
        def ask(m):
            m2=N('call');m2.__dict__.update(m.__dict__);l=getattr(m,'line',0);m.__dict__.clear();m.k='q';m.e=m2;m.line=l;m2.asked=True
        def last(e): return e.name if e.k=='dot' else e.v if e.k=='name' else None
        again=True
        while again:
            again=False
            for i in its:
                mine={p.name for p in getattr(i,'params',None) or [] if getattr(p,'ty',None) and p.ty[0]=='fn' and p.ty[3]==E}
                for m in list(walk([i.body])):
                    if m.k!='call' or getattr(m,'asked',False): continue
                    n=last(m.f)
                    if m.f.k=='name' and n in mine: ask(m);again=True;continue
                    for g in ix.get(n,()):
                        hit=[]
                        for j,a in enumerate(m.args):
                            z=a.e
                            if not(z.k=='closure' and _escapes(z.body) or z.k=='name' and z.v in mine): continue
                            q=next((p for p in g.params if p.name==a.name),None) if a.name else g.params[len(g.params)-len(m.args)+j] if len(m.args)<=len(g.params) else None
                            fs=[p for p in g.params if p.ty and p.ty[0]=='fn']
                            if (q is None or q.ty[0]!='fn') and len(fs)==1: q=fs[0]
                            if q is not None and q.ty and q.ty[0]=='fn' and (not q.ty[3] or q.ty[3]==E): hit.append(q)
                        if not hit: continue
                        for q in hit:
                            if not q.ty[3]: q.ty=tuple(q.ty[:3])+(E,);again=True
                        if not g.fails: g.fails=[E]
                        s.passes.add(g.name);ask(m);again=True;break
        if s.passes:
            for i in its:
                if i.k=='fn' and i.name in s.passes: kept[f'{i.ns}|{i.name}']=[p.name for p in i.params if p.ty and p.ty[0]=='fn' and p.ty[3]==E]
            if at:
                with open(at,'w',encoding='utf-8') as file: json.dump(kept,file,indent=1,sort_keys=True)
    def __init__(s):
        s.grown=CONF.grown
        s.std,s.pkg,s.ext=load()
        if os.environ.get('B2R_CHECKED_FACTS'):
            from checked_facts import snapshot_source_nodes
            s.original_source_nodes={f:snapshot_source_nodes(v[0],walk) for f,v in s.pkg.items()}
        s.canonical_routes=None
        if os.environ.get('B2R_CANONICAL_CATALOG'):
            from canonical_routes import configured
            s.canonical_routes=configured(s,CONF,ROOT)
        s.namespace_lowering=None
        if not CONF.std and os.environ.get('B2R_STRICT_SOURCE')=='1' and namespace_collision_needed(s.pkg):
            from namespace_lower import LoweringError
            try:s.namespace_lowering,s.namespace_source_files=lower_strict_namespace(s.pkg,CONF,ROOT)
            except LoweringError as exc:raise SystemExit('canonical namespace lowering refused: '+str(exc)) from exc
        s.testtraits();s.through()
        for f,its in s.std:
            for it in its:
                if it.ns=='bind' and not f.endswith('_tests.blood'): it.ns='std.bind'
        every=s.std+[(f,v[0]) for f,v in s.pkg.items()];names=set(NATIVE)
        for f,its in every:
            for it in its:
                if it.k=='service':
                    it.foreign=getattr(it,'ext',False)
                    if it.foreign: names|={it.name,'std.'+it.name,'std.sys.'+it.name}
        for f,its in every:
            for it in its:
                if it.k=='fn' and it.name.endswith('signal_wait_sliced'): it.params[1].ty=it.params[1].ty[:3]+(P('IoError'),)
                it.unfolded=u=[];osfold.fold(it,lambda m,l,f=f,u=u: u.append(f'{f}:{l}: {m}'),names.__contains__)
                for x in getattr(it,'fns',None) or []: x.unfolded=u
        for a,b in CONF.rename.items():
            q=re.compile(r'(?:(?<![\w/.-])|(?<=(?<!\\)\\[nrt]))'+re.escape(a)+r'(?![\w-]|\.v\d)')  # `bbench.v1` names a format, which files of Blood have as well
            for f in s.pkg:
                for n in walk(s.pkg[f][0]):
                    if n.k=='str': n.parts=[(k,q.sub(b,v) if k=='s' else v) for k,v in n.parts]
                    elif n.k in('bstr','rstr'): n.v=q.sub(b,n.v)
        s.versions=versioned(s.pkg)
        s.fn={};s.meth={};s.struct={};s.enum={};s.const={};s.variants=collections.defaultdict(list);s.copy=set();s.trait_m={};s.alias={};s.traits=set();s.tstat={};s.refined=set();s.lazy=set();s.stdt={}
        s.shows=set();s.impls=collections.defaultdict(list);s.byns={};s.nsmain={};s.user=set();s.service={};s.layer={};s.svcs=set();s.svcfull={};s.bundle={}
        pri=lambda f:0 if re.match(r'std/(vec|bytes|option|result|text|slice|num|sys|os|map|crypto|simd|ord|core|mem|path)\b',f) else 1
        for f,its in sorted(s.std,key=lambda x:(pri(x[0]),x[0])): s.index(its,f,False)
        for f in s.pkg:
            if not f.endswith('_tests.blood'): s.index(s.pkg[f][0],f,True)
        for f in s.pkg:
            if f.endswith('_tests.blood'): s.index(s.pkg[f][0],f,True)
        s.bind_service_helpers()
        own=collections.defaultdict(set)
        for q in s.stdt:
            a,n=q.rsplit('.',1)
            if n in s.struct and s.struct[n] is not s.stdt[q] or n in s.enum and s.enum[n] is not s.stdt[q]: own[a].add(n)
        for _,its in s.std:
            for it in its:
                if own.get(it.ns): localize(it,it.ns,own[it.ns])
        for _,its in s.std:
            for it in its:
                if it.k=='struct' and it.name=='std.sys.Output': s.struct['ProcOutput']=it
        for n,fs in s.ext.items(): s.indexext(n,fs)
        s.namespaces();s.constfns();s.sstr=set()
        def texts(t):
            t=s.norm(t)
            if not isinstance(t,tuple): return False
            if t[0]=='tup' and any(isinstance(q,tuple) and q[0]=='arr' and q[1]==STR for q in t[1]): return True
            if t[0]=='path' and t[1] in s.struct and t[1] in s.user and not str(getattr(s.struct[t[1]],'file','')).endswith('_tests.blood') and any(s.norm(f.ty)==STR for f in s.struct[t[1]].fields): return True
            return any(texts(a) if isinstance(a,tuple) else isinstance(a,list) and any(texts(q) for q in a if isinstance(q,tuple) and q[0]!='num') for a in t[1:])
        for k,c in s.const.items():
            if getattr(c,'user',False) and str(getattr(c,'file','')).endswith('_tests.blood') and c.ty is not None and texts(c.ty): c.lazy=True;s.lazy.add(k)
        marked=set()  # a type may hold itself
        def mark(t):
            t=s.norm(t)
            if not isinstance(t,tuple) or repr(t) in marked: return
            marked.add(repr(t))
            if t[0]=='path' and t[1] in s.enum and t[1] in s.user and t[1] not in s.sstr and any(s.norm(y)==STR for v in s.enum[t[1]].variants for _,y in v.fields): s.sstr.add(t[1])
            if t[0]=='path' and t[1] in s.struct and (t[1] in s.user or CONF.std) and t[1] not in s.sstr:
                if any(s.norm(f.ty)==STR for f in s.struct[t[1]].fields): s.sstr.add(t[1])
                for f in s.struct[t[1]].fields: mark(f.ty)
            for a in t[1:]:
                if isinstance(a,tuple): mark(a)
                elif isinstance(a,list): [mark(q) for q in a if isinstance(q,tuple) and q[0]!='num']
        for c in s.const.values():
            if (getattr(c,'user',False) or CONF.std) and not getattr(c,'lazy',False): mark(c.ty)
        if CONF.std:  # what its functions answer is built from literals too
            for c in s.const.values():
                if c.val is not None and not getattr(c,'lazy',False):
                    for f in s.calls(c):
                        if f.ret: mark(s.norm(f.ret))
        # A rule may write a function of the runtime by its bare name; if the program defines that name, it needs `rt::`.
        own={n.split('.')[-1] for n,f in s.fn.items() if f.user}&set(RTNAMES)
        if own:
            pat=re.compile(r'^((?:&mut |[&*(])*)('+'|'.join(sorted(own))+r')\(')
            def fixed(h):
                def g(*a):
                    r=h(*a)
                    if isinstance(r,R): r.c=pat.sub(r'\1rt::\2(',r.c)
                    return r
                return g
            for tab in (STDFN,METHOD):
                for k,h in list(tab.items()):
                    if h: tab[k]=fixed(h)
        s.lt=set()
        ch=True
        while ch:
            ch=False
            for n,d in list(s.struct.items())+list(s.enum.items()):
                if n in s.lt or n not in s.user and not (CONF.std and getattr(d,'file','').startswith(('std/text','std/json','std/bytes')) or getattr(d,'file','')=='std/bytes/cursor.blood'): continue
                ts=[x.ty for x in d.fields] if d.k=='struct' else [t for v in d.variants for _,t in v.fields]
                if any(s.borrows(t) for t in ts): s.lt.add(n);ch=True
    def testtraits(s):
        ty=[it for f in s.pkg for it in s.pkg[f][0] if it.k in('struct','enum')];short=collections.Counter(it.name.split('.')[-1] for it in ty)
        long={it.name:it.name.replace('.','') for it in ty if '.' in it.name and not own_path(it.name.split('.')) and short[it.name.split('.')[-1]]>1}
        def chain(x):
            if x.k=='name': return x.v
            if x.k=='dot' and isinstance(x.e,N): c=chain(x.e);return c and c+'.'+x.name
        def flat(x):
            if isinstance(x,N):
                if x.k in('struct','enum') and x.name in long: x.name=long[x.name]
                if x.k=='dot' and chain(x) in long: return N('name',v=long[chain(x)],line=getattr(x,'line',0))
                for a,v in list(x.__dict__.items()):
                    if a not in('attrs','com'): x.__dict__[a]=flat(v)
                return x
            if type(x) is str: return long.get(x,x) if '.' in x else next((x.replace(a,b) for a,b in long.items() if x.startswith(a+'.')),x)
            if type(x) is tuple: return tuple(flat(a) for a in x)
            if type(x) is list:
                for a,b in long.items():
                    p=a.split('.')
                    if [y for y in x[:len(p)] if type(y) is str]==p: x=[b]+x[len(p):]
                return [flat(a) for a in x]
            return x
        if long:
            for v in s.pkg.values(): v[0][:]=[flat(o) for o in v[0]]
        its=[(f,it) for f in s.pkg for it in s.pkg[f][0] if it.k=='trait'];name=lambda it:it.tr[1].split('.')[-1];s.renamed=set()
        for f,it in its:
            if not f.endswith('_tests.blood') or not any(name(o)==name(it) and o.ns!=it.ns for _,o in its): continue
            old,ns=name(it),it.ns;new=old+'Of'+''.join(x.capitalize() for x in re.split(r'[._]',ns)[1:]);s.renamed.add(new)
            def ren(x):
                if isinstance(x,N):
                    if x.k=='name' and x.v==old: x.v=new
                    for a,v in list(x.__dict__.items()):
                        if a not in('attrs','com'): x.__dict__[a]=ren(v)
                    return x
                if type(x) is tuple and len(x)==3 and x[0]=='path' and x[1] in(old,ns+'.'+old): return ('path',new,[ren(a) for a in x[2]])
                if type(x) is tuple: return tuple(ren(a) for a in x)
                if type(x) is list: return [ren(a) for a in x]
                return x
            for v in s.pkg.values():
                for i,o in enumerate(v[0]):
                    if o.ns==ns: v[0][i]=ren(o)
    def namespaces(s):
        """Finds what two namespaces of the program both define. Functions of tests may share a name: `enter` switches them."""
        at=collections.defaultdict(set)
        for f in s.pkg:
            for it in s.pkg[f][0]:
                if it.k in('struct','enum','const','alias') and '.' not in it.name and it.ns: at[(it.k!='const',it.name)].add(it.ns)
        two=sorted(n for (_,n),v in at.items() if len(v)>1)
        if two: raise SystemExit('types or constants of the same name in several namespaces: '+', '.join(two[:20]))
        n=collections.Counter(x for ns,d in s.byns.items() if not ns.startswith(CONF.ns+'.internal') for x in d)
        s.shared={x for x,k in n.items() if k>1};s.nsmain=dict(s.fn)
        for x in s.shared:
            if sum(1 for ns,d in s.byns.items() if x in d and not all_tests(d[x])) > 1: raise SystemExit('function of the same name in several namespaces outside of tests: '+x)
    def enter(s,ns):
        """Names in a file of namespace `ns` mean its own functions first."""
        for x in s.shared:
            it=s.byns.get(ns,{}).get(x)
            if it is not None: s.fn[x]=it
            elif x in s.nsmain: s.fn[x]=s.nsmain[x]
    def deep(s):
        """The types that get a `Drop`: enums that reach themselves through lists and boxes, and structs that do so without one of those."""
        if hasattr(s,'deepset'): return s.deepset
        own={n:d for tab in(s.enum,s.struct) for n,d in tab.items() if not d.gen and n not in s.copy}
        own.update({n:d for n,d in s.stdt.items() if '.' in n and n.split('.')[-1] in s.user and not d.gen and n not in s.copy})  # beside one of the program
        def names(t,out):
            if not isinstance(t,tuple) or not t: return out
            if t[0]=='path':
                if t[1] in own: out.add(t[1])
                for a in t[2]: names(a,out)
            elif t[0]=='tup':
                for a in t[1]: names(a,out)
            elif t[0]=='arr': names(t[1],out)
            return out
        def types(d): return [f.ty for f in d.fields] if d.k=='struct' else [t for v in d.variants for _,t in v.fields]
        edge={n:set().union(*[names(s.norm(t),set()) for t in types(d)]) for n,d in own.items()};s.deepset=set()
        def reach(n,to,off):
            seen=set();q=[n]
            while q:
                for m in edge[q.pop()]:
                    if m==to: return True
                    if m not in seen and m not in off: seen.add(m);q.append(m)
            return False
        s.reaches=lambda n,to: n==to or n in own and reach(n,to,s.deepset-{n})
        for k in('enum','struct'):
            for n,d in own.items():
                if d.k==k and reach(n,n,set(s.deepset)): s.deepset.add(n)
        return s.deepset
    def callee(s,p,ns):
        """the function that the path `p` names in the namespace `ns`"""
        return s.fn.get('.'.join(p)) or s.fn.get(ns+'.'+p[-1]) or (s.fn.get(p[-1]) if len(p)==1 or own_path(p) else None) or (s.meth.get((p[-2],p[-1])) if len(p)>1 else None)
    def writes(s,f,i):
        """The fields of its parameter `i` that `f` may change, `*` for all of them."""
        if not hasattr(s,'wrote'): s.wrote={}
        k=(id(f),i)
        if k in s.wrote: return s.wrote[k]
        if f.body is None or i>=len(f.params): return {'*'}
        s.wrote[k]=set()
        while True:  # functions that call each other settle after some rounds
            before={a:set(b) for a,b in s.wrote.items()};s.fresh=set()
            s.scan(f,i)
            if before==s.wrote: return s.wrote[k]
    def scan(s,f,i):
        if (id(f),i) in s.fresh: return s.wrote[(id(f),i)]
        s.fresh.add((id(f),i));s.wrote.setdefault((id(f),i),set());t=s.touched([f.body],f.params[i].name,getattr(f,'ns',''),s.scan);s.wrote[(id(f),i)].update(t)
        return s.wrote[(id(f),i)]
    def touched(s,ns,root,at,into=None):
        """The fields of `root` that the nodes `ns` may change."""
        o=set();into=into or s.writes
        def lend(e,to):
            r,f=rootpath(e)
            if r!=root: return
            if f is not None: o.add(f)
            elif to is None: o.add('*')
            else: o.update(into(*to))
        for n in walk(ns):
            if n.k=='assign': lend(n.l,None)
            elif n.k=='mode' and n.m in('mut','move'): lend(n.e,None)
            elif n.k in('for','match') and getattr(n,'mode',getattr(n,'mv','')) in('mut','move'): lend(n.e,None)
            elif n.k=='call':
                p=[];e=n.f
                while e.k=='dot': p.insert(0,e.name);e=e.e
                if e.k=='name': p.insert(0,e.v)
                own=rootpath(n.f.e)[0]==root if n.f.k=='dot' else False
                d=None if own or not p else s.callee(p,at)
                off=0
                if own:
                    c=[m for (_,b),m in s.meth.items() if b==n.f.name]
                    if not c or any(m.params and m.params[0].mode!='' for m in c):
                        c=[m for m in c if m.user];lend(n.f.e,(c[0],0) if len(c)==1 and rootpath(n.f.e)[1] is None else None)
                elif d is not None and len(d.params)==len(n.args)+1 and d.params[0].name=='self': off=1
                for j,a in enumerate(n.args):
                    if a.mode not in('mut','move'): continue
                    j=next((k for k,q in enumerate(d.params) if q.name==a.name),None) if d is not None and a.name else j+off
                    lend(a.e,(d,j) if d is not None and d.body is not None and j is not None and j<len(d.params) and a.mode=='mut' else None)
        return o
    def constfns(s):
        """Functions that constants call have to be `const fn`."""
        q=[(c,getattr(c,'ns','')) for c in s.const.values() if c.val is not None];seen=set()
        while q:
            it,ns=q.pop()
            for n in walk(it.val if it.k=='const' else it.body):
                if n.k!='call': continue
                p=[];e=n.f
                while e.k=='dot': p.insert(0,e.name);e=e.e
                if n.f.k=='dot':
                    f=s.fn.get('std.u64.'+n.f.name)
                    if f is not None and f.body is not None and id(f) not in seen: seen.add(id(f));f.constfn=True;q.append((f,getattr(f,'ns','')))
                if e.k!='name': continue
                p.insert(0,e.v);f=s.fn.get('.'.join(p)) or s.fn.get(ns+'.'+p[-1]) or (s.fn.get(p[-1]) if len(p)==1 or own_path(p) else None) or (s.meth.get((p[-2],p[-1])) if len(p)>1 and p[-2] in s.user else None)
                if f is None or id(f) in seen or f.body is None: continue
                seen.add(id(f));f.constfn=True;q.append((f,getattr(f,'ns','')))
        s.lazy=set()
        heap=lambda t:isinstance(t,tuple) and (t[0]=='path' and t[1].split('.')[-1] in('str','Vec','buf','Bytes','Map','Set') or any(heap(a) if isinstance(a,tuple) else isinstance(a,list) and any(heap(z) for z in a if isinstance(z,tuple)) for a in t[1:]))
        heap0=heap;busy=set()
        def heap(t):
            # A type of the program that holds such a value, too
            if heap0(t): return True
            q=s.norm(t) if t is not None else None
            if not isinstance(q,tuple) or q[0]!='path' or q[1] in busy or q[1] not in s.user: return False
            d=s.struct.get(q[1]) or s.enum.get(q[1])
            if d is None: return False
            busy.add(q[1])
            try: return any(heap(z) for z in ([f.ty for f in d.fields] if d.k=='struct' else [y for v in d.variants for _,y in v.fields]))
            finally: busy.discard(q[1])
        def value(e):
            while e.k=='paren': e=e.e
            if e.k=='lit': return True
            if e.k!='call': return False
            p=dotted(e.f).split('.');f=s.fn.get('.'.join(p)) or (s.meth.get((p[-2],p[-1])) if len(p)>1 else None) or s.fn.get(p[-1]) or s.trait_m.get(p[-1])
            t=s.norm(f.ret) if f is not None else None
            return bool(t) and t[0]=='path' and t[1] in s.user
        # `==` of a struct is a function of a trait, which is not const in Rust
        compares=lambda b:any(m.k=='bin' and m.op in('==','!=') and (value(m.a) or value(m.b)) for m in walk(b))
        def calls(it):
            for n in walk(it.val if it.k=='const' else it.body):
                if n.k=='call':
                    p=[];e=n.f
                    while e.k=='dot': p.insert(0,e.name);e=e.e
                    if e.k=='name': p.insert(0,e.v)
                    f=s.fn.get('.'.join(p)) or s.fn.get(getattr(it,'ns','')+'.'+p[-1]) or s.fn.get(p[-1]) or (s.meth.get((p[-2],p[-1])) if len(p)>1 and p[-2] in s.user else None) or s.fn.get('std.u64.'+p[-1]) if p else None
                    if f is not None and f.body is not None: yield f
        def bad(f,seen):
            if id(f) in seen: return False
            seen.add(id(f))
            if any(m.k=='call' and re.match(r'std\.(simd\.|bytes\.(load|store)_)',dotted(m.f)) for m in walk(f.body)) or compares(f.body): return True  # vectors and words are not const in Rust
            if heap(f.ret) or any(heap(p.ty) and not(p.mode=='' and s.norm(p.ty)==STR) for p in f.params) or any(m.k=='let' and m.ty and heap(m.ty) or m.k in('q','try','catch') for m in walk(f.body)): return True
            return any(bad(c,seen) for c in calls(f))
        for k,c in s.const.items():
            if c.val is not None and (getattr(c,'user',False) and compares(c.val) or any(bad(f,set()) for f in calls(c)) or CONF.std and str(getattr(c,'file','')).endswith('_tests.blood') and any(True for _ in calls(c))): s.lazy.add(k);c.lazy=True
            if CONF.std and k.split('.')[-1] in('ERRNO_SPECS','ERRNO_ROWS'): s.lazy.add(k);c.lazy=True  # texts in the cases of an enum
        ok=set()
        def keep(f):
            if id(f) in ok: return
            ok.add(id(f));[keep(c) for c in calls(f)]
        for c in s.const.values():
            if c.val is not None and not getattr(c,'lazy',False): [keep(f) for f in calls(c)]
        for f in [*s.fn.values(),*s.meth.values()]:
            if getattr(f,'constfn',False) and id(f) not in ok: f.constfn=False
        s.calls=calls;s.conststd=set()
        def stdcalls(it):
            t=s.norm(it.ty) if it.k=='const' else None
            for n in walk(it.val if it.k=='const' else it.body):
                if n.k!='call': continue
                p=[];e=n.f
                while e.k=='dot': p.insert(0,e.name);e=e.e
                if e.k=='name': p.insert(0,e.v)
                f=s.fn.get('.'.join(p)) or (s.fn.get('std.u64.'+p[-1]) if p else None) or (s.meth.get((t[1],n.f.name)) if n.f.k=='dot' and t and t[0]=='path' else None)
                if f is not None and f.body is None: s.conststd.add(f.full)
        for it in [c for c in s.const.values() if c.val is not None and getattr(c,'user',False) and not getattr(c,'lazy',False)]+[f for f in [*s.fn.values(),*s.meth.values()] if getattr(f,'constfn',False)]: stdcalls(it)
    def indexext(s,ns,fs):
        names={it.name.split('.')[-1] for _,(its,_) in fs for it in its if it.k in('struct','enum')}
        q=lambda t:qual(t,ns,names)
        s.extc=getattr(s,'extc',set())|{ns+'.'+it.name.split('.')[-1] for _,(its,_) in fs for it in its if it.k=='service' and it.ext}
        for f,(its,_) in fs:
            for it in its:
                for p in getattr(it,'params',None) or []:
                    if getattr(p,'default',None) is not None: p.default=qualdef(p.default,ns,names)
                if it.k=='struct':
                    for x in it.fields:
                        if getattr(x,'default',None) is not None: x.default=qualdef(x.default,ns,names)
                it.file=f;it.user=False;n=it.name.split('.')[-1] if hasattr(it,'name') else ''
                if it.k in('struct','enum'):
                    k=ns+'.'+n;(s.struct if it.k=='struct' else s.enum)[k]=it
                    for x in (it.fields if it.k=='struct' else []): x.ty=q(x.ty)
                    for v in (it.variants if it.k=='enum' else []): v.fields=[(a,q(t)) for a,t in v.fields]
                    if any(a[0]=='derive' and 'Copy' in a[1].split() for a in it.attrs): s.copy.add(k)
                elif it.k=='fn':
                    for p in it.params: p.ty=q(p.ty)
                    it.ret=q(it.ret);it.fails=[q(t) for t in it.fails];ps=it.name.split('.');it.internal=False
                    if len(ps)>=2 and ps[-2][:1].isupper(): s.meth[(ns+'.'+ps[-2],ps[-1])]=it;it.full=ns+'.'+ps[-2]+'.'+ps[-1]
                    else: it.full=ns+'.'+n
                    s.fn[it.full]=it
                elif it.k=='service' and not it.ext and not CONF.std and os.environ.get('B2R_STRICT_SOURCE')=='1':
                    # Generated dependencies expose both direct dispatch and
                    # helper functions through the same lower-case module.
                    owner=ns+'.'+n
                    s.svcs.add(owner)
                    for fn in it.fns:
                        fn.file=f;fn.user=False;fn.internal=False
                        fn.full=owner+'.'+fn.name.split('.')[-1]
                        for p in fn.params:
                            p.ty=q(p.ty)
                            if getattr(p,'default',None) is not None: p.default=qualdef(p.default,ns,names)
                        fn.ret=q(fn.ret);fn.fails=[q(t) for t in fn.fails]
                        s.fn[fn.full]=fn
                elif it.k=='const': it.ty=q(it.ty);s.const[ns+'.'+n]=it
                elif it.k=='alias': s.alias[ns+'.'+n]=q(it.ty)
                elif it.k=='trait':
                    for m in it.fns:
                        for p in m.params: p.ty=q(p.ty)
                        m.ret=q(m.ret);m.fails=[q(t) for t in m.fails];s.tstat[(ns+'.'+it.tr[1].split('.')[-1],m.name)]=m
    def allzero(s,e):
        """Whether `e` is a struct of numbers and `bool`s that are all zero, or a call of a function that gives one."""
        while e.k=='paren' or e.k=='call' and not e.args or e.k=='mode':
            if e.k=='call':
                f=s.fn.get(dotted(e.f))
                if f is None or f.body is None or len(f.body.stmts)!=1 or f.body.stmts[0].k!='expr': return False
                e=f.body.stmts[0].e
            else: e=e.e
        if e.k=='int': return str(e.v)=='0'
        if e.k=='bool': return e.v=='false'
        if e.k!='lit' or getattr(e,'base',None) is not None or e.name is None: return False
        d=s.struct.get(dotted(e.name).split('.')[-1])
        if d is None: return False
        given={f[0]:f[1] for f in e.fields}
        for f in d.fields:
            t=s.norm(f.ty);v=given.get(f.name,getattr(f,'default',None))
            if v is None or not(t[0]=='path' and (t[1] in INTS or t[1]=='bool' or t[1] in s.struct and v.k in('lit','call'))) or not s.allzero(v): return False
        return True
    def derived(s,n): return any(it.k=='impl' and s.norm(it.forty)[:2]==('path',n) for f in s.pkg if f.startswith('expanded/') for it in s.pkg[f][0])
    def tkey(s,p):
        """The table key of the type that the names `p` spell."""
        ext=external_package(p)
        if ext: return ext+'.'+p[-1]
        if p and p[0]=='std' and p[-1] in s.user and len(p)>1 and (len(p)==2 or '.'.join(p) not in s.stdt): return 'std.'+p[-1]
        if p and p[0]=='std' and len(p)>2:
            q='.'.join(p);it=s.stdt.get(q);n=p[-1]
            if it and (s.struct.get(n) or s.enum.get(n)) is not it:
                (s.struct if it.k=='struct' else s.enum)[q]=it
                if any(a[0]=='derive' and 'Copy' in a[1].split() for a in it.attrs): s.copy.add(q)
                return q
        return p[-1] if p else ''
    refrule={};used=set();stdtrait={};stdimpl={}
    def bind_service_helpers(s):
        """A function on a service is a helper, not an overridable layer method.

        Keep each body with its own source file (comments, facts, test cfg).
        Its crate-private module allows the service module to re-export the
        normal function without leaking an extra public top-level API.
        """
        if CONF.std or os.environ.get('B2R_STRICT_SOURCE')!='1': return
        owners={}
        for its,_ in s.pkg.values():
            for it in its:
                if it.k!='service' or it.ext: continue
                name=it.name.split('.')[-1]
                full=it.name if '.' in it.name or not it.ns else it.ns+'.'+name
                if full in owners or (name in s.service and s.service[name].user and s.service[name] is not it):
                    raise ValueError('ambiguous service owner: '+full)
                owners[full]=s.svcfull[full]=s.service[name]=it
                it.helpers={}
        if not owners: return
        for its,_ in s.pkg.values():
            for it in its:
                if it.k!='fn' or '.' not in it.name: continue
                owner,_,name=it.full.rpartition('.')
                sv=owners.get(owner)
                if sv is None: continue
                if name in sv.helpers or any(f.name.split('.')[-1]==name for f in sv.fns):
                    raise ValueError('ambiguous service function: '+it.full)
                short=owner.split('.')[-1]
                it.service_module=f'__b2r_extension_{len(short)}_{short}_{name}'
                sv.helpers[name]=it
    def svc_of(s,p,ns=''):
        """The service that the names `p` spell, if they spell one."""
        q='.'.join(p)
        for k in (q,ns+'.'+q if ns else q):
            if k in s.svcfull: return s.svcfull[k]
        v=s.service.get(p[-1]);return v if v and v.user and (len(p)==1 or own_path(p)) else None
    def foreign(s,p,ns=''):
        """The `extern service` that the names `p` spell: functions of the C library, in `rt::raw`."""
        v=s.svc_of(p,ns);return v if v and getattr(v,'foreign',False) and not getattr(v,'user',False) else None
    def rawpath(s,v):
        if getattr(v,'user',False): return CONF.raw.get(v.name.split('.')[-1],'crate::missing_raw__')
        p=[rn(modname(x)) for x in v.name.split('.') if x!='std'];return ('rt::raw::' if CONF.std else 'rt::host::')+'::'.join(p if len(p)>1 else ['sys']+p)  # a program sees only what heme-rt/src/host.rs names
    def layer_of(s,n,ns=''):
        for k in (n,ns+'.'+n if ns else n,n.split('.')[-1]):
            v=s.layer.get(k)
            if v and (k!=n.split('.')[-1] or v.user or k==n or CONF.std and n.count('.')>1 and n.split('.')[-2].endswith('_tests')): return v
        return s.bundle.get(n)
    def bounds_of(s,it):
        """What a trait asks of its types. Those of a program with tasks are lent to other threads."""
        if not hasattr(s,'forks'): s.forks=any(m.k in('fork','all','race') for v in s.pkg.values() for q in v[0] for m in walk([getattr(q,'body',None)]))
        o=(['Sized'] if any("'Self'" in repr(m.ret) for m in it.fns) else [])+(['Send','Sync'] if s.forks and not CONF.std else [])
        return ': '+' + '.join(o) if o else ''
    def rpath(s,full):
        """The Rust path of a function or constant outside the program."""
        s.used.add(full);q=full.split('.')
        if q[-2:-1]==['TempDir']: s.used.add('type TempDir')
        if q[0]=='std' and len(q)>=3 and q[-2] not in OWNTYPES and q[-2][:1].isupper() and '.'.join(q[:-1]) in s.stdt:
            k=s.tkey(q[:-1]);return ('rt::'+k if '.' not in k else 'rt::'+k.split('.',1)[1].replace('.','::'))+'::'+rn(q[-1])
        p=[modname(x) if '.'.join(full.split('.')[:i+1]) in s.svcs else x for i,x in enumerate(full.split('.'))]
        ext=external_package(q)
        if ext:return s.ext_crate(ext)+'::'+'::'.join(rn(x) for x in p[len(ext.split('.')):])
        return 'rt::'+'::'.join(x+'_' if x in PRIM or x=='str' else x.lower()+'_' if x in OWNTYPES else rn(x) for x in p[1:])
    def ext_crate(s,n): return CONF.ext[n]
    def index(s,its,f,user):
        for it in its:
            if it.k=='impl' and it.forty[0]=='path':
                n=it.forty[1].split('.')[-1];tr=it.tr[1].split('.')[-1];s.impls[n].append(it);it.file=f
                if tr=='Show': s.shows.add(n)
                if tr=='Name' and user:
                    # `@derive(std.Name)`: one method that gives a literal, so no trait is needed
                    for m in it.fns: m.user=True;m.file=f;m.full=n+'.'+m.name;m.internal=False;m.ret=('view',STR);s.meth[(n,m.name)]=m
            if it.k=='service':
                s.service.setdefault(it.name.split('.')[-1],it);it.user=user;s.svcs.add(it.name)
                if not user: s.svcfull[it.name if it.name.startswith('std.') else it.ns+'.'+it.name]=it
            elif it.k=='bundle': s.bundle[it.name]=it
            elif it.k=='layer':
                it.user=user;s.layer.setdefault(it.name.split('.')[-1] if user else it.name,it)
            if it.k=='fn':
                full=it.name if it.name.startswith(it.ns.split('.')[0]+'.') else (it.ns+'.'+it.name if it.ns else it.name)
                parts=it.name.split('.')
                it.file=f;it.user=user;it.full=full
                if user and it.name.startswith(CONF.ns+'.internal.'): it.internal=True;it.name=parts[-1];parts=parts[-1:];
                else: it.internal=False
                if len(parts)>=2 and (parts[-2][:1].isupper()):
                    k=(parts[-2],parts[-1])
                    if user or k not in s.meth: s.meth[k]=it
                    if not user: s.fn.setdefault(full,it)
                else:
                    if user: 
                        old=s.fn.get(parts[-1]);s.byns.setdefault(it.ns,{})[parts[-1]]=it
                        # a pair is one body and one forwarder to it: keep the body
                        if old is None or not old.user or old.internal==it.internal: s.fn[parts[-1]]=it
                        else:
                            short,long=(it,old) if old.internal else (old,it)
                            s.fn[parts[-1]]=long if forwards(short) else short
                    else:
                        s.fn.setdefault(full,it)
                        fam=full.split('.')
                        if len(fam)>=3 and fam[-2] in('slice','bytes','text','str','num','buf','option','result','bits','ord','math')+tuple(PRIM): s.meth.setdefault((fam[-2],fam[-1]),it)
            elif it.k in('struct','enum'):
                n=it.name.split('.')[-1];it.file=f;it.user=user
                if not user: s.stdt[it.name if it.name.startswith('std.') else it.ns+'.'+it.name]=it
                tab=s.struct if it.k=='struct' else s.enum
                if user and n in s.copy and n not in s.user: s.copy.discard(n)
                if user:
                    for q in list(s.variants.values()):
                        if n in q and n not in s.user: q.remove(n)
                    if n not in s.user: s.struct.pop(n,None);s.enum.pop(n,None)
                if user or (n not in tab and n not in s.struct and n not in s.enum):
                    tab[n]=it
                    if user: s.user.add(n)
                    if any(a[0]=='derive' and 'Copy' in a[1].split() for a in it.attrs): s.copy.add(n)
                    if it.k=='enum':
                        for v in it.variants: s.variants[v.name].append(n)
            elif it.k=='const':
                n=it.name.split('.')[-1];it.file=f;it.user=user
                if user:
                    if it.name.startswith(CONF.ns+'.internal.'): it.internal=True
                    else: it.internal=False
                    if not(n in s.const and not it.internal and it.val is not None and it.val.k=='dot'): s.const[n]=it
                else: s.const.setdefault((it.ns+'.' if not it.name.startswith(it.ns.split('.')[0]+'.') else '')+it.name,it)
            elif it.k=='alias':
                if it.where is not None: q=it.name if it.name.startswith('std.') else it.ns+'.'+it.name;s.refined.add(q);s.refrule[q]=it
                s.alias.setdefault(it.name.split('.')[-1],it.ty)
            elif it.k in('trait','impl') and not user:
                q=it.tr[1];q=q if q.startswith('std.') else it.ns+'.'+q;it.file=f
                if it.k=='trait':
                    s.stdtrait[q]=it
                    for m in it.fns: m.trgen=[a[1] for a in (it.tr[2] or [] if len(it.tr)>2 else []) if a[0]=='path']
                else: s.stdimpl.setdefault(q,[]).append(it)
            elif it.k=='trait' and user:
                s.traits.add(s.norm(it.tr)[1])
                for m in it.fns: s.trait_m[m.name]=m;s.tstat.setdefault((it.tr[1].split('.')[-1],m.name),m)
            elif it.k=='impl' and user: pass
    def norm(s,t):
        if t is None: return None
        k=t[0]
        if k=='path':
            if t[1].startswith('std.') and t[1] in s.refrule: return s.norm(s.refrule[t[1]].ty)   # `std.rand.Bound`: a type may have the same last name
            n=s.tkey(t[1].split('.'))
            if '.' in n: return s.norm(s.alias[n]) if n in s.alias else ('path',n,[s.norm(a) for a in t[2]])
            if n=='buf' or isinstance(t,BufT): return BufT(('path','Vec',[s.norm(a) for a in t[2]]))
            if n=='Mutex' and t[2]: return P('Mutex',s.norm(t[2][0]))
            if n=='Self' and s.selfty: return s.selfty
            if n=='NoError' and n not in s.user: return NOERR
            if n=='Shared' and t[2]: return P('Shared',s.norm(t[2][0]))
            if n=='simd':
                e,k=t[2][0][1],t[2][1][1];return P({'u8':'U8','i8':'I8','i16':'I16','u16':'U16','u32':'U32','i32':'I32','bool':'M8' if int(k)>8 else 'M32'}.get(e,'TODO_'+e)+'x'+k)
            if n in s.alias and n not in s.struct and n not in s.enum and n not in PRIM: return s.norm(s.alias[n])
            return ('path',n,[s.norm(a) for a in t[2]])
        if k in('slice','view'):
            return (k,s.norm(t[1]))
        if k in('mutt','movet'): return s.norm(t[1])
        if k=='arr': return ('arr',s.norm(t[1]),t[2])
        if k=='tup': return ('tup',[s.norm(x) for x in t[1]])
        if k=='fn': return ('fn',[(m,s.norm(x)) for m,x in t[1]],s.norm(t[2]),s.norm(t[3]) if t[3] else None)
        return t
    selfty=None
    def borrows(s,t):
        t=s.norm(t)
        if t is None: return False
        if t[0] in('slice','view'): return True
        if t[0]=='path': return t[1] in s.lt or any(s.borrows(a) for a in t[2] if a and a[0]!='num')
        if t[0]=='arr': return s.borrows(t[1])
        if t[0]=='tup': return any(s.borrows(a) for a in t[1])
        return False
    def iscopy(s,t):
        if t is None: return True
        k=t[0]
        if k in('slice','view','fn','never','num','int'): return True
        if k=='arr': return s.iscopy(t[1])
        if k=='tup': return all(s.iscopy(x) for x in t[1])
        if k=='path':
            n=t[1]
            if n in PRIM: return True
            if n=='Infallible': return True
            if n=='CancelToken' and not CONF.std: return False   # two addresses in Blood; heme-rt's holds what it names
            if n in('Option','Result','Span','Ordering') or isun(t): return all(s.iscopy(a) for a in t[2])
            if SIMD.match(n): return True
            if n in('Fd','SyncMode','SipKey','FileId','Stat','IoKind','OpenHow','FlockMode','Os','Exit'): return True
            if not t[2]: return n in s.copy or n in s.gencopy
            d=s.struct.get(n) or s.enum.get(n);free=phantom(d,s) if d is not None else []
            return n in s.copy and all(s.iscopy(a) for a,g in zip(t[2],d.gen if d is not None else []) if g[0] not in free and a and a[0]!='num')
        return False
    gencopy=frozenset()

GROWS={'pop','push','insert','remove','clear','truncate','extend','push_str','push_byte','push_bytes','swap','sort','sort_by','reverse','set','fill','drain','retain','swap_remove','append_copy','append_move'}
SIMD=re.compile(r'(U8|I8|I16|U16|U32|I32|M8|M16|M32)x\d+$')
def sub(t,m):
    if t is None: return None
    k=t[0]
    if k=='path':
        if t[1] in m and not t[2]: return m[t[1]]
        q=('path',t[1],[sub(a,m) for a in t[2]]);return BufT(q) if isinstance(t,BufT) else q
    if k in('slice','view'): return (k,sub(t[1],m))
    if k=='arr': return ('arr',sub(t[1],m),t[2])
    if k=='tup': return ('tup',[sub(x,m) for x in t[1]])
    if k=='fn': return ('fn',[(a,sub(x,m)) for a,x in t[1]],sub(t[2],m),sub(t[3],m) if t[3] else None)
    return t
def unify(p,a,vs,m):
    if p is None or a is None or a[0] in('int','never'): return
    if p[0]=='path' and p[1] in vs and not p[2]:
        if a[0]=='view': a=a[1]
        if p[1] not in m or has_none(m[p[1]]): m[p[1]]=a
        return
    if p[0]=='view': return unify(p[1],a[1] if a[0]=='view' else a,vs,m)
    if a[0]=='view': return unify(p,a[1],vs,m)
    if p[0]=='slice':
        if a[0] in('slice','arr'): return unify(p[1],a[1],vs,m)
        if a[0]=='path' and a[1]=='Vec' and a[2]: return unify(p[1],a[2][0],vs,m)
        return
    if p[0]=='path' and a[0]=='path' and p[1]==a[1]:
        for x,y in zip(p[2],a[2]): unify(x,y,vs,m)
    elif p[0]=='tup' and a[0]=='tup':
        for x,y in zip(p[1],a[1]): unify(x,y,vs,m)
    elif p[0]=='arr' and a[0]=='arr': unify(p[1],a[1],vs,m)
    elif p[0]=='fn' and a[0]=='fn':
        for (_,x),(_,y) in zip(p[1],a[1]): unify(x,y,vs,m)
        unify(p[2],a[2],vs,m)
        if p[3] and a[3]: unify(p[3],a[3],vs,m)
def has_none(t):
    if t is None: return True
    if t[0]=='path': return any(has_none(a) for a in t[2])
    if t[0] in('slice','view','arr'): return has_none(t[1])
    if t[0]=='tup': return any(has_none(a) for a in t[1])
    return False

# The errors of a function that fails in several ways are `rt::OneOfN`, its members sorted by name.
NOERR=('path','Infallible',[]);INFER=('infer',);LET='ABCDEFGH'
def errvar(t): return bool(t) and t[0]=='path' and not t[2] and re.match(r'E\d?$',t[1]) is not None
def isun(t): return bool(t) and t[0]=='path' and re.match(r'OneOf\d$',t[1]) is not None
def mkun(ts):
    o=[]
    for t in ts:
        for q in (t[2] if isun(t) else [t]):
            if q is not None and q!=NOERR and q not in o: o.append(q)
    o.sort(key=lambda q:(q[1].split('.')[-1],q[1]) if q[0]=='path' else ('~',repr(q)))
    return NOERR if not o else o[0] if len(o)==1 else ('path',f'OneOf{len(o)}',o)
def errvars(f):
    o=[]
    for t in list(f.fails)+[p.ty[3] for p in f.params if p.ty and p.ty[0]=='fn']:
        if errvar(t) and t[1] not in o: o.append(t[1])
    return o
class Frame:
    """The rest of a block after a `defer`: a labelled block. What leaves it carries a value there first, so that the action runs."""
    def __init__(s,lab,base,ret): s.lab=lab;s.base=base;s.ret=ret;s.used=set()
class Sink:
    """Errors of a block or closure whose error type follows from its body."""
    def __init__(s): s.errs=[];s.unk=False

class R:
    """A translated expression: Rust code, Blood type, storage kind, precedence."""
    def __init__(s,c,t,k='val',p=100,fal=None,us=None,lit=False): s.c=c;s.t=t;s.k=k;s.p=p;s.fal=fal;s.us=us;s.lit=lit;s.name=None;s.root=None;s.moved=False

class Ctx: const=False;frames=();tryframes=0
class B(tuple): pass
PREC={'*':70,'/':70,'%':70,'+':65,'-':65,'<<':60,'>>':60,'&':55,'^':50,'|':45,'==':40,'!=':40,'<':40,'>':40,'<=':40,'>=':40,'&&':35,'||':30}
STATS=collections.Counter()

def fenced(coms):
    """Text that is set in is code to rustdoc, and it would run it. It is Blood: a block says so."""
    o=[];code=False
    for c in coms:
        m=re.match(r'(\s*///)(     *)(\S.*)$',c)
        if m and len(m[2])>4 and (code or not o or re.fullmatch(r'\s*///\s*',o[-1])):
            if not code: o.append(m[1]+' ```text');code=True
            o.append(f'{m[1]} {m[2][5:]}{m[3]}');continue
        if code and not re.fullmatch(r'\s*///\s*',c):
            k=len(o)
            while re.fullmatch(r'\s*///\s*',o[k-1]): k-=1
            o.insert(k,re.match(r'\s*///',o[k-1])[0]+' ```');code=False
        o.append(c)
    if code: o.append(re.match(r'\s*///',o[-1])[0]+' ```')
    return o
def apart(b,root):
    """Whether `b` names `root` only in front of a field. Handed on as a whole, or as what a method works on, all its fields count as lent."""
    if isinstance(b,(list,tuple)): return all(apart(x,root) for x in b)
    if not isinstance(b,N): return True
    if b.k=='name': return b.v!=root
    if b.k=='call' and b.f.k=='dot' and b.f.e.k=='name' and b.f.e.v==root: return False
    if b.k=='dot' and b.e is not None and b.e.k=='name' and b.e.v==root: return True
    return all(apart(v,root) for k,v in b.__dict__.items() if k not in('com','trail','ty') and isinstance(v,(N,list,tuple)))
class Emit:
    def __init__(s,w,file):
        s.w=w;s.file=file;s.items,s.toks=w.pkg[file];s.done=set();s.env=[{}];s.fc=None;s.lab=0;s.used_labels=set();s.pre=[];s.muts=set()
        s.field_fold_proofs=[];s.rewrite_records=[];s.tests=file.endswith('_tests.blood');s.litstr=file in('fts5/fts5_tests.blood','sql_dropin_tests.blood')
    # ------- comments
    def com(s,coms):
        out=[]
        for c in coms or []:
            if id(c) in s.done: continue
            out.append(c)
        if coms: s.done.add(id(coms));
        return out
    def lead(s,coms):
        if not coms or id(coms) in s.done: return ''
        s.done.add(id(coms));s.keep.append(coms)
        return ''.join(s.cfix(c)+'\n' for c in (fenced(coms) if CONF.std else coms))
    keep=[]
    def cfix(s,c):
        return c
    def range_com(s,t0,t1):
        out=''
        for i in range(t0,t1):
            t=s.toks[i]
            if t.com and id(t.com) not in s.done: out+=s.lead([c.replace('///','//') for c in t.com]) ;s.done.add(id(t.com))
            if t.trail and id(t) not in s.done:
                s.done.add(id(t));out+=t.trail+'\n'
        return out
    def trail(s,n):
        t=getattr(n,'trail',None)
        if not t: return ''
        # mark the owning token
        for i in range(max(0,n.t1-3),n.t1):
            if s.toks[i].trail==t: s.done.add(id(s.toks[i]))
        return ' '+t
    # ------- types
    def cp(s,t): return s.w.iscopy(t)
    def ty(s,t,own=True,lt=None):
        """Rust spelling. own: owned position; lt: lifetime name for borrowed parts"""
        t=s.w.norm(t)
        L=(lt+' ') if lt else ''
        if t is None: return '_'
        k=t[0]
        if k=='slice': return f'&{L}[{s.ty(t[1],True,lt)}]'
        if k=='view':
            if t[1]==STR: return f'&{L}str'
            return f'&{L}{s.ty(t[1],True,lt)}'
        if k=='arr': return f'[{s.ty(t[1],True,lt)}; {s.constn(t[2])}]'
        if k=='tup': return '('+', '.join(s.ty(x,True,lt) for x in t[1])+(',' if len(t[1])==1 else '')+')'
        if k=='fn':
            r='' if t[2]==UNIT and not t[3] else ' -> '+(f'Result<{s.ty(t[2])}, {s.ty(t[3])}>' if t[3] else s.ty(t[2],True,lt))
            return 'fn('+', '.join(s.pty(m,x) for m,x in t[1])+')'+r
        if k=='path':
            n=t[1];a=t[2]
            if n=='str': return 'Str'
            if n in PRIM: return n
            if n=='Bytes': return 'Bytes'
            if n=='Task' and len(a)==2 and n not in s.w.user: return f"rt::tasks::Task<{lt or "'_"}, Result<{s.ty(a[0])}, {s.ty(a[1])}>>"
            if n=='Shared' and a and a[0] and a[0][:2]==('path','Mutex'): return f'std::sync::Arc<rt::sync::Mutex<{s.ty(a[0][2][0])}>>'
            if n=='Shared': return f'std::sync::Arc<{s.ty(a[0])}>' if a and a[0] and (not CONF.std or a[0]!=P('Atomic',P('u64'))) else 'std::sync::Arc<std::sync::atomic::AtomicU64>'
            if n=='SecureMap' and a and len(a)==2 and False: pass
            parts=[]
            if n in s.w.lt: parts.append(lt or "'_")
            parts+=[x[1] if x and x[0]=='num' else s.ty(x,True,lt) for x in a]
            return s.tn(n)+('<'+', '.join(parts)+'>' if parts else '')
        return '_'
    def tn(s,n):
        """The Rust name of a type."""
        if n=='Infallible': return 'std::convert::Infallible'
        if re.match(r'OneOf\d$',n): return 'rt::'+n
        if '.' not in n:
            if n not in s.w.user and (n in s.w.struct or n in s.w.enum): s.w.used.add('type '+n)
            if n in s.w.traits and not CONF.std and n not in s.w.user: return 'rt::'+n
            return n
        if n.startswith('std.') and n.split('.')[1] in PRIM: s.w.used.add('type '+n);return 'rt::'+n.split('.')[1]+'_::'+n.split('.')[-1]
        if n in s.w.stdt: s.w.used.add('type '+(n if n.count('.')>1 else n.split('.')[1]))
        ext=external_package(n.split('.'))
        if ext:return CONF.ext[ext]+'::'+n[len(ext)+1:].replace('.','::')
        a,b=n.split('.',1);return ('rt' if a=='std' else CONF.ext[a])+'::'+b.replace('.','::')
    def constn(s,e):
        if e.k=='int': return e.v
        r=s.ex(e,U64);return s.asus(r)
    def pty(s,mode,t,lt=None):
        t=s.w.norm(t);L=(lt+' ') if lt else ''
        if t and t[0]=='fn':
            r='' if t[2]==UNIT and not t[3] else ' -> '+(f'Result<{s.ty(t[2])}, {s.ty(t[3])}>' if t[3] else s.ty(t[2],True,lt))
            return ('impl FnOnce(' if mode=='once' else 'impl FnMut(')+', '.join(s.pty(m,x) for m,x in t[1])+')'+r
        if mode=='mut':
            if t[0]=='slice': return f'&{L}mut [{s.ty(t[1],True,lt)}]'
            return f'&{L}mut {s.ty(t,True,lt)}'
        if mode=='move': return s.ty(t,True,lt)
        if t[0] in('slice','view'): return s.ty(t,True,lt)
        if t==STR: return f'&{L}str'
        if s.cp(t): return s.ty(t,True,lt)
        return f'&{L}{s.ty(t,True,lt)}'
    # ------- env
    def push(s): s.env.append({})
    def pop(s): s.env.pop()
    viewof={}  # a local view: the variable that it borrows
    def bind(s,n,t,k,r=None):
        if n!='_':
            s.bid=getattr(s,'bid',0)+1;s.env[-1][n]=B((t,k,r or rn(n)));s.env[-1][n].id=s.bid;s.env[-1][n].dep=s.depth;s.env[-1][n].lev=len(s.rests);s.env[-1][n].fc=s.fc
            return s.bid
    def mark(s,r):
        n=r.root or r.name
        if n is None: return
        v=s.find(n)
        if v and v[1] in('place','fn') and getattr(v,'id',None): s.muts.add(v.id)
    muts=set()
    def fixmut(s,c):
        if share.M in c:
            # A parameter or `self` that the function hands on whole.
            own={n for n in re.findall(r'(\w+): &mut \w',c)}|({'self'} if '&mut self' in c else set())
            c=share.share(c,{n for n in own if n=='self' or re.search(rf'[(,] ?(?:&mut \*?)?{n}[,)]',c)})
        return re.sub('\u27e6(\\d+)\u27e7',lambda m:'mut ' if int(m.group(1)) in s.muts else '',c).replace('.blood-tmp-','.heme-tmp-')
    def find(s,n):
        for e in reversed(s.env):
            if n in e: return e[n]
    def warn(s,m,line=0): STATS[m.split(':')[0]]+=1;s.msgs.append(f'{s.file}:{line}: {m}')
    mutn=frozenset()
    msgs=[]
    eat_log=[]
    # ------- value coercions
    def rv(s,r):
        """read a value for an operator"""
        if r.k in('ref','mref') and (s.cp(r.t)) and not(r.t and r.t[0] in('slice','view')): return R('*'+s.par(r,90),r.t,'val',90)
        return r
    def par(s,r,p):
        return '('+r.c+')' if r.p<p else r.c
    def asus(s,r):
        r=s.rv(r)
        if r.us is not None: return r.us
        if r.lit: return r.c
        if r.t==P('usize'): return r.c
        return s.par(r,80)+' as usize'
    def cast(s,r,t):
        r=s.rv(r)
        if r.t==P(t): return r
        if r.lit and r.t and r.t[0]=='int': return R(r.c,P(t),'val',r.p,lit=True)
        if r.lit and r.t and r.t[0]=='path' and r.t[1] in INTS and re.match(r'-\d+$',r.c): return R(f'{r.c}{r.t[1]} as {t}',P(t),'val',80)
        return R(s.par(r,80)+' as '+t,P(t),'val',80)
    def arg(s,e,mode,pt,generic=False):
        """translate an argument for a parameter of mode/type"""
        pt=s.w.norm(pt)
        if e.k=='mode': mode2=e.m;e=e.e
        if e.k=='closure' or (pt and pt[0]=='fn'):
            if e.k=='closure': return s.closure(e,pt)
            r=s.ex(e,pt)
            if e.k=='name' and (s.find(e.v) or ('',''))[1]=='fn':  # a function given on is lent
                s.mark(r);c='&mut '+r.c;return f'({c} as &mut dyn {s.pty(chr(34)[:0],r.t)[5:]})' if s.recurs() else c
            return r.c
        r=s.ex(e,pt)
        return s.coerce_arg(r,mode,pt)
    def recurs(s):
        """Whether the function being written can call itself: a closure lent on by a new reference each time would have no finite type."""
        me=getattr(s,'curfn',None)
        if me is None: return False
        if not hasattr(me,'recurs'):
            seen=set();q=[me];me.recurs=False
            while q:
                for c in s.w.calls(q.pop()):
                    if c is me: me.recurs=True
                    if id(c) not in seen and any(p.ty and p.ty[0]=='fn' for p in c.params): seen.add(id(c));q.append(c)
        return me.recurs
    def bytesof(s,ae,t=('slice',U8)):
        """a `[u8]` argument, which may be a choice of texts"""
        if ae.k in('if','match'):
            dn=set(s.done);q=s.ex(ae,None);s.done=dn
            if q.t in(STR,('view',STR)) and all(t in(STR,('view',STR)) or t[0]=='never' for t in s.bt if t): return s.par(s.strarg(ae),95)+'.as_bytes()'
        return s.borrow(s.ex(ae,t),('slice',U8))
    def strarg(s,ae):
        if ae.k not in('if','match','blk'): return s.ex(ae,STR)
        dn=set(s.done);r=s.ex(ae,('view',STR));r.lit=True
        if 'rt::text(' in r.c or 'Str::' in r.c or re.search(r'&\w+(::\w+)*\(',r.c): s.done=dn;r=s.ex(ae,STR);r=R('('+s.x_own_all(ae,r)+')',STR,'val')
        return r
    def x_own_all(s,ae,r): return s.own(r,STR) if r.k in('ref','mref') else r.c
    def coerce_arg(s,r,mode,pt):
        if pt is None or r.t is None or r.t[0]=='never':
            return r.c
        if mode=='mut':
            if r.t[0]=='slice' and r.c.startswith('&') and not r.c.startswith('&mut '): s.mark(r);return '&mut '+r.c[1:]
            if r.k=='mref' or (r.t[0]=='slice' and r.k!='place'): return r.c
            if r.t[0]=='slice' and r.k=='place' and pt[0]=='slice': return r.c
            s.mark(r)
            return '&mut '+s.par(r,90)
        if mode=='move': return s.own(r,pt)
        return s.borrow(r,pt)
    def borrow(s,r,pt):
        t=r.t
        if pt[0]=='slice' and t and t[0]=='arr' and s.hastext(pt[1]) and pt[1]!=STR and re.match(r'^(rt::)?[A-Z][A-Z0-9_]*$',r.c): return f'&{r.c}.map({s.owner(pt[1])})'
        if pt==('slice',STR) and t and t[0]=='arr' and t[1]==('view',STR) and r.k=='place' and re.match(r'^\w+$',r.c): return f'&{r.c}.map(Str::from)'
        if pt==('slice',STR) and t and t[0]=='arr' and t[1]==STR and re.match(r'^(rt::)?[A-Z][A-Z0-9_]*$',r.c): return f'&{r.c}.map(Str::from)'
        if pt[0]=='view': return s.borrow(r,pt[1]) if not (pt[1]!=STR and s.cp(pt[1])) else (r.c if r.k in('ref','mref') else '&'+s.par(r,90))
        if t[0]=='view':
            if pt[0]=='slice' and t[1]==STR: return s.par(r,95)+'.as_bytes()'
            if s.cp(pt) and pt[0]!='slice': return '*'+s.par(r,90)
            return r.c
        if pt[0]=='slice':
            if t[0]=='path' and r.k=='val' and re.match(r'^match .*\{ Ok\(v\) => v, Err\((e|_)\) => [^{}]*(\{[^{}]*\}[^{}]*)*\}$',r.c,re.S): return r.c+'.as_bytes()' if t==STR else '&'+r.c
            if t[0]=='slice' or r.c.startswith(('if ','match ')): return r.c
            if t==STR: return s.par(r,95)+'.as_bytes()'
            if r.k in('ref','mref') or r.lit: return r.c
            if r.c.endswith('].to_vec()'): return '&'+r.c[:-9]
            return '&'+s.par(r,90)
        if pt==STR:
            if r.k in('ref','mref') or r.lit: return r.c
            return '&'+s.par(r,90)
        if s.cp(pt): return s.num(s.rv(r),pt).c
        if r.k in('ref','mref'): return r.c
        return '&'+s.par(r,90)
    def hastext(s,t): return t==STR or bool(t) and (t[0]=='arr' and s.hastext(t[1]) or t[0]=='tup' and any(s.hastext(q) for q in t[1]))
    def owner(s,t):
        """a function from an item of a constant table to the item with owned texts"""
        if t==STR: return 'Str::from'
        if t[0]=='arr': return f'|x| x.map({s.owner(t[1])})'
        ns=[f'x{i}' for i in range(len(t[1]))];return f'|({", ".join(ns)})| ('+', '.join(f'Str::from({n})' if q==STR else f'{n}.map({s.owner(q[1])})' if q[0]=='arr' and s.hastext(q) else n for n,q in zip(ns,t[1]))+')'
    def num(s,r,pt): return r
    leaving=None;curfn=None
    def again(s,n):
        """Whether the local `n` may be read after the place where it is used now."""
        v=s.find(n)
        if s.leaving or v is None or not hasattr(v,'dep'): return False
        for rest in reversed(s.rests[max(getattr(v,'lev',0)-1,0):s.brk]):
            for q in rest:
                if q.k=='assign' and q.op=='=' and q.l.k=='name' and q.l.v==n and not any(m.k=='name' and m.v==n for m in walk([q.r])): return False  # it gets a new value first
                if q.k=='let' and n in pnames(q.pat): return any(m.k=='name' and m.v==n for m in walk([q.e]))  # another one from here on
                if any(m.k=='name' and m.v==n for m in walk([q])): return True
                if q.k=='expr' and q.e.k in('fail','return'): return False  # what follows is not reached
                if q.k=='expr' and q.e.k=='continue': return v.dep<s.depth-(s.brk is not None)
        return v.dep<s.depth-(s.brk is not None)
    brk=None;lrest=[]
    def inner_names(s):
        for v in s.env[-1].values():
            if hasattr(v,'lev'): v.lev+=1
    def handed(s,r,arms):
        """Whether the arms give on what they bind, `.Some(t) => t` or `.Ok(t) => .Some(t)`, and nothing reads the value again: then it is not looked at but taken."""
        if r.k!='place' or not r.name or s.cp(r.t) or not r.t or r.t[0]!='path' or s.again(r.name) or any(m.k=='name' and m.v==r.name for m in walk([a.body for a in arms])): return False
        def out(b,ns):
            if b.k=='name': return b.v in ns
            if b.k=='call' and b.f.k in('var','dot','name') and str(getattr(b.f,'name',None) or getattr(b.f,'v',''))[:1].isupper(): return any(out(a.e,ns) for a in b.args)
            if b.k=='lit': return any(out(v,ns) if v is not None else n in ns for n,v,_ in b.fields)
            return False
        return any(out(a.body,pnames(a.pat)) for a in arms)
    spared=frozenset()
    def dup(s,r,t):
        """A copy of its own. That of a list has the room of its size class, as in `buf_copy_val_aligned`."""
        if t and t[0]=='path' and t[1] in('Vec','Bytes'): return f'rt::clone_vec({r.c if r.k in("ref","mref") or r.c.startswith("&") else "&"+r.c})'
        return s.par(r,95)+'.clone()'
    def linear(s,n):
        """A type that is used exactly once: it moves, and is never copied."""
        d=s.w.struct.get(n) or s.w.enum.get(n);return bool(d) and getattr(d,'linear',False) and not s.w.iscopy(P(n))
    def own(s,r,pt):
        t=r.t;pt=s.w.norm(pt)
        if r.k=='place' and not r.name and r.c.endswith(']') and r.root and not r.moved and not r.lit and pt and t and t[0] in('path','arr','tup') and not s.cp(t) and pt[0] not in('slice','view'): STATS[f'element copied: {s.file}:{getattr(s,"lineno",0)} {r.c[:60]}']+=1
        if r.k=='place' and not r.name and r.root and not r.moved and not r.lit and pt and t and t[0] in('path','arr','tup') and not s.cp(t) and pt[0] not in('slice','view') and ((s.find(r.root) or (0,0))[1] in('ref','mref') or r.c.endswith(']')): s.need_clone(t);return s.par(r,95)+'.clone()'
        if r.k=='place' and r.name and getattr(s.find(r.name),'scoped',False) and pt and not s.cp(pt) and pt[0] not in('slice','view') : return r.c+'.release()'
        if pt is None or t is None or t[0]=='never': return r.c
        if t==STR and pt==STR and r.k=='place' and re.match(r'^(\w+::)*[A-Z][A-Z0-9_]*[\[.]',r.c): return f'Str::from({r.c})'   # out of a table of texts
        if r.k=='place' and t[0]=='path' and s.linear(t[1]) and pt[0] not in('slice','view'): return r.c
        if r.k=='place' and r.name and not r.moved and t[0] in('path','arr','tup') and not s.cp(t) and pt[0] not in('slice','view') and s.again(r.name): s.need_clone(t);return s.dup(r,t)
        # The action of an `errdefer` names it, so the borrow checker does not let it go. Nothing reads it after a good end.
        if r.k=='place' and r.name in s.spared and t[0]=='path' and t[1] in('str','Bytes','Vec','Map','Set') and pt[0] not in('slice','view'): s.mark(r);return f'std::mem::take(&mut {r.c})'
        if pt[0]=='slice':
            if s.sl and getattr(r,'reb',False): return '&'+r.c+'[..]'
            if s.sl and t[0]!='slice' and t!=STR and not r.c.startswith('&'): return '&'+s.par(r,95)+'[..]'
            if s.sl and (r.c.startswith('&') and t[0]!='slice' or re.match(r'^&[\w.]+$',r.c)): return r.c+'[..]'
            return s.borrow(r,pt)
        if pt[0]=='view': return s.borrow(r,pt)
        if pt==STR:
            if r.lit and s.constmode: return r.c
            if r.lit: return 'Str::new()' if r.c=='""' else f'Str::lit({r.c})' if r.c.startswith('"') else f'Str::from({r.c})'
            if r.k=='mref': return f'Str::from({s.par(r,95)}.as_str())'
            if r.k=='place' and not r.moved and not r.name and r.c.endswith(']') and t==STR: return s.par(r,95)+'.clone()'
            if r.k=='ref' or (t and t[0]=='view'): return f'Str::from({r.c})' if r.c.startswith(('&','"')) or r.c.endswith(')') else f'rt::owned(&{r.c})' if re.match(r'^\w+$',r.c) else f'Str::from(&*{s.par(r,90)})'
            return r.c
        if r.k in('ref','mref') and not s.cp(pt) and pt[0] in('path','arr','tup') and not r.lit and t[0]!='slice':
            s.need_clone(pt if pt[1] is not None else t);return s.dup(r,t)
        if pt[0]=='path' and pt[1]=='Vec' and t[0]=='arr': return s.par(r,95)+'.to_vec()'
        if s.cp(pt):
            if t[0]=='view': return '*'+s.par(r,90)
            return s.rv(r).c
        return r.c
    # ------- expressions
    def ex(s,e,exp=None):
        if isinstance(e,R): return e  # already written
        exp=s.w.norm(exp) if exp and not isinstance(exp,Hold) else exp
        # Checked facts are loaded only on explicit request. The ordinary
        # source path is still the baseline when no exact site is available.
        checked=getattr(s.w,'checked',None);choice=None;hint=None;ground=None;caller=None
        if checked is not None:
            from checked_facts import item_name,ground_type
            item=getattr(s,'current_item',None)
            caller=item_name(s.curfn if item is None or item.k in ('fn','test') else item) or item_name(item)
            choice=checked.choose(s.file,e,caller)
            if choice and choice.ty is not None and e.k in ('int','float','char','bool','bin','un','paren','call','name','dot'):
                hint=P(choice.ty);exp=hint
            elif (choice and choice.raw_ty and exp is None
                    and e.k in ('list','tuple','lit','var','compr')
                    and any(r.get('kind')=='expression_value' for r in choice.rows)):
                # These constructors have explicit contextual-type slots in
                # the old emitter; carry concrete compiler types only when
                # all nominal identities/arity are known in this World.
                namespace=getattr(s.curfn,'ns',None) or getattr(item,'ns',None) or s.ns
                ground=ground_type(choice.raw_ty,s.w,namespace)
                if ground is not None:
                    exp=ground
        if exp and exp[0]=='view' and e.k not in('name',): exp2=exp
        m=getattr(s,'x_'+e.k,None)
        if not m: s.warn(f'expr {e.k}',getattr(e,'line',0));return R(f'todo_{e.k}!()',exp)
        r=s.checked_call(e,exp,choice,caller) if choice and e.k=='call' else None
        if r is None: r=m(e,exp)
        if hint is not None:
            from checked_facts import require
            actual=r.t[1] if r.t and r.t[0]=='view' else r.t
            require(actual==hint or actual==NEVER,
                    f'{choice.key}: emitted scalar {actual!r} disagrees with checked {choice.ty}')
            checked.use_scalar(choice)
        if ground is not None:
            from checked_facts import require
            require(r.t==ground or r.t==NEVER,
                    f'{choice.key}: emitted constructor type disagrees with checked {choice.raw_ty}')
            checked.use_type(choice)
        if getattr(e,'mv',None) is True: r.moved=True
        return r
    def checked_call(s,e,x,choice,caller):
        """Conservative compiler-resolved lowering, never invent a move or clone.

        Review one intrinsic contract at a time. A resolved ordinary function
        is only routed when the existing declaration and compiler binders
        agree and the Rust emission is a plain direct function call.
        """
        from checked_facts import require,FactsError,SYMBOL,scalar_name
        c=s.w.checked
        f=e.f
        intrinsics={
            'f32_sqrt':('f32','sqrt'), 'f64_sqrt':('f64','sqrt'),
            'F32Sqrt':('f32','sqrt'), 'F64Sqrt':('f64','sqrt'),
        }
        if choice.intrinsic in intrinsics:
            ty,method=intrinsics[choice.intrinsic]
            require(choice.ty==ty,f'{choice.key}: intrinsic result type disagrees with {ty}')
            p=s.path(f)
            if p in (['std',ty,method],[ty,method]) and len(e.args)==1 and not e.args[0].name and not e.args[0].mode:
                arg=e.args[0].e
            elif f.k=='dot' and f.name==method and p is None and not e.args:
                arg=f.e
            else:
                raise FactsError(f'{choice.key}: unsupported reviewed intrinsic shape')
            # Checked operand data, when present, must agree with the
            # intrinsic's fixed scalar contract.
            for row in choice.rows:
                if row.get('kind')=='intrinsic':
                    args=row.get('args')
                    require(isinstance(args,list) and len(args)==1 and isinstance(args[0],dict)
                            and scalar_name(args[0].get('ty'))==ty and args[0].get('mode')=='view',
                            f'{choice.key}: intrinsic argument contract mismatch')
                    require(row.get('intrinsic_total',True) is True and row.get('intrinsic_deterministic',True) is True,
                            f'{choice.key}: intrinsic totality/determinism contradiction')
            value=s.rv(s.ex(arg,P(ty)))
            require(value.t==P(ty) and value.fal is None,
                    f'{choice.key}: intrinsic operand does not have checked {ty}')
            c.use_route(choice)
            return R(f'{ty}::{method}({value.c})',P(ty))
        trait=s.checked_trait(e,x,choice)
        if trait is not None:
            return trait
        name=choice.callee
        # Ordinary free function: only the actual existing source symbol and
        # v1 checked direct-call binder proof may influence code generation.
        if name is None or not SYMBOL.fullmatch(name) or f.k!='name' or s.find(f.v) is not None:
            return None
        if name.split('.')[-1]!=f.v:
            return None
        matches={id(d):d for d in s.w.fn.values() if getattr(d,'full',None)==name}
        if len(matches)!=1:
            return None  # ambiguous or external adapter; keep ordinary diagnostics
        d=next(iter(matches.values()))
        if not d.user or s.w.fn.get(f.v) is not d or getattr(d,'internal',False):
            return None
        if e.targs or d.gen or len(e.args)!=len(d.params) or any(a.name for a in e.args):
            return None
        row=c.direct_call(choice,caller)
        if row is None:
            return None
        require(len(row['args'])==len(d.params),f'{choice.key}: checked arity mismatch')
        for a,p,v in zip(e.args,d.params,row['args']):
            mode=p.mode or 'view'
            require(isinstance(v,dict) and v.get('mode')==mode,
                    f'{choice.key}: compiler binder disagrees with source declaration')
            if a.mode:
                require(a.mode==p.mode,f'{choice.key}: explicit source access disagrees with binder')
            pt=s.w.norm(p.ty)
            if pt and pt[0]=='path' and pt[1] in PRIM:
                require(scalar_name(v.get('ty'))==pt[1],f'{choice.key}: checked argument type mismatch')
        c.ownership_guards.add(choice.key)
        expected=s.w.norm(d.ret)
        if expected and expected[0]=='path' and expected[1] in PRIM:
            require(scalar_name(row.get('result'))==expected[1],f'{choice.key}: checked return type mismatch')
        # Error union translation is not a by-value or scalar adjustment.
        # Keep failing-call emission on the existing path until supported.
        require(bool(d.fails)==bool(row['fails']),f'{choice.key}: disagreement about call failures')
        if d.fails:
            return None
        canonical=getattr(s.w,'canonical_routes',None)
        if canonical is not None: canonical.direct(s.file,e,caller,name,choice,d)
        cs,rt,fal,_=s.callsig(d,e.args,e,x,targs=e.targs)
        c.use_route(choice)
        return s.retkind(R(s.hoisted(f'{rn(f.v)}({", ".join(cs)})'),rt,fal=fal),d)
    def checked_trait(s,e,x,choice):
        """A concrete, non-generic user trait on a Copy receiver.

        Select the compiler's exact trait/member, not the last method name
        encountered by the source heuristic. Non-Copy receivers, arbitrary
        trait bounds and error/ownership translation remain unlowered.
        """
        from checked_facts import require,ground_type,scalar_name
        f=e.f
        rows=[r for r in choice.rows if r.get('phase')=='checked' and r.get('callee_kind')=='trait_op']
        if len(rows)!=1 or f.k!='dot' or f.e.k!='name' or s.path(f) is not None or e.targs or any(a.name or a.mode for a in e.args):
            return None
        row=rows[0];full=row.get('trait_name');member=row.get('member');args=row.get('args')
        if not isinstance(full,str) or type(member) is not int or not isinstance(args,list) or len(args)!=len(e.args)+1:
            return None
        if row.get('callee')!=full+'.'+f.name or choice.callee!=row.get('callee'):
            return None
        if any(not isinstance(a,dict) or a.get('mode')!='view' for a in args):
            return None
        evidence=row.get('evidence')
        if not isinstance(evidence,list) or not evidence or any(not isinstance(r,dict) or r.get('kind')!='impl' or not r.get('definition') or r.get('inner') for r in evidence):
            return None
        def fullname(it):
            n=it.tr[1]
            return n if n.startswith(it.ns+'.') else '.'.join(z for z in (it.ns,n) if z)
        traits=[it for items,_ in s.w.pkg.values() for it in items if it.k=='trait' and fullname(it)==full]
        if len(traits)!=1:
            return None
        tr=traits[0];name=tr.tr[1].split('.')[-1]
        require(0<=member<len(tr.fns),f'{choice.key}: checked trait member outside declaration')
        d=tr.fns[member]
        require(d.name==f.name,f'{choice.key}: checked trait member disagrees with source method')
        if tr.tr[2] or getattr(tr,'gen',[]) or name not in s.w.traits or name in ('Eq','Ord','Hash','Show','Name','Json','Iter','Ordinal','Copy','Clone','Default'):
            return None
        if d.gen or d.fails or len(d.params)!=len(args) or d.params[0].ty!=P('Self') or any(p.mode for p in d.params):
            return None
        # The exact checked receiver and ordinary local binding must agree.
        # We only use UFCS when the actual generated user impl is unique.
        local=s.find(f.e.v)
        if local is None:
            return None
        ns=getattr(getattr(s,'current_item',None),'ns','')
        t=ground_type(args[0].get('ty'),s.w,ns)
        if not t or t[0]!='path' or t[2] or t[1] not in s.w.user or not s.cp(t) or local[0]!=t:
            return None
        impls=[it for it in s.w.impls.get(t[1],[]) if not it.gen and
               s.w.norm(it.forty)==t and fullname(it)==full and
               any(m.name==d.name for m in it.fns)]
        if len(impls)!=1:
            return None
        # The compiler identifies the selected concrete impl, not just the
        # trait/member name. A forged or stale impl identity must not
        # authorize dispatch to a different Rust implementation.
        selected=impl_caller(impls[0])
        if selected is None or len(evidence)!=1 or evidence[0].get('type_args') not in (None,[]):
            return None
        require(evidence[0]['definition']==selected,
                f'{choice.key}: checked concrete trait implementation mismatch')
        # Avoid callbacks/complex argument/result coercions here. The checked
        # modes are all views; the existing source signature uses Copy
        # scalars by value except the generated trait receiver (&self).
        for p,a in zip(d.params[1:],args[1:]):
            pt=s.w.norm(p.ty)
            if not pt or pt[0]!='path' or pt[1] not in PRIM or scalar_name(a.get('ty'))!=pt[1]:
                return None
        rt=s.w.norm(d.ret)
        if not rt or rt[0]!='path' or rt[1] not in PRIM or choice.ty!=rt[1]:
            return None
        canonical=getattr(s.w,'canonical_routes',None)
        if canonical is not None: canonical.trait(s.file,e,row["caller"],choice.callee,choice,tr,d,member)
        b=s.ex(f.e,t);require(b.t==t,f'{choice.key}: checked trait receiver mismatch')
        old=s.w.selfty;s.w.selfty=t
        try:
            params,rt,fal,_=s.callsig(d,[N('arg',mode='',name=None,e=b)]+list(e.args),e,x)
        finally:
            s.w.selfty=old
        require(len(params)==len(args) and fal is None,f'{choice.key}: checked trait arity/failure mismatch')
        params[0]='&'+s.par(R(params[0],t),90)
        s.w.checked.ownership_guards.add(choice.key)
        s.w.checked.use_route(choice)
        return R(s.hoisted(f'<{s.ty(t)} as {rn(name)}>::{rn(d.name)}({", ".join(params)})'),rt)
    def x_paren(s,e,x):
        r=s.ex(e.e,x)
        if r.p>=95: return r
        q=R('('+r.c+')',r.t,r.k,100,r.fal);q.us=None;return q
    def x_mode(s,e,x):
        r=s.ex(e.e,x)
        if e.m=='move': r=s.taken(r);r.moved=True
        return r
    def emptied(s,r):
        """Moves a field out of what is only borrowed. An enum of the program leaves its first variant without fields: Blood lets
        nobody read the place before it is set again."""
        d=s.w.enum.get(r.t[1]) if r.t and r.t[0]=='path' else None
        if d and d.user:
            u=next((q.name for q in d.variants if q.kind=='unit'),None)
            if u: return f'std::mem::replace(&mut {r.c}, {s.ty(r.t)}::{u})'
        return f'std::mem::take(&mut {r.c})'
    def taken(s,r):
        v=s.find(r.root) if r.root else None
        if v and v[1]=='mref' and r.k=='place' and '.' in r.c and not s.cp(r.t): return R(s.emptied(r),r.t)
        if r.k=='mref' and r.name and r.t and r.t[0]=='path' and r.t[1] in('str','Bytes','Vec','Map'): return R(f'std::mem::take({r.c})',r.t)
        return r
    def mutate_moved_field(s,st,rest):
        """Fold a move-out/mutate/restore of a borrowed plain field.

        Blood's checked source temporarily owns the field. If the only
        intervening operation is one non-failing local mut call, the same
        field may instead be lent mutably in Rust. Do not require a
        fabricated Default value, introduce an allocation, or permit a
        callback, fail/try, additional argument, index, alias, or defer.
        """
        if os.environ.get('B2R_STRICT_SOURCE')!='1' or len(st)!=3 or CONF.shared:
            return None
        let,mid,put=st
        if let.k!='let' or let.pat.k!='pbind' or mid.k!='expr' or mid.e.k!='call' or put.k!='assign' or put.op!='=':
            return None
        temp=let.pat.name
        moved=lambda e:e.e if e.k=='mode' and e.m=='move' else None
        place=moved(let.e);last=moved(put.r);call=mid.e
        if (place is None or last is None or last.k!='name' or last.v!=temp or
                call.f.k!='name' or call.targs or len(call.args)!=1 or s.find(temp) is not None or
                s.find(call.f.v) is not None or call.f.v in getattr(s.w,'shared',())):
            return None
        path=dotted(place)
        if not path or '.' not in path or dotted(put.l)!=path:
            return None
        b=s.find(path.split('.')[0])
        if b is None or b[1]!='mref':
            return None
        a=call.args[0]
        if a.name or a.mode!='mut' or a.e.k!='name' or a.e.v!=temp:
            return None
        if any(n.k=='name' and n.v==temp for n in walk(rest)):
            return None
        current=s.curfn
        if current is None or getattr(current,'fails',[]) or any(n.k in('defer','errdefer') for n in walk(current.body)):
            return None
        d=s.w.fn.get(call.f.v)
        if (d is None or not d.user or d.body is None or d.gen or d.fails or d.needs or d.pre or d.post
                or s.w.norm(d.ret)!=UNIT or len(d.params)!=1 or d.params[0].mode!='mut'):
            return None
        r=s.ex(place)
        if (r.k!='place' or not r.t or r.t[0]!='path' or s.cp(r.t) or s.linear(r.t[1])
                or s.w.borrows(r.t) or r.t[1] in s.w.deep() or
                s.w.norm(d.params[0].ty)!=r.t or (let.ty and s.w.norm(let.ty)!=r.t)):
            return None
        if not isinstance(let.start,int) or not isinstance(put.end,int):
            return None
        code=f'{rn(call.f.v)}({s.coerce_arg(r,"mut",r.t)});'
        # Evidence for the existing source-preservation audit. Exactly
        # one restore occurrence of this one field chain is collapsed.
        proof={'rule':'mutate-moved-field','file':s.file,'start':let.start,'end':put.end,
               'callee':getattr(d,'full',d.name),'field':path,'emitted':code}
        s.field_fold_proofs.append(proof)
        s.rewrite_records.append(proof)
        STATS['field move/restore folded: '+s.file]+=1
        return code
    def swap3(s,st):
        """`let t = move a; a = move b; b = move t` exchanges `a` and `b`"""
        if len(st)<3 or st[0].k!='let' or st[0].pat.k!='pbind' or any(q.k!='assign' or q.op!='=' for q in st[1:]): return None
        mv=lambda e: e.e if e.k=='mode' and e.m=='move' else None
        a,b,t=mv(st[0].e),mv(st[1].r),mv(st[2].r)
        if a is None or b is None or t is None or t.k!='name' or t.v!=st[0].pat.name: return None
        def pl(e):
            while e.k=='dot': e=e.e
            return e.k=='name'
        if not pl(a) or not pl(b): return None
        ra,rb=s.ex(a),s.ex(b)
        if s.ex(st[1].l).c!=ra.c or s.ex(st[2].l).c!=rb.c or ra.c==rb.c: return None
        s.mark(ra);s.mark(rb);f=lambda r: r.c if r.k=='mref' else '&mut '+r.c
        return f'std::mem::swap({f(ra)}, {f(rb)});'
    def x_int(s,e,x):
        v=e.v
        if e.suf:
            c=v+e.suf if x!=P(e.suf) else v
            return R(c,P(e.suf),lit=True,us=v)
        if x and x[0]=='view': x=x[1]
        if x and x[0]=='path' and x[1] in INTS: return R(v,x,lit=True,us=v)
        if x and x[0]=='path' and x[1] in('f64','f32'): return R(v+'.0',x,lit=True)
        return R(v,('int',),lit=True,us=v)
    def x_float(s,e,x):
        v=e.v
        # An unsuffixed literal in a typed f32 expression is f32, not f64.
        # Keep the source spelling: a call/receiver may add a suffix when
        # Rust needs one. Explicit suffixes are never overwritten.
        hint=x[1] if x and x[0]=='path' and x[1] in ('f32','f64') else None
        return R(v+(e.suf or ''),P(e.suf or hint or 'f64'),lit=True)
    def x_bool(s,e,x): return R(e.v,BOOL)
    def x_char(s,e,x):
        v=e.v
        if v=='"': v='"'
        if v=='\\"': v='"'
        if v=="'": v="\\'"
        c=f"b'{v}'"
        if x and x[0]=='path' and x[1] in INTS and x[1]!='u8': return R(f'{c} as {x[1]}',x,'val',80)
        return R(c,U8,lit=True)
    def x_cstr(s,e,x): return R(f'rt::cstr_literal(c"{e.v}")',P('CStr'),'val',100)
    def x_bstr(s,e,x):
        v=e.v
        n=len(re.sub(r'\\x..|\\.','_',v).encode())
        c='b"'+v+'"'
        if any(ord(ch)>127 for ch in v): c='"'+v+'".as_bytes()'
        if x and x[0]=='arr': return R('*'+c,('arr',U8,N('int',v=str(n),suf=None)),'val',90)
        if x and x[0]=='path' and x[1] in('Vec','Bytes'): return R(c+'.to_vec()' if n else 'Vec::new()',x)
        r=R(c,('arr',U8,N('int',v=str(n),suf=None)),'ref',100);r.lit=True;return r
    def x_rstr(s,e,x):
        h='#'*(1+max(map(len,re.findall('"(#*)',e.v))) if '"' in e.v else 0)
        r=R(f'r{h}"{e.v}"{h}',STR,'ref',lit=True)
        if x and x[0]=='slice': return R('b'+r.c,('slice',U8))
        return r
    def x_str(s,e,x):
        if all(p[0]=='s' for p in e.parts):
            v=''.join(p[1] for p in e.parts)
            if x and x[0]=='slice':
                if any(ord(ch)>127 for ch in v) or '\\u' in v: return R(f'"{v}".as_bytes()',('slice',U8))
                return R(f'b"{v}"',('slice',U8))
            return R(f'"{v}"',STR,'ref',lit=True)
        if s.constmode:
            o=''
            for k,v in e.parts:
                if k!='s':
                    d=s.w.const.get(v.v) if v.k=='name' else None
                    r=s.ex(d.val,STR) if d is not None else s.ex(v)
                    if not r.lit or not re.match(r'^("[^{]*"|\d+)$',r.c,re.S): s.warn('text of a constant',e.line)
                    v=r.c.strip('"')
                o+=v
            return R(f'"{o}"',STR,'ref',lit=True)
        a=[]
        for k,v in e.parts:
            if k=='s':
                if v: a.append(f'&"{v}"')
            else:
                r=s.ex(v);a.append('&'+s.par(r,90))
        return R(f'rt::text(&[{", ".join(a)}])',STR,'val')
    def x_tuple(s,e,x):
        if not e.es: return R('()',UNIT)
        sv=s.sl;s.sl=True
        try: return s.tuple0(e,x)
        finally: s.sl=sv
    def pure(s,n,c=''):
        """Whether working out `n` neither does nor stops anything. Indexing, arithmetic and calls may stop."""
        if n is None: return False
        if isinstance(n,R): return re.match(r'^(&mut |&|\*)*[\w.]+$',n.c) is not None
        if n.k in('paren','mode','dot'): return s.pure(n.e)
        if n.k=='str': return all(k=='s' for k,_ in n.parts)
        if n.k=='call': return n.f.k=='dot' and n.f.name in('len','is_empty','view_of') and not n.args and s.pure(n.f.e)
        return n.k in('name','int','float','char','bool','bstr','rstr','closure') or n.k=='var' and not n.args and not n.fields
    def movedread(s,ns,cs):
        """`(x, f(x))` moves `x` before `f` reads it: the places that read a local that an earlier one moves."""
        o=set()
        for i,n in enumerate(ns):
            if isinstance(n,N) and n.k=='mode' and n.m=='move': n=n.e
            if not isinstance(n,N) or n.k!='name' or not re.match(r'^\w+$',cs[i]): continue
            v=s.find(n.v)
            if not v or v[1]!='place' or v[2]!=cs[i] or v[0] is None or s.cp(v[0]): continue
            js={j for j in range(i+1,len(ns)) if isinstance(ns[j],N) and any(m.k=='name' and m.v==n.v for m in walk([ns[j]]))}
            if js and n.v in mutnames([x for x in ns[i+1:max(js)+1] if isinstance(x,N)]): s.warn(f'{n.v} is moved and then changed in one list',getattr(n,'line',0));continue
            o|=js
        return o
    def disjoint_field_args(s,args,codes,need):
        """Pass separate fields directly, so bounds checks remain in argument order.

        Only explicit mutable projections followed by one scalar projection are
        accepted.  No references through aliases, shared fields, general calls,
        user indexing, or computed roots.  Rust can split the first field of each
        struct even if a later built-in vector operation projects that field.
        """
        if (CONF.std or CONF.shared or os.environ.get('B2R_STRICT_SOURCE')!='1'
                or len(args)<2 or len(codes)!=len(args) or need!={len(args)-1}):
            return False
        def integer(t):
            return bool(t and t[0]=='path' and t[1] in INTS)
        def bound(e):
            if e.k=='int': return True
            if e.k=='name':
                v=s.find(e.v)
                return bool(v and v[1]=='place' and integer(v[0]) and e.v not in s.viewof)
            return e.k=='bin' and e.op in ('+','-') and bound(e.a) and bound(e.b)
        def vector(t):
            return (t==BYTES and 'Bytes' not in s.w.user
                    or t and t[0]=='path' and t[1]=='Vec' and 'Vec' not in s.w.user)
        def field(e):
            # A mutable parameter or self, then a direct field, then ordinary
            # field/index projections.  Preserve a root's emitted spelling.
            steps=[]
            while e.k in ('dot','index'):
                steps.append(e);e=e.e
            if e.k!='name' or not steps or steps[-1].k!='dot' or e.v in s.viewof: return None
            v=s.find(e.v)
            if not v or v[1]!='mref': return None
            t=v[0]
            for step in reversed(steps):
                if step.k=='dot':
                    if not t or t[0]!='path' or t[1] not in s.w.user: return None
                    t=s.fieldt(t,step.name)
                else:
                    if not vector(t) or not bound(step.i): return None
                    t=s.elem(t)
                if not t: return None
            return (v[2],rn(steps[-1].name)),t
        seen=set()
        for i,(arg,code) in enumerate(zip(args,codes)):
            mut=i<len(args)-1
            if arg is None or arg.mode!=('mut' if mut else '') or arg.name: return False
            e=arg.e
            if mut and e.k=='range':
                if not all(q is None or bound(q) for q in (e.a,e.b)): return False
                loc=field(e.e)
                if not loc or not vector(loc[1]): return False
            elif mut and e.k=='call':
                if (e.f.k!='dot' or e.f.name!='slice_mut' or e.targs or len(e.args)!=2
                        or any(a.mode or a.name or not bound(a.e) for a in e.args)): return False
                loc=field(e.f.e)
                if not loc or not vector(loc[1]): return False
            else:
                if not mut and e.k=='call':
                    if e.f.k!='dot' or e.f.name!='to_u64' or e.args or e.targs: return False
                    e=e.f.e
                loc=field(e)
                if not loc or not mut and not integer(loc[1]): return False
            key,_=loc
            if key in seen: return False
            root,name=key
            if not re.match(re.escape(('&mut ' if mut else '')+root+'.'+name)+r'(?=[.\[ ]|$)',code): return False
            if not mut and not any(k[0]==root for k in seen): return False
            seen.add(key)
        return True
    def first(s,ns,cs,need,names=(),roots=()):
        """Works out the places `need` before the list, as `let`s, and changes their codes in `cs` to the names. What stands
        before them goes along, in its order, unless it is pure and nothing of what goes along changes it."""
        if not need: return ''
        top=max(need);go=set(need)
        for j in range(top-1,-1,-1):
            if j in go: continue
            later=[ns[i] for i in go if i>j and isinstance(ns[i],N)]
            ch=mutnames(later)-{None} if later else set()
            if not s.pure(ns[j]) or isinstance(ns[j],N) and {m.v for m in walk([ns[j]]) if m.k=='name'}&ch: go.add(j)
        o='';b2='order:'
        for j in sorted(go):
            c=cs[j];n=ns[j]
            # Lending a variable does nothing, and what comes after it may need the variable: `f(mut v, v.reserve(8))`.
            if re.fullmatch(r'&mut \w+',c) and c[5:] in {rn(m.v) for m in walk([ns[i] for i in go if i>j and isinstance(ns[i],N)]) if m.k=='name'}: continue
            if isinstance(n,R) or n is None or c.startswith('&mut ') and not s.pure(n):
                # What is lent for changing stays where it is. Working out the place can only stop (an index), so that is
                # checked here, unless nothing after it could stop or do anything first.
                later=[ns[i] for i in go if i>j];place=re.sub(r'^(&mut |&)','',c)
                if all(s.pure(q) for q in later): continue
                used=set(re.findall(r'[A-Za-z_]\w*',place));ch={rn(z) for z in mutnames([q for q in later if isinstance(q,N)])-{None}}
                if n is not None and not re.search(r'[({?]',place.replace('.len()','')) and not used&ch: o+=f'let _ = &{place}; '
                else: s.warn(f'order of the parts of a list: {c[:60]}',getattr(n,'line',0) if isinstance(n,N) else 0)
                continue
            nm=names[j] if j<len(names) else ''
            if not nm or nm in roots or nm.startswith('self') or s.find(nm): s.lab+=1;nm=f'item_{s.lab}__'
            o+=f'let {nm} = {c}; ';cs[j]=nm
        STATS['order: '+s.file]+=1
        return o
    def inorder(s,ns,cs): return s.first(ns,cs,s.movedread(ns,cs))
    def tuple0(s,e,x):
        ts=x[1] if x and x[0]=='tup' and len(x[1])==len(e.es) else [None]*len(e.es)
        cs=[];tt=[]
        for y,t in zip(e.es,ts):
            r=s.ex(y,t);ty=t or r.t
            if ty and ty[0]=='int': ty=('int',)
            cs.append(s.own(r,ty) if ty else r.c);tt.append(ty)
        pre=s.inorder(e.es,cs);c='('+', '.join(cs)+(',' if len(cs)==1 else '')+')'
        return R(f'{{ {pre}{c} }}' if pre else c,('tup',tt))
    def x_list(s,e,x):
        if x and x[0]=='path' and x[1]=='Set' and e.es: r=s.x_list(e,P('Vec',x[2][0]));return R('Set::from_iter('+re.sub(r'^vec!',"",r.c)+')',x)
        el=None;kind='vec'
        if x:
            if x[0] in('slice','arr'): el=x[1];kind='arr'
            elif x[0]=='path' and x[1]=='Vec': el=x[2][0]
            elif x[0]=='path' and x[1]=='Bytes': el=U8
            elif x[0]=='path' and x[2] and not e.es: return R(x[1]+'::new()',x)
        elif e.es: kind='arr'
        if not e.es and x and x[0]=='slice': return R('&[]',x,'val',90)
        if not e.es: return R('Vec::new()' if kind=='vec' else '[]',x)
        rs=[]
        for y in e.es:
            hint=el or (rs[0].t if rs and rs[0].t and (rs[0].t[0]=='path' and rs[0].t[1] in s.w.enum or rs[0].t[0]=='tup' and any(q and q[0]=='path' and q[1] in s.w.enum for q in rs[0].t[1])) else None)
            rs.append(s.ex(y,hint))
        el=el or next((r.t for r in rs if r.t and r.t[0]!='int'),None)
        if not x and el==STR and all(r.lit for r in rs): el=('view',STR)
        if not x and len(rs)>1 and all(r.t and r.t[0]=='tup' for r in rs) and len({len(r.t[1]) for r in rs})==1:
            # rows with slices or arrays of different lengths in one column: every row gets a slice
            cols=[next((q for q in c if q and q[0]=='slice'),None) or (('slice',c[0][1]) if all(q and q[0]=='arr' and q[1]==U8 for q in c) else None) for c in zip(*(r.t[1] for r in rs))]
            if any(cols):
                # Keep the enum hints from the first row when coercing another column to a slice.
                h=('tup',[col or (t if t and t[0]=='path' and t[1] in s.w.enum else None) for col,t in zip(cols,rs[0].t[1])])
                dn=set(s.done);rs=[s.ex(y,h) for y in e.es];el=next((r.t for r in rs if r.t),el);s.done=dn|s.done
        elif not x: el=next((r.t for r in rs if r.t and r.t[0]=='slice'),el)
        sv=s.sl;s.sl=True;cs=[s.own(r,el) if el else r.c for r in rs];s.sl=sv
        if cs and rs[0].lit and el and el[0]=='path' and el[1] in INTS and re.fullmatch(r'-?\d[\d_]*',cs[0]) and not x: cs[0]+=el[1]
        c='['+', '.join(cs)+']'
        if kind=='vec': return R('vec!'+c,x)
        if x and x[0]=='slice': return R('&'+c,x,'val',90)
        return R(c,('arr',el,N('int',v=str(len(cs)),suf=None)))
    def x_repeat(s,e,x):
        el=x[1] if x and x[0] in('arr','slice') else (x[2][0] if x and x[0]=='path' and x[2] else None)
        r=s.ex(e.e,el);n=s.constn(e.n)
        if r.lit and re.fullmatch(r'-?[\d_]+',r.c) and el and el[0]=='path' and el[1] in INTS: r=R(r.c+el[1],el,lit=True)
        v='vec!' if x and x[0]=='path' else ''
        return R(f'{v}[{s.own(r,el) if el else r.c}; {n}]',x if v else ('arr',el or r.t,e.n))
    def x_compr(s,e,x):
        s.push()
        vt=s.w.norm(e.vty) if getattr(e,'vty',None) else None
        mode=getattr(e,'mode','')
        if e.src.k=='rng':
            if mode: s.warn('explicit ownership mode on comprehension range',e.line)
            if vt is None:
                it,_=s.rng(e.src);pt=e.pat.name;s.bind(pt,U64,'place')
            elif vt[0]=='path' and vt[1] in INTS:
                it,t=s.rng(e.src,vt);pt=s.pat(e.pat,t,'place')
            else:
                s.warn(f'unsupported comprehension range type: {vt}',e.line)
                it,t=s.rng(e.src);pt=s.pat(e.pat,t,'place')
            it='('+it+')'
        else:
            r=s.ex(e.src);et=s.elem(r.t)
            if vt is not None and et!=vt and et!=('view',vt): s.warn(f'the items of a comprehension are {et}, not {vt}',e.line)
            if mode=='move':
                if r.k in ('ref','mref') or r.t and r.t[0] in ('slice','view'):
                    s.warn('moving a borrowed comprehension source',e.line)
                pt=s.pat(e.pat,et,'place');it=s.par(r,95)+'.into_iter()'
            else:
                if mode: s.warn(f'unsupported comprehension ownership mode: {mode}',e.line)
                pt,_=s.forpat(e.pat,et);it=s.par(r,95)+'.iter()'
        el=x[2][0] if x and x[0]=='path' and x[2] else None
        gate=s.ex(e.g).c if e.g else None
        r=s.ex(e.e,el);c=s.own(r,el or r.t);s.pop()
        if gate is not None and (vt is not None or mode=='move'):
            return R(f'{it}.filter_map(|{pt}| if {gate} {{ Some({c}) }} else {{ None }}).collect::<Vec<_>>()',P('Vec',el or r.t))
        g=f'.filter(|&{pt}| {gate})' if gate is not None else ''
        return R(f'{it}{g}.map(|{pt}| {c}).collect::<Vec<_>>()',P('Vec',el or r.t))
    def constpath(s,n):
        """A constant by its path. One that is worked out at first use is behind a `LazyLock`."""
        t=s.w.norm(s.w.const[n].ty);c=s.w.rpath(n);return R(f'(*{c})',t,'place') if n in s.w.lazy else R(c,t)
    def x_name(s,e,x):
        v=s.find(e.v)
        if v:
            t,k,c=v;r=R(c,t,k);r.name=e.v;return r
        if s.ns and s.ns+'.'+e.v in s.w.const: return s.constpath(s.ns+'.'+e.v)
        if e.v in s.w.const:
            t=s.w.norm(s.w.const[e.v].ty)
            r=R(rn(e.v),t,'val' if s.cp(t) else 'place')
            if e.v in s.lazy or e.v in s.w.lazy: return R(f'(*{rn(e.v)})',t,'place')
            if t==STR: r.k='ref';r.lit=True
            if t==U64: r.us=None
            return r
        if e.v in s.w.fn:
            f=s.w.fn[e.v];return R(rn(e.v),('fn',[(p.mode,s.w.norm(p.ty)) for p in f.params],s.w.norm(f.ret),mkun([s.w.norm(t) for t in f.fails]) if f.fails else None))
        if e.v in PRIM: return R(e.v,('type',e.v))
        if e.v[:1].isupper() or e.v in ROOTNS(): return R(e.v,('ns',e.v))
        s.warn(f'unbound: {e.v}',e.line)
        return R(rn(e.v),None)
    def path(s,e):
        """dotted names that are not value accesses, or None"""
        if e.k=='name':
            if s.find(e.v): return None
            if e.v in s.w.const: return None
            if s.ns and s.ns+'.'+e.v in s.w.const: return None
            if e.v=='bind' and not CONF.std and CONF.ns!='bind' and 'bind' not in CONF.ext: return ['std','bind']
            if e.v[:1].isupper() or e.v in ROOTNS() or e.v in PRIM: return [e.v]
            return None
        if e.k=='dot':
            p=s.path(e.e)
            return p+[e.name] if p else None
        return None
    def variant(s,n,x,line=0):
        """(enum name, variant)"""
        if x and x[0]=='view': x=x[1]
        if x and x[0]=='path' and x[1] in s.w.enum:
            for v in s.w.enum[x[1]].variants:
                if v.name==n: return x[1],v
        c=[k for k in dict.fromkeys(s.w.variants.get(n,[])) if k in s.w.enum and any(v.name==n for v in s.w.enum[k].variants)]
        u=[k for k in c if k in s.w.user]
        if n in('Some','None'): u=['Option']
        if n in('Ok','Err'): u=['Result']
        c=u or c
        if len(c)!=1 or x is None and n not in('Some','None','Ok','Err'): s.warn(f'variant guess: .{n} for {x} of {c[:4]}',line)
        if not c: return None,None
        return c[0],next(v for v in s.w.enum[c[0]].variants if v.name==n)
    def mkvar(s,en,v,args,fields,x,line):
        if en in('Option','Result'): pre=v.name
        else: pre=f'{s.tn(en)}::{v.name}'
        d=s.w.enum[en];m={}
        if x and x[0]=='view': x=x[1]
        if x and x[0]=='path' and x[1]==en:
            m=dict(zip([g[0] for g in d.gen],x[2]))
        else: x=None
        fts=[(a,sub(s.w.norm(t),m)) for a,t in v.fields]
        gen=[g[0] for g in d.gen]
        if v.kind=='unit': return R(pre,x or P(en,*[None for _ in gen]))
        cs=[]
        m2=dict(m)
        def one(ae,t):
            unk=t and t[0]=='path' and t[1] in gen and t[1] not in m
            r=s.ex(ae,None if unk else t)
            if unk: m2[t[1]]=r.t if not(r.t and r.t[0]=='view') else r.t; t=r.t
            return s.own(r,t) if t and not(t==STR and en in s.w.sstr) else r.c
        if fields is not None:
            fm={};ns=[]
            for n,ve,_ in fields:
                ve=ve if ve is not None else N('name',v=n,line=line);ns.append(ve);t=dict(fts).get(n);fm[n]=one(ve,t)
            ks=list(fm);z=[fm[k] for k in ks];pre2=s.inorder(ns,z) if len(z)==len(ns) else '';fm=dict(zip(ks,z))
            for n,t in fts:
                if n not in fm:
                    if v.defaults.get(n) is None: s.warn(f'field left out: {en}.{v.name}.{n}',line)
                    else: fm[n]=one(v.defaults[n],t)
            if v.kind=='one': c=f'{pre}({next(iter(fm.values()))})'
            else: c=pre+' { '+', '.join(f'{rn(n)}: {fm[n]}' if fm[n]!=rn(n) else rn(n) for n in fm)+' }'
            if pre2: c=f'{{ {pre2}{c} }}'
        elif args is None and fts and all(v.defaults.get(n) is not None for n,_ in fts): return s.mkvar(en,v,None,[],x,line)
        elif args is None: return R(pre,('ctor',en,v.name))
        else:
            for a,(n,t) in zip(args,fts): cs.append(one(a.e,t))
            pre2=s.inorder([a.e for a in args[:len(cs)]],cs)
            if v.kind=='rec': c=pre+' { '+', '.join(f'{rn(n)}: {q}' if q!=rn(n) else rn(n) for (n,_),q in zip(fts,cs))+' }'
            else: c=f'{pre}({", ".join(cs)})'
            if pre2: c=f'{{ {pre2}{c} }}'
        rt=x or P(en,*[m2.get(g) for g in gen])
        return R(c,rt)
    def x_var(s,e,x):
        if x and x[0]=='path' and x[1] in s.w.struct and s.w.struct[x[1]].user and False: pass
        y=x[1] if x and x[0]=='view' else x
        if y and y[0]=='path' and (y[1],e.name) in s.w.meth and e.fields is None and not any(v.name==e.name for v in getattr(s.w.enum.get(y[1]),'variants',[])):
            f=N('name',v=y[1].split('.')[0],line=e.line)
            for q in y[1].split('.')[1:]+[e.name]: f=N('dot',e=f,name=q,line=e.line)
            return s.pathcall(y[1].split('.')+[e.name],N('call',f=f,targs=[],args=e.args or [],line=e.line),x)
        en,v=s.variant(e.name,x,e.line)
        if not en: s.warn(f'no variant: {e.name}',e.line);return R(f'todo_variant!({e.name})',x)
        return s.mkvar(en,v,e.args,e.fields,x,e.line)
    def x_lit(s,e,x):
        if e.name is None:
            y=x[1] if x and x[0]=='view' else x
            if not(y and y[0]=='path' and y[1] in s.w.struct): s.warn(f'struct literal without a type: {x}',e.line);return R('todo_lit!()',x)
            return s.x_lit(N('lit',name=N('tkey',v=y[1]),fields=e.fields,base=e.base,line=e.line),y)
        nn=e.name if isinstance(e.name,str) else getattr(e.name,'v',None) or '.'.join(s.path(e.name) or ['?'])
        p=[e.name.v] if e.name.k in('name','tkey') else s.path(e.name)
        n=s.w.tkey(p);en=s.w.tkey(p[:-1]) if len(p)>=2 else ''
        if en in s.w.enum and any(v.name==p[-1] for v in s.w.enum[en].variants):
            v=next(v for v in s.w.enum[en].variants if v.name==p[-1])
            return s.mkvar(en,v,None,e.fields,x,e.line)
        if n=='Self' and s.w.selfty: n=s.w.selfty[1]
        if n not in s.w.struct: s.warn(f'struct lit: {n}',e.line);return R(f'todo_lit!({n})',x)
        if n=='Vec' and n not in s.w.user and len(e.fields)==1: return s.ex(e.fields[0][1] or N('name',v=e.fields[0][0],line=e.line),x)
        d=s.w.struct[n];fm={f.name:f for f in d.fields};out=[];given=set()
        m={};gen=[g[0] for g in d.gen]
        if x and x[0]=='path' and x[1]==n: m=dict(zip(gen,x[2]))
        if getattr(e.name,'targs',None): m=dict(zip(gen,map(s.w.norm,e.name.targs)))
        vals={}
        for fn,ve,com in e.fields:
            given.add(fn);t=sub(s.w.norm(fm[fn].ty),m) if fn in fm else None
            r=s.ex(ve if ve is not None else N('name',v=fn,line=e.line),t)
            if t and gen: unify(s.w.norm(fm[fn].ty),r.t,gen,m)
            c=s.own(r,t) if t and not(t==STR and n in s.w.sstr) else r.c
            if f'{n}.{fn}' in CONF.shared: c=f'std::rc::Rc::new({c})'
            vals[fn]=(c,com)
        fs=list(vals);cs=[vals[f][0] for f in fs];pre=s.inorder([ve if ve is not None else N('name',v=fn,line=e.line) for fn,ve,_ in e.fields],cs) if len(fs)==len(e.fields) else ''
        for fn,c in zip(fs,cs):
            com=vals[fn][1]
            out.append(s.lead(com)+(f'{rn(fn)}: {c}' if c!=rn(fn) else rn(fn)))
        if e.base is not None:
            b=s.ex(e.base);c=b.c
            if b.k in('ref','mref'):  # what is left of a borrowed base is copied, or all of it has to be
                left=[f for f in d.fields if f.name not in given]
                if all(s.cp(sub(s.w.norm(f.ty),m)) for f in left): c='*'+s.par(b,90)
                else: s.warn(f'the rest of a borrowed {n} does not copy',e.line)
            out.append('..'+c)
        else:
            for f in d.fields:
                if f.name not in given:
                    if f.default is None: s.warn(f'missing field: {n}.{f.name}',e.line);continue
                    sv=s.env;s.env=[{}];t=sub(s.w.norm(f.ty),m)
                    dv=f.default;cv=s.w.const.get(dv.v,s.w.const.get(n.split('.')[0]+'.'+dv.v)) if dv.k=='name' and n not in s.w.user else None
                    if cv is not None and not getattr(cv,'user',False) and getattr(cv,'val',None) is not None: dv=cv.val   # a private constant of another package
                    r=s.ex(dv,t);out.append(f'{rn(f.name)}: std::rc::Rc::new({s.own(r,t)})' if f'{n}.{f.name}' in CONF.shared else f'{rn(f.name)}: {s.own(r,t)}');s.env=sv
        nl='\n' if any('//' in o for o in out) else ' '
        ta=getattr(e.name,'targs',None)   # `Pane<u64> { owner: 10 }`: Rust would take `i32` where nothing else says the type
        c=s.tn(n)+('::<'+', '.join(s.ty(s.w.norm(q)) for q in ta)+'>' if ta and len(ta)==len(gen) else '')+' {'+nl+(','+nl).join(out)+nl+'}'
        return R(f'{{ {pre}{c} }}' if pre else c,P(n,*[m.get(g) for g in gen]),'val',94)
    # field and method access
    def fieldt(s,t,n):
        if t and t[0]=='view': t=t[1]
        if t is None: return None
        if t[0]=='tup' and n.isdigit() and int(n)<len(t[1]): return t[1][int(n)]
        if t[0]=='path' and t[1] in s.w.struct:
            d=s.w.struct[t[1]]
            for f in d.fields:
                if f.name==n: return sub(s.w.norm(f.ty),dict(zip([g[0] for g in d.gen],t[2])))
        return None
    def sharemark(s,t,n):
        if t and t[0]=='view': t=t[1]
        k=f'{t[1]}.{n}' if t and t[0]=='path' else ''
        if k not in CONF.shared: return ''
        CONF.sharedseen.add(k);return share.M
    def x_dot(s,e,x):
        p=s.path(e)
        if p: return s.pathval(p,x,e)
        b=s.ex(e.e)
        if e.name=='items' and b.t and (b.t[1] if b.t[0]=='view' else b.t)[1]=='Vec' and 'Vec' not in s.w.user:
            # the `buf` of a list is the list here, but its functions are those of `buf`
            b=copy.copy(b);b.t=('view',BufT(b.t[1])) if b.t[0]=='view' else BufT(b.t);return b
        if e.name=='len' and (s.fieldt(b.t,'len') is None or (b.t[1] if b.t[0]=='view' else b.t)==BYTES):
            return s.lenof(b)
        if b.t==P('Wall') and e.name=='ns': return R(b.c,P('i64'))
        t=s.fieldt(b.t,e.name)
        if t is None and b.t is not None: s.warn(f'field: {b.t}.{e.name}',e.line)
        r=R(s.par(b,95)+'.'+rn(e.name)+s.sharemark(b.t,e.name),t,'place');r.root=b.root or b.name
        bt=b.t[1] if b.t and b.t[0]=='view' else b.t
        if t==STR and bt and bt[0]=='path' and bt[1] in s.w.sstr: r.k='ref'
        return r
    def lenof(s,b):
        c=s.par(b,95)+'.len()'
        if b.t and b.t[0]=='path' and b.t[1] not in('Vec','Bytes','str'): return R(c,U64)
        return R(c+' as u64',U64,'val',80,us=c)
    def pathval(s,p,x,e):
        n=p[-1];en=s.w.tkey(p[:-1]) if len(p)>=2 else ''
        if en in s.w.enum:
            v=next((v for v in s.w.enum[en].variants if v.name==n),None)
            if v: return s.mkvar(en,v,None,None,x,e.line)
        full='.'.join(p)
        if own_path(p) and n in s.w.const: return s.x_name(N('name',v=n,line=e.line),x)
        if p[0]=='std' and len(p)==3 and p[1] in PRIM and n in('MAX','MIN','INFINITY','NAN','EPSILON','NEG_INFINITY'): return R(f'{p[1]}::{n}',P(p[1]))
        if p[0]=='std' and p[1] in PRIM and n=='MAX_U64': return R(f'{p[1]}::MAX as u64',U64,'val',80)
        if p[0]=='std' and p[1]=='os' and len(p)==3 and re.match(r'E(?!POLL)[A-Z0-9]+$',n): return R('libc::'+n,P('i32'))
        c=STDCONST.get(full)
        if c: return R(c[0],c[1],'val',c[2] if len(c)>2 else 100)
        if full in s.w.const:
            return s.constpath(full)
        if len(p)>=2 and os.environ.get('B2R_STRICT_SOURCE')=='1' and not CONF.std:
            sv=s.w.svc_of(p[:-1],s.ns)
            if n in getattr(sv,'helpers',{}): return R(f'{s.svcpath(sv)}::{rn(n)}',x)
        if full in s.w.fn: return R(s.w.rpath(full),None)
        # a field of a constant or value under an uppercase name
        if p[0] in s.w.const:
            r=s.x_name(N('name',v=p[0],line=e.line),None)
            for q in p[1:]: r=R(r.c+'.'+rn(q),s.fieldt(r.t,q),'place')
            return r
        for i in range(len(p)-1,1,-1):
            q='.'.join(p[:i]);k=q if q in s.w.const else p[i-1] if own_path(p) and p[i-1] in s.w.const else None
            if k:
                r=R(rn(k.split('.')[-1]) if k==p[i-1] else s.w.rpath(q),s.w.norm(s.w.const[k].ty),'place')
                for f in p[i:]: r=s.lenof(r) if f=='len' and s.fieldt(r.t,'len') is None else R(r.c+'.'+rn(f),s.fieldt(r.t,f),'place')
                return r
        s.warn(f'path: {full}',e.line);return R(full.replace('.','::'),None)
    def x_index(s,e,x):
        b=s.ex(e.e);i=s.ex(e.i,U64)
        r=R(f'{s.par(b,95)}[{s.asus(i)}]',s.elem(b.t),'place');r.root=b.root or b.name
        if r.t==STR and re.match(r'(rt::(\w+::)*)?[A-Z][A-Z0-9_]*$',b.c): r.lit=True;r.k='ref'
        return r
    def elem(s,t):
        if t is None: return None
        if t[0]=='view': return s.elem(t[1])
        if t[0] in('slice','arr'): return t[1]
        if t==BYTES: return U8
        if t[0]=='path' and t[2]: return t[2][0]
        return None
    def x_range(s,e,x):
        b=s.ex(e.e);a=s.asus(s.ex(e.a,U64)) if e.a is not None else '';z=s.asus(s.ex(e.b,U64)) if e.b is not None else ''
        if a=='0': a=''
        t=('slice',s.elem(b.t)) if b.t!=STR and b.t!=('view',STR) else ('view',STR)
        pre=''
        if re.search(r'&mut '+re.escape(b.c)+r'\b',z): s.lab+=1;pre=f'let end_{s.lab}__ = {z}; ';z=f'end_{s.lab}__'
        r=R(sliced(s.par(b,95),a,z),t,'val',90)
        if pre: r=R('{ '+pre+r.c+' }',t,'val',100)
        r.root=b.root or b.name;return r
    # calls
    def wrap(s): return s.fc and s.fc.wrap
    def callsig(s,f,args,e,x,recv=None,targs=[]):
        """args: list of (mode,Node|R); returns (arg codes, ret type, fail type)"""
        gen=[g[0] for g in f.gen];m={}
        for g,t in zip(gen,targs): m[g]=s.w.norm(t)
        gen+=[g for g in getattr(f,'trgen',()) if g not in gen]   # of the trait
        gen+=[v for v in errvars(f) if v not in gen]
        ps=f.params;codes=[];hoistable=set()
        sv=s.w.selfty
        pts=[s.w.norm(p.ty) for p in ps]
        rt=s.w.norm(f.ret)
        if x and gen: unify(rt,x,gen,m) if not (rt and rt[0]=='path' and rt[1] in gen) else None
        left=[];order=[a for a in args if a.name is None];named={a.name:a for a in args if a.name}
        al=[];last=None
        if order and len(order)<len(ps)-len([p for p in ps if p.name in named]) and ps[-1].name not in named and pts[-1] and pts[-1][0]=='fn' and not isinstance(order[-1].e,R) and order[-1].e.k=='closure': last=order.pop()
        for i,p in enumerate(ps):
            if last is not None and i==len(ps)-1: al.append(last)
            elif p.name in named: al.append(named[p.name])
            elif order: al.append(order.pop(0))
            else: al.append(None)
        opt=[n for n in named if n not in {p.name for p in ps}]
        if opt and ps and al[-1] is None and pts[-1] and pts[-1][0]=='path' and pts[-1][1] in s.w.struct:
            al[-1]=N('arg',mode='',name=None,e=N('lit',name=None,fields=[(n,named[n].e,[]) for n in opt],base=None,line=e.line));opt=[]
        for i,pt in enumerate(pts):
            if opt and al[i] is None and pt and pt[0]=='path' and pt[1] in s.w.struct and set(opt)<={z.name for z in s.w.struct[pt[1]].fields}:
                al[i]=N('arg',mode='',name=None,e=N('lit',name=None,fields=[(n,named[n].e,[]) for n in opt],base=None,line=e.line));opt=[]
        if opt or order: s.warn(f'arguments without a parameter: {f.name} {opt or len(order)}',e.line)
        for p,pt,a in zip(ps,pts,al):
            if a is None:
                if p.default is None: s.warn(f'missing arg: {f.name}.{p.name}',e.line);continue
                r=s.ex(p.default,pt);codes.append(s.coerce_arg(r,p.mode,pt));continue
            qt=sub(pt,m) if gen else pt
            unk=gen and has_var(qt,gen)
            ae=a.e
            if isinstance(ae,R): r=ae
            elif ae.k=='mode': ae=ae.e;r=None
            else: r=None
            if r is None and pt and pt[0]=='fn' and errvar(pt[3]) and pt[3][1] not in m:
                same=[(z.mode,zt,za.e) for z,zt,za in zip(ps,pts,al) if za is not None and zt and zt[0]=='fn' and zt[3]==pt[3]]
                if len(same)>1 and all(not isinstance(q,R) and q.k=='closure' for *_,q in same):
                    dn=set(s.done);fs=[]
                    for zm,zt,q in same: s.arg(q,zm,s.genref(zt,sub(zt,{**m,pt[3][1]:INFER}),gen));fs.append(s.last_fal)
                    s.done=dn
                    if mkun(fs)!=NOERR: m[pt[3][1]]=mkun(fs);qt=sub(pt,m);unk=has_var(qt,gen)
            if r is None and pt and pt[0]=='fn' and errvar(pt[3]) and pt[3][1] not in m:
                v=pt[3][1];qt=s.genref(pt,sub(pt,{**m,v:INFER}),gen)
                if ae.k=='closure': codes.append(s.lentarg(s.arg(ae,p.mode,qt),f,pt,qt,gen));m[v]=s.last_fal
                else:
                    q=s.ex(ae,qt);ef=q.t[3] if q.t and q.t[0]=='fn' else None;m[v]=ef or NOERR;c=q.c
                    if ef and ae.k=='name' and (s.find(ae.v) or ('',''))[1]=='fn': s.mark(q);c=s.givenon(c,pt,q.t,gen)
                    if not ef: z=', '.join('abcdefgh'[:len(pt[1])]);y=', '.join(('&' if q.t and q.t[0]=='fn' and i<len(q.t[1]) and h and h[0]=='path' and h[1] in gen and q.t[1][i][1] and s.cp(q.t[1][i][1]) else '')+n for i,(n,(_,h)) in enumerate(zip('abcdefgh',pt[1])));c=f'|{y}| -> Result<_, std::convert::Infallible> {{ Ok({c}({z})) }}'
                    codes.append(c);s.last_ret=q.t[2] if q.t and q.t[0]=='fn' else None
                if s.last_ret: unify(pt[2],s.last_ret,gen,m)
                continue
            if r is None and ae.k=='closure' and f.user and f.fails and qt[0]=='fn' and qt[3] is None and qt[2] in(None,UNIT) and fails(ae.body):
                # In Blood the error leaves the function that runs the block at once, and its `defer`s run. Here the block notes the
                # error and does nothing from then on, while the function goes on to its end. Whether that makes a difference has to
                # be looked at for each place: `Conf.leaves`.
                why=CONF.leaves.get((s.curfn.name.split('.')[-1] if s.curfn else None,f.name.split('.')[-1]))
                if why is None: s.warn(f'an error leaves the block for {f.name}',e.line);codes.append('todo_leave!()');continue
                s.lab+=1;s.leftwhy=why;n=f'left_{s.lab}__';c=s.arg(ae,p.mode,('fn',qt[1],UNIT,INFER));z,c=re.match(r'\|([^|]*)\| (.*)',c,re.S).groups()
                codes.append(f'|{z}| if {n}.is_none() {{\n{n} = (|| {c})().err();\n}}');left.append((n,s.last_fal))
                continue
            if r is None and (ae.k=='closure' or qt and qt[0]=='fn'):
                codes.append(s.arg(ae,p.mode,s.genref(pt,qt,gen) if ae.k=='closure' else qt))
                if gen and pt[0]=='fn' and getattr(s,'last_ret',None): unify(pt[2],s.last_ret,gen,m)
                continue
            if r is None and qt==STR and p.mode=='' and ae.k in('if','match','blk'): 
                r=s.strarg(ae)
            if r is None and qt==('slice',U8) and ae.k in('if','match'): codes.append(s.bytesof(ae));continue
            if r is None: r=s.ex(ae,None if (unk and qt[0]=='path' and qt[1] in gen) else qt)
            if p.mode=='move': r=s.taken(r);r.moved=True
            if gen: unify(pt,r.t,gen,m)
            q2=sub(pt,m) if gen else pt
            if gen and p.mode=='' and pt and pt[0]=='path' and pt[1] in gen and not pt[2] and not any(g==pt[1] and any(s.w.norm(q)[1]=='Copy' for q in b) for g,b in f.gen) and (CONF.std or getattr(f,'user',False) or str(getattr(f,'file','')).endswith('_tests.blood') or getattr(f,'full','').startswith(('std.Map.','std.Set.','std.Vec.','std.slice.','std.test.','std.json.encode'))): codes.append(f'&Str::lit({r.c})' if q2==STR and r.lit and r.c.startswith('"') else f'&Str::from({r.c})' if q2==STR and (r.lit or r.t and r.t[0]=='view') else r.c if r.k in('ref','mref') or r.t and r.t[0] in('view','slice') else '&'+s.par(r,90));continue
            if gen and p.mode=='' and pt and pt[0]=='path' and pt[2] and has_var(pt,gen) and not s.cp(pt) and s.cp(q2) and f.user: codes.append(r.c if r.k in('ref','mref') else '&'+s.par(r,90));continue
            codes.append(s.coerce_arg(r,p.mode,q2))
            if p.mode!='mut' and codes[-1][:1] not in('&','|','*') and q2[0]!='slice' and q2!=STR: hoistable.add(len(codes)-1)
        roots=set();lentm=set()
        for ci,c in enumerate(codes):
            mm=re.match(r'^&mut (\w+)',c)
            if mm:
                roots.add(mm.group(1))
                if mm.end()==len(c): lentm.add(mm.group(1))
            elif re.match(r'^\w+$',c):
                for e2 in reversed(s.env):
                    hit=[v for v in e2.values() if v[2]==c]
                    if hit:
                        if hit[0][1]=='mref':
                            roots.add(c)
                            if len(codes)!=len(ps) or ps[ci].mode=='mut': lentm.add(c)
                        break
        if len(codes)==len(al):
            for i,a in enumerate(al):
                m0=re.match(r'^&(\w+)[.\[]',codes[i])
                if m0 and m0[1] in lentm and a is not None and isinstance(a.e,N) and s.heaped(a.e): codes[i]=s.held(R(codes[i][1:],None,'place',100),a.e,rootname(a.e),[N('expr',e=e)])
        s.hoists=[]
        # An argument that reads what the call borrows for changing, itself or through a view of a part, is worked out before it.
        seen=roots|{v for v,o in s.viewof.items() if o in roots}
        now={i for i in hoistable if any(re.search(r'\b'+x+r'\b',codes[i]) for x in seen) and not re.match(r'^\w+$',codes[i])}
        if len(codes)==len(al):
            ns=[a.e if a is not None else None for a in al]
            if now and s.disjoint_field_args(al,codes,now):
                STATS['disjoint field arguments: '+s.file]+=1
                now.clear()
            pre=s.first(ns,codes,now|s.movedread(ns,codes),[rn(p.name) for p in ps],roots)
            if pre: s.hoists.append(pre.rstrip())
        elif now: s.warn(f'arguments of {f.name} in an unknown order',e.line)
        ret=sub(rt,m) if gen else rt
        if ret and has_var(ret,gen): ret=x or sub(ret,{g:None for g in gen})
        if s.w.stdimpl.get('std.Json'):
            for (g,bs),t in zip([q[:2] for q in f.gen],[m.get(q[0]) for q in f.gen]):
                if t and any(b==('path','std.Json',[]) or s.w.norm(b)==('path','std.Json',[]) or b==('path','Json',[]) for b in (bs if isinstance(bs,list) else [bs])): s.needimpl('std.Json',t)
        fl=[s.w.norm(t) for t in f.fails]
        fal=None
        if fl:
            for v in errvars(f):
                if v not in m: s.warn(f'error of {f.name} unknown',e.line)
            fal=sub(mkun(fl),m)
        if left:
            to=mkun([fal,*[t for _,t in left]]);s.left=[(n,s.conv('e',t,to),s.ty(t)) for n,t in left],s.conv('e',fal,to);fal=to
        if getattr(f,'full','') in('std.slice.sort','std.Vec.sort','std.slice.sort_unstable','std.Vec.sort_unstable') and m.get('T') in(P('f64'),P('f32')): codes[0]=f'rt::{m["T"][1]}_keys({codes[0]})'
        return codes,ret,fal,m
    left=None;leftwhy='';curfn=None
    def x_call(s,e,x):
        f=e.f
        if f.k=='name':
            v=s.find(f.v)
            if v and v[0] and v[0][0]=='fn':
                ft=v[0]
                if getattr(v,'id',None): s.muts.add(v.id)
                cs=[s.arg(a.e,m or a.mode,t) for a,(m,t) in zip(e.args,ft[1])]
                pre=''
                for i,c in enumerate(cs):
                    if re.search(r'(?<![\w.])'+re.escape(v[2])+r'\(',c): s.lab+=1;pre+=f'let arg_{s.lab}__ = {c}; ';cs[i]=f'arg_{s.lab}__'
                c=f'{v[2]}({", ".join(cs)})';return R(f'{{ {pre}{c} }}' if pre else c,ft[2],fal=ft[3])
            q=s.ns+'.'+f.v if s.ns else ''
            if q in s.w.fn: return s.pathcall(q.split('.'),e,x)
            # Blood looks beside the function as well: `io_of` in `std.sys.SystemFs` is `std.sys.io_of`.
            q=s.beside
            while q:
                if q+'.'+f.v in s.w.fn: return s.pathcall((q+'.'+f.v).split('.'),e,x)
                q=q.rpartition('.')[0]
            if f.v in s.w.fn:
                d=s.w.fn[f.v];cs,rt,fal,m=s.callsig(d,e.args,e,x,targs=e.targs)
                if not d.user: s.w.used.add(f.v)  # a function of std in a file without a namespace
                r=s.retkind(R(s.hoisted(f'{("self::" if v else "") if d.user else "rt::"}{rn(f.v)}{s.turbo(d,e)}({", ".join(cs)})'),rt,fal=fal),d);return r
            if f.v in ('assert_eq',): pass
            if f.v=='size_of' or f.v=='align_of': return R(f'std::mem::{f.v}::<{s.ty(e.targs[0])}>() as u64',U64,'val',80)
            if f.v in s.w.alias and any(q.split('.')[-1]==f.v for q in s.w.refined) and len(e.args)==1: t=s.w.norm(s.w.alias[f.v]);return R(f'{f.v}({s.rv(s.ex(e.args[0].e,t)).c})',t)
            if f.v[:1].isupper() and f.v in s.w.struct: 
                s.warn(f'ctor call: {f.v}',e.line)
            if f.v[:1].isupper():
                en,v=s.variant(f.v,x,e.line)
                if en: return s.mkvar(en,v,e.args,None,x,e.line)
            if f.v=='dbg': return s.ex(e.args[0].e,x)
            s.warn(f'call unbound: {f.v}',e.line)
            return R(f'{rn(f.v)}({", ".join(s.ex(a.e).c for a in e.args)})',None)
        if f.k=='dot' and f.e.k=='name' and f.e.v=='verify' and f.name in('property','check'):
            g={a.name:a.e for a in e.args if a.name};cl=next(a.e for a in e.args if not a.name or a.e.k=='closure');cl.params=[('mut',cl.params[0][1],P('Tape'))]
            for a in g:
                if a not in('seed','trials','name','shrink_replays'): s.warn(f'option {a} of verify.{f.name}',e.line)  # `shrink_replays` counts only after a failure
            opt=lambda n,d:s.rv(s.ex(g[n],U64)).c if n in g else d
            c=s.closure(cl,None);c=re.sub(r'^\|[^|]*\|',f'|{rn(cl.params[0][1])}: &mut Tape|',c,count=1);nm=s.ex(g['name'],STR) if 'name' in g else R('"property"',STR,'ref',lit=True)
            return R(f'rt::testing::property({s.borrow(nm,STR)}, {opt("seed","0")}, {opt("trials","100")}, {c})',UNIT if f.name=='property' else P('Proof'))
        if f.k=='dot':
            p=s.path(f)
            if p: return s.pathcall(p,e,x)
            b=s.ex(f.e)
            if f.e.k=='name' and f.e.v in s.w.const and not s.find(f.e.v): b.k='place' if not s.cp(b.t) else b.k
            return s.method(b,f.name,e,x)
        r=s.ex(f)
        return R(f'({r.c})({", ".join(s.ex(a.e).c for a in e.args)})',r.t[2] if r.t and r.t[0]=='fn' else None)
    def givenon(s,c,pt,t,gen):
        """A callback handed on. Where the other function lends an item that this one gets by value, a closure stands between."""
        by=[x and x[0]=='path' and x[1] in gen and a and s.cp(a) for (_,x),(_,a) in zip(pt[1],t[1])]
        if not any(by): return '&mut '+c
        ns='abcdefgh'[:len(by)];return f'|{", ".join(("&" if b else "")+n for n,b in zip(ns,by))}| {c}({", ".join(ns)})'
    def lentarg(s,c,f,pt,qt,gen):
        """A closure for a function that knows nothing of the type: a text is lent as `&Str`. Sorting by a float needs an order for it."""
        if any(x and x[0]=='path' and x[1] in gen for _,x in pt[1]): c=re.sub(r'^\|[^|]*\|',lambda m:m[0].replace(': &str',': &Str'),c,count=1)
        if getattr(f,'full','') in('std.slice.sort_by_key','std.Vec.sort_by_key') and s.last_ret in(P('f64'),P('f32')): c=f'rt::by_{s.last_ret[1]}({c})'
        return c
    def hoisted(s,c):
        c=re.sub(r'^rt::vec_::(sort|sort_unstable)(\(rt::f(?:64|32)_keys\()',r'rt::slice::\1\2',c)
        if CONF.std: c=re.sub(r'^(rt::(?:radix_sort|stable_radix_run))::<f(64|32)>\((\w+)\)$',r'\1::<rt::F\2Ord>(rt::f\2_keys(\3))',c)   # floats have no order in Rust
        h=s.hoists;s.hoists=[]
        if s.left:
            (l,own),s.left=s.left,None
            c=f'{{\n// The error leaves the call only at its end. {s.leftwhy}\n'+''.join(f'let mut {n}: Option<{t}> = None;\n' for n,_,t in l)+f'let done__ = {c};\n'+''.join(f'if let Some(e) = {n} {{ Err({q}) }} else ' for n,q,_ in l)+f'{{ done__.map_err(|e| {own}) }}\n}}'
        return '{ '+' '.join(h)+' '+c+' }' if h else c
    caught=();ns='';beside='';lazy=set();litstr=False;patdepth=0;guards=None;hoists=[];constmode=False;scoped=frozenset()
    def bound(s,t):
        if t[1] in('std.Json','Json') and 'Json' not in s.w.traits: return 'rt::Json'
        q=t[1].split('.');ext=external_package(q);return s.w.ext_crate(ext)+'::'+q[-1] if ext else q[-1]+'<'+', '.join(s.ty(a) for a in t[2])+'>' if len(t)>2 and t[2] else {'Eq':'PartialEq','Show':'std::fmt::Display','Hash':'rt::Hash','Storable':'Sized','Discard':'Sized','Portable':'Send','Shareable':'Sync'}.get(q[-1],q[-1])
    def turbo(s,d,e):
        q=d.name.split('.');o=s.w.struct.get(q[-2]) or s.w.enum.get(q[-2]) if (CONF.std or getattr(d,'file','')=='std/heap/binary_heap.blood') and len(q)>1 and q[-2][:1].isupper() and q[-2] not in OWNTYPES|{'Ptr','MutPtr'} else None
        if o is not None and o.gen and len(e.targs)==len(o.gen): return ''
        return '::<'+', '.join(['_' for v in errvars(d) if not any(g[0]==v for g in d.gen)]+[s.ty(t) for t in e.targs])+'>' if e.targs else ''
    def genref(s,pt,qt,gen):
        """a generic function hands `T` to a closure as `&T`, also when `T` turns out to be Copy here"""
        if not(qt and qt[0]=='fn' and gen): return qt
        return ('fn',[(m,('view',q) if m=='' and p and p[0]=='path' and p[1] in gen and not p[2] and q[0] not in('view','slice') and s.cp(q) and not s.cp(p) else q) for (m,p),(_,q) in zip(pt[1],qt[1])],qt[2],qt[3])
    def retkind(s,r,d):
        # functions answering borrowed owners
        t=r.t
        if r.fal==NOERR: r.c=f'rt::sure({r.c})';r.p=100;r.fal=None
        if t and t[0]=='view': r.k='ref';r.t=t[1] if t[1]!=STR else STR
        return r
    def needimpl(s,tr,t):
        """The program needs the trait `tr` of std for the type `t`, so genrt.py has to write that impl."""
        if not t or t[0]!='path': return
        n=t[1].split('.')[-1]
        if t[1] not in s.w.user and any(i.forty[0]=='path' and i.forty[1].split('.')[-1]==n for i in s.w.stdimpl.get(tr,[])): s.w.used.add(f'impl {tr} {n}')
        for a in t[2]: s.needimpl(tr,a)
    def typecall(s,p,e,x):
        """`cli.Value.kind<T>()`, `cli.Value.read(..)` where a `T` is expected, and `T.read(..)` of a type parameter."""
        w=s.w;n=p[-1];k='.'.join(p[:-1]);std=k in w.stdtrait and k=='std.Json';m=None;t=None
        if not std and k in w.stdt and '.'.join(p) not in w.fn and 'std.Json' in w.stdtrait and any(q.name==n for q in w.stdtrait['std.Json'].fns) and any(i.forty[0]=='path' and i.forty[1].split('.')[-1]==p[-2] for i in w.stdimpl.get('std.Json',[])): t=P(k);k='std.Json';std=True
        if std: m=next((f for f in w.stdtrait[k].fns if f.name==n),None)
        else: k=k if external_package(p) else p[-2];m=w.tstat.get((k,n))
        if std and m is not None and any(q.ty==P('Self') for q in m.params):
            b=s.ex(e.args[0].e);sv=w.selfty;w.selfty=b.t[1] if b.t and b.t[0]=='view' else b.t;s.needimpl(k,w.selfty)
            cs,rt,fal,_=s.callsig(m,e.args,e,x);w.selfty=sv
            if b.k not in('ref','mref') and not cs[0].startswith('&'): cs[0]='&'+cs[0]
            return R(s.hoisted(f'rt::{k[4:]}::{rn(n)}({", ".join(cs)})'),rt,fal=fal)
        if m is None:
            c={id(v):(a,v) for (a,b),v in w.tstat.items() if b==n and a not in w.renamed}
            if len(p)!=2 or not p[0][:1].isupper() or p[0] in w.struct or p[0] in w.enum or p[0] in w.traits or p[0] in w.alias or len(c)!=1: return None
            (k,m),=c.values();t=P(p[0])
        if m.params and m.params[0].name=='self' or any(q.ty==P('Self') for q in m.params): return None
        if t is None: t=w.norm(e.targs[0]) if e.targs else w.norm(x)
        if t is None or has_none(t): s.warn(f'type of a trait call: {".".join(p)}',e.line);return R('todo_type!()',x)
        me={'Self':t};d=N(m.k,**{a:v for a,v in m.__dict__.items() if a!='k'});d.params=[N(q.k,**{a:v for a,v in q.__dict__.items() if a!='k'}) for q in m.params]
        for q in d.params: q.ty=sub(q.ty,me)
        d.ret=sub(m.ret,me);d.user=True;cs,rt,fal,_=s.callsig(d,e.args,e,x)
        ext=external_package(p);q=w.ext_crate(ext)+'::'+k.split('.')[-1] if ext else 'rt::'+k[4:] if std else k
        if std: s.needimpl(k,t)
        c=s.ty(t);c=f'{c}::' if t[0]=='path' and len(p)==2 and p[0]==t[1] else f'<{c} as {q}>::'
        return s.retkind(R(s.hoisted(f'{c}{rn(n)}({", ".join(cs)})'),rt,fal=fal),d)
    def gen_call(s,n,e,x):
        # Evaluate arguments before checking out the tape: a bound can itself contain draws.
        pre='rt::testing::Gen::'
        if n=='any':
            t=s.w.norm(e.targs[0] if e.targs else x)
            return R(f'{pre}any::<{s.ty(t)}>()',t)
        if n=='show':
            label=s.arg(e.args[0].e,'',STR);value=s.ex(e.args[1].e)
            return R(f'{pre}show({label}, &{s.par(value,90)})',UNIT)
        sig={'below':(U64,U64),'range':(U64,U64,U64),'range_i64':(P('i64'),)*3,
             'bool':(BOOL,),'bytes':(P('Vec',U8),U64),'reject':(UNIT,),'is_rejected':(BOOL,),'cursor':(U64,)}
        if n not in sig:
            s.warn(f'unsupported Gen.{n}',e.line);return R('todo_gen!()',x)
        ret,*params=sig[n]
        args=', '.join(s.arg(a.e,'',t) for a,t in zip(e.args,params,strict=True))
        return R(f'{pre}{n}({args})',ret)
    def pathcall(s,p,e,x):
        if p[:-1]==['std','Gen'] or p[:-1]==['Gen'] and 'Gen' not in s.w.user:
            return s.gen_call(p[-1],e,x)
        if CONF.std and p[0]!='std' and len(p)>1:  # _qualify
            for q in (s.ns or 'std','std.sys','std.os','std'):
                if '.'.join([q]+p) in s.w.fn: p=q.split('.')+p;break
        if own_path(p) and any(q in s.w.const for q in p[1:-1]) and e.f.k=='dot':
            k=next(i for i,q in enumerate(p) if i and q in s.w.const);b=N('name',v=p[k],line=e.line)
            for q in p[k+1:-1]: b=N('dot',e=b,name=q,line=e.line)
            return s.method(s.ex(b),p[-1],e,x)
        if len(p)>=2:
            r=s.typecall(p,e,x)
            if r is not None: return r
        p0=p
        c='.'.join(p[:-1]);k=c if c in s.w.const or c in STDCONST else s.ns+'.'+c if s.ns and s.ns+'.'+c in STDCONST else 'std.os.'+p[-2] if re.match(r'E[A-Z0-9]+$',p[-2]) and (p[:-2]==['std','os'] or len(p)==2 and s.ns.startswith('std.')) else None
        if k and len(p)>1 and p[-2].upper()==p[-2]: return s.method(s.pathval(k.split('.'),None,e),p[-1],e,x)
        if p[:2]==['std','buf']: p=['std','Vec']+p[2:]
        if len(p)==2 and p[0] in('Map','Set') and p[0] not in s.w.user or p==['Vec','from_fn']: p=['std']+p
        n=p[-1];en=s.w.tkey(p[:-1]) if len(p)>=2 else ''
        if en in s.w.enum:
            v=next((v for v in s.w.enum[en].variants if v.name==n),None)
            if v: return s.mkvar(en,v,e.args,None,x,e.line)
        ext=external_package(p)
        if ext and len(p)>=len(ext.split('.'))+3:
            # a method of a variant: `git.ObjectFormat.Sha1.checksum()`
            en2=s.w.tkey(p[:-2])
            if en2 in s.w.enum and any(v.name==p[-2] for v in s.w.enum[en2].variants) and (en2,n) in s.w.meth: return s.method(s.pathval(p[:-1],None,e),n,e,x)
        if ext:
            full=en+'.'+n if en in s.w.struct or en in s.w.enum else ext+'.'+n
            if not CONF.std and os.environ.get('B2R_STRICT_SOURCE')=='1' and '.'.join(p[:-1]) in s.w.svcs:
                full='.'.join(p)
            d=s.w.fn.get(full)
            if d: cs,rt,fal,m=s.callsig(d,e.args,e,x,targs=e.targs);return s.retkind(R(s.hoisted(f'{s.w.rpath(full)}{s.turbo(d,e)}({", ".join(cs)})'),rt,fal=fal),d)
        if p[:-1]==['std','tasks','Tasks'] and n in('width','carrier_limit','yield_now') and not e.args: return R(f'rt::tasks::{n}()',UNIT if n=='yield_now' else U64)
        sv=s.w.svc_of(p[:-1],s.ns) if len(p)>=2 else None
        if sv:
            d=next((f for f in sv.fns if f.name.split('.')[-1]==n),None)
            if d:
                cs,rt,fal,m=s.callsig(d,e.args,e,x)
                c=f'{s.w.rawpath(sv) if getattr(sv,"foreign",False) and (not sv.user or sv.name.split(".")[-1] in CONF.raw) else s.svcpath(sv)}::{rn(n)}({", ".join(cs)})'
                if getattr(sv,'foreign',False) and not sv.user: s.w.used.add('raw '+sv.name+'.'+n)
                elif not sv.user: s.w.used.add(sv.name+'.'+n)
                return s.retkind(R(s.hoisted(c),rt,fal=fal),d)
            d=getattr(sv,'helpers',{}).get(n)
            if d:
                cs,rt,fal,m=s.callsig(d,e.args,e,x,targs=e.targs)
                return s.retkind(R(s.hoisted(f'{s.svcpath(sv)}::{rn(n)}{s.turbo(d,e)}({", ".join(cs)})'),rt,fal=fal),d)
            full=(sv.name if sv.name.startswith('std.') else sv.ns+'.'+sv.name)+'.'+n;d=s.w.fn.get(full)
            if d:
                cs,rt,fal,m=s.callsig(d,e.args,e,x,targs=e.targs)
                return s.retkind(R(s.hoisted(f'{s.w.rpath(full)}{s.turbo(d,e)}({", ".join(cs)})'),rt,fal=fal),d)
            if sv.name+'.'+n not in s.w.fn: s.warn(f'service fn: {".".join(p)}',e.line)
        if own_path(p) and n in s.w.fn: return s.x_call(N('call',f=N('name',v=n,line=e.line),targs=e.targs,args=e.args,line=e.line),x)
        if CONF.std and p[0]=='std' and '.'.join(p) in STDFN: return STDFN['.'.join(p)](s,e,x)
        if len(p)==2 and p[0]!='std' or own_path(p) or (len(p)>=2 and p[0]!='std' and p[-2] in s.w.user):
            k=(p[-2],n)
            if k in s.w.meth and (s.w.meth[k].user or p[-2] not in ('Vec','Bytes','Option','Result','Map')):
                d=s.w.meth[k];cs,rt,fal,m=s.callsig(d,e.args,e,x,targs=e.targs)
                if CONF.std and not d.user: s.w.used.add(d.full)
                return s.retkind(R(s.hoisted(f'{p[-2]}::{rn(n)}{s.turbo(d,e)}({", ".join(cs)})'),rt,fal=fal),d)
        full='.'.join(p)
        if p[:2]==['std','simd'] and len(p)==4: return SIMDCALL(s,p[2],n,e,x)
        # `RowSink.on_row(mut s, row)`: the trait says which `on_row`, when another crate holds it, two traits have one, or a type has one of its own
        d=s.w.tstat.get(('.'.join(p[:-1]),n)) if e.args and (external_package(p) is not None and len(p)==len(external_package(p).split('.'))+2 or len(p)==2 and p[0] in s.w.traits and (sum(m==n for _,m in s.w.tstat)>1 or any(m==n and s.w.meth[q,m].user for q,m in s.w.meth))) else None
        if d and d.params and d.params[0].ty==P('Self'):
            b=s.ex(e.args[0].e);sv=s.w.selfty;s.w.selfty=b.t
            if d.params[0].mode=='mut': s.mark(b)
            cs,rt,fal,m=s.callsig(d,[N('arg',mode=e.args[0].mode,name=None,e=b)]+e.args[1:],e,x);s.w.selfty=sv
            if d.params[0].mode!='mut' and b.k not in('ref','mref') and not cs[0].startswith('&'): cs[0]='&'+cs[0]
            return R(s.hoisted(f'{s.w.rpath(".".join(p[:-1])) if external_package(p) else p[0]}::{rn(n)}({", ".join(cs)})'),rt,fal=fal)
        if len(p)==2 and p[0] in s.w.traits and e.args:
            b=s.ex(e.args[0].e);m=s.w.tstat.get((p[0],n));t=b.t[1] if b.t and b.t[0]=='view' else b.t
            if m is not None and t and t[0]=='path' and t[1] not in s.w.user and t[1] in('Vec','Bytes'):
                d=N(m.k,**{a:v for a,v in m.__dict__.items() if a!='k'});d.params=[N(q.k,**{a:v for a,v in q.__dict__.items() if a!='k'}) for q in m.params]
                for q in d.params: q.ty=sub(q.ty,{'Self':t})
                d.ret=sub(m.ret,{'Self':t});d.user=True;cs,rt,fal,_=s.callsig(d,e.args,e,x)
                return s.retkind(R(s.hoisted(f'{p[0]}::{rn(n)}({", ".join(cs)})'),rt,fal=fal),d)
            return s.method(b,n,N('call',f=e.f,targs=e.targs,args=e.args[1:],line=e.line),x)
        if p[0]=='std' and len(p)==4 and p[1] in PRIM and p[2].isupper():
            return s.method(s.pathval(p[:3],None,e),n,e,x)
        if full=='std.arena.Ordinal.of':
            return R((x[1] if x and x[0]=='path' else 'DenseId')+'::of('+s.rv(s.ex(e.args[0].e,U64)).c+')',x)
        if n=='check' and '.'.join(p[:-1]) in s.w.refined and len(e.args)==1 and full not in STDFN and isinstance(s.w.refrule['.'.join(p[:-1])].where,N):
            it=s.w.refrule['.'.join(p[:-1])];t=s.w.norm(it.ty);c=s.rv(s.ex(e.args[0].e,t)).c;s.push();s.bind('self',t,'place','v');r=s.ex(it.where,BOOL).c;s.pop()
            return R(f'Some({c}).filter(|&v| {r})',P('Option',t))
        if full in STDFN: return STDFN[full](s,e,x)
        if n in s.w.alias and full in s.w.refined and len(e.args)==1:
            t=s.w.norm(s.w.alias[n]);return R(s.rv(s.ex(e.args[0].e,t)).c if False else f'{s.w.rpath(full)}({s.rv(s.ex(e.args[0].e,t)).c})',t)
        ty=p[-2] if len(p)>=2 else ''
        if ty in('Vec','Bytes','str','text') or (ty in s.w.struct or ty in s.w.enum):
            h=METHOD.get((ty,'new:'+n))
            if h: return h(s,e,x)
            # `std.buf.slice_u8_mut(mut b, i, j)`: only a rule for the method
            if p[:2]==['std','Vec'] and p0[:2]==['std','buf'] and METHOD.get((ty,n)) and (ty,n) not in s.w.meth and e.args:
                b=s.ex(e.args[0].e);return s.method(b,n,N('call',f=e.f,targs=e.targs,args=e.args[1:],line=e.line),x)
            # static spelling of an instance method
            k=(ty,n)
            d=s.w.meth.get(k)
            if d and d.params and e.args and s.w.norm(d.params[0].ty) and s.w.norm(d.params[0].ty)[0]=='path' and s.w.norm(d.params[0].ty)[1]==ty and (METHOD.get(k) or ty in('Vec','Bytes')):
                b=s.ex(e.args[0].e);e2=N('call',f=e.f,targs=e.targs,args=e.args[1:],line=e.line);return s.method(b,n,e2,x)
        if ty in PRIM and e.args and len(p)==3 and not (getattr(s.w.fn.get(full),'params',None) and (s.w.norm(s.w.fn[full].params[0].ty) or ['path'])[0]=='path' and (s.w.norm(s.w.fn[full].params[0].ty) or P('u64'))[1] not in PRIM):
            b=s.ex(e.args[0].e,(P('u32') if ty=='f32' else U64) if n=='from_bits' else P(ty))
            if b.lit and n!='from_bits' and b.t==P('f64') and ty=='f32': b.t=P('f32')  # `std.f32.copysign(1.0, x)`: the name says what the number is
            e2=N('call',f=e.f,targs=[],args=e.args[1:],line=e.line)
            if n=='from_bits': return R(f'{ty}::from_bits({s.rv(b).c})',P(ty)) if True else None
            return s.method(b,n,e2,x)
        tq='.'.join(p[:-1])
        if CONF.std and tq not in s.w.stdtrait and s.ns+'.'+tq in s.w.stdtrait: tq=s.ns+'.'+tq
        if tq not in s.w.stdtrait and 'std.'+tq in s.w.stdtrait: tq='std.'+tq
        if CONF.std and tq in s.w.stdtrait and p[-2] not in _TRAITS:   # a function without `Self` among its parameters: the type that is wanted says which
            d=next((f for f in s.w.stdtrait[tq].fns if f.name==n),None)
            if d and not any(q.ty==P('Self') for q in d.params):
                t=s.w.norm(e.targs[0]) if e.targs else s.w.norm(x)
                if t is None: s.warn(f'type of a trait call: {tq}.{n}',e.line)
                sv=s.w.selfty;s.w.selfty=t;cs,rt,fal,m=s.callsig(d,e.args,e,x);s.w.selfty=sv;s.w.used.add('trait '+tq)
                return R(s.hoisted(f'<{s.ty(t)} as {s.w.rpath(tq)}>::{rn(n)}({", ".join(cs)})'),t if d.ret==P('Self') else rt,fal=fal)
        if (CONF.std or p[0]=='std') and tq in s.w.stdtrait and e.args:
            d=next((f for f in s.w.stdtrait[tq].fns if f.name==n),None)
            if d:
                b=s.ex(e.args[0].e);sv=s.w.selfty;s.w.selfty=b.t
                if d.params[0].mode=='mut': s.mark(b)
                cs,rt,fal,m=s.callsig(d,e.args,e,x);s.w.selfty=sv;s.w.used.add('trait '+tq)
                if d.params[0].mode!='mut' and b.k not in('ref','mref') and not cs[0].startswith('&'): cs[0]='&'+cs[0]
                return R(s.hoisted(f'{s.w.rpath(tq)}::{rn(n)}({", ".join(cs)})'),rt,fal=fal)
        # `Op.Nop.tag()`: a method of a variant without fields
        if len(p)>=3 and p[-3] in s.w.enum and any(v.name==p[-2] for v in s.w.enum[p[-3]].variants): return s.method(s.pathval(p[:-1],None,e),n,e,x)
        if external_package(p) and len(p)>=len(external_package(p).split('.'))+3 and any(v.name==p[-2] for v in getattr(s.w.enum.get(s.w.tkey(p[:-2])),'variants',[])): return s.method(s.pathval(p[:-1],None,e),n,e,x)
        # `Op.from_tag(t)`: a function of a trait of the program without `Self` among its parameters
        if len(p)>=2 and n in s.w.trait_m and (ty in s.w.enum or ty in s.w.struct) and (ty,n) not in s.w.meth:
            d=s.w.trait_m[n];sv=s.w.selfty;s.w.selfty=P(ty);cs,rt,fal,m=s.callsig(d,e.args,e,x);s.w.selfty=sv
            return R(s.hoisted(f'{ty}::{rn(n)}({", ".join(cs)})'),rt,fal=fal)
        if len(p)==2 and n in s.w.trait_m and e.args and re.match(r'[A-Z][A-Z0-9]?$',p[0]) and p[0] not in s.w.enum and p[0] not in s.w.struct:
            m=s.w.trait_m[n]
            if m.params and m.params[0].ty==P('Self'):
                b=s.ex(e.args[0].e)
                if m.params[0].mode=='move': b=s.taken(b)
                return s.method(b,n,N('call',f=e.f,targs=[],args=e.args[1:],line=e.line),x)
        d=s.w.fn.get(full) or (s.w.meth.get((ty,n)))
        if d is None: s.warn(f'std fn: {full}',e.line);return R(s.w.rpath(full)+'('+', '.join(s.ex(a.e).c for a in e.args)+')',None)
        cs,rt,fal,m=s.callsig(d,e.args,e,x,targs=e.targs)
        STATS['std:'+full]+=1
        c=s.w.rpath(full);tb=s.turbo(d,e)
        if tb and len(p)>=3 and p[-2] in('Map','Set','Atomic','Channel','SlotMap','Key','Mutex'): c=c.rsplit('::',1)[0]+tb+'::'+c.rsplit('::',1)[1];tb=''
        return s.retkind(R(s.hoisted(f'{c}{tb}({", ".join(cs)})'),rt,fal=fal),d)
    def method(s,b,n,e,x):
        t=b.t
        if t and t[0]=='view': t=t[1]
        if n=='clone' or n=='to_owned':
            rt=t
            if t==STR: return R(f'Str::lit({b.c})' if b.lit and b.c.startswith('"') else f'Str::from({b.c})' if b.c.startswith(('"','&')) or b.c in s.w.const and b.c not in s.w.lazy and not s.find(b.c) else (f'rt::owned(&{b.c})' if re.match(r'^\w+$',b.c) else f'Str::from(&*{s.par(b,90)})') if b.lit or re.match(r'^(?:\w+::)*[A-Z][A-Z0-9_]*$',b.c) or b.t[0]=='view' else s.par(b,95)+'.clone()' if b.k=='place' else (f'rt::owned(&{b.c})' if re.match(r'^\w+$',b.c) else f'Str::from(&*{s.par(b,90)})') if b.k=='ref' else s.par(b,95)+'.clone()',STR)
            if t and t[0]=='slice': return R(s.par(b,95)+('.to_vec()'),P('Vec',t[1]))
            if t and s.cp(t): return s.rv(b)
            s.need_clone(t);return R(s.dup(b,t),t)
        if (n.startswith('sort') or n in('fill','swap','reverse','starts_with','ends_with','clone','to_owned','to_vec','is_empty','len','contains','copy_within','trim')) and b.c.startswith('&') and b.c.endswith(']') and not b.c.startswith('&mut') and re.match(r'^&[\w.]+\[',b.c): b=(lambda q:(setattr(q,'root',b.root),q)[1])(R(b.c[1:],b.t,'place',100))
        tn=None
        if t is None: tn=None
        elif t[0]=='path': tn=t[1]
        elif t[0]=='int': tn='u64'
        elif t[0] in('slice','arr'): tn='slice'
        if n=='eq' and len(e.args)==1 and t and t[0]=='path' and (t[1] in s.w.struct or t[1] in s.w.enum) and (tn,n) not in s.w.meth: return s.compare('==',b,s.ex(e.args[0].e,t),e)
        # field holding a function
        ft=s.fieldt(t,n) if tn not in('Vec','Bytes','str','slice') else None
        if ft and ft[0]=='fn':
            cs=[s.arg(a.e,m or a.mode,ty) for a,(m,ty) in zip(e.args,ft[1])]
            return R(f'({s.par(b,95)}.{rn(n)})({", ".join(cs)})',ft[2])
        d=s.w.meth.get((tn,n))
        if d is None and tn and tn.startswith('std.'):
            d=s.w.meth.get((tn.split('.')[-1],n))
            if d is not None and d.user: d=None
        d0=d or next((s.w.meth[(f,n)] for f in ('slice','bytes','text','str') if (f,n) in s.w.meth),None)
        if (d0 and d0.params and d0.params[0].mode=='mut' or n in('push','view_of_mut','slice_mut','slice_u8_mut')) and tn not in PRIM-{'str'}: s.mark(b)
        if d and (d.user or tn and '.' in tn):
            m0=d.params[0].mode
            if not d.user: s.w.used.add(d.full)
            cs,rt,fal,m=s.callsig(d,[N('arg',mode='',name=None,e=b)]+e.args,e,x,targs=e.targs)
            return s.retkind(R(s.hoisted(f'{s.par(b,95)}.{rn(n)}{s.turbo(d,e)}({", ".join(cs[1:])})'),rt,fal=fal),d)
        if n in s.w.trait_m and (tn not in('u64','Vec','Bytes','str','slice','Option') ) and getattr(s.w.meth.get((tn,n)),'file','')!='std/heap/binary_heap.blood':
            d=s.w.trait_m[n];sv=s.w.selfty;s.w.selfty=t
            # Different traits may use the same method name with different arities.
            if len(d.params)!=len(e.args)+1:
                matches=[m for (_,name),m in s.w.tstat.items() if name==n and len(m.params)==len(e.args)+1]
                if len(matches)==1: d=matches[0]
            if d.params[0].mode=='mut': s.mark(b)
            cs,rt,fal,m=s.callsig(d,[N('arg',mode='',name=None,e=b)]+e.args,e,x);s.w.selfty=sv
            return R(s.hoisted(f'{s.par(b,95)}.{rn(n)}({", ".join(cs[1:])})'),rt,fal=fal)
        if tn and SIMD.match(tn): return SIMDCALL(s,None,n,e,x,b)
        if tn in PRIM:
            if (tn,n) in METHOD: return METHOD[(tn,n)](s,b,e,x)
            return PRIMCALL(s,b,tn,n,e,x)
        h=METHOD.get((tn,n)) or (METHOD.get(('Bytes',n)) if tn=='Vec' and t[2] and t[2][0]==U8 else None) or (METHOD.get(('slice',n)) if tn in('Vec','Bytes') else None) or (METHOD.get(('any',n)) if getattr(s.w.meth.get((tn,n)),'file','')!='std/heap/binary_heap.blood' else None)  # a heap has its own `len`
        if h: return h(s,b,e,x)
        fam={'slice':['slice','bytes'],'str':['str','text'],'Bytes':['Bytes','slice','bytes'],'Vec':['Vec','slice','bytes']}.get(tn,[tn])
        d=next((s.w.meth[(f,n)] for f in fam if (f,n) in s.w.meth),None)
        if d:
            STATS[f'method:{tn}.{n}']+=1
            if d.full in STDFN: return STDFN[d.full](s,N('call',f=e.f,targs=e.targs,args=[N('arg',mode='',name=None,e=b)]+list(e.args),line=e.line),x)
            cs,rt,fal,m=s.callsig(d,[N('arg',mode='',name=None,e=b)]+e.args,e,x,targs=e.targs)
            if d.name.split('.')[-2] in OWNTYPES or not d.name.split('.')[-2][:1].isupper(): return s.retkind(R(s.hoisted(f'{s.w.rpath(d.full)}{s.turbo(d,e)}({", ".join(cs)})'),rt,fal=fal),d)
            s.w.used.add(d.full)
            return s.retkind(R(s.hoisted(f'{s.par(b,95)}.{rn(n)}({", ".join(cs[1:])})'),rt,fal=fal),d)
        if n=='next' and not e.args and t and t[0]=='path' and s.itered(t): s.mark(b);return R(f'{s.par(b,95)}.next()',P('Option',s.itered(t)))
        if n=='hash' and not e.args and t and t[0]=='path' and t[1] in s.w.user: return R(f'rt::Hash::hash({b.c if b.k in("ref","mref") else "&"+s.par(b,95)})',U64)
        if n=='hash' and not e.args and t: return R(f'rt::Hash::hash({b.c if b.k in("ref","mref") else "&"+b.c})',U64)
        if t is None and not e.args and re.match(r'to_[ui](8|16|32|64)$',n): return R(f'{n[3:]}::try_from({b.c}).unwrap()',P(n[3:]))
        s.warn(f'method: {t}.{n}',e.line)
        return R(f'{s.par(b,95)}.{rn(n)}({", ".join(s.ex(a.e).c for a in e.args)})',None)
    clones=set()
    def need_clone(s,t):
        if t is None: return
        if t[0]=='path':
            d=s.w.struct.get(t[1]) or s.w.enum.get(t[1])
            if (t[1] in s.w.user or CONF.std and d) and t[1] not in Emit.clones:
                Emit.clones.add(t[1])
                for q in ([f.ty for f in d.fields] if d.k=='struct' else [y for v in d.variants for _,y in v.fields]): s.need_clone(s.w.norm(q))
            for a in t[2]: s.need_clone(a)
        elif t[0]=='tup':
            for a in t[1]: s.need_clone(a)
        elif t[0]=='arr': s.need_clone(t[1])
    # operators
    def x_un(s,e,x):
        if e.op=='!':
            if e.e.k=='paren' and e.e.e.k=='is' or e.e.k=='is':
                i=e.e.e if e.e.k=='paren' else e.e
                r=s.ex(i);
                if r.c.startswith('matches!'): return R('!'+r.c,BOOL,'val',90)
            r=s.rv(s.ex(e.e,x));return R('!'+s.par(r,90),r.t or BOOL,'val',90)
        r=s.rv(s.ex(e.e,x))
        if e.op=='-':
            if s.wrap() and not r.lit and r.t and r.t[1] in INTS: return R(s.par(r,95)+'.wrapping_neg()',r.t)
            q=R('-'+s.par(r,90),r.t,'val',90);q.lit=r.lit;return q
        return R('!'+s.par(r,90),r.t,'val',90)
    def laneshift(s,op,a,b,e):
        """Shifts of the lanes of a vector. The machines differ for an amount of the width or more and for amounts that differ from
        lane to lane, so `heme_simd` only gets one amount below the width."""
        T=a.t[1];w=int(re.match(r'[A-Z](\d+)',T)[1]);vec=bool(b.t) and b.t[0]=='path' and bool(SIMD.match(b.t[1]));k=s.lanes_of(e.b,s.curfn,vec)
        if k is not None:
            if k>=w:
                if not s.wrap(): s.warn(f'a shift of {T} by {k} always stops',e.line);return R('todo_simd!()',a.t)
                return R(f'{s.par(a,60)} {op} {T}::splat({k%w})',a.t,'val',60)
            if vec: return R(f'{s.par(a,60)} {op} {s.par(b,61)}',a.t,'val',60)
            if op=='>>' and T[:2]=='U8': return R(f'{s.par(a,95)}.shr::<{k}>()',a.t)
            return R(f'{s.par(a,60)} {op} {T}::splat({b.c})',a.t,'val',60)
        if vec: s.warn(f'a shift of {T} by amounts that may differ from lane to lane',e.line);return R('todo_simd!()',a.t)
        if s.wrap(): return R(f'{s.par(a,60)} {op} {T}::splat({s.par(b,56)} & {w-1})',a.t,'val',60)
        return R(f'{s.par(a,60)} {op} {T}::splat({{\nlet by__ = {b.c};\nassert!(by__ < {w}, "attempt to shift {"left" if op=="<<" else "right"} with overflow");\nby__\n}})',a.t,'val',60)
    def lanes_of(s,n,f,vec,deep=0):
        """The one amount in all lanes of `n` when the source shows it: a number, `splat` of one, a name that is only ever bound to
        that, or a parameter that every caller of the function gives that."""
        if deep>4 or n is None: return None
        if n.k=='int': return int(str(n.v).replace('_',''),0) if not vec else None
        if n.k=='call':
            q=n.f;return s.lanes_of(n.args[0].e,f,False,deep+1) if vec and q.k=='dot' and q.name=='splat' and len(n.args)==1 else None
        if n.k!='name': return None
        if f is None or f.body is None: return None
        v=n.v;ls=[m for m in walk([f.body]) if m.k=='let' and v in pnames(m.pat)];ps=[i for i,p in enumerate(f.params) if p.name==v]
        others=sum(1 for m in walk([f.body]) if m.k in('pbind','pvar') and (m.name==v or m.name==[v]))
        if v in mutnames([f.body]) or any(m.k=='assign' and rootname(m.l)==v for m in walk([f.body])) or any(m.k=='closure' and any(p[1]==v for p in m.params) for m in walk([f.body])): return None
        if ls and not ps and others==len(ls):
            def of(m):   # also `let (a, b) = (splat(1), splat(4))`
                if m.pat.k in('pbind','pvar'): return m.e
                if m.pat.k!='ptup' or m.e is None or m.e.k!='tuple' or len(m.pat.ps)!=len(m.e.es): return None
                return next((q for z,q in zip(m.pat.ps,m.e.es) if z.k=='pbind' and z.name==v),None)
            ks={s.lanes_of(of(m),f,vec,deep+1) for m in ls};return ks.pop() if len(ks)==1 else None
        if ps and not ls and not others and not f.params[ps[0]].mode and getattr(f,'vis','')!='pub':   # another package may call a public one
            short=f.name.split('.')[-1];ks=set();seen=0
            for its in ([i for _,i in s.w.std] if CONF.std else [z[0] for z in s.w.pkg.values()]):
                for g in its:
                    for m in walk([getattr(g,'body',None)]):
                        if m.k=='name' and m.v==short or m.k=='dot' and m.name==short: seen+=1
                        if m.k!='call' or not(m.f.k=='name' and m.f.v==short or m.f.k=='dot' and m.f.name==short): continue
                        seen-=1
                        if any(q.name for q in m.args) or len(m.args)!=len(f.params) or g.k!='fn': return None
                        ks.add(s.lanes_of(m.args[ps[0]].e,g,vec,deep+1))
            # a use that is not a call hands the function on, and then nobody knows the callers
            return ks.pop() if seen==0 and len(ks)==1 else None
        if not ls and not ps and not others:
            c=s.w.const.get(v) or s.w.const.get((f.ns+'.' if getattr(f,'ns','') else '')+v)
            return s.lanes_of(getattr(c,'e',None) or getattr(c,'val',None),f,vec,deep+1) if c is not None and re.match(r'[A-Z]',v) else None
        return None
    def guard_checked_condition(s,e):
        checked=getattr(s.w,'checked',None)
        if checked is None or not checked.condition_rows:return
        kind=('and' if e.op=='&&' else 'or' if e.op=='||' else None) if e.k=='bin' else 'is' if e.k=='is' else None
        if kind is None:return
        from checked_facts import item_name
        item=getattr(s,'current_item',None)
        caller=item_name(s.curfn if item is None or item.k in ('fn','test') else item) or item_name(item)
        checked.guard_condition(s.file,e,caller,kind)

    def x_bin(s,e,x):
        op=e.op
        if op in('&&','||'):
            s.guard_checked_condition(e)
            if op=='&&' :
                c=s.conj(e)
                if any(q[1] for q in c): return s.conjval(c)
                return R(' && '.join(s.wrapor(q[0]) for q in c),BOOL,'val',35)
            a=s.ex(e.a,BOOL);b=s.ex(e.b,BOOL);a=s.rv(a);b=s.rv(b)
            return R(s.par(a,30)+' || '+s.par(b,30),BOOL,'val',30)
        cmp=op in('==','!=','<','<=','>','>=')
        lits=('int','char','float','bstr','str','var','un','list','tuple')
        first=e.b if (e.a.k in lits and e.b.k not in lits) else e.a
        hint=None if cmp else x
        if op in('<<','>>'):
            a=s.rv(s.ex(e.a,x));b=s.rv(s.ex(e.b,None))
            if a.t and a.t[0]=='path' and SIMD.match(a.t[1]): return s.laneshift(op,a,b,e)
            if a.lit and a.t and (a.t[0]=='int' or a.t[0]=='path' and a.t[1] in INTS) and not re.search(r"[ui]\d+$|'$",a.c):
                k=a.t[1] if a.t[0]=='path' else x[1] if x and x[0]=='path' and x[1] in INTS else 'u64';a=R(a.c+k,P(k),'val',a.p)
            if s.wrap() and not b.lit and not safeshift(e.b):
                if a.lit and a.t and a.t[0]=='path' and not re.search(r"[ui]\d+$|'$",a.c): a=R(a.c+a.t[1],a.t,'val',a.p)
                if a.t is None or a.t[0]=='int': a=R(s.par(a,95)+'u64' if a.lit else a.c,U64)
                if not b.t: b=R(b.c,U64)
                if a.t and re.fullmatch(r'!?(?:0x[0-9a-fA-F_]+|\d[\d_]*)',a.c): a=R(a.c+a.t[1],a.t,'val',a.p)
                w="wrapping_shl" if op=="<<" else "wrapping_shr"
                if re.match(r'\(?(if|match) ',a.c) and a.t and a.t[0]=='path': return R(f'{s.ty(a.t)}::{w}({a.c}, {s.cast(b,"u32").c})',a.t)   # numbers without a suffix
                return R(f'{s.par(a,95)}.{w}({s.cast(b,"u32").c})',a.t)
            return R(f'{s.par(a,61 if False else 60) if a.p!=80 or op!="<<" else "("+a.c+")"} {op} {s.par(b,61)}',a.t,'val',60)
        if first is e.a: a=s.ex(e.a,hint);b=s.ex(e.b,a.t if a.t and a.t[0]!='int' else hint)
        else: b=s.ex(e.b,hint);a=s.ex(e.a,b.t if b.t and b.t[0]!='int' else hint)
        vt=next((q.t for q in (a,b) if q.t and q.t[0]=='path' and SIMD.match(q.t[1])),None)
        if vt and vt[1][0]!='M':
            def lanes(q):
                if q.t==vt: return q
                q=s.rv(q);return R(f'{vt[1]}::splat({q.c})',vt)
            a,b=lanes(a),lanes(b)
        if cmp and a.t and a.t[0]=='path' and SIMD.match(a.t[1]):
            m={'U8':'M8','I8':'M8','I16':'M16','U16':'M16','U32':'M32','I32':'M32'}[a.t[1].split('x')[0]]+'x'+a.t[1].split('x')[1]
            if op=='!=': return R(f'!{s.par(a,95)}.eq({b.c})',P(m),'val',90)
            return R(f'{s.par(a,95)}.{ {"==":"eq","<=":"le","<":"lt",">=":"ge",">":"gt"}[op]}({b.c})',P(m))
        if cmp: return s.compare(op,a,b,e)
        if vt and op in('+','-','*','/','%') and vt[1][0]!='M' and not s.wrap():
            s.warn(f'{op} of {vt[1]} stops at an overflow of a lane',e.line);return R('todo_simd!()',vt)
        a=s.rv(a);b=s.rv(b)
        t=a.t if a.t and a.t[0]!='int' else b.t
        us=None
        if t==U64 and op in('+','-') and (a.us or a.lit) and (b.us or b.lit): us=f'{a.us or a.c} {op} {b.us or b.c}'
        if s.wrap() and op in('+','-','*') and t and t[0]=='path' and t[1] in INTS and not (a.lit and b.lit):
            mt={'+':'wrapping_add','-':'wrapping_sub','*':'wrapping_mul'}[op]
            ac=s.par(R(a.c+t[1],t,'val',a.p),95) if a.lit and not re.search(r"[ui]\d+$|'$",a.c) else s.par(a,95)
            if e.a.k in('if','match','blk') or e.a.k=='paren' and e.a.e.k in('if','match','blk'): return R(f'{t[1]}::{mt}({a.c}, {b.c})',t)
            r=R(f'{ac}.{mt}({b.c})',t);return r
        if op=='/' and a.c==b.c=='0.0':
            if x in(P('f32'),P('f64')): t=x
            return R((t[1] if t and t[1] in('f32','f64') else 'f64')+'::NAN',t)
        p=PREC[op]
        return R(f'{s.par(a,p)} {op} {s.par(b,p+1)}',t,'val',p,us=us)
    def compare(s,op,a,b,e):
        a0,b0=a,b
        if op in('==','!=') and a.c==b.c and re.match(r'\w+$',a.c) and a.t==b.t==P('f64'): return R(('!' if op=='==' else '')+a.c+'.is_nan()',BOOL,'val',90 if op=='==' else 95)  # `x == x` asks for NaN
        if op in('==','!=') and b.c=='Vec::new()' and a.c!=b.c: return R(('!' if op=='!=' else '')+s.par(a,95)+'.is_empty()',BOOL,'val',90 if op=='!=' else 95)
        def deep(r): return r.t[1] if r.t and r.t[0]=='view' else r.t
        ta,tb=deep(a),deep(b)
        if ta==STR or tb==STR:
            ac=a.c;bc=b.c
            if op in('==','!='):
                if s.fc and getattr(s.fc,'const',False): return R(('!' if op=='!=' else '')+f'rt::const_str_eq({s.borrow(a,STR)}, {s.borrow(b,STR)})',BOOL,'val',90)
                if a.lit and not b.lit: a,b=b,a
                isref=lambda r:r.k in('ref','mref') and not r.lit or bool(r.t and r.t[0]=='view')
                if isref(b) and not isref(a): b=R('*'+s.par(b,90),STR,'val',90)
                elif isref(a) and not isref(b) and not b.lit: a=R('*'+s.par(a,90),STR,'val',90)
                return R(f'{s.par(a,41)} {op} {s.par(b,41)}',BOOL,'val',40)
            d=lambda r: r.c if r.lit else f'AsRef::<str>::as_ref({r.c})' if r.k=='ref' and re.match(r'^\w+$',r.c) else '&*'+s.par(r,90)
            return R(f'{d(a)} {op} {d(b)}',BOOL,'val',40)
        if op in('==','!=') and b.lit and a.c.endswith('.bitmask()') and not s.tests and re.fullmatch(r'[0-9a-fA-Fx_]+(?:u\d+)?',b.c):
            n=int(re.sub(r'u\d+$|_','',b.c),0);w=set(re.findall(r'\b(?:rt::)?[UIM]\d+x(\d+)\b',a.c));base=a.c[:-10]
            if n==0: return R(('!' if op=='==' else '')+base+'.any()',BOOL,'val',90 if op=='==' else 95)
            if n==0xffffffff and a.t==P('u32') or n==0xffff and w=={'16'}: return R(('!' if op=='!=' else '')+base+'.all()',BOOL,'val',90 if op=='!=' else 95)
        byt=lambda t: bool(t) and (t==('slice',U8) or t[0]=='path' and (t[1]=='Bytes' or t[1]=='Vec' and t[2] and t[2][0]==U8))
        if op in('==','!=') and byt(ta) and byt(tb) and not s.tests and not(s.fc and getattr(s.fc,'const',False)):
            return R(('!' if op=='!=' else '')+f"rt::eq_bytes({s.borrow(a0,('slice',U8))}, {s.borrow(b0,('slice',U8))})",BOOL,'val',90 if op=='!=' else 95)
        a,b=s.rv(a),s.rv(b)
        for p,q in((a,b),(b,a)):
            if q.lit and q.c in('0','0u64') and p.us and p.us.endswith('.len()') and not re.search(r'\.len\(\).*\.len\(\)$| [-+*/] ',p.us) and op in('==','!='): return R(('!' if op=='!=' else '')+p.us[:-6]+'.is_empty()',BOOL,'val',90 if op=='!=' else 95)
        if op=='>' and b.lit and b.c=='0' and a.us and a.us.endswith('.len()') and not re.search(r'\.len\(\).*\.len\(\)$| [-+*/] ',a.us): return R('!'+a.us[:-6]+'.is_empty()',BOOL,'val',90)
        if (a.us and b.us) and not(a.lit and b.lit) and (a.us.endswith(')') or a.lit) and (b.us.endswith(')') or b.lit) : a,b=R(a.us,None,'val',95),R(b.us,None,'val',95);ta=tb=None
        if ta and tb and ta[0]==tb[0]=='path' and ta[1] in INTS and tb[1] in INTS and ta!=tb:
            if WID[ta[1]]<WID[tb[1]]: a=s.cast(a,tb[1])
            else: b=s.cast(b,ta[1])
        if ta and not s.cp(ta) and a.k=='ref' and b.k!='ref': a=R('*'+s.par(a,90),ta,'val',90)
        if tb and not s.cp(tb) and b.k=='ref' and a0.k!='ref' and tb[0] not in('slice','arr'): b=R('*'+s.par(b,90),tb,'val',90)
        if op in('==','!=') and ta and tb and ({ta[0],tb[0]}=={'slice','arr'} or ta[0]==tb[0]=='arr' and a.t!=b.t) and a.t and b.t:
            full=lambda r:r if r.c.endswith(']') or r.c.startswith('b\"') else R(r.c[1:],r.t,'val',r.p) if r.c.startswith('*b\"') else R((r.c if r.c.startswith('&') else '&'+s.par(r,90))+'[..]',r.t,'val',90)
            a,b=full(a),full(b)
        if op in('==','!=') and a.c.startswith('b"') and b.c.startswith('b"'): a,b=R(a.c+'[..]',a.t,'val',95),R(b.c+'[..]',b.t,'val',95)
        ac=s.par(a,41)
        if op in('<','<=','<<') and re.search(r' as \w+$',ac): ac='('+ac+')'
        bc=s.par(b,41)
        if ' {' in bc and not bc.startswith('('): bc='('+bc+')'
        return R(f'{ac} {op} {bc}',BOOL,'val',40)
    def wrapor(s,r): return '('+r.c+')' if r.p<35 else r.c
    def conj(s,e):
        """flatten && into [(R, binds, scrut, pat)]"""
        if e.k=='bin' and e.op=='&&':
            s.guard_checked_condition(e);return s.conj(e.a)+s.conj(e.b)
        if e.k=='paren' and e.e.k=='is' and patbinds(e.e.pat,s.w): return s.conj(e.e)
        if e.k=='is':
            s.guard_checked_condition(e)
            sc,pat,b=s.isparts(e)
            if b: return [(R(f'let {pat} = {sc}',BOOL,'val',36),True,sc,pat)]
            return [(R(f'matches!({sc}, {pat})',BOOL),False,None,None)]
        r=s.rv(s.ex(e,BOOL));return [(r,False,None,None)]
    def conjval(s,c):
        if c[0][1] and not any(q[1] for q in c[1:]):
            if len(c)==1: return R(f'matches!({c[0][2]}, {c[0][3]})',BOOL)
            return R(f'matches!({c[0][2]}, {c[0][3]} if {" && ".join(s.wrapor(q[0]) for q in c[1:])})',BOOL)
        k=0
        pre=[]
        while not c[k][1]: pre.append(c[k]);k+=1
        if pre and not any(q[1] for q in c[k+1:]):
            r=s.conjval(c[k:]);return R(' && '.join(s.wrapor(q[0]) for q in pre)+' && '+r.c,BOOL,'val',35)
        return R('(if '+' && '.join(s.wrapor(q[0]) for q in c)+' { true } else { false })',BOOL)
    def isparts(s,e):
        r=s.ex(e.e);b=patbinds(e.pat,s.w)
        mv=b and r.k=='place' and r.name and (e.e.k=='mode' or bool(pnames(e.pat)&s.mvs))
        sc,bk=not mv and b and s.inb and s.lent(e.e,r,[e.pat],list(s.inb)) or s.scrut(r,b,move=mv)
        sc,bk=s.apart(r,[e.pat],sc,bk)
        s.nbinds=0
        s.guards=None if b else [];pat=s.pat(e.pat,r.t,bk);g=s.guards;s.guards=None
        if g: pat+=' if '+' && '.join(g)
        return sc,pat,b
    def scrut(s,r,binds=True,move=False):
        t=r.t
        if r.k in('ref','mref') and (t and s.cp(t)) : return s.rv(r).c,'place'
        if t is not None and s.cp(t): return r.c,'place'
        if move and r.k=='mref' and t and t[0]=='path' and t[1]=='Option': return r.c+'.take()','place'
        if r.k=='val' or move: return r.c,'place' if r.k in('val','place') else 'ref'
        if r.k=='place': return ('&'+s.par(r,90) if binds else r.c),'ref'
        return r.c,r.k
    def x_is(s,e,x):
        s.guard_checked_condition(e)
        s.push()
        sc,pat,b=s.isparts(e)
        d=s.env.pop();s.env[-1].update(d)
        return R(f'matches!({sc}, {pat})',BOOL)
    def cond(s,e):
        """condition of if/while: may bind"""
        c=s.conj(e)
        if len(c)==1 and not c[0][1]:
            return c[0][0].c
        return ' && '.join(s.wrapor(q[0]) for q in c)
    # patterns
    def pbound(s,n,t,bk):
        """a name in a pattern; `by`: a value that is copied, or a borrow of its own"""
        if bk=='by': bk='place' if t is not None and s.cp(t) else 'ref';r='' if bk=='place' else 'ref '
        else: r=''
        if bk=='place' and s.indeep and t is not None and not s.cp(t): s.deephit=True
        if bk=='taken':
            # The value has a `Drop`, so it is lent out and its parts are taken.
            if t is None or s.cp(t): s.bind(n,t,'place');s.took.append(f'let {rn(n)} = *{rn(n)};\n');return rn(n)
            i=s.bind(n,t,'place');s.took.append(f'let \u27e6{i}\u27e7{rn(n)} = rt::deep::take({rn(n)});\n');s.need_hollow(t);return rn(n)
        i=s.bind(n,t,bk)
        if i and bk=='ref' and t==STR and not s.flat: s.env[-1][n].deep=True
        return r+(f'\u27e6{i}\u27e7' if bk=='place' else '')+rn(n)
    def plain(s,e):
        """a text as a `&str`, where Rust doesn't borrow it so by itself"""
        r=s.ex(e,STR);v=s.find(e.v) if e.k=='name' else None
        if getattr(v,'deep',False): return f'&**{r.c}'
        c=s.borrow(r,STR);return '&*'+c[1:] if not r.lit and c[:1]=='&' and c[1:2] not in('*','&') and (c[-1:]!=']' or r.k=='place') else c
    curfn=None
    indeep=0;deephit=False;took=[]
    hollow=set()
    def need_hollow(s,t):
        if t and t[0]=='path':
            d=s.w.struct.get(t[1]) or s.w.enum.get(t[1])
            if d and (t[1] in s.w.user or CONF.std) and t[1] not in Emit.hollow:
                Emit.hollow.add(t[1])
                for q in ([f.ty for f in d.fields] if d.k=='struct' else [y for _,y in s.hollow_way(d).fields]): s.need_hollow(s.w.norm(q))
            for a in t[2]: s.need_hollow(a)
        elif t and t[0]=='tup':
            for a in t[1]: s.need_hollow(a)
    def hollow_way(s,d): return next((v for v in d.variants if v.kind=='unit'),d.variants[0])
    def apart(s,r,pats,sc,bk):
        """What `scrut` said, or a loan where a pattern would move something out of a value with a `Drop`."""
        if bk!='place' or r.t is None or not s.w.deep(): return sc,bk
        sv=s.deephit,s.guards,s.lab,len(s.msgs);s.deephit=False;s.guards=None;s.push()
        for p in pats: s.pat(p,r.t,bk)
        s.pop();hit=s.deephit;s.deephit,s.guards,s.lab,k=sv;del s.msgs[k:]
        if not hit: return sc,bk
        if r.k=='place': s.mark(r)
        return '&mut '+s.par(R(sc,r.t,'val',r.p),90),'taken'
    def begun(s,c,pre):
        """the block `c` with the lines `pre` in front"""
        return '{\n'+pre+c[2:] if c.startswith('{\n') else '{\n'+pre+(c[1:-1].strip() if c.startswith('{') and c.endswith('}') else c)+'\n}'
    def heaped(s,e):
        """Whether the place lies in the memory of a list"""
        while e.k in('dot','index','paren'):
            if e.k=='index':
                t=s.ex(e.e).t;t=t[1] if t and t[0]=='view' else t
                if t and t[0]=='path' and t[1] in('Vec','Bytes'): return True
            e=e.e
        return False
    def conflict(s,ns,root,rest):
        """Whether one of the names `ns`, borrowed from `root`, or what is borrowed from them, is read in or after a statement that changes `root`."""
        ns=set(ns)
        while True:
            n0=len(ns)
            for m in walk(rest):
                if m.k=='let' and any(q.k=='name' and q.v in ns for q in walk([m.e])): ns|=pnames(m.pat)
                elif m.k=='for' and rootname(m.e) in ns: ns|=pnames(m.pat)
                elif m.k=='match' and rootname(m.e) in ns:
                    for a in m.arms: ns|=pnames(a.pat)
                elif m.k=='is' and rootname(m.e) in ns: ns|=pnames(m.pat)
            if len(ns)==n0: break
        said=lambda q: any(m.k=='name' and m.v in ns for m in walk(q if isinstance(q,list) else [q]))
        def inside(b):
            if root not in mutnames([b]): return False
            if b.k=='expr': return inside(b.e)
            if b.k=='assign' and root not in mutnames([b.r]): return False  # the new value is there before the old one goes
            if b.k=='blk': return bad(b.b.stmts)
            if b.k=='if': return inside(b.c) or bad(b.b.stmts) or root in mutnames([b.c]) and said([b.b]) or b.els is not None and inside(b.els)
            if b.k=='match' and root not in mutnames([b.e]): return any(inside(a.body) or a.guard is not None and inside(a.guard) for a in b.arms)
            return said(b)
        def bad(st):
            return any(root in mutnames([q]) and (said(st[i+1:]) or inside(q)) for i,q in enumerate(st))
        return bad(rest)
    def lent(s,e,r,pats,rest,arms=False):
        """How to look at the place `e` while `rest` changes other fields of its root: by value, or as a view that Blood's checker has allowed."""
        root=r.root or r.name
        if r.k!='place' or not root or s.cp(r.t) or root not in mutnames(rest): return None
        ways=[];s.guards=[]
        for i,p in enumerate(pats):
            s.push();s.pat(p,r.t,'by');nb={n for n,v in s.env[-1].items() if v[1]=='ref'};s.pop()
            if nb: ways.append((nb,[rest[i]] if arms else rest))
        s.guards=None
        if any(s.conflict(nb,root,q) for nb,q in ways):
            return (s.held(r,e,root,[n for _,q in ways for n in q]),'ref') if s.heaped(e) else None
        return r.c,'by'
    def steady(s,e,root,rest):
        """Whether `rest` leaves the place `e` alone, as far as it can be followed. If not, `let` copies the value."""
        f=rootpath(e)[1];t=s.w.touched(rest,root,s.ns);return f is not None and f not in t and '*' not in t
    def held(s,r,e,root,rest):
        """A view of the place `e` that lives on while `rest` changes `root`. Blood's checker allows that where `rest` leaves the field alone. Found out again here, or the translation stops."""
        f=rootpath(e)[1];t=s.w.touched(rest,root,s.ns)
        if f is None or f in t or '*' in t: s.warn(f'a view of {root}.{f} lives while {", ".join(sorted(t))} of {root} may change',getattr(e,'line',0));return 'todo_view!()'
        if apart(rest,root) or share.M in r.c: return '&'+s.par(r,90)
        return f'/* SAFETY: nothing here changes `{f}`. */ unsafe {{ rt::held(&{s.par(r,90)}) }}'
    inb=();flat=False
    def pat(s,p,t,bk):
        if t and t[0]=='view':
            sv=s.flat;s.flat=t[1]==STR
            try: return s.pat(p,t[1],'ref')
            finally: s.flat=sv
        if p.k=='por': return ' | '.join(s.pat(q,t,bk) for q in p.ps)
        if p.k=='pbind':
            if p.name=='_': return '_'
            return s.pbound(p.name,t,bk)
        if p.k=='ptup':
            ts=t[1] if t and t[0]=='tup' else [None]*len(p.ps)
            return '('+', '.join(s.pat(q,y,bk) for q,y in zip(p.ps,ts))+')'
        if p.k=='parr':
            return '['+', '.join(s.pat(q,s.elem(t),bk) for q in p.ps)+']'
        if p.k=='prest': return '..'
        if p.k=='plit':
            r=s.ex(p.e,t)
            if t==STR and s.patdepth and s.guards is not None:
                s.lab+=1;s.guards.append(f'text_{s.lab} == {r.c}');return ('ref ' if bk=='by' or bk=='place' and s.indeep else '')+f'text_{s.lab}'
            if t==STR or (r.t and r.t[0]=='arr'): return r.c
            return r.c
        if p.k=='prange': return s.ex(p.a,t).c+'..='+s.ex(p.b,t).c
        if p.k=='pvar' and isun(t) and p.name[-1][:1].isupper():
            i=s.member(p.name,t)
            if i is None: s.warn(f'pattern {".".join(p.name)} is none of {t[2]}');return '_'
            return f'rt::{t[1]}::{LET[i]}({s.pat(p,t[2][i],bk)})'
        if p.k=='pvar' and p.name[-1]=='Vec' and p.fields and p.fields[0][0]=='items' and 'Vec' not in s.w.user: return s.pat(p.fields[0][1] or N('pbind',name='items'),t,bk)
        if p.k=='pvar':
            n=p.name[-1];fk=s.w.tkey(p.name) if len(p.name)>1 else ''
            sk=fk if fk in s.w.struct else t[1] if t and t[0]=='path' and t[1].split('.')[-1]==n and t[1] in s.w.struct else n
            if len(p.name)==3 and p.name[0]=='std' and p.name[1] in INTS and n in('MIN','MAX'):
                return p.name[1]+'::'+n
            if t==P('ParseError') and n in('Malformed','Overflow'): return 'ParseError::'+n
            if len(p.name)==1 and p.args is None and p.fields is None and n in s.w.const and not(t and t[0]=='path' and t[1] in s.w.enum): return n
            if sk in s.w.struct and not (t and t[0]=='path' and t[1] in s.w.enum and any(v.name==n for v in s.w.enum[t[1]].variants)) and not(len(p.name)>1 and p.name[-2] in s.w.enum):
                d=s.w.struct[sk];fm={f.name:s.w.norm(f.ty) for f in d.fields};out=[]
                for fn,q in p.fields or []:
                    if q is None: out.append(s.pbound(fn,fm.get(fn),bk))
                    else: out.append(f'{rn(fn)}: {s.pat(q,fm.get(fn),bk)}')
                if len(out)<len(fm): out.append('..')
                return s.tn(sk)+' { '+', '.join(out)+' }'
            tt=t
            pk=s.w.tkey(p.name[:-1]) if len(p.name)>1 else ''
            if pk in s.w.enum and not(t and t[0]=='path' and t[1]==pk): tt=P(pk)
            if len(p.name)==1 and p.args is None and p.fields is None and n not in s.w.variants and n not in s.w.const and not(t and t[0]=='path' and t[1] in s.w.enum and any(v.name==n for v in s.w.enum[t[1]].variants)):
                return s.pbound(n,t,bk)
            en,v=s.variant(n,tt,0)
            if not en: s.warn(f'pattern: {p.name} {t}');return '_'
            if en in s.w.deep() and not getattr(p,'seen',False):
                p.seen=True;s.indeep+=1
                try: return s.pat(p,t,bk)
                finally: p.seen=False;s.indeep-=1
            d=s.w.enum[en];m=dict(zip([g[0] for g in d.gen],tt[2])) if tt and tt[0]=='path' and tt[1]==en and tt[2] else {}
            pre=v.name if en in('Option','Result') else f'{s.tn(en)}::{v.name}'
            fts=[(a,sub(s.w.norm(y),m)) for a,y in v.fields]
            if v.kind=='unit': return pre
            if p.args is not None:
                if len(p.args)<len(fts) and all(a.k=='pbind' and a.name=='_' for a in p.args): return pre+('(..)' if v.kind=='tup' else ' { .. }')
                s.patdepth+=1;cs=[s.pat(q,y,bk) for q,(_,y) in zip(p.args,fts)];s.patdepth-=1
                if v.kind=='rec': return pre+' { '+', '.join((f'{rn(a)}: {c}' if re.sub('\u27e6.*\u27e7|^ref ','',c)!=rn(a) else c) for (a,_),c in zip(fts,cs))+' }'
                return f'{pre}({", ".join(cs)})'
            if p.fields is not None:
                fd=dict(fts);out=[];s.patdepth+=1
                for fn,q in p.fields:
                    if q is None: c=s.pbound(fn,fd.get(fn),bk)
                    else: c=s.pat(q,fd.get(fn),bk)
                    out.append((fn,c))
                s.patdepth-=1
                if v.kind=='one': return f'{pre}({out[0][1] if out else ".."})'
                o=[(c if re.sub('\u27e6.*\u27e7|^ref ','',c)==rn(fn) else f'{rn(fn)}: {c}') for fn,c in out]
                if len(o)<len(fts): o.append('..')
                return pre+' { '+', '.join(o)+' }'
            return pre+(' { .. }' if v.kind=='rec' else '(..)' if len(v.fields)>1 else '(_)')
        return '_'
    # control
    def x_done(s,e,x): return e.r
    def x_q(s,e,x):
        r=s.ex(e.e,x if e.e.k=='call' else None)
        if r.fal is not None or (r.t is not None and r.t[0]=='path' and r.t[1] in('Option','Result') and not r.fal and e.e.k not in('call','try','tryx') ) or e.e.k in('call','name','dot','index','paren'):
            t=r.t
            if r.fal is None:
                if t and t[0]=='path' and t[1] in('Option','Result') : t=t[2][0]
                elif e.e.k=='call' and r.t is not None: s.warn(f'? on infallible: {r.c[:60]}',e.line)
        else: t=r.t
        q=R('',t,r.k if r.k!='place' else 'val')
        if r.fal is None and r.t and r.t[0]=='path' and r.t[1]=='Option' and s.fc.trylab is None and not s.fc.frames and s.fc.fails is not None and s.fc.ret and s.fc.ret[0]=='path' and s.fc.ret[1]=='Option':
            q.c=f'match {r.c} {{ Some(v) => v, None => return Ok(None) }}';q.p=20;q.src=r;return q
        if s.fc.trylab is not None:
            q.c=f'match {r.c} {{ Ok(v) => v, Err(e) => {s.errout(s.later(s.fc.tryerr,"e",r.fal,"v"))} }}';q.p=20
        elif s.fc.frames: q.c=f'match {r.c} {{ Ok(v) => v, Err(e) => {s.errout(s.later(s.fc.fails,"e",r.fal,"v") if isinstance(s.fc.fails,Sink) else s.conv("e",r.fal,s.fc.fails))} }}';q.p=20
        elif isinstance(s.fc.fails,Sink): q.c=s.later(s.fc.fails,s.par(r,95),r.fal,'q');q.p=95
        else: q.c=s.qmark(s.par(r,95),r.fal,s.fc.fails);q.p=95
        q.src=r
        if t and t[0]=='view': q.k='ref';q.t=t[1]
        return q
    def conv(s,c,frm,to):
        """the error `c` of type `frm` as a `to`"""
        if frm is None or to is None or frm==to: return c
        if to==('anyerr',): return c+'.into()'
        if frm==NOERR: return f'match {c} {{}}'
        if isun(frm):
            gone,s.caught=s.caught,[]
            return f'match {c} {{ '+', '.join(f'rt::{frm[1]}::{LET[i]}(_) => unreachable!()' if a in gone else f'rt::{frm[1]}::{LET[i]}(e) => {s.conv("e",a,to)}' for i,a in enumerate(frm[2]))+' }'
        if isun(to):
            for i,a in enumerate(to[2]):
                if a==frm: return f'rt::{to[1]}::{LET[i]}({c})'
            for i,a in enumerate(to[2]):
                if isun(a) and frm in a[2]: return f'rt::{to[1]}::{LET[i]}({s.conv(c,frm,a)})'
        s.warn(f'error {frm} as {to}');return c+'.into()'
    def qmark(s,c,frm,to):
        if frm is None or to is None or frm==to or to==('anyerr',): return c+'?'
        if isun(to) and frm in to[2]: return f'{c}.map_err(rt::{to[1]}::{LET[to[2].index(frm)]})?'
        return f'{c}.map_err(|e| {s.conv("e",frm,to)})?'
    phs=[]
    def later(s,k,c,frm,how):
        """code that depends on the error type of the sink `k`: how 'v' converts, 'q' is `c?`, 't' the type"""
        if how!='t':
            if frm is None: k.unk=True
            else: k.errs.append(frm)
        s.phs.append((k,c,frm,how));return f'\u27ea{len(s.phs)-1}\u27eb'
    def settle(s,k,c):
        t=mkun(k.errs) if k.errs or not k.unk else None
        def one(m):
            q,x,frm,how=s.phs[int(m.group(1))]
            if q is not k: return m.group(0)
            return s.ty(t) if how=='t' else s.conv(x,frm,t) if how=='v' else s.qmark(x,frm,t)
        while True:
            n=re.sub('\u27ea(\\d+)\u27eb',one,c)
            if n==c: return c,t
            c=n
    def member(s,name,t):
        """which error of a union a pattern names"""
        n=name[-1];fk=s.w.tkey(name) if len(name)>1 else n
        for i,m in enumerate(t[2]):
            if m[0]=='path' and m[1]==fk and m[1] in s.w.struct: return i
        for i,m in enumerate(t[2]):
            if m[0]!='path': continue
            l=m[1].split('.')[-1]
            if l==n and m[1] in s.w.struct: return i
            if m[1] in s.w.enum and any(v.name==n for v in s.w.enum[m[1]].variants) and (len(name)==1 or name[-2]==l): return i
        return None
    def failexp(s,e,*fts):
        """the type to expect of a failed value"""
        ts=[q for t in fts if t and not isinstance(t,Sink) for q in (t[2] if isun(t) else [t]) if q!=('anyerr',)]
        if len(ts)==1 and not isinstance(fts[0],Sink) and not isun(fts[0]): return ts[0]
        v=e.f if e.k=='call' else e
        if v.k=='var':
            for t in ts:
                if t[0]=='path' and t[1] in s.w.enum and any(q.name==v.name for q in s.w.enum[t[1]].variants): return t
        return P('Error') if 'Error' in s.w.user and (not ts or P('Error') in ts) else None
    def x_tryx(s,e,x):
        inner=x[2][0] if x and x[0]=='path' and x[1]=='Result' and x[2] else None
        r=s.ex(e.e,inner)
        if r.fal is None and e.e.k!='q': s.warn('try on infallible',e.line)
        if x and x[0]=='path' and x[1]=='Option': return R(s.par(r,95)+'.ok()',P('Option',r.t))
        return R(r.c,P('Result',r.t,r.fal),'val',r.p)
    rests=[]
    def last_use(s,n,*inside):
        """an owned local of a test nothing reads again may be moved"""
        return s.tests and n is not None and s.depth==0 and not str((s.find(n) or ('','',''))[2]).startswith('self.') and not any(m.k=='name' and m.v==n for m in walk([s.rests,list(inside)]))
    def tryblock(s,b,x):
        """code of a Result-valued try block and its (type, error)"""
        st=b.stmts
        if len(st)==1 and st[0].k=='expr' and st[0].e.k=='q' and not hasq(st[0].e.e) :
            r=s.ex(st[0].e.e,x);t=r.t
            if t and t[0]=='view': k='ref'
            return r.c,t,r.fal,r.p
        s.lab+=1;lab=f"'try_{s.lab}";sv=(s.fc.trylab,s.fc.tryerr);s.fc.trylab=[lab,False];s.fc.tryerr=k=Sink();tb=(getattr(s.fc,'trybase',0),s.fc.tryframes);s.fc.trybase=len(s.looplabs);s.fc.tryframes=len(s.fc.frames)
        c,t=s.block(b,x,wrap='Ok')
        c,err=s.settle(k,c);used=s.fc.trylab[1];s.fc.trylab,s.fc.tryerr=sv;s.fc.trybase,s.fc.tryframes=tb
        return (f'{lab}: ' if used else '')+c,t,err,100
    def x_try(s,e,x):
        if x and x[0]=='path' and x[1]=='Result' and x[2]: x=x[2][0]
        elif x: x=None
        c,t,err,p=s.tryblock(e.b,x);return R(c,P('Result',t,err),'val',p)
    needown=False
    def x_catch(s,e,x):
        if x: return s.x_catch0(e,x)
        dn=set(s.done);sv=s.needown;s.needown=False;r=s.x_catch0(e,x);again=s.needown;s.needown=sv
        if again or r.t is not None and STR in(r.t,r.t[1]) and '=> &{' in r.c: s.done=dn;r=s.x_catch0(e,STR)
        return r
    def x_catch0(s,e,x):
        def nn(b):
            while b.k=='blk' and len(b.b.stmts)==1 and b.b.stmts[0].k=='expr': b=b.b.stmts[0].e
            return b.k=='var' and b.name=='None'
        if e.e.k=='try' and len(e.e.b.stmts)==1 and e.e.b.stmts[0].k=='expr' and all(nn(a.body) for a in e.arms):
            v=e.e.b.stmts[0].e
            if v.k=='var' and v.name=='Some' and v.args and v.args[0].e.k=='q' and not hasq(v.args[0].e.e):
                it=x[2][0] if x and x[0]=='path' and x[2] else None
                r=s.ex(v.args[0].e.e,it)
                if r.fal: return R(s.par(r,95)+'.ok()',P('Option',r.t))
        if e.e.k=='try': c,t,err,p=s.tryblock(e.e.b,x)
        else:
            r=s.ex(e.e if e.e.k!='tryx' else e.e.e,x);c,t,err=r.c,r.t,r.fal
        unit=t==UNIT
        a=e.arms
        if len(a)==1 and a[0].pat.k=='pbind' and a[0].guard is None and s.fc.trylab is None and s.fc.fails and not isinstance(s.fc.fails,Sink) and not s.fc.frames:
            b=a[0].body
            if b.k=='blk' and len(b.b.stmts)==1 and b.b.stmts[0].k=='expr': b=b.b.stmts[0].e
            if b.k=='fail':
                s.push();s.bind(a[0].pat.name,err,'place');q=s.ex(b.e,s.failexp(b.e,s.fc.fails))
                cc=s.conv(s.own(q,q.t) if q.t else q.c,q.t,s.fc.fails);s.pop();pn=rn(a[0].pat.name)
                if not re.search(r'\b'+re.escape(pn)+r'\b',cc): pn='_'
                return R(f'{c}.map_err(|{pn}| {cc})?',t,'val',95)
        def armname(q): return q.pat.name[-1] if q.pat.k=='pvar' else ''
        if err==P('Overflow'): a=[q for q in a if armname(q)!='DivByZero']
        if len(a)==2 and all(armname(q) in('Malformed','Overflow') for q in a) and err==P('ParseError') and a[0].body.k==a[1].body.k in('var','return'): a=[N('arm',pat=N('pbind',name='_'),guard=None,body=a[0].body,com=a[0].com,trail=a[0].trail)]
        out=f'match {c} {{ Ok({"()" if unit else "v"}) => {"{}" if unit else "v"}, '
        ts=[t]
        done=lambda i: [t for t in(err[2] if isun(err) else []) if t[0]=='path' and t[1] in s.w.struct and any(z.guard is None and z.pat.k=='pvar' and z.pat.name[-1]==t[1].split('.')[-1] and all(f[1] is None or f[1].k in('pbind','prest') for f in z.pat.fields or []) for z in a[:i])]  # the errors that the arms before have taken
        structs=done
        def done(i):
            # an enum is taken when the arms before name all of its variants
            o=structs(i);plain=lambda f:f is None or f.k in('pbind','prest')
            for t in(err[2] if isun(err) else []):
                if t[0]!='path' or t[1] not in s.w.enum or t in o: continue
                got={z.pat.name[-1] for z in a[:i] if z.guard is None and z.pat.k=='pvar' and (len(z.pat.name)<2 or s.w.tkey(z.pat.name[:-1])==t[1]) and all(plain(f[1]) for f in z.pat.fields or []) and all(plain(f) for f in z.pat.args or [])}
                if got>={v.name for v in s.w.enum[t[1]].variants}: o.append(t)
            return o
        for i,q in enumerate(a):
            if q.body.k=='reraise':
                s.caught=done(i)
                to=s.fc.tryerr if s.fc.trylab is not None else s.fc.fails;rest=mkun([z for z in err[2] if z not in s.caught]) if s.caught else err
                cv=s.later(to,s.conv('e',err,rest),rest,'v') if isinstance(to,Sink) else s.conv('e',err,to);s.caught=[]
                out+=s.lead(q.com)+f'Err(e) => {s.errout(cv)}, ';continue
            s.push();pre='';left=[z for z in err[2] if z not in done(i)] if isun(err) else []
            if q.pat.k=='pbind' and q.pat.name!='_' and left and len(left)<len(err[2]):
                # a name for the rest of the errors has the type of the rest
                if len(left)==1: ps=f'rt::{err[1]}::{LET[err[2].index(left[0])]}({s.pat(q.pat,left[0],"place")})'
                else:
                    s.caught=done(i);ps=s.pat(q.pat,mkun(left),'place');pre=f'let {ps} = {s.conv(rn(q.pat.name),err,mkun(left))};\n';ps=rn(q.pat.name);s.caught=[]
            else: ps=s.pat(q.pat,err,'place')
            g=' if '+s.ex(q.guard).c if q.guard else ''
            r=s.armbody(q.body,x or t);ts.append(r.t);s.pop();b=s.armc(r)
            if pre: b='{\n'+pre+b+'\n}'
            out+=s.lead(q.com)+f'Err({ps}){g} => {b}, '
        tt=next((y for y in ts if y and y[0] not in('never','int')),t)
        if unit and len(a)==1 and a[0].pat.k in('pbind',) and not a[0].guard:
            s.push();ps=s.pat(a[0].pat,err,'place');r=s.armbody(a[0].body,UNIT);s.pop()
            bc=r.c if r.c.startswith('{') else '{ '+r.c+(';' if r.c!='()' else '')+' }'
            if bc in('{}','{ () }'): return R(f'let _ = {c}',UNIT,'stmt',10)
            return R(f'if let Err({ps}) = {c} {bc}',UNIT,'val',20)
        return R(out+'}',tt,'val',20)
    def armbody(s,b,x):
        r=s.ex(b,x)
        if x==('view',STR) and r.t==STR and (r.k=='place' and (r.root or r.name) in s.env[-1] or r.k=='val' and not r.lit): s.needown=True
        if r.t is not None and r.t[0]!='never' and x and x!=UNIT: r=R(s.own(r,x),r.t,'val',r.p,r.fal)
        return r
    def armc(s,r):
        if r.c=='()': return '{}'
        if r.k=='stmt': return '{ '+r.c+'; }'
        return r.c
    def x_coal(s,e,x):
        r=s.ex(e.a if e.a.k!='tryx' else e.a.e,P('Option',x) if x else None)
        t=r.t
        if r.fal is None and t and t[0]=='path' and t[1] in('Option','Result'): t=t[2][0]
        elif r.fal is None: s.warn(f'coalesce on {t}',e.line)
        d=s.ex(e.b,t or x)
        inner=t or d.t
        res=r.fal is not None or (r.t and r.t[0]=='path' and r.t[1]=='Result')
        if d.t and inner and d.t==r.t and r.t[1]=='Option' and d.t!=t:
            return R(f'{s.par(r,95)}.or_else(|| {d.c})',r.t)
        if d.t and d.t[0]=='never' or hasq(e.b):
            nm='Err(_)' if res else 'None'; ok='Ok(v)' if res else 'Some(v)'
            return R(f'match {r.c} {{ {ok} => v, {nm} => {d.c} }}',inner,'val',20)
        rc=s.par(r,95)
        if r.k in('place','ref','mref') and r.t and not s.cp(r.t) and not(r.k=='place' and r.name and (getattr(e,'own',False) or s.last_use(r.name,e.b))):
            rc+='.as_ref()' if t!=STR else '.as_deref()'
            dc=s.borrow(d,inner) if d.t else d.c
            if getattr(e,'hold',None) and d.k=='val' and d.t and d.t[0]!='view' and not d.lit:
                # the text or list made here has to outlive the choice
                s.coal=True;return R(f'match {rc} {{\nSome(v) => v,\nNone => {{\n{e.hold} = {s.own(d,inner)};\n{"&*" if inner==STR else "&"}{e.hold}\n}}\n}}',inner,'ref',20)
            return R(f'{rc}.unwrap_or({dc})',inner,'ref')
        dc=s.own(d,inner) if inner else d.c
        simple=e.b.k in('int','bool','char','float','name') or e.b.k=='dot' or (e.b.k=='var' and e.b.args is None)
        if simple or e.b.k in('str',) and dc=='Str::new()': return R(f'{rc}.unwrap_or({dc})' if dc!='Str::new()' else f'{rc}.unwrap_or_default()',inner)
        return R(f'{rc}.unwrap_or_else(|{"_" if res else ""}| {dc})',inner)
    def x_fail(s,e,x):
        to=s.fc.tryerr if s.fc.trylab is not None else s.fc.fails
        r=s.ex(e.e,s.failexp(e.e,to,s.fc.fails));c=s.own(r,r.t) if r.t else r.c
        c=s.later(to,c,r.t,'v') if isinstance(to,Sink) else s.conv(c,r.t,to)
        return R(s.errout(c),NEVER,'val',5)
    leaving=False
    def x_return(s,e,x):
        sv=s.leaving;s.leaving=True  # nothing after a return reads a local again
        try: r=s.x_return0(e,x)
        finally: s.leaving=sv
        if s.fc.frames and re.match(r'return\b',r.c): r=R(s.retout(r.c[6:].strip() or '()'),NEVER,'val',5)
        return r
    def x_return0(s,e,x):
        f=s.fc
        if e.e is None: return R('return Ok(())' if f.fails else 'return',NEVER,'val',5)
        if f.ret==UNIT and e.e.k in('q',) :
            r=s.ex(e.e.e)
            if f.fails and r.fal and r.fal==f.fails and s.fc.trylab is None: return R('return '+r.c,NEVER,'val',5)
        if f.fails and e.e.k=='q' and s.fc.trylab is None:
            r=s.ex(e.e.e,f.ret)
            if r.fal and r.fal==f.fails and r.t==f.ret: return R('return '+r.c,NEVER,'val',5)
        r=s.ex(e.e,f.ret)
        if r.t==NEVER: return r
        s.leaving=True;c=s.own(r,f.ret) if f.ret else r.c;s.leaving=False
        if c=='()' and not f.fails: return R('return',NEVER,'val',5)
        return R(f'return Ok({c})' if f.fails else f'return {c}',NEVER,'val',5)
    depth=0;mvs=frozenset()
    looplabs=[]
    def errout(s,c):
        """code that fails with the error `c`, which has the right type already"""
        f=s.fc
        if f.trylab is not None:
            if len(f.frames)>f.tryframes: f.frames[-1].used.add('E');return f'break {f.frames[-1].lab} rt::Flow::Fail({c})'
            f.trylab[1]=True
            return f'break {f.trylab[0]} Err({c})'
        return s.retout(f'Err({c})') if f.frames else f'return Err({c})'
    def retout(s,c):
        k=s.fc.frames[-1]
        if k.ret: k.used.add('L');return f'break {k.lab} {c}' if c!='()' else f'break {k.lab}'
        k.used.add('R');return f'break {k.lab} rt::Flow::Return({c})'
    def jumpout(s,w,e):
        """`break` and `continue` of a loop around the frame"""
        k=s.fc.frames[-1] if s.fc.frames else None
        if k is None or len(s.looplabs)>k.base: return None
        if k.ret: s.warn(f'{w} out of a function tail',e.line)
        k.used.add('J');return f'break {k.lab} rt::Flow::Loop(rt::Jump::{w})'
    def outer(s):
        """The label of the loop when a try block stands between it and here."""
        if s.fc.trylab is None or not s.looplabs or getattr(s.fc,'trybase',0)<len(s.looplabs): return ''
        s.looplabs[-1][1]=True;return ' '+s.looplabs[-1][0]
    def inloop(s,f):
        s.lab+=1;s.looplabs=s.looplabs+[[f"'loop_{s.lab}",False]];s.lrest=s.lrest+[len(s.rests)];was=s.brk;s.brk=None
        try: c=f()
        finally: l=s.looplabs[-1];s.looplabs=s.looplabs[:-1];s.lrest=s.lrest[:-1];s.brk=was
        return (l[0]+': ' if l[1] else ''),c
    def x_reraise(s,e,x): s.warn('reraise outside of catch',e.line);return R('todo_reraise!()',NEVER)
    def x_break(s,e,x):
        j=s.jumpout('Break',e)
        if j:
            if e.e is not None: s.warn('break with a value out of a block with a defer',e.line)
            return R(j,NEVER,'val',5)
        # `break` in a `for .. else` leaves the `else` out as well
        if e.e is None and s.finds and s.finds[-1][1]==len(s.looplabs): s.finds[-1][2]=True;return R('break '+s.finds[-1][0],NEVER,'val',5)
        if e.e is None: return R('break'+s.outer(),NEVER,'val',5)
        lx=s.loopx[-1] if s.loopx else None;lab=''
        if isinstance(lx,tuple) and lx and isinstance(lx[0],str) and lx[0].startswith("'"): lab,lx=lx
        was=s.brk;s.brk=s.lrest[-1] if s.lrest else None
        try: r=s.ex(e.e,lx)
        finally: s.brk=was
        if s.loopt: s.loopt[-1]=s.loopt[-1] or r.t
        if r.c=='()' and not lab or lx==UNIT and r.t!=UNIT and re.match(r'^\w+$',r.c): return R('break'+(' '+lab if lab else s.outer()),NEVER,'val',5)
        return R('break '+(lab+' ' if lab else s.outer()[1:]+' ' if s.outer() else '')+s.ownbrk(r,lx or r.t),NEVER,'val',5)
    def ownbrk(s,r,t):
        was=s.brk;s.brk=s.lrest[-1] if s.lrest else None
        try: return s.own(r,t)
        finally: s.brk=was
    loopx=[];loopt=[];finds=[]
    lst=None
    def x_continue(s,e,x):
        if e.args:
            if not s.lst or s.lst[0]!=s.depth: s.warn('continue with state out of its loop',e.line);return R('todo_continue!()',NEVER)
            ns=s.lst[1];cs=[s.own(s.ex(a.e,t),t) for a,(_,t) in zip(e.args,ns)]
            ch=[(n,c) for (n,_),c in zip(ns,cs) if n!=c]
            if not ch: return R(s.jumpout('Continue',e) or 'continue'+s.outer(),NEVER,'val',5)
            l=ch[0][0] if len(ch)==1 else '('+', '.join(n for n,_ in ch)+')';v=ch[0][1] if len(ch)==1 else '('+', '.join(c for _,c in ch)+')'
            return R(f'{{\n{l} = {v};\n{s.jumpout("Continue",e) or "continue"+s.outer()};\n}}',NEVER,'val',90)
        return R(s.jumpout('Continue',e) or 'continue'+s.outer(),NEVER,'val',5)
    def x_blk(s,e,x):
        c,t=s.block(e.b,x);
        return R(c,t,'val',90)
    scn=None;scbase=0
    def x_scope(s,e,x):
        """The body is a closure that gets the scope. What jumps out of it carries a value to the end first, as with `defer`, and the tasks end there."""
        s.lab+=1;n=f'scope_{s.lab}__';k=Frame("'"+n,len(s.looplabs),False);f=s.fc;fr=f.frames;f.frames=fr+(k,);old=s.scn,s.scbase;s.scn=n;s.scbase=len(s.env)
        try: c,t=s.block(e.b,x)
        finally: f.frames=fr;s.scn,s.scbase=old
        u=k.used;sc='rt::tasks::scope('
        for q,z in getattr(e,'args',None) or []:
            if q=='max_concurrency': sc=f'rt::tasks::scope_with({s.rv(s.ex(z,U64)).c}, '
            else: s.warn(f'argument of scope: {q}',e.line)
        if not u: return R(f'{sc}|{n}| {c})',t)
        never=t==NEVER;ty=lambda a: '_' if a in u else 'std::convert::Infallible'
        h=f'match {sc}|{n}| -> rt::Flow<{"std::convert::Infallible" if never else "_"}, {ty("R")}, {ty("E")}, {"rt::Jump" if "J" in u else ty("J")}> {{ {k.lab}: {{\n'+(f'{c}\n' if never else f'rt::Flow::Value({c})\n')+'} })'
        arms=[]
        if not never: arms.append('rt::Flow::Value(v) => v' if t!=UNIT else 'rt::Flow::Value(()) => {}')
        if 'R' in u: arms.append('rt::Flow::Return(v) => '+(s.retout('v') if fr else 'return v'))
        if 'E' in u: arms.append('rt::Flow::Fail(e) => '+s.errout('e'))
        if 'J' in u:
            z=N('break',e=None,line=e.line);arms+=['rt::Flow::Loop(rt::Jump::Break) => '+s.x_break(z,None).c,'rt::Flow::Loop(rt::Jump::Continue) => '+s.x_continue(N('continue',args=[],line=e.line),None).c]
        return R(h+' {\n'+',\n'.join(arms)+',\n}',t,'val',20)
    def x_fork(s,e,x):
        """A task: a closure that answers a `Result`. It takes what the scope itself holds, and borrows what is older."""
        if s.scn is None: s.warn('fork outside of a scope',e.line);return R('todo_fork!()',x)
        return s.task(e,s.w.norm(x),INFER,'')
    def task(s,e,w,fal0,arm):
        """`fork` and the arms of `all` and `race`, which run inside of the function `arm` of heme-rt"""
        w=w if w and w[0]=='path' and w[1]=='Task' and len(w[2])==2 else None
        gone=moved(e.b);pre='';s.push()
        for n in sorted({q.v for q in walk(e.b) if q.k=='name'}):
            i=next((i for i in range(len(s.env)-2,-1,-1) if n in s.env[i]),None)
            if i is None or i>=s.scbase or n in gone: continue
            t,k,c=s.env[i][n][:3]
            if t is None or t[0] in('slice','view','fn') or k=='place' and s.cp(t) or k not in('place','mref'): continue
            pre+=f'let {c} = &{"*" if k=="mref" else ""}{c};\n';s.bind(n,t,'ref',c)
        fal=w[2][1] if w else fal0
        c=s.closure(N('closure',params=[],ret=None,body=e.b,line=e.line),('fn',[],w[2][0] if w else getattr(s,'armret',None),fal));t=s.last_ret;s.pop()
        if not w and fal0==INFER: fal=s.last_fal or NOERR
        elif isinstance(fal,Sink): c='|| -> Result<_, '+s.later(fal,None,None,'t')+'> '+(lambda b: b if len(e.b.stmts)!=1 and b.startswith('{') else '{ '+b+' }')(c[2:].strip())
        if not c.startswith('|| ->'):
            b=c[2:].strip();c=f'|| -> Result<_, {s.ty(fal)}> '+(b if len(e.b.stmts)!=1 and b.startswith('{') else '{ '+b+' }')
        c=f'{s.scn}.fork(move || {arm}{c}))' if arm else f'{s.scn}.fork(move {c})';t=P('Task',w[2][0] if w else t,fal)
        return R(f'{{\n{pre}{c}\n}}' if pre else c,t)
    def x_raw(s,e,x): return e.r
    def x_all(s,e,x):
        """A scope with a task for each arm. A failure cancels the others; which one counts is up to `first_failure`."""
        return s.arms(e,x,'all')
    def x_race(s,e,x): return s.arms(e,x,'race')
    def x_race_ok(s,e,x): return s.arms(e,x,'race_ok')
    def arms(s,e,x,how):
        if getattr(e,'args',None): s.warn(f'arguments of {how}',e.line)
        s.lab+=1;l=s.lab;n=f'scope_{l}__';old=s.scn,s.scbase;s.scn=n;s.scbase=len(s.env);k=Sink();o='';ts=[];sv=s.fc
        wt=s.w.norm(x);wt=wt if wt and wt!=UNIT else None
        for i,a in enumerate(e.es):
            b=a.b if a.k=='blk' else N('block',stmts=[N('expr',e=a,com=[],trail=None,line=e.line,t0=0,t1=0)],tail=[],line=e.line)
            t=None if wt is None else wt[1][i] if how=='all' and wt[0]=='tup' and len(wt[1])==len(e.es) else wt if how!='all' else None
            s.armret=t
            r=s.task(N('fork',b=b,line=e.line),None,k,'rt::tasks::all_arm(' if how=='all' else f'won_{l}__.{"arm" if how=="race" else "ok_arm"}({i}, ')
            ts.append(t or r.t[2][0]);o+=f'let arm_{l}_{i}__ = {r.c};\n'
        s.armret=None;s.scn,s.scbase=old;c=[f'arm_{l}_{i}__' for i in range(len(e.es))];v=[f'v{i}__' for i in range(len(c))]
        et=mkun(k.errs) if k.errs else NOERR
        if how=='all':
            isc=lambda t:t[0]=='path' and t[1].split('.')[-1]=='Cancelled'
            z='|_| false' if et==NOERR or not isc(et) and not(isun(et) and any(isc(a) for a in et[2])) else '|_| true' if isc(et) else '|e| matches!(e, '+' | '.join(f'rt::{et[1]}::{LET[i]}(_)' for i,a in enumerate(et[2]) if isc(a))+')'
            tup=lambda q:'('+', '.join(q)+')'
            o+=f'match {tup([q+".join()" for q in c])} {{\n{tup([f"Ok({q})" for q in v])} => Ok({tup(v)}),\n{tup(v)} => Err(rt::tasks::first_failure([{", ".join(q+".err()" for q in v)}], {z})),\n}}\n'
            c=f'rt::tasks::scope(|{n}| {{\n{o}}})';t=('tup',ts)
        else:
            o+=f'won_{l}__.pick([{", ".join(q+".join()" for q in c)}])\n'
            c=f'{{\nlet won_{l}__ = rt::tasks::Winner::new();\nlet won_{l}__ = &won_{l}__;\nrt::tasks::scope(|{n}| {{\n{o}}})\n}}';t=ts[0]
        c,et=s.settle(k,c);et=et or NOERR
        if et==NOERR: return R(f'rt::sure({c})',t)
        return s.x_q(N('q',e=N('raw',r=R(c,t,fal=et),line=e.line),line=e.line),x)
    def x_provide(s,e,x):
        c,t=s.block(e.b,x);return R(s.prov(e,c),t,'val',90)
    def svcpath(s,sv):
        n=modname(sv.name.split('.')[-1])
        return n if sv.user else 'rt::'+'::'.join(rn(modname(x)) for x in sv.name.split('.') if x!='std')
    def laypath(s,l):
        p=l.name.split('.');return lname(l.name) if l.user else 'rt::'+'::'.join([rn(modname(x)) for x in p[:-1] if x!='std']+[p[-1]])
    mainlays=None
    def covered(s):
        """The services of std that the program, without its tests, gives another layer than the default."""
        if getattr(s.w,'cover',None) is None:
            s.w.cover=set()
            for f in s.w.pkg:
                if f.endswith('_tests.blood'): continue
                for n in walk(s.w.pkg[f][0]):
                    if n.k!='provide': continue
                    for q,_ in n.lays:
                        l=s.w.layer_of(q) if q not in NATIVE else None
                        for l in ([s.w.layer_of(m) for m in l.layers if m not in NATIVE] if l is not None and l.k=='bundle' else [l]):
                            for v in [s.w.svc_of(z.split('.'),l.ns) for z in l.svcs] if l is not None else []:
                                if v is not None and not v.user and not(v.default and s.w.layer_of(v.default,v.ns) is l): s.w.cover.add(v.name)
        return s.w.cover
    def by_need(s,ls):
        """The layers of one `provide` in the order in which they are put in scope. Blood takes them in any order, and a layer calls
        those that it `needs` from the same block; here it calls the ones around it, so they come first. A layer that needs the service
        it gives itself passes on to the one named before it, so layers of one service stay as they are written."""
        svcs=lambda l,names:{getattr(s.w.svc_of(q.split('.'),l.ns),'name',q) for q in names}
        out=[];rest=list(ls)
        while rest:
            for i,(l,_) in enumerate(rest):
                if l is None or not (svcs(l,l.needs)-svcs(l,l.svcs))&{v for j,(m,_) in enumerate(rest) if j!=i and m is not None for v in svcs(m,m.svcs)}: break
            else: raise SystemExit(f'layers that need each other: {[l.name for l,_ in rest]}')
            out.append(rest.pop(i))
        return out
    def prov(s,e,c):
        """`provide`: every layer lives in a guard until the block ends."""
        o='';ls=[]
        for n,a in e.lays:
            if n in NATIVE or n in getattr(s.w,'extc',()): continue
            sv=s.w.svc_of(n.split('.'),s.ns)
            if sv and getattr(sv,'ext',False): continue  # the system itself
            if n in('std.tasks.Tasks.Deterministic','Tasks.Deterministic'): s.lab+=1;o+=f'let _layer_{s.lab} = rt::tasks::deterministic();\n';continue
            q=n.split('.')
            ext=external_package(q)
            if ext and any(i.k=='service' and getattr(i,'ext',False) and i.name.split('.')[-1]==q[-1] for f in s.w.ext[ext] for i in f[1][0]): continue  # as above, declared by a package
            l=s.w.layer_of(n,s.ns)
            if l is None: s.warn(f'layer: {n}',e.line);o+=f'todo_layer!("{n}");\n';continue
            if l.k=='bundle': ls+=[(s.w.layer_of(m if '.' in m else l.name.rsplit('.',1)[0]+'.'+m,l.ns),[]) for m in l.layers if m not in NATIVE]
            if l.k=='bundle' and CONF.std:  # of a bundle in std, only what the block itself calls
                txt=repr(e.b);ls=[(v,q) for v,q in ls if v is not None and "'"+v.svc.split('.')[-1]+"'" in txt];continue
            # Of a bundle, only the layers whose service a function of the program names in `needs` can ever be asked.
            if l.k=='bundle' and not CONF.std:
                need={q.split('.')[-1] for f in s.w.fn.values() if f.user for q in f.needs if q}|{q.split('.')[-1] for f in s.w.meth.values() if f.user for q in f.needs if q}
                if not need&set(s.w.bundle): ls=[(v,a) for v,a in ls if v is None or v.svc in need]
            else: ls.append((l,a))
        ls=s.by_need(ls)
        for l,a in ls:
            if l is None: s.warn(f'layer in a bundle: {e.layers}',e.line);o+='todo_layer!();\n';continue
            # What `main` provides first is what a service calls without any layer. To name the layer would keep all of its
            # functions, and each that the system has to look up costs 50,000 instructions at the start.
            if s.mainlays is not None and not l.params:
                vs=[s.w.svc_of(q.split('.'),l.ns) for q in l.svcs]
                if None not in vs:
                    new=not any(v.name in s.mainlays for v in vs);s.mainlays|={v.name for v in vs}
                    # A layer that was provided calls other services as they were around it, one that was not as they are at the
                    # call. So it stays when it `needs` a service that the program gives another layer. Blood refuses a layer
                    # that calls a service and does not say so.
                    if new and all(v.default and s.w.layer_of(v.default,v.ns) is l for v in vs) and not s.covered()&{getattr(s.w.svc_of(q.split('.'),l.ns),'name',q) for q in l.needs}: continue
            cs=[]
            for q,x in zip(l.params,a):
                t=s.w.norm(q.ty);r=s.ex(x,t);cs.append((s.need_clone(t),s.dup(r,t))[1] if r.k in('place','ref','mref') and not s.cp(t) and not r.lit else s.own(r,t))
            s.lab+=1;o+=f'let _layer_{s.lab} = {s.laypath(l)}::provide({", ".join(cs)});\n'
            if not l.user: s.w.used.add('layer '+l.name)
        return '{\n'+o+c[1:] if o else c
    def x_stmtx(s,e,x):
        if e.s.k=='for' and e.s.els is not None: return s.forelse(e.s,x)
        c=s.stmt(e.s);return R('{ '+c+' }',UNIT,'val',90)
    def forelse(s,q,x):
        s.lab+=1;lab=f"'find_{s.lab}"
        els=q.els;q.els=None
        s.loopx=s.loopx+[(lab,x)];s.loopt=s.loopt+[None];fs=s.finds;fe=[lab,len(s.looplabs)+1,False];s.finds=fs+[fe]
        c=s.stmt(q);s.finds=fs;t=s.loopt[-1];s.loopx=s.loopx[:-1];s.loopt=s.loopt[:-1];q.els=els
        s.push();e,t2=s.stmts(els.stmts,x or t,False,None);s.pop()
        # after a `break` without a value the program goes on behind the loop, also when the `else` leaves
        t=t or t2;return R(f'{lab}: {{ {c}\n{e} }}',UNIT if fe[2] and t==NEVER else t,'val',90)
    def bs_tail(s,b):
        if b.k=='blk': b=b.b
        if b.k=='block':
            if not b.stmts or b.stmts[-1].k!='expr': return False
            b=b.stmts[-1].e
        if b.k=='paren': b=b.e
        return b.k=='bstr' or b.k=='list' and not b.es
    def unify2(s,f,e,x,ret):
        """translate twice when branches mix owned and borrowed results"""
        if ret or x:
            q=s.fc.ret if ret else x;sv=s.sl;s.sl=bool(q and q[0]=='slice')
            try: return f(e,x,ret)
            finally: s.sl=sv
        d=set(s.done);s.bt=[];sv=s.bt;r=f(e,x,ret);ts=[t for t in sv if t and t[0] not in('never','int')]
        v=[t for t in ts if t[0]=='view'];o=[t for t in ts if t[0]!='view' and not s.cp(t)]
        nx=None
        if v and o: nx=STR if v[0][1]==STR else v[0]
        ts=[t[1] if t[0]=='view' and t[1] and t[1][0] in('arr','slice') else t for t in ts]
        if any(t and t[0]=='arr' for t in ts) and len({repr(t) for t in ts})>1 or getattr(s,'saw_bs',False):
            if any((t[0]=='view' and t[1] in(BYTES,P('Vec',U8))) or t in(BYTES,P('Vec',U8)) or t[0]=='slice' or t[0]=='arr' and t[1]==U8 for t in ts): nx=('slice',U8)
        if nx is None: return r
        s.done=d;s.sl=nx[0]=='slice'
        try: return f(e,nx,ret)
        finally: s.sl=False
    sl=False;bt=[]
    def x_if(s,e,x,ret=False): return s.unify2(s.x_if0,e,x,ret)
    def x_match(s,e,x,ret=False): return s.unify2(s.x_match0,e,x,ret)
    def x_if0(s,e,x,ret=False):
        s.push();sv=s.mvs,s.inb;s.mvs=moved(e.b,e.c);s.inb=[N('expr',e=N('blk',b=e.b,line=e.line))];tk=s.took;s.took=[];c=s.cond(e.c);s.mvs,s.inb=sv;pre=''.join(s.took);s.took=tk
        bt=s.bt;b,t=s.block(e.b,x,ret=ret);s.pop();bt.append(t)
        if pre: b=s.begun(b,pre)
        o=f'if {c} {b}'
        if e.els is None: return R(o,UNIT,'val',20)
        if e.els.k=='if': s.bt=bt;r=s.x_if0(e.els,x or (t if t!=NEVER and t and t[0]!='view' and s.cp(t) else None),ret);o+=' else '+r.c;t2=r.t
        else:
            b2,t2=s.block(e.els.b,x or (t if t!=NEVER and t and t[0]!='view' and s.cp(t) else None),ret=ret);o+=' else '+b2
            bt.append(t2)
        tt=t if t and t[0] not in('never','int') else t2
        return R(o,tt or t,'val',20)
    def x_match0(s,e,x,ret=False):
        r=s.ex(e.e)
        if len(e.arms)==1 and e.arms[0].pat.k=='pvar' and e.arms[0].pat.name[-1]=='Vec' and e.arms[0].pat.fields and e.arms[0].body.k=='name' and pnames(e.arms[0].pat)=={e.arms[0].body.v} and r.k=='place' and r.name: return R(r.c,r.t,'val')
        anyb=any(patbinds(a.pat,s.w) for a in e.arms)
        cl={g for g,b in getattr(s.curfn,'gen',None) or [] if any(s.w.norm(q)[1] in('Clone','Copy') for q in b)}
        nocl=lambda t:bool(t) and t[0]=='path' and (not t[2] and re.fullmatch(r'[A-Z][A-Z0-9]?',t[1]) and t[1] not in cl and t[1] not in s.w.struct and t[1] not in s.w.enum and t[1] not in s.w.gencopy or any(nocl(a) for a in t[2]))
        def lin(t,seen=()):
            """whether a value of this type holds one that is used exactly once, so that it cannot be cloned"""
            if not t or t in seen: return False
            if t[0]=='tup': return any(lin(a,seen) for a in t[1])
            if t[0]!='path': return False
            if s.linear(t[1]) or any(lin(a,seen) for a in t[2]): return True
            d=s.w.struct.get(t[1]) or s.w.enum.get(t[1])
            return d is not None and any(lin(s.w.norm(q),(*seen,t)) for q in ([f.ty for f in d.fields or []] if d.k=='struct' else [q for v in d.variants for _,q in v.fields]))
        mv=e.mv=='move' or lin(r.t) and r.k=='place' and r.name and anyb and not s.again(r.name) and not any(m.k=='name' and m.v==r.name for m in walk([a.body for a in e.arms])) or r.k=='place' and r.name and anyb and nocl(r.t) and not s.again(r.name) and not any(m.k=='name' and m.v==r.name for m in walk([a.body for a in e.arms])) or anyb and s.handed(r,e.arms) or (r.k=='place' and r.name and not s.cp(r.t) and anyb and s.last_use(r.name,[a.body for a in e.arms])) or (r.k=='place' and r.name and any(pnames(a.pat)&moved(a.body) for a in e.arms))
        sc,bk=not mv and anyb and s.lent(e.e,r,[a.pat for a in e.arms],[N('expr',e=a.body) for a in e.arms],True) or s.scrut(r,anyb,move=mv)
        sc,bk=s.apart(r,[a.pat for a in e.arms],sc,bk)
        if r.t==STR and bk!='place' and r.k=='place': sc=r.c+'.as_str()'
        elif r.t==STR and r.k=='ref' and not r.lit: sc=r.c
        o=f'match {sc} {{\n';t=None
        for a in e.arms:
            s.push();ld=s.lead(a.com);tk=s.took;s.took=[];ps=s.pat(a.pat,r.t,bk);pre=''.join(s.took);s.took=tk;g='';s.inner_names()
            if a.guard:
                gc=s.conj(a.guard)
                g=' if '+(s.conjval(gc).c if any(q[1] for q in gc) else ' && '.join(s.wrapor(q[0]) for q in gc))
            if ret: bc,bt=s.tail(a.body,ret=True)
            else:
                bts=s.bt;q=s.ex(a.body,s.inner(a.body,x) or (t if t and s.cp(t) and t[0]!='view' else None));bt=q.t;s.bt=bts;s.leaf(a.body,q);bts.append(('view',q.t) if q.k=='ref' and q.t and q.t[0] not in('view',) and not s.cp(q.t) else q.t)
                bc=q.c if isinstance(x,Hold) and a.body.k in('if','match','blk') and q.t!=NEVER else (s.own(q,x or (t if t and t[0]!='never' else None) or q.t) if x or not(t and t[0]=='view') else q.c) if q.t and (x or t or q.t)!=UNIT else q.c
                if q.k=='stmt' : bc='{ '+bc+'; }'
                if isinstance(x,Hold) and q.t and q.t!=NEVER and a.body.k not in('if','match','blk'): bc=s.kept(q,x);bc=f'{{\n{bc}\n}}' if '\n' in bc else bc
                if (x==UNIT or bt==UNIT) and a.body.k not in('blk','provide') and not bc.startswith('{') and bc!='()' and q.t!=NEVER: pass
            if bc=='()': bc='{}'
            if pre: bc=s.begun(bc,pre) if a.body.k=='blk' or not bc.startswith('{') else '{\n'+pre+bc+'\n}'
            s.pop()
            tr=s.armtrail(a)
            o+=f'{ld}{ps}{g} => {bc},{tr}\n'
            if t is None or t[0] in('never','int'): t=bt if bt else t
        return R(o+'}',t or NEVER,'val',20)
    def armtrail(s,a):
        if a.trail:
            for t in s.toks:
                if t.trail is a.trail and id(t) not in s.done: s.done.add(id(t));return ' '+a.trail
        return ''
    def x_loop(s,e,x):
        if e.state:
            ts=[];cs=[];hs=[s.w.norm(t) if t else None for _,t,_ in e.state]
            for (n,_,v),t in zip(e.state,hs):
                q=s.ex(v,t);t=t or (U64 if q.t and q.t[0]=='int' else q.t);cs.append(s.own(q,t) if t else q.c);ts.append(t)
            s.push();ids=[s.bind(n,t,'mref' if False else 'place') for (n,_,_),t in zip(e.state,ts)];s.muts.update(i for i in ids if i)
            sv=s.lst;s.lst=(s.depth+1,[(rn(n),t) for (n,_,_),t in zip(e.state,ts)]);e2=N('loop',state=[],body=e.body,line=e.line);l=s.x_loop(e2,x);s.lst=sv;s.pop()
            ns=[f'mut {rn(n)}' for n,_,_ in e.state];ty=[s.ty(t) for t in ts]
            d=f'let {ns[0]}: {ty[0]} = {cs[0]};' if len(ns)==1 else f'let ({", ".join(ns)}): ({", ".join(ty)}) = ({", ".join(cs)});'
            return R(f'{{\n{d}\n{l.c}\n}}',l.t,'val',90)
        s.loopx=s.loopx+[x];s.loopt=s.loopt+[None]
        s.depth+=1;pre,(b,_)=s.inloop(lambda:s.block(e.body,UNIT));s.depth-=1;t=s.loopt[-1];s.loopx=s.loopx[:-1];s.loopt=s.loopt[:-1]
        hasbrk=has_break(e)
        return R(pre+'loop '+b,t if t else (UNIT if hasbrk else NEVER),'val',20)
    def closure(s,e,ft):
        sv=s.leaving;s.leaving=False
        try: return s.closure0(e,ft)
        finally: s.leaving=sv
    def closure0(s,e,ft):
        sv=s.fc;fc=Ctx();fc.fails=ft[3] if ft and ft[0]=='fn' else None;snk=None
        if fc.fails==INFER: fc.fails=snk=Sink()
        fc.wrap=sv.wrap if sv else False;fc.trylab=None;fc.tryerr=None
        s.push();ps=[]
        pts=ft[1] if ft and ft[0]=='fn' else [('',None)]*len(e.params)
        for (m,n,t),(pm,pt) in zip(e.params,pts+[('',None)]*len(e.params)):
            tt=s.w.norm(t) if t else pt;m=m or pm
            if tt and tt[0]=='view': tt=tt[1]
            amp=''
            if m=='mut': k='mref'
            elif m=='move': k='place'
            elif tt is None: k='ref'
            else: k='place' if s.cp(tt) else 'ref'
            amp='&' if pt and pt[0]=='view' and s.cp(tt) and tt[0]!='slice' else ''
            i=s.bind(n,tt,k);nm='_' if n=='_' else (f'\u27e6{i}\u27e7' if k=='place' else '')+rn(n)
            ps.append((amp if n!='_' else '')+nm+(': '+s.pty(m,tt) if t and tt and not s.cp(tt) else ''))
        rt=s.w.norm(e.ret) if e.ret else (ft[2] if ft and ft[0]=='fn' else None)
        if rt and rt[0]=='path' and len(rt[1])<=2 and rt[1].isupper(): rt=None
        fc.ret=rt;s.fc=fc
        b=e.body
        if len(b.stmts)==1 and b.stmts[0].k=='expr' and not b.stmts[0].com:
            c,t=s.tail(b.stmts[0].e,ret=True)
            if c.endswith(';') or snk: c='{ '+c+' }'
        else: c,t=s.block(b,rt,ret=True)
        s.fc=sv;s.pop()
        if snk:
            c,et=s.settle(snk,c);s.last_ret=rt or t;s.last_fal=et
            return f'|{", ".join(ps)}| -> Result<_, {s.ty(et)}> {c}'
        s.last_ret=rt or t
        return f'|{", ".join(ps)}| {c}'
    def x_closure(s,e,x):
        c=s.closure(e,x);return R(c,x if x and x[0]=='fn' else ('fn',[(m,s.w.norm(t)) for m,n,t in e.params],s.last_ret,None),'val',10)
    # ------- tails and blocks
    def tail(s,e,ret=False,x=None):
        """function-result position: wraps in Ok when fallible"""
        f=s.fc
        if e.k=='paren': pass
        if e.k=='provide': c,t=s.block(e.b,f.ret,ret=True);return s.prov(e,c),t
        if e.k=='blk': return s.block(e.b,f.ret,ret=True)
        if e.k=='if' and e.els is not None and not chain(e): pass
        elif e.k=='if' and e.els is not None: r=s.x_if(e,f.ret,ret=True);return r.c,NEVER
        if e.k=='match': r=s.x_match(e,f.ret,ret=True);return r.c,NEVER
        if e.k=='q' and f.fails and f.trylab is None:
            r=s.ex(e.e,f.ret)
            if r.fal and r.fal==f.fails and (r.t==f.ret or f.ret==UNIT) and not(r.t and r.t[0]=='view') :
                if r.t==UNIT and r.k!='stmt' or r.t!=UNIT: return r.c,NEVER
        if e.k in('fail','return'):
            r=s.ex(e,None);c=r.c
            return c[7:] if c.startswith('return ') else c,NEVER
        r=s.ex(e,f.ret)
        if e.k=='call' and r.fal not in(None,NOERR) and f.fails: r=s.x_q(N('q',e=N('done',r=r,line=e.line),line=e.line),f.ret)
        if r.t==NEVER: return r.c,NEVER
        if f.ret==UNIT or f.ret is None and r.t==UNIT:
            if not f.fails: return ('{}' if r.c=='()' else r.c if r.k!='stmt' else '{ '+r.c+'; }'),UNIT
            if r.c=='()': return 'Ok(())',NEVER
            return '{ '+r.c+'; Ok(()) }',NEVER
        c=s.own(r,f.ret) if f.ret else r.c
        return (f'Ok({c})' if f.fails else c),r.t
    def block(s,b,x=None,ret=False,wrap=None):
        """braced code and the value type"""
        s.push();c,t=s.stmts(b.stmts,x,ret,wrap);tl=s.lead(b.tail);s.pop()
        body=c+tl
        if not body.strip(): return ('{}' if not wrap else '{ Ok(()) }'),UNIT
        return '{\n'+body+('' if body.endswith('\n') else '\n')+'}',t
    def stmts(s,st,x,ret,wrap):
        s.rests=s.rests+[[]]
        try: return s.stmts0(st,x,ret,wrap)
        finally: s.rests=s.rests[:-1]
    def stmts0(s,st,x,ret,wrap):
        out='';t=UNIT;n=len(st);skip=0
        for i,q in enumerate(st):
            s.rests[-1]=st[i+1:]
            last=i==n-1
            if last and q.k=='for' and q.els is not None and (ret or wrap or x!=UNIT): q=N('expr',e=N('stmtx',s=q,line=q.line),com=q.com,trail=q.trail,t0=q.t0,t1=q.t1,line=q.line)
            ld=s.lead(q.com)
            if q.k in('defer','errdefer'):
                c,t2,stop=s.defer(q,st[i+1:],x,ret,wrap)
                out+=ld+c
                if stop: return out,t2
                continue
            if last and q.k=='expr' and (ret or wrap or x!=UNIT):
                e=q.e
                if ret:
                    c,t=s.tail(e,True)
                    if c.startswith('{ ') and c.endswith('; Ok(()) }') and t==NEVER: c=c[2:-2].replace('; Ok(())',';\nOk(())')
                    elif c=='{}' : c=''
                    elif t==UNIT and not c.endswith('}'): c+=';'
                else:
                    r=s.ex(e,s.inner(e,x));t=r.t
                    if t==NEVER: c=r.c+('' if r.c.endswith('}') else (';' if not wrap else ''))
                    elif t==UNIT or t is None and x is None and False:
                        c=r.c if r.c.endswith('}') else ('' if r.c=='()' else r.c+';')
                        if wrap: c+='\nOk(())'
                    else:
                        s.leaf(e,r)
                        if isinstance(x,Hold) and e.k not in('if','match'): c=s.kept(r,x)
                        else: c=(r.c if not x and (s.tests or t==STR) and r.k=='ref' and not s.cp(t) else s.own(r,x or t)) if t else r.c
                        if wrap: c=f'{wrap}({c})'
                        if r.k=='ref' and not s.cp(x or t): t=x if x==STR else ('view',t)
                out+=s.range_com(q.t0,q.t1) if False else ''
                out+=ld+s.hoist(q)+c+s.trail(q)+'\n'
                return out,t
            s.rest=st[i+1:]
            if getattr(q,'eaten',False) or i<skip: continue
            c=s.swap3(st[i:i+3])
            if c: skip=i+3;ld+=s.lead(st[i+1].com)+s.lead(st[i+2].com)
            else:
                c=s.mutate_moved_field(st[i:i+3],st[i+3:])
                if c:
                    skip=i+3
                    for folded in st[i+1:i+3]:
                        ld+=s.lead(folded.com)+s.hoist(folded)
                        tr=s.trail(folded)
                        if tr:ld+=tr.strip()+'\n'
                else:c=s.stmt(q)
            out+=ld+s.hoist(q)+c+s.trail(q)+'\n'
            if last:
                t=UNIT
                if q.k=='expr' and re.match(r'(return|break|continue|loop)\b',c) : t=NEVER if not c.startswith('loop') or s.lastt==NEVER else UNIT
        if t==UNIT and ret and s.fc.fails and not out.rstrip().endswith('Ok(())'): out+='Ok(())\n'
        if t==UNIT and wrap: out+='Ok(())\n'
        return out,t
    def hoist(s,q):
        """comments left inside a statement move above it"""
        o=''
        for i in range(q.t0,q.t1):
            tk=s.toks[i]
            if tk.com and id(tk.com) not in s.done:
                s.done.add(id(tk.com));o+=''.join(re.sub('^///','//',c)+'\n' for c in tk.com)
            if tk.trail and id(tk) not in s.done and i<q.t1-1:
                s.done.add(id(tk));o+=tk.trail+'\n'
        return o
    def defer(s,q,rest,x,ret,wrap):
        e=q.e
        # descriptors never close themselves, so the hand-back defers vanish
        def one(b):
            if b.k=='block': return b.stmts[0] if len(b.stmts)==1 else None
            return N('expr',e=b)
        st=one(e)
        if q.k=='defer' and st is not None and st.k=='let' and st.e.k=='call' and s.path(st.e.f)==['std','os','into_raw']: return '',None,False
        cl=st.e if st is not None and st.k=='expr' and st.e.k=='call' else None
        if q.k=='errdefer' and cl and len(cl.args)==1 and cl.args[0].mode=='move' and cl.args[0].e.k=='name':
            v=s.find(cl.args[0].e.v)
            if v and v[1]=='place' and not s.cp(v[0]):
                nm=cl.args[0].e.v
                if nm not in s.env[-1] and not ret and not wrap and x in(None,UNIT) and not leaves(rest):
                    # The value is of an outer block and lives on when this one ends well: the guard gives it back.
                    if getattr(v,'id',None): s.muts.add(v.id)
                    f=s.fname(cl.f);c=v[2];s.push();s.env[-1][nm]=(v[0],'mref',c);b,t=s.stmts(rest,x,ret,wrap);s.pop()
                    return f'let mut {c}_scope__ = Scoped::new({c}, {f});\n{{\nlet {c} = &mut *{c}_scope__;\n{b}}}\n{c} = {c}_scope__.release();\n',t,True
                # A guard acts whenever the value is dropped, so it only serves where every end but a failure hands the value on.
                if spends(rest,nm): v.scoped=True
                else: cl=None
            else: cl=None
            if cl is not None:
                return f'let mut {v[2]} = Scoped::new({v[2]}, {s.fname(cl.f)});\n',None,False
        if q.k=='errdefer': cl=None
        if q.k=='defer' and cl and len(cl.args)==1 and cl.args[0].mode=='move' and cl.args[0].e.k=='name' and s.find(rootname(cl.f)) is None:
            v=s.find(cl.args[0].e.v)
            # The action gets the value as it is at the end. A guard would keep a copy from before the changes: general form.
            if v and not(s.cp(v[0]) and cl.args[0].e.v in mutnames(rest)|{rootname(n.f.e) for n in walk(rest) if n.k=='call' and n.f.k=='dot'}):
                t,k,c=v
                f=s.fname(cl.f)
                if s.cp(t): return f'let _{c.strip("_")}_guard = Scoped::new({c}, {f});\n',None,False
                s.env[-1][cl.args[0].e.v]=(t,'mref',c)
                return f'let mut {c}_scope = Scoped::new({c}, {f});\nlet {c} = &mut *{c}_scope;\n',None,False
        # general form: the rest is a labelled block, then comes the action. It may use any name of the program, so what stands
        # between has names that a program cannot have.
        s.lab+=1;end=f'end_{s.lab}__';k=Frame(f"'defer_{s.lab}",len(s.looplabs),ret and s.fc.trylab is None);f=s.fc;fr=f.frames;f.frames=fr+(k,)
        s.push()
        # Of what stands behind this statement, only the action still comes after the rest. On a good end an `errdefer` does nothing.
        old=s.rests[-1];s.rests[-1]=[N('expr',e=e,line=q.line)] if q.k=='defer' else [];gs=s.spared
        if q.k=='errdefer': s.spared=gs|{m.v for m in walk([e]) if m.k=='name'}
        try: c,t=s.stmts(rest,f.ret if ret else x,ret,wrap)
        finally: f.frames=fr;s.rests[-1]=old;s.spared=gs
        s.pop();u=k.used
        act=s.stmt(st) if st is not None else s.block(e,UNIT)[0]
        lab=k.lab+': ' if u else '';fails=bool(f.fails)
        if not c.endswith('\n'): c+='\n'
        if q.k=='errdefer':
            # What the block hands over is taken out, so the action may still look at the empty rest.
            for z in set(re.findall(r'&mut (\w+)',act)): c=re.sub(r'\bOk\('+z+r'\)',f'Ok(std::mem::take(&mut {z}))',c)
        if not u&{'R','E','J'}:
            void=(f.ret==UNIT and not fails if ret else t in(UNIT,NEVER) and not wrap)
            if q.k=='errdefer':
                if void: return c,t,True
                act=f'if {end}.is_err() {{\n{act}\n}}'
            if void: return f'{lab}{{\n{c}}}{";" if u else ""}\n{act}\n',(NEVER if ret else t),True
            return f'let {end} = {lab}{{\n{c}}};\n{act}\n{end}\n',(NEVER if ret else t),True
        if 'J' in u and s.lst and {n for n,_ in s.lst[1]}&{m.v for m in walk([e]) if m.k=='name'}: s.warn('a deferred action reads the state of the loop, which continue has set',q.line)
        never=t==NEVER and not wrap and not ret
        ty=lambda a: '_' if a in u else 'std::convert::Infallible'
        h=f'let {end}: rt::Flow<{"std::convert::Infallible" if never else "_"}, {ty("R")}, {ty("E")}, {"rt::Jump" if "J" in u else ty("J")}> = {lab}'
        h+=f'{{\n{c}}};\n' if never else f'{{\nrt::Flow::Value({{\n{c}}})\n}};\n'
        err=act.rstrip()+'\n' if q.k=='errdefer' else ''
        if err: act=''
        arms=[]
        # The action may use names of the program, so what the arms bind has names that it cannot have.
        o='left'+end[3:]
        if err and not never and (wrap or ret and fails): arms.append(f'rt::Flow::Value({o}) => {{\nif {o}.is_err() {{\n{err}}}\n{o}\n}}')
        elif not never: arms.append('rt::Flow::Value(v) => v' if t!=UNIT or wrap or ret and (f.ret!=UNIT or fails) else 'rt::Flow::Value(()) => {}')
        if 'R' in u: q0=o if err and fails else 'v';z=s.retout(q0) if fr else 'return '+q0;arms.append(f'rt::Flow::Return({q0}) => '+(f'{{\nif {o}.is_err() {{\n{err}}}\n{z}\n}}' if err and fails else z))
        if 'E' in u: q0=o if err else 'e';z=f'Err({q0})' if wrap else s.errout(q0);arms.append(f'rt::Flow::Fail({q0}) => '+(f'{{\n{err}{z}\n}}' if err else z))
        if 'J' in u:
            z=N('break',e=None,line=q.line);arms+=['rt::Flow::Loop(rt::Jump::Break) => '+(s.x_break(z,None).c if any(m.k=='break' for m in walk(rest)) else 'unreachable!()'),'rt::Flow::Loop(rt::Jump::Continue) => '+s.x_continue(N('continue',args=[],line=q.line),None).c]
        return h+act+f'\nmatch {end} {{\n'+',\n'.join(arms)+',\n}\n',(NEVER if ret else t),True
    def errty(s):
        f=s.fc.tryerr if s.fc.trylab is not None else s.fc.fails
        if isinstance(f,Sink): return f': Result<_, {s.later(f,None,None,"t")}>'
        return f': Result<_, {s.ty(f) if f[0]!="anyerr" else "AnyError"}>' if f else ''
    def itered(s,t):
        """What an iterator type of std yields."""
        i=next((i for i in s.w.stdimpl.get('std.Iter',[]) if i.forty[0]=='path' and i.forty[1].split('.')[-1]==t[1].split('.')[-1]),None)
        return s.w.norm(i.tr[2][0]) if i else None
    def fname(s,f):
        if CONF.std:
            r=s.ex(N('call',f=f,targs=[],args=[N('arg',mode='move',name=None,e=R('v',None))],line=getattr(f,'line',0)))  # _fname
            if r.c.endswith('(v)'): return r.c[:-3]
        p=s.path(f)
        if p: 
            c='.'.join(p)
            if len(p)==2 and tuple(p) in s.w.meth and s.w.meth[tuple(p)].user: return f'{p[0]}::{rn(p[1])}'
            return STDNAME.get(c,s.w.rpath(c))
        return f.v if f.k=='name' else s.ex(f).c
    # ------- statements
    def elemk(s,t): return 'place' if s.cp(t) else 'ref'
    def forpat(s,p,et):
        if et and s.cp(et):
            c=s.pat(p,et,'place');return ('_' if c=='_' else '&'+c),'place'
        return s.pat(p,et,'ref'),'ref'
    def rng(s,e,vt=None):
        if vt is not None:   # `for i: u32 in 0..64`
            a,b=s.rv(s.ex(e.a,vt)),s.rv(s.ex(e.b,vt))
            if a.t and a.t[0]=='int' or a.lit and not re.search(r'[iu]\d+$',a.c): a=R(f'{a.c}{vt[1]}',vt)
            return f'{s.par(a,41)}{"..=" if e.inc else ".."}{s.par(b,41)}',vt
        a=s.ex(e.a,None);b=s.ex(e.b,a.t if a.t and a.t[0]!='int' else None)
        if a.t and a.t[0]=='int' and b.t: a=s.ex(e.a,b.t)
        a,b=s.rv(a),s.rv(b);t=b.t if b.t and b.t[0]!='int' else a.t
        if t and t[0]=='int': t=U64;a=R(a.c+'u64',U64)
        return f'{s.par(a,41)}{"..=" if e.inc else ".."}{s.par(b,41)}',t
    def stmt(s,q):
        c=s.stmt0(q)
        m=re.match(r'^([\w.]+)\[(\1\.len\(\) - 1)\](\.\w+[\w.]*\(.*;)$',c,re.S)
        return f'let last = {m.group(2)};\n{m.group(1)}[last]{m.group(3)}' if m else c
    def stmt0(s,q):
        s.lastt=None
        k=q.k
        if k=='expr':
            r=s.ex(q.e,UNIT if q.e.k in('if','match','blk','catch','loop') else None)
            # What a callback fails with passes through a call that stands alone, as it does behind `let`.
            if q.e.k=='call' and r.fal not in(None,NOERR): r=s.x_q(N('q',e=N('done',r=r,line=q.e.line),line=q.e.line),None)
            s.lastt=r.t
            c=r.c
            if c=='()': return ''
            if q.e.k in('if','match','blk','provide','loop') or c.startswith('if let Err('): return c+(';' if q.e.k=='match' and r.t not in(UNIT,NEVER) else '')
            return c+';'
        if k=='let': return s.let(q)
        if k=='assign': return s.assign(q)
        if k=='while':
            s.push();sv=s.inb;s.inb=[N('expr',e=N('blk',b=q.body,line=q.line))];tk=s.took;s.took=[];c=s.cond(q.c);s.inb=sv;own=''.join(s.took);s.took=tk;s.depth+=1;pre,(b,_)=s.inloop(lambda:s.block(q.body,UNIT));b=s.begun(b,own) if own else b;s.depth-=1;s.pop();return f'{pre}loop {{\nif !({c}) {{\nbreak;\n}}\n{b[1:]}' if not s.fc.const and still(q.c,q.body) else f'{pre}loop {b}' if c=='true' and own_break(pre,b) else f'{pre}while {c} {b}'
        if k=='for' and q.els is not None: return s.forelse(q,UNIT).c
        if k=='for':
            s.push()
            if q.e.k=='rng':
                vt=s.w.norm(q.vty) if getattr(q,'vty',None) else None;it,t=s.rng(q.e,vt if vt and vt[0]=='path' and vt[1] in INTS else None);p=s.pat(q.pat,t,'place')
            else:
                r=s.ex(q.e);et=s.elem(r.t);rc=s.par(r,95)
                vt=s.w.norm(q.vty) if getattr(q,'vty',None) else None
                if vt is not None and et is not None and vt!=et and et!=('view',vt): s.warn(f'the items of a loop are {et}, not {vt}',q.line)
                if vt is not None and et is None: et=vt
                if q.mode=='move': p=s.pat(q.pat,et,'place');it=r.c
                elif q.mode=='mut': s.mark(r);p=s.pat(q.pat,et,'mref');it=rc+'.iter_mut()'
                elif r.t and r.t[0]=='path' and s.itered(r.t): p=s.pat(q.pat,s.itered(r.t),'place');it=r.c
                elif r.t and r.t[0]=='path' and r.t[1] not in('Vec','Bytes'): p=s.pat(q.pat,None,'place');it=r.c;s.warn(f'for over {r.t}',q.line)
                else:
                    p,_=s.forpat(q.pat,et);it=rc+'.iter()'+('.copied()' if et==STR and re.match(r'(rt::(\w+::)*)?[A-Z][A-Z0-9_]*$',rc) else '')
            s.depth+=1
            for v in s.env[-1].values():
                if hasattr(v,'dep'): v.dep=s.depth
            s.inner_names();pre,(b,_)=s.inloop(lambda:s.block(q.body,UNIT));s.depth-=1;s.pop()
            if s.fc.const and q.e.k=='rng':
                n=re.sub('\u27e6.*\u27e7','',p);n='i' if n=='_' else n;lo,hi=re.match(r'(.*?)\.\.=?(.*)$',it,re.S).groups()
                return f'let mut {n}_next__: {s.ty(t)} = {lo};\n{pre}while {n}_next__ {"<=" if q.e.inc else "<"} {hi} {{\nlet {p} = {n}_next__;\n{n}_next__ += 1;\n{b[1:]}'
            if s.fc.const and et and s.cp(et) and it.endswith('.iter()'):
                xs=it[:-7];n=re.sub('\u27e6.*\u27e7|^&','',p);n='i' if n=='_' else n
                return f'let mut {n}_at__ = 0;\n{pre}while {n}_at__ < {xs}.len() {{\nlet {p[1:] if p.startswith("&") else p} = {xs}[{n}_at__];\n{n}_at__ += 1;\n{b[1:]}'
            return f'{pre}for {p} in {it} {b}'
        if k=='assert':
            if getattr(q,'msg',None) is not None: s.warn('the message of an assert',q.line)
            if q.e.k=='bin' and q.e.op=='==' and not hasq([]):
                r=s.ex(q.e.a);b=s.ex(q.e.b,r.t)
                if r.t==STR and (r.k in('val','ref') or r.k=='place') and b.t==STR:
                    d=lambda z:z.c if z.lit else f'AsRef::<str>::as_ref(&{z.c})' if z.k=='ref' and re.match(r'^\w+$',z.c) else '&*'+s.par(z,90)
                    return f'assert_eq!({d(r)}, {d(b)});'
                if s.fc.const: return f'assert!({s.rv(r).c} == {s.rv(b).c});'
                if r.t and r.t[0]=='path' and r.t[1] in INTS and b.t==r.t and not b.lit is None: return f'assert_eq!({s.rv(r).c}, {s.rv(b).c});'
            c=s.conj(q.e)
            return 'assert!('+(s.conjval(c).c if any(z[1] for z in c) else ' && '.join(s.wrapor(z[0]) for z in c))+');'
        if k in('defer','errdefer'): s.warn('stray defer',q.line);return 'todo_defer!();'
        s.warn(f'stmt {k}',q.line);return f'todo_{k}!();'
    def let(s,q):
        if q.pat.k=='pvar' and len(q.pat.name)==1 and q.pat.args is None and q.pat.fields is None and q.pat.name[0] not in s.w.variants: q.pat=N('pbind',name=q.pat.name[0])
        t=s.w.norm(q.ty) if q.ty else None
        if t is None and q.pat.k=='pbind':
            o=q.e.f if q.e.k=='call' else q.e  # `Option<u32>.None`: the only word on the type may be here
            if o.k=='dot' and o.name in('Some','None') and o.e.k=='name' and o.e.v=='Option' and getattr(o.e,'targs',None): t=s.w.norm(P('Option',o.e.targs[0]))
        if q.e.k=='coal' and q.pat.k=='pbind' and q.pat.name in moved(getattr(s,'rest',None) or []) and rootname(q.e.a) and not any(m.k=='name' and m.v==rootname(q.e.a) for m in walk(s.rest)): q.e.own=True
        h=s.choice(q,t) if q.pat.k=='pbind' and q.e.k in('if','match') and not(t and (t[0]!='path' or s.cp(t))) else None
        if h:
            s.holds=False;r=s.ex(q.e,h);own=s.holds;s.holds=False;s.bind(q.pat.name,h[1],'ref')
            return (f'let {h.own};\n' if own else '')+f'let {rn(q.pat.name)}{": &str" if h[1]==STR else ": &"+s.ty(h[1])} = {r.c};'
        s.coal=False
        if q.e.k=='coal' and q.pat.k=='pbind' and q.pat.name!='_' and not getattr(q.e,'own',False) and q.pat.name not in s.mutn: q.e.hold=q.pat.name.strip('_')+'_own__'
        r=s.ex(q.e,t);coal=s.coal;s.coal=False
        if coal:
            s.bind(q.pat.name,r.t,'ref');return f'let {q.e.hold};\nlet {rn(q.pat.name)}{": &str" if r.t==STR else ""} = {r.c};'
        if r.fal not in(None,NOERR) and q.e.k=='call' and q.els is None: r=s.x_q(N('q',e=N('done',r=r,line=q.e.line),line=q.e.line),t)  # the error of a closure goes on through the call
        if (t==STR or t is None and r.t in(STR,('view',STR)) and re.search(r'\bStr::(from|new|lit)\(',r.c)) and q.e.k in('if','match','try') and r.t is not None and r.t[0]!='never': r=R(r.c,STR,'val',r.p,r.fal)
        if getattr(r,'reb',False): r=R('&*'+s.par(r,90),r.t,'val',90)
        if q.els is not None or getattr(q,'checked',False):
            mv=q.e.k=='mode' or (r.k=='place' and r.name and bool(pnames(q.pat)&moved(getattr(s,'rest',[]))))
            sc,bk=not mv and patbinds(q.pat,s.w) and s.lent(q.e,r,[q.pat],getattr(s,'rest',[])) or s.scrut(r,patbinds(q.pat,s.w),move=mv)
            sc,bk=s.apart(r,[q.pat],sc,bk);hold=''
            if bk=='taken' and r.k=='val': s.lab+=1;hold=f'let mut whole_{s.lab}__ = {sc[5:]};\n';sc=f'&mut whole_{s.lab}__'
            if getattr(q,'checked',False): b='{ panic!("pattern assertion failed") }'
            else: b,_=s.block(q.els,UNIT)
            if sc.endswith('}'): sc='('+sc+')'
            tk=s.took;s.took=[];p=s.pat(q.pat,r.t,bk);pre=''.join(s.took).rstrip();s.took=tk
            return f'{hold}let {p} = {sc} else {b};'+('\n'+pre if pre else '')
        if t and (t[0]=='slice' or t[0]!='view' and t!=STR and not(r.t and r.t[0]=='view')): rt=t
        else: rt=r.t if r.t and r.t[0]!='int' else t
        if rt and rt[0]=='view' and not(t and t[0]=='view') and q.pat.k=='pbind' and rt[1] and rt[1][0]!='slice' and not s.cp(rt[1]): q0=r.root or r.name;r=R(r.c,rt[1],'ref',r.p,r.fal,lit=r.lit);r.root=q0;rt=rt[1]
        if q.pat.k!='pbind':
            own=r.k=='val' or (r.k=='place' and (r.name or s.cp(rt)))
            if s.cp(rt): r=s.rv(r)
            c=r.c if own or r.k!='place' else '&'+s.par(r,90)
            plain=t and t[0]=='tup' and all(z[0]=='path' and (z[1] in INTS|{'bool','Bytes'} or z[1]=='Vec' and z[2][0][0]=='path' and z[2][0][1] in INTS) for z in t[1])
            return f'let {s.pat(q.pat,rt,"place" if own or s.cp(rt) else "ref")}{": "+s.ty(t) if plain else ""} = {c};'
        n=q.pat.name;ann='';c=r.c;k='place'
        if not rt and q.e.k=='list' and not q.e.es:
            # An unannotated empty vector may get its element type from a later push.
            for m in walk(getattr(s,'rest',None) or []):
                if m.k=='call' and m.f.k=='dot' and m.f.e.k=='name' and m.f.e.v==n and m.f.name=='push' and len(m.args)==1:
                    a=m.args[0].e
                    if a.k=='call' and a.f.k=='name' and (fn:=s.w.fn.get(a.f.v)) and fn.ret:
                        rt=P('Vec',s.w.norm(fn.ret))
                    break
        if t and t[0]=='view':
            c=s.borrow(r,t) if r.t else r.c;s.bind(n,t[1],'ref');return f'let {"mut " if n in s.mutn else ""}{rn(n)} = {c};' if n!='_' else f'let _ = {c};'
        if t and t[0]=='slice':
            if t==('slice',U8) and r.t==STR and r.k=='val' and not r.lit and not r.c.rstrip('}\n ').endswith('.as_bytes()'): return f'let {n}_text__ = {r.c};\n'+(s.bind(n,t,'place'),f'let {rn(n)} = {n}_text__.as_bytes();')[1]
            c=s.borrow(r,t);k='mref' if r.k=='mref' else 'place'
            if re.match(r'^&(mut )?[\w.]+$',c) and not(r.t and r.t[0]=='arr') and n!='_': c+='[..]'
            if r.t and r.t[0]=='arr' or r.c.startswith('b"') or q.e.k in('if','match') and 'b"' in r.c: ann=': '+s.ty(t)  # arms of other lengths
        elif rt and rt[0]=='slice':
            k=r.k if r.k=='mref' else 'place'
            if re.match(r'^&[\w.]+$',c): c+='[..]'
        elif rt==STR:
            if n in s.mutn: c=s.own(r,STR)
            elif r.lit and t: c=s.own(r,STR)
            elif r.k not in('ref','mref') and r.lit and q.e.k in('if','match','blk') and ('Str::' in r.c or 'rt::text(' in r.c): pass
            elif q.e.k in('if','match','catch','blk') and('Str::from(' in c or 'Str::lit(' in c): k='place'  # the branches made it their own
            elif r.k in('ref','mref') or r.lit: k='ref'
            elif r.k=='place' and not r.name: c='&'+s.par(r,90);k='ref'
        elif rt and s.cp(rt): c=s.rv(r).c
        elif rt is not None:
            nx=s.rest[0] if getattr(s,'rest',None) else None
            if r.k=='mref' and q.e.k=='mode' and q.e.m=='move' and nx is not None and nx.k=='assign' and nx.op=='=' and nx.l.k=='name' and rootname(q.e.e)==nx.l.v and q.e.e.k=='name':
                nx.eaten=True;s.eat_log.append(nx);q2=s.ex(nx.r,rt);s.bind(n,rt,'place');return f'let {rn(n)} = std::mem::replace({r.c}, {s.own(q2,rt)});'
            nx=s.rest[0] if getattr(s,'rest',None) else None
            if r.k=='mref' and r.name and q.e.k=='mode' and q.e.m=='move' and nx is not None and nx.k=='assign' and nx.op=='=' and nx.l.k=='name' and nx.l.v==r.name and not any(m.k=='name' and m.v==q.pat.name for m in walk([nx.r])):
                nx.eaten=True;s.eat_log.append(nx);q2=s.ex(nx.r,rt);c=f'std::mem::replace({r.c}, {s.own(q2,rt)})';k='place'   # `let old = move out; out = new`
            elif r.k=='place' and r.name is None:
                if nx is not None and nx.k=='assign' and nx.op=='=' and nx.l.k!='name' and rootname(nx.l)!=q.pat.name and not any(m.k=='name' and m.v==q.pat.name for m in walk([nx.r])) and s.ex(nx.l).c==r.c:
                    nx.eaten=True;s.eat_log.append(nx);s.mark(r);q2=s.ex(nx.r,rt);c=f'std::mem::replace(&mut {r.c}, {s.own(q2,rt)})'
                elif any(m.k=='call' and m.f.k=='dot' and m.f.e.k=='name' and m.f.e.v==n and m.f.name in GROWS for m in walk(getattr(s,'rest',None) or [])): pass  # it changes, so it is a part that was moved out
                elif n in s.mutn and r.root and (s.find(r.root) or (0,0))[1]=='place' and not r.c.endswith(']'): c=r.c  # a field moves out of a variable of the function
                elif n in s.mutn and not(q.e.k=='mode' and q.e.m=='move'): c=s.own(r,rt)
                elif not(q.e.k=='mode' and q.e.m=='move'): c='&'+s.par(r,90);k='ref'
            elif r.k in('ref','mref'): k=r.k
            if t and r.t and r.t[0]=='arr' and t[0]=='path' and t[1]=='Vec': c=s.own(r,t);k='place'
        if t and not ann and (q.e.k in('int','float','char','var','list','try','un') or r.lit) and k=='place' and not(q.e.k=='int' and q.e.suf) and t!=STR:
            ann=': '+s.ty(t)
        if t and not ann and t[0]=='path' and t[1] in INTS and k=='place' and q.e.k not in('call','dot','name','index'): ann=': '+t[1]
        if q.e.k=='int' and not t and not q.e.suf: rt=s.laterint(n);ann=': '+rt[1]
        rest=getattr(s,'rest',None)
        if rt and rt[0]=='view' and rt[1]==STR and k=='ref': rt=STR
        if k=='ref' and rest and (r.root or r.name) and rt and not s.cp(rt) and rt[0]!='slice' and s.conflict({n},r.root or r.name,rest):
          if r.k=='place' and c=='&'+s.par(r,90) and s.heaped(q.e) and s.steady(q.e,r.root or r.name,rest): c=s.held(r,q.e,r.root or r.name,rest)
          else:
            c=s.own(R(c,rt,'ref',90 if c.startswith('&') else 100),rt);c=re.sub(r'^\(&(.*)\)\.(clone|to_string)\(\)$',r'\1.\2()',c,flags=re.S);k='place'
        if t and not ann and k=='place' and t[0] not in('view','fn') and n!='_' and not s.w.borrows(t) and not(r.t and r.t[0]=='view'): ann=': '+s.ty(t)
        if t and not ann and t[0]=='path' and t[1]=='Option' and t[2][0] and t[2][0][0]=='slice' and n!='_': ann=': '+s.ty(t)
        if not t and not ann and k=='place' and n!='_' and (rt or r.t==('int',)):
            if r.t==('int',):
                neg=any(m.k=='un' and m.op=='-' for m in walk([q.e]));was=rt;rt=s.laterint(n)
                if neg and rt==U64: rt=P('i64')
                m=list(walk(getattr(s,'rest',None) or []));at=sum(q0.k=='name' and q0.v==n for q0 in m);to=sum(q0.k=='dot' and q0.name[:3]=='to_' and q0.e.k=='name' and q0.e.v==n for q0 in m)
                if rt in(U64,P('i64')) and at>to: rt=was   # its uses say more than the default: Rust takes the type from them, and numfb.py finds those that end as `i32`
                else: ann=': '+rt[1]
            elif LOOSE.search(c) and numbers(rt): ann=': '+s.ty(rt)
        if k=='ref' or rt and rt[0]=='slice': s.viewof[rn(n)]=r.root or r.name
        i=s.bind(n,rt,k);mk=f'\u27e6{i}\u27e7' if k=='place' and n!='_' else ''
        if rt==UNIT and n=='_' and r.k!='stmt': return f'{c};' if r.fal is None and '?' in c else f'let _ = {c};'
        return f'let {mk}{rn(n)}{ann} = {c};'
    def laterint(s,n):
        def of(e):
            if not isinstance(e,N): return
            if e.k=='bin' and e.op in('|','&','^','+','-','*','/','%'): yield from of(e.a);yield from of(e.b)
            elif e.k=='bin' and e.op in('<<','>>'): yield from of(e.a)
            elif e.k=='int' and e.suf in INTS: yield e.suf
            elif e.k=='call' and e.f.k=='dot' and e.f.name[:3]=='to_' and e.f.name[3:] in INTS: yield e.f.name[3:]
        ts={t for m in walk(getattr(s,'rest',None) or []) if m.k=='assign' and m.l.k=='name' and m.l.v==n for t in of(m.r)}
        return P(ts.pop()) if len(ts)==1 else U64
    leaves=None;level=0;coal=False
    def inner(s,e,x): return x[1] if isinstance(x,Hold) and e.k not in('if','match','blk') else x
    def leaf(s,e,r):
        if s.leaves is not None and e.k not in('if','match','blk') and r.t and r.t[0]!='never': s.leaves.append((r,s.fresh(r,s.level)))
    def fresh(s,r,n):
        """Whether only this way of a choice has the value: made here, or a name of its own. The names outside are those of the first `n` levels."""
        if r.t is None or r.t[0]=='view' or r.lit and r.t==STR: return False
        o=r.root or r.name
        return r.k=='val' or r.k=='place' and o is not None and not any(o in v for v in s.env[:n])
    def kept(s,r,x):
        """one way of a choice of views"""
        if s.fresh(r,x.env):
            s.holds=True;return f'{x.own} = {s.own(r,x[1])};\n'+(f'&*{x.own}' if x[1]==STR else '&'+x.own)
        return s.borrow(r,x)
    def choice(s,q,t):
        """`let x = if c { a.name } else { made(b) }` looks at `a.name` and copies nothing: the type of that view, or None."""
        n=q.pat.name;rest=getattr(s,'rest',None) or []
        if n=='_' or n in s.mutn or n in moved(rest) or s.tests: return None
        sv=s.leaves,s.level,set(s.done),s.lab,len(s.msgs),set(s.muts);s.leaves=[];s.level=len(s.env);s.ex(q.e,t);L=[r for r,_ in s.leaves];V=[r for r,z in s.leaves if not z];s.leaves,s.level,s.done,s.lab,k,s.muts=sv;del s.msgs[k:]
        def bare(t): return t[1] if t[0]=='view' else t
        ts={repr(bare(r.t)) for r in L if not(r.t[0]=='slice' and t==STR)}
        if not L or len(ts)!=1: return None
        T=bare(L[0].t)
        if s.cp(T) or T[0]!='path' or T[1] in('Option','Result') or SIMD.match(T[1]): return None
        if not V or len(V)<len(L) and s.owned(n,rest): return None
        for r in V:
            root=r.root or r.name
            if root and s.conflict({n},root,rest): return None
        h=Hold(('view',T));h.own=n.strip('_')+'_own__';h.env=len(s.env);return h
    def owned(s,n,rest):
        """Whether something keeps the value of `n`."""
        me=lambda e: isinstance(e,N) and (e.k=='name' and e.v==n)
        def tail(b): return b is not None and b.stmts and b.stmts[-1].k=='expr' and me(b.stmts[-1].e)
        if rest and rest[-1].k=='expr' and me(rest[-1].e): return True
        for m in walk(rest):
            if m.k=='assign' and me(m.r) or m.k in('let','return','fail') and me(getattr(m,'e',None)): return True
            if m.k=='lit' and any(me(v) or v is None and f==n for f,v,*_ in m.fields): return True
            if m.k=='var' and (any(me(a.e) for a in m.args or []) or any(me(v) or v is None and f==n for f,v,*_ in m.fields or [])): return True
            if m.k=='call' and any(me(a.e) for a in m.args) and (m.f.k=='dot' and (m.f.name in('push','insert','set','fill','put','one') or m.f.name[:1].isupper()) or m.f.k in('name','var') and getattr(m.f,'v','x')[:1].isupper()): return True
            if m.k=='if' and (tail(m.b) or m.els is not None and m.els.k=='blk' and tail(m.els.b)) or m.k=='match' and any(me(a.body) or a.body.k=='blk' and tail(a.body.b) for a in m.arms) or m.k in('list','tuple') and any(me(v) for v in getattr(m,'es',None) or []): return True
        return False
    def outlives(s,n,root,rest):
        """Whether `n`, borrowed from `root`, is read in or after a statement that changes `root`."""
        for i,q in enumerate(rest):
            if root in mutnames([q]): return any(m.k=='name' and m.v==n for m in walk(rest[i:]))
        return False
    def assign(s,q):
        c=s.assign0(q)
        m=re.match(r'^(\(?\*?[\w.]+\)?)\[(.*?) as usize\](\.[\w.\[\]]+)? ([-+*/|&^]?=) (.*);$',c,re.S)
        if not m: m=re.match(r'^([\w.]+)\[([^\[\]]*)\](\.[\w.\[\]]+) ([-+*/|&^]?=) (.*);$',c,re.S)
        if not m: m=re.match(r'^([\w.]+)\[([^\[\]]*)\]() ([-+*/|&^]?=) (.*);$',c,re.S)
        if m and re.search(r'(?<![\w.])'+re.escape(m.group(1))+r'(?!\w)',m.group(2)):
            ix=m.group(2)+(' as usize' if ' as usize] ' in c or ' as usize].' in c else '')
            s.lab+=1;at=f'at_{s.lab}__';return f'let {at} = {ix};\n{m.group(1)}[{at}]{m.group(3) or ""} {m.group(4)} {m.group(5)};'
        return c
    def assign0(s,q):
        ix=q.l
        while ix.k in('dot','paren'): ix=ix.e
        if ix.k=='index' and getattr(ix,'i0',None) is not None and s.find(ix.i.v) is None: ix.i=ix.i0  # as it was before another pass
        if ix.k=='index' and ix.i.k not in('int','name'):
            reads={n.v for n in walk([ix.i]) if n.k=='name'}
            if mutnames([ix.i])-{None} or (mutnames([q.r])-{None})&reads:
                s.lab+=1;t=f'at_{s.lab}__';i=s.rv(s.ex(ix.i,U64));s.bind(t,U64,'place',t);ix.i0=ix.i;ix.i=N('name',v=t,line=ix.line)
                return f'let {t} = {i.c};\n'+s.assign0(q)
        l=s.ex(q.l)
        lt=l.t;s.mark(l)
        lc=('*'+l.c) if l.k=='mref' or l.k=='ref' else l.c
        if l.t and l.t[0]=='slice' and l.k=='mref' and q.op=='=': lc=l.c
        if q.op=='=':
            r=s.ex(q.r,lt)
            if l.name and lt is None: 
                for e in s.env:
                    if l.name in e: e[l.name]=(r.t,e[l.name][1],e[l.name][2])
            c=s.own(r,lt) if lt else r.c
            if l.k=='ref' and lt and not s.cp(lt): lc=l.c;c=s.borrow(r,lt)
            if lt==BOOL or lt and r.c.startswith('{'): pass
            return f'{lc} = {c};'
        op=q.op[:-1]
        if lt and lt[0]=='path' and SIMD.match(lt[1]):
            if op in('<<','>>'): return f'{lc} = {s.laneshift(op,R(lc,lt,"place",90),s.rv(s.ex(q.r,None)),N("bin",op=op,a=q.l,b=q.r,line=q.line)).c};'
            if op in('+','-','*','/','%') and lt[1][0]!='M' and not s.wrap(): s.warn(f'{op} of {lt[1]} stops at an overflow of a lane',q.line);return 'todo_simd!();'
        r=s.rv(s.ex(q.r,lt if op not in('<<','>>') else None))
        if s.wrap() and op in('<<','>>') and not r.lit and not safeshift(q.r) and lt and lt[1] in INTS:
            base='('+lc+')' if lc.startswith('*') else lc
            return f'{lc} = {base}.wrapping_{"shl" if op=="<<" else "shr"}({s.cast(r,"u32").c});'
        if s.wrap() and op in('+','-','*') and lt and lt[0]=='path' and lt[1] in INTS:
            mt={'+':'wrapping_add','-':'wrapping_sub','*':'wrapping_mul'}[op]
            base='('+lc+')' if lc.startswith('*') else lc
            return f'{lc} = {base}.{mt}({r.c});'
        return f'{lc} {q.op} {r.c};'
    # ------- items
    def attrs(s,it):
        o='';inl={'inline':'#[inline]','cold':'#[cold]'}
        for a,v in it.attrs:
            if a=='inline': o+={'':'#[inline]','always':'#[inline(always)]','never':'#[inline(never)]'}.get(v,'#[inline]')+'\n'
            elif a=='cold': o+='#[cold]\n'
        if not o and it.k=='fn' and CONF.outline and CONF.outline.fullmatch(it.name): o='#[inline(never)]\n'
        if o=='#[inline]\n' and it.k=='fn' and CONF.expand and CONF.expand.fullmatch(it.name): o='#[inline(always)]\n'
        if it.k=='fn' and CONF.inline and CONF.inline.fullmatch(it.name) and not all_tests(it): o='#[inline(always)]\n'
        return o
    implt=None  # the lifetime of the `impl` around a method that takes a type with a view by value and answers what it views
    def life(s,f):
        """lifetime plan: set of param names carrying 'a, and whether the result needs it"""
        if not s.w.borrows(f.ret): return set(),None
        refs=[p for p in f.params if s.w.norm(p.ty) and s.w.norm(p.ty)[0]!='fn' and (p.mode=='mut' or s.w.borrows(p.ty) or (p.mode=='' and not s.cp(s.w.norm(p.ty))))]
        if len(refs)==1: return set(),None
        if f.frm is not None:
            names={x.split('.')[0] for x in f.frm}
            return names,"'a"
        c=[p for p in refs if p.mode!='mut' ]
        if not refs: return set(),"'static"
        return {p.name for p in (c or refs)},"'a"
    def gen1(s,g,b):
        bs=[{'Portable':'Send','Shareable':'Sync','Copy':'Copy','Eq':'PartialEq','Ord':'Ord','Clone':'Clone','Show':'std::fmt::Display','Hash':'rt::Hash','Discard':'','Storable':'','Default':'Default','SipHash':'SipHash'}.get(q[1],s.bound(q)) for q in map(s.w.norm,b)]
        bs=[z for z in bs if z];return g+(': '+' + '.join(bs) if bs else '')
    def fn(s,f,selfty=None,intrait=False,vis='pub ',pre=()):
        if getattr(f,'body',None) is not None: s.mainlays=set() if not CONF.std and f.name.split('.')[-1]=='main' and f.name in('main',CONF.ns+'.main') else None
        if vis=='pub ': vis=s.vis(f)
        s.w.gencopy=frozenset(g for g,b in f.gen if any(s.w.norm(q)[1]=='Copy' for q in b))|frozenset(getattr(s,'implcopy',()))
        s.scoped=frozenset();s.mutn=mutnames([f.body]) if f.body else set()
        s.viewof={};s.curfn=f if f.body else None;s.env=[{}];fc=Ctx();fc.wrap=any(a=='overflow' and v=='wrap' for a,v in f.attrs);fc.trylab=None;fc.tryerr=None;fc.const=getattr(f,'constfn',False)
        fl=[s.w.norm(t) for t in f.fails]
        fc.fails=mkun(fl) if fl else None
        fc.ret=s.w.norm(f.ret);s.fc=fc;s.loopx=[];s.loopt=[]
        for a,b,k,c in pre: s.bind(a,b,k,c)
        names,lt=s.life(f)
        if s.implt: names,lt=set(),s.implt
        gens=[]
        if names: gens.append("'a")
        gens+=[v for v in errvars(f) if not any(g[0]==v for g in f.gen)]
        for g,b in f.gen:
            gens.append(s.gen1(g,b))
        ps=[]
        for i,p in enumerate(f.params):
            t=s.w.norm(p.ty);L="'a" if p.name in names else None
            if t[0]=='fn': k='fn'
            elif p.mode=='mut': k='mref'
            elif p.mode=='move': k='place'
            elif t[0]=='slice': k='place'
            elif not vis and i==0 and not p.mode and t==selfty and f.name.split('.')[-1] not in s.notself: k='ref'
            elif t[0]=='view': k='ref';t=t[1]
            else: k='place' if s.cp(t) else 'ref'
            isself=i==0 and selfty is not None and t==selfty and f.name.split('.')[-1] not in s.notself
            if isself:
                s.bind(p.name,t,k,'self')
                b=lambda m:'&'+(L+' ' if L else '')+m+'self'
                ps.append(b('mut ') if p.mode=='mut' else (f'\u27e6{s.bid}\u27e7self' if p.mode=='move' or (s.cp(t) and vis) else b('')))
            else:
                i=s.bind(p.name,t,k)
                o1=k=='fn' and bool(vis) and once(f,p.name);ps.append((f'\u27e6{i}\u27e7' if k in('place','fn') and not o1 else '')+rn(p.name)+': '+s.pty('once' if o1 else p.mode,p.ty,L))
        r=''
        rt=s.ty(f.ret,True,lt if lt else None)
        if fl: r=f' -> Result<{rt}, {s.ty(fc.fails) if fc.fails[0]!="anyerr" else "AnyError"}>'
        elif fc.ret!=UNIT: r=' -> '+rt
        n=rn(f.name.split('.')[-1])
        head=s.lead(f.com)+s.attrs(f)+f'{vis}{"const " if getattr(f,"constfn",False) else ""}fn {n}{"<"+", ".join(gens)+">" if gens else ""}({", ".join(ps)}){r}'
        intr=re.search(r"'(\w+)'\)\]$",f.link[1]) if isinstance(getattr(f,'link',None),tuple) and f.link[0]=='intrinsic' else None
        if f.body is None and intr and intr[1] in INTRINSICS: return head+' {\nrt::'+INTRINSICS[intr[1]]+'('+', '.join(rn(q.name) for q in f.params)+')\n}\n'
        if f.body is None: return head+';\n'
        pc=''.join(f'assert!({s.ex(p).c});\n' for p in f.pre)
        c,_=s.stmts(f.body.stmts,fc.ret,True,None);c+=s.lead(f.body.tail)
        me=s.w.rpath(f.full) if CONF.std and getattr(f,'full','').startswith('std.') else n
        if re.match(r'\s*(Ok\()?'+re.escape(me)+r'\([\w&*, ]*\)\)?;?\s*$',c): s.warn(f'{f.name} only calls itself',getattr(f,'line',0))
        bg=next((v for a,v in f.attrs if a=='budget'),None)
        if f.post:
            if fc.const: s.warn(f'ensures in a const fn: {f.name}',getattr(f,'line',0))
            else:
                rt0=r[4:] if r else '()';s.push();v,cnd=f.post;s.bind(v,fc.ret,'place' if s.cp(fc.ret) else 'ref')
                q=s.ex(cnd,BOOL).c;s.pop();chk=f'assert!({q});' if not fl else f'if let Ok({rn(v)}) = {"result__" if s.cp(fc.ret) else "&result__"} {{\nassert!({q});\n}}'
                # a closure only where the body leaves early: LLVM keeps it as a function of its own, with its captures in memory
                early=re.search(r'\breturn\b|\?',re.sub(r'(?m)//.*$','',c))
                c=(f'let result__ = (|| -> {rt0} {{\n{c}}})();\n' if early else f'let result__: {rt0} = {{\n{c}}};\n')+(f'let {rn(v)} = {"" if s.cp(fc.ret) else "&"}result__;\n' if not fl else '')+chk+'\nresult__\n'
        if os.environ.get('B2R_VERIFY_ALLOC_BUDGETS')=='1':
            from budget_policy import guard_record,BudgetError
            proof=guard_record(f,s.file,walk)
            if proof is not None:
                if fc.const: raise BudgetError('allocation budget cannot wrap a const Rust function')
                s.rewrite_records.append(proof)
                pc=proof['guard_code']+pc
        else:
            if bg and s.tests and 'max_heap_allocs' in bg: pc=f'let _budget = AllocBudget::new({re.search(r"max_heap_allocs\D*([0-9_]+)",bg).group(1)});\n'+pc
            steps=re.search(r'max_steps\D*([0-9_]+)',bg or '') if s.tests and not fc.const else None
            if steps: pc=f'let _steps = rt::steps::StepBudget::new({steps[1]});\n'+pc
            if bg and s.tests and 'max_heap_allocs' not in bg and not steps: s.warn(f'budget without a check: {f.name}: {bg}',getattr(f,'line',0))
        return head+' {\n'+pc+c+'}\n'
    def vis(s,it):
        """`priv` is open to the package. A name with neither word is public. std stays open: rules call what it keeps for itself."""
        return 'pub(crate) ' if getattr(it,'vis','')=='priv' and not CONF.std else 'pub '
    def typ(s,it):
        for at,v in it.attrs:
            if at=='derive' and re.search(r'\bcli \. (Command|Value)\b',v) and not s.w.derived(it.name.split('.')[-1]): s.warn(f'derive without its expansion: {it.name}',it.line);return f'todo_derive!("{it.name}");\n'
        # A derive without a rule here must have its expansion, or the type would lose a function without a word.
        made={o.tr[1].split('.')[-1] for its in [s.w.pkg[f][0] for f in s.w.pkg if f.startswith('expanded/')]+[v for f,v in s.w.std if f.startswith('std/expanded/')] for o in its if o.k=='impl' and s.w.norm(o.forty)[:2]==('path',it.name.split('.')[-1])}
        made|={m.rsplit('Of',1)[0] for m in made if m in s.w.renamed}
        own={o.name.split('.')[-1] for f in s.w.pkg if f.startswith('expanded/') for o in s.w.pkg[f][0] if o.k=='fn' and o.name.split('.')[:-1][-1:]==[it.name.split('.')[-1]]}
        if {'from_name','name','index','of','at','count','values'}<=own: made.add('Enum')
        for x in [x.strip() for a,v in it.attrs if a=='derive' for x in re.sub(r'\([^()]*\)','',v).replace(' ','').split(',')]:
            if x and x.split('.')[-1] not in {'Copy','Eq','Ord','Hash','Show','Debug','Default','Name','Ordinal'}|made: 
                s.warn(f'derive without a rule: {x} of {it.name}',it.line)
                if not CONF.std: return f'todo_derive!("{x} of {it.name}");\n'  # in std only what asks for it does not compile
        n=it.name.split('.')[-1];d=[];txt=' '.join(v for a,v in it.attrs if a=='derive').replace('std .','').replace(',',' ').split()
        if 'Copy' in txt: d+=['Clone','Copy']
        elif n in Emit.clones and n not in s.w.deep(): d.append('Clone')
        d.append('Debug')
        if n in EQ or 'Eq' in txt:
            d.append('PartialEq')
            if not s.hasf(P(n)): d.append('Eq')
        if 'Ord' in txt: d+=['PartialOrd','Ord']
        # Rust std Hash does not exist for floats. The field-wise Blood
        # rt::Hash implementation below remains present.
        if 'Hash' in txt and not s.hasf(P(n)): d.append('Hash')
        if 'Default' in txt:
            df=[getattr(f,'default',None) is not None for f in it.fields] if it.k=='struct' else [True,False]
            if it.k=='struct' and df and all(df) and not it.gen: s.defaults=n   # Default of the values that the fields are written with
            else:
                d.append('Default')
                if any(df): s.warn(f'derive of Default with values: {n}',it.line)
        lt="<'a" if n in s.w.lt else ''
        g=[x[0] for x in it.gen]
        gs='<'+', '.join((["'a"] if lt else [])+g)+'>' if lt or g else ''
        L="'a" if lt else None
        o=s.lead(it.com)+'#[derive('+', '.join(d)+')]\n'
        for a,v in it.attrs:
            if a=='repr':
                if v.replace(' ','')=='C,nopad': o+='#[repr(C)]\n';continue
                if v.replace(' ','') not in('C','transparent','u8','u16','u32','u64','i32'): s.warn(f'repr({v})',it.line)
                o+=f'#[repr({v.replace(" ","")})]\n'
            if a=='align':
                num=re.findall(r'\d+',str(v))  # a number is a pair of digits and suffix
                if len(num)!=1: s.warn(f'align({v})',it.line)
                else: o+=f'#[repr(align({num[0]}))]\n'
        if it.k=='struct':
            o+=f'{s.vis(it)}struct {n}{gs} {{\n'
            for f in it.fields:
                t=s.w.norm(f.ty)
                o+=s.lead(f.com)+f'{s.vis(f)}{rn(f.name)}: {chr(38)+chr(39)+"static str" if n in s.w.sstr and t==STR else f'std::rc::Rc<{s.ty(f.ty,True,L)}>' if f'{n}.{f.name}' in CONF.shared else s.ty(f.ty,True,L)},'
                if f.trail:
                    o+=' '+f.trail
                    for tk in s.toks[it.t0:it.t1]:
                        if tk.trail is f.trail: s.done.add(id(tk))
                o+='\n'
            o+=s.lead(it.tail)
        else:
            o+=f'{s.vis(it)}enum {n}{gs} {{\n'
            ty=lambda t: "&'static str" if n in s.w.sstr and s.w.norm(t)==STR else s.ty(t,True,L)
            for v in it.variants:
                o+=s.lead(v.com)+v.name
                if v.kind=='rec': o+=' { '+', '.join(f'{rn(a)}: {ty(t)}' for a,t in v.fields)+' }'
                elif v.kind!='unit': o+='('+', '.join(ty(t) for a,t in v.fields)+')'
                o+=','
                if v.trail:
                    o+=' '+v.trail
                    for tk in s.toks[it.t0:it.t1]:
                        if tk.trail is v.trail: s.done.add(id(tk))
                o+='\n'
        pad=f'const _: () = assert!(size_of::<{n}>() == '+' + '.join(f'size_of::<{s.ty(s.w.norm(f.ty),True,L)}>()' for f in it.fields)+', "no padding");\n' if any(a=='repr' and 'nopad' in v for a,v in it.attrs) else ''
        return o+'}\n'+pad+s.deepdrop(it,n)+(s.shown(it,n,gs) if 'Show' in txt else '')+(s.hashed(it,n,g) if 'Hash' in txt else '')
    def deepdrop(s,it,n):
        w=s.w;o=''
        if n in Emit.hollow:
            if it.k=='struct': c=n+' { '+', '.join(f'{rn(f.name)}: rt::deep::Hollow::hollow()' for f in it.fields)+' }'
            else:
                v=s.hollow_way(it);c=f'{n}::{v.name}'
                if v.kind=='rec': c+=' { '+', '.join(f'{rn(a)}: rt::deep::Hollow::hollow()' for a,_ in v.fields)+' }'
                elif v.kind!='unit': c+='('+', '.join('rt::deep::Hollow::hollow()' for _ in v.fields)+')'
            o+=f'impl rt::deep::Hollow for {n} {{\n#[inline]\nfn hollow() -> {n} {{\n{c}\n}}\n}}\n'
        if n not in w.deep(): return o
        def names(t): return any(w.reaches(x[1],n) for x in walkty(t) if x[0]=='path')
        def kids(c,t,d):
            """statements that take the children of type `n` out of the place `c`, and a test for one"""
            t=w.norm(t)
            if not names(t): return '',[]
            if t==P(n): s.need_hollow(t);return f'rt::deep::free_one(&mut {c}, todo);\n',['true']
            x=f'x{d}'
            if t[0]=='path' and t[1]=='Vec':
                if w.norm(t[2][0])==P(n): return f'rt::deep::free_list(&mut {c}, todo);\n',[f'!{c}.is_empty()']
                return f'for {x} in {c}.iter_mut() {{\n{kids("(*"+x+")",t[2][0],d+1)[0]}}}\n',[f'!{c}.is_empty()']
            if t[0]=='path' and t[1]=='Option': return f'if let Some({x}) = &mut {c} {{\n{kids("(*"+x+")",t[2][0],d+1)[0]}}}\n',[f'{c}.is_some()']
            if t[0]=='path' and t[1]=='Box': return kids(f'(*{c})',t[2][0],d)
            if t[0]=='tup':
                q=[kids(f'{c}.{i}',a,d) for i,a in enumerate(t[1])];return ''.join(a for a,_ in q),[z for _,b in q for z in b]
            y=w.struct.get(t[1]) if t[0]=='path' else None
            if y is not None:
                q=[kids(f'{c}.{rn(f.name)}',f.ty,d) for f in y.fields];return ''.join(a for a,_ in q),[z for _,b in q for z in b]
            y=w.enum.get(t[1]) if t[0]=='path' else None
            if y is not None: a,b=arms(y,d);return f'match &mut {c} {{\n{a}}}\n',['true']
            s.warn(f'a value of type {n} inside of {t}',it.line);return '',[]
        def arms(y,d):
            a=b='';m=y.name.split('.')[-1]
            for v in y.variants:
                q=[(f'y{d}_{i}',*kids(f'(*y{d}_{i})',t,d+1)) for i,(_,t) in enumerate(v.fields)]
                if not any(c for _,c,_ in q): continue
                ns=[x if c else '_' for x,c,_ in q];pt=f'{m}::{v.name}'+(' { '+', '.join(f'{rn(f)}: {x}' for (f,_),x in zip(v.fields,ns) if x!='_')+(', ..' if '_' in ns else '')+' }' if v.kind=='rec' else '('+', '.join(ns)+')')
                a+=f'{pt} => {{\n{"".join(c for _,c,_ in q)}}}\n';b+=f'{pt} => {" || ".join(z for _,_,t in q for z in t)},\n'
            return a+'_ => {}\n',b+'_ => false,\n'
        copy=''
        if n in Emit.clones:
            def shal(c,t):
                """a copy of the place `c` without the children"""
                t=w.norm(t)
                if not names(t): return f'{c}.clone()' if not s.cp(t) else c
                if t==P(n): return f'rt::deep::DeepCopy::bare(&{c})'
                if t[0]=='path' and t[1]=='Box': return f'Box::new({shal("(*"+c+")",t[2][0])})'
                if t[0]=='path' and t[1] in('Vec','Option'): return 'Vec::new()' if t[1]=='Vec' else 'None'
                if t[0]=='tup': return '('+', '.join(shal(f'{c}.{i}',a) for i,a in enumerate(t[1]))+')'
                y=w.struct.get(t[1])
                if y is not None: return f'{t[1]} {{ '+', '.join(f'{rn(f.name)}: {shal(c+"."+rn(f.name),f.ty)}' for f in y.fields)+' }'
                s.warn(f'a copy of {t} inside of {n}',it.line);return 'todo_copy!()'
            def pair(a,b,t,d):
                """statements that copy the children in the place `a` to the place `b`"""
                t=w.norm(t)
                if not names(t): return ''
                if t==P(n): return f'rt::deep::copy_one(&{a}, &mut {b}, todo);\n'
                if t[0]=='path' and t[1]=='Box': return pair(f'(*{a})',f'(*{b})',t[2][0],d)
                if t[0]=='path' and t[1]=='Vec' and w.norm(t[2][0])==P(n): return f'rt::deep::copy_list(&{a}, &mut {b}, todo);\n'
                if t[0]=='path' and t[1]=='Vec': return f'{b} = {a}.iter().map(|x| {shal("(*x)",t[2][0])}).collect();\nfor (a{d}, b{d}) in {a}.iter().zip(&mut {b}) {{\n{pair(f"(*a{d})",f"(*b{d})",t[2][0],d+1)}}}\n'
                if t[0]=='path' and t[1]=='Option': return f'if let Some(a{d}) = &{a} {{\nlet b{d} = {b}.insert({shal(f"(*a{d})",t[2][0])});\n{pair(f"(*a{d})",f"(*b{d})",t[2][0],d+1)}}}\n'
                if t[0]=='tup': return ''.join(pair(f'{a}.{i}',f'{b}.{i}',q,d) for i,q in enumerate(t[1]))
                y=w.struct.get(t[1])
                return ''.join(pair(f'{a}.{rn(f.name)}',f'{b}.{rn(f.name)}',f.ty,d) for f in y.fields) if y is not None else ''
            if it.k=='struct':
                bare='Self { '+', '.join(f'{rn(f.name)}: {shal("self."+rn(f.name),f.ty)}' for f in it.fields)+' }\n';ways=''.join(pair('self.'+rn(f.name),'to.'+rn(f.name),f.ty,0) for f in it.fields)
            else:
                bare=ways=''
                for v in it.variants:
                    fs=v.fields;shape=lambda q: f'{n}::{v.name}'+('' if v.kind=='unit' else ' { '+', '.join(f'{rn(a)}: {x}' for (a,_),x in zip(fs,q))+' }' if v.kind=='rec' else '('+', '.join(q)+')')
                    deep=[names(w.norm(t)) for _,t in fs];ns=[f'a{i}' if not(z and w.norm(t)[0]=='path' and w.norm(t)[1] in('Vec','Option')) else '_' for i,((_,t),z) in enumerate(zip(fs,deep))]
                    bare+=f'{shape(ns)} => {shape([shal(f"(*a{i})",t).replace(f"(*a{i})",f"a{i}",1) if shal(f"(*a{i})",t).startswith(f"(*a{i}).") else re.sub(r'^\((\*\w+)\)$',r'\1',shal(f"(*a{i})",t)) for i,(_,t) in enumerate(fs)])},\n'
                    if any(deep): ways+=f'({shape([f"a{i}" if z else "_" for i,z in enumerate(deep)])}, {shape([f"b{i}" if z else "_" for i,z in enumerate(deep)])}) => {{\n{"".join(pair(f"(*a{i})",f"(*b{i})",t,1) for i,((_,t),z) in enumerate(zip(fs,deep)) if z)}}}\n'
                bare=f'match self {{\n{bare}}}\n';ways=f'match (self, to) {{\n{ways}_ => {{}}\n}}\n'
            tidy=lambda c: re.sub(r'&\(\*(\w+)\)(?=[,)])',r'\1',re.sub(r'&mut \(\*(\w+)\)(?=[,)])',r'\1',re.sub(r'\(\*(\w+)\)(?=\.)',r'\1',c)))
            copy=f'impl rt::deep::DeepCopy for {n} {{\nfn bare(&self) -> {n} {{\n{tidy(bare)}}}\nfn copy_children<\'a>(&\'a self, to: &\'a mut {n}, todo: &mut Option<Vec<rt::deep::Pair<\'a, {n}>>>) {{\n{tidy(ways)}}}\n}}\nimpl Clone for {n} {{\n#[inline]\nfn clone(&self) -> {n} {{\nrt::deep::copy(self)\n}}\n}}\n'
        if it.k=='enum': a,b=arms(it,0);a=f'match self {{\n{a}}}\n';b=f'match self {{\n{b}}}\n'
        else: q=[kids('self.'+rn(f.name),f.ty,0) for f in it.fields];a=''.join(c for c,_ in q);b=' || '.join(z for _,t in q for z in t)+'\n'
        b=re.sub(r'\(\*(y\d+_\d+)\)\.',r'\1.',b);a=re.sub(r'&mut \(\*(\w+)\)(?=[,)])',r'\1',a)
        return o+f'impl rt::deep::Deep for {n} {{\n#[inline]\nfn has_children(&self) -> bool {{\n{b}}}\nfn unnest(&mut self, todo: &mut Option<Vec<{n}>>) {{\n{a}}}\n}}\nimpl Drop for {n} {{\n#[inline]\nfn drop(&mut self) {{\nif rt::deep::Deep::has_children(self) {{\nrt::deep::free(self);\n}}\n}}\n}}\n'+copy
    def hashed(s,it,n,g):
        """`@derive(Hash)` as the compiler expands it: `h = (h ^ part) * prime`, with the number of the variant first."""
        P0,B0='0x0000_0100_0000_01b3','0xcbf2_9ce4_8422_2325'
        def fold(ps,tag=None):
            h=B0
            for q in ([str(tag)] if tag is not None else [])+[f'rt::Hash::hash({p})' for p in ps]: h=f'({h}u64 ^ {q}).wrapping_mul({P0})' if h==B0 else f'({h} ^ {q}).wrapping_mul({P0})'
            return h if h!=B0 else B0+'u64'
        if it.k=='struct': b=fold(['&self.'+rn(f.name) for f in it.fields])+'\n'
        else:
            b='match self {\n'
            for i,v in enumerate(it.variants):
                ns=[f'v{j}' for j in range(len(v.fields))];p='' if v.kind=='unit' else ' { '+', '.join(f'{rn(a)}: {x}' for (a,_),x in zip(v.fields,ns))+' }' if v.kind=='rec' else '('+', '.join(ns)+')'
                b+=f'{n}::{v.name}{p} => {fold(ns,i)},\n'
            b+='}\n'
        q='<'+', '.join(x+': rt::Hash' for x in g)+'>' if g else '';w='<'+', '.join(g)+'>' if g else ''
        return f'impl{q} rt::Hash for {n}{w} {{\nfn hash(&self) -> u64 {{\n{b}}}\n}}\n'
    def shown(s,it,n,gs):
        """`@derive(Show)`: `Type.Variant { field: value }`; the fields of a tuple are numbered."""
        # Canonical Rust identifier allocation must not change the Blood
        # derive's observable label or substitute Rust float formatting.
        required_label=getattr(it,'required_show_label',None)
        if required_label is not None and (not isinstance(required_label,str)
                or required_label!=getattr(it,'original_name','').split('.')[-1]
                or not required_label.isidentifier()):
            raise ValueError('namespace Show label does not match original declaration')
        shown_name=required_label if required_label is not None else n
        def ok(t):
            t=s.w.norm(t)
            if t[0]!='path': return False
            if t[1] in('Option','Vec'): return ok(t[2][0])
            if t[1] in PRIM or t==STR: return True
            q=s.w.struct.get(t[1]) or s.w.enum.get(t[1])
            return q is not None and any(a=='derive' and 'Show' in v for a,v in q.attrs) or t[1] in s.w.shows
        def raw(t): t=s.w.norm(t);return t[1] in PRIM and t!=P('f64') and not(required_label is not None and t==P('f32')) or t==STR or t[1] in s.w.user
        piece=lambda c,t: c if raw(t) else f'rt::Shown({c})'
        fs=it.fields if it.k=='struct' else [N('field',name=a,ty=t) for v in it.variants for a,t in v.fields]
        if it.gen or not all(ok(f.ty) for f in fs): s.warn(f'show without a rule: {n}',it.line);return ''
        fl=lambda t:''
        if it.k=='struct': b='write!(f, "'+shown_name+' {{ '+', '.join(f'{f.name}: {{{fl(f.ty)}}}' for f in it.fields)+' }}"'+''.join(', '+piece(('' if raw(f.ty) else '&')+f'self.{rn(f.name)}',f.ty) for f in it.fields)+')\n' if it.fields else f'f.write_str("{shown_name} {{}}")\n'
        else:
            b='match self {\n'
            for v in it.variants:
                if v.kind=='unit': b+=f'{n}::{v.name} => f.write_str("{shown_name}.{v.name}"),\n';continue
                ns=[f'v{i}' for i in range(len(v.fields))];p=('{ '+', '.join(f'{rn(a)}: {x}' for (a,_),x in zip(v.fields,ns))+' }') if v.kind=='rec' else '('+', '.join(ns)+')'
                b+=f'{n}::{v.name}{" " if v.kind=="rec" else ""}{p} => write!(f, "{shown_name}.{v.name} {{{{ '+', '.join(f'{a if a is not None else i}: {{{fl(t)}}}' for i,(a,t) in enumerate(v.fields))+f' }}}}", {", ".join(piece(x,t) for x,(_,t) in zip(ns,v.fields))}),\n'
            b+='}\n'
        return (f'rt::shown_piece!({n});\n' if not gs else '')+f'impl std::fmt::Display for {n}{gs} {{\nfn fmt(&self, f: &mut std::fmt::Formatter<\'_>) -> std::fmt::Result {{\n{b}}}\n}}\n'
    def hasf(s,t,seen=None):
        seen=seen or set();t=s.w.norm(t)
        if t is None: return False
        if t[0]=='path':
            if t[1] in('f64','f32'): return True
            if (t[1],repr(t[2])) in seen: return False
            seen.add((t[1],repr(t[2])));d=s.w.struct.get(t[1]) or s.w.enum.get(t[1])
            r=any(s.hasf(a,seen) for a in t[2] if a and a[0]!='num')
            if d and (d.user or CONF.std): r=r or any(s.hasf(q,seen) for q in ([f.ty for f in d.fields] if d.k=='struct' else [y for v in d.variants for _,y in v.fields]))
            return r
        if t[0] in('slice','view','arr'): return s.hasf(t[1],seen)
        if t[0]=='tup': return any(s.hasf(a,seen) for a in t[1])
        return False
    def file_out(s,skip=()):
        out=[];names=set()
        if s.items: s.w.enter(s.items[0].ns)
        for it in s.items:
            pk=(it.k+' '+getattr(it,'name','')).strip()
            if pk in PATCH and PATCH[pk][0] in('',s.file):
                ld=s.lead(it.com);s.range_com(it.t0,it.t1);out.append(ld+PATCH[pk][1]);PATCHED.add(pk);continue
            if it.k in('fn','const') and getattr(it,'internal',False):
                n=it.name.split('.')[-1]
                if it.k=='fn' and s.w.fn.get(n) is not it: s.lead(it.com);continue
            elif it.k=='fn' and '.' not in it.name and s.w.fn.get(it.name) is not it: s.lead(it.com);continue
            s.current_item=it
            s.w.selfty=None;s.loopx=[];s.loopt=[];s.ns=it.ns if CONF.std else ''
            try: c=s.one(it)
            except Exception as ex:
                import traceback
                s.warn(f'CRASH {it.k} {getattr(it,"name","")}: {type(ex).__name__} {ex}',it.line);c=f'// CRASH {getattr(it,"name","")}\n'
                if os.environ.get('TB'): traceback.print_exc()
            if c: out.append(s.fixmut(c))
        c=with_version('\n'.join(out))
        # `io_OUT_CAP`: a constant has capitals only in Rust
        low={n for n,k in s.w.const.items() if getattr(k,'user',False) and re.match(r'[a-z]\w*_[A-Z][A-Z0-9_]*$',n)}
        if low and not {n.upper() for n in low}&set(s.w.const): c=re.sub(r'\b('+'|'.join(sorted(low))+r')\b',lambda m:m[1].upper(),c)
        if not s.tests:
            c=texts.texts(c);c,at=window.both(c);WINDOWS.extend((s.file,*x) for x in at)
        if CONF.hidden: c=re.sub(CONF.hidden,r'\1std::hint::black_box(&\2)',c)
        return safety(c)
    def one(s,it):
        s.beside=it.name.rsplit('.',1)[0] if CONF.std and '.' in getattr(it,'name','') else ''
        s.msgs.extend(m for m in getattr(it,'unfolded',[]) if m not in s.msgs)
        if it.k=='fn':
            parts=it.name.split('.')
            if parts[0] in SKIPFN: return ''
            if getattr(it,'service_module',None):
                return f'#[allow(non_snake_case)]\npub(crate) mod {it.service_module} {{\nuse super::*;\n{s.fn(it)}}}\n'
            if len(parts)>=2 and parts[-2][:1].isupper() and not(CONF.std and parts[-2] in OWNTYPES):
                d=s.w.struct.get(parts[-2]) or s.w.enum.get(parts[-2]);ty=P(parts[-2],*[P(q[0]) for q in (d.gen if d else [])])
                l="<'_>" if parts[-2] in s.w.lt else ''
                if d and d.gen:
                    g=', '.join(q[0] for q in d.gen);own=getattr(it,'implgen',None) or [q for q in it.gen if q[0] in {z[0] for z in d.gen}];it.implgen=own;gb=', '.join(s.gen1(*next((q for q in own if q[0]==z[0]),(z[0],[]))) for z in d.gen);it.gen=[q for q in it.gen if q[0] not in {z[0] for z in d.gen}];l=f'<{g}>';return f'impl<{gb}> {parts[-2]}{l} {{\n{s.fn(it,ty)}}}\n'
                if l and it.params and it.params[0].mode=='' and s.w.norm(it.params[0].ty)==ty and s.cp(ty) and s.w.borrows(it.ret):
                    s.implt="'a"
                    try: return f"impl<'a> {parts[-2]}<'a> {{\n{s.fn(it,ty)}}}\n"
                    finally: s.implt=None
                c=s.fn(it,ty)
                # `self` by value lends no lifetime by itself: what is lent comes from the one of the type
                m=re.search(r'^((?:pub(?:\([a-z]+\))? )?(?:const )?fn \w+)(\((?:mut |\u27e6\d+\u27e7)?self[,)][^\n]*-> )([^\n]*?)&(?=\[|str\b)([^\n]*)$',c,re.M) if l else None
                if m: c=c[:m.start()]+m[1]+m[2]+m[3]+"&'a "+m[4]+c[m.end():];return f"impl<'a> {parts[-2]}<'a> {{\n{c}}}\n"
                return f'impl {parts[-2]}{l} {{\n{c}}}\n'
            return s.fn(it)
        if it.k=='const':
            n=it.name.split('.')[-1]
            if not CONF.std and s.w.const.get(n) is not it: s.lead(it.com);return ''
            t=s.w.norm(it.ty);fc=Ctx();fc.wrap=False;fc.trylab=None;fc.fails=None;fc.ret=t;s.fc=fc;s.env=[{}]
            def hasstr(t,seen=set()):
                if bool(t) and t[0]=='path' and t[1] in seen: return False
                if bool(t) and t[0]=='path' and t[1] in s.w.struct: seen=seen|{t[1]}
                return hasstr0(t,lambda q:hasstr(q,seen))
            def hasstr0(t,hasstr): return t==STR or bool(t) and (t[0] in('arr','slice','view') and hasstr(t[1]) or t[0]=='tup' and any(hasstr(q) for q in t[1]) or t[0]=='path' and any(hasstr(q) for q in t[2]) or t[0]=='path' and t[1] in s.w.struct and any(hasstr(s.w.norm(f.ty)) for f in s.w.struct[t[1]].fields or []))
            if getattr(it,'lazy',False):
                r=s.ex(it.val,t);return s.lead(it.com)+f'{s.vis(it)}static {n}: std::sync::LazyLock<{s.ty(t)}> = std::sync::LazyLock::new(|| {s.own(r,t)});\n'
            if s.litstr and t!=STR and hasstr(t):
                s.lazy.add(n);r=s.ex(it.val,t);return s.lead(it.com)+f'{s.vis(it)}static {n}: std::sync::LazyLock<{s.ty(t)}> = std::sync::LazyLock::new(|| {s.own(r,t)});\n'
            s.fc.const=True;s.constmode=True;r=s.ex(it.val,t)
            if t!=STR and hasstr(t): tt=s.ty(t,lt="'static").replace("'_","'static").replace('Str',"&'static str" if t[0]!='arr' else '&str');c=r.c
            elif t==STR: tt="&str";c=r.c
            else: tt=s.ty(t).replace("'_","'static");c=s.own(r,t)
            if t[0]=='slice': tt=tt
            s.constmode=False
            return s.lead(it.com)+f'{s.vis(it)}const {n}: {tt} = {c};\n'
        if it.k in('struct','enum'): return s.typ(it)
        if it.k=='service': return s.svc(it)
        if it.k=='layer': return s.lay(it)
        if it.k=='bundle': return ''  # expanded at each provide block
        if it.k in('trait','impl'):
            tr=s.w.norm(it.tr);n=tr[1]
            if it.k=='trait':
                s.w.selfty=P('Self');s.w.selfty=('path','Self_',[])
                o=s.lead(it.com)+f'pub trait {n}{"<"+", ".join(s.ty(q) for q in tr[2])+">" if tr[2] else ""}{s.w.bounds_of(it)} {{\n'+re.sub(r'\bSelf_\b','Self',''.join(s.fn(f,s.w.selfty,vis='') for f in it.fns))+'}\n';s.w.selfty=None;return o
            ft=s.w.norm(it.forty);s.w.selfty=ft
            if n=='Eq':
                f=it.fns[0];a,b=f.params;o=s.lead(it.com)
                s.env=[{}];fc=Ctx();fc.wrap=False;fc.trylab=None;fc.fails=None;fc.ret=BOOL;s.fc=fc
                s.bind(a.name,ft,'mref','self');s.bind(b.name,ft,'mref','other')
                c,_=s.stmts(f.body.stmts,BOOL,True,None)
                return o+f'impl PartialEq for {s.ty(ft)} {{\n#[inline]\nfn eq(&self, other: &Self) -> bool {{\n{c}}}\n}}\nimpl Eq for {s.ty(ft)} {{}}\n'
            if n=='Show':
                f=it.fns[0];a,b=f.params;s.env=[{}];fc=Ctx();fc.wrap=False;fc.trylab=None;fc.fails=None;fc.ret=UNIT;s.fc=fc
                s.bind(a.name,ft,'mref','self');s.bind(b.name,STR,'place',b.name);c,_=s.stmts(f.body.stmts,UNIT,True,None)
                return s.lead(it.com)+(f'rt::shown_piece!({s.ty(ft)});\n' if not it.gen else '')+f'impl std::fmt::Display for {s.ty(ft)} {{\n{inlined(f)}fn fmt(&self, f: &mut std::fmt::Formatter<\'_>) -> std::fmt::Result {{\nlet mut {rn(b.name)} = Str::new();\n{c}f.write_str(&{rn(b.name)})\n}}\n}}\n'
            if n=='Ord':
                f=next(q for q in it.fns if q.name=='cmp');a,b=f.params;s.env=[{}];fc=Ctx();fc.wrap=False;fc.trylab=None;fc.fails=None;fc.ret=P('Ordering');s.fc=fc
                s.bind(a.name,ft,'mref','self');s.bind(b.name,ft,'mref','other');c,_=s.stmts(f.body.stmts,P('Ordering'),True,None);t=s.ty(ft)
                nm=ft[1];dcl=s.w.struct.get(nm) or s.w.enum.get(nm);eq='' if nm in EQ or any(s.w.norm(i.tr)[1]=='Eq' for i in s.w.impls.get(nm.split('.')[-1],[])) or dcl is None or any(at=='derive' and re.search(r'\bEq\b',v) for at,v in dcl.attrs) else f'impl PartialEq for {t} {{\n#[inline]\nfn eq(&self, other: &Self) -> bool {{\nself.cmp(other).is_eq()\n}}\n}}\nimpl Eq for {t} {{}}\n'
                return s.lead(it.com)+eq+f'impl PartialOrd for {t} {{\nfn partial_cmp(&self, other: &Self) -> Option<Ordering> {{\nSome(self.cmp(other))\n}}\n}}\nimpl Ord for {t} {{\n{inlined(f)}fn cmp(&self, other: &Self) -> Ordering {{\n{c}}}\n}}\n'
            if n=='Iter' and not it.gen: return s.lead(it.com)+f'impl Iterator for {s.ty(ft)} {{\ntype Item = {s.ty(tr[2][0])};\n{s.fn(it.fns[0],ft,vis="")}}}\n'
            if n=='Hash':
                f=it.fns[0];a=f.params[0];s.env=[{}];fc=Ctx();fc.wrap=any(q[0]=='overflow' and q[1]=='wrap' for q in f.attrs);fc.trylab=None;fc.fails=None;fc.ret=U64;s.fc=fc
                s.bind(a.name,ft,'mref','self');c,_=s.stmts(f.body.stmts,U64,True,None)
                return s.lead(it.com)+f'impl rt::Hash for {s.ty(ft)} {{\n{inlined(f)}fn hash(&self) -> u64 {{\n{c}}}\n}}\n'
            if n=='Ordinal': n='DenseId'
            if n=='Name' and it.tr[1] in('std.Name','Name'):
                s.w.selfty=ft;return s.lead(it.com)+f'impl {s.ty(ft)} {{\n'+''.join(s.fn(f,ft) for f in it.fns).replace(') -> &str {',") -> &'static str {")+'}\n'
            g='<'+', '.join(a+(': '+' + '.join(s.bound(z) for z in ([b] if isinstance(b,tuple) else b)) if b else '') for a,b,*_ in it.gen)+'>' if it.gen else ''
            q=it.tr[1].split('.')[0]
            ext=external_package(it.tr[1].split('.'))
            if ext: n=s.w.ext_crate(ext)+'::'+n.split('.')[-1]
            if q=='std' and it.tr[1]=='std.Json': n='rt::'+it.tr[1][4:]
            return s.lead(it.com)+f'impl{g} {n}{"<"+", ".join(s.ty(q) for q in tr[2])+">" if tr[2] else ""} for {s.ty(ft)} {{\n'+''.join(s.fn(f,ft,vis='') for f in it.fns)+'}\n'
        if it.k=='test':
            s.curfn=it  # A failing callback belongs to this test, not the preceding function.
            s.viewof={};s.env=[{}];fc=Ctx();fc.wrap=False;fc.trylab=None;fc.tryerr=None;fc.fails=('anyerr',);fc.ret=UNIT;s.fc=fc
            s.scoped=frozenset();body=it.body;s.mutn=mutnames([body])
            while len(body.stmts)==1 and body.stmts[0].k=='expr' and body.stmts[0].e.k=='provide' and all(n in NATIVE for n,_ in body.stmts[0].e.lays): body=body.stmts[0].e.b
            if getattr(it,'prop',False):
                opts={a[0]:s.arg(a.args[0].e,'',U64) for a in it.attrs if a[0] in('trials','seed')}
                seed=f'Some({opts["seed"]})' if 'seed' in opts else 'None'
                name=(it.ns+'.' if it.ns else '')+it.name
                draws=''
                for i,z in enumerate(it.params):
                    t=s.w.norm(z.ty);s.bind(z.name,t,'place')
                    draws+=f'let {rn(z.name)}: {s.ty(t)} = rt::testing::Gen::argument("arg{i}");\n'
                if it.guard is not None:
                    draws+=f'if !({s.arg(it.guard,"",BOOL)}) {{ rt::testing::Gen::reject(); return Ok(()); }}\n'
                c,_=s.stmts(body.stmts,UNIT,True,None)
                return s.lead(it.com)+f'#[test]\nfn {snake(it.name)}() {{\nrt::testing::prop("{name}", {seed}, {opts.get("trials","100")}, || {{\n{draws}{c}}});\n}}\n'
            if it.params:
                q=it.params[0];n=snake(it.name);w=[];vs=[]
                for z in it.params: s.bind(z.name,s.w.norm(z.ty),'mref' if z.mode=='mut' else 'place')
                tape=False
                for z in it.params[1:]:
                    t=s.w.norm(z.ty);i=len(w)
                    if t==P('Tape'): tape=True;vs.append('&mut t' if z.mode=='mut' else '&t')
                    elif t==BOOL: w.append('2');vs.append(f'w[{i}] != 0')
                    elif t[0]=='path' and t[1] in WID: b=WID[t[1]];w.append('u64::MAX' if b==64 else str(1<<b));vs.append(f'w[{i}] as {t[1]}')
                    elif t[0]=='arr' and t[1]==U8: k=int(s.constn(t[2]));w+=['u64::MAX']*(k//8)+([str(1<<k%8*8)] if k%8 else []);vs.append(f'rt::testing::case_bytes(&w[{i}..])')
                    else: s.warn(f'parameter of a test: {t}',it.line)
                c,_=s.stmts(body.stmts,UNIT,True,None)
                if w or tape: return s.lead(it.com)+f'#[test]\nfn {n}() {{\nfn run({", ".join(rn(z.name)+": "+("&"+("mut " if z.mode=="mut" else "")+"rt::Tape" if s.w.norm(z.ty)==P("Tape") else s.ty(z.ty)) for z in it.params)}) -> TestResult {{\n{c}}}\nrt::testing::check(|| {{\n(0..8).try_for_each(|seed| {{\nlet {"(w, mut t)" if tape else "(w, _)"} = rt::testing::case_words(seed, &[{", ".join(w)}]);\nrun(seed, {", ".join(vs)})\n}})\n}});\n}}\n'
                return s.lead(it.com)+f'#[test]\nfn {n}() {{\nfn run({q.name}: u64) -> TestResult {{\n{c}}}\nrt::testing::check(|| (0..8).try_for_each(run));\n}}\n'
            c,_=s.stmts(body.stmts,UNIT,True,None)
            return s.lead(it.com)+f'#[test]\nfn {snake(it.name)}() {{\nrt::testing::check(|| {{\n{c}}});\n}}\n'
        if it.k=='alias' and it.where is not None:
            n=it.name.split('.')[-1];t=s.w.norm(it.ty);fc=Ctx();fc.wrap=False;fc.trylab=None;fc.fails=None;fc.ret=t;s.fc=fc;s.env=[{}];s.bind('self',t,'place','v')
            return s.lead(it.com)+f'pub type {n} = {s.ty(t)};\n/// The rule of `{n}`.\n#[allow(non_snake_case)]\npub fn {n}(v: {s.ty(t)}) -> {s.ty(t)} {{\nassert!({s.ex(it.where,BOOL).c}, "{n}");\nv\n}}\n'
        s.warn(f'item {it.k}',it.line);return ''
def inlined(f):
    """The mark `@inline` of a function that is written here by a fixed form."""
    v=next((v for a,v in f.attrs if a=='inline'),None)
    return '' if v is None else {'always':'#[inline(always)]\n','never':'#[inline(never)]\n'}.get(v,'#[inline]\n')
CSYMS={'blood_term_wake':'rt::host::term_exit::th_wake',**{c:'crate::csys::{fn}' for c in('proc_listallpids','proc_pidinfo','proc_pidpath','proc_pidfdinfo','sysctl','mach_timebase_info')},'getattrlistbulk':'crate::raw::darwin_bulk_sys::{fn}'}   # walk: raw.rs, by hand
NATIVE={'std.os.ExitCleanup','std.sys.ProcSys','std.mem.Arena','std.mem.Arena','std.Unsafe','std.test.TrapChild','std.r#test.TrapChild','std.os.Libc','Libc','std.os.Argv','Argv','std.arena.Arena','std.mem.Arena','Arena','std.tasks.PoolTasks','std.sys.SystemProcess.Live'}
def _args(s,f): return ', '.join(rn(p.name.lstrip('_') if False else p.name) for p in f.params)
def _sig(s,f,vis=''):
    b=f.body;f.body=None;c=s.fn(f,None,vis=vis);f.body=b;return s.fixmut(c).rstrip().rstrip(';')
def _svc(s,it):
    """A service: the trait of its layers, and functions that call the layer in scope."""
    if getattr(it,'ext',False) and it.user and it.name.split('.')[-1] in CONF.raw: return ''
    n=it.name.split('.')[-1]
    if it.user and getattr(it,'ext',False):
        m=''
        for f in it.fns:
            c=''.join(q[1] for q in f.link.parts)
            f.name=f.name.split('.')[-1];sig=_sig(s,f,'pub ');to=(CSYMS.get(c) or '').replace('{fn}',f.name)
            if not to and not any(a[0]=='target' and 'windows' in a[1] and 'macos' not in a[1] for a in f.attrs): s.warn(f'C function: {c}',it.line)
            m+=s.lead(f.com)+sig+' {\n'+(f'{to}({_args(s,f)})' if to else f'rt::service::undefined("{c}")')+'\n}\n'
        return s.lead(it.com)+f'pub mod {modname(n)} {{\nuse super::*;\n{m}}}\n'
    K=svckey(n);s.w.selfty=None;o=s.lead(it.com)+f'pub trait {n}: Send + Sync {{\n';m='';full=it.name if not it.user else n
    base=it.default and s.w.layer_of(it.default,it.ns)
    for f in it.fns:
        f.name=f.name.split('.')[-1];d=s.lead(f.com);sig=_sig(s,f,'pub ');ds=''.join(l+'\n' for l in d.split('\n') if l)
        call=f'{rn(f.name)}({_args(s,f)})'
        m+=ds+sig+f' {{\nmatch {K}.active() {{\nSome(layer) => layer.{call},\n'
        own=f.body is not None and any(q.k=='call' for q in walk(f.body))
        nl='{ rt::service::no_layer(); ' if own and base else '';z='}' if nl else ''
        m+=f'None => {nl}{s.laypath(base).split("::")[-1] if base else K+".required("+chr(34)+full+chr(34)+")"}.{call}{z},\n}}\n}}\n'
        if f.body is not None:
            c=s.sfn(f)
            if own: i=c.index(' {\n',re.search(r'\bfn \w+',c).end())+3;c=c[:i]+'let _own__ = rt::service::own();\n'+c[i:]
            o+=ds+c
        else: o+=ds+re.sub(r'(fn \w+)\(',r'\1(&self, ',sig[4:],count=1).replace('(&self, )','(&self)')+f' {{\nrt::service::undefined("{full}.{f.name}")\n}}\n'
    for name,f in getattr(it,'helpers',{}).items():
        if f.file.endswith('_tests.blood'): m+='#[cfg(test)]\n'
        m+=f'{s.vis(f)}use super::{f.service_module}::{rn(name)};\n'
    return o+f'}}\npub static {K}: rt::service::Service<dyn {n}> = rt::service::Service::new();\npub mod {modname(n)} {{\nuse super::*;\n{m}}}\n'
def _sfn(s,f,binds=()):
    f.name=f.name.split('.')[-1];c=s.fn(f,None,vis='',pre=binds)
    return re.sub(r'(fn \w+)\(',r'\1(&self, ',c,count=1).replace('(&self, )','(&self)')
def _lay(s,it):
    n=lname(it.name) if it.user else it.name.split('.')[-1];fs=[(p.name,p.ty) for p in it.params]+[(a,b) for a,b,_ in it.lets];s.w.selfty=None
    o=s.lead(it.com)+(f'pub struct {n} {{\n'+''.join(f'{rn(a)}: {s.ty(b)},\n' for a,b in fs)+'}\n' if fs else f'pub struct {n};\n')
    fc=Ctx();fc.wrap=False;fc.trylab=None;fc.tryerr=None;fc.fails=None;fc.ret=UNIT;s.fc=fc;s.env=[{}];s.scoped=frozenset();s.mutn=set()
    svs=[s.w.svc_of(q.split('.'),it.ns) for q in it.svcs]
    if None in svs: s.warn(f'layer of an unknown service: {it.svcs}',it.line);return f'todo_layer!("{it.name}");\n'
    for p in it.params: s.bind(p.name,s.w.norm(p.ty),'place')
    o+=f'impl {n} {{\npub fn provide('+', '.join(f'{rn(p.name)}: {s.ty(p.ty)}' for p in it.params)+') -> '+('rt::service::Provided' if len(svs)==1 else '('+', '.join(['rt::service::Provided']*len(svs))+')')+' {\n'
    for a,b,e in it.lets: t=s.w.norm(b);o+=f'let {rn(a)} = {s.own(s.ex(e,t),t)};\n';s.bind(a,t,'place')
    key=lambda v:(svckey(v.name.split('.')[-1]) if v.user or CONF.std else s.svcpath(v).rsplit('::',1)[0]+'::'+svckey(v.name.split('.')[-1]))
    trt=lambda v:(v.name.split('.')[-1] if v.user or CONF.std else s.svcpath(v).rsplit('::',1)[0]+'::'+v.name.split('.')[-1])
    if fs: o+='let layer = std::sync::Arc::new(Self { '+', '.join(rn(a) for a,_ in fs)+' });\n'
    g=[f'{key(v)}.provide(layer{".clone()" if i<len(svs)-1 else ""})' if fs else f'{key(v)}.provide_fixed(&(&Self as &dyn {trt(v)}))' for i,v in enumerate(svs)]
    o+=(g[0] if len(g)==1 else ''.join(f'let guard_{i} = {c};\n' for i,c in enumerate(g))+'('+', '.join(f'guard_{i}' for i in reversed(range(len(g))))+')')+'\n}\n}\n'
    if CONF.std and len(svs)==1 and not fs and svs[0].default and s.w.layer_of(svs[0].default,svs[0].ns) is it:
        # Without another layer in scope, the layer of the machine is there already, and calls stay direct.
        n0=trt(svs[0]);K=svckey(svs[0].name.split('.')[-1]);h=f'impl {n} {{\npub fn provide('
        o=o[:o.index(h)]+h+f') -> Option<rt::service::Provided> {{\n{K}.active()?;\nSome({K}.provide_fixed(&(&Self as &dyn {n0})))\n}}\n}}\n'
    binds=[(a,s.w.norm(b),'place','self.'+rn(a)) for a,b in fs];own={f.name.split('.')[-1]:f for f in it.fns};done=set()
    for v in svs:
        o+=f'impl {trt(v)} for {n} {{\n'
        for f in v.fns:
            fnm=f.name.split('.')[-1]
            if fnm in own and not own[fnm].fails: own[fnm].fails=f.fails  # a layer may promise not to fail
            if fnm in own: o+=s.fixmut(s.sfn(own[fnm],binds));done.add(fnm)
            elif it.fwd:
                sig=_sig(s,f);o+=re.sub(r'(fn \w+)\(',r'\1(&self, ',sig,count=1).replace('(&self, )','(&self)')+f' {{\n{s.svcpath(v)}::{rn(fnm)}({_args(s,f)})\n}}\n'
                if not v.user: s.w.used.add(v.name+'.'+fnm)
        o+='}\n'
    for q in set(own)-done: s.warn(f'layer function without a service: {it.name}.{q}',it.line)
    return o
Emit.svc=_svc;Emit.sfn=_sfn;Emit.lay=_lay
SKIPFN=set();EQ=set();PATCH={};PATCHED=set()
_pf=os.path.join(os.path.dirname(os.path.abspath(__file__)),'patches.rs')
if os.path.exists(_pf):
    paths.part(_pf,'code by hand for items')
    for chunk in re.split(r'^//@ ',open(_pf).read(),flags=re.M)[1:]:
        h,b=chunk.split('\n',1);h=h.strip();fl=''
        if ' in ' in h: h,fl=h.split(' in ')
        PATCH[h]=(fl,b.strip()+'\n')

def moved(*ns):
    """names the nodes hand over with an explicit `move`"""
    o=set()
    for n in walk(list(ns)):
        if n.k=='mode' and n.m=='move' and n.e.k=='name': o.add(n.e.v)
        elif n.k=='arg' and n.mode=='move' and n.e.k=='name': o.add(n.e.v)
        elif n.k in('match','for') and getattr(n,'mv',getattr(n,'mode',''))=='move' and n.e.k=='name': o.add(n.e.v)
    return o
def walkty(t):
    if isinstance(t,tuple) and t:
        yield t
        for a in t[2] if t[0]=='path' else t[1] if t[0]=='tup' else [t[1]] if t[0] in('arr','slice','view') else []: yield from walkty(a)
def rootpath(e):
    """the name that a place starts with, and the first field after it"""
    f=None
    while e.k in('dot','index','paren'):
        if e.k=='dot': f=e.name
        elif e.k=='index': f='*' if e.e.k=='name' else f
        e=e.e
    return (e.v if e.k=='name' else None),f
def rootname(e):
    while e.k in('dot','index','paren'): e=e.e
    return e.v if e.k=='name' else None
def pnames(p):
    if p.k=='pbind': return {p.name}
    if p.k in('ptup','por','parr'): return set().union(*[pnames(q) for q in p.ps]) if p.ps else set()
    if p.k=='pvar':
        o=set()
        for q in p.args or []: o|=pnames(q)
        for n,q in p.fields or []: o|={n} if q is None else pnames(q)
        return o
    return set()
def chain(e):
    while e.k=='if':
        if e.els is None: return False
        e=e.els
    return True
def has_break(n,top=True):
    if isinstance(n,N):
        if n.k=='break': return True
        if n.k in('for','while','loop','closure') and not top: return False
        return any(has_break(v,False) for k,v in n.__dict__.items() if k not in('com','tail','trail','ty','targs'))
    if isinstance(n,(list,tuple)): return any(has_break(x,False) for x in n)
    return False
STRMUT=set('clear push push_ascii push_bool push_byte push_char push_f32 push_f32_sci push_f32_shortest push_f32_ties_even push_f64 push_f64_sci push_f64_shortest push_f64_shortest_compact push_f64_ties_even push_f64_trimmed push_hex_u64 push_hex_u64_upper push_i64 push_pad_end push_pad_start push_quoted push_row push_scalar push_u64 push_u64_pad_start push_utf8 push_windows_1252 reserve zeroize'.split())  # `std.text.f(mut s: str, ..)`
def mutnames(ns):
    """names assigned, lent mutably or grown in place anywhere below"""
    o=set()
    for n in walk(ns):
        if n.k=='assign': o.add(rootname(n.l))
        elif n.k=='arg' and n.mode=='mut': o.add(rootname(n.e))
        elif n.k=='mode' and n.m=='mut': o.add(rootname(n.e))
        elif n.k=='call' and n.f.k=='dot' and (n.f.name in('push','push_str','push_u64','push_i64','clear','truncate') or n.f.name in STRMUT): o.add(rootname(n.f.e))
    return o
def all_tests(it): return it.file.endswith('_tests.blood')
def still(c,body):
    """Whether a condition of plain names and numbers stays what it was: clippy takes such a `while` for a mistake."""
    ns=list(walk([c]))
    return all(n.k in('name','int','bin','paren','bool','un') for n in ns) and not({n.v for n in ns if n.k=='name'}&mutnames([body])) and any(n.k=='name' for n in ns) and has_break(body)
def forwards(f):
    if not f.body or len(f.body.stmts)!=1 or f.body.stmts[0].k!='expr': return False
    e=f.body.stmts[0].e
    while e.k=='q': e=e.e
    return e.k=='call' and e.f.k=='dot' and e.f.name==f.name.split('.')[-1] and own_path(dotted(e.f).split('.'))
def has_var(t,gen):
    if t is None: return False
    if t[0]=='path': return (t[1] in gen and not t[2]) or any(has_var(a,gen) for a in t[2])
    if t[0] in('slice','view','arr'): return has_var(t[1],gen)
    if t[0]=='tup': return any(has_var(a,gen) for a in t[1])
    if t[0]=='fn': return any(has_var(a,gen) for _,a in t[1]) or has_var(t[2],gen) or bool(t[3]) and has_var(t[3],gen)
    return False
LOOSE=re.compile(r'\bVec::(new\(\)|with_capacity\()|\bvec!\[|\bNone\b|\bSome\(-?\d[\d_]*\)|\b(Map|Set|Deque)::new\(\)')
def numbers(t):
    """Whether numbers stand inside a type that has a name in full."""
    if not isinstance(t,tuple) or not t: return False
    if t[0]=='path':
        a=t[2] if len(t)>2 else []
        return all(isinstance(q,tuple) and q[0] in('path','tup') for q in a) and any(q[0]=='path' and (q[1] in INTS or q[1]=='f32') or numbers(q) for q in a)
    return t[0]=='tup' and all(isinstance(q,tuple) and q[0] in('path','tup') for q in t[1]) and any(q[0]=='path' and (q[1] in INTS or q[1]=='f32') or numbers(q) for q in t[1])
def walk(n):
    if isinstance(n,N):
        yield n
        for k,v in n.__dict__.items():
            if k in('com','tail','trail','ty','targs'): continue
            yield from walk(v)
    elif isinstance(n,(list,tuple)):
        for x in n: yield from walk(x)
def hasq(e): return any(n.k in('q','fail','return') for n in walk_noclosure(e))
def spends(rest,n):
    """Whether each end of the block `rest` that is no failure comes after the value `n` was handed on. Only a statement of the
    block itself counts, not one in a branch or a loop, and before it nothing may leave the block except with the value."""
    def sure(m):
        if isinstance(m,N):
            if m.k in('closure','if','match','for','while','loop','try','catch'): return
            yield m
            for k,v in m.__dict__.items():
                if k not in('com','tail','trail','ty','targs'): yield from sure(v)
        elif isinstance(m,(list,tuple)):
            for x in m: yield from sure(x)
    def gives(e):
        while e is not None and e.k=='paren': e=e.e
        return e is not None and (e.k=='name' and e.v==n or e.k=='mode' and gives(e.e))
    def takes(e):
        return gives(e) or any(m.k in('arg','mode') and getattr(m,'mode',getattr(m,'m',None))=='move' and gives(m.e) for m in sure(e))
    for q in rest:
        last=q is rest[-1]
        e=q.e if q.k in('let','expr') else q.r if q.k=='assign' else None
        if e is not None and e.k=='return': return e.e is not None and takes(e.e)
        if e is not None and (takes(e) if last or not gives(e) else False): return not leaves(q)
        if leaves(q) and any(not(m.k=='return' and m.e is not None and takes(m.e)) for m in walk_noclosure(q) if m.k in('return','break','continue')): return False
    return False
def fails(b):
    """Whether an error can leave the block. What a `try` holds stays there."""
    if isinstance(b,N):
        if b.k in('closure','try'): return False
        return b.k in('fail','q') or any(fails(v) for k,v in b.__dict__.items() if k not in('com','tail','trail','ty','targs'))
    return isinstance(b,(list,tuple)) and any(fails(x) for x in b)
def leaves(b,loop=False):
    """Whether a statement ends the block early in another way than by failing."""
    if isinstance(b,N):
        if b.k=='closure': return False
        if b.k=='return' or b.k in('break','continue') and not loop: return True
        inner=loop or b.k in('for','while','loop')
        return any(leaves(v,inner) for k,v in b.__dict__.items() if k not in('com','tail','trail','ty','targs'))
    return isinstance(b,(list,tuple)) and any(leaves(x,loop) for x in b)
def walk_noclosure(n):
    if isinstance(n,N):
        if n.k=='closure': return
        yield n
        for k,v in n.__dict__.items():
            if k in('com','tail','trail','ty','targs'): continue
            yield from walk_noclosure(v)
    elif isinstance(n,(list,tuple)):
        for x in n: yield from walk_noclosure(x)
def patbinds(p,w):
    if p.k=='pbind': return p.name!='_'
    if p.k in('ptup','por','parr'): return any(patbinds(q,w) for q in p.ps)
    if p.k=='pvar': return any(patbinds(q,w) for q in p.args or []) or any((q is None or patbinds(q,w)) for _,q in p.fields or [])
    return False
def safeshift(e):
    while e.k=='paren': e=e.e
    return e.k=='int' or e.k=='bin' and e.op=='&' and (e.b.k=='int' or e.a.k=='int')

import b2r_std
b2r_std.bind_env(globals())
from b2r_std import STDCONST,STDFN,METHOD,STDNAME,PRIMCALL,SIMDCALL

# ------- types of the program with parameters (std.Map, std.SlotMap)
_TRAITS={'Copy':'Copy','Eq':'PartialEq','Ord':'Ord','Clone':'Clone','Show':'std::fmt::Display','Hash':'rt::Hash','Discard':'','Storable':'','Default':'Default'}
def _bounds(s,b): return [z for z in (_TRAITS.get(s.w.norm(q)[1],s.w.norm(q)[1]) for q in b) if z]
def _tyvars(t,gen):
    if isinstance(t,tuple) and t and t[0]=='path': return ([t[1]] if t[1] in gen else [])+[v for a in t[2] for v in _tyvars(a,gen)]
    return [v for a in t for v in _tyvars(a,gen)] if isinstance(t,(tuple,list)) else []
def phantom(d,w):
    """Parameters of a struct that no field uses. Rust wants a marker for them, and derives would ask them for traits."""
    if d.k!='struct' or not d.gen: return []
    used={v for f in d.fields for v in _tyvars(w.norm(f.ty),{g[0] for g in d.gen})}
    return [g[0] for g in d.gen if g[0] not in used]
_one0=Emit.one
def _one(s,it):
    p=it.name.split('.') if it.k=='fn' else []
    d=(s.w.struct.get(p[-2]) or s.w.enum.get(p[-2])) if len(p)>1 and not(CONF.std and p[-2] in OWNTYPES) else None
    if d is not None and d.gen and (p[-2] in s.w.user or CONF.std):
        c=[s.w.norm(q.ty) for q in it.params[:1]]+[s.w.norm(it.ret)];c=[t[2][0] if t and t[0]=='path' and t[1]=='Option' else t for t in c]
        st=next((t for t in c if t and t[0]=='path' and t[1]==p[-2]),None)
        if st is not None:
            gen=[g[0] for g in it.gen];mine=list(dict.fromkeys(_tyvars(st,gen)));f=N(it.k,**{a:v for a,v in it.__dict__.items() if a!='k'});f.gen=[g for g in it.gen if g[0] not in mine]
            wh=[f'{g}: {" + ".join(_bounds(s,b))}' for g,b in it.gen if g in mine and _bounds(s,b)]
            s.implcopy=[g for g,b in it.gen if g in mine and any(s.w.norm(q)[1]=='Copy' for q in b)]   # as the calls see it
            c=s.fn(f,st);s.implcopy=()
            if wh: i=c.index(' {\n',re.search(r'\bfn \w+',c).end());c=c[:i]+'\nwhere '+', '.join(wh)+c[i:]
            return f'impl{"<"+", ".join(mine)+">" if mine else ""} {s.ty(st)} {{\n{c}}}\n'
    if it.k=='impl':
        # `from_raw(w: u64) -> Self` of a trait has no `self`, also in the impl for `u64`.
        n=s.w.norm(it.tr)[1].split('.')[-1]
        d=next((t for q,t in s.w.stdtrait.items() if q.split('.')[-1]==n),None) or next((t for v in s.w.pkg.values() for t in v[0] if t.k=='trait' and getattr(t,'name','').split('.')[-1]==n),None)
        s.notself={f.name.split('.')[-1] for f in d.fns if f.params and f.params[0].ty!=P('Self')} if d is not None else set()
        try: return _one_impl(s,it)
        finally: s.notself=set()
    return _one_impl(s,it)
Emit.notself=set()
def _one_impl(s,it):
    if it.k=='impl' and it.gen:
        s.implcopy=[g for g,b in it.gen if any(s.w.norm(q)[1]=='Copy' for q in b)]
        c=_one0(s,it);s.implcopy=();g='<'+', '.join(g+(': '+' + '.join(_bounds(s,b)) if _bounds(s,b) else '') for g,b in it.gen)+'>'
        return re.sub(r'(?m)^impl (?=[\w:]+ for )',f'impl{g} ',c)
    return _one0(s,it)
Emit.one=_one
_typ0=Emit.typ
def _typ(s,it):
    c=_typ0(s,it);ph=phantom(it,s.w)
    if ph:
        n=it.name.split('.')[-1];g=', '.join(z[0] for z in it.gen);copy=any(a=='derive' and re.search(r'\bCopy\b',v) for a,v in it.attrs)
        c=re.sub(r'(?m)^#\[derive\(.*\)\]\n','',c,count=1);i=c.rindex('}');c=c[:i]+f'pub marker: std::marker::PhantomData<({", ".join(ph)},)>,\n'+c[i:]
        fs=[rn(f.name) for f in it.fields]
        if copy: c+=f'impl<{g}> Clone for {n}<{g}> {{\nfn clone(&self) -> Self {{\n*self\n}}\n}}\nimpl<{g}> Copy for {n}<{g}> {{}}\n'
        c+=f'impl<{g}> std::fmt::Debug for {n}<{g}> {{\nfn fmt(&self, f: &mut std::fmt::Formatter<\'_>) -> std::fmt::Result {{\nf.debug_struct("{n}")'+''.join(f'.field("{x}", &self.{x})' for x in fs)+'.finish()\n}\n}\n'
    return c
Emit.typ=_typ
_typd=Emit.typ
def _typ(s,it):
    s.defaults=None;c=_typd(s,it)
    if s.defaults:
        n=s.defaults;s.defaults=None;v=s.ex(N('lit',name=None,fields=[],base=None,line=it.line),P(n))
        c=c.rstrip('\n')+f'\nimpl Default for {n} {{\nfn default() -> Self {{\n{v.c}\n}}\n}}\n'
    return c
Emit.typ=_typ
_lit0=Emit.x_lit
def _lit(s,e,x):
    r=_lit0(s,e,x)
    if r.t and r.t[0]=='path' and r.t[1] in s.w.struct and (s.w.struct[r.t[1]].user or CONF.std) and phantom(s.w.struct[r.t[1]],s.w) and r.c.rstrip().endswith('}'):
        i=r.c.rindex('}');h=r.c[:i].rstrip().rstrip(',');r.c=h+(' ' if h.endswith('{') else ', ')+'marker: std::marker::PhantomData }'
    return r
Emit.x_lit=_lit
def _gentype(w,n): d=w.struct.get(n) or w.enum.get(n);return d if d is not None and d.gen and n in w.user else None
_turbo0=Emit.turbo
def _turbo(s,d,e):
    p=d.name.split('.')
    return '' if len(p)>1 and _gentype(s.w,p[-2]) else _turbo0(s,d,e)
Emit.turbo=_turbo
_path0=Emit.pathcall
def _pathcall(s,p,e,x):
    r=_path0(s,p,e,x);d=_gentype(s.w,p[-2]) if len(p)>1 else None
    x9=s.w.struct.get('.'.join(p[:-1])) if d is None and len(p)>2 and e.targs else None
    if x9 is not None and x9.gen and len(e.targs)==len(x9.gen): r.c=re.sub(r'^((?:\w+::)+'+p[-2]+r')::(\w+)::<([^()]*)>\(',r'\1::<\3>::\2(',r.c)
    if d is None and len(p)>2 and p[-2] in('Sink','Receiver','Channel') and e.targs: r.c=re.sub(r'^(rt::(?:\w+::)*'+p[-2]+r')::(\w+)::<([^()]*)>\(',r'\1::<\3>::\2(',r.c)
    if d is not None and r.c.startswith(p[-2]+'::') and not r.c.startswith(p[-2]+'::<'):
        t=r.t[2][0] if r.t and r.t[0]=='path' and r.t[1]=='Option' else r.t;a=e.targs or (t[2] if t and t[0]=='path' and t[1]==p[-2] else None);k=len(d.gen)
        if a and len(a)>=k and all(q and not (q[0]=='path' and q[1] is None) for q in a[:k]): r.c=f'{p[-2]}::<{", ".join(s.ty(q) for q in a[:k])}>'+r.c[len(p[-2]):]
    return r
Emit.pathcall=_pathcall
# A closure that is lent a `T` gets `&T`. When `T` is a string that is `&Str`, and not a view.
_index0=World.index
def _index(s,its,f,user):
    for it in its:
        if user and it.k=='fn' and it.gen:
            gs={g[0] for g in it.gen}
            for p in it.params:
                if p.ty and p.ty[0]=='fn': p.ty=('fn',[(m,('view',a) if not m and a and a[0]=='path' and a[1] in gs else a) for m,a in p.ty[1]],p.ty[2],p.ty[3])
    return _index0(s,its,f,user)
World.index=_index
_closure0=Emit.closure
def _closure(s,e,ft):
    c=_closure0(s,e,ft)
    if ft and ft[0]=='fn' and any(a==('view',STR) for _,a in ft[1]): i=c.index('|',1);c=re.sub(r': &str\b',': &Str',c[:i])+c[i:]
    return c
Emit.closure=_closure
_fn0=Emit.fn
def _fn(s,f,*a,**k):
    c=_fn0(s,f,*a,**k)
    # a list that is lent for changing: the body says so, the type does not
    if f.body is not None and s.w.norm(f.ret) and s.w.norm(f.ret)[0]=='slice' and any(p.mode=='mut' for p in f.params) and re.search(r'\n&mut [^\n;]*\n\}\n$',c): c=re.sub(r'\) -> &(\'a )?(?=\[)',lambda m:') -> &'+(m[1] or '')+'mut ',c,count=1)
    return c
Emit.fn=_fn
_one1=Emit.one
def _onep(s,it):
    c=_one1(s,it)
    if it.k=='impl' and it.gen and 'std::fmt::Display for' in c:
        if 'Piece::put(' in c: c=re.sub(r'(?m)^(impl<.*?)std::fmt::Display(.*?> std::fmt::Display for )',r'\1std::fmt::Display + rt::Piece\2',c,count=1)
        h=re.search(r'(?m)^impl(<.*?>) std::fmt::Display for (.*?) \{$',c)
        if h: c+=f'impl{h[1]} rt::Piece for {h[2]} {{\nfn size(&self) -> usize {{\n0\n}}\nfn put(&self, s: &mut Str) {{\ns.push_str(&self.to_string());\n}}\n}}\n'
    return c
Emit.one=_onep
_one2=Emit.one
def _onek(s,it):
    s.field_fold_proofs=[]
    c=_one2(s,it)
    if getattr(s,'watch',False) and c and it.k in('fn','test','layer','impl'):
        for m in kept.lost(s.w,[getattr(it,x,None) for x in('body','fns')],c,rn,field_rewrites=s.field_fold_proofs): s.warn(f'not in the output of {it.name if it.k!="impl" else "impl"}: {m}',getattr(it,'line',0))
    return c
Emit.one=_onek
