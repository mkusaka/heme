"""stage.py OUT: the sources of Blood in another order, for packages that are more or less than a directory of Blood. `gen.py` calls it for the tools that
need it (`NEEDS`). What it changes is names, and only these:

- `git.index` is a package of its own, `pkg/gitindex`. In Blood it is a part of the namespace `git` that has names of `git` again, such as `Error`.
- `pkg/git` has only the files that `bfd` needs.
- `std.compress.deflate`, `.gzip` and `.zstd` are packages, `pkg/deflate` and so on. They are too large for the runtime, and few tools use them.

- `ui.tokens` and `ui.doc` are `ui_tokens` and `ui_doc`: a package has a name of one word here. In `apps/bpm`, `procs.x` is written out as `bpm.procs.x`.
- `apps/bpm` uses the flattened external name `tui.KEY_MOD_MASK`. The Windows-only operations of `WindowsProcSys` are excluded after checking their targets.
- `apps/bdu` gets one more file, `std_json.blood`: `std.Json.from_json` of the three types that it reads, as functions, with the bodies of std.

Two tests of `pkg/git` are left out (`NOT_HERE`). Everything else is a link to the sources as they are."""
import atexit,glob,os,re,shutil,sys,tempfile
import paths
NEEDS={'hgrep','git','gitindex','hfd','deflate','gzip','zstd'}
UI={'pkg/ui_tokens':'pkg/ui/tokens','pkg/ui_doc':'pkg/ui/doc','pkg/terminal':'pkg/terminal','pkg/tui':'pkg/tui','apps/bdu':'apps/bdu','apps/bpm':'apps/bpm'}
NEEDS_UI={'tokens','doc','terminal','tui','hdu','hpm'}
GIT=('oid.blood','repo.blood','repo_tests.blood','config/lex.blood','config/lex_tests.blood')
CODECS=('deflate','gzip','zstd')
# Tests of repo that require branches, status or diff, outside the subset used by bfd.
NOT_HERE=('repo object_format: linked worktree with relativeWorktrees reads branch and status',
          'repo config: extensions.worktreeConfig and config.worktree core.filemode')
def names(s): return re.sub(r'\bstd\.compress\.(deflate|gzip|zstd)\b',r'\1',re.sub(r'\bgit\.index\b','gitindex',s))
def make(out):
    """Writes the tree to `out`, new every time, and returns it as a root for `b2r`."""
    P=paths.PINNED;shutil.rmtree(out,ignore_errors=True);os.makedirs(out+'/pkg');os.makedirs(out+'/apps')
    def put(src,dst):
        os.makedirs(os.path.dirname(dst),exist_ok=True);s=open(src).read();open(dst,'w').write(names(s))
    def tree(src,dst,which=lambda f:True):
        n=0
        for d,_,fs in os.walk(src):
            for f in fs:
                p=os.path.join(d,f);r=os.path.relpath(p,src)
                if f.endswith('.blood') and which(r): put(p,os.path.join(dst,r));n+=1
        if not n: sys.exit(f'stage.py: nothing in {src}')
    for f in GIT: put(f'{P}pkg/git/{f}',f'{out}/pkg/git/{f}')
    p=f'{out}/pkg/git/repo_tests.blood';t=open(p).read()
    for n in NOT_HERE:
        t,k=re.subn(r'(?ms)^test "%s" \{\n.*?^\}\n'%re.escape(n),'',t)
        if k!=1: sys.exit(f'stage.py: no test {n}')
    open(p,'w').write(t)
    tree(P+'pkg/git/index',out+'/pkg/gitindex');tree(P+'apps/bfd',out+'/apps/bfd');tree(P+'apps/bgrep',out+'/apps/bgrep')
    for c in CODECS: tree(P+'std/compress',f'{out}/pkg/{c}',lambda r: r.split('/')[0]==c or re.fullmatch(c+r'(_\w+)?\.blood',r) is not None)
    for d in('walk','regex','verify'): os.symlink(f'{P}pkg/{d}',f'{out}/pkg/{d}')
    os.symlink(P+'std',out+'/std');return out+'/'
def code(l,i):
    """Whether place `i` of a line is outside of quotes, or inside of `${..}`"""
    st=[]; k=0
    while k<i:
        c=l[k]
        if st and st[-1]=='"':
            if c=='\\': k+=2; continue
            if c=='"': st.pop()
            elif l.startswith('${',k): st.append('{'); k+=2; continue
        elif c=='"': st.append('"')
        elif l.startswith("'\"'",k): k+=3; continue
        elif st and c=='{': st.append('{')
        elif st and c=='}': st.pop()
        elif not st and l.startswith('//',k): return False
        k+=1
    return not st or st[-1]=='{'
def dots(s):
    """`ui.tokens` -> `ui_tokens` outside of quotes"""
    o=[]
    for l in s.split('\n'):
        for m in reversed(list(re.finditer(r'\bui\.(tokens|doc)\b',l))):
            if code(l,m.start()): l=l[:m.start()]+'ui_'+m[1]+l[m.end():]
        o.append(l)
    return '\n'.join(o)
