"""Lexer and parser for Blood."""
import os,re

class Tok:
    __slots__=('k','v','line','nl','sp','com','trail','i')
    def __init__(s,k,v,line,nl,sp):
        s.k=k;s.v=v;s.line=line;s.nl=nl;s.sp=sp;s.com=[];s.trail=None;s.i=0
    def __repr__(s): return f'{s.k}:{s.v}@{s.line}'

PUN=['...','..=','<<=','>>=','->','=>','==','!=','<=','>=','&&','||','??','<<','>>','..','+=','-=','*=','/=','%=','|=','&=','^=',
     '{','}','(',')','[',']','<','>',',',':',';','.','=','+','-','*','/','%','&','|','^','!','~','?','@','#']
class SyntaxErr(Exception): pass

def lex_string(s,i):
    """returns (parts,end); parts: list of ('s',text)|('e',src,line)"""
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
                d=0;k=j+1
                while True:
                    if s[k]=='"': _,k=lex_string(s,k);continue
                    if s[k]=='{': d+=1
                    if s[k]=='}':
                        d-=1
                        if d==0: break
                    k+=1
                parts.append(('s',buf));buf='';parts.append(('e',s[j+2:k]));j=k+1;continue
            m=re.match(r'[A-Za-z_]\w*',s[j+1:j+80])
            if m: parts.append(('s',buf));buf='';parts.append(('e',m.group(0)));j+=1+len(m.group(0));continue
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

def lex(s,line=1):
    toks=[];i=0;n=len(s);nl=True;sp=True;com=[];last=None
    def add(k,v):
        nonlocal nl,sp,com,last
        t=Tok(k,v,line,nl,sp);t.com=com;t.i=len(toks);com=[];toks.append(t);nl=False;sp=False;last=t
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
            p,e=lex_string(s,i); l0=line
            add('str',p);line+=s.count('\n',i,e);i=e;continue
        if c=='c' and i+1<n and s[i+1]=='"':
            p,e=lex_string(s,i+1);add('cstr',p[0][1]);i=e;continue
        if c=='b' and i+1<n and s[i+1]=='"':
            e=i+2
            while s[e]!='"': e+=2 if s[e]=='\\' else 1
            add('bstr',s[i+2:e]);i=e+1;continue
        if c=='r' and re.match(r'r(#*)"',s[i:i+6]):
            h=re.match(r'r(#*)"',s[i:i+6]).group(1); st=i+2+len(h); e=s.index('"'+h,st)
            add('rstr',s[st:e]);line+=s.count('\n',i,e);i=e+1+len(h);continue
        if c=="'":
            e=i+1
            if s.startswith('\\x',e): e+=4
            elif s.startswith('\\u{',e): e=s.index('}',e)+1
            elif s[e]=='\\': e+=2
            else: e+=1
            assert s[e]=="'",(line,s[i:i+10])
            add('char',s[i+1:e]);i=e+1;continue
        m=re.match(r'r#[A-Za-z_]\w*|[A-Za-z_]\w*',s[i:i+120])
        if m:
            v=m.group(0)
            add('id',v[2:] if v.startswith('r#') else v)
            if v.startswith('r#'): last.k='rid'
            i+=len(v);continue
        m=re.match(r'0x[0-9a-fA-F_]+(?:_?u\d+|_?i\d+)?|0b[01_]+(?:_?[ui]\d+)?|0o[0-7_]+(?:_?[ui]\d+)?|\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d+)?(?:_?[uif]\d+)?',s[i:i+120])
        if m:
            v=m.group(0)
            if v.startswith('0x'):
                mm=re.match(r'(0x[0-9a-fA-F_]+?)_?((?:u8|u16|u32|u64|i8|i16|i32|i64))?$',v); num,suf=mm.group(1),mm.group(2)
            else:
                mm=re.match(r'(.*?)_?((?:[uif])(?:8|16|32|64))?$',v); num,suf=mm.group(1),mm.group(2)
            isf=not v.startswith('0x') and ('.' in num or 'e' in num or 'E' in num or (suf or '').startswith('f'))
            add('float' if isf else 'int',(num,suf));i+=len(v);continue
        for p in PUN:
            if s.startswith(p,i): add('p',p);i+=len(p);break
        else: raise SyntaxErr(f'line {line}: {s[i:i+20]!r}')
    add('eof','');return toks

