#!/usr/bin/env python3
"""Isolated synthetic differential/negative tests of the actual Blood CLI.

No original app runtime is executed. Synthetic transcripts are test data;
only --live cases invoke the pinned official compiler.
"""
import argparse
import copy
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from catalog import build_catalog, compact, digest, normalize_compare
from target_closure import Closure, Target, TargetError, wire

SPEC = dict(name="test-slice",revision="1"*40,namespace="demo",package="src",roots=["run.blood"])
MANIFEST = b'Package { name: "demo" version: "0.1.0" caps: [] }\n'
ROOT = b'namespace demo\nfn run() -> u64 { helper() }\n'
LIB = (b'// UTF-8: \xce\xb1\r\nnamespace demo;\r\n'
       b'priv const N: u64 = 42;\r\n'
       b'@inline\npriv fn helper() -> u64 { N }\r\n'
       b'fn other() -> str { "helper" }\r\n')
FILES={"src/package.blood":MANIFEST,"src/run.blood":ROOT,"src/lib.blood":LIB}


def diagnostic(src,symbol,path):
    at=src.index(symbol.encode())
    before=src[:at]
    line=before.count(b"\n")+1
    col=at-before.rfind(b"\n")
    return f"[load] rejected unbound_name: {symbol} ({path}) at {path}:{line}:{col}"


def status(ok,diags=(),stage=None,packages=None):
    return dict(ok=ok,stage=stage or ("check" if ok else "load"),
                packages=packages if packages is not None else (["demo"] if ok else []),
                diagnostics=list(diags))


def transcript(c,states,*,require_progress=True):
    result=[]
    for s in states:
        raw=compact(s)
        result.append(dict(stage_files=[dict(path=p,sha256=v["staged_sha256"]) for p,v in sorted(c.manifest().items())],
                           check_sha256=digest(raw),check_json=raw.decode()))
        if not s["ok"]:
            added=c.include_requested(s["diagnostics"])
            if require_progress and not added:
                raise AssertionError("test fixture unexpectedly had no progress")
    return dict(version=1,origin="archived-official-check",rounds=result)


def transitive():
    c=Closure(Target.parse(SPEC),FILES)
    t=transcript(c,[status(False,[diagnostic(ROOT,"helper","src/run.blood")]),
                    status(False,[diagnostic(LIB,"N","src/lib.blood")]),status(True)])
    return build_catalog(SPEC,FILES),t,c


