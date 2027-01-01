"""Synthetic controls for exact multi-capture accounting (no compiler runs)."""
from copy import deepcopy
from pathlib import Path
import shutil
import unittest
import merge_link_capture as m
import plan_link_capture as p
from test_plan_link_capture import CapturePlanTests, h


class MergeCaptureTests(unittest.TestCase):
    def setUp(self):
        self.fixture=CapturePlanTests()
        self.fixture.setUp()
        f=self.fixture
        f.report["selected_source_defs"]=[{"hi":7,"lo":11,"file":"src/main.blood","caller":"app.main"}]
        f.projection["frozen_cache_files"]={"cache-file":h(400)}
        f.gate["build"]["candidate_exporter_sha256"]=h(401)
        f.gate["source"]["reviewed_source_manifest_sha256"]=h(402)
        f.gate["data_gate"]["inventory"]["distinct_selected_observations"]=1
        self.base={"report":f.report,"gate":f.gate,"projection":f.projection,
                   "raw_sha":h(1),"gate_sha":h(9),"projection_sha":h(10),"root":f.run}
        newroot=Path(f.tmp.name).resolve()/"other"
        shutil.copytree(f.run,newroot)
        shard=deepcopy(self.base)
        shard["root"]=newroot
        shard["raw_sha"]=h(80)
        shard["gate_sha"]=h(81)
        shard["projection_sha"]=h(82)
        plan=f.run_plan()
        shard["projection"]=p.projection_for_batch(plan,f.projection,0,
                                      plan_sha=h(90),projection_sha=h(10))
        r=shard["report"]
        r["source_files"]=[{"file":n,"sha256":f.files[n]} for n in shard["projection"]["files"]]
        r["link_products"][0]["selected_source_def"]=False
        r["link_products"][1].update({"selected_source_def":True,"source_file":str(newroot/"src/a.blood")})
        r["link_products"][2]["selected_source_def"]=True
        a=p.identity(r["link_products"][1])|{"file":"src/a.blood","status":"checked_instance","reason":"checked_instance"}
        b=p.identity(r["link_products"][2])|{"file":"src/b.blood","status":"checked_instance","reason":"checked_instance"}
        r["instances"]=[a,b]
        r["selected_source_defs"]=[{"hi":7,"lo":12,"file":"src/a.blood","caller":"app.d1"},
                                    {"hi":7,"lo":13,"file":"src/b.blood","caller":"app.d2"}]
        g=shard["gate"];g["scope"]="expanded";g["actual"]["stdout_sha256"]=shard["raw_sha"]
        g.update({"schema":"origin-proof-expanded-capture-independent-actual-v1",
                  "parent_projection_sha256":self.base["projection_sha"],
                  "projection_sha256":shard["projection_sha"],
                  "prior_actual_report_sha256":self.base["raw_sha"],
                  "prior_independent_gate_sha256":self.base["gate_sha"],
                  "plan_sha256":h(90),"batch":0})
        g["data_gate"]["rows"]=[
            p.identity(a)|{"producer_status":"checked_instance","reason":"checked_instance",
                            "independent_instance_proof":{"synthetic":True},"independent_plain_proof":None},
            p.identity(b)|{"producer_status":"checked_instance","reason":"checked_instance",
                            "independent_instance_proof":None,"independent_plain_proof":None}]
        g["data_gate"]["inventory"]["distinct_selected_observations"]=2
        g["data_gate"]["checked_instance_independent_count"]=1
        g["data_gate"]["checked_plain_independent_count"]=0
        self.shard=shard
    def tearDown(self):self.fixture.tearDown()
    def test_base_only_not_full_conversion(self):
        d=m.merge(self.base,[])
        self.assertEqual(d["counts"]["independently_checked_plain"],1)
        self.assertEqual(d["counts"]["not_yet_captured"],6)
        self.assertFalse(d["application_conversion_claim"])
    def test_actual_identity_partition_model(self):
        d=m.merge(self.base,[self.shard])
        self.assertEqual(d["counts"],{"independently_checked_instance":1,
           "independently_checked_plain":1,"captured_not_independently_checked":1,
           "not_yet_captured":4})
        self.assertEqual(d["total_actual_link_products"],7)
        self.assertEqual(d["distinct_selected_definitions"],3)
    def test_producer_claim_is_not_independent_proof(self):
        d=m.merge(self.base,[self.shard])
        row=next(x for x in d["products"] if x["id_lo"]==13)
        self.assertEqual(row["producer_status"],"checked_instance")
        self.assertEqual(row["coverage"],"captured_not_independently_checked")
    def test_inventory_call_change_refused(self):
        self.shard["report"]["link_products"][2]["calls_sha256"]=h(99999)
        with self.assertRaisesRegex(ValueError,"inventory changed"):m.merge(self.base,[self.shard])
    def test_owner_change_refused(self):
        self.shard["report"]["link_products"][2]["owner"]="other"
        with self.assertRaisesRegex(ValueError,"inventory changed"):m.merge(self.base,[self.shard])
    def test_producer_change_refused(self):
        self.shard["gate"]["build"]["candidate_exporter_sha256"]=h(999)
        with self.assertRaisesRegex(ValueError,"different producers"):m.merge(self.base,[self.shard])
    def test_parent_projection_refused(self):
        self.shard["projection"]["capture_projection_parent_sha256"]=h(998)
        with self.assertRaisesRegex(ValueError,"plan ancestry"):m.merge(self.base,[self.shard])
    def test_duplicate_batch_refused(self):
        with self.assertRaisesRegex(ValueError,"duplicate shard"):m.merge(self.base,[self.shard,self.shard])
    def test_independent_count_mutation_refused(self):
        self.shard["gate"]["data_gate"]["checked_instance_independent_count"]=2
        with self.assertRaisesRegex(ValueError,"counts differ"):m.merge(self.base,[self.shard])
    def test_strict_scalar_types(self):
        self.assertFalse(m.same({"id":1},{"id":True}))
        self.assertFalse(m.same([1.0],[1]))


if __name__=="__main__":unittest.main()
