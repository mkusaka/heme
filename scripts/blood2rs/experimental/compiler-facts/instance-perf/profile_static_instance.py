
from __future__ import annotations
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import resource
import shutil
import signal
import stat
import struct
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
PIN = "c3b7430d145ebedb7248e0b92a86780d14c8c211"
MIB = 1024**2

def need(ok, reason):
    if not ok:
        raise RuntimeError(reason)

def digest(p):
    return hashlib.file_digest(p.open("rb"), "sha256").hexdigest()

def write(p, value):
    with p.open("x", encoding="utf-8") as f:
        json.dump(value, f, sort_keys=True, indent=2)
        f.write("\n")

def read(p):
    return json.loads(p.read_bytes())

def verified_file(p, h):
    need(p.is_absolute() and p.resolve(strict=True) == p and p.is_file()
         and not p.is_symlink() and re.fullmatch("[0-9a-f]{64}", h) is not None
         and digest(p) == h, "unpinned/nonregular tool or receipt: " + str(p))
    return p

def manifest(root, skip_git=False):
    need(root.is_dir() and root.resolve(strict=True) == root, "unsafe directory: " + str(root))
    result = {}
    for base, dirs, files in os.walk(root, followlinks=False):
        base = Path(base)
        for d in list(dirs):
            p = base / d
            need(not p.is_symlink(), "directory symlink: " + str(p))
            if skip_git and base == root and d == ".git":
                dirs.remove(d)
        for name in files:
            p = base / name
            mode = p.lstat().st_mode
            need(stat.S_ISREG(mode) and not p.is_symlink(), "nonregular entry: " + str(p))
            result[p.relative_to(root).as_posix()] = digest(p)
    return result

def compare(actual, expected):
    return {"added": sorted(actual.keys() - expected.keys()),
            "missing": sorted(expected.keys() - actual.keys()),
            "changed": sorted(k for k in actual.keys() & expected.keys()
                              if actual[k] != expected[k])}

def available():
    for line in Path("/proc/meminfo").read_text().splitlines():
        if line.startswith("MemAvailable:"):
            return int(line.split()[1]) * 1024
    raise RuntimeError("MemAvailable absent")

def pgroup_stats(pgid):
    # Separate from rusage: sum currently visible group RSS (not memory deduplication).
    hz = os.sysconf("SC_CLK_TCK")
    page = os.sysconf("SC_PAGE_SIZE")
    cnt = ticks = rss = 0
    for d in Path("/proc").iterdir():
        if not d.name.isdigit():
            continue
        try:
            s = (d / "stat").read_text().rsplit(")", 1)[1].split()
            if int(s[2]) != pgid:
                continue
            cnt += 1
            ticks += int(s[11]) + int(s[12])
            rss += max(0, int(s[21])) * page
        except (OSError, ValueError, IndexError):
            continue
    return {"processes": cnt, "live_cpu_seconds": ticks / hz, "rss_bytes": rss}

