"""Synthetic wire fixtures for validation-only native preparation import.

These tests do not claim that their fabricated checker JSON came from a real
compiler. The integration proof separately runs the actual Blood-native
--prepare command and exact official checker against a pinned original.
"""
import copy
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parent.parent))
from checked_facts import workspace_digest
from target_closure import TargetError,digest
from native_stage_import import BLOOD,VERSION,checked_mask,safe_leaf_manifest,validate_preparation


def compact(x):
    return (json.dumps(x,sort_keys=True,ensure_ascii=False,separators=(",",":"))+"\n").encode()


SPEC=dict(name="demo-slice",revision="a"*40,package="src",namespace="demo",
          roots=["run.blood","mix_tests.blood::test:safe α"])
HASHES=dict(compiler="b"*64,stage="c"*64,indexer="d"*64,git="e"*64)
MANIFEST=b'Package { name: "demo", version: "0.1.0", caps: [] }\n'
WORKSPACE=f'Workspace {{ toolchain: "{VERSION}", members: ["src"] }}\n'.encode()
ROOT=b'namespace demo\nfn run() -> u64 { helper() }\n'
LIB=b'// \xce\xb1\r\nnamespace demo;\r\nfn helper() -> u64 { 7 }\r\nfn omitted() -> u64 { 0 }\r\n'
TESTS='namespace demo;\ntest "safe α" { assert true }\ntest "omitted" { assert false }\n'.encode()

def declaration(path,src,kind,name,raw):
    at=src.index(raw)
    return dict(path=path,start=at,end=at+len(raw),kind=kind,name=name,namespace="demo")

ROOT_DECL=declaration("src/run.blood",ROOT,"fn","run",b"fn run() -> u64 { helper() }")
HELPER=declaration("src/lib.blood",LIB,"fn","helper",b"fn helper() -> u64 { 7 }")
OTHER=declaration("src/lib.blood",LIB,"fn","omitted",b"fn omitted() -> u64 { 0 }")
SAFE=declaration("src/mix_tests.blood",TESTS,"test","safe α",'test "safe α" { assert true }'.encode())
OMITTED=declaration("src/mix_tests.blood",TESTS,"test","omitted",b'test "omitted" { assert false }')

def ns(data,semicolon=True):
    raw=b"namespace demo"+(b";" if semicolon else b"")
    at=data.index(raw);return dict(start=at,end=at+len(raw))

def source_row(path,data,decls,namespace,test=False):
    return dict(path=path,source=data.decode(),original_sha256=digest(data),
                namespaces=[namespace],declarations=decls,parse_error="",call_sites=[],
                call_error="",test_indexed=test,index_report_sha256="f"*64,unpositioned_calls=0)

def selected(path,data,decls,namespaces,root=False):
    staged=data if root else checked_mask(data,[(s["start"],s["end"]) for s in [*namespaces,*decls]])
    return dict(path=path,source=staged.decode(),root=root,original_sha256=digest(data),
                staged_sha256=digest(staged),bytes=len(staged),declarations=[] if root else decls)


