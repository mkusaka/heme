#!/usr/bin/env python3
"""Verify actual source budget projection -> generated test-only guard IDs.

Checks identity, not a universal allocation-equivalence proof. Use the
actual executed test log and separate positive/negative allocation
control to establish the runtime counter is active.
"""
import hashlib,json,re,sys
from pathlib import Path
if len(sys.argv)!=6:
    raise SystemExit("usage: verify_budget_identities.py MANIFEST AUDIT_JSON GENERATED_RS RUST_TEST_LOG OUTPUT_JSON")
m,a,g,l,o=map(Path,sys.argv[1:]);manifest=json.loads(m.read_bytes());audit=json.loads(a.read_bytes());generated=g.read_text()
sha=lambda b:hashlib.sha256(b).hexdigest()
assert audit['emission_ok'] and not audit['diagnostics']
assert audit['workspace_sha256']==manifest['workspace_sha256']
assert audit['semantic_exporter_sha256']==manifest.get('semantic_exporter_sha256',manifest['exporter_sha256'])
assert audit['syntax_exporter_sha256']==manifest.get('syntax_exporter_sha256',manifest['exporter_sha256'])
expected={}
outside_scope=[]
for file in manifest['files']:
    src=Path(file['source']).read_bytes();s=Path(file['syntax']).read_bytes();f=Path(file['facts']).read_bytes()
    assert sha(s)==file['syntax_sha256'] and sha(f)==file['facts_sha256']
    sy,fa=json.loads(s),json.loads(f)
    assert sy['file']==fa['source_file']==file['relative']
    assert sha(src)==sy['source_sha256']==fa['source_sha256']
    for d in sy['declarations']:
        if 'budget' not in d['attrs']:continue
        assert d['attrs'].count('budget')==1 and d['kind']=='fn'
        assert len(d['budget_args'])==1 and d['budget_args'][0]['key']=='max_heap_allocs'
        x=sy['expressions'][d['budget_args'][0]['value']]
        assert x['id']==d['budget_args'][0]['value'] and x['kind']=='lit'
        assert d['start']<=x['start']<x['end']<=sy['expressions'][d['root']]['start']
        assert re.fullmatch(r'[0-9](?:[0-9_]*[0-9])?',x['text'])
        limit=int(x['text'].replace('_',''));assert limit<=2**64-1
        name=d.get('canonical') or '.'.join(filter(None,[d['ns'],d['name']]))
        # Full-manifest test harness requests all declarations; file-qualified
        # duplicate items keep the explicit audited source identity.
        label=name if name in audit['emitted'] else file['relative']+'::'+name
        if label not in audit['emitted']:
            outside_scope.append({"item":file["relative"]+"::"+name,"max_heap_allocs":limit})
            continue
        assert any(b['caller']==name for b in fa['checked_bodies'])
        assert label not in expected
        expected[label]={"source_file":file['relative'],"source_sha256":sha(src),"arg_expr_id":x['id'],"arg_span_utf8":[x['start'],x['end']],"max_heap_allocs":limit}
records=audit.get('test_budgets',[])
assert len(records)==len(expected)
seen=set();guards=[]
for budget in records:
    key=budget['item'];assert key not in seen;seen.add(key);r=expected[key]
    assert budget['max_heap_allocs']==r['max_heap_allocs']
    name=budget['rust_name']
    lines=[line for line in generated.splitlines() if re.match(r'^pub(?:\(crate\))? fn '+re.escape(name)+r'\(',line)]
    assert len(lines)==1
    assert f"#[cfg(test)] let _b2r_budget_guard__=::heme_rt::testing::AllocBudget::new({r['max_heap_allocs']}u64);" in lines[0]
    guards.append(dict(r,item=key,rust_name=name))
assert seen==set(expected)
assert generated.count("::heme_rt::testing::AllocBudget::new(")==len(expected)
assert generated.count("#[global_allocator]")==int(bool(expected))
if expected: assert "#[cfg(test)]\n#[global_allocator]" in generated
log=l.read_text()
match=re.search(r'test result: ok\. (\d+) passed; 0 failed; 0 ignored;',log)
assert match and int(match.group(1))>0
o.write_text(json.dumps({"workspace_sha256":manifest['workspace_sha256'],"generated_sha256":sha(g.read_bytes()),"actual_original_rust_tests_passed":int(match.group(1)),"projected_budget_guards":len(guards),"guards":guards,"outside_selected_scope":outside_scope,"scope":"test-only current-thread runtime allocation guard, no production trap equivalence or universal proof"},indent=2,ensure_ascii=False)+'\n')
print(f"{len(guards)} exact compiler-projected budget arguments mapped to Rust test-only guards; {match.group(1)} actual Rust tests passed")
