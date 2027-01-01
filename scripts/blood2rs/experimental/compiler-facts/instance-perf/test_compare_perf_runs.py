
from pathlib import Path
import importlib.util,json,tempfile,struct
O=Path(__file__).resolve().parent
s=importlib.util.spec_from_file_location("comp",O/"compare_perf_runs.py")
m=importlib.util.module_from_spec(s);s.loader.exec_module(m)

def r(w,accepted,guard=None,rc=0):
 return {"wall_seconds":w,"proof":{"accepted_report":accepted},"guard":guard,"exit_code":rc}
a=r(750,True);b=r(250,True);t=r(750,False,"time",-15)
assert m.classify(a,b,True,True)=={"status":"accepted_exact_raw_pair","validated_speedup":3}
assert m.classify(t,b,False,True)["validated_speedup"] is None
assert m.classify(t,t,True,True)["status"]=="both_guarded_completion_time_unknown"
assert m.classify(a,b,False,True)["status"]=="accepted_but_output_diff_requires_review"
assert m.classify(a,b,True,False)["status"]=="comparison_not_same_conditions"
assert m.classify(r(10,False),r(5,False),True,True)["validated_speedup"] is None
# Synthetic comparison classification fixtures only; never an actual compiler report.
def fixture(d, raw, guard, accepted, wall, jobs, helper="fixture-helper", interval=10000, src="exact-fixture"):
 d.mkdir(); k=d/"cold";k.mkdir()
 ip={"target":"synthetic","entry":"synthetic.entry","files":["unit.blood"],"compiler_pin":"fixture",
     "git_sha256":"fixture","workspace_sha256":src,"frozen_source_files":{"unit.blood":src},"frozen_cache_files":{},
     "reader_sha256":"fixture","adapter_sha256":"fixture","profile_helper_sha256":helper}
 c={"env":{"PATH":"/usr/bin:/bin","BLOOD_OFFLINE":"1","BLOOD_JOBS":str(jobs),"BLOOD_THREADS":str(jobs),"HOME":str(d/"home")},
    "target_only_profile_env":{"PROF_US":str(interval),"PROF_TOP":"200"},
    "argv":["/usr/bin/prlimit","--as=4831838208","--","synthetic"],
    "timeout_seconds":750,"ram_floor_mib":4096,"disk_floor_mib":5120}
 setup={"source_files":ip["frozen_source_files"],"cache_before":{},"external_cache_before":{}}
 (k/"stdout.json").write_bytes(raw);(k/"stderr.log").write_bytes(b"")
 # Exact 8-byte magic, 4 actual nonzero sample slots.
 profile=struct.pack("<8s6Q",b"B2RSP01\x00",100,interval,0,250000,4,0)+struct.pack("<4Q",1,2,3,4)+bytes((250000-4)*8)
 (k/"profile.pcs").write_bytes(profile)
 res={"wall_seconds":wall,"child_user_cpu_seconds":0.04,"child_sys_cpu_seconds":0.0,
      "pid":100,"exit_code":-15 if guard else 0,"exit_signal":15 if guard else None,"guard":guard,
      "immutable_inputs":{"fixture_exact":True},"proof":{"accepted_report":accepted},
      "native_linked":False,"host_executed":False,"static_query_executed":True,
      "profile_phases":{"durations":{}},"profile_raw_bytes":len(profile),
      "profile_raw_sha256":m.sha(k/"profile.pcs"),"stdout_sha256":m.sha(k/"stdout.json"),"stderr_sha256":m.sha(k/"stderr.log")}
 for name,obj in (("input.json",ip),("cold/command.json",c),("cold/phase-setup.json",setup),("cold/result.json",res)):
  (d/name).write_text(json.dumps(obj))
 return d
with tempfile.TemporaryDirectory(prefix="compare-unit-") as td:
 d=Path(td)
 x=fixture(d/"base",b"", "time",False,750,1)
 y=fixture(d/"candidate",b"{}",None,True,250,4)
 q=m.compare(m.load(x,"cold"),m.load(y,"cold"))
 assert q["outcome"]["validated_speedup"] is None
 assert q["outcome"]["time_to_accepted_response_lower_bound_ratio"]==3
 assert q["baseline_sample_quality"]["nonzero_pc_samples"]==4
 assert q["baseline_sample_quality"]["approximate_cpu_coverage"]==1
 z=fixture(d/"wrong-profile",b"{}",None,True,250,4,interval=20000)
 try:m.load(z,"cold")
 except ValueError as e:assert "unexpected private profile format/PID" in str(e)
 else:raise AssertionError("wrong profile interval accepted")
 # Same reviewed raw fixture but intentionally different producer identity:
 z0=fixture(d/"producer-base",b"{}",None,True,10,1)
 z1=fixture(d/"producer-candidate",b"{}",None,True,5,1)
 zmeta=json.loads((z1/"input.json").read_bytes());zmeta["reader_sha256"]="different-reviewed-fixture"
 (z1/"input.json").write_text(json.dumps(zmeta))
 assert m.compare(m.load(z0,"cold"),m.load(z1,"cold"))["outcome"]["validated_speedup"] is None
 # Base comparator's explicit opt-in still requires accepted exact raw; the
 # portable real receipt wrapper additionally demands actual reader/adapter
 # and same independent validator/source identities.
 assert m.compare(m.load(z0,"cold"),m.load(z1,"cold"),True)["outcome"]["validated_speedup"]==2
 v=fixture(d/"wrong-source",b"{}",None,True,250,4,src="wrong")
 assert not m.compare(m.load(x,"cold"),m.load(v,"cold"))["checks"]["same_source_and_authoritative_cache"]
 (y/"cold/stdout.json").write_bytes(b"tampered")
 try:m.load(y,"cold")
 except ValueError as e:assert "stdout_sha256" in str(e)
 else:raise AssertionError("tampered output accepted")
print(json.dumps({"schema":1,"synthetic_classification_controls":6,"full_receipt_controls":
 ["censored_bound_not_speedup","sample_coverage","profile_period_refused","producer_diff_explicit_only","source_drift_refused","tampered_raw_refused"],
 "actual_compiler_query_executed":False},sort_keys=True,indent=2))
