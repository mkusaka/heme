"""Offline namespace-collision and reference inventory for selected Blood files.

This reports declaration names, exact source/anchor locations, lexical hints,
and unresolved receiver dispatch separately. It never invokes the compiler,
executes a deriver, guesses a target from a short name, or rewrites input.
"""
import argparse
from collections import Counter, defaultdict
from dataclasses import asdict
from fnmatch import fnmatchcase
from hashlib import sha256
import json
from pathlib import Path
import sys

import bparse
from namespace_plan import NamespacePlan, Unit, Context, PlanError, path


def selected_files(root,patterns,exclude):
    root=root.resolve(strict=True)
    selected=set()
    for pattern in patterns:
        p=Path(pattern)
        if p.is_absolute() or '..' in p.parts:
            raise PlanError('patterns must be relative to source root')
        paths=list(root.glob(pattern))
        if not paths:
            raise PlanError(f'no source for {pattern!r}')
        for file in paths:
            rel=file.relative_to(root).as_posix()
            if file.suffix!='.blood' or file.name in ('package.blood','workspace.blood'):
                continue
            if any(fnmatchcase(rel,x) for x in exclude):
                continue
            parent=root
            for segment in Path(rel).parts:
                parent=parent/segment
                if parent.is_symlink():
                    raise PlanError(f'symlink in source {rel}')
            if not file.is_file() or not file.resolve(strict=True).is_relative_to(root):
                raise PlanError(f'not a regular source path: {rel}')
            selected.add(rel)
    if not selected:
        raise PlanError('empty selected source set')
    return sorted(selected)


def walk(value):
    if isinstance(value,bparse.N):
        yield value
        for v in vars(value).values():yield from walk(v)
    elif isinstance(value,bparse.Attr):
        yield from walk(value.args)
    elif isinstance(value,(tuple,list,dict)):
        for v in (value.values() if isinstance(value,dict) else value):
            yield from walk(v)


def binders(item):
    """Conservative all-inner-scope union, not a dataflow/lifetime analysis."""
    terms,types=set(),set()
    for n in walk(item):
        if n.k=='param':
            terms.add(n.name)
        if n.k=='pbind':
            terms.add(n.name)
        for entry in getattr(n,'gen',()) or ():
            if isinstance(entry,tuple) and len(entry)==2 and isinstance(entry[0],str):
                types.add(entry[0])
        # for-loop and closure parameters may be represented either as
        # pattern nodes or plain names depending on the syntactic form.
        if n.k in ('for','forc','fori'):
            for key in ('name','var','names','vs','pat'):
                a=getattr(n,key,None)
                if isinstance(a,str):terms.add(a)
                elif isinstance(a,list):terms.update(x for x in a if isinstance(x,str))
    norm=lambda values:{path(v) for v in values if isinstance(v,str) and v}
    return norm(terms),norm(types)


def dotted(n):
    if not isinstance(n,bparse.N):return None
    names=[]
    while n.k=='dot':
        if not isinstance(n.name,str) or not isinstance(n.e,bparse.N):return None
        names.append(n.name);n=n.e
    if n.k=='name' and isinstance(n.v,str):
        try:return path('.'.join([n.v]+list(reversed(names))))
        except PlanError:return None
    return None


