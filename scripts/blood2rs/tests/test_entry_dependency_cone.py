"""Exact compiler anchor frontier controls, using synthetic evidence only."""
from pathlib import Path
import sys
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from entry_dependency_cone import plan,source_anchor_matches,observation_identity


def report(file,name,start,end):
    d={"caller":name,"start":start,"end":end,"kind":"fn","body":name+"#cfg"}
    return {"source_file":file,"declarations":[dict(d,phase="typed"),dict(d,phase="checked")],
            "checked_bodies":[{"caller":name}],
            "access_body_kinds":[{"caller":name,"body":d["body"],"identity_match":True,"facts_complete":True}],
            "calls":[]}


class ConeTests(unittest.TestCase):
    def test_exact_anchor_prefix_not_arbitrary_code(self):
        self.assertTrue(source_anchor_matches(b"// doc\nfn x() {}",0,14,7,14))
        self.assertFalse(source_anchor_matches(b"let a=1\nfn x(){}",0,15,8,15))
        self.assertFalse(source_anchor_matches(b"fn x(){}",0,7,0,8))

    def test_multiple_operation_bodies_preserve_one_definition_but_not_ownership(self):
        file="app/provider.blood";name="app.Live";source=b"layer Live {}"
        rows=report(file,name,0,len(source))
        d=rows["declarations"][0];d.update(kind="layer")
        rows["declarations"]=[d,dict(d,body=name+"#op:0",op_count=3)]
        identity=observation_identity(rows,source,name,0,len(source))
        self.assertEqual([v["body"] for v in identity["body_projections"]],[name+"#cfg",name+"#op:0"])
        self.assertTrue(identity["caller_only_ownership_unjoined"])
        self.assertFalse(identity["complete_access"])

    def test_frontier_then_loaded_and_unknown_boundaries(self):
        files={"app/a.blood":b"fn main() {}", "app/b.blood":b"fn helper() {}"}
        entry=dict(file="app/a.blood",name="app.main",start=0,end=len(files["app/a.blood"]))
        f={"app/a.blood":report(entry["file"],entry["name"],0,entry["end"])}
        edge={"reference":{"request_file":entry["file"],"caller":entry["name"],"name":"app.helper",
                "file":"app/b.blood","start":0,"end":len(files["app/b.blood"]),"source_class":"application"},"occurrences":1}
        p=plan(entry,files,f,[edge]);self.assertEqual(p["counts"]["frontier_files"],1);self.assertFalse(p["application_reference_frontier_closed"])
        f["app/b.blood"]=report("app/b.blood","app.helper",0,len(files["app/b.blood"]))
        p=plan(entry,files,f,[edge]);self.assertTrue(p["application_reference_frontier_closed"])
        self.assertFalse(p["rust_ready"]);self.assertEqual(p["counts"]["observed"],2)
        f["app/b.blood"]["calls"].append({"caller":"app.helper","callee":"local_callable"})
        p=plan(entry,files,f,[edge]);self.assertEqual(p["counts"]["calls_without_definition_reference"],1)
        self.assertFalse(p["application_reference_frontier_closed"])
        f["app/b.blood"]["declarations"][0]["start"]=1
        p=plan(entry,files,f,[edge]);self.assertEqual(p["counts"]["unresolved"],1)

if __name__=="__main__":unittest.main()
