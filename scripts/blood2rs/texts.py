"""A name for one of several literals, `let prefix: Str = if old { Str::from("- ") } else { Str::from("+ ") };`, is `&str` when it is only lent after that."""
import re
HEAD=re.compile(r'(?m)^let (\w+): Str = (?=if |match )')
LIT=r'"(?:[^"\\]|\\.)*"'
def upto(t,i):
    """the end of the statement that begins at i, or None: outside of texts and brackets, a `;`"""
    d=0;m=re.compile(LIT+r"|b?'(?:[^'\\]|\\.)'|[(\[{]|[)\]}]|;",re.S)
    for x in m.finditer(t,i):
        c=x[0]
        if c in '([{': d+=1
        elif c in ')]}': d-=1
        elif c==';' and d==0: return x.start()
        if d<0: return None
def bare(e):
    """`Str::from(..)` taken off every value; None when a value is no literal"""
    while (i:=e.find('Str::from(&*('))>=0:
        d=0
        for j in range(i+12,len(e)):
            d+=(e[j]=='(')-(e[j]==')')
            if d==0: break
        if e[j:j+2]!='))' or not re.match(r'if |match ',e[i+13:j]): return None
        e=e[:i]+e[i+13:j]+e[j+2:]
    e=re.sub(r'\bStr::from\(('+LIT+r')\)',r'\1',e)
    if 'Str' in e: return None
    L=e.split('\n')
    for a,b in zip(L,L[1:]):
        if b.startswith('}') and not(re.fullmatch(LIT,a) or a=='}'): return None
    for l in L:  # one line for each arm of a match
        if ' => ' in l and not re.search(r' => (?:\{|'+LIT+r',?)$',l): return None
    return e if re.search(LIT,e) and e.endswith('}') and len(L)>2 else None
def texts(c,stat=None):
    o=[]
    for q in re.split(r'(?m)^(?=(?:pub(?:\([a-z]+\))? )?fn )',c):
        for m in reversed(list(HEAD.finditer(q))):
            e=upto(q,m.end())
            if e is None: continue
            b=bare(q[m.end():e]);n=m[1];rest=q[e:]
            if b is None: continue
            u=re.sub(r'(?<![\w.])(?:&(?:\*)?'+n+r'\b(?![.\[(])|'+n+r'\.(?:len\(\)|as_bytes\(\)|is_empty\(\)))','',rest)
            if re.search(r'(?<![\w.])'+n+r'\b',u): continue
            q=q[:m.start()]+f'let {n}: &str = '+b+re.sub(r'(?<![\w.])&\*?'+n+r'\b(?![.\[(])',n,rest)
            if stat is not None: stat.append(((re.search(r'\bfn (\w+)',q) or [0,'?'])[1],n))
        o.append(q)
    return ''.join(o)
