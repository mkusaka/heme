#!/usr/bin/env python3
"""Synthetic round-trip transport gate. Real parser, deliberately synthetic
semantic receipts, real Rust compilation, no claim of actual ValueBody solve.
"""
import copy,hashlib,json,subprocess,sys,tempfile
from pathlib import Path
native,rustc,parser=map(lambda x:Path(x).resolve(),sys.argv[1:4])
source="""namespace demo
@derive(Copy)
pub enum Kind { A, B }
pub fn is_a(k: Kind) -> bool { match k { Kind.A => true, Kind.B => false } }
"""
with tempfile.TemporaryDirectory(prefix='native-value-wire-') as td:
 p=Path(td);src=p/'value.blood';src.write_text(source);sy=p/'syntax.json';sy.write_bytes(subprocess.check_output([str(parser),str(src),'value.blood']));s=json.loads(sy.read_bytes());assert s['source_sha256']==hashlib.sha256(src.read_bytes()).hexdigest()
 d=next(x for x in s['declarations'] if x['name']=='is_a');who='demo.is_a';base=dict(file='value.blood',caller=who,body=who+'#cfg',kind='fn',start=d['start'],end=d['end'])
 rows=[]
 for e in s['expressions']:
  if d['start']<=e['start']<e['end']<=d['end'] and e['kind'] in ('path','lit','match'):
   ty='demo.Kind' if e['kind']=='path' else 'bool'
   rows.append(dict(file='value.blood',caller=who,body=who+'#cfg',start=e['start'],end=e['end'],phase='typed',kind='expression_value',status='exact',ty=ty))
 facts=dict(version=1,schema=2,compiler_sha='c3b7430d145ebedb7248e0b92a86780d14c8c211',source_file='value.blood',source_sha256=s['source_sha256'],expressions=rows,calls=[],checked_bodies=[dict(caller=who,loans=[],drops=[])],declarations=[dict(base,phase=phase) for phase in ('typed','checked')],value_checked_bodies=[who],access_body_kinds=[dict(file="value.blood",caller=who,body=who+"#cfg",id_hi=1,id_lo=2,kind="value",identity_match=True,facts_complete=True)]);fa=p/'facts.json'
 def run(name,f,success):
  fa.write_text(json.dumps(f));out=p/(name+'.rs');r=subprocess.run([str(native),str(src),str(sy),str(fa),str(out),who],text=True,capture_output=True);print(name,r.returncode,r.stderr);assert (r.returncode==0 and out.exists())==success
  if success:
   # The generated Rust remains untouched and is compiled as a library.
   subprocess.run([str(rustc),'--edition=2024','-O','--crate-type','lib',str(out),'-o',str(p/(name+'.rlib'))],check=True,capture_output=True)
  else:assert not out.exists()
 run('valid-additive-marker',facts,True);legacy=copy.deepcopy(facts);del legacy['value_checked_bodies'];del legacy['access_body_kinds'];run('legacy-common-body',legacy,True)
 duplicate=copy.deepcopy(facts);duplicate['access_body_kinds'].append(copy.deepcopy(duplicate['access_body_kinds'][0]));run('exact-duplicate-observation',duplicate,True)
 tests=[
  ('missing-observation-table',lambda v:v.pop('access_body_kinds')),
  ('missing-marker-table',lambda v:v.pop('value_checked_bodies')),
  ('complete-value-missing-marker',lambda v:v.update(value_checked_bodies=[])),
  ('wrong-access-kind',lambda v:v['access_body_kinds'][0].update(kind='solved_concrete')),
  ('incomplete-access-facts',lambda v:v['access_body_kinds'][0].update(facts_complete=False)),
  ('wrong-access-identity',lambda v:v['access_body_kinds'][0].update(identity_match=False)),
  ('duplicate-conflicting-identity',lambda v:v['access_body_kinds'].append(dict(v['access_body_kinds'][0],kind='solved_concrete'))),
  ('second-identity-same-caller',lambda v:v['access_body_kinds'].append(dict(v['access_body_kinds'][0],id_lo=3))),
  ('wrong-observation-file',lambda v:v['access_body_kinds'][0].update(file='other.blood')),
  ('contradictory-unavailable-observation',lambda v:v['access_body_kinds'][0].update(kind='access_unavailable')),
  ('duplicate-marker',lambda v:v.update(value_checked_bodies=[who,who])),
  ('marker-only-typed',lambda v:v.update(declarations=v['declarations'][:1])),
  ('mismatched-anchor',lambda v:v['declarations'][1].update(end=d['end']-1)),
  ('mismatched-file',lambda v:v['declarations'][1].update(file='other.blood')),
  ('missing-body',lambda v:v.update(checked_bodies=[])),
  ('duplicate-body',lambda v:v['checked_bodies'].append(copy.deepcopy(v['checked_bodies'][0]))),
  ('missing-loans',lambda v:v['checked_bodies'][0].pop('loans')),
 ]
 for name,change in tests:
  f=copy.deepcopy(facts);change(f);run(name,f,False)
 print('Synthetic additive marker: three valid routing cases and seventeen fail-closed transport controls; actual ValueBody export is tested separately.')
