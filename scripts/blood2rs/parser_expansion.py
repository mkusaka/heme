"""Read *saved* Blood 'show --expanded --json' reports without running derive code.

This optional, offline adapter only accepts concrete, named impl expansions.
Use separate pinned digests for the original source and the compiler output:
the latter format does not contain a source hash, workspace hash, compiler pin,
or a signature. Supply trusted, corresponding inputs. A successful replay checks
their structure and coverage; it does NOT attest their origin, re-run Blood, or
mark the generator source as translatable.

Example from scripts/blood2rs, where incoming source and report are immutable:
  python3 parser_expansion.py types.blood expanded.json \
    --source-sha256 "$SOURCE_SHA" --report-sha256 "$REPORT_SHA" \
    --require abi.C --require abi.Metal

First use --targets-only (omit the report path and --report-sha256) to
inventory the required target names. Use one report per source file, containing
exactly the targets returned by requested_targets(). Pass each unmodified ExpandedImpl.source as a distinct
*generated* input. Its byte offsets are never coordinates in the original file.
"""
import argparse
from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
import re

import bparse


@dataclass(frozen=True)
class ExpandedImpl:
    target: str
    trait: str
    binding: str
    source: str
    methods: tuple[str, ...]


_PATH = re.compile(r'[A-Za-z_][A-Za-z_0-9]*(?:\.[A-Za-z_][A-Za-z_0-9]*)*')


def _ensure(test, problem):
    if not test:
        raise ValueError(problem)


def _object(pairs):
    row = dict(pairs)
    _ensure(len(row) == len(pairs), 'duplicate JSON key')
    return row


def _count(row):
    _ensure(type(row.get('count')) is int and isinstance(row.get('items'), list)
            and row['count'] == len(row['items']) > 0, 'empty or inconsistent expansion count')
    _ensure(all(isinstance(x, dict) for x in row['items']), 'invalid expansion entry')
    return row['items']


def _traits(item):
    for attr in item.attrs:
        if attr[0] != 'derive':
            continue
        _ensure(attr.args, 'derive without parsed trait paths')
        for arg in attr.args:
            _ensure(not arg.mode and not arg.name, 'expected plain derive path')
            sub = arg.e
            tail = []
            while sub.k == 'dot':
                tail.append(sub.name)
                sub = sub.e
            _ensure(sub.k == 'name', 'unsupported derive expression')
            name = '.'.join([sub.v, *reversed(tail)])
            _ensure(_PATH.fullmatch(name), 'unsupported trait path')
            yield name


def _target_traits(source, *, source_sha256, require):
    """Find the concrete declarations bearing the selected fully spelled traits."""
    _ensure(sha256(source).hexdigest() == source_sha256, 'original source digest mismatch')
    required = set(require)
    _ensure(required and all(_PATH.fullmatch(t) for t in required), 'invalid required trait list')
    items, _ = bparse.parse_src(source.decode('utf8'), strict=True)
    targets = {}
    for item in items:
        names = list(_traits(item))
        selected = set(names) & required
        if not selected:
            continue
        _ensure(len(set(names)) == len(names), 'ambiguous duplicate derive')
        _ensure(item.k in ('struct', 'enum') and not item.gen and '.' not in item.name,
                'expected a non-generic, locally declared type')
        target = item.ns + '.' + item.name if item.ns else item.name
        _ensure(target not in targets, 'duplicate derive target')
        targets[target] = selected, set(names)
    _ensure(targets, 'no selected derive target')
    _ensure(required == set().union(*(x[0] for x in targets.values())), 'required trait has no derive site')
    return targets


def requested_targets(source, *, source_sha256, require):
    """Return selected traits grouped by their concrete, qualified targets."""
    found = _target_traits(source, source_sha256=source_sha256, require=require)
    return {target: selected for target, (selected, _) in found.items()}


