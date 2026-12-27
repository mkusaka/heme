"""stdcover.py USED..: the upstream tests of std that call what the programs with these `used` lists reach, and which of them heme-rt has."""
import sys,re,os,glob,collections,subprocess,shutil,json
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)));sys.setrecursionlimit(20000)
import b2r,paths
D=os.path.dirname(paths.HERE)+'/';S=paths.PINNED+'std/'
def main():
    T=D+'tmp_rt';shutil.rmtree(T,ignore_errors=True);shutil.copytree(D+'heme-rt/src',T+'/src');os.makedirs(T+'/used',exist_ok=True)
    subprocess.run([sys.executable,os.path.dirname(os.path.abspath(__file__))+'/genrt.py',T]+sys.argv[1:],capture_output=True)
    reach={l.strip() for l in open(T+'/src/made/names.txt') if l.strip()};direct=set()
    for u in sys.argv[1:]: direct|={l.strip() for l in open(u) if l.strip() and not l.startswith(('type ','const ','layer ','service '))}
    reach|=direct;reach={r for r in reach if r.startswith('std.')}
    short=collections.defaultdict(set)
    for r in reach: short[r.split('.')[-1]].add(r)
    have={}
    for d in('src','tests'):
        for r,_,fs in os.walk(D+'heme-rt/'+d):
            for f in fs:
                if f.endswith('.rs'):
                    for m in re.finditer(r'#\[test\]\s*(?:#\[[^\n]*\]\s*)*fn (\w+)',open(os.path.join(r,f)).read()): have[m[1]]=f
    rows=[];unread=[]
    for f in sorted(glob.glob(S+'**/*_tests.blood',recursive=True)):
        try: its=b2r.cached('x',[f])[0][1][0]
        except Exception as x: unread.append(os.path.relpath(f,S));continue
        helpers={i.name.split('.')[-1]:i for i in its if i.k=='fn'}
        def paths(n,seen):
            for q in b2r.walk(n):
                if q.k!='call': continue
                p=[];e=q.f
                while e.k=='dot': p.insert(0,e.name);e=e.e
                if e.k=='name': p.insert(0,e.v)
                full='.'.join(p)
                if full in reach: yield full
                elif q.f.k=='dot' and not full.startswith('std.') and q.f.name in short:
                    for r in short[q.f.name]: yield '?'+r
                if len(p)==1 and p[0] in helpers and p[0] not in seen: seen.add(p[0]);yield from paths(helpers[p[0]].body,seen)
        n=hit=ok=0;fs=set();miss=[]
        for i in its:
            if i.k!='test': continue
            n+=1;c={x for x in paths(i.body,set()) if not x.startswith('?')}
            if c:
                hit+=1;fs|=c;s=b2r.snake(i.name)
                if s in have: ok+=1
                else: miss.append(i.name)
        if hit: rows.append((os.path.relpath(f,S),n,hit,ok,len(fs),miss))
    print('reached functions of std:',len(reach),'named by the programs:',len(direct))
    rows.sort(key=lambda r:-(r[2]-r[3]))
    for r in rows: print(f'{r[0]}: {r[1]} tests, {r[2]} call a reached function by its path, {r[3]} of these are in heme-rt')
    print('sum: tests',sum(r[1] for r in rows),'relevant',sum(r[2] for r in rows),'in heme-rt',sum(r[3] for r in rows),'| not read:',unread)
    json.dump(rows,open(D+'stdcover.json','w'))
if __name__=='__main__': main()
