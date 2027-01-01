
"""Revalidate a retained actual static instance result with an explicit reviewed reader.
The underlying materializer/instance adapter source must still be the exact rev3 patch.
"""
import argparse,hashlib,importlib.util,json,stat,os,time
from pathlib import Path

HERE=Path(__file__).resolve().parent
PATCH="a8933808797b019c8b988001a6d598cb07211971eafce7746b135bbdb40fcb8c"
PIN="c3b7430d145ebedb7248e0b92a86780d14c8c211"

def need(x,m):
    if not x:raise ValueError(m)

def sha(p):
    with p.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def objsha(x):
    return hashlib.sha256(json.dumps(x,sort_keys=True,separators=(",",":"),ensure_ascii=True).encode()).hexdigest()
def read(p):return json.loads(p.read_bytes())
def source_manifest(root):
    need(root.resolve(strict=True)==root,"noncanonical source root")
    out={}
    for d,dirs,files in os.walk(root,followlinks=False):
        base=Path(d)
        for n in list(dirs):
            p=base/n;need(not p.is_symlink(),"source directory symlink")
            if base==root and n==".git":dirs.remove(n)
        for n in files:
            p=base/n
            need(stat.S_ISREG(p.lstat().st_mode) and not p.is_symlink(),"nonregular source file")
            out[p.relative_to(root).as_posix()]=sha(p)
    return out

def reviewed_regular(path,expected):
    need(path.is_absolute() and path.resolve(strict=True)==path and path.is_file() and not path.is_symlink()
         and len(expected)==64 and sha(path)==expected,"reviewed regular tool/patch hash mismatch")
    return path

def run_gate(run,mode,compiler,out,reader,reader_sha,patch,patch_sha,gate):
    need(run.is_absolute() and run.resolve(strict=True)==run,"canonical absolute run required")
    need(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and
         not out.exists() and not out.is_relative_to(run),"fresh output outside retained run required")
    need(patch_sha==PATCH,"this strict gate admits only the reviewed rev3 adapter patch")
    reviewed_regular(reader,reader_sha);reviewed_regular(patch,patch_sha)
    need(gate.is_absolute() and gate.resolve(strict=True)==gate and gate.is_dir(),"canonical reviewed gate directory")
    q=run/mode
    ip,old,raw,command=run/"input.json",q/"result.json",q/"stdout.json",q/"command.json"
    baseline=read(ip);r=read(old);cmd=read(command)
    rawhash=sha(raw);oldhash=sha(old);inputhash=sha(ip);commandhash=sha(command)
    need(r["stdout_sha256"]==rawhash and r["exit_code"]==0 and r["guard"] is None
         and all(r["immutable_inputs"].values()),"not actual successful static producer or input drift")
    need(r["host_executed"] is False and r["native_linked"] is False
         and r["static_query_executed"] is True,"not query only")
    need(baseline["reader_sha256"]==reader_sha and baseline["adapter_sha256"]==patch_sha
         and baseline["compiler_pin"]==PIN and r["immutable_inputs"]["reader_exact"]
         and r["immutable_inputs"]["patch_exact"],"not explicit reviewed actual reader/adapter evidence")
    if "reader_path" in baseline:need(baseline["reader_path"]==str(reader),"actual reader path receipt differs")
    if "adapter_path" in baseline:need(baseline["adapter_path"]==str(patch),"actual adapter path receipt differs")
    suffix=[str(reader),str(q/"root"),str(q/"db"),"--instances",baseline["entry"],*baseline["files"]]
    need(cmd["argv"][-len(suffix):]==suffix,"actual reader command/entry/file identity mismatch")
    manifest=source_manifest(q/"root")
    need(manifest==baseline["frozen_source_files"],"full exact staged source changed")
    inst=gate/"validate-instance-proof-detached.py";place=gate/"validate-place-contract-instance-detached.py"
    validator_hashes={"instance":sha(inst),"place":sha(place)}
    need(validator_hashes=={"instance":"322d90d87614f76a002feb0b2990c2e69562e53a2cdd0c25f071f52fea237e73",
                            "place":"e54029f03834309a4b8b0ded8dd1b48e3bb8537fbf84a259267ceccb388fdf9f"},
         "unreviewed independent validator code")
    base={"schema":1,"kind":"instance-detached-revalidation",
          "raw_sha256":rawhash,"run_result_sha256":oldhash,"input_sha256":inputhash,
          "workspace_sha256":baseline["workspace_sha256"],"source_manifest_sha256":objsha(manifest),
          "compiler_pin":PIN,"reader_sha256":reader_sha,"adapter_sha256":patch_sha,
          "reviewed_reader_digest_rechecked":True,"reviewed_patch_digest_rechecked":True,
          "command_sha256":commandhash,
          "validator_sha256":validator_hashes,"revalidator_script_sha256":sha(Path(__file__).resolve()),
          "original_proof":r["proof"],"native_linked":False,"host_executed":False,
          "static_query_reexecuted":False,"complete_application_conversion_claim":False}
    start=time.monotonic()
    try:
        d=read(raw)
        need(d["entry"]==baseline["entry"] and sorted(x["file"] for x in d["source_files"])==sorted(baseline["files"]),
             "entry/source selection drift")
        spec=importlib.util.spec_from_file_location("instance_detached_gate",inst)
        m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
        val=m.verify(d,q/"root",compiler)
        need(sha(raw)==rawhash and sha(old)==oldhash and sha(ip)==inputhash and sha(command)==commandhash and
             source_manifest(q/"root")==manifest and sha(inst)==validator_hashes["instance"]
             and sha(place)==validator_hashes["place"] and sha(reader)==reader_sha and
             sha(patch)==patch_sha,"raw, tool, source, or validator drift during gate")
        base.update(accepted_report=True,validation=val,
                    source_evidence_sha256=objsha(val["materializer_and_pack_source_evidence"]),
                    all_reported_instances_checked=val["unavailable_instances"]==0)
        rc=0
    except Exception as e:
        base.update(accepted_report=False,error=type(e).__name__+": "+str(e))
        rc=1
    base["validation_wall_seconds"]=time.monotonic()-start
    with out.open("x",encoding="utf-8") as f:json.dump(base,f,sort_keys=True,indent=2);f.write("\n")
    print(json.dumps({k:base[k] for k in ("accepted_report","validation_wall_seconds","raw_sha256","run_result_sha256")}))
    return rc

def main():
    a=argparse.ArgumentParser()
    a.add_argument("--run",type=Path,required=True)
    a.add_argument("--mode",choices=["cold","warm"],default="cold")
    a.add_argument("--compiler-source",type=Path,required=True)
    a.add_argument("--out",type=Path,required=True)
    a.add_argument("--reader",type=Path,required=True)
    a.add_argument("--reader-sha",required=True)
    a.add_argument("--patch",type=Path,required=True)
    a.add_argument("--patch-sha",required=True)
    a.add_argument("--gate",type=Path,required=True)
    q=a.parse_args()
    raise SystemExit(run_gate(q.run,q.mode,q.compiler_source,q.out,q.reader,q.reader_sha,q.patch,q.patch_sha,q.gate))

if __name__=="__main__":main()
