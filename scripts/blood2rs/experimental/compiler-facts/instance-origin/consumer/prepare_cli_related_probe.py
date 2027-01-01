#!/usr/bin/env python3
"""Prepare a second isolated pure-test slice from two exact original classifiers."""
from pathlib import Path
import argparse,json,os
from prepare_cli_probe import (need,sha,digest,read,tree,canonical,repo,blob,git_call,SWITCHBLADE,WORKSPACE_SHA)
SOURCE="src/control/control_host.blood"
SOURCE_SHA="b4d5557cc7077da8b41e273266ff5bbd97a0bf00ec61aefa074a64918a4d4883"
SYNTAX_SHA="689faad7867b1fd1db80caede92cf872b48eceb233e832581c60af7e62edb648"
CASES="c6617ff084fd61bae2eb784adeff70030d46d91e892031aeb8c55d089ff30db1"
RANGES={
 "switchblade.cli_is_subcommand_word":(10600,11019,"4836ad6e18df180a780a6b37e0d4e7e1af71fb4189eafd1a9d5021a6a16d2229"),
 "switchblade.cli_is_help_flag":(12667,12748,"0bab9ac8225ba2a85b38fe41348bd2a696f53d276544f5c9168d52e172302d73"),
}
def test_source(cases):
    need(set(cases)=={"cli_is_help_flag","cli_is_subcommand_word"},"wrong test roots")
    t="namespace switchblade\n\n"
    for fn,n in (("cli_is_help_flag",10),("cli_is_subcommand_word",35)):
        c=cases[fn];yes=c["positive"];no=c["negative"]
        need(len(set(yes+no))==len(yes)+len(no)==n,"wrong exact case count")
        t+='test "origin '+fn+' exact paired inputs" {\n'
        for values,op in ((yes,""),(no,"!")):
            for v in values:t+='    assert '+op+fn+'('+json.dumps(v,ensure_ascii=False)+')\n'
        t+='}\n\n'
    return t.rstrip().encode()+b'\n'
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ("switchblade","prior-probe","syntax","cases","git","git-sha256","out"):
        p.add_argument("--"+n,required=True)
    a=p.parse_args()
    git=Path(a.git);need(git.is_absolute() and git.resolve(strict=True)==git and digest(git)==a.git_sha256,"reviewed Git")
    sw=repo(git,a.switchblade,SWITCHBLADE)
    prior,syntax,cases,out=map(Path,(a.prior_probe,a.syntax,a.cases,a.out))
    need(all(x.is_absolute() and x.resolve(strict=True)==x for x in (prior,syntax,cases)),"canonical inputs")
    old=tree(prior);need(len(old)==685 and sha(canonical(old))==WORKSPACE_SHA,"exact prior test std source")
    b=blob(git,sw,SWITCHBLADE,SOURCE);need(len(b)==30526 and sha(b)==SOURCE_SHA,"exact original source")
    need(digest(syntax)==SYNTAX_SHA and digest(cases)==CASES,"exact actual syntax and synthetic inputs")
    report=json.loads(read(syntax));need(report['file']==SOURCE and report['source_sha256']==SOURCE_SHA,"syntax source")
    keep={x['canonical']:x for x in report['declarations'] if x['canonical'] in RANGES};need(set(keep)==set(RANGES),"exact declarations")
    masked=bytearray(c if c in (10,13) else 32 for c in b)
    need(sha(b[:112])=="13e6a1f4d9342d13ebf6ebbada1bdf0d6165abbf8843e9624580934a0cb90f2c","exact namespace prefix")
    masked[:112]=b[:112]
    for n,(x,y,pin) in RANGES.items():
        r=keep[n];need(r['kind']=="fn" and r['start']==x and r['end']==y and r['private_item'] is True
            and r['has_needs'] is r['has_fails'] is False and sha(b[x:y])==pin,"exact original declaration")
        masked[x:y]=b[x:y]
    ts=test_source(json.loads(read(cases)))
    files={"app/control_host.blood":bytes(masked),"app/cli_related_probe_tests.blood":ts,
        "app/package.blood":read(prior/"app/package.blood"),"workspace.blood":read(prior/"workspace.blood")}
    for path,pin in old.items():
        if path.startswith("std/"):
            v=read(prior/path);need(sha(v)==pin,"prior std source drift");files[path]=v
    need(len(files)==685,"source count")
    need(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and not out.exists() and not out.is_symlink()
        and out.name not in ('','.','..') and all(out!=x and not out.is_relative_to(x) and not x.is_relative_to(out) for x in (sw,prior,syntax,cases,git.parent)),
         "fresh separate output")
    out.mkdir(mode=0o700)
    for n,v in files.items():
        p=out/n;p.parent.mkdir(parents=True,exist_ok=True)
        with p.open('xb') as f:f.write(v)
    git_call(git,out,"init","--quiet","--object-format=sha1")
    hashes={n:sha(v) for n,v in files.items()}
    need(tree(out)==hashes and tree(prior)==old,"byte preservation")
    print(json.dumps({"schema":1,"workspace_sha256":sha(canonical(hashes)),"all_source_files":hashes,
        "original_source_sha256":SOURCE_SHA,"original_source_revision":SWITCHBLADE,"selected_original_ranges":RANGES,
        "masked_source_sha256":sha(masked),"synthetic_test_sha256":sha(ts),"same_case_sha256":CASES,
        "source_only":True,"compiler_executed":False,"host_executed":False},sort_keys=True))
if __name__=="__main__":main()
