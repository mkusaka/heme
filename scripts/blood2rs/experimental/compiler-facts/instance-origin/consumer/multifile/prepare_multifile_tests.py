#!/usr/bin/env python3
"""Prepare unedited generated Rust + source-derived same-input tests.

Seven original-source snapshots are small fixed outputs of independently scoped
original Switchblade v0.1.25 conversion. This script never translates the
original program or substitutes its runtime. Appends synthetic tests for the six original probe outputs and the separate
transient fallible-view fixture; preserves the five
source-authored onboarding tests and the separate synthetic checked-loan
fixture as generated (no extra test body).
"""
import argparse,hashlib,json,stat
from pathlib import Path
HERE=Path(__file__).resolve(strict=True).parent
PINS={
 'proof_card.generated.rs':'a5f071aaf3e3f26a1be6c93b61dcf911b607243dee3f756cc5b25da1fb93b5c5',
 'parse_mode_arg.generated.rs':'e72d4c330a6d0aad39853932c2f09658b65703baee0bd242c73c88229058dab5',
 'proof-card-cases.json':'059f78bf90c18d5648c12b5755b15993fbe752e5befcd245ab81b5ca44b52035',
 'view-mode-cases.json':'b67aff2897bfe393c3a0b5a43526f103d532d87de0b56911080c54dad35126ca',
 'startup_wants_cmd_space.generated.rs':'356e8fc786c7c3ef6fa1d276c04617e3cd8a115c0d21b68710832b95c2708167',
 'startup-cases.json':'d2301fbb78009b3150065bf9fd064ede89c750999847bc70aedc2b823d10d1aa',
 'glass_preset.generated.rs':'bacd2e629c3d771cbd9197400d8f18222c2e52ad9862699ed082ed4fda4a050c',
 'accent_preset.generated.rs':'0717d2270c6b92952a08bd00073ac721f94151dc5de58da1a3081033e080ca81',
 'glass-preset-cases.json':'3d5c35b6486e8cbdc2b080351629cccb7c5bda8a980df8dfe09a90370053a246',
 'accent-preset-cases.json':'9546c48790bcf9580878ddc63401e6d89b1188f7fc037a5d0252626ae2a7909c',
 'cli_usage.generated.rs':'ea99be3f18ceb9eef5dfcecd0218448198710a38d53539ba70a75121d3edce4f',
 'cli-usage-expected.txt':'9da18b654f72f256528eae6b431e51cdae66f397510a6453d882b8050af29b47',
 'onboarding_authored.generated.rs':'3eb5e6be27585776a6df474df9a7f7417d66bd1036957177f385ca0e54b7426d',
 'onboarding-cases.json':'8dc8b7b302870535938d324fad38c3bfb0f404bd44950aee6d5ef230cf716042',
 'local_text_loan_authored.generated.rs':'69bca5f69fad04475a0276f723f0efe306d743dd2ba85b00f70c6aabb6378dd8',
 'transient_parse_next.generated.rs':'6aeb7b00751ad1630f09a420a1dd1d03cfc79de5d351c3d38876b5714b9f5364',
 'transient-fallible-view/fixture/rust-oracle-suffix-r2.rs':'623c573ce1b2f88640d59d0f20f7bdf29b9983809e3ac09ff3586d2e4e09747c',
}
SAMPLES=('proof_card','parse_mode_arg','startup_wants_cmd_space','glass_preset','accent_preset','cli_usage','onboarding_authored','local_text_loan_authored','transient_parse_next')
def expected_tests(name): return 5 if name=='onboarding_authored' else 2 if name in ('glass_preset','accent_preset') else 1
def need(ok,msg):
 if not ok:raise ValueError(msg)
def sha(b):return hashlib.sha256(b).hexdigest()
def read(p):
 need(stat.S_ISREG(p.lstat().st_mode),'not exact regular input: '+str(p));return p.read_bytes()
def pinned(name):
 b=read(HERE/name);need(sha(b)==PINS[name],'pinned fixture changed: '+name);return b
