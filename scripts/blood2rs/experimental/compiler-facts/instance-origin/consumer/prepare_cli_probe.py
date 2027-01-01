#!/usr/bin/env python3
"""Reproduce the fixed pure original-CLI verification slice; not an app converter.

All source bytes come from exact committed Git blobs. Only the synthetic test
harness/package/workspace are new. Unselected original source bytes are masked
without changing UTF-8 byte offsets. Nothing is copied into the source checkouts.
"""
from __future__ import annotations
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import stat
import subprocess

SWITCHBLADE = "2398cb866bc79787ecbebb255540b96c3591e1c4"
BLOOD = "c3b7430d145ebedb7248e0b92a86780d14c8c211"
SOURCE = "src/cli_args.blood"
SOURCE_SHA = "148c39a3d3e96c2e3b78d7db1fe5c3a30396cd7a2ab98d9598f574ac04846096"
CASES_SHA = "0e278f58e503375b224fdb07e6041c5cfaebb6f9348db8db74aa36c29429308e"
MASK_SHA = "517ee18cbc008f527487b2f7231d959c30f35ce3afae91e073d950e73f902155"
TEST_SHA = "fd34aed322f370bd76152f025bdafd92402882029a95cc6970b150e99b2bf6d2"
WORKSPACE_SHA = "9460a027c9bd12b02ebf1cedde49af36bad8e6b0bfb71c368e4c6f930786d330"
RANGES = (
    ("switchblade.CliProblem",12760,12879,"e6ea6534d0fd88e7062a8d18e10ca9b0ec151df1d2709ba5b3cecd9f114c0add"),
    ("switchblade.cli_problem_text",12881,13204,"e093551244060fc84bd2c1f66c0a4f458e8ade22fb29aa320857fa6ddd429b7e"),
    ("switchblade.cli_takes_value",13260,13970,"6349ca71dcb990fd75e089f2a3efad23e9fb80d4a684f5c7f5dc9e6bba4f92fe"),
)
ENV = {"PATH":"/usr/bin:/bin","LC_ALL":"C","GIT_ALLOW_PROTOCOL":"file",
       "GIT_CONFIG_NOSYSTEM":"1","GIT_CONFIG_GLOBAL":"/dev/null",
       "GIT_OPTIONAL_LOCKS":"0","GIT_TERMINAL_PROMPT":"0","GIT_NO_LAZY_FETCH":"1"}

def need(ok, msg):
    if not ok:
        raise ValueError(msg)
def sha(data):
    return hashlib.sha256(data).hexdigest()
def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()
def canonical(x):
    return json.dumps(x, sort_keys=True, separators=(',',':'), ensure_ascii=False).encode()
def read(path):
    need(stat.S_ISREG(path.lstat().st_mode), f"not a regular file: {path}")
    return path.read_bytes()
def git_call(git, root, *args):
    return subprocess.run([str(git), "--no-replace-objects", "-c", "core.hooksPath=/dev/null",
        "-C", str(root), *args], env=ENV, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
        stderr=subprocess.PIPE, check=True).stdout
def repo(git, path, pin):
    p=Path(path)
    need(p.is_absolute() and p.resolve(strict=True)==p and p.is_dir(), "noncanonical checkout")
    need(git_call(git,p,"rev-parse","--show-toplevel").decode().strip()==str(p), "unexpected Git root")
    need(git_call(git,p,"rev-parse","HEAD").decode().strip()==pin, "wrong checkout pin")
    need(not git_call(git,p,"status","--porcelain=v1","-uno"), "modified tracked checkout")
    return p
def blob(git, root, pin, f):
    s=PurePosixPath(f)
    need(s.as_posix()==f and not s.is_absolute() and all(t not in ('','.','..') for t in s.parts),
         "noncanonical Git source file")
    p=root/f
    need(p.resolve(strict=True)==p, "symlinked source")
    content=git_call(git,root,'cat-file','blob',pin+':'+f)
    need(read(p)==content, "working source differs from pinned blob")
    return content
def test_source(cases):
    def q(x): return json.dumps(x, ensure_ascii=False)
    yes=cases["positive_flags"]; no=cases["negative_flags"]; msgs=cases["problem_cases"]
    need(len(yes)==30 and len(no)==10 and len(msgs)==6 and len(set(yes+no))==40,"unexpected cases")
    out='namespace switchblade\n\ntest "origin CLI value flag exact paired inputs" {\n'
    for x in yes: out += "    assert cli_takes_value("+q(x)+")\n"
    for x in no: out += "    assert !cli_takes_value("+q(x)+")\n"
    out += '}\n\ntest "origin CLI diagnostic text exact paired inputs" {\n'
    for kind,field,x,y in msgs:
        need((kind,field) in (("UnknownFlag","flag"),("MissingValue","flag"),("InvalidUrl","message")),
             "unexpected original enum variant")
        out += f"    assert cli_problem_text(CliProblem.{kind} {{ {field}: {q(x)} }}) == {q(y)}\n"
    return (out+"}\n").encode()

