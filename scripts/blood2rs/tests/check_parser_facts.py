"""Optional replay of the two pinned, non-vendored Switchblade v0.1.25 fixtures.

Usage from scripts/blood2rs:
    python3 parser_inventory.py --root /path/to/switchblade src libs
    python3 parser_inventory.py --root /path/to/switchblade --include-templates src libs
    python3 tests/check_parser_facts.py /path/to/switchblade /path/to/switchblade-v0.1.25-compiler-facts.zip

The first two commands intentionally fail the conversion gate on the unexpanded
ABI deriver. The last checks only the v1 compiler calls in the named archive.
It requires each exported call to have one matching lexical caller and byte
range. It does not claim that the compiler exported every syntactic call.
"""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import bparse

ARCHIVE_SHA256 = '0bffe75a6c0bf50fbcd1e69f6d8c4ef8aafeeb7adc4f073015e7ce6172376926'
FIXTURES = {
    'text': ('src/input/text.blood', 46),
    'color-format': ('src/calc/color_format.blood', 83),
}


def syntax_calls(items):
    stack = [items]
    while stack:
        value = stack.pop()
        if isinstance(value, bparse.N):
            if value.k == 'call':
                yield bparse.fact_span(value)
            stack.extend(vars(value).values())
        elif isinstance(value, bparse.Attr):
            stack.append(value.args)
        elif isinstance(value, dict):
            stack.extend(value.values())
        elif isinstance(value, (tuple, list)):
            stack.extend(value)


def report(root, archive):
    # The archive also contains scripts; never extract or execute them.
    if sha256(archive.read_bytes()).hexdigest() != ARCHIVE_SHA256:
        raise ValueError('expected the pinned Switchblade v0.1.25 compiler-facts archive')
    out = {}
    with ZipFile(archive) as z:
        for tag, (name, expected) in FIXTURES.items():
            prefix = 'switchblade-v0.1.25-compiler-facts/evidence/' + tag + '/'
            facts = json.loads(z.read(prefix + 'facts.json'))
            meta = json.loads(z.read(prefix + 'inputs.json'))
            data = (root / name).read_bytes()
            if sha256(data).hexdigest() != meta['source_sha256']:
                raise ValueError('source mismatch: ' + name)
            calls = facts['calls']
            if (facts['version'] != 1 or len(calls) != expected or
                    {c['file'] for c in calls} != {name}):
                raise ValueError('unexpected v1 calls for ' + name)
            items, _ = bparse.parse_src(data.decode('utf-8'), strict=True)
            # These pinned reports contain ordinary, unqualified function
            # names. Do not infer callers for impl/test/generated declarations.
            syntax = Counter()
            callers = Counter()
            for item in items:
                caller = None
                if item.k == 'fn' and '.' not in item.name:
                    caller = item.ns + '.' + item.name if item.ns else item.name
                for key in syntax_calls(item):
                    syntax[key] += 1
                    callers[caller, key] += 1
            compiler = Counter((c['start'], c['end']) for c in calls)
            mismatches = []
            for c in calls:
                key = (c['start'], c['end'])
                owner_hits = callers[c['caller'], key]
                if syntax[key] != 1 or compiler[key] != 1 or owner_hits != 1:
                    mismatches.append(dict(start=key[0], end=key[1], caller=c['caller'],
                                           syntax=syntax[key], facts=compiler[key], caller_hits=owner_hits))
            out[tag] = dict(source=name, source_sha256=meta['source_sha256'],
                            syntax_calls=sum(syntax.values()), compiler_calls=len(calls),
                            aligned=len(calls)-len(mismatches),
                            unmatched=mismatches)
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    parser.add_argument('archive', type=Path)
    args = parser.parse_args()
    try:
        result = report(args.root, args.archive)
    except (ValueError, OSError, bparse.SyntaxErr) as exc:
        parser.error(str(exc))
    print(json.dumps(result, indent=2))
    return int(any(entry['unmatched'] for entry in result.values()))


if __name__ == '__main__':
    sys.exit(main())
