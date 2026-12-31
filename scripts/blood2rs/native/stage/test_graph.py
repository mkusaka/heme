#!/usr/bin/env python3
"""Actual native graph executable tests on disposable, local synthetic Git repos.

Only the trusted official compiler's offline check is invoked; no package
entry, host capability, build or test runtime executes.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import unittest


def sha(data):
    return hashlib.sha256(data).hexdigest()


def manifest(name,deps=(),extra=""):
    dep=(" deps: ["+", ".join('Dep {name: '+json.dumps(d)+'}' for d in deps)+"],") if deps else ""
    return ("Package { name: "+json.dumps(name)+", caps: [],"+dep+extra+" }\n").encode()


def package(files,path,name,deps=(),source=None,raw_manifest=None):
    files[path+"/package.blood"]=raw_manifest or manifest(name,deps)
    files[path+"/lib.blood"]=source if source is not None else f"namespace {name};\npub fn val() -> u64 {{ 1 }}\n".encode()


def workspace(patterns=("libs/*",)):
    return ("Workspace {toolchain: \"0.0.28\",members: "+json.dumps(list(patterns))+"}\n").encode()


class GraphTests(unittest.TestCase):
    seq=0
    def fixture(self,files,patterns=("libs/*",),links=()):
        GraphTests.seq+=1
        d=self.work/f"graph-{GraphTests.seq:03d}"
        d.mkdir();repo=d/"repo";repo.mkdir()
        complete={"workspace.blood":workspace(patterns),**files}
        for path,data in complete.items():
            p=repo/path;p.parent.mkdir(exist_ok=True,parents=True);p.write_bytes(data)
        for dest,target in links:(repo/dest).symlink_to(target)
        subprocess.run([str(self.git),"-C",str(repo),"init","--quiet","--template="],check=True)
        subprocess.run([str(self.git),"-C",str(repo),"add","."],check=True)
        subprocess.run([str(self.git),"-C",str(repo),"-c","user.name=fixture","-c","user.email=fixture@localhost","commit","-qm","local pure graph test"],check=True)
        rev=subprocess.check_output([str(self.git),"-C",str(repo),"rev-parse","HEAD"],text=True).strip()
        return d,repo,rev
    def run_graph(self,repo,rev,entry,out,success=False,reason=None):
        cmd=[str(self.exe),"--graph",str(repo),rev,entry,str(self.git),self.git_sha,str(self.blood),self.blood_sha,str(out)]
        result=subprocess.run(cmd,capture_output=True)
        if not success:
            self.assertNotEqual(result.returncode,0,result.stderr.decode(errors="replace"))
            self.assertFalse((out/"receipt.json").exists())
            if reason:self.assertIn(reason,result.stderr.decode(errors="replace"))
            return result
        self.assertEqual(result.returncode,0,result.stderr.decode(errors="replace"))
        r=json.loads((out/"receipt.json").read_bytes())
        self.assertTrue(r["checked_live"]);self.assertEqual(r["origin"],"live-official-graph-check")
        self.assertEqual(r["revision"],rev);self.assertEqual(r["root_package"],entry)
        raw=(out/"check.json").read_bytes();status=json.loads(raw)
        self.assertEqual(sha(raw),r["checker_sha256"])
        self.assertTrue(status["ok"]);self.assertEqual(status["diagnostics"],[])
        self.assertEqual(r["checked_packages"],status["packages"])
        self.assertEqual(r["bindings"],status["bindings"])
        for path,h in r["original_file_sha256"].items():
            self.assertEqual(sha((out/"pinned"/path).read_bytes()),h)
        return r
    def reject(self,files,reason,entry="root",patterns=("libs/*",),links=()):
        d,repo,rev=self.fixture(files,patterns,links)
        return self.run_graph(repo,rev,entry,d/"out",reason=reason)
    def test_actual_dependency_order_transitive_doc_bytes_dirty_checkout(self):
        files={}
        package(files,"libs/base","base",source=b'namespace base;\npub fn val() -> u64 { 3 }\n')
        package(files,"libs/mid","mid",("base",),b'namespace mid;\npub fn val() -> u64 { base.val() }\n')
        package(files,"libs/top","root",("mid",),b'namespace root;\npub fn val() -> u64 { mid.val() }\n')
        package(files,"app","hostapp",raw_manifest=b'Package {name:"hostapp",caps:[.Fs],entry:"hostapp.main"}\n')
        files["libs/base/notes.bin"]=b"arbitrary regular documentation bytes\x00\xff\n"
        d,repo,rev=self.fixture(files,("libs/*","app"))
        (repo/"libs/base/lib.blood").write_bytes(b"dirty overlay deliberately not valid Blood")
        r=self.run_graph(repo,rev,"root",d/"out",success=True)
        self.assertEqual(r["package_order"],["base","mid","root"])
        self.assertEqual(r["plan"]["root"]["direct_dependencies"],["mid"])
        self.assertEqual(r["plan"]["root"]["dependencies"],["base","mid"])
        self.assertEqual(r["declared_member_count"],4)
        expected={p:sha(data) for p,data in files.items() if p.startswith("libs/")}
        self.assertEqual(r["original_file_sha256"],expected)
        self.assertEqual((d/"out/pinned/libs/base/notes.bin").read_bytes(),files["libs/base/notes.bin"])
        self.assertFalse((d/"out/pinned/app").exists())
    def test_cycle(self):
        files={};package(files,"libs/root","root",("dep",));package(files,"libs/dep","dep",("root",))
        self.reject(files,"cycle")
    def test_unknown_or_external_dependency(self):
        files={};package(files,"libs/root","root",("not_local",))
        self.reject(files,"external declared dependency")
    def test_capability_ffi_entry_and_native_dependency_refused(self):
        for raw,reason in (
            (b'Package {name:"root",caps:[.Fs]}\n',"capability-bearing"),
            (b'Package {name:"root",caps:[],entry:"root.main"}\n',"non-pure"),
            (b'Package {name:"root",caps:[],ffi:.Some {value:Ffi {symbols:["bad"]}}}\n',"non-pure"),
            (b'Package {name:"root",caps:[],deps:[Dep {name:"dep",allow_ffi:true}]}\n',"literal graph manifest token"),
            (b'Package {name:"root",caps:[],deps:[Dep {name:"dep",source:.Blood}]}\n',"literal graph manifest token"),
        ):
            with self.subTest(raw=raw):
                files={};package(files,"libs/root","root",raw_manifest=raw);package(files,"libs/dep","dep")
                self.reject(files,reason)
    def test_duplicate_member_name(self):
        files={};package(files,"libs/root","root");package(files,"libs/other","root")
        self.reject(files,"duplicate declared workspace package")
    def test_unsupported_workspace_pattern(self):
        files={};package(files,"libs/root","root")
        self.reject(files,"unsupported/duplicate workspace member pattern",patterns=("libs/[a-z]*",))
    def test_nested_package_and_native_artifact(self):
        for extra,reason in (("libs/root/nested/package.blood","nested package"),("libs/root/native.c","native file"),("libs/root/libthing.a","native file")):
            with self.subTest(extra=extra):
                files={};package(files,"libs/root","root");files[extra]=manifest("nested") if extra.endswith(".blood") else b"not executed"
                self.reject(files,reason)
    def test_nonregular_selected_git_entry(self):
        files={};package(files,"libs/root","root")
        self.reject(files,"nonregular selected graph entry",links=(("libs/root/link.blood","lib.blood"),))
    def test_crate_name_collision(self):
        files={};package(files,"libs/root","root",("a-b","a.b"))
        package(files,"libs/one","a-b",source=b'namespace dummy1;\npub fn val() -> u64 {1}\n')
        package(files,"libs/two","a.b",source=b'namespace dummy2;\npub fn val() -> u64 {1}\n')
        self.reject(files,"crate name collision")
    def test_immutable_input_output_refused_before_creation(self):
        files={};package(files,"libs/root","root")
        d,repo,rev=self.fixture(files)
        out=repo/"unexpected-stage-output"
        self.run_graph(repo,rev,"root",out,reason="output is within immutable input")
        self.assertFalse(out.exists())
        # A directory inside the official toolchain is also forbidden; the
        # route must reject it before attempting to create the directory.
        # Use a private fake toolchain path rather than a real toolchain.
        fake=d/"toolchain";fake.mkdir()
        fakeexe=fake/"blood";fakeexe.write_bytes(b"never execute")
        cmd=[str(self.exe),"--graph",str(repo),rev,"root",str(self.git),self.git_sha,str(fakeexe),sha(fakeexe.read_bytes()),str(fake/"out")]
        result=subprocess.run(cmd,capture_output=True)
        self.assertNotEqual(result.returncode,0)
        self.assertIn(b"output is within immutable input",result.stderr)
        self.assertFalse((fake/"out").exists())
    def test_revision_mismatch(self):
        files={};package(files,"libs/root","root")
        d,repo,rev=self.fixture(files)
        self.run_graph(repo,"1"*40,"root",d/"out",reason="HEAD differs")
    def test_actual_official_refusal_keeps_raw_check(self):
        files={};package(files,"libs/root","root",source=b'namespace root;\npub fn val() -> u64 { missing_symbol() }\n')
        d,repo,rev=self.fixture(files);out=d/"out"
        self.run_graph(repo,rev,"root",out,reason="complete clean graph check")
        self.assertFalse(json.loads((out/"check.json").read_bytes())["ok"])
        self.assertIn("missing_symbol",(out/"check.json").read_text())

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    for arg in ("exe","git","blood","work"):ap.add_argument("--"+arg,type=Path,required=True)
    a=ap.parse_args();a.work.mkdir(parents=True,exist_ok=False)
    GraphTests.work=a.work.resolve();GraphTests.exe=a.exe.resolve();GraphTests.git=a.git.resolve();GraphTests.blood=a.blood.resolve()
    GraphTests.git_sha=sha(GraphTests.git.read_bytes());GraphTests.blood_sha=sha(GraphTests.blood.read_bytes())
    result=unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(GraphTests))
    raise SystemExit(0 if result.wasSuccessful() else 1)
if __name__=="__main__":main()
