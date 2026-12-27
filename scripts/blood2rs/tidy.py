"""tidy.py CRATE: looks at unused items and imports for two systems, with and without tests. What nobody uses goes; what only one system or only the
tests use gets an `allow` with that reason on the item. Ends when nothing new is found."""
import sys,os,re,json,subprocess,collections
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)));sys.argv=[sys.argv[0],sys.argv[1]];import prune,paths
R=os.path.abspath(sys.argv[1]);T={'mac':'aarch64-apple-darwin','linux':'x86_64-unknown-linux-gnu'};CF=[(s,t) for s in T for t in(0,1)]
env=dict(os.environ)
def run(s,t):
    q=subprocess.run([*paths.CARGO,'check','--lib','--target',T[s],'--message-format','json',*(['--profile','test'] if t else [])],cwd=R,env=env,capture_output=True,text=True);o={};err=[]
    for l in q.stdout.split('\n'):
        if not l.startswith('{'): continue
        m=json.loads(l).get('message')
        if not isinstance(m,dict): continue
        k=(m.get('code') or {}).get('code')
        if m['level']=='error': err.append(m['rendered'])
        if k in('dead_code','unused_imports'):
            for x in m['spans']:
                if x['is_primary']: o[(k,x['file_name'],x['line_start'],x['column_start'],x['text'][0]['text'][x['column_start']-1:x['column_end']-1])]=m['message']
    if err: print(''.join(err[:6]));sys.exit(f'does not compile: {s} {t}')
    return o
for turn in range(12):
    res={c:run(*c) for c in CF};every=set().union(*res.values());by=collections.defaultdict(list);n=collections.Counter()
    for e in every:
        where=[c for c in CF if e in res[c]];by[e[1]].append((e,where))
    TEXT={}
    for a_,_,fs in os.walk(R):
        if '/target' in a_: continue
        for f in fs:
            if f.endswith('.rs'): TEXT[f'{a_}/{f}']=re.sub(r'//[^\n]*','',open(f'{a_}/{f}').read())
    WORDS=collections.Counter(w for z in TEXT.values() for w in re.findall(r'\w+',z))
    for f,es in by.items():
        p=R+'/'+f;l=open(p).read().split('\n')
        for (k,_,i,col,name),w in sorted(es,key=lambda x:(-x[0][2],-x[0][3])):
            i-=1
            if k=='unused_imports':
                if len(w)==4:
                    x=l[i];t=name.split(' as ')[0].split('::')[-1].strip('{} ;')
                    if re.match(r'\s*(pub(\([a-z]+\))? )?use [\w:]+(::\*)?( as \w+)?;\s*$',x): del l[i]
                    else:
                        y=x[:col-1]+x[col-1+len(name):];y=re.sub(r'\{\s*,\s*','{',y);y=re.sub(r',\s*,',',',y);y=re.sub(r',?\s*\}','}',y)
                        if re.search(r'use [\w:]*\{\};',y): del l[i]
                        else: l[i]=y
                    n['import gone']+=1
                elif 'allow(unused_imports' not in l[i-1]:
                    j=i
                    while not re.match(r'\s*(pub(\([a-z]+\))? )?use\b',l[j]): j-=1
                    if 'allow(unused_imports' not in l[j-1]: l.insert(j,re.match(r'\s*',l[j])[0]+'#[allow(unused_imports, reason = "not every system and not every build needs all of them")]');n['import allowed']+=1
                continue
            isitem=prune.KIND.match(l[i]);only='only the tests use it' if {c for c in w}=={('mac',0),('linux',0)} else 'only the tests on some systems use it' if ('mac',0) in w and ('linux',0) in w else 'macOS does not use it' if ('mac',0) in w else 'only macOS uses it'
            # an item that a system does not have at all is seen as used there: look at what its `cfg` says
            head=l[max(0,i-6):i];lin=any(re.search(r'cfg\(target_os = "linux"\)|cfg\(not\(target_os = "macos"\)\)',h) for h in head);mac=any('cfg(target_os = "macos")' in h for h in head)
            full=len(w)==4 or lin and w==[('linux',0),('linux',1)] or mac and w==[('mac',0),('mac',1)]
            nm=re.search(r'(?:\bfn|\bconst(?! (?:unsafe )?(?:extern "C" )?fn\b)|\bstatic|\bstruct|\benum)(?: mut)? (?:r#)?(\w+)',l[i]);alone=nm and WORDS[nm[1]]==1
            if full and isitem and alone and isitem[1] in('fn','const','static','struct','enum'):
                r=prune.item(l,i)
                if r: del l[r[0]:r[1]+1];n['gone']+=1;continue
            ind=re.match(r'\s*',l[i])[0]
            if 'allow(dead_code' in l[i-1]: continue
            l.insert(i,f'{ind}#[allow(dead_code, reason = "{"Blood has it, and nothing here uses it" if full else only}")]');n['allowed']+=1
        open(p,'w').write('\n'.join(l))
    print('turn',turn,{f'{s}{"-test" if t else ""}':len(res[(s,t)]) for s,t in CF},dict(n),flush=True)
    if not n: break
