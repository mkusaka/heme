"""Whether the Rust of an item still says what its source says. A rule may write something in another way, but what only the
program can name has to be there as often as in the source: calls of its functions, its fields, its variants, and its texts.
This does not prove a translation. It notices a rule that drops a statement, a condition, or an argument."""
import collections,re,share
from bparse import N
SKIP={'com','trail','tail','ty','targs','attrs'}
def same(a,b):
    """Whether two expressions are the same names and fields."""
    if not(isinstance(a,N) and isinstance(b,N)) or a.k!=b.k: return False
    if a.k=='name': return a.v==b.v
    return a.k=='dot' and a.name==b.name and same(a.e,b.e)
def said(e,w,o):
    if isinstance(e,N):
        if e.k=='call' and e.f.k=='dot' and len(e.args)==2 and e.f.name in('view_range','slice','slice_mut','slice_u8_mut'):
            # `x.view_range(a, x.len())` is `x[a..]`: the end is not written
            z=e.args[1];z=z.e if z.k=='arg' else z
            if isinstance(z,N) and z.k=='call' and z.f.k=='dot' and z.f.name=='len' and same(z.f.e,e.f.e):
                o['end']+=1;d=said(z,w,collections.Counter());o.subtract(d)
        if e.k=='call':
            f=e.f;n=f.v if f.k=='name' else f.name if f.k=='dot' else None
            # `s.push(x)` may be the method of std by that name, which a rule spells in another way
            if n and n in w.ownfns and not(f.k=='dot' and n in w.rulenames): o['fn',n]+=1
        # `std.json.X` and `package.name.X` name a namespace, not a field
        elif e.k=='dot' and e.name in w.ownfields and not(e.e.k=='name' and e.e.v in w.roots): o['field',e.name]+=1
        elif e.k in('var','pvar'):
            n=e.name if isinstance(e.name,str) else e.name[-1]
            if n in w.ownvars: o['variant',n]+=1
        elif e.k=='str':
            for k,v in e.parts:
                if k=='s' and len(v)>2: o['text',v.replace('.blood-tmp-','.heme-tmp-')]+=1  # as fixmut writes it
        elif e.k in('if','while'): o['cond','if']+=1
        elif e.k=='bin' and e.op in('&&','||'): o['cond',e.op]+=1
        for k,v in e.__dict__.items():
            # in `s.push(x)` the name behind the dot is that of a method, not of a field
            if e.k=='call' and k=='f' and isinstance(v,N) and v.k=='dot' and v.name in w.rulenames: v=v.e
            if k not in SKIP and isinstance(v,(N,list,tuple)): said(v,w,o)
    elif isinstance(e,(list,tuple)):
        for x in e: said(x,w,o)
    return o
def field_rewrite_credit(text,proofs):
    """Account only for the exact field restore removed by emitted folds.

    A proof comes from the checked shape gate in mutate_moved_field, not
    from a target-specific name exemption. The resulting code must still
    contain the replacement call and field path, with one occurrence per
    proof. Missing replacement text yields a diagnostic, not credit.
    """
    credit=collections.Counter()
    failed=[]
    counts=collections.Counter()
    for p in proofs:
        code=p.get('emitted','');field=p.get('field','')
        counts[code]+=1
        if (p.get('rule')!='mutate-moved-field' or not code or field not in code or
                text.count(code)<counts[code]):
            failed.append(f'unverified move/restore rewrite: {field}')
            continue
        # Source reads and restores the same field; the call writes it
        # once. Credit a field name only, never an unrelated fn/variant.
        credit.update(field.split('.')[1:])
    return credit,failed

def lost(w,nodes,code,rn,*,field_rewrites=()):
    """What the source says more often than the Rust `code`."""
    if not hasattr(w,'ownfns'):
        import b2r_std,b2r;w.roots={'std',b2r.CONF.ns};w.rulenames={k[1] for k in b2r_std.METHOD}
        w.ownfns={n.split('.')[-1] for n,f in w.fn.items() if f.user}|{n for (t,n),f in w.meth.items() if f.user}
        w.ownfns={n for n in w.ownfns if not any(k[1]==n and not f.user for k,f in w.meth.items())}
        tys=[d for n,d in [*w.struct.items(),*w.enum.items()] if getattr(d,'user',False)]
        stdf={f.name for d in w.struct.values() if not getattr(d,'user',False) for f in getattr(d,'fields',[])}
        w.ownfields={f.name for d in tys if d.k=='struct' for f in d.fields}-stdf-w.ownfns-{'len'}
        w.ownvars={v.name for d in tys if d.k=='enum' for v in d.variants}-{'Some','None','Ok','Err'}
    text=re.sub(r'(?m)^\s*//[^\n]*$','',code).replace(share.M,'').replace('.blood-tmp-','.heme-tmp-')
    # an exchange names both places once, and the source names them twice
    text+='\n'.join(m[1] for m in re.finditer(r'mem::(?:swap|replace)\(([^;]*)\)',text))
    words=collections.Counter(re.findall(r"(?:r#)?[A-Za-z_]\w*",text))
    credit,out=field_rewrite_credit(text,field_rewrites)
    S=said(nodes,w,collections.Counter());S.pop('end',None)
    for (k,n),c in S.items():
        if k=='text': have=text.count(n)
        elif k=='cond': continue
        else: have=words[rn(n)]+(credit[n] if k=='field' else 0)
        if have<c: out.append(f'{k} {n[:50]} {have} of {c}')
    o=S
    # A condition may become a `match` or `loop`, so these are only compared as a whole.
    c=sum(v for (k,n),v in o.items() if k=='cond' and n=='if');h=len(re.findall(r'\b(?:if|while|match|matches!|loop|assert!|then_some)\b',text))
    if h<c: out.append(f'conditions {h} of {c}')
    c=sum(v for (k,n),v in o.items() if k=='cond' and n!='if');h=text.count('&&')+text.count('||')+len(re.findall(r'matches!|\| ',text))
    if h<c: out.append(f'&& and || {h} of {c}')
    return out
