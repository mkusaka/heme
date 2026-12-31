"""Independent verification of native Surface @budget argument projection.

Never invent budget_args from source offsets, never edit native JSON, and
never execute source, a parser executable, or generated code. The pinned
compiler's actual SurfaceAttrArg key/value ID is the authority; bparse's
strict original AST provides an independent source-range/spelling witness.
"""
from collections import Counter, defaultdict
from hashlib import sha256
import argparse
import json
import os
from pathlib import Path
import re
import sys

import bparse
from namespace_plan import file_name


class ProjectionError(ValueError):
    pass


def digest(data):
    return sha256(data).hexdigest()


def file_digest(file):
    h = sha256()
    with Path(file).open('rb') as f:
        while chunk := f.read(1024*1024):
            h.update(chunk)
    return h.hexdigest()


def read_pinned_json(p, expected):
    raw = Path(p).read_bytes()
    if digest(raw) != expected:
        raise ProjectionError('report/manifest digest mismatch')
    def unique(pairs):
        obj = {}
        for k, v in pairs:
            if k in obj:
                raise ProjectionError('duplicate JSON member')
            obj[k] = v
        return obj
    def nonfinite(_):
        raise ProjectionError('nonfinite JSON')
    try:
        obj = json.loads(raw,object_pairs_hook=unique,parse_constant=nonfinite)
    except (UnicodeError,ValueError) as exc:
        raise ProjectionError('invalid report JSON') from exc
    if type(obj) is not dict:
        raise ProjectionError('expected report object')
    return obj


def source_file(root, name):
    file_name(name)
    root = Path(root).resolve(strict=True)
    p = root
    for component in Path(name).parts:
        if component in ('.git','.blood','__pycache__'):
            raise ProjectionError('source outside staged inventory')
        p = p/component
        if p.is_symlink():
            raise ProjectionError('symlink in source path')
    if not p.is_file() or not p.resolve(strict=True).is_relative_to(root):
        raise ProjectionError('source outside pinned root')
    return p


def workspace_digest(root):
    """Same sorted portable staged-source digest as checked_facts."""
    root = Path(root).resolve(strict=True)
    rows = {}
    for directory,dirs,files in os.walk(root,followlinks=False):
        base=Path(directory)
        dirs[:]=sorted(d for d in dirs if d not in ('.git','.blood','__pycache__'))
        if any((base/d).is_symlink() for d in dirs):
            raise ProjectionError('symlink in checked workspace')
        for name in sorted(files):
            p=base/name
            if not (name.endswith('.blood') or name=='package.lock'):
                continue
            if p.is_symlink() or not p.is_file():
                raise ProjectionError('non-regular staged source')
            rows[p.relative_to(root).as_posix()] = file_digest(p)
    if not rows:
        raise ProjectionError('empty checked workspace')
    return digest(json.dumps(rows,sort_keys=True,separators=(',',':'),ensure_ascii=True).encode())


def _valid_span(data, lo, hi, *, nonempty=False):
    return (type(lo) is int and type(hi) is int and 0 <= lo <= hi <= len(data)
            and (not nonempty or lo < hi)
            and all(p==len(data) or data[p]&0xc0!=0x80 for p in (lo,hi)))


def _attrs(v):
    if isinstance(v,bparse.N):
        for value in vars(v).values():
            yield from _attrs(value)
    elif isinstance(v,bparse.Attr):
        yield v
        yield from _attrs(vars(v))
    elif isinstance(v,(list,tuple,dict)):
        for value in v.values() if isinstance(v,dict) else v:
            yield from _attrs(value)


def _token(node,data):
    return data[node.start:node.end].decode('utf-8')


def _projection_form(node,data):
    # The pinned parser widens the *same* arena node's span for parentheses
    # without changing its kind/spelling (expr.blood:363-375).
    while node.k=='paren':
        node=node.e
    k=node.k
    if k in ('int','float','bool','char','rstr'):
        return 'lit',_token(node,data)
    if k=='str':
        if all(isinstance(p,tuple) and p[0]=='s' for p in node.parts):
            return 'lit',_token(node,data)
        return 'format',None
    if k=='un' and node.op=='-' and node.e.k in ('int','float'):
        # The native numeric-negation primary has Lit spelling '-' + token
        # even if the original bytes contain trivia between them.
        return 'lit','-'+_token(node.e,data)
    if k=='tuple' and not node.es:
        return 'lit','()'
    # Unsupported limit expressions still need their raw Surface value IDs.
    # Only compare known projection shapes; unknown syntax is not proved.
    kinds={'name':'path','assign':'assign','bin':'binary','un':'unary',
           'call':'call-or-dotcall','dot':'field-or-path','index':'index',
           'tuple':'tuple','list':'list','bstr':'list','repeat':'repeat',
           'blk':'block','match':'match','if':'if','is':'is','var':'variant'}
    return kinds.get(k),None


