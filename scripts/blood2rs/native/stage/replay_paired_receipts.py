
#!/usr/bin/env python3
"""Development-only replay of actual archived native/Rust logs via Blood CLI.

Python here pins archived inputs, compares independent previous receipt fields,
and creates explicitly negative mutations. The normal receipt verifier is Blood,
does not invoke Python, and never runs original tests or builds generated Rust.
"""
import argparse
import copy
import hashlib
import json
import os
import pathlib
import resource
import subprocess

def sha(path):
    return hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()

def load(path):
    return json.loads(pathlib.Path(path).read_bytes())

def pin(path):
    path = pathlib.Path(path).resolve(strict=True)
    return {"path":str(path), "sha256":sha(path)}

def save(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",",":"))+"\n")
    return pin(path)

def cap():
    limit = 1572864*1024
    resource.setrlimit(resource.RLIMIT_AS, (limit, limit))

def guard(root):
    mem = int(next(x for x in pathlib.Path("/proc/meminfo").read_text().splitlines()
                   if x.startswith("MemAvailable:")).split()[1])
    v=os.statvfs(root)
    disk=v.f_bavail*v.f_frsize//1024
    if mem < 5242880 or disk < 4613734:
        raise RuntimeError(f"resource guard: mem={mem} KiB disk={disk} KiB")

def run(exe, inputs, directory, *, negative=False, bad_digest=False):
    directory.mkdir(exist_ok=False)
    src=directory/"input.json"
    p=save(src,inputs)
    out=directory/"receipt.json"
    guard(directory)
    got=subprocess.run([str(exe),"--verify-paired",str(src),("0"*64 if bad_digest else p["sha256"]),str(out)],
                       capture_output=True,preexec_fn=cap)
    (directory/"stdout.txt").write_bytes(got.stdout)
    (directory/"stderr.txt").write_bytes(got.stderr)
    if negative:
        assert got.returncode==2 and not out.exists(),(directory.name,got.returncode,got.stderr[-600:])
        return {"case":directory.name,"returncode":got.returncode,"output_refused":True,
                "diagnostic":got.stderr.decode(errors="replace").strip()}
    assert got.returncode==0 and out.exists(),(directory.name,got.returncode,got.stderr[-1200:])
    return load(out)

def actual_inputs(direct, verified):
    conv=load(direct/"receipt.json")
    prior=load(verified/"receipt.json")
    assert conv["status"]=="translated" and conv["tests_executed"] is False
    assert prior["status"]=="tested" and prior["rust_verified"] is True and prior["cargo_check"] is True
    assert conv["workspace_sha256"]==prior["workspace_sha256"]
    assert sha(direct/"generated.rs")==conv["generated_rust_sha256"]==prior["generated_rust_sha256"]==sha(verified/"crate/src/lib.rs")
    assert sha(direct/"audit.json")==conv["audit_sha256"]==prior["native_audit_sha256"]==sha(verified/"audit.json")
    for key in ("revision","compiler_sha","compiler_sha256","semantic_exporter_sha256","syntax_exporter_sha256","native_emitter_sha256"):
        assert conv[key]==prior[key],(direct.name,key,conv[key],prior[key])
    return {
        "version":1,"manifest":pin(direct/"manifest.json"),"generated":pin(direct/"generated.rs"),
        "audit":pin(direct/"audit.json"),"rust_list":pin(verified/"rust-list.stdout"),
        "rust_log":pin(verified/"rust-test.stdout"),"blood_result":pin(verified/"blood-test.stdout"),
        "source_receipt":pin(direct/"receipt.json"),"stage_receipt":str((direct/"stage/receipt.json").resolve()),
        "catalog":str((direct/"index/catalog.json").resolve()),"oracle_root":str((verified/"oracle").resolve()),
        "profile":prior["verify_profile"],
    }

def compare(receipt, verified):
    old=load(verified/"test-identities.json")
    budget=load(verified/"budget-identities.json")
    prior=load(verified/"receipt.json")
    assert receipt["execution_performed"] is False and receipt["replay_only"] is True
    assert receipt["status"]=="verified-recorded-results"
    n=old["actual_test_count"]
    assert receipt["actual_test_count"]==receipt["blood_passed"]==receipt["rust_passed"]==prior["verified_tests"]==n
    assert receipt["blood_cached"]==0
    test_keys=("test_title","canonical_test_name","source_file","checked_source_sha256","source_span_utf8","rust_test_id","rust_result")
    assert sorted((tuple(json.dumps(t[k],ensure_ascii=False,sort_keys=True)for k in test_keys) for t in receipt["tests"]))==sorted(
        tuple(json.dumps(t[k],ensure_ascii=False,sort_keys=True)for k in test_keys) for t in old["tests"])
    budget_keys=("item","source_file","source_sha256","arg_expr_id","arg_span_utf8","max_heap_allocs","rust_name")
    assert sorted((tuple(json.dumps(t[k],ensure_ascii=False,sort_keys=True)for k in budget_keys)for t in receipt["guards"]))==sorted(
        tuple(json.dumps(t[k],ensure_ascii=False,sort_keys=True)for k in budget_keys)for t in budget["guards"])
    assert receipt["projected_budget_guards"]==budget["projected_budget_guards"]==prior["verified_allocation_budget_guards"]
    return {"archived_test_count":n,"archived_guards":receipt["projected_budget_guards"],
            "exact_prior_test_identities":True,"exact_prior_budget_identities":True,
            "previous_verification_receipt_sha256":sha(verified/"receipt.json"),
            "previous_test_identities_sha256":sha(verified/"test-identities.json"),
            "previous_budget_identities_sha256":sha(verified/"budget-identities.json"),
            "new_execution":False}

