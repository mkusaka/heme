"""genrt.py RT USED..: translates the std functions named in the USED files, and what those call, into RT/src/gen."""
import sys,os,re,collections
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
sys.setrecursionlimit(20000)
import b2r,fixes,paths
from b2r import *
def hand(d):
    """Functions that heme-rt has by hand: `module::name`, and names of the root."""
    o=set()
    for r,_,fs in os.walk(d):
        for f in fs:
            if not f.endswith('.rs') or '/made' in r or '/gen' in r or '/threads/translated' in r: continue
            # `threads/handwritten` gives `pool` and `tasks` to the root.
            p={'system':'sys'}.get(f[:-3],f[:-3]) if r==d or r.endswith('/threads/handwritten') else os.path.basename(r)
            for n in re.findall(r'^\s*pub(?:\(crate\))? (?:const )?(?:unsafe )?fn (\w+)',open(os.path.join(r,f)).read(),re.M): o.add(p+'::'+n)
    o|={'text_into_str','swar_mix'}
    # What `term_exit` gives to `std.os`: functions, constants, and the functions of `std.os.ExitCleanup`.
    p=os.path.join(d,'term_exit/std_os.rs')
    if os.path.exists(p):
        for m,ns in re.findall(r'pub use super::(\w+)::\{([^}]*)\}',open(p).read()):
            if m!='deps': o|={'os::'+n.strip() for n in ns.split(',')}
        o|={'os::ExitCleanup::'+n for n in re.findall(r'^pub fn (\w+)',open(os.path.join(d,'term_exit/exit_cleanup.rs')).read(),re.M)}
    return o
def rawfns(d,w):
    """The functions of the C library that `raw/` has, by their Blood names."""
    have=set()
    for r,_,fs in os.walk(d):
        for f in fs:
            m=os.path.basename(f)[:-3];at=''
            for l in open(os.path.join(r,f)):
                q=re.match(r'pub(?:\(crate\))? mod (\w+) \{',l)
                if q: at=q[1]
                q=re.match(r'    pub(?:\(crate\))? (?:unsafe )?fn (\w+)',l)
                if q: have.add(f'{m}::{at}::{q[1]}')
                for n in re.findall(r'    pub use super::libc::(\w+);',l): have.add(f'{m}::{at}::{n}')
    o=set()
    for v in w.svcfull.values():
        if getattr(v,'foreign',False): o|={v.name+'.'+x.name for x in v.fns if w.rawpath(v)[9:]+'::'+rn(x.name) in have}
    return o
class Chunks(list):
    """The text of a module. While `tests` is set, every item that is added is only for tests."""
    tests=False
    def append(s,c): list.append(s,onlytests(c) if Chunks.tests else c)
ITEM=re.compile(r'(?:pub(?:\([a-z]+\))? )?(?:(?:unsafe |const |static |fn |struct |enum |trait |mod |use |type |extern )|impl\b)|rt::shown_piece!')
TOKEN=re.compile(r'//[^\n]*|b?"(?:[^"\\]|\\.)*"|b?\'(?:[^\'\\]|\\(?:u\{[0-9a-fA-F]+\}|x..|.))\'|[{}]|\n',re.S)
def onlytests(c):
    """Puts `cfg(test)` in front of every item of `c`."""
    o=[];depth=0;at=0
    def line(a):
        if depth==0 and ITEM.match(c,a): o.append((a,'#[cfg(test)]\n'))
    line(0)
    for t in TOKEN.finditer(c):
        if t[0]=='{': depth+=1
        elif t[0]=='}': depth-=1
        elif t[0]=='\n': line(t.end())
    for a,x in reversed(o): c=c[:a]+x+c[a:]
    return c
def types(d):
    o={'Box','TermExitBridge','TermWaitBridge','TermWakeHandle'} if os.path.exists(d+'/term_exit/std_os.rs') else set()
    for r,_,fs in os.walk(d):
        for f in fs:
            if r.endswith(('/map','/slot_map')) or f in('sync.rs','tasks.rs','slot_map.rs','hot.rs','prelude.rs','service.rs','spare.rs','testing.rs','scope.rs','os.rs','hash.rs','mmap.rs','ffi.rs','errno.rs','tape.rs'): o|=set(re.findall(r'^\s*pub (?:struct|enum|type|trait|union) (\w+)',open(os.path.join(r,f)).read(),re.M))
    return o