def _decimal_u64(text):
    """Mirror resolve/items.blood attr_decimal_u64, bounded even for huge input."""
    if not isinstance(text,str) or not re.fullmatch(r'[0-9](?:[0-9_]*[0-9])?',text):
        return None
    n=0
    for c in text:
        if c=='_':
            continue
        n=n*10+ord(c)-48
        if n>2**64-1:
            return None
    return n


def source_inventory(data):
    """Original AST inventory; positions are evidence candidates, not arena IDs."""
    items,_=bparse.parse_src(data.decode('utf-8'),strict=True)
    top = {}
    nested = []
    for item in items:
        direct={id(a) for a in item.attrs if a[0]=='budget'}
        for a in _attrs(item):
            if a[0]=='budget' and id(a) not in direct:
                nested.append({'start':a.start,'end':a.end,'status':'nested_budget_unprojected'})
        budgets=[]
        for attr in item.attrs:
            if attr[0]!='budget':
                continue
            if attr[1] and attr.args is None:
                raise ProjectionError('unparsed original budget arguments')
            arguments=[]
            for arg in attr.args or ():
                value=arg.e
                location=bparse.fact_span(value)
                if location is None or not _valid_span(data,*location,nonempty=True):
                    raise ProjectionError('original budget arg lacks exact UTF-8 span')
                kind,text=_projection_form(value,data)
                if not _valid_span(data,arg.start,arg.end,nonempty=True):
                    raise ProjectionError('original attribute argument lacks anchor')
                arguments.append(dict(key=arg.name or '',start=location[0],end=location[1],
                                      arg_start=arg.start,arg_end=arg.end,
                                      arg_source=data[arg.start:arg.end].decode('utf-8'),
                                      source=data[location[0]:location[1]].decode('utf-8'),
                                      parser_kind=value.k,surface_kind=kind,spelling=text))
            if not _valid_span(data,attr.start,attr.end,nonempty=True):
                raise ProjectionError('original budget attr lacks anchor')
            if any(not (attr.start<a['start']<a['end']<attr.end) for a in arguments):
                raise ProjectionError('budget value outside original attr')
            budgets.append(dict(start=attr.start,end=attr.end,args=arguments))
        if budgets:
            k=(item.start,item.end)
            if k in top:
                raise ProjectionError('ambiguous original declaration span')
            body=getattr(item,'body',None)
            top[k]=dict(kind=item.k,name=getattr(item,'name',None),ns=item.ns,attrs=[a[0] for a in item.attrs],
                        start=item.start,end=item.end,budgets=budgets,
                        body_range=bparse.fact_span(body) if isinstance(body,bparse.N) else None)
    return top,nested


def _matching_form(expected,row):
    kind=expected['surface_kind']
    if kind=='call-or-dotcall':
        return row['kind'] in ('call','dotcall')
    if kind=='field-or-path':
        return row['kind'] in ('field','path')
    if kind is None or row['kind']!=kind:
        return False
    return expected['spelling'] is None or row.get('text')==expected['spelling']


def _budget_policy(decl,args,rows):
    # This is the native emitter's reviewed subset, not all valid Blood
    # budget annotations (const/runtime/max_steps/... are different semantics).
    if decl['kind']!='fn':
        return 'unsupported_declaration',None
    if len(decl['budgets'])!=1 or len(args)!=1:
        return 'unsupported_budget_count_or_arity',None
    a=args[0]
    if a['key']!='max_heap_allocs':
        return 'unsupported_budget_key',None
    r=rows[0]
    if r['kind']!='lit':
        return 'unsupported_nonliteral_budget',None
    n=_decimal_u64(r.get('text'))
    if n is None:
        return 'unsupported_nondecimal_or_overflow_budget',None
    return 'supported',n