class N:
    def __init__(self,k,**kw): self.k=k;self.__dict__.update(kw)
    def __repr__(s): return 'N('+', '.join(f'{a}={b!r}' for a,b in s.__dict__.items() if a not in('t0','t1'))+')'

KNOWN={'cli.Value','Value','Command','repr','inline','cold','derive','overflow','budget','timeout','cli.Command','std.Name','std.Json','target','align','interpolator','export','verify.Statechart','link','thread_local','interior_mut','prelude','deriver','lang','indirect','c_fn','c_symbol','target_feature','tag','skip','ptr','std.Eq','std.Hash','std.Show','std.Default','std.Ord','std.Clone','std.Soa','intrinsic','std.Bits','std.meta','std.Pack','std.bind.Pack','trials','seed'}
UNKNOWN={}
class Attr(tuple):
    """(name, text of the arguments); `args` holds them parsed, as [N('arg', name, e)], or None."""
    args=None
class Parser:
    def __init__(s,toks,sig_only=False): s.t=toks;s.p=0;s.inarm=False;s.nostruct=False;s.sig=sig_only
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
            t=s.c;t2=Tok('p','>',t.line,False,False);t2.i=t.i;s.t[s.p]=t2;return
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
            it=s.item()
            if it is None: continue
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
            s.adv();n=s.dotted();txt=''
            if s.isp('(') :
                st=s.p;s.skip('(',')');txt=' '.join(str(x.v) for x in s.t[st+1:s.p-1])
            q=Attr((n,txt))
            if txt:
                end=s.p;s.p=st
                try: q.args=s.args() ;ok=s.p==end
                except (SyntaxErr,IndexError): ok=False
                if not ok: q.args=None
                s.p=end
            a.append(q)
            if not s.sig and n not in KNOWN: UNKNOWN[n]=s.c.line;s.err(f'attribute @{n}')
        return a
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
            com=s.c.com;at=s.attrs();m=''
            if s.isp('...'): s.adv()
            if s.c.v in('mut','move','view') and s.pk().k in('id','rid'): m=s.adv().v
            n=s.ident();s.eat(':');t=s.ty();d=None
            if s.tryeat('='): d=s.expr()
            ps.append(N('param',mode='' if m=='view' else m,name=n,ty=t,default=d,com=com,attrs=at))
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
                if k=='ensures':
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
                com=s.c.com;at=s.attrs();fv=''
                while s.c.v in('pub','priv') and s.pk().k in('id','rid'): fv=s.adv().v
                fn=s.ident();s.eat(':');t=s.ty();d=None
                if s.tryeat('='):
                    d=s.expr()
                tr=s.t[s.p-1].trail
                fs.append(N('field',name=fn,ty=t,default=d,com=com,trail=tr,attrs=at,vis=fv))
                if s.tryeat(','): fs[-1].trail=fs[-1].trail or s.t[s.p-1].trail
                s.tryeat(';')
            tail=s.c.com
            s.eat('}');return N('struct',name=n,gen=g,fields=fs,tail=tail)
        if c=='enum':
            s.adv();n=s.dotted();g=s.generics();s.eat('{');vs=[]
            while not s.isp('}'):
                com=s.c.com;at=s.attrs();dfl={};fattrs={}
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
                vs.append(N('variant',name=vn,kind=kind,fields=fl,com=com,trail=s.t[s.p-1].trail,attrs=at,defaults=dfl,val=val,fattrs=fattrs))
                if s.tryeat(','): vs[-1].trail=vs[-1].trail or s.t[s.p-1].trail
            s.eat('}');return N('enum',name=n,gen=g,variants=vs)
        if c in('impl','trait'):
            s.adv();g=s.generics();n=s.ty1();forty=None
            if c=='trait' and s.isp('<'): s.generics()
            if s.tryeat(':'): s.ty1()
            if s.tryeat('for'): forty=s.ty()
            fns=[]
            s.eat('{')
            while not s.isp('}'):
                com=s.c.com;at=s.attrs()
                while s.c.v in('pub','priv'): s.adv()
                if s.tryeat(';'): continue
                if s.c.v!='fn': s.err('impl item')
                f=s.item();f.com=com;f.attrs=at;f.line=0;f.ns='';fns.append(f)
            s.eat('}');return N(c,gen=g,tr=n,forty=forty,fns=fns)
        if c=='type':
            s.adv();n=s.dotted();s.generics();s.eat('=');t=s.ty()
            w=None
            if s.isid('where'): s.adv();w=(s.skipexpr(),True)[1] if s.sig else s.expr()
            s.tryeat(';')
            return N('alias',name=n,ty=t,where=w)
        if c in('test','prop'):
            s.adv();t=s.adv();name=''.join(p[1] for p in t.v) if t.k=='str' else t.v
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
                com=s.c.com;at=s.attrs()
                while s.c.v in('pub','priv'): s.adv()
                f=s.item();f.com=com;f.attrs=at;f.line=0;f.ns=''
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
                com=s.c.com;at=s.attrs()
                if s.isid('let'):
                    s.adv();ln=s.ident();s.eat(':');t=s.ty();s.eat('=');lets.append((ln,t,s.expr()));continue
                if s.isid('defer'): s.adv();defers.append(s.expr());continue
                f=s.item();f.com=com;f.attrs=at;f.line=0;f.ns='';fns.append(f)
            s.eat('}');return N('layer',name=n,params=ps,svc=sv[0].split('.')[-1],svcs=sv,fns=fns,lets=lets,fwd=fwd,defers=defers,needs=needs)
        # unknown item: skip to its closing brace
        if s.sig or c in('layer','service','shareable','bundle'):
            s.skipped=getattr(s,'skipped',[])+[(c,s.c.line)]
            while not s.isp('{') and not s.isp(';') and s.c.k!='eof' and not (s.c.nl and s.p and s.isp('@')): s.adv()
            if s.isp('{'): s.skip('{','}')
            else: s.tryeat(';')
            if s.isp('{'): s.skip('{','}')
            return None
        s.err('item')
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
    def block(s):
        t0=s.p;s.eat('{');st=[];sv=s.nostruct;s.nostruct=False
        while not s.isp('}'):
            if s.tryeat(';'): continue
            st.append(s.stmt())
        tail=s.c.com
        s.eat('}');s.nostruct=sv
        return N('block',stmts=st,tail=tail,t0=t0,t1=s.p)
    def stmt(s):
        t0=s.p;n=s.stmt1();n.com=s.t[t0].com;n.line=s.t[t0].line;n.t0=t0
        if s.isp(';'): s.adv()
        n.t1=s.p;n.trail=s.t[s.p-1].trail
        return n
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
                inc=s.adv().v=='..=';e=N('rng',a=e,b=s.hexpr(),inc=inc,line=s.c.line)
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
            if op=='is': a=N('is',e=a,pat=s.pat(),line=ln);continue
            if op=='??':
                a.handled=True;b=s.binary(l);return N('coal',a=a,b=b,line=ln)
            a=N('bin',op=op,a=a,b=s.binary(l+1),line=ln)
    def unary(s):
        if s.c.k=='p' and s.c.v in('-','!','~'):
            ln=s.c.line;op=s.adv().v
            if op=='-' and s.c.k in('int','float') and s.pk().k=='p' and s.pk().v=='.' and s.t[s.p+2].k in('id','rid'):
                # `-2i64.abs()` is `(-2i64).abs()`: the sign belongs to the number
                return s.postfix(N('paren',e=N('un',op=op,e=s.primary(),line=ln),line=ln))
            return N('un',op=op,e=s.unary(),line=ln)
        if s.c.k=='id' and s.c.v in('mut','move','view') and s.pk().k in('id','rid') and s.pk().v not in('is','catch') and not s.pk().nl: 
            ln=s.c.line;m=s.adv().v;return N('mode',m=m,e=s.unary(),line=ln)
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
    def closure_b(s):
        ln=s.c.line;s.eat('{');ps=[];r=None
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
        s.eat('=>');st=[];sv=s.nostruct;s.nostruct=False;t0=s.p
        while not s.isp('}'):
            if s.tryeat(';'): continue
            st.append(s.stmt())
        tail=s.c.com;s.eat('}');s.nostruct=sv
        return N('closure',params=ps,ret=r,body=N('block',stmts=st,tail=tail,t0=t0,t1=s.p),line=ln)
    def args(s):
        s.eat('(');a=[];sv=s.nostruct;s.nostruct=False
        while not s.isp(')'):
            m=''
            if s.c.k=='id' and s.c.v in('mut','move') and not(s.pk().k=='p' and (s.pk().v in(',',')') or s.pk().v=='.' and not s.pk().sp)): m=s.adv().v   # `move .None`
            nm=None
            if s.c.k in('id','rid') and s.pk().k=='p' and s.pk().v==':' : nm=s.ident();s.adv()
            if s.c.k=='id' and s.c.v in('mut','move') and nm: m=s.adv().v
            e=s.expr()
            if m=='move': e.mv=True
            a.append(N('arg',mode=m,name=nm,e=e))
            if not s.tryeat(','): break
        s.eat(')');s.nostruct=sv;return a
    def postfix(s,e):
        while True:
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
            if t.v=='.' and s.pk().k=='float':
                s.adv();a,b=s.adv().v[0].split('.')
                e=N('dot',e=N('dot',e=e,name=a,line=t.line),name=b,line=t.line);continue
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
                    if e.k=='call': e.args.append(N('arg',mode='',name=None,e=cl))
                    else: e=N('call',f=e,targs=[],args=[N('arg',mode='',name=None,e=cl)],line=t.line)
                    continue
                if not s.nostruct and e.k=='call' and not t.nl and not s.sig:
                    t0=s.p;b=s.block()
                    e.args.append(N('arg',mode='',name=None,e=N('closure',params=[],ret=None,body=b,line=t.line)));continue
                return e
            return e
    def structname(s,e):
        n=e.name if e.k=='dot' else e.v
        return n[:1].isupper()
    def looks_struct(s):
        a,b=s.pk(1),s.pk(2)
        if a.k=='p' and a.v in('}','..'): return True
        return a.k in('id','rid') and b.k=='p' and b.v in(':',',','}')
    def structlit(s,e):
        ln=s.c.line;s.eat('{');fs=[];base=None;sv=s.nostruct;s.nostruct=False
        while not s.isp('}'):
            if s.tryeat('..'): base=s.expr();s.tryeat(',');continue
            com=s.c.com
            n=s.ident();v=None
            if s.tryeat(':'):
                v=s.expr()
            fs.append((n,v,com))
            if not s.tryeat(','): 
                if s.isp('}'): break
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
            s.eat('=>')
            if s.isp('{') and not s.closure_brace(): b=s.block();b=N('blk',b=b,line=s.c.line)
            elif s.isp('?'): b=N('reraise',line=s.adv().line)
            else:
                st=s.stmt1();b=st.e if st.k=='expr' else N('stmtx',s=st,line=s.c.line)
                if st.k!='expr': st.com=[];st.trail=None;st.t0=t0;st.t1=s.p;st.line=s.c.line
            tr=s.t[s.p-1].trail
            if s.isp(','): s.adv();tr=tr or s.t[s.p-1].trail
            arms.append(N('arm',pat=p,guard=g,body=b,com=com,trail=tr))
        s.nostruct=sv
        return arms
    def primary(s):
        t=s.c;ln=t.line
        if t.k=='int': s.adv();return N('int',v=t.v[0],suf=t.v[1],line=ln)
        if t.k=='float': s.adv();return N('float',v=t.v[0],suf=t.v[1],line=ln)
        if t.k=='str': s.adv();return N('str',parts=[(p[0],p[1] if p[0]=='s' else Parser(lex(p[1],ln)).expr()) for p in t.v],line=ln)
        if t.k=='cstr': s.adv();return N('cstr',v=t.v,line=ln)
        if t.k=='rstr': s.adv();return N('rstr',v=t.v,line=ln)
        if t.k=='bstr': s.adv();return N('bstr',v=t.v,line=ln)
        if t.k=='char': s.adv();return N('char',v=t.v,line=ln)
        if t.k=='p':
            if t.v=='(':
                s.adv();sv=s.nostruct;s.nostruct=False;es=[]
                tup=False
                while not s.isp(')'):
                    es.append(s.expr())
                    if s.tryeat(','): tup=True
                    else: break
                s.eat(')');s.nostruct=sv
                if len(es)==1 and not tup: return N('paren',e=es[0],line=ln)
                return N('tuple',es=es,line=ln)
            if t.v=='[':
                s.adv();sv=s.nostruct;s.nostruct=False;es=[]
                if s.isp(']'): s.adv();s.nostruct=sv;return N('list',es=[],line=ln)
                e=s.expr()
                if s.tryeat(';'): n=s.expr();s.eat(']');s.nostruct=sv;return N('repeat',e=e,n=n,line=ln)
                if s.isid('for'):
                    s.adv();pt=s.pat(let=True);s.eat('in');src=s.expr()
                    if s.isp('..') or s.isp('..='): i=s.adv().v=='..=';src=N('rng',a=src,b=s.expr(),inc=i,line=ln)
                    g=None
                    if s.isid('if'): s.adv();g=s.expr()
                    s.eat(']');s.nostruct=sv;return N('compr',e=e,pat=pt,src=src,g=g,line=ln)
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
                    t0=s.p;e=s.expr();b=N('block',stmts=[N('expr',e=e,com=[],trail=None,t0=t0,t1=s.p,line=ln)],tail=[],t0=t0,t1=s.p)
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
                else: els=N('blk',b=s.block(),line=ln)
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
        return a[0] if len(a)==1 else N('por',ps=a)
    def pat1(s):
        t=s.c
        if t.k=='p' and t.v=='(':
            s.adv();ps=[]
            while not s.isp(')'):
                ps.append(s.pat())
                if not s.tryeat(','): break
            s.eat(')');return N('ptup',ps=ps)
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
        if t.k=='id' and t.v in('true','false'): s.adv();return N('plit',e=N('bool',v=t.v,line=t.line))
        if t.k=='p' and t.v=='..' : s.adv();return N('prest')
        name=[];dot=False
        if t.k=='p' and t.v=='.': s.adv();dot=True
        if (s.isid('mut') or s.isid('view') or s.isid('move')) and s.pk().k in('id','rid'): s.adv()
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
        if s.isp('{') and up and (s.pk().k in('id','rid') and s.pk(2).v in(',','}',':') or s.pk().v in('..','}')) and not (s.nostruct and not dot and False):
            # in condition headers a brace after a bare variant opens the body
            if s.inarm or (s.pk().v=='}' and not (s.nostruct and s.pk(2).nl)) or s.pk().v=='..' or (s.pk().v!='}' and s.patbrace()):
                s.adv();fs=[]
                while not s.isp('}'):
                    if s.tryeat('..'): s.tryeat(',');continue
                    n=s.ident();p=None
                    if s.tryeat(':'): av=s.inarm;s.inarm=True;p=s.pat();s.inarm=av
                    fs.append((n,p))
                    if not s.tryeat(','): break
                s.eat('}');return N('pvar',name=name,args=None,fields=fs)
        if dot or up or len(name)>1: return N('pvar',name=name,args=None,fields=None)
        return N('pbind',name=name[0])
    def patbrace(s):
        """after a variant name, at '{': struct pattern or a body block?"""
        d=0;i=s.p
        while True:
            x=s.t[i]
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
def parse_file(path,sig=False):
    t=open(path).read();i=path.find('/std/')
    if i>=0 and 'std.rt.' in t:
        std=path[:i+5]
        if not os.path.exists(std+'rt/buf.blood'): import paths;std=paths.PINNED+'std/'   # a changed copy of a test file
        if os.path.exists(std+'rt/buf.blood') and std not in HOMES: HOMES[std]=homes(std)
        o,gone=HOMES.get(std,({},{}))
        for w in gone.get(path,()): t=re.sub(RTFN%re.escape(w),lambda m:'\n'*m[0].count('\n') if 'std.rt.' in m[4] else m[0],t,count=1)   # the lines keep their numbers
        t=re.sub(r'\bstd\.rt\.(\w+)\b(?=[(<])',lambda m:o.get(m[1],m[0]),t)
    return parse_src(t,sig)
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
def parse_src(src,sig=False):
    src=without_derivers(src)
    p=Parser(lex(src),sig);it=p.items();return it,p.t
