"""Conservative canonical Blood namespace index and flat Rust name allocation.

Never rewrite the parsed AST (or use an unqualified last-segment fallback).
This is a declaration/identifier plan, not a replacement for the Blood checker.
Source-based lookup is a deliberately bounded subset of the pinned resolver.
The caller must supply an exact lexical scope for using it in code generation;
complex bindings and receiver dispatch require checked compiler evidence.
"""
from collections import Counter, defaultdict
from dataclasses import dataclass, replace
from hashlib import sha256
from pathlib import PurePosixPath
from types import MappingProxyType
import re

import bparse

PIN = 'c3b7430d145ebedb7248e0b92a86780d14c8c211'
SPACES = frozenset({'type', 'trait', 'service', 'value', 'method', 'layer', 'variant'})
KINDS = {'struct': 'type', 'enum': 'type', 'alias': 'type', 'trait': 'trait',
         'service': 'service', 'fn': 'value', 'const': 'value',
         'layer': 'layer', 'bundle': 'layer'}
# Include reserved words and weak/contextual Rust identifiers. A suffix is
# preferred over raw Rust identifiers, whose legality depends on the word.
RUST_WORDS = frozenset('''as break const continue crate else enum extern false fn
for if impl in let loop match mod move mut pub ref return self Self static
struct super trait true type unsafe use where while async await dyn abstract
become box do final gen macro override priv try typeof unsized virtual yield
union raw safe macro_rules auto default yeet _'''.split())


class PlanError(ValueError):
    pass


def path(value):
    """Blood escaped identifiers and their unescaped spelling denote one name."""
    if not isinstance(value, str) or not value:
        raise PlanError('empty declaration/path')
    segs = [s.removeprefix('r#') for s in value.split('.')]
    if any(not s or not s.isidentifier() for s in segs):
        raise PlanError(f'unsupported Blood name {value!r}')
    return '.'.join(segs)


def join(ns, label):
    return ns + '.' + label if ns else label


def file_name(value):
    if (not isinstance(value, str) or not value or '\\' in value or '\0' in value or
            PurePosixPath(value).is_absolute() or '..' in PurePosixPath(value).parts or
            PurePosixPath(value).as_posix() != value or not value.endswith('.blood')):
        raise PlanError('expected canonical root-relative .blood file')
    return value


def rust_ident(value):
    """ASCII Rust identifier; normalization collisions are checked when allocating.

    Distinct Blood identifiers are never merged based on Unicode normalization
    or sanitization. ASCII output avoids depending on Rust's Unicode version.
    """
    result = ''.join(c if c.isascii() and (c.isalnum() or c == '_')
                     else f'_u{ord(c):x}_' for c in value)
    if not result or result[0].isdigit():
        result = '_' + result
    return result + '_' if result in RUST_WORDS else result


def is_rust_ident(value):
    return bool(re.fullmatch(r'[A-Za-z_][A-Za-z0-9_]*', value)) and value not in RUST_WORDS


@dataclass(frozen=True, order=True)
class Anchor:
    file: str
    start: int
    end: int
    source_sha256: str
    line: int

    @property
    def location(self):
        return self.file, self.start, self.end


@dataclass(frozen=True)
class Decl:
    anchor: Anchor
    lexical: str
    written: str
    kind: str
    private: bool = False
    nominal: bool = False
    members: tuple = ()
    external: bool = False


@dataclass(frozen=True)
class ImplRequest:
    """Impl declarations are not free functions, and do not invent trait slots."""
    anchor: Anchor
    lexical: str
    trait: str | None
    target: str | None
    compiler_caller: str | None
    members: tuple