def build_sources(git,switch,blood,cases):
    source=blob(git,switch,SWITCHBLADE,SOURCE)
    need(len(source)==24528 and sha(source)==SOURCE_SHA,"source bytes differ")
    source.decode('utf-8')
    masked=bytearray(c if c in (10,13) else 32 for c in source)
    masked[:112]=source[:112]
    for name,start,end,pin in RANGES:
        need(sha(source[start:end])==pin,"original declaration bytes differ: "+name)
        masked[start:end]=source[start:end]
    tests=test_source(cases)
    need(sha(masked)==MASK_SHA and sha(tests)==TEST_SHA,"verification slice differs")
    files={"app/cli_args.blood":bytes(masked),
           "app/cli_origin_probe_tests.blood":tests,
           'app/package.blood':b'Package { name: "switchblade", version: "0.1.0" }\n',
           'workspace.blood':b'Workspace { toolchain: "0.0.28", members: ["std", "app"] }\n'}
    entries=git_call(git,blood,"ls-tree","-r","--full-tree","-z",BLOOD,"--","std").split(b'\0')
    for row in entries:
        if not row: continue
        meta,name=row.split(b'\t',1); mode,kind,oid=meta.split(b' ')
        f=name.decode('utf-8')
        if not f.endswith('.blood'): continue
        need(mode in (b'100644',b'100755') and kind==b'blob' and f.startswith("std/")
             and f not in files,"unexpected std tree entry")
        content=blob(git,blood,BLOOD,f)
        # Git SHA1 object identity is separate from the SHA256 manifest.
        need(hashlib.sha1(b'blob '+str(len(content)).encode()+b'\0'+content).hexdigest().encode()==oid,
             "std Git blob identity differs")
        files[f]=content
    need(len(files)==685,"wrong number of std source files")
    manifest={f:sha(v) for f,v in sorted(files.items())}
    need(sha(canonical(manifest))==WORKSPACE_SHA,"exact prepared source manifest differs")
    return files,manifest

def tree(root):
    got={}
    for dirpath,dirs,files in os.walk(root, followlinks=False):
        directory=Path(dirpath)
        for d in list(dirs):
            p=directory/d
            need(not p.is_symlink() and p.is_dir(),"unexpected source directory")
            if directory==root and d=='.git': dirs.remove(d)
        for n in files:
            p=directory/n
            need(stat.S_ISREG(p.lstat().st_mode),"nonregular source entry")
            got[p.relative_to(root).as_posix()]=digest(p)
    return got

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--switchblade",required=True);p.add_argument("--blood",required=True)
    p.add_argument("--git",required=True);p.add_argument("--git-sha256",required=True)
    p.add_argument("--cases",required=True)
    dest=p.add_mutually_exclusive_group(required=True)
    dest.add_argument("--out");dest.add_argument("--verify-existing")
    a=p.parse_args()
    git=Path(a.git)
    need(git.is_absolute() and git.resolve(strict=True)==git and os.access(git,os.X_OK)
         and digest(git)==a.git_sha256,"unreviewed Git tool")
    switch=repo(git,a.switchblade,SWITCHBLADE); blood=repo(git,a.blood,BLOOD)
    case_path=Path(a.cases)
    need(case_path.resolve(strict=True)==case_path and sha(read(case_path))==CASES_SHA,"wrong case bytes")
    raw=Path(a.out or a.verify_existing)
    need(raw.is_absolute() and raw.parent.resolve(strict=True)==raw.parent and raw.name not in ('','.','..')
         and all(raw!=x and not raw.is_relative_to(x) and not x.is_relative_to(raw)
                 for x in (switch,blood,git.parent,case_path.parent)),
         "verification workspace must be separate from all sources/tools/case inputs")
    # A missing out path must never be created until every pinned source is verified.
    if a.out:
        need(not raw.exists() and not raw.is_symlink(),"output already exists")
    else:
        need(raw.resolve(strict=True)==raw and raw.is_dir(),"noncanonical existing workspace")
    sources,manifest=build_sources(git,switch,blood,json.loads(read(case_path)))
    if a.out:
        raw.mkdir(mode=0o700)
        for f,b in sorted(sources.items()):
            path=raw/f; path.parent.mkdir(parents=True,exist_ok=True)
            with path.open('xb') as stream: stream.write(b)
        # A private initialized root is required by the official cache isolation.
        git_call(git,raw,"init","--quiet","--object-format=sha1")
    need(tree(raw)==manifest,"prepared source files differ")
    need(repo(git,a.switchblade,SWITCHBLADE)==switch and repo(git,a.blood,BLOOD)==blood,
         "source checkouts mutated")
    print(json.dumps({"schema":1,"workspace_sha256":WORKSPACE_SHA,"source_files":len(manifest),
         "original_source_sha256":SOURCE_SHA,"selected_original_declarations":[r[0] for r in RANGES],
         "masked_source_sha256":MASK_SHA,"synthetic_test_source_sha256":TEST_SHA,
         "synthetic_case_sha256":CASES_SHA,"prepared":a.out is not None,
         "compiler_executed":False,"host_executed":False},sort_keys=True))
if __name__=='__main__':
    main()