def main():
    # A test file whose types share their last name with those of another is read from a copy with one of them renamed.
    sh=os.environ.get('SHADOW','');real=b2r.cached
    if sh:
        alt={f:os.path.join(sh,os.path.relpath(f,ROOT)) for f in b2r.sources('std',True) if os.path.exists(os.path.join(sh,os.path.relpath(f,ROOT)))}
        for f in alt.values(): paths.part(f,'a changed source')
        back={os.path.relpath(v,ROOT):os.path.relpath(k,ROOT) for k,v in alt.items()}
        b2r.cached=lambda key,files,sig=False:[(back.get(n,n),v) for n,v in real(key,[alt.get(f,f) for f in files],sig)]
    rt=sys.argv[1];tf=[a[2:] for a in sys.argv if a.startswith('t=')];sys.argv=[a for a in sys.argv if not a.startswith('t=')];src0=b2r.sources;b2r.sources=lambda d,tests=True,skip=():src0(d,tests,skip)+([ROOT+'std/'+f for f in tf] if d=='std' else [])  # TESTFILES
    b2r.CONF=Conf('heme_rt',[],'\0',{},std=True);b2r.STDNAME.pop('std.sys.close_quiet',None);[b2r.METHOD.pop(k) for k in list(b2r.METHOD) if k[0]=='TempDir' or k==('SharedReadMap','is_live')];[d.pop(k) for d in(b2r.STDFN,b2r.STDNAME) for k in list(d) if 'test.TempDir' in k or k in('std.bytes.eq','std.sys.Fs.write_at','std.sys.write_at_non_append_fd','std.SharedReadWriteMap.close','std.SharedReadWriteMap.empty')];b2r.STDFN['std.SharedReadMap.close']=lambda s,e,x:b2r.R(s.par(s.ex(e.args[0].e),95)+'.close()',b2r.UNIT,fal=('path','Errno',[]));w=World();have=hand(rt+'/src');htypes=types(rt+'/src')
    q=collections.deque(sorted({l.strip() for u in sys.argv[2:] for l in open(u) if l.strip()}));seen=set();Chunks.tests=False;Chunks.late=set();mods=collections.defaultdict(Chunks);miss=[];msgs=[]
    em={}
    files={f:its for f,its in w.std}
    # What a constant of a program calls has to be `const fn`, with all that it calls.
    more=[]
    for n in [n for n in q if n.startswith('const ')]:
        f=w.fn.get(n[6:]) or w.meth.get(tuple(n.split('.')[-2:]));q.remove(n)
        if f is not None: more.append(f);q.append(n[6:])
    while more:
        f=more.pop()
        if getattr(f,'constfn',False) or f.body is None: continue
        f.constfn=True;more.extend(w.calls(f))
    own=lambda it:[m for m in w.impls.get(it.name.split('.')[-1],[]) if m.ns==it.ns and m.tr[1].split('.')[-1] in(('Ord','Hash','Show','Default','Iter') if m.gen else ('Eq','Ord','Hash','Show','Default','Iter')) and not (it.name=='std.json.Value' and m.tr[1].split('.')[-1]=='Show') and str(getattr(m,'file',''))[4:] not in tf]
    q.extend(['type NotFound','type Malformed','type Overflow','trait std.Json'])
    svcs=[];held=[];traits=[];done=set()
    for f,its in w.std:
        for i in its:
            if i.k in('service','layer'): i.file=f;svcs.append(i)
    # `memfs.blood` calls its own functions by their short names.
    testpriv={i.name for i in files['std/test/memfs.blood'] if i.k=='fn' and '.' not in i.name}
    svcnames={i.name for i in svcs if i.k=='service'};par={}
    for k in('SKIPFILE','ONLY'):
        if os.environ.get(k): paths.part(os.environ[k],'the list '+k)
    for u in sys.argv[2:]: paths.part(u,'names')
    skips=set(open(os.environ['SKIPFILE']).read().split()) if os.path.exists(os.environ.get('SKIPFILE','')) else set();edges=collections.defaultdict(set)
    def ext(us,n):
        edges[n]|=set(us)
        for u in sorted(us): par.setdefault(u,n);q.append(u)
    def modof(n):
        """The module of a name. A service is a module as well, in lower case."""
        it=w.fn.get(n) or w.const.get(n) or next((i for i in svcs if i.name==n),None);p=n.split('.')
        if it is not None and len(p)==1 and str(getattr(it,'file','')).endswith('_tests.blood'): return 'tests'
        return '::'.join(modname(x) if '.'.join(p[:i+1]) in svcnames else x.lower()+'_' if i==1 and x in OWNTYPES else rn(x) for i,x in enumerate(p) if 0<i<len(p)-1 and (i,x)!=(1,'rt'))
    def queue_tests():
        nonlocal msgs
        for f in tf:
            for it in files['std/'+f]:
                if it.k in('test','trait','impl','layer') and it.k!='layer':
                    it.file='std/'+f;e=mk(w,em,it);e.msgs=[];e.ns=it.ns if hasattr(it,'ns') else '';e.tests=True;before=w.used;w.used=set()
                    try:
                        c=e.fixmut(e.one(it))
                        # Signals go to the whole process, and the harness has a thread of its own.
                        if f=='sys/signals_tests.blood': c=c.replace('rt::testing::check(','rt::testing::check_alone(')
                    except Exception as ex: miss.append(f'{f}:{it.line} test CRASH {type(ex).__name__} {ex}');w.used=before;continue
                    if os.environ.get('USEDUMP'):  # what each test uses, by itself and through the helpers of the test files
                        direct=w.used;every=set(direct);todo=sorted(direct);went=set()
                        while todo:
                            n=todo.pop();h=w.fn.get(n) or w.const.get(n)
                            if n in went or h is None or not str(getattr(h,'file','')).endswith('_tests.blood') or getattr(h,'body',True) is None: continue
                            went.add(n);w.used=set();z=mk(w,em,h);z.msgs=[];z.ns=h.ns
                            try: z.one(h)
                            except Exception as ex: miss.append(f'{f}:{it.line} helper {n} not followed: {ex}')
                            todo+=w.used-every;every|=w.used
                        w.used=direct;open(os.environ['USEDUMP'],'a').write(f'{f}:{it.line}\t'+' '.join(sorted(x.replace(' ','=') for x in direct))+'\t'+' '.join(sorted(x.replace(' ','=') for x in every-direct))+'\n')
                    no=[u for u in w.used if re.search(r'^(?:type )?(?:std\.)?Box(?:\.|$)|Tasks\.Deterministic|TlsRoots|HostEntropy|Unix|Net',u)]  # SKIPT
                    if e.msgs or f'{f}:{it.line}' in skips: miss.append(f'{f}:{it.line} test skipped, {e.msgs[:1] or "it is in the skip list"}');w.used=before;continue
                    # a text whose bytes are not UTF-8 cannot be made in Rust
                    no+=[u for u in w.used if 'str_from_utf8_unchecked' in str(getattr(w.fn.get(u),'link',None)) and u.split('.')[-2].endswith('_tests')]
                    if no: miss.append(f'{f}:{it.line} test skipped, needs {no[:3]}');w.used=before;continue
                    ext(w.used,f'{f}:{it.line}');w.used=before;msgs+=e.msgs;mods['tests::'+f.replace('/','_').replace('_tests.blood','')].append(f'// std/{f}\n'+c)
    badmsg={x:x for x in os.environ.get('BADNAMES','').split()};raws=rawfns(rt+'/src/raw',w);outside=[v.name for v in w.svcfull.values() if getattr(v,'foreign',False) and '.' in v.name]
    # ONLY: a list of names. Nothing of std joins heme-rt that is not on it: a test that needs more is left out, with the name as the reason.
    only={l.rstrip('\n') for l in open(os.environ['ONLY'])} if os.environ.get('ONLY') else None
    handmethods=set()
    for a,_,fs in os.walk(rt+'/src'):
        if '/made' not in a and '/tests' not in a and '/threads/translated' not in a:
            for f in fs: handmethods|=handparts(open(os.path.join(a,f)).read()) if f.endswith('.rs') else set()
    handitems={m:handparts(open(f'{rt}/src/{at}.rs').read()) for m,at in(('sync','sync'),('tasks','threads/handwritten/tasks'))}
    impls=set();left_impls=[]
    def dotraits():
        was=Chunks.tests;Chunks.tests=False  # Types and traits cost nothing, so they are always there.
        try: dotraits1()
        finally: Chunks.tests=was
    def dotraits1():
        for n in list(dict.fromkeys(traits)):
            it=w.stdtrait[n];ty={i.name.split('.')[-1] for i,_ in held}
            first=('trait',n) not in done;done.add(('trait',n))
            for j in ([it] if first else [])+[i for i in w.stdimpl.get(n,[]) if i.forty[0]=='path' and (i.forty[1].split('.')[-1] in ty|{'str','Bytes'} or n in('std.RadixWord','std.SipHash') and i.forty[0]=='path' and i.forty[1] in PRIM) and (n,i.forty[1].split('.')[-1]) not in done]:
                if id(j) in impls or n=='std.Eq' and not j.gen or str(getattr(j,'file','')).endswith('_tests.blood'): continue  # beside the type, or with the test file
                impls.add(id(j));e=mk(w,em,j);e.msgs=[];e.ns=j.ns;before=w.used;w.used=set();c=f'// {j.file}\n'+e.fixmut(e.one(j));got=w.used;w.used=before
                # A type that only tests bring in does not bring the parts of std that its impls need.
                if only is not None and any(getattr(w.fn.get(u) or w.const.get(u),'file',None) and u not in only and u not in b2r.STDFN and u not in b2r.STDNAME and not str((w.fn.get(u) or w.const.get(u)).file).endswith('_tests.blood') for u in got): left_impls.append(f'{n} for {j.forty[1]}');continue
                mods['::'.join(n.split('.')[1:-1])].append(c);ext(got,n);msgs.extend(e.msgs)
    while True:
        if not q: dotraits()
        # First what programs use, then the tests. What only tests reach is `cfg(test)`.
        if not q and not Chunks.tests: Chunks.tests=True;queue_tests();continue
        if not q: break
        n=q.popleft()
        if n in seen or n in('Map.new','Set.new'): continue
        seen.add(n)
        # `tasks.rs` is by hand, with the service and its layers.
        # `sync.rs` and `tasks.rs` are by hand: what they lack is named, and the helpers of the test files are translated like any other.
        hm=re.match(r'(?:type )?std\.(sync|tasks)\.(\w+)(?:\.(\w+))?$',n);hf=str(getattr(w.fn.get(n) or w.const.get(n) or w.stdt.get(n[5:]),'file',''))
        helper=bool(hm) and hf.endswith('_tests.blood')
        if hm and not helper and only is not None:
            if (hm[2],hm[3]) in handitems[hm[1]] or n in b2r.STDFN or n in b2r.STDNAME or n.removeprefix('type ') in STDHAND: continue
            miss.append(n+'  (`'+hm[1]+'.rs` is by hand and has no such part)');continue
        if n in('service std.os.ExitCleanup','layer std.os.ExitCleanup'): continue  # `term_exit`
        if not helper and (re.sub(r'^(service|layer|const|type) ','',n).removeprefix('std.tasks.').startswith('Tasks') or 'std.tasks.' in n): continue
        if n.startswith('std.os.Fd.') and 'std.os.BorrowedFd.'+n[10:] in w.fn: ext({'std.os.BorrowedFd.'+n[10:]},n);continue  # one type here
        if n.startswith('raw '):
            if n[4:] not in raws: miss.append(n+', from '+par.get(n,'the program'))
            continue
        if n.startswith(('layer ','service ')):
            if only is not None and n not in only and not str(getattr(next((i for i in svcs if i.name in(n.split(' ',1)[1],'std.sys.'+n.split(' ',1)[1])),None),'file','')).endswith('_tests.blood'): miss.append(n+'  (not in this version of heme-rt)');continue
            k,t=n.split(' ',1);it=next((i for i in svcs if i.k==k and i.name in(t,'std.sys.'+t)),None)
            if it is None: miss.append(n+', from '+par.get(n,'the program'));continue
            if k=='layer' and it.name in HANDLAYERS or getattr(it,'foreign',False): continue
            if k=='layer': ext({'service '+(w.svc_of(x.split('.'),it.ns).name if w.svc_of(x.split('.'),it.ns) else x) for x in it.svcs},n)
            e=mk(w,em,it);e.msgs=[];e.ns=it.ns;before=w.used;w.used=set()
            try: c=e.fixmut(e.one(it))
            except Exception as ex: miss.append(f'{n}  CRASH {type(ex).__name__} {ex}');w.used=before;continue
            ext(w.used,n);w.used=before;msgs+=e.msgs;m=modof(it.name)
            if k=='service':
                c,b=c.split(f'pub mod {modname(it.name.split(".")[-1])} {{\nuse super::*;\n');mods[(m+'::' if m else '')+modname(it.name.split('.')[-1])].append(f'// {it.file}\n'+b.rstrip()[:-1])
            mods[m].append(f'// {it.file}\n'+('#[cfg(test)]\n' if it.file.endswith('_tests.blood') and modof(n)!='tests' else '')+c);continue
        if any(n.startswith(v+'.') for v in outside):
            if n not in raws: miss.append('raw '+n+', from '+par.get(n,'the program'))
            continue
        if n.startswith('impl '):
            _,tr,ty=n.split(' ')
            if ('trait',tr) not in done: done.add(('trait',tr));its=[w.stdtrait[tr]]
            else: its=[]
            for it in its+[i for i in w.stdimpl[tr] if i.forty[0]=='path' and i.forty[1].split('.')[-1]==ty]:
                if id(it) in impls: continue
                impls.add(id(it))
                e=mk(w,em,it);e.msgs=[];e.ns=it.ns;before=w.used;w.used=set();c=e.fixmut(e.one(it));ext(w.used,n);w.used=before;msgs+=e.msgs;done.add((tr,ty))
                mods['::'.join(tr.split('.')[1:-1])].append(f'// {it.file}\n'+c)
            continue
        if n=='trait std.Ord': continue  # Rust's own, and `typeout` writes the impls
        if n.startswith('trait '): traits.append(n[6:]);continue
        if n in w.stdtrait: continue
        if n in testpriv:
            n='std.test.'+n
            if n in seen: continue
            seen.add(n)
        o=n.rsplit('.',1)[0]
        if o in svcnames and n not in w.fn: q.append('service '+o);continue
        if not helper and re.match(r'std\.(rt|sync)\.',n) and str(getattr(w.fn.get(n) or w.const.get(n),'file',''))!='std/rt/sys.blood' and n not in('std.rt.add_sat_u64','std.rt.buf_cap') and not str(getattr(w.fn.get(n),'file','std/rt/')).startswith('std/sys/') and n not in w.const and not any(h.endswith('::'+n.split('.')[-1]) for h in have if h.startswith(('ffi::','mmap::','pool::'))) and '::'.join(n.split('.')[1:]) not in have and n not in b2r.STDFN: miss.append(n+'  by hand, from '+par.get(n,'the program'));continue
        if n.startswith('type '):
            t=n[5:]
            if t in htypes or t in OWNTYPES or t.startswith('std.rt.') and t[7:] in htypes: continue
            if t.split('.')[-1] in('Box','StrSpare','StrSpareSlot'): continue  # Rust's `Box`; and what `Str::push_with` replaces
            if t.startswith('std.sync.') and (t.split('.')[-1] in htypes or t=='std.sync.Ordering'): continue  # `sync.rs`
            it=w.stdt.get(t) if '.' in t else w.struct.get(t) or w.enum.get(t);u=t.split('.')[-1]
            if '.' in t and it is not None and (w.struct.get(u) or w.enum.get(u)) is it: q.append('type '+u);continue   # one name for one type
            if it is None: miss.append(n+', from '+par.get(n,'the program'));continue
            if '.' in t and (w.struct.get(t.split('.')[-1]) or w.enum.get(t.split('.')[-1])) is it: q.append('type '+t.split('.')[-1]);continue  # one type, two names
            k=next((k for k,h in enumerate(held) if h[0] is it),None)
            if k is not None:
                if '.' not in t: held[k]=(it,'types')
                continue
            before=w.used;w.used=set();e=mk(w,em,it);e.msgs=[];e.ns=it.ns;e.typ(it)
            for m in own(it): z=mk(w,em,m);z.msgs=[];z.ns=m.ns;z.one(m)
            ext(w.used,n);w.used=before;held.append((it,t.split('.')[1] if '.' in t else 'types'))
            if Chunks.tests: Chunks.late.add(id(it))
            continue
        p=n.split('.')
        if len(p)==3 and p[1]=='rt' and any(f+'::'+p[2] in have for f in('ffi','mmap','pool')): continue
        if len(p)>2 and p[-2] in htypes and p[-2] not in('Fd','BorrowedFd'):
            # By hand, so what is not there is missing.
            k=(p[-2],p[-1])
            if only is not None and n in w.fn and not helper and k not in handmethods and (p[-2],b2r.rn(p[-1])) not in handmethods and not(p[-2]=='Bytes' and (p[-1],None) in handmethods) and not any(q in b2r.METHOD for q in(k,(p[-2],'new:'+p[-1]),('any',p[-1]))) and n not in b2r.STDFN and n not in b2r.STDNAME: miss.append(n+'  (the type is by hand and has no such part)')
            continue
        if n in b2r.STDFN or '::'.join(p[1:]) in have or (len(p)==3 and p[2] in {h.split('::')[1] for h in have if h.startswith(p[1]+'::')}): continue
        if len(p)>2 and p[-2][:1].isupper() and p[-2] in w.struct and p[-2] not in htypes and p[-2] not in OWNTYPES and o not in svcnames: q.append('type '+p[-2])
        if len(p)==2 and p[1] in {h.split('::')[1] for h in have if h.startswith(('intrinsics::','ffi::','mmap::'))}: continue
        it=w.fn.get(n) or w.const.get(n)
        if only is not None and it is not None and n not in only and not str(getattr(it,'file','')).endswith('_tests.blood'): miss.append(n+'  (not in this version of heme-rt)');continue
        al=n in w.refined
        if it is None and not al: miss.append(n+', from '+par.get(n,'the program'));continue
        if al:
            t=w.alias[p[-1]];a=next(i for its in files.values() for i in its if i.k=='alias' and i.name in(n,p[-1]));e=mk(w,em,None)
            e.bind('self',w.norm(a.ty),'place','v');wh=e.ex(a.where,BOOL).c;c=f'/// `{n}`.\n#[inline]\npub {"" if re.search(chr(92)+"w"+chr(92)+"(",wh) else "const "}fn {p[-1]}(v: {e.ty(a.ty)}) -> {e.ty(a.ty)} {{\nassert!({e.ex(a.where,BOOL).c}, "{n}");\nv\n}}\n'
            mods[modof(n)].append(c)
        else:
            if it.k=='fn' and it.body is None and str(it.file).endswith('_tests.blood'):
                made_by=next((h for i,h in(('buf_grow_u8','grow_u8'),('rt_str_parts','text_more::str_parts')) if i in str(getattr(it,'link',''))),None)
                if made_by: mods[modof(n)].append(f'#[cfg(test)]\npub use rt::{made_by} as {rn(p[-1])};\n');continue
            if it.k=='fn' and it.body is None: miss.append(n+'  (no body: '+str(getattr(it,'link',None))[:60]+')');continue
            e=mk(w,em,it);e.msgs=[];e.ns=it.ns;before=set(w.used);w.used=set()
            try: c=e.fixmut(e.fn(it) if it.k=='fn' and o in svcnames else e.one(it))
            except Exception as ex: miss.append(f'{n}  CRASH {type(ex).__name__} {ex}');w.used=before;continue
            w.used|={f'impl std.Json {t}' for t in re.findall(r'\brt::json::decode::<(\w+)>',c) if any(i.forty[0]=='path' and i.forty[1].split('.')[-1]==t for i in w.stdimpl.get('std.Json',[]))}
            ext(w.used,n)
            if e.msgs: badmsg[n]=e.msgs[0]
            w.used|=before;msgs+=e.msgs;mods[modof(n)].append(f'// {it.file}\n'+('#[cfg(test)]\n' if it.file.endswith('_tests.blood') and modof(n)!='tests' else '')+c)
    # A trait of std that a function calls by its name, with the impls for the types that are here.
    Chunks.tests=False
    key=lambda it:(str(it.file),it.name.split('.')[-1]);full={key(it):m for it,m in held if m!='types'}
    for it,m in held:
        if m=='types' and key(it) in full: mods['types'].append(f'pub use crate::made::{full[key(it)]}::{key(it)[1]};')
    held=[(it,m) for it,m in held if m!='types' or key(it) not in full]
    typeout(w,em,files,held,mods,msgs,own,impls);fixes.fix(mods)
    d=rt+'/src/made';os.makedirs(d,exist_ok=True);out=''
    for f in HANDED: mods.setdefault(f,[])
    sv={modof(x+'.x') for x in svcnames};top={m for m in mods if m and '::' not in m}
    for m in list(mods):
        p=m.split('::')
        for i in range(1,len(p)):
            if '::'.join(p[:i+1]) in sv: mods.setdefault('::'.join(p[:i]),[])
    shorts={f.replace('/','_').replace('_tests.blood','')+'.blood' for f in tf}
    def head(m):
        p=m.split('::');o='use crate::*;\n'+('use crate::sys::*;\n' if m=='tests' or m.endswith('_tests') else '')
        for i in range(1,len(p)):
            if '::'.join(p[:i]) in mods and p[0]!='tests' and not p[i-1][:1].isupper(): o+=f'use crate::{"::".join(p[:i])}::*;\n'
        for x in sorted(mods):
            if x and '::' in x and x.rsplit('::',1)[0]==m and (x in sv or x=='perf::stats' or x.endswith('_tests') or x.endswith('::tests') or m=='tests' and x[7:]+'.blood' not in shorts): o+=('#[cfg(test)]\n' if x not in sv and x!='perf::stats' and m!='tests' else '')+f'pub use crate::made::{x.replace("::","_").lower()} as {x.split("::")[-1]};\n'
        return o+('' if m=='types' else 'pub use crate::made::types::*;\n')+(f'use crate::made::{"_".join(p[:-1]).lower()}::{p[-1]};\n' if len(p)>1 and p[-1][:1].isupper() and any(it.name.split('.')[-1]==p[-1] and mm!='types' and mm==p[0] for it,mm in held) else '')+('use std::sync::Arc;\nuse crate::sync::Mutex;\n' if m.startswith(('sync','tests::sync')) else 'use std::sync::{Arc, Mutex};\n')+('pub use crate::system::*;\n' if m=='sys' and any('System' in h for h in HANDLAYERS) else '')+'\n'
    for m,cs in sorted(mods.items()):
        f=(m.replace('::','_') or 'root').lower();f=f+'_' if f in PRIM or f in KW or f=='str' or m in OWNTYPES else f
        open(f'{d}/{f}.rs','w').write(f'//! Translated from `std.{m.replace("::",".")}`.\n'+(head(m) if cs or m in('sys',) else '\n')+'\n'.join(cs));out+=('#[cfg(test)]\n' if m.startswith('tests') or '_tests' in m else '')+f'pub mod {f};\n'
    own=[(m.lower()+('_' if m in PRIM or m.lower() in KW or m=='str' or m in OWNTYPES else '')) for m in mods if m not in HANDED and m and m!='types' and '::' not in m]
    got=[]
    for f in sorted(os.listdir(d)):
        if f.endswith('.rs') and not f.startswith('tests'):
            t=open(d+'/'+f).read();n,at=b2r.window.both(b2r.texts.texts(t));got+=[f'made/{f}: {x}' for _,x in at]
            n=b2r.safety(n)
            if n!=t: open(d+'/'+f,'w').write(n)
    import subprocess;subprocess.run([sys.executable,os.path.dirname(os.path.abspath(__file__))+'/vis.py',rt+'/src',*[a for a in sys.argv[2:] if '/used/' not in a and 'tests_used' not in a and not os.path.basename(a).startswith('rt-')]],check=True)
    if left_impls: print('impls left out, they need parts that are not here:',', '.join(left_impls))
    print('one range check for several loads:',len(got));[print('  ',x) for x in got]
    open(d+'/mod.rs','w').write('//! Translated functions of `std`.\n'+out)
    open(rt+'/src/facade.rs','w').write('// Namespaces of std that are translated only. Written by genrt.py.\n'+''.join(('#[cfg(test)]\n' if '_tests' in m else '')+f'pub use crate::made::{m};\n' if m!='tests' else '#[cfg(test)]\npub use crate::made::tests::*;\n' for m in sorted(own))+('pub use crate::made::root::*;\n' if '' in mods else ''))
    # Tests that reach something nobody has: the next run leaves them out.
    bad=dict(badmsg)
    for m in miss:
        if '(no body' in m or ' test ' in m: continue
        n=re.split(r'  |, from',m)[0]
        if only is not None or not re.match(r'(raw )?std\.sync\.',n): bad[n]=n;bad['raw '+n]=n
    ch=True
    while ch:
        ch=False
        for a,us in edges.items():
            if a not in bad:
                h=next((bad[u] for u in sorted(us) if u in bad),None)
                if h: bad[a]=h;ch=True
    open(d+'/skip.txt','w').write(''.join(f'{a}\t{h}\n' for a,h in sorted(bad.items()) if re.search(r'_tests\.blood:\d+$',a)))
    open(d+'/names.txt','w').write('\n'.join(sorted(n for n in seen if not any(m.split('  ')[0]==n for m in miss)))+'\n');open(d+'/missing.txt','w').write('\n'.join(miss+['']+msgs))
    open(rt+'/src/made/missing.txt','w').write('\n'.join(miss)+'\n');print('translated',sum(map(len,mods.values())),'missing',len(miss),'messages',len(msgs));[print('  ',m[:150]) for m in miss[:60]];[print('  ',m[:150]) for m in msgs[:40]]
