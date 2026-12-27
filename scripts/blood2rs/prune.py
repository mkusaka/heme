"""prune.py DIR: makes DIR/heme-rt hold only what DIR/regex and DIR/hsed use, and what the tests of heme-rt need.

The compiler finds what is unused: DIR/merged is one program made of the three crates, so that `pub` hides nothing. What no system
uses goes. What only the tests of heme-rt use gets `#[cfg(test)]`. What only the tests of the programs use stays, and is listed."""
import sys,os,re,json,shutil,subprocess,collections,pickle,time
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)));import paths
D=os.path.abspath(sys.argv[1]);M=D+'/merged';TARGETS=['aarch64-apple-darwin','x86_64-unknown-linux-gnu']
PROGS=(('regex','regex','lib.rs'),('hsed','hsed','root.rs'))
def read(p): return open(p).read()
def bare(s):
    s=re.sub(r'#!\[allow\(dead_code[^\]]*\]\n','',s);s=re.sub(r'#\[allow\(dead_code[^\]]*\]\n','',s)
    return s.replace('allow(dead_code, private_interfaces','allow(private_interfaces')
def merge(tests_of):
    """`tests_of`: '' for the program, 'rt' for the tests of heme-rt, 'all' for all tests."""
    shutil.rmtree(M+'/src',ignore_errors=True);shutil.copytree(D+'/heme-rt/src',M+'/src')
    for r,_,fs in os.walk(M+'/src'):
        for f in fs:
            if f.endswith('.rs'): p=os.path.join(r,f);s=read(p);t=bare(s);t!=s and open(p,'w').write(t)
    root=read(M+'/src/lib.rs');os.remove(M+'/src/lib.rs')
    for name,d,lib in PROGS:
        to=M+f'/src/prog_{name}';shutil.copytree(f'{D}/{d}/src',to)
        for r,_,fs in os.walk(to):
            for f in fs:
                if not f.endswith('.rs'): continue
                p=os.path.join(r,f);s=read(p)
                s=re.sub(r'(?<![\w$])crate::',f'crate::prog_{name}::',s);s=re.sub(r'(?<![\w:])heme_regex::','crate::prog_regex::',s)
                if tests_of!='all': s=re.sub(r'#\[cfg\(test\)\]','#[cfg(any())]',s)
                open(p,'w').write(s)
        s=bare(read(f'{to}/{lib}'));s=re.sub(r'#\[cfg\((?:test|any\(\))\)\]\n#\[global_allocator\]\nstatic[^\n]*\n','',s)
        s=s.replace('pub use heme_rt as rt;','pub use crate as rt;').replace('include!("mods.rs");',read(to+'/mods.rs'));open(to+'/mod.rs','w').write(s)
        for f in('bin.rs',lib): 
            if os.path.exists(f'{to}/{f}'): os.remove(f'{to}/{f}')
    # nothing may be reachable from outside, or the compiler takes it for used
    inner=lambda t:re.sub(r'(?m)^(\s*)pub (?=(?:mod|use|fn|struct|const|static|type|trait|enum|union|unsafe|extern)\b)',r'\1pub(crate) ',t)
    root=inner(root)
    for r,_,fs in os.walk(M+'/src'):
        if '/prog_' in r: continue
        for f in fs:
            if f.endswith('.rs'): p=os.path.join(r,f);t=read(p);open(p,'w').write(inner(t))
    # The tests beside the crate see only what is public. As modules they say what they need.
    for p in [D+'/heme-rt/tests/'+x for x in sorted(os.listdir(D+'/heme-rt/tests')) if x!='entry.rs']+[D+'/heme-rt/examples/probe.rs']:
        n='it_'+os.path.basename(p)[:-3];t=re.sub(r'(?<![\w:])heme_rt::','crate::',re.sub(r'#!\[cfg_attr[^\n]*\n|heme_rt::main!\(run\);\n','',read(p)))
        if 'probe' in n: t=re.sub(r'(?m)^fn main\(','fn main_(',t)+'\n#[test]\nfn what_it_needs() {\n    let _ = run;\n}\n'
        open(f'{M}/src/{n}.rs','w').write(t);root+=f'\n#[cfg(test)]\nmod {n};'
    root+='\nmod prog_regex;\nmod prog_hsed;\n#[cfg(not(test))]\nfn main() {\n    // SAFETY: there are no arguments.\n    unsafe { crate::entry::start(0, std::ptr::null()) };\n    std::process::exit(i32::from(prog_hsed::main()));\n}\n'
    open(M+'/src/main.rs','w').write(root)
    c=read(D+'/heme-rt/Cargo.toml');c=re.sub(r'name = "heme-rt"','name = "merged"',c);c=re.sub(r'\[lib\]\n(?:[^\[\n][^\n]*\n)*','',c);open(M+'/Cargo.toml','w').write(c)
