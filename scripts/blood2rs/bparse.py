"""Lexer and parser for Blood."""
import os,re
from functools import wraps

class Tok:
    __slots__=('k','v','line','nl','sp','com','trail','i','start','end','holes')
    def __init__(s,k,v,line,nl,sp):
        s.k=k;s.v=v;s.line=line;s.nl=nl;s.sp=sp;s.com=[];s.trail=None;s.i=0
        s.start=s.end=None;s.holes=()
    def __repr__(s): return f'{s.k}:{s.v}@{s.line}'

PUN=['...','..=','<<=','>>=','->','=>','==','!=','<=','>=','&&','||','??','<<','>>','..','+=','-=','*=','/=','%=','|=','&=','^=',
     '{','}','(',')','[',']','<','>',',',':',';','.','=','+','-','*','/','%','&','|','^','!','~','?','@','#']
class SyntaxErr(Exception): pass

class UnsupportedSyntax(SyntaxErr):
    """Source that requires compiler expansion or a parser feature not yet implemented."""

_RAW=re.compile(r'r(#*)"')
_IDENT=re.compile(r'(?:r#)?[A-Za-z_]\w*')
_HOLE=re.compile(r'[A-Za-z_][A-Za-z_0-9]*')

def _raw(s,i):
    head=_RAW.match(s,i)
    if not head: return None
    stop='"'+head[1]
    end=s.find(stop,head.end())
    if end<0: raise SyntaxErr('unterminated raw string')
    return s[head.end():end],end+len(stop)

def _quoted_end(s,i):
    """End of a char or byte string, including the closing delimiter."""
    j=i+1
    while j<len(s):
        if s[j]==s[i]: return j+1
        j+=2 if s[j]=='\\' else 1
    raise SyntaxErr('unterminated character or byte string')

def _hole_end(s,i):
    """Find a braced interpolation's closing brace, not one inside a literal/comment."""
    depth=1
    while i<len(s):
        if s.startswith('//',i):
            i=s.find('\n',i)
            if i<0: break
            continue
        if s[i]=="'": i=_quoted_end(s,i);continue
        if s[i]=='"': _,i=lex_string(s,i);continue
        if s[i] in 'bcr' and (i==0 or not (s[i-1].isalnum() or s[i-1]=='_')):
            # A dollar in b"..." is an ordinary byte, not a nested hole.
            if s[i]=='r':
                raw=_raw(s,i)
                if raw: _,i=raw;continue
            elif s.startswith('"',i+1):
                i=_quoted_end(s,i+1);continue
        if s[i]=='{': depth+=1
        if s[i]=='}':
            depth-=1
            if depth==0: return i
        i+=1
    raise SyntaxErr('unterminated string interpolation')

def lex_string(s,i,holes=None):
    """Return parts and end; keep raw positions separate from decoded text."""
    assert s[i]=='"'
    block=s.startswith('"""',i)
    j=i+3 if block else i+1
    parts=[];buf=''
    while True:
        if j>=len(s): raise SyntaxErr('unterminated string')
        c=s[j]
        if block:
            if s.startswith('"""',j): j+=3;break
        elif c=='"': j+=1;break
        if c=='\\': buf+=s[j:j+2];j+=2;continue
        if c=='$':
            if s.startswith('$$',j): buf+='$';j+=2;continue
            if s.startswith('${',j):
                k=_hole_end(s,j+2)
                if holes is not None: holes.append((j+2,False))
                parts.append(('s',buf));buf='';parts.append(('e',s[j+2:k]));j=k+1;continue
            m=_HOLE.match(s,j+1)
            if m:
                if holes is not None: holes.append((j,True))
                parts.append(('s',buf));buf='';parts.append(('e',m[0]));j=m.end();continue
        buf+='\\"' if c=='"' else c;j+=1  # only a block text has a bare quote
    parts.append(('s',buf))
    if block:
        # strip the closing line's indentation
        txt=parts[-1][1]; ind=txt[txt.rfind('\n')+1:]
        out=[]
        first=True
        for p in parts:
            if p[0]=='s':
                t=p[1]
                if first and t.startswith('\n'): t=t[1:]; t=t[len(ind):] if t.startswith(ind) else t
                t=t.replace('\n'+ind,'\n'); out.append(('s',t))
            else: out.append(p)
            first=False
        l=out[-1][1]
        if l.endswith('\n'): out[-1]=('s',l[:-1])
        parts=out
    return parts,j

def _test_title(t):
    """Blood test titles are caller identities, not interpolated expressions."""
    if t.k=='rstr':
        title=t.v
    elif t.k=='str':
        escapes={'n':'\n','r':'\r','t':'\t','0':'\0','"':'"',"'":"'","\\":"\\"}
        def decode(m):
            spelling=m[0][1:]
            if spelling in escapes: return escapes[spelling]
            if spelling.startswith('x') and len(spelling)==3:
                point=int(spelling[1:],16)
                if point<128: return chr(point)
            if spelling.startswith('u{'):
                point=int(spelling[2:-1],16)
                if point<=0x10ffff and not 0xd800<=point<=0xdfff: return chr(point)
            raise SyntaxErr(f'line {t.line}: invalid escape in test name')
        # lex_string has already collapsed $$; preserve each braced/bare
        # token precisely, including any quoted strings inside a braced one.
        holes=iter(t.holes)
        parts=[]
        for kind,value in t.v:
            if kind=='s':
                parts.append(re.sub(r'\\(?:x[0-9a-fA-F]{2}|u\{\+?[0-9a-fA-F]+\}|[\s\S]|$)',decode,value))
            else:
                parts.append('$'+value if next(holes)[2] else '$'+'{'+value+'}')
        title=''.join(parts)
    else: raise SyntaxErr(f'line {t.line}: expected quoted test name')
    if not title: raise SyntaxErr(f'line {t.line}: empty test name')
    return title

def _positions(src,origin):
    # Python string indices count code points. Blood uses byte spans, not columns.
    if origin is None: return None
    if src.isascii(): return range(origin,origin+len(src)+1)
    out=[origin]
    for c in src:
        origin+=1 if c.isascii() else len(c.encode('utf-8'))
        out.append(origin)
    return out

def lex(s,line=1,*,origin=0,templates=False):
    """Token positions are half-open UTF-8 byte ranges, including nested holes."""
    pos=_positions(s,origin)
    toks=[];i=0;n=len(s);nl=True;sp=True;com=[];last=None
    def add(k,v,end):
        nonlocal nl,sp,com,last
        t=Tok(k,v,line,nl,sp);t.com=com;t.i=len(toks);com=[];toks.append(t);nl=False;sp=False;last=t
        if pos is not None: t.start=pos[i];t.end=pos[end]
    while i<n:
        c=s[i]
        if c=='\n': line+=1;nl=True;sp=True;i+=1;continue
        if c in ' \t\r': sp=True;i+=1;continue
        if s.startswith('//',i):
            e=s.find('\n',i); e=n if e<0 else e
            t=s[i:e].rstrip()
            if nl or last is None: com.append(t)
            else:
                if last.trail is None: last.trail=t
                else: com.append(t)
            i=e;continue
        if c=='"':
            holes=[]
            try: p,e=lex_string(s,i,holes)
            except SyntaxErr as exc: raise SyntaxErr(f'line {line}: {exc}') from exc
            add('str',p,e)
            if holes:
                last.holes=[]
                prev=i
                for h,bare in holes:
                    line+=s.count('\n',prev,h);prev=h
                    last.holes.append((pos[h] if pos is not None else None,line,bare))
                line+=s.count('\n',prev,e)
            else: line+=s.count('\n',i,e)
            i=e;continue
        if c=='c' and i+1<n and s[i+1]=='"':
            p,e=lex_string(s,i+1)
            if len(p)!=1: raise UnsupportedSyntax(f'line {line}: unsupported interpolation in C string')
            add('cstr',p[0][1],e);line+=s.count('\n',i,e);i=e;continue
        if c=='b' and i+1<n and s[i+1]=='"':
            e=_quoted_end(s,i+1)
            add('bstr',s[i+2:e-1],e);line+=s.count('\n',i,e);i=e;continue
        if c=='r':
            raw=_raw(s,i)
            if raw:
                v,e=raw
                add('rstr',v,e);line+=s.count('\n',i,e);i=e;continue
        if c=="'":
            e=_quoted_end(s,i)
            char=s[i+1:e-1]
            if len(char)!=1 and not re.fullmatch(r'\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)',char):
                raise SyntaxErr(f'line {line}: invalid character literal')
            add('char',char,e);i=e;continue
        m=_IDENT.match(s,i)
        if m:
            v=m[0]
            add('id',v[2:] if v.startswith('r#') else v,m.end())
            if v.startswith('r#'): last.k='rid'
            i=m.end();continue
        m=re.match(r'0x[0-9a-fA-F_]+(?:_?u\d+|_?i\d+)?|0b[01_]+(?:_?[ui]\d+)?|0o[0-7_]+(?:_?[ui]\d+)?|\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d+)?(?:_?[uif]\d+)?',s[i:i+120])
        if m:
            v=m.group(0)
            if last is not None and last.k=='p' and last.v=='.' and '.' in v:
                # Tuple projections x.0.1 are two fields, not a single floating literal.
                v=v.split('.',1)[0]
            if v.startswith('0x'):
                mm=re.match(r'(0x[0-9a-fA-F_]+?)_?((?:u8|u16|u32|u64|i8|i16|i32|i64))?$',v); num,suf=mm.group(1),mm.group(2)
            else:
                mm=re.match(r'(.*?)_?((?:[uif])(?:8|16|32|64))?$',v); num,suf=mm.group(1),mm.group(2)
            isf=not v.startswith('0x') and ('.' in num or 'e' in num or 'E' in num or (suf or '').startswith('f'))
            add('float' if isf else 'int',(num,suf),i+len(v));i+=len(v);continue
        for p in PUN:
            if s.startswith(p,i): add('p',p,i+len(p));i+=len(p);break
        else:
            if c=='$':
                if templates: add('p','$',i+1);i+=1;continue
                raise UnsupportedSyntax(f'line {line}: unsupported quote splice; expand compile-time derivers first')
            raise SyntaxErr(f'line {line}: {s[i:i+20]!r}')
    add('eof','',i);return toks

