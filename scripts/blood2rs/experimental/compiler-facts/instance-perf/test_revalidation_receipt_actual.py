
from pathlib import Path
import argparse,importlib.util,copy,json,tempfile

HERE=Path(__file__).resolve().parent
O=HERE.parent
def main():
    a=argparse.ArgumentParser()
    a.add_argument("--run",type=Path,required=True)
    a.add_argument("--receipt",type=Path,required=True)
    a.add_argument("--gate",type=Path,required=True)
    a.add_argument("--revalidator",type=Path,required=True)
    x=a.parse_args()
    s=importlib.util.spec_from_file_location("cmp",HERE/"compare_perf_runs_revalidated.py")
    m=importlib.util.module_from_spec(s);s.loader.exec_module(m)
    run=m.basecmp.load(x.run,"cold")
    original=m.check_receipt(run,x.receipt,x.gate,x.revalidator)
    cases=[
       ("raw_identity",lambda d:d.update(raw_sha256="0"*64),"run/raw identity"),
       ("result_identity",lambda d:d.update(run_result_sha256="0"*64),"run/raw identity"),
       ("source_manifest",lambda d:d.update(source_manifest_sha256="0"*64),"source manifest mismatch"),
       ("validator_hash",lambda d:d["validator_sha256"].update(place="0"*64),"source hash mismatch"),
       ("source_evidence_hash",lambda d:d.update(source_evidence_sha256="0"*64),"source evidence digest mismatch"),
       ("old_refusal_changed",lambda d:d["original_proof"].update(accepted_report=True),"original proof receipt"),
       ("checked_count_changed",lambda d:d["validation"].update(checked_instances=999),"counts differ from exact raw"),
       ("invented_parent_proof",lambda d:d["validation"].update(detached_rows_parent_provenance=True),"invented detached parent proof")]
    out=[]
    with tempfile.TemporaryDirectory(prefix="receipt-negative-") as d:
        for label,fn,msg in cases:
            mutant=copy.deepcopy(original); fn(mutant)
            p=Path(d)/f"{label}.json"; p.write_text(json.dumps(mutant))
            try:m.check_receipt(run,p,x.gate,x.revalidator)
            except ValueError as e:
                assert msg in str(e),(label,str(e))
                out.append({"label":label,"refusal":str(e)})
            else:raise AssertionError(label+" accepted")
    print(json.dumps({"schema":1,"actual_receipt_identity_verified":True,
             "synthetic_receipt_tamper_negative_controls":out,"new_compiler_query_executed":False},sort_keys=True,indent=2))
if __name__=="__main__":main()