class Broken(Exception): pass
STASH=collections.defaultdict(list);KEEP=set();COUNT=[0]   # what was cut, by name, and what was needed after all: (where, name)
MARK='// cut__'
def cut(p,l,a,b,name,ctx):
    """Takes the lines `a` to `b` out of `l` and leaves a mark, so that they can go back to their place."""
    COUNT[0]+=1;m=MARK+str(COUNT[0])
    STASH[name].append((p,m,'\n'.join(l[a:b+1]),ctx));l[a:b+1]=[m]
def context(p,l,i):
    """The type of the `impl` or the module that holds line `i`: how the compiler names the place."""
    ind=len(l[i])-len(l[i].lstrip())
    for k in range(i-1,-1,-1):
        x=l[k]
        if x.strip() and len(x)-len(x.lstrip())<ind and x.rstrip().endswith('{'):
            m=re.match(r'\s*(?:unsafe )?impl\b(?:<.*?>)?\s+(?:.* for )?(?:&(?:mut )?)?(?:\w+::)*(\w+)',x) or re.match(r'\s*(?:pub(?:\([a-z]+\))? )?mod (\w+)',x)
            if m: return m[1]
            ind=len(x)-len(x.lstrip())
    n=os.path.basename(p)[:-3];return os.path.basename(os.path.dirname(p)) if n=='mod' else n
def restore(bad):
    """Puts back what the compiler misses. It takes a function for unused although another unused one that stays calls it."""
    want=set()
    for b in bad:
        for m in re.finditer(r'no (?:variant, associated function, or constant|associated function or constant|associated item|method|function or associated item) named `(?:r#)?(\w+)` found for [^`]*`([^`]*)`',b): want.add((re.sub(r'<.*','',m[2]).split('::')[-1].strip('& '),m[1]))
        # behind an `Arc` or a `Box`: the type inside has the method
        for m in re.finditer(r'(?:method|associated item) named `(?:r#)?(\w+)` found for [^`]*`([^`]*<[^`]*)`',b): want|={(t,m[1]) for t in re.findall(r'\w+',m[2])}
        for m in re.finditer(r'cannot find (?:function|value|type|struct|trait|macro|tuple struct|unit struct|struct, variant or union type|module or crate|constant)[^`]*`(?:r#)?(\w+)`(?: in (?:module|crate|enum|struct|the crate root)? ?`?([^`\n]*)`?)?',b): want.add(((m[2] or '').split('::')[-1],m[1]))
        for m in re.finditer(r'missing: `(\w+)`',b): want.add(('',m[1]))
        for m in re.finditer(r"`[^`]*?(\w+)(?:<[^`]*)?>?` is not an iterator",b): want.add((m[1],''))
    n=0
    # an `impl` that was cut as a whole, of a type that looked as if it were never made
    for ctx,x in want:
        for e in [e for e in STASH.get(ctx,[]) if e[3]=='impl' and (not x or re.search(r'\b(?:fn|const) (?:r#)?'+x+r'\b',e[2]) or any(re.search(re.escape(y[1])+r'(?!\d)',e[2]) for y in STASH.get(x,[])))]:
            t=open(e[0]).read()
            if e[1]+'\n' not in t+'\n': continue
            open(e[0],'w').write(re.sub(re.escape(e[1])+r'(?!\d)',lambda _:e[2],t,count=1));STASH[ctx].remove(e);KEEP.add(('impl',ctx));n+=1
    for ctx,x in want:
        have=STASH.get(x,[]);take=[e for e in have if e[3]==ctx] or have
        for e in take:
            t=open(e[0]).read()
            if e[1]+'\n' not in t+'\n': continue
            open(e[0],'w').write(re.sub(re.escape(e[1])+r'(?!\d)',lambda _:e[2],t,count=1));have.remove(e);KEEP.add((e[3],x));n+=1
    return n
