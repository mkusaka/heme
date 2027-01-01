
#!/usr/bin/env python3
"""Prepare the exact Switchblade v0.1.25 static instance source projection.
No compiler query, package fetch, application execution, or native link.
"""
from pathlib import Path
import argparse,hashlib,json,os,shutil,stat,subprocess,time

PIN="c3b7430d145ebedb7248e0b92a86780d14c8c211"
SWITCH="2398cb866bc79787ecbebb255540b96c3591e1c4"
OLD_WS="73a704069dbae17c4ffa41dc9f6affe6acb0b31bfd1dc5043742bb6131ad37bb"
PROJECTION_WS="913dcb55782987d8e1cbff91fbcaffc08ad74278b19132eeb3770b427a60128e"
ENTRY="switchblade.main"
FILES=("libs/switchblade_host/host.blood","libs/ui/host_abi.blood","src/host/app_services.blood",
       "src/main.blood","src/search/index_walk.blood")
ADDITIVE_WORKSPACE=b'Workspace { toolchain: "0.0.28", members: ["std", "libs/*", "src", "dev"] }\n'

def need(x,m):
    if not x:raise ValueError(m)
def sha(p):
    with p.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def objsha(x):
    return hashlib.sha256(json.dumps(x,sort_keys=True,separators=(",",":"),ensure_ascii=True).encode()).hexdigest()
def read(p):return json.loads(p.read_bytes())
def write(p,v):
    with p.open("x",encoding="utf-8") as f:json.dump(v,f,sort_keys=True,indent=2);f.write("\n")
def canonical_dir(p):
    need(p.is_absolute() and p.resolve(strict=True)==p and p.is_dir(),"noncanonical directory: "+str(p));return p
def pinned(p,h):
    need(p.is_absolute() and p.resolve(strict=True)==p and p.is_file() and not p.is_symlink() and
         len(h)==64 and sha(p)==h,"unpinned regular input: "+str(p));return p
def relpath(s):
    need(isinstance(s,str) and s and not s.startswith("/") and "\\" not in s and
         all(x not in ("",".","..") for x in s.split("/")),"unsafe relative path")
    return s
def manifest(root,skip_git=False):
    canonical_dir(root);out={}
    for d,dirs,files in os.walk(root,followlinks=False):
        b=Path(d)
        for name in list(dirs):
            p=b/name;need(not p.is_symlink(),"directory symlink: "+str(p))
            if skip_git and b==root and name==".git":dirs.remove(name)
        for name in files:
            p=b/name;need(stat.S_ISREG(p.lstat().st_mode) and not p.is_symlink(),"nonregular file: "+str(p))
            out[relpath(p.relative_to(root).as_posix())]=sha(p)
    return out
def workspace_digest(files):
    return objsha({k:v for k,v in files.items() if k.endswith(".blood") or k=="package.lock" or k.endswith("/package.lock")})
def copied(source,target,expected,skip_git=False):
    target.mkdir()
    for rel,h in sorted(expected.items()):
        src=source/relpath(rel);dst=target/rel
        need(src.resolve(strict=True)==src and src.is_file() and sha(src)==h,"copy source drift: "+rel)
        dst.parent.mkdir(parents=True,exist_ok=True)
        need(not dst.exists(),"duplicate target")
        shutil.copy2(src,dst,follow_symlinks=False)
        need(sha(dst)==h and (src.stat().st_dev,src.stat().st_ino)!=(dst.stat().st_dev,dst.stat().st_ino),
             "not independent exact copy: "+rel)
    need(manifest(target)==expected,"copy manifest mismatch")
    need(manifest(source,skip_git=skip_git)==expected,"source drift during copy")
def gitenv(git):
    path=":".join(dict.fromkeys([str(git.parent),"/usr/bin","/bin"]))
    need(Path(shutil.which("git",path=path)).resolve(strict=True)==git,"PATH Git is not pinned executable")
    return {"PATH":path,"LC_ALL":"C","GIT_CONFIG_NOSYSTEM":"1","GIT_CONFIG_GLOBAL":"/dev/null",
            "GIT_CONFIG_SYSTEM":"/dev/null","GIT_ALLOW_PROTOCOL":"file","GIT_NO_LAZY_FETCH":"1",
            "GIT_TERMINAL_PROMPT":"0","GIT_NO_REPLACE_OBJECTS":"1"}
def gitout(git,root,args,env):
    return subprocess.check_output([str(git),"-C",str(root),*args],env=env,timeout=25,stdin=subprocess.DEVNULL)
