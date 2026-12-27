"""budgets.py BLOOD_DIR RUST_DIR: the limits of `@budget` in the source, and the checks in the translation.

Blood checks a limit of a test, or of a function that tests call, while it runs. A limit without a check here counts as
"not checked", also when the test passes. Exit code 1 when a limit that has a check is missing."""
import sys,os,re,glob,collections
KIND={'max_heap_allocs':r'AllocBudget::new\(','max_steps':r'StepBudget::new\(|step_budget'}
def main(src,out):
    want=collections.Counter();tests=collections.Counter();have=collections.Counter();other=collections.Counter()
    fs=[src] if os.path.isfile(src) else glob.glob(src+'/**/*.blood',recursive=True)
    for f in fs:
        t=re.sub(r'(?m)//.*$','',open(f).read())
        for m in re.finditer(r'@budget\(([^)]*)\)',t):
            for k in re.findall(r'(max_\w+)\s*:',m[1]):
                (tests if f.endswith('_tests.blood') else want)[k]+=1
    for f in glob.glob(out+'/**/*.rs',recursive=True):
        t=re.sub(r'(?m)^\s*//.*$','',open(f).read())
        for k,p in KIND.items(): have[k]+=len(re.findall(p,t))
    bad=0
    print('limit | in tests | in other files | checks in Rust')
    for k in sorted({*want,*tests}):
        print(f'{k} | {tests[k]} | {want[k]} | {have[k] if k in KIND else "none"}');bad|=k in KIND and have[k]<tests[k]
    return bad
if __name__=='__main__': sys.exit(main(*sys.argv[1:3]))
