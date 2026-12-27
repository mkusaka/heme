"""lints.py TREE OUT: the lints that may never be hidden, with every `allow` of them taken out, on TREE/{heme-rt,regex,hsed}, for two systems.
Prints each place. A file with a planted case of each lint shows first that the check can find them."""
import os,re,sys,json,shutil,subprocess,collections
T,O=map(os.path.abspath,sys.argv[1:3]);L=['unconditional_recursion','unreachable_code','unused_must_use','overflowing_literals','arithmetic_overflow','unused_assignments','unused_comparisons']
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)));import paths;CARGO=paths.CARGO
shutil.rmtree(O,ignore_errors=True);os.makedirs(O);n=0
for d in('heme-rt','regex','hsed'): shutil.copytree(f'{T}/{d}',f'{O}/{d}',ignore=shutil.ignore_patterns('target'))
for a,_,fs in os.walk(O):
    for f in fs:
        if not f.endswith('.rs'): continue
        p=os.path.join(a,f);os.chmod(p,0o644);s=open(p).read()
        def f_(m):
            t=re.sub(r'(?<![\w:])(?:'+'|'.join(L)+r')\b,?\s*','',m[0]);return t
        u=re.sub(r'#!?\[(?:allow|expect|deny)\([^\]]*\)\]',f_,s);u=re.sub(r'#(!?)\[(?:allow|expect|deny)\(\s*(?:reason = "[^"]*")?\s*\)\]',r'',u)
        if u!=s: n+=1;open(p,'w').write(u)
os.makedirs(O+'/planted/src');open(O+'/planted/Cargo.toml','w').write('[package]\nname="planted"\nversion="0.1.0"\nedition="2024"\n[workspace]\n')
open(O+'/planted/src/lib.rs','w').write('''pub fn a(n: u32) -> u32 { a(n + 1) }
pub fn b() -> u32 { return 1; #[allow(clippy::all)] { 2 } }
pub fn c() { d(); }
#[must_use] pub fn d() -> u32 { 1 }
#[warn(overflowing_literals)] pub fn e() -> u8 { 256 }
#[warn(arithmetic_overflow)] pub fn f() -> u8 { 255u8 + 1 }
pub fn g() -> u32 { let mut x = 1; x = 2; x }
pub fn h(x: u64) -> bool { x >= 0 }
''')
print(n,'files had an allow or a deny of these taken out');found=[]
env=dict(os.environ)
for d in('planted','heme-rt','regex','hsed'):
    for t in('aarch64-apple-darwin','x86_64-unknown-linux-gnu'):
        q=subprocess.run([*CARGO,'check','--all-targets','--target',t,'--message-format','json'],cwd=f'{O}/{d}',env=env,capture_output=True,text=True);c=collections.Counter();e=0;seen=set();text=q.stdout
        # `arithmetic_overflow` is only found where code is made. A library needs no linker for that, so x86-64 can be looked at too.
        for prof in([],['--profile','test']):
            z=subprocess.run([*CARGO,'cargo','rustc','--lib','--target',t,'--message-format','json',*prof,'--','--emit=mir'],cwd=f'{O}/{d}',env=dict(env,PRI='0'),capture_output=True,text=True);text+='\n'+z.stdout
            if z.returncode and '"arithmetic_overflow"' not in z.stdout: e+=1;q.stderr+=z.stderr
        for l in text.split('\n'):
            if not l.startswith('{'): continue
            m=json.loads(l)
            if m.get('reason')!='compiler-message': continue
            g=m['message'];k=(g.get('code') or {}).get('code')
            e+=g['level']=='error' and k not in L
            for s in g['spans']:
                if k in L and s['is_primary'] and (k,s['file_name'],s['line_start'],s['column_start']) not in seen: seen.add((k,s['file_name'],s['line_start'],s['column_start']));c[k]+=1;found.append((d,t.split('-')[0],k,s['file_name'],s['line_start'],s['text'][0]['text'].strip()[:150] if s['text'] else ''))
        print(d,t.split('-')[0],'errors',e,'exit',q.returncode,{k:c[k] for k in L},flush=True)
        if e: print(q.stderr[-800:])
        if d=='planted' and any(not c[k] for k in L): sys.exit('the check does not find what was planted: '+str([k for k in L if not c[k]]))
for f in found:
    if f[0]!='planted': print(*f)