def verify_source(file,data,syntax,*,previous=None):
    """Return exact projection receipts or explicit diagnostics.

    Missing optional budget_args is compatible only when no budget args
    need projection. The legacy reader's matching literal coordinates are
    reported as *candidates*, never promoted to actual attr->arena linkage.
    """
    file_name(file)
    data.decode('utf-8')
    if (type(syntax.get('version')) is not int or syntax['version']!=1
        or syntax.get('file')!=file or syntax.get('source_sha256')!=digest(data)
        or type(syntax.get('source_bytes')) is not int or syntax['source_bytes']!=len(data)):
        raise ProjectionError('syntax envelope/source digest mismatch')
    if previous is not None:
        # An additive projection must not modify prior IDs, spans, or syntax.
        stripped=dict(syntax,declarations=[
            {k:v for k,v in d.items() if k!='budget_args'} for d in syntax['declarations']])
        prior=dict(previous,declarations=[
            {k:v for k,v in d.items() if k!='budget_args'} for d in previous['declarations']])
        if stripped!=prior:
            raise ProjectionError('non-budget Surface projection changed')
    for key in ('declarations','expressions','types','patterns'):
        rows=syntax.get(key)
        if type(rows) is not list:
            raise ProjectionError('missing Surface arena')
        for i,row in enumerate(rows):
            if (type(row) is not dict or type(row.get('id')) is not int or row['id']!=i
                or not isinstance(row.get('kind'),str) or not _valid_span(data,row.get('start'),row.get('end'))):
                raise ProjectionError('invalid Surface arena ID/UTF-8 range')
    expr=syntax['expressions']
    by_span=defaultdict(list)
    for r in expr:
        by_span[r['start'],r['end']].append(r)
    inventory,nested=source_inventory(data)
    diagnostics=list(nested)
    receipts=[]
    seen=set()
    counts=Counter()
    for d in syntax['declarations']:
        attrs=d.get('attrs')
        projected=d.get('budget_args',None)
        if type(attrs) is not list or not all(isinstance(x,str) for x in attrs):
            raise ProjectionError('invalid declaration attr inventory')
        if 'budget_args' in d and type(projected) is not list:
            raise ProjectionError('invalid optional budget_args array')
        location=d['start'],d['end']
        original=inventory.get(location)
        if original is None:
            if 'budget' in attrs or projected:
                diagnostics.append(dict(start=location[0],end=location[1],
                                        status='budget_owner_not_original'))
            continue
        if location in seen:
            raise ProjectionError('duplicate projected budget owner')
        seen.add(location)
        if any(d.get(k)!=original[k] for k in ('kind','name','ns','attrs')):
            diagnostics.append(dict(start=location[0],end=location[1],status='budget_owner_mismatch'))
            continue
        args=[a for attr in original['budgets'] for a in attr['args']]
        if original['kind']=='fn':
            root=d.get('root')
            if (type(root) is not int or not 0<=root<len(expr)
                or (expr[root]['start'],expr[root]['end'])!=original['body_range']
                or any(a['end']>expr[root]['start'] for a in args)):
                diagnostics.append(dict(start=location[0],end=location[1],
                                        status='budget_header_body_identity_unproven'))
                continue
        candidates=[]
        for a in args:
            candidates.append([r['id'] for r in by_span[a['start'],a['end']] if _matching_form(a,r)])
        info=dict(file=file,decl_id=d['id'],name=d['name'],canonical=d.get('canonical'),
                  source_sha256=digest(data),declaration=list(location),budgets=original['budgets'],
                  body_range=original['body_range'],
                  candidate_arena_ids=candidates,projected_args=projected)
        if all(len(ids)==1 for ids in candidates):
            policy,n=_budget_policy(original,args,[expr[ids[0]] for ids in candidates])
            # This is an independent original-source candidate only. In
            # particular an old report is still missing attr linkage.
            info.update(candidate_budget_policy=policy,candidate_max_heap_allocs=n)
        if projected is None:
            info['status']='missing_budget_projection'
        elif len(projected)!=len(args):
            info['status']='budget_argument_count_mismatch'
        else:
            expected_rows=[]
            info['status']='exact_projection'
            for a,ids,r in zip(args,candidates,projected):
                if (type(r) is not dict or set(r)!= {'key','value'}
                    or r['key']!=a['key'] or type(r['value']) is not int
                    or not 0<=r['value']<len(expr)):
                    info['status']='invalid_budget_key_or_arena_id';break
                if ids!=[r['value']]:
                    info['status']='budget_value_not_exact_original_expr';break
                expected_rows.append(expr[r['value']])
            if info['status']=='exact_projection':
                policy,n=_budget_policy(original,args,expected_rows)
                info.update(policy=policy,max_heap_allocs=n,actual_arena_rows=expected_rows)
                counts[policy]+=1
        counts[info['status']]+=1
        if info['status']!='exact_projection':
            diagnostics.append(dict(start=location[0],end=location[1],status=info['status']))
        receipts.append(info)
    for location in sorted(inventory.keys()-seen):
        diagnostics.append(dict(start=location[0],end=location[1],status='budget_owner_missing'))
    return dict(file=file,source_sha256=digest(data),original_budget_declarations=len(inventory),
                original_budget_attributes=sum(len(d['budgets']) for d in inventory.values()),
                original_budget_arguments=sum(len(a['args']) for d in inventory.values() for a in d['budgets']),
                projection_counts=dict(sorted(counts.items())),receipts=receipts,
                diagnostics=diagnostics,previous_projection_unchanged=previous is not None)


