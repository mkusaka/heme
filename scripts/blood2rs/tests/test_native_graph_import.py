"""Independent synthetic receipt mutations for the fresh native graph adapter.

A separate actual original-source proof runs the Blood-native graph stage and
official checker. These fixtures test validation boundaries only.
"""
import json
from pathlib import Path
import tempfile
import unittest
import sys
sys.path.insert(0,str(Path(__file__).resolve().parent.parent))
from checked_facts import workspace_digest
from native_graph_import import BLOOD,VERSION,validate_graph_result,selected_manifest,stage_files
from target_closure import TargetError,digest

REV="a"*40; HASHES=dict(compiler="b"*64,git="c"*64,stage="d"*64)
BINDINGS="e"*64
ORIGINAL_WS=b'Workspace { toolchain: "0.0.28", members: ["libs/*", "app"] }\n'
STAGED_WS=b'Workspace { toolchain: "0.0.28", members: ["libs/base", "libs/root"] }\n'
FILES={
 "libs/base/package.blood":b'Package { name:"base", caps:[] }\n',
 "libs/base/fn.blood":b'namespace base; pub fn val() -> u64 { 4 }\n',
 "libs/base/doc.bin":b"\x00\xff documentation\n",
 "libs/root/package.blood":b'Package {name:"root", caps:[], deps:[Dep {name:"base"}]}\n',
 "libs/root/fn.blood":b'namespace root; pub fn val() -> u64 { base.val() }\n',
}

def compact(x):return (json.dumps(x,sort_keys=True,separators=(",",":"))+"\n").encode()

