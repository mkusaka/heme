"""Writes Blood's number types back onto the `let`s of the output, so rustc finds a changed width.

CHANGES RUST_DIR IN PLACE: give it a copy of the crate's `src`, then run `cargo check` on that copy.
Every type error is a width that differs. Printed: annotations that already disagree, and variables
that could not be matched by name and count.
"""
from common import *
from collections import Counter
NUM = {'u8', 'u16', 'u32', 'u64', 'i8', 'i16', 'i32', 'i64', 'f64', 'f32', 'bool'}
def lets(n, out):
    if isinstance(n, N):
        if n.k == 'let':
            q = getattr(n, 'pat', None); nm = getattr(q, 'name', None) if q is not None else getattr(n, 'name', None)
            if isinstance(nm, str): out.append((nm, getattr(n, 'ty', None) or getattr(n, 't', None), getattr(n, 'e', None)))
        for k, v in vars(n).items():
            if k not in ('attrs', 'fattrs'): lets(v, out)
    elif isinstance(n, (list, tuple)):
        for v in n: lets(v, out)
def number(t, e):
    """the declared type, or the one a suffix or a final to_*() states"""
    if isinstance(t, tuple) and t[0] == 'path' and t[1] in NUM: return t[1]
    if t is not None: return None
    while isinstance(e, N) and e.k == 'paren': e = e.e
    if isinstance(e, N):
        if e.k in ('int', 'float') and e.suf: return e.suf
        if e.k == 'call' and isinstance(e.f, N) and e.f.k == 'dot':
            m = re.match(r'to_([iuf]\d+)$', e.f.name)
            if m: return m.group(1)
P, R, skip = args(); C = Counter()
for p in blood_files(P, skip):
    r = R + p[:-6] + '.rs'
    if not os.path.exists(r): C['files not found'] += 1; continue
    t = open(r).read()
    for it in bparse.parse_file(P + p)[0]:
        for f in functions(it):
            if not getattr(f, 'body', None): continue
            L = []; lets(f.body, L); n = rust_name(f.name)
            ms = list(re.finditer(rf'^( *)(?:pub(?:\([^)]*\))? )?(?:unsafe )?fn {n}\b', t, re.M))
            if len(ms) != 1:
                k = sum(number(a, b) is not None for _, a, b in L)
                if k: C['in functions not found once'] += k; print(f'{p}: {n} found {len(ms)} times, {k} variables unchecked')
                continue
            i = ms[0].start(); e = t.find('\n' + ms[0].group(1) + '}\n', i); b = t[i:e]; by = {}
            for nm, ty, ex in L: by.setdefault(nm, []).append(number(ty, ex))
            for nm, tys in by.items():
                rs = list(re.finditer(rf'\blet (mut )?({nm}_?)(: [^=;]+)?( =(?=\s)|;)', b))
                if len(rs) != len(tys):
                    k = sum(x is not None for x in tys)
                    if k: C['not matched'] += k; print(f'{p}: {n}: {nm} {[x for x in tys if x]} unchecked')
                    continue
                for m, ty in reversed(list(zip(rs, tys))):
                    if ty is None: continue
                    if m.group(3):
                        C['annotated'] += 1
                        if m.group(3)[2:].strip() != ty: C['DIFFERENT'] += 1; print(f'{p}: {n}: {nm} is {ty} in Blood, {m.group(3)[2:].strip()} here')
                        continue
                    C['added'] += 1; b = b[:m.start()] + f'let {m.group(1) or ""}{m.group(2)}: {ty}{m.group(4)}' + b[m.end():]
            t = t[:i] + b + t[e:]
    open(r, 'w').write(t)
print(dict(C)); sys.exit(1 if C['DIFFERENT'] else 0)