def controlled(cmd, cwd, env, where, limit, as_mib, ram_floor, disk_floor):
    # No shell expansion; scope the guard to this subprocess's private process group.
    start = time.monotonic()
    base_env = dict(env)
    target_env = {}
    if "LD_PRELOAD" in base_env:
        # The official helper intentionally clears preload variables after initialization.
        # Do not preload it into prlimit, env, or any helper process before the reader.
        for key in ("LD_PRELOAD", "B2R_PROFILE_RAW", "PROF_US", "PROF_OUT", "PROF_BIN", "PROF_TOP"):
            if key in base_env:
                target_env[key] = base_env.pop(key)
    argv = ["/usr/bin/prlimit", "--as=" + str(as_mib*MIB), "--"]
    if target_env:
        argv += ["/usr/bin/env", *(f"{key}={value}" for key,value in target_env.items())]
    argv += cmd
    write(where / "command.json", {"argv": argv, "env": base_env,
                                     "target_only_profile_env": target_env, "cwd": str(cwd),
                                     "timeout_seconds": limit, "ram_floor_mib": ram_floor,
                                     "disk_floor_mib": disk_floor})
    need(available() >= ram_floor*MIB and shutil.disk_usage(where).free >= disk_floor*MIB,
         "preflight resource guard")
    reason = None
    peak = 0
    term_at = None
    killed = False
    ended = None
    previous = resource.getrusage(resource.RUSAGE_CHILDREN)
    with (where/"stdout.json").open("xb") as stdout, (where/"stderr.log").open("xb") as stderr, \
         (where/"progress.jsonl").open("x", encoding="utf-8") as log:
        proc = subprocess.Popen(argv, cwd=cwd, env=base_env, stdin=subprocess.DEVNULL,
                                stdout=stdout, stderr=stderr, start_new_session=True)
        try:
            while True:
                elapsed = time.monotonic() - start
                mem, disk = available(), shutil.disk_usage(where).free
                ps = pgroup_stats(proc.pid)
                peak = max(peak, ps["rss_bytes"])
                row = {"elapsed_seconds": elapsed, "mem_available_bytes": mem,
                       "disk_free_bytes": disk, "pid": proc.pid, **ps}
                log.write(json.dumps(row, sort_keys=True) + "\n")
                log.flush()
                rc = proc.poll()
                if rc is not None:
                    ended = rc
                    break
                if reason is None:
                    reason = ("time" if elapsed >= limit else
                              "memory" if mem < ram_floor*MIB else
                              "disk" if disk < disk_floor*MIB else None)
                    if reason:
                        term_at = time.monotonic()
                        try: os.killpg(proc.pid, signal.SIGTERM)
                        except ProcessLookupError: pass
                elif not killed and time.monotonic() - term_at >= 3:
                    killed = True
                    try: os.killpg(proc.pid, signal.SIGKILL)
                    except ProcessLookupError: pass
                time.sleep(0.5)
        except BaseException:
            try: os.killpg(proc.pid, signal.SIGTERM)
            except ProcessLookupError: pass
            try: proc.wait(timeout=3)
            except subprocess.TimeoutExpired:
                try: os.killpg(proc.pid, signal.SIGKILL)
                except ProcessLookupError: pass
                proc.wait()
            raise
    last = resource.getrusage(resource.RUSAGE_CHILDREN)
    return {"wall_seconds": time.monotonic()-start, "exit_code": ended,
            "exit_signal": -ended if ended < 0 else None, "guard": reason,
            "sigkill_escalated": killed, "pid": proc.pid,
            "sampled_group_peak_rss_bytes": peak,
            "child_user_cpu_seconds": last.ru_utime - previous.ru_utime,
            "child_sys_cpu_seconds": last.ru_stime - previous.ru_stime,
            # ru_maxrss is cumulative across child processes; not a per-run peak.
            "children_cumulative_maxrss_kib": last.ru_maxrss}

def phases(raw):
    marks, summaries, malformed = {}, [], []
    for ln in raw.splitlines():
        if not ln.startswith(b"b2r_instance_profile "):
            continue
        m = re.fullmatch(rb"b2r_instance_profile phase=([a-z_]+) elapsed_ns=([0-9]+)", ln)
        if m:
            name, ns = m.group(1).decode(), int(m.group(2))
            marks.setdefault(name, []).append(ns)
        elif ln.startswith(b"b2r_instance_profile summary="):
            try: summaries.append(json.loads(ln.split(b"=", 1)[1]))
            except ValueError: malformed.append(ln.decode("utf-8", errors="replace"))
        else:
            malformed.append(ln.decode("utf-8", errors="replace"))
    pairs = {}
    for k in ("identity", "prepare", "report", "serialize", "discover", "capture",
              "stage", "ingest_roots", "inspect"):
        a, b = marks.get(k + "_begin", []), marks.get(k + "_end", [])
        if len(a) == len(b) == 1 and b[0] >= a[0]:
            pairs[k] = {"seconds": (b[0]-a[0])/1e9,
                        "clock_origin": "prepare" if k in
                        {"discover","capture","stage","ingest_roots","inspect"} else "entry"}
    return {"markers_present": bool(marks), "markers_ns": marks, "durations": pairs,
            "summaries": summaries, "malformed_profile_lines": malformed}

