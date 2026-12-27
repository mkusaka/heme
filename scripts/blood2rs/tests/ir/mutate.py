"""mutate.py: does check.py see planted errors? Works on a copy of the translated pkg/regex (fresh/), one build for all of them."""
import re,subprocess,shutil,os,sys
T=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,os.path.dirname(os.path.dirname(T)));import paths;D=paths.WORK+'/mut'; shutil.rmtree(D,ignore_errors=True); shutil.copytree(T+'/fresh',D)
def body(p,fn):
    s=open(p).read(); i=re.search(r'fn '+fn+r'\b',s).start(); j=s.find('\npub fn ',i+1); return s,i,(j if j>0 else len(s))
def m(f,fn,a,b):
    p=f'{D}/src/{f}'; s,i,j=body(p,fn); t=s[i:j]; assert re.search(a,t),(fn,a,t[:600]); open(p,'w').write(s[:i]+re.sub(a,b,t,count=1)+s[j:])
M=[('pattern.rs','pat_sig_words',r'atoms \+ 63',r'atoms.wrapping_add(63)','MODE'),
   ('pcre/parse.rs','pcre_validate_refs',r'idx as u32',r'idx as u16 as u32','WIDTH'),
   ('regex.rs','check_input',r'node_over\(n\)',r'String::new()','CALLS'),
   ('teddy/extract.rs','teddy_walk',r'depth > PAT_DEPTH',r'(depth as i64) > PAT_DEPTH as i64','WIDTH'),
   ('prefilter.rs','inner_ready',r'pf_scan_byte\(',r'pf_scan_other(','CALLS'),
   ('regex.rs','check_input',r'root >= nodes',r'root > nodes','LIMIT'),
   ('prefilter/extract.rs','max_add',r'pat_saturating_add\(a, b\)',r'pat_saturating_add(b, a)','ARGS'),
   ('pattern.rs','pat_page_hash',r'page \+ 1\)',r'page + 2)','CONST'),
   ]
for f in('aho.rs','teddy.rs','pattern.rs','pike/vm.rs'):   # a wrapping addition that becomes checked
    x=open(D+'/src/'+f).read(); z=re.search(r'\b(\w+)\.wrapping_add\((\w+)\)',x)
    if z: M.append((f,re.findall(r'\nfn (\w+)|pub fn (\w+)',x[:z.start()])[-1][1],r'\b(\w+)\.wrapping_add\((\w+)\)',r'(\1 + \2)','MODE')); break
assert len(M)==9
for f,fn,a,b,_ in M:
    if a and os.path.exists(f'{D}/src/{f}'): m(f,fn,a,b)
s=open(D+'/src/prefilter.rs').read(); k=re.search(r'pub fn pf_scan_byte\b',s).start(); e=s.index('\npub fn ',k)+1; e=s.rindex('}\n',k,e)+2; open(D+'/src/prefilter.rs','w').write(s[:e]+s[k:e].replace('pf_scan_byte','pf_scan_other',1)+s[e:])
r=subprocess.run(['cargo','rustc','--lib','--profile','dev','--','--emit=mir','-Copt-level=0','-Coverflow-checks=on'],cwd=D,env={**os.environ,'CARGO_TARGET_DIR':D+'/target','CARGO_BUILD_JOBS':'2'},capture_output=True,text=True)
if r.returncode: sys.exit('\n'.join(l for l in r.stderr.split('\n') if l.startswith('error')))
mir=subprocess.run(['find',D+'/target','-name','heme_regex*.mir'],capture_output=True,text=True).stdout.split()[0]
o=subprocess.run([sys.executable,T+'/check.py','regex',T+'/cap/regex',mir,D,'-k.'],capture_output=True,text=True).stdout; ok=True
for f,fn,a,b,kind in M:
    if not a: continue
    z=re.search(r'\.'+fn+r'    .*\n((?:    .*\n)+)',o); hit=bool(z and re.search(r'^    '+kind,z[1],re.M)); ok&=hit; print('found ' if hit else 'MISSED',kind,fn)
shutil.rmtree(D); sys.exit(not ok)
