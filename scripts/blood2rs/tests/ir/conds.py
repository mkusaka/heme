"""conds.py NAME ROOT/src SOURCE_DIR.. [-k]: counts the conditions of every function in both sources: if, while, &&, ||, !, assert.

The translation keeps them, so another number means that one was lost, added or written in another way. This needs no IR
and no compiler, so it covers functions that no test reaches, too."""
import sys,re,os,glob,collections
import check as c
TOK=re.compile(r'''//[^\n]*|/\*.*?\*/|b?r(\#*)".*?"\1|b?"(?:\\.|[^"\\])*"|b?'(?:\\.[^']*|[^'\\])'|'\w+|[A-Za-z_]\w*!?|\d[\w.]*|&&|\|\||[=!<>]=|\.\.=?|->|=>|<<|>>|::|.''',re.S)
MUST=('if','while','&&','||','assert','else','continue','for','loop')   # as many here as there; of `!`, return, break and match not fewer
KINDS=('if','while','&&','||','!','assert','else','return','break','continue','for','loop','match','==','!=','<=','>=')
def flat(t):
    """Blood source without the text of its strings; the code inside of `${..}` stays, and can hold strings itself"""
    o=[];i=0;st=[]   # st: the depth of braces of each `${` around the place
    def text(i):
        while t[i]!='"':
            if t[i]=='\\': i+=2;continue
            if t.startswith('$$',i): i+=2;continue
            if t.startswith('${',i): o.append(' (');st.append(0);return i+2
            i+=1
        o.append('""');return i+1
    while i<len(t):
        c=t[i]
        if t.startswith('//',i): i=(t.find('\n',i)+len(t)+1)%(len(t)+1) if '\n' in t[i:] else len(t);continue
        m=re.compile(r'r(#*)"').match(t,i)
        if m and not (i and (t[i-1].isalnum() or t[i-1]=='_')): i=t.index('"'+m[1],m.end())+1+len(m[1]);o.append('""');continue
        m=re.compile(r"'(?:\\.[^']*|[^'\\])'").match(t,i)
        if m: o.append("0");i=m.end();continue
        if c=='"': i=text(i+1);continue
        if st and c=='{': st[-1]+=1
        if st and c=='}':
            if st[-1]==0: st.pop();o.append(') ');i=text(i+1);continue
            st[-1]-=1
        o.append(c);i+=1
    return ''.join(o)
def count(t,blood):
    k=collections.Counter();prev='';st=[];ts=[m[0] for m in TOK.finditer(flat(t) if blood else t) if not m[0].isspace() and not m[0].startswith(('//','/*'))]
    for i,x in enumerate(ts):
        if x in('(','[','{'): st.append('m' if prev=='matches!' else x)
        elif x in(')',']','}') and st: st.pop()
        if blood and x=='for' and st[-1:]==['[']: pass   # `[x + 1 for x in xs]`
        elif x=='if' and st[-1:]==['m']: k['&&']+=1   # `matches!(x, Some(v) if v > 1)`
        elif x in('if','while','else','return','break','continue','for','loop','match','==','!=','<=','>='): k[x]+=1
        elif blood and x=='~': k['!']+=1
        elif blood and x=='requires': k['assert']+=1
        elif x=='&&':   # not `&&x`
            if prev and re.match(r"[\w)\]}'\"?]",prev[-1]) and prev not in('in','return','='): k[x]+=1
        elif x=='||':   # not the closure without parameters
            if prev and (re.match(r"[\w)\]}'\"?]",prev[-1]) and prev not in('move','return','=>','=')): k[x]+=1
        elif x=='!' and not (prev and ts[i+1:i+2]==['=']): k['!']+=1
        elif re.match(r"'find_\d+(__)?$",x) and ts[i+1:i+2]==[':']: k['else']+=1   # `for .. else`
        elif x in('assert','assert!','assert_eq!','assert_ne!'): k['assert']+=1
        prev=x
    return k