def profile_snapshot(path,pid,guard,cpu_seconds):
    # Private diagnostic helper's documented raw protocol. Do not confuse a
    # zero-filled allocation, wrong PID, inherited helper, or malformed file
    # with usable compiler samples. This result is separate from query guard.
    try:
        need(path.is_file() and not path.is_symlink() and path.resolve(strict=True)==path,
             "profile raw regular file is missing")
        b=path.read_bytes();h=hashlib.sha256(b).hexdigest()
        need(len(b)==56+250000*8 and sys.byteorder=="little","profile raw length/endianness mismatch")
        magic,actual_pid,interval,base,capacity,completed,dropped=struct.unpack_from("<8s6Q",b)
        need(magic==b"B2RSP01\0" and actual_pid==pid and interval==10000 and capacity==250000,
             "profile raw protocol/PID/interval mismatch")
        count=sum(x[0]!=0 for x in struct.iter_unpack("<Q",memoryview(b)[56:]))
        need(0<count<=capacity and completed<=capacity,"profile raw has no usable samples")
        # A guard may stop the process between releasing one PC and incrementing
        # its counter; do not pretend that final counters were serialized.
        need(completed==count if guard is None else 0<=count-completed<=1,
             "profile raw completion counter mismatch")
        need(digest(path)==h,"profile raw changed while inspecting")
        estimate=count*interval/1e6
        return {"usable":True,"raw_sha256":h,"raw_bytes":len(b),"target_pid":actual_pid,
                "interval_us":interval,"nonzero_pc_samples":count,"header_completed":completed,
                "header_dropped":dropped,"partial_guarded":guard is not None,
                "sampled_cpu_estimate_seconds":estimate,"approximate_cpu_coverage":
                    estimate/cpu_seconds if cpu_seconds>0 else None}
    except Exception as e:
        return {"usable":False,"error":type(e).__name__+": "+str(e),"partial_guarded":guard is not None}

def oracle(raw, src, entry, files, validators):
    # Use previously shipped independent compiler proof validator, not just parseability.
    try:
        report = json.loads(raw)
        need(report.get("entry")==entry, "wrong entry")
        need(sorted(x["file"] for x in report["source_files"]) == sorted(files),
             "wrong source selection")
        sys.path.insert(0, str(validators))
        try:
            spec = importlib.util.spec_from_file_location("instance_gate", validators/"validate-instance-proof-rev2.py")
            v = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(v)
            result = v.verify(report, src)
        finally:
            sys.path.pop(0)
        # Do not elevate unavailable/partial products into a complete translation.
        return {"accepted_report": True, "validation": result,
                "all_reported_instances_checked": result.get("unavailable_instances")==0,
                "complete_application_conversion_claim": False}
    except Exception as e:
        return {"accepted_report": False, "error": type(e).__name__ + ": " + str(e),
                "complete_application_conversion_claim": False}

def fixture(a):
    src=a.workspace
    pkg=a.package_cache
    meta=read(verified_file(a.manifest,a.manifest_sha))
    need(meta.get("schema")==1 and meta.get("kind")=="static-instance-projection"
         and meta.get("compiler_pin")==PIN and meta.get("host_executed") is False
         and meta.get("native_linked") is False and meta.get("static_query_executed") is False,
         "not a reviewed static source projection")
    need(src.is_absolute() and src.resolve(strict=True)==src and src.is_dir()
         and pkg.is_absolute() and pkg.resolve(strict=True)==pkg and pkg.is_dir(),
         "explicit canonical workspace/cache paths required")
    if a.target is not None:
        need(a.target==meta["target"] and a.entry is None and not a.file,
             "pinned manifest target or explicit entry/files, not both")
        entry,files=meta["entry"],tuple(meta["files"])
    else:
        need(a.entry is not None and a.file,"explicit entry and file selection required")
        entry,files=a.entry,tuple(a.file)
        need(entry==meta["entry"] and files==tuple(meta["files"]),
             "explicit entry/files differ from reviewed source selection")
    need(re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*(\.[A-Za-z_][A-Za-z0-9_]*)+",entry) is not None,
         "invalid explicit qualified function root")
    expect=meta["frozen_source_files"];cache=meta["frozen_cache_files"]
    essential=meta["essential_cache_files"]
    need(len(set(files))==len(files) and all(f in expect and f.endswith(".blood")
         and not f.startswith("/") and "\\" not in f
         and all(x not in ("",".","..") for x in f.split("/")) for f in files),
         "invalid selected source files")
    need(manifest(src)==expect,"frozen workspace byte drift")
    need(manifest(pkg)==cache and all(cache.get(k)==v for k,v in essential.items()),
         "frozen locked cache byte drift")
    ws=hashlib.sha256(json.dumps({k:v for k,v in expect.items() if k.endswith(".blood") or
        k=="package.lock" or k.endswith("/package.lock")},sort_keys=True,separators=(",",":"),ensure_ascii=True).encode()).hexdigest()
    need(ws==meta["workspace_sha256"],"workspace digest mismatch")
    return src,pkg,entry,files,expect,cache,essential,ws,meta["target"]

