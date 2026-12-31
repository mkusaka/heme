"""Inventory original Blood input without running its compiler, derivers or generated code.

Example: python3 parser_inventory.py --root /path/to/checkout src libs
A zero exit status means that all non-manifest sources parsed with positioned
nodes. It says nothing about type-checking, emission or runtime compatibility.
--include-templates also inventories quote blocks and scalar splices as syntax;
files that still need their compiler expansion keep the exit status nonzero.
"""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

import bparse


def _valid_span(data, lo, hi, start, end):
    return (type(start) is int and type(end) is int and lo <= start < end <= hi and
            (data[start] & 0xc0) != 0x80 and (end == len(data) or (data[end] & 0xc0) != 0x80))


def inspect_nodes(items, data, derives=None):
    """Check range nesting, boundaries and UTF-8 offsets on the returned syntax tree."""
    kinds = Counter()
    typed = 0
    stack = [(items, 0, len(data))]
    while stack:
        value, lo, hi = stack.pop()
        if isinstance(value, (bparse.N, bparse.Attr)):
            start, end = value.start, value.end
            kind = value.k if isinstance(value, bparse.N) else 'attribute'
            if not _valid_span(data, lo, hi, start, end):
                raise ValueError(f'invalid {kind} range {start}:{end} inside {lo}:{hi}')
            if isinstance(value, bparse.N) and ('fact_start' in vars(value) or 'fact_end' in vars(value)):
                # Compiler-side grouping may span several lexical siblings or
                # parens. Do not insist that it fits in its lexical parent.
                left, right = bparse.fact_span(value)
                if not _valid_span(data, 0, len(data), left, right):
                    raise ValueError(f'invalid {kind} compiler range {left}:{right}')
            kinds[kind] += 1
            if kind == 'compr' and value.vty is not None:
                typed += 1
            if isinstance(value, bparse.Attr):
                # These are syntactic uses, not evidence that the compiler expanded the derive.
                if derives is not None and value[0] == 'derive':
                    for name in value[1].replace(' ', '').split(','):
                        if name:
                            derives[name] += 1
                stack.append((value.args, start, end))
            else:
                stack.extend((v, start, end) for v in vars(value).values()
                             if isinstance(v, (bparse.N, dict, tuple, list)))
        elif isinstance(value, (list, tuple, dict)):
            children = value.values() if isinstance(value, dict) else value
            stack.extend((v, lo, hi) for v in children
                         if isinstance(v, (bparse.N, dict, tuple, list)))
    return kinds, typed


def _inventory_source(name, data, include_templates):
    """Keep only counts outside the current file; never retain two large ASTs."""
    src = data.decode('utf-8')
    blocked = None
    try:
        items = bparse.parse_src(src, strict=True)[0]
    except bparse.UnsupportedSyntax as reason:
        if not include_templates:
            raise
        items = bparse.parse_template_source(src)[0]
        blocked = str(reason)
    uses = Counter()
    counts, annotations = inspect_nodes(items, data, uses)
    expansion = None
    if blocked is not None:
        derivers = [a[1].replace(' ', '') for item in items
                    for a in item.attrs if a[0] == 'deriver']
        expansion = dict(path=name, reason=blocked, derivers=derivers,
                         quotes=counts['quote'], splices=counts['splice'])
    return counts, annotations, uses, expansion


def scan(root, directories, *, include_templates=False):
    root = root.resolve(strict=True)
    files = set()
    for name in directories:
        directory = (root / name).resolve(strict=True)
        if not directory.is_dir() or not directory.is_relative_to(root):
            raise ValueError(f'not a directory under the requested root: {name}')
        for path in directory.rglob('*.blood'):
            if path.name not in ('package.blood', 'workspace.blood'):
                if path.is_symlink() or not path.is_file():
                    raise ValueError(f'not a regular source: {path.relative_to(root)}')
                files.add(path)
    if not files:
        raise ValueError('no non-manifest Blood files')
    digest = sha256()
    kinds = Counter()
    typed = 0
    derives = Counter()
    errors = []
    needs_expansion = []
    for path in sorted(files):
        name = path.relative_to(root).as_posix()
        data = path.read_bytes()
        digest.update(name.encode('utf-8') + b'\0' + sha256(data).digest())
        try:
            counts, annotations, uses, expansion = _inventory_source(name, data, include_templates)
            if expansion is not None:
                needs_expansion.append(expansion)
            derives.update(uses)
            kinds.update(counts)
            typed += annotations
        except Exception as exc:  # An unexpected parser exception fails the gate as well.
            line = re.search(r'line (\d+)', str(exc))
            errors.append(dict(path=name, line=int(line[1]) if line else None,
                               kind=type(exc).__name__, error=str(exc)))
    return dict(files=len(files), parsed=len(files)-len(errors),
                manifest_sha256=digest.hexdigest(), positioned_nodes=sum(kinds.values()),
                node_counts=dict(sorted(kinds.items())), typed_comprehensions=typed,
                derive_uses=dict(sorted(derives.items())),
                compiler_expansion_required=needs_expansion, errors=errors)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=Path.cwd())
    parser.add_argument('--include-templates', action='store_true',
                        help='parse compile-time quote syntax without evaluating it')
    parser.add_argument('directories', nargs='+')
    args = parser.parse_args()
    sys.setrecursionlimit(10000)
    try:
        report = scan(args.root, args.directories, include_templates=args.include_templates)
    except (OSError, ValueError) as exc:
        parser.error(str(exc))
    print(json.dumps(report, indent=2))
    return int(bool(report['errors'] or report['compiler_expansion_required']))


if __name__ == '__main__':
    sys.exit(main())