class N:
    # Synthetic nodes and rewritten source have no corresponding byte range.
    start=end=None
    def __init__(self,k,**kw): self.k=k;self.__dict__.update(kw)
    def __repr__(s): return 'N('+', '.join(f'{a}={b!r}' for a,b in s.__dict__.items() if a not in('t0','t1','start','end','fact_start','fact_end','fact_impl_marker'))+')'

KNOWN={'cli.Value','Value','Command','repr','inline','cold','derive','overflow','budget','timeout','cli.Command','std.Name','std.Json','target','align','interpolator','export','verify.Statechart','link','thread_local','interior_mut','prelude','deriver','lang','indirect','c_fn','c_symbol','target_feature','tag','skip','ptr','std.Eq','std.Hash','std.Show','std.Default','std.Ord','std.Clone','std.Soa','intrinsic','std.Bits','std.meta','std.Pack','std.bind.Pack','trials','seed'}
UNKNOWN={}
class Attr(tuple):
    """(name, text of the arguments); `args` holds them parsed, as [N('arg', name, e)], or None."""
    args=None
def fact_span(node):
    """Compiler surface range, independent of lexical trivia and statement layout."""
    if node.start is None or node.end is None: return None
    return getattr(node,'fact_start',node.start),getattr(node,'fact_end',node.end)

def _path_impl_marker(trait, target, generics, header):
    """Subset of Blood's resolve/items.blood impl_marker for written path types.

    Exclude erased syntax (especially dyn) and exotic type heads before
    walking the tuples. Guessing a path spelling for any of them could bind
    an unrelated checked body. No resolution or type inference occurs here.
    """
    if not target or any(
        not (t.k == 'id' and t.v not in ('dyn','any','buf','simd')
             or t.k == 'p' and t.v in ('.','<','>',',','>>','+','?',':'))
        for t in header
    ):
        return None
    names = {name for name, bounds in generics}

    def slug(root):
        stack = [root]
        out = []
        while stack:
            ty = stack.pop()
            if ty[0] != 'path' or len(out) >= 512:
                return None
            _, name, args = ty
            out.append(name.removeprefix('std.').replace('.', '_'))
            if not all(a[0]=='path' and a[1] in names and not a[2] for a in args):
                stack.extend(reversed(args))
        return '_'.join(out)

    left, right = slug(trait), slug(target)
    return left + '_for_' + right if left and right else None


def impl_caller(item):
    """Compiler caller of a parsed path-based impl, not its method name.

    Methods share a binding; their bodies and byte ranges remain distinct.
    Unsupported or source-transformed headers intentionally have no key.
    """
    if getattr(item, 'k', None) != 'impl' or fact_span(item) is None:
        return None
    marker = getattr(item, 'fact_impl_marker', None)
    if marker is None:
        return None
    return item.ns + '.' + marker if item.ns else marker

def located(fn):
    """Record a whole production after its last token, excluding trailing trivia."""
    @wraps(fn)
    def parse(s,*args,**kwargs):
        t0=s.p
        node=fn(s,*args,**kwargs)
        return s.at(node,t0) if node is not None else None
    return parse

