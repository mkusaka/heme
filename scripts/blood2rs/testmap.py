"""testmap.py UPSTREAM_DIR RUST_SRC [NEXTEST_LOG]: every upstream test and the Rust test that it became, as a table for the docs."""
import os,re,sys
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)));sys.setrecursionlimit(20000)
import b2r,paths
P=paths.PINNED
up,rs=sys.argv[1],sys.argv[2];log=open(sys.argv[3]).read() if len(sys.argv)>3 else None
have={}
for d,_,fs in os.walk(rs):
    for f in fs:
        if f.endswith('.rs'):
            t=open(os.path.join(d,f)).read()
            for m in re.finditer(r'#\[test\]\s*(?:#\[[^\]\n]*\]\s*)*fn (\w+)',t): have.setdefault(m[1],[]).append(os.path.relpath(os.path.join(d,f),rs))
passed=set(re.findall(r'PASS \[[^\]]*\] \S+ (?:\S+::)?(\w+)',log)) if log else None
rows=[];lost=[];seen=set()
for d,_,fs in sorted(os.walk(P+up)):
    for f in sorted(fs):
        if not f.endswith('.blood') or f=='package.blood': continue
        p=os.path.join(d,f);x=b2r.cached('x',[p])[0][1];n=0;to=set()
        for it in x[0]:
            if it.k!='test': continue
            s=b2r.snake(it.name);n+=1
            if s in have and (passed is None or s in passed): to|=set(have[s]);seen.add(s)
            else: lost.append((os.path.relpath(p,P),it.name,'not passed' if s in have else 'missing'))
        if n: rows.append((os.path.relpath(p,P+up),', '.join(sorted(to)),n))
print('| Upstream | Rust | Tests |\n| --- | --- | --- |')
for a,b,n in rows: print(f'| `{a}` | `{b}` | {n} |')
status = 'passing' if log is not None else 'matching'
print(f'\n{sum(r[2] for r in rows)} upstream tests, {len(lost)} without a {status} Rust test, {len(set(have)-seen)} Rust tests without an upstream test')
for l in lost: print('LOST',*l)
for x in sorted(set(have)-seen): print('EXTRA',x,have[x])