@dataclass(frozen=True)
class Unit:
    file: str
    source_sha256: str
    decls: tuple
    impls: tuple
    tests: int = 0
    namespaces: tuple[str, ...] = ()

    @classmethod
    def from_items(cls, file, source, items, *, default_namespace=''):
        """Extract immutable anchors from original strict ASTs, not rewritten nodes.

        source is exact UTF-8 bytes. items must have been parsed with strict=True.
        This extracts declarations; the parser and compiler evidence remain separate.
        """
        file_name(file)
        if not isinstance(source, bytes):
            raise PlanError('source must be bytes, not newline-normalized text')
        source.decode('utf-8')
        digest = sha256(source).hexdigest()
        if default_namespace:
            default_namespace = path(default_namespace)

        def anchor(n):
            a, b = getattr(n, 'start', None), getattr(n, 'end', None)
            if (type(a) is not int or type(b) is not int or not 0 <= a < b <= len(source) or
                    any(x != len(source) and source[x] & 0xc0 == 0x80 for x in (a,b))):
                raise PlanError(f'{file}: declaration without original UTF-8 bounds')
            return Anchor(file, a, b, digest, source[:a].count(b'\n')+1)

        def visibility(n, own):
            # bparse preserves top-level visibility but not always a trait /
            # service member's marker. Recover only that lexical prefix from
            # its original bytes. No body or original AST is modified.
            if hasattr(n,'vis'):
                return n.vis
            lo=own.start
            for attr in getattr(n,'attrs',()):
                hi=getattr(attr,'end',None)
                if type(hi) is not int or not lo < hi <= own.end:
                    raise PlanError('member attribute without original span')
                lo=hi
            tokens=bparse.lex(source[lo:own.end].decode('utf-8'))
            first=tokens[0].v
            if first in ('pub','priv') and tokens[1].v=='fn':
                return first
            if first=='fn':
                return ''
            raise PlanError('unsupported member visibility prefix')

        def named(n, ns, parent=None):
            k = n.k
            if k not in KINDS:
                raise PlanError(f'{file}: unsupported top-level declaration {k!r}')
            if k == 'trait':
                if n.tr[0] != 'path':
                    raise PlanError('trait does not have a path name')
                written = path(n.tr[1])
            else:
                written = path(n.name)
            own = anchor(n)
            if parent and not (parent.start <= own.start < own.end <= parent.end):
                raise PlanError('member outside declaration span')
            members = []
            if k=='enum':
                for vn in n.variants:
                    va=anchor(vn)
                    if not own.start <= va.start < va.end <= own.end:
                        raise PlanError('variant outside enum span')
                    lo=va.start
                    for attr in vn.attrs:
                        hi=getattr(attr,'end',None)
                        if type(hi) is not int or not lo < hi <= va.end:
                            raise PlanError('variant attribute without source span')
                        lo=hi
                    first=bparse.lex(source[lo:va.end].decode('utf-8'))[0].v
                    members.append(Decl(va,ns,path(vn.name),'variant',first=='priv'))
            for fn in getattr(n,'fns',()):
                if fn.k != 'fn' or '.' in fn.name:
                    raise PlanError('unsupported associated declaration')
                members.append(named(fn, ns, own))
            return Decl(own, ns, written, k, visibility(n,own)=='priv',
                        k in ('struct','enum','trait','service') or
                        k == 'alias' and getattr(n,'where',None) is not None,
                        tuple(members),bool(getattr(n,'ext',False)))

        decls, impls, tests, namespaces = [], [], 0, set()
        for n in items:
            ns = path(n.ns) if n.ns else default_namespace
            namespaces.add(ns)
            if n.k == 'test':
                tests += 1
            elif n.k == 'impl':
                own = anchor(n)
                impls.append(ImplRequest(own, ns,
                    path(n.tr[1]) if n.tr and n.tr[0]=='path' else None,
                    path(n.forty[1]) if n.forty and n.forty[0]=='path' else None,
                    bparse.impl_caller(n), tuple(named(f,ns,own) for f in n.fns)))
            else:
                decls.append(named(n,ns))
        return cls(file, digest, tuple(decls), tuple(impls), tests, tuple(sorted(namespaces)))

    @classmethod
    def parse(cls, file, source, *, default_namespace=''):
        items,_ = bparse.parse_src(source.decode('utf-8'), strict=True)
        return cls.from_items(file, source, items, default_namespace=default_namespace)


@dataclass(frozen=True, order=True)
class Key:
    space: str
    full: str
    private_file: str = ''

    def __post_init__(self):
        if self.space not in SPACES or path(self.full) != self.full:
            raise PlanError('noncanonical binding key')
        if self.private_file:
            file_name(self.private_file)


