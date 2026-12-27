"""run.py [CASE..]: runs small Blood functions with Blood and as translated Rust, and compares every result.
run.py --save: does that for all cases, and writes the Rust and the answers of Blood to `golden/`.
run.py --golden [--accept] [CASE..]: compares the Rust in `golden/` with those answers. It needs neither Blood nor its sources.

A case is `src/NAME.blood` with `pub fn case_NAME(mut r: Rec)`. See README.md."""
import glob,sys,os,re,json,shutil,subprocess,collections,time,io,contextlib
from concurrent.futures import ThreadPoolExecutor
H=re.sub('^/private/tmp/','/tmp/',os.path.dirname(os.path.abspath(__file__)));CONV=os.path.dirname(os.path.dirname(H));OUT=H+'/out';sys.path.insert(0,CONV);import paths
BLOOD=paths.TOOLCHAIN;ENV=dict(os.environ,BLOOD_CACHE_DIR=paths.BLOOD+'/cache',BLOOD_TOOLCHAIN='local',BLOOD_TOOLCHAIN_AUTO='0',BLOOD_BACKTRACE='0')
RT=os.environ.get('HEME_RT') or os.path.join(os.path.dirname(CONV),'heme-rt')
sys.path.insert(0,H)
import mkint,hashlib
# Functions that genrt.py cannot write yet. One of them would keep all of heme-rt from building.
NOTYET={'std.num.clamp'}
def names():
    r=[]
    for f in sorted(os.listdir(H+'/src')):
        if f.endswith('.blood') and f not in('main.blood','rec.blood'):
            assert f'pub fn case_{f[:-6]}(' in open(f'{H}/src/{f}').read(),f; r.append(f[:-6])
    return r
def step(t): print('%5.1fs %s'%(time.time()-T0,t),flush=True)
def blood(ns):
    m='namespace runcases\n\n// Written by run.py.\npub fn main() -> u8 {\n    provide { std.sys.Host, std.tasks.PoolTasks, std.os.Libc } {\n        let args = std.os.args()\n        let r = Rec { from: std.num.parse_u64(args[1]) ?? 0, at: 0 }\n        match args[0] {\n'
    m+=''.join(f'            "{n}" => case_{n}(mut r),\n' for n in ns)+'            _ => return 2,\n        }\n        0\n    }\n}\n'
    if open(H+'/src/main.blood').read()!=m: open(H+'/src/main.blood','w').write(m)
    p=subprocess.run([BLOOD,'build','-o',OUT+'/blood_cases'],cwd=H,env=ENV,capture_output=True,text=True)
    if p.returncode: sys.exit('Blood refuses a case:\n'+(p.stdout+p.stderr)[:6000])
def translate():
    """A copy of the converter does it, so that edits during the run do no harm."""
    C=OUT+'/conv';os.makedirs(C,exist_ok=True)
    for f in os.listdir(CONV):
        if f.endswith('.py'):
            a,b=f'{CONV}/{f}',f'{C}/{f}'
            if not os.path.exists(b) or open(a).read()!=open(b).read(): shutil.copyfile(a,b)
    sys.path.insert(0,C);sys.setrecursionlimit(20000);import b2r
    b2r.CONF=b2r.Conf('runcases',os.path.relpath(H+'/src',paths.PINNED),'runcases',{},skip=('main.blood',),shared={'TvRd.buf':'the case typed_views','CxRd.buf':'the case cov_shared','CxRd.word':'the case cov_shared'})
    with contextlib.redirect_stderr(io.StringIO()): w=b2r.World()
    code,msgs={},{}
    # As in gen.py, the first pass finds which types have to be cloned or left empty.
    for f in w.pkg:
        with contextlib.redirect_stdout(io.StringIO()):
            try: e=b2r.Emit(w,f);e.msgs=[];e.file_out()
            except Exception: pass
    for f in w.pkg:
        if f=='rec.blood': continue
        try: e=b2r.Emit(w,f);e.msgs=[];c=e.file_out();m=list(e.msgs)
        except Exception as x: c='';m=['the converter fails: %s: %s'%(type(x).__name__,str(x)[:200])]
        code[f[:-6]]=c;msgs[f[:-6]]=m
    open(OUT+'/used.txt','w').write('\n'.join(sorted(u for u in w.used if (u.split(' ')[-1].startswith('std.') or ' ' in u) and u not in NOTYET))+'\n')
    return code,msgs