def q(x):
 # These cases use valid literals (no arbitrary control-code escaping).
 need(isinstance(x,str) and all(ord(c)>=32 or c in '\t\n\r' for c in x),'unreviewed literal')
 return json.dumps(x,ensure_ascii=False)
def card_cases():
 d=json.loads(pinned('proof-card-cases.json'));need(set(d)=={'positive','negative'} and len(d['positive'])==2 and len(d['negative'])==14,'case shape')
 return d
def view_cases():
 d=json.loads(pinned('view-mode-cases.json'));need(set(d)=={'original_aliases','case_and_ascii_trim','negative'},'case shape')
 a=d['original_aliases'];e=d['case_and_ascii_trim'];n=d['negative']
 need(len(a)==90 and len(set(a.values()))==30 and len(e)==8 and len(n)==12 and not(set(a)&set(e)|set(a)&set(n)|set(e)&set(n)),'exact alias/negative count')
 return a|e,n
def startup_cases():
 d=json.loads(pinned('startup-cases.json'));need(d['all_fields_explicit'] is True and d['spotlight_active']==[False,True] and len(d['cases'])==9,'explicit startup case shape')
 variants={'Auto':(set(),'pref',True),'CmdSpace':(set(),'yes',True),'OptSpace':(set(),'no',False),
           'CtrlSpace':(set(),'no',False),'Copilot':(set(),'no',False),'DoubleTap':({'mods'},'no',False),'Custom':({'mac_keycode','mods','key_ascii'},'no',False)}
 rows=[]
 for v in d['cases']:
  fields,kind,when=variants[v['variant']]
  need(set(v['fields'])==fields and v['cli_kind']==kind and v['pref_when_inactive'] is when
       and all(type(x) is int and 0<=x<=4294967295 for x in v['fields'].values()),'actual explicit scalar constructor case')
  value='SummonHotkey::'+v['variant']
  if fields:value+=' { '+', '.join(f'{k}: {x}u32' for k,x in sorted(v['fields'].items()))+' }'
  rows.append((value,kind,when))
 return rows
def preset_quote(value):
 # Exact source-derived corpus allows form feed as an ASCII trim byte.
 # Rust does not accept JSON's \f escape; use the same byte explicitly.
 need(isinstance(value,str) and all(ord(x)>=32 or x in '\t\n\r\f' for x in value)
      and '\\' not in value and '"' not in value,'unreviewed preset literal')
 return json.dumps(value,ensure_ascii=False).replace('\\f','\\x0c')
def preset_cases(name):
 d=json.loads(pinned(name+'-preset-cases.json'));a=d['original_aliases'];e=d['case_and_ascii_trim'];n=d['negative']
 need(not(set(a)&set(e)|set(a)&set(n)|set(e)&set(n)) and len(set(n))==len(n),'distinct preset cases')
 if name=='glass':
  ids=d['preset_ids'];need(len(a)==29 and len(e)==65 and len(n)==16 and len(ids)==12 and set(ids.values())==set(range(12))
        and set(a.values())|set(e.values())<=set(ids) and d['assertions']==122,'exact glass cases')
 else:
  ix=d['direct_from_ix'];names=d['direct_names'];need(len(a)==5 and len(e)==15 and len(n)==15 and len(ix)==8 and len(names)==4
        and set(a.values())|set(e.values())|set(ix.values())<=set(names) and all(str(int(k))==k and 0<=int(k)<=18446744073709551615 for k in ix)
        and d['assertions']==47,'exact accent cases')
 return d