def committed(git,root,prefix,env):
    rows={}
    raw=gitout(git,root,["ls-tree","-r","-z","--full-tree","HEAD","--",prefix],env)
    for line in raw.split(b"\0"):
        if not line:continue
        meta,path=line.split(b"\t",1);mode,kind,obj=meta.decode("ascii").split(" ")
        rel=relpath(path.decode("utf-8"))
        need(mode in ("100644","100755") and kind=="blob" and len(obj)==40,"nonregular committed Git blob: "+rel)
        p=root/rel
        need(p.resolve(strict=True)==p and p.is_file() and not p.is_symlink(),"committed worktree path not regular")
        b=p.read_bytes()
        oid=hashlib.sha1(b"blob "+str(len(b)).encode()+b"\0"+b).hexdigest()
        need(oid==obj,"committed worktree blob drift: "+rel)
        need(rel not in rows,"duplicate committed path")
        rows[rel]=hashlib.sha256(b).hexdigest()
    return rows
def prepare(a):
    stage=canonical_dir(a.checked_stage);cache=canonical_dir(a.package_cache);blood=canonical_dir(a.blood_source)
    git=pinned(a.git,a.git_sha);env=gitenv(git)
    out=a.out
    need(out.is_absolute() and not out.exists() and out.parent.resolve(strict=True)==out.parent,"fresh canonical output required")
    for p in (stage,cache,blood,git.parent):
        need(not out.is_relative_to(p) and not p.is_relative_to(out),"output overlaps input")
    receipt=read(pinned(stage/"receipt.json",a.stage_receipt_sha))
    need(receipt.get("status")=="workspace-checked" and receipt.get("origin")=="live-original-workspace-check" and
         receipt.get("checked") is True and receipt.get("checked_live") is True and receipt.get("rust_ready") is False and
         receipt.get("cargo_check") is False and receipt.get("frozen_packages") is True and receipt.get("exit_code")==0,
         "not an actual frozen original workspace check")
    need(receipt["revision"]==SWITCH and receipt["compiler_sha"]==PIN and receipt["workspace_sha256"]==OLD_WS and
         receipt["tracked_files"]==1586 and len(receipt["checked_packages"])==16 and receipt["definitions"]==20576,
         "not the pinned historical Switchblade workspace")
    inputs=read(pinned(stage/"inputs.json",receipt["inputs_sha256"]))
    need(inputs["revision"]==SWITCH and inputs["compiler_sha"]==PIN and inputs["workspace_sha256"]==OLD_WS,
         "workspace input receipt drift")
    raw=read(pinned(stage/"workspace-check.json",receipt["checker_sha256"]))
    pinned(stage/"workspace-check.stderr",receipt["checker_stderr_sha256"])
    need(raw["ok"] is True and raw["diagnostics"]==[] and raw["packages"]==receipt["checked_packages"] and
         raw["defs"]==receipt["definitions"] and raw["bindings"]==receipt["bindings"],"original check raw mismatch")
    for check in receipt["fetch_checks"]:
        n=check["name"];need(n in {"fetch","fetch-frozen","fetch-frozen-after-check"} and check["exit_code"]==0,"not offline successful fetch")
        pinned(stage/(n+".json"),check["stdout_sha256"])
        pinned(stage/(n+".stderr"),check["stderr_sha256"])
    need(len(receipt["fetch_checks"])==3,"incomplete frozen fetch checks")
    root=canonical_dir(stage/"pinned")
    original=inputs["original_file_sha256"]
    need(len(original)==1586 and manifest(root,skip_git=True)==original and workspace_digest(original)==OLD_WS and
         objsha(original)==receipt["staged_tree_sha256"],"original Git source staged bytes differ")
    need(set(inputs["original_file_modes"])==set(original) and
         set(inputs["original_file_modes"].values())<={"100644","100755"},"original committed mode manifest mismatch")
    need(gitout(git,blood,["rev-parse","HEAD"],env).decode().strip()==PIN and
         gitout(git,blood,["rev-parse","--show-object-format"],env).decode().strip()=="sha1",
         "official Blood provider pin mismatch")
    std_all=committed(git,blood,"std",env)
    std={k:v for k,v in std_all.items() if k.endswith(".blood")}
    need(len(std)==681 and "std/package.blood" in std and not set(std)&set(original),"unexpected official std projection")
    # Independently bind every authoritative provider-package cache byte to the
    # exact pinned local Git blobs, excluding nested locked package roots.
    cache_files=manifest(cache); essential={}
    locked=receipt["workspace"]["locked"]
    need(set(locked)=={"crypto","crypto.awslc"},"unexpected locked provider package set")
    prefixes={relpath(x["path"]) for x in locked.values()}
    for row in locked.values():
        p=relpath(row["path"]);directory=row["hash"].removeprefix("blake3:")
        need(row["commit"]==PIN and len(directory)==64 and row["hash"]=="blake3:"+directory,"provider lock pin mismatch")
        files=committed(git,blood,p,env)
        nested=[x for x in prefixes if x.startswith(p+"/")]
        expected={k[len(p)+1:]:v for k,v in files.items() if not any(k.startswith(n+"/") for n in nested)}
        actual={k[len(directory)+1:]:v for k,v in cache_files.items() if k.startswith(directory+"/")}
        need(expected==actual and expected,"authoritative provider cache differs from committed blobs")
        essential.update({directory+"/"+k:v for k,v in expected.items()})
    for slot,info in receipt["native_slots"].items():
        need(slot==info["archive_sha256"] and info["target"]=="linux-x64" and len(slot)==64,"unexpected native archive identity")
        expected=info["file_sha256"];prefix="native/"+slot+"/"
        actual={k[len(prefix):]:v for k,v in cache_files.items() if k.startswith(prefix)}
        need(expected==actual and len(expected)==info["files"] and objsha(expected)==info["file_hashes_sha256"],"native slot differs")
        essential.update({prefix+k:v for k,v in expected.items()})
    need(len(essential)==119,"authoritative cache file count differs")
    mirror=cache/"git"/(receipt["mirror_key"]+".git")
    need(gitout(git,canonical_dir(mirror),["rev-parse","HEAD"],env).decode().strip()==PIN,
         "locked mirror does not retain provider commit")
    need(a.entry==ENTRY and tuple(a.file)==FILES,"only exact pinned full-entry source set supported by this preparation recipe")
    start=time.monotonic();out.mkdir()
    dst=out/"pinned"
    copied(root,dst,original,skip_git=True)
    (dst/"workspace.blood").write_bytes(ADDITIVE_WORKSPACE)
    for rel,h in sorted(std.items()):
        src=blood/rel;dest=dst/rel;dest.parent.mkdir(parents=True,exist_ok=True)
        need(not dest.exists(),"std overwrite")
        shutil.copy2(src,dest,follow_symlinks=False)
        need(sha(dest)==h and sha(src)==h,"std byte drift")
    projection=manifest(dst)
    expected={**original,**std,"workspace.blood":hashlib.sha256(ADDITIVE_WORKSPACE).hexdigest()}
    need(projection==expected and len(projection)==2267 and workspace_digest(projection)==PROJECTION_WS,
         "exact historical projected workspace digest differs")
    need(projection["package.lock"]==original["package.lock"],"original package lock changed")
    copied(cache,out/"pkgs",cache_files)
    need(manifest(root,skip_git=True)==original and sha(git)==a.git_sha and
         sha(stage/"receipt.json")==a.stage_receipt_sha and manifest(cache)==cache_files,
         "protected input changed")
    m={"schema":1,"kind":"static-instance-projection","target":"full-entry",
       "entry":a.entry,"files":a.file,"compiler_pin":PIN,"source_revision":SWITCH,
       "workspace_sha256":PROJECTION_WS,"original_workspace_sha256":OLD_WS,
       "source_stage_receipt_sha256":a.stage_receipt_sha,"source_stage_inputs_sha256":receipt["inputs_sha256"],
       "source_stage_checker_sha256":receipt["checker_sha256"],"source_stage_checked_packages":receipt["checked_packages"],
       "source_stage_definitions":receipt["definitions"],"package_lock_sha256":original["package.lock"],
       "workspace_manifest_original_sha256":original["workspace.blood"],
       "workspace_manifest_projected_sha256":projection["workspace.blood"],
       "frozen_source_files":projection,"frozen_cache_files":cache_files,
       "essential_cache_files":essential,"git_sha256":a.git_sha,
       "std_file_count":len(std),"copy_seconds":time.monotonic()-start,
       "host_executed":False,"native_linked":False,"static_query_executed":False}
    write(out/"projection.json",m)
    print(json.dumps({"projection_sha256":sha(out/"projection.json"),"workspace_sha256":PROJECTION_WS,
                      "source_files":len(projection),"cache_files":len(cache_files),
                      "authoritative_cache_files":len(essential),"copy_seconds":m["copy_seconds"]}))

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--checked-stage",type=Path,required=True)
    p.add_argument("--stage-receipt-sha",required=True)
    p.add_argument("--package-cache",type=Path,required=True)
    p.add_argument("--blood-source",type=Path,required=True)
    p.add_argument("--git",type=Path,required=True);p.add_argument("--git-sha",required=True)
    p.add_argument("--out",type=Path,required=True)
    p.add_argument("--entry",default=ENTRY)
    p.add_argument("--file",action="append",default=None)
    a=p.parse_args()
    if a.file is None:a.file=list(FILES)
    prepare(a)
if __name__=="__main__":main()