def env_for(home, cache, pkgs, tmp, git, jobs=1, threads=1, query_cache_mb=None):
    path=":".join(dict.fromkeys([str(git.parent),"/usr/bin","/bin"]))
    need(Path(shutil.which("git",path=path)).resolve(strict=True)==git,"PATH Git is not pinned tool")
    env = {"PATH": path, "LC_ALL": "C", "HOME": str(home),
            "TMPDIR": str(tmp), "BLOOD_CACHE_DIR": str(cache), "BLOOD_PKG_CACHE": str(pkgs),
            "BLOOD_OFFLINE": "1", "BLOOD_STD_STORE": "0", "BLOOD_TOOLCHAIN": "local",
            "BLOOD_TOOLCHAIN_AUTO": "0", "BLOOD_THREADS": str(threads), "BLOOD_JOBS": str(jobs),
            "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_ALLOW_PROTOCOL": "file", "GIT_NO_LAZY_FETCH": "1",
            "GIT_TERMINAL_PROMPT": "0"}
    if query_cache_mb is not None:
        env["BLOOD_QUERY_CACHE_MB"]=str(query_cache_mb)
    return env

def require_output_outside(out, protected):
    need(out.is_absolute() and not out.exists() and out.parent.resolve(strict=True)==out.parent,
         "fresh absolute non-symlink output required")
    for p in protected:
        need(not out.is_relative_to(p) and not p.is_relative_to(out),
             "output overlaps protected input: " + str(p))

