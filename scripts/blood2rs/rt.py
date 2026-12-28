"""The translated part of heme-rt: `crates/heme-rt/src/made`, the functions of Blood's std that the tools use, and their tests.

    rt.py make            writes src/made of the crate again
    rt.py patch           after a change of the crate by hand: writes edits/heme-rt.patch
    rt.py check           translates, applies the patch, and compares with the crate: nothing may differ

What it takes besides Blood and the translator, all of it in this directory:
- `names/`: what the tools use of std, and what the rest of heme-rt uses (`rt-*.txt`). `only.txt`: what may join heme-rt because a test needs it.
- `rt/tests.txt`: the test files of std, in the order in which their parts stand in heme-rt. `rt/unread.txt`: those that are not read. `rt/skip.txt`: tests and helpers that are left out. `std-tests.tsv` has the reason for each.
- `rt/sources.patch`: test files that are changed before they are read, because a part of them belongs to what is left out.
- `edits/heme-rt.patch`: what is changed by hand afterwards."""
import difflib,glob,os,shutil,subprocess,sys,tempfile
import paths
HERE=os.path.dirname(os.path.abspath(__file__));CRATE=(os.environ.get('B2R_CRATES') or os.path.abspath(HERE+'/../../crates'))+'/heme-rt'
PATCH=HERE+'/edits/heme-rt.patch';NOTES=('missing.txt','names.txt','skip.txt')
DERIVED=('std/perf.blood','std/perf/stats.blood','std/perf/epoch_lock.blood')   # sources of std that derive `std.Json`
def files(d): return sorted(f for f in os.listdir(d) if f not in NOTES)
def translate(t):
    """Writes the translation to `t/heme-rt/src/made`, formatted."""
    rt=t+'/heme-rt';shutil.copytree(CRATE,rt,ignore=shutil.ignore_patterns('target','made'));os.makedirs(rt+'/src/made')
    sh=t+'/sources';fs=[l[6:].strip() for l in open(HERE+'/rt/sources.patch') if l.startswith('+++ b/')]
    for f in fs: os.makedirs(os.path.dirname(f'{sh}/{f}'),exist_ok=True);shutil.copy(paths.PINNED+f,f'{sh}/{f}');os.chmod(f'{sh}/{f}',0o644)
    subprocess.run(['patch','-s','-p1','--fuzz=0','-d',sh,'-i',HERE+'/rt/sources.patch'],check=True)
    import b2r,derive
    if not all(os.path.exists(f'{b2r.EXPANDED}/{f}') for f in DERIVED): derive.main(b2r.EXPANDED,list(DERIVED),True)
    unread,read=(open(HERE+f'/rt/{n}.txt').read().split() for n in('unread','tests'));there={os.path.relpath(f,paths.PINNED+'std') for f in glob.glob(paths.PINNED+'std/**/*_tests.blood',recursive=True)}
    if there!={*unread,*read}: sys.exit('neither in rt/tests.txt nor in rt/unread.txt, or not there: '+' '.join(there^{*unread,*read}))
    tests=['t='+f for f in read]
    # A changed copy of a source is made here from the patch, so it does not come from outside.
    env=dict(os.environ,SHADOW=sh,SKIPFILE=HERE+'/rt/skip.txt',ONLY=HERE+'/only.txt',B2R_MADE=sh)
    r=subprocess.run([sys.executable,HERE+'/genrt.py',rt,*sorted(glob.glob(HERE+'/names/*.txt')),*tests],env=env,capture_output=True,text=True,stdin=subprocess.DEVNULL)
    if r.returncode or 'Traceback' in r.stdout+r.stderr: sys.exit(r.stdout[-3000:]+r.stderr[-3000:])
    more=set(open(rt+'/src/made/skip.txt').read().split('\n'))-{''};known=set(open(HERE+'/rt/skip.txt').read().split())
    new=sorted({l.split('\t')[0] for l in more}-known)
    if new: print(len(new),'that rt/skip.txt does not have were left out:',*new[:20],sep='\n  ')
    m=rt+'/src/made'
    for _ in range(3):   # once is not always enough
        x=[f'{m}/{f}' for f in files(m) if f.endswith('.rs')]
        for i in range(0,len(x),40): subprocess.run(['rustfmt','--edition','2024','--config','skip_children=true',*x[i:i+40]],capture_output=True)
    return m
def diff(a,b,n):
    o=[]
    for f in sorted({*files(a),*files(b)}):
        x,y=(open(f'{d}/{f}').read().splitlines(True) if os.path.exists(f'{d}/{f}') else [] for d in(a,b))
        o+=difflib.unified_diff(x,y,'a/'+f,'b/'+f,n=n)
    return o
def main():
    what=sys.argv[1]
    with tempfile.TemporaryDirectory() as t:
        m=translate(t);c=CRATE+'/src/made'
        if what=='patch':
            o=diff(m,c,2);open(PATCH,'w').write(''.join(o));print(sum(l[0] in '+-' and l[:3] not in('+++','---') for l in o),'lines are changed by hand');return
        if os.path.exists(PATCH) and os.path.getsize(PATCH): subprocess.run(['patch','-s','-p1','--fuzz=0','-d',m,'-i',PATCH],check=True)
        if what=='make': shutil.rmtree(c);shutil.copytree(m,c,ignore=shutil.ignore_patterns(*NOTES));print(len(files(c)),'files');return
        o=diff(m,c,0);sys.stdout.writelines(o[:60]);n=sum(l[0] in '+-' and l[:3] not in('+++','---') for l in o);print(f'{len(files(c))} files, {n} lines differ');sys.exit(n>0)
if __name__=='__main__': main()