@dataclass(frozen=True)
class Symbol:
    key: Key
    declaration: Decl
    owner: Key | None = None
    rust_ident: str = ''
    rust_path: str = ''
    emitted_names: tuple[tuple[str,str], ...] = ()

    def ident_for(self, role):
        return dict(self.emitted_names).get(role)

    @property
    def short(self):
        return self.key.full.rsplit('.',1)[-1]

    @property
    def bind_ns(self):
        return self.key.full.rpartition('.')[0]


@dataclass(frozen=True)
class Context:
    file: str
    lexical: str
    declaration: Key | None = None


@dataclass(frozen=True)
class CheckedBinding:
    """Only construct using a verified compiler fact, never a guessed spelling.

    'full' is the compiler-reported DEFINITION name, not the source callee text.
    'declaration' is optional target source evidence when the producer supplies
    exact coordinates/digest. A private target always needs file identity (from
    checked private-key metadata or an exact declaration anchor).
    """
    space: str
    full: str
    declaration: Anchor | None = None
    private_file: str | None = None


@dataclass(frozen=True)
class Resolution:
    status: str
    symbol: Symbol | None = None
    candidates: tuple[Key, ...] = ()

    @property
    def resolved(self):
        return self.symbol is not None


@dataclass(frozen=True)
class Collision:
    owner: Key | None
    preferred: str
    keys: tuple[Key, ...]
    reserved: bool = False
    roles: tuple[tuple[Key,str], ...] = ()


def _upper_head(name):
    return bool(name) and 'A' <= name[0] <= 'Z'


def _bindings(unit):
    """Pinned syntax/surface.blood declared_binding, bounded owner fixed point.

    Lowercase dotted declarations can be local when their qualified owner type
    binds in the same file. Resolve monotonic definite owners first. If an
    owner may be minted by another pending decision, do not treat it as absent.
    Cyclic/undecidable owner relationships need native binding evidence.
    """
    choices = {}
    known = set()
    pending = []

    def add(d, full):
        choices[d.anchor] = full
        if d.nominal:
            known.add(full)

    for d in unit.decls:
        if '.' not in d.written or not d.lexical:
            add(d, join(d.lexical,d.written))
        elif _upper_head(d.written):
            add(d,join(d.lexical,d.written))
        elif d.nominal:
            pending.append(d)

    while pending:
        possible = {candidate for d in pending for candidate in
                    (d.written,join(d.lexical,d.written))}
        progressed, waiting = False, []
        for d in pending:
            owner = join(d.lexical,d.written.rpartition('.')[0])
            if owner in known:
                add(d,join(d.lexical,d.written)); progressed=True
            elif owner not in possible:
                add(d,d.written); progressed=True
            else:
                waiting.append(d)
        pending=waiting
        if not progressed:
            raise PlanError(f'{unit.file}: cyclic or unresolved lowercase companion owner: '
                + ', '.join(d.written for d in pending))

    for d in unit.decls:
        if d.anchor not in choices:
            owner=join(d.lexical,d.written.rpartition('.')[0])
            add(d,join(d.lexical,d.written) if owner in known else d.written)
    return choices


def _candidates(keys):
    return tuple(sorted(set(keys)))


def _result(status, keys=(), symbol=None):
    return Resolution(status,symbol,_candidates(keys))


@dataclass(frozen=True, order=True)
class NameRequest:
    key: Key
    role: str
    preferred: str
    owner: Key | None = None

    @property
    def id(self):
        return self.key,self.role


def _root_requests(symbol):
    k=symbol.key
    if symbol.owner:
        yield NameRequest(k,'member',rust_ident(symbol.short),symbol.owner)
        return
    if k.space=='service':
        snake=re.sub(r'(?<=[a-z0-9])(?=[A-Z])','_',symbol.short)
        yield NameRequest(k,'module',rust_ident(snake.lower()))
        if not symbol.declaration.external:
            yield NameRequest(k,'trait',rust_ident(symbol.short))
            yield NameRequest(k,'handle',rust_ident(snake.upper()))
        return
    if k.space=='layer':
        # Emit.lay concatenates dotted written layer names.
        yield NameRequest(k,'item',rust_ident(symbol.declaration.written.replace('.','')))
        return
    yield NameRequest(k,'item',rust_ident(symbol.short))


