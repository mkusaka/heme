#!/usr/bin/env python3
"""Reconstruct exact synthetic source fixture from clean pinned Blood Git objects.
Default validates bytes only; --prepare writes a fresh separate checkout.
No compiler, app, or source test execution."""
import argparse,hashlib,io,json,os,stat,subprocess,tarfile
from pathlib import Path,PurePosixPath
HERE=Path(__file__).resolve(strict=True).parent
PIN="c3b7430d145ebedb7248e0b92a86780d14c8c211"
PLAN_SHA="1f34b15c04b14586bdc86539752f77feaa8ebc140dfd9976bdfc031cf40007d0"
EXPECTED_WORKSPACE="884e32ff128feb1f3c135916c7f7b47c9fc52471d8c181a309cc12ebb3d15c5c"
EXPECTED_TREE="462f51b3cfaa4e29c51911df51463cca824196a2"
SHA=lambda b:hashlib.sha256(b).hexdigest()
CANON=lambda x:json.dumps(x,sort_keys=True,separators=(",",":"),ensure_ascii=True).encode()
ENV={"PATH":"/usr/bin:/bin","LC_ALL":"C","GIT_CONFIG_NOSYSTEM":"1","GIT_CONFIG_GLOBAL":"/dev/null","GIT_NO_REPLACE_OBJECTS":"1","GIT_NO_LAZY_FETCH":"1","GIT_ALLOW_PROTOCOL":"file","GIT_TERMINAL_PROMPT":"0","GIT_AUTHOR_NAME":"synthetic fixture","GIT_AUTHOR_EMAIL":"fixture@example.invalid","GIT_COMMITTER_NAME":"synthetic fixture","GIT_COMMITTER_EMAIL":"fixture@example.invalid"}
def need(ok,msg):
    if not ok:raise ValueError(msg)
def git(root,*args):
    return subprocess.check_output(["/usr/bin/git","-c","core.hooksPath=/dev/null","-C",str(root),*args],env=ENV)
def read(p):
    need(p.is_file() and not p.is_symlink() and stat.S_ISREG(p.lstat().st_mode),"exact regular input "+p.name)
    return p.read_bytes()
def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--blood-checkout",type=Path,required=True)
    ap.add_argument("--out",type=Path)
    ap.add_argument("--prepare",action="store_true")
    a=ap.parse_args();src=a.blood_checkout
    need(src.is_absolute() and src.resolve(strict=True)==src,"canonical existing Blood source")
    need(git(src,"rev-parse","HEAD").decode().strip()==PIN and not git(src,"status","--porcelain","--untracked-files=no"),"exact clean pinned Blood source")
    plan_bytes=read(HERE/"source-plan.json");need(SHA(plan_bytes)==PLAN_SHA,"exact fixture plan")
    plan=json.loads(plan_bytes)
    need(plan["original_source_pin"]==PIN,"exact std pin")
    need(SHA(read(HERE/"cases.json"))==plan["cases_sha256"],"case bytes")
    archive=git(src,"archive","--format=tar",PIN,"std")
    data={}
    with tarfile.open(fileobj=io.BytesIO(archive),mode="r:") as tar:
        for m in tar:
            n=PurePosixPath(m.name)
            need(not n.is_absolute() and n.parts and n.parts[0]=="std" and all(part not in ("",".","..",".git") for part in n.parts),"safe std source member")
            need(m.isdir() or m.isfile(),"unsupported committed std archive member")
            if m.isdir() or n.suffix!=".blood":continue
            need(m.name not in data and n.as_posix()==m.name,"unique exact archive path")
            data[m.name]=tar.extractfile(m).read()
    std={n[4:]:SHA(b) for n,b in data.items()}
    need(len(std)==681 and SHA(CANON(std))==plan["exact_std_relative_manifest_sha256"],"all exact standard source bytes")
    for n,d in plan["files"].items():
        raw=read(HERE/n)
        need(n not in data and SHA(raw)==d,"exact app source bytes")
        data[n]=raw
    mp={n:SHA(b) for n,b in data.items()}
    need(len(mp)==685 and SHA(CANON(mp))==EXPECTED_WORKSPACE,"exact workspace hash")
    receipt={"schema":"blood2rs-transient-fallible-fixture-prepared-v1","status":"source_preimage_verified_not_staged","source_plan_sha256":PLAN_SHA,"compiler_pin":PIN,"workspace_sha256":EXPECTED_WORKSPACE,"source_count":len(mp),"workspace_files":mp,"std_relative_manifest_sha256":SHA(CANON(std)),"std_archive_sha256":SHA(archive),"source_files_exact":True,"test_or_host_executed":False}
    if not a.prepare:
        need(a.out is None,"output only with --prepare")
        print(json.dumps({k:v for k,v in receipt.items() if k!="workspace_files"},sort_keys=True));return
    out=a.out
    need(out is not None and out.is_absolute() and out.parent.resolve(strict=True)==out.parent and not out.exists() and not out.is_symlink() and not out.is_relative_to(src) and not out.is_relative_to(HERE),"fresh canonical output separate from inputs")
    out.mkdir(mode=0o700);w=out/"workspace";w.mkdir(mode=0o700)
    for n,b in data.items():
        dst=w/n;dst.parent.mkdir(parents=True,exist_ok=True)
        with dst.open("xb") as f:f.write(b)
    need({p.relative_to(w).as_posix():SHA(read(p)) for p in w.rglob("*") if p.is_file()}==mp,"exact staged source recheck")
    git(w,"init","-q","--template=");git(w,"add",".");git(w,"commit","-qm","pure synthetic transient fallible view fixture")
    tree=git(w,"rev-parse","HEAD^{tree}").decode().strip()
    need(tree==EXPECTED_TREE and not git(w,"status","--porcelain"),"exact clean staged Git tree")
    receipt.update(status="source_only_prepared_no_compiler",git_tree=tree)
    with (out/"receipt.json").open("x") as f:json.dump(receipt,f,sort_keys=True,indent=2);f.write("\n")
    print(SHA(read(out/"receipt.json")))
if __name__=="__main__":main()
