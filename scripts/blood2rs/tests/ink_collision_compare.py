#!/usr/bin/env python3
"""Compare the two real colliding Switchblade Ink types after generation.

Only an isolated oracle/probe entrypoint is handwritten; the original staged
Blood declaration bytes and every generated Rust module remain unchanged.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

UNIT_VARIANTS=("Title","Text","Quiet","Faint","Accent","Link","Ok","Warn","Danger")
TOK_VARIANTS=("Plain","Keyword","Type","Literal","Str","Comment")

def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()

def run(cmd,cwd,log,env=None):
    with log.open("wb") as f:
        return subprocess.run(list(map(str,cmd)),cwd=cwd,env=env,stdout=f,stderr=subprocess.STDOUT).returncode

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for k in ("run","compiler","out"):p.add_argument("--"+k,required=True,type=lambda x:Path(x).resolve())
    a=p.parse_args()
    if a.out.exists() or a.out.is_relative_to(a.run):p.error("fresh oracle outside generated target required")
    receipt=json.loads((a.run/"receipt.json").read_bytes())
    if (receipt.get("target")!="switchblade-ink-collision" or receipt.get("checked") is not True
            or receipt.get("status")!="translated" or receipt.get("namespace_rewrites",{}).get("aliases")!=2):
        p.error("expected exact checked real Ink collision generated target")
    audit=json.loads((a.run/"crate/src/namespace-rewrites.json").read_bytes())
    if sha(a.run/"crate/src/namespace-rewrites.json")!=receipt["namespace_rewrites"]["sha256"]:
        p.error("changed canonical alias witness")
    aliases={x["binding"]["full"]:x["alias"] for x in audit["aliases"]
             if x.get("declaration_count")==1}
    if set(aliases)!={"ui.Ink","ui.slab.Ink"}:
        p.error("missing/unexpected canonical Ink identities")
    for file,d in receipt["files"].items():
        if sha(a.run/"pinned"/file)!=d["staged_sha256"]:p.error("changed staged source")
    for name,h in receipt["rust"].items():
        if sha(a.run/"crate/src"/name)!=h:p.error("changed generated Rust")
    a.out.mkdir(parents=True)
    oracle=a.out/"blood-oracle";oracle.mkdir()
    for file,d in receipt["files"].items():
        dst=oracle/file;dst.parent.mkdir(exist_ok=True,parents=True)
        shutil.copyfile(a.run/"pinned"/file,dst)
        assert sha(dst)==d["staged_sha256"]
    subprocess.run(["git","init","-q",str(oracle)],check=True)
    (oracle/"workspace.blood").write_text('Workspace { toolchain: "0.0.28", members: ["libs/ui"] }\n')
    (oracle/"libs/ui/package.blood").write_text('Package { name: "ui", version: "0.1.0", entry: "ui.main", caps: [.Stdio] }\n')
    blood_vals=[f"ui.Ink.{v}" for v in UNIT_VARIANTS]+[f"ui.Ink.Code {{ tok: ui.Tok.{v} }}" for v in TOK_VARIANTS]
    probe="""namespace ui