def _scope_allocate(requests,reserved):
    buckets=defaultdict(list)
    for request in requests:
        buckets[request.preferred].append(request)
    chosen, collisions = {}, []
    occupied=set(reserved)|set(buckets)
    for name,group in sorted(buckets.items()):
        if len(group)==1 and name not in reserved:
            chosen[group[0].id]=name
        else:
            collisions.append(Collision(group[0].owner,name,
                _candidates(r.key for r in group),name in reserved,
                tuple(sorted(r.id for r in group))))
    for group in sorted((g for n,g in buckets.items() if len(g)>1 or n in reserved),
                        key=lambda g:g[0].preferred):
        multiplicity=Counter(r.key.full for r in group)
        for s in sorted(group,key=lambda x:x.id):
            parts=s.key.full.split('.')
            if s.role in ('handle','module'):
                parts[-1]=s.preferred
            stem='__'.join(rust_ident(seg) for seg in parts)
            if multiplicity[s.key.full]>1:
                # Two file-local bindings or multiple emission roles can have
                # the same canonical name. Do not choose one as the default.
                label=s.key.private_file + '\0' + s.key.space + '\0' + s.key.full
                stem+='__'+s.role+'_'+sha256(label.encode()).hexdigest()[:12]
            if stem in occupied:
                salt=sha256((s.key.space+'\0'+s.key.full+'\0'+s.key.private_file+'\0'+s.role).encode()).hexdigest()[:12]
                stem+='__'+salt
            candidate=stem
            i=0
            while candidate in occupied:
                i+=1
                candidate=f'{stem}_{i}'
            occupied.add(candidate);chosen[s.id]=candidate
    assert len(set(chosen.values()))==len(chosen)
    assert all(is_rust_ident(s) for s in chosen.values())
    return chosen,collisions


