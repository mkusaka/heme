#!/usr/bin/env python3
"""Run the actual v7-r5b refusal regression scope; no source tests/app/host.

Only after positive controls on precisely the same pinned pristine inputs.
The emitted report bytes and normal refusal are required; timeouts, signals,
arena traps, missing inputs, or arbitrary nonzero exits are NOT a pass.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import time

from pins import (HERE, PINS_SHA256, dump, fresh, h, need, pin, pins, read,
                  regular, verify_manifest, workspace_digest)

# Historical invocation: 1536 MiB AS, single job, 120 s. Resource failures
# are separate from normal metadata refusals. These are Linux dev guards.
MIB=1024**2
START_RAM=6656*MIB
STOP_RAM=5632*MIB
START_DISK=6144*MIB
STOP_DISK=5120*MIB
AS_BYTES=1536*MIB
WALL_SECONDS=120


def available():
    for line in Path("/proc/meminfo").read_text().splitlines():
        if line.startswith("MemAvailable:"):
            return int(line.split()[1])*1024
    raise RuntimeError("MemAvailable unavailable")


def terminate_group(proc):
    try:
        os.killpg(proc.pid,signal.SIGTERM)
    except ProcessLookupError:
        pass
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(proc.pid,signal.SIGKILL)
        except ProcessLookupError:
            pass
        proc.wait()


def invoke(q, emitter, workspace, mode, manifest, target, root):
    q.mkdir(mode=0o700)
    home=q/"home";temp=q/"tmp";home.mkdir();temp.mkdir()
    need(not target.exists(),"output must not exist")
    need(available()>=START_RAM and shutil.disk_usage(q).free>=START_DISK,
         "resource preflight not met; no native control launched")
    env={"PATH":"/usr/bin:/bin","HOME":str(home),"TMPDIR":str(temp),
         "LC_ALL":"C","BLOOD_OFFLINE":"1","BLOOD_JOBS":"1",
         "BLOOD_THREADS":"1","RUST_BACKTRACE":"0"}
    argv=["/usr/bin/prlimit",f"--as={AS_BYTES}","--",
          "/usr/bin/nice","-n","19",str(emitter),mode,str(manifest),str(target),root]
    # Store exact local command for replay, never checked in or uploaded as
    # part of the public fixtures.
    dump(q/"command.json",{"argv":argv,"env":env,"cwd":str(workspace),
                           "start_ram_bytes":START_RAM,"start_disk_bytes":START_DISK,
                           "stop_ram_bytes":STOP_RAM,"stop_disk_bytes":STOP_DISK,
                           "as_bytes":AS_BYTES,"wall_seconds":WALL_SECONDS})
    start=time.monotonic()
    guard=None
    with (q/"stdout.log").open("xb") as stdout,(q/"stderr.log").open("xb") as stderr:
        proc=subprocess.Popen(argv,env=env,cwd=workspace,stdin=subprocess.DEVNULL,
                              stdout=stdout,stderr=stderr,start_new_session=True)
        try:
            while proc.poll() is None:
                if time.monotonic()-start>WALL_SECONDS:
                    guard="wall_guard"
                elif available()<STOP_RAM:
                    guard="memory_guard"
                elif shutil.disk_usage(q).free<STOP_DISK:
                    guard="disk_guard"
                if guard:
                    terminate_group(proc)
                    break
                time.sleep(0.1)
        except BaseException:
            terminate_group(proc)
            raise
        finally:
            proc.wait()
    z={"exit_code":proc.returncode if proc.returncode>=0 else None,
       "exit_signal":-proc.returncode if proc.returncode<0 else None,
       "guard":guard,"wall_seconds":time.monotonic()-start,
       "stdout_sha256":h(q/"stdout.log"),"stderr_sha256":h(q/"stderr.log"),
       "result_sha256":h(target) if target.is_file() else None}
    dump(q/"result.json",z)
    return z


def normal(z, rc):
    need(z["guard"] is None and z["exit_signal"] is None and z["exit_code"] == rc,
         "actual native command did not reach expected ordinary exit")


def audit(path, expected_sha, p, *, okay, site):
    data=json.loads(read(path,expected_sha))
    root=p["caller"]
    need(data["requested_roots"]==[root] and data["workspace_sha256"]==p["workspace_sha256"]
         and data["semantic_exporter_sha256"]==p["semantic_exporter_sha256"]
         and data["syntax_exporter_sha256"]==p["syntax_exporter_sha256"]
         and data["emission_ok"] is okay and data["rust_verified"] is False,
         "exact audit scope/producer/output contract")
    if okay:
        need(set(data["emitted"])=={root} and not data["diagnostics"],
             "fixture positive audit is clean")
    else:
        need(root not in data["emitted"]
             and any(d["item"]==root and d["file"]==p["target_relative"]
                     and [d["start"],d["end"]]==site and
                     "direct indexed parse_u64 view lacks exact transient/default authority" in d["reason"]
                     for d in data["diagnostics"]),
             "actual emitted-root refusal is at the expected indexed-view boundary")
    return data


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--scope",choices=("original","fixture"),required=True)
    ap.add_argument("--manifest",type=Path,required=True)
    ap.add_argument("--emitter",type=Path,required=True,
                    help="trusted independently built native blood2rs consumer")
    ap.add_argument("--emitter-sha256",required=True)
    ap.add_argument("--out",type=Path,required=True)
    a=ap.parse_args()
    p=pins(a.scope)
    historical=json.loads(read(HERE/"historical-pins.json",PINS_SHA256))
    mpath=regular(a.manifest)
    mhash=h(mpath)
    m=verify_manifest(a.scope,mpath,full_workspace=True)
    w=Path(m["workspace_root"])
    exe=pin(a.emitter,a.emitter_sha256)
    need(os.access(exe,os.X_OK),"native consumer must be executable")
    out=fresh(a.out,(w,HERE,mpath.parent,exe.parent));out.mkdir(mode=0o700)
    root=p["caller"]
    runs=[]
    def immutable():
        pin(exe,a.emitter_sha256)
        pin(mpath,mhash)
        need(verify_manifest(a.scope,mpath,full_workspace=True)==m,
             "pristine manifest/facts/source/Surface changed")
    # Positive control before ever injecting a mutation. Exact historical
    # original scope was not globally convertible, but first indexed site
    # passed and the next non-literal default site was the first refusal.
    qa=out/"positive-audit"
    apath=qa/"audit.json"
    z=invoke(qa,exe,w,"--audit",mpath,apath,root)
    normal(z,0 if a.scope=="fixture" else 1)
    d=audit(apath,p["historical_positive"]["audit_sha256"],p,okay=a.scope=="fixture",
            site=p["historical_positive"].get("next_refusal_site"))
    if a.scope=="original":
        need(min(dg["start"] for dg in d["diagnostics"])==
             p["historical_positive"]["first_diagnostic_start"],
             "baseline no longer reaches the known later refusal")
    runs.append({"control":"pristine-audit","actual":z})
    immutable()
    if a.scope=="fixture":
        qg=out/"positive-generation";t=qg/"generated.rs"
        z=invoke(qg,exe,w,"--manifest",mpath,t,root);normal(z,0)
        text=read(t,p["historical_positive"]["generated_sha256"]).decode("utf-8")
        need("::heme_rt::made::num::parse_u64" in text and text.count(".checked_add(")==1
             and "usize::try_from" in text and ".to_owned(" not in text
             and "String::from" not in text,"exact no implicit-copy emitted fixture")
        runs.append({"control":"pristine-generation","actual":z})
        immutable()
    # Faithful data-only generator asserts each mutation's byte hash.
    mutation_root=out/"mutations"
    subprocess.run([sys.executable,"-B",str(HERE/"mutate.py"),"--scope",a.scope,
                    "--manifest",str(mpath),"--out",str(mutation_root)],
                   check=True,stdout=subprocess.DEVNULL,
                   env={"PATH":"/usr/bin:/bin","LC_ALL":"C","PYTHONDONTWRITEBYTECODE":"1"})
    sm=json.loads(read(mutation_root/"summary.json"))
    need({x["tag"] for x in sm["controls"]}==set(p["cases"]),"exact mutation case set")
    for row in sm["controls"]:
        tag=row["tag"]
        want=p["cases"][tag]
        q=out/("control-"+tag)
        mm=mutation_root/tag/"manifest.json"
        f=pin(mutation_root/tag/"mutated-facts.json",want["mutated_facts_sha256"])
        mx=json.loads(read(mm,row["mutated_manifest_sha256"]))
        expected=json.loads(json.dumps(m))
        entry=next(r for r in expected["files"] if r["relative"]==p["target_relative"])
        entry.update(facts=str(f),facts_sha256=want["mutated_facts_sha256"])
        need(mx==expected,"manifest changed outside one synthetic facts report")
        target=q/("audit.json" if a.scope=="original" else "generated.rs")
        z=invoke(q,exe,w,p["native_mode"],mm,target,root)
        normal(z,want["historical_exit_code"])
        need(z["stderr_sha256"]==want["historical_stderr_sha256"] and
             (q/"stdout.log").stat().st_size==0,
             "same normal-refusal stderr/empty stdout, not a trap/other failure")
        if a.scope=="original":
            audit(target,want["historical_audit_sha256"],p,okay=False,
                  site=p["historical_mutation_site"])
        else:
            need(not target.exists(),"malformed fixture must not write Rust")
        pin(f,want["mutated_facts_sha256"])
        pin(mm,row["mutated_manifest_sha256"])
        immutable()
        runs.append({"control":tag,"synthetic":"one designated facts report only",
                     "mutated_facts_sha256":want["mutated_facts_sha256"],"actual":z})
        print(tag,"actual ordinary refusal",flush=True)
    dump(out/"summary.json",{"status":"actual_native_refusal_controls_pass",
                            "scope":a.scope,"emitter_sha256":a.emitter_sha256,
                            "historical_emitter_byte_identity":
                                a.emitter_sha256==historical["historical_emitter_sha256"],
                            "input_manifest_sha256":mhash,"workspace_sha256":p["workspace_sha256"],
                            "actual_control_count":len(p["cases"]),"runs":runs,
                            "no_source_tests_or_host_or_application_executed":True})
    print("actual native controls PASS",len(p["cases"]))

if __name__=="__main__":
    main()
