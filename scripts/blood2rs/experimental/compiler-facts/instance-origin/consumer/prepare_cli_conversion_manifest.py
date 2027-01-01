#!/usr/bin/env python3
"""Prepare exact observed R1 native emitter input, never synthesizing facts.

This is a replay adapter for the fixed v0.1.25 Normal8 cohort, not a general
new-report validator. Require the independent gate, complete source identity,
and v26 syntax-report pins before adding only three provenance fields.
"""
import argparse, hashlib, json, os, stat
from pathlib import Path
from prepare_cli_probe import need, sha, digest, read, canonical, tree

WORKSPACE = "913dcb55782987d8e1cbff91fbcaffc08ad74278b19132eeb3770b427a60128e"
PRODUCER = "d2063cd3afeeec1fb07a3d52e33973cc103a5646002d5937c297b7008b673b72"
PATCH = "f2e31c466e6e8fe9d10251a89f1138aec5fa26e9d094b980203dada6ee5765c2"
SYNTAX_READER = "bc3541f7aabf433be00bdba9afefcc778f67ce99bd2c376ae1fc4eb58b7e770b"
RAW = "bc8008576fa5277f9642738b6769d22618db3102c8988c9e2c378773ac9fe040"
GATE = "845d122738096c1a6e56867a2c9b6e0e32cb897fab7b51a700cfcd0246d5cdf9"
PROJECTION = "13578857b7691c363507b9ccbc4e46583da8a7053f93bbba79790a7865716808"
SYNTAX_MANIFEST = "e8151c30826444710012988d976f212efc7f02b251c74c6f262eb6bb1c4c0c82"
ALLOWED = ("src/app/app_types.blood","src/cli_args.blood","src/control/control_host.blood",
           "src/control/control_opencode.blood")
NORMALIZED = {
    "src/app/app_types.blood":"8740c395ce0ee4cc6c2661c638af846ee76278770d7ed931f3e344e90afc0ab0",
    "src/cli_args.blood":"0192948328fed4a1fbf55f8b0a510e97d900e1faeabaec33f5627282fa00442c",
}
def unique(pairs):
    o={}
    for k,v in pairs:
        need(k not in o,"duplicate JSON object key");o[k]=v
    return o
def parse(raw):
    return json.loads(raw,object_pairs_hook=unique)
