"""Fail-closed tests for actual entry observations; no compiler execution here."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
from types import SimpleNamespace

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from target_closure import TargetError,digest
from workspace_entry_facts import (check_anchor_rows, exact_entry, entry_observation,
                                   projected_manifest, regular_tree, locked_physical_path, read_actual_entry_batch)
from target_workspace import inventory
from target import VERSION


class WorkspaceEntryFactsTests(unittest.TestCase):
    def setUp(self):
        self.files={
            "workspace.blood":f'Workspace {{ toolchain:"{VERSION}", members:["app"] }}'.encode(),
            "app/package.blood":b'Package { name:"app", entry:"app.main", caps:[] }',
            "app/main.blood":b'namespace app\nfn main() { }\n',
            "app/sub.blood":b'namespace app.sub\nfn main() { }\n',
        }
        self.graph=inventory(self.files,"app")
        self.entry=exact_entry(self.files,self.graph)

    def test_unique_original_manifest_entry(self):
        self.assertEqual(self.entry["file"],"app/main.blood")
        self.assertEqual(self.entry["name"],"app.main")
        self.assertEqual(self.entry["source_sha256"],digest(self.files["app/main.blood"]))
        f=dict(self.files);f["app/two.blood"]=self.files["app/main.blood"]
        with self.assertRaises(TargetError):exact_entry(f,self.graph)
        f=dict(self.files);del f["app/main.blood"]
        with self.assertRaises(TargetError):exact_entry(f,self.graph)

    def test_source_projection_retains_literal_members_and_refuses_unknown_policy(self):
        self.assertEqual(projected_manifest(self.files["workspace.blood"]),
            f'Workspace {{ toolchain: "{VERSION}", members: ["std", "app"] }}\n'.encode())
        for bad in (f'Workspace {{ toolchain:"{VERSION}", members:["app"], flags:[] }}',
                    f'Workspace {{ toolchain:"{VERSION}", members:["std","app"] }}',
                    f'Workspace {{ toolchain:"{VERSION}", members:["app","app"] }}',
                    f'Workspace {{ toolchain:"{VERSION}", members:["../app"] }}',
                    f'Workspace {{ toolchain:"{VERSION}", members:["app"+other] }}',
                    f'Workspace {{ toolchain:"{VERSION}", members:["app"] }} extra',
                    f'Workspace {{ toolchain:"{VERSION}" + other, members:["app"] }}'):
            with self.subTest(bad=bad),self.assertRaises((TargetError,IndexError)):
                projected_manifest(bad.encode())

    def proper_entry(self):
        e=self.entry
        body=e["name"]+"#cfg"
        declaration=dict(caller=e["name"],body=body,file=e["file"],kind="fn",start=e["start"],end=e["end"])
        facts=dict(declarations=[dict(declaration,phase="typed"),dict(declaration,phase="checked")],
                   access_body_kinds=[dict(caller=e["name"],identity_match=True,facts_complete=True)],
                   checked_bodies=[dict(caller=e["name"],loans=[],drops=[])],
                   calls=[])
        syntax={"declarations":[dict(kind="fn",canonical=e["name"],start=e["start"],end=e["end"],id=0)]}
        return facts,syntax

    def test_entry_actual_access_and_span_required(self):
        f,s=self.proper_entry()
        row=entry_observation(self.entry,f,s,[])
        self.assertTrue(row["compiler_resolved"]);self.assertTrue(row["complete_access_body"])
        f,s=self.proper_entry();f["access_body_kinds"][0]["facts_complete"]=False
        with self.assertRaises(TargetError):entry_observation(self.entry,f,s,[])
        f,s=self.proper_entry();f["declarations"].pop()
        with self.assertRaises(TargetError):entry_observation(self.entry,f,s,[])
        f,s=self.proper_entry();s["declarations"][0]["start"]+=1
        with self.assertRaises(TargetError):entry_observation(self.entry,f,s,[])

    def test_reference_classes_and_unavailable_are_not_inferred(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d).resolve();app="app/main.blood";std="std/core.blood";cache="external/lib.blood"
            sd={std:b"namespace std"};ld={str(root/cache):{"sha256":digest(b"namespace lib")}}
            for p,b in {**self.files,**sd,cache:b"namespace lib"}.items():
                q=root/p;q.parent.mkdir(parents=True,exist_ok=True);q.write_bytes(b)
            refs=[dict(status="item_anchor",file=p,start=0,end=9,caller=self.entry["name"]) for p in (app,std,str(root/cache))]
            refs.append(dict(status="location_unavailable",file=None,start=None,end=None,caller=self.entry["name"]))
            out=check_anchor_rows({app:{"references":refs}},root,self.files,sd,ld)
            self.assertEqual({r["reference"]["source_class"] for r in out},{"application","std","locked","unavailable"})
            (root/cache).write_bytes(b"namespace bad")
            with self.assertRaises(TargetError):check_anchor_rows({app:{"references":refs}},root,self.files,sd,ld)
            with self.assertRaises(TargetError):
                check_anchor_rows({app:{"references":[dict(status="item_anchor",file="../other",start=0,end=1)]}},
                                  root,self.files,sd,ld)

    def test_pinned_compiler_virtual_locked_paths(self):
        sha="a"*64;key=sha+"/service.blood";physical="/external/cache/"+key
        locked={physical:{"cache_relative":key,"sha256":"b"*64}}
        self.assertEqual(locked_physical_path(".blood/pkgs/"+key,locked),(physical,locked[physical]))
        self.assertIsNone(locked_physical_path("local/service.blood",locked))
        for bad in (".blood/pkgs/short/service.blood",".blood/pkgs/"+sha+"/../service.blood",
                    ".blood/pkgs/"+"c"*64+"/service.blood",".blood/pkgs/"+sha+"/other.blood"):
            with self.assertRaises(TargetError):locked_physical_path(bad,locked)
        with self.assertRaises(TargetError):
            locked_physical_path(".blood/pkgs/"+key,{**locked,"/another/cache/"+key:locked[physical]})

    def test_actual_batch_writes_each_verified_manifest_row(self):
        # This is a transport/write regression fixture, not a compiler proof.
        with tempfile.TemporaryDirectory() as d:
            base=Path(d).resolve()
            root=base/"pinned";root.mkdir()
            out=base/"run";out.mkdir()
            reader=base/"reader";reader.write_bytes(b"reader")
            adapter=base/"patch";adapter.write_bytes(b"patch")
            selected={name:data for name,data in self.files.items() if name.endswith(".blood")
                      and name.startswith("app/") and "main" in name or name=="app/sub.blood"}
            for path,data in selected.items():
                f=root/path;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(data)
            from checked_facts import workspace_digest
            receipt=dict(compiler_sha="compiler",workspace_sha256=workspace_digest(root),
                         exporter_sha256=digest(reader.read_bytes()),
                         adapter_patch_sha256=digest(adapter.read_bytes()),
                         locked_source_identities_sha256="d"*64)
            facts={name:{"actual":"fixture","source":name} for name in selected}
            syntax={name:{"source":name,"kind":"fixture"} for name in selected}
            with patch("workspace_entry_facts.subprocess.run",return_value=SimpleNamespace(returncode=0)), \
                 patch("workspace_entry_facts.decode_actual_entry_batch",return_value=(facts,syntax)):
                self.assertEqual(read_actual_entry_batch(out,root,selected,{},receipt,reader,adapter,{}),(facts,syntax))
            actual=(out/"entry-reports.json").read_bytes()
            self.assertEqual(receipt["entry_reports_sha256"],digest(actual))
            manifest=json.loads(actual)
            self.assertEqual(manifest["scope"],"entry-observation-only; not slice import")
            self.assertEqual([x["relative"] for x in manifest["files"]],sorted(selected))
            for row in manifest["files"]:
                self.assertEqual(row["source_sha256"],digest(selected[row["relative"]]))
                for k,table in (("facts",facts),("syntax",syntax)):
                    raw=(out/"batch-reader"/row[k]).read_bytes()
                    self.assertEqual(row[k+"_sha256"],digest(raw))
                    self.assertEqual(json.loads(raw),table[row["relative"]])

    def test_cache_links_are_refused(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d).resolve();(root/"file").write_bytes(b"x")
            self.assertEqual(regular_tree(root),{"file":digest(b"x")})
            (root/"link").symlink_to(root/"file")
            with self.assertRaises(TargetError):regular_tree(root)


if __name__=="__main__":unittest.main()
