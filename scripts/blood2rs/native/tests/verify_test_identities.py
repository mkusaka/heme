#!/usr/bin/env python3
"""Verify test identity continuity from actual compiler reports through Rust output.

This verifies receipts, not a semantic proof. No source rewriting or Rust
generation occurs here. Relies on trusted compiler/parser report provenance.
"""
import hashlib,json,re,sys
from pathlib import Path
if len(sys.argv) not in (6,7):
    raise SystemExit('usage: verify_test_identities.py MANIFEST GENERATED_RS RUST_TEST_LIST RUST_TEST_LOG OUTPUT_JSON [ORIGINAL_BLOOD_TEST_LIST]')
manifest,generated,listing,log,out=map(Path,sys.argv[1:6])
sha=lambda data: hashlib.sha256(data).hexdigest()
m=json.loads(manifest.read_bytes()); result=[]; originals={}
for row in m['files']:
    src=Path(row['source']).read_bytes()
    y=Path(row['syntax']).read_bytes()
    f=Path(row['facts']).read_bytes()
    assert sha(y)==row['syntax_sha256'] and sha(f)==row['facts_sha256']
    syntax,facts=json.loads(y),json.loads(f)
    file=row['relative'];assert syntax['file']==facts['source_file']==file
    assert sha(src)==syntax['source_sha256']==facts['source_sha256']
    for d in syntax['declarations']:
        if d['kind']!='test':continue
        name=d.get('canonical') or '.'.join(filter(None,[d['ns'],d['name']]))
        assert name not in originals
        assert any(a['caller']==name and a['kind']=='test' and a['phase']=='checked'
                   and a['file']==file and a['start']<=d['start'] and a['end']==d['end']
                   for a in facts['declarations'])
        assert sum(b['caller']==name for b in facts['checked_bodies'])==1
        originals[name]={'test_title':d['name'],'source_file':file,
                         'checked_source_sha256':sha(src),
                         'source_span_utf8':[d['start'],d['end']],
                         'canonical_test_name':name}
docs={}
pattern=r'^#\[test\]\n#\[doc = ("(?:[^"\\]|\\.)*")\]\nfn ([A-Za-z_][A-Za-z_0-9]*)\(\)'
for quoted,name in re.findall(pattern,generated.read_text(),re.M):
    title=json.loads(quoted)
    assert title not in docs;docs[title]=name
assert set(docs)==set(originals) and len(set(docs.values()))==len(originals)>0
rust_ids={line[:-6] for line in listing.read_text().splitlines() if line.endswith(': test')}
rust_passes=set(re.findall(r'^test (\S+) \.\.\. ok$',log.read_text(),re.M))
assert rust_ids==rust_passes==set(docs.values())
assert re.search(rf'test result: ok\. {len(originals)} passed; 0 failed; 0 ignored;',log.read_text())
for name in sorted(originals):
    result.append(dict(originals[name],rust_test_id=docs[name],rust_result='passed'))
receipt={'checked_workspace_sha256':m['workspace_sha256'],'semantic_exporter_sha256':m.get('semantic_exporter_sha256',m['exporter_sha256']),
         'syntax_exporter_sha256':m.get('syntax_exporter_sha256',m['exporter_sha256']),
         'generated_rust_sha256':sha(generated.read_bytes()),'actual_test_count':len(result),
         'identical_checked_names':len(result),'rust_passed':len(result),'tests':result}
if len(sys.argv)==7:
    original_list=Path(sys.argv[6]).read_text()
    direct=re.findall(r'^(.+) \(depth 0, Direct\)$',original_list,re.M)
    assert len(direct)==len(set(direct))==len(originals)
    assert set(direct)==set(originals)
    assert re.search(rf'^ok listed={len(direct)} picked={len(direct)} executed=0 passed=0 failed=0 skipped=0 refused=0$',original_list,re.M)
    receipt['official_original_blood_list_count']=len(direct)
    receipt['official_original_blood_list_sha256']=sha(original_list.encode())
out.write_text(json.dumps(receipt,ensure_ascii=False,indent=2)+'\n')
print(f'{len(result)} exact compiler-checked original names -> generated Rust doc/ID -> actual Rust passes')
