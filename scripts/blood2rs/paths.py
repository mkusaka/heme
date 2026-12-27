"""Where Blood is. `BLOOD_DIR` names a directory as `scripts/build-blood.sh DIR` makes it (src, toolchain, bin). Without it, the `.blood` of the repository
around this file. What the scripts write goes to `WORK`, a directory outside of the repository (`B2R_WORK`)."""
import os,re,sys,tempfile
HERE=re.sub('^/private/tmp/','/tmp/',os.path.dirname(os.path.abspath(__file__)))
def find():
    d=os.environ.get('BLOOD_DIR')
    if d: return os.path.abspath(d)
    d=HERE
    while d!='/':
        if os.path.isdir(d+'/pinned/std'): return d   # the same with another name for the sources
        if os.path.isdir(d+'/.blood/src/std'): return d+'/.blood'
        d=os.path.dirname(d)
    return HERE+'/.blood'
BLOOD=find()
PINNED=(BLOOD+'/pinned' if os.path.isdir(BLOOD+'/pinned') else BLOOD+'/src')+'/'
TOOLCHAIN=BLOOD+'/toolchain/blood';BIN=BLOOD+'/bin'
WORK=os.environ.get('B2R_WORK') or os.path.join(tempfile.gettempdir(),'blood2rs')
CACHE=os.environ.get('B2R_CACHE') or WORK+'/cache'
CARGO=(os.environ.get('B2R_CARGO') or 'cargo').split()   # a program in front of it can wait for a free place
def sources():
    if not os.path.isdir(PINNED+'std'): sys.exit(f'{PINNED} has no sources of Blood: run scripts/build-blood.sh, or set BLOOD_DIR')
if __name__=='__main__': print({'sources':PINNED,'toolchain':TOOLCHAIN,'bin':BIN,'work':WORK,'cache':CACHE}[sys.argv[1]])