def rust_text(root):
    """{(type or '', name): [(file, text)]}"""
    o=collections.defaultdict(list)
    for f in glob.glob(root+'/**/*.rs',recursive=True):
        if '/tests/' in f: continue
        s=open(f).read();ty='';d=0;p=0;fn=None;ts=[m for m in TOK.finditer(s) if not m[0].isspace() and not m[0].startswith(('//','/*'))]
        i=0
        while i<len(ts):
            x=ts[i][0]
            if x=='impl' and d==0:
                j=i
                while ts[j][0]!='{': j+=1
                w=re.sub(r'<.*?>','',re.sub(r'<[^<>]*>','',s[ts[i].end():ts[j].start()])).split(' for ')[-1];ty=re.findall(r'\w+',w)[-1];tyd=d;i=j;d+=1
            elif x in('(','['): p+=1
            elif x in(')',']'): p-=1
            elif x=='{': d+=1
            elif x=='}':
                d-=1
                if d==0: ty=''
                if fn and d==fn[1]: o[fn[0]].append((f,s[fn[2]:ts[i].end()]));fn=None
            elif x=='fn' and fn is None and re.match(r'\w',ts[i+1][0]): fn=((ty,ts[i+1][0]),d,ts[i].start())
            elif x==';' and fn and d==fn[1] and p==0: fn=None
            i+=1
    return o
def main(a):
    show='-k' in a;a=[x for x in a if x!='-k'];name,src,*dirs=a
    S=c.sources(dirs);R=rust_text(src);res=[];none=[];D=collections.Counter()
    for n,f in S.items():
        z=next((R[k] for k in c.keys(n) if k in R),None)
        if not z: none.append(n);continue
        t=c.TEXT[n].rstrip()+'\n';t=re.sub(r'(?s)\n\}\n.*','\n}\n',t) if '\n}\n' in t else t.split('\n\n')[0]
        z=sorted(z,key=lambda q:-c.score(os.path.relpath(q[0],src)[:-3].replace('/','::')+'::x',f))
        x,y=count(t,True),count(z[0][1],False);d={k:(x[k],y[k]) for k in KINDS if x[k]!=y[k]}
        if d.get('return',(0,0))[0]-d.get('return',(0,0))[1]==1 and re.search(r'\breturn\b[^\n]*\n\}\n$',t): del d['return']   # a `return` at the end is the value there
        res.append((n,d))
        for k in d: D[k,y[k]-x[k]]+=1
    if not res: sys.exit('no function was compared: is SOURCE_DIR relative to the sources of Blood (pkg/regex)?')
    print(len(res),'functions compared,',len(none),'not found;',sum(not d for _,d in res),'without a difference')
    for k in KINDS: print(f'  {k:7}',' '.join(f'{v:+}:{q}' for (a,v),q in sorted(D.items()) if a==k))
    al=[e for e in c.allowed(name) if e[1]=='COND'];bad=[]
    from fnmatch import fnmatchcase as fm
    for n,d in res:
        q={k:v for k,v in d.items() if k in MUST or k in('!','return','break','match') and v[1]<v[0]}
        if q:
            e=next((e for e in al if fm(n,e[0])),None)
            if e: e[4]+=1
            else: bad.append((n,q))
    print('lost or added conditions:',len(bad))
    for n,q in bad: print('  ',n,'  '.join(f'{k} {a}->{b}' for k,(a,b) in q.items()))
    for e in al: print('allowed',e[4],'|',' | '.join(e[:4])) if e[4] else print('NO LONGER NEEDED',' | '.join(e[:4]))
    if none: print('not found:',none[:40])
    if show:
        for n,d in res:
            if d: print(n,'  '.join(f'{k} {a}->{b}' for k,(a,b) in d.items()))
    return bool(bad) or any(not e[4] for e in al)
if __name__=='__main__': sys.exit(main(sys.argv[1:]))