class References:
    def __init__(self,plan):
        self.plan=plan
        self.watch={}
        self.owner_groups=defaultdict(set)
        self.leaves=defaultdict(set)
        self.possible_method_tails=defaultdict(set)
        for c in plan.collisions:
            if c.owner is not None:
                continue
            self.watch[c.preferred]=c
            for k in c.keys:
                s=plan.symbols[k]
                self.leaves[s.short].add(c.preferred)
                if k.space in ('type','trait','service'):
                    self.owner_groups[k].add(c.preferred)
        for s in plan.symbols.values():
            if s.owner in self.owner_groups and s.key.space=='method':
                self.possible_method_tails[s.short].update(self.owner_groups[s.owner])
        self.counts=Counter()
        self.methods=Counter()
        self.potential_points=set()
        self.targets=Counter()
        self.examples=defaultdict(list)

    def note(self,kind,spelling,ctx,point,bind_names,*,exact_span):
        parts=spelling.split('.')
        groups=set(self.leaves.get(parts[-1],()))
        if len(parts)>1:
            # A static qualifier mentioning an affected nominal owner. The
            # segment alone is not an ownership proof; resolution below must
            # distinguish actual owner bindings from unrelated members.
            groups.update(self.leaves.get(parts[-2],()))
        possible_receiver=kind=='call' and len(parts)>1 and parts[-1] in self.possible_method_tails
        if not groups and not possible_receiver:return
        spaces=('type','trait','service','variant') if kind=='type' else (
            ('value','method','type','trait','service','variant') if kind=='call' else
            ('value','method','type','trait','service','variant'))
        resolved,blocked,alternatives=[],[],set()
        for space in spaces:
            here=self.plan.lookup(space,spelling,ctx,bound_names=bind_names)
            alternatives.update(here.candidates)
            if here.resolved:
                resolved.append(here.symbol)
            else:
                blocked.append(here.status)
        if not groups and possible_receiver and not resolved:
            # A short method spelling (e.g. new) occurs on many unrelated
            # receivers. Count only as potential work, not a confirmed use.
            self.potential_points.add((ctx.file,point,spelling))
            for g in self.possible_method_tails[parts[-1]]:
                self.methods[(g,parts[-1])]+=1
            return
        if not groups:return
        if len(resolved)==1:
            chosen=resolved[0]
            chosen_groups={g for g,c in self.watch.items() if chosen.key in c.keys}
            if chosen.owner is not None:chosen_groups.update(self.owner_groups.get(chosen.owner,()))
            if not chosen_groups & groups:
                status='other_exact_lexical_hint'
            else:
                status='exact_lexical_hint'
        elif len(resolved)>1:
            chosen=None;status='multiple_spaces'
        else:
            chosen=None
            status='local_or_generic_shadow_possible' if 'local_binding' in blocked else 'compiler_required'
        for group in sorted(groups):
            self.counts[group,kind,status]+=1
            if chosen is not None:self.targets[group,kind,chosen.key]+=1
            bucket=self.examples[group,kind,status]
            if len(bucket)<12:
                bucket.append(dict(file=ctx.file,lexical=ctx.lexical,
                    declaration=self.plan.symbols[ctx.declaration].key.full if ctx.declaration else None,
                    written=spelling,start=point[0],end=point[1],exact_span=exact_span,
                    hint=asdict(chosen.key) if chosen else None,
                    candidate_keys=[asdict(k) for k in sorted(alternatives)[:10]],
                    # AST types are tuple data without independent source
                    # ranges; never compare their enclosing anchor as a fact.
                    requires_compiler=True))

    def item(self,n,file,lexical,outer=None,terms=None,types=None):
        sym=self.plan.by_decl(file,n.start,n.end)
        ctx=self.plan.context(sym.key) if sym is not None else outer or Context(file,lexical)
        ts,gs=binders(n)
        terms=(terms or set())|ts
        types=(types or set())|gs

        def visit(value,anchor=None,slot=None,suppress_path=False):
            if isinstance(value,bparse.N):
                if value is not n and value.k=='fn':
                    # Treat service/trait method declarations as independent
                    # caller contexts, without duplicating their bodies.
                    self.item(value,file,lexical,ctx,terms,types)
                    return
                point=bparse.fact_span(value) or anchor
                if value.k=='call':
                    name=dotted(value.f)
                    if name:
                        self.note('call',name,ctx,point,terms,exact_span=True)
                        for k,v in vars(value).items():
                            if k!='f':visit(v,point,k)
                        return
                if value.k in ('dot','name') and not suppress_path:
                    name=dotted(value)
                    if name:
                        self.note('path',name,ctx,point,terms,exact_span=True)
                        # Do not count every prefix of the same dotted path.
                        return
                if value.k=='pvar' and isinstance(value.name,list) and value.name:
                    self.note('path',path('.'.join(value.name)),ctx,point,terms,exact_span=True)
                for k,v in vars(value).items():
                    if value.k=='trait' and k=='tr':continue
                    visit(v,point,k)
            elif isinstance(value,bparse.Attr):
                visit(value.args,anchor,slot)
            elif isinstance(value,tuple):
                if len(value)==3 and value[0]=='path' and isinstance(value[1],str):
                    if anchor is not None:
                        self.note('type',path(value[1]),ctx,anchor,types,exact_span=False)
                    visit(value[2],anchor,slot)
                else:
                    for v in value:visit(v,anchor,slot)
            elif isinstance(value,(list,dict)):
                for v in (value.values() if isinstance(value,dict) else value):visit(v,anchor,slot)
        visit(n)

    def result(self):
        return dict(counts=[dict(collision=g,kind=k,status=v,occurrences=n,
                                  sample=self.examples[g,k,v])
                            for (g,k,v),n in sorted(self.counts.items())],
                    lexical_target_hints=[dict(collision=g,kind=kind,key=asdict(k),occurrences=n)
                        for (g,kind,k),n in sorted(self.targets.items())],
                    potential_receiver_occurrences=len(self.potential_points),
                    potential_receiver_tails=[dict(collision=g,method=m,occurrences=n)
                        for (g,m),n in sorted(self.methods.items())],
                    note='All hints are source-only; actual binding/receiver, generic specialization, '
                         'type inference, lexical shadowing and ABI require verified compiler evidence. '
                         'Tuple type anchors are enclosing AST positions, not exact occurrences.')


