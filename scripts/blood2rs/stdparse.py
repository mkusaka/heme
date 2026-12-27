import sys,os,re,collections
sys.path.insert(0,'.');import b2r;from b2r import *
from multiprocessing import Pool
if __name__=='__main__':
    fs=sources('std',False);c=os.path.join(HERE,'cache')
    jobs=[(f,False,os.path.join(c,os.path.relpath(f,ROOT).replace('/','+')+'.pkl'),max(os.path.getmtime(f),os.path.getmtime('bparse.py'))) for f in fs]
    with Pool(b2r.JOBS) as p: p.map(b2r._parse1,jobs,chunksize=2)
    n=0
    for a in jobs:
        v=pickle.load(open(a[2],'rb'))
        if isinstance(v,str):
            n+=1;l=re.search(r'line (\d+)',v);src=open(a[0]).read().split('\n')[int(l[1])-1].strip()[:90] if l else ''
            print(os.path.relpath(a[0],ROOT),v[:60],'|',src)
    print(n,'of',len(jobs))