class NamespacePlan:
    """One complete project-selected package universe, flattened into Rust names.

    The package graph must supply the intended source inventory. Missing package
    dependencies/prelude/imports are not synthesized. Root identifiers are unique
    across all flattened declaration categories (conservative versus Rust's
    separate type/value namespaces); associated names are unique within the
    exact owner. Blood namespaces remain distinct in keys and lookup.
    """
    def __init__(self,units,*,reserved=()):
        raw, files, file_ns, impls, tests = [], {}, {}, [], 0
        for unit in units:
            if unit.file in files:
                raise PlanError(f'duplicate source unit: {unit.file}')
            files[unit.file]=unit.source_sha256
            file_ns[unit.file]=unit.namespaces
            impls.extend(unit.impls)
            tests+=unit.tests
            identities=_bindings(unit)
            for d in unit.decls:
                full=identities[d.anchor]
                raw.append(Symbol(Key(KINDS[d.kind],full,unit.file if d.private else ''),d))

        index=defaultdict(list)
        for s in raw:
            if s.declaration.nominal:
                index[s.key.full].append(s)

        def own_symbol(s):
            ns=s.bind_ns
            if '.' not in s.declaration.written or not ns or s.declaration.kind not in ('fn','const'):
                return s
            matching=[x for x in index.get(ns,()) if x.key.private_file in ('',s.declaration.anchor.file)]
            local=[x for x in matching if x.key.private_file]
            matching=local or matching
            if len(matching)>1:
                raise PlanError(f'ambiguous companion owner {ns}')
            if not matching:
                # A namespace-qualified free item is still a free item. Only a
                # proven nominal declaration creates an associated Rust path.
                return s
            owner=matching[0].key
            if owner.private_file and not s.declaration.private:
                raise PlanError(f'public companion of private owner {s.key.full}')
            key=replace(s.key,space='method') if s.declaration.kind=='fn' else s.key
            return replace(s,owner=owner,key=key)

        all_symbols=[own_symbol(s) for s in raw]
        layer_members=[]
        for s in raw:
            if s.key.space=='layer':
                # These functions implement selected service operations. They
                # are not inherent methods; reuse service slot names only after
                # compiler evidence connects the layer to the service.
                layer_members.extend((s.key,m) for m in s.declaration.members)
                continue
            if s.declaration.kind not in ('trait','service','enum'):
                continue
            for m in s.declaration.members:
                key=Key('variant' if m.kind=='variant' else 'method',join(s.key.full,m.written),
                        s.key.private_file or (m.anchor.file if m.private else ''))
                all_symbols.append(Symbol(key,m,s.key))

        by_key, by_anchor, groups = {}, {}, defaultdict(list)
        for s in all_symbols:
            if s.key in by_key:
                raise PlanError(f'duplicate Blood binding {s.key!r} at '
                                f'{by_key[s.key].declaration.anchor.location} and {s.declaration.anchor.location}')
            if s.declaration.anchor.location in by_anchor:
                raise PlanError(f'duplicate declaration anchor {s.declaration.anchor.location}')
            by_key[s.key] = s
            by_anchor[s.declaration.anchor.location] = s.key
            groups[s.owner].extend(_root_requests(s))

        reserved=set(reserved)
        if any(not is_rust_ident(n) for n in reserved):
            raise PlanError('invalid reserved Rust identifier')
        names, collisions = {}, []
        for owner in sorted(groups,key=lambda k:('',) if k is None else (k.space,k.full,k.private_file)):
            chosen, clashes = _scope_allocate(groups[owner],reserved if owner is None else set())
            names.update(chosen); collisions.extend(clashes)

        final={}
        emission=defaultdict(dict)
        for (key,role),name in names.items():
            emission[key][role]=name
        for k,s in by_key.items():
            own=emission[k]
            preferred=('member' if s.owner else
                       'module' if k.space=='service' and s.declaration.external else
                       'trait' if k.space=='service' else 'item')
            rust=own[preferred]
            if s.owner:
                if s.owner not in by_key or by_key[s.owner].owner is not None:
                    raise PlanError('nested/non-allocated Rust owner')
                root=emission[s.owner]
                container=root['module'] if s.owner.space=='service' else next(iter(root.values()))
                rust=container+'::'+rust
            final[k]=replace(s,rust_ident=own[preferred],rust_path=rust,
                             emitted_names=tuple(sorted(own.items())))
        by_name, by_short, by_method = defaultdict(list),defaultdict(list),defaultdict(list)
        for k,s in final.items():
            by_name[k.full].append(k)
            by_short[k.full.rsplit('.',1)[-1]].append(k)
            if s.owner is not None and k.space=='method':
                by_method[(s.owner,s.short)].append(k)
        self.symbols=MappingProxyType(dict(sorted(final.items())))
        self.files=MappingProxyType(dict(sorted(files.items())))
        self.file_namespaces=MappingProxyType(dict(sorted(file_ns.items())))
        self.anchors=MappingProxyType(by_anchor)
        self.collisions=tuple(collisions)
        self.impl_requests=tuple(sorted(impls,key=lambda i:i.anchor))
        self.layer_members=tuple(sorted(layer_members,key=lambda x:(x[0],x[1].anchor)))
        self.tests=tests
        self._by_name={n:_candidates(ks) for n,ks in by_name.items()}
        self._by_short={n:_candidates(ks) for n,ks in by_short.items()}
        self._by_method={n:_candidates(ks) for n,ks in by_method.items()}

    def by_decl(self,file,start,end):
        """Original declaration anchor only; expressions are not declarations."""
        k=self.anchors.get((file,start,end))
        return self.symbols.get(k)

    def context(self,key):
        s=self.symbols[key]
        return Context(s.declaration.anchor.file,s.declaration.lexical,key)

    def _context_valid(self, caller):
        if (not isinstance(caller,Context) or caller.file not in self.files or
            caller.lexical not in self.file_namespaces[caller.file]):
            raise PlanError('unknown caller context')
        if caller.declaration is not None and self.context(caller.declaration)!=caller:
            raise PlanError('caller declaration context mismatch')

    def _visible(self, keys, caller):
        keys=tuple(k for k in keys if not k.private_file or k.private_file==caller.file)
        local=tuple(k for k in keys if k.private_file)
        return local or keys

    def _select(self,space,keys,caller):
        visible=self._visible(keys,caller)
        allowed=[k for k in visible if k.space==space]
        if not allowed and visible:
            return _result('wrong_space',visible)
        if len(allowed)>1:
            return _result('ambiguous',allowed)
        if allowed:
            return _result('resolved',allowed,self.symbols[allowed[0]])
        return None

    def lookup(self,space,written,caller,*,bound_names=None):
        """Resolve a declared path, not a receiver field or method tail.

        The consumer must pass the complete in-scope local/type binders when
        looking up a source expression/type. None refuses to select any global.
        Explicit std.* paths are absolute after local-shadow handling. The
        compiler's prelude, generic specialization, member and SelfRef rules
        not implemented here must be supplied using checked().
        """
        if space not in SPACES:
            raise PlanError('unknown lookup space')
        self._context_valid(caller)
        spelling=path(written)
        head=spelling.split('.')[0]
        if bound_names is None:
            return _result('scope_required',self._by_short.get(spelling.rsplit('.',1)[-1],()))
        if head in {path(n) for n in bound_names}:
            return _result('local_binding')
        # A lexical path, a declaration's binding namespace, then the path
        # as written; never climb arbitrary parents/short-name inventories.
        prefixes=[]
        absolute_std=spelling.startswith('std.')
        if not absolute_std:
            prefixes.append(caller.lexical)
            if caller.declaration is not None and not caller.declaration.private_file:
                bind=self.symbols[caller.declaration].bind_ns
                if bind and bind not in prefixes:prefixes.append(bind)
        if '' not in prefixes:prefixes.append('')
        for ns in prefixes:
            full=join(ns,spelling)
            result=self._select(space,self._by_name.get(full,()),caller)
            if result is not None:return result
        return _result('compiler_required',self._by_short.get(spelling.rsplit('.',1)[-1],()))

    def method(self,owner,name,caller,*,evidence=None):
        """Receiver/associated owner must already be proved, not inferred by leaf.

        For trait implementation dispatch supply the trait's exact Key, after
        the compiler selects the trait slot. evidence must be the verified binding.
        Bare type/trait owner alone is not proof of dynamic method resolution.
        """
        self._context_valid(caller)
        name=path(name)
        if '.' in name or owner not in self.symbols:
            raise PlanError('method requires exact owner and a single member')
        keys=self._by_method.get((owner,name),())
        if evidence is None:
            return _result('compiler_required',keys)
        if not isinstance(evidence,CheckedBinding) or evidence.space!='method' or evidence.full!=join(owner.full,name):
            return _result('checked_owner_mismatch',keys)
        answer=self.checked(evidence,caller)
        if answer.resolved and answer.symbol.owner!=owner:
            return _result('checked_owner_mismatch',keys)
        return answer

    def checked(self,evidence,caller):
        """Exact compiler binding; verify package/source anchor, no suffix retry."""
        self._context_valid(caller)
        if not isinstance(evidence,CheckedBinding) or evidence.space not in SPACES:
            raise PlanError('checked target required')
        if path(evidence.full)!=evidence.full:
            raise PlanError('compiler target is not canonical')
        keys=[k for k in self._by_name.get(evidence.full,()) if k.space==evidence.space]
        if evidence.private_file is not None:
            if evidence.private_file:file_name(evidence.private_file)
            keys=[k for k in keys if k.private_file==evidence.private_file]
        if evidence.declaration is not None:
            keys=[k for k in keys if (a:=self.symbols[k].declaration.anchor).location==evidence.declaration.location
                  and a.source_sha256==evidence.declaration.source_sha256]
        if len(keys)>1:
            return _result('ambiguous_checked_target',keys)
        if not keys:
            return _result('checked_target_missing')
        k=keys[0]
        if k.private_file and (k.private_file!=caller.file or
            evidence.private_file is None and evidence.declaration is None):
            return _result('private_identity_required',keys)
        return _result('checked',keys,self.symbols[k])
