#!/usr/bin/env python3
"""Validate native manifest and preserve all v2 facts across all five Spring files."""
import argparse,collections,hashlib,json
from pathlib import Path

NAMES={"motion":"libs/ui/motion.blood","motion_tokens":"libs/ui/motion_tokens.blood",
       "motion_tests":"libs/ui/motion_tests.blood","spring-prod":"libs/ui/spring.blood",
       "spring-tests":"libs/ui/spring_tests.blood"}
PIN="c3b7430d145ebedb7248e0b92a86780d14c8c211"
OLD_EXE="3c18f1cc4682e37c1e71b53a4150578c3b96b2f885be7820395ac6ba6ca54130"
OLD_PATCH="0d590a45a75af1c63933bcac994d1b370504966b6b7bcec60828453ebd523d17"
WORKSPACE="3ed4e3912b2d8524093dae68b8f081746bf8707fa68db06f05c1fe45b82f903e"
FIELDS=("calls","bodies","checked_bodies","expressions","references","declarations")
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rows(xs):return collections.Counter(json.dumps(r,sort_keys=True,separators=(",",":"),ensure_ascii=False) for r in xs)
def require(ok,why):
    if not ok:raise ValueError(why)
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--old",type=Path,required=True,help="prior real target export directory")
    p.add_argument("--candidate",type=Path,required=True)
    p.add_argument("--source",type=Path,required=True)
    p.add_argument("--reader",type=Path,required=True)
    p.add_argument("--patch",type=Path,required=True)
    a=p.parse_args()
    old=a.old.resolve();out=a.candidate.resolve();source=a.source.resolve()
    old_manifest=json.loads((old/"native/manifest.json").read_bytes())
    receipt=json.loads((old/"receipt.json").read_bytes())
    require(receipt["checked"] is True and receipt["compiler_sha"]==PIN and
            receipt["workspace_sha256"]==WORKSPACE and receipt["exporter_sha256"]==OLD_EXE and
            receipt["adapter_patch_sha256"]==OLD_PATCH,"old export identity mismatch")
    require(old_manifest["exporter_sha256"]==OLD_EXE and old_manifest["workspace_sha256"]==WORKSPACE,"old native manifest identity mismatch")
    old_files={r["relative"]:r for r in old_manifest["files"]}
    require(len(old_manifest["files"])==len(NAMES) and set(old_files)==set(NAMES.values()),"old five-file manifest mismatch")
    exe_sha,patch_sha=sha(a.reader.resolve()),sha(a.patch.resolve())
    entries=[];bundle_entries=[];errors=[];stats={}
    gate=json.loads((out/"conditions-gate.json").read_bytes())
    require(gate["mode"]=="actual_candidate_comparison" and
            all(not row["gate_errors"] for row in gate["results"].values()) and
            sum(row["covered_expected"] for row in gate["results"].values())==30 and
            sum(row["new_projected"] for row in gate["results"].values())==66,"two-file branch/syntax comparison gate not passed")
    for label,rel in NAMES.items():
        prior=old_files[rel]
        p_fact,p_syn=Path(prior["facts"]),Path(prior["syntax"])
        require(sha(p_fact)==prior["facts_sha256"] and sha(p_syn)==prior["syntax_sha256"],f"prior manifest tampered: {rel}")
        old_f=json.loads(p_fact.read_bytes());old_s=json.loads(p_syn.read_bytes())
        n_fact,n_syn=out/label/"facts.json",out/label/"syntax.json"
        for report_path in (n_fact,n_syn):
            require(report_path.resolve().is_relative_to(out) and report_path.is_file() and
                    not report_path.is_symlink() and not report_path.parent.is_symlink(),f"unsafe report path: {report_path}")
        for name in ("facts.exit","syntax.exit"):
            require((out/label/name).read_text().strip()=="0",f"native reader failed {label}/{name}")
        summary=json.loads((out/(label+".summary.json")).read_bytes())
        require(not summary["gate_errors"],f"standalone wrapper verification failed: {rel}")
        new_f=json.loads(n_fact.read_bytes());new_s=json.loads(n_syn.read_bytes())
        source_sha=sha(source/rel)
        require(source_sha==sha(Path(prior["source"]))==old_f["source_sha256"]==new_f["source_sha256"]==
                old_s["source_sha256"]==new_s["source_sha256"],f"source identity mismatch: {rel}")
        require(new_f["source_file"]==new_s["file"]==rel and new_f["version"]==1 and
                new_f["schema"]==2 and new_f["schema_revision"]==1 and
                new_s["version"]==1 and new_s["source_bytes"]==(source/rel).stat().st_size and
                new_f["compiler_sha"]==PIN and new_f["workspace_sha256"]==WORKSPACE and
                new_f["exporter_sha256"]==exe_sha and new_f["adapter_patch_sha256"]==patch_sha,
                f"new sidecar identity mismatch: {rel}")
        # The real old native manifest carries raw compiler stdout. The standalone
        # wrapper supplies normalized declaration locations; normalize old locations
        # identically, never infer or alter any compiler fact.
        old_root=Path(old_manifest["workspace_root"]).resolve()
        for r in old_f["references"]:
            if r.get("status")=="item_anchor":
                path=(old_root/r["file"]).resolve()
                require(path.is_relative_to(old_root),f"old reference outside root: {r}")
                r["file"]=path.relative_to(old_root).as_posix()
        local_errors=[]
        for field in FIELDS:
            l,r=rows(old_f[field]),rows(new_f[field])
            if l!=r:local_errors.append(f"{field} delta old-only {sum((l-r).values())} new-only {sum((r-l).values())}")
        old_unsupported=[r for r in old_s["expressions"] if r["kind"]=="unsupported"]
        new_at={(r["id"],r["start"],r["end"]):r["kind"] for r in new_s["expressions"]}
        projected=[r for r in old_unsupported if new_at.get((r["id"],r["start"],r["end"]),"unsupported")!="unsupported"]
        stats[rel]={"source_sha256":source_sha,"facts_sha256":sha(n_fact),"syntax_sha256":sha(n_syn),
                    "old_semantic_fields_identical":not local_errors,
                    "expressions":len(new_f["expressions"]),"conditions":len(new_f["conditions"]),
                    "previous_unsupported_expressions":len(old_unsupported),
                    "new_projected_expressions":len(projected),
                    "new_unsupported_expressions":sum(x["kind"]=="unsupported" for x in new_s["expressions"]),
                    "gate_errors":local_errors}
        errors += [f"{rel}: {e}" for e in local_errors]
        entries.append({"relative":rel,"source":str((source/rel).resolve()),
                        "facts":str(n_fact.resolve()),"facts_sha256":sha(n_fact),
                        "syntax":str(n_syn.resolve()),"syntax_sha256":sha(n_syn)})
        bundle_entries.append({"relative":rel,"facts":n_fact.relative_to(out).as_posix(),
                               "syntax":n_syn.relative_to(out).as_posix(),
                               "facts_sha256":sha(n_fact),"syntax_sha256":sha(n_syn)})
    manifest={"version":1,"workspace_root":str(source),"workspace_sha256":WORKSPACE,
              "exporter_sha256":exe_sha,"adapter_patch_sha256":patch_sha,"compiler_sha":PIN,"schema_revision":1,
              "files":sorted(entries,key=lambda r:r["relative"])}
    report={"manifest":manifest,"stats":stats,"gate_errors":errors}
    print(json.dumps(report,ensure_ascii=False,indent=2))
    if errors:raise SystemExit(1)
    (out/"native-manifest.json").write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+"\n")
    bundle={"schema":1,"compiler_sha":PIN,"workspace_sha256":WORKSPACE,
            "adapter_patch_sha256":patch_sha,"exporter_sha256":exe_sha,
            "files":sorted(bundle_entries,key=lambda r:r["relative"])}
    (out/"reports.json").write_text(json.dumps(bundle,ensure_ascii=False,indent=2)+"\n")
    (out/"all-five-comparison.json").write_text(json.dumps(report,ensure_ascii=False,indent=2)+"\n")
if __name__=="__main__":main()