# Names that the converter writes as something of Rust: `Shared` is `Arc`.
STDHAND={'std.sync.fence','std.sync.Ordering','std.sync.Shared','std.sync.Shared.new','std.sync.Shared.share','std.sync.Shared.release','std.sync.Shared.with','std.sync.Shared.strong_count','std.sync.Shared.try_unwrap'}
def handparts(t):
    """The types, functions and methods of a file that is written by hand: (name, None) and (type, method)."""
    got={(m,None) for m in re.findall(r'(?m)^(?:pub(?:\([a-z]+\))? )?(?:const |unsafe )?(?:fn|struct|enum|trait|const|static|type) (\w+)',t)}
    for m in re.finditer(r'(?ms)^impl(?:<[^\n]*?>)? (?:[\w:<>\', ]+ for )?(\w+)[^\n]*\{\n(.*?)^\}',t):
        got|={(m[1],f) for f in re.findall(r'(?m)^    pub(?:\([a-z]+\))? (?:const |unsafe )?fn (\w+)',m[2])}
    for m in re.finditer(r'(?ms)^macro_rules! (\w+) \{\n(.*?)^\}',t):
        for a in re.findall(rf'(?m)^{m[1]}!\((.*)\);',t): got|={(x,f) for x in re.findall(r'\w+',a) for f in re.findall(r'pub fn (\w+)',m[2])}
    return got
