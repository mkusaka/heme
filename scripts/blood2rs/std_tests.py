"""std_tests.py STD HEME_RT REASONS [-o TABLE.md] [--nextest FILE]: every test of Blood's `std` is in heme-rt or has a reason for being left out.

STD is the directory of the pinned sources, REASONS a list of `file:line<TAB>kind<TAB>detail`: `part` with the name of a function that heme-rt does not have because no
tool uses it, `inside` with a name from the inside of something that heme-rt has in another way, or `-` with a reason in words. The tests of `std/cli` are in the crate that --cli names. The table that is written has a row for each source file with tests: how many
it has, how many are in heme-rt, how many are left out, and why. It fails when a test is neither there nor explained, when one is both, when the sums do not
agree, and when a filter of nextest names a test of heme-rt that does not exist.
"""
import re, os, sys, collections, argparse


def squash(t):
    return re.sub(r'[^a-z0-9]', '', t.lower())


def upstream(std):
    """{file: {line: name}} of every test."""
    out = {}
    for d, _, fs in os.walk(std):
        for f in sorted(fs):
            if f.endswith('.blood'):
                p = os.path.join(d, f)
                for n, l in enumerate(open(p, encoding='utf-8', errors='replace'), 1):
                    m = re.match(r'\s*test\s+"((?:[^"\\]|\\.)*)"', l)
                    if m:
                        out.setdefault(os.path.relpath(p, std), {})[n] = m[1]
    return out


TEST = re.compile(r'(?m)^[ \t]*#\[test\][ \t]*\n(?:[ \t]*(?:#\[[^\n]*\]|//[^\n]*)[ \t]*\n)*[ \t]*(?:pub )?fn (\w+)')


def ported(src):
    """[(module path, name of the test)] of everything in heme-rt."""
    out = []
    for d, _, fs in os.walk(src):
        for f in sorted(fs):
            # The translated pool has the tests of the runtime itself, which `heme-rt` does not need.
            if f.endswith('.rs') and '/threads/translated' not in d:
                m = os.path.relpath(os.path.join(d, f), src)[:-3].replace('/', '::').removesuffix('::mod')
                out += [(m, t) for t in TEST.findall(open(os.path.join(d, f), encoding='utf-8').read())]
    return out


KINDS = {'part': 'need parts that no tool uses', 'inside': 'look inside what is written another way here', '-': ''}


def told(why):
    """The reasons of a file in one cell."""
    out = []
    for kind, text in KINDS.items():
        names = collections.Counter()
        for (k, d), c in why.items():
            if k == kind: names[d] += c
        if not names: continue
        if kind == '-': out += [f'{c}: {d}' for d, c in names.most_common()]; continue
        shown = ', '.join(f'`{d}`' for d, _ in names.most_common(3)) + (', ..' if len(names) > 3 else '')
        out.append(f'{sum(names.values())} {text}: {shown}.')
    return ' '.join(out).replace('|', '\\|')


def main():
    a = argparse.ArgumentParser(description=__doc__)
    a.add_argument('std'); a.add_argument('rt'); a.add_argument('reasons'); a.add_argument('-o'); a.add_argument('--nextest'); a.add_argument('--open', action='store_true'); a.add_argument('--cli')
    a = a.parse_args()
    up = upstream(a.std); bad = []
    here = ported(a.rt + '/src')
    names = {}
    for f, ts in up.items():
        for n, t in ts.items():
            names.setdefault(squash(t), []).append((f, n))
    # Translated tests stand in a file that is named after their source. The others are found by their name, or by `// std/file:line` above them.
    left = {}
    for l in open(a.reasons, encoding='utf-8'):
        if l.strip() and not l.startswith('#'):
            k, kind, detail = l.rstrip('\n').split('\t'); f, n = k.rsplit(':', 1); r = (kind, detail)
            if kind not in KINDS or not detail: bad.append(f'{k}: no such kind of reason: {kind}')
            if k in left: bad.append(f'{k} has two reasons')
            left[k] = r
            if int(n) not in up.get(f, {}): bad.append(f'{k} is given a reason and is no test')
    found = collections.defaultdict(list); own = []
    for m, t in here:
        s = squash(t.removeprefix('t_') if re.match(r't_\d', t) else t)
        hits = names.get(s) or ([x for k, v in names.items() if len(s) > 80 and k.startswith(s) for x in v])
        if m.startswith('made::tests_'):
            q = m.removeprefix('made::tests_')
            hits = [h for h in hits if h[0].removesuffix('.blood').removesuffix('_tests').replace('/', '_') == q]
            if not hits: bad.append(f'{m}::{t} belongs to no test of std')
        if hits: found[min(hits, key=lambda h: (len(found.get(h, [])), h))].append(f'{m}::{t}')
        else: own.append(f'{m}::{t}')
    for m, t in ported(a.cli + '/src') if a.cli else []:
        s = squash(t); hits = names.get(s) or [x for k, v in names.items() if len(s) > 80 and k.startswith(s) for x in v]
        hits = [h for h in hits if h[0].startswith('cli/')]
        if hits: found[min(hits, key=lambda h: (len(found.get(h, [])), h))].append(f'made::heme_cli::{m}::{t}')
    rows = []; sums = collections.Counter()
    for f in sorted(up):
        n = collections.Counter(); why = collections.Counter()
        for i in up[f]:
            k = f'{f}:{i}'; h = found.get((f, i), []); r = left.get(k)
            if h and r: bad.append(f'{k} is in heme-rt as {h[0]} and has a reason: {r}')
            made = [x for x in h if x.startswith('made::')]
            if len(made) > 1 or len(h) > 1 and not made: bad.append(f'{k} is there twice: {h}')
            own += [x for x in h[1:]]  # a test by hand beside the translated one
            if not h and not r: bad.append(f'{k} is neither there nor explained: {up[f][i][:100]}')
            n['here' if h else 'left']+=1
            if not h and r: why[r] += 1
        if n['here'] + sum(why.values()) != len(up[f]): bad.append(f'{f}: {n["here"]} + {sum(why.values())} is not {len(up[f])}')
        rows.append((f, len(up[f]), n['here'], n['left'], why)); sums['all'] += len(up[f]); sums['here'] += n['here']; sums['left'] += n['left']
    if a.nextest:
        every = {f'{m}::{t}' for m, t in here}
        for q in re.findall(r"package\(heme-rt\)[^\n]*", open(a.nextest).read()):
            for t in re.findall(r'test\(=([^)]*)\)', q):
                if t not in every: bad.append(f'nextest.toml names {t}, which is no test of heme-rt')
    if a.o:
        o = ['| File in `std` | Tests | Here | Left out | Reasons |', '| --- | ---: | ---: | ---: | --- |']
        for f, n, h, l, why in rows:
            o.append(f'| `{f}` | {n} | {h} | {l} | ' + told(why) + ' |')
        o.append(f'| All | {sums["all"]} | {sums["here"]} | {sums["left"]} | |')
        open(a.o, 'w', encoding='utf-8').write('\n'.join(o) + '\n')
    print(f'{sums["all"]} tests in {len(rows)} files: {sums["here"]} here, {sums["left"]} left out; {len(own)} tests of heme-rt itself')
    if a.open:
        for x in own: print('own', x)
    for b in bad: print(b)
    sys.exit(1 if bad else 0)


main()