def _manifest_entries(manifest,evidence):
    rows=manifest.get('files')
    if type(rows) is not list or not rows:
        raise ProjectionError('missing manifest files')
    evidence=Path(evidence).resolve(strict=True)
    found={}
    for e in rows:
        name=file_name(e['relative'])
        if name in found:
            raise ProjectionError('duplicate manifest source')
        report=(evidence/e['syntax']).resolve(strict=True)
        if not report.is_file() or not report.is_relative_to(evidence):
            raise ProjectionError('syntax path outside evidence directory')
        found[name]=(report,e['syntax_sha256'])
    return found


def replay(workspace,manifest_path,manifest_sha,syntax_reader,evidence=None,
           prior_manifest=None,prior_sha=None,prior_reader=None,prior_evidence=None):
    manifest=read_pinned_json(manifest_path,manifest_sha)
    expected=manifest.get('syntax_exporter_sha256',manifest.get('exporter_sha256'))
    if file_digest(syntax_reader)!=expected:
        raise ProjectionError('syntax reader bytes differ from trusted manifest')
    identity=workspace_digest(workspace)
    if manifest.get('workspace_sha256')!=identity:
        raise ProjectionError('workspace dependency digest mismatch')
    files=_manifest_entries(manifest,evidence or manifest_path.parent)
    previous={}
    if prior_manifest is not None:
        old=read_pinned_json(prior_manifest,prior_sha)
        if file_digest(prior_reader)!=old.get('syntax_exporter_sha256',old.get('exporter_sha256')):
            raise ProjectionError('prior syntax reader bytes differ')
        if old.get('workspace_sha256')!=identity:
            raise ProjectionError('prior workspace differs')
        previous=_manifest_entries(old,prior_evidence or prior_manifest.parent)
        if files.keys()!=previous.keys():
            raise ProjectionError('prior/new source inventory differs')
    results=[]
    for name,(path_,expected_sha) in sorted(files.items()):
        original=source_file(workspace,name).read_bytes()
        syntax=read_pinned_json(path_,expected_sha)
        old=read_pinned_json(*previous[name]) if previous else None
        result=verify_source(name,original,syntax,previous=old)
        result['syntax_sha256']=expected_sha
        results.append(result)
    if workspace_digest(workspace)!=identity:
        raise ProjectionError('workspace changed during replay')
    return dict(workspace_sha256=identity,manifest_sha256=manifest_sha,
                syntax_exporter_sha256=expected,prior_manifest_sha256=prior_sha,
                files=results,
                note='Actual compiler projection only, not allocation-budget/runtime verification. '
                     'Candidate IDs in legacy reports do not prove an attr-to-expression link.')


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--workspace',required=True,type=Path)
    p.add_argument('--manifest',required=True,type=Path)
    p.add_argument('--manifest-sha256',required=True)
    p.add_argument('--syntax-reader',required=True,type=Path)
    p.add_argument('--evidence-root',type=Path)
    p.add_argument('--prior-manifest',type=Path)
    p.add_argument('--prior-manifest-sha256')
    p.add_argument('--prior-reader',type=Path)
    p.add_argument('--prior-evidence-root',type=Path)
    a=p.parse_args()
    if bool(a.prior_manifest)!=bool(a.prior_manifest_sha256) or bool(a.prior_manifest)!=bool(a.prior_reader):
        p.error('prior manifest, manifest digest and reader bytes must be supplied together')
    r=replay(a.workspace,a.manifest,a.manifest_sha256,a.syntax_reader,a.evidence_root,
             a.prior_manifest,a.prior_manifest_sha256,a.prior_reader,a.prior_evidence_root)
    print(json.dumps(r,indent=2,sort_keys=True))
    # No success for an old reader merely because its candidate spans line up.
    return int(any(f['diagnostics'] for f in r['files']))


if __name__=='__main__':
    sys.exit(main())