class Parser:
    def __init__(s,toks,sig_only=False,*,strict=False,templates=False):
        s.templates=templates;s.quote_depth=0
        s.t=toks;s.p=0;s.inarm=False;s.nostruct=False;s.sig=sig_only;s.strict=strict
    def at(s,node,t0,t1=None):
        """t0:t1 addresses this parser's tokens; start:end always addresses the entire file."""
        if t1 is None: t1=s.p
        node.t0=t0;node.t1=t1
        node.start=s.t[t0].start;node.end=s.t[t1-1].end
        return node
    @property
    def c(s): return s.t[s.p]
    def pk(s,n=1): return s.t[min(s.p+n,len(s.t)-1)]
    def isp(s,v): return s.c.k=='p' and s.c.v==v
    def isid(s,v): return s.c.k=='id' and s.c.v==v
    def adv(s): t=s.c;s.p+=1;return t
    def err(s,m=''): raise SyntaxErr(f'line {s.c.line}: {m} got {s.c}')
    def eat(s,v):
        if s.c.k in('p','id') and s.c.v==v: return s.adv()
        s.err(f'expected {v}')
    def tryeat(s,v):
        if s.c.k in('p','id') and s.c.v==v: s.adv();return True
        return False
    def ident(s):
        if s.c.k in('id','rid'): return s.adv().v
        s.err('ident')
    # ---- types: tuples: ('path',name,[args]) ('slice',T) ('arr',T,Nexpr) ('tup',[..]) ('fn',[(mode,T)],R,err) ('view',T)
    def ty(s):
        t=s.ty1()
        if s.isp('->') :
            s.adv();r=s.ty();e=s.tail_from();return ('fn',[('',t)],r,e)
        return t
    def tail_from(s):
        if s.isid('from') : 
            s.adv()
            if s.tryeat('{'):
                while not s.tryeat('}'): s.adv()
            else: s.adv()
        if s.isid('fails') and not s.pk().v=='{': s.adv(); return s.ty1()
        return None
    def ty1(s):
        if s.tryeat('view'): return ('view',s.ty1())
        if s.isid('mut') : s.adv(); return ('mutt',s.ty1())
        if s.isid('move'): s.adv(); return ('movet',s.ty1())
        if s.tryeat('dyn'): return s.ty1()
        if s.isp('||'):
            s.adv();s.eat('->');r=s.ty();e=s.tail_from();return ('fn',[],r,e)
        if s.isp('|'):
            s.adv();ps=[]
            while not s.isp('|'):
                m=''
                if s.c.v in('mut','move'): m=s.adv().v
                ps.append((m,s.ty()))
                if not s.tryeat(','): break
            s.eat('|');r=('tup',[])
            if s.tryeat('->'): r=s.ty()
            e=s.tail_from();return ('fn',ps,r,e)
        if s.tryeat('['):
            t=s.ty()
            if s.tryeat(';'): n=s.expr();s.eat(']');return ('arr',t,n)
            s.eat(']');return ('slice',t)
        if s.isid('fn'):
            s.adv();s.eat('(');ps=[]
            while not s.isp(')'):
                m=''
                if s.c.v in('mut','move'): m=s.adv().v
                ps.append((m,s.ty()))
                if not s.tryeat(','): break
            s.eat(')');r=('tup',[])
            if s.tryeat('->'): r=s.ty()
            return ('fn',ps,r,None)
        if s.tryeat('('):
            ps=[]
            while not s.isp(')'):
                m=''
                if s.c.v in('mut','move'): m=s.adv().v
                ps.append((m,s.ty()))
                if not s.tryeat(','): break
            s.eat(')')
            if s.isp('->'):
                s.adv();r=s.ty();e=s.tail_from();return ('fn',ps,r,e)
            if len(ps)==1: return ps[0][1]
            return ('tup',[p[1] for p in ps])
        name=[s.ident()]
        while s.isp('.') and s.pk().k in('id','rid'): s.adv();name.append(s.ident())
        args=[]
        if s.isp('<'):
            s.adv()
            while not s.isp('>') and not s.isp('>>'):
                if s.c.k=='int': args.append(('num',s.adv().v[0]))
                else: args.append(s.ty())
                if not s.tryeat(','): break
            s.closeangle()
        return ('path','.'.join(name),args)
    def closeangle(s):
        if s.isp('>'): s.adv();return
        if s.isp('>>'):
            t=s.c;t2=Tok('p','>',t.line,False,False);t2.i=t.i;t2.trail=t.trail
            if t.end is not None: t2.start=t.end-1;t2.end=t.end
            s.t[s.p]=t2;return
        s.err('expected >')
    # ---- items
    def items(s):
        ns='';out=[]
        while s.c.k!='eof':
            if s.tryeat(';'): continue
            if s.isid('namespace'):
                s.adv();ns=s.dotted();s.tryeat(';');continue
            t0=s.p;com=s.c.com
            attrs=s.attrs()
            vis='';lin=False
            while s.c.v in('pub','priv'): vis=s.adv().v
            if s.isid('linear'): s.adv();lin=True
            ext=s.isid('extern')
            if ext: s.adv()
            seen=set()
            for a in attrs:
                if a[0] not in ('seed','trials'): continue
                if not s.isid('prop') or a[0] in seen: s.err(f'@{a[0]} allowed once on a prop')
                if not a[1] or not a.args or len(a.args)!=1 or a.args[0].e.k!='int': s.err(f'@{a[0]} requires an unsigned integer')
                seen.add(a[0])
            if s.templates and any(a[0]=='deriver' for a in attrs) and not s.isid('trait'):
                raise UnsupportedSyntax(f'line {s.c.line}: expected trait after @deriver')
            it=s.item()
            if it is None: continue
            if s.isp(';') and not s.c.nl: s.adv()
            s.at(it,t0)
            if ext: it.ext=True
            it.ns=ns;it.attrs=attrs;it.vis=vis;it.linear=lin;it.com=com;it.line=s.t[t0].line;it.t0=t0;it.t1=s.p
            out.append(it)
        return out
    def dotted(s):
        n=[s.ident()]
        while s.isp('.') and s.pk().k in('id','rid'): s.adv();n.append(s.ident())
        return '.'.join(n)
    def attrs(s):
        a=[]
        while s.isp('@'):
            attr_start=s.p;attr_line=s.adv().line;n=s.dotted();txt=''
            if s.strict and n=='deriver' and not s.templates:
                raise UnsupportedSyntax(f'line {attr_line}: unsupported @deriver; expand compile-time derivers first')
            if s.isp('(') :
                st=s.p;s.skip('(',')');txt=' '.join(str(x.v) for x in s.t[st+1:s.p-1])
            q=Attr((n,txt));s.at(q,attr_start)
            if txt:
                end=s.p;s.p=st
                if s.strict:
                    q.args=s.attr_args()
                    if s.p!=end: s.err('unparsed attribute argument')
                else:
                    try: q.args=s.args() ;ok=s.p==end
                    except UnsupportedSyntax: raise
                    except (SyntaxErr,IndexError): ok=False
                    if not ok: q.args=None
                    s.p=end
            if s.templates and n=='deriver':
                if not re.fullmatch(r'[A-Za-z_]\w*(?: \. [A-Za-z_]\w*)*',txt) or not q.args:
                    raise UnsupportedSyntax(f'line {attr_line}: expected @deriver(path)')
            a.append(q)
            if (s.strict or not s.sig) and n not in KNOWN:
                UNKNOWN[n]=attr_line
                raise UnsupportedSyntax(f'line {attr_line}: unsupported attribute @{n}')
        return a
    def attr_args(s):
        # Blood syntax/parse/attr.blood: only ':' introduces a key. In
        # @target(os = "macos") the whole assignment is a positional value.
        # Keep those spans separate from normal call argument modes.
        s.eat('(');args=[];sv=s.nostruct;s.nostruct=False
        try:
            while not s.tryeat(')'):
                t0=s.p;name=None
                if s.c.k in ('id','rid') and s.pk().k=='p' and s.pk().v==':':
                    name=s.ident();s.adv()
                start=s.p;line=s.c.line
                e=s.expr()
                if s.tryeat('='):
                    e=s.at(N('assign',op='=',l=e,r=s.expr(),line=line),start)
                args.append(s.at(N('arg',mode='',name=name,e=e),t0))
                if not s.tryeat(',') and not s.isp(')') and not s.c.nl:
                    s.err('expected comma or newline after attribute argument')
        finally:
            s.nostruct=sv
        return args
    def skip(s,o,c):
        d=0
        while True:
            if s.c.k=='eof': s.err('eof in skip')
            if s.isp(o): d+=1
            if s.isp(c):
                d-=1
                if d==0: s.adv();return
            s.adv()
    def generics(s):
        g=[]
        if s.isp('<'):
            s.adv()
            while not s.isp('>'):
                n=s.ident();b=[]
                if s.tryeat(':'):
                    while True:
                        s.tryeat('?');b.append(s.ty1())
                        if not s.tryeat('+'): break
                g.append((n,b))
                if not s.tryeat(','): break
            s.closeangle()
        return g
    def params(s):
        s.eat('(');ps=[]
        while not s.isp(')'):
            t0=s.p;com=s.c.com;at=s.attrs();m=''
            if s.isp('...'): s.adv()
            if s.c.v in('mut','move','view') and s.pk().k in('id','rid'): m=s.adv().v
            n=s.ident();s.eat(':');t=s.ty();d=None
            if s.tryeat('='): d=s.expr()
            ps.append(s.at(N('param',mode='' if m=='view' else m,name=n,ty=t,default=d,com=com,attrs=at),t0))
            if not s.tryeat(','): break
        s.eat(')');return ps
    def fnsig(s):
        name=s.dotted();g=s.generics();ps=s.params();r=('tup',[]);frm=None;needs=[];fails=[];pre=[];post=None
        if s.tryeat('->'): r=s.ty()
        while True:
            if s.isid('from'):
                s.adv()
                if s.tryeat('{'):
                    frm=[]
                    while not s.isp('}'):
                        frm.append(s.dotted())
                        if not s.tryeat(','): break
                    s.eat('}')
                else: frm=[s.dotted()]
            elif s.isid('needs'):
                s.adv();t0=s.p;s.skip('{','}');needs=''.join(str(x.v) for x in s.t[t0+1:s.p-1]).split(',')
            elif s.isid('fails'):
                s.adv()
                if s.tryeat('{'):
                    while not s.isp('}'):
                        fails.append(s.ty())
                        if not s.tryeat(','): break
                    s.eat('}')
                else: fails.append(s.ty1())
            elif s.isid('requires') or s.isid('ensures'):
                k=s.adv().v
                if s.strict and k=='requires' and (s.isp('{') or s.isp('|')):
                    raise UnsupportedSyntax(f'line {s.c.line}: expected a requires condition')
                if k=='ensures':
                    if s.strict and post is not None:
                        raise UnsupportedSyntax(f'line {s.c.line}: multiple ensures need separate checks')
                    if s.isp('{'): s.adv();v=s.ident() if s.c.k in('id','rid') and s.pk().v=='=>' else None
                    elif s.isp('|'): s.adv();v=s.ident();s.tryeat(':') and s.ty();s.eat('|');post=(v,s.hexpr());continue
                    else: v=None
                    if v is not None: s.eat('=>');post=(v,s.expr());s.tryeat(';');s.eat('}');continue
                    s.err('ensures')
                if s.isp('{'): s.skip('{','}')
                elif s.isp('|'):
                    while s.adv().v!='|' or s.isp('|'): pass
                    s.hexpr()
                else: pre.append(s.hexpr())
            elif s.isid('where') : s.err('fn where') if not s.sig else (s.adv(),s.hexpr())
            else: break
        return N('fn',name=name,gen=g,params=ps,ret=r,frm=frm,needs=needs,fails=fails,pre=pre,post=post,body=None)
    def linkval(s):
        if s.isp('@'): s.adv();n=s.dotted();t0=s.p;s.skip('(',')');return (n,''.join(str(x.v) for x in s.t[t0+1:s.p-1]))
        return s.expr()
    @located
    def item(s):
        c=s.c.v
        if c=='const':
            s.adv();n=s.dotted();s.eat(':');t=s.ty();s.eat('=')
            if s.sig: s.skipexpr();e=None
            else: e=s.expr()
            s.tryeat(';')
            return N('const',name=n,ty=t,val=e)
        if c=='fn':
            s.adv();f=s.fnsig()
            if s.isp('{'):
                if s.sig: s.skip('{','}')
                else: f.body=s.block()
            elif s.isp('='): s.adv();f.link=s.linkval()
            else: s.tryeat(';')
            return f
        if c=='struct':
            s.adv();n=s.dotted();g=s.generics();fs=[]
            if not s.isp('{'): s.tryeat(';');return N('struct',name=n,gen=g,fields=[],tail=[])
            s.eat('{')
            while not s.isp('}'):
                t0=s.p;com=s.c.com;at=s.attrs();fv=''
                while s.c.v in('pub','priv') and s.pk().k in('id','rid'): fv=s.adv().v
                fn=s.ident();s.eat(':');t=s.ty();d=None
                if s.tryeat('='):
                    d=s.expr()
                tr=s.t[s.p-1].trail
                fs.append(s.at(N('field',name=fn,ty=t,default=d,com=com,trail=tr,attrs=at,vis=fv),t0))
                if s.tryeat(','): fs[-1].trail=fs[-1].trail or s.t[s.p-1].trail
                s.tryeat(';')
            tail=s.c.com
            s.eat('}');return N('struct',name=n,gen=g,fields=fs,tail=tail)
        if c=='enum':
            s.adv();n=s.dotted();g=s.generics();s.eat('{');vs=[]
            while not s.isp('}'):
                t0=s.p;com=s.c.com;at=s.attrs();dfl={};fattrs={}
                if s.c.v in('pub','priv') and s.pk().k in('id','rid'): s.adv()
                vn=s.ident();kind='unit';fl=[]
                if s.tryeat('('):
                    kind='tup'
                    while not s.isp(')'):
                        fl.append((None,s.ty()))
                        if not s.tryeat(','): break
                    s.eat(')')
                elif s.isp('{'):
                    s.adv();kind='rec'
                    while not s.isp('}'):
                        fa=s.attrs()
                        if s.c.v in('pub','priv') and s.pk().k in('id','rid'): s.adv()
                        fn=s.ident();s.eat(':');t=s.ty()
                        if s.tryeat('='): dfl[fn]=s.expr()
                        fl.append((fn,t));fattrs[fn]=fa;s.tryeat(',')
                    s.eat('}')
                    if len(fl)==1: kind='one'
                val=s.expr() if s.tryeat('=') else None
                vs.append(s.at(N('variant',name=vn,kind=kind,fields=fl,com=com,trail=s.t[s.p-1].trail,attrs=at,defaults=dfl,val=val,fattrs=fattrs),t0))
                if s.tryeat(','): vs[-1].trail=vs[-1].trail or s.t[s.p-1].trail
            s.eat('}');return N('enum',name=n,gen=g,variants=vs)
        if c in('impl','trait'):
            head=s.p; s.adv();g=s.generics();n=s.ty1();forty=None
            if c=='trait' and s.isp('<'): s.generics()
            if s.tryeat(':'): s.ty1()
            if s.tryeat('for'): forty=s.ty()
            marker=_path_impl_marker(n,forty,g,s.t[head:s.p]) if c=='impl' else None
            fns=[]
            s.eat('{')
            while not s.isp('}'):
                t0=s.p;com=s.c.com;at=s.attrs()
                while s.c.v in('pub','priv'): s.adv()
                if s.tryeat(';'): continue
                if s.c.v!='fn': s.err('impl item')
                f=s.at(s.item(),t0);f.com=com;f.attrs=at;f.line=0;f.ns='';fns.append(f)
            s.eat('}');it=N(c,gen=g,tr=n,forty=forty,fns=fns)
            if marker: it.fact_impl_marker=marker
            return it
        if c=='type':
            s.adv();n=s.dotted();s.generics();s.eat('=');t=s.ty()
            w=None
            if s.isid('where'): s.adv();w=(s.skipexpr(),True)[1] if s.sig else s.expr()
            s.tryeat(';')
            return N('alias',name=n,ty=t,where=w)
        if c in('test','prop'):
            s.adv();t=s.adv()
            if s.strict: name=_test_title(t)
            else: name=''.join(p[1] for p in t.v) if t.k=='str' else t.v
            ps=s.params() if s.isp('(') else []
            guard=s.hexpr() if c=='prop' and s.tryeat('where') else None
            if s.sig: s.skip('{','}');return None
            return N('test',name=name,params=ps,body=s.block(),prop=c=='prop',guard=guard)
        if c in('service','shareable'):
            ext=False
            while s.c.v in('shareable','extern'): ext|=s.adv().v=='extern'
            s.eat('service');n=s.dotted();fns=[]
            dfl=None
            if s.isid('default'): s.adv();dfl=s.dotted()
            s.eat('{')
            while not s.isp('}'):
                if s.tryeat(';'): continue
                t0=s.p;com=s.c.com;at=s.attrs()
                while s.c.v in('pub','priv'): s.adv()
                f=s.at(s.item(),t0);f.com=com;f.attrs=at;f.line=0;f.ns=''
                if s.tryeat('='): f.link=s.expr()
                fns.append(f)
            s.eat('}');return N('service',name=n,fns=fns,ext=ext,default=dfl)
        if c=='layer':
            s.adv();n=s.dotted();ps=s.params() if s.isp('(') else []
            if s.tryeat('='):
                s.eat('{');ms=[]
                while not s.isp('}'):
                    ms.append(s.dotted())
                    if s.isp('('): s.args()
                    s.tryeat(',')
                s.eat('}');s.tryeat(';');return N('bundle',name=n,params=ps,layers=ms)
            s.eat(':');sv=[s.dotted()]
            while s.tryeat(','): sv.append(s.dotted())
            needs=[]
            if s.isid('needs'):
                s.adv();s.eat('{')
                while not s.isp('}'): needs.append(s.dotted());s.tryeat(',')
                s.eat('}')
            s.eat('{');fns=[];lets=[];defers=[];fwd=False
            while not s.isp('}'):
                if s.tryeat(';'): continue
                if s.tryeat('..'): fwd=True;continue
                t0=s.p;com=s.c.com;at=s.attrs()
                if s.isid('let'):
                    s.adv();ln=s.ident();s.eat(':');t=s.ty();s.eat('=');lets.append((ln,t,s.expr()));continue
                if s.isid('defer'): s.adv();defers.append(s.expr());continue
                f=s.at(s.item(),t0);f.com=com;f.attrs=at;f.line=0;f.ns='';fns.append(f)
            s.eat('}');return N('layer',name=n,params=ps,svc=sv[0].split('.')[-1],svcs=sv,fns=fns,lets=lets,fwd=fwd,defers=defers,needs=needs)
        # unknown item: skip to its closing brace
        if s.sig and not s.strict:
            s.skipped=getattr(s,'skipped',[])+[(c,s.c.line)]
            while not s.isp('{') and not s.isp(';') and s.c.k!='eof' and not (s.c.nl and s.p and s.isp('@')): s.adv()
            if s.isp('{'): s.skip('{','}')
            else: s.tryeat(';')
            if s.isp('{'): s.skip('{','}')
            return None
        raise UnsupportedSyntax(f'line {s.c.line}: unsupported item {s.c}')
    def skipexpr(s,field=False):
        d=0
        while s.c.k!='eof':
            if s.c.k=='p':
                if s.c.v in '([{': d+=1
                if s.c.v in ')]}':
                    if d==0: return
                    d-=1
                if d==0 and s.c.v in(',',';') : return
            s.adv()
            if d==0 and s.c.nl and not (s.c.k=='p' and s.c.v not in('@','(','[')) and not (s.t[s.p-1].k=='p' and s.t[s.p-1].v not in(')',']','}','?')): return
    # ---- statements
    def brace_stmts(s):
        st=[];sv=s.nostruct;s.nostruct=False
        while not s.isp('}'):
            if s.tryeat(';'): continue
            st.append(s.stmt())
        # parse_brace_rest in Blood syntax/parse/control.blood folds each binding
        # or cleanup around the remaining statements up to the closing brace.
        # Retain lexical t0:t1 and start:end, including any semicolon, separately.
        for n in st:
            if n.k in ('let','defer','errdefer'): n.fact_end=s.c.start
        tail=s.c.com
        s.eat('}');s.nostruct=sv
        return st,tail
    @located
    def block(s):
        t0=s.p;s.eat('{');st,tail=s.brace_stmts()
        return N('block',stmts=st,tail=tail,t0=t0,t1=s.p)
    def stmt(s):
        t0=s.p;n=s.stmt1();n.com=s.t[t0].com;n.line=s.t[t0].line;n.t0=t0
        if s.isp(';'):
            # A statement separator is not part of the expression surface span.
            n.fact_end=n.end;s.adv()
        s.at(n,t0);n.trail=s.t[s.p-1].trail
        return n
    @located
    def stmt1(s):
        v=s.c.v if s.c.k=='id' else None
        if v=='let':
            s.adv();checked=s.isid('assert') and s.pk().v!='='
            if checked: s.adv()
            pat=s.pat(let=True);t=None
            if s.tryeat(':'): t=s.ty()
            s.eat('=');e=s.expr();els=None
            if s.isid('else'): s.adv();els=s.block()
            return N('let',pat=pat,ty=t,e=e,els=els,checked=checked)
        if v in('defer','errdefer') and not (s.pk().k=='p' and s.pk().v in('.','=')):
            s.adv();b=s.block() if s.isp('{') else s.expr()
            return N(v,e=b)
        if v=='for':
            s.adv();pat=s.pat(let=True)
            vty=s.ty() if s.tryeat(':') else None
            s.eat('in');m=''
            if s.c.v in('mut','move') and s.c.k=='id': m=s.adv().v
            e=s.hexpr()
            if s.isp('..') or s.isp('..='):
                inc=s.adv().v=='..=';e=s.at(N('rng',a=e,b=s.hexpr(),inc=inc,line=s.c.line),e.t0)
            b=s.block();els=None
            if s.isid('else'): s.adv();els=s.block()
            return N('for',pat=pat,mode=m,e=e,body=b,els=els,vty=vty)
        if v=='while':
            s.adv();c=s.hexpr();b=s.block();return N('while',c=c,body=b)
        if v=='assert':
            s.adv()
            e=s.expr();msg=None
            if s.isp(',') and s.pk().k=='str': s.adv();msg=s.expr()
            return N('assert',e=e,msg=msg)
        if v=='fn': s.err('nested fn')
        e=s.expr()
        if s.c.k=='p' and s.c.v in('=','+=','-=','*=','/=','%=','|=','&=','^=','<<=','>>='):
            op=s.adv().v;r=s.expr();return N('assign',op=op,l=e,r=r)
        return N('expr',e=e)
    def hexpr(s):
        sv=s.nostruct;s.nostruct=True;e=s.expr();s.nostruct=sv;return e
    # ---- expressions
    BIN=[('??',),('||',),('&&',),('is',),('==','!='),('<','<=','>','>='),('|',),('^',),('&',),('<<','>>'),('+','-'),('*','/','%')]
    def expr(s): return s.binary(0)
    def opok(s,op):
        t=s.c
        if op=='is': return t.k=='id' and t.v=='is'
        if not(t.k=='p' and t.v==op): return False
        if t.nl and op in('-','|','||','&','*') and not s.pk().sp and op in('-','|'): return False
        return True
    def binary(s,l):
        if l==len(s.BIN): return s.unary()
        a=s.binary(l+1)
        while True:
            for op in s.BIN[l]:
                if s.opok(op): break
            else: return a
            ln=s.adv().line
            if op=='is': a=s.at(N('is',e=a,pat=s.pat(),line=ln),a.t0);continue
            if op=='??':
                a.handled=True;b=s.binary(l);return s.at(N('coal',a=a,b=b,line=ln),a.t0)
            a=s.at(N('bin',op=op,a=a,b=s.binary(l+1),line=ln),a.t0)
    def unary(s):
        t0=s.p
        if s.c.k=='p' and s.c.v in('-','!','~'):
            ln=s.c.line;op=s.adv().v
            if op=='-' and s.c.k in('int','float') and s.pk().k=='p' and s.pk().v=='.' and s.t[s.p+2].k in('id','rid'):
                # `-2i64.abs()` is `(-2i64).abs()`: the sign belongs to the number
                num=s.at(N('un',op=op,e=s.primary(),line=ln),t0)
                return s.postfix(s.at(N('paren',e=num,line=ln),t0))
            return s.at(N('un',op=op,e=s.unary(),line=ln),t0)
        if s.c.k=='id' and s.c.v in('mut','move','view') and s.pk().k in('id','rid') and s.pk().v not in('is','catch') and not s.pk().nl: 
            ln=s.c.line;m=s.adv().v;return s.at(N('mode',m=m,e=s.unary(),line=ln),t0)
        return s.postfix(s.primary())
    def closure_brace(s):
        """at '{': is it `{ a, b => ...`"""
        i=s.p+1;d=0
        t=s.t
        if t[i].k=='p' and t[i].v=='=>': return True
        while i<len(t):
            x=t[i]
            if x.k=='p' and x.v in'([<': d+=1
            elif x.k=='p' and x.v in')]>': d-=1
            elif x.k=='p' and x.v=='=>' and d==0: return True
            elif x.k=='p' and x.v in(',',':','->','.'): pass
            elif x.k in('id','rid'): 
                if x.v in('match','if','return','let','for'): return False
            else: return False
            if x.k=='p' and x.v=='}': return False
            i+=1
        return False
    @located
    def closure_b(s):
        first=s.p;ln=s.c.line;s.eat('{');ps=[];r=None
        if s.isp('('):
            s.adv()
            while not s.isp(')'):
                m=''
                if s.c.v in('mut','move'): m=s.adv().v
                n=s.ident();t=None
                if s.tryeat(':'): t=s.ty()
                ps.append((m,n,t))
                if not s.tryeat(','): break
            s.eat(')')
            if s.tryeat('->'): r=s.ty()
        else:
            while not s.isp('=>'):
                m=''
                if s.c.v in('mut','move'): m=s.adv().v
                n=s.ident();t=None
                if s.tryeat(':'): t=s.ty()
                ps.append((m,n,t))
                if not s.tryeat(','): break
        s.eat('=>');t0=s.p;st,tail=s.brace_stmts()
        # A brace closure and its inner block share the same span in Blood.
        body=N('block',stmts=st,tail=tail,t0=t0,t1=s.p,start=s.t[first].start,end=s.t[s.p-1].end)
        return N('closure',params=ps,ret=r,body=body,line=ln)
    def args(s):
        s.eat('(');a=[];sv=s.nostruct;s.nostruct=False
        while not s.isp(')'):
            t0=s.p;m=''
            if s.c.k=='id' and s.c.v in('mut','move') and not(s.pk().k=='p' and (s.pk().v in(',',')') or s.pk().v=='.' and not s.pk().sp)): m=s.adv().v   # `move .None`
            nm=None
            if s.c.k in('id','rid') and s.pk().k=='p' and s.pk().v==':' : nm=s.ident();s.adv()
            if s.c.k=='id' and s.c.v in('mut','move') and nm: m=s.adv().v
            e=s.expr()
            if m=='move': e.mv=True
            a.append(s.at(N('arg',mode=m,name=nm,e=e),t0))
            if not s.tryeat(','): break
        s.eat(')');s.nostruct=sv;return a
    def postfix(s,e):
        first=e.t0
        while True:
            # Keep every intermediate base of a chain, not just its final call.
            s.at(e,first)
            t=s.c
            if t.k=='str' and not t.sp and e.k in('name','dot'): e=N('interp',tag=e,s=s.primary(),line=t.line);continue
            if t.k!='p':
                if t.k=='id' and t.v=='catch': 
                    if e.k in('try','tryx') or True:
                        e=s.catch(e);continue
                return e
            if t.v=='.' and s.pk().k in('id','rid'):
                if t.nl and s.pk().v[:1].isupper(): return e
                ln=t.line;s.adv();n=s.ident()
                e=N('dot',e=e,name=n,line=ln);continue
            if t.v=='.' and s.pk().k=='int':
                s.adv();e=N('dot',e=e,name=s.adv().v[0],line=t.line);continue
            if t.v=='?' : s.adv();e.handled=True;e=N('q',e=e,line=t.line);continue
            if t.nl: return e
            if t.v=='(' : e=N('call',f=e,targs=[],args=s.args(),line=t.line);continue
            if t.v=='<' and e.k in('name','dot') and not t.sp:
                sv=s.p;svt=s.t[:];
                try:
                    s.adv();ta=[]
                    while True:
                        if s.c.k=='int': ta.append(('num',s.adv().v[0]))
                        else: ta.append(s.ty())
                        if not s.tryeat(','): break
                    s.closeangle()
                    if s.isp('('): e=N('call',f=e,targs=ta,args=s.args(),line=t.line);continue
                    if s.isp('.'): e.targs=ta;continue
                    if s.isp('{') or (s.isp('}') and e.k=='dot' and s.structname(e)):
                        # A unit variant can carry type arguments without a call: Option.None<u64>.
                        e.targs=ta;continue
                except UnsupportedSyntax: raise
                except SyntaxErr: pass
                s.t=svt;s.p=sv;return e
            if t.v=='[':
                s.adv();sv=s.nostruct;s.nostruct=False;a=b=None;rng=False
                if s.isp('..'): s.adv();rng=True;b=None if s.isp(']') else s.expr()
                else:
                    a=s.expr()
                    if s.isp('..'): s.adv();rng=True;b=None if s.isp(']') else s.expr()
                s.eat(']');s.nostruct=sv
                e=N('range',e=e,a=a,b=b,line=t.line) if rng else N('index',e=e,i=a,line=t.line);continue
            if t.v=='{':
                if e.k in('name','dot') and not s.nostruct and s.structname(e) and s.looks_struct():
                    e=s.structlit(e);continue
                if not s.nostruct and e.k in('call','dot','name') and s.closure_brace():
                    cl=s.closure_b()
                    arg=s.at(N('arg',mode='',name=None,e=cl),cl.t0)
                    if e.k=='call': e.args.append(arg)
                    else: e=N('call',f=e,targs=[],args=[arg],line=t.line)
                    continue
                if not s.nostruct and e.k=='call' and not t.nl and not s.sig:
                    t0=s.p;b=s.block()
                    cl=s.at(N('closure',params=[],ret=None,body=b,line=t.line),t0)
                    e.args.append(s.at(N('arg',mode='',name=None,e=cl),t0));continue
                return e
            return e
    def structname(s,e):
        n=e.name if e.k=='dot' else e.v
        return n[:1].isupper()
    def looks_struct(s):
        a,b=s.pk(1),s.pk(2)
        if a.k=='p' and a.v in('}','..'): return True
        # A shorthand field can be followed by a newline instead of a comma.
        return a.k in('id','rid') and (b.k=='p' and b.v in(':',',','}') or
            b.nl and (b.k in('id','rid') or b.k=='p' and b.v=='..'))
    def structlit(s,e):
        ln=s.c.line;s.eat('{');fs=[];base=None;sv=s.nostruct;s.nostruct=False
        while not s.isp('}'):
            if s.tryeat('..'): base=s.expr();s.tryeat(',');continue
            t0=s.p;com=s.c.com
            n=s.ident();v=None
            if s.tryeat(':'): v=s.expr()
            elif s.strict: v=s.at(N('name',v=n,line=s.t[t0].line),t0)
            fs.append((n,v,com))
            if not s.tryeat(',') and not s.isp('}') and not s.c.nl:
                s.err('expected comma or newline after field')
        s.eat('}');s.nostruct=sv
        return N('lit',name=e,fields=fs,base=base,line=ln)
    def catch(s,e):
        e.handled=True;ln=s.adv().line;s.eat('{');arms=s.arms();s.eat('}');return N('catch',e=e,arms=arms,line=ln)
    def arms(s):
        sv=s.nostruct;s.nostruct=False;arms=[]
        while not s.isp('}'):
            if s.tryeat(',') or s.tryeat(';'): continue
            com=s.c.com;t0=s.p;av=s.inarm;s.inarm=True;p=s.pat();s.inarm=av;g=None
            if s.isid('if'): s.adv();g=s.hexpr()
            s.eat('=>');body_start=s.p
            if s.isp('{') and not s.closure_brace(): b=s.block();b=N('blk',b=b,line=s.c.line)
            elif s.isp('?'): b=N('reraise',line=s.adv().line)
            else:
                st=s.stmt1();b=st.e if st.k=='expr' else N('stmtx',s=st,line=s.c.line)
                if st.k!='expr': st.com=[];st.trail=None;st.line=s.c.line
            s.at(b,body_start)
            end=s.p
            tr=s.t[s.p-1].trail
            if s.isp(','): s.adv();tr=tr or s.t[s.p-1].trail
            arms.append(s.at(N('arm',pat=p,guard=g,body=b,com=com,trail=tr),t0,end))
        s.nostruct=sv
        return arms
    def prefix_is_name(s):
        # Blood's contextual 'fail' and 'try' before delimiters/operators. A
        # touching dot selects a field, but a detached one starts a variant.
        t=s.pk()
        if t.nl or t.k=='eof': return True
        if t.k=='id': return t.v in('else','requires','ensures','is')
        if t.k!='p': return False
        if t.v=='||': return s.pk(2).v!='->'
        if t.v=='.': return not t.sp
        if t.v=='?': return not t.sp and (s.pk(2).nl or s.pk(2).k not in('int','float'))
        return t.v in(',',']',')','}',';','=>','==','!=','<','>','<=','>=','&&','??',
                       '..','..=','=','+','*','/','%','&','^','<<','>>',
                       '+=','-=','*=','/=','%=','|=','&=','^=','<<=','>>=')
    def string_parts(s,t):
        holes=iter(t.holes)
        out=[]
        for kind,v in t.v:
            if kind=='s':
                out.append((kind,v));continue
            base,line,bare=next(holes)
            if bare:
                # Blood includes the '$' in a bare name's span, but both
                # delimiters are outside the span of a braced expression.
                e=N('name',v=v,line=line,start=base,end=base+1+len(v) if base is not None else None)
            else:
                sub=Parser(lex(v,line,origin=base,templates=s.templates),strict=s.strict,templates=s.templates)
                sub.quote_depth=s.quote_depth
                e=sub.expr()
                if sub.c.k!='eof': sub.err('extra input after interpolation expression')
            out.append((kind,e))
        return out
    @located
    def splice(s):
        # Scalar expression splices only. Generator expressions have ordinary
        # syntax, not template scope (Blood syntax/parse/quote.blood).
        ln=s.eat('$').line
        if not s.quote_depth:
            raise UnsupportedSyntax(f'line {ln}: $ hole outside a quote')
        if s.tryeat('('):
            outer=s.quote_depth;s.quote_depth=0
            try: e=s.expr()
            finally: s.quote_depth=outer
            s.eat(')')
        else:
            t0=s.p;line=s.c.line
            e=s.at(N('name',v=s.ident(),line=line),t0)
        return N('splice',e=e,line=ln)
    @located
    def primary(s):
        t=s.c;ln=t.line
        if t.k=='int': s.adv();return N('int',v=t.v[0],suf=t.v[1],line=ln)
        if t.k=='float': s.adv();return N('float',v=t.v[0],suf=t.v[1],line=ln)
        if t.k=='str': s.adv();return N('str',parts=s.string_parts(t),line=ln)
        if t.k=='cstr': s.adv();return N('cstr',v=t.v,line=ln)
        if t.k=='rstr': s.adv();return N('rstr',v=t.v,line=ln)
        if t.k=='bstr': s.adv();return N('bstr',v=t.v,line=ln)
        if t.k=='char': s.adv();return N('char',v=t.v,line=ln)
        if t.k=='p':
            if t.v=='$' and s.templates: return s.splice()
            if t.v=='(':
                s.adv();sv=s.nostruct;s.nostruct=False;es=[]
                tup=False
                while not s.isp(')'):
                    es.append(s.expr())
                    if s.tryeat(','): tup=True
                    else: break
                s.eat(')');s.nostruct=sv
                if len(es)==1 and not tup:
                    inner=es[0]
                    while True:
                        inner.fact_start=t.start;inner.fact_end=s.t[s.p-1].end
                        if inner.k!='paren': break
                        inner=inner.e
                    if inner.k=='closure' and inner.body.start==inner.start:
                        inner.body.fact_start=t.start;inner.body.fact_end=s.t[s.p-1].end
                    return N('paren',e=es[0],line=ln)
                return N('tuple',es=es,line=ln)
            if t.v=='[':
                s.adv();sv=s.nostruct;s.nostruct=False;es=[]
                if s.isp(']'): s.adv();s.nostruct=sv;return N('list',es=[],line=ln)
                e=s.expr()
                if s.tryeat(';'): n=s.expr();s.eat(']');s.nostruct=sv;return N('repeat',e=e,n=n,line=ln)
                if s.isid('for'):
                    s.adv();pt=s.pat(let=True)
                    vty=s.ty() if s.tryeat(':') else None
                    s.eat('in');mode='move' if s.tryeat('move') else '';src=s.expr()
                    if s.isp('..') or s.isp('..='): i=s.adv().v=='..=';src=s.at(N('rng',a=src,b=s.expr(),inc=i,line=ln),src.t0)
                    g=None
                    if s.isid('if'): s.adv();g=s.expr()
                    s.eat(']');s.nostruct=sv;return N('compr',e=e,pat=pt,vty=vty,mode=mode,src=src,g=g,line=ln)
                es=[e]
                while s.tryeat(','):
                    if s.isp(']'): break
                    es.append(s.expr())
                s.eat(']');s.nostruct=sv;return N('list',es=es,line=ln)
            if t.v=='.' and s.pk().k=='p' and s.pk().v=='{': s.adv();return s.structlit(None)
            if t.v=='.' and s.pk().k in('id','rid'):
                s.adv();n=s.ident();a=None;f=None
                if s.isp('(') and not s.c.nl: a=s.args()
                elif s.isp('{') and not s.nostruct and s.looks_struct():
                    f=s.structlit(N('name',v=n)).fields
                return N('var',name=n,args=a,fields=f,line=ln)
            if t.v=='{':
                if s.closure_brace(): return s.closure_b()
                return N('blk',b=s.block(),line=ln)
            if t.v in('|','||'):
                ps=[];r=None
                if t.v=='|':
                    s.adv()
                    while not s.isp('|'):
                        m=''
                        if s.c.v in('mut','move'): m=s.adv().v
                        n=s.ident();ty=None
                        if s.tryeat(':'): ty=s.ty()
                        ps.append((m,n,ty))
                        if not s.tryeat(','): break
                    s.eat('|')
                else: s.adv()
                if s.tryeat('->'): r=s.ty()
                if s.isp('{'): b=s.block()
                else:
                    t0=s.p;e=s.expr();st=s.at(N('expr',e=e,com=[],trail=None,line=ln),t0)
                    b=s.at(N('block',stmts=[st],tail=[]),t0)
                return N('closure',params=ps,ret=r,body=b,line=ln)
            s.err('expr')
        if t.k=='rid': s.adv();return N('name',v=t.v,line=ln)
        if t.k!='id': s.err('expr')
        v=t.v
        if v=='if':
            s.adv();c=s.hexpr();b=s.block();els=None
            if s.isid('else'):
                s.adv()
                if s.isid('if'): els=s.primary()
                else:
                    body=s.block();els=s.at(N('blk',b=body,line=ln),body.t0)
            return N('if',c=c,b=b,els=els,line=ln)
        if v=='match':
            s.adv();mv=''
            if s.isid('move') : s.adv();mv='move'
            e=s.hexpr();s.eat('{');a=s.arms();s.eat('}');return N('match',e=e,arms=a,mv=mv,line=ln)
        if v=='loop':
            s.adv();st=[]
            if s.tryeat('('):
                sv=s.nostruct;s.nostruct=False
                while not s.isp(')'):
                    m=s.adv().v if s.c.v in('mut','move') and s.pk().k in('id','rid') else ''
                    n=s.ident();t=None
                    if s.tryeat(':'): t=s.ty()
                    s.eat('=');st.append((n,t,s.expr()))
                    if not s.tryeat(','): break
                s.eat(')');s.nostruct=sv
            b=s.block();return N('loop',state=st,body=b,line=ln)
        if v in('fail','try') and s.prefix_is_name():
            s.adv();return N('name',v=v,line=ln)
        if v=='quote' and s.pk().v=='{' and not s.nostruct:
            if not s.templates:
                raise UnsupportedSyntax(f'line {ln}: unsupported quote expression; expand compile-time derivers first')
            s.adv();s.quote_depth+=1
            try: body=s.block()
            finally: s.quote_depth-=1
            return N('quote',body=body,line=ln)
        if v=='try':
            s.adv()
            if s.isp('{'): return N('try',b=s.block(),line=ln)
            u=s.unary();u.handled=True;return N('tryx',e=u,line=ln)
        if v in('return','break'):
            s.adv();e=None
            if not s.c.nl and not (s.c.k=='p' and s.c.v in('}',')',',',';')): 
                e=s.expr()
            return N(v,e=e,line=ln)
        if v=='continue':
            s.adv();a=s.args() if s.isp('(') and not s.c.nl else None
            return N('continue',args=a,line=ln)
        if v=='fail': s.adv();return N('fail',e=s.expr(),line=ln)
        if v in('true','false'): s.adv();return N('bool',v=v,line=ln)
        if v=='provide':
            s.adv();t0=s.p;s.skip('{','}');ly=' '.join(str(t.v) for t in s.t[t0+1:s.p-1]);t1=s.p
            s.p=t0;s.eat('{');la=[]
            while not s.isp('}'):
                nm=s.dotted();ar=[]
                if s.tryeat('='): nm=s.dotted()
                if s.tryeat('('):
                    while not s.isp(')'):
                        ar.append(s.expr())
                        if not s.tryeat(','): break
                    s.eat(')')
                la.append((nm,ar));s.tryeat(',')
            s.p=t1
            return N('provide',layers=ly,lays=la,b=s.block(),line=ln)
        if v in('for','while','assert'):
            t0=s.p;st=s.stmt1();st.com=[];st.trail=None;st.t0=t0;st.t1=s.p;st.line=ln;return N('stmtx',s=st,line=ln)
        if v in('let','defer','errdefer'): s.err('statement in expr')
        if v in('scope','fork') and not s.nostruct and s.t[s.p+1].k=='p' and s.t[s.p+1].v=='{' and not s.t[s.p+1].nl:
            s.adv();return N(v,b=s.block(),args=[],line=ln)
        n1=s.t[s.p+1]
        if v in('scope','all','race','race_ok') and not s.nostruct and n1.k=='p' and not n1.nl and (n1.v=='{' or n1.v=='(' and s.t[s.p+2].k in('id','rid') and s.t[s.p+3].v=='='):
            # `scope(max_concurrency = n) { .. }`, `all { a, b }`, `race { a, b }`
            s.adv();args=[]
            if s.tryeat('('):
                while not s.isp(')'):
                    k=s.ident();s.eat('=');args.append((k,s.expr()))
                    if not s.tryeat(','): break
                s.eat(')')
            if v=='scope': return N('scope',b=s.block(),args=args,line=ln)
            s.eat('{');es=[]
            while not s.isp('}'):
                es.append(s.expr())
                if not s.tryeat(','): break
            s.eat('}');return N(v,es=es,args=args,line=ln)
        s.adv();return N('name',v=v,line=ln)
    # ---- patterns
    def pat(s,let=False):
        a=[s.pat1()]
        while not let and s.isp('|'): s.adv();a.append(s.pat1())
        return a[0] if len(a)==1 else s.at(N('por',ps=a),a[0].t0)
    @located
    def pat1(s):
        t=s.c
        if t.k=='p' and t.v=='(':
            s.adv();ps=[];comma=False
            while not s.isp(')'):
                if s.strict and s.isp('..'): s.err('tuple patterns have no rest element')
                ps.append(s.pat())
                if s.tryeat(','): comma=True
                elif not (s.strict and s.c.nl): break
            s.eat(')')
            # Like the compiler, attach the group's span to the enclosed pattern.
            if s.strict and len(ps)==1 and not comma: return ps[0]
            return N('ptup',ps=ps)
        if t.k=='p' and t.v=='[':
            s.adv();ps=[]
            while not s.isp(']'):
                ps.append(s.pat())
                if not s.tryeat(','): break
            s.eat(']');return N('parr',ps=ps)
        if t.k in('int','char','str','bstr','float') or (t.k=='p' and t.v=='-'): 
            e=s.unary() if t.v=='-' else s.primary()
            if s.isp('..=') : s.adv();return N('prange',a=e,b=s.primary(),inc=True)
            return N('plit',e=e)
        if t.k=='id' and t.v in('true','false'): return N('plit',e=s.primary())
        if t.k=='p' and t.v=='..' : s.adv();return N('prest')
        name=[];dot=False
        if t.k=='p' and t.v=='.': s.adv();dot=True
        if (s.isid('mut') or s.isid('view') or s.isid('move')) and s.pk().k in('id','rid') and s.pk().v!='in': s.adv()
        name=[s.ident()]
        while s.isp('.') and not s.c.nl and s.pk().k in('id','rid'): s.adv();name.append(s.ident())
        if s.isp('<') and name[-1][0].isupper():
            s.adv();s.ty()
            while s.tryeat(','): s.ty()
            s.closeangle()
            while s.isp('.') and s.pk().k in('id','rid'): s.adv();name.append(s.ident())
        up=name[-1][:1].isupper()
        if s.isp('(') and not s.c.nl:
            s.adv();ps=[]
            while not s.isp(')'):
                ps.append(s.pat())
                if not s.tryeat(','): break
            s.eat(')');return N('pvar',name=name,args=ps,fields=None)
        if s.isp('{') and up and (s.pk().k in('id','rid') and
                (s.pk(2).v in(',','}',':') or s.strict and s.pk(2).nl) or s.pk().v in('..','}')):
            # in condition headers a brace after a bare variant opens the body
            if s.inarm or (s.pk().v=='}' and not (s.nostruct and s.pk(2).nl)) or s.pk().v=='..' or (s.pk().v!='}' and s.patbrace()):
                s.adv();fs=[];rest=None
                while not s.isp('}'):
                    if s.isp('..'):
                        rest=s.adv();s.tryeat(',')
                        if s.strict and not s.isp('}'): s.err('.. ends the pattern fields')
                        continue
                    t0=s.p;n=s.ident();p=None
                    if s.tryeat(':'): av=s.inarm;s.inarm=True;p=s.pat();s.inarm=av
                    elif s.strict: p=s.at(N('pbind',name=n),t0)
                    fs.append((n,p))
                    if not s.tryeat(',') and not (s.strict and s.c.nl): break
                s.eat('}');node=N('pvar',name=name,args=None,fields=fs)
                if s.strict:
                    node.rest=rest is not None
                    node.rest_span=(rest.start,rest.end) if rest and rest.start is not None else None
                return node
        if dot or up or len(name)>1: return N('pvar',name=name,args=None,fields=None)
        return N('pbind',name=name[0])
    def patbrace(s):
        """after a variant name, at '{': struct pattern or a body block?"""
        d=0;i=s.p
        while True:
            x=s.t[i]
            if x.k=='eof': s.err('unterminated pattern or block')
            if x.k=='p' and x.v=='{': d+=1
            if x.k=='p' and x.v=='}':
                d-=1
                if d==0: break
            i+=1
        nx=s.t[i+1]
        if s.pk(2).k=='p' and s.pk(2).v==':': return True
        if nx.nl: return nx.k=='p' and nx.v in('&&','||')   # a condition over several lines
        # body blocks are followed by a new line / else; patterns by => , ) && { | if =
        return nx.k=='p' and nx.v in('=>',',',')','&&','{','|','=') or nx.k=='id' and nx.v in('if',)