def rust_harness(name):
 if name=='transient_parse_next':
  # Synthetic same-rule fixture: only parse_next is generated. The separate
  # authored oracle tests both actual runtime errors and the same 25 inputs,
  # and explicitly repeats the fixed original main input condition.
  raw=pinned('transient_parse_next.generated.rs')
  suffix=pinned('transient-fallible-view/fixture/rust-oracle-suffix-r2.rs')
  need(sha(raw+suffix)=='6d2f2590e3d615656966a71c6226fc65dd99dd6abcd67f68bab1d38e64f54242'
       and suffix.count(b'#[test]')==1 and b'const CASES: [Case; 25]' in suffix,
       'exact generated transient prefix and separate same-case oracle')
  return suffix,25
 if name=='cli_usage':
  # The expected bytes are the separately checked original source token
  # interior, not a value computed from the generated Rust.
  raw=pinned('cli-usage-expected.txt')
  need(len(raw)==8022 and len(raw.decode('utf-8'))==8017,'exact original constant byte and scalar lengths')
  code='\n#[test]\nfn source_case_cli_usage_bytes(){\nlet expected: &[u8] = &[\n'
  code+='\n'.join(','.join(str(v) for v in raw[i:i+32])+',' for i in range(0,len(raw),32))
  code+='\n];\nassert_eq!(CLI_USAGE.as_bytes(), expected);\n}\n'
  return code.encode(),1
 if name=='local_text_loan_authored':
  # Separate synthetic checked-loan rule fixture; exact source-authored
  # test already emitted. It is not an additional original CLI cohort.
  raw=pinned('local_text_loan_authored.generated.rs').decode('utf-8')
  need(raw.count('#[test]')==1 and raw.count('"Blood assertion"')==1
       and '#[doc = "app.local indexed text is borrowed until explicit clone and can return owned data"]' in raw
       and 'let mut held: &str' in raw and 'owned: String::from(&*(held))' in raw
       and 'assert!(main(), "Blood assertion")' in raw,'exact generated checked-loan authored fixture')
  return b'',1
 if name=='onboarding_authored':
  # This snapshot already contains the five source-authored comparison
  # tests. Do not append a Rust-authored default constructor or test.
  import re
  generated=pinned('onboarding_authored.generated.rs').decode('utf-8')
  cases=json.loads(pinned('onboarding-cases.json'))
  titles={'switchblade.'+x for x in cases['authored_test_names']}
  rows=re.findall(r'#\[test\]\s*#\[doc = ("(?:[^"\\]|\\.)*")\]\s*fn (b2r_test_\d+)\(',generated)
  need(len(rows)==5 and len({n for _,n in rows})==5 and {json.loads(t) for t,_ in rows}==titles
       and len(titles)==5 and cases['assertion_count']==265 and cases['actual_default_DAG_count']==53
       and generated.count('"Blood assertion"')==265,'exact generated source-authored tests')
  return b'',265
 if name in ('glass_preset','accent_preset'):
  tag=name.removesuffix('_preset');d=preset_cases(tag)
  enum='GlassPreset' if tag=='glass' else 'AccentPreset'
  good=d['original_aliases']|d['case_and_ascii_trim'];bad=d['negative']
  s='\n#[test]\nfn source_case_'+tag+'_parser(){\n'
  for val,v in good.items():
   need(v.isidentifier(),'exact preset variant')
   s+=f'assert!({tag}_preset_from_cli({preset_quote(val)}) == Some({enum}::{v}));\n'
  for val in bad:s+=f'assert!({tag}_preset_from_cli({preset_quote(val)}) == None);\n'
  s+='}\n\n#[test]\nfn source_case_'+tag+'_helpers(){\n'
  if tag=='glass':
   for v,i in d['preset_ids'].items():
    need(v.isidentifier(),'exact variant')
    s+=f'assert_eq!(glass_preset_id(GlassPreset::{v}),{i}u64);\n'
  else:
   for i,v in d['direct_from_ix'].items():
    need(v.isidentifier(),'exact variant')
    s+=f'assert!(AccentPreset__from_ix({i}u64) == AccentPreset::{v});\n'
   for v,n in d['direct_names'].items():
    need(v.isidentifier(),'exact variant')
    s+=f'assert_eq!(AccentPreset__name(AccentPreset::{v}),{preset_quote(n)});\n'
  return (s+'}\n').encode(),d['assertions']
 if name=='startup_wants_cmd_space':
  rows=startup_cases();s='\n#[test]\nfn source_case_startup_hotkey(){\n'
  # All field values are explicit: this does not test or claim conversion
  # of omitted enum constructor defaults.
  for pref,_,when in rows:
   for active in (False,True):
    arg=str(active).lower();expected=str(when and not active).lower()
    s+=f'assert_eq!(resolve_summon_hotkey({pref},{arg}),{expected});\n'
    for cli,kind,_ in rows:
     want=kind=='yes' or kind=='pref' and when and not active
     s+=f'assert_eq!(startup_wants_cmd_space({cli},{pref},{arg}),{str(want).lower()});\n'
  return (s+'}\n').encode(),180
 if name=='proof_card':
  d=card_cases(); s='\n#[test]\nfn source_case_cards(){\n'
  for val,(copied,emoji,win) in d['positive'].items():
   s+='assert!(matches!(proof_card('+q(val)+'), PanelCard::AxPrimer { copied, emoji: '+str(emoji).lower()+', window_mgmt: '+str(win).lower()+' } if copied == '+q(copied)+'));\n'
  for val in d['negative']:s+='assert!(matches!(proof_card('+q(val)+'), PanelCard::None));\n'
  return (s+'}\n').encode(),16
 good,bad=view_cases();s='\n#[test]\nfn source_case_modes(){\n'
 for val,variant in good.items():
  need(variant.isidentifier(),'invalid reviewed enum variant')
  a=q(val);s+=f'assert!(parse_mode_arg({a}) == ViewMode::{variant});\nassert!(ViewMode__parse({a}) == Some(ViewMode::{variant}));\n'
 for val in bad:
  a=q(val);s+=f'assert!(parse_mode_arg({a}) == ViewMode::Root);\nassert!(ViewMode__parse({a}) == None);\n'
 return (s+'}\n').encode(),len(good)+len(bad)
