#!/usr/bin/env python3
"""Build a small independent checked source package with namespace clashes.

The fixture is newly authored test input, not a modified Switchblade file.
It exercises the same public source→checker→Rust→named test entry point.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

HERE=Path(__file__).resolve().parents[1]
FILES={
"workspace.blood":'Workspace { toolchain: "0.0.28", members: ["src"] }\n',
"src/package.blood":'Package { name: "demo", version: "0.1.0", caps: [] }\n',
"src/outer.blood":"""namespace demo
@derive(Copy)
pub struct Node { pub value: u64 }
@derive(Copy)
pub enum Kind { Empty, One { value: u64 } }
priv fn normalize(x: u64) -> u64 { x + 1 }
pub fn first(x: u64) -> Node { Node { value: normalize(x) } }
pub fn first_kind(x: u64) -> Kind { Kind.One { value: x } }
pub fn read_first(v: Kind) -> u64 {
    match v { .Empty => 0, .One { value } => value }
}
""",
"src/inner.blood":"""namespace demo.inner
@derive(Copy)
pub struct Node { pub value: f32 }
@derive(Copy)
pub enum Kind { Empty, One { value: f32 } }
priv fn normalize(x: f32) -> f32 { x + x }
pub fn second(x: f32) -> Node { Node { value: normalize(x) } }
pub fn second_kind(x: f32) -> Kind { Kind.One { value: x } }
pub fn read_second(v: Kind) -> f32 {
    match v { .Empty => 0.0, .One { value } => value }
}
pub fn cross() -> demo.Node { demo.Node { value: 99 } }
""",
"src/inner_tests.blood":"""namespace demo.inner
test "namespace identity, private functions, record and variant constructors" {
    let a = demo.first(4)
    let b = second(0.125)
    assert a.value == 5
    assert b.value == 0.25
    assert cross().value == 99
    assert demo.read_first(demo.first_kind(7)) == 7
    assert read_second(second_kind(0.5)) == 0.5
    assert demo.read_first(demo.Kind.One { value: 11 }) == 11
    assert read_second(Kind.One { value: 0.75 }) == 0.75
}
"""}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for k in ("blood","compiler","out"):
        p.add_argument("--"+k,required=True,type=lambda x:Path(x).resolve())
    p.add_argument("--cache",type=lambda x:Path(x).resolve())
    p.add_argument("--stage-only",action="store_true")
    a=p.parse_args()
    if a.out.exists() or any(a.out.is_relative_to(x) for x in (a.blood,HERE.parent.parent)):
        p.error("choose new isolated output outside inputs")
    a.out.mkdir(parents=True)
    src=a.out/"fixture"
    src.mkdir()
    for name,data in FILES.items():
        path=src/name
        path.parent.mkdir(parents=True,exist_ok=True)
        path.write_text(data,encoding="utf-8")
    env={**os.environ,"GIT_AUTHOR_DATE":"2026-01-01T00:00:00+00:00","GIT_COMMITTER_DATE":"2026-01-01T00:00:00+00:00"}
    def git(*args):
        return subprocess.check_output(["git","-C",str(src),"-c","user.name=Local compiler fixture",
                                       "-c","user.email=fixture@experiment.invalid",*args],env=env,text=True)
    git("init","-q");git("add",".");git("commit","-qm","Namespace binding fixture")
    pin=git("rev-parse","HEAD").strip()
    spec=a.out/"target.json"
    spec.write_text(json.dumps({"name":"namespace-fixture","revision":pin,"package":"src",
                                "namespace":"demo","roots":["@package"]},indent=2)+"\n")
    cmd=[sys.executable,str(HERE/"target.py"),"--source",str(src),"--target",str(spec),
         "--blood",str(a.blood),"--compiler",str(a.compiler),"--out",str(a.out/"result"),
         "--stage-only" if a.stage_only else "--verify"]
    if a.cache and not a.stage_only:cmd+=["--cache",str(a.cache)]
    status=subprocess.run(cmd).returncode
    assert all((src/k).read_text()==v for k,v in FILES.items()),"original fixture changed"
    assert not git("status","--porcelain"),"original fixture checkout changed"
    return status

if __name__=="__main__":raise SystemExit(main())
