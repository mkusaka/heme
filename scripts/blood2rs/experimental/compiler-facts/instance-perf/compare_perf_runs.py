
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path
import struct

MUTABLE_KNOBS={"BLOOD_JOBS","BLOOD_THREADS","BLOOD_QUERY_CACHE_MB"}
RUN_PATH_ENV={"HOME","TMPDIR","BLOOD_CACHE_DIR","BLOOD_PKG_CACHE"}

def need(v, m):
    if not v: raise ValueError(m)

def read(p):
    return json.loads(p.read_bytes())

def sha(p):
    with p.open("rb") as f:
        return hashlib.file_digest(f,"sha256").hexdigest()

def classify(a,b,identical_raw,eligible):
    # A timeout is a right-censored wall-clock result, not a completed baseline.
    if not eligible:
        return {"status":"comparison_not_same_conditions","validated_speedup":None}
    ap=a["proof"].get("accepted_report",False)
    bp=b["proof"].get("accepted_report",False)
    ac=a["exit_code"]==0 and a["guard"] is None
    bc=b["exit_code"]==0 and b["guard"] is None
    if ac and bc and ap and bp and identical_raw:
        return {"status":"accepted_exact_raw_pair","validated_speedup":a["wall_seconds"]/b["wall_seconds"]}
    if ac and bc and identical_raw:
        return {"status":"exact_raw_pair_without_accepted_proof","validated_speedup":None,
                "time_to_same_unaccepted_report_ratio":a["wall_seconds"]/b["wall_seconds"]}
    if a["guard"]=="time" and bc and bp:
        return {"status":"candidate_accepted_previous_baseline_censored","validated_speedup":None}
    if a["guard"] is not None and b["guard"] is not None:
        return {"status":"both_guarded_completion_time_unknown","validated_speedup":None}
    if ap and bp and not identical_raw:
        return {"status":"accepted_but_output_diff_requires_review","validated_speedup":None}
    return {"status":"not_two_accepted_completed_reports","validated_speedup":None}

def load(run,mode):
    need(run.is_absolute() and run.resolve(strict=True)==run and run.is_dir(),"bad input path")
    d=run/mode
    ip=read(run/"input.json"); c=read(d/"command.json"); s=read(d/"phase-setup.json")
    r=read(d/"result.json")
    need(not r.get("stage_only"),"stage-only run is not a compiler execution")
    need(r.get("host_executed") is False and r.get("native_linked") is False
         and r.get("static_query_executed") is True, "not static query-only")
    for key,name in (("stdout_sha256","stdout.json"),("stderr_sha256","stderr.log")):
        need(r[key]==sha(d/name),key+" differs from raw artifact")
    need(all(r["immutable_inputs"].values()),"protected input drift")
    samples=None
    if ip.get("profile_helper_sha256") is not None:
        need(r.get("profile_raw_sha256") is not None,"requested profiler lacked raw snapshot")
        if "profile_snapshot" in r:
            need(r["profile_snapshot"].get("usable") is True,"requested profiler snapshot unusable")
    if r.get("profile_raw_sha256") is not None:
        pp=d/"profile.pcs"
        need(r["profile_raw_sha256"]==sha(pp),"profile raw SHA differs")
        raw=pp.read_bytes()
        need(len(raw)>=56,"truncated sample header")
        magic,pid,interval,main_base,capacity,completed,dropped=struct.unpack_from("<8s6Q",raw)
        need(magic==b"B2RSP01\0" and interval==10000 and capacity==250000 and
             pid==r["pid"] and len(raw)==56+capacity*8,"unexpected private profile format/PID")
        count=sum(value[0]!=0 for value in struct.iter_unpack("<Q",memoryview(raw)[56:]))
        need(0<count<=capacity and (completed==count if r["guard"] is None else 0<=count-completed<=1),
             "no usable returned profile samples or counter mismatch")
        cpu=r["child_user_cpu_seconds"]+r["child_sys_cpu_seconds"]
        estimate=count*interval/1e6
        samples={"nonzero_pc_samples":count,"interval_us":interval,"capacity":capacity,
                 "header_completed":completed,"header_dropped":dropped,
                 "sampled_cpu_estimate_seconds":estimate,
                 "total_child_cpu_seconds":cpu,
                 "approximate_cpu_coverage":estimate/cpu if cpu>0 else None,
                 "sample_quality_note":"approximate CPU-timer coverage, not exclusive wall time or validated symbol attribution; shared objects may be unmapped; guard can prevent final text report"}
    need(s["source_files"]==ip["frozen_source_files"],"staged source mismatch")
    if mode=="cold":
        need(s["cache_before"]==ip["frozen_cache_files"] and not s["external_cache_before"],
             "cold cache fixture mismatch")
    return {"run":str(run),"mode":mode,"input":ip,"command":c,"setup":s,"result":r,"samples":samples}

def normalize_env(env):
    return {k:v for k,v in env.items() if k not in RUN_PATH_ENV and k not in MUTABLE_KNOBS}

