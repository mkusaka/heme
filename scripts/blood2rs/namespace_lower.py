"""A fail-closed, copy-on-write bridge from the canonical plan to legacy b2r.

This is deliberately a small source-bound subset, NOT a new name resolver or
a claim of whole-package translation. Only exact canonical declarations and
paths in the original source are lowered. Nontrivial dispatch, generic owner
selection, opaque derive/ABI/reflection, and unsupported syntax stop emission.
"""
from dataclasses import dataclass
from hashlib import sha256
from types import MappingProxyType

import bparse
from namespace_plan import NamespacePlan, Unit, Key, Context, PlanError, path, rust_ident


class LoweringError(PlanError):
    pass


@dataclass(frozen=True)
class SourceInput:
    file: str
    source: bytes
    items: list | tuple
    default_namespace: str = ''


@dataclass(frozen=True)
class ParameterWitness:
    file: str
    source_sha256: str
    start: int
    end: int
    parameter: str
    declared_type: str
    owner: Key


@dataclass(frozen=True)
class VariantShape:
    kind: str
    fields: tuple


@dataclass(frozen=True)
class Rewrite:
    file: str
    source_sha256: str
    start: int
    end: int
    exact_span: bool
    caller: str
    before: str
    after: str
    binding: Key
    definition_file: str
    definition_start: int
    definition_end: int
    definition_sha256: str
    proof: str
    parameter_witness: ParameterWitness | None = None
    required_show_label: str | None = None


@dataclass(frozen=True)
class Lowered:
    items: object  # root-relative file -> original or copy-on-write item list
    aliases: object  # exact root Key -> new legacy identifier
    events: tuple[Rewrite, ...]
    plan: NamespacePlan


_TOP = frozenset({'struct','enum','fn','const','test'})
_NODES = frozenset('''arg arm assert assign bin blk block bool break bstr call char const
continue dot enum expr fail field float fn if index int is let list lit match
mode name param paren pbind plit por ptup pvar q range repeat return rng rstr
stmtx str struct test tuple un var variant while'''.split())
_SIMPLE_ATTRS = frozenset({'inline','cold','overflow','budget'})
_META_BASES = ('std.meta','std.bind','std.Name','std.Json','std.Show','std.name','std.show','abi')
_META_NAMES = frozenset({'type_name','typename','type_id','type_of','name_of','reflect'})


def _nodes(value):
    if isinstance(value,bparse.N):
        yield value
        for v in vars(value).values(): yield from _nodes(v)
    elif isinstance(value,bparse.Attr):
        yield from _nodes(value.args)
    elif isinstance(value,(tuple,list,dict)):
        for v in (value.values() if isinstance(value,dict) else value):
            yield from _nodes(v)


def _same(a,b):
    """Check the source-supplied AST against a fresh strict parse, including spans."""
    if type(a) is not type(b):
        return False
    if isinstance(a,bparse.N):
        return _same(vars(a),vars(b))
    if isinstance(a,bparse.Attr):
        return tuple(a)==tuple(b) and _same(vars(a),vars(b))
    if isinstance(a,dict):
        return a.keys()==b.keys() and all(_same(v,b[k]) for k,v in a.items())
    if isinstance(a,(list,tuple)):
        return len(a)==len(b) and all(_same(x,y) for x,y in zip(a,b))
    return a==b


def _dotted(n):
    if not isinstance(n,bparse.N):
        return None
    parts=[]
    while n.k=='dot':
        if not isinstance(n.name,str) or not isinstance(n.e,bparse.N):
            return None
        parts.append(n.name);n=n.e
    if n.k=='name' and isinstance(n.v,str):
        try:
            return path('.'.join([n.v]+list(reversed(parts))))
        except PlanError:
            return None
    return None


def _has_path_generics(n):
    while isinstance(n,bparse.N):
        if getattr(n,'targs',()):
            return True
        if n.k!='dot':
            break
        n=n.e
    return False


def _normal_names(it):
    return {path(name) for name in it if name}