def execute(a):
    src,pkg,entry,files,expect,cache_hashes,essential,ws,target = fixture(a)
    verified_file(a.reader,a.reader_sha)
    verified_file(a.patch,a.patch_sha)
    git=verified_file(a.git,a.git_sha)
    b=a.blood_source
    need(b.is_absolute() and b.resolve(strict=True)==b and b.is_dir(),"canonical official Blood checkout")
    validators=a.validators
    need(validators.is_absolute() and validators.resolve(strict=True)==validators and validators.is_dir(),
         "canonical reviewed validator directory")
    need(a.instance_validator_sha=="fb667a2dd1ec2f00e9114aa5f43f477bf94ba9a9a3450c144ba8fa6f3c73fd45" and
         a.place_validator_sha=="64c9c099312748847e363a3e1144a93bb39112a715102159288d4cb7b07ddf77",
         "this benchmark retains only the reviewed original independent validator")
    instvalidator=verified_file(validators/"validate-instance-proof-rev2.py",a.instance_validator_sha)
    placevalidator=verified_file(validators/"validate-place-contract-supplement.py",a.place_validator_sha)
    gpath=":".join(dict.fromkeys([str(git.parent),"/usr/bin","/bin"]))
    need(subprocess.check_output([str(git),"-C",str(b),"rev-parse","HEAD"],
        env={"PATH":gpath,"LC_ALL":"C","GIT_CONFIG_NOSYSTEM":"1","GIT_CONFIG_GLOBAL":"/dev/null",
             "GIT_ALLOW_PROTOCOL":"file","GIT_NO_LAZY_FETCH":"1","GIT_TERMINAL_PROMPT":"0"},
        text=True,timeout=20).strip()==PIN,"Blood source pin")
    guard_tools={str(p):digest(p) for p in (Path("/usr/bin/prlimit"),Path("/usr/bin/env"))}
    protected=[src,pkg,a.manifest.parent,a.reader.parent,a.patch.parent,b,git.parent,validators]
    if a.profile_helper:
        verified_file(a.profile_helper, a.profile_helper_sha)
        protected.append(a.profile_helper.parent)
    require_output_outside(a.out, protected)
    need(a.timeout>0 and a.as_mib>0 and a.ram_floor_mib>0 and a.disk_floor_mib>0,
         "positive limits required")
    need(1 <= a.jobs <= 8 and 1 <= a.threads <= 8 and
         (a.query_cache_mb is None or 0 <= a.query_cache_mb <= 2048),
         "bounded compiler knobs required")
    knobs={"BLOOD_JOBS":str(a.jobs),"BLOOD_THREADS":str(a.threads)}
    if a.query_cache_mb is not None:
        knobs["BLOOD_QUERY_CACHE_MB"]=str(a.query_cache_mb)
    cache_policy={"explicit_mb":a.query_cache_mb,
                  "resolved_mb":256 if a.query_cache_mb is None else a.query_cache_mb,
                  "default_source":"compiler/query/cache/blobs.blood:DEFAULT_QUERY_CACHE_BYTES=268435456"}
    a.out.mkdir()
    shared = a.out/"external"
    start=time.monotonic()
    shared.mkdir()
    for n in ("home","cache","tmp"): (shared/n).mkdir()
    if pkg: shutil.copytree(pkg, shared/"pkgs", symlinks=False)
    else: (shared/"pkgs").mkdir()
    need(manifest(shared/"pkgs")==cache_hashes,"copied cache drift")
    setup_seconds=time.monotonic()-start
    write(a.out/"input.json", {"target":target,"entry":entry,"files":files,
          "compiler_pin":PIN,"reader_path":str(a.reader),"reader_sha256":a.reader_sha,"adapter_path":str(a.patch),"adapter_sha256":a.patch_sha,
          "git_sha256":a.git_sha,"git_path":str(git),"workspace_sha256":ws,"frozen_source_files":expect,
          "projection_manifest_sha256":a.manifest_sha,"guard_tool_sha256":guard_tools,
          "old_validator_sha256":{"instance":a.instance_validator_sha,"place":a.place_validator_sha},
          "frozen_cache_files":cache_hashes, "cache_setup_seconds":setup_seconds,
          "cache_mode_note":"cold = fresh private db and external caches cloned from pinned fixture; warm = same external caches after prior invocation and fresh private db. OS page cache not controlled.",
          "profile_helper_sha256":a.profile_helper_sha if a.profile_helper else None,
          "compiler_knobs":knobs,"query_cache_policy":cache_policy,
          "native_linked":False, "host_executed":False})
    modes = ["cold", "warm"] if a.mode=="both" else ["cold"]
    if a.stage_only: modes = ["cold"]
    runs=[]
    for mode in modes:
        path=a.out/mode
        path.mkdir()
        t0=time.monotonic()
        copy=path/"root"
        shutil.copytree(src, copy, symlinks=False)
        need(manifest(copy)==expect, "staged source bytes drift")
        env=env_for(shared/"home",shared/"cache",shared/"pkgs",shared/"tmp",git,
                    a.jobs,a.threads,a.query_cache_mb)
        init=subprocess.run([str(git),"init","--quiet","--template="],cwd=copy,env=env,
                            stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,
                            check=False,timeout=10)
        (path/"git-init.stdout").write_bytes(init.stdout)
        (path/"git-init.stderr").write_bytes(init.stderr)
        need(init.returncode==0 and manifest(copy,skip_git=True)==expect, "private Git init drift")
        stage=time.monotonic()-t0
        before_cache=manifest(shared/"pkgs")
        before_external=manifest(shared/"cache")
        need(all(before_cache.get(k)==v for k,v in essential.items()),"provider input drift")
        write(path/"phase-setup.json", {"stage_seconds":stage,"cache_before":before_cache,
              "external_cache_before":before_external,"source_files":expect,"workspace_sha256":ws})
        if a.stage_only:
            write(path/"result.json", {"stage_only":True,"stage_seconds":stage,
                  "static_query_executed":False,"host_executed":False,"native_linked":False})
            break
        if a.phase_markers: env["B2R_INSTANCE_PROFILE"]="1"
        if a.profile_helper:
            rawpath=path/"profile.pcs"
            need(not rawpath.exists(),"profile output must be fresh")
            officialpath=path/"profile.official.txt"
            need(not officialpath.exists(),"official profile output must be fresh")
            env.update(LD_PRELOAD=str(a.profile_helper), B2R_PROFILE_RAW=str(rawpath), PROF_US="10000",
                       PROF_OUT=str(officialpath), PROF_TOP="200", PROF_BIN=str(a.reader))
        result=controlled([str(a.reader),str(copy),str(path/"db"),"--instances",entry,*files],
                          copy,env,path,a.timeout,a.as_mib,a.ram_floor_mib,a.disk_floor_mib)
        result.update({"stage_seconds":stage,"external_cache_setup_seconds":setup_seconds,
              "compiler_knobs":knobs,"query_cache_policy":cache_policy,
              "profile_phases":phases((path/"stderr.log").read_bytes()),
              "stdout_sha256":digest(path/"stdout.json"),"stderr_sha256":digest(path/"stderr.log"),
              "old_fixture_cache_diff":compare(manifest(shared/"pkgs"), cache_hashes),
              "run_cache_diff":compare(manifest(shared/"pkgs"), before_cache),
              "external_cache_diff":compare(manifest(shared/"cache"), before_external),
              "native_linked":False,"host_executed":False,"static_query_executed":True})
        rawpath=path/"profile.pcs"
        if a.profile_helper:
            raw_is_regular=rawpath.is_file() and not rawpath.is_symlink()
            result["profile_raw_sha256"]=digest(rawpath) if raw_is_regular else None
            result["profile_raw_bytes"]=rawpath.stat().st_size if raw_is_regular else 0
            result["profile_snapshot"]=profile_snapshot(rawpath,result["pid"],result["guard"],
                result["child_user_cpu_seconds"]+result["child_sys_cpu_seconds"])
            if result["profile_snapshot"]["usable"]:
                need(result["profile_snapshot"]["raw_sha256"]==result["profile_raw_sha256"],"profile digest drift")
            officialpath=path/"profile.official.txt"
            result["profile_official_sha256"]=digest(officialpath) if officialpath.is_file() and not officialpath.is_symlink() else None
        checks={"source_exact":manifest(copy,skip_git=True)==expect,
                "fixture_exact":manifest(src)==expect,
                "fixture_cache_exact":not pkg or manifest(pkg)==cache_hashes,
                "provider_inputs_exact":all(manifest(shared/"pkgs").get(k)==v for k,v in essential.items()),
                "reader_exact":digest(a.reader)==a.reader_sha,
                "patch_exact":digest(a.patch)==a.patch_sha,
                "git_exact":digest(git)==a.git_sha,
                "projection_manifest_exact":digest(a.manifest)==a.manifest_sha,
                "old_validators_exact":digest(instvalidator)==a.instance_validator_sha and digest(placevalidator)==a.place_validator_sha,
                "guard_tools_exact":all(digest(Path(p))==h for p,h in guard_tools.items()),
                "profile_helper_exact":not a.profile_helper or digest(a.profile_helper)==a.profile_helper_sha}
        result["immutable_inputs"]=checks
        if result["exit_code"]==0 and result["guard"] is None and all(checks.values()):
            result["proof"]=oracle((path/"stdout.json").read_bytes(),copy,entry,files,validators)
        else:
            result["proof"]={"accepted_report":False,"reason":"nonzero exit, guard, or immutable input drift"}
        write(path/"result.json",result)
        runs.append(result)
        print(json.dumps({"mode":mode,"wall_seconds":result["wall_seconds"],"exit_code":result["exit_code"],
             "guard":result["guard"],"proof":result["proof"]}),flush=True)
        if not all(checks.values()): break
        # A guarded/failed run is evidence, not equivalent to a successful warm run.
        if result["guard"]: break
    summary={"stage_only":a.stage_only,"compiler_knobs":knobs,"query_cache_policy":cache_policy,"runs":[{"mode":m,"guard":r["guard"],"exit_code":r["exit_code"],
         "wall_seconds":r["wall_seconds"],"stdout_sha256":r["stdout_sha256"],
         "proof":r["proof"],"profile_snapshot":r.get("profile_snapshot")} for m,r in zip(modes,runs)],
         "cold_warm_raw_equal":len(runs)==2 and runs[0]["stdout_sha256"]==runs[1]["stdout_sha256"]
              and all(r["proof"].get("accepted_report") for r in runs),
         "host_executed":False,"native_linked":False}
    write(a.out/"summary.json",summary)
    successful=(len(runs)==len(modes) and all(r["proof"].get("accepted_report") and
                (not a.profile_helper or r.get("profile_snapshot",{}).get("usable") is True) for r in runs))
    return 0 if a.stage_only or successful else 1