# The layers of the machine: `system.rs`.
HANDLAYERS=set()
HANDED=['enc','os','sync','tasks','perf','tape','bytes','path','text','num','rand','json','hash']
def typeout(w,em,files,held,mods,msgs,own,impls=()):
    # A type is cloned unless it is linear, and `impl std.Eq` counts as derived.
    ty={it.name.split('.')[-1]:it for it,_ in held}
    fields=lambda it:[f.ty for f in it.fields] if it.k=='struct' else [t for v in it.variants for _,t in v.fields]
    def names(t):
        if not isinstance(t,tuple): return
        if t and t[0]=='path':
            yield t[1]
        for x in t:
            if isinstance(x,tuple): yield from names(x)
            elif isinstance(x,list):
                for y in x: yield from names(y)
    bad={n for n,it in ty.items() if getattr(it,'linear',False) or n in('Pinned','MemoryVolume')}|{'ReadMap','SharedReadMap'}
    while True:
        new={n for n,it in ty.items() if n not in bad and any(x in bad for t in fields(it) for x in names(w.norm(t)))}
        if not new: break
        bad|=new
    for n in ty:
        if n not in bad: Emit.clones.add(n)
    for its in files.values():
        for i in its:
            if i.k=='impl' and w.norm(i.tr)[1]=='Eq':
                t=w.norm(i.forty)
                if t and t[0]=='path' and t[1] in ty and i.gen and id(i) not in impls: b2r.EQ.add(t[1])   # or it is written already
    for it,m in held:
        e=mk(w,em,it);e.msgs=[];e.ns=it.ns;c=e.fixmut(e.typ(it))
        for x in own(it): z=mk(w,em,x);z.msgs=e.msgs;z.ns=x.ns;i=z.fixmut(z.one(x));c+='\n'+(onlytests(i) if id(it) in Chunks.late else i)  # what it calls is there for the tests only
        msgs+=e.msgs;mods[m].append(f'// {it.file}\n'+(onlytests(c) if str(it.file).endswith('_tests.blood') else c))
class Toks(list): pass
def mk(w,em,it):
    e=Emit.__new__(Emit);e.w=w;e.file=getattr(it,'file','') if it else '';e.items=[];e.toks=b2r.STDTOKS.get(e.file,[]);e.done=set();e.env=[{}];e.fc=Ctx();e.fc.wrap=False;e.fc.trylab=None;e.fc.tryerr=None;e.fc.fails=None;e.fc.ret=None
    e.lab=0;e.used_labels=set();e.pre=[];e.muts=set();e.tests=e.file.endswith('_tests.blood');e.litstr=False;return e
if __name__=='__main__': main()