class StageTests(unittest.TestCase):
    seq=0
    def new_dir(self):
        StageTests.seq+=1
        p=self.work/f"case-{StageTests.seq:03d}"
        p.mkdir()
        return p
    def run_replay(self,cat,t,success=False,*,raw_cat=None,raw_t=None,symlink=False,existing=False):
        d=self.new_dir()
        cp=d/"catalog.json";tp=d/"transcript.json";out=d/"report.json"
        cb=compact(cat) if raw_cat is None else raw_cat
        tb=compact(t) if raw_t is None else raw_t
        cp.write_bytes(cb);tp.write_bytes(tb)
        if symlink:
            p=d/"catalog-link.json";p.symlink_to(cp);cp=p
        if existing:out.write_bytes(b"existing")
        exe=str(self.exe)
        result=subprocess.run([exe,"--replay",str(cp),digest(cb),str(tp),digest(tb),str(out)],capture_output=True)
        if success:
            self.assertEqual(result.returncode,0,result.stderr.decode(errors="replace"))
            return wire(out.read_bytes())
        self.assertNotEqual(result.returncode,0)
        self.assertEqual(out.exists(),existing,result.stderr.decode(errors="replace"))
        if existing:self.assertEqual(out.read_bytes(),b"existing")
        self.assertTrue(result.stderr)
        return result.stderr.decode(errors="replace")
    def compare(self,spec,files,states):
        c=Closure(Target.parse(spec),files)
        t=transcript(c,states)
        report=self.run_replay(build_catalog(spec,files),t,success=True)
        x=normalize_compare(report,c)
        self.assertTrue(x["byte_identical"])
        return report,x

    def test_transitive_unicode_crlf_mask(self):
        cat,t,c=transitive()
        report=self.run_replay(cat,t,success=True)
        self.assertEqual(normalize_compare(report,c)["added_declarations"],2)
        f=next(x for x in report["files"] if x["path"]=="src/lib.blood")
        self.assertEqual(len(f["source"].encode()),len(LIB))
        self.assertEqual(f["source"].encode().count(b"\r\n"),LIB.count(b"\r\n"))
        self.assertNotIn("other",f["source"])
    def test_associated_constructor_only_exact_ast_site(self):
        root=b'namespace demo\nstruct T {}\nfn run() -> T { T.make() }\n'
        lib=b'namespace demo;\nfn T.make() -> T { T {} }\n'
        files={**FILES,"src/run.blood":root,"src/lib.blood":lib}
        at=root.index(b"T.make");line=root[:at].count(b"\n")+1;col=at-root[:at].rfind(b"\n")
        diag=f"[check] rejected trait_impl: no trait impl providing `make` for `demo.T` (missing) at src/run.blood:{line}:{col} (expr 7)"
        r,x=self.compare(SPEC,files,[status(False,[diag],stage="check",packages=["demo"]),status(True)])
        self.assertEqual(x["added_declarations"],1)
        bad=diag.replace(f":{line}:{col} ",f":{line}:{col+1} ")
        c=Closure(Target.parse(SPEC),files)
        t=transcript(c,[status(False,[bad],stage="check",packages=["demo"])],require_progress=False)
        self.assertIn("no progress",self.run_replay(build_catalog(SPEC,files),t))
    def test_enum_owner_fallback(self):
        root=b'namespace demo\nfn run() -> u64 { 0 }\n'
        lib=b'namespace demo;\nenum Flag { On, Off }\n'
        files={**FILES,"src/run.blood":root,"src/lib.blood":lib}
        # Synthetic compiler form at a valid live source position.
        diag="[load] rejected unbound_name: Flag.On (src/run.blood) at src/run.blood:2:1"
        _,x=self.compare(SPEC,files,[status(False,[diag]),status(True)])
        self.assertEqual(x["added_declarations"],1)
    def test_fqn_subnamespace_and_duplicate_root(self):
        spec={**SPEC,"roots":["lib.blood::demo.child.Value"]}
        files={**FILES,"src/lib.blood":b"namespace demo.child;\nstruct Value {}\n"}
        _,x=self.compare(spec,files,[status(True)])
        self.assertEqual(x["files"],1)
        c=build_catalog(spec,files)
        t=transcript(Closure(Target.parse(spec),files),[status(True)])
        c["spec"]={**c["spec"],"roots":[*c["spec"]["roots"],"lib.blood::demo.child.Value"]}
        self.assertIn("duplicate root",self.run_replay(c,t))
    def test_positive_test_selection_unicode(self):
        spec={**SPEC,"roots":["mix_tests.blood::test:safe α"]}
        data='namespace demo;\n@budget(max_heap_allocs: 0)\ntest "safe α" { assert true }\ntest "omitted" { assert false }\n'.encode()
        files={**FILES,"src/mix_tests.blood":data}
        r,x=self.compare(spec,files,[status(True)])
        self.assertEqual((x["selected_tests"],x["unselected_tests"]),(1,1))
        self.assertNotIn("omitted",r["files"][0]["source"])
    def test_ambiguous_and_unknown_diagnostic(self):
        files={**FILES,"src/other.blood":b"namespace demo;\nfn helper() -> u64 { 1 }\n"}
        c=Closure(Target.parse(SPEC),files)
        t=transcript(c,[status(False,[diagnostic(ROOT,"helper","src/run.blood")])],require_progress=False)
        self.assertIn("no progress",self.run_replay(build_catalog(SPEC,files),t))
        cat,t,_=transitive()
        bad=status(False,["arbitrary text helper (src/run.blood) at src/run.blood:2:19"])
        raw=compact(bad);t["rounds"][0].update(check_json=raw.decode(),check_sha256=digest(raw))
        self.assertIn("no progress",self.run_replay(cat,t))
    def test_fail_closed_parse_error_candidate(self):
        files={**FILES,"src/unknown.blood":b"namespace demo\n@not_a_known_attribute\nfn helper(){}\n"}
        cat=build_catalog(SPEC,files)
        row=next(x for x in cat["files"] if x["path"]=="src/unknown.blood")
        self.assertTrue(row["parse_error"])
        c=Closure(Target.parse(SPEC),files)
        t=transcript(c,[status(False,[diagnostic(ROOT,"helper","src/run.blood")])],require_progress=False)
        self.assertIn("no progress",self.run_replay(cat,t))
    def test_round_and_check_provenance(self):
        cat,t,_=transitive()
        stale=copy.deepcopy(t);stale["rounds"][0]["stage_files"][0]["sha256"]="0"*64
        self.assertIn("input stage differs",self.run_replay(cat,stale))
        wrong=copy.deepcopy(t);wrong["rounds"][0]["check_sha256"]="0"*64
        self.assertIn("round provenance differs",self.run_replay(cat,wrong))
        extra=copy.deepcopy(t);extra["rounds"].append(extra["rounds"][-1])
        self.assertIn("extra transcript rounds",self.run_replay(cat,extra))
        bad=copy.deepcopy(t);raw=compact(status(True,stage="load"))
        bad["rounds"][0].update(check_json=raw.decode(),check_sha256=digest(raw))
        self.assertIn("contradictory",self.run_replay(cat,bad))
        dup=copy.deepcopy(t);raw=b'{"ok":false,"stage":"load","packages":[],"diagnostics":["no progress"],"x":1,"x":2}'
        dup["rounds"][0].update(check_json=raw.decode(),check_sha256=digest(raw))
        self.assertIn("duplicate",self.run_replay(cat,dup))
    def test_catalog_range_digest_and_path(self):
        cat,t,_=transitive()
        bad=copy.deepcopy(cat);bad["files"][0]["original_sha256"]="0"*64
        self.assertIn("source provenance",self.run_replay(bad,t))
        bad=copy.deepcopy(cat);bad["files"][0]["path"]="src/../lib.blood"
        self.assertIn("source provenance",self.run_replay(bad,t))
        bad=copy.deepcopy(cat);row=bad["files"][0];d=row["declarations"][0];d["start"]=row["source"].encode().index(b"\xce\xb1")+1
        self.assertIn("range",self.run_replay(bad,t))
        bad=copy.deepcopy(cat);row=bad["files"][0];row["declarations"].append(copy.deepcopy(row["declarations"][0]))
        self.assertIn("range",self.run_replay(bad,t))
        bad=compact(cat).replace(b'"version":1',b'"version":1,"version":1',1)
        self.assertIn("catalog JSON",self.run_replay(cat,t,raw_cat=bad))
    def test_input_symlink_and_output_collision(self):
        cat,t,_=transitive()
        self.assertIn("regular file",self.run_replay(cat,t,symlink=True))
        self.assertIn("output exists",self.run_replay(cat,t,existing=True))
    def test_live_real_compiler_and_pinned_blobs(self):
        if self.git is None or self.blood is None:
            self.skipTest("needs explicit pinned official executables")
        d=self.new_dir();repo=d/"repo";repo.mkdir()
        (repo/"src").mkdir()
        files={**FILES,"src/run.blood":b'namespace demo\npub fn run() -> u64 { helper() }\n'}
        for p,data in files.items():(repo/p).write_bytes(data)
        subprocess.run([str(self.git),"-C",str(repo),"init","--quiet","--template="],check=True)
        subprocess.run([str(self.git),"-C",str(repo),"add","src"],check=True)
        subprocess.run([str(self.git),"-C",str(repo),"-c","user.name=fixture","-c","user.email=fixture@localhost","commit","-qm","synthetic pinned fixture"],check=True)
        rev=subprocess.check_output([str(self.git),"-C",str(repo),"rev-parse","HEAD"],text=True).strip()
        spec={**SPEC,"revision":rev}
        cat=build_catalog(spec,files)
        cp=d/"catalog.json";cp.write_bytes(compact(cat))
        exe=[str(self.exe),"--stage",str(cp),digest(cp.read_bytes()),str(repo),
             str(self.git),digest(self.git.read_bytes()),str(self.blood),digest(self.blood.read_bytes())]
        out=d/"actual"
        p=subprocess.run([*exe,str(out)],capture_output=True)
        self.assertEqual(p.returncode,0,p.stderr.decode(errors="replace"))
        r=wire((out/"receipt.json").read_bytes())
        self.assertTrue(r["checked_live"]);self.assertEqual(r["origin"],"live-official-check")
        self.assertEqual(len(r["rounds"]),2)
        self.assertEqual([x["exit_code"] for x in r["checks"]],[1,1,0])
        for f in r["files"]:self.assertEqual((out/"pinned"/f["path"]).read_bytes(),f["source"].encode())
        # Dirty working tree must not replace exact committed blobs. Changing
        # the source inside a rehashed catalog must instead be caught by Git.
        (repo/"src/run.blood").write_bytes(b"modified worktree only")
        out2=d/"actual-dirty-tree"
        p=subprocess.run([*exe,str(out2)],capture_output=True)
        self.assertEqual(p.returncode,0,p.stderr.decode(errors="replace"))
        self.assertEqual(wire((out2/"receipt.json").read_bytes())["files"],r["files"])
        bad=copy.deepcopy(cat);f=next(x for x in bad["files"] if x["path"]=="src/run.blood")
        f["source"]+=" ";f["original_sha256"]=digest(f["source"].encode())
        bp=d/"bad.json";bp.write_bytes(compact(bad));out3=d/"bad"
        p=subprocess.run([str(self.exe),"--stage",str(bp),digest(bp.read_bytes()),*exe[4:],str(out3)],capture_output=True)
        self.assertNotEqual(p.returncode,0)
        self.assertIn("committed bytes differ",p.stderr.decode(errors="replace"))
        self.assertFalse((out3/"receipt.json").exists())
        # A capability-bearing original @package manifest is refused before
        # any output directory or child compiler is created.
        unsafe={**files,"src/package.blood":b'Package { name: "demo" caps: [.Fs] }\n'}
        fcat=build_catalog({**spec,"roots":["@package"]},unsafe)
        fcp=d/"unsafe.json";fcp.write_bytes(compact(fcat));out4=d/"unsafe"
        p=subprocess.run([str(self.exe),"--stage",str(fcp),digest(fcp.read_bytes()),*exe[4:],str(out4)],capture_output=True)
        self.assertNotEqual(p.returncode,0)
        self.assertFalse(out4.exists())


    def test_live_native_prepare_and_retarget(self):
        if self.git is None or self.blood is None or self.reader is None:
            self.skipTest("needs explicit stage-enabled official syntax reader and official compiler")
        d=self.new_dir();repo=d/"repo";repo.mkdir();(repo/"src").mkdir()
        files={
            "src/package.blood":b'Package { name:"demo", caps:[], batches:[Batch {name:"tests", marks:[.Leaf], include:["src/*.blood"]}] }\n',
            "src/run.blood":b'namespace demo;\npub fn run() -> u64 { helper() }\n',
            "src/helper.blood":b'namespace demo;\nfn helper() -> u64 { 3 }\n',
            "src/mix_tests.blood":'namespace demo;\ntest "safe α" { assert true }\ntest "omitted" { assert false }\n'.encode(),
        }
        for p,data in files.items():(repo/p).write_bytes(data)
        subprocess.run([str(self.git),"-C",str(repo),"init","--quiet","--template="],check=True)
        subprocess.run([str(self.git),"-C",str(repo),"add","src"],check=True)
        subprocess.run([str(self.git),"-C",str(repo),"-c","user.name=fixture","-c","user.email=fixture@localhost","commit","-qm","native index fixture"],check=True)
        rev=subprocess.check_output([str(self.git),"-C",str(repo),"rev-parse","HEAD"],text=True).strip()
        spec={**SPEC,"revision":rev,"roots":["run.blood","mix_tests.blood::test:safe α"]}
        sp=d/"target.json";sp.write_bytes(compact(spec));out=d/"native-prepare"
        cmd=[str(self.exe),"--prepare",str(sp),digest(sp.read_bytes()),str(repo),
             str(self.git),digest(self.git.read_bytes()),str(self.reader),digest(self.reader.read_bytes()),
             str(self.blood),digest(self.blood.read_bytes())]
        result=subprocess.run([*cmd,str(out)],capture_output=True)
        self.assertEqual(result.returncode,0,result.stderr.decode(errors="replace"))
        cat_path=out/"index/catalog.json";cat=wire(cat_path.read_bytes())
        self.assertEqual(cat["producer"],"compiler-syntax-index-v1")
        self.assertEqual(cat["indexer_sha256"],digest(self.reader.read_bytes()))
        self.assertTrue(all(not f["parse_error"] for f in cat["files"]))
        live=wire((out/"stage/receipt.json").read_bytes())
        self.assertTrue(live["checked_live"])
        self.assertEqual(len(live["checks"]),2)
        tests=live["test_selection"]["src/mix_tests.blood"]
        self.assertEqual([t["name"] for t in tests["selected"]],["safe α"])
        self.assertEqual([t["name"] for t in tests["unselected"]],["omitted"])
        self.assertNotIn(b"omitted",(out/"stage/pinned/src/mix_tests.blood").read_bytes())
        # Retarget keeps the same pinned package/index scope; dropping the
        # positive selection must demand a fresh test declaration index.
        sp2=d/"target2.json";sp2.write_bytes(compact({**spec,"name":"other-target"}))
        newcat=d/"retarget.json"
        prefix=[str(self.exe),"--retarget",str(cat_path),digest(cat_path.read_bytes())]
        result=subprocess.run([*prefix,str(sp2),digest(sp2.read_bytes()),str(newcat)],capture_output=True)
        self.assertEqual(result.returncode,0,result.stderr.decode(errors="replace"))
        other=wire(newcat.read_bytes());self.assertEqual(other["files"],cat["files"])
        sp3=d/"target3.json";sp3.write_bytes(compact({**spec,"roots":["run.blood"]}))
        bad=d/"bad-retarget.json"
        result=subprocess.run([*prefix,str(sp3),digest(sp3.read_bytes()),str(bad)],capture_output=True)
        self.assertNotEqual(result.returncode,0);self.assertFalse(bad.exists())
        # A separate pure full-package stage checks source and retains its
        # literal original manifest, with no test execution.
        sp4=d/"target4.json";sp4.write_bytes(compact({**spec,"roots":["@package"]}));full=d/"full"
        nested=repo/"unexpected-prepare-output"
        index=[str(self.exe),"--index",*cmd[2:9],str(nested)]
        stage=[str(self.exe),"--stage",str(cat_path),digest(cat_path.read_bytes()),*cmd[4:7],*cmd[9:11],str(nested)]
        for blocked in ([*cmd,str(nested)],index,stage):
            bad=subprocess.run(blocked,capture_output=True)
            self.assertNotEqual(bad.returncode,0)
            self.assertIn(b"output is within immutable input",bad.stderr)
            self.assertFalse(nested.exists())
        result=subprocess.run([str(self.exe),"--prepare",str(sp4),digest(sp4.read_bytes()),*cmd[4:],str(full)],capture_output=True)
        self.assertEqual(result.returncode,0,result.stderr.decode(errors="replace"))
        full_r=wire((full/"stage/receipt.json").read_bytes())
        self.assertTrue(full_r["package_manifest_original"])
        self.assertEqual(len(full_r["checks"]),1)
        self.assertEqual((full/"stage/pinned/src/package.blood").read_bytes(),files["src/package.blood"])


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--exe",type=Path,required=True)
    ap.add_argument("--work",type=Path,required=True)
    ap.add_argument("--git",type=Path)
    ap.add_argument("--blood",type=Path)
    ap.add_argument("--reader",type=Path,help="stage-enabled syntax-only reader for native index/prepare checks")
    a=ap.parse_args()
    a.work.mkdir(parents=True,exist_ok=False)
    StageTests.work=a.work.resolve();StageTests.exe=a.exe.resolve()
    StageTests.git=a.git.resolve() if a.git else None
    StageTests.blood=a.blood.resolve() if a.blood else None
    StageTests.reader=a.reader.resolve() if a.reader else None
    suite=unittest.defaultTestLoader.loadTestsFromTestCase(StageTests)
    result=unittest.TextTestRunner(verbosity=2).run(suite)
    raise SystemExit(0 if result.wasSuccessful() else 1)
if __name__=="__main__":main()

