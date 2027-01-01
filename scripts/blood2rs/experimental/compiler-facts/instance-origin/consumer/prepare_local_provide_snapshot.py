#!/usr/bin/env python3
"""Reconstruct the opt-in local-provider v4 consumer separately from v26."""
import argparse,json
from pathlib import Path
from prepare_cli_probe import need,sha,digest,read,git_call,tree

PATCH="a1cf2b391da8a5afda78d4a0a404ae4f01c0623192a34820307cda7e6a76d08f"
MANIFEST="42ae468191b809169d314c00946c9097e8dcd124f94154b4d1440a3b8a8319ea"
BASE="fd03956650f8f787d46beefeaf012ca0e6a50b114cb7c34c55c680f3f9cca0f5"
PREFIX="scripts/blood2rs/native/"

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ("native-v26","git","git-sha256","manifest","manifest-sha256","patch","out"):
        p.add_argument("--"+n,required=True)
    a=p.parse_args()
    src=Path(a.native_v26);mp=Path(a.manifest);patch=Path(a.patch);git=Path(a.git);out=Path(a.out)
    need(all(x.is_absolute() and x.resolve(strict=True)==x for x in (src,mp,patch,git)),
         "noncanonical inputs")
    need(digest(git)==a.git_sha256 and digest(patch)==PATCH and digest(mp)==a.manifest_sha256
         and a.manifest_sha256==MANIFEST,"reviewed snapshot or tool differs")
    m=json.loads(read(mp))
    need(m["patch_sha256"]==PATCH and m["required_recovered_v26_native_source_checkpoint"]==BASE
         and m["file_count"]==10 and m["compiled_source_count"]==9,"wrong snapshot manifest")
    pre={};post={}
    for path,row in m["files"].items():
        need(path.startswith(PREFIX),"invalid patch path")
        f=path[len(PREFIX):]
        need("/" not in f and f not in post and (f.endswith(".blood") or f=="LOCAL_PROVIDE.md"),
             "invalid native source path")
        if row["preimage_sha256"] is not None:pre[f]=row["preimage_sha256"]
        post[f]=row["postimage_sha256"]
    need(len(pre)==7 and len(post)==10 and tree(src)==pre,"input v26 exact source set differs")
    need(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and not out.exists() and not out.is_symlink()
         and out.name not in ('','.','..') and all(out!=x and not out.is_relative_to(x) and not x.is_relative_to(out)
              for x in (src,mp,patch,git.parent)), "output intersects an input")
    content={f:read(src/f) for f in pre}
    need(all(sha(content[f])==pin for f,pin in pre.items()),"input preimage differs")
    out.mkdir(mode=0o700)
    for f,b in content.items():
        with (out/f).open('xb') as stream:stream.write(b)
    git_call(git,out,"init","--quiet","--object-format=sha256")
    git_call(git,out,"apply","-p4","--check",str(patch));git_call(git,out,"apply","-p4",str(patch))
    need(tree(out)==post,"local provider postimages differ")
    git_call(git,out,"apply","-p4","--reverse","--check",str(patch))
    need(tree(src)==pre,"v26 input source changed")
    print(json.dumps({"schema":1,"source_files":9,"documentation_files":1,
       "actual_stage_source_sha256":post,"patch_sha256":PATCH,
       "prepared_only":True,"compiler_executed":False,"host_executed":False},sort_keys=True))
if __name__=="__main__":
    main()
