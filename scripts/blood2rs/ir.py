"""What the compiler makes of a program: which functions stay and which function every call means.

    python3 ir.py build bpm.main [REPO]   # LLVM IR of a program -> ir/bpm.main.json (about 10 s; REPO: the pinned source)
    python3 ir.py calls bpm.main 'bpm.render_tui'   # what a function calls, resolved (regular expression on the name)
    python3 ir.py callers bpm.main 'terminal.Host.close'
    python3 ir.py std bpm.main            # std functions that the packages call themselves, with counts
    python3 ir.py kept bpm.main pkg/tui   # functions kept / defined, by source file

    import ir; g = ir.load('bpm.main')    # {'calls': {caller: {callee: n}}, 'fns': {name: number of instances}}

A name is `package_namespace.path`, as in `tui_tui.View.canvas`; std and cli have no package. Methods carry the type of the
receiver (`std.bytes.Bytes.push_byte`), so equal names and inferred receivers are decided here. Limits: a generic function is
one name for all its types (the hash of the type arguments is cut off, the count is in `fns`); inlining has not happened, but
intrinsics, field access and operators are not calls; code for other systems and tests is absent (`blood test` has no IR);
closures and calls through a pointer have no name. Exact types of arguments are in the IR text only."""
import sys,os,re,json,glob,collections,subprocess,shutil
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,HERE);import paths;ROOT=paths.PINNED.rstrip('/'); TC=paths.TOOLCHAIN
def name(s):
    # names are cut at 64 characters, so the hash of the type arguments can be shorter than its 40 digits
    n=re.sub(r'\$[0-9a-f]{32}$','',s).replace('blood$','',1); return re.sub(r'_[0-9a-f]{3,}$' if len(n)==64 else r'_[0-9a-f]{20,}$','',n)
def path(p): return f'{paths.WORK}/ir/{p}.json'
def build(p,root=ROOT):
    d=f'{paths.WORK}/ir/{p}.ll'; os.makedirs(paths.WORK+'/ir',exist_ok=True); shutil.rmtree(d,ignore_errors=True)
    env={**os.environ,'BLOOD_CACHE_DIR':paths.WORK+'/ir/cache','BLOOD_TOOLCHAIN':'local','BLOOD_TOOLCHAIN_AUTO':'0'}
    r=subprocess.run([TC,'build',p,'--dev','--emit=ir','-o='+d],cwd=root,env=env,capture_output=True,text=True)
    if r.returncode: sys.exit(r.stdout+r.stderr)
    calls=collections.defaultdict(collections.Counter); fns=collections.Counter()
    for f in sorted(glob.glob(d+'/*.ll')):
        cur=None
        for l in open(f,errors='replace'):
            if l.startswith('define '):
                cur=name(re.search(r'@"?([^"(]+)',l)[1]); fns[cur]+=1
            elif l.startswith('}'): cur=None
            elif cur and ('call ' in l or 'invoke ' in l):
                m=re.search(r'(?:call|invoke) [^@]*@"?(blood\$[^"(]+)',l)
                if m: calls[cur][name(m[1])]+=1
    json.dump({'calls':calls,'fns':fns},open(path(p),'w')); shutil.rmtree(d); shutil.rmtree(paths.WORK+'/ir/cache',ignore_errors=True); return len(fns)
def load(p): return json.load(open(path(p)))
def std(g):
    c=collections.Counter()
    for a,cs in g['calls'].items():
        if not a.startswith(('std.','cli.','qfn','__')): c.update({k:n for k,n in cs.items() if k.startswith('std.')})
    return c
def kept(g,src):
    """[(file, [kept names], number defined)], by the full path of the name, so two packages with one short name do not mix."""
    have={n for n in g['fns']}|{n.split('_',1)[-1] for n in g['fns']}; o=[]
    for f in sorted(glob.glob(f'{ROOT}/{src}/**/*.blood',recursive=True)):
        if f.endswith(('_tests.blood','package.blood')): continue
        s=open(f).read(); ns=(re.search(r'^namespace ([\w.]+)',s,re.M) or ['',''])[1]
        ds=re.findall(r'^(?:@[^\n]*?\s)?(?:pub |priv )?fn (?:<[^>]*> )?([\w.]+)',s,re.M)
        o.append((os.path.relpath(f,ROOT),[d for d in ds if ns+'.'+d in have or d in have and d.startswith(ns)],len(ds)))
    return o
if __name__=='__main__':
    if len(sys.argv)<3: sys.exit(__doc__)
    k,p,*r=sys.argv[1:]
    if k=='build': print(build(p,*r),'functions ->',path(p)); sys.exit()
    g=load(p)
    if k in('calls','callers'):
        for a,cs in sorted(g['calls'].items()):
            if k=='calls' and re.search(r[0],a): print(a); [print('   ',n,c) for c,n in cs.items()]
            if k=='callers': [print(n,a,'->',c) for c,n in cs.items() if re.search(r[0],c)]
    elif k=='std': [print(n,c) for c,n in std(g).most_common()]
    elif k=='kept':
        for f,l,n in kept(g,r[0]): print(f'{f:44} {len(l):4} /{n:4}  '+(' '.join(l) if '-v' in r else ''))