def pick_rt():
    """A copy of `heme-rt`: of now when it builds, else of the last time it did."""
    global RTDIR;new,good=OUT+'/rt_new',OUT+'/rt_good'
    shutil.rmtree(new,ignore_errors=True);shutil.copytree(RT,new,ignore=shutil.ignore_patterns('target'))
    # with what the cases call as well
    beside=[os.path.join(os.path.dirname(RT),t,'src/used.txt') for t in('regex','hsed')]
    q=subprocess.run([sys.executable,OUT+'/conv/genrt.py',new,*[b for b in beside if os.path.exists(b)],*sorted(glob.glob(new+'/used/*.txt')),OUT+'/used.txt'],capture_output=True,text=True,env=dict(os.environ,B2R_JOBS='1'))
    open(OUT+'/genrt.txt','w').write(q.stdout+q.stderr)
    p=subprocess.run([*paths.CARGO,'check','-q','--manifest-path',new+'/Cargo.toml'],capture_output=True,text=True,env=dict(os.environ,CARGO_TARGET_DIR=OUT+'/target',CARGO_BUILD_JOBS='2'))
    if p.returncode==0: shutil.rmtree(good,ignore_errors=True);os.rename(new,good);RTDIR=good;return 'heme-rt'
    why=next((l for l in p.stderr.splitlines() if l.startswith('error')),'')
    if os.path.exists(good): RTDIR=good;return f'the last heme-rt that built; now it does not: {why}'
    sys.exit(f'heme-rt does not build: {why}')
def crate(ns,code,skip):
    D=OUT+'/crate';os.makedirs(D+'/src',exist_ok=True)
    rt=RTDIR
    def put(p,t):
        if not os.path.exists(p) or open(p).read()!=t: open(p,'w').write(t)
    put(D+'/Cargo.toml',f'[workspace]\n[package]\nname = "runcases"\nversion = "0.0.0"\nedition = "2024"\n[dependencies]\nheme-rt = {{ path = "{rt}" }}\nlibc = "0.2"\n[profile.dev]\nopt-level = 0\ndebug = "line-tables-only"\ndebug-assertions = false\noverflow-checks = true\n')
    shutil.copyfile(H+'/rust/rec.rs',D+'/src/rec.rs')
    ok=[n for n in ns if n not in skip]
    for n in ns: put(f'{D}/src/{n}.rs','use crate::*;\n\n'+code[n])
    m='#![allow(warnings, arithmetic_overflow, unconditional_panic, unconditional_recursion)]\n'
    m+='pub use heme_rt as rt;\npub use heme_rt::*;\nmod rec;\npub use rec::*;\n'+''.join(f'mod {n};\npub use {n}::*;\n' for n in ok)
    m+='fn case(name: &str, r: &mut Rec) {\n    match name {\n'+''.join(f'        "{n}" => case_{n}(r),\n' for n in ok)+'        _ => std::process::exit(2),\n    }\n}\n'+open(H+'/rust/main.rs').read()
    put(D+'/src/main.rs',m);return D
TOK=re.compile(r'''"(?:\\.|[^"\\])*"|r(#+)".*?"\1|'(?:\\.[^']*|[^'\\])'|//[^\n]*|[{}]''',re.S)
def close(t,i):
    """The end of the block whose brace is at `i`."""
    d=0
    for m in TOK.finditer(t,i):
        if m[0]=='{': d+=1
        elif m[0]=='}':
            d-=1
            if d==0: return m.start()
    return len(t)
def spot(t,line):
    """The smallest part of the file around `line`: one result of a case, or one function."""
    at=sum(len(l) for l in t.splitlines(True)[:line-1])
    for q,new in((r'if r\.on\(\) \{','r.put("NO BUILD");'),(r'(?m)^(?:pub(?:\([a-z]+\))? )?fn [^\n]*\{$','panic!("NO BUILD")')):
        c=[(m.end()-1,close(t,m.end()-1)) for m in re.finditer(q,t)]
        c=[x for x in c if t.rfind('\n',0,x[0])+1<=at<=x[1] and t[x[0]+1:x[1]].strip()!=new]
        if c: return (*max(c),new)
def cut(t,lines):
    """Replaces those parts."""
    c={spot(t,k) for k in lines}
    if None in c: return None
    c=[x for x in c if not any(y!=x and y[0]<=x[0] and x[1]<=y[1] for y in c)]
    for i,j,new in sorted(c,reverse=True): t=t[:i+1]+'\n'+new+'\n'+t[j:]
    return t
