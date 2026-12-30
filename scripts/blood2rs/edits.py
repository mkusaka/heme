"""What is changed by hand in the translated crates, as patches in `edits/`.

    edits.py make NAME.. [GEN]    translates (or takes GEN/NAME) and writes edits/NAME.patch: from the translation to what the crate has
    edits.py apply NAME DIR       changes the translation in DIR
    edits.py check [NAME..] [GEN] translates, applies, and compares with the crates: nothing may differ. Names the files that no package wrote.

`apply` fails when a patch does not fit; then the source of Blood or a rule has changed at that place, and somebody has to look."""
import difflib,os,re,shutil,subprocess,sys,tempfile
HERE=os.path.dirname(os.path.abspath(__file__));CRATES=os.environ.get('B2R_CRATES') or os.path.abspath(HERE+'/../../crates')
# package -> its directory in crates, and whether rustfmt has formatted it there
AT={'regex':'heme-regex/src','cli':'heme-cli/src','walk':'heme-walk/src','git':'heme-git/src/git','gitindex':'heme-git/src/gitindex','deflate':'heme-compress/src/deflate','gzip':'heme-compress/src/gzip',
 'zstd':'heme-compress/src/zstd','hfd':'heme-fd/src','hsd':'heme-sd/src','hwc':'heme-wc/src','hhash':'heme-hash/src','hloc':'heme-loc/src','diff':'heme-diff-lib/src','hdiff':'heme-diff/src','toml':'heme-toml-lib/src',
 'htoml':'heme-toml/src','fuzzy':'heme-fuzzy/src','hfzf':'heme-fzf/src','hjq':'heme-jq/src','binfmt':'heme-binfmt/src','hbench':'heme-bench/src','hsqlite':'heme-sqlite/src','tokens':'heme-ui-tokens/src',
 'doc':'heme-ui-doc/src','terminal':'heme-terminal/src','tui':'heme-tui/src','hdu':'heme-du/src','hpm':'heme-pm/src','csv':'heme-csv-lib/src','hcsv':'heme-csv/src','hsort':'heme-sort/src','hawk':'heme-awk/src',
 'hsed':'heme-sed/src','ansi':'heme-ansi/src','html':'heme-html/src','md':'heme-markdown/src','hmd':'heme-md/src','hbat':'heme-bat/src','hgrep':'heme-grep/src'}
INSIDE={'git','gitindex','deflate','gzip','zstd'}   # packages that are modules of a crate
FORMATTED={'deflate','gzip','zstd','git','gitindex','cli','hwc','hhash','hloc','diff','hdiff','toml','htoml','fuzzy','hfzf','hjq'}
def files(d): return sorted(os.path.relpath(os.path.join(a,f),d) for a,_,fs in os.walk(d) for f in fs if f.endswith('.rs') and f!='mods.rs')
def settle(name,d):
    """What happens to every file of some packages on the way into the crate."""
    if name=='cli': os.rename(d+'/lib.rs',d+'/interface.rs')   # `lib.rs` is the head of the crate
    for f in files(d):
        p=os.path.join(d,f);s=open(p).read()
        if name in INSIDE: s=re.sub(r'(?m)^use crate::\*;',r'use super::*;',s);s=re.sub(r'(?m)^use crate::tests_',r'use super::tests_',s)
        open(p,'w').write(s)
        for _ in range(3 if name in FORMATTED else 0): subprocess.run(['rustfmt','--edition','2024','--config','skip_children=true',p],check=True,capture_output=True)   # once is not always enough
def make(name,gen):
    with tempfile.TemporaryDirectory() as t:
        d=t+'/g'
        if gen: shutil.copytree(f'{gen}/{name}',d)
        else: subprocess.run([sys.executable,HERE+'/gen.py',name,d],check=True,stdout=subprocess.DEVNULL)
        settle(name,d);o=[];n=[0,0];c=f'{CRATES}/{AT[name]}'
        for f in files(d):
            if not os.path.exists(f'{c}/{f}'): print(f'{name}: {f} is not in the crate');continue
            a,b=(open(x+'/'+f).read().splitlines(True) for x in(d,c));u=list(difflib.unified_diff(a,b,'a/'+f,'b/'+f,n=2))
            o+=u;n['tests/' in f]+=sum(l[0] in '+-' and l[:3] not in('+++','---') for l in u)
        p=f'{HERE}/edits/{name}.patch';os.makedirs(HERE+'/edits',exist_ok=True)
        if o: open(p,'w').write(''.join(o))
        elif os.path.exists(p): os.remove(p)
        print(f'{name}: {n[0]} lines of code, {n[1]} of tests')
def patch(name,d):
    settle(name,d);p=f'{HERE}/edits/{name}.patch'
    if os.path.exists(p): subprocess.run(['patch','-s','-f','-p1','--fuzz=0','-d',d,'-i',p],check=True)
def check(names,gen):
    bad=0;made=set()
    for name in names:
        with tempfile.TemporaryDirectory() as t:
            d=t+'/g'
            if gen: shutil.copytree(f'{gen}/{name}',d)
            else: subprocess.run([sys.executable,HERE+'/gen.py',name,d],check=True,stdout=subprocess.DEVNULL)
            messages=os.path.join(d,'messages.txt')
            if os.path.isfile(messages) and os.path.getsize(messages):
                print(f'{name}: translator diagnostics; checking patched output only',file=sys.stderr)
            patch(name,d);c=f'{CRATES}/{AT[name]}'
            for f in files(d):
                a=open(f'{d}/{f}').read().splitlines();b=open(f'{c}/{f}').read().splitlines() if os.path.exists(f'{c}/{f}') else []
                n=sum(l[0] in '+-' and l[:3] not in('+++','---') for l in difflib.unified_diff(a,b));made.add(os.path.normpath(f'{AT[name]}/{f}'))
                if n: bad+=n;print(f'{name}: {f}: {n} lines differ')
            print(f'{name}: {len(files(d))} files')
    left=sorted({f'{AT[n].split("/")[0]}/src/{f}' for n in names for f in files(f'{CRATES}/{AT[n].split("/")[0]}/src')}-made)
    print('not from a package:',' '.join(left));print(f'{len(names)} packages, {bad} lines differ');return bad
def main():
    if sys.argv[1] in('make','check'):
        a=sys.argv[2:];gen=a.pop() if a and os.path.isdir(a[-1]) and a[-1] not in AT else None
        if sys.argv[1]=='check': sys.exit(check(a or list(AT),gen)>0)
        for x in a or AT: make(x,gen)
    else:
        patch(*sys.argv[2:4])
if __name__=='__main__': main()