def controls(exe, base, directory):
    directory.mkdir()
    results=[]
    mutation_root=directory/"mutations"
    mutation_root.mkdir()
    results.append(run(exe,base,directory/"wrong-input-digest",negative=True,bad_digest=True))
    def text_control(name,key,transform,conversion_field=None):
        inputs=copy.deepcopy(base)
        p=mutation_root/(name+".txt")
        raw=pathlib.Path(base[key]["path"]).read_text()
        mutated=transform(raw)
        assert mutated!=raw
        p.write_text(mutated)
        inputs[key]=pin(p)
        if conversion_field:
            conv=load(base["source_receipt"]["path"])
            conv[conversion_field]=inputs[key]["sha256"]
            inputs["source_receipt"]=save(mutation_root/(name+"-conversion.json"),conv)
        results.append(run(exe,inputs,directory/name,negative=True))
    def json_control(name,key,transform):
        inputs=copy.deepcopy(base)
        obj=load(base[key]["path"]);original=copy.deepcopy(obj)
        transform(obj)
        assert obj!=original
        inputs[key]=save(mutation_root/(name+".json"),obj)
        results.append(run(exe,inputs,directory/name,negative=True))
    rust=pathlib.Path(base["rust_log"]["path"]).read_text()
    first,second=[l for l in rust.splitlines() if l.startswith("test ") and l.endswith(" ... ok")][:2]
    text_control("duplicate-rust-pass","rust_log",lambda s:s.replace(second,first,1))
    text_control("partial-rust-pass","rust_log",lambda s:s.replace(first+"\n","",1))
    text_control("rust-filtered","rust_log",lambda s:s.replace("0 filtered out","1 filtered out"))
    listline=next(l for l in pathlib.Path(base["rust_list"]["path"]).read_text().splitlines() if l.endswith(": test"))
    text_control("unexpected-rust-list","rust_list",lambda s:s.replace(listline,"unknown_test: test",1))
    json_control("cached-blood-aggregate","blood_result",lambda x:x.__setitem__("cached",1))
    json_control("cached-blood-choice","blood_result",lambda x:x["choices"][0].__setitem__("cached",True))
    json_control("wrong-blood-path","blood_result",lambda x:x["choices"][0].__setitem__("path","unrelated.blood"))
    json_control("non-native-blood-choice","blood_result",lambda x:x["choices"][0].__setitem__("engine","vm"))
    json_control("incomplete-blood-observation","blood_result",lambda x:x["choices"][0]["observation"].__setitem__("ran",0))
    json_control("duplicate-blood-choice","blood_result",lambda x:x["choices"].__setitem__(1,copy.deepcopy(x["choices"][0])))
    text_control("removed-budget-guard","generated",lambda s:s.replace("::heme_rt::testing::AllocBudget::new(","::heme_rt::testing::AllocBudget::missing(",1),"generated_rust_sha256")
    text_control("wrong-generated-test-doc","generated",lambda s:s.replace('#[doc = "','#[doc = "unrelated ',1),"generated_rust_sha256")
    # Corrupt one actual test declaration anchor and re-pin the outer claim,
    # so the deeper exact source/checked-body gate must refuse it.
    modified=copy.deepcopy(base)
    manifest=load(base["manifest"]["path"])
    f=next(f for f in manifest["files"] if any(x["kind"]=="test"for x in load(f["syntax"])["declarations"]))
    facts=load(f["facts"])
    anchor=next(d for d in facts["declarations"] if d["kind"]=="test" and d["phase"]=="checked")
    anchor["end"]-=1
    bad=save(mutation_root/"corrupted-checked-anchor.json",facts)
    f["facts"]=bad["path"];f["facts_sha256"]=bad["sha256"]
    modified["manifest"]=save(mutation_root/"corrupted-anchor-manifest.json",manifest)
    conv=load(base["source_receipt"]["path"]);conv["manifest_sha256"]=modified["manifest"]["sha256"]
    modified["source_receipt"]=save(mutation_root/"corrupted-anchor-conversion.json",conv)
    results.append(run(exe,modified,directory/"checked-test-anchor-mismatch",negative=True))
    return results

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--stage-exe",required=True,type=pathlib.Path)
    p.add_argument("--direct-root",required=True,type=pathlib.Path)
    p.add_argument("--unified-root",required=True,type=pathlib.Path)
    p.add_argument("--out",required=True,type=pathlib.Path)
    p.add_argument("--scope",action="append",choices=("spring","matcher","color","calc"))
    p.add_argument("--negatives",action="store_true")
    a=p.parse_args()
    exe=a.stage_exe.resolve(strict=True)
    a.out.mkdir()
    summary=[]
    for scope in a.scope or ("spring","matcher","color","calc"):
        name="switchblade-"+scope
        direct=a.direct_root/name
        v=a.unified_root/name/"verified"
        inputs=actual_inputs(direct,v)
        result=run(exe,inputs,a.out/name)
        info=compare(result,v)
        info.update(scope=scope,native_receipt_sha256=sha(a.out/name/"receipt.json"))
        summary.append(info)
        print(scope,info["archived_test_count"],"original Blood/Rust recorded test pairs",info["archived_guards"],"budget guards",flush=True)
    negatives=[]
    if a.negatives:
        inputs=actual_inputs(a.direct_root/"switchblade-spring",a.unified_root/"switchblade-spring"/"verified")
        negatives=controls(exe,inputs,a.out/"negative-controls")
        print(len(negatives),"deliberately corrupted local receipts refused",flush=True)
    save(a.out/"summary.json",{"native_verifier_sha256":sha(exe),"new_test_exec":False,"scopes":summary,"negative_controls":negatives})
if __name__=="__main__":main()