def hollow(found):
    """Cuts the own functions of types that are never made: the compiler does not name those one by one."""
    dead_={t for f,i,c,t in found if re.match(r'[A-Z]\w*$',t)};n=0
    for r,_,fs in os.walk(D+'/heme-rt/src'):
        for f in fs:
            if not f.endswith('.rs'): continue
            p=os.path.join(r,f);l=read(p).split('\n');gone=[]
            for k,x in enumerate(l):
                m=re.match(r'impl(?:<[^>]*>)? (?:\w+::)*(\w+)(?:<[^{]*>)? \{$',x)
                if m and m[1] in dead_ and ('impl',m[1]) not in KEEP: gone.append((*item(l,k),m[1]))
            for a,b,t in reversed(gone): cut(p,l,a,b,t,'impl');n+=1
            if gone: open(p,'w').write('\n'.join(l))
    return n
def lines(p):
    """The lines of a file, and where each line of its copy without attributes for unused code stands."""
    l=read(p).split('\n');at=[];b=0
    for x in bare(read(p)).split('\n'):
        while l[b]!=x: b+=1
        at.append(b);b+=1
    return l,at
def unname(gone):
    """Takes names that are no more out of the `use` lists."""
    n=0
    for f,i,t in sorted(set(gone),key=lambda x:(x[0],-x[1])):
        t=t.split(' as ')[0].split('::')[-1].strip()
        if f.startswith('src/prog_'):
            d=f.split('/')[1][5:];p=f'{D}/{d}/src/mods.rs' if f.endswith('/mod.rs') else f'{D}/{d}/src/'+f.split('/',2)[2]
            l=read(p).split('\n');ks=[k for k,x in enumerate(l) if re.search(r'\buse\b.*\b'+t+r'\b',x)]
        else:
            p=D+'/heme-rt/src/'+('lib.rs' if f=='src/main.rs' else f[4:]);l,at=lines(p);ks=[at[i-1]]
        for k in ks:
            x=l[k];whole=re.match(r'\s*(pub(\([a-z]+\))? )?use [\w:]+( as \w+)?;\s*$',x)
            y='' if whole else re.sub(r'(?<![\w:])(?:r#)?'+t+r'\b(?: as \w+)?,? ?','',x,count=1)
            if y!=x: n+=1;l[k]=re.sub(r',? ?\}','}',y) if '{' in y else y
        open(p,'w').write('\n'.join(l))
    return n
def dead(target,tests):
    a=[*paths.CARGO,'check','--message-format','json','--target',target]+(['--profile','test','--bin','merged'] if tests else ['--bin','merged'])
    q=subprocess.run(a,cwd=M,capture_output=True,text=True,env=dict(os.environ));o=set();bad=[];gone=[]
    for l in q.stdout.split('\n'):
        if not l.startswith('{'): continue
        m=json.loads(l).get('message')
        if not isinstance(m,dict): continue
        if m['level']=='error':
            bad.append(m['rendered'])
            if (m.get('code') or {}).get('code')=='E0432': bad+=['cannot find value `'+re.split(r'::| as ',x['text'][0]['text'][x['column_start']-1:x['column_end']-1])[-1].strip()+'`' for x in m['spans'] if x['is_primary'] and x['file_name'].startswith('src/it_')];gone+=[(x['file_name'],x['line_start'],x['text'][0]['text'][x['column_start']-1:x['column_end']-1]) for x in m['spans'] if x['is_primary'] and not x['file_name'].startswith('src/it_')]
            elif (m.get('code') or {}).get('code'): gone.append(None)
        if (m.get('code') or {}).get('code')=='dead_code':
            for s in m['spans']:
                if s['is_primary'] and not s['file_name'].startswith(('src/prog_','src/it_')): o.add((s['file_name'],s['line_start'],s['column_start'],s['text'][0]['text'][s['column_start']-1:s['column_end']-1] if s['text'] else ''))
    if bad or q.returncode and not o: raise Broken(target,bad,gone,q.stderr[-3000:])
    return o
def item(l,i):
    """First and last line of the item whose name is on line `i`."""
    a=i
    while a>0 and re.match(r'\s*(#\[|///|//|unsafe\b.*\{$)',l[a-1]) and not l[a-1].lstrip().startswith(('//!',MARK)): a-=1
    depth=0;j=i;semi=re.match(r'\s*(?:pub(?:\([a-z ]+\))? )?(?:const(?! fn)(?! unsafe)|static|type)\b',l[i])
    while j<len(l):
        s=re.sub(r'"(?:\\.|[^"\\])*"|b?\'(?:\\.|[^\'\\])\'|//.*','',l[j])
        for ch in s:
            if ch in '{([': depth+=1
            elif ch in '})]':
                depth-=1
                if depth==0 and ch=='}' and not semi: return a,j
            elif ch==';' and depth==0: return a,j
            elif ch==',' and depth==0 and not re.match(r'\s*(pub(\([a-z]+\))? )?(const |unsafe |async )*(fn|struct|enum|const|static|type|trait|union)\b',l[i]): return a,j
        j+=1
    return None