def _impl(target, row):
    binding = row.get('binding')
    _ensure(isinstance(binding, str) and binding and binding == row.get('name'),
            'missing or inconsistent expansion binding')
    _ensure(row.get('error') is None, f'compiler refused {binding}: {row.get("error")}')
    source = row.get('source')
    _ensure(isinstance(source, str) and source, f'no expanded source for {binding}')
    declarations, _ = bparse.parse_src(source, strict=True)
    _ensure(len(declarations) == 1 and declarations[0].k == 'impl',
            f'{binding}: expected one generated impl')
    item = declarations[0]
    _ensure(bparse.impl_caller(item) and not item.gen and not item.tr[2] and not item.forty[2],
            f'{binding}: expected concrete path impl')
    _ensure(item.ns == target.rpartition('.')[0]
            and item.forty[1] in (target, target.rpartition('.')[2]),
            f'{binding}: impl target mismatch')
    # Blood resolve/items.blood marker_label for *attached* derives uses
    # leaves, unlike impl_marker for handwritten, path-qualified headers.
    label = item.tr[1].rpartition('.')[2] + '_for_' + target.rpartition('.')[2]
    expected_binding = item.ns + '.' + label if item.ns else label
    _ensure(binding == expected_binding, f'{binding}: expansion marker mismatch')
    methods = tuple(f.name for f in item.fns)
    _ensure(methods and len(set(methods)) == len(methods)
            and all(f.body is not None for f in item.fns),
            f'{binding}: method bodies missing or duplicated')
    return ExpandedImpl(target, item.tr[1], binding, source, methods)


def read_expansions(source, report, *, source_sha256, report_sha256, require):
    """Return every impl (including additional traits), or reject the whole report."""
    expected = _target_traits(source, source_sha256=source_sha256, require=require)
    _ensure(sha256(report).hexdigest() == report_sha256, 'expansion report digest mismatch')
    data = json.loads(report.decode('utf8'), object_pairs_hook=_object)
    _ensure(isinstance(data, dict), 'expected compiler report object')
    if 'ok' in data:
        _ensure(data['ok'] is True and data.get('missing', []) == [], 'partial expansion report')
        rows = _count(data)
    else:
        rows = [data]
    results = []
    bindings = set()
    for row in rows:
        target = row.get('target')
        _ensure(isinstance(target, str) and row.get('binding') == target and target in expected,
                'unknown or duplicate expansion target')
        needed, declared = expected.pop(target)
        got = set()
        for entry in _count(row):
            impl = _impl(target, entry)
            _ensure(impl.trait in declared or impl.trait.startswith('std.') and impl.trait[4:] in declared,
                    f'{target}: undeclared expanded trait {impl.trait}')
            _ensure(impl.trait not in got and impl.binding not in bindings, 'duplicate impl')
            got.add(impl.trait)
            bindings.add(impl.binding)
            results.append(impl)
        _ensure(needed <= got, f'{target}: missing expanded traits {sorted(needed - got)}')
    _ensure(not expected, f'missing expanded targets {sorted(expected)}')
    return results


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('source', type=Path)
    p.add_argument('report', type=Path, nargs='?')
    p.add_argument('--targets-only', action='store_true')
    p.add_argument('--source-sha256', required=True)
    p.add_argument('--report-sha256')
    p.add_argument('--require', action='append', required=True, metavar='TRAIT')
    args = p.parse_args()
    try:
        source = args.source.read_bytes()
        if args.targets_only:
            if args.report is not None or args.report_sha256 is not None:
                p.error('--targets-only takes no compiler report')
            targets = requested_targets(source, source_sha256=args.source_sha256, require=args.require)
            print(json.dumps({k: sorted(v) for k, v in targets.items()}, indent=2))
            return
        if args.report is None or not args.report_sha256:
            p.error('a report and --report-sha256 are required')
        rows = read_expansions(source, args.report.read_bytes(),
                               source_sha256=args.source_sha256, report_sha256=args.report_sha256,
                               require=args.require)
        print(json.dumps([dict(target=i.target, trait=i.trait, methods=i.methods, binding=i.binding,
                               generated_sha256=sha256(i.source.encode()).hexdigest())
                          for i in rows], indent=2))
    except (OSError, ValueError, bparse.SyntaxErr) as exc:
        p.error(str(exc))


if __name__ == '__main__':
    main()