def main():
    ap=argparse.ArgumentParser(description="Pinned static FunctionCone benchmark; no application execution or native link")
    ap.add_argument("--workspace",required=True,type=Path)
    ap.add_argument("--package-cache",required=True,type=Path)
    ap.add_argument("--manifest",required=True,type=Path)
    ap.add_argument("--manifest-sha",required=True)
    ap.add_argument("--blood-source",required=True,type=Path)
    ap.add_argument("--git",required=True,type=Path)
    ap.add_argument("--git-sha",required=True)
    ap.add_argument("--validators",required=True,type=Path)
    ap.add_argument("--instance-validator-sha",required=True)
    ap.add_argument("--place-validator-sha",required=True)
    ap.add_argument("--target",help="explicit reviewed target name from projection manifest")
    ap.add_argument("--entry",help="explicit qualified root; requires exact --file selection")
    ap.add_argument("--file",action="append")
    ap.add_argument("--reader",required=True,type=Path)
    ap.add_argument("--reader-sha",required=True)
    ap.add_argument("--patch",required=True,type=Path)
    ap.add_argument("--patch-sha",required=True)
    ap.add_argument("--out",required=True,type=Path)
    ap.add_argument("--mode",choices=["cold","both"],default="cold")
    ap.add_argument("--timeout",type=int,default=750)
    ap.add_argument("--as-mib",type=int,default=4608)
    ap.add_argument("--ram-floor-mib",type=int,default=4096)
    ap.add_argument("--disk-floor-mib",type=int,default=5120)
    ap.add_argument("--jobs",type=int,default=1,metavar="1..8",
                    help="explicit BLOOD_JOBS (ingest workers)")
    ap.add_argument("--threads",type=int,default=1,metavar="1..8",
                    help="explicit BLOOD_THREADS")
    ap.add_argument("--query-cache-mb","--query-cache-mib",type=int,default=None,metavar="0..2048",
                    help="resident query retention cap (MiB); omit env for pinned default256, 0 disables")
    ap.add_argument("--phase-markers",action="store_true")
    ap.add_argument("--profile-helper",type=Path)
    ap.add_argument("--profile-helper-sha")
    ap.add_argument("--stage-only",action="store_true")
    a=ap.parse_args()
    if not (1<=a.jobs<=8 and 1<=a.threads<=8 and
            (a.query_cache_mb is None or 0<=a.query_cache_mb<=2048)):
        ap.error("jobs/threads must be 1..8; query-cache-mb must be 0..2048")
    need(bool(a.profile_helper)==bool(a.profile_helper_sha),"profile helper/path SHA pair required")
    if (a.target is None)==(a.entry is None):
        ap.error("choose exactly one of pinned --target or explicit --entry/--file")
    raise SystemExit(execute(a))

if __name__=="__main__":
    main()