class ImportTests(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory()
        self.base=Path(self.tmp.name).resolve()
        self.index=self.base/"index"
        self.stage=self.base/"stage"
        self.root=self.stage/"pinned"
        self.index.mkdir();self.stage.mkdir();self.root.mkdir()
        self.cat=dict(version=1,producer="compiler-syntax-index-v1",spec=copy.deepcopy(SPEC),
            indexer_sha256=HASHES["indexer"],package_manifest_sha256=digest(MANIFEST),
            manifests=[dict(path="src/package.blood",source=MANIFEST.decode(),original_sha256=digest(MANIFEST))],
            files=[
               source_row("src/lib.blood",LIB,[HELPER,OTHER],ns(LIB)),
               source_row("src/mix_tests.blood",TESTS,[SAFE,OMITTED],ns(TESTS),True),
               source_row("src/run.blood",ROOT,[ROOT_DECL],ns(ROOT,False))
            ])
        self.cat_path=self.index/"catalog.json"
        self.cat_path.write_bytes(compact(self.cat))
        for f in self.cat["files"]:
            p=self.index/"blobs"/f["path"];p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(f["source"].encode())
        whole=selected("src/run.blood",ROOT,[],[],True)
        helper=selected("src/lib.blood",LIB,[HELPER],[ns(LIB)])
        test=selected("src/mix_tests.blood",TESTS,[SAFE],[ns(TESTS)])
        self.files=[helper,test,whole]
        for row in self.files:
            p=self.root/row["path"];p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(row["source"].encode())
        (self.root/"src/package.blood").write_bytes(MANIFEST);(self.root/"workspace.blood").write_bytes(WORKSPACE)
        self.round=dict(added=[dict(symbol="helper",uses=[dict(file="src/run.blood",line=2,column=19)],
                                    definition=HELPER)],unresolved=[],other=[])
        (self.stage/"round-0.json").write_bytes(compact(self.round))
        diag="[load] rejected unbound_name: helper (src/run.blood) at src/run.blood:2:19"
        statuses=[dict(ok=False,stage="load",packages=[],diagnostics=[diag]),
                  dict(ok=True,stage="check",packages=["demo"],diagnostics=[],roots="9"*64)]
        checks=[]
        for i,rows in enumerate(([test,whole],self.files)):
            raw=compact(statuses[i]);(self.stage/f"check-{i}.json").write_bytes(raw)
            (self.stage/f"check-{i}.stderr").write_bytes(b"")
            c=dict(index=i,exit_code=(1-i),check_sha256=digest(raw),stderr_sha256=digest(b""),
                   stage_files=[dict(path=f["path"],sha256=f["staged_sha256"]) for f in rows])
            checks.append(c);(self.stage/f"check-{i}.receipt.json").write_bytes(compact(c))
        self.live=dict(version=1,origin="live-official-check",checked_live=True,compiler_sha=BLOOD,
                     compiler_sha256=HASHES["compiler"],git_sha256=HASHES["git"],
                     revision=SPEC["revision"],spec=copy.deepcopy(SPEC),catalog_sha256=digest(self.cat_path.read_bytes()),
                     workspace_sha256=workspace_digest(self.root),package_manifest_sha256=digest(MANIFEST),
                     package_manifest_original=False,checks=checks,rounds=[self.round],files=self.files,
                     test_selection={"src/mix_tests.blood":dict(original_sha256=digest(TESTS),
                                            whole_file=False,selected=[SAFE],unselected=[OMITTED])})
        self.receipt=self.stage/"receipt.json";self.write_live()
    def tearDown(self):self.tmp.cleanup()
    def write_live(self):self.receipt.write_bytes(compact(self.live))
    def write_catalog(self):
        self.cat_path.write_bytes(compact(self.cat))
        self.live["catalog_sha256"]=digest(self.cat_path.read_bytes());self.write_live()
    def validate(self):return validate_preparation(self.base,compact(SPEC),HASHES)
    def reject(self,reason=None):
        with self.assertRaises(TargetError) as err:self.validate()
        if reason:self.assertIn(reason,str(err.exception))
    def test_happy_masks_origins_and_round_order(self):
        fields,files,tree=self.validate()
        self.assertTrue(fields["checked"]);self.assertEqual(fields["selected_files"],3)
        self.assertEqual(fields["root_declarations"],1);self.assertEqual(fields["added_declarations"],1)
        self.assertEqual(fields["native_stage"]["actual_check_rounds"],2)
        self.assertEqual(tree["src/lib.blood"],files["src/lib.blood"])
        self.assertNotIn(b"omitted",files["src/lib.blood"]);self.assertNotIn(b"omitted",files["src/mix_tests.blood"])
    def test_refuse_replay_and_missing_receipt(self):
        self.live["origin"]="archived-official-check";self.live["checked_live"]=False;self.write_live()
        self.reject("non-live")
    def test_rehashed_invalid_compiler_check(self):
        raw=compact(dict(ok=True,stage="check",packages=["other"],diagnostics=[],roots="9"*64))
        (self.stage/"check-1.json").write_bytes(raw)
        self.live["checks"][1]["check_sha256"]=digest(raw)
        (self.stage/"check-1.receipt.json").write_bytes(compact(self.live["checks"][1]))
        self.write_live();self.reject("fixpoint")
    def test_rehashed_round_stage_mismatch(self):
        self.live["checks"][0]["stage_files"][0]["sha256"]="0"*64
        (self.stage/"check-0.receipt.json").write_bytes(compact(self.live["checks"][0]))
        self.write_live();self.reject("round stage")
    def test_mutated_original_index_blob(self):
        (self.index/"blobs/src/lib.blood").write_bytes(LIB+b" ")
        self.reject("original source index")
    def test_changed_staged_bytes(self):
        (self.root/"src/lib.blood").write_bytes(LIB)
        self.reject("physical/original bytes differ")
    def test_rehashed_injected_source_even_with_equal_size(self):
        row=self.live["files"][0]
        old=row["source"].encode()
        new=old.replace(b"fn helper",b"fn attack",1)
        self.assertEqual(len(old),len(new))
        row["source"]=new.decode();row["staged_sha256"]=digest(new)
        (self.root/row["path"]).write_bytes(new)
        self.live["checks"][-1]["stage_files"][0]["sha256"]=digest(new)
        (self.stage/"check-1.receipt.json").write_bytes(compact(self.live["checks"][1]))
        self.live["workspace_sha256"]=workspace_digest(self.root)
        self.write_live();self.reject("round stage")
    def test_missing_unselected_test(self):
        self.live["test_selection"]["src/mix_tests.blood"]["unselected"]=[];self.write_live();self.reject("mixed-test")
    def test_indexer_provenance(self):
        self.cat["indexer_sha256"]="1"*64;self.write_catalog();self.reject("compiler catalog")
    def test_symlink_refused(self):
        p=self.root/"src/lib.blood";data=p.read_bytes();p.unlink();q=self.root/"outside.txt";q.write_bytes(data);p.symlink_to(q)
        self.reject("linked")
    def test_malformed_wire_rejection(self):
        self.live.pop("checks");self.write_live();self.reject()
    def test_leaf_manifest_literal_only(self):
        safe_leaf_manifest(b'// comment\nPackage { name: "demo" caps: [] batches: [Batch {name:"tests" marks:[.Leaf] include:["src/*"]}] }',"demo")
        for unsafe in (b'Package {name:"demo" caps:[.Fs]}',
                       b'Package {name:"demo" caps:[] entry:"demo.run"}',
                       b'Package {name:"demo" caps:[] deps:[]}',
                       b'Package {name:"demo" caps:[] caps:[]}',
                       b'Package {name:"other" caps:[]}',
                       b'Package {name:"demo" caps:[] batches:[Batch {name:"x" deps:[]}]}'):
            with self.subTest(unsafe=unsafe),self.assertRaises(TargetError):
                safe_leaf_manifest(unsafe,"demo")

if __name__=="__main__":unittest.main()