def pinned(path,expected):
    path=Path(path)
    need(path.is_absolute() and path.resolve(strict=True)==path,"noncanonical evidence path")
    data=read(path);need(sha(data)==expected,"reviewed evidence changed: "+path.name)
    return path,data
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--workspace",required=True);p.add_argument("--projection",required=True)
    p.add_argument("--raw",required=True);p.add_argument("--gate",required=True)
    p.add_argument("--syntax-manifest",required=True);p.add_argument("--syntax-directory",required=True)
    p.add_argument("--file",action="append",required=True,choices=ALLOWED)
    d=p.add_mutually_exclusive_group(required=True)
    d.add_argument("--out");d.add_argument("--verify-existing")
    a=p.parse_args()
    need(len(a.file)==len(set(a.file)),"duplicate selected file")
    work=Path(a.workspace);sdir=Path(a.syntax_directory)
    need(work.is_absolute() and work.resolve(strict=True)==work and work.is_dir()
         and sdir.is_absolute() and sdir.resolve(strict=True)==sdir and sdir.is_dir(),"noncanonical source/syntax root")
    rawp,raw=pinned(a.raw,RAW);gatep,gatebytes=pinned(a.gate,GATE);sp,sbytes=pinned(a.syntax_manifest,SYNTAX_MANIFEST)
    pp,pb=pinned(a.projection,PROJECTION);proj=parse(pb)
    gate=parse(gatebytes);syn=parse(sbytes)
    out=Path(a.out or a.verify_existing)
    need(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and out.name not in ('','.','..'),
         "noncanonical output")
    if a.out:
        need(not out.exists() and not out.is_symlink(),"output exists")
    else:
        need(out.resolve(strict=True)==out and out.is_dir(),"noncanonical existing output")
    need(all(out!=source and not out.is_relative_to(source) and not source.is_relative_to(out)
             for source in (work,sdir,rawp,gatep,sp,pp)), "output intersects an input")
    exact=proj["frozen_source_files"]
    def verify_source():
        need(tree(work)==exact and len(exact)==2267,"full original source map differs")
        scoped={k:v for k,v in exact.items() if k.endswith(".blood") or k=="package.lock" or k.endswith("/package.lock")}
        need(proj["workspace_sha256"]==WORKSPACE==sha(canonical(scoped)), "workspace identity differs")
    verify_source()
    need(gate["schema"]=="r1-expanded-normal8-ordinary-actual-v1"
         and gate["actual_raw_sha256"]==RAW and gate["actual_exporter_sha256"]==PRODUCER
         and gate["actual_patch_sha256"]==PATCH and gate["actual_run_provenance_correlated"] is True
         and gate["actual_full_source_and_locked_cache_verified"] is True
         and gate["native_linked"] is gate["host_executed"] is False,
         "actual independent Normal8 gate differs")
    data=gate["actual_data_gate"]
    need(data["actual_files"]==8 and data["actual_raw_records"]==16
         and syn["actual_syntax_only"] is True and syn["all_requested_success"] is True
         and syn["reader_sha256"]==SYNTAX_READER and syn["workspace_sha256"]==WORKSPACE,
         "independent Normal8 source proof differs")
    chosen={}
    count=0
    for line in raw.splitlines():
        row=parse(line);count+=1
        if row["kind"]=="facts":
            r=row["report"];f=r["source_file"]
            if f in a.file:
                need(f not in chosen,"duplicate selected raw file")
                chosen[f]=r
    need(count==16 and set(chosen)==set(a.file),"normal actual table coverage differs")
    manifest={"version":1,"workspace_root":str(work),"workspace_sha256":WORKSPACE,
              "exporter_sha256":PRODUCER,"semantic_exporter_sha256":PRODUCER,
              "syntax_exporter_sha256":SYNTAX_READER,"files":[]}
    rows=[]
    for i,f in enumerate(a.file):
        facts=chosen[f];proof=data["files"][f];syntax=syn["files"][f]
        source=work/f
        need(not proof["strict_errors"] and all(v not in facts for v in
             ("workspace_sha256","exporter_sha256","adapter_patch_sha256")), "strict source facts refused")
        source_sha=digest(source)
        need(source_sha==facts["source_sha256"]==proof["source_sha256"]==syntax["source_sha256"],
             "exact source bytes differ")
        need(sha(canonical(facts))==proof["actual_raw_facts_canonical_sha256"],"actual semantic facts differ")
        syntax_path,sb=pinned(sdir/Path(syntax["path"]).name,syntax["sha256"])
        sr=parse(sb)
        need(sr["file"]==f and sr["source_sha256"]==source_sha
             and proof["actual_v26_syntax_sha256"]==syntax["sha256"]
             and data["source_syntax_receipt"]["raw_report_pins"][f]==syntax["sha256"],
             "exact independently observed syntax differs")
        new=facts|{"workspace_sha256":WORKSPACE,"exporter_sha256":PRODUCER,"adapter_patch_sha256":PATCH}
        fb=canonical(new)+b'\n';fd=sha(fb)
        need(f not in NORMALIZED or fd==NORMALIZED[f],"historical normalized facts bytes differ")
        fp=out/f"facts-{i}.json";rows.append((fp,fb))
        manifest["files"].append({"relative":f,"source":str(source),"facts":str(fp),
            "facts_sha256":fd,"syntax":str(syntax_path),"syntax_sha256":syntax["sha256"]})
    if a.out:
        out.mkdir(mode=0o700)
        for fp,fb in rows:
            with fp.open('xb') as stream:stream.write(fb)
        with (out/'manifest.json').open('x',encoding='utf-8') as stream:
            json.dump(manifest,stream,sort_keys=True,indent=2,ensure_ascii=False);stream.write('\n')
    else:
        need(all(read(fp)==fb for fp,fb in rows)
             and parse(read(out/'manifest.json'))==manifest,"existing normalized files differ")
    verify_source()
    print(json.dumps({"schema":1,"scope":"fixed actual Normal8 facts adapted, no semantic inference",
        "files":a.file,"workspace_sha256":WORKSPACE,"source_raw_sha256":RAW,
        "source_gate_sha256":GATE,"manifest_sha256":digest(out/'manifest.json'),
        "facts_sha256":[sha(b) for _,b in rows],"compiler_or_app_executed":False},sort_keys=True))
if __name__=="__main__":
    main()