def _scope(n):
    """Known outer parameters/generics plus conservative possible lexical binders.

    A later let, branch pattern or nested binder may not be in scope. Never
    treat its mere presence in the body as proof of a global or local binding.
    """
    known_term=_normal_names(p.name for p in getattr(n,'params',()) if isinstance(p,bparse.N))
    known_type=_normal_names(g[0] for g in getattr(n,'gen',()) if isinstance(g,tuple))
    all_term,all_type=set(known_term),set(known_type)
    for node in _nodes(n):
        if node.k in ('param','pbind'):
            all_term.add(path(node.name))
        if node.k=='closure':
            all_term.update(_normal_names(p[1] for p in node.params if isinstance(p,tuple)))
        if node.k=='loop':
            all_term.update(_normal_names(p[0] for p in node.state if isinstance(p,tuple)))
        for g in getattr(node,'gen',()) or ():
            if isinstance(g,tuple):
                all_type.add(path(g[0]))
    return known_term,known_type,all_term,all_type


def _derive_traits(n):
    return tuple(_dotted(x.e) for a in getattr(n,'attrs',()) if a[0]=='derive' for x in a.args or ())


def _attributes(n,refuse,preserve_show_names):
    """Only proven non-name-bearing built-ins in the initial subset."""
    for a in getattr(n,'attrs',()):
        if a[0] in _SIMPLE_ATTRS:
            # Attributes carry source spellings outside the regular type/path
            # AST fields; complex expressions are intentionally not lowered.
            if any(arg.e.k not in ('int','bool') and not (
                    a[0]=='overflow' and arg.e.k=='name' and arg.e.v in ('wrap','checked','saturate','trap')
                ) for arg in a.args or ()):
                refuse(n,'complex attribute argument')
            continue
        if a[0]=='derive' and a.args and n.k in ('struct','enum'):
            allowed={'Copy','Eq','Hash'}
            if preserve_show_names:
                allowed.add('Show')
            accepted=allowed|{'std.'+k for k in allowed}
            traits=[_dotted(x.e) for x in a.args]
            if all(t in accepted for t in traits):
                continue
        refuse(n,'name-bearing or unsupported attribute @'+a[0])


def _changed(old,updates):
    actual={k:v for k,v in updates.items() if getattr(old,k,None) is not v}
    if not actual:
        return old
    node=bparse.N(old.k)
    node.__dict__.update(vars(old))
    node.__dict__.update(actual)
    # The rewritten node MUST NOT match the original facts on its numeric
    # position. Unchanged descendants retain identity and original locations.
    node.start=node.end=None
    node.__dict__.pop('fact_start',None)
    node.__dict__.pop('fact_end',None)
    node.__dict__.pop('fact_impl_marker',None)
    return node


def _root_aliases(plan,records,reserved):
    selected=set()
    for c in plan.collisions:
        if c.owner is not None:
            raise LoweringError(f'associated Rust identifier collision not lowered: {c.owner.full}.{c.preferred}')
        for k in c.keys:
            s=plan.symbols[k]
            if s.owner is not None or s.declaration.kind not in ('struct','enum','const','fn'):
                raise LoweringError(f'unsupported root collision {k!r}')
            selected.add(k)
    if not selected:
        return {}
    occupied=set(reserved)
    occupied.update(rust_ident(s.short) for s in plan.symbols.values())
    occupied.update(n for s in plan.symbols.values() for _,n in s.emitted_names)
    # Reserve all original identifier tokens as well: a newly coined global
    # identifier must not become a local/parameter/generic name in Rust.
    for r in records:
        for t in bparse.lex(r.source.decode('utf-8')):
            if t.k in ('id','rid'):
                occupied.add(rust_ident(t.v.removeprefix('r#')))
    names={}
    for k in sorted(selected):
        kind=plan.symbols[k].declaration.kind
        prefix='B2rType_' if k.space=='type' else 'B2R_CONST_' if kind=='const' else 'b2r_value_'
        stem=prefix+'__'.join(rust_ident(seg) for seg in k.full.split('.'))
        if k.private_file:
            stem+='__priv_'+sha256(k.private_file.encode()).hexdigest()[:12]
        candidate=stem
        if candidate in occupied:
            h=sha256((k.space+'\0'+k.full+'\0'+k.private_file).encode()).hexdigest()[:12]
            candidate=stem+'__'+h
        stem=candidate;i=0
        while candidate in occupied:
            i+=1;candidate=f'{stem}_{i}'
        occupied.add(candidate);names[k]=candidate
    return names