class NativeGraphImportTests(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory()
        self.base=Path(self.tmp.name).resolve();self.root=self.base/"pinned";self.root.mkdir()
        self.orig=self.base/"original-workspace.blood";self.orig.write_bytes(ORIGINAL_WS)
        for p,data in {**FILES,"workspace.blood":STAGED_WS}.items():
            path=self.root/p;path.parent.mkdir(exist_ok=True,parents=True);path.write_bytes(data)
        self.check=self.base/"check.json";self.check.write_bytes(compact(dict(ok=True,stage="check",packages=["base","root"],diagnostics=[],bindings=BINDINGS)))
        (self.base/"check.stderr").write_bytes(b"")
        self.receipt=self.base/"receipt.json"
        self.r=dict(version=1,origin="live-official-graph-check",status="checked",checked_live=True,checked=True,
            compiler_sha=BLOOD,compiler_sha256=HASHES["compiler"],git_sha256=HASHES["git"],revision=REV,root_package="root",
            declared_member_count=3,package_order=["base","root"],
            plan={"base":dict(path="libs/base",crate="blood2rs_base",direct_dependencies=[],dependencies=[]),
                  "root":dict(path="libs/root",crate="blood2rs_root",direct_dependencies=["base"],dependencies=["base"])},
            checked_packages=["base","root"],bindings=BINDINGS,original_workspace_sha256=digest(ORIGINAL_WS),exit_code=0,
            original_file_sha256={p:digest(v) for p,v in FILES.items()},original_file_count=len(FILES),
            blood_files=sum(p.endswith(".blood") for p in FILES),
            original_package_manifest_sha256={p:digest(v) for p,v in FILES.items() if p.endswith("/package.blood")},
            checker_sha256=digest(self.check.read_bytes()),checker_stderr_sha256=digest(b""))
        self.refresh()
    def tearDown(self):self.tmp.cleanup()
    def write(self):self.receipt.write_bytes(compact(self.r))
    def refresh(self):
        self.r["workspace_sha256"]=workspace_digest(self.root)
        self.r["staged_tree_sha256"]=digest(json.dumps({p:digest(b) for p,b in stage_files(self.root).items()},sort_keys=True,separators=(",",":")).encode())
        self.write()
    def change(self,path,raw):
        p=self.root/path;p.parent.mkdir(exist_ok=True,parents=True);p.write_bytes(raw)
        self.r["original_file_sha256"][path]=digest(raw)
        if path.endswith("/package.blood"):self.r["original_package_manifest_sha256"][path]=digest(raw)
        self.r["original_file_count"]=len(self.r["original_file_sha256"])
        self.r["blood_files"]=sum(p.endswith(".blood") for p in self.r["original_file_sha256"])
        self.refresh()
    def validate(self):return validate_graph_result(self.base,REV,"root",HASHES)
    def reject(self,reason=None):
        with self.assertRaises(TargetError) as err:self.validate()
        if reason:self.assertIn(reason,str(err.exception))
    def test_success_exact_original_tree_and_bindings(self):
        fields,plan,selected,tree=self.validate()
        self.assertTrue(fields["checked"]);self.assertEqual(plan,self.r["plan"])
        self.assertEqual(selected,FILES);self.assertEqual(tree,{**FILES,"workspace.blood":STAGED_WS})
        self.assertEqual(fields["native_graph"]["selected_blood_sources"],2)
    def test_nonlive_refused(self):
        self.r["origin"]="replay";self.r["checked_live"]=False;self.write();self.reject("fresh complete")
    def test_rehashed_partial_official_checker_refused(self):
        self.check.write_bytes(compact(dict(ok=True,stage="check",packages=["root"],diagnostics=[],bindings=BINDINGS)))
        self.r["checker_sha256"]=digest(self.check.read_bytes());self.write();self.reject("partial or not clean")
    def test_cycle_or_late_reported_edge(self):
        self.r["plan"]["base"]["direct_dependencies"]=["root"];self.write();self.reject("not earlier")
    def test_transitive_reported_edge_missing(self):
        self.r["plan"]["root"]["dependencies"]=[];self.write();self.reject("transitive graph")
    def test_reported_dep_must_match_declared_literal(self):
        self.r["plan"]["root"]["direct_dependencies"]=[];self.r["plan"]["root"]["dependencies"]=[];self.write()
        self.reject("direct-dependency")
    def test_rehashed_capability_or_native_dependency_manifest_rejected(self):
        self.change("libs/root/package.blood",b'Package {name:"root",caps:[],deps:[Dep {name:"base",allow_ffi:true}]}\n')
        self.reject("literal graph field")
    def test_nested_or_native_file_rejected_even_rehashed(self):
        self.change("libs/root/native.c",b'/* not executed */')
        self.reject("outside one pure")
    def test_missing_original_doc(self):
        (self.root/"libs/base/doc.bin").unlink()
        self.reject("file identity")
    def test_unexpected_file(self):
        (self.root/"surprise.txt").write_text("extra")
        self.refresh();self.reject("unexpected file")
    def test_original_workspace_pattern_identity(self):
        self.orig.write_bytes(b'Workspace {toolchain:"0.0.28", members:["somewhere/*"]}\n')
        self.r["original_workspace_sha256"]=digest(self.orig.read_bytes());self.write()
        self.reject("member mismatch")
    def test_bad_crate_name(self):
        self.r["plan"]["root"]["crate"]="blood2rs_base";self.write();self.reject("overlap")
    def test_symlink_rejected(self):
        p=self.root/"libs/base/doc.bin";raw=p.read_bytes();p.unlink();q=self.root/"doc";q.write_bytes(raw);p.symlink_to(q)
        self.reject("linked")
    def test_manifest_literal_no_entry_or_external(self):
        for v in (b'Package {name:"root",caps:[],entry:"root.main"}',
                  b'Package {name:"root",caps:[],deps:[Dep {name:"base",source:.Blood}]}',
                  b'Package {name:"root",caps:[.Process],deps:[]}',
                  b'Package {name:"root",caps:[],ffi:.Some {value:Ffi {}}}',
                  b'Package {name:"root",caps:[],deps:[Dep {name:"base"},Dep {name:"base"}]}'):
            with self.subTest(v=v),self.assertRaises(TargetError):
                selected_manifest(v,"root",[])
    def test_wire_malformed_refused(self):
        self.r.pop("plan");self.write();self.reject()

if __name__=="__main__":unittest.main()
