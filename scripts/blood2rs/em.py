"""em.py CASE..: prints what cases of tests/run become."""
import sys,os;sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)));sys.setrecursionlimit(20000)
import b2r,paths
def main():
    H=paths.HERE+'/tests/run'
    b2r.CONF=b2r.Conf('runcases',os.path.relpath(H+'/src',paths.PINNED),'runcases',{},skip=('main.blood',),shared={'TvRd.buf':'the case typed_views'})
    w=b2r.World()
    for f in sys.argv[1:]: e=b2r.Emit(w,f+'.blood');e.msgs=[];c=e.file_out();print(e.msgs);print(c[:c.index('pub fn case_')])
if __name__=='__main__': main()  # the workers of the parser import this file