class _LowerItem:
    def __init__(self,plan,aliases,record,item,variants,preserve_show_names):
        self.plan=plan
        self.aliases=aliases
        self.variant_shapes=variants
        self.preserve_show_names=preserve_show_names
        self.record=record
        self.item=item
        self.symbol=plan.by_decl(record.file,item.start,item.end)
        lexical=path(item.ns) if item.ns else path(record.default_namespace) if record.default_namespace else ''
        self.ctx=plan.context(self.symbol.key) if self.symbol else Context(record.file,lexical)
        self.caller=self.symbol.key.full if self.symbol else lexical+'.'+item.name if lexical else item.name
        self.events=[]
        self.root_tails={plan.symbols[k].short for k in aliases}
        self.members={s.short for s in plan.symbols.values() if s.owner in aliases}
        self.variants={s.short for s in plan.symbols.values()
                       if s.owner in aliases and s.key.space=='variant'}
        self.methods={s.short for s in plan.symbols.values()
                      if s.owner in aliases and s.key.space=='method'}
        self.kt,self.kg,self.pt,self.pg=_scope(item)

    def refuse(self,n,reason):
        where=bparse.fact_span(n) if isinstance(n,bparse.N) else None
        raise LoweringError(f'{self.record.file}:{where[0] if where else self.item.start}: {self.caller}: {reason}')

    def relevant(self,spelling):
        parts=spelling.split('.')
        return any(seg in self.root_tails for seg in parts) or (
            len(parts)>1 and parts[-1] in self.members)

    def reflection(self,spelling,n):
        if any(spelling==pre or spelling.startswith(pre+'.') for pre in _META_BASES) or spelling.split('.')[-1] in _META_NAMES:
            self.refuse(n,'reflection or ABI lookup needs checked lowering: '+spelling)

    def target_parts(self,key):
        if key in self.aliases:
            return (self.aliases[key],)
        s=self.plan.symbols[key]
        if s.owner in self.aliases:
            return self.aliases[s.owner],s.short
        return None

    def event(self,node,old,new,key,proof,exact=True,witness=None,show_label=None):
        span=bparse.fact_span(node)
        if span is None:
            self.refuse(node,'rewrite lacks an original source anchor')
        definition=self.plan.symbols[key].declaration.anchor
        self.events.append(Rewrite(self.record.file,self.plan.files[self.record.file],
            *span,exact,self.caller,old,new,key,definition.file,definition.start,
            definition.end,definition.source_sha256,proof,witness,show_label))

    def choose(self,spelling,spaces,node,*,role):
        self.reflection(spelling,node)
        head=spelling.split('.')[0]
        typed=role=='type'
        known,possible=(self.kg,self.pg) if typed else (self.kt,self.pt)
        if not typed and head in self.pg and self.relevant(spelling):
            self.refuse(node,'generic owner selection requires compiler binding: '+spelling)
        if role=='callee' and '.' in spelling and head in possible:
            self.refuse(node,'receiver call requires compiler binding for '+spelling)
        if not self.relevant(spelling):
            if role=='callee' and '.' in spelling and not spelling.startswith('std.'):
                proven=[self.plan.lookup(sp,spelling,self.ctx,bound_names=known)
                        for sp in ('value','method','variant','type')]
                if sum(r.resolved for r in proven)!=1:
                    self.refuse(node,'unresolved qualified callee or receiver: '+spelling)
            return None
        if head in possible:
            if head not in known:
                self.refuse(node,'local/generic scope is ambiguous for '+spelling)
            if role=='callee' and '.' in spelling:
                self.refuse(node,'receiver dispatch requires compiler binding for '+spelling)
            if role in ('literal','pattern') and not typed:
                self.refuse(node,'nominal path shadowed by local binder '+spelling)
            return None
        matches=[]
        for sp in spaces:
            r=self.plan.lookup(sp,spelling,self.ctx,bound_names=known)
            if r.resolved:
                matches.append(r.symbol.key)
            elif r.status=='ambiguous':
                self.refuse(node,'ambiguous canonical binding for '+spelling)
        if len(matches)!=1:
            self.refuse(node,'no unique canonical proof for '+spelling)
        key=matches[0]
        parts=self.target_parts(key)
        if parts is None:
            return None
        return key,parts

    def _expr_path(self,n,role='path'):
        spelling=_dotted(n)
        if spelling is None:
            return None
        spaces=('type','variant') if role in ('literal','pattern') else ('value','method','type','variant')
        chosen=self.choose(spelling,spaces,n,role=role)
        if chosen is None:
            return n
        if _has_path_generics(n):
            self.refuse(n,'specialized associated/nominal path requires compiler type arguments')
        key,parts=chosen
        new=bparse.N('name',v=parts[0],line=getattr(n,'line',0))
        for part in parts[1:]:
            new=bparse.N('dot',e=new,name=part,line=getattr(n,'line',0))
        # Preserve expression-mode flags, not original path fields or positions.
        for attr in ('mv','handled'):
            if hasattr(n,attr):
                setattr(new,attr,getattr(n,attr))
        self.event(n,spelling,'.'.join(parts),key,'exact_lexical_path')
        return new

    def match_witness(self,match):
        # This is syntactic type evidence from an explicit outer parameter,
        # not an inference from the first arm or the variant's last segment.
        # Any same-name inner binder anywhere is conservatively disqualifying.
        if self.item.k!='fn' or match.e.k!='name':
            return None
        name=path(match.e.v)
        params=[p for p in self.item.params if path(p.name)==name]
        if len(params)!=1:
            return None
        if any(n.k=='pbind' and path(n.name)==name for n in _nodes(self.item)):
            return None
        if any(n.k=='closure' or n.k=='loop' for n in _nodes(self.item)):
            return None
        param=params[0]
        ty=param.ty
        if not ty or ty[0]!='path' or ty[2]:
            return None
        result=self.plan.lookup('type',ty[1],self.ctx,bound_names=self.kg)
        if not result.resolved or result.symbol.declaration.kind!='enum':
            return None
        span=bparse.fact_span(param)
        if span is None:
            return None
        return ParameterWitness(self.record.file,self.plan.files[self.record.file],
            *span,name,path(ty[1]),result.symbol.key)

    def shorthand(self,n,spelling,witness):
        if witness is None:
            self.refuse(n,'implicit variant pattern owner requires compiler evidence: '+spelling)
        a,b=bparse.fact_span(n)
        if not self.record.source[a:b].lstrip().startswith(b'.'):
            self.refuse(n,'bare variant/type pattern requires explicit owner: '+spelling)
        candidates=[key for key,shape in self.variant_shapes.items()
                    if self.plan.symbols[key].owner==witness.owner and self.plan.symbols[key].short==spelling
                    and key.private_file in ('',self.record.file)]
        if len(candidates)!=1:
            self.refuse(n,'typed parameter has no unique visible variant '+spelling)
        key=candidates[0]
        shape=self.variant_shapes[key]
        args,fields=n.args,n.fields
        if shape.kind=='unit':
            ok=args is None and fields is None
        elif shape.kind=='tup':
            ok=isinstance(args,list) and fields is None and len(args)==len(shape.fields)
        elif shape.kind in ('rec','one'):
            actual=tuple(path(k) for k,_ in fields) if isinstance(fields,list) else ()
            ok=(isinstance(fields,list) and args is None and not getattr(n,'rest',False) and
                len(actual)==len(set(actual)) and set(actual)==set(shape.fields))
        else:
            ok=False
        if not ok:
            self.refuse(n,'variant pattern shape differs from explicit parameter enum: '+spelling)
        parts=self.target_parts(key)
        if parts is not None:
            self.event(n,'.'+spelling,'.'.join(parts),key,'exact_typed_parameter_pattern',witness=witness)
        return parts

    def visit(self,value,parent=None,role=None,witness=None):
        if isinstance(value,bparse.Attr):
            # Attributes were separately checked against the safe subset.
            return value
        if isinstance(value,bparse.N):
            n=value
            if n.k not in _NODES:
                self.refuse(n,'unsupported syntax in namespace bridge: '+n.k)
            _attributes(n,self.refuse,self.preserve_show_names)
            if n.k=='name' and n.v=='self' and self.symbol and self.target_parts(self.symbol.key):
                self.refuse(n,'self reference after binding rename requires compiler identity')
            if n.k=='call':
                if n.targs:
                    self.refuse(n,'generic specialization requires compiler binding')
                if _dotted(n.f) is None:
                    self.refuse(n,'computed callee requires compiler binding')
            if n.k in ('name','dot'):
                if _has_path_generics(n):
                    self.refuse(n,'specialized path requires checked lowering')
                candidate=self._expr_path(n,role or 'path')
                if candidate is not None and candidate is not n:
                    return candidate
                if n.k=='dot' and _dotted(n) is not None:
                    # A maximal, unrewritten qualified path must not have a
                    # prefix independently renamed as if it were a free use.
                    more=self.visit(getattr(n,'targs',()),n) if hasattr(n,'targs') else None
                    return _changed(n,{'targs':more}) if more is not None else n
                if n.k=='dot' and role=='callee' and isinstance(n.name,str) and n.name in self.members:
                    self.refuse(n,'computed receiver requires compiler dispatch for '+n.name)
            if n.k=='str' and any(part[0]!='s' for part in n.parts):
                self.refuse(n,'implicit Show/string interpolation needs checked type identity')
            if n.k=='var' and path(n.name) in self.variants:
                self.refuse(n,'implicit variant owner requires compiler evidence: '+n.name)
            if n.k=='lit' and n.name is None:
                self.refuse(n,'implicit constructor type requires compiler evidence')
            updates={}
            match_owner=self.match_witness(n) if n.k=='match' else None
            if n.k=='pvar' and n.name:
                spelling=path('.'.join(n.name))
                span=bparse.fact_span(n)
                direct_dot=span is not None and self.record.source[span[0]:span[1]].lstrip().startswith(b'.')
                implicit=(len(n.name)==1 and (spelling in self.variants or
                           direct_dot and witness is not None and witness.owner in self.aliases))
                if implicit:
                    parts=self.shorthand(n,spelling,witness)
                    if parts is not None:
                        updates['name']=list(parts)
                chosen=None if implicit else self.choose(spelling,('variant','type'),n,role='pattern')
                if chosen is not None:
                    key,parts=chosen
                    a,b=bparse.fact_span(n)
                    if '<' in self.record.source[a:b].decode('utf-8').split('{',1)[0]:
                        self.refuse(n,'generic pattern owner needs checked lowering')
                    updates['name']=list(parts)
                    self.event(n,spelling,'.'.join(parts),key,'exact_lexical_pattern')
            for k,v in vars(n).items():
                if k in updates or k in ('start','end','fact_start','fact_end','line','t0','t1'):
                    continue
                if k in ('name','v','attrs','com','trail','tail','ns','gen') and not (
                        k=='name' and n.k=='lit' and isinstance(v,bparse.N) or k=='gen'):
                    continue
                subrole='callee' if n.k=='call' and k=='f' else 'literal' if n.k=='lit' and k=='name' else None
                # A match's explicit parameter owner applies only to outer
                # arm patterns and their alternatives. Never pass it to a
                # nested field pattern, guard, body or an inner match.
                next_witness=(match_owner if n.k=='match' and k=='arms' else
                              witness if n.k=='arm' and k=='pat' else
                              witness if n.k=='por' and k=='ps' else None)
                child=self.visit(v,n,subrole,next_witness)
                if child is not v:
                    updates[k]=child
            return _changed(n,updates)

        if isinstance(value,tuple):
            if len(value)==3 and value[0]=='path' and isinstance(value[1],str):
                spelling=path(value[1])
                chosen=self.choose(spelling,('type',),parent,role='type')
                args=self.visit(value[2],parent)
                if chosen is not None:
                    key,parts=chosen
                    if len(parts)!=1 or value[2]:
                        self.refuse(parent,'generic or member type substitution requires compiler evidence')
                    self.event(parent,spelling,parts[0],key,'exact_lexical_type',exact=False)
                    return ('path',parts[0],args)
                return value if args is value[2] else (value[0],value[1],args)
            result=tuple(self.visit(v,parent,witness=witness) for v in value)
            return value if all(x is y for x,y in zip(value,result)) else result
        if isinstance(value,list):
            result=[self.visit(v,parent,witness=witness) for v in value]
            return value if all(x is y for x,y in zip(value,result)) else result
        if isinstance(value,dict):
            result={k:self.visit(v,parent,witness=witness) for k,v in value.items()}
            return value if all(result[k] is v for k,v in value.items()) else result
        return value

    def lower(self):
        old=self.item
        if old.k not in _TOP:
            self.refuse(old,'unsupported declaration in namespace bridge: '+old.k)
        if getattr(old,'ext',False) or getattr(old,'link',None) is not None:
            self.refuse(old,'external/intrinsic link binding requires explicit name preservation')
        if getattr(old,'needs',()):
            self.refuse(old,'service dependency binding not lowered')
        node=self.visit(old)
        rename=self.target_parts(self.symbol.key) if self.symbol else None
        if rename is not None:
            if old.k not in ('struct','enum','fn','const'):
                self.refuse(old,'declaration cannot be renamed')
            show=old.k in ('struct','enum') and any(t in ('Show','std.Show') for t in _derive_traits(old))
            if show and '.' in self.symbol.declaration.written:
                self.refuse(old,'qualified reflected type label requires checked Show identity')
            label=self.symbol.declaration.written if show else None
            self.event(old,self.symbol.declaration.written,'.'.join(rename),self.symbol.key,
                       'exact_decl_anchor',show_label=label)
            node=_changed(node,{'name':'.'.join(rename)})
            if label is not None:
                node.required_show_label=label
        if node is not old:
            if getattr(old,'gen',()):
                self.refuse(old,'generic changed declaration requires checked lowering')
            # The generator can use the original canonical identity only via
            # explicit provenance, never by recomputing it from lowered names.
            node.original_full=self.caller
            node.original_name=getattr(old,'name','')
            node.original_file=self.record.file
            node.original_span=(old.start,old.end)
            node.original_source_sha256=self.plan.files[self.record.file]
            node.canonical_key=self.symbol.key if self.symbol else None
        return node


