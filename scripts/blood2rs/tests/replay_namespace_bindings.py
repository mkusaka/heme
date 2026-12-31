"""Replay a hash-pinned real native manifest. Static data only; no compiler runs."""
from collections import Counter, defaultdict
from dataclasses import asdict
from hashlib import sha256
from pathlib import Path
import argparse
import json
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import bparse
from namespace_binding import NamespaceBindings, ReportInput, _nodes, _file_digest
from namespace_plan import NamespacePlan, Unit, PIN
from checked_facts import relative_file


def replay(workspace, manifest, patch, exporter, evidence_root=None, allow_user_sibling_private=False):
    bundle = json.loads(manifest.read_bytes())
    if type(bundle['schema']) is not int or bundle['schema'] != 1 or bundle['compiler_sha'] != PIN:
        raise ValueError('unexpected native manifest version/pin')
    if (bundle['adapter_patch_sha256'] != _file_digest(patch)
        or bundle['exporter_sha256'] != _file_digest(exporter)):
        raise ValueError('compiler manifest and artifact bytes disagree')
    inputs, items, units = {}, {}, []
    manifest_dir = evidence_root.resolve(strict=True) if evidence_root else manifest.resolve().parent
    for entry in bundle['files']:
        file = relative_file(entry['relative'])
        if file in inputs:
            raise ValueError('duplicate report source')
        report = (manifest_dir / entry['facts']).resolve(strict=True)
        if not report.is_relative_to(manifest_dir):
            raise ValueError('report escaped artifact bundle')
        source = workspace / file
        if not source.resolve(strict=True).is_relative_to(workspace.resolve(strict=True)):
            raise ValueError('source escaped workspace')
        data = source.read_bytes()
        ns, _ = bparse.parse_src(data.decode('utf-8'), strict=True)
        inputs[file] = ReportInput(report, entry['facts_sha256'])
        units.append(Unit.from_items(file, data, ns))
        items[file] = ns
    plan = NamespacePlan(units)
    bindings = NamespaceBindings.from_paths(plan, workspace, {f:f for f in items}, PIN,
        inputs, items=items, patch_file=patch, exporter_file=exporter,
        allow_user_sibling_private=allow_user_sibling_private)
    if bindings.workspace_sha256 != bundle['workspace_sha256']:
        raise ValueError('manifest and live verified workspace disagree')

    def call_identity(r):
        return (r['file'], r['caller'], r['body'], r['expr_id'], r['op'],
                r['start'], r['end'], r['slot'], r['callee'])
    def receipt_identity(r):
        return (r.source.file,r.caller,r.body,r.expr_id,r.op,
                r.source.start,r.source.end,r.slot,r.callee)
    indexed_names = {k.full for k in plan.symbols}
    results = {}
    for f, tree in sorted(items.items()):
        native = {}
        for key, rows in bindings.facts.records.items():
            if key[0] != f:
                continue
            for row in rows:
                if row['kind'] != 'call' or row['phase'] != 'typed':
                    continue
                stamp = call_identity(row)
                if stamp in native:
                    raise ValueError('duplicate native typed call identity')
                native[stamp] = row
        candidates = defaultdict(list)
        for r in native.values():
            candidates[r['caller'],r['start'],r['end']].append(r)
        counts = Counter()
        native_status = {}
        receipts = []
        refusals = []
        for item in tree:
            s = plan.by_decl(f,item.start,item.end)
            caller = s.key.full if s else (
                '.'.join(x for x in (item.ns,item.name) if x) if item.k=='test' else None)
            for node in _nodes(item):
                if node.k != 'call':
                    continue
                result = bindings.bind_call(f,node,item=item,caller=caller)
                counts[result.status] += 1
                location = bparse.fact_span(node)
                same_site = candidates.get((caller,*location),()) if location else ()
                row = same_site[0] if len(same_site)==1 else None
                if row is not None:
                    native_status[call_identity(row)] = result.status
                if result.resolved:
                    r = result.receipt
                    stamp = receipt_identity(r)
                    if stamp not in native or r.source.source_sha256 != plan.files[f]:
                        raise ValueError('receipt without matching verified typed call')
                    target = plan.symbols[r.target]
                    if target.declaration.anchor != r.binding.declaration:
                        raise ValueError('receipt target anchor changed')
                    if r.reference.file != r.definition_anchor.file:
                        raise ValueError('reference did not prove its exact declaration')
                    native_status[stamp] = result.status
                    receipts.append(asdict(r))
                elif row is not None:
                    refusals.append({'caller':caller,'span':location,'target':row['callee'],
                                     'status':result.status})
        native_resolved = sum(v=='checked' for v in native_status.values())
        indexed = {k for k,r in native.items() if r['callee'] in indexed_names}
        indexed_unresolved = [
            dict(caller=r['caller'], target=r['callee'], start=r['start'], end=r['end'],
                 status=native_status.get(k,'no_explicit_original_call'))
            for k,r in native.items() if k in indexed and native_status.get(k)!='checked']
        native_outcomes = Counter(native_status.get(k,'no_explicit_original_call') for k in native)
        results[f] = dict(native_typed_calls=len(native), native_calls_target_in_plan=len(indexed),
                          native_outcomes=dict(sorted(native_outcomes.items())),
                          sibling_private_bindings=sum(v['sibling_private'] is not None for v in receipts),
                          native_calls_resolved=native_resolved,
                          indexed_unresolved=indexed_unresolved,
                          original_explicit_ast_calls=sum(counts.values()),
                          ast_outcomes=dict(sorted(counts.items())),
                          receipts=receipts, native_refusals=refusals)
    return dict(compiler_sha=PIN,manifest_sha256=sha256(manifest.read_bytes()).hexdigest(),
        workspace_sha256=bindings.workspace_sha256,
        report_sha256=dict(bindings.report_sha256),results=results,
        note='Static replay of exact checked call-target identities; excludes std and unstaged '
             'targets outside the selected source plan and does not resolve trait implementations. '
             'No source edits, code generation or application execution.')


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--workspace',required=True,type=Path)
    p.add_argument('--manifest',required=True,type=Path)
    p.add_argument('--evidence-root',type=Path)
    p.add_argument('--allow-user-sibling-private',action='store_true')
    p.add_argument('--patch',required=True,type=Path)
    p.add_argument('--exporter',required=True,type=Path)
    args=p.parse_args()
    result=replay(args.workspace,args.manifest,args.patch,args.exporter,args.evidence_root,
                  args.allow_user_sibling_private)
    print(json.dumps(result,indent=2,sort_keys=True))
    return int(any(r['indexed_unresolved'] for r in result['results'].values()))


if __name__=='__main__':
    sys.exit(main())