RTFN=r'(?ms)^((?:(?:///[^\n]*|@[\w(,: ")]+)\n)*)((?:pub |priv )?fn )%s((?:<[^\n(]*>)?\([^{]*?)(\{[^\n]*\}|\{\n.*?^\})\n?'
def homes(std):
    """`std.rt.X` of a file outside of `std/rt` -> the name that it has here. Blood's runtime keeps its own functions out of the counts of steps by their
    namespace, so some functions of std stand in `std.rt` with a thin one of the old name in front. Here the old name stands for both."""
    import glob
    o={};gone={}
    for f in sorted(glob.glob(std+'**/*.blood',recursive=True)):
        r=f[len(std):]
        if '_tests' in f or r.startswith(('rt/','sync','tasks','tape')) : continue
        t=open(f).read()
        if 'fn std.rt.' not in t: continue
        ns=re.search(r'(?m)^namespace ([\w.]+)',t)[1]
        for x in dict.fromkeys(re.findall(r'(?m)^(?:pub |priv )?fn std\.rt\.(\w+)[<(]',t)):
            def thin(m):
                a=re.fullmatch(r'\{\s*std\.rt\.%s\(([\w, ]*)\)\s*\}'%x,m[5]);c=lambda l:[re.sub(r'^(mut|move) ','',q.strip()) for q in l if q.strip()]
                return a and not m[3].startswith('std.rt.') and c(a[1].split(','))==c([p.split(':')[0] for p in re.search(r'\((.*?)\)',m[4],re.S)[1].split(',')])
            w=next((m for m in re.finditer(RTFN%r'([\w.]+)',t) if thin(m)),None)
            n=(w[3] if w and w[3].startswith('std.') else ns+'.'+(w[3] if w else x));o[x]=n
            if w: gone.setdefault(f,set()).add(w[3])
    return o,gone
