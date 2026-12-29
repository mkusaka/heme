"""CPU time of each pattern of benchmarks/patterns in Blood, Rust and Grace, in turns, without the start and the making of the input (the pattern `none`).

    patterns.py DIR OUT.json

DIR holds the programs `blood` (benchmarks/patterns/blood), `rust` (patterns.rs, overflow checks on), `grace` and `checked` (grace/patterns.grace, without and with --checked-arith)."""
import os,resource,statistics as st,subprocess,sys,json
B=sys.argv[1]
N='count copy sum dot largest sorted find_loop load4 keys push groups short_texts lines words sort_numbers chars wide'.split()
who=[('blood','blood',''),('rust plain','rust','.plain'),('rust idiomatic','rust','.better'),('grace plain','grace','.plain'),('grace idiomatic','grace','.better'),('grace plain, checked','checked','.plain'),('grace idiomatic, checked','checked','.better')]
def run(p,n,r):
    rd,wr=os.pipe(); pid=os.fork()
    if pid==0: os.dup2(wr,2); os.dup2(wr,1); os.close(rd); os.execv(p,[p,n,str(r)])
    os.close(wr); out=b''
    while x:=os.read(rd,4096): out+=x
    os.close(rd); _,s,u=os.wait4(pid,0); assert s==0,(p,n,r,out); return u.ru_utime+u.ru_stime,out.strip()
base={p:st.median(run(f'{B}/{p}','none',1)[0] for _ in range(9)) for p in('blood','rust','grace','checked')}
print('start and input, ms:',{k:round(v*1000,1) for k,v in base.items()})
rows=[]
for n in N:
    # enough runs that Blood takes about 60 ms
    r=1
    while (t:=run(f'{B}/blood',n,r)[0]-base['blood'])<0.03 and r<4000: r=min(r*4,4000)
    r=max(1,min(4000,int(r*0.06/max(t,1e-4))))
    v={w:[] for w,_,_ in who}; outs=set()
    for i in range(11):
        k=i%len(who)
        for w,p,s in who[k:]+who[:k]:
            t,o=run(f'{B}/{p}',n+s,r); v[w].append(t-base[p]); outs.add(o)
    assert len(outs)==1,(n,outs)
    m={w:st.median(x) for w,x in v.items()}; rows.append((n,r,m))
    print(f"{n:13} runs {r:5} blood {m['blood']*1000:6.1f} ms | "+' | '.join(f"{w} {m[w]/m['blood']:.2f}" for w,_,_ in who[1:]),flush=True)
json.dump(rows,open(sys.argv[2],'w'))
