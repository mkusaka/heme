"""condtext.py NAME CRATE/src SOURCE_DIR [-k]: the text of every condition in both sources, in one spelling as far as it goes; prints what is left on each side."""
import sys,re,os; import conds as k,check as c,collections
def conds(t,blood):
    if blood: t=t
    o=[]; ts=[m for m in k.TOK.finditer(t) if not m[0].startswith(('//','/*')) and not m[0].isspace()]
    i=0
    while i<len(ts):
        x=ts[i][0]
        if x in('if','while') or x in('assert!','assert'):
            d=0;j=i+1
            stop=lambda q:(q[0]=='{' and not re.match(r'[A-Za-z_]',ts[j-1][0]+' ') or q[0]=='{') and d==0 or q[0]=='=>' and d==0
            if x.startswith('assert'):
                e=t.find('\n',ts[i].start());o.append(('assert',t[ts[i].end():e]));i+=1;continue
            while j<len(ts) and not stop(ts[j]):
                if ts[j][0] in('(','['): d+=1
                if ts[j][0] in(')',']'): d-=1
                if d<0: break
                j+=1
            o.append((x,t[ts[i].end():ts[j].start()] if j<len(ts) else ''))
        i+=1
    return o
ASC={'digit':('48','57'),'lowercase':('97','122'),'uppercase':('65','90')}
def norm(s):
    s=re.sub(r"b?'(\\.[^']*|[^'\\])'",lambda m:str({'\\n':10,'\\r':13,'\\t':9,'\\0':0,"\\'":39,'\\\\':92,'\\"':34}.get(m[1],ord(m[1][0]) if len(m[1])==1 else m[1])),s)
    s=re.sub(r'\s+',' ',s)
    s=re.sub(r'(?<=[\w.])0x([0-9a-fA-F_]+)|\b0x([0-9a-fA-F_]+?)(?=u\d|i\d|\b)',lambda m:str(int((m[1] or m[2]).replace('_',''),16)),s)
    s=re.sub(r'(?<=\d)_(?=\d)','',s); s=re.sub(r'(?<=\d)_?(u|i)(8|16|32|64|size)\b','',s)
    s=re.sub(r' as (u|i)(8|16|32|64|size)\b|\.to_[ui]\d+\(\)|\.view_of\(\)|\.clone\(\)|\.as_slice\(\)|\.as_str\(\)|\.as_ref\(\)','',s)
    s=re.sub(r'\b(u8|u16|u32|u64|usize|i8|i16|i32|i64|u128)::(from|try_from)\(',r'(',s); s=re.sub(r'\b(?:std\.)?(u8|u16|u32|u64|usize|i32|i64)(?:::|\.)(MAX|MIN)(?:_U64)?',lambda m:('u64' if m[1]=='usize' else m[1])+m[2],s)
    s=s.replace('.as_bytes()','').replace('self.','').replace('::','.'); s=re.sub(r'\bmut |\bmove |std\.|bgrep\.|bsqlite\.|regex\.','',s)
    s=re.sub(r'\.byte\(([^()]*)\)|\.get\(([^()]*)\)|\.byte_at\(([^()]*)\)',lambda m:'['+(m[1] or m[2] or m[3])+']',s)
    s=re.sub(r'\.wrapping_(add|sub|mul|shl|shr)\(([^()]*(?:\([^()]*\))?[^()]*)\)',lambda m:{'add':'+','sub':'-','mul':'*','shl':'<<','shr':'>>'}[m[1]]+m[2],s)
    s=re.sub(r'!([\w.\[\]]+)\.is_empty\(\)',r'\1.len>0',s); s=re.sub(r'([\w.\[\]]+)\.is_empty\(\)',r'\1.len==0',s)
    s=re.sub(r'\.len\(\)','.len',s); s=re.sub(r'\.len != 0',r'.len>0',s); s=re.sub(r'\.len >= 1\b','.len>0',s); s=re.sub(r'\.len < 1\b','.len==0',s)
    s=re.sub(r'([\w.\[\] ]+)\.is_ascii_(digit|lowercase|uppercase)\(\)',lambda m:f'{m[1]}>={ASC[m[2]][0]}&&{m[1]}<={ASC[m[2]][1]}',s)
    s=re.sub(r'!\(?\(([^()]*?)\.\.(=?)([^()]*?)\)\.contains\(&?([^()]*(?:\([^()]*\))?[^()]*?)\)\)?',lambda m:f'{m[4]}<{m[1]}||{m[4]}>{"" if m[2] else "="}{m[3]}',s)
    s=re.sub(r'\(([^()]*?)\.\.(=?)([^()]*?)\)\.contains\(&?([^()]*(?:\([^()]*\))?[^()]*?)\)',lambda m:f'{m[4]}>={m[1]}&&{m[4]}<{m[2]}{m[3]}',s)
    s=re.sub(r'matches!\(([^,]*), (.*?)\)(?= (?:&&|\|\|)|\)|\s*$)',lambda m:'||'.join(f'{m[1]} is {v}' for v in m[2].split(' | ')),s)
    s=re.sub(r'let (?:Some|Ok)?\(?(.*?)\)? = (.*?)(?= &&|$)',r'\2 islet',s); s=re.sub(r' is (?:Option)?\.?(?:Some|Ok)(?:\(\w*\)|\s*\{[^}]*\})?',' islet',s); s=re.sub(r'\(try (.*?)\)',r'\1',s)
    s=re.sub(r' is (?:not )?[\w.]*?\.?(\w+)(?:\s*\{[^}]*\}|\([^()]*\))?(?=\W|$)',r' is\1',s)
    s=re.sub(r'\.is_some\(\)',' islet',s)
    s=re.sub(r'(?: is|let) (?:[\w]+\.)*(\w+)(?: ?\{[^}]*\}|\([^()]*\))?(?: = (.*?))?(?= ?(?:&&|\|\||\)|$))',lambda m:(m[2] or '')+' is'+m[1],s)
    s=re.sub(r'[\s()&*_]','',s.replace('&&','∧')).lower()
    return s
