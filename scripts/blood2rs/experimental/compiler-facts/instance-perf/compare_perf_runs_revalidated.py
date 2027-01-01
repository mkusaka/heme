
"""Compare actual retained runs using separate exact immutable revalidation receipts."""
from pathlib import Path
import argparse,hashlib,json,importlib.util

HERE=Path(__file__).resolve().parent
spec=importlib.util.spec_from_file_location("comparison",HERE/"compare_perf_runs.py")
basecmp=importlib.util.module_from_spec(spec);spec.loader.exec_module(basecmp)

def need(x,m):
    if not x:raise ValueError(m)
def objsha(x):
    return hashlib.sha256(json.dumps(x,sort_keys=True,separators=(",",":"),ensure_ascii=True).encode()).hexdigest()

def check_receipt(run,path,gate,revalidator):
    need(path.is_absolute() and path.resolve(strict=True)==path and path.is_file(),"canonical revalidation receipt required")
    d=json.loads(path.read_bytes())
    r,p=run["result"],run["input"]
    root=Path(run["run"])
    stored=root/run["mode"]
    need(d["schema"]==1 and d["kind"]=="instance-detached-revalidation" and d["accepted_report"] is True,
         "not accepted separate detached validator receipt")
    need(d["static_query_reexecuted"] is False and d["host_executed"] is False
         and d["native_linked"] is False and d["complete_application_conversion_claim"] is False,
         "not separate static proof validation")
    need(d["raw_sha256"]==r["stdout_sha256"] and
         d["run_result_sha256"]==basecmp.sha(stored/"result.json") and
         d["input_sha256"]==basecmp.sha(root/"input.json"),"revalidation run/raw identity mismatch")
    need(d["source_manifest_sha256"]==objsha(p["frozen_source_files"]),"revalidation source manifest mismatch")
    for key in ("compiler_pin","reader_sha256","adapter_sha256","workspace_sha256"):
        need(d[key]==p[key],"revalidation identity mismatch: "+key)
    need(d["original_proof"]==r["proof"],"original proof receipt was changed")
    expected={"instance":basecmp.sha(gate/"validate-instance-proof-detached.py"),
              "place":basecmp.sha(gate/"validate-place-contract-instance-detached.py")}
    need(expected=={"instance":"322d90d87614f76a002feb0b2990c2e69562e53a2cdd0c25f071f52fea237e73",
                    "place":"e54029f03834309a4b8b0ded8dd1b48e3bb8537fbf84a259267ceccb388fdf9f"},
         "unreviewed independent validator code")
    need(d["validator_sha256"]==expected and d["revalidator_script_sha256"]==
         basecmp.sha(revalidator),"revalidator executable/source hash mismatch")
    need(d["reviewed_reader_digest_rechecked"] is True and d["reviewed_patch_digest_rechecked"] is True
         and d["command_sha256"]==basecmp.sha(stored/"command.json"),"actual reviewed reader command evidence missing")
    v=d["validation"]
    need(d["source_evidence_sha256"]==objsha(v["materializer_and_pack_source_evidence"]),
         "pinned source evidence digest mismatch")
    need(v["checked_instances"]>0 and v["unavailable_instances"]>=0 and
         d["all_reported_instances_checked"]==(v["unavailable_instances"]==0),
         "invalid independent proof counts")
    need(v["detached_rows_parent_provenance"] is False and
         v["detached_rows_invented_parent_ids"] is False,"invented detached parent proof")
    raw=json.loads((stored/"stdout.json").read_bytes())
    need(v["captured_source_defs"]==len(raw["selected_source_defs"]) and
         v["checked_instances"]==sum(x["status"]=="checked_instance" for x in raw["instances"]) and
         v["unavailable_instances"]==sum(x["status"]=="unavailable" for x in raw["instances"]),
         "revalidation counts differ from exact raw")
    return d

def compare(a,b,ap,bp,gate,revalidator,allow_producer_diff=False):
    ra,rb=check_receipt(a,ap,gate,revalidator),check_receipt(b,bp,gate,revalidator)
    need(ra["adapter_sha256"]==rb["adapter_sha256"],"different reviewed adapter patch")
    if allow_producer_diff:
        need(ra["raw_sha256"]==rb["raw_sha256"],"changed producer requires exact accepted raw parity")
    need(ra["validator_sha256"]==rb["validator_sha256"] and
         ra["source_evidence_sha256"]==rb["source_evidence_sha256"] and
         ra["revalidator_script_sha256"]==rb["revalidator_script_sha256"],
         "different independent validation source")
    def projected(run,receipt):
        return {**run,"result":{**run["result"],"proof":{"accepted_report":True,
              "validation":receipt["validation"],"revalidation_receipt_sha256":None,
              "complete_application_conversion_claim":False}}}
    out=basecmp.compare(projected(a,ra),projected(b,rb),allow_producer_diff)
    # Preserve old gate outcomes verbatim; new receipt is a separate evidence layer.
    out["baseline"]["proof"]=a["result"]["proof"]
    out["candidate_metrics"]["proof"]=b["result"]["proof"]
    out["separate_revalidation"]={"baseline":ra,"candidate":rb,
          "baseline_receipt_sha256":basecmp.sha(ap),"candidate_receipt_sha256":basecmp.sha(bp),
          "same_validator_and_materializer_source":True,
          "same_validation_counts_and_evidence":ra["validation"]==rb["validation"],
          "old_proof_receipts_unchanged":True}
    if not out["separate_revalidation"]["same_validation_counts_and_evidence"]:
        out["outcome"]={"status":"independent_validation_diff_requires_review","validated_speedup":None}
    else:
        out["outcome"]["proof_basis"]="separate exact detached-materialization gate; original refusals retained"
    return out

def main():
    a=argparse.ArgumentParser()
    a.add_argument("--base",type=Path,required=True)
    a.add_argument("--candidate",type=Path,required=True)
    a.add_argument("--base-revalidation",type=Path,required=True)
    a.add_argument("--candidate-revalidation",type=Path,required=True)
    a.add_argument("--gate",type=Path,required=True)
    a.add_argument("--revalidator",type=Path,required=True)
    a.add_argument("--allow-producer-diff",action="store_true",
                  help="explicit reviewed reader ELF difference only, same adapter and accepted exact raw bytes required")
    a.add_argument("--mode",choices=["cold","warm"],default="cold")
    q=a.parse_args()
    need(q.gate.is_absolute() and q.gate.resolve(strict=True)==q.gate and q.gate.is_dir(),"canonical gate root")
    need(q.revalidator.is_absolute() and q.revalidator.resolve(strict=True)==q.revalidator and q.revalidator.is_file(),
         "canonical reviewed revalidator source")
    print(json.dumps(compare(basecmp.load(q.base,q.mode),basecmp.load(q.candidate,q.mode),
                           q.base_revalidation,q.candidate_revalidation,q.gate,q.revalidator,q.allow_producer_diff),
                     sort_keys=True,indent=2))

if __name__=="__main__":main()
