"""Shared by the audits: BLOOD_DIR and RUST_DIR hold the same files, `a/b.blood` and `a/b.rs`."""
import os, re, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
import bparse
N = bparse.N
KW = {'match', 'move', 'type', 'ref', 'use', 'mod', 'loop', 'impl', 'fn', 'in', 'where', 'gen', 'box'}
# folders of the engine that are not translated; pass --skip a,b for another package
def args():
    a = [x for x in sys.argv[1:] if not x.startswith('--')]
    skip = next((x[7:] for x in sys.argv if x.startswith('--skip=')), '')
    if len(a) != 2: sys.exit(f'usage: {os.path.basename(sys.argv[0])} BLOOD_DIR RUST_DIR [--skip=dir,file]')
    return a[0].rstrip('/') + '/', a[1].rstrip('/') + '/', tuple(x for x in skip.split(',') if x)
def blood_files(P, skip):
    for d, _, fs in os.walk(P):
        for f in sorted(fs):
            p = os.path.relpath(os.path.join(d, f), P)
            if f.endswith('.blood') and not f.endswith('_tests.blood') and f != 'package.blood' and not p.startswith(skip or ('\0',)): yield p
def rust_name(n):
    n = n.split('.')[-1]
    return n + '_' if n in KW else n
def functions(it):
    return [it] if it.k == 'fn' else getattr(it, 'fns', []) if it.k in ('impl', 'trait') else []
def blank(t):
    """Rust with comments, strings and characters blanked out, same length"""
    same = lambda m: re.sub(r'[^\n]', ' ', m.group(0))
    t = re.sub(r'//[^\n]*', same, t)
    t = re.sub(r'\br(#*)"[\s\S]*?"\1', same, t)
    t = re.sub(r'b?"(?:[^"\\]|\\[\s\S])*"', same, t)
    return re.sub(r"b?'(?:[^'\\\n]|\\'|\\[^'\n]+)'", same, t)
def rust_functions(t):
    """name -> [(line, body)]"""
    t = blank(t); out = {}
    for m in re.finditer(r'\bfn (\w+)', t):
        i, j = t.find('{', m.end()), t.find(';', m.end())
        if i < 0 or 0 < j < i and '[' not in t[m.end():j]: continue
        d, k = 0, i
        while k < len(t):
            d += (t[k] == '{') - (t[k] == '}')
            if d == 0: break
            k += 1
        out.setdefault(m.group(1), []).append((t[:m.start()].count('\n') + 1, t[i:k + 1]))
    return out
def wraps(attrs): return any(a[0] == 'overflow' and str(a[1]).strip() == 'wrap' for a in attrs or [])