def rec(t,x):
    m=re.match(r'(?:pub |priv )?fn (?:<[^>]*> )?[A-Z]\w*\.\w+(?:<[^>]*>)?\((?:mut |move )?(\w+):',t[t.find('fn ')-5 if 'fn ' in t else 0:].lstrip()) or re.search(r'fn [\w.]*?[A-Z]\w*\.\w+(?:<[^>]*>)?\((?:mut |move )?(\w+):',t)
    return re.sub(r'\b'+m[1]+r'\.','',x) if m else x
if __name__=='__main__':
    name,src,d=sys.argv[1:4]; S=c.sources([d]);R=k.rust_text(src); tot=0; nf=0; out=[]
    for n,f in S.items():
        z=next((R[a] for a in c.keys(n) if a in R),None)
        if not z: continue
        z=sorted(z,key=lambda y:-c.score(os.path.relpath(y[0],src)[:-3].replace('/','::')+'::x',f))[0]
        t=c.TEXT[n].rstrip()+'\n'; t=re.sub(r'(?s)\n\}\n.*','\n}\n',t) if '\n}\n' in t else t.split('\n\n')[0]
        strip=lambda q:re.sub(r'//[^\n]*','',q)
        A,B=conds(strip(t),1),conds(strip(z[1]),0); a=collections.Counter(norm(rec(t,x)) for _,x in A); b=collections.Counter(norm(x) for _,x in B)
        # nested conditions that are written as one
        l=[];r=[]
        a2,b2=a-b,b-a
        if a2 or b2:
            ja,jb=sorted(a2.elements()),sorted(b2.elements())
            pa=collections.Counter(p for q in ja for p in re.split('∧|\\|\\|',q)); pb=collections.Counter(p for q in jb for p in re.split('∧|\\|\\|',q))
            if pa==pb: continue
            nf+=1; out.append((n,list((pa-pb).elements()),list((pb-pa).elements())))
    print(name,len(S),'functions; conditions differ in',nf)
    only=set(open(sys.argv[sys.argv.index('-f')+1]).read().split()) if '-f' in sys.argv else None
    if '-k' in sys.argv:
        for n,x,y in out:
          if only is None or n in only: print(n,'\n    B',x,'\n    R',y)
