
#!/usr/bin/env python3
"""Portable Linux guard/projection/profile contract controls; no Blood query."""
from pathlib import Path
import importlib.util,hashlib,json,shutil,struct,tempfile,types,os

HERE=Path(__file__).resolve().parent
def load(n):
    s=importlib.util.spec_from_file_location(n,HERE/(n+".py"))
    m=importlib.util.module_from_spec(s);s.loader.exec_module(m);return m

def refuses(fn):
    try:fn()
    except (ValueError,RuntimeError):return True
    raise AssertionError("expected fail-closed refusal")

def main():
    m=load("profile_static_instance");p=load("prepare_instance_projection")
    controls=[]
    with tempfile.TemporaryDirectory(prefix="blood2rs-perf-unit-") as tmp:
        root=Path(tmp).resolve()
        # Documented helper protocol fixture only (not real sampled addresses).
        q=root/"samples.pcs"
        def sample(pid=77,interval=10000,count=3,completed=3,magic=b"B2RSP01\x00"):
            b=struct.pack("<8s6Q",magic,pid,interval,0,250000,completed,0)+struct.pack("<"+"Q"*count,*range(1,count+1))+bytes((250000-count)*8)
            q.write_bytes(b)
        sample()
        a=m.profile_snapshot(q,77,None,.03)
        assert a["usable"] and a["nonzero_pc_samples"]==3 and a["approximate_cpu_coverage"]==1
        controls.append("valid_synthetic_profile_protocol")
        assert not m.profile_snapshot(q,78,None,.03)["usable"];controls.append("wrong_target_pid")
        sample(interval=20000);assert not m.profile_snapshot(q,77,None,.03)["usable"];controls.append("wrong_interval")
        sample(count=0,completed=0);assert not m.profile_snapshot(q,77,None,.03)["usable"];controls.append("zero_filled_allocation")
        sample(completed=2);assert not m.profile_snapshot(q,77,None,.03)["usable"];controls.append("normal_counter_mismatch")
        assert m.profile_snapshot(q,77,"time",.03)["usable"];controls.append("guarded_partial_one_sample_counter")
        sample(completed=1);assert not m.profile_snapshot(q,77,"time",.03)["usable"];controls.append("guarded_excess_counter_mismatch")
        q.write_bytes(b"bad");assert not m.profile_snapshot(q,77,None,.03)["usable"];controls.append("short_malformed_profile")
        assert not m.profile_snapshot(root/"absent",77,None,.03)["usable"];controls.append("absent_profile")
        sample(magic=b"BADRAW!\x00");assert not m.profile_snapshot(q,77,None,.03)["usable"];controls.append("wrong_magic")
        q.unlink()

        git=Path(shutil.which("git")).resolve()
        env=m.env_for(root,root,root,root,git,4,4,None)
        assert env["BLOOD_JOBS"]=="4" and env["BLOOD_THREADS"]=="4" and "BLOOD_QUERY_CACHE_MB" not in env
        assert env["BLOOD_OFFLINE"]=="1" and env["GIT_ALLOW_PROTOCOL"]=="file" and "LD_PRELOAD" not in env
        assert m.env_for(root,root,root,root,git,1,1,0)["BLOOD_QUERY_CACHE_MB"]=="0"
        controls.append("explicit_offline_env_and_cache_default")
        marker=m.phases(b"b2r_instance_profile phase=prepare_begin elapsed_ns=1\nb2r_instance_profile phase=prepare_end elapsed_ns=1000001\n")
        assert marker["durations"]["prepare"]["seconds"]==.001;controls.append("complete_phase_marker_pair")
        # Actual harmless process guard controls; not a compiler invocation.
        for label,cmd,limit,want,guard in [
            ("true_exit",["/usr/bin/true"],5,0,None),
            ("nonzero_exit",["/usr/bin/false"],5,1,None),
            ("time_guard",["/usr/bin/sleep","10"],.1,-15,"time")]:
            d=root/label;d.mkdir()
            r=m.controlled(cmd,root,{"PATH":"/usr/bin:/bin","LC_ALL":"C"},d,limit,256,1,1)
            assert r["exit_code"]==want and r["guard"]==guard
            assert not m.pgroup_stats(r["pid"])["processes"]
            controls.append(label)
        d=root/"target-env";d.mkdir()
        r=m.controlled(["/usr/bin/env"],root,{"PATH":"/usr/bin:/bin","LC_ALL":"C","LD_PRELOAD":"",
          "B2R_PROFILE_RAW":str(d/"unused"),"PROF_US":"10000","PROF_BIN":"/usr/bin/env",
          "PROF_OUT":str(d/"unused-text"),"PROF_TOP":"200"},d,5,256,1,1)
        c=json.loads((d/"command.json").read_bytes())
        assert r["exit_code"]==0 and "LD_PRELOAD" not in c["env"] and c["argv"][3]=="/usr/bin/env"
        assert "LD_PRELOAD" in c["target_only_profile_env"]
        controls.append("profile_only_target_env")
        # Reviewed synthetic source/cache manifest shape; no program is run.
        src=root/"pinned";src.mkdir();(src/"unit.blood").write_text("namespace fixture\\n")
        (src/"workspace.blood").write_text("Workspace {}\\n")
        cache=root/"cache";cache.mkdir();(cache/"package-index").write_bytes(b"fixture")
        sf=p.manifest(src);cf=p.manifest(cache)
        meta={"schema":1,"kind":"static-instance-projection","compiler_pin":p.PIN,
              "host_executed":False,"native_linked":False,"static_query_executed":False,
              "target":"fixture","entry":"fixture.main","files":["unit.blood"],
              "frozen_source_files":sf,"frozen_cache_files":cf,"essential_cache_files":cf,
              "workspace_sha256":p.workspace_digest(sf)}
        mf=root/"manifest.json";mf.write_text(json.dumps(meta))
        args=types.SimpleNamespace(workspace=src,package_cache=cache,manifest=mf,manifest_sha=p.sha(mf),
                                   target="fixture",entry=None,file=None)
        assert m.fixture(args)[4]==sf;controls.append("reviewed_fixture_stage_identity")
        args.target=None;args.entry="fixture.main";args.file=["unit.blood"]
        assert m.fixture(args)[5]==cf;controls.append("explicit_fixture_source_selection")
        args.file=["wrong.blood"];assert refuses(lambda:m.fixture(args));args.file=["unit.blood"]
        controls.append("selection_mismatch_refused")
        args.manifest_sha="0"*64;assert refuses(lambda:m.fixture(args));args.manifest_sha=p.sha(mf)
        controls.append("manifest_digest_mismatch_refused")
        (src/"unit.blood").write_bytes(b"changed")
        assert refuses(lambda:m.fixture(args));(src/"unit.blood").write_text("namespace fixture\\n")
        controls.append("source_bytes_drift_refused")
        (cache/"package-index").write_bytes(b"changed")
        assert refuses(lambda:m.fixture(args));(cache/"package-index").write_bytes(b"fixture")
        controls.append("cache_bytes_drift_refused")
        (src/"escape.blood").symlink_to(cache/"package-index")
        assert refuses(lambda:p.manifest(src));controls.append("symlink_refused")
        assert refuses(lambda:m.require_output_outside(src/"nested",[src]));controls.append("output_overlap_refused")
    print(json.dumps({"schema":1,"portable_controls":controls,"count":len(controls),
                      "actual_blood_query_executed":False,"actual_application_executed":False},sort_keys=True,indent=2))
if __name__=="__main__":main()
