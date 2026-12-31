#!/usr/bin/env python3
"""Synthetic native blob-transport parity and malformed-reply rejection.

The old and new explicitly digest-pinned stage executables run against
disposable local Git repositories. Only compiler check and syntax readers
run; no fixture application/test or host/FFI library executes. The local
fake Git tests exercise the new reader's own framing and cleanup only.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import time
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from native_stage_import import BLOOD
from native_workspace_import import all_files


def sha(data):
    return hashlib.sha256(data).hexdigest()


def read(p):
    return json.loads(Path(p).read_bytes())


def dump(p, data):
    Path(p).write_text(json.dumps(data, sort_keys=True, ensure_ascii=True, separators=(",", ":"))+"\n")


def read_status(path):
    x = read(path)
    return {k: x.get(k) for k in ("ok", "stage", "packages", "diagnostics", "bindings", "defs")}


class BatchTests(unittest.TestCase):
    seq = 0

    def fixture(self, width, *, catalog=False):
        BatchTests.seq += 1
        d = self.work / ("case-%03d" % BatchTests.seq)
        d.mkdir()
        repo = d / "repo"
        repo.mkdir()
        if catalog:
            files = {
                "src/package.blood": b'Package {name:"demo",caps:[]}\n',
                "src/run.blood": b'namespace demo;\r\npub fn run() -> u64 { helper() }\r\n',
                "src/helper.blood": b'namespace demo;\nfn helper() -> u64 { 3 }\n',
                "src/mixed_tests.blood": 'namespace demo;\ntest "keep α" { assert true }\ntest "not selected" { assert false }\n'.encode(),
                "src/unselected.blood": b'namespace demo;\npub fn other() -> u64 { 7 }\n',
            }
        else:
            body = bytes(range(256))*513 + b"\n\0end\n"
            files = {
                "workspace.blood": b'Workspace {toolchain:"0.0.28",members:["src","libs/*"]}\n',
                "src/package.blood": b'Package {name:"demo",caps:[],deps:[Dep {name:"base"}]}\n',
                "src/lib.blood": 'namespace demo;\r\n// 日本語\r\npub fn run() -> u64 { base.val() }\r\n'.encode(),
                "libs/base/package.blood": b'Package {name:"base",caps:[]}\n',
                "libs/base/lib.blood": b'namespace base;\npub fn val() -> u64 { 3 }\n',
                "README.md": b"ordinary original docs\n",
                "src/zero.bin": b"",
                "src/multiblock.bin": body,
                "src/duplicate.bin": body,
                "libs/base/multiline.bin": b"blob header-looking content\n\n\0\xff\n",
            }
        for name, data in files.items():
            p = repo / name
            p.parent.mkdir(exist_ok=True, parents=True)
            p.write_bytes(data)
        git = [str(self.git), "-C", str(repo)]
        subprocess.run([*git,"init","--quiet","--template=",f"--object-format={'sha1' if width==40 else 'sha256'}"],check=True)
        subprocess.run([*git,"add","."],check=True)
        subprocess.run([*git,"-c","user.name=fixture","-c","user.email=fixture@localhost","commit","-qm","local Git blob fixture"],check=True)
        revision=subprocess.check_output([*git,"rev-parse","HEAD"],text=True).strip()
        self.assertEqual(len(revision),width)
        # Original committed bytes, not working-tree filters/overlays.
        src = repo / ("src/run.blood" if catalog else "src/lib.blood")
        src.write_bytes(b"dirty invalid source deliberately ignored")
        ix=d/"index.json"
        dump(ix,{"version":1,"archives":[]})
        spec=d/"target.json"
        if catalog:
            dump(spec,{"name":"batch-slice","revision":revision,"package":"src",
                       "namespace":"demo","roots":["run.blood","mixed_tests.blood::test:keep α"]})
        return d,repo,revision,files,ix,spec

    def cmd_full(self, exe, repo, revision, ix, out, git=None):
        git=git or self.git
        return [str(exe),"--workspace-check",str(repo),revision,"demo",str(self.provider),BLOOD,
                str(ix),sha(ix.read_bytes()),str(git),sha(git.read_bytes()),str(self.blood),self.blood_sha,str(out)]

    def cmd_graph(self, exe,repo,revision,out):
        return [str(exe),"--graph",str(repo),revision,"demo",str(self.git),self.git_sha,
                str(self.blood),self.blood_sha,str(out)]

    def cmd_prepare(self, exe,repo,spec,out):
        return [str(exe),"--prepare",str(spec),sha(spec.read_bytes()),str(repo),str(self.git),self.git_sha,
                str(self.reader),self.reader_sha,str(self.blood),self.blood_sha,str(out)]

    def go(self,cmd,out):
        start=time.monotonic()
        got=subprocess.run(cmd,capture_output=True)
        elapsed=time.monotonic()-start
        out.with_suffix(".stdout").write_bytes(got.stdout)
        out.with_suffix(".stderr").write_bytes(got.stderr)
        self.assertEqual(got.returncode,0,got.stderr.decode(errors="replace"))
        return elapsed

    def test_full_sha1_and_sha256_raw_blob_parity(self):
        for width in (40,64):
            with self.subTest(object_width=width):
                d,repo,revision,files,ix,_=self.fixture(width)
                old,new=d/"old",d/"new"
                before=self.go(self.cmd_full(self.old,repo,revision,ix,old),old)
                after=self.go(self.cmd_full(self.exe,repo,revision,ix,new),new)
                a,b=read(old/"inputs.json"),read(new/"inputs.json")
                self.assertEqual(a,b)
                self.assertEqual(a["original_file_sha256"],{k:sha(v) for k,v in files.items()})
                self.assertEqual(all_files(old/"pinned",source_stage=True),files)
                self.assertEqual(all_files(new/"pinned",source_stage=True),files)
                ro,rn=read(old/"receipt.json"),read(new/"receipt.json")
                for key in ("workspace","workspace_sha256","staged_tree_sha256","checked_packages","bindings","definitions","tracked_files","blood_files"):
                    self.assertEqual(ro[key],rn[key],key)
                self.assertEqual(read_status(old/"workspace-check.json"),read_status(new/"workspace-check.json"))
                dump(d/"parity.json",{"pass":True,"object_width":width,"original_files":len(files),
                    "blob_hashes":a["original_file_sha256"],"compiler_bindings":rn["bindings"],
                    "old_elapsed_seconds":before,"new_elapsed_seconds":after,
                    "time_note":"whole check wall time, not standalone Git benchmark"})

    def test_pure_graph_raw_blob_parity(self):
        d,repo,revision,files,_,_=self.fixture(40)
        old,new=d/"old",d/"new"
        before=self.go(self.cmd_graph(self.old,repo,revision,old),old)
        after=self.go(self.cmd_graph(self.exe,repo,revision,new),new)
        ro,rn=read(old/"receipt.json"),read(new/"receipt.json")
        for key in ("package_order","plan","original_file_sha256","original_package_manifest_sha256",
                    "checked_packages","bindings","workspace_sha256","staged_tree_sha256"):
            self.assertEqual(ro[key],rn[key],key)
        self.assertEqual(all_files(old/"pinned",source_stage=True),all_files(new/"pinned",source_stage=True))
        self.assertEqual(read_status(old/"check.json"),read_status(new/"check.json"))
        dump(d/"parity.json",{"pass":True,"mode":"pure local graph","files":len(ro["original_file_sha256"]),
            "old_elapsed_seconds":before,"new_elapsed_seconds":after})

    def test_catalog_and_live_fixed_point_parity(self):
        d,repo,revision,files,_,spec=self.fixture(40,catalog=True)
        old,new=d/"old",d/"new"
        before=self.go(self.cmd_prepare(self.old,repo,spec,old),old)
        after=self.go(self.cmd_prepare(self.exe,repo,spec,new),new)
        self.assertEqual(read(old/"index/catalog.json"),read(new/"index/catalog.json"))
        ro,rn=read(old/"stage/receipt.json"),read(new/"stage/receipt.json")
        for key in ("spec","workspace_sha256","package_manifest_sha256","package_manifest_original","rounds","files","test_selection"):
            self.assertEqual(ro[key],rn[key],key)
        self.assertEqual(len(ro["checks"]),len(rn["checks"]))
        for x,y in zip(ro["checks"],rn["checks"],strict=True):
            self.assertEqual((x["index"],x["exit_code"],x["stage_files"]),(y["index"],y["exit_code"],y["stage_files"]))
            name=f'check-{x["index"]}.json'
            self.assertEqual(read_status(old/"stage"/name),read_status(new/"stage"/name))
        self.assertEqual(all_files(old/"stage/pinned",source_stage=True),all_files(new/"stage/pinned",source_stage=True))
        dump(d/"parity.json",{"pass":True,"mode":"catalog+live","catalog_files":len(read(new/"index/catalog.json")["files"]),
            "selected_files":len(rn["files"]),"rounds":len(rn["checks"]),
            "old_elapsed_seconds":before,"new_elapsed_seconds":after})

    def test_source_reader_child_count_reduced(self):
        d,repo,revision,files,ix,_=self.fixture(40)
        log=d/"git-calls.jsonl"
        wrapper=d/"counting-git"
        script=(
            "#!/usr/bin/python3\n"
            "import json,os,sys\n"
            "args=sys.argv[1:]\n"
            f"with open({str(log)!r},'a') as f:f.write(json.dumps(args)+'\\n')\n"
            f"os.execv({str(self.git)!r},[{str(self.git)!r},*args])\n"
        )
        wrapper.write_text(script)
        wrapper.chmod(0o755)
        def counts():
            rows=[json.loads(x) for x in log.read_text().splitlines()]
            return {"direct_blob":sum(row[-3:-1]==["cat-file","blob"] for row in rows),
                    "batch":sum(row[-2:]==["cat-file","--batch"] for row in rows),
                    "git_children":len(rows)}
        def run(exe,out):
            log.write_text("")
            self.go(self.cmd_full(exe,repo,revision,ix,out,git=wrapper),out)
            return counts()
        old,new=d/"old",d/"new"
        a,b=run(self.old,old),run(self.exe,new)
        self.assertEqual(a["batch"],0)
        self.assertEqual(b["batch"],1)
        self.assertGreaterEqual(a["direct_blob"]-b["direct_blob"],len(files))
        self.assertLess(b["git_children"],a["git_children"])
        self.assertEqual(read(old/"inputs.json"),read(new/"inputs.json"))
        self.assertEqual(read_status(old/"workspace-check.json"),read_status(new/"workspace-check.json"))
        dump(d/"process-count.json",{"pass":True,"original_files":len(files),"old":a,"new":b,
            "note":"actual Git child count in synthetic full check only; no wall-time claim"})

    def fake_git(self,d,style):
        # Deliberately confined local protocol double. All non-batch calls
        # use the real local Git; a malformed response never leaves the
        # synthetic repo or contacts any remote. No shell is used.
        path=d/"fake-git"
        script=r'''#!/usr/bin/python3
import os, subprocess, sys
git=REAL_GIT
style=STYLE
args=sys.argv[1:]
if args[-2:] != ["cat-file","--batch"]:
    os.execv(git,[git,*args])
prefix=args[:-2]
for line in sys.stdin.buffer:
    oid=line.rstrip(b"\n").decode("ascii")
    data=subprocess.check_output([git,*prefix,"cat-file","blob",oid])
    head=f"{oid} blob {len(data)}\n".encode()
    if style=="wrong_oid":
        os.write(1,f'{"0"*len(oid)} blob {len(data)}\n'.encode());break
    if style=="wrong_kind":
        os.write(1,f"{oid} tree {len(data)}\n".encode());break
    if style=="bad_size":
        os.write(1,f"{oid} blob nope\n".encode());break
    if style=="oversize":
        os.write(1,f"{oid} blob 134217729\n".encode());break
    if style=="long_header":
        os.write(1,b"x"*300);break
    if style=="short_header":
        os.write(1,b"short");break
    if style=="short_body":
        os.write(1,f"{oid} blob 20\n".encode()+b"short");break
    if style=="delimiter":
        os.write(1,head+data+b"!");break
    if style=="bad_hash":
        changed=bytes((data[0]^1,))+data[1:] if data else b""
        os.write(1,head+changed+b"\n");break
    if style=="extra":
        os.write(1,head+data+b"\nextra");break
    sys.stdout.buffer.write(head+data+b"\n");sys.stdout.buffer.flush()
if style=="nonzero":sys.exit(3)
'''
        path.write_text(script.replace("REAL_GIT",repr(str(self.git))).replace("STYLE",repr(style)))
        path.chmod(0o755)
        return path

    def test_malformed_child_replies_refuse_before_compiler(self):
        for style,reason in (("wrong_oid","wrong/missing Git blob identity"),
                             ("wrong_kind","wrong/missing Git blob identity"),
                             ("bad_size","invalid Git blob size"),
                             ("oversize","exceeds bounded size"),
                             ("long_header","excessive Git cat-file header"),
                             ("short_header","truncated Git cat-file header"),
                             ("short_body","truncated Git blob payload"),
                             ("delimiter","missing Git blob payload delimiter"),
                             ("bad_hash","raw Git blob object hash differs"),
                             ("extra","unexpected trailing Git blob batch bytes"),
                             ("nonzero","local Git blob batch exited nonzero")):
            with self.subTest(style=style):
                d,repo,revision,files,ix,_=self.fixture(40)
                fake=self.fake_git(d,style)
                out=d/"refused"
                got=subprocess.run(self.cmd_full(self.exe,repo,revision,ix,out,git=fake),capture_output=True)
                (d/"protocol.stderr").write_bytes(got.stderr)
                self.assertNotEqual(got.returncode,0)
                self.assertIn(reason,got.stderr.decode(errors="replace"))
                self.assertFalse((out/"receipt.json").exists())
                self.assertFalse((out/"workspace-check.json").exists())


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ("exe","old","git","blood","reader","provider","work"):
        p.add_argument("--"+name,type=Path,required=True)
    a=p.parse_args();a.work.mkdir(parents=True,exist_ok=False)
    for name in ("exe","old","git","blood","reader","provider","work"):
        setattr(BatchTests,name,getattr(a,name).resolve())
    BatchTests.git_sha=sha(BatchTests.git.read_bytes());BatchTests.blood_sha=sha(BatchTests.blood.read_bytes())
    BatchTests.reader_sha=sha(BatchTests.reader.read_bytes())
    result=unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(BatchTests))
    raise SystemExit(0 if result.wasSuccessful() else 1)


if __name__=="__main__": main()