def within(l,i):
    """The name of the trait whose body holds line `i`."""
    depth=0
    for j in range(i-1,-1,-1):
        t=re.sub(r'"(?:\\.|[^"\\])*"|//.*','',l[j]);depth+=t.count('}')-t.count('{')
        if depth<0:
            m=re.match(r'\s*(?:pub(?:\([a-z]+\))? )?trait (\w+)',l[j]);return m and m[1]
    return None
def cutimpls(methods):
    """Takes the methods, pairs of a trait and a name, out of all impls."""
    n=0
    for r,_,fs in os.walk(D+'/heme-rt/src'):
        for f in fs:
            if not f.endswith('.rs'): continue
            p=os.path.join(r,f);l=read(p).split('\n');at=None;depth=0;gone=[]
            for i,x in enumerate(l):
                m=re.match(r'\s*impl(?:<.*?>)? (?:\w+::)*(\w+)(?:<.*>)? for .*\{$',x)
                if m and at is None: at=m[1];depth=0
                if at:
                    q=re.match(r'\s*(?:unsafe )?fn (\w+)',x)
                    if q and depth==1 and (at,q[1]) in methods and ('trait '+at,q[1]) not in KEEP: gone.append((*item(l,i),q[1],'trait '+at))
                    t=re.sub(r'"(?:\\.|[^"\\])*"|//.*','',x);depth+=t.count('{')-t.count('}')
                    if depth==0: at=None
            for a,b,x,w in reversed(gone): cut(p,l,a,b,x,w);n+=1
            if gone: open(p,'w').write('\n'.join(l))
    return n
KIND=re.compile(r'\s*(?:pub(?:\([a-z ]+\))? )?(?:const |unsafe |async |extern "C" )*(fn|struct|enum|const|static|type|trait|union)\b')
def types(found):
    """Cuts types that only their own `impl`s name, with those. The compiler may call a type unused that a signature still needs."""
    texts={}
    for d in('heme-rt/src','regex/src','hsed/src'):
        for r,_,fs in os.walk(D+'/'+d):
            for f in fs:
                if f.endswith('.rs'): texts[os.path.join(r,f)]=read(os.path.join(r,f)).split('\n')
    n=0
    for f,i,c,t in sorted(found):
        if not re.match(r'[A-Z]\w*$',t): continue
        own=[];else_=0
        for p,l in texts.items():
            if not any(t in x for x in l): continue
            skip=set()
            for k,x in enumerate(l):
                if k in skip: continue
                if re.match(r'(?:pub(?:\([a-z]+\))? )?(?:struct|enum|union|trait|type) '+t+r'\b',x) or re.match(r'(?:unsafe )?impl\b[^{]*?(?:for )?(?<![\w<])(?:\w+::)*'+t+r'\b(?:<[^{]*>)?\s*(?:where[^{]*)?\{',x) and not re.search(r'\b'+t+r'\b.* for ',x):
                    a=item(l,k);own.append((p,*a));skip|=set(range(a[0],a[1]+1))
                elif re.match(r'(?:\w+::)*\w+! ?[({]'+t+r'[)}];?$',x): own.append((p,k,k));skip.add(k)
            for k,x in enumerate(l):
                if k in skip or not re.search(r'\b'+t+r'\b',x) or re.match(r'\s*//',x): continue
                if re.match(r'\s*(?:pub(?:\([a-z]+\))? )?use\b',x) or re.match(r'\s*[\w, ]+,?$',x) and x.strip().endswith(','): continue
                else_+=1
        if else_ or not own: continue
        for p,a,b in sorted(own,key=lambda q:(q[0],-q[1])): del texts[p][a:b+1];n+=1
        for p in {q[0] for q in own}: open(p,'w').write('\n'.join(texts[p]))
    return n