pub fn main() -> u8 {
    provide { std.sys.Host } {
        let inks: Vec<ui.Ink> = ["""+", ".join(blood_vals)+"""]
        for ink in inks {
            std.sys.Stdio.write_out("enum $ink ${std.Hash.hash(ink)} ${ink == ink}\\n") ?? return 1u8
        }
        let boxes: Vec<ui.slab.Ink> = [
            ui.slab.Ink {w:1.25,h:-0.0,base:0.0},
            ui.slab.Ink {w:40.25,h:-40.25,base:0.125},
            ui.slab.Ink {w:std.f32.from_bits(0x7fc0_0001u32),h:std.f32.INFINITY,base:std.f32.NEG_INFINITY},
            ui.slab.Ink {w:std.f32.from_bits(1u32),h:std.f32.MAX,base:-1.5}
        ]
        for s in boxes {
            std.sys.Stdio.write_out("struct $s ${s == s} ${s.w.to_bits()} ${s.h.to_bits()} ${s.base.to_bits()}\\n") ?? return 1u8
        }
        0u8
    }
}
"""
    (oracle/"libs/ui/ink_probe.blood").write_text(probe)
    env={**os.environ,"BLOOD_JOBS":"1","BLOOD_THREADS":"1","BLOOD_TOOLCHAIN":"local",
         "BLOOD_TOOLCHAIN_AUTO":"0","BLOOD_STD_STORE":str(a.compiler.parent/"std-store"),
         "BLOOD_CACHE_DIR":str(a.out/"blood-cache")}
    if run([a.compiler,"--db",a.out/"blood-db","build","--offline","--dev","ui.main","-o",a.out/"blood-probe"],
           oracle,a.out/"blood-build.log",env):return 1
    with (a.out/"blood.stdout").open("wb") as f:
        if subprocess.run([str(a.out/"blood-probe")],stdout=f,cwd=oracle,env=env).returncode:return 1
    rust=a.out/"rust-oracle";rust.mkdir()
    shutil.copytree(a.run/"crate/src",rust/"src")
    shutil.copyfile(a.run/"crate/Cargo.toml",rust/"Cargo.toml")
    (rust/"Cargo.toml").write_text((rust/"Cargo.toml").read_text()+'''
[[bin]]
name = "ink-probe"
path = "src/main.rs"
''')
    enum=aliases["ui.Ink"];struct=aliases["ui.slab.Ink"]
    # The legacy emitter can use a Rust tuple representation for a
    # one-field Blood record variant. Construct the emitted representation
    # from its verified declaration, not by editing that declaration.
    theme=(rust/"src/theme.rs").read_text()
    if "Code(Tok)," in theme:
        code=lambda v:f"{enum}::Code(Tok::{v})"
    elif "Code { tok: Tok }," in theme:
        code=lambda v:f"{enum}::Code {{tok: Tok::{v}}}"
    else:
        p.error("unrecognized generated enum payload representation")
    rust_vals=[f"{enum}::{v}" for v in UNIT_VARIANTS]+[code(v) for v in TOK_VARIANTS]
    # New probe entrypoint uses the generated root scaffold and includes the
    # unchanged generated modules. No declaration or function body is edited.
    main=(rust/"src/lib.rs").read_text()+"""
fn main() {
    let inks=["""+", ".join(rust_vals)+"""];
    for ink in inks {
        println!("enum {} {} {}",ink,rt::Hash::hash(&ink),ink==ink);
    }
    let boxes=["""+f"""
        {struct} {{w:1.25,h:-0.0,base:0.0}},
        {struct} {{w:40.25,h:-40.25,base:0.125}},
        {struct} {{w:f32::from_bits(0x7fc0_0001),h:f32::INFINITY,base:f32::NEG_INFINITY}},
        {struct} {{w:f32::from_bits(1),h:f32::MAX,base:-1.5}},
    """+"""    ];
    for s in boxes {
        println!("struct {} {} {} {} {}",s,s==s,s.w.to_bits(),s.h.to_bits(),s.base.to_bits());
    }
}
"""
    (rust/"src/main.rs").write_text(main)
    for name,h in receipt["rust"].items():
        assert sha(rust/"src"/name)==h, "generated module changed"
    # Build in a fresh output package; invocation runs only this deterministic
    # stdout probe, not the Switchblade or platform host.
    with (a.out/"rust.stdout").open("wb") as stdout,(a.out/"rust-build.log").open("wb") as stderr:
        status=subprocess.run(["cargo","run","--offline","-j1","--bin","ink-probe"],cwd=rust,stdout=stdout,stderr=stderr).returncode
    if status:return 1
    blood=(a.out/"blood.stdout").read_bytes();generated=(a.out/"rust.stdout").read_bytes()
    summary={"blood_sha256":hashlib.sha256(blood).hexdigest(),"rust_sha256":hashlib.sha256(generated).hexdigest(),
             "rows":len(blood.splitlines()),"equal":blood==generated,"aliases":aliases,
             "original_staged_files":{f:d["staged_sha256"] for f,d in receipt["files"].items()},
             "generated_rust":receipt["rust"],"fixture":"actual declarations; separate new stdout probe only"}
    (a.out/"comparison.json").write_text(json.dumps(summary,indent=2,sort_keys=True)+"\n")
    print(summary["rows"],"actual reference rows", "matched" if summary["equal"] else "DIFFER")
    return int(not summary["equal"] or summary["rows"]!=len(blood_vals)+4)

if __name__=="__main__":raise SystemExit(main())
