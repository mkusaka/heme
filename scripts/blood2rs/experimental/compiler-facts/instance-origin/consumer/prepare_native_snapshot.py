#!/usr/bin/env python3
"""Reconstruct a reviewed experimental native consumer in its own tiny Git root."""
from __future__ import annotations
import argparse, json, os, stat, subprocess
from pathlib import Path
from prepare_cli_probe import need, digest, sha, read, git_call, tree

BASE="459c2bebdb0d40855aaae7d7b68ee36b74dbf796c454ae4256cc81ad6559b9c8"
PREFIX="scripts/blood2rs/native/"
MANIFEST_SHA="5822357a20a37f71369e30a9161e78d12ff8505e75504ff835a6badd9f458663"
PATCH_SHA="ced7a48db786a92670f388d224767770ce37e8b41a3acb94680277c3e44e7873"

def file_pinned(path,pin):
    p=Path(path)
    need(p.is_absolute() and p.resolve(strict=True)==p and sha(read(p))==pin,"unreviewed source input")
    return p
def flat(mapping):
    result={}
    for path,pin in mapping.items():
        need(path.startswith(PREFIX),"unexpected native path")
        name=path[len(PREFIX):]
        need(name.endswith(".blood") and "/" not in name and name not in result and len(pin)==64,
             "unexpected native source")
        result[name]=pin
    return result

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--heme",required=True);p.add_argument("--git",required=True)
    p.add_argument("--git-sha256",required=True);p.add_argument("--manifest",required=True)
    p.add_argument("--patch",required=True);p.add_argument("--out",required=True)
    a=p.parse_args()
    git=file_pinned(a.git,a.git_sha256)
    repo=Path(a.heme)
    need(repo.is_absolute() and repo.resolve(strict=True)==repo and repo.is_dir(),"invalid source checkout")
    need(git_call(git,repo,"rev-parse","--show-toplevel").decode().strip()==str(repo),
         "unexpected source Git root")
    pre_status=git_call(git,repo,"status","--porcelain=v1","-uno")
    need(git_call(git,repo,"cat-file","-t",BASE)==b"commit\n","missing exact base Git commit")
    mp=file_pinned(a.manifest,MANIFEST_SHA);patch=file_pinned(a.patch,PATCH_SHA)
    m=json.loads(read(mp))
    need(m["heme_snapshot_base"]==BASE and m["patch_sha256"]==PATCH_SHA,"reviewed snapshot identity")
    before=flat(m["preimage_sha256"]);after=flat(m["postimage_sha256"])
    need(len(before)==len(after)==7 and set(before)==set(after),"reviewed root source set")
    out=Path(a.out)
    need(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and not out.exists() and not out.is_symlink()
         and out.name not in ('','.','..') and all(not out.is_relative_to(x) and not x.is_relative_to(out)
              for x in (repo,git.parent,mp,patch)), "output must be fresh and outside all inputs")
    source={}
    for f,pin in before.items():
        b=git_call(git,repo,"cat-file","blob",BASE+":"+PREFIX+f)
        need(sha(b)==pin,"exact original native preimage differs: "+f)
        source[f]=b
    out.mkdir(mode=0o700)
    for f,b in source.items():
        with (out/f).open("xb") as stream:stream.write(b)
    git_call(git,out,"init","--quiet","--object-format=sha256")
    need(tree(out)==before,"prepared original bytes differ")
    # -p4 strips the original repository path a/scripts/blood2rs/native.
    git_call(git,out,"apply","-p4","--check",str(patch))
    git_call(git,out,"apply","-p4",str(patch))
    need(tree(out)==after,"native exact postimage differs")
    git_call(git,out,"apply","-p4","--reverse","--check",str(patch))
    need(git_call(git,repo,"status","--porcelain=v1","-uno")==pre_status,
         "unexpected source checkout mutation")
    print(json.dumps({"schema":1,"stage":str(out),"source_files":len(after),
        "stage_source_sha256":after,"base":BASE,"patch_sha256":PATCH_SHA,
        "compiler_executed":False,"host_executed":False},sort_keys=True))
if __name__=="__main__":
    main()