def build(ns,code,skip):
    """Cuts out what does not compile, until the rest does."""
    bad=collections.defaultdict(list);code=dict(code);gone={}
    for _ in range(40):
        D=crate(ns,code,{**skip,**gone})
        p=subprocess.run([*paths.CARGO,'build','--message-format=json','-q','--manifest-path',D+'/Cargo.toml'],cwd=D,capture_output=True,text=True,env=dict(os.environ,CARGO_TARGET_DIR=OUT+'/target',CARGO_BUILD_JOBS='2'))
        if p.returncode==0: return bad,gone
        new=collections.defaultdict(list)
        for l in p.stdout.splitlines():
            m=json.loads(l)
            if m.get('reason')!='compiler-message' or m['message']['level']!='error': continue
            m=m['message'];sp=next((s for s in m['spans'] if s['is_primary']),None)
            while sp and sp.get('expansion') and not sp['file_name'].startswith('src/'): sp=sp['expansion']['span']
            if sp: new[os.path.basename(sp['file_name'])[:-3]].append((sp['line_start']-2,m['message'].split('\n')[0],sp['text'][0]['text'].strip()[:110] if sp['text'] else ''))
        new={n:v for n,v in new.items() if n in code}
        if not new: sys.exit('the crate does not build:\n'+'\n'.join(json.loads(l)['message']['rendered'] for l in p.stdout.splitlines() if '"level":"error"' in l)[:5000]+p.stderr[:3000])
        for n,v in new.items():
            bad[n]+=[f'{m} | {t}' for _,m,t in v]
            c=cut(code[n],{k for k,_,_ in v})
            if c is None: gone[n]=1
            else: code[n]=c
    sys.exit('the crate still does not build')
KIND=[(r'integer_overflow|(add|subtract|multiply|negate|divide|calculate the remainder)\b.* with overflow','overflow'),(r'shift_out_of_bounds|shift (left|right) with overflow','shift'),(r'division_by_zero|by zero|divisor of zero','zero'),
 (r'bounds_check|out of bounds|out of range|pop of an empty|(?:run|load|store) past the end|byte range starts at|mid > len|slice index starts at','bounds'),(r'utf8_boundary|char boundary','boundary'),(r'requires_violation|precondition|requires|ensures|assert','contract')]
def run(exe,name,bs=b''):
    """The results by number. After a trap the program starts again behind it."""
    r={};at=0
    while True:
        try: p=subprocess.run([exe,name,str(at)],capture_output=True,timeout=300 if exe.endswith('blood_cases') else 30,env=ENV)
        except subprocess.TimeoutExpired: r[at+1]='TIME LIMIT';return r
        for l in p.stdout.decode('utf-8','replace').split('\n'):
            k,_,v=l.partition(' ')
            if k.isdigit():
                if v.startswith('PANIC '): v='NO BUILD' if 'NO BUILD' in v else 'TRAP '+(next((k for q,k in KIND if re.search(q,v)),None) or v[6:])
                r[int(k)]=v;at=int(k)
            elif l and at in r: r[at]+='\\n'+l
        if p.returncode==0: return r
        if p.returncode==2 and not p.stdout: sys.exit(f'{exe} does not know the case {name}: was it built anew during the run?')  # it would never end
        e=p.stderr.decode('utf-8','replace');at+=1
        r[at]='NO BUILD' if 'NO BUILD' in e else 'TRAP '+(next((k for q,k in KIND if re.search(q,e)),None) or 'rc %d %s'%(p.returncode,e.strip()[:150])) if p.returncode in(101,-6) else 'rc %d %s'%(p.returncode,e.strip()[:150])
GOLD=H+'/golden'
def save(code,res):
    """The Rust before anything is cut out of it, and what Blood answers."""
    os.makedirs(GOLD,exist_ok=True)
    for f in os.listdir(GOLD):
        if f!='known.json' and f.rsplit('.',1)[0] not in res: os.remove(f'{GOLD}/{f}')
    for n,(a,_) in res.items():
        if 'TIME LIMIT' in a.values(): sys.exit(f'{n}: Blood reached the time limit, nothing is saved for it')
        if not code[n]: sys.exit(f'{n}: there is no Rust for it')
        open(f'{GOLD}/{n}.rs','w').write(code[n])
        with open(f'{GOLD}/{n}.txt','w') as o:
            for k in sorted(a): o.write(json.dumps([k,a[k]],ensure_ascii=True)+'\n')
    print(f'saved {len(res)} cases')