def blood_test_source():
 d=card_cases();s='namespace switchblade\n\ntest "origin multi-file proof card exact inputs" {\n'
 for val,(copied,emoji,win) in d['positive'].items():
  s+=f'    assert proof_card({q(val)}) is PanelCard.AxPrimer {{ copied: {q(copied)}, emoji: {str(emoji).lower()}, window_mgmt: {str(win).lower()} }}\n'
 for v in d['negative']:s+=f'    assert proof_card({q(v)}) is PanelCard.None\n'
 good,bad=view_cases();s+='}\n\ntest "origin multi-file view mode exact inputs" {\n'
 for val,variant in good.items():
  a=q(val);s+=f'    assert parse_mode_arg({a}) == ViewMode.{variant}\n    assert ViewMode.parse({a}) == Option<ViewMode>.Some(ViewMode.{variant})\n'
 for val in bad:
  a=q(val);s+=f'    assert parse_mode_arg({a}) == ViewMode.Root\n    assert ViewMode.parse({a}) is .None\n'
 return (s+'}\n').encode()
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--out',required=True);a=p.parse_args()
 out=Path(a.out)
 need(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and not out.exists() and not out.is_symlink() and not out.is_relative_to(HERE),'fresh separate canonical output')
 result={};pending={}
 for name in SAMPLES:
  raw=pinned(name+'.generated.rs');h,n=rust_harness(name)
  result[name]={'generated_sha256':sha(raw),'test_crate_sha256':sha(raw+h),'input_count':n,'assertions':101 if name=='transient_parse_next' else 2*n if name=='parse_mode_arg' else n}
  pending[name+'-test.rs']=raw+h
 out.mkdir(mode=0o700)
 for n,b in pending.items():
  with (out/n).open('xb') as f:f.write(b)
 with (out/'manifest.json').open('x') as f:json.dump(result,f,sort_keys=True,indent=2);f.write('\n')
 print(json.dumps(result,sort_keys=True))
if __name__=='__main__':main()
