"""loose.py NAME CRATE/src SOURCE_DIR..: conds.py for a translation that writes conditions in the ways of Rust.

Each way below says how many conditions of the source it stands for. What is left over after that is printed, with both
numbers, and has to be read."""
import re,sys,os,collections
import conds as k, check as c
WAYS=[  # (name, what it looks like, conditions that it stands for)
 ('range.contains',r'\.\.=?[^;{}]{0,60}?\)\s*\.contains\(',1),
 ('then',r'\.then(?:_some)?\(',1),('is_some_and',r'\.(?:is_some_and|is_ok_and|is_none_or|map_or|map_or_else|filter|and_then|take_while|skip_while|retain)\(',1),
 ('min/max',r'\.(?:min|max|clamp)\(',1),('saturating',r'\.saturating_\w+\(',1),('unwrap_or',r'\.(?:unwrap_or(?:_else|_default)?|ok_or(?:_else)?|or_else|or)\(',1),
 ('iterator',r'\.(?:any|all|find|position|rposition|find_map|starts_with|ends_with|eq_ignore_ascii_case|strip_prefix|strip_suffix|split_once|get|checked_\w+|cmp|then_with|is_ascii_\w+)\(',1),
 ('usize::from',r'(?:u8|u16|u32|u64|usize|i8|i32|i64)::from\((?!b\')',1),
]
def total(k_): return k_['if']+k_['while']+k_['loop']+k_['&&']+k_['||']
def alternatives(t):
    """`matches!(x, A | B)` and arms `A | B =>`: one `||` for each bar"""
    n=0
    for m in re.finditer(r'matches!\(',t):
        d=1;i=m.end()
        while i<len(t) and d: d+=(t[i]=='(')-(t[i]==')');n+=t[i]=='|' and t[i-1]!='|' and t[i+1]!='|';i+=1
    return n
def main(a):
    name,src,*dirs=a;S=c.sources(dirs);R=k.rust_text(src);left=[];expl=[];same=0;ways=collections.Counter()
    for n,f in S.items():
        z=next((R[q] for q in c.keys(n) if q in R),None)
        if not z: continue
        t=c.TEXT[n].rstrip()+'\n';t=re.sub(r'(?s)\n\}\n.*','\n}\n',t) if '\n}\n' in t else t.split('\n\n')[0]
        z=sorted(z,key=lambda q:-c.score(os.path.relpath(q[0],src)[:-3].replace('/','::')+'::x',f))[0]
        rs=re.sub(r'//[^\n]*','',z[1]);x,y=k.count(t,True),k.count(z[1],False);d=total(y)-total(x)
        if d==0 and x['!']<=y['!']: same+=1;continue
        have={}
        for w,rx,v in WAYS:
            r=len(re.findall(rx,rs))-len(re.findall(rx.replace('::from','_'),k.flat(t)))-(len(re.findall(r'std\.num\.(?:min|max|clamp)|\bsaturating_',t)) if w in('min/max','saturating') else 0)
            if r>0: have[w]=r
        v=alternatives(rs)
        if v: have['matches']=v
        v=len(re.findall(r'\?[;)\n.]',rs))-len(re.findall(r'\?[;)\n. ]',k.flat(t)))
        if v>0: have['?']=v
        m=len(re.findall(r'\bmatch\b',rs))-len(re.findall(r'\bmatch\b',k.flat(t)))
        if m>0: have['match']=len(re.findall(r'=>',rs))-len(re.findall(r'=>',k.flat(t)))
        room=sum(have.values())
        if d<0 and -d<=room and x['!']<=y['!']+sum(1 for _ in re.finditer(r'!=',rs)):
            for w in have: ways[w]+=1
            expl.append((d,n,dict(x),dict(y),have))
            continue
        left.append((d,n,dict(x),dict(y),have))
    print(same,'functions with as many conditions,',len(left),'to read; explained by',dict(ways))
    for d,n,x,y,h in sorted(expl): print(f'~{-d}',n,' '.join(f'{q} {x.get(q,0)}->{y.get(q,0)}' for q in('if','while','loop','&&','||','!','else','match','return') if x.get(q,0)!=y.get(q,0)),h or '')
    for d,n,x,y,h in sorted(left): print(f'{d:+}',n,' '.join(f'{q} {x.get(q,0)}->{y.get(q,0)}' for q in('if','while','loop','&&','||','!','else','match','return') if x.get(q,0)!=y.get(q,0)),h or '')
if __name__=='__main__': main(sys.argv[1:])