def compare(a,b,allow_producer_diff=False):
    ai,bi=a["input"],b["input"]
    ar,br=a["result"],b["result"]
    ac,bc=a["command"],b["command"]
    keys=("target","entry","files","compiler_pin","git_sha256","workspace_sha256",
          "frozen_source_files","frozen_cache_files")
    source_equal=all(ai.get(k)==bi.get(k) for k in keys)
    before_equal=all(a["setup"].get(k)==b["setup"].get(k)
                     for k in ("source_files","cache_before","external_cache_before"))
    producer_equal=all(ai.get(k)==bi.get(k) for k in ("reader_sha256","adapter_sha256"))
    ape,bpe=ac.get("target_only_profile_env",{}),bc.get("target_only_profile_env",{})
    profile_equal=(ai.get("profile_helper_sha256")==bi.get("profile_helper_sha256")
                   and all(ape.get(k)==bpe.get(k) for k in ("PROF_US","PROF_TOP")))
    env_equal=normalize_env(ac["env"])==normalize_env(bc["env"])
    # The same resource policy is important for censored comparison; both exact raw
    # reports may still be reviewed manually if this fails.
    caps_equal=all(ac.get(k)==bc.get(k) for k in ("timeout_seconds","ram_floor_mib","disk_floor_mib")) \
      and ac["argv"][1]==bc["argv"][1]
    eligible=all((source_equal,before_equal,profile_equal,env_equal,caps_equal,
                  producer_equal or allow_producer_diff))
    equal_raw=ar["stdout_sha256"]==br["stdout_sha256"]
    base_knobs={k:ac["env"][k] for k in sorted(MUTABLE_KNOBS) if k in ac["env"]}
    cand_knobs={k:bc["env"][k] for k in sorted(MUTABLE_KNOBS) if k in bc["env"]}
    def metrics(x):
        r=x["result"]
        values={k:r.get(k) for k in ("wall_seconds","stage_seconds","external_cache_setup_seconds",
                    "child_user_cpu_seconds","child_sys_cpu_seconds","sampled_group_peak_rss_bytes",
                    "children_cumulative_maxrss_kib","exit_code","exit_signal","guard",
                    "stdout_sha256","stderr_sha256","profile_raw_bytes","profile_raw_sha256","proof")}
        cpu=r["child_user_cpu_seconds"]+r["child_sys_cpu_seconds"]
        values["total_child_cpu_seconds"]=cpu
        values["average_cpu_parallelism"]=cpu/r["wall_seconds"] if r["wall_seconds"]>0 else None
        return values
    durations={}
    ap=ar["profile_phases"]["durations"];bp=br["profile_phases"]["durations"]
    for k in sorted(ap.keys() & bp.keys()):
        x,y=ap[k],bp[k]
        if x["clock_origin"]==y["clock_origin"]:
            durations[k]={"base_seconds":x["seconds"],"candidate_seconds":y["seconds"],
                          "clock_origin":x["clock_origin"]}
    outcome=classify(ar,br,equal_raw,eligible)
    if outcome["status"]=="candidate_accepted_previous_baseline_censored":
        outcome["time_to_accepted_response_lower_bound_ratio"]=ac["timeout_seconds"]/br["wall_seconds"]
        outcome["bound_note"]="Baseline did not return an accepted report within the same time cutoff; no completed proof-equivalent speedup is measured."
    return {"schema":1,"target":ai["target"],"entry":ai["entry"],"mode":a["mode"],
            "base":a["run"],"candidate":b["run"],
            "checks":{"same_source_and_authoritative_cache":source_equal,
                      "same_start_cache_bytes":before_equal,"same_producer":producer_equal,
                      "producer_diff_explicitly_allowed":allow_producer_diff,
                      "same_profile_helper":profile_equal,"same_non_tuning_environment":env_equal,
                      "same_resource_policy":caps_equal,"same_raw_bytes":equal_raw},
            "baseline_knobs":base_knobs,"candidate_knobs":cand_knobs,
            "baseline_resolved_cache_mb":int(base_knobs.get("BLOOD_QUERY_CACHE_MB",256)),
            "candidate_resolved_cache_mb":int(cand_knobs.get("BLOOD_QUERY_CACHE_MB",256)),
            "baseline":metrics(a),"candidate_metrics":metrics(b),
            "comparable_complete_phase_markers":durations,
            "baseline_sample_quality":a["samples"],"candidate_sample_quality":b["samples"],
            "outcome":outcome,
            "host_executed":False,"native_linked":False,
            "complete_application_conversion_claim":False}

def main():
    ap=argparse.ArgumentParser(description="Compare retained static FunctionCone profiles without re-execution")
    ap.add_argument("--base",required=True,type=Path)
    ap.add_argument("--candidate",required=True,type=Path)
    ap.add_argument("--mode",choices=["cold","warm"],default="cold")
    ap.add_argument("--allow-producer-diff",action="store_true",
                    help="permit new reader/patch only; accepted exact raw still required for validated speedup")
    a=ap.parse_args()
    result=compare(load(a.base,a.mode),load(a.candidate,a.mode),a.allow_producer_diff)
    print(json.dumps(result,sort_keys=True,indent=2))

if __name__=="__main__":main()