def inventory(root,patterns,exclude,*,references=True,default_namespace='',reserved=()):
    root=root.resolve(strict=True)
    default_namespace=path(default_namespace) if default_namespace else ''
    names=selected_files(root,patterns,exclude)
    def units():
        for name in names:
            yield Unit.parse(name,(root/name).read_bytes(),default_namespace=default_namespace)
    plan=NamespacePlan(units(),reserved=reserved)
    h=sha256()
    for name,digest in plan.files.items():
        h.update(name.encode()+b'\0'+digest.encode()+b'\n')
    result=dict(files=len(names),manifest_sha256=h.hexdigest(),
        file_digests=dict(plan.files),symbols=len(plan.symbols),tests=plan.tests,
        impls=len(plan.impl_requests),layer_members_unallocated=len(plan.layer_members),
        categories=dict(Counter(k.space for k in plan.symbols)),
        associated=sum(s.owner is not None for s in plan.symbols.values()),
        allocated_names=sum(len(s.emitted_names) for s in plan.symbols.values()),
        collisions=[dict(preferred=c.preferred,owner=asdict(c.owner) if c.owner else None,
            reserved=c.reserved,roles=[dict(key=asdict(k),role=role,
                anchor=asdict(plan.symbols[k].declaration.anchor),
                rust_ident=plan.symbols[k].ident_for(role),
                rust_path=plan.symbols[k].rust_path)
                for k,role in c.roles]) for c in plan.collisions],
        allocations=[dict(key=asdict(k),anchor=asdict(s.declaration.anchor),
            owner=asdict(s.owner) if s.owner else None, rust_path=s.rust_path,
            emitted_names=dict(s.emitted_names)) for k,s in plan.symbols.items()],
        impl_requests=[dict(anchor=asdict(i.anchor),lexical=i.lexical,
            trait=i.trait,target=i.target,caller=i.compiler_caller,
            members=[dict(spelling=m.written,anchor=asdict(m.anchor)) for m in i.members],
            status='compiler_trait_slot_required') for i in plan.impl_requests],
        layer_slots=[dict(layer=asdict(k),name=m.written,anchor=asdict(m.anchor),
            status='compiler_service_slot_required') for k,m in plan.layer_members])
    if references:
        ref=References(plan)
        for name in names:
            data=(root/name).read_bytes()
            if sha256(data).hexdigest()!=plan.files[name]:
                raise PlanError(f'changed source during replay {name}')
            items,_=bparse.parse_src(data.decode('utf-8'),strict=True)
            for n in items:
                ref.item(n,name,path(n.ns) if n.ns else default_namespace)
            del items
        result['reference_audit']=ref.result()
    return result


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--root',required=True,type=Path)
    p.add_argument('--exclude',action='append',default=[])
    p.add_argument('--default-namespace',default='')
    p.add_argument('--reserved',action='append',default=[])
    p.add_argument('--no-references',action='store_true')
    p.add_argument('patterns',nargs='+',help='quoted root-relative globs selecting exact manifest batch')
    a=p.parse_args()
    try:
        report=inventory(a.root,a.patterns,a.exclude,references=not a.no_references,
                         default_namespace=a.default_namespace,reserved=a.reserved)
    except (PlanError,OSError,UnicodeError,bparse.SyntaxErr) as e:
        p.error(str(e))
    print(json.dumps(report,sort_keys=True,indent=2,ensure_ascii=False))


if __name__=='__main__':
    main()