def edit(found,how):
    json.dump(sorted(found),open(D+'/found.json','w'));n=0;by=collections.defaultdict(set);left=[];methods=set()
    for f,i,c,t in found: by[f].add((i,t))
    for f,its in by.items():
        p=D+'/heme-rt/src/'+('lib.rs' if f=='src/main.rs' else f[4:]);l=read(p).split('\n');src=bare(read(p)).split('\n')
        # the lines of the merged copy are those without the attributes `bare` took out
        k=[i for i,x in enumerate(l)];at=[];b=0
        for x in src:
            while l[b]!=x: b+=1
            at.append(b);b+=1
        for i,t in sorted(its,reverse=True):
            i=at[i-1]
            if not KIND.match(l[i]) or how=='cut' and re.search(r'\b(struct|enum|union|trait|type)\b',KIND.match(l[i])[0]): left.append((f,i+1,l[i].strip()[:100]));continue
            r=item(l,i)
            if r is None: left.append((f,i+1,l[i].strip()[:100]));continue
            if how=='cut':
                t=within(l,i)
                if t: methods.add((t,re.search(r'fn (\w+)',l[i])[1]))
                nm=re.search(r'(?:\bfn|\bconst(?! (?:unsafe )?(?:extern "C" )?fn\b)|\bstatic)(?: mut)? (?:r#)?(\w+)',l[i])[1]
                ctx=context(p,l,i)
                if (ctx,nm) in KEEP: continue
                cut(p,l,r[0],r[1],nm,ctx)
            elif '#[cfg(test)]' not in l[r[0]:i]: l.insert(r[0],'#[cfg(test)]')
            else: continue
            n+=1
        open(p,'w').write('\n'.join(l))
    if methods: n+=cutimpls(methods)
    for r,_,fs in os.walk(D+'/heme-rt/src'):
        for f in fs:
            if f.endswith('.rs') and 'facade' not in f:
                q=subprocess.run(['rustfmt','--edition','2024','--config','skip_children=true','--emit','stdout',os.path.join(r,f)],capture_output=True,text=True)
                if 'error' in q.stderr and 'delimiter' in q.stderr or 'expected' in q.stderr: raise SystemExit(f'cut wrongly: {r}/{f}\n'+q.stderr[:1500])
    return n,left
def save(turn): pickle.dump((turn,dict(STASH),KEEP,COUNT),open(D+'/state.new','wb'));os.replace(D+'/state.new',D+'/state.pkl')
def main():
    # The work can stop after some turns (`--turns N`, exit status 3) and go on later: what was cut is kept in a file.
    os.makedirs(M,exist_ok=True);start=0;stop=int(sys.argv[sys.argv.index('--turns')+1]) if '--turns' in sys.argv else 999;t0=time.time()
    if os.path.exists(D+'/state.pkl'):
        start,st,k,c=pickle.load(open(D+'/state.pkl','rb'));STASH.update(st);KEEP.update(k);COUNT[0]=c[0]
    elif os.path.exists(D+'/found0.json'):
        o={tuple(x) for x in json.load(open(D+'/found0.json'))};merge('all');n,left=edit(o,'cut');n+=hollow(o);print('turn 0 again from found0.json',len(o),'removed',n,flush=True);start=1;save(1)
    for turn in range(start,120):
        if turn>start: save(turn);print('   seconds',round(time.time()-t0),flush=True);t0=time.time()
        if turn-start>=stop: sys.exit(3)
        try:
            merge('all');o=None
            for t in TARGETS: q=dead(t,False)&dead(t,True);o=q if o is None else o&q
        except Broken as e:
            t,bad,gone,err=e.args
            k=restore(bad);g=[x for x in gone if x]
            if g: k+=unname(g)
            if k: print('turn',turn,t,'put back, or names taken out:',k,flush=True);continue
            if gone and None not in gone and unname(gone): print('turn',turn,t,'names that are no more:',len(gone),flush=True);continue
            print(''.join(bad[:12]) or err);raise SystemExit('does not compile: '+t)
        n,left=edit(o,'cut');n+=hollow(o);m=types(o) if not n else 0
        print('turn',turn,'unused everywhere',len(o),'removed',n,'types',m,'other',len(left),flush=True)
        if not n and not m: [print('  left',*x) for x in left];break
    for r,_,fs in os.walk(D+'/heme-rt/src'):
        for f in fs:
            if f.endswith('.rs'):
                p=os.path.join(r,f);t=read(p);u=re.sub(r'(?m)^// cut__\d+\n?','',t)
                if u!=t: open(p,'w').write(u)
    # what only tests use
    merge('');o=None
    for t in TARGETS: q=dead(t,False);o=q if o is None else o&q
    merge('all');print('only tests use',len(o));json.dump(sorted(o),open(D+'/only_tests.json','w'),indent=0)
if __name__=='__main__': main()
