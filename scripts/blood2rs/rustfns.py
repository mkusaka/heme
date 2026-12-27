"""rustfns.py DIR..: functions of Rust in translated code that share a name with one of Blood and may mean something else.

`rustfns.tsv` has a verdict for each with the case that shows it, and `floats.py` the functions of floats. One with the verdict `never` fails, unless a function of
the directory itself has that name. `--open DIR..` prints the calls of Rust's functions that no list knows, to look at.

`f64 as u64` and the like: Rust takes the nearest value that fits and 0 for NaN, and so does Blood (float_conv). Floats become text through `rt::Piece`, never
with `{:?}` (float_show)."""
import os,re,sys
HERE=os.path.dirname(os.path.abspath(__file__));sys.path.insert(0,HERE)
import floats
LIST={l.split('\t')[0]:l.rstrip('\n').split('\t')[1:] for l in open(HERE+'/rustfns.tsv') if l.strip() and l[0]!='#'}
NEVER={n for n,v in LIST.items() if v[0]=='never'}
# (end of the file, function): why items that compare as equal cannot be told apart, or cannot be there
TIES={('fzf/src/main.rs','sort_unstable_by'):'the last comparison is of `start`, which no two hits share',
 ('hsort/src/radix/refine.rs','sort_unstable_by'):'the last comparison is of the offset, or of all bytes of the line: only lines with the same bytes are equal',
 ('hsort/src/radix/ties.rs','sort_unstable_by'):'as in refine.rs'}
TEXT=re.compile(r'b?r?(#*)"(?:\\.|[^"\\])*"\1|b?\'(?:\\.[^\']*|[^\'\\])\'|//[^\n]*')
CALL=re.compile(r'(?:\.|\b(?:str|char|String|Vec|[ui](?:8|16|32|64|size)|f32|f64)::)([a-z]\w*)(?:::<[^()\n]*?>)?\(|\b(HashMap|HashSet|BTreeMap)\b')
def files(d):
    for a,_,fs in os.walk(d):
        for f in sorted(fs):
            if f.endswith('.rs'): yield os.path.join(a,f)
def wrong(d):
    T={f:TEXT.sub('""',open(f).read()) for f in files(d)};own={m for t in T.values() for m in re.findall(r'\bfn (\w+)',t)};o=floats.wrong(d)
    for f,t in T.items():
        for m in CALL.finditer(t):
            n=m[1] or m[2]
            if n=='sort_unstable_by' and '/tests' in f: continue  # a test would tell
            if n in NEVER and n not in own and not any(isinstance(k,tuple) and f.endswith(k[0]) and k[1]==n for k in TIES):
                l=t.count('\n',0,m.start())+1;o.append(f'{f}:{l}: `{n}` of Rust: {LIST[n][1]}')
    return o
def unknown(ds):
    T={f:TEXT.sub('""',open(f).read()) for d in ds for f in files(d)};own={m for t in T.values() for m in re.findall(r'\bfn (\w+)',t)};n={}
    for f,t in T.items():
        for m in CALL.finditer(t):
            k=m[1] or m[2]
            if k not in own and k not in LIST and k not in floats.EXACT and k not in floats.OPEN: n.setdefault(k,[0,f'{f}:{t.count(chr(10),0,m.start())+1}'])[0]+=1
    return n
if __name__=='__main__':
    a=[x for x in sys.argv[1:] if x!='--open']
    if '--open' in sys.argv:
        for k,(n,w) in sorted(unknown(a).items()): print(n,k,w)
        sys.exit()
    bad=[x for d in a for x in wrong(d)];print('\n'.join(bad+[f'{len(bad)} calls that may not mean the same']));sys.exit(1 if bad else 0)
