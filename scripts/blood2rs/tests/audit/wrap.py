"""Compares @overflow(wrap) with wrapping_* in the output, both ways. Exit 1 when something is suspicious.

Reports in wrapping functions: a plain + - * or negation, and a shift by anything but a literal.
Lanes of SIMD types wrap anyway and are reported too. In all other functions: more wrapping_* calls
than the source has.
"""
from common import *
from collections import Counter
P, R, skip = args(); C = Counter(); src = {}; rust = {}
for p in blood_files(P, skip):
    items, tokens = bparse.parse_file(P + p)
    for it in items:
        # an item knows its tokens; a method gets the count of its whole impl
        calls = sum(str(t.v).startswith('wrapping_') for t in tokens[it.t0:it.t1])
        for f in functions(it):
            k = (p, rust_name(f.name), 'n'); src[k] = max(src.get(k, 0), calls)
            src.setdefault((p, rust_name(f.name)), []).append(wraps(f.attrs) or wraps(getattr(it, 'attrs', [])))
    r = p[:-6] + '.rs'
    if os.path.exists(R + r): rust[p] = rust_functions(open(R + r).read())
PLAIN = re.compile(r'(?<=[\w)\]]) [-+*]=? (?=[\w(&*-])|(?<=\n)\s*[-+*] (?=\w)|(?<![\w)\]] )(?<![\w)\]])-(?=[a-z_(])')
SHIFT = re.compile(r' (?:<<|>>)=? (?!\d+(?:[ui]\d+)?\b)(?=\S)')
for key, w in list(src.items()):
    if len(key) == 3: continue
    p, n = key
    for line, body in rust.get(p, {}).get(n, []):
        if all(w):
            C['wrapping functions'] += 1
            for m in list(PLAIN.finditer(body)) + list(SHIFT.finditer(body)):
                at = body[:m.start() + 1].count('\n'); C['to check'] += 1
                print(f'{p[:-6]}.rs:{line + at}: {n}: {body.split(chr(10))[at].strip()[:120]}')
        elif not any(w):
            k = len(re.findall(r'\.wrapping_\w+\(', body)); q = src.get((p, n, 'n'), 0)
            if k > q: C['to check'] += 1; print(f'{p[:-6]}.rs:{line}: {n} does not wrap in Blood: {k} wrapping calls, {q} in the source')
    if p in rust and n not in rust[p] and all(w): C['wrapping functions not found'] += 1; print(f'{p}: {n} not found')
print(dict(C)); sys.exit(1 if C['to check'] else 0)
