#!/usr/bin/env python3
"""Transport unit tests. Replays existing real v2.1 reports; does NOT test a batch compiler."""
import importlib.util
import io
import json
import sys
from pathlib import Path

spec=importlib.util.spec_from_file_location("batch",Path(__file__).with_name("run-v2.2-batch.py"))
b=importlib.util.module_from_spec(spec);spec.loader.exec_module(b)
old=Path(sys.argv[1]).resolve(strict=True)
root=Path(sys.argv[2]).resolve(strict=True)
manifest=b.parse_json((old/"reports.json").read_bytes())
names=[r["relative"] for r in manifest["files"]]
lines=[]
for row in manifest["files"]:
    for kind in ("facts","syntax"):
        path=old/row[kind]
        assert b.sha(path)==row[kind+"_sha256"]
        raw=b.parse_json(path.with_suffix(".stdout").read_bytes())
        lines.append(json.dumps({"kind":kind,"report":raw},ensure_ascii=False).encode()+b"\n")
def decode(ls):
    return list(b.decode_stream(io.BytesIO(b"".join(ls)),names))
assert len(decode(lines))==2*len(names)
for name,kind,report in decode(lines):
    source=b.canonical_file(root,name).read_bytes()
    if kind=="facts":
        b.validate_facts(report,root,name,source,manifest["workspace_sha256"],
                         manifest["exporter_sha256"],manifest["adapter_patch_sha256"])
    else:b.validate_syntax(report,name,source)
print("PASS exact replay transport and fact/syntax identity validation (not native batch execution)")

def refuses(label,fn):
    try:fn()
    except (ValueError,KeyError,TypeError,UnicodeError):
        print("PASS refusal:",label);return
    raise AssertionError("accepted invalid "+label)
refuses("missing last row",lambda:decode(lines[:-1]))
refuses("truncated JSONL",lambda:decode(lines[:-1]+[lines[-1][:-1]]))
refuses("extra envelope",lambda:decode(lines+[lines[0]]))
refuses("duplicate replacing another",lambda:decode(lines[:2]+lines[:1]+lines[3:]))
refuses("swapped report kinds",lambda:decode([lines[1],lines[0],*lines[2:]]))
refuses("duplicate JSON key",lambda:decode([b'{"kind":"facts","kind":"facts","report":{}}\n',*lines[1:]]))
refuses("nonfinite JSON",lambda:b.parse_json(b'{"x":NaN}'))
bad=decode(lines)[0][2];bad["source_sha256"]="0"*64
refuses("bad source hash",lambda:b.validate_facts(bad,root,names[0],(root/names[0]).read_bytes(),
                                                  manifest["workspace_sha256"],manifest["exporter_sha256"],
                                                  manifest["adapter_patch_sha256"]))
for badpath in ("../foo.blood","a/../foo.blood","/a.blood","a//foo.blood","a/./foo.blood","a\\foo.blood"):
    refuses("noncanonical "+badpath,lambda:b.canonical_file(root,badpath))