def lower_package(records,*,reserved=(),preserve_show_names=False):
    """Return renamed ASTs or raise before any incomplete result can be emitted.

    Input records are the full set selected for one legacy flattening universe.
    Original strict ASTs and source bytes must agree exactly. Unchanged nodes
    deliberately retain object identity (for checked-source snapshot users).
    The bridge does not apply compiler facts to changed/synthetic nodes itself.\n    preserve_show_names=True is an explicit emitter contract: each renamed\n    built-in Show type must render required_show_label, not its Rust alias.
    """
    records=tuple(records)
    reserved=tuple(reserved)
    if type(preserve_show_names) is not bool:
        raise LoweringError('preserve_show_names must be an explicit bool')
    try:
        # Verify even a no-collision pass-through; an already-mutated AST
        # must not erase a collision and masquerade as untouched source.
        for r in records:
            original,_=bparse.parse_src(r.source.decode('utf-8'),strict=True)
            if not _same(original,list(r.items)):
                raise LoweringError(f'{r.file}: AST no longer matches original strict source')
            del original
        units=[Unit.from_items(r.file,r.source,r.items,default_namespace=r.default_namespace) for r in records]
        p=NamespacePlan(units,reserved=reserved)
        aliases=_root_aliases(p,records,reserved)
        if not aliases:
            return Lowered(MappingProxyType({r.file:r.items for r in records}),MappingProxyType({}),(),p)
        # Check the whole subset up front; no caller may emit a partial rewrite.
        for r in records:
            for it in r.items:
                if it.k not in _TOP:
                    raise LoweringError(f'{r.file}:{it.start}: unsupported declaration {it.k}')
        variants={}
        for r in records:
            for it in r.items:
                if it.k!='enum':continue
                for variant in it.variants:
                    symbol=p.by_decl(r.file,variant.start,variant.end)
                    if symbol is None or symbol.key.space!='variant':
                        raise LoweringError('enum variant declaration missing from namespace plan')
                    variants[symbol.key]=VariantShape(variant.kind,tuple(path(name) if name else None for name,_ in variant.fields))
        lowered={};events=[]
        for r in sorted(records,key=lambda r:r.file):
            output=[]
            for it in r.items:
                lower=_LowerItem(p,aliases,r,it,variants,preserve_show_names)
                output.append(lower.lower())
                events.extend(lower.events)
            lowered[r.file]=r.items if all(n is old for n,old in zip(output,r.items)) else output
        return Lowered(MappingProxyType(lowered),MappingProxyType(aliases),tuple(events),p)
    except LoweringError:
        raise
    except (PlanError,bparse.SyntaxErr,UnicodeError,RecursionError) as exc:
        raise LoweringError(str(exc)) from exc