def procs(s):
    """In namespace `bpm`, `procs.X` is `bpm.procs.X`"""
    if not re.search(r'^namespace bpm$',s,re.M): return s
    o=[]
    for l in s.split('\n'):
        for m in reversed(list(re.finditer(r'(?<!\w)(?<!(?<!\.)\.)procs\.(?=[A-Za-z_])',l))):
            if code(l,m.start()): l=l[:m.start()]+'bpm.'+l[m.start():]
        o.append(l)
    return '\n'.join(o)
def json_reads():
    """`std.Json.from_json` of the three types that bdu reads, as functions: the bodies are std's."""
    src=open(paths.PINNED+'std/json.blood').read(); o=['namespace bdu','']
    for t in('bool','u64','i64'):
        b=re.search(r'(?ms)^impl std\.Json for %s \{\n(.*?)^\}'%t,src)[1]
        for f in('from_json','from_json_at'):
            m=re.search(r'(?ms)^((?:    @[^\n]*\n)?)    fn %s\((.*?)^    \}\n'%f,b)
            x=(m[1]+'    priv fn '+t+'_'+f+'('+m[2]+'    }').replace('std.Json.from_json_at(',t+'_from_json_at(')
            x=re.sub(r'(?<![\w.])(match_true|match_false|get_bool_slow|try_parse_uint_in|get_u64_slow|try_parse_signed_in|json_bad_at)\(',r'std.\1(',x)
            o+=[re.sub('(?m)^    ','',x),'']
    return '\n'.join(o)
def make_ui(out):
    """As `make`, for the packages of the terminal and `hdu` and `hpm`."""
    # Parallel generators sharing WORK must not remove each other's sources.
    os.makedirs(out,exist_ok=True)
    out=tempfile.mkdtemp(dir=out)
    atexit.register(shutil.rmtree,out,ignore_errors=True)
    P=paths.PINNED;os.makedirs(out+'/pkg');os.makedirs(out+'/apps')
    def put(p,s): os.makedirs(os.path.dirname(p),exist_ok=True);open(p,'w').write(s)
    for d in('std','pkg/ansi','pkg/fuzzy','pkg/walk'): os.symlink(P+d,f'{out}/{d}')
    for new,old in UI.items():
        fs=glob.glob(P+old+'/**/*.blood',recursive=True)
        if not fs: sys.exit(f'stage.py: nothing in {old}')
        for f in fs:
            s=dots(open(f).read())
            if new.startswith('apps'): s=re.sub(r'\bstd\.Json\.from_json<(\w+)>\(',r'\1_from_json(',procs(s))
            if f.endswith('/apps/bpm/tui.blood'):
                # External constants are indexed by package and unqualified name.
                s=s.replace('tui.engine.KEY_MOD_MASK','tui.KEY_MOD_MASK')
            if f.endswith('/apps/bpm/procs/windows.blood'):
                # osfold removes all calls to this Windows-only service. Its indirect
                # operations have no C link name. Keep all platform-independent decoders.
                service=re.search(r'(?ms)^pub shareable extern service WindowsProcSys \{.*?^\}',s)
                if not service or service[0].count('@target(os: "windows")')!=service[0].count('priv fn '):
                    sys.exit('stage.py: check WindowsProcSys targets')
                s=s[:service.start()]+'pub shareable extern service WindowsProcSys {}'+s[service.end():]
            put(out+'/'+new+f[len(P+old):],s)
    put(out+'/apps/bdu/std_json.blood',json_reads());return out+'/'
ENUM=['FromName','Name','Ordinal','Variants']   # what `std.Enum` stands for
def flat(s):
    """The impls of `std.Enum`'s traits as functions of the type: nothing in these packages is generic over the traits."""
    o=[];ty=None
    for l in s.split('\n'):
        m=re.match(r'impl std\.(?:arena\.)?(Name|FromName|Ordinal|Variants) for (\w+) \{$',l)
        if m: ty=m[2]; continue
        if ty and l=='}': ty=None; continue
        if ty: l=re.sub(r'^fn (\w+)',rf'pub fn {ty}.\1',l[4:])
        o.append(l)
    return '\n'.join(o)
def expand_ui(conf,out):
    """What the derives of these packages stand for (`derive.py`), under `out`, with the names of `make_ui`."""
    import derive as d
    wanted=d.wanted;d.wanted=lambda a:[x for n in wanted(a) for x in(ENUM if n=='Enum' else [n])]
    for src in conf.src:
        old=UI.get(src,src);P=paths.PINNED
        todo=[f for f in sorted(glob.glob(P+old+'/**/*.blood',recursive=True)) if not f.endswith('package.blood') and '@derive' in open(f).read() and d.types(f)]
        if todo:
            t=out+'.raw';d.main(t,[os.path.relpath(f,P) for f in todo],True)
            for f in todo:
                p=f'{out}/{src}{f[len(P+old):]}';os.makedirs(os.path.dirname(p),exist_ok=True);open(p,'w').write(flat(dots(open(t+'/'+os.path.relpath(f,P)).read())))
    d.wanted=wanted
if __name__=='__main__': paths.sources();make(os.path.abspath(sys.argv[1]))