HOMES={}
def parse_file(path,sig=False,*,strict=False):
    path=os.fspath(path)
    with open(path,encoding='utf-8',newline='') as f: t=f.read()
    if strict: return parse_src(t,sig,strict=True)
    original=t;i=path.find('/std/')
    if i>=0 and 'std.rt.' in t:
        std=path[:i+5]
        if not os.path.exists(std+'rt/buf.blood'): import paths;std=paths.PINNED+'std/'   # a changed copy of a test file
        if os.path.exists(std+'rt/buf.blood') and std not in HOMES: HOMES[std]=homes(std)
        o,gone=HOMES.get(std,({},{}))
        for w in gone.get(path,()): t=re.sub(RTFN%re.escape(w),lambda m:'\n'*m[0].count('\n') if 'std.rt.' in m[4] else m[0],t,count=1)   # the lines keep their numbers
        t=re.sub(r'\bstd\.rt\.(\w+)\b(?=[(<])',lambda m:o.get(m[1],m[0]),t)
    return _parse(t,sig,False,original)
def without_derivers(src):
    """The functions that `@deriver(NAME)` names run in the compiler. Their lines are blanked; what they write comes from
    `blood show --expanded` (derive.py)."""
    for n in re.findall(r'(?m)^@deriver\((\w+)\)',src):
        ls=src.split('\n');i=next((i for i,l in enumerate(ls) if re.match(r'(pub |priv )?fn %s\('%n,l)),None)
        if i is None: continue   # it is in another file
        j=i+ls[i:].index('}');a=i
        while a and re.match(r'(@|///)',ls[a-1]): a-=1
        ls[a:j+1]=['']*(j+1-a);src='\n'.join(ls)
    return src
def parse_template_source(src):
    """Inventory only: preserve @deriver, quote blocks and scalar expression splices.

    This is not an emitter input. It never runs generators and intentionally does
    not erase their definitions. Require a compiler expansion before conversion.
    """
    p=Parser(lex(src,templates=True),strict=True,templates=True)
    return p.items(),p.t
def parse_src(src,sig=False,*,strict=False):
    """Strict parsing never runs or removes a user-defined deriver or rewrites std paths."""
    return _parse(src,sig,strict,src)
def _parse(src,sig,strict,original):
    if not strict: src=without_derivers(src)
    # Never expose transformed offsets as matching unmodified compiler input.
    origin=0 if src==original else None
    p=Parser(lex(src,origin=origin),sig,strict=strict);it=p.items();return it,p.t