def golden(args):
    """`known.json` lists the results that differ, with what Rust answers, and those of functions that `heme-rt` does not have.
    A result that is not as listed fails, and so does one that is listed and is not so any more."""
    global RTDIR,T0;T0=time.time();os.makedirs(OUT,exist_ok=True);RTDIR=RT;accept='--accept' in args
    alln=sorted(f[:-3] for f in os.listdir(GOLD) if f.endswith('.rs'));want=[a for a in args if a!='--accept'] or alln
    if not alln or set(want)-set(alln): sys.exit('no such case in golden/: '+' '.join(sorted(set(want)-set(alln))))
    if accept and want!=alln: sys.exit('--accept takes all cases')
    code={n:open(f'{GOLD}/{n}.rs').read() for n in alln};bad,gone=build(alln,code,{});step('Rust built')
    try: known=json.load(open(GOLD+'/known.json'))
    except OSError: known={}
    now={};tot=eq=0;fail=[]
    with ThreadPoolExecutor(int(os.environ.get('B2R_JOBS','2'))) as ex: res=dict(zip(want,ex.map(lambda n:{} if n in gone else run(OUT+'/target/debug/runcases',n),want)))
    for n in want:
        a=dict(json.loads(l) for l in open(f'{GOLD}/{n}.txt'));b=res[n];tot+=len(a)
        if n in gone or b and b[max(b)]=='NO BUILD': b={**{k:'NO BUILD' for k in a if n in gone or k>max(b)},**b}
        d={str(k):b.get(k,'NO RESULT') for k in sorted(set(a)|set(b)) if a.get(k)!=b.get(k)};eq+=sum(a[k]==b.get(k) for k in a)
        if d: now[n]=d
        w=known.get(n,{})
        fail+=[f'{n} #{k}: Blood {a.get(int(k))!r}, Rust {d.get(k,"the same")!r}, listed {w.get(k,"the same")!r}' for k in sorted(set(d)|set(w),key=int) if d.get(k)!=w.get(k)]
    if accept: json.dump(now,open(GOLD+'/known.json','w'),indent=0,sort_keys=True);fail=[]
    no=sum(v=='NO BUILD' for d in now.values() for v in d.values())
    print('\n'.join(fail[:200]));print(f'{tot} saved results of Blood: {eq} equal, {sum(map(len,now.values()))-no} differ, {no} of functions that heme-rt does not have; {len(fail)} not as listed in known.json')
    return 1 if fail else 0
def main():
    if '--golden' in sys.argv: return golden([a for a in sys.argv[1:] if a!='--golden'])
    if keep:='--save' in sys.argv:
        if len(sys.argv)>2: sys.exit('--save takes all cases')
        sys.argv.remove('--save')
    import fcntl
    global T0;os.makedirs(OUT,exist_ok=True);lock=open(OUT+'/lock','w');fcntl.flock(lock,fcntl.LOCK_EX);T0=time.time();mkint.main();allns=names()
    if not os.path.exists(H+'/src/main.blood'): open(H+'/src/main.blood','w').close()
    blood(allns);step('Blood built %d cases'%len(allns))
    code,msgs=translate();step('translated');step('with '+pick_rt())
    bad,gone=build(allns,code,{n:[] for n in allns if not code[n]});step('Rust built')
    want=sys.argv[1:] or allns
    os.makedirs(OUT+'/blood',exist_ok=True)
    def both(n):
        # What Blood answers changes only with the case.
        h=hashlib.sha256(open(H+f'/src/{n}.blood','rb').read()).hexdigest()[:16];p=f'{OUT}/blood/{n}.json'
        try: k,a=json.load(open(p));a={int(i):v for i,v in a.items()} if k==h else None
        except (OSError,ValueError): a=None
        if a is None:
            a=run(OUT+'/blood_cases',n)
            if 'TIME LIMIT' not in a.values(): json.dump([h,a],open(p,'w'))
        return a,{} if n in gone or not code[n] else run(OUT+'/target/debug/runcases',n)
    with ThreadPoolExecutor(int(os.environ.get('B2R_JOBS','2'))) as ex: res=dict(zip(want,ex.map(both,want)))
    step('compared');tot=dif=no=0;loud=[];rep=[]
    for n in want:
        a,b=res[n];tot+=len(a);b={**{k:'NO BUILD' for k in a if not b or b[max(b)]=='NO BUILD' and k>max(b)},**b}
        u=[k for k in a if b.get(k)=='NO BUILD'];no+=len(u)
        d=[k for k in sorted(set(a)|set(b)) if a.get(k)!=b.get(k) and b.get(k)!='NO BUILD'];dif+=len(d)
        why=list(dict.fromkeys(bad.get(n,[])+msgs.get(n,[])))
        if d: rep.append(f'DIFFERS {n}: {len(d)} of {len(a)}\n'+''.join(f'      #{k} Blood {a.get(k)!r}, Rust {b.get(k)!r}\n' for k in d[:12]))
        if u or why: loud.append(f'STOPS {n}: {len(u)} of {len(a)} not compared\n'+''.join(f'      {m}\n' for m in why[:14]))
    print(''.join(loud+rep),end='')
    print(f'{tot} results of Blood: {tot-no-dif} equal, {dif} differ, {no} not compared because the Rust stops at compile time')
    json.dump({n:res[n] for n in want},open(OUT+'/results.json','w'))
    if keep: save(code,res)
    return 1 if rep or loud else 0
if __name__=='__main__': sys.exit(main())
